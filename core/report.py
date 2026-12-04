"""Problem report: game version, installed mods, conflicts and mods.settings, sent to the report Worker."""
from __future__ import annotations

import configparser
import dataclasses
import getpass
import json
import os
import platform
import re
import urllib.parse
import urllib.request
import uuid
from datetime import datetime
from pathlib import Path
from typing import Sequence

from . import __version__
from .game_detect import EDITION_UNKNOWN, GameInfo, identify
from .compat import OK
from .installer import (MOD_SCRIPT, MOD_TEXT, OUR_MODS, PATCH_MODS, foreign_thai_mods, legacy_mods, renamed_our_mods,
                        script_overlaps, status, strings_have_thai)
from .mods_settings import documents_dir, settings_paths
from .net import urlopen
from .osutil import WINDOWS
from .paths import app_data_dir
from .report_guide import Attachment, QuickFixHint, format_size, get_category
from .wine import bottle_of

# Cloudflare Worker in worker/; THAIW3_REPORT_URL overrides it for testing
REPORT_URL = "https://thaiw3setup-report.owltoool.workers.dev/report"
MAGIC = "ThaiW3Setup report"
MAX_BYTES = 200 * 1024
LOG_LINES = 80
STRING_LANGS = ("tr", "en")
USER_SETTINGS_FILES = ("dx12user.settings", "user.settings")
AUDIO_KEYS = ("MasterVolume", "SoundVolume", "MusicVolume", "VoiceoversVolume", "DynamicRange", "EnhancedHeadphoneMode", "Subtitles")
HUD_KEYS = ("HudVisibility", "HudSize", "OnelinersModule", "SubtitleScale", "DialogChoiceScale", "OnelinerScale", "NPCNames")
GAMEPLAY_MOD_KEYS = ("ModioEnabled", "DisableModVerification", "DisableRestartPopups")
STEAM_APP_ID = "292030"
MODIO_GAME_ID = "8254"
CONTACT_MAX = 200
# right after "created:", inside the first lines the Worker reads into metadata
CONTACT_LINE = 3


def report_url() -> str:
    return os.environ.get("THAIW3_REPORT_URL") or REPORT_URL


def _content_dirs(game: GameInfo) -> list[str]:
    content = game.path / "content"
    out = []
    for d in sorted(content.iterdir(), key=lambda d: (not d.is_dir(), int(re.sub(r"\D", "", d.name) or 0), d.name)):
        if d.is_dir():
            n = sum(1 for f in d.rglob("*") if f.is_file()) if d.name != "content0" else len(list(d.iterdir()))
            line = f"{d.name}/: {n} {'entries' if d.name == 'content0' else 'files'}"
            if d.name == "content0":
                sound = d / "soundspc.cache"
                sound_info = f"{sound.stat().st_size} bytes" if sound.is_file() else "missing"
                line += f" (soundspc.cache: {sound_info})"
            out.append(line)
        else:
            out.append(f"{d.name}: {d.stat().st_size} bytes")
    return out


def _launcher_config(game: GameInfo) -> str:
    try:
        return re.sub(r"\s+", " ", (game.path / "launcher-configuration.json").read_text(encoding="utf-8-sig"))[:600]
    except FileNotFoundError:
        return "(not found)"
    except OSError as exc:
        return f"(unreadable: {exc})"


def _mods_settings_paths(game: GameInfo | None = None) -> list[Path]:
    return settings_paths(game.path if game is not None else None)


def _decode_ini(data: bytes) -> str:
    if data.startswith((b"\xff\xfe", b"\xfe\xff")):
        return data.decode("utf-16")
    return data.decode("utf-8-sig", errors="replace")


def _summarize_user_settings(text: str) -> list[str]:
    """Only the Localization, subtitle/HUD, and Mods entries from user.settings / dx12user.settings."""
    parser = configparser.ConfigParser(strict=False, interpolation=None)
    parser.optionxform = str
    try:
        parser.read_string(text)
    except configparser.Error as exc:
        return [f"(unreadable: {exc})"]
    sections = {name.lower(): parser[name] for name in parser.sections()}
    out: list[str] = []
    loc = sections.get("localization")
    if loc:
        items = [f"{k}={v.strip()}" for k, v in loc.items()]
        if items:
            out.append("Localization: " + ", ".join(items))
    audio = sections.get("audio")
    if audio:
        by_lower = {k.lower(): (k, v.strip()) for k, v in audio.items()}
        items = [f"{by_lower[k.lower()][0]}={by_lower[k.lower()][1]}" for k in AUDIO_KEYS if k.lower() in by_lower]
        if items:
            out.append("Audio: " + ", ".join(items))
    hud = sections.get("hud")
    if hud:
        by_lower = {k.lower(): (k, v.strip()) for k, v in hud.items()}
        items = [f"{by_lower[k.lower()][0]}={by_lower[k.lower()][1]}" for k in HUD_KEYS if k.lower() in by_lower]
        if items:
            out.append("Hud: " + ", ".join(items))
    mods = sections.get("contentmanager/mods")
    if mods:
        items = [f"{k}={v.strip()}" for k, v in mods.items()]
        if items:
            out.append("ContentManager/Mods: " + ", ".join(items))
    gameplay = sections.get("gameplay")
    if gameplay:
        by_lower = {k.lower(): (k, v.strip()) for k, v in gameplay.items()}
        items = [f"{by_lower[k.lower()][0]}={by_lower[k.lower()][1]}" for k in GAMEPLAY_MOD_KEYS if k.lower() in by_lower]
        if items:
            out.append("Gameplay (mods): " + ", ".join(items))
    return out or ["(no Localization/Audio/Hud/Mods entries)"]


def _user_settings_lines(game: GameInfo | None) -> list[str]:
    lines: list[str] = []
    seen: set[Path] = set()
    found = False
    for mods_path in _mods_settings_paths(game):
        folder = mods_path.parent
        for name in USER_SETTINGS_FILES:
            path = folder / name
            if path in seen:
                continue
            seen.add(path)
            try:
                raw = path.read_bytes()
            except FileNotFoundError:
                continue
            except OSError as exc:
                found = True
                lines += ["", f"[user.settings] {path}", f"(unreadable: {exc})"]
                continue
            found = True
            lines += ["", f"[user.settings] {path}"] + _summarize_user_settings(_decode_ini(raw))
    if not found:
        lines += ["", "[user.settings]", "(not found)"]
    return lines


def _describe_mod(path: Path, check_content: bool = True) -> str:
    files = [f for f in path.rglob("*") if f.is_file()]
    notable = sorted({f.name.lower() for f in files if f.suffix.lower() in (".w3strings", ".redswf", ".cache", ".w3speech")})
    scripts = sum(1 for f in files if f.suffix.lower() == ".ws")
    bundles = sum(1 for f in files if f.suffix.lower() == ".bundle")
    parts = [f"{len(files)} files"]
    if scripts:
        parts.append(f"{scripts} scripts")
    if bundles:
        parts.append(f"{bundles} bundles")
    if notable:
        parts.append(", ".join(notable[:12]))
    if check_content and not (path / "content").is_dir():
        parts.append("no content folder")
    return "; ".join(parts)


def _mods_listing(mods_dir: Path) -> list[str]:
    entries = sorted(mods_dir.iterdir(), key=lambda p: (not p.is_dir(), p.name.lower()))
    return [f"{p.name}: {_describe_mod(p)}" if p.is_dir() else f"{p.name} (file, {p.stat().st_size} bytes)"
            for p in entries] or ["(empty)"]


def _nested_mod_folders(root: Path) -> list[str]:
    out: list[str] = []
    for sub in ("mods", "dlc"):
        parent = root / sub
        try:
            if parent.is_dir():
                for child in sorted(parent.iterdir(), key=lambda p: p.name.lower()):
                    if child.is_dir():
                        out.append(f"{sub}/{child.name}")
        except OSError:
            continue
    return out


def _workshop_mods_listing(game: GameInfo, workshop_dir: Path | None = None) -> list[str]:
    if workshop_dir is None:
        if game.path.parent.name.lower() != "common":
            return []
        workshop_dir = game.path.parent.parent / "workshop" / "content" / STEAM_APP_ID
    try:
        if not workshop_dir.is_dir():
            return []
        entries = sorted(workshop_dir.iterdir(), key=lambda p: (not p.is_dir(), p.name.lower()))
    except OSError:
        return []
    out: list[str] = []
    for p in entries:
        if p.is_dir():
            subs = _nested_mod_folders(p)
            desc = _describe_mod(p, check_content=False)
            out.append(f"{p.name} ({', '.join(subs)}): {desc}" if subs else f"{p.name}: {desc}")
        else:
            try:
                out.append(f"{p.name} (file, {p.stat().st_size} bytes)")
            except OSError:
                out.append(f"{p.name} (file)")
    return out


def _parse_modio_config(text: str) -> dict[int, tuple[bool, int | None]]:
    """Parse modioModsConfig.json which uses duplicate top-level 'mod' keys."""
    entries: list[tuple[str, object]] = []

    def _collect(pairs: list[tuple[str, object]]) -> dict[str, object]:
        entries.extend(pairs)
        return dict(pairs)

    try:
        json.loads(text, object_pairs_hook=_collect)
    except (ValueError, TypeError):
        return {}
    out: dict[int, tuple[bool, int | None]] = {}
    for k, v in entries:
        if k != "mod" or not isinstance(v, dict) or "modID" not in v:
            continue
        try:
            mod_id = int(v["modID"])
            enabled = bool(v.get("isEnabled", True))
            prio = int(v["priority"]) if v.get("priority") is not None else None
        except (ValueError, TypeError):
            continue
        out[mod_id] = (enabled, prio)
    return out


def _modio_public_root(game: GameInfo | None) -> Path | None:
    if game is not None:
        bottle = bottle_of(game.path)
        if bottle:
            return bottle.drive_c / "users" / "Public" / "mod.io" / MODIO_GAME_ID
    if WINDOWS:
        return Path(os.environ.get("PUBLIC", r"C:\Users\Public")) / "mod.io" / MODIO_GAME_ID
    return None


def _modio_mods_listing(
    game: GameInfo | None,
    public_root: Path | None = None,
    config_paths: Sequence[Path] | None = None,
) -> list[str]:
    cfg_paths = list(config_paths) if config_paths is not None else [
        p.parent / "modioModsConfig.json" for p in _mods_settings_paths(game)
    ]
    cfg: dict[int, tuple[bool, int | None]] = {}
    for path in cfg_paths:
        try:
            raw = path.read_bytes()
        except OSError:
            continue
        cfg = _parse_modio_config(_decode_ini(raw))
        break

    root = public_root if public_root is not None else _modio_public_root(game)
    state_meta: dict[int, tuple[str, str]] = {}
    disk_dirs: set[int] = set()
    if root is not None:
        state_file = root / "metadata" / "state.json"
        try:
            data = json.loads(state_file.read_text(encoding="utf-8", errors="replace"))
            for m in data.get("Mods", []) if isinstance(data, dict) else []:
                if not isinstance(m, dict) or "ID" not in m:
                    continue
                try:
                    mod_id = int(m["ID"])
                except (ValueError, TypeError):
                    continue
                profile = m.get("Profile")
                name = str(profile.get("name") or "") if isinstance(profile, dict) else ""
                path_on_disk = str(m.get("PathOnDisk") or "")
                state_meta[mod_id] = (name, path_on_disk)
        except (OSError, ValueError, TypeError):
            pass

        mods_root = root / "mods"
        try:
            if mods_root.is_dir():
                for child in mods_root.iterdir():
                    if child.is_dir() and child.name.isdigit():
                        disk_dirs.add(int(child.name))
        except OSError:
            pass

    all_ids = set(cfg) | set(state_meta) | disk_dirs
    if not all_ids:
        return []

    def _sort_key(mid: int) -> tuple[bool, bool, int, int]:
        if mid not in cfg:
            return (True, True, 0, mid)
        _, prio = cfg[mid]
        return (False, prio is None, prio if prio is not None else 0, mid)

    out: list[str] = []
    for mod_id in sorted(all_ids, key=_sort_key):
        name, path_on_disk = state_meta.get(mod_id, ("", ""))
        label = f"{mod_id} ({name})" if name else str(mod_id)
        if mod_id in cfg:
            enabled, prio = cfg[mod_id]
            status_text = "enabled" if enabled else "disabled"
            if prio is not None:
                status_text += f", prio={prio}"
        else:
            status_text = "unconfigured"

        mod_dir: Path | None = None
        if root is not None:
            candidate = root / "mods" / str(mod_id)
            if candidate.is_dir():
                mod_dir = candidate
        if mod_dir is None and path_on_disk:
            candidate = Path(path_on_disk)
            if candidate.is_dir():
                mod_dir = candidate

        if mod_dir is not None:
            subs = _nested_mod_folders(mod_dir)
            desc = _describe_mod(mod_dir, check_content=False)
            detail = f"{', '.join(subs)}; {desc}" if subs else desc
        else:
            detail = "not on disk"
        out.append(f"{label} [{status_text}]: {detail}")
    return out


def _conflicts(game: GameInfo) -> list[str]:
    out = [f"leftover 4.x folders: {', '.join(game.stale_content)}"] if game.stale_content else []
    if game.loose_content:
        out.append(f"mod files loose in content\\: {', '.join(game.loose_content)}")
    for p in legacy_mods(game):
        out.append(f"old w3tu Thai mod: mods\\{p.name}")
    for p in renamed_our_mods(game):
        out.append(f"renamed copy of our mod: mods\\{p.name}")
    for p in foreign_thai_mods(game):
        out.append(f"other Thai mod: mods\\{p.name}")
    for s in script_overlaps(game):
        out.append(f"same HUD scripts as {MOD_SCRIPT}: mods\\{s}")
    st = status(game)
    if st.modified:
        out.append(f"our files changed since install: {', '.join(st.modified[:8])}")
    for c in st.compat:
        if c.state != OK:
            out.append(f"{c.mod.label} patch {c.state}: parts {', '.join(c.parts) or '-'}; patch {c.patch or '-'}"
                       + (f"; loads ahead of patch: {', '.join(c.ahead)}" if c.ahead else ""))
    if game.mods_dir.is_dir():
        for mod in sorted(game.mods_dir.iterdir()):
            if not mod.is_dir() or mod.name in OUR_MODS + PATCH_MODS:
                continue
            for lang in STRING_LANGS:
                if list(mod.rglob(f"{lang}.w3strings")):
                    out.append(f"mods\\{mod.name} has {lang}.w3strings (overrides {MOD_TEXT})")
            fonts = [f.name for f in mod.rglob("*") if f.is_file() and "font" in f.name.lower()]
            if fonts:
                out.append(f"mods\\{mod.name} has font files: {', '.join(sorted(set(fonts))[:6])}")
    for lang in STRING_LANGS:
        for f in game.strings_files(lang):
            if f.parent.name == "content0" and strings_have_thai(f, lang):
                out.append(f"game file {f.relative_to(game.path)} contains Thai (modified by an old tool)")
    return out


def _redact(text: str) -> str:
    home = str(Path.home())
    text = re.sub(re.escape(home), "%USERPROFILE%", text, flags=re.IGNORECASE)
    try:
        user = getpass.getuser()
    except Exception:
        user = ""
    if len(user) >= 3:
        text = re.sub(rf"(?<![A-Za-z0-9]){re.escape(user)}(?![A-Za-z0-9])", "<user>", text, flags=re.IGNORECASE)
    return text


def _options_summary(options: dict | None) -> str:
    if not options:
        return "-"
    short = {k: v for k, v in options.items() if k not in ("custom_sheets", "known_default_sheets", "game_path")}
    sheets = [s.get("name") or s.get("sheet_id", "") for s in options.get("custom_sheets", []) if s.get("enabled")]
    return f"{json.dumps(short, ensure_ascii=False)}\ncustom sheets enabled: {', '.join(sheets) or '-'}"


def _log_tail(path: Path, lines: int) -> str:
    try:
        return "\n".join(path.read_text(encoding="utf-8", errors="replace").splitlines()[-lines:])
    except OSError:
        return "(no log)"


def format_contact(kind: str, value: str) -> str:
    """One "kind: value" line for the report header, or "" when no contact was given."""
    value = re.sub(r"\s+", " ", value).strip()
    if not value:
        return ""
    kind = re.sub(r"\s+", " ", kind).strip()
    return (f"{kind}: {value}" if kind else value)[:CONTACT_MAX]


def _options_dict(options: object) -> dict | None:
    if options is None:
        return None
    if isinstance(options, dict):
        return options
    if dataclasses.is_dataclass(options) and not isinstance(options, type):
        return dataclasses.asdict(options)
    return None


def collect_details(
    game_path: str,
    current_options: object = None,
    quick_fixes: Sequence[QuickFixHint] | None = None,
) -> str:
    """The slow part of a report (scans the game folder, takes seconds); does not depend on note or contact."""
    game = identify(game_path) if game_path else None
    lines: list[str] = []
    if game is None:
        lines.append("game: (no folder selected)")
    else:
        lines += [f"game path: {game.path}",
                  f"game edition: {game.edition} {game.store}".rstrip(),
                  f"game version: {game.version or '(unknown)'}"]
        if game.edition != EDITION_UNKNOWN:
            lines += ["", "[content]"] + _content_dirs(game)
            lines += [f"launcher-configuration.json: {_launcher_config(game)}"]
        st = status(game)
        lines += ["", "[install status]",
                  f"installed: {st.installed}  version: {st.version}  at: {st.installed_at}  percent: {st.percent:.2f}",
                  f"our mods: {', '.join(st.mods) or '-'}",
                  f"options: {_options_summary(st.options)}"]
        lines += ["", "[conflicts]"] + (_conflicts(game) or ["none found"])
        lines += ["", "[mods]"]
        if game.mods_dir.is_dir():
            lines += _mods_listing(game.mods_dir)
        else:
            lines.append("(no mods folder)")
        dlc = game.path / "dlc"
        lines += ["", "[dlc]", ", ".join(sorted(d.name for d in dlc.iterdir() if d.is_dir())) if dlc.is_dir() else "(none)"]
        lines += ["", "[workshop mods]"] + (_workshop_mods_listing(game) or ["(none)"])
        lines += ["", "[mod.io mods]"] + (_modio_mods_listing(game) or ["(none)"])
    opts_dict = _options_dict(current_options)
    if opts_dict is not None:
        lines += ["", "[current app options]", _options_summary(opts_dict)]
    if WINDOWS:
        in_onedrive = "onedrive" in str(documents_dir()).lower()
        lines += ["", f"onedrive documents: {'yes' if in_onedrive else 'no'}"]
    if quick_fixes:
        lines += ["", "[quick check hints]"] + [f"- ({h.code}) {h.title}" for h in quick_fixes]
    for path in _mods_settings_paths(game):
        lines += ["", f"[mods.settings] {path}"]
        try:
            lines.append(path.read_text(encoding="utf-8", errors="replace").strip() or "(empty)")
        except FileNotFoundError:
            lines.append("(not found)")
        except OSError as exc:
            lines.append(f"(unreadable: {exc})")
    lines += _user_settings_lines(game)
    lines += ["", "[install.log]", _log_tail(app_data_dir() / "install.log", LOG_LINES)]
    return _redact("\n".join(lines))


def _summary_line(note: str) -> str:
    single = re.sub(r"\s+", " ", note).strip()
    return single[:100]


def compose_report(
    details: str,
    note: str = "",
    contact: str = "",
    category_id: str = "",
    answers: dict[str, str] | None = None,
    captured_error: str = "",
    attachments: Sequence[Attachment] = (),
) -> str:
    """Header, structured Q&A, note and contact around details from collect_details."""
    cat = get_category(category_id) if category_id else None
    lines = [MAGIC,
             f"app: {__version__}",
             f"created: {datetime.now().astimezone().isoformat(timespec='seconds')}",
             f"windows: {platform.platform()}",
             f"documents: {documents_dir()}"]
    if cat is not None:
        lines.append(f"category: {cat.id} ({cat.label})")
    elif category_id:
        lines.append(f"category: {category_id}")
    if note.strip():
        lines.append(f"summary: {_summary_line(note)}")
    if attachments:
        lines.append(f"attachments: {len(attachments)}")

    if cat is not None:
        lines += ["", "[problem category]", f"{cat.label} ({cat.id})"]
    if answers:
        ans_lines: list[str] = []
        if cat is not None:
            for q in cat.questions:
                val = (answers.get(q.key) or "").strip()
                if val:
                    ans_lines.append(f"- {q.label} {val}")
        else:
            for k, val in answers.items():
                if val.strip():
                    ans_lines.append(f"- {k}: {val.strip()}")
        if ans_lines:
            lines += ["", "[guided answers]"] + ans_lines
    if captured_error.strip():
        lines += ["", "[captured error]", captured_error.strip()]
    if note.strip():
        lines += ["", "[user note]", note.strip()]
    if attachments:
        lines += ["", "[attachments]"] + [
            f"- {a.name} ({format_size(a.size)}, {a.content_type})" for a in attachments
        ]
    lines.append("")
    text = _redact("\n".join(lines)) + "\n" + details
    if contact:
        # added after _redact: an e-mail or handle may contain the Windows user name
        head = text.split("\n", CONTACT_LINE)
        text = "\n".join(head[:CONTACT_LINE] + [f"contact: {contact}"] + head[CONTACT_LINE:])
    data = text.encode("utf-8")
    if len(data) > MAX_BYTES:
        text = data[:MAX_BYTES].decode("utf-8", errors="ignore") + "\n(truncated)"
    return text


def build_report(
    game_path: str,
    note: str = "",
    contact: str = "",
    category_id: str = "",
    answers: dict[str, str] | None = None,
    captured_error: str = "",
    attachments: Sequence[Attachment] = (),
    current_options: object = None,
) -> str:
    return compose_report(
        collect_details(game_path, current_options=current_options),
        note=note,
        contact=contact,
        category_id=category_id,
        answers=answers,
        captured_error=captured_error,
        attachments=attachments,
    )


def _encode_multipart(text: str, attachments: Sequence[Attachment]) -> tuple[bytes, str]:
    """Build a multipart/form-data body carrying the report text and binary attachments."""
    boundary = f"ThaiW3Report-{uuid.uuid4().hex}"
    chunks: list[bytes] = []
    b_bound = boundary.encode("ascii")

    # Report text part
    chunks.append(b"--" + b_bound + b"\r\n")
    chunks.append(b'Content-Disposition: form-data; name="report"\r\n')
    chunks.append(b"Content-Type: text/plain; charset=utf-8\r\n\r\n")
    chunks.append(text.encode("utf-8"))
    chunks.append(b"\r\n")

    # Binary attachment parts
    for idx, att in enumerate(attachments, start=1):
        ascii_name = re.sub(r"[^A-Za-z0-9._-]+", "_", att.name).strip("_") or f"file_{idx}"
        quoted_utf8 = urllib.parse.quote(att.name, safe="")
        chunks.append(b"--" + b_bound + b"\r\n")
        chunks.append(
            f'Content-Disposition: form-data; name="file"; filename="{ascii_name}"; '
            f"filename*=UTF-8''{quoted_utf8}\r\n".encode("ascii")
        )
        chunks.append(f"Content-Type: {att.content_type}\r\n\r\n".encode("ascii"))
        chunks.append(att.data)
        chunks.append(b"\r\n")

    chunks.append(b"--" + b_bound + b"--\r\n")
    return b"".join(chunks), f"multipart/form-data; boundary={boundary}"


def send_report(text: str, attachments: Sequence[Attachment] = (), timeout: float = 60) -> str:
    """Upload the report (and optional attachments); returns the id the Worker assigned."""
    url = report_url()
    if not url:
        raise RuntimeError("report server not configured")
    if attachments:
        payload, content_type = _encode_multipart(text, attachments)
    else:
        payload, content_type = text.encode("utf-8"), "text/plain; charset=utf-8"
    req = urllib.request.Request(url, data=payload, method="POST", headers={
        "Content-Type": content_type, "User-Agent": f"ThaiW3Setup/{__version__}"})
    with urlopen(req, timeout) as resp:
        return json.loads(resp.read().decode("utf-8"))["id"]
