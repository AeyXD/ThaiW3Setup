import { effectiveFontMix } from "./fontMix";
import type { CustomSheetConfig, InstallOptions } from "./types";

export const COMMUNITY_SHEET_ID = "1kIj-WNi24iy3--NLHNzcIj5szOBXoxHJGdwRQNj0etk";

export const COMMUNITY_NAME_TABS = new Set([
  "ชื่อตัวละคร",
  "ชื่อเมือง",
  "ชื่อเควส",
  "ชื่อสกิล",
  "ชื่อมอนสเตอร์",
  "ชื่อไอเทม",
  "ชื่อการ์ดเกวนต์",
  "ชื่ออื่นๆ",
]);

export function isCommunityNameTab(sheet: CustomSheetConfig): boolean {
  return sheet.sheet_id === COMMUNITY_SHEET_ID && COMMUNITY_NAME_TABS.has(sheet.tab);
}

export function countEnabledNameTabs(opts: InstallOptions): { enabled: number; total: number } {
  const nameSheets = opts.custom_sheets.filter(isCommunityNameTab);
  return {
    enabled: nameSheets.filter((s) => s.enabled).length,
    total: nameSheets.length,
  };
}

export const DEFAULT_SUBTITLE_STYLE_OPTIONS: Pick<
  InstallOptions,
  | "font"
  | "mix_fonts"
  | "font_dialog"
  | "font_title"
  | "font_book"
  | "subtitle_style"
  | "color1"
  | "color2"
  | "size1"
  | "size2"
  | "speaker_colors"
  | "speaker_color_geralt"
  | "speaker_color_ciri"
  | "speaker_color_other"
  | "show_speaker_dialog"
  | "show_speaker_sub"
> = {
  font: "CSPraKas",
  mix_fonts: false,
  font_dialog: "",
  font_title: "",
  font_book: "",
  subtitle_style: true,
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
};

export function isHudCustomized(opts: InstallOptions): boolean {
  return (
    opts.sub_x !== 0 ||
    opts.sub_y !== 0 ||
    opts.dialog_x !== 0 ||
    opts.dialog_y !== 0 ||
    opts.choice_x !== 0 ||
    opts.choice_y !== 0 ||
    opts.sub_width !== 100 ||
    opts.choice_scale !== 100
  );
}

export function getPendingChangeLabels(
  current: InstallOptions,
  installed: InstallOptions | null,
): string[] {
  if (!installed) return [];

  const labels: string[] = [];

  if (
    current.mode !== installed.mode ||
    current.thai_first !== installed.thai_first ||
    current.storybook !== installed.storybook
  ) {
    labels.push("รูปแบบซับและโมดูล");
  }

  const curMix = effectiveFontMix(current);
  const instMix = effectiveFontMix(installed);
  if (
    curMix.base !== instMix.base ||
    curMix.dialog !== instMix.dialog ||
    curMix.title !== instMix.title ||
    curMix.book !== instMix.book ||
    current.subtitle_style !== installed.subtitle_style ||
    current.color1 !== installed.color1 ||
    current.color2 !== installed.color2 ||
    current.size1 !== installed.size1 ||
    current.size2 !== installed.size2 ||
    current.speaker_colors !== installed.speaker_colors ||
    current.speaker_color_geralt !== installed.speaker_color_geralt ||
    current.speaker_color_ciri !== installed.speaker_color_ciri ||
    current.speaker_color_other !== installed.speaker_color_other ||
    current.show_speaker_dialog !== installed.show_speaker_dialog ||
    current.show_speaker_sub !== installed.show_speaker_sub
  ) {
    labels.push("ซับและฟอนต์");
  }

  if (
    current.sub_x !== installed.sub_x ||
    current.sub_y !== installed.sub_y ||
    current.sub_width !== installed.sub_width ||
    current.dialog_x !== installed.dialog_x ||
    current.dialog_y !== installed.dialog_y ||
    current.choice_x !== installed.choice_x ||
    current.choice_y !== installed.choice_y ||
    current.choice_scale !== installed.choice_scale
  ) {
    labels.push("ตำแหน่ง HUD");
  }

  if (
    current.inline_names !== installed.inline_names ||
    JSON.stringify(current.custom_sheets) !== JSON.stringify(installed.custom_sheets)
  ) {
    labels.push("คำแปลและชื่อเฉพาะ");
  }

  if (
    JSON.stringify([...current.compat].sort()) !== JSON.stringify([...installed.compat].sort()) ||
    JSON.stringify(current.compat_sources) !== JSON.stringify(installed.compat_sources)
  ) {
    labels.push("แพตช์ใช้ร่วม");
  }

  if (current.slot !== installed.slot) {
    labels.push("ช่องภาษาเกม");
  }

  return labels;
}
