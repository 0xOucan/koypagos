import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import { VitePWA } from "vite-plugin-pwa";

// Same policy as infra/Caddyfile, so browser tests run under it. Semaphore's prover needs wasm and blob workers.
const csp = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval' blob: data:; worker-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; connect-src 'self' data: blob: https:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

export default defineConfig({
  plugins: [
    react(), tailwindcss(),
    VitePWA({
      registerType: "autoUpdate", injectRegister: false, filename: "sw.js",
      manifest: {
        name: "koy.", short_name: "koy.", description: "Vende, cobra con CoDi y comercia en tu barrio.", lang: "es-MX", start_url: "/", display: "standalone",
        background_color: "#F6F8F4", theme_color: "#17634C",
        icons: [{ src: "/icon.svg", sizes: "any", type: "image/svg+xml", purpose: "any" }, { src: "/icon-512.png", sizes: "512x512", type: "image/png", purpose: "maskable" }, { src: "/icon-192.png", sizes: "192x192", type: "image/png" }],
      },
      // API answers are never cached: a stale payment status would be a lie.
      workbox: { globPatterns: ["**/*.{js,css,html,svg,woff2}"], navigateFallbackDenylist: [/^\/v1/, /^\/openapi/, /^\/docs/], maximumFileSizeToCacheInBytes: 4_000_000 },
    }),
  ],
  server: { port: 5173, strictPort: true, proxy: { "/v1": "http://localhost:8080", "/openapi.json": "http://localhost:8080" } },
  preview: { headers: { "Content-Security-Policy": csp }, port: 4173, strictPort: true, proxy: { "/v1": "http://localhost:8080", "/openapi.json": "http://localhost:8080" } },
  build: { target: "es2022", chunkSizeWarningLimit: 900 },
});
