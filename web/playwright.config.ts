import { defineConfig, devices } from '@playwright/test';

const url = 'http://localhost:4174/gridopsim/';

export default defineConfig({
  testDir: 'tests',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  failOnFlakyTests: !!process.env.CI,
  // CI draws WebGL without a GPU, which is slow.
  expect: { timeout: process.env.CI ? 15_000 : 5_000 },
  timeout: process.env.CI ? 60_000 : 30_000,
  reporter: 'list',
  use: { baseURL: url, viewport: { width: 1280, height: 800 }, trace: process.env.CI ? 'on-first-retry' : 'off' },
  webServer: { command: 'npm run preview', url, reuseExistingServer: !process.env.CI },
  projects: [
    { name: 'chromium', use: { ...devices['Desktop Chrome'], viewport: { width: 1280, height: 800 } } },
    // WebGL even where Firefox finds no GPU it trusts, as on CI's runners.
    {
      name: 'firefox',
      use: {
        ...devices['Desktop Firefox'],
        viewport: { width: 1280, height: 800 },
        launchOptions: { firefoxUserPrefs: { 'webgl.force-enabled': true } },
      },
    },
  ],
});
