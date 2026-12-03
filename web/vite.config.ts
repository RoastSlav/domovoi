import { createHash } from "node:crypto";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

// The dev server proxies the API and webhooks to a hub on 127.0.0.1:7420
// (`cargo run -p domovoi-hub --example dev_hub`). The hub refuses writes whose Origin is not its
// own address, so the proxy presents the hub's origin; the embedded build needs no such step.
const HUB = "http://127.0.0.1:7420";

const toHub = {
  target: HUB,
  changeOrigin: true,
  configure(proxy: {
    on: (
      event: "proxyReq",
      fn: (req: {
        getHeader: (n: string) => unknown;
        setHeader: (n: string, v: string) => void;
      }) => void,
    ) => void;
  }) {
    proxy.on("proxyReq", (req) => {
      if (req.getHeader("origin")) {
        req.setHeader("origin", HUB);
      }
    });
  },
};

// The shared keyframes live once in `src/styles/base.css`. CSS Modules would rename them inside
// each module (`fade-in` → `_fade-in_x1y2z`), pointing at keyframes that do not exist, so every
// `animation: fade-in …` in a module silently did nothing. These names stay as written.
const SHARED_KEYFRAMES = new Set(["rise-in", "fade-in", "draw-in", "shake", "pop"]);

function scopedName(name: string, filename: string): string {
  if (SHARED_KEYFRAMES.has(name)) return name;
  const file = createHash("sha256").update(filename).digest("base64url").slice(0, 5);
  return `_${name}_${file}`;
}

export default defineConfig({
  plugins: [react()],
  css: { modules: { generateScopedName: scopedName } },
  server: {
    port: 5173,
    proxy: { "/api": toHub, "/hooks": toHub, "/readyz": toHub },
  },
  build: { outDir: "dist", sourcemap: false, assetsInlineLimit: 0 },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
    css: false,
  },
});
