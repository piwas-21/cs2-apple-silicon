"""Network smoke check for the scheduled workflow. Never execute upstream code."""
from __future__ import annotations

import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from cs2kit import engine, runtime_libs, setup


def main():
    with tempfile.TemporaryDirectory(prefix="cs2kit-sources-") as tmp:
        root = Path(tmp)
        os.environ.update(CS2KIT_HOME=str(root / "state"), CS2KIT_SETUP_HOME=str(root / "setup"))
        record = engine.install()
        lib = Path(record["wine_root"]) / "lib"
        if not (lib / "libinotify.0.dylib").is_file():
            raise RuntimeError("no libinotify after install")
        setup.install_dxmt()
        steam = setup.STEAM_SETUP
        engine.download(steam["url"], root / "SteamSetup.exe", steam["sha256"])
        for src in runtime_libs.SOURCES:
            if src == record["support"]:
                continue
            # A working fallback must not conceal a failed primary from maintainers.
            archive = engine.download(src["url"], root / Path(src["url"]).name, src["sha256"])
            stage = root / "alternate"
            stage.mkdir()
            runtime_libs.select(archive, src["root"], stage)
            for path in stage.iterdir():
                if engine.sha256_of(path) != engine.sha256_of(lib / path.name):
                    raise RuntimeError(f"library mismatch between archives: {path.name}")
        print("Verified engine, both library sets, DXMT and Steam from empty caches.")


if __name__ == "__main__":
    main()
