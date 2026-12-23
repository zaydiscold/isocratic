#!/bin/sh
# Builds the engine for browsers, then packs the app into one file that works offline.
set -e
cd "$(dirname "$0")/.."
cargo build --profile web --target wasm32-unknown-unknown -p isocratic-wasm
cp target/wasm32-unknown-unknown/web/isocratic_wasm.wasm apps/web/isocratic.wasm
node scripts/pack.mjs
