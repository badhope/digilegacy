import raw from "../../../../content/procedures/procedures.json";
import type { FirstDayScenario } from "@/features/first-day/model";
import type { PolicyProvenance } from "@/platform/types";

export type ProcedureCategory = "government" | "finance" | "platform" | "legal" | "funeral";
export type ProcedureLifecycle = "alive" | "after_death";

export interface ProcedureSource {
  title: string;
  url: string;
}

export interface ProcedureCard {
  id: string;
  category: ProcedureCategory;
  title: string;
  summary: string;
  steps: string[];
  materials: string;
  officialEntry: string;
  hotline: string;
  sources: ProcedureSource[];
  lifecycle: ProcedureLifecycle;
  provenance: PolicyProvenance["status"];
  verifiedAt: string;
  nextReviewAt: string;
  regionNote: string;
  scenarios: FirstDayScenario[];
}

export const PROCEDURES = raw as ProcedureCard[];

export const PROCEDURE_CATEGORIES: Array<{ id: ProcedureCategory | "all"; label: string }> = [
  { id: "all", label: "全部" },
  { id: "government", label: "政务" },
  { id: "finance", label: "金融" },
  { id: "platform", label: "通信 / 平台" },
  { id: "legal", label: "公证 / 法律" },
  { id: "funeral", label: "身后事" },
];

const SCENARIO_ORDER: Record<FirstDayScenario, string[]> = {
  phone_unreachable: ["mobile-carrier-alive", "wechat-alipay-alive", "bank-card-alive"],
  hospital: ["bank-deposit-alive", "medical-insurance-alive", "housing-fund-illness"],
  first_day: [
    "death-certificate",
    "funeral-official",
    "social-security",
    "bank-deposit",
    "housing-fund",
    "notary-inheritance",
    "wechat-alipay",
    "mobile-carrier",
  ],
};

export function proceduresForScenario(scenario: FirstDayScenario): ProcedureCard[] {
  const order = SCENARIO_ORDER[scenario] ?? [];
  return PROCEDURES.filter((item) => item.scenarios.includes(scenario)).sort((a, b) => {
    const ai = order.indexOf(a.id);
    const bi = order.indexOf(b.id);
    return (ai === -1 ? 999 : ai) - (bi === -1 ? 999 : bi);
  });
}

export function proceduresByCategory(category: ProcedureCategory | "all"): ProcedureCard[] {
  if (category === "all") return PROCEDURES;
  return PROCEDURES.filter((item) => item.category === category);
}

export function procedureCategoryLabel(category: ProcedureCategory): string {
  return PROCEDURE_CATEGORIES.find((item) => item.id === category)?.label ?? category;
}

export function procedureProvenanceLabel(status: ProcedureCard["provenance"]): string {
  if (status === "verified") return "已核对官方来源";
  if (status === "source_cited") return "已标注来源，待逐项核实";
  if (status === "disputed") return "有争议，先问官方";
  return "未核实";
}

export function procedureProvenanceTone(status: ProcedureCard["provenance"]): "ready" | "planned" | "warn" | "danger" {
  if (status === "verified") return "ready";
  if (status === "source_cited") return "planned";
  if (status === "disputed") return "danger";
  return "warn";
}
export function procedureLifecycleLabel(lifecycle: ProcedureLifecycle): string {
  return lifecycle === "alive" ? "生前应急" : "身后继承";
}
