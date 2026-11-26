import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// The window loads dist/index.html. Brand fonts and artwork are served from assets/.
export default defineConfig({
  root: "app",
  publicDir: "../assets",
  plugins: [svelte()],
  build: { outDir: "../dist", emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 4000 },
  server: { port: 5174, strictPort: true },
});
