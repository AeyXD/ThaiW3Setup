import type { ReactNode } from "react";
import {
  AlertTriangle,
  Bug,
  ChevronDown,
  ClipboardList,
  FileSpreadsheet,
  FolderOpen,
  FolderSearch,
  Home,
  Info,
  MonitorPlay,
  Move,
  Puzzle,
  RefreshCw,
  Search,
  SlidersHorizontal,
  Square,
  Type,
  X,
} from "lucide-react";
import { Button, PopoverMenu, ProgressBar, type PopoverMenuItem } from "../design/primitives";
import type { AppInfo, GameInfo, NavTab, PatchStatusDto, UpdateCheckInfo } from "../lib/types";

interface NavItem {
  id: NavTab;
  label: string;
  icon: typeof Home;
}

const CUSTOMIZE_ITEMS: NavItem[] = [
  { id: "subtitle", label: "ซับและฟอนต์", icon: Type },
  { id: "preview", label: "จำลองในเกม", icon: MonitorPlay },
  { id: "hud", label: "ตำแหน่ง HUD", icon: Move },
  { id: "custom", label: "คำแปลและชื่อเฉพาะ", icon: FileSpreadsheet },
  { id: "compat", label: "แพตช์ใช้ร่วม", icon: Puzzle },
];

const TOOL_ITEMS: NavItem[] = [
  { id: "search", label: "ค้นหาคำแปล", icon: Search },
  { id: "profiles", label: "โปรไฟล์การตั้งค่า", icon: SlidersHorizontal },
];

const PAGE_TITLES: Record<NavTab, string> = {
  install: "ติดตั้งภาษาไทย",
  subtitle: "ซับและฟอนต์",
  preview: "จำลองในเกม 1:1",
  hud: "ตำแหน่ง HUD",
  custom: "คำแปลและชื่อเฉพาะ",
  compat: "แพตช์ใช้ร่วม",
  search: "ค้นหาคำแปล",
  profiles: "โปรไฟล์การตั้งค่า",
};

interface Props {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  appInfo: AppInfo | null;
  games: GameInfo[];
  gamePath: string;
  currentGame: GameInfo | null;
  installed: boolean;
  hudCustomized: boolean;
  pendingChanges: string[];
  hasSessionEdits: boolean;
  compatStatuses: PatchStatusDto[];
  updateInfo: UpdateCheckInfo | null;
  dismissedUpdate: boolean;
  busy: boolean;
  progress: number;
  statusMessage: string;
  onSelectGamePath: (path: string) => void;
  onBrowseGame: () => void;
  onOpenModsFolder: () => void;
  onDismissUpdate: () => void;
  onOpenUpdateDialog: () => void;
  onInstall: () => void;
  canDiscardChanges?: boolean;
  onDiscardChanges?: () => void;
  onCancel: () => void;
  onOpenReport: () => void;
  onOpenAbout: () => void;
  showSurveyDot: boolean;
  onOpenSurvey: () => void;
  children: ReactNode;
}

function MedallionGlyph() {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
      className="h-[18px] w-[18px] shrink-0 text-[var(--accent-primary)]"
    >
      <path
        d="M12 2.5L20 7.2V16.8L12 21.5L4 16.8V7.2L12 2.5Z"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinejoin="round"
      />
      <path
        d="M8.2 9.2L12 13.5L15.8 9.2M9.5 15.6L12 17.6L14.5 15.6"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function AppShell({
  activeTab,
  onSelectTab,
  appInfo,
  games,
  gamePath,
  currentGame,
  installed,
  hudCustomized,
  pendingChanges,
  hasSessionEdits,
  compatStatuses,
  updateInfo,
  dismissedUpdate,
  busy,
  progress,
  statusMessage,
  onSelectGamePath,
  onBrowseGame,
  onOpenModsFolder,
  onDismissUpdate,
  onOpenUpdateDialog,
  onInstall,
  canDiscardChanges = false,
  onDiscardChanges,
  onCancel,
  onOpenReport,
  onOpenAbout,
  showSurveyDot,
  onOpenSurvey,
  children,
}: Props) {
  const showUpdateBanner =
    Boolean(updateInfo?.updateAvailable && updateInfo.release && !dismissedUpdate);

  const showApplyBar =
    !busy &&
    activeTab !== "install" &&
    Boolean(currentGame?.supported) &&
    (pendingChanges.length > 0 || (!installed && hasSessionEdits));

  const showFooter = busy || showApplyBar;

  const compatIssue = compatStatuses.find((s) => s.tone === "Bad" || s.tone === "Warn") ?? null;
  const compatAllOk =
    compatStatuses.length > 0 && compatStatuses.every((s) => s.tone === "Ok");

  const hasPendingForTab = (id: NavTab): boolean => {
    if (id === "subtitle") return pendingChanges.includes("ซับและฟอนต์");
    if (id === "hud") return hudCustomized || pendingChanges.includes("ตำแหน่ง HUD");
    if (id === "custom") return pendingChanges.includes("คำแปลและชื่อเฉพาะ");
    if (id === "compat") return pendingChanges.includes("แพตช์ใช้ร่วม");
    return false;
  };

  const gamePillDot = currentGame
    ? currentGame.supported
      ? "bg-[var(--status-ok)]"
      : "bg-[var(--status-bad)]"
    : "bg-[var(--ink-muted)]";

  const gamePillText = currentGame
    ? currentGame.supported
      ? `Remastered ${currentGame.version || ""}${currentGame.store ? ` · ${currentGame.store}` : ""}`.trim()
      : currentGame.edition || "ไม่รองรับโฟลเดอร์นี้"
    : "เลือกโฟลเดอร์เกม";

  const gameMenuItems: PopoverMenuItem[] = [
    ...games.map((g) => ({
      id: `game:${g.path}`,
      label: g.store ? `${g.store} — ${g.label}` : g.label,
      description:
        g.path === gamePath
          ? `ใช้งานอยู่${g.version ? ` · v${g.version}` : ""}`
          : g.path,
      active: g.path === gamePath,
      onSelect: () => onSelectGamePath(g.path),
    })),
    {
      id: "browse-game",
      label: "เลือกโฟลเดอร์เกมอื่น...",
      icon: <FolderSearch className="h-4 w-4" strokeWidth={1.5} />,
      separator: games.length > 0,
      onSelect: onBrowseGame,
    },
    ...(currentGame?.supported
      ? [
          {
            id: "open-mods",
            label: "เปิดโฟลเดอร์ mods",
            icon: <FolderOpen className="h-4 w-4" strokeWidth={1.5} />,
            onSelect: onOpenModsFolder,
          },
        ]
      : []),
  ];

  const renderNavButton = (item: NavItem) => {
    const Icon = item.icon;
    const active = activeTab === item.id;
    const hasPending = hasPendingForTab(item.id);
    const showCompatIssue = item.id === "compat" && compatIssue !== null;
    const showCompatOk = item.id === "compat" && !showCompatIssue && compatAllOk && !hasPending;
    return (
      <button
        key={item.id}
        type="button"
        onClick={() => onSelectTab(item.id)}
        className={`relative flex min-h-10 w-full items-center gap-2.5 rounded-[var(--radius-control)] px-3 py-1.5 text-left text-sm transition-colors duration-[var(--motion-fast)] ease-[var(--ease-out)] cursor-pointer ${
          active
            ? "bg-[var(--surface-elevated)] font-medium text-[var(--ink-primary)] [box-shadow:var(--highlight-top)]"
            : "text-[var(--ink-secondary)] hover:bg-[var(--surface-elevated)]/60 hover:text-[var(--ink-primary)]"
        }`}
      >
        {active && (
          <span
            aria-hidden="true"
            className="tw-pop-in absolute left-0 top-2 bottom-2 w-[2px] rounded-r bg-[var(--accent-primary)]"
          />
        )}
        <Icon
          className={`h-4 w-4 shrink-0 transition-colors duration-[var(--motion-fast)] ${
            active ? "text-[var(--accent-primary)]" : "text-[var(--ink-muted)]"
          }`}
          strokeWidth={1.5}
        />
        <span className="min-w-0 flex-1 truncate">{item.label}</span>
        {showCompatIssue && compatIssue && (
          <span title={compatIssue.shortText} className="inline-flex shrink-0 items-center">
            <AlertTriangle
              aria-label={compatIssue.shortText}
              className={`h-3.5 w-3.5 ${
                compatIssue.tone === "Bad"
                  ? "text-[var(--status-bad)]"
                  : "text-[var(--status-warn)]"
              }`}
              strokeWidth={1.75}
            />
          </span>
        )}
        {showCompatOk && (
          <span
            aria-hidden="true"
            title="แพตช์ใช้ร่วมพร้อมใช้งาน"
            className="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--status-ok)]"
          />
        )}
        {hasPending && (
          <span
            aria-hidden="true"
            title="มีการปรับแต่งรอติดตั้ง"
            className="tw-pulse-once h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--accent-primary)]"
          />
        )}
      </button>
    );
  };

  return (
    <div className="flex h-full w-full overflow-hidden bg-[var(--surface-canvas)] text-[var(--ink-primary)]">
      {/* Left Navigation Sidebar */}
      <aside className="flex w-64 shrink-0 flex-col border-r border-[var(--border-subtle)] bg-[var(--surface-sunken)]">
        <div className="border-b border-[var(--border-subtle)] px-4 py-3.5">
          <div className="flex items-center gap-2.5">
            <MedallionGlyph />
            <div className="min-w-0">
              <div className="truncate text-panel font-semibold leading-tight text-[var(--ink-primary)]">
                {appInfo?.name ?? "ThaiW3Setup"}
              </div>
              <div className="mt-0.5 font-mono text-xs text-[var(--ink-muted)]">
                v{appInfo?.version ?? "0.7.0"}
              </div>
            </div>
          </div>
        </div>

        <nav aria-label="เมนูหลัก" className="flex-1 overflow-y-auto px-2.5 py-3">
          <div className="space-y-1">
            {renderNavButton({ id: "install", label: "หน้าหลัก", icon: Home })}
          </div>

          <div className="mt-5 mb-1.5 px-3 text-xs font-medium text-[var(--ink-muted)]">
            ปรับแต่ง
          </div>
          <div className="space-y-1">
            {CUSTOMIZE_ITEMS.map(renderNavButton)}
          </div>

          <div className="mt-5 mb-1.5 px-3 text-xs font-medium text-[var(--ink-muted)]">
            เครื่องมือ
          </div>
          <div className="space-y-1">
            {TOOL_ITEMS.map(renderNavButton)}
          </div>
        </nav>

        {/* Quiet Utility Footer */}
        <div className="border-t border-[var(--border-subtle)] p-2.5 space-y-1">
          <Button
            variant="ghost"
            size="sm"
            className="w-full justify-start"
            onClick={onOpenSurvey}
          >
            <ClipboardList className="h-4 w-4 text-[var(--ink-muted)]" strokeWidth={1.5} />
            <span className="flex-1 text-left">แบบสอบถาม</span>
            {showSurveyDot && (
              <span
                aria-label="ยังไม่ได้ตอบแบบสอบถาม"
                className="h-1.5 w-1.5 rounded-full bg-[var(--accent-primary)]"
              />
            )}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            className="w-full justify-start"
            onClick={onOpenReport}
          >
            <Bug className="h-4 w-4 text-[var(--ink-muted)]" strokeWidth={1.5} />
            แจ้งปัญหา
          </Button>
          <div className="grid grid-cols-2 gap-1">
            <Button
              variant="ghost"
              size="sm"
              className="relative justify-start px-2"
              onClick={onOpenUpdateDialog}
            >
              <RefreshCw className="h-4 w-4 shrink-0 text-[var(--ink-muted)]" strokeWidth={1.5} />
              <span>อัปเดต</span>
              {updateInfo?.updateAvailable && (
                <span
                  aria-label="มีเวอร์ชันใหม่"
                  className="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--accent-primary)]"
                />
              )}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              className="justify-start px-2"
              onClick={onOpenAbout}
            >
              <Info className="h-4 w-4 shrink-0 text-[var(--ink-muted)]" strokeWidth={1.5} />
              <span>เกี่ยวกับ</span>
            </Button>
          </div>
        </div>
      </aside>

      {/* Main Content Area */}
      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        {/* Compact Top Page Header */}
        <header className="flex min-h-15 shrink-0 items-center justify-between gap-4 border-b border-[var(--border-subtle)] bg-[var(--surface-canvas)] px-6 py-2">
          <h1 className="m-0 truncate text-lg font-semibold text-[var(--ink-primary)]">
            {PAGE_TITLES[activeTab]}
          </h1>

          <PopoverMenu
            align="end"
            placement="bottom"
            widthClass="w-96"
            triggerAriaLabel="เลือกโฟลเดอร์เกมและเปิดโฟลเดอร์ mods"
            triggerClassName="inline-flex min-h-9 max-w-[400px] items-center gap-2 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-panel)] px-3 py-1 text-helper text-[var(--ink-primary)] transition-colors duration-[var(--motion-fast)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-elevated)] cursor-pointer"
            trigger={(open) => (
              <>
                <span aria-hidden="true" className={`h-1.5 w-1.5 shrink-0 rounded-full ${gamePillDot}`} />
                <span className="truncate">{gamePillText}</span>
                <ChevronDown
                  className={`h-4 w-4 shrink-0 text-[var(--ink-muted)] transition-transform duration-[var(--motion-fast)] ease-[var(--ease-out)] ${
                    open ? "rotate-180" : ""
                  }`}
                  strokeWidth={1.5}
                />
              </>
            )}
            header={
              <div>
                <div className="text-xs font-medium text-[var(--ink-muted)]">โฟลเดอร์เกมปัจจุบัน</div>
                <div className="mt-0.5 font-mono text-xs break-words [overflow-wrap:anywhere] text-[var(--ink-secondary)]">
                  {gamePath || "ยังไม่ได้เลือกโฟลเดอร์เกม"}
                </div>
              </div>
            }
            items={gameMenuItems}
          />
        </header>

        {/* Scrollable Screen Canvas */}
        <main
          className={
            activeTab === "search"
              ? "flex min-h-0 flex-1 flex-col overflow-hidden px-6 py-5"
              : "min-h-0 flex-1 overflow-y-auto px-6 py-5"
          }
        >
          {showUpdateBanner && updateInfo?.release && (
            <div className="mb-4 shrink-0 flex items-center justify-between gap-3 rounded-[var(--radius-panel)] border border-[var(--accent-primary)]/35 bg-[var(--accent-tint)] px-4 py-2.5 text-helper">
              <span>
                มีเวอร์ชันใหม่ <strong>v{updateInfo.release.version}</strong> พร้อมใช้งาน (เครื่องนี้ใช้ v{updateInfo.currentVersion})
              </span>
              <div className="flex items-center gap-2 shrink-0">
                <Button size="sm" variant="primary" onClick={onOpenUpdateDialog}>
                  อัปเดต / ดูรายละเอียด
                </Button>
                <button
                  type="button"
                  onClick={onDismissUpdate}
                  aria-label="ซ่อนแถบแจ้งเตือน"
                  className="rounded-[var(--radius-tag)] p-1 text-[var(--ink-muted)] hover:bg-[var(--surface-elevated)] hover:text-[var(--ink-primary)] cursor-pointer"
                >
                  <X className="h-4 w-4" strokeWidth={1.5} />
                </button>
              </div>
            </div>
          )}

          {children}
        </main>

        {/* Contextual Bottom Bar: Only shown when busy OR when user edited settings outside Home */}
        {showFooter && (
          <footer className="tw-slide-up shrink-0 border-t border-[var(--border-subtle)] bg-[var(--surface-panel)] px-6 py-3">
            {busy ? (
              <div className="space-y-2">
                <ProgressBar value={progress} active />
                <div className="flex items-center justify-between gap-3">
                  <div className="flex min-w-0 items-center gap-2.5">
                    <span className="shrink-0 font-mono text-xs font-medium text-[var(--accent-primary)] tabular-nums">
                      {Math.round(Math.max(0, Math.min(1, progress)) * 100)}%
                    </span>
                    <span
                      key={statusMessage}
                      className="tw-screen-enter truncate text-helper text-[var(--ink-secondary)]"
                      title={statusMessage}
                    >
                      {statusMessage || "กำลังดำเนินการ..."}
                    </span>
                  </div>
                  <Button size="sm" variant="danger" onClick={onCancel}>
                    <Square className="h-4 w-4" strokeWidth={1.5} />
                    ยกเลิก
                  </Button>
                </div>
              </div>
            ) : (
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-2.5 min-w-0 text-helper">
                  <span
                    key={pendingChanges.join("|")}
                    aria-hidden="true"
                    className="tw-pulse-once h-2 w-2 shrink-0 rounded-full bg-[var(--accent-primary)]"
                  />
                  <span className="truncate text-[var(--ink-primary)]">
                    {pendingChanges.length > 0
                      ? `มีการปรับแต่งที่ยังไม่ได้ติดตั้ง: ${pendingChanges.join(", ")}`
                      : "พร้อมติดตั้งภาษาไทยตามค่าที่ปรับแต่งไว้"}
                  </span>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  {canDiscardChanges && onDiscardChanges && (
                    <Button size="sm" variant="ghost" onClick={onDiscardChanges}>
                      ยกเลิกการแก้ไข
                    </Button>
                  )}
                  <Button size="md" variant="primary" onClick={onInstall}>
                    ติดตั้งการตั้งค่านี้เลย
                  </Button>
                </div>
              </div>
            )}
          </footer>
        )}
      </div>
    </div>
  );
}
