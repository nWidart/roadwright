import { defineConfig } from '@playwright/test';
import { baseURL, launchOptions, port } from './browser/browser.mjs';

const cloud = process.env.VITE_SUPABASE_URL === 'https://roadwright-test.supabase.co';

export default defineConfig({
  testDir: './browser',
  outputDir: '../target/playwright',
  fullyParallel: true,
  // CI renders the map in software. Give each browser the runner to itself
  // and allow a full minute for a town launch and the touch gestures.
  workers: process.env.CI ? 1 : 3,
  timeout: process.env.CI ? 60_000 : 30_000,
  use: {
    video: process.env.ROADWRIGHT_VIDEO ? { mode: 'on', size: { width: 1280, height: 718 } } : 'off',
    actionTimeout: 10_000, baseURL, launchOptions, viewport: { width: 1280, height: 717 },
  },
  webServer: {
    command: `npm run preview -- --port ${port} --strictPort` + (cloud ? ' --outDir ../target/cloud-dist' : ''),
    url: baseURL,
    reuseExistingServer: !cloud && !process.env.CI,
  },
});
