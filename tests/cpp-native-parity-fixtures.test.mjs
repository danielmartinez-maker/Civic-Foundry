import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { test } from "node:test";

import {
  buildFixtures,
  FIXTURE_DIR,
} from "../scripts/cpp/native-parity-fixtures.mjs";

test("native parity fixtures match the current TypeScript oracle", async () => {
  const fixtures = await buildFixtures();
  assert.ok(Object.keys(fixtures).length > 0);
  for (const [name, expected] of Object.entries(fixtures)) {
    const actual = await readFile(path.join(FIXTURE_DIR, name), "utf8");
    assert.equal(
      actual,
      expected,
      `${name} is stale; run npm run cpp:fixtures:write`,
    );
  }
});

test("native parity fixture generation is deterministic", async () => {
  assert.deepEqual(await buildFixtures(), await buildFixtures());
});
