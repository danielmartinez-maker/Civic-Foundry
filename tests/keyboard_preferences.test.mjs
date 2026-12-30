import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const page = readFileSync(
  new URL("../engine/prism/web/src/page.html", import.meta.url),
  "utf8",
);
const dialog = page.match(/<dialog id="keys"[^>]*>([\s\S]*?)<\/dialog>/)[1];

test("keyboard preferences have labelled native controls and a live result in the keys dialog", () => {
  for (const id of ["binding-action", "binding-key"]) {
    assert.ok(
      dialog.includes(`<label for="${id}">`),
      `missing accessible label for ${id}`,
    );
    assert.ok(dialog.includes(`<select id="${id}"`));
  }
  assert.match(dialog, /data-do="apply-binding"/);
  assert.match(dialog, /data-do="reset-bindings"/);
  assert.match(dialog, /id="binding-result" role="status"/);
});
