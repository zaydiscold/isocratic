#!/bin/sh
# Builds Isocratic.app and its dmg for a Mac with an Apple chip.
# Use, from the top of the tree: apps/desktop/pack/mac.sh BUILT_PAGE OUT [IDENTIFIER [NAME]]
# TRIAL=1 builds the one the tests can drive. A trial build gets an identifier and a name of its own, so it never touches the real app's data.
set -eu
# Without this the compiler asks for macOS 15. Nothing the app uses is newer than 11, the first system for these chips.
export MACOSX_DEPLOYMENT_TARGET=11.0
page=$(cd "$1" && pwd); mkdir -p "$2"; out=$(cd "$2" && pwd); id=${3:-io.github.zaydiscold.isocratic}; name=${4:-Isocratic}
# The real app opens project files. A trial only offers to.
rank=Alternate; [ "$id" = io.github.zaydiscold.isocratic ] && rank=Default
here=$(cd "$(dirname "$0")" && pwd)
version=$(sed -n 's/^ *version: "\(.*\)"$/\1/p' "$here/../package.blood")
app="$out/$name.app"
rm -rf "$app"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
src="$here/.."
if [ -n "${TRIAL:-}" ]; then
  src="$out/trial-src"; rm -rf "$src/src"; mkdir -p "$src"
  cp -R "$here/../src" "$here/../package.blood" "$src/"; cp "$here/../test/trial-main.txt" "$src/src/main.blood"
  sed -i '' 's/"Isocratic Ask"/"Isocratic trial, safe to delete"/' "$src/src/mac/window.blood"
fi
(cd "$src" && blood build --release --opt z --lto full -o "$app/Contents/MacOS/isocratic")
strip -x "$app/Contents/MacOS/isocratic"
sh "$here/page.sh" "$page" "$app/Contents/Resources/page"
cp "$here/icon.icns" "$app/Contents/Resources/icon.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$id</string>
<key>CFBundleName</key><string>$name</string>
<key>CFBundleDisplayName</key><string>$name</string>
<key>CFBundleExecutable</key><string>isocratic</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>$(vtool -show-build "$app/Contents/MacOS/isocratic" | awk '/minos/{print $2}')</string>
<key>LSArchitecturePriority</key><array><string>arm64</string></array>
<key>LSApplicationCategoryType</key><string>public.app-category.education</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSHumanReadableCopyright</key><string>Copyright 2026 Zayd Khan. GPL-3.0-or-later</string>
<key>CFBundleDocumentTypes</key><array><dict>
<key>CFBundleTypeName</key><string>Isocratic project</string>
<key>CFBundleTypeRole</key><string>Editor</string>
<key>CFBundleTypeExtensions</key><array><string>isocratic</string></array>
<key>CFBundleTypeMIMETypes</key><array><string>application/x-isocratic</string></array>
<key>LSHandlerRank</key><string>$rank</string>
</dict></array>
</dict></plist>
PLIST
plutil -lint -s "$app/Contents/Info.plist"
# Signed as one bundle, without a name. Unsigned, a download reads as damaged.
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
[ -n "${NO_DMG:-}" ] && exit 0
stage=$(mktemp -d); cp -R "$app" "$stage/"; ln -s /Applications "$stage/Applications"
rm -f "$out/$name.dmg"
hdiutil create -quiet -volname "$name" -srcfolder "$stage" -fs HFS+ -format ULMO "$out/$name.dmg"
rm -rf "$stage"
stat -f '%z %N' "$out/$name.dmg"
