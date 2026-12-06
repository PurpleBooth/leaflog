# Leaflog

A self-hosted cannabis grow diary packaged as a Home Assistant app. It
installs as an add-on and adds a Leaflog tab to the Home Assistant
sidebar. Backend and frontend are both written in Rust.

Released software: the version history lives in
[`CHANGELOG.md`](CHANGELOG.md), the full product spec in
[`docs/SPEC.md`](docs/SPEC.md), and a walkthrough of how the system is
built in [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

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

Both `amd64` and `aarch64` images are published to
`ghcr.io/purplebooth/leaflog`. Every pushed image is scanned with
Trivy, carries an SBOM and is signed with cosign (see
[`leaflog/DOCS.md`](leaflog/DOCS.md)). Day-to-day use after install is
described there too.

## Development

A new machine needs a one-time host setup for Nix/Devbox; see
[`docs/DEV_SETUP.md`](docs/DEV_SETUP.md). After that:

```sh
devbox shell   # enters the pinned toolchain environment
just dev       # backend + mock Home Assistant + frontend, simulated ingress
just ci        # fmt, clippy (native + wasm), tests, WASM build
```

Commits follow the
[Conventional Commits](https://www.conventionalcommits.org/)
specification. [cocogitto](https://github.com/cocogitto/cocogitto)
enforces them (`cog check`) and generates the changelogs on release:
the root `CHANGELOG.md` for GitHub, and `leaflog/CHANGELOG.md`, which
Home Assistant serves as the in-app changelog.

### Releasing

1. Merge all changes to `main` (conventional commits are enforced on
   PRs).
2. Tag a release: `cog bump --auto`, or manually `git tag vX.Y.Z`.
3. Push the tag. The Release workflow runs the full CI, generates the
   changelogs, creates a GitHub Release and publishes the multi-arch
   image.

The full release checklist is in [`docs/RELEASE.md`](docs/RELEASE.md).

## License

Released into the public domain via the
[Unlicense](UNLICENSE) (SPDX: `Unlicense`). Bundled feed and substrate
presets carry their source per record.
