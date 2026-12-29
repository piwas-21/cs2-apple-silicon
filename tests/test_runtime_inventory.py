"""Generate and compare local inventories without executing an upstream binary."""
import pytest

from cs2kit import engine, runtime_libs
from scripts import runtime_inventory
from test_runtime_libs import package


def test_inventory_refuses_wrong_archive(sandbox):
    invalid = sandbox.root / "other.tar.xz"
    invalid.write_bytes(b"other")
    with pytest.raises(ValueError, match="reviewed pin"):
        runtime_inventory.compare(invalid, invalid)


def test_inventory_has_stable_relative_names_and_hashes(sandbox, monkeypatch):
    paths = []
    for src in runtime_libs.SOURCES:
        path = sandbox.root / src["url"].split("/")[-1]
        package(path, src["root"])
        monkeypatch.setitem(src, "sha256", engine.sha256_of(path))
        paths.append(path)
    record = runtime_inventory.compare(*paths)
    libraries = record["libraries"]
    assert len(libraries) == 45
    assert libraries["libinotify.0.dylib"]["bytes"] == 3
    assert libraries["libbz2.1.dylib"] == libraries["libbz2.1.0.dylib"]
    assert libraries["libbz2.1.dylib"]["source_member"] == "libbz2.1.0.8.dylib"
    assert str(sandbox.root) not in str(record)
    assert record == runtime_inventory.compare(*paths)


def test_inventory_rejects_disagreement(sandbox, monkeypatch):
    monkeypatch.setattr(runtime_inventory, "inventory", lambda path, src: {"file": str(path)})
    with pytest.raises(ValueError, match="differ"):
        runtime_inventory.compare(sandbox.root / "a", sandbox.root / "b")
