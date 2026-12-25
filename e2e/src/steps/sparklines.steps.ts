// Sparkline steps: the running grows' sparklines on the Grows
// page's cards, and the grow page's environment strip that carries
// none. Covers 34-sparklines. The card lookup, its sparklines and
// the strip walker are page-object observations
// (../pages/charts); the seeding is the role charts'.
//
// Seeded like the role charts: bound sensors whose log entries
// auto-capture, plus an explicit Light Cycle so the day window has
// nights.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import {
  bindAndAwaitLive,
  createPlant,
  logCapturedReadings,
  putLightCycle,
  url,
  utcDateDaysAgo,
} from '../helpers';
import { GrowCard, hoverCenter } from '../pages/charts';
import { EnvStrip, SPARKLINE_TILES } from '../pages/env-strip';
import { test, seedGrow, type World } from './state';

const { Given, Then, When } = createBdd(test);

const TILES = SPARKLINE_TILES;

const growCard = (page: World['page'], state: World['state']) =>
  new GrowCard(page, state.names['sparklines']!);

Given(
  'a running grow with bound sensors and a reference reading',
  async ({ page, request, state }: World) => {
    // The strip and tooltips need a populated light timeline; a grow
    // started today has none until its first lights-on passes (and
    // none at all around UTC midnight), so seed yesterday.
    const growId = await seedGrow(request, state, 'sparklines', {
      started_on: utcDateDaysAgo(1),
    });
    await createPlant(request, growId, `${state.names['sparklines']!} Plant`)
      .then((plantId) => {
        state.plants.plant = plantId;
      });
    await bindAndAwaitLive(
      request,
      growId,
      {
        temperature: 'sensor.grow_temperature',
        humidity: 'sensor.grow_humidity',
        co2: 'sensor.grow_co2',
        soil_moisture: 'sensor.grow_soil_moisture',
      },
      { temperature: 'sensor.room_temperature' },
    );
    await putLightCycle(request, growId, '06:00', {
      germination: 12,
      seedling: 12,
      vegetative: 12,
      flower: 12,
    });
    // The card is found by its name on the Grows page; the alias
    // name is unique per run, so the lookup can only find this
    // scenario's card.
    await logCapturedReadings(request, growId, page);
  },
);

Then(
  "the grow's card carries one sparkline per charted role",
  async ({ page, state }: World) => {
    const card = growCard(page, state);
    await card.root.scrollIntoViewIfNeeded();
    await expect(card.sparklines()).toHaveCount(TILES.length);
    // The sparklines are the card's whole charts: no whole-run
    // chart rides under them.
    await expect(
      card.root.locator('svg[role="img"]:not([aria-label$=" sparkline"])'),
    ).toHaveCount(0);
    for (const { label, role } of TILES) {
      const caption = card.root.getByText(label, { exact: true });
      await expect(caption).toBeVisible();
      const sparkline = card.sparkline(role);
      await expect(sparkline).toBeVisible();
      expect(
        await sparkline.locator('text').count(),
        `${label}: a sparkline prints no word`,
      ).toBe(0);
      const heights = await card.stripHeights(role);
      expect(heights.length, `${label}: the strip paints its nights`).toBeGreaterThan(0);
      for (const height of heights) {
        expect(height, `${label}: the strip is a hairline`).toBeGreaterThanOrEqual(2);
        expect(height, `${label}: the strip is a hairline`).toBeLessThanOrEqual(5);
      }
    }
  },
);

When('the grower hovers a sparkline', async ({ page, state }: World) => {
  await hoverCenter(page, growCard(page, state).sparkline('temperature'));
});

Then("the card tells the day's story", async ({ page, state }: World) => {
  // The tooltip is the role charts': the Day/Night word over the
  // mean, the Reference reading named beside it.
  const card = growCard(page, state);
  await expect(card.root.getByText(/UTC — (Day|Night)/)).toBeVisible();
  await expect(card.root.getByText(/mean [\d.,]+ °C/)).toBeVisible();
  await expect(card.root.getByText(/· reference/)).toBeVisible();
});

Then('the environment strip carries no sparkline', async ({ page, state }: World) => {
  // The grow page's environment strip carries no sparkline; its
  // role charts stay lazy below the strip.
  await page.goto(url(`/grows/${state.lastGrowId}`));
  const strip = new EnvStrip(page);
  await expect(strip.stripLocator()).toBeVisible();
  await strip.expectNoCharts();
});
