import { describe, expect, it } from "vitest";
import { EMPTY_QUICK_ANSWERS, evaluateQuickCheck, type QuickAnswers } from "./model";
import { buildFirstDayPackHtml, firstDayPackFileName } from "./firstDayPack";

const perfect: QuickAnswers = {
  holder: "林建国",
  executorName: "林晓梅",
  executorContact: "xiaomei@example.com",
  accounts: "clear",
  finance: "clear",
  memories: "clear",
  credential: "family",
  emergencyContact: "clear",
  drill: "done",
};

const worst: QuickAnswers = {
  holder: "",
  executorName: "",
  executorContact: "",
  accounts: "none",
  finance: "none",
  memories: "none",
  credential: "none",
  emergencyContact: "none",
  drill: "not_yet",
};

describe("2-minute quick check", () => {
  it("gives 100 / ready when every answer is complete", () => {
    const report = evaluateQuickCheck(perfect);
    expect(report.score).toBe(100);
    expect(report.grade).toBe("ready");
    expect(report.gradeLabel).toBe("交接就绪");
    expect(report.findings).toEqual([]);
    expect(report.todayActions).toHaveLength(3);
  });

  it("gives 0 / needs work when nothing is prepared", () => {
    const report = evaluateQuickCheck(worst);
    expect(report.score).toBe(0);
    expect(report.grade).toBe("needs_work");
    expect(report.findings).toHaveLength(3);
    expect(report.todayActions).toHaveLength(3);
  });

  it("scores a typical partial family and puts the biggest gap first", () => {
    const partial: QuickAnswers = {
      ...EMPTY_QUICK_ANSWERS,
      holder: "林建国",
      executorName: "林晓梅",
      executorContact: "13800000001",
      accounts: "vague",
      finance: "clear",
      memories: "vague",
      credential: "self",
      emergencyContact: "vague",
      drill: "not_yet",
    };
    const report = evaluateQuickCheck(partial);
    expect(report.score).toBe(63);
    expect(report.grade).toBe("steady");
    expect(report.findings[0].id).toBe("credential");
    expect(report.todayActions[0]).toContain("东西放在哪");
  });

  it("builds a self-contained printable first-day pack with escaped user input", () => {
    const answers = { ...perfect, holder: '林<建国>&"家"' };
    const report = evaluateQuickCheck(answers);
    const html = buildFirstDayPackHtml(answers, report, new Date("2026-12-25T10:00:00+08:00"));
    expect(html).toContain("2 分钟体检应急行动卡");
    expect(html).toContain("@media print");
    expect(html).toContain("林&lt;建国&gt;&amp;&quot;家&quot;");
    expect(html).not.toContain("<script");
    expect(html).not.toContain("打开即可编辑");
    expect(html).toContain("林晓梅");
    expect(html).toContain("xiaomei@example.com");
    expect(firstDayPackFileName(perfect, new Date("2026-12-25T10:00:00+08:00"))).toBe(
      "digilegacy-first-day-林建国-20261225.html",
    );
  });
});