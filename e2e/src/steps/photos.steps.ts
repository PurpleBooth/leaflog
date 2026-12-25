// Photo steps: how photographs join the grow story. The quick-add
// chip choreography goes through QuickAdd, the story's day cards and
// their upload drawer through GrowStory — the 1×1 test PNG stays
// here, it is the feature's prop.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import { createPlant, utcDateDaysAgo, url } from '../helpers';
import { GrowPage } from '../pages/grow-page';
import { GrowStory, type PhotoFile } from '../pages/grow-story';
import { QuickAdd } from '../pages/quick-add';
import { alias, test, seedGrow, type World } from './state';

const { Given, Then, When } = createBdd(test);

// A 1×1 transparent PNG.
const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
  'base64',
);

const PNG_FILE: PhotoFile = {
  name: 'e2e.png',
  mimeType: 'image/png',
  buffer: PNG,
};

/** The seed note that anchors the photo's day card. */
const DAY_NOTE = 'Seed note for photo upload';

const story = (page: World['page']): GrowStory => new GrowStory(page);

Given('a grow with a plant and a seed note two days ago', async ({ request, state }: World) => {
  const noteDate = utcDateDaysAgo(2);
  // Put the photo on the previous seven-day page, before the grow
  // started, so it only shows up after "Load older days".
  const captureDate = utcDateDaysAgo(9);
  const growId = await seedGrow(request, state, 'grow', { started_on: noteDate });
  state.noteDate = noteDate;
  state.captureDate = captureDate;
  state.names.dayPlant = alias(state, 'dayPlant');
  state.plants.dayPhoto = await createPlant(request, growId, state.names.dayPlant);
  const seeded = await request.post(url(`/api/grows/${growId}/actions`), {
    data: {
      plant_ids: [],
      occurred_at: `${noteDate}T12:00:00Z`,
      action_type: 'note',
      details: {},
      notes: DAY_NOTE,
      appearance_tags: [],
    },
  });
  expect(seeded.ok()).toBeTruthy();
});

When('the grower adds a photo from the quick add', async ({ page, state }: World) => {
  await new GrowPage(page).open(state.lastGrowId!);
  // The quick-add input is visible while the per-day upload remains
  // inside a closed details element.
  await new QuickAdd(page).addPhoto(PNG_FILE);
});

Then('the timeline notes the photo', async ({ page }: World) => {
  await new QuickAdd(page).expectLoggedBanner();
});

Then('the story shows the photograph', async ({ page }: World) => {
  await story(page).expectPhotoVisible();
});

Then('the photograph really loaded from the backend', async ({ page }: World) => {
  await story(page).expectPhotoDecoded();
});

Then('the photo survives a reload', async ({ page }: World) => {
  await story(page).expectPhotoSurvivesReload();
});

When("the grower takes a photo from the note's day card", async ({ page, state }: World) => {
  // The day-card upload starts from the grow's story; the feature has
  // no separate navigation beat for this scenario.
  await new GrowPage(page).open(state.lastGrowId!);
  await story(page).addPhotoToDay(DAY_NOTE, PNG_FILE);
});

When('dates the photo nine days back and attributes it to the plant', async ({ page, state }: World) => {
  const storyPage = story(page);
  await storyPage.dateDayPhoto(DAY_NOTE, `${state.captureDate}T03:04`);
  await storyPage.attributeDayPhoto(DAY_NOTE, state.names.dayPlant);
});

When('the grower uploads the photo', async ({ page, state }: World) => {
  await story(page).uploadDayPhoto(DAY_NOTE, state.lastGrowId!);
});

Then('the photo waits beyond the recent days', async ({ page }: World) => {
  await story(page).expectNoPhotos();
});

When('the grower loads the older days', async ({ page }: World) => {
  await story(page).loadOlderDays();
});

Then('the photo appears under its capture date', async ({ page, state }: World) => {
  await story(page).expectPhotoCredited(state.names.dayPlant);
});

Then('the upload landed without logging a timeline action', async ({ request, state }: World) => {
  const older = await request.get(
    url(`/api/grows/${state.lastGrowId}/story?before=${state.noteDate}`),
  );
  expect(older.ok()).toBeTruthy();
  expect((await older.json()).days).toEqual([
    expect.objectContaining({
      date: state.captureDate,
      actions: [],
      photos: [
        expect.objectContaining({
          plant_ids: [state.plants.dayPhoto],
          action_log_id: null,
        }),
      ],
    }),
  ]);
});
