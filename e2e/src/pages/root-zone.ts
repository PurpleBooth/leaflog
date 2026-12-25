// Page object: the Root zone group on the grow page — the lazily
// mounted chart grid under the 'Root zone' heading. Owns the group's
// label and charts, the scroll reveal, the wander choreography, the
// window switch and the per-role history fetch counters (the
// lazy-mount feature's whole point, captured per page in a WeakMap
// so entries never leak between scenarios). Steps tell the story in
// one line.

import { expect, type Locator, type Page } from '@playwright/test';
import { revealRootZone } from '../helpers';
import { historyWindowControl } from './grow-page';
import { chartOf } from './charts';

/** The per-role history fetch counters of one scenario's page. */
interface FetchCounters {
  soil: () => number;
  ph: () => number;
  ec: () => number;
}

const fetchCounters = new WeakMap<Page, FetchCounters>();

export class RootZone {
  constructor(private readonly page: Page) {}

  /** The group's label — structural, always rendered, and the
   *  honest stand-in for the user's scroll into the group. */
  get label(): Locator {
    return this.page.getByRole('heading', { name: 'Root zone', exact: true });
  }

  /** One chart's svg by role. */
  chart(role: string): Locator {
    return chartOf(this.page, role).svg;
  }

  /** The card hosting one role's chart. */
  card(role: string): Locator {
    return chartOf(this.page, role).card;
  }

  /** Centered scroll: at the viewport's bottom edge the lazy block
   *  below the heading may still sit outside the IntersectionObserver. */
  async reveal() {
    await revealRootZone(this.page);
    return this;
  }

  async expectChartVisible(role: string) {
    await expect(this.chart(role)).toBeVisible();
    return this;
  }

  async scrollIntoView() {
    await this.label.scrollIntoViewIfNeeded();
    return this;
  }

  /** Scrolling away and back never re-runs the work: the mount is
   *  once-only, and a settle beat proves no timer-driven loop. */
  async wanderAwayAndBack() {
    await this.page
      .getByRole('heading', { name: 'Air', exact: true })
      .scrollIntoViewIfNeeded();
    await this.page.waitForTimeout(400);
    await this.label.scrollIntoViewIfNeeded();
    await this.page.waitForTimeout(400);
    return this;
  }

  /** The window switch lives in the History window group of the
   *  chart section; shared with the empty-window scenario. */
  async switchWindow(name: string) {
    await historyWindowControl(this.page)
      .getByRole('button', { name, exact: true })
      .click();
    return this;
  }

  async expectCardsVisible(roles: string[]) {
    for (const role of roles) {
      await expect(this.card(role)).toBeVisible();
    }
    return this;
  }

  /** The entry sits 25 hours back: inside the default 7-day window
   *  (dots draw), outside the 24-hour one (the hint appears). */
  async expectEmptyWindowHint(roles: string[]) {
    for (const role of roles) {
      await expect(
        this.card(role).getByText('No feed entries in this window.'),
      ).toBeVisible();
    }
    return this;
  }

  /** Unbound stays unbound: no card and no hint for a role without
   *  data — that story belongs to the not-measured card. */
  async expectUnboundRoleSilent(role: string) {
    await expect(chartOf(this.page, role).svg).toHaveCount(0);
    await expect(this.page.getByText('No readings in this window.')).toHaveCount(0);
    return this;
  }

  // --- the per-role history fetch counters ----------------------------------

  /** Counts every history response one role fetches (failures
   *  included — a retry loop must show up here). Must be installed
   *  before the first navigation so no request escapes the count. */
  installFetchCounters(growId: string) {
    const counts: Record<string, number> = {};
    for (const role of ['soil_moisture', 'ph', 'ec']) counts[role] = 0;
    this.page.on('response', (response) => {
      const path = `api/grows/${growId}/history`;
      if (response.url().includes(path)) {
        for (const role of Object.keys(counts)) {
          if (response.url().includes(`role=${role}&`)) counts[role] += 1;
        }
      }
    });
    const counters: FetchCounters = {
      soil: () => counts.soil_moisture!,
      ph: () => counts.ph!,
      ec: () => counts.ec!,
    };
    fetchCounters.set(this.page, counters);
    return this;
  }

  private fetchCount(which: 'soil' | 'ph' | 'ec'): number {
    const counters = fetchCounters.get(this.page);
    expect(counters, 'history counters installed by the binding step').toBeDefined();
    return counters![which]();
  }

  /** The section's outline is structural: the Air charts render
   *  now, the Root zone label greets the scroll — but nothing below
   *  it has fetched or mounted yet (no tile sparkline: the grow page
   *  fetches nothing for the Root zone until it scrolls into view). */
  async expectLazyBelowFold() {
    await this.expectChartVisible('temperature');
    await expect(this.label).toBeVisible();
    for (const role of ['soil_moisture', 'ph', 'ec']) {
      await expect(this.chart(role)).toHaveCount(0);
    }
    expect(this.fetchCount('soil'), 'no soil fetch before the scroll').toBe(0);
    expect(this.fetchCount('ph'), 'ph fetches before the scroll').toBe(0);
    expect(this.fetchCount('ec'), 'ec fetches before the scroll').toBe(0);
    return this;
  }

  async expectMountedOnce() {
    for (const role of ['soil_moisture', 'ph', 'ec']) {
      await this.expectChartVisible(role);
    }
    expect(this.fetchCount('soil'), 'one soil fetch on first view').toBe(1);
    expect(this.fetchCount('ph'), 'one ph fetch on first view').toBe(1);
    expect(this.fetchCount('ec'), 'one ec fetch on first view').toBe(1);
    return this;
  }

  async expectNoRefetchOnReentry() {
    expect(this.fetchCount('soil'), 'no re-fetch on re-entry').toBe(1);
    expect(this.fetchCount('ph'), 'no re-fetch on re-entry').toBe(1);
    expect(this.fetchCount('ec'), 'no re-fetch on re-entry').toBe(1);
    return this;
  }

  /** A window switch is one deliberate re-fetch per role — never a
   *  burst. */
  async expectRefetchedOnceThenSettled() {
    await expect.poll(() => this.fetchCount('soil'), 'the switch re-fetches soil').toBe(2);
    await expect.poll(() => this.fetchCount('ph'), 'ph follows the switch once').toBe(2);
    await expect.poll(() => this.fetchCount('ec'), 'ec follows the switch once').toBe(2);
    await this.page.waitForTimeout(400);
    expect(this.fetchCount('soil'), 'no loop after the switch').toBe(2);
    expect(this.fetchCount('ph'), 'no loop after the switch').toBe(2);
    expect(this.fetchCount('ec'), 'no loop after the switch').toBe(2);
    return this;
  }
}
