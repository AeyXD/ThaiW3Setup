"""Guided problem report dialog with auto quick-checks, anti-vague validation, and file/image attachments."""
from __future__ import annotations

import io
import json
import logging
import queue
import threading
import tkinter as tk
import urllib.error
from tkinter import filedialog, messagebox, ttk
from typing import Callable

from PIL import Image, ImageGrab, ImageTk

from core.osutil import MACOS
from core.report import collect_details, compose_report, format_contact, report_url, send_report
from core.report_guide import (
    CATEGORIES,
    MAX_ATTACHMENTS,
    MAX_ATTACHMENTS_TOTAL_BYTES,
    Attachment,
    Category,
    QuickFixHint,
    diagnose_quick_fixes,
    format_size,
    get_category,
    prepare_attachment,
    prepare_clipboard_image,
    validate_report_input,
)
from gui.theme import BIG_BUTTON, P, mono, ui
from gui.widgets import ttk_image

log = logging.getLogger(__name__)

T_TITLE = "แจ้งปัญหาการใช้งาน"
T_INTRO = (
    "ช่วยบอกอาการที่เจอให้ชัดเจน เพื่อให้ทีมงานหาสาเหตุและช่วยแก้ได้ตรงจุด\n"
    "ไม่ต้องล็อกอิน โปรแกรมจะเก็บข้อมูลตัวเกมและซ่อนชื่อผู้ใช้ในเครื่องให้โดยอัตโนมัติ"
)
T_QUICK_TITLE = "ลองเช็กตรงนี้ก่อนส่ง (โปรแกรมตรวจพบจุดที่อาจเป็นสาเหตุ)"
T_QUICK_FOOTER = "ถ้าลองเช็กแล้วยังไม่หาย สามารถกรอกรายละเอียดด้านล่างแล้วกดส่งรายงานได้เลยครับ"
T_CAPTURED_ERROR = "ข้อความผิดพลาดที่โปรแกรมเก็บไว้ให้แล้ว"
T_SEC_CATEGORY = "1. เจอปัญหาเรื่องไหน? (จำเป็น)"
T_SEC_QUESTIONS = "2. ตอบคำถามสั้น ๆ เพื่อช่วยระบุสาเหตุ (จำเป็น)"
T_SEC_NOTE = "3. อธิบายอาการเพิ่มเติมให้ชัดเจน (จำเป็น)"
T_SEC_FILES = "4. แนบรูปภาพหน้าจอหรือไฟล์ (ไม่บังคับ แต่ช่วยให้แก้ได้เร็วขึ้น)"
T_SEC_CONTACT = "5. ต้องการให้ทีมงานติดต่อกลับไหม? (ไม่บังคับ)"

T_PICK_CATEGORY = "— กรุณาเลือกหัวข้ออาการที่พบ —"
T_PICK_ANSWER = "— กรุณาเลือกคำตอบ —"
T_NOTE_DEFAULT_PROMPT = "บอกสั้น ๆ ว่ากำลังทำอะไรอยู่ เกิดอะไรขึ้น และหน้าจอขึ้นข้อความว่าอะไร"
T_NOTE_READY = "✔ รายละเอียดครบถ้วนและชัดเจน พร้อมส่งรายงานแล้ว"
T_ADD_FILE = "+ เพิ่มรูปภาพ / ไฟล์..."
T_PASTE_IMAGE = "วางรูปที่แคปไว้ (Ctrl+V)" if not MACOS else "วางรูปที่แคปไว้ (Cmd+V)"
T_FILE_HINT = (
    f"แคปหน้าจอแล้วกด {'Cmd+V' if MACOS else 'Ctrl+V'} วางในหน้านี้ได้เลย "
    f"(รองรับรูปภาพ และไฟล์ .txt .log .settings .json .zip สูงสุด {MAX_ATTACHMENTS} ไฟล์ "
    f"รวมไม่เกิน {MAX_ATTACHMENTS_TOTAL_BYTES // (1024 * 1024)} MB)"
)
T_NO_CLIPBOARD_IMAGE = (
    "ไม่พบรูปภาพในคลิปบอร์ด\n"
    "ลองกดแคปหน้าจอ (เช่น Win + Shift + S หรือ Print Screen) แล้วกดปุ่มนี้อีกครั้งครับ"
)

T_CONTACT_WANT = "ต้องการให้ทีมงานติดต่อกลับเมื่อตรวจดูปัญหาแล้ว"
T_CONTACT_KIND = "ช่องทาง"
T_CONTACT_HINT = "ใส่ชื่อผู้ใช้ ลิงก์โปรไฟล์ หรืออีเมล (ใช้สำหรับติดต่อเรื่องรายงานนี้เท่านั้น)"
T_CONTACT_MISSING = "ยังไม่ได้ใส่ช่องทางติดต่อ\nต้องการส่งรายงานโดยไม่ต้องติดต่อกลับหรือไม่?"
T_CONTACT_REPLY = "ทีมงานจะติดต่อกลับทาง"
CONTACT_KINDS = ("Facebook", "Discord", "LINE", "Email", "อื่น ๆ")
CONTACT_OTHER = "other"

T_SHOW_PREVIEW = "▸ ดูข้อมูลที่โปรแกรมจะส่งให้โดยอัตโนมัติ"
T_HIDE_PREVIEW = "▾ ซ่อนข้อมูลที่โปรแกรมจะส่งให้โดยอัตโนมัติ"
T_SEND = "ส่งรายงาน"
T_COPY = "คัดลอกข้อความ"
T_CLOSE = "ปิด"
T_COLLECTING = "กำลังตรวจข้อมูลตัวเกม..."
T_SENDING = "กำลังส่งรายงาน..."
T_SENT = "ส่งรายงานแล้ว รหัสรายงาน:"
T_SENT_HINT = "คัดลอกรหัสรายงานไว้ให้แล้ว สามารถแจ้งรหัสนี้ตอนสอบถามในกลุ่มได้เลย"
T_FAILED = "ส่งรายงานไม่สำเร็จ:"
T_FAILED_HINT = "คัดลอกข้อความรายงานไว้ให้แล้ว สามารถวางส่งในกลุ่มแทนได้"
T_COPIED = "คัดลอกข้อความรายงานแล้ว"
T_OFFLINE = "ยังไม่เปิดระบบส่งรายงานอัตโนมัติ กด \"คัดลอกข้อความ\" แล้ววางส่งในกลุ่มแทนได้"

T_ERROR_REPORT_BTN = "แจ้งปัญหานี้"
T_ERROR_REPORT_HINT = "ถ้าลองแล้วยังติดปัญหา กดปุ่ม \"แจ้งปัญหานี้\" เพื่อให้โปรแกรมส่งรายละเอียดให้ทีมงานช่วยดูได้เลย"

DIALOG_W = 690
TEXT_W = 610
THUMB_SIZE = 36
REFRESH_MS = 250
POLL_MS = 100


def _friendly_upload_error(exc: Exception, has_attachments: bool = False) -> str:
    """Translate network/server errors into plain everyday Thai without technical jargon."""
    if isinstance(exc, urllib.error.HTTPError):
        body = ""
        try:
            raw = exc.read().decode("utf-8", errors="ignore")
            parsed = json.loads(raw)
            body = str(parsed.get("error") or "")
        except Exception:
            pass
        low = body.lower()
        log.warning("report server rejected (%s): %s", exc.code, body or "(no body)")
        if exc.code == 429:
            return "ส่งรายงานถี่เกินไป กรุณารอประมาณ 1 นาทีแล้วลองกดส่งใหม่อีกครั้ง"
        if exc.code == 413 or "too large" in low or "exceed 10 mb" in low:
            return "ขนาดรายงานหรือไฟล์แนบใหญ่เกินกำหนด กรุณาลบไฟล์แนบบางไฟล์ออกแล้วลองส่งใหม่"
        if exc.code == 400:
            if "not a thaiw3setup report" in low and has_attachments:
                return (
                    "ระบบรับรายงานยังไม่เปิดรับไฟล์แนบในขณะนี้\n"
                    "ลองกดลบไฟล์แนบออกแล้วส่งเฉพาะข้อความ หรือวางข้อความพร้อมรูปส่งในกลุ่มแทนได้"
                )
            if "unsupported attachment" in low:
                return "มีไฟล์แนบชนิดที่ระบบไม่รองรับ กรุณาแนบเฉพาะรูปภาพ หรือไฟล์ .txt .log .settings .json .zip"
            if "too many attachments" in low:
                return f"จำนวนไฟล์แนบเกินกำหนด (สูงสุด {MAX_ATTACHMENTS} ไฟล์) กรุณาลบออกบางไฟล์แล้วลองใหม่"
            if "empty attachment" in low:
                return "มีไฟล์แนบที่ไม่มีข้อมูล (ไฟล์ว่าง) กรุณาลบไฟล์นั้นออกแล้วลองใหม่"
            return "ไม่สามารถส่งข้อมูลชุดนี้ได้ กรุณาลองกดส่งใหม่อีกครั้ง หรือลองลบไฟล์แนบแล้วส่งเฉพาะข้อความ"
        if 500 <= exc.code < 600:
            return "ระบบรับรายงานขัดข้องชั่วคราว กรุณาลองส่งใหม่อีกครั้งในภายหลัง"
        return "ระบบรับรายงานไม่สามารถรับข้อมูลได้ในขณะนี้ กรุณาลองใหม่อีกครั้งในภายหลัง"
    if isinstance(exc, (urllib.error.URLError, TimeoutError)):
        return "เชื่อมต่ออินเทอร์เน็ตไม่ได้ หรือระบบไม่ตอบสนอง กรุณาเช็กการเชื่อมต่อแล้วลองใหม่"
    return "เกิดข้อผิดพลาดระหว่างส่งรายงาน กรุณาลองใหม่อีกครั้ง"


class ErrorReportDialog(tk.Toplevel):
    """Error message popup with a one-click 'แจ้งปัญหานี้' shortcut to open ReportDialog."""

    def __init__(self, parent, title: str, message: str, on_report: Callable[[], None]):
        super().__init__(parent)
        self.title(title)
        self.transient(parent)
        self.resizable(False, False)
        self._on_report = on_report

        root = ttk.Frame(self, padding=16)
        root.pack(fill="both", expand=True)

        ttk.Label(root, text=message, wraplength=520, justify="left").pack(anchor="w")
        ttk.Label(
            root,
            text=T_ERROR_REPORT_HINT,
            wraplength=520,
            justify="left",
            foreground=P.hint,
            font=ui(9),
        ).pack(anchor="w", pady=(10, 0))

        bottom = ttk.Frame(root)
        bottom.pack(fill="x", pady=(14, 0))
        btn_report = ttk.Button(
            bottom,
            text=T_ERROR_REPORT_BTN,
            image=ttk_image(self, "bug_report", 18, P.on_accent),
            compound="left",
            style=BIG_BUTTON,
            command=self._report,
        )
        btn_report.pack(side="left")
        btn_ok = ttk.Button(bottom, text="ตกลง", command=self.destroy)
        btn_ok.pack(side="right")

        self.bind("<Escape>", lambda _e: self.destroy())
        self.protocol("WM_DELETE_WINDOW", self.destroy)
        self.update_idletasks()
        x = parent.winfo_rootx() + (parent.winfo_width() - self.winfo_reqwidth()) // 2
        y = parent.winfo_rooty() + (parent.winfo_height() - self.winfo_reqheight()) // 3
        self.geometry(f"+{max(0, x)}+{max(0, y)}")
        btn_ok.focus_set()
        self.grab_set()

    def _report(self):
        self.destroy()
        self._on_report()


def show_error_with_report(parent, title: str, message: str, on_report: Callable[[], None]) -> None:
    """Display an error popup offering a direct 'แจ้งปัญหานี้' button."""
    dialog = ErrorReportDialog(parent, title, message, on_report)
    parent.wait_window(dialog)


class ReportDialog(tk.Toplevel):
    def __init__(
        self,
        parent,
        game_path: str,
        current_options: object = None,
        initial_category: str | None = None,
        captured_error: str | None = None,
    ):
        super().__init__(parent)
        self.title(T_TITLE)
        self.transient(parent)
        self.minsize(640, 480)

        self.game_path = game_path
        self.current_options = current_options
        self.captured_error = (captured_error or "").strip()
        self.events: queue.Queue = queue.Queue()
        self.details: str | None = None
        self.text = ""
        self.attachments: list[Attachment] = []
        self._thumbs: list[ImageTk.PhotoImage] = []
        self._clip_counter = 0
        self._refresh_job = None
        self._q_vars: dict[str, tk.StringVar] = {}
        self._q_combos: dict[str, ttk.Combobox] = {}

        style = ttk.Style(self)
        style.configure("ReportSec.TLabelframe.Label", font=ui(10, "bold"), foreground=P.accent)
        style.configure("Hint.TLabel", font=ui(9), foreground=P.hint)
        style.configure("ValidOk.TLabel", font=ui(9, "bold"), foreground=P.ok)
        style.configure("ValidBad.TLabel", font=ui(9, "bold"), foreground=P.warn)

        outer = ttk.Frame(self)
        outer.pack(fill="both", expand=True)
        outer.columnconfigure(0, weight=1)
        outer.rowconfigure(0, weight=1)

        # Scrollable form body
        scroll_wrap = ttk.Frame(outer)
        scroll_wrap.grid(row=0, column=0, sticky="nsew")
        scroll_wrap.columnconfigure(0, weight=1)
        scroll_wrap.rowconfigure(0, weight=1)

        self.canvas = tk.Canvas(scroll_wrap, background=P.surface, highlightthickness=0, borderwidth=0)
        self.canvas.grid(row=0, column=0, sticky="nsew")
        self.vscroll = ttk.Scrollbar(scroll_wrap, orient="vertical", command=self.canvas.yview)
        self.vscroll.grid(row=0, column=1, sticky="ns")
        self.canvas.configure(yscrollcommand=self.vscroll.set)

        self.body = ttk.Frame(self.canvas, padding=(14, 12))
        self.body.columnconfigure(0, weight=1)
        self._body_window = self.canvas.create_window((0, 0), window=self.body, anchor="nw")
        self.body.bind("<Configure>", self._on_body_configure)
        self.canvas.bind("<Configure>", self._on_canvas_configure)
        self._bind_mousewheel()

        self._build_body()

        # Pinned footer bar
        ttk.Separator(outer, orient="horizontal").grid(row=1, column=0, sticky="ew")
        bottom = ttk.Frame(outer, padding=(14, 10))
        bottom.grid(row=2, column=0, sticky="ew")
        self.status = tk.StringVar(value="" if report_url() else T_OFFLINE)
        ttk.Label(bottom, textvariable=self.status, wraplength=320, justify="left").pack(side="left")
        ttk.Button(bottom, text=T_CLOSE, command=self.destroy).pack(side="right")
        self.btn_copy = ttk.Button(bottom, text=T_COPY, command=self.copy)
        self.btn_copy.pack(side="right", padx=(0, 6))
        self.btn_send = ttk.Button(bottom, text=T_SEND, style=BIG_BUTTON, command=self.send)
        self.btn_send.pack(side="right", padx=(0, 6))
        self.btn_send.state(["disabled"])
        self.btn_copy.state(["disabled"])

        if initial_category and get_category(initial_category):
            self._select_category(initial_category, prefill_error=bool(self.captured_error))
        else:
            self._update_validation_ui()

        self.update_contact()
        self._refresh_attachments_ui()

        self.bind("<Escape>", lambda _e: self.destroy())
        paste_seq = "<Command-v>" if MACOS else "<Control-v>"
        self.bind_all(paste_seq, self._on_paste_shortcut, add="+")
        self.bind("<Destroy>", self._on_destroy, add="+")

        self.update_idletasks()
        max_h = max(540, min(760, self.winfo_screenheight() - 100))
        self.geometry(f"{DIALOG_W}x{max_h}")
        x = parent.winfo_rootx() + max(0, (parent.winfo_width() - DIALOG_W) // 2)
        y = max(20, parent.winfo_rooty() + max(0, (parent.winfo_height() - max_h) // 3))
        self.geometry(f"+{x}+{y}")

        self.grab_set()
        self.collect()
        self.after(POLL_MS, self._poll)

    # ---------- layout ----------
    def _build_body(self):
        row = 0
        ttk.Label(self.body, text=T_INTRO, wraplength=TEXT_W, justify="left").grid(
            row=row, column=0, sticky="w"
        )
        row += 1

        # Quick-fix auto-check card (hidden until hints are detected)
        self.quick_wrap = tk.Frame(
            self.body,
            background=P.banner_bg,
            highlightthickness=1,
            highlightbackground=P.warn,
            padx=12,
            pady=10,
        )
        self.quick_wrap.columnconfigure(0, weight=1)
        self._quick_row = row
        row += 1

        # Captured error box (only when opened via "แจ้งปัญหานี้")
        if self.captured_error:
            err_frame = ttk.LabelFrame(self.body, text=T_CAPTURED_ERROR, style="ReportSec.TLabelframe", padding=8)
            err_frame.grid(row=row, column=0, sticky="ew", pady=(10, 0))
            err_frame.columnconfigure(0, weight=1)
            err_box = tk.Text(err_frame, height=3, wrap="word", font=mono(9))
            err_box.insert("1.0", self.captured_error)
            err_box.configure(state="disabled")
            err_box.grid(row=0, column=0, sticky="ew")
            row += 1

        # Section 1: Problem category
        sec_cat = ttk.LabelFrame(self.body, text=T_SEC_CATEGORY, style="ReportSec.TLabelframe", padding=10)
        sec_cat.grid(row=row, column=0, sticky="ew", pady=(10, 0))
        sec_cat.columnconfigure(0, weight=1)
        self._cat_label_to_id = {c.label: c.id for c in CATEGORIES}
        self.v_category = tk.StringVar(value=T_PICK_CATEGORY)
        self.cb_category = ttk.Combobox(
            sec_cat,
            textvariable=self.v_category,
            values=[T_PICK_CATEGORY] + [c.label for c in CATEGORIES],
            state="readonly",
        )
        self.cb_category.grid(row=0, column=0, sticky="ew")
        self.cb_category.bind("<<ComboboxSelected>>", lambda _e: self._on_category_changed())
        row += 1

        # Section 2: Dynamic follow-up questions
        self.sec_questions = ttk.LabelFrame(
            self.body, text=T_SEC_QUESTIONS, style="ReportSec.TLabelframe", padding=10
        )
        self.sec_questions.columnconfigure(0, weight=1)
        self._questions_row = row
        row += 1

        # Section 3: Detailed description + live anti-vague guidance
        sec_note = ttk.LabelFrame(self.body, text=T_SEC_NOTE, style="ReportSec.TLabelframe", padding=10)
        sec_note.grid(row=row, column=0, sticky="ew", pady=(10, 0))
        sec_note.columnconfigure(0, weight=1)
        self.lbl_note_prompt = ttk.Label(sec_note, text=T_NOTE_DEFAULT_PROMPT, wraplength=TEXT_W, justify="left")
        self.lbl_note_prompt.grid(row=0, column=0, sticky="w")
        self.note = tk.Text(sec_note, height=4, wrap="word", font=ui(10))
        self.note.grid(row=1, column=0, sticky="ew", pady=(6, 0))
        self.note.bind("<KeyRelease>", lambda _e: self._on_note_changed())
        self.lbl_note_example = ttk.Label(sec_note, text="", style="Hint.TLabel", wraplength=TEXT_W, justify="left")
        self.lbl_note_example.grid(row=2, column=0, sticky="w", pady=(6, 0))
        self.lbl_validation = ttk.Label(sec_note, text="", wraplength=TEXT_W, justify="left")
        self.lbl_validation.grid(row=3, column=0, sticky="w", pady=(6, 0))
        row += 1

        # Section 4: Attachments
        sec_files = ttk.LabelFrame(self.body, text=T_SEC_FILES, style="ReportSec.TLabelframe", padding=10)
        sec_files.grid(row=row, column=0, sticky="ew", pady=(10, 0))
        sec_files.columnconfigure(0, weight=1)
        btn_row = ttk.Frame(sec_files)
        btn_row.grid(row=0, column=0, sticky="ew")
        ttk.Button(btn_row, text=T_ADD_FILE, command=self.add_files).pack(side="left")
        ttk.Button(btn_row, text=T_PASTE_IMAGE, command=self.paste_clipboard_image).pack(side="left", padx=(6, 0))
        self.lbl_files_quota = ttk.Label(btn_row, text="", style="Hint.TLabel")
        self.lbl_files_quota.pack(side="right")
        ttk.Label(sec_files, text=T_FILE_HINT, style="Hint.TLabel", wraplength=TEXT_W, justify="left").grid(
            row=1, column=0, sticky="w", pady=(6, 0)
        )
        self.files_list = ttk.Frame(sec_files)
        self.files_list.grid(row=2, column=0, sticky="ew", pady=(6, 0))
        self.files_list.columnconfigure(1, weight=1)
        row += 1

        # Section 5: Optional contact
        sec_contact = ttk.LabelFrame(self.body, text=T_SEC_CONTACT, style="ReportSec.TLabelframe", padding=10)
        sec_contact.grid(row=row, column=0, sticky="ew", pady=(10, 0))
        sec_contact.columnconfigure(2, weight=1)
        self.v_want = tk.BooleanVar(value=False)
        self.v_kind = tk.StringVar(value=CONTACT_KINDS[0])
        self.v_contact = tk.StringVar()
        ttk.Checkbutton(sec_contact, text=T_CONTACT_WANT, variable=self.v_want, command=self.update_contact).grid(
            row=0, column=0, columnspan=3, sticky="w"
        )
        ttk.Label(sec_contact, text=T_CONTACT_KIND).grid(row=1, column=0, sticky="w", pady=(6, 0))
        self.cb_kind = ttk.Combobox(sec_contact, textvariable=self.v_kind, values=CONTACT_KINDS, width=10)
        self.cb_kind.grid(row=1, column=1, sticky="w", padx=(6, 6), pady=(6, 0))
        self.cb_kind.bind("<<ComboboxSelected>>", lambda _e: self.schedule_refresh())
        self.ent_contact = ttk.Entry(sec_contact, textvariable=self.v_contact, font=ui(10))
        self.ent_contact.grid(row=1, column=2, sticky="ew", pady=(6, 0))
        self.ent_contact.bind("<KeyRelease>", lambda _e: self.schedule_refresh())
        ttk.Label(sec_contact, text=T_CONTACT_HINT, style="Hint.TLabel").grid(
            row=2, column=0, columnspan=3, sticky="w", pady=(4, 0)
        )
        row += 1

        # Collapsible technical preview
        self.btn_preview = ttk.Button(self.body, text=T_SHOW_PREVIEW, command=self.toggle_preview)
        self.btn_preview.grid(row=row, column=0, sticky="w", pady=(10, 0))
        row += 1
        self._preview_row = row
        self.preview_frame = ttk.Frame(self.body)
        self.preview_frame.columnconfigure(0, weight=1)
        self.preview_frame.rowconfigure(0, weight=1)
        self.preview = tk.Text(self.preview_frame, height=14, wrap="none", font=mono(9))
        self.preview.grid(row=0, column=0, sticky="nsew")
        ys = ttk.Scrollbar(self.preview_frame, orient="vertical", command=self.preview.yview)
        ys.grid(row=0, column=1, sticky="ns")
        xs = ttk.Scrollbar(self.preview_frame, orient="horizontal", command=self.preview.xview)
        xs.grid(row=1, column=0, sticky="ew")
        self.preview.configure(yscrollcommand=ys.set, xscrollcommand=xs.set)

    # ---------- scrolling ----------
    def _on_body_configure(self, _event=None):
        self.canvas.configure(scrollregion=self.canvas.bbox("all"))

    def _on_canvas_configure(self, event):
        self.canvas.itemconfigure(self._body_window, width=event.width)

    def _bind_mousewheel(self):
        self._mw_id = self.bind_all("<MouseWheel>", self._on_mousewheel, add="+")
        self._b4_id = self.bind_all("<Button-4>", self._on_mousewheel_linux, add="+")
        self._b5_id = self.bind_all("<Button-5>", self._on_mousewheel_linux, add="+")

    def _on_destroy(self, event):
        if event.widget is not self:
            return
        for seq in ("<MouseWheel>", "<Button-4>", "<Button-5>", "<Command-v>" if MACOS else "<Control-v>"):
            try:
                self.unbind_all(seq)
            except tk.TclError:
                pass

    def _mouse_in_self(self, widget) -> bool:
        try:
            return widget is not None and widget.winfo_toplevel() is self
        except tk.TclError:
            return False

    def _on_mousewheel(self, event):
        if not self._mouse_in_self(event.widget):
            return
        if isinstance(event.widget, (tk.Text, ttk.Combobox)):
            return
        delta = -event.delta if MACOS else int(-event.delta / 120)
        if delta:
            self.canvas.yview_scroll(delta, "units")

    def _on_mousewheel_linux(self, event):
        if not self._mouse_in_self(event.widget) or isinstance(event.widget, (tk.Text, ttk.Combobox)):
            return
        self.canvas.yview_scroll(-1 if event.num == 4 else 1, "units")

    # ---------- quick-fix auto check ----------
    def _render_quick_fixes(self, hints: list[QuickFixHint]):
        for child in self.quick_wrap.winfo_children():
            child.destroy()
        if not hints:
            self.quick_wrap.grid_remove()
            return
        tk.Label(
            self.quick_wrap,
            text=T_QUICK_TITLE,
            background=P.banner_bg,
            foreground=P.banner_fg,
            font=ui(10, "bold"),
            anchor="w",
            justify="left",
            wraplength=TEXT_W,
        ).grid(row=0, column=0, sticky="w")
        for idx, hint in enumerate(hints, start=1):
            tk.Label(
                self.quick_wrap,
                text=f"• {hint.title}",
                background=P.banner_bg,
                foreground=P.banner_fg,
                font=ui(10, "bold"),
                anchor="w",
                justify="left",
                wraplength=TEXT_W,
            ).grid(row=idx * 2 - 1, column=0, sticky="w", pady=(6, 0))
            tk.Label(
                self.quick_wrap,
                text=f"   {hint.body}",
                background=P.banner_bg,
                foreground=P.banner_fg,
                font=ui(9),
                anchor="w",
                justify="left",
                wraplength=TEXT_W,
            ).grid(row=idx * 2, column=0, sticky="w", pady=(1, 0))
        tk.Label(
            self.quick_wrap,
            text=T_QUICK_FOOTER,
            background=P.banner_bg,
            foreground=P.banner_fg,
            font=ui(9, "italic"),
            anchor="w",
            justify="left",
            wraplength=TEXT_W,
        ).grid(row=len(hints) * 2 + 1, column=0, sticky="w", pady=(8, 0))
        self.quick_wrap.grid(row=self._quick_row, column=0, sticky="ew", pady=(10, 0))

    # ---------- category & guided questions ----------
    def selected_category_id(self) -> str:
        return self._cat_label_to_id.get(self.v_category.get(), "")

    def _select_category(self, category_id: str, prefill_error: bool = False):
        cat = get_category(category_id)
        if cat is None:
            return
        self.v_category.set(cat.label)
        self._build_questions(cat, prefill_first=prefill_error)
        self._update_category_texts(cat)
        self._update_validation_ui()
        self.schedule_refresh()

    def _on_category_changed(self):
        cat = get_category(self.selected_category_id())
        self._build_questions(cat, prefill_first=False)
        self._update_category_texts(cat)
        self._update_validation_ui()
        self.schedule_refresh()

    def _update_category_texts(self, cat: Category | None):
        if cat is None:
            self.lbl_note_prompt.configure(text=T_NOTE_DEFAULT_PROMPT)
            self.lbl_note_example.configure(text="")
        else:
            self.lbl_note_prompt.configure(text=cat.note_prompt)
            self.lbl_note_example.configure(text=cat.example)

    def _build_questions(self, cat: Category | None, prefill_first: bool = False):
        for child in self.sec_questions.winfo_children():
            child.destroy()
        self._q_vars.clear()
        self._q_combos.clear()
        if cat is None or not cat.questions:
            self.sec_questions.grid_remove()
            return
        self.sec_questions.grid(row=self._questions_row, column=0, sticky="ew", pady=(10, 0))
        for idx, q in enumerate(cat.questions):
            ttk.Label(self.sec_questions, text=q.label, wraplength=TEXT_W, justify="left").grid(
                row=idx * 2, column=0, sticky="w", pady=(0 if idx == 0 else 8, 2)
            )
            default_val = q.choices[0] if (prefill_first and idx == 0 and q.choices) else T_PICK_ANSWER
            var = tk.StringVar(value=default_val)
            cb = ttk.Combobox(
                self.sec_questions,
                textvariable=var,
                values=[T_PICK_ANSWER] + list(q.choices),
                state="readonly",
            )
            cb.grid(row=idx * 2 + 1, column=0, sticky="ew")
            cb.bind("<<ComboboxSelected>>", lambda _e: self._on_question_changed())
            self._q_vars[q.key] = var
            self._q_combos[q.key] = cb

    def _on_question_changed(self):
        self._update_validation_ui()
        self.schedule_refresh()

    def _on_note_changed(self):
        self._update_validation_ui()
        self.schedule_refresh()

    def current_answers(self) -> dict[str, str]:
        out: dict[str, str] = {}
        for key, var in self._q_vars.items():
            val = var.get().strip()
            if val and val != T_PICK_ANSWER:
                out[key] = val
        return out

    def _update_validation_ui(self):
        res = validate_report_input(
            self.selected_category_id(),
            self.current_answers(),
            self.note.get("1.0", "end"),
        )
        if res.ok:
            self.lbl_validation.configure(text=T_NOTE_READY, style="ValidOk.TLabel")
        elif res.field == "note" and self.note.get("1.0", "end").strip():
            self.lbl_validation.configure(text=f"⚠ {res.message}", style="ValidBad.TLabel")
        else:
            self.lbl_validation.configure(text=f"• {res.message}", style="Hint.TLabel")

    # ---------- attachments ----------
    def add_files(self):
        paths = filedialog.askopenfilenames(
            parent=self,
            title="เลือกรูปภาพหรือไฟล์ที่ต้องการแนบ",
            filetypes=[
                ("รูปภาพและไฟล์ที่รองรับ", "*.png *.jpg *.jpeg *.webp *.bmp *.txt *.log *.settings *.json *.zip"),
                ("รูปภาพหน้าจอ", "*.png *.jpg *.jpeg *.webp *.bmp"),
                ("ไฟล์ข้อความ / ตั้งค่า / ซิป", "*.txt *.log *.settings *.json *.zip"),
            ],
        )
        if not paths:
            return
        errors: list[str] = []
        for path in paths:
            try:
                att = prepare_attachment(path, self.attachments)
                self.attachments.append(att)
            except ValueError as exc:
                errors.append(str(exc))
                if len(self.attachments) >= MAX_ATTACHMENTS:
                    break
        self._refresh_attachments_ui()
        self.schedule_refresh()
        if errors:
            messagebox.showwarning(T_TITLE, "\n".join(dict.fromkeys(errors)), parent=self)

    def _on_paste_shortcut(self, event):
        if not self._mouse_in_self(event.widget):
            return None
        try:
            clip = ImageGrab.grabclipboard()
        except Exception:
            return None
        if isinstance(clip, Image.Image):
            self._attach_clipboard_image(clip)
            return "break"
        return None

    def paste_clipboard_image(self):
        try:
            clip = ImageGrab.grabclipboard()
        except Exception as exc:
            log.warning("grabclipboard failed: %s", exc)
            messagebox.showwarning(T_TITLE, T_NO_CLIPBOARD_IMAGE, parent=self)
            return
        if isinstance(clip, Image.Image):
            self._attach_clipboard_image(clip)
            return
        if isinstance(clip, list) and clip:
            added = 0
            errors: list[str] = []
            for p in clip:
                try:
                    self.attachments.append(prepare_attachment(p, self.attachments))
                    added += 1
                except ValueError as exc:
                    errors.append(str(exc))
            if added:
                self._refresh_attachments_ui()
                self.schedule_refresh()
            if errors:
                messagebox.showwarning(T_TITLE, "\n".join(dict.fromkeys(errors)), parent=self)
            if added or errors:
                return
        messagebox.showinfo(T_TITLE, T_NO_CLIPBOARD_IMAGE, parent=self)

    def _attach_clipboard_image(self, image: Image.Image):
        self._clip_counter += 1
        try:
            att = prepare_clipboard_image(image, self.attachments, index=self._clip_counter)
        except ValueError as exc:
            messagebox.showwarning(T_TITLE, str(exc), parent=self)
            return
        self.attachments.append(att)
        self._refresh_attachments_ui()
        self.schedule_refresh()

    def _remove_attachment(self, idx: int):
        if 0 <= idx < len(self.attachments):
            self.attachments.pop(idx)
            self._refresh_attachments_ui()
            self.schedule_refresh()

    def _make_thumb(self, att: Attachment) -> ImageTk.PhotoImage | None:
        if not att.is_image:
            return None
        try:
            with Image.open(io.BytesIO(att.data)) as img:
                img.thumbnail((THUMB_SIZE, THUMB_SIZE), Image.LANCZOS)
                return ImageTk.PhotoImage(img.convert("RGB"), master=self)
        except OSError:
            return None

    def _refresh_attachments_ui(self):
        for child in self.files_list.winfo_children():
            child.destroy()
        self._thumbs.clear()
        total = sum(a.size for a in self.attachments)
        mb_cap = MAX_ATTACHMENTS_TOTAL_BYTES // (1024 * 1024)
        self.lbl_files_quota.configure(
            text=f"{len(self.attachments)}/{MAX_ATTACHMENTS} ไฟล์ · {format_size(total)} / {mb_cap} MB"
        )
        if not self.attachments:
            self.files_list.grid_remove()
            return
        self.files_list.grid(row=2, column=0, sticky="ew", pady=(8, 0))
        for idx, att in enumerate(self.attachments):
            thumb = self._make_thumb(att)
            if thumb is not None:
                self._thumbs.append(thumb)
                ttk.Label(self.files_list, image=thumb).grid(row=idx, column=0, sticky="w", padx=(0, 8), pady=2)
            else:
                ttk.Label(self.files_list, text="📄", font=ui(14)).grid(
                    row=idx, column=0, sticky="w", padx=(4, 8), pady=2
                )
            ttk.Label(self.files_list, text=f"{att.name}  ({format_size(att.size)})", wraplength=440, justify="left").grid(
                row=idx, column=1, sticky="w", pady=2
            )
            ttk.Button(self.files_list, text="ลบ", width=5, command=lambda i=idx: self._remove_attachment(i)).grid(
                row=idx, column=2, sticky="e", padx=(8, 0), pady=2
            )

    # ---------- background collection & preview ----------
    def collect(self):
        self.status.set(T_COLLECTING)
        game_path = self.game_path
        current_options = self.current_options
        current_slot = getattr(current_options, "slot", None)

        def work():
            try:
                hints = diagnose_quick_fixes(game_path, current_slot=current_slot)
                details = collect_details(game_path, current_options=current_options, quick_fixes=hints)
                self.events.put(("details", (details, hints)))
            except Exception as exc:  # a broken game folder must not block sending the report
                log.exception("collecting report details failed")
                self.events.put(("details_error", str(exc)))

        threading.Thread(target=work, daemon=True).start()

    def schedule_refresh(self):
        if self._refresh_job:
            self.after_cancel(self._refresh_job)
        self._refresh_job = self.after(REFRESH_MS, self.refresh)

    def contact(self) -> str:
        if not self.v_want.get():
            return ""
        kind = self.v_kind.get()
        return format_contact(CONTACT_OTHER if kind == CONTACT_KINDS[-1] else kind, self.v_contact.get())

    def update_contact(self):
        want = self.v_want.get()
        self.cb_kind.configure(state="readonly" if want else "disabled")
        self.ent_contact.configure(state="normal" if want else "disabled")
        if want:
            self.ent_contact.focus_set()
        self.schedule_refresh()

    def toggle_preview(self):
        if self.preview_frame.winfo_ismapped():
            self.preview_frame.grid_remove()
            self.btn_preview.configure(text=T_SHOW_PREVIEW)
        else:
            self.preview_frame.grid(row=self._preview_row, column=0, sticky="nsew", pady=(6, 0))
            self.btn_preview.configure(text=T_HIDE_PREVIEW)
            self.show_preview()

    def refresh(self):
        self._refresh_job = None
        if self.details is None:
            return
        self.text = compose_report(
            self.details,
            note=self.note.get("1.0", "end"),
            contact=self.contact(),
            category_id=self.selected_category_id(),
            answers=self.current_answers(),
            captured_error=self.captured_error,
            attachments=self.attachments,
        )
        if self.preview_frame.winfo_ismapped():
            self.show_preview()

    def show_preview(self):
        top = self.preview.yview()[0]
        self.preview.configure(state="normal")
        self.preview.delete("1.0", "end")
        self.preview.insert("1.0", self.text or T_COLLECTING)
        self.preview.configure(state="disabled")
        self.preview.yview_moveto(top)

    def on_details(self, details: str, hints: list[QuickFixHint]):
        self.details = details
        self._render_quick_fixes(hints)
        self.status.set("" if report_url() else T_OFFLINE)
        self.btn_copy.state(["!disabled"])
        if report_url():
            self.btn_send.state(["!disabled"])
        self.refresh()

    # ---------- actions ----------
    def _clip(self, value: str):
        self.clipboard_clear()
        self.clipboard_append(value)

    def copy(self):
        self.refresh()
        self._clip(self.text)
        self.status.set(T_COPIED)

    def _focus_invalid_field(self, field: str):
        if field == "category":
            self.canvas.yview_moveto(0)
            self.cb_category.focus_set()
        elif field.startswith("question:"):
            key = field.split(":", 1)[1]
            combo = self._q_combos.get(key)
            if combo:
                combo.focus_set()
        elif field == "note":
            self.note.focus_set()

    def send(self):
        self.refresh()
        res = validate_report_input(
            self.selected_category_id(),
            self.current_answers(),
            self.note.get("1.0", "end"),
        )
        self._update_validation_ui()
        if not res.ok:
            self._focus_invalid_field(res.field)
            detail = f"{res.message}\n\n{res.hint}" if res.hint else res.message
            messagebox.showwarning(T_TITLE, detail, parent=self)
            return

        if self.v_want.get() and not self.contact():
            if not messagebox.askyesno(T_TITLE, T_CONTACT_MISSING, parent=self):
                self.ent_contact.focus_set()
                return

        self.sent_contact = self.contact()
        self.btn_send.state(["disabled"])
        self.status.set(T_SENDING)
        text = self.text
        attachments = tuple(self.attachments)

        def work():
            try:
                self.events.put(("ok", send_report(text, attachments=attachments)))
            except Exception as exc:  # network errors come in many types
                log.warning("report upload failed: %s", exc)
                self.events.put(("error", _friendly_upload_error(exc, has_attachments=bool(attachments))))

        threading.Thread(target=work, daemon=True).start()

    def _poll(self):
        try:
            if not self.winfo_exists():
                return
        except tk.TclError:
            return
        try:
            while True:
                self._handle(*self.events.get_nowait())
        except queue.Empty:
            pass
        self.after(POLL_MS, self._poll)

    def _handle(self, kind: str, value):
        if kind == "details":
            details, hints = value
            self.on_details(details, hints)
            return
        if kind == "details_error":
            self.on_details(f"(collecting game details failed: {value})", [])
            return
        self.btn_send.state(["!disabled"])
        if kind == "ok":
            self._clip(value)
            self.status.set(f"{T_SENT} {value}")
            reply = f"\n{T_CONTACT_REPLY} {self.sent_contact}" if self.sent_contact else ""
            messagebox.showinfo(T_TITLE, f"{T_SENT} {value}\n{T_SENT_HINT}{reply}", parent=self)
        else:
            self._clip(self.text)
            self.status.set("")
            messagebox.showerror(T_TITLE, f"{T_FAILED} {value}\n{T_FAILED_HINT}", parent=self)
