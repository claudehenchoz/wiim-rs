#!/usr/bin/env bash
# Packs the Linux release files: a tar.gz with the programs, and an AppImage.
#
#   packaging/linux/package.sh <version> [folder with the built programs]
#
# Run it from the repository root after `cargo build --release -p wiim-rs -p wiim-cli`.
# The files go to dist/. It downloads appimagetool if `appimagetool` is not installed.
set -euo pipefail

version="${1:?usage: package.sh <version> [bin folder]}"
bin="${2:-target/release}"
arch="$(uname -m)"
here="packaging/linux"
icon="app/assets/icon/icon-256.png"
dist="dist"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$dist"

# 1. The tar.gz: the programs, and what a desktop needs to show the application in its menu.
name="wiim-rs-$version-linux-$arch"
mkdir -p "$work/$name"
install -m 755 "$bin/wiim-rs" "$bin/wiim" "$work/$name/"
install -m 644 README.md "$here/wiim-rs.desktop" "$work/$name/"
install -m 644 "$icon" "$work/$name/wiim-rs.png"
tar -C "$work" -czf "$dist/$name.tar.gz" "$name"

# 2. The AppImage. The programs use only the C library and the desktop's own window
#    libraries (loaded at run time), so nothing else goes in.
app="$work/wiim-rs.AppDir"
install -Dm 755 "$bin/wiim-rs" "$app/usr/bin/wiim-rs"
install -Dm 755 "$bin/wiim" "$app/usr/bin/wiim"
install -Dm 644 "$here/wiim-rs.desktop" "$app/usr/share/applications/wiim-rs.desktop"
install -Dm 644 "$icon" "$app/usr/share/icons/hicolor/256x256/apps/wiim-rs.png"
ln -s usr/share/applications/wiim-rs.desktop "$app/wiim-rs.desktop"
ln -s usr/share/icons/hicolor/256x256/apps/wiim-rs.png "$app/wiim-rs.png"
ln -s wiim-rs.png "$app/.DirIcon"
ln -s usr/bin/wiim-rs "$app/AppRun"

if command -v appimagetool >/dev/null; then
    tool=(appimagetool)
else
    # A fixed version, so that a release build does not change without a change here.
    url="https://github.com/AppImage/appimagetool/releases/download/1.9.0/appimagetool-$arch.AppImage"
    curl -fsSL -o "$work/appimagetool" "$url"
    chmod +x "$work/appimagetool"
    # Runs without FUSE, which CI machines do not have.
    tool=("$work/appimagetool" --appimage-extract-and-run)
fi
ARCH="$arch" VERSION="$version" "${tool[@]}" --no-appstream "$app" "$dist/wiim-rs-$version-$arch.AppImage"

ls -l "$dist"
