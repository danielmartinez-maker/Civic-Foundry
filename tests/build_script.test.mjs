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
import test from "node:test";

import { build, compileRustGame } from "../scripts/build.mjs";

const skip = process.platform === "win32" && "the stand-in is a shell script";

test("the game that players get is the one in Rust", { skip }, async (t) => {
  const root = await fixture(t, { previous: false, failure: null });
  const files = {
    // Stands for Rust, and notes what it is asked to do.
    "bin/cargo": `#!/bin/sh
echo "$1 $PWD unstable=$RUSTC_BOOTSTRAP $*" >> "${root}/cargo.log"
case "$*" in *prism-bundle*)
  for profile in release ci; do
    mkdir -p "target/$profile"
    printf '#!/bin/sh\\necho module > "$2/prism_web.js"\\n' > "target/$profile/prism-bundle"
    chmod +x "target/$profile/prism-bundle"
  done;;
esac
`,
  };
  for (const [relative, contents] of Object.entries(files)) {
    const path = join(root, relative);
    await mkdir(dirname(path), { recursive: true });
    await writeFile(path, contents, { mode: 0o755 });
  }
  const { PATH } = process.env;
  t.after(() => {
    process.env.PATH = PATH;
  });
  process.env.PATH = `${join(root, "bin")}:${PATH}`;
  await build(root);
  const made = (path) => readFile(join(root, "dist", path), "utf8");
  assert.equal(await made("index.html"), "next release");
  assert.equal(await made("game/start.js"), "fixture start");
  assert.equal(await made("game/prism_web.js"), "module\n");
  assert.equal(await made("styles.css"), "next css");
  assert.equal(await made("assets/atlases/fixture.png"), "fixture atlas");
  const steps = await readFile(join(root, "cargo.log"), "utf8");
  const lines = steps.trimEnd().split("\n");
  // The bundler builds once, then both variants compile in parallel (PRF-08),
  // so the two game builds may log in either order.
  assert.deepEqual(
    lines.map((line) => line.split(" ")[0]),
    ["build", "build", "build"],
  );
  assert.ok(lines[0].includes("-p prism-bundle"));
  for (const line of lines) assert.match(line, /engine\/prism unstable=/);
  const own = join(root, "engine/prism/target");
  for (const folder of [own, join(own, "threads")])
    assert.ok(
      lines.some((line) => line.includes(`--target-dir ${folder}`)),
      folder,
    );
  // Only the module with a thread needs what Rust calls unstable.
  assert.equal(lines.filter((line) => line.includes("unstable=1")).length, 1);
  assert.equal(
    lines.filter((line) => line.includes("-Z build-std=panic_abort,std"))
      .length,
    1,
  );
  assert.equal(await made("game/threads/prism_web.js"), "module\n");
  assert.equal(await made("game/ticks.js"), "fixture ticks");
});

test("says what is missing without Rust", async (t) => {
  const root = await fixture(t, { previous: false, failure: null });
  await mkdir(join(root, "engine/prism"), { recursive: true });
  const { PATH } = process.env;
  t.after(() => {
    process.env.PATH = PATH;
  });
  process.env.PATH = root;
  await assert.rejects(compileRustGame(root, root), /requires Rust/);
});

async function fixture(t, { previous, failure }) {
  const root = await mkdtemp(join(tmpdir(), "civic-foundry-build-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const files = {
    "engine/prism/web/index.html": "next release",
    "engine/prism/web/start.js": "fixture start",
    "engine/prism/web/ticks.js": "fixture ticks",
    "engine/prism/web/styles.css": "next css",
    "engine/prism/web/workspace.css": "next workspace",
    "node_modules/@fontsource-variable/big-shoulders-display/files/big-shoulders-display-latin-wght-normal.woff2":
      "fixture display font",
    "node_modules/@fontsource-variable/atkinson-hyperlegible-next/files/atkinson-hyperlegible-next-latin-wght-normal.woff2":
      "fixture body font",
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

/** Stands for the Rust compiler. */
const compiler = (failure) => async (root, dist) => {
  await writeFile(join(dist, "index.html"), "next release");
  await writeFile(join(dist, "compiled.js"), "fixture JS");
  if (failure === "compiler") throw new Error("fixture compilation failed");
};

for (const failure of ["compiler", "atlas"]) {
  for (const previous of [true, false]) {
    test(`keeps ${previous ? "previous dist" : "dist absent"} when ${failure} fails`, async (t) => {
      const root = await fixture(t, { previous, failure });
      const before = (await readdir(root)).sort();
      await assert.rejects(
        build(root, compiler(failure)),
        failure === "compiler"
          ? /fixture compilation failed/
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
  await build(root, compiler(null));
  assert.deepEqual((await readdir(join(root, "dist/assets/atlases"))).sort(), [
    "fixture.png",
    "homes.png",
  ]);
});

for (const previous of [true, false]) {
  test(`promotes all outputs on a successful ${previous ? "update" : "clean build"}`, async (t) => {
    const root = await fixture(t, { previous, failure: null });
    await build(root, compiler(null));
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
  assert.ok(softwareGpu.reasons.some((reason) => reason.includes("WebGL2")));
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
export const state={shown:0,copies:[],dialogs:[],exitCode:null,quits:0,switches:[]};
export const app=Object.assign(new EventEmitter(),{
  commandLine:{appendSwitch:name=>state.switches.push(name)},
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
      executeJavaScript:async()=>({canvas:true,controls:1,sheets:3,isLoading:false,frames:1,hasThread:true})
    });
  }
  show(){state.shown++}
  isDestroyed(){return false}
  async loadFile(){
    const mode=process.env.CF_PLATFORM_DESKTOP_EVENT;
    if(mode==='asset-failure')throw Error('ERR_FILE_NOT_FOUND /private/user/city');
    this.emit('ready-to-show');
    this.webContents.emit('did-finish-load');
    if(mode==='renderer-gone'){
      this.webContents.emit('render-process-gone',{}, {reason:process.env.CF_TEST_REASON || 'crashed'});
    }
  }
}
export const Menu={setApplicationMenu:()=>{}};
export const clipboard={writeText:text=>{
  if(process.env.CF_TEST_COPY==='fail')throw Error('busy');
  state.copies.push(text);
}};
export const dialog={
  showMessageBox:async options=>{
    state.dialogs.push(options);
    if(process.env.CF_TEST_COPY==="dialog-error")throw Error("dialog unavailable");
    return {response:process.env.CF_TEST_COPY==="close"?0:1};
  },
  showErrorBox:(title,content)=>state.dialogs.push({title,content})};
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
            CF_TEST_COPY: "copy",
            CF_TEST_REASON: "crashed",
            CF_PLATFORM_ELECTRON_URL: desktopUrl,
          },
          timeout: 5000,
        },
      );
      const result = stdout.match(/^CF_PLATFORM_RESULT (.+)$/m)?.[1];
      assert.ok(result, stdout);
      const state = JSON.parse(result);
      assert.deepEqual(state.switches, [
        "force_high_performance_gpu",
        "enable-features",
      ]);

      if (smoke || mode === "success") assert.deepEqual(state.copies, []);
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
        assert.match(dialog.message, /reopen/i);
        assert.deepEqual(dialog.buttons, ["Close", "Copy report and close"]);
        assert.equal(dialog.defaultId, 0);
        assert.equal(dialog.cancelId, 0);
        const reason =
          mode === "renderer-gone"
            ? "Renderer stopped (crashed)"
            : "Game files failed to load";
        const report = [
          "Civic Foundry test (packaged)",
          process.platform + " " + process.arch,
          "Electron " + (process.versions.electron ?? "unknown"),
          reason,
        ].join("\n");
        assert.equal(dialog.detail, report);
        assert.deepEqual(state.copies, [report]);
        assert.equal(state.quits, 1);
      }
    });
  }
}

for (const choice of ["close", "fail", "dialog-error"]) {
  test(`Desktop handles ${choice} with an unknown renderer reason`, async () => {
    const { stdout } = await exec(
      process.execPath,
      ["--input-type=module", "-e", electronHarness],
      {
        env: {
          ...process.env,
          CIVIC_FOUNDRY_SMOKE: "0",
          CF_PLATFORM_DESKTOP_EVENT: "renderer-gone",
          CF_PLATFORM_ELECTRON_URL: desktopUrl,
          CF_TEST_COPY: choice,
          CF_TEST_REASON: "/private/user/city",
        },
        timeout: 5000,
      },
    );
    const state = JSON.parse(stdout.match(/^CF_PLATFORM_RESULT (.+)$/m)[1]);
    assert.deepEqual(state.copies, []);
    assert.equal(state.quits, 1);
    assert.match(state.dialogs[0].detail, /Renderer stopped \(unknown\)$/);
    assert.doesNotMatch(JSON.stringify(state.dialogs), /private/);
    assert.equal(state.dialogs.length, choice === "close" ? 1 : 2);
    if (choice === "dialog-error")
      assert.match(state.dialogs[1].content, /Reopen/);
    if (choice === "fail")
      assert.match(state.dialogs[1].content, /could not copy/i);
  });
}
