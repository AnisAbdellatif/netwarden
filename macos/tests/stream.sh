#!/bin/sh
# Constant internet traffic for testing NetWarden rules. Runs a copy of curl named nw-stream,
# which shows up as its own app in NetWarden, so rules on it touch nothing else.
# Usage: [NW_NAME=name] macos/tests/stream.sh [down|up] [cap, curl --limit-rate syntax, default 2M]
# NW_NAME (default nw-stream) runs it as another app, e.g. two streams with different priorities.
# curl's "Current Speed" column shows the effect of a rule within a second or two. Ctrl-C stops.
set -eu
dir="${TMPDIR:-/tmp}/nw-stream"
bin="$dir/${NW_NAME:-nw-stream}"
mkdir -p "$dir"
# A copied system binary keeps Apple's signature and macOS kills it; sign the copy locally.
[ -x "$bin" ] || { cp /usr/bin/curl "$bin" && codesign -f -s - "$bin" 2>/dev/null; }
mode=${1:-down}
rate=${2:-2M}
echo "${NW_NAME:-nw-stream} ($mode, capped at $rate/s): $bin"
while :; do
  if [ "$mode" = up ]; then
    # -T - streams stdin (chunked), so the upload never ends on its own and isn't held in memory.
    head -c 100000000000 /dev/zero | "$bin" -S -o /dev/null --limit-rate "$rate" -X POST -T - https://speed.cloudflare.com/__up || true
  else
    "$bin" -S -o /dev/null --limit-rate "$rate" https://proof.ovh.net/files/10Gb.dat || true
  fi
  echo "connection ended, reconnecting in 1 s"
  sleep 1
done
