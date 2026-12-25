// Page object: the first-run setup wizard on the Grows page's empty
// state. Owns the wizard's choreography — which buttons advance it,
// which fields it asks for — so steps tell the story in one line.

import { expect, type Locator, type Page } from '@playwright/test';
import { url } from '../helpers';

export class OnboardingWizard {
  private readonly root: Locator;

  constructor(private readonly page: Page) {
    this.root = page.locator('section[aria-label="First-run setup"]');
  }

  async expectVisible() {
    await expect(this.root).toBeVisible();
  }

  async expectGone() {
    await expect(this.root).toHaveCount(0);
  }

  async open() {
    await this.page.goto(url('/'));
    await this.expectVisible();
    return this;
  }

  /** After the wizard was used once, '/' redirects to the newest
   * grow's dashboard — the wizard being gone is the assertion, not
   * a visibility precondition. */
  async expectGoneAtRoot() {
    await this.page.goto(url('/'));
    await this.expectGone();
    return this;
  }

  async skipSensorBinding() {
    // Address the select by role + anchored name: an accessible name
    // carries the option texts, so a plain 'Temperature' substring
    // matches every role picker once the entity list lands.
    await this.root.getByRole('button', { name: 'Skip this step' }).click();
    await expect(this.root.getByRole('heading', { name: '2. Plants' })).toBeVisible();
    return this;
  }

  async bindTemperature(entityId = 'sensor.grow_temperature') {
    await this.root
      .getByRole('combobox', { name: /^Temperature/ })
      .selectOption(entityId);
    await this.root.getByRole('button', { name: 'Next' }).click();
    await expect(this.root.getByRole('heading', { name: '2. Plants' })).toBeVisible();
    return this;
  }

  /** Feature-strip shape: the two steps are the whole wizard. */
  async expectNoSpaceOrStrainForms() {
    await expect(this.page.getByLabel('Width (cm)')).toHaveCount(0);
    await expect(this.root.getByText('Strain', { exact: true })).toHaveCount(0);
    return this;
  }

  async startGrow(grow: {
    name: string;
    strainLabel: string;
    plants: number;
    namePrefix: string;
  }) {
    await this.page.getByLabel('Grow name').fill(grow.name);
    await this.page.getByLabel('Strain label').fill(grow.strainLabel);
    await this.page.getByLabel('Photoperiod').selectOption('auto');
    await this.page.getByLabel('Name prefix').fill(grow.namePrefix);
    await this.page.getByLabel('Plants', { exact: true }).fill(String(grow.plants));
    return this;
  }

  async submit() {
    await this.root.getByRole('button', { name: 'Start the grow' }).click();
  }

  async dismissOnPlants() {
    await this.root
      .getByRole('button', { name: "Dismiss — I'll explore on my own" })
      .click();
    await this.expectGone();
    return this;
  }

  async expectGrowDashboard(growName: string, plants: string[]) {
    await expect(
      this.page.getByRole('heading', { name: growName, exact: true }),
    ).toBeVisible();
    for (const plant of plants) {
      await expect(this.page.getByRole('link', { name: plant, exact: true })).toBeVisible();
    }
    return this;
  }
}
