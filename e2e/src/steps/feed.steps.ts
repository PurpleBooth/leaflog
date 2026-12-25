// Feed steps: the fitted feed plan (plan table + this-week dose
// list) and the feeding order — editor reordering, the numbered
// this-week card, and the recipe a logged feed carries into the
// timeline. Covers 29-feed-plan and 32-feed-order. The viewport
// reads go through FeedPlan, the editor through ScheduleEditor, the
// log form through QuickAdd; the schedule payloads stay here as
// API seeds.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import { api, uniqueName, utcDateDaysAgo } from '../helpers';
import { FeedPlan } from '../pages/feed-plan';
import { GrowPage } from '../pages/grow-page';
import { QuickAdd } from '../pages/quick-add';
import { ScheduleEditor } from '../pages/schedule-editor';
import { test, seedGrow, type World } from './state';

const { Given, Then, When } = createBdd(test);

// --- The fitted plan (29-feed-plan) -------------------------------

/** The fitted schedule's products: Root Juice and CalMag carry
 *  propagation doses (the multi-row this-week card where a dose can
 *  read as the next product's name), Bio Bloom the flower weeks. */
function fittedSchedulePayload(name: string) {
  return {
    name,
    flower_weeks: 8,
    products: [
      {
        name: 'Root Juice',
        unit: 'ml_per_l',
        group: 'Rooting',
        doses: { propagation: [4000, 4000] },
      },
      {
        name: 'CalMag',
        unit: 'ml_per_l',
        group: 'Feeds',
        doses: {
          propagation: [250, 250],
          veg: [250, 250],
          flower: Array.from({ length: 8 }, () => [250, 250]),
        },
      },
      {
        name: 'Bio Bloom',
        unit: 'ml_per_l',
        group: 'Feeds',
        doses: {
          flower: [[1000, 4000], null, null, null, null, null, null, null],
        },
      },
    ],
  };
}

/** Creates an active photoperiod grow on a fitted schedule.
 *
 * The grow carries `planned_veg_weeks`, so its forecast completes
 * without any phase events and create-time fitting stores the plan
 * from the grow's first day. It starts in the propagation segment
 * (seedling window is 14–21 days), where two products carry a
 * propagation dose — the multi-row this-week card where a dose can
 * read as the next product's name. */
async function createFittedGrow(
  request: World['request'],
  state: World['state'],
): Promise<string> {
  const schedule = await api<{ id: string }>(
    request,
    'POST',
    'api/schedules',
    fittedSchedulePayload(uniqueName('E2E Feed Schedule')),
  );
  state.schedules.fitted = schedule!.id;
  const growId = await seedGrow(request, state, 'feed grow', {
    feed_schedule_id: schedule!.id,
    started_on: utcDateDaysAgo(5),
    photoperiod: 'photoperiod',
    planned_veg_weeks: 3,
  });
  // The plan must exist from creation; no explicit refit call — if
  // the assign-time fit regresses, this spec must fail, not paper
  // over it.
  const plan = await api<{ days: Array<unknown> }>(
    request,
    'GET',
    `api/grows/${growId}/feed/plan`,
  );
  expect(plan.days.length, 'create-time fit stored the plan').toBeGreaterThan(0);
  return growId;
}

Given('a grow on a fitted feed schedule', async ({ request, state }: World) => {
  await createFittedGrow(request, state);
});

When('the grower opens the grow page at desktop width', async ({ page, state }: World) => {
  await new FeedPlan(page).open(state.lastGrowId!);
});

When('the grower opens the grow page at phone width', async ({ page, state }: World) => {
  await new FeedPlan(page).open(state.lastGrowId!, { width: 390, height: 844 });
});

When('the grower opens the grow page at tablet width', async ({ page, state }: World) => {
  await new FeedPlan(page).open(state.lastGrowId!, { width: 1122, height: 900 });
});

Then('the page never pans sideways', async ({ page }: World) => {
  await new FeedPlan(page).expectNoHorizontalOverflow();
});

Then('the plan table scrolls within its card', async ({ page }: World) => {
  await new FeedPlan(page).expectTableScrollsWithinCard();
});

Then("the product column stays pinned at the card's left edge", async ({ page }: World) => {
  await new FeedPlan(page).expectStickyProductColumn();
});

Then('every dose sits on one line beside its product', async ({ page }: World) => {
  await new FeedPlan(page).expectPrototypeDoseRows();
});

Then("the week columns keep the prototype's gap", async ({ page }: World) => {
  await new FeedPlan(page).expectWeekColumnGap();
});

// --- The feeding order (32-feed-order) ----------------------------

/** The editor chart: two products whose dose ranges differ, so the
 *  saved order is visible in the recipe text. */
function orderChartPayload(name: string) {
  return {
    name,
    flower_weeks: 4,
    products: [
      {
        name: 'CalMag',
        unit: 'ml_per_l',
        group: 'Feeds',
        doses: { propagation: [1000, 1000], veg: [1000, 1000] },
      },
      {
        name: 'Bio Bloom',
        unit: 'ml_per_l',
        group: 'Feeds',
        doses: { propagation: [2000, 4000], veg: [2000, 4000] },
      },
    ],
  };
}

Given('a feed schedule with CalMag and Bio Bloom', async ({ request, state }: World) => {
  const schedule = await api<{ id: string }>(
    request,
    'POST',
    'api/schedules',
    orderChartPayload(uniqueName('E2E Order Schedule')),
  );
  state.schedules.order = schedule!.id;
});

When('the grower opens the schedule editor', async ({ page, state }: World) => {
  await new ScheduleEditor(page).open(state.schedules.order);
});

Then('the products sit numbered with CalMag leading', async ({ page }: World) => {
  await new ScheduleEditor(page).expectOrder(['CalMag', 'Bio Bloom']);
});

Then('neither end row can move past its edge', async ({ page }: World) => {
  await new ScheduleEditor(page).expectEdgesLocked('CalMag', 'Bio Bloom');
});

When('the grower moves Bio Bloom to the top', async ({ page }: World) => {
  await new ScheduleEditor(page).move('Bio Bloom', 'up');
});

Then('Bio Bloom leads and CalMag cannot fall further', async ({ page }: World) => {
  const editor = new ScheduleEditor(page);
  await editor.expectOrder(['Bio Bloom', 'CalMag']);
  await editor.expectMoveDisabled('CalMag', 'down');
});

When('the grower moves Bio Bloom back down', async ({ page }: World) => {
  await new ScheduleEditor(page).move('Bio Bloom', 'down');
});

Then('CalMag leads again', async ({ page }: World) => {
  await new ScheduleEditor(page).expectOrder(['CalMag', 'Bio Bloom']);
});

When('the grower moves Bio Bloom back to the top', async ({ page }: World) => {
  await new ScheduleEditor(page).move('Bio Bloom', 'up');
});

When('saves the schedule', async ({ page }: World) => {
  await new ScheduleEditor(page).save();
});

Then('the saved schedule keeps Bio Bloom leading', async ({ request, state }: World) => {
  const stored = await api<{ products: Array<{ name: string }> }>(
    request,
    'GET',
    `api/schedules/${state.schedules.order}`,
  );
  expect(stored.products.map((product) => product.name)).toEqual(['Bio Bloom', 'CalMag']);
});

Given('a grow on the numbered schedule', async ({ request, state }: World) => {
  const schedule = await api<{ id: string }>(
    request,
    'POST',
    'api/schedules',
    orderChartPayload(uniqueName('E2E Numbered Schedule')),
  );
  state.schedules.numbered = schedule!.id;
  await seedGrow(request, state, 'order grow', {
    feed_schedule_id: schedule!.id,
    started_on: utcDateDaysAgo(5),
    photoperiod: 'photoperiod',
    planned_veg_weeks: 3,
  });
});

// "Opening the grow's page" exists twice among sibling step files,
// so this feature uses its own navigation wording.
When("the grower visits the grow's page", async ({ page, state }: World) => {
  await new GrowPage(page).open(state.lastGrowId!);
});

Then('the week card numbers the mix in order', async ({ page }: World) => {
  await new FeedPlan(page).expectNumberedMix(['CalMag', 'Bio Bloom']);
});

When('the grower chooses Log this feed', async ({ page }: World) => {
  await new FeedPlan(page).logThisFeed();
});

Then('the form arrives carrying the numbered recipe', async ({ page }: World) => {
  const quickAdd = new QuickAdd(page);
  await quickAdd.expectFormOpened();
  await quickAdd.expectRecipe('1. CalMag 1 ml/L\n2. Bio Bloom 2–4 ml/L');
});

When('the grower logs 4 ml of it', async ({ page }: World) => {
  await new QuickAdd(page).logForm({ volume: '4' });
});

Then('the timeline entry writes the recipe in full', async ({ page }: World) => {
  // The timeline (not the quick-add chips) shows the logged feed.
  const quickAdd = new QuickAdd(page);
  await expect(quickAdd.timelineEntry('Feed')).toHaveCount(1);
  await quickAdd.expectTimelineEntry('Feed', '1. CalMag 1 ml/L');
  await expect(quickAdd.timelineEntry('Feed')).toContainText('2. Bio Bloom 2–4 ml/L');
});
