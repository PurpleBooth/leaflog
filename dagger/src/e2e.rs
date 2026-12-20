//! Playwright e2e: the built frontend served by the real backend
//! against the mock Home Assistant Supervisor, under a simulated
//! ingress prefix — the justfile `e2e` stack, as Dagger services.
//!
//! Services replace the host stack's fixed ports entirely: the mock
//! listens as hostname `mock-ha`, the backend as `app`, on container-
//! internal port 8080, so parallel runs never collide the way the
//! port-picking host recipe had to. The throwaway database and photos
//! live in the backend's container layer — nothing to clean up.
//!
//! Test URLs stay deterministic through the same fixed prefix the
//! recipe used (`/api/hassio_ingress/e2e`); the Playwright base URL
//! now reads `LEAFLOG_E2E_HOST` so the suite works both here and on a
//! host stack (playwright.config.ts).

use crate::{source, stack};
use dagger_sdk::Query;

/// The backend port *inside* the container network; the suite learns
/// it through `LEAFLOG_E2E_PORT`.
const PORT: &str = "8080";
const PREFIX: &str = "/api/hassio_ingress/e2e";

pub(crate) async fn e2e(client: &Query) -> eyre::Result<()> {
    let caches = crate::cargo_caches(client);

    // One build container compiles both binaries; layers cache.
    let build = stack::rust(client)
        .with_directory("/src", source(client))
        .with_workdir("/src")
        .with_mounted_cache("/usr/local/cargo/registry", caches[0].clone())
        .with_mounted_cache("/src/target", caches[1].clone())
        .with_env_variable("CARGO_TARGET_DIR", "/src/target")
        .with_exec(vec![
            "bash",
            "-c",
            "cargo build -p mock-ha && cargo build -p leaflog-backend --no-default-features",
        ])
        .sync()
        .await?;

    // The mock Supervisor reports no language (MOCK_HA_LANGUAGE="" is
    // "none" in the mock's config response), so the locale chain
    // falls through to the browser locale — the step the German spec
    // forces and the default-English spec pins.
    let mock = build
        .with_exec(vec![
            "bash",
            "-c",
            "MOCK_HA_PORT=8080 MOCK_HA_LANGUAGE='' exec ./target/debug/mock-ha",
        ])
        .sync()
        .await?
        .as_service();

    // Build the throwaway dist into a run-local path — never the
    // shared source dist — and verify it, like the recipe's
    // `trunk build --release --dist "$work/dist"` + verify.mjs.
    let dist = crate::gate::frontend_dist(client).await?;
    let dist_dir = dist.directory("/src/crates/leaflog-frontend/dist");

    // The dev default supervisor URL points at just dev's mock port;
    // the mock here listens on its own hostname, so point the backend
    // at it explicitly or its WS loop dials a dead socket forever.
    let backend_cmd = format!(
        "LEAFLOG_PORT={PORT} LEAFLOG_ENV=dev LEAFLOG_DEV_PREFIX={PREFIX} \
         LEAFLOG_STATIC_DIR=/srv/dist LEAFLOG_DB_PATH=/tmp/leaflog.db \
         LEAFLOG_PHOTOS_DIR=/tmp/photos \
         LEAFLOG_SUPERVISOR_URL=http://mock-ha:{PORT} \
         exec ./target/debug/leaflog-backend"
    );
    let backend = build
        .with_service_binding("mock-ha", mock)
        .with_directory("/srv/dist", dist_dir)
        .with_exec(vec!["bash", "-c", backend_cmd.as_str()])
        .sync()
        .await?
        .as_service();

    let node_modules = client.cache_volume("leaflog-e2e-node_modules");
    let browsers = client.cache_volume("leaflog-playwright-browsers");
    let suite = stack::node(client)
        .with_directory("/src", source(client))
        .with_workdir("/src/e2e")
        .with_mounted_cache("/src/e2e/node_modules", node_modules)
        .with_mounted_cache("/root/.cache/ms-playwright", browsers)
        .with_exec(vec![
            "bash",
            "-c",
            "npm ci && npm audit --audit-level=moderate \
             && npx playwright install --with-deps chromium",
        ])
        .with_service_binding("app", backend)
        .sync()
        .await?;

    // Liveness before the suite: poll /api/health through the
    // ingress prefix. (The old recipe also checked its own backend
    // hadn't died on bind; a bind failure here kills the service, and
    // the health poll never goes green.)
    let health = format!(
        r#"set -euo pipefail
deadline=$(( $(date +%s) + 60 ))
probe() {{
  node -e "fetch('http://app:{PORT}{PREFIX}/api/health').then(r => process.exit(r.ok ? 0 : 1)).catch(() => process.exit(1))"
}}
while ! probe; do
  [ "$(date +%s)" -lt "$deadline" ] || {{ echo "e2e stack did not become healthy" >&2; exit 1; }}
  sleep 0.5
done
LEAFLOG_E2E_PORT={PORT} LEAFLOG_E2E_HOST=app npx playwright test
code=$?
echo "$code" > /tmp/e2e-exit-code
# Exit 0 so this layer stays cacheable; the next exec re-raises the
# suite's own status.
exit 0
"#
    );
    let ran = suite
        .with_exec(vec!["bash", "-c", health.as_str()])
        .sync()
        .await?;
    // Failure artifacts first (the report exists only when the suite
    // failed), then re-raise the suite's exit code.
    let _ = ran
        .directory("/src/e2e/playwright-report")
        .export("e2e/playwright-report")
        .await;
    let _ = ran
        .directory("/src/e2e/test-results")
        .export("e2e/test-results")
        .await;
    ran.with_exec(vec!["bash", "-c", "exit \"$(cat /tmp/e2e-exit-code)\""])
        .sync()
        .await?;
    Ok(())
}
