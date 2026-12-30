#!/bin/bash
# Developer packaging only. The installed app contains one Rust executable.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/.." && pwd)"
test "$(uname -m)" = arm64
mkdir -p "$root/dist"
out="$(mktemp -d "$root/dist/mac.XXXXXXXX")"
image="$out/image"
app="$image/CS2Kit for Mac.app"
mkdir -p "$app/Contents/"{MacOS,Resources}
export MACOSX_DEPLOYMENT_TARGET=15.0
rustc --edition 2021 -D warnings --test "$here/main.rs" -o "$out/check-tests"
"$out/check-tests"
rm "$out/check-tests"
# Panic locations survive symbol stripping. Remap the source directory before signing.
binary="$app/Contents/MacOS/CS2Kit"
rustc --edition 2021 -D warnings -O -C strip=symbols --remap-path-prefix "$here=native" "$here/main.rs" -o "$binary"
if LC_ALL=C grep -aF -e "$here" -e '/Users/' -e '/private/var/folders/' "$binary" >/dev/null; then
  echo 'Unexpected local build path in the Mac executable' >&2
  exit 1
else
  test "$?" -eq 1
fi
cp "$root/assets/cs2kit.icns" "$app/Contents/Resources/"
cp "$here/Info.plist" "$app/Contents/"
plutil -lint "$app/Contents/Info.plist"
identity=-
variant=Preview
if [[ ${1:-} == --release ]]; then
  identity="${CS2KIT_DEVELOPER_ID:?Set a Developer ID Application identity}"
  [[ $identity == "Developer ID Application: "* ]]
  : "${CS2KIT_NOTARY_PROFILE:?Set a notarytool keychain profile}"
  variant=Release
  codesign --options runtime --timestamp --sign "$identity" "$app"
else
  [[ $# -eq 0 ]]
  codesign --sign - "$app"
fi
codesign --verify --deep --strict "$app"
ln -s /Applications "$image/Applications"
cp "$here/Install.txt" "$image/"
cp "$root/LICENSE" "$image/LICENSE.txt"
dmg="$out/CS2Kit-0.2.1-$variant.dmg"
hdiutil create -quiet -volname "CS2Kit for Mac" -srcfolder "$image" -format UDZO "$dmg"
if [[ $variant == Release ]]; then
  codesign --timestamp --sign "$identity" "$dmg"
  xcrun notarytool submit "$dmg" --keychain-profile "$CS2KIT_NOTARY_PROFILE" --wait
  xcrun stapler staple "$dmg"
  xcrun stapler validate "$dmg"
  spctl --assess --type open --context context:primary-signature -v "$dmg"
fi
hdiutil verify -quiet "$dmg"
shasum -a 256 "$dmg"
printf '%s\n' "$dmg"
