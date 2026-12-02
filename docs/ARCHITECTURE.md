# Leaflog Architecture

This file records the structural decisions behind Leaflog. One-off choices
live in [`DECISIONS.md`](DECISIONS.md); the product spec is
[`SPEC.md`](SPEC.md); the threat model is
[`THREAT-MODEL.md`](THREAT-MODEL.md).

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
│   Axum + Tokio; serves the SPA; SQLite in /data (M2);      │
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

- **`leaflog-core`** — shared domain types and pure engines (forecast,
  feed-fit, VPD, lamp-height, recommendations, chart series merge,
  appearance vocabulary). No I/O, unit-testable, compiles for native and
  `wasm32-unknown-unknown`. It also owns the wire types the other two
  crates serialize and deserialize (D174), the `Role` table (D176), the
  history endpoint's pure chart pipeline (D176) and the per-action
  fact table (D177).
- **`leaflog-backend`** — Axum server. Serves the compiled SPA, the JSON
  API, and (from M2) SQLite persistence in `/data`. The only component
  that ever holds `SUPERVISOR_TOKEN`; it must work fully with HA
  unreachable. `ha.rs` is the one Supervisor adapter (D175), `store/`
  maps rows to core types, `db.rs` owns the connection and every
  transaction (D172), and `timeline.rs` owns the phase on a grow day
  (D171).
- **`leaflog-frontend`** — Leptos CSR mode SPA built with Trunk. Never
  talks to Home Assistant directly. Every page fetches through `loader`
  (D180); the grow overview's entry form is `entry_draft` (D178);
  `storage` owns the localStorage keys (D179); `theme_look` is the chart
  palette (D181).
- **`mock-ha`** — an Axum app that fakes the Supervisor API surface
  (`/core/api/...`) with canned sensor data so `just dev` needs no real HA.

## Module map

The layering rule the modules encode: `leaflog-core` holds every type
that crosses a crate boundary (D174) and every pure computation; a
backend handler stays thin over the store; a frontend page states its
fetch and its view (D180).

**`leaflog-core`** — `forecast`, `feed`, `env`, `light_cycle`, `chart`,
`units`, `format`, `tz`, `appearance`, `theme`, `history`, `story`, and
the modules the post-M8 refactor added:

- `role` — the `Role` type (GLOSSARY: Role). `Role::BINDABLE` is the
  binding form's seven; `Role::CHARTABLE` adds the derived VPD and the
  pH/EC pairs; `Role::spec()` is the one per-role table (source roles,
  unit, band strategy, marker kinds, chart group); `label()` is the
  wire name and `from_label` is called only at the wire edge (D176).
- `chart_pipeline` — the pure half of the history endpoint: it folds a
  role's fetched source series into the charted series, resolves the
  window's light-state timeline and builds the Target Band segments; an
  HA outage degrades to snapshot-only (`degraded: true`) instead of an
  error, per the Dead binding rule (D176).
- `actions` — `ActionType::facts()` is the fact table (GLOSSARY: Fact):
  `FactField`, `FactUnit`, `FactValue` and `FactSpec` (field, unit,
  step, minimum) drive the entry form, the timeline's fact grid and the
  last-used memory alike (D177).

**`leaflog-backend`** — `app` (router and the two ingress
middlewares), the `api_*` route modules, `photos`, `alerts`,
`catalog`, `assets`, `ingress`, `seed`, `observed`, `theme_harness`,
and:

- `timeline` — the grow day and local date of an instant, and
  `phase_on_day`, the one rule behind every stored `phase` column: the
  forecast engine's windows, re-anchored by the logged actuals.
  `rederive_phases` refreshes the entry and photo caches inside the
  moving write's transaction (D171); the former `api_phase` module is
  gone.
- `db` — `Db::open` (quick-check, WAL checkpoint, D169), `Db::with`
  and `Db::with_tx` (D172), the only place a transaction starts; a
  store write takes the `Transaction` it is handed, and a poisoned
  lock is recovered rather than propagated.
- `store/` — `actions`, `feeds`, `grows`, `photos`, `sensors`,
  `retention`, `settings`: SQL rows ⇄ core types. `feeds::fit_or_clear`
  is the only function that writes a plan (D173); `StoreError` reaches
  the browser as a fixed phrase (D170).
- `ha` — `LiveEntity::reading()` classifies a state string as a
  `Reading`; `history()` and `history_between()` return typed
  `HistoryPoint`s (D175). `mock-ha` is the second adapter on the other
  side of this seam.

**`leaflog-frontend`** — the pages (`grows` = list, creation and the
Grow overview, `edit`, `history`, `onboarding`, `schedules`,
`settings`), the Grow overview's sections (`dashboard` = the
environment, lamp and coach tiles, `env_section`, `feed`,
`light_cycle`, `quick_add`, `bindings`, `live`, `story`), the phase
picker's pure logic (`phase_pick`), the charts (`chart`,
`chart_option`, `gantt`), the shared surface (`ui`, `theme`), and:

- `api` — the JSON client over relative paths; `failure_text` is the
  one error-formatting place.
- `loader` — `Loader<T>`, the page-level fetch → data / error / loading
  loop (`load`, `refresh`, `retry`, `run`, `fail`); `loader::get` is the
  only GET path and retries once after a 10 s timeout (D180).
- `entry_draft` — `EntryDraft`, the grow overview's Entry draft
  (GLOSSARY) as one `Copy` handle; every entry point opens it through
  `open`/`open_feed`, and `save` is the one posting path (D178).
- `storage` — `StorageKey` and the only localStorage reads and writes
  (D179); `last_used`, the quick-add recents and the Environment
  section's window parse what it returns.
- `labels` — the localised display labels for the core enums, kept as
  `match` arms because the catalogs key at compile time only (D182).
- `theme_look` — `ChartLook::resolve()` reads each `--color-*` slot off
  the root element with the `tailwind.css` literal as its fallback;
  `phase_color` is the Gantt's phase table (D181).

## Ingress: how serving works

Home Assistant serves the app under
`/api/hassio_ingress/<token>/`. Everything below follows from that:

1. **Build time** — Trunk builds the SPA with a *relative* public URL
   (`public_url = "./"` in `Trunk.toml`), so every asset reference in
   `index.html` is relative (`./leaflog-frontend-*.js` and friends,
   content-hashed at the dist root). No base path is ever baked into
   the build — Trunk emits no `<base>` tag at all under a relative
   public URL.
2. **Serve time** — the backend reads the `X-Ingress-Path` request header
   (set by HA's ingress proxy) and injects, into the served `index.html`:
   - `<base href="{path}/">` so the browser resolves relative asset and
     route URLs under the ingress prefix, and
   - `window.__LEAFLOG_BASE__ = "{path}"` so the Leptos router can set
     its base at runtime (`<Router base=…>`, leptos_router 0.8).
3. **Asset embedding** — release builds embed `dist/` in the backend
   binary (`include_dir`), so the container ships a single static
   binary. Dev builds serve `dist/` from disk so `trunk watch` rebuilds
   are picked up without recompiling the backend.
4. **Security** — in production mode (a Supervisor environment is
   detected) the backend accepts connections only from HA's ingress
   proxy address `172.30.32.2`; there is no login screen because HA has
   already authenticated the user.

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
real ingress (arbitrary prefix, header injection, deep links) without a
Home Assistant instance.

## Milestone map

| Milestone | Adds |
|---|---|
| M1 | workspace, ingress-correct SPA serving, HA packaging, CI |
| M2 | SQLite schema + migrations, equipment, strains |
| M3 | action log, photo pipeline (EXIF strip, WebP thumbs) |
| M4 | Supervisor client (REST + WS), live data, history charts |
| M5 | phase forecast engine + Gantt timeline |
| M6 | feed templates + fit-to-timeline, substrate profiles |
| M7 | VPD/env engine, lamp advisor, phase coach, dashboard |
| M8 | hardening, docs, screenshots, accessibility |

## Grow overview redesign (post-M8, spec 2fe2dcc)

Three subsystems and one rule, per D073/D074:

- **Phases are events.** The phase picker — a quick-add chip since
  D148 — records Flip / Harvest / Phase-change actions; the forecast
  pins its boundaries from the same event stream (latest event per
  boundary wins) and re-anchors — bands, coach, lamp advice and the
  day-count target follow. The design keeps no override state anywhere.
  The entry and photo `phase` columns are a cache of the same windows:
  `timeline::phase_on_day` derives them, and a write that moves the
  timeline re-derives them in its own transaction (D171).
- **Charts are one endpoint plus a pure core merge.**
  `GET /api/grows/{id}/history` merges HA history with Leaflog's own
  log-time snapshots per role (the pure half is
  `leaflog_core::chart_pipeline`, D176); the corridor (temperature, RH
  window, VPD, soil band) comes from phase-keyed presets in core. The
  frontend renders charts with ECharts' SVG renderer, driven from
  Rust — the bundle is a build-time artifact (ADR 0001, D088). HA
  outages degrade to snapshot-only, per the Dead binding rule.
- **The app lands on the active grow's overview**, not a marketing
  page; fresh installs still meet the onboarding wizard.

## Feeding schedules (ADR 0004, D128–D129)

Feeding is a product-dose grid, not an EC plan. A **feeding schedule**
owns its product rows (free-text name/group/note, `ml/L` or `g/L`) and
stage dose ranges (`ProductDoses`: propagation, veg, week-indexed
flowering, water; SI micro-steps internally, locale decimals on
screen). Fitting time-warps the grid onto the grow's actual timeline at
week granularity and freezes the result into `feed_plan` +
`feed_plan_day` — the overview renders from those plan days alone, so
a finished grow keeps its plan even if the schedule later disappears.
Schedules live in a global library (`/schedules`), outlive grows, and
ignore the grow's medium; deleting one nulls the grows' references and
leaves their frozen plans untouched (integrity in Rust, D129 — no
database FK: migrations run under `foreign_keys=ON` inside refinery's
per-migration transaction, so a rebuild is impossible in place).

The builtin EC feed templates and their fitted EC days were removed by
migration V19 with no EC→dose conversion (a converted guess would
masquerade as authority); the library ships empty and users enter real
charts. Refits run on assign, on timeline changes and on schedule
edits (the editor refits every grow that uses the schedule on save).

## Localisation (D112, ADR 0003)

The app speaks English and German. Strings live in compile-time
catalogs (`leptos_i18n` 0.6.3): `crates/leaflog-frontend/locales/en.json`
is the key source of truth, `de.json` mirrors it key-for-key in du-form.
The generated i18n module lands in `OUT_DIR`; `build.rs` panics on
EN↔DE key drift, so a missing key never ships. Nothing is fetched at
runtime.

The locale chain: Home Assistant user language first (`GET /api/locale`
carries the `language` field the backend captures from the documented
config endpoint on every reconnect), then the browser locale, then
English. Tags map by prefix (`de*` → de, `en*` → en); anything else
falls through. No picker, no persistence.

The backend has its own small catalog (D113) for the strings it owns:
the environment-alert notification templates and the four standard
error wrapper phrases. `crates/leaflog-backend/src/catalog.rs` holds
an exhaustive `(locale, message)` match — key parity is a build error,
not a runtime check. The alert path follows the bridge's cached
language; the wrappers follow the language the config fetch publishes
process-wide, because a response conversion has no state access.
Interpolated detail text (store errors, entity and category names,
alert kinds) stays English.

### Keying a string (the pattern for the keying batches)

An English literal becomes a key, one catalog entry per locale, and a
`t!()` call. Worked example — the Grows empty state:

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
