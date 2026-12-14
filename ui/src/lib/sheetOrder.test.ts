import { describe, expect, it } from "vitest";
import { COMMUNITY_SHEET_ID } from "./optionsDiff";
import {
  NAME_GROUP_KEY,
  appendCustomSheet,
  buildPriorityRows,
  isDefaultPriorityOrder,
  movePriorityRow,
  resetPriorityOrder,
  sheetKey,
} from "./sheetOrder";
import type { CustomSheetConfig } from "./types";

function makeSheet(sheet_id: string, name: string, tab = ""): CustomSheetConfig {
  return {
    sheet_id,
    name,
    enabled: true,
    tab,
    gid: null,
    name_mode: tab ? "double" : "",
  };
}

const SHEET_MISSING = makeSheet("sheet-missing", "ข้อความที่หายไป");
const SHEET_IMPROVE = makeSheet("sheet-improve", "ปรับปรุงการแปล");
const SHEET_USER_FULL = makeSheet("sheet-user-full", "ตรวจทานทั้งเกม (ชื่อไทย)");
const NAME_CHAR = makeSheet(COMMUNITY_SHEET_ID, "แปลชื่อตัวละคร", "ชื่อตัวละคร");
const NAME_PLACE = makeSheet(COMMUNITY_SHEET_ID, "แปลชื่อเมือง", "ชื่อเมือง");

describe("sheetOrder", () => {
  it("builds priority rows for default order, Issue #34 order, and top-name-group order", () => {
    const defaultList = [SHEET_MISSING, SHEET_IMPROVE, NAME_CHAR, NAME_PLACE];
    expect(buildPriorityRows(defaultList).map((r) => r.key)).toEqual([
      "sheet-missing",
      "sheet-improve",
      NAME_GROUP_KEY,
    ]);

    const issue34List = [SHEET_MISSING, NAME_CHAR, NAME_PLACE, SHEET_USER_FULL];
    expect(buildPriorityRows(issue34List).map((r) => r.key)).toEqual([
      "sheet-missing",
      NAME_GROUP_KEY,
      "sheet-user-full",
    ]);

    const topGroupList = [NAME_CHAR, NAME_PLACE, SHEET_MISSING, SHEET_IMPROVE];
    expect(buildPriorityRows(topGroupList).map((r) => r.key)).toEqual([
      NAME_GROUP_KEY,
      "sheet-missing",
      "sheet-improve",
    ]);
  });

  it("moves a custom sheet above and below the name group without disturbing other rows", () => {
    const initial = [SHEET_MISSING, SHEET_IMPROVE, NAME_CHAR, NAME_PLACE, SHEET_USER_FULL];

    // Move SHEET_USER_FULL up above the name group
    const movedUp = movePriorityRow(initial, sheetKey(SHEET_USER_FULL), -1);
    expect(buildPriorityRows(movedUp).map((r) => r.key)).toEqual([
      "sheet-missing",
      "sheet-improve",
      "sheet-user-full",
      NAME_GROUP_KEY,
    ]);

    // Move SHEET_IMPROVE down below the name group in initial list; SHEET_USER_FULL stays at the end
    const movedDown = movePriorityRow(initial, sheetKey(SHEET_IMPROVE), 1);
    expect(buildPriorityRows(movedDown).map((r) => r.key)).toEqual([
      "sheet-missing",
      NAME_GROUP_KEY,
      "sheet-improve",
      "sheet-user-full",
    ]);
  });

  it("moves the community name group up and down and respects boundaries", () => {
    const initial = [SHEET_MISSING, NAME_CHAR, NAME_PLACE, SHEET_USER_FULL];

    const groupUp = movePriorityRow(initial, NAME_GROUP_KEY, -1);
    expect(groupUp.map((s) => s.tab || s.sheet_id)).toEqual([
      "ชื่อตัวละคร",
      "ชื่อเมือง",
      "sheet-missing",
      "sheet-user-full",
    ]);

    // Already at top -> no-op
    expect(movePriorityRow(groupUp, NAME_GROUP_KEY, -1)).toBe(groupUp);

    const groupDown = movePriorityRow(initial, NAME_GROUP_KEY, 1);
    expect(groupDown.map((s) => s.tab || s.sheet_id)).toEqual([
      "sheet-missing",
      "sheet-user-full",
      "ชื่อตัวละคร",
      "ชื่อเมือง",
    ]);

    // Already at bottom -> no-op
    expect(movePriorityRow(groupDown, NAME_GROUP_KEY, 1)).toBe(groupDown);
  });

  it("appends newly added custom sheets at the very end after the name group", () => {
    const initial = [SHEET_MISSING, NAME_CHAR, NAME_PLACE];
    const next = appendCustomSheet(initial, SHEET_USER_FULL);
    expect(next.map((s) => s.tab || s.sheet_id)).toEqual([
      "sheet-missing",
      "ชื่อตัวละคร",
      "ชื่อเมือง",
      "sheet-user-full",
    ]);
  });

  it("detects and resets priority order to built-in -> name tabs -> user sheets", () => {
    const builtin1 = makeSheet("16rgIGMmFzO1GsS-JdNXbkgTRaEma6LOuR_2EF76-TuQ", "ข้อความที่หายไป");
    const builtin2 = makeSheet("1eDp6YF3kdx9FXc8dfMFhz72QbH9wYJfKRx2gwvD4Wcg", "ปรับปรุงการแปล");
    const charDisabled: CustomSheetConfig = { ...NAME_CHAR, enabled: false, name_mode: "thai" };
    const placeEnabled: CustomSheetConfig = { ...NAME_PLACE, enabled: true, name_mode: "double" };

    const defaultOrder = [builtin1, builtin2, charDisabled, placeEnabled, SHEET_USER_FULL];
    expect(isDefaultPriorityOrder(defaultOrder)).toBe(true);

    // Corrupted / custom-reordered list: name tabs first, user sheet in middle, built-ins reversed
    const reordered = [placeEnabled, charDisabled, SHEET_USER_FULL, builtin2, builtin1];
    expect(isDefaultPriorityOrder(reordered)).toBe(false);

    const reset = resetPriorityOrder(reordered);
    expect(isDefaultPriorityOrder(reset)).toBe(true);
    expect(reset.map((s) => sheetKey(s))).toEqual([
      sheetKey(builtin1),
      sheetKey(builtin2),
      sheetKey(charDisabled),
      sheetKey(placeEnabled),
      sheetKey(SHEET_USER_FULL),
    ]);
    // Preserves enabled & name_mode
    expect(reset[2].enabled).toBe(false);
    expect(reset[2].name_mode).toBe("thai");
    expect(reset[3].enabled).toBe(true);
  });
});
