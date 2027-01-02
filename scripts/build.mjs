import {
  access,
  copyFile,
  mkdir,
  mkdtemp,
  readdir,
  rename,
  rm,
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

async function copyStyles(root, dist) {
  const web = join(root, "engine", "prism", "web");
  for (const name of ["styles.css", "workspace.css"])
    await copyFile(join(web, name), join(dist, name));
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

function runCommand(command, args, { cwd, label, env = {} }) {
  return new Promise((resolvePromise, rejectPromise) => {
    const child = spawn(command, args, {
      cwd,
      env: { ...process.env, ...env },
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

/**
 * What the module needs that plays ticks on a thread: memory that threads share, and a standard
 * library that expects it. Rust calls this unstable, so only this build may use it. See
 * docs/adr/0007-background-ticks.md.
 */
const THREADS = {
  flags: [
    "-Ctarget-feature=+atomics",
    "-Clink-arg=--shared-memory",
    "-Clink-arg=--import-memory",
    // 4 GiB, the most there is.
    "-Clink-arg=--max-memory=4294967296",
    ...["__wasm_init_tls", "__tls_size", "__tls_align", "__tls_base"].map(
      (name) => `-Clink-arg=--export=${name}`,
    ),
  ],
  // Flags from outside would take the place of these.
  env: { RUSTC_BOOTSTRAP: "1", RUSTFLAGS: undefined },
};

/**
 * The game that players get: `engine/prism`, as WebAssembly. Once with ticks on a thread, and once
 * without, for pages that may not share memory. `start.js` picks.
 */
export async function compileRustGame(root, dist) {
  const engine = join(root, "engine", "prism");
  // Developers can have another folder for all their projects in their Cargo settings.
  const built = join(engine, "target");
  const cargo = async (args, label, env) => {
    try {
      await runCommand("cargo", args, { cwd: engine, label, env });
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
      throw new Error(
        "Building the game requires Rust. Install it from https://rustup.rs.",
        { cause: error },
      );
    }
  };
  const target = "wasm32-unknown-unknown";
  // PRF-08: CI verifies with the ci profile (thin LTO, parallel codegen);
  // releases keep the fat-LTO release profile. See engine/prism/Cargo.toml.
  const profile = process.env.CIVIC_BUILD_PROFILE || "release";
  // The bundler is built once, then both game variants compile at the same
  // time: they already use separate target folders, so nothing serialises
  // them but this script did.
  await cargo(
    ["build", "--profile", profile, "--locked", "-p", "prism-bundle"],
    "Bundler compilation",
  );
  const bundle = join(
    built,
    profile,
    process.platform === "win32" ? "prism-bundle.exe" : "prism-bundle",
  );
  const compile = async (out, targetDir, extra, env) => {
    await mkdir(out, { recursive: true });
    await cargo(
      [
        "build",
        "--profile",
        profile,
        "--locked",
        "-p",
        "prism-web",
        "--target",
        target,
        "--target-dir",
        targetDir,
        ...extra,
      ],
      "Rust compilation",
      env,
    );
    const module = join(targetDir, target, profile, "prism_web.wasm");
    await runCommand(bundle, [module, out], {
      cwd: engine,
      label: "WebAssembly bundling",
    });
  };
  const game = join(dist, "game");
  const flags = `target.${target}.rustflags=${JSON.stringify(THREADS.flags)}`;
  await Promise.all([
    compile(game, built, []),
    compile(
      join(game, "threads"),
      join(built, "threads"),
      ["-Z", "build-std=panic_abort,std", "--config", flags],
      THREADS.env,
    ),
  ]);
  const web = join(engine, "web");
  await copyFile(join(web, "index.html"), join(dist, "index.html"));
  for (const name of ["start.js", "ticks.js"])
    await copyFile(join(web, name), join(game, name));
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

/**
 * @param {string} [root]
 * @param {(root: string, dist: string) => Promise<void>} [compileGame]
 */
export async function build(
  root = repositoryRoot,
  compileGame = compileRustGame,
) {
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
    // The atlas rasteriser, styles and fonts do not depend on the Rust
    // compile, so they run beside it instead of after it (PRF-08).
    await Promise.all([
      compileGame(root, next),
      (async () => {
        await runAtlasRenderer(root, next);
        await copyRenderedSheets(root, next);
      })(),
      copyStyles(root, next),
      copyHudFonts(root, next),
    ]);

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
    await build();
  } catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exitCode = 1;
  }
}
