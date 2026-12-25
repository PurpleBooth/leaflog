// Page object: the grow page's feeding section — the fitted plan's
// This-week card (its in-card table scroller, the sticky product
// column, the prototype dose-row metrics) and the numbered mix its
// "Log this feed" shortcut carries into the quick-add form. The
// viewport navigation lives here too: the feeding feature reads the
// section at phone, tablet and desktop widths.

import { expect, type Locator, type Page } from '@playwright/test';
import { url } from '../helpers';

export class FeedPlan {
  constructor(private readonly page: Page) {}

  /** The feeding section's This-week card. */
  weekCard(): Locator {
    return this.page.locator('.card', { hasText: 'This week' }).first();
  }

  /** The fitted table's in-card scroller. */
  tableScroller(): Locator {
    return this.page.locator('div.min-w-0.overflow-x-auto');
  }

  /** Opens the grow page, optionally at an explicit viewport. */
  async open(growId: string, viewport?: { width: number; height: number }) {
    if (viewport) await this.page.setViewportSize(viewport);
    await this.page.goto(url(`/grows/${growId}`));
    return this;
  }

  /** Asserts nothing spills past the viewport sideways.
   *
   * The feeding section's scroll containment is the point here, so
   * this checks the document itself, not any inner wrapper: inner
   * scrollers are expected, page panning is the defect. */
  async expectNoHorizontalOverflow() {
    await expect
      .poll(
        async () =>
          this.page.evaluate(
            () =>
              document.documentElement.scrollWidth -
              document.documentElement.clientWidth,
          ),
        { message: 'no horizontal page overflow' },
      )
      .toBeLessThanOrEqual(0);
    return this;
  }

  /** The fitted table lives in its own in-card scroller: wider than
   *  the card, but the card and the page never widen; scrolling
   *  happens inside the wrapper. */
  async expectTableScrollsWithinCard() {
    await expect(this.weekCard()).toBeVisible();
    const wrapper = this.tableScroller();
    await expect(wrapper).toBeVisible();
    const boxes = await wrapper.evaluate((el) => ({
      client: el.clientWidth,
      scroll: el.scrollWidth,
    }));
    expect(
      boxes.scroll,
      'fitted table is wider than its phone-width card',
    ).toBeGreaterThan(boxes.client);

    await wrapper.evaluate((el) => {
      el.scrollLeft = el.scrollWidth;
    });
    await this.expectNoHorizontalOverflow();
    return this;
  }

  /** The wrapper was scrolled to its far end by the scroll step; the
   *  sticky header must still sit at the card's left edge. */
  async expectStickyProductColumn() {
    const wrapper = this.tableScroller();
    const product = wrapper.locator('th', { hasText: 'Product' }).first();
    const productBox = await product.boundingBox();
    const wrapperBox = await wrapper.boundingBox();
    expect(productBox).not.toBeNull();
    expect(wrapperBox).not.toBeNull();
    expect(
      productBox!.x,
      'sticky product column stays at the left edge',
    ).toBeGreaterThanOrEqual(wrapperBox!.x - 1);
    return this;
  }

  /** The prototype dose rows: 1.5rem column gap and a dashed rule
   *  per product row (computed styles, not class names — the pin is
   *  on the rendered association, not the spelling), each dose kept
   *  on one line with its unit. */
  async expectPrototypeDoseRows() {
    const week = this.weekCard();
    await expect(week).toBeVisible();

    const metrics = await week.locator('ol li').first().evaluate((li) => {
      const style = getComputedStyle(li);
      const list = getComputedStyle(li.parentElement!);
      return {
        rule: style.borderBottomStyle,
        fontSize: parseFloat(style.fontSize),
        columnGap: parseFloat(list.columnGap),
        rowGap: parseFloat(list.rowGap),
      };
    });
    expect(metrics.rule, 'dashed rule per dose row').toBe('dashed');
    expect(metrics.fontSize, 'dose rows render at the prototype size').toBe(14);
    expect(metrics.columnGap, 'prototype 1.5rem column gap').toBe(24);
    expect(metrics.rowGap, 'prototype 0.375rem row gap').toBe(6);

    const dose = week.locator('li span.ml-auto').first();
    await expect(dose).toHaveCSS('white-space', 'nowrap');
    return this;
  }

  /** Multi-column layout: the horizontal space between the first
   *  column's dose cell and the second column's product name must be
   *  the prototype's column gap, not a cramped few pixels. */
  async expectWeekColumnGap() {
    const week = this.weekCard();
    await expect(week).toBeVisible();

    const gap = await week.locator('ol').evaluate((ul) => {
      const columns = [...ul.querySelectorAll('li')].reduce(
        (acc: Array<{ x: number; right: number }>, li) => {
          const box = li.getBoundingClientRect();
          const last = acc[acc.length - 1];
          // One entry per column: a column key is a fresh x.
          if (last === undefined || box.x - last.x > 8) {
            acc.push({ x: box.x, right: box.right });
          }
          return acc;
        },
        [],
      );
      return columns.length >= 2 ? columns[1]!.x - columns[0]!.right : 0;
    });
    expect(
      gap,
      'column gap separates the dose from the next product',
    ).toBeGreaterThanOrEqual(20);
    await this.expectNoHorizontalOverflow();
    return this;
  }

  /** The week card numbers the mix in the schedule's order. */
  async expectNumberedMix(names: string[]) {
    const card = this.weekCard();
    await expect(card).toBeVisible();
    const rows = card.locator('ol li');
    await expect(rows).toHaveCount(names.length);
    for (const [index, name] of names.entries()) {
      await expect(rows.nth(index)).toContainText(name);
    }
    await expect(card.locator('ol li > span[aria-hidden="true"]')).toHaveText(
      names.map((_, index) => String(index + 1)),
    );
    return this;
  }

  /** The card's shortcut into the quick-add form. */
  async logThisFeed() {
    await this.weekCard()
      .getByRole('button', { name: 'Log this feed', exact: true })
      .click();
    return this;
  }
}
