# Leaflog — Agent Instructions

Self-hosted cannabis grow diary packaged as a **Home Assistant app** (sidebar tab via ingress). Backend and frontend are both **Rust**. Hosted on **GitHub** (CI via GitHub Actions). Licensed under the **Unlicense** (`UNLICENSE` file at root; SPDX `Unlicense` in Cargo.toml).

## Status

Current release and version history: CHANGELOG.md (generated from the
conventional commits, so it cannot drift). 

## Non-negotiables (violating these breaks the product)

- **Local-first**: no telemetry, no cloud calls at runtime. Imports are user-triggered only.
- **Privacy**: no sharing/social/public URLs. Strip EXIF/GPS from uploaded photos.

## Architecture

Structure and crate graph: `docs/ARCHITECTURE.md`.

## Mandatory lint policy (never weaken)

Every crate root (`lib.rs`/`main.rs`) starts with its `//!` crate doc, then this block verbatim:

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

- Macro-generated code (Leptos `#[component]`, serde/sqlx derives) gets a narrowly scoped
  `#[allow(...)]` on that item with a one-line reason comment.

## Commands

Automation lives in Dagger — `dagger.toml` wires the shared fleet
modules (rust, cog, gitleaks, vale) plus `.dagger/modules/leaflog-ci`
for the Leaflog-specific gates; no bash-only scripts.
- `devbox run just dev` — Start a dev server
- `dagger check` - Tests, lints, etc (the same gates CI runs; `.github/workflows/` are thin triggers that call the Dagger modules)
- Cutting a release — `docs/RELEASE.md`.

## Dev environment

- **Devbox** (Nix-based): commit `devbox.json`, `devbox.lock`, `rust-toolchain.toml` (stable ≥ 1.88). `rustup` as a Devbox package; wasm32 target + clippy/rustfmt via init_hook.
- **GitHub Actions** builds and publishes the multi-arch image, plus a local-build path via Podman. CI (the `dagger check` gates: fmt, clippy native + wasm, tests, WASM build) also runs on GitHub Actions.

## Working agreements

- **Self-explanatory UI and code**: a control teaches its own use through its affordances. Comments go stale; the UI and the code have to stand on their own.
- **No vendoring**: manage third-party code as real dependencies (crates.io / git)
- **Review-time standards**: judgement-call rules the reviewer enforces live in `CODING_STANDARDS.md` — read it when reviewing, add a rule there when a review catches what CI cannot.

## Agent skills

Most important for the UI:

/impeccable audit

Most important for code:

/ponytail-review

Most important for architecture

/improve-codebase-architecture

### Issue tracker

Issues live in git-bug (`refs/bugs/*`, synced to origin via `git bug pull` / `git bug push`); reference tickets by shortId. Create with `git bug bug new --non-interactive -t <title> -m <body>`; label with `git bug bug label <id> new <label>`. Wayfinder maps stay local under `.scratch/`.

### Triage labels

Default five-role vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`), applied as git-bug labels.

### Domain docs

Single-context: root `GLOSSARY.md` (created lazily).
