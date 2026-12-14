import { beforeEach, describe, expect, it } from "vitest";
import { mockIpc } from "../mocks/mockIpc";
import { getAppInfo, getSurveyState, markSurveySeen, submitSurveyVote } from "./ipc";

describe("ipc mock fallback", () => {
  beforeEach(() => {
    mockIpc.resetSurvey();
  });

  it("returns valid AppInfo outside Tauri runtime", async () => {
    const info = await getAppInfo();
    expect(info.name).toBe("ThaiW3Setup");
    expect(info.version).toBe("0.7.2");
    expect(info.dataDir).toContain("ThaiW3Setup");
  });

  it("supports one-time popup, voting, and changing vote in mock survey flow", async () => {
    const initial = await getSurveyState();
    expect(initial.configured).toBe(true);
    expect(initial.isOpen).toBe(true);
    expect(initial.shouldAutoPopup).toBe(true);
    expect(initial.myChoice).toBeNull();
    expect(initial.counts).toBeNull();

    await markSurveySeen();
    const afterSkip = await getSurveyState();
    expect(afterSkip.seen).toBe(true);
    expect(afterSkip.shouldAutoPopup).toBe(false);

    const voted = await submitSurveyVote("community_manual");
    expect(voted.myChoice).toBe("community_manual");
    expect(voted.counts).not.toBeNull();
    const totalAfterFirstVote = voted.counts!.total;
    const manualAfterFirst = voted.counts!.communityManual;

    const switched = await submitSurveyVote("ai_day1");
    expect(switched.myChoice).toBe("ai_day1");
    expect(switched.counts!.total).toBe(totalAfterFirstVote);
    expect(switched.counts!.communityManual).toBe(manualAfterFirst - 1);
  });
});
