// Page object: the quick add bar, its taxonomy menu and recents, the
// entry and phase-picker cards it opens, and the grow page timeline
// entries the logs land in. Bar/menu mechanics (locators, keyboard,
// dock geometry) live here; steps pass only intent and data.

import { expect, type Locator, type Page } from '@playwright/test';
import { armNoReloadGuard, expectNoReload } from '../helpers';
import { GrowStory } from './grow-story';

/** The menu groups the taxonomy into; the per-action count is
 *  grow-state dependent and asserted only by the forms feature. */
const MENU_GROUPS = [
  'Watering & feeding',
  'Plant care',
  'Environment',
  'Observations',
  'Milestones',
];

export class QuickAdd {
  constructor(private readonly page: Page) {}

  // ── Locators ────────────────────────────────────────────────────

  bar(): Locator {
    return this.page.getByRole('group', { name: 'Quick add', exact: true });
  }

  menu(): Locator {
    return this.page.getByRole('dialog', { name: 'Add an entry' });
  }

  entryForm(): Locator {
    return this.page.locator('#quick-add-form');
  }

  menuActions(): Locator {
    return this.menu().locator('.modal-box').getByRole('button');
  }

  /** The menu's recents group leads, above the taxonomy groups. */
  recents(): Locator {
    return this.menu().locator('.modal-box section').first();
  }

  private more(): Locator {
    return this.bar().getByRole('button', { name: 'More…', exact: true });
  }

  /** Timeline items carry the action type as a strong — this is the
   *  timeline, not the quick-add chips, not the coaching panel. */
  timelineEntry(type: string): Locator {
    return this.page
      .locator('ul.list-none li')
      .filter({ has: this.page.locator(`strong:text-is("${type}")`) });
  }

  storyDayEntry(text: string): Locator {
    return new GrowStory(this.page).entry(text);
  }

  // ── Bar ─────────────────────────────────────────────────────────

  async tapBar(label: string) {
    await this.bar().getByRole('button', { name: label, exact: true }).click();
  }

  async expectBarButtons(labels: string[]) {
    const buttons = this.bar().getByRole('button');
    await expect(buttons).toHaveText(labels);
    for (let i = 0; i < labels.length; i += 1) {
      await expect(buttons.nth(i).locator('svg')).toHaveCount(1);
    }
  }

  /** More… promises a dialog, closed for now. */
  async expectClosedDialogPromise() {
    const more = this.more();
    await expect(more).toHaveAttribute('aria-haspopup', 'dialog');
    await expect(more).toHaveAttribute('aria-expanded', 'false');
    await expect(this.menu()).toBeHidden();
  }

  /** The full open choreography: the trigger advertises the dialog,
   *  carries its icon, and flips aria-expanded while the menu shows. */
  async openMenu() {
    const trigger = this.more();
    await this.expectClosedDialogPromise();
    await expect(trigger.locator('svg')).toHaveCount(1);
    await trigger.click();
    await expect(trigger).toHaveAttribute('aria-expanded', 'true');
    await this.expectMenuVisible();
  }

  async reopenMenu() {
    await this.more().click();
    await this.expectMenuVisible();
  }

  async expectMenuVisible() {
    await expect(this.menu()).toBeVisible();
  }

  async expectMenuHidden() {
    await expect(this.menu()).toBeHidden();
  }

  async closeWithEscape() {
    await this.page.keyboard.press('Escape');
  }

  // ── Menu groups and actions ─────────────────────────────────────

  async expectActionGroups() {
    const dialog = this.menu();
    await expect(dialog).toBeVisible();
    for (const group of MENU_GROUPS) {
      await expect(dialog.getByRole('heading', { name: group })).toBeVisible();
    }
  }

  /** Set phase joined Milestones later; the grouped order is fixed. */
  async expectSeventeenIconActions() {
    const actions = this.menuActions();
    await expect(actions).toHaveCount(17);
    await expect(actions).toHaveText([
      'Water',
      'Feed',
      'Trim',
      'Train',
      'Transplant',
      'Pest/IPM',
      'Lights',
      'Env change',
      'Light change',
      'Measure',
      'Photo',
      'Note',
      'Trichomes',
      'Flip 12/12',
      'Harvest',
      'Dry/cure',
      'Set phase',
    ]);
    for (let i = 0; i < 17; i += 1) {
      await expect(actions.nth(i).locator('svg')).toHaveCount(1);
    }
  }

  /** Tent-first persona: 44px-min. expect.poll: daisyUI's modal-pop
   *  entry animation briefly scales the box below its settled size. */
  async expectComfortableActionTargets() {
    const actions = this.menuActions();
    await expect
      .poll(async () => (await actions.first().boundingBox())?.height ?? 0)
      .toBeGreaterThanOrEqual(44);
  }

  /** showModal focuses the first action; the browser traps Tab inside
   *  the top-layer dialog and Escape returns focus to the trigger. */
  async expectKeyboardChoreography() {
    const trigger = this.more();
    const actions = this.menuActions();

    await expect(actions.first()).toBeFocused();
    await this.page.keyboard.press('Tab');
    await expect(actions.nth(1)).toBeFocused();
    await this.page.keyboard.press('Shift+Tab');
    await expect(actions.first()).toBeFocused();
    await this.page.keyboard.press('Escape');
    await this.expectMenuHidden();
    await expect(trigger).toHaveAttribute('aria-expanded', 'false');
    await expect(trigger).toBeFocused();

    // Keyboard path: Enter on the trigger opens the dialog too.
    await trigger.focus();
    await this.page.keyboard.press('Enter');
    await this.expectMenuVisible();
    await expect(actions.first()).toBeFocused();
    await this.page.keyboard.press('Escape');
    await this.expectMenuHidden();
    await expect(trigger).toBeFocused();
  }

  // ── Entry cards and forms ───────────────────────────────────────

  /** Picking an action closes the dialog with the form card focused,
   *  exactly like the taxonomy path. */
  async pickFromMenu(label: string) {
    await this.menu().getByRole('button', { name: label, exact: true }).click();
    await this.expectFormOpened();
  }

  /** Clicking a recent behaves exactly like its taxonomy chip: same
   *  draft, same close-and-focus, same form. */
  async pickFromRecents(label: string) {
    await this.recents().getByRole('button', { name: label, exact: true }).click();
    await this.expectFormOpened();
  }

  /** The dialog closed and the entry form card holds focus. */
  async expectFormOpened() {
    await this.expectMenuHidden();
    await expect(this.entryForm()).toBeFocused();
  }

  /** Fills the given fields, arms the no-reload guard and logs. */
  async logForm(entry: { volume?: string; ph?: string }) {
    if (entry.volume !== undefined) {
      await this.page.getByLabel('Volume (ml)').fill(entry.volume);
    }
    if (entry.ph !== undefined) {
      await this.page.getByLabel('pH in').fill(entry.ph);
    }
    await this.logAsIs();
  }

  async logAsIs() {
    await armNoReloadGuard(this.page);
    await this.page.getByRole('button', { name: 'Log it' }).click();
    await expectNoReload(this.page);
  }

  /** The Photo chip's path: the bar chip opens the entry form focused
   *  (the dialog stays closed), the file lands in the form's input,
   *  and Log it posts the upload. */
  async addPhoto(file: { name: string; mimeType: string; buffer: Buffer }) {
    await this.tapBar('Photo');
    await this.expectFormOpened();
    await this.entryForm().locator('input[type=file]').setInputFiles(file);
    // The photo save is a plain POST like every other save: guarded
    // against a native submit, not awaited as a response here.
    await this.logAsIs();
  }

  /** The feed recipe a week-card shortcut preloads into the form. */
  async expectRecipe(recipe: string) {
    await expect(this.page.getByLabel('Recipe')).toHaveValue(recipe);
  }

  /** The log's confirmation toast. */
  async expectLoggedBanner() {
    await expect(this.page.getByText('Logged to the timeline below.')).toBeVisible();
  }

  /** The tapped kind's form opened empty: both entry forms carry the
   *  volume field; the feed form is the one with the recipe picker. */
  async expectFormStartsEmpty(kind: 'watering' | 'feed') {
    await expect(this.page.getByLabel('Volume (ml)')).toHaveValue('');
    if (kind === 'feed') {
      await expect(this.page.getByLabel('Recipe')).toBeVisible();
    }
  }

  async expectFormStartsWith(volume: RegExp) {
    await expect(this.page.getByLabel('Volume (ml)')).toHaveValue(volume);
  }

  /** The form resumed the last log: focus, volume, pH. */
  async expectFormResumes(volume: RegExp, ph: RegExp) {
    await expect(this.entryForm()).toBeFocused();
    await expect(this.page.getByLabel('Volume (ml)')).toHaveValue(volume);
    await expect(this.page.getByLabel('pH in')).toHaveValue(ph);
  }

  /** Each of the bar's quick actions opens the entry form, focused,
   *  with its date heading — Photo's card says "Photo date and time". */
  async tryEachQuickAction(labels: string[]) {
    for (const label of labels) {
      await this.tapBar(label);
      await this.expectFormOpened();
      await expect(this.entryForm()).toContainText(
        label === 'Photo' ? 'Photo date and time' : 'Date and time',
      );
    }
  }

  // ── Recents ─────────────────────────────────────────────────────

  async expectNoRecents() {
    await expect(this.recents().getByRole('heading', { name: 'Recent' })).toHaveCount(0);
  }

  /** The recents group leads with its heading, most recent first. */
  async expectRecentsOrder(labels: string[]) {
    await expect(this.recents().getByRole('heading')).toHaveText('Recent');
    await expect(this.recents().getByRole('button')).toHaveText(labels);
  }

  // ── Phase picker ────────────────────────────────────────────────

  async pickSetPhase() {
    const phaseMenu = this.menu();
    await phaseMenu.getByRole('button', { name: 'Set phase', exact: true }).click();
    await expect(phaseMenu).toBeHidden();
    await expect(this.page.locator('#phase-picker')).toBeFocused();
  }

  /** The backdated Set phase path: the picker card opens with
   *  today's date preseeded, which the backdate overwrites. */
  async pickBackdated(date: string, phaseLabel: string) {
    await this.pickSetPhase();
    await this.page.locator('#phase-picker input[type="date"]').fill(date);
    await this.recordPhase(phaseLabel);
  }

  /** The picker card is the same pick/fill/log loop the other actions
   *  use; the pick records the mapped transition event, guarded
   *  against a native submit like every save. */
  async recordPhase(phase: string) {
    await this.page.locator('#phase-picker select').selectOption({ label: phase });
    await armNoReloadGuard(this.page);
    await this.page
      .locator('#phase-picker button', { hasText: 'Record phase' })
      .click();
    await expectNoReload(this.page);
  }

  // ── Dock geometry ───────────────────────────────────────────────

  /** On the 390×844 phone the bar spans the screen edge to edge,
   *  pinned to the bottom edge. */
  async expectFullBleedPinnedBottom() {
    await expect(this.bar()).toHaveCount(1);
    const box = await this.bar().boundingBox();
    expect(box!.x, 'full-bleed: no side gutter').toBe(0);
    expect(box!.width, 'full-bleed: spans the viewport').toBe(390);
    expect(box!.y + box!.height, 'pinned to the bottom edge').toBeGreaterThanOrEqual(840);
  }

  async expectComfortableBarSegments() {
    const buttons = this.bar().getByRole('button');
    for (let i = 0; i < 5; i += 1) {
      const target = await buttons.nth(i).boundingBox();
      expect(target!.height, `segment ${i} height`).toBeGreaterThanOrEqual(44);
      expect(target!.width, `segment ${i} width`).toBeGreaterThanOrEqual(44);
    }
  }

  async expectPinnedWhileScrolling() {
    await this.page.evaluate(() => window.scrollTo(0, 400));
    const scrolled = await this.bar().boundingBox();
    expect(
      scrolled!.y + scrolled!.height,
      'still pinned after scrolling',
    ).toBeGreaterThanOrEqual(840);
  }

  /** On the desktop the header row sits at the top of the page. */
  async expectBarAtTop() {
    await expect(this.bar()).toHaveCount(1);
    const header = await this.bar().boundingBox();
    expect(header!.y, 'header row sits at the top of the page').toBeLessThan(300);
  }

  // ── Timeline ────────────────────────────────────────────────────

  async expectTimelineEntry(type: string, detail: string) {
    await expect(this.timelineEntry(type)).toBeVisible();
    await expect(this.timelineEntry(type)).toContainText(detail);
  }

  async expectTimelineEntryAfterReload(type: string, detail: string) {
    await this.page.reload();
    await expect(this.timelineEntry(type)).toContainText(detail);
  }

  async expectWaterings(count: number, detail: string) {
    await expect(this.timelineEntry('Water')).toHaveCount(count);
    await expect(this.timelineEntry('Water').first()).toContainText(detail);
  }

  async expectStoryDay(text: string) {
    await expect(this.storyDayEntry(text)).toBeVisible();
  }

  async expectStoryDayAfterReload(text: string) {
    await this.page.reload();
    await expect(this.storyDayEntry(text)).toBeVisible();
  }
}
