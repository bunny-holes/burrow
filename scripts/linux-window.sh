#!/usr/bin/env bash
# The preview job runs this on a fresh Xvfb display with only the packaged app:
#   linux-window.sh x11|wayland path/to/burrow
# It leaves linux-<display>.png and linux-<display>.log, also when a check fails.
set -euo pipefail

display=$1
picture=linux-$display.png
exec > >(tee "linux-$display.log") 2>&1
trap 'kill $(jobs -p) 2>/dev/null || true' EXIT

if [[ "$display" == wayland ]]; then
  # weston's X11 backend has the seat GPUI asks for; its headless one has none.
  weston --backend=x11-backend.so --use-pixman --width=1500 --height=950 --socket=burrow --idle-time=0 &
  for _ in {1..50}; do [[ -S "$XDG_RUNTIME_DIR/burrow" ]] && break; sleep 0.2; done
  env -u DISPLAY WAYLAND_DISPLAY=burrow "$2" &
  pid=$!
  window=root
else
  env -u WAYLAND_DISPLAY "$2" &
  pid=$!
  window=$(timeout 45 xdotool search --sync --onlyvisible --limit 1 --pid "$pid")
  xdotool getwindowgeometry "$window"
fi

sleep 5
import -window "$window" "$picture"
kill -0 "$pid"
# A mapped window can still be blank, so count the light scheme's accent: the power button has about 2,200 pixels of it
# and this computer's card about 10,000. Neither is enough alone.
accent=$(convert "$picture" -fill black +opaque '#ed5f1e' -fill white -opaque '#ed5f1e' -format '%[fx:round(mean*w*h)]' info:)
echo "$picture: $(identify -format '%wx%h, %k colours' "$picture"), $accent accent pixels"
test "$accent" -gt 11000
