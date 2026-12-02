# cargoHash for the nixpkgs.rustPlatform build in flake.nix. Regenerate with
# `nix build .#default` and copy the "got:" sha256 from the fixed-output
# derivation failure; the hash covers Cargo.lock plus the smithay/libcosmic
# git pinned in the 0012-cargo-metadata.patch, so bump it whenever either of
# those changes. Kept in its own file so CI can update just this value.
"sha256-m5CySOlC3lhTSWLGciJdwGnZKd5xL/vyO5KyPHBfhVI="
