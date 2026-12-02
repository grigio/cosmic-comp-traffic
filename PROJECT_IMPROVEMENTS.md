# Project Improvements for cosmic-comp-traffic

This document tracks internal improvements to the fork itself (not upstream contributions).

---

## High Priority

### 1. Split Traffic-Light Patch for Partial Upstreaming
**Current**: Patch #1 (`0001-macos-traffic-light-decorations.patch`) includes both:
- Traffic-light button rendering (opinionated, stays in fork)
- Focus ring shader improvements (general quality fix, could go upstream)

**Action**: Split into two patches:
- `0001-traffic-light-decorations.patch` - Fork-only
- `0001-focus-ring-shader-improvements.patch` - Upstreamable

**Files**: `src/backend/render/mod.rs`, `src/backend/render/shaders/rounded_outline.frag`

### 2. Add CHANGELOG.md
Document each release with:
- Upstream version tracked
- Patches added/removed/updated
- Notable bug fixes
- Breaking changes (if any)

### 3. Document release-counter Workflow
Add to README or CONTRIBUTING.md:
- Purpose: Single source of truth for Arch `pkgrel` / RPM `Release`
- When to bump: Rebuild without version change
- CI enforcement: Must exceed highest published build
- Relation to `pkgrel`/`Release` in packaging

---

## Medium Priority

### 4. Automate Patch Rebasing
Create `scripts/rebase-patches.sh`:
```bash
#!/usr/bin/env bash
# Rebase all patches in patches/common/ onto latest upstream/master
# Usage: ./scripts/rebase-patches.sh [upstream-commit]
```

**Approach**:
- Use `git format-patch` or `git rebase --onto` with patch-stack tooling
- Validate with `scripts/check-patches.sh` after rebase
- Update `flake.lock` and `cargoVendorHash.nix` if Cargo.lock changes

### 5. Add aarch64 CI Builds
**Current**: Flake supports `aarch64-linux` but CI only builds `x86_64`

**Action**: Add GitHub Actions ARM64 runners (available on GitHub) or cross-compile

**Files**: `.github/workflows/release.yml`, `.github/workflows/ci.yml`

### 6. GTK4 CSS: Theme Change Hook
**Current**: `scripts/install-gtk4-traffic-lights.sh` must be re-run after COSMIC theme changes

**Improvement**: Add systemd user service or COSMIC config hook to auto-reapply

**Options**:
- `cosmic-theme-changed` D-Bus signal listener
- systemd path unit watching `~/.config/gtk-4.0/cosmic/dark.css`
- Documentation: "Re-run after theme change"

### 7. Document Just Tasks
Add to README:
```bash
just fmt        # cargo fmt --all -- --check
just clippy     # cargo clippy --all-features -- -D warnings
just test       # cargo test --all-features
just build      # cargo build --release
just check      # cargo check --all-features
```

### 8. Pre-release Versioning Documentation
Document the `epoch-X.Y.Z-rc.N` workflow:
- Tag format: `epoch-1.12.0-rc.1`
- Arch `pkgver`: `1.12.0.rc1`
- RPM `Version`: `1.12.0~rc1`
- Built from `source_ref` (commit/branch)
- GitHub release marked as pre-release

---

## Low Priority / Nice to Have

### 9. Nix Flake: Pin Upstream Commit
**Current**: Flake builds from in-tree `src/` (synced via `check-src-sync.sh`)

**Improvement**: Fetch upstream at known commit, apply patches in-Nix for reproducibility:
```nix
src = pkgs.runCommand "cosmic-comp-patched" { ... } ''
  git clone https://github.com/pop-os/cosmic-comp upstream
  cd upstream
  git checkout <pinned-commit>
  for patch in ../patches/common/*.patch; do
    git apply --whitespace=nowarn -p1 "$patch"
  done
  cp -r . $out
'';
```

### 10. Add Patch Coverage Metrics
Track in CI:
- Number of patches applied
- Lines changed vs upstream
- Which patches are bug fixes vs features
- Upstream PR status for each

### 11. Dependency Update Automation
Add Dependabot or Renovate for:
- Rust dependencies (Cargo.toml)
- Nixpkgs inputs (flake.nix)
- GitHub Actions versions

### 12. Benchmark Suite
Add performance benchmarks for:
- Compositor startup time
- Window open/close latency
- VRAM usage over time (validate leak fixes)
- DMA-BUF import throughput

---

## Completed

- [x] **VRAM leak fix submitted upstream** (PR #3160)
- [x] **UPSTREAM_CONTRIBUTIONS.md** created
- [x] **Patch analysis completed** (all 10 patches categorized)

---

## Maintenance Notes

### When Upstream Releases New Version
1. Update `MIN_VERSION` in `.github/workflows/release.yml`
2. Run `./scripts/check-patches.sh` against new tag
3. Update `nixpkgs.toml` version
4. Update `rust-toolchain.toml` if needed
5. Regenerate `flake.lock` and `cargoVendorHash.nix`
6. Bump `release-counter` for rebuild

### When Applying Upstream Changes
1. Fetch upstream master
2. Run `./scripts/check-src-sync.sh` to verify sync
3. If patches fail, update them in `patches/common/`
4. Run `./scripts/check-patches.sh --fmt` to verify
5. Commit updated `src/` and patches together

### Version-Specific Patches
- No `patches/<version>/` overrides currently exist (1.11.0 archive removed)
- Current `MIN_VERSION: 1.12.0` means no version-specific patches needed
- If needed in future: `patches/<version>/<patch-name>.patch` overrides common
