import { useEffect, useRef, useState } from "react";
import {
  AlertTriangle,
  ArrowLeft,
  ChevronRight,
  Download,
  FileCode2,
  FileWarning,
  Languages,
  MessageSquare,
  Paperclip,
  Puzzle,
  Send,
  Trash2,
  Type,
} from "lucide-react";
import { Banner, Button, Dialog, Input, Select } from "../design/primitives";
import {
  collectReportDetails,
  diagnoseQuickFixes,
  getReportCategories,
  pickFile,
  prepareReportAttachment,
  submitReport,
  validateReport,
} from "../lib/ipc";
import type {
  AttachmentDto,
  InstallOptions,
  QuickFixHint,
  ReportCategory,
  ValidationResult,
} from "../lib/types";

interface Props {
  open: boolean;
  onClose: () => void;
  gamePath: string;
  options: InstallOptions | null;
  capturedError?: string;
}

const MIN_NOTE_CHARS = 20;

function categoryIcon(id: string) {
  switch (id) {
    case "install":
      return Download;
    case "no_thai":
      return Languages;
    case "font_sub":
      return Type;
    case "crash":
      return AlertTriangle;
    case "translation":
      return FileWarning;
    case "other_mod":
      return Puzzle;
    default:
      return MessageSquare;
  }
}

export function ReportDialog({ open, onClose, gamePath, options, capturedError = "" }: Props) {
  const [categories, setCategories] = useState<ReportCategory[]>([]);
  const [hints, setHints] = useState<QuickFixHint[]>([]);
  const [details, setDetails] = useState<string>("");

  const [categoryId, setCategoryId] = useState("");
  const [answers, setAnswers] = useState<Record<string, string>>({});
  const [note, setNote] = useState("");
  const [contactKind, setContactKind] = useState("Discord");
  const [contactValue, setContactValue] = useState("");
  const [attachments, setAttachments] = useState<AttachmentDto[]>([]);
  const [validation, setValidation] = useState<ValidationResult | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [submitError, setSubmitError] = useState("");
  const [sentId, setSentId] = useState<string | null>(null);
  const [stepDir, setStepDir] = useState<"forward" | "back">("forward");

  const shouldResetOnOpenRef = useRef(false);
  const step2Ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) {
      if (sentId) {
        shouldResetOnOpenRef.current = true;
      }
      return;
    }

    if (shouldResetOnOpenRef.current) {
      shouldResetOnOpenRef.current = false;
      setCategoryId("");
      setAnswers({});
      setNote("");
      setContactKind("Discord");
      setContactValue("");
      setAttachments([]);
    }

    setSentId(null);
    setSubmitError("");
    setValidation(null);

    getReportCategories()
      .then((cats) => {
        setCategories(cats);
        if (capturedError) {
          setCategoryId((cur) => {
            if (cur) return cur;
            return cats.some((c) => c.id === "install") ? "install" : cur;
          });
        }
      })
      .catch(() => {});

    diagnoseQuickFixes(gamePath, options?.slot).then(setHints).catch(() => {});
    collectReportDetails(gamePath, options ?? undefined).then(setDetails).catch(() => {});
  }, [open, gamePath, options, capturedError]); // eslint-disable-line react-hooks/exhaustive-deps

  const currentCat = categories.find((c) => c.id === categoryId) ?? null;
  const isXboxHint = hints.some((h) => h.code === "xbox_unsupported");
  const isXboxAnswer = Object.values(answers).some((v) => v.toLowerCase().includes("xbox"));
  const isXboxBlockedCategory = currentCat
    ? ["no_thai", "install", "crash"].includes(currentCat.id)
    : false;
  const xboxBlocked = isXboxAnswer || (isXboxHint && isXboxBlockedCategory);
  const noteTrimmedLen = note.trim().length;
  const hasDraft = Boolean(
    noteTrimmedLen > 0 || attachments.length > 0 || Object.keys(answers).length > 0,
  );

  const selectCategory = (id: string) => {
    setStepDir("forward");
    if (id !== categoryId) {
      setCategoryId(id);
      setAnswers({});
      setValidation(null);
      setSubmitError("");
    }
  };

  const handleBackToStep1 = () => {
    setStepDir("back");
    setCategoryId("");
    setValidation(null);
    setSubmitError("");
  };

  const handleAttach = async () => {
    setSubmitError("");
    const path = await pickFile("เลือกไฟล์ภาพหน้าจอหรือไฟล์บันทึก", [
      "png",
      "jpg",
      "jpeg",
      "webp",
      "bmp",
      "txt",
      "log",
      "settings",
      "json",
      "zip",
    ]);
    if (!path) return;
    try {
      const dto = await prepareReportAttachment(
        path,
        attachments.map((a) => a.path),
      );
      setAttachments((prev) => [...prev, dto]);
    } catch (err) {
      setSubmitError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSubmit = async () => {
    if (xboxBlocked) return;
    setSubmitError("");
    const check = await validateReport(categoryId, answers, note);
    setValidation(check);
    if (!check.ok) {
      requestAnimationFrame(() => {
        if (check.field === "question") {
          step2Ref.current
            ?.querySelector<HTMLElement>('[data-question-error="true"]')
            ?.scrollIntoView({ behavior: "smooth", block: "center" });
        } else if (check.field === "note") {
          document
            .getElementById("report-note-input")
            ?.scrollIntoView({ behavior: "smooth", block: "center" });
        }
      });
      return;
    }

    setSubmitting(true);
    try {
      const reportId = await submitReport({
        gamePath,
        categoryId,
        answers,
        note,
        contactKind,
        contactValue,
        capturedError,
        attachmentPaths: attachments.map((a) => a.path),
        opts: options ?? undefined,
      });
      setSentId(reportId);
    } catch (err) {
      setSubmitError(err instanceof Error ? err.message : String(err));
    } finally {
      setSubmitting(false);
    }
  };

  const subtitle = sentId
    ? "บันทึกข้อมูลและส่งรายงานให้ทีมงานเรียบร้อยแล้ว"
    : currentCat
    ? "ขั้นตอนที่ 2 จาก 2 · ตอบคำถามสั้น ๆ และอธิบายอาการที่พบ"
    : "ขั้นตอนที่ 1 จาก 2 · เลือกอาการที่ใกล้เคียงกับที่พบมากที่สุด";

  const CurrentIcon = currentCat ? categoryIcon(currentCat.id) : null;

  return (
    <Dialog
      open={open}
      onClose={onClose}
      maxWidth="min(660px, calc(100vw - 32px))"
      dismissOnBackdrop={!hasDraft || Boolean(sentId)}
      title="แจ้งปัญหาการใช้งาน"
      subtitle={subtitle}
      footer={
        sentId ? (
          <Button variant="primary" onClick={onClose}>
            ปิดหน้าต่าง
          </Button>
        ) : !currentCat ? (
          <Button variant="secondary" onClick={onClose}>
            ยกเลิก
          </Button>
        ) : (
          <>
            <Button variant="secondary" onClick={handleBackToStep1} disabled={submitting}>
              <ArrowLeft className="h-4 w-4" strokeWidth={1.5} />
              ย้อนกลับ
            </Button>
            <Button
              variant="primary"
              disabled={submitting || xboxBlocked}
              onClick={() => void handleSubmit()}
            >
              <Send className="h-4 w-4" strokeWidth={1.5} />
              {submitting ? "กำลังส่งรายงาน..." : "ส่งรายงานปัญหา"}
            </Button>
          </>
        )
      }
    >
      {sentId ? (
        <div className="tw-step-forward">
          <Banner tone="ok" title="ส่งรายงานสำเร็จแล้ว">
            รหัสอ้างอิงรายงานของคุณคือ <strong className="font-mono text-[var(--ink-primary)]">{sentId}</strong> — ขอบคุณที่ช่วยแจ้งปัญหาครับ
          </Banner>
        </div>
      ) : !currentCat ? (
        /* Step 1: Category Picker */
        <div className={`space-y-4 ${stepDir === "back" ? "tw-step-back" : ""}`}>
          {hints.length > 0 && (
            <div className="space-y-2">
              <div className="text-helper font-medium text-[var(--status-warn)]">
                ตรวจสอบเบื้องต้น (อาจแก้ไขได้ทันที)
              </div>
              {hints.map((h) => (
                <Banner
                  key={h.code}
                  tone={h.code === "xbox_unsupported" ? "bad" : "warn"}
                  title={h.title}
                >
                  {h.body}
                </Banner>
              ))}
            </div>
          )}

          {capturedError && (
            <Banner tone="bad" title="ข้อผิดพลาดล่าสุดที่พบ">
              <code className="font-mono text-xs">{capturedError}</code>
            </Banner>
          )}

          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
            {categories.map((c) => {
              const Icon = categoryIcon(c.id);
              return (
                <button
                  key={c.id}
                  type="button"
                  onClick={() => selectCategory(c.id)}
                  className="group flex items-center justify-between gap-3 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-elevated)] p-3.5 text-left transition-colors duration-[var(--motion-fast)] hover:border-[var(--accent-primary)]/60 hover:bg-[var(--surface-hover)] [box-shadow:var(--highlight-top)] cursor-pointer"
                >
                  <span className="flex items-center gap-3 min-w-0">
                    <Icon
                      className="h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-colors group-hover:text-[var(--accent-primary)]"
                      strokeWidth={1.5}
                    />
                    <span className="text-helper font-medium leading-snug text-[var(--ink-primary)]">
                      {c.label}
                    </span>
                  </span>
                  <ChevronRight
                    className="h-4 w-4 shrink-0 text-[var(--ink-muted)]"
                    strokeWidth={1.5}
                  />
                </button>
              );
            })}
          </div>
        </div>
      ) : (
        /* Step 2: Guided Questions, Details, Attachments & Optional Disclosures */
        <div ref={step2Ref} className="tw-step-forward space-y-4">
          <div className="flex items-center justify-between gap-3 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] px-3.5 py-2.5">
            <div className="flex items-center gap-2.5 min-w-0">
              {CurrentIcon && (
                <CurrentIcon className="h-4 w-4 shrink-0 text-[var(--accent-primary)]" strokeWidth={1.5} />
              )}
              <span className="truncate text-helper font-medium text-[var(--ink-primary)]">
                {currentCat.label}
              </span>
            </div>
            <Button size="sm" variant="ghost" onClick={handleBackToStep1}>
              เปลี่ยนหัวข้อ
            </Button>
          </div>

          {xboxBlocked && (
            <Banner tone="bad" title="เกมเวอร์ชัน Xbox PC / Microsoft Store ไม่รองรับการลงม็อดจากภายนอก">
              ตัวเกมจากแอป Xbox / Microsoft Store (Xbox Play Anywhere) ไม่โหลดม็อดจากโฟลเดอร์{" "}
              <code className="font-mono">mods</code> และรองรับเฉพาะม็อดผ่านเมนู Mods ในเกม (mod.io)
              เท่านั้น จึงไม่สามารถใช้งานตัวติดตั้งนี้และไม่ต้องส่งรายงานปัญหานี้ครับ แนะนำให้ใช้ตัวเกมจาก{" "}
              <strong>Steam, GOG หรือ Epic Games</strong> แทน
            </Banner>
          )}

          {capturedError && (
            <Banner tone="bad" title="ข้อผิดพลาดล่าสุดที่พบ">
              <code className="font-mono text-xs">{capturedError}</code>
            </Banner>
          )}

          {currentCat.questions.length > 0 && (
            <div className="space-y-3.5 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] p-3.5">
              {currentCat.questions.map((q) => {
                const unansweredError =
                  validation?.field === "question" && !(answers[q.key] || "").trim();
                return (
                  <div
                    key={q.key}
                    data-question-error={unansweredError ? "true" : undefined}
                    className={
                      unansweredError
                        ? "rounded-[var(--radius-control)] border border-[var(--status-bad)]/60 bg-[var(--status-bad)]/5 p-2.5"
                        : ""
                    }
                  >
                    <div className="mb-2 flex items-center justify-between gap-2 text-helper font-medium text-[var(--ink-primary)]">
                      <span>
                        {q.label} <span className="text-[var(--accent-primary)]">*</span>
                      </span>
                      {unansweredError && (
                        <span className="text-xs font-normal text-[var(--status-bad)]">
                          กรุณาเลือกคำตอบ
                        </span>
                      )}
                    </div>
                    <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                      {q.choices.map((ch) => {
                        const checked = answers[q.key] === ch;
                        return (
                          <label
                            key={ch}
                            className={`flex items-center gap-2 rounded-[var(--radius-tag)] border px-3 py-2 text-helper transition-colors cursor-pointer ${
                              checked
                                ? "border-[var(--accent-primary)] bg-[var(--accent-tint)] text-[var(--ink-primary)]"
                                : "border-[var(--border-subtle)] bg-[var(--surface-panel)] text-[var(--ink-secondary)] hover:border-[var(--border-strong)]"
                            }`}
                          >
                            <input
                              type="radio"
                              name={`q_${q.key}`}
                              checked={checked}
                              onChange={() => {
                                setAnswers((prev) => ({ ...prev, [q.key]: ch }));
                                if (validation?.field === "question") setValidation(null);
                              }}
                              className="accent-[var(--accent-primary)]"
                            />
                            <span className="leading-snug">{ch}</span>
                          </label>
                        );
                      })}
                    </div>
                  </div>
                );
              })}
            </div>
          )}

          {/* Description + Live Character Counter */}
          <div>
            <div className="mb-1.5 flex items-baseline justify-between gap-3">
              <label
                htmlFor="report-note-input"
                className="text-helper font-medium text-[var(--ink-secondary)]"
              >
                {currentCat.note_prompt}{" "}
                <span className="text-[var(--accent-primary)]">*</span>
              </label>
              <span
                className={`shrink-0 font-mono text-xs tabular-nums ${
                  noteTrimmedLen >= MIN_NOTE_CHARS
                    ? "text-[var(--status-ok)]"
                    : "text-[var(--ink-muted)]"
                }`}
              >
                {noteTrimmedLen} / {MIN_NOTE_CHARS} ตัวอักษร
              </span>
            </div>
            <textarea
              id="report-note-input"
              rows={4}
              value={note}
              onChange={(e) => {
                setNote(e.target.value);
                if (validation?.field === "note") setValidation(null);
              }}
              placeholder={currentCat.example}
              className={`w-full resize-y rounded-[var(--radius-control)] border bg-[var(--surface-elevated)] p-3 text-sm text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] transition-colors ${
                validation?.field === "note"
                  ? "border-[var(--status-bad)]"
                  : "border-[var(--border-subtle)] hover:border-[var(--border-strong)]"
              }`}
            />
            {validation && !validation.ok && (
              <p className="mt-1.5 mb-0 text-xs text-[var(--status-bad)]">
                {validation.message}
                {validation.hint ? ` — ${validation.hint}` : ""}
              </p>
            )}
          </div>

          {/* Attachments Bar */}
          <div className="space-y-2 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-elevated)]/60 p-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <Button
                size="sm"
                variant="secondary"
                disabled={attachments.length >= 5}
                onClick={() => void handleAttach()}
              >
                <Paperclip className="h-4 w-4" strokeWidth={1.5} />
                แนบรูปหน้าจอ / ไฟล์ ({attachments.length}/5)
              </Button>
              <span className="text-xs text-[var(--ink-muted)]">
                แนะนำให้แนบรูปตอนเกิดอาการ (PNG, JPG, LOG · สูงสุด 10 MB)
              </span>
            </div>

            {attachments.length > 0 && (
              <div className="flex flex-wrap gap-2 pt-1">
                {attachments.map((att) => (
                  <div
                    key={att.path}
                    className="flex items-center gap-2 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-panel)] px-2.5 py-1.5 text-xs"
                  >
                    {att.previewDataUrl && (
                      <img
                        src={att.previewDataUrl}
                        alt={att.name}
                        className="h-7 w-7 rounded object-cover"
                      />
                    )}
                    <span className="max-w-[160px] truncate text-[var(--ink-primary)]">
                      {att.name}
                    </span>
                    <span className="text-xs text-[var(--ink-muted)]">{att.sizeText}</span>
                    <button
                      type="button"
                      aria-label={`ลบไฟล์ ${att.name}`}
                      onClick={() =>
                        setAttachments((prev) => prev.filter((x) => x.path !== att.path))
                      }
                      className="text-[var(--ink-muted)] hover:text-[var(--status-bad)] cursor-pointer"
                    >
                      <Trash2 className="h-4 w-4" strokeWidth={1.5} />
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Collapsible Optional Contact & Privacy System Details */}
          <div className="space-y-2">
            <details className="tw-details rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-panel)]">
              <summary className="flex items-center justify-between gap-2 px-3.5 py-2.5 text-helper font-medium text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]">
                <span className="inline-flex items-center gap-2">
                  <ChevronRight className="tw-details-chevron h-4 w-4 text-[var(--ink-muted)]" strokeWidth={1.5} />
                  ช่องทางติดต่อกลับ (ไม่บังคับ)
                </span>
                {contactValue.trim() && (
                  <span className="truncate font-mono text-xs font-normal text-[var(--ink-muted)]">
                    {contactKind}: {contactValue.trim()}
                  </span>
                )}
              </summary>
              <div className="grid grid-cols-1 gap-3 border-t border-[var(--border-subtle)] p-3.5 sm:grid-cols-12">
                <div className="sm:col-span-4">
                  <Select
                    label="ช่องทาง"
                    value={contactKind}
                    onChange={(e) => setContactKind(e.target.value)}
                  >
                    <option value="Discord">Discord</option>
                    <option value="Email">อีเมล</option>
                    <option value="Facebook">Facebook</option>
                    <option value="อื่น ๆ">อื่น ๆ</option>
                  </Select>
                </div>
                <div className="sm:col-span-8">
                  <Input
                    label="ชื่อผู้ใช้หรืออีเมล"
                    placeholder="เช่น @username หรือ email@example.com"
                    value={contactValue}
                    onChange={(e) => setContactValue(e.target.value)}
                  />
                </div>
              </div>
            </details>

            <details className="tw-details rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-panel)]">
              <summary className="flex items-center justify-between gap-2 px-3.5 py-2.5 text-helper font-medium text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]">
                <span className="inline-flex items-center gap-2">
                  <ChevronRight className="tw-details-chevron h-4 w-4 text-[var(--ink-muted)]" strokeWidth={1.5} />
                  <FileCode2 className="h-4 w-4 text-[var(--ink-muted)]" strokeWidth={1.5} />
                  ดูข้อมูลระบบที่จะส่ง
                </span>
                <span className="text-xs font-normal text-[var(--ink-muted)]">
                  ตัดชื่อผู้ใช้ Windows ออกให้อัตโนมัติ
                </span>
              </summary>
              <div className="border-t border-[var(--border-subtle)] p-3.5">
                <pre className="m-0 max-h-44 overflow-auto rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] p-3 font-mono text-xs text-[var(--ink-secondary)] whitespace-pre-wrap">
                  {details || "กำลังรวบรวมข้อมูล..."}
                </pre>
              </div>
            </details>
          </div>

          {submitError && (
            <Banner tone="bad" title="ส่งรายงานไม่สำเร็จ">
              {submitError}
            </Banner>
          )}
        </div>
      )}
    </Dialog>
  );
}
