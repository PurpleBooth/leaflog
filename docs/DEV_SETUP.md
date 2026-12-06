# Development setup

## One-time host setup (Fedora Silverblue)

The toolchain is managed by [Devbox](https://www.jetify.com/devbox),
which needs Nix. Silverblue's immutable root does not provide `/nix`,
so pick **one** of the options below once, manually. This step is
deliberately not automated.

| Option | How | Trade-offs |
|---|---|---|
| Transient root + Nix installer (ostree mode) | `sudo rpm-ostree install ...` is *not* used; instead enter a transient root shell (`sudo /bin/bash` in a `toolbox` or via `podman run --rm -ti --privileged ...`) and run the [Determinate Systems Nix installer](https://github.com/DeterminateSystems/nix-installer) in `ostree` mode | Cleanest integration; survives rebases; slightly unusual install path |
| Fedora `nix` package | `sudo rpm-ostree install nix` (if available in your Fedora release) then enable the daemon | Managed by the OS; may lag Nix upstream; needs a reboot |
| Single-user Nix in a toolbox | `toolbox enter` and run the standard Nix installer there | No host changes at all; Devbox must then also run inside the toolbox |

This development machine already has `/nix` (Determinate Systems
installer), so there is nothing to do here.

Keep **Podman on the host**, outside Devbox; Devbox does not manage
it, and local image builds use it.

## Enter the environment

```sh
cd Leaflog
devbox shell          # installs/pins the toolchain on first run
```

To run a single command from outside the environment, point Devbox at
the repo with `-c`, for example `devbox run -c Leaflog -- just ci`
(this Devbox build has no `--dir` flag).

`devbox.json` pins `rustup` (the Rust version itself comes from
`rust-toolchain.toml`), `just`, `trunk`, `sqlite`, `pkg-config`,
`libiconv`, `cocogitto`, `gitleaks`, `cargo-deny`, `vale` and
`nodejs`. The init hook adds the `wasm32-unknown-unknown` target plus
the clippy and rustfmt components.

## Daily commands

```sh
just dev    # backend + mock Home Assistant + frontend, simulated ingress
just ci     # everything CI checks: fmt, clippy (native+wasm), tests, wasm build
just image  # build the HA app image locally with Podman (native arch by default)
```

## The gate and host memory

The dev host has 14 Gi of RAM and a full `just ci` run peaks hard
enough that two gates running at once were OOM-killed. `just ci`
therefore self-serializes on a host lock (`/tmp/leaflog-fs/ci.lock`,
D084): a second gate simply waits its turn.

Two ways to shoot yourself in the foot with that lock, both learned
the hard way:

- Run the gate as `just ci`. Do not wrap it in an outer `flock` of the
  same file: the gate holds the lock itself, so the outer flock waits
  forever.
- Do not run the gate's sub-recipes (`clippy`, `test`, `e2e`, ...) in
  parallel shells and expect them to be free of each other.

## Testing against a real Home Assistant

`just dev` targets the bundled `mock-ha` by default. To work against a
real Supervisor:

1. Run the app image locally or on your HA host.
2. Inside HA, the Supervisor injects `SUPERVISOR_TOKEN`; there is
   nothing to configure.
3. For a local backend against a real HA instance, set
   `LEAFLOG_ENV=dev`, `SUPERVISOR_TOKEN` and `LEAFLOG_SUPERVISOR_URL`
   in the environment. Never commit those values; `.env` is
   git-ignored.
