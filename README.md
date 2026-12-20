# cosmic-comp-traffic

![cosmic-comp-traffic improved cosmic-comp](./cosmic-comp-traffic.png)

A fork of [pop-os/cosmic-comp](https://github.com/pop-os/cosmic-comp) with macOS-style traffic-light window decorations and additional patches.

This is the COSMIC compositor with traffic-light close/minimize/maximize buttons on window decorations, plus several quality-of-life patches.

## Patches Applied

- **macOS traffic-light decorations** - Close/minimize/maximize buttons on window titlebars
- **wlr-foreign-toplevel-management** - Better window management integration
- **Three-finger workspace swipe** - Touchpad gesture for workspace switching
- **Alt-tab window cycling** - Improved window cycling behavior
- **wlr-gamma-control** - Gamma control protocol support
- **Live theme reload** - Theme changes apply without restart
- **Frame callback fixes** - Missing workspace set handling
- **Output removal fixes** - Avoid unwrap panics on output removal
- **Toplevel handle lifetime fixes** - Weak references avoid pinning closed windows and their GPU textures
- **DMABUF import feedback fixes** - Stop advertising formats the compositor cannot import
- **Allocation reductions** - SmallVec window stacks, pre-sized DMA-BUF maps

`patches/series` defines the common patch order. Every build uses the *effective*
list derived from it: series entries with a same-named `patches/<version>/`
override substituted, plus any version-only extras. No version-specific
overrides are currently needed. Arch, RPM and the published release notes are
all generated from that same list, so no patch is silently omitted.

Support for `epoch-1.11.0` and older was dropped: packages are built for
`epoch-1.12.0` and newer tags, plus pre-releases built from upstream master.

The Nix flake and plain `cargo build` use the in-tree `src/` snapshot, which is
kept in sync with the common series by `scripts/check-src-sync.sh` (also run in
CI). To check that the patches apply to every supported tag, run
`./scripts/check-patches.sh` (add `--offline` to skip fetching upstream tags,
`--ref <rev>` to test an arbitrary ref, `--fmt` for formatting and
`--include-rc` for fork rc tags).

## Prerequisites

- Rust toolchain (managed via rust-toolchain.toml)
- System dependencies (see flake.nix or CI for full list)

## Building

### Nix Flake (Recommended)

This repository is a Nix flake. You can build and run it directly:

```bash
# Build from GitHub
nix build github:grigio/cosmic-comp-traffic

# Run the compositor
./result/bin/cosmic-comp
```

Or from a local clone:

```bash
git clone https://github.com/grigio/cosmic-comp-traffic.git
cd cosmic-comp-traffic
nix build .#default
./result/bin/cosmic-comp
```

### Nix DevShell (Development)

```bash
# Enter a shell with all Rust + system dependencies
nix develop

# Inside the shell:
cargo test          # Run tests
cargo build --release  # Build release
./target/release/cosmic-comp  # Run
```

### Cargo (Without Nix)

```bash
# Install system dependencies first (see CI for package list)
# Then:
cargo build --release
./target/release/cosmic-comp
```

The compositor works with systemd, elogind or no init at all. `libsystemd` is
a pure-Rust crate and the only C library needed is `libudev.so.1`; logind's
D-Bus interface can come from systemd-logind or elogind. On a fully
systemd-free system, `cargo build --release --no-default-features` drops the
optional `sd_notify`, journald and logind integration entirely.

## Installation

### Nix Profile

```bash
nix profile add github:grigio/cosmic-comp-traffic
```

### NixOS Module

Add to your `configuration.nix`:

```nix
inputs.cosmic-comp-traffic.url = "github:grigio/cosmic-comp-traffic";

{ config, pkgs, ... }:
{
  programs.cosmic-comp-traffic.enable = true;
}
```

The module adds the package to `environment.systemPackages`. All packaging
paths here are init-agnostic: they ship the compositor binary and its config
data only. The session desktop file, user units and launcher belong to the
session package (`cosmalia-session` for systemd, its dinit variant on
systemd-free systems); no service from this repository is needed to run the
compositor.

### Arch Linux

Packages are built automatically for each upstream release and published to GitHub Releases. Install with:

```bash
# Download latest release
gh release download -R grigio/cosmic-comp-traffic -p 'cosmic-comp-traffic-[0-9]*.pkg.tar.zst' -D /tmp/cosmic-comp-traffic
sudo pacman -U /tmp/cosmic-comp-traffic/*.pkg.tar.zst
```

The package is called `cosmic-comp-traffic`, provides/conflicts/replaces `cosmic-comp`, and installs the compositor binary and config data to the same paths.

### Fedora

RPM packages are also built automatically for each upstream release and published to GitHub Releases. Install with:

```bash
# Download latest release
gh release download -R grigio/cosmic-comp-traffic -p 'cosmic-comp-traffic-[0-9]*.rpm' -D /tmp/cosmic-comp-traffic
sudo dnf install /tmp/cosmic-comp-traffic/*.rpm
```

The package is called `cosmic-comp-traffic`, provides/conflicts/obsoletes `cosmic-comp`, and installs the compositor binary and config data to the same paths.

## Development

### Nix DevShell

```bash
# Enter the development environment
nix develop

# Run tests
cargo test

# Build
cargo build --release

# Run clippy
cargo clippy --all-features -- -D warnings

# Check formatting
cargo fmt --all -- --check
```

### Running Tests

```bash
nix develop --command cargo test
```

### Maintenance

- Bump `[package].version` in `nixpkgs.toml` when the supported upstream epoch
  changes, and regenerate `flake.lock` whenever flake inputs change.

### CI Pipeline

The CI runs:
- **patch-sync** - `scripts/check-src-sync.sh` verifies `src/` matches the common series
- **format** - `cargo fmt --all -- --check`
- **clippy-check** - `cargo clippy --all-features -- -D warnings`
- **check-features** - `cargo check` with various feature combinations
- **test** - `cargo test --all-features` (with libseat built from source)
- **nix-build** - `nix build .#default` (uses the hash in `cargoVendorHash.nix`)

The release workflow computes the effective patch list once and rewrites the
RPM spec's `PatchN:` declarations and `git apply` lines, and the release notes
from it. RPM patches are no longer declared by hand in the spec. Arch `pkgrel` and RPM
`Release` come from the single `release-counter` file (CI fails if it is not
greater than the highest published build); bump that file when a rebuild is
needed. Before building a pre-release from an upstream ref, the workflow also
runs `scripts/check-patches.sh --ref` against that ref.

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
after a theme change. If `apply_theme_global` is off, only the window-control
rules are imported and GTK's colours are left alone. A `gtk.css` that is neither
COSMIC's symlink nor managed by cosmic-comp is left untouched with a warning.

Chromium-based browsers such as Brave draw their own window buttons with
Chromium Views rather than GTK widgets, so GTK CSS cannot restyle them.

The CSS values (colours, 12px circles, 20px centres, glyphs, inactive grey)
mirror the compositor patch in
`patches/common/0001-macos-traffic-light-decorations.patch`.

## Configuration

The compositor uses COSMIC's standard configuration system. See [cosmic-comp](https://github.com/pop-os/cosmic-comp) for configuration details.

## Upstream

This fork tracks [pop-os/cosmic-comp](https://github.com/pop-os/cosmic-comp). Patches are maintained in the `patches/` directory and applied automatically during build.

## License

GPL-3.0-only - see [LICENSE](LICENSE)

Based on COSMIC Comp by System76/Pop!_OS, licensed under GPL-3.0-only.
