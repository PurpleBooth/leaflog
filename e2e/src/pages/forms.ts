// Page objects for the app's forms: the grow create form on the
// Grows page, the grow edit form with its collapsed Advanced
// settings, the grow page header with its strain-label cluster, and
// the plant wet-weight form. Each owns its locators, waits and
// guarded saves — the no-reload guard is part of the behaviour, so
// every save here is intercepted by the app, never a native submit.

import { expect, type Locator, type Page } from '@playwright/test';
import { armNoReloadGuard, url } from '../helpers';

/** One round of advanced-settings tuning, as the feature states it. */
export interface Tuning {
  strainLabel: string;
  photoperiod: string;
  heat: string;
  cold: string;
  light: string;
  watts: string;
}

/** The grow create/edit form. */
export class GrowForm {
  constructor(private readonly page: Page) {}

  /** The grow's card on the Grows page. */
  growCard(name: string): Locator {
    return this.page.locator('li.card', { hasText: name });
  }

  /** Starts a grow from the Grows page's form and saves it guarded. */
  async startGrow(name: string, startedOn: string) {
    await this.page.goto(url('/'));
    await this.page.getByRole('button', { name: 'Start a grow' }).click();
    await this.page.getByLabel('Name *', { exact: true }).fill(name);
    await this.page.getByLabel('Started (seed/clone) *').fill(startedOn);
    await this.saveGuarded();
  }

  async open(growId: string) {
    await this.page.goto(url(`/grows/${growId}`));
  }

  async expectHeading(name: string) {
    await expect(
      this.page.getByRole('heading', { name, exact: true }),
    ).toBeVisible();
  }

  /** The header Edit control navigates to the edit page. */
  async beginEdit(growId: string) {
    await this.page.getByRole('link', { name: 'Edit grow' }).click();
    await expect(this.page).toHaveURL(url(`/grows/${growId}/edit`));
  }

  async fillName(name: string) {
    await this.page.getByLabel('Name *', { exact: true }).fill(name);
  }

  /** Arms the no-reload guard and saves. */
  async saveGuarded() {
    await armNoReloadGuard(this.page);
    await this.page.getByRole('button', { name: 'Save' }).click();
  }

  /** Saving returns to the overview. */
  async expectBackOnOverview(growId: string) {
    await expect(this.page).toHaveURL(url(`/grows/${growId}`));
  }

  /** The strain facts sit with the main grow fields; the tuning
   *  knobs live under Advanced settings, collapsed by default so the
   *  daily flow stays simple. */
  async tuneAdvanced(tuning: Tuning) {
    await this.page
      .getByLabel('Strain label', { exact: true })
      .fill(tuning.strainLabel);
    await this.page.getByLabel('Photoperiod').selectOption(tuning.photoperiod);

    await expect(this.page.getByLabel('Heat tolerance')).toBeHidden();
    await this.page.getByText('Advanced settings', { exact: true }).click();

    await this.page.getByLabel('Heat tolerance').selectOption(tuning.heat);
    await this.page.getByLabel('Cold tolerance').selectOption(tuning.cold);
    await this.page.getByLabel('Light tolerance').selectOption(tuning.light);
    await this.page.getByLabel('Real wall watts').fill(tuning.watts);
    await this.page.getByLabel('Dimmable').uncheck();
  }

  /** After a reload the edit form shows the tuning again. */
  async expectTuningEchoed(growId: string, tuning: Tuning) {
    await this.page.reload();
    await this.beginEdit(growId);
    await expect(this.page.getByLabel('Strain label', { exact: true })).toHaveValue(
      tuning.strainLabel,
    );
    await expect(this.page.getByLabel('Photoperiod')).toHaveValue(
      tuning.photoperiod,
    );
    await this.page.getByText('Advanced settings', { exact: true }).click();
    await expect(this.page.getByLabel('Heat tolerance')).toHaveValue(tuning.heat);
    await expect(this.page.getByLabel('Cold tolerance')).toHaveValue(tuning.cold);
    await expect(this.page.getByLabel('Light tolerance')).toHaveValue(tuning.light);
    await expect(this.page.getByLabel('Real wall watts')).toHaveValue(tuning.watts);
    await expect(this.page.getByLabel('Dimmable')).not.toBeChecked();
  }
}

/** The grow page header: heading, the strain-label cluster beside
 *  the medium glyph, and the badges. */
export class GrowHeader {
  constructor(private readonly page: Page) {}

  /** The label joins the quiet header cluster beside the medium glyph. */
  async expectStrainLabelBesideMedium(label: string) {
    await expect(this.page.getByText(label, { exact: true })).toBeVisible();
    await expect(
      this.page.locator('[aria-hidden="true"]', { hasText: '🪴' }),
    ).toBeVisible();
  }

  /** Loose geometry, like the today-marker case: x position only,
   *  never pixel-exact. */
  async expectEditRightOf(label: string) {
    const editLink = this.page.getByRole('link', { name: 'Edit grow' });
    await expect(editLink).toBeVisible();
    expect((await editLink.boundingBox())!.x).toBeGreaterThan(
      (await this.page.getByText(label, { exact: true }).boundingBox())!.x,
    );
  }

  async expectLabelAfterReload(label: string) {
    await this.page.reload();
    await expect(this.page.getByText(label, { exact: true })).toBeVisible();
  }

  /** A grow without a strain label renders nothing in the label slot:
   *  there is no catalogue left that could leak in as a badge. */
  async expectOnlyMediumAndPhaseBadges() {
    await expect(this.page.locator('span.badge', { hasText: '🪴' })).toHaveCount(1);
    // Two badges (medium and phase day): no strain badge beside them.
    // The phase-day badge arrives with the forecast fetch.
    const badges = this.page
      .locator('div.flex.flex-wrap.items-center.gap-2')
      .first()
      .locator('span.badge');
    await expect(badges).toHaveCount(2);
  }
}

/** The plant page's wet-weight form (imperial and metric). */
export class PlantForm {
  constructor(private readonly page: Page) {}

  async open(plantId: string) {
    await this.page.goto(url(`/plants/${plantId}`));
  }

  async expectNamed(name: string) {
    await expect(this.page.getByText(name, { exact: true })).toBeVisible();
  }

  /** The imperial input is typed key by key, and the field must hold
   *  exactly what was typed before the save. */
  async recordWetWeightOz(oz: string) {
    await this.page.getByRole('button', { name: 'Edit plant' }).click();
    const wet = this.page.getByLabel('Wet weight (oz)');
    await wet.pressSequentially(oz);
    await expect(wet).toHaveValue(oz);
    await this.page.getByRole('button', { name: 'Save' }).click();
  }

  async recordWetWeightGrams(grams: string) {
    await this.page.getByRole('button', { name: 'Edit plant' }).click();
    await this.page.getByLabel('Wet weight (g)').fill(grams);
    await armNoReloadGuard(this.page);
    await this.page.getByRole('button', { name: 'Save' }).click();
  }

  async expectShows(text: string) {
    await expect(this.page.getByText(text)).toBeVisible();
  }
}
