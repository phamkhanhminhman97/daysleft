#!/bin/sh
# Builds DaysLeft.app into dist/, signed for this Mac only.
set -eu
cd "$(dirname "$0")/../app"
npx --yes @tauri-apps/cli@2.13.1 build --bundles app
target="$(cargo metadata --format-version 1 --no-deps | sed 's/.*"target_directory":"\([^"]*\)".*/\1/')"
mkdir -p ../dist
ditto "$target/release/bundle/macos/DaysLeft.app" ../dist/DaysLeft.app
# Without a certificate, macOS tells builds apart by their contents. Each update would then be another
# app to it, and the reminders set by the last one would neither fire nor give up their places. This
# rule makes every build with our identifier the same app.
id="$(plutil -extract CFBundleIdentifier raw ../dist/DaysLeft.app/Contents/Info.plist)"
codesign --force --sign - --options runtime -r="designated => identifier \"$id\"" ../dist/DaysLeft.app
codesign --verify --strict ../dist/DaysLeft.app
echo "built dist/DaysLeft.app"
