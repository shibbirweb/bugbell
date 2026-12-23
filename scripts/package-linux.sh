#!/usr/bin/env bash
# Packs an already built release binary into release/Bugbell-<version>-linux-x86_64.tar.gz, with its SHA-256 file.
# CI and the Release workflow both use it.
#
# Usage: scripts/package-linux.sh <path to the bugbell release binary>
set -euo pipefail

binary_path="${1:-}"
if [ -z "$binary_path" ] || [ ! -f "$binary_path" ]; then
  echo "usage: scripts/package-linux.sh <path to the bugbell release binary>" >&2
  exit 1
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
version="$(awk -F '"' '/^\[/ { in_package = ($0 == "[package]") } in_package && /^version = / { print $2; exit }' "$repo_root/Cargo.toml")"
app_id="io.github.shibbirweb.bugbell"
package_name="Bugbell-$version-linux-x86_64"
package_path="$repo_root/dist/$package_name"

rm -rf "$package_path"
mkdir -p "$package_path" "$repo_root/release"
install -m 755 "$binary_path" "$package_path/bugbell"
install -m 644 "$repo_root/resources/linux/$app_id.desktop" "$repo_root/resources/linux/INSTALL.txt" \
  "$repo_root/LICENSE.md" "$repo_root/THIRD_PARTY_NOTICES.md" "$package_path/"
install -m 644 "$repo_root/resources/icons/AppIcon.iconset/icon_256x256.png" "$package_path/$app_id.png"

tar -czf "$repo_root/release/$package_name.tar.gz" --owner=0 --group=0 -C "$repo_root/dist" "$package_name"
cd "$repo_root/release"
sha256sum "$package_name.tar.gz" > "$package_name.tar.gz.sha256"
tar -tzvf "$package_name.tar.gz"
