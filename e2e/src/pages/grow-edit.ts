// Page object: the grow edit page — the form the header's Edit
// control reaches. Owns the name field, the advanced-settings
// disclosure, the seven Entity bindings pickers, the light cycle
// editor, the save flow, the nav-leave choreography and the danger
// zone's delete control. Steps tell the story in one line.

import { expect, type Locator, type Page } from '@playwright/test';
import { armNoReloadGuard, expectNoReload, filledPaths, url } from '../helpers';

/** The seven binding roles, in picker order. */
const ROLES = [
  'Temperature',
  'Humidity',
  'CO2',
  'Soil moisture',
  'Light',
  'Reservoir pH',
  'Reservoir EC',
];

export class GrowEditPage {
  constructor(private readonly page: Page) {}

  /** The served SPA route answers under the ingress prefix. */
  async open(growId: string) {
    await this.page.goto(url(`/grows/${growId}/edit`));
    await expect(this.page).toHaveURL(url(`/grows/${growId}/edit`));
    await expect(
      this.page.getByRole('heading', { name: 'Edit grow' }),
    ).toBeVisible();
    return this;
  }

  /** A reload of the deep link lands on the same page, not a 404 or
   *  a bounce to the list. */
  async reload() {
    await this.page.reload();
    await expect(
      this.page.getByRole('heading', { name: 'Edit grow' }),
    ).toBeVisible();
    return this;
  }

  /** The delete and the guard exit land on the overview route
   *  itself, not merely on its heading. */
  async expectSelf(growId: string) {
    await expect(this.page).toHaveURL(url(`/grows/${growId}/edit`));
    return this;
  }

  // --- the form ----------------------------------------------------------

  /** The wrapping fieldset label resists getByLabel on the pickers,
   *  so the roles are matched by accessible name instead. */
  rolePicker(role: string): Locator {
    return this.page.getByRole('combobox', { name: role, exact: true });
  }

  private nameInput(): Locator {
    return this.page.getByLabel('Name *', { exact: true });
  }

  async expectName(value: string) {
    await expect(this.nameInput()).toHaveValue(value);
    return this;
  }

  async fillName(value: string) {
    await this.nameInput().fill(value);
    return this;
  }

  /** Advanced disclosure collapsed by default so the daily flow
   *  stays simple; asking reveals it. */
  async expectAdvancedCollapsed() {
    await expect(this.page.getByLabel('Heat tolerance')).toBeHidden();
    return this;
  }

  async openAdvanced() {
    await this.page.getByText('Advanced settings', { exact: true }).click();
    return this;
  }

  async expectAdvancedExpanded() {
    await expect(this.page.getByLabel('Heat tolerance')).toBeVisible();
    return this;
  }

  /** All seven binding roles have their picker on this page. */
  async expectEveryRolePicker() {
    for (const role of ROLES) {
      await expect(this.rolePicker(role)).toBeVisible();
    }
    return this;
  }

  async expectLightCycleEditor() {
    await expect(this.page.getByLabel('Lights on time (local)')).toBeVisible();
    return this;
  }

  // --- the bindings --------------------------------------------------------

  /** Selecting an entity saves the whole map immediately, like the
   *  old live-panel pickers did. The options arrive with the
   *  entities fetch, so wait for the entity to be offered before
   *  picking it. */
  async bindTemperature(entity = 'sensor.grow_temperature') {
    const temperature = this.rolePicker('Temperature');
    await expect(
      temperature.locator(`option[value="${entity}"]`),
    ).toBeAttached();
    await temperature.selectOption(entity);
    return this;
  }

  /** Choosing the unbound slot removes the role from the map. */
  async unbindTemperature() {
    await this.rolePicker('Temperature').selectOption('');
    return this;
  }

  async expectRoleValue(role: string, value: string) {
    await expect(this.rolePicker(role)).toHaveValue(value);
    return this;
  }

  /** Selecting the light entity saves the map immediately, like
   *  every picker here; selectOption itself waits for the option to
   *  arrive with the entities fetch. */
  async bindLight(entity = 'light.grow_led') {
    armNoReloadGuard(this.page);
    await this.rolePicker('Light').selectOption(entity);
    return this;
  }

  /** Choosing the unbound slot removes the role from the map. */
  async unbindLight() {
    armNoReloadGuard(this.page);
    await this.rolePicker('Light').selectOption('');
    return this;
  }

  // --- the light cycle editor --------------------------------------------

  private lightsOn(): Locator {
    return this.page.getByLabel('Lights on time (local)');
  }

  private hoursOn(phase: 'Vegetative' | 'Flowering'): Locator {
    return this.page.getByLabel(`${phase} hours on`);
  }

  /** One field's placeholder: the cited defaults live in the app. */
  async expectPlaceholder(label: string, value: string) {
    await expect(this.page.getByLabel(label)).toHaveAttribute('placeholder', value);
    return this;
  }

  /** Fills the given cycle fields; the others keep their values. */
  async fillCycle(cycle: { lightsOn?: string; vegetative?: string; flower?: string }) {
    if (cycle.lightsOn !== undefined) await this.lightsOn().fill(cycle.lightsOn);
    if (cycle.vegetative !== undefined) {
      await this.hoursOn('Vegetative').fill(cycle.vegetative);
    }
    if (cycle.flower !== undefined) await this.hoursOn('Flowering').fill(cycle.flower);
    return this;
  }

  /** Applying saves the cycle in place; the no-reload guard is armed
   *  here, expectSaveSurvived asserts it after the UI settles. */
  async applyCycle() {
    armNoReloadGuard(this.page);
    await this.page.getByRole('button', { name: 'Apply cycle' }).click();
    return this;
  }

  /** The save must not reload the page (the native-submit bug class). */
  async expectSaveSurvived() {
    await expectNoReload(this.page);
    return this;
  }

  async expectSavedBanner() {
    await expect(this.page.getByText('Saved.')).toBeVisible();
    return this;
  }

  /** The reset and the undo share one banner. */
  async expectResetBanner() {
    await expect(this.page.getByText('Reset to default.')).toBeVisible();
    return this;
  }

  async expectValues(cycle: { lightsOn: string; vegetative: string; flower?: string }) {
    await expect(this.lightsOn()).toHaveValue(cycle.lightsOn);
    await expect(this.hoursOn('Vegetative')).toHaveValue(cycle.vegetative);
    if (cycle.flower !== undefined) {
      await expect(this.hoursOn('Flowering')).toHaveValue(cycle.flower);
    }
    return this;
  }

  /** No override: the fields hold their placeholders, so their
   *  values read empty. */
  async expectUntouched() {
    await expect(this.lightsOn()).toHaveValue('');
    await expect(this.hoursOn('Vegetative')).toHaveValue('');
    return this;
  }

  async expectNoResetOffered() {
    await expect(this.page.getByRole('button', { name: 'Reset to default' })).toHaveCount(0);
    return this;
  }

  async expectResetOffered() {
    await expect(this.page.getByRole('button', { name: 'Reset to default' })).toBeVisible();
    return this;
  }

  async resetCycle() {
    await this.page.getByRole('button', { name: 'Reset to default' }).click();
    return this;
  }

  async undoReset() {
    await this.page.getByRole('button', { name: 'Undo' }).click();
    return this;
  }

  /** The editor explains a rejected value verbatim. */
  async expectRejection(text: RegExp) {
    await expect(this.page.getByText(text)).toBeVisible();
    return this;
  }

  // --- the phase previews and the learned reality -------------------------

  /** The night blocks of one phase field's light preview strip: the
   *  heights of its filled, painting paths (hairlines by design). */
  private async previewNights(phase: string): Promise<number[]> {
    const paths = await filledPaths(
      this.page.locator(`svg[aria-label="${phase} light" i]`),
    );
    return paths.map((path) => path.height);
  }

  /** Every phase field carries its planned day's preview: four of
   *  them, the vegetative one painting hairline nights and no word. */
  async expectPerPhasePreviews() {
    await expect(this.hoursOn('Flowering')).toBeVisible();
    const previews = this.page.locator('svg[aria-label$=" light" i]');
    await expect(previews).toHaveCount(4);
    const nights = await this.previewNights('Vegetative');
    expect(nights.length, 'the preview paints its nights').toBeGreaterThan(0);
    for (const height of nights) {
      expect(height, 'the preview strip is a hairline').toBeGreaterThanOrEqual(2);
      expect(height, 'the preview strip is a hairline').toBeLessThanOrEqual(5);
    }
    expect(
      await this.page.locator('svg[aria-label="Vegetative light" i]').locator('text').count(),
      'a preview prints no word',
    ).toBe(0);
    return this;
  }

  /** A 24-hour flowering day leaves nothing to darken. */
  async expectFlowerPreviewWithoutNights() {
    await expect
      .poll(async () => (await this.previewNights('Flowering')).length)
      .toBe(0);
    return this;
  }

  async expectVegetativePreviewWithNights() {
    expect((await this.previewNights('Vegetative')).length).toBeGreaterThan(0);
    return this;
  }

  /** The caption under the fields names what the bound light taught. */
  async expectLearnedReality(pattern: RegExp) {
    await expect(this.page.getByTestId('light-reality')).toHaveText(pattern);
    return this;
  }

  async expectNoLearnedReality() {
    await expect(this.page.getByTestId('light-reality')).toHaveCount(0);
    return this;
  }

  // --- saving and leaving ---------------------------------------------------

  /** Saving must not reload the page (the guard is asserted by the
   *  shared "the save never reloads the page" step). */
  async save() {
    armNoReloadGuard(this.page);
    await this.page.getByRole('button', { name: 'Save' }).click();
    return this;
  }

  /** The nav anchor navigates directly when nothing is edited; an
   *  unexpected guard would swallow this navigation and fail the
   *  URL check that follows. */
  async followNav(name: string) {
    await this.page.getByRole('link', { name, exact: true }).click();
    return this;
  }

  // --- the danger zone --------------------------------------------------------

  /** The danger zone hosts the delete control with the same
   *  confirmation dialog as before — arm the dialog answer before
   *  calling. */
  async deleteGrow() {
    await expect(this.page.getByRole('heading', { name: 'Danger zone' })).toBeVisible();
    await this.page.getByRole('button', { name: 'Delete grow' }).click();
    return this;
  }
}
