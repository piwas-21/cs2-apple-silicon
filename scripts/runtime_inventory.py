"""Generate a deterministic inventory of the two pinned, local library sources."""
from __future__ import annotations

import argparse
import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from cs2kit import engine, runtime_libs


def inventory(path: Path, source: dict) -> dict:
    if engine.sha256_of(path) != source["sha256"]:
        raise ValueError(f"{path.name} does not match the reviewed pin")
    with tempfile.TemporaryDirectory(prefix="cs2kit-inventory-") as work:
        stage = Path(work)
        runtime_libs.select(path, source["root"], stage)
        return {
            name: {"source_member": member[len(source["root"]):],
                   "bytes": (stage / name).stat().st_size,
                   "sha256": engine.sha256_of(stage / name)}
            for member, names in runtime_libs.members(source["root"]).items()
            for name in names
        }


def compare(primary: Path, alternate: Path) -> dict:
    first, second = runtime_libs.SOURCES
    libraries = inventory(primary, first)
    if libraries != inventory(alternate, second):
        raise ValueError("the primary and alternate library sets differ")
    return {"schema": 1, "sources": list(runtime_libs.SOURCES), "libraries": libraries}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("devel", type=Path)
    parser.add_argument("staging", type=Path)
    args = parser.parse_args()
    print(json.dumps(compare(args.devel, args.staging), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
