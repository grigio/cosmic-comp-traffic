# AGENTS.md

## What this is

A fork of `pop-os/cosmic-comp` (the COSMIC Wayland compositor) that carries
macOS-style window decorations plus a stack of features and bug fixes. It installs
under the same binary name and paths as `cosmic-comp`, replacing it.

## Source of truth

There are two copies of every change, and they must stay identical:

- `patches/series` + `patches/common/*.patch` — the ordered stack applied by the
  Arch and RPM builds to a fresh upstream checkout.
- `src/` — a committed snapshot of upstream plus that stack, used by the Nix
  flake and plain Cargo builds.

`scripts/check-src-sync.sh` is the authority on whether they agree;
`scripts/check-patches.sh` validates the stack against upstream. Run both after
touching either `src/` or `patches/`.

## Working rules

- Never change only one copy. Either edit `src/` and mirror the change into a
  patch, or edit a patch and regenerate `src/` from it.
- Keep the comment header of a patch: it records the upstream base and the
  reasoning that the diff itself cannot express.
- A patch that applies cleanly is not necessarily still needed. Check whether
  upstream already contains its change before assuming it is current.
- Opinionated UX changes stay fork-only; general fixes may be worth upstreaming.

## Where to look

- Build, install and run instructions, packaging layout, CI jobs: `README.md`.
- Build recipes: `justfile`, `cargo.just`.
- Packaging inputs: `PKGBUILD`, `cosmic-comp-traffic.spec`, `.github/workflows/`.
- Contribution triage: `UPSTREAM_CONTRIBUTIONS.md`.
