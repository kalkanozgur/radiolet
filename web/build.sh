#!/bin/sh
# Builds the WebAssembly core into app/. Needs: rustup target add wasm32-unknown-unknown
set -e
cd "$(dirname "$0")/core"
cargo build --locked --release --target wasm32-unknown-unknown
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/radiolet_core.wasm" ../app/core.wasm
