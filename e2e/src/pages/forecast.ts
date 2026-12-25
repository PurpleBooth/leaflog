// Page object: the grow's forecast gantt (05). Owns the gantt's
// choreography (opening the grow page, arming the no-reload guard)
// and the today-marker geometry observations — the marker must sit
// in the track area with the bars, past the phase-label gutter.

import { expect, type Locator, type Page } from '@playwright/test';
import { armNoReloadGuard, url } from '../helpers';

export class ForecastGantt {
  private readonly chart: Locator;
  private readonly marker: Locator;

  constructor(private readonly page: Page) {
    this.chart = page.locator('div.gantt-chart');
    this.marker = page.locator('div.gantt-today');
  }

  /** The grow page with the forecast armed for the no-reload check:
   *  the gantt draws on load, so the guard goes up right after. */
  async open(growId: string): Promise<this> {
    await this.page.goto(url(`/grows/${growId}`));
    await armNoReloadGuard(this.page);
    return this;
  }

  async expectDrawn(): Promise<this> {
    await expect(this.chart).toBeVisible();
    await expect(this.marker).toBeVisible();
    return this;
  }

  async expectMarkerPastLabelGutter(): Promise<this> {
    const markerBox = await this.marker.boundingBox();
    const labelBox = await this.page.locator('span.gantt-phase-label').first().boundingBox();
    expect(markerBox).not.toBeNull();
    expect(labelBox).not.toBeNull();
    expect(
      markerBox!.x,
      'the today marker must sit past the label gutter, not inside it',
    ).toBeGreaterThan(labelBox!.x);
    return this;
  }

  async expectMarkerInsideTrackArea(): Promise<this> {
    const markerBox = await this.marker.boundingBox();
    const trackBox = await this.page.locator('div.gantt-track').first().boundingBox();
    expect(markerBox).not.toBeNull();
    expect(trackBox).not.toBeNull();
    expect(
      markerBox!.x,
      'the today marker must sit inside the track area with the bars',
    ).toBeGreaterThanOrEqual(trackBox!.x);
    return this;
  }
}
