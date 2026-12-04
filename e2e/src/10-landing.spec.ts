// The landing route (ticket 11, D202): '/' is the Grows page — every
// grow's card, the newest first, no single grow's overview — and
// /grows/:id deep links keep rendering the overview.

import { test, expect } from '@playwright/test';
import { createGrow, dismissOnboarding, uniqueName, url } from './helpers';

test.beforeAll(async ({ request }) => {
  await dismissOnboarding(request);
});

test('landing lists every grow, no single overview', async ({ page, request }) => {
  const nameA = uniqueName('E2E Land A');
  await createGrow(request, nameA);
  await page.waitForTimeout(1100);
  const nameB = uniqueName('E2E Land B');
  await createGrow(request, nameB);

  await page.goto(url('/'));
  await expect(page.getByRole('heading', { name: 'Grows', exact: true })).toBeVisible();
  await expect(page.getByRole('link', { name: nameB, exact: true })).toBeVisible();
  await expect(page.getByRole('link', { name: nameA, exact: true })).toBeVisible();
  // No grow's overview is rendered on the landing route.
  await expect(page.locator('#phase-day')).toHaveCount(0);
});

test('grows/:id deep links still render the overview', async ({
  page,
  request,
}) => {
  const nameA = uniqueName('E2E Land Deep');
  const growId = await createGrow(request, nameA);
  await page.goto(url(`/grows/${growId}`));
  await expect(page.locator('#phase-day')).toBeVisible();
  await expect(page.getByText(nameA)).toBeVisible();
});
