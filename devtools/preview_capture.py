"""Capture & measurement helper for the 1:1 In-Game Simulator (`assets/preview/`).

Subcommands:
    python devtools/preview_capture.py checklist
    python devtools/preview_capture.py install-blank [--game <path>] [--font CSPraKas]
    python devtools/preview_capture.py remove-blank [--game <path>]
    python devtools/preview_capture.py inspect-swf [--game <path>]
    python devtools/preview_capture.py import <scene>=<image_path> [...] [--ref]
"""

from __future__ import annotations

import argparse
import os
import shutil
import struct
import subprocess
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT_CLEAN = ROOT / "assets" / "preview"
OUT_REF = ROOT / "devtools" / "preview_refs"

SCENES: dict[str, dict[str, str]] = {
    "dialog": {
        "title": "1. ฉากสนทนา (Dialog + Choices)",
        "where": "คุยกับ NPC ที่มีทั้งบทพูดและตัวเลือกบทสนทนา (เช่น คุยกับชาวบ้านหรือในโรงเตี๊ยม)",
        "notes": "ควรมีแถบตัวเลือกขึ้นด้านขวาและซับด้านล่างพร้อมกัน",
    },
    "gameplay": {
        "title": "2. ระหว่างเล่น + HUD (Gameplay + Quest + Oneliner)",
        "where": "เดินในหมู่บ้าน/เมืองใกล้ NPC ที่กำลังพูด และมีเควสหลักเปิดอยู่มุมขวาบน",
        "notes": "เปิด Minimap / Health Bar / Active Quest ตามปกติของเกม",
    },
    "bestiary": {
        "title": "3. สมุดบันทึก / สัตว์ประหลาด (Bestiary / Journal)",
        "where": "เปิดเมนู Glossary -> Bestiary เลือกมอนสเตอร์ที่มีคำอธิบายยาว ๆ (เช่น Griffin)",
        "notes": "รอบ --ref ใช้เปิดเทียบพิกัดหัวข้อ Bold / คำโปรย Italic / ย่อหน้า Regular",
    },
    "inventory": {
        "title": "4. ช่องเก็บของ / Tooltip & สกิล (Inventory / Character)",
        "where": "เปิด Inventory หรือ Character แล้วเอาเมาส์ชี้ไอเทม/สกิลให้ Tooltip แสดงขึ้นมา",
        "notes": "ควรมีข้อความอธิบายหลายบรรทัดและสีหมวดสกิล",
    },
    "book": {
        "title": "5. หนังสือ / จดหมาย (Book / Letter)",
        "where": "เปิดอ่านหนังสือหรือจดหมายจาก Inventory (พื้นกระดาษสีอ่อน)",
        "notes": "ใช้เช็กความคมและน้ำหนักเส้นตัวอักษรสีเข้มบนพื้นสว่าง",
    },
    "menu": {
        "title": "6. เมนูหลัก / ตั้งค่า (Main Menu / Options)",
        "where": "เข้า Options -> Language หรือ Gameplay ที่มีรายการเมนูซ้าย + แถวตั้งค่าขวา",
        "notes": "ใช้เทียบตัวหนังสือเมนูและปุ่มตั้งค่า",
    },
    "inline_names": {
        "title": "7. ชื่อตัวละคร/ชื่อเมืองในประโยค (Inline Proper Names)",
        "where": "ฉากสนทนาที่มีทั้งชื่อผู้พูดและชื่อตัวละคร/ชื่อเมืองอยู่ในประโยค (เช่น Gaunter O'Dimm พูดถึง Yennefer แห่ง Vengerberg)",
        "notes": "ใช้เทียบการแทนชื่อตัวละครและชื่อเมืองในประโยคทั้งโหมดไทยล้วนและ 2 ภาษา",
    },
}

DEFAULT_GAME_CANDIDATES = [
    os.environ.get("W3_GAME", ""),
    r"C:\Program Files (x86)\Steam\steamapps\common\The Witcher 3",
    r"D:\SteamLibrary\steamapps\common\The Witcher 3",
]


def resolve_game(explicit: str | None) -> Path:
    if explicit:
        p = Path(explicit)
        if not p.is_dir():
            raise SystemExit(f"Game folder not found: {p}")
        return p
    for cand in DEFAULT_GAME_CANDIDATES:
        if cand and (Path(cand) / "content" / "content0" / "bundles").is_dir():
            return Path(cand)
    raise SystemExit("Could not find Witcher 3 folder; pass --game <path> or set W3_GAME")


def cmd_checklist(_args: argparse.Namespace) -> None:
    print("=== คู่มือการแคปภาพ 6 ฉากสำหรับจำลองในเกม 1:1 ===\n")
    print("การตั้งค่าก่อนแคป (สำคัญมากเพื่อให้สเกลตรง 1:1):")
    print("  1. ตั้งความละเอียดเกม: 1920 x 1080 (Full HD 16:9)")
    print("  2. ตั้ง HUD Size ใน Options -> Display -> HUD Configuration เป็นค่าปกติ (Default)")
    print("  3. แนะนำให้ตั้งค่าตัวเกม Options -> Video -> Subtitles เปิดไว้\n")
    print("ขั้นตอนที่ 1: แคปภาพอ้างอิงที่มีตัวอักษรปกติ (สำหรับโหมด Dev Calibration)")
    print("  - เปิดเกมปกติ (ยังไม่ต้องลงม็อดล่องหน)")
    print("  - แคปครบทั้ง 6 ฉากด้านล่าง แล้วนำเข้าด้วย:")
    print("    python devtools/preview_capture.py import --ref dialog=... gameplay=... bestiary=... inventory=... book=... menu=...\n")
    print("ขั้นตอนที่ 2: แคปภาพพื้นหลังสะอาดแบบไม่มีตัวอักษร (สำหรับใส่ในตัวติดตั้ง)")
    print("  - รัน: python devtools/preview_capture.py install-blank")
    print("  - เข้าเกมแล้วแคปทั้ง 6 ฉากเดียวกัน (ทุกกรอบ/Tooltip/กระดาษจะยังขนาดเท่าจริงเป๊ะ แต่ไร้ตัวอักษร)")
    print("  - รัน: python devtools/preview_capture.py remove-blank")
    print("  - นำเข้าด้วย:")
    print("    python devtools/preview_capture.py import dialog=... gameplay=... bestiary=... inventory=... book=... menu=...\n")
    print("รายการทั้ง 6 ฉาก:")
    for sid, info in SCENES.items():
        print(f"  [{sid}] {info['title']}")
        print(f"      หน้าจอ: {info['where']}")
        print(f"      หมายเหตุ: {info['notes']}")


def run_blank_example(extra_args: list[str]) -> int:
    cmd = ["cargo", "run", "-p", "thaiw3-core", "--example", "blank_capture", "--", *extra_args]
    print("Running:", " ".join(cmd))
    return subprocess.call(cmd, cwd=ROOT)


def cmd_install_blank(args: argparse.Namespace) -> None:
    extra = ["--font", args.font]
    if args.game:
        extra.extend(["--game", str(resolve_game(args.game))])
    rc = run_blank_example(extra)
    if rc != 0:
        raise SystemExit(rc)


def cmd_remove_blank(args: argparse.Namespace) -> None:
    extra = ["--remove"]
    if args.game:
        extra.extend(["--game", str(resolve_game(args.game))])
    rc = run_blank_example(extra)
    if rc != 0:
        raise SystemExit(rc)


def lz4_decompress(src: bytes) -> bytes:
    dst = bytearray()
    i = 0
    n = len(src)
    while i < n:
        tok = src[i]
        i += 1
        ll = tok >> 4
        if ll == 15:
            while True:
                b = src[i]
                i += 1
                ll += b
                if b != 255:
                    break
        dst.extend(src[i : i + ll])
        i += ll
        if i >= n:
            break
        off = src[i] | (src[i + 1] << 8)
        i += 2
        ml = (tok & 15) + 4
        if ml == 19:
            while True:
                b = src[i]
                i += 1
                ml += b
                if b != 255:
                    break
        start = len(dst) - off
        for k in range(ml):
            dst.append(dst[start + k])
    return bytes(dst)


def iter_bundle(path: Path, targets: list[str]) -> list[tuple[str, bytes]]:
    blob = path.read_bytes()
    if blob[:8] != b"POTATO70":
        raise SystemExit(f"Not a POTATO70 bundle: {path}")
    toc_size = struct.unpack_from("<I", blob, 16)[0]
    ver = struct.unpack_from("<H", blob, 20)[0]
    esize = 304 if ver >= 5 else 320
    toc = blob[32 : 32 + toc_size]
    out: list[tuple[str, bytes]] = []
    for i in range(toc_size // esize):
        e = toc[i * esize : (i + 1) * esize]
        name = e[:256].split(b"\0")[0].decode("latin1")
        if not any(name.endswith(t) for t in targets):
            continue
        if ver >= 5:
            off = struct.unpack_from("<Q", e, 272)[0]
            usz, zsz = struct.unpack_from("<II", e, 280)
            comp = struct.unpack_from("<I", e, 292)[0]
        else:
            usz, zsz, off = struct.unpack_from("<III", e, 276)
            comp = struct.unpack_from("<I", e, 316)[0]
        raw = blob[off : off + zsz]
        if comp == 1:
            raw = zlib.decompress(raw)
        elif comp in (4, 5):
            raw = lz4_decompress(raw)
        elif comp != 0:
            continue
        if len(raw) >= usz:
            raw = raw[:usz]
        out.append((name, raw))
    return out


def read_rect(d: bytes, p: int) -> tuple[tuple[float, float, float, float], int]:
    nbits = d[p] >> 3
    rlen = (5 + 4 * nbits + 7) // 8
    bits = 0
    for b in d[p : p + rlen]:
        bits = (bits << 8) | b
    bits >>= rlen * 8 - 5 - 4 * nbits
    mask = (1 << nbits) - 1

    def signed(v: int) -> int:
        return v - (1 << nbits) if nbits and (v & (1 << (nbits - 1))) else v

    ymax = signed(bits & mask)
    ymin = signed((bits >> nbits) & mask)
    xmax = signed((bits >> (2 * nbits)) & mask)
    xmin = signed((bits >> (3 * nbits)) & mask)
    return (xmin / 20.0, ymin / 20.0, (xmax - xmin) / 20.0, (ymax - ymin) / 20.0), rlen


def parse_edit_texts(data: bytes) -> list[tuple[int, int, float | None, str | None, int | None, float | None, bool]]:
    idx = data.find(b"CFX")
    if idx == -1:
        return []
    body = zlib.decompressobj().decompress(data[idx + 8 :])
    _, rlen = read_rect(body, 0)
    out = []

    def scan(p: int, end: int) -> None:
        while p + 2 <= end:
            cl = struct.unpack_from("<H", body, p)[0]
            p += 2
            code = cl >> 6
            ln = cl & 0x3F
            if ln == 0x3F:
                ln = struct.unpack_from("<I", body, p)[0]
                p += 4
            if p + ln > end:
                break
            if code == 39:
                scan(p + 4, p + ln)
            elif code == 37:
                rect, rl = read_rect(body, p + 2)
                q = p + 2 + rl
                f1, f2 = body[q], body[q + 1]
                q += 2
                fh = None
                col = None
                align = None
                lead = None
                if f1 & 1:
                    q += 2
                if f2 & 0x80:
                    q = body.index(0, q) + 1
                if (f1 & 1) or (f2 & 0x80):
                    fh = struct.unpack_from("<H", body, q)[0] / 20.0
                    q += 2
                if f1 & 4:
                    r, g, b, _a = body[q : q + 4]
                    col = f"#{r:02x}{g:02x}{b:02x}"
                    q += 4
                if f1 & 2:
                    q += 2
                if f2 & 0x20:
                    align = body[q]
                    lead = struct.unpack_from("<h", body, q + 7)[0] / 20.0
                    q += 9
                out.append((round(rect[2]), round(rect[3]), fh, col, align, lead, bool(f1 & 0x20)))
            p += ln
            if code == 0:
                break

    scan(rlen + 4, len(body))
    return out


def cmd_inspect_swf(args: argparse.Namespace) -> None:
    game = resolve_game(args.game)
    bundles = game / "content" / "content0" / "bundles"
    targets = [
        "hud_dialog.redswf",
        "hud_subtitles.redswf",
        "panel_glossary_bestiary.redswf",
        "panel_inventory.redswf",
        "panel_character.redswf",
        "componentslib.redswf",
        "panel_glossary_books.redswf",
        "panel_noticeboard.redswf",
        "panel_mainmenu.redswf",
        "panel_common.redswf",
    ]
    align_names = {0: "left", 1: "right", 2: "center", 3: "justify"}

    for bname in ("r4gui.bundle", "startup.bundle"):
        bpath = bundles / bname
        if not bpath.is_file():
            continue
        for name, data in iter_bundle(bpath, targets):
            fields = parse_edit_texts(data)
            short = name.rsplit("\\", 1)[-1]
            print(f"[{bname}] {short} ({len(fields)} DefineEditText fields)")
            seen = set()
            for w, h, fh, col, align, lead, ml in fields:
                if fh is None or w < 100:
                    continue
                key = (fh, col, w, h, align, lead, ml)
                if key in seen:
                    continue
                seen.add(key)
                al_txt = align_names.get(align or 0, str(align))
                print(f"    w={w:4d} h={h:4d}  size={fh:4.1f}  color={col or 'none':7s}  align={al_txt:7s}  lead={lead}  multiline={ml}")


def cmd_import(args: argparse.Namespace) -> None:
    try:
        from PIL import Image
    except ImportError as exc:
        raise SystemExit(f"Pillow is required for import: {exc}")

    out_dir = OUT_REF if args.ref else OUT_CLEAN
    out_dir.mkdir(parents=True, exist_ok=True)

    for item in args.items:
        scene, sep, raw_path = item.partition("=")
        if not sep or scene not in SCENES:
            valid = ", ".join(SCENES)
            raise SystemExit(f"Invalid item '{item}'. Expected <scene>=<path> where scene in ({valid})")
        src = Path(raw_path.strip('"'))
        if not src.is_file():
            raise SystemExit(f"Image not found: {src}")

        img = Image.open(src).convert("RGB")
        ratio = img.width / max(1, img.height)
        target_ratio = 16 / 9
        if abs(ratio - target_ratio) / target_ratio > 0.02:
            print(f"WARNING: {scene} ({src.name}) aspect ratio {img.width}x{img.height} differs from 16:9", file=sys.stderr)

        if (img.width, img.height) != (1920, 1080):
            img = img.resize((1920, 1080), Image.LANCZOS)

        if args.ref:
            dst = out_dir / f"{scene}.png"
            img.save(dst, "PNG", optimize=True)
        else:
            dst = out_dir / f"{scene}.webp"
            img.save(dst, "WEBP", quality=84, method=6)
            debug_assets = ROOT / "target" / "debug" / "assets"
            if debug_assets.is_dir():
                debug_preview = debug_assets / "preview"
                debug_preview.mkdir(parents=True, exist_ok=True)
                shutil.copy2(dst, debug_preview / dst.name)

        kb = dst.stat().st_size / 1024.0
        print(f"Saved {dst.relative_to(ROOT)} ({img.width}x{img.height}, {kb:.1f} KB)")


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description="1:1 In-Game Simulator capture & SWF inspection tool")
    sub = p.add_subparsers(dest="cmd", required=True)

    s_chk = sub.add_parser("checklist", help="Print capture guide for all 6 scenes")
    s_chk.set_defaults(func=cmd_checklist)

    s_inst = sub.add_parser("install-blank", help="Install mod0000_BlankCapture with invisible glyphs")
    s_inst.add_argument("--game", help="Path to Witcher 3 folder")
    s_inst.add_argument("--font", default="CSPraKas", help="Donor font key (default: CSPraKas)")
    s_inst.set_defaults(func=cmd_install_blank)

    s_rem = sub.add_parser("remove-blank", help="Remove mod0000_BlankCapture from game mods/")
    s_rem.add_argument("--game", help="Path to Witcher 3 folder")
    s_rem.set_defaults(func=cmd_remove_blank)

    s_insp = sub.add_parser("inspect-swf", help="Print DefineEditText metrics from game .redswf files")
    s_insp.add_argument("--game", help="Path to Witcher 3 folder")
    s_insp.set_defaults(func=cmd_inspect_swf)

    s_imp = sub.add_parser("import", help="Resize & import captured screenshots as 1920x1080 WebP (or PNG with --ref)")
    s_imp.add_argument("items", nargs="+", help="Pairs of <scene>=<image_path>")
    s_imp.add_argument("--ref", action="store_true", help="Save to devtools/preview_refs/<scene>.png for Dev Calibration")
    s_imp.set_defaults(func=cmd_import)

    return p


def main() -> None:
    parser = build_parser()
    args = parser.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
