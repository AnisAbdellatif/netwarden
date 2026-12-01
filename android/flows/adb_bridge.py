#!/usr/bin/env python3
"""Localhost helper: Maestro flows have no shell, so they GET /?c=<adb args> (shlex-split), e.g. c=shell svc wifi disable.
Special: /build builds the dummy APK; /vpn?want=on|off polls up to 20 s for the tun interface (rc 0 = reached). Run via run.sh, or by hand: python3 adb_bridge.py [port]. Env: ADB, SERIAL."""
import json, os, re, shlex, subprocess, sys, time
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.parse import parse_qs, urlparse

HERE = os.path.dirname(os.path.abspath(__file__))
ADB = os.environ.get("ADB") or os.path.expanduser("~/Android/Sdk/platform-tools/adb")
SERIAL = os.environ.get("SERIAL", "emulator-5554")
ALLOWED = {"shell", "install", "uninstall", "exec-out", "emu", "logcat"}

class H(BaseHTTPRequestHandler):
    def do_GET(self):
        u = urlparse(self.path)
        if u.path == "/vpn":
            want = parse_qs(u.query).get("want", ["on"])[0] == "on"
            for _ in range(40):
                p = subprocess.run([ADB, "-s", SERIAL, "shell", "ip", "-o", "link"], capture_output=True, text=True)
                if bool(re.search(r": tun\d", p.stdout)) == want:
                    return self.reply(200, {"rc": 0, "out": "vpn " + ("on" if want else "off")})
                time.sleep(0.5)
            return self.reply(200, {"rc": 1, "out": "vpn did not reach want=" + str(want)})
        if u.path == "/build":
            cmd = [os.path.join(HERE, "dummy-app", "build.sh")]
        else:
            argv = shlex.split(parse_qs(u.query).get("c", [""])[0])
            if not argv or argv[0] not in ALLOWED:
                return self.reply(400, {"rc": 2, "out": "bad command"})
            cmd = [ADB, "-s", SERIAL, *argv]
        try:
            p = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
            self.reply(200, {"rc": p.returncode, "out": (p.stdout + p.stderr).strip()})
        except Exception as e:
            self.reply(500, {"rc": 1, "out": str(e)})
    def reply(self, code, obj):
        b = json.dumps(obj).encode()
        self.send_response(code); self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def log_message(self, *a): pass

if __name__ == "__main__":
    HTTPServer(("127.0.0.1", int(sys.argv[1]) if len(sys.argv) > 1 else 8765), H).serve_forever()
