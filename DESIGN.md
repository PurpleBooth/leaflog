---
name: Leaflog
description: Self-hosted cannabis grow diary, native to Home Assistant
colors:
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
  marker-red: "#e53935"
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

<!-- impeccable:design-map -->
Name: Leaflog
Colors: primary: cultivar-green #2e7d4f; secondary: sage-grey #4c5f4e; tertiary: fresh-mint #6fcf97; surface: greenhouse-paper #f4f7f2; neutral: paper #ffffff; accent: night-canopy #6fcf97 (+16 more in the sidecar)
Fonts: system-ui (display, headline, title, subtitle, body, caption, label, micro, figure)
Spacing: xs 0.25rem, sm 0.5rem, md 1rem, card-x 1.25rem, card-y 1rem, tile-x 1rem, tile-y 0.75rem
Radius: field 0.5rem, selector 0.5rem, box 0.875rem, chart-bar 6px, feed-bar 2px, focus 4px
North Star: "The Cultivation Bench"
Rules:
- The Two-Theme Rule. Every colour decision lands in both `leaflog` and
- The Phase Accent Rule. Strong hue is chart data, never chrome.
- The Adopted Palette Rule. Inside Home Assistant the palette is the
- The Contrast Floor Rule. Muted text, placeholders and form captions
- The System Stack Rule. No downloaded fonts, ever.
- The Thumb Rule. On coarse pointers every small control grows to 44px
- The Hairline Rule. Separation is `base-300` borders and tonal steps.
Elevation:
- Card rest: shadow-sm
- Modal lift: 0 25px 50px -12px oklch(0% 0 0/0.25)
Don't:
- Don't add shadows beyond the card-rest `shadow-sm` (and the native
- Don't load webfonts or any CDN asset at runtime — local-first is a
- Don't let chrome borrow chart hues: no phase purple outside
- Don't paint chrome with a literal colour: it survives Home
- Don't drift the palette hue-by-hue — it is owner-endorsed as-is
- Don't build dark-only or light-only styling; a `prefers-color-scheme`
- Don't add motion beyond daisyUI's colour transitions and the entry
Do:
- Do style everything through daisyUI semantic roles and theme
- Do check every visual choice in both themes before calling it
- Do use the `.facts` grid for state display, the `.statband` for
- Do keep phase colours for phase data; reuse the exact `phase_color`
- Do mark the active nav state with the `aria-current` underline
- Do keep muted text, placeholders and captions at or above 70% ink,
- Do put the next logging action on the bar (Water · Feed · Photo ·
Full: .impeccable/design-full.md (read a section when you need its detail)
