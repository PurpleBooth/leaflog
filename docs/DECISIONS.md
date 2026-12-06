# Leaflog Decision Log

One-off choices, in reverse-chronological order. Every `#[allow]` exception
to the mandatory lint policy (see AGENTS.md / SPEC.md §10) must be logged
here. Date format: YYYY-MM-DD.

## 2026-12-06 — leaflog-core gains property tests and a mutation-testing campaign (D205, D206)

### D205: leaflog-core gains proptest-driven property tests in per-module integration-test files, on a fixed seed, with failure persistence off
- Why: the core engines are pure functions over wide numeric domains —
  photoperiod arithmetic, VPD, dose parsing, unit conversion — and the
  existing example-based tests pin the corners; only generated inputs
  sweep the space between them. Property tests earn their keep where a
  contract is truly quantified (round-trips, ordering, clamping,
  non-negativity), so each property is written against a documented
  invariant, not a reimplementation of the code under test.
- What goes: `proptest = "1"` under `[workspace.dependencies]`, taken
  as `proptest.workspace = true` from leaflog-core's
  `[dev-dependencies]` only — dev-dependencies of a dependency crate
  never enter the frontend's WASM build, so the crate stays
  WASM-clean. The tests live in `crates/leaflog-core/tests/`, one
  file per module group, following the backend's integration-test
  pattern (a `//!` doc comment, no crate-root lint block — the source
  roots keep the mandated one). A shared `common` module holds the
  deterministic `ProptestConfig`: fixed `rng_seed`, default case
  count (256), and `failure_persistence` disabled so runs never write
  `proptest-regressions` files into the repo — a failing seed is
  still printed in the failing test's message.
- What stays: example-based unit tests stay the authority for
  documented values and formats; properties assert contracts
  (invariants, round-trips, monotonicity), never mirror
  implementations, and no existing test is weakened.

### D206: mutation testing runs cargo-mutants over leaflog-core only, time-boxed, with results kept out of the tree
- Why: leaflog-core is the pure-logic crate where every mutant runs
  the 0.02 s core suite; the backend and frontend suites take seconds
  to minutes per mutant and would blow any time box. The campaign is
  a test-strengthening tool, not a gate: it runs on demand, so its
  results stay out of the repo.
- What goes: `cargo mutants -p leaflog-core -j 4 -t 120` (parallelism
  for the host's ~14 GiB RAM, a per-mutant timeout against hangs),
  output to a directory outside the tree — `mutants.out` is not
  in `.gitignore` and must never be committed. Survivors are
  triaged into real test gaps (tests written to kill them) and
  equivalent/unobservable mutants (named in the commit body and
  skipped). Runs re-measure the modules whose tests were improved.
- What stays: CI (`just ci`) gains nothing — mutation testing stays
  a local, occasional campaign.

## 2026-12-04 — the grow cards lose the whole-run chart; the sparklines stay (D204)

### D204: the Grows page's grow cards carry no run chart any more — the running grows' day sparklines are the card's whole charts; the `bare` HistoryChart variant, the role-chip group and the `run_chart_roles` catalog keys go with it, and the API's `window=run` stays
- Why: on a card the run chart was the largest element and the least
  read — a 144 px picture with an axis, a Day/Night strip and five role
  chips under it, once per grow on a list with one card per grow; the
  card's job is the grow's name, its facts and "Start next run", and the
  sparklines already say how the day went. The chart also carried the
  layout's two defects: a 20 rem reserve against a shorter chart (a
  blank band of about 120 px above every button), and a grid cell whose
  ECharts root pinned its width, so the page could not narrow after a
  chart had drawn.
- What goes: `history::RunChart`, `RunChartCard`, `RunRoleChips` and
  `RUN_CHART_ROLES` (the sparkline roles move to
  `grows::SPARKLINE_ROLES`, private to the page), `HistoryChart`'s
  `bare` prop (the card was its only caller), the
  `history.run_chart_roles` catalog keys (EN/DE), the component test
  `history_grow_card_carries_the_run_chart_with_role_chips` and the
  e2e `35-history-charts.spec.ts`. A negative component test and a
  negative e2e assertion pin the absence.
- What stays: the backend's `history?window=run` endpoint and
  `ChartWindow::Run` in core — a tested API surface (D200), requested
  by no chart now; deleting it is a separate decision.
- Sparkline row reserve: `mt-3 min-h-[3.5rem]`, the mounted row exactly
  (the 12 px top margin, a 16 px caption line, the 40 px picture), so
  the lazy mount swaps a blank for the picture without moving anything
  under it; the old 2.5 rem reserve was 28 px short and every running
  card jumped on mount. The `mt-3` sits on the reserve and on the grid
  both, so the margin exists before and after the mount.
- The reserve leaves with the mount (`LazyCharts` releases its
  class once the children are in, which the sparkline row opts into
  with `release_reserve` — the Environment section's chart grid
  keeps its reserve, since its charts render nothing until their
  fetches answer), and each `Sparkline` holds a blank 3.5 rem tile
  only while its own day-history request is in flight; an empty or a
  failed answer renders nothing at all, caption included. A running
  grow with nothing bound therefore drops its row once the five requests
  answer, instead of keeping a blank band, while a bound grow's row
  never changes height between the reserve, the mount and the picture.
- Sparkline root `min-w-0`: a grid cell's automatic minimum is its
  content's, and ECharts writes the picture's last width onto its own
  root, so a card that had drawn a sparkline could not shrink when the
  viewport narrowed — the resize handler re-measured the still-wide
  cell. With `min-width: 0` the cell follows the track and the handler
  re-measures the real width.
- Accuracy facts flow: `FactGrid`'s `single` prop and `.facts--single`
  (one full-width column for the "nothing logged yet" card) become
  `wrap` and `.facts--wrap`, a wrapping flex row. With the run chart
  gone, a card's one or two accuracy facts sat in 10 rem grid gutters
  — "Tag 35 (geplant 51, -16)" wrapped inside its gutter while the
  rest of a 1112 px card sat empty; as flex items they take their own
  width and wrap only at the card edge. `.facts` itself is unchanged
  for the grow page's many-fact grids.
- Allow: none new.
- Pinned by: `history_tests.rs`
  `history_grow_card_carries_no_run_chart`, `sparkline_tests.rs`
  `a_sparkline_holds_its_tile_while_its_history_is_in_flight`,
  `shared_components_tests.rs`
  `fact_grid_wrap_flows_sentence_facts_at_their_own_width`, e2e
  `34-sparklines.spec.ts`.

## 2026-12-04 — one retry with a one-second pause for transient GET failures, on both sides of the API (D203)

### D203: a page GET retries once, after a second, when the first attempt stalls or fails transiently (status 0, or the proxy's 502/503/504) and the backend's Supervisor GETs get the same single retry; `HaError::Unreachable` answers 503 instead of 400; writes, `notify`, the socket and the background loops keep their policies
- What already held, and stays: the socket reconnects forever with a
  backoff of 1 s doubling to a 60 s cap, reset after a connection that
  authenticated, and resubscribes without backoff on a binding change
  (D186); a 30 s heartbeat drops a socket silent for 2.5 intervals; the
  config fetch runs on every reconnect and every 60 s and keeps the last
  values on failure; the minute evaluator, the weekly retention pass and
  the light auto-log log a failure and carry on (a lagged reader skips
  the overflow); the database is one connection on WAL behind a mutex, so
  no write ever contends; the live stream keeps the browser's native
  `EventSource` reconnect beside a 15 s keep-alive; the story's history
  fetch has a 4 s budget and draws an empty gap on failure; mutations
  never retry (D180).
- The page GET (`loader::get`, so `side_get` too): two attempts, each
  raced against the 10 s deadline, a 1 s pause between them; the retry
  goes to an attempt that stalled — the D180 rule — or failed
  transiently: the request never completed (status 0: the backend
  restarting behind the ingress proxy, a dropped connection) or the proxy
  answered gateway-class (502/503/504; the backend's "Home Assistant
  unreachable" is a 503). Any other status is the backend's own answer
  and is final on the spot; the second attempt's outcome stands.
- The Supervisor GETs (`HaBridge::get_with_retry`, used by
  `list_entities` and `history_between`): the same shape — two
  attempts, 1 s apart — for a transport failure or a 502/503/504 from the
  proxy while Core restarts behind it (`HaError::is_transient`).
  `notify` is a POST and never retries: a second delivery would
  duplicate the notification. The config refresh keeps its own cadence.
- Status class: `ApiError::ServiceUnavailable` (503, wrappers "Home
  Assistant is unreachable: …" / "Home Assistant ist nicht erreichbar:
  …") replaces the 400 that `supervisor unreachable` used to answer
  with — a 400 says the request was wrong — and covers a gateway-class
  Supervisor status too. The frontend's retry keys on that class.
- Why one retry and one second: it absorbs a blip (a reset connection, a
  502 during a proxy worker swap, the add-on's own restart seen through
  ingress); it does not wait out a Home Assistant restart — the socket's
  backoff, the 60 s config cadence and the page's Retry own that. No
  jitter: one client, one add-on.
- The cost, accepted: with the Supervisor down outright every REST GET
  answers a second later (the chart endpoint's up-to-three history calls
  run side by side, so it is one pause too) on paths that are degraded
  already — charts from snapshots, the picker's banner — and the tests
  pointed at a dead port wait those seconds too. A Supervisor that hangs
  instead of refusing doubles a backend GET's worst case to about 61 s
  (the 30 s client timeout twice plus the pause); the story keeps its
  4 s budget around each call, and the page's own deadline (10 s per
  attempt) ends the wait in the browser long before.
- Allow: none new.
- Pinned by: `loader.rs` `timeout_retry_tests` (six native tests,
  including the pause count and the final-answer rule),
  `tests/ha.rs` `rest_gets_retry_once_after_a_transient_failure`, the
  `catalog.rs` wrapper tests.

## 2026-12-03 — the Grows page absorbs the History page, becomes the landing, and carries the running grows' sparklines (D202)

### D202: `/` is the Grows page — every grow's card with the history report on it (the D133 band and aggregates, the D200 run charts), named Verlauf in German — and the running grows' cards carry the D199 sparklines while the grow overview's tiles lose them
- The `History` route, nav link and page component are gone, and so is
  `/grows`. `GrowsPage`'s load is the grow list (`GET api/grows`, D180) and the
  history report rides beside it through `Loader::side_get` (D193): one banner,
  one loading line and the in-place Retry cover both — the effect that issues
  the report is keyed on the loader's revision, and `refresh` bumps the revision
  before it loads, so every cycle re-issues the pair and a superseded answer
  is dropped either way. A failed report raises the banner while the cards still
  render (the band and the aggregates wait for the report rather than show
  zeros); a failed list keeps its cards. Creating a grow or starting the next
  run refreshes both. The page reads: the header with "Start grow", the
  summary band, one card per grow (status, strain, photoperiod, substrate,
  started line, the sparklines, the accuracy facts, the run chart, "Start next
  run"), the three yield aggregates. The band and the aggregates hide while there are no grows —
  the zero-grows page stays the wizard and the empty line (D139) — so
  `history.predicted_heading` and `history.empty` are deleted.
- A card takes its name from the grow list and its accuracy from the report by
  id; `GrowAccuracy` no longer carries `name` or `strain` — on the wire too
  (`GET api/history` rows are `{grow_id, boundaries}`; the list has both).
- The sparklines (D199) move off the grow overview's environment tiles onto the
  cards of **running** grows (`GrowStatus::Active`), one per charted Role
  (`history::RUN_CHART_ROLES`), captioned with the tile's own label; mounted
  per card through `LazyCharts` (D200's lazy mount, a 2.5rem reserve) so the
  landing's first paint skips the five day-history requests of every card
  below the fold; the sixty-second per-(grow, role) cache stays. A card whose
  day history is empty or fails shows nothing. The grow page's tiles are values again; its
  charts stay the lazy role charts.
- German: the combined page is **Verlauf** (`nav.grows`, `page.grows_heading`)
  — the user's own name for it; English keeps **Grows**.
- Supersedes D147's landing clause ("`/` remains the landing: the newest active
  grow's dashboard" — `Landing` and `pick_landing_grow` are deleted) and moves
  D133's page; D200's cards and D199's sparklines keep their shape.
- Allow: none new.
- Pinned by `leaflog-frontend` `component_tests::grows_tests` (the three page
  states answer `/api/history` too),
  `component_tests::history_tests::grows_page_without_grows_hides_the_history`,
  `grows_page_report_with_data`, `grows_page_next_run_posts`,
  `grows_page_history_error_keeps_the_cards_and_retry_heals`,
  `history_grow_card_carries_the_run_chart_with_role_chips`; backend
  `tests/api.rs::history_accuracy_on_a_golden_grow_and_next_run_by_reference` (rows
  carry the id alone);
  `component_tests::sparkline_tests::a_sparkline_with_day_history_mounts_one_captioned_chart`,
  `a_sparkline_without_day_history_renders_nothing`,
  `a_failed_day_history_leaves_nothing_behind`; `e2e/src/10-landing.spec.ts`,
  `03-ingress.spec.ts`, `25-locale.spec.ts`, `30-page-layout.spec.ts`,
  `34-sparklines.spec.ts`, `35-history-charts.spec.ts`,
  `23-root-zone-lazy.spec.ts`.

## 2026-12-03 — the Light Cycle editor previews each phase's day (D201)

### D201: every phase's hours field on the Light Cycle editor carries a 2.5rem preview of that planned day — the lights-on staircase as a step line over the Day/Night strip — rebuilt from the validated draft as the grower types
- The preview is the draft's own cycle: the editor validates its text fields live
  (`build_input` → `validate`) into a `Memo<LightCycle>`; an invalid draft falls back to the
  defaults, so the preview never blanks while a field is half-typed.
- The day comes from the core: `light_cycle::day_light_intervals(cycle, phase, photoperiod,
  midnight)` lays the phase's on block — the cycle's on time for that phase's hours — into the day
  that starts at the browser's local midnight, wrapped around when the block crosses midnight and
  merged when the hours fill the whole day. One rule, tested in the core, and the Gantt's light
  row and the chart strips keep their own sources.
- The chart is one `chart_option::light_preview_option` (the sparkline skeleton, 0–100 %, the
  staircase with `step: "end"`, the strip at 3 px) mounted through `chart::mount_chart` as
  `chart::LightPreview`; the synthetic `GrowHistory` it draws carries the same intervals as the
  strip's pieces. The field label above it is the chart's label, so the preview prints no word
  (D137).
- Allow line: `clippy::cast_possible_truncation` on `chart::local_midnight` (epoch seconds of a
  JavaScript `Date` always fit an `i64`).
- Pinned by `light_cycle::tests::a_phase_day_wraps_the_on_block_around_midnight`,
  `chart_option::tests::the_light_preview_draws_the_planned_staircase_over_the_strip`,
  `light_cycle_tests::light_cycle_editor_previews_each_phase_day` and
  e2e/src/13-light-cycle.spec.ts "every phase field previews its planned day".

## 2026-12-03 — the History page draws each grow's run (D200)

### D200: the History page's grow cards each carry one chart of the whole run — a new Chart window, Run, from the grow's start date to now, capped at 366 days — with the D196–D198 treatment, role chips for the five charted Roles, and lazy mounting per card
- `ChartWindow::Run` is a window without a toggle: the backend spans it from the grow's
  `started_on` to now (`leaflog_core::chart::run_hours`, 400 for a start date after now or a run
  over `api_chart::MAX_RUN_HOURS`), the mean's window is the 24 h one, and `window_from` yields
  nothing for it because the chart's own `from`/`to` already bound the x axis.
- Each card mounts `history::RunChart` inside `LazyCharts` (the grow overview's IntersectionObserver, a 20rem
  reserved block so the page height holds), bare (no card of its own) under the card's facts, with
  the Role chips (temperature, humidity, VPD, CO₂, soil moisture — the Roles the grow-overview
  Air and Root-zone groups chart) as the chart's footer, so they appear only when the Role is
  bound; a grow without bound sensors shows no chart and no chips.
- Pinned by `chart::tests::the_run_window_spans_the_grow_and_is_no_toggle`,
  tests/api.rs `history_window_run_spans_the_grow_from_its_start_date`,
  `history_tests::history_grow_card_carries_the_run_chart_with_role_chips` and
  e2e/src/35-history-charts.spec.ts.

## 2026-12-03 — the environment tiles carry a sparkline (D199)

### D199: each environment tile draws its role's Day history as a 2.5rem ECharts sparkline — the mean line, the Reference reading's mean and the Day/Night strip at 3 px, with no axes, grid or legend — fetched once per strip load and left alone by live pushes
- The D196–D198 chart request reaches the grow overview's five tiles (temperature, humidity, VPD,
  CO₂, soil moisture): each mounts one chart under its value through the grow-overview charts'
  mount path (`chart::mount_chart`), labelled "<role> sparkline", on the strip's own `ChartLook`.
- `chart_option::sparkline_option(&GrowHistory, &ChartLook, Locale)` draws `SeriesName::Readings`
  from `chart.mean`, `SeriesName::Reference` from `reference.mean` when it has points, and the
  strip through the shared `strip_series` on a 3 px grid of its own (`SPARKLINE_STRIP_HEIGHT_PX`):
  no raw line, no `markArea`, every axis hidden, symbols off. The tooltip is the role charts'.
- Smallest options taken: no `ChartStyle` parameter (no axis to name, and a tile role is never a
  pH/EC pair or the Light staircase). `sparkline_is_empty` decides the mount: an empty mean renders
  no container, and a failed `GET api/grows/{id}/history?role=…&window=day` is silent — no retry
  banner, no placeholder. Since D202 the sparklines live on the running grows'
  cards on the Grows page, captioned (`component_tests::sparkline_tests::a_sparkline_with_day_history_mounts_one_captioned_chart`,
  `a_sparkline_without_day_history_renders_nothing`, `a_failed_day_history_leaves_nothing_behind`),
  and the grow overview's tiles carry none. The five requests fire once when `EnvDashboard` mounts; the live
  stream rebuilds the tile props, which remounts the sparklines, so a fetched history is kept for
  sixty seconds per grow and role and a remount inside that time draws the kept picture without
  another request.
- Allow: `clippy::must_use_candidate` on `chart::Sparkline` — the `#[component]` macro drops
  `#[must_use]`.
- Pinned by `leaflog-frontend` `chart_option::tests::a_sparkline_draws_the_day_mean_the_reference_mean_and_a_three_pixel_strip`,
  `a_sparkline_without_a_reference_or_light_timeline_draws_its_mean_alone`,
  `an_empty_day_mean_leaves_the_sparkline_without_series`;
  `component_tests::sparkline_tests::a_tile_with_day_history_mounts_one_sparkline`,
  `a_tile_without_day_history_renders_no_chart`, `a_failed_day_history_leaves_the_tile_quiet`;
  `e2e/src/34-sparklines.spec.ts`.

## 2026-12-03 — Every chart carries a Day/Night strip (D198)

### D198: the shaded lights-off bands are replaced by a two-level strip along the time axis, built from the chart's light timeline — the same source the Gantt's light row reads
- Before: each environment chart painted its nights as `markArea` rectangles behind the lines, a
  dead bound light made them a "dead-mark" wash, and the History charts carried no light context
  when HA was down.
- Now: `GET api/grows/{id}/history` returns `light: Vec<LightInterval>` — a full partition of the
  window into Lights-On and Lights-Off Periods, resolved with the observed-history → Light Cycle
  precedence (D159 stance included) — and the chart draws it as a silent ECharts custom series on
  its own grid under the x axis: Day blocks transparent, Night blocks in the base-300 tone, 10 px
  tall. A block shows its "Day"/"Night" word only when it is wider than the
  word; the tooltip header names the hovered level. Chrome stays neutral, so the Phase Accent
  Rule holds. The Gantt keeps its light row; the light staircase, feed bars and Target Bands are
  drawn as they were.
- "Every chart" means the grow overview's Air and Root zone cards, the environment tiles'
  sparklines (D199), the Grows page's run charts (D200, D202) and the Light Cycle editor's previews
  (D201).
- Before an option replaces one on a mounted chart, `chart::mount_chart` empties the strip
  series — under `setOption(notMerge)` ECharts keeps the stale blocks of a custom series that
  shrank, so a day that lost its nights kept one; the svg root itself stays the same element.
- Allow: `clippy::cast_precision_loss` on `chart_option::lights_on_at` and
  `chart_option::strip_series` — epoch milliseconds always fit an f64.
- Pinned by `leaflog-backend` `tests/ha.rs::grow_history_strip_follows_the_light_cycle_when_unbound`,
  `grow_history_strip_follows_the_bound_light_history`, `the_dead_light_stance_strips_the_history_nights_dark`;
  `leaflog-frontend` `chart_option::tests::the_strip_is_a_silent_custom_series_on_its_own_grid_under_the_axis`,
  `strip_blocks_clip_to_the_window_and_drop_what_fell_out`, `the_strip_alone_keeps_the_empty_window_honest`,
  `chart::tests::the_stamp_carries_the_day_or_night_word_and_the_reference_its_name`;
  `e2e/src/33-chart-reference.spec.ts`, `e2e/src/22-night-shading.spec.ts`.

## 2026-12-03 — The main line is a centred, window-scaled mean (D197)

### D197: every sensor series draws a smoothed main line — `rolling_mean` over 30 min / 6 h / 24 h for the 24 h / 7 d / 30 d Chart window — computed in the core, with the raw readings as a faint line under it
- Before: the chart's one line was the raw merged series.
- Now: `leaflog_core::chart_pipeline::rolling_mean` is a time-based, centred mean: each point
  keeps its timestamp and averages the points within half a window on either side; a gap longer
  than half the window is not bridged, and at the edges the mean is what the points there give (a
  lone point is itself, exactly). `mean_window` fixes the window per Chart window; the mean is
  computed where the series are reduced — in the core's pipeline, server-side — so the backend
  and every client draw the same line and the WASM bundle stays free of the maths. The payload
  gains `mean` beside `series` (`#[serde(default)]`, so older responses still parse).
- The frontend draws the mean as today's line (width 2, accent colour, `connectNulls` as before)
  and the raw series as a width-1 line at opacity 0.35 in the same colour, hidden from the
  legend and present in the tooltip (raw and mean both listed, tent first, reference after).
  Light's staircase is read step by step: no mean, the raw series is the line. The pH/EC pairs
  get the mean too, as dots: the mean dots at full size over the raw dots small and faint, the
  tooltip naming the side ("Input · mean 6.2"). Target Bands and feed bars are not averaged.
- Allow: `clippy::cast_precision_loss` inside `rolling_mean` — Unix seconds and counts always fit
  an f64.
- Pinned by `leaflog-core` `chart_pipeline::tests::rolling_mean_*`,
  `mean_window_scales_with_the_chart_window`, `smooth_marks_the_main_line_derived_and_keeps_the_window`,
  `the_light_staircase_and_the_pairs_carry_no_smoothed_line`; `leaflog-frontend`
  `chart_option::tests::a_sensor_chart_draws_the_raw_line_under_the_smoothed_main_line`,
  `a_main_line_without_points_leaves_the_raw_line_and_the_bands`, `the_light_staircase_stays_one_unsmoothed_line`,
  `chart::tests::pairs_events_and_the_strip_keep_their_own_shapes`.

## 2026-12-03 — Reference reading: an optional second binding per Role (D196)

### D196: every charted bindable Role (temperature, humidity, CO₂, soil moisture) takes an optional Reference reading — the same quantity outside the tent — stored under the Role's reference scope, snapshotted and charted like the tent reading, and never shown when unbound or silent
- Before: a Role bound one entity; the room's temperature had no place in Leaflog.
- Now: the bindings view carries `references` beside `bindings` (role label → entity id); the one
  PUT validates it like the tent map (Role bindable, entity known to HA) plus one rule — a Role's
  reference entity must differ from its own tent entity (400, catalogue phrase). Migration
  `V24__binding_scope.sql` adds a scope column to the snapshot table (`tent` / `reference`); the
  auto-capture writes the reference reading under the Role's reference scope, and the chart endpoint
  returns `reference: { series, mean }` only when a reference is bound and produced points.
- The chart draws the reference as a second main line in the secondary colour with its raw line
  under it, named "<Role label> · reference"; no binding or no data means no series, no legend
  entry, no slot. The bindings card offers a second picker per Role ("Reference reading") that
  keeps the tent's own entity out of its options and saves through the same PUT; Light and the
  pH/EC pair sources take none (`Role::takes_reference`, refused with a 400). The four live tiles
  show the reference reading as muted text beside the tent value while it is live.
- Allows: `clippy::cast_possible_truncation` on `chart::utc_minute_stamp` (a NaN-guarded epoch
  already fits an i64); `clippy::too_many_arguments` on the snapshot writer, mirroring its tent twin.
- Pinned by `leaflog-backend` `tests/api.rs::reference_bindings_round_trip_and_reject_the_tent_entity`,
  `tests/ha.rs::auto_capture_snapshots_the_reference_reading_under_its_role`,
  `the_chart_carries_the_reference_series_only_when_bound_with_data`, `tests/migrations.rs` (V24);
  `leaflog-frontend` `chart_option::tests::the_reference_reading_draws_two_secondary_lines_only_when_bound_with_points`,
  `component_tests::bindings_tests::entity_bindings_pick_save_show_and_clear_a_reference_reading`,
  `live::tests::a_live_reference_reading_joins_the_strip_only_when_bound`; `e2e/src/33-chart-reference.spec.ts`.

## 2026-12-03 — Coach tips are codes and parameters (D195)

### D195: `CoachTip` is `{ code: TipCode, params: TipParams }` — the core answers which tip applies and the numbers it interpolates, the catalogue (`env.tip.<code>`) carries every sentence, and the lamp advice stays numeric
- Before: `coach_tips` formatted English sentences (`format!("Keep VPD {vpd_min:.1}–…")`) into
  `CoachTip { title, why, code: &'static str }`; the frontend matched the code and ignored the
  prose, which therefore reached a reader through no path at all.
- Now: `TipCode` (serde snake_case, ten variants) and `TipParams` (`vpd_min_kpa`, `vpd_max_kpa`,
  `length_min_in`, `length_max_in`, `temp_min_c`, `temp_max_c`, all `Option`) are the wire;
  `params` defaults when absent, so older responses and the e2e mocks still parse. The response's
  `light_on` keeps choosing `env.tip.vpd_when_on`/`vpd_when_off` — `coach_tips(phase, substrate)`
  no longer takes the light state. The English texts are the former `format!` output verbatim;
  German follows de.json's impersonal voice.
- The frontend falls back to the phase table (`vpd_band`) and to the former default depths and
  drying range when a parameter is absent: the same constants the core emits, so the fallback
  only serves a response that predates the parameters.
- Backend tests at the interfaces that had none: `assets::sanitize` keeps nested paths and
  rejects backslashes; the observed reality merges a grower's light snapshot into the HA
  staircase through the light-cycle GET (13 daily hours from 2 HA hours + 10 snapshot hours).
- Pinned by `leaflog-core` `env::tests::coach_tips_follow_the_phase_and_substrate`,
  `coach_tip_params_carry_the_interpolated_values`, `coach_tip_wire_shape_is_code_and_params`;
  `leaflog-frontend` `component_tests::dashboard_tests::coach_card_*`;
  `leaflog-backend` `tests/ha.rs::coach_tips_follow_the_bound_light_state`,
  `tests/ha.rs::observed_reality_merges_snapshots_into_the_ha_history`,
  `tests/light_cycle.rs::coach_*`.

## 2026-12-03 — Side requests go through the Loader (D193)

### D193: every second or third request a page makes loads through `Loader::side_get` under the page's own cycle instead of a hand-rolled `match` on `loader::get`; chart series go by `SeriesName`, and `non_empty`/`decimal_style` exist once
- Before: eleven pages hand-rolled `match get(..) { Ok(d) => set, Err(f) => error.set(failure_text(f)) }`
  with their own busy/error pair; `bindings.rs` had no Loader and swallowed the entity list's
  failure into an empty list; the light-cycle page, `BandEditor` and `LocaleChain` raised nothing.
- Now: `side_get` takes the request's path and a setter for its data and follows the first
  request's cycle — a failed load raises the page banner and Retry re-issues every request, a
  response from an abandoned cycle is dropped, a side failure raises the same banner. An effect
  that reacts to a failed load therefore keys on `loading()` falling, never on the error text: the
  failed side request would re-trigger it without end. Callers: bindings (entities), settings,
  light cycle, onboarding, the history chart's bindings fallback, the grow form's schedule
  library, `LocaleChain` (a poll: no banner, the next poll asks again; the language override now
  primes on the first successful report — a failed first report used to drop it for good).
- Left raw on purpose: the schedule save's refit list (`unwrap_or_default`) is a best-effort
  sub-step of a mutation, not a page request.
- `SeriesName { Readings, Events, Night }` with `wire()`/`from_wire()` replaces the two string
  constants; click routing and tooltips match on it (`tooltip_text` is the pure seam).
- `non_empty` and `decimal_style` live in `lib.rs` alone; the schedule editor trims before
  calling `non_empty`, as its local copy did.
- Pinned by `loader_tests` (stale cycle, side failure), `bindings_tests` (entities failure shows
  the banner), `light_cycle_fetch_failure_shows_the_error_banner`,
  `a_failed_history_asks_the_bindings_fallback_once`, `tooltip_routes_by_wire_series_name`.

## 2026-12-03 — The entry machine owns the phase pick and dialog state (D194)

### D194: `EntryDraft` holds the quick-add dialog's open flag and the Phase pick (`pick_phase`, `pick_date`) beside the Entry draft, and `GrowDetail` keeps only the grow-level signals
- Before: `grows.rs` kept six `RwSignal`s around one `EntryDraft` — `selected_plants`, `timezone`
  and four that only the entry form, the quick-add dialog and the phase picker touched.
- Now: `open_dialog`, `close_dialog` (a pick), `dialog_closed` (the dialog's own `close` event
  syncs the flag only), `open_phase_pick(phase)` (closes the Entry form and the dialog, clears the
  day, focuses `#phase-picker` — D073, D148), `close_phase_pick()` (Cancel and a recorded pick),
  plus `phase_pick()` / `pick_date()` for the form's bindings. `quick_add::pickers(entry)` builds
  the two callbacks; the bar and the dialog take the `EntryDraft` instead of four signals.
- The `#phase-picker` form, its Cancel button and the Flowering mapping are unchanged; the e2e
  phase-picker oracle stays as it was.
- Pinned by `quick_add_set_phase_closes_the_dialog_and_opens_the_phase_pick`, the rest of
  `quick_add_tests`, `grows_tests` and `entry_draft_tests`.

## 2026-12-03 — RoleSpec and ActionType carry their display tables (D192)

### D192: `RoleSpec` carries `display_order` and `chips_when_unbound`, `Role::card_order()` derives the Environment section's card list from them, and `ActionType::group()` answers an `ActionGroup` whose membership and order are the quick-add dialog's five groups — the frontend keeps presentation alone (icons, catalogue keys)
- Before: `env_section.rs` re-enumerated seven Roles in `SECTION_CHARTS` with a chips flag the
  core table lacked; `quick_add.rs` held a `GroupKey` table beside its icon table; an 18th
  `ActionType` touched both plus `labels.rs`.
- Now: today's behaviour, encoded once. Card order Temperature 1, Humidity 2, VPD 3, CO₂ 4, Soil
  moisture 5, pH 6, EC 7; `display_order == 0` means no card (light, the mixing roles). Chips when
  unbound: Temperature, Humidity, CO₂, Soil moisture. The Air/Root zone split keeps reading
  `RoleSpec::group`, so the backend's light-timeline gate and the section share one table.
- `ActionGroup::ALL` is the dialog's heading order (Watering, Plant care, Environment,
  Observations, Milestones); within a group the chips keep `ActionType::all()`'s order, so Phase
  change stays last (D148). `labels.rs` maps the groups onto the existing `quick_add.group_*`
  keys (ADR 0003); no catalogue key or string changed. `card_order()` is not `const`:
  `usize::from(u8)` is not callable in a const fn on stable.
- An 18th `ActionType` now touches `actions.rs` (variant, group, facts) and the two frontend
  label/icon arms; a new Role's tables grow in `role.rs` alone.
Pinned by core `role.rs` (`the_card_order_is_the_tables_display_order`,
`a_card_position_belongs_to_a_charted_role_alone`, `only_bindable_card_roles_chip_when_unbound`)
and `actions.rs` (`the_groups_carry_the_dialog_membership_in_chip_order`), frontend `labels.rs`
(`action_group_headings_map_in_dialog_order`), `env_section.rs`
(`the_section_lists_the_cards_in_card_order`, `the_section_splits_cards_along_the_core_chart_groups`),
the component test `env_section_tests::the_section_renders_its_cards_in_card_order`, and the e2e
oracles (17 dialog buttons, five headings, Air then Root zone), unchanged.

## 2026-12-03 — GrowInput and ActionInput validate themselves (D191)

### D191: `GrowInput::validate`, `PlantInput::validate` and `ActionInput::validate` are core methods answering `Result<(), InputError>` — the rules the grow handlers held, in their order, with `InputError`'s `Display` the detail the 400 carries — and `occurred_at` stays with the API's wire reader
- Before: `api_grows.rs` kept `validate_grow`, `validate_action`, `validate_action_plants` and two
  inline plant checks; the HA auto-log wrote an `ActionInput` without passing any of them.
- Now: every handler calls the type's rules ahead of its `timeline::apply` write, the plant
  association inside that transaction; the auto-log writer validates too (`TimelineError::Input`).
  `ActionInput::validate_plants(&[Plant])` takes the grow's plants — the handler resolves every
  id first, so an unknown id stays a 404.
- `occurred_at` is not a rule of the type: reading it depends on the `local_time` flag and the
  canonical zone, and `time` and jiff accept different edges (fractions over nine digits,
  offsets without a colon); `read_occurred_at` keeps it on the wire, with its texts. Both frontend
  write paths send `local_time=true`: the entry form and the Phase pick (its noon is the grower's
  noon, so a UTC+13 pick lands on the chosen Day).
- `started_on` is checked in its exact wire shape (four year digits, a leading sign allowed as
  the `time` reader took it) by core's `parse_calendar_date`, because jiff's `Date` parser also
  takes `20240101` and `2024-01-01T00:00:00`.
- Edges: creating a plant with a negative harvest weight is now a 400 (the update already was);
  an entry naming both a foreign and a missing plant is a 404 (was a 400).
- The Entry draft does not pre-validate: the browser shows the backend's text, catalogue wrapper
  included — a frontend key for that wrapper is a catalogue change, not a validation one.

Pinned by core `grows.rs` (`*_reports_the_first_broken_rule_in_api_order`,
`started_on_is_a_calendar_date_in_its_exact_shape`, `action_input_plants_must_be_the_grows_plants`)
and `tests/api.rs` (`rejected_inputs_carry_the_rule_text_in_rule_order`).

## 2026-12-03 — the Light Cycle staircase lives in `light_timeline` (D190)

### D190: the Light Cycle staircase family — `LightInterval`, `schedule_light_periods`, `schedule_light_on_at`, `sensor_light_periods`, `resolve_light_periods`, `light_value_is_on`, `build_light_bands` and its merge helpers — is core module `light_timeline`; `chart.rs` keeps the window/series arithmetic, the plain bands, VPD and the markers
- Before: `chart.rs` filed four concerns in 2,086 lines, 56 % of them tests; the staircase sat
  between the bands and the VPD derivation with a rule comment as its only border.
- Now: a pure move — no signature or behaviour change; the family's 23 tests moved with it as
  `light_timeline::tests`. `chart::format_epoch` became `pub(crate)` for the new module;
  `chart_pipeline`, `api_chart` and `api_env` import from `light_timeline`, and so does the
  frontend chart-option test that builds a `LightInterval`. `chart.rs` is 893 lines.
- ADR 0002 holds unchanged: the staircase observes reality and never actuates.

Pinned by `light_timeline.rs` (`schedule_periods_*`, `light_on_at_*`, `sensor_periods_*`,
`resolve_*`, `bands_*`) — the tests that pinned the family in `chart.rs` before the move.

## 2026-12-03 — timeline windows are the one Phase lookup; one grow clock (D189)

### D189: the backend's timeline windows (`timeline::windows`) are the only Phase lookup — `forecast::phase_at(&windows, day)` answers which phase a grow day is in, chart bands take the windows projected to boundaries once per request (`chart_pipeline::phase_spans`), the Light Cycle schedule reads the windows too, and the grow clock is `timeline::local_date`/`grow_day` over `tz::local_date`
- Before: three rules decided a day's phase — the backend timeline (D169), `chart.rs`'s private
  `phase_at` over epoch spans and its own `phase_spans` re-derivation — and the story handler dated
  entries with a jiff calendar of its own.
- Now: `timeline::phase_at` is core `forecast::phase_at` (the last window starting at or before the
  day wins; Germination before the first). `chart::PhaseSpan` is an epoch boundary, built only by
  `chart_pipeline::phase_spans(started_on, tz, &windows)`; `schedule_light_periods`,
  `schedule_light_on_at` and `resolve_light_timeline` take the windows. `timeline::windows_from`
  lets the forecast endpoint share its actuals with the Phase day (D104), which keeps its event anchor.
- `PhaseSpan` is not on the wire: it carries no serde derives.
- `api_story` dates entries through `timeline::local_date` (UTC fallback for unknown zones); jiff's
  `TimeZone` stays for the page's midnight arithmetic only.
- DST is proved once, in `tz.rs`; the chart tests pin band boundaries, not the calendar.

Pinned by `tests/api.rs` (`a_flip_edit_moves_the_bands_chips_and_gantt_windows_together`), core
`forecast.rs` (`phase_at_walks_the_windows`), `chart_pipeline.rs` (`phase_spans_*`) and `tz.rs`
(`day_number_on_date_counts_calendar_days_and_floors_at_zero`).

## 2026-12-03 — the Supervisor socket dialect sits behind the typed bridge (D186)

### D186: `ha/socket.rs` is the only place that speaks the Supervisor WebSocket dialect (the `auth` handshake, `subscribe_entities` and its `a`/`c`/`r` event shapes, ping and reconnect backoff); `ha/mod.rs` keeps the typed `HaBridge` the handlers use and owns the adapter, so no caller sees a socket

- Before: one 1,384-line `ha.rs` held five interfaces. The reconnect loop, the diff parser and the
  REST bridge shared one file with the live wire types and a database writer.
- Now: `SocketAdapter { end: SocketEnd, config: ConfigRefresh }` runs as the bridge's task and
  publishes `LiveData` through the bridge's watch channel. Every state change it applies leaves as a
  `StateChange` on `HaBridge::state_changes()`, a broadcast channel that never blocks the socket.
- `HaBridge::spawn` and `spawn_with_heartbeat` take no `Db`: the bridge reads HA and writes nothing.
- `HistoryPoint` stays in the backend: only the backend reads history.

Pinned by `tests/ha.rs` (`bridge_reconnects_after_the_socket_drops`,
`bindings_put_while_connected_resubscribes_and_lands_the_states`,
`a_socket_silent_past_the_idle_limit_is_dropped_and_replaced`) and `ha/socket.rs`
(`a_state_changed_payload_with_unavailable_reads_as_the_typed_reading`).

## 2026-12-03 — auto-log is an HA-sourced write next to the alerts writer (D187)

### D187: the light auto-log lives in `alerts.rs` — the module that already consumes HA state — and writes through `timeline::apply` (D184) like every other entry

- Before: `auto_log_light_change` sat in `ha.rs`, debounce and all, and composed the entry row by
  hand (grow day, phase, `actions::create`).
- Now: `alerts::spawn` also drains `bridge.state_changes()`, keeps the 60 s `(entity, state)`
  debounce (audit D145), and logs one `lights` entry per grow bound to the light through
  `TimelineMove::Action` in one transaction, unless `auto_log_ha_events` is off. The HA timezone is
  read when the entry is written; UTC when none is known.
- Visible change: a grow whose start date has no valid day, or that vanished between the binding
  read and the write, now skips the entry with a logged warning instead of logging on day 0 or
  silently continuing.

Pinned by `alerts.rs` (`a_light_change_logs_each_bound_grow_unless_opted_out`).

## 2026-12-03 — leaflog-core owns the live wire types (D188)

### D188: `LiveEntity`, `Reading` and `LiveData` live in `leaflog_core::ha`, declared once; the backend (`ha` module) and the frontend (`api.rs`, like `GrowHistory`) re-export them instead of mirroring the struct

- Before: `LiveData`/`LiveEntity` were declared twice with the same field names, and `Reading`
  lived in the backend only.
- The JSON stays byte-identical: no `rename_all`, no defaults, `Reading` keeps its externally
  tagged shape (``{"Number":24.3}``). `serde_json` becomes a regular dependency of the core crate.

Pinned by `leaflog-core` `ha.rs` (`a_live_entity_round_trips_through_json_with_todays_field_names`,
`readings_keep_their_wire_shapes`) and `tests/ha.rs` (`live_data_flows_from_mock_to_sse`).

## 2026-12-03 — one module owns every write that moves the timeline (D184)

### D184: `timeline::apply(tx, &TimelineMove, timezone)` is the only way a handler logs, edits or deletes an entry or creates or edits a grow — it owns the order row write → re-date on a changed start date → re-derive the cached phases → `fit_or_clear`, so all of it lands in one transaction

- Before: five handlers in `api_grows.rs` composed `redate` / `rederive_phases` / `fit_or_clear` by
  hand, and the create, edit and delete paths committed the row first and re-fitted the plan in a
  second transaction — a failing refit left a moved flip beside a stale plan.
- Now: `TimelineMove::{Action, EditAction, DeleteAction, Grow}`; `apply` resolves the grow inside
  the transaction (an edit or a delete knows only its entry) and returns `Outcome::{Action, Deleted,
  Grow}`. `TimelineError::{InvalidTimestamp, Store}` keeps the 400 / 404 / 500 mapping; the handlers
  validate the plants inside the transaction and map the outcome.
- Creating a grow is a move too (`Grow { id: None }`), so an assigned schedule fits in the same
  transaction as the row (ADR 0004). A delete re-fits only when the removed type moved the timeline;
  a grow edit always re-derives and re-fits, because photoperiod, veg plan and schedule change the
  windows without touching the start date.
- The Germination re-anchor (D098) stays create-only: it keys on `TimelineMove::Action`, never on
  an edit, so PUT never moves the start date.
- Visible change: a failed refit leaves the entry where it was (500, nothing moved) instead of
  committing the move and failing afterwards.

Pinned by `tests/grows.rs` (`a_flip_moved_to_an_earlier_day_redates_later_entries_and_refits_the_plan`,
`a_failed_step_inside_a_timeline_move_rolls_the_whole_write_back`), `tests/api.rs`
(`deleting_a_flip_rederives_the_chips`) and `tests/phase_pick.rs`
(`germination_pick_rolls_back_whole_when_a_redate_step_fails`).

## 2026-12-03 — dated rows are re-dated by one helper (D185)

### D185: `store::dated_rows::DatedRows` names a dated-row table (table, timestamp column, select list) and its `redate`, `rephase`, `earliest_timestamp` and `list_in_interval` exist once for `action_log` and `photo`; `actions::earliest_timestamp`, `actions::list_for_story`, `photos::earliest_timestamp` and `photos::list_in_window` stay as thin calls

- Before: `store/actions.rs` and `store/photos.rs` mirrored four functions over the same columns
  (about 120 duplicated lines); the two half-open interval scans each carried their own slack note.
- The module is private to the crate, so the descriptor never leaves `store`; `timeline` is the only
  caller of `redate` and `rephase`, which lost their public wrappers. `actions::list_in_window` (the
  chart's string-bounded, limited marker scan) is a different shape and stays.
- `list_in_interval` reads the timestamp column itself for the exact half-open check, so a row
  mapper needs no knowledge of the window.

Pinned by `tests/api.rs` (`story_history_reads_only_the_rows_it_needs`,
`a_late_flip_redates_the_cached_phases_and_its_edits_revert_them`) and `tests/grows.rs`
(`editing_the_start_date_redates_entries_and_rederives_their_phases`).

## 2026-12-02 — a story reload clears the days before it fetches (D183)

### D183: `Story`'s window-replacing load empties `pages` before it fetches, because the day rows are a `<For>` keyed by date and a kept key keeps its row's rendered entries and photos

- Before: the hand-rolled revision effect emptied the days before it refetched; D180's `Loader` rewrite
  dropped that line. A keyed `<For>` reuses a row whose date key is unchanged, so a logged, deleted or
  re-dated entry in an already-loaded day never reached the DOM — the story looked right only when the
  set of day dates changed.
- Now the fetch closure starts every load from an empty `Vec`, as the first load does; the empty state
  stays hidden because `loading` rises first. The older-window and photo-jump paths append and are
  untouched.
- Caught by the full e2e run: `26-entry-undo.spec.ts` (the deleted row stayed on screen) and
  `31-quick-add-bar.spec.ts` (the second watering never appeared).

Pinned by `e2e/src/26-entry-undo.spec.ts` and `e2e/src/31-quick-add-bar.spec.ts`.

## 2026-12-02 — a loader above the HTTP adapter owns every page's load loop (D180)

### D180: `loader::Loader<T>` is the one fetch → data / error / loading loop — `load`, `refresh` (a revision the sections fan out on), `retry`, `run` for side requests with a drop-guarded busy flag — and `loader::get` is the only GET path, so the request-timeout single retry that only the grows list had now covers every page

- Before: eleven pages hand-rolled `spawn_local` → `RwSignal<Option<T>>` → `failure_text` →
  `<ErrorIf>` → ad-hoc refresh (56 failure arms, 15 error signals, 69 spawns); the story state's
  reload reported `failure.message.unwrap_or_default()` — an empty banner.
- Now a page states its fetch and its view. `Loader<T>` is `Copy` (a non-Copy capture moved into a
  view child makes the view closure `FnOnce`), so the header, the form and the retry button share
  one value. `refresh` bumps a revision signal that `GrowDetail` hands to the story, so one save
  reloads both. `settled()` is the first-paint gate: the grows list, the schedules and the editor
  show their loading text until the first cycle ends, success or failure. `get` retries once
  after a 10 s timeout (the old `GrowsPage` machinery, moved). Every GET in the frontend goes
  through it — the feed section's secondary reads, bindings, charts, settings, light cycle,
  onboarding, the schedule refit list and the locale report included — so no spinner can pin a
  section on a stalled request. A load cycle that settles after a newer one started writes
  nothing (a per-loader cycle counter), so navigating between grows on a slow backend never
  paints the previous grow under the next one's header.
  Multi-step saves (schedule refit, onboarding finish) stay hand-rolled and report through
  `Loader::fail`.
- Behaviour delta: a failed bindings read in `EnvironmentSection` now shows the banner with Retry
  (it was silent). Error texts are unchanged: `api::failure_text` stays the one formatting place.
- `#[allow(clippy::future_not_send)]` on `loader::get`, `grows::Detail::fetch` and the two private
  timeout helpers: wasm futures are `!Send` and `LocalBoxFuture`/`spawn_local` are the point.

Pinned by the native `loader.rs` `timeout_retry_tests` (a timeout retries once; the second timeout
is the failure) and the wasm `grows_tests.rs` (list, empty state, banner + dismiss; `GrowDetail`
renders grow, plants, actions and forecast from one load).

## 2026-12-02 — one theme look table feeds the charts and the Gantt (D181)

### D181: `theme_look::ChartLook::resolve()` is the one place the chart colours come from — each slot read off the root element's computed `--color-*` variable with the light `leaflog` literal from `tailwind.css` as its fallback, in one table — and `theme_look::phase_color` is the Gantt's phase table

- Before: four probe classes with their hex fallbacks in `chart.rs` (a hidden span per class), the
  literals repeated in three `chart_option.rs` fixtures, zrender's grammar check beside them, and
  the six Gantt phase colours a private table in `gantt.rs`.
- Now: `Slot { variable, fallback }` × 3 (`--color-primary`, `--color-secondary`,
  `--color-base-content`); `muted` is the ink at half opacity. The old `text-base-content/50`
  probe resolved to `color(srgb …)`, which the grammar check rejected, so dark mode always drew
  the light muted literal; the derived fade fixes that. A test pins every literal to the
  stylesheet declaration it mirrors.
- zrender-safe rule kept (D135): only hex and `rgb()/rgba()/hsl()/hsla()` strings reach ECharts;
  an `oklch()`/`color-mix()` variable (an adopted parent theme) falls back to its literal.

Pinned by the native `theme_look.rs` tests (grammar, fade, the fallback palette, literals =
stylesheet) and `chart_option.rs` (every colour slot threads through for a light and a dark look).

## 2026-12-02 — labels keep their match arms (D182)

### D182: `labels.rs` stays ten `match` functions over the enums; the catalogs are not re-keyed on the wire labels, because `leptos_i18n` checks keys at compile time only through literal keys and ADR 0003 forbids a runtime key lookup

- Collapsing the 65 arms by keying `en.json`/`de.json` on `ActionType::label()` and friends would
  need `t!(i18n, key_variable)` — a runtime-built key the macro rejects, and a runtime lookup is
  the thing ADR 0003 rules out. A `const` key table per enum would still be one arm per variant,
  now in two places.
- So: no change. The arms are the compile-time-checked key table.

Pinned by the native `labels.rs` tests and the compile-time key parity between the two catalogs.

## 2026-12-02 — an entry-draft module owns the entry form's state (D178)

### D178: `entry_draft::EntryDraft` is one `Copy` handle over the grow overview's entry form — chip, draft, staged photos, logged note and undo stack — and every entry point (quick-add bar, dialog, log-this-feed, story add) opens it through `open(kind, date, remembered)` / `open_feed(recipe)`

- Before: the "open the form with a draft" recipe (load remembered → pre-fill → draft.set → chip.set →
  close dialog → focus `#quick-add-form`) was copied four times (`quick_add.rs` pickers, `grows.rs`
  `log_feed`, `story_add`, the phase picker form) with two focus helpers (`focus_card`,
  `focus_soon`); `GrowDetail` owned 17 `RwSignal`s, 3 effects and 15 `spawn_local`s.
- Now: `GrowDetail` keeps grow/plants/forecast/selected plants/timezone and the phase picker and
  hands the entry machine to the module (11 signals, 1 effect, 11 spawns). `save(grow_id, on_saved)`
  is the one posting path (Foto posts each staged file); `delete_entry`, `undo_delete` and
  `dismiss_undo` are the undo stack (D126); values are pre-filled from and stored to last-used
  (D167). One focus helper, `ui::focus_soon(id)`, on the next animation frame.
- DOM contracts unchanged: `#quick-add-form` (focused on open, `tabindex=-1`), `#phase-picker`
  (`grows::PHASE_PICKER_ID`), the Log it/Cancel buttons, `role="status"` note, `UndoBanner`.

Pinned by the wasm `entry_draft_tests.rs` (an open pins a story day to noon and carries the
remembered values; `open_feed` carries the recipe; opening a chip drops the note and staged
photos; a failed delete withdraws the banner; undo replays the captured payload) and
`quick_add_tests.rs`.

## 2026-12-02 — one storage module owns every localStorage key (D179)

### D179: `storage::StorageKey` names the frontend's three localStorage keys; `storage::load`/`store` (serde_json) and `load_label`/`store_label` (raw string) are the only reads and writes, and a missing, locked-down or corrupt value reads as the default

- Before: the localStorage read/write pair was copied three times (`quick_add.rs` recents,
  `last_used.rs`, `env_section.rs`'s chart window), each with its own parse and fallback.
- Now: `last_used` parses the `BTreeMap<String, Value>` it gets from `storage::load`; the recents
  round-trip as `Vec<String>`; `last_used::parse` still drops bad entries one by one so a corrupt
  remembered type cannot take the others down.
- The chart window (`leaflog.history-window`) stays a bare `day`/`week`/`month` label, not JSON:
  `19-env-section-window.spec.ts` reads it raw through `localStorage.getItem`.

Pinned by the native `storage.rs` `the_storage_keys_are_namespaced_to_leaflog` and `last_used.rs`
`parse_drops_bad_entries_and_keeps_the_rest`, and the wasm `storage_tests.rs` (missing and corrupt
values read as the default; JSON values and raw labels round-trip).

## 2026-12-02 — one fact table per ActionType (D177)

### D177: `ActionType::facts()` is the single table of the structured values an action can carry — `FactSpec` (field, unit, step, minimum) — and the entry form, the timeline's fact grid, the feed-log check and the last-used memory all iterate it

- Before: the shape of `ActionDetails` was known in five frontend places (the form's per-type
  match, the timeline's seven branches, `has_facts`, `has_feed_log`, `last_used`'s twelve-name
  list) under two label keys per field (`form.height_cm` vs `grow.height`); five logged facts never
  rendered (height above canopy, dim %, cloudy %, amber %, wet weight).
- Now: core owns `FactField` (twelve, in `ActionDetails` order), `FactUnit`, `FactValue`,
  `ActionDetails::get/set/has_facts` and `FactSpec::format` (the one formatter, built on
  `Measure::format` and `ReadingUnit`), so the timeline shows every fact that is set and the form
  renders exactly the type's rows. The `fact.*` catalog keys serve form and timeline alike; their
  English texts are the former form labels, so the e2e accessible names are unchanged.
- The label key lives in the frontend's `labels::fact_label`, not in `FactSpec`: leptos_i18n keys
  are paths resolved at compile time, so a `&'static str` key in core would be dead data.
  `FactUnit` has no `None` variant: every field has a unit.
- Lint exception: `clippy::cast_sign_loss`, `clippy::cast_possible_truncation` on
  `actions::round_to` — the whole-number fact fields (EC, the percentages) take the form's float;
  the saturating cast plus the checked `try_from` turn out-of-range values into `None`.

Pinned by `actions.rs` `tests::facts_tables_list_each_type_s_fields_in_entry_order`,
`facts_round_trip_through_get_and_set` and `facts_format_follows_their_unit`, `labels.rs`
`tests::fact_labels_carry_the_unit_symbol`, and the wasm `grows_tests.rs`
`timeline_entry_shows_every_fact_of_its_type`.

## 2026-12-02 — Role is a core type; the chart pipeline lives in core (D176)

### D176: `leaflog_core::role::Role` is the one Role type — every tier matches on it instead of the ~190 `"temperature"`/`"humidity"`/… literals — and the history endpoint's pure half moved unchanged from `api_chart.rs` into `leaflog_core::chart_pipeline`

- Before: the role was a string key in every tier — core `chart_group`/`marker_kinds`, backend
  `api_chart.rs` (half handler, half pure engine), frontend `role_style`, `SECTION_CHARTS`,
  `labels.rs`, the `bindings.rs` `ROLE_*` consts, the `chart.rs` formatters — about 190 literals
  that had to agree by hand.
- Now: `Role::ALL`, `Role::BINDABLE` (the binding form's seven) and `Role::CHARTABLE` (plus the
  derived VPD, pH and EC charts); `Role::from_label` only at the wire edge (the `?role=` query,
  the store's `Bindings` map, the frontend's deserialized `BindingStatus`), `Role::label()` as the
  wire name. `Role::spec()` is the one per-role table (`RoleSpec`: source roles, log-detail
  field, `ReadingUnit`, `BandStrategy`, marker kinds, `ChartGroup`); `ReadingUnit::format`
  replaces the frontend's `format_pct`/`format_kpa`/`format_ppm`/`format_ph`.
- No behaviour changed: wire labels, chart titles, chips, band geometry and the pair/compare
  folding are identical; the engine's tests moved with it, so the e2e oracles are untouched.
- Lint exception: `clippy::too_many_lines` on `Role::spec` — a role's row reads whole only as one
  match. `observed.rs` took the two-token call-site change the `load_role` signature forced.

Pinned by `role.rs` `tests::labels_are_the_wire_labels`, `chart_pipeline.rs`
`tests::pairs_chart_the_input_and_ride_the_runoff_as_compare` and
`light_stepped_corridors_solve_at_the_mean_and_step_in_the_dark`, `units.rs`
`tests::reading_units_group_per_style`, and the frontend's role-keyed tests in `chart_option.rs`,
`env_section.rs` and `labels.rs`.

## 2026-12-02 — the HA adapter returns typed readings (D175)

### D175: `ha.rs` is the only place that knows the Supervisor's wire shapes — `LiveEntity::reading()` classifies a state string as a `Reading`, `history()`/`history_between()` return `Vec<HistoryPoint>`, and every handler reads typed values

- Before: `LiveEntity` exposed `state: String` and `attributes`, and each handler re-parsed them: the
  `unavailable`/`unknown` match was written three times (env availability, chart `parse_value`, story
  `reading_value`), `api_env` parsed humidity with `state.parse::<f64>()`, the attribute keys
  (`unit_of_measurement`, `device_class`) were read in three handlers, and the `history/period` JSON
  (full object, `{s, lu}` short form, `lu`/`last_changed`/`last_updated` as RFC 3339 or float epoch,
  per-series unit carry-forward) was parsed twice (`api_chart::ha_history_points`, `api_story`).
- Now: `Reading { Unavailable, Unknown, Number(f64), Binary(bool), Text }` from `Reading::parse`;
  `is_dead` is the one availability rule (Dead binding), `under_stance` the one dead-light rule (D159),
  `light_value` the one on/off → 1/0 mapping, `number` the numeric read. `HistoryPoint { at, reading,
  unit }` comes in chronological order with `at` as RFC 3339; `ha_history_points` only maps readings
  to the role's series values.
- The seam is real: `mock-ha` is the second adapter on the other side of it, and `tests/ha.rs`
  `the_dead_light_stance_shades_the_history_nights_dark` drives the stance through the mock's
  `unavailable` stretch.
- One wire change: `GET /api/ha/history` (no frontend caller) returns the typed points
  `[{at, reading, unit}]` instead of the raw Supervisor body. The entity picker keeps its raw state
  objects; only the `device_class` filter moved behind `HaBridge::list_entities`.
- Unified on purpose: every state string is trimmed and case-folded (the story used to match `on`/`off`
  exactly and to accept only `0`/`1` as numeric light states); a numeric light state is now its level
  in the story too, as it already was in the charts.

Pinned by `ha.rs` `tests::readings_classify_the_supervisor_state_strings`,
`a_dead_light_reads_as_off_only_under_the_stance`, `history_points_parse_full_and_minimal_objects`,
`history_points_carry_the_unit_of_the_full_object`, `history_points_fail_closed_on_garbage`;
`api_chart.rs` `tests::dead_light_history_yields_dark_points_under_the_stance`,
`temperature_history_converts_each_point_by_its_reported_unit`; `api_story.rs`
`tests::history_samples_follow_the_role_rules_and_the_stance`; `tests/ha.rs`
`the_dead_light_stance_shades_the_history_nights_dark`, `entity_picker_filters_by_device_class`.

## 2026-12-02 — leaflog-core owns the wire types (D174)

### D174: the backend serializes `leaflog-core` types and the frontend deserializes those same definitions — no crate re-declares a wire struct, and `Phase::from_label` is the one label parser

- Before: `leaflog-frontend/src/api.rs` re-declared the `GrowHistory` payloads field-for-field from
  `leaflog-core` `chart.rs`/`forecast.rs` with `phase` and `source` as `String`, so a core rename compiled
  on both sides and failed only at runtime; `phase_from_label` re-parsed labels by scanning `Phase::all()`
  and the gantt compared label strings (`"flower"`) behind an unreachable grey fallback.
- The core structs already derive `Serialize` + `Deserialize` with no attribute beyond the enums'
  `rename_all = "snake_case"`, so the JSON is byte-identical to the copies: `ChartSeries`, `SeriesPoint`,
  `BandSegment`, `EventMarker`, `LightInterval`, `PhaseWindow` and `history::YieldAggregate` are used
  from core and the `*Data` copies are gone. `Forecast.phase` and `CoachResponse.phase` are `Phase`.
- `Phase::from_label(&str) -> Option<Phase>` (`lib.rs`) is the inverse of `label()`; the grow form's
  `<select>` goes through it, the forecast chip and coach heading render the `Phase` directly.
- `BoundaryAccuracy` stays a frontend copy: its core form carries `&'static str`, which serde cannot
  deserialize.

Pinned by `lib.rs` `tests::from_label_is_the_inverse_of_label`,
`chart::tests::wire_enums_serialize_as_their_labels`, `gantt::open_ended_forecast_tests`,
`component_tests::gantt_tests` (wasm, deserializes the stubbed `PhaseWindow` JSON).

## 2026-12-02 — one Fitted schedule pipeline (D173)

### D173: a Fitted schedule moves through one pipeline — normalize, validate, fit, store — `FeedSchedule::normalized` is the first step of every write and `store::feeds::fit_or_clear` is the only function that writes a plan

- Before: `normalized()` had no backend caller, so API-created charts with fewer flower cells than
  `flower_weeks` were stored short and the editor padded them itself; the fit prelude (forecast → actual
  timeline → fit, or nothing) existed twice with two rules for an open-ended forecast: `fit_grow` left
  the stored plan in place, `refit_after_edit` cleared it.
- POST/PUT `/api/schedules` run `.normalized()` before `validate()` and store that form, so every read
  returns full-width rows: each product's flower vector has exactly `flower_weeks` cells, no dose value
  changed. The server thereby applies the editor's own clean-up (blank rows dropped, week count clamped,
  surplus products cut) instead of rejecting it; `validate()` after it only rejects a blank name.
- `fit_or_clear(tx, grow_id)` owns the plan write: no schedule → `Ok(None)`, plan untouched; open-ended
  forecast → `clear_plan`, `Ok(None)`; otherwise `fit_and_store` → `Some(plan)`. Every re-fit path calls
  it (create/update grow, action create/update/delete, the refit endpoint), so the D145 rule now holds
  on the grow edit too: dropping a grow's planned veg weeks clears its plan. Consistent with ADR 0004
  (a plan is always the fit of the assigned schedule onto a complete forecast).
- The editor's `rows_from` no longer pads: the backend contract guarantees one cell per column.

Pinned by `feed::tests::normalized_fits_flower_cells_to_the_week_count_both_ways`,
`tests/api.rs::schedules_round_trip_at_the_flower_week_count`,
`tests/grows.rs::update_grow_dropping_planned_veg_weeks_clears_the_feed_plan`,
`schedules::tests::rows_from_keeps_one_cell_per_column`.

## 2026-12-02 — transactions start only inside `Db::with_tx` (D172)

### D172: `Db::with_tx` is the only place a transaction begins — store writes take the `Transaction` they are handed and no handler calls `unchecked_transaction`

- Before: eleven sites began a transaction on the bare `&Connection` that `Db::with` hands out (the
  four feed-plan writes, `sensors::replace`, the settings and seed loops, five grow handlers), each
  repeating begin / commit / error mapping, and nothing kept the next multi-row write from skipping it.
- `with_tx` mirrors `with` (same lock with poison recovery, D169; same `spawn_blocking`, `From<StoreError>`)
  and begins with `unchecked_transaction` — the one shared connection makes the nested check unnecessary
  (D012). It commits on `Ok`; an `Err` or a panic drops the `Transaction`, which rolls back.
- A store function is typed `&Transaction` only where every caller already ran inside one: the feed
  writes, `sensors::replace`, `settings::put`, `grows::set_started_on`, `actions::redate/update/delete/rephase`,
  `photos::redate/create/rephase`, `timeline::rederive_phases`. `actions::create` keeps `&Connection`
  (the HA light-change auto-log and the retention tests call it standalone); reads keep `&Connection`.
- Commit boundaries are unchanged: `create_grow`/`update_grow` still commit the grow before the fit and
  `put_bindings` the bindings before the light-off flag, now as two lock acquisitions. The photo upload
  still stores the files outside the lock, writes the rows in one `with_tx`, and removes the files on failure.

Pinned by `db::tests::a_failing_closure_leaves_no_partial_rows`,
`tests/api.rs::sensors_replace_is_atomic_when_an_insert_fails`.

## 2026-12-02 — a timeline module owns phase on day t (D171)

### D171: `timeline::phase_on_day` is the one rule behind every stored phase — the forecast engine's windows — and `action_log.phase` / `photo.phase` are a cache re-derived inside the moving write's transaction

- **Replaces four copies**: `create_action`, `update_action`, `upload_photo` and the HA light-change
  auto-log each derived the phase with their own `first_event_day` + `derive_phase` recipe (the update
  copy special-cased the row being written; none honoured Phase-change pins). A late Flip never re-dated
  an earlier entry, and an autoflower pinned to Flowering kept Vegetative chips under a Flowering header.
- **The rule is the forecast's (D073)**: the logged actuals re-anchor `leaflog_core::forecast`, and a
  day's phase is the window containing it — an autoflower's entries say Flower from the age anchor
  (day 28) with no Flip logged. Chips agree with the header chip, the Gantt and the Fitted schedule, so
  Germination and Curing can appear on entries. `timeline::windows(conn, grow)` is the one source of
  windows for the forecast endpoint's peers (feed fit, chart corridor, story, environment bands).
  Core's naive `derive_phase` and the `api_phase` module are gone.
- **Pins are read from `details.target_phase`**, no longer from the cached `phase` column: a pin the
  forecast clamps (a Vegetative pick before the seedling window ends) would otherwise lose its own label
  on the next re-derivation.
- **Cache refresh**: a write that adds, moves or removes a Flip, Harvest or Phase-change row
  (`timeline::moves_timeline`) runs `timeline::rederive_phases` over both tables in the same transaction;
  a Germination pick re-derives after its re-date, and the update's re-fit trigger counts the row's old
  type too. Reads stay a plain column.
- **Grow edits and upgrades move the cache too**: editing a grow's start date re-dates every entry
  and photo row in the update's transaction and then re-derives (photoperiod and planned veg weeks
  re-derive the same way, since the windows depend on them); at startup every grow is re-derived
  once, so rows written under the old rule catch up without a migration.

Pinned by `tests/api.rs::a_late_flip_redates_the_cached_phases_and_its_edits_revert_them`,
`tests/api.rs::autoflower_entries_follow_the_age_anchor_and_a_flowering_pin`,
`tests/grows.rs::action_log_derives_phase_and_day`,
`tests/grows.rs::editing_the_start_date_redates_entries_and_rederives_their_phases`,
`timeline::tests::phase_at_walks_the_windows`.

## 2026-12-02 — store errors reach the browser as a fixed phrase (D170)

### D170: `From<StoreError> for ApiError` answers 500 with "storage failed" and logs the store's text instead of forwarding it

- `StoreError`'s Display carries raw `rusqlite` messages — SQL fragments, table and column names,
  constraint text — and `Unparsable` the stored timestamp. None of it helps the user, and all of
  it sketches the schema for a hostile page under the same ingress. The detail goes to the log
  with `tracing::error!`; the catalog still renders the keyed wrapper ("internal error: …", D112).
- `From<StoreOrNotFound>` delegates to it, so the 404 path is unchanged.

Pinned by `api::tests::store_errors_answer_with_a_fixed_detail`.

## 2026-12-02 — photo edge 9504 px, decoder-enforced limits, WAL checkpoints, unpoisoned lock (D169)

### D169: The photo limit is 9504 px on the longest edge, enforced by the decoder's own `Limits`; the database is quick-checked and WAL-checkpointed at open and weekly; a poisoned connection lock is recovered instead of failing forever

- **Why 9504**: the 61 MP Sony A7R writes 9504×6336; below it sit 45 MP (8192×5464), 48 MP unbinned
  phones (8000×6000), 33 MP (7008×4672), 24 MP (6000×4000) and the 12 MP phone default (4032×3024).
  Only 100 MP+ phone modes (12032×9024) exceed it, and their files already exceed the 25 MiB body cap.
  `MAX_DECODE_MIB = 256` fits a 9504×6336 8-bit RGB decode (≈181 MB); 16-bit at that size is refused on purpose.
- **Enforced by the decoder**, not a header pre-check: `image::Limits` (edges, `max_alloc`) travels with
  the reader on every decode path (`store`, thumbnail regeneration). The header dimensions are probed
  with an unlimited reader first so the 400 names the measured size and the limit (`photos::too_large`).
- **Hot backups**: `leaflog/config.yaml` copies `leaflog.db`, `-wal` and `-shm` one after another; a
  checkpoint in between yields a mismatched set. `Db::open` and the weekly retention task run
  `PRAGMA wal_checkpoint(TRUNCATE)` and log the `(busy, log, checkpointed)` row; `Db::open` refuses
  to start unless `PRAGMA quick_check` answers exactly `ok` (`StoreError::Integrity`).
- **Lock**: a panic in a `Db::with` closure poisoned the mutex and every later call answered `Poisoned`
  (500) until restart. SQLite rolls back an uncommitted transaction on drop and the connection stays
  valid, so `db::lock` recovers the guard (`into_inner`); the variant is gone. Grow deletion removes
  the photo files after the closure returns (no `remove_dir_all` under the lock) and only logs a failure.
- **Unset camera clocks** write `0000:00:00 00:00:00`; `exif_timestamp` validates the date and time
  with the `time` crate and yields `None`, so the upload falls back to `now_rfc3339` instead of a 400.

Pinned by `photos::tests::the_decoder_rejects_an_edge_over_9504_and_accepts_9504`, `photos::tests::exif_timestamp_ignores_an_unset_clock`,
`db::tests::a_panicking_closure_does_not_break_the_next_call`, `tests/migrations.rs::a_corrupt_file_refuses_to_start`, `tests/grows.rs::photo_upload_names_the_edge_limit`.

## 2026-12-02 — quick add is a bar plus a dialog (D167)

### D167: Water, Feed, Photo and Note are one-tap bar buttons that open a pre-filled form; "More…" keeps the grouped dialog for the other thirteen actions

The grow overview's logging loop was trigger → pick → form → Log it: three taps before the first
field, every time, and the form came up blank every time. The everyday four now sit directly in the
grow header (`QuickAddBar`), and on phones the same bar is pinned to the bottom edge as a dock
(`dock=true`, `lg:hidden`), so the loop is tap, adjust, **Log it** — two taps when the last-logged
values still hold.

- **Pre-fill from the last log.** `last_used` keeps the last logged `ActionDetails` per action in
  localStorage under `leaflog.quick-add-last`; a bar tap, a dialog pick and the Story's add-note /
  add-photo all start from it (plants included). Only fields that were set are remembered, so a
  blank history still yields a blank form.
- **"More…"** is the only path to the dialog (`QuickAddDialog`, still D122's native modal with D127's
  recents); the dialog is opened by an effect on an `open` signal rather than by the trigger element.
  The bar carries `role="group"` named "Quick add"; the dialog trigger is the one button with
  `aria-haspopup="dialog"`.
- **Feed gets a recipe field.** `ActionDetails.recipe` existed but was never rendered; the Feed form
  shows it as a textarea (one line per product) and the timeline prints it as a fact. This is
  also where D168's numbered mix order lands.
- **Recents count bar taps too** — D127's recents were dialog-only; a bar tap now updates them so the
  dialog's Recent row reflects the real usage.

Pinned by `component_tests/quick_add_tests.rs` (bar labels in tap order, pre-fill without the dialog,
dialog taxonomy unchanged) and `e2e/src/02-forms.spec.ts`, `e2e/src/31-quick-add-bar.spec.ts`.

## 2026-12-02 — the feeding schedule has a mix order (D168)

### D168: the schedule editor's row order is the mix order; it is editable, numbered on the This-week card and copied into a logged feed's recipe

Some nutrients have to go into the can in a specific order, and the schedule had no way to express
it: rows were appended in insertion order and nothing on the grow page said which came first.

- **Editor:** an Order column leads the chart with the row number and up/down step buttons
  (`move_row(rows, index, up)` swaps one place; the edge rows are disabled). The order saves as the
  existing `position` — no schema change — and the save path already refits every grow.
- **Grow overview:** the This-week card is an `<ol>` whose leading numbers are `aria-hidden` (the
  list semantics already read the order). No hint or legend explains the column or the card: the
  numbers and the chevrons are the instruction (D137's rule, now applied to everything new).
- **Log this feed:** a button on the card (hidden in the flush week, when there is nothing to mix)
  opens the Feed form with the numbered doses as the recipe, one line per product, so the timeline
  entry records what actually went into the can.

Pinned by `component_tests/feed_tests.rs` (numbered recipe handed over), `schedules_tests.rs` /
`move_row_swaps_one_place_and_stops_at_the_edges` and `e2e/src/32-feed-order.spec.ts`.

## 2026-11-27 — one cocogitto everywhere (D166)

### D166: devbox, both workflows and the host run cocogitto 7.0.0

The host's cargo-installed `cog` is 7.0.0 (dotfiles) while devbox,
`pr-check.yml` and `release.yml` pinned 6.2.0, so `just changelog`
produced different bytes on each side (D042 worked around the skew).
Now every side pins 7.0.0; the committed changelogs were regenerated once
with it (scope styling `(**scope**)`, dates from the tagged commit). The
musl tarball hash is still trust-on-first-use — upstream publishes no
checksum file (D162).

## 2026-11-27 — the story sums each device's unknowable hours (D165)

### D165: a day card names each device's total unavailable hours instead of flagging "partial"

The day card flagged the light line "unvollständig" (partial)
whenever the light history did not cover the whole day, and "wenige
Messwerte" (sparse readings) whenever a sensor covered less time
than the light. Neither said how much was missing, and both were
booleans for what is really a duration.

The day summary now sums, per device, the hours it did not observe —
the same way it sums the light-on hours — and the card shows each
device's total on its own: "18.0 h of light · 6.0 h unavailable",
then "Temperature 2.0 h unavailable · Humidity 5.0 h unavailable"
when a sensor dropped out. The rules:

- A device gets a figure only when it reported inside that day. One
  with no reading at all is not measured, and the card already says
  so another way ("Kein Licht erfasst", empty period averages).
- A sensor reading holds for one hour (`MAX_READING_GAP`,
  unchanged); the light holds until its next state. A gap shorter
  than three minutes would round to 0.0 h at the display's one
  decimal and is not reported.
- The dead-light stance (D159) now reaches the story too. It used
  to be ignored there, so a grow that reads dead plug hours as off
  still got a light gap; now a dead hour is dark, not unknown.

The per-period `sparse` flag left the wire with the booleans;
`Period` is averages only. `api_story` unit tests pin each rule,
and the story component test pins the rendered lines.

## 2026-11-27 — HTTP transport: compression, validators, cache policy (D164)

### D164: responses are compressed, every cache gets a validator, and nothing else is stored

D142 gave the hashed bundles a year-long `immutable` policy and
promised that every other file "still gets a 304 when nothing
changed". Nothing backed that promise: the backend set no `ETag` and
no `Last-Modified`, so each `no-cache` revalidation was a full
download (2.6 MB of wasm and 539 KB of ECharts on every cold load),
and nothing was ever compressed. Three changes close that:

- **Validators.** Every asset carries a strong `ETag` (the hash of
  its bytes; embedded files are hashed once at startup, disk-backed
  files on read) and answers a matching `If-None-Match` with `304`,
  under weak comparison as RFC 9110 prescribes for that header. The
  rendered shell gets an `ETag` of its own over the *rendered* page,
  so another ingress path is another page (its injected `<base>` and
  CSP differ) and revalidates to `200`, not `304`.
- **Compression.** `CompressionLayer` offers Brotli and gzip for
  everything above 32 bytes except `image/*` and `text/event-stream`.
  The wasm bundle goes from 2,635,856 to 829,811 bytes (−69 %),
  ECharts from 538,922 to 186,665. Deflate and zstd are left out: no
  browser asks for them that does not also take Brotli or gzip. The
  default quality is Brotli's (q11): about 0.4 s per fresh wasm
  response on an M1, nothing on a `304`; each browser pays it once per
  release thanks to the `immutable` policy.
- **Storage default.** Responses without their own `Cache-Control`
  (the whole API, the theme harness) get `no-store`; the photo, asset
  and index handlers keep their explicit policies. Nothing in the API
  is cacheable anyway — it is user data behind the ingress token —
  and the header makes that explicit for every future route.

HTTP versions: the listener is hyper-util's auto builder, which
accepts HTTP/1.1 and HTTP/2 prior knowledge (h2c). Browsers reach
the app through the Supervisor's ingress nginx (TLS terminates there,
  HTTP/1.1 to the add-on), so HTTP/2 to the browser is ingress's
  choice, not ours; a test pins h2c so a future server change cannot
  silently drop it. HTTP/3 would need an ingress that speaks it; the
  add-on only ever sees HTTP/1.1 or h2c from nginx.

Verified against the real bundle: `content-encoding: br`, `vary:
accept-encoding`, `etag`, and `304` with a `0`-byte body on
revalidation; `tests/ingress.rs` covers each path with the fixture
bundle.

## 2026-11-27 — the binary embeds the time zone database (D163)

### D163: jiff's bundled IANA database is compiled in — the scratch image ships no tzdata

Since D059 the backend has assumed `jiff` carries the IANA database
inside the binary. It never did: on Linux, jiff's default reads
`/usr/share/zoneinfo`, and the HA Alpine base shipped tzdata, so the
assumption held by accident. The `FROM scratch` image (D161) removed
the system copy, and from v0.21.0 every zone lookup failed closed:
`chart::phase_spans` served no target bands, the light staircase fell
back to UTC (two nights instead of eight in a week of 18/6), and story
days and Light Cycle times moved to UTC. The charts still rendered, so
nothing crashed — the bands just vanished.

`jiff` now enables `tzdb-bundle-always` (workspace `Cargo.toml`),
which compiles the full database into the binary (+270 KB on the
server build). The wasm frontend already used the bundled copy on wasm
targets, so both sides now resolve zones from the same snapshot.

Alternatives rejected: copying tzdata from the builder stage (another
moving part in the image, and the two sides could disagree); `TZDIR`
(nothing to point at). The embedded database is frozen at the jiff
release, which suits a grow diary; bumping jiff refreshes it.

Verification: the published v0.21.0 binary and the fixed binary ran
in a bookworm container with `/usr/share/zoneinfo` deleted, against
the same mock HA. Old: `bands 0`, `nights 2`. New: `bands 2/4/16`
(temperature/humidity/vpd), `nights 8`, identical to a host with
tzdata. No automated image test guards this; after an image change,
open a chart and check the bands.

## 2026-11-26 — supply-chain gates: pinned tool hashes, scanned and signed images (D162)

### D162: images are scanned and keyless-signed; tool downloads are hash-verified

Four gaps from the threat model closed in one pass (R4, R9, and the
new R10):

- **Tool downloads are hash-verified.** Trunk, wasm-bindgen, just,
  vale, gitleaks and cocogitto are downloaded by version over HTTPS;
  each step now records the sha256 from the upstream checksum file next
to the version and runs `sha256sum -c` before extracting. A mismatch
  fails the build, so a hijacked release asset cannot reach the
  toolchain. cocogitto publishes no checksum file; its hash is
  trust-on-first-use and the comment says so. The downloads use
  `curl -f` so an HTML error page is never hashed as if it were the
  archive. The `taiki-e/install-action` tool installs already verify
  checksums and artifact attestations themselves.
- **Images are scanned.** Trivy runs on each pushed per-arch digest
  (HIGH/CRITICAL, fixed only) and fails the job on a finding. The only
  exception is `.trivyignore` DS-0002: the app stage is `FROM scratch`
  with no `USER`, because the Supervisor runs app containers as root
  and owns `/data` as root. A scratch image has no OS packages, so the
  scan's real job is to catch the day a base image or a bundled
  runtime returns.
- **Images are signed.** cosign keyless (Sigstore): the GitHub OIDC
  token becomes a short-lived Fulcio certificate, the signature lands
  in Rekor. Both the per-arch digests and the merged multi-arch index
  are signed, and each job verifies its signature against the pinned
  identity — `https://github.com/PurpleBooth/leaflog/.github/workflows/image.yml@<ref>`
  from `https://token.actions.githubusercontent.com` — so a broken
  signing setup fails in CI rather than at the user's end. The
  identity is the *called* workflow's `job_workflow_ref`, so it is the
  same whether `image.yml` is pushed directly or called from
  `release.yml`. A caller can only narrow a called workflow's
  permissions, so `release.yml` grants `id-token: write` itself. We
  don't use the HA builder actions (they can sign too); the Supervisor
  does not check signatures today, so this is a verifiable trust anchor
  for users, not a gate.
- **An SBOM is attached.** `build-push-action` attaches an SPDX SBOM as
  an attestation next to the SLSA provenance it already produced.
- **npm trees are audited.** `npm audit --audit-level=moderate` runs for
  `e2e/` and `crates/leaflog-frontend/charts/` in CI; Dependabot now
  covers `cargo` and both `npm` trees as well as `github-actions`.

Users verify an image with:

```
cosign verify \
  --certificate-identity 'https://github.com/PurpleBooth/leaflog/.github/workflows/image.yml@refs/tags/v0.22.0' \
  --certificate-oidc-issuer 'https://token.actions.githubusercontent.com' \
  ghcr.io/purplebooth/leaflog@sha256:<digest>
```

## 2026-11-26 — scratch app image: no base, no s6 (D161)

### D161: the final image is `FROM scratch` — a single static binary, no s6 overlay

The HA Alpine base and its s6-overlay longrun service bought a shell,
bashio, and CA certificates that Leaflog never uses: the
backend is a static musl binary with the frontend embedded (D003),
talks plain HTTP to `http://supervisor` on the internal network
(reqwest has no TLS feature), and reads no system time zone data (D163
makes that true). The s6 run
script only re-exported defaults the binary already derives
(`LEAFLOG_PORT=8099`, production mode from `SUPERVISOR_TOKEN`), and
`with-contenv` existed to lift the Docker env into s6 — with a plain
entrypoint the process env is already there. Stage 3 is therefore
`FROM scratch`: the binary, the `io.hass` labels (we build outside the HA
builder actions, so the labels are ours to set —
apps/guides/dockerfile/#labels), and `ENTRYPOINT ["/leaflog-backend"]`.
`config.yaml` drops `init: false`: per the app docs, an image without
s6 keeps the default `init: true`, so Docker's init process forwards
SIGTERM (as PID 1 the bare binary would ignore it) and reaps zombies.
Supersedes the pinned-base half of D007 — the in-container musl build
stays; spec §7 and the threat model follow. Supply-chain win: the app
stage has no third-party layers at all, only the pinned Rust builder
stages remain.

---

## 2026-11-26 — two release profiles: size for wasm, speed for the server (D160)

### D160: `[profile.release]` optimizes the wasm bundle for size; `[profile.server]` maximizes the backend

The HA image ships two release artifacts with opposite cost models.
The frontend wasm is downloaded on first load, so `[profile.release]`
(Trunk builds `--release`) optimizes for size: `opt-level = "s"`, lto,
`codegen-units = 1`, `debug = false` — measured 4.15 MB → 2.64 MB
(−36 %). The backend binary ships inside the image and never pays a
download cost, so the container builds it with `cargo build --profile
server` (leaflog/Dockerfile): `inherits = "release"` overridden to
`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `debug = false`
— max optimization, size secondary (the Dockerfile strips it, D009).
`'z'` was not chosen for wasm: beyond `s` it starts to nibble at panic
formatting and unwind tables — not worth the last ~5 %. The `strip`
ban on the wasm profile and the wasm-bindgen constraints stay as
D009 says. No `panic = "abort"` on the server: unwinding keeps a
panicking request handler from taking the whole process down.

---

## 2026-11-24 — a dead plug light can count as off (D159)

### D159: unavailable counts as off, per grow

Some plug lights cut their own radio when switched off, so the bound
light entity reports `unavailable` (or `unknown`) exactly across the dark
stretch. Without help, the dropped states leave the last reading holding
through the gap — the chart staircase stays lit, the observed cycle
learns inflated hours — and the coach's live-state resolution falls
through to snapshot and schedule, which read day.

The fix is a per-grow stance, not a global setting: a boolean on the grow
record (`light_unavailable_as_off`, V23, default off) surfaced as a
toggle on the light binding row — present only when a light entity is
bound, so the premise is visible exactly where it applies. When on, every
interpretation site for the bound light's history or state — `parse_value`
for the chart staircase and observed window, `light_state_is_on` for the
coach's live/snapshot resolution — reads `unavailable`/`unknown` as
lights-off instead of dropping it. The coach stops at a dead live entity
(no snapshot/schedule fallthrough) because the dead state is now a
reading, not an absence. Everything derived re-runs on read, so flips
apply retroactively over the whole 72-hour window; the bindings PUT
invalidates the observed cache (D102) alongside. Picker saves re-send the
flag unchanged; the bindings GET/PUT payload grew a sibling field next to
the map instead of a new endpoint. The drift tile stays honest:
bindings health still reports the entity dead — the stance says what the
death means, not that it didn't happen.

No debounce: HA-restart blips also read dark under the stance, and the
whole-hour rounding in the observed window absorbs such slivers (the
cost of honesty is a few dark minutes, never a lit night).

---

## 2026-11-24 — tracing is the logging mechanism, on both sides of the wasm bridge (D158)

### D158: one logging facade, two subscribers

`println!`/`eprintln!` scattered through the backend and silent frontend
failures get one mechanism: the `tracing` macros everywhere, with a
target-specific subscriber on each side of the wasm boundary. The backend
initialises a `tracing-subscriber` fmt subscriber on stdout (HA Supervisor
captures container stdout; `RUST_LOG` overrides the info default). The
frontend installs `wasm-tracing` (maintained fork of `tracing-wasm`) at
`INFO` in the wasm start entry, mirroring the same events into the browser
devtools console — it pulls only tracing-subscriber's lean `registry`
feature, so the bundle cost stays small. The `migrate status`/`apply` CLI
output stays `println!`: that is the command's answer, not a log. Frontend
logs only the failures the UI's error buckets hide (transport and parse,
status 0).

Every HTTP request also gets a `tower-http` `TraceLayer` — the outermost
router layer, so connection-gate rejections (403) are logged too. It emits
one `INFO` line per request (method, path, status, latency) with the
defaults bumped to `INFO` since spans are invisible under the global info
filter at `DEBUG`. Headers are deliberately never logged: the Supervisor
token rides the `Authorization` header of every ingress request.

---

## 2026-11-24 — diary membership is calendar-correct (D157)

### D157: an entry dated later today still renders on its day

The story page clipped each day's membership window at `now`
(api_story.rs), so an entry whose wall clock was still ahead vanished
from the page. Phase picks stamp noon of the pick date (D073), so a
pick recorded before 13:00 local was invisible for hours — the grow
page's diary showed nothing while the phase badge and forecast had
already moved. The specs hit this whenever they ran before 13:00
(three failures overnight, passing again after noon). The fix drops
the clip for actions and photos: membership is calendar membership,
and an entry the grower dated within a day belongs on that day's card
even while its stamp lies ahead. Only the environment summary stays
clipped at `now`, because sensors cannot observe the future — such a
card shows the entry plus the usual "no data" hint. Entries dated
tomorrow or later stay off the page (pages walk back from tomorrow).

---

## 2026-11-23 — second audit batch (D154–D156)

### D154: a settings screen instead of unreachable settings

Seven backend settings had no control: language, display time zone,
snapshot retention, photo warning size, automatic light logging,
notifications and quiet hours. Two of them switched behaviour on by
default (`auto_log_ha_events`) or could never be switched on
(`env_alert_notifications`). The options schema could not hold them
either: the app has no add-on options left (`log_level` was never read
and is gone). One page under `/settings`, linked from the main
navigation, loads `GET /api/settings` once and saves all seven keys in
one `PUT`. Unset keys are sent as `null`, so the backend defaults apply
and the page shows them in the hints. `onboarding_dismissed` is not this
page's key and is never sent. The server rejects wrong value shapes
(`setting_shape_ok`, api.rs), so a bad hand-crafted body writes nothing.

### D155: contrast floors on the muted and status tokens

The light theme's muted text (`text-base-content/60`) measured 3.95:1 on
paper and 4.08:1 on cards, below the WCAG AA 4.5:1 the product
promises. The token floor is now 70% everywhere text is muted, including
`.facts dt`. The dark theme's error token moves from `#ef5350` (4.4:1 on
cards) to `#f26d6a`. The Gantt today-label drops marker-red (3.6:1 on
dark cards) for the error token and grows from 0.65rem to 0.75rem; the
marker line itself stays marker-red. Gantt bars fill at 30% instead of
55%: a bar sits on its range band (18% fill), so the effective fill is
43%. At 45% the germination, seedling and drying labels computed to
4.05:1, 4.40:1 and 4.25:1 on dark cards; at 30% every phase clears 5.2:1
in dark and 8:1 in light.

### D156: touch targets and reduced motion live in the stylesheet

Most actions on the grow page are `btn-sm` (32px) and the small
checkboxes are 20px. A `@media (pointer: coarse)` rule in
`tailwind.css` gives `.btn-sm` and `summary` a 2.75rem minimum height and
`.checkbox-sm` 1.5rem boxes, so mouse users keep the dense desktop
rhythm and thumbs get the 44px the navigation already carries. Inline
links stay as they are (WCAG 2.5.8 exempts them). A second rule shortens
every CSS transition and animation to 0.01ms under
`prefers-reduced-motion: reduce`; charts already render without
animation. The type ramp (1rem, 1.05rem, 1.25rem, 1.35rem) stays as
DESIGN.md defines it: the detector's 1.25-step target is a heuristic,
the ramp is a recorded choice ("deliberately modest").

---

## 2026-11-22 — Home Assistant display units (D153)

### D153: follow Home Assistant without changing stored values

Leaflog takes its display units from Home Assistant, not the browser
locale. Forms use the same units as displays. Use metric, including °C,
until Home Assistant reports its preference. Keep the last known setting
through a disconnect. Feed charts keep their per-litre dose units so
entries match the source charts (spec §4.6). Measurement exports, when
implemented, stay metric.

Read a sensor’s own unit before converting its temperature to Celsius.
New diary snapshots mark normalized temperatures as °C. Older temperature
snapshots without a unit are omitted rather than guessed.

## 2026-11-22 — one local-day grow story (D152)

### D152: timeline, plants and photographs become one paginated diary

The grow page now presents one local-calendar-day story rather than separate
timeline, plant and photo sections. Each day carries its phase, notes and
actions, independent photographs and day/night environmental summaries. A
plant filter retains grow-wide context while filtering plant-specific items.
Photographs accept their own timestamp and any number of plant associations;
V21 stores those associations in `photo_plant`. Ordinary action and photo
timestamps remain separate inputs.

The API reads seven-day windows with an exclusive local-date cursor. Entries
older than the grow are available through that cursor without inserting empty
days. Calendar comparisons retain fractional seconds, so a fresh entry cannot
fall beyond the current instant; sensor aggregation still uses whole-second
windows. Sparse or missing observations stay explicit; light-state periods
classify available measurements rather than inventing values for gaps. Home
Assistant numeric `lu` history timestamps are normalized alongside RFC 3339
timestamps, fixing both story and chart history parsing.

Lint exceptions: `story.rs` allows `too_many_lines` for two declarative
Leptos day-card composition functions. `grows.rs` allows
`needless_pass_by_value` for a timezone retained by a Leptos view closure.
The finite, bounded numeric timestamp conversion in `core/chart.rs` allows
`cast_possible_truncation` because discarding fractional seconds is intended.
These exceptions accompany existing declarative-view exceptions in that file.

## 2026-11-22 — the hash-length gate accepts what Trunk emits (D151)

### D151: the content-hash classifier stops assuming 16 hex digits

D142 keys the cache policy off the filename, and both the backend
classifier and the e2e spec asked for a 16-digit hex segment. Trunk
does not produce one. It formats a 64-bit seahash with `{:x}`, which
drops leading zeros, so the segment is 1 to 16 digits.

This build's bundles came out at 15 digits:
`leaflog-frontend-9825778351509dd.js` and its `_bg.wasm` sibling. The
CSS landed at 16 and passed. A probe against the running backend
showed the consequence: both bundles answered `cache-control:
no-cache`, so every page load revalidated 3.4 MB of wasm and 72 KB of
JS instead of reusing them.

That is the opposite of the intent, and it is a live defect rather
than a test artifact. Only the stylesheet was getting the year-long
immutable policy.

The gate is now `>= 10` hex digits. Anything shorter is a word, not
a hash: real names in this repo and in Trunk's own docs run 15 to 16
digits. The e2e regex matches `{10,16}` for the same reason, and both
sides gained the 15-digit names this repo actually shipped so the
regression is pinned by a real value.

## 2026-11-22 — the ⚠ mark actually reads as a warning (D150)

### D150: element defaults move into `base`, the mark gets a contrast-safe colour

A bare `a:not(.btn) { color: var(--color-primary) }` in `tailwind.css`
was unlayered. Unlayered CSS outranks every `@layer`, so it beat not
only daisyUI's components but Tailwind's utilities on any non-button
anchor. Two visible consequences, both reported from a screenshot
rather than by a test:

- `.link-warning` never painted. The ⚠ mark on a dead env tile
  rendered in the primary green (`#2e7d4f`), not amber.
- `.font-bold` never applied to it either. The mark had been
  rendering at weight 500 the whole time.

The three element defaults (`a:not(.btn)`, its hover, and the shared
`:focus-visible` outline) now sit in `@layer base`, where an element
default yields to both components and utilities. That is the layer's
purpose; the old placement made a default act as a hard override.

Fixing the layer exposed a second defect it had been masking.
`--color-warning` is a **fill** colour: daisyUI pairs it with the
near-black `--color-warning-content` so text sits *on* the amber,
never *in* it. As text, `#ff9800` measures 2.16:1 on white, far under
the 4.5:1 a 12px glyph needs. The mark therefore no longer uses
`.link-warning` at all. It carries a repo-owned `.dead-mark` in
`@layer components`, colouring itself with
`color-mix(in oklab, var(--color-warning) 52%, var(--color-base-content))`.
Mixing the amber toward the theme's ink keeps the warning hue and
clears contrast in both shipped themes — measured in the browser at
**5.32:1** light and **10.70:1** dark.

The mix reads the semantic variables, not literals, so an adopted HA
theme recolours the mark with everything else (theme.rs maps HA's
warning/ink onto these slots). A fixed ratio cannot promise 4.5:1 for
*any* third-party palette — a muted `#eab308` on `#f3f4f6` still lands
near 3.9:1 — but it clears the shipped pair with room and stays on the
warning hue everywhere. Falling back to plain `var(--color-warning)`
under `@supports` covers engines without `color-mix`.

Scope: the only other non-button anchor is a `span.link` inside the
bind affordance, and no other `<a>` carries a daisyUI component class,
so the re-layering reached this mark and nothing else. Roughly 36
other unlayered rules remain in `tailwind.css` (`body`, `h1`-`h4`,
`.facts`, `.statband`, `.gantt*`, `.feed*`); they are element and
repo-owned class rules whose current precedence is deliberate, so they
stay as they are.

e2e spec 07 selected the mark by `a.link-warning`; it now selects
`a.dead-mark`, which is the honest selector — it names what the mark
is, not which daisyUI fill colour it borrows.

## 2026-11-22 — the dead-binding mark rides the caption line (D149)

### D149: tile labels and the ⚠ mark share one line

The tile was a CSS grid, so every child took a row of its own: the
caption, then the mark, then the value, then the band. The mark read
as a stray glyph floating between two lines instead of an annotation
on the caption. It now sits beside the caption, on the caption's
line.

The tile div becomes a wrapping flex row (`flex flex-wrap gap-x-1
gap-y-0.5`) instead of `grid gap-0.5`. The caption keeps its content
width and the mark follows it in the flow; the value and the band
spans carry `w-full` to hold their own lines, which preserves the
vertical rhythm. `gap-x-1` replaces the mark's own `ml-1`: one gap
for the pair, not a margin on one of them.

DOM order is untouched (caption, mark, value, band), so the `view!`
tree, the `following-sibling::span[1]` / `following-sibling::a[1]`
locators in e2e specs 07/08/18 and the dead-entity lookup all keep
working unchanged. A narrow tile still wraps the mark to its own
line, which is the old rendering, so the change degrades backwards.

Known and not fixed here: the mark paints in the primary green, not
the warning colour. The unlayered `a:not(.btn)` rule in
`tailwind.css` beats daisyUI's layered `.link-warning`. That defect
predates this layout change and stays separate from it.

## 2026-11-22 — set phase moves into the quick-add menu (D148)

### D148: the phase picker becomes a quick-add chip

The grow page carried its own little "Phase festlegen / Wann" form
under the forecast heading. It is gone; **Set phase** is now the last
chip in the quick-add dialog's Milestones group, with the signpost
glyph. Picking it does not open the action form: it closes the dialog
and opens the phase card under the grow header — the same select
(phase), date (when, pre-today) and Record-phase submit, sharing the
picker's existing signals and `save_pick` path (D073 semantics
untouched: Flowering → flip, Drying → harvest, others → phase-change
entry, optional backdate, forecast re-anchor).

Why: the phase pick is an entry like any other, and every other entry
starts from the same dialog — one menu teaches one loop. D122 kept
`PhaseChange` out of the picker because only the forecast/phase UIs
created it; that rationale ended when the phase UI became a pick
itself. The card keeps its own form id (`#phase-picker`) and
`set_phase_hint` line; the timeline keeps the generic "Phase change"
caption while the chip reads "Set phase" (`picker_label` override).
Tests: the dialog taxonomy is 17 chips (component + e2e), the phase
e2e flow goes through the dialog, and the landing check asserts
`#phase-day` instead of the picker form.

Lint exception logged: `icon_for` now always returns `Some` for every
pickable action, and carries
`#[allow(clippy::unnecessary_wraps)] // the Option keeps the call
sites' map() shape stable; see docs/DECISIONS.md` to keep the call
sites unchanged.

## 2026-11-22 — navigation rework: bench bar, footer, no Home page (D147)

### D147: the menu, page order, navigation and footer rework

> Superseded in part by D202: `/` is now the Grows page (Grows · History
> merged), and the History link is gone.

The four-item nav (Home · History · Grows · Schedules) is replaced by a
**two-row bench bar**: the brand wordmark — leaf mark plus "Leaflog" —
becomes the home link inside the document's `h1`, and a full-width link
bar beneath it carries the three sections in use-frequency order
(**Grows · Schedules · History**). The `Home` component is deleted:
`/` remains the landing (newest active grow's dashboard), and the
no-grow fallback now renders `GrowsPage` directly, which carries the
onboarding wizard in its empty state (the wizard's own restart card
still covers the dismissed-but-no-grows case, spec §4.12). The
declared rationale: users land in their grow, not on a brochure page;
first-run onboarding belongs where first-run users act — the Grows
list; and the landing double-render of the wizard + marketing card
made `/` the slowest page for the users who needed it least.

A **quiet footer** is added to the app shell: hairline top rule, the
wordmark, a version stamp parsed from the `GET api/health` payload
(`health_version`, tolerant parse, native-tested in `api.rs`), the
live backend status dot with `aria-live`, and the localised
local-first privacy line (`page.footer_privacy`, EN + DE). The health
card's `<details>` payload and the read/network error strings are
gone with the card — diagnostics beyond the status dot belong to the
HA add-on page. `grows.back_home` and the spike page's home link are
dropped: the bench bar owns navigation. The stale
`screenshot: M2` home copy keys (`home_heading`, `home_intro`,
`home_privacy`, `health_heading`, `health_details`,
`health_read_error`, `health_network_error`, `nav.home`) are deleted
from both catalogs. DESIGN.md Navigation/Layout sections updated to
describe the bench bar and footer. E2e specs 01, 03 and 25 updated;
locale parity is enforced at build time as before.

## 2026-11-21 — per-tile dead-binding marks (D146)

### D146: the drift banner becomes a per-tile warning mark

The grow page's "No data: … — rebind it on the grow edit page"
banner (D058's rebind affordance, spec §4.1's drift truth) was a
page-wide alarm for what is usually one dead sensor. The banner is
gone; a dead bound role now marks **its own tile**: a small ⚠ link
after the caption, `title`/`aria-label` carrying the full localised
hint "No data: {{entity}} — rebind it on the grow edit page"
(catalog key `env.dead_binding_hint`, EN + DE), `href` the grow edit
page. The value still reads "—"; the chart card keeps its degraded
banner; the backend wire (`BindingStatus.available`) is unchanged.

One mark per dead tile replaces one banner for all of them: with
two dead bindings the page now shows two quiet marks instead of one
loud strip. The VPD tile takes no mark — it derives from
temperature + humidity, and those two carry the explanation.
Unbound roles stay the not-measured card's word ("Not measured"),
not dead data. Healthy grows render no marks at all, at load or
after load (spec 07's inversion regression, reworded).

Cleanup riding along: `EntityIdChip`, its `.entity-id` CSS and the
locale keys `no_data_prefix`/`rebind_intro`/`rebind_link` existed
only for the banner and are deleted; the long-id truncation story
(D058's chip rows, ticket 10's e2e spec 09) goes with them — the
mark's accessible name holds the full id, no chip renders it. The
lookup lives as a pure fn `live::dead_entity(&bindings, role)` with
a native unit test; e2e spec 18 pins mark text, aria-label, href and
the edit-page navigation.

## 2026-11-21 — audit-driven hardening batch (D145)

### D145: the eleven audit findings — retention floor, refit on edit/delete, settings allow-list, photo bomb + cache headers, language override, and the nice-to-haves

A code audit reported eleven findings; all are fixed in one batch.

**Retention floor (must-fix).** `snapshot_retention_months = 0` was
stored verbatim and turned "keep 0 months" into "delete everything
older than now": the weekly prune would have wiped all history except
the protected keep-sets. `retention_months` now floors at
`MIN_RETENTION_MONTHS = 1`; the setting stays user-editable above
that.

**Refit on edit/delete (must-fix).** `create_action` re-fits the
feeding plan when the timeline moves (flip, phase pin, harvest,
ADR 0004), but `update_action` and `delete_action` did not: a note
re-typed into a flip, or a flip deleted, left the plan fitted to the
old boundaries. Both paths now call a new `refit_after_edit`, which
mirrors `fit_grow` but **clears** the plan (new
`store::feeds::clear_plan`) when the forecast no longer completes —
deleting the last flip makes the veg phase open-ended, and a stale
flower-shaped plan must not survive that. Tests pin the edit→refit,
and the delete→clear round trips.

**Settings allow-list.** `PUT /api/settings` accepted any JSON keys;
unknown keys (like the legacy `tds_scale`) landed in the store as
dead data. It now rejects unknown keys with a 400 listing the known
keys; the test's legacy keys were replaced with live ones.

**Photo decode bomb (R1).** A small PNG whose header declares huge
dimensions asked the decoder for `width × height × 3` bytes before
any size check. `decode()` now reads the header-declared dimensions
first (`ImageReader::into_dimensions`) and rejects an edge above
8000 px with a 400 before the decoder allocates. Tested with a
57-byte header-only PNG declaring 100000×100000.

**Photo cache headers (R2).** Originals carried no `Cache-Control`,
so grow photos could land in a shared machine's browser disk cache.
Originals now send `private, no-store`, thumbnails
`private, max-age=86400` (small, low-detail, but still private).
Threat-model rows TM1.6, TM5.4 and the R2 open item are closed.

**Language override wired.** `settings.language` was stored but read
by nobody; the UI followed only the HA user language (SPEC §5.3
promises a manual override). `GET /api/locale` now prefers the
settings override, falling back to the HA user language as before;
the override can be cleared with `null`.

**Nice-to-haves.** The bridge reuses one `reqwest::Client` (the
socket task's REST config is bundled into a `SocketRest` struct to
stay within clippy's argument budget). Light auto-log entries debounce
per entity+state for 60 s — an on→off→on still logs each transition
once, but a flapping relay no longer writes a line per event. Entity
bindings are validated against HA's `domain.object_id` grammar at the
boundary. A `sensor_snapshot(captured_at)` index (migration V20)
saves every chart view from a table scan. The stale R7 threat-model
row ("no cargo-deny in CI") was corrected — it has been in `just ci`
and the workflow for some time.

---

## 2026-11-21 — attribution sentence and photo upload placement (D144)

### D144: the fitted-plan attribution is a short label:date line and photo uploads ride the quick-add Foto form

Two follow-up trims to the feeding/photo surfaces.

The fitted-plan attribution rendered a full sentence — "Fitted from
„Standard" on 2026-11-21. Re-fits automatically when phases change." —
whose second half restated what the schedule header already says.
Replaced by a single short line "Fitted: 2026-11-21"
(`schedules.fitted_on`); `fitted_from` and `refit_auto` are gone from
both catalogs. The date stays the fitted_at prefix, so the line is
locale-neutral in shape: only the label translates.

The grow page carried a standalone photo-upload fieldset next to the
gallery while the quick-add Foto chip logged an entry without it —
two photo surfaces, one of them invisible in the logging loop. The
fieldset is gone; the Foto quick-add form gains the file input.
Saving posts the timeline entry first and the staged files second,
linking them via the upload API's existing `action_log_id` field so a
gallery photo names the entry that logged it. Staged files are cleared
when another chip is picked — a later Water entry can never upload a
stale selection — and after every save. A failed upload leaves the
entry saved with the error surfaced (the photo can be re-uploaded)
and only clears the form error when the upload did not fail. The
gallery itself stays on the grow page.

Guardrails: component test asserts the short attribution; e2e spec
`04-photos.spec.ts` pins the Foto-chip round-trip (entry + gallery +
survives reload) and the absence of a standalone upload fieldset.

---

## 2026-11-21 — feeding-section layout containment (D143)

### D143: the feeding section caps its track, shrinks its cards, scrolls its table and keeps the prototype's dose-list metrics

The feeding section rendered two defects on small screens. The
section's single grid track was implicit, so it sized itself to the
max-content of its widest child — the fitted plan table, ~945 px —
and the whole page panned sideways on a phone. And the This-Week list
ported the approved prototype's `gap: 0.375rem 1.5rem` as `gap-1`,
losing the 1.5 rem column gap and the dashed rule per product row;
with multiple products per row a dose sat 4 px from the next
product's name and read as that product's dose.

Fix, all in `feed.rs`: the section root uses an explicit
`grid-cols-[minmax(0,1fr)]` track capped at the container width. Both
cards carry `min-w-0` (a daisyUI card is a flex column, so its items
need the zeroed minimum to shrink below the table's content width).
The table scrolls inside the card via `min-w-0 overflow-x-auto` with
the product column `sticky left-0` on `bg-base-100` so rows stay
identifiable. The This-Week list restores the prototype metrics
(`gap-x-6 gap-y-1.5`, dashed `border-b` per row, `text-sm`). The
column minimums of the schedule editor (`min-w-40`/`min-w-[4.5rem]`)
apply here too, so numbers stay readable while scrolling. The schedule
editor's identical table already scrolled correctly, which located the
mechanism in the section wrapper, not the table.

Guardrails: component test `feed_section_layout_containment_and_this_week_metrics`
pins the classes; e2e spec `29-feed-plan.spec.ts` pins no page-level
overflow at phone and tablet widths, in-card scrolling with the sticky
product column, and the computed prototype metrics (dashed rule, 14 px
rows, 24 px/6 px gaps).

---

## 2026-11-21 — asset cache policy (D142)

### D142: content-hashed bundle files cache forever, every other static file revalidates

The backend served every static file with no `Cache-Control` at all.
A browser then applies its own heuristic freshness to `index.html`,
which names the content-hashed bundle. After an app update the shell
could stay cached and keep loading the previous release's hashed JS,
CSS and wasm — so the app looked like it had not been updated. The
v0.15.0 history-page de-jank was verified present in the published
image (the binary inside `ghcr.io/purplebooth/leaflog:0.15.0`
contains `.facts--single` and the single-column accuracy list) and
still rendered as the old layout on a real Home Assistant box.

The policy is a property of the filename, not of the directory:

- A name carrying a long hex segment (`tailwind-92ceaeb8….css`,
  `leaflog-frontend-393f9ea0…_bg.wasm`) is content-addressed: Trunk
  derives it from the bytes, so that name can never mean anything
  else. `public, max-age=31536000, immutable`.
- Every other name (`index.html`, `echarts.js`, `favicon.ico`) is
  reused across releases. `no-cache`, which means "revalidate before
  use" — the browser still gets a 304 when nothing changed, so the
  cost is one conditional request, not a re-download.

The shell is set explicitly rather than left to the fallback, because
it is the file that names the bundle: a stale shell is the whole bug.
`e2e/src/28-asset-caching.spec.ts` pins both halves, and
`app::tests::hashed_bundles_are_immutable_and_everything_else_revalidates`
covers the classifier including the `_bg` suffix Trunk puts after the
wasm hash.

## 2026-11-21 — history-page bands and the data primitives (D141)

### D141: the history page's stacked bands share one width, and the chip/fact/card-title recipes become components

The history page stacked three different column grids: a
full-width stat band, a two-column accuracy list and a three-column
aggregate row. The bands' left and right edges therefore did not
line up, and because the accuracy list and the aggregate row were
both flush to the same baseline, two rounded card corners met with
zero gap — the dark funnel Billie screenshotted.

The accuracy list is now one column (a grow's accuracy card carries
one fact until a flip or a harvest is logged, so a half-width card
left the row empty) and the aggregate row sits `mt-4` below it, which
restores the 16px rhythm the other bands already had. One card that
reports one fact also needs `FactGrid single` — `.facts` is
`repeat(auto-fill, minmax(10rem, 1fr))`, which is right for a set of
measurements and wrong for a single one: the caption and value were
crammed into a 10rem gutter and wrapped to three lines while the
rest of a 1112px card sat empty. `.facts--single` is
`minmax(0, 1fr)`.

The repeated data markup is now four components in `ui.rs`: `Chip`
(`badge badge-ghost`, plus an optional extra class such as
`badge-sm` and an optional `id`), `Fact` (caption over value, with
an optional `testid` so the e2e and component tests keep their
hooks), `FactGrid` (`dl.facts`, or `facts facts--single` for the
one-fact case) and `CardTitle` (the `h3.mt-0` opt-out D138
requires). They replace 15 badge spans, 14 `dt`/`dd` pairs and 8
`mt-0` headings across `history.rs`, `grows.rs`, `feed.rs`,
`schedules.rs`, `bindings.rs`, `onboarding.rs` and
`light_cycle.rs`.

Left raw on purpose: the `badge-primary badge-outline` variant
(a ternary, not a recipe), the env-strip's `badge` on an `<A>`
(a link, not a chip span), and the `overflow-x-auto` table wrapper
(three sites, but each table differs). 75 component tests total.

## 2026-11-21 — component tests and the shared field/button components (D139–D140)

### D139: the frontend gets browser-run component tests via wasm-bindgen-test, downloaded with pinned SHA-256 gates

The crate has native unit tests for pure logic and Playwright e2e for
whole-stack flows, but nothing rendered one component in its states —
with data, without, error, loading — and asserted on the
colors-and-classes contract between those extremes.

`just test-wasm` compiles `leaflog-frontend` for wasm32 and runs the
new `src/component_tests/` suite in headless Chrome (Chrome for
Testing + the matching ChromeDriver, plus the wasm-bindgen CLI, all
downloaded on first use into the gitignored `wasm-test-tools/` with
the same pin-and-sha256-gate pattern as the daisyUI bundles).

The tests mount components with `leptos::mount_to` into throwaway
containers. `fetch` goes through an installed per-test matcher chain
(newest install wins, so concurrent tests answer their own URLs).
The locale pins to `en` by defining `navigator.language(s)` before
the i18n provider initializes. ECharts is mocked with a small
`window.echarts` stand-in that appends an `<svg role="img">` the
chart code can label. The recipe skips with a notice on machines
where the downloads fail; the CI e2e job runs it unconditionally,
so the gate is enforced.

Two harness findings shaped production code. `/schedules/new`
rendered an empty product grid because its seed ran in a load effect
whose else-branch could never fire (loading starts `false` for new
schedules — the seed is now eager). And `ArmConfirmButton` taught
that a plain `if` in a component body never re-runs, so armed/
disarmed swaps need a reactive render closure.

### D140: the repeated field and arm/confirm markup collapses into `ui::Field`, `ui::NumberField`, and `ui::ArmConfirmButton`

The same `<label class="fieldset"><span class="fieldset-label">`
wrapper had drifted into 39 call sites across nine files, the
number-input plus parse-and-write draft plumbing existed twice
(`grows.rs::num_field`, `history.rs::weight_field`), and the delete
arm/confirm button pair existed twice in `schedules.rs`.

The three shared components in `ui.rs` own that markup
byte-identically; `NumberField` takes its draft accessors as closures
(`read`/`write`) and an optional `display` formatter (an `Arc<dyn Fn>`
so the component avoids a second generic slot). It prefills via the
reactive `value` attribute: `prop:` never applied an initial value in
the component-test harness, and the attribute path is the one the
browser exercises.

The dashboard's five env-strip tiles became a local `EnvTile`
(band footnotes ride along as an optional prop). Deliberately not
extracted: badge chips (variants differ per context), the `dl.facts`
blocks (three heterogeneous sites), and the entity selects (their
role loops already share `Field`).

**Completion pass (same decision, 2026-11-21):** the initial commit
adopted `Field` at only four call sites; the migration now runs to
saturation. Every labelled input, select and textarea in
`grows.rs`, `history.rs`, `onboarding.rs`, `schedules.rs`,
`chart.rs` and `light_cycle.rs` renders through `Field` (25 more
sites; the remaining raw `fieldset`s are the bare file input, the
dimmable checkbox row and the appearance `legend` fieldset, which
have different intent). `Field` gained optional `title` (the
light-cycle per-phase provenance tooltip) and `class` (the
`col-span-full` notes textareas) props; `NumberField` gained
`maximum` and `placeholder` (veg weeks 1–52 "—", real watts min 0
"—"). Optional props are plain `&'static str` with empty-means-off
rendering, because typed-builder strips an `Option` prop and a
`view!` shim cannot forward `None` through it. Grow-form number
fields go through a local `grow_num_field` shim: type-annotated
closure parameters cannot appear inside `view!` attributes. New
tests cover `Field`'s title/class rendering and `NumberField`'s
max/placeholder attributes (70 component tests total).

**Review fixes (same decision, 2026-11-21):** the senior-dev review
of the saturation commit caught two real regressions, both now
fixed. First, `NumberField` bound its value with the `value`
*attribute*: once the user types into an input, the browser stops
following the value attribute (the dirty-value flag), so a rejected
entry (out-of-range, comma decimal) cleared the draft silently
while the box kept showing the rejected number. It binds via
`prop:value` — the property write repaints the box — and the D140
rationale that led to the attribute ("`prop:` never prefilled in
the component-test harness") was a harness limitation, not a
browser fact; the component test
`number_field_repaints_a_rejected_entry_as_cleared` pins the
behaviour (types `53` into a 0–52-guarded field and asserts the
box repaints empty). Second, the components took `label: String`,
captured once at build: `LocaleChain` resolves the locale
asynchronously after mount, so first-painted pages (onboarding)
could freeze pre-translation labels. All three components now take
`Signal<String>` and every call site derives with the tracked
`i18n.get_locale()` inside the closure — a snapshot `let locale =
i18n.get_locale()` does not re-run, and `td_string!` takes a locale
value and tracks nothing (only `t_string!` tracks the context).
`grow_num_field`'s min/max props switched from `Option<&'static
str>` to the plain empty-means-off `&'static str` the components
already used. 71 component tests total.

## 2026-11-20 — overview spacing rhythm (D138)

### D138: section rhythm lives in the document stylesheet, not in per-call margin utilities

Tailwind's preflight flattens headings, so the grow overview's
stacked blocks sat flush against each other: the group micro-labels
("Luft", "Wurzelzone") touched the chart grid below, and the
"Nicht gemessen" card touched the "Prognose" heading after it.
Rather than sprinkling `mt-*` on every junction, the document-level
`h3` rule (which already carries the heading sizes) also carries the
section rhythm: `1.5rem` above a section heading, `0.5rem` between
the heading and its own content. Headings that sit at the top of
their container (first child inside a card — onboarding steps, the
plant edit form, the bindings and light-cycle cards, the new-grow
form) opt out with `mt-0`. The group micro-labels keep their `mt-4`
and gain `mb-2` in `SectionHeader`, so a label breathes above its
card grid without drifting from it.

## 2026-11-20 — overview copy and layout trims (D136–D137)

### D136: the RH window rides under the RH tile as a band footnote, the way the VPD band rides under VPD

The strip spent a whole tile on a derived quantity the reader can act
on only together with the humidity reading it derives from. The RH
tile now carries the phase's RH window as a quiet footnote line
("band: 21–46 %" / "Bereich: 21–75 %", same register as the VPD band
footnote), and the strip is five equal tiles again. The
`env.rh_window` locale key is gone; the value itself is unchanged and
still computed by `rh_window()` in the core.

### D137: the overview's small static explainer sentences are deleted — titles and data stand alone

One review pass flagged every two-line "small static text" under a
title or chart as visual noise; all of them go, in both locales and
in the English wire fallbacks where they existed:

- **Lamp advice.** The "starting points — a PAR meter calibrates
  them" sentence leaves `advise_lamp`'s whys, and with it the
  `default_starting_points`/`starting_points` why codes leave the
  wire entirely (SPEC §4.7 amended accordingly). The frontend
  `lamp_why` assembly drops the matching arm.
- **Coach tips.** The VPD tip and the soil wet–dry tip lose their why
  sentences (wire `why` is now empty for both); the title carries the
  whole message. A tip with an empty why renders the title only — no
  empty paragraph gap. The other tips keep their whys.
- **Night shading.** The Air group's legend hint ("Shaded areas mark
  night periods.") is gone; `GroupLabel` drops its `night_hint` prop
  and `SectionHeader` drops the `hint` parameter entirely (it had no
  other caller).
- **Not-measured card.** The "no sensor is bound" explainer sentence
  is gone; the heading plus the per-role bind chips carry the story.
- **Gantt caption.** The "bars show the likely window" sentence is
  gone; `forecast_caption` now renders the bare day count
  ("65 / 141") under the chart, which still has the today marker and
  its tooltip.
- **Photo upload.** The fieldset label ("Upload photos (JPEG/PNG/
  WebP; EXIF/GPS stripped on store)") is gone; the file input stands
  alone (accept + multiple still constrain it).

## 2026-11-20 — adopted-theme colour serialization + chart tooltip/series fixes (D135)

### D135: adopted theme variables serialize as chart-safe sRGB; the chart probes reject colours the renderer cannot parse; the main line travels under a wire name

Three defects found together on an adopted-theme install (the built-in
hex themes never reproduced either one, so the chart e2e stayed green
while the product was broken):

- **Adoption format.** D100 pinned the inline overrides as
  `oklch(...)` custom properties. The CSS engine wears oklch happily,
  but the ECharts/zrender colour parser handles only named colours,
  hex and `rgb()/rgba()/hsl()/hsla()` — everything else silently
  paints nothing, so under every adopted theme the accent-stroked
  marks (data line, Target Band, scatter dots) vanished while
  shading, grid and tooltips kept rendering. The overrides are now
  written as comma-syntax `rgb()`/`rgba()` (`rgb_string` in
  `leaflog-core::theme`, channels clamped and rounded to CSS
  integers): sRGB is the lowest-common-denominator every consumer
  understands. `rgb_to_oklch` stays — the scheme detection still
  derives dark/light from the page background's oklch lightness.
  This amends D100's serialization sentence in place; everything else
  in D100 stands.
- **Probe hardening.** `theme_look`'s computed-style probes now
  reject anything outside the renderer's colour grammar
  (`chart_safe_color`: hex or rgb/rgba/hsl/hsla prefixes) and fall
  back to the built-in palette values instead of handing an
  unparseable string to the option builder. This also catches
  Tailwind's opacity-modifier classes (`text-base-content/50`
  computes to a `color-mix()` result the renderer cannot read),
  which previously reached zrender raw and silently misrendered.
- **Tooltip wire name.** The single-line charts were the only unnamed
  series, and the renderer fills synthetic `seriesN` names for
  unnamed series, so the tooltip leaked a bogus `series0:` prefix.
  The main line now travels under the `MAIN_SERIES_NAME` wire token
  ("Readings", alongside the existing `MARKER_SERIES_NAME`), which
  the tooltip renders plain — value — time — because the card title
  already names the role; the pair charts' locale names keep their
  prefixes.

Verified end-to-end against a hand-rolled HA-style hex parent page:
the adopted root reads `--color-primary: rgb(124, 77, 255)` for a
`#7c4dff` parent, the idle line stroke is that exact string, and the
crosshair sync is untouched. New e2e `27-adopted-theme-charts.spec.ts`
pins the regression; spec 15 additionally pins the stroked line and
the series-name absence on the plain (non-ingress) path.

## 2026-11-20 — overview and dashboard cleanup (D131–D134)

### D131: the overview timeline groups manual entries under day headings; Home-Assistant light rows collapse into a quiet auto tier keyed on the `auto:` note prefix

- `day_groups` sorts manual entries by descending grow day and keeps
  arrival order inside a day; each section heading is the German/English
  day label plus the phase badge of its first entry. Entry cards keep
  the day badge so the phase-day e2e pins stay valid.
- The auto tier renders only when at least one entry has a note
  starting with `auto:` — the same convention the retention sweeper
  uses to recognise machine-written rows. No schema change; if a user
  hand-writes an `auto:` note it simply lands in the quiet tier, which
  is the correct reading of such a note anyway.
- Auto rows are one-line (label, truncated note, timestamp, small
  delete) under an "Automatic (Home Assistant)" heading; they stay
  undoable like any other entry (D126).

### D132: the root-zone lazy reservation is conditional — reserved while bindings are unknown, dropped only when nothing can render there

- The six-hundred-pixel `min-h` reservation for the lazy root-zone
  charts was the page's largest dead void on grows without soil
  sensors. `EnvironmentSection` now reserves the block only while the
  bindings fetch is in flight, or when something can render there:
  any bound root-zone role (soil moisture, pH, EC), or a feed log
  with pH/EC values. The pH and EC charts read the log, not
  bindings, so a feed-only grow still has a chart to show.
- The ROOT ZONE micro-label always renders; only the reserved chart
  grid disappears. In-flight keeps reserving to avoid layout jump;
  a failed bindings fetch degrades to "reserved" (banner path).

### D133: the Verlauf history page becomes a dashboard — summary band first, three carded aggregates, no trailing back-link

> Since D202 the band, the aggregates and the cards live on the Grows page,
> which is the landing.

- A `statband` card leads the page: grow count, average **absolute**
  flip/harvest deviation in days (always plural, one decimal, `—`
  until a boundary exists) and dry yield with wet/trim subtotals. The
  yield total prefers the first non-empty grouping of label →
  substrate → feeding schedule, matching the aggregate cards below.
- The three aggregate tables are proper cards in a responsive
  `lg:grid-cols-3` grid; the trailing "back to home" link is removed —
  the header navigation owns movement between pages.
- Numbers use tabular numerals via a `.table` rule so columns align.

### D134: grow list and form surfaces localize substrate and photoperiod words; raw wire values never render

- `substrate_label` / photoperiod options map through the locale
  catalogues (Erde/Coco/Hydro, Fotoperiode/Autoflower in the form;
  the card shows the adjective Fotoperiodisch/Autoflower). The card
  second row is strain label · photoperiod · substrate, third row the
  keyed "started" date; the glyph stays (established vocabulary).
- The schedule library dose units render as `ml/L` / `g/L` through the
  same echo-arm pattern instead of the raw `ml_per_l` serde label.

## 2026-11-19 — feeding schedules replace EC feed templates (D128–D130)

### D128: a feeding schedule is a product-dose grid; EC/pH targets leave the feed model and the three builtin EC templates die unconverted

- **Model** (ADR 0004): `FeedSchedule` carries `name`, free-text
  `source`, `flower_weeks` (clamped 1–24) and its own `ScheduleProduct`
  rows (free-text name/group/note, unit `ml_per_l` | `g_per_l`,
  `ProductDoses { propagation, veg, flower: week-indexed, water }`).
  `Dose { min, max }` stores SI micro-steps (µL/L, mg/L, ×1000 steps);
  display and input run through `format_dose`/`parse_dose_text` with
  locale decimals (en-dash ranges, comma decimals, inverted ranges
  tolerated). No product catalogue — schedules own their rows, free-text
  groups do the visual grouping (≤ 64 products, client-validated).
- **Fit**: `fit_schedule` time-warps the grid onto the grow's actual
  timeline at week granularity; the WATER column pins to the substrate
  flush and is never dropped. The result freezes into `feed_plan` +
  `feed_plan_day` (doses as JSON) per grow; the overview renders from
  plan days alone so finished grows and deleted schedules still show
  their frozen plan. Editing a schedule refits every grow that uses it.
- **Migration V19**: drops `feed_template`, `feed_template_row` and all
  EC `feed_plan_day` rows, renames `grow.feed_template_id` →
  `feed_schedule_id`. **No EC→dose conversion**: a converted guess would
  read as authoritative while being fiction. The library ships empty by
  design; `tests/upgrade.rs` pins the empty-library invariant.
- **History**: `yield_by_feed_template` becomes
  `yield_by_feed_schedule`, aggregated by schedule name (unassigned
  grows under "none") — schedule names are user-owned and may collide;
  accepted for a single-user diary.

### D129: the grow→schedule reference has no database foreign key; integrity lives in the store layer
- **Constraint**: SQLite cannot retarget or add an FK column in place,
  and a table rebuild inside a refinery migration runs with
  `PRAGMA foreign_keys=ON` (set before `migrate()` in `db.rs`; the
  pragma is a no-op inside the per-migration transaction, so a
  migration cannot turn it off). Rebuilding `grow` under FK-ON would
  fire its cascades; `writable_schema` hacks are disqualified. V19
  therefore adds `feed_schedule_id TEXT` without a REFERENCES clause.
- **Integrity in Rust**: grow create/update 404 on an unknown schedule
  id (`try_get_schedule`, the same pattern the template validation
  used); schedule delete nulls every referencing `grow.feed_schedule_id`
  in the same transaction before dropping the schedule's rows. Orphaned
  ids can only appear by direct database edits; the reader treats an
  unresolvable id as unassigned.
- **Semantics**: schedules outlive grows. Deleting a grow never touches
  the schedule; deleting a schedule leaves finished grows with their
  frozen plan (rendered from `feed_plan` alone).

### D130: an assigned schedule with no forecast flowering window shows a pending card, not a fabricated plan

- **Constraint**: `fit_schedule` needs the grow's actual timeline,
  and the forecast produces a flowering window only once the grow has
  one — an autoflower from photoperiod + planned veg weeks, a
  photoperiod grow only after the flip is logged. Fitting "something"
  pre-flip would invent a flip day: the this-week card would print
  flowering week numbers while the plant is still in veg.
- **Decision**: `fit_grow` returns `None` when the forecast has no
  flowering window (the grow keeps its previous plan, if any) and the
  overview renders the assignment as a **pending card** (schedule
  name, "the plan appears once the grow's flowering window is known",
  link to the schedule) instead of the quiet row. Create and update
  still fit immediately when the window exists; flip, phase-pin and
  harvest writes re-fit (best-effort — an incomplete forecast leaves
  the stored plan untouched).
- **Cost**: a photoperiod grow shows propagation/veg guidance only
  after the flip. Accepted: honest gaps beat invented weeks.


## 2026-11-19 — recents in the quick-add dialog picker (D127)

### D127: the quick-add dialog remembers the last three picks in localStorage, most recent first, and degrades to no recents when storage is unavailable

- **Storage**: `localStorage` key `leaflog.quick-add-recents`, namespaced
  like `leaflog.history-window` in env_section.rs. Values are the
  actions' stable `snake_case` keys (`ActionType::label`) — the same
  encoding the database and API use, stored as a JSON array; no second
  key mapping exists. The list is capped at 3 entries, most recent
  first, and a re-pick moves the entry back to the front. The pure
  rule lives in quick_add.rs (`update_recents`) with unit tests;
  unknown or stale keys degrade to "not recent" on load.
- **Degradation**: private mode or disabled storage yields "no
  recents" — the dialog renders only the taxonomy groups and never
  errors, following the history-window load/save pattern's error
  handling. A failed write keeps the session's in-memory recents.
- **Scope**: only picks made through the dialog are remembered
  (`PhaseChange` never reaches it); the list is read once when the
  dialog opens, not reactively. Recents render through the same group
  renderer as the taxonomy chips, so a recent pick behaves exactly
  like its taxonomy chip — same draft reset, close and focus
  semantics (D069).

## 2026-11-19 — undoable entry-level destructive actions (D126)

### D126: entry deletes and light-cycle resets are undoable within 8 s instead of confirmed; the whole-grow delete keeps its confirmation

- **Undo policy**: a per-entry delete on the timeline and the light-cycle
  reset no longer ask for confirmation — the destructive step happens
  immediately and an undo banner offers the reversal for
  `ui::UNDO_WINDOW_MS` (8 s). The whole-grow delete on the edit page
  **keeps** its confirmation dialog: its cascade removes photos and
  photo files, which no client-side capture can bring back. Entry-level
  deletes only ever lose one log row, and the data needed to rebuild it
  travels with the banner.
- **What undo captures**: the timeline's undo holds the deleted entry's
  `ActionEntry` reduced by `entry_to_input` to the exact `ActionInput`
  a fresh create would carry — `ActionEntry` is a strict superset of
  `ActionInput` (id, grow id, phase, grow day and timestamps are all
  backend-filled), so the reconstruction is faithful and has **no
  gap**. Undo re-POSTs that payload to the ordinary create endpoint:
  the backend mints a **new id** and re-derives phase and grow day from
  the same `occurred_at` (deterministic), so the restored row reads
  identically. Ids are internal, so the new id is acceptable; the e2e
  spec asserts the new id explicitly. The light-cycle reset captures
  the form's current `lights_on`/hours before deleting and undo re-PUTs
  them through the ordinary save endpoint.
- **One banner, last delete wins**: rapid deletes push onto a pending
  stack; the banner always names the **newest** record
  (`ui::live_undo`). Undo or dismissal clears the whole stack, and a
  lapsed window hides it — an earlier delete never resurfaces after a
  newer one, and its undo expires with the banner. The pure
  recency/expiry rule lives in `ui.rs` (`undo_is_live`, `live_undo`)
  with unit tests; the banner component (`ui::UndoBanner`) re-arms its
  8 s auto-dismiss on every new record, is `role=status` /
  `aria-live=polite`, and animates nothing.
- **Failed deletes roll back their own capture**: each pending record
  is keyed by the deleted entry's id, so a rejected DELETE drops
  exactly its own record — Undo must never re-create a duplicate of an
  entry that is still on the timeline. Keying by id rather than
  timestamp keeps this exact even if two rapid deletes share a
  millisecond.
- **Cast exceptions**: `ui::now_ms` narrows `js_sys::Date::now()`'s
  `f64` to `u64` under
  `#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]`
  — the value is a positive, finite millisecond count. The banner's
  timer converts `UNDO_WINDOW_MS` with `u32::try_from(...).unwrap_or(0)`
  (gloo's `Timeout::new` takes `u32`), following the env_section arming
  timer's idiom, so no cast allow is needed there.

## 2026-11-19 — the unsaved-changes guard on the grow edit page (D125)

### D125: dirty-form guard without a router blocker — capture-phase click guard, pure snapshot seam, native beforeunload

- **Mechanism**: leptos_router 0.8 ships no navigation blocker API, so
  the edit page answers for itself while its form is dirty. A
  document-level capture-phase click listener runs before the router's
  global anchor handler (bubble phase), which honours
  `default_prevented`. Preventing the event suppresses the SPA
  navigation; the page asks `window.confirm` with the localized
  `grow_edit.unsaved_confirm` once, and a confirmed leave re-navigates
  through the router with the plain route path (the runtime ingress
  base is stripped back off the anchor's `href` — a base-prefixed path
  handed to `navigate` would double the prefix). The in-page Cancel
  button is a button, not an anchor, and runs the same dirty check
  explicitly. Modified clicks (ctrl/meta/shift/alt) and anchors with
  an explicit `target` open elsewhere and never abandon the page, so
  they are not intercepted; `route_path_from_href` returns `None` for
  anything that is not an in-app route path (foreign URLs, hash
  links) and the guard leaves those alone too.
- **Snapshot seam**: `FormSnapshot` + `edits_dirty(before, after)` in
  edit.rs — a plain `PartialEq` struct over exactly the form-editable
  fields (the fitted feed template is not form-editable and stays
  out). Text fields trim at snapshot time and blank notes read as
  `None`, matching the form's `non_empty` write path, so whitespace
  churn is never an edit worth a confirm — but blanking previously
  set notes is one. The baseline (`StoredValue`) anchors when the grow
  loads and re-anchors after a successful save, before that save
  navigates, so the guard never fires on the path home after a
  write. Save failures leave the baseline untouched: the form stays
  dirty, exactly what the guard should report.
- **beforeunload scope**: while dirty, a window `beforeunload`
  listener prevent-defaults and sets `returnValue`, giving the
  browser's native prompt for reloads and tab closes. It is
  deliberately not localized (browsers render it themselves) and not
  duplicated in-page; it is not covered by e2e (headless Chromium
  cannot surface it) — the two listener paths share the same dirty
  check the anchor guard exercises.
- The delete flow keeps its own confirmation: the danger-zone button
  navigates only via the `deleted` signal's `<Redirect>` after the
  API call succeeded, and no anchor is involved, so the guard never
  fires on it.

---

## 2026-11-19 — debug-only spike route and the status-first health card (D124)

### D124: the `/spike` route is cfg-gated to debug builds; the health card leads with a status line

- **Spike gating mechanism**: `#[cfg]` cannot sit on a single view
  element inside `view!`, and an interpolated `{expr}` child of
  `<Routes>` is forced through `IntoRender` by the view macro, so a
  helper returning the `<Route>` tuple cannot satisfy the typed
  `RouteChildren` bound. The whole routes segment is therefore
  cfg-paired as two `routes()` functions in leaflog-frontend/src/lib.rs:
  the debug arm registers all seven routes (including `/spike`), the
  release arm the same six without the spike, and AppShell renders
  `{routes()}` as a plain view child. `trunk build --release` compiles
  without the `Spike` component or its imports; the `page.spike_*`
  i18n keys stay in the catalog for debug builds. The e2e locale sweep
  (25-locale.spec.ts) drops its spike assertions and instead pins the
  new health status line.
- **Health card design**: the landing card showed the raw
  `api/health` JSON in a `<pre aria-live="polite">`. It now leads with
  a status line — localized `page.health_ok` / `page.health_unreachable`
  beside a small dot in the existing palette roles (`bg-primary` /
  `bg-error`, no new colors), still `aria-live="polite"` — and keeps the
  raw payload for honest diagnosis inside a `<details>` labelled
  `page.health_details` (`page.health_read_error` /
  `page.health_network_error` text lands in the details block and reads
  as unreachable). Healthiness is decided by the pure helper
  `api::health_ok`, which tolerantly parses `{ "status": "ok", ... }`
  and errs toward unreachable on any garbage (unit-tested).

---

## 2026-11-19 — locale-aware decimal formatting and the German copy pass (D123)

### D123: pure decimal formatter, one Locale→style mapping, backend-compat note, German grow terms

- **Mechanism**: `leaflog_core::format::format_decimal(value, decimals,
  DecimalStyle)` — a pure, no-`Intl` formatter (local-first; wasm-safe).
  Rust's `{:.N}` stays the rounding authority (half-to-even on exact
  binary ties); the module only swaps separators and inserts thousands
  grouping, so a rounded carry regroups for free (`999.995` at one
  decimal → `1,000.0` / `1.000,0`). `DecimalStyle` is `Dot`/`Comma`;
  the frontend maps `Locale`→style in exactly one place
  (`decimal_style(locale)` in leaflog-frontend/src/lib.rs). The chart
  axis/tooltip closures and the dashboard/timeline formatters receive
  the style at their existing locale read, so a locale swap rebuilds
  with the right separators.
- **Backend-compat choice**: `units.rs` helpers (`temp_both`,
  `temp_preferred`, `length_both`, `length_preferred`, `volume_both`,
  `volume_preferred`, `small_volume_both`) gained a `DecimalStyle`
  parameter in place — no dot-style shims kept. Verified first that the
  backend has **zero** consumers of these helpers (they are
  display-only; the API ships raw numbers), so the smallest non-breaking
  shape is the breaking-to-nobody one.
- **German terms**: the curing phase is now **„Aushärten"**
  (`phases.curing` was the literal English "Curing"; register matches
  the existing „Trocknung"). The same concept is spelled one way
  everywhere: `actions.dry_cure_check` „Trocknen/Curing" →
  „Trocknen/Aushärten", `env.coach_curing_jars_why` leading "Curing" →
  „Aushärten". The praying leaf sign is **„Aufgerichtet"** (was
  „Betend" — a literal rendering of "praying"; the new label parallels
  „Hängend" and stays chip-compact). `form.when_utc` is now
  „Zeitpunkt (UTC) *". Reviewed and deliberately left: the de/en
  identical abbreviations (CO₂, EC, pH, VPD, Temp), „Autoflower",
  „Dimmer (%)", „Status", „Tolerant", „Flip 12/12" — established
  German grower usage, not leaks.
- **Gantt caption**: the caption sentence, day count and ` / total`
  suffix were three adjacent view nodes, which Leptos renders with no
  separator (`…Zeitpunkt.65 / 141`). Composed in a pure
  `forecast_caption()` helper (pinned by a test) so the space is
  built in, in both locales. The unused `gantt.day_count` de key was
  left alone (dead key, separate cleanup).

---

## 2026-11-19 — the quick-add picker is a grouped native dialog (D122)

### D122: the quick-add picker is a grouped native `<dialog>`, not a dropdown

The flat dropdown put sixteen actions on one row-order list with small
targets — wrong for the tent-first grower working one-handed in a
browser sidebar. The picker is now a native `<dialog>` with daisyUI
`modal` chrome:

- **Dialog pattern**: a real `<dialog class="modal">` opened with
  `showModal()`, so the browser owns the focus trap, the Escape cancel
  and the focus restore to the trigger — no manual key handling. The
  backdrop is daisyUI's `modal-backdrop` form (`method="dialog"`), so a
  backdrop click closes natively; `aria-modal` + `aria-labelledby` keep
  the semantics honest and `aria-expanded` tracks the `close` event.
  Chosen over a manual daisyUI-div modal because the native element is
  less code and cannot drift from browser focus semantics.
- **Taxonomy** (`action_groups()` in quick_add.rs, the testable seam):
  Watering & feeding (water, feed) · Plant care (trim, train,
  transplant, pest/IPM) · Environment (lights, env change, light
  change) · Observations (measure, photo, note, trichomes) ·
  Milestones (flip, harvest, dry/cure). Within a group the chip order
  of the old row is preserved; all 16 actions stay reachable
  (`PhaseChange` is still created only by the forecast/phase UIs).
- **Targets**: action buttons carry `min-h-11` (44px) and wrap in an
  auto-fill grid sized for a 390px viewport.
- **Draft semantics unchanged** (per D069's found-in-e2e rule): pick
  resets via `empty_action()` with the chosen type, sets chip + draft,
  closes the dialog and focuses `#quick-add-form` next frame.

The `.dropdown.quick-add` overrides in tailwind.css died with the
dropdown and were removed. Supersession note for the lint register:
the D099-era row for `quick_add::QuickAddMenu`
(`clippy::too_many_lines`) gives "menu markup plus its keydown
handlers" as the reason; the dialog version has no keydown handlers —
the allow now covers the dialog and grouped-grid markup, the old
reason text no longer applies.

## 2026-11-19 — api failure classification and dismissable error banners

### D121: `ApiFailure` is classified before display; raw transport/parse detail goes to the browser console, never the banner

`failure_text` used to return `ApiFailure.message` verbatim, so a status-0
serde/transport error string reached the `alert-error` banner as user copy.
The display path now classifies first (`classify_failure` in api.rs):

- `BackendMessage` — status above 0 and a non-empty message. The message
  was decoded from the backend's localized error catalog (D113) and passes
  through unchanged, as D116 already mandated.
- `StatusOnly` — status above 0 with no usable message. Renders the
  localized generic `errors.request_failed` with the status interpolated.
- `TransportOrParse` — status 0. Renders the new calm copy
  `errors.request_interrupted` (en + de) and logs the raw detail via
  `web_sys::console` so diagnosis survives; the raw string never enters
  the DOM (copy hygiene and privacy in one move).

The classification is a pure function pinned by unit tests with
representative payloads (serde noise at status 0, a German catalog
sentence at 4xx/5xx, an empty message at 500). `failure_text` keeps its
`(&ApiFailure, Locale) -> String` signature, so every banner call site
(chart, grows, history, live) inherits the fix without touching them.
The console logging is inlined into the match arm rather than extracted:
the nursery const-fn lint would fire on a helper that only exists to
carry a wasm-only body, and no `#[allow]` register row is warranted for
a two-line block.

The `ErrorIf` banner gains dismiss (clears the error signal) and retry
(a bare `window.location().reload()` — no URL construction, so the
ingress prefix is untouched). Both buttons are `min-h-11` touch targets
with `aria-label`s from the new `errors.dismiss` / `errors.retry` keys;
the `p[role=alert]` contract that the e2e specs pin is unchanged.

## 2026-11-19 — two surface tiers, ui primitives, gap consolidation (design re-anchor)

### D120: the frontend adopts exactly two surface tiers — full card (`px-5 py-4`) and tile (`px-4 py-3`) — with the class recipes extracted to `crates/leaflog-frontend/src/ui.rs`

The design spec names exactly two surface tiers; the code drifted (small
`px-4 py-3` cards on chart/lamp/coach/timeline/plant/not-measured surfaces,
`px-3 py-2` env-strip tiles, scattered `gap-3`/`gap-6` rhythm gaps). The
spec is the truth, so the code moved to it:

- `ui::card()` returns the full-card recipe `card bg-base-100 shadow-sm
  px-5 py-4`; `ui::tile()` returns the tile recipe `rounded-box border
  border-base-300 bg-base-100 px-4 py-3`. Both are pinned by unit tests.
  Rhythm margins (`my-4`) stay at call sites, so cards inside gap-managed
  grids do not double the spacing; Leptos rejects a second `class`
  attribute, so call sites compose with `format!("{} my-4", ui::card())` —
  every Tailwind token stays a source literal.
- Small cards upgraded to the full tier: chart card, Grow overview
  lamp/coach cards, timeline entries, plant card, not-measured card, and
  the edit page's danger card. The env-strip tiles and the tinted
  `live::tile_class` variants moved to the tile padding; the tinted
  variants keep full literal strings rather than composing over
  `ui::tile()` — the border-*color* utility would then depend on CSS
  order between two literals (double-applied `border`), and the existing
  test pins those strings.
- `CARD_GRID` moved from `env_section.rs` into `ui.rs` and is used by the
  environment section and the Grow overview lamp/coach grid alike.
- Components extracted alongside: `EntityIdChip` (see below),
  `EmptyState` (the `py-6 text-center text-base-content/60` idiom, six
  call sites; the message stays with the caller as children so it keeps
  its reactive translation), and `SectionHeader` (generalized from the
  Air/Root zone group labels). Title and hint arrive as `Signal<String>`
  props, so a locale swap re-translates the label, same contract as the
  history `Aggregate` title.

**Gap consolidation rule**: rhythm-level gaps use only `gap-2` (content
clusters) and `gap-4` (section splits); `gap-0.5`/`1`/`1.5` stay legal
only inside content clusters (chip rows, `.facts`, the feed bar list).
Converted accordingly: the page stacks, the 14-rem form-field grids, the
timeline/plants split (`gap-6` → `gap-4`), the history-window control,
feed inputs, the navbar cluster. Heading/card rhythm margins moved
`mt-3` → `mt-4` (photo grid, prediction-card footer); `mt-3` stays only
on margins directly attached to a control inside its cluster (the edit
danger button, the photo fieldset).

**Entity chip root cause**: the long-id overflow (ticket 10) was treated
with `overflow-wrap: anywhere`, which trades layout overflow for
collapsed min-content inside the daisyUI alert grid. The fix is
controlled truncation: `.entity-id` is an `inline-grid` whose single
`minmax(0, 1fr)` track pins the chip's min-content to zero. Grid and
flex ancestors can shrink it — no overflow by construction. The text
ellipsizes on one line while the DOM text stays complete for
screen readers and tests; the full id rides on the `title` tooltip.
The dead-binding banner renders the chips in one `flex flex-wrap gap-2`
row via `EntityIdChip`.

**Feed grid fix**: the before/after chart pair auto-placed into
`lg:grid-cols-[minmax(10rem,1fr)_minmax(0,3fr)]`, so an absent before
list dropped the after chart into the narrow track. `.feed-after` now
carries explicit `lg:col-start-2` placement — it occupies the `3fr`
track whether or not the before list renders; mobile stays stacked and
the `.feed-chart` horizontal scroll is untouched.

**Judgment calls logged**: the danger card takes the standard `my-4`
>rhythm (it is a full card, not a sub-block); the timeline/plant list
items drop their margins — the surrounding `gap-2`/`gap-4` grids own
the rhythm; the not-measured card keeps its hairline border over the
full-card tier because it flags "nothing feeds these charts", not a
primary surface.

**Lint exceptions**: the three new `#[component]` items in `ui.rs` carry
the established narrow `clippy::must_use_candidate` allow (register
below; same macro behaviour as `ErrorIf`).

## 2026-11-19 — the subscribe seed is not a state change (light auto-log)

### D119: `subscribe_entities` seed events populate the live map but never emit auto-log light flips; only `c`-diff state updates do

The "Keine Daten" bug fix (real HA sends its initial batch as full
states under `event.a`, which the live-map parser dropped) raised the
question of whether a seed should count as a light flip for the
auto-capture log. It must not: a seed is HA replaying the current
truth after every (re)connect and rebind, so counting it would write
a `lights` entry per grow on every app boot — a reconnect log-spam
channel, not a diary. The flip record stays reserved for observed
transitions, which arrive as `c` diffs carrying a state. Unverified
in reverse: no test or feature depends on auto-log entries appearing
on connect.

The mock replays real HA's shapes (`a` for the batch, `+`-wrapped
`c` diffs for ticks) so the integration suite exercises the parser
that ships; its older abridged shapes remain tolerated in the parser
for forwards compatibility.

## 2026-11-19 — deny: build-only unsafe-libyaml advisory ignored (CI repair)

### D118: `RUSTSEC-2024-0449` is ignored in `deny.toml` — the advisory rides a build-time-only path of the localisation mechanism

CI went red on the first post-localisation push: `cargo deny` fails on
`unsafe-libyaml 0.2.11` (RUSTSEC-2024-0449, unmaintained, repo archived).
The crate enters the graph solely via `serde_yaml` ← `leptos_i18n_parser`
0.6.3 ← `leptos_i18n_build` / `leptos_i18n_codegen` / `leptos_i18n_macro`
— all **build dependencies** of the frontend's localisation mechanism
(D112). It compiles the locale catalogs at build time and never ships:
neither the WASM bundle nor the backend binary contain it, so there is no
runtime exposure.

No fix exists inside the `leptos_i18n` 0.6 line (0.6.3 is the latest
release; `serde_yaml` is its parser's pinned choice), and switching the
catalogs' own format would not help — the advisory is inside the parser
crate, not our usage. Follows the D046 precedent set for `paste`
(RUSTSEC-2024-0436): ignore with a reason and a re-check trigger. The
ignore names the `leptos_i18n` upgrade (its 0.7 line or the Leptos 0.9
stack) as the point where the entry must be re-evaluated or dropped.

`just deny` still gates everything else: licences, bans, sources, and
all other advisories. The advisory would fail CI again loudly if the
ignore were stale.

## 2026-11-19 — prose gate narrowing (locale ticket 06, git-bug cbfde49)

### D117: the prose gate covers markdown and Rust comments only; the UI-string extractor left `lint-prose`

Tickets 02–04 keyed every frontend prose literal into the
compile-time catalogs (D112, 307 keys per locale). The D065
extractor therefore polices nothing: Rust keeps keys, not literals.
The prose it could still see sits where the gate must never scan —
locale text lives in `crates/leaflog-frontend/locales/*.json`, and
the German catalog would trip the English prose rules.

The UI-string extraction block is gone from the `lint-prose`
recipe. Markdown and Rust comments stay gated exactly as before;
the Rust-comment paragraphing awk is untouched.

Wording follows the mechanism, history stays put: AGENTS.md's
`just ci` line now reads "markdown and Rust comments", and the
`.vale.ini` header's scope note drops the UI strings. D065's text
is a dated record and keeps its "frontend's UI strings" wording;
this entry is the note of that change. D112's "Prose gate
narrowing" paragraph recorded the intent ahead of the keying
batches — this is its implementation.

## 2026-11-19 — keying the remaining surfaces (locale ticket 04, git-bug 394f2c8)

### D116: the frontend's residual English is an inventoried set of non-prose exceptions, and error banners substitute a localised status line only when the backend sends none

The sweep closes the keying: nav landmark, Home (intro, privacy,
backend-health block), the ingress spike, the route fallback, the
history report (predicted-vs-actual phrasing, aggregate titles as
signals, table headers) and every error banner are catalog-driven.
What deliberately stays unkeyed — each judged in the ticket 04 grep
sweep (quoted literals with a letter and a space across
`crates/leaflog-frontend/src`, minus classes, styles and URLs):

- Chart/SVG wire anchors already on the D114 list (`{role} history`
  aria suffix, `No data: ` prefix, the "Events" series token).
- `{date} UTC` in the chart tooltip: the ISO timestamp is
  locale-neutral and UTC is the zone designation, not prose.
- Numeric and unit compositions (`{value:.0} kPa`, `{grams:.0} g`,
  `{ec} µS/cm`, ` / {total_days}`, `{name} ({id})`): numbers, SI
  units and user data joined by punctuation — nothing to translate
  (SPEC story 22 keeps units out of the catalogs).
- `role_style`'s axis names (chart_option.rs): `°C / °F` is unit
  text; `on / off` belongs to a light-role chart that ticket D110's
  night shading retired — the match arm is dead at runtime and stays
  only for shape completeness.
- Rust doc comments, `expect`/`assert` panic strings, and test
  fixtures: developer-facing, not UI prose (the vale gate covers the
  comments).

For the banners: `ApiFailure` now distinguishes "the backend said
something" (`message: Some(_)`, displayed as-is — deep detail stays
English per D113, and backend messages already arrive localised)
from "only a status came back" (`message: None`).
`api::failure_text` substitutes the catalog's
`errors.request_failed` ("Request failed (status N).") for `None`,
so no set site keeps a baked English fallback; transport errors
(gloo's text) remain library deep detail under the same rule.

## 2026-11-19 — keying the remaining form flows (locale ticket 03, git-bug d32e7c5)

### D115: the plural keys need ICU's compiled data; it is baked at build time

`plant.photos_linked` (ticket 03) was the first plural key actually
rendered by the app and it panicked with "No DataProvider provided":
leptos_i18n's `plurals` feature selects plural variants through ICU
plural rules, and without `icu_compiled_data` the data provider is
`None` until the app installs one. The pre-existing `feed.days` keys
(ticket 02) carry the same latent defect — no e2e case renders a
feed-days line, so it never fired. The fix is the feature flag:
`icu_compiled_data` on `leaflog-frontend`'s `leptos_i18n` dependency
bakes the plural-rule data into the binary at compile time — zero
runtime fetches (SPEC story 23), native tests and wasm behave alike,
and the bundle stays inside the verify.mjs size window. The
alternative (installing a runtime provider or hand-rolling plural
selection) buys nothing and adds code.

## 2026-11-18 — keying the grow pages (locale ticket 02, git-bug 390fbde)

### D114: core-generated coach and lamp-why strings travel as wire codes, not text

The backend and `leaflog-core` compose English coaching prose from
interpolated numbers (`"Keep VPD 0.75–0.95 kPa …"`, lamp-why sentences).
Matching rendered English against a catalog to translate it is brittle,
so the generators now emit a stable **code alongside the English text**.
`CoachTip` gains `code: &'static str` (ten tip codes, `vpd_band` …
`curing_jars`), `LampAdvice` gains `why_codes: Vec<&'static str>` (eight
sentence codes plus `default_starting_points` for the empty-why case),
and the coach response carries `light_on` so the frontend can pick the
VPD when-on/when-off phrasing. The English strings stay on the wire
unchanged (older consumers, tests, and the unknown-code fallback all
keep working). The frontend maps code → catalog key (`env.coach_*`,
`env.lamp_*`) in the active locale, reads the VPD band numbers straight
from `leaflog_core::env::vpd_band` instead of scraping them out of the
English title, and falls back to the wire text for unknown codes.
Deliberately **not** localised: the chart SVG `aria-label` suffix
(`"{role} history"` — the e2e suite and the connect-group contract
match on it), the `"No data: "` banner prefix and the
`" — rebind it on the grow edit page"` link phrasing (same e2e anchors;
both localised later as one `env.dead_binding_hint` string — D146),
the ECharts debug/tooltip series token `"Events"` (never displayed),
and appearance-tag `meaning` prose (core documentation text shown as a
hover title).

## 2026-11-18 — backend message catalog (locale ticket 05, git-bug a0d6639)

### D113: the backend speaks through a hand-rolled catalog; wrappers read a process-global language

`leaflog-backend` gained `src/catalog.rs`: an exhaustive
`(locale, message)` `match` with `format!` interpolation covering the
environment-alert templates (title + body) and the four standard error
wrapper phrases (not found, bad request, conflict, internal error). No
new dependencies, nothing fetched at runtime. EN↔DE key parity is
compile-time here: the match must cover both locales, so a message
missing in one locale fails the build — the backend analogue of the
frontend catalogs' parity panic (D112).

Locale source: the HA config `language` (D112), English fallback for
absent or unmapped tags. The alert path reads the bridge's cached
language. The API error wrappers cannot: axum's `IntoResponse` for
`ApiError` runs without state access. They read a process-global
`RwLock<Option<String>>` in the catalog that the same config fetch
publishes next to the bridge's language watch. One HA instance per
process makes that sound: the language is app-wide, and a fetch failure
keeps the previous value. The plain-text unknown-API 404 in `app.rs`
joins the same wrapper.

Deep interpolated detail text stays English by design: store errors,
alert kinds, grow names ride inside the templates as-is. The German
templates are du-form in Home Assistant register ("Ungültige Anfrage:",
"schau im Panel nach").

## 2026-11-18 — EN+DE localisation plumbing (locale ticket 01, git-bug b67691f)

### D112: leptos_i18n 0.6.3 compile-time catalogs; the chain is HA language → browser locale → English

The frontend localises through **leptos_i18n 0.6.3** (CSR-compatible,
compile-time macro) with JSON catalogs under `crates/leaflog-frontend/locales/`:
`en.json` is the default locale and the **key source of truth**; `de.json`
mirrors it key-for-key in **du-form**. `build.rs` generates the i18n module
into `OUT_DIR` and additionally **panics on EN↔DE key drift** — the crate's
own codegen only warns and falls back, but the ticket requires the build to
fail (the parity proof is a one-key removal; the panic names the missing
keys). Nothing is fetched at runtime.

**Locale chain (frontend)**: `en`/`de` catalogs negotiate from the browser
at first paint (leptos_i18n's navigator matching, cookie disabled — no
persistence), then the backend half applies. The bridge captures the HA
config `language` on every reconnect alongside the timezone
(`GET /core/api/config`, documented surface); `GET /api/locale` carries it
to the frontend, and `LocaleChain` sets the locale only when the tag maps
(`de*` → de, `en*` → en — an explicit English from HA must beat a German
browser). Any other tag (or HA unreachable, or before the first fetch —
the endpoint reports `null`) falls through to the browser locale, then
English. The backend itself never translates in this ticket — it forwards
the observed field only.

**Ship shape**: big-bang — one release where German exists fully;
incremental per-page mixes are rejected. This ticket seeds nav labels, page
headings and the Grows page; everything unseeded stays English, acceptable
only within ticket 01's batch.

**Prose gate narrowing (noted, not implemented here)**: once the keying
batches land, the D065 UI-string extractor leaves `lint-prose` — locale
text lives in catalog files the extractor never reads and Rust keeps keys,
not literals. The narrowing (markdown and Rust comments stay gated) is
ticket 06 (cbfde49).

**Lint exceptions**: the generated i18n module is the one codegen allow in
the frontend crate — `#[allow(missing_docs, clippy::pedantic,
clippy::nursery)]` on the `generated_i18n` include module (macro output
trips the crate's pedantic/nursery denies and omits item docs). The
`#[component]` `must_use_candidate` pattern extends to the new `Home`,
`LocaleChain` and `AppShell` components, and the Axum
`needless_pass_by_value` pattern to the `locale` handler (register below).

**Addendum 2026-11-18**: the owner removed the spec § citations from UI
strings during keying — the `" (spec §5.2)"`-style suffixes that
seeded entries carried are gone from the English catalog and were never
carried into the German one (citations live in the docs, not the UI).

## 2026-11-18 — lazy root zone, empty-window honesty, verification sweep (env-section ticket 07, git-bug 70f3303)

### D111: the lazy watch arms late; the hint keys on readings, not bands

The Root-zone grid mounts through an `IntersectionObserver` on a
wrapper that reserves the block's height (`min-h-[620px]
lg:min-h-[480px]`). Two details keep the first intersection honest.
First, the Air cards above render only after their first history
fetches, so the page grows by hundreds of pixels after first paint —
a watch armed at mount reports the block "in view" on that short
page. The watch therefore arms after a 500 ms delay
(`LAZY_WATCH_ARM_DELAY_MS`); on a network so slow the growth
outlasts it, the block mounts a little early — once, as always — so
the failure mode degrades towards eager, never towards broken.
Second, the reservation holds the block's place so the mount does
not jump the page under the visitor. The mount latches once: the
observer disconnects on the first intersection and never re-runs
the work (scroll-away-and-back is still one fetch per role, and a
window switch adds exactly one more). Browsers without
`IntersectionObserver` — or a throwing constructor — take the
immediate path; the group is never held hostage to the API. The
group label stays outside the lazy block so the section's outline
never flickers, and it is the scroll target the e2e suite uses
(`revealRootZone`).

The empty-window hint now keys on `series_is_empty` (series and
compare points; Target Bands deliberately excluded) instead of
`window_is_empty` (which also ignores nights and markers). Since
ticket 06, temperature, VPD and soil always carry bands, so the old
key could never fire for them and a bound-but-dataless window drew
silent bands with no hint. Against the e2e mock the sensor variant
of that state is unreachable — the mock serves fresh points for
every bound sensor — so the chart_option unit tests carry the
banded sensor case and the spec asserts the feed variant (one entry
just outside the selected window). No new user-visible strings: the
hints and labels are the earlier tickets' inline English (the D089
i18n gap, as D110).

The verification sweep (spec 24) pins the quietness mechanically
where it can: marker ticks single-glyph across every window switch,
the Markers switch clearing and restoring them, and the svg root
surviving a switch via a dataset probe. The same sweep captures one
screenshot per viewport × colour-scheme × markers × window as the
pass artefact for the visual review. The DESIGN.md palette verdict
is refreshed to the owner's endorsement (2026-11-18): the palette
tracks the Home Assistant theme and revision stays a deliberate
redesign, not drift. No new `#[allow]` exceptions.

## 2026-11-18 — night shading behind the Air charts (env-section ticket 05, git-bug 114a85c)

### D110: the night tint is history payload + a silent markArea back layer; the Light card retires

The backend resolves the light timeline for the whole Air group
(temperature, humidity, VPD, CO₂): observed light-entity states
win, with gaps backfilled from the Light Cycle schedule — the
existing resolve precedence. It emits the window's dark stretches
as a `nights` array on the history response; every other role gets
an empty array, so the Root-zone and log-detail payloads never pay
the light fetch. The frontend draws that array as its own series
appended after the marker ticks: no data, `z` 0, and a `markArea`
of xAxis-only region pairs, so `ECharts` spans each region over
the full plot height whatever the value range. The tint uses the
look's muted ink (already 50 % alpha) at opacity 0.16 — roughly
8 % effective, tonal depth rather than a new hue, and the same
numbers hold in both themes. Regions clip to the window, drop
unparseable bounds, and merge butt-joined stretches so one
continuous night shows no seam. Nights are context, not data:
`window_is_empty` ignores them and the value range never widens
for them.

The standalone Light card leaves the section — the shading tells
the same story in place — and the Air group label carries the legend
hint "Shaded areas mark night periods." (inline English; the German
string rides the future i18n work, the D089 gap). Light also leaves
the not-measured chip list: the edit page still takes the binding,
but the section no longer has a card to chip. The now-unused on/off
axis formatter retires. Light Cycle edits change the shading on the
next load/refetch because the timeline resolves per request. No new
`#[allow]` exceptions. Hygiene while here: the ticket-06 entry below
was mis-numbered `D106` (a collision with the ticket-02 entry, which
the decision-id gate rejects) and is renumbered `D109`; a stray
merge-marker fragment left in this file by the base merge is
deleted.

---

## 2026-11-18 — Air and Root zone chart groups with crosshair sync (env-section ticket 02)

### D106: one connect group, one shared plot rectangle

The Environment section's charts join a single `ECharts` connect
group (`leaflog-env-history`): each mounted instance sets its `group`
property and one `echarts.connect` call registers the group — both
idempotent, so per-mount repetition is safe. A connected hover
broadcasts `updateAxisPointer` actions in *pixels*, so every chart
must draw the same plot rectangle for the same pixels to land on the
same timestamp. The option builder therefore pins the grid insets
explicitly (left 110 px, top 36, bottom 24, right 16) and keeps
`containLabel` off: `containLabel` measures each role's *own* label
text, and `yAxis.axisLabel.width` does not change what it measures —
the live cards' grid lefts drifted 61 px apart (temperature 106,
humidity 45, VPD 65) before the fix. Labels sit inside the fixed
gutter in a 96 px box with truncation overflow; 96 px fits the widest
label the cards render — the temperature card's dual-unit "18.0 °C /
64.4 °F" measures ~89 px at the 12 px label font, negatives ~93 px
(canvas-measured in headless Chromium). The Light card sits in the
full-width slot between the groups, so its pixel scale differs and it
opts out of the connect group (`joined_crosshair=false`) — the later
night-shading ticket retires the card.

Correction (review b1): with the Light card retired (D110) the opt-out
prop is gone — every remaining chart joins the group unconditionally.

Chart heights land at ~144 px mobile / ~176 px desktop
(`h-36 lg:h-44`) — the ticket's compact instrument-panel heights,
with the two-up grid per group on wide screens. The group headers
are `h4` micro-labels (uppercase in CSS, source text "Air" /
"Root zone") and the card titles step down to `h5` so the outline
follows the grouping. The per-card
window toggles are gone: the section's shared control is the only
one (spec 19's per-card assertions updated to match).

## 2026-11-18 — log-event markers on the environment charts (env-section ticket 04, git-bug 5a8eb6a)

### D107: markers split by zone — root roles get water/feed/transplant, air roles get light and phase events, as one muted tick series

The history response carries a `markers` array beside its series:
the action-log events inside the window that matter to the role.
`marker_kinds` decides: root-zone roles (`soil_moisture`, `ph`,
`ec`) get water/feed/transplant; air roles (`temperature`,
`humidity`, `vpd`, `co2`) get lights/light-change/flip/phase-change;
every other role (light, the reservoir roles) gets none — a light
log entry marking the light chart says nothing the chart does not.
Backend selection is one small read of the newest 1000 action-log
rows beside the sensor pass (`MARKER_SCAN_LIMIT`); a log page
fetches 200, so no window in practice truncates. Correction
(review a2): the scan is window-bound — it reads the newest 1000
rows inside the requested window, so out-of-window entries can
never crowd an in-window marker out.

Each marker draws as one quiet vertical tick: a 2×12 rect in the
muted gridline colour, anchored just above the axis floor. The
ticks are geometry, not colour — no new hue enters either theme
(the Phase Accent Rule), and the option builder appends the
`Events` scatter series last so the reading series keep their
indices. The tooltip names the event (`Lights — 2026-11-18 16:41
UTC`); the tick's y position is placement, never a reading.

### D108: hiding markers strips the set and re-renders with a full option replace; the switch is per visit

One `Markers` checkbox beside the section's window toggles hides
and shows every chart's ticks at once: the shared signal rides the
section header beside the shared window, and `EChartsHistory`
strips the marker set before the builder sees it (a hidden set
renders no series). Because the toggle changes the series list,
`setOption` now passes `notMerge: true` — a merged update would
keep the stale `Events` series, and a full replace is always
correct since these charts carry nothing stateful (no dataZoom).
The choice is not persisted: only the window is a stored
preference, the tick glance is not. No new `#[allow]` exceptions.

---

## 2026-11-18 — one quiet card for unbound roles (env-section ticket 03)

### D105: the not-measured card chips only the five charted sensor roles

The Environment section closes with one quiet "not measured" card.
For every sensor role whose chart card the section renders but whose
binding row is missing, a chip names the role and is itself the bind
affordance — an in-app `<A>` to the grow edit page's Entity bindings
flow (the existing flow; nothing new is invented). The card appears
only once the bindings response names at least one unbound role:
while the fetch is in flight, or after it failed, it renders nothing,
so it never flashes and never claims a gap it cannot see. The chip
row is the bind affordance itself, not decoration.

Which roles chip: `temperature`, `humidity`, `co2`, `light`,
`soil_moisture` — exactly the roles a missing binding can hide here,
with the chart cards' own titles for labels. VPD needs no chip (it
derives from temperature + humidity, so one of those chips explains
its absence); pH and EC are log-detail roles whose bound state comes
from log entries, not the bindings map; the reservoir roles are
bindable but carry no chart card in this section. Unbound means key
absence in the bindings map and nothing else — a dead binding is not
unbound: its chart card stays with the degraded banner, so it must
not chip. The in-card hiding and pH/EC fallback rules are untouched
(ticket 03 preserves them). No new `#[allow]` exceptions.

Correction (review c1): `light` left the chip list when the Light
card retired (D110) — the shipped list is the four remaining roles.

---

## 2026-11-18 — temperature and VPD Target Bands (env-section ticket 06, git-bug 74cba42)

### D109: temperature's Target Band is the flat tolerance band; VPD keeps the light-stepped band; CO₂ goes bare

The temperature chart's shaded band is the grow's shifted
`TempThresholds` pair (`temperature_target_band(heat, cold)` in
leaflog-core — the same edges the tiles' `temp_ok` colouring uses),
drawn through the phase-span `build_bands` path with no light
stepping. The ticket's "the same values the section's sensor tiles
display as highs/lows" names those thresholds, and they carry no
phase or light dependency. VPD keeps the existing day/night stepping
(`vpd_band` / `night_vpd_band`), so the stepped-band contract now
rides the VPD and humidity charts alone, and `is_stepped` no longer
matches temperature or CO₂ (their histories skip the light-timeline
fetch). CO₂ renders bare: the old CO₂ day/night band assertions are
gone from the Rust and e2e suites, replaced by bare counter-cases.

`temperature_corridor`, `night_temperature_corridor` and the two
`CO2_*_PPM` presets stay in leaflog-core as sourced seed data with no
chart consumer; their docs no longer claim the chart draws them.
Deleting public presets mid-integration-branch would churn siblings
for nothing — removal can ride a later cleanup if nothing reclaims
them.

---

## 2026-11-18 — the Environment section owns its window (env-section ticket 01)

### D103: shared history window — wire labels `day`/`week`/`month`, default `week`, localStorage key `leaflog.history-window`

The Environment section renders the live tiles as its top row, then
the history charts, under one heading with no separate History
heading, and moves above the Forecast on the grow page. One segmented
24h/7d/30d control in the section header drives every chart card:
`HistoryChart` takes an optional `shared_window: RwSignal<String>`
and an effect syncs the card's local window on shared changes (the
equality guard keeps the mount-time agreement from refetching).

The choice persists per browser in localStorage under the
Leaflog-namespaced key `leaflog.history-window`, stored as the API's
wire label. Missing/locked-down/stale or foreign values all fall
back to the 7-day default (`week`) — the day/night rhythm stays
visible without touching anything; nothing breaks on a bad value.
The first visit's default is persisted too, so storage never
disagrees with what the page shows.

The control reserves the fourth position's width with an
`aria-hidden` empty span — a whole-grow window joins later without
shifting the row, and no disabled teaser is drawn. Per-card toggles
stay in this ticket (the grouping ticket retires them); while both
exist, a card's own toggle retargets that card alone and the next
shared change wins on every card again. `RwSignal::set` notifies even
on equal values, so re-clicking an already-active window still
refetches — the abort-path test relies on that.

New web-sys feature: `Storage` (the `Window::local_storage` getter
needs it). No new `#[allow]` exceptions.

---

## 2026-11-18 — the Light Cycle editor shows reality (ticket 03)

### D102: observed light pattern — span-quotient hours, per-day circular-mean on-time, optional block on the existing GET

The learned pattern comes from one pure core function,
`leaflog_core::light_cycle::observed_cycle`, over the same staircase
the charts already fetch. Hours-on is a span quotient: total lit
seconds over the observed span times 24, rounded to a whole hour,
clamped 1–24. Absolute durations make it DST-honest — a fall-back
Sunday simply contributes its real 25 hours.

Lights-on is the circular mean over each local day's first
on-transition minute (atan2 of summed sines and cosines), so a
crossing pattern like 18:00→12:00 averages near midnight without
wrapping, and per-day-first-on ignores mid-day interruptions. An
unresolvable zone name falls back to UTC, mirroring the chart code.

The wire change is additive: the existing light-cycle GET now may
carry an `observed` block (bound entity id, learned on-time, learned
hours-on), flattened beside the stored fields and omitted when the
grow is unbound, the history is dataless, or HA is unreachable.
Fail closed: the editor shows only the editable defaults.

Derivation is lazy: computed on page loads and binding changes, never
a background job. A 60 s per-grow cache absorbs repeated loads; a
bindings PUT or grow delete invalidates it, so a rebind shows its
new entity immediately. The editor renders the block as a display-only
caption — the per-phase fields stay editable defaults with
reset-to-default, and nothing is ever written back from reality
(ADR 0002).

Lint-policy exceptions (`#[allow]` register) — ticket 03 addition:

| Crate | Items | Lint | Reason |
|---|---|---|---|
| leaflog-core | fn `observed_cycle` | `clippy::cast_possible_truncation`, `clippy::cast_precision_loss`, `clippy::cast_sign_loss` | Epoch seconds sit far below f64's exact-integer range; results are rounded and clamped before narrowing |

---

## 2026-11-18 — quick add collapses into a dropdown menu (ticket 06)

### D099: quick-add icons via leptos_icons + Lucide (icondata_lu)

The sixteen-button quick-add row became one daisyUI dropdown at the
same spot (spec 95b2e66, "Quick add" implementation decision) — the
app's first dropdown. Icons come from a single family — Lucide via
`icondata_lu` — rendered by `leptos_icons::Icon` (all MIT, real
crates.io dependencies, nothing vendored). Every quick-add action maps
to one glyph; actions without a fitting glyph render none rather than
a wrong one (`PhaseChange` is not offered by the menu at all, D073's
phase picker owns it). The trigger carries a plus and a chevron icon.
No emoji anywhere in the menu.

Opening is controlled by the `dropdown-open` class only: daisyUI's
`:focus-within` auto-open is suppressed for `.dropdown.quick-add` in
`tailwind.css`, because Escape hands focus back to the trigger and the
auto-open would visually reopen a menu whose `aria-expanded` says
`false`. Keyboard semantics follow the ARIA APG menu-button pattern
(arrows, Home/End, Escape, Tab-out and outside-mousedown close);
picking an action opens the inline logging form card with the same
draft semantics the chip row had (D069) and moves focus onto the card.

| Crate | Item | Allow | Reason |
|---|---|---|---|
| leaflog-frontend | component `quick_add::QuickAddMenu` | `clippy::too_many_lines` | Declarative view code (menu markup plus its keydown handlers), not logic; same exception as the other large `view!` components |

---

## 2026-11-18 — HA theme matching (ticket 07, grow-page rework)

### D100: the grow app wears the parent HA theme — computed-style read, daisyUI oklch overrides, silent fallback

Leaflog adopts the grower's Home Assistant frontend theme inside the
ingress iframe. Mechanism: HA's own `applyThemesOnElement` writes the
live theme as inline custom properties on the parent
`document.documentElement`, so the app reads the parent root's
**computed** style (that resolves HA's `var()` indirections like
`--primary-color: var(--ha-color-primary-40)`) and maps:

- `--primary-color`/`--accent-color` → `--color-primary`/`--color-accent`,
- `--card-background-color` → `--color-base-100`,
- `--primary-background-color` → `--color-base-200`,
- `--divider-color` (alpha flattened over the page background) →
  `--color-base-300`,
- `--primary-text-color` → `--color-base-content`,
- `--success/-warning/-error/-info-color` → the same-named daisyUI slots,
  each individually optional — a missing one keeps the built-in value.

Content (foreground) colours for primary use HA's `--text-primary-color`
when present, otherwise HA's own contrast rule (white vs `#212121` at a
6:1 threshold against the fill); state and accent contents always use the
contrast rule. HA's `--secondary-background-color` has no clean daisyUI
counterpart (the secondary/neutral slots are barely used in the app, one
chart legend probe) and stays unmapped — leftover built-ins are accepted.

The overrides are written as inline custom properties on the app's own
root element (`body` sits outside the mount div, so the root is the
only override point that covers it) plus a `color-scheme` derived from
the page background's lightness. Dark/light follows the parent
implicitly, and there is no theme picker or toggle anywhere. D135
amends the original serialization: the overrides were first written as
`oklch(...)` (chart-invisible, see D135) and are now comma-syntax
`rgb()`/`rgba()` values. A `MutationObserver` on the parent root's
`style` attribute re-runs the read+map, so a theme or dark-mode flip in
HA re-dresses the app live without a reload. Colour math
(hex/rgb/rgba parsing, alpha flattening, WCAG contrast, Ottosson
rgb→oklch) lives in `leaflog-core::theme` as pure unit-tested
functions; the frontend only bridges DOM and applies.

The fallback to the built-in theme is mandatory and silent. No parent
(standalone), a cross-origin or sandboxed parent, or any missing or
unparsable member of the six core variables (primary, accent, primary
background, card background, divider, primary text) leaves the built-in
palette untouched — including clearing previously applied overrides when
a re-read degrades.

Fixing that fallback surfaced a latent wiring gap
from D064: the built-in light theme had never actually applied. The
`--default` flag sat on the daisyUI `themes:` line where custom
themes ignore it — the light palette only existed under
`[data-theme="leaflog"]`, which nothing sets, so light-preference
browsers rendered with no theme variables at all (dark worked via its
`prefersdark` media block). The fix is `default: true;` on the light
custom-theme block in `tailwind.css`, emitting it on `:where(:root)`;
the `prefersdark` dark block still wins for dark-preference browsers
(higher specificity, later in the file).

### D101: the parent-theme read rides an undocumented HA surface — sandbox or realm changes break adoption silently

Everything D100 reads is undocumented surface. The HA frontend docs
describe theming (variables, `applyThemesOnElement`) but nothing
promises that the ingress iframe's parent stays same-origin-readable.
The current `ha-panel-app.ts` (re-checked 2026-11-18 at
https://contributors.home-assistant.io/frontend/architecture/theming/ and
the panel source) mounts ingress apps in a plain same-origin iframe with
no sandbox attribute — the ticket's "sandboxed allow-same-origin" claim
is already outdated. An in-source comment notes "CSS variables
don't cross the iframe boundary", which is why a JS computed-style read
is needed at all. Any future HA release could add `sandbox` without
`allow-same-origin`, split origins, or reshuffle the `--*-color` names,
and every one of those degrades to exactly the documented fallback:
built-in palette, no user-visible state, no console noise. The same
fragility guard covers the DOM detail the implementation leans on: the
parent document lives in another realm, so `instanceof`-based casting
(wasm-bindgen's `dyn_into`) rejects it even same-origin — the read walks
`document`→`documentElement` reflectively and unchecked-casts, which
stays correct because `getComputedStyle` and `MutationObserver.observe`
dispatch on internal slots, not realm. The dev-only `/theme-harness`
page (never in `dist`, gated to `Mode::Dev`) is the regression seam for
all three paths — adoption, live re-adoption, fallback — and any HA-side
breakage shows up there as a red e2e, not as a silently unthemed app.

---

## 2026-11-18 — the Germination pick owns the start date (ticket 04)

### D098: recompute, not migrate — the pick re-dates stored grow days in one transaction

A Germination pick now writes the grow's `started_on`: the anchor is
the pick's local calendar date in the canonical timezone (a new
`leaflog_core::tz::local_date`, mirroring `day_number_local`), so the
pick row itself lands on day 0 whatever the wall clock. Every stored
grow-day value is then recomputed from its own timestamp —
`action_log.occurred_at` and `photo.captured_at` — under the new
anchor, inside the same SQLite transaction that moves the anchor and
inserts the pick (the `unchecked_transaction` pattern, D012). A
re-dating step that fails aborts the whole pick; nothing half-lands.

No migration: recomputation beat a schema change because the stored
columns already carry the timestamps they need, and `feed_plan_day` is
index-based with no timestamp, so its day numbers keep their
day-index meaning untouched. A stored timestamp that does not parse
fails the transaction as `StoreError::Unparsable` rather than
silently keeping the old day. Scope notes: photos keep their phase
labels (only day values move); editing a germination row through
`PUT /api/actions/{id}` does not re-anchor — a pick is a create; and
the forecast pin mechanism (D073) is unchanged, it just reads the
re-dated rows. Other picks and plain actions never touch
`started_on`.

---

## 2026-11-18 — Phase day badge (grow page rework, ticket 05)

### D104: Phase day anchors on the raw transition event, not the clamped window start

_(Numbered D104 per the ticket's instructions; D097 was the last
number in use on this branch.)_

The spec pins the Phase day to "each phase's transition event" but
leaves open which number the badge reads when a pick is backdated
hard: the raw event day, or the forecast window start. The two
differ. The engine clamps projected windows so they stay contiguous
for the Gantt: a flip on day 3 under a projected seedling window of
6–23 pushes the flower window start to day 6, while the timeline
still records the flip on day 3.

The badge reads the raw event day — `leaflog_core::forecast::phase_day`
over `Actuals`, with day 0 being the transition day — so late diary
entries stay truthful about how long the phase has run. The Gantt
and the charts stay on the Day count; re-anchoring them to Phase day
is explicitly out of scope for the rework.

---

## 2026-11-17 — review fixes and retro hardening

### D083: decision ids are unique — the `decision-ids` gate

The decision log's numbering failed twice in the same way: parallel
tickets numbered from different bases and claimed the same D-number.
D012 and D013 each headed two decisions — the M2-era storage pair
(SQLite via rusqlite, migration scope) and a later pair (bundled
equipment seed data, offset-less action timestamps) — and the
feature-strip tickets re-created the failure mode, with D078 claimed
twice and sorted by hand mid-run. The `just decision-ids` recipe
makes the collision mechanical: every `### D<3digits>:` heading in
this file must be unique, or `just ci` fails naming the offenders.

The one-time cleanup renumbers the later-chronological pair onto the
next free numbers — equipment seed data D012 → D081, action
timestamps D013 → D082 — keeping the entries in their dated sections
with a note, and repoints D075's supersede list, which meant the
equipment decision. The earlier M2 pair keeps D012/D013; every other
inbound reference (the single-connection notes in the store, the
THREAT-MODEL migration row) already meant that pair.

### D084: the ci gate self-serializes on a host flock

Two full `just ci` gates running at once on the 14 Gi dev host were
OOM-killed, so the gate now self-serializes: `just ci` runs its
implementation (`_ci-impl`, the same recipe list as before) under
`flock /tmp/leaflog-fs/ci.lock`, and a second concurrent gate waits
instead of racing. CI is unaffected — its jobs call `just e2e` and
`just lint-prose` directly on their own runners, and `just ci` is the
only gate in its job. A host without `flock` runs unlocked (the
skip-if-not-installed pattern). Do not wrap `just ci` in an outer
flock of the same file: the gate holds the lock itself, so a second
flock of that path would wait on it forever.

### D085: e2e fails fast on busy ports

The e2e stack binds two fixed ports (app and mock Supervisor). When a
stale stack held one, the run surfaced it only after the full
frontend build — as a dead backend or a health poll answered by
someone else's process. The `e2e` recipe now probes both ports before
any build work and fails immediately, naming the busy port and the
remedy: stop the stale stack, or pick free ports with
`just e2e_port=<port> e2e_mock_port=<port> e2e`. The post-launch bind
check stays: it catches a backend that dies between the probe and its
own bind.

### Lint-policy exceptions (`#[allow]` register) — review additions

| Crate | Items | Lint | Reason |
|---|---|---|---|
| leaflog-backend | store fn `grows::map_grow` | `clippy::too_many_lines` | Flat row-to-struct mapping of the grow's columns, not logic; splitting would obscure the column list |
| leaflog-core | fn `env::advisor_watts` | `clippy::cast_possible_truncation`, `clippy::cast_sign_loss` | The value is rounded and floored at 1 (positive) before the cast, and f64→u32 casts saturate rather than wrap |

---

## 2026-11-16 — feature strip: strains, seed bank, spaces, equipment catalogue

### D075: the grow carries strain, tolerance and lamp facts; catalogue features are removed

Stripping the app back to a single-grower diary removes four features
outright: the strain database (and its 15 bundled records), the seed
bank (batches + germination log), grow spaces, and the equipment
catalogue (lights/tents/fans plus the bundled equipment seed data).
What replaced them lives on the grow itself:

- `grow` gains `strain_label` (free text), a photoperiod toggle
  (Photoperiod/Autoflower), `heat/cold/light_tolerance`
  (Sensitive/Average/Tolerant, default Average), `real_watts` and
  `dimmable` — the last five presented as an Advanced Settings section
  in the UI.
- Forecast, feed-fit and the phase picker read the photoperiod from
  the grow. The tolerance threshold shifts (D030's `shifted` logic)
  and the lamp advisor (D044's 330 W fallback) keep their logic and
  change only their source: the grow, not a strain record or the
  space's strongest light.
- History's yield aggregate keys on `strain_label`. The yield
  write-back (D055, SPEC §4.14) has no destination and is deleted.
- HA entities enter the app only as per-grow sensor bindings (the
  existing `sensor_binding` rows). The space-seeded binding defaults
  (D067) disappear; sensors are bound on the grow page, and onboarding
  step 1 becomes exactly that.

Supersedes D081, D014, D015, D043, D044, D045, D049, D050, D051,
D052, D053, D056, D067 — their subject matter is deleted. THREAT-MODEL
R3 (the strain `source_url` link) closes with the catalogue, and the
third-party licence burden of the bundled strain records goes with it.
Migration V14 hard-drops `strain`, `seed_batch`, `germination_log`,
`grow_space`, `grow_space_equipment`, `equipment_item` and the dead
`grow` columns, deriving each surviving grow's `strain_label` and
photoperiod from its former strain link (tolerances default to
Average); dropped rows are unrecoverable, so `/data` is backed up
before upgrading. SPEC §4.1/§4.4/§4.13/§5.4/§13 and AGENTS.md's
strain/equipment clauses are rewritten to match; the grow-science
seed-data discipline stays for whatever preset data remains.

### D076: V14 grow-field choices — float watts, inline UI strings

Ticket 01 (the additive expand step) settles three small shapes the
spec leaves open. The grow's `real_watts` mirrors the equipment
catalogue's field of the same name: `REAL` in SQLite, `Option<f64>`
in Rust, negatives rejected with the same message — same concept,
same representation. Because `f64` carries no `Eq`, `Grow` and
`GrowInput` drop their `Eq` derive (nothing keyed on a grow needs
it); the later ticket that wires the lamp advisor converts to the
`u32` its input wants. "Start next run" copies the new fields along
with substrate and the feed template, so a rerun keeps the strain
label, photoperiod, tolerances and lamp facts of the grow it comes
from. The grow form's new strings ("Strain label", "Advanced
settings", the tolerance and lamp labels) are inline English like
every other form string: the locale-catalog system with compile-time
key parity is still future work (the `leptos_i18n` milestone), so
there is no catalog to join yet. V14 as shipped only *adds* the
nullable columns — the label/photoperiod backfill from the strain
links stays in the later drop migration, exactly as D075 describes.

### D077: grow-sourced engine defaults — the auto total window, the watt conversion, the type relocation

Ticket 02 re-sources the forecast, feed-fit, threshold shifts, lamp
advisor and phase picker from the grow (D075). Three shapes it
settles. First, the auto default: the SPEC's autoflower window
(~9–11 weeks from seed, §4.5) was previously only reachable through a
strain record; a strain-less auto actually finished at flip + default
flower days (~day 94). The grow's toggle now carries the default
directly: `forecast::AUTO_TOTAL_DAYS = (63, 77)` from seed, anchored
on `forecast::AUTO_FLIP_DAY = 28`, with `input_for` deriving the
auto's flower window as the total minus the age flip — so a default
auto's forecast (harvest day 70, band 63–77) finally matches the
documented default. Second, the watt conversion the D076 note
promised: `env::advisor_watts` maps the grow's `Option<f64>
real_watts` to the advisor's whole-watt `u32` — `None` falls back to
the D044 330 W fixture (`env::DEFAULT_FIXTURE_WATTS`), a recorded
value rounds to the nearest watt and never lands below 1. Third,
`PhotoperiodType` and `Tolerance` move from `strain.rs` to
`grows.rs` — grow attributes per the glossary — with `strain.rs`
re-exporting them until ticket 05 deletes the catalogue, so
recommendation modules no longer name the strain module at all.
The advisor's caution text says "plant", not "strain", to match.

### D078: the onboarding bind step defers its binding writes to the created grow

Ticket 04 (D075's spaces/equipment removal) collapses the wizard's
equipment and space steps into one "Bind sensors" step. A binding
hangs off a grow (`sensor_binding.grow_id`), and the wizard binds
before any grow exists — so step 1 only collects role → entity picks
locally (the same pickers the grow page renders, driven by the
unchanged `GET /api/ha/entities`), and the finish handler applies
them with one `PUT /api/grows/{id}/bindings` right after it creates
the grow and its plants. The visible order matches the spec's
"bind sensors, then create the grow" while the storage keeps its one
owner of bindings; skipping step 1 writes nothing. The wizard state
endpoint (`GET /api/onboarding`) shrank with the same removal: it
reports only `show_wizard`/`dismissed`/`has_grows` — spaces and
equipment no longer keep the wizard alive. One small side effect of
the equipment page's deletion: the grow page's dead-binding drift
banner is now where a bound entity id renders as text, so the
wrap-anywhere `entity-id` treatment (the long-id overflow fix, and
its e2e regression) moved there from the equipment card.

### D079: V17 backfill never clobbers; unlabelled grows aggregate under one key

Ticket 05 (the catalogue drop) settles three small shapes. First, the
V17 backfill is a *fill*, not an overwrite: a grow linked to a strain
adopts the strain's name and photoperiod only for the fields it has
not set itself. Between V14 and V17 the grower could already edit
`strain_label` and the toggle directly, and D075's "the migration does
not rewrite my history" applies to those edits too. Second, the
history aggregate's key for grows without a label changes from the old
`"unknown"` sentinel (which named a missing catalogue lookup) to
`"unlabelled"`, which names the actual state after D075: a grow whose
free-text label is empty. Third, the substrate-profile and generic
feed-template seeding moves out of the strain seeder (it used to run
as `seed_strains`'s side effect) into its own `seed_feed_presets`
boot step, so first boot keeps seeding feed presets after the strain
bundle — and the seeder itself — are gone.

### D080: docs sweep — the flower override loses its name, SPEC keeps its numbering

Ticket 06 (the docs sweep) settles two small shapes. First, the
forecast seam's `strain_flower_days` input becomes
`flower_days_override`: no strain feeds it any more, and the old name
said otherwise. Call sites and tests follow; `input_for` still fills
it only for the auto default window. The lamp advisor's `confidence`
doc no longer promises a "high with a PPFD map" tier — the engine has
always emitted "low", and no fixture map exists after D075. Second,
SPEC.md keeps its section numbering while rewriting the removed
sections in place (§4.1/§4.4/§4.13/§5.4 stay as headings marked
"removed, D075"), so the cross-references from code comments, tests
and the surviving sections survive the strip. THREAT-MODEL's stray
references to bundled strain records and the CSV/JSON strain import
are reworded to the surviving feed/substrate presets and a generic
future data import.

---

## 2026-11-17 — the coach sees the real light state; the spec closes out (ticket 08)

### D096: the coach resolves the light state live map → snapshot → Light Cycle

_(Numbered D096 in the 2026-11-17 merge with the released
feature-strip stream: the entry first shipped as D085 on this
branch, a number the stream's own v0.7.0 decision already holds;
that stream keeps its number.)_

`grow_coach` no longer hardcodes `light_on = true`. At call time it resolves:

1. **The bound light entity's latest known state.** The live entity map first —
   it is the WebSocket subscription's current snapshot and costs one in-memory
   read. When the map has nothing (HA unreachable, entity not yet subscribed),
   the newest auto-captured `light` snapshot row speaks.
2. **The grow's Light Cycle, evaluated for "now".** The same expansion the bands
   use, through the new core point query `schedule_light_on_at`: expand a window
   straddling the instant, read off the covering interval. Interval ends are
   exclusive, so an instant exactly at lights-off is already dark. This is also
   the whole answer when nothing is bound, and the fallback for a bound entity
   with no known state.
3. **No source at all keeps the lights-on assumption** — the corridor's
   convention for an unknown state (D094), and the only reading the unlit
   phases admit.

The auto-logged `lights` entries were considered as a source and rejected.
Their state lives in free-text notes ("auto: light on"), not structured data;
parsing notes would freeze the wording for users. The live map plus snapshots
cover the realistic cases.

The night VPD tip now reads "lights off: keep close to daytime; watch the RH
spike". The old "(lights off: run higher)" contradicted the research: measured
VPD falls on its own as the room cools (research caveat C2; Pulse Grow and
Black Dog LED night sections). The tip keeps the day band's numbers on
purpose — night guidance is "hold near the day band" — and the RH spike stays
the watch item. Core tests pin the tip selection by state.

Supporting fix in `mock-ha`: the session doc claimed `toggle_light` "forces a
state-changed push on the next tick", but `tick_changes` never included the
light. The flip never reached subscribers. The session now tracks the light
state it has pushed and includes the entity only on an actual change — HA
pushes deltas, and re-sending an unchanged binary state every 2 s would trip
the auto-log into writing a `lights` entry per tick.

### D097: the Light Cycle spec closes out — obligations verified, glossary aligned

_(Numbered D097 in the 2026-11-17 merge with the released
feature-strip stream: the entry first shipped as D086 on this
branch, a number the stream's own v0.7.0 decision already holds;
that stream keeps its number.)_

Closeout state of the "Light Cycle stepped bands and ECharts chart overhaul"
spec:

- SPEC §4.9 describes the implemented precedence: lights-on and lights-off
  targets exist per phase, the bound light entity's history wins, the Light
  Cycle fills the gaps, neither source keeps a single band, and the coach
  resolves the same way. The phantom `preset_env` tables in SPEC §8 stay,
  deliberately — separate cleanup, out of scope.
- GLOSSARY.md coherence pass: added the missing agreed terms Lights-On Period,
  Lights-Off Period and Target Band. The Light Cycle entry lost its
  storage-speak ("nullable"). No duplicates, no drift, definitions stay
  implementation-free.
- Obligations discharged: the AGENTS.md architecture line names npm + esbuild
  for the chart bundle (D088); `docs/adr/0001-echarts-rendering.md` exists;
  the decisions doc carries the night leaf offset (D086), the VPD clamp
  (D087), the ECharts tooling (D088), the Light Cycle model (D089), the band
  precedence and corridors (D093–D094), and everything since.
- Story 22's binding-UI obligation verified end to end: the Light role's
  picker lists every entity (no domain filter anywhere in the chain), and a
  `switch.*` on/off entity bound to the Light role drives the chart
  staircase exactly like a `light.*` fixture (the mock now serves
  `switch.grow_panel`; integration test
  `grow_history_steps_follow_any_on_off_entity_bound_to_light`). The
  binary_sensor.* domain reads the same `"on"`/`"off"` states through the
  same parse, so it is covered by the same rule rather than its own mock
  entity.

Open ideas, none blocking:

- **Value-axis tick labels in the HA unit system.** The temperature axis
  renders "20.0 °C / 68.0 °F" per tick (ticket 02 called it cluttered).
  Per-system ticks need plumbing that does not exist yet: nothing exposes the
  HA unit system to the frontend (the bridge caches only the config
  timezone), and the card's formatter is a plain `fn(f64) -> String`, not a
  unit-aware closure. Judged more feature than polish, so skipped. The axis
  name already declares both units, and the tooltip keeps dual-unit text.
- **Alert evaluation against night bands** (research caveat C3) and
  **suspending germination-dome VPD band checks** (C4) — future work, as the
  spec's out-of-scope list records.

---

## 2026-11-17 — the Target Bands step between day and night (ticket 07)

### D093: the light-state timeline wins by source — sensor staircase first, schedule fills the gaps

_(Numbered D093 in the 2026-11-17 merge with the released
feature-strip stream: the entry first shipped as D082 on this
branch, a number the stream's own v0.7.0 decision already holds;
that stream keeps its number.)_

The history endpoint resolves one lights-on/off timeline per Chart
window, by precedence:

1. **A bound light entity's real history wins wherever it has
   in-window readings.** The staircase semantics match the light
   chart: each reading's state holds until the next reading, and the
   last reading holds until the window end. Any positive value counts
   as lit (a dimmer at 42 % is a lit fixture); exactly zero is dark.
2. **The stretch before the first reading belongs to the Light
   Cycle.** A reading's state cannot be projected backwards, so the
   schedule covers that prefix (clipped at the first reading). When
   no light entity is bound, the schedule owns the whole window.
3. **Neither source → no light state.** The band stays single, as
   before ticket 07.

Every grow has a Light Cycle (stored default = cited presets), so
unbound grows step day/night out of the box; the single-band path
survives only for the unlit phases. The schedule anchors at the
lights-on wall-clock time in the grow's canonical timezone and lasts
`hours_on` **absolute** hours, so the on-length survives a DST
transition while the anchor stays local — the convention
`phase_spans` already uses for phase boundaries.

A failed HA fetch of the *light* entity never degrades the chart:
the schedule covers the window instead, and the `degraded` flag
stays bound to the charted role's own fetch. The default Light Cycle
(06:00, strain-aware hours) is a grower-preference anchor marked
unverified in `light_cycle.rs`.

### D094: band segments grow a light-state dimension; CO₂ gets its first corridor

_(Numbered D094 in the 2026-11-17 merge with the released
feature-strip stream: the entry first shipped as D083 on this
branch, a number the stream's own v0.7.0 decision already holds;
that stream keeps its number.)_

`BandSegment` (and the frontend's `BandSegmentData`) carries
`light_on: Option<bool>`. `None` covers the unlit phases (drying and
curing never split) and the no-light-state case. The pure builder
`build_light_bands` intersects phase spans with the light timeline,
computes each piece's corridor, and merges neighbours that agree on
`(min, max, phase, light_on)` — a month of steady nights is one
region, not 60. The comparison is exact on purpose: range edges are
preset constants copied bit-identical (the D074 rationale again), so
the merge carries a scoped `#[allow(clippy::float_cmp)]` with the
reason inline, and the butt-join check `last.end == segment.start`
carries `#[allow(clippy::suspicious_operation_groupings)]` the same
way. The endpoint's response-reduce helper keeps a
`#[allow(clippy::type_complexity)]`: its four-tuple mirrors the
`GrowHistory` fields one to one.

Corridors per state: temperature uses the lights-on §5.2 range by
day and the researched lights-off range by night. VPD swaps to the
night band. The humidity band solves the RH window at the segment's
actual **temperature** mean with the matching leaf offset (−2 °C
day, −1 °C night) — the humidity-as-temperature bug is fixed at the
root, with the temperature series fetched for the humidity chart.
Segments without in-segment points have no honest mean and emit no
humidity band. CO₂ gains its first corridor: 800–1,500 ppm while
lit, ambient 400–450 ppm in the dark, the lights-on target kept
when the state is unknown.

The frontend needs no new drawing logic — the option builder
already rendered one `markArea` region per segment, so varying
ranges step for free. The e2e seam (`16-stepped-bands.spec.ts`)
asserts the visible half: multiple filled regions of differing
geometry inside the chart SVG, fed by a grow whose Light Cycle is
set and, separately, by the bound light's fixture staircase.

### D095: the mock's light history is a request-anchored on/off staircase

_(Numbered D095 in the 2026-11-17 merge with the released
feature-strip stream: the entry first shipped as D084 on this
branch, a number the stream's own v0.7.0 decision already holds;
that stream keeps its number.)_

`GET /core/api/history/period` for `light.grow_led` now returns a
deterministic off→on→off staircase stamped relative to request time
(off at now−23 h, on at now−20 h, off at now−18 h), in the
documented `minimal_response` shape. Sensor histories keep their
canned 2026-11-08 points — nothing asserted on those timestamps.
The relative stamping keeps the staircase inside any rolling window
on every run date, which is what the bound-light integration test
and `16-stepped-bands.spec.ts` both lean on.

## 2026-11-17 — the pair scatters move onto ECharts; unbound cards stop rendering (ticket 04)

### D092: every chart is an option-built chart; the card-visibility rule lands

_(Numbered D092 in the 2026-11-17 merge with the released
feature-strip stream: the entry first shipped as D081 on this branch,
a number the stream's own decision already holds; that stream keeps
its number.)_

The pH/EC pair cards now render through the same pure option builder as
every other chart (D090): `role_style` maps the pair roles to a
`SeriesKind::Scatter` drawing mode, and the builder emits two named dot
series — `Input` in the theme accent (`text-primary` probe, the old
`fill-primary`) and `Runoff` in a second, distinct colour probed from
`text-secondary` (the old `fill-secondary`). The runoff values join the
value-axis range so the compare dots can never sit off-axis. With the
pair migrated, the hand-rolled SVG renderer is gone entirely: ticket 03
kept `ChartSvg` alive for pH/EC behind a `TEMPORARY` marker, and its
small `padded_value_range` helper dies with it. No hand-rolled chart
code remains; the Gantt and feed-fit bars stay inline-styled by design
(out of the charts overhaul's scope).

Choices worth remembering:

- **`step: bool` became a `SeriesKind` enum.** A third drawing mode
  (scatter) arrived, and two booleans with a never-both invariant is
  worse than an honest enum: `Line`, `StepLine` (the light staircase),
  `Scatter` (the pair roles).
- **The scatter series carry names; the line series stay unnamed.** The
  tooltip closure now renders one line per axis-trigger entry and
  prefixes the series name when there is one, so the pair tooltip reads
  `Input: 6.2 — 2026-11-16 14:03 UTC` over `Runoff: 6.8 — …`, while the
  continuous charts keep the exact `value — time` line they always had.
- **The compare colour's probe class lives in a string literal.** The
  Tailwind scan picks tokens out of the Rust sources, and
  `text-secondary` appears nowhere else, so the probe call itself is
  what gets the utility compiled (the same accident `text-primary`
  already relies on through its doc comment).
- **A black probe result now means "styles not ready".** Writing the
  distinct-colour e2e exposed a latent bug from ticket 02: if the chart
  effect runs before the stylesheet applies, `getComputedStyle` returns
  the unstyled initial `rgb(0, 0, 0)` and the option baked black chrome
  (dots and axes) into every first paint. Black is never a leaflog
  theme colour, so the probe now rejects it and the chart draws with
  the light-palette fallbacks instead; once styles are loaded the
  probes resolve the real theme colours as before.
- **The card-visibility rule: `bound` decides, nothing else renders.**
  `HistoryChart` gates the whole card on the loaded response's
  `bound` flag — no sensor, or no pH/EC entries, means no card, no
  placeholder. A dead binding is `bound: true` (the binding exists), so
  its card stays and the env dashboard's No-data banner names it. A
  bound role whose history fetch fails keeps its card too: a failed
  fetch consults the bindings endpoint, and a bound role renders a
  degraded banner naming the failure instead of vanishing. The
  glossary's rule holds — a dead binding is the only state the page
  may call "no data". Unbound roles, and the pH/EC log roles a failed
  first fetch cannot classify, stay hidden.
- **The visibility gate is a reactive block, not `Show`.** A `Show`
  children closure must be `Fn`, and the card carries the children slot
  (the soil band editor, D091) — building it inside a `Fn` closure does
  not type-check. The gate is `{move || data.get().filter(bound)}`,
  the same declarative pattern the env dashboard uses; the editor
  re-mounts with its card and its signals re-run.
- **11-soil-band e2e runs on a dedicated bound grow.** The landing
  page's grow pick is not deterministic under the parallel suite, and
  an unbound grow would now legitimately hide the soil card, so the
  flow binds `sensor.grow_soil_moisture` and navigates to its own grow
  page instead of `/`.

---

## 2026-11-16 — every continuous-role chart on ECharts (ticket 03)

### D091: the option builder serves every continuous role; the band editor moved into the soil card

_(Numbered D091 in the 2026-11-17 merge with the released
feature-strip stream: the entry first shipped as D080 on this branch,
a number the stream's own decision already holds; that stream keeps
its number.)_

All six continuous-role cards (temperature, humidity, VPD, CO₂, light,
soil moisture) render through the same pure option builder
(ticket 02's seam, D090). `role_style` maps the history response's
role to the value-axis unit name (`°C / °F`, `%`, `kPa`, `ppm`, and
`on / off` for the binary light), so a card's mount passes only its
formatter; the axis-name choice and the formatter can no longer
disagree. The per-role value formatting is unchanged: `58 %`,
`0.85 kPa`, `900 ppm`, `on`/`off`.

Choices worth remembering:

- **The light staircase is a native step series.** The option sets
  `step: "end"`, which holds each value until the next reading's x,
  then jumps — the exact semantics of the deleted `step_points`
  vertex expansion. No points are invented; the series data stay the
  raw `[epoch ms, value]` pairs.
- **CO₂ keeps no bands, and that renders cleanly.** The backend ships
  no CO₂ band source today, so the builder emits zero `markArea`
  regions and frames the axis on the readings alone (unit-tested).
  Ticket 07 adds the stepped day/night bands.
- **The soil band editor lives inside the soil card.** `HistoryChart`
  grew an optional `children` slot rendered under the chart, and the
  soil mount passes `<BandEditor />`. The accessible field labels
  ("Band min %" / "Band max %") are untouched; the e2e flow scopes to
  the card by its heading, so the relocation is what the test pins.
- **The hand-rolled SVG is gone except the pH/EC scatter.**
  `geometry()`, `ChartGeometry`, `step_points` and their tests are
  deleted. The coordinator's boundary note keeps the event-dot
  component alive until ticket 04 swaps pH/EC to an `ECharts` scatter
  and removes the last SVG code; it is marked as temporary at the
  component. The scatter's dot scale keeps the same padding rule in a
  small `padded_value_range` helper that dies with the rest.

## 2026-11-16 — temperature chart on ECharts (ticket 02)

### D090: the option-builder seam replaces the SVG geometry seam; the chart window vocabulary changes

Renumbered twice: from a first draft D078 in the ticket 02 branch
(ticket 05's Light Cycle decision had landed as D078 while this ticket
ran), then from D079 in the 2026-11-17 merge — the released
feature-strip stream claims D079 — so D090 is the authoritative number
for this entry.

The temperature card now renders through `ECharts` (ADR 0001, D088).
A pure function in `chart_option.rs` turns the history response into
the option JSON: axes, the dual °C/°F unit label, gridlines, the
hover tooltip, explicit padded axis bounds (the headroom rule,
carried over from the old `geometry()`), and the Target Band regions
as `markArea` pairs clipped to the window. The Leptos side only
mounts: it probes the active daisyUI theme's computed colours for the
option, passes the JSON with `serde-wasm-bindgen`, and drives
`window.echarts` with `js_sys` calls — no hand-written application
JavaScript. The value-axis and tooltip formatters are wasm closures
handed over with `Closure::into_js_value`, so the JS GC owns their
lifetime after the handoff.

Choices worth remembering:

- **The option crosses the wasm boundary as plain JSON objects.**
  serde-wasm-bindgen's default serializes a `serde_json::Value::Object`
  as a JS `Map`, and `setOption` reads plain objects only — a Map
  option renders a bare frame with no complaint. The option serializes
  with maps-as-objects, the axis/tooltip formatter closures attach to
  the builder's single `yAxis` object (an array-indexing attach would
  silently skip), and the time axis is pinned to the Chart window's
  bounds so sparse data cannot zoom the axis in. The e2e suite
  therefore asserts the rendered DOM — axis name, tick labels, line
  path, hover tooltip — not just the Rust-side JSON.
- **The aria-label contract moved to the SVG root.** The hand-rolled
  chart was one `<svg role="img" aria-label="<role> history">`; the
  e2e suite locates that element. `ECharts` renders its own root, so
  the component stamps `role="img"` and the same label onto the
  rendered root after init — the contract survives the migration.
- **Colours are probed, not hard-coded.** Both daisyUI themes are
  active by `prefers-color-scheme`; the option's colours come from
  `getComputedStyle` on throwaway probes carrying `text-primary` /
  `text-base-content` classes, so the chart follows the theme. The
  band tint rides on `opacity` instead of an alpha colour, because
  SVG attributes (where zrender paints) do not resolve `var()`.
- **Chart window toggles read 24h / 7d / 30d everywhere.** The old
  "Day" collided with the Light Cycle's day (new GLOSSARY entry
  "Chart window"). API labels stay `day` / `week` / `month`.
- **The i18n gap is real but empty.** The ticket's "locale catalogs
  keep key parity" criterion has no runtime target: the locale-catalog
  effort is still spec-side, and the app ships inline English strings
  (the BandEditor precedent, also noted in D089). The renamed
  captions are plain English strings; when catalogs land, these keys
  migrate with the rest.

## 2026-11-16 — the per-grow Light Cycle (ticket 05)

### D089: the Light Cycle is grow columns, not a settings key

_Renumbered twice: from a first draft D075 (while this ticket ran,
D075–D077 went to the night leaf offset, the VPD zero clamp and the
ECharts bundle) and again from D078 in the 2026-11-17 merge — the
released feature-strip stream claims D078 — so D089 is the
authoritative number for this entry._

The Light Cycle (one lights-on local time plus hours-on per lit
phase) belongs to one grow, like the strain or the start date, so it
is stored as a nullable JSON column on `grow`
(`light_cycle`, V18) — not as a key under `settings`, which is
global. The soil-moisture band override kept its settings key
because it is app-wide; a Light Cycle per grow under settings would
have meant grown-up key names (`light_cycle.<grow-id>`) and no
foreign-key integrity. `NULL` means "the preset defaults apply",
which makes reset-to-default a `DELETE` on the cycle endpoint that
writes `NULL` — the same cleared-override shape the soil band uses.

The whole document is validated in Rust
(`leaflog-core::light_cycle`): a bad time or out-of-range hours
answers a clear 400. The defaults are pure functions of the phase
and the strain's photoperiod type, shared by backend, editor
placeholders and the phase picker's derived signal. Photoperiod
defaults are 18/6 from germination through veg and 12/12 flower
(SPEC §5.1; GrowWeedEasy's light-schedules guide — seedlings start
in the vegetative stage on the same 18/6). Autoflowers get 18 h long
days throughout (SPEC §5.1 "commonly 18–20 h", low end kept so a
dark period remains; research caveat C6). The 06:00 default
lights-on time is marked unverified in its source label: no
published standard anchors a wall-clock on-time — it is a grower
preference.

Editor strings are plain English inline, like every existing form:
the locale catalogs the spec's Language section describes do not
exist in the codebase yet, so key parity has nothing to compile
against. When the localization layer lands, these labels convert
with the rest of the forms.

## 2026-11-16 — night presets in core (light cycle ticket 06)

### D086: lights-off maths get their own leaf offset; the night presets land as sourced constants

_(Numbered D086 in the 2026-11-17 merge with the released
feature-strip stream: the entry first shipped as D075 on this
branch, a number the stream's own v0.7.0 decision already holds;
that stream keeps its number.)_

The −2 °C default leaf offset is a lights-on assumption: under the
lamps, leaves run measurably below the air sensor's reading. In
darkness the stomata close, transpiration cooling stops, and the leaf
sits close to air temperature; Black Dog LED's VPD guide puts the
lights-off span at 0 to −1 °C. Core now carries `NIGHT_LEAF_OFFSET_C`
(−1 °C, the conservative edge) beside the default. Ticket 07's
lights-off band segments pass it in place of the default, so night VPD
and RH numbers stop carrying a cooling assumption that belongs to a
lit room.

The presets landed beside it, each row with its source label. Night
temperature corridors: seedling 20.0–23.3 °C, veg 18.3–23.9 °C,
flower 15.6–23.3 °C. Night VPD bands: germination/seedling
0.5–0.9 kPa (sources span 0.3–1.0 and the label says so), veg
0.8–1.2 kPa, flower 1.0–1.4 kPa. Both are Option-returning accessors:
drying and curing rooms run without lights, their single day bands
apply 24/7, and the accessors return `None` for them. Night CO2 is
ambient 400–450 ppm with enrichment off; the lights-on band
(800–1,500 ppm) comes from the two enrichment articles, which disagree
on the ceiling (1,200 vs 1,500 ppm), so the encoded union keeps that
disagreement visible in its label.

Two open items travel with the numbers. Inside a germination dome at
75–90 % RH the computed VPD sits far below any band, so band checks
for dome-bound grows stay suspended until a ticket takes them up. And
no university extension publishes cannabis lights-off setpoints — the
strongest anchor is the peer-reviewed hemp study (Agronomy
13(10):2636), which disagrees with hobby guides on ideal night
temperature; the ranges keep both.

### D087: the VPD derivation clamps at zero, as a tested contract

_(Numbered D087 in the 2026-11-17 merge with the released
feature-strip stream: the entry first shipped as D076 on this
branch, a number the stream's own v0.7.0 decision already holds;
that stream keeps its number.)_

The Magnus derivation in `vpd_kpa` has always applied `.max(0.0)`, so
no consumer has seen a negative value. Nothing guaranteed it: the
clamp was an implementation detail, one refactor away from vanishing,
and a saturated dark period (100 % RH, leaf cooler than air) computes
a raw difference around −0.4 kPa. The clamp is now part of the
derivation's contract: golden-value cases pin the saturation clamp, a
grid over realistic temperatures, humidities and offsets asserts
VPD ≥ 0, and the chart's derived-VPD test covers both leaf offsets at
saturation. Alert evaluation against night bands (an open item, not
yet built) inherits the guarantee.

---

## 2026-11-16 — charts move to ECharts (ticket 01, Light Cycle spec)

### D088: Charts render through a build-time ECharts bundle; npm + esbuild join the toolchain

Renumbered twice: from a first draft D075 in the ticket 01 merge
(ticket 06's night-preset decisions claimed D075/D076 on the
integration branch first), then from D077 in the 2026-11-17 merge —
the released feature-strip stream claims D077 — so D088 is the
authoritative number; branch commits from before the merges still say
D075 or D077.

The history charts leave the hand-rolled SVG path (ADR 0001 covers the
rendering trade-off). The bundle lands as a build artifact:
`crates/leaflog-frontend/charts/` is an npm project with exact pins
(echarts 6.1.0, esbuild 0.28.2, committed lockfile), and
`just build-echarts` bundles an entry module that registers line +
scatter charts, grid + tooltip components, and the SVG renderer onto
the `window.echarts` global. index.html loads it before the wasm
boot; no application JavaScript is or will be hand-written — the wasm
app will drive `echarts.init` from Rust in the chart tickets.

Choices worth remembering:

- **Barrels bypassed on purpose.** `echarts/charts` and
  `echarts/components` re-export every chart type, and the package
  marks `lib/chart/*.js` as side-effect-ful — a glob-array
  `sideEffects` form esbuild does not apply, so a barrel import pulls
  the whole library into the graph. The entry imports per-feature
  install modules instead, and the bundle sits at 517 KiB minified
  (roughly half a full-library dump).
- **Composition checks read the output graph.** The esbuild metafile
  lists every parsed file under `inputs`, but `outputs[...].inputs`
  with `bytesInOutput` says what actually landed in the bundle;
  `charts/verify.mjs` judges tree-shaking there, plus size bounds, no
  CDN host, no Node constructs, and the index.html/dist wiring. The
  checks run in `just build-echarts`, `just build-frontend`, `just
  e2e`, and the Docker build.
- **Node stays build-time.** The Dockerfile's frontend-builder stage
  installs Debian's nodejs 18 (esbuild needs >=18) for the bundle
  step; the app stage still copies only the backend binary with the
  embedded dist, so the release image keeps no Node. The AGENTS.md
  "no Node anywhere" stance is amended to "no Node in the image",
  matching the Tailwind CLI precedent (D064).
- **Out of scope, deliberately:** zoom/pan/brush components are not
  in the bundle; the forecast Gantt and feed-fit bar chart stay
  hand-rolled for now.

---

## 2026-11-16 — grow overview redesign (D073 follow-up)

### D074: `float_cmp` allowance in the chart's step builder

`step_points` (`leaflog-frontend/src/chart.rs`) turns a plotted line
into a staircase: each new value holds until the next point's x. The
step fires only when the new value differs from the held one, and
that comparison is exact on purpose — the held value is the same
copied `f64` bit pattern, not a computed float, so there is nothing
for a margin to absorb. `clippy::float_cmp` cannot see that, so the
match carries `#[allow(clippy::float_cmp)]` with the reason inline.
The paired test asserts the staircase shape without comparing
computed floats.

Also carries the planned-vegetative-weeks wiring (a nullable `grow`
column, form field and forecast input — the missing piece ticket 01
flagged), and the chart role extensions' small inline casts, whose
bounds are documented at each site.

---

## 2026-11-15 — phases become events (grow overview redesign)

### D073: Phase picks record transition events; the forecast re-anchors from them

Until now the derived forecast was the only source of the grow's
current phase: `Phase` follows from the start date, the flip and
harvest events, and the default windows, and a grower who flipped
late, harvested early, or simply disagreed had no way to say so. The
fix keeps one answer to that question: there is no override state at
all. Setting the phase from the interface records the same transition
events the forecast already consumes — Flowering records a Flip,
Drying records a Harvest, and boundaries with no canonical action
(into Seedling, Vegetative, Curing, or back to Germination) record a
new Phase-change action. The forecast re-anchors its windows from
those pins, and the environment bands, phase coach, lamp advice, and
the day-count target follow.

An override layer on top of the derived phase was the runner-up and
was rejected: it creates two answers to "what phase is this grow in"
that can disagree, and every consumer would have to pick a winner.
It also needs its own store, its own backdating rules, and its own
clearing rules — the event stream already has all three.

With picks being events, the silent four-week vegetative default for
photoperiods goes too. A photoperiod grow stays in vegetative until a
pin or a planned veg length says otherwise; the default made the
forecast show flower windows nobody planned. Autoflowers keep their
age-based flip estimate. GLOSSARY.md now carries Phase pick,
Photoperiod, Autoflower, and Grow overview.

---

## 2026-11-14 — issue tracker moves to git-bug

### D072: git-bug as the issue tracker, synced to origin

The tracker moves from local markdown under `.scratch/` to
[git-bug](https://github.com/MichaelMure/git-bug) (v0.11.0, already installed
via devbox): bugs are git objects under `refs/bugs/*`, shared between clones
with explicit `git bug pull` / `git bug push` against `origin`. The motivating
cost of the machine-local tracker was coordination between parallel sessions
(this machine and Tangled): the same D-number got claimed twice (D061) and a
release landed under us (v0.4.1). The `git fetch` discipline covers commits,
but not working state. A tracker stored as plain git refs shares that state
without new infrastructure — no GitHub token, no Issues, no bridge (the
git-bug GitHub bridge exists if mirroring is ever wanted; unused for now).

Once pushed, bug content is public on GitHub. That matches the repo's existing
posture (SPEC.md and THREAT-MODEL.md are already public), and ordinary
`git push` never carries `refs/bugs/*`, so syncing the tracker is always an
explicit step and nothing leaks by accident.

Two things deliberately stay local. Wayfinder's map/child model does not fit a
flat bug store and its files are ephemeral working state, so it keeps
`.scratch/<effort>/` (gitignored), unchanged. The released
`grow-page-correctness` batch also stays in `.scratch/` as history. The live
`localisation` effort was migrated: spec + 7 tickets, statuses became labels,
original numbers kept in titles with shortId resolution recorded in comments.

The five canonical triage roles become git-bug labels verbatim; done work is
the built-in closed status, `wontfix` is label + close. The pinned build has
the old-style CLI with three sharp edges, all recorded in
`docs/agents/issue-tracker.md`: verbs precede the bug id; `git bug bug new -t`
does not persist the title, so skills create-then-`title edit`; and every
`-F` file body silently strips `#`-led lines (commit-comment behaviour), so
heading-bearing bodies are set verbatim with
`comment edit <comment-id> -m "$(cat body.md)"`. GitHub Issues was rejected:
it needs `gh` and network for every read and abandons the local-first working
posture.

---

## 2026-11-12 — grow-page correctness (v0.5.1)

### D071: Crate-level `empty_enums` allowance on Leptos-generated code

Rust stable moved under the project between releases: devbox resolved
the floating `channel = "stable"` to 1.100.0 (2026-11-12), and that
clippy newly fires the nursery lint `empty_enums` on the builder
marker enums the `#[component]` macro generates — fourteen
pre-existing sites across nine files, none of them hand-written. With
the mandatory `-D warnings` gate that broke `just ci` on a clean
checkout, proven by a stashed-tree run.

The carve-out is one crate-root line in `leaflog-frontend`,
`#![allow(clippy::empty_enums)]` beside the existing
`multiple_crate_versions` allowance, with the reason inline. It
exists to avoid fighting things outside our control: the offending
code is generated by an upstream macro, and the toolchain level that
activates the lint is whichever `stable` devbox resolves today.
Per-item allows were rejected: they would spread across
macro-generated items in files owned by concurrent tickets, and
every Leptos upgrade would force a re-audit. The crate-root scope
is static. Pinning an exact toolchain
version was also rejected: floating `stable` is the existing policy,
and a pin only relocates the next surprise. Cost accepted: the lint
is also silenced for a hand-written empty enum in this one crate.
The backend needed no allowance; the workspace native gate passes
with this single line.

---

## 2026-11-11 — agent tooling

### D070: Engineering-agent skills use a local-markdown issue tracker

The mattpocock engineering skills (`to-tickets`, `triage`, `to-spec`,
`wayfinder`) need to know where issues live. Chose local markdown under
`.scratch/<feature-slug>/` over GitHub Issues: agent-driven spec and ticket
workflows produce working notes (specs, ticket drafts, wayfinder maps) that
belong next to the checkout, not in the public tracker. `/.scratch` is
gitignored like `/data` — machine-local state, never pushed.

Wiring lives in `docs/agents/`: `issue-tracker.md` (file conventions and
wayfinding), `triage-labels.md` (the five canonical triage roles kept verbatim
as `Status:` values), and `domain.md` (single-context domain docs — a
lazily-created root `GLOSSARY.md`; decision conflicts cite `D0xx` entries in
this file rather than a separate `docs/adr/`). `AGENTS.md` points at the three
via its `## Agent skills` section.

---

### D069: Frontend E2E — Playwright under a simulated ingress prefix

D061 (every form silently doing a native GET submit) and D066 (edit UI
that called nothing) both shipped to a release because the compiler
cannot see them: a listener for a custom event name compiles fine. Both
were found by hand-run playwright sessions that then evaporated. The
kept answer is a Playwright suite in `e2e/`. Node there is test-time
tooling only, like the build-time Tailwind CLI (D064) — nothing Node
enters the shipped image.

Harness: the `e2e` justfile recipe serves the built `dist/` through the
real backend against the mock Supervisor, on ports 8199/8198 (so `just
dev` can keep running), under the fixed prefix `/api/hassio_ingress/e2e`
and with a throwaway SQLite DB and photo dir. Every navigation and API
call in the suite goes through that prefix.

The D061 guard: each form case arms a `window` marker before submit and
asserts it survived — a native submit reloads the page and loses the
marker. Each case then reloads and asserts the data persisted. All ten
forms are covered (equipment, strain, space ×2, seed batch, grow ×2,
wizard, quick-add log, plant edit), plus the ingress/deep-link checks
and the photo upload.

Rules: one shared stack per run (`workers: 1`, numeric file order —
`01-onboarding` needs the fresh DB and dismisses the wizard for the
rest), and every new form gets a case in `e2e/src/02-forms.spec.ts`.
`just e2e` skips when node is absent, the gitleaks/deny pattern; CI's
dedicated `e2e` job installs node + chromium so the gate is real, and
release runs it through the ci workflow call.

---

## 2026-11-11 — post-M8

### D068: `cog check` ignores merge commits

The vale-gate session merged its branch with git's default "Merge
branch '…'" message, which is not a conventional commit — and `cog
check` (the first `just ci` recipe) then failed for every later
checkout, including the Image workflow on main. Merge commits carry no
changelog content, so the `cog-check` recipe passes
`--ignore-merge-commits`; branches should still land as conventional
commits.

### D067: A space's sensor items are the default env bindings; seeding only fills unbound roles

Spec §4.1 says a space's temperature + humidity sensor items "are
offered as the default env bindings for grows in it (per-grow overrides
stay)". Nothing implemented the bridge, so a sensor added on the
equipment page was write-only inventory while the live tiles read the
per-grow `sensor_binding` rows only the grow page set. Growers could
not discover the split (reported: "can't work out how to add a sensor
to equipment").

`store::sensors::seed_from_space` maps a sensor item's device class to
its binding role and inserts bindings **only for roles the grow has not
bound** — an explicit pick is never overwritten, and with multiple items
of one class in a space the first in list order wins. It runs from
three hooks: grow create, grow update (a grow moved into a space picks
its defaults) and sensor-item-added-to-space (existing grows catch up),
plus `seed_sensor_defaults` once at startup as an idempotent healing
pass for installs whose data predates the bridge. Numbered D067: while
this work was in flight the Tailwind, UI-widening and vale sessions
landed D063-D065 on main.

### D066: Grow and plant editing in the UI (the PUT endpoints existed, nothing called them)

`PUT /api/grows/{id}` and `PUT /api/plants/{id}` shipped in M2/M11, but
no page offered them: grows were create-only and plants could not be
renamed or re-weighed after the fact. The grows page and grow detail
page now share one `GrowForm` component (name, strain, space,
substrate, started-on, plus the previously UI-less `status` and `notes`
fields); `GrowInput::from_grow` in leaflog-core mirrors
`EquipmentInput::from_item` for the pre-fill. The detail page also
gains "Delete grow". Destructive (plants, log entries and photos go
with it), it asks for a `confirm()` first and redirects via
`<Redirect>` rather than `use_navigate`, whose non-`Copy` closure
cannot be captured from a reactive header render (the E0525 lesson:
handlers must stay `FnMut`; payloads are cloned per render like the
equipment page's `for_edit`). `<Redirect>` takes the **plain route
path** (`/grows`), not `route_href("/grows")`: unlike an `<A href>`,
it routes through `navigate()`, which resolves its argument against
the router base — a base-prefixed path doubles the ingress prefix and
the router falls to its fallback view. Found with the playwright smoke
(`just dev` + mock HA), the same class of catch as D061.

---

## 2026-11-11 — prose gate

### D065: Vale prose gate — LLM-tell vocabulary, 50-word sentence cap, curated write-good

`just lint-prose` (in the `just ci` chain, enforced by a dedicated
CI job) runs [vale](https://vale.sh) over every piece of prose in the
repo: all markdown (changelogs and the licence are generated or legal
text, not prose), all Rust comments, and the frontend's UI strings.
The goal is narrow: the repo must not grow LLM-sounding text —
telltale vocabulary or walls of text. Two style packages, curated:

- **`Prose`** (repo-owned, `.vale/styles/Prose/`): an existence rule
  with a surgical LLM-tell word list (`delve`, `seamlessly`,
  `plethora`, `in conclusion`, `it's worth noting`, …) at error
  level, and the language-complexity gate — no sentence past 50
  words (`occurrence` rule, `scope: sentence`, warning). The word
  list deliberately omits domain words: `harness` (test harness),
  `unlock` (LUKS), `elevate` (lamp height), `elevation` (STRIDE).
- **`write-good`** (vendored verbatim from
  [errata-ai/write-good](https://github.com/errata-ai/write-good),
  MIT — license text in its README): the standard grammar lints.
  Calibrated against the existing corpus, data-driven: E-Prime off
  (be-verbs are the right voice for describing state), Passive and
  TooWordy demoted to suggestion (380 legitimate "is stored"-style
  passives; TooWordy's business-prose list collides with the domain
  — "minimum"/"maximum" presets, "purchase" equipment log,
  "equivalent" EC↔TDS). `Cliches`, `So`, `ThereIs`, `Weasel` and
  `Illusions` gate as warnings/errors. **Vendoring exception** (the
  no-vendoring rule, AGENTS.md): vale styles have no dependency
  mechanism — `vale sync` fetches the latest release zip unpinned,
  which would make the gate drift. Removal plan: re-sync from
  upstream and re-pin when vale gains version-pinned packages.

The 50-word cap was calibrated, not assumed: 30 words flagged 175
existing sentences, 50 flagged 20 — all fixed in this change as
genuine walls. Baseline cleanup also fixed every weasel word and
`There is` opener the gate surfaced.

Extraction (bash inside the recipe, per the no-scripts rule):
comments strip `//`, `///`, `//!` and join consecutive lines into
paragraphs; rustdoc headings and list items start their own
paragraph; every paragraph gets terminal punctuation and a blank
line (vale's plain-text format runs sentences across paragraphs
until it meets a period). UI strings are frontend string literals
that contain whitespace, minus Leptos attribute fragments and
pure format-spec strings. The registry's `AiTells` package was
considered and skipped: the repo-owned list is smaller and
domain-aware.

## 2026-11-10 — post-M8

### D064: Tailwind v4 + daisyUI 5 replace the hand-rolled stylesheet

Rust-native Leptos component libraries were ruled out first: thaw 0.4.8
pins `leptos ^0.7.7` (we are on 0.8), Leptonic last shipped Feb 2024,
no Mantine port exists. Adopted instead: **Tailwind CSS 4.3.5 standalone
CLI + daisyUI 5.7.50**, both build-time only (no Node anywhere, per the
non-negotiables — Trunk fetches the pinned tailwind binary via
`[tools]` in Trunk.toml and runs it off `<link data-trunk
rel="tailwind-css">`).

- Per the no-vendoring agreement, the daisyUI plugin bundles are
  **fetched at build time, not committed**: `just tailwind-daisyui`
  downloads `daisyui.mjs` + `daisyui-theme.mjs` (release v5.7.50, MIT)
  into the gitignored `tailwind/` dir and refuses to proceed on any
  sha256 mismatch (`d69de07c…6be472`, `e48a35d8…f251`) — the same
  pinned-fetch pattern Trunk itself uses for the tailwindcss binary.
  CSS entry is `tailwind.css` (`@source "./src/**/*.rs"`);
  `styles.css` is deleted.
- The green identity survives as two custom daisyUI themes (`leaflog`
  light, `leaflogdark` dark via `prefersdark`) carrying the old palette:
  base-100 = card surface, base-200 = page, base-300 = hairline.
- Stayed hand-rolled by design: gantt + feed-chart geometry (inline
  styles from Rust), the `.facts` dl grid, `.mainnav a[aria-current]`
  (leptos_router flags active via aria-current, not a class), and
  element defaults preflight strips (headings, `p` rhythm, `a`, `code`).
- Leptos 0.8 gotchas found: an element cannot mix `class="…"` with
  `class:name=` directives (two `Class` attributes fail `RenderHtml`);
  reactive whole-class values use `class=move || …` (or a helper
  returning the closure, because the view! parser rejects inline
  `move || if {} else {}`). Every class token must appear as a literal
  in the sources for Tailwind's scanner — `format!` fragments produce
  no CSS, so conditional classes pick between full literal strings.
- `steps-sm` was dropped: daisyUI 5 has no size modifier for `steps`.

### D063: app shell widened to 72rem

The UI shell (`styles.css` `.shell`) was capped at `46rem` — a reading
column, narrow for a dashboard-style app with split grids, galleries and
charts. Widened to `72rem`, still centred with side padding. The 48rem
media queries are viewport-based and unchanged; all inner layouts
(3fr/2fr split, auto-fill gallery, percentage-positioned gantt bars,
flexbox feed bars) are fluid, so no other rules needed adjusting.
### D062: Home Assistant serves `leaflog/CHANGELOG.md`; version headings are bare `## <version>`

The HA update dialog kept showing the 0.1.0 changelog for every
update. Two stacked causes:

- Supervisor does not read git tags or GitHub releases for the
  changelog — it serves `<addon-dir>/CHANGELOG.md` verbatim from its
  shallow clone of the repository's **default branch**
  (`supervisor/apps/model.py::path_changelog`). All release tooling
  maintained only the repo-root `CHANGELOG.md` (D042), which Supervisor
  ignores for a subdirectory app; `leaflog/CHANGELOG.md` had been frozen
  at its hand-written 0.1.0 content since the initial packaging commit.
- HA Core then slices that file per version in
  `hassio/update.py::async_release_notes`: a heading must be exactly
  `#* <version>` (e.g. `## 0.4.0` — the string from
  `leaflog/config.yaml`, no `v` prefix, date, or brackets) or Core
  falls back to the whole file. Cocogitto's `## vX.Y.Z - date`
  headings can never match.

`just changelog` now writes both files from one `cog changelog` run:
the root file stays cocogitto output verbatim (D042 unchanged);
`leaflog/CHANGELOG.md` is the HA-facing artifact with headings
rewritten (`## X.Y.Z` plus a `_Released date._` line) by a `sed` step
in the recipe — chosen over a cocogitto custom template because
CI, devbox and the host all run the same cog (7.0.0 since D166) and the
transform is verifiable locally. The release
workflow commits both files with the version sync, and pr-check
regenerates and diffs both, asserts every version heading is bare
semver with the top one equal to `config.yaml`'s version, and
simulates Core's slice regex — so a future cocogitto template change
cannot silently re-break it. Because Supervisor reads the default
branch only, the fix went live on merge + store reload; no image
re-release was needed.
### D061: Form submit handlers call `prevent_default` themselves — `on:submit:prevent` is not a Leptos modifier

Every form used `on:submit:prevent=save` — but `leptos_macro` 0.8 only
knows the `:undelegated`, `:target` and `:capture` suffixes
(`parse_event`, `view/mod.rs`). Anything else stays part of the event
name: the attribute compiled to a listener for a *custom* event named
`submit:prevent`, which the DOM never dispatches. Compiles fine, runs
never — so every save button (all 8 forms, including the onboarding
wizard) performed a **native** GET submission: page reload, all entered
data lost, nothing persisted. Found via a user's HAR capture (a
`GET …/?` plus a full asset reload where the POSTs should have been);
CI never saw it because the wrong listener name is not a compile error.

Fix: the canonical idiom — handlers take the event and call
`ev.prevent_default()` as their first statement, forms bind plain
`on:submit`. While fixing the wizard, its equipment-attach call moved
from `api::post_empty` (which tried to JSON-parse the `204 No Content`
body of `POST /api/spaces/{id}/equipment/{id}` and always failed,
swallowed by `let _ =`) to `api::post_action`, and the per-plant POST
failures now surface in the wizard's error line instead of being
dropped silently.

### D060: Environment alerts route to Home Assistant, gated three ways

Implements §4.9's notification routing:

- **Opt-in** (`env_alert_notifications`, default off): a background
  evaluator ticks every minute, computes each active grow's
  environment snapshot (the same shared `snapshot` the env route
  serves) and routes the temperature and VPD verdicts out of band as
  persistent notifications via the documented
  `notify/persistent_notification` service.
- **Rate limit**: at most one notification per grow and alert kind
  per hour, in-memory (a restart clears it, which still honours the
  bound).
- **Quiet hours**: the `quiet_hours` setting (`HH:MM-HH:MM`, local
  wall clock in the canonical D059 zone, midnight-wrapping) suppresses
  sends; an unknown zone never blocks.
- The mock Supervisor accepts and records the notify service, so the
  integration test drives the evaluator directly (its own rate-limit
  map — no ticker sleeps) and proves the opt-in, the rate limit and a
  minute-precise quiet window end to end. Mould-risk stays un-routed:
  it needs the phase-conditional RH rule §4.9 describes, which the
  two verdicts do not carry yet.

### D059: Canonical timezone — HA's zone, local calendar days

Implements the §2 timezone canon (spec §13 "Timezone" criterion):

- **`jiff` 0.2** provides the IANA database embedded in the binary —
  the HA image has no system tzdata to read, and HA reports zones by
  name (`Europe/Berlin`). (The embed only became real with D163.)
- **`leaflog-core::tz`**: `day_number_local` counts whole local
  calendar days between the grow's start date and a UTC instant's
  local date in the zone; unknown zones return `None` rather than
  guessing (callers fall back to UTC math). Golden tests pin the
  2026-03-29 EU spring-forward and 2026-10-25 fall-back (the
  naive-UTC answers differ — day 3 vs 2 and day 5 vs 4). A
  `QuietHours` wall-clock window helper (midnight-wrapping,
  half-open) lands with it for the alert routing that consumes it.
- **Canonical resolution**: the `display_timezone` settings override
  wins, then the zone from the documented `GET /core/api/config`
  (fetched by the bridge on every (re)connect into a watch channel;
  unreachable HA keeps the last known zone), then UTC. mock-HA serves
  the config route with `Europe/Berlin`.
- **Every day-math site is converted**: action logging and updates,
  snapshot capture, forecast today, env/lamp/coach phase derivation,
  and the auto-log path. The end-to-end test logs an entry at
  23:30Z that is 00:30 the next local day in Berlin and asserts
  grow day 1, not the UTC day 0.

### D058: Snapshot retention and entity-drift status

First M12 pieces (spec §4.2, §4.1, §13):

- **Retention**: `store::retention::prune` thins `sensor_snapshot`
  rows captured before the cutoff to at most one per (entity, hour)
  — the earliest — always keeping each entity-day's first and last
  row and every excursion-linked row (a snapshot attached to an
  auto-logged entry, matched by the `auto:` notes marker). Rows
  inside the window are untouched. The window is the
  `snapshot_retention_months` setting (default 24; 31-day months — a
  retention horizon is a coarse thing). A task in `serve` runs it at
  startup and weekly (`MissedTickBehavior::Delay`, so a sleeping box
  does not fire a burst).
- **Entity drift**: `GET /api/grows/{id}/env` reports per-binding
  `BindingStatus` — available means tracked and not HA's
  `unavailable`/`unknown`. The dashboard shows a "No data … rebind in
  Entity bindings" chip for dead bindings; values and range verdicts
  were already `Option`-shaped and degrade to null — never "in
  range". Rebinding is the existing bindings editor
  (`live.rs::EntityBindings`). Env-alert HA notification routing
  (§4.9) deliberately waits: it needs a persistent evaluation loop
  and is not one of the §13 gates.

### D057: Cross-grow history — plan-based accuracy, aggregates, next-run

The §4.15 section, computed read-only over existing tables:

- **Accuracy compares the *plan*, not the live forecast.** The live
  forecast pins boundaries to logged events, so feeding actuals into
  it would zero every delta. `GET /api/history` therefore forecasts
  each grow with empty `Actuals` and compares the flip against the
  predicted flower start and the harvest against the predicted flower
  end (likely path), reporting `actual − predicted` per boundary —
  only for boundaries actually logged. The engine behind the predicted
  numbers is the M5-golden-verified one.
- **Yield aggregates** group per-grow totals by strain name,
  substrate and fitted feed-template name (D055's link), keeping only
  grows that produced a weight. Input-vs-runoff drift and alert
  frequency views are deferred until M12's alert routing persists the
  events they read.
- **Per-plant view**: `GET /api/plants/{id}/view` returns the plant,
  the log entries naming it (`plant_ids` is a JSON array — matched on
  the id between its quotes), its photos and, via the plant's
  weights, its yield. Grow-detail plant names link to it.
- **Start next run**: `POST /api/grows/{id}/next-run` creates an
  active grow copying strain, substrate, grow space and feed template
  by reference (seed batch deliberately not copied — §4.15 does not
  list it), started today, named `X (next run)`.

### D056: Germination-test log — observed evidence beside the preset

The §4.13 germination log (V12): `germination_log` rows per batch
(date, sown, sprouted, notes), created and listed under
`/api/seed-batches/{id}/germination-tests`. The batch view carries the
aggregated `observed` rate (total sprouted / total sown across tests,
`None` until the first test) next to the §5.4 `viability` window — two
separate fields, so the user's evidence can never overwrite the preset.
Validation: `sprouted ≤ sown`, well-formed `tested_on`, unknown batch
is a 404. Deleting a batch cascades its tests.

### D055: Harvest weights on plants, yield summary, strain write-back

The §4.14 foundation of M11:

- **Weights live on `plant`** (V11: nullable `wet_g`/`dry_g`/
  `trimmed_g`, grams = SI internal): unset means "not weighed",
  never zero. `PUT /api/plants/{id}` replaces name + weights
  (negatives and blank names are 400s). Display units stay the
  frontend's job, like every other quantity.
- **`GET /api/grows/{id}/yield`** aggregates via
  `leaflog_core::grows::YieldSummary`: per-plant breakdown, totals
  (a total is `None` when no plant carries that weight), and the
  wet→dry ratio when both exist and dry is positive.
- **Write-back** (`POST /api/grows/{id}/writeback`) copies the
  achieved totals into the grow's strain's `yield_notes` as one line
  per grow — `[grow:<id>]` marked, so re-writing replaces instead of
  piling up. User-owned strains only: bundled strains answer 409
  with the clone-redirect; a strainless grow is a 400.
- **`grow.feed_template_id`** (V11, nullable, SET NULL): grows record
  which template was fitted so §4.15 analytics can group by template
  and "start next run" can copy it by reference. Fits predating the
  column stay unattributed. Validated like the space and batch links.

### D054: Onboarding wizard — state-derived, dismissal as a settings flag

Implements the onboarding half of M10 (spec §4.12, §13):

- **State is derived, not stored**: `GET /api/onboarding` reports
  `show_wizard = no spaces && no grows && !dismissed`. Progress
  "persists across restarts" for free — the wizard reappears exactly
  while there is nothing to show, and its steps pre-fill from whatever
  already exists. Dismissal is the `onboarding_dismissed` settings
  flag; the empty-state "set up" card clears it to restart the wizard.
- **The wizard gates nothing**: every screen stays reachable; each
  step has an explicit skip; finishing with everything skipped only
  dismisses. Step 1 picks bundled presets; own gear and HA sensors
  link out to the equipment page — the wizard waits, it does not
  clone those forms. Step 2 names the space built from the picks.
  Step 3 picks a strain (or skips). Step 4 creates the grow — plants
  named by prefix, germination defaulting to today, optional seed
  batch link — and navigates to its dashboard.
- The acceptance test drives the wizard's exact call sequence against
  a seeded, otherwise-fresh database and checks the appear → run →
  never-again transitions plus dismissal and restart.

### D053: Seedbank — batches, §5.4 windows in core, oldest-first, link-decrement

Implements the seedbank half of M10 (spec §4.13, §13):

- **`leaflog-core::seedbank`** owns the viability math. Storage
  methods carry the §5.4 window table as sourced preset ranges
  (6–12 / 12–36 / 60–120 / 120+ months, each row labelled
  "spec §5.4 table (research snapshot 2026-11-08); sources
  disagree"). Ageing runs in whole calendar months: a mid-month
  acquisition is one month old only after its day-of-month passes.
  The arithmetic is signed — the bare month difference underflows
  across year boundaries. Past-prime = age beyond the window's upper
  bound; frozen is open-ended (`120, None`): "10+ years reported"
  never earns a past-prime badge. Past prime is a hint, never a
  block (§5.4).
- **API** (`/api/seed-batches`): CRUD with the viability window
  computed per response (`SeedBatchView` lives in core, shared by
  frontend). Listing orders oldest acquisition first within each
  strain (use the oldest seeds first), unlinked batches trailing.
- **The plant-start link**: `grow.seed_batch_id` (nullable FK, ON
  DELETE SET NULL — the strain_id pattern). Adding a plant to a linked
  grow decrements the batch count (clamped at zero, never raised);
  manual edits always win, so the decrement simply continues from the
  edited value. Deleting a batch keeps its grows running, unlinked.
- **UI**: a Seedbank tab listing batches with storage, window, age and
  the past-prime badge, plus a create/edit form (strain picker,
  storage defaulting to the §5.4 cool/dark/dry).

### D052: Sensor items are picked HA entities

Implements the HA-sensor half of D045 (spec §4.1, §13): a sensor item
is created by picking a Home Assistant entity, and the entity is the
item's identity.

- **Schema (V9).** `equipment_item` gains `ha_entity_id` (the sensor's
  identity; an optional binding for other categories — a `light.*`,
  power sensor or dimmer `number.*`) and `ha_device_class`
  (temperature/humidity, stored so a space's env sensors resolve
  without HA being reachable).
- **The API is the gate.** A sensor item without a `sensor.*` entity id
  or without one of the two supported device classes is a 400; a
  device class on a non-sensor item is a 400; a malformed entity id of
  any kind is a 400. Sensor items are therefore never hand-entered
  text and never bundled — only picked.
- **The picker.** `GET /api/ha/entities` gains `?device_class=`,
  filtering both the Supervisor list and the offline live-map fallback
  (mock-HA now carries `device_class` on its grow sensors). The
  equipment page's "Add sensor from HA" panel lists
  temperature/humidity entities; picking one pre-fills the form. With
  HA unreachable the panel shows an explicit skip-for-now notice and
  the rest of the app is unaffected — verified by the sensor API test
  running against an offline bridge.

### D051: Bundled-data upgrade rule — stable ids, insert-new-only seeding

Implements the §4.1 upgrade rule (spec §13 "bundled-data upgrade"
criterion). Every bundled record carries a stable id from its source
dataset (`seed-equip-<slug>`, `seed-strain-<slug>`). Upgrades insert
bundled rows that are new and never modify or delete existing ones;
user entries and clones are never touched. Corrections ship as new
revisions, and removals require an explicit migration (V6 did that).

- **V8 adopts pre-stable-id databases.** Existing databases were seeded
  with random ULIDs, so keying by stable id alone would duplicate every
  bundled row on upgrade. V8 re-keys old bundled rows onto their stable
  ids with the FK-safe insert → repoint children → delete-old pattern
  (foreign keys stay ON through refinery migrations; a plain PK update
  would violate them). Children follow: `grow_space_equipment` for
  equipment, `grow.strain_id` and clone parents (`strain.is_phenotype_of`)
  for strains. Adoption matches by (name, category) / (name, breeder)
  and only when exactly one row matches — zero matches means the row is
  "new" under its stable id (the seeder inserts it fresh), and an
  ambiguous match is left untouched rather than guessed at. Adopted
  rows are marked `is_builtin = 1` whatever the old flag said.
- **User edits survive by construction.** A renamed bundled row no
  longer matches its adoption block, keeps its identity untouched, and
  the pristine record inserts fresh beside it. Verified against the
  real dev database: the tent and light (unrenamed) were adopted onto
  stable ids while thirteen renamed rows kept their ids, and the
  renamed fans will get the pristine fan presets re-inserted next boot.
- **The seeder is idempotent and insert-only.** `seed_strains` /
  `seed_equipment` skip any stable id already present (user-edited
  bundled rows keep their values), so seeding runs on every boot
  instead of the old empty-table guard. Feed templates keep their
  count-based guard for now — they are outside the §4.1 criterion.

### D050: Bundled records are read-only; immutability is a 409

Implements the read-only-preset half of D045 (spec §4.1, §4.4, §13):

- `strain` gains the explicit `is_builtin` flag the data model
  reserves for it (V7), backfilled from provenance — only the seeder
  ever wrote `source_url`, so every row carrying one is bundled. The
  core `Strain` field parses as `false` when absent
  (`#[serde(default)]`) so pre-flag fixtures keep deserializing.
- PUT and DELETE on a bundled equipment entry or strain return **409
  Conflict** with a clone-redirecting message. 409 over 403: the
  resource exists and the client may mutate it — just not this
  representation of it; the fix is a new resource (the clone), which
  is what a conflict response points at.
- `POST /api/equipment/{id}/clone` joins the strain clone: any entry
  (bundled or user) copies into a user entry named `X (copy)`. For
  user entries this is also the "two identical lights are two entries"
  flow from §4.1.
- UI: bundled cards show the existing badge and only the clone action
  (edit/delete hidden); user cards keep edit/delete and gain clone.

### D049: Catalogue trim to four categories, with a legacy `misc` bucket

Implements D045's catalogue decision (spec §4.1): the equipment
catalogue covers durable hardware only — `light`, `tent_room`, `fan`
(incl. carbon filters) and `sensor`. `EquipmentCategory::catalogue()`
is exactly those four and is what the API validates and the UI offers.

- **The legacy bucket.** Retiring nine categories from a type that
  round-trips stored rows would make old rows undeserializable.
  Instead the enum keeps a fifth variant, `Misc`, documented as
  legacy-only: V6 parks user rows in retired categories there, they
  keep listing and displaying, but no create/update payload may say
  `misc` (an update must pick a catalogue category — which is also the
  only thing the UI's category select can send). No new row can ever
  become misc.
- **V6 (`V6__catalogue_trim.sql`).** `carbon_filter` → `fan`; the
  sixteen bundled rows whose categories left the catalogue are deleted
  by exact `(name, category)` match — the explicit, documented removal
  spec §4.1 requires (space references cascade); everything else in a
  retired category is parked in `misc` rather than deleted, because
  silently dropping user data is worse than a legacy bucket. The
  bundled seed set shrinks 21 → 5 entries (tent, light, clip fan, two
  carbon filters as fans).
- `EquipmentCategory::all()` became `catalogue()` (four first-class
  categories); row parsing moved to `from_label`, which also parses
  `misc` so parked rows deserialize.

### D048: Migrations run on refinery — auto-discovered files, checksum-verified history

The hand-rolled runner from D001 (an embedded `&[&str]` array plus a
`schema_migrations` table) is replaced by [refinery] 0.10, satisfying
the first-class migration tooling of spec §3 / D045:

- **Why refinery over the leading candidate `rusqlite_migration`:**
  the spec wants the applied history *checksum-verified* with a
  refusal on divergent or out-of-order histories. `rusqlite_migration`
  (2.x) tracks state in SQLite's single `user_version` integer — there
  is no per-migration record to checksum against, so the requirement
  is unimplementable on it without a parallel table that duplicates
  the runner's job. Refinery keeps a `refinery_schema_history` table
  (version, name, applied_on, checksum), verifies every applied row
  against the embedded set on every run (`abort_divergent`, default
  on), and aborts on gaps, unknown versions, or repeated versions
  (`abort_missing`, default on). Each migration applies in its own
  transaction (the default; `set_grouped` stays untouched).
- **File discovery is the workflow:** `embed_migrations!` collects
  `crates/leaflog-backend/migrations/V<n>__<name>.sql` at compile
  time — adding a file is the whole change. Files were renamed from
  `0001_init.sql` to `V1__init.sql` (content untouched, so checksums
  describe every database ever built). `just migrate new <name>`
  creates the next numbered file and pokes the crate root so cargo's
  change detection cannot miss the new file.
- **Adopting pre-refinery databases:** on open, a legacy
  `schema_migrations` table (the D001 format) is adopted once — its
  max version is marked applied via `Target::FakeVersion` (inserting
  the embedded names/checksums without running anything) and the
  legacy table is dropped. A legacy version newer than the embedded
  set refuses to start, and an adoption interrupted between marking
  and dropping completes on the next open.
- **Tooling:** the binary gains `migrate apply` / `migrate status`
  subcommands (boot-time apply stays the normal path); `just migrate
  new/status/apply` wrap them, plus a dev-only `just migrate redo`
  that rebuilds `data/leaflog.db` from scratch. Refinery pairs with
  rusqlite 0.41 (via the D047 bump) and needs Rust ≥ 1.92 — already
  the workspace floor.

Supersedes the runner half of D001 (the `rusqlite` + blocking-pool
choice stands).

[refinery]: https://crates.io/crates/refinery

### Lint-policy exceptions (`#[allow]` register) — refinery macros

| Crate | Items | Lint | Reason |
|---|---|---|---|
| leaflog-backend | `db::embedded` module | `missing_docs` | The refinery `embed_migrations!` macro generates the inner module and `runner()` without doc comments; the wrapper module documents the contract |

### D047: `cargo deny` gate — allowlist, one advisory ignore, and the rusqlite bump it forced

`cargo deny check` (config in `deny.toml`) joins `just ci` per D046.
Choices the first run surfaced:

- **Licence allowlist**: the usual permissive set plus `CC0-1.0`
  (`base16`, via the wasm stack) and `BSL-1.0` (`xxhash-rust`, via
  Leptos). Both are FSF-free; `cargo deny` had flagged them as
  unlisted, not as problematic.
- **One advisory ignore**: RUSTSEC-2024-0436 (`paste` is unmaintained)
  — `paste` is pulled by the Leptos 0.8 internals (`either_of`,
  `tachys`, `reactive_graph`) with no upgrade inside the 0.8 line, and
  the advisory is informational. The ignore carries a reason inline
  and is dropped at the Leptos 0.9 upgrade.
- **`bans.wildcards = "allow"`**: the only wildcard version
  requirements in the graph are the path-only workspace members
  (`leaflog-core`, `mock-ha`), which deliberately carry no version.
  `multiple-versions` stays a warning, matching
  `#![allow(clippy::multiple_crate_versions)]`.
- **rusqlite 0.37 → 0.41**: the gate's first real finding,
  RUSTSEC-2026-0459 — bundled SQLite before 3.54.0 can return
  uninitialized page-cache memory from a crafted db+wal pair
  (CVE-2026-119375). The fix ships in `libsqlite3-sys` 0.39, which
  requires rusqlite 0.41, which declares Rust 1.89; the workspace
  MSRV floor moves 1.88 → 1.92 accordingly (the toolchain itself
  already floats on stable, currently 1.99). Backend code needed no
  changes; the full backend suite passes on 0.41.

### D046: Spec amendment — harvest & yield, cross-grow history, longevity rules, EN+DE, timezone canon

Post-v0.3 roadmap additions recorded in SPEC.md (§1, §2, §4.1, §4.2,
§4.4, §4.9, §4.13–§4.15, §5, §6, §7, §8, §10, §12, §13; M11/M12):

- **Harvest & yield (M11):** structured wet/dry/trimmed weights on the
  Harvest action (per plant, grams internally, HA display units), a
  yield summary with wet→dry ratio, and achieved yield added to the
  strain write-back. Dry/cure stay action-log-driven; no jar
  inventory in v1.
- **Cross-grow history (M11):** predicted-vs-actual phase accuracy,
  yield by strain/substrate/feed template, input-vs-runoff drift and
  alert-frequency views, per-plant views, and a one-tap "start next
  run" that copies by reference. Computed read-only over existing
  tables.
- **Germination-test log (M11):** sown/sprouted per seed batch shown
  as observed evidence beside the §5.4 preset window, never
  overwriting it.
- **Longevity (M12, one part amends M9):** the bundled-data upgrade
  rule — stable IDs, insert-new-only on upgrade, corrections ship as
  new revisions, user clones never touched — folds into M9's
  read-only-preset work. Sensor-snapshot retention pruning (default
  24 months, ≤1/hour after, first/last-of-day and excursion rows
  kept). Entity-drift rebinding with "no data" degradation for
  dependent alerts. Env-alert HA notification routing under the
  existing §4.2 opt-in. A bootstrap-only options schema: in-app
  settings win, options are initial seeds.
- **Localisation EN+DE (M12):** `leptos_i18n` 0.6 (the line targeting
  Leptos 0.8, needs ≥ 0.8.15; re-check at the 0.9 upgrade), language
  follows the browser with a manual override, CI gate on missing
  keys. Decided bilingual over English-only so new UI strings are
  externalised as they are written from M9 onward, not retrofitted.
- **Timezone canon (§2):** UTC stored; HA's timezone (documented
  `GET /api/config`) is canonical for display and grow-day numbering —
  local calendar days, DST-safe — overridable in settings. This
  supersedes any implicit browser-timezone rendering for day math.
- **CI:** `cargo deny` (RustSec advisories + licence allowlist,
  `deny.toml`) joins the `just ci` gate immediately, not gated on a
  milestone.

### D045: Spec amendment — trimmed catalogue, HA sensors, read-only presets, onboarding, seedbank, migration tooling

Product decisions recorded in SPEC.md (§4.1, §4.4, §4.12, §4.13, §5.4,
§13; milestones M9/M10) for the post-v0.3 roadmap. Two of them amend
D043, whose implementation is in flight:

- The equipment catalogue shrinks to durable hardware: lights,
  tents/rooms, fans (incl. carbon filters) and sensors. Consumables and
  instruments leave the catalogue — nutrients already live in feed
  templates, pH/EC/TDS readings in action-log fields. The bundled
  21-item seed set is trimmed to lights/tents/fans accordingly.
- Sensor items are never bundled: each is created from an HA entity
  (temperature + humidity device classes for now), replacing the
  hygrometer-style hardware presets.
- **Bundled equipment and strains become immutable** (preset badge,
  edit/delete rejected, clone-to-edit). This reverses D043's "builtins
  are deletable" and the flag being merely cosmetic; the API must
  enforce it. The §5 "presets are user-editable" rule is clarified to
  cover only the numeric grow-science presets.
- New features added to the spec: a first-run onboarding wizard
  (equipment → space → strain → plants) and a seedbank log with §5.4
  viability windows and oldest-first use. First-class migration
  tooling: automatically discovered files, checksum-verified history,
  a `migrate` subcommand and `just migrate` recipes. A maintained
  runner — `rusqlite_migration` preferred — replaces the hand-rolled
  embedded array in `db.rs`.

### D044: Grow spaces — grows live inside a space

`grow_space` (name, optional interior W/D/H in centimetres, notes) sits
above grows: `grow.grow_space_id` is a nullable FK with
`ON DELETE SET NULL` (the `strain_id` pattern), so grows may run
outside any space and deleting a space keeps its grows. Spaces relate
to the equipment catalogue by reference (D043). Sensor bindings stay
per-grow — moving them up to the space is deferred until a real need
shows up. The lamp advisor (`GET /api/grows/{id}/lamp`) now takes the
most powerful light with a known real wattage from the grow's space
(and whether any light is dimmable); the previous hard-coded 330 W /
dimmable default remains the fallback when there is no space, no
light, or no wattage. Space dimensions are stored in cm and displayed
as-is (per-unit-system display is deferred; only lamp heights are
inch-based today, in the advisor output).

### D043: Equipment entries are catalogue templates with bundled defaults

`equipment_item` is the equipment catalogue (the strain-database
pattern), not a per-grow inventory. The seeder stamps fresh seeds with
`is_builtin = 1` plus a `source` provenance note (the feed-template
pattern — per-record URLs are not worth re-researching for product
facts). Rows already present in upgraded databases stay unflagged:
the flag is cosmetic (a "bundled" badge; builtins are deletable, like
bundled strains). API-created items are always user entries, and
updates preserve both flags. Spaces reference entries many-to-many
(`grow_space_equipment`): a shared item (a meter carried between
tents) may sit in more than one space, and two identical lights are
two entries — chosen over per-space instances for simplicity (fewer
entities, fewer forms). The spec's per-grow equipment snapshot
(`grow_equipment`) is deferred until a history-preserving need shows
up.

### Lint-policy exceptions (`#[allow]` register) — grow spaces

| Crate | Items | Lint | Reason |
|---|---|---|---|
| leaflog-backend | `api_env::space_light` | `clippy::cast_possible_truncation`, `clippy::cast_sign_loss` | **Historical, superseded by D075**: the spaces and this handler are gone; the wattage cast now lives in leaflog-core's `env::advisor_watts` (2026-11-17 register) |

### D042: CHANGELOG.md is cocogitto output, regenerated in CI

The committed changelog had drifted from what cocogitto produces. The
v0.1.0 section was missing entirely — cocogitto's `cog bump` only
*prepends* a new section into the existing file, so history before the
file first existed is never backfilled. Release dates showed bump-day
instead of tag-day, and scope styling matched the host's cargo-installed
cog 7.0.0 while devbox/CI pin 6.2.0. Nothing verified the file, so it
could equally have been edited by hand.

Chosen setup, replacing `cog bump`'s prepend as the maintainer:

- **Canonical form**: `cog changelog <root-commit>..<latest-tag>`
  (released tags only, never an Unreleased section, deterministic
  wherever main is) wrapped in cocogitto's own `DEFAULT_HEADER` /
  `DEFAULT_FOOTER` file constants. Verified byte-identical to the
  format `cog bump` writes.
- **`just changelog`** is the only writer of the file (the header/footer
  constants live in exactly this one place). CI installs the same
  pinned `just` 1.59.0 as devbox.lock.
- **The release pipeline rewrites the file wholesale** via that recipe
  and commits it with the version sync, so local bump-time drift (or a
  hand edit) never survives a release. The GitHub Release body uses the
  same `<root>..<tag>` range, which also fixes dispatch re-runs
  picking up an Unreleased section once main moved past the tag.
- **PR guard** (pr-check.yml): when a PR touches CHANGELOG.md it must
  be byte-identical to `just changelog` output; anything else fails.

`cog bump --auto` still creates the local version commit + tag (and its
prepend write is harmless), but the file's content is defined by CI
regeneration, not by the bump. Local bumps should use devbox's pinned
cog (`devbox run -- cog bump --auto`) — the style skew came from host
cog 7.0.0.

## 2026-11-09 — post-M8

### D041: multi-part photo upload is all-or-nothing

The frontend appends every selected photo under one `file` field, and
the upload handler answers with one row per part. Storing per part as
the loop went meant a failure on part k (one corrupt image in a
multi-file selection, a full disk mid-request) left parts 1..k-1
persisted as rows *and* files while the request returned an error —
and a retry (there is no idempotency key) duplicated them. Same
partial-state class the sensors/feeds/seed transactions already fix.
`upload_photo` (api_grows.rs) now runs the file pipeline for **every**
part before any row exists, inserts all rows through one
`unchecked_transaction`, and on any failure removes the files of every
part that reached the disk; `PhotoStore::store` equally removes its
own original when the thumbnail write fails, so a failed `store`
leaves nothing. Verified by `failed_multi_part_upload_stores_nothing`
(tests/grows.rs): 400 → zero rows, zero files, retry stores exactly
one.

### D040: `nosniff` on every response, hash-pinned CSP on the SPA shell

Serving findings (backlog `add-nosniff-and-csp-headers`): no response
carried a single security header. Two changes, both deliberately
scoped:

1. **`X-Content-Type-Options: nosniff`** via an Axum middleware
   (`security_headers` in `app.rs`) layered *outside* the Supervisor
   gate, so every response — API JSON, photo bytes, assets, the SPA
   shell, 403/404/405 paths — carries it. The browser never
   content-sniffs a photo or asset response into an executable type.
2. **`Content-Security-Policy`** on the served `index.html`
   (`ingress::content_security_policy`), bounding the SPA if any XSS
   ever reaches the DOM — worth doing because the app lives on HA's
   origin, where Leaflog XSS is HA XSS (THREAT-MODEL §2.2).

The CSP shape is dictated by what the Trunk-built Leptos SPA actually
loads (all same-origin, per the ingress rules). `script-src 'self'`
for the bundle, plus `'wasm-unsafe-eval'` because Chromium gates wasm
compilation on script-src and Leptos CSR *is* wasm.
`style-src 'self' 'unsafe-inline'` covers the linked stylesheet and
the inline styles Leptos emits. Directives beyond that: `'self'` for
img/connect/form-action, `object-src 'none'`, `base-uri 'self'` (the
injected `<base href>` is a same-origin path). Inline scripts are
allowed by **per-response `'sha256-…'` hashes of the exact script
texts**, never `'unsafe-inline'`. One hash covers the
`window.__LEAFLOG_BASE__` global injected at serve time, computed
where the base is known, from the same builder that renders the
script — `ingress.rs` keeps one source of truth and unit tests pin
the digest. A second hash covers each inline `<script>` found in
the served template. That group exists because Trunk 0.21 emits
its wasm-bindgen bootstrap **inline** into `index.html`, as
`import init … window.wasmBindings = bindings …`. The bootstrap
text names per-build hashed files, so no hash baked into the
policy could survive a
rebuild. The first version of this change hashed only the injected
base script, so the CSP silently blocked the bootstrap and the SPA
never booted (blank panel, `#app` empty, in production and `just dev`
alike). The tests could not see it because the fixture used an
external `<script src>`. Fix: hashes are computed from the actual
template at serve time, staying correct on every rebuild. The test
fixture now reproduces the real Trunk inline-bootstrap shape.
`csp_allows_every_inline_script_in_the_served_html` (tests/ingress.rs)
re-derives the hash rule over every inline script in the served HTML
and demands a matching hash for each. That rule is **exact bytes, no
whitespace normalization**: browsers hash inline scripts
byte-for-byte between the tags. Verified experimentally in Chromium
152 — a padded script whose trimmed hash is listed stays blocked —
and per MDN. A CSP3-style "strip leading/trailing whitespace"
hash silently re-breaks the app; a real-browser click-through is the
only check that catches this class. `'unsafe-inline'` would have
neutralized the
CSP's entire point. `frame-ancestors` is
deliberately omitted: HA's ingress panel frames the app from the HA
page (same origin), and remote-UI proxy setups must not be bricked by
guesswork — revisit with a real ingress click-through if it is ever
wanted. Costs `sha2` + `base64` (RustCrypto/standard, dev-only
compile-time cost). Not an R-item: R2 is Cache-Control, separate.

### D039: release version-sync hardening (path-only internal deps)

Cutting v0.2.0 exposed two latent release-pipeline bugs. (1) The
Release workflow's version sync rewrites only `[workspace.package]`
version in the root `Cargo.toml`; the `[workspace.dependencies]` pin
`leaflog-core = { version = "0.x" }` went stale on any real bump and
broke every cargo invocation ("failed to select a version"). It never
fired for v0.1.0 only because the version did not change. Fix: the
internal dependency is now **path-only** — nothing is published to a
registry, so no pin exists to go stale — and the sync step also runs
`cargo update --workspace` (workspace members only) and commits
`Cargo.lock`. (2) The workflow_dispatch `bump` input was declared but
never read; a dispatch would silently re-release whatever
`leaflog/config.yaml` says. Fix: the input is removed and dispatch is
documented as a re-release hatch; the release path is a pushed `v*`
tag created locally (the version commit + tag via `cog bump --auto`,
or by hand with `git` when cocogitto's own SSH signing cannot reach
the 1Password key — its `chore(version)` message is `cog`'s own
convention). Also: sync the version files *before* tagging so the
tagged image carries the right `config.yaml` version (the v0.1.0 tag
pointed at a pre-sync commit, so that image's add-on version was
stale).

### D038: in-app links carry the ingress base (`route_href`)

Under real HA ingress every nav link 404'd: `leptos_router` 0.8 renders
`<A href>` values that start with `/` verbatim (`use_resolved_path`
prepends the router base only to relative hrefs), and a path-absolute
href also ignores the document's `<base href>` (the leading slash
replaces the base path). Nav anchors therefore resolved to the bare
origin (`/equipment`), the router's click interceptor declined them
(path not under the router base), and the browser did a full page load
onto a Home Assistant core route — HA's 404, never Leaflog's. The
homepage alone worked because it is the URL HA loads into the panel
iframe, never a clicked link. `just dev` masked all of this:
`DevPrefixService` serves the SPA shell for unprefixed paths too, so a
link that dropped the prefix still rendered. Fix: `route_href()` in
`leaflog-frontend` prepends the runtime base (`window.__LEAFLOG_BASE__`)
to every route path; all `<A>` hrefs go through it. Verified by a
click-through and deep links under a simulated ingress prefix
(`just dev`). Rule: in-app `<A>` hrefs must never start with a bare
`/` — always `route_href("/…")`.

### D037: gitleaks secret scan in CI

A manual full-history sweep (all 61 commits and refs: token formats,
credential-named files, entropy strings, URL-embedded credentials, CI
workflows) found no committed secrets; the only near-miss is the
dummy test fixture token in `crates/leaflog-backend/tests/ha.rs`.
To keep a public repository that way, CI gains a dedicated `secrets`
job (ci.yml): gitleaks 8.30.1, full clone (`fetch-depth: 0`),
`gitleaks git --verbose --redact .` — `--redact` so a real finding
never echoes the secret into public CI logs. `just ci` mirrors it via a
skip-if-not-installed `gitleaks` recipe (same pattern as `cog-check`);
the authoritative scan is the CI job, which also runs for releases
through the `workflow_call` reuse of ci.yml.

### D035: Threat model documented

docs/THREAT-MODEL.md expands the owner's five seed threats (disclosure
of cultivation, platform abuse, data manipulation harming plants,
data destruction, access by minors/household members) plus
encryption-at-rest and a STRIDE/web/supply-chain sweep, grounded in
code references. Top open items (R1-R9): image decode dimension cap,
`Cache-Control: no-store` on photo originals, `source_url` scheme
validation (hard prerequisite for strain import), hash-pinned build
tools, user-facing hardening notes, photo quota, `cargo audit`,
soft-delete/confirmation for cascade deletes, image signing.

### D036: Encryption at rest — deferred, guidance instead

App-level encryption (SQLCipher, encrypted photos) evaluated and
deferred: a key in add-on options/env sits on the same host disk as
the ciphertext, so it resists none of the realistic adversaries
(host root, SSH-granting add-ons, whole-machine theft) while adding
key-loss destruction risk. The effective controls are user-side and
must be documented (R5): HA passphrase-encrypted backups (backups
travel further than the host), full-disk encryption on x86 hosts,
restraint with host-path add-ons.

---

## 2026-11-08 — M8

### D032: Backup→restore tested

The integration test creates data (grow, action log, photo upload),
simulates a HA backup by copying /data (DB + photos/originals;
thumbnails excluded per backup_exclude), then simulates a restore.
Proves: grows, actions, photo rows, photo files, and photo serving
all survive; thumbnails regenerate lazily on first request (with a
directory-creation fix — the restored tree has no thumbnails/
directory).

### D033: Unit-aware display

leaflog-core::units provides dual-unit formatting: temp_both (°C/°F),
length_both (cm/in), volume_both (L/gal), small_volume_both (ml/fl oz),
plus preferred-system-only variants. The dashboard tiles, timeline
volume/height, and lamp-height card now show both systems.

### D034: Screenshots and accessibility audit

Screenshots captured via the in-app browser (desktop 1280×720 and
mobile 375×812, light theme; the app defaults to the user's system
preference) and committed to docs/screenshots/. The Lighthouse CLI
requires a Chrome binary unavailable in the Devbox environment; a
manual accessibility audit (docs/ACCESSIBILITY_AUDIT.md) covering all
Lighthouse accessibility criteria passes (21/21 checks, estimated
score ≥ 90): semantic landmarks, heading hierarchy, accessible names,
aria-labels, keyboard focus styles, WCAG contrast, touch targets, and
no colour-only signals.

Deferred to a manual step (requires a browser session against a
running dev instance): desktop + mobile, light + dark, main views
(home, equipment, strains,
grow detail with forecast + feed + env).

---

## 2026-11-08 — M7

### D028: VPD engine

`vpd_kpa()` uses the Magnus/Tetens saturation-vapour-pressure
approximation with a configurable leaf-temperature offset (default
−2 °C). The `rh_window()` solver inverts the VPD formula to find
the humidity range that keeps VPD in the phase band. Golden values
against reference tables (6 temperature/RH combinations ±0.15 kPa);
the leaf offset's effect is separately verified.

### D029: Lamp-height advisor

The spec §5.1 wattage-class table (220/330/420/750 W) with per-stage
height ranges; `advise_lamp()` applies: dimming (50% dim = ~30%
closer), hot-canopy rule (>85 °F → raise 2 in or dim to 80%),
stretch (raise 2–4 in), stress tags (dim to 70–80% or raise), a
10-in floor, and strain light-tolerance caution. Unit tests cover
each rule independently plus the wattage table lookup.

### D030: Strain-tolerance threshold shifts (spec §4.4, §13)

`TempThresholds::shifted()` applies: heat tolerant +2 °F ceiling,
heat sensitive −3 °F ceiling, cold tolerant −2 °F floor, cold
sensitive +3 °F floor. Temperature *differences* convert without the
32 °F offset (a delta of 2 °F = 1.11 °C, not −16.7 °C).

### D031: Phase coach

Per-phase tips with substrate awareness (soil wet–dry, coco daily
fertigation with runoff, hydro reservoir logging), lights-state VPD
guidance, flower-specific mould and stretch cautions, dry/cure
instructions. Equipment suggestions match the user's inventory
categories to the phase.

---

## 2026-11-08 — M6

### D026: Feed fit — piecewise per phase, never uniform

`fit_feed()` maps each template segment (seedling, veg, flower) onto
the corresponding actual segment with linear interpolation of EC;
ripen and flush are pinned to the end and never dropped. EC steps
between consecutive fitted days clamp to `max_ec_step_us` (default
200 µS/cm, configurable). Property tests: a 9-week-flower template
fits 8 and 11 weeks with ripen/flush preserved and EC steps within
clamps (spec §13); ripen/flush never drop across compressions from
42 to 84 flower days.

### D027: Substrate profiles and TDS scales

Built-in soil/coco/hydro presets from spec §5.3 with pH ranges,
watering styles, flush lengths, runoff check frequencies, and EC
bands (contested — labelled as one-source in the provenance). The
`TdsScale` enum (0.5/0.64/0.7) round-trips EC↔ppm within 1 µS/cm
(tested for all three scales × 10 EC values). Substrate presets
differ in pH, EC bands, flush, and watering style (tested — spec §13
"substrate switch changes recommendations").

### Lint-policy exceptions — M6 additions

| Crate | Items | Lint | Reason |
|---|---|---|---|
| leaflog-core | module `feed` | `clippy::cast_possible_truncation`, `clippy::cast_sign_loss` | The module converts float interpolation results (EC) to integer µS/cm; the casts are inherent |

---

## 2026-11-08 — M5

### D024: Phase forecast — sequential chain with reality compression

`forecast()` is a pure function over `ForecastInput` (photoperiod,
planned veg weeks, strain flower days, auto total, sourced default
ranges, and `Actuals` with flip/harvest/trichome days). The likely
chain builds sequentially (germ 3–10 → seedling 14–21 → veg [grower
weeks or auto age 28] → flower [strain days override] → dry 7–14 →
cure 14–30); each window carries earliest/likely/latest start+end.
When an actual event (an early flip, an early harvest) contradicts the
chain, **reality wins**: the historical phases before the actual
compress proportionally (forward compression pass), because their
predicted lengths no longer matter — the event is already logged.
Property tests sweep veg weeks × flower ranges × pinned actuals ×
auto totals asserting contiguity and ordering; golden tests pin the
exact expected days for Northern Lights (photoperiod, 4 veg weeks)
and GG4 Auto (70–84 days from seed).

### D025: Gantt rendering

The frontend renders the phase windows as a horizontal Gantt with
per-phase botanical accent colours, a light band for the
earliest/latest range, a solid bar for the likely window (✓ when
pinned by an actual), and a red today marker positioned by the grow
day count from `/api/grows/{id}/forecast`.

### Lint-policy exceptions (`#[allow]` register) — M5 additions

| Crate | Items | Lint | Reason |
|---|---|---|---|
| leaflog-frontend | module `gantt` | `clippy::cast_precision_loss` | Day counts are < 1000; i64→f64 for percentage layout cannot lose meaningful precision |
| leaflog-frontend | component `GanttTimeline` | `clippy::needless_pass_by_value` | Leptos component prop contract |
| leaflog-core | fn `add` | `clippy::too_many_arguments` | Phase-window builder takes (windows, phase, start, 3 lens, 2 flags); grouping would obscure |

---

## 2026-11-08 — M4

### D020: Supervisor link — one bridge, offline-tolerant

`HaBridge` owns the Supervisor connection: REST (`/core/api/states`,
`/core/api/history/period/...` with `filter_entity_id` +
`minimal_response`) called directly; a background task keeps a
WebSocket to `/core/websocket` subscribed via `subscribe_entities`
(filtered to the union of every grow's bindings — a binding change
restarts the socket with the new set), republishing state through a
`tokio::sync::watch` channel. The SSE `/api/live` endpoint emits the
current snapshot then one event per change; the frontend polls every
5 s (simpler than SSE in WASM; the stream exists for later). The
bridge is offline-tolerant: every endpoint works with the Supervisor
unreachable, and the socket reconnects with exponential backoff
(1,2,4,...60 s — unit-tested) plus a 30 s ping heartbeat. Reconnect
after a server drop is integration-tested against the mock.

### D021: Token hygiene

The Supervisor token lives in a redacted-Debug newtype
(`SupervisorToken`), is sent only as a Bearer header to the Supervisor,
and never appears in any response or log — asserted by an integration
test that exercises every HA endpoint (including the SSE stream) and
greps for the literal token.

### D022: Auto-capture and auto-log

Bound sensors (temperature, humidity, CO2, soil moisture, light,
reservoir pH/EC) snapshot into each new log entry's `sensor_snapshot`
rows; light-entity transitions (`light.*`) auto-log as `lights`
entries with the `auto_log_ha_events` setting as opt-out (default on).
Phase/day derivation in the auto-log path matches the action API.

### D023: Mock Supervisor — real WS protocol (closes D006)

`mock-ha` is now a lib+bin split: the library exposes the app for
in-process tests (backend dev-dependency), the binary for `just dev`.
The WebSocket speaks the real HA protocol (auth_required → auth with
token → auth_ok → subscribe_entities result → initial `+` state batch
→ 2 s tick events), the REST history endpoint returns
`minimal_response`-shaped series, and `GET /core/api/states` lists the
fake room. HA docs re-check 2026-11-08: apps rename remains
UI/docs-only; no config changes needed for M4.

### Lint-policy exceptions (`#[allow]` register) — M4 additions

| Crate | Items | Lint | Reason |
|---|---|---|---|
| (none new) | | | |

---

## 2026-11-08 — M3

### D017: Photo pipeline — re-encode strip, top-level trees

EXIF/GPS stripping is done by decoding to pixels and re-encoding a
clean JPEG (quality 95): whatever metadata the input carried cannot
survive. EXIF `DateTimeOriginal` is read *before* the strip and kept
as the capture time (spec §4.3); everything else is dropped. The
`Orientation` tag is honoured before it goes: pixels are rotated
upright at decode, so originals and thumbnails show right without
the tag. Thumbnails are lossless WebP with a 512-px longest edge
(the `image` crate's built-in encoder); the aspect ratio is kept. `originals/<grow>/` and `thumbnails/<grow>/` are top-level
so the app's `backup_exclude: photos/thumbnails` entry covers every
grow at once; missing thumbnails regenerate lazily on first request
(backup restores skip them by design).

### D018: EXIF timestamps are stored as naive UTC

`DateTimeOriginal` carries no timezone (camera-local time). It is
stored verbatim with a `Z` suffix. A timezone setting can correct
this later; re-basing stored timestamps would then be a migration.

### D019: M3 phase/day derivation is deliberately naive

Phase for a log entry derives from the grow start, the earliest
logged `Flip`, and any `Harvest` (seedling ≤ day 14 → vegetative →
flower after flip → drying after harvest; germination folded into
seedling). The M5 forecast engine replaces this — the derivation
lives in `leaflog-core` (`actions::derive_phase`) so the swap is
one function. HA docs re-check 2026-11-08: M3 touches no HA-facing
surface; no changes needed.

### Lint-policy exceptions (`#[allow]` register) — M3 additions

| Crate | Items | Lint | Reason |
|---|---|---|---|
| leaflog-frontend | `grows::clamp_int` | `clippy::cast_sign_loss`, `clippy::cast_possible_truncation` | One unavoidable f64→i64 form-input conversion; the saturating cast plus the checked `try_from` turn out-of-range values into `None` |

---

## 2026-11-08 — M2

### D012: SQLite via rusqlite, one connection, blocking-pool access

Implements D001: a single `rusqlite::Connection` behind a mutex, with
every query running inside `tokio::task::spawn_blocking` (`Db::with`).
WAL journal mode and `foreign_keys=ON` on open. Migrations are plain
`.sql` files in `crates/leaflog-backend/migrations/`, embedded with
`include_str!` and applied in order, each in its own transaction, with
the version tracked in a `schema_migrations` table. Chose a hand-rolled
runner (~40 lines) over `rusqlite_migration` to keep the dependency set
small.

### D013: M2 migration scope — only tables with shipped features

Migration 0001 creates `strain`, `equipment_item` and `settings` only.
Grow/plant/action-log tables arrive with the features that use them
(M3+); a versioned migration per milestone keeps the schema honest
instead of pre-creating §8's whole sketch. PPFD maps (M7), sensor
bindings (M4) and grow equipment snapshots (M3) are deferred.

### D014: Strain seeding runs only on an empty table

`seed::seed_strains_if_empty` inserts the bundled records when
`strain` is empty (first boot or wiped data) and never touches a
database that has any strain rows — so it can never overwrite user
edits or re-duplicate after deletes.

### D015: Bundled strain records — sourcing and licensing

Five records (Northern Lights, Amnesia Haze, Blue Dream, Gorilla Glue
#4, GG4 Auto). Numbers are cross-checked ranges from ≥2 public sources
(breeder pages where they exist: Sensi Seeds, Barney's Farm; otherwise
nursery/grower consensus); where sources disagree the stored range
spans them and the notes say so (Blue Dream's flowering window is
deliberately wide: 56–77 days). Evidence tags: `breeder` for
breeder-stated numbers, `grower_reported` for consensus, `inferred`
for the tolerance heuristics, `unverified` where stretch could not be
double-sourced (GG4). Licensing: durations/heights/percentages are
facts, not copyrightable expression; each record carries `source_url`
and a licence note stating exactly that, and no source prose is
reproduced. The user-triggered CSV/JSON importer is deferred to a
later milestone.

### D016: HA docs re-check (pre-M2)

Re-checked 2026-11-08: the add-ons → apps rename is UI/docs-only
(zero functional changes; config.yaml keys unchanged), confirmed via
the contributors' config reference. M2 has no HA-facing surface, so no
packaging changes were needed.

### Lint-policy exceptions (`#[allow]` register) — M2 additions

| Crate | Items | Lint | Reason |
|---|---|---|---|
| leaflog-frontend | module `api` | `clippy::future_not_send` | WASM is single-threaded; gloo-net response types are not `Send` and `spawn_local` does not require it |
| leaflog-frontend | `loader::get`, `grows::Detail::fetch`, `loader::retry_once_after_timeout`, `loader::race_timeout` | `clippy::future_not_send` | Same rationale as module `api`: the GET path races a timeout future and the wasm types are not `Send` (D180) |
| leaflog-frontend | `EquipmentPage`, `EquipmentForm`, `StrainsPage`, `StrainForm` | `clippy::too_many_lines` | **Historical**: the pages left with the D075 strip; kept as register history (the declarative-view reason now covers the surviving pages) |
| leaflog-backend | store `photos`, `feeds`, `actions`, `grows` serde writes | `clippy::missing_panics_doc` | Serialising plain data with serde_json cannot fail |
| leaflog-frontend | `OnboardingState` in `onboarding.rs` | `clippy::struct_excessive_bools` | **Historical**: D078 shrank the state to three booleans, under the lint's threshold; kept as register history |

---

## 2026-11-08 — M1

### D001: SQLite access via `rusqlite`, not `sqlx` (decided now, wired in M2)

`rusqlite` + `tokio::task::spawn_blocking` is the simplest option for a
single-user HA app with a low write rate: no compile-time query macros, no
`DATABASE_URL`/offline metadata for CI, no async driver ceremony.
`sqlx`'s compile-time checked queries would add build friction under the
strict lint policy for little benefit at this scale. Versioned migrations
will be embedded and applied on startup.

### D002: Workspace uses Rust edition 2024

The owner asked for the latest stable edition (2024, stable since Rust
1.85; workspace MSRV 1.88). The spec draft assumed 2021 because Leptos
0.8 predates 0.9's edition bump, but 0.8 compiles fine on 2024 — this
also future-proofs the planned Leptos 0.9 move and enables let-chains.

### D003: SPA assets — embedded in release, disk-served in dev

Release builds embed the Trunk `dist/` directory into the backend binary
with `include_dir`, so the HA image ships one static binary and the
ingress injection rewrites `index.html` at serve time. Dev builds serve
`dist/` from disk (cargo feature off) so `trunk watch` rebuilds appear
without recompiling the backend. The `dist/` directory is git-ignored and
always rebuilt by Trunk.

### D004: Crate names lowercased/prefixed vs. the spec draft

The spec drafts mention a `mock-HA` crate. Cargo package names are
lowercase by convention, so the crate is `mock-ha` (lib name `mock_ha`).
App crates carry the `leaflog-` prefix (`leaflog-core`, `leaflog-backend`,
`leaflog-frontend`) for unambiguous metadata; `mock-ha` stays unprefixed
because it is never published or shipped.

### D005: Production/dev mode detection

Production mode is active when `LEAFLOG_ENV=prod` **or** when
`SUPERVISOR_TOKEN` is present (i.e. running inside HA). Only then does the
backend enforce the ingress-proxy-only remote address `172.30.32.2`.
Dev mode (`just dev`, bare `cargo run`) accepts any remote address.

### D006: `mock-ha` M1 scope is REST-only

M1's mock Supervisor implements `GET /core/api/` and `GET /core/api/states`
with canned entities. The fake WebSocket (`subscribe_entities`) surface is
deferred to M4 when the real Supervisor client lands.

### D007: Image build strategy — musl cross-compilation inside the container

Per spec: no musl targets in the Devbox environment. The Dockerfile builds
each architecture natively (per-arch GitHub runners upstream, plain Podman
locally) using a Rust Alpine builder image; the final stage is the pinned
base image. Note the GHCR tag scheme: `<alpine>-<yyyy.mm.n>` (for example
`3.24-2026.11.0`) — the docker-base *GitHub release* numbers (for example
`2026.11.0`) are **not** image tags. Resolved from `ghcr.io/v2` on
2026-11-08; never `latest`.

### D008: Leptos ingress spike outcome

Recorded after the spike runs (see `docs/ARCHITECTURE.md` §Ingress).
Mechanism verified by research 2026-11-08: `leptos_router` 0.8 exposes a
runtime `<Router base=…>` prop; Trunk builds with `--public-url ./`.
**Spike result: PASSED** — integration tests under an arbitrary prefix
(`leaflog-backend` `tests/ingress.rs`) cover injection, relative-only
assets, deep links; manual deep-link/refresh under `just dev` confirmed.

### D009: Trunk `wasm-bindgen` handling, and no `wasm-opt`

Trunk downloads a matching `wasm-bindgen` CLI automatically when none is
on `PATH` — this works locally, but **failed on the aarch64 CI builder**
(the downloaded binary never materialized; the D009 fallback became
necessary on first use). The image builder therefore installs a pinned
`wasm-bindgen-cli` (0.2.130, matching the crate) next to Trunk;
`devbox.json` still relies on Trunk's auto-fetch.

`wasm-opt` is **not** run (no `data-wasm-opt` on the rust asset): the
nixpkgs binaryen build rejects Rust's bulk-memory opcodes without
`--enable-bulk-memory-opt`, which Trunk cannot pass. Release builds
still get rustc `opt-level` + release LTO. Revisit when Trunk/binaryen
cooperate on feature flags.

Related: the workspace release profile must **not** set `strip = true`.
Stripping removes the wasm `target_features` custom section, so
`wasm-bindgen` cannot detect enabled features and downloads its own
`wasm-opt` (version_123) to compensate — which fails on the same
bulk-memory validation. The backend binary is stripped in the Dockerfile
instead.

### D010: Placeholder app icon/logo

`leaflog/icon.png` and `leaflog/logo.png` are generated placeholders
(simple leaf mark, calm green) so the app installs with a sane look from
M1. Final artwork is an M8 polish task.

### D011: s6 user bundles deprecation notice

The base image's s6-overlay logs a deprecation warning for defining the
user bundle in `/etc/s6-overlay/s6-rc.d/user/contents.d` (our
enablement file for the `leaflog` longrun service); upstream now prefers
`/etc/s6-overlay/user-bundles.d`. Works fine on the pinned base
(3.24-2026.11.0); migrate when a future base bump requires it.

### D081: predefined equipment seed data, no personal purchase details

*(Numbered D081 in 2026-11-17, D083's cleanup: the entry first
shipped as D012, a number the earlier M2 storage decision already
held; the original number stays with that decision. D075's supersede
list now points here.)*

`seeds/equipment.json` ships a starter inventory (a 60x60 tent setup:
Spider Farmer tent/light/filters, VIVOSUN humidifier/clip fan, meters,
pots, substrate, feeds and curing kit) seeded into an empty
`equipment_item` table by `seed_equipment_if_empty`, mirroring the
strain seeding. The repo is public (GitHub + HACS), so the bundled
records carry product facts only — no purchase dates, prices, order
references or other personal history; those live solely in the user's
own database. The five Dutch Passion strains added to
`seeds/strains.json` follow the same rule: breeder-published facts with
per-field evidence tags, sources cited per the seed-data discipline.

### D082: offset-less action timestamps read as UTC

*(Numbered D082 in 2026-11-17, D083's cleanup: the entry first
shipped as D013, a number the earlier M2 migration-scope decision
already held; the original number stays with that decision.)*

The quick-add form's `<input type="datetime-local">` yields
`YYYY-MM-DDTHH:MM` (seconds and UTC offset absent), and its
sanitization rejects a pre-filled `Date.toISOString()` value outright.
`validate_action` (api_grows.rs) therefore normalizes such values to
RFC 3339 **UTC** before validation — `assume_utc`, not server-local —
because the field is labelled "(UTC)" in the UI and `Date.toISOString()`
(which supplies the prefill) is UTC. RFC 3339 input with an explicit
offset passes through unchanged. The frontend prefill keeps the
`YYYY-MM-DDTHH:MM` prefix of `toISOString()` so the field renders it.

### Lint-policy exceptions (`#[allow]` register)

Every narrowly scoped exception to the mandatory lint block, each with a
one-line reason at the site. Patterns shared by more than one item are listed
once per crate.

| Crate | Items | Lint | Reason |
|---|---|---|---|
| leaflog-backend | `ingress::IngressPath` | `clippy::module_name_repetitions` | The domain name (`IngressPath`) is the right name; the module is `ingress` |
| leaflog-backend | Axum handlers and middlewares: `app.rs` `index`, `fallback`, `supervisor_gate`; handlers in `api.rs`, `api_chart.rs`, `api_env.rs`, `api_feeds.rs`, `api_grows.rs`, `api_ha.rs`, `api_history.rs`, `api_locale.rs` | `clippy::needless_pass_by_value` | Axum handlers/middlewares must take extractors (`State`, `HeaderMap`, `Request`) by value |
| leaflog-backend | `app.rs` handler `health`; `theme_harness.rs` harness route | `clippy::unused_async` | Axum handlers must be `async fn` even when the body never awaits |
| leaflog-backend | `api_chart.rs` fn `fetch_role_series` | `clippy::cast_possible_truncation`, `clippy::cast_sign_loss` | The window hours are small positive constants (24/168/720); the HA history call takes `u32` |
| leaflog-backend | `api_grows.rs` fn `upload_photo`, `store::grows` fn `map_grow` | `clippy::too_many_lines` | Row/photo plumbing is declarative; splitting would obscure the shape |
| leaflog-backend | store `photos`, `feeds`, `actions`, `grows` serde writes | `clippy::missing_panics_doc` | Serialising plain data with serde_json cannot fail |
| leaflog-backend | `db::embedded` module | `missing_docs` | Refinery `embed_migrations!` output; the wrapper module documents the contract |
| mock-ha | handlers `config`, `notify`, `states`, `history`, `websocket` | `clippy::needless_pass_by_value` | Same Axum handler contract as above |
| mock-ha | struct `HistoryQuery` | `dead_code` | Mirrors HA's query shape; `filter_entity_id` is only read by the history arm |
| leaflog-core | `feed.rs` module + `TdsScale` conversions | `clippy::cast_possible_truncation`, `clippy::cast_sign_loss` | SI scaling rounds to whole µL/L·mg/L steps before casting; grafted substrate/TDS arithmetic (ADR 0004) |
| leaflog-core | fn `env::advisor_watts` | `clippy::cast_possible_truncation`, `clippy::cast_sign_loss` | The value is rounded and floored at 1 before the cast, and f64→u32 casts saturate rather than wrap |
| leaflog-core | fn `forecast::add` | `clippy::too_many_arguments` | Phase-window builder takes windows, phase, start, three lengths, two flags; grouping would obscure the call sites |
| leaflog-core | `chart.rs` fn `parse_ha_epoch` | `clippy::cast_possible_truncation` | HA timestamps are whole seconds inside a bounded range, so the floor is exact |
| leaflog-core | `light_timeline.rs` fn `push_merged` | `clippy::float_cmp`, `clippy::suspicious_operation_groupings` | Range edges are preset constants copied bit-identical (D074); `end == start` is the butt-join check |
| leaflog-frontend | modules `api`, `component_tests` | `clippy::future_not_send` | WASM is single-threaded; gloo-net response types are not `Send` and `spawn_local` does not require it |
| leaflog-frontend | `loader::get`, `loader::retry_once_after_timeout`, `loader::race_timeout`, `grows::Detail::fetch` | `clippy::future_not_send` | Same rationale as module `api`: every page GET races a timeout future (D180) |
| leaflog-frontend | components in `lib.rs`, `ui.rs`, `settings.rs`, `Home`, and `EnvTile` in `dashboard.rs` | `clippy::must_use_candidate` | The Leptos `#[component]` macro drops a hand-written `#[must_use]`, so the lint fires on the generated function |
| leaflog-frontend | components and view helpers in `grows.rs`, `story.rs`, `schedules.rs`, `dashboard.rs`, `feed.rs`, `gantt.rs`, `history.rs`, `edit.rs`, `onboarding.rs`, `quick_add.rs`, `bindings.rs`, `light_cycle.rs` | `clippy::too_many_lines` | Declarative view code, not logic; splitting would obscure the layout |
| leaflog-frontend | component props and view helpers in `feed.rs`, `schedules.rs`, `dashboard.rs`, `gantt.rs`, `grows.rs` (`timeline_entry_in_zone`) | `clippy::needless_pass_by_value` | Leptos `#[component]` props and view closures retain state, so values move in by contract |
| leaflog-frontend | module `gantt` | `clippy::cast_precision_loss` | Day counts are < 1000; i64→f64 for percentage layout cannot lose meaningful precision |
| leaflog-frontend | `grows.rs` fn `clamp_int` | `clippy::cast_sign_loss`, `clippy::cast_possible_truncation` | One unavoidable f64→i64 form-input conversion; the saturating cast plus the checked `try_from` turn out-of-range values into `None` |
| leaflog-frontend | `ui.rs` fn `now_ms` | `clippy::cast_sign_loss`, `clippy::cast_possible_truncation` | `Date::now()` is always a positive, finite millisecond count |
| leaflog-frontend | `history.rs` fn `summary` | `clippy::cast_precision_loss` | u16/f64 day and gram tallies fit a diary's scales far below float precision (D133) |
| leaflog-frontend | tests in `history.rs`, `chart_option.rs` | `clippy::float_cmp` | The tests re-add the same f64 constants bit-identically; exact comparison is the point |
| leaflog-frontend | `settings.rs` fn `whole` | `clippy::cast_possible_truncation` | The cast saturates and the checked conversion falls back to 1 (D154) |
| leaflog-frontend | `dashboard.rs` fields `EnvSnapshot::phase`, `equipment_suggestions` | `dead_code` | Coach payload completeness; the fields surface through the coach strip, not this view |
| leaflog-frontend | `lib.rs` `generated_i18n` module | `missing_docs`, `clippy::pedantic`, `clippy::nursery` | leptos-i18n macro output; the one codegen allow (D114) |
| leaflog-core | `actions.rs` fn `round_to` | `clippy::cast_sign_loss`, `clippy::cast_possible_truncation` | The whole-number fact fields (EC in µS/cm, the percentages) take the form's float; the saturating cast plus the checked `try_from` turn out-of-range values into `None` (D177) |
