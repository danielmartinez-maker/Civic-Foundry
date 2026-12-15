import assert from "node:assert/strict";
import { mkdtemp, readdir, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test, { describe } from "node:test";
import { prepareDist } from "../scripts/build.mjs";
import { checkArchitectureImport } from "../scripts/check-architecture.mjs";
import { isForbiddenAssetPath } from "../scripts/check-assets.mjs";
import { inspectSourcePolicy } from "../scripts/repository-policy.mjs";
import { LegacySimulationCore } from "../src/simulation/core/LegacySimulationCore.ts";
import {
  type TerrainCell,
  TerrainGrid,
} from "../src/world/terrain/TerrainGrid.ts";

describe("architecture_policy", () => {
  test("simulation cannot depend on UI", () => {
    assert.equal(
      checkArchitectureImport("src/simulation/A.ts", "src/ui/B.ts")?.rule,
      "simulation-no-ui",
    );
  });

  test("world cannot depend on rendering", () => {
    assert.equal(
      checkArchitectureImport("src/world/A.ts", "src/rendering/B.ts")?.rule,
      "world-no-rendering",
    );
  });

  test("rendering cannot depend on UI", () => {
    assert.equal(
      checkArchitectureImport("src/rendering/A.ts", "src/ui/B.ts")?.rule,
      "rendering-no-ui",
    );
  });

  test("application layer may consume simulation", () => {
    assert.equal(
      checkArchitectureImport("src/app/A.ts", "src/simulation/B.ts"),
      null,
    );
  });
});

describe("asset_policy", () => {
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
});

describe("build_script", () => {
  test("prepareDist removes stale output and recreates an empty dist directory", async () => {
    const root = await mkdtemp(join(tmpdir(), "civic-foundry-build-"));
    const dist = join(root, "dist");
    await writeFile(join(root, "stale.txt"), "outside dist");
    await prepareDist(root);
    await writeFile(join(dist, "stale.txt"), "stale build");

    await prepareDist(root);

    assert.deepEqual(await readdir(dist), []);
  });
});

describe("desktop_gpu_runtime", () => {
  const text = (path: string) =>
    readFile(new URL(`../${path}`, import.meta.url), "utf8");

  test("GameApp uses the GPU world renderer in the production path", async () => {
    const source = await text("src/app/GameApp.ts");
    assert.match(source, /rendering\/gpu\/GpuWorldRenderer\.ts/);
    assert.doesNotMatch(source, /rendering\/WorldRenderer\.ts/);
  });

  test("GPU renderer selects WebGL and never acquires a Canvas2D context", async () => {
    const source = await text("src/rendering/gpu/GpuWorldRenderer.ts");
    assert.match(source, /preference:\s*['"]webgl['"]/);
    assert.match(source, /powerPreference:\s*['"]high-performance['"]/);
    assert.doesNotMatch(source, /getContext\(\s*['"]2d['"]\s*\)/);
    assert.doesNotMatch(source, /CanvasRenderingContext2D/);
  });

  test("desktop host loads local content with hardened BrowserWindow settings", async () => {
    const source = await text("desktop/main.mjs");
    assert.match(source, /loadFile\(/);
    assert.match(source, /nodeIntegration:\s*false/);
    assert.match(source, /contextIsolation:\s*true/);
    assert.match(source, /sandbox:\s*true/);
    assert.match(source, /setWindowOpenHandler/);
    assert.match(source, /will-navigate/);
  });

  test("static build vendors PixiJS and index resolves the bare module locally", async () => {
    const build = await text("scripts/build.mjs");
    const html = await text("index.html");
    assert.match(build, /pixi\.mjs/);
    assert.match(build, /node_modules[\s\S]*pixi\.js[\s\S]*dist/);
    assert.match(html, /type=['"]importmap['"]/);
    assert.match(html, /"pixi\.js"\s*:\s*"\.\/vendor\/pixi\.mjs"/);
  });

  test("package metadata exposes GPU and desktop dependencies and launch script", async () => {
    const packageJson = JSON.parse(await text("package.json")) as {
      scripts?: Record<string, string>;
      dependencies?: Record<string, string>;
      devDependencies?: Record<string, string>;
    };
    assert.match(packageJson.dependencies?.["pixi.js"] ?? "", /^8\.20\./);
    assert.match(packageJson.devDependencies?.electron ?? "", /^44\./);
    assert.equal(
      packageJson.scripts?.desktop,
      "npm run build && electron desktop/main.mjs",
    );
  });
});

describe("naming-consistency", () => {
  function flatTerrain(width = 12, height = 8): TerrainGrid {
    const cells: TerrainCell[] = Array.from({ length: width * height }, () => ({
      elevation: 0.5,
      water: false,
      buildable: true,
      biome: "grass" as const,
    }));
    return new TerrainGrid(width, height, cells);
  }

  test("LegacySimulationCore module exports a matching LegacySimulationCore symbol", () => {
    const core = new LegacySimulationCore({ terrain: flatTerrain(), seed: 77 });
    assert.equal(core.seed, 77);
  });

  test("current runtime presentation uses canonical milestone and waste terminology", async () => {
    const gameAppSource = await readFile(
      new URL("../src/app/GameApp.ts", import.meta.url),
      "utf8",
    );
    const inspectorSource = await readFile(
      new URL("../src/ui/Inspector.ts", import.meta.url),
      "utf8",
    );

    assert.match(
      gameAppSource,
      /<div class="eyebrow">Mobility &amp; Transit<\/div>/,
    );
    assert.doesNotMatch(
      gameAppSource,
      /PHASE VI · FIRMS, PRODUCTION & FREIGHT/,
    );
    assert.match(gameAppSource, /<option value="garbage">Waste<\/option>/);
    assert.doesNotMatch(
      gameAppSource,
      /<option value="garbage">Garbage<\/option>/,
    );
    assert.match(
      gameAppSource,
      /const SERVICE_DEPARTMENT_LABELS: Readonly<Record<ServiceDepartment, string>>/,
    );
    assert.match(gameAppSource, /garbage: 'Waste'/);
    assert.match(
      gameAppSource,
      /\$\{SERVICE_DEPARTMENT_LABELS\[department\]\}/,
    );

    assert.match(inspectorSource, /Waste backlog:/);
    assert.match(inspectorSource, /Waste access:/);
    assert.doesNotMatch(inspectorSource, /Garbage backlog:|Garbage access:/);
  });
});

describe("repository_policy", () => {
  test("repository policy rejects eval", () => {
    const prohibitedSource = ["ev", "al", "(1)"].join("");
    const failures = inspectSourcePolicy("src/example.ts", prohibitedSource);

    assert.ok(
      failures.some((failure: string) =>
        failure.includes("eval is prohibited"),
      ),
    );
  });

  test("repository policy rejects Function constructor", () => {
    const prohibitedSource = ["const fn = new", " Function", "(1)"].join("");
    const failures = inspectSourcePolicy("src/example.ts", prohibitedSource);

    assert.ok(
      failures.some((failure: string) =>
        failure.includes("Function constructor is prohibited"),
      ),
    );
  });

  test("repository policy preserves GameApp interpolation guard", () => {
    const failures = inspectSourcePolicy(
      "src/app/GameApp.ts",
      "const html = `<h1>${line.name}</h1>`;",
    );

    assert.ok(
      failures.some((failure: string) =>
        failure.includes("user-controlled text must be escaped"),
      ),
    );
  });

  test("repository policy rejects generated and temporary repository paths", async () => {
    const policy = (await import("../scripts/repository-policy.mjs")) as Record<
      string,
      unknown
    >;
    const inspect = policy.inspectRepositoryPathPolicy;

    assert.equal(typeof inspect, "function");
    if (typeof inspect !== "function") return;

    assert.deepEqual(inspect("dist/app.js"), [
      "dist/app.js: generated/build output must not be tracked",
    ]);
    assert.deepEqual(inspect("target/debug/prism"), [
      "target/debug/prism: generated/build output must not be tracked",
    ]);
    assert.deepEqual(inspect("test-artifacts/cpp-parity/.gitkeep"), []);
    assert.deepEqual(inspect("test-artifacts/cpp-parity/K001/example.json"), [
      "test-artifacts/cpp-parity/K001/example.json: generated/build output must not be tracked",
    ]);
    assert.deepEqual(inspect("src/cache.ts"), []);
  });

  test("repository policy rejects oversized tracked binary files", async () => {
    const policy = (await import("../scripts/repository-policy.mjs")) as Record<
      string,
      unknown
    >;
    const inspect = policy.inspectRepositoryFilePolicy;

    assert.equal(typeof inspect, "function");
    if (typeof inspect !== "function") return;

    assert.deepEqual(inspect("tmp/capture.png", 6 * 1024 * 1024), [
      "tmp/capture.png: binary file exceeds 5 MiB repository limit",
    ]);
    assert.deepEqual(inspect("assets/source/house.glb", 6 * 1024 * 1024), [
      "assets/source/house.glb: binary file exceeds 5 MiB repository limit",
    ]);
    assert.deepEqual(inspect("docs/diagram.png", 256 * 1024), []);
  });

  test("formatting contract covers supported repository text types", async () => {
    const formatter = (await import("../scripts/format-changed.mjs")) as Record<
      string,
      unknown
    >;
    const managed = formatter.isFormattingManagedPath;

    assert.equal(typeof managed, "function");
    if (typeof managed !== "function") return;

    for (const path of [
      "src/example.ts",
      "scripts/tool.mjs",
      "package.json",
      "docs/guide.md",
      ".github/workflows/ci.yml",
      ".github/workflows/ci.yaml",
    ]) {
      assert.equal(managed(path), true, path);
    }

    for (const path of [
      "tools/check.py",
      "assets/source/sheet.svg",
      ".gitignore",
    ]) {
      assert.equal(managed(path), false, path);
    }
  });

  test("markdown formatting normalizes line endings without table reflow", async () => {
    const formatter = (await import("../scripts/format-changed.mjs")) as Record<
      string,
      unknown
    >;
    const normalize = formatter.normalizeMarkdown;

    assert.equal(typeof normalize, "function");
    if (typeof normalize !== "function") return;

    const source = "| A | B |  \r\n| --- | --- |\r\n| 1 | 2 |\r\n\r\n";
    assert.equal(normalize(source), "| A | B |  \n| --- | --- |\n| 1 | 2 |\n");
  });
});
