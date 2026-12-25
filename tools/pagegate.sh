#!/bin/sh
# Every check of the page, on a fresh build: the page in a real browser, beside the command line.
# A step that fails ends it: nothing after it may answer for an older build. About four minutes.
set -eu
cd "$(dirname "$0")/.."
sh scripts/build-web.sh
cd target/page
node --test --test-concurrency=3 apps/web/test/*.test.mjs
node ../../apps/web/page/late.mjs dist/web
# These hold their numbers to the command line program, and their speed to a clock: alone, last.
for f in calc method reasons; do node --test "apps/web/$f.test.mjs"; done
echo "All page checks passed on this build."
