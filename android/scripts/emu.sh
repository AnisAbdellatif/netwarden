#!/usr/bin/env bash
# Emulator helper for NetWarden UI testing: one call per action. See ../TESTING.md.
set -uo pipefail
SDK=${ANDROID_SDK_ROOT:-/Users/anisabdellatif/Android/Sdk}
AVD=${AVD:-netwarden37}
PKG=me.anisabdellatif.netwarden
SNAP=netwarden-ready
SHOTS=${SHOTS:-/tmp/nw}
HERE=$(cd "$(dirname "$0")" && pwd)
A() { "$SDK/platform-tools/adb" ${SERIAL:+-s "$SERIAL"} "$@"; }
sh_() { A shell "$@"; }
die() { echo "emu.sh: $*" >&2; exit 1; }

# Element parser: `ui` lists nodes, `tap` picks one (exact text > exact desc > substring), `selftest` checks the fixture.
PY='
import re, sys, xml.etree.ElementTree as ET
def nodes(path):
    out = []
    for n in ET.parse(path).iter("node"):
        m = re.match(r"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", n.get("bounds", ""))
        if m:
            out.append(dict(text=n.get("text", ""), desc=n.get("content-desc", ""), cls=n.get("class", "").split(".")[-1],
                            b=tuple(map(int, m.groups())), focused=n.get("focused") == "true", checked=n.get("checked") == "true"))
    return out
def find(ns, q):
    ql = q.lower()
    for pred in (lambda n: n["text"] == q, lambda n: n["desc"] == q,
                 lambda n: ql in n["text"].lower() or ql in n["desc"].lower()):
        hits = [n for n in ns if pred(n)]
        if hits:
            return hits
    return []
def centre(n):
    x1, y1, x2, y2 = n["b"]
    return (x1 + x2) // 2, (y1 + y2) // 2
def listing(ns):
    return [" | ".join([n["text"], n["desc"], n["cls"], "[%d,%d][%d,%d]" % n["b"], str(n["focused"]).lower(), str(n["checked"]).lower()])
            for n in ns if n["text"] or n["desc"] or n["focused"] or n["checked"]]
def selftest(path):
    ns = nodes(path)
    assert centre(find(ns, "Apps")[0]) == (270, 2300), "exact text beats substring"
    assert len(find(ns, "Apps")) == 1
    assert centre(find(ns, "Stop monitoring")[0]) == (950, 350), "content-desc"
    assert len(find(ns, "Monitoring")) == 3 and find(ns, "monitoring")[0]["text"] == "Start monitoring", "substring, case-insensitive, doc order"
    assert find(ns, "Apps & rules")[0]["b"][0] == 540, "entities decoded"
    assert find(ns, "nope") == []
    l = listing(ns)
    assert any(x.endswith("| true | false") for x in l) and any(x.endswith("| false | true") for x in l), l
    print("self-test ok")
if __name__ == "__main__":
    mode, path, args = sys.argv[1], sys.argv[2], sys.argv[3:]
    if mode == "selftest":
        selftest(path)
    elif mode == "ui":
        print("\n".join(listing(nodes(path))))
    else:  # tap <index|-> <optional 0|1> <query>
        idx, optional, q = int(args[0]), args[1] == "1", args[2]
        ns = nodes(path)
        hits = find(ns, q)
        if not hits:
            if optional:
                sys.exit(3)
            print(f"no match for {q!r}; visible:", file=sys.stderr)
            print("\n".join(listing(ns)), file=sys.stderr)
            sys.exit(1)
        if idx >= len(hits):
            print(f"--index {idx} out of range ({len(hits)} matches)", file=sys.stderr)
            sys.exit(1)
        if len(hits) > 1:
            print(f"{len(hits)} matches for {q!r}; tapping #{idx} (use --index N)", file=sys.stderr)
        x, y = centre(hits[idx])
        print(x, y)
'
py() { python3 -I -c "$PY" "$@"; }

dump() { # uiautomator dump -> local temp file; prints its path
  local f; f=$(mktemp -t nwdump.XXXXXX)
  sh_ uiautomator dump /sdcard/nw_dump.xml >/dev/null 2>&1 || die "uiautomator dump failed"
  A exec-out cat /sdcard/nw_dump.xml >"$f"
  echo "$f"
}
tap_text() { # [--index N] [--optional] <text>
  local idx=0 opt=0
  while [[ ${1:-} == --* ]]; do case $1 in --index) idx=$2; shift 2;; --optional) opt=1; shift;; *) die "bad flag $1";; esac; done
  [[ $# -ge 1 ]] || die "tap needs <text>"
  local f xy rc; f=$(dump); xy=$(py tap "$f" "$idx" "$opt" "$*"); rc=$?; rm -f "$f"
  [[ $rc -eq 0 ]] || return $rc
  # shellcheck disable=SC2086
  sh_ input tap $xy
}
running() { A devices 2>/dev/null | grep -q 'emulator-.*device$'; }
wait_boot() { # up to ~3 min; fails early if the emulator process died
  local i; for ((i = 0; i < 90; i++)); do
    kill -0 "$1" 2>/dev/null || return 1
    [[ $(sh_ getprop sys.boot_completed 2>/dev/null | tr -d '\r') == 1 ]] && return 0
    sleep 2
  done; return 1
}
cmd_boot() {
  running && { echo "already running"; return; }
  local window=-no-window gpu snapdir="${ANDROID_AVD_HOME:-$HOME/.android/avd}/$AVD.avd/snapshots/$SNAP" snap=()
  [[ ${1:-} == --window ]] && window=
  [[ -d $snapdir ]] && snap=(-snapshot "$SNAP" -no-snapshot-save)
  for gpu in host swiftshader_indirect; do
    # shellcheck disable=SC2086
    nohup "$SDK/emulator/emulator" -avd "$AVD" $window -no-audio -no-boot-anim -lowram -gpu "$gpu" ${snap[@]+"${snap[@]}"} >"/tmp/emu-$AVD.log" 2>&1 &
    local pid=$!
    if wait_boot $pid; then cmd_anim off; echo "booted ($gpu${snap[*]:+, snapshot $SNAP})"; return; fi
    kill $pid 2>/dev/null; echo "boot failed with -gpu $gpu; see /tmp/emu-$AVD.log" >&2; sleep 2
  done
  die "emulator did not boot"
}
cmd_anim() { local v; case ${1:-} in on) v=1;; off) v=0;; *) die "anim on|off";; esac
  local s; for s in window_animation_scale transition_animation_scale animator_duration_scale; do sh_ settings put global $s $v; done; }
cmd_mode() {
  case ${1:-} in
    phone) sh_ wm size reset; sh_ wm density reset;;
    tablet) sh_ wm size 2560x1600; sh_ wm density 320;;
    medium) sh_ wm size 1400x2000; sh_ wm density 320;;
    landscape) sh_ settings put system accelerometer_rotation 0; sh_ settings put system user_rotation 1;;
    portrait) sh_ settings put system accelerometer_rotation 0; sh_ settings put system user_rotation 0;;
    dark) sh_ cmd uimode night yes;; light) sh_ cmd uimode night no;;
    font) [[ -n ${2:-} ]] || die "mode font <scale>"; sh_ settings put system font_scale "$2";;
    *) die "mode phone|tablet|medium|landscape|portrait|dark|light|font <scale>";;
  esac
}
cmd_reset() { sh_ wm size reset; sh_ wm density reset; sh_ settings put system user_rotation 0
  sh_ settings put system accelerometer_rotation 1; sh_ cmd uimode night auto; sh_ settings put system font_scale 1.0; }
cmd_vpn() {
  case ${1:-} in
    on) local rc; sh_ am start -n "$PKG/.ui.MainActivity" >/dev/null; sleep 2; tap_text --optional "Start monitoring"; rc=$?; [[ $rc -eq 0 || $rc -eq 3 ]];;
    off) tap_text "Stop monitoring";;
    status) if sh_ ip -o link | grep -qE ': tun[0-9]'; then echo "vpn: on"; else echo "vpn: off"; fi;;
    *) die "vpn on|off|status";;
  esac
}
cmd_shot() { [[ -n ${1:-} ]] || die "shot <name> [maxdim]"; mkdir -p "$SHOTS"
  local f="$SHOTS/$1.png"; A exec-out screencap -p >"$f"; sips -Z "${2:-1024}" "$f" >/dev/null; echo "$f"; }
cmd_logs() { local n=${1:-100} pid; pid=$(sh_ pidof "$PKG" | tr -d '\r')
  if [[ -n $pid ]]; then A logcat -d -t "$n" --pid="$pid"; else A logcat -d -t 5000 | grep -i netwarden | tail -n "$n"; fi; }
cmd_help() { sed -n '/^# Usage$/,/^# End$/p' "$0" | sed '1d;$d;s/^# \{0,1\}//'; }
# Usage
# emu.sh <cmd> [args]      env: SERIAL AVD SHOTS ANDROID_SDK_ROOT
#   boot [--window]  snapshot-save  kill  install  launch  clear  reset  help
#   shot <name> [maxdim=1024]      screencap to $SHOTS/<name>.png (downscaled)
#   tap [--index N] <text>   tapxy <x> <y>   type <text>   key <KEYCODE>   back
#   ui                       visible elements: text | desc | class | bounds | focused | checked
#   mode phone|tablet|medium|landscape|portrait|dark|light|font <scale>
#   ims  vpn on|off|status  grant-usage  traffic [url]  logs [n]  anim on|off  notif|qs|collapse
#   --self-test              check the element parser against scripts/fixtures/window_dump.xml
# End

cmd=${1:-help}; shift || true
case $cmd in
  --self-test) py selftest "$HERE/fixtures/window_dump.xml";;
  boot) cmd_boot "$@";;
  snapshot-save) A emu avd snapshot save "$SNAP";; # run once: app installed, onboarded, VPN + usage access granted
  kill) A emu kill; for _ in $(seq 30); do running || break; sleep 1; done;; # wait until the device is gone so a following boot starts fresh
  install) (cd "$HERE/.." && ./gradlew :app:installDebug);;
  launch) sh_ am force-stop "$PKG"; sh_ am start -n "$PKG/.ui.MainActivity";;
  clear) sh_ pm clear "$PKG";;
  shot) cmd_shot "$@";;
  tap) tap_text "$@";;
  tapxy) [[ $# -eq 2 ]] || die "tapxy <x> <y>"; sh_ input tap "$1" "$2";;
  type) t="$*"; t=${t// /%s}; t=${t//\'/\'\\\'\'}; sh_ "input text '$t'";; # quotes escaped for the device shell
  key) sh_ input keyevent "${1:?key <KEYCODE>}";;
  back) sh_ input keyevent KEYCODE_BACK;;
  ui) f=$(dump); py ui "$f"; rm -f "$f";;
  mode) cmd_mode "$@";;
  reset) cmd_reset;;
  ims) if sh_ dumpsys input_method | grep -q 'mInputShown=true'; then echo "keyboard: shown"; else echo "keyboard: hidden"; fi;;
  vpn) cmd_vpn "$@";;
  grant-usage) sh_ appops set "$PKG" GET_USAGE_STATS allow;;
  traffic) sh_ am start -a android.intent.action.VIEW -d "${1:-https://www.wikipedia.org}";;
  logs) cmd_logs "$@";;
  anim) cmd_anim "$@";;
  notif) sh_ cmd statusbar expand-notifications;;
  qs) sh_ cmd statusbar expand-settings;;
  collapse) sh_ cmd statusbar collapse;;
  help|-h|--help) cmd_help;;
  *) cmd_help; exit 2;;
esac
