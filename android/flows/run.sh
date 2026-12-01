#!/usr/bin/env bash
# Starts the adb bridge, runs Maestro on this directory (or the flows/tags given), stops the bridge.
# usage: flows/run.sh [maestro test args...]   e.g. flows/run.sh --exclude-tags=cleared   |   flows/run.sh flows/c-revoked.yaml
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
export MAESTRO_CLI_NO_ANALYTICS=1 MAESTRO_CLI_ANALYSIS_NOTIFICATION_DISABLED=true
python3 "$HERE/adb_bridge.py" & BRIDGE=$!
trap 'kill $BRIDGE 2>/dev/null' EXIT
sleep 1
[[ $# -eq 0 || $1 == -* ]] && set -- "$@" "$HERE"
maestro --device "${SERIAL:-emulator-5554}" test "$@"
