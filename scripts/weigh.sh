#!/bin/sh
# Memory and CPU time of the app at rest and with the panel open: weigh.sh <DaysLeft.app> [seconds]
# Runs on a scratch folder, so the real events are left alone. Quits any DaysLeft that is running.
set -eu
app="$1"
rest="${2:-60}"
dir="$(mktemp -d /tmp/daysleft-weigh.XXXX)"
echo '{"welcomed":true}' > "$dir/state.json"
pkill -x days-left || true
sleep 1
webkit() { pgrep -f 'com.apple.WebKit' | sort; }
webkit > "$dir/before"
open --env DAYSLEFT_DIR="$dir" "$app"
sleep 20
pid="$(pgrep -x days-left)"
size() { footprint "$1" 2> /dev/null | awk '/Footprint:/ { for (i = 1; i < NF; i++) if ($i == "Footprint:") print $(i + 1), $(i + 2) }'; }
cpu() { ps -o time= -p "$pid" | tr -d ' '; }
echo "at rest, never opened: $(size "$pid")"
a="$(cpu)"
sleep "$rest"
echo "CPU time over $rest s at rest: $a to $(cpu)"
open "$app"
sleep 4
echo "panel open: app $(size "$pid")"
webkit | comm -13 "$dir/before" - | while read -r p; do echo "  web view $(ps -o comm= -p "$p" | sed 's/.*WebKit\.//;s/\..*//') $(size "$p")"; done
# A second app in front takes the focus, which closes the panel.
open -a Finder
sleep 26
echo "26 s after closing: app $(size "$pid"), web view processes left: $(webkit | comm -13 "$dir/before" - | wc -l | tr -d ' ')"
pkill -x days-left
