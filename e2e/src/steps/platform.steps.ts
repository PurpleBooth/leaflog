// Platform steps: the chart-rendering verification sweep (24) and the
// HTTP cache contract for the trunk-built shell (28). The section
// choreography — charts, window switches, markers, the screenshot
// sweep — lives in the VerificationSweep page object; the cache
// contract is pure request observation and stays here like the
// exemplar's API steps.

import { createBdd } from 'playwright-bdd';
import {
  expect,
  type APIRequestContext,
  type Browser,
  type TestInfo,
} from '@playwright/test';
import { bindRoles, createGrow, logActionHoursAgo } from '../helpers';
import { test, type World } from './state';
import {
  VerificationSweep,
  expectQuietPictures,
  sweepSectionPictures,
} from '../pages/verification';

const { Given, Then, When } = createBdd(test);

// --- verification sweep (24) -----------------------------------------

async function seedSweepGrow(request: APIRequestContext): Promise<string> {
  const growId = await createGrow(request, 'E2E Sweep');
  await bindRoles(request, growId, {
    temperature: 'sensor.grow_temperature',
    humidity: 'sensor.grow_humidity',
    soil_moisture: 'sensor.grow_soil_moisture',
    light: 'light.grow_led',
  });
  await logActionHoursAgo(request, growId, 'feed', 2, {
    input_ph: 6.2,
    runoff_ph: 6.8,
    input_ec_us: 1200,
    runoff_ec_us: 1500,
  });
  await logActionHoursAgo(request, growId, 'water', 5);
  await logActionHoursAgo(request, growId, 'lights', 8);
  return growId;
}

const sweepOf = (page: World['page']) => new VerificationSweep(page);

Given('a grow exercising every layer of the section', async ({ request, state }: World) => {
  const growId = await seedSweepGrow(request);
  state.lastGrowId = growId;
  state.grows.sweep = growId;
});

When('the grower studies the history section', async ({ page, state }: World) => {
  const sweep = sweepOf(page);
  await sweep.open(state.lastGrowId!);
  await sweep.tagCharts();
});

Then('each window switch keeps one glyph per event on a surviving chart', async ({ page, state }: World) => {
  const sweep = sweepOf(page);
  for (const [label, expectedTicks] of [
    ['7d', 2],
    ['24h', 2],
    ['30d', 2],
  ] as const) {
    await sweep.switchWindow(label, state.lastGrowId!);
    await sweep.expectChartSurvived('temperature');
    await sweep.expectChartSurvived('soil_moisture');
    await sweep.expectOneGlyphPerEvent(label, expectedTicks);
  }
});

Then('the markers switch clears and restores every tick cleanly', async ({ page }: World) => {
  const sweep = sweepOf(page);
  await sweep.setMarkers(false);
  await sweep.expectTicksCleared();
  await sweep.setMarkers(true);
  await sweep.expectTicksRestoredCleanly();
});

When(
  'the reviewer sweeps viewports, colour schemes, markers and windows',
  async ({
    browser,
    state,
    $testInfo,
  }: World & { browser: Browser; $testInfo: TestInfo }) => {
    await sweepSectionPictures(browser, state.lastGrowId!, $testInfo);
  },
);

Then('every pass leaves one quiet picture behind', async () => {
  expectQuietPictures();
});

// --- asset caching (28) -----------------------------------------------

When('the browser fetches the app shell', async ({ request, state }: World) => {
  const index = await request.get('./');
  const html = await index.text();
  // Trunk formats a 64-bit seahash with `{:x}`, so leading zeros are
  // dropped and the hash runs 1–16 hex digits; `_bg` assets exist too.
  const hashed = [...html.matchAll(/([\w.-]+-[0-9a-f]{10,16}(?:_bg)?\.\w+)/g)].map(
    (match) => match[1]!,
  );
  state.shell = {
    status: index.status(),
    cacheControl: index.headers()['cache-control'] ?? '',
    hashed,
  };
});

Then('the shell arrives fresh, never from a cache', async ({ state }: World) => {
  expect(state.shell!.status).toBe(200);
  expect(state.shell!.cacheControl).toBe('no-cache');
});

Then('the shell names at least its script and stylesheet by hash', async ({ state }: World) => {
  expect(state.shell!.hashed.length).toBeGreaterThanOrEqual(2);
});

Then('every hashed asset is cached forever', async ({ request, state }: World) => {
  for (const asset of new Set(state.shell!.hashed)) {
    const assetResponse = await request.get(asset);
    expect(assetResponse.status(), asset).toBe(200);
    expect(assetResponse.headers()['cache-control'], asset).toBe(
      'public, max-age=31536000, immutable',
    );
  }
});

Then('a stable script name from the same bundle is revalidated instead', async ({ request }: World) => {
  const stable = await request.get('echarts.js');
  expect(stable.status()).toBe(200);
  expect(stable.headers()['cache-control']).toBe('no-cache');
});
