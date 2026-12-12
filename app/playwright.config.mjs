import { defineConfig } from '@playwright/test';
import { baseURL, launchOptions, port } from './browser/browser.mjs';

export default defineConfig({
  testDir: './browser',
  outputDir: '../target/playwright',
  fullyParallel: true,
  workers: 3,
  use: { actionTimeout: 10_000, baseURL, launchOptions, viewport: { width: 1280, height: 717 } },
  webServer: {
    command: `npm run preview -- --port ${port} --strictPort`,
    url: baseURL,
    reuseExistingServer: !process.env.CI,
  },
});
