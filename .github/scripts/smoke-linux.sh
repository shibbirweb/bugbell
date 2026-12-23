#!/usr/bin/env bash
# Starts the built app on a virtual display with an empty home folder, once on a desktop with a tray and once without.
# Bugbell has no token there, so it opens Settings and never asks Sentry.
#
# Usage: .github/scripts/smoke-linux.sh <path to the bugbell binary> <folder for the pictures>
set -euo pipefail

if [ "${1:-}" != "--on-display" ]; then
  mkdir -p "$2"
  for desktop in with-tray without-tray; do
    xvfb-run -a -s "-screen 0 1280x900x24" dbus-run-session -- "$0" --on-display "$desktop" "$1" "$2"
  done
  exit 0
fi

desktop="$2"
binary_path="$(realpath "$3")"
picture_folder="$(realpath "$4")"
script_folder="$(cd "$(dirname "$0")" && pwd)"
home_folder="$(mktemp -d)"
icon_file="$home_folder/tray-icon"
export HOME="$home_folder"
unset XDG_CONFIG_HOME XDG_DATA_HOME WAYLAND_DISPLAY

fail() {
  echo "::error::$desktop: $1"
  cat "$home_folder/app.log"
  xwininfo -root -tree
  exit 1
}

has_window() {
  xwininfo -root -tree | grep -q "\"$1\""
}

# An empty window has one or two colours, one with text in it has many more.
shows_content() {
  local color_count
  color_count="$(import -window "$1" png:- | identify -format '%k' -)"
  echo "$desktop: $1 shows $color_count colours"
  [ "$color_count" -gt 20 ]
}

openbox &
if [ "$desktop" = "with-tray" ]; then
  python3 "$script_folder/tray_desktop.py" host "$icon_file" &
  sleep 2
fi

RUST_BACKTRACE=1 BUGBELL_GRAPHICS_LOG=1 "$binary_path" > "$home_folder/app.log" 2>&1 &
app_pid=$!
sleep 10
import -window root "$picture_folder/linux-$desktop.png"
kill -0 "$app_pid" || fail "Bugbell stopped within ten seconds"
has_window "Bugbell Settings" || fail "Settings did not open"
shows_content "Bugbell Settings" || fail "Settings is empty"

if [ "$desktop" = "with-tray" ]; then
  [ -s "$icon_file" ] || fail "no tray icon was registered"
  if has_window "Review Issues"; then
    fail "the Issue window opened by itself"
  fi
  python3 "$script_folder/tray_desktop.py" click "$icon_file" "Review issues"
  sleep 3
  import -window root "$picture_folder/linux-$desktop-issues.png"
  has_window "Review Issues" || fail "the menu did not open the Issue window"
  shows_content "Review Issues" || fail "the Issue window is empty"
  timeout 5 "$binary_path" || fail "a second start did not leave it to the first one"
  kill -0 "$app_pid" || fail "a second start ended the first one"
  python3 "$script_folder/tray_desktop.py" click "$icon_file" "Quit Bugbell"
  timeout 10 tail --pid="$app_pid" -f /dev/null || fail "Quit did not end Bugbell"
  wait "$app_pid" || fail "Bugbell ended with an error"
else
  has_window "Review Issues" || fail "without a tray the Issue window must open"
  shows_content "Review Issues" || fail "the Issue window is empty"
  kill "$app_pid"
  wait "$app_pid" || true
fi
if grep -q "panicked" "$home_folder/app.log"; then
  fail "Bugbell panicked"
fi
cat "$home_folder/app.log"
echo "$desktop: Bugbell runs."
