// Chart group steps: the Air / Root zone micro-label grouping, the
// one-crosshair-group hover sync, and the responsive compact
// heights. The tooltip read and the document-order group layout are
// page-object observations (../pages/charts); geometry comes from
// bounding boxes — no duplicated walkers.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import { chartOf, groupsOf } from '../pages/charts';
import { test, type World } from './state';

const { Then, When } = createBdd(test);

/** The UTC timestamp the tooltip shows. */
const stampOf = (text: string): string =>
  text.match(/\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC/)?.[0] ?? 'no-timestamp';

When('the grower rests the pointer on the temperature chart', async ({ page }: World) => {
  await chartOf(page, 'temperature').hoverCenter();
});

Then('one Air and one Root zone label lead the groups', async ({ page }: World) => {
  // Exactly one Air and one Root zone heading, each uppercase in
  // styling only (the source text stays the plain group name).
  const air = page.getByRole('heading', { name: 'Air', exact: true });
  const root = page.getByRole('heading', { name: 'Root zone', exact: true });
  await expect(air).toHaveCount(1);
  await expect(root).toHaveCount(1);
  expect(await air.evaluate((el) => getComputedStyle(el).textTransform)).toBe('uppercase');
  expect(await root.evaluate((el) => getComputedStyle(el).textTransform)).toBe('uppercase');
});

Then("Air's charts sit between the two labels", async ({ page }: World) => {
  // Document order: Air, its charts, Root zone, its charts.
  const sequence = await groupsOf(page).sequence();
  const at = (needle: string) => sequence.indexOf(needle);
  const seq = sequence.join(' | ');
  expect(at('Air'), seq).toBeGreaterThanOrEqual(0);
  expect(at('Air'), seq).toBeLessThan(at('temperature history'));
  expect(at('temperature history'), seq).toBeLessThan(at('humidity history'));
  expect(at('humidity history'), seq).toBeLessThan(at('Root zone'));
  expect(at('Root zone'), seq).toBeLessThan(at('soil_moisture history'));
});

Then('the card titles step beneath their group label', async ({ page }: World) => {
  // The card titles step down to h5 under the h4 group labels, not
  // beside them.
  const sequence = await groupsOf(page).sequence();
  expect(sequence.indexOf('Air')).toBeLessThan(sequence.indexOf('Temperature'));
});

Then('no standalone light chart renders anymore', async ({ page }: World) => {
  // The Light card is gone: its story rides the charts' night
  // shading.
  await chartOf(page, 'light').expectAbsent();
});

Then('the unbound CO₂ chart joins neither group', async ({ page }: World) => {
  // CO₂ stays unbound here: no card at all, in either group.
  await chartOf(page, 'co2').expectAbsent();
});

Then("every chart's tooltip wakes", async ({ page }: World) => {
  // Hovering one chart must wake every chart's own tooltip: the
  // connect group carried the pointer. The humidity and soil
  // moisture charts render beside and under the temperature chart,
  // so all three must be up first.
  for (const role of ['temperature', 'humidity', 'soil_moisture']) {
    await chartOf(page, role).expectVisible();
  }
  for (const role of ['temperature', 'humidity', 'soil_moisture']) {
    await expect.poll(() => chartOf(page, role).tooltipText(), { timeout: 5_000 }).toMatch(/UTC/);
  }
});

Then("each tooltip speaks its role's unit", async ({ page }: World) => {
  const temp = await chartOf(page, 'temperature').tooltipText();
  expect(temp, 'role-scoped tooltip text').toContain('°C');
  expect(await chartOf(page, 'humidity').tooltipText(), 'role-scoped tooltip text').toContain('%');
  expect(await chartOf(page, 'soil_moisture').tooltipText(), 'role-scoped tooltip text').toContain(
    '%',
  );
});

Then('all three tooltips share one timestamp', async ({ page }: World) => {
  const stamps = (
    await Promise.all(
      ['temperature', 'humidity', 'soil_moisture'].map((role) => chartOf(page, role).tooltipText()),
    )
  ).map(stampOf);
  expect(new Set(stamps).size, `timestamps: ${stamps.join(', ')}`).toBe(1);
});

When('the grower rests the pointer on the soil moisture chart', async ({ page }: World) => {
  await chartOf(page, 'soil_moisture').hoverCenter();
});

Then('the air charts follow with the same timestamp', async ({ page }: World) => {
  // Hover a Root zone chart instead: the Air charts follow it too.
  for (const role of ['temperature', 'humidity', 'soil_moisture']) {
    await expect.poll(() => chartOf(page, role).tooltipText(), { timeout: 5_000 }).toMatch(/UTC/);
  }
  const stamps = (
    await Promise.all(
      ['temperature', 'humidity', 'soil_moisture'].map((role) =>
        chartOf(page, role).tooltipText().then(stampOf),
      ),
    )
  ).filter((stamp) => stamp !== 'no-timestamp');
  expect(stamps.length, 'every chart shows a tooltip').toBe(3);
  expect(new Set(stamps).size, `timestamps: ${stamps.join(', ')}`).toBe(1);
});

Then('the charts stand at the compact instrument height', async ({ page }: World) => {
  // Wide screen: the Air group pairs two-up and the charts stand
  // ~176 px tall — the compact instrument-panel height, not the
  // old half-page card.
  const temperature = await chartOf(page, 'temperature').svg.boundingBox();
  const humidity = await chartOf(page, 'humidity').svg.boundingBox();
  expect(temperature, 'wide temperature chart laid out').not.toBeNull();
  expect(humidity, 'wide humidity chart laid out').not.toBeNull();
  expect(temperature!.height, 'desktop height ~176px').toBeGreaterThan(170);
  expect(temperature!.height).toBeLessThan(182);
});

Then('humidity sits beside temperature on the same row', async ({ page }: World) => {
  const temperature = (await chartOf(page, 'temperature').svg.boundingBox())!;
  const humidity = (await chartOf(page, 'humidity').svg.boundingBox())!;
  expect(humidity.x, 'two-up: humidity beside temperature').toBeGreaterThan(temperature.x);
  expect(Math.abs(humidity.y - temperature.y), 'two-up: same row').toBeLessThan(4);
});

When('the window narrows to a phone', async ({ page }: World) => {
  await page.setViewportSize({ width: 375, height: 812 });
  await chartOf(page, 'temperature').expectVisible();
});

Then('the charts keep their compact height', async ({ page }: World) => {
  // Narrow screen: one column, ~144 px tall.
  const temperature = await chartOf(page, 'temperature').svg.boundingBox();
  expect(temperature, 'narrow temperature chart laid out').not.toBeNull();
  expect(temperature!.height, 'mobile height ~144px').toBeGreaterThan(138);
  expect(temperature!.height).toBeLessThan(150);
});

Then('humidity stacks under temperature', async ({ page }: World) => {
  const temperature = (await chartOf(page, 'temperature').svg.boundingBox())!;
  const humidity = (await chartOf(page, 'humidity').svg.boundingBox())!;
  expect(humidity.y, 'one column: humidity under temperature').toBeGreaterThan(temperature.y);
});
