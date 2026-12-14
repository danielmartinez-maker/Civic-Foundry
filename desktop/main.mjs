import { app, BrowserWindow, Menu } from "electron";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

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
  window.webContents.on("render-process-gone", (_event, details) => {
    errors.push(`renderer gone: ${details.reason}`);
  });
  const started = Date.now();
  const probe = async () => {
    let state = { canvas: false, controls: 0 };
    try {
      state = await window.webContents.executeJavaScript(
        "({ canvas: !!document.querySelector('canvas'), controls: document.querySelectorAll('[data-testid]').length })",
      );
    } catch (error) {
      errors.push(String(error));
    }
    const ready = state.canvas && state.controls > 0;
    if (ready || errors.length > 0 || Date.now() - started > SMOKE_TIMEOUT_MS) {
      const ok = ready && errors.length === 0;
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
      return;
    }
    setTimeout(probe, 250);
  };
  window.webContents.once("did-finish-load", () => void probe());
}

function createWindow() {
  const window = new BrowserWindow({
    width: 1600,
    height: 1000,
    minWidth: 1100,
    minHeight: 700,
    title: "Civic Foundry",
    backgroundColor: "#11171b",
    show: false,
    webPreferences: {
      nodeIntegration: false,
      contextIsolation: true,
      sandbox: true,
    },
  });

  window.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  window.webContents.on("will-navigate", (event) => event.preventDefault());
  window.once("ready-to-show", () => {
    if (!SMOKE) window.show();
  });
  if (SMOKE) runSmoke(window);
  void window.loadFile(join(root, "dist", "index.html"));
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
