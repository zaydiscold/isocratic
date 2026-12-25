#!/bin/sh
# Takes the web page as `apps/web` builds it and makes the folder the app shows: the same files,
# allowed to fetch the engine from beside them instead of from the public site.
# Use: page.sh BUILT_PAGE FOLDER
set -eu
from=$1; to=$2
rm -rf "$to"; mkdir -p "$to"
sed -E -e '/<meta name="dance"/d' \
  -e '/http-equiv="Content-Security-Policy"/{s#https://(isocratic\.zayd\.wtf|zaydiscold\.github\.io)/[^ ;]*(engine|tools|dance)-[^ ;]* ?##g;s#ipc: http://ipc\.localhost##;s#connect-src #connect-src '"'self'"' #;}' \
  "$from/index.html" > "$to/index.html"
# The engine may come in two parts, and the page loads the second when a tool needs it.
for part in $(grep -oE '\./(engine|tools)-[0-9a-f]+\.wasm' "$to/index.html" | sort -u); do cp "$from/$part" "$to/"; done
ls "$to"/engine-*.wasm > /dev/null
grep -q "connect-src 'self' " "$to/index.html" || { echo "the page's own rules have another shape now: see page.sh" >&2; exit 1; }
if grep 'http-equiv="Content-Security-Policy"' "$to/index.html" | grep -q 'zayd'; then echo "the page may still fetch from the public site: see page.sh" >&2; exit 1; fi
chmod 644 "$to"/*
