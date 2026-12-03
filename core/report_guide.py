"""Guided problem categories, anti-vague validation, quick-fix auto-checks, and attachment helpers."""
from __future__ import annotations

import getpass
import io
import os
import re
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable

from PIL import Image, ImageOps, UnidentifiedImageError, features

from .compat import OK
from .game_detect import EDITION_UNKNOWN, identify
from .installer import (OUR_MODS, PATCH_MODS, foreign_thai_mods, legacy_mods, renamed_our_mods,
                        status as install_status)
from .mods_settings import documents_dir, settings_paths
from .options import SLOT_TR
from .osutil import WINDOWS

MIN_NOTE_CHARS = 20
MIN_UNIQUE_CHARS = 6
MIN_CONCRETE_CHARS = 8

MAX_ATTACHMENTS = 5
MAX_ATTACHMENTS_TOTAL_BYTES = 10 * 1024 * 1024  # 10 MB
MAX_IMAGE_DIM = 1920
COMPRESS_THRESHOLD = 500 * 1024  # 500 KB

IMAGE_EXTS = frozenset({".png", ".jpg", ".jpeg", ".webp", ".bmp"})
FILE_EXTS = frozenset({".txt", ".log", ".settings", ".json", ".zip"})
ALLOWED_EXTS = IMAGE_EXTS | FILE_EXTS

MIME_BY_EXT = {
    ".png": "image/png",
    ".jpg": "image/jpeg",
    ".jpeg": "image/jpeg",
    ".webp": "image/webp",
    ".txt": "text/plain; charset=utf-8",
    ".log": "text/plain; charset=utf-8",
    ".settings": "text/plain; charset=utf-8",
    ".json": "application/json",
    ".zip": "application/zip",
}

USER_SETTINGS_FILES = ("dx12user.settings", "user.settings")


@dataclass(frozen=True)
class Question:
    key: str
    label: str
    choices: tuple[str, ...]


@dataclass(frozen=True)
class Category:
    id: str
    label: str
    note_prompt: str
    example: str
    questions: tuple[Question, ...]


@dataclass(frozen=True)
class ValidationResult:
    ok: bool
    field: str = ""  # "category", "question:<key>", "note", or ""
    message: str = ""
    hint: str = ""


@dataclass(frozen=True)
class QuickFixHint:
    code: str
    title: str
    body: str


@dataclass(frozen=True)
class Attachment:
    name: str
    content_type: str
    data: bytes
    is_image: bool

    @property
    def size(self) -> int:
        return len(self.data)


CATEGORIES: tuple[Category, ...] = (
    Category(
        id="install",
        label="ติดตั้งหรืออัปเดตไม่ได้",
        note_prompt="เล่าเพิ่มอีกนิดว่ากดทำอะไรไปบ้าง และหน้าจอขึ้นข้อความว่าอะไร",
        example=(
            "ตัวอย่างที่ดี: กดปุ่มติดตั้งแล้วแถบวิ่งไปถึงประมาณครึ่งทาง "
            "จากนั้นขึ้นกล่องแจ้งเตือนว่าเปิดไฟล์ไม่ได้ (ถ้าแนบรูปหน้าจอตอนขึ้นแจ้งเตือนมาด้วยจะช่วยได้มาก)"
        ),
        questions=(
            Question(
                key="symptom",
                label="อาการที่เจอคือข้อไหน?",
                choices=(
                    "กดติดตั้งแล้วขึ้นกล่องแจ้งเตือนว่าผิดพลาด",
                    "แถบดาวน์โหลดหรือติดตั้งค้างอยู่กับที่ไม่ขยับ",
                    "โปรแกรมหาโฟลเดอร์เกมไม่เจอ",
                    "เปิดโปรแกรมติดตั้งไม่ได้ หรือเปิดแล้วปิดเอง",
                    "อาการอื่น (อธิบายเพิ่มด้านล่าง)",
                ),
            ),
            Question(
                key="launch_from",
                label="เปิดโปรแกรมนี้จากที่ไหน?",
                choices=(
                    "แตกไฟล์ออกมาเป็นโฟลเดอร์แล้วค่อยเปิด",
                    "กดเปิดตรง ๆ จากในไฟล์ซิป (ยังไม่ได้แตกไฟล์)",
                    "ไม่แน่ใจ",
                ),
            ),
        ),
    ),
    Category(
        id="no_thai",
        label="ติดตั้งแล้ว แต่ในเกมยังไม่เป็นภาษาไทย",
        note_prompt="เล่าเพิ่มอีกนิดว่าเข้าเกมแล้วเห็นภาษาอะไรตรงไหนบ้าง และลองทำอะไรไปแล้วบ้าง",
        example=(
            "ตัวอย่างที่ดี: กดติดตั้งเสร็จแล้ว เข้าเกมไปที่ตั้งค่าภาษาและเลือกคำว่า \"ไทย\" แล้ว "
            "แต่พอโหลดเซฟเข้ามา เมนูยังเป็นอังกฤษและซับบทพูดก็ไม่เปลี่ยนเป็นไทย"
        ),
        questions=(
            Question(
                key="what_shows",
                label="ตอนนี้ในเกมแสดงเป็นภาษาอะไรอยู่?",
                choices=(
                    "เป็นภาษาอังกฤษทั้งหมด (ทั้งเมนูและซับบทพูด)",
                    "เมนูเป็นภาษาไทย แต่ซับบทพูดยังเป็นภาษาอังกฤษ",
                    "ซับบทพูดเป็นภาษาไทย แต่เมนูยังเป็นภาษาอังกฤษ",
                    "เป็นภาษาตุรกี หรือภาษาอื่นที่ไม่ใช่ไทย",
                ),
            ),
            Question(
                key="game_lang_set",
                label="เข้าไปเปลี่ยนภาษาในเมนูตั้งค่าของเกมเป็น \"ไทย\" แล้วหรือยัง?",
                choices=(
                    "เปลี่ยนเป็น \"ไทย\" ในเกมแล้ว",
                    "หาคำว่า \"ไทย\" ในเมนูตั้งค่าของเกมไม่เจอ",
                    "ยังไม่ได้เข้าไปเปลี่ยนภาษาในเกม",
                    "เลือกติดตั้งแบบแทนภาษาอังกฤษ (สำหรับเกมจาก Xbox)",
                ),
            ),
            Question(
                key="store",
                label="ซื้อหรือเปิดเกมจากช่องทางไหน?",
                choices=(
                    "Steam",
                    "GOG",
                    "Epic Games",
                    "Xbox / Microsoft Store",
                    "Mac (CrossOver / Whisky / อื่น ๆ)",
                    "อื่น ๆ",
                ),
            ),
        ),
    ),
    Category(
        id="font_sub",
        label="ตัวอักษรเพี้ยน / สระลอย / ซับล้นหรือบังจอ",
        note_prompt="อธิบายอาการที่เห็นบนหน้าจอ เช่น ตัวอักษรเป็นแบบไหน และเกิดตอนทำอะไรอยู่",
        example=(
            "ตัวอย่างที่ดี: ตอนคุยกับตัวละครในฉากสนทนา ซับบรรทัดล่างซ้อนทับกับกล่องเลือกคำตอบ "
            "ใช้ฟอนต์ Sarabun ขนาด 32 (แนบรูปหน้าจอในเกมมาด้วยจะช่วยแก้ได้เร็วมาก)"
        ),
        questions=(
            Question(
                key="where",
                label="เจออาการนี้ตรงส่วนไหนของเกม?",
                choices=(
                    "ซับระหว่างเล่น (ตอนเดินหรือต่อสู้)",
                    "ซับในฉากสนทนา หรือกล่องเลือกคำตอบ",
                    "หน้าเมนู / ชื่อของ / แผนที่ / สมุดบันทึก",
                    "วิดีโอคัตซีนเล่าเรื่อง",
                    "เป็นเกือบทุกส่วนในเกม",
                ),
            ),
            Question(
                key="kind",
                label="ลักษณะอาการที่เจอคือแบบไหน?",
                choices=(
                    "ตัวอักษรขึ้นเป็นสี่เหลี่ยม หรืออ่านไม่ออก",
                    "สระลอย วรรณยุกต์ซ้อนกัน หรือวรรณยุกต์หาย",
                    "ตัวหนังสือใหญ่หรือเล็กเกินไป / ตกขอบจอ",
                    "ข้อความซ้อนทับกัน หรือตำแหน่งเลื่อนผิดที่",
                    "อาการอื่น (อธิบายเพิ่มด้านล่าง)",
                ),
            ),
        ),
    ),
    Category(
        id="crash",
        label="เกมเด้ง / ค้าง / เข้าเกมไม่ได้หลังลงภาษาไทย",
        note_prompt="เล่าว่าเด้งตอนจังหวะไหน และมีหน้าต่างแจ้งเตือนข้อความอะไรขึ้นมาบ้าง",
        example=(
            "ตัวอย่างที่ดี: กดเริ่มเกมผ่าน Steam แล้วขึ้นหน้าต่างแจ้งเตือนสีแดงพร้อมข้อความยาว ๆ "
            "ก่อนเข้าหน้าเมนูหลัก พอลองกดถอนภาษาไทยออกเกมเข้าได้ตามปกติ (แคปรูปหน้าต่างนั้นแนบมาได้เลย)"
        ),
        questions=(
            Question(
                key="when",
                label="เกมเด้งหรือค้างตอนจังหวะไหน?",
                choices=(
                    "กดเริ่มเกมแล้วขึ้นหน้าต่างแจ้งเตือนผิดพลาดก่อนเข้าเกม",
                    "เข้าหน้าเมนูหลักได้ แต่เด้งหรือค้างตอนโหลดเซฟ",
                    "เล่นอยู่ดี ๆ แล้วเด้งหรือค้างระหว่างเล่น",
                    "กดเริ่มเกมแล้วเงียบไปเลย ไม่เปิดขึ้นมา",
                ),
            ),
            Question(
                key="after_uninstall",
                label="ถ้าลองกด \"ถอนการติดตั้ง\" ภาษาไทยออก เกมกลับมาเข้าได้ไหม?",
                choices=(
                    "ถอนออกแล้วเข้าเกมได้ตามปกติ",
                    "ถอนออกแล้วก็ยังเข้าไม่ได้เหมือนเดิม",
                    "ยังไม่ได้ลองถอนออก",
                ),
            ),
        ),
    ),
    Category(
        id="translation",
        label="คำแปลผิด / แปลแปลก / ยังไม่แปลบางจุด",
        note_prompt="ระบุชื่อเควส ชื่อตัวละคร หรือข้อความที่เจอ เพื่อให้ทีมงานหาตำแหน่งแก้ไขได้ตรงจุด",
        example=(
            "ตัวอย่างที่ดี: ในเควส [ชื่อเควส] ตอนคุยกับ [ชื่อตัวละคร] มีประโยคว่า \"...\" "
            "ซึ่งยังเป็นภาษาอังกฤษ หรือแปลความหมายคลาดเคลื่อน (แนบรูปหน้าจอตอนเจอข้อความมาได้เลย)"
        ),
        questions=(
            Question(
                key="area",
                label="เจอข้อความนี้ตรงส่วนไหนของเกม?",
                choices=(
                    "บทพูดในฉากสนทนา หรือระหว่างเดินเล่น",
                    "ชื่อเควส หรือคำอธิบายเควส",
                    "ชื่อของ / สกิล / มอนสเตอร์ / การ์ดเกวนต์",
                    "หน้าเมนู หรือคำอธิบายระบบเกม",
                    "วิดีโอคัตซีนเล่าเรื่อง",
                ),
            ),
            Question(
                key="issue",
                label="ลักษณะปัญหาของคำแปลคือแบบไหน?",
                choices=(
                    "ยังขึ้นเป็นภาษาอังกฤษอยู่ (ยังไม่แปล)",
                    "แปลความหมายผิด หรือไม่ตรงกับบริบท",
                    "พิมพ์ผิด / คำตกหล่น / มีสัญลักษณ์แปลก ๆ ปนอยู่",
                ),
            ),
        ),
    ),
    Category(
        id="other_mod",
        label="มีปัญหากับม็อดอื่นที่ลงไว้",
        note_prompt="ระบุชื่อม็อดอื่นที่ลงไว้ร่วมกัน และอาการที่เกิดขึ้นตอนเข้าเกม",
        example=(
            "ตัวอย่างที่ดี: ลงม็อด Ink and Iron ผ่าน Mod Manager และเปิดแพตช์ใช้ร่วมแล้ว "
            "แต่พอเปิดหน้ากระเป๋าเก็บของยังมีบางคำขึ้นเป็นสี่เหลี่ยม"
        ),
        questions=(
            Question(
                key="mod_method",
                label="ลงม็อดอื่นเพิ่มเติมด้วยวิธีไหน?",
                choices=(
                    "วางไฟล์ลงโฟลเดอร์ mods เอง",
                    "ใช้โปรแกรมช่วยจัดการม็อด (Mod Manager / Vortex)",
                    "ใช้ Steam Workshop",
                    "ไม่แน่ใจ",
                ),
            ),
            Question(
                key="mod_symptom",
                label="อาการที่เกิดขึ้นเมื่อใช้ร่วมกันคืออะไร?",
                choices=(
                    "เมนูหรือหน้าต่างของม็อดอื่นไม่เป็นภาษาไทย / ขึ้นสี่เหลี่ยม",
                    "เปิดเกมไม่ได้ ขึ้นหน้าต่างแจ้งเตือนก่อนเข้าเกม",
                    "ภาษาไทยหายหรือกลับมาเป็นภาษาอังกฤษ",
                    "อาการอื่น (อธิบายเพิ่มด้านล่าง)",
                ),
            ),
        ),
    ),
    Category(
        id="other",
        label="ปัญหาอื่น ๆ",
        note_prompt="อธิบายรายละเอียดว่ากำลังทำอะไรอยู่ เกิดอะไรขึ้น และอยากให้ช่วยเรื่องอะไร",
        example="ตัวอย่างที่ดี: เล่าขั้นตอนที่ทำ อาการที่เกิดขึ้นจริง และผลที่คาดหวังไว้ให้ชัดเจน",
        questions=(
            Question(
                key="scope",
                label="เรื่องนี้เกิดขึ้นที่ไหน?",
                choices=(
                    "เกิดขึ้นในตัวโปรแกรมติดตั้งภาษาไทย",
                    "เกิดขึ้นตอนเปิดหรือเล่นเกม",
                    "ข้อเสนอแนะ หรือเรื่องอื่น ๆ",
                ),
            ),
        ),
    ),
)

CATEGORIES_BY_ID: dict[str, Category] = {c.id: c for c in CATEGORIES}

# Polite particles, common filler words, and subject words that add no diagnostic detail on their own.
# Ordered longest-first so compound words match before their substrings.
_FILLER_WORDS = sorted((
    "ช่วยดูให้หน่อย", "ช่วยแก้ให้หน่อย", "ช่วยแก้หน่อย", "ช่วยเช็คให้หน่อย", "ช่วยเช็กให้หน่อย",
    "ช่วยดูหน่อย", "ช่วยหน่อย", "ช่วยด้วย", "ช่วยที", "ช่วยแก้ที",
    "ทำยังไงดี", "ทำยังไง", "ทำไงดี", "แก้ยังไงดี", "แก้ยังไง", "ต้องทำยังไง", "ต้องแก้ยังไง",
    "ภาษาไทย", "ซับไทย", "แปลไทย", "ตัวเกม", "โปรแกรม", "แอดมิน", "ผู้พัฒนา",
    "นะครับ", "นะคะ", "นะคับ", "นะค้าบ", "อะครับ", "อ่ะครับ", "ครับผม",
    "ครับ", "ค้าบ", "คับ", "ค่ะ", "คะ", "จ้า", "จ๊ะ", "หน่อย", "ด้วย", "เลย",
    "ของผม", "ของหนู", "ของเรา", "พี่", "แอด", "มัน", "เกม", "ม็อด", "mod", "ซับ", "เมนู",
    "ไทย", "นะ", "อะ", "อ่ะ", "งง", "มาก", "มากเลย", "จริงๆ", "จริง ๆ", "อ่า", "เอ่อ",
    "please", "help", "me", "the", "game", "thai", "fix",
), key=len, reverse=True)

# Generic vague complaints that do not explain what actually happened.
_VAGUE_PHRASES = sorted((
    "ลงแล้วใช้ไม่ได้", "ลงแล้วใช้งานไม่ได้", "ลงแล้วไม่ขึ้น", "ลงแล้วไม่ได้", "ลงแล้วไม่ติด",
    "ลงแล้วไม่เปลี่ยน", "ลงแล้วไม่เป็น", "ลงแล้วเด้ง", "ลงแล้วค้าง", "ลงแล้วเข้าไม่ได้",
    "ติดตั้งแล้วใช้ไม่ได้", "ติดตั้งแล้วไม่ขึ้น", "ติดตั้งแล้วไม่ได้", "ติดตั้งแล้วไม่เปลี่ยน",
    "ใช้งานไม่ได้", "ใช้ไม่ได้", "ใช้ไม่ใด้", "ใช่ไม่ได้", "ติดตั้งไม่ได้", "ลงไม่ได้",
    "เข้าเกมไม่ได้", "เข้าไม่ได้", "เปิดไม่ได้", "เล่นไม่ได้", "โหลดไม่ได้",
    "ไม่ขึ้น", "ไม่เป็น", "ไม่ติด", "ไม่เปลี่ยน", "ไม่ทำงาน", "ไม่แปล", "ไม่ได้",
    "ยังเหมือนเดิม", "เหมือนเดิม", "ไม่หาย", "แก้ไม่ได้",
    "มีปัญหา", "เจอปัญหา", "เป็นปัญหา", "พัง", "เสีย", "เพี้ยน", "บัค", "บั๊ก", "เด้ง", "ค้าง",
    "not working", "doesn't work", "doesnt work", "cant play", "can't play", "no thai",
    "broken", "error", "bug", "crash", "crashes", "help", "fix",
), key=len, reverse=True)

_RE_MEANINGFUL = re.compile(r"[0-9A-Za-z\u0E00-\u0E7F]")
_RE_REPEAT_RUN = re.compile(r"(.)\1{2,}")


def get_category(category_id: str) -> Category | None:
    return CATEGORIES_BY_ID.get(category_id)


def _collapse_repeats(text: str) -> str:
    """Collapse runs of 3+ identical characters down to 2 so 'กกกกกกกก...' does not fake length."""
    return _RE_REPEAT_RUN.sub(r"\1\1", text)


def _meaningful_chars(text: str) -> str:
    return "".join(_RE_MEANINGFUL.findall(_collapse_repeats(text)))


def _strip_phrases(text: str, phrases: Iterable[str]) -> str:
    out = text
    for phrase in phrases:
        out = out.replace(phrase, " ")
    return re.sub(r"\s+", " ", out).strip()


def is_vague_note(note: str) -> bool:
    """True when the note only contains generic complaints like 'ใช้ไม่ได้' or 'ไม่ขึ้นภาษาไทย'."""
    norm = re.sub(r"\s+", " ", _collapse_repeats(note).lower()).strip()
    if not norm:
        return True
    no_fillers = _strip_phrases(norm, _FILLER_WORDS)
    no_vague = _strip_phrases(no_fillers, _VAGUE_PHRASES)
    concrete = _meaningful_chars(no_vague)
    return len(concrete) < MIN_CONCRETE_CHARS


def validate_report_input(
    category_id: str,
    answers: dict[str, str],
    note: str,
) -> ValidationResult:
    """Strictly validate category, follow-up answers, and note clarity using plain Thai feedback."""
    cat = get_category(category_id)
    if cat is None:
        return ValidationResult(
            ok=False,
            field="category",
            message="กรุณาเลือกหัวข้ออาการที่พบก่อน",
            hint="เลือกหัวข้อที่ตรงกับอาการของคุณมากที่สุด เพื่อให้ระบบช่วยถามรายละเอียดได้ตรงจุด",
        )

    for q in cat.questions:
        ans = (answers.get(q.key) or "").strip()
        if not ans:
            return ValidationResult(
                ok=False,
                field=f"question:{q.key}",
                message=f"กรุณาตอบคำถามเพิ่มเติม: {q.label}",
                hint="เลือกตัวเลือกที่ใกล้เคียงกับอาการที่เจอมากที่สุด",
            )

    cleaned = note.strip()
    if not cleaned:
        return ValidationResult(
            ok=False,
            field="note",
            message="กรุณาอธิบายอาการเพิ่มเติมก่อนส่งรายงาน",
            hint=cat.example,
        )

    meaningful = _meaningful_chars(cleaned)
    if len(meaningful) < MIN_NOTE_CHARS:
        missing = MIN_NOTE_CHARS - len(meaningful)
        return ValidationResult(
            ok=False,
            field="note",
            message=f"รายละเอียดยังสั้นเกินไป (พิมพ์เพิ่มอีกอย่างน้อย {missing} ตัวอักษร)",
            hint=f"บอกเพิ่มว่ากดตรงไหน เจออะไรบนหน้าจอ หรือขึ้นข้อความอะไร — {cat.example}",
        )

    if len(set(meaningful.lower())) < MIN_UNIQUE_CHARS:
        return ValidationResult(
            ok=False,
            field="note",
            message="ข้อความดูเหมือนเป็นการพิมพ์ตัวอักษรซ้ำ ๆ กรุณาอธิบายอาการที่พบจริง",
            hint=cat.example,
        )

    if is_vague_note(cleaned):
        return ValidationResult(
            ok=False,
            field="note",
            message="คำอธิบายยังกว้างเกินไป (เช่น \"ใช้ไม่ได้\" หรือ \"ไม่ขึ้นภาษาไทย\") ทำให้ทีมงานหาสาเหตุไม่ถูก",
            hint=f"ช่วยระบุเพิ่มให้ชัดเจน เช่น กดปุ่มไหน ขึ้นข้อความอะไร หรือเป็นตรงหน้าจอไหน — {cat.example}",
        )

    return ValidationResult(ok=True)


def _read_game_text_language(game_path: Path | None) -> str | None:
    """Return RequestedTextLanguage from dx12user.settings / user.settings if found (e.g. 'EN', 'TR')."""
    for mods_path in settings_paths(game_path):
        folder = mods_path.parent
        for name in USER_SETTINGS_FILES:
            path = folder / name
            try:
                raw = path.read_bytes()
            except OSError:
                continue
            text = raw.decode("utf-16") if raw.startswith((b"\xff\xfe", b"\xfe\xff")) else raw.decode("utf-8-sig", errors="replace")
            in_loc = False
            for line in text.splitlines():
                s = line.strip()
                if s.startswith("[") and s.endswith("]"):
                    in_loc = s[1:-1].strip().lower() == "localization"
                    continue
                if in_loc and "=" in s:
                    k, v = s.split("=", 1)
                    if k.strip().lower() == "requestedtextlanguage" and v.strip():
                        return v.strip().upper()
    return None


def diagnose_quick_fixes(game_path: str, current_slot: str | None = None) -> list[QuickFixHint]:
    """Detect common fixable problems on the user's machine and return plain-Thai hints."""
    hints: list[QuickFixHint] = []
    game = identify(game_path) if game_path else None

    if game is None or game.edition == EDITION_UNKNOWN or not game.supported:
        hints.append(QuickFixHint(
            code="game_folder",
            title="ยังไม่ได้เลือกโฟลเดอร์เกมที่รองรับ",
            body="กลับไปหน้าหลักแล้วกดปุ่ม \"เลือก...\" เพื่อชี้ไปที่โฟลเดอร์หลักของเกม The Witcher 3 รุ่น Remastered (เวอร์ชัน 4.x)",
        ))
    else:
        st = install_status(game)
        if not st.installed:
            hints.append(QuickFixHint(
                code="not_installed",
                title="ยังไม่ได้ติดตั้งภาษาไทยในโฟลเดอร์เกมนี้",
                body="โปรแกรมยังไม่พบไฟล์ภาษาไทยในโฟลเดอร์เกมนี้ ลองกลับไปกดปุ่ม \"ติดตั้ง / อัปเดต\" ที่หน้าหลักก่อนนะครับ",
            ))
        else:
            slot = (st.options or {}).get("slot") or current_slot or SLOT_TR
            if slot == SLOT_TR:
                lang = _read_game_text_language(game.path)
                if lang and lang != "TR":
                    hints.append(QuickFixHint(
                        code="game_language",
                        title="ในเกมยังไม่ได้ตั้งภาษาข้อความเป็น \"ไทย\"",
                        body="ตรวจพบว่าตัวเกมยังตั้งเป็นภาษาอื่นอยู่ ลองเปิดเกมแล้วไปที่ ตั้งค่า (Options) > ภาษา (Language) > เปลี่ยนภาษาข้อความเป็น \"ไทย\"",
                    ))
            if st.game_updated or st.modified:
                hints.append(QuickFixHint(
                    code="reinstall_needed",
                    title="ตัวเกมเพิ่งอัปเดตหรือไฟล์มีการเปลี่ยนแปลง",
                    body="ลองกลับไปกดปุ่ม \"ติดตั้ง / อัปเดต\" ใหม่อีกครั้ง เพื่อให้ภาษาไทยตรงกับตัวเกมเวอร์ชันล่าสุด",
                ))

        has_old_thai = bool(legacy_mods(game) or foreign_thai_mods(game) or renamed_our_mods(game))
        has_other_override = False
        if game.mods_dir.is_dir():
            for mod in game.mods_dir.iterdir():
                if not mod.is_dir() or mod.name in OUR_MODS + PATCH_MODS:
                    continue
                if any(mod.rglob("tr.w3strings")) or any(mod.rglob("en.w3strings")):
                    has_other_override = True
                    break
        if has_old_thai or has_other_override:
            hints.append(QuickFixHint(
                code="conflicting_mods",
                title="พบม็อดภาษาไทยตัวเก่าหรือม็อดอื่นที่ทับข้อความภาษาไทยอยู่",
                body="ลองกดปุ่ม \"ติดตั้ง / อัปเดต\" ใหม่อีกครั้ง (โปรแกรมจะช่วยย้ายม็อดภาษาไทยเก่าออกให้) หรือลองปิดม็อดอื่นที่เกี่ยวกับภาษา/ข้อความดูก่อน",
            ))

        if any(c.state != OK for c in st.compat):
            hints.append(QuickFixHint(
                code="compat_patch",
                title="พบม็อดปรับหน้าตาเกมที่ยังไม่ได้ติดตั้งแพตช์ใช้ร่วม (หรือแพตช์เก่ากว่าตัวม็อด)",
                body="ลองไปที่แท็บ \"แพตช์ใช้ร่วม\" ในหน้าหลัก เปิดสวิตช์ของม็อดที่ใช้อยู่ แล้วกด \"ติดตั้ง / อัปเดต\" ใหม่",
            ))

    if WINDOWS and "onedrive" in str(documents_dir()).lower():
        hints.append(QuickFixHint(
            code="onedrive",
            title="โฟลเดอร์เอกสาร (Documents) เชื่อมอยู่กับ OneDrive",
            body="OneDrive อาจทำให้เกมอ่านค่าภาษาไม่ได้หรือเซฟมีปัญหา แนะนำให้ลองหยุดซิงก์ OneDrive กับโฟลเดอร์เอกสารดูก่อน",
        ))

    return hints


def _safe_filename(name: str, default_ext: str = "") -> str:
    """Sanitize to a safe basename with no local paths or Windows username."""
    base = os.path.basename(name or "").strip()
    try:
        user = getpass.getuser()
    except Exception:
        user = ""
    if len(user) >= 3:
        base = re.sub(re.escape(user), "user", base, flags=re.IGNORECASE)
    stem, ext = os.path.splitext(base)
    stem = re.sub(r"[^\w\-. \u0E00-\u0E7F]+", "_", stem).strip(" ._") or "file"
    ext = (ext or default_ext).lower()
    stem = stem[:64]
    return f"{stem}{ext}"


def _encode_image(img: Image.Image) -> tuple[bytes, str, str]:
    """Resize if oversized and encode as WebP (or JPEG fallback). Returns (bytes, ext, content_type)."""
    img = ImageOps.exif_transpose(img)
    w, h = img.size
    if max(w, h) > MAX_IMAGE_DIM:
        scale = MAX_IMAGE_DIM / max(w, h)
        img = img.resize((max(1, round(w * scale)), max(1, round(h * scale))), Image.LANCZOS)
    buf = io.BytesIO()
    if features.check("webp"):
        out_img = img if img.mode in ("RGB", "RGBA") else img.convert("RGB")
        out_img.save(buf, format="WEBP", quality=82, method=4)
        return buf.getvalue(), ".webp", "image/webp"
    img.convert("RGB").save(buf, format="JPEG", quality=85, optimize=True)
    return buf.getvalue(), ".jpg", "image/jpeg"


def _check_attachment_limits(new_size: int, existing: Iterable[Attachment]) -> None:
    items = list(existing)
    if len(items) >= MAX_ATTACHMENTS:
        raise ValueError(f"แนบไฟล์ได้สูงสุด {MAX_ATTACHMENTS} ไฟล์เท่านั้น (ลบไฟล์เดิมออกก่อนถ้าต้องการเปลี่ยน)")
    total = sum(a.size for a in items) + new_size
    if total > MAX_ATTACHMENTS_TOTAL_BYTES:
        mb = MAX_ATTACHMENTS_TOTAL_BYTES // (1024 * 1024)
        raise ValueError(f"ขนาดไฟล์แนบรวมเกิน {mb} MB กรุณาลดจำนวนหรือเลือกไฟล์ที่เล็กลง")


def prepare_attachment(path: str | Path, existing: Iterable[Attachment] = ()) -> Attachment:
    """Validate, optionally compress images, and build an Attachment from a local file."""
    p = Path(path)
    if not p.is_file():
        raise ValueError("ไม่พบไฟล์ที่เลือก")
    ext = p.suffix.lower()
    if ext not in ALLOWED_EXTS:
        raise ValueError(
            "ไม่รองรับไฟล์ชนิดนี้ — แนบได้เฉพาะรูปภาพ (.png .jpg .webp .bmp) "
            "หรือไฟล์ข้อความ/ตั้งค่า/ซิป (.txt .log .settings .json .zip)"
        )

    existing_list = list(existing)
    if len(existing_list) >= MAX_ATTACHMENTS:
        raise ValueError(f"แนบไฟล์ได้สูงสุด {MAX_ATTACHMENTS} ไฟล์เท่านั้น (ลบไฟล์เดิมออกก่อนถ้าต้องการเปลี่ยน)")

    raw = p.read_bytes()
    if not raw:
        raise ValueError("ไฟล์ที่เลือกไม่มีข้อมูล (ขนาด 0 ไบต์)")

    if ext in IMAGE_EXTS:
        try:
            with Image.open(io.BytesIO(raw)) as opened:
                opened.load()
                needs_opt = ext == ".bmp" or max(opened.size) > MAX_IMAGE_DIM or len(raw) > COMPRESS_THRESHOLD
                if needs_opt:
                    data, out_ext, mime = _encode_image(opened)
                    if ext != ".bmp" and max(opened.size) <= MAX_IMAGE_DIM and len(raw) <= len(data):
                        data, out_ext, mime = raw, ext, MIME_BY_EXT[ext]
                else:
                    data, out_ext, mime = raw, ext, MIME_BY_EXT[ext]
        except (UnidentifiedImageError, OSError) as exc:
            raise ValueError(f"ไม่สามารถอ่านไฟล์รูปภาพนี้ได้: {p.name}") from exc
        _check_attachment_limits(len(data), existing_list)
        stem = os.path.splitext(_safe_filename(p.name))[0]
        return Attachment(name=f"{stem}{out_ext}", content_type=mime, data=data, is_image=True)

    _check_attachment_limits(len(raw), existing_list)
    return Attachment(
        name=_safe_filename(p.name, ext),
        content_type=MIME_BY_EXT[ext],
        data=raw,
        is_image=False,
    )


def prepare_clipboard_image(image: Image.Image, existing: Iterable[Attachment] = (), index: int = 1) -> Attachment:
    """Convert a PIL image grabbed from the clipboard into an optimized Attachment."""
    existing_list = list(existing)
    if len(existing_list) >= MAX_ATTACHMENTS:
        raise ValueError(f"แนบไฟล์ได้สูงสุด {MAX_ATTACHMENTS} ไฟล์เท่านั้น (ลบไฟล์เดิมออกก่อนถ้าต้องการเปลี่ยน)")
    data, out_ext, mime = _encode_image(image)
    _check_attachment_limits(len(data), existing_list)
    return Attachment(
        name=f"screenshot_{index}{out_ext}",
        content_type=mime,
        data=data,
        is_image=True,
    )


def format_size(size_bytes: int) -> str:
    if size_bytes < 1024:
        return f"{size_bytes} B"
    if size_bytes < 1024 * 1024:
        return f"{size_bytes / 1024:.0f} KB"
    return f"{size_bytes / (1024 * 1024):.2f} MB"
