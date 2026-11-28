#!/bin/bash
# Renders the app icons from assets/*.svg (needs Inkscape; macOS for iconutil).
# Outputs are committed, so builds don't need either tool.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d "${TMPDIR:-/tmp}/icons.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
png() { inkscape "$1" --export-type=png --export-width="$2" --export-filename="$3" >/dev/null 2>&1; }

# Window icons (Windows and Linux; macOS uses the bundle icon).
png assets/icon.svg 256 assets/icon.png
png assets/icon-linux.svg 256 assets/icon-linux.png

# Windows .ico: PNG-compressed entries.
for s in 16 24 32 48 64 256; do png assets/icon.svg $s "$tmp/$s.png"; done
python3 - "$tmp" assets/icon.ico <<'EOF'
import struct, sys
sizes = [16, 24, 32, 48, 64, 256]
data = [open(f"{sys.argv[1]}/{s}.png", "rb").read() for s in sizes]
out = struct.pack("<HHH", 0, 1, len(sizes))
offset = 6 + 16 * len(sizes)
for s, d in zip(sizes, data):
    out += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(d), offset)
    offset += len(d)
open(sys.argv[2], "wb").write(out + b"".join(data))
EOF

# macOS .icns.
set_dir="$tmp/AppIcon.iconset"
mkdir "$set_dir"
for s in 16 32 128 256 512; do
  png assets/icon-macos.svg $s "$set_dir/icon_${s}x${s}.png"
  png assets/icon-macos.svg $((s * 2)) "$set_dir/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$set_dir" -o macos/NetWarden/AppIcon.icns
