// Stepped target band steps. The backend contract is pinned by the
// Rust integration tests; these steps prove the visible behaviour:
// alternating day/night history segments, and several filled band
// regions of differing geometry inside the rendered chart SVG. The
// chart card lives on the RoleChart page object; the seeding
// helpers live in ../helpers.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import {
  api,
  bandRegions,
  bindRoles,
  logRoleNote,
  putLightCycle,
  url,
  type BandSegment,
} from '../helpers';
import { chartOf } from '../pages/charts';
import { test, seedGrow, type ScenarioState, type World } from './state';

const { Given, Then, When } = createBdd(test);

const vpdChart = (page: World['page']) => chartOf(page, 'vpd');

/** Today minus three days, so germination covers any day window. */
const threeDaysAgo = (): string =>
  new Date(Date.now() - 3 * 86_400_000).toISOString().slice(0, 10);

/** The germ-phase VPD range while lit (sourced preset). */
const DAY_VPD = [0.4, 0.8];
/** The germ-phase VPD range in the dark (sourced night preset). */
const NIGHT_VPD = [0.5, 0.9];

/** Seeds a germinating grow with its VPD pair bound and one reading
 * captured. */
async function seedGerminatedGrow(
  request: World['request'],
  state: ScenarioState,
  aliasKey: string,
  withLight: boolean,
): Promise<string> {
  const growId = await seedGrow(request, state, aliasKey, {
    started_on: threeDaysAgo(),
  });
  // VPD derives from the temperature + humidity pair, so both bind.
  const bindings: Record<string, string> = {
    temperature: 'sensor.grow_temperature',
    humidity: 'sensor.grow_humidity',
  };
  if (withLight) {
    bindings.light = 'light.grow_led';
  }
  await bindRoles(request, growId, bindings);
  // One log entry auto-captures the bound sensors, so the line
  // draws.
  await logRoleNote(request, growId, 'reading');
  return growId;
}

Given('a germinating grow three days along', async ({ request, state }: World) => {
  await seedGerminatedGrow(request, state, 'stepped-cycle', false);
});

Given(
  'a germinating grow three days along with a bound light',
  async ({ request, state }: World) => {
    await seedGerminatedGrow(request, state, 'stepped-fixture', true);
  },
);

Given('a twelve-hour Light Cycle starting at eight', async ({ request, state }: World) => {
  // 12 h on from 08:00: a day window always holds both stretches.
  await putLightCycle(request, state.lastGrowId!, '08:00', { germination: 12 });
});

Given('an always-on Light Cycle starting at six', async ({ request, state }: World) => {
  // A 24 h schedule: on its own it would render a single always-lit
  // band. The mock's light staircase (off at now−23 h, on at now−20 h,
  // off at now−18 h) overrides it with dark stretches.
  await putLightCycle(request, state.lastGrowId!, '06:00', { germination: 24 });
});

Then('the day and night segments alternate across the window', async ({ request, state }: World) => {
  const history = await api<{ bands: BandSegment[] }>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/history?role=vpd&window=day`,
  );
  const bands = history.bands.filter((band) => band.light_on !== null);
  expect(bands.length, 'day and night segments in the window').toBeGreaterThanOrEqual(2);
  for (let index = 1; index < bands.length; index += 1) {
    expect(
      bands[index].light_on,
      'identical neighbours merge, so states alternate',
    ).not.toBe(bands[index - 1].light_on);
  }
});

Then('each day or night segment keeps its germination range', async ({ request, state }: World) => {
  const history = await api<{ bands: BandSegment[] }>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/history?role=vpd&window=day`,
  );
  for (const band of history.bands.filter((band) => band.light_on !== null)) {
    expect(band.phase, 'the grow is germinating').toBe('germination');
    const expected = band.light_on ? DAY_VPD : NIGHT_VPD;
    expect(band.min, 'range floor follows the light state').toBeCloseTo(expected[0]);
    expect(band.max, 'range ceiling follows the light state').toBeCloseTo(expected[1]);
  }
});

Then(
  "the light's dark stretches split the always-on schedule",
  async ({ request, state }: World) => {
    const history = await api<{ bands: BandSegment[] }>(
      request,
      'GET',
      `api/grows/${state.lastGrowId}/history?role=vpd&window=day`,
    );
    const bands = history.bands;
    expect(bands.length, 'the staircase splits the always-on schedule').toBeGreaterThanOrEqual(3);
    expect(
      bands.some((band) => band.light_on === false),
      'a dark stretch exists that the 24 h schedule cannot explain',
    ).toBe(true);
  },
);

Then('every segment keeps its day or its night range', async ({ request, state }: World) => {
  const history = await api<{ bands: BandSegment[] }>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/history?role=vpd&window=day`,
  );
  for (const band of history.bands) {
    const expected = band.light_on ? DAY_VPD : NIGHT_VPD;
    expect(band.min).toBeCloseTo(expected[0]);
    expect(band.max).toBeCloseTo(expected[1]);
  }
});

Then("the chart draws the cycle's steps as separate regions", async ({ page, state }: World) => {
  await page.goto(url(`/grows/${state.lastGrowId}`));
  const svg = vpdChart(page).svg;
  await expect(svg).toBeVisible();
  // The night band sits above the day band: their spans match, their
  // floors differ.
  const regions = await bandRegions(svg);
  expect(
    regions.length,
    'several band regions render, not one uniform corridor',
  ).toBeGreaterThanOrEqual(2);
  const tops = new Set(regions.map((region) => Math.round(region.top)));
  expect(tops.size, 'the day and night regions sit at different heights').toBeGreaterThanOrEqual(2);
});

Then("the chart draws the fixture's steps as separate regions", async ({ page, state }: World) => {
  await page.goto(url(`/grows/${state.lastGrowId}`));
  const svg = vpdChart(page).svg;
  await expect(svg).toBeVisible();
  // The chart shows the fixture's steps as separate regions with
  // differing geometry, not the schedule's one uniform band.
  const regions = await bandRegions(svg);
  expect(regions.length, 'the fixture steps are visible as regions').toBeGreaterThanOrEqual(3);
  const tops = new Set(regions.map((region) => Math.round(region.top)));
  expect(tops.size, 'the dark and lit regions sit at different heights').toBeGreaterThanOrEqual(2);
});
