// Feeding-schedule catalogue steps: how the grower reaches the
// schedule pages, what an empty library looks like, and the
// composite fixture that pairs a grow with a schedule.

import { createBdd } from 'playwright-bdd';
import { createSchedule, seedAction } from '../helpers';
import { test, seedGrow, type World } from './state';
import { ScheduleCatalog } from '../pages/schedule-catalog';

const { Given, Then, When } = createBdd(test);

Given('a grow on a feeding schedule with a watering', async ({ request, state }: World) => {
  const scheduleId = await createSchedule(request, 'Deutscher Düngeplan');
  const growId = await seedGrow(request, state, 'grow', { feed_schedule_id: scheduleId });
  // One manual entry so the timeline has a day group to render.
  await seedAction(request, growId, 'water', new Date().toISOString(), {
    volume_ml: 250,
  });
});

Given('no feeding schedules exist', async ({ page }: World) => {
  // Sibling specs leave schedules in the shared throwaway DB; pin an
  // empty library so the empty state is reachable deterministically.
  await page.route('**/api/schedules', (route) => route.fulfill({ json: [] }));
});

When('the grower opens the Feeding schedules page', async ({ page }: World) => {
  await new ScheduleCatalog(page).open();
});

Then('the new-schedule action stays small', async ({ page }: World) => {
  await new ScheduleCatalog(page).expectCompactNewScheduleAction();
});

Then('the page keeps the shared inset', async ({ page }: World) => {
  await new ScheduleCatalog(page).expectSharedInset();
});

Then('the empty card sits a step below the page top', async ({ page }: World) => {
  await new ScheduleCatalog(page).expectEmptyCardBelowPageTop();
});
