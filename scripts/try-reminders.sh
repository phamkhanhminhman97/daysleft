#!/bin/sh
# Fails unless macOS keeps all 50 reminders, before and after every one of them moves to another
# hour: try-reminders.sh <DaysLeft.app>. Open the installed app afterwards to put its own back.
set -eu
app="$1"
dir="$(mktemp -d /tmp/daysleft-many.XXXX)"
{
    printf '{"version":1,"events":['
    for d in 1 3 5 7 9 11 13; do
        [ "$d" = 1 ] || printf ,
        printf '{"id":"m%s","name":"Thử %s","calendar":"solar","day":%s,"month":1,"repeat":"monthly","remind":[1]}' "$d" "$d" "$d"
    done
    printf ']}'
} > "$dir/events.json"
result=0
for hour in 07 09 11; do
    pkill -x days-left || true
    sleep 1
    echo "{\"hour\":\"$hour:00\",\"welcomed\":true}" > "$dir/state.json"
    open --env DAYSLEFT_DIR="$dir" --stderr "$dir/err.log" "$app"
    sleep 5
    "$app/Contents/MacOS/days-left" --check > "$dir/check.txt"
    held="$(awk '/^waiting/ { print $3 }' "$dir/check.txt")"
    echo "$hour:00 $held of 50"
    [ "$held" = 50 ] || result=1
done
grep 'did not keep' "$dir/err.log" && result=1
pkill -x days-left || true
exit "$result"
