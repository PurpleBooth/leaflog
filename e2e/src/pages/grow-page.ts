// Page object: the grow page — one grow's dashboard. Owns the
// header's Edit control, the phase badge, the quick-add phase
// choreography, the timeline with its undo banner, the section
// heading flow, and the Environment section's shared chart furniture
// (history window control, chart cards, markers toggle, not-measured
// card, marker ticks and tooltips). Steps tell the story in one line.

import { expect, type Locator, type Page } from '@playwright/test';
import { chartOf, hoverChartAt, setMarkersToggle } from './charts';
import { GrowStory } from './grow-story';
import { QuickAdd } from './quick-add';
import { armNoReloadGuard, markerTicks, url } from '../helpers';

/** The section header's one shared history window control. */
export function historyWindowControl(page: Page): Locator {
  return page.getByRole('group', { name: 'History window' });
}

/** The display names the UI spells phase labels with. */
const PHASE_DISPLAY: Record<string, string> = {
  germination: 'Germination',
  seedling: 'Seedling',
  vegetative: 'Vegetative',
  flower: 'Flowering',
  drying: 'Drying',
  curing: 'Curing',
};

/** The landing route's address: the router drops the trailing slash
 *  the link carries. */
const ROOT = new RegExp(`${url('/').slice(0, -1)}/?$`);

export class GrowPage {
  constructor(private readonly page: Page) {}

  // --- reaching the page and its places -------------------------------

  /** The served SPA route answers under the ingress prefix. */
  async open(growId: string) {
    await this.page.goto(url(`/grows/${growId}`));
    return this;
  }

  async expectHeading(name: string) {
    await expect(
      this.page.getByRole('heading', { name, exact: true }),
    ).toBeVisible();
    return this;
  }

  /** The Environment section's chart cards have mounted. */
  async expectEnvironmentMounted() {
    await expect(chartOf(this.page, 'temperature').card).toBeVisible();
    return this;
  }

  /** Saving or deleting returns to the overview route itself, not
   *  merely to its heading. */
  async expectAtGrow(growId: string) {
    await expect(this.page).toHaveURL(url(`/grows/${growId}`));
    return this;
  }

  async expectAtRoot() {
    await expect(this.page).toHaveURL(ROOT);
    await expect(
      this.page.getByRole('heading', { name: 'Grows', exact: true }),
    ).toBeVisible();
    return this;
  }

  async expectTextAbsent(text: string) {
    await expect(this.page.getByText(text, { exact: true })).toHaveCount(0);
    return this;
  }

  // --- the header -------------------------------------------------------

  /** The control is a real link (deep-linkable, opens in a new tab)
   *  with an ingress-safe relative target, not a native /static or
   *  absolute path, styled like the quiet button it replaces. */
  async followEditLink(growId: string) {
    const editLink = this.page.getByRole('link', { name: 'Edit grow' });
    await expect(editLink).toBeVisible();
    await expect(editLink).toHaveClass(/btn/);
    const href = await editLink.first().getAttribute('href');
    expect(href).not.toBeNull();
    expect(href!.endsWith(`/grows/${growId}/edit`)).toBe(true);
    expect(href!.startsWith('/')).toBe(true);

    await editLink.click();
    await expect(this.page).toHaveURL(url(`/grows/${growId}/edit`));
    return this;
  }

  // --- the phase badge ---------------------------------------------------

  private get badge(): Locator {
    return this.page.locator('#phase-day');
  }

  async expectBadgeVisible() {
    await expect(this.badge).toBeVisible();
    return this;
  }

  /** The badge spells the phase label and the forecast's day count. */
  async expectBadge(phase: string, day: number) {
    await expect(this.badge).toHaveText(`${PHASE_DISPLAY[phase]} · day ${day}`);
    return this;
  }

  /** Set phase lives in the quick-add dialog; the badge must be
   *  visible before the flip: the flip updates it in place. */
  async recordBackdatedPhase(date: string, phaseLabel: string) {
    await this.expectBadgeVisible();

    const quickAdd = new QuickAdd(this.page);
    await quickAdd.openMenu();
    await quickAdd.pickBackdated(date, phaseLabel);
    return this;
  }

  // --- the timeline and its undo banner ----------------------------------

  /** The timeline row for one watering volume: a Water entry whose
   *  text carries the volume. */
  waterRow(volume: number): Locator {
    return new GrowStory(this.page)
      .days()
      .locator('ul.list-none li')
      .filter({ has: this.page.locator('strong:text-is("Water")') })
      .filter({ hasText: String(volume) });
  }

  /** One timeline entry by its leading text. */
  storyEntry(label: string): Locator {
    return new GrowStory(this.page).entry(label);
  }

  async deleteWaterEntry(volume: number) {
    // No confirmation dialog: the first click deletes and raises the
    // undo banner.
    await this.waterRow(volume).getByRole('button', { name: 'Delete entry' }).click();
    return this;
  }

  async expectWaterEntryGone(volume: number) {
    await expect(this.waterRow(volume)).toHaveCount(0);
    return this;
  }

  async expectWaterEntryVisible(volume: number) {
    await expect(this.waterRow(volume)).toBeVisible();
    return this;
  }

  async expectStoryEntryContains(label: string, text: string) {
    await expect(this.storyEntry(label)).toContainText(text);
    return this;
  }

  async undoDeletion() {
    await this.page.getByRole('button', { name: 'Undo' }).click();
    return this;
  }

  async expectUndoBannerVisible() {
    await expect(this.page.getByText('Entry deleted.')).toBeVisible();
    return this;
  }

  /** The banner clears on undo, or on its own once the undo window
   *  lapses (pass a timeout wider than the window). */
  async expectUndoBannerGone(timeout?: number) {
    await expect(this.page.getByText('Entry deleted.')).toBeHidden(
      timeout === undefined ? undefined : { timeout },
    );
    return this;
  }

  // --- the Environment section's shared chart furniture ------------------

  historyChart(role: string): Locator {
    return chartOf(this.page, role).svg;
  }

  historyCard(role: string): Locator {
    return chartOf(this.page, role).card;
  }

  async switchWindow(name: string) {
    await historyWindowControl(this.page)
      .getByRole('button', { name, exact: true })
      .click();
    return this;
  }

  async expectWindowActive(name: string) {
    await expect(
      historyWindowControl(this.page).getByRole('button', { name, exact: true }),
    ).toHaveClass(/btn-primary/);
    return this;
  }

  async expectWindowInactive(name: string) {
    await expect(
      historyWindowControl(this.page).getByRole('button', { name, exact: true }),
    ).not.toHaveClass(/btn-primary/);
    return this;
  }

  /** First visit: the 7-day default is active, with exactly three
   *  positions — no disabled teaser for a fourth. */
  async expectDefaultWeekWindow() {
    const control = historyWindowControl(this.page);
    await expect(control.getByRole('button')).toHaveCount(3);
    await expect(control.getByRole('button', { name: '7d' })).toHaveClass(/btn-primary/);
    await expect(control.getByRole('button', { name: '24h' })).not.toHaveClass(/btn-primary/);
    await expect(control.getByRole('button', { name: '30d' })).not.toHaveClass(/btn-primary/);
    return this;
  }

  /** Chart windows are the section's one shared control (the
   *  per-card toggles are gone): 24h / 7d / 30d, rolling windows
   *  ending now, never a calendar day. Only the bound roles carry
   *  cards (temperature, humidity, and VPD derived from both — the
   *  card-visibility rule). */
  async expectOnlySharedWindowControl() {
    const chartCards = this.page.locator('.card', {
      has: this.page.locator('svg[aria-label$=" history"]'),
    });
    await expect(chartCards).toHaveCount(3);
    await expect(this.page.getByRole('group', { name: 'Chart window' })).toHaveCount(0);
    await expect(
      this.page.getByRole('button', { name: /^(Day|Week|Month)$/ }),
    ).toHaveCount(0);
    const control = historyWindowControl(this.page);
    await expect(
      control.getByRole('button', { name: '24h', exact: true }),
    ).toHaveCount(1);
    await expect(
      control.getByRole('button', { name: '7d', exact: true }),
    ).toHaveCount(1);
    await expect(
      control.getByRole('button', { name: '30d', exact: true }),
    ).toHaveCount(1);
    return this;
  }

  /** The section control is the only one; the cards stay
   *  control-free. */
  async expectCardsControlFree(roles: string[]) {
    for (const role of roles) {
      await expect(
        chartOf(this.page, role).card.getByRole('group', { name: 'Chart window' }),
      ).toHaveCount(0);
    }
    return this;
  }

  async expectChartVisible(role: string) {
    await expect(chartOf(this.page, role).svg).toBeVisible();
    return this;
  }

  async expectNoCharts(roles: string[]) {
    for (const role of roles) {
      await expect(chartOf(this.page, role).svg).toHaveCount(0);
    }
    return this;
  }

  /** The bound roles draw their charts, and no "no sensor bound"
   *  placeholder stands in for them. */
  async expectBoundCharts(roles: string[]) {
    for (const role of roles) {
      await expect(chartOf(this.page, role).svg).toBeVisible();
    }
    await expect(this.page.getByText('No sensor bound for this role.')).toHaveCount(0);
    return this;
  }

  /** Hiding is the unbound state; a bound card never vanishes on a
   *  failed fetch — it degrades with a banner naming the failure. */
  async expectChartFailureBanner(role: string) {
    await expect(chartOf(this.page, role).card.getByRole('alert')).toContainText(
      'History unavailable',
    );
    return this;
  }

  async expectChartBannerGone(role: string) {
    await expect(chartOf(this.page, role).card.getByRole('alert')).toHaveCount(0);
    return this;
  }

  async expectEnvironmentHeadingOnly() {
    await expect(this.page.getByRole('heading', { name: 'Environment' })).toHaveCount(1);
    await expect(this.page.getByRole('heading', { name: 'History' })).toHaveCount(0);
    return this;
  }

  /** The page's section flow: Environment, Forecast, Feeding
   *  schedule, Grow story — in that order. */
  async expectSectionFlow() {
    const headings = await this.page
      .getByRole('heading')
      .evaluateAll((els) => els.map((el) => el.textContent?.trim() ?? ''));
    const at = (name: string) => headings.indexOf(name);
    expect(at('Environment'), `headings: ${headings.join(' | ')}`).toBeGreaterThanOrEqual(0);
    expect(at('Environment')).toBeLessThan(at('Forecast'));
    expect(at('Forecast')).toBeLessThan(at('Feeding schedule'));
    expect(at('Feeding schedule')).toBeLessThan(at('Grow story'));
  }

  // --- the not-measured card ----------------------------------------------

  /** The quiet card listing the unbound charted roles, located by
   *  its heading. */
  notMeasuredCard(): Locator {
    return this.page.locator('.card', {
      has: this.page.getByRole('heading', { name: 'Not measured' }),
    });
  }

  /** One quiet card, exactly the given unbound charted roles in
   *  card order. */
  async expectNotMeasuredRoles(labels: string[]) {
    const card = this.notMeasuredCard();
    await expect(card).toBeVisible();
    await expect(card.getByRole('listitem')).toHaveText(labels);
    return this;
  }

  async expectNoNotMeasuredCard() {
    await expect(this.page.getByRole('heading', { name: 'Not measured' })).toHaveCount(0);
    return this;
  }

  /** Each chip is the bind affordance into the existing flow on the
   *  edit page, under the ingress prefix like every in-app href. */
  async expectChipsLinkTo(href: string) {
    for (const chip of await this.notMeasuredCard().getByRole('link').all()) {
      expect(await chip.getAttribute('href'), 'chip links to the edit page').toBe(href);
    }
    return this;
  }

  async followChip(label: string) {
    await armNoReloadGuard(this.page);
    await this.notMeasuredCard().getByRole('link', { name: label }).click();
    await expect(
      this.page.getByRole('heading', { name: 'Entity bindings' }),
    ).toBeVisible();
    return this;
  }

  // --- the markers toggle and the chart ticks ------------------------------

  /** The section-header switch drives every chart's ticks at once. */
  async setMarkers(on: boolean) {
    await setMarkersToggle(this.page, on);
    return this;
  }

  async expectTickVisible(role: string, because: string) {
    await expect
      .poll(
        async () => (await markerTicks(chartOf(this.page, role).svg)).length,
        because,
      )
      .toBeGreaterThanOrEqual(1);
    return this;
  }

  async expectTicksHidden(role: string, because: string) {
    await expect
      .poll(
        async () => (await markerTicks(chartOf(this.page, role).svg)).length,
        because,
      )
      .toBe(0);
    return this;
  }

  /** Hovers one chart at a relative position inside its box. */
  async hoverChart(role: string, xRatio: number, yRatio: number) {
    await hoverChartAt(this.page, chartOf(this.page, role).svg, xRatio, yRatio);
    return this;
  }

  /** The tick's y is placement geometry, so the tooltip says what
   *  happened, not a value. */
  async expectEventTooltip(role: string) {
    await expect(
      chartOf(this.page, role).card.getByText(/UTC — (Day|Night)Lights$/),
    ).toBeVisible();
    return this;
  }

  // --- the remembered window ----------------------------------------------

  /** The window choice persists under the app's own storage key. */
  async expectHistoryWindowStored(value: string) {
    expect(
      await this.page.evaluate(() => localStorage.getItem('leaflog.history-window')),
    ).toBe(value);
    return this;
  }

  // --- the retired Live sensors surface -------------------------------------

  async expectLiveSensorsGone() {
    await expect(this.page.getByText('Live sensors')).toHaveCount(0);
    await expect(this.page.getByText('Loading…', { exact: true })).toHaveCount(0);
    return this;
  }
}
