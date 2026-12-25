// Page object: the env-history section under the chart-rendering
// verification sweep (24). Owns the section's choreography — chart
// locators, history-window switches, marker toggles — plus the
// screenshot sweep across viewports, colour schemes, markers and
// windows. The module-scoped shot list bridges the sweep step to its
// picture check because the scenarios of a feature run sequentially
// (workers: 1).

import { statSync } from 'node:fs';
import {
  expect,
  type Browser,
  type Locator,
  type Page,
  type TestInfo,
} from '@playwright/test';
import { markerTicks, revealRootZone, url } from '../helpers';
import { chartOf, setMarkersToggle } from './charts';
import { historyWindowControl } from './grow-page';

const CHART_ROLES = ['temperature', 'humidity', 'soil_moisture', 'ph', 'ec'] as const;

const uniqueTickXs = (ticks: Array<{ x: number }>): number[] => [
  ...new Set(ticks.map((tick) => tick.x)),
];

export class VerificationSweep {
  constructor(private readonly page: Page) {}

  /** One role's history chart svg inside the section. */
  chart(role: string): Locator {
    return chartOf(this.page, role).svg;
  }

  /** The grow page with the whole section rendered: the top charts
   *  paint immediately, the Root zone needs its lazy reveal before
   *  its charts mount. */
  async open(growId: string): Promise<this> {
    await this.page.goto(url(`/grows/${growId}`));
    await expect(this.chart('temperature')).toBeVisible();
    await revealRootZone(this.page);
    await expect(this.chart('soil_moisture')).toBeVisible();
    return this;
  }

  /** Tag the mounted svg roots so a later re-render is detectable: a
   *  fresh chart element drops the attribute. */
  async tagCharts(): Promise<this> {
    for (const role of ['temperature', 'soil_moisture'] as const) {
      await this.chart(role).evaluate((el) => {
        el.dataset.sweepTag = 'original';
      });
    }
    return this;
  }

  /** One history-window switch: the click plus the settle of every
   *  role's history response, so the charts are redrawn when we look. */
  async switchWindow(label: string, growId: string): Promise<this> {
    const settled = Promise.all(
      CHART_ROLES.map((role) =>
        this.page.waitForResponse(
          (response) =>
            response.url().includes(`api/grows/${growId}/history`) &&
            response.url().includes(`role=${role}&`),
          { timeout: 10_000 },
        ),
      ),
    );
    await historyWindowControl(this.page)
      .getByRole('button', { name: label, exact: true })
      .click();
    await settled;
    return this;
  }

  /** The chart re-used its svg root instead of re-rendering. */
  async expectChartSurvived(role: 'temperature' | 'soil_moisture'): Promise<this> {
    await expect
      .poll(() => this.chart(role).evaluate((el) => el.dataset.sweepTag))
      .toBe('original');
    return this;
  }

  /** One glyph per logged event, no two glyphs stacked at one x. */
  async expectOneGlyphPerEvent(label: string, expectedTicks: number): Promise<this> {
    const ticks = await markerTicks(this.chart('soil_moisture'));
    expect(ticks.length, `ticks in the ${label} window`).toBe(expectedTicks);
    expect(uniqueTickXs(ticks).length, `distinct tick xs in ${label}`).toBe(ticks.length);
    return this;
  }

  async setMarkers(on: boolean): Promise<this> {
    await setMarkersToggle(this.page, on);
    return this;
  }

  async expectTicksCleared(): Promise<this> {
    await expect.poll(async () => markerTicks(this.chart('soil_moisture'))).toEqual([]);
    return this;
  }

  async expectTicksRestoredCleanly(): Promise<this> {
    const backTicks = await markerTicks(this.chart('soil_moisture'));
    expect(uniqueTickXs(backTicks).length).toBe(backTicks.length);
    return this;
  }
}

// Screenshots collected during the sweep, checked afterwards.
let sweepShots: string[] = [];

/** The camera half of the sweep: throwaway contexts per viewport and
 *  colour scheme, each pass walking markers off/on and the three
 *  history windows, screenshotting the section every stop. */
export async function sweepSectionPictures(
  browser: Browser,
  growId: string,
  testInfo: TestInfo,
): Promise<void> {
  sweepShots = [];
  for (const viewport of [
    { name: 'desktop', width: 1280, height: 720 },
    { name: 'mobile', width: 390, height: 812 },
  ]) {
    for (const scheme of ['light', 'dark'] as const) {
      const context = await browser.newContext({
        viewport: { width: viewport.width, height: viewport.height },
        colorScheme: scheme,
      });
      const page = await context.newPage();
      const sweep = new VerificationSweep(page);
      await sweep.open(growId);
      const section = page.locator('#env-section');
      for (const markers of ['on', 'off'] as const) {
        if (markers === 'off') {
          await sweep.setMarkers(false);
        }
        for (const label of ['24h', '7d', '30d']) {
          await sweep.switchWindow(label, growId);
          await expect(section).toBeVisible();
          const shot = `env-${viewport.name}-${scheme}-markers-${markers}-${label}.png`;
          testInfo.annotations.push({ type: 'screenshot', description: shot });
          await section.screenshot({ path: testInfo.outputPath(shot) });
          sweepShots.push(testInfo.outputPath(shot));
        }
      }
      await context.close();
    }
  }
}

/** Every pass left a non-empty picture: 2 viewports × 2 schemes ×
 *  2 marker states × 3 windows. */
export function expectQuietPictures(): void {
  expect(sweepShots.length, 'one picture per window value per pass').toBe(24);
  for (const shot of sweepShots) {
    expect(statSync(shot).size, shot).toBeGreaterThan(0);
  }
}
