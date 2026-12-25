// Page object: the grow story timeline — the per-day cards, their
// photos, the per-day photo upload form (a closed details element),
// pagination ("Load older days") and the photo's plant credit. The
// thumbnails carry an alt attribute (empty for the seeded image);
// the plant name arrives through the photo link's accessible name.

import { expect, type Locator, type Page } from '@playwright/test';
import { url } from '../helpers';

export type PhotoFile = { name: string; mimeType: 'image/png'; buffer: Buffer };

export class GrowStory {
  constructor(private readonly page: Page) {}

  /** The story's day cards, newest first. */
  days(): Locator {
    return this.page.getByTestId('story-day');
  }

  /** The day card carrying the given entry text. */
  day(text: string): Locator {
    return this.days().filter({ hasText: text });
  }

  /** The timeline entry with the given leading text, first match. */
  entry(text: string): Locator {
    return this.day(text).locator('li', { hasText: text }).first();
  }

  /** Every photo thumbnail across the visible days. */
  photos(): Locator {
    return this.days().locator('img[alt]');
  }

  private firstPhoto(): Locator {
    return this.photos().first();
  }

  async expectPhotoVisible() {
    await expect(this.firstPhoto()).toBeVisible();
    return this;
  }

  /** The thumbnail decoded: it loaded from the backend. */
  async expectPhotoDecoded() {
    expect(
      await this.firstPhoto().evaluate((img) => (img as HTMLImageElement).naturalWidth),
    ).toBeGreaterThan(0);
    return this;
  }

  async expectNoPhotos() {
    await expect(this.photos()).toHaveCount(0);
    return this;
  }

  async expectPhotoSurvivesReload() {
    await this.page.reload();
    await this.expectPhotoVisible();
    return this;
  }

  /** Opens the day card's upload drawer and picks the file. */
  async addPhotoToDay(dayText: string, file: PhotoFile) {
    const day = this.day(dayText);
    await day.locator('summary').click();
    await day.locator('input[type=file]').setInputFiles(file);
    return this;
  }

  /** Backdates the drawer's photo to a local timestamp. */
  async dateDayPhoto(dayText: string, local: string) {
    await this.day(dayText).locator('input[type=datetime-local]').fill(local);
    return this;
  }

  async attributeDayPhoto(dayText: string, plantName: string) {
    await this.day(dayText).getByRole('checkbox', { name: plantName }).check();
    return this;
  }

  /** Posts the drawer's upload and waits for the response; the file
   *  input hides once the drawer resets. */
  async uploadDayPhoto(dayText: string, growId: string) {
    const day = this.day(dayText);
    // The upload POSTs the photo; the response wait below is the
    // reload guard for this path (no form submit happens here).
    const uploaded = this.page.waitForResponse(
      (response) =>
        new URL(response.url()).pathname === url(`/api/grows/${growId}/photos`) &&
        response.request().method() === 'POST',
    );
    await day.getByRole('button', { name: 'Upload photo', exact: true }).click();
    expect((await uploaded).ok()).toBeTruthy();
    await expect(day.locator('input[type=file]')).toBeHidden();
    return this;
  }

  /** The story pages seven days at a time. */
  async loadOlderDays() {
    await this.page.getByRole('button', { name: 'Load older days' }).click();
    return this;
  }

  /** The credited photo shows its day card; the link's accessible
   *  name is "Open the original photo: <date · plant>". */
  async expectPhotoCredited(plantName: string) {
    const photo = this.days().filter({ has: this.page.locator('img[alt]') });
    await expect(
      photo.getByRole('link', { name: plantName, exact: false }),
    ).toBeVisible();
    return this;
  }
}
