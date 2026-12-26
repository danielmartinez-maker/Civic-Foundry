import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const text = (path) => readFile(new URL(`../${path}`, import.meta.url), "utf8");

test("desktop host loads local content with hardened BrowserWindow settings", async () => {
  const source = await text("desktop/main.mjs");
  assert.match(source, /loadFile\(/);
  assert.match(source, /nodeIntegration:\s*false/);
  assert.match(source, /contextIsolation:\s*true/);
  assert.match(source, /sandbox:\s*true/);
  assert.match(source, /setWindowOpenHandler/);
  assert.match(source, /will-navigate/);
});

test("the page can share memory with the thread for ticks", async () => {
  const source = await text("desktop/main.mjs");
  assert.match(
    source,
    /appendSwitch\("enable-features", "SharedArrayBuffer"\)/,
  );
  // Cities are kept under the address of the page, so it must stay the same.
  assert.match(source, /loadFile\(/);
  assert.match(source, /&& hasThread/);
});

test("package metadata exposes the desktop dependency and launch script", async () => {
  const packageJson = JSON.parse(await text("package.json"));

  assert.match(packageJson.devDependencies?.electron ?? "", /^44\./);
  assert.equal(
    packageJson.scripts?.desktop,
    "npm run build && electron desktop/main.mjs",
  );
});

test("motion follows the system preference", async () => {
  const css = await text("engine/prism/web/styles.css");
  assert.match(css, /@media \(prefers-reduced-motion: reduce\)/);
  assert.match(css, /scroll-behavior:\s*auto\s*!important/);
});
