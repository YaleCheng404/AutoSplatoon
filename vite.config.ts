import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  build: {
    outDir: "dist-app",
  },
  optimizeDeps: {
    entries: ["index.html"],
  },
  preview: {
    port: 1420,
    strictPort: true,
  },
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: [
        "**/src-tauri/**",
        "**/crates/**",
        "**/.deps/**",
        "**/dist/**",
        "**/dist-app/**",
        "**/target/**",
        "**/promotion/**",
      ],
    },
  },
});
