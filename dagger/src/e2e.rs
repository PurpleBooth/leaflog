//! Builds and boot-checks the e2e stack, then ships its pieces to the
//! pipeline-binary container so main.dang's `e2eBase` can bake them
//! into the official playwright module's `base-ctr` image. At run
//! time the stack is started — and torn down — by Playwright's own
//! `webServer` config through the committed `e2e/stack.sh`, so nothing
//! here becomes a service; the run is a plain build + smoke check.

use crate::{gate, source, stack};
use dagger_sdk::Query;

/// Where the stack artifacts land inside the pipeline-binary
/// container; main.dang reads the directory back.
pub(crate) const STACK_EXPORT_DIR: &str = "/stackout";

/// Build the e2e stack artifacts and export them for main.dang.
pub(crate) async fn e2e_stack(client: &Query) -> eyre::Result<()> {
    let caches = crate::cargo_caches(client);

    // One build container compiles both binaries; layers cache.
    let build = crate::gate::step("e2e-stack binaries", async {
        stack::rust(client)
            .with_directory("/src", source(client))
            .with_workdir("/src")
            .with_mounted_cache("/usr/local/cargo/registry", caches[0].clone())
            .with_mounted_cache("/src/target", caches[1].clone())
            .with_env_variable("CARGO_TARGET_DIR", "/src/target")
            .with_exec(vec![
                "bash",
                "-c",
                // Copy the binaries to /out: reads from the mounted
                // cache volume die with "cannot retrieve path from
                // cache" once the exec finishes; plain layers don't.
                "cargo build -p mock-ha && cargo build -p leaflog-backend --no-default-features && mkdir -p /out && cp /src/target/debug/mock-ha /src/target/debug/leaflog-backend /out/",
            ])
            .sync()
            .await
    })
    .await?;

    // Build the throwaway dist into a run-local path — never the
    // shared source dist — and verify it, like the recipe's
    // `trunk build --release --dist "$work/dist"` + verify.mjs.
    let dist_dir = crate::gate::step("e2e-stack dist", async {
        gate::frontend_dist(client)
            .await
            .map(|dist| dist.directory("/src/crates/leaflog-frontend/dist"))
    })
    .await?;

    // Boot check: run the very script Playwright will run at test
    // time, against the real dist, inside the build container. The
    // exit code is parked in a file — a failed exec would poison file
    // reads through the engine — and the script's log is read back on
    // failure, the only way to see why the servers did not come up.
    let verify = build
        .with_directory("/srv/dist", dist_dir.clone())
        .with_exec(vec![
            "bash", "-c",
            "E2E_HOLD=0 bash e2e/stack.sh > /e2e-stack.log 2>&1; echo $? > /e2e-exit",
        ]);
    crate::gate::step("e2e-stack boot check", async {
        verify.sync().await?;
        let code = verify
            .file("/e2e-exit")
            .contents()
            .await?
            .trim()
            .to_string();
        if code != "0" {
            let log = verify
                .file("/e2e-stack.log")
                .contents()
                .await
                .unwrap_or_else(|_| "<log unreadable>".into());
            eyre::bail!("e2e stack boot check exited {code}\n--- stack.sh log ---\n{log}");
        }
        Ok(())
    })
    .await?;

    // Ship the artifacts; main.dang's e2eBase bakes them into the
    // playwright module's base image at /stack and /srv/dist, the
    // paths e2e/stack.sh checks for first.
    crate::gate::step("e2e-stack export", async {
        client
            .host()
            .directory(STACK_EXPORT_DIR)
            .with_file("mock-ha", build.file("/out/mock-ha"))
            .with_file(
                "leaflog-backend",
                build.file("/out/leaflog-backend"),
            )
            .with_directory("dist", dist_dir)
            .export(STACK_EXPORT_DIR)
            .await
    })
    .await?;
    Ok(())
}
