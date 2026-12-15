// Launches the desktop app (development Electron, or a packaged executable passed as the
// first argument) in smoke mode and fails unless the game shell and world canvas load cleanly.
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const require = createRequire(import.meta.url);
const packagedExecutable = process.argv[2];
const command = packagedExecutable ?? require("electron");
const args = packagedExecutable ? [] : [root];
if (process.platform === "linux") args.push("--no-sandbox");

const child = spawn(command, args, {
  cwd: root,
  env: { ...process.env, CIVIC_FOUNDRY_SMOKE: "1" },
  stdio: ["ignore", "pipe", "inherit"],
});
let output = "";
child.stdout.on("data", (chunk) => {
  output += chunk;
  process.stdout.write(chunk);
});
const timer = setTimeout(() => {
  console.error("desktop smoke timed out");
  child.kill();
}, 60_000);
child.on("exit", (code) => {
  clearTimeout(timer);
  const passed =
    code === 0 && output.includes("CIVIC_FOUNDRY_DESKTOP_SMOKE_PASS");
  if (!passed) console.error(`desktop smoke failed (exit ${code})`);
  process.exitCode = passed ? 0 : 1;
});
