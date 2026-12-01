# Google Play Console Declarations & Justifications

Draft texts and policies for NetWarden submission on Google Play.

---

## 1. VpnService Declaration

### Core Purpose
NetWarden is an on-device, per-app network monitor, firewall, and bandwidth limiter. It uses Android's `VpnService` exclusively to inspect, account for, and pace packet flows locally on the device.

### Architecture & Privacy
- **Local Loopback Only:** All network traffic entering the local TUN interface is handled by an on-device Rust network stack. NetWarden does not route traffic through any remote VPN server or third-party proxy.
- **Original Destination:** Packets allowed by user rules are relayed directly from the local device to their original Internet destinations without rerouting or interception by external servers.
- **Zero Data Collection:** NetWarden does not decrypt payloads, log payload content, serve advertisements, collect telemetry, or transmit network data to any remote endpoint.

---

## 2. QUERY_ALL_PACKAGES Justification

### Description
NetWarden's core functionality requires displaying an exhaustive list of installed applications so the user can:
1. Inspect live download and upload rates per app.
2. View lifetime and session bandwidth usage totals per app.
3. Configure granular, per-app firewall rules (allow/deny outbound connections).
4. Configure per-app download and upload speed limits.

Without `QUERY_ALL_PACKAGES`, NetWarden cannot resolve network flow owner UIDs (`ConnectivityManager.getConnectionOwnerUid`) to package names, cannot display the installed applications for rule configuration, and cannot function as a system-wide per-app firewall and network monitor.

---

## 3. PACKAGE_USAGE_STATS Justification

### Description
NetWarden tracks per-app network bandwidth totals. While the on-device VPN service is running, traffic is metered directly from network sockets. When the VPN service is turned off, NetWarden requests access to `NetworkStatsManager` / `PACKAGE_USAGE_STATS` to display historical and background network data usage per application to the user.

- **Explicit User Consent:** The app directs the user to Android Settings (`Settings.ACTION_USAGE_ACCESS_SETTINGS`) to manually grant this permission.
- **Local Display Only:** Retrieved usage metrics are displayed strictly within the local app interface and are never exported or transmitted off-device.

---

## 4. Foreground Service Declaration (`specialUse`)

### Service Type
`android:foregroundServiceType="specialUse"`

### Justification
NetWarden runs a continuous local network proxy and traffic shaper in the background via `VpnService`. Android enforces foreground service lifecycles to ensure active network accounting and traffic pacing are not terminated by background process management while the user expects active network protection and metering.

- **User Awareness:** An ongoing persistent notification displays active bandwidth rates (download/upload speeds) and a direct toggle to stop or resume the VPN.
- **Subtype / Purpose:** Local network firewall, traffic monitor, and bandwidth limiter.

---

## 5. Data Safety Form Answers

| Field | Answer | Details |
| --- | --- | --- |
| Data Collection | **No** | No user data, personal info, identifiers, or traffic payloads are collected. |
| Data Sharing | **No** | No data is shared with third parties or external servers. |
| Ephemeral Processing | **Yes** | Packet headers and socket endpoints are processed strictly in volatile memory for routing, pacing, and local counter display. |
| Security Practices | **N/A** | No data transferred off-device. |
| Account Deletion | **N/A** | NetWarden does not require or offer user accounts. |

---

## 6. Pre-Submission Checklist

- [ ] **Upload Keystore:** Generate production keystore and set `NETWARDEN_KEYSTORE`, `NETWARDEN_KEYSTORE_PASSWORD`, `NETWARDEN_KEY_ALIAS`, `NETWARDEN_KEY_PASSWORD`.
- [ ] **Privacy Policy URL:** TODO(owner): Provide a public URL hosting the privacy policy confirming zero data collection/retention.
- [ ] **Contact Email:** TODO(owner): Provide developer contact email for Play Store listing.
- [ ] **Screenshots & Assets:**
  - Phone screenshots (minimum 2, 16:9 or 9:16 aspect ratio).
  - High-res icon (512x512 32-bit PNG).
  - Feature graphic (1024x500 JPEG or 24-bit PNG).
- [ ] **Target API Level:** Compliant with Google Play target API level requirements (configured with `targetSdk = 37`).
- [ ] **VpnService Video:** TODO(owner): Prepare a short video showing the core VPN firewall/limiter feature in action (often requested during Play Store policy review).
