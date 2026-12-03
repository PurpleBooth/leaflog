// The Reference reading (D196) beside the smoothed main line (D197)
// and the Day/Night strip (D198): a Role's optional second binding
// outside the tent draws a second main line with its raw line under
// it, named "<Role> · reference" in the tooltip, and leaves nothing
// behind once unbound; the tent's line is the mean with the raw
// reading under it; the Air and the Root-zone charts both carry the
// strip, a block wearing its word only when it is wide enough.

import { expect, test, type Locator, type Page } from '@playwright/test';
import {
  api,
  createGrow,
  dismissOnboarding,
  nightBlocks,
  revealRootZone,
  stripLabels,
  url,
} from './helpers';

test.beforeAll(async ({ request }) => {
  await dismissOnboarding(request);
});

function chartSvg(page: Page, role: string): Locator {
  return page.locator(`svg[aria-label="${role} history"]`);
}

function cardOf(page: Page, role: string): Locator {
  return page.locator('.card', { has: chartSvg(page, role) });
}

/** Hovers the middle of one chart's SVG so the axis tooltip snaps. */
async function hoverCenter(page: Page, svg: Locator) {
  await svg.scrollIntoViewIfNeeded();
  const box = await svg.boundingBox();
  expect(box, 'chart laid out for hover').not.toBeNull();
  await page.mouse.move(box!.x + box!.width * 0.5, box!.y + box!.height * 0.5, {
    steps: 5,
  });
}

interface History {
  reference: { series: { points: unknown[] }; mean: { points: unknown[] } } | null;
  mean: { points: unknown[] };
  light: { start: string; end: string; on: boolean }[];
}

test('a bound Reference reading draws its lines until it is unbound, over the strip', async ({
  page,
  request,
}) => {
  // Started eight days ago, so the day window sits inside the grow's
  // lifetime and the cycle's rhythm, not a pre-start stretch, fills
  // the strip.
  const started = new Date(Date.now() - 8 * 86_400_000).toISOString().slice(0, 10);
  const growId = await createGrow(request, 'E2E Chart Reference', {
    started_on: started,
  });
  const bindings = {
    temperature: 'sensor.grow_temperature',
    soil_moisture: 'sensor.grow_soil_moisture',
  };
  await api(request, 'PUT', `api/grows/${growId}/bindings`, {
    bindings,
    references: { temperature: 'sensor.room_temperature' },
  });
  await api(request, 'PUT', `api/grows/${growId}/light-cycle`, {
    lights_on: '06:00',
    hours_on: { germination: 12, seedling: 12, vegetative: 12, flower: 12 },
  });

  // The view carries both maps; the tent's own entity is never a
  // valid reference for its Role.
  const view = await api<{ references: Record<string, string> }>(
    request,
    'GET',
    `api/grows/${growId}/bindings`,
  );
  expect(view!.references).toEqual({ temperature: 'sensor.room_temperature' });
  const rejected = await request.fetch(url(`api/grows/${growId}/bindings`), {
    method: 'PUT',
    data: JSON.stringify({
      bindings,
      references: { temperature: 'sensor.grow_temperature' },
    }),
    headers: { 'content-type': 'application/json' },
  });
  expect(rejected.status(), 'the tent entity is not its own reference').toBe(400);

  // The payload: a reference series with its mean, and a light
  // timeline partitioning the window.
  const history = await api<History>(
    request,
    'GET',
    `api/grows/${growId}/history?role=temperature&window=day`,
  );
  expect(history!.mean.points.length, 'the tent mean').toBeGreaterThan(0);
  expect(history!.reference?.series.points.length, 'the reference series').toBeGreaterThan(0);
  expect(history!.reference?.mean.points.length, 'the reference mean').toBeGreaterThan(0);
  expect(history!.light.some((stretch) => !stretch.on), 'a night in the window').toBe(true);

  await page.goto(url(`/grows/${growId}`));
  await revealRootZone(page);
  await page
    .getByRole('group', { name: 'History window' })
    .getByRole('button', { name: '24h', exact: true })
    .click();
  const temperature = chartSvg(page, 'temperature');
  await expect(temperature).toBeVisible();

  // Two main lines — the tent's mean and the reference's — each over
  // its faint raw line.
  await expect(
    temperature.locator('path[stroke-width="2"]:not([d=""])'),
    'the two mean lines',
  ).toHaveCount(2);
  // zrender's svg renderer omits stroke-width for 1px strokes and
  // writes the line's opacity as stroke-opacity.
  await expect(
    temperature.locator('path[stroke-opacity="0.35"]'),
    'the two raw lines',
  ).toHaveCount(2);

  // The tooltip: time with its Day/Night word, the tent's mean and
  // raw, then the reference's mean and raw under its catalogue name.
  const tempCard = cardOf(page, 'temperature');
  await hoverCenter(page, temperature);
  await expect(tempCard.getByText(/UTC — (Day|Night)/)).toBeVisible();
  await expect(tempCard.getByText(/mean [\d.,]+ °C/)).toBeVisible();
  await expect(tempCard.getByText(/raw [\d.,]+ °C/)).toBeVisible();
  await expect(
    tempCard.getByText(/Temperature · reference: mean [\d.,]+ °C/),
  ).toBeVisible();
  await expect(
    tempCard.getByText(/Temperature · reference: raw [\d.,]+ °C/),
  ).toBeVisible();

  // The strip: a 12 h cycle fills half the day window with a night
  // wide enough to wear its word, on the Air chart and on the
  // Root-zone chart alike.
  const soil = chartSvg(page, 'soil_moisture');
  await expect(soil).toBeVisible();
  for (const svg of [temperature, soil]) {
    expect((await nightBlocks(svg)).length, 'a night block').toBeGreaterThanOrEqual(1);
    const labels = await stripLabels(svg);
    expect(labels, 'a wide block wears its word').toContain('Night');
    expect(labels).toContain('Day');
  }

  // Unbound: the next load leaves no series, no name and no slot.
  await api(request, 'PUT', `api/grows/${growId}/bindings`, {
    bindings,
    references: {},
  });
  const unbound = await api<History>(
    request,
    'GET',
    `api/grows/${growId}/history?role=temperature&window=day`,
  );
  expect(unbound!.reference).toBeNull();
  await page.reload();
  await revealRootZone(page);
  await expect(temperature).toBeVisible();
  await expect(
    temperature.locator('path[stroke-width="2"]:not([d=""])'),
    'the tent mean alone',
  ).toHaveCount(1);
  await hoverCenter(page, temperature);
  await expect(tempCard.getByText(/mean [\d.,]+ °C/)).toBeVisible();
  await expect(tempCard.getByText(/reference/)).toHaveCount(0);
});
