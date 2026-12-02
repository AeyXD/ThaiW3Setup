"""status() flags a game whose witcher3.exe changed version since the Thai install."""
import json, os, shutil, sys, tempfile
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from pathlib import Path
from core import game_detect
from core.game_detect import identify
from core.installer import MANIFEST, MOD_TEXT, status


def make_game(recorded: str | None) -> Path:
    p = Path(tempfile.mkdtemp())
    (p / "content" / "content0").mkdir(parents=True)
    (p / "bin" / "x64_dx12").mkdir(parents=True)
    (p / "bin" / "x64_dx12" / "witcher3.exe").write_bytes(b"")
    (p / "mods" / MOD_TEXT).mkdir(parents=True)
    data = {"version": "0.6.2", "installed_at": "2026-11-27 13:40", "mods": [MOD_TEXT], "files": {}}
    if recorded is not None:
        data["game_version"] = recorded
    (p / "mods" / MOD_TEXT / MANIFEST).write_text(json.dumps(data), encoding="utf-8")
    return p


orig = game_detect.exe_version
game_detect.exe_version = lambda _p: "5.0.17.31492"
try:
    for recorded, updated in (("5.0.16.41566", True), ("5.0.17.31492", False), (None, False), ("", False)):
        root = make_game(recorded)
        try:
            st = status(identify(root))
            assert st.installed, recorded
            assert st.game_updated is updated, (recorded, st.game_updated)
            assert st.game_version == (recorded or ""), (recorded, st.game_version)
        finally:
            shutil.rmtree(root, ignore_errors=True)

    # the exe version could not be read: never warn
    game_detect.exe_version = lambda _p: ""
    root = make_game("5.0.16.41566")
    try:
        assert status(identify(root)).game_updated is False
    finally:
        shutil.rmtree(root, ignore_errors=True)
finally:
    game_detect.exe_version = orig

print("test_game_update ok")
