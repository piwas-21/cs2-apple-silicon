#!/bin/bash
# Build the isolated, read-only development preview on an Apple Silicon Mac.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/.." && pwd)"
parent="$root/dist"
mkdir -p "$parent"
out="$(mktemp -d "$parent/check.XXXXXXXX")"
app="$out/CS2Kit Check.app"
mkdir -p "$app/Contents/"{MacOS,Helpers,Resources}
export MACOSX_DEPLOYMENT_TARGET=13.0
rustc --edition 2021 --test "$here/preflight.rs" -o "$out/check-tests"
"$out/check-tests"
rm "$out/check-tests"
rustc --edition 2021 -O "$here/preflight.rs" -o "$app/Contents/Helpers/preflight"
swiftc -parse-as-library -O -target arm64-apple-macos13.0 "$here/Check.swift" -o "$app/Contents/MacOS/Check"
cp "$root/assets/cs2kit.icns" "$app/Contents/Resources/"
cp "$here/Info.plist" "$app/Contents/"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app/Contents/Helpers/preflight"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
"$app/Contents/Helpers/preflight"
printf '%s\n' "$app"
