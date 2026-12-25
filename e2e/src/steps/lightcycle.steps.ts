// Light cycle editor steps (13): placeholder defaults, custom cycle
// save/reset/undo, the learned-reality caption, and the night previews
// rendered under each phase field. Every UI act goes through the
// GrowEditPage; the store's truth is read from the light-cycle API.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import { api } from '../helpers';
import { GrowEditPage } from '../pages/grow-edit';
import { test, seedGrow, type World } from './state';

const { Given, Then, When } = createBdd(test);

interface LightCycle {
  lights_on: string | null;
  hours_on: Record<string, number | null>;
}

const editorOf = (page: World['page']): GrowEditPage => new GrowEditPage(page);

Given('a photoperiod grow', async ({ request, state }: World) => {
  await seedGrow(request, state, 'grow');
});

Given('an autoflower grow', async ({ request, state }: World) => {
  await seedGrow(request, state, 'grow', { photoperiod: 'auto' });
});

Given('a grow with a bound light', async ({ request, state }: World) => {
  const growId = await seedGrow(request, state, 'grow');
  await api(request, 'PUT', `api/grows/${growId}/bindings`, {
    bindings: { light: 'light.grow_led' },
  });
});

When('the grower opens the light cycle editor', async ({ page, state }: World) => {
  const editor = editorOf(page);
  await editor.open(state.lastGrowId!);
  await editor.expectLightCycleEditor();
});

When('the grower opens the light cycle editor again', async ({ page }: World) => {
  // The reload re-reads the stored cycle, proving the save survived.
  const editor = editorOf(page);
  await editor.reload();
  await editor.expectLightCycleEditor();
});

Then('the placeholders carry the cited defaults', async ({ page }: World) => {
  const editor = editorOf(page);
  await editor.expectPlaceholder('Lights on time (local)', '06:00');
  await editor.expectPlaceholder('Vegetative hours on', '18');
  await editor.expectPlaceholder('Flowering hours on', '12');
});

Then('nothing is overridden yet, so no reset is offered', async ({ page }: World) => {
  await editorOf(page).expectNoResetOffered();
});

When('the grower applies a custom cycle', async ({ page }: World) => {
  const editor = editorOf(page);
  await editor.fillCycle({ lightsOn: '07:30', vegetative: '20', flower: '11' });
  await editor.applyCycle();
  await editor.expectSaveSurvived();
});

Then('the editor confirms the save', async ({ page }: World) => {
  await editorOf(page).expectSavedBanner();
});

Then('the store holds the tuned cycle', async ({ request, state }: World) => {
  const stored = await api<LightCycle>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/light-cycle`,
  );
  expect(stored!.lights_on).toBe('07:30');
  expect(stored!.hours_on.vegetative).toBe(20);
  expect(stored!.hours_on.flower).toBe(11);
});

Then(
  'the tuned cycle survived the reload, with a reset offered',
  async ({ page }: World) => {
    const editor = editorOf(page);
    await editor.expectValues({ lightsOn: '07:30', vegetative: '20' });
    await editor.expectResetOffered();
  },
);

When('the grower resets the cycle', async ({ page }: World) => {
  await editorOf(page).resetCycle();
});

Then('the editor confirms the reset', async ({ page }: World) => {
  await editorOf(page).expectResetBanner();
});

Then('the fields fall back to the defaults', async ({ page }: World) => {
  await editorOf(page).expectUntouched();
});

Then('the store holds no override', async ({ request, state }: World) => {
  const reset = await api<LightCycle>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/light-cycle`,
  );
  expect(reset!.lights_on).toBeNull();
  expect(reset!.hours_on.vegetative).toBeNull();
});

Then('the reset raises the undo banner', async ({ page }: World) => {
  await editorOf(page).expectResetBanner();
});

When('the grower undoes the reset', async ({ page }: World) => {
  await editorOf(page).undoReset();
});

Then('the fields show the cycle again', async ({ page }: World) => {
  await editorOf(page).expectValues({ lightsOn: '07:30', vegetative: '20', flower: '11' });
});

Then('the flower phase defaults to long days too', async ({ page }: World) => {
  const editor = editorOf(page);
  await editor.expectPlaceholder('Flowering hours on', '18');
  await editor.expectPlaceholder('Vegetative hours on', '18');
});

Then('the caption reports the learned pattern', async ({ page }: World) => {
  await editorOf(page).expectLearnedReality(
    /Reality from: light\.grow_led · learned \d{2}:\d{2} · 2 h/,
  );
});

Then('the learned reality never writes into the fields', async ({ page }: World) => {
  await editorOf(page).expectUntouched();
});

Then('no caption names a learned reality', async ({ page }: World) => {
  await editorOf(page).expectNoLearnedReality();
});

When("the grower binds the grow's light", async ({ page }: World) => {
  await editorOf(page).bindLight();
});

When('the grower unbinds the light', async ({ page }: World) => {
  await editorOf(page).unbindLight();
});

When('the grower applies an impossible flowering day', async ({ page }: World) => {
  const editor = editorOf(page);
  await editor.fillCycle({ flower: '30' });
  await editor.applyCycle();
});

Then('the editor explains the range', async ({ page }: World) => {
  await editorOf(page).expectRejection(/hours_on for flower must be 1–24/);
});

Then('nothing was stored for the cycle', async ({ request, state }: World) => {
  const stored = await api<LightCycle>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/light-cycle`,
  );
  expect(stored!.lights_on).toBeNull();
  expect(stored!.hours_on.flower).toBeNull();
});

Then('each phase field previews its planned day', async ({ page }: World) => {
  await editorOf(page).expectPerPhasePreviews();
});

Then('a 24-hour flowering day leaves nothing to darken', async ({ page }: World) => {
  const editor = editorOf(page);
  await editor.fillCycle({ flower: '24' });
  await editor.expectFlowerPreviewWithoutNights();
});

Then('the vegetative preview keeps its nights', async ({ page }: World) => {
  await editorOf(page).expectVegetativePreviewWithNights();
});
