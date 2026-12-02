# Upstream Contributions Guide

This document tracks the patches from `cosmic-comp-traffic` that should be contributed upstream to `pop-os/cosmic-comp`.

## Status Summary

| # | Patch | Type | Status | PR Link |
|---|-------|------|--------|---------|
| 1 | macOS traffic-light decorations | Feature | **Won't upstream** (opinionated UX) | N/A |
| 2 | wlr-foreign-toplevel-management | Feature/Protocol | **Candidate** (needs discussion) | TBD |
| 3 | Three-finger workspace swipe | Feature | **Candidate** (small UX tweak) | TBD |
| 4 | Alt-tab window cycling (in-process) | Feature | **Won't upstream** (opinionated UX) | N/A |
| 5 | wlr-gamma-control | Feature/Protocol | **Candidate** (protocol impl) | TBD |
| 6 | Live theme reload | Bug fix | **Ready to submit** | TBD |
| 7 | Send frames missing workspace set | Bug fix | **Ready to submit** | TBD |
| 8 | Output removal without unwrap | Bug fix | **Ready to submit** | TBD |
| 9 | Fix toplevel handle VRAM leak | **Critical bug fix** | **Submitted** | [#3161](https://github.com/pop-os/cosmic-comp/pull/3161) |
| 10 | Fix DMA-BUF import feedback | **Critical bug fix** | **Ready to submit** | TBD |

---

## PR #3161: VRAM/RSS Leak Fix (Submitted)

**Link**: https://github.com/pop-os/cosmic-comp/pull/3161

(Previous PR #3160 was closed to create this more focused version)

**Problem**: Protocol handles (`ZcosmicToplevelHandleV1`) held strong references to windows, keeping `Arc<WindowInner>` and GPU textures alive indefinitely. Caused monotonic VRAM/RSS leak.

**Solution**: 
- Added `Weak` associated type to `Window` trait
- Changed `ToplevelHandleStateInner::window` from `Option<W>` to `Option<W::Weak>`
- Implemented `downgrade()`/`upgrade()` for `CosmicSurface`
- Graceful `None` handling in toplevel management requests

**Files Changed**:
- `src/wayland/handlers/toplevel_info.rs`
- `src/wayland/protocols/toplevel_info.rs`
- `src/wayland/protocols/toplevel_management.rs`

---

## Remaining Bug Fixes to Submit

### Patch #6: Live Theme Reload
**File**: `patches/common/0006-live-theme-reload.patch`

**Problem**: Upstream only reloads theme when dark/light preference flips. Accent colors, frosted flags, and window hints stayed stale until restart.

**Fix**: Compare entire `theme.cosmic()` instead of just `theme_type`.

**Upstream File**: `src/theme.rs`

**Diff**:
```rust
// Before:
if theme.theme_type != new_theme.theme_type {

// After:
if theme.theme_type != new_theme.theme_type
    || state.common.theme.cosmic() != new_theme.cosmic()
```

**PR Title**: `fix: reload theme when any cosmic config value changes`

---

### Patch #7: Send Frames Missing Workspace Set
**File**: `patches/common/0007-send-frames-missing-workspace-set.patch`

**Problem**: A disabled output loses its workspace set, but its surface thread may still have a `SendFrames` command queued. Unwrapping `shell.workspaces.sets.get(output)` would abort the compositor.

**Fix**: Guard with `if let Some(set) = shell.workspaces.sets.get(output)`.

**Upstream File**: `src/state.rs` (in `Common::send_frames`)

**PR Title**: `fix: guard against missing workspace set when sending frames`

---

### Patch #8: Output Removal Without Unwrap
**File**: `patches/common/0008-output-removal-without-unwrap.patch`

**Problem**: Multiple unwrap panics on output removal paths in:
- `Workspaces::active_num`
- `Workspaces::idx_for_handle`
- `Workspaces::len`
- `Shell::find_output_for_surface`
- `Shell::focus_window`
- `Common::send_dmabuf_feedback`

**Fix**: Replace `.unwrap()` with graceful `None` handling and early returns.

**Upstream Files**: `src/shell/mod.rs`, `src/state.rs`

**PR Title**: `fix: handle output removal gracefully without unwrap panics`

---

### Patch #10: DMA-BUF Import Feedback Fix (Critical)
**File**: `patches/common/0010-fix-dmabuf-import-feedback.patch`

**Problem**: Some drivers (notably Intel Xe) report tiled/compressed modifiers in `dmabuf_texture_formats()` that `eglCreateImageKHR` later rejects. Compositor keeps advertising them, clients keep producing unusable buffers, surface thread burns CPU retrying import on every commit.

**Solution**: 
1. Track failed import probes per format and client
2. Blacklist format after 3 failures from 2+ different clients
3. Auto-recover blacklisted formats after 60 seconds (TTL)
4. Filter `usable_formats()` when building DMA-BUF feedback
5. Clear per-surface feedback caches on blacklist changes

**Upstream Files**:
- `src/backend/kms/device.rs` - Add blacklist tracking to `Device`
- `src/backend/kms/mod.rs` - Use `usable_formats()` in feedback, call `maybe_recover_formats()`
- `src/backend/kms/surface/mod.rs` - Filter feedback with failed formats
- `src/lib.rs` - Call `update_default_feedback()` on refresh
- `src/wayland/handlers/dmabuf.rs` - Trigger feedback rebuild on import failure

**PR Title**: `fix: dmabuf import feedback blacklisting with auto-recovery`

**Note**: This is a large patch (~2000 lines). Consider splitting into:
1. Core blacklist mechanism in `Device`
2. Feedback integration in `KmsState`
3. Periodic recovery in refresh loop
4. Surface feedback filtering

---

## Feature Patches (Discussion Needed)

### Patch #2: wlr-foreign-toplevel-management
**File**: `patches/common/0002-wlr-foreign-toplevel-management.patch`

**Adds**: `zwlr_foreign_toplevel_manager_v1` protocol implementation for taskbars/docks (waybar, sfwbar, noctalia, etc.)

**Upstream Status**: Upstream only has `ext-foreign-toplevel-list-v1` (title/app-id only). This adds state (maximized, minimized, activated, fullscreen) and control (activate, close, maximize, minimize, fullscreen).

**Files**: New `src/wayland/protocols/wlr_foreign_toplevel.rs`, modifications to `toplevel_info.rs`, `mod.rs`, `state.rs`

**Discussion Point**: Should this be in cosmic-comp or a separate protocol crate? The protocol is wlr-specific but widely used.

---

### Patch #3: Three-finger Workspace Swipe
**File**: `patches/common/0003-three-finger-workspace-swipe.patch`

**Change**: One-line addition to support 3-finger swipe alongside 4-finger for workspace switching.

**Upstream File**: `src/input/mod.rs`

**Diff**:
```rust
// Before:
3 => None, // TODO: 3 finger gestures
4 => {

// After:
// 3- and 4-finger swipes switch workspaces; both are common defaults
3 | 4 => {
```

**PR Title**: `feat: add 3-finger swipe for workspace switching`

---

### Patch #5: wlr-gamma-control
**File**: `patches/common/0005-wlr-gamma-control.patch`

**Adds**: `wlr-gamma-control-unstable-v1` protocol for night light/redshift clients.

**Files**: New `src/wayland/protocols/gamma_control.rs`, new handler, modifications to `state.rs`, `shell/mod.rs`, `backend/kms/mod.rs`, `handlers/output_power.rs`

**Discussion Point**: Protocol implementation is complete and tested. Night light is a common feature request.

---

## Patches NOT to Upstream

### Patch #1: macOS Traffic-Light Decorations
Opinionated UX change replacing libcosmic header bars with custom canvas-drawn buttons. Not suitable for upstream.

### Patch #4: Alt-Tab Window Cycling (In-Process)
Replaces external switcher UI with in-process cycling. Opinionated UX change.

---

## Submission Priority

1. **High**: #9 (VRAM leak) - **SUBMITTED** as #3160
2. **High**: #10 (DMA-BUF feedback) - Critical for Intel Xe users
3. **High**: #7, #8 (Unwrap guards) - Stability fixes
4. **Medium**: #6 (Theme reload) - Config usability
5. **Medium**: #3 (3-finger swipe) - Small UX improvement
6. **Discussion**: #2 (wlr foreign toplevel), #5 (gamma control) - Protocol additions

---

## How to Submit

For each patch:

1. Create a branch from `upstream/master`
2. Apply the patch (may need manual adaptation for upstream state)
3. Run `cargo check` and `cargo test`
4. Push to fork
5. Create PR with descriptive title and body

Example:
```bash
git fetch upstream
git checkout -b upstream/theme-reload-fix upstream/master
# Apply patch #6 changes manually
cargo check
git push origin upstream/theme-reload-fix
gh pr create --repo pop-os/cosmic-comp --head grigio:upstream/theme-reload-fix --base master \
  --title "fix: reload theme when any cosmic config value changes" \
  --body "..."
```

---

## Notes

- The fork's `patches/common/` directory contains the canonical patches
- `scripts/check-patches.sh` validates patches apply to upstream master
- `scripts/check-src-sync.sh` verifies in-tree `src/` matches upstream + patches
- Version-specific overrides in `patches/<version>/` are for older tags only (1.11.0 archived)
- Current minimum supported version: `epoch-1.12.0` (per `MIN_VERSION` in CI)
