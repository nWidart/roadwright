import { defineConfig } from '@playwright/test';
import { baseURL, launchOptions, port } from './browser/browser.mjs';

const cloud = process.env.VITE_SUPABASE_URL === 'https://roadwright-test.supabase.co';

export default defineConfig({
  testDir: './browser',
  outputDir: '../target/playwright',
  fullyParallel: true,
  workers: 3,
  use: { actionTimeout: 10_000, baseURL, launchOptions, viewport: { width: 1280, height: 717 } },
  webServer: {
    command: `npm run preview -- --port ${port} --strictPort` + (cloud ? ' --outDir ../target/cloud-dist' : ''),
    url: baseURL,
    reuseExistingServer: !cloud && !process.env.CI,
  },
});
