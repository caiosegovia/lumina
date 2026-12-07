import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**", "**/artifacts/**"] } },
  envPrefix: ["VITE_", "TAURI_"],
  // Bound jsdom concurrency so long interaction tests keep their existing
  // deadlines on Windows without competing with dozens of DOM environments.
  test: { environment: "jsdom", setupFiles: ["./src/test-setup.ts"], css: true, maxWorkers: 2 }
});
