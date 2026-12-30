# CS2Kit for Mac

An Apple Silicon launcher written in Rust. AppKit draws the window. The preview
uses macOS 15 or later, Metal, Rosetta and about 90 GiB free including the game.
Only an M2 Pro on macOS 27.3.1 has been exercised so far. The game size can change.

## Install from Finder

1. Open the **CS2Kit** disk image from a trusted source. Drag **CS2Kit for Mac**
   to **Applications**, eject the image and open the app there.
2. The preview is locally signed. If macOS cannot verify the developer, review
   [Apple’s instructions](https://support.apple.com/en-us/102445) for a trusted
   app under **System Settings → Privacy & Security**. Leave system protections
   enabled. Stop if macOS reports damage or malware.
3. Follow the Mac prompts for Rosetta if needed. Click **Install Steam**. Keep
   proxy discovery enabled on a network that needs automatic proxy detection.
4. Click **Open Steam**. Allow both stages of the Steam update to finish.
   Sign in only inside Steam. In Library, select Counter-Strike 2 and install
   it in the default Windows library. Keep macOS Steam away from that library.
5. Click **Play CS2** or start the game from this Windows Steam window.
   The launcher requests windowed 1080p or 720p through Steam. If Steam asks
   you to log in, finish there and use its Play button.

### Frame timing in 0.2.2

Quit CS2 and Windows Steam before replacing 0.2.1. Open Steam from the
new app so it inherits the new graphics settings. No Repair is needed for
that upgrade. The app now uses a private DXMT database in Application
Support → CS2Kit Mac → shaders. The first run may pause as new shaders
are cached. Existing caches elsewhere stay untouched.

- **Cap at 60 FPS** asks CS2 to limit game and menu rates for normal play.
  Leave it unchecked to preserve the game's own target. CS2 and Steam Cloud
  may save settings. A cap cannot guarantee smooth frames.
- **Log play** enables console logging for a normal launch. **Dust II practice**
  always requests both logging and a 60 FPS cap. Recording adds disk writes.
- Play a round, quit CS2 and select **Frame report**. The first line uses
  the last complete CS2 performance summary with average and first-percentile
  FPS and the 99th-percentile frame time. The second counts slow frames
  reported by CS2 in the last 8 MiB of the console log, potentially spanning
  multiple rounds. It flags entries where Client Rendering accounted for
  over half the exclusive time. A previous log can remain after an unlogged
  launch. Missing samples cannot establish smooth gameplay.
- **Copy diagnostics** after a report includes the summary. Keep the original
  log private. It can contain names, addresses and chat. See the
  [measurements and limitations](../research/native-pacing.md).

### Upgrading from 0.2.0

If you already installed 0.2.0, replace the app in Applications, close the
game, then choose **Quit Steam → Repair → Check**. Check should report DXMT
0.81. The first upgrade needs the new graphics download. Setup reuses
verified Wine files and keeps the existing game. A later repair can rebuild
from either verified 0.2.1 slot without downloading the runtime again.
Steam itself may still need a connection.

For a local test, select **720p** and **Dust II practice**, then **Play CS2**. This requests a local map with a 60 FPS cap.
Steam can still synchronize cloud data. CS2 writes logs that can contain
personal details. Keep them private. The app looks for a fresh local connection
and checks that the game stays open for 30 seconds. Only the result goes into
diagnostics. This check cannot judge image quality, sound or controls.

## Recovery

- **Check** verifies the installed runtime against the release fingerprint,
  starts Wine with its version flag, and checks Steam and Metal support.
  If a game file changed within the same build, use Steam’s **Properties →
  Installed Files → Verify integrity**. The first local fingerprint of each
  build is a change detector, not proof of authenticity.
- Quit CS2, then click **Quit Steam**. It sends a normal shutdown request only
  when this copy of Wine and the Steam executable can both be identified.
  If the app cannot confirm ownership, use Steam’s own Exit menu.
- **Repair** restages Wine, DXMT and support libraries from verified local files
  or checked downloads,
  reapplies bottle settings and installs Steam if missing. It keeps games
  and account data. **Restore** switches back to the preceding verified runtime
  after a repair. It cannot undo Steam updates or roll back game data.
- **Copy diagnostics** puts hardware, storage, versions, installation status
  and the last action result on the clipboard. It never uploads a report.
- Replace the app in Applications to update it. To remove the launcher, quit
  Steam and move the app to Trash. Game files, settings and the Windows
  client remain in the user Library under Application Support → CS2Kit Mac.
  The original CLI installation stays separate. There is no automatic migration.

## Build and verification

Maintainers need an Apple Silicon Mac with a recent Rust compiler (1.89 or newer)
and the macOS SDK. Run `./native/build.sh` from the checkout. The script runs
offline tests, builds the single arm64 executable with rustc, signs and verifies
the app, packages the image with an Applications link, then verifies the DMG.
The installed app contains no scripts, Python, Swift, third-party crates,
Wine files or Valve software. It uses Apple frameworks and system libraries
including libarchive and CommonCrypto. Downloads use macOS curl over HTTPS.
The app invokes system tools by absolute path with argument arrays.

For an Apple distribution build, set CS2KIT_DEVELOPER_ID to the Developer ID
Application identity and CS2KIT_NOTARY_PROFILE to an existing notarytool
Keychain profile. Run `./native/build.sh --release` on a trusted signing Mac.
This path requires the identity, applies the hardened runtime, signs the DMG,
submits it, staples the ticket and checks Gatekeeper. Never publish failed
builds. Verify a downloaded copy on another account before claiming support.

The [library manifest](libraries.tsv) records relative source member,
destination name and SHA-256. To check both reviewed packages offline,
compile `rustc --edition 2021 native/inventory.rs -o dist/cs2kit-inventory`
and run that tool with the local Devel and Staging 11.23 archive paths,
in that order. Both must match the pinned archive and every selected file.
No downloaded code executes during that check.

See the [delivery plan](../docs/project/native-roadmap.md) and
[device checks](../research/native-mac-2026-12-30.md).
