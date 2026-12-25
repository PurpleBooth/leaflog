// Page object: the app shell every page renders under the simulated
// HA ingress — base element, bench-bar nav, wordmark, footer, the
// shared error banner — plus the landing's grow cards and the grow
// page's shared surfaces (phase badge, phase coach, history band).
// Ingress-relative URLs are a non-negotiable; every route here
// exercises the prefix.

import { expect, type Locator, type Page } from '@playwright/test';
import { INGRESS_PREFIX, url } from '../helpers';

export class AppShell {
  constructor(private readonly page: Page) {}

  // ── Ingress ─────────────────────────────────────────────────────

  async expectIngressBase() {
    await expect(this.page.locator('base')).toHaveAttribute(
      'href',
      `${INGRESS_PREFIX}/`,
    );
    expect(await this.page.evaluate('window.__LEAFLOG_BASE__')).toBe(INGRESS_PREFIX);
  }

  /** The SPA actually booted (wasm fetched and mounted under the prefix). */
  async expectBooted() {
    await expect(this.page.getByRole('heading', { name: 'Leaflog' })).toBeVisible();
  }

  mainNav(name = 'Main'): Locator {
    return this.page.getByRole('navigation', { name });
  }

  /** The Grows page is the home route, so its link targets the
   *  prefixed root. */
  async expectGrowsLinkTargetsIngressRoot() {
    await expect(
      this.mainNav().getByRole('link', { name: 'Grows' }),
    ).toHaveAttribute('href', url('/'));
  }

  /** The brand wordmark itself is the home link (nav rework
   *  2026-11-22); it must also carry the ingress prefix. */
  async expectWordmarkLinksHome() {
    await expect(this.page.getByRole('link', { name: 'Leaflog' })).toHaveAttribute(
      'href',
      url('/'),
    );
  }

  async followGrowsLink() {
    await this.mainNav().getByRole('link', { name: 'Grows' }).click();
  }

  async expectGrowsPageOpen() {
    await expect(
      this.page.getByRole('heading', { name: 'Grows', exact: true }),
    ).toBeVisible();
  }

  /** page.url is absolute; the pathname must carry the prefix. */
  async expectAddressInsidePrefix() {
    expect(new URL(this.page.url()).pathname).toContain(url('/'));
  }

  // ── Routes ──────────────────────────────────────────────────────

  async openApp() {
    await this.page.goto(url('/'));
  }

  async openGrows() {
    await this.page.goto(url('/grows'));
  }

  /** A full browser navigation (not an SPA route change); the
   *  backend must serve the SPA shell there. */
  async openGrow(growId: string) {
    await this.page.goto(url(`/grows/${growId}`));
  }

  async openGrowEdit(growId: string) {
    await this.page.goto(url(`/grows/${growId}/edit`));
  }

  /** Opens the grow's page while its story request fails under the
   *  ingress prefix; the grow, plants and actions requests answer
   *  normally. */
  async openGrowWhileStoryFails(growId: string) {
    await this.page.route(url(`api/grows/${growId}/story`), (route) => route.abort());
    await this.openGrow(growId);
  }

  /** Lifting the abort and reloading heals the page: no stale banner. */
  async healStoryAndReload(growId: string) {
    await this.page.unroute(url(`api/grows/${growId}/story`));
    await this.page.reload();
  }

  /** The pinned empty-instance route is lifted; the app serves
   *  through again. */
  async unpinGrows() {
    await this.page.unroute('**/api/grows');
  }

  // ── Shared surfaces ─────────────────────────────────────────────

  async expectGrowHeading(name: string) {
    await expect(
      this.page.getByRole('heading', { name, exact: true }),
    ).toBeVisible();
  }

  /** The shared error banner, not a blank page: the page rendered
   *  from whichever requests answered. */
  async expectErrorBanner() {
    await expect(this.page.locator('p[role="alert"]')).toBeVisible();
  }

  async expectNoErrorBanner() {
    await expect(this.page.locator('p[role="alert"]')).toHaveCount(0);
  }

  // ── Landing ─────────────────────────────────────────────────────

  async expectGrowListed(name: string) {
    await expect(this.page.getByRole('link', { name, exact: true })).toBeVisible();
  }

  /** No grow's overview is rendered on the landing route. */
  async expectNoOverviewLeak() {
    await expect(this.page.locator('#phase-day')).toHaveCount(0);
  }

  /** The overview's phase-day block renders only on a grow's own route. */
  async expectOverviewRendered() {
    await expect(this.page.locator('#phase-day')).toBeVisible();
  }

  async expectTextVisible(text: string) {
    await expect(this.page.getByText(text)).toBeVisible();
  }

  // ── Footer, empty banner, bench bar ─────────────────────────────

  footer(): Locator {
    return this.page.getByRole('contentinfo');
  }

  /** Local, versioned and alive: the local-runs line, a version and
   *  the stack status. */
  async expectFooterAlive(line: RegExp, status: string) {
    const footer = this.footer();
    await expect(footer.getByText(line)).toBeVisible();
    await expect(footer.getByText(/\bv[0-9]/)).toBeVisible();
    await expect(footer.getByText(status)).toBeVisible();
  }

  async expectEmptyInvitation(text: string) {
    await expect(this.page.getByText(text)).toBeVisible();
  }

  /** The bench-bar nav carries the given sections (exact names). */
  async expectNavSections(names: string[], navName = 'Main') {
    for (const name of names) {
      await expect(
        this.mainNav(navName).getByRole('link', { name, exact: true }),
      ).toBeVisible();
    }
  }

  /** None of the removed sections leak back into the bench bar. */
  async expectNavWithout(names: string[], navName = 'Main') {
    for (const name of names) {
      await expect(
        this.mainNav(navName).getByRole('link', { name, exact: true }),
      ).toHaveCount(0);
    }
  }

  // ── Headings, labels, buttons (i18n sweeps) ─────────────────────

  async expectPageHeading(name: string) {
    await expect(
      this.page.getByRole('heading', { name, exact: true }),
    ).toBeVisible();
  }

  async expectNoPageHeading(name: string) {
    await expect(this.page.getByRole('heading', { name, exact: true })).toHaveCount(0);
  }

  /** The page action invites. */
  async expectStartAction(name: string) {
    await expect(this.page.getByRole('button', { name })).toBeVisible();
  }

  async expectLabel(name: string) {
    await expect(this.page.getByLabel(name)).toBeVisible();
  }

  async expectNoLabel(name: string) {
    await expect(this.page.getByLabel(name)).toHaveCount(0);
  }

  async expectButton(name: string) {
    await expect(this.page.getByRole('button', { name })).toBeVisible();
  }

  /** A table column header; tables repeat headers, first wins. */
  async expectColumnHeader(name: string) {
    await expect(this.page.getByRole('columnheader', { name }).first()).toBeVisible();
  }

  // ── History band ────────────────────────────────────────────────

  historyBand(): Locator {
    return this.page.locator('[data-testid="history-summary"]');
  }

  async expectNoHistoryBand() {
    await expect(this.historyBand()).toHaveCount(0);
  }

  /** Scoped to the band, since a table header reuses some of the
   *  same words. */
  async expectBandTexts(texts: string[]) {
    for (const text of texts) {
      await expect(this.historyBand().getByText(text, { exact: true })).toBeVisible();
    }
  }

  // ── Grow cards on a list page ───────────────────────────────────

  /** Scoped to the grow's own card: earlier specs leave grows in the
   *  shared DB. */
  card(name: string): Locator {
    return this.page.getByRole('listitem').filter({ hasText: name });
  }

  async expectCardLink(name: string) {
    await expect(
      this.card(name).getByRole('link', { name, exact: true }),
    ).toBeVisible();
  }

  /** The enriched card renders localized substrate and photoperiod
   *  wording — never the raw wire values. */
  async expectCardStory(name: string, story: { started: RegExp; chips?: string[] }) {
    const card = this.card(name);
    await expect(card.getByText(story.started)).toBeVisible();
    for (const chip of story.chips ?? []) {
      await expect(card.getByText(chip, { exact: true })).toBeVisible();
    }
  }

  async expectCardWithoutRawWire(name: string) {
    const card = this.card(name);
    await expect(card.getByText('soil', { exact: true })).toHaveCount(0);
    await expect(card.getByText('photoperiod', { exact: true })).toHaveCount(0);
  }

  // ── Phase badge and coach ───────────────────────────────────────

  /** Keyed phase badge beside the heading. */
  async expectPhaseBadge(text: RegExp) {
    await expect(this.page.locator('#phase-day')).toHaveText(text);
  }

  coachHeading(heading: RegExp): Locator {
    return this.page.getByRole('heading', { name: heading });
  }

  coachTips(heading: RegExp): Locator {
    return this.coachHeading(heading).locator('..').locator('li');
  }
}
