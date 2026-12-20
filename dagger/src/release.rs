//! The release flow — release.yml's version-bump job as a pipeline
//! function: gate (optional), changelog regen, version sync across
//! the four manifests, the release commit, the push to main, and the
//! Release body handed back for the thin workflow to publish with
//! `gh release create`.
//!
//! Deliberately split: `release` does everything but create the
//! GitHub Release itself. The HTTP call stays in the workflow so a
//! failed release page never leaves the repo half-published without
//! an obvious retry path — re-running the workflow re-runs `release`,
//! which is idempotent up to the commit (already-committed bumps
//! produce an empty diff and are skipped).

use crate::{audit, gate, source_with_git, stack};
use dagger_sdk::Query;

/// The GitHub account owns the repo; keep the pushes attributable.
const GIT_NAME: &str = "github-actions[bot]";
const GIT_EMAIL: &str = "github-actions[bot]@users.noreply.github.com";

/// A rust container with the release toolchain: git, python3 (the
/// manifest.json bump), cocogitto and just for the changelog step.
async fn release_container(client: &Query) -> eyre::Result<dagger_sdk::Container> {
    let base = stack::rust(client)
        .with_exec(vec![
            "bash",
            "-c",
            "apt-get update -qq && apt-get install -y -qq --no-install-recommends python3",
        ])
        .sync()
        .await?;
    let clogged = stack::with_tool(base, client, stack::cog()).await?;
    let justified = stack::with_tool(clogged, client, stack::just()).await?;
    Ok(source_with_git(client, justified))
}

/// Runs the full release prep for `version` (without the leading v).
/// Returns the cocogitto changelog for the release body; also writes
/// it to `release-body.md` next to where the CLI ran, for the thin
/// workflow to pick up.
pub(crate) async fn release(
    client: &Query,
    version: &str,
    skip_gate: bool,
) -> eyre::Result<String> {
    eyre::ensure!(
        !version.starts_with('v'),
        "pass the bare version (1.2.3), not the tag"
    );
    if !skip_gate {
        gate::gate(client).await?;
    } else {
        eprintln!("release: gate skipped by request — the caller vouches for the code");
    }

    let range = format!("root..v{version}");
    let container = release_container(client).await?;
    let changed = audit::with_changelogs(container, client, Some(&range)).await?;

    // The bump script: every place a version lives, in one go. Only
    // the workspace version line in Cargo.toml is touched (the sed
    // anchors on line start), the manifest.json bump keeps its
    // two-space indent plus trailing newline.
    let script = r#"
set -euxo pipefail
sed -i "s/^version: .*/version: \"$VERSION\"/" leaflog/config.yaml
sed -i "s/^version = .*/version = \"$VERSION\"/" Cargo.toml
python3 - "$VERSION" <<'PY'
import json, sys

path = "custom_components/leaflog/manifest.json"
with open(path) as handle:
    manifest = json.load(handle)
manifest["version"] = sys.argv[1]
with open(path, "w") as handle:
    json.dump(manifest, handle, indent=2)
    handle.write("\n")
PY
cargo update --workspace
git config user.name "$GIT_NAME"
git config user.email "$GIT_EMAIL"
git add leaflog/config.yaml Cargo.toml Cargo.lock custom_components/ CHANGELOG.md leaflog/CHANGELOG.md
if ! git diff --cached --quiet; then
    git commit -m "chore(release): bump version to $VERSION"
    git push "https://x-access-token:$GITHUB_TOKEN@github.com/PurpleBooth/leaflog.git" "HEAD:refs/heads/$BRANCH"
else
    echo "release: version bump already committed — nothing to push"
fi
"#;
    eyre::ensure!(
        std::env::var("GITHUB_TOKEN").is_ok(),
        "GITHUB_TOKEN must be set for the release push"
    );
    let token = client.secret("env://GITHUB_TOKEN");
    let branch = std::env::var("RELEASE_BRANCH").unwrap_or_else(|_| "main".into());
    let bumped = changed
        .with_secret_variable("GITHUB_TOKEN", token)
        .with_env_variable("VERSION", version)
        .with_env_variable("GIT_NAME", GIT_NAME)
        .with_env_variable("GIT_EMAIL", GIT_EMAIL)
        .with_env_variable("BRANCH", branch)
        .with_exec(vec!["bash", "-c", script])
        .sync()
        .await?;
    let body = changed.file("/release-body.md").contents().await?;
    std::fs::write("release-body.md", &body)
        .map_err(|e| eyre::eyre!("could not write release-body.md on the host: {e}"))?;
    let _ = bumped; // the sync only proves the pipeline ran
    Ok(body)
}

/// Just the changelog text for an existing tag — the recovery path
/// when only the Release page needs regenerating.
pub(crate) async fn release_notes(client: &Query, tag: &str) -> eyre::Result<String> {
    let base = stack::tool_base(client)
        .with_exec(vec![
            "bash",
            "-c",
            "apt-get update -qq && apt-get install -y -qq --no-install-recommends git",
        ])
        .sync()
        .await?;
    let clogged = stack::with_tool(base, client, stack::cog()).await?;
    let container = source_with_git(client, clogged);
    let script = r#"
set -euo pipefail
root=$(git rev-list --max-parents=0 HEAD | tail -1)
cog changelog --template default "$root..$TAG"
"#;
    Ok(container
        .with_env_variable("TAG", tag)
        .with_exec(vec!["bash", "-c", script])
        .stdout()
        .await?)
}
