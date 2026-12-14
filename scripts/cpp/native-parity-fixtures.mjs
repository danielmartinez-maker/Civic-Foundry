// Generates the TypeScript-oracle fixtures consumed by the native GoogleTest
// parity suites (cpp/tests/fixtures/parity/*.json).
//
//   node --experimental-strip-types scripts/cpp/native-parity-fixtures.mjs write
//   node --experimental-strip-types scripts/cpp/native-parity-fixtures.mjs check
//
// `check` fails when the committed fixtures no longer match what the current
// TypeScript implementation produces, so a TypeScript behavior change cannot
// silently drift away from the native shadow implementation.

import { readFile, writeFile, mkdir } from "node:fs/promises";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

import { buildWorldFixtures } from "./native-parity-fixtures/world.mjs";

export const FIXTURE_DIR = "cpp/tests/fixtures/parity";

const ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "../..",
);

// ---------------------------------------------------------------------------
// Shared helpers

/** Deterministic xorshift32 stream independent of the code under test. */
export function fixtureRandom(seed) {
  let state = seed >>> 0 || 0x6d2b79f5;
  return () => {
    state ^= state << 13;
    state >>>= 0;
    state ^= state >>> 17;
    state ^= state << 5;
    state >>>= 0;
    return state / 0x100000000;
  };
}

/** IEEE-754 bit pattern of a double as 16 lowercase hex digits. */
export function bits(value) {
  const view = new DataView(new ArrayBuffer(8));
  view.setFloat64(0, value);
  return view.getBigUint64(0).toString(16).padStart(16, "0");
}

export function captureError(fn) {
  try {
    fn();
  } catch (error) {
    return error instanceof Error ? error.message : String(error);
  }
  throw new Error("expected the TypeScript oracle to throw");
}

// ---------------------------------------------------------------------------
// JavaScript Math / Number semantics

const SPECIALS = [
  0,
  -0,
  1,
  -1,
  0.5,
  -0.5,
  Math.PI,
  -Math.PI,
  Math.PI / 2,
  Math.PI / 4,
  1e-300,
  -1e-300,
  5e-324,
  1e300,
  -1e300,
  710,
  -746,
  Number.MAX_VALUE,
  Number.MIN_VALUE,
  Infinity,
  -Infinity,
  NaN,
  1e22,
  2 ** 53,
  0.1,
  0.7,
];

function sampleDomain(random, count) {
  const values = [...SPECIALS];
  for (let index = 0; index < count; index++) {
    const magnitude = 10 ** (Math.floor(random() * 10) - 4);
    values.push((random() - 0.5) * 2 * magnitude);
  }
  return values;
}

function buildJsMathFixture() {
  const random = fixtureRandom(0x5eed0001);
  const domain = sampleDomain(random, 300);
  const unary = {};
  for (const name of [
    "sin",
    "cos",
    "exp",
    "log1p",
    "sqrt",
    "round",
    "floor",
    "ceil",
  ]) {
    unary[name] = domain.map((x) => [bits(x), bits(Math[name](x))]);
  }
  const pairs = [];
  for (let index = 0; index < 300; index++) {
    pairs.push([
      domain[index % domain.length],
      domain[(index * 7 + 3) % domain.length],
    ]);
  }
  for (const a of SPECIALS)
    for (const b of [0, -0, 1, -1, Infinity, -Infinity, NaN, 2, 0.5])
      pairs.push([a, b]);
  const powPairs = [];
  for (let index = 0; index < 200; index++) {
    powPairs.push([
      random() * 20,
      Math.floor(random() * 12) - 3 + (random() < 0.5 ? 0 : random()),
    ]);
  }
  for (const index of [0, 1, 2, 3]) powPairs.push([1.9, index]);
  const binary = {
    atan2: pairs.map(([a, b]) => [bits(a), bits(b), bits(Math.atan2(a, b))]),
    hypot: pairs.map(([a, b]) => [bits(a), bits(b), bits(Math.hypot(a, b))]),
    min: pairs.map(([a, b]) => [bits(a), bits(b), bits(Math.min(a, b))]),
    max: pairs.map(([a, b]) => [bits(a), bits(b), bits(Math.max(a, b))]),
    pow: [...pairs, ...powPairs].map(([a, b]) => [
      bits(a),
      bits(b),
      bits(Math.pow(a, b)),
    ]),
  };
  const fixedInputs = [
    ...domain.filter((x) => Number.isFinite(x)),
    // Exact binary ties: ECMAScript rounds these up, printf rounds to even.
    0.0078125,
    0.5,
    1.5,
    2.5,
    -2.5,
    0.125,
    0.375,
    1.005,
    9.9999995,
    999999.9999995,
    123.456,
    -0.0000001,
  ];
  const toFixed = [];
  for (const x of fixedInputs) {
    for (const digits of [0, 1, 2, 5, 6, 8])
      toFixed.push([
        bits(x),
        digits,
        x.toFixed(digits),
        bits(Number(x.toFixed(digits))),
      ]);
  }
  const toStringCases = [
    ...domain.filter((x) => Number.isFinite(x)),
    1e21,
    1e-7,
    123e-20,
    1.5e300,
  ].map((x) => [bits(x), String(x)]);
  return {
    unary,
    binary,
    toFixed,
    toString: toStringCases,
    localeCompare: buildLocaleCompareCases(),
  };
}

function randomAsciiString(random) {
  const alphabet = "aAbBzZ09_-.:,; \t~$#@\u0001\u007f";
  let text = "";
  const size = Math.floor(random() * 6);
  for (let index = 0; index < size; index++) {
    text +=
      random() < 0.15
        ? String.fromCharCode(Math.floor(random() * 128))
        : alphabet[Math.floor(random() * alphabet.length)];
  }
  return text;
}

function buildLocaleCompareCases() {
  const random = fixtureRandom(0x5eed0002);
  const ids = [
    "block:0001",
    "block:0002",
    "Block:0001",
    "block-0001",
    "block_0001",
    "channel:000010",
    "channel:000002",
    "a",
    "A",
    "",
    "ab",
    "aB",
    "Ab",
  ];
  const cases = [];
  for (const a of ids)
    for (const b of ids) cases.push([a, b, Math.sign(a.localeCompare(b))]);
  for (let index = 0; index < 1500; index++) {
    const a = randomAsciiString(random);
    const b = random() < 0.3 ? a.toUpperCase() : randomAsciiString(random);
    cases.push([a, b, Math.sign(a.localeCompare(b))]);
  }
  return cases;
}

// ---------------------------------------------------------------------------

export async function buildFixtures() {
  const fixtures = {
    "jsmath.json": buildJsMathFixture(),
    ...(await buildWorldFixtures({ fixtureRandom, captureError })),
  };
  const output = {};
  for (const [name, body] of Object.entries(fixtures)) {
    // Compact generated JSON; the fixture directory is excluded from Prettier.
    output[name] = `${JSON.stringify({
      generator: "scripts/cpp/native-parity-fixtures.mjs",
      ...body,
    })}\n`;
  }
  return output;
}

async function main() {
  const mode = process.argv[2];
  if (mode !== "write" && mode !== "check") {
    console.error("usage: native-parity-fixtures.mjs <write|check>");
    process.exit(2);
  }
  const fixtures = await buildFixtures();
  const directory = path.join(ROOT, FIXTURE_DIR);
  if (mode === "write") {
    await mkdir(directory, { recursive: true });
    for (const [name, text] of Object.entries(fixtures))
      await writeFile(path.join(directory, name), text);
    console.log(
      `Wrote ${Object.keys(fixtures).length} native parity fixtures to ${FIXTURE_DIR}`,
    );
    return;
  }
  const stale = [];
  for (const [name, text] of Object.entries(fixtures)) {
    const current = await readFile(path.join(directory, name), "utf8").catch(
      () => null,
    );
    if (current !== text) stale.push(name);
  }
  if (stale.length > 0) {
    console.error(`Native parity fixtures are stale: ${stale.join(", ")}`);
    console.error("Regenerate with: npm run cpp:fixtures:write");
    process.exit(1);
  }
  console.log(
    `Native parity fixtures are current (${Object.keys(fixtures).length} files).`,
  );
}

if (
  process.argv[1] &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  await main();
}
