import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri loads the dev server at this address (see backend/tauri.conf.json),
// so it must not drift to another port.
const PORT = 1420;

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: PORT,
    strictPort: true,
    // The Rust side is rebuilt by Tauri; don't reload the page for it.
    watch: { ignored: ["**/backend/**"] },
  },
  build: {
    // The WebViews Tauri 2 runs on.
    target: ["es2022", "chrome110", "safari15"],
    outDir: "dist",
    emptyOutDir: true,
  },
});
