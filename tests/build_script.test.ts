import assert from "node:assert/strict";
import { mkdtemp, readFile, readdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { prepareDist } from "../scripts/build.mjs";

test("prepareDist removes stale output and recreates an empty dist directory", async () => {
  const root = await mkdtemp(join(tmpdir(), "civic-foundry-build-"));
  const dist = join(root, "dist");
  await writeFile(join(root, "stale.txt"), "outside dist");
  await prepareDist(root);
  await writeFile(join(dist, "stale.txt"), "stale build");

  await prepareDist(root);

  assert.deepEqual(await readdir(dist), []);
});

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
