import type {
  AppInfo,
  AttachmentDto,
  CompatModDto,
  CustomSheetConfig,
  FontAtlas,
  FontFamilyAtlas,
  FontsMeta,
  GameInfo,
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
  SearchRow,
  SettingsProfile,
  SheetStats,
  SurveyChoice,
  SurveyCounts,
  SurveyState,
  UpdateCheckInfo,
  ValidationResult,
} from "../lib/types";

const MOCK_SHEETS: CustomSheetConfig[] = [
  {
    sheet_id: "16rgIGMmFzO1GsS-JdNXbkgTRaEma6LOuR_2EF76-TuQ",
    name: "ข้อความที่หายไป",
    enabled: true,
    tab: "",
    gid: null,
    name_mode: "",
  },
  {
    sheet_id: "1eDp6YF3kdx9FXc8dfMFhz72QbH9wYJfKRx2gwvD4Wcg",
    name: "ปรับปรุงการแปล",
    enabled: true,
    tab: "",
    gid: null,
    name_mode: "",
  },
  {
    sheet_id: "1kIj-WNi24iy3--NLHNzcIj5szOBXoxHJGdwRQNj0etk",
    name: "คำแปลเพิ่มเติมจากชุมชน",
    enabled: true,
    tab: "Untranslated",
    gid: null,
    name_mode: "",
  },
  {
    sheet_id: "1kIj-WNi24iy3--NLHNzcIj5szOBXoxHJGdwRQNj0etk",
    name: "ชื่อเฉพาะ: ชื่อตัวละคร",
    enabled: true,
    tab: "ชื่อตัวละคร",
    gid: 0,
    name_mode: "double",
  },
  {
    sheet_id: "1kIj-WNi24iy3--NLHNzcIj5szOBXoxHJGdwRQNj0etk",
    name: "ชื่อเฉพาะ: ชื่อเมือง",
    enabled: true,
    tab: "ชื่อเมือง",
    gid: 1,
    name_mode: "double",
  },
  {
    sheet_id: "1kIj-WNi24iy3--NLHNzcIj5szOBXoxHJGdwRQNj0etk",
    name: "ชื่อเฉพาะ: ชื่อเควส",
    enabled: true,
    tab: "ชื่อเควส",
    gid: 2,
    name_mode: "double",
  },
];

let mockOptions: InstallOptions = {
  game_path: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\The Witcher 3",
  font: "CSPraKas",
  mix_fonts: false,
  font_dialog: "",
  font_title: "",
  font_book: "",
  mode: "double",
  thai_first: true,
  inline_names: true,
  color1: "#FFFFFF",
  color2: "#B8C0CC",
  size1: 28,
  size2: 24,
  speaker_colors: true,
  speaker_color_geralt: "#5ACCF7",
  speaker_color_ciri: "#FC5593",
  speaker_color_other: "#F8FF56",
  show_speaker_dialog: true,
  show_speaker_sub: true,
  storybook: true,
  subtitle_style: true,
  thai_logo: false,
  sub_x: 0,
  sub_y: 0,
  sub_width: 100,
  dialog_x: 0,
  dialog_y: 0,
  choice_x: 0,
  choice_y: 0,
  choice_scale: 100,
  layout_bg: "gradient",
  hide_upgrade_notice_v2: true,
  hide_done_notice_v2: false,
  slot: "tr",
  compat: [],
  compat_sources: {},
  custom_sheets: MOCK_SHEETS,
  known_default_sheets: [],
  sheet_order_migrated: true,
};

let mockProfiles: SettingsProfile[] = [
  {
    id: "p_stream",
    name: "Stream ชัดอ่านง่าย",
    updated_at: Math.floor(Date.now() / 1000) - 86400,
    options: { ...mockOptions, font: "Prompt", size1: 32, size2: 26, mode: "thai" },
  },
  {
    id: "p_dual",
    name: "ซับสองภาษา (ค่าเริ่มต้น)",
    updated_at: Math.floor(Date.now() / 1000) - 3600,
    options: { ...mockOptions },
  },
];

let mockCancelled = false;

const MOCK_GAMES: GameInfo[] = [
  {
    path: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\The Witcher 3",
    edition: "remastered",
    store: "Steam",
    label: "The Witcher 3: Wild Hunt - Remastered",
    supported: true,
    notes: [],
    version: "5.0.17.31492",
    staleContent: [],
    looseContent: [],
  },
];

const MOCK_SEARCH_ROWS: SearchRow[] = Array.from({ length: 1200 }, (_, i) => {
  const id = 100000 + i * 7;
  const translated = i % 15 !== 0;
  const isOverride = i % 9 === 0;
  const enList = [
    "Silver Sword of Kaer Morhen",
    "Winds howling.",
    "Care for a round of Gwent?",
    "Follow the Trail of Blood",
    "Dandelion's Lute",
    "Yennefer of Vengerberg",
  ];
  const thList = [
    "ดาบเงินแห่งเคียร์มอร์เฮน",
    "ลมกรรโชกแรงเหลือเกิน...",
    "สนใจเล่นเกวนต์สักตาไหม?",
    "แกะรอยคราบเลือด",
    "พิณลูตของแดนเดไลออน",
    "เยนเนเฟอร์แห่งเวงเกอร์เบิร์ก",
  ];
  const idx = i % enList.length;
  const sheetInfo = !translated
    ? {
        sheet_url: `https://docs.google.com/spreadsheets/d/1kIj-WNi24iy3--NLHNzcIj5szOBXoxHJGdwRQNj0etk/edit#gid=0&range=C${200 + (i % 400)}`,
        sheet_label: "Untranslated",
        cell_ref: `C${200 + (i % 400)}`,
      }
    : isOverride
    ? {
        sheet_url: `https://docs.google.com/spreadsheets/d/1eDp6YF3kdx9FXc8dfMFhz72QbH9wYJfKRx2gwvD4Wcg/edit#gid=0&range=C${40 + (i % 200)}`,
        sheet_label: "ปรับปรุงการแปล",
        cell_ref: `C${40 + (i % 200)}`,
      }
    : i % 2 === 0
    ? {
        sheet_url: `https://docs.google.com/spreadsheets/d/1lwoUZkMQcFwl_nlzV7UG9qxij6CMc5YuJOSsMuK3ZH8/edit#gid=1810691290&range=E${100 + i}`,
        sheet_label: "v4",
        cell_ref: `E${100 + i}`,
      }
    : {
        sheet_url: `https://docs.google.com/spreadsheets/d/1YZvH6sd3XjPcLmz5nlRVkHd2Wm1psU1KthHtwSeG3t4/edit#gid=0&range=E${50 + i}`,
        sheet_label: "NextGen",
        cell_ref: `E${50 + i}`,
      };
  return {
    id,
    id_hex: `0x${id.toString(16).padStart(8, "0")}`,
    en: `${enList[idx]} (#${i + 1})`,
    th: translated ? `${thList[idx]}${isOverride ? " [ปรับปรุง]" : ""}` : "",
    is_translated: translated,
    has_override: isOverride,
    keep_english: false,
    ...sheetInfo,
  };
});

const MOCK_SURVEY_STORAGE_KEY = "thaiw3_mock_survey_v1";
const MOCK_SURVEY_ID = "dlc-songs-of-the-past";

interface MockSurveyStore {
  isOpen: boolean;
  seen: boolean;
  myChoice: SurveyChoice | null;
  baseCounts: { communityManual: number; aiDay1: number };
}

let mockSurveyMemory: MockSurveyStore = {
  isOpen: true,
  seen: false,
  myChoice: null,
  baseCounts: { communityManual: 142, aiDay1: 58 },
};

function getSafeStorage(): Storage | null {
  try {
    if (
      typeof window !== "undefined" &&
      window.localStorage &&
      typeof window.localStorage.getItem === "function" &&
      typeof window.localStorage.setItem === "function"
    ) {
      return window.localStorage;
    }
  } catch {
    // ignore storage access errors
  }
  return null;
}

function loadMockSurvey(): MockSurveyStore {
  try {
    const storage = getSafeStorage();
    const raw = storage ? storage.getItem(MOCK_SURVEY_STORAGE_KEY) : null;
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<MockSurveyStore>;
      return {
        isOpen: parsed.isOpen ?? true,
        seen: Boolean(parsed.seen),
        myChoice:
          parsed.myChoice === "community_manual" || parsed.myChoice === "ai_day1"
            ? parsed.myChoice
            : null,
        baseCounts: {
          communityManual: parsed.baseCounts?.communityManual ?? 142,
          aiDay1: parsed.baseCounts?.aiDay1 ?? 58,
        },
      };
    }
  } catch {
    // ignore storage errors
  }
  return mockSurveyMemory;
}

function saveMockSurvey(next: MockSurveyStore): void {
  mockSurveyMemory = next;
  try {
    const storage = getSafeStorage();
    storage?.setItem(MOCK_SURVEY_STORAGE_KEY, JSON.stringify(next));
  } catch {
    // ignore storage errors
  }
}

function toMockSurveyState(store: MockSurveyStore): SurveyState {
  const showCounts = store.myChoice !== null || !store.isOpen;
  let counts: SurveyCounts | null = null;
  if (showCounts) {
    const communityManual =
      store.baseCounts.communityManual + (store.myChoice === "community_manual" ? 1 : 0);
    const aiDay1 = store.baseCounts.aiDay1 + (store.myChoice === "ai_day1" ? 1 : 0);
    counts = {
      communityManual,
      aiDay1,
      total: communityManual + aiDay1,
    };
  }
  return {
    surveyId: MOCK_SURVEY_ID,
    configured: true,
    isOpen: store.isOpen,
    seen: store.seen,
    shouldAutoPopup: store.isOpen && !store.seen && store.myChoice === null,
    myChoice: store.myChoice,
    counts,
  };
}

async function streamMockProgress(onProgress?: (ev: ProgressEvent) => void): Promise<boolean> {
  mockCancelled = false;
  const steps: [number, string][] = [
    [0.12, "ดาวน์โหลดคำแปลล่าสุดจาก Google Sheets..."],
    [0.42, "รวมคำแปลและตัดคำภาษาไทย (Thai Word Wrap)..."],
    [0.72, "สร้างไฟล์ข้อความ .w3strings และฟอนต์..."],
    [0.9, "แพตช์สคริปต์ HUD และ Storybook..."],
    [1.0, "ดำเนินการเสร็จเรียบร้อย"],
  ];
  for (const [fraction, message] of steps) {
    if (mockCancelled) return false;
    onProgress?.({ fraction, message });
    await new Promise((r) => setTimeout(r, 120));
  }
  return true;
}

export const mockIpc = {
  async getAppInfo(): Promise<AppInfo> {
    return {
      name: "ThaiW3Setup",
      title: "Witcher 3 Remastered - ติดตั้งภาษาไทย",
      version: "0.7.1",
      dataDir: "C:\\Users\\demo\\AppData\\Roaming\\ThaiW3Setup",
      assetsDir: "c:\\Git\\ThaiW3Setup\\assets",
      isPortable: false,
      isMacos: false,
    };
  },
  async detectGames(): Promise<GameInfo[]> {
    return MOCK_GAMES;
  },
  async identifyGame(path: string, store?: string): Promise<GameInfo> {
    return { ...MOCK_GAMES[0], path, store: store || "Steam" };
  },
  async getInstallStatus(): Promise<InstallStatus> {
    return {
      installed: true,
      version: "0.6.4",
      options: mockOptions,
      installedAt: "2026-12-01 20:15",
      percent: 99.83,
      mods: ["modThaiText", "modThaiFont", "modThaiStoryBook", "modThaiDoubleSub"],
      legacyMods: [],
      foreignMods: [],
      modified: [],
      compat: [
        {
          key: "inkandiron",
          label: "Ink and Iron",
          patchName: "",
          modPatchDefault: "mod0000_ThaiInkAndIron",
          state: "no_patch",
          shortText: "ต้องทำแพตช์",
          message: "พบ Ink and Iron (1 ส่วน) แต่ยังไม่มีแพตช์ภาษาไทย",
          tone: "Warn",
          parts: ["modInkAndIron"],
          ahead: [],
          nextTitle: "ขั้นถัดไป",
          nextBody: "เปิดสวิตช์ด้านบน แล้วกดติดตั้ง / อัปเดตด้านล่าง",
          nextAction: "install",
          activeDirectStep: 1,
          activeManagerStep: 1,
        },
      ],
      gameVersion: "5.0.17.31492",
      gameUpdated: false,
    };
  },
  async loadOptions(): Promise<InstallOptions> {
    return structuredClone(mockOptions);
  },
  async saveOptions(opts: InstallOptions): Promise<void> {
    mockOptions = structuredClone(opts);
  },
  async resetOptions(): Promise<InstallOptions> {
    mockOptions = {
      ...mockOptions,
      font: "CSPraKas",
      mode: "double",
      thai_first: true,
      color1: "#FFFFFF",
      color2: "#B8C0CC",
      size1: 28,
      size2: 24,
      sub_x: 0,
      sub_y: 0,
      sub_width: 100,
      dialog_x: 0,
      dialog_y: 0,
      choice_x: 0,
      choice_y: 0,
      choice_scale: 100,
    };
    return structuredClone(mockOptions);
  },
  async listProfiles(): Promise<SettingsProfile[]> {
    return structuredClone(mockProfiles);
  },
  async saveProfile(id: string | null, name: string, opts: InstallOptions): Promise<SettingsProfile[]> {
    const pid = id || `p_${Date.now()}`;
    const entry: SettingsProfile = {
      id: pid,
      name,
      updated_at: Math.floor(Date.now() / 1000),
      options: structuredClone(opts),
    };
    mockProfiles = [...mockProfiles.filter((p) => p.id !== pid), entry];
    return structuredClone(mockProfiles);
  },
  async deleteProfile(id: string): Promise<SettingsProfile[]> {
    mockProfiles = mockProfiles.filter((p) => p.id !== id);
    return structuredClone(mockProfiles);
  },
  async getFontsInfo(): Promise<FontsMeta> {
    return {
      fonts: [
        { key: "CSPraKas", label: "CS PraKas" },
        { key: "Mahaniyom", label: "Mahaniyom" },
        { key: "Prompt", label: "Prompt" },
        { key: "Sarabun", label: "Sarabun" },
        { key: "Srisakdi", label: "Srisakdi" },
        { key: "SuperMarket", label: "SuperMarket" },
      ],
      layoutBackgrounds: ["photo1", "photo2", "gradient"],
      backgroundDataUrls: {},
    };
  },
  async getFontGlyphs(font: string): Promise<FontAtlas> {
    return { name: font, em: 20480, ascent: 16000, descent: 4480, glyphs: {} };
  },
  async getFontFamilyGlyphs(font: string): Promise<FontFamilyAtlas> {
    return {
      key: font,
      regular: { name: font, em: 20480, ascent: 16000, descent: 4480, glyphs: {} },
      bold: { name: `${font} Bold`, em: 20480, ascent: 16000, descent: 4480, glyphs: {} },
      italic: { name: `${font} Italic`, em: 20480, ascent: 16000, descent: 4480, glyphs: {} },
    };
  },
  async getPreviewScenesAssets(): Promise<PreviewAssetsMeta> {
    return {
      isDev: true,
      scenes: {
        dialog: { id: "dialog", cleanDataUrl: null, refDataUrl: null },
        gameplay: { id: "gameplay", cleanDataUrl: null, refDataUrl: null },
        bestiary: { id: "bestiary", cleanDataUrl: null, refDataUrl: null },
        inventory: { id: "inventory", cleanDataUrl: null, refDataUrl: null },
        book: { id: "book", cleanDataUrl: null, refDataUrl: null },
        menu: { id: "menu", cleanDataUrl: null, refDataUrl: null },
        inline_names: { id: "inline_names", cleanDataUrl: null, refDataUrl: null },
      },
    };
  },
  async listCompatMods(): Promise<CompatModDto[]> {
    return [
      {
        key: "inkandiron",
        label: "Ink and Iron",
        prefix: "modInk",
        patch: "mod0000_ThaiInkAndIron",
        url: "https://www.nexusmods.com/witcher3/mods/10644",
        zipName: "ThaiInkAndIron.zip",
        directSteps: [
          { text: "ติดตั้ง Ink and Iron ลงในโฟลเดอร์ mods ของเกม", states: ["missing"] },
          { text: "เปิดสวิตช์แพตช์แล้วกดติดตั้ง / อัปเดต", states: ["no_patch", "stale", "overlap"] },
          { text: "เข้าเกมได้ทันที พร้อมใช้งาน", states: ["ok"] },
        ],
        managerSteps: [
          { text: "สร้างไฟล์ zip ไว้ copy เอง แล้วลากใส่ Mod Manager", states: ["no_patch"] },
          { text: "ตั้ง Priority ของแพตช์ให้น้อยกว่า mod ต้นทาง", states: ["priority"] },
        ],
      },
    ];
  },
  async getCompatStatus(): Promise<PatchStatusDto[]> {
    const st = await mockIpc.getInstallStatus();
    return st.compat;
  },
  async listCustomSheetsStats(sheets: CustomSheetConfig[]): Promise<SheetStats[]> {
    return sheets.map((s, idx) => ({
      sheetId: s.sheet_id,
      tab: s.tab,
      count: 150 + idx * 180,
      percent: 0.92,
    }));
  },
  async addCustomSheet(urlOrId: string, name: string, tab: string): Promise<CustomSheetConfig> {
    const m = urlOrId.match(/\/d\/([A-Za-z0-9_-]+)/);
    const sheetId = m ? m[1] : urlOrId.trim();
    if (!sheetId || sheetId.length < 10) {
      throw new Error("ลิงก์หรือ Sheet ID ไม่ถูกต้อง");
    }
    return {
      sheet_id: sheetId,
      name: name.trim() || "ชีตแปลเพิ่มเติม",
      enabled: true,
      tab: tab.trim(),
      gid: null,
      name_mode: "",
    };
  },
  async precheckInstallConflicts(): Promise<InstallPrecheck> {
    return { legacyMods: [], renamedMods: [], foreignMods: [], compatConflicts: {} };
  },
  async installMod(
    opts: InstallOptions,
    _forceDownload: boolean,
    _decisions?: unknown,
    onProgress?: (ev: ProgressEvent) => void,
  ): Promise<InstallReport> {
    const ok = await streamMockProgress(onProgress);
    if (!ok) throw new Error("ยกเลิกการติดตั้งแล้ว");
    mockOptions = structuredClone(opts);
    return {
      translated: 96934,
      total: 97098,
      source: "Google Sheets",
      fetched: "เมื่อสักครู่",
      custom: 2450,
      warnings: [],
      mods: ["modThaiText", "modThaiFont", "modThaiStoryBook", "modThaiDoubleSub"],
      output: "",
      compat: opts.compat,
    };
  },
  async exportMod(
    opts: InstallOptions,
    outDir: string,
    zip: boolean,
    _forceDownload: boolean,
    onProgress?: (ev: ProgressEvent) => void,
  ): Promise<InstallReport> {
    const ok = await streamMockProgress(onProgress);
    if (!ok) throw new Error("ยกเลิกการติดตั้งแล้ว");
    return {
      translated: 96934,
      total: 97098,
      source: "Google Sheets",
      fetched: "เมื่อสักครู่",
      custom: 2450,
      warnings: [],
      mods: ["modThaiText", "modThaiFont", "modThaiStoryBook", "modThaiDoubleSub"],
      output: `${outDir}\\${zip ? "ThaiW3_mods.zip" : "ThaiW3_mods"}`,
      compat: opts.compat,
    };
  },
  async exportCompatPatch(
    _opts: InstallOptions,
    key: string,
    outDir: string,
  ): Promise<InstallReport> {
    return {
      translated: 0,
      total: 0,
      source: key,
      fetched: "",
      custom: 0,
      warnings: [],
      mods: ["mod0000_ThaiInkAndIron"],
      output: `${outDir}\\ThaiInkAndIron.zip`,
      compat: [key],
    };
  },
  async uninstallMod(): Promise<string[]> {
    return ["modThaiText", "modThaiFont", "modThaiStoryBook", "modThaiDoubleSub"];
  },
  async checkCoverage(
    _opts: InstallOptions,
    onProgress?: (ev: ProgressEvent) => void,
  ): Promise<InstallReport> {
    onProgress?.({ fraction: 1, message: "เช็คคำแปลล่าสุดเสร็จแล้ว" });
    return {
      translated: 96950,
      total: 97098,
      source: "Google Sheets",
      fetched: "เมื่อสักครู่",
      custom: 2450,
      warnings: [],
      mods: [],
      output: "",
      compat: [],
    };
  },
  async cancelOperation(): Promise<boolean> {
    mockCancelled = true;
    return true;
  },
  async openFolder(): Promise<void> {},
  async buildSearchIndex(): Promise<SearchPage> {
    return mockIpc.queryTranslations("", "all", 0, 200);
  },
  async queryTranslations(
    query: string,
    filter: SearchFilter,
    offset: number,
    limit: number,
  ): Promise<SearchPage> {
    const q = query.trim().toLowerCase();
    const filtered = MOCK_SEARCH_ROWS.filter((r) => {
      if (filter === "translated" && !r.is_translated) return false;
      if (filter === "untranslated" && r.is_translated) return false;
      if (filter === "overrides" && !r.has_override) return false;
      if (!q) return true;
      return (
        r.id.toString().includes(q) ||
        r.id_hex.includes(q) ||
        r.en.toLowerCase().includes(q) ||
        r.th.toLowerCase().includes(q)
      );
    });
    return {
      total_rows: MOCK_SEARCH_ROWS.length,
      translated_rows: MOCK_SEARCH_ROWS.filter((r) => r.is_translated).length,
      untranslated_rows: MOCK_SEARCH_ROWS.filter((r) => !r.is_translated).length,
      override_rows: MOCK_SEARCH_ROWS.filter((r) => r.has_override).length,
      matching_rows: filtered.length,
      rows: filtered.slice(offset, offset + limit),
    };
  },
  async getReportCategories(): Promise<ReportCategory[]> {
    return [
      {
        id: "install",
        label: "ติดตั้งหรืออัปเดตไม่ได้",
        note_prompt: "เล่าเพิ่มอีกนิดว่ากดทำอะไรไปบ้าง และหน้าจอขึ้นข้อความว่าอะไร",
        example:
          "ตัวอย่างที่ดี: กดปุ่มติดตั้งแล้วแถบวิ่งไปถึงประมาณครึ่งทาง จากนั้นขึ้นกล่องแจ้งเตือนว่าเปิดไฟล์ไม่ได้",
        questions: [
          {
            key: "symptom",
            label: "อาการที่เจอคือข้อไหน?",
            choices: [
              "กดติดตั้งแล้วขึ้นกล่องแจ้งเตือนว่าผิดพลาด",
              "แถบดาวน์โหลดหรือติดตั้งค้างอยู่กับที่ไม่ขยับ",
              "โปรแกรมหาโฟลเดอร์เกมไม่เจอ",
              "เปิดโปรแกรมติดตั้งไม่ได้ หรือเปิดแล้วปิดเอง",
              "อาการอื่น (อธิบายเพิ่มด้านล่าง)",
            ],
          },
          {
            key: "launch_from",
            label: "เปิดโปรแกรมนี้จากที่ไหน?",
            choices: [
              "แตกไฟล์ออกมาเป็นโฟลเดอร์แล้วค่อยเปิด",
              "กดเปิดตรง ๆ จากในไฟล์ซิป (ยังไม่ได้แตกไฟล์)",
              "ไม่แน่ใจ",
            ],
          },
        ],
      },
      {
        id: "no_thai",
        label: "ติดตั้งแล้ว แต่ในเกมยังไม่เป็นภาษาไทย",
        note_prompt: "เล่าเพิ่มอีกนิดว่าเข้าเกมแล้วเห็นภาษาอะไรตรงไหนบ้าง และลองทำอะไรไปแล้วบ้าง",
        example:
          'ตัวอย่างที่ดี: กดติดตั้งเสร็จแล้ว เข้าเกมไปที่ตั้งค่าภาษาและเลือกคำว่า "ไทย" แล้ว แต่เมนูยังเป็นอังกฤษ',
        questions: [
          {
            key: "what_shows",
            label: "ตอนนี้ในเกมแสดงเป็นภาษาอะไรอยู่?",
            choices: [
              "เป็นภาษาอังกฤษทั้งหมด (ทั้งเมนูและซับบทพูด)",
              "เมนูเป็นภาษาไทย แต่ซับบทพูดยังเป็นภาษาอังกฤษ",
              "ซับบทพูดเป็นภาษาไทย แต่เมนูยังเป็นภาษาอังกฤษ",
              "เป็นภาษาตุรกี หรือภาษาอื่นที่ไม่ใช่ไทย",
            ],
          },
          {
            key: "game_lang_set",
            label: 'เข้าไปเปลี่ยนภาษาในเมนูตั้งค่าของเกมเป็น "ไทย" แล้วหรือยัง?',
            choices: [
              'เปลี่ยนเป็น "ไทย" ในเกมแล้ว',
              'หาคำว่า "ไทย" ในเมนูตั้งค่าของเกมไม่เจอ',
              "ยังไม่ได้เข้าไปเปลี่ยนภาษาในเกม",
              "เลือกติดตั้งแบบแทนภาษาอังกฤษ (สำหรับเกมจาก Xbox)",
            ],
          },
          {
            key: "store",
            label: "ซื้อหรือเปิดเกมจากช่องทางไหน?",
            choices: [
              "Steam",
              "GOG",
              "Epic Games",
              "Xbox / Microsoft Store",
              "Mac (CrossOver / Whisky / อื่น ๆ)",
              "อื่น ๆ",
            ],
          },
        ],
      },
      {
        id: "font_sub",
        label: "ตัวอักษรเพี้ยน / สระลอย / ซับล้นหรือบังจอ",
        note_prompt: "อธิบายอาการที่เห็นบนหน้าจอ เช่น ตัวอักษรเป็นแบบไหน และเกิดตอนทำอะไรอยู่",
        example:
          "ตัวอย่างที่ดี: ตอนคุยกับตัวละครในฉากสนทนา ซับบรรทัดล่างซ้อนทับกับกล่องตัวเลือกบทสนทนา ใช้ฟอนต์ Sarabun ขนาด 32",
        questions: [
          {
            key: "where",
            label: "เจออาการนี้ตรงส่วนไหนของเกม?",
            choices: [
              "ซับระหว่างเล่น (ตอนเดินหรือต่อสู้)",
              "ซับในฉากสนทนา หรือกล่องตัวเลือกบทสนทนา",
              "หน้าเมนู / ชื่อของ / แผนที่ / สมุดบันทึก",
              "วิดีโอคัตซีนเล่าเรื่อง",
              "เป็นเกือบทุกส่วนในเกม",
            ],
          },
          {
            key: "kind",
            label: "ลักษณะอาการที่เจอคือแบบไหน?",
            choices: [
              "ตัวอักษรขึ้นเป็นสี่เหลี่ยม หรืออ่านไม่ออก",
              "สระลอย วรรณยุกต์ซ้อนกัน หรือวรรณยุกต์หาย",
              "ตัวหนังสือใหญ่หรือเล็กเกินไป / ตกขอบจอ",
              "ข้อความซ้อนทับกัน หรือตำแหน่งเลื่อนผิดที่",
              "อาการอื่น (อธิบายเพิ่มด้านล่าง)",
            ],
          },
        ],
      },
      {
        id: "crash",
        label: "เกมเด้ง / ค้าง / เข้าเกมไม่ได้หลังลงภาษาไทย",
        note_prompt: "เล่าว่าเด้งตอนจังหวะไหน และมีหน้าต่างแจ้งเตือนข้อความอะไรขึ้นมาบ้าง",
        example:
          "ตัวอย่างที่ดี: กดเริ่มเกมผ่าน Steam แล้วขึ้นหน้าต่างแจ้งเตือนสีแดงก่อนเข้าหน้าเมนูหลัก พอลองถอนภาษาไทยออกเกมเข้าได้ปกติ",
        questions: [
          {
            key: "when",
            label: "เกมเด้งหรือค้างตอนจังหวะไหน?",
            choices: [
              "กดเริ่มเกมแล้วขึ้นหน้าต่างแจ้งเตือนผิดพลาดก่อนเข้าเกม",
              "เข้าหน้าเมนูหลักได้ แต่เด้งหรือค้างตอนโหลดเซฟ",
              "เล่นอยู่ดี ๆ แล้วเด้งหรือค้างระหว่างเล่น",
              "กดเริ่มเกมแล้วเงียบไปเลย ไม่เปิดขึ้นมา",
            ],
          },
          {
            key: "after_uninstall",
            label: 'ถ้าลองกด "ถอนการติดตั้ง" ภาษาไทยออก เกมกลับมาเข้าได้ไหม?',
            choices: [
              "ถอนออกแล้วเข้าเกมได้ตามปกติ",
              "ถอนออกแล้วก็ยังเข้าไม่ได้เหมือนเดิม",
              "ยังไม่ได้ลองถอนออก",
            ],
          },
        ],
      },
      {
        id: "translation",
        label: "คำแปลผิด / แปลแปลก / ยังไม่แปลบางจุด",
        note_prompt: "ระบุชื่อเควส ชื่อตัวละคร หรือข้อความที่เจอ เพื่อให้ทีมงานหาตำแหน่งแก้ไขได้ตรงจุด",
        example:
          'ตัวอย่างที่ดี: ในเควส [ชื่อเควส] ตอนคุยกับ [ชื่อตัวละคร] มีประโยคว่า "..." ซึ่งยังเป็นภาษาอังกฤษ',
        questions: [
          {
            key: "area",
            label: "เจอข้อความนี้ตรงส่วนไหนของเกม?",
            choices: [
              "บทพูดในฉากสนทนา หรือระหว่างเดินเล่น",
              "ชื่อเควส หรือคำอธิบายเควส",
              "ชื่อของ / สกิล / มอนสเตอร์ / การ์ดเกวนต์",
              "หน้าเมนู หรือคำอธิบายระบบเกม",
              "วิดีโอคัตซีนเล่าเรื่อง",
            ],
          },
          {
            key: "issue",
            label: "ลักษณะปัญหาของคำแปลคือแบบไหน?",
            choices: [
              "ยังขึ้นเป็นภาษาอังกฤษอยู่ (ยังไม่แปล)",
              "แปลความหมายผิด หรือไม่ตรงกับบริบท",
              "พิมพ์ผิด / คำตกหล่น / มีสัญลักษณ์แปลก ๆ ปนอยู่",
            ],
          },
        ],
      },
      {
        id: "other_mod",
        label: "มีปัญหากับม็อดอื่นที่ลงไว้",
        note_prompt: "ระบุชื่อม็อดอื่นที่ลงไว้ร่วมกัน และอาการที่เกิดขึ้นตอนเข้าเกม",
        example:
          "ตัวอย่างที่ดี: ลงม็อด Ink and Iron ผ่าน Mod Manager และเปิดแพตช์ใช้ร่วมแล้ว แต่บางคำยังขึ้นเป็นสี่เหลี่ยม",
        questions: [
          {
            key: "mod_method",
            label: "ลงม็อดอื่นเพิ่มเติมด้วยวิธีไหน?",
            choices: [
              "วางไฟล์ลงโฟลเดอร์ mods เอง",
              "ใช้โปรแกรมช่วยจัดการม็อด (Mod Manager / Vortex)",
              "ใช้ Steam Workshop",
              "ไม่แน่ใจ",
            ],
          },
          {
            key: "mod_symptom",
            label: "อาการที่เกิดขึ้นเมื่อใช้ร่วมกันคืออะไร?",
            choices: [
              "เมนูหรือหน้าต่างของม็อดอื่นไม่เป็นภาษาไทย / ขึ้นสี่เหลี่ยม",
              "เปิดเกมไม่ได้ ขึ้นหน้าต่างแจ้งเตือนก่อนเข้าเกม",
              "ภาษาไทยหายหรือกลับมาเป็นภาษาอังกฤษ",
              "อาการอื่น (อธิบายเพิ่มด้านล่าง)",
            ],
          },
        ],
      },
      {
        id: "other",
        label: "ปัญหาอื่น ๆ",
        note_prompt: "อธิบายรายละเอียดว่ากำลังทำอะไรอยู่ เกิดอะไรขึ้น และอยากให้ช่วยเรื่องอะไร",
        example: "ตัวอย่างที่ดี: เล่าขั้นตอนที่ทำ อาการที่เกิดขึ้นจริง และผลที่คาดหวังไว้ให้ชัดเจน",
        questions: [
          {
            key: "scope",
            label: "เรื่องนี้เกิดขึ้นที่ไหน?",
            choices: [
              "เกิดขึ้นในตัวโปรแกรมติดตั้งภาษาไทย",
              "เกิดขึ้นตอนเปิดหรือเล่นเกม",
              "ข้อเสนอแนะ หรือเรื่องอื่น ๆ",
            ],
          },
        ],
      },
    ];
  },
  async diagnoseQuickFixes(): Promise<QuickFixHint[]> {
    return [];
  },
  async validateReport(
    categoryId: string,
    answers: Record<string, string>,
    note: string,
  ): Promise<ValidationResult> {
    const cats = await mockIpc.getReportCategories();
    const cat = cats.find((c) => c.id === categoryId);
    if (!cat) {
      return { ok: false, field: "category", message: "กรุณาเลือกหัวข้ออาการที่พบก่อน", hint: "" };
    }
    const missing = cat.questions.find((q) => !(answers[q.key] || "").trim());
    if (missing) {
      return {
        ok: false,
        field: "question",
        message: `กรุณาตอบคำถาม: ${missing.label}`,
        hint: "",
      };
    }
    if (note.trim().length < 20) {
      return {
        ok: false,
        field: "note",
        message: `รายละเอียดยังสั้นเกินไป (พิมพ์เพิ่มอีกอย่างน้อย ${20 - note.trim().length} ตัวอักษร)`,
        hint: "อธิบายขั้นตอนที่กดและข้อความที่เห็นบนหน้าจอ",
      };
    }
    return { ok: true, field: "", message: "", hint: "" };
  },
  async collectReportDetails(): Promise<string> {
    return "ThaiW3Setup report\napp: 0.7.1\n[install status]\ninstalled: true";
  },
  async prepareReportAttachment(path: string): Promise<AttachmentDto> {
    const name = path.split(/[/\\]/).pop() || "attachment.txt";
    return {
      path,
      name,
      contentType: "text/plain",
      sizeBytes: 1240,
      sizeText: "1 KB",
      isImage: /\.(png|jpg|jpeg|webp)$/i.test(name),
      previewDataUrl: null,
    };
  },
  async submitReport(): Promise<string> {
    return "mock-rpt-2026";
  },
  async checkUpdateInfo(): Promise<UpdateCheckInfo> {
    return {
      updateAvailable: false,
      currentVersion: "0.7.1",
      isPortable: false,
      isMacos: false,
      canInAppUpdate: true,
      release: null,
    };
  },
  async installAppUpdate(): Promise<void> {},
  async getSurveyState(): Promise<SurveyState> {
    return toMockSurveyState(loadMockSurvey());
  },
  async submitSurveyVote(choice: SurveyChoice): Promise<SurveyState> {
    const store = loadMockSurvey();
    if (!store.isOpen) {
      throw new Error("แบบสอบถามนี้ปิดรับความคิดเห็นแล้ว");
    }
    const next: MockSurveyStore = {
      ...store,
      seen: true,
      myChoice: choice,
    };
    saveMockSurvey(next);
    return toMockSurveyState(next);
  },
  async markSurveySeen(): Promise<void> {
    const store = loadMockSurvey();
    saveMockSurvey({ ...store, seen: true });
  },
  resetSurvey(): void {
    const fresh: MockSurveyStore = {
      isOpen: true,
      seen: false,
      myChoice: null,
      baseCounts: { communityManual: 142, aiDay1: 58 },
    };
    mockSurveyMemory = fresh;
    try {
      const storage = getSafeStorage();
      if (storage && typeof storage.removeItem === "function") {
        storage.removeItem(MOCK_SURVEY_STORAGE_KEY);
      }
    } catch {
      // ignore storage errors
    }
  },
};
