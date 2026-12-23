#!/usr/bin/env bash
# Packs an already built release binary into release/Bugbell-<version>-windows-x86_64.zip, with its SHA-256 file. It
# runs in Git Bash with 7-Zip, as on GitHub's Windows runners. CI and the Release workflow both use it.
#
# Usage: scripts/package-windows.sh <path to bugbell.exe>
set -euo pipefail

binary_path="${1:-}"
if [ -z "$binary_path" ] || [ ! -f "$binary_path" ]; then
  echo "usage: scripts/package-windows.sh <path to bugbell.exe>" >&2
  exit 1
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
version="$(awk -F '"' '/^\[/ { in_package = ($0 == "[package]") } in_package && /^version = / { print $2; exit }' "$repo_root/Cargo.toml")"
zip_name="Bugbell-$version-windows-x86_64.zip"
package_path="$repo_root/dist/windows"

rm -rf "$package_path" "$repo_root/release/$zip_name"
mkdir -p "$package_path" "$repo_root/release"
cp "$binary_path" "$package_path/Bugbell.exe"
cp "$repo_root/LICENSE.md" "$repo_root/THIRD_PARTY_NOTICES.md" "$package_path/"

(cd "$package_path" && 7z a "../../release/$zip_name" Bugbell.exe LICENSE.md THIRD_PARTY_NOTICES.md)
cd "$repo_root/release"
# Git Bash marks the name with a star, which other checkers do not all understand.
sha256sum "$zip_name" | sed 's/ \*/  /' > "$zip_name.sha256"
7z l "$zip_name"
cat "$zip_name.sha256"
