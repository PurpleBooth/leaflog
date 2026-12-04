# Leaflog competitor gap analysis — 2026-12-03

## Method, sources, limits

Leaflog's baseline is taken from PRODUCT.md, docs/SPEC.md, GLOSSARY.md, docs/ARCHITECTURE.md and ADR 0002 (observe, never actuate). The field was researched on 2026-12-03 with roughly twenty web searches that returned full page text; every URL in Sources was opened that day. Vendor sites, store listings and repository READMEs are the primary evidence for features and prices (prices as displayed that day; USD on US listings, EUR on German ones). Reddit and forum threads are used only as sentiment evidence and are quoted with URL and date. Anything not checked against a primary page is marked **unverified**; conclusions of mine are marked *(inference)*. Matrix legend: ✓ yes · ◐ partial, limited or paid · — no · ? not verified.

Not verified or not reached: the AC Infinity Controller 69 PRO price (product page showed a pre-order notice without a price [S25]); CRIS "Pro" price [S13]; FloraTrack's monthly price [S14]; GrowTracker.de pricing [S67]; how GrowBuddy's AI processes photos (server-side is implied by "servers in the EU" [S1]); whether Grow with Jane's free tier shows ads (sources conflict, see Per-product notes); Plant Manager's repository URL [S17]; the "Crop Steering System" HACS integration named by HAGR [S37]; Grow.Point for iOS [S48]; VPD Chart "Plus" pricing [S34]. Review evidence is a sample of what store pages and threads surfaced, not a crawl, and skews English/German. Leaflog has no users yet, so there is no Leaflog sentiment to report.

## Feature matrix

### A. Diaries and journals

| | GrowBuddy | Grow with Jane | GrowDiaries | CRIS | FloraTrack | Verdiario | HushGro | Plant Manager | Kultivar | GrowTracker (archived) |
|---|---|---|---|---|---|---|---|---|---|---|
| Platform | iOS, Android | iOS, Android, web | Web; iOS, Android since 2026-09 | iOS, Android | iOS, Android | Web (apps "soon") | Android | PWA, any browser | Android (iOS planned) | Android |
| Price (2026-12-03) | Free 1 plant; $2.99/mo; $8.99/mo | Free 4 plants; Pro $4.99/mo, $35.99/yr | Free, ads | Free + Pro (?) | Free 3 grows; €29.99/yr | Free | Free, no IAP | Free | Free | Free |
| Open source | — | — | — | — | — | ? | — | ✓ GPL-3.0 | ◐ public, no commercial reuse | ✓ Apache-2.0 |
| Account / cloud | none; AI servers | ✓ required | ✓ required | — | ✓ sync | — | — | — | — | — |
| Offline | ✓ | ◐ | — | ✓ | ✓ local-first | ✓ | ✓ | ✓ | ✓ | ✓ |
| Multi-plant | ◐ 1/5/∞ by tier | ✓ (Pro ∞) | ◐ single-strain diaries | ? | ◐ 3 grows free | ✓ | ✓ perpetual, per-plant timers | ✓ mothers + clones | ✓ | ✓ |
| Feeding schedule / calculator | ◐ pH/EC log, care plan | ✓ catalog, mixes, calculators | ✓ brand database | ✓ weekly, scales to volume | ✓ brands; custom paid | ◐ own products + dose | ✓ shelf, recipes, live EC | ✓ mix calculator | ? | ◐ actions |
| Photoperiod tracking | ◐ auto phase detect | ◐ DLI, equipment | ◐ | — | ◐ plan shifts with plant | — | ✓ per plant; outdoor daylight | ◐ stage dates | ◐ veg/flower/dry spaces | — |
| Env logging / sensors | ◐ manual, weather alerts | ◐ manual | ◐ manual | ✓ manual T/RH/VPD/CO₂ | ? | ◐ manual | ◐ manual | ◐ manual | ◐ per space, drift | — |
| Alerts | ✓ reminders | ✓ reminders | ◐ social | ? | ✓ reminders, widgets | — | ✓ reminders | ◐ (weak on iOS) | ✓ stage reminders | — |
| Photos / EXIF | ✓ / ? | ✓ / ? | ✓ / strips (claim) | ✓ / ? | ✓ 1–4/day / strips location | ✓ / ? | ✓ vault / strips | ✓ / reads capture date | ✓ annotated / ? | ✓ / ? |
| Yield · dry/cure | ? | ✓ / ? | ✓ wet→dry / ◐ | ✓ €/g / ? | ? / ◐ plan to cure | ✓ / — | ✓ / ✓ jars, burp reminders | ✓ / ? | ✓ sub-ratings / ✓ dry space | ◐ / — |
| IPM / pests | ◐ AI diagnosis | ◐ notes, AI | ◐ | ? | — | ✓ product + dose | ✓ separate logbook | ✓ IPM events | ◐ | — |
| Reports / statistics | ◐ CSV paid, templates | ✓ charts | ✓ g/watt | ✓ charts | ✓ PDF paid | ✓ charts, cost/g | ✓ radar charts | ✓ 30+ charts | ✓ cross-grow, PDF | ◐ |
| Strain / seed library | — | ✓ database | ✓ catalogue | ? | ◐ plan input | — | ✓ family trees, seed stash | ✓ genetic tree | ✓ ~150 strains | — |
| Cost tracking | — | ◐ basic (secondary) | — | ✓ €/g, depreciation | — | ✓ cost/g | — | ✓ ROI | ✓ €/g | — |
| Sharing / community | — | ✓ core | ✓ core | — | ◐ timelapse video | — | ◐ info cards | — | ◐ PDF | — |
| Export / backup | ◐ CSV paid | — none published (secondary) | — none found | ◐ self-export | ◐ PDF | ✓ JSON + CSV | ✓ encrypted | ✓ encrypted JSON | ◐ | ✓ JSON files |
| i18n | ◐ DE, EN (partial) | ◐ EN listing | ✓ 11 languages | ✓ 8 | ◐ DE, EN | ? | ? | ? | ? | ✓ Transifex |
| AI | ✓ diagnosis + chat | ✓ Jane AI | — | — | — | — | — | ◐ optional pest ID, own key | — | — |
| HA / API | — | — | — | — | — | — | — | — | — | — |

### B. Environment, control and the Home Assistant ecosystem

| | Pulse | AC Infinity | TrolMaster | Mycodo | VPD Chart | HA Plant Monitor | HA grow projects | Verdant |
|---|---|---|---|---|---|---|---|---|
| Platform | hardware + iOS/Android/web | hardware + iOS/Android | hardware + iOS/Android | Raspberry Pi, web | iOS/Android/web | HA core | HA via HACS | web |
| Price | hardware $149/$420; Free, $10, $35 per user/mo | hardware (?); app free | hardware $1,255.90–$2,617.25; app free | free | free; Plus (?) | free | free (OpenGrowBox "Premium available") | Free; $99/yr; $249/yr |
| Open source | — | — | — | ✓ GPL-3.0 | — | ✓ | ✓ | — |
| Account / cloud | ✓ | ✓ (Wi-Fi) | ✓ | local login | ◐ sensor clouds | — | — | ✓ |
| Diary (feeding, photos, notes) | ◐ journal | — | ◐ app "Logbook" | ◐ notes | — | — | ◐ GanjOS stage areas | ✓ notes, photos |
| Photoperiod | ◐ light %, PPFD | ✓ schedules | ✓ | ✓ schedules | — | — | ✓ Grow Conductor | ◐ day/night targets |
| Env logging | ✓ | ✓ | ✓ | ✓ InfluxDB | ✓ 40+ sensors | ✓ MiFlora-type | ✓ | ✓ via CSV/manual |
| Alerts | ✓ (SMS paid) | ✓ | ✓ | ✓ | ✓ (Plus) | ✓ state | ✓ | ? |
| Actuation | — | ✓ 4 ports | ✓ | ✓ PWM/PID | — | — (automations) | ✓ | — never |
| Export / API | ✓ CSV, API by tier | ✓ CSV | ◐ | ✓ REST | ◐ | — | — | ◐/✓ by tier |
| HA integration | ? | ✓ HACS, ~900 installs | — | ◐ MQTT/REST | — | native | native | — |
| AI | — | ? "AI+" | — | — | — | — | roadmap | ✓ credits |

Sources per product — GrowBuddy [S1][S2][S3] · Grow with Jane [S4][S5][S6][S7] · GrowDiaries [S8][S9][S10][S11][S12] · CRIS [S13] · FloraTrack [S14] · Verdiario [S15] · HushGro [S16] · Plant Manager [S17][S18] · Kultivar [S19] · GrowTracker [S20] · Home Grow Assistant (removed 2026-03) [S21] · Pulse [S22][S23][S24] · AC Infinity [S25][S26][S27][S28] · TrolMaster [S29][S30][S31] · Mycodo [S32][S33] · VPD Chart [S34][S35] · HA Plant Monitor [S36] · HA grow projects [S37][S38][S39][S40] · Verdant [S41][S42].

## Per-product notes

- **GrowBuddy** (HANS Brainfood GmbH, DE) — the AI-first competitor. Strengths: no sign-up, local storage with PIN/biometric lock [S2], AI photo diagnosis and a chat that reads the diary [S1][S3]. Weaknesses: one plant on the free tier [S1], half-translated UI [S2], a location prompt users read as forced [S2]. Privacy: data local, but AI features imply server-side photo processing *(inference)*; the site claims EU servers and "100% anonymous" [S1]. Ads on Grow with Jane's free tier: a competitor's comparison says yes [S18]; the official 2023 announcement does not mention ads [S7] and a Reddit user wrote "No ads" in 2025 [S44] — **unverified**.
- **Grow with Jane** (Los Redondos Inc.) — the incumbent: 500K+ Play installs, 4.47K reviews, 3.6★ on Play [S6], 4.1★ on the App Store [S5]. Cloud account, public growlogs, forum, Jane AI; the free tier was cut from 12 to 4 active plants in 2023 [S7]. No export documented (secondary source) [S18]. App Store lists English only [S5].
- **GrowDiaries** (GrowD soft s.r.o.) — the reference database ("over 90,000 grow diaries" [S8]) and community. Strain catalogue with breeder data that its own update calls "not 100%" [S12]. Costs: account plus ads [S10], a 2020 breach exposing 1.4M email/IP records [S43], no export found by users [S51].
- **CRIS** (DE) — the closest positioning twin: "No cloud, no sign-up", 8 languages, cost tracking with depreciation and €/gram, weekly feeding plans scaled to water volume [S13]. Phone-only, closed source, Pro price unverified.
- **FloraTrack** (DE) — a "Grow Plan" that shifts its steps with the plant's pace, brand nutrient calculator, home-screen widgets, time-lapse video export, PDF report [S14]. Account with sync (Frankfurt servers), encrypted local database, photos stored without location; free tier caps at 3 grows and 2 locations; Premium €29.99/yr.
- **Verdiario** — free browser journal, no account, JSON + CSV export, pest and disease treatments with product and dose, cost per gram [S15]. Manual environment entries only.
- **HushGro** (DE, Android) — the most complete offline feature set: photo vault, biometric lock, EXIF cleaner, encrypted backups, genetics library with family trees, seed and pollen stash, per-plant flowering timers, virtual jars with burping reminders, aroma/effect radar charts, separate pest and deficiency logbook [S16]. Tiny reach (262 downloads on the mirror as of 2026-10-15 [S16]).
- **Plant Manager** (Tropical Roots Maui) — GPL-3.0 single-file PWA; mothers and clones, genetic tree, 30+ charts, cost and ROI, encrypted JSON export; optional Google Vision pest ID with the user's own API key [S17][S18]. No sensor or HA story.
- **Kultivar** (ZA) — Flutter, offline-first; multi-space (veg/flower/dry), harvest sub-ratings, per-plant expenses to cost per gram, PDF Grow Report, ~150 built-in strains [S19]. Source public but "not licensed for commercial redistribution"; 2 stars.
- **GrowTracker** (Android) — Apache-2.0, archived; v2 in maintenance mode since 2020 and v3 never shipped [S20]. Evidence that an open-source phone diary without a maintainer dies.
- **Home Grow Assistant** — removed from Play in March 2026 after 14K installs; reviews cite a subscription needed for multiple plants and a fixed strain list [S21].
- **Pulse** — hardware ($149 One, $420 Pro [S22]) plus cloud tiers ($10 and $35 per user/month [S23]). Strengths: remote monitoring, VPD guidance, CSV and API. Weaknesses: subscription on top of hardware [S52][S55], app quality [S56], a privacy policy that allows promotions and sharing with partners [S24].
- **AC Infinity** — Controller 69 PRO actuates four ports on temperature, humidity and VPD; the app has charts and CSV export [S25][S27]. Account, Wi-Fi and location permission are needed for pairing [S26]; release notes repeatedly fix missing chart data [S27], and users report overnight gaps [S60]. Reachable from HA through the HACS integration (~900 installs, vendor cloud) [S28].
- **TrolMaster** — Hydro-X hardware ($1,255.90 to $2,617.25 at a retailer [S31]); the TM+ Pro app is free with "zero monthly subscription fees" [S29], adds a plant Logbook and community sharing, 3.1★ [S30].
- **Mycodo** — GPL-3.0, Raspberry Pi, mature monitoring and actuation (PID, PWM), cameras, notes, REST API, 14+ languages [S32][S33]. A generic environmental controller with no grow semantics; collects "a minimal set of anonymous usage statistics" with opt-out [S33].
- **VPD Chart** — phone app reading 40+ Bluetooth and Wi-Fi sensors from 14 brands directly (AC Infinity Bluetooth, Govee, SensorPush, Pulse API and others), VPD history and background alerts behind "Plus" [S34]; Play 4.5★ from 52 reviews, 1K+ downloads [S35]. No diary.
- **HA Plant Monitor** — YAML-only core integration that merges moisture, conductivity, temperature and brightness into one card with an ok/problem state; 1,968 installs [S36]. No diary, phases, feeding or photos.
- **HA grow projects** — HAGR (MIT configuration archive for cannabis rooms) [S37], OpenGrowBox-HA (HACS, actuates climate, lighting, CO₂ and irrigation; "fully offline, no subscription"; "Premium available") [S38], GanjOS (beta HA custom integration that actuates; its roadmap includes "Big Data Logging" of anonymous sensor data) [S39], Grow Conductor (photoperiod scheduling that switches lights) [S40]. All actuate; none has a feeding schedule, photo diary or forecast.
- **Verdant** — web diary for controller owners; one timeline of notes, photos and controller history (CSV import); explicitly never sends commands; labels stale and invalid readings as such; Pro $99/yr, Craft $249/yr with AI credits [S41]. Cloud account and consent-gated telemetry [S42].
- **Planta** (UX patterns only) — a care schedule that learns from snoozes ("If the soil is wet, you can snooze the task and indicate that the soil is still wet. The schedule will learn from this adjustment"), a camera light meter, family "Care Share" [S66].

## What users say

- Export and lock-in: "I can't easily export my data, I can't customize them, and the analysis is very basic" (u/jcruzzrd, r/GrowBuddy, 2025-07-21) [S47]. "I wasn't able to find a way to export and download journals into a format like Excel or CSV" (u/PlantDaddy420 on GrowDiaries, r/microgrowery, 2019-01-28) [S51].
- Privacy as a churn reason: "wasn't feeling the grow apps because of privacy stuff" (u/generaldude89, r/microgrowery, 2025-08-07) [S44]; "Looking for an app to keep private on a Linux box" (u/pizonya, 2021-10-21) [S46]; "Fully offline-capable using open-source tech … No internet dependency — everything runs local" (u/MrYogiBearrrrr, r/GrowingMarijuana, 2025-04-22) [S64].
- Journaling fatigue: "random photos in my gallery, scribbled notes in 3 different apps, tasks I forget (or repeat too late), plants I mix up after transplanting" (u/DevGanja, r/microgrowery, 2025-03-27) [S45].
- Auto-capture wanted: "something that will use the Elitech app to automatically add values for temperature and humidity? Or a nutrient calculator built in?" (u/SchlomoCucumber, r/microgrowery, 2023-01-16) [S49].
- Subscriptions on top of hardware: "I'd hate to pay and then realize there's a subscription based service required on top of the already steep price" (r/cannabiscultivation, 2023-04-10) [S55]; "Super disappointed that you have to purchase a subscription to unlock its full use and potential." (Pulse 1-star review, undated) [S57]; the Pulse founder: "Notifications are one of the highest infrastructure costs" (2020-11-28) [S58].
- App quality: Pulse — "the app feels sluggish—especially when trying to take spectrum-based PPFD / DLI readings" (App Store, 2025-07-18) [S56]; GrowBuddy — "Language Barrier, even set to English half or more of it is in German or something, unusable." (Play, 2026-10-01) [S2]; GrowDiaries app — "Zu viele Kleinigkeiten die nicht funktionieren wie auf der website" (KuaerSchlaeger on the apps announcement, about three months before 2026-12-03) [S8].
- Open source as a wish: "It would be cool if their application was open source" (r/ACInfinityAdvancegrow, 2023-02-21) [S59].
- HA users want monitoring without actuation: "Even if you don't use any actors, the tracking of sensor values alone is a great thing imho", and OpenGrowBox "bombarded me with notifications" (u/HhermezZ, r/homeassistant, 2026-07-09) [S61]; a home-built counter for "last watering and nutrients" driven by NFC tags and Node-RED (u/blacktoothgrin86, 2022-08-02, 150 upvotes) [S62]; a hand-built two-tent dashboard with per-tent climate control (u/xthemarshi, r/homeassistant, 2026-08-21, 70 upvotes) [S63].
- Why people stay on cloud diaries: "a tremendous resource for how others have done on same/similar strains" (u/JohnQPublic1917 on GrowDiaries, r/microgrowery, 2025-04-01) [S50]; "It's free ish with some reasonable limitations that are easy to work around. No ads." (u/NPK532 on Grow with Jane, 2025-02-08) [S44].
- Precision matters: "Light levels are in lumens, it's 2024 no one growing cannabis is using lumens, everything is PPFD or PAR." (Home Grow Assistant review) [S21].

## Gaps — what we are missing

Ranked by how widely the field offers the feature and how loudly users ask for it.

1. **Cost tracking and cost per gram.** CRIS adds up "equipment, nutrients, soil and electricity … per grow and per gram" with depreciation [S13]; Plant Manager tracks cost per gram and ROI [S18]; Kultivar books per-plant expenses down to cost per gram [S19]; Verdiario ends with cost per gram [S15]. Smallest version: optional expense entries per grow (date, category, amount) and a €/g line on the yield summary derived from trimmed dry weight; electricity estimated from lamp watts × observed light-cycle hours, which we already hold.
2. **Drying, curing and jar inventory.** HushGro keeps virtual jars with burping reminders, QR labels and aroma/effect radar charts [S16]; Kultivar has a dry space and smell/effect/bag-appeal sub-ratings [S19]; GrowDiaries asks for dry weight and quality after the fact [S11]. We stop at dry/cure windows and a "Dry/Cure check" entry. Smallest version: a Jar record (weight in, burp checks, RH note) hanging off the harvest on the same timeline.
3. **Seed inventory and clone lineage.** HushGro manages a seed and pollen stash with family trees [S16]; Plant Manager tracks mothers, clones and a genetic tree [S17]; GrowDiaries runs breeder and seedbank databases [S11]. We have a free-text Strain label (D075). Smallest version: a "Seed packet" record (strain label, breeder, count, acquired) that plants can be started from, plus a "clone of" link between plants.
4. **Strain reference data.** GrowDiaries ships a catalogue [S12], Kultivar ~150 strains [S19], FloraTrack builds its plan from a strain answer [S14]. Smallest version: a user-triggered CSV import (strain label, breeder, typical flower days) used only as a prior for the forecast's likely window — no bundled catalogue, no potency claims.
5. **Harvest quality ratings.** Kultivar's smell/effect/bag appeal [S19], HushGro's aroma/effect radar [S16], GrowDiaries' quality field [S11]. Smallest version: optional 1–5 ratings on the Harvest entry, shown beside yield in History.
6. **A report you can keep or hand over.** Kultivar's PDF Grow Report [S19], FloraTrack's PDF [S14], Verdant's "Post-Grow Learning Report" [S41]. Smallest version: a print stylesheet for the Grows page (the history surface since D202) — the browser prints to PDF, nothing leaves the box.
7. **Time-lapse export.** FloraTrack exports 720p free and 1080p Premium [S14]; we only play it. Smallest version: render the same-plant strip to WebM in the browser and download it.
8. **Outdoor grows.** HushGro computes daylight from latitude [S16]; GrowBuddy sends weather alerts by ZIP [S1]. Smallest version: mark a grow Outdoor, bind HA's sun and weather entities like any other sensor (HA core entities; their integration docs were not opened), and derive the Light Cycle from the sun instead of a switch. Any cloud weather call would be HA's configuration, not ours.
9. **Space and equipment facts.** HushGro records the growbox setup (lights, exhaust, substrate) [S16]; Grow with Jane v3.3 lets users "add your lights and equipment to your environments" [S5]. We have lamp facts only. Smallest version: three optional Facts on the grow (tent size, exhaust, substrate brand) with no coaching attached.
10. **Per-plant photoperiod in a shared space.** HushGro runs "individual flowering timers for every single plant" [S16]; our Light Cycle is per grow. Smallest version: an Autoflower flag per plant (the term is already in GLOSSARY) so that plant's forecast follows its phase picks regardless of the grow's photoperiod.
11. **Reminders without opening the app.** FloraTrack has home-screen widgets [S14]; Grow with Jane's reminders are called "simple and reliable" [S65]. We have badges plus optional HA notifications. Smallest version: a documented HA notification blueprint with action buttons that deep-link into the quick-add bar.

## What we do better

1. **Real sensor history inside the diary.** No journal app binds sensors: GrowBuddy, Grow with Jane, CRIS, FloraTrack, Verdiario, HushGro and Plant Manager log environment by hand [S1][S4][S13][S14][S15][S16][S17]; Verdant imports controller CSV [S41]; HA users build their own counters [S62]. Leaflog binds HA entities, snapshots them into entries and merges HA history with snapshots on its charts.
2. **Honest sensor state.** A dead binding reads "no data", never "in range"; alerts have hysteresis and quiet hours. Verdant's stale/invalid labelling is the only comparable idea [S41]; OpenGrowBox "bombarded" a user with notifications [S61].
3. **Free, open source (Unlicense), self-hosted, no account.** Equalled only by HushGro (closed, Android) [S16], CRIS (closed) [S13], Verdiario (closed, browser) [S15] and Plant Manager (GPL, browser) [S17]. Leaflog also runs on desktop and phone and is backed up by HA.
4. **Observe, never actuate — with the record to prove it.** Light transitions and excursions are auto-logged from the bound light entity (ADR 0002); every controller and HA project actuates [S25][S29][S38][S39][S40].
5. **Fitted feeding schedule with mix order** on the real timeline, substrate-aware, ripen and flush protected. Competitors offer weekly grids [S13][S16] or shifting step plans [S14]; none describes fitting a product-dose grid to actual phase dates *(inference from feature descriptions)*.
6. **Forecast with earliest/likely/latest windows, .ics export and predicted-vs-actual tracking.** FloraTrack shifts a plan [S14]; nobody reports forecast accuracy.
7. **Portability.** Whole-grow JSON export and import plus CSV; Grow with Jane documents none [S18] and GrowDiaries users found none [S51].
8. **Privacy by construction.** EXIF and GPS stripped on ingest, no sharing, no telemetry; the GrowDiaries breach shows the price of the opposite [S43].
9. **Accessibility and locale.** WCAG AA targets and EN+DE with CI parity; GrowBuddy ships half-German [S2] and Grow with Jane lists English only [S5]. No competitor documents accessibility targets (not found).

## Double down on

1. **HA bindings as the sensor layer.** Every HA integration becomes a Leaflog source with no device work on our side: AC Infinity controllers via HACS (~900 installs) [S28], ESPHome and Zigbee nodes, Pulse through an API. Durable because HA's device coverage grows without us and because journal apps have no incentive to build it.
2. **Evidence-grade records.** Observed light events, snapshots and retention make the History verdicts (forecast accuracy, input-vs-runoff drift, alert frequency) possible; controller vendors sell actuation and cloud diaries sell community, so neither will build post-grow analytics on local data.
3. **Coaching from the grower's own numbers.** Fitted schedules, lamp advisor (PPFD/DLI), VPD solver, then the planned Grow summary with learned bands (backlog 2215b3b4). Cloud AI products guess from photos; we can compute from the grow.
4. **Local-first as a trust claim in the German market.** CRIS, FloraTrack, HushGro, GrowTracker.de [S67] and GanjOS all court German home growers; open source, Unlicense and HA backups make Leaflog the only auditable offer among them.
5. **Zero-friction capture.** Two-tap quick-add with last-value pre-fill plus auto-captured sensor and light events attacks the "scribbled notes in 3 different apps" problem head-on [S45].
6. **Backups that outlive the app.** HA backups plus JSON import mean a user can restore, migrate or leave — the opposite of the lock-in complaints [S47].

## Do not copy

- Account requirement — breach and extortion risk passes to the user [S43].
- Subscriptions — the top complaint on hardware-plus-app bundles [S57][S55]; our hosting cost is the user's own HA box.
- Social feeds and public growlogs — forbidden by the privacy non-negotiable, and the reason cloud diaries cannot go local-first.
- Actuation (relays, PID, light switching) — ADR 0002; OpenGrowBox's notification storms and vendor-cloud pairing are the failure modes [S61][S26].
- Cloud AI diagnosis and chat — photos and diaries leave the device; "servers in the EU" does not change that [S1].
- Ads — GrowDiaries funds itself with them [S10]; incompatible with no telemetry.
- "Anonymous" usage statistics — Mycodo's opt-out stats [S33] and GanjOS's planned big-data logging [S39] are telemetry by another name.
- Vendor strain databases with potency claims — GrowDiaries itself calls the data "not 100%" [S12].

## Feature proposals to grill

**P1. Cost per gram from the grow's own numbers.**
Proposal: Let the grower record expenses per grow and show cost per gram on the yield summary, with electricity estimated from lamp watts × observed light-cycle hours.
For: German home growers and club members who compare runs; anyone drawn to CRIS or Kultivar for the money view.
Evidence: CRIS "Equipment, nutrients, soil and electricity are added up automatically — per grow and per gram" [S13]; Kultivar per-plant expenses to cost per gram [S19]; Plant Manager cost and ROI [S18].
Fit: Local only, no principle conflict; every field optional and the summary shows its inputs (kWh × price).
Smallest version: Grow-level expense entries (date, category, amount, note), an auto-estimate of lamp electricity with an editable kWh price, and a "€/g" line beside dry yield.
Size: S–M.
Risks: Wrong wattage gives wrong money; drift into inventory pricing; currency and locale formatting between DE and EN.
Grill questions: Is money a fact the grower wants beside the harvest, or does it turn a diary into accounting? Should electricity be computed or entered? Does cost appear on the Grows page, across grows (the history band since D202)?

**P2. Jars: cure log and inventory.**
Proposal: After harvest, record dry and cure as jars (weight in, burp checks, RH) so a grow ends with an inventory instead of a single number.
For: Anyone who cures in jars — most home growers.
Evidence: HushGro "virtual jars including 'burping' reminders & printable QR code labels" [S16]; Kultivar dry space and sub-ratings [S19]; GrowDiaries asks for dry weight later [S11].
Fit: Local; observe-only; reuses the Entry draft and the Dry/Cure check vocabulary.
Smallest version: A Jar record per harvest with weight in and "Burp check" entries; jar total shown on the yield summary.
Size: M.
Risks: Inventory drifts from reality because people stop updating; scope creep toward QR labels and stealth vaults.
Grill questions: Is a jar a plant-level or harvest-level thing in our model? Do we need current weight, or only weight in and "emptied on"? What happens to jars on "Start next run"?

**P3. Seed packets and "clone of".**
Proposal: A minimal genetics ledger — seed packets (strain label, breeder, count) and a "clone of" link — with no catalogue.
For: Growers who keep mothers or buy seeds by the packet; the "plants I mix up after transplanting" crowd [S45].
Evidence: HushGro seed and pollen stash with family trees [S16]; Plant Manager mothers, clones and genetic tree [S17]; GrowDiaries seedbank database [S11].
Fit: Local; user-entered; keeps D075 (no catalogue); self-explanatory because a packet shows its remaining count.
Smallest version: A Seed packet record, "Start plant from packet" (decrements the count), and a "clone of" link on the plant header.
Size: M.
Risks: Becoming a breeding tool (HushGro's 40-day pollination timer); phenotype semantics; migration.
Grill questions: Do we model phenotypes — two plants from one packet differ? Is a clone a new plant or the same plant? Does the strain label inherit from the packet, and can it be overridden?

**P4. Autoflower flag and per-plant forecast.**
Proposal: Mark a plant Autoflower so its forecast runs from its phase picks, independent of the grow's photoperiod.
For: Growers running an autoflower among photoperiods, or perpetual tents.
Evidence: HushGro "individual flowering timers for every single plant" and perpetual harvest support [S16]; GLOSSARY already defines Autoflower.
Fit: Local; observe-only — the light entity stays per grow.
Smallest version: A plant-level Autoflower toggle that hides the flip step and shortens that plant's forecast only.
Size: M–L.
Risks: Two timelines inside one grow complicate the forecast and Gantt; day/night chart bands remain per grow.
Grill questions: Is a grow a space or a cohort? If it is a cohort of one photoperiod, should we refuse autoflowers in it instead? What does "Phase day" mean for an autoflower?

**P5. Printable grow report.**
Proposal: A print stylesheet turns the Grows page (D202: the history band and aggregates) into a one-to-three-page PDF through the browser.
For: Medical users, club members in Germany, anyone who wants a paper record.
Evidence: Kultivar PDF Grow Report [S19]; FloraTrack PDF (Premium) [S14]; Verdant "Post-Grow Learning Report" [S41].
Fit: Local — nothing rendered server-side; self-explanatory because it is the browser's own print.
Smallest version: `@media print` rules for History: timeline summary, charts as SVG, yield, alert counts.
Size: S.
Risks: Dark-theme chart colours print badly; photos could end up on paper the user did not intend.
Grill questions: What must never appear on the printout — photos, notes? Is the report the Grows page or a new view? Should it also be downloadable as a file from HA?

**P6. Harvest quality ratings.**
Proposal: Optional 1–5 ratings on the Harvest entry (aroma, effect, bag appeal) next to wet, dry and trimmed weights.
For: Growers comparing runs; a polarity input for the planned Grow summary's learned bands.
Evidence: Kultivar "smell/effect/bag-appeal sub-ratings" [S19]; HushGro aroma/effect radar [S16]; GrowDiaries quality field [S11].
Fit: Local; the ratings are the grower's own judgements, matching the backlog spec's "learn from the grower's entries".
Smallest version: Three optional sliders on Harvest; History's "yield by strain label" gains a quality column.
Size: S.
Risks: False precision on a 5-point scale; ratings drift between grows.
Grill questions: Which three attributes, fixed or user-named? Do ratings feed learned bands or stay display-only? Rated at harvest or after cure?

**P7. Time-lapse export.**
Proposal: Export the same-plant-every-N-days strip as a WebM video from the browser.
For: Users who post a grow on a forum as a file, or want a keepsake.
Evidence: FloraTrack timelapse in 720p free and 1080p Premium [S14].
Fit: Local (WebCodecs), no upload; privacy holds because the user chooses to share the file.
Smallest version: An "Export time-lapse" button producing a fixed-720p .webm in the strip's current order.
Size: M.
Risks: Browser support (Safari and WebCodecs), memory with large originals, no watermark by design.
Grill questions: Is sharing a feature we want at all, even as a file? Does the export reuse the strip's photos or every original? Do we need length and speed controls?

**P8. Sensor-truth marks on charts.**
Proposal: Mark every chart segment as live (HA recorder), snapshot, estimated or gap so a hole is never read as "in range".
For: Anyone with flaky sensors — which is everyone.
Evidence: Verdant labels CSV, manual, stale and invalid readings and never shows them "as live data" [S41]; AC Infinity's repeated "data was missing from charts" fixes [S27]; our own dead-binding rule.
Fit: Local; self-explanatory — a legend teaches itself.
Smallest version: Hatched background for snapshot-only ranges, dashed line for gaps, tooltip "No data 02:10–05:40".
Size: M.
Risks: Visual noise on 30-day windows; the HA-history/snapshot merge is already the hardest chart code.
Grill questions: How many provenance states do we honestly have? Is a 15-minute snapshot "live"? Should alerts carry provenance too?

**P9. Strain reference import.**
Proposal: Import a user-supplied CSV of strain labels (breeder, typical flower days) used only as a forecast prior.
For: Growers with their own notes or a breeder's sheet.
Evidence: GrowDiaries catalogue [S12]; Kultivar built-in strains [S19]; FloraTrack plans by strain [S14].
Fit: Local-first — imports are user-triggered, which the non-negotiables allow; no bundled claims; self-explanatory ("used for the likely window").
Smallest version: CSV upload at grow creation, matched by strain label, showing "prior: 63 days, from your CSV" on the forecast.
Size: S–M.
Risks: Priors read as promises; malformed CSVs; unknown provenance of numbers.
Grill questions: Do we want a numeric prior at all, or only a free-text "breeder says" note? Who edits the prior when reality differs? Should the forecast learn from the grower's own past runs first?

**P10. Rule-based Grow summary (verdicts, no LLM).**
Proposal: A post-grow summary computed from the grow's data — percent of time in band per sensor, forecast error, feed drift, yield versus past runs — written as sentences.
For: Every grower at "Start next run"; the GrowBuddy and Verdant AI users who refuse cloud AI.
Evidence: GrowBuddy's AI reads the diary [S1]; Verdant's Post-Grow Learning Report [S41]; backlog ticket 2215b3b4 (Grow summary, learned bands).
Fit: Local, deterministic, no cloud; self-explanatory if every verdict links to the chart it came from.
Smallest version: Four fixed verdicts on History (VPD in band, forecast error, input-vs-runoff drift, yield vs. mean) with "show me" links.
Size: L.
Risks: Overclaiming causality; templated sentences read robotic; scope of "learned bands".
Grill questions: Which verdicts would change a decision next run? What is the minimum data before a verdict is shown? Are learned bands per strain label within hard limits, as the backlog spec says?

**P11. Outdoor photoperiod from HA sun and weather entities.**
Proposal: A grow marked Outdoor derives its Light Cycle from a bound sun entity and reads weather from a bound HA weather entity instead of a light switch.
For: Balcony and greenhouse growers — HushGro's explicit audience.
Evidence: HushGro "Indoor or outdoor (incl. latitude & daylight calculation)" [S16]; GrowBuddy weather alerts by ZIP [S1].
Fit: Local from Leaflog's side (entity binding); any cloud weather is HA's configuration; observe-only.
Smallest version: Grow kind = Outdoor binds the sun entity; day and night bands follow sunrise and sunset; no weather coaching.
Size: M.
Risks: Twilight versus a binary "lights on" semantics; snapshotting a slow-changing value; seasonal forecast drift.
Grill questions: Is outdoor in scope for v1 at all? Do we model dusk and dawn or a binary sun state? Which weather facts become Facts?

**P12. Space and equipment facts.**
Proposal: Let a grow carry Facts for tent size, exhaust and substrate brand, beyond lamp facts.
For: Anyone who wants "what was the setup" on the report and in History comparisons.
Evidence: HushGro growbox setup [S16]; Grow with Jane "Add your lights and equipment to your environments" [S5].
Fit: Local; self-explanatory; no coaching attached.
Smallest version: Three optional Facts on the grow (tent L×W×H, exhaust m³/h, substrate brand), shown in the header and on the printout.
Size: S.
Risks: Fact sprawl; users will expect air-exchange and VPD advice from these numbers.
Grill questions: Which facts earn coaching later — does exhaust become an air-exchange verdict? Are facts per grow or per space that outlives grows? Do they belong in History comparisons?

## Disposition after grilling (2026-12-03)

The grower ruled on every proposal the same day; the rulings live in
[2026-12-03-grill-decisions.md](2026-12-03-grill-decisions.md) and the specs carry them.

| Proposal | Ruling | Spec |
|---|---|---|
| P1 Cost per gram | Dead (hobby, not business) | — |
| P2 Jars | Spec, without cure-rating curves | `d8a47ae` Jars and the shelf |
| P3 Seed packets, clone of | Spec, no phenotypes or family trees | `1df2fa1` Seed packets and clone-of |
| P4 Autoflower flag | Spec; the run's forecast stays the run's | `1202091` Autoflower flag per plant |
| P5 Printable report | Dead | — |
| P6 Harvest ratings | Spec; feeds the learned bands | `af1ae92` Harvest ratings |
| P7 Time-lapse | Spec, WebCodecs only | `62acc87` Time-lapse export |
| P8 Sensor-truth marks | Spec, as snapshot-from-mean plus marks | `3f3d5f1` Snapshot from the mean |
| P9 Strain reference import | Dropped: own history replaces any strain database | `9f3f751` Own-history forecast prior |
| P10 Grow summary | Spec, with cause attribution instead of fixed rules | `2215b3b4`, `b367ac4` Weekly digest, `5fb0b14` Retrospective |
| P11 Outdoor runs | Spec, with dawn and dusk ramps | `aa6378b` Outdoor runs |
| P12 Equipment facts | Spec, without coaching | `d734e98` Equipment facts |

Parked: association-rule mining of grower actions for lessons, until a grower has ten runs.
Spine for the next releases: evidence-grade records (digest, retrospective, provenance, ratings).

## Sources

All accessed 2026-12-03.

- [S1] GrowBuddy — official site: https://growbuddy-app.com/en/
- [S2] GrowBuddy — Google Play listing and reviews: https://play.google.com/store/apps/details?hl=en_US&id=com.growexpert.growbuddy
- [S3] GrowBuddy — App Store (DE) listing and reviews: https://apps.apple.com/de/app/growbuddy/id6745097391
- [S4] Grow with Jane — official site: https://growithjane.com/
- [S5] Grow with Jane — App Store listing: https://apps.apple.com/us/app/grow-with-jane-grow-journal/id1467850558
- [S6] Grow with Jane — Google Play listing: https://play.google.com/store/apps/details?gl=US&hl=en_US&id=com.unlogical.jane
- [S7] Grow with Jane — "Introducing Grow with Jane Pro, and important changes to the free tier" (2023-11-01): https://social.growithjane.com/t/introducing-grow-with-jane-pro-and-important-changes-to-the-free-tier/52577
- [S8] GrowDiaries — "Apps are officially here" (2026-09-01) with user comments: https://growdiaries.com/journal/apps-are-officially-here
- [S9] GrowDiaries — Google Play listing (data safety): https://play.google.com/store/apps/details?id=com.growdiaries.droid
- [S10] GrowDiaries — App Store listing: https://apps.apple.com/us/app/growdiary/id6739211123
- [S11] GrowDiaries — FAQ: https://growdiaries.com/faq
- [S12] GrowDiaries — "Enhanced strains section" update (2025-09-05): https://growdiaries.com/journal/update-enhanced-strains-section
- [S13] CRIS — official site: https://www.cris-app.com/en/
- [S14] FloraTrack — official site: https://floratrack.de/en/
- [S15] Verdiario — official site: https://www.verdiario.com/en/
- [S16] HushGro — Play Store description mirrored by chrome-stats (ingested 2026-10-15): https://chrome-stats.com/d/com.hushgro.app
- [S17] Plant Manager — README via live app homepage: https://tracker.tropicalrootsmaui.com
- [S18] Plant Manager vs Grow with Jane — developer comparison (2026-05-08): https://tracker.tropicalrootsmaui.com/plant-manager-vs-grow-with-jane.html
- [S19] Kultivar — repository: https://github.com/KultivarSA/kultivar
- [S20] GrowTracker-Android — repository (archived): https://github.com/7LPdWcaW/GrowTracker-Android
- [S21] Home Grow Assistant — AppBrain record (removed 2026-03-08): https://www.appbrain.com/app/home-grow-assistant/io.growgreen.app
- [S22] Pulse Grow — official site: https://www.pulsegrow.com/
- [S23] Pulse Grow — pricing: https://pulsegrow.com/pages/pricing
- [S24] Pulse Grow — privacy policy (updated 2023-07-16): https://pulsegrow.com/policies/privacy-policy
- [S25] AC Infinity — Controller 69 PRO product page: https://acinfinity.com/controller-69-pro-smart-climate-controller-uis-4-port-with-temp-humidity-vpd-sensor/
- [S26] AC Infinity — Controller 69 PRO manual (PDF): https://acinfinity.com/content/CTR69P2212X1_221215_CONTROLLER%2069%20PRO%20Manual.pdf
- [S27] AC Infinity — App Store listing and release notes: https://apps.apple.com/in/app/ac-infinity/id1481751004
- [S28] dalinicus/homeassistant-acinfinity — HACS integration README: https://github.com/dalinicus/homeassistant-acinfinity/
- [S29] TrolMaster — Hydro-X series: https://trolmaster.com/hydro-x-series-2/
- [S30] TrolMaster — TM+ Pro App Store listing: https://apps.apple.com/us/app/tm-pro/id1619222131
- [S31] Trimleaf — TrolMaster Hydro-X retailer page (prices): https://trimleaf.com/collections/trolmaster-hydro-x
- [S32] Mycodo — repository: https://github.com/kizniche/Mycodo
- [S33] Mycodo — About: https://kizniche.github.io/Mycodo/About/
- [S34] VPD Chart — Apps page: https://vpdchart.com/apps
- [S35] VPD Chart — Google Play listing: https://play.google.com/store/apps/details?hl=en_US&id=com.vpdchart
- [S36] Home Assistant — Plant Monitor integration: https://www.home-assistant.io/integrations/plant/
- [S37] JakeTheRabbit/HAGR: https://github.com/JakeTheRabbit/HAGR
- [S38] sbuchberger/OpenGrowBox-HA: https://github.com/sbuchberger/OpenGrowBox-HA
- [S39] GanjOS Grow Automation: https://github.com/Ganjos-Grow-Automation/GanjOS_Grow_Automation
- [S40] leiklier/grow-conductor — README: https://github.com/leiklier/grow-conductor/blob/main/README.md
- [S41] Verdant Grow Diary — pricing: https://verdantgrowdiary.com/pricing
- [S42] Verdant Grow Diary — privacy: https://verdantgrowdiary.com/privacy
- [S43] Threatpost — "GrowDiaries Exposes Emails, Passwords of Cannabis Growers" (2020-11-04): https://threatpost.com/growdiaries-emails-passwords-cannabis-growers/160969/
- [S44] r/microgrowery — "Grow Journals?" (2025-02-07): https://www.reddit.com/r/microgrowery/comments/1ik9etx/grow_journals/
- [S45] r/microgrowery — "How do YOU keep track of your grow?" (2025-03-27): https://www.reddit.com/r/microgrowery/comments/1jksuzi/how_do_you_keep_track_of_your_grow_notes_plant/
- [S46] r/microgrowery — "Does anybody know of a good OFFLINE grower's diary?" (2021-10-21): https://www.reddit.com/r/microgrowery/comments/qczuep/does_anybody_know_of_a_good_offline_growers_diary/
- [S47] r/GrowBuddy — "Am I crazy, or is there no good app for logging our grows?" (2025-07-21): https://www.reddit.com/r/GrowBuddy/comments/1m5acqh/am_i_crazy_or_is_there_no_good_app_for_logging/
- [S48] r/cannabiscultivation — "How do you track your grow guys?" (2025-01-02): https://www.reddit.com/r/cannabiscultivation/comments/1hrtxnh/how_do_you_track_your_grow_guys/
- [S49] r/microgrowery — "Android app for tracking your grow?" (2023-01-16): https://www.reddit.com/r/microgrowery/comments/10dm44h/android_app_for_tracking_your_grow/
- [S50] r/microgrowery — "Do any of you use GrowDiaries?" (2025-04-01): https://www.reddit.com/r/microgrowery/comments/1jp54a7/do_any_of_you_use_growdiaries/
- [S51] r/microgrowery — "Who's using growdiaries.com?" (2019-01-28): https://www.reddit.com/r/microgrowery/comments/akr7ga/whos_using_growdiariescom_whats_your_opinion_on/
- [S52] r/microgrowery — "Pulse Pro / Pulse One VPD monitor" (2022-08-20): https://www.reddit.com/r/microgrowery/comments/wtg5oh/pulse_pro_pulse_one_vpd_monitor_im_quite/
- [S53] GrowDoctor Guides — Pulse Pro review (2021-10-09): https://growdoctorguides.com/pulse-pro-review/
- [S54] r/cannabiscultivation — "Pulse Grow sensors" (2023-02-08): https://www.reddit.com/r/cannabiscultivation/comments/10wj5k3/pulse_grow_sensors/
- [S55] r/cannabiscultivation — "Pulse Pro accuracy and worth" (2023-04-10): https://www.reddit.com/r/cannabiscultivation/comments/12hjao5/pulse_pro_accuracy_and_worth/
- [S56] Pulse Grow — App Store listing and reviews: https://apps.apple.com/us/app/pulse-grow/id1497259672
- [S57] Pulse Grow — reviews page: https://pulsegrow.com/pages/reviews
- [S58] Pulse Community — "Enthusiast plan cost" (2020-11-28): https://community.pulsegrow.com/t/enthusiast-plan-cost/559
- [S59] r/ACInfinityAdvancegrow — "Minor gripe with the controller" (2023-02-21): https://www.reddit.com/r/ACInfinityAdvancegrow/comments/118bkmf/minor_gripe_with_the_controller/
- [S60] r/ACInfinityAdvancegrow — "Data gap on AC app w/ Controller 69" (2025-03-10): https://www.reddit.com/r/ACInfinityAdvancegrow/comments/1j7sau3/data_gap_on_ac_app_w_controller_69_anyone_else/
- [S61] r/homeassistant — "Growtent Monitoring with HA" (2026-07-09): https://www.reddit.com/r/homeassistant/comments/1urmsln/growtent_monitoring_with_ha/
- [S62] r/homeassistant — "My Minimalist Grow Tent View" (2022-08-02): https://www.reddit.com/r/homeassistant/comments/webqjf/my_minimalist_grow_tent_view_see_comments_for_info/
- [S63] r/homeassistant — "My Home Assistant dashboard for two grow tents" (2026-08-21): https://www.reddit.com/r/homeassistant/comments/1vusoa2/my_home_assistant_dashboard_for_two_grow_tents/
- [S64] r/GrowingMarijuana — "Stealth Attic Grow … ESPHome + Home Assistant" (2025-04-22): https://www.reddit.com/r/GrowingMarijuana/comments/1k56azi/stealth_attic_grow_fully_automated_organic/
- [S65] GrowTrackr — "Grow with Jane Alternatives (2026)" (2026-09-09; competitor blog, secondary): https://growtrackr.app/blog/grow-with-jane-alternatives
- [S66] Planta — "Get started with Planta": https://getplanta.com/discover/getstartedwithplanta
- [S67] r/germantrees — GrowTracker.de launch post (2026-01-29): https://www.reddit.com/r/germantrees/comments/1qpzktv/we_did_it_die_growtracker_app_ist_jetzt_offiziell/
