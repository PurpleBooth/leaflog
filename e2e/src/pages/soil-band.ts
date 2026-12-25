// Page object: the soil moisture chart card's band preset editor on
// the grow page. The editor lives inside the card, so every UI
// assertion scopes to it; the persisted truth (the settings API)
// stays with the steps. Reaching the card means the lazy Root zone
// reveal first — the grid mounts on scroll.

import { expect, type Locator, type Page } from '@playwright/test';
import { revealRootZone, url } from '../helpers';
import { chartOf } from './charts';

export class SoilBand {
  private readonly card: Locator;
  private readonly svg: Locator;

  constructor(private readonly page: Page) {
    const chart = chartOf(page, 'soil_moisture');
    this.card = chart.card;
    this.svg = chart.svg;
  }

  /** The card only renders once the Root zone grid's lazy mount has
   *  seen the scroll, so opening means navigating and revealing. */
  async open(growId: string) {
    await this.page.goto(url(`/grows/${growId}`));
    await revealRootZone(this.page);
    await expect(this.svg).toBeVisible();
    return this;
  }

  /** Widens the band override and applies it. */
  async widenTo(min: string, max: string) {
    const minInput = this.card.getByLabel('Band min %');
    await expect(minInput).toBeVisible();
    await minInput.fill(min);
    await this.card.getByLabel('Band max %').fill(max);
    await this.card.getByRole('button', { name: 'Apply band' }).click();
    await expect(this.page.getByText('Saved.')).toBeVisible();
    return this;
  }

  async expectMinValue(value: string) {
    await expect(this.card.getByLabel('Band min %')).toHaveValue(value);
    return this;
  }

  /** The stored override re-reads on the next load. */
  async reload() {
    await this.page.reload();
    return this;
  }

  /** Calls the override back to the sourced default. */
  async resetToDefault() {
    await this.page.getByRole('button', { name: 'Reset to default' }).click();
    await expect(this.page.getByText('Reset to default.')).toBeVisible();
    return this;
  }
}
