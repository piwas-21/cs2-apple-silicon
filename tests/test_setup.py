
"""`cs2kit setup` is the command a new user runs first, so its plan and its
blocking checks are contract, not convenience."""
import argparse


from cs2kit import engine, setup
from cs2kit.util import EXIT_NOT_READY, EXIT_OK


def args(**kw):
    base = {"engine": engine.RECOMMENDED, "prefix": None, "profile": "balanced-1080p",
            "app_dest": "/tmp/x.app", "dry_run": True, "json": False}
    base.update(kw)
    return argparse.Namespace(**base)


def test_the_plan_names_every_step_a_user_would_otherwise_do_by_hand():
    steps = " | ".join(setup.plan(args())).lower()
    for needed in ("wine engine", "dxmt", "bottle", "steam client", "library", "launcher"):
        assert needed in steps, f"setup does not mention {needed}"


def test_dry_run_changes_nothing_and_succeeds(capsys, sandbox):
    assert setup.cmd_setup(args(dry_run=True)) == EXIT_OK
    out = capsys.readouterr().out
    assert "dry run" in out and "1." in out


def test_preflight_blocks_on_the_things_that_cannot_be_worked_around(monkeypatch, sandbox):
    monkeypatch.setattr(setup.probe, "snapshot", lambda *a, **k: {
        "stable": {"arch": "x86_64"},
        "volatile": {"rosetta": False, "free_gib": 3}})
    problems = " | ".join(setup.preflight())
    assert "Apple Silicon" in problems
    assert "Rosetta" in problems and "softwareupdate" in problems
    assert "GiB free" in problems

    monkeypatch.setattr(setup.probe, "snapshot", lambda *a, **k: {
        "stable": {"arch": "arm64"},
        "volatile": {"rosetta": True, "free_gib": 200}})
    assert setup.preflight() == []


def test_setup_refuses_to_start_when_blocked(monkeypatch, sandbox, capsys):
    monkeypatch.setattr(setup.probe, "snapshot", lambda *a, **k: {
        "stable": {"arch": "arm64"},
        "volatile": {"rosetta": False, "free_gib": 200}})
    assert setup.cmd_setup(args(dry_run=False)) == EXIT_NOT_READY
    assert "blocked:" in capsys.readouterr().out


def test_dxmt_release_is_pinned_and_checksummed():
    assert setup.DXMT_RELEASE["sha256"] and len(setup.DXMT_RELEASE["sha256"]) == 64
    assert setup.DXMT_RELEASE["version"] in setup.DXMT_RELEASE["url"]


def test_wine_env_always_carries_msync(tmp_path):
    env = setup.wine_env(tmp_path / "prefix", tmp_path / "wine")
    # A wineserver started without this poisons the prefix for every later process.
    assert env["WINEMSYNC"] == "1"
    assert env["WINEPREFIX"].endswith("prefix")
    assert str(tmp_path / "wine" / "bin") in env["PATH"]
    assert env["DYLD_FALLBACK_LIBRARY_PATH"].endswith("lib")


def test_install_dxmt_reuses_an_existing_unpack(monkeypatch, tmp_path):
    monkeypatch.setenv("CS2KIT_SETUP_HOME", str(tmp_path))
    unpacked = tmp_path / "dxmt" / "v0.80" / "x86_64-unix"
    unpacked.mkdir(parents=True)
    (unpacked / "winemetal.so").write_bytes(b"so")

    def fail(*a, **k):
        raise AssertionError("setup re-downloaded DXMT it already had")

    monkeypatch.setattr(engine, "download", fail)
    assert setup.install_dxmt(log=lambda m: None) == unpacked.parent


def test_new_bottle_steam_override_is_scoped_and_respects_proxies(sandbox, monkeypatch):
    from cs2kit.util import Proc
    for name in ("HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"):
        monkeypatch.delenv(name, raising=False)
        monkeypatch.delenv(name.lower(), raising=False)
    calls = []
    def add(runner, key, name, value):
        calls.append((runner.prefix, key, name, value))
        return Proc(0, "", "")

    monkeypatch.setattr(setup.bottle.WineRunner, "reg_add", add)
    for result in (Proc(1, "", ""), Proc(0, "", ""),
                   Proc(0, "<dictionary> {\n ProxyAutoDiscoveryEnable : 1\n}", ""),
                   Proc(0, "<dictionary> {\n HTTPSEnable : 1\n}", "")):
        monkeypatch.setattr(setup, "run", lambda *a, **k: result)
        setup.configure_steam_network(sandbox.prefix, sandbox.root)
    monkeypatch.setattr(setup, "run", lambda *a, **k: Proc(0, "<dictionary> {\n}", ""))
    monkeypatch.setenv("https_proxy", "https://proxy.invalid")
    setup.configure_steam_network(sandbox.prefix, sandbox.root)
    assert not calls
    monkeypatch.delenv("https_proxy")
    setup.configure_steam_network(sandbox.prefix, sandbox.root)
    assert calls == [(sandbox.prefix, setup.bottle.WINE_KEY + r"\AppDefaults\steam.exe\DllOverrides",
                      "winhttp", "")]


def test_setup_limits_network_change_to_new_direct_bottle(sandbox, monkeypatch):
    from cs2kit import cli
    monkeypatch.setattr(setup, "preflight", lambda: [])
    monkeypatch.setattr(engine, "install", lambda *a, **k: {
        "wine_root": str(sandbox.root / "engine"), "version": "fixture"})
    monkeypatch.setattr(setup, "install_dxmt", lambda: sandbox.root / "dxmt")
    monkeypatch.setattr(setup, "install_steam_client", lambda *a, **k: None)
    monkeypatch.setattr(setup.bottle, "create", lambda *a, **k: None)
    monkeypatch.setattr(setup.bottle, "migrate_macos_install", lambda: {"moved": []})
    monkeypatch.setattr(setup.bottle, "link_steamapps", lambda prefix: {"target": "library"})
    monkeypatch.setattr(setup.app_mod, "build_app", lambda *a, **k: {"app": "fixture.app"})
    monkeypatch.setattr(setup.os, "environ", dict(setup.os.environ))
    calls = []
    monkeypatch.setattr(setup, "configure_steam_network", lambda p, w: calls.append(p))
    parser = cli.build_parser()
    assert setup.cmd_setup(parser.parse_args(["setup", "--keep-winhttp"])) == EXIT_OK
    assert not calls
    assert setup.cmd_setup(parser.parse_args(["setup"])) == EXIT_OK
    assert calls == [sandbox.prefix]
    (sandbox.prefix / "system.reg").touch()
    assert setup.cmd_setup(parser.parse_args(["setup"])) == EXIT_OK
    assert calls == [sandbox.prefix]
