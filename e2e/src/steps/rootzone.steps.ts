// Root zone steps: the lazy-mounting chart group under the grow
// page's Root zone heading, and its empty-window honesty. Covers
// 23-root-zone-lazy.
//
// The binding seeds and the shared bindAndAwaitLive helper stay here;
// the group's locators, the reveal/wander choreography and the
// fetch counters live in the RootZone page object.
//
// The fetch counters are this feature's whole point; they are
// captured per page in a WeakMap inside the page object, so entries
// never leak between scenarios (fresh page per scenario).
//
// The empty-window hint's sensor variant ("No readings in this
// window.", tolerance band drawn but no dots) is covered by the
// chart_option unit tests: the mock serves fresh points for every
// bound sensor, so no e2e can honestly reach that state here.

import { createBdd } from 'playwright-bdd';
import { expect, type APIRequestContext } from '@playwright/test';
import { api, bindAndAwaitLive, seedAction, utcDateDaysAgo } from '../helpers';
import { test, seedGrow, type World } from './state';
import { RootZone } from '../pages/root-zone';
import { GrowPage } from '../pages/grow-page';

const { Given, Then, When } = createBdd(test);

/** Logs one feed entry carrying pH/EC numbers. */
async function logFeed(
  request: APIRequestContext,
  growId: string,
  details: Record<string, number>,
  occurredAt: string,
): Promise<void> {
  await seedAction(request, growId, 'feed', occurredAt, details);
}

Given(
  'a grow whose Root zone roles are all bound and fed',
  async ({ page, request, state }: World) => {
    const growId = await seedGrow(request, state, 'root lazy');
    await bindAndAwaitLive(request, growId, {
      temperature: 'sensor.grow_temperature',
      humidity: 'sensor.grow_humidity',
      soil_moisture: 'sensor.grow_soil_moisture',
      light: 'light.grow_led',
    });
    // One feed entry gives pH and EC their scatter points, so all
    // three Root zone cards ride the same scroll (it auto-captures a
    // soil snapshot too).
    await logFeed(
      request,
      growId,
      { input_ph: 6.2, runoff_ph: 6.8, input_ec_us: 1200, runoff_ec_us: 1500 },
      new Date().toISOString(),
    );
    new RootZone(page).installFetchCounters(growId);
  },
);

When('the grower opens the grow page on a phone', async ({ page, state }: World) => {
  // A phone-class viewport pins the whole Root zone below the fold
  // while the Air charts (bound, four cards tall here) fill it.
  await page.setViewportSize({ width: 390, height: 700 });
  await new GrowPage(page).open(state.lastGrowId!);
});

Then(
  'the Root zone group waits below the fold, having fetched nothing',
  async ({ page }: World) => {
    await new RootZone(page).expectLazyBelowFold();
  },
);

When('the grower scrolls into the Root zone group', async ({ page }: World) => {
  await new RootZone(page).scrollIntoView();
});

Then('every Root zone chart mounts and fetches exactly once', async ({ page }: World) => {
  await new RootZone(page).expectMountedOnce();
});

When('the grower wanders away and back', async ({ page }: World) => {
  await new RootZone(page).wanderAwayAndBack();
});

Then('the charts fetch nothing more', async ({ page }: World) => {
  await new RootZone(page).expectNoRefetchOnReentry();
});

// The window switch lives in the History window group of the chart
// section; shared with the empty-window scenario.
When('the grower switches the history window to 24 hours', async ({ page }: World) => {
  await new RootZone(page).switchWindow('24h');
});

Then('each chart re-fetches exactly once, then settles', async ({ page }: World) => {
  await new RootZone(page).expectRefetchedOnceThenSettled();
});

Given(
  'a grow whose only feed entry sits outside the day window',
  async ({ request, state }: World) => {
    // The feed roles can honestly show an empty window against the
    // mock: their points come from feed actions, so one entry just
    // outside the selected window leaves the card bound (it has
    // data) yet empty (nothing in view).
    const growId = await seedGrow(request, state, 'empty window', {
      started_on: utcDateDaysAgo(3),
    });
    await logFeed(
      request,
      growId,
      { input_ph: 6.0, runoff_ph: 6.4, input_ec_us: 900, runoff_ec_us: 1100 },
      new Date(Date.now() - 25 * 60 * 60 * 1000).toISOString(),
    );
  },
);

When('the grower looks at the Root zone charts', async ({ page, state }: World) => {
  const growPage = new GrowPage(page);
  const rootZone = new RootZone(page);
  await growPage.open(state.lastGrowId!);
  await rootZone.reveal();
});

Then("the pH and EC cards render the week's entries", async ({ page }: World) => {
  await new RootZone(page).expectCardsVisible(['ph', 'ec']);
});

Then(
  'the pH and EC cards say they have no feed entries in this window',
  async ({ page }: World) => {
    await new RootZone(page).expectEmptyWindowHint(['ph', 'ec']);
  },
);

Then('an unbound role shows neither chart nor hint', async ({ page }: World) => {
  await new RootZone(page).expectUnboundRoleSilent('temperature');
});
