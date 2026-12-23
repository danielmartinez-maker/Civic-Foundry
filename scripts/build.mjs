import {
  access,
  copyFile,
  mkdir,
  mkdtemp,
  readFile,
  readdir,
  rename,
  rm,
  writeFile,
} from "node:fs/promises";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { spawn } from "node:child_process";

const repositoryRoot = fileURLToPath(new URL("..", import.meta.url));

async function pathExists(path) {
  try {
    await access(path);
    return true;
  } catch {
    return false;
  }
}

async function copyStaticFiles(root, dist) {
  const workspace = join(root, "src", "workspace.css");
  if (await pathExists(workspace)) {
    await copyFile(workspace, join(dist, "workspace.css"));
  }
  await copyFile(join(root, "index.html"), join(dist, "index.html"));
  await copyFile(join(root, "src", "styles.css"), join(dist, "styles.css"));
}

async function copyOptionalVendorFiles(root, dist) {
  const vendor = join(dist, "vendor");
  await mkdir(vendor, { recursive: true });

  const clipperSource = join(
    root,
    "node_modules",
    "clipper2-ts",
    "dist",
    "clipper2.min.mjs",
  );
  if (await pathExists(clipperSource)) {
    await copyFile(clipperSource, join(vendor, "clipper2.min.mjs"));
  }

  const pixiSource = join(root, "node_modules", "pixi.js", "dist", "pixi.mjs");
  if (!(await pathExists(pixiSource))) {
    throw new Error(
      "PixiJS browser runtime is missing; run npm ci before building.",
    );
  }
  await copyFile(pixiSource, join(vendor, "pixi.mjs"));
}

// HUD typefaces (OFL-1.1) ship inside dist so the offline desktop app never fetches fonts.
const HUD_FONTS = [
  [
    "@fontsource-variable/big-shoulders-display",
    "big-shoulders-display-latin-wght-normal.woff2",
  ],
  [
    "@fontsource-variable/atkinson-hyperlegible-next",
    "atkinson-hyperlegible-next-latin-wght-normal.woff2",
  ],
];

async function copyHudFonts(root, dist) {
  const fonts = join(dist, "fonts");
  await mkdir(fonts, { recursive: true });
  for (const [pkg, file] of HUD_FONTS) {
    const source = join(root, "node_modules", ...pkg.split("/"), "files", file);
    if (!(await pathExists(source))) {
      throw new Error(
        `HUD font ${pkg} is missing; run npm ci before building.`,
      );
    }
    await copyFile(source, join(fonts, file));
  }
}

/** Sheets rendered with Blender, which the build itself does not need. */
async function copyRenderedSheets(root, dist) {
  const rendered = join(root, "assets", "rendered");
  if (!(await pathExists(rendered))) return;
  for (const name of await readdir(rendered))
    if (name.endsWith(".png"))
      await copyFile(
        join(rendered, name),
        join(dist, "assets", "atlases", name),
      );
}

function runCommand(command, args, { cwd, label }) {
  return new Promise((resolvePromise, rejectPromise) => {
    const child = spawn(command, args, {
      cwd,
      stdio: "inherit",
      shell: false,
    });

    child.on("error", rejectPromise);
    child.on("exit", (code, signal) => {
      if (code === 0) {
        resolvePromise();
        return;
      }

      const detail = signal
        ? `signal ${signal}`
        : `exit code ${code ?? "unknown"}`;
      rejectPromise(new Error(`${label} failed with ${detail}`));
    });
  });
}

async function runTypeScriptCompiler(root, dist) {
  const compiler = join(root, "node_modules", "typescript", "bin", "tsc");
  await runCommand(
    process.execPath,
    [compiler, "-p", join(root, "tsconfig.json"), "--outDir", dist],
    {
      cwd: root,
      label: "TypeScript compilation",
    },
  );
}

async function runAtlasRenderer(root, dist) {
  const script = join(root, "tools", "render_isometric_atlases.py");
  const atlasArgs = [script, "--output-dir", join(dist, "assets", "atlases")];
  const candidates =
    process.platform === "win32"
      ? [
          ["python", atlasArgs],
          ["py", ["-3", ...atlasArgs]],
        ]
      : [
          ["python3", atlasArgs],
          ["python", atlasArgs],
        ];

  let lastMissingCommandError = null;
  for (const [command, args] of candidates) {
    try {
      await runCommand(command, args, { cwd: root, label: "Atlas generation" });
      return;
    } catch (error) {
      if (
        error &&
        typeof error === "object" &&
        "code" in error &&
        error.code === "ENOENT"
      ) {
        lastMissingCommandError = error;
        continue;
      }
      throw error;
    }
  }

  throw new Error("Atlas generation requires Python 3 on PATH.", {
    cause: lastMissingCommandError ?? undefined,
  });
}

/** @param {string} [root] @param {string} [prismPath] */
export async function build(root = repositoryRoot, prismPath) {
  root = resolve(root);
  const dist = join(root, "dist");
  // Both renames stay on the same filesystem. Nothing touches the last good
  // build until the compiler, copies, atlas validation and rasterization pass.
  const stage = await mkdtemp(join(root, ".dist-build-"));
  const next = join(stage, "next");
  const previous = join(stage, "previous");
  let preserveBackup = false;
  try {
    await mkdir(next);
    await runTypeScriptCompiler(root, next);
    await copyStaticFiles(root, next);
    if (prismPath) {
      const bytes = await readFile(prismPath);
      await WebAssembly.compile(bytes);
      const index = join(next, "index.html");
      const html = await readFile(index, "utf8");
      const payload = `<script id="prism-wasm" type="application/wasm">${bytes.toString("base64")}</script>`;
      await writeFile(index, html.replace("</body>", payload + "</body>"));
    }
    await copyOptionalVendorFiles(root, next);
    await copyHudFonts(root, next);
    await runAtlasRenderer(root, next);
    await copyRenderedSheets(root, next);

    let hadPrevious = false;
    try {
      await rename(dist, previous);
      hadPrevious = true;
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
    }
    try {
      await rename(next, dist);
    } catch (promotionError) {
      if (hadPrevious) {
        try {
          await rename(previous, dist);
        } catch (restoreError) {
          preserveBackup = true;
          throw new AggregateError(
            [promotionError, restoreError],
            `Could not restore dist; previous build remains at ${previous}`,
          );
        }
      }
      throw promotionError;
    }
  } finally {
    if (!preserveBackup) {
      try {
        await rm(stage, { recursive: true, force: true });
      } catch (error) {
        // Cleanup cannot invalidate the promoted build or hide a build error.
        console.warn(
          `Could not remove build staging at ${stage}: ${String(error)}`,
        );
      }
    }
  }
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  try {
    const prism = process.argv.includes("--prism")
      ? join(
          repositoryRoot,
          "engine/prism/target/wasm32-unknown-unknown/release/prism_game.wasm",
        )
      : undefined;
    await build(repositoryRoot, prism);
  } catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exitCode = 1;
  }
}
