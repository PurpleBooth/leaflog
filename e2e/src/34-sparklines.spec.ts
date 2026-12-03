// The environment tiles' sparklines (D199): each tile on the grow
// overview's environment strip carries one ECharts chart under its
// value — the Day mean, the Reference reading's mean when one is
// bound, and a 3 px Day/Night strip at the foot — with no axes, grid
// or legend, and the role charts' tooltip on hover. Seeded like the
// role charts: bound sensors whose log entries auto-capture, plus an
// explicit Light Cycle so the day window has nights.

import { expect, test, type Locator, type Page } from '@playwright/test';
import { api, createGrow, createPlant, dismissOnboarding, url } from './helpers';

test.beforeAll(async ({ request }) => {
  await dismissOnboarding(request);
});

const TILES = [
  { label: 'Temp', role: 'temperature' },
  { label: 'RH', role: 'humidity' },
  { label: 'VPD', role: 'vpd' },
  { label: 'CO₂', role: 'co2' },
  { label: 'Soil moisture', role: 'soil_moisture' },
];

/** One environment tile, found by its exact label inside the strip. */
function tile(page: Page, label: string): Locator {
  return page
    .locator('#env-strip')
    .getByText(label, { exact: true })
    .locator('xpath=..');
}

/** The heights of every filled, painting path in a sparkline's svg:
 *  symbols are off and no area fills, so those are the Day/Night
 *  strip's night blocks — the 3 px lane at the svg's foot. */
async function stripHeights(svg: Locator): Promise<number[]> {
  return svg.evaluate((root) =>
    Array.from(
      root.querySelectorAll<SVGPathElement>('path[fill]:not([fill="none"])'),
    )
      .filter((path) => !path.closest('clipPath'))
      .map((path) => path.getBoundingClientRect().height),
  );
}

test('every environment tile carries one sparkline with a hairline Day/Night strip', async ({
  page,
  request,
}) => {
  const growId = await createGrow(request, 'E2E Sparklines');
  await createPlant(request, growId, 'E2E Sparkline Plant');
  await api(request, 'PUT', `api/grows/${growId}/bindings`, {
    bindings: {
      temperature: 'sensor.grow_temperature',
      humidity: 'sensor.grow_humidity',
      co2: 'sensor.grow_co2',
      soil_moisture: 'sensor.grow_soil_moisture',
    },
    references: { temperature: 'sensor.room_temperature' },
  });
  await api(request, 'PUT', `api/grows/${growId}/light-cycle`, {
    lights_on: '06:00',
    hours_on: { germination: 12, seedling: 12, vegetative: 12, flower: 12 },
  });
  await expect
    .poll(async () => {
      const env = await api<{
        bindings: Array<{ role: string; available: boolean }>;
      }>(request, 'GET', `api/grows/${growId}/env`);
      return env!.bindings.every((binding) => binding.available);
    }, { timeout: 10_000 })
    .toBe(true);

  // Three log entries auto-capture every bound role (spec §4.2), so
  // each day history has points to smooth.
  for (const note of ['first', 'second', 'third']) {
    await api(request, 'POST', `api/grows/${growId}/actions`, {
      plant_ids: [],
      occurred_at: new Date().toISOString(),
      action_type: 'note',
      details: {},
      notes: note,
      appearance_tags: [],
    });
    await page.waitForTimeout(1_200);
  }

  await page.goto(url(`/grows/${growId}`));
  for (const { label, role } of TILES) {
    const card = tile(page, label);
    const sparkline = card.locator(`svg[aria-label="${role} sparkline"]`);
    await expect(sparkline).toBeVisible();
    await expect(card.locator('svg')).toHaveCount(1);
    expect(
      await sparkline.locator('text').count(),
      `${label}: a sparkline prints no word`,
    ).toBe(0);
    const heights = await stripHeights(sparkline);
    expect(heights.length, `${label}: the strip paints its nights`).toBeGreaterThan(0);
    for (const height of heights) {
      expect(height, `${label}: the strip is a hairline`).toBeGreaterThanOrEqual(2);
      expect(height, `${label}: the strip is a hairline`).toBeLessThanOrEqual(5);
    }
  }

  // The tooltip is the role charts': the Day/Night word over the
  // mean, the Reference reading named beside it.
  const temp = tile(page, 'Temp');
  const svg = temp.locator('svg[aria-label="temperature sparkline"]');
  await svg.scrollIntoViewIfNeeded();
  const box = await svg.boundingBox();
  expect(box, 'sparkline laid out for hover').not.toBeNull();
  await page.mouse.move(box!.x + box!.width * 0.5, box!.y + box!.height * 0.5, {
    steps: 5,
  });
  await expect(temp.getByText(/UTC — (Day|Night)/)).toBeVisible();
  await expect(temp.getByText(/mean [\d.,]+ °C/)).toBeVisible();
  await expect(temp.getByText(/· reference/)).toBeVisible();
});
