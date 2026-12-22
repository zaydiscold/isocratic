#!/bin/sh
# Builds the desktop app from the same page as the browser version. Needs Node and Rust.
set -e
cd "$(dirname "$0")/.."
./scripts/build-web.sh
mkdir -p apps/desktop/ui
cp dist/isocratic.html apps/desktop/ui/index.html
cd apps/desktop
[ -f icons/icon.icns ] || npx --yes @tauri-apps/cli@2.13.1 icon ../../scripts/icon.svg -o icons
exec npx --yes @tauri-apps/cli@2.13.1 build "$@"
