#!/usr/bin/env bash
# Build the web front end into web/dist (served by `turbine serve`).
# Needs the wasm32-unknown-unknown target and wasm-bindgen-cli (both in the
# flake's dev shell).
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
rm -rf dist
wasm-bindgen --target web --no-typescript --out-dir dist target/wasm32-unknown-unknown/release/turbine_web.wasm
echo "built $(du -sh dist | cut -f1) into web/dist"
