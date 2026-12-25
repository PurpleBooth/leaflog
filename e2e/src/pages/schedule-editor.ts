// Page object: the feeding-schedule editor (/schedules/:id/edit).
// Owns the product table's row order — the numbered rows, the name
// inputs, the move buttons and their edge lock, and the save — so
// the reorder feature reads as story, not selectors.

import { expect, type Locator, type Page } from '@playwright/test';
import { url } from '../helpers';

export class ScheduleEditor {
  constructor(private readonly page: Page) {}

  async open(scheduleId: string) {
    await this.page.goto(url(`/schedules/${scheduleId}/edit`));
    await expect(
      this.page.getByRole('heading', { name: 'Edit feeding schedule' }),
    ).toBeVisible();
    return this;
  }

  /** The editor's product-name inputs, in row order. */
  productNames(): Promise<string[]> {
    return this.page
      .locator('tbody tr td:nth-child(2) > input.input:first-child')
      .evaluateAll((inputs) =>
        inputs.map((input) => (input as HTMLInputElement).value),
      );
  }

  /** The editor's row order numbers. */
  orderNumbers(): Locator {
    return this.page
      .locator('tbody tr td:first-child')
      .locator('span[aria-hidden="true"]');
  }

  /** The rows sit numbered 1..n with the given products in order. */
  async expectOrder(names: string[]) {
    await expect(this.orderNumbers()).toHaveText(
      names.map((_, index) => String(index + 1)),
    );
    await expect.poll(() => this.productNames()).toEqual(names);
    return this;
  }

  private moveButton(name: string, direction: 'up' | 'down'): Locator {
    return this.page.getByRole('button', {
      name: `Move ${name} ${direction}`,
      exact: true,
    });
  }

  async move(name: string, direction: 'up' | 'down') {
    await this.moveButton(name, direction).click();
    return this;
  }

  async expectMoveDisabled(name: string, direction: 'up' | 'down') {
    await expect(this.moveButton(name, direction)).toBeDisabled();
    return this;
  }

  /** The end rows cannot move past their edges. */
  async expectEdgesLocked(leader: string, trailer: string) {
    await this.expectMoveDisabled(leader, 'up');
    await this.expectMoveDisabled(trailer, 'down');
    return this;
  }

  /** Saving returns to the schedules list. */
  async save() {
    await this.page
      .getByRole('button', { name: 'Save schedule', exact: true })
      .click();
    await expect(this.page).toHaveURL(/\/schedules$/);
    return this;
  }
}
