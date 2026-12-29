# Fresh installation repair, 2026-12-29

## Reproduction and source selection

**CONFIRMED** on Apple Silicon, macOS 27.3.1. The engine download verified, then
the old Template 1.0.11 request returned HTTP 404. The same template was already in
the original local cache. The [maintainer's note](https://github.com/Sikarugir-App/Template/releases/tag/v1.0)
asks other projects to build their own libraries. Neither the cache nor a newer
template is required by this repair.

**CONFIRMED** both [11.23 packages](https://github.com/Gcenx/macOS_Wine_builds/releases/tag/11.23)
match the [recorded SHA-256 values](../docs/reference/toolchain.md). Compared
the library trees from both packages with `diff -qr`. The selected files match.
The installer reads only regular members from the two fixed library directories,
maps known ABI aliases to the regular files and leaves the other Wine build behind.

**CONFIRMED** the selection includes the libraries linked from the Sikarugir
executables and Unix modules, their dependencies and runtime-loaded libraries
including SDL2, FreeType, GnuTLS and MoltenVK. Inspect with
`otool -L bin/wine bin/wineserver lib/wine/x86_64-unix/*.so lib/*.dylib` from
the engine directory. Checked for each @rpath and @loader_path basename under
lib and lib/wine/x86_64-unix. Also checked the dynamic library names in
`strings -a lib/wine/x86_64-unix/*.so`. A static scan cannot prove every optional
codec or dynamically loaded path works.

## Installation evidence

**CONFIRMED** used an empty temporary HOME, CS2KIT_HOME, CS2KIT_SETUP_HOME,
CS2KIT_STEAM, CS2KIT_LIBRARY and WINEPREFIX with an isolated --app-dest.
Ran `./bin/cs2kit setup` through step 7. The engine staged 45 library names.
Wine reported `wine-10.0 (Sikarugir)`, wineserver reported `Wine 10.0` and
`nm -g` showed `_macdrv_functions`. Verified the DXMT receipt, Steam.exe and
the steamapps link to the isolated library.

**CONFIRMED** the first Steam run waited over a minute for the update manifest
while the Mac could fetch it. The process sample showed Wine DNS calls.
After stopping only the test prefix and setting an empty winhttp override under
HKCU\\Software\\Wine\\AppDefaults\\steam.exe\\DllOverrides, the bootstrap log recorded
a complete update and restart. The client reported connected and its web helper
logged DesktopLoginWindow LoadEnd and WasHidden 0. No account was used.
**LIKELY** proxy auto-discovery contributed. This test does not isolate a restart
from the configuration change or demonstrate behavior behind managed proxies.

**CONFIRMED** osacompile failed with -4960 when the application parent directory
did not exist. Creating the parent first produced an applet that passed
`codesign --verify --deep --strict`. Its signature is local and ad hoc.

**UNKNOWN** sign-in, actual game downloads, match behavior, other machines and
media playback with this selection. The two support downloads share a release
and host. The scheduled [network check](../scripts/check_install_sources.py)
tests both, even if a working fallback would mask the missing primary. It
runs separately from the hermetic tests and does not run any downloaded binaries.
