// Environment chart steps (humidity, VPD, soil moisture, CO₂).
// Role-chart locators and the axis-tooltip hover live on the
// RoleChart page object; the binding/live-wait pair and the
// log-entry reading capture are API seeding, so they live in
// ../helpers with createGrow and friends.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import {
  api,
  awaitBindingsLive,
  bandRegions,
  bindRoles,
  logCapturedReadings,
  logRoleNote,
  url,
  type BandSegment,
} from '../helpers';
import { chartOf, hoverCenter } from '../pages/charts';
import { test, seedGrow, type World } from './state';

const { Given, Then, When } = createBdd(test);

/** The four roles every air-and-soil chart scenario feeds. */
const AIR_SOIL_BINDINGS = {
  temperature: 'sensor.grow_temperature',
  humidity: 'sensor.grow_humidity',
  soil_moisture: 'sensor.grow_soil_moisture',
  light: 'light.grow_led',
};

const humidityChart = (page: World['page']) => chartOf(page, 'humidity');
const vpdChart = (page: World['page']) => chartOf(page, 'vpd');
const soilChart = (page: World['page']) => chartOf(page, 'soil_moisture');
const co2Chart = (page: World['page']) => chartOf(page, 'co2');

Given('a grow with the air and soil sensors live', async ({ request, state }: World) => {
  const growId = await seedGrow(request, state, 'env-live');
  await bindRoles(request, growId, AIR_SOIL_BINDINGS);
  await awaitBindingsLive(request, growId, AIR_SOIL_BINDINGS);
});

Given(
  'a grow with its air and soil sensors bound and capturing',
  async ({ page, request, state }: World) => {
    const growId = await seedGrow(request, state, 'env-capturing');
    // VPD derives from the temperature + humidity pair, and the
    // light feeds the Air charts' night shading. The charts must be
    // mounted only after the mock entities are live, or the first
    // history fetch races the backend's sensor integration and no
    // tooltip ever renders.
    await bindRoles(request, growId, AIR_SOIL_BINDINGS);
    await awaitBindingsLive(request, growId, AIR_SOIL_BINDINGS);
    // Three log entries a beat apart auto-capture every bound
    // role, so each chart gets in-window points.
    await logCapturedReadings(request, growId, page);
  },
);

Given('a grow with a bound CO₂ sensor and a reading', async ({ page, request, state }: World) => {
  const growId = await seedGrow(request, state, 'co2');
  // The mock serves a CO₂ sensor, so binding it renders the card.
  await bindRoles(request, growId, { co2: 'sensor.grow_co2' });
  await logRoleNote(request, growId, 'reading');
  await page.waitForTimeout(1_200);
});

When('the grower looks at the humidity chart', async ({ page, state }: World) => {
  await page.goto(url(`/grows/${state.lastGrowId}`));
  await humidityChart(page).expectVisible();
});

When('the grower looks at the VPD chart', async ({ page, state }: World) => {
  await page.goto(url(`/grows/${state.lastGrowId}`));
  await vpdChart(page).expectVisible();
});

Then('the humidity axis speaks in percent', async ({ page }: World) => {
  expect(
    await humidityChart(page).svg.locator('text').filter({ hasText: '%' }).count(),
    'percent axis name plus tick labels',
  ).toBeGreaterThanOrEqual(2);
});

Then(
  'hovering the humidity chart reveals mean and raw readings with their time',
  async ({ page }: World) => {
    const chart = humidityChart(page);
    await chart.hoverCenter();
    // The UTC time headed by its Day/Night word, then the smoothed
    // mean and the raw reading, each with its unit.
    await expect(chart.card.getByText(/UTC — (Day|Night)/)).toBeVisible();
    await expect(chart.card.getByText(/mean [\d.,]+ %/)).toBeVisible();
    await expect(chart.card.getByText(/raw [\d.,]+ %/)).toBeVisible();
  },
);

Then('the humidity line is drawn', async ({ page }: World) => {
  // The data line itself is stroked, not a bare frame: an
  // unparseable adopted-theme colour once silently blanked every
  // line.
  await expect(
    humidityChart(page).svg.locator('path[stroke-width="2"]:not([d=""])').first(),
  ).toBeVisible();
});

Then('no tooltip ever names a synthetic series', async ({ page }: World) => {
  // An unnamed series leaked the renderer's "series0" filler into
  // the tooltip.
  await expect(page.getByText(/series\d/)).toHaveCount(0);
});

Then('the VPD axis speaks in kilopascals', async ({ page }: World) => {
  await expect(
    vpdChart(page).svg.locator('text').filter({ hasText: 'kPa' }).first(),
  ).toBeAttached();
});

Then('hovering the VPD chart reveals the mean reading with its time', async ({ page }: World) => {
  const chart = vpdChart(page);
  await chart.hoverCenter();
  await expect(chart.card.getByText(/UTC — (Day|Night)/)).toBeVisible();
  await expect(chart.card.getByText(/mean [\d.,]+ kPa/)).toBeVisible();
});

Then('the soil moisture axis speaks in percent', async ({ page }: World) => {
  await expect(
    soilChart(page).svg.locator('text').filter({ hasText: '%' }).first(),
  ).toBeAttached();
});

Then(
  'hovering the soil moisture chart reveals its reading with its time',
  async ({ page }: World) => {
    const chart = soilChart(page);
    await chart.hoverCenter();
    await expect(chart.card.getByText(/%.*UTC/)).toBeVisible();
  },
);

Then('the band editor shares the soil card', async ({ page }: World) => {
  await expect(soilChart(page).card.getByLabel('Band min %')).toBeVisible();
});

Then('the unbound CO₂ role renders no card at all', async ({ page }: World) => {
  // The card-visibility rule renders nothing for the unbound role —
  // no heading, no svg, no placeholder text anywhere on the page.
  // This grow leaves CO₂ unbound (the mock serves a CO₂ sensor, but
  // nothing here binds it). The card locator is the role-chart's own:
  // its svg-owned query covers the whole card, heading included.
  await expect(chartOf(page, 'co2').card).toHaveCount(0);
  await expect(page.getByText('No sensor bound for this role.')).toHaveCount(0);
});

Then('the CO₂ history carries no band', async ({ request, state }: World) => {
  const history = await api<{ bands: BandSegment[] }>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/history?role=co2&window=day`,
  );
  expect(history.bands, 'the API emits no band for CO₂').toEqual([]);
});

Then('the CO₂ chart shades nothing behind its line', async ({ page, state }: World) => {
  await page.goto(url(`/grows/${state.lastGrowId}`));
  const chart = co2Chart(page);
  await expect(chart.svg, 'the bound CO₂ card renders').toBeVisible();
  expect(await bandRegions(chart.svg), 'no shading behind the CO₂ line').toEqual([]);
});
