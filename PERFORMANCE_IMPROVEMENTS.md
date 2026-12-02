# Performance & Memory Optimization Plan

## Quick Wins (Low Risk, High Impact)

### 1. Use Thin LTO Instead of Fat LTO
**File**: `Cargo.toml`  
**Change**: `lto = "fat"` → `lto = "thin"` (already done in CI builds via PKGBUILD/spec)

### 2. Add `Vec::with_capacity` in Hot Paths
**Files**: 
- `src/shell/element/window.rs` - traffic lights vec (already has `Vec::with_capacity(3)`)
- `src/shell/element/stack.rs` - window collections
- `src/backend/kms/surface/mod.rs` - feedback maps

### 3. Pre-size HashMaps — DONE (patch 0011)
**Files**:
- `src/backend/kms/surface/mod.rs` - `feedback: HashMap::with_capacity(2)`
- `src/backend/kms/device.rs` - `pending_format_failures` / `failed_since` with capacity 8

### 4. Use `smallvec` for Small Collections — DONE (patch 0011)
**Candidates**:
- `CosmicStackInternal::windows` (typically 1-5 windows)
- `CosmicWindowInternal` traffic lights (always 3)
- Tab collections (typically <10)

### 5. Buffer Pool for DMA-BUF Imports
**File**: `src/backend/kms/device.rs` - Add buffer reuse pool to avoid repeated allocations

---

## Medium Wins (Requires Careful Testing)

### 6. Lazy Feedback Initialization
**File**: `src/backend/kms/surface/mod.rs`  
Only compute dmabuf feedback when actually requested by client.

### 7. Weak References in Element Tree
**Files**: `src/shell/element/mod.rs`, `src/shell/element/window.rs`  
Some `Arc` references could be `Weak` to break cycles.

### 8. Avoid Unnecessary Clones in Render Loop
**Files**: `src/backend/render/mod.rs`, `src/shell/element/window.rs`  
Use references where possible.

### 9. Texture/Buffer Pooling
**File**: `src/backend/kms/render/`  
Reuse EGL images and GPU buffers instead of create/destroy.

---

## Advanced (Requires Profiling First)

### 10. Profile-Guided Optimization (PGO)
Use `rustup` PGO with representative workloads.

### 11. Custom Allocator
Consider `mimalloc` or `jemalloc` for reduced fragmentation.

### 12. Parallel Rendering
Multi-threaded damage tracking and render element collection.

---

## Implementation Priority

| Priority | Task | Risk | Expected Gain |
|----------|------|------|---------------|
| 1 | Thin LTO (already in CI) | None | 10-20% build time |
| 2 | Pre-size collections | Very Low | 5-10% allocation reduction |
| 3 | smallvec for small fixed-size collections | Low | 5-15% heap reduction |
| 4 | Lazy feedback init | Low | Reduced memory for inactive surfaces |
| 5 | Buffer pooling | Medium | Significant for high-frequency dmabuf |
| 6 | Weak refs in element tree | Low | Break retain cycles |
| 7 | PGO | Low | 5-15% runtime speed |

---

## Specific Code Changes

### Cargo.toml - Already optimized in CI
```toml
# PKGBUILD/spec already do:
# sed 's/lto = "fat"/lto = "thin"/' -i Cargo.toml
# Keep fat LTO for local release builds, thin for CI
```

### src/shell/element/stack.rs
```rust
// windows typically 1-5, use SmallVec
use smallvec::SmallVec;

windows: SmallVec<[CosmicSurface; 4]>,  // inline storage for 4
```

### src/backend/kms/surface/mod.rs
```rust
// Pre-size feedback map (typically 1-2 nodes per surface)
pub feedback: HashMap<DrmNode, SurfaceDmabufFeedback> = HashMap::with_capacity(2);
```

### src/backend/kms/device.rs
```rust
// Pre-size failure tracking
pending_format_failures: HashMap<Format, HashMap<Option<ClientId>, usize>> = HashMap::with_capacity(8),
failed_since: HashMap<Format, Instant> = HashMap::with_capacity(8),
```

### src/shell/element/window.rs
```rust
// Already has: Vec::with_capacity(3)
// Good!
```

---

## Safety Guidelines

1. **No API changes** - internal optimizations only
2. **Preserve semantics** - no behavior changes
3. **Test with** `cargo test --all-features`
4. **Benchmark** with `cargo bench` if available
5. **Profile first** - use `perf` or `tracy` (already integrated)
6. **Incremental** - one change at a time, verify each

---

## Profiling Commands

```bash
# CPU profiling
perf record -g ./target/release/cosmic-comp
perf report

# Memory profiling  
heaptrack ./target/release/cosmic-comp
heaptrack_gui cosmic-comp.heaptrack.gz

# Tracy (built-in)
# Enable with: cargo build --features profile-with-tracy
# Run with tracy profiler connected
```

---

## Monitoring Metrics

Track these before/after:
- **RSS/VRAM** at idle, 10 windows, 50 windows
- **Frame time** (p50, p99) under load
- **Allocation rate** (bytes/sec) in render loop
- **GC pauses** (if any)
- **Startup time** (cold/warm)