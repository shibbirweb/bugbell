#!/usr/bin/env bash
# Wraps an already built release binary in dist/Bugbell.app and signs the bundle ad hoc.
# It never builds or picks the binary itself: the CI build job and the Release workflow pass it in.
#
# Usage: scripts/bundle-macos.sh <path to the bugbell release binary>
set -euo pipefail

binary_path="${1:-}"
if [ -z "$binary_path" ] || [ ! -f "$binary_path" ]; then
  echo "usage: scripts/bundle-macos.sh <path to the bugbell release binary>" >&2
  exit 1
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
version="$(awk -F '"' '/^\[/ { in_package = ($0 == "[package]") } in_package && /^version = / { print $2; exit }' "$repo_root/Cargo.toml")"
if ! [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "bundle-macos: Cargo.toml [package] version is not X.Y.Z: '$version'" >&2
  exit 1
fi

app_path="$repo_root/dist/Bugbell.app"
rm -rf "$app_path"
mkdir -p "$app_path/Contents/MacOS" "$app_path/Contents/Resources"

cp "$binary_path" "$app_path/Contents/MacOS/bugbell"
chmod 755 "$app_path/Contents/MacOS/bugbell"

sed "s/__VERSION__/$version/g" "$repo_root/resources/macos/Info.plist" > "$app_path/Contents/Info.plist"
plutil -lint "$app_path/Contents/Info.plist"

iconutil -c icns "$repo_root/resources/icons/AppIcon.iconset" -o "$app_path/Contents/Resources/AppIcon.icns"

codesign --force --deep --sign - "$app_path"
codesign --verify --verbose "$app_path"

echo "Bundled Bugbell $version at $app_path"
