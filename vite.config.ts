import preact from "@preact/preset-vite";
import { readFileSync } from "node:fs";
import { defineConfig } from "vitest/config";

const host = process.env.TAURI_DEV_HOST;
const pkg = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")) as { version: string };

// https://vite.dev/config/
export default defineConfig({
  plugins: [preact()],
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),
  },
  // Tauri expects a fixed port and its own error output.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: {
    target: "chrome120",
    // No inline modulepreload polyfill: WebView2 supports modulepreload natively, and the CSP forbids inline code.
    modulePreload: { polyfill: false },
  },
  // Vitest gets its own cache: sharing the dev server's dependency cache while
  // `tauri dev` runs breaks the test runner.
  cacheDir: process.env.VITEST ? "node_modules/.vitest" : "node_modules/.vite",
  test: {
    environment: "node",
    include: ["src/**/*.test.ts"],
  },
});
