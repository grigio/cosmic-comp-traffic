{
  description = "Compositor for the COSMIC desktop environment with traffic-light decorations";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

    parts.url = "github:hercules-ci/flake-parts";
    parts.inputs.nixpkgs-lib.follows = "nixpkgs";

    nix-filter.url = "github:numtide/nix-filter";
  };

  outputs = inputs @ {
    self,
    nixpkgs,
    parts,
    nix-filter,
    ...
  }: let
    # nixpkgs.toml holds the package metadata; the vendor hash has its own
    # file so CI can regenerate just that value without touching the flake.
    config = builtins.fromTOML (builtins.readFile ./nixpkgs.toml);
    cargoVendorHash = import ./cargoVendorHash.nix;
  in
    parts.lib.mkFlake {inherit inputs;} {
      systems = [
        "aarch64-linux"
        "x86_64-linux"
      ];

      perSystem = {
        self',
        lib,
        system,
        ...
      }: let
        # No rust-overlay: nixpkgs' rustc is used for the build and
        # rust-toolchain.toml only pins the toolchain for local cargo builds.
        pkgs = nixpkgs.legacyPackages.${system};

        # Use libdisplay-info_0_3 like nixpkgs cosmic-comp package
        libdisplay-info = pkgs.libdisplay-info_0_3;

        # System dependencies needed at build time for pkg-config
        sysDeps = with pkgs; [
          libdisplay-info
          wayland
          libgbm
          libinput
          pixman
          seatd
          udev
          libxkbcommon
        ];

        # PKG_CONFIG_PATH for libdisplay-info
        libdisplay-info-pkgconfig = builtins.toString (libdisplay-info.outPath + "/lib/pkgconfig");

        # Use rustPlatform.buildRustPackage like nixpkgs cosmic-comp package
        cosmic-comp-traffic = pkgs.rustPlatform.buildRustPackage {
          pname = config.packages.default;
          version = config.package.version;

          src = nix-filter.lib.filter {
            root = ./.;
            include = [
              ./src
              ./cosmic-comp-config
              ./cosmic-comp-ipc
              ./data
              ./resources
              ./i18n.toml
              ./Cargo.toml
              ./Cargo.lock
              ./rust-toolchain.toml
              ./rustfmt.toml
              ./build.rs
              ./justfile
              ./cargo.just
            ];
          };

          cargoHash = cargoVendorHash;

          nativeBuildInputs = with pkgs; [
            pkg-config
            just
          ];

          buildInputs = sysDeps;

          # Set PKG_CONFIG_PATH for cargo build
          preConfigure = ''
            export PKG_CONFIG_PATH="${libdisplay-info-pkgconfig}:$PKG_CONFIG_PATH"
          '';

          # Use just for building
          dontUseJustBuild = true;
          dontUseJustCheck = true;

          justFlags = [
            "--set"
            "prefix"
            (placeholder "out")
            "--set"
            "cargo-target-dir"
            "target/${pkgs.stdenv.hostPlatform.rust.cargoShortTarget}"
          ];

          doCheck = false;
        };
      in {
        apps.cosmic-comp-traffic = {
          type = "app";
          program = lib.getExe' self'.packages.default "cosmic-comp";
        };

        checks.cosmic-comp-traffic = cosmic-comp-traffic;
        packages.default = cosmic-comp-traffic;

        devShells.default = pkgs.mkShell {
          # README documents `nix develop` followed by cargo test/build, so the
          # shell must carry the toolchain, not just the built package.
          buildInputs =
            [cosmic-comp-traffic]
            ++ sysDeps
            ++ (with pkgs; [cargo rustc pkg-config alejandra]);
          LD_LIBRARY_PATH = lib.makeLibraryPath sysDeps;
        };
      };

      # Backs the `programs.cosmic-comp-traffic.enable` snippet in README.md.
      flake.nixosModules.default = {
        config,
        lib,
        pkgs,
        ...
      }: let
        cfg = config.programs.cosmic-comp-traffic;
      in {
        options.programs.cosmic-comp-traffic.enable = lib.mkEnableOption ''
          cosmic-comp with macOS-style traffic-light decorations
        '';
        config = lib.mkIf cfg.enable {
          environment.systemPackages = [self.packages.${pkgs.system}.default];
        };
      };
    };
}
