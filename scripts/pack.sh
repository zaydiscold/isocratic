#!/bin/sh
# Packs everything a release holds into target/out, from a Mac: the desktop apps, the single-file page, the Python wheels.
# The command line comes from .github/workflows/release.yml, which builds it on each system. Then dist/web has to be fresh: sh scripts/build-web.sh
# Use: sh scripts/pack.sh WebView2Loader.dll
set -eu
cd "$(dirname "$0")/.."
loader=$1; r=target/release; version=$(sed -n 's/^ *version: "\(.*\)"$/\1/p' apps/desktop/package.blood)
rm -rf $r target/out; mkdir -p $r/mac $r/win $r/linux target/out
sh apps/desktop/pack/mac.sh dist/web $r/mac
sh apps/desktop/pack/windows.sh dist/web $r/win "$loader"
makensis -V2 "-DFROM=$PWD/$r/win/windows-x64/Isocratic" "-DVERSION=$version" "-DOUT=$PWD/$r/win/Isocratic_${version}_x64-setup.exe" apps/desktop/pack/windows.nsi
for arch in x64 arm64; do sh apps/desktop/pack/linux.sh dist/web $r/linux $arch; done
(cd apps/python && python3 wheels.py macos-arm64 linux-x64 linux-arm64 windows-x64)
sh scripts/site.sh
cp $r/mac/Isocratic.dmg "target/out/Isocratic_${version}_arm64.dmg"
cp $r/win/*.exe $r/win/*.zip $r/linux/*.deb apps/python/dist/*.whl dist/isocratic.html target/out/
cp dist/site/licences.txt target/out/THIRD-PARTY-LICENCES.txt
