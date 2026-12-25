#!/bin/sh
# Builds the Debian package for Linux from a Mac: Blood and LLVM here, the last link in a container
# that is already on this computer and has no network.
# Use, from the top of the tree: apps/desktop/pack/linux.sh BUILT_PAGE OUT x64|arm64
set -eu
page=$(cd "$1" && pwd); mkdir -p "$2"; out=$(cd "$2" && pwd); arch=$3
here=$(cd "$(dirname "$0")" && pwd)
llvm=${LLVM:-/opt/homebrew/opt/llvm/bin}
version=$(sed -n 's/^ *version: "\(.*\)"$/\1/p' "$here/../package.blood")
case $arch in
  x64) deb=amd64; image=${IMAGE:-php2shell-cli-hooks:latest} ;;
  arm64) deb=arm64; image=${IMAGE:-php:8.4.26-apache} ;;
  *) echo "x64 or arm64" >&2; exit 2 ;;
esac
work="$out/linux-$arch"; rm -rf "$work"; mkdir -p "$work/obj"
(cd "$here/.." && blood build --release --target "linux-$arch" --emit ir -o "$work/ir")
triple=$(sed -n 's/^target: //p' "$work/ir/MANIFEST.txt")
# Everything becomes one unit, so what nobody calls falls away.
"$llvm/llvm-link" "$work"/ir/*.ll -o "$work/all.bc" 2>/dev/null
"$llvm/opt" -passes='internalize,globaldce,forceattrs,default<O2>,globaldce' --force-attribute=minsize --force-attribute=optsize --internalize-public-api-list=main "$work/all.bc" -o "$work/small.bc"
# Any 64-bit processor since about 2009 on x64, not only the newest.
case $arch in x64) march=-march=x86-64-v2 ;; *) march=$(sed -n 's/^cflags: .*\(-march=[^ ]*\).*/\1/p' "$work/ir/MANIFEST.txt") ;; esac
"$llvm/clang" -c -O2 $march -ffp-contract=off -fPIC -ffunction-sections -fdata-sections -Wno-override-module --target="$triple" "$work/small.bc" -o "$work/obj/app.o"
# Empty stand-ins for GTK and WebKitGTK, with the real libraries' names: enough to link against.
"$llvm/llvm-nm" -u "$work/obj/app.o" | awk '{print $NF}' | grep -E '^(gtk|gdk|g|webkit|jsc|soup)_' | while read -r s; do
  case $s in
    gtk_*) l=gtk-3.so.0 ;; gdk_*) l=gdk-3.so.0 ;; webkit_*) l=webkit2gtk-4.1.so.0 ;; jsc_*) l=javascriptcoregtk-4.1.so.0 ;; soup_*) l=soup-3.0.so.0 ;;
    g_object_*|g_signal_*) l=gobject-2.0.so.0 ;; g_memory_input_stream_*) l=gio-2.0.so.0 ;; *) l=glib-2.0.so.0 ;;
  esac
  echo "void $s(void) {}" >> "$work/obj/lib$l.c"
done
in_box() { limactl shell colima -- docker run --pull never --platform "linux/$1" --network none --rm -i --entrypoint sh "$image" -ec "$2"; }
export LIMA_HOME="${LIMA_HOME:-$HOME/.colima/_lima}"
(cd "$work/obj" && COPYFILE_DISABLE=1 tar --no-xattrs -cf - .) | in_box "$deb" 'mkdir /tmp/w; cd /tmp/w; tar xf -
  for c in lib*.c; do gcc -shared -fPIC -Wl,-soname,"${c%.c}" -o "${c%.c}" "$c"; done
  gcc -pie -s -Wl,--gc-sections,--as-needed,-z,relro,-z,now -o isocratic app.o ./lib*.so.0 -lm -ldl -lpthread; cat isocratic' > "$work/isocratic"
[ -s "$work/isocratic" ]
root="$work/root"
mkdir -p "$root/DEBIAN" "$root/usr/bin" "$root/usr/lib/isocratic" "$root/usr/share/applications" "$root/usr/share/mime/packages" "$root/usr/share/doc/isocratic"
install -m 755 "$work/isocratic" "$root/usr/bin/isocratic"
sh "$here/page.sh" "$page" "$root/usr/lib/isocratic/page"
for s in 32x32:32x32 128x128:128x128 128x128@2x:256x256; do
  mkdir -p "$root/usr/share/icons/hicolor/${s#*:}/apps"; install -m 644 "$here/${s%:*}.png" "$root/usr/share/icons/hicolor/${s#*:}/apps/isocratic.png"
done
cat > "$root/usr/share/applications/isocratic.desktop" <<'T'
[Desktop Entry]
Type=Application
Name=Isocratic
Comment=Review and process chromatography data
Exec=isocratic %F
Icon=isocratic
Categories=Education;Science;
MimeType=application/x-isocratic;
Terminal=false
StartupWMClass=isocratic
T
cat > "$root/usr/share/mime/packages/isocratic.xml" <<'T'
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-isocratic"><comment>Isocratic project</comment><glob pattern="*.isocratic"/></mime-type>
</mime-info>
T
echo "Copyright 2026 Zayd Khan. GPL-3.0-or-later" > "$root/usr/share/doc/isocratic/copyright"
size=$(du -sk "$root/usr" | cut -f1)
cat > "$root/DEBIAN/control" <<T
Package: isocratic
Version: $version
Architecture: $deb
Maintainer: Zayd Khan <iam@zayd.wtf>
Installed-Size: $size
Depends: libwebkit2gtk-4.1-0 (>= 2.40), libgtk-3-0t64 | libgtk-3-0, libc6
Section: science
Priority: optional
Homepage: https://isocratic.zayd.wtf
Description: Review and process chromatography data
 Peaks, amounts, checks, spectra and gradient planning for runs from
 different instruments. Your files stay on your computer.
T
(cd "$root" && COPYFILE_DISABLE=1 tar --no-xattrs -cf - .) | in_box "$deb" 'mkdir -p /tmp/r; cd /tmp/r; tar xf -; chown -R 0:0 .; find . -type d -exec chmod 755 {} +; dpkg-deb -Zxz -z9 --root-owner-group -b . /tmp/x.deb >&2; cat /tmp/x.deb' > "$out/isocratic_${version}_$deb.deb"
rm -rf "$work/ir" "$work/obj" "$work"/*.bc "$root"
stat -f '%z %N' "$work/isocratic" "$out/isocratic_${version}_$deb.deb"
