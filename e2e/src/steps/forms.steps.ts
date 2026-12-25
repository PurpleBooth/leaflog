// Form steps: the grower fills and saves the app's forms. The
// no-reload guard (every save must be intercepted by the app, never a
// native submit) is part of the behaviour — the page objects arm it
// around every guarded save, and "the save never reloads the page"
// checks it. Steps pass intent and data; forms, quick add and the
// grow header own their own mechanics.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import { api, createPlant, expectNoReload, uniqueName, url } from '../helpers';
import { alias, test, seedGrow, type World } from './state';
import { GrowForm, GrowHeader, PlantForm, type Tuning } from '../pages/forms';
import { GrowPage } from '../pages/grow-page';
import { QuickAdd } from '../pages/quick-add';
import { AppShell } from '../pages/app-shell';

const { Given, Then, When } = createBdd(test);

/** The advanced-settings round the feature states. */
const MOBY_TUNING: Tuning = {
  strainLabel: 'Moby Dick',
  photoperiod: 'auto',
  heat: 'sensitive',
  cold: 'tolerant',
  light: 'tolerant',
  watts: '113.5',
};

When('the grower starts a grow from the Grows page', async ({ page, state }: World) => {
  const form = new GrowForm(page);
  state.names.cardGrow = alias(state, 'cardGrow');
  await form.startGrow(state.names.cardGrow, '2026-02-01');
  state.lastReloadable = () => form.growCard(state.names.cardGrow);
});

Then('the grow card appears on the Grows page', async ({ state }: World) => {
  await expect(state.lastReloadable!()).toBeVisible();
});

Then("the card names the substrate in the grower's words", async ({ state }: World) => {
  // The raw wire value never renders; the card localises the label.
  await expect(state.lastReloadable!()).toContainText('Soil');
});

Then('the save never reloads the page', async ({ page }: World) => {
  await expectNoReload(page);
});

Then('the card survives a reload', async ({ page, state }: World) => {
  await page.reload();
  await expect(state.lastReloadable!()).toBeVisible();
});

When('the grower renames the grow', async ({ page, state }: World) => {
  const form = new GrowForm(page);
  await form.open(state.lastGrowId!);
  await form.expectHeading(state.names.grow);
  state.names.renamed = alias(state, 'renamed');

  await form.beginEdit(state.lastGrowId!);
  await form.fillName(state.names.renamed);
  await form.saveGuarded();
  await form.expectBackOnOverview(state.lastGrowId!);
});

Then('the grow page shows the new name', async ({ page, state }: World) => {
  await new GrowForm(page).expectHeading(state.names.renamed);
});

Then('the name survives a reload', async ({ page, state }: World) => {
  await page.reload();
  await new GrowForm(page).expectHeading(state.names.renamed);
});

When('the grower tunes the advanced settings', async ({ page, state }: World) => {
  const form = new GrowForm(page);
  await form.open(state.lastGrowId!);
  await form.beginEdit(state.lastGrowId!);
  await form.tuneAdvanced(MOBY_TUNING);
  await form.saveGuarded();
  await form.expectBackOnOverview(state.lastGrowId!);
  await form.expectHeading(state.names.grow);
});

Then('the grow keeps every tuning', async ({ request, state }: World) => {
  // The API holds the persisted truth, independent of the form.
  const stored = await api<{
    strain_label: string;
    photoperiod: string;
    heat_tolerance: string;
    cold_tolerance: string;
    light_tolerance: string;
    real_watts: number;
    dimmable: boolean;
  }>(request, 'GET', `api/grows/${state.lastGrowId}`);
  expect(stored!.strain_label).toBe(MOBY_TUNING.strainLabel);
  expect(stored!.photoperiod).toBe(MOBY_TUNING.photoperiod);
  expect(stored!.heat_tolerance).toBe(MOBY_TUNING.heat);
  expect(stored!.cold_tolerance).toBe(MOBY_TUNING.cold);
  expect(stored!.light_tolerance).toBe(MOBY_TUNING.light);
  expect(stored!.real_watts).toBeCloseTo(Number(MOBY_TUNING.watts));
  expect(stored!.dimmable).toBe(false);
});

Then('the edit form shows them again after a reload', async ({ page, state }: World) => {
  await new GrowForm(page).expectTuningEchoed(state.lastGrowId!, MOBY_TUNING);
});

Given('a grow labelled with a strain', async ({ page, request, state }: World) => {
  const label = uniqueName('E2E Cluster Label');
  const id = await seedGrow(request, state, 'grow', { strain_label: label });
  state.names.label = label;
  const growPage = new GrowPage(page);
  await growPage.open(id);
  await growPage.expectHeading(state.names.grow);
});

Then('the label shows beside the medium in the header', async ({ page, state }: World) => {
  await new GrowHeader(page).expectStrainLabelBesideMedium(state.names.label);
});

Then('the Edit control sits right of the label', async ({ page, state }: World) => {
  await new GrowHeader(page).expectEditRightOf(state.names.label);
});

Then('the label survives a reload', async ({ page, state }: World) => {
  await new GrowHeader(page).expectLabelAfterReload(state.names.label);
});

Given('a grow without a strain label', async ({ page, request, state }: World) => {
  const id = await seedGrow(request, state, 'grow');
  const growPage = new GrowPage(page);
  await growPage.open(id);
  await growPage.expectHeading(state.names.grow);
});

Then('the header shows only the medium and phase badges', async ({ page }: World) => {
  await new GrowHeader(page).expectOnlyMediumAndPhaseBadges();
});

When('the grower opens the quick add menu', async ({ page }: World) => {
  await new QuickAdd(page).openMenu();
});

Then('every action sits in its labelled group with an icon', async ({ page }: World) => {
  const quickAdd = new QuickAdd(page);
  await quickAdd.expectActionGroups();
  await quickAdd.expectSeventeenIconActions();
});

Then('each action is a comfortable touch target', async ({ page }: World) => {
  await new QuickAdd(page).expectComfortableActionTargets();
});

Then('the keyboard opens, walks and closes the menu', async ({ page }: World) => {
  await new QuickAdd(page).expectKeyboardChoreography();
});

When('the grower logs a watering of 250 ml from the quick add', async ({ page }: World) => {
  const quickAdd = new QuickAdd(page);
  await quickAdd.tapBar('Water');
  await quickAdd.expectFormOpened();
  await quickAdd.logForm({ volume: '250' });
});

Then('the timeline shows the watering', async ({ page }: World) => {
  await new QuickAdd(page).expectTimelineEntry('Water', '250');
});

Then('the watering survives a reload', async ({ page }: World) => {
  await new QuickAdd(page).expectTimelineEntryAfterReload('Water', '250');
});

Given('a grow page with nothing remembered', async ({ page, request, state }: World) => {
  const id = await seedGrow(request, state, 'grow');
  await page.goto(url(`/grows/${id}`));
  // Fresh profile: nothing remembered yet.
  await page.evaluate(() => window.localStorage.clear());
});

Then('no recents lead the menu', async ({ page }: World) => {
  await new QuickAdd(page).expectNoRecents();
});

When('the grower picks Water and then Feed from the menu', async ({ page }: World) => {
  const quickAdd = new QuickAdd(page);
  // Picking Water remembers it; the dialog closes with the form
  // card focused, exactly like the taxonomy path.
  await quickAdd.pickFromMenu('Water');
  await quickAdd.reopenMenu();
  await quickAdd.pickFromMenu('Feed');
});

When('opens the quick add menu again', async ({ page }: World) => {
  await new QuickAdd(page).reopenMenu();
});

Then('the recents lead with Feed, then Water', async ({ page }: World) => {
  await new QuickAdd(page).expectRecentsOrder(['Feed', 'Water']);
});

When('the grower logs a feed of 250 ml from the recents', async ({ page }: World) => {
  const quickAdd = new QuickAdd(page);
  await quickAdd.pickFromRecents('Feed');
  await quickAdd.logForm({ volume: '250' });
});

Then('the timeline shows the feed', async ({ page }: World) => {
  await new QuickAdd(page).expectTimelineEntry('Feed', '250');
});

Then('the recents survive a reload', async ({ page }: World) => {
  const quickAdd = new QuickAdd(page);
  await page.reload();
  await quickAdd.reopenMenu();
  await quickAdd.expectRecentsOrder(['Feed', 'Water']);
});

Given('a plant on a grow', async ({ request, state }: World) => {
  const growId = await seedGrow(request, state, 'grow');
  state.names.plant = alias(state, 'plant');
  state.plants.plant = await createPlant(request, growId, state.names.plant);
});

Given('the app set to imperial units', async ({ page }: World) => {
  await page.route('**/api/locale', (route) =>
    route.fulfill({ json: { language: 'en', unit_system: 'imperial' } }),
  );
});

When('the grower records a wet weight of 2.5 oz', async ({ page, state }: World) => {
  const plant = new PlantForm(page);
  await plant.open(state.plants.plant);
  await plant.recordWetWeightOz('2.5');
});

Then('the plant shows 2.50 oz', async ({ page }: World) => {
  await new PlantForm(page).expectShows('2.50 oz');
});

Then('the wire truth is 70.8738 grams', async ({ request, state }: World) => {
  // The API holds the persisted truth, independent of the form.
  const response = await request.get(url(`/api/plants/${state.plants.plant}/view`));
  expect(response.ok()).toBeTruthy();
  expect((await response.json()).plant.wet_g).toBeCloseTo(70.8738, 3);
});

Then('metric shows 71 g after a reload', async ({ page }: World) => {
  await page.unroute('**/api/locale');
  await page.reload();
  await new PlantForm(page).expectShows('71 g');
});

When('the grower records a wet weight of 120 g', async ({ page, state }: World) => {
  const plant = new PlantForm(page);
  await plant.open(state.plants.plant);
  await plant.expectNamed(state.names.plant);
  await plant.recordWetWeightGrams('120');
});

Then('the plant shows 120 g', async ({ page }: World) => {
  await new PlantForm(page).expectShows('120 g');
});

Then('the weight survives a reload', async ({ page }: World) => {
  await page.reload();
  await new PlantForm(page).expectShows('120 g');
});
