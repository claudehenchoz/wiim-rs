#!/usr/bin/env bash
# Packs the macOS release files: a disk image with wiim-rs.app, and a tar.gz with the programs.
#
#   packaging/macos/package.sh <version>
#
# Run it on macOS from the repository root, after a release build for both processors:
#   cargo build --release -p wiim-rs -p wiim-cli --target aarch64-apple-darwin
#   cargo build --release -p wiim-rs -p wiim-cli --target x86_64-apple-darwin
# The files go to dist/. The programs are universal (Apple silicon and Intel).
#
# The application gets an ad-hoc signature only. It is not notarised, so macOS asks the
# user to confirm the first start.
set -euo pipefail

version="${1:?usage: package.sh <version>}"
here="packaging/macos"
dist="dist"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$dist"

# 1. One program for both processors.
for program in wiim-rs wiim; do
    lipo -create -output "$work/$program" \
        "target/aarch64-apple-darwin/release/$program" \
        "target/x86_64-apple-darwin/release/$program"
    chmod 755 "$work/$program"
done

# 2. The icon, in the sizes macOS wants. icon-1024.png has the margin of a macOS icon.
iconset="$work/wiim-rs.iconset"
mkdir "$iconset"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" app/assets/icon/icon-1024.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" app/assets/icon/icon-1024.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done

# 3. The application bundle. The command-line tool goes in too.
app="$work/image/wiim-rs.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$work/wiim-rs" "$work/wiim" "$app/Contents/MacOS/"
iconutil -c icns -o "$app/Contents/Resources/wiim-rs.icns" "$iconset"
sed "s/@VERSION@/$version/g" "$here/Info.plist" > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"

# 4. The disk image: the application and a link to drag it to.
ln -s /Applications "$work/image/Applications"
hdiutil create -volname "wiim-rs $version" -srcfolder "$work/image" -ov -format UDZO \
    "$dist/wiim-rs-$version-macos-universal.dmg"

# 5. The programs alone, for the terminal.
name="wiim-rs-$version-macos-universal"
mkdir "$work/$name"
cp "$work/wiim-rs" "$work/wiim" README.md "$work/$name/"
codesign --force --sign - "$work/$name/wiim-rs" "$work/$name/wiim"
tar -C "$work" -czf "$dist/$name.tar.gz" "$name"

ls -l "$dist"
