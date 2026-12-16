/**
 * Desktop-only, provisional hardware reference tiers.
 *
 * The renderer owns its actual WebGL capabilities and the simulation owns its
 * performance. This module only evaluates read-only host measurements; it does
 * not gate startup, mutate simulation state, or promise a frame rate.
 */

const GIB = 1024 ** 3;
const BASELINE_RAM_GIB = 8;
const RECOMMENDED_RAM_GIB = 16;
const BASELINE_LOGICAL_CPUS = 4;
const RECOMMENDED_LOGICAL_CPUS = 8;

/**
 * @typedef {{
 *   totalMemoryBytes?: number,
 *   logicalCpuCount?: number,
 *   gpuFeatureStatus?: Record<string, string>
 * }} HardwareInputs
 */

/**
 * @param {HardwareInputs} [inputs]
 */
export function evaluateHardwareProfile(inputs = {}) {
  const totalMemoryBytes = inputs.totalMemoryBytes;
  const logicalCpuCount = inputs.logicalCpuCount;
  const status = inputs.gpuFeatureStatus?.webgl2;

  const memoryGiB =
    typeof totalMemoryBytes === "number" &&
    Number.isFinite(totalMemoryBytes) &&
    totalMemoryBytes > 0
      ? Math.floor((totalMemoryBytes / GIB) * 10) / 10
      : null;
  const cpuCount =
    typeof logicalCpuCount === "number" &&
    Number.isSafeInteger(logicalCpuCount) &&
    logicalCpuCount > 0
      ? logicalCpuCount
      : null;

  let webgl2 = "unknown";
  if (
    ["enabled", "enabled_on", "enabled_force", "enabled_force_on"].includes(
      status,
    )
  ) {
    webgl2 = "accelerated";
  } else if (status === "enabled_readback") {
    webgl2 = "accelerated-reduced";
  } else if (
    typeof status === "string" &&
    /software|disabled|unavailable|blocked/i.test(status)
  ) {
    webgl2 = "software-or-disabled";
  }

  const reasons = [];
  if (memoryGiB === null)
    reasons.push("Installed memory could not be measured");
  else if (totalMemoryBytes < BASELINE_RAM_GIB * GIB)
    reasons.push("Installed memory is below the provisional 8 GiB baseline");

  if (cpuCount === null)
    reasons.push("Logical CPU count could not be measured");
  else if (cpuCount < BASELINE_LOGICAL_CPUS)
    reasons.push(
      "Logical CPU count is below the provisional 4-thread baseline",
    );

  if (webgl2 === "unknown")
    reasons.push("Hardware WebGL2 acceleration could not be confirmed");
  if (webgl2 === "software-or-disabled")
    reasons.push("WebGL2 is unavailable, disabled, or software-rendered");
  if (webgl2 === "accelerated-reduced")
    reasons.push("WebGL2 uses a reduced-performance readback path");

  const belowBaseline =
    (memoryGiB !== null && totalMemoryBytes < BASELINE_RAM_GIB * GIB) ||
    (cpuCount !== null && cpuCount < BASELINE_LOGICAL_CPUS) ||
    webgl2 === "software-or-disabled";

  const tier = belowBaseline
    ? "below-baseline"
    : memoryGiB === null || cpuCount === null || webgl2 === "unknown"
      ? "unverified"
      : totalMemoryBytes >= RECOMMENDED_RAM_GIB * GIB &&
          cpuCount >= RECOMMENDED_LOGICAL_CPUS &&
          webgl2 === "accelerated"
        ? "recommended"
        : "baseline";

  return Object.freeze({
    tier,
    memoryGiB,
    logicalCpuCount: cpuCount,
    webgl2,
    reasons: Object.freeze(reasons),
  });
}

/**
 * Human-readable, untrusted-data-safe plain text, for console and Electron UI.
 * @param {ReturnType<typeof evaluateHardwareProfile>} profile
 */
export function formatHardwareAdvisory(profile) {
  const label = {
    "below-baseline": "below baseline",
    unverified: "unverified",
    baseline: "baseline",
    recommended: "recommended",
  }[profile.tier];
  const ram =
    profile.memoryGiB === null ? "unknown" : profile.memoryGiB.toFixed(1);
  const cpus = profile.logicalCpuCount ?? "unknown";
  const reasons = profile.reasons.length
    ? ` Reasons: ${profile.reasons.join("; ")}.`
    : "";
  return (
    `Civic Foundry hardware: ${label}. RAM: ${ram} GiB; logical CPU threads: ${cpus}; ` +
    `WebGL2: ${profile.webgl2}.${reasons} Provisional reference tiers: baseline 8 GiB RAM ` +
    `and 4 logical threads with accelerated WebGL2; recommended 16 GiB and 8 logical threads. ` +
    "These are planning guidelines, not an FPS guarantee or formal compatibility certification."
  );
}

/**
 * Produces presentation-only JavaScript for the isolated Electron webContents.
 * All report content is serialized as JSON and assigned through textContent.
 * @param {ReturnType<typeof evaluateHardwareProfile>} profile
 */
export function hardwareAdvisoryScript(profile) {
  const report = JSON.stringify({
    show: profile.tier === "below-baseline" || profile.tier === "unverified",
    text: formatHardwareAdvisory(profile),
  });
  return `(() => {
    const report = ${report};
    const id = "civic-foundry-hardware-advisory";
    const existing = document.getElementById(id);
    if (!report.show) {
      existing?.remove();
      return;
    }
    if (!document.body || document.documentElement.dataset.civicHardwareDismissed === "true") return;
    const banner = existing ?? document.createElement("aside");
    if (!existing) {
      banner.id = id;
      banner.setAttribute("role", "status");
      banner.setAttribute("aria-label", "Desktop hardware advisory");
      banner.setAttribute("aria-live", "polite");
      banner.style.cssText = [
        "position:fixed", "right:12px", "bottom:12px",
        "z-index:2147483646", "box-sizing:border-box",
        "max-width:min(460px,calc(100vw - 24px))",
        "max-height:42vh", "overflow:auto",
        "background:#141b2b", "color:#fff", "border:2px solid #e4c37c",
        "border-radius:8px", "padding:12px 14px",
        "font:14px/1.5 system-ui,sans-serif",
        "box-shadow:0 4px 18px rgba(0,0,0,.45)"
      ].join(";");
      const message = document.createElement("p");
      message.style.margin = "0 0 8px";
      banner.appendChild(message);
      const dismiss = document.createElement("button");
      dismiss.type = "button";
      dismiss.textContent = "Dismiss";
      dismiss.style.cssText = "background:#fff;color:#141b2b;border:1px solid #fff;border-radius:4px;padding:5px 12px;cursor:pointer";
      dismiss.addEventListener("click", () => {
        document.documentElement.dataset.civicHardwareDismissed = "true";
        banner.remove();
      });
      banner.appendChild(dismiss);
      document.body.appendChild(banner);
    }
    banner.querySelector("p").textContent = report.text;
  })()`;
}
