import path from 'node:path';
import { defineConfig, devices } from '@playwright/test';
import { APP_URL, settings } from './support/settings';

/**
 * The end-to-end browser test: run by `scripts/e2e.sh` (`mise run e2e`), which starts the
 * Backstage test application and gives the tests what they need to start `target serve`.
 *
 * One worker and no parallelism: the tests share one backend and one `target serve`, which
 * some of them stop and start again. No retry: a test that passes at the second try is
 * reported as failing. No trace, video or screenshot: nothing of a run is kept but its logs.
 */
export default defineConfig({
  testDir: '.',
  outputDir: path.join(settings.work, 'playwright-output'),
  fullyParallel: false,
  workers: 1,
  retries: 0,
  forbidOnly: Boolean(process.env.CI),
  reporter: 'list',
  timeout: 90_000,
  expect: { timeout: 15_000 },
  use: {
    baseURL: APP_URL,
    trace: 'off',
    video: 'off',
    screenshot: 'off',
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
});
