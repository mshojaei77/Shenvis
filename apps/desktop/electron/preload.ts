import { contextBridge, ipcRenderer } from "electron";

contextBridge.exposeInMainWorld("atlasstudio", {
  backend: {
    status: () => ipcRenderer.invoke("backend:status"),
    url: () => ipcRenderer.invoke("backend:url"),
    request: (request: { path: string; method?: string; body?: unknown }) =>
      ipcRenderer.invoke("backend:request", request),
  },
});
