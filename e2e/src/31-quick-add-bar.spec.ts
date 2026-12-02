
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

  const buttons = bar(page).getByRole('button');
  await expect(buttons).toHaveText(['Water', 'Feed', 'Photo', 'Note', 'More…']);
  for (let i = 0; i < 5; i += 1) {
    await expect(buttons.nth(i).locator('svg')).toHaveCount(1);
  }
  const more = bar(page).getByRole('button', { name: 'More…', exact: true });
  await expect(more).toHaveAttribute('aria-haspopup', 'dialog');
  await expect(more).toHaveAttribute('aria-expanded', 'false');
  await expect(dialog(page)).toBeHidden();

  for (const label of ['Water', 'Feed', 'Photo', 'Note']) {
    await bar(page).getByRole('button', { name: label, exact: true }).click();
    await expect(dialog(page)).toBeHidden();
    await expect(page.locator('#quick-add-form')).toBeFocused();
    await expect(page.locator('#quick-add-form')).toContainText(
      label === 'Photo' ? 'Photo date and time' : 'Date and time',
    );
  }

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
  await page.evaluate(() => window.localStorage.clear());
  await page.reload();

  await bar(page).getByRole('button', { name: 'Water', exact: true }).click();
  await expect(page.getByLabel('Volume (ml)')).toHaveValue('');
  await page.getByLabel('Volume (ml)').fill('250');
  await page.getByLabel('pH in').fill('6.2');
  await armNoReloadGuard(page);
  await page.getByRole('button', { name: 'Log it' }).click();
  await expect(waterEntries(page)).toHaveCount(1);
  await expect(waterEntries(page).first()).toContainText('250');
  await expectNoReload(page);

  await bar(page).getByRole('button', { name: 'Water', exact: true }).click();
  await expect(page.locator('#quick-add-form')).toBeFocused();
  await expect(page.getByLabel('Volume (ml)')).toHaveValue(/^250/);
  await expect(page.getByLabel('pH in')).toHaveValue(/^6[.,]2/);
  await page.getByRole('button', { name: 'Log it' }).click();
  await expect(waterEntries(page)).toHaveCount(2);
  await expect(waterEntries(page).first()).toContainText('250');

  await page.reload();
  await bar(page).getByRole('button', { name: 'Water', exact: true }).click();
  await expect(page.getByLabel('Volume (ml)')).toHaveValue(/^250/);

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

  await expect(bar(page)).toHaveCount(1);
  const box = await bar(page).boundingBox();
  expect(box!.x, 'full-bleed: no side gutter').toBe(0);
  expect(box!.width, 'full-bleed: spans the viewport').toBe(390);
  expect(box!.y + box!.height, 'pinned to the bottom edge').toBeGreaterThanOrEqual(840);

  const buttons = bar(page).getByRole('button');
  await expect(buttons).toHaveText(['Water', 'Feed', 'Photo', 'Note', 'More…']);
  for (let i = 0; i < 5; i += 1) {
    const target = await buttons.nth(i).boundingBox();
    expect(target!.height, `segment ${i} height`).toBeGreaterThanOrEqual(44);
    expect(target!.width, `segment ${i} width`).toBeGreaterThanOrEqual(44);
  }

  await page.evaluate(() => window.scrollTo(0, 400));
  const scrolled = await bar(page).boundingBox();
  expect(scrolled!.y + scrolled!.height, 'still pinned after scrolling').toBeGreaterThanOrEqual(
    840,
  );
  await bar(page).getByRole('button', { name: 'Note', exact: true }).click();
  await expect(dialog(page)).toBeHidden();
  await expect(page.locator('#quick-add-form')).toBeFocused();

  await bar(page).getByRole('button', { name: 'More…', exact: true }).click();
  await expect(dialog(page)).toBeVisible();

  await page.keyboard.press('Escape');
  await page.setViewportSize({ width: 1280, height: 720 });
  await expect(bar(page)).toHaveCount(1);
  const header = await bar(page).boundingBox();
  expect(header!.y, 'header row sits at the top of the page').toBeLessThan(300);
});
