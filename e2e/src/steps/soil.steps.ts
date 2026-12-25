// Soil steps: the soil moisture band preset. The grow and its
// sensor binding are API seeds; every UI act goes through the
// SoilBand page object, and the persisted truth is read from the
// settings API.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import { api, bindRoles } from '../helpers';
import { SoilBand } from '../pages/soil-band';
import { seedGrow, test, type World } from './state';

const { Given, Then, When } = createBdd(test);

/** The settings API's shape for the band preset key. */
interface Settings {
  soil_moisture_band?: { min: number; max: number } | null;
}

Given('a grow with the soil moisture sensor bound', async ({ request, state }: World) => {
  const growId = await seedGrow(request, state, 'soil');
  await bindRoles(request, growId, {
    soil_moisture: 'sensor.grow_soil_moisture',
  });
});

When('the grower looks at the soil moisture chart', async ({ page, state }: World) => {
  await new SoilBand(page).open(state.lastGrowId!);
});

When('the grower widens the band to 25–45 %', async ({ page }: World) => {
  await new SoilBand(page).widenTo('25', '45');
});

Then('the preset keeps the widened range', async ({ request }: World) => {
  const settings = await api<Settings>(request, 'GET', 'api/settings');
  expect(settings!.soil_moisture_band).toEqual({ min: 25, max: 45 });
});

Then('the widened range survives a reload', async ({ page }: World) => {
  const soilBand = new SoilBand(page);
  await soilBand.reload();
  await soilBand.expectMinValue('25');
});

When('the grower calls the band back to its default', async ({ page }: World) => {
  await new SoilBand(page).resetToDefault();
});

Then('the override is gone and the default stands', async ({ request }: World) => {
  const settings = await api<Settings>(request, 'GET', 'api/settings');
  expect(settings!.soil_moisture_band).toBeFalsy();
});
