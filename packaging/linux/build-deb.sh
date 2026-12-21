#!/usr/bin/env bash
# Builds the .deb: the programs, the menu entry with its icon, and the udev rule
# that lets the logged-in user open the receiver without root.
# Usage: build-deb.sh VERSION BIN_DIR OUT_DIR
set -euo pipefail

version=$1
bin_dir=$(realpath "$2")
out_dir=$(realpath "$3")
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
# mktemp creates 0700, and dpkg would apply that mode to the root directory.
chmod 755 "$stage"

install -Dm755 "$bin_dir/delux" "$stage/usr/bin/delux"
install -Dm755 "$bin_dir/delux-gui" "$stage/usr/bin/delux-gui"
install -Dm644 "$here/delux-gui.desktop" "$stage/usr/share/applications/delux-gui.desktop"
install -Dm644 "$root/assets/icon.png" "$stage/usr/share/icons/hicolor/256x256/apps/delux-gui.png"
install -Dm644 "$root/udev/71-delux-hidraw.rules" "$stage/usr/lib/udev/rules.d/71-delux-hidraw.rules"
install -Dm644 "$root/LICENSE" "$stage/usr/share/doc/delux-driver/copyright"

# The rule only applies to devices plugged in afterwards unless udev is told.
install -d "$stage/DEBIAN"
cat > "$stage/DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
if [ "$1" = configure ] && command -v udevadm >/dev/null 2>&1; then
    udevadm control --reload-rules || true
    udevadm trigger --subsystem-match=hidraw --action=add || true
fi
POSTINST
chmod 755 "$stage/DEBIAN/postinst"

size_kb=$(du -sk "$stage/usr" | cut -f1)
# The window toolkit loads the graphics and windowing libraries at run time, so
# they are recommended rather than linked, and a desktop install has them already.
cat > "$stage/DEBIAN/control" <<CONTROL
Package: delux-driver
Version: $version
Architecture: amd64
Maintainer: Felipe Carvalho <noreply@invalid>
Installed-Size: $size_kb
Depends: libc6
Recommends: libgl1, libxkbcommon0, libwayland-client0
Section: utils
Priority: optional
Description: Open driver for the Delux M900 Pro mouse
 Settings for the Delux M900 Pro mouse without the vendor driver or
 administrator rights: DPI stages, polling rate, buttons, power and profiles.
 The package installs the udev rule that lets the logged-in user open the
 2.4G receiver.
CONTROL

mkdir -p "$out_dir"
dpkg-deb --root-owner-group --build "$stage" "$out_dir/delux-driver_${version}_amd64.deb"
