// Quick-add bar (D167): Water · Feed · Photo · Note are direct taps
// that open the entry form pre-filled with the values logged last
// time, so the loop is tap, adjust, Log it — two taps when the last
// values still hold. "More…" is the only way into the dialog. On a
// phone the bar is a dock pinned to the bottom edge, and the header
// copy steps aside.

import { expect, test, type Page } from '@playwright/test';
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

/** The one visible quick-add group: the header row on desktop, the
 * dock on a phone (the other copy is display:none and out of the
 * accessibility tree). */
function bar(page: Page) {
  return page.getByRole('group', { name: 'Quick add', exact: true });
}

function dialog(page: Page) {
  return page.getByRole('dialog', { name: 'Add an entry' });
}

function waterEntries(page: Page) {
  return page
    .locator('ul.list-none li')
    .filter({ has: page.locator('strong:text-is("Water")') });
}

test('quick add bar: the four direct taps open the form, More… the dialog', async ({
  page,
  request,
}) => {
  const id = await createGrow(request, uniqueName('E2E Bar Grow'));
  await page.goto(url(`/grows/${id}`));

  // Tap order: the everyday four, then the one trigger into the
  // dialog; each button carries exactly one SVG icon.
  const buttons = bar(page).getByRole('button');
  await expect(buttons).toHaveText(['Water', 'Feed', 'Photo', 'Note', 'More…']);
  for (let i = 0; i < 5; i += 1) {
    await expect(buttons.nth(i).locator('svg')).toHaveCount(1);
  }
  const more = bar(page).getByRole('button', { name: 'More…', exact: true });
  await expect(more).toHaveAttribute('aria-haspopup', 'dialog');
  await expect(more).toHaveAttribute('aria-expanded', 'false');
  await expect(dialog(page)).toBeHidden();

  // A direct tap never opens the dialog: the form card takes focus
  // with the Log it button ready.
  for (const label of ['Water', 'Feed', 'Photo', 'Note']) {
    await bar(page).getByRole('button', { name: label, exact: true }).click();
    await expect(dialog(page)).toBeHidden();
    await expect(page.locator('#quick-add-form')).toBeFocused();
    await expect(page.locator('#quick-add-form')).toContainText(
      label === 'Photo' ? 'Photo date and time' : 'Date and time',
    );
  }

  // More… opens the dialog and announces it: the five taxonomy
  // groups are all there (the four taps above also left a recents
  // row, so the button count is not the pin here — 02-forms has it).
  await more.click();
  await expect(more).toHaveAttribute('aria-expanded', 'true');
  await expect(dialog(page)).toBeVisible();
  for (const group of ['Watering & feeding', 'Plant care', 'Environment', 'Observations', 'Milestones']) {
    await expect(dialog(page).getByRole('heading', { name: group })).toBeVisible();
  }
});

test('quick add bar: the second watering starts from the first — tap, Log it', async ({
  page,
  request,
}) => {
  const id = await createGrow(request, uniqueName('E2E Pre-fill Grow'));
  await page.goto(url(`/grows/${id}`));
  // Fresh profile: nothing remembered yet.
  await page.evaluate(() => window.localStorage.clear());
  await page.reload();

  // First time: a blank form, filled by hand.
  await bar(page).getByRole('button', { name: 'Water', exact: true }).click();
  await expect(page.getByLabel('Volume (ml)')).toHaveValue('');
  await page.getByLabel('Volume (ml)').fill('250');
  await page.getByLabel('pH in').fill('6.2');
  await armNoReloadGuard(page);
  await page.getByRole('button', { name: 'Log it' }).click();
  await expect(waterEntries(page)).toHaveCount(1);
  await expect(waterEntries(page).first()).toContainText('250');
  await expectNoReload(page);

  // Second time: the same tap opens the form with the last values,
  // so the second tap is Log it.
  await bar(page).getByRole('button', { name: 'Water', exact: true }).click();
  await expect(page.locator('#quick-add-form')).toBeFocused();
  await expect(page.getByLabel('Volume (ml)')).toHaveValue(/^250/);
  await expect(page.getByLabel('pH in')).toHaveValue(/^6[.,]2/);
  await page.getByRole('button', { name: 'Log it' }).click();
  await expect(waterEntries(page)).toHaveCount(2);
  await expect(waterEntries(page).first()).toContainText('250');

  // Remembered per browser: a reload keeps the pre-fill.
  await page.reload();
  await bar(page).getByRole('button', { name: 'Water', exact: true }).click();
  await expect(page.getByLabel('Volume (ml)')).toHaveValue(/^250/);

  // Each action keeps its own history: Feed is still blank.
  await bar(page).getByRole('button', { name: 'Feed', exact: true }).click();
  await expect(page.getByLabel('Volume (ml)')).toHaveValue('');
});

test('quick add bar: a phone dock pins the four to the bottom edge', async ({
  page,
  request,
}) => {
  const id = await createGrow(request, uniqueName('E2E Dock Grow'));
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(url(`/grows/${id}`));

  // Exactly one bar: the header copy yields to the dock below the lg
  // breakpoint, and the dock is full-bleed and stuck to the bottom.
  await expect(bar(page)).toHaveCount(1);
  const box = await bar(page).boundingBox();
  expect(box!.x, 'full-bleed: no side gutter').toBe(0);
  expect(box!.width, 'full-bleed: spans the viewport').toBe(390);
  expect(box!.y + box!.height, 'pinned to the bottom edge').toBeGreaterThanOrEqual(840);

  // Tent-first: every segment is a 44px-min touch target.
  const buttons = bar(page).getByRole('button');
  await expect(buttons).toHaveText(['Water', 'Feed', 'Photo', 'Note', 'More…']);
  for (let i = 0; i < 5; i += 1) {
    const target = await buttons.nth(i).boundingBox();
    expect(target!.height, `segment ${i} height`).toBeGreaterThanOrEqual(44);
    expect(target!.width, `segment ${i} width`).toBeGreaterThanOrEqual(44);
  }

  // It stays pinned while the page scrolls, and a tap still lands
  // the form — focused, without the dialog.
  await page.evaluate(() => window.scrollTo(0, 400));
  const scrolled = await bar(page).boundingBox();
  expect(scrolled!.y + scrolled!.height, 'still pinned after scrolling').toBeGreaterThanOrEqual(
    840,
  );
  await bar(page).getByRole('button', { name: 'Note', exact: true }).click();
  await expect(dialog(page)).toBeHidden();
  await expect(page.locator('#quick-add-form')).toBeFocused();

  // More… opens the dialog from the dock too.
  await bar(page).getByRole('button', { name: 'More…', exact: true }).click();
  await expect(dialog(page)).toBeVisible();

  // Desktop hands the same group back to the header row.
  await page.keyboard.press('Escape');
  await page.setViewportSize({ width: 1280, height: 720 });
  await expect(bar(page)).toHaveCount(1);
  const header = await bar(page).boundingBox();
  expect(header!.y, 'header row sits at the top of the page').toBeLessThan(300);
});
