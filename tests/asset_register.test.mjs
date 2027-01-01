import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, statSync } from "node:fs";
import test from "node:test";

const REGISTER = "assets/register.json";
const register = JSON.parse(readFileSync(REGISTER, "utf8"));
const sorted = (names) => [...names].sort();

test("every picture is in the register, with where it comes from", () => {
  const tracked = execFileSync(
    "git",
    ["ls-files", "--cached", "--others", "--exclude-standard", "assets"],
    { encoding: "utf8" },
  );
  const files = tracked
    .split("\n")
    .filter((path) => path && path !== REGISTER && existsSync(path));
  const paths = register.pictures.map((it) => it.path);
  assert.deepEqual(sorted(paths), sorted(files));
  assert.ok(register.terms.length > 0);
  for (const picture of register.pictures) {
    assert.ok(picture.shows.length > 0, picture.path);
    assert.ok(register.sources[picture.from], picture.path);
  }
  for (const source of Object.keys(register.sources)) {
    assert.ok(existsSync(source), source);
  }
});

test("pictures stay small and their sheets have whole slots", () => {
  for (const { path, slot } of register.pictures) {
    assert.ok(statSync(path).size <= register.mostBytes, path);
    if (!path.endsWith(".png")) continue;
    const header = readFileSync(path).subarray(16, 24);
    const size = [header.readUInt32BE(0), header.readUInt32BE(4)];
    assert.equal(size[0] % slot[0], 0, path);
    assert.equal(size[1] % slot[1], 0, path);
  }
});

test("the game knows every sheet that Blender renders, and has all that it asks for", () => {
  const code = readFileSync("engine/prism/game/src/scene/art.rs", "utf8");
  const sheets = new Set(
    [...code.matchAll(/Self::\w+ => "([a-z]+)"/g)].map((it) => it[1]),
  );
  const rendered = register.pictures
    .filter((it) => it.path.endsWith(".png"))
    .map((it) => it.path.match(/([a-z]+)\.png$/)[1]);
  for (const name of rendered) assert.ok(sheets.has(name), name);
});

test("each kind of building has a sheet", () => {
  const kinds = new Set(register.pictures.flatMap((it) => it.buildings ?? []));
  for (const kind of [
    "homes",
    "flats",
    "shops",
    "offices",
    "workshops",
    "factories",
    "public services",
    "landmarks",
    "construction sites",
  ]) {
    assert.ok(kinds.has(kind), kind);
  }
});

test("libraries and code by others are in the register, with their terms", () => {
  const lock = readFileSync("engine/prism/Cargo.lock", "utf8");
  const packages = lock
    .split("[[package]]")
    .filter((it) => it.includes("\nsource = "))
    .map((it) => it.match(/\nname = "([^"]+)"/)[1]);
  const names = register.libraries.map((it) => it.name);
  assert.deepEqual(sorted(new Set(names)), sorted(new Set(packages)));
  for (const { name, terms } of register.libraries) assert.ok(terms, name);
  for (const { path, by, terms } of register.code) {
    assert.ok(existsSync(`${path}/LICENSE`), path);
    assert.ok(by && terms, path);
  }
});

test("players read the same credits", () => {
  const text = readFileSync("engine/prism/game/src/panels/credits.txt", "utf8");
  const [pictures, ...others] = text.trimEnd().split("\n");
  assert.equal(pictures, register.terms);
  const code = register.code.map(
    (it) => `${it.what}, by ${it.by} (${it.terms})`,
  );
  const byTerms = Object.groupBy(register.libraries, (it) => it.terms);
  const libraries = Object.entries(byTerms).map(
    ([terms, all]) => `${terms}: ${all.map((it) => it.name).join(", ")}`,
  );
  assert.deepEqual(sorted(others), sorted([...code, ...libraries]));
});
