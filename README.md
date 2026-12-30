
# CS2 on Apple Silicon

[![ci](https://github.com/piwas-21/cs2-apple-silicon/actions/workflows/ci.yml/badge.svg)](https://github.com/piwas-21/cs2-apple-silicon/actions/workflows/ci.yml)
[![licence: GPL-3.0](https://img.shields.io/badge/licence-GPL--3.0-blue.svg)](LICENSE)

**Play Counter-Strike 2 on an Apple Silicon Mac.** CS2Kit sets up Windows Steam with Wine and DXMT.

CS2 has no macOS build, so this runs the Windows version in a Wine bottle with DXMT translating
Direct3D 11 to Metal — and `cs2kit` sets the whole thing up for you.

## Install from Finder

[**Download the Mac preview and checksum**](https://github.com/piwas-21/cs2-apple-silicon/releases)
for Apple Silicon, macOS 15 or later, Rosetta and about 90 GiB free.
Choose the newest **CS2Kit Preview DMG** under Assets. No Terminal required.

The preview has a local signature and no Apple notarization. Read the
[installation guide](native/README.md) before approving a macOS warning.
Drag **CS2Kit for Mac** to **Applications**, eject the image and open the app.
Choose **Install Steam**, then **Open Steam**. Sign in inside Windows Steam
and install CS2 from your Library. This creates a separate installation and
leaves existing games alone.

Upgrading from 0.2.1? Quit CS2 and Windows Steam before replacing the app.
The new private shader cache starts empty. For the [frame report](research/native-pacing.md),
enable **Log play**, play a round, quit CS2 and choose **Frame report**.
Keep console logs private. Steam Cloud can sync settings across installations.

Upgrading from 0.2.0? Close CS2 and select **Quit Steam → Repair →
Check** for DXMT 0.81. Try **720p** and **Dust II practice** first.
The [practice report](research/native-practice.md) covers local rounds on one
M2 Pro, including frame stalls. Other Macs and competitive play remain unverified.

## Install from source with the existing CLI

```bash
git clone https://github.com/piwas-21/cs2-apple-silicon.git
cd cs2-apple-silicon
./bin/cs2kit setup
```

That fetches the Wine build that works, fetches DXMT, builds the bottle, installs the Windows Steam
client and writes a **Counter-Strike 2 app in your Applications folder**. Takes about 10 minutes.

**Recovering from a Template 1.0.11 download error?** Run `git pull --ff-only` in your clean
default-branch checkout, then `./bin/cs2kit setup`. Keep your cache. The
[updated installer](docs/reference/toolchain.md) verifies and reuses the Wine download.

If setup reports missing `lzma` support, use the [python.org macOS installer](https://www.python.org/downloads/macos/)
and rerun `./bin/cs2kit setup`. Setup checks and reuses cached Wine downloads.

Then: **open the app, log in to Steam** (scan the QR code with the Steam mobile app), and install CS2 —
if you already have it, `cs2kit` points Steam at your existing copy instead of downloading 70 GB again.

## Play with the CLI launcher

Double-click **CS2Kit** in Applications, then press **Play** in Steam.

The app opens Steam and stops there on purpose: starting the game any other way makes VAC report invalid
file signatures and refuse secure servers, and CS2 loses your settings ([why](docs/troubleshooting.md)).
(That app just runs `./bin/cs2kit play`, which resolves everything at launch and
tells you in one sentence if something is missing.)

To quit everything cleanly (Wine's menu bar only closes a window — Steam puts it straight back):

```bash
./bin/cs2kit stop
```

## When something breaks

```bash
./bin/cs2kit doctor
```

Every check ends in one line telling you what to run. If that is not enough,
[docs/troubleshooting.md](docs/troubleshooting.md) covers 31 known failures.

## Earlier CLI benchmark results

Measured on a MacBook Pro M2 Pro (32 GB, macOS 26.5.2):

* **128 fps** on the Ancient benchmark map at low settings; worst frame 13 ms
* 48 minutes of bot matches across three maps: **no crashes**
* Audio works. Input works.

**Not yet validated: competitive play.** Nobody has run the ten VAC-protected matches that would make
that claim safe, so treat this as **practice and offline only** for now. There is no evidence of anyone
being banned for a compatibility layer, and Valve has published no policy either way —
[the details](docs/legal-and-vac.md).

Also worth knowing: this whole stack is x86-64, and **Rosetta 2 goes away after macOS 27**.

## CLI requirements

Apple Silicon Mac · macOS 13+ · Rosetta 2 · ~90 GB free · a Steam account that owns nothing special
(CS2 is free-to-play)

## More

| | |
|---|---|
| [Native app delivery plan](docs/project/native-roadmap.md) | [Native installer preview](native/README.md) |
| Full install walkthrough | [docs/install.md](docs/install.md) |
| Remove CS2Kit and choose what to keep | [docs/uninstall.md](docs/uninstall.md) |
| Every command | [docs/cli-reference.md](docs/cli-reference.md) |
| CI, security and contribution flow | [docs/project/ci-security.md](docs/project/ci-security.md) |
| Why this Wine build and not another | [docs/architecture.md](docs/architecture.md) |
| What was actually measured | [docs/project/measured-results.md](docs/project/measured-results.md) |

Our code is GPL-3.0. We ship no third-party binaries: Wine and MSync are LGPL-2.1, DXMT is MIT, and
`cs2kit setup` downloads them from upstream with checksums. Not affiliated with or supported by Valve.
