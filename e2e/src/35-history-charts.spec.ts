import { expect, test, type Locator, type Page } from '@playwright/test';
import { api, createGrow, dismissOnboarding, nightBlocks, uniqueName, url } from './helpers';

test.beforeAll(async ({ request }) => {
  await dismissOnboarding(request);
});

/** One grow's card on the Grows page, found by its name. */
function card(page: Page, name: string): Locator {
  return page.locator('li', { hasText: name }).first();
}

/** The card's run chart — its sparklines (D202) carry other labels. */
function runChart(card: Locator): Locator {
  return card.locator('svg[role="img"]:not([aria-label$=" sparkline"])');
}

test('the Grows page draws each grow\'s run chart with role chips and a Day/Night strip', async ({
  page,
  request,
}) => {
  const chartedName = uniqueName('E2E History chart');
  const charted = await createGrow(request, chartedName);
  const quietName = uniqueName('E2E History quiet');
  const quiet = await createGrow(request, quietName);
  await api(request, 'PUT', `api/grows/${charted}/bindings`, {
    bindings: { temperature: 'sensor.grow_temperature', humidity: 'sensor.grow_humidity' },
    references: {},
  });
  await api(request, 'PUT', `api/grows/${charted}/light-cycle`, {
    lights_on: '06:00',
    hours_on: { germination: 12, seedling: 12, vegetative: 12, flower: 12 },
  });
  await expect
    .poll(async () => {
      const env = await api<{
        bindings: Array<{ role: string; available: boolean }>;
      }>(request, 'GET', `api/grows/${charted}/env`);
      return env!.bindings.every((binding) => binding.available);
    }, { timeout: 10_000 })
    .toBe(true);
  await page.goto(url('/'));

  const runFetches: string[] = [];
  page.on('request', (request) => {
    const url = request.url();
    if (url.includes(`/grows/${charted}/history?`) && url.includes('window=run')) {
      runFetches.push(url);
    }
  });
  const growCard = card(page, chartedName);
  await growCard.scrollIntoViewIfNeeded();
  const chart = runChart(growCard);
  await expect(chart).toBeVisible();
  const chips = growCard.getByRole('group', { name: 'Role' }).getByRole('button');
  await expect(chips).toHaveText(['Temperature', 'Humidity', 'VPD', 'CO2', 'Soil moisture']);
  await expect(chips.nth(0)).toHaveAttribute('aria-pressed', 'true');
  expect(
    (await nightBlocks(chart)).length,
    'the run chart paints its nights',
  ).toBeGreaterThan(0);
  await chips.nth(1).click();
  await expect(chips.nth(1)).toHaveAttribute('aria-pressed', 'true');
  await expect(chips.nth(0)).toHaveAttribute('aria-pressed', 'false');
  await expect
    .poll(() => runChart(card(page, chartedName)).count())
    .toBe(1);
  await expect
    .poll(() => runFetches.filter((url) => url.includes('role=humidity')).length)
    .toBe(1);
  expect(runFetches.filter((url) => url.includes('role=temperature')).length).toBe(1);

  // A grow without bound sensors draws no chart and no chips.
  const quietCard = card(page, quietName);
  await quietCard.scrollIntoViewIfNeeded();
  await expect(quietCard).toBeVisible();
  await expect(runChart(quietCard)).toHaveCount(0);
  await expect(quietCard.getByRole('group', { name: 'Role' })).toHaveCount(0);
});
