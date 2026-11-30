{
  description = "fsr: a Markdown task runner. Write the task once; people and agents both run it.";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      manifest = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package;
    in
    {
      packages = forAll (pkgs: rec {
        fsr = pkgs.rustPlatform.buildRustPackage {
          pname = "fsr";
          version = manifest.version;
          src = pkgs.lib.cleanSourceWith {
            src = ./.;
            # The website, the coverage report and the npm launcher are not part of the binary.
            filter = path: type:
              let rel = pkgs.lib.removePrefix (toString ./. + "/") (toString path);
              in !(pkgs.lib.hasPrefix "website" rel || pkgs.lib.hasPrefix "coverage" rel || pkgs.lib.hasPrefix "npm" rel);
          };
          cargoLock.lockFile = ./Cargo.lock;
          # The integration tests start node, git and a terminal; the build sandbox has none of them.
          doCheck = false;
          meta = {
            description = manifest.description;
            homepage = "https://fscr.one";
            license = pkgs.lib.licenses.mit;
            mainProgram = "fsr";
          };
        };
        default = fsr;
      });

      apps = forAll (pkgs: rec {
        fsr = {
          type = "app";
          program = "${self.packages.${pkgs.system}.fsr}/bin/fsr";
        };
        default = fsr;
      });

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc rustfmt clippy nodejs ];
        };
      });
    };
}
