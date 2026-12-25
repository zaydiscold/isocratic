#!/bin/sh
# Everything that holds the command line to answers put in beforehand, all at once: sh tools/cli/all.sh bin/isocratic
set -u
cd "$(dirname "$0")/../.."
py=$(command -v python3 || command -v python); program=$1; [ -f "$program.exe" ] && program=$program.exe
export PYTHONUTF8=1 # Windows' Python reads files in an old encoding otherwise
mkdir -p target/cli; pids=
for t in added operations settings reasons paths; do "$py" tools/cli/$t.py --program "$program" > target/cli/$t.log 2>&1 & pids="$pids $!:$t"; done
bad=0
for p in $pids; do wait "${p%%:*}" || { bad=1; echo "FAILED: ${p#*:}"; }; tail -${LINES_SHOWN:-12} "target/cli/${p#*:}.log"; done
exit $bad
