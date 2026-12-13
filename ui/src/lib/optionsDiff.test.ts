import { describe, expect, it } from "vitest";
import {
  countEnabledNameTabs,
  DEFAULT_SUBTITLE_STYLE_OPTIONS,
  getPendingChangeLabels,
  isHudCustomized,
} from "./optionsDiff";
import type { InstallOptions } from "./types";

function makeOptions(patch: Partial<InstallOptions> = {}): InstallOptions {
  return {
    game_path: "C:\\Games\\The Witcher 3",
    ...DEFAULT_SUBTITLE_STYLE_OPTIONS,
    mode: "double",
    thai_first: true,
    inline_names: true,
    storybook: true,
    thai_logo: false,
    sub_x: 0,
    sub_y: 0,
    sub_width: 100,
    dialog_x: 0,
    dialog_y: 0,
    choice_x: 0,
    choice_y: 0,
    choice_scale: 100,
    layout_bg: "photo1",
    hide_upgrade_notice_v2: false,
    hide_done_notice_v2: false,
    slot: "tr",
    compat: [],
    compat_sources: {},
    custom_sheets: [
      {
        sheet_id: "1kIj-WNi24iy3--NLHNzcIj5szOBXoxHJGdwRQNj0etk",
        name: "ชื่อตัวละคร",
        enabled: true,
        tab: "ชื่อตัวละคร",
        gid: 0,
        name_mode: "double",
      },
      {
        sheet_id: "1kIj-WNi24iy3--NLHNzcIj5szOBXoxHJGdwRQNj0etk",
        name: "ชื่อเมือง",
        enabled: false,
        tab: "ชื่อเมือง",
        gid: 1,
        name_mode: "double",
      },
    ],
    known_default_sheets: [],
    ...patch,
  };
}

describe("optionsDiff", () => {
  it("returns empty pending labels when installed options are null or identical", () => {
    const base = makeOptions();
    expect(getPendingChangeLabels(base, null)).toEqual([]);
    expect(getPendingChangeLabels(base, makeOptions())).toEqual([]);
  });

  it("detects changed option groups cleanly", () => {
    const installed = makeOptions();
    const current = makeOptions({
      mode: "thai",
      font: "Prompt",
      dialog_y: -4,
      slot: "en",
    });
    expect(getPendingChangeLabels(current, installed)).toEqual([
      "รูปแบบซับและโมดูล",
      "ซับและฟอนต์",
      "ตำแหน่ง HUD",
      "ช่องภาษาเกม",
    ]);
  });

  it("reports HUD customization state accurately", () => {
    expect(isHudCustomized(makeOptions())).toBe(false);
    expect(isHudCustomized(makeOptions({ sub_width: 110 }))).toBe(true);
    expect(isHudCustomized(makeOptions({ choice_x: -2 }))).toBe(true);
  });

  it("counts enabled community name tabs", () => {
    expect(countEnabledNameTabs(makeOptions())).toEqual({ enabled: 1, total: 2 });
  });

  it("detects mix-font changes without false positives when secondary slots are empty", () => {
    const base = makeOptions();
    const mixOffToEmptyOn = makeOptions({ mix_fonts: true });
    expect(getPendingChangeLabels(mixOffToEmptyOn, base)).toEqual([]);

    const mixChanged = makeOptions({
      mix_fonts: true,
      font_dialog: "Prompt",
      font_book: "Srisakdi",
    });
    expect(getPendingChangeLabels(mixChanged, base)).toEqual(["ซับและฟอนต์"]);
  });

  it("detects inline_names toggle under proper-name changes", () => {
    const base = makeOptions({ inline_names: true });
    const toggled = makeOptions({ inline_names: false });
    expect(getPendingChangeLabels(toggled, base)).toEqual(["คำแปลและชื่อเฉพาะ"]);
  });
});
