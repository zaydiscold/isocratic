#!/bin/sh
# Builds the engine for the browser and parts it in two: what a first visit needs, and the tools.
set -eu
cd "$(dirname "$0")/.."
out=target/bench
sh bench/web.sh combined
python3 bench/split.py "$out/combined"
for f in first more; do
    wasm-opt --enable-bulk-memory --enable-mutable-globals --enable-reference-types \
        --enable-simd --enable-sign-ext --enable-multivalue --enable-nontrapping-float-to-int \
        --duplicate-function-elimination --strip-debug "$out/$f.wasm" -o "$out/$f-out.wasm"
done
# Ordinary file operations must work before anyone asks for the second part.
for group in odd folder; do
    node "apps/web/test/$group.mjs" "$out/first-out.wasm" "$out/combined.wasm" > "$out/$group-cold.log" || { head -10 "$out/$group-cold.log"; exit 1; }
    tail -1 "$out/$group-cold.log"
done
node apps/web/test/cold.mjs
node apps/web/test/first.mjs
