// ADB="vpn on|off" waits (<=20 s) for the VPN tun interface; assert output.adbRc == 0.
// Runs `adb <ADB>` through adb_bridge.py. Result: output.adb (stdout+stderr). ADB="build" builds the dummy APK.
var base = 'http://127.0.0.1:8765/'
var url = ADB === 'build' ? base + 'build' : ADB.indexOf('vpn ') === 0 ? base + 'vpn?want=' + ADB.substring(4) : base + '?c=' + encodeURIComponent(ADB)
var r = json(http.get(url).body)
output.adb = r.out
output.adbRc = r.rc
