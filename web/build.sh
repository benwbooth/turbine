#!/usr/bin/env bash
# Build the web front end into web/dist (served by `turbine serve`).
# Needs the wasm32-unknown-unknown target and wasm-bindgen-cli (both in the
# flake's dev shell).
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
rm -rf dist
wasm-bindgen --target web --no-typescript --out-dir dist target/wasm32-unknown-unknown/release/turbine_web.wasm
# The desktop app's fonts (the Nix package copies the same ones).
mkdir -p dist/fonts
for f in "PxPlus IBM VGA 9x16" "PxPlus IBM VGA 8x16" "UbuntuMono Nerd Font Mono"; do
  p=$(fc-match -f '%{file}' "$f:style=Regular")
  case $p in *PxPlus*|*UbuntuMono*) cp "$p" dist/fonts/ ;; *) echo "no $f font here: the page falls back to another" >&2 ;; esac
done
echo "built $(du -sh dist | cut -f1) into web/dist"
