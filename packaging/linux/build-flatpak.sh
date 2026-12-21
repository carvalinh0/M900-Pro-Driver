#!/usr/bin/env bash
# Builds a single-file Flatpak bundle from already built binaries.
# Needs flatpak and flatpak-builder, and the flathub remote for the runtime.
# Usage: build-flatpak.sh VERSION BIN_DIR OUT_DIR
set -euo pipefail

version=$1
bin_dir=$(realpath "$2")
out_dir=$(realpath "$3")
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
app_id=io.github.deluxdriver.DeluxM900Pro

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cp "$here/$app_id.yml" "$bin_dir/delux-gui" "$bin_dir/delux" "$root/assets/icon.png" "$work/"
# Flatpak exports only files named after the application id.
sed "s/^Icon=.*/Icon=$app_id/" "$here/delux-gui.desktop" > "$work/app.desktop"

flatpak-builder --user --force-clean --install-deps-from=flathub \
    --repo="$work/repo" "$work/build" "$work/$app_id.yml"

mkdir -p "$out_dir"
flatpak build-bundle "$work/repo" "$out_dir/delux-driver-${version}-linux-x86_64.flatpak" "$app_id"
