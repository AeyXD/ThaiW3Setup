"""status() flags a game whose witcher3.exe version or content fingerprint changed since the Thai install."""
import json, os, shutil, sys, tempfile
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from pathlib import Path
from core import game_detect
from core.game_detect import XBOX_BIN, identify
from core.installer import MANIFEST, MOD_TEXT, game_fingerprint, status


def make_game(recorded: str | None, *, xbox: bool = False, en: bytes | None = None,
              meta: bytes | None = None, record_fp: bool = False) -> Path:
    p = Path(tempfile.mkdtemp())
    (p / "content" / "content0").mkdir(parents=True)
    if en is not None:
        (p / "content" / "content0" / "en.w3strings").write_bytes(en)
    if meta is not None:
        (p / "content" / "metadata.store").write_bytes(meta)
    if xbox:
        (p / "bin" / XBOX_BIN).mkdir(parents=True)
    else:
        (p / "bin" / "x64_dx12").mkdir(parents=True)
        (p / "bin" / "x64_dx12" / "witcher3.exe").write_bytes(b"")
    (p / "mods" / MOD_TEXT).mkdir(parents=True)
    data = {"version": "0.6.2", "installed_at": "2026-11-27 13:40", "mods": [MOD_TEXT], "files": {}}
    if recorded is not None:
        data["game_version"] = recorded
    if record_fp:
        data["game_fingerprint"] = game_fingerprint(identify(p))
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

    # the exe version could not be read and no fingerprint was recorded: never warn
    game_detect.exe_version = lambda _p: ""
    root = make_game("5.0.16.41566")
    try:
        assert status(identify(root)).game_updated is False
    finally:
        shutil.rmtree(root, ignore_errors=True)

    # Xbox build (hidden exe, no version): content fingerprint detects en.w3strings / metadata.store updates
    root = make_game("", xbox=True, en=b"v1-strings", meta=b"v1-meta", record_fp=True)
    try:
        g = identify(root)
        assert g.version == "" and status(g).game_updated is False
        (root / "content" / "content0" / "en.w3strings").write_bytes(b"v2-strings")
        assert status(identify(root)).game_updated is True
        (root / "content" / "content0" / "en.w3strings").write_bytes(b"v1-strings")
        assert status(identify(root)).game_updated is False
        (root / "content" / "metadata.store").write_bytes(b"v2-meta-longer")
        assert status(identify(root)).game_updated is True
    finally:
        shutil.rmtree(root, ignore_errors=True)
finally:
    game_detect.exe_version = orig

print("test_game_update ok")
