export interface AppInfo {
  name: string;
  title: string;
  version: string;
  dataDir: string;
  assetsDir: string;
  isPortable: boolean;
  isMacos: boolean;
}

export interface ProgressEvent {
  fraction: number;
  message: string;
}

export interface GameInfo {
  path: string;
  edition: string;
  store: string;
  label: string;
  supported: boolean;
  notes: string[];
  version: string;
  staleContent: string[];
  looseContent: string[];
}

export interface CustomSheetConfig {
  sheet_id: string;
  name: string;
  enabled: boolean;
  tab: string;
  gid: number | null;
  name_mode: string;
}

export type FontSlot = "base" | "dialog" | "title" | "book";

export interface FontMixConfig {
  base: string;
  dialog: string | null;
  title: string | null;
  book: string | null;
}

export interface InstallOptions {
  game_path: string;
  font: string;
  mix_fonts: boolean;
  font_dialog: string;
  font_title: string;
  font_book: string;
  mode: "thai" | "double";
  thai_first: boolean;
  inline_names: boolean;
  color1: string;
  color2: string;
  size1: number;
  size2: number;
  speaker_colors: boolean;
  speaker_color_geralt: string;
  speaker_color_ciri: string;
  speaker_color_other: string;
  show_speaker_dialog: boolean;
  show_speaker_sub: boolean;
  storybook: boolean;
  subtitle_style: boolean;
  thai_logo: boolean;
  sub_x: number;
  sub_y: number;
  sub_width: number;
  dialog_x: number;
  dialog_y: number;
  choice_x: number;
  choice_y: number;
  choice_scale: number;
  layout_bg: string;
  hide_upgrade_notice_v2: boolean;
  hide_done_notice_v2: boolean;
  slot: "tr" | "en";
  compat: string[];
  compat_sources: Record<string, string>;
  custom_sheets: CustomSheetConfig[];
  known_default_sheets: string[];
  sheet_order_migrated?: boolean;
}

export interface StepDto {
  text: string;
  states: string[];
}

export interface CompatModDto {
  key: string;
  label: string;
  prefix: string;
  patch: string;
  url: string;
  zipName: string;
  directSteps: StepDto[];
  managerSteps: StepDto[];
}

export interface PatchStatusDto {
  key: string;
  label: string;
  patchName: string;
  modPatchDefault: string;
  state: string;
  shortText: string;
  message: string;
  tone: "Ok" | "Warn" | "Bad" | "";
  parts: string[];
  ahead: string[];
  nextTitle: string;
  nextBody: string;
  nextAction: "pick" | "install" | null;
  activeDirectStep: number | null;
  activeManagerStep: number | null;
}

export interface InstallStatus {
  installed: boolean;
  version: string;
  options: InstallOptions | null;
  installedAt: string;
  percent: number;
  mods: string[];
  legacyMods: string[];
  foreignMods: string[];
  modified: string[];
  compat: PatchStatusDto[];
  gameVersion: string;
  gameUpdated: boolean;
}

export interface InstallReport {
  translated: number;
  total: number;
  source: string;
  fetched: string;
  custom: number;
  warnings: string[];
  mods: string[];
  output: string;
  compat: string[];
}

export interface FontChoice {
  key: string;
  label: string;
}

export interface FontsMeta {
  fonts: FontChoice[];
  layoutBackgrounds: string[];
  backgroundDataUrls: Record<string, string>;
}

export interface GlyphAtlasEntry {
  advance: number;
  contours: [number, number][][];
}

export interface FontAtlas {
  name: string;
  em: number;
  ascent: number;
  descent: number;
  glyphs: Record<number, GlyphAtlasEntry>;
}

export type FontWeightKind = "regular" | "bold" | "italic";

export interface FontFamilyAtlas {
  key: string;
  regular: FontAtlas;
  bold: FontAtlas | null;
  italic: FontAtlas | null;
}

export type PreviewSceneId =
  | "dialog"
  | "gameplay"
  | "bestiary"
  | "inventory"
  | "book"
  | "menu"
  | "inline_names";

export interface PreviewSceneAsset {
  id: PreviewSceneId;
  cleanDataUrl: string | null;
  refDataUrl: string | null;
}

export interface PreviewAssetsMeta {
  isDev: boolean;
  scenes: Record<PreviewSceneId, PreviewSceneAsset>;
}

export interface PreviewTextSpan {
  text: string;
  color?: string;
  weight?: FontWeightKind;
  fontSize?: number;
}

export interface PreviewRegionBox {
  id: string;
  label: string;
  fontSlot?: FontSlot;
  x: number;
  y: number;
  w: number;
  h: number;
  fontSize: number;
  weight: FontWeightKind;
  color: string;
  align: "left" | "center" | "right";
  leading: number;
  stroke: boolean;
  multiline: boolean;
  lines: PreviewTextSpan[][];
  backgroundPill?: boolean;
}

export interface CalibrationBoxOverride {
  x?: number;
  y?: number;
  w?: number;
  h?: number;
  fontSize?: number;
  leading?: number;
}

export type SceneCalibrationOverrides = Record<string, CalibrationBoxOverride>;

export interface SheetStats {
  sheetId: string;
  tab: string;
  count: number | null;
  percent: number | null;
}

export interface SettingsProfile {
  id: string;
  name: string;
  updated_at: number;
  options: InstallOptions;
}

export type SearchFilter = "all" | "translated" | "untranslated" | "overrides";

export interface SearchRow {
  id: number;
  id_hex: string;
  en: string;
  th: string;
  is_translated: boolean;
  has_override: boolean;
  keep_english: boolean;
  sheet_url?: string | null;
  sheet_label?: string | null;
  cell_ref?: string | null;
}

export interface SearchPage {
  total_rows: number;
  translated_rows: number;
  untranslated_rows: number;
  override_rows: number;
  matching_rows: number;
  rows: SearchRow[];
}

export interface ReportQuestion {
  key: string;
  label: string;
  choices: string[];
}

export interface ReportCategory {
  id: string;
  label: string;
  note_prompt: string;
  example: string;
  questions: ReportQuestion[];
}

export interface QuickFixHint {
  code: string;
  title: string;
  body: string;
}

export interface ValidationResult {
  ok: boolean;
  field: string;
  message: string;
  hint: string;
}

export interface AttachmentDto {
  path: string;
  name: string;
  contentType: string;
  sizeBytes: number;
  sizeText: string;
  isImage: boolean;
  previewDataUrl: string | null;
}

export interface ReleaseInfo {
  version: string;
  notes: string;
  download_url: string;
  page_url: string;
}

export interface UpdateCheckInfo {
  updateAvailable: boolean;
  currentVersion: string;
  isPortable: boolean;
  isMacos: boolean;
  canInAppUpdate: boolean;
  release: ReleaseInfo | null;
}

export interface InstallPrecheck {
  legacyMods: string[];
  renamedMods: string[];
  foreignMods: string[];
  compatConflicts: Record<string, string[]>;
}

export interface InstallDecisions {
  removeLegacy?: boolean;
  removeRenamed?: boolean;
  disableForeign?: boolean;
  compatOverwriteKeys?: string[];
}

export type NavTab =
  | "install"
  | "subtitle"
  | "preview"
  | "hud"
  | "custom"
  | "compat"
  | "search"
  | "profiles";

export type SurveyChoice = "community_manual" | "ai_day1";

export interface SurveyCounts {
  communityManual: number;
  aiDay1: number;
  total: number;
}

export interface SurveyState {
  surveyId: string;
  configured: boolean;
  isOpen: boolean;
  seen: boolean;
  shouldAutoPopup: boolean;
  myChoice: SurveyChoice | null;
  counts: SurveyCounts | null;
}
