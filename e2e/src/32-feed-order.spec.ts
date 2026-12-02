// Mix order (D168): the schedule editor's rows move up and down, the
// saved chart keeps that order (it is the row position), and the grow's
// This-week card numbers the doses in it — with "Log this feed" handing
// the numbered list to the Feed form as its recipe, so the timeline
// entry records what actually went into the can.

import { expect, test, type Page } from '@playwright/test';
import { api, dismissOnboarding, uniqueName, url } from './helpers';

test.beforeAll(async ({ request }) => {
  await dismissOnboarding(request);
});

/** A UTC date `days` before now, `YYYY-MM-DD`. */
function utcDateDaysAgo(days: number): string {
  return new Date(Date.now() - days * 86_400_000).toISOString().slice(0, 10);
}

/** Two products in chart order: CalMag first, Bio Bloom second. */
function chart(name: string) {
  return {
    name,
    flower_weeks: 4,
    products: [
      {
        name: 'CalMag',
        unit: 'ml_per_l',
        group: 'Feeds',
        doses: { propagation: [1000, 1000], veg: [1000, 1000] },
      },
      {
        name: 'Bio Bloom',
        unit: 'ml_per_l',
        group: 'Feeds',
        doses: { propagation: [2000, 4000], veg: [2000, 4000] },
      },
    ],
  };
}

/** The editor's first column: the row number and the two step buttons. */
function orderColumn(page: Page) {
  return page.locator('tbody tr td:first-child');
}

/** The product names in chart order (the first input of each row's
 * product cell is the name). */
async function productNames(page: Page): Promise<string[]> {
  return page
    .locator('tbody tr td:nth-child(2) > input.input:first-child')
    .evaluateAll((inputs) => inputs.map((input) => (input as HTMLInputElement).value));
}

test('schedule editor: rows move up and down and the saved chart keeps the order', async ({
  page,
  request,
}) => {
  const schedule = await api<{ id: string }>(
    request,
    'POST',
    'api/schedules',
    chart(uniqueName('E2E Order Schedule')),
  );
  await page.goto(url(`/schedules/${schedule!.id}/edit`));
  await expect(page.getByRole('heading', { name: 'Edit feeding schedule' })).toBeVisible();

  // The Order column leads the chart: numbers, then up/down steps per
  // row, named after the product so a screen reader says what moves.
  const numbers = orderColumn(page).locator('span[aria-hidden="true"]');
  await expect(numbers).toHaveText(['1', '2']);
  await expect.poll(() => productNames(page)).toEqual(['CalMag', 'Bio Bloom']);
  await expect(
    page.getByRole('button', { name: 'Move CalMag up', exact: true }),
  ).toBeDisabled();
  await expect(
    page.getByRole('button', { name: 'Move Bio Bloom down', exact: true }),
  ).toBeDisabled();

  // Bio Bloom moves to the front; its number is now 1 and CalMag's is
  // 2 (the numbers are positional, the row carries its doses along).
  await page.getByRole('button', { name: 'Move Bio Bloom up', exact: true }).click();
  await expect(numbers).toHaveText(['1', '2']);
  await expect.poll(() => productNames(page)).toEqual(['Bio Bloom', 'CalMag']);
  await expect(
    page.getByRole('button', { name: 'Move CalMag down', exact: true }),
  ).toBeDisabled();

  // And back down again.
  await page.getByRole('button', { name: 'Move Bio Bloom down', exact: true }).click();
  await expect.poll(() => productNames(page)).toEqual(['CalMag', 'Bio Bloom']);
  await page.getByRole('button', { name: 'Move Bio Bloom up', exact: true }).click();

  // Saving keeps the order: the stored chart lists Bio Bloom first.
  await page.getByRole('button', { name: 'Save schedule', exact: true }).click();
  await expect(page).toHaveURL(/\/schedules$/);
  const stored = await api<{ products: Array<{ name: string }> }>(
    request,
    'GET',
    `api/schedules/${schedule!.id}`,
  );
  expect(stored!.products.map((product) => product.name)).toEqual(['Bio Bloom', 'CalMag']);
});

test('grow: This week numbers the mix order and Log this feed writes it as the recipe', async ({
  page,
  request,
}) => {
  const schedule = await api<{ id: string }>(
    request,
    'POST',
    'api/schedules',
    chart(uniqueName('E2E Numbered Schedule')),
  );
  // Started five days ago: the grow sits in propagation, where both
  // products carry a dose, so This week lists both.
  const grow = await api<{ id: string }>(request, 'POST', 'api/grows', {
    name: uniqueName('E2E Order Grow'),
    feed_schedule_id: schedule!.id,
    substrate: 'soil',
    started_on: utcDateDaysAgo(5),
    status: 'active',
    notes: null,
    photoperiod: 'photoperiod',
    planned_veg_weeks: 3,
  });
  await page.goto(url(`/grows/${grow!.id}`));

  // The card is an ordered list in chart order: a quiet number, then
  // the product, under the "Mix in this order." hint.
  const card = page.locator('.card', { hasText: 'This week' }).first();
  await expect(card).toBeVisible();
  await expect(card.getByText('Mix in this order.')).toBeVisible();
  const rows = card.locator('ol li');
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0)).toContainText('CalMag');
  await expect(rows.nth(1)).toContainText('Bio Bloom');
  await expect(card.locator('ol li > span[aria-hidden="true"]')).toHaveText(['1', '2']);

  // Log this feed opens the Feed form with the numbered doses as the
  // recipe; the entry on the timeline carries them.
  await card.getByRole('button', { name: 'Log this feed', exact: true }).click();
  await expect(page.locator('#quick-add-form')).toBeFocused();
  await expect(page.getByLabel('Recipe')).toHaveValue(
    '1. CalMag 1 ml/L\n2. Bio Bloom 2–4 ml/L',
  );
  await page.getByLabel('Volume (ml)').fill('4');
  await page.getByRole('button', { name: 'Log it' }).click();
  const entry = page
    .locator('ul.list-none li')
    .filter({ has: page.locator('strong:text-is("Feed")') });
  await expect(entry).toHaveCount(1);
  await expect(entry).toContainText('1. CalMag 1 ml/L');
  await expect(entry).toContainText('2. Bio Bloom 2–4 ml/L');
});
