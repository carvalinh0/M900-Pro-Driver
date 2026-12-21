#!/usr/bin/env bash
# Builds "Delux M900 Pro.app" and a .dmg that holds it next to an Applications
# shortcut. Runs on macOS only (sips, iconutil, codesign, hdiutil).
# Usage: build-dmg.sh VERSION BIN_DIR OUT_DIR
set -euo pipefail

version=$1
bin_dir=$(cd "$2" && pwd)
mkdir -p "$3"
out_dir=$(cd "$3" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app="$work/dmg/Delux M900 Pro.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

cp "$bin_dir/delux-gui" "$app/Contents/MacOS/delux-gui"
sed "s/__VERSION__/$version/g" "$here/Info.plist" > "$app/Contents/Info.plist"

iconset="$work/icon.iconset"
mkdir "$iconset"
make_icon() { sips -z "$1" "$1" "$root/assets/icon.png" --out "$iconset/$2" >/dev/null; }
make_icon 16 icon_16x16.png
make_icon 32 icon_16x16@2x.png
make_icon 32 icon_32x32.png
make_icon 64 icon_32x32@2x.png
make_icon 128 icon_128x128.png
make_icon 256 icon_128x128@2x.png
make_icon 256 icon_256x256.png
iconutil -c icns "$iconset" -o "$app/Contents/Resources/icon.icns"

# Apple silicon refuses unsigned code. An ad-hoc signature satisfies that, but it
# is not a developer identity, so Gatekeeper still asks the user on first open.
codesign --force --deep --sign - "$app"

ln -s /Applications "$work/dmg/Applications"
hdiutil create -volname "Delux M900 Pro" -srcfolder "$work/dmg" -ov -format UDZO \
    "$out_dir/delux-driver-${version}-macos-arm64.dmg"
