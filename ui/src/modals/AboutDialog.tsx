import { useEffect, useRef, useState } from "react";
import { Award, ChevronRight, ExternalLink, FolderOpen, Info, Pause, Play } from "lucide-react";
import { Badge, Button, Dialog } from "../design/primitives";
import {
  CREDIT_SECTIONS,
  FONT_CREDITS,
  LEGAL_NOTICE,
  RESOURCE_CREDITS,
  type CreditTextPart,
} from "../lib/credits";
import { openExternalUrl, openFolder } from "../lib/ipc";
import type { AppInfo } from "../lib/types";

interface Props {
  open: boolean;
  onClose: () => void;
  appInfo: AppInfo | null;
}

type AboutTab = "info" | "credits";

function renderCreditParts(parts: CreditTextPart[]) {
  return parts.map((part, idx) => {
    if (typeof part === "string") {
      return <span key={idx}>{part}</span>;
    }
    return (
      <button
        key={idx}
        type="button"
        onClick={() => void openExternalUrl(part.url)}
        className="inline-flex items-center gap-0.5 text-[var(--accent-primary)] underline decoration-[var(--accent-primary)]/40 underline-offset-2 transition-colors duration-[var(--motion-fast)] hover:text-[var(--accent-hover)] cursor-pointer"
      >
        <span>{part.label}</span>
        <ExternalLink className="h-3.5 w-3.5 shrink-0" strokeWidth={1.5} aria-hidden="true" />
      </button>
    );
  });
}

export function AboutDialog({ open, onClose, appInfo }: Props) {
  const [tab, setTab] = useState<AboutTab>("info");
  const [autoScroll, setAutoScroll] = useState(false);
  const creditsScrollRef = useRef<HTMLDivElement>(null);

  const prefersReducedMotion = () =>
    typeof window !== "undefined" &&
    window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

  useEffect(() => {
    if (!open) {
      setAutoScroll(false);
      const timer = window.setTimeout(() => setTab("info"), 220);
      return () => window.clearTimeout(timer);
    }
  }, [open]);

  useEffect(() => {
    if (tab !== "credits") {
      setAutoScroll(false);
    }
  }, [tab]);

  useEffect(() => {
    if (!open || tab !== "credits" || !autoScroll) return;
    if (prefersReducedMotion()) {
      setAutoScroll(false);
      return;
    }
    const el = creditsScrollRef.current;
    if (!el) return;

    let rafId = 0;
    let lastTime = performance.now();
    let carry = 0;
    const speedPxPerSec = 28;

    const tick = (now: number) => {
      const dt = Math.min(0.1, (now - lastTime) / 1000);
      lastTime = now;

      const maxScroll = el.scrollHeight - el.clientHeight;
      if (maxScroll <= 0 || el.scrollTop >= maxScroll - 0.5) {
        setAutoScroll(false);
        return;
      }

      carry += speedPxPerSec * dt;
      if (carry >= 1) {
        const step = Math.floor(carry);
        carry -= step;
        el.scrollTop = Math.min(maxScroll, el.scrollTop + step);
      }

      rafId = requestAnimationFrame(tick);
    };

    rafId = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafId);
  }, [open, tab, autoScroll]);

  const handleToggleAutoScroll = () => {
    if (prefersReducedMotion()) return;
    const el = creditsScrollRef.current;
    if (!autoScroll && el && el.scrollTop >= el.scrollHeight - el.clientHeight - 2) {
      el.scrollTop = 0;
    }
    setAutoScroll((prev) => !prev);
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="เกี่ยวกับ ThaiW3Setup"
      subtitle="ตัวติดตั้งภาษาไทยสำหรับ The Witcher 3: Wild Hunt - Remastered"
      footer={
        <Button variant="secondary" onClick={onClose}>
          ปิด
        </Button>
      }
    >
      <div className="space-y-4 text-helper text-[var(--ink-secondary)]">
        {/* Segmented Tab Switcher */}
        <div
          role="tablist"
          aria-label="หมวดข้อมูลเกี่ยวกับโปรแกรม"
          className="inline-flex w-full rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] p-1"
        >
          <button
            type="button"
            role="tab"
            aria-selected={tab === "info"}
            onClick={() => setTab("info")}
            className={`flex flex-1 items-center justify-center gap-2 rounded-[var(--radius-tag)] px-3 py-1.5 text-helper transition-colors duration-[var(--motion-fast)] cursor-pointer ${
              tab === "info"
                ? "bg-[var(--surface-elevated)] font-medium text-[var(--ink-primary)] [box-shadow:var(--highlight-top)]"
                : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
            }`}
          >
            <Info
              className={`h-4 w-4 ${
                tab === "info" ? "text-[var(--accent-primary)]" : "text-[var(--ink-muted)]"
              }`}
              strokeWidth={1.5}
            />
            <span>ข้อมูลโปรแกรม</span>
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={tab === "credits"}
            onClick={() => setTab("credits")}
            className={`flex flex-1 items-center justify-center gap-2 rounded-[var(--radius-tag)] px-3 py-1.5 text-helper transition-colors duration-[var(--motion-fast)] cursor-pointer ${
              tab === "credits"
                ? "bg-[var(--surface-elevated)] font-medium text-[var(--ink-primary)] [box-shadow:var(--highlight-top)]"
                : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
            }`}
          >
            <Award
              className={`h-4 w-4 ${
                tab === "credits" ? "text-[var(--accent-primary)]" : "text-[var(--ink-muted)]"
              }`}
              strokeWidth={1.5}
            />
            <span>เครดิตผู้มีส่วนร่วม</span>
          </button>
        </div>

        <div key={tab} className="tw-screen-enter">
          {tab === "info" ? (
            <div className="space-y-3.5">
              <div className="flex flex-wrap items-center gap-2">
                <Badge tone="accent">v{appInfo?.version ?? "0.7.1"}</Badge>
                <Badge>
                  {appInfo?.isMacos
                    ? "macOS (Apple Silicon)"
                    : appInfo?.isPortable
                    ? "Windows Portable"
                    : "Windows Installer"}
                </Badge>
                <Badge>Rust + Tauri v2 + React</Badge>
              </div>

              <p className="m-0 leading-relaxed">
                โปรแกรมนี้สร้างและติดตั้งม็อดลงในโฟลเดอร์{" "}
                <code className="font-mono text-xs text-[var(--ink-primary)]">mods/</code> ของเกมเท่านั้น
                ไม่แก้ไขไฟล์ต้นฉบับของตัวเกม และสามารถถอนการติดตั้งได้ทุกเมื่อ
              </p>

              <div className="rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-elevated)] p-3.5 space-y-1.5">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs text-[var(--ink-muted)]">โฟลเดอร์เก็บการตั้งค่าและแคช</span>
                  <Button
                    size="sm"
                    variant="ghost"
                    disabled={!appInfo?.dataDir}
                    onClick={() => appInfo?.dataDir && void openFolder(appInfo.dataDir)}
                  >
                    <FolderOpen className="h-4 w-4" strokeWidth={1.5} />
                    เปิดโฟลเดอร์
                  </Button>
                </div>
                <div className="font-mono text-xs break-words [overflow-wrap:anywhere] text-[var(--ink-primary)]">
                  {appInfo?.dataDir || "-"}
                </div>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
                <span className="text-xs text-[var(--ink-muted)]">โอเพนซอร์สภายใต้สัญญาอนุญาต MIT</span>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => void openExternalUrl("https://github.com/FordenHillson/ThaiW3Setup")}
                >
                  <ExternalLink className="h-4 w-4" strokeWidth={1.5} />
                  GitHub Repository
                </Button>
              </div>

              <button
                type="button"
                onClick={() => setTab("credits")}
                className="group flex w-full items-center justify-between gap-3 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] px-3.5 py-2.5 text-left transition-colors duration-[var(--motion-fast)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-elevated)] cursor-pointer"
              >
                <span className="flex items-center gap-2.5 min-w-0">
                  <Award
                    className="h-4 w-4 shrink-0 text-[var(--accent-primary)]"
                    strokeWidth={1.5}
                  />
                  <span className="truncate text-helper font-medium text-[var(--ink-primary)]">
                    ดูรายชื่อผู้มีส่วนร่วมและเครดิต
                  </span>
                </span>
                <ChevronRight
                  className="h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-transform duration-[var(--motion-fast)] ease-[var(--ease-out)] group-hover:translate-x-0.5 group-hover:text-[var(--ink-primary)]"
                  strokeWidth={1.5}
                />
              </button>
            </div>
          ) : (
            <div className="space-y-2.5">
              {/* Top control strip */}
              <div className="flex items-center justify-between gap-2 px-0.5">
                <span className="text-xs text-[var(--ink-muted)]">
                  เครดิตผู้มีส่วนร่วมในการพัฒนาและแปลภาษาไทย
                </span>
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={prefersReducedMotion()}
                  onClick={handleToggleAutoScroll}
                  title={
                    prefersReducedMotion()
                      ? "ปิดการเลื่อนอัตโนมัติตามการตั้งค่าลดการเคลื่อนไหว"
                      : undefined
                  }
                >
                  {autoScroll ? (
                    <>
                      <Pause className="h-4 w-4 text-[var(--accent-primary)]" strokeWidth={1.5} />
                      หยุดเลื่อน
                    </>
                  ) : (
                    <>
                      <Play className="h-4 w-4 text-[var(--ink-muted)]" strokeWidth={1.5} />
                      เลื่อนอัตโนมัติ
                    </>
                  )}
                </Button>
              </div>

              {/* Dedicated Obsidian Game Credits Stage */}
              <div
                ref={creditsScrollRef}
                onWheel={() => autoScroll && setAutoScroll(false)}
                onPointerDown={() => autoScroll && setAutoScroll(false)}
                onTouchStart={() => autoScroll && setAutoScroll(false)}
                className="max-h-[min(400px,calc(100vh-300px))] overflow-y-auto rounded-[var(--radius-panel)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] px-5 py-6 [box-shadow:var(--highlight-top)] sm:px-7"
              >
                <div className="space-y-6">
                  {/* Ceremonial Title Header */}
                  <header className="text-center space-y-2 pb-1">
                    <div className="font-mono text-xs tracking-wider text-[var(--accent-primary)]">
                      THE WITCHER 3 · THAI EDITION
                    </div>
                    <div className="flex items-center justify-center gap-3">
                      <span
                        aria-hidden="true"
                        className="h-px w-10 bg-[var(--accent-primary)]/40"
                      />
                      <h2 className="m-0 text-base font-semibold text-[var(--ink-primary)]">
                        ThaiW3Setup
                      </h2>
                      <span
                        aria-hidden="true"
                        className="h-px w-10 bg-[var(--accent-primary)]/40"
                      />
                    </div>
                  </header>

                  {/* Role Sections (Game-Credits Centered Style) */}
                  {CREDIT_SECTIONS.map((section) => (
                    <section
                      key={section.id}
                      className="border-t border-[var(--border-subtle)] pt-5 text-center space-y-3"
                    >
                      <div className="space-y-0.5">
                        <div className="font-mono text-xs tracking-wider text-[var(--ink-muted)]">
                          {section.subtitle}
                        </div>
                        <h3 className="m-0 text-sm font-semibold text-[var(--accent-primary)]">
                          {section.title}
                        </h3>
                      </div>

                      <ul className="m-0 list-none p-0 space-y-1.5">
                        {section.members.map((member) => (
                          <li
                            key={`${section.id}:${member.name}`}
                            className="text-sm font-medium text-[var(--ink-primary)]"
                          >
                            <span>{member.name}</span>
                            {member.role && (
                              <span className="ml-1.5 text-xs font-normal text-[var(--ink-secondary)]">
                                ({member.role})
                              </span>
                            )}
                          </li>
                        ))}
                      </ul>
                    </section>
                  ))}

                  {/* Typography / Font Credits */}
                  <section className="border-t border-[var(--border-subtle)] pt-5 space-y-3">
                    <div className="text-center space-y-0.5">
                      <div className="font-mono text-xs tracking-wider text-[var(--ink-muted)]">
                        TYPOGRAPHY
                      </div>
                      <h3 className="m-0 text-sm font-semibold text-[var(--accent-primary)]">
                        ฟอนต์ภาษาไทย
                      </h3>
                    </div>

                    <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                      {FONT_CREDITS.map((font) => (
                        <div
                          key={font.name}
                          className="rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-panel)] px-3 py-2.5"
                        >
                          <div className="text-sm font-medium text-[var(--ink-primary)]">
                            {font.name}
                          </div>
                          <div className="mt-0.5 text-xs leading-relaxed text-[var(--ink-secondary)]">
                            {font.credit}
                          </div>
                        </div>
                      ))}
                    </div>
                  </section>

                  {/* Special Thanks & Third-Party Resources */}
                  <section className="border-t border-[var(--border-subtle)] pt-5 space-y-3">
                    <div className="text-center space-y-0.5">
                      <div className="font-mono text-xs tracking-wider text-[var(--ink-muted)]">
                        SPECIAL THANKS &amp; RESOURCES
                      </div>
                      <h3 className="m-0 text-sm font-semibold text-[var(--accent-primary)]">
                        ขอขอบคุณและทรัพยากรที่ใช้
                      </h3>
                    </div>

                    <ul className="m-0 list-none p-0 space-y-2">
                      {RESOURCE_CREDITS.map((item) => (
                        <li
                          key={item.id}
                          className="rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-panel)]/70 px-3.5 py-2.5 text-xs leading-relaxed text-[var(--ink-secondary)]"
                        >
                          <span className="font-medium text-[var(--ink-primary)]">
                            {item.label}:{" "}
                          </span>
                          <span>{renderCreditParts(item.parts)}</span>
                        </li>
                      ))}
                    </ul>
                  </section>

                  {/* Legal Notice Footer */}
                  <footer className="border-t border-[var(--border-subtle)] pt-4 text-center text-xs leading-relaxed text-[var(--ink-muted)]">
                    {LEGAL_NOTICE}
                  </footer>
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
    </Dialog>
  );
}
