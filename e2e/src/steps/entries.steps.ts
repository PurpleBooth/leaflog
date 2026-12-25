// Timeline entry steps: undoable deletes (26) and the log-event
// markers on the history charts (21). The undo bookkeeping, the
// actions/history API truth and the marker lists stay here; row
// locators, the markers toggle, the hover choreography and the
// observations live in the GrowPage and RootZone page objects.

import { createBdd } from 'playwright-bdd';
import { expect } from '@playwright/test';
import {
  api,
  awaitBindingsLive,
  bindRoles,
  logActionHoursAgo,
  markerTicks,
  utcDateDaysAgo,
} from '../helpers';
import { test, seedGrow, type World } from './state';
import { GrowPage } from '../pages/grow-page';
import { RootZone } from '../pages/root-zone';

const { Given, Then, When } = createBdd(test);

/** One logged action as the actions API returns it. */
interface LoggedEntry {
  id: string;
  details: { volume_ml?: number | null };
}

/** Per-scenario undo bookkeeping: the entry ids before the delete
 *  and the volume deleted, so the undo assertions can tell the
 *  restored copy from the original. */
const undoMemory = new WeakMap<
  World['state'],
  { idsBefore: string[]; deletedVolume: number }
>();

/** One role's history markers for a window, as kinds. */
async function fetchMarkers(
  request: World['request'],
  growId: string,
  role: string,
  window: string,
) {
  const history = await api<{ markers: { at: string; kind: string }[] }>(
    request,
    'GET',
    `api/grows/${growId}/history?role=${role}&window=${window}`,
  );
  return history.markers.map((marker) => marker.kind);
}

// --- 26: undoable entry deletes --------------------------------------

Given(
  'a grow with a {int} ml and a {int} ml watering on its timeline',
  async ({ request, state }: World, firstVolume: number, secondVolume: number) => {
    const growId = await seedGrow(request, state, 'grow');
    for (const volume of [firstVolume, secondVolume]) {
      await logActionHoursAgo(request, growId, 'water', 0, { volume_ml: volume });
    }
    // The two seeded waterings are the undo test's baseline: exactly
    // two timeline entries before anything is deleted.
    const ids = (
      await api<LoggedEntry[]>(request, 'GET', `api/grows/${growId}/actions`)
    )?.map((entry) => entry.id);
    expect(ids).toHaveLength(2);
  },
);

When(
  'the grower deletes the {int} ml watering',
  async ({ page, request, state }: World, volume: number) => {
    // Capture the baseline ids now: undo replays the payload under a
    // fresh id, and the fresh-copy assertion tells them apart.
    const idsBefore = (
      await api<LoggedEntry[]>(request, 'GET', `api/grows/${state.lastGrowId}/actions`)
    )?.map((entry) => entry.id);
    undoMemory.set(state, { idsBefore: idsBefore!, deletedVolume: volume });

    await new GrowPage(page).deleteWaterEntry(volume);
  },
);

Then('the undo banner rises', async ({ page }: World) => {
  await new GrowPage(page).expectUndoBannerVisible();
});

Then('the {int} ml watering leaves the timeline', async ({ page }: World, volume: number) => {
  await new GrowPage(page).expectWaterEntryGone(volume);
});

When('the grower undoes the deletion', async ({ page }: World) => {
  await new GrowPage(page).undoDeletion();
});

Then('the banner clears', async ({ page }: World) => {
  await new GrowPage(page).expectUndoBannerGone();
});

Then('the {int} ml watering is back on the timeline', async ({ page }: World, volume: number) => {
  await new GrowPage(page).expectWaterEntryVisible(volume);
});

Then('the restored entry is a fresh copy of the deleted one', async ({ request, state }: World) => {
  const memory = undoMemory.get(state);
  expect(memory, 'the deletion captured its baseline').toBeDefined();
  const after = await api<LoggedEntry[]>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/actions`,
  );
  expect(after?.map((entry) => entry.id)).toHaveLength(2);
  // Same volume, new id — ids are internal, the payload is the point:
  // undo replays the captured payload and the backend mints the id.
  expect(
    after?.some(
      (entry) =>
        entry.details.volume_ml === memory!.deletedVolume &&
        !memory!.idsBefore.includes(entry.id),
    ),
  ).toBe(true);
});

When('the grower lets the undo window lapse', async ({ page }: World) => {
  // Nobody undoes: the banner's 8 s window closes on its own (12 s
  // budget = window plus refresh slack).
  await new GrowPage(page).expectUndoBannerGone(12_000);
});

Then('the {int} ml watering stays deleted', async ({ page }: World, volume: number) => {
  await new GrowPage(page).expectWaterEntryGone(volume);
});

Then('the timeline keeps only the {int} ml watering', async ({ request, state }: World, volume: number) => {
  const after = await api<LoggedEntry[]>(
    request,
    'GET',
    `api/grows/${state.lastGrowId}/actions`,
  );
  expect(after?.map((entry) => entry.details.volume_ml)).toEqual([volume]);
});

// --- 21: log-event markers on the history charts ---------------------

Given('a grow with a handful of logged events', async ({ request, state }: World) => {
  const growId = await seedGrow(request, state, 'grow');
  // Root-zone events for soil_moisture, air events for temperature,
  // one water outside the day window (but inside the week), and a
  // note — never a marker for any role.
  await logActionHoursAgo(request, growId, 'water', 2);
  await logActionHoursAgo(request, growId, 'feed', 3);
  await logActionHoursAgo(request, growId, 'transplant', 5);
  await logActionHoursAgo(request, growId, 'lights', 4);
  await logActionHoursAgo(request, growId, 'phase_change', 6, {
    target_phase: 'vegetative',
  });
  await logActionHoursAgo(request, growId, 'water', 30);
  await logActionHoursAgo(request, growId, 'note', 1);
});

Then(
  "the root zone's markers list its watering trio, oldest first",
  async ({ request, state }: World) => {
    // Root zone sees the watering trio, oldest first; the note and
    // the out-of-window water stay out.
    expect(
      await fetchMarkers(request, state.lastGrowId!, 'soil_moisture', 'day'),
    ).toEqual(['transplant', 'feed', 'water']);
  },
);

Then('the air markers list the phase pick and the lights event', async ({ request, state }: World) => {
  // The air role sees the light transition and the phase pick only —
  // the watering events are not its story.
  expect(
    await fetchMarkers(request, state.lastGrowId!, 'temperature', 'day'),
  ).toEqual(['phase_change', 'lights']);
});

Then('the week window reaches back to the older watering', async ({ request, state }: World) => {
  // The week window reaches back to the 30-hour-old watering.
  expect(
    await fetchMarkers(request, state.lastGrowId!, 'soil_moisture', 'week'),
  ).toEqual(['water', 'transplant', 'feed', 'water']);
});

Then('the light role carries no markers at all', async ({ request, state }: World) => {
  // Roles outside both zones (light carries no markers by design).
  expect(await fetchMarkers(request, state.lastGrowId!, 'light', 'day')).toEqual([]);
});

Given(
  'a grow with live temperature and soil moisture bindings and logged events',
  async ({ request, state }: World) => {
    // The tooltip's Day/Night phase needs a populated light
    // timeline; a grow started today has none until its first
    // lights-on passes, so seed yesterday.
    const growId = await seedGrow(request, state, 'grow', {
      started_on: utcDateDaysAgo(1),
    });
    // Bind the mock-fed temperature role (a live reading makes the
    // action log auto-capture a point the line can draw) and the soil
    // moisture role for the root-zone half. A live reading means the
    // value has landed, not just that the binding reports available.
    const bindings = {
      temperature: 'sensor.grow_temperature',
      soil_moisture: 'sensor.grow_soil_moisture',
    };
    await bindRoles(request, growId, bindings);
    await awaitBindingsLive(request, growId, bindings);

    // A snapshot point plus both zones' events, two hours back — well
    // inside the 24h window and clear of the window's right edge.
    await logActionHoursAgo(request, growId, 'note', 0);
    await logActionHoursAgo(request, growId, 'lights', 2);
    await logActionHoursAgo(request, growId, 'water', 2);
  },
);

When('the grower studies the charts on the 24-hour window', async ({ page, state }: World) => {
  const growPage = new GrowPage(page);
  const rootZone = new RootZone(page);
  await growPage.open(state.lastGrowId!);
  await rootZone.reveal();
  await rootZone.expectChartVisible('temperature');
  await rootZone.expectChartVisible('soil_moisture');

  // The 24h window puts the two-hour-old events at nine tenths of
  // the width, away from the live snapshot cluster at the edge.
  await growPage.switchWindow('24h');
});

Then("each zone's chart ticks its own logged events", async ({ page }: World) => {
  const growPage = new GrowPage(page);
  // Both zones render their own event: one tick each (plus more from
  // nothing else — the note logs no marker).
  await growPage.expectTickVisible('temperature', 'temperature tick');
  await growPage.expectTickVisible('soil_moisture', 'soil tick');
});

When('the grower switches the markers off', async ({ page }: World) => {
  // The section-header switch hides every chart's ticks at once.
  await new GrowPage(page).setMarkers(false);
});

Then("every chart's ticks disappear at once", async ({ page }: World) => {
  const growPage = new GrowPage(page);
  await growPage.expectTicksHidden('temperature', 'ticks hidden');
  // The soil chart's ticks are gone the same instant, not a poll's
  // wait later — one switch drove both charts.
  expect(
    await markerTicks(growPage.historyChart('soil_moisture')),
    'soil ticks hidden too',
  ).toHaveLength(0);
});

When('the grower switches the markers back on and points at the tick', async ({ page }: World) => {
  const growPage = new GrowPage(page);
  await growPage.setMarkers(true);
  await growPage.expectTickVisible('temperature', 'ticks back');
  // The events sit at nine tenths of the width on the 24h window,
  // mid-height of the chart box.
  await growPage.hoverChart('temperature', 0.9, 0.5);
});

Then('the tooltip names the lights event, not a reading', async ({ page }: World) => {
  await new GrowPage(page).expectEventTooltip('temperature');
});
