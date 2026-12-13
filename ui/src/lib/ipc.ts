import { Channel, invoke } from "@tauri-apps/api/core";
import { open as dialogOpen } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";

import { mockIpc } from "../mocks/mockIpc";
import type {
  AppInfo,
  AttachmentDto,
  CompatModDto,
  CustomSheetConfig,
  FontAtlas,
  FontFamilyAtlas,
  FontMixConfig,
  FontsMeta,
  GameInfo,
  InstallDecisions,
  InstallOptions,
  InstallPrecheck,
  InstallReport,
  InstallStatus,
  PatchStatusDto,
  PreviewAssetsMeta,
  ProgressEvent,
  QuickFixHint,
  ReportCategory,
  SearchFilter,
  SearchPage,
  SettingsProfile,
  SheetStats,
  SurveyChoice,
  SurveyState,
  UpdateCheckInfo,
  ValidationResult,
} from "./types";

export function isTauriRuntime(): boolean {
  return (
    import.meta.env.VITE_MOCK_IPC !== "1" &&
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in window
  );
}

function makeChannel(onProgress?: (ev: ProgressEvent) => void): Channel<ProgressEvent> {
  const ch = new Channel<ProgressEvent>();
  if (onProgress) {
    ch.onmessage = onProgress;
  }
  return ch;
}

export async function getAppInfo(): Promise<AppInfo> {
  if (!isTauriRuntime()) return mockIpc.getAppInfo();
  return invoke<AppInfo>("get_app_info");
}

export async function detectGames(): Promise<GameInfo[]> {
  if (!isTauriRuntime()) return mockIpc.detectGames();
  return invoke<GameInfo[]>("detect_games");
}

export async function identifyGame(path: string, store?: string): Promise<GameInfo> {
  if (!isTauriRuntime()) return mockIpc.identifyGame(path, store);
  return invoke<GameInfo>("identify_game", { path, store });
}

export async function getInstallStatus(gamePath: string): Promise<InstallStatus> {
  if (!isTauriRuntime()) return mockIpc.getInstallStatus();
  return invoke<InstallStatus>("get_install_status", { gamePath });
}

export async function loadOptions(): Promise<InstallOptions> {
  if (!isTauriRuntime()) return mockIpc.loadOptions();
  return invoke<InstallOptions>("load_options");
}

export async function saveOptions(opts: InstallOptions): Promise<void> {
  if (!isTauriRuntime()) return mockIpc.saveOptions(opts);
  return invoke("save_options", { opts });
}

export async function resetOptions(): Promise<InstallOptions> {
  if (!isTauriRuntime()) return mockIpc.resetOptions();
  return invoke<InstallOptions>("reset_options");
}

export async function listProfiles(): Promise<SettingsProfile[]> {
  if (!isTauriRuntime()) return mockIpc.listProfiles();
  return invoke<SettingsProfile[]>("list_profiles");
}

export async function saveProfile(
  id: string | null,
  name: string,
  opts: InstallOptions,
): Promise<SettingsProfile[]> {
  if (!isTauriRuntime()) return mockIpc.saveProfile(id, name, opts);
  return invoke<SettingsProfile[]>("save_profile", { id, name, opts });
}

export async function deleteProfile(id: string): Promise<SettingsProfile[]> {
  if (!isTauriRuntime()) return mockIpc.deleteProfile(id);
  return invoke<SettingsProfile[]>("delete_profile", { id });
}

export async function getFontsInfo(): Promise<FontsMeta> {
  if (!isTauriRuntime()) return mockIpc.getFontsInfo();
  return invoke<FontsMeta>("get_fonts_info");
}

export async function getFontGlyphs(font: string): Promise<FontAtlas> {
  if (!isTauriRuntime()) return mockIpc.getFontGlyphs(font);
  return invoke<FontAtlas>("get_font_glyphs", { font });
}

export async function getFontFamilyGlyphs(font: string): Promise<FontFamilyAtlas> {
  if (!isTauriRuntime()) return mockIpc.getFontFamilyGlyphs(font);
  return invoke<FontFamilyAtlas>("get_font_family_glyphs", { font });
}

export async function getPreviewScenesAssets(): Promise<PreviewAssetsMeta> {
  if (!isTauriRuntime()) return mockIpc.getPreviewScenesAssets();
  return invoke<PreviewAssetsMeta>("get_preview_scenes_assets");
}

export async function listCompatMods(): Promise<CompatModDto[]> {
  if (!isTauriRuntime()) return mockIpc.listCompatMods();
  return invoke<CompatModDto[]>("list_compat_mods");
}

export async function getCompatStatus(
  gamePath: string,
  font?: string,
  fontMix?: FontMixConfig,
): Promise<PatchStatusDto[]> {
  if (!isTauriRuntime()) return mockIpc.getCompatStatus();
  return invoke<PatchStatusDto[]>("get_compat_status", { gamePath, font, fontMix });
}

export async function listCustomSheetsStats(sheets: CustomSheetConfig[]): Promise<SheetStats[]> {
  if (!isTauriRuntime()) return mockIpc.listCustomSheetsStats(sheets);
  return invoke<SheetStats[]>("list_custom_sheets_stats", { sheets });
}

export async function addCustomSheet(
  urlOrId: string,
  name: string,
  tab: string,
): Promise<CustomSheetConfig> {
  if (!isTauriRuntime()) return mockIpc.addCustomSheet(urlOrId, name, tab);
  return invoke<CustomSheetConfig>("add_custom_sheet", { urlOrId, name, tab });
}

export async function precheckInstallConflicts(opts: InstallOptions): Promise<InstallPrecheck> {
  if (!isTauriRuntime()) return mockIpc.precheckInstallConflicts();
  return invoke<InstallPrecheck>("precheck_install_conflicts", { opts });
}

export async function installMod(
  opts: InstallOptions,
  forceDownload: boolean,
  decisions?: InstallDecisions,
  onProgress?: (ev: ProgressEvent) => void,
): Promise<InstallReport> {
  if (!isTauriRuntime()) return mockIpc.installMod(opts, forceDownload, decisions, onProgress);
  return invoke<InstallReport>("install_mod", {
    opts,
    forceDownload,
    decisions,
    onProgress: makeChannel(onProgress),
  });
}

export async function exportMod(
  opts: InstallOptions,
  outDir: string,
  zip: boolean,
  forceDownload: boolean,
  onProgress?: (ev: ProgressEvent) => void,
): Promise<InstallReport> {
  if (!isTauriRuntime()) return mockIpc.exportMod(opts, outDir, zip, forceDownload, onProgress);
  return invoke<InstallReport>("export_mod", {
    opts,
    outDir,
    zip,
    forceDownload,
    onProgress: makeChannel(onProgress),
  });
}

export async function exportCompatPatch(
  opts: InstallOptions,
  key: string,
  outDir: string,
  source?: string,
  onProgress?: (ev: ProgressEvent) => void,
): Promise<InstallReport> {
  if (!isTauriRuntime()) return mockIpc.exportCompatPatch(opts, key, outDir);
  return invoke<InstallReport>("export_compat_patch", {
    opts,
    key,
    outDir,
    source: source || null,
    onProgress: makeChannel(onProgress),
  });
}

export async function uninstallMod(gamePath: string): Promise<string[]> {
  if (!isTauriRuntime()) return mockIpc.uninstallMod();
  return invoke<string[]>("uninstall_mod", { gamePath });
}

export async function checkCoverage(
  opts: InstallOptions,
  onProgress?: (ev: ProgressEvent) => void,
): Promise<InstallReport> {
  if (!isTauriRuntime()) return mockIpc.checkCoverage(opts, onProgress);
  return invoke<InstallReport>("check_coverage", { opts, onProgress: makeChannel(onProgress) });
}

export async function cancelOperation(): Promise<boolean> {
  if (!isTauriRuntime()) return mockIpc.cancelOperation();
  return invoke<boolean>("cancel_operation");
}

export async function openFolder(path: string): Promise<void> {
  if (!isTauriRuntime()) return mockIpc.openFolder();
  return invoke("open_folder", { path });
}

export async function openExternalUrl(url: string): Promise<void> {
  if (!isTauriRuntime()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  await openUrl(url);
}

export async function pickDirectory(title: string, defaultPath?: string): Promise<string | null> {
  if (!isTauriRuntime()) {
    return window.prompt(title, defaultPath || "") || null;
  }
  const picked = await dialogOpen({ directory: true, title, defaultPath });
  return typeof picked === "string" ? picked : null;
}

export async function pickFile(
  title: string,
  extensions?: string[],
): Promise<string | null> {
  if (!isTauriRuntime()) {
    return window.prompt(title, "") || null;
  }
  const picked = await dialogOpen({
    directory: false,
    title,
    filters: extensions ? [{ name: "Files", extensions }] : undefined,
  });
  return typeof picked === "string" ? picked : null;
}

export async function buildSearchIndex(
  opts: InstallOptions,
  forceDownload: boolean,
  onProgress?: (ev: ProgressEvent) => void,
): Promise<SearchPage> {
  if (!isTauriRuntime()) return mockIpc.buildSearchIndex();
  return invoke<SearchPage>("build_search_index", {
    opts,
    forceDownload,
    onProgress: makeChannel(onProgress),
  });
}

export async function queryTranslations(
  query: string,
  filter: SearchFilter,
  offset: number,
  limit: number,
): Promise<SearchPage> {
  if (!isTauriRuntime()) return mockIpc.queryTranslations(query, filter, offset, limit);
  return invoke<SearchPage>("query_translations", { query, filter, offset, limit });
}

export async function getReportCategories(): Promise<ReportCategory[]> {
  if (!isTauriRuntime()) return mockIpc.getReportCategories();
  return invoke<ReportCategory[]>("get_report_categories");
}

export async function diagnoseQuickFixes(
  gamePath: string,
  slot?: string,
): Promise<QuickFixHint[]> {
  if (!isTauriRuntime()) return mockIpc.diagnoseQuickFixes();
  return invoke<QuickFixHint[]>("diagnose_quick_fixes", { gamePath, slot: slot || null });
}

export async function validateReport(
  categoryId: string,
  answers: Record<string, string>,
  note: string,
): Promise<ValidationResult> {
  if (!isTauriRuntime()) return mockIpc.validateReport(categoryId, answers, note);
  return invoke<ValidationResult>("validate_report", { categoryId, answers, note });
}

export async function collectReportDetails(
  gamePath: string,
  opts?: InstallOptions,
): Promise<string> {
  if (!isTauriRuntime()) return mockIpc.collectReportDetails();
  return invoke<string>("collect_report_details", { gamePath, opts: opts || null });
}

export async function prepareReportAttachment(
  path: string,
  existingPaths: string[],
): Promise<AttachmentDto> {
  if (!isTauriRuntime()) return mockIpc.prepareReportAttachment(path);
  return invoke<AttachmentDto>("prepare_report_attachment", { path, existingPaths });
}

export async function submitReport(args: {
  gamePath: string;
  categoryId: string;
  answers: Record<string, string>;
  note: string;
  contactKind: string;
  contactValue: string;
  capturedError: string;
  attachmentPaths: string[];
  opts?: InstallOptions;
}): Promise<string> {
  if (!isTauriRuntime()) return mockIpc.submitReport();
  return invoke<string>("submit_report", args);
}

export async function checkUpdateInfo(): Promise<UpdateCheckInfo> {
  if (!isTauriRuntime()) return mockIpc.checkUpdateInfo();
  return invoke<UpdateCheckInfo>("check_update_info");
}

export async function installAppUpdate(
  onProgress?: (ev: ProgressEvent) => void,
): Promise<void> {
  if (!isTauriRuntime()) return mockIpc.installAppUpdate();
  return invoke("install_app_update", { onProgress: makeChannel(onProgress) });
}

export async function getSurveyState(): Promise<SurveyState> {
  if (!isTauriRuntime()) return mockIpc.getSurveyState();
  return invoke<SurveyState>("get_survey_state");
}

export async function submitSurveyVote(choice: SurveyChoice): Promise<SurveyState> {
  if (!isTauriRuntime()) return mockIpc.submitSurveyVote(choice);
  return invoke<SurveyState>("submit_survey_vote", { choice });
}

export async function markSurveySeen(): Promise<void> {
  if (!isTauriRuntime()) return mockIpc.markSurveySeen();
  return invoke("mark_survey_seen");
}
