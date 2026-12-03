# Grill decisions — 2026-12-03

Outcome of the grilling session over `docs/research/2026-12-03-competitor-gap-analysis.md`. Every spec ticket filed after this date cites this file; where a spec and this file disagree, the spec wins (it was written later and checked against the code).

## Spine

**Evidence-grade records** is the spine of the next releases: digest and causes, retrospective, provenance marks, ratings. Capture-breadth items (jars, packets, equipment facts) queue behind it. Grow = **one run** (a cohort of plants started together under one Light Cycle, with one forecast and one Fitted schedule); GLOSSARY entry lands with the first spec.

## Dead (no ticket, no record beyond this line)

- Cost per gram / expense tracking — hobby, not business.
- Printable report / print stylesheet — never going to print.

## Parked

- Association-rule mining of grower actions for lessons — until a grower has ≥ 10 runs.

## ML stance (classical only, no LLMs, Rust on a Pi-class box, every shown number reproducible)

| Feature | Technique |
|---|---|
| Cause attribution | Least-squares attribution of inside on [outside, lights-on, const]; variance shares, lag by cross-correlation, R² as confidence |
| Sensor health | Stuck-value detection (zero MAD over N samples) + CUSUM change-point on residuals from the rolling mean |
| Forecast prior, learned bands | Conjugate normal updates around the generic defaults; each run narrows them; the grower's override always wins |
| Feed-drift lesson | Theil–Sen slope of (runoff EC − input EC) over the run |
| Light schedule validation | Autocorrelation period detection — later |
| Snapshot mean | Time-weighted 30-minute mean (Kalman only if irregular sampling bites) |
| Photos | Never |

## Specs to file, in build order

### 1. Weekly digest and causes

- Depends on: the Reference-reading lane (outside sensor binding) and backlog `2215b3b4` (week scoring).
- One engine, two faces: a collapsed **week card** on the Story page grouping its seven day cards, and a **weekly HA persistent notification** per active run (archived runs skipped) that deep-links to that week card.
- Content per role (temperature, humidity; VPD inherits the dominant of the two): the week's verdict chip (Good/Mixed/Poor + in-band %) and its **cause** as a chip with one data row ("Outside 82 % of the hot hours"). No sentences.
- Causes (six): **Weather**, **Lights**, **Night transpiration**, **Ventilation** (residual), **Sensor** (dead or implausible), **No reference** (no outside sensor bound — weather is never claimed then; the model drops to two regressors).
- Attribution: least-squares shares per week; low R² → Ventilation/Unknown. Fixed thresholds are gone.
- Levers: each cause names the lever that works and the one that will not, two short lines keyed by code, localised EN/DE (weather heat → shade or cool the intake, not circulation; weather humidity → dehumidify, not exhaust; lights heat → dim/raise/ventilate; night transpiration → dehumidify at night or raise night temperature; ventilation → exhaust and circulation). The notification carries them too (≤ 4 lines).
- Timing: the run's week boundary (every 7th Day count at lights-on time). A week with no scored data still notifies with cause Sensor.
- Sensor health: stuck-value + CUSUM ship with it.
- API: `GET /api/grows/{id}/weeks`; weekly job in the existing maintenance task.
- Tickets: core attribution + sensor health (tests first), backend job + endpoint + notification, frontend week card, e2e.

### 2. Retrospective and Last time

- Depends on spec 1 (same cause engine) and `2215b3b4`.
- Appears inside the Grow summary card once the run has a Harvest entry; read-only when the run is archived.
- Two columns, **Do** and **Don't again**, ≤ 5 lines each, ranked by weeks; each line = lever chip or observation + cause + count, deep-linking to its weeks.
- Sources: the lever that works per recurring cause (Do); the lever that will not help per recurring cause (Don't); recurring negative observations from the grower's own entries, named with the count, action never invented (Don't); **forecast error** — harvest versus the likely window, phrased as the lesson for the prior (feeds spec 6); **feed drift** — Theil–Sen slope of runoff−input EC over the run, with the lever "reduce feed / check runoff" keyed by code.
- Recurring = shows in ≥ 2 weeks AND ≥ 20 % of the run's scored weeks.
- **Last time**: a new run with the same strain label shows the **merged** retrospectives of all previous runs with that label (lines merged by key, counts summed, runs cited), read-only, hideable per run.

### 3. Snapshot-from-mean and provenance marks

- Snapshots capture the time-weighted mean over a fixed 30-minute window, independent of the open chart; the instantaneous reading is never stored as a snapshot again.
- `sensor_snapshot` gains `source` (live | mean) and `window_minutes`; migration claimed at filing time (after `2215b3b4`'s V12).
- No recorder data for the window → fall back to the latest live reading, stored as `live`.
- Charts: live = raw line faint; rolling average = bold mean line; snapshot = points on the mean line; snapshot-only stretches = dashed mean with points; gap = dashed break with "No data 02:10–05:40". Alerts and live tiles keep the live reading with today's hysteresis and dead-binding rule.
- Ships as the chart lane's immediate follow-up, not folded into it.

### 4. Jars and the shelf

- Dry weight stays a field on the Harvest entry; jars are optional containers with a weight.
- Jar = label (free text), strain label inherited from the run, weigh-in, date in, emptied on; hangs off the run with an optional link to a Harvest entry (the plant); burp checks are ordinary Dry/Cure entries linked to the jar (optional RH).
- "Jar it" control on the Harvest entry and on the yield summary; jars appear on the timeline.
- History: **On the shelf** = unemptied jars per strain label (count and grams); archiving or starting the next run leaves jars untouched.

### 5. Harvest ratings

- Aroma, effect, bag appeal at 1–5 on the Harvest entry, editable any time.
- Polarity for the learned bands: ≥ 4 positive, ≤ 2 negative — extends `2215b3b4`'s signal table.

### 6. Own-history forecast prior

- Conjugate normal update per strain label: generic prior (e.g. flip→harvest 63 ± 14 days), each harvested run tightens the posterior; the likely window is the credible interval, shown with "from your last N runs".
- The grower's manual window override always wins for that run.
- Fed by spec 2's forecast-error lesson.

### 7. Seed packets and clone-of

- Packet = strain label (the grower's own word), count, date acquired, optional free-text breeder. No phenotypes, no family trees.
- "Start plant from packet" decrements the count; the plant inherits the label and may override it.
- Clone = a new plant with a "clone of" link on its header.

### 8. Autoflower flag

- Per plant. Phase day counts from that plant's own start date; its phase comes from its own picks; the flip step is hidden for it.
- The run's forecast, Fitted schedule and Light Cycle carry on untouched; the run's day/night strip still applies (it is the room's light).

### 9. Equipment facts

- Per run, no coaching: tent L×W×H, exhaust m³/h, substrate brand.
- Plant-count guide while typing the tent size: plants ≈ floor(L/spacing) × floor(W/spacing), spacing per pot volume — 3 L 20 cm, 5 L 25 cm, 7 L 28 cm, 11 L 33 cm, 15 L 40 cm; shown as a one-line table of counts, no prose.

### 10. Time-lapse export

- WebCodecs only (Chrome/Firefox; Safari gets nothing for now), fixed 720p, 2 photos/s, the strip's order, no watermark, no controls; a local file download.

### 11. Outdoor runs

- A run marked Outdoor derives Day/Night from a bound sun entity with **dawn and dusk ramps of an hour each** as a third band on charts; temperature and humidity come from a bound HA weather entity as the reference reading.
- No weather coaching, no rain/wind alerts. Risks: twilight semantics, seasonal forecast drift.
