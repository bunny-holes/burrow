#!/usr/bin/env bash
# The preview job runs this on a fresh X display with only the packaged app.
set -euo pipefail

"$1" &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
window=$(timeout 45 xdotool search --sync --onlyvisible --limit 1 --pid "$pid")
sleep 5
kill -0 "$pid"
xdotool getwindowgeometry "$window"
import -window "$window" linux.png
# A mapped window with a blank surface is not a working desk.
test "$(identify -format %k linux.png)" -gt 16
