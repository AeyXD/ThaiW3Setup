import {
  CHOICES_RIGHT_X,
  clampChoiceScale,
  clampSubWidth,
  REF_H,
  REF_W,
  SUB_BASE_Y,
  SUB_HALF_W,
} from "./hudMath";
import type {
  CalibrationBoxOverride,
  InstallOptions,
  PreviewRegionBox,
  PreviewSceneId,
  PreviewTextSpan,
  SceneCalibrationOverrides,
} from "./types";

export interface PreviewSceneMeta {
  id: PreviewSceneId;
  label: string;
  shortLabel: string;
  description: string;
  defaultFocus: { x: number; y: number };
  supportsSpeaker: boolean;
  supportsNames: boolean;
}

export const PREVIEW_SCENE_LIST: readonly PreviewSceneMeta[] = [
  {
    id: "dialog",
    label: "ฉากสนทนา",
    shortLabel: "สนทนา",
    description: "ซับบทพูด, ชื่อผู้พูด, กล่องตัวเลือก 1–2 ภาษา และตำแหน่ง HUD",
    defaultFocus: { x: 1120, y: 780 },
    supportsSpeaker: true,
    supportsNames: true,
  },
  {
    id: "gameplay",
    label: "ระหว่างเล่น + HUD",
    shortLabel: "ระหว่างเล่น",
    description: "ซับระหว่างเล่น, Oneliner เหนือหัวตัวละคร และตัวติดตามเควส",
    defaultFocus: { x: 1080, y: 520 },
    supportsSpeaker: true,
    supportsNames: true,
  },
  {
    id: "bestiary",
    label: "สมุดสัตว์ประหลาด",
    shortLabel: "Bestiary",
    description: "หัวข้อ Bold, คำโปรย Italic และย่อหน้าคำอธิบายยาว + ระยะบรรทัด",
    defaultFocus: { x: 1480, y: 540 },
    supportsSpeaker: false,
    supportsNames: true,
  },
  {
    id: "inventory",
    label: "ไอเทมและสกิล",
    shortLabel: "ไอเทม/สกิล",
    description: "ตัวอักษรเล็กใน Tooltip, ชื่อไอเทม, ค่าสถิติ และสีหมวดสกิล",
    defaultFocus: { x: 680, y: 460 },
    supportsSpeaker: false,
    supportsNames: true,
  },
  {
    id: "book",
    label: "หนังสือ / จดหมาย",
    shortLabel: "หนังสือ",
    description: "หน้าต่างอ่านหนังสือและจดหมาย (หัวข้อ + ย่อหน้ายาวบนพื้นมืดโปร่งแสง)",
    defaultFocus: { x: 960, y: 460 },
    supportsSpeaker: false,
    supportsNames: false,
  },
  {
    id: "menu",
    label: "เมนูหลัก / ตั้งค่า",
    shortLabel: "เมนู",
    description: "รายการเมนูหลัก, สีไฮไลต์รายการที่เลือก และข้อความหน้าตั้งค่า",
    defaultFocus: { x: 860, y: 480 },
    supportsSpeaker: false,
    supportsNames: false,
  },
  {
    id: "inline_names",
    label: "ชื่อในประโยค",
    shortLabel: "ชื่อในประโยค",
    description: "ตัวอย่างการแทนชื่อตัวละครและชื่อเมืองในประโยคบทสนทนา",
    defaultFocus: { x: 960, y: 860 },
    supportsSpeaker: true,
    supportsNames: true,
  },
];

export const CATEGORY_COLORS = {
  combat: "#c8463a",
  signs: "#4a90d9",
  alchemy: "#6fb043",
  general: "#d9a82e",
  mutation: "#a8a196",
} as const;

export type NameModePreviewOverride = "inherit" | "double" | "thai" | "english";

export interface BuildSceneOptions {
  calibration?: SceneCalibrationOverrides;
  nameModeOverride?: NameModePreviewOverride;
}

const COMMUNITY_SHEET_ID = "1kIj-WNi24iy3--NLHNzcIj5szOBXoxHJGdwRQNj0etk";

export function resolveNameMode(
  options: InstallOptions,
  tabName: string,
  overrideMode: NameModePreviewOverride = "inherit",
): "double" | "thai" | "english" {
  if (overrideMode !== "inherit") return overrideMode;
  const sheet = options.custom_sheets.find(
    (s) =>
      s.tab === tabName &&
      (s.sheet_id === COMMUNITY_SHEET_ID || s.name.includes(tabName)),
  );
  if (!sheet || !sheet.enabled) return "english";
  return sheet.name_mode === "thai" ? "thai" : "double";
}

export function formatProperName(
  english: string,
  thai: string,
  mode: "double" | "thai" | "english",
): string {
  if (mode === "thai") return thai;
  if (mode === "english") return english;
  return `${english} (${thai})`;
}

export function applyCalibrationOverride(
  box: PreviewRegionBox,
  ov?: CalibrationBoxOverride,
): PreviewRegionBox {
  if (!ov) return box;
  return {
    ...box,
    x: ov.x ?? box.x,
    y: ov.y ?? box.y,
    w: ov.w ?? box.w,
    h: ov.h ?? box.h,
    fontSize: ov.fontSize ?? box.fontSize,
    leading: ov.leading ?? box.leading,
  };
}

export function serializeCalibrationJson(
  sceneId: PreviewSceneId,
  regions: PreviewRegionBox[],
  overrides: SceneCalibrationOverrides,
): string {
  const payload = {
    scene: sceneId,
    resolution: { width: REF_W, height: REF_H },
    regions: regions.map((r) => {
      const merged = applyCalibrationOverride(r, overrides[r.id]);
      return {
        id: merged.id,
        x: Math.round(merged.x),
        y: Math.round(merged.y),
        w: Math.round(merged.w),
        h: Math.round(merged.h),
        fontSize: Math.round(merged.fontSize * 10) / 10,
        leading: Math.round(merged.leading * 10) / 10,
      };
    }),
  };
  return JSON.stringify(payload, null, 2);
}

const DIALOG_CHOICE_ITEMS = [
  { th: "ได้ ข้าจะดื่ม", en: "Fine, I'll have a drink." },
  { th: "ข้าไม่มีอารมณ์", en: "Not in the mood." },
  { th: "เข้าประเด็นเลยดีกว่า", en: "Let's get to the point." },
] as const;

export function buildSceneRegions(
  sceneId: PreviewSceneId,
  options: InstallOptions,
  buildOpts?: BuildSceneOptions,
): PreviewRegionBox[] {
  const cal = buildOpts?.calibration ?? {};
  const nameOverride = buildOpts?.nameModeOverride ?? "inherit";
  const styled = options.subtitle_style;

  const color1 = styled ? options.color1 : "#FFFFFF";
  const color2 = styled ? options.color2 : "#FFFFFF";
  const isDouble = options.mode === "double";
  const thaiFirst = options.thai_first;

  let regions: PreviewRegionBox[] = [];

  if (sceneId === "dialog") {
    const size1 = styled ? Math.max(14, options.size1 - 1) : 27;
    const size2 = styled ? Math.max(12, options.size2 - 1) : 27;
    const dlgDx = styled ? (options.dialog_x / 100) * REF_W : 0;
    const dlgDy = styled ? (options.dialog_y / 100) * REF_H : 0;
    const chcDx = styled ? (options.choice_x / 100) * REF_W : 0;
    const chcDy = styled ? (options.choice_y / 100) * REF_H : 0;
    const widthPct = styled ? clampSubWidth(options.sub_width) / 100 : 1;
    const sc = styled ? clampChoiceScale(options.choice_scale) / 100 : 1;

    const charMode = resolveNameMode(options, "ชื่อตัวละคร", nameOverride);
    const npcSpeaker = formatProperName("Gaunter O'Dimm", "กอนเตอร์ โอดิม", charMode);
    const geraltSpeaker = formatProperName("Geralt", "เกรอลท์", charMode);
    const dlgLineTh = "มันจะช่วยให้ท่านรู้สึกกระชุ่มกระชวยขึ้น";
    const dlgLineEn = "Hah. It'll lift your spirits.";

    const subW = Math.round(SUB_HALF_W * 2 * widthPct);
    const subH = isDouble ? Math.round(size1 * 1.3 + size2 * 1.3 + 22) : Math.round(size1 * 1.45 + 16);
    const subX = Math.round(REF_W / 2 + dlgDx - subW / 2);
    const subY = Math.round(868 + dlgDy - subH / 2);

    const showSpeaker = styled ? options.show_speaker_dialog : false;
    const npcColor = styled && options.speaker_colors ? options.speaker_color_other : color1;
    const geraltColor = styled && options.speaker_colors ? options.speaker_color_geralt : color1;

    const subLines: PreviewTextSpan[][] = [];
    if (isDouble) {
      const line1Spans: PreviewTextSpan[] = [];
      if (showSpeaker) {
        line1Spans.push({
          text: `${npcSpeaker}: `,
          color: thaiFirst ? npcColor : color1,
          fontSize: size1,
        });
      }
      line1Spans.push({
        text: thaiFirst ? dlgLineTh : dlgLineEn,
        color: color1,
        fontSize: size1,
      });
      subLines.push(line1Spans);
      subLines.push([
        {
          text: `[${thaiFirst ? dlgLineEn : dlgLineTh}]`,
          color: color2,
          fontSize: size2,
        },
      ]);
    } else {
      const lineSpans: PreviewTextSpan[] = [];
      if (showSpeaker) {
        lineSpans.push({ text: `${npcSpeaker}: `, color: npcColor, fontSize: size1 });
      }
      lineSpans.push({ text: dlgLineTh, color: color1, fontSize: size1 });
      subLines.push(lineSpans);
    }

    regions.push({
      id: "dialog-sub",
      label: "ซับฉากสนทนา",
      fontSlot: "dialog",
      x: subX,
      y: subY,
      w: subW,
      h: subH,
      fontSize: size1,
      weight: "regular",
      color: color1,
      align: "center",
      leading: 16,
      stroke: true,
      multiline: true,
      lines: subLines,
    });

    const choiceFont = Math.max(12, Math.round(23 * sc));
    const choiceW = Math.round(545 * sc);
    const choiceH = Math.round(145 * sc);
    const choiceX = Math.round(1183 + chcDx + (CHOICES_RIGHT_X - 1728) * 0);
    const choiceY = Math.round(668 + chcDy);

    if (showSpeaker) {
      regions.push({
        id: "dialog-choice-header",
        label: "ชื่อผู้เลือกตอบ",
        fontSlot: "dialog",
        x: choiceX,
        y: Math.round(633 + chcDy),
        w: Math.round(360 * sc),
        h: Math.round(choiceFont * 1.35),
        fontSize: choiceFont,
        weight: "regular",
        color: geraltColor,
        align: "left",
        leading: 4,
        stroke: true,
        multiline: false,
        lines: [[{ text: `${geraltSpeaker}:`, color: geraltColor }]],
      });
    }

    const choiceLines: PreviewTextSpan[][] = DIALOG_CHOICE_ITEMS.map((item, idx) => {
      const label = isDouble ? `${idx + 1}. ${item.th} [${item.en}]` : `${idx + 1}. ${item.th}`;
      return [
        {
          text: label,
          color: idx === 0 ? "#e6c86e" : "#f2d6b7",
        },
      ];
    });

    regions.push({
      id: "dialog-choices",
      label: "กล่องตัวเลือกบทสนทนา",
      fontSlot: "dialog",
      x: choiceX,
      y: choiceY,
      w: choiceW,
      h: choiceH,
      fontSize: choiceFont,
      weight: "regular",
      color: "#f2d6b7",
      align: "left",
      leading: Math.max(8, Math.round(22 * sc)),
      stroke: true,
      multiline: false,
      lines: choiceLines,
    });
  } else if (sceneId === "gameplay") {
    const size1 = styled ? Math.max(14, options.size1 - 2) : 26;
    const size2 = styled ? Math.max(12, options.size2 - 2) : 26;
    const subDx = styled ? (options.sub_x / 100) * REF_W : 0;
    const subDy = styled ? (options.sub_y / 100) * REF_H : 0;
    const widthPct = styled ? clampSubWidth(options.sub_width) / 100 : 1;

    const subW = Math.round(1180 * widthPct);
    const subH = isDouble ? Math.round(size1 * 1.3 + size2 * 1.3 + 22) : Math.round(size1 * 1.45 + 16);
    const subX = Math.round(REF_W / 2 + subDx - subW / 2);
    const subY = Math.round(SUB_BASE_Y + subDy - subH / 2);

    const showSpeaker = styled ? options.show_speaker_sub : true;
    const ciriColor = styled && options.speaker_colors ? options.speaker_color_ciri : color1;

    const gpLines: PreviewTextSpan[][] = [];
    const thLine = "ต้องรีบไปจากที่นี่แล้ว เดี๋ยวมันจะตามมาทัน!";
    const enLine = "We need to get out of here before it catches up!";
    if (isDouble) {
      gpLines.push([
        ...(showSpeaker ? [{ text: "ซิริ: ", color: thaiFirst ? ciriColor : color1, fontSize: size1 }] : []),
        { text: thaiFirst ? thLine : enLine, color: color1, fontSize: size1 },
      ]);
      gpLines.push([
        { text: `[${thaiFirst ? enLine : thLine}]`, color: color2, fontSize: size2 },
      ]);
    } else {
      gpLines.push([
        ...(showSpeaker ? [{ text: "ซิริ: ", color: ciriColor, fontSize: size1 }] : []),
        { text: thLine, color: color1, fontSize: size1 },
      ]);
    }

    regions.push({
      id: "gameplay-sub",
      label: "ซับระหว่างเล่น",
      fontSlot: "dialog",
      x: subX,
      y: subY,
      w: subW,
      h: subH,
      fontSize: size1,
      weight: "regular",
      color: color1,
      align: "center",
      leading: 8,
      stroke: true,
      multiline: true,
      lines: gpLines,
    });

    const onelinerLines: PreviewTextSpan[][] = isDouble
      ? [
          [{ text: "ชอบจั๊กจั่นมั้ย คุณแค่เคี้ยวมันหรือกลืนมันไปทั้งตัวเลย", color: color1 }],
          [{ text: "[Like crickets? You chew 'em, or swallow 'em whole?]", color: color2 }],
        ]
      : [[{ text: "ชอบจั๊กจั่นมั้ย คุณแค่เคี้ยวมันหรือกลืนมันไปทั้งตัวเลย", color: color1 }]];

    regions.push({
      id: "gameplay-oneliner",
      label: "Oneliner เหนือหัว NPC",
      fontSlot: "dialog",
      x: 720,
      y: 218,
      w: 630,
      h: isDouble ? 84 : 44,
      fontSize: 21,
      weight: "regular",
      color: color1,
      align: "center",
      leading: 10,
      stroke: true,
      multiline: false,
      lines: onelinerLines,
      backgroundPill: false,
    });

    const questMode = resolveNameMode(options, "ชื่อเควส", nameOverride);
    const questTitle = formatProperName("Lilac and Gooseberries", "ไลแลคและกูสเบอร์รี", questMode);
    const charMode = resolveNameMode(options, "ชื่อตัวละคร", nameOverride);
    const inlineChar = options.inline_names && charMode !== "english";
    const yenInline = inlineChar ? "เยนเนเฟอร์" : "Yennefer";
    const objectiveText = isDouble
      ? `ถามนักเดินทางเกี่ยวกับ ${yenInline} [Ask travelers about Yennefer.]`
      : `ถามนักเดินทางเกี่ยวกับ ${yenInline}`;

    regions.push({
      id: "gameplay-quest",
      label: "แถบเควสมุมขวาบน",
      fontSlot: "title",
      x: 1580,
      y: 290,
      w: 310,
      h: 110,
      fontSize: 22,
      weight: "bold",
      color: "#e0b844",
      align: "center",
      leading: 8,
      stroke: true,
      multiline: true,
      lines: [
        [{ text: questTitle, color: "#e0b844", weight: "bold", fontSize: 22 }],
        [{ text: objectiveText, color: "#f2efe9", weight: "regular", fontSize: 19 }],
      ],
    });
  } else if (sceneId === "bestiary") {
    const monsterMode = resolveNameMode(options, "ชื่อมอนสเตอร์", nameOverride);
    const griffinListLabel = formatProperName("Griffins", "กริฟฟิน", monsterMode);
    const griffinTitle = formatProperName("GRIFFINS", "กริฟฟิน", monsterMode);

    regions = [
      {
        id: "bestiary-list",
        label: "รายชื่อสัตว์ประหลาด",
        fontSlot: "title",
        x: 104,
        y: 245,
        w: 520,
        h: 185,
        fontSize: 22,
        weight: "regular",
        color: "#c4aa76",
        align: "left",
        leading: 30,
        stroke: false,
        multiline: false,
        lines: [
          [{ text: "* HYBRIDS (ไฮบริด)", color: "#d9c498", weight: "bold" }],
          [{ text: `        ${griffinListLabel}`, color: "#ffffff", weight: "bold" }],
          [{ text: "* NECROPHAGES (เนโครเฟจ)", color: "#c4aa76" }],
        ],
      },
      {
        id: "bestiary-title",
        label: "หัวข้อสัตว์ประหลาด (Bold)",
        fontSlot: "title",
        x: 1286,
        y: 242,
        w: 540,
        h: 34,
        fontSize: 24,
        weight: "bold",
        color: "#ffffff",
        align: "left",
        leading: 4,
        stroke: false,
        multiline: false,
        lines: [[{ text: griffinTitle, color: "#ffffff", weight: "bold" }]],
      },
      {
        id: "bestiary-quote",
        label: "คำโปรยอ้างอิง (Italic)",
        fontSlot: "title",
        x: 1288,
        y: 286,
        w: 535,
        h: 125,
        fontSize: 21,
        weight: "italic",
        color: "#cfcac0",
        align: "left",
        leading: 16,
        stroke: false,
        multiline: true,
        lines: [
          [
            {
              text: "ใช่, ครึ่งอินทรี ครึ่งแมว เหมือนที่อยู่บน lord's crest ยกเว้นตัวนี้หัววัวแทนที่จะหัวคทาวิเศษ — Griffin โจมตีผู้พบเห็น ไม่ระบุชื่อ",
              color: "#cfcac0",
              weight: "italic",
            },
          ],
        ],
      },
      {
        id: "bestiary-body",
        label: "เนื้อหาคำอธิบาย (Regular + Leading)",
        fontSlot: "title",
        x: 1288,
        y: 452,
        w: 535,
        h: 300,
        fontSize: 21,
        weight: "regular",
        color: "#d6d2c8",
        align: "left",
        leading: 16,
        stroke: false,
        multiline: true,
        lines: [
          [
            {
              text: "Griffin ครั้งหนึ่งเจอได้เฉพาะที่ยอดภูเขาเท่านั้น ที่ที่พวกมันล่ามาร์มอต (กระรอกใหญ่) และ แพะป่า เมื่อมนุษย์บุกรุกดินแดนของพวกมัน เหล่า Griffin จึงหาแหล่งอาหารใหม่ที่อุดมสมบูรณ์และล่าง่ายอย่าง วัว แพะ และคนเลี้ยงแกะ",
              color: "#d6d2c8",
            },
          ],
          [
            { text: "ควรใช้หน้าไม้และอาคม ", color: "#d6d2c8" },
            { text: "Aard", color: CATEGORY_COLORS.signs, weight: "bold" },
            { text: " เพื่อสกัดการพุ่งโฉบจากบนฟ้าของมัน", color: "#d6d2c8" },
          ],
        ],
      },
    ];

    if (isDouble) {
      regions.push({
        id: "bestiary-en",
        label: "คำอธิบายภาษาอังกฤษ (ซับสองภาษา)",
        fontSlot: "title",
        x: 1288,
        y: 795,
        w: 535,
        h: 135,
        fontSize: 21,
        weight: "regular",
        color: "#b8b4aa",
        align: "left",
        leading: 14,
        stroke: false,
        multiline: true,
        lines: [
          [
            {
              text: "[Aye, half-eagle, half-tomcat, just like on the lord's crest. 'Cept this 'un was carryin' me dead cow 'stead of a scepter. — Griffin attack witness, name unknown]",
              color: "#b8b4aa",
            },
          ],
        ],
      });
    }
  } else if (sceneId === "inventory") {
    const itemMode = resolveNameMode(options, "ชื่อไอเทม", nameOverride);
    const potionName = formatProperName("Tawny Owl", "นกฮูกสีน้ำตาล", itemMode);

    regions = [
      {
        id: "inv-tooltip-title",
        label: "ชื่อไอเทมใน Tooltip (Bold)",
        fontSlot: "base",
        x: 454,
        y: 335,
        w: 435,
        h: 34,
        fontSize: 23,
        weight: "bold",
        color: "#4a90d9",
        align: "left",
        leading: 4,
        stroke: false,
        multiline: false,
        lines: [[{ text: potionName, color: "#4a90d9", weight: "bold" }]],
      },
      {
        id: "inv-tooltip-category",
        label: "หมวดหมู่และจำนวนชาร์ต",
        fontSlot: "base",
        x: 455,
        y: 368,
        w: 435,
        h: 28,
        fontSize: 19,
        weight: "regular",
        color: "#9f977a",
        align: "left",
        leading: 4,
        stroke: false,
        multiline: false,
        lines: [[{ text: "น้ำยา   ·   3/3 ชาร์ต", color: "#9f977a" }]],
      },
      {
        id: "inv-tooltip-stats",
        label: "ค่าสถานะไอเทม",
        fontSlot: "base",
        x: 455,
        y: 406,
        w: 435,
        h: 104,
        fontSize: 21,
        weight: "regular",
        color: "#ebe1d6",
        align: "left",
        leading: 12,
        stroke: false,
        multiline: false,
        lines: [
          [{ text: "20/100  ความเป็นพิษ", color: "#ebe1d6" }],
          [{ text: "30 s  ระยะเวลาสถานะ", color: "#ebe1d6" }],
          [{ text: "5 %  ฟื้นฟู Stamina ในการต่อสู้", color: "#ebe1d6" }],
        ],
      },
      {
        id: "inv-tooltip-body",
        label: "คำอธิบายผลและสีหมวดสกิล",
        fontSlot: "base",
        x: 454,
        y: 508,
        w: 435,
        h: 92,
        fontSize: 20,
        weight: "regular",
        color: "#dfdfdf",
        align: "left",
        leading: 10,
        stroke: false,
        multiline: true,
        lines: [
          [
            { text: "เร่งการฟื้นฟู Stamina", color: CATEGORY_COLORS.general, weight: "bold" },
            { text: "  +15% พิษ", color: CATEGORY_COLORS.alchemy, weight: "bold" },
            { text: " / +30% โจมตีเร็ว", color: CATEGORY_COLORS.combat, weight: "bold" },
          ],
          [
            { text: "ไอเท็มคุณภาพดี", color: CATEGORY_COLORS.signs, weight: "bold" },
            { text: "   ·   100 โครน", color: "#ebe1d6" },
          ],
        ],
      },
    ];
  } else if (sceneId === "book") {
    regions = [
      {
        id: "book-title",
        label: "หัวข้อจดหมาย / แผนที่",
        fontSlot: "book",
        x: 630,
        y: 250,
        w: 640,
        h: 36,
        fontSize: 23,
        weight: "bold",
        color: "#ebe6dc",
        align: "center",
        leading: 4,
        stroke: false,
        multiline: false,
        lines: [[{ text: "แผนที่อันที่สองของ EDWIN GRELOFF'S", color: "#ebe6dc", weight: "bold" }]],
      },
      {
        id: "book-body",
        label: "เนื้อความบนหน้าต่างหนังสือ",
        fontSlot: "book",
        x: 633,
        y: 318,
        w: 635,
        h: 340,
        fontSize: 21,
        weight: "regular",
        color: "#f0ece4",
        align: "left",
        leading: 16,
        stroke: false,
        multiline: true,
        lines: [
          [
            {
              text: "Syphilitic ไอ้ลูกหมา! แผนที่แรกของศาสตราจารย์ Atimstein หายไปเมื่อข้าเล่น Gwent และตอนนี้ข้าต้องกลับไปที่ฐานที่ใกล้กับสุสาน Crookback Hills และเริ่มต้นใหม่ ข้าจะทำเครื่องหมายสถานที่ที่ข้าพบบนแผนที่นี้",
              color: "#f0ece4",
            },
          ],
          [
            {
              text: "Edwin Grayloff, ผู้ช่วยอาจารย์ด้านประวัติศาสตร์ธรรมชาติที่วิทยาลัย Oxenfurt",
              color: "#f0ece4",
            },
          ],
        ],
      },
      {
        id: "book-footer",
        label: "ปุ่มปิดด้านล่าง",
        fontSlot: "base",
        x: 840,
        y: 832,
        w: 240,
        h: 32,
        fontSize: 20,
        weight: "regular",
        color: "#e6dfd3",
        align: "center",
        leading: 4,
        stroke: false,
        multiline: false,
        lines: [
          [
            { text: "[ESCAPE] ", color: "#e6dfd3" },
            { text: "กลับ", color: "#c8463a", weight: "bold" },
          ],
        ],
      },
    ];
  } else if (sceneId === "menu") {
    regions = [
      {
        id: "menu-heading",
        label: "หัวข้อเมนูตัวเลือก",
        fontSlot: "base",
        x: 200,
        y: 294,
        w: 266,
        h: 30,
        fontSize: 21,
        weight: "regular",
        color: "#9c9488",
        align: "center",
        leading: 4,
        stroke: false,
        multiline: false,
        lines: [[{ text: "ตัวเลือก", color: "#9c9488" }]],
      },
      {
        id: "menu-nav",
        label: "รายการเมนูหลักด้านซ้าย",
        fontSlot: "base",
        x: 200,
        y: 372,
        w: 266,
        h: 420,
        fontSize: 21,
        weight: "regular",
        color: "#979797",
        align: "center",
        leading: 22,
        stroke: false,
        multiline: false,
        lines: [
          [{ text: "เสียง", color: "#979797" }],
          [{ text: "ตั้งค่าการควบคุม", color: "#979797" }],
          [{ text: "รูปแบบการควบคุม", color: "#979797" }],
          [{ text: "คีย์ลัด", color: "#979797" }],
          [{ text: "เกมเพลย์", color: "#ffffff", weight: "bold" }],
          [{ text: "วิดีโอ", color: "#979797" }],
          [{ text: "ภาษา", color: "#979797" }],
          [{ text: "การเข้าถึง", color: "#979797" }],
          [{ text: "ติดตั้งแล้ว", color: "#979797" }],
          [{ text: "กลับ", color: "#979797" }],
        ],
      },
      {
        id: "menu-options-labels",
        label: "ชื่อรายการตั้งค่า",
        fontSlot: "base",
        x: 593,
        y: 193,
        w: 560,
        h: 600,
        fontSize: 21,
        weight: "regular",
        color: "#d8d3ca",
        align: "left",
        leading: 54,
        stroke: false,
        multiline: false,
        lines: [
          [{ text: "ช่วงเวลาบันทึกอัตโนมัติ (นาที)", color: "#d8d3ca" }],
          [{ text: "Automatic Finishers", color: "#d8d3ca" }],
          [{ text: "รูปแบบการต่อสู้", color: "#d8d3ca" }],
          [{ text: "เลือกเป้าหมายด้วยปุ่มเคลื่อนที่บนคีย์บอร์ด", color: "#d8d3ca" }],
          [{ text: "การตอบสนองการเคลื่อนไหว", color: "#7f7b74" }],
          [{ text: "ศัตรูเก่งขึ้น", color: "#d8d3ca" }],
          [{ text: "ร่ายเวทแบบรวดเร็ว", color: "#d8d3ca" }],
        ],
      },
      {
        id: "menu-options-values",
        label: "ค่าตัวเลือกด้านขวา",
        fontSlot: "base",
        x: 1190,
        y: 193,
        w: 210,
        h: 600,
        fontSize: 21,
        weight: "regular",
        color: "#f2efe9",
        align: "center",
        leading: 54,
        stroke: false,
        multiline: false,
        lines: [
          [{ text: "10", color: "#f2efe9" }],
          [{ text: "เปิด", color: "#f2efe9" }],
          [{ text: "ทันสมัย", color: "#f2efe9" }],
          [{ text: "เปิด", color: "#f2efe9" }],
          [{ text: "ทางเลือก", color: "#7f7b74" }],
          [{ text: "ปิด", color: "#f2efe9" }],
          [{ text: "ร่ายเวทแบบมาตรฐาน", color: "#f2efe9" }],
        ],
      },
    ];
  } else if (sceneId === "inline_names") {
    const size1 = styled ? Math.max(14, options.size1 - 1) : 27;
    const size2 = styled ? Math.max(12, options.size2 - 1) : 27;
    const dlgDx = styled ? (options.dialog_x / 100) * REF_W : 0;
    const dlgDy = styled ? (options.dialog_y / 100) * REF_H : 0;
    const widthPct = styled ? clampSubWidth(options.sub_width) / 100 : 1;

    const charMode = resolveNameMode(options, "ชื่อตัวละคร", nameOverride);
    const placeMode = resolveNameMode(options, "ชื่อเมือง", nameOverride);
    const npcSpeaker = formatProperName("Gaunter O'Dimm", "กอนเตอร์ โอดิม", charMode);
    const inlineChar = options.inline_names && charMode !== "english";
    const inlinePlace = options.inline_names && placeMode !== "english";
    const yenInline = inlineChar ? "เยนเนเฟอร์" : "Yennefer";
    const vengerInline = inlinePlace ? "เวนเกอร์เบิร์ก" : "Vengerberg";
    const dlgLineTh = `${yenInline} แห่ง ${vengerInline} น่ะรึ?`;
    const dlgLineEn = "Yennefer of Vengerberg?";

    const subW = Math.round(SUB_HALF_W * 2 * widthPct);
    const subH = isDouble ? Math.round(size1 * 1.3 + size2 * 1.3 + 22) : Math.round(size1 * 1.45 + 16);
    const subX = Math.round(REF_W / 2 + dlgDx - subW / 2);
    const subY = Math.round(868 + dlgDy - subH / 2);

    const showSpeaker = styled ? options.show_speaker_dialog : false;
    const npcColor = styled && options.speaker_colors ? options.speaker_color_other : color1;

    const subLines: PreviewTextSpan[][] = [];
    if (isDouble) {
      const line1Spans: PreviewTextSpan[] = [];
      if (showSpeaker) {
        line1Spans.push({
          text: `${npcSpeaker}: `,
          color: thaiFirst ? npcColor : color1,
          fontSize: size1,
        });
      }
      line1Spans.push({
        text: thaiFirst ? dlgLineTh : dlgLineEn,
        color: color1,
        fontSize: size1,
      });
      subLines.push(line1Spans);
      subLines.push([
        {
          text: `[${thaiFirst ? dlgLineEn : dlgLineTh}]`,
          color: color2,
          fontSize: size2,
        },
      ]);
    } else {
      const lineSpans: PreviewTextSpan[] = [];
      if (showSpeaker) {
        lineSpans.push({ text: `${npcSpeaker}: `, color: npcColor, fontSize: size1 });
      }
      lineSpans.push({ text: dlgLineTh, color: color1, fontSize: size1 });
      subLines.push(lineSpans);
    }

    regions.push({
      id: "inline-names-sub",
      label: "ซับชื่อตัวละคร/ชื่อเมืองในประโยค",
      fontSlot: "dialog",
      x: subX,
      y: subY,
      w: subW,
      h: subH,
      fontSize: size1,
      weight: "regular",
      color: color1,
      align: "center",
      leading: 16,
      stroke: true,
      multiline: true,
      lines: subLines,
    });
  }

  return regions.map((box) => applyCalibrationOverride(box, cal[box.id]));
}
