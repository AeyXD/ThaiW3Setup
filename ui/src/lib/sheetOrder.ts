import { COMMUNITY_SHEET_ID, isCommunityNameTab } from "./optionsDiff";
import type { CustomSheetConfig } from "./types";

export const NAME_GROUP_KEY = "__community_name_tabs__";

export const DEFAULT_BUILTIN_REGULAR_KEYS: readonly string[] = [
  "16rgIGMmFzO1GsS-JdNXbkgTRaEma6LOuR_2EF76-TuQ",
  "1X2VOm21x5ow_duSutaXV3AsCdz2YT1RVZZQoiPZHp14",
  "1eDp6YF3kdx9FXc8dfMFhz72QbH9wYJfKRx2gwvD4Wcg",
  "1FDNdc-p0VJfv3ksoIAhl554jOdpecE6zw6io9tl5jPo",
  "19uVPHxzMBwCxpnjKqakNkBqxSOm2CH173L4wpwiUjS0",
  `${COMMUNITY_SHEET_ID}#Untranslated`,
  "1OOE6UWlNKStiXNJmRq68JjUnvSdxu7tFJ1q-p4npWjQ",
];

export const DEFAULT_NAME_TAB_ORDER: readonly string[] = [
  "ชื่อตัวละคร",
  "ชื่อเมือง",
  "ชื่อเควส",
  "ชื่อสกิล",
  "ชื่อมอนสเตอร์",
  "ชื่อไอเทม",
  "ชื่อการ์ดเกวนต์",
  "ชื่ออื่นๆ",
];

export type PriorityRow =
  | { kind: "sheet"; key: string; sheet: CustomSheetConfig }
  | { kind: "name_group"; key: typeof NAME_GROUP_KEY; sheets: CustomSheetConfig[] };

export function sheetKey(s: CustomSheetConfig): string {
  return s.tab ? `${s.sheet_id}#${s.tab}` : s.sheet_id;
}

/**
 * Collapses all community name-tab entries into a single `name_group` row at
 * the position of the first name tab so the UI can display and reorder them
 * relative to other custom sheets while preserving exact `custom_sheets` order.
 */
export function buildPriorityRows(sheets: CustomSheetConfig[]): PriorityRow[] {
  const nameSheets = sheets.filter(isCommunityNameTab);
  const rows: PriorityRow[] = [];
  let emittedNameGroup = false;

  for (const sheet of sheets) {
    if (isCommunityNameTab(sheet)) {
      if (!emittedNameGroup) {
        rows.push({ kind: "name_group", key: NAME_GROUP_KEY, sheets: nameSheets });
        emittedNameGroup = true;
      }
      continue;
    }
    rows.push({ kind: "sheet", key: sheetKey(sheet), sheet });
  }

  return rows;
}

export function flattenPriorityRows(rows: PriorityRow[]): CustomSheetConfig[] {
  const out: CustomSheetConfig[] = [];
  for (const row of rows) {
    if (row.kind === "name_group") {
      out.push(...row.sheets);
    } else {
      out.push(row.sheet);
    }
  }
  return out;
}

export function movePriorityRow(
  sheets: CustomSheetConfig[],
  rowKey: string,
  delta: -1 | 1,
): CustomSheetConfig[] {
  const rows = buildPriorityRows(sheets);
  const idx = rows.findIndex((r) => r.key === rowKey);
  const nextIdx = idx + delta;
  if (idx < 0 || nextIdx < 0 || nextIdx >= rows.length) {
    return sheets;
  }
  const reordered = [...rows];
  const [removed] = reordered.splice(idx, 1);
  reordered.splice(nextIdx, 0, removed);
  return flattenPriorityRows(reordered);
}

export function appendCustomSheet(
  sheets: CustomSheetConfig[],
  created: CustomSheetConfig,
): CustomSheetConfig[] {
  return [...sheets, created];
}

export function resetPriorityOrder(sheets: CustomSheetConfig[]): CustomSheetConfig[] {
  const builtinOrder = new Map(DEFAULT_BUILTIN_REGULAR_KEYS.map((k, i) => [k, i]));
  const nameOrder = new Map(DEFAULT_NAME_TAB_ORDER.map((tab, i) => [tab, i]));

  const builtinRegular: { sheet: CustomSheetConfig; rank: number; orig: number }[] = [];
  const nameTabs: { sheet: CustomSheetConfig; rank: number; orig: number }[] = [];
  const userCustom: CustomSheetConfig[] = [];

  sheets.forEach((sheet, orig) => {
    if (isCommunityNameTab(sheet)) {
      nameTabs.push({
        sheet,
        rank: nameOrder.get(sheet.tab) ?? Number.MAX_SAFE_INTEGER,
        orig,
      });
    } else {
      const rank = builtinOrder.get(sheetKey(sheet));
      if (rank !== undefined) {
        builtinRegular.push({ sheet, rank, orig });
      } else {
        userCustom.push(sheet);
      }
    }
  });

  builtinRegular.sort((a, b) => a.rank - b.rank || a.orig - b.orig);
  nameTabs.sort((a, b) => a.rank - b.rank || a.orig - b.orig);

  return [
    ...builtinRegular.map((x) => x.sheet),
    ...nameTabs.map((x) => x.sheet),
    ...userCustom,
  ];
}

export function isDefaultPriorityOrder(sheets: CustomSheetConfig[]): boolean {
  const expected = resetPriorityOrder(sheets);
  return (
    sheets.length === expected.length &&
    sheets.every((s, i) => sheetKey(s) === sheetKey(expected[i]))
  );
}
