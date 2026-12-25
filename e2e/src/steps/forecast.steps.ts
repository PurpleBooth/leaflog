// Forecast steps: the gantt's today-marker geometry (05). The loose
// positional assertions and the no-reload guard live in the
// ForecastGantt page object — the feature speaks of the marker and
// the track it must sit in, not of boxes.

import { createBdd } from 'playwright-bdd';
import { expectNoReload, utcDateDaysAgo } from '../helpers';
import { test, seedGrow, type World } from './state';
import { ForecastGantt } from '../pages/forecast';

const { Given, Then, When } = createBdd(test);

const ganttOf = (page: World['page']) => new ForecastGantt(page);

Given('a grow started about ten days ago', async ({ request, state }: World) => {
  // Early in a roughly 150-day forecast: the buggy geometry (percentage
  // of the full chart width, label gutter included) pins the marker
  // inside the gutter; the fixed geometry puts it at the same fraction
  // of the track width.
  await seedGrow(request, state, 'grow', { started_on: utcDateDaysAgo(10) });
});

When("the grower opens the grow's forecast", async ({ page, state }: World) => {
  await ganttOf(page).open(state.lastGrowId!);
});

Then('the forecast is drawn with a today marker', async ({ page }: World) => {
  await ganttOf(page).expectDrawn();
});

Then('the marker sits past the label gutter, not inside it', async ({ page }: World) => {
  await ganttOf(page).expectMarkerPastLabelGutter();
});

Then('the marker sits inside the track area with the bars', async ({ page }: World) => {
  await ganttOf(page).expectMarkerInsideTrackArea();
});

Then('the forecast never reloads the page', async ({ page }: World) => {
  await expectNoReload(page);
});
