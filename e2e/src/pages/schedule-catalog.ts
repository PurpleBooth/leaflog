// Page object: the feeding-schedule catalog. Covers the compact
// header action, the shared template inset (read through the layout
// probe) and the empty state's breathing room below the page top.

import { expect, type Locator, type Page } from '@playwright/test';
import { INSET, pageInset } from './layout';
import { url } from '../helpers';

export class ScheduleCatalog {
  constructor(private readonly page: Page) {}

  async open() {
    await this.page.goto(url('/schedules'));
  }

  /** The catalog's create action stays a compact in-page link, not a
   *  big CTA: small badge sizing, inline with the heading. */
  async expectCompactNewScheduleAction() {
    const action = this.newScheduleAction();
    await expect(action).toBeVisible();
    await expect(action).toHaveClass(/\bbtn-sm\b/);
  }

  newScheduleAction(): Locator {
    return this.page.getByRole('link', { name: 'New schedule', exact: true });
  }

  /** The shared page template is unchanged here. */
  async expectSharedInset() {
    expect(await pageInset(this.page)).toEqual(INSET);
  }

  /** The empty state card sits right under the page top with the
   *  template's top padding as breathing room. */
  async expectEmptyCardBelowPageTop() {
    const card = this.page.locator('main .card').first();
    const offset = await card.evaluate((element) => {
      const main = document.querySelector('main')!;
      return element.getBoundingClientRect().top - main.getBoundingClientRect().top;
    });
    expect(offset).toBe(24);
  }
}
