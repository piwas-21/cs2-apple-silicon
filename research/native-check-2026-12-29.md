# First native preflight and installation record

**CONFIRMED** on 2026-12-29. Apple M2 Pro, 32 GiB, macOS 27.3.1 build 26C91.
The [installation record](runtime-support-2026-12-29.md) describes the isolated
Steam run. The two setup passes used distinct prefixes and the second reused
the verified downloads. No game files were moved. Steam sign-in was not performed.

| Check | Observation | Remaining test |
|---|---|---|
| Source install | Fresh setup and cached setup both completed step 7 | Another physical Mac |
| Steam bootstrap | Initial stall, then update and login window after scoped workaround | User sign-in and proxy networks |
| Second prefix | Automatic steam.exe winhttp override present, Steam.exe installed | Separate client update |
| Launcher | New target parent with a space in its path, applet passed strict signature verification | New Mac account and quarantined DMG |
| Native preview | Window displayed and Check Again refreshed. Three Rust tests passed | Light mode, VoiceOver and alternate hardware |
| Distribution | Ad hoc build verified locally with codesign | Developer ID, notarization, upgrade and rollback |
| Rendering and audio | Not measured with this package selection | Offline practice, audio, input and HDMI |
| Online play | Not tested | Separate project acceptance protocol |

## Architecture evidence

Ran `file` on each file and confirmed the Wine loader with `lipo -archs`.

| Component | Format and architecture |
|---|---|
| Check.app GUI and bundled preflight helper | Mach-O arm64 |
| Sikarugir wine, wineserver and DXMT winemetal.so | Mach-O x86_64 |
| Updated Steam.exe inside the isolated prefix | PE32+ x86-64 |
| Existing CS2 executable inspected read-only outside the test prefix | PE32+ x86-64 |

An ARM64 launcher leaves the current translation requirement intact. **UNKNOWN**
whether a future system with restricted translation can support the entire chain.
No alternative emulator is qualified.

## Measurement boundary

**CONFIRMED** on this host the standalone Rust helper returned schema 1 with
the expected CPU, OS and Rosetta observations in eight subprocess invocations.
Used Python perf_counter_ns around subprocess.check_output and JSON decoding,
discarding the first three runs. Five elapsed times in ms were 11.61, 11.10,
11.58, 11.68 and 12.30. The median was 11.61 ms. This measures a warm local
diagnostic command during development. It excludes SwiftUI startup, network
access, Steam and the game. It is not a release budget or a performance comparison.

**UNKNOWN** frame pacing, map performance and thermal effects. Follow the
[benchmark protocol](../docs/benchmarking.md) on a dedicated machine. Do not copy
older game results into a record for this runtime.

## Record the next run

Use one row per device and package set. Include failure stage and redacted log
observations. Keep usernames, paths, account IDs, codes and QR images out of reports.

| Chip / GPU / RAM | OS build | Runtime / Steam / game revisions | Display / power | Install / login / offline | Recovery | Link to benchmark evidence |
|---|---|---|---|---|---|---|
| M1 Air 8 GiB target | unknown | unknown | unknown | untested | untested | not measured |
| M3 target | unknown | unknown | unknown | untested | untested | not measured |
| M4 target | unknown | unknown | unknown | untested | untested | not measured |
| M5 target | unknown | unknown | unknown | untested | untested | not measured |
