import { describe, expect, it } from "vitest";
import {
  PROCEDURES,
  PROCEDURE_CATEGORIES,
  proceduresByCategory,
  proceduresForScenario,
  procedureCategoryLabel,
  procedureLifecycleLabel,
  procedureProvenanceLabel,
} from "./catalog";

describe("official procedure catalog", () => {
  it("keeps complete, sourced official entries with valid metadata", () => {
    expect(PROCEDURES).toHaveLength(14);
    expect(new Set(PROCEDURES.map((item) => item.id)).size).toBe(14);
    const validScenarios = new Set(["phone_unreachable", "hospital", "first_day"]);
    const validCategories = new Set(PROCEDURE_CATEGORIES.map((item) => item.id));
    const validProvenance = new Set(["verified", "source_cited", "unverified", "disputed"]);
    const validLifecycle = new Set(["alive", "after_death"]);
    for (const item of PROCEDURES) {
      expect(item.title.length, item.id).toBeGreaterThan(3);
      expect(item.summary.length, item.id).toBeGreaterThan(15);
      expect(item.steps.length, item.id).toBeGreaterThanOrEqual(2);
      expect(item.materials.length, item.id).toBeGreaterThan(8);
      expect(item.officialEntry.length, item.id).toBeGreaterThan(3);
      expect(item.hotline.length, item.id).toBeGreaterThan(2);
      expect(item.regionNote.length, item.id).toBeGreaterThan(10);
      expect(item.verifiedAt, item.id).toBe("2026-12-26");
      expect(item.nextReviewAt, item.id).toBe("2027-03-26");
      expect(validLifecycle.has(item.lifecycle), item.id).toBe(true);
      expect(validCategories.has(item.category), item.id).toBe(true);
      expect(validProvenance.has(item.provenance), item.id).toBe(true);
      expect(item.sources.length, item.id).toBeGreaterThanOrEqual(1);
      for (const source of item.sources) {
        expect(source.url.startsWith("https://"), `${item.id}: ${source.url}`).toBe(true);
        expect(source.title.length, item.id).toBeGreaterThan(3);
      }
      expect(item.scenarios.length, item.id).toBeGreaterThanOrEqual(1);
      for (const scenario of item.scenarios) {
        expect(validScenarios.has(scenario), `${item.id}: ${scenario}`).toBe(true);
      }
      if (item.lifecycle === "alive") {
        expect(item.scenarios, item.id).not.toContain("first_day");
      } else {
        expect(item.scenarios, item.id).toEqual(["first_day"]);
      }
    }
  });

  it("orders the right first three paths for each emergency", () => {
    expect(proceduresForScenario("phone_unreachable").map((item) => item.id)).toEqual([
      "mobile-carrier-alive",
      "wechat-alipay-alive",
      "bank-card-alive",
    ]);
    expect(proceduresForScenario("hospital").map((item) => item.id)).toEqual([
      "bank-deposit-alive",
      "medical-insurance-alive",
      "housing-fund-illness",
    ]);
    for (const scenario of ["phone_unreachable", "hospital"] as const) {
      for (const item of proceduresForScenario(scenario)) {
        expect(item.lifecycle, `${scenario}: ${item.id}`).toBe("alive");
      }
    }
    const firstDay = proceduresForScenario("first_day").map((item) => item.id);
    expect(firstDay.slice(0, 3)).toEqual(["death-certificate", "funeral-official", "social-security"]);
    expect(firstDay).toContain("bank-deposit");
    expect(firstDay).toContain("housing-fund");
    expect(firstDay).toContain("notary-inheritance");
    expect(firstDay).toContain("wechat-alipay");
    expect(firstDay).toContain("mobile-carrier");
    expect(proceduresForScenario("first_day")).toHaveLength(8);
    for (const item of proceduresForScenario("first_day")) {
      expect(item.lifecycle, item.id).toBe("after_death");
    }
    const aliveIds = new Set(
      [...proceduresForScenario("phone_unreachable"), ...proceduresForScenario("hospital")].map((item) => item.id),
    );
    expect(firstDay.some((id) => aliveIds.has(id))).toBe(false);
  });

  it("filters by category and exposes honest provenance labels", () => {
    expect(proceduresByCategory("all")).toHaveLength(14);
    expect(proceduresByCategory("funeral").map((item) => item.id)).toEqual(["funeral-official"]);
    expect(proceduresByCategory("platform").map((item) => item.id)).toEqual([
      "mobile-carrier",
      "wechat-alipay",
      "mobile-carrier-alive",
      "wechat-alipay-alive",
    ]);
    expect(proceduresByCategory("finance")).toHaveLength(5);
    expect(proceduresByCategory("government")).toHaveLength(3);
    expect(procedureLifecycleLabel("alive")).toBe("生前应急");
    expect(procedureLifecycleLabel("after_death")).toBe("身后继承");
    expect(PROCEDURES.filter((item) => item.provenance === "verified")).toHaveLength(6);
    expect(PROCEDURES.filter((item) => item.provenance === "source_cited")).toHaveLength(8);
    expect(procedureCategoryLabel("finance")).toBe("金融");
    expect(procedureProvenanceLabel("verified")).toContain("已核对");
    expect(procedureProvenanceLabel("source_cited")).toContain("待逐项核实");
    expect(procedureProvenanceLabel("unverified")).toBe("未核实");
  });

  it("keeps official-only boundaries for funeral and bank entries", () => {
    const funeral = PROCEDURES.find((item) => item.id === "funeral-official")!;
    expect(funeral.summary).toContain("不推荐商业");
    expect(funeral.regionNote).toContain("不收取任何转介费用");
    expect(funeral.sources.some((source) => source.url.includes("chaozhou.gov.cn"))).toBe(true);
    const bank = PROCEDURES.find((item) => item.id === "bank-deposit")!;
    expect(bank.summary).toContain("5 万元");
    expect(bank.sources.some((source) => source.url.includes("nfra.gov.cn"))).toBe(true);
    expect(bank.regionNote).toContain("2024-06-01");
    expect(bank.regionNote).toContain("仅适用于身故后");
    const aliveBank = PROCEDURES.find((item) => item.id === "bank-deposit-alive")!;
    expect(aliveBank.lifecycle).toBe("alive");
    expect(aliveBank.regionNote).toContain("持有人在世");
    expect(aliveBank.steps.join(" ")).toContain("不要猜密码");
  });
});