// Chart-domain page objects: one role's history chart card, the
// hover that snaps the axis tooltip, the Air / Root zone group
// layout, the adopted-theme framing iframe, and the Grows page's
// sparkline cards. Chart geometry walkers (band regions, ticks,
// strip labels) and the API seeding helpers stay in ../helpers —
// these objects give the walkers domain names.

import {
  expect,
  type Locator,
  type Page,
} from '@playwright/test';
import { filledPaths, nightBlocks } from '../helpers';

// --- Role chart cards ---------------------------------------------

/** Hovers the middle of one chart's SVG so the axis tooltip snaps.
 *  Works for in-iframe charts too: Playwright's boundingBox is
 *  main-frame viewport coordinates. */
export async function hoverCenter(page: Page, svg: Locator): Promise<void> {
  await hoverChartAt(page, svg, 0.5, 0.5);
}

/** Hovers one chart's SVG at a relative position inside its box. */
export async function hoverChartAt(
  page: Page,
  svg: Locator,
  xRatio: number,
  yRatio: number,
): Promise<void> {
  await svg.scrollIntoViewIfNeeded();
  const box = await svg.boundingBox();
  expect(box, 'chart laid out for hover').not.toBeNull();
  await page.mouse.move(box!.x + box!.width * xRatio, box!.y + box!.height * yRatio, {
    steps: 5,
  });
}

/** The section-header markers switch, shared by the grow page's tick
 *  checks and the verification sweep. */
export async function setMarkersToggle(page: Page, on: boolean): Promise<void> {
  const toggle = page.getByLabel('Markers');
  if (on) {
    await toggle.check();
  } else {
    await toggle.uncheck();
  }
}

/** One role's history chart card on a grow page: the svg, its card,
 *  the hover that snaps the axis tooltip, and the tooltip read. */
export class RoleChart {
  readonly svg: Locator;
  readonly card: Locator;

  constructor(private readonly page: Page, role: string) {
    this.svg = page.locator(`svg[aria-label="${role} history"]`);
    this.card = page.locator('.card', { has: this.svg });
  }

  expectVisible() {
    return expect(this.svg).toBeVisible();
  }

  /** The unbound role renders no card at all. */
  expectAbsent() {
    return expect(this.svg).toHaveCount(0);
  }

  /** Hovers the svg's middle so the axis tooltip snaps. */
  hoverCenter() {
    return hoverCenter(this.page, this.svg);
  }

  /** The visible tooltip node on the card, if any. */
  tooltip(): Locator {
    return this.card.getByText(/UTC/).first();
  }

  /** The tooltip's text, or '' when no tooltip shows. */
  async tooltipText(): Promise<string> {
    const tip = this.tooltip();
    if (!(await tip.isVisible().catch(() => false))) {
      return '';
    }
    return (await tip.textContent()) ?? '';
  }

  // --- the Day/Night strip ---------------------------------------------

  /** The Day/Night strip's night blocks under this chart's axis: the
   *  geometry walker (nightBlocks) lives in ../helpers, this gives
   *  it the chart's name. */
  nights() {
    return nightBlocks(this.svg);
  }

  /** At least `min` night blocks paint in the strip. */
  async expectNightsAtLeast(min: number, because: string) {
    expect((await nightBlocks(this.svg)).length, because).toBeGreaterThanOrEqual(min);
    return this;
  }

  /** Day all day: the strip paints no block at all. */
  async expectNoNights(because: string) {
    expect(await nightBlocks(this.svg), because).toEqual([]);
    return this;
  }

  /** Every night renders as a slim lane (a 10 px strip) under the
   *  axis, never as a tall block. */
  async expectNightsSlim() {
    for (const night of await nightBlocks(this.svg)) {
      expect(night.height, 'a strip block is a 10 px lane').toBeGreaterThanOrEqual(8);
      expect(night.height).toBeLessThanOrEqual(12);
    }
    return this;
  }
}

/** The role chart for one role. */
export const chartOf = (page: Page, role: string): RoleChart =>
  new RoleChart(page, role);

// --- The Air / Root zone group layout -----------------------------

/** The grow page's Air / Root zone chart grouping: the group labels
 *  and the chart cards beneath them, read in document order. */
export class ChartGroups {
  constructor(private readonly page: Page) {}

  /** The h4/h5 headings and chart svgs in document order. */
  sequence(): Promise<string[]> {
    return this.page.evaluate(() =>
      Array.from(document.querySelectorAll('h4, h5, svg[aria-label$=" history"]')).map((el) =>
        el instanceof SVGElement
          ? (el.getAttribute('aria-label') ?? '')
          : el.textContent?.trim() ?? '',
      ),
    );
  }
}

/** The page's chart group layout. */
export const groupsOf = (page: Page): ChartGroups => new ChartGroups(page);

// --- The adopted-theme framing ------------------------------------

/** The app under an adopted Home Assistant theme: a fake HA parent
 *  page frames the app in an iframe, so the app's parent-theme
 *  reader sees the parent's hex variables. */
export class AdoptedThemeFrame {
  constructor(private readonly page: Page) {}

  /** The framing iframe's contents. */
  frame() {
    return this.page.frameLocator('iframe');
  }

  /** The parent page document: the hex variables HA themes actually
   *  ship, purple on dark, and the app framed full-viewport beneath
   *  them. */
  parentDocument(appUrl: string): string {
    return `<!doctype html>
<html style="--primary-color:#7c4dff;--accent-color:#00e5ff;--primary-background-color:#111318;--card-background-color:#1c1f24;--divider-color:rgba(255,255,255,.12);--primary-text-color:#e2e4e9;--text-primary-color:#ffffff;--success-color:#43a047;--warning-color:#ffa726;--error-color:#e53935;--info-color:#039be5">
<body style="margin:0;height:100vh"><iframe src="${appUrl}" style="width:100vw;height:100vh;border:0"></iframe></body></html>`;
  }

  /** The app's root element, as seen through the framing iframe. */
  root(): Locator {
    return this.frame().locator('html');
  }

  /** One in-frame chart svg by role. */
  svg(role: string): Locator {
    return this.frame().locator(`svg[aria-label="${role} history"]`);
  }

  /** One in-frame chart card by role. */
  card(role: string): Locator {
    return this.frame().locator('.card', { has: this.svg(role) });
  }
}

// --- The Grows page's sparkline cards -----------------------------

/** A grow's card on the Grows page, found by its name, and the
 *  sparklines it carries. */
export class GrowCard {
  readonly root: Locator;

  constructor(page: Page, name: string) {
    // The alias name is unique per run, so the lookup can only find
    // this scenario's card.
    this.root = page.locator('li', { hasText: name }).first();
  }

  /** Every sparkline on the card, by their shared label suffix. */
  sparklines(): Locator {
    return this.root.locator('svg[aria-label$=" sparkline"]');
  }

  /** One role's sparkline. */
  sparkline(role: string): Locator {
    return this.root.locator(`svg[aria-label="${role} sparkline"]`);
  }

  /** The heights of every filled, painting path in one sparkline's
   *  svg: symbols are off and no area fills, so those are the
   *  Day/Night strip's night blocks — the 3 px lane at the svg's
   *  foot. */
  async stripHeights(role: string): Promise<number[]> {
    // The shared filled-path walker is the same filter (painted,
    // non-clip paths); only the projected height is kept here.
    const boxes = await filledPaths(this.sparkline(role));
    return boxes.map((box) => box.height);
  }
}
