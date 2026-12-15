// Renames legacy branches to the standard names in docs/repository/branch-rename-map.json.
// Dry run by default; pass --apply to perform the renames with the GitHub CLI (`gh`).
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const repo =
  process.env.CIVIC_FOUNDRY_REPO ?? "danielmartinez-maker/Civic-Foundry";
const apply = process.argv.includes("--apply");
const mapPath = fileURLToPath(
  new URL("../../docs/repository/branch-rename-map.json", import.meta.url),
);
const { renames } = JSON.parse(readFileSync(mapPath, "utf8"));

function gh(args) {
  return execFileSync("gh", args, {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  }).trim();
}

function branchSha(name) {
  try {
    return gh([
      "api",
      `repos/${repo}/branches/${encodeURIComponent(name)}`,
      "--jq",
      ".commit.sha",
    ]);
  } catch {
    return null;
  }
}

let renamed = 0;
let skipped = 0;
let failed = 0;
for (const [oldName, newName] of Object.entries(renames)) {
  const oldSha = branchSha(oldName);
  const newSha = branchSha(newName);
  if (!oldSha) {
    console.log(
      `skip   ${oldName} (not found${newSha ? `; ${newName} exists` : ""})`,
    );
    skipped += 1;
    continue;
  }
  if (newSha && newSha !== oldSha) {
    console.error(
      `CONFLICT ${oldName} -> ${newName}: both exist at different commits; resolve by hand`,
    );
    failed += 1;
    continue;
  }
  const action = newSha ? "dedupe" : "rename";
  console.log(`${action} ${oldName} -> ${newName}`);
  if (!apply) continue;
  try {
    if (newSha) {
      gh(["api", "-X", "DELETE", `repos/${repo}/git/refs/heads/${oldName}`]);
    } else {
      gh([
        "api",
        "-X",
        "POST",
        `repos/${repo}/branches/${encodeURIComponent(oldName)}/rename`,
        "-f",
        `new_name=${newName}`,
      ]);
    }
    renamed += 1;
  } catch (error) {
    console.error(
      `FAILED ${oldName}: ${String(error.stderr ?? error.message).trim()}`,
    );
    failed += 1;
  }
}
console.log(
  `${apply ? "applied" : "planned"}: ${apply ? renamed : Object.keys(renames).length - skipped - failed}, skipped: ${skipped}, failed/conflicts: ${failed}`,
);
if (!apply) console.log("Dry run only. Re-run with --apply to rename.");
process.exitCode = failed > 0 ? 1 : 0;
