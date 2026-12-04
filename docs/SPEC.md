# GOAL: Leaflog – a cannabis grow diary that lives inside Home Assistant

## 1. Mission
Build **Leaflog**, a self-hosted grow diary packaged as a **Home Assistant app (formerly "add-on")** that appears as its own **sidebar tab** via ingress. Backend and frontend are both **Rust**. It must look polished enough to feel native to HA.

"Done" means a user can:
1. Install Leaflog from a local app repository (amd64 + aarch64) and open it from the HA sidebar.
2. On first start, run a short onboarding wizard: bind HA sensors, create a grow (its strain label and photoperiod inline), add plants (§4.12).
3. Create a grow — substrate, strain label, photoperiod — and see predicted dates for every phase.
4. Log actions and photos, with HA sensor data attached automatically.
5. See live "in range / out of range" feedback and **phase- and substrate-aware recommendations** for pH, EC/TDS, temperature, humidity, VPD and lamp height.
6. Follow a feeding schedule that is stretched or shrunk to that plant's real timeline.
7. Record the harvest (wet/dry/trimmed weight per plant) and later see how each grow actually went against its forecast.
8. Look back across grows: yield by strain label and substrate, forecast accuracy, per-plant timelines, and a one-tap "start next run".
All checks in §13 must pass, with evidence.

## 2. Non-negotiables
- **Rust only** for app code. No Node runtime in the final image. Build-time CSS tooling is fine.
- **Local-first.** No telemetry and no cloud calls at runtime. Data imports are user-triggered only.
- **Ingress-correct** (the app is served under `/api/hassio_ingress/<token>/`):
  - Relative URLs everywhere. Never `/static/...` or a redirect to `/login`.
  - Read the `X-Ingress-Path` header. Inject it into `index.html` at runtime (`<base href>` plus a JS global) so the router base is set at runtime. Never bake a base path into the build. Build with a relative public URL.
  - Accept connections only from `172.30.32.2`. No login screen, because HA has already authenticated the user.
  - Large photo uploads must work: look at the `ingress_stream` option, and set an explicit Axum `DefaultBodyLimit` (the default is 2 MB).
- `panel_admin: true` by default. Grow data is private.
- **HA token hygiene.** The Supervisor token is administrator-level.
  - Never send it to the browser, never log it, and use read-only calls by default.
  - Any `call_service` (e.g. dimming a light) is gated behind an explicit opt-in setting.
- **Privacy.** No sharing, social features or public URLs. Strip EXIF/GPS from uploaded photos.
- Follow Home Assistant’s unit system for measurement display and entry. Show one unit only. Use metric (including °C) if no HA preference is known. Keep storage and calculations in canonical metric units. Keep feed schedule rates in source units (ml/L or g/L). Respect the display locale independently.
- **Timezone-aware.** Store UTC internally. The canonical timezone for display and grow-day numbering is Home Assistant's (read from the documented `GET /api/config`; manual override in settings), so day numbers match the grower's wall clock even when the panel is opened remotely. Grow-day numbers count **local calendar days** (DST-safe), never UTC day flips. Quiet hours and `.ics` phase milestones (all-day events) follow the same timezone.

## 3. Architecture (record decisions in `docs/ARCHITECTURE.md`)
- **Backend:** Axum + Tokio + SQLite (sqlx or rusqlite) in `/data`, with versioned migrations.
- **Migrations are first-class tooling, not a hand-maintained list.** Files in `crates/leaflog-backend/migrations/` are discovered automatically (adding a file is the whole workflow); each applies in its own transaction; the applied history is checksum-verified against the embedded set, and a divergent or out-of-order history refuses to start. The backend binary gains a `migrate` subcommand (apply, status) for standalone runs while boot-time apply stays the normal path, and `just migrate new <name>` / `just migrate status` (plus a dev-only `redo`) wrap it for development. Use a maintained runner crate (`rusqlite_migration` is the leading candidate given rusqlite); log the pick in `docs/DECISIONS.md`. No external CLI in the app image.
- **Shared crate** (`leaflog-core`): domain types plus the pure-Rust engines (forecast, feed-fit, VPD, lamp-height, recommendations). It's unit-testable and used by both backend and frontend.
- **Frontend: Leptos, CSR mode, built with Trunk** (WASM SPA served by Axum). Use the latest stable 0.8.x. Re-evaluate 0.9 when it goes final (0.9.0-rc1 was released 2026-10-31). Do not use SSR/hydration: the ingress path is dynamic, and plain CSR plus a runtime-injected base is the least fragile setup.
  - **M1 spike (time-box it):** prove that the router base can be set at runtime from the injected ingress path, that all asset URLs are relative, and that deep links and refresh work under an arbitrary prefix.
  - Only if the spike fails, write a one-page ADR with evidence and evaluate **Dioxus** (its `base_path` is documented as a build-time setting, so check for a runtime workaround). Do not switch frameworks for any other reason.
- **HA link (backend only):**
  - `homeassistant_api: true`. Use `SUPERVISOR_TOKEN` as a Bearer token.
  - REST at `http://supervisor/core/api/`, WebSocket at `ws://supervisor/core/websocket`.
  - Use `subscribe_entities` (filtered) for live state, `GET /api/states` for entity pickers, and the **documented** REST history endpoint (`/api/history/period/...` with `filter_entity_id`, `minimal_response`) for charts.
  - Don't depend on undocumented WebSocket commands. If you must, isolate them behind a trait with a fallback.
  - Reconnect with backoff and heartbeat. The diary must work fully with HA unreachable.
- **Browser ↔ backend:** JSON REST plus one WebSocket/SSE channel for compact live updates. The browser never talks to HA directly.
- Charts are rendered from Rust as SVG. Pick a crate (or hand-roll) and justify it in an ADR.
- Whole-grow JSON export/import, plus CSV for logs and sensor history. Measurement exports use canonical metric units, regardless of HA settings.

## 4. Features

### 4.1 Equipment catalogue and grow spaces (removed, D075)
> **Removed in the feature strip (D075):** the equipment catalogue
> (lights, tents, fans, sensor items and the bundled presets), grow
> spaces and the space–equipment link are gone. V16 dropped their
> tables and the grow's space link with them; no bundled equipment
> data ships either.
>
> Sensors enter the app only as per-grow **Bindings**: a grow binds
> sensor roles (temperature, humidity, CO₂, soil moisture, light,
> reservoir pH/EC) directly to Home Assistant entities (§4.9). Live
> tiles, charts, auto-log and the light staircase read bindings alone —
> they never depended on equipment rows. The lamp advisor takes its
> fixture facts (real wall watts, dimmable) from the grow's Advanced
> Settings (§4.7), and the phase coach names generic gear as advice
> only (§4.10).
>
> **Entity drift survives the strip:** HA entity IDs change (renames,
> re-added devices). A binding whose entity is unavailable marks its
> tile with a warning mark whose accessible name is the "no data"
> state and doubles as the **rebind** affordance, instead of silently
> reading stale or missing data. Alerts that depend on a dead binding
> degrade to an explicit "no data" state — never "in range" (§4.9).

### 4.2 Action log
- Quick add (D167): **Water, Feed, Photo, Note** sit on a one-tap bar — in the grow header on desktop, as a bottom dock on phones — and open the entry form pre-filled with the values logged last time (volume, pH/EC, recipe, plants); the second tap is **Log it**. **More…** opens the chip dialog for the rest: Lights on/off or schedule change, Trim/defoliate, Train (LST/top), Transplant, Flip to 12/12, Pest/IPM, Env change, Light height/dimmer change, Measurement, Trichome check, Harvest, Dry/Cure check, Set phase (D148).
- Feed carries volume, input pH/EC/TDS, runoff pH/EC/TDS and the recipe. The This-week card of the fitted schedule numbers its doses in **mix order** (the sequence products go into the can) and **Log this feed** opens the Feed form with that numbered list as the recipe (D168). Mix order is the schedule editor's row order; rows move up and down there.
- Each entry has: timestamp, plant(s), auto-filled phase and day number, structured fields, free text, appearance tags and photos. The timeline shows every structured field its type carries (D177). That is the can's volume and input/runoff pH/EC, plus the recipe on a feed; canopy height and dim % on a light change; plant height on a measurement; cloudy/amber % on a trichome check; the wet weight on a harvest.
- The appearance vocabulary ships fourteen canonical traits in five groups (overall health, colour, light stress, nutrient & water, growth shape). Taco and canoe merged into one "canoeing" entry; praying is marked as usually a good sign. Each trait carries a display label and a one-line meaning; free-form tags stay allowed and render as typed.
- **Phase picks are events** (D073, D148): setting the phase — a quick-add chip since D148 — records the transition itself — Flowering writes the flip, Drying the harvest, other boundaries a Phase-change entry — optionally backdated, and the forecast, bands, coach and lamp advice re-anchor from it. Photoperiod veg has no default length: without a flip or planned veg weeks the forecast stays open-ended.
- **Auto-capture from HA:** snapshot bound sensors (temp, RH, VPD, soil moisture, CO₂, reservoir pH/EC/TDS, light state/dim level) into each entry.
- **Auto-log from HA:** lights on/off transitions and bound-sensor excursions become log events, with opt-out.
- **Snapshot retention:** auto-captured snapshots and auto-logged excursions would otherwise accumulate forever. A settings-configurable retention job (default 24 months) prunes old `sensor_snapshot` rows down to at most one per hour, always keeping the first and last row of each day and every excursion-linked row; it runs at startup and weekly. A database-size indicator sits beside the §4.3 photo-storage warning. Charts needing longer history read HA's history API on demand, so pruning costs no visible data.
- Timeline with filters, and a 2-tap mobile entry flow (bar tap, Log it — D167).
- Reminders (water/feed due, lamp height check, burp jars) show as UI badges, with an optional HA notification/event on opt-in.
- Some actions move the forecast: Flip, Transplant, Trichome check, Harvest.

### 4.3 Photo log
- Capture or upload from phone or desktop. Store originals in `/data/photos` and generate WebP thumbnails.
- Limits (D169): the longest edge may be 9504 px — a 61 MP camera (9504×6336) fits, only 100 MP+ phone modes exceed it, and those files already exceed the 25 MiB upload cap. The decoder enforces the limit; an oversized upload is rejected with a 400 naming the measured size and the limit.
- Strip EXIF/GPS. Keep the capture timestamp as metadata.
- Link each photo to grow, plant, phase, grow day, log entry and tags.
- Views: gallery by plant/day, **side-by-side compare** (two dates, slider), a "same plant every N days" strip, and a **time-lapse player** (client-side slideshow with a day-number overlay).
- Optional: pull a still from a bound HA `camera.*` entity on a schedule or on demand (opt-in).
- Put thumbnails in `backup_exclude`, and regenerate them on demand. Warn when photo storage exceeds a configurable size.

### 4.4 Strain database (removed, D075)
> **Removed in the feature strip (D075):** the strain catalogue — its
> CRUD routes, the bundled dataset and its licence paperwork, the
> clone-as-phenotype flow — and the yield write-back are gone. V17
> dropped the `strain` table after migrating each linked grow's name
> and photoperiod onto the grow itself; the backfill only fills what
> the grower has not already set, so an upgrade never rewrites user
> edits (D079). The third-party licence burden of the bundled records
> went with the table.
>
> What the catalogue supplied now lives on the grow:
> - A free-text **Strain label** names the cultivar in the diary and
>   groups yield history (§4.15). It is never a recommendation input.
> - The **Photoperiod/Autoflower** toggle sources the forecast and the
>   phase picker (§4.5, §4.2).
> - **Heat, cold and light tolerances** (`sensitive` / `average` /
>   `tolerant`, default `average`) shift the alert thresholds and the
>   lamp-height caution (§4.9, §4.7).
>
> All of these sit in the grow form's Advanced Settings section.

### 4.5 Phase forecast
- Phases: germination → seedling → veg → (flip) → flower → harvest → dry → cure.
- Inputs: start date, the grow's photoperiod toggle (§4.4), planned veg weeks (photoperiod) or auto age, overrides.
- Output per phase: start/end plus **earliest / likely / latest** window.
- Seed defaults (editable, sourced): germination 3–10 days, seedling 2–3 weeks, veg 3–8+ weeks (grower-chosen), flower 8–11 weeks (indica-leaning ~8–9, sativa-leaning at the top of the range or beyond). Stretch weeks 1–3 add about 50–100% height. Dry ~7–14 days (until stem snap), cure ≥14 days (ideally ~30). Autos start flowering ~3–5 weeks from seed and finish ~9–11 weeks from seed (some up to 13); the grow's toggle alone selects that window.
- Re-forecast from reality: logged events replace predictions. A "trichome check" entry nudges the harvest window. Phase picks (§4.2) record the boundary itself and pin it; a photoperiod veg without a flip or plan projects no flower window at all.
- Gantt timeline with a "today" marker. Export phase dates to an `.ics` file or an HA calendar.

### 4.6 Feeding schedule stretch/shrink
- A feed template is week- or fraction-of-phase rows: EC target, pH range, nutrient doses (user-defined products and ml/L), watering frequency, notes. Ship generic soil, coco and hydro templates and an importer. Don't ship copyrighted brand charts.
- **Fit-to-timeline:** a piecewise time-warp per phase.
  - Map each template phase (seedling, early/late veg, early/mid/late flower, ripen, flush) onto the plant's actual planned phase length, and interpolate values linearly.
  - Never scale the whole template uniformly. Flower length is genetics-bound and veg length is the grower's choice.
  - Clamps: never drop ripen/flush; max EC step per feed is configurable.
  - Show a before/after chart and a diff table, with per-day pin/override.
  - Re-fit automatically when the forecast moves.
- **Mix order (D168):** the chart's row order is the sequence products go into the can — it matters for some nutrients. Rows move up and down in the editor; the order persists as the row position, flows into the fitted plan, numbers the This-week card and prefixes the recipe of a logged feed.
- Store EC canonically in µS/cm. See §5.3 for TDS scale handling.

### 4.7 Lamp height & intensity advisor
Inputs: the grow's lamp facts (real wall watts, dimmable — Advanced Settings, §4.4), stage, current dim %, canopy temperature (HA), the grow's light tolerance, and optional measured PPFD.
Output: **recommended height range, dim %, target PPFD, DLI** (PPFD × hours × 0.0036), a confidence level, and a plain-English "why".
- Method: the wattage-class table in §5.1, with "low confidence". No fixture map exists any more (§4.1); the advisor reads the grow's recorded watts and dimmable flag.
- Rules (editable data):
  - Dimming ~50% lets the lamp hang roughly 30% closer.
  - Raise the lamp or dim if canopy temp is too high (see §5.1).
  - During the stretch, raise 2–4 inches as plants grow.
  - Never recommend below the fixture's minimum distance (default floor 10–12 in for dimmable LEDs).
  - On "bleaching / taco / crispy" tags, suggest +2–4 in or dim to 70–80%, then re-check after about a week.
- Prefer "set distance by stage, then fine-tune with the dimmer".
- The advising fixture is the grow's recorded wall wattage; when it is unset a 330 W-class default applies (D044), so advice never blocks on a form field.
- Always show the units (D137 removed the "starting points" explainer sentence; the advice line stands alone).
- If a dimmer entity is bound **and** service calls are opted in, offer a one-tap "apply" with confirmation. Otherwise advise only.

### 4.8 Substrate-aware recommendations
Substrates: soil, coco, hydro (DWC/RDWC), plus user-defined (e.g. peat soilless, living soil). A grow's substrate modifies: pH target, EC/TDS band, watering/fertigation cadence, runoff checks, flush length, reminder text and coach tips. See §5.3 for the seed table. The coach must say *why*, e.g. "In coco, keep media wet and run 10–20% runoff to stop salt build-up".

### 4.9 Environment recommendations (pH, EC, TDS, humidity, temperature, VPD)
- Compute **VPD** from HA air temp + RH with a configurable **leaf-temperature offset** (default −2 °C / −3.6 °F; offer an IR-thermometer log entry to calibrate).
- Show a live VPD gauge and the target band for the current phase.
- Compute the **RH window** that would put VPD in band at the current temperature, rather than showing a fixed RH number only.
- Lights-on and lights-off targets exist per phase: the §5.2 table is the lights-on side, and the lights-off ranges (cooler temperature, lower VPD, ambient CO₂ with enrichment off) ship as sourced presets in the shared crate. Which range applies follows one precedence. The bound light entity's real on/off history wins wherever it has readings. The grow's Light Cycle (§5.1) fills the gaps and the whole window when nothing is bound. With neither source the band stays one lights-on range. The phase coach resolves the same precedence at call time, so its VPD guidance matches the room it is in. Under the grow's unavailable-counts-as-off stance (D159, §4.1) a dead bound light counts as a reading — lights-off — at every step of that precedence. The grow's Light Cycle editor previews each phase's planned day under its hours field as the lights-on staircase over the Day/Night strip (D201).
- Alerts with hysteresis, quiet hours and thresholds shifted by the grow's heat/cold tolerances (Advanced Settings, §4.4; unset reads as `average`). Examples: "Late flower, 83 °F, this grow's heat tolerance is sensitive: raise lamp or dim", "RH 62% in week 7: mould risk". An alert whose sensor binding is unavailable shows **"no data"**, never "in range".
- Env excursions can go out of band: under the §4.2 opt-in, temperature/RH/VPD and mould-risk alerts may also raise an HA notification — rate-limited (default: at most one per alert type per hour) and always inside quiet hours.
- Watering/feeding entries compare input vs runoff pH/EC and flag drift (§5.3).

### 4.10 Phase coach (suggested equipment setup)
A rules card per phase that lists targets, live status, and recommended equipment. With no inventory to match (the catalogue is gone, §4.1), the advice names generic gear — a 6 in inline fan, a humidifier, a dehumidifier — for the grower to apply or acquire. Presets are stored as editable data, each with a short "why" and a source note.
- Shipped (D195): the shared crate answers each tip as a code plus the numbers it interpolates (VPD range, lamp height, drying range); the English and German sentences live in the Locale catalogs under that code and the grow overview renders them there. The tip texts did not change.

### 4.11 Dashboard
Per grow: phase and day count, next milestone, today's feed target, lamp-height card, live sensor tiles, latest photo, last N log entries, and line charts (temp, RH, VPD, soil moisture, pH/EC/TDS) with log events overlaid as markers.
- Shipped (grow overview): the environment tiles span one full-width strip; SVG line charts for temp, RH, derived VPD, CO₂ and soil moisture (light as a staircase; pH/EC as event scatter with the runoff overlay) render from Rust over a merged HA-history + snapshot series, each with a rolling Day/Week/Month window and the recommended band as a shaded corridor; unbound roles show an explicit no-data state and HA outages degrade to snapshot-only. The soil-moisture band is a sourced preset (settings-editable, reset-to-default). Every chart shows the Day/Night strip along its time axis, a smoothed main line with the raw line underneath, and the Reference reading when one is bound; nothing in the UI explains this (D196–D198). The app lands on the Grows page (D202): every grow's card — status, strain, photoperiod, substrate, started date, the §4.15 run chart and sparklines on a running grow's card (the Day mean with the Reference reading and a 3 px Day/Night strip per charted role, D199) — the history band and aggregates beneath; fresh installs keep the §4.12 wizard.

### 4.12 Onboarding wizard
- A slick first-run flow for a fresh install: when there are no grows and no prior dismissal, the app opens a mobile-friendly wizard that ends with a first grow running. Every step can be skipped, and the empty-state "set up" card restarts it.
- Steps, in order:
  1. **Bind sensors** — pick a Home Assistant entity per sensor role (temperature + humidity at minimum; picker per §4.1's bindings). Deferred when HA is unreachable. The picks are held locally and applied to the grow the last step creates; skipping the step writes nothing.
  2. **Plants** — name the grow and enter its strain label and photoperiod inline (no catalogue, §4.4), then name and count the plants. Finishing creates the grow with its plants (germination defaults to today, editable), applies the sensor picks, and lands on its dashboard.
- The wizard gates nothing: every screen stays reachable, and dismissing it leaves the normal empty dashboard.

### 4.13 Seedbank (removed, D075)
> **Removed in the feature strip (D075):** the seed bank — the batch
> log, the germination-test log, the plant-start decrement and the
> grow's batch link — is gone; V15 dropped its tables. Nothing replaces
> it: owned-seed tracking and the §5.4 viability windows left with it.
> The `/data` backup taken before upgrading is the record — the drop is
> unrecoverable.

### 4.14 Harvest, dry & cure
- The Harvest action gains structured fields: wet weight, dry weight and trimmed weight — per plant, all optional, grams internally, displayed per HA units (g/oz). Logging it completes the forecast and freezes the actual timeline.
- A **yield summary** on the finished grow: totals, per-plant breakdown and the wet→dry ratio.
- Dry and cure stay action-log-driven (the Dry/Cure check chips) with the §4.2 reminders (burp jars); dry-room conditions come from the auto-captured sensors bound to the grow. No jar inventory in v1.
- Weights feed the §4.15 analytics. The former write-back to user-owned strains has no destination and is gone (§4.4).

### 4.15 Cross-grow history & analytics
- A **History** section over all grows: predicted-vs-actual phase accuracy (per grow and in aggregate), yield by strain label (unlabelled grows group together), substrate and feed template, input-vs-runoff pH/EC drift over time, and alert frequency over time. Since D202 it is not a section of its own: the Grows page (German: Verlauf) is the landing and carries the summary band, each grow's accuracy on its card, and the aggregates; the nav reads Grows · Schedules · Settings.
- **Per-plant views**: timeline, photos, actions and final yield for one plant within a grow.
- **Start next run**: one tap creates a new grow copying the strain label and photoperiod, the tolerances and lamp facts, and the substrate and feed template from an existing grow.
- Each grow's card carries its **run chart** (D200): the whole run from the start date to now (capped at a year), as the Day/Night strip, the smoothed main line and the Reference reading of one charted Role at a time — temperature, humidity, VPD, CO₂, soil moisture — picked by a chip, mounted when the card scrolls into view, and absent when nothing is bound.
- Everything here is computed read-only from existing tables; no new capture flows.

## 5. Grow Science Pack (seed data, editable, each row carries a source label)
**Rule:** the sources below disagree in places. Store ranges, never single magic numbers. Show "sources vary" where they do. Every preset is user-editable, with a "reset to default" button. Re-check each number against at least two sources before committing it. If you can't, mark it `unverified`. (User-editability applies to the numeric grow-science presets — the feed and substrate presets are the only bundled data left (D079). On app upgrade, user-edited presets keep the user's values; "reset to default" pulls the newly shipped defaults.)

### 5.1 Light & heat
| Stage | Generic LED height | Target PPFD |
|---|---|---|
| Seedling | 24–30 in (lower with a dimmer at 30–40%) | 200–300 |
| Veg | 18–24 in | 400–600 |
| Early flower | 16–20 in | 600–800 |
| Mature flower | 12–18 in | 800–1000 (some sources lower) |

Wattage class at full power (starting point):
| Real watts | Seedling | Veg | Early flower | Late flower |
|---|---|---|---|---|
| ~220 W | 24 in | 18–20 | 14–16 | 12–14 |
| ~330 W | 28–30 | 20–24 | 16–18 | 14–16 |
| ~420 W | 32–36 | 24–28 | 18–22 | 16–20 |
| ~750 W+ | 30–36 | 24–30 | 20–26 | 18–24 |

- Photoperiod: 18/6 veg, 12/12 flower. Autos: long schedule (commonly 18–20 h).
- Canopy temp above 85 °F → raise lamp ~2 in or dim to ~80%.
- Fixture height charts from different vendors differ by tent size and fixture design. Treat them as priors, not truth.

### 5.2 Temperature, humidity, VPD
| Phase | Lights-on temp | VPD (kPa) | Notes |
|---|---|---|---|
| Seedling/clone | ~70–80 °F | 0.4–0.8 | clones like 60–80% RH, avoid >80% |
| Early veg | 70–85 °F | 0.8–1.0 | mid-to-high RH |
| Late veg | 70–85 °F | 1.0–1.2 | |
| Early flower | 65–80 °F | 0.8–1.1 | keep ≤80 °F if possible |
| Mid flower | 65–80 °F | 1.0–1.4 | |
| Late flower | 65–80 °F | 1.2–1.6 | cooler nights, up to ~10 °F difference, lower RH to protect from mould |
| Dry | 60–68 °F | n/a | dark; RH 50% days 1–2 then ~55% until stems snap |
| Cure | room temp | n/a | jars at 58–62% RH; burp daily week 1, every 2–3 days week 2, weekly weeks 3–4 |

- Cold stress below ~60 °F. Up to ~85 °F is tolerable under strong light with low RH and good airflow. Above ~80 °F in flower can mean airy buds and lost aroma.
- Published VPD charts disagree mainly because of the **leaf-temperature offset** they assume, so expose the offset.
- RH ranges are derived from the VPD band (§4.9). A fixed sanity band is only a fallback.

### 5.3 Substrate, pH, EC/TDS
| | Soil | Coco | Hydro (DWC/RDWC) |
|---|---|---|---|
| Typical pH | 6.2–6.8 | 5.8–6.2 | 5.5–6.0 |
| Watering style | wet–dry cycle (water when top 1–2 in is dry) | keep ~90–100% saturated, fertigate ≥1×/day, 10–20% runoff every time | reservoir management, log pH/EC trend |
| Pre-harvest flush | ~7–10 days | ~5–7 days | ~3–5 days |
| Runoff check | occasional | every feed (compare in vs out) | n/a (reservoir) |

- Some sources give wider pH windows (e.g. coco 5.5–6.5). Let the user pick "tight" or "tolerant" profiles.
- Flushing is a debated practice among growers, so make "ripen/flush" configurable per grow.
- **EC/TDS.** Store EC in µS/cm. TDS (ppm) is *derived* using the user's meter scale: 0.5 (NaCl/"500"), 0.64 ("442"), or 0.7 ("700"). The same solution reads different ppm on different scales, so always label the scale and let the user set a default.
- Seed EC bands from one 500-scale source (ppm → EC):
  - Soil: seedling 100–200, early veg 300–500, late veg 600–900, early flower 800–1100, peak flower 1000–1400, late flower 700–1000, flush 0–50.
  - Coco: 250–350, 500–700, 800–1100, 1000–1300, 1200–1600, 900–1100, 0–50.
  - Hydro: 200–300, 400–600, 700–1000, 900–1200, 1100–1500, 800–1000, 0–50.
- **These are contested.** Another source gives only ~600–800 ppm for soil flowering, and growers commonly say published feed charts run high. Default the active preset to the **lower half** of each band. Make explicit that these are starting points and that product-label dosing for the user's own nutrients is what counts.
- Runoff-vs-input guidance (editable): runoff a few hundred ppm above input is normal in coco. If runoff is far above input (e.g. ≥1000 ppm), suggest a flush. Runoff below input suggests the plant is feeding hard.

### 5.4 Seed viability (removed, D075)
> **Removed with the seed bank (§4.13):** the bundled viability
> windows and the germination-test reminder are gone; nothing replaces
> them. The rule above still governs the presets that remain
> (§5.1–§5.3).

## 6. UX / visual design
- Dark and light themes following `prefers-color-scheme`, with a manual override. Optional best-effort match to the HA theme.
- Calm botanical palette, cards, generous spacing, rounded corners, subtle motion, good empty states and skeletons. Phase accents (seedling green → flower purple/amber → cure warm brown).
- Phone-first for logging, wide layout for charts, timeline and photo compare. Large touch targets.
- WCAG AA, keyboard navigation, no colour-only signals.
- **Localisation: English and German.** Language follows the browser, with a manual override in settings. Externalise every UI string through `leptos_i18n` 0.6 (the line that targets Leptos 0.8, needing ≥ 0.8.15; re-check on the 0.9 upgrade), with locale-aware number and date formatting — German renders decimal commas. App-store metadata translations (§7) ship both languages too. CI fails on a key missing in either locale.
- Screenshots in `docs/` (desktop + mobile, light + dark).

## 7. Home Assistant packaging
- Repo: `repository.yaml` plus an app folder with `config.yaml`, `Dockerfile`, `README.md`, `DOCS.md`, `CHANGELOG.md`, `icon.png`, `logo.png`, translations.
- `config.yaml`: `arch: [aarch64, amd64]`, `ingress: true`, `ingress_port: 8099`, `panel_icon: mdi:cannabis`, `panel_title: Leaflog`, `panel_admin: true`, `homeassistant_api: true`, `init: false`, `map` for `data`, no options schema — units, TDS scale and the service-call opt-in are in-app settings, as are entity bindings, alert thresholds and presets — and a multi-arch `image:` name.
- **Backups:** default is `backup: hot`, so checkpoint SQLite via `backup_pre`, or choose `cold`. Exclude thumbnail caches. Prove backup → restore keeps data and photos.
- **Dockerfile:** multi-stage with BuildKit, musl targets for both arches, and a `FROM scratch` final stage: the backend is a static musl binary with the frontend embedded, so there is no base image to pin and no s6 overlay — `config.yaml` keeps the default `init: true` (Docker's init process). The musl build happens inside the container build (document how: per-arch runners, or plain Podman locally), so the Devbox environment doesn't need musl targets.
- GitHub Actions to build and publish a multi-arch image, plus a local-build path.
- Re-check the HA developer docs before each milestone. Naming and behaviour are changing ("add-ons" are now "apps").

## 8. Data model (refined)
`grow` (+ `strain_label`, `photoperiod`, `heat_tolerance`, `cold_tolerance`, `light_tolerance`, `real_watts`, `dimmable`), `plant`, `action_log`, `photo`, `sensor_binding`, `sensor_snapshot`, `substrate_profile`, `feed_template`, `feed_template_row`, `feed_plan_day`, `settings`. ULIDs, UTC timestamps, SI units internally; harvest weights are nullable columns on `plant` (`wet_g`, `dry_g`, `trimmed_g`). `settings` also carries: language and display-timezone overrides, and the snapshot-retention window; onboarding dismissal is a `settings` flag. A binding links one grow's sensor role to one HA entity — no equipment table stands behind it (§4.1). The catalogue-era tables (`strain`, `seed_batch`, `germination_log`, `grow_space`, `grow_space_equipment`, `equipment_item`) and the superseded drafts (`fixture_ppfd_map`, `phase_plan`, `phase_event_actual`, `preset_*`, `alert_rule`, `log_attachment`) never shipped or were dropped by V15–V17 (D075); migration history stays append-only.

## 9. Compliance (built-in, informational)
The owner is in Germany. Private home cultivation is limited to **3 plants per adult** and must be **secured against access by third parties, especially minors**. Passing harvested cannabis to third parties is not allowed.
- Configurable per-jurisdiction plant-count warning (default off outside DE) with a disclaimer that this is informational and not legal advice.
- A "secured against third-party access" checklist reminder per grow.
- No sharing features. Verify any other statutory limits (e.g. possession amounts) from the current statute text before encoding them.

## 10. Code quality: mandatory lint policy
Every crate root (`lib.rs`/`main.rs` of `leaflog-core`, backend, frontend, mock-HA, xtask) starts with its `//!` crate doc, then this block **verbatim**:

```rust
#![warn(clippy::nursery)]
#![deny(
    unused,
    nonstandard_style,
    future_incompatible,
    missing_copy_implementations,
    missing_debug_implementations,
    missing_docs,
    clippy::cargo,
    clippy::complexity,
    clippy::correctness,
    clippy::perf,
    clippy::style,
    clippy::suspicious,
    clippy::pedantic,
    non_fmt_panics
)]
#![allow(clippy::multiple_crate_versions)]
```

Rules for living with it:
- **Never weaken the crate-level block.** If macro-generated code trips a lint (Leptos `#[component]` and prop structs, serde/sqlx derives, `#[derive(Store)]`), apply a narrowly scoped `#[allow(...)]` on that item or module, with a one-line reason comment. Log every exception in `docs/DECISIONS.md`.
- Expected friction points to handle properly, not suppress: `missing_docs` (document every public item, including components and props); `missing_debug_implementations` / `missing_copy_implementations` (derive `Debug`, and `Copy` where it's valid); `clippy::pedantic` items such as `must_use_candidate`, `missing_errors_doc`, `missing_panics_doc`, `module_name_repetitions`, `needless_pass_by_value` (Leptos components take owned props, so expect this one).
- `clippy::cargo` requires complete package metadata in every `Cargo.toml` (`description`, `license`, `repository`, `readme`, `keywords`, `categories`). Set them and inherit through `[workspace.package]` where possible.
- CI runs `cargo clippy --workspace --all-targets -- -D warnings` for the native target **and** for `wasm32-unknown-unknown` on the frontend crate, plus `cargo fmt --check`. Dependency hygiene is part of the same gate: `cargo deny` (config in `deny.toml`) fails the build on RustSec advisories and on licences outside the allowlist.
- Lint cleanliness is checked at every milestone commit, not just at the end.

## 11. Dev environment (Devbox)
- Use **Jetify Devbox** (Nix-based) for the toolchain. Commit `devbox.json`, `devbox.lock` and `rust-toolchain.toml` (pin stable ≥ 1.88; current Leptos 0.8 crates need it, and 0.9 moves to edition 2024).
- Follow Devbox's Rust pattern: `rustup` as a Devbox package, with the toolchain selected in `init_hook`. Draft:
  ```json
  {
    "packages": ["rustup@latest", "just@latest", "trunk@latest", "binaryen@latest", "sqlite@latest", "pkg-config@latest", "libiconv@latest"],
    "shell": {
      "init_hook": [
        "rustup show",
        "rustup target add wasm32-unknown-unknown",
        "rustup component add clippy rustfmt"
      ],
      "scripts": { "dev": "just dev", "ci": "just ci" }
    }
  }
  ```
  Verify each package name with `devbox search` and adjust. Let Trunk fetch its matching `wasm-bindgen` where it can, and document the fallback if it can't. Keep Podman on the host and out of Devbox.
- **Host note (Fedora Silverblue):** Nix needs `/nix`, which the immutable root doesn't provide. Do **not** automate this. Document the one-time host setup in `docs/DEV_SETUP.md` with the options and trade-offs (transient root + Nix installer in ostree mode, the Fedora `nix` package, or single-user Nix in a toolbox), then assume `devbox shell` works.
- Use **Podman** for image builds.
- Automation lives in a `justfile` (or an `xtask` crate). No bash-only scripts.
- `just dev` runs the backend against a **mock HA** (an Axum app that speaks the WebSocket protocol and replays fake sensor data) plus `trunk serve`. It also simulates ingress (random path prefix and `X-Ingress-Path`). Document how to test against a real HA.

## 12. Milestones (commit at each, lint-clean)
- M1 — skeleton + packaging + ingress "hello" tab + Leptos runtime-base spike
- M2 — DB, equipment, strains
- M3 — action log + photo log
- M4 — HA live data + history
- M5 — forecast + timeline
- M6 — feed fit + substrate profiles
- M7 — VPD/env engine, lamp advisor, phase coach, dashboard polish
- M8 — hardening, docs, CI, screenshots
- M9 — catalogue trim, HA sensor items, read-only presets and bundled-data upgrade rules, migration tooling
- M10 — onboarding wizard + seedbank
- M11 — harvest & yield, germination logging, cross-grow history/analytics, per-plant views, start-next-run
- M12 — snapshot retention, entity-drift rebinding, env-alert HA routing, EN+DE localisation
- M13 — feature strip (D075): the grow carries strain label, photoperiod, tolerances and lamp facts (V14); recommendations read the grow; the seed bank (V15), spaces and the equipment catalogue (V16) and the strain catalogue (V17) are removed; onboarding becomes a two-step wizard; docs and release follow

(`cargo deny` joins CI immediately, not gated on M12.)

## 13. Acceptance criteria (show evidence for each)
- [ ] `just ci`: fmt, clippy with the §10 lint block and `-D warnings` (native + wasm), unit and integration tests, WASM build.
- [ ] Lint block present verbatim in every crate root; every `#[allow]` exception is listed in `docs/DECISIONS.md`.
- [ ] Forecast: property tests (phases contiguous and ordered, re-forecast from actuals consistent) plus golden tests for a photoperiod and an autoflower grow.
- [ ] Feed fit: a 9-week flower template fits 8 and 11 weeks with ripen/flush preserved and EC steps within clamps.
- [ ] VPD engine: golden values against a reference table; RH-window solver verified; leaf-offset respected.
- [ ] Lamp advisor: unit tests for dimming, temperature, stretch and floor rules.
- [ ] TDS/EC: round-trip conversion tests for all three scales.
- [ ] Substrate switch changes pH, EC, watering and flush recommendations (tested).
- [ ] Grow fields round-trip: create and update carry the strain label, photoperiod toggle, tolerances, real watts and dimmable flag; unset tolerances read as `average` (tested).
- [ ] Grow-sourced engines: the forecast, feed fit and phase picker read the grow's photoperiod toggle; the grow's tolerances shift the alert thresholds; lamp advice follows the grow's recorded watts, with the 330 W fallback when they are unset (tested).
- [ ] Removal (V15–V17): the seed-bank, grow-space, equipment and strain tables are dropped; the removed routes answer 404 and the removed nav entries are absent; the V17 backfill fills label and photoperiod from the former strain link without overwriting fields the grower already set (tested).
- [ ] Onboarding: on a fresh database the two-step wizard appears — bind sensors → plants, with the strain label and photoperiod inline — and produces a grow with its bindings and plants on the dashboard; skip and resume both behave (tested).
- [ ] Ingress: works under an arbitrary prefix with no absolute-path requests (automated network check). Rejects non-`172.30.32.2` in production mode. Photo upload works through ingress.
- [ ] Starts and works with HA unreachable, and recovers on reconnect.
- [ ] The token never appears in any browser-visible response or log (tested).
- [ ] EXIF/GPS stripped from stored photos (tested).
- [ ] Image builds for amd64 and aarch64 and installs as a local app. Sidebar tab shows the configured icon and title.
- [ ] Backup → restore keeps DB and photos.
- [ ] Screenshots committed. Lighthouse accessibility ≥ 90 on main views.
- [ ] Sensor bindings come only from the HA entity picker (temperature + humidity device classes); with HA unreachable the wizard's bind step defers instead of blocking.
- [ ] Migration tooling: `just migrate new/status` and the `migrate` subcommand work; boot applies pending files and refuses a divergent or out-of-order history (tested).
- [ ] Harvest: wet/dry/trimmed weights per plant round-trip (SI internally, correct display units); yield summary and wet→dry ratio are correct (tested).
- [ ] History: predicted-vs-actual accuracy correct on a golden grow; the yield aggregate groups by the grow's strain label, unlabelled grows together; "start next run" copies the label, photoperiod, tolerances, lamp facts, substrate and feed template (tested).
- [ ] Bundled-data upgrade: first boot seeds the feed and substrate presets into empty tables only; on a simulated upgrade, user-edited presets keep their values and "reset to default" pulls the shipped defaults (tested).
- [ ] Retention: the prune keeps at most one snapshot per hour, the first and last row of each day, and every excursion-linked row inside the window (tested).
- [ ] Entity drift: an unavailable bound entity renders "no data" — never "in range" — and offers rebinding (tested).
- [ ] Timezone: grow-day numbering across a DST boundary matches local calendar days; quiet hours follow local wall-clock (golden test).
- [ ] Localisation: no message key missing from EN or DE (CI gate); German decimal-comma rendering spot-checked.

## 14. Working agreements
- Cite a source for every default number in the preset files. Where sources disagree, store the range and mark it.
- Pick the simplest option when ambiguous, log it in `docs/DECISIONS.md`, and keep going. Ask only about blocking choices.
- Out of scope for v1: multi-user accounts, cloud sync, native mobile app, sharing/selling features, automatic device control by default.
- Research snapshot date for all seed data and framework choices: 2026-11-08.
