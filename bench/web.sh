#!/bin/sh
set -eu
export BLOOD_JOBS="${BLOOD_JOBS:-3}" PATH="$PATH:$HOME/.blood/bin"
export BLOOD_WASM_LD="$PWD/bench/wasm-link"
out="$PWD/target/bench"
mkdir -p "$out"
export ISO_MAP="$out/$1.map"
file="$out/$1.wasm"
if [ "$1" = combined ]; then
    export ISO_RELOCS=1
    file="$out/$1.linked.wasm"
fi
blood build web --target wasm32 --emit cdylib --opt z -o "$file"
if [ "$1" = combined ]; then
    wasm-strip "$file" -o "$out/stripped.wasm"
    wasm-opt --all-features --strip-debug "$out/stripped.wasm" -o "$out/$1.wasm"
fi
wc -c "$out/$1.wasm"
brotli -q 11 -c "$out/$1.wasm" | wc -c
