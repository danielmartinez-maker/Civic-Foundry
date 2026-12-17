import { app, BrowserWindow, dialog, Menu } from "electron";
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

const root = fileURLToPath(new URL("..", import.meta.url));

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
    assetsReady: false,
    assetDiagnostics: [],
  };
  let finished = false;
  let timer;
  const finish = (state) => {
    if (finished) return;
    finished = true;
    clearTimeout(timer);
    const ok =
      state.canvas &&
      state.controls > 0 &&
      state.assetsReady &&
      errors.length === 0 &&
      state.assetDiagnostics.length === 0 &&
      (state.assetStats?.terrainSprites ?? 0) > 0;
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
      // Atlas preload is asynchronous; the renderer exposes its diagnostics once loading settles.
      state = await window.webContents.executeJavaScript(`(async () => {
        const renderer = window.__civicApp?.renderer;
        const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
        if (renderer?.preloadAssets) await Promise.race([renderer.preloadAssets(), wait(15000)]);
        // Give the render loop a few frames to build the sprite scene from the loaded atlases.
        let stats = renderer?.debugSceneStats ? renderer.debugSceneStats() : null;
        for (let i = 0; i < 40 && stats && stats.terrainSprites === 0; i += 1) {
          await wait(250);
          stats = renderer.debugSceneStats();
        }
        return {
          canvas: !!document.querySelector('canvas'),
          controls: document.querySelectorAll('[data-testid]').length,
          assetsReady: !!renderer && !!stats && stats.atlasGeneration > 0,
          assetStats: stats,
          assetDiagnostics: renderer?.assetDiagnostics ? [...renderer.assetDiagnostics()] : [],
        };
      })()`);
    } catch (error) {
      errors.push(String(error));
    }
    if (finished) return;
    const ready = state.canvas && state.controls > 0 && state.assetsReady;
    if (ready || errors.length > 0 || Date.now() - started > SMOKE_TIMEOUT_MS) {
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
    dialog.showErrorBox("Civic Foundry", guidance);
    // Quit normally rather than repeatedly relaunching a damaged install.
    app.quit();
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
