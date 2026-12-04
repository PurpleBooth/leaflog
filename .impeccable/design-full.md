---
name: Leaflog
description: Self-hosted cannabis grow diary, native to Home Assistant
colors:
  # Light theme "leaflog" (default) — values are the incumbent palette
  paper: "#ffffff"
  greenhouse-paper: "#f4f7f2"
  hairline: "#dbe5da"
  ink: "#1d2b1f"
  cultivar-green: "#2e7d4f"
  sage-grey: "#4c5f4e"
  fresh-mint: "#6fcf97"
  sky-loop: "#5b8def"
  vigor-green: "#4caf50"
  amber-caution: "#ff9800"
  rust-alert: "#b3392f"
  # Dark theme "leaflogdark" (prefers-color-scheme)
  loam-surface: "#182a17"
  deep-loam: "#10200f"
  canopy-line: "#2c422a"
  morning-mist: "#e7f0e4"
  night-canopy: "#6fcf97"
  sage-mist: "#a9bda6"
  dusk-loop: "#7ca9f7"
  leaf-warn: "#66bb6a"
  amber-soft: "#ffb74d"
  dawn-alert: "#f26d6a"
  # Shared chart signal
  marker-red: "#e53935"
  # Gantt rows without a phase colour
  gantt-grey: "#90a4ae"
typography:
  display:
    fontFamily: "system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "1.35rem"
    fontWeight: 700
    lineHeight: 1.55
  headline:
    fontFamily: "system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "1.25rem"
    fontWeight: 600
    lineHeight: 1.55
  title:
    fontFamily: "system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "1.05rem"
    fontWeight: 600
    lineHeight: 1.55
  subtitle:
    fontFamily: "system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "0.95rem"
    fontWeight: 600
    lineHeight: 1.55
  body:
    fontFamily: "system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.55
  caption:
    fontFamily: "system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 500
    lineHeight: 1.25
  label:
    fontFamily: "system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 400
    letterSpacing: "0.06em"
  micro:
    fontFamily: "system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "0.7rem"
    fontWeight: 600
    lineHeight: 1
  figure:
    fontFamily: "system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "1.75rem"
    fontWeight: 650
    lineHeight: 1.25
rounded:
  field: "0.5rem"
  selector: "0.5rem"
  box: "0.875rem"
  chart-bar: "6px"
  feed-bar: "2px"
  focus: "4px"
spacing:
  xs: "0.25rem"
  sm: "0.5rem"
  md: "1rem"
  card-x: "1.25rem"
  card-y: "1rem"
  tile-x: "1rem"
  tile-y: "0.75rem"
components:
  card:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.box}"
    padding: "16px 20px"
  tile:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.box}"
    padding: "12px 16px"
  alert:
    backgroundColor: "{colors.greenhouse-paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.box}"
    padding: "12px 16px"
  button-primary:
    backgroundColor: "{colors.cultivar-green}"
    textColor: "#ffffff"
    rounded: "{rounded.field}"
    height: "2rem"
    padding: "4px 12px"
  button-outline:
    backgroundColor: "transparent"
    textColor: "{colors.cultivar-green}"
    rounded: "{rounded.field}"
    height: "2rem"
    padding: "4px 12px"
  button-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.field}"
    height: "2rem"
    padding: "4px 12px"
  button-error:
    backgroundColor: "{colors.rust-alert}"
    textColor: "#ffffff"
    rounded: "{rounded.field}"
    height: "2rem"
    padding: "4px 12px"
  dock-button:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.field}"
    height: "3.5rem"
  input:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.field}"
    height: "2rem"
  badge-ghost:
    backgroundColor: "{colors.greenhouse-paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.selector}"
  nav-link:
    textColor: "{colors.cultivar-green}"
    height: "2.75rem"
---

# Design System: Leaflog

## Overview

**Creative North Star: "The Cultivation Bench"**

Leaflog looks like a tidy workbench in a professional growing operation: a
flat, matte surface where evidence is laid out — dates, ranges, sensor
readings, phase windows — and every tool sits within reach. Nothing glows,
nothing floats, nothing performs. The system is quietly utilitarian:
compact controls, plain labels, small unadorned cards that stack like
index cards on the bench. Precision is the aesthetic; the personality
lives in exact values, uppercase micro-labels and the phase-colour
vocabulary of the charts.

The register is professional horticulture, never stoner cliché, neon-leaf
branding or a dark "grow-op" mood. It is also not an ops dashboard: density
stays low, cards breathe, and one concern occupies one card. Two complete
themes — `leaflog` (light, default) and `leaflogdark` (dark, via
`prefers-color-scheme`) — carry the same layout and the same component
recipes; both must always work. Inside Home Assistant the bench sits in
the host's own colours: the app adopts the parent theme's palette onto its
semantic roles, live (D100/D101), so the system's identity is its
structure — tonal steps, density, typography, the fact register — never
one particular hue.

The bench is worked at arm's length in a tent: phone-first, one-handed,
with every small control growing to a 44px touch target on coarse
pointers. Logging is the core loop, so the four everyday actions sit on a
bar that is always one tap away (D167).

**Key Characteristics:**

- Flat tonal depth: card surface (`base-100`) on page ground (`base-200`),
  separated by `base-300` hairlines; `shadow-sm` is the only resting
  shadow.
- Compact daisyUI component vocabulary (`btn-sm`, `input-sm`, `badge-sm`,
  `text-sm`) that grows to 44px touch targets on coarse pointers.
- Two hand-tuned daisyUI themes carrying an incumbent botanical palette,
  replaced wholesale by Home Assistant's theme when embedded.
- Uppercase letter-spaced micro-labels for data facts (the `.facts dt`
  pattern) and the tabular figure register of the summary band.
- Phase accents reserved for charts: germination `#8bc34a` → seedling
  `#66bb6a` → vegetative `#4caf50` → flower `#ab47bc` → drying `#ff9800`
  → curing `#a1887f`, fallback gantt-grey `#90a4ae` for rows without a
  phase.
- System font stack; no downloaded or CDN fonts (local-first).

## Colors

An incumbent calm-botanical palette in two mirrored themes; desaturated
greens do the structural work, status hues and chart phase accents carry
the colour. **Owner verdict on record (endorsed 2026-11-18): the palette
is accepted as-is — it deliberately tracks the Home Assistant theme so
the app sits quietly inside the host. A palette revision stays a
deliberate redesign decision (new-work), not drift.**

### Primary
- **Cultivar Green** (`#2e7d4f`, light `--color-primary`): primary
  buttons, links, active states, focus outlines. Swaps with the accent in
  the dark theme — **Night Canopy** (`#6fcf97`) takes the primary role
  there.
- **Fresh Mint** (`#6fcf97`): light-theme accent (dark-theme primary is
  this same hue; in the dark theme the accent role falls back to
  **Cultivar Green** `#2e7d4f`).

### Secondary
- **Sage Grey** (`#4c5f4e`, also `--color-secondary` and `--color-neutral`
  in light): secondary/ghost surfaces, tooltip ground, muted structure.
  Dark counterpart **Sage Mist** (`#a9bda6`).

### Tertiary
- **Fresh Mint** (above) doubles as the tertiary voice where a second
  accent is needed; no separate tertiary hue exists. Do not invent one.

### Neutral
- **Paper White** (`#ffffff`, `base-100` light): every card, chip, input
  and chart ground. Dark: **Loam Surface** (`#182a17`).
- **Greenhouse Paper** (`#f4f7f2`, `base-200` light): the page background
  and the fill of chips, alerts and code chips — the tonal step that makes
  white cards read as raised without shadows. Dark: **Deep Loam**
  (`#10200f`).
- **Hairline** (`#dbe5da`, `base-300` light): 1px borders, chart frames,
  the nav rule, the footer rule, `pre` borders. Dark: **Canopy Line**
  (`#2c422a`).
- **Ink** (`#1d2b1f`, `base-content` light): all body text. Dark:
  **Morning Mist** (`#e7f0e4`).
- Muted text is Ink/Morning Mist at reduced opacity (`text-base-content/70`),
  never a separate grey token. 70% is the floor: 60% measured 3.95:1 on
  the light paper, under the WCAG AA 4.5:1 the product promises. The same
  floor holds for input placeholders and form captions
  (`.fieldset-label` in `tailwind.css`), which daisyUI ships at 60%. The
  one deliberate 50% is the ECharts muted axis colour, paired with
  hairline gridlines rather than text.

### Status
- Info **Sky Loop** `#5b8def` / dark **Dusk Loop** `#7ca9f7`; success
  **Vigor Green** `#4caf50` / dark **Leaf Warn** `#66bb6a`; warning
  **Amber Caution** `#ff9800` / dark **Amber Soft** `#ffb74d`; error
  **Rust Alert** `#b3392f` / dark **Dawn Alert** `#f26d6a`. Used via
  daisyUI `alert-*`, `btn-error`, badge roles — semantic roles, not raw
  hex in markup. Warning is a fill colour: as text it measures 2.16:1, so
  the dead-binding mark `⚠` paints it mixed 52% toward the theme ink
  (`.dead-mark`, D146/D150) — ≈5.3:1 light, ≈10.7:1 dark.

### Named Rules
**The Two-Theme Rule.** Every colour decision lands in both `leaflog` and
`leaflogdark` at the same moment. A choice that only works in one theme is
a bug, not a style.

**The Phase Accent Rule.** Strong hue is chart data, never chrome. The six
phase colours and the today-marker **Marker Red** (`#e53935`) appear in
Gantt/feed/chart contexts only; UI chrome stays green-and-neutral.

**The Adopted Palette Rule.** Inside Home Assistant the palette is the
host's. Only daisyUI semantic variables are adopted (`theme.rs` maps the
parent theme onto `--color-primary`, `--color-accent`, `--color-base-*`,
the status roles and `color-scheme`, and re-applies on change); chrome
painted with a literal hex would survive adoption as a foreign colour.
Literals belong only to chart data — phase colours, Marker Red — and to
the ECharts fallbacks that stand in until the live theme can be probed.

**The Contrast Floor Rule.** Muted text, placeholders and form captions
sit at 70% ink or above, in both themes. 60% measured 3.95:1 on the light
paper — under the 4.5:1 the product promises.

## Typography

**Display / Body Font:** system stack — `system-ui, -apple-system,
"Segoe UI", sans-serif` — no webfonts, no CDN font loads (local-first;
the platform's UI voice is the brand voice).

**Character:** native, plain-spoken, utilitarian. Hierarchy is built from
size and weight steps on one family; no decorative face anywhere. Numbers
that are compared — doses, readings, day counts, table cells — are set
tabular (`tabular-nums`).

### Hierarchy
- **Display** (700, 1.35rem, letter-spacing 0.025em): the brand word
  "Leaflog" in the header — the largest type in the app, deliberately
  modest. It is the only `h1`; pages open on an `h2`. The `h1` rule in
  `tailwind.css` is unlayered on purpose (D150), so `text-*` utilities on
  the wordmark do nothing — size it there.
- **Headline** (600, 1.25rem): page `h2` section titles.
- **Title** (600, 1.05rem): `h3` card and group titles, separated from
  the block above by 1.5rem and holding 0.5rem before their content
  (first-child titles opt out with `mt-0`).
- **Subtitle** (600, 0.95rem): `h4` nested subdivisions.
- **Body** (400, 1rem, line-height 1.55): default text; `text-sm`
  (0.875rem) is the standard density for data rows, table cells, nav
  links and tile content.
- **Label** (400, 0.75rem, letter-spacing 0.06em, uppercase): fact-grid
  and summary-band captions (`.facts dt`, `.statband dt`) and Gantt phase
  labels (0.04em), always in base-content at 70% opacity. Form captions
  (`.fieldset-label`) are 0.875rem sentence case at the same 70%. Chart's
  today-label: 0.75rem/700 in the error token (the marker line itself
  stays marker-red).
- **Caption** (500, 0.8125rem): the summary band's unit line
  (`.statband dd small`) in muted ink.
- **Micro** (600, 0.7rem): the Gantt bar's inline label (`.gantt-bar`),
  the smallest type on the bench, used only inside a chart track where
  the text sits on its own tinted fill.
- **Figure** (650, 1.75rem, line-height 1.25, tabular): the summary band's
  ledger values (`.statband dd`), each with a caption unit line in muted
  ink beneath. The biggest numerals on the bench; nothing else sets type
  this large.

### Named Rules
**The System Stack Rule.** No downloaded fonts, ever. If a future design
wants a distinct face, that is a redesign decision with a local,
self-hosted file — never a CDN.

## Layout

A single centered bench: `max-w-6xl` (72rem) with `px-5` gutters, the
header at the top, the page in `main` (`pt-6 pb-12`) and one quiet footer
closing it. Phone-first: full-width cards stack vertically with `my-4`
rhythm; from `sm` (640px) the auto-fill grids spread —
`grid-cols-[repeat(auto-fill,minmax(14rem,1fr))]` for form fields and
card mosaics, `minmax(10rem,1fr)` for the `.facts` grid inside a card,
`minmax(13rem,1fr)` for dose lists — and at `lg` (1024px) two-column
splits (`lg:grid-cols-2`) appear. These are the only two breakpoints the
app uses; `md` and up are not part of the vocabulary.

The header is a two-row bench bar: the brand wordmark (the home link, a
leaf glyph and the name) sits above a full-width link bar of the four
section links (Grows · Schedules · History · Settings, `gap-x-6`,
`text-sm`) over a hairline rule; links carry 44px touch height and wrap
as whole links when the bar is narrow; the active page is marked by a 2px
underline offset 4px (`aria-current="page"`), never by colour alone. The
grow page's quick-add bar (D167) is an outline `btn-sm` row in the header
at `lg`, and a sticky dock pinned to the bottom edge below `lg` — five
equal segments on the card ground under a top hairline, padded by the
safe-area inset, `z-20`, always within the thumb's reach. A single quiet
footer closes every page with the version stamp, backend status and the
local-first privacy line above a hairline rule.

Spacing vocabulary is the Tailwind scale with `gap-2` (0.5rem) as the
default gap, `px-5 py-4` (20px/16px) as the card recipe, `px-4 py-3`
(16px/12px) for dashboard tiles, `0.5rem 1rem` grid gaps in the facts
register and `mt-4` between a form and its action row. Wide tables
(the fitted schedule, the schedule editor) scroll horizontally inside
their card with the product column sticky (`sticky left-0 bg-base-100`).
Touch targets: on coarse pointers every `btn-sm` and `summary` grows to
`min-height: 2.75rem` (44px) and small checkboxes to 1.5rem; desktop
keeps the dense rhythm.

### Named Rules
**The Thumb Rule.** On coarse pointers every small control grows to 44px
(`min-height: 2.75rem`) — the bench is worked at arm's length. Desktop
keeps the dense rhythm instead; nothing shrinks below it.

Destructive actions arm before they fire
(`ArmConfirmButton`: a ghost `text-error` arm step, then `btn-error`), and
deletions open an undo window (`UndoBanner`, `role="status"`) rather than
a confirm dialog. Density is compact by default (`btn-sm`, `input-sm`,
`text-sm`); nothing is taller than it needs to be.

## Elevation & Depth

Flat by default; depth is tonal, not cast. `--depth: 0` in both themes,
which also switches off daisyUI's computed hover shadows. A card reads as
raised because Paper White sits on Greenhouse Paper bounded by a Hairline
— the same trick the dark theme plays with Loam Surface on Deep Loam. The
single resting shadow is daisyUI's `shadow-sm` on the card recipe; there
are no hover elevations, no glows. Charts are flat frames: 1px Hairline
border, box radius, card background. The Gantt today-marker is a 2px
Marker Red line drawn over the track — depth cues come from geometry
(gutter, label column, today overlay), not from shadow.

The one overlay is the native modal (`<dialog class="modal">`, the
quick-add picker, D122/D167): a scrim over the page and a box that lifts
on daisyUI's `0 25px 50px -12px oklch(0% 0 0/0.25)` shadow. It is the only
place a shadow that size is allowed, and only because the element is
detached from the bench. Everything else that needs attention — undo,
errors, logging status — is an in-flow card, never a floating layer.

### Shadow Vocabulary
- **Card rest** (`shadow-sm` = `0 1px 3px rgb(0 0 0 / 0.1), 0 1px 2px -1px
  rgb(0 0 0 / 0.1)`, Tailwind v4): the resting shadow of every card, both
  themes, no hover variant.
- **Modal lift** (`0 25px 50px -12px oklch(0% 0 0/0.25)`): daisyUI's
  `.modal-box` shadow, the native dialog only. Nothing else.

### Named Rules
**The Hairline Rule.** Separation is `base-300` borders and tonal steps.
If a layout needs more shadow to read, the tonal structure is wrong — fix
the steps, don't add depth.

## Shapes

Rounded but disciplined: daisyUI radius tokens are `--radius-selector`
and `--radius-field` at 0.5rem (buttons, inputs, chips, checkboxes,
toggles) and `--radius-box` at 0.875rem (cards, alerts, tables, charts,
`pre`, the modal box) — corners are noticeably rounder on containers than
on controls. Chart internals are tighter: Gantt bars and ranges at 6px,
feed bars at 2px, feed and Gantt containers at the box radius. Borders
are always 1px (`--border: 1px`); inputs take a 1px border mixed 20%
from the theme ink, cards take none (the tonal step does the work),
charts and code blocks take a Hairline. Focus is a 3px primary-colour
outline offset 2px with a 4px corner — on links, buttons, inputs,
selects, textareas, summaries and anything with a `tabindex` —
high-visibility, keyboard-first. Inline code gets a small 6px radius chip
treatment (base-200 fill, hairline border); `pre` takes the box radius
with `0.75rem 1rem` padding.

## Components

The component vocabulary is daisyUI 5 class recipes over the two Leaflog
themes; all styling flows through semantic roles (`bg-base-100`,
`btn-primary`, `text-base-content/70`), never raw hex in markup.

### Buttons
- **Shape:** field radius (0.5rem), 600 weight, compact `btn-sm` (2rem
  tall, 0.75rem type, 0.75rem padding) as the default size across the
  app; `btn-xs` (1.5rem, 0.6875rem) only for row controls in dense
  tables and chip rows, where the button still carries a 44px hit area
  (`min-h-11 min-w-11`, `px-0`) around an 18px icon.
- **Primary:** `btn btn-primary` — Cultivar Green fill, white text
  (light); Night Canopy fill, near-black text (dark). One per card or
  form: the "Log it" / "Save" action.
- **Variants in use:** `btn-outline` (primary border and text on the
  card ground — the header quick-add row, "Log this feed"),
  `btn-ghost` (text-only — dock segments, undo, cancel, the arm step of
  a destructive pair) and `btn-error` for destructive actions.
- **Hover / Focus:** daisyUI's hover mixes the fill 7% toward black
  (`color-mix(in oklab, var(--btn-color), #000 7%)`) with no shadow at
  `--depth: 0`; links brighten to `brightness(1.1)`. Keyboard focus is
  the global 3px primary outline.
- **Motion:** daisyUI's ≤0.3s colour transitions only, except the one
  functional animation: a freshly logged entry flashes its row once
  (`.entry-flash`, 1.6s ease-out from 25% primary to transparent) so the
  eye lands on it. Under `prefers-reduced-motion: reduce` every
  animation and transition drops to 0.01ms.

### Chips / Badges
- **Style:** `badge badge-ghost` — Greenhouse Paper ground (`base-200`)
  with a same-colour border and Ink text, selector radius, 0.875rem; the
  `Chip` component wraps the recipe. Not transparent: the tonal fill is
  what separates a chip from the card behind it.
- **Size:** `badge-sm` (1.25rem, 0.75rem type) on appearance tags,
  day-card phase chips and chart badges; the default 1.5rem in the grow
  header. Status chips use the daisyUI fill roles (`badge-warning`: Amber
  Caution fill, near-black text).

### Cards / Containers
- **Corner Style:** box radius (0.875rem).
- **Background:** `base-100` on the `base-200` page, `shadow-sm`.
- **Border:** none on cards (the tonal step does the work); 1px
  hairlines on charts, code blocks and the modal backdrop rule.
- **Internal Padding:** `px-5 py-4` standard (`ui::card()`), `px-4 py-3`
  for dashboard tiles, `px-5 py-8` for empty states.
- **Content pattern:** `h3` title, then `.facts` grid of uppercase
  micro-labelled values, then compact action row. The undo banner and
  the inline quick-add form reuse the same card recipe so they read as
  part of the bench, not as overlays.

### Inputs / Fields
- **Style:** field radius (0.5rem), `input-sm` (2rem) as the working
  size, `input-xs`/`select-xs` in table cells; card-ground fill, 1px
  border mixed 20% from the theme ink, width `clamp(3rem, 20rem, 100%)`
  so a field fills its grid cell and never more. `textarea` for notes and
  recipes; `file-input-sm` for photos.
- **Caption:** `fieldset-label` — 0.875rem, 70% ink, above the control.
- **Focus:** global primary outline; no glow, no border-colour shift
  beyond daisyUI defaults.
- **Error / Disabled:** errors are `alert alert-error` cards with the
  failure text and a Retry button, never inline red fields; disabled
  controls keep daisyUI's faded opacity.

### Alerts
- **Style:** `alert` — Greenhouse Paper ground and border, box radius,
  0.875rem type, `alert-error` (Rust Alert fill, white text) for
  failures and `alert-warning` (Amber Caution fill, near-black text) for
  caveats. In-flow, full card width, never floating.

### Navigation
- **Style:** two-row bench bar — brand wordmark (the home link) on top,
  a full-width link bar beneath it (Grows · Schedules · History ·
  Settings), page ground showing through, `text-sm` links in primary
  colour at 500 weight with 44px touch height and a hairline rule under
  the bar.
- **Active:** 2px underline, 4px offset, via `aria-current="page"` —
  never colour-only. No hover background; links brighten slightly
  (`brightness(1.1)`).
- **Footer:** a single quiet footer — hairline top rule, version stamp
  from the backend health payload, a live status dot, and the
  local-first privacy line. No footer navigation.

### Quick-add bar / dock (D167) — signature navigation
The logging loop's first tap. Five segments in tap order — Water, Feed,
Photo, Note, More…. In the grow header it is a row of outline `btn-sm`
with icon and label inline; below `lg` it is a sticky dock across the
bottom edge (`sticky bottom-0`, card ground, top hairline, `min-h-14`
segments, each an 1.375rem Lucide icon over a `text-xs` label,
`pb-[max(0.375rem,env(safe-area-inset-bottom))]`).
"More…" is the only segment that opens a dialog (the grouped picker of
the other thirteen actions); the four direct segments open the inline
entry form pre-filled with the last logged values and focus it.

### Fact Grid (`.facts`) — signature pattern
The app's characteristic data presentation: a responsive definition grid
(`repeat(auto-fill,minmax(10rem,1fr))`, `0.5rem 1rem` gaps;
`.facts--wrap`, a flex row, for a card's few sentence-long facts) where each value carries a 0.75rem
uppercase letter-spaced caption at 70% opacity above a normal-weight
value. Every card that reports state (grow facts, environment tiles,
sensor bindings, logged entries) uses it. New data displays should reach
for it before inventing a layout.

### Summary band (`.statband`) — signature pattern
The history summary's ledger row: an `auto-fit` grid of figures, each a
Label caption over a Figure value (1.75rem/650, tabular) with a muted
unit line. No tile chrome, no card — the numbers carry the weight.

### Tables
`table table-sm`: 0.875rem, tabular numerals, box radius, hairline row
rules; headers `text-center` with `min-w` floors so dose columns keep
their width; the product column sticky and card-grounded under
horizontal scroll. Dose cells are text inputs (`input-sm`, centred,
em-dash placeholder); the move-up/move-down controls are `btn-xs`
ghost buttons with 44px hit areas (`min-h-11 min-w-11`, `px-0`) around an
18px chevron; delete is a `btn-xs` ghost `✕` in the error colour.

### Charts
Three flat frames, one grammar. The Gantt forecast is hand-rolled: phase
rows with a 6rem right-aligned uppercase label column, range bands
(phase colour at 18% fill, 35% border) and likely-bars (30% fill over the
band, so the label clears 4.5:1 in both themes), geometry computed in
Rust and set inline; a 2px Marker Red today-line overlays the track with
a haloed caption. The feed-fit chart is hand-rolled bars (2px radius,
8rem tall). Environment time series render through ECharts (D088) with
colours probed from the live theme — accent `text-primary`, compare
`text-secondary`, text `text-base-content`, muted `text-base-content/50`
— falling back to the literals `#2e7d4f`, `#4c5f4e`, `#1d2b1f`,
`#1d2b1f80` because zrender cannot parse `oklch()` or `color-mix()`. No
gridlines beyond the frame, no gradients, no animation.

## Do's and Don'ts

### Do:
- **Do** style everything through daisyUI semantic roles and theme
  variables (`bg-base-100`, `text-base-content/70`) — both themes come
  free and Home Assistant adoption repaints them; raw hex belongs only in
  chart geometry (phase colours, marker red) and ECharts fallbacks.
- **Do** check every visual choice in both themes before calling it
  done (The Two-Theme Rule).
- **Do** use the `.facts` grid for state display, the `.statband` for
  ledger figures, and `btn-sm` / `text-sm` density for data-heavy
  surfaces.
- **Do** keep phase colours for phase data; reuse the exact `phase_color`
  values when a new chart needs phase meaning.
- **Do** mark the active nav state with the `aria-current` underline
  pattern and keep focus outlines at 3px/offset 2px.
- **Do** keep muted text, placeholders and captions at or above 70% ink,
  and let small controls grow to 44px on coarse pointers rather than
  shrinking the desktop rhythm.
- **Do** put the next logging action on the bar (Water · Feed · Photo ·
  Note · More…) and pre-fill its form from the last logged values.

### Don't:
- **Don't** add shadows beyond the card-rest `shadow-sm` (and the native
  modal's lift); if depth doesn't read, fix the tonal steps (The Hairline
  Rule).
- **Don't** load webfonts or any CDN asset at runtime — local-first is a
  product constraint, not a preference.
- **Don't** let chrome borrow chart hues: no phase purple outside
  charts, no Marker Red outside the today-marker and destructive
  feedback.
- **Don't** paint chrome with a literal colour: it survives Home
  Assistant theme adoption as a foreign swatch (The Adopted Palette
  Rule).
- **Don't** drift the palette hue-by-hue — it is owner-endorsed as-is
  (2026-11-18) precisely because it tracks the Home Assistant theme;
  change it as one deliberate redesign, not as accumulated exceptions.
- **Don't** build dark-only or light-only styling; a `prefers-color-scheme`
  media query is a smell — the daisyUI `--prefersdark` theme switch is
  the mechanism.
- **Don't** add motion beyond daisyUI's colour transitions and the entry
  flash; the bench never animates to decorate.
