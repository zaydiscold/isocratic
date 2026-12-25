#!/bin/sh
# Builds the page: dist/isocratic.html, one file that works offline, and dist/web, what the website serves.
# Needs Blood, Node, Python 3, wasm-ld, WABT (wasm-strip, wasm-objdump), Binaryen (wasm-opt, wasm-split) and Brotli.
set -eu
cd "$(dirname "$0")/.."
export PATH="$PATH:$HOME/.blood/bin"
[ -d node_modules ] || npm ci
[ -x target/bin/isocratic ] || blood build --release iso.cli.main -o target/bin/isocratic
sh bench/browser.sh
node apps/web/page/stage.mjs
rm -rf dist; mkdir -p dist; cp -R target/page/dist/isocratic.html target/page/dist/web dist/
