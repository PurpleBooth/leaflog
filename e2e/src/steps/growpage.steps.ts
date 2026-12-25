// Grow page steps: the readings strip's dead-binding marks (07), the
// grow edit page (17) and the phase badge (17). Routes, API truth and
// native-dialog wiring stay here; locators, form choreography and
// observations live in the GrowPage, GrowEditPage and EnvStrip page
// objects.

import { createBdd } from 'playwright-bdd';
import { expect, type Page } from '@playwright/test';
import { api, awaitBindingsLive, bindRoles, url, utcDateDaysAgo } from '../helpers';
import { alias, test, seedGrow, type World } from './state';
import { EnvStrip } from '../pages/env-strip';
import { GrowEditPage } from '../pages/grow-edit';
import { GrowPage } from '../pages/grow-page';

const { Given, Then, When } = createBdd(test);

// Native confirm() dialogs: answer by choice, capture the message.
// Playwright auto-dismisses dialogs it gets no handler for, so every
// step that expects a question arms the answer before the click that
// raises it.
const answerNextDialog = (page: Page, state: World['state'], accept: boolean) => {
  page.once('dialog', (dialog) => {
    state.dialogs.push(dialog.message());
    return accept ? dialog.accept() : dialog.dismiss();
  });
};

// --- Reaching the grow's places -------------------------------------

When('the grower opens the grow\'s edit page', async ({ page, state }: World) => {
  await new GrowEditPage(page).open(state.lastGrowId!);
});

When('the grower follows the header\'s Edit control', async ({ page, state }: World) => {
  await new GrowPage(page).followEditLink(state.lastGrowId!);
});

// --- 07: the readings strip's dead-binding marks ---------------------

Given('a grow with live temperature and humidity sensors bound', async ({ request, state }: World) => {
  const growId = await seedGrow(request, state, 'grow');
  // Bind live mock-HA sensors so "healthy" is not vacuous: every
  // binding present and available, readings on screen (the exact
  // state the inverted condition lied about).
  const bindings = {
    temperature: 'sensor.grow_temperature',
    humidity: 'sensor.grow_humidity',
  };
  await bindRoles(request, growId, bindings);
  // PUTting bindings resubscribes the bridge on a fresh WS connection,
  // so an immediate env fetch can legitimately still see both bindings
  // dead: awaitBindingsLive polls until both are present AND live.
  await awaitBindingsLive(request, growId, bindings);
});

Then('no dead-binding mark shows while the snapshot is in flight', async ({ page }: World) => {
  // The v0.4.0 inversion regression: a fully bound grow showed the
  // warning mark exactly here, before the env snapshot landed. The
  // dead-binding positive case lives at the backend integration seam
  // and in spec 18 — mock HA cannot serve an `unavailable` entity, so
  // this feature covers only the healthy absence.
  await new EnvStrip(page).expectNoDeadMarks();
});

Then('the humidity band footnote completes the strip', async ({ page }: World) => {
  // The RH window footnote proves the strip's full shape.
  await new EnvStrip(page).expectBandFootnote();
});

Then('no dead-binding mark shows once the snapshot has landed', async ({ page }: World) => {
  await new EnvStrip(page).expectNoDeadMarks();
});

Then('the strip reads the temperature in the grower\'s unit', async ({ page }: World) => {
  await new EnvStrip(page).expectReadingInUnit('°C');
});

// --- 17: the edit page ----------------------------------------------

Then('the edit form is prefilled with the grow\'s stored name', async ({ page, state }: World) => {
  await new GrowEditPage(page).expectName(state.names.grow);
});

Then('a reload of the deep link lands on the edit page again', async ({ page, state }: World) => {
  const editPage = new GrowEditPage(page);
  await editPage.reload();
  await editPage.expectName(state.names.grow);
});

Then('the edit form hides its advanced settings until asked', async ({ page }: World) => {
  const editPage = new GrowEditPage(page);
  await editPage.expectAdvancedCollapsed();
  await editPage.openAdvanced();
  await editPage.expectAdvancedExpanded();
});

Then('every binding role offers its picker', async ({ page }: World) => {
  await new GrowEditPage(page).expectEveryRolePicker();
});

Then('the light cycle editor is on the page', async ({ page }: World) => {
  await new GrowEditPage(page).expectLightCycleEditor();
});

When('the grower edits the grow\'s name on the edit page and saves', async ({ page, state }: World) => {
  state.names.renamed = alias(state, 'renamed');
  const editPage = new GrowEditPage(page);
  await editPage.fillName(state.names.renamed);
  await editPage.save();
});

Then('the grower lands back on the grow\'s page', async ({ page, state }: World) => {
  // Saving returns to the overview; the no-reload guard is asserted
  // by the shared "the save never reloads the page" step.
  await new GrowPage(page).expectAtGrow(state.lastGrowId!);
});

Then('the grow\'s stored name is the new one', async ({ request, state }: World) => {
  // The API holds the persisted truth, independent of the page.
  const stored = await api<{ name: string }>(request, 'GET', `api/grows/${state.lastGrowId}`);
  expect(stored.name).toBe(state.names.renamed);
});

Then('the grow\'s stored name is still the old one', async ({ request, state }: World) => {
  const stored = await api<{ name: string }>(request, 'GET', `api/grows/${state.lastGrowId}`);
  expect(stored.name).toBe(state.names.grow);
});

When('the grower binds the temperature sensor to the grow', async ({ page }: World) => {
  await new GrowEditPage(page).bindTemperature();
});

/** One GET of the bindings endpoint: both maps beside the grow's
 *  stance (the PUT wraps them in { bindings, references }). */
const bindingsStance = (request: World['request'], growId: string) =>
  api<{
    bindings: Record<string, string>;
    references: Record<string, string>;
    light_unavailable_as_off: boolean;
  }>(request, 'GET', `api/grows/${growId}/bindings`);

Then('the binding is saved straight away', async ({ request, state }: World) => {
  await expect
    .poll(() => bindingsStance(request, state.lastGrowId!))
    .toEqual({
      bindings: { temperature: 'sensor.grow_temperature' },
      references: {},
      light_unavailable_as_off: false,
    });
});

Then('the pick survives a reload of the edit page', async ({ page }: World) => {
  const editPage = new GrowEditPage(page);
  await editPage.reload();
  await editPage.expectRoleValue('Temperature', 'sensor.grow_temperature');
});

When('the grower unbinds the temperature sensor', async ({ page }: World) => {
  await new GrowEditPage(page).unbindTemperature();
});

Then('the binding is gone again', async ({ request, state }: World) => {
  await expect
    .poll(() => bindingsStance(request, state.lastGrowId!))
    .toEqual({
      bindings: {},
      references: {},
      light_unavailable_as_off: false,
    });
});

// --- 17: delete and the unsaved-changes guard ------------------------

When('the grower deletes the grow and confirms', async ({ page, state }: World) => {
  answerNextDialog(page, state, true);
  await new GrowEditPage(page).deleteGrow();
});

When('the grower deletes the grow but backs out', async ({ page, state }: World) => {
  answerNextDialog(page, state, false);
  await new GrowEditPage(page).deleteGrow();
});

Then('the Grows page opens at the root address', async ({ page }: World) => {
  // Not the existing ingress step: the delete and the guard exit both
  // land on the overview route itself, not merely on its heading.
  await new GrowPage(page).expectAtRoot();
});

Then('the deleted grow is gone for good', async ({ page, request, state }: World) => {
  await new GrowPage(page).expectTextAbsent(state.names.grow);
  const gone = await request.fetch(url(`api/grows/${state.lastGrowId}`));
  expect(gone.ok()).toBe(false);
});

Then('the grower stays on the edit page', async ({ page, state }: World) => {
  await new GrowEditPage(page).expectSelf(state.lastGrowId!);
});

Then('the grow still exists', async ({ request, state }: World) => {
  const stillThere = await request.fetch(url(`api/grows/${state.lastGrowId}`));
  expect(stillThere.ok()).toBe(true);
});

When('the grower leaves for the Grows page without editing anything', async ({ page }: World) => {
  // Nothing edited yet: the nav anchor navigates directly, no
  // confirm.
  await new GrowEditPage(page).followNav('Grows');
});

When('the grower edits the grow\'s name without saving', async ({ page, state }: World) => {
  state.names.renamed = alias(state, 'renamed');
  await new GrowEditPage(page).fillName(state.names.renamed);
});

When('the grower leaves for the Grows page and chooses to stay', async ({ page, state }: World) => {
  // The guard asks on a plain nav anchor click; the answer is
  // captured, then dismissed.
  answerNextDialog(page, state, false);
  await new GrowEditPage(page).followNav('Grows');
});

When('the grower leaves for the Grows page and confirms leaving', async ({ page, state }: World) => {
  answerNextDialog(page, state, true);
  await new GrowEditPage(page).followNav('Grows');
});

Then('the app asks about the unsaved changes', async ({ state }: World) => {
  expect(state.dialogs).toEqual(['You have unsaved changes. Leave anyway?']);
});

Then('the edit form still holds the unsaved name', async ({ page, state }: World) => {
  await new GrowEditPage(page).expectName(state.names.renamed);
});

// --- 17: the phase badge ---------------------------------------------

Given('a grow started five days ago', async ({ request, state }: World) => {
  await seedGrow(request, state, 'grow', { started_on: utcDateDaysAgo(5) });
});

Given('a grow started ten days ago', async ({ request, state }: World) => {
  await seedGrow(request, state, 'grow', { started_on: utcDateDaysAgo(10) });
});

Then('the badge shows the current phase and the forecast\'s day count', async ({ page, request, state }: World) => {
  // The expected numbers come from the forecast API; the mock HA
  // timezone is Europe/Berlin, so its today_day is the truth.
  const forecast = await api<{ today_day: number; phase: string }>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/forecast`,
  );
  await new GrowPage(page).expectBadge(forecast!.phase, forecast!.today_day);
});

When('the grower flips the grow to Flowering three days ago', async ({ page }: World) => {
  await new GrowPage(page).recordBackdatedPhase(utcDateDaysAgo(3), 'Flowering');
});

Then('the badge names Flowering with the continuous day count', async ({ page, request, state }: World) => {
  // The badge updates in place: the label flips to Flowering while
  // the Day count keeps counting from the grow start.
  const forecast = await api<{ today_day: number }>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/forecast`,
  );
  await new GrowPage(page).expectBadge('flower', forecast!.today_day);
});

Then('the timeline places the flip on the day it happened', async ({ page }: World) => {
  // The timeline entry reads the same Day count: the grow started
  // ten days ago and the flip is dated three days ago, so the flip
  // shows grow day 7, the day it happened.
  await new GrowPage(page).expectStoryEntryContains('Flip 12/12', 'day 7');
});
