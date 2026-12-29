"""Offline regression for a fresh machine and a partial install after a 404."""
import io
import tarfile
import urllib.error
from pathlib import Path

import pytest

from cs2kit import engine, runtime_libs
from cs2kit.archive import UnsafeArchive
from cs2kit.util import Proc
from test_engine_app import make_engine_archive


def package(path, root, fault=None):
    names = list(runtime_libs.members(root))
    with tarfile.open(path, "w:xz") as tar:
        for name in names + ["unrelated/bin/wine", "../outside.dylib"]:
            if fault == "missing" and name == names[0]:
                continue
            member = tarfile.TarInfo(name)
            if fault == "link" and name == names[0]:
                member.type = tarfile.SYMTYPE
                member.linkname = "/outside"
                tar.addfile(member)
                continue
            member.size = 3
            tar.addfile(member, io.BytesIO(b"abc"))
            if fault == "duplicate" and name == names[0]:
                tar.addfile(member, io.BytesIO(b"bad"))


@pytest.mark.parametrize("fallback", [False, True])
def test_install_and_repair_from_verified_sources(sandbox, monkeypatch, fallback):
    cache = engine.engines_dir()
    cache.mkdir()
    wine = engine.ENGINES[engine.RECOMMENDED]
    archive = make_engine_archive(cache, Path(wine.url).name)
    monkeypatch.setattr(wine, "sha256", engine.sha256_of(archive))
    sources = runtime_libs.SOURCES
    chosen = sources[int(fallback)]
    package_path = sandbox.root / "pin.tar.xz"
    package(package_path, chosen["root"])
    monkeypatch.setitem(chosen, "sha256", engine.sha256_of(package_path))
    requests = []

    def fetch(url, tmp, progress):
        requests.append(url)
        if url != chosen["url"]:
            raise urllib.error.HTTPError(url, 404, "Gone", {}, None)
        tmp.write_bytes(package_path.read_bytes())

    monkeypatch.setattr(engine, "_fetch", fetch)
    record = engine.install()
    assert record["support"] == chosen
    bundle = Path(record["wine_root"])
    assert record["dylibs"] == 45
    assert (bundle / "bin/wine").read_bytes() == b"#!/bin/sh\n"
    assert (bundle / "lib/libbz2.1.dylib").read_bytes() == b"abc"
    assert not list(sandbox.root.rglob("outside.dylib"))
    lib = bundle / "lib/libinotify.0.dylib"
    lib.unlink()
    outside = sandbox.root / "keep"
    outside.write_bytes(b"keep")
    lib.symlink_to(outside)
    assert engine.install() == record
    assert not lib.is_symlink()
    assert lib.read_bytes() == b"abc"
    assert outside.read_bytes() == b"keep"
    assert requests == [s["url"] for s in sources[:1 + int(fallback)]]


@pytest.mark.parametrize("fault", ["link", "missing", "duplicate"])
def test_bad_library_blocks_publication(sandbox, monkeypatch, fault):
    wine = engine.ENGINES[engine.RECOMMENDED]
    cache = engine.engines_dir()
    cache.mkdir()
    archive = make_engine_archive(cache, Path(wine.url).name)
    monkeypatch.setattr(wine, "sha256", engine.sha256_of(archive))
    source = runtime_libs.SOURCES[0]
    support = cache / Path(source["url"]).name
    package(support, source["root"], fault)
    monkeypatch.setitem(source, "sha256", engine.sha256_of(support))
    with pytest.raises(engine.EngineError, match="support library"):
        engine.install()
    assert not (cache / engine.RECOMMENDED).exists()
    assert not list(cache.glob(".cs2kit-libs-*"))


def test_bad_digest_does_not_try_the_alternate(sandbox, monkeypatch):
    calls = []

    def wrong(url, tmp, progress):
        calls.append(url)
        tmp.write_bytes(b"wrong")

    monkeypatch.setattr(engine, "_fetch", wrong)
    with pytest.raises(engine.EngineError, match="sha256"):
        engine._support_archive(print)
    assert calls == [runtime_libs.SOURCES[0]["url"]]


def test_both_missing_show_http_status_and_artifacts(sandbox, monkeypatch):
    monkeypatch.setattr("cs2kit.util.which", lambda name: "/usr/bin/curl")
    monkeypatch.setattr(engine, "run", lambda *a, **k: Proc(22, "404", ""))
    with pytest.raises(engine.DownloadUnavailable, match="HTTP 404") as error:
        engine._support_archive(print)
    for source in runtime_libs.SOURCES:
        assert Path(source["url"]).name in str(error.value)
    assert not list(engine.engines_dir().iterdir())


def test_publish_refuses_empty_stage_or_symlink_dir(sandbox):
    stage = sandbox.root / "stage"
    stage.mkdir()
    lib = sandbox.root / "lib"
    lib.mkdir()
    with pytest.raises(UnsafeArchive):
        runtime_libs.publish(sandbox.root, stage)
    lib.rmdir()
    lib.symlink_to(sandbox.home)
    (stage / "evil.dylib").touch()
    with pytest.raises(OSError):
        runtime_libs.publish(sandbox.root, stage)
    assert not (sandbox.home / "evil.dylib").exists()
