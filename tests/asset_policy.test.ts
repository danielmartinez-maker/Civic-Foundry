import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import test from "node:test";

import { isForbiddenAssetPath } from "../scripts/check-assets.mjs";

test("deterministic SVG source contracts remain allowed", () => {
  assert.equal(isForbiddenAssetPath("assets/source/terrain.svg"), false);
});

test("raw raster assets under assets are rejected", () => {
  assert.equal(isForbiddenAssetPath("assets/raw/terrain.png"), true);
});

test("raw audio assets under assets are rejected", () => {
  assert.equal(isForbiddenAssetPath("assets/raw/music.wav"), true);
});

test("test fixtures are allowed", () => {
  assert.equal(isForbiddenAssetPath("tests/fixtures/sample.png"), false);
});

function validatePythonSvg(
  functionName: "validate_source_svg" | "validate_generated_svg",
  svg: string,
): string[] {
  const program = [
    "import json, sys",
    "sys.path.insert(0, 'tools')",
    `from render_isometric_atlases import ${functionName}`,
    `print(json.dumps(${functionName}('terrain', sys.stdin.read())))`,
  ].join("\n");
  const output = execFileSync("python", ["-c", program], {
    input: svg,
    encoding: "utf8",
  });
  return JSON.parse(output) as string[];
}

test("source contract rejects a wrong viewBox and executable SVG content", () => {
  const badViewBox =
    '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="640" viewBox="0 0 1 1"/>';
  assert.ok(
    validatePythonSvg("validate_source_svg", badViewBox).some((e) =>
      e.includes("viewBox"),
    ),
  );

  const script =
    '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="640" viewBox="0 0 1024 640"><script>alert(1)</script></svg>';
  assert.ok(
    validatePythonSvg("validate_source_svg", script).some((e) =>
      e.includes("forbidden SVG element"),
    ),
  );
});

test("generated atlas requires the full clip-bound sprite slot inventory", () => {
  const missingFrames =
    '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="640" viewBox="0 0 1024 640"><defs/></svg>';
  const errors = validatePythonSvg("validate_generated_svg", missingFrames);
  assert.ok(
    errors.some((e) => e.includes("expected 80 sprite groups")),
    errors.join("\n"),
  );
});

test("source contract rejects remote paint URLs nested in SVG attributes", () => {
  const remotePaint =
    '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="640" viewBox="0 0 1024 640"><rect width="1" height="1" fill="url(https://example.com/paint.svg#gradient)"/></svg>';
  const errors = validatePythonSvg("validate_source_svg", remotePaint);
  assert.ok(
    errors.some((message) =>
      message.includes("external or linked SVG content"),
    ),
    errors.join("\n"),
  );
});

test("source contract rejects remote CSS imports inside SVG styles", () => {
  const svg =
    '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="640" viewBox="0 0 1024 640"><style>@import url("https://example.com/palette.css");</style></svg>';
  const errors = validatePythonSvg("validate_source_svg", svg);
  assert.ok(
    errors.some((message) =>
      message.includes("external or linked SVG content"),
    ),
    errors.join("\n"),
  );
});
