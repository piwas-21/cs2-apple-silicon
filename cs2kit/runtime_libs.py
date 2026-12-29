"""Install only the selected macOS libraries, never a second Wine engine."""
from __future__ import annotations

import os
import shutil
import tarfile
from pathlib import Path
from typing import Dict, List

from cs2kit.archive import MAX_BYTES, MAX_MEMBERS, UnsafeArchive

# The two archives carry identical support libraries. Pin each independently.
RELEASE = "https://github.com/Gcenx/macOS_Wine_builds/releases/download/11.23/"
SOURCES = (
    {"url": RELEASE + "wine-devel-11.23-macos-x64.tar.xz",
     "sha256": "65b8b5c9a3efce2c9048e3f1210d2e16800266fd641b4ed608a74332fad23a40",
     "root": "Wine Devel.app/Contents/Resources/wine/lib/"},
    {"url": RELEASE + "wine-staging-11.23-macos-x64.tar.xz",
     "sha256": "a0ed1eb91bdb90e255c62c4ad60521ac4b7b88bbb8759775c61d8921ef5eed63",
     "root": "Wine Staging.app/Contents/Resources/wine/lib/"},
)

# Use the actual regular members for ABI aliases. No archive link is followed.
_SUFFIX = ".dylib"
_CORE = """
libMacportsLegacySupport libMoltenVK libSDL2-2.0.0 libffi.8 libfreetype.6
libgmp.10 libgnutls.30 libiconv.2 libidn2.0 libinotify.0 libintl.8
liblzma.5 libp11-kit.0 libpng16.16 libtasn1.6 libunistring.5 libxml2.2 libxslt.1
"""
_MEDIA = """
libavcodec.61 libavformat.61 libavutil.59 libffi.7 libglib-2.0.0 libgmodule-2.0.0
libgobject-2.0.0 libgstaudio-1.0.0 libgstbase-1.0.0 libgstreamer-1.0.0
libgsttag-1.0.0 libgstvideo-1.0.0 liborc-0.4.0 libpcre2-8.0 libswresample.5
"""
_ALIASES = {
    "libbrotlicommon.1.1.0": ["libbrotlicommon.1"],
    "libbrotlidec.1.1.0": ["libbrotlidec.1"],
    "libbrotlienc.1.1.0": ["libbrotlienc.1"],
    "libbz2.1.0.8": ["libbz2.1", "libbz2.1.0"],
    "libhogweed.6.9": ["libhogweed.6"],
    "libicudata.76.1": ["libicudata.76"],
    "libicuuc.76.1": ["libicuuc.76"],
    "libnettle.8.9": ["libnettle.8"],
    "libvulkan.1.4.350": ["libvulkan.1"],
    "libz.1.3.1": ["libz.1"],
    "libzstd.1.5.6": ["libzstd.1"],
}


def members(root: str) -> Dict[str, List[str]]:
    media = root + "GStreamer.framework/Versions/1.0/lib/"
    paths = {root + x + _SUFFIX: [x + _SUFFIX] for x in _CORE.split()}
    paths.update({media + x + _SUFFIX: [x + _SUFFIX] for x in _MEDIA.split()})
    paths.update({root + k + _SUFFIX: [v + _SUFFIX for v in names]
                  for k, names in _ALIASES.items()})
    return paths


def select(archive: Path, root: str, stage: Path) -> None:
    """Read one verified archive into an empty private directory."""
    expected = members(root)
    seen = set()
    total = 0
    with tarfile.open(archive, "r:xz") as tar:
        for index, entry in enumerate(tar):
            total += entry.size
            if index >= MAX_MEMBERS or entry.size < 0 or total > MAX_BYTES:
                raise UnsafeArchive("support archive exceeds limits")
            if entry.name not in expected:
                continue
            if (entry.name in seen or not entry.isfile() or entry.issparse()
                    or not 0 < entry.size <= 64 * 1024**2):
                raise UnsafeArchive(f"invalid or duplicate support library: {entry.name}")
            seen.add(entry.name)
            names = expected[entry.name]
            first = stage / names[0]
            with tar.extractfile(entry) as src, first.open("xb") as out:
                shutil.copyfileobj(src, out, 1024**2)
            for alias in names[1:]:
                shutil.copyfile(first, stage / alias)
    missing = expected.keys() - seen
    if missing:
        raise UnsafeArchive(f"missing support library: {min(missing)}")


def publish(bundle: Path, stage: Path) -> List[str]:
    """Publish through a pinned directory, replacing leaf links without following them."""
    lib = bundle / "lib"
    fd = os.open(lib, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        names = sorted(p.name for p in stage.glob("*.dylib"))
        if not names:
            raise UnsafeArchive("no support libraries selected")
        for name in names:
            os.replace(stage / name, name, dst_dir_fd=fd)
        return names
    finally:
        os.close(fd)
