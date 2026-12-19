// (grow page rework): the overview badge shows the current phase
// beside the Day count — one continuous count per grow, never reset
// by a phase transition. The timeline reads the same count.

import { test, expect } from '@playwright/test';
import {
  api,
  armNoReloadGuard,
  createGrow,
  dismissOnboarding,
  expectNoReload,
  uniqueName,
  url,
} from './helpers';

test.beforeAll(async ({ request }) => {
  await dismissOnboarding(request);
});

/** A UTC date `days` before now, `YYYY-MM-DD`. */
function utcDateDaysAgo(days: number): string {
  return new Date(Date.now() - days * 86_400_000).toISOString().slice(0, 10);
}

/** The display names the UI spells phase labels with. */
const DISPLAY: Record<string, string> = {
  germination: 'Germination',
  seedling: 'Seedling',
  vegetative: 'Vegetative',
  flower: 'Flowering',
  drying: 'Drying',
  curing: 'Curing',
};

test('phase badge: shows the Day count', async ({ page, request }) => {
  const name = uniqueName('E2E Phase Day');
  const growId = await createGrow(request, name, {
    started_on: utcDateDaysAgo(5),
  });

  await page.goto(url(`/grows/${growId}`));

  // The badge must show the Day count. The expected numbers come
  // from the forecast API; the mock HA timezone is Europe/Berlin, so
  // its today_day is the truth.
  const forecast = await api<{ today_day: number; phase: string }>(
    request,
    'GET',
    `api/grows/${growId}/forecast`,
  );
  await expect(page.locator('#phase-day')).toHaveText(
    `${DISPLAY[forecast.phase]} · day ${forecast.today_day}`,
  );
});

test('phase badge: a flip moves the label, the Day count stays', async ({
  page,
  request,
}) => {
  // Grow started ten days ago. The Flowering pick is dated three
  // days ago, so its flip lands on grow day 7.
  const name = uniqueName('E2E Phase Day Flip');
  const growId = await createGrow(request, name, {
    started_on: utcDateDaysAgo(10),
  });

  await page.goto(url(`/grows/${growId}`));
  await expect(page.locator('#phase-day')).toBeVisible();

  // Set phase lives in the quick-add dialog now; the card
  // opens with today's date preseeded, which the backdate overwrites.
  const trigger = page.getByRole('button', { name: 'More…', exact: true });
  const dialog = page.getByRole('dialog', { name: 'Add an entry' });
  await trigger.click();
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: 'Set phase', exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(page.locator('#phase-picker')).toBeFocused();

  await page.locator('#phase-picker input[type="date"]').fill(utcDateDaysAgo(3));
  await page.locator('#phase-picker select').selectOption({ label: 'Flowering' });
  await armNoReloadGuard(page);
  await page.locator('#phase-picker button', { hasText: 'Record phase' }).click();
  await expectNoReload(page);

  // The badge updates in place: the label flips to Flowering while
  // the Day count keeps counting from the grow start.
  const forecast = await api<{ today_day: number }>(
    request,
    'GET',
    `api/grows/${growId}/forecast`,
  );
  await expect(page.locator('#phase-day')).toHaveText(
    `Flowering · day ${forecast.today_day}`,
  );

  // The timeline entry reads the same Day count: the flip shows
  // grow day 7, the day it happened.
  await expect(
    page.locator('[data-testid="story-day"] li', { hasText: 'Flip 12/12' }).first(),
  ).toContainText('day 7');
});
