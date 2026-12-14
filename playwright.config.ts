import { defineConfig, devices } from "@playwright/test";

// The API runs in demo mode against a throwaway database (scripts/e2e.sh).
export default defineConfig({
  testDir: "tests/e2e",
  workers: 1,
  timeout: 60_000,
  reporter: [["list"]],
  use: { baseURL: "http://localhost:4173", locale: "es-MX", timezoneId: "America/Mexico_City", trace: "retain-on-failure", screenshot: "only-on-failure", actionTimeout: 10_000, serviceWorkers: "allow" },
  projects: [{ name: "movil", use: { ...devices["Pixel 7"] } }],
});
