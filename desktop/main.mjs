import { app, BrowserWindow, clipboard, dialog, Menu } from "electron";
import { cpus, totalmem } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  evaluateHardwareProfile,
  hardwareAdvisoryScript,
} from "./hardware-tiers.mjs";

// Application identity used by Windows for taskbar grouping, notifications and the installer.
const APP_ID = "com.civicfoundry.desktop";
const SMOKE = process.env.CIVIC_FOUNDRY_SMOKE === "1";
const SMOKE_TIMEOUT_MS = 30_000;

// Laptops often have a second, faster graphics card, which 3D needs.
app.commandLine.appendSwitch("force_high_performance_gpu");

// Ticks run on a thread that shares memory with the page. Web servers allow that with headers, but
// the game opens from its file, and cities are kept under that address. The page loads only our own
// files, so nobody else gets more than before.
app.commandLine.appendSwitch("enable-features", "SharedArrayBuffer");

const root = fileURLToPath(new URL("..", import.meta.url));

/**
 * Whether the game has the pictures it needs, has drawn the map with them, and has a thread for
 * ticks.
 */
function isReady({ canvas, controls, sheets, isLoading, frames, hasThread }) {
  const isDrawn = sheets > 0 && !isLoading && frames > 0;
  return canvas && controls > 0 && isDrawn && hasThread;
}

/**
 * Packaged-app smoke check: waits for the game shell and world canvas, reports
 * renderer errors, and exits with a status code. Enabled only by CIVIC_FOUNDRY_SMOKE=1.
 */
function runSmoke(window) {
  const errors = [];
  window.webContents.on("console-message", (details) => {
    if (details.level === "error") errors.push(details.message);
  });
  const emptyState = {
    canvas: false,
    controls: 0,
    sheets: 0,
    isLoading: true,
    frames: 0,
    hasThread: false,
  };
  let finished = false;
  let timer;
  const finish = (state) => {
    if (finished) return;
    finished = true;
    clearTimeout(timer);
    const ok = isReady(state) && errors.length === 0;
    console.log(
      `CIVIC_FOUNDRY_DESKTOP_SMOKE_${ok ? "PASS" : "FAIL"} ${JSON.stringify({
        version: app.getVersion(),
        arch: process.arch,
        packaged: app.isPackaged,
        ...state,
        errors,
      })}`,
    );
    app.exit(ok ? 0 : 1);
  };
  const started = Date.now();
  const probe = async () => {
    if (finished) return;
    let state = emptyState;
    try {
      state = await window.webContents.executeJavaScript(`(() => {
        const game = window.__civicApp;
        const { sheets = 0, isLoading = true, frames = 0, hasThread = false } = game ? JSON.parse(game.state()) : {};
        return {
          canvas: !!document.querySelector('canvas'),
          controls: document.querySelectorAll('[data-testid]').length,
          sheets,
          isLoading,
          frames,
          hasThread,
        };
      })()`);
    } catch (error) {
      errors.push(String(error));
    }
    if (finished) return;
    if (
      isReady(state) ||
      errors.length > 0 ||
      Date.now() - started > SMOKE_TIMEOUT_MS
    ) {
      finish(state);
      return;
    }
    timer = setTimeout(probe, 250);
  };
  window.webContents.once("did-finish-load", () => void probe());
  return (failure) => {
    if (finished) return;
    errors.push(failure);
    finish(emptyState);
  };
}

/** Read-only host diagnostics; never gate startup or expose Node APIs to the page. */
function refreshHardwareAdvisory(window, gpuInfoReady) {
  if (window.isDestroyed()) return;
  let gpuFeatureStatus = {};
  try {
    gpuFeatureStatus = gpuInfoReady ? app.getGPUFeatureStatus() : {};
  } catch {
    // GPU diagnostics can be unavailable during early initialization.
  }
  const profile = evaluateHardwareProfile({
    totalMemoryBytes: totalmem(),
    logicalCpuCount: cpus().length,
    gpuFeatureStatus,
  });
  console.info(`CIVIC_FOUNDRY_HARDWARE_PROFILE ${JSON.stringify(profile)}`);
  void window.webContents
    .executeJavaScript(hardwareAdvisoryScript(profile))
    .catch((error) => {
      console.warn("CIVIC_FOUNDRY_HARDWARE_ADVISORY_ERROR", String(error));
    });
}

// Raw load errors can contain absolute paths. Only share known failure categories.
async function showFailureReport(guidance, reason, detail) {
  const knownReasons = [
    "clean-exit",
    "abnormal-exit",
    "killed",
    "crashed",
    "oom",
    "launch-failed",
    "integrity-failure",
    "memory-eviction",
  ];
  const category = knownReasons.includes(detail) ? detail : "unknown";
  const report = [
    `Civic Foundry ${app.getVersion()} (${app.isPackaged ? "packaged" : "development"})`,
    `${process.platform} ${process.arch}`,
    `Electron ${process.versions.electron ?? "unknown"}`,
    reason === "asset load failed"
      ? "Game files failed to load"
      : `Renderer stopped (${category})`,
  ].join("\n");
  const { response } = await dialog.showMessageBox({
    type: "error",
    title: "Civic Foundry",
    message: guidance,
    detail: report,
    buttons: ["Close", "Copy report and close"],
    defaultId: 0,
    cancelId: 0,
  });
  if (response === 1) {
    try {
      clipboard.writeText(report);
    } catch {
      dialog.showErrorBox(
        "Civic Foundry",
        `Could not copy the report. You can take a screenshot instead.\n\n${report}`,
      );
    }
  }
}

function createWindow() {
  const window = new BrowserWindow({
    width: 1600,
    height: 1000,
    minWidth: 1100,
    minHeight: 700,
    title: "Civic Foundry",
    backgroundColor: "#070d33",
    show: false,
    webPreferences: {
      nodeIntegration: false,
      contextIsolation: true,
      sandbox: true,
    },
  });

  window.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  window.webContents.on("will-navigate", (event) => event.preventDefault());
  let gpuInfoReady = false;
  const showHardwareProfile = () =>
    refreshHardwareAdvisory(window, gpuInfoReady);
  window.webContents.once("did-finish-load", showHardwareProfile);
  const onGpuInfoUpdate = () => {
    gpuInfoReady = true;
    if (!window.isDestroyed() && !window.webContents.isLoadingMainFrame()) {
      showHardwareProfile();
    }
  };
  app.on("gpu-info-update", onGpuInfoUpdate);
  window.on("closed", () => app.off("gpu-info-update", onGpuInfoUpdate));
  // Smoke runs show the window too: a hidden window never paints, so no sprites would be drawn.
  let startupFailed = false;
  window.once("ready-to-show", () => {
    if (!startupFailed) window.show();
  });
  const failSmoke = SMOKE ? runSmoke(window) : null;
  const showFailure = (reason, detail) => {
    if (startupFailed || window.isDestroyed()) return;
    startupFailed = true;
    if (failSmoke) {
      failSmoke(`${reason}: ${detail}`);
      return;
    }
    console.error(`CIVIC_FOUNDRY_DESKTOP_FAILURE ${reason}: ${detail}`);
    const guidance =
      reason === "asset load failed"
        ? "Civic Foundry could not load its game files. Reopen the game. If this continues, repair or reinstall it without removing user data."
        : "The game window stopped unexpectedly. Reopen Civic Foundry and use Load to continue from your last save.";
    void showFailureReport(guidance, reason, detail)
      .catch(() => dialog.showErrorBox("Civic Foundry", guidance))
      .finally(() => app.quit());
  };
  window.webContents.on("render-process-gone", (_event, details) => {
    showFailure("renderer gone", details.reason);
  });
  void window.loadFile(join(root, "dist", "index.html")).catch((error) => {
    showFailure("asset load failed", String(error));
  });
  return window;
}

// One running copy per user: a second launch focuses the existing window instead.
if (!SMOKE && !app.requestSingleInstanceLock()) {
  app.quit();
} else {
  app.on("second-instance", () => {
    const [window] = BrowserWindow.getAllWindows();
    if (!window) return;
    if (window.isMinimized()) window.restore();
    window.focus();
  });

  if (process.platform === "win32") app.setAppUserModelId(APP_ID);
  app.enableSandbox();
  app.whenReady().then(() => {
    // The game has its own in-window controls; packaged builds drop the default developer menu.
    if (app.isPackaged) Menu.setApplicationMenu(null);
    createWindow();
    app.on("activate", () => {
      if (BrowserWindow.getAllWindows().length === 0) createWindow();
    });
  });

  app.on("window-all-closed", () => {
    if (process.platform !== "darwin") app.quit();
  });
}
