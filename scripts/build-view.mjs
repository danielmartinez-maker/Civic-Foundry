/**
 * Builds the page that shows a city in 3D into `dist/view`. Run `npm run build` first.
 * It is a preview: the game itself does not open it.
 */
import { access, copyFile, mkdir, rm } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const engine = join(root, "engine", "prism");
const built = process.env.CARGO_TARGET_DIR ?? join(engine, "target");
const target = "wasm32-unknown-unknown";

function cargo(...args) {
  const { status, error } = spawnSync("cargo", args, {
    cwd: engine,
    stdio: "inherit",
  });
  if (error?.code === "ENOENT")
    throw new Error("Install Rust from https://rustup.rs first.");
  if (status !== 0) throw new Error(`cargo ${args[0]} failed`);
}

await access(join(root, "dist", "index.html")).catch(() => {
  throw new Error("There is no build of the game. Run `npm run build` first.");
});
// PRF-08: CI verifies with the ci profile; releases keep fat LTO.
const profile = process.env.CIVIC_BUILD_PROFILE || "release";
cargo(
  "build",
  "-p",
  "prism-view",
  "--features",
  "page",
  "--target",
  target,
  "--profile",
  profile,
  "--locked",
  "--target-dir",
  built,
);
const out = join(root, "dist", "view");
await rm(out, { recursive: true, force: true });
await mkdir(out);
const module = join(built, target, profile, "prism_view.wasm");
cargo(
  "run",
  "--quiet",
  "--profile",
  profile,
  "--locked",
  "-p",
  "prism-bundle",
  "--",
  module,
  out,
);
const page = join(engine, "view");
await copyFile(join(page, "page.html"), join(out, "index.html"));
await copyFile(join(page, "start.js"), join(out, "start.js"));
console.log("Built dist/view.");
