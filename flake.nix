{
  description = "SiannLink (聲Link) — decoupled low-latency speech-to-speech translator";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          name = "siannlink-dev";

          nativeBuildInputs = with pkgs; [
            rustc
            cargo
            clippy
            rustfmt
            rust-analyzer
            pkg-config
          ];

          buildInputs = with pkgs; [
            libopus
            alsa-lib
            pipewire
            openssl
          ];

          RUST_LOG = "info";
        };
      });
    };
}
