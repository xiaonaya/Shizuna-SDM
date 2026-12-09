import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL(".", import.meta.url));

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: {
    target: "chrome110",
    sourcemap: false,
    rollupOptions: {
      input: {
        main: resolve(root, "index.html"),
        progress: resolve(root, "progress.html"),
        prompt: resolve(root, "prompt.html"),
        achievement: resolve(root, "achievement.html"),
        add: resolve(root, "add.html"),
      },
    },
  },
});
