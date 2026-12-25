import { useEffect, useMemo, useRef } from "react";
import {
  Archive,
  ChevronRight,
  Download,
  FileSpreadsheet,
  FolderOpen,
  FolderSearch,
  Loader2,
  MoreHorizontal,
  Move,
  Puzzle,
  RefreshCw,
  RotateCcw,
  Trash2,
  Type,
} from "lucide-react";
import {
  Badge,
  Banner,
  Button,
  Collapsible,
  Panel,
  PopoverMenu,
  Switch,
  type PopoverMenuItem,
} from "../design/primitives";
import { renderSubtitlePreview } from "../lib/fontCanvas";
import { formatFontSummary } from "../lib/fontMix";
import { countEnabledNameTabs, isHudCustomized } from "../lib/optionsDiff";
import type {
  FontAtlas,
  FontsMeta,
  GameInfo,
  InstallOptions,
  InstallReport,
  InstallStatus,
  NavTab,
  PatchStatusDto,
} from "../lib/types";

interface Props {
  options: InstallOptions;
  currentGame: GameInfo | null;
  games: GameInfo[];
  status: InstallStatus | null;
  coverageReport: InstallReport | null;
  fontsMeta: FontsMeta | null;
  fontAtlas: FontAtlas | null;
  compatStatuses: PatchStatusDto[];
  pendingChanges: string[];
  busy: boolean;
  onUpdateOptions: (patch: Partial<InstallOptions>) => void;
  onSelectGamePath: (path: string) => void;
  onBrowseGame: () => void;
  onOpenModsFolder: () => void;
  onInstall: () => void;
  onExportFolder: () => void;
  onExportZip: () => void;
  onUninstall: () => void;
  onCheckCoverage: () => void;
  onNavigateTab: (tab: NavTab) => void;
  onOpenLogoWip: () => void;
  onRequestResetAll: () => void;
}

export function InstallScreen({
  options,
  currentGame,
  games,
  status,
  coverageReport,
  fontsMeta,
  fontAtlas,
  compatStatuses,
  pendingChanges,
  busy,
  onUpdateOptions,
  onSelectGamePath,
  onBrowseGame,
  onOpenModsFolder,
  onInstall,
  onExportFolder,
  onExportZip,
  onUninstall,
  onCheckCoverage,
  onNavigateTab,
  onOpenLogoWip,
  onRequestResetAll,
}: Props) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const bgImgRef = useRef<HTMLImageElement | null>(null);

  const previewBgUrl = useMemo(
    () => fontsMeta?.backgroundDataUrls?.photo1 ?? null,
    [fontsMeta],
  );

  useEffect(() => {
    if (!previewBgUrl) {
      bgImgRef.current = null;
      return;
    }
    const img = new Image();
    img.onload = () => {
      bgImgRef.current = img;
      if (canvasRef.current) {
        renderSubtitlePreview(canvasRef.current, options, fontAtlas, img);
      }
    };
    img.src = previewBgUrl;
  }, [previewBgUrl]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (!currentGame?.supported) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    let raf = requestAnimationFrame(() => {
      renderSubtitlePreview(canvas, options, fontAtlas, bgImgRef.current);
    });
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() =>
        renderSubtitlePreview(canvas, options, fontAtlas, bgImgRef.current),
      );
    });
    observer.observe(canvas);
    return () => {
      cancelAnimationFrame(raf);
      observer.disconnect();
    };
  }, [currentGame?.supported, options, fontAtlas]);

  if (!currentGame || !currentGame.supported) {
    const isXboxUnsupported = currentGame?.edition === "xbox_unsupported";
    return (
      <div className="mx-auto max-w-2xl space-y-4 py-4">
        {currentGame && !currentGame.supported && isXboxUnsupported && (
          <Banner tone="bad" title="ไม่รองรับตัวเกมจากแอป Xbox / Microsoft Store">
            <div className="space-y-2.5">
              <p className="m-0">
                ตัวเกมเวอร์ชัน Xbox App / Microsoft Store (Xbox Play Anywhere) บน PC
                จะไม่โหลดม็อดที่วางไว้ในโฟลเดอร์ <code className="font-mono">mods</code> ภายนอก
                และรองรับเฉพาะม็อดผ่านเมนู Mods ในเกม (mod.io) เท่านั้น
                จึงไม่สามารถใช้งานตัวติดตั้งภาษาไทยนี้ได้ แนะนำให้ใช้ตัวเกมจาก{" "}
                <strong>Steam, GOG หรือ Epic Games</strong> แทนครับ
              </p>
              {status?.installed && (
                <div>
                  <Button
                    variant="secondary"
                    size="sm"
                    disabled={busy}
                    onClick={onUninstall}
                  >
                    <Trash2 className="h-3.5 w-3.5 text-[var(--status-bad)]" strokeWidth={1.5} />
                    ถอนไฟล์ภาษาไทยที่ค้างอยู่ออก
                  </Button>
                </div>
              )}
            </div>
          </Banner>
        )}

        {currentGame && !currentGame.supported && !isXboxUnsupported && (
          <Banner tone="bad" title="โฟลเดอร์เกมนี้ยังไม่รองรับ">
            {currentGame.label} — กรุณาเลือกโฟลเดอร์หลักของเกม The Witcher 3 รุ่น Remastered (5.x)
          </Banner>
        )}

        <Panel
          title="เลือกโฟลเดอร์เกม The Witcher 3"
          subtitle="โปรแกรมจะติดตั้งม็อดภาษาไทยลงในโฟลเดอร์ mods เท่านั้น โดยไม่แก้ไขไฟล์ต้นฉบับของเกม"
        >
          <div className="space-y-4">
            {games.length > 0 && (
              <div className="space-y-2">
                <div className="text-helper font-medium text-[var(--ink-secondary)]">
                  โฟลเดอร์ที่ตรวจพบในเครื่อง
                </div>
                <div className="space-y-1.5">
                  {games.map((g) => (
                    <button
                      key={g.path}
                      type="button"
                      onClick={() => onSelectGamePath(g.path)}
                      className="flex w-full items-center justify-between gap-3 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-elevated)] px-3.5 py-2.5 text-left transition-colors duration-[var(--motion-fast)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-hover)] cursor-pointer"
                    >
                      <div className="min-w-0">
                        <div className="text-sm font-medium text-[var(--ink-primary)]">
                          {g.store ? `${g.store} — ${g.label}` : g.label}
                        </div>
                        <div className="truncate font-mono text-xs text-[var(--ink-muted)]">
                          {g.path}
                        </div>
                      </div>
                      <Badge tone={g.supported ? "ok" : "bad"}>
                        {g.supported
                          ? `v${g.version || "5.x"}`
                          : g.edition === "xbox_unsupported"
                          ? "ไม่รองรับ (Xbox)"
                          : g.edition}
                      </Badge>
                    </button>
                  ))}
                </div>
              </div>
            )}

            <div className="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] px-4 py-3">
              <span className="text-helper text-[var(--ink-secondary)]">
                ไม่พบตัวเกมในรายการ หรือติดตั้งไว้ในไดรฟ์อื่น?
              </span>
              <Button variant="primary" size="md" onClick={onBrowseGame}>
                <FolderSearch className="h-4 w-4" strokeWidth={1.5} />
                เลือกโฟลเดอร์เกม The Witcher 3
              </Button>
            </div>
          </div>
        </Panel>
      </div>
    );
  }

  const installedPct = status?.installed ? status.percent : 0;
  const displayPct = coverageReport
    ? (coverageReport.translated / Math.max(1, coverageReport.total)) * 100
    : installedPct;

  const conflictItems: string[] = [];
  if (status?.legacyMods.length) {
    conflictItems.push(`พบม็อดภาษาไทยเก่าของ w3tu: ${status.legacyMods.join(", ")}`);
  }
  if (status?.foreignMods.length) {
    conflictItems.push(`พบม็อดภาษาไทยจากแหล่งอื่น: ${status.foreignMods.join(", ")}`);
  }
  if (status?.modified.length) {
    conflictItems.push(`พบไฟล์ที่ถูกแก้ไขภายหลัง ${status.modified.length} ไฟล์ (ควรกดอัปเดตการติดตั้ง)`);
  }

  const fontLabelFor = (key: string) =>
    fontsMeta?.fonts.find((f) => f.key === key)?.label ?? key;
  const activeFontLabel = formatFontSummary(options, fontLabelFor);
  const nameCounts = countEnabledNameTabs(options);

  const primaryLabel = !status?.installed
    ? "ติดตั้งภาษาไทย"
    : status.gameUpdated || pendingChanges.length > 0
    ? "อัปเดตการติดตั้ง"
    : "อัปเดตคำแปลล่าสุด";

  const overflowItems: PopoverMenuItem[] = [
    {
      id: "check-coverage",
      label: "เช็ค % คำแปลล่าสุด",
      icon: <RefreshCw className="h-4 w-4" strokeWidth={1.5} />,
      disabled: busy,
      onSelect: onCheckCoverage,
    },
    {
      id: "export-folder",
      label: "สร้างไฟล์ไว้ copy เอง (โฟลเดอร์)",
      icon: <FolderOpen className="h-4 w-4" strokeWidth={1.5} />,
      disabled: busy,
      onSelect: onExportFolder,
    },
    {
      id: "export-zip",
      label: "สร้างไฟล์ .zip ไว้ copy เอง",
      icon: <Archive className="h-4 w-4" strokeWidth={1.5} />,
      disabled: busy,
      onSelect: onExportZip,
    },
    {
      id: "open-mods",
      label: "เปิดโฟลเดอร์ mods",
      icon: <FolderSearch className="h-4 w-4" strokeWidth={1.5} />,
      onSelect: onOpenModsFolder,
    },
    ...(status?.installed
      ? [
          {
            id: "uninstall",
            label: "ถอนการติดตั้งภาษาไทย",
            icon: <Trash2 className="h-4 w-4 text-[var(--status-bad)]" strokeWidth={1.5} />,
            danger: true,
            separator: true,
            disabled: busy,
            onSelect: onUninstall,
          },
        ]
      : []),
  ];

  const primaryCompat = compatStatuses[0] ?? null;

  return (
    <div className="mx-auto max-w-5xl space-y-3.5">
      {currentGame.notes.map((note, idx) => (
        <Banner key={idx} tone="warn" title="ตรวจพบโฟลเดอร์ค้างในเกม">
          {note}
        </Banner>
      ))}

      {status?.gameUpdated && (
        <Banner tone="warn" title="ตัวเกมมีการอัปเดตเวอร์ชัน">
          เวอร์ชันขณะติดตั้ง ({status.gameVersion || "ไม่ทราบ"}) ต่างจากปัจจุบัน ({currentGame.version || "?"}) กดอัปเดตการติดตั้งเพื่อรับข้อความใหม่ครบถ้วน
        </Banner>
      )}

      {conflictItems.length > 0 && (
        <Banner tone="warn" title="ตรวจพบม็อดที่อาจขัดแย้ง">
          <ul className="my-1 list-disc pl-4 space-y-0.5">
            {conflictItems.map((c, i) => (
              <li key={i}>{c}</li>
            ))}
          </ul>
          เมื่อกดติดตั้ง โปรแกรมจะถามยืนยันเพื่อจัดการม็อดเหล่านี้อัตโนมัติ
        </Banner>
      )}

      {/* Hero Moment: Live Subtitle Preview */}
      <div className="overflow-hidden rounded-[var(--radius-panel)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] [box-shadow:var(--highlight-top)]">
        <div className="relative">
          <canvas ref={canvasRef} className="block h-[116px] w-full" />
          <div className="absolute right-3 top-3">
            <Button
              size="sm"
              variant="secondary"
              onClick={() => onNavigateTab("subtitle")}
              className="group bg-[var(--surface-panel)]/90"
            >
              ปรับหน้าตาซับ
              <ChevronRight
                className="h-4 w-4 transition-transform duration-[var(--motion-fast)] ease-[var(--ease-out)] group-hover:translate-x-0.5"
                strokeWidth={1.5}
              />
            </Button>
          </div>
        </div>
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] bg-[var(--surface-panel)] px-4 py-2 text-xs text-[var(--ink-secondary)]">
          <span>
            ฟอนต์ <strong className="font-medium text-[var(--ink-primary)]">{activeFontLabel}</strong>
            {" · "}ขนาด <span className="font-mono tabular-nums">{options.size1}px</span>
            {" · "}
            {options.mode === "double"
              ? options.thai_first
                ? "ไทยบรรทัดบน"
                : "อังกฤษบรรทัดบน"
              : "ไทยล้วน"}
          </span>
          <button
            type="button"
            onClick={() => onNavigateTab("hud")}
            className="group inline-flex items-center gap-1 text-xs font-medium text-[var(--ink-secondary)] transition-colors hover:text-[var(--accent-primary)] cursor-pointer"
          >
            จัดตำแหน่ง HUD
            <ChevronRight
              className="h-3.5 w-3.5 transition-transform duration-[var(--motion-fast)] ease-[var(--ease-out)] group-hover:translate-x-0.5"
              strokeWidth={1.5}
            />
          </button>
        </div>
      </div>

      {/* Quick Setup & Primary Action Panel */}
      <Panel
        title="ตั้งค่าหลักก่อนติดตั้ง"
        subtitle="ค่าเริ่มต้นพร้อมเล่นทันที สามารถปรับเปลี่ยนได้ทุกเมื่อแล้วกดอัปเดตซ้ำ"
      >
        <div className="space-y-3.5">
          <div>
            <div className="mb-2 text-helper font-medium text-[var(--ink-secondary)]">
              รูปแบบซับไตเติล
            </div>
            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
              {(
                [
                  ["double", "ซับสองภาษา (ไทย + อังกฤษ)", "แสดงไทยคู่กับอังกฤษ ช่วยเทียบคำศัพท์หรือชื่อเฉพาะสะดวก"],
                  ["thai", "ภาษาไทยอย่างเดียว", "เน้นหน้าจอโล่งสะอาด อ่านเฉพาะภาษาไทย"],
                ] as const
              ).map(([value, label, desc]) => {
                const active = options.mode === value;
                return (
                  <button
                    key={value}
                    type="button"
                    disabled={busy}
                    onClick={() => onUpdateOptions({ mode: value })}
                    className={`rounded-[var(--radius-control)] border px-3 py-2.5 text-left transition-colors duration-[var(--motion-fast)] cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed ${
                      active
                        ? "border-[var(--accent-primary)] bg-[var(--accent-tint)] [box-shadow:var(--highlight-top)]"
                        : "border-[var(--border-subtle)] bg-[var(--surface-elevated)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-hover)]"
                    }`}
                  >
                    <div className="text-sm font-medium text-[var(--ink-primary)]">{label}</div>
                    <div className="mt-0.5 text-xs leading-relaxed text-[var(--ink-secondary)]">
                      {desc}
                    </div>
                  </button>
                );
              })}
            </div>

            <Collapsible open={options.mode === "double"}>
              <div className="mt-2.5 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-elevated)]/60 px-3.5 py-1.5">
                <Switch
                  checked={options.thai_first}
                  disabled={busy}
                  onChange={(v) => onUpdateOptions({ thai_first: v })}
                  label="ให้ภาษาไทยอยู่บรรทัดแรก"
                  description="ปิดสวิตช์นี้หากต้องการให้อังกฤษอยู่ด้านบน"
                />
              </div>
            </Collapsible>
          </div>

          <div className="grid grid-cols-1 gap-3 border-t border-[var(--border-subtle)] pt-2.5 sm:grid-cols-2">
            <Switch
              checked={options.storybook}
              disabled={busy}
              onChange={(v) => onUpdateOptions({ storybook: v })}
              label="ซับคัตซีน Storybook ภาษาไทย"
              description="รวมซับช่วงเล่าเรื่องหน้าโหลดเซฟ"
            />
            <Switch
              checked={false}
              disabled={busy}
              onChange={() => onOpenLogoWip()}
              label="โลโก้ภาษาไทยในเมนูหลัก"
              description="กำลังปรับปรุงโลโก้ใหม่ (ปิดใช้งานชั่วคราว — คลิกเพื่อดูรายละเอียด)"
            />
          </div>

          {/* Focused Action Footer */}
          <div className="flex flex-wrap items-center justify-between gap-4 border-t border-[var(--border-subtle)] pt-3.5">
            <div className="min-w-0 space-y-1 text-helper">
              {status?.installed ? (
                <div className="flex flex-wrap items-center gap-2">
                  <Badge tone="ok" dot>
                    ติดตั้งแล้ว (v{status.version || "?"})
                  </Badge>
                  {displayPct > 0 && (
                    <span className="font-mono text-xs text-[var(--ink-secondary)] tabular-nums">
                      แปลแล้ว {displayPct.toFixed(1)}%
                    </span>
                  )}
                  {pendingChanges.length > 0 && (
                    <span className="text-xs text-[var(--accent-primary)]">
                      · มีการปรับแต่งรอติดตั้ง ({pendingChanges.length})
                    </span>
                  )}
                </div>
              ) : (
                <span className="text-[var(--ink-secondary)]">
                  ติดตั้งเฉพาะในโฟลเดอร์ <code className="font-mono text-xs text-[var(--ink-primary)]">mods</code> ไม่แก้ไขไฟล์ต้นฉบับของเกม
                </span>
              )}
              {coverageReport && (
                <div
                  key={`${coverageReport.translated}-${coverageReport.fetched}`}
                  className="tw-pulse-once rounded-[var(--radius-tag)] text-xs text-[var(--ink-muted)] tabular-nums"
                >
                  ล่าสุด {coverageReport.translated.toLocaleString()} / {coverageReport.total.toLocaleString()} ข้อความ ({coverageReport.source} · คำแปลเสริม {coverageReport.custom.toLocaleString()})
                </div>
              )}
            </div>

            <div className="flex items-center gap-2 shrink-0">
              <PopoverMenu
                align="end"
                placement="top"
                widthClass="w-64"
                triggerAriaLabel="ตัวเลือกเพิ่มเติม"
                triggerTitle="ตัวเลือกเพิ่มเติม"
                triggerClassName="inline-flex h-10 w-10 items-center justify-center rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-elevated)] text-[var(--ink-secondary)] transition-colors duration-[var(--motion-fast)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-hover)] hover:text-[var(--ink-primary)] [box-shadow:var(--highlight-top)] cursor-pointer"
                trigger={<MoreHorizontal className="h-4 w-4" strokeWidth={1.5} />}
                items={overflowItems}
              />

              <Button size="lg" variant="primary" disabled={busy} onClick={onInstall}>
                {busy ? (
                  <>
                    <Loader2 className="h-4 w-4 animate-spin" strokeWidth={1.5} />
                    กำลังดำเนินการ...
                  </>
                ) : (
                  <>
                    <Download className="h-4 w-4" strokeWidth={1.5} />
                    {primaryLabel}
                  </>
                )}
              </Button>
            </div>
          </div>
        </div>
      </Panel>

      {/* Discoverable Customization Section */}
      <section className="space-y-2.5">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <h2 className="m-0 text-panel font-medium text-[var(--ink-primary)]">
            ปรับแต่งเพิ่มเติมได้
          </h2>
          <span className="text-xs text-[var(--ink-muted)]">
            ค่าเริ่มต้นพร้อมเล่นทันที หรือคลิกเพื่อปรับรายละเอียดเฉพาะจุด
          </span>
        </div>

        <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          <button
            type="button"
            onClick={() => onNavigateTab("subtitle")}
            className="group flex items-center justify-between gap-3 rounded-[var(--radius-panel)] border border-[var(--border-subtle)] bg-[var(--surface-panel)] px-4 py-3 text-left transition-colors duration-[var(--motion-fast)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-elevated)] [box-shadow:var(--highlight-top)] cursor-pointer"
          >
            <div className="flex items-start gap-3 min-w-0">
              <Type className="mt-0.5 h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-colors duration-[var(--motion-fast)] group-hover:text-[var(--accent-primary)]" strokeWidth={1.5} />
              <div className="min-w-0">
                <div className="text-sm font-medium text-[var(--ink-primary)]">ซับและฟอนต์</div>
                <div className="mt-0.5 truncate text-xs text-[var(--ink-secondary)]">
                  {activeFontLabel} · {options.size1}px · {options.speaker_colors ? "แยกสีผู้พูด" : "สีเดียว"}
                </div>
              </div>
            </div>
            <ChevronRight className="h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-transform duration-[var(--motion-fast)] ease-[var(--ease-out)] group-hover:translate-x-0.5 group-hover:text-[var(--ink-primary)]" strokeWidth={1.5} />
          </button>

          <button
            type="button"
            onClick={() => onNavigateTab("hud")}
            className="group flex items-center justify-between gap-3 rounded-[var(--radius-panel)] border border-[var(--border-subtle)] bg-[var(--surface-panel)] px-4 py-3 text-left transition-colors duration-[var(--motion-fast)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-elevated)] [box-shadow:var(--highlight-top)] cursor-pointer"
          >
            <div className="flex items-start gap-3 min-w-0">
              <Move className="mt-0.5 h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-colors duration-[var(--motion-fast)] group-hover:text-[var(--accent-primary)]" strokeWidth={1.5} />
              <div className="min-w-0">
                <div className="text-sm font-medium text-[var(--ink-primary)]">ตำแหน่ง HUD</div>
                <div className="mt-0.5 truncate text-xs text-[var(--ink-secondary)]">
                  {isHudCustomized(options) ? "ปรับตำแหน่งเองแล้ว" : "ตำแหน่งมาตรฐาน 16:9"}
                </div>
              </div>
            </div>
            <ChevronRight className="h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-transform duration-[var(--motion-fast)] ease-[var(--ease-out)] group-hover:translate-x-0.5 group-hover:text-[var(--ink-primary)]" strokeWidth={1.5} />
          </button>

          <button
            type="button"
            onClick={() => onNavigateTab("custom")}
            className="group flex items-center justify-between gap-3 rounded-[var(--radius-panel)] border border-[var(--border-subtle)] bg-[var(--surface-panel)] px-4 py-3 text-left transition-colors duration-[var(--motion-fast)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-elevated)] [box-shadow:var(--highlight-top)] cursor-pointer"
          >
            <div className="flex items-start gap-3 min-w-0">
              <FileSpreadsheet className="mt-0.5 h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-colors duration-[var(--motion-fast)] group-hover:text-[var(--accent-primary)]" strokeWidth={1.5} />
              <div className="min-w-0">
                <div className="text-sm font-medium text-[var(--ink-primary)]">คำแปลและชื่อเฉพาะ</div>
                <div className="mt-0.5 truncate text-xs text-[var(--ink-secondary)]">
                  {nameCounts.total > 0
                    ? `ชื่อเฉพาะชุมชนเปิด ${nameCounts.enabled}/${nameCounts.total} หมวด`
                    : `คำแปลเสริม ${options.custom_sheets.filter((s) => s.enabled).length} รายการ`}
                </div>
              </div>
            </div>
            <ChevronRight className="h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-transform duration-[var(--motion-fast)] ease-[var(--ease-out)] group-hover:translate-x-0.5 group-hover:text-[var(--ink-primary)]" strokeWidth={1.5} />
          </button>

          <button
            type="button"
            onClick={() => onNavigateTab("compat")}
            className="group flex items-center justify-between gap-3 rounded-[var(--radius-panel)] border border-[var(--border-subtle)] bg-[var(--surface-panel)] px-4 py-3 text-left transition-colors duration-[var(--motion-fast)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-elevated)] [box-shadow:var(--highlight-top)] cursor-pointer"
          >
            <div className="flex items-start gap-3 min-w-0">
              <Puzzle className="mt-0.5 h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-colors duration-[var(--motion-fast)] group-hover:text-[var(--accent-primary)]" strokeWidth={1.5} />
              <div className="min-w-0">
                <div className="text-sm font-medium text-[var(--ink-primary)]">แพตช์ใช้ร่วม</div>
                <div className="mt-0.5 truncate text-xs text-[var(--ink-secondary)]">
                  {primaryCompat
                    ? `พบ ${primaryCompat.label} · ${primaryCompat.shortText}`
                    : "สำหรับม็อด UI เสริม เช่น Ink & Iron"}
                </div>
              </div>
            </div>
            <ChevronRight className="h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-transform duration-[var(--motion-fast)] ease-[var(--ease-out)] group-hover:translate-x-0.5 group-hover:text-[var(--ink-primary)]" strokeWidth={1.5} />
          </button>
        </div>
      </section>

      <Panel
        title="ช่องภาษาในเกมและการรีเซ็ต"
        subtitle="โปรแกรมจะเลือกช่องภาษาที่เหมาะกับร้านค้าเกมให้อัตโนมัติ เปลี่ยนเฉพาะกรณีที่ตัวเกมแสดงภาษาไม่ตรง"
        actions={
          <Badge tone="neutral">
            ช่องภาษาปัจจุบัน: {options.slot === "en" ? "English (Xbox)" : "Turkish (ไทย)"}
          </Badge>
        }
      >
        <div className="space-y-4">
          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
            {(
              [
                ["tr", 'แทน Turkish (เมนูแสดง "ไทย") — แนะนำ', "ตั้งค่า > ภาษา > ไทย ภายในเกม (Steam / GOG / Epic)"],
                ["en", "แทนภาษาอังกฤษ (สำหรับเกมจาก Xbox)", "ตั้งค่าภาษาข้อความในเกมเป็น English"],
              ] as const
            ).map(([value, label, desc]) => {
              const active = options.slot === value;
              return (
                <button
                  key={value}
                  type="button"
                  disabled={busy}
                  onClick={() => onUpdateOptions({ slot: value })}
                  className={`rounded-[var(--radius-control)] border p-3 text-left transition-colors duration-[var(--motion-fast)] cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed ${
                    active
                      ? "border-[var(--accent-primary)] bg-[var(--accent-tint)] [box-shadow:var(--highlight-top)]"
                      : "border-[var(--border-subtle)] bg-[var(--surface-elevated)] hover:border-[var(--border-strong)]"
                  }`}
                >
                  <div className="text-sm font-medium text-[var(--ink-primary)]">{label}</div>
                  <div className="mt-1 text-xs text-[var(--ink-secondary)]">{desc}</div>
                </button>
              );
            })}
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border-subtle)] pt-4">
            <div>
              <div className="text-sm font-medium text-[var(--ink-primary)]">
                คืนค่าการตั้งค่าทั้งหมดเป็นค่าเริ่มต้น
              </div>
              <div className="mt-0.5 text-xs text-[var(--ink-secondary)]">
                รีเซ็ตฟอนต์ สี ตำแหน่ง HUD ชีตเสริม และแพตช์ใช้ร่วมทั้งหมดกลับเป็นค่าเริ่มต้นของโปรแกรม
              </div>
            </div>
            <Button size="sm" variant="danger" disabled={busy} onClick={onRequestResetAll}>
              <RotateCcw className="h-4 w-4" strokeWidth={1.5} />
              คืนค่าเริ่มต้นทั้งหมด
            </Button>
          </div>
        </div>
      </Panel>
    </div>
  );
}
