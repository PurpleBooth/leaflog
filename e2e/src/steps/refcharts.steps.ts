// Chart-reference and adopted-theme steps: a role's optional second
// binding outside the tent (its reference reading), and the chart
// rendering under an adopted Home Assistant theme. Covers
// 33-chart-reference and 27-adopted-theme-charts. The role-chart
// locators, the hover, the captured-readings seeding and the
// adopted-theme framing live on ../pages/charts.
//
// The reference regression's history: the app used to adopt the
// parent palette as oklch() custom properties — which the CSS engine
// wears happily but the chart renderer's own colour parser cannot
// read, so every accent-stroked mark silently vanished under an
// adopted theme. The fix serializes the adoption as rgb()/rgba() —
// parseable by the CSS engine, Tailwind's opacity modifiers and the
// renderer alike — and the chart probes reject unparseable formats
// before they reach the option builder.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import {
  AdoptedThemeFrame,
  chartOf,
  hoverCenter,
} from '../pages/charts';
import {
  api,
  bindAndAwaitLive,
  logCapturedReadings,
  nightBlocks,
  putLightCycle,
  revealRootZone,
  stripLabels,
  url,
} from '../helpers';
import { historyWindowControl } from '../pages/grow-page';
import { test, seedGrow, type World } from './state';

const { Given, Then, When } = createBdd(test);

const tempChart = (page: World['page']) => chartOf(page, 'temperature');
const soilChart = (page: World['page']) => chartOf(page, 'soil_moisture');
const adopted = (page: World['page']) => new AdoptedThemeFrame(page);

// --- The adopted theme (27-adopted-theme-charts) ------------------

Given(
  'a grow with bound air sensors and captured readings',
  async ({ page, request, state }: World) => {
    const growId = await seedGrow(request, state, 'adopted theme');
    // Bind the mock-fed air roles so the section draws real lines.
    await bindAndAwaitLive(request, growId, {
      temperature: 'sensor.grow_temperature',
      humidity: 'sensor.grow_humidity',
    });
    await logCapturedReadings(request, growId, page);
  },
);

When('the grower opens the app under an adopted hex theme', async ({ page, state }: World) => {
  // Establish the app origin first, then swap the document for the
  // framed parent page (setContent keeps the origin, so the app's
  // parent-theme reader can read our hex variables).
  await page.goto(url(`/grows/${state.lastGrowId}`));
  await page.setContent(adopted(page).parentDocument(url(`/grows/${state.lastGrowId}`)));
});

Then('the adoption reaches the app as plain sRGB colours', async ({ page }: World) => {
  // Exactly the converted parent colours, never the oklch()
  // serialization that blanked the charts.
  const style = adopted(page).root();
  await expect.poll(() => style.getAttribute('style')).toContain('--color-primary: rgb(124, 77, 255)');
  expect(await style.getAttribute('style')).not.toContain('oklch(');
});

Then('the temperature line strokes exactly the adopted colour', async ({ page }: World) => {
  const tempSvg = adopted(page).svg('temperature');
  await expect(tempSvg).toBeVisible();
  // The regression itself: the data line is stroked in exactly the
  // adopted colour — proof the renderer parsed it, not merely that a
  // path exists.
  const line = tempSvg.locator('path[stroke-width="2"]:not([d=""])').first();
  await expect(line).toBeVisible();
  await expect(line).toHaveAttribute('stroke', 'rgb(124, 77, 255)');
});

Then('the target band rides the same accent', async ({ page }: World) => {
  // The Target Band used to vanish under an adopted theme too.
  const tempSvg = adopted(page).svg('temperature');
  const band = tempSvg.locator('path[fill="rgb(124, 77, 255)"]').first();
  await expect(band).toBeAttached();
});

When('the grower hovers the temperature chart', async ({ page }: World) => {
  await hoverCenter(page, adopted(page).svg('temperature'));
});

Then("every air card's tooltip speaks plainly", async ({ page }: World) => {
  // One hover, every air card's tooltip at the same timestamp — the
  // connect crosshair still syncs — and no synthetic "series0"
  // prefix anywhere.
  const theme = adopted(page);
  const tempCard = theme.card('temperature');
  await expect(tempCard.getByText(/°C.*UTC/).first()).toBeVisible();
  const humidityCard = theme.card('humidity');
  await expect(humidityCard.getByText(/%.*UTC/).first()).toBeVisible();
  await expect(theme.frame().getByText(/series\d/)).toHaveCount(0);
});

// --- The reference reading (33-chart-reference) -------------------

/** The reference feature's binding maps; the unbind step writes the
 *  same bindings with the references emptied. */
const TENT_BINDINGS = {
  temperature: 'sensor.grow_temperature',
  soil_moisture: 'sensor.grow_soil_moisture',
};

/** The reference history payload: a reference series with its mean,
 *  and a light timeline partitioning the window. */
interface History {
  reference: { series: { points: unknown[] }; mean: { points: unknown[] } } | null;
  mean: { points: unknown[] };
  light: { start: string; end: string; on: boolean }[];
}

Given('a grow bound inside and outside the tent', async ({ request, state }: World) => {
  // Started eight days ago, so the day window sits inside the grow's
  // lifetime and the cycle's rhythm, not a pre-start stretch, fills
  // the strip. No availability poll here — the original seeds the
  // reference directly and lets the chart steps prove it live.
  const growId = await seedGrow(request, state, 'reference', {
    started_on: new Date(Date.now() - 8 * 86_400_000).toISOString().slice(0, 10),
  });
  await api(request, 'PUT', `api/grows/${growId}/bindings`, {
    bindings: TENT_BINDINGS,
    references: { temperature: 'sensor.room_temperature' },
  });
  await putLightCycle(request, growId, '06:00', {
    germination: 12,
    seedling: 12,
    vegetative: 12,
    flower: 12,
  });
});

Then('the tent refuses to be its own reference', async ({ request, state }: World) => {
  // The view carries both maps; the tent's own entity is never a
  // valid reference for its Role.
  const growId = state.lastGrowId!;
  const view = await api<{ references: Record<string, string> }>(
    request,
    'GET',
    `api/grows/${growId}/bindings`,
  );
  expect(view!.references).toEqual({ temperature: 'sensor.room_temperature' });
  const rejected = await request.fetch(url(`api/grows/${growId}/bindings`), {
    method: 'PUT',
    data: JSON.stringify({
      bindings: TENT_BINDINGS,
      references: { temperature: 'sensor.grow_temperature' },
    }),
    headers: { 'content-type': 'application/json' },
  });
  expect(rejected.status(), 'the tent entity is not its own reference').toBe(400);
});

Then('the day window carries both lines and a night', async ({ request, state }: World) => {
  const history = await api<History>(
    request,
    'GET',
    `api/grows/${state.lastGrowId!}/history?role=temperature&window=day`,
  );
  expect(history!.mean.points.length, 'the tent mean').toBeGreaterThan(0);
  expect(history!.reference?.series.points.length, 'the reference series').toBeGreaterThan(0);
  expect(history!.reference?.mean.points.length, 'the reference mean').toBeGreaterThan(0);
  expect(history!.light.some((stretch) => !stretch.on), 'a night in the window').toBe(true);
});

When('the grower looks at the Root zone charts in the day window', async ({ page, state }: World) => {
  await page.goto(url(`/grows/${state.lastGrowId}`));
  await revealRootZone(page);
  await historyWindowControl(page).getByRole('button', { name: '24h', exact: true }).click();
  await tempChart(page).expectVisible();
});

Then('the tent and the reference each draw a mean over a raw line', async ({ page }: World) => {
  const temperature = tempChart(page).svg;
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
});

Then("the tooltip names the reference beside the tent's readings", async ({ page }: World) => {
  // The tooltip: time with its Day/Night word, the tent's mean and
  // raw, then the reference's mean and raw under its catalogue name.
  const chart = tempChart(page);
  await chart.hoverCenter();
  await expect(chart.card.getByText(/UTC — (Day|Night)/)).toBeVisible();
  await expect(chart.card.getByText(/mean [\d.,]+ °C/)).toBeVisible();
  await expect(chart.card.getByText(/raw [\d.,]+ °C/)).toBeVisible();
  await expect(
    chart.card.getByText(/Temperature · reference: mean [\d.,]+ °C/),
  ).toBeVisible();
  await expect(
    chart.card.getByText(/Temperature · reference: raw [\d.,]+ °C/),
  ).toBeVisible();
});

// \/ escapes the slash in a Cucumber expression (an unescaped /
// means alternatives: "Day" or "Night", never the literal text).
Then('the Day\\/Night strip wears its words on every chart', async ({ page }: World) => {
  // The strip: a 12 h cycle fills half the day window with a night
  // wide enough to wear its word, on the Air chart and on the
  // Root-zone chart alike.
  const soil = soilChart(page).svg;
  await expect(soil).toBeVisible();
  for (const svg of [tempChart(page).svg, soil]) {
    expect((await nightBlocks(svg)).length, 'a night block').toBeGreaterThanOrEqual(1);
    const labels = await stripLabels(svg);
    expect(labels, 'a wide block wears its word').toContain('Night');
    expect(labels).toContain('Day');
  }
});

When('the grower unbinds the reference', async ({ page, request, state }: World) => {
  await api(request, 'PUT', `api/grows/${state.lastGrowId!}/bindings`, {
    bindings: TENT_BINDINGS,
    references: {},
  });
  const unbound = await api<History>(
    request,
    'GET',
    `api/grows/${state.lastGrowId!}/history?role=temperature&window=day`,
  );
  expect(unbound!.reference).toBeNull();
  await page.reload();
  await revealRootZone(page);
});

Then("the next load draws only the tent's line", async ({ page }: World) => {
  // No series, no name and no slot left behind.
  const chart = tempChart(page);
  await chart.expectVisible();
  await expect(
    chart.svg.locator('path[stroke-width="2"]:not([d=""])'),
    'the tent mean alone',
  ).toHaveCount(1);
  await chart.hoverCenter();
  await expect(chart.card.getByText(/mean [\d.,]+ °C/)).toBeVisible();
  await expect(chart.card.getByText(/reference/)).toHaveCount(0);
});
