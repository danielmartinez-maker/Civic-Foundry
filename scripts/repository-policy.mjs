import { execFile } from "node:child_process";
import { readFile, stat } from "node:fs/promises";
import { extname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);
const root = fileURLToPath(new URL("..", import.meta.url));
const maxTrackedBinaryBytes = 5 * 1024 * 1024;
// Frozen history: format 1 replaced the V-numbered saves, of which V31-V34 were
// allocated through this registry.
const saveAllocationBaselineFormat = 1;
const legacyAllocatedVersions = [31, 32, 33, 34];

const forbiddenTrackedPrefixes = [
  "dist/",
  "target/",
  "node_modules/",
  "coverage/",
  "test-artifacts/",
  ".tmp/",
  ".cache/",
  "playwright-report/",
];

const forbiddenTrackedSegments = ["/__pycache__/", "/.pytest_cache/"];
// Documents about the game as it is now. Others tell of older versions, too.
const currentDocuments = new Set([
  "AGENTS.md",
  "CLAUDE.md",
  "CONTRIBUTING.md",
  "README.md",
  "docs/ARCHITECTURE.md",
  "docs/ENGINEERING_STANDARDS.md",
  "docs/PERFORMANCE_BUDGETS.md",
  "docs/SIMULATION.md",
  "docs/TESTING.md",
  "docs/TEST_MATRIX.md",
]);
const allowedTrackedPaths = new Set(["test-artifacts/cpp-parity/.gitkeep"]);
const binaryExtensions = new Set([
  ".bin",
  ".blend",
  ".fbx",
  ".gif",
  ".glb",
  ".gltf",
  ".jpeg",
  ".jpg",
  ".mov",
  ".mp3",
  ".mp4",
  ".obj",
  ".ogg",
  ".png",
  ".wav",
  ".webp",
  ".zip",
]);

export function inspectSaveAllocationPolicy(
  registry,
  envelope,
  packageVersion,
  roadmap,
) {
  const failures = [];
  const fail = (message) => failures.push(`Save allocation: ${message}`);
  const isRecord = (value) =>
    value !== null && typeof value === "object" && !Array.isArray(value);
  if (
    !isRecord(envelope) ||
    !Number.isSafeInteger(envelope.saveFormat) ||
    envelope.saveFormat < 1
  ) {
    fail("invalid live serializer envelope");
    return failures;
  }
  const current = envelope.saveFormat;
  if (
    typeof envelope.savedWith !== "string" ||
    !/^\d+\.\d+\.\d+$/u.test(envelope.savedWith) ||
    envelope.savedWith !== packageVersion
  ) {
    fail(
      "package version must be a plain x.y.z that matches GAME_VERSION in Rust",
    );
  }
  if (
    !isRecord(registry) ||
    registry.schemaVersion !== 2 ||
    registry.baselineFormat !== saveAllocationBaselineFormat ||
    registry.baselineFormat > current ||
    !Array.isArray(registry.allocations) ||
    !Array.isArray(registry.legacyAllocations)
  ) {
    fail("invalid registry schema or baseline");
    return failures;
  }
  if (
    registry.legacyAllocations.length !== legacyAllocatedVersions.length ||
    registry.legacyAllocations.some(
      (entry, index) =>
        !isRecord(entry) ||
        entry.version !== legacyAllocatedVersions[index] ||
        entry.state !== "landed",
    )
  ) {
    fail("legacy allocations V31 through V34 must be kept as landed history");
  }
  const currentRows = [];
  const historyRows = [];
  let section = "";
  let inClaimProtocol = false;
  let fence;
  for (const line of typeof roadmap === "string"
    ? roadmap.split(/\r?\n/u)
    : []) {
    const marker = /^ {0,3}(`{3,}|~{3,})/u.exec(line)?.[1];
    if (fence) {
      if (
        marker?.[0] === fence[0] &&
        marker.length >= fence.length &&
        line.trim() === marker
      )
        fence = undefined;
      continue;
    }
    if (marker) {
      fence = marker;
      continue;
    }
    if (/^## /u.test(line)) {
      inClaimProtocol = line === "## 3. Mandatory five-digit claim protocol";
      section = line === "## 8. Claim history (append-only)" ? "history" : "";
    }
    if (inClaimProtocol && line === "### Register schema") section = "register";
    if (!line.startsWith("| ")) continue;
    const row = line
      .split("|")
      .slice(1, -1)
      .map((cell) => cell.trim());
    if (section === "register" && row.length === 8) currentRows.push(row);
    if (section === "history" && row.length === 7) historyRows.push(row);
  }
  const activeStates = new Set(["CLAIMED", "IN_PROGRESS", "REVIEW", "BLOCKED"]);
  const liveFormats = new Set();
  const landed = [];
  let reserved = 0;
  for (const [index, entry] of registry.allocations.entries()) {
    if (
      !isRecord(entry) ||
      !Number.isSafeInteger(entry.format) ||
      entry.format <= registry.baselineFormat ||
      typeof entry.taskId !== "string" ||
      !/^[A-Z]+-\d+(?:-[A-Z0-9]+)*$/u.test(entry.taskId) ||
      typeof entry.pin !== "string" ||
      !/^[1-9]\d{4}$/u.test(entry.pin) ||
      typeof entry.branch !== "string" ||
      !/^(?:feature|fix|docs|chore|claude|cursor)\/\S+$/u.test(entry.branch) ||
      !["reserved", "landed", "released"].includes(entry.state) ||
      typeof entry.reason !== "string" ||
      entry.reason.trim().length === 0
    ) {
      fail(`invalid allocation at index ${index}`);
      continue;
    }
    if (entry.rule !== 1 && entry.rule !== 2)
      fail(
        `allocation for format ${entry.format} must name rule 1 or 2 from docs/SAVE_FORMAT.md`,
      );
    const currentClaim = currentRows.find(
      (row) =>
        row.length === 8 &&
        row[0] === entry.taskId &&
        row[2] === entry.pin &&
        row[5] === entry.branch,
    );
    const archivedClaim = historyRows.some(
      (row) =>
        row.length === 7 &&
        row[0] === entry.taskId &&
        row[1] === entry.pin &&
        /\b(?:DONE|COMPLETED|RELEASED|SUPERSEDED)\b/iu.test(row[5]),
    );
    if (entry.state === "reserved") {
      reserved += 1;
      if (entry.format !== current + 1)
        fail(
          `reservation for format ${entry.format} must be the next format ${current + 1}`,
        );
      if (!currentClaim || !activeStates.has(currentClaim[1]))
        fail(
          `reservation for format ${entry.format} has no exact active task/PIN/branch claim`,
        );
    } else if (
      !(
        currentClaim &&
        (activeStates.has(currentClaim[1]) || currentClaim[1] === "DONE")
      ) &&
      !archivedClaim
    ) {
      fail(
        `allocation for format ${entry.format} has no matching current or archived claim`,
      );
    }
    if (entry.state === "released") continue;
    if (liveFormats.has(entry.format))
      fail(`duplicate live allocation for format ${entry.format}`);
    liveFormats.add(entry.format);
    if (entry.state === "landed") landed.push(entry.format);
  }
  if (reserved > 1) fail("only one next-format reservation may be active");
  landed.sort((a, b) => a - b);
  if (
    landed.length !== current - registry.baselineFormat ||
    landed.some(
      (format, index) => format !== registry.baselineFormat + index + 1,
    )
  ) {
    fail(
      `every format after baseline format ${registry.baselineFormat} through live format ${current} must have one landed allocation`,
    );
  }
  return failures;
}

function normalizeRepositoryPath(path) {
  return path.replaceAll("\\", "/").replace(/^\.\//, "");
}

export function inspectRepositoryPathPolicy(path) {
  const display = normalizeRepositoryPath(path);
  const normalized = display.toLowerCase();
  const wrapped = `/${normalized}`;

  if (allowedTrackedPaths.has(normalized)) return [];

  if (
    forbiddenTrackedPrefixes.some((prefix) => normalized.startsWith(prefix)) ||
    forbiddenTrackedSegments.some((segment) => wrapped.includes(segment))
  ) {
    return [`${display}: generated/build output must not be tracked`];
  }

  return [];
}

export function inspectRepositoryFilePolicy(path, sizeBytes) {
  const display = normalizeRepositoryPath(path);
  const extension = extname(display).toLowerCase();

  if (
    binaryExtensions.has(extension) &&
    Number.isFinite(sizeBytes) &&
    sizeBytes > maxTrackedBinaryBytes
  ) {
    return [`${display}: binary file exceeds 5 MiB repository limit`];
  }

  return [];
}

export function inspectSourcePolicy(display, source) {
  const failures = [];
  const lines = source.split("\n");

  lines.forEach((line, index) => {
    if (/[ \t]+$/.test(line))
      failures.push(`${display}:${index + 1}: trailing whitespace`);
    if (line.includes("\t"))
      failures.push(`${display}:${index + 1}: tab indentation`);
  });

  if (/\bdebugger\s*;/.test(source))
    failures.push(`${display}: debugger statement`);
  if (/\beval\s*\(/.test(source))
    failures.push(`${display}: eval is prohibited`);
  if (/\bnew\s+Function\s*\(/.test(source)) {
    failures.push(`${display}: Function constructor is prohibited`);
  }

  return failures;
}

/** What saves say about themselves, from the constants of the Rust game. */
/**
 * What a document says about code that is not there: names of types that no source has, and
 * files that do not exist. `words` are all words of the sources, and `paths` all tracked files.
 */
export function inspectDocumentPolicy(display, document, words, paths) {
  const failures = [];
  for (const [, code] of document.matchAll(/`([^`\n]+)`/gu)) {
    const [name] = code.split("::");
    if (/^[A-Z][a-z0-9]+(?:[A-Z][a-z0-9]*)+$/u.test(name) && !words.has(name)) {
      failures.push(`${display} names ${name}, which no source has`);
    }
    const isFile = /^[\w./-]+\/[\w.-]+\.(?:rs|ts|mjs|js|py|json|md)$/u.test(
      code,
    );
    if (isFile && !paths.some((it) => it === code || it.endsWith(`/${code}`))) {
      failures.push(`${display} names ${code}, which does not exist`);
    }
  }
  return failures;
}

export function readSaveEnvelope(source) {
  const [, format] =
    /^pub const SAVE_FORMAT: u32 = (\d+);$/mu.exec(source) ?? [];
  const [, savedWith] =
    /^pub const GAME_VERSION: &str = "([^"]*)";$/mu.exec(source) ?? [];
  return { saveFormat: Number(format), savedWith };
}

async function collectTrackedFiles() {
  const { stdout } = await execFileAsync("git", ["ls-files", "-z"], {
    cwd: root,
    encoding: "utf8",
  });

  return stdout
    .split("\0")
    .map((path) => normalizeRepositoryPath(path.trim()))
    .filter(Boolean)
    .sort((left, right) => left.localeCompare(right));
}

export async function runRepositoryPolicy() {
  const failures = [];

  const [saveSource, registry, manifest, roadmap] = await Promise.all([
    readFile(join(root, "engine/prism/domain/src/compat/city_save.rs"), "utf8"),
    readFile(join(root, "docs/SAVE_VERSION_RESERVATIONS.json"), "utf8").then(
      JSON.parse,
    ),
    readFile(join(root, "package.json"), "utf8").then(JSON.parse),
    readFile(join(root, "docs/MASTER_SPEC_AND_ROADMAP.md"), "utf8"),
  ]);
  failures.push(
    ...inspectSaveAllocationPolicy(
      registry,
      readSaveEnvelope(saveSource),
      manifest.version,
      roadmap,
    ),
  );

  const paths = await collectTrackedFiles();
  const words = new Set();
  for (const display of paths) {
    failures.push(...inspectRepositoryPathPolicy(display));

    const metadata = await stat(join(root, display));
    if (!metadata.isFile()) continue;
    failures.push(...inspectRepositoryFilePolicy(display, metadata.size));
    if (/\.(?:rs|m?js|cjs|py)$/u.test(display)) {
      const source = await readFile(join(root, display), "utf8");
      for (const word of source.match(/\w+/gu) ?? []) words.add(word);
      if (/\.m?js$/u.test(display)) {
        failures.push(...inspectSourcePolicy(display, source));
      }
    }
  }
  for (const display of paths.filter((it) => currentDocuments.has(it))) {
    const document = await readFile(join(root, display), "utf8");
    failures.push(...inspectDocumentPolicy(display, document, words, paths));
  }

  if (failures.length > 0) {
    console.error(`Repository policy failed with ${failures.length} issue(s):`);
    for (const failure of failures) console.error(`- ${failure}`);
    process.exitCode = 1;
    return;
  }

  console.log("Repository policy passed.");
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  await runRepositoryPolicy();
}
