import type { PlaywrightTestConfig } from "@playwright/test";

// E2E on the mock mode (outside Tauri). Dedicated Vite server on port 1430
// (1420 is reserved for `tauri dev`).
// No runtime import: @playwright/test may be installed globally (package "type": "module"
// → ESM resolution ignores NODE_PATH; e2e/package.json forces CommonJS for the specs).
// Optional variables (pw-* scripts): PW_HEADED=1, PW_SLOW_MO=ms, PW_VIDEO=1, PW_OUTPUT_DIR=dir.
// Projects: chromium-en (en-US) runs the whole suite; chromium-fr (fr-FR) runs the French smoke
// tests tagged @fr.
const PORT = 1430;
const baseURL = process.env.PW_BASE_URL || `http://localhost:${PORT}`;
const headed = process.env.PW_HEADED === "1";
const slowMo = parseInt(process.env.PW_SLOW_MO || "0", 10);

const config: PlaywrightTestConfig = {
  testDir: "./e2e",
  outputDir: process.env.PW_OUTPUT_DIR || "test-results",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: "list",
  use: {
    baseURL,
    viewport: { width: 1280, height: 820 },
    screenshot: "only-on-failure",
    trace: process.env.PW_TRACE === "1" ? "on" : "retain-on-failure",
    video: process.env.PW_VIDEO === "1" ? { mode: "on", size: { width: 1280, height: 820 } } : "off",
    launchOptions: { headless: !headed, slowMo },
  },
  projects: [
    {
      name: "chromium-en",
      grepInvert: /@fr/,
      use: { browserName: "chromium", viewport: { width: 1280, height: 820 }, locale: "en-US" },
    },
    {
      name: "chromium-fr",
      grep: /@fr/,
      use: { browserName: "chromium", viewport: { width: 1280, height: 820 }, locale: "fr-FR" },
    },
  ],
  webServer: {
    command: `npx vite --port ${PORT} --strictPort`,
    url: `http://localhost:${PORT}`,
    reuseExistingServer: true,
    timeout: 60_000,
  },
};

export default config;
