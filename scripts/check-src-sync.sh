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
if [[ -n $version ]] && git rev-parse --verify --quiet "refs/tags/epoch-$version^{commit}" >/dev/null; then
  base_commit=$(git rev-parse "$base^{commit}")
  tag_commit=$(git rev-parse "epoch-$version^{commit}")
  if [[ $base_commit != "$tag_commit" ]]; then
    echo "warning: src base $base is not the epoch-$version tag ($tag_commit)" >&2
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

if (( status != 0 )); then
  echo "Regenerate the tree from upstream $base with the patch series applied." >&2
  exit 1
fi

echo "tree is in sync with patches/series"
