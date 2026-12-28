#!/bin/sh
# Builds the app, puts it in Applications and opens it.
set -eu
cd "$(dirname "$0")/.."
command -v cargo > /dev/null || { echo "Rust is missing: brew install rust"; exit 1; }
command -v npx > /dev/null || { echo "Node is missing: brew install node"; exit 1; }
sh scripts/bundle.sh
pkill -x days-left || true
sleep 1
ditto dist/DaysLeft.app /Applications/DaysLeft.app
open /Applications/DaysLeft.app
echo "DaysLeft is on the menu bar."
