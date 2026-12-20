//! The CI gate: the checks `just ci` used to chain, as containers.
//!
//! Every function takes and returns a [`dagger_sdk::Container`] rooted
//! at the repository, so callers can compose steps (the gate chains
//! them all; the e2e module reuses the frontend-build helpers).
//! Container chains are deterministic, which makes each `with_exec`
//! layer Dagger's cache key — repeating a run replays everything up to
//! the first changed step.

use crate::{source, stack};
use dagger_sdk::Query;

/// A rust-toolchain container rooted at the repository with the
/// shared cargo caches mounted. This is the base for every compile,
/// lint and test step. Also the dependency-audit base (audit.rs).
pub(crate) async fn rust_src(client: &Query) -> eyre::Result<dagger_sdk::Container> {
    let caches = crate::cargo_caches(client);
    let dir = source(client);
    Ok(stack::rust(client)
        .with_directory("/src", dir)
        .with_workdir("/src")
        .with_mounted_cache("/usr/local/cargo/registry", caches[0].clone())
        .with_mounted_cache("/src/target", caches[1].clone())
        .with_env_variable("CARGO_TARGET_DIR", "/src/target"))
}

/// curl + unzip on the rust base: the frontend and wasm-test tooling
/// all download pinned releases at build time, like the justfile
/// recipes did.
async fn rust_src_net(client: &Query) -> eyre::Result<dagger_sdk::Container> {
    let base = rust_src(client).await?;
    Ok(base.with_exec(vec![
        "bash",
        "-c",
        "apt-get update && apt-get install -y --no-install-recommends unzip \
         && rm -rf /var/lib/apt/lists/*",
    ]))
}

// --- Gate steps -----------------------------------------------------------

/// `cargo fmt --all --check`.
pub(crate) async fn fmt(client: &Query) -> eyre::Result<()> {
    rust_src(client)
        .await?
        .with_exec(vec!["cargo", "fmt", "--all", "--check"])
        .sync()
        .await?;
    Ok(())
}

/// Runs `argv` in the container and surfaces its output on failure. A
/// failed `with_exec` poisons the container and drops its stdout from
/// the check tree — which once left CI clippy failures with nothing but
/// "exit code: 1" to diagnose from. So the exec always exits 0, writing
/// its real exit code to a file; this function reads both files back
/// and turns a non-zero code into an eyre error carrying the log.
async fn logged_exec(
    container: &dagger_sdk::Container,
    argv: &[&str],
) -> eyre::Result<dagger_sdk::Container> {
    logged_script(container, &shell_join(argv)).await
}

/// Same as `logged_exec` for full bash scripts, which need their
/// quoting preserved. Returns the container with the exec applied so
/// callers can keep building on it.
async fn logged_script(
    container: &dagger_sdk::Container,
    inner: &str,
) -> eyre::Result<dagger_sdk::Container> {
    // Disk and memory snapshots bracket the command so a failure
    // message can distinguish "cargo died" from "the runner ran out
    // of room to hold the build".
    let script = format!(
        "df -h / /src /usr/local/cargo 2>/dev/null; free -m; {inner} > /gate.log 2>&1; \
         code=$?; printf '%s' \"$code\" > /gate.exit; {df} > /gate.disk 2>/dev/null; exit 0",
        df = "df -h / /src /usr/local/cargo; free -m",
    );
    let ran = container
        .with_exec(vec!["bash", "-c", &script])
        .sync()
        .await?;
    let code = ran.file("/gate.exit").contents().await?.trim().to_string();
    if code != "0" {
        let log = ran.file("/gate.log").contents().await?;
        let disk = ran.file("/gate.disk").contents().await.unwrap_or_default();
        eyre::bail!(
            "exit code {code}:\n[post-run disk/memory]\n{}\n[gate log]\n{}",
            disk.trim(),
            log.trim_end(),
        );
    }
    Ok(ran)
}

/// shell-joins argv the way bash expects (no quoting is attempted:
/// every gate argv is a fixed word list).
fn shell_join(argv: &[&str]) -> String {
    argv.join(" ")
}

/// Native clippy with the repo's strict lint policy.
pub(crate) async fn clippy(client: &Query) -> eyre::Result<()> {
    let base = rust_src(client).await?;
    logged_exec(
        &base,
        &[
            "cargo",
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )
    .await?;
    Ok(())
}

/// Clippy for the frontend crate on wasm32.
pub(crate) async fn clippy_wasm(client: &Query) -> eyre::Result<()> {
    let base = rust_src(client).await?;
    let base = logged_exec(
        &base,
        &["rustup", "target", "add", "wasm32-unknown-unknown"],
    )
    .await?;
    logged_exec(
        &base,
        &[
            "cargo",
            "clippy",
            "-p",
            "leaflog-frontend",
            "--target",
            "wasm32-unknown-unknown",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )
    .await?;
    Ok(())
}

/// Native test suite.
pub(crate) async fn test(client: &Query) -> eyre::Result<()> {
    let base = rust_src(client).await?;
    logged_exec(&base, &["cargo", "test", "--workspace"]).await?;
    Ok(())
}

/// Downloads the pinned daisyUI bundles into the frontend tree, the
/// Tailwind CLI's build-time plugins (build-time only, never shipped).
/// Port of justfile `tailwind-daisyui`, same shas.
async fn with_daisyui(container: dagger_sdk::Container) -> eyre::Result<dagger_sdk::Container> {
    let dir = "crates/leaflog-frontend/tailwind";
    let script = format!(
        "set -euxo pipefail
         mkdir -p {dir}
         base=\"https://github.com/saadeghi/daisyui/releases/download/v{version}\"
         curl -sfL --retry 3 --retry-all-errors -o {dir}/.daisyui.mjs.tmp \"$base/daisyui.mjs\"
         curl -sfL --retry 3 --retry-all-errors -o {dir}/.daisyui-theme.mjs.tmp \"$base/daisyui-theme.mjs\"
         echo \"{sha_plugin}  {dir}/.daisyui.mjs.tmp\" | sha256sum -c - >/dev/null
         echo \"{sha_theme}  {dir}/.daisyui-theme.mjs.tmp\" | sha256sum -c - >/dev/null
         mv {dir}/.daisyui.mjs.tmp {dir}/daisyui.mjs
         mv {dir}/.daisyui-theme.mjs.tmp {dir}/daisyui-theme.mjs
         echo \"daisyUI v{version} bundles ready (sha256 verified)\"",
        version = "5.7.50",
        sha_plugin = "d69de07c7463bb1f41548e2688f88ee105cdadf9779fce5b3c47b3bfaa6be472",
        sha_theme = "e48a35d8326d650181ca600560e8520cf6b44cf9242bbd9d45825607e641f251",
    );
    Ok(container
        .with_exec(vec!["bash", "-c", &script])
        .sync()
        .await?)
}

/// Builds the tree-shaken ECharts bundle (npm ci from the committed
/// lockfile, esbuild, verify) and returns the repository directory
/// with the built bundle in place, for the trunk build to pick up.
/// Audits the npm tree while it is installed (R10,
/// docs/THREAT-MODEL.md).
async fn echarts_built(client: &Query) -> eyre::Result<dagger_sdk::Container> {
    let node_modules = client.cache_volume("leaflog-echarts-node_modules");
    Ok(stack::node(client)
        .with_directory("/src", source(client))
        .with_workdir("/src/crates/leaflog-frontend/charts")
        .with_mounted_cache(
            "/src/crates/leaflog-frontend/charts/node_modules",
            node_modules,
        )
        .with_exec(vec![
            "bash",
            "-c",
            "npm ci && npm audit --audit-level=moderate && node build.mjs && node verify.mjs",
        ])
        .sync()
        .await?)
}

/// The frontend bundle the backend serves: daisyUI bundles + ECharts
/// build + `trunk build --release`, verified with charts/verify.mjs.
/// Returns the dist directory; `e2e` builds the same thing into a
/// run-local path.
pub(crate) async fn frontend_dist(client: &Query) -> eyre::Result<dagger_sdk::Container> {
    let charts = echarts_built(client).await?;
    let trunked = stack::rust(client)
        .with_directory("/src", charts.directory("/src"))
        .with_workdir("/src")
        .with_exec(vec!["rustup", "target", "add", "wasm32-unknown-unknown"]);
    let trunk = stack::with_tool(trunked, client, stack::trunk()).await?;
    let built = with_daisyui(trunk).await?.with_exec(vec![
        "bash",
        "-c",
        "cd crates/leaflog-frontend && trunk build --release",
    ]);
    // The verifier is a node script; run it where node lives, over the
    // freshly built dist, exactly like `node charts/verify.mjs dist`.
    let verify = stack::node(client)
        .with_directory("/src", built.directory("/src"))
        .with_workdir("/src/crates/leaflog-frontend")
        .with_exec(vec!["node", "charts/verify.mjs", "dist"]);
    Ok(verify.sync().await?)
}

/// `build-frontend`: the gate's frontend build. The built dist stays
/// in the container (nothing exports it — CI builds the shipped image
/// from the Dockerfile, which has its own frontend stage).
pub(crate) async fn build_frontend(client: &Query) -> eyre::Result<()> {
    frontend_dist(client).await?;
    Ok(())
}

/// The pinned wasm-bindgen CLI + Chrome for Testing downloads and the
/// browser-run frontend component tests. Port of justfile
/// `wasm-tools` + `test-wasm`, same versions and shas. Chrome runs
/// rootless-in-container via a wrapper that adds the flags a
/// non-root-less sandbox cannot honour.
pub(crate) async fn test_wasm(client: &Query) -> eyre::Result<()> {
    let dir = source(client);
    let base = rust_src_net(client).await?.with_directory("/src", dir);
    let base = logged_script(
        &base,
        // Headless Chrome's shared-library deps on bookworm (the
        // runner image used to bring these via playwright
        // install-deps; the container must carry its own).
        "apt-get update && apt-get install -y --no-install-recommends \
         libnss3 libnspr4 libatk1.0-0 libatk-bridge2.0-0 libcups2 libdrm2 \
         libxkbcommon0 libxcomposite1 libxdamage1 libxfixes3 libxrandr2 \
         libgbm1 libasound2 libpango-1.0-0 libcairo2 libx11-6 libxcb1 \
         libxext6 libxi6 libxtst6 libglib2.0-0 fonts-liberation \
         && rm -rf /var/lib/apt/lists/*",
    )
    .await?;
    logged_exec(
        &base,
        &["rustup", "target", "add", "wasm32-unknown-unknown"],
    )
    .await?;

    let tools = r#"
set -euxo pipefail
tools="wasm-test-tools"
wb_version="0.2.130"
wb_sha_aarch64="cc8dd8e90aa9111758168d30c63a14b7f0276997d9d60d3e160a1fb5e7d3b919"
wb_sha_x86_64="9687f3bb551b9f66f37ed32a40d7913a00f7962db653054e56857bc306c3227f"
cft_version="158.0.8127.36"
cft_sha_chrome_aarch64="f811b64a50cbc73f94fda7b3f3b3bf62be5d9409b3207e6ead9b61e6706afffe"
cft_sha_chrome_x86_64="dba9cc838e1ce269c33ea68170881127bd15d078fc3ca5891c90802819a4d7c7"
cft_sha_driver_aarch64="cbb268390b87b79ad8543364bbf5cc851b1403a2ce76c2636dfc2fbe8e196b7d"
cft_sha_driver_x86_64="d20e70d69d68c5c983e2526452ed0779fd65dc4ade5d6741f1bb3d0d82754d3a"
case "$(uname -m)" in
    aarch64) arch="aarch64"; libc="gnu"; cft_arch="linux-arm64" ;;
    x86_64)  arch="x86_64";  libc="musl"; cft_arch="linux64" ;;
    *) echo "unsupported architecture: $(uname -m)" >&2; exit 1 ;;
esac
mkdir -p "$tools/bin"
wb_dir="$tools/wasm-bindgen-$wb_version-$arch-unknown-linux-$libc"
if [ ! -x "$wb_dir/wasm-bindgen-test-runner" ]; then
    case "$arch" in
        aarch64) wb_sha="$wb_sha_aarch64" ;;
        x86_64)  wb_sha="$wb_sha_x86_64" ;;
    esac
    tgz="$tools/.wb.tar.gz"
    # -f fails on an HTTP error instead of hashing a 404 body.
    curl -sfL -o "$tgz" "https://github.com/rustwasm/wasm-bindgen/releases/download/$wb_version/wasm-bindgen-$wb_version-$arch-unknown-linux-$libc.tar.gz"
    echo "$wb_sha  $tgz" | sha256sum -c -
    rm -rf "$wb_dir"
    tar -xzf "$tgz" -C "$tools"
    rm -f "$tgz"
fi
for tool in chrome chromedriver; do
    out_dir="$tools/dl/$tool-$cft_arch"
    if [ ! -x "$out_dir/$tool" ]; then
        case "$arch" in
            aarch64) case "$tool" in
                chrome)       tool_sha="$cft_sha_chrome_aarch64" ;;
                chromedriver) tool_sha="$cft_sha_driver_aarch64" ;;
            esac ;;
            x86_64) case "$tool" in
                chrome)       tool_sha="$cft_sha_chrome_x86_64" ;;
                chromedriver) tool_sha="$cft_sha_driver_x86_64" ;;
            esac ;;
        esac
        mkdir -p "$tools/dl/.$tool.tmp"
        zip_name="$tool-$cft_arch.zip"
        zip_path="$tools/dl/.$tool.tmp/$zip_name"
        curl -sfL -o "$zip_path" "https://storage.googleapis.com/chrome-for-testing-public/$cft_version/$cft_arch/$zip_name"
        echo "$tool_sha  $zip_path" | sha256sum -c -
        unzip -oq "$zip_path" -d "$tools/dl/.$tool.tmp"
        rm -rf "$out_dir"
        mv "$tools/dl/.$tool.tmp/$tool-$cft_arch" "$out_dir"
        rm -rf "$tools/dl/.$tool.tmp"
    fi
done
# chromedriver searches its own directory before PATH, so the real
# chrome sits beside the driver — through a wrapper that adds the
# flags a root-in-container chrome needs (the old runner relied on
# playwright's sandbox setup for this).
printf '%s\n' \
  '#!/bin/sh' \
  'here="$(dirname "$(readlink -f "$0")")"' \
  'exec "$here/../dl/chrome-'"$cft_arch"'/chrome" --no-sandbox --disable-dev-shm-usage --disable-gpu "$@"' \
  > "$tools/bin/chrome"
chmod +x "$tools/bin/chrome"
ln -sfn chrome "$tools/bin/google-chrome"
ln -sfn "../../bin/chrome" "$tools/dl/chromedriver-$cft_arch/chrome"
"#;

    let with_tools = base.with_exec(vec!["bash", "-c", tools]).sync().await?;
    logged_script(
        &with_tools,
        "runner=$(find wasm-test-tools -name wasm-bindgen-test-runner -type f | head -1) \
         && driver_dir=$(dirname \"$(find \"$PWD/wasm-test-tools\" -name chromedriver -type f | head -1)\") \
         && export CHROMEDRIVER=\"$driver_dir/chromedriver\" \
         && export PATH=\"$PWD/wasm-test-tools/bin:$driver_dir:$PATH\" \
         && export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=\"$PWD/$runner\" \
         && cargo test -p leaflog-frontend --target wasm32-unknown-unknown",
    )
    .await?;
    Ok(())
}

/// The full gate, in the old `_ci-impl` order (fast checks first,
/// slow builds last) — the release flow's internal pre-publish check
/// (see `release.rs`). CI itself no longer calls this: every step is
/// its own `dagger check` (see .dagger/modules/leaflog-ci), so the
/// engine reports each one's status and timing separately. The e2e
/// check is not part of this aggregate either: it runs through the
/// official playwright module (`dagger check --playwright`), which
/// owns the stack service binding, and CI's release job only starts
/// after that workflow is green.
/// Runs one gate step with a start/ok/fail banner so long runs show
/// life in `dagger check` and workflow logs.
pub(crate) async fn step<T, E: Into<eyre::Report>>(
    name: &str,
    fut: impl std::future::Future<Output = Result<T, E>>,
) -> eyre::Result<T> {
    let started = std::time::Instant::now();
    println!("[gate] {name}: start");
    let result = fut.await;
    match &result {
        Ok(_) => println!("[gate] {name}: ok ({:?})", started.elapsed()),
        Err(_) => println!("[gate] {name}: FAILED ({:?})", started.elapsed()),
    }
    result.map_err(Into::into)
}

pub(crate) async fn gate(client: &Query) -> eyre::Result<()> {
    step("cog-check", crate::audit::cog_check(client)).await?;
    step("fmt", fmt(client)).await?;
    step("clippy", clippy(client)).await?;
    step("clippy-wasm", clippy_wasm(client)).await?;
    step("test", test(client)).await?;
    step("test-wasm", test_wasm(client)).await?;
    step("frontend", build_frontend(client)).await?;
    step(
        "gitleaks",
        crate::audit::gitleaks(client, crate::audit::History::Tip),
    )
    .await?;
    step("cargo-deny", crate::audit::cargo_deny(client)).await?;
    step("prose", crate::audit::lint_prose(client)).await?;
    Ok(())
}
