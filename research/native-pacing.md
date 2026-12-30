# CS2Kit 0.2.2 frame timing

## What changed

[DXMT 0.81](https://github.com/3Shain/dxmt/blob/v0.81/src/dxmt/dxmt_shader_cache.cpp#L21-L33)
treats `DXMT_SHADER_CACHE=0` as a disable switch. Passing a folder in
that variable left caching enabled in the default per-executable location.
The app now sets it to 1 and sets `DXMT_SHADER_CACHE_PATH` to an absolute
private directory that survives Repair. No cache is imported or cleared.
The first launch after this change can compile shaders again. Quit Steam
before upgrading so that a running client does not retain its old environment.

The app reads hardware, OS and available storage with Darwin APIs, removing
four startup commands involving sysctl, sw_vers and df. Inactive windows
skip installation polling. Once practice connects, a kernel exit notification
replaces repeated ps and lsof launches for 30 seconds. Both game and Wine
mappings must still match at the end. Restricted systems retain polling and
require the same PID. Practice drops extra server logging and keeps console
logging. Normal play defaults to neither a forced cap nor logging.

[The 39 support files](../native/libraries.tsv) still have load commands or
runtime loader references. For example, libavformat and libfreetype request
different bzip2 filenames even though the files have the same digest. The
probe also initialized MoltenVK through Wine. Removing more files requires
a rebuilt runtime or evidence that the associated paths are unnecessary.
The native app itself has no third-party Rust crates.

## Reproducible graphics experiment

One M2 Pro, 32 GiB, macOS 27.3.1, AC power, Rosetta, Sikarugir 10.0_6,
MSync, DXMT 0.81. An isolated Wine prefix ran the [C++ probe](../native/tools/pacing.cpp)
without Steam or game files. Compile on the development machine with MinGW-w64.

```sh
x86_64-w64-mingw32-g++ -std=c++17 -Wall -Wextra -Werror -O2 -static \
  native/tools/pacing.cpp -o PacingProbe.exe -ld3d11 -ld3dcompiler -ldxguid
```

Use a dedicated Wine prefix with the verified runtime, its Metal bridge and
the same Windows compatibility profile as the game. Use a separate home and
run from a writable test directory. Set `DXMT_SHADER_CACHE=1`. For each of
five pairs create a new directory and set `DXMT_SHADER_CACHE_PATH` to its
absolute path. Run `wine PacingProbe.exe` twice per pair, capturing stdout
separately. This executable is never shipped in the app.

The first pass creates and draws 32 pixel shaders after HLSL compilation,
using a 1280 × 720 window and Present(0, 0). Each process then discards
three warm-up blocks and measures five blocks of 180 submissions. Report
the median across the five first passes, and the median of 25 block values
in each condition. Each database had 33 entries after the pair.

| DXMT database | First pass in ms | Submissions/s | Median interval in ms | P99 in ms | Intervals over 50 ms |
|---|---:|---:|---:|---:|---:|
| Empty | 308.30 | 119.97 | 7.97 | 16.49 | 0 / 4,500 |
| Reused | 255.44 | 119.81 | 8.04 | 17.17 | 0 / 4,500 |

First-pass pairs in milliseconds were 308.302 / 254.154, 263.221 / 255.437,
334.280 / 270.828, 278.761 / 254.159 and 348.443 / 266.540.
The order was fixed and macOS Metal caches persisted. Reuse coincided
with a shorter median first pass. The steady P99 was slightly higher.
These CPU submission intervals cannot measure displayed frames, input
latency or CS2 performance. Version 0.2.1 also cached shaders, so this
experiment cannot establish a speedup over that release.

A separate trial of the [DXMT frame limiter](https://github.com/3Shain/dxmt/blob/v0.81/dxmt.conf)
at 60 still produced about 120 submissions per second. The launcher leaves
it alone. The optional 60 FPS setting requests the game's own limit.

## Gameplay acceptance still open

The [earlier Dust II test](native-practice.md) reported a 452 ms frame.
No new Steam session or game launch was used for this experiment. The
Frame report button reads only local statistics from the app's library.
Use the [benchmark protocol](../docs/benchmarking.md) for a matched
gameplay comparison. Keep console logging the same in both runs, separate
new and reused caches and test one change at a time. Compare 1080p and
720p at a fixed cap first, then compare caps at the same resolution.
Record slow-frame groups and frequency separately from the last complete
VProf summary. If a render stall repeats with a warm cache at both
resolutions, isolate it further before changing the compatibility layer.
