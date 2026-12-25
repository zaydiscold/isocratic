#!/bin/sh
# Builds the Windows folder, and a zip of it, from a Mac. The start-up code and the import lists come
# from the MinGW set another tool left on this computer; on a Windows machine
# with Microsoft's own set, `blood build` links it by itself.
# Use, from the top of the tree: apps/desktop/pack/windows.sh BUILT_PAGE OUT WebView2Loader.dll
set -eu
page=$(cd "$1" && pwd); mkdir -p "$2"; out=$(cd "$2" && pwd); loader=$3
here=$(cd "$(dirname "$0")" && pwd)
llvm=${LLVM:-/opt/homebrew/opt/llvm/bin}; zig=${MINGW:-$HOME/.cache/zig/o}
version=$(sed -n 's/^ *version: "\(.*\)"$/\1/p' "$here/../package.blood")
work="$out/windows-x64"; rm -rf "$work"; mkdir -p "$work/obj"
(cd "$here/.." && blood build --release --target windows-x64 --emit ir -o "$work/ir")
"$llvm/llvm-link" "$work"/ir/*.ll -o "$work/all.bc" 2>/dev/null
"$llvm/opt" -passes='internalize,globaldce,forceattrs,default<O2>,globaldce' --force-attribute=minsize --force-attribute=optsize --internalize-public-api-list='main,__blood_default_*' "$work/all.bc" -o "$work/small.bc"
flags="-ffp-contract=off -ffunction-sections -fdata-sections -fms-runtime-lib=dll -Wno-override-module --target=x86_64-pc-windows-msvc"
# Any 64-bit processor since about 2009, not only the newest.
"$llvm/clang" -c -O2 -march=x86-64-v2 $flags "$work/small.bc" -o "$work/obj/app.obj"
echo "int _fltused = 0x9875;" | "$llvm/clang" --target=x86_64-pc-windows-msvc -x c -c - -o "$work/obj/float.obj"
# Import lists for the system libraries the MinGW set here does not cover.
def() { printf 'LIBRARY %s\nEXPORTS\n' "$1" > "$work/obj/$1.def"; shift_lib=$1; shift; printf '%s\n' "$@" >> "$work/obj/$shift_lib.def"; "$llvm/llvm-dlltool" -m i386:x86-64 -d "$work/obj/$shift_lib.def" -l "$work/obj/$shift_lib.lib"; }
def ole32.dll CoInitializeEx CoCreateInstance CoTaskMemAlloc CoTaskMemFree
def shlwapi.dll SHCreateMemStream
def comctl32.dll TaskDialogIndirect
def user32.dll RegisterClassExW CreateWindowExW DefWindowProcW ShowWindow DestroyWindow PostQuitMessage GetMessageW TranslateMessage DispatchMessageW PostMessageW SetWindowLongPtrW GetWindowLongPtrW GetClientRect SetWindowPos IsZoomed ReleaseCapture LoadCursorW LoadIconW SystemParametersInfoW GetDpiForSystem GetDpiForWindow AdjustWindowRectExForDpi CreateMenu CreatePopupMenu AppendMenuW GetKeyState SendInput MessageBoxW
(cd "$here" && "$llvm/llvm-rc" -FO "$work/obj/app.res" windows.rc)
set -- "$zig"/*/crt2.obj; crt=$1; set -- "$zig"/*/libmingw32.lib; mingw=$1; set -- "$zig"/*/compiler_rt.lib; rt=$1
app="$work/Isocratic"; mkdir -p "$app"
lld-link /lldmingw /entry:mainCRTStartup /subsystem:windows /nodefaultlib /opt:ref /opt:icf /dynamicbase /nxcompat /highentropyva "/out:$app/Isocratic.exe" \
  "$work"/obj/app.obj "$work"/obj/float.obj "$work"/obj/app.res "$crt" "$mingw" "$rt" "$work"/obj/*.dll.lib \
  "$zig"/*/api-ms-win-crt-*.lib "$zig"/*/kernel32.lib "$zig"/*/ntdll.lib "$zig"/*/ws2_32.lib "$zig"/*/bcrypt.lib "$zig"/*/advapi32.lib "$zig"/*/shell32.lib \
  "$HOME"/.cargo/registry/src/*/windows_x86_64_msvc-0.52.6/lib/windows.0.52.0.lib
cp "$loader" "$app/WebView2Loader.dll"
sh "$here/page.sh" "$page" "$app/page"
rm -rf "$work/ir" "$work/obj" "$work"/*.bc
rm -f "$out/Isocratic_${version}_x64.zip"; (cd "$work" && zip -q -9 -r -X "$out/Isocratic_${version}_x64.zip" Isocratic)
stat -f '%z %N' "$app/Isocratic.exe" "$app/WebView2Loader.dll" "$out/Isocratic_${version}_x64.zip"
