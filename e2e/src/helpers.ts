// Shared helpers for the Leaflog end-to-end suite.
//
// Everything runs under the simulated HA ingress prefix, exactly like
// `just dev` and production: `url('/schedules')` is
// `/api/hassio_ingress/e2e/schedules`. No test may talk to the bare
// origin — ingress-relative URLs are a non-negotiable, and the whole
// suite exercises them on every navigation and API call.

import { expect, type APIRequestContext, type Locator, type Page } from '@playwright/test';

/** The simulated ingress prefix the e2e stack serves under. */
export const INGRESS_PREFIX =
  process.env.LEAFLOG_E2E_PREFIX ?? '/api/hassio_ingress/e2e';

/** A route or API path under the ingress prefix. */
export function url(path: string): string {
  const suffix = path.startsWith('/') ? path : `/${path}`;
  return `${INGRESS_PREFIX}${suffix}`;
}

let counter = 0;

/** A unique per-run name, so repeated runs can never collide. */
export function uniqueName(prefix: string): string {
  counter += 1;
  return `${prefix} ${Date.now().toString(36)}-${counter}`;
}

// The no-reload regression guard. A native form submit (the bug: a listener
// name the DOM never dispatches, so the browser submits and reloads)
// wipes this marker with the document. Arm it right before clicking a
// submit button; assert it right after the expected UI change and
// before any explicit reload.
const MARKER = '__leaflogE2eAlive';

/** Arms the no-native-submit marker on the current document. */
export async function armNoReloadGuard(page: Page): Promise<void> {
  await page.evaluate(`window.${MARKER} = true`);
}

/** Asserts the marker survived: no native form submission happened. */
export async function expectNoReload(page: Page): Promise<void> {
  expect(await page.evaluate(`window.${MARKER} === true`), {
    message:
      'the page reloaded — the form did a native submit (the native-submit-reload bug class)',
  }).toBe(true);
}

/** One JSON REST call against the backend, under the ingress prefix.
 *  GETs always answer with a body; saves answer 201/204 with an
 *  empty body, so their result is optional. */
export function api<T = unknown>(
  request: APIRequestContext,
  method: 'GET',
  path: string,
): Promise<T>;
export function api<T = unknown>(
  request: APIRequestContext,
  method: 'POST' | 'PUT' | 'DELETE',
  path: string,
  body?: unknown,
): Promise<T | undefined>;
export async function api<T = unknown>(
  request: APIRequestContext,
  method: 'GET' | 'POST' | 'PUT' | 'DELETE',
  path: string,
  body?: unknown,
): Promise<T | undefined> {
  const response = await request.fetch(url(path), {
    method,
    data: body === undefined ? undefined : JSON.stringify(body),
    headers:
      body === undefined ? undefined : { 'content-type': 'application/json' },
  });
  const text = await response.text();
  expect(
    response.ok(),
    `${method} ${path} -> ${response.status()}: ${text}`,
  ).toBeTruthy();
  return text === '' ? undefined : (JSON.parse(text) as T);
}

/** PUTs one grow's Light Cycle: lights-on time plus the phase-keyed
 *  hours-on map. */
export async function putLightCycle(
  request: APIRequestContext,
  growId: string,
  lightsOn: string,
  hoursOn: Record<string, number>,
): Promise<void> {
  await api(request, 'PUT', `api/grows/${growId}/light-cycle`, {
    lights_on: lightsOn,
    hours_on: hoursOn,
  });
}

/** Creates a grow via the API (day one today) and returns its id. */
export async function createGrow(
  request: APIRequestContext,
  name: string,
  overrides: Record<string, unknown> = {},
): Promise<string> {
  const today = new Date().toISOString().slice(0, 10);
  const grow = await api<{ id: string }>(request, 'POST', 'api/grows', {
    name,
    feed_schedule_id: null,
    substrate: 'soil',
    started_on: today,
    status: 'active',
    notes: null,
    ...overrides,
  });
  return grow!.id;
}

/** Creates a feeding schedule via the API and returns its id. */
export async function createSchedule(
  request: APIRequestContext,
  name: string,
): Promise<string> {
  const schedule = await api<{ id: string }>(request, 'POST', 'api/schedules', {
    name,
    flower_weeks: 8,
    products: [
      {
        name: 'Bio Bloom',
        unit: 'ml_per_l',
        group: 'Feeds',
        doses: {
          flower: [{ min: 1000, max: 4000 }, null, null, null, null, null, null, null],
        },
      },
    ],
  });
  return schedule!.id;
}

/** Creates a plant in a grow via the API and returns its id. */
export async function createPlant(
  request: APIRequestContext,
  growId: string,
  name: string,
): Promise<string> {
  const plant = await api<{ id: string }>(
    request,
    'POST',
    `api/grows/${growId}/plants`,
    { name },
  );
  return plant!.id;
}

/** Dismisses the onboarding wizard for this database. */
export async function dismissOnboarding(
  request: APIRequestContext,
): Promise<void> {
  await api(request, 'PUT', 'api/settings', { onboarding_dismissed: true });
}

// --- Seeding: grow actions, sensor bindings, captured readings -------

/** A UTC date `days` before now, YYYY-MM-DD — the format the API's
 *  date fields speak. */
export function utcDateDaysAgo(days: number): string {
  return new Date(Date.now() - days * 86_400_000).toISOString().slice(0, 10);
}

/** Seeds one grow action. `occurredAt` is explicit so fixture dates
 *  never depend on when the suite runs. */
export async function seedAction(
  request: APIRequestContext,
  growId: string,
  actionType: string,
  occurredAt: string,
  details: Record<string, number | string> = {},
  note: string | null = null,
): Promise<void> {
  await api(request, 'POST', `api/grows/${growId}/actions`, {
    plant_ids: [],
    occurred_at: occurredAt,
    action_type: actionType,
    details,
    notes: note,
    appearance_tags: [],
  });
}

/** Binds roles (and optionally reference series) on one grow, then
 *  waits until every binding reports live. The reference variant
 *  feeds the reference-series charts (34-sparklines, 33-chart-ref). */
export async function bindAndAwaitLive(
  request: APIRequestContext,
  growId: string,
  bindings: Record<string, string>,
  references?: Record<string, string>,
): Promise<void> {
  await api(request, 'PUT', `api/grows/${growId}/bindings`, {
    bindings,
    ...(references ? { references } : {}),
  });
  await awaitBindingsLive(request, growId, bindings);
}

/** Seeds one grow action `hoursAgo` before now. */
export async function logActionHoursAgo(
  request: APIRequestContext,
  growId: string,
  actionType: string,
  hoursAgo: number,
  details: Record<string, number | string> = {},
): Promise<void> {
  await seedAction(
    request,
    growId,
    actionType,
    new Date(Date.now() - hoursAgo * 3_600_000).toISOString(),
    details,
  );
}

/** Binds entity ids to roles on one grow. */
export async function bindRoles(
  request: APIRequestContext,
  growId: string,
  bindings: Record<string, string>,
): Promise<void> {
  await api(request, 'PUT', `api/grows/${growId}/bindings`, { bindings });
}

/** Polls until every bound role is present in the env snapshot AND
 *  reports live from the mock entities. Both checks matter: PUTting
 *  bindings resubscribes the bridge on a fresh WS connection, so an
 *  immediate env fetch can legitimately still see bindings dead — or
 *  not yet listed at all, which `every()` alone would wave through. */
export async function awaitBindingsLive(
  request: APIRequestContext,
  growId: string,
  bindings: Record<string, string>,
): Promise<void> {
  await expect
    .poll(async () => {
      const env = await api<{ bindings: Array<{ role: string; available: boolean }> }>(
        request,
        'GET',
        `api/grows/${growId}/env`,
      );
      const byRole = new Map(env!.bindings.map((b) => [b.role, b.available]));
      return Object.keys(bindings).every((role) => byRole.get(role) === true);
    }, { timeout: 10_000 })
    .toBe(true);
}

/** One note log entry: it auto-captures every bound role, so the
 *  charts get in-window points. */
export async function logRoleNote(
  request: APIRequestContext,
  growId: string,
  note: string,
): Promise<void> {
  await seedAction(request, growId, 'note', new Date().toISOString(), {}, note);
}

/** Three log entries a beat apart auto-capture every bound role, so
 *  the charts get in-window points. `gapMs` spaces the readings in
 *  time; 0 skips the waits for scenarios that read only the current
 *  snapshot. */
export async function logCapturedReadings(
  request: APIRequestContext,
  growId: string,
  page?: Page,
  gapMs = 1_200,
): Promise<void> {
  for (const note of ['first', 'second', 'third']) {
    await logRoleNote(request, growId, note);
    if (gapMs > 0 && page) await page.waitForTimeout(gapMs);
  }
}

/** One Target Band segment of a chart history payload. */
export interface BandSegment {
  start: string;
  end: string;
  min: number;
  max: number;
  phase: string;
  light_on: boolean | null;
}

/** One filled, painting path of an ECharts SVG, as a plain viewport
 *  box (DOMRect getters do not survive `evaluate` serialization, so
 *  the walker copies the fields out). `y` and `top` are both kept —
 *  the tick predicate reports `y`, the band predicate `top`. */
interface FilledPathBox {
  x: number;
  y: number;
  top: number;
  width: number;
  height: number;
}

/** The shared walker under the marker-tick, strip-block and
 *  band-region predicates: every filled path of one chart's ECharts
 *  SVG that actually paints. zrender's clip shapes carry a fill but
 *  live inside `<clipPath>` and never paint, so they are excluded. */
export async function filledPaths(svg: Locator): Promise<FilledPathBox[]> {
  return svg.evaluate((root) =>
    Array.from(
      root.querySelectorAll<SVGPathElement>('path[fill]:not([fill="none"])'),
    )
      .filter((path) => !path.closest('clipPath'))
      .map((path) => {
        const box = path.getBoundingClientRect();
        return {
          x: box.x,
          y: box.y,
          top: box.top,
          width: box.width,
          height: box.height,
        };
      }),
  );
}

/** The plot box an ECharts history svg lays out: the SVG minus the
 *  grid insets (chart_option.rs: grid top 36, GRID_BOTTOM_PX 38).
 *  The Day/Night strip paints in its own lane under the axis
 *  (STRIP_HEIGHT_PX 10, STRIP_BOTTOM_PX 24), so the band and marker
 *  predicates measure against the plot's bottom edge and the strip's
 *  against its top; nightBlocks' 8–12 px is STRIP_HEIGHT_PX ± 2. */
async function plotBox(svg: Locator): Promise<{ height: number; bottom: number }> {
  const box = await svg.boundingBox();
  expect(box, 'chart laid out').not.toBeNull();
  return { height: box!.height - 74, bottom: box!.y + box!.height - 38 };
}

export { plotBox };

/** The log-event tick glyphs on one chart's ECharts svg: narrow filled
 *  rect paths, 2px wide and 12px tall, in the
 *  muted gridline colour — geometry, not a new hue. Width at most
 *  4px separates them from scatter dots (8px) and Target Band shading
 *  (viewport-wide); the 8–16px height window keeps grid strokes
 *  (1–2px) out. A tick starts inside the plot and may hang a few
 *  pixels over its bottom edge; the strip's blocks start below it.
 *  Returns viewport boxes so specs can count and locate them. */
export async function markerTicks(
  svg: Locator,
): Promise<{ x: number; y: number; height: number }[]> {
  const [boxes, plot] = await Promise.all([filledPaths(svg), plotBox(svg)]);
  return boxes
    .filter(
      (box) =>
        box.top < plot.bottom &&
        box.width <= 4 &&
        box.height >= 8 &&
        box.height <= 16,
    )
    .map((box) => ({ x: box.x, y: box.y, height: box.height }));
}

/** The Night blocks of one chart's Day/Night strip: filled
 *  paths in the 10 px lane under the time axis — at least 8px and at
 *  most 12px tall, starting at or below the plot's bottom edge. Day
 *  blocks paint nothing, so the strip's blocks are its nights.
 *  Returns viewport boxes so specs can count and locate them. */
export async function nightBlocks(
  svg: Locator,
): Promise<{ x: number; width: number; height: number }[]> {
  const [boxes, plot] = await Promise.all([filledPaths(svg), plotBox(svg)]);
  return boxes
    .filter(
      (box) =>
        box.top >= plot.bottom - 0.5 && box.height >= 8 && box.height <= 12,
    )
    .map((box) => ({ x: box.x, width: box.width, height: box.height }));
}

/** The "Day"/"Night" words a chart's strip prints: the svg
 *  text elements inside the strip's lane — a block wears its word
 *  only when it is wider than the word. */
export async function stripLabels(svg: Locator): Promise<string[]> {
  const lane = await plotBox(svg);
  return svg.evaluate(
    (root, laneBottom) =>
      Array.from(root.querySelectorAll<SVGTextElement>('text'))
        .filter((text) => text.getBoundingClientRect().top >= laneBottom - 0.5)
        .map((text) => text.textContent ?? ''),
    lane.bottom,
  );
}

/** The filled (non-line) paths of one chart's ECharts SVG: the
 *  rendered Target Band regions, as top/height boxes (viewport
 *  coordinates — comparisons only). The Day/Night strip also paints
 *  filled paths, but in its own lane under the plot's bottom edge —
 *  bands sit inside the padded value range and never reach it, so
 *  the strip's blocks are filtered out here and counted by
 *  nightBlocks instead. */
export async function bandRegions(
  svg: Locator,
): Promise<{ top: number; height: number }[]> {
  const [boxes, plot] = await Promise.all([filledPaths(svg), plotBox(svg)]);
  return boxes
    .filter(
      (box) =>
        box.height > 1 &&
        box.height < plot.height * 0.95 &&
        box.top + box.height <= plot.bottom + 0.5,
    )
    .map((box) => ({ top: box.top, height: box.height }));
}

/** Scroll the Root zone group into view so its lazily mounted chart
 *  grid renders: the group waits below the fold for its
 *  first intersection before fetching or drawing anything. The label
 *  is the group's structural scroll target — it always renders. */
export async function revealRootZone(page: Page): Promise<void> {
  // Centered, not just 'into view': at the viewport's bottom edge the
  // lazy Root-zone block below the heading may still sit outside the
  // IntersectionObserver's box, and the charts never mount.
  await page
    .getByRole('heading', { name: 'Root zone', exact: true })
    .evaluate((el) => el.scrollIntoView({ block: 'center' }));
}
