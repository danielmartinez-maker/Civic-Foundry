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

test("only the rendered sheets that the game loads may be images", () => {
  assert.equal(isForbiddenAssetPath("assets/rendered/homes.png"), false);
  assert.equal(isForbiddenAssetPath("assets/rendered/homes.blend"), true);
  assert.equal(isForbiddenAssetPath("assets/rendered/raw/homes.png"), true);
  assert.equal(isForbiddenAssetPath("assets/homes.png"), true);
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

test("Blender fleet slots use four correctly mapped directions and preserve the existing atlas", () => {
  const program = [
    "import sys, xml.etree.ElementTree as E",
    "sys.path.insert(0, 'tools')",
    "from isometric_art import vehicles",
    "from render_isometric_atlases import validate_generated_svg",
    "svg = vehicles()",
    "assert not validate_generated_svg('vehicles', svg)",
    "assert '<image' not in svg and svg == vehicles()",
    "root = E.fromstring(svg)",
    "assert (root.attrib['width'], root.attrib['height']) == ('3840', '960')",
    "slots = list(root)[1:481]",
    "assert len(slots) == 480",
    "transport = {0: 'sedan', 1: 'suv', 2: 'delivery_van', 3: 'box_truck', 4: 'freight_truck', 5: 'bus', 6: 'brt', 7: 'tram'}",
    "expected = {9: 'police', 10: 'ambulance', 11: 'garbage_truck'}",
    "for i, slot in enumerate(slots):",
    "    style, tail = divmod(i, 48)",
    "    family, orientation = divmod(tail, 4)",
    "    groups = [g for g in slot if g.get('data-blender-vehicle')]",
    "    want = family in transport or (family in expected and style in (0, 4, 8))",
    "    assert len(groups) == int(want), (i, len(groups), want)",
    "    if want:",
    "        group = groups[0]",
    "        assert group.attrib['data-blender-vehicle'] == (transport | expected)[family]",
    "        assert group.attrib['data-blender-quarter'] == str((0, 3, 2, 1)[orientation])",
    "        assert len(list(group)) >= 10",
  ].join("\n");
  execFileSync("python", ["-c", program], { encoding: "utf8" });
});

test("mapped Blender ground and building art stays inside its existing clip slots", () => {
  const program = [
    "import sys, xml.etree.ElementTree as E",
    "sys.path.insert(0, 'tools')",
    "from isometric_art import roads, buildings",
    "from render_isometric_atlases import validate_generated_svg",
    "for name, svg, attr, total in [('roads', roads(), 'data-blender-road-detail', 192), ('buildings', buildings(), 'data-blender-building', 10)]:",
    "    assert not validate_generated_svg(name, svg)",
    "    slots = list(E.fromstring(svg))[1:]",
    "    actual = [i for i, slot in enumerate(slots) if any(attr in node.attrib for node in slot.iter())]",
    "    assert len(actual) == total, (name, actual)",
    "    if name == 'roads': assert {i//64 for i in actual} == {3,6,9}",
    "    else: assert actual == [84,86,90,91,93,192,194,198,199,201]",
  ].join("\n");
  execFileSync("python", ["-c", program], { encoding: "utf8" });
});

test("all thirty Blender street furnishings occupy new vegetation slots without replacing flora", () => {
  const program = [
    "import sys, xml.etree.ElementTree as E",
    "sys.path.insert(0, 'tools')",
    "from isometric_art import vegetation",
    "from render_isometric_atlases import validate_generated_svg",
    "svg = vegetation()",
    "assert not validate_generated_svg('vegetation', svg) and svg == vegetation()",
    "slots = list(E.fromstring(svg))[1:]",
    "assert len(slots) == 160",
    "looks = set()",
    "for i, slot in enumerate(slots):",
    "    marked = [g for g in slot if 'data-blender-furniture' in g.attrib]",
    "    assert len(marked) == int(90 <= i < 120)",
    "    if marked:",
    "        group = marked[0]",
    "        assert group.attrib['data-blender-furniture'] == ['planter','recycling','bollard'][(i-90)%3]",
    "        look = tuple((p.get('fill'), p.get('points')) for p in group if p.tag.endswith('polygon'))",
    "        assert len(look) >= 7 and look not in looks",
    "        looks.add(look)",
    "assert len(looks) == 30",
  ].join("\n");
  execFileSync("python", ["-c", program], { encoding: "utf8" });
});

test("Blender pocket recreation fills forty isolated atlas slots", () => {
  const program = [
    "import sys, xml.etree.ElementTree as E",
    "sys.path.insert(0, 'tools')",
    "from isometric_art import vegetation",
    "svg = vegetation()",
    "assert svg == vegetation()",
    "slots = list(E.fromstring(svg))[1:]",
    "family = ['playground','picnic','court','fitness','bike-parking','trailhead','pocket-park','dog-run']",
    "all_looks = set()",
    "for i, slot in enumerate(slots):",
    "    groups = [g for g in slot if 'data-blender-recreation' in g.attrib]",
    "    assert len(groups) == int(120 <= i < 160)",
    "    if not groups: continue",
    "    assert groups[0].attrib['data-blender-recreation'] == family[(i-120)%8]",
    "    look = tuple((p.get('fill'),p.get('points')) for p in groups[0] if p.tag.endswith('polygon'))",
    "    assert len(look) > 18 and look not in all_looks",
    "    all_looks.add(look)",
    "assert len(all_looks) == 40",
  ].join("\n");
  execFileSync("python", ["-c", program], { encoding: "utf8" });
});

test("Blender terrain decals occupy only the eighteen selected land slots", () => {
  const program = [
    "import hashlib, sys, xml.etree.ElementTree as E",
    "sys.path.insert(0, 'tools')",
    "from isometric_art import terrain",
    "from render_isometric_atlases import validate_generated_svg",
    "svg = terrain()",
    "assert not validate_generated_svg('terrain', svg) and svg == terrain()",
    "root = E.fromstring(svg)",
    "assert (root.attrib['width'], root.attrib['height']) == ('1024', '640')",
    "slots = list(root)[1:]",
    "marked = {i: [g for g in slot.iter() if 'data-blender-terrain-decal' in g.attrib] for i, slot in enumerate(slots)}",
    "wanted = {8 * style + i for style in (2, 5, 8) for i in range(6)}",
    "assert {i for i, groups in marked.items() if groups} == wanted, 'eighteen biome decal slots are missing or misplaced'",
    "looks = set()",
    "for i in sorted(wanted):",
    "    group, = marked[i]",
    "    assert group.get('data-blender-terrain-decal') == ('meadow', 'forest', 'scree')[(i % 8) // 2]",
    "    faces = list(group)",
    "    assert 8 <= len(faces) <= 96",
    "    for face in faces:",
    "        assert face.tag.endswith('polygon')",
    "        for pair in face.attrib['points'].split():",
    "            x, y = map(float, pair.split(','))",
    "            assert abs(x - 64) / 64 + abs(y - 32) / 32 <= .94",
    "    looks.add(tuple(face.attrib['points'] for face in faces))",
    "assert len(looks) == 18",
    "untouched = ''.join(E.canonicalize(E.tostring(slot, encoding='unicode'), rewrite_prefixes=True) for i, slot in enumerate(slots) if i not in wanted).encode()",
    "assert hashlib.sha256(untouched).hexdigest() == '3004a2305549f094fe295a5697f3a8b44efa78f0065c4d43a9b28edee35ded6a'",
  ].join("\n");
  execFileSync("python", ["-c", program], { encoding: "utf8" });
});

test("terrain decal validation refuses out-of-bounds, unsafe and degenerate faces", () => {
  const program = [
    "from copy import deepcopy",
    "import json, sys",
    "from pathlib import Path",
    "sys.path.insert(0, 'tools')",
    "from isometric_art import _validate_terrain_decals",
    "valid = json.loads(Path('tools/blender_terrain_decals.json').read_text(encoding='utf-8'))",
    "for paint, opacity, points, reason in [",
    "  ('#aa8866', .8, '0,0 64,30 62,32', 'inset diamond'),",
    "  ('url(https://example.com/x)', .8, '64,30 62,32 65,32', 'invalid face'),",
    "  ('#aa8866', float('nan'), '64,30 62,32 65,32', 'invalid face'),",
    "  ('#aa8866', .8, '62,32 64,32 65,32', 'degenerate'),",
    "]:",
    "    bad = deepcopy(valid)",
    "    bad['frames']['16'][0] = [paint, opacity, points]",
    "    try:",
    "        _validate_terrain_decals(bad)",
    "    except ValueError as exc:",
    "        assert reason in str(exc), str(exc)",
    "    else:",
    "        raise AssertionError(f'projection accepted {reason}')",
  ].join("\n");
  execFileSync("python", ["-c", program], { encoding: "utf8" });
});

test("Blender walk and pedal cycles are distinct in all four headings", () => {
  execFileSync("python", [
    "-c",
    [
      "import sys, xml.etree.ElementTree as E",
      "sys.path.insert(0, 'tools')",
      "from isometric_art import vehicles",
      "actors = list(E.fromstring(vehicles()))[481:]",
      "assert len(actors) == 240, len(actors)",
      "for mode in range(6):",
      "    for heading in range(4):",
      "        frames = [slot[0] for slot in actors[mode*40+heading:mode*40+40:4]]",
      "        assert all(f.get('data-mode') == ('walk','cycle')[mode%2] for f in frames)",
      "        assert len({E.tostring(f[0]) for f in frames}) == 10",
    ].join("\n"),
  ]);
});

test("modular facades replace exactly six named building-art slots", () => {
  const program = [
    "import sys, xml.etree.ElementTree as E",
    "sys.path.insert(0, 'tools')",
    "from isometric_art import buildings",
    "from render_isometric_atlases import validate_generated_svg",
    "svg = buildings()",
    "assert not validate_generated_svg('buildings', svg)",
    "slots = list(E.fromstring(svg))[1:]",
    "expected = {58:'ochre_steps',63:'corner_bakery',72:'machine_shop',166:'elm_court',171:'green_grocer',180:'cooperage'}",
    "actual = {i:g for i,s in enumerate(slots) for g in s if 'data-modular-facade' in g.attrib}",
    "assert {i:g.get('data-modular-facade') for i,g in actual.items()} == expected, tuple(actual)",
    "assert len(slots) == 270",
    "for i,g in actual.items():",
    "    x, y = i % 32 * 128 + 64, i // 32 * 192 + 160",
    "    assert g.attrib['transform'] == f'translate({x},{y})'",
    "    assert len(g) >= 8 and all(p.tag.endswith('path') and p.get('d') for p in g)",
    "    import re",
    "    spans = [tuple(map(int,v)) for p in g for v in re.findall(r'M(-?[0-9]+),(-?[0-9]+)h([0-9]+)',p.get('d'))]",
    "    assert 106 <= max(x+w for x,y,w in spans)-min(x for x,y,w in spans) <= 118, 'undersized or oversized lot'",
    "assert len({tuple(p.attrib['d'] for p in g) for g in actual.values()}) == len(expected)",
  ].join("\n");
  execFileSync("python", ["-c", program], { encoding: "utf8" });
});
