// Theme harness steps (17): the app must adopt the parent Home Assistant
// palette in both colour schemes and keep a built-in light palette (plus
// no inline override) when it loads on its own. The iframe probing and
// the colour math live in the ThemeHarness page object.

import { createBdd } from 'playwright-bdd';
import { test, type World } from './state';
import {
  ThemeHarness,
  expectBuiltInLightPalette,
  expectNoInlineOverride,
  loadStandaloneApp,
} from '../pages/theme';

const { Then, When } = createBdd(test);

const harnessOf = (page: World['page']) => new ThemeHarness(page);

When('the app runs inside the theme harness', async ({ page }: World) => {
  await harnessOf(page).open();
});

Then("it wears the parent's light palette", async ({ page }: World) => {
  await harnessOf(page).expectParentLightPalette();
});

Then("it follows the parent's colour scheme", async ({ page }: World) => {
  await harnessOf(page).expectFollowsScheme('light');
});

When('the parent flips to its dark theme', async ({ page }: World) => {
  await harnessOf(page).flipToDark();
});

Then("it wears the parent's dark palette", async ({ page }: World) => {
  await harnessOf(page).expectParentDarkPalette();
});

When('the app loads on its own, without a parent theme', async ({ page }: World) => {
  await loadStandaloneApp(page);
});

Then('it wears the built-in light palette', async ({ page }: World) => {
  await expectBuiltInLightPalette(page);
});

Then('adoption leaves no inline override behind', async ({ page }: World) => {
  await expectNoInlineOverride(page);
});
