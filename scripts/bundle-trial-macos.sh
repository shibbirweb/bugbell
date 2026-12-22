#!/usr/bin/env bash
# Trial only, never merged. Wraps the gpui-trial release binary in its own app with its own bundle identifier.
#
# Usage: scripts/bundle-trial-macos.sh <path to the gpui-trial release binary>
set -euo pipefail

binary_path="$1"
repo_root="$(cd "$(dirname "$0")/.." && pwd)"
app_path="$repo_root/dist/Bugbell GPUI Trial.app"
rm -rf "$app_path"
mkdir -p "$app_path/Contents/MacOS" "$app_path/Contents/Resources"
cp "$binary_path" "$app_path/Contents/MacOS/gpui-trial"
chmod 755 "$app_path/Contents/MacOS/gpui-trial"
sed -e 's/io\.github\.shibbirweb\.bugbell/io.github.shibbirweb.bugbell.trial/' \
  -e 's/<string>bugbell</<string>gpui-trial</' \
  -e 's/<string>Bugbell</<string>Bugbell GPUI Trial</' \
  -e 's/__VERSION__/0.0.0/' \
  "$repo_root/resources/macos/Info.plist" > "$app_path/Contents/Info.plist"
plutil -lint "$app_path/Contents/Info.plist"
iconutil -c icns "$repo_root/resources/icons/AppIcon.iconset" -o "$app_path/Contents/Resources/AppIcon.icns"
codesign --force --deep --sign - "$app_path"
codesign --verify --verbose "$app_path"
