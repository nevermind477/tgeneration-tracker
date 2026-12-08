{
  description = "T-Generation Tracker: algocourses/ejudge CLI, daemon and Omarchy widget";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in {
      packages = forAllSystems (pkgs:
        let
          tgen = pkgs.rustPlatform.buildRustPackage {
            pname = "tgen";
            version = "2.0.0-alpha.1";
            src = ../..;
            cargoLock.lockFile = ../../Cargo.lock;
            cargoBuildFlags = [ "-p" "tgen-cli" "-p" "tgen-daemon" ];
            nativeBuildInputs = [ pkgs.pkg-config ];
            buildInputs = pkgs.lib.optionals pkgs.stdenv.isLinux [
              pkgs.dbus
              pkgs.openssl
            ];
            meta = with pkgs.lib; {
              description = "T-Generation Tracker CLI and daemon";
              license = licenses.mit;
              mainProgram = "tgen";
            };
          };
        in {
          tgen = tgen;
          default = tgen;
        });
    };
}
