// Page object: the shared page layout. One walk per layout scenario
// visits every page, collects the inset and clearance measurements,
// and the steps read them back from the probe. Scenarios run
// strictly sequentially (workers: 1) and the walk resets the probe,
// so nothing leaks between scenarios.

import { expect, type Page } from '@playwright/test';
import { url } from '../helpers';

/** The page inset the shared template lays out, as computed style
 *  and the nav-to-main gap (DOMRect getters do not survive
 *  `evaluate` serialization, so the walker copies the fields out). */
export async function pageInset(
  page: Page,
): Promise<{ top: number; padding: string; bottom: string }> {
  return page.evaluate(() => {
    const nav = document.querySelector('header nav')!;
    const main = document.querySelector('main')!;
    const style = getComputedStyle(main);
    return {
      top: main.getBoundingClientRect().top - nav.getBoundingClientRect().bottom,
      padding: style.paddingTop,
      bottom: style.paddingBottom,
    };
  });
}

/** The inset the shared template promises. */
export const INSET = { top: 0, padding: '24px', bottom: '48px' };

/** The scenario's fixtures, handed over by the walk step. */
export interface WalkTargets {
  growId: string;
  plantId: string;
  plantName: string;
  scheduleId: string;
  growName: string;
}

export class LayoutProbe {
  private walkedGaps: Awaited<ReturnType<typeof pageInset>>[] = [];
  private headingClearances: number[] = [];
  private actionHeights = { listAction: 0, quickAdd: 0, newSchedule: 0 };
  private cardBreathing = 0;
  private viewportWidth = 1280;

  async useViewport(page: Page, width: number, height: number) {
    this.viewportWidth = width;
    await page.setViewportSize({ width, height });
  }

  /** One walk over every page: insets, heading clearances, and the
   *  action/card boxes the steps read back. */
  async walkAll(page: Page, targets: WalkTargets) {
    this.walkedGaps = [];
    this.headingClearances = [];
    const { growId, plantId, plantName, scheduleId, growName } = targets;
    const routes = [
      { path: '/', heading: 'Grows' },
      { path: `/grows/${growId}`, heading: growName },
      { path: `/grows/${growId}/edit`, heading: 'Edit grow' },
      { path: '/schedules', heading: 'Feeding schedules' },
      { path: '/schedules/new', heading: 'New feeding schedule' },
      { path: `/schedules/${scheduleId}/edit`, heading: 'Edit feeding schedule' },
    ];
    for (const route of routes) {
      await page.goto(url(route.path));
      const heading = page.getByRole('heading', { name: route.heading, exact: true });
      await expect(heading).toBeVisible();
      this.walkedGaps.push(await pageInset(page));
      const headingTop = await heading.evaluate((el) => el.getBoundingClientRect().top);
      const navBottom = await page
        .locator('header nav')
        .evaluate((nav) => nav.getBoundingClientRect().bottom);
      this.headingClearances.push(headingTop - navBottom);
    }

    await page.goto(url(`/plants/${plantId}`));
    await expect(page.getByText(plantName, { exact: true })).toBeVisible();
    this.walkedGaps.push(await pageInset(page));

    await page.goto(url('/'));
    const growAction = page.getByRole('button', { name: 'Start a grow' });
    const growCard = page
      .getByRole('link', { name: growName, exact: true })
      .locator('xpath=ancestor::li');
    await expect(growAction).toBeVisible();
    const growButton = await growAction.boundingBox();
    const growCardBox = await growCard.boundingBox();
    this.actionHeights.listAction = growButton!.height;
    this.cardBreathing = growCardBox!.y - (growButton!.y + growButton!.height);

    await page.goto(url(`/grows/${growId}`));
    const quickAdd = page.getByRole('button', { name: 'More…', exact: true });
    await expect(page.getByRole('group', { name: 'Quick add', exact: true })).toHaveCount(1);
    await expect(quickAdd).toBeVisible();
    this.actionHeights.quickAdd = (await quickAdd.boundingBox())!.height;

    await page.goto(url('/schedules'));
    const scheduleAction = page.getByRole('link', { name: 'New schedule', exact: true });
    await expect(scheduleAction).toBeVisible();
    this.actionHeights.newSchedule = (await scheduleAction.boundingBox())!.height;
  }

  expectSharedInset() {
    for (const gap of this.walkedGaps) {
      expect(gap).toEqual(INSET);
    }
  }

  expectHeadingClearance() {
    for (const clearance of this.headingClearances) {
      expect(clearance).toBeGreaterThanOrEqual(24);
      expect(clearance).toBeLessThanOrEqual(28);
    }
  }

  expectCardBreathingRoom() {
    expect(this.cardBreathing).toBeGreaterThanOrEqual(16);
  }

  /** On wide viewports (≥ 1024px) the quick add and the list action
   *  share one size. */
  expectQuickAddMatchesListAction() {
    expect(this.viewportWidth).toBeGreaterThanOrEqual(1024);
    expect(this.actionHeights.quickAdd).toBe(this.actionHeights.listAction);
  }

  /** On narrow viewports it grows to the touch minimum instead. */
  expectQuickAddTouchTarget() {
    expect(this.viewportWidth).toBeLessThan(1024);
    expect(this.actionHeights.quickAdd).toBeGreaterThanOrEqual(44);
  }

  expectNewScheduleMatchesListAction() {
    expect(this.actionHeights.newSchedule).toBe(this.actionHeights.listAction);
  }
}
