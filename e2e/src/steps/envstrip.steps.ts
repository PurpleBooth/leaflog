// Environment section steps: the live reading strip, the shared
// history window and the not-measured card. Viewport choreography,
// wire waits and API seeding stay here; locators, geometry walkers
// and observations live in the GrowPage and EnvStrip page objects.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import {
  api,
  bindAndAwaitLive,
  bindRoles,
  createSchedule,
  expectNoReload,
  logCapturedReadings,
  url,
} from '../helpers';
import { seedGrow, test, type World } from './state';
import { EnvStrip } from '../pages/env-strip';
import { GrowPage } from '../pages/grow-page';

const { Given, Then, When } = createBdd(test);

// The mock entities the strip's two roles read from.
const TEMP_HUM = {
  temperature: 'sensor.grow_temperature',
  humidity: 'sensor.grow_humidity',
};

Given(
  'a grow with live temperature and humidity sensors',
  async ({ request, state }: World) => {
    // Live mock-HA sensors feed the tiles so the assertions run on
    // real values, not dashes.
    const growId = await seedGrow(request, state, 'strip');
    await bindRoles(request, growId, TEMP_HUM);
    await expect
      .poll(async () => {
        const env = await api<{
          bindings: Array<{ role: string; available: boolean }>;
          temperature_c: number | null;
          humidity_pct: number | null;
        }>(request, 'GET', `api/grows/${growId}/env`);
        return (
          env.bindings.every((binding) => binding.available) &&
          env.temperature_c !== null &&
          env.humidity_pct !== null
        );
      }, { timeout: 10_000 })
      .toBe(true);
  },
);

Given(
  'a grow with bound temperature and humidity sensors',
  async ({ request, state }: World) => {
    const growId = await seedGrow(request, state, 'stripfail');
    await bindRoles(request, growId, TEMP_HUM);
  },
);

Given(
  'a grow with a feeding schedule, live sensors and a logged history',
  async ({ request, state }: World) => {
    const scheduleId = await createSchedule(request, 'Env Section Chart');
    const growId = await seedGrow(request, state, 'section', {
      feed_schedule_id: scheduleId,
    });
    await bindAndAwaitLive(request, growId, TEMP_HUM);
    // Snapshot-only scenarios: no spacing needed between notes.
    await logCapturedReadings(request, growId, undefined, 0);
  },
);

Given(
  'a grow with live sensors and a logged history',
  async ({ request, state }: World) => {
    const growId = await seedGrow(request, state, 'window');
    await bindAndAwaitLive(request, growId, TEMP_HUM);
    await logCapturedReadings(request, growId, undefined, 0);
  },
);

Given(
  'a grow with only a temperature sensor bound',
  async ({ request, state }: World) => {
    // Partial on purpose: only temperature is bound, so humidity, CO₂
    // and soil moisture keep neither a chart card nor a binding row.
    // Light stays unbound too but chips nowhere — its card is
    // retired; a light binding would only feed the Air charts' night
    // shading.
    const growId = await seedGrow(request, state, 'partial');
    await bindAndAwaitLive(request, growId, {
      temperature: 'sensor.grow_temperature',
    });
  },
);

Given('a grow with every sensor bound', async ({ request, state }: World) => {
  const growId = await seedGrow(request, state, 'full');
  await bindAndAwaitLive(request, growId, {
    temperature: 'sensor.grow_temperature',
    humidity: 'sensor.grow_humidity',
    co2: 'sensor.grow_co2',
    light: 'light.grow_led',
    soil_moisture: 'sensor.grow_soil_moisture',
  });
});

When('the grower opens the grow page', async ({ page, state }: World) => {
  const growPage = new GrowPage(page);
  await growPage.open(state.lastGrowId!);
  await growPage.expectEnvironmentMounted();
});

When('the grower narrows the screen to a phone', async ({ page }: World) => {
  await page.setViewportSize({ width: 390, height: 844 });
});

When(
  'the grower narrows the screen as far as it goes',
  async ({ page }: World) => {
    await page.setViewportSize({ width: 320, height: 480 });
  },
);

When(
  'the grower switches the history window to a day',
  async ({ page }: World) => {
    await new GrowPage(page).switchWindow('24h');
  },
);

When(
  'the grower switches the history window back to a week',
  async ({ page }: World) => {
    await new GrowPage(page).switchWindow('7d');
  },
);

When('the temperature history stops answering', async ({ page, state }: World) => {
  // Abort the temperature role's history fetches: the next window
  // switch fails them, and the bound card must degrade in place.
  state.historyRoute = url(
    `api/grows/${state.lastGrowId}/history*role=temperature*`,
  );
  await page.route(state.historyRoute!, (route) => route.abort());
});

When('the history answers again', async ({ page, state }: World) => {
  await page.unroute(state.historyRoute!);
});

When('the grower narrows the window to a day, every chart refetching', async ({ page }: World) => {
  // Every card follows the shared window: wait for both bound roles'
  // refetches to come back for the day window.
  const dayFetches = ['temperature', 'humidity'].map((role) =>
    page
      .waitForResponse(
        (response) =>
          response.url().includes(`history?role=${role}&window=day`) &&
          response.status() === 200,
      )
      .then(() => undefined),
  );
  await new GrowPage(page).switchWindow('24h');
  await Promise.all(dayFetches);
});

When('the grower widens the window to a month', async ({ page }: World) => {
  const monthFetch = page.waitForResponse(
    (response) =>
      response.url().includes('history?role=temperature&window=month') &&
      response.status() === 200,
  );
  await new GrowPage(page).switchWindow('30d');
  await monthFetch;
});

When('the grower visits the page again', async ({ page }: World) => {
  // A fresh page load reads the stored window, not the default.
  await page.reload();
  await new GrowPage(page).expectChartVisible('temperature');
});

When('the grower follows the humidity chip', async ({ page }: World) => {
  await new GrowPage(page).followChip('Humidity Bind');
});

Then('the RH band footnote rides under the strip', async ({ page }: World) => {
  await new EnvStrip(page).expectBandFootnote();
});

Then(
  'the bound roles draw their charts, with no placeholder for the unbound',
  async ({ page }: World) => {
    await new GrowPage(page).expectBoundCharts(['temperature', 'humidity', 'vpd']);
  },
);

Then(
  'the section owns the only history window control',
  async ({ page }: World) => {
    await new GrowPage(page).expectOnlySharedWindowControl();
  },
);

Then('the control shows the day as active', async ({ page }: World) => {
  await new GrowPage(page).expectWindowActive('24h');
});

Then('the temperature chart keeps drawing', async ({ page }: World) => {
  await new GrowPage(page).expectChartVisible('temperature');
});

Then('the five tiles share one full-width row', async ({ page }: World) => {
  await new EnvStrip(page).expectTilesInOneRow();
});

Then('the page never spills sideways', async ({ page }: World) => {
  await new EnvStrip(page).expectNoHorizontalOverflow();
});

Then('the tiles sit two per row', async ({ page }: World) => {
  await new EnvStrip(page).expectTilesTwoPerRow();
});

Then('each tile takes the full row', async ({ page }: World) => {
  await new EnvStrip(page).expectTilesFullRow();
});

Then(
  'the temperature card stays and names the failure',
  async ({ page }: World) => {
    await new GrowPage(page).expectChartFailureBanner('temperature');
  },
);

Then('the failure banner clears', async ({ page }: World) => {
  await new GrowPage(page).expectChartBannerGone('temperature');
});

Then(
  'the control offers three windows with a week active',
  async ({ page }: World) => {
    await new GrowPage(page).expectDefaultWeekWindow();
  },
);

Then(
  'no chart card carries a window control of its own',
  async ({ page }: World) => {
    await new GrowPage(page).expectCardsControlFree(['temperature', 'humidity']);
  },
);

Then(
  "the choice is remembered under the app's own key",
  async ({ page }: World) => {
    await new GrowPage(page).expectHistoryWindowStored('month');
  },
);

Then('the next visit opens with the month window', async ({ page }: World) => {
  const growPage = new GrowPage(page);
  await growPage.expectWindowActive('30d');
  await growPage.expectWindowInactive('7d');
});

Then(
  'the section is called Environment, with no separate History heading',
  async ({ page }: World) => {
    await new GrowPage(page).expectEnvironmentHeadingOnly();
  },
);

Then(
  'the live tiles sit inside the section above the first chart',
  async ({ page }: World) => {
    // The env strip renders inside the page, above the first chart card.
    await new EnvStrip(page).expectVisible();
  },
);

Then(
  'Environment is followed by Forecast, the feeding schedule and the grow story',
  async ({ page }: World) => {
    await new GrowPage(page).expectSectionFlow();
  },
);

Then(
  'the not-measured card lists exactly the unbound charted roles',
  async ({ page }: World) => {
    await new GrowPage(page).expectNotMeasuredRoles([
      'Humidity Bind',
      'CO₂ Bind',
      'Soil moisture Bind',
    ]);
  },
);

Then('the unbound roles draw no chart cards', async ({ page }: World) => {
  // The chips stand in for the missing cards, not "no data" ghosts
  // (VPD needs temperature + humidity, so it hides too without its
  // own chip) — the card-visibility rule stays put.
  await new GrowPage(page).expectNoCharts(['humidity', 'co2', 'vpd']);
});

Then(
  'every chip leads to the bindings flow on the edit page',
  async ({ page, state }: World) => {
    await new GrowPage(page).expectChipsLinkTo(url(`/grows/${state.lastGrowId}/edit`));
  },
);

Then('the bindings flow opens without a reload', async ({ page }: World) => {
  await expectNoReload(page);
});

Then('no not-measured card appears', async ({ page }: World) => {
  // Every charted role is bound: no chip list to show.
  await new GrowPage(page).expectNoNotMeasuredCard();
});
