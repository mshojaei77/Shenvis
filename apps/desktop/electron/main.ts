import { app, BrowserWindow, ipcMain, shell } from "electron";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { PythonSupervisor } from "./python-supervisor";

const currentDir = path.dirname(fileURLToPath(import.meta.url));
const supervisor = new PythonSupervisor();

function createWindow(): BrowserWindow {
  const window = new BrowserWindow({
    width: 1440,
    height: 920,
    minWidth: 1100,
    minHeight: 720,
    backgroundColor: "#0b1020",
    title: "AtlasStudio",
    webPreferences: {
      preload: path.join(currentDir, "../preload/index.js"),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  });

  window.webContents.setWindowOpenHandler(({ url }) => {
    void shell.openExternal(url);
    return { action: "deny" };
  });

  const rendererUrl = process.env.ELECTRON_RENDERER_URL;
  if (rendererUrl) {
    void window.loadURL(rendererUrl);
  } else {
    void window.loadFile(path.join(currentDir, "../renderer/index.html"));
  }

  return window;
}

function registerIpc(): void {
  ipcMain.handle("backend:status", () => supervisor.getStatus());
  ipcMain.handle("backend:url", () => supervisor.getStatus().url);
  ipcMain.handle("backend:request", async (_event, request: {
    path: string;
    method?: string;
    body?: unknown;
  }) => {
    const baseUrl = supervisor.getStatus().url;
    if (!baseUrl) throw new Error("Python backend is not ready");

    const response = await fetch(`${baseUrl}${request.path}`, {
      method: request.method ?? "GET",
      headers: request.body ? { "content-type": "application/json" } : undefined,
      body: request.body ? JSON.stringify(request.body) : undefined,
    });
    const contentType = response.headers.get("content-type") ?? "";
    const payload = contentType.includes("application/json")
      ? await response.json()
      : await response.text();
    return { status: response.status, ok: response.ok, payload };
  });
}

app.whenReady().then(async () => {
  registerIpc();
  try {
    await supervisor.start(app.getAppPath(), process.resourcesPath, app.isPackaged);
  } catch (error) {
    console.error("Could not start the Python backend", error);
  }

  createWindow();
  app.on("activate", () => {
    if (BrowserWindow.getAllWindows().length === 0) createWindow();
  });
});

app.on("window-all-closed", () => {
  if (process.platform !== "darwin") app.quit();
});

app.on("before-quit", () => {
  void supervisor.stop();
});
