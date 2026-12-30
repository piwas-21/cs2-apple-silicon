# Native Mac installer acceptance record

This record covers 0.2.0. See the [0.2.1 practice and upgrade record](native-practice.md)
for the newer runtime, support library inventory and game results.

**CONFIRMED** on one Apple M2 Pro, 32 GiB, macOS 27.3.1. Test homes were
separate folders with spaces in their names under one local Mac account.
The existing Steam library, launcher and real Wine prefixes were left alone.

| Area | Observation | Remaining test |
|---|---|---|
| Setup | Downloaded and installed in an empty home from the native UI. The first prototype displayed stale state. After waiting for system.reg, the app copied from the DMG switched to Open Steam in 55.8 seconds. | Standard account on another Mac, network loss and managed proxy |
| Packaging | Attached read-only, copied the app, ejected, verified the local signature and launched the copy. Rust tests passed. | Developer ID, notarization and browser quarantine on another Mac |
| Runtime | The initial 4,736-file runtime was reduced to 4,735 files. Both support archives independently matched the 44-row inventory. | Full source and licence inventory, independent builds and hosting |
| Steam | Steam installed both update stages, restarted and the log reported a visible DesktopLoginWindow. A second launch without disabling the CEF sandbox also reached the login window. | Manual account sign-in, download and game launch |
| Shutdown | After self-update ps exposed no Wine prefix. Matching the two mapped executables by device and inode identified the client. A normal shutdown request succeeded and the client exited. | Multiple live bottles with similar names |
| Repair | Reinstalled from verified cache, refused restore during a different running Steam, then restored the earlier runtime and verified it after Steam quit. | Crash recovery at every transition, migration, updates between different runtime versions |
| Translation | arm64 app. Successfully ran the Intel slice of the system true command, Wine and Steam under translation. | No general Rosetta replacement established |
| Performance | Launcher reports local action duration and offers windowed 720p and 1080p requests through Steam. | Actual FPS, frame times, audio, input, sleep and external displays |

## Rechecking a runtime revision

The runtime manifest is a SHA-256 of sorted UTF-8 lines. For each regular file
under the staged runtime, concatenate its lowercase SHA-256, two spaces, its
relative path and a newline. Skip the root receipt and Finder metadata. Reject
links. Compare independently unpacked trees before changing the app pin.
The measured release digest is pinned in the
[Rust verifier](../native/integrity.rs) and is
`2d8d76d817a33a5321f5237ab6e3cd287e4c93ae9c7a2df80095759873d5e6e8`.
Each support file also has a [separate checksum](../native/libraries.tsv).
The app refuses to launch a modified runtime. The game detector independently
tracks local binary changes within each Steam build.

## Next device run

Record the chip, RAM, OS version, available space, proxy mode, Steam build,
game build and display resolution. Never include a path, account identifier,
QR code or credentials. Start with an empty user account, install from a
browser download, verify sign-in manually, and use an offline practice map.
Record the first failure separately from any steps that could not be tested.
For repeatable game measurements follow the [benchmark protocol](../docs/benchmarking.md).
No competitive readiness or performance claim follows from setup success.

## Mac deployment targets and dependency selection

**CONFIRMED** using otool on the x86-64 slice. The DXMT winemetal.so load
command specifies macOS 15.0. The optional libvulkan.1.dylib from the CLI
selection specifies macOS 26.0. No load command for it was found in Wine or
the selected support files. Wine win32u.so references libMoltenVK.dylib
directly. Keep MoltenVK and omit the extra loader from the native app’s
selection. The 44 selected library files total 88,669,532 bytes. The public
DMG requires macOS 15 in Finder and in the executable to match the graphics
requirement. On-disk targets do not establish that the stack works on every
later macOS version.
