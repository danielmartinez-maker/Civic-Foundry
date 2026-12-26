import test from "node:test";
import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { request } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { serve } from "../scripts/serve.mjs";

/** Unlike `fetch`, this sends a path as it is. */
const get = (port, path) =>
  new Promise((resolve, reject) => {
    request({ host: "127.0.0.1", port, path }, async (response) => {
      const parts = [];
      for await (const part of response) parts.push(part);
      const { statusCode: status, headers } = response;
      resolve({ status, headers, body: Buffer.concat(parts).toString() });
    })
      .on("error", reject)
      .end();
  });

test("serves the game so that it can share memory with a thread", async (t) => {
  const root = await mkdtemp(join(tmpdir(), "civic-foundry-serve-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  await mkdir(join(root, "dist", "game"), { recursive: true });
  await writeFile(join(root, "dist", "index.html"), "the game");
  await writeFile(join(root, "dist", "game", "a.wasm"), "module");
  await writeFile(join(root, "dist", "game", "a.js"), "script");
  await writeFile(join(root, "secret.txt"), "secret");
  const server = await serve(join(root, "dist"), 0);
  t.after(() => server.close());
  const { address, port } = server.address();
  assert.equal(address, "127.0.0.1", "others in the network can read it");

  const page = await get(port, "/?a=1");
  assert.equal(page.body, "the game");
  assert.match(page.headers["content-type"], /^text\/html/);
  for (const path of ["/", "/game/a.wasm", "/game/a.js", "/missing"]) {
    const { headers } = await get(port, path);
    assert.equal(headers["cross-origin-opener-policy"], "same-origin");
    assert.equal(headers["cross-origin-embedder-policy"], "require-corp");
  }
  const module = await get(port, "/game/a.wasm");
  assert.equal(module.headers["content-type"], "application/wasm");
  const script = await get(port, "/game/a.js");
  assert.match(script.headers["content-type"], /^text\/javascript/);

  for (const path of [
    "/missing",
    "/game",
    "/../secret.txt",
    "/%2e%2e/secret.txt",
    "/..%5csecret.txt",
    "/%ff",
    "/%00",
  ]) {
    const { status, body } = await get(port, path);
    assert.equal(status, 404, path);
    assert.doesNotMatch(body, /secret/);
  }
});
