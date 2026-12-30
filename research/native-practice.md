# CS2Kit 0.2.1 local practice and recovery

## What ran

One Apple M2 Pro with 32 GiB on macOS 27.3.1, Rosetta, Sikarugir Wine
10.0_6 with MSync, Windows Steam and CS2 build 27459479. The test used
a separate home, prefix and Steam library. Game files came from an APFS
copy with separate inodes. The user signed into Windows Steam. No login
was copied. Steam Cloud can still sync the account across installations.
The existing library, Wine tree and prefix matched their pre-test metadata
baseline, with separate hashes for the game executable, manifest and registry.

## Graphics and gameplay

- DXMT 0.80 repeatedly exited during startup or map loading. Restoring access
  to the five omitted support libraries did not resolve this. A separate Vulkan
  trial reached a local connection and exited after a queue submission error.
  Neither result identifies the exact failing upstream code.
- With [DXMT 0.81](https://github.com/3Shain/dxmt/releases/tag/v0.81) the game
  process mapped the new x86-64 graphics files. A direct Wine launch with the
  isolated Steam session running created a Direct3D 11 swap chain, connected
  over loopback and completed four local Dust II rounds with bots. The first
  round ended in a bomb detonation. CS2 closed normally with exit code zero.
  The test used a 1280 × 720 window, borderless mode,
  a requested 60 FPS cap and local logging. CS2 logged missed presentation
  events and a 452 ms frame. A cap is not a measured frame rate.
- The previous Steam process stopped responding to shutdown after the failed
  launch trials. Test cleanup required terminating the isolated client after
  the game exited. CS2Kit itself sends only a normal shutdown request.
- After Repair, the native Rust launch action ran through Windows Steam
  1797911173 with the complete 0.81 runtime. Steam finished its DirectX setup,
  CS2 initialized sound at 44.1 kHz, and the launcher confirmed a fresh
  Dust II connection and another 30 seconds of process activity. Server
  logs confirmed a completed round and a 1–0 CT score. This test invoked the
  app's Rust action from a local harness. The Check button in a copy from
  the DMG independently verified the installation. Steam recorded CS2 exit code zero, then Quit Steam closed the upgraded client normally.
- The practice option passes launch arguments to Steam. It checks the mapped
  Wine and game executables, a new console log, Dust II server creation,
  loopback connection and client sign-on in order. It watches for another
  30 seconds. This is a startup check only. No raw console lines are exported.
- No synthetic player input, matchmaking, changes to Valve binaries or
  competitive testing. Mouse feel, audio, steady frame rates, other chips,
  clean-account distribution and Apple notarization remain unverified.

## Dependencies and repair

The [native inventory](../native/libraries.tsv) selects 39 support files
totaling 53,473,292 bytes. Version 0.2.0 selected 44 totaling 88,669,532
bytes. The x86-64 load commands and loader references no longer require the
private XML, XSLT, LZMA and two ICU files. System XML remains available.
Both pinned Wine support archives yielded the same selected hashes. This
saves 35,196,240 installed support bytes per slot. The support archive
download size is unchanged. The new DXMT download is 35,092,578 bytes.

The new runtime contains 4,730 pinned files. Fresh archive staging and
local staging without a download cache produced the same
[fingerprint](../native/integrity.rs). The upgrade test copied a verified
0.2.0 slot, replaced the selected graphics files using the pinned archive,
then switched to 0.2.1, back to 0.2.0 and forward again. Each step checked
the prefix Metal bridge against the selected slot and ran Wine's version
probe. A unit test simulates a failed receipt write. A power interruption
between file replacements can still require Repair.

The launcher is arm64 Rust with no package dependencies. The game still uses
Windows Steam, Wine, Rosetta and DXMT. An ARM64 library in the upstream
archive does not establish a working native ARM64 Windows environment.
