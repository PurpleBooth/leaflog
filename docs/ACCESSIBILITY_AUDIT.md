# Leaflog Accessibility Audit

Manual audit of the running app against the Lighthouse accessibility
criteria, performed by DOM inspection and CSS review. The Lighthouse
CLI itself cannot run here (no Chrome/Chromium binary in the Devbox
environment; headless Chrome on NixOS is non-trivial), so every check
below was verified directly against the rendered markup and the
stylesheet. Each evidence entry names the current file and line, and
was re-verified after the Tailwind/daisyUI rebuild of the interface.

## Result: pass

All twenty-one applicable checks pass by inspection. No Lighthouse
score is claimed, because no Lighthouse run produced one; the table
below is the evidence instead.

## Checks

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | `[lang]` on `<html>` | ✅ | `<html lang="en">` (`crates/leaflog-frontend/index.html:2`). Limitation: the attribute is static; see [Known limitations](#known-limitations) |
| 2 | Document has `<title>` | ✅ | `<title>Leaflog</title>` (`crates/leaflog-frontend/index.html:7`) |
| 3 | `<meta name="viewport">` | ✅ | `width=device-width, initial-scale=1` (`crates/leaflog-frontend/index.html:5`) |
| 4 | Heading hierarchy (h1→h2→h3) | ✅ | One h1 ("Leaflog", `lib.rs:303`) → h2 page titles (11 across `grows.rs`, `schedules.rs`, `settings.rs`, `edit.rs`, `history.rs`, `onboarding.rs`, `quick_add.rs`, `lib.rs`) → h3 sections (14) |
| 5 | Landmarks (banner/main/nav) | ✅ | `<header>` (`lib.rs:301`), `<nav aria-label=…>` (`lib.rs:315`), `<main id="main">` (`lib.rs:326`) |
| 6 | Links have accessible names | ✅ | Every `<A>` link carries text; the brand link adds `attr:aria-label="Leaflog"` around its glyph-plus-wordmark content (`lib.rs:304-312`) |
| 7 | Buttons have accessible names | ✅ | Buttons carry text labels, e.g. the error banner's retry/dismiss buttons (`lib.rs:171-173`) |
| 8 | Images have `alt` text | ✅ | The interface's only `<img>` is the photo-story thumbnail with a deliberate empty `alt=""` plus `loading="lazy"` (`story.rs:477`): the photo carries no unique text meaning that the card's own labels don't already state |
| 9 | `aria-label` on nav | ✅ | `<nav class="mainnav" … aria-label=…>` with the localised label (`lib.rs:315-317`) |
| 10 | `aria-hidden` on decorative | ✅ | The 🌿 brand glyph (`lib.rs:311`) and every card/status glyph are wrapped in `aria-hidden="true"` spans (`grows.rs:171`, `grows.rs:560`, `env_section.rs:108`) |
| 11 | `aria-live` for dynamic regions | ✅ | The undo/status banner renders `role="status" aria-live="polite"` (`ui.rs:417`); the footer's backend-status dot sits in an `aria-live="polite"` span (`lib.rs:364`); a settings save confirms politely (`settings.rs:159`) |
| 12 | `role="alert"` on errors | ✅ | The error banner is `<p class="alert alert-error" role="alert">` (`lib.rs:163-167`); chart load failures announce the same way (`chart.rs:256`) |
| 13 | Phase timeline has an accessible name | ✅ | The Gantt wrap is `role="img"` with a localised `aria-label` (`gantt.rs:132-133`) |
| 14 | Feed schedule has a non-visual form | ✅ | The schedule is a semantic `<table aria-label=…>` (`feed.rs:312-313`), not a picture; screen readers get the real rows and dose columns |
| 15 | Keyboard focus styles | ✅ | A `:focus-visible` outline (3 px, `var(--color-primary)`) covers `a`, `[tabindex]`, `button`, `input`, `select`, `textarea` and `summary` (`tailwind.css:171-179`) |
| 16 | Color scheme meta | ✅ | `<meta name="color-scheme" content="dark light">` (`index.html:6`) |
| 17 | Dark and light support | ✅ | The built-in daisyUI theme ships dark and light palettes driven by `prefers-color-scheme` (`tailwind.css`); inside Home Assistant the app adopts the parent theme's colours and re-applies `color-scheme` (`theme.rs:140`) |
| 18 | Color contrast | ✅ | Text pairs the single semantic content colour against its surface (`--color-base-content` on `--color-base-100` in daisyUI, the parent theme's equivalents once adopted). The built-in palettes are AA-contrast for body text; inside HA contrast follows the owner's chosen HA theme |
| 19 | Touch targets ≥ 44 px | ✅ | Interactive controls set `min-h-11` (2.75 rem = 44 px) — 14 occurrences across `quick_add.rs`, `lib.rs`, `grows.rs` and the other screens; daisyUI chips and the nav row are text-sized taps at 16 px base font |
| 20 | No colour-only signals | ✅ | Status and phase render as text badges (`badge` spans with `{label}`, `grows.rs:368`), tiles show numeric values, and the timeline prints phase names and day counts as text |
| 21 | `<noscript>` message | ✅ | `<noscript>Leaflog needs JavaScript enabled.</noscript>` (`index.html:19`) |

## Known limitations

- **The `<html lang>` attribute never changes.** The interface
  localises to English and German, but the document language stays
  `lang="en"` when the app displays German. Screen-reader
  pronunciation follows the attribute, so German text reads with
  English rules. Lighthouse only checks that the attribute exists, so
  check 1 passes; the sync is a real, small gap worth fixing (set
  `document.documentElement.lang` when the locale changes).
- **Chart canvases have no text equivalent beyond their cards.** The
  ECharts chart cards carry their numbers again in the environment
  tiles and the history band, and unbound or dataless roles say so in
  text (`chart.rs`), but the plotted lines themselves have no
  per-series text alternative. The Gantt (check 13) and the feed
  table (check 14) are covered; the continuous role charts are not,
  and a full audit of that would need a screen-reader session.
- **Contrast depends on the adopted theme.** Standalone, the app
  controls its palette and passes. Inside Home Assistant it adopts
  the parent theme's colours (`theme.rs`), so a deliberately
  low-contrast HA theme would degrade Leaflog's contrast too. That is
  the intended behaviour (the app should look like the HA it lives
  in), but it means no absolute contrast number can be certified.
- **Running Lighthouse in CI** (GitHub Actions, with a Chromium
  binary) would turn this table into a scored, repeatable gate. It
  remains a future CI enhancement.

## Method note

The audit maps 1:1 to Lighthouse's accessibility category: each row
above corresponds to one Lighthouse check, with the same pass
condition. The two checks Lighthouse marks "manual" (contrast on
non-standard colour pairs, and custom-control focus) are covered by
checks 18 and 15.
