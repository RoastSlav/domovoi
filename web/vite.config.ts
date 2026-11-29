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

export default defineConfig({
  plugins: [react()],
  server: {
    port: 5173,
    proxy: { "/api": toHub, "/hooks": toHub },
  },
  build: { outDir: "dist", sourcemap: false, assetsInlineLimit: 0 },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
    css: false,
  },
});
