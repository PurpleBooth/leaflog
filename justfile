# Leaflog task runner.
#
# Dev-loop recipes stay here — they need a host session (trunk watch,
# podman) or a local checkout. Everything CI checks — fmt, clippy
# (native + wasm), tests, WASM, frontend build, commits, secrets,
# deps, prose, E2E, the release and image flows — runs through Dagger:
# the generic gates via the shared fleet modules wired in dagger.toml
# (`dagger check Rust.fmt Rust.clippy Rust.targets Rust.test Rust.deny
# Cog.check Gitleaks.scan Vale.md Vale.rustComments`) and the
# Leaflog-specific ones via the leaflog-ci module in
# .dagger/modules/leaflog-ci (`dagger check LeaflogCi.depsAudit
# LeaflogCi.frontend LeaflogCi.testWasm LeaflogCi.e2e`, `dagger start`).
# Every tool inside a gate is pinned and checksum-verified.

port := "8099"
mock_port := "8098"
frontend_dir := "crates/leaflog-frontend"
static_dir := frontend_dir / "dist"

# Migration tooling lives in migrate.just: `just migrate new <name>`,
# `just migrate status`, `just migrate apply`, dev-only `just migrate redo`.
mod migrate

# Print the recipes (default target).
default:
    @just --list

# --- Development ---------------------------------------------------------

# Fetch the daisyUI plugin bundles for the Tailwind standalone CLI
# (build-time only, never in the image; no Node anywhere). Not
# vendored (working agreement): pinned release + sha256 gate, same
# pattern as Trunk's own tool downloads. Output dir is gitignored.
daisyui_version := "5.7.50"
daisyui_dir := frontend_dir / "tailwind"
daisyui_sha_daisyui := "d69de07c7463bb1f41548e2688f88ee105cdadf9779fce5b3c47b3bfaa6be472"
daisyui_sha_theme := "e48a35d8326d650181ca600560e8520cf6b44cf9242bbd9d45825607e641f251"

# The ECharts npm project and its built bundle (npm + esbuild,
# tree-shaken to the SVG renderer). Build-time only — Node
# never reaches the image.
echarts_dir := frontend_dir / "charts"

# Download and verify the daisyUI bundles into tailwind/ (idempotent).
tailwind-daisyui:
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p {{daisyui_dir}}
    base="https://github.com/saadeghi/daisyui/releases/download/v{{daisyui_version}}"
    curl -sL -o "{{daisyui_dir}}/.daisyui.mjs.tmp" "$base/daisyui.mjs"
    curl -sL -o "{{daisyui_dir}}/.daisyui-theme.mjs.tmp" "$base/daisyui-theme.mjs"
    echo "{{daisyui_sha_daisyui}}  {{daisyui_dir}}/.daisyui.mjs.tmp" | sha256sum -c - >/dev/null
    echo "{{daisyui_sha_theme}}  {{daisyui_dir}}/.daisyui-theme.mjs.tmp" | sha256sum -c - >/dev/null
    mv "{{daisyui_dir}}/.daisyui.mjs.tmp" "{{daisyui_dir}}/daisyui.mjs"
    mv "{{daisyui_dir}}/.daisyui-theme.mjs.tmp" "{{daisyui_dir}}/daisyui-theme.mjs"
    echo "daisyUI v{{daisyui_version}} bundles ready (sha256 verified)"

# Bundle the tree-shaken ECharts build (SVG renderer) and verify
# it: composition, local-only loading, index.html wiring. npm ci from
# the committed lockfile keeps the build reproducible.
build-echarts:
    #!/usr/bin/env bash
    set -euo pipefail
    command -v npm >/dev/null 2>&1 || {
        echo "npm not found; run inside devbox: devbox run -- just build-echarts" >&2
        exit 1
    }
    (cd {{echarts_dir}} && npm ci && node build.mjs && node verify.mjs)

# Run backend + mock Home Assistant + frontend with simulated ingress.
dev: tailwind-daisyui build-echarts
    #!/usr/bin/env bash
    set -euo pipefail
    prefix="/api/hassio_ingress/dev-${RANDOM}${RANDOM}"
    echo "── Leaflog dev ────────────────────────────────────────────"
    echo "  Ingress URL (looks like real HA ingress):"
    echo "      http://127.0.0.1:{{port}}${prefix}/"
    echo "  Mock Supervisor states:"
    echo "      http://127.0.0.1:{{mock_port}}/core/api/states"
    echo "  Ctrl-C stops everything."
    echo "────────────────────────────────────────────────────────────"
    (cd {{frontend_dir}} && trunk watch) &
    trunk_pid=$!
    cleanup() { kill "$trunk_pid" 2>/dev/null || true; }
    trap cleanup EXIT INT TERM
    MOCK_HA_PORT={{mock_port}} cargo run -p mock-ha --quiet &
    mock_pid=$!
    cleanup() { kill "$trunk_pid" 2>/dev/null || true; kill "$mock_pid" 2>/dev/null || true; }
    trap cleanup EXIT INT TERM
    LEAFLOG_PORT={{port}} \
    LEAFLOG_ENV=dev \
    LEAFLOG_DEV_PREFIX="$prefix" \
    LEAFLOG_STATIC_DIR={{static_dir}} \
    cargo run -p leaflog-backend --quiet --no-default-features

# Install the e2e suite's node dependencies and Playwright's chromium
# (test-time tooling only; Node never enters the shipped image). For
# host-run debugging of the suite — `just e2e` runs it in a container.
# Install Playwright + deps for host-run E2E debugging.
e2e-install:
    #!/usr/bin/env bash
    set -euo pipefail
    command -v npm >/dev/null 2>&1 || {
        echo "npm not found; run inside devbox: devbox run -- just e2e-install" >&2
        exit 1
    }
    (cd e2e && npm ci && npx playwright install chromium)

# Inner loop between full gates: the fast half of ci (formatting
# check, native clippy with the same -D warnings gate, native tests).
# The slow gates (wasm, e2e, prose, secrets, deps, commits) are
# `just ci` now, one container each.
quick: fmt clippy test

# Check formatting.
fmt:
    cargo fmt --all --check

# Clippy for native targets with the strict lint policy.
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# Clippy for the frontend crate on wasm32.
clippy-wasm:
    cargo clippy -p leaflog-frontend --target wasm32-unknown-unknown --all-targets -- -D warnings

# Run all tests.
test:
    cargo test --workspace

# Component-test tooling: pinned wasm-bindgen CLI + Chrome for
# Testing with the matching ChromeDriver, downloaded on first use into
# the gitignored wasm-test-tools/ with the same sha256-gate pattern as
# the daisyUI bundles. Not vendored (working agreement): pinned
# releases, throwaway once extracted.
wasm_bindgen_version := "0.2.130"
# Upstream ships aarch64 for glibc but x86_64 only for musl (0.2.130
# has no x86_64-unknown-linux-gnu asset; the release page 404s).
wasm_bindgen_sha_aarch64 := "cc8dd8e90aa9111758168d30c63a14b7f0276997d9d60d3e160a1fb5e7d3b919"
wasm_bindgen_sha_x86_64 := "9687f3bb551b9f66f37ed32a40d7913a00f7962db653054e56857bc306c3227f"
cft_version := "158.0.8127.36"
cft_sha_chrome_aarch64 := "f811b64a50cbc73f94fda7b3f3b3bf62be5d9409b3207e6ead9b61e6706afffe"
cft_sha_chrome_x86_64 := "dba9cc838e1ce269c33ea68170881127bd15d078fc3ca5891c90802819a4d7c7"
cft_sha_driver_aarch64 := "cbb268390b87b79ad8543364bbf5cc851b1403a2ce76c2636dfc2fbe8e196b7d"
cft_sha_driver_x86_64 := "d20e70d69d68c5c983e2526452ed0779fd65dc4ade5d6741f1bb3d0d82754d3a"
wasm_tools_dir := "wasm-test-tools"

# Download and unpack the wasm-bindgen CLI + Chrome for Testing
# (idempotent). Exits non-zero on any mismatch; the tag has no `v`
# prefix (the `v`-prefixed URL 404s).
wasm-tools:
    #!/usr/bin/env bash
    set -euo pipefail
    case "$(uname -m)" in
        aarch64) arch="aarch64"; libc="gnu"; cft_arch="linux-arm64" ;;
        x86_64)  arch="x86_64";  libc="musl"; cft_arch="linux64" ;;
        *) echo "unsupported architecture: $(uname -m)" >&2; exit 1 ;;
    esac
    # Fresh checkouts have no tools dir at all; the symlinks below
    # need `bin` to exist even when every download is skipped.
    mkdir -p "{{wasm_tools_dir}}/bin"
    wb_dir="{{wasm_tools_dir}}/wasm-bindgen-{{wasm_bindgen_version}}-${arch}-unknown-linux-${libc}"
    if [ ! -x "$wb_dir/wasm-bindgen-test-runner" ]; then
        case "$arch" in
            aarch64) wb_sha="{{wasm_bindgen_sha_aarch64}}" ;;
            x86_64)  wb_sha="{{wasm_bindgen_sha_x86_64}}" ;;
        esac
        mkdir -p "{{wasm_tools_dir}}"
        tgz="{{wasm_tools_dir}}/.wb.tar.gz"
        # `-f` fails on an HTTP error instead of saving the 404 body;
        # without it a missing asset hashes "Not Found" and passes.
        curl -sfL -o "$tgz" "https://github.com/rustwasm/wasm-bindgen/releases/download/{{wasm_bindgen_version}}/wasm-bindgen-{{wasm_bindgen_version}}-${arch}-unknown-linux-${libc}.tar.gz"
        echo "$wb_sha  $tgz" | sha256sum -c -
        rm -rf "$wb_dir"
        tar -xzf "$tgz" -C "{{wasm_tools_dir}}"
        rm -f "$tgz"
    fi
    for tool in chrome chromedriver; do
        out_dir="{{wasm_tools_dir}}/dl/${tool}-${cft_arch}"
        if [ ! -x "$out_dir/$tool" ]; then
            case "$arch" in
                aarch64) case "$tool" in
                    chrome)       tool_sha="{{cft_sha_chrome_aarch64}}" ;;
                    chromedriver) tool_sha="{{cft_sha_driver_aarch64}}" ;;
                esac ;;
                x86_64) case "$tool" in
                    chrome)       tool_sha="{{cft_sha_chrome_x86_64}}" ;;
                    chromedriver) tool_sha="{{cft_sha_driver_x86_64}}" ;;
                esac ;;
            esac
            mkdir -p "{{wasm_tools_dir}}/dl/.${tool}.tmp"
            zip_name="${tool}-${cft_arch}.zip"
            zip_path="{{wasm_tools_dir}}/dl/.${tool}.tmp/${zip_name}"
            curl -sfL -o "$zip_path" "https://storage.googleapis.com/chrome-for-testing-public/{{cft_version}}/${cft_arch}/${zip_name}"
            echo "$tool_sha  $zip_path" | sha256sum -c -
            unzip -oq "$zip_path" -d "{{wasm_tools_dir}}/dl/.${tool}.tmp"
            rm -rf "$out_dir"
            mv "{{wasm_tools_dir}}/dl/.${tool}.tmp/${tool}-${cft_arch}" "$out_dir"
            rm -rf "{{wasm_tools_dir}}/dl/.${tool}.tmp"
        fi
        ln -sfn "../dl/${tool}-${cft_arch}/$tool" "{{wasm_tools_dir}}/bin/$tool"
    done
    ln -sfn "../dl/chrome-${cft_arch}/chrome" "{{wasm_tools_dir}}/bin/google-chrome"
    # chromedriver searches its own directory before PATH and before the
    # hardcoded /opt/google/chrome/chrome that GitHub's runner image
    # ships (a different version than our pin, so the session dies with
    # "only supports Chrome version N"). A link beside the driver wins
    # that search.
    ln -sfn "../chrome-${cft_arch}/chrome" "{{wasm_tools_dir}}/dl/chromedriver-${cft_arch}/chrome"

# Browser-run component tests: compile the frontend for
# wasm32 and run src/component_tests in headless Chrome via the
# wasm-bindgen test runner. Skips with a notice when the pinned
# tools cannot be fetched; CI runs the recipe unconditionally so
# the gate is enforced there.
# Browser-run component tests in headless Chrome.
test-wasm: wasm-tools
    #!/usr/bin/env bash
    set -euo pipefail
    runner=$(find "{{wasm_tools_dir}}" -name wasm-bindgen-test-runner -type f | head -1)
    export PATH="$PWD/{{wasm_tools_dir}}/bin:$PATH"
    export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER="$PWD/$runner"
    cargo test -p leaflog-frontend --target wasm32-unknown-unknown

# Build the frontend bundle (relative public URL, never a baked base).
build-frontend: tailwind-daisyui build-echarts
    cd {{frontend_dir}} && trunk build --release && node charts/verify.mjs dist

# Build the HA app image locally with Podman (native arch by
# default; the Dockerfile only knows amd64 and aarch64). The signed,
# scanned, published CI shape of this is the leaflog-ci module's
# publish-arch / merge-index (what the image workflow calls).
host_arch := `uname -m`
arch := if host_arch == "aarch64" { "aarch64" } else if host_arch == "x86_64" { "amd64" } else { error("unsupported architecture for a local image build: " + host_arch) }
image arch=arch:
    #!/usr/bin/env bash
    set -euo pipefail
    cd {{justfile_directory()}}
    if [ ! -f "{{static_dir}}/index.html" ]; then
        just build-frontend
    fi
    podman build \
        --build-arg TARGETARCH={{arch}} \
        --build-arg BUILD_VERSION=dev \
        -f leaflog/Dockerfile \
        -t "ghcr.io/purplebooth/leaflog-{{arch}}:dev" \
        .
