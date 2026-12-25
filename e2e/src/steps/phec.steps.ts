// pH/EC steps. Feed-entry measurements plot as ECharts scatter
// dots — the input series plus the runoff compare series in a
// distinct colour. The dot-fill walker stays local to this domain;
// the chart cards, their hover and their tooltip live on the
// RoleChart page object (../pages/charts). The aria labels the
// hand-rolled SVG carried survive the migration.

import { createBdd } from 'playwright-bdd';
import { expect, type Locator } from '@playwright/test';
import { plotBox, revealRootZone, seedAction, url, utcDateDaysAgo } from '../helpers';
import { chartOf } from '../pages/charts';
import { test, seedGrow, type World } from './state';

const { Given, Then, When } = createBdd(test);

const phChart = (page: World['page']) => chartOf(page, 'ph');
const ecChart = (page: World['page']) => chartOf(page, 'ec');

/** The dot fills on one chart, de-duplicated (input vs runoff). The
 * SVG renderer draws scatter symbols as filled paths; the chart's
 * other paths (grid, axes) carry fill="none", so the non-none fills
 * are the dots. The log-event tick glyphs are narrow 2px rect paths
 * in the muted colour — this domain's feed entry is a root-zone
 * event, so its ticks draw too; shapes at most 4px wide are ticks,
 * not dots, and drop out. The Day/Night strip paints its Night
 * blocks under the plot, 38px above the SVG's bottom edge; shapes
 * starting below that line drop out too. */
async function dotFills(svg: Locator): Promise<string[]> {
  const { bottom } = await plotBox(svg);
  return svg.locator('circle, path').evaluateAll(
    (shapes, bottom) => [
      ...new Set(
        shapes
          .filter(
            (shape) =>
              shape.getBoundingClientRect().width > 4 &&
              shape.getBoundingClientRect().top < bottom,
          )
          .map((shape) => shape.getAttribute('fill') ?? getComputedStyle(shape).fill)
          .filter((fill) => fill && fill !== 'none'),
      ),
    ],
    bottom,
  );
}

/** One feed entry carrying both pairs of measurements. */
async function postFeedEntry(request: World['request'], growId: string): Promise<void> {
  await seedAction(request, growId, 'feed', new Date().toISOString(), {
    input_ph: 6.2,
    runoff_ph: 6.8,
    input_ec_us: 1200,
    runoff_ec_us: 1500,
  });
}

Given(
  'a grow with a feed entry carrying pH and EC measurements',
  async ({ request, state }: World) => {
    // The hover tooltip's phase suffix needs a populated light
    // timeline; a grow started today has none until its first
    // lights-on passes, so seed yesterday.
    const growId = await seedGrow(request, state, 'phec', {
      started_on: utcDateDaysAgo(1),
    });
    await postFeedEntry(request, growId);
  },
);

Given('a grow without any feed entries', async ({ request, state }: World) => {
  await seedGrow(request, state, 'phec-empty');
});

When('the grower looks at the pH chart', async ({ page, state }: World) => {
  // Both charts live in the lazily mounted Root zone grid: reveal it
  // before asserting anything about them.
  await page.goto(url(`/grows/${state.lastGrowId}`));
  await revealRootZone(page);
  await phChart(page).expectVisible();
});

When('the grower looks at the EC chart', async ({ page, state }: World) => {
  await page.goto(url(`/grows/${state.lastGrowId}`));
  await revealRootZone(page);
  await ecChart(page).expectVisible();
});

Then('the pH chart draws input and runoff dots in two colours', async ({ page }: World) => {
  expect(await dotFills(phChart(page).svg), 'ph: two distinct dot colours').toHaveLength(2);
});

Then('the EC chart draws input and runoff dots in two colours', async ({ page }: World) => {
  expect(await dotFills(ecChart(page).svg), 'ec: two distinct dot colours').toHaveLength(2);
});

Then('the pH axis names its dimensionless scale', async ({ page }: World) => {
  // The value axis names the role's unit: pH dimensionless.
  await expect(
    phChart(page).svg.locator('text').filter({ hasText: 'pH' }).first(),
  ).toBeAttached();
});

Then('the EC axis speaks in microsiemens per centimetre', async ({ page }: World) => {
  // The value axis names the role's unit in its canonical µS/cm.
  await expect(
    ecChart(page).svg.locator('text').filter({ hasText: 'µS/cm' }).first(),
  ).toBeAttached();
});

Then('hovering the pH chart names both readings with their time', async ({ page }: World) => {
  const chart = phChart(page);
  await chart.hoverCenter();
  await expect(chart.card.getByText(/UTC — (Day|Night)/)).toBeVisible();
  // Named input and runoff, so the two dot colours are tellable
  // apart.
  await expect(chart.card.getByText(/Input.*6\.2/)).toBeVisible();
  await expect(chart.card.getByText(/Runoff.*6\.8/)).toBeVisible();
});

Then('hovering the EC chart names both readings with their time', async ({ page }: World) => {
  const chart = ecChart(page);
  await chart.hoverCenter();
  // The runoff value renders with its thousands separator and unit.
  await expect(chart.card.getByText(/Input.*1,500 µS\/cm/)).toBeVisible();
});

When('the grower opens its dashboard', async ({ page, state }: World) => {
  await page.goto(url(`/grows/${state.lastGrowId}`));
});

Then('no pH or EC card renders', async ({ page }: World) => {
  // Hidden cards are the unbound state, never a dead binding: no
  // heading and no svg at all. The role-chart card locator is
  // svg-owned and covers the whole card, heading included.
  await expect(phChart(page).card).toHaveCount(0);
  await expect(ecChart(page).card).toHaveCount(0);
  await phChart(page).expectAbsent();
  await ecChart(page).expectAbsent();
});
