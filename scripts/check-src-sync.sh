#!/usr/bin/env bash
# Verify that the in-tree `src/` snapshot is exactly upstream base + patches/series.
#
# The PKGBUILD/RPM builds apply the series to a fresh upstream checkout, while
# the Nix flake and plain `cargo build` use the committed `src/` tree. If the
# two drift apart, those build paths silently produce different compositors.
set -euo pipefail

repo_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo_dir"

base=${SRC_SYNC_BASE:-0681eaf6}
if ! git rev-parse --verify --quiet "${base}^{commit}" >/dev/null; then
  # CI checkouts only contain the fork's history, not the upstream base commit.
  echo "fetching source base $base from upstream"
  # Fetch by branch name: GitHub does not allow fetching an arbitrary SHA.
  if ! git fetch --quiet --no-tags \
      "${UPSTREAM_URL:-https://github.com/pop-os/cosmic-comp.git}" master; then
    echo "failed to fetch upstream master for source base $base" >&2
    exit 1
  fi
  if ! git cat-file -e "${base}^{commit}" 2>/dev/null; then
    echo "source base $base is not in upstream master history" >&2
    exit 1
  fi
fi

status=0

# Packaging metadata must agree on the tracked upstream epoch.
version=$(sed -n 's/^[[:space:]]*version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' nixpkgs.toml | head -n 1)
# The ${...} in the sed expression below is a literal PKGBUILD pattern, not a shell expansion.
# shellcheck disable=SC2016
pkgver_default=$(sed -n 's/^pkgver=${COSMIC_COMP_VERSION:-\([^}]*\)}.*/\1/p' PKGBUILD | head -n 1)
if [[ -z $version || $version != "$pkgver_default" ]]; then
  echo "ERROR: nixpkgs.toml version ($version) and PKGBUILD default pkgver ($pkgver_default) disagree" >&2
  status=1
fi
# The RPM spec keeps a literal default because rpmbuild cannot read nixpkgs.toml.
spec_version=$(sed -n 's/^%{!?version: %define version \([^}]*\)}.*/\1/p' cosmic-comp-traffic.spec | head -n 1)
if [[ -n $version && -n $spec_version && $version != "$spec_version" ]]; then
  echo "ERROR: nixpkgs.toml version ($version) and RPM spec default ($spec_version) disagree" >&2
  status=1
fi
if [[ -n $version ]] && git rev-parse --verify --quiet "refs/tags/epoch-$version^{commit}" >/dev/null; then
  base_commit=$(git rev-parse "$base^{commit}")
  tag_commit=$(git rev-parse "epoch-$version^{commit}")
  if [[ $base_commit != "$tag_commit" ]]; then
    echo "ERROR: src base $base is not the epoch-$version tag ($tag_commit)" >&2
    status=1
  fi
fi

work=$(mktemp -d)
trap 'git worktree remove --force "$work" >/dev/null 2>&1 || true; rm -rf "$work"' EXIT

git worktree add --detach --quiet "$work" "$base"
(
  cd "$work"
  while IFS= read -r name || [[ -n $name ]]; do
    name=${name%%#*}
    name=${name//[[:space:]]/}
    [[ -z $name ]] && continue
    git apply --whitespace=nowarn -p1 "$repo_dir/patches/common/$name"
  done < "$repo_dir/patches/series"
)

# makepkg clones upstream into src/cosmic-comp when run in place; ignore it.
if ! diff -qr -x cosmic-comp "$work/src" "$repo_dir/src"; then
  echo "ERROR: src/ is out of sync with patches/series" >&2
  status=1
fi

# These directories are not touched by any patch and must match the base.
for dir in cosmic-comp-config cosmic-comp-ipc data resources; do
  if ! diff -qr "$work/$dir" "$repo_dir/$dir"; then
    echo "ERROR: $dir is out of sync with upstream $base" >&2
    status=1
  fi
done

# The RPM spec rewrites its declarations in CI, but a plain `rpmbuild -ba`
# uses the static list, so it must still match the series.
mapfile -t spec_patches < <(sed -n 's/^Patch[0-9]*:[[:space:]]*\([^[:space:]]*\).*/\1/p' cosmic-comp-traffic.spec)
mapfile -t series_patches < <(while IFS= read -r name || [[ -n $name ]]; do
  name=${name%%#*}; name=${name//[[:space:]]/}
  [[ -n $name ]] && printf '%s\n' "$name"
done < patches/series)
if [[ ${spec_patches[*]:-} != "${series_patches[*]:-}" ]]; then
  echo "ERROR: RPM spec PatchN list does not match patches/series" >&2
  echo "  spec:   ${spec_patches[*]:-}" >&2
  echo "  series: ${series_patches[*]:-}" >&2
  status=1
fi

# The spec declares patches and also applies them by explicit filename; keep
# the application block from drifting away from the declarations.
mapfile -t spec_apply < <(sed -n \
  '/^# >>> RPM PATCH APPLICATION$/,/^# <<< RPM PATCH APPLICATION$/ {
     s|^git apply .*/\([^/]*\.patch\)$|\1|p
   }' cosmic-comp-traffic.spec)
if [[ ${spec_apply[*]:-} != "${series_patches[*]:-}" ]]; then
  echo "ERROR: RPM spec patch application list does not match patches/series" >&2
  echo "  spec:   ${spec_apply[*]:-}" >&2
  echo "  series: ${series_patches[*]:-}" >&2
  status=1
fi

# Build metadata consumed by the Nix/Cargo paths. The worktree already has the
# patch stack applied, so this catches drift outside src/ as well.
for file in Cargo.toml Cargo.lock build.rs justfile cargo.just i18n.toml \
            rust-toolchain.toml rustfmt.toml; do
  if ! diff -q "$work/$file" "$repo_dir/$file" >/dev/null; then
    echo "ERROR: $file is out of sync with $base + patches/series" >&2
    status=1
  fi
done

# cosmic-config loads the "defaults" and "tiling_exception_defaults" keys as
# flat files named after the key. Installing <key>/<file>.ron instead makes the
# read fail with EISDIR, leaving every shortcut (including Alt+Tab) unbound.
while IFS='|' read -r file bad; do
  if grep -Fq -- "$bad" "$repo_dir/$file"; then
    echo "ERROR: $file installs defaults into a directory: $bad" >&2
    status=1
  fi
done <<'EOF'
justfile|/ 'defaults' / 'keybindings.ron'
justfile|/ 'tiling_exception_defaults' / 'tiling-exceptions.ron'
cosmic-comp-traffic.spec|/v1/defaults/keybindings.ron
cosmic-comp-traffic.spec|/v1/tiling_exception_defaults/tiling-exceptions.ron
EOF

if (( status != 0 )); then
  echo "Regenerate the tree from upstream $base with the patch series applied." >&2
  exit 1
fi

echo "tree is in sync with patches/series"
