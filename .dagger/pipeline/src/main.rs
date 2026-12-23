//! Leaflog CI as a Dagger pipeline.
//!
//! One Rust binary that connects to a Dagger engine and runs every gate
//! this repository enforces — the same checks the old justfile recipes
//! and GitHub Actions jobs ran, expressed as containers instead of
//! runner scripts. The GitHub workflows are thin triggers that invoke
//! this binary; the logic lives here.
//!
//! Toolchain policy: base images pin the toolchain (`rust:1-bookworm`
//! floats within the major release, which is what made the weekly
//! `stable` cron gate worthwhile — drift now shows up within days in
//! *every* run, not once a week). Release image builds keep the
//! Dockerfile's own pinned Rust.

mod audit;
mod e2e;
mod gate;
mod image;
mod release;
mod stack;

use clap::{Parser, Subcommand};
use dagger_sdk::{HostDirectoryOptsBuilder, Query};
use eyre::WrapErr;

/// Leaflog CI pipeline, driven by a Dagger engine.
#[derive(Parser)]
#[command(name = "leaflog-ci", about = "Leaflog CI as a Dagger pipeline")]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// cargo fmt --check over the workspace.
    Fmt,
    /// Wasm-target clippy with `-D warnings`.
    ClippyWasm,
    /// Wasm component test suite (headless browser).
    TestWasm,
    /// Trunk frontend build + dist verification.
    Frontend,
    /// Gitleaks over the tip commit (the CI gate's per-commit slice;
    /// full history runs via Secrets).
    Gitleaks,
    /// Build the e2e stack (frontend + backend + mock Supervisor in
    /// one container) and export it as an OCI tar for main.dang to
    /// import — the official dagger/playwright module runs the suite
    /// against it.
    E2eStack,
    /// Vale prose lint over markdown and Rust comments.
    Prose,
    /// Conventional-commit check over the full history (the local
    /// `just cog-check` shape of the PR guard's range check).
    CogCheck,
    /// Regenerate both changelog files into the worktree (cocogitto,
    /// in its own container) — byte-identical to what a release commits.
    Changelog,
    /// RustSec advisories + licence allowlist (cargo-deny, in its own
    /// container). Config lives in deny.toml at the repo root.
    Deny,
    /// Gitleaks over the full git history (needs a full checkout).
    Secrets,
    /// Conventional-commit range check + changelog guard (pr-check.yml).
    PrCheck {
        /// The PR's base SHA (github.event.pull_request.base.sha).
        base_sha: String,
    },
    /// Build one architecture's image, Trivy-scan and cosign-sign it,
    /// then push it. Prints the pushed digest.
    Image {
        /// Docker-style arch the Dockerfile expects: amd64 or aarch64.
        #[arg(default_value_t = stack::native_target_arch())]
        arch: String,
        /// Image tag: a version on a v* tag run, `main` otherwise.
        #[arg(default_value = "main")]
        tag: String,
    },
    /// Attach an SBOM (SPDX JSON) produced by the leaflog-ci dang
    /// module (`dagger call syft-scan`) to a pushed arch image as a
    /// cosign spdxjson attestation.
    AttestArch {
        /// Pushed arch-image reference (name@digest).
        image_ref: String,
        /// Path to the SPDX JSON file on the runner.
        sbom_path: std::path::PathBuf,
    },
    /// Merge per-arch digests into the multi-arch index, sign and
    /// verify it. Prints the index digest.
    MergeIndex {
        /// ARCH=DIGEST pairs, e.g. --digest amd64=sha256:… aarch64=sha256:…
        #[arg(long = "digest", value_delimiter = ' ', required = true)]
        digests: Vec<String>,
        #[arg(default_value = "main")]
        tag: String,
    },
    /// Release flow on the runner: gate, cog changelog, version sync,
    /// commit and push to main. The GitHub Release object itself stays
    /// in the workflow (it owns the release API call and permissions).
    Release {
        /// Version to release, from the v* tag (no `v` prefix).
        version: String,
        /// Skip the gate (a re-run after an already-green gate).
        #[arg(long)]
        skip_gate: bool,
    },
    /// Print the cocogitto changelog body for a release (feeds the
    /// GitHub Release object in the thin workflow).
    ReleaseNotes {
        /// Tag to generate notes up to, e.g. v1.2.3.
        tag: String,
    },
}

/// Walks up from the CWD to the checkout root — the runners, the
/// justfile recipes and ad-hoc runs all invoke the binary from
/// dagger/, while every host-side path it touches (.git packing,
/// changelog and report exports) is repo-root-relative.
fn repo_root() -> eyre::Result<std::path::PathBuf> {
    let mut dir = std::env::current_dir().wrap_err("resolving the repo root")?;
    loop {
        if dir.join(".git").exists() {
            return Ok(dir);
        }
        if !dir.pop() {
            eyre::bail!("no .git in any parent: run inside the leaflog checkout");
        }
    }
}

#[tokio::main]
async fn main() -> eyre::Result<()> {
    let args = Args::parse();
    std::env::set_current_dir(repo_root()?)?;
    // The 0.21 engine drops .git from host directories; pack it first
    // so the history-aware gates can unpack it in-container.
    pack_git_history()?;
    // The Rust SDK drives the engine from a closure — the connection
    // lives exactly as long as it, and shutting down is automatic.
    dagger_sdk::connect(move |client| async move {
        run(&client, args.command)
            .await
            .wrap_err("pipeline failed")?;
        Ok(())
    })
    .await
    .map_err(|e| {
        use std::error::Error;
        let mut msgs = vec![e.to_string()];
        let mut src: Option<&(dyn std::error::Error + 'static)> = e.source();
        while let Some(s) = src {
            msgs.push(s.to_string());
            src = s.source();
        }
        eyre::eyre!("dagger engine: {}", msgs.join(" → "))
    })
}

async fn run(client: &Query, command: Command) -> eyre::Result<()> {
    match command {
        Command::Fmt => gate::fmt(client).await?,
        Command::ClippyWasm => gate::clippy_wasm(client).await?,
        Command::TestWasm => gate::test_wasm(client).await?,
        Command::Frontend => gate::build_frontend(client).await?,
        Command::Gitleaks => audit::gitleaks(client, audit::History::Tip).await?,
        Command::E2eStack => e2e::e2e_stack(client).await?,
        Command::Prose => audit::lint_prose(client).await?,
        Command::CogCheck => audit::cog_check_cmd(client).await?,
        Command::Changelog => audit::regen_changelogs(client).await?,
        Command::Deny => audit::cargo_deny(client).await?,
        Command::Secrets => audit::gitleaks(client, audit::History::Full).await?,
        Command::PrCheck { base_sha } => audit::pr_check(client, &base_sha).await?,
        Command::Image { arch, tag } => {
            let digest = image::build_arch(client, &arch, &tag).await?;
            println!("{digest}");
        }
        Command::AttestArch {
            image_ref,
            sbom_path,
        } => {
            image::attest_arch(client, &image_ref, &sbom_path).await?;
        }
        Command::MergeIndex { digests, tag } => {
            let digest = image::merge_index(client, &digests, &tag).await?;
            println!("{digest}");
        }
        Command::Release { version, skip_gate } => {
            release::release(client, &version, skip_gate).await?;
        }
        Command::ReleaseNotes { tag } => {
            let body = release::release_notes(client, &tag).await?;
            println!("{body}");
        }
    }
    Ok(())
}

/// The repository as the runner checked it out, filtered through the
/// repo's own .gitignore (keeps build caches like `target/` and
/// `node_modules/` out of the upload — they are gigabytes and never
/// inputs to any gate). Every compile/test/prose gate reads this one
/// directory.
pub(crate) fn source(client: &Query) -> dagger_sdk::Directory {
    // Module-driven runs (a Dang check exec) mount the repo at /src and
    // the session cwd is wherever the exec started — resolve the root
    // explicitly there; host runs keep the cwd-relative behaviour.
    let root = if std::path::Path::new("/src/.git-cache.tar").exists() {
        "/src"
    } else {
        "."
    };
    client.host().directory_opts(
        root,
        HostDirectoryOptsBuilder::default()
            .gitignore(true)
            .build()
            .expect("every HostDirectoryOpts field has a default"),
    )
}

/// The repository with its git history, mounted into an arbitrary
/// base container: the history-aware checks (cog, gitleaks, release)
/// all start here.
///
/// The Dagger 0.21 engine strips `.git` from host directories and has
/// no API to include it (host git capture only landed in the 1.0
/// betas, which ship no checksummed release this repo could pin — R4
/// in docs/THREAT-MODEL.md). So the binary packs `.git` to a tar on
/// the host first (see [`pack_git_history`]), the tar rides along as
/// a regular file, and each history container unpacks it as its first
/// layer.
pub(crate) fn source_with_git(
    client: &Query,
    base: dagger_sdk::Container,
) -> dagger_sdk::Container {
    base.with_directory("/src", source(client))
        .with_workdir("/src")
        .with_exec(vec![
            "bash",
            "-c",
            // The uploaded files carry the host UID, the exec runs as
            // root — git refuses the mismatched ownership otherwise.
            "tar -xf /src/.git-cache.tar -C /src && rm /src/.git-cache.tar && git config --global --add safe.directory /src",
        ])
}

/// The worktree-local tar that carries `.git` through the host
/// directory upload.
const GIT_CACHE_TAR: &str = ".git-cache.tar";

/// Packs `.git` to a tar next to the worktree so it survives the host
/// directory upload (see [`source_with_git`]). Runs on the host before
/// the engine connects — local runs and runner runs do exactly the
/// same thing. The tar is hidden from git status via .git/info/exclude
/// (never the tracked .gitignore, which would filter it out of the
/// upload instead).
fn pack_git_history() -> eyre::Result<()> {
    if !std::path::Path::new(".git").exists() {
        eyre::bail!("no .git here: the history-aware gates cannot run");
    }
    let status = std::process::Command::new("tar")
        .args(["-cf", GIT_CACHE_TAR, ".git"])
        .status()
        .wrap_err("packing .git-cache.tar")?;
    eyre::ensure!(status.success(), "packing .git-cache.tar failed");
    let exclude = std::path::Path::new(".git/info/exclude");
    if exclude.exists() {
        let seen = std::fs::read_to_string(exclude)
            .unwrap_or_default()
            .lines()
            .any(|l| l.trim() == GIT_CACHE_TAR);
        if !seen {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new().append(true).open(exclude)?;
            writeln!(f, "{GIT_CACHE_TAR}")?;
        }
    }
    Ok(())
}

/// The shared build caches. They live in the engine's cache volume
/// store, so a local run and a runner run warm separate caches but
/// every repeated step inside one pipeline run hits them.
fn cargo_caches(client: &Query) -> Vec<dagger_sdk::CacheVolume> {
    vec![
        client.cache_volume("leaflog-cargo-registry"),
        client.cache_volume("leaflog-cargo-target"),
    ]
}
