# Maintainer: grigio <grigio.org>
#
# cosmic-comp with the macOS traffic-light decorations patch applied.
# Derived from Arch Linux's official cosmic-comp PKGBUILD.
#
# The version is normally injected by the CI workflow, e.g.
#   COSMIC_COMP_VERSION=1.12.0 makepkg -si
# and defaults to the last version this file was written against.
#
# Patches are applied in this order:
#   patches/common/*.patch      (patches that work for every supported tag)
#   patches/<pkgver>/*.patch    (version-specific extras, if the directory exists)

pkgname=cosmic-comp-traffic
pkgver=${COSMIC_COMP_VERSION:-1.12.0}
# Single monotonic counter shared with the RPM spec and release CI. CI injects
# the value; local builds read the same file so they are never "older" than a
# published package.
pkgrel=${COSMIC_COMP_PKGREL:-$(cat "${startdir:-.}/release-counter")}
[[ $pkgrel =~ ^[0-9]+$ ]] || { echo "invalid pkgrel: $pkgrel" >&2; exit 1; }
epoch=1
pkgdesc='Compositor for the COSMIC desktop environment with macOS-style traffic-light decorations'
arch=(x86_64)
url='https://github.com/grigio/cosmic-comp-traffic'
license=(GPL-3.0-only)
groups=(cosmic)
depends=(
  fontconfig
  libgcc
  glibc
  libdisplay-info
  libseat.so
  libinput
  libxcb
  libxkbcommon
  mesa
  pixman
  # Both Arch (via systemd-libs) and Artix (via libudev) provide this soname;
  # it is the only systemd-libs library cosmic-comp links. The logind D-Bus
  # interface is also provided by elogind on systemd-free systems.
  'libudev.so=1-64'
  wayland
)
makedepends=(
  cargo
  git
  just
  lld
)
# Same binary, same paths as the official package, so it is a drop-in
# replacement: installing this one removes cosmic-comp.
provides=(cosmic-comp)
conflicts=(cosmic-comp)
replaces=(cosmic-comp)
# VCS source without a `#tag=` fragment: makepkg would then demand a checksum,
# and there is one checksum per upstream tag. The exact tag is checked out in
# prepare() instead, which keeps the PKGBUILD usable for any $pkgver.
source=("cosmic-comp::git+https://github.com/pop-os/cosmic-comp.git")
sha256sums=('SKIP')

_apply_patch() {
  local patch=$1
  [[ -e "$patch" ]] || return 0
  msg2 "Applying $(basename "$patch")"
  git apply --whitespace=nowarn -p1 "$patch"
}

prepare() {
  cd cosmic-comp

  git fetch --quiet --tags origin
  if [[ -n ${COSMIC_COMP_SOURCE_REF:-} ]]; then
    # Pre-release: build from an upstream commit/branch that has no tag yet.
    msg2 "Checking out upstream ref ${COSMIC_COMP_SOURCE_REF} (pre-release)"
    git checkout --quiet --detach "$COSMIC_COMP_SOURCE_REF"
  else
    git checkout --quiet --detach "epoch-${pkgver}"
  fi

  local applied=0
  local series="$startdir/patches/series"
  local -A ordered=()
  local patches=()
  if [[ -f "$series" ]]; then
    # The series file is the explicit order; scripts/check-patches.sh verifies
    # that it lists every common patch exactly once. A version-specific patch
    # with the same name replaces the common one for this $pkgver.
    local name patch
    while IFS= read -r name || [[ -n "$name" ]]; do
      name=${name%%#*}
      name=${name//[[:space:]]/}
      [[ -z "$name" ]] && continue
      patch="$startdir/patches/common/$name"
      if [[ ! -f "$patch" ]]; then
        error "patches/series lists a missing patch: $name"
        return 1
      fi
      if [[ -f "$startdir/patches/$pkgver/$name" ]]; then
        patch="$startdir/patches/$pkgver/$name"
      fi
      ordered[$name]=1
      patches+=("$patch")
    done < "$series"
  else
    local patch name
    for patch in "$startdir/patches/common"/*.patch; do
      [[ -e "$patch" ]] || continue
      name=$(basename "$patch")
      if [[ -f "$startdir/patches/$pkgver/$name" ]]; then
        patch="$startdir/patches/$pkgver/$name"
      fi
      ordered[$name]=1
      patches+=("$patch")
    done
  fi

  # Version-specific patches not listed in the series are applied afterwards.
  if [[ -d "$startdir/patches/$pkgver" ]]; then
    local patch name
    for patch in "$startdir/patches/$pkgver"/*.patch; do
      [[ -e "$patch" ]] || continue
      name=$(basename "$patch")
      [[ -n ${ordered[$name]:-} ]] && continue
      patches+=("$patch")
    done
  fi

  for patch in "${patches[@]}"; do
    _apply_patch "$patch"
    applied=$((applied + 1))
  done

  if ((applied == 0)); then
    error "No patches found for $pkgver"
    return 1
  fi
  msg2 "Applied $applied patch(es)"

  # Fetch after applying the series: patches can add or switch git
  # dependencies in Cargo.toml/Cargo.lock (e.g. the libdisplay-info fork).
  cargo fetch --locked

  # fat LTO costs a lot of build time for no measurable gain here.
  sed 's/lto = "fat"/lto = "thin"/' -i Cargo.toml
}

build() {
  cd cosmic-comp
  RUSTFLAGS+=" -C link-arg=-fuse-ld=lld"
  # Upstream default features are fine here: libsystemd is a pure-Rust crate
  # and elogind provides the logind API on systemd-free systems.
  just build-release --frozen
}

package() {
  cd cosmic-comp
  # Same file set as the RPM spec: binary and config data only. Session units,
  # the desktop entry and the launcher belong to the session package
  # (cosmalia-session for systemd, its dinit variant for systemd-free systems).
  just rootdir="${pkgdir}" install
}
