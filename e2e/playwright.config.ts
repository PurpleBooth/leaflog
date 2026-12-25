// Playwright config for the Leaflog frontend e2e suite.
//
// The stack under test (mock Supervisor + backend + frontend dist
// under a fixed simulated ingress prefix) is started here by the
// webServer config: e2e/stack.sh picks the right binaries for a plain
// checkout or the dagger/playwright module image, health-waits, and
// holds until Playwright tears it down. Local runs reuse an already
// running stack instead (start it with `just e2e-stack`). Tests must
// address everything through the helpers' `url()` so no request ever
// bypasses the ingress prefix.

import { fileURLToPath } from 'node:url';

import { defineConfig, devices } from '@playwright/test';
import { defineBddConfig } from 'playwright-bdd';

const port = process.env.LEAFLOG_E2E_PORT ?? '8199';
const baseURL =
  process.env.PLAYWRIGHT_BASE_URL ?? `http://127.0.0.1:${port}`;
const configDir = fileURLToPath(new URL('.', import.meta.url));

// Gherkin suite: features/ holds the BDD files; bddgen compiles them
// to .features-gen before a run (npm test runs bddgen first — see the
// "test" script). The old src/*.spec.ts files are gone; the suite is
// features-only now.
const bddConfig = defineBddConfig({
  featuresRoot: 'features',
  steps: ['src/steps/**/*.ts'],
  outputDir: '.features-gen',
});

export default defineConfig({
  testDir: bddConfig,
  // One shared backend and database: tests must not race each other.
  // Numeric file-name prefixes give a deliberate order (01 onboarding
  // opts out of the auto-dismiss fixture and exercises the fresh-DB
  // wizard — see state.ts).
  workers: 1,
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    baseURL,
    trace: 'on-first-retry',
    screenshot: 'only-on-failure',
    actionTimeout: 10_000,
  },
  webServer: {
    command: 'E2E_HOLD=1 bash stack.sh',
    cwd: configDir,
    url: `${baseURL}/api/health`,
    reuseExistingServer: !process.env.CI,
    stdout: 'ignore',
    stderr: 'pipe',
    timeout: 90_000,
  },
  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'] },
    },
  ],
  outputDir: 'test-results',
});
