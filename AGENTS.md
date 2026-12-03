# AGENTS.md

## What this is

A fork of `pop-os/cosmic-comp` (the COSMIC Wayland compositor) carrying macOS-style
traffic-light decorations plus a feature/bug-fix patch stack. It installs under the
same binary name and paths as `cosmic-comp` — a drop-in replacement, so packaging
must keep the provides/conflicts/replaces relationship intact.

`upstream` is `pop-os/cosmic-comp`; fork work happens on `master`.

## Init agnostic

The compositor must work with systemd, elogind (Artix) or no init at all.
There is no hard systemd dependency: `libsystemd` is a pure-Rust crate, the
only C soname needed is `libudev.so.1` (provided by systemd-libs or libudev),
and logind's D-Bus interface (`org.freedesktop.login1`) is provided by both
systemd-logind and elogind. The reference model is the Artix `cosmic-comp`
PKGBUILD: upstream default Cargo features, plain `just install`, no session
files installed by the compositor package.

### Rules — do not regress these

- Keep `default = ["systemd"]` in `Cargo.toml` and keep `--no-default-features`
  out of shipped build recipes. Disabling the feature is fine for ad-hoc
  developer builds, but packaged binaries must keep `sd_notify`, journald and
  logind lid handling available; elogind makes the default feature safe.
- Never add `systemd`, `systemd-libs`, `systemd-sysvcompat` or a `systemctl`
  call as a compositor runtime requirement. Keep the libudev dependency as the
  provider-neutral soname `libudev.so=1-64`, not a literal package name.
- Keep logind access in the zbus proxy (`src/dbus/logind.rs`); do not shell out
  to `loginctl` or `systemctl`. `src/systemd.rs` must keep its `sd_booted()`
  guard so the `systemctl --user import-environment` call is skipped when
  there is no systemd.
- Session management belongs to separate packages: `~/Code/cosmalia-session`
  owns the systemd launcher, desktop entry, user units and environment import;
  the dinit/elogind variant owns the equivalent on systemd-free systems. Do not
  add any of that to this repository's install steps.
- `data/` holds the upstream copies only for source-sync parity. Never install
  `data/cosmic-service`, `data/cosmic-comp.service`, `data/cosmic-session*.target`
  or `data/cosmic.desktop`, and never call `just install-bare-session` from
  packaging — `just install` is the only recipe packages use.
- `BuildRequires: systemd-devel` in the RPM spec is only for libudev headers.
  Treat it as a build-time C-header dependency, not an init dependency.

### Watch for

- A patch that changes `Cargo.toml` features or `justfile` install recipes, or
  adds a systemd unit to `PKGBUILD`/the spec, is almost certainly wrong here.
- Check that packaging installs no session files:

  ```
  grep -R -n -E 'install-bare-session|data/cosmic-(service|comp\.service|session)|wayland-sessions/cosmic\.desktop' \
      PKGBUILD cosmic-comp-traffic.spec flake.nix   # must print nothing
  ```

- Keep the init-free compile path working with `cargo check --no-default-features`,
  even though it is not what packages ship.

## The core invariant: two build paths

- Arch/RPM: clone upstream at an `epoch-*` tag into a clean checkout, then apply
  `patches/series`.
- Nix flake and plain `cargo build`: compile the committed `src/` snapshot, which
  is upstream base + the same series.

A change that lands in only one path silently produces different compositors.
The same rule covers other upstream-derived trees: `cosmic-comp-config/`,
`cosmic-comp-ipc/`, `data/` and `resources/` must match the base *unchanged*, and
root build metadata (`Cargo.toml`, `Cargo.lock`, `build.rs`, `justfile`,
`cargo.just`, `i18n.toml`, `rust-toolchain.toml`, `rustfmt.toml`) must match
base + patches.

## Working rules

- Patches under `patches/common/` are canonical; `src/` is generated from them.
  Keep each patch's comment header: it records the upstream base and the
  reasoning a diff cannot express.
- Regenerate from a worktree at the pinned upstream base with the series applied
  (see `scripts/check-src-sync.sh`) rather than hand-syncing files.
- `patches/series` is the explicit order and has inter-patch dependencies
  documented in its header. Never reorder without rebasing dependent patches;
  every common patch must be listed exactly once.
- `patches/<version>/<name>.patch` replaces a same-named common patch for that
  version; other patches there are appended after the series. The release
  workflow derives this effective list once for packages and release notes —
  don't hand-maintain `PatchN:` declarations in the RPM spec.
- A patch applying cleanly doesn't mean it's still needed: check whether upstream
  already contains the change.
- Footgun: cosmic-config reads `defaults` and `tiling_exception_defaults` as
  *flat files*. Installing them as `<key>/<file>.ron` fails with `EISDIR` and
  silently drops every shortcut, including Alt+Tab. Guarded by check-src-sync.sh.
- Opinionated UX changes stay fork-only; general fixes may be worth upstreaming.

## Before you finish

```
./scripts/check-src-sync.sh      # src/ and metadata match base + series
./scripts/check-patches.sh --fmt # series complete, applies to supported tags
```

These are the CI gates (`validate.yml` and the `patch-sync` job in `ci.yml`).
`just fmt`, `just check` and `just test` mirror the other CI jobs.

## Where to look

- Build/install/CI/packaging details: `README.md`, `PKGBUILD`,
  `cosmic-comp-traffic.spec`, `.github/workflows/`. All packages ship only the
  compositor binary and config data; session units and the desktop file come
  from the session package (`~/Code/cosmalia-session` for systemd, its dinit
  variant for systemd-free systems).
- Upstreaming triage: `UPSTREAM_CONTRIBUTIONS.md`.
- `release-counter` is the single source for Arch `pkgrel` and RPM `Release`;
  bump it only when a rebuild needs to be published (CI rejects a stale value).
