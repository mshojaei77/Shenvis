import path from "node:path";
import { fileURLToPath } from "node:url";

import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "electron-vite";

const currentDir = path.dirname(fileURLToPath(import.meta.url));

export default defineConfig({
  main: {
    build: {
      rollupOptions: {
        input: {
          index: path.join(currentDir, "electron/main.ts"),
        },
        external: ["electron"],
      },
    },
  },
  preload: {
    build: {
      rollupOptions: {
        input: {
          index: path.join(currentDir, "electron/preload.ts"),
        },
        external: ["electron"],
      },
    },
  },
  renderer: {
    root: currentDir,
    build: {
      rollupOptions: {
        input: path.join(currentDir, "index.html"),
      },
    },
    plugins: [react(), tailwindcss()],
    resolve: {
      alias: {
        "@": path.join(currentDir, "src"),
      },
    },
  },
});
