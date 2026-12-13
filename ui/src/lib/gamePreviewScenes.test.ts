import { describe, expect, it } from "vitest";
import { mockIpc } from "../mocks/mockIpc";
import {
  buildSceneRegions,
  CATEGORY_COLORS,
  PREVIEW_SCENE_LIST,
  serializeCalibrationJson,
} from "./gamePreviewScenes";
import { REF_H, REF_W } from "./hudMath";

describe("gamePreviewScenes", () => {
  it("builds valid 1920x1080 regions for all 6 scenes", async () => {
    const opts = await mockIpc.loadOptions();
    expect(PREVIEW_SCENE_LIST).toHaveLength(7);

    for (const meta of PREVIEW_SCENE_LIST) {
      const regions = buildSceneRegions(meta.id, opts);
      expect(regions.length).toBeGreaterThan(0);
      for (const box of regions) {
        expect(box.x).toBeGreaterThanOrEqual(0);
        expect(box.y).toBeGreaterThanOrEqual(0);
        expect(box.x + box.w).toBeLessThanOrEqual(REF_W);
        expect(box.y + box.h).toBeLessThanOrEqual(REF_H);
        expect(box.fontSize).toBeGreaterThanOrEqual(12);
        expect(box.lines.length).toBeGreaterThan(0);
      }
    }
  });

  it("resets dialog and gameplay styles to game defaults when subtitle_style is off", async () => {
    const base = await mockIpc.loadOptions();
    const styled = {
      ...base,
      subtitle_style: true,
      color1: "#00FFAA",
      color2: "#FFAA00",
      size1: 36,
      size2: 32,
      dialog_x: 10,
      dialog_y: -15,
      show_speaker_dialog: true,
    };
    const unstyled = { ...styled, subtitle_style: false };

    const rStyled = buildSceneRegions("dialog", styled);
    const rUnstyled = buildSceneRegions("dialog", unstyled);

    const subStyled = rStyled.find((r) => r.id === "dialog-sub")!;
    const subUnstyled = rUnstyled.find((r) => r.id === "dialog-sub")!;
    expect(subStyled.fontSize).toBe(35);
    expect(subUnstyled.fontSize).toBe(27);
    expect(subUnstyled.color).toBe("#FFFFFF");
    expect(subUnstyled.x).not.toBe(subStyled.x);
    expect(rUnstyled.some((r) => r.id === "dialog-choice-header")).toBe(false);
  });

  it("switches double vs thai mode and thai_first order accurately", async () => {
    const base = await mockIpc.loadOptions();
    const doubleEnFirst = { ...base, mode: "double" as const, thai_first: false };
    const thaiOnly = { ...base, mode: "thai" as const };

    const dSub = buildSceneRegions("dialog", doubleEnFirst).find((r) => r.id === "dialog-sub")!;
    expect(dSub.lines).toHaveLength(2);
    expect(dSub.lines[0].map((s) => s.text).join("")).toContain("Hah. It'll lift your spirits.");

    const tSub = buildSceneRegions("dialog", thaiOnly).find((r) => r.id === "dialog-sub")!;
    expect(tSub.lines).toHaveLength(1);
    expect(tSub.lines[0].map((s) => s.text).join("")).toContain("มันจะช่วยให้ท่านรู้สึกกระชุ่มกระชวยขึ้น");
  });

  it("formats proper names according to nameModeOverride and uses category colors", async () => {
    const base = await mockIpc.loadOptions();

    const doubleBestiary = buildSceneRegions("bestiary", base, { nameModeOverride: "double" });
    expect(doubleBestiary.find((r) => r.id === "bestiary-title")!.lines[0][0].text).toBe(
      "GRIFFINS (กริฟฟิน)",
    );

    const thaiBestiary = buildSceneRegions("bestiary", base, { nameModeOverride: "thai" });
    expect(thaiBestiary.find((r) => r.id === "bestiary-title")!.lines[0][0].text).toBe("กริฟฟิน");

    const enBestiary = buildSceneRegions("bestiary", base, { nameModeOverride: "english" });
    expect(enBestiary.find((r) => r.id === "bestiary-title")!.lines[0][0].text).toBe("GRIFFINS");

    const inv = buildSceneRegions("inventory", base);
    const bodyColors = inv
      .find((r) => r.id === "inv-tooltip-body")!
      .lines.flat()
      .map((s) => s.color);
    expect(bodyColors).toContain(CATEGORY_COLORS.combat);
    expect(bodyColors).toContain(CATEGORY_COLORS.signs);
    expect(bodyColors).toContain(CATEGORY_COLORS.alchemy);
    expect(bodyColors).toContain(CATEGORY_COLORS.general);

    const book = buildSceneRegions("book", base);
    const bookTitle = book.find((r) => r.id === "book-title")!;
    expect(bookTitle.color).toBe("#ebe6dc");
    expect(bookTitle.stroke).toBe(false);
  });

  it("applies calibration overrides and serializes calibration JSON", async () => {
    const base = await mockIpc.loadOptions();
    const calibration = {
      "book-title": { x: 640, y: 255, fontSize: 24 },
    };
    const regions = buildSceneRegions("book", base, { calibration });
    const title = regions.find((r) => r.id === "book-title")!;
    expect(title.x).toBe(640);
    expect(title.y).toBe(255);
    expect(title.fontSize).toBe(24);

    const json = JSON.parse(serializeCalibrationJson("book", regions, calibration));
    expect(json.scene).toBe("book");
    expect(json.regions.find((r: { id: string }) => r.id === "book-title").fontSize).toBe(24);
  });

  it("assigns expected fontSlot values across all 6 scenes", async () => {
    const base = await mockIpc.loadOptions();
    const byId = (scene: Parameters<typeof buildSceneRegions>[0], id: string) =>
      buildSceneRegions(scene, base).find((r) => r.id === id)?.fontSlot;

    expect(byId("dialog", "dialog-sub")).toBe("dialog");
    expect(byId("dialog", "dialog-choices")).toBe("dialog");
    expect(byId("gameplay", "gameplay-sub")).toBe("dialog");
    expect(byId("gameplay", "gameplay-quest")).toBe("title");
    expect(byId("bestiary", "bestiary-title")).toBe("title");
    expect(byId("inventory", "inv-tooltip-title")).toBe("base");
    expect(byId("book", "book-body")).toBe("book");
    expect(byId("book", "book-footer")).toBe("base");
    expect(byId("menu", "menu-nav")).toBe("base");
    expect(byId("inline_names", "inline-names-sub")).toBe("dialog");
  });

  it("reflects inline_names and character tab state in gameplay quest preview", async () => {
    const base = await mockIpc.loadOptions();
    const withCharEnabled = {
      ...base,
      inline_names: true,
      mode: "double" as const,
      custom_sheets: base.custom_sheets.map((s) =>
        s.tab === "ชื่อตัวละคร" ? { ...s, enabled: true } : s,
      ),
    };
    const questOn = buildSceneRegions("gameplay", withCharEnabled).find(
      (r) => r.id === "gameplay-quest",
    )!;
    expect(questOn.lines[1][0].text).toBe(
      "ถามนักเดินทางเกี่ยวกับ เยนเนเฟอร์ [Ask travelers about Yennefer.]",
    );

    const questOff = buildSceneRegions("gameplay", {
      ...withCharEnabled,
      inline_names: false,
    }).find((r) => r.id === "gameplay-quest")!;
    expect(questOff.lines[1][0].text).toBe(
      "ถามนักเดินทางเกี่ยวกับ Yennefer [Ask travelers about Yennefer.]",
    );

    const charDisabled = buildSceneRegions("gameplay", {
      ...withCharEnabled,
      custom_sheets: withCharEnabled.custom_sheets.map((s) =>
        s.tab === "ชื่อตัวละคร" ? { ...s, enabled: false } : s,
      ),
    }).find((r) => r.id === "gameplay-quest")!;
    expect(charDisabled.lines[1][0].text).toBe(
      "ถามนักเดินทางเกี่ยวกับ Yennefer [Ask travelers about Yennefer.]",
    );
  });

  it("renders character and place names independently in inline_names scene", async () => {
    const base = await mockIpc.loadOptions();
    const bothEnabled = {
      ...base,
      inline_names: true,
      mode: "double" as const,
      thai_first: true,
      custom_sheets: base.custom_sheets.map((s) =>
        s.tab === "ชื่อตัวละคร" || s.tab === "ชื่อเมือง" ? { ...s, enabled: true } : s,
      ),
    };
    const subBoth = buildSceneRegions("inline_names", bothEnabled).find(
      (r) => r.id === "inline-names-sub",
    )!;
    expect(subBoth.lines[0].map((s) => s.text).join("")).toContain(
      "เยนเนเฟอร์ แห่ง เวนเกอร์เบิร์ก น่ะรึ?",
    );
    expect(subBoth.lines[1].map((s) => s.text).join("")).toBe("[Yennefer of Vengerberg?]");

    const placeDisabled = {
      ...bothEnabled,
      custom_sheets: bothEnabled.custom_sheets.map((s) =>
        s.tab === "ชื่อเมือง" ? { ...s, enabled: false } : s,
      ),
    };
    const subNoPlace = buildSceneRegions("inline_names", placeDisabled).find(
      (r) => r.id === "inline-names-sub",
    )!;
    expect(subNoPlace.lines[0].map((s) => s.text).join("")).toContain(
      "เยนเนเฟอร์ แห่ง Vengerberg น่ะรึ?",
    );

    const charDisabled = {
      ...bothEnabled,
      custom_sheets: bothEnabled.custom_sheets.map((s) =>
        s.tab === "ชื่อตัวละคร" ? { ...s, enabled: false } : s,
      ),
    };
    const subNoChar = buildSceneRegions("inline_names", charDisabled).find(
      (r) => r.id === "inline-names-sub",
    )!;
    expect(subNoChar.lines[0].map((s) => s.text).join("")).toContain(
      "Yennefer แห่ง เวนเกอร์เบิร์ก น่ะรึ?",
    );

    const inlineOff = buildSceneRegions("inline_names", {
      ...bothEnabled,
      inline_names: false,
    }).find((r) => r.id === "inline-names-sub")!;
    expect(inlineOff.lines[0].map((s) => s.text).join("")).toContain(
      "Yennefer แห่ง Vengerberg น่ะรึ?",
    );
    expect(inlineOff.lines[1].map((s) => s.text).join("")).toBe("[Yennefer of Vengerberg?]");
  });
});
