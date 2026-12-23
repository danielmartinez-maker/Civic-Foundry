import { execFile } from "node:child_process";
import { promisify } from "node:util";
import assert from "node:assert/strict";
import {
  mkdtemp,
  mkdir,
  readFile,
  readdir,
  rm,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test, { type TestContext } from "node:test";

import { build } from "../scripts/build.mjs";

test("Prism builds embed the selected offline WebAssembly module", async (t) => {
  const root = await fixture(t, { previous: false, failure: null });
  const wasm = join(root, "credit.wasm");
  await writeFile(wasm, Uint8Array.of(0, 97, 115, 109, 1, 0, 0, 0));
  await writeFile(join(root, "index.html"), "<body></body>");
  await build(root, wasm);
  const html = await readFile(join(root, "dist", "index.html"), "utf8");
  assert.match(
    html,
    /<script id="prism-wasm" type="application\/wasm">AGFzbQEAAAA=<\/script>/,
  );
});

async function fixture(
  t: TestContext,
  {
    previous,
    failure,
  }: { previous: boolean; failure: "compiler" | "atlas" | null },
) {
  const root = await mkdtemp(join(tmpdir(), "civic-foundry-build-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const files = {
    "index.html": "next release",
    "src/styles.css": "next css",
    "node_modules/pixi.js/dist/pixi.mjs": "fixture JS",
    "node_modules/@fontsource-variable/big-shoulders-display/files/big-shoulders-display-latin-wght-normal.woff2":
      "fixture display font",
    "node_modules/@fontsource-variable/atkinson-hyperlegible-next/files/atkinson-hyperlegible-next-latin-wght-normal.woff2":
      "fixture body font",
    "node_modules/typescript/bin/tsc": `const {mkdirSync,writeFileSync}=require('node:fs');
const {join}=require('node:path');
const arg=process.argv.indexOf('--outDir');
const out=arg < 0 ? join(process.cwd(), 'dist') : process.argv[arg+1];
mkdirSync(out,{recursive:true});
writeFileSync(join(out,'compiled.js'),'fixture JS');
process.exitCode=${failure === "compiler" ? 2 : 0};`,
    "tools/render_isometric_atlases.py": `import argparse
from pathlib import Path
p=argparse.ArgumentParser()
p.add_argument('--output-dir',type=Path,default=Path('dist/assets/atlases'))
out=p.parse_args().output_dir
out.mkdir(parents=True,exist_ok=True)
(out/'fixture.png').write_text('fixture atlas')
raise SystemExit(${failure === "atlas" ? 3 : 0})
`,
    ...(previous
      ? {
          "dist/index.html": "last good game",
          "dist/last-good.js": "retained JS",
        }
      : {}),
  };
  for (const [relative, contents] of Object.entries(files)) {
    const path = join(root, relative);
    await mkdir(dirname(path), { recursive: true });
    await writeFile(path, contents);
  }
  return root;
}

for (const failure of ["compiler", "atlas"] as const) {
  for (const previous of [true, false]) {
    test(`keeps ${previous ? "previous dist" : "dist absent"} when ${failure} fails`, async (t) => {
      const root = await fixture(t, { previous, failure });
      const before = (await readdir(root)).sort();
      await assert.rejects(
        build(root),
        failure === "compiler"
          ? /TypeScript compilation failed/
          : /Atlas generation failed/,
      );
      const dist = join(root, "dist");
      if (previous) {
        assert.deepEqual((await readdir(dist)).sort(), [
          "index.html",
          "last-good.js",
        ]);
        assert.equal(
          await readFile(join(dist, "index.html"), "utf8"),
          "last good game",
        );
      }
      assert.deepEqual((await readdir(root)).sort(), before);
    });
  }
}

test("puts the rendered sheets next to the generated ones", async (t) => {
  const root = await fixture(t, { previous: false, failure: null });
  const rendered = join(root, "assets", "rendered");
  await mkdir(rendered, { recursive: true });
  await writeFile(join(rendered, "homes.png"), "rendered homes");
  await writeFile(join(rendered, "notes.txt"), "not for the game");
  await build(root);
  assert.deepEqual((await readdir(join(root, "dist/assets/atlases"))).sort(), [
    "fixture.png",
    "homes.png",
  ]);
});

for (const previous of [true, false]) {
  test(`promotes all outputs on a successful ${previous ? "update" : "clean build"}`, async (t) => {
    const root = await fixture(t, { previous, failure: null });
    await build(root);
    const dist = join(root, "dist");
    assert.equal(
      await readFile(join(dist, "index.html"), "utf8"),
      "next release",
    );
    assert.equal(
      await readFile(join(dist, "compiled.js"), "utf8"),
      "fixture JS",
    );
    assert.equal(
      await readFile(join(dist, "assets/atlases/fixture.png"), "utf8"),
      "fixture atlas",
    );
    await assert.rejects(readFile(join(dist, "last-good.js")), {
      code: "ENOENT",
    });
  });
}

import {
  evaluateHardwareProfile,
  formatHardwareAdvisory,
} from "../desktop/hardware-tiers.mjs";

const GiB = 1024 ** 3;
const accelerated = { webgl2: "enabled" };

test("hardware profile classifies the exact provisional minimum and recommended boundaries", () => {
  const minimum = evaluateHardwareProfile({
    totalMemoryBytes: 8 * GiB,
    logicalCpuCount: 4,
    gpuFeatureStatus: accelerated,
  });
  const recommended = evaluateHardwareProfile({
    totalMemoryBytes: 16 * GiB,
    logicalCpuCount: 8,
    gpuFeatureStatus: accelerated,
  });
  assert.equal(minimum.tier, "baseline");
  assert.equal(minimum.memoryGiB, 8);
  assert.equal(minimum.logicalCpuCount, 4);
  assert.equal(minimum.webgl2, "accelerated");
  assert.equal(recommended.tier, "recommended");
});

test("hardware profile reports insufficient RAM, CPU threads, or software WebGL2 without rejecting startup", () => {
  const lowMemory = evaluateHardwareProfile({
    totalMemoryBytes: 7 * GiB,
    logicalCpuCount: 8,
    gpuFeatureStatus: accelerated,
  });
  const lowCpu = evaluateHardwareProfile({
    totalMemoryBytes: 16 * GiB,
    logicalCpuCount: 3,
    gpuFeatureStatus: accelerated,
  });
  const softwareGpu = evaluateHardwareProfile({
    totalMemoryBytes: 16 * GiB,
    logicalCpuCount: 8,
    gpuFeatureStatus: { webgl2: "unavailable_software" },
  });
  assert.equal(lowMemory.tier, "below-baseline");
  assert.equal(lowCpu.tier, "below-baseline");
  assert.equal(softwareGpu.tier, "below-baseline");
  assert.equal(softwareGpu.webgl2, "software-or-disabled");
  assert.ok(
    softwareGpu.reasons.some((reason: string) => reason.includes("WebGL2")),
  );
});

test("hardware profile treats incomplete or invalid diagnostics as unverified, never recommended", () => {
  const missingGpu = evaluateHardwareProfile({
    totalMemoryBytes: 32 * GiB,
    logicalCpuCount: 16,
    gpuFeatureStatus: {},
  });
  const invalid = evaluateHardwareProfile({
    totalMemoryBytes: -1,
    logicalCpuCount: 0,
    gpuFeatureStatus: { webgl2: "enabled" },
  });
  const missingAll = evaluateHardwareProfile({});
  assert.equal(missingGpu.tier, "unverified");
  assert.equal(invalid.tier, "unverified");
  assert.equal(missingAll.tier, "unverified");
  assert.equal(invalid.memoryGiB, null);
  assert.equal(invalid.logicalCpuCount, null);
  assert.deepEqual(missingAll, evaluateHardwareProfile({}));
});

test("hardware advisory communicates measurements and provisional limits without a performance promise", () => {
  const result = evaluateHardwareProfile({
    totalMemoryBytes: 6 * GiB,
    logicalCpuCount: 4,
    gpuFeatureStatus: accelerated,
  });
  const advisory = formatHardwareAdvisory(result);
  assert.match(advisory, /6\.0 GiB/);
  assert.match(advisory, /below baseline/i);
  assert.match(advisory, /provisional/i);
  assert.match(advisory, /not an FPS guarantee/i);
  assert.doesNotMatch(advisory, /undefined|NaN/);
});

test("Electron desktop exposes a nonblocking, dismissible hardware advisory", async () => {
  const source = await readFile(
    new URL("../desktop/main.mjs", import.meta.url),
    "utf8",
  );
  assert.match(source, /from ["']node:os["']/);
  assert.match(source, /evaluateHardwareProfile/);
  assert.match(source, /getGPUFeatureStatus/);
  assert.match(source, /gpu-info-update/);
  assert.match(source, /executeJavaScript/);
  assert.match(source, /hardwareAdvisoryScript/);
  const renderer = await readFile(
    new URL("../desktop/hardware-tiers.mjs", import.meta.url),
    "utf8",
  );
  assert.match(renderer, /textContent/);
  assert.match(renderer, /aria-label/);
  assert.match(renderer, /Dismiss/);
  assert.doesNotMatch(renderer, /innerHTML/);
  assert.doesNotMatch(source, /showMessageBoxSync/);
});

test("a machine narrowly below baseline is not rounded up to the baseline display", () => {
  const report = evaluateHardwareProfile({
    totalMemoryBytes: 8 * GiB - 1,
    logicalCpuCount: 4,
    gpuFeatureStatus: accelerated,
  });
  assert.equal(report.tier, "below-baseline");
  assert.ok(report.memoryGiB !== null && report.memoryGiB < 8);
  assert.match(formatHardwareAdvisory(report), /7\.9 GiB/);
});

test("all documented accelerated Electron WebGL2 statuses are recognized", () => {
  for (const status of [
    "enabled",
    "enabled_on",
    "enabled_force",
    "enabled_force_on",
  ]) {
    const result = evaluateHardwareProfile({
      totalMemoryBytes: 16 * GiB,
      logicalCpuCount: 8,
      gpuFeatureStatus: { webgl2: status },
    });
    assert.equal(result.webgl2, "accelerated", status);
    assert.equal(result.tier, "recommended", status);
  }
  const readback = evaluateHardwareProfile({
    totalMemoryBytes: 16 * GiB,
    logicalCpuCount: 8,
    gpuFeatureStatus: { webgl2: "enabled_readback" },
  });
  assert.equal(readback.webgl2, "accelerated-reduced");
  assert.equal(readback.tier, "baseline");
});

test("Electron defers GPU classification until the GPU information event", async () => {
  const source = await readFile(
    new URL("../desktop/main.mjs", import.meta.url),
    "utf8",
  );
  assert.match(source, /let gpuInfoReady = false/);
  assert.match(source, /gpuInfoReady = true/);
  assert.match(source, /gpuInfoReady \? app\.getGPUFeatureStatus\(\) : \{\}/);
});

const desktopUrl = new URL("../desktop/main.mjs", import.meta.url).href;

const exec = promisify(execFile);
const electronHarness = `
import {registerHooks} from 'node:module';
const mock=\`import {EventEmitter} from 'node:events';
export const state={shown:0,dialogs:[],exitCode:null,quits:0};
export const app=Object.assign(new EventEmitter(),{
  isPackaged:true,getVersion:()=> 'test',requestSingleInstanceLock:()=>true,
  setAppUserModelId:()=>{},enableSandbox:()=>{},whenReady:()=>Promise.resolve(),
  getGPUFeatureStatus:()=>({}),exit:code=>{state.exitCode=code},quit:()=>{state.quits++}
});
export class BrowserWindow extends EventEmitter{
  webContents=new EventEmitter();
  constructor(){
    super();
    Object.assign(this.webContents,{
      setWindowOpenHandler:()=>{},isLoadingMainFrame:()=>false,
      executeJavaScript:async()=>({canvas:true,controls:1,assetsReady:true,assetStats:{terrainSprites:1},assetDiagnostics:[]})
    });
  }
  show(){state.shown++}
  isDestroyed(){return false}
  async loadFile(){
    const mode=process.env.CF_PLATFORM_DESKTOP_EVENT;
    if(mode==='asset-failure')throw Error('ERR_FILE_NOT_FOUND');
    this.emit('ready-to-show');
    this.webContents.emit('did-finish-load');
    if(mode==='renderer-gone'){
      this.webContents.emit('render-process-gone',{}, {reason:'crashed'});
    }
  }
}
export const Menu={setApplicationMenu:()=>{}};
export const dialog={showErrorBox:(title,content)=>state.dialogs.push({title,content})};
\`;
const mockUrl='data:text/javascript,'+encodeURIComponent(mock);
registerHooks({resolve(spec,context,next){return spec==='electron'?{url:mockUrl,shortCircuit:true}:next(spec,context)}});
await import(process.env.CF_PLATFORM_ELECTRON_URL);
await new Promise(resolve=>setImmediate(resolve));
const {state}=await import(mockUrl);
console.log('CF_PLATFORM_RESULT '+JSON.stringify(state));
`;

for (const smoke of [false, true]) {
  for (const mode of ["success", "asset-failure", "renderer-gone"]) {
    test(`Electron ${smoke ? "smoke" : "normal startup"} handles ${mode}`, async () => {
      const { stdout } = await exec(
        process.execPath,
        ["--input-type=module", "-e", electronHarness],
        {
          env: {
            ...process.env,
            CIVIC_FOUNDRY_SMOKE: smoke ? "1" : "0",
            CF_PLATFORM_DESKTOP_EVENT: mode,
            CF_PLATFORM_ELECTRON_URL: desktopUrl,
          },
          timeout: 5000,
        },
      );
      const result = stdout.match(/^CF_PLATFORM_RESULT (.+)$/m)?.[1];
      assert.ok(result, stdout);
      const state = JSON.parse(result) as {
        shown: number;
        dialogs: { title: string; content: string }[];
        exitCode: number | null;
        quits: number;
      };
      if (smoke) {
        assert.deepEqual(state.dialogs, []);
        assert.equal(state.exitCode, mode === "success" ? 0 : 1, stdout);
        assert.match(
          stdout,
          new RegExp("DESKTOP_SMOKE_" + (mode === "success" ? "PASS" : "FAIL")),
        );
      } else if (mode === "success") {
        assert.equal(state.shown, 1);
        assert.deepEqual(state.dialogs, []);
        assert.equal(state.quits, 0);
      } else {
        assert.equal(state.shown, mode === "renderer-gone" ? 1 : 0);
        assert.equal(state.dialogs.length, 1);
        const [dialog] = state.dialogs;
        assert.ok(dialog);
        assert.match(dialog.content, /reopen|start Civic Foundry again/i);
        assert.equal(state.quits, 1);
      }
    });
  }
}
