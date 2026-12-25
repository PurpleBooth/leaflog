// Live environment strip steps (18): the SSE-driven #env-strip tiles,
// their threshold borders, the single-connection guarantee, and the
// dead-tile warning mark. Binding seeds stay here; tile locators,
// the crafted stream and the strip's observations live in the EnvStrip
// page object, the page's headings in GrowPage (workers: 1, fresh
// page per scenario).

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import { api, awaitBindingsLive, bindRoles } from '../helpers';
import { test, type World } from './state';
import { EnvStrip } from '../pages/env-strip';
import { GrowPage } from '../pages/grow-page';

const { Given, Then, When } = createBdd(test);

Given('every environment sensor is bound', async ({ request, state }: World) => {
  const growId = state.lastGrowId!;
  const bindings = {
    temperature: 'sensor.grow_temperature',
    humidity: 'sensor.grow_humidity',
    co2: 'sensor.grow_co2',
    soil_moisture: 'sensor.grow_soil_moisture',
  };
  await bindRoles(request, growId, bindings);
  await awaitBindingsLive(request, growId, bindings);
});

Given('the temperature and humidity sensors are bound', async ({ request, state }: World) => {
  await bindRoles(request, state.lastGrowId!, {
    temperature: 'sensor.grow_temperature',
    humidity: 'sensor.grow_humidity',
  });
});

Given(
  'the temperature and humidity sensors are bound and reporting',
  async ({ request, state }: World) => {
    const bindings = {
      temperature: 'sensor.grow_temperature',
      humidity: 'sensor.grow_humidity',
    };
    await bindRoles(request, state.lastGrowId!, bindings);
    // Live means a real reading, not just an available binding: poll
    // until the temperature value has landed in the env snapshot.
    await expect
      .poll(async () => {
        const env = await api<{ temperature_c: number | null }>(
          request,
          'GET',
          `api/grows/${state.lastGrowId}/env`,
        );
        return env.temperature_c !== null;
      }, { timeout: 10_000 })
      .toBe(true);
  },
);

Given('temperature is bound to a ghost entity', async ({ request, state }: World) => {
  const growId = state.lastGrowId!;
  await api(request, 'PUT', `api/grows/${growId}/bindings`, {
    bindings: { temperature: 'sensor.ghost', humidity: 'sensor.grow_humidity' },
  });
  await expect
    .poll(
      async () => {
        const env = await api<{ bindings: Array<{ role: string; available: boolean }> }>(
          request,
          'GET',
          `api/grows/${growId}/env`,
        );
        return env.bindings;
      },
      { timeout: 10_000 },
    )
    .toEqual(
      expect.arrayContaining([
        expect.objectContaining({ role: 'temperature', available: false }),
        expect.objectContaining({ role: 'humidity', available: true }),
      ]),
    );
});

When("the house streams a crafted reading instead of its drift", async ({ page, request, state }: World) => {
  const env = await api<{ thresholds: { floor_c: number; ceiling_c: number } }>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/env`,
  );
  await new EnvStrip(page).streamCraftedReading(env.thresholds);
});

When("the grower opens the grow's overview", async ({ page, state }: World) => {
  const envStrip = new EnvStrip(page);
  const growPage = new GrowPage(page);
  envStrip.watchLiveRequests();
  await growPage.open(state.lastGrowId!);
  await growPage.expectHeading(state.names.grow);
});

Then('the Live sensors section is gone entirely', async ({ page }: World) => {
  await new GrowPage(page).expectLiveSensorsGone();
});

Then('all five tiles show real readings', async ({ page }: World) => {
  await new EnvStrip(page).expectAllTilesShowReadings();
});

Then("every tile's value moves off its first reading", async ({ page }: World) => {
  await new EnvStrip(page).expectValuesMoveOffFirstReading();
});

Then('one connection served them all', async ({ page }: World) => {
  await new EnvStrip(page).expectSingleConnection();
});

Then('an in-band reading paints the temperature tile for success', async ({ page }: World) => {
  await new EnvStrip(page).expectInBandPainting();
});

When('the stream pushes a reading past the ceiling', async ({ page }: World) => {
  new EnvStrip(page).pushReadingPastCeiling();
});

Then('the temperature tile warns', async ({ page }: World) => {
  await new EnvStrip(page).expectTemperatureWarns();
});

When('the stream pushes a saturated room with the temperature back in band', async ({ page }: World) => {
  new EnvStrip(page).pushSaturatedRoom();
});

Then('only the humidity tile warns', async ({ page }: World) => {
  await new EnvStrip(page).expectOnlyHumidityWarns();
});

Then('the strip reads the live snapshot', async ({ page }: World) => {
  await new EnvStrip(page).expectLiveSnapshot();
});

When('the live stream dies', async ({ page }: World) => {
  await new EnvStrip(page).severStream();
});

Then('the tiles keep showing their values', async ({ page }: World) => {
  await new EnvStrip(page).expectReadingInUnit('°C');
});

Then('no alarm banner appears', async ({ page }: World) => {
  await new EnvStrip(page).expectNoAlarmBanner();
});

Then('the dead tile reads "—"', async ({ page }: World) => {
  await new EnvStrip(page).expectTileValueIs('Temp', '—');
});

Then('only the dead tile carries a warning mark', async ({ page }: World) => {
  const envStrip = new EnvStrip(page);
  await expect(envStrip.tileMark('Temp')).toHaveText('⚠');
  await expect(envStrip.tileMark('RH')).toHaveCount(0);
});

Then('the mark names the missing data and the fix-it place', async ({ page, state }: World) => {
  const mark = new EnvStrip(page).tileMark('Temp');
  await expect(mark).toHaveAttribute(
    'aria-label',
    'No data: sensor.ghost — rebind it on the grow edit page',
  );
  await expect(mark).toHaveAttribute('href', new RegExp(`/grows/${state.lastGrowId}/edit$`));
});

Then('following the mark lands on the grow edit page', async ({ page }: World) => {
  await new EnvStrip(page).tileMark('Temp').click();
  await expect(page.getByRole('heading', { name: 'Edit grow' })).toBeVisible();
});
