# STALE — do not use

This `debian/` directory is an unmaintained leftover from an upstream
pre-release (`0.1`, Jammy, 2022). It is not built or published by this fork's
CI and is kept only as historical reference.

It is known to be broken against current sources:

- `control` requires `rustc (>= 1.57)`; this tree needs Rust 1.95+ (see
  `rust-toolchain.toml`).
- `rules` calls `just build-vendored` / `just clean-dist`, recipes that no
  longer exist in the current `justfile`.
- It does not apply this fork's patch stack (`patches/series`), so any package
  built from it would be plain upstream `cosmic-comp`, not
  `cosmic-comp-traffic`.

Supported build paths are the Arch PKGBUILD, the Fedora RPM spec, the Nix
flake and plain Cargo — see `README.md`.
