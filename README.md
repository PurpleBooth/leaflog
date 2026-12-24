# Leaflog

A self-hosted cannabis grow diary packaged as a Home Assistant app. It
installs as an add-on and adds a Leaflog tab to the Home Assistant
sidebar. Backend and frontend are both written in Rust.

## What it does

- Grows and plants. Each grow carries its strain label, photoperiod,
  tolerances and lamp facts in an Advanced Settings section.
- Action and photo log, with automatic Home Assistant sensor capture
  through per-grow sensor bindings.
- Phase forecast (germination → cure) with earliest/likely/latest
  windows.
- Feeding schedules stretched or shrunk to the plant's real timeline.
- VPD, lamp-height advisor and substrate-aware coaching, with alert
  thresholds shifted by the grow's tolerances.
- Fully local: no telemetry, no cloud calls at runtime, and EXIF/GPS
  stripped from uploaded photos.

## Installing as a Home Assistant app

### Option 1: HACS (recommended)

1. Add this repository to HACS as a custom repository (type:
   **Integration**).
2. Install the **Leaflog** integration. HACS then tracks the repository
   and delivers update notifications.
3. Add `https://github.com/PurpleBooth/leaflog` as a local add-on
   repository in Home Assistant (Settings → Add-ons → ⋮ →
   Repositories).
4. Install the **Leaflog** app from the Add-on Store.

### Option 2: Add-on Store directly

1. Add this repository as a local add-on repository in Home Assistant
   (Settings → Add-ons → ⋮ → Repositories).
2. Install **Leaflog**. It appears as a sidebar tab.

## Development

```sh
devbox shell   # enters the pinned toolchain environment
just dev       # backend + mock Home Assistant + frontend, simulated ingress
dagger check   # the gates CI runs — fmt, clippy (native + wasm), tests,
               # deps, secrets, commits, prose, frontend, E2E — same thing,
               # locally
dagger start   # the app in one container, forwarded to http://localhost:8199
```

## Docs

* [Architecture](docs/ARCHITECTURE.md)
* [Release Process](docs/RELEASE.md)
* [Threat Model](docs/THREAT-MODEL.md)
* [Purpose](PRODUCT.md)
* [Glossary](docs/GLOSSARY.md)

## License

Released into the public domain via the
[Unlicense](UNLICENSE) (SPDX: `Unlicense`). Bundled feed and substrate
presets carry their source per record.
