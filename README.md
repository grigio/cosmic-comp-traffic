# cosmic-comp-traffic

![cosmic-comp-traffic improved cosmic-comp](./cosmic-comp-traffic.png)

A fork of [pop-os/cosmic-comp](https://github.com/pop-os/cosmic-comp) that adds
macOS-style traffic-light window decorations (close, minimize and maximize on
the left) plus a set of general fixes and quality-of-life patches.

It is a drop-in replacement for `cosmic-comp`: packages install the same binary
to the same paths and declare `provides`/`conflicts`/`replaces` (or
`obsoletes` on RPM), so installing it removes the stock package.

## Features

The common patch series in `patches/` provides:

- **macOS traffic-light decorations** — close, minimize and maximize buttons
  on server-side window titlebars
- **GTK3/GTK4/libadwaita traffic-light override** — matching window controls
  for client-side decorated GTK apps, kept in sync automatically
- **wlr-foreign-toplevel-management** — lets panels and taskbars such as
  Waybar list and control COSMIC windows
- **Three-finger workspace swipe** — touchpad gesture for switching workspaces
- **Alt+Tab window cycling** — cycles windows within the active workspace
- **wlr-gamma-control** — per-output gamma ramps (e.g. for night-light tools)
- **Live theme reload** — theme edits apply without restarting the compositor
- **Crash fixes** — guard against missing workspace sets when sending frames
  and avoid unwraps when an output is removed
- **Toplevel handle leak fix** — weak references stop closed windows from
  pinning GPU textures
- **DMABUF import feedback fix** — stop advertising formats the compositor
  cannot import and rebuild feedback correctly
- **libdisplay-info 0.4 support** — builds against both 0.3 and 0.4
- **Allocation reductions** — `SmallVec` window stacks and pre-sized DMA-BUF
  maps
- **Build/dev metadata** — pinned Cargo dependencies, a `[profile.rpm]`
  section and `just fmt`/`just check`/`just test` recipes matching CI

`patches/series` defines the order. Every package uses the *effective* patch
list derived from it: entries with a same-named override in
`patches/<version>/` replace the common patch, and any version-only extras are
appended. No version-specific overrides are currently needed. Arch, Fedora and
the published release notes are all generated from that same list, so no patch
is silently omitted.

Supported upstream tags are `epoch-1.12.0` and newer, plus pre-releases built
from upstream master. Support for `epoch-1.11.0` and older was dropped. The
in-tree `src/` snapshot is upstream base `0681eaf6` plus the common series, so
a plain `cargo build` from this repository builds the patched compositor;
`scripts/check-src-sync.sh` (run in CI) keeps that snapshot in sync with the
series.

## Installation

### Arch Linux

Packages are built and published to GitHub Releases for each upstream release.
Install the newest one with the bundled helper (requires `gh`):

```bash
./scripts/install-latest.sh
# or a specific release:
./scripts/install-latest.sh epoch-1.12.0
```

Or download and install manually:

```bash
gh release download -R grigio/cosmic-comp-traffic \
  -p 'cosmic-comp-traffic-[0-9]*.pkg.tar.zst' -D /tmp/cosmic-comp-traffic
sudo pacman -U /tmp/cosmic-comp-traffic/*.pkg.tar.zst
```

The package is called `cosmic-comp-traffic` and installs the compositor binary
and config data (default keybindings and tiling exceptions).

### Fedora

RPM packages are published to GitHub Releases in the same way:

```bash
./scripts/install-latest.sh
# or manually:
gh release download -R grigio/cosmic-comp-traffic \
  -p 'cosmic-comp-traffic-[0-9]*.rpm' -D /tmp/cosmic-comp-traffic
sudo dnf install /tmp/cosmic-comp-traffic/*.rpm
```

The RPM is also named `cosmic-comp-traffic` and installs the same binary and
config files.

All packages ship only the compositor binary and its config data. Session
files (desktop entry, user units and launcher) belong to the session package —
`cosmalia-session` on systemd systems, or its dinit variant on systemd-free
systems. This repository installs no services or session files.

## Init-system support

The compositor works with systemd, elogind or no init at all. `libsystemd` is a
pure-Rust crate, and the only C library required is `libudev.so.1` (provided by
`systemd-libs` on systemd distros or `libudev` on systemd-free ones). Logind's
D-Bus interface (`org.freedesktop.login1`) is provided by either
systemd-logind or elogind.

The default Cargo features include `systemd`, which enables `sd_notify`,
journald logging and logind lid handling. On a fully systemd-free system a
developer build can drop them with `cargo build --release --no-default-features`;
packaged builds keep the default features.

## Building from source

### Prerequisites

- Rust 1.95 (the `rust-toolchain.toml` selects it automatically)
- `just` (optional, for the convenience recipes)
- `pkg-config` and the native libraries for the Wayland/KMS stack:
  `libudev`, `libgbm`/Mesa, `libxkbcommon`, `libwayland`, `libinput`,
  `libseat`, `libdisplay-info`, `libpixman-1`, `fontconfig` and XCB

On Debian/Ubuntu the development packages used by CI are:

```bash
sudo apt-get install libudev-dev libgbm-dev libxkbcommon-dev libegl1-mesa-dev \
  libwayland-dev libinput-dev libdbus-1-dev libsystemd-dev libseat-dev \
  libdisplay-info-dev libpixman-1-dev
```

### Build

```bash
# Release build (uses the committed, already-patched src/ tree)
just build-release
# or without just:
cargo build --release

# Run it
./target/release/cosmic-comp
```

To install the binary and config data system-wide:

```bash
sudo just install
```

`just install` places `cosmic-comp` in `/usr/bin` and the default keybindings
and tiling exceptions in `/usr/share/cosmic`. It does not install session
files; use `install-bare-session` only if you deliberately want the upstream
bare-session files. Pass `rootdir=/some/staging/dir` to stage instead of
installing into `/`.

### Building the Arch package locally

```bash
./scripts/build-local.sh                 # newest upstream tag
./scripts/build-local.sh 1.12.0          # specific upstream version
```

The script applies the patch series to a fresh upstream checkout in a scratch
directory, runs `makepkg` and writes the package and its checksum to `./out/`.
The package release number comes from `release-counter`, the single monotonic
counter shared with the RPM spec and CI.

## GTK3 / GTK4 / libadwaita window controls

The traffic lights above are drawn by the compositor for server-side decorated
windows. GTK3, GTK4 and libadwaita apps draw their own window controls, so the
compositor also installs a matching user-CSS override for them. Only the close,
minimize and maximize controls are restyled. There is no script to run: the
stylesheet and its three hover glyphs are embedded in the binary
(`src/gtk_traffic_lights.rs`) and written to
`~/.config/gtk-4.0/cosmic/traffic-lights/traffic-lights.css` and
`~/.local/share/icons/hicolor/scalable/actions/` at startup. The installer also
links `~/.config/gtk-3.0/cosmic` to the same cosmic CSS directory and points
`~/.config/gtk-4.0/gtk.css` and `~/.config/gtk-3.0/gtk.css` at the generated
`cosmic/dark.css` or `cosmic/light.css` plus the traffic-light rules.

COSMIC's settings daemon rewrites those generated files and replaces `gtk.css`
with a symlink whenever a theme is applied. The compositor watches `gtk.css` and
re-applies the override after a short debounce, so no manual re-run is needed
after a theme change. Filesystem work and the initial install happen on a
background thread, so compositor startup and the event loop never block on
them. If `apply_theme_global` is off, only the window-control rules are imported
and GTK's colours are left alone. A `gtk.css` that is neither COSMIC's symlink
nor managed by cosmic-comp is left untouched with a warning.

To opt out of the managed override entirely, replace `~/.config/gtk-4.0/gtk.css`
with your own regular file that does not start with the managed marker (or a
symlink outside `cosmic/`). The compositor will leave that file untouched.

Chromium-based browsers such as Brave draw their own window buttons with
Chromium Views rather than GTK widgets, so GTK CSS cannot restyle them.

The CSS values (colours, 12px circles, 20px centres, glyphs, inactive grey)
mirror the compositor patch in
`patches/common/0001-macos-traffic-light-decorations.patch`.

## Configuration

The compositor uses COSMIC's standard configuration system. See
[cosmic-comp](https://github.com/pop-os/cosmic-comp) for configuration details.

## Development

```bash
just fmt      # cargo fmt --all -- --check
just check    # cargo clippy --all-features -- -D warnings
just test     # cargo test --all-features
```

Or run the Cargo commands directly. The test suite needs `libseat`; CI builds
and installs upstream `seatd` 0.9.1 with `-Dlibseat-builtin=enabled` before
running `cargo test --all-features`.

### Patch maintenance

Run the validation scripts before sending changes:

```bash
./scripts/check-src-sync.sh      # src/ and metadata match base + series
./scripts/check-patches.sh --fmt # series complete and applies to supported tags
```

`scripts/check-patches.sh` accepts `--offline` to skip fetching upstream tags,
`--ref <rev>` to test an arbitrary ref, `--include-rc` to include fork
pre-release tags and explicit tags such as `epoch-1.12.0`.

When the supported upstream epoch changes, update the default version in the
packaging metadata (`PKGBUILD`, `cosmic-comp-traffic.spec`) and the source base
used by `scripts/check-src-sync.sh`; the sync check fails if they disagree. Bump
`release-counter` only when a rebuild needs to be published. CI rejects a
rebuild unless the counter is greater than the highest published build.

### CI

- **patch-sync** — `scripts/check-src-sync.sh` verifies `src/` matches the
  common series and metadata is consistent
- **patches** — `scripts/check-patches.sh --fmt` checks the series applies to
  every supported tag
- **format** — `cargo fmt --all -- --check`
- **clippy-check** — `cargo clippy --all-features -- -D warnings`
- **check-features** — `cargo check` with `--no-default-features`, `debug`,
  `profile-with-tracy` and `profile-with-tracy-gpu`
- **test** — `cargo test --all-features`

Releases are built by the release workflow for Arch and Fedora RPM. It derives
the effective patch list once, rewrites the RPM spec's `PatchN:` declarations
and `git apply` lines from it, and uses that same list for the release notes.
Pre-release builds require the tag `epoch-X.Y.Z-rc.N` and a `source_ref`; the
workflow checks the common series against that ref first.

## Upstream

This fork tracks [pop-os/cosmic-comp](https://github.com/pop-os/cosmic-comp).
Patches are maintained in `patches/` and applied during package builds; the
in-tree `src/` tree is regenerated from the upstream base with the same series.

## License

GPL-3.0-only — see [LICENSE](LICENSE).

Based on COSMIC Comp by System76/Pop!_OS, licensed under GPL-3.0-only.
