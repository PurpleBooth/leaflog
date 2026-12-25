// Temperature history steps. The chart card, its hover and its
// tooltip live on the RoleChart page object (../pages/charts);
// chart geometry walkers (band regions, ticks) stay in ../helpers —
// the steps give them domain names.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import {
  api,
  bandRegions,
  bindRoles,
  createGrow,
  logCapturedReadings,
  logRoleNote,
  uniqueName,
  url,
  utcDateDaysAgo,
  type BandSegment,
} from '../helpers';
import { chartOf } from '../pages/charts';
import { test, seedGrow, type World } from './state';

const { Given, Then, When } = createBdd(test);

const tempChart = (page: World['page']) => chartOf(page, 'temperature');

Given(
  'a grow with a bound temperature sensor and a few readings',
  async ({ page, request, state }: World) => {
    // The tooltip's Day/Night phase needs a populated light
    // timeline; a grow started today has none until its first
    // lights-on passes, so seed yesterday.
    const growId = await seedGrow(request, state, 'chart', {
      started_on: utcDateDaysAgo(1),
    });
    await bindRoles(request, growId, { temperature: 'sensor.grow_temperature' });
    // Wait for a live mock reading, so the tooltip below carries
    // real values.
    await expect
      .poll(async () => {
        const env = await api<{ temperature_c: number | null }>(
          request,
          'GET',
          `api/grows/${growId}/env`,
        );
        return env.temperature_c !== null;
      })
      .toBe(true);
    // Log entries auto-capture bound sensors; three give the chart
    // a line to draw. The waits space the readings out in time.
    await logCapturedReadings(request, growId, page);
  },
);

Given(
  'a grow with a bound temperature sensor and a reading',
  async ({ page, request, state }: World) => {
    const growId = await seedGrow(request, state, 'band');
    await bindRoles(request, growId, { temperature: 'sensor.grow_temperature' });
    await logRoleNote(request, growId, 'reading');
    await page.waitForTimeout(1_200);
  },
);

When('the grower looks at the temperature chart', async ({ page, state }: World) => {
  await page.goto(url(`/grows/${state.lastGrowId}`));
  await tempChart(page).expectVisible();
});

Then("the axis names the grower's unit", async ({ page }: World) => {
  const svg = tempChart(page).svg;
  await expect(svg.getByText('°C', { exact: true })).toHaveCount(1);
  await expect(svg.getByText('°F', { exact: false })).toHaveCount(0);
  expect(
    await svg.locator('text').count(),
    'axis name plus tick labels rendered',
  ).toBeGreaterThanOrEqual(4);
});

Then('the line is drawn', async ({ page }: World) => {
  // The series draws (not a bare frame): the line is a path.
  await expect(tempChart(page).svg.locator('path').first()).toBeAttached();
});

Then('hovering the chart reveals the reading with its time', async ({ page }: World) => {
  const chart = tempChart(page);
  await chart.hoverCenter();
  // A UTC timestamp headed by its Day/Night word, then the smoothed
  // mean and the raw reading, each with its unit.
  await expect(chart.card.getByText(/UTC — (Day|Night)/)).toBeVisible();
  await expect(chart.card.getByText(/mean [\d.,]+ °C/)).toBeVisible();
  await expect(chart.card.getByText(/raw [\d.,]+ °C/)).toBeVisible();
});

Then('the tolerance band spans the day flat', async ({ page, request, state }: World) => {
  // Default tolerances (average/average): the band edges are the
  // 60–80 °F alert thresholds, in °C — flat, whatever the phase.
  const history = await api<{ bands: BandSegment[] }>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/history?role=temperature&window=day`,
  );
  expect(history.bands.length, 'one flat band spans the window').toBeGreaterThanOrEqual(1);
  for (const band of history.bands) {
    expect(band.light_on, 'the band carries no light state').toBeNull();
    expect(band.min).toBeCloseTo(15.56, 1);
    expect(band.max).toBeCloseTo(26.67, 1);
  }

  // Visible: the shading renders behind the line as filled regions.
  expect(await bandRegions(tempChart(page).svg)).toHaveLength(1);
});

Then('a heat-sensitive grow pulls the band\'s ceiling down', async ({ request, state }: World) => {
  // A heat-sensitive grow draws a tighter ceiling (−3 °F ≈ −1.67 °C):
  // the band follows the grow's tolerances, not a fixed preset.
  const sensitiveId = await createGrow(request, uniqueName('E2E Temp Band Sensitive'), {
    heat_tolerance: 'sensitive',
  });
  await bindRoles(request, sensitiveId, { temperature: 'sensor.grow_temperature' });
  const sensitive = await api<{ bands: BandSegment[] }>(
    request,
    'GET',
    `api/grows/${sensitiveId}/history?role=temperature&window=day`,
  );
  for (const band of sensitive.bands) {
    expect(band.max, 'sensitive heat pulls the ceiling down').toBeCloseTo(25.0, 1);
    expect(band.min, 'an average cold tolerance keeps the floor').toBeCloseTo(15.56, 1);
  }
});
