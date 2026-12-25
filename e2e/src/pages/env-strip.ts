// Page object: the environment strip — the SSE-driven #env-strip
// tiles on the grow page. Owns the tile locators, the strip's layout
// geometry, the dead-binding marks, the RH band footnote, and the
// crafted live stream (SSE interception, threshold pushes, the
// single-connection count, the dead-stream behaviour). Steps tell
// the story in one line.

import { expect, type Locator, type Page } from '@playwright/test';

/** The five tile labels, in strip order. */
/** The strip's five tiles in page order, each with its history role —
 *  the label the tile prints and the role whose sparkline the Grows
 *  card paints under it. */
export const SPARKLINE_TILES: ReadonlyArray<{ label: string; role: string }> = [
  { label: 'Temp', role: 'temperature' },
  { label: 'RH', role: 'humidity' },
  { label: 'VPD', role: 'vpd' },
  { label: 'CO₂', role: 'co2' },
  { label: 'Soil moisture', role: 'soil_moisture' },
];

const TILE_LABELS = SPARKLINE_TILES.map(({ label }) => label);

const round1 = (celsius: number): number => Math.round(celsius * 10) / 10;

/** The crafted-reading scenario's mutable SSE state, keyed by page:
 *  every scenario gets a fresh page, so entries never leak between
 *  scenarios (workers: 1, sequential scenarios). */
interface CraftedStream {
  reading: number;
  humidity: string;
  thresholds: { floor_c: number; ceiling_c: number };
}

const craftedStreams = new WeakMap<Page, CraftedStream>();

/** SSE-request counters, keyed by page — separate from the crafted
 *  stream so scenarios that watch the real endpoint can count too. */
const liveRequestCounts = new WeakMap<Page, { liveRequests: number }>();

export class EnvStrip {
  constructor(private readonly page: Page) {}

  /** The strip carries no charts of its own: its role charts stay
   *  lazy below it. */
  expectNoCharts() {
    return expect(this.root.locator('svg')).toHaveCount(0);
  }

  /** The strip's root element, for visibility checks from outside. */
  stripLocator(): Locator {
    return this.root;
  }

  private get root(): Locator {
    return this.page.locator('#env-strip');
  }

  // --- the tiles ------------------------------------------------------------

  /** One tile by its exact label. Scoped to the strip — the role
   *  charts carry the same labels ("VPD", "RH"). */
  tile(label: string): Locator {
    return this.root.getByText(label, { exact: true });
  }

  /** The live value right after the label. */
  tileValue(label: string): Locator {
    return this.tile(label).locator('xpath=following-sibling::span[1]');
  }

  /** The tile frame carrying the threshold border class. */
  tileFrame(label: string): Locator {
    return this.tile(label).locator('xpath=..');
  }

  /** The dead tile's warning mark: the link right after the label. */
  tileMark(label: string): Locator {
    return this.tile(label).locator('xpath=following-sibling::a[1]');
  }

  /** A dead-binding warning mark anywhere in the strip. */
  get deadMarks(): Locator {
    return this.root.locator('a.dead-mark');
  }

  async expectVisible() {
    // The env strip renders inside the page, above the first chart card.
    await expect(this.root).toBeVisible();
    return this;
  }

  async expectNoDeadMarks() {
    await expect(this.deadMarks).toHaveCount(0);
    return this;
  }

  /** The RH window footnote (`band: 21–46 %`) — the % suffix keeps
   *  it distinct from the VPD band footnote. */
  get bandFootnote(): Locator {
    return this.root.getByText(/band: \d+–\d+ %/);
  }

  async expectBandFootnote() {
    await expect(this.bandFootnote).toBeVisible();
    return this;
  }

  /** A real reading in the unit, next to the marks' slot. Scoped to
   *  the strip — the history chart's axis labels carry the same
   *  "°C" text. */
  async expectReadingInUnit(unit: string) {
    await expect(this.root.getByText(unit)).toBeVisible();
    return this;
  }

  async expectTileValue(label: string, text: string) {
    await expect(this.tileValue(label)).toContainText(text);
    return this;
  }

  async expectTileValueIs(label: string, text: string) {
    await expect(this.tileValue(label)).toHaveText(text);
    return this;
  }

  async expectTileFrame(label: string, className: RegExp) {
    await expect(this.tileFrame(label)).toHaveClass(className);
    return this;
  }

  /** All five tiles show real readings, not dashes. */
  async expectAllTilesShowReadings() {
    for (const label of TILE_LABELS) {
      await expect(this.tile(label)).toBeVisible();
    }
    await this.expectTileValue('Temp', '°C');
    await this.expectTileValue('RH', '%');
    await this.expectTileValue('VPD', 'kPa');
    await this.expectTileValue('CO₂', 'ppm');
    await this.expectTileValue('Soil moisture', '%');
    return this;
  }

  /** Every tile updates within the drift cadence — one poll for all
   *  five (40 s budget: the values refresh at 15 s). */
  async expectValuesMoveOffFirstReading() {
    const initial = await Promise.all(
      TILE_LABELS.map(async (label) => this.tileValue(label).innerText()),
    );
    await expect
      .poll(
        async () => {
          const now = await Promise.all(
            TILE_LABELS.map(async (label) => this.tileValue(label).innerText()),
          );
          return TILE_LABELS.every((_, index) => now[index] !== initial[index]);
        },
        { message: 'every tile value moves off its first reading', timeout: 40_000 },
      )
      .toBe(true);
    return this;
  }

  /** A cut stream keeps the last painted values — no alarm banner
   *  anywhere on the page. */
  async expectNoAlarmBanner() {
    await expect(
      this.page.getByRole('alert'),
      'a cut stream never raises an alarm',
    ).toHaveCount(0);
    await expect(this.page.getByText('unreachable')).toHaveCount(0);
    return this;
  }

  // --- the strip's layout geometry --------------------------------------------

  /** The bounding box of one tile, found by its exact label. */
  private async tileBox(label: string) {
    const box = await this.tile(label).locator('xpath=..').boundingBox();
    expect(box, `tile ${label} rendered`).not.toBeNull();
    return box!;
  }

  /** The bounding box of the strip (the tiles' shared grid parent). */
  private async stripBox() {
    const box = await this.tile(TILE_LABELS[0])
      .locator('xpath=../..')
      .boundingBox();
    expect(box, 'strip container rendered').not.toBeNull();
    return box!;
  }

  /** Asserts nothing spills past the viewport sideways.
   *
   * Settle-tolerant on purpose: after a viewport change the chart's
   * resize handler re-renders asynchronously, so a freshly resized
   * ECharts SVG can still carry its pre-resize width for a frame. The
   * poll only waits for that re-render — a chart that never shrinks
   * still fails (the stale-width bug class this assertion guards). */
  async expectNoHorizontalOverflow() {
    await expect
      .poll(
        async () =>
          this.page.evaluate(
            () =>
              document.documentElement.scrollWidth -
              document.documentElement.clientWidth,
          ),
        { message: 'no horizontal overflow' },
      )
      .toBeLessThanOrEqual(0);
    return this;
  }

  /** Desktop: all five tiles in one row, equally wide, spanning the
   *  strip edge to edge. */
  async expectTilesInOneRow() {
    const strip = await this.stripBox();
    const boxes = await Promise.all(TILE_LABELS.map((label) => this.tileBox(label)));
    const tops = boxes.map((box) => box.y);
    expect(
      Math.max(...tops) - Math.min(...tops),
      'desktop tiles share one row',
    ).toBeLessThanOrEqual(2);
    const widths = boxes.map((box) => box.width);
    expect(
      Math.max(...widths) - Math.min(...widths),
      'desktop tiles stretch equally',
    ).toBeLessThanOrEqual(1);
    expect(Math.abs(strip.x - boxes[0].x), 'strip starts at its first tile')
      .toBeLessThanOrEqual(2);
    const lastRight = boxes[4].x + boxes[4].width;
    expect(
      Math.abs(strip.x + strip.width - lastRight),
      'strip ends at its last tile (full container width)',
    ).toBeLessThanOrEqual(2);
    await this.expectNoHorizontalOverflow();
    return this;
  }

  async expectTilesTwoPerRow() {
    const strip = await this.stripBox();
    const boxes = await Promise.all(TILE_LABELS.map((label) => this.tileBox(label)));
    for (const box of boxes) {
      expect(box.width, 'phone tiles sit two per row').toBeLessThanOrEqual(
        strip.width * 0.6,
      );
    }
    return this;
  }

  async expectTilesFullRow() {
    const strip = await this.stripBox();
    const boxes = await Promise.all(TILE_LABELS.map((label) => this.tileBox(label)));
    for (const box of boxes) {
      expect(
        Math.abs(box.width - strip.width),
        'very narrow tiles take the full row',
      ).toBeLessThanOrEqual(2);
    }
    return this;
  }

  // --- the crafted live stream -------------------------------------------------

  private stream(): CraftedStream {
    const stream = craftedStreams.get(this.page);
    expect(stream, 'the crafted stream was set up first').toBeDefined();
    return stream!;
  }

  /** Replaces the live SSE endpoint with a crafted stream. Its body
   *  reads the mutable scenario state at serve time, so the push
   *  steps mutate what the next reconnect delivers. */
  async streamCraftedReading(thresholds: { floor_c: number; ceiling_c: number }) {
    const stream: CraftedStream = {
      reading: round1(thresholds.ceiling_c - 5),
      humidity: '60',
      thresholds,
    };
    craftedStreams.set(this.page, stream);
    await this.page.route('**/api/live*', (route) =>
      route.fulfill({
        status: 200,
        headers: {
          'content-type': 'text/event-stream',
          'cache-control': 'no-cache',
        },
        body: `retry: 1000\ndata: ${JSON.stringify({
          connected: true,
          entities: {
            'sensor.grow_temperature': {
              entity_id: 'sensor.grow_temperature',
              state: String(stream.reading),
              attributes: {},
            },
            'sensor.grow_humidity': {
              entity_id: 'sensor.grow_humidity',
              state: stream.humidity,
              attributes: {},
            },
          },
        })}\n\n`,
      }),
    );
    return this;
  }

  /** Counts the SSE endpoint's requests from the next navigation on.
   *  Deliberately independent of the crafted stream: the plain-SSO
   *  scenarios (one-connection, dead-stream) watch without crafting. */
  watchLiveRequests() {
    const count = { liveRequests: 0 };
    liveRequestCounts.set(this.page, count);
    this.page.on('request', (req) => {
      if (req.url().includes('/api/live')) count.liveRequests += 1;
    });
    return this;
  }

  /** The tiles ride one SSE connection, not a polling loop: still
   *  one request after another poll interval would have fired. */
  async expectSingleConnection() {
    const count = liveRequestCounts.get(this.page);
    expect(
      count?.liveRequests ?? 0,
      'exactly one request to the SSE endpoint',
    ).toBe(1);
    await this.page.waitForTimeout(1_500);
    expect(
      count?.liveRequests,
      'still one request after another poll interval would have fired',
    ).toBe(1);
    return this;
  }

  /** The stream pushes past the ceiling: the temperature tile must
   *  warn, and only it. */
  pushReadingPastCeiling() {
    const stream = this.stream();
    stream.reading = round1(stream.thresholds.ceiling_c + 10);
    return this;
  }

  /** A saturated room with the temperature back in band: only the
   *  humidity tile warns. */
  pushSaturatedRoom() {
    const stream = this.stream();
    stream.reading = round1(stream.thresholds.ceiling_c - 5);
    stream.humidity = '99';
    return this;
  }

  async expectInBandPainting() {
    await this.expectTileValue('Temp', String(this.stream().reading));
    await this.expectTileFrame('Temp', /border-success/);
    await this.expectTileFrame('RH', /border-success/);
    return this;
  }

  async expectTemperatureWarns() {
    await this.expectTileValue('Temp', String(this.stream().reading));
    await this.expectTileFrame('Temp', /border-warning/);
    return this;
  }

  async expectOnlyHumidityWarns() {
    await this.expectTileValue('RH', '99');
    await this.expectTileFrame('Temp', /border-success/);
    await this.expectTileFrame('RH', /border-warning/);
    return this;
  }

  /** The strip shows a coherent live snapshot: the band footnote and
   *  a real temperature reading. */
  async expectLiveSnapshot() {
    await this.expectBandFootnote();
    await this.expectReadingInUnit('°C');
    return this;
  }

  /** Cuts the stream and waits past the reconnect loop's patience. */
  async severStream() {
    await this.page.route('**/api/live*', (route) => route.abort());
    await this.page.waitForTimeout(4_000);
    return this;
  }
}
