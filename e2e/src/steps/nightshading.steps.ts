// Night shading steps: the Day/Night strip under every chart — the
// bound light's observed history when a light entity is bound, the
// Light Cycle schedule otherwise — and the Light-card removal. The
// strip reading goes through the charts' RoleChart; the geometry
// walker (nightBlocks) lives in ../helpers behind it.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import { bindRoles, putLightCycle } from '../helpers';
import { chartOf } from '../pages/charts';
import { test, seedGrow, type World } from './state';

const { Given, Then, When } = createBdd(test);

/** Puts one explicit Light Cycle override, every phase at the same
 * hours — the grow's phase then cannot leak a preset default into
 * the assertion. */
async function putCycle(
  request: World['request'],
  growId: string,
  lightsOn: string,
  hoursOn: number,
): Promise<void> {
  await putLightCycle(request, growId, lightsOn, {
    germination: hoursOn,
    seedling: hoursOn,
    vegetative: hoursOn,
    flower: hoursOn,
  });
}

Given('a grow a week old with only a thermometer bound', async ({ request, state }: World) => {
  // Started eight days ago, so the whole week window sits inside
  // the grow's lifetime: every local day then carries the cycle's
  // own light/dark rhythm, and no pre-start stretch (which the
  // schedule shades as dark whatever the cycle) can dilute the
  // counts.
  const started = new Date(Date.now() - 8 * 24 * 3600 * 1000)
    .toISOString()
    .slice(0, 10);
  const growId = await seedGrow(request, state, 'night-cycle', {
    started_on: started,
  });
  await bindRoles(request, growId, { temperature: 'sensor.grow_temperature' });
});

Given('a twelve-hour Light Cycle starting at six', async ({ request, state }: World) => {
  // A 12 h cycle leaves a dark half-day.
  await putCycle(request, state.grows['night-cycle'], '06:00', 12);
});

Then("the strip holds the light's observed dark stretches", async ({ page, state }: World) => {
  // The mock's light staircase runs off → on → off anchored at
  // now−23 h / −20 h / −18 h, so the rolling week window holds at
  // least the two observed dark stretches in the Air chart's strip.
  const nights = await chartOf(page, 'temperature').nights();
  expect(nights.length, 'observed dark stretches fill the Air strip').toBeGreaterThanOrEqual(2);
  state.observedNights = nights.length;
});

Then('every night block is a slim lane under the axis', async ({ page }: World) => {
  await chartOf(page, 'temperature').expectNightsSlim();
});

Then("the root zone's strip carries the same nights", async ({ page, state }: World) => {
  // The Root zone carries the same story: soil moisture renders
  // through the same section and lays the same nights into its
  // strip.
  const soilNights = await chartOf(page, 'soil_moisture').nights();
  expect(
    soilNights.length,
    'the Root-zone strip carries the same nights',
  ).toBe(state.observedNights!);
});

Then('the cycle lays a night into every day of the week window', async ({ page }: World) => {
  // The week window holds a night per local day in the Air chart's
  // strip.
  await chartOf(page, 'temperature').expectNightsAtLeast(
    5,
    'the cycle schedule lays a night per day into the strip',
  );
});

When('the Light Cycle turns always-on', async ({ request, state }: World) => {
  // Always-on: no dark stretch anywhere in the grow's lifetime.
  await putCycle(request, state.grows['night-cycle'], '06:00', 24);
});

Then('the strip empties on the next load', async ({ page }: World) => {
  // The cycle edit reaches the chart only on the next page load.
  await page.reload();
  const air = chartOf(page, 'temperature');
  await air.expectVisible();
  await air.expectNoNights('24 h on leaves no night');
});

When('the Light Cycle returns to twelve hours', async ({ request, state }: World) => {
  // And a shorter cycle brings the nights back the same way.
  await putCycle(request, state.grows['night-cycle'], '06:00', 12);
});

Then('the nights return with it', async ({ page }: World) => {
  await page.reload();
  const air = chartOf(page, 'temperature');
  await air.expectVisible();
  await air.expectNightsAtLeast(5, 'the nights return with the cycle');
});
