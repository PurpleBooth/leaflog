//! Image supply chain: per-arch build, Trivy scan, keyless cosign
//! sign + verify, and the multi-arch index merge — image.yml's build
//! and merge jobs as pipeline functions.
//!
//! The per-arch design stays: containers always build natively (the
//! runner picks the engine arch; cross-arch never happens), so the
//! caller runs `image` once per architecture — once per job in the
//! thin workflow, on each machine. Only the digest flows between the
//! halves: build_arch prints the pushed digest, merge_index takes the
//! ARCH=DIGEST pairs and creates + signs the index.
//!
//! One capability from the old buildx action is NOT reproduced: the
//! automatic SBOM/provenance attestation manifests. Dagger's build
//! produces plain images; `cosign attest` of an SBOM is the honest
//! replacement. The scan itself lives in the leaflog-ci dang module
//! (`syftScan`, via github.com/dagger/alpine) — image.yml exports it
//! and calls `attest-arch` below to attach it.

use eyre::WrapErr;

use crate::stack::GHCR_IMAGE;
use crate::{source, stack};
use dagger_sdk::{BuildArg, DirectoryDockerBuildOptsBuilder, Query};

/// The identity cosign signs as and verifies against: the GitHub OIDC
/// issuer, and this repository's image workflow file at the ref it
/// ran from. Whether a build or a merge ran, one value covers both —
/// both jobs live in image.yml (the release only calls it).
pub(crate) const COSIGN_IDENTITY: &str =
    "https://github.com/PurpleBooth/leaflog/.github/workflows/image.yml";
pub(crate) const COSIGN_ISSUER: &str = "https://token.actions.githubusercontent.com";

/// The GitHub OIDC token cosign exchanges for its signing certificate,
/// and the repo token, both resolved lazily by the engine from the
/// runner's environment (`env://` URIs — the plaintext never crosses
/// this process). Keyless signing only works where the runner issues
/// the OIDC token (the thin workflow must pass both env vars through);
/// a local run has no token and signing fails loudly — that is the
/// intended shape.
fn gh_secret(client: &Query, name: &str) -> eyre::Result<dagger_sdk::Secret> {
    if std::env::var(name).is_err() {
        eyre::bail!("{name} must be set in the environment");
    }
    Ok(client.secret(format!("env://{name}")))
}

/// The runner identity for GHCR auth: the built-in GITHUB_TOKEN is
/// bound to whoever triggered the run.
fn gh_actor() -> String {
    std::env::var("GITHUB_ACTOR").unwrap_or_else(|_| "purplebooth".into())
}

/// The ref the signing certificate will pin: GITHUB_REF on the runner
/// (`refs/tags/v1.2.3`, `refs/heads/main`), never guessed locally.
fn gh_ref() -> eyre::Result<String> {
    std::env::var("GITHUB_REF")
        .map_err(|_| eyre::eyre!("GITHUB_REF must be set: the cosign identity pins it"))
}

/// A cosign container with the OIDC + repo credentials wired in.
async fn cosign_container(client: &Query) -> eyre::Result<dagger_sdk::Container> {
    let oidc_url = std::env::var("ACTIONS_ID_TOKEN_REQUEST_URL")
        .map_err(|_| eyre::eyre!("ACTIONS_ID_TOKEN_REQUEST_URL must be set for keyless signing"))?;
    let container = stack::tool_base(client);
    let signed = stack::with_raw_tool(container, client, stack::cosign()).await?;
    Ok(signed
        .with_secret_variable(
            "ACTIONS_ID_TOKEN_REQUEST_TOKEN",
            gh_secret(client, "ACTIONS_ID_TOKEN_REQUEST_TOKEN")?,
        )
        .with_env_variable("ACTIONS_ID_TOKEN_REQUEST_URL", oidc_url)
        .with_secret_variable("GITHUB_TOKEN", gh_secret(client, "GITHUB_TOKEN")?)
        // cosign talks to GHCR with its own OCI client, which reads
        // the docker config — on the runner the docker/login-action
        // step used to provide it. Bake it here from the secret that
        // is already wired into this container; the token never
        // reaches the buildkit trace.
        .with_exec(vec![
            "bash",
            "-c",
            "mkdir -p /root/.docker && printf '{\"auths\":{\"ghcr.io\":{\"auth\":\"%s\"}}}' \"$(printf 'purplebooth:%s' \"$GITHUB_TOKEN\" | base64 -w0)\" > /root/.docker/config.json",
        ])
        .with_env_variable("COSIGN_IDENTITY", COSIGN_IDENTITY)
        .with_env_variable("COSIGN_ISSUER", COSIGN_ISSUER))
}

/// Builds one architecture's image from the repo Dockerfile, pushes
/// it to `ghcr.io/purplebooth/leaflog-<arch>:<tag>`, scans the pushed
/// digest with Trivy (HIGH/CRITICAL, fixed-only, `.trivyignore`
/// honoured), signs and verifies it keylessly. Returns the digest.
pub(crate) async fn build_arch(client: &Query, arch: &str, tag: &str) -> eyre::Result<String> {
    if arch != "amd64" && arch != "aarch64" {
        eyre::bail!("unsupported arch {arch}: the Dockerfile only knows amd64 and aarch64");
    }
    let repo_dir = source(client);
    // The Dockerfile only knows Docker-style TARGETARCH arms (amd64,
    // aarch64) — the same value the image-tag suffix uses.
    let image = container_from_build(&repo_dir, arch, tag).await?;
    let authed =
        image.with_registry_auth("ghcr.io", gh_actor(), gh_secret(client, "GITHUB_TOKEN")?);
    let pushed = authed.publish(format!("{GHCR_IMAGE}-{arch}:{tag}")).await?;
    let digest = pushed
        .rsplit('@')
        .next()
        .map(str::to_string)
        .filter(|d| d.starts_with("sha256:"))
        .ok_or_else(|| eyre::eyre!("publish did not return a digest ref: {pushed}"))?;
    let arch_image = format!("{GHCR_IMAGE}-{arch}@{digest}");

    scan(client, &arch_image, arch).await?;
    sign_and_verify(client, &arch_image, false).await?;
    Ok(digest)
}

/// The Docker build. Kept as its own step so the arch-image ref and
/// the build stay in one cacheable layer.
async fn container_from_build(
    context: &dagger_sdk::Directory,
    arch: &str,
    tag: &str,
) -> eyre::Result<dagger_sdk::Container> {
    // The Dockerfile pins its own Rust, so the release image never
    // floats with the pipeline's toolchain. It lives in the leaflog
    // packaging directory, not the repository root, but the build
    // context stays the whole checkout — the same shape the
    // build-push-action step had.
    let built = context.docker_build_opts(
        DirectoryDockerBuildOptsBuilder::default()
            .dockerfile("leaflog/Dockerfile")
            .build_args(vec![
                BuildArg {
                    name: "TARGETARCH".into(),
                    value: arch.into(),
                },
                BuildArg {
                    name: "BUILD_VERSION".into(),
                    value: tag.into(),
                },
            ])
            .build()
            .expect("every DirectoryDockerBuildOpts field has a default"),
    );
    Ok(built)
}

/// Trivy scan of the pushed digest — the artifact that gets signed and
/// merged, not the mutable tag. The platform is explicit with the OCI
/// name (`linux/arm64`, not aarch64): trivy matches the platform
/// against the index strictly.
/// Run one GHCR-touching exec with retries, and on final failure
/// surface the exec's stdout/stderr — the dagger trace swallows a
/// failed exec's output, so without this the cause is invisible
/// (the same remedy `sign_and_verify` applies to cosign).
async fn run_ghcr_step(
    container: &dagger_sdk::Container,
    args: Vec<String>,
    label: &str,
) -> eyre::Result<()> {
    let mut last = None;
    for attempt in 1..=3 {
        let exec = container.with_exec(args.clone());
        match exec.sync().await {
            Ok(_) => return Ok(()),
            Err(e) => {
                if attempt < 3 {
                    // 30s rides out a GHCR rate-limit window; curl's
                    // own download retry already proved the pattern.
                    tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                }
                last = Some((e, exec));
            }
        }
    }
    let (e, exec) = last.expect("retry loop ran at least once");
    let stdout = exec.stdout().await.unwrap_or_default();
    let stderr = exec.stderr().await.unwrap_or_default();
    eyre::bail!(
        "{label} failed after retries: {e}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}"
    )
}

async fn scan(client: &Query, image_ref: &str, arch: &str) -> eyre::Result<()> {
    let trivy_db = client.cache_volume("leaflog-trivy-db");
    let ignorefile = source(client).file(".trivyignore");
    client
        .container()
        .from(stack::TRIVY_IMAGE)
        .with_mounted_cache("/tmp/trivy-cache", trivy_db)
        .with_env_variable("TRIVY_CACHE_DIR", "/tmp/trivy-cache")
        .with_env_variable("TRIVY_PLATFORM", stack::oci_platform(arch))
        .with_workdir("/scan")
        .with_file("/scan/.trivyignore", ignorefile)
        .with_exec(vec![
            "trivy",
            "image",
            "--quiet",
            "--scanners",
            "vuln",
            "--severity",
            "HIGH,CRITICAL",
            "--ignore-unfixed",
            "--ignorefile",
            ".trivyignore",
            "--exit-code",
            "1",
            image_ref,
        ])
        .sync()
        .await?;
    Ok(())
}

/// Keyless sign, then verify against the pinned identity, so a broken
/// signing setup fails here instead of at the user's end. `recursive`
/// signs the per-arch manifests inside an index too.
async fn sign_and_verify(client: &Query, image_ref: &str, recursive: bool) -> eyre::Result<()> {
    let refname = gh_ref()?;
    let mut args: Vec<String> = vec!["cosign".into(), "sign".into(), "--yes".into()];
    if recursive {
        args.push("--recursive".into());
    }
    args.push(image_ref.into());
    let signer = cosign_container(client).await?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let sign = signer.with_exec(args.clone());
    if let Err(e) = sign.sync().await {
        // The dagger trace swallows a failed exec's output; surface it.
        let stdout = sign.stdout().await.unwrap_or_default();
        let stderr = sign.stderr().await.unwrap_or_default();
        eyre::bail!("cosign sign failed: {e}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}");
    }

    let identity = format!("{COSIGN_IDENTITY}@{refname}");
    let verify = signer.with_exec(vec![
        "cosign",
        "verify",
        "--certificate-identity",
        &identity,
        "--certificate-oidc-issuer",
        COSIGN_ISSUER,
        image_ref,
    ]);
    if let Err(e) = verify.sync().await {
        let stdout = verify.stdout().await.unwrap_or_default();
        let stderr = verify.stderr().await.unwrap_or_default();
        eyre::bail!(
            "cosign verify failed: {e}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}"
        );
    }
    Ok(())
}

/// Attaches a runner-produced SPDX SBOM file as a cosign attestation
/// on a pushed arch image — the attest half of the pipeline's SBOM
/// flow (the scan half is the dang module's `syftScan`). Kept in the
/// binary because the keyless OIDC exchange runs next to the sign/verify
/// session, sharing its authenticated cosign container.
///
/// GHCR's anonymous pulls answer 429 under load; image.yml retries the
/// scan step (a rate limit clears on its own, a signature failure does
/// not).
pub(crate) async fn attest_arch(
    client: &Query,
    image_ref: &str,
    sbom_path: &std::path::Path,
) -> eyre::Result<()> {
    let contents = tokio::fs::read_to_string(sbom_path).await?;
    let sbom = client
        .directory()
        .with_new_file("/tmp/sbom.spdx.json", contents)
        .file("/tmp/sbom.spdx.json");
    let signer = cosign_container(client).await?;
    signer
        .with_file("/tmp/sbom.spdx.json", sbom)
        .with_exec(vec![
            "cosign",
            "attest",
            "--yes",
            "--type",
            "spdxjson",
            "--predicate",
            "/tmp/sbom.spdx.json",
            image_ref,
        ])
        .sync()
        .await?;
    Ok(())
}

/// Merges per-arch digests into the multi-arch index at
/// `ghcr.io/purplebooth/leaflog:<tag>`, then signs (--recursive: the
/// per-arch manifests are covered too) and verifies it. Returns the
/// index digest. `digests` are `ARCH=DIGEST` pairs, the values
/// `build_arch` printed on each machine.
pub(crate) async fn merge_index(
    client: &Query,
    digests: &[String],
    tag: &str,
) -> eyre::Result<String> {
    if digests.len() < 2 {
        eyre::bail!("merge_index needs both architectures");
    }
    let mut refs = Vec::new();
    for pair in digests {
        let (arch, digest) = pair
            .split_once('=')
            .ok_or_else(|| eyre::eyre!("digest must be ARCH=DIGEST, got {pair}"))?;
        if digest.starts_with("sha256:") {
            refs.push(format!("{}-{arch}@{digest}", crate::stack::GHCR_IMAGE));
        } else {
            refs.push(format!(
                "{}-{arch}@sha256:{digest}",
                crate::stack::GHCR_IMAGE
            ));
        }
    }
    let image_tag = format!("{}:{tag}", crate::stack::GHCR_IMAGE);

    let crane_base = stack::with_crane(stack::tool_base(client), client).await?;
    let crane_auth = crane_base
        .with_secret_variable("GHCR_TOKEN", gh_secret(client, "GITHUB_TOKEN")?)
        .with_env_variable("GHCR_USER", gh_actor());
    crane_auth
        .with_exec(vec![
            "bash",
            "-c",
            "echo \"$GHCR_TOKEN\" | crane auth login ghcr.io -u \"$GHCR_USER\" --password-stdin",
        ])
        .sync()
        .await
        .wrap_err("crane auth login ghcr.io")?;
    // One OCI index from the per-arch manifests — the crane
    // equivalent of `docker buildx imagetools create`. GHCR answers
    // the pull/push with 429 bursts on shared runner IPs and crane
    // has no --retry, so ride out a burst here: re-appending is
    // idempotent (the index is content-addressed).
    let mut args: Vec<String> = vec![
        "crane".into(),
        "index".into(),
        "append".into(),
        "--tag".into(),
        image_tag.clone(),
    ];
    args.extend(refs.iter().cloned());
    run_ghcr_step(&crane_auth, args, "crane index append").await?;
    let index_digest = crane_auth
        .with_exec(vec!["crane", "digest", &image_tag])
        .stdout()
        .await
        .wrap_err("crane digest")?
        .trim()
        .to_string();
    eyre::ensure!(
        index_digest.starts_with("sha256:"),
        "crane digest returned no digest: {index_digest}"
    );

    sign_and_verify(
        client,
        &format!("{}@{index_digest}", crate::stack::GHCR_IMAGE),
        true,
    )
    .await?;
    Ok(index_digest)
}
