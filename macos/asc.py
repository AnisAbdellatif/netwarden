#!/usr/bin/env python3
"""Minimal App Store Connect API client (stdlib + openssl) to create the Developer ID provisioning
profiles release.sh signs with. Usage:
  ASC_KEY_PATH=… ASC_KEY_ID=… ASC_ISSUER_ID=… macos/asc.py profiles <out-dir>
Creates (or reuses) a "Developer ID" profile per bundle ID and writes <out-dir>/<bundle-id>.provisionprofile."""
import base64, json, os, subprocess, sys, time, urllib.request, urllib.error

API = "https://api.appstoreconnect.apple.com/v1/"
BUNDLES = ["me.anisabdellatif.netwarden", "me.anisabdellatif.netwarden.proxy"]


def b64(b):
    return base64.urlsafe_b64encode(b).rstrip(b"=").decode()


def der_to_raw(der):
    # ECDSA DER SEQUENCE{INTEGER r, INTEGER s} -> r||s, 32 bytes each (JWT ES256 form)
    i, out = 2 if der[1] < 0x80 else 3, b""
    for _ in range(2):
        n = der[i + 1]
        out += der[i + 2:i + 2 + n].lstrip(b"\0").rjust(32, b"\0")
        i += 2 + n
    return out


def token():
    head = b64(json.dumps({"alg": "ES256", "kid": os.environ["ASC_KEY_ID"], "typ": "JWT"}).encode())
    now = int(time.time())
    body = b64(json.dumps({"iss": os.environ["ASC_ISSUER_ID"], "iat": now, "exp": now + 1200,
                           "aud": "appstoreconnect-v1"}).encode())
    sig = subprocess.run(["openssl", "dgst", "-sha256", "-sign", os.environ["ASC_KEY_PATH"]],
                         input=f"{head}.{body}".encode(), capture_output=True, check=True).stdout
    return f"{head}.{body}.{b64(der_to_raw(sig))}"


def call(path, body=None):
    req = urllib.request.Request(API + path, data=json.dumps(body).encode() if body else None,
                                 headers={"Authorization": "Bearer " + token(),
                                          "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req) as r:
            return json.load(r)
    except urllib.error.HTTPError as e:
        sys.exit(f"{e.code} {path}: {e.read().decode()}")


def profiles(out):
    certs = [c for t in ("DEVELOPER_ID_APPLICATION_G2", "DEVELOPER_ID_APPLICATION")
             for c in call(f"certificates?filter[certificateType]={t}")["data"]]
    if not certs:
        sys.exit("no Developer ID Application certificate on the account")
    os.makedirs(out, exist_ok=True)
    for ident in BUNDLES:
        bid = [b for b in call(f"bundleIds?filter[identifier]={ident}")["data"]
               if b["attributes"]["identifier"] == ident]
        if not bid:
            sys.exit(f"bundle ID {ident} is not registered")
        name = f"{ident} Developer ID"
        have = [p for p in call(f"bundleIds/{bid[0]['id']}/profiles")["data"]
                if p["attributes"]["name"] == name and p["attributes"]["profileState"] == "ACTIVE"]
        prof = have[0] if have else call("profiles", {"data": {
            "type": "profiles",
            "attributes": {"name": name, "profileType": "MAC_APP_DIRECT"},
            "relationships": {
                "bundleId": {"data": {"type": "bundleIds", "id": bid[0]["id"]}},
                "certificates": {"data": [{"type": "certificates", "id": c["id"]} for c in certs]}}}})["data"]
        with open(os.path.join(out, ident + ".provisionprofile"), "wb") as f:
            f.write(base64.b64decode(prof["attributes"]["profileContent"]))
        print(("reused " if have else "created ") + name)


if __name__ == "__main__":
    if sys.argv[1:2] != ["profiles"] or len(sys.argv) != 3:
        sys.exit(__doc__)
    profiles(sys.argv[2])
