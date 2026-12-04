"""Problem report: content, redaction, conflicts, and upload to a local Worker (wrangler dev) when running."""
import os, sys, tempfile, urllib.error
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from gamepath import GAME

from pathlib import Path
from core import report
from core.report import MAGIC, build_report, collect_details, compose_report, format_contact, send_report


text = build_report(GAME, "note line")
assert text.startswith(MAGIC), text[:80]
for part in ("app:", "game version:", "[install status]", "[conflicts]", "[mods]", "[workshop mods]", "[mod.io mods]", "[mods.settings]", "[user.settings]", "note line"):
    assert part in text, part
assert str(Path.home()).lower() not in text.lower(), "home path leaked"
assert "custom_sheets" not in text
assert "\ncontact:" not in text

# contact is added after redaction, so a handle containing the Windows user name survives
import getpass
contact = format_contact("Email", f"  {getpass.getuser()}@example.com\n  ")
assert contact == f"Email: {getpass.getuser()}@example.com", contact
assert format_contact("LINE", " \n ") == ""
assert len(format_contact("other", "x" * 500)) == 200
lines = build_report(GAME, "note", contact).splitlines()
assert f"contact: {contact}" in lines[:40], lines[:6]
assert lines[2].startswith("created:") and lines[3] == f"contact: {contact}", lines[:6]

# the dialog collects details once and composes on every keystroke; same text as build_report
import time
details = collect_details(GAME)
drop_created = lambda t: [l for l in t.splitlines() if not l.startswith("created:")]
assert drop_created(compose_report(details, "note", contact)) == drop_created(build_report(GAME, "note", contact))
assert drop_created(compose_report(details)) == drop_created(build_report(GAME))
t0 = time.perf_counter()
for i in range(20):
    compose_report(details, "note " * i, contact)
per_call = (time.perf_counter() - t0) / 20
assert per_call < 0.05, f"compose_report took {per_call * 1000:.1f} ms"
print(f"compose_report {per_call * 1000:.2f} ms per call")

# another mod shipping tr.w3strings is reported as a conflict
game = Path(tempfile.mkdtemp())
(game / "content" / "content0").mkdir(parents=True)
(game / "bin" / "x64").mkdir(parents=True)
(game / "bin" / "x64" / "witcher3.exe").write_bytes(b"")
(game / "mods" / "modOther" / "content").mkdir(parents=True)
(game / "mods" / "modOther" / "content" / "tr.w3strings").write_bytes(b"")
(game / "mods" / "modkuntoonw3thai_1").mkdir()
from core.game_detect import identify
conflicts = report._conflicts(identify(game))
assert any("modOther has tr.w3strings" in c for c in conflicts), conflicts
assert any("modkuntoonw3thai_1" in c for c in conflicts), conflicts

# loose files in mods and mod folders without content\ show up instead of "(empty)"
(game / "mods" / "modThaiText.zip").write_bytes(b"zip")
(game / "mods" / "modNested" / "modNested" / "content").mkdir(parents=True)
mods = report._mods_listing(game / "mods")
assert "modThaiText.zip (file, 3 bytes)" in mods, mods
assert any(m.startswith("modNested:") and "no content folder" in m for m in mods), mods
assert not any(m.startswith("modOther:") and "no content folder" in m for m in mods), mods
assert "(empty)" not in mods, mods
empty = Path(tempfile.mkdtemp())
assert report._mods_listing(empty) == ["(empty)"]

# user.settings summary keeps Localization, Audio, subtitle/HUD, and Mods keys and drops unrelated sections
sample_ini = """\
[Rendering]
Resolution=1920x1080
[Localization]
RequestedTextLanguage=TR
RequestedSpeechLanguage=EN
Subtitles=false
[Audio]
MasterVolume=100
SoundVolume=0
DynamicRange=2
EnhancedHeadphoneMode=true
UnrelatedAudioKey=1
[Hud]
HudVisibility=true
OnelinersModule=false
SubtitleScale=4
DialogChoiceScale=0
MinimapRotation=true
[ContentManager/Mods]
Enabled=true
EnabledLocal=false
EnabledWorkshop=true
[Gameplay]
AutosaveTimeInterval=10
ModioEnabled=true
DisableModVerification=false
"""
summary = report._summarize_user_settings(sample_ini)
assert summary == [
    "Localization: RequestedTextLanguage=TR, RequestedSpeechLanguage=EN, Subtitles=false",
    "Audio: MasterVolume=100, SoundVolume=0, DynamicRange=2, EnhancedHeadphoneMode=true",
    "Hud: HudVisibility=true, OnelinersModule=false, SubtitleScale=4, DialogChoiceScale=0",
    "ContentManager/Mods: Enabled=true, EnabledLocal=false, EnabledWorkshop=true",
    "Gameplay (mods): ModioEnabled=true, DisableModVerification=false",
], summary
assert report._summarize_user_settings("[Rendering]\nFoo=1\n") == ["(no Localization/Audio/Hud/Mods entries)"]

# _describe_mod surfaces .cache and .w3speech, and check_content=False omits "no content folder"
mod_audio = Path(tempfile.mkdtemp())
(mod_audio / "content").mkdir()
(mod_audio / "content" / "soundspc.cache").write_bytes(b"snd")
(mod_audio / "content" / "enpc.w3speech").write_bytes(b"spch")
desc_audio = report._describe_mod(mod_audio)
assert "soundspc.cache" in desc_audio and "enpc.w3speech" in desc_audio, desc_audio
assert "no content folder" not in desc_audio
desc_nested = report._describe_mod(mod_audio.parent / mod_audio.name, check_content=False)
assert "no content folder" not in desc_nested

# _content_dirs reports soundspc.cache size or missing
content_game = Path(tempfile.mkdtemp())
(content_game / "content" / "content0").mkdir(parents=True)
(content_game / "bin" / "x64_dx12").mkdir(parents=True)
(content_game / "bin" / "x64_dx12" / "witcher3.exe").write_bytes(b"")
c_missing = report._content_dirs(identify(content_game))
assert any("content0/: 0 entries (soundspc.cache: missing)" == l for l in c_missing), c_missing
(content_game / "content" / "content0" / "soundspc.cache").write_bytes(b"1234567")
c_present = report._content_dirs(identify(content_game))
assert any("content0/: 1 entries (soundspc.cache: 7 bytes)" == l for l in c_present), c_present

# _parse_modio_config preserves duplicate "mod" keys
sample_modio_cfg = """\
{
    "mod": {
        "modID": 5064211,
        "isEnabled": false,
        "priority": 0
    },
    "mod": {
        "modID": 5082541,
        "isEnabled": true,
        "priority": 1
    }
}
"""
parsed_modio = report._parse_modio_config(sample_modio_cfg)
assert parsed_modio == {5064211: (False, 0), 5082541: (True, 1)}, parsed_modio

# _modio_mods_listing combines modioModsConfig.json, state.json, and mods/<id>
modio_tmp = Path(tempfile.mkdtemp())
cfg_file = modio_tmp / "modioModsConfig.json"
cfg_file.write_text(sample_modio_cfg, encoding="utf-8")
pub_root = modio_tmp / "public_modio"
(pub_root / "metadata").mkdir(parents=True)
(pub_root / "metadata" / "state.json").write_text(
    '{"Mods": [{"ID": 5064211, "Profile": {"name": "Smart Camera"}, "PathOnDisk": ""}, '
    '{"ID": 5082541, "Profile": {"name": "Audio Overhaul"}, "PathOnDisk": ""}]}',
    encoding="utf-8",
)
(pub_root / "mods" / "5064211" / "mods" / "modSmartCamera" / "content").mkdir(parents=True)
(pub_root / "mods" / "5064211" / "mods" / "modSmartCamera" / "content" / "blob0.bundle").write_bytes(b"x")
(pub_root / "mods" / "5082541" / "mods" / "modAudioFix" / "content").mkdir(parents=True)
(pub_root / "mods" / "5082541" / "mods" / "modAudioFix" / "content" / "soundspc.cache").write_bytes(b"sfx")
modio_lines = report._modio_mods_listing(None, public_root=pub_root, config_paths=[cfg_file])
assert len(modio_lines) == 2, modio_lines
assert "5064211 (Smart Camera) [disabled, prio=0]: mods/modSmartCamera;" in modio_lines[0], modio_lines
assert "5082541 (Audio Overhaul) [enabled, prio=1]: mods/modAudioFix;" in modio_lines[1] and "soundspc.cache" in modio_lines[1], modio_lines

# _workshop_mods_listing discovers steamapps/workshop/content/292030
steam_tmp = Path(tempfile.mkdtemp())
ws_game = steam_tmp / "steamapps" / "common" / "The Witcher 3"
(ws_game / "content" / "content0").mkdir(parents=True)
(ws_game / "bin" / "x64_dx12").mkdir(parents=True)
(ws_game / "bin" / "x64_dx12" / "witcher3.exe").write_bytes(b"")
ws_mod = steam_tmp / "steamapps" / "workshop" / "content" / "292030" / "123456789" / "mods" / "modAudio" / "content"
ws_mod.mkdir(parents=True)
(ws_mod / "soundspc.cache").write_bytes(b"sfx")
ws_lines = report._workshop_mods_listing(identify(ws_game))
assert len(ws_lines) == 1 and "123456789 (mods/modAudio):" in ws_lines[0] and "soundspc.cache" in ws_lines[0], ws_lines

# --- guided validation & anti-vague guard ---
from core.report_guide import (
    CATEGORIES,
    MAX_ATTACHMENTS,
    diagnose_quick_fixes,
    prepare_attachment,
    prepare_clipboard_image,
    validate_report_input,
)

assert len(CATEGORIES) == 7
r_no_cat = validate_report_input("", {}, "ข้อความยาวพอสมควรแต่อย่าลืมเลือกหมวดก่อน")
assert not r_no_cat.ok and r_no_cat.field == "category", r_no_cat

r_no_ans = validate_report_input("no_thai", {"what_shows": "เป็นภาษาอังกฤษทั้งหมด"}, "กดติดตั้งแล้วเข้าเกมตั้งค่าเป็นภาษาไทยแล้วแต่ซับยังเป็นอังกฤษ")
assert not r_no_ans.ok and r_no_ans.field.startswith("question:"), r_no_ans

full_answers = {
    "what_shows": "เป็นภาษาอังกฤษทั้งหมด (ทั้งเมนูและซับบทพูด)",
    "game_lang_set": 'เปลี่ยนเป็น "ไทย" ในเกมแล้ว',
    "store": "Steam",
}
for bad_note in (
    "",
    "ใช้ไม่ได้",
    "ไม่ขึ้นภาษาไทย",
    "ลงแล้วใช้ไม่ได้",
    "ลงแล้วใช้ไม่ได้ครับ",
    "ลงแล้วใช้ไม่ได้ ไม่ขึ้นภาษาไทย ช่วยหน่อยครับ",
    "ลงแล้วไม่ขึ้นภาษาไทยเลยครับ แอดมินช่วยดูให้หน่อย",
    "กกกกกกกกกกกกกกกกกกกกกกกกกก",
    "....................!!!!",
    "121212121212121212121212",
):
    res = validate_report_input("no_thai", full_answers, bad_note)
    assert not res.ok and res.field == "note", (bad_note, res)

good_note = "กดติดตั้งเสร็จแล้ว เข้าเกมผ่าน Steam ไปตั้งค่าเลือกคำว่า ไทย แล้ว แต่พอโหลดเซฟเข้ามาเมนูและซับยังเป็นอังกฤษทั้งหมด"
res_ok = validate_report_input("no_thai", full_answers, good_note)
assert res_ok.ok, res_ok

# --- quick-fix auto-check ---
hints_empty = diagnose_quick_fixes("")
assert any(h.code == "game_folder" for h in hints_empty), hints_empty

hints_fake = diagnose_quick_fixes(str(game))
# fake game folder is missing real version / not installed + has conflicts
assert any(h.code in ("game_folder", "not_installed", "conflicting_mods") for h in hints_fake), hints_fake
for h in hints_empty + hints_fake:
    low = (h.title + " " + h.body).lower()
    for jargon in ("w3strings", "redswf", "mods.settings", "traceback"):
        assert jargon not in low, f"technical jargon leaked into quick-fix hint: {h}"

# --- attachments: compression, limits, and type guard ---
from PIL import Image
import http.server
import threading

att_dir = Path(tempfile.mkdtemp())
big_png = att_dir / f"shot_{getpass.getuser()}_big.png"
Image.new("RGB", (2600, 1600), (40, 80, 120)).save(big_png)
att_img = prepare_attachment(big_png)
assert att_img.is_image and att_img.size > 0
assert getpass.getuser().lower() not in att_img.name.lower() or len(getpass.getuser()) < 3
with Image.open(report.io.BytesIO(att_img.data) if hasattr(report, "io") else __import__("io").BytesIO(att_img.data)) as out_im:
    assert max(out_im.size) <= 1920, out_im.size

# clipboard image
clip_att = prepare_clipboard_image(Image.new("RGB", (800, 600), (200, 100, 50)), [att_img], index=1)
assert clip_att.name.startswith("screenshot_1.") and clip_att.is_image

# disallowed extensions (.exe, .svg)
for bad_name in ("evil.exe", "xss.svg", "page.html"):
    bad_p = att_dir / bad_name
    bad_p.write_bytes(b"hello")
    try:
        prepare_attachment(bad_p)
        raise AssertionError(f"should reject {bad_name}")
    except ValueError:
        pass

# allowed text file + max 5 files cap
txt_p = att_dir / "notes.txt"
txt_p.write_text("hello log", encoding="utf-8")
att_txt = prepare_attachment(txt_p)
assert not att_txt.is_image and att_txt.name == "notes.txt"
try:
    prepare_attachment(txt_p, [att_txt] * MAX_ATTACHMENTS)
    raise AssertionError("should reject 6th attachment")
except ValueError:
    pass

# structured compose_report includes headers & sections while preserving contact at line 3
structured = compose_report(
    details,
    note=good_note,
    contact=contact,
    category_id="no_thai",
    answers=full_answers,
    captured_error="sample error text",
    attachments=[att_img, att_txt],
)
s_lines = structured.splitlines()
assert s_lines[2].startswith("created:") and s_lines[3] == f"contact: {contact}", s_lines[:8]
assert any(l.startswith("category: no_thai") for l in s_lines[:20]), s_lines[:20]
assert any(l.startswith("summary:") for l in s_lines[:20]), s_lines[:20]
assert any(l == "attachments: 2" for l in s_lines[:20]), s_lines[:20]
for marker in ("[problem category]", "[guided answers]", "[captured error]", "[user note]", "[attachments]"):
    assert marker in structured, marker

# current_options included in collect_details
from core.options import InstallOptions
det_with_opts = collect_details(GAME, current_options=InstallOptions())
assert "[current app options]" in det_with_opts

# mock HTTP server verifies multipart/form-data upload end-to-end
captured_req: dict = {}


class _Handler(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        captured_req["content_type"] = self.headers.get("Content-Type", "")
        captured_req["body"] = self.rfile.read(length)
        self.send_response(201)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(b'{"id":"mock1234"}')

    def log_message(self, *_args):
        pass


server = http.server.HTTPServer(("127.0.0.1", 0), _Handler)
port = server.server_address[1]
t = threading.Thread(target=server.serve_forever, daemon=True)
t.start()
try:
    os.environ["THAIW3_REPORT_URL"] = f"http://127.0.0.1:{port}/report"
    rid = send_report(structured, attachments=[att_img, att_txt])
    assert rid == "mock1234", rid
    assert captured_req["content_type"].startswith("multipart/form-data; boundary="), captured_req["content_type"]
    assert b'name="report"' in captured_req["body"]
    assert b'name="file"' in captured_req["body"]
    assert b"hello log" in captured_req["body"]
    assert att_img.data in captured_req["body"]
    print("multipart upload mock ok")
finally:
    server.shutdown()
    server.server_close()

# friendly upload errors never leak raw English server messages
import io as _io
from gui.report_dialog import _friendly_upload_error

def _http_err(code: int, payload: str) -> urllib.error.HTTPError:
    return urllib.error.HTTPError("http://example/report", code, "err", {}, _io.BytesIO(payload.encode("utf-8")))

msg_old_worker = _friendly_upload_error(_http_err(400, '{"error":"not a ThaiW3Setup report"}'), has_attachments=True)
assert "ยังไม่เปิดรับไฟล์แนบ" in msg_old_worker and "ThaiW3Setup report" not in msg_old_worker, msg_old_worker
msg_bad_type = _friendly_upload_error(_http_err(400, '{"error":"unsupported attachment type: .exe"}'), has_attachments=True)
assert "ไม่รองรับ" in msg_bad_type and "unsupported" not in msg_bad_type, msg_bad_type
msg_rate = _friendly_upload_error(_http_err(429, '{"error":"too many reports"}'))
assert "ถี่เกินไป" in msg_rate, msg_rate
msg_500 = _friendly_upload_error(_http_err(500, "internal error"))
assert "ขัดข้องชั่วคราว" in msg_500 and "500" not in msg_500, msg_500

os.environ["THAIW3_REPORT_URL"] = "http://127.0.0.1:8787/report"
try:
    print("uploaded", send_report(text))
except urllib.error.HTTPError as exc:
    assert exc.code == 429, exc  # local rate limit from earlier runs
    print("upload rate limited")
except urllib.error.URLError:
    print("no local worker, upload skipped")
print("test_report ok")
