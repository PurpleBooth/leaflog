# Leaflog Architecture

This file records the structural decisions behind Leaflog. The
threat model is [`THREAT-MODEL.md`](THREAT-MODEL.md).

## Crate graph

```
┌────────────────────────────────────────────────────────────┐
│                     leaflog-frontend (wasm)                │
│          Leptos 0.8 CSR SPA, built with Trunk              │
│              (browser, talks only to backend)              │
└───────────────┬────────────────────────────────────────────┘
                │ JSON REST + one WS/SSE channel (relative URLs)
┌───────────────▼────────────────────────────────────────────┐
│                     leaflog-backend (native)                │
│   Axum + Tokio; serves the SPA; SQLite in /data           │
│   the only component allowed to talk to HA Supervisor      │
└───────┬──────────────────────────────────┬─────────────────┘
        │ depends on                       │ SUPERVISOR_TOKEN (Bearer)
┌───────▼──────────────┐        ┌──────────▼─────────────────┐
│     leaflog-core     │        │  Home Assistant Supervisor │
│ domain types + pure  │        │  REST + WebSocket          │
│ engines (no I/O)     │        │  (mock-ha fakes this in    │
│ used by both sides   │        │   development)             │
└──────────────────────┘        └────────────────────────────┘
```

- **`leaflog-core`**: shared domain types and pure engines (forecast,
  feed-fit, VPD, lamp-height, recommendations, chart series merge,
  appearance vocabulary). No I/O, unit-testable, compiles for native
  and `wasm32-unknown-unknown`. It also owns the wire types the other
  two crates serialize and deserialize, the live HA wire types
  included, the `Role` table, the history endpoint's
  pure chart pipeline, the per-action fact table, the
  Light Cycle staircase (`light_timeline`) and the input rules
  the API enforces (`GrowInput::validate`, `ActionInput::validate`).
- **`leaflog-backend`**: Axum server. Serves the compiled SPA, the
  JSON API, and SQLite persistence in `/data`. The only
  component that ever holds `SUPERVISOR_TOKEN`; it must work fully
  with HA unreachable. `ha/` is the one Supervisor adapter (`ha` is
  the typed bridge, `ha::socket` the WebSocket dialect),
  `store/` maps rows to core types, `db.rs` owns the connection and
  every transaction, and `timeline.rs` owns the phase on a
  grow day and every write that moves it.
- **`leaflog-frontend`**: Leptos CSR mode SPA built with Trunk. Never
  talks to Home Assistant directly. Every page fetches through
  `loader`; the grow overview's entry form is `entry_draft`;
  `storage` owns the localStorage keys; `theme_look`
  is the chart palette.
- **`mock-ha`**: an Axum app that fakes the Supervisor API surface
  (`/core/api/...`) with canned sensor data, so `just dev` needs no
  real HA.
- **`leaflog-ci`** (`.dagger/pipeline/`): CI as a Dagger pipeline — a Rust CLI
  that drives a Dagger engine where every gate runs as a container.
  Its own Cargo workspace on purpose: the CI tool must never join the
  root workspace, or `cargo test --workspace` / clippy / the shipped
  image would start building the CI tool with the product.
  `src/stack.rs` pins and checksum-verifies every tool it fetches
  (cocogitto, gitleaks, cargo-deny, vale, crane, cosign, Trivy, the
  Dagger CLI itself, Playwright + Chromium). The other modules map to
  the pipeline's stages: `src/gate.rs` the fmt → clippy → tests →
  wasm → frontend sequence; `src/e2e.rs` the Playwright suite against
  backend + mock Supervisor as Dagger services; `src/audit.rs` the
  commit/secret/dependency/prose gates; `src/image.rs` the
  build-scan-sign-publish image flow (keyless cosign, identity pinned
  to the workflow); `src/release.rs` the tag-driven release (changelog
  regen, version sync, push).

  The GitHub Actions workflows under `.github/workflows/` are thin
  triggers that build this binary and call it. Branch protection
  rules reference the workflow/job names, so the names are kept
  stable across pipeline rewrites.

## Module map

The layering rule the modules encode: `leaflog-core` holds every type
that crosses a crate boundary and every pure computation; a
backend handler stays thin over the store; a frontend page states its
fetch and its view.

**`leaflog-core`**: `forecast`, `feed`, `env`, `light_cycle`, `chart`,
`units`, `format`, `tz`, `appearance`, `theme`, `history`, `story`,
and the modules the later refactors added or reshaped (the core
crate root lists them alphabetically; the bullets follow the
dependencies):

- `role` — the `Role` type (GLOSSARY: Role). `Role::BINDABLE` is the
  binding form's seven; `Role::CHARTABLE` adds the derived VPD and the
  pH/EC pairs; `Role::spec()` is the one per-role table (source roles,
  unit, band strategy, marker kinds, chart group, and the display
  columns `display_order` / `chips_when_unbound`).
  `Role::card_order()` derives the Environment section's card list
  from it; `label()` is the wire name and `from_label` is called only
  at the wire edge.
- `chart_pipeline` — the pure half of the history endpoint: it folds a
  role's fetched source series into the charted series, projects the
  backend's timeline windows to `PhaseSpan` boundaries once per request
  (`phase_spans`), resolves the window's light-state timeline and
  builds the Target Band segments. An HA outage degrades to
  snapshot-only (`degraded: true`) instead of an error, per the Dead
  binding rule.
- `light_timeline` — the Light Cycle staircase: the window's lights-on/off
  timeline from the grow's schedule and the bound light's readings, resolved
  by precedence, and the light-stepped Target Band segments.
- `chart` — the window and series arithmetic over the `PhaseSpan`s, the
  plain Target Bands, the VPD derivation and the markers.
- `actions` — `ActionType::facts()` is the fact table (GLOSSARY: Fact):
  `FactField`, `FactUnit`, `FactValue` and `FactSpec` (field, unit,
  step, minimum) drive the entry form, the timeline's fact grid and the
  last-used memory alike. `ActionType::group()` answers an
  `ActionGroup` whose membership and order are the quick-add dialog's
  five groups.
- `env` — the VPD/lamp engines, and `coach_tips(phase, substrate)`,
  which answers `CoachTip { code: TipCode, params: TipParams }`: the
  core names the tip and the numbers it interpolates, the frontend
  catalogue (`env.tip.<code>`) carries every sentence.
- `forecast` — the phase windows from the logged actuals; `phase_at`
  is the one lookup of a grow day's phase.
- `grows` — `Grow`, `Plant`, their inputs and `ActionInput`, each input
  carrying its own `validate()` → `InputError`.
- `ha` — the live wire types `LiveEntity`, `Reading` and `LiveData`,
  declared once for both crates.
- `tz` — the grow's local date and Day count arithmetic under a named
  zone.

**`leaflog-backend`**: `app` (router and the two ingress middlewares),
the `api_*` route modules, `photos`, `alerts`, `catalog`, `assets`,
`ingress`, `seed`, `observed`, `theme_harness`, and:

- `timeline` — the grow day and local date of an instant, and
  `phase_on_day`, the one rule behind every stored `phase` column: the
  forecast engine's windows (`windows`), re-anchored by the logged
  actuals. `apply(tx, &TimelineMove, tz)` is the only way a handler
  logs, edits or deletes an entry or creates or edits a grow: row
  write → re-date → `rederive_phases` → `fit_or_clear`, in one
  transaction. The former `api_phase` module is gone.
- `db` — `Db::open` (quick-check, WAL checkpoint), `Db::with`
  and `Db::with_tx`, the only place a transaction starts; a
  store write takes the `Transaction` it is handed, and a poisoned
  lock is recovered rather than propagated.
- `store/` — `actions`, `feeds`, `grows`, `photos`, `sensors`,
  `retention`, `settings`: SQL rows ⇄ core types. `dated_rows`
  (crate-private) names a dated table (`action_log`, `photo`) so its
  `redate` / `rephase` / `earliest_timestamp` / `list_in_interval`
  exist once. `feeds::fit_or_clear` is the only function that
  writes a plan; `StoreError` reaches the browser as a fixed
  phrase.
- `ha/` — `ha` is the typed `HaBridge` the handlers use: REST with the
  Bearer token, `history()` and `history_between()` returning typed
  `HistoryPoint`s, the cached timezone/language/units, and
  `state_changes()`, a broadcast of every state change the socket
  applies. `ha::socket` is the only place that speaks the Supervisor
  WebSocket dialect (auth handshake, `subscribe_entities`, ping,
  reconnect backoff); its REST getters retry a transient Supervisor
  failure once after a second. The bridge reads HA and writes
  nothing; `mock-ha` is the second adapter on the other side of this
  seam.
- `alerts` — every HA-sourced write and notification: environment
  alert routing under the opt-in, and the light auto-log, which drains
  `state_changes()` and writes one `lights` entry per bound grow
  through `timeline::apply`.

**`leaflog-frontend`**: the pages (`grows` = list, creation and the
Grow overview, `edit`, `history`, `onboarding`, `schedules`,
`settings`), the Grow overview's sections (`dashboard` = the
environment, lamp and coach tiles, `env_section`, `feed`,
`light_cycle`, `quick_add`, `bindings`, `live`, `story`), the phase
picker's pure logic (`phase_pick`), the charts (`chart`,
`chart_option` with `SeriesName` — the names a tooltip or click
routes on — `gantt`), the shared surface (`ui`, `theme`), and:

- `api` — the JSON client over relative paths; `failure_text` is the
  one error-formatting place.
- `loader` — `Loader<T>`, the page-level fetch → data / error / loading
  loop (`load`, `refresh`, `retry`, `run`, `side_get`, `fail`);
  `loader::get` is the only GET path and retries once after a 10 s
  timeout. A page's second and third requests go through
  `side_get` under the page's own cycle: a side failure raises the same
  banner and Retry re-issues every request.
- `entry_draft` — `EntryDraft`, the grow overview's Entry draft
  (GLOSSARY) as one `Copy` handle; every entry point opens it through
  `open`/`open_feed`, `save` is the one posting path, and it
  owns the quick-add dialog's open flag and the Phase pick
  (`open_phase_pick`, `close_phase_pick`) beside the draft.
- `storage` — `StorageKey` and the only localStorage reads and
  writes: `last_used`, the quick-add recents and the Environment
  section's window parse what it returns.
- `labels` — the localised display labels for the core enums, kept as
  `match` arms because the catalogs key at compile time only.
- `theme_look` — `ChartLook::resolve()` reads each `--color-*` slot off
  the root element with the `tailwind.css` literal as its fallback;
  `phase_color` is the Gantt's phase table.

## Ingress: how serving works

Home Assistant serves the app under
`/api/hassio_ingress/<token>/`. Everything below follows from that:

1. **Build time.** Trunk builds the SPA with a *relative* public URL
   (`public_url = "./"` in `Trunk.toml`), so every asset reference in
   `index.html` is relative (`./leaflog-frontend-*.js` and friends,
   content-hashed at the dist root). No base path is ever baked into
   the build; Trunk emits no `<base>` tag at all under a relative
   public URL.
2. **Serve time.** The backend reads the `X-Ingress-Path` request
   header (set by HA's ingress proxy) and injects, into the served
   `index.html`:
   - `<base href="{path}/">` so the browser resolves relative asset
     and route URLs under the ingress prefix, and
   - `window.__LEAFLOG_BASE__ = "{path}"` so the Leptos router can set
     its base at runtime (`<Router base=…>`, leptos_router 0.8).
3. **Asset embedding.** Release builds embed `dist/` in the backend
   binary (`include_dir`), so the container ships a single static
   binary. Dev builds serve `dist/` from disk so `trunk watch`
   rebuilds are picked up without recompiling the backend.
4. **Security.** In production mode (a Supervisor environment is
   detected) the backend accepts connections only from HA's ingress
   proxy address `172.30.32.2`; there is no login screen because HA
   has already authenticated the user.

```
Browser                    Backend                      HA Supervisor
  │  GET {base}/             │                              │
  │─────────────────────────►│ read X-Ingress-Path          │
  │                          │ inject <base> + JS global    │
  │◄─────── index.html ──────│                              │
  │  GET {base}/pkg/app.wasm │                              │
  │◄─────── embedded asset ──│                              │
  │  GET {base}/api/...      │      (read-only REST/WS)     │
  │─────────────────────────►│─────────────────────────────►│
```

## Development flow (`just dev`)

```
mock-ha (fake Supervisor on :8098)
backend (dev mode, disk assets, random ingress prefix)
trunk watch (rebuilds dist/ on change)
```

The dev backend prints a URL like
`http://127.0.0.1:8099/api/hassio_ingress/<random>/` that behaves like
real ingress (arbitrary prefix, header injection, deep links) without
a Home Assistant instance.

## Grow overview redesign

Three subsystems and one rule:

- **Phases are events.** The phase picker, a quick-add chip, records Flip / Harvest / Phase-change actions; the forecast
  pins its boundaries from the same event stream (latest event per
  boundary wins) and re-anchors: bands, coach, lamp advice and the
  day-count target follow. The design keeps no override state
  anywhere. The entry and photo `phase` columns are a cache of the
  same windows: `timeline::phase_on_day` (core `forecast::phase_at`) derives them, and `timeline::apply` re-derives them inside
  the moving write's own transaction.
- **Charts are one endpoint plus a pure core merge.**
  `GET /api/grows/{id}/history` merges HA history with Leaflog's own
  log-time snapshots per role (the pure half is
  `leaflog_core::chart_pipeline`); the corridor (temperature,
  RH window, VPD, soil band) comes from phase-keyed presets in core.
  The frontend renders charts with ECharts' SVG renderer, driven from
  Rust; the bundle is a build-time artifact. HA
  outages degrade to snapshot-only, per the Dead binding rule.
- **The app lands on the active grow's overview**, not a marketing
  page; fresh installs still meet the onboarding wizard.

## Feeding schedules

Feeding is a product-dose grid, not an EC plan. A **feeding schedule**
owns its product rows (free-text name/group/note, `ml/L` or `g/L`) and
stage dose ranges (`ProductDoses`: propagation, veg, week-indexed
flowering, water; SI micro-steps internally, locale decimals on
screen). Fitting time-warps the grid onto the grow's actual timeline
at week granularity and freezes the result into `feed_plan` +
`feed_plan_day`. The overview renders from those plan days alone, so a
finished grow keeps its plan even if the schedule later disappears.
Schedules live in a global library (`/schedules`), outlive grows and
ignore the grow's medium; deleting one nulls the grows' references and
leaves their frozen plans untouched (integrity in Rust: no
database FK, because migrations run under `foreign_keys=ON` inside
refinery's per-migration transaction, so a rebuild is impossible in
place).

The builtin EC feed templates and their fitted EC days were removed by
migration V19 with no EC→dose conversion (a converted guess would
masquerade as authority). The library ships empty and users enter real
charts. Refits run on assign, on timeline changes and on schedule
edits (the editor refits every grow that uses the schedule on save).

## Localisation

The app speaks English and German. Strings live in compile-time
catalogs (`leptos_i18n` 0.6.3): `crates/leaflog-frontend/locales/en.json`
is the key source of truth, `de.json` mirrors it key-for-key in
du-form. The generated i18n module lands in `OUT_DIR`; `build.rs`
panics on EN↔DE key drift, so a missing key never ships. Nothing is
fetched at runtime.

The locale chain: Home Assistant user language first (`GET /api/locale`
carries the `language` field the backend captures from the documented
config endpoint on every reconnect), then the browser locale, then
English. Tags map by prefix (`de*` → de, `en*` → en); anything else
falls through. No picker, no persistence.

The backend has its own small catalog for the strings it owns:
the environment-alert notification templates and the five standard
error wrapper phrases (not found, bad request, conflict, internal
error, service unavailable). `crates/leaflog-backend/src/catalog.rs`
holds an exhaustive `(locale, message)` match: key parity is a build
error, not a runtime check. The alert path follows the bridge's cached
language; the wrappers follow the language the config fetch publishes
process-wide, because a response conversion has no state access.
Interpolated detail text (store errors, entity and category names,
alert kinds) stays English.

### Keying a string (the pattern for the keying batches)

An English literal becomes a key, one catalog entry per locale, and a
`t!()` call. Worked example, the Grows empty state:

```rust
// 1. The literal in the view:
<p class="py-6 text-center text-base-content/60">"No grows yet — start your first one."</p>

// 2. The key path mirrors the page and purpose (grows.empty).
//    Add it to BOTH catalogs in the same edit; the build fails
//    otherwise (key parity).
{
  "grows": {
    "empty": "No grows yet — start your first one."
  }
}
{
  "grows": {
    "empty": "Noch keine Anbauten — starte deinen ersten."
  }
}

// 3. The call: grab the context once per component, use it in the
//    view. Interpolated values use {{ name }} in both catalogs and
//    named arguments at the call site.
let i18n = use_i18n();
<p class="py-6 text-center text-base-content/60">{t!(i18n, grows.empty)}</p>
<p>{t!(i18n, grows.started, date = grow.started_on)}</p>
```

German drafts du-form ("starte deinen ersten", never "starten Sie").
Seed data, evidence tags and breeder names stay untranslated.
