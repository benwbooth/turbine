# DJGPP for Turbine: GCC 12.2 for DOS (andrewwutw/build-djgpp's Linux build,
# patched to run on NixOS), and CWSDPMI, the DPMI host its programs need in
# DOSBox. (nixpkgs' own djgpp doesn't build: its GCC fails to configure.)
# Built by Turbine with `nix build --impure --file djgpp.nix`.
let
  pkgs = (builtins.getFlake "nixpkgs").legacyPackages.${builtins.currentSystem};
in
pkgs.stdenv.mkDerivation {
  pname = "turbine-djgpp";
  version = "12.2.0";
  src = pkgs.fetchurl {
    url = "https://github.com/andrewwutw/build-djgpp/releases/download/v3.4/djgpp-linux64-gcc1220.tar.bz2";
    hash = "sha256-hGTxcBfWqxsrst9O2CNXtb9pLm4rf+434xVjjz1QXwA=";
  };
  cwsdpmi = pkgs.fetchurl {
    url = "http://www.delorie.com/pub/djgpp/current/v2misc/csdpmi7b.zip";
    hash = "sha256-3qzaBIjhzdfEqfMvq0VmKzTA7WstfU0TvAcEG2IASow=";
  };
  nativeBuildInputs = [ pkgs.autoPatchelfHook pkgs.unzip ];
  buildInputs = [ pkgs.stdenv.cc.cc.lib pkgs.zlib pkgs.zstd pkgs.gmp pkgs.mpfr pkgs.libmpc pkgs.flex ];
  dontConfigure = true;
  dontBuild = true;
  dontStrip = true;
  installPhase = ''
    mkdir -p $out
    cp -r ./* $out/
    mkdir -p $out/cwsdpmi
    unzip -q $cwsdpmi -d $out/cwsdpmi
    cp $out/cwsdpmi/bin/CWSDPMI.EXE $out/cwsdpmi/CWSDPMI.EXE
  '';
  # (Its tools look for their own pieces beside them; nothing to fix up.)
  autoPatchelfIgnoreMissingDeps = [ "liblto_plugin.so" ];
}
