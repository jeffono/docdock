import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [svelte()],
  test: { include: ["src/**/*.test.ts"] },
  build: {
    // WebView2 is evergreen Chromium. Vite's default target lowers `light-dark()` to a
    // `prefers-color-scheme` query, which ignores the theme chosen in Preferences (`color-scheme`).
    cssTarget: "chrome123",
    rolldownOptions: {
      // Plugin frames are separate documents, served sandboxed by the `docdock-plugin` scheme and
      // never loaded by the UI's own page (docs/decisions/0019-plugins.md).
      input: { index: "index.html", mermaid: "sandbox/mermaid.html" },
    },
  },
  // Keep Rust errors visible in the terminal.
  clearScreen: false,
  server: {
    // Tauri expects this exact port.
    port: 1420,
    strictPort: true,
    host: "127.0.0.1",
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
