//! Pinned tool images.
//!
//! Every binary the pipeline runs is downloaded from a pinned release
//! and checked against a sha256 recorded here, the same discipline the
//! workflows had (R4 in docs/THREAT-MODEL.md): the checksum files are
//! the upstream source, so a version bump means a new hash. Entries
//! marked TOFU were hashed on first use and recorded — upstream ships
//! no checksum file for them.
//!
//! Containers always run on the engine's native architecture (the
//! per-arch design of the image build stays: cross-arch never happens
//! here), so asset selection reads the host arch once.

use eyre::WrapErr;

/// Docker-style arch name the Leaflog Dockerfile expects in TARGETARCH:
/// `amd64` or `aarch64` (its case arms — not Docker's `arm64`).
pub(crate) fn native_target_arch() -> String {
    match std::env::consts::ARCH {
        "x86_64" => "amd64".into(),
        "aarch64" => "aarch64".into(),
        other => panic!("unsupported engine architecture: {other}"),
    }
}

/// uname -m style arch for release assets.
fn asset_arch() -> &'static str {
    std::env::consts::ARCH
}

// --- Pinned releases ------------------------------------------------------

const GITLEAKS_VERSION: &str = "8.30.1";
const GITLEAKS_SHA_AMD64: &str = "551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb";
const GITLEAKS_SHA_ARM64: &str = "e4a487ee7ccd7d3a7f7ec08657610aa3606637dab924210b3aee62570fb4b080";

const VALE_VERSION: &str = "3.26.0";
const VALE_SHA_AMD64: &str = "22aa69a556558e4a9dfc63c17030777383d8d3c48dcdfad655fa98e839d666ed";
const VALE_SHA_ARM64: &str = "3154179f4611140c9af54a8b3bc6a90bc02b73fe6c1f635369604dde0490406d";

const CARGO_DENY_VERSION: &str = "0.20.2";
// TOFU: Embark ships per-asset checksums only in their release notes API.
const CARGO_DENY_SHA_AMD64: &str =
    "9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f";
const CARGO_DENY_SHA_ARM64: &str =
    "995c82be0defc7a025cae49a2aa2644ce8245c9a3318fc4103907c6a285e8c7d";

const COG_VERSION: &str = "7.0.0";
// TOFU hash of cocogitto-7.0.0-x86_64-unknown-linux-musl.tar.gz, as the
// pr-check workflow recorded it; the aarch64-gnu hash was TOFU'd for
// this module (no musl arm release exists upstream).
const COG_SHA_AMD64: &str = "e03938ff2c4c86d71c00c0f3284dbbe95c5ca76fe34a51f33e945c23010d59bb";
const COG_SHA_ARM64: &str = "379949f50c4f8245ef9532913e83f351c048b55e40ebd52ed8a850642c07a753";

const JUST_VERSION: &str = "1.59.0";
const JUST_SHA_AMD64: &str = "409044617b6f06517c1035e55ca38c8c856ff8b650e41bc2aa1ef82d5903a23e";
const JUST_SHA_ARM64: &str = "23871b1702bfd550fb5f901778fd4290ecf2ee034a45a889fbe96d89b188086d";

const TRUNK_VERSION: &str = "0.21.14";
const TRUNK_SHA_AMD64: &str = "f2b4680cd239693a646a2795e4633c625328d7b2a044fbe749fa3a2fe9e7036b";
const TRUNK_SHA_ARM64: &str = "b1d8e60e454f7fc182d9a4d95d1506ffbae947d8ba90f8f6f02da93b60f980f9";

const COSIGN_VERSION: &str = "3.1.6";
// TOFU: sigstore signs each asset, but ships no plain checksum file.
const COSIGN_SHA_AMD64: &str = "318a99ade4156a0c4113aa983b46c0a0830fa7896a096c63121ee47b610a94c6";
const COSIGN_SHA_ARM64: &str = "bbb2ebc765f483cf9fac42da8763dddc2b55b350ee12ea0c44a520a6d6d52334";

const CRANE_VERSION: &str = "0.22.1";
const CRANE_SHA_AMD64: &str = "0ab7a1d6932a213aed964ce97666c3077fe691c8606413674a8b3e0b9ec4cda0";
const CRANE_SHA_ARM64: &str = "898c0cff975f898a33e8c4580bdafb0e7c02c7faa33374e946762f97c4ab7110";

/// The image the Leaflog Dockerfile pins for its own vulnerability scan.
pub(crate) const TRIVY_IMAGE: &str = "aquasec/trivy:0.76.2";
pub(crate) const GHCR_IMAGE: &str = "ghcr.io/purplebooth/leaflog";

fn sha_of(arch: &str, amd64: &'static str, arm64: &'static str) -> &'static str {
    match arch {
        "x86_64" => amd64,
        "aarch64" => arm64,
        other => panic!("unsupported architecture: {other}"),
    }
}

/// OCI platform name for the given Docker-style arch: the index
/// records `linux/amd64` and `linux/arm64` (never aarch64 — the
/// reason the old workflow set TRIVY_PLATFORM explicitly).
pub(crate) fn oci_platform(arch: &str) -> String {
    let garch = if arch == "aarch64" { "arm64" } else { arch };
    format!("linux/{garch}")
}

// --- Base containers ------------------------------------------------------

/// debian:bookworm-slim with the network tools the installers need.
/// Every tool container builds on this, so the apt layer and each
/// pinned download are cached once for the whole pipeline.
pub(crate) fn tool_base(client: &dagger_sdk::Query) -> dagger_sdk::Container {
    client
        .container()
        .from("debian:bookworm-slim")
        .with_exec(vec![
            "bash",
            "-c",
            "apt-get update && apt-get install -y --no-install-recommends \
             ca-certificates curl unzip && rm -rf /var/lib/apt/lists/*",
        ])
}

/// The Rust toolchain the gate runs on. `1-trixie` floats within the
/// major release on purpose: the old weekly cron gate existed to catch
/// `stable` drift, and a floating base image catches it in every run
/// instead of once a week. Trixie (not bookworm) because the pinned
/// wasm-bindgen prebuilt binaries link a newer glibc than bookworm
/// ships.
pub(crate) fn rust(client: &dagger_sdk::Query) -> dagger_sdk::Container {
    client
        .container()
        .from("rust:1-trixie")
        .with_exec(vec![
            "bash",
            "-c",
            "apt-get update && apt-get install -y --no-install-recommends git curl unzip \
             && rm -rf /var/lib/apt/lists/*",
        ])
        // rust-toolchain.toml lists wasm32 as a required target; without
        // this layer every concurrent compile check downloads the target
        // itself, which is slower and flakes under CDN pressure.
        .with_exec(vec!["rustup", "target", "add", "wasm32-unknown-unknown"])
        .with_env_variable("CARGO_TERM_COLOR", "always")
        .with_env_variable("CARGO_NET_RETRY", "5")
}

/// The Node toolchain the e2e suite and the ECharts bundle run on.
pub(crate) fn node(client: &dagger_sdk::Query) -> dagger_sdk::Container {
    client.container().from("node:24-bookworm")
}

// --- Pinned tool installer ------------------------------------------------

/// Whether the release tag carries a `v` prefix (each upstream's own
/// convention: gitleaks/vale/trunk/cosign/crane do, just/cog/
/// cargo-deny don't).
#[derive(Clone, Copy)]
pub(crate) enum TagStyle {
    VPrefixed,
    Plain,
}

/// A pinned GitHub-release binary the pipeline needs.
pub(crate) struct Tool {
    pub(crate) name: &'static str,
    pub(crate) repo: &'static str,
    pub(crate) version: &'static str,
    pub(crate) tag: TagStyle,
    /// Asset file name; receives the host arch (x86_64/aarch64).
    pub(crate) asset: fn(&str) -> String,
    pub(crate) sha: fn(&str) -> &'static str,
    /// Path of the binary inside the archive (some upstreams nest it
    /// in a version or triple directory).
    pub(crate) archive_binary: fn(&str, &str) -> String,
    pub(crate) dest: &'static str,
}

/// Downloads one pinned release asset, verifies its sha256, and drops
/// the extracted binary into its `dest`.
async fn install_github_tool(
    container: &dagger_sdk::Container,
    tool: &Tool,
    arch: &str,
) -> eyre::Result<dagger_sdk::Container> {
    let tag = match tool.tag {
        TagStyle::VPrefixed => format!("v{}", tool.version),
        TagStyle::Plain => tool.version.to_string(),
    };
    let url = format!(
        "https://github.com/{repo}/releases/download/{tag}/{asset}",
        repo = tool.repo,
        asset = (tool.asset)(arch),
    );
    let script = format!(
        "set -euxo pipefail
         curl -sfL --retry 3 --retry-all-errors \"{url}\" -o /tmp/{name}.asset
         echo \"{sha256}  /tmp/{name}.asset\" | sha256sum -c -
         mkdir -p /tmp/{name}x
         case /tmp/{name}.asset in
           *.zip) unzip -oq /tmp/{name}.asset -d /tmp/{name}x ;;
           *) tar -xzf /tmp/{name}.asset -C /tmp/{name}x ;;
         esac
         install -m 0755 \"/tmp/{name}x/{archive_binary}\" \"{dest}\"
         rm -rf /tmp/{name}.asset /tmp/{name}x",
        name = tool.name,
        sha256 = (tool.sha)(arch),
        archive_binary = (tool.archive_binary)(arch, tool.version),
        dest = tool.dest,
    );
    container
        .with_exec(vec!["bash", "-c", &script])
        .sync()
        .await
        .wrap_err_with(|| format!("installing {} {}", tool.name, tool.version))
}

/// Adds a pinned binary from a GitHub release to any container.
pub(crate) async fn with_tool(
    container: dagger_sdk::Container,
    client: &dagger_sdk::Query,
    tool: Tool,
) -> eyre::Result<dagger_sdk::Container> {
    let base = tool_base(client);
    let installed = install_github_tool(&base, &tool, asset_arch()).await?;
    let binary = installed.file(tool.dest);
    Ok(container.with_file(tool.dest, binary))
}

/// cosign ships a raw binary (no archive), which the generic
/// installer's tar/unzip step would mangle; install it directly.
pub(crate) async fn with_raw_tool(
    container: dagger_sdk::Container,
    client: &dagger_sdk::Query,
    tool: Tool,
) -> eyre::Result<dagger_sdk::Container> {
    let base = tool_base(client);
    let arch = asset_arch();
    let asset = (tool.asset)(arch);
    let script = format!(
        "set -euxo pipefail
         curl -sfL --retry 3 --retry-all-errors \\
           \"https://github.com/{repo}/releases/download/v{tag}/{asset}\" -o /tmp/{name}
         echo \"{sha256}  /tmp/{name}\" | sha256sum -c -
         install -m 0755 /tmp/{name} \"{dest}\"
         rm -f /tmp/{name}
         \"$(basename {dest})\" version 2>/dev/null || true",
        repo = tool.repo,
        tag = tool.version,
        asset = asset,
        name = tool.name,
        sha256 = (tool.sha)(arch),
        dest = tool.dest,
    );
    let installed = base
        .with_exec(vec!["bash", "-c", &script])
        .sync()
        .await
        .wrap_err_with(|| format!("installing {}", tool.name))?;
    let binary = installed.file(tool.dest);
    Ok(container.with_file(tool.dest, binary))
}

/// crane's archive nests the binary in `crane/linux_<goarch>/crane`;
/// the generic installer cannot express that, so it gets its own.
pub(crate) async fn with_crane(
    container: dagger_sdk::Container,
    client: &dagger_sdk::Query,
) -> eyre::Result<dagger_sdk::Container> {
    let base = tool_base(client);
    let arch = asset_arch();
    // The release names assets with Go's GOARCH-unaware form: x86_64,
    // not amd64 (renamed around v0.20.1), and ships a flat tarball.
    let asset_arch = if arch == "aarch64" { "arm64" } else { "x86_64" };
    let script = format!(
        "set -euxo pipefail
         # curl's --retry covers transient failures (429 counts),
         # doubling its backoff each attempt; --retry-max-time caps the
         # whole thing at five minutes.
         curl -fL --no-progress-meter --retry 5 --retry-max-time 300 \\
           --retry-all-errors \\
           \"https://github.com/google/go-containerregistry/releases/download/v{version}/go-containerregistry_Linux_{asset_arch}.tar.gz\" \\
           -o /tmp/crane.tar.gz
         echo \"{sha256}  /tmp/crane.tar.gz\" | sha256sum -c -
         mkdir -p /tmp/cranex
         tar -xzf /tmp/crane.tar.gz -C /tmp/cranex 2>/tmp/tar.err \\
           || {{ echo \"tar rc=$?\"; cat /tmp/tar.err; ls -la /tmp; exit 1; }}
         install -m 0755 /tmp/cranex/crane /usr/local/bin/crane
         rm -rf /tmp/crane.tar.gz /tmp/cranex
         crane version",
        version = CRANE_VERSION,
        sha256 = sha_of(arch, CRANE_SHA_AMD64, CRANE_SHA_ARM64),
    );
    let installed = base
        .with_exec(vec!["bash", "-c", &script])
        .sync()
        .await
        .wrap_err("installing crane")?;
    let binary = installed.file("/usr/local/bin/crane");
    Ok(container.with_file("/usr/local/bin/crane", binary))
}

// --- The tool set ---------------------------------------------------------

pub(crate) fn gitleaks() -> Tool {
    Tool {
        name: "gitleaks",
        repo: "gitleaks/gitleaks",
        version: GITLEAKS_VERSION,
        tag: TagStyle::VPrefixed,
        asset: |arch| {
            let a = if arch == "aarch64" { "arm64" } else { "x64" };
            format!("gitleaks_{GITLEAKS_VERSION}_linux_{a}.tar.gz")
        },
        sha: |arch| sha_of(arch, GITLEAKS_SHA_AMD64, GITLEAKS_SHA_ARM64),
        archive_binary: |_, _| "gitleaks".into(),
        dest: "/usr/local/bin/gitleaks",
    }
}

pub(crate) fn cargo_deny() -> Tool {
    Tool {
        name: "cargo-deny",
        repo: "EmbarkStudios/cargo-deny",
        version: CARGO_DENY_VERSION,
        tag: TagStyle::Plain,
        asset: |arch| {
            let triple = if arch == "aarch64" {
                "aarch64-unknown-linux-musl"
            } else {
                "x86_64-unknown-linux-musl"
            };
            format!("cargo-deny-{CARGO_DENY_VERSION}-{triple}.tar.gz")
        },
        sha: |arch| sha_of(arch, CARGO_DENY_SHA_AMD64, CARGO_DENY_SHA_ARM64),
        // The archive unpacks to cargo-deny-<version>-<triple>/cargo-deny.
        archive_binary: |arch, version| {
            let triple = if arch == "aarch64" {
                "aarch64-unknown-linux-musl"
            } else {
                "x86_64-unknown-linux-musl"
            };
            format!("cargo-deny-{version}-{triple}/cargo-deny")
        },
        dest: "/usr/local/bin/cargo-deny",
    }
}

pub(crate) fn cog() -> Tool {
    Tool {
        name: "cog",
        repo: "cocogitto/cocogitto",
        version: COG_VERSION,
        tag: TagStyle::Plain,
        asset: |arch| {
            if arch == "aarch64" {
                format!("cocogitto-{COG_VERSION}-aarch64-unknown-linux-gnu.tar.gz")
            } else {
                format!("cocogitto-{COG_VERSION}-x86_64-unknown-linux-musl.tar.gz")
            }
        },
        sha: |arch| sha_of(arch, COG_SHA_AMD64, COG_SHA_ARM64),
        // Both archives nest the binary in a triple-named directory
        // (the old workflow copied x86_64-unknown-linux-musl/cog out).
        archive_binary: |arch, _version| {
            if arch == "aarch64" {
                "aarch64-unknown-linux-gnu/cog".into()
            } else {
                "x86_64-unknown-linux-musl/cog".into()
            }
        },
        dest: "/usr/local/bin/cog",
    }
}

pub(crate) fn just() -> Tool {
    Tool {
        name: "just",
        repo: "casey/just",
        version: JUST_VERSION,
        tag: TagStyle::Plain,
        asset: |arch| {
            let triple = if arch == "aarch64" {
                "aarch64-unknown-linux-musl"
            } else {
                "x86_64-unknown-linux-musl"
            };
            format!("just-{JUST_VERSION}-{triple}.tar.gz")
        },
        sha: |arch| sha_of(arch, JUST_SHA_AMD64, JUST_SHA_ARM64),
        archive_binary: |_, _| "just".into(),
        dest: "/usr/local/bin/just",
    }
}

pub(crate) fn trunk() -> Tool {
    Tool {
        name: "trunk",
        repo: "trunk-rs/trunk",
        version: TRUNK_VERSION,
        tag: TagStyle::VPrefixed,
        asset: |arch| {
            let triple = if arch == "aarch64" {
                "aarch64-unknown-linux-gnu"
            } else {
                "x86_64-unknown-linux-gnu"
            };
            format!("trunk-{triple}.tar.gz")
        },
        sha: |arch| sha_of(arch, TRUNK_SHA_AMD64, TRUNK_SHA_ARM64),
        archive_binary: |_, _| "trunk".into(),
        dest: "/usr/local/bin/trunk",
    }
}

pub(crate) fn vale() -> Tool {
    Tool {
        name: "vale",
        repo: "errata-ai/vale",
        version: VALE_VERSION,
        tag: TagStyle::VPrefixed,
        asset: |arch| {
            if arch == "aarch64" {
                format!("vale_{VALE_VERSION}_Linux_arm64.tar.gz")
            } else {
                format!("vale_{VALE_VERSION}_Linux_64-bit.tar.gz")
            }
        },
        sha: |arch| sha_of(arch, VALE_SHA_AMD64, VALE_SHA_ARM64),
        archive_binary: |_, _| "vale".into(),
        dest: "/usr/local/bin/vale",
    }
}

pub(crate) fn cosign() -> Tool {
    Tool {
        name: "cosign",
        repo: "sigstore/cosign",
        version: COSIGN_VERSION,
        tag: TagStyle::VPrefixed,
        // cosign names its binaries with Go arch words, not the
        // host arch: cosign-linux-amd64 / cosign-linux-arm64.
        asset: |arch| {
            let garch = if arch == "aarch64" { "arm64" } else { "amd64" };
            format!("cosign-linux-{garch}")
        },
        sha: |arch| sha_of(arch, COSIGN_SHA_AMD64, COSIGN_SHA_ARM64),
        archive_binary: |_, _| String::new(), // raw binary, unused
        dest: "/usr/local/bin/cosign",
    }
}

// crane has no Tool entry: its archive nests the binary in a
// `crane/linux_<goarch>/` directory, which the generic installer
// cannot express — `with_crane` below owns the download instead.
