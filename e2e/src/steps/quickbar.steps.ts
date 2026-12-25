// Quick add steps: the bar, its menu and the entry cards it opens —
// including the phase picker card. Bar/menu mechanics (locators,
// keyboard, dock geometry) live in the QuickAdd page object;
// forms.steps.ts owns the taxonomy menu and recents steps these
// scenarios reuse.

import { createBdd } from 'playwright-bdd';
import { seedGrow, test, type World } from './state';
import { QuickAdd } from '../pages/quick-add';
import { GrowPage } from '../pages/grow-page';

const { Given, Then, When } = createBdd(test);

Given('a grow page on a phone', async ({ page, request, state }: World) => {
  const id = await seedGrow(request, state, 'grow');
  await page.setViewportSize({ width: 390, height: 844 });
  const growPage = new GrowPage(page);
  await growPage.open(id);
  await growPage.expectHeading(state.names.grow);
});

Given('an autoflower grow page', async ({ page, request, state }: World) => {
  // The auto path comes from the grow's photoperiod toggle, not a
  // strain record.
  const id = await seedGrow(request, state, 'grow', { photoperiod: 'auto' });
  const growPage = new GrowPage(page);
  await growPage.open(id);
  await growPage.expectHeading(state.names.grow);
});

When(
  'the grower tries each of the four quick actions in turn, each opening its form on its date',
  async ({ page }: World) => {
    await new QuickAdd(page).tryEachQuickAction(['Water', 'Feed', 'Photo', 'Note']);
  },
);

When('the grower taps {word} from the bar', async ({ page }: World, label: string) => {
  await new QuickAdd(page).tapBar(label);
});

When('the grower logs 250 ml at pH 6.2 from the form', async ({ page }: World) => {
  await new QuickAdd(page).logForm({ volume: '250', ph: '6.2' });
});

When('the grower logs it as is', async ({ page }: World) => {
  await new QuickAdd(page).logAsIs();
});

When(
  'the grower returns after a reload and taps Water from the bar',
  async ({ page }: World) => {
    await page.reload();
    await new QuickAdd(page).tapBar('Water');
  },
);

Then('the entry menu shows every action group with its heading', async ({ page }: World) => {
  // The bar's menu groups the taxonomy; the per-action count is
  // grow-state dependent and asserted only by the forms feature.
  await new QuickAdd(page).expectActionGroups();
});

When('the grower closes the menu', async ({ page }: World) => {
  await new QuickAdd(page).closeWithEscape();
});

When('the grower moves to a desktop screen', async ({ page }: World) => {
  await page.setViewportSize({ width: 1280, height: 720 });
});

When('the grower picks Set phase from the menu', async ({ page }: World) => {
  await new QuickAdd(page).pickSetPhase();
});

When(
  'the grower records the {word} phase',
  async ({ page }: World, phase: string) => {
    await new QuickAdd(page).recordPhase(phase);
  },
);

Then(
  'the bar lines up Water, Feed, Photo, Note and More…, each with its icon',
  async ({ page }: World) => {
    await new QuickAdd(page).expectBarButtons(['Water', 'Feed', 'Photo', 'Note', 'More…']);
  },
);

Then('More… promises a dialog, closed for now', async ({ page }: World) => {
  await new QuickAdd(page).expectClosedDialogPromise();
});

Then('the {word} form starts empty', async ({ page }: World, kind: 'watering' | 'feed') => {
  await new QuickAdd(page).expectFormStartsEmpty(kind);
});

Then('the timeline shows exactly one watering', async ({ page }: World) => {
  await new QuickAdd(page).expectWaterings(1, '250');
});

Then('the form resumes the last watering', async ({ page }: World) => {
  await new QuickAdd(page).expectFormResumes(/^250/, /^6[.,]2/);
});

Then('the timeline shows two waterings', async ({ page }: World) => {
  await new QuickAdd(page).expectWaterings(2, '250');
});

Then('the form still starts from 250 ml', async ({ page }: World) => {
  await new QuickAdd(page).expectFormStartsWith(/^250/);
});

Then(
  'the bar spans the screen edge to edge, pinned to the bottom',
  async ({ page }: World) => {
    await new QuickAdd(page).expectFullBleedPinnedBottom();
  },
);

Then('every bar segment is a comfortable touch target', async ({ page }: World) => {
  await new QuickAdd(page).expectComfortableBarSegments();
});

Then('the bar stays pinned while the grower scrolls', async ({ page }: World) => {
  await new QuickAdd(page).expectPinnedWhileScrolling();
});

Then('the note form opens, focused', async ({ page }: World) => {
  await new QuickAdd(page).expectFormOpened();
});

Then('the bar sits at the top of the page', async ({ page }: World) => {
  await new QuickAdd(page).expectBarAtTop();
});

Then('the timeline shows the flip', async ({ page }: World) => {
  // A flowering pick on a photoperiod grow lands on the timeline as
  // the flip it maps to.
  await new QuickAdd(page).expectStoryDay('Flip 12/12');
});

Then('the flip survives a reload', async ({ page }: World) => {
  await new QuickAdd(page).expectStoryDayAfterReload('Flip 12/12');
});

Then('the timeline shows a phase change', async ({ page }: World) => {
  await new QuickAdd(page).expectStoryDay('Phase change');
});

Then('the timeline shows the harvest', async ({ page }: World) => {
  await new QuickAdd(page).expectStoryDay('Harvest');
});
