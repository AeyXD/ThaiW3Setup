import type { FontMixConfig, FontSlot, InstallOptions } from "./types";

export interface FontSlotMeta {
  slot: Exclude<FontSlot, "base">;
  optionKey: "font_dialog" | "font_title" | "font_book";
  label: string;
  description: string;
}

export const FONT_SLOT_META: readonly FontSlotMeta[] = [
  {
    slot: "dialog",
    optionKey: "font_dialog",
    label: "ฉากสนทนา / ซับระหว่างเล่น / กล่องตัวเลือก",
    description: "ซับบทพูด, ชื่อผู้พูด, กล่องตัวเลือก และ Oneliner",
  },
  {
    slot: "title",
    optionKey: "font_title",
    label: "ชื่อ / หัวข้อ (เควส / แผนที่ / Bestiary)",
    description: "แถบเควส, แผนที่โลก, แถบชื่อศัตรู/บอส และสมุดสัตว์ประหลาด",
  },
  {
    slot: "book",
    optionKey: "font_book",
    label: "หนังสือ / จดหมาย / โน้ต / ชื่อสถานที่",
    description: "หน้าต่างอ่านหนังสือ/จดหมาย, ป้ายประกาศ และป้ายชื่อพื้นที่",
  },
] as const;

export interface FontMixPreset {
  id: string;
  label: string;
  description: string;
  font: string;
  font_dialog: string;
  font_title: string;
  font_book: string;
}

export const FONT_MIX_PRESETS: readonly FontMixPreset[] = [
  {
    id: "classic-fantasy",
    label: "คลาสสิกแฟนตาซี",
    description: "ซับอ่านชัด หัวข้อเด่น โน้ตลายมือ",
    font: "CSPraKas",
    font_dialog: "Prompt",
    font_title: "Mahaniyom",
    font_book: "Srisakdi",
  },
  {
    id: "clean-reader",
    label: "อ่านสบายตา",
    description: "เน้นอ่านลื่นทั้งซับและหนังสือ",
    font: "Sarabun",
    font_dialog: "Prompt",
    font_title: "CSPraKas",
    font_book: "",
  },
  {
    id: "witcher-lore",
    label: "สไตล์วิทเชอร์",
    description: "ซับนุ่มตา หัวข้อและหนังสืออารมณ์นิยาย",
    font: "CSPraKas",
    font_dialog: "SuperMarket",
    font_title: "Mahaniyom",
    font_book: "Srisakdi",
  },
] as const;

type FontMixLike = Pick<InstallOptions, "font"> &
  Partial<Pick<InstallOptions, "mix_fonts" | "font_dialog" | "font_title" | "font_book">>;

function resolveSecondary(base: string, enabled: boolean | undefined, val: string | undefined): string | null {
  if (!enabled || !val || val === base) return null;
  return val;
}

export function effectiveFontMix(opts: FontMixLike): FontMixConfig {
  return {
    base: opts.font,
    dialog: resolveSecondary(opts.font, opts.mix_fonts, opts.font_dialog),
    title: resolveSecondary(opts.font, opts.mix_fonts, opts.font_title),
    book: resolveSecondary(opts.font, opts.mix_fonts, opts.font_book),
  };
}

export function effectiveFontForSlot(opts: FontMixLike, slot: FontSlot): string {
  const mix = effectiveFontMix(opts);
  if (slot === "dialog") return mix.dialog ?? mix.base;
  if (slot === "title") return mix.title ?? mix.base;
  if (slot === "book") return mix.book ?? mix.base;
  return mix.base;
}

export function isFontMixActive(opts: FontMixLike): boolean {
  const mix = effectiveFontMix(opts);
  return mix.dialog !== null || mix.title !== null || mix.book !== null;
}

export function uniqueActiveFonts(opts: FontMixLike): string[] {
  const mix = effectiveFontMix(opts);
  const set = new Set<string>([mix.base]);
  if (mix.dialog) set.add(mix.dialog);
  if (mix.title) set.add(mix.title);
  if (mix.book) set.add(mix.book);
  return Array.from(set);
}

export function matchesFontMixPreset(opts: FontMixLike, preset: FontMixPreset): boolean {
  return (
    Boolean(opts.mix_fonts) &&
    opts.font === preset.font &&
    (opts.font_dialog ?? "") === preset.font_dialog &&
    (opts.font_title ?? "") === preset.font_title &&
    (opts.font_book ?? "") === preset.font_book
  );
}

export function formatFontSummary(
  opts: FontMixLike,
  labelFor: (key: string) => string = (k) => k,
): string {
  const mix = effectiveFontMix(opts);
  const baseLabel = labelFor(mix.base);
  const activeSlots = [mix.dialog, mix.title, mix.book].filter((v): v is string => v !== null);
  if (activeSlots.length === 0) {
    return baseLabel;
  }
  if (activeSlots.length === 1) {
    return `${baseLabel} + ${labelFor(activeSlots[0])}`;
  }
  return `ผสมฟอนต์ (${baseLabel} + ${activeSlots.length} กลุ่ม)`;
}
