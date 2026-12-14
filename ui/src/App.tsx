import { useCallback, useEffect, useRef, useState } from "react";
import { CheckCircle2 } from "lucide-react";
import gameLanguageThaiImg from "./assets/game_language_thai.jpg";
import { Banner, Button, Dialog, ToastHost, type ToastItem, type Tone } from "./design/primitives";
import { useAppInfo } from "./hooks/useAppInfo";
import { useOperation } from "./hooks/useOperation";
import { useSurvey } from "./hooks/useSurvey";
import { useUpdateCheck } from "./hooks/useUpdateCheck";
import { useWorkspace } from "./hooks/useWorkspace";
import { AppShell } from "./layouts/AppShell";
import {
  checkCoverage,
  exportCompatPatch,
  exportMod,
  installMod,
  openFolder,
  pickDirectory,
  precheckInstallConflicts,
  uninstallMod,
} from "./lib/ipc";
import {
  DEFAULT_SUBTITLE_STYLE_OPTIONS,
  getPendingChangeLabels,
  isHudCustomized,
} from "./lib/optionsDiff";
import type { InstallDecisions, InstallOptions, InstallReport, NavTab } from "./lib/types";
import { AboutDialog } from "./modals/AboutDialog";
import { ConfirmDialog } from "./modals/ConfirmDialog";
import { LogoWipDialog } from "./modals/LogoWipDialog";
import { ReportDialog } from "./modals/ReportDialog";
import { SurveyDialog } from "./modals/SurveyDialog";
import { UpdateDialog } from "./modals/UpdateDialog";
import { CompatPatchesScreen } from "./screens/CompatPatchesScreen";
import { CustomSheetsScreen } from "./screens/CustomSheetsScreen";
import { HudLayoutScreen } from "./screens/HudLayoutScreen";
import { InGamePreviewScreen } from "./screens/InGamePreviewScreen";
import { InstallScreen } from "./screens/InstallScreen";
import { ProfilesScreen } from "./screens/ProfilesScreen";
import { SearchScreen } from "./screens/SearchScreen";
import { SubtitleScreen } from "./screens/SubtitleScreen";

export function App() {
  const appInfo = useAppInfo();
  const ws = useWorkspace();
  const op = useOperation();
  const upd = useUpdateCheck();
  const survey = useSurvey();

  const [activeTab, setActiveTab] = useState<NavTab>("install");
  const [dismissedUpdate, setDismissedUpdate] = useState(false);
  const [hasSessionEdits, setHasSessionEdits] = useState(false);
  const [coverageReport, setCoverageReport] = useState<InstallReport | null>(null);
  const [resultModal, setResultModal] = useState<{ title: string; report: InstallReport } | null>(null);
  const [reportOpen, setReportOpen] = useState(false);
  const [updateOpen, setUpdateOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [logoWipOpen, setLogoWipOpen] = useState(false);
  const [surveyOpen, setSurveyOpen] = useState(false);
  const autoOpenedSurveyRef = useRef(false);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const toastTimersRef = useRef<Record<string, number>>({});
  const [confirmState, setConfirmState] = useState<{
    title: string;
    message: string;
    confirmLabel?: string;
    danger?: boolean;
    onConfirm: () => void;
  } | null>(null);

  const dismissToast = useCallback((id: string) => {
    const timer = toastTimersRef.current[id];
    if (timer !== undefined) {
      window.clearTimeout(timer);
      delete toastTimersRef.current[id];
    }
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const scheduleToastTimer = useCallback(
    (id: string) => {
      const existing = toastTimersRef.current[id];
      if (existing !== undefined) window.clearTimeout(existing);
      toastTimersRef.current[id] = window.setTimeout(() => {
        dismissToast(id);
      }, 3200);
    },
    [dismissToast],
  );

  const pushToast = useCallback(
    (message: string, tone: Tone = "neutral") => {
      const id = `t_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`;
      setToasts((prev) => [...prev.slice(-2), { id, message, tone }]);
      scheduleToastTimer(id);
    },
    [scheduleToastTimer],
  );

  const handleToastPauseChange = useCallback(
    (id: string, paused: boolean) => {
      if (paused) {
        const timer = toastTimersRef.current[id];
        if (timer !== undefined) {
          window.clearTimeout(timer);
          delete toastTimersRef.current[id];
        }
      } else {
        scheduleToastTimer(id);
      }
    },
    [scheduleToastTimer],
  );

  useEffect(() => {
    return () => {
      Object.values(toastTimersRef.current).forEach((t) => window.clearTimeout(t));
    };
  }, []);

  // Auto-select Xbox "en" slot on first-time setup when an Xbox game store is detected
  const currentStore = ws.currentGame?.store ?? "";
  const isInstalled = Boolean(ws.status?.installed);
  const currentSlot = ws.options?.slot;
  useEffect(() => {
    if (
      ws.ready &&
      ws.options &&
      ws.status !== null &&
      !isInstalled &&
      currentStore.toLowerCase().includes("xbox") &&
      currentSlot === "tr"
    ) {
      ws.updateOptions({ slot: "en" });
    }
  }, [ws.ready, ws.status, isInstalled, currentStore, currentSlot]); // eslint-disable-line react-hooks/exhaustive-deps

  const anyModalOpen = Boolean(
    reportOpen || updateOpen || aboutOpen || logoWipOpen || surveyOpen || confirmState || resultModal,
  );

  // Open the one-time survey popup once workspace is ready if user has neither seen nor voted
  useEffect(() => {
    if (
      ws.ready &&
      survey.state?.shouldAutoPopup &&
      !anyModalOpen &&
      !autoOpenedSurveyRef.current
    ) {
      autoOpenedSurveyRef.current = true;
      setSurveyOpen(true);
    }
  }, [ws.ready, survey.state?.shouldAutoPopup, anyModalOpen]);

  const handleOpenUpdateDialog = useCallback(() => {
    setUpdateOpen(true);
    if (!upd.checking && (!upd.info?.updateAvailable || upd.error)) {
      void upd.check();
    }
  }, [upd.checking, upd.info?.updateAvailable, upd.error, upd.check]);

  if (!ws.ready || !ws.options) {
    return (
      <div className="flex h-full items-center justify-center bg-[var(--surface-canvas)] text-helper text-[var(--ink-secondary)]">
        กำลังเตรียมข้อมูล ThaiW3Setup...
      </div>
    );
  }

  const opts = ws.options;
  const pendingChanges = getPendingChangeLabels(opts, ws.status?.options ?? null);
  const hudCustomized = isHudCustomized(opts);
  const canDiscardChanges = Boolean(ws.status?.installed && ws.status.options && pendingChanges.length > 0);

  const handleCloseSurvey = () => {
    setSurveyOpen(false);
    if (survey.state && !survey.state.seen) {
      void survey.markSeen();
    }
  };

  const handleOpenSurvey = () => {
    survey.clearError();
    setSurveyOpen(true);
    void survey.refresh();
  };
  const footerVisible =
    op.busy ||
    (activeTab !== "install" &&
      Boolean(ws.currentGame?.supported) &&
      (pendingChanges.length > 0 || (!isInstalled && hasSessionEdits)));

  const handleUpdateOptions = (patch: Partial<InstallOptions>) => {
    ws.updateOptions(patch);
    setHasSessionEdits(true);
  };

  const handleApplyProfile = (next: InstallOptions) => {
    ws.setOptionsFull(next);
    setHasSessionEdits(true);
  };

  const handleDiscardChanges = () => {
    if (!ws.status?.options) return;
    ws.setOptionsFull({ ...ws.status.options, thai_logo: opts.thai_logo });
    setHasSessionEdits(false);
    pushToast("ยกเลิกการปรับแต่งที่ยังไม่ติดตั้งแล้ว", "neutral");
  };

  const handleBrowseGame = async () => {
    const dir = await pickDirectory("เลือกโฟลเดอร์เกม The Witcher 3", opts.game_path);
    if (dir) {
      await ws.selectGamePath(dir);
    }
  };

  const handleOpenMods = () => {
    if (!ws.currentGame?.path) return;
    const base = ws.currentGame.path.replace(/[\\/]+$/, "");
    const sep = base.includes("\\") ? "\\" : "/";
    void openFolder(`${base}${sep}mods`);
  };

  const executeInstall = async (decisions: InstallDecisions) => {
    const rep = await op.run("กำลังติดตั้งภาษาไทย...", (onProgress) =>
      installMod(opts, false, decisions, onProgress),
    );
    if (rep) {
      setCoverageReport(rep);
      setHasSessionEdits(false);
      setResultModal({ title: "ติดตั้งเสร็จแล้ว", report: rep });
      await ws.refreshStatus();
    }
  };

  const handleInstallClick = async () => {
    const pre = await precheckInstallConflicts(opts);
    const warnings: string[] = [];
    if (pre.legacyMods.length) {
      warnings.push(`• พบม็อดไทยเก่าของ w3tu (${pre.legacyMods.join(", ")}) — แนะนำให้ลบออก`);
    }
    if (pre.renamedMods.length) {
      warnings.push(`• พบโฟลเดอร์ม็อดไทยที่ถูกเปลี่ยนชื่อ (${pre.renamedMods.join(", ")}) — แนะนำให้ลบออก`);
    }
    if (pre.foreignMods.length) {
      warnings.push(`• พบม็อดภาษาไทยจากที่อื่น (${pre.foreignMods.join(", ")}) — จะย้ายไปไว้ใน mods_disabled`);
    }
    const compatKeys = Object.keys(pre.compatConflicts);
    if (compatKeys.length) {
      warnings.push(`• พบแพตช์อื่นสำหรับ ${compatKeys.join(", ")} อยู่แล้ว — ต้องการให้เขียนทับด้วยแพตช์ใหม่หรือไม่`);
    }

    if (warnings.length > 0) {
      setConfirmState({
        title: "ตรวจพบม็อดที่อาจขัดแย้งก่อนติดตั้ง",
        confirmLabel: "จัดการและติดตั้งต่อ",
        message: `${warnings.join("\n")}\n\nต้องการให้โปรแกรมจัดการม็อดเหล่านี้อัตโนมัติแล้วดำเนินการติดตั้งต่อหรือไม่?`,
        onConfirm: () =>
          void executeInstall({
            removeLegacy: true,
            removeRenamed: true,
            disableForeign: true,
            compatOverwriteKeys: compatKeys,
          }),
      });
      return;
    }

    await executeInstall({
      removeLegacy: true,
      removeRenamed: true,
      disableForeign: true,
    });
  };

  const handleExport = async (zip: boolean) => {
    const outDir = await pickDirectory(
      zip ? "เลือกโฟลเดอร์สำหรับบันทึก ThaiW3_mods.zip" : "เลือกโฟลเดอร์สำหรับบันทึก ThaiW3_mods",
    );
    if (!outDir) return;
    const rep = await op.run(zip ? "กำลังสร้างไฟล์ zip..." : "กำลังสร้างไฟล์...", (onProgress) =>
      exportMod(opts, outDir, zip, false, onProgress),
    );
    if (rep) {
      setCoverageReport(rep);
      setResultModal({
        title: zip ? "สร้างไฟล์ zip เสร็จแล้ว" : "สร้างไฟล์เสร็จแล้ว",
        report: rep,
      });
    }
  };

  const handleUninstallClick = () => {
    setConfirmState({
      title: "ยืนยันการถอนการติดตั้งภาษาไทย",
      confirmLabel: "ถอนการติดตั้ง",
      danger: true,
      message: `ต้องการลบโฟลเดอร์ม็อดภาษาไทย (modThai*) ออกจาก\n${ws.currentGame?.path ?? opts.game_path}\nหรือไม่?`,
      onConfirm: async () => {
        const removed = await op.run("กำลังถอนการติดตั้ง...", async () =>
          uninstallMod(opts.game_path),
        );
        if (removed) {
          await ws.refreshStatus();
          pushToast("ถอนการติดตั้งภาษาไทยเรียบร้อยแล้ว", "ok");
        }
      },
    });
  };

  const handleRequestResetAll = () => {
    setConfirmState({
      title: "ยืนยันการคืนค่าเริ่มต้นทั้งหมด",
      confirmLabel: "คืนค่าเริ่มต้น",
      danger: true,
      message:
        "ต้องการล้างการตั้งค่าฟอนต์ สี ตำแหน่ง HUD ชีตคำแปลเสริม และแพตช์ใช้ร่วมทั้งหมดกลับเป็นค่าเริ่มต้นหรือไม่?\n(โปรไฟล์ที่บันทึกไว้จะไม่ถูกลบ)",
      onConfirm: async () => {
        await ws.resetAllOptions();
        setHasSessionEdits(false);
        pushToast("คืนค่าการตั้งค่าเริ่มต้นทั้งหมดแล้ว", "neutral");
      },
    });
  };

  const handleCheckCoverage = async () => {
    const rep = await op.run("กำลังเช็คคำแปลล่าสุด...", (onProgress) =>
      checkCoverage(opts, onProgress),
    );
    if (rep) {
      setCoverageReport(rep);
      const pct = ((rep.translated / Math.max(1, rep.total)) * 100).toFixed(2);
      pushToast(
        `อัปเดตสถานะล่าสุด: แปลแล้ว ${pct}% (${rep.translated.toLocaleString()} ข้อความ)`,
        "ok",
      );
    }
  };

  const handleExportCompat = async (key: string, outDir: string, source?: string) => {
    const rep = await op.run("กำลังสร้างไฟล์ zip แพตช์...", (onProgress) =>
      exportCompatPatch(opts, key, outDir, source, onProgress),
    );
    if (rep) {
      setResultModal({ title: "สร้างไฟล์ zip แพตช์เสร็จแล้ว", report: rep });
    }
  };

  return (
    <>
      <AppShell
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        appInfo={appInfo}
        games={ws.games}
        gamePath={opts.game_path}
        currentGame={ws.currentGame}
        installed={isInstalled}
        hudCustomized={hudCustomized}
        pendingChanges={pendingChanges}
        hasSessionEdits={hasSessionEdits}
        compatStatuses={ws.compatStatuses}
        updateInfo={upd.info}
        dismissedUpdate={dismissedUpdate}
        busy={op.busy}
        progress={op.progress}
        statusMessage={op.message}
        onSelectGamePath={(p) => void ws.selectGamePath(p)}
        onBrowseGame={() => void handleBrowseGame()}
        onOpenModsFolder={handleOpenMods}
        onDismissUpdate={() => setDismissedUpdate(true)}
        onOpenUpdateDialog={handleOpenUpdateDialog}
        onInstall={() => void handleInstallClick()}
        canDiscardChanges={canDiscardChanges}
        onDiscardChanges={handleDiscardChanges}
        onCancel={() => void op.cancel()}
        onOpenReport={() => setReportOpen(true)}
        onOpenAbout={() => setAboutOpen(true)}
        showSurveyDot={Boolean(
          survey.state?.configured && survey.state.isOpen && !survey.state.myChoice,
        )}
        onOpenSurvey={handleOpenSurvey}
      >
        {op.lastError && (
          <div className="mx-auto mb-4 shrink-0 max-w-5xl">
            <Banner
              tone="bad"
              title="เกิดข้อผิดพลาดในการดำเนินการ"
              action={
                <div className="flex items-center gap-2">
                  <Button size="sm" variant="secondary" onClick={() => setReportOpen(true)}>
                    ส่งรายงาน
                  </Button>
                  <Button size="sm" variant="ghost" onClick={op.clearError}>
                    ปิด
                  </Button>
                </div>
              }
            >
              {op.lastError}
            </Banner>
          </div>
        )}

        <div
          key={activeTab}
          className={
            activeTab === "search"
              ? "tw-screen-enter flex min-h-0 flex-1 flex-col"
              : "tw-screen-enter"
          }
        >
          {activeTab === "install" && (
            <InstallScreen
              options={opts}
              currentGame={ws.currentGame}
              games={ws.games}
              status={ws.status}
              coverageReport={coverageReport}
              fontsMeta={ws.fontsMeta}
              fontAtlas={ws.fontAtlas}
              compatStatuses={ws.compatStatuses}
              pendingChanges={pendingChanges}
              busy={op.busy}
              onUpdateOptions={handleUpdateOptions}
              onSelectGamePath={(p) => void ws.selectGamePath(p)}
              onBrowseGame={() => void handleBrowseGame()}
              onOpenModsFolder={handleOpenMods}
              onInstall={() => void handleInstallClick()}
              onExportFolder={() => void handleExport(false)}
              onExportZip={() => void handleExport(true)}
              onUninstall={handleUninstallClick}
              onCheckCoverage={() => void handleCheckCoverage()}
              onNavigateTab={setActiveTab}
              onOpenLogoWip={() => setLogoWipOpen(true)}
              onRequestResetAll={handleRequestResetAll}
            />
          )}
          {activeTab === "subtitle" && (
            <SubtitleScreen
              options={opts}
              fontsMeta={ws.fontsMeta}
              fontAtlas={ws.fontAtlas}
              busy={op.busy}
              onUpdateOptions={handleUpdateOptions}
              onResetStyle={() => handleUpdateOptions(DEFAULT_SUBTITLE_STYLE_OPTIONS)}
              onOpenPreview={() => setActiveTab("preview")}
            />
          )}
          {activeTab === "preview" && (
            <InGamePreviewScreen
              options={opts}
              fontsMeta={ws.fontsMeta}
              fontFamilies={ws.fontFamilies}
              previewAssets={ws.previewAssets}
              busy={op.busy}
              ensureFontFamily={ws.ensureFontFamily}
              onUpdateOptions={handleUpdateOptions}
              onNavigateTab={setActiveTab}
              onNotify={pushToast}
            />
          )}
          {activeTab === "hud" && (
            <HudLayoutScreen
              options={opts}
              fontsMeta={ws.fontsMeta}
              fontAtlas={ws.fontAtlas}
              onUpdateOptions={handleUpdateOptions}
            />
          )}
          {activeTab === "custom" && (
            <CustomSheetsScreen
              options={opts}
              onUpdateOptions={handleUpdateOptions}
              onNotify={pushToast}
              onRequestConfirm={setConfirmState}
            />
          )}
          {activeTab === "compat" && (
            <CompatPatchesScreen
              options={opts}
              compatMods={ws.compatMods}
              compatStatuses={ws.compatStatuses}
              busy={op.busy}
              onUpdateOptions={handleUpdateOptions}
              onExportCompatZip={(key, outDir, src) => void handleExportCompat(key, outDir, src)}
            />
          )}
          {activeTab === "search" && (
            <SearchScreen options={opts} gameSupported={Boolean(ws.currentGame?.supported)} />
          )}
          {activeTab === "profiles" && (
            <ProfilesScreen
              options={opts}
              onApplyProfile={handleApplyProfile}
              onNotify={pushToast}
              onRequestConfirm={setConfirmState}
            />
          )}
        </div>
      </AppShell>

      {!anyModalOpen && (
        <ToastHost
          toasts={toasts}
          onDismiss={dismissToast}
          onPauseChange={handleToastPauseChange}
          footerVisible={footerVisible}
        />
      )}

      <ReportDialog
        open={reportOpen}
        onClose={() => setReportOpen(false)}
        gamePath={opts.game_path}
        options={opts}
        capturedError={op.lastError}
      />

      <UpdateDialog
        open={updateOpen}
        onClose={() => setUpdateOpen(false)}
        updateInfo={upd.info}
        appInfo={appInfo}
        checking={upd.checking}
        error={upd.error}
        onCheckAgain={() => void upd.check()}
      />

      <AboutDialog open={aboutOpen} onClose={() => setAboutOpen(false)} appInfo={appInfo} />

      <LogoWipDialog open={logoWipOpen} onClose={() => setLogoWipOpen(false)} />

      <SurveyDialog
        open={surveyOpen}
        onClose={handleCloseSurvey}
        state={survey.state}
        loading={survey.loading}
        submitting={survey.submitting}
        error={survey.error}
        onSubmit={async (choice) => {
          const res = await survey.submit(choice);
          return res !== null;
        }}
        onRefresh={() => survey.refresh()}
        onClearError={survey.clearError}
      />

      {confirmState && (
        <ConfirmDialog
          open={true}
          title={confirmState.title}
          message={confirmState.message}
          confirmLabel={confirmState.confirmLabel}
          danger={confirmState.danger}
          onConfirm={confirmState.onConfirm}
          onClose={() => setConfirmState(null)}
        />
      )}

      {resultModal && (
        <Dialog
          open={true}
          onClose={() => setResultModal(null)}
          title={resultModal.title}
          footer={
            <>
              {resultModal.report.output && (
                <Button
                  variant="secondary"
                  onClick={() => void openFolder(resultModal.report.output)}
                >
                  เปิดตำแหน่งไฟล์
                </Button>
              )}
              <Button variant="primary" onClick={() => setResultModal(null)}>
                ตกลง
              </Button>
            </>
          }
        >
          <div className="space-y-4 text-helper text-[var(--ink-secondary)]">
            {resultModal.report.total > 0 && (
              <p className="m-0 flex items-center gap-2 text-sm text-[var(--ink-primary)] tabular-nums">
                <CheckCircle2
                  aria-hidden="true"
                  className="tw-pop-in h-4 w-4 shrink-0 text-[var(--status-ok)]"
                  strokeWidth={1.75}
                />
                <span>
                  แปลแล้ว{" "}
                  <strong>
                    {((resultModal.report.translated / resultModal.report.total) * 100).toFixed(2)}%
                  </strong>{" "}
                  ({resultModal.report.translated.toLocaleString()} /{" "}
                  {resultModal.report.total.toLocaleString()} ข้อความ)
                </span>
              </p>
            )}

            <div className="space-y-1">
              {resultModal.report.source && (
                <p className="m-0">
                  แหล่งคำแปล: {resultModal.report.source}{" "}
                  {resultModal.report.fetched ? `(${resultModal.report.fetched})` : ""}
                </p>
              )}
              {resultModal.report.output && (
                <p className="m-0 font-mono text-xs break-all text-[var(--ink-primary)]">
                  {resultModal.report.output}
                </p>
              )}
              {resultModal.report.mods.length > 0 && (
                <p className="m-0">โฟลเดอร์ม็อด: {resultModal.report.mods.join(", ")}</p>
              )}
            </div>

            {resultModal.report.warnings.length > 0 && (
              <Banner tone="warn" title="ข้อควรทราบ">
                <ul className="my-1 list-disc pl-4 space-y-0.5">
                  {resultModal.report.warnings.map((w, i) => (
                    <li key={i}>{w}</li>
                  ))}
                </ul>
              </Banner>
            )}

            <div className="rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] p-3.5 space-y-2.5">
              <div className="text-sm font-medium text-[var(--ink-primary)]">
                ขั้นตอนถัดไป: เปิดภาษาไทยในเกม
              </div>
              <p className="m-0 text-xs text-[var(--ink-secondary)]">
                {opts.slot === "en"
                  ? "เข้าเกม > ตั้งค่า (Options) > ภาษา (Language) > เลือกข้อความเป็น English"
                  : 'เข้าเกม > Options > Language > เลือกข้อความเป็น "ไทย" (อยู่ตำแหน่งภาษา Turkish เดิม)'}
              </p>

              {!opts.hide_done_notice_v2 && opts.slot !== "en" && (
                <img
                  src={gameLanguageThaiImg}
                  alt="ตัวอย่างการเลือกภาษาไทยในเมนูตั้งค่าเกม The Witcher 3"
                  className="w-full rounded-[var(--radius-tag)] border border-[var(--border-subtle)]"
                />
              )}

              <label className="flex items-center gap-2 text-xs text-[var(--ink-muted)] cursor-pointer">
                <input
                  type="checkbox"
                  checked={opts.hide_done_notice_v2}
                  onChange={(e) => ws.updateOptions({ hide_done_notice_v2: e.target.checked })}
                  className="h-3.5 w-3.5 accent-[var(--accent-primary)]"
                />
                <span>ไม่ต้องแสดงภาพวิธีตั้งค่าอีก</span>
              </label>
            </div>
          </div>
        </Dialog>
      )}
    </>
  );
}
