import fs from "node:fs";
import path from "node:path";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

const host = process.env.TAURI_DEV_HOST;

function devSampleAssetsPlugin(): Plugin {
  const examplesDir = path.resolve(process.cwd(), "docs/images/examples");
  const allowed = new Map<string, string>([
    ["squid-party-source.png", "image/png"],
    ["squid-party-line-art.png", "image/png"],
    ["ink-party-source.png", "image/png"],
    ["ink-party-line-art.png", "image/png"],
    ["controller-lines-source.png", "image/png"],
    ["controller-lines-line-art.png", "image/png"],
  ]);

  return {
    name: "autosplatoon-dev-sample-assets",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use("/__dev_assets/", (req, res, next) => {
        const cleanName = (req.url || "").split("?")[0].replace(/^\/+/, "");
        const mime = allowed.get(cleanName);
        if (!mime) {
          next();
          return;
        }
        const filePath = path.join(examplesDir, cleanName);
        if (!fs.existsSync(filePath)) {
          res.statusCode = 404;
          res.end("Not found");
          return;
        }
        res.setHeader("Content-Type", mime);
        res.setHeader("Cache-Control", "no-store");
        fs.createReadStream(filePath).pipe(res);
      });
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), devSampleAssetsPlugin()],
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
