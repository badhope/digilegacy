import type { Asset, AssetKind, Heir, Policy, PolicyProvenance } from "@/platform/types";

export type FirstDayScenario = "phone_unreachable" | "hospital" | "first_day";

export const FIRST_DAY_SCENARIOS: FirstDayScenario[] = ["phone_unreachable", "hospital", "first_day"];
export const FIRST_DAY_TOP_ASSETS = 5;

/** Only the first-day-after-death scenario may show inheritance / deceased-holder policies. */
export function isInheritanceScenario(scenario: FirstDayScenario): boolean {
  return scenario === "first_day";
}

const PRIORITY_KINDS: Record<FirstDayScenario, AssetKind[]> = {
  phone_unreachable: [
    "account",
    "device",
    "identity",
    "file",
    "financial",
    "domain",
    "subscription",
    "virtual_item",
    "membership",
    "intellectual_property",
    "physical",
    "real_estate",
    "vehicle",
    "business",
    "other",
  ],
  hospital: [
    "financial",
    "identity",
    "account",
    "physical",
    "real_estate",
    "vehicle",
    "business",
    "file",
    "domain",
    "device",
    "subscription",
    "membership",
    "virtual_item",
    "intellectual_property",
    "other",
  ],
  first_day: [
    "identity",
    "financial",
    "account",
    "file",
    "domain",
    "physical",
    "real_estate",
    "vehicle",
    "business",
    "device",
    "subscription",
    "membership",
    "virtual_item",
    "intellectual_property",
    "other",
  ],
};

export type FirstDayGap =
  | "no_holder"
  | "no_heirs"
  | "no_primary"
  | "no_primary_contact"
  | "missing_credentials"
  | "no_assets";

export interface FirstDayContact {
  id: string;
  name: string;
  role: string;
  phone: string;
  email: string;
  isPrimary: boolean;
  missingContact: boolean;
}

export interface FirstDayAsset {
  asset: Asset;
  policy: Policy | null;
  match: "exact" | "keyword" | "none";
  credentialKnown: boolean;
}

export interface FirstDayPlan {
  scenario: FirstDayScenario;
  holderName: string;
  primary: FirstDayContact | null;
  contacts: FirstDayContact[];
  reachableContacts: number;
  assets: FirstDayAsset[];
  topAssets: FirstDayAsset[];
  restAssets: FirstDayAsset[];
  totalAssets: number;
  credentialGaps: number;
  matchedPolicies: number;
  gaps: FirstDayGap[];
}

export interface FirstDayInput {
  scenario: FirstDayScenario;
  holderName: string;
  heirs: Heir[];
  assets: Asset[];
  policies: Policy[];
}

function normalize(value: string): string {
  return value.trim().toLowerCase().replace(/\s+/g, "");
}

function findExact(policies: Policy[], query: string): Policy | null {
  const needle = normalize(query);
  if (!needle) return null;
  return (
    policies.find((policy) => normalize(policy.name) === needle || normalize(policy.nameEn) === needle) ?? null
  );
}

function findContains(policies: Policy[], query: string): Policy | null {
  const needle = normalize(query);
  if (!needle) return null;
  return (
    policies.find(
      (policy) => normalize(policy.name).includes(needle) || normalize(policy.nameEn).includes(needle),
    ) ?? null
  );
}

/**
 * Match an asset to a policy row without guessing: exact platform/name first,
 * then a small table of China-family keywords. If nothing matches we return
 * null instead of showing an unrelated platform's paperwork as authoritative.
 */
export function matchPolicy(asset: Pick<Asset, "platform" | "name" | "kind">, policies: Policy[]): { policy: Policy | null; match: FirstDayAsset["match"] } {
  const platform = asset.platform.trim();
  const exact = findExact(policies, platform) ?? findExact(policies, asset.name);
  if (exact) return { policy: exact, match: "exact" };

  const haystack = `${asset.platform} ${asset.name}`.toLowerCase();
  let policy: Policy | null = null;
  if (/公积金/.test(haystack)) {
    policy = findExact(policies, "公积金") ?? policies.find((item) => normalize(item.name) === "公积金") ?? findContains(policies, "公积金");
  } else if (/医保/.test(haystack)) {
    policy = findExact(policies, "国家医保服务平台") ?? findContains(policies, "医保");
  } else if (/社保/.test(haystack)) {
    policy = findExact(policies, "社保卡") ?? findContains(policies, "社保");
  } else if (/域名/.test(haystack)) {
    policy = findContains(policies, "域名");
  } else if (/博客|独立站/.test(haystack)) {
    policy = findContains(policies, "博客") ?? findContains(policies, "独立站");
  } else if (/微信/.test(haystack)) {
    const paymentLike = asset.kind === "financial" || /微信支付|零钱|余额/.test(haystack);
    policy = findExact(policies, paymentLike ? "微信支付" : "微信");
  } else if (/支付宝/.test(haystack)) {
    policy = findExact(policies, "支付宝") ?? findContains(policies, "支付宝");
  } else if (/icloud|apple\s*id|iphone|ipad|macbook|apple/.test(haystack)) {
    policy = findExact(policies, "iCloud") ?? findExact(policies, "Apple ID");
  } else if (/qq/.test(haystack) && !/邮箱|mail/.test(haystack)) {
    policy = findExact(policies, "QQ");
  } else if (/github/.test(haystack)) {
    policy = findExact(policies, "GitHub");
  } else if (/百度网盘/.test(haystack)) {
    policy = findExact(policies, "百度网盘");
  } else if (/阿里云盘/.test(haystack)) {
    policy = findExact(policies, "阿里云盘");
  }
  return policy ? { policy, match: "keyword" } : { policy: null, match: "none" };
}

export function scenarioPriorityRank(scenario: FirstDayScenario, kind: AssetKind): number {
  const index = PRIORITY_KINDS[scenario].indexOf(kind);
  return index === -1 ? PRIORITY_KINDS[scenario].length : index;
}

export function buildFirstDayPlan(input: FirstDayInput): FirstDayPlan {
  const holderName = input.holderName.trim();
  const contacts: FirstDayContact[] = input.heirs.map((heir) => ({
    id: heir.id,
    name: heir.name.trim(),
    role: heir.role,
    phone: heir.phone.trim(),
    email: heir.email.trim(),
    isPrimary: heir.role === "executor",
    missingContact: !heir.phone.trim() && !heir.email.trim(),
  }));
  const primary = contacts.find((contact) => contact.isPrimary) ?? null;

  const assets = input.assets
    .filter((asset) => asset.status === "active")
    .map((asset, index) => ({
      asset,
      originalIndex: index,
      priority: scenarioPriorityRank(input.scenario, asset.kind),
      ...(isInheritanceScenario(input.scenario)
        ? matchPolicy(asset, input.policies)
        : { policy: null, match: "none" as const }),
      credentialKnown: asset.credentialLocation.trim().length > 0,
    }))
    .sort((a, b) => a.priority - b.priority || a.originalIndex - b.originalIndex)
    .map(({ asset, policy, match, credentialKnown }) => ({ asset, policy, match, credentialKnown }));

  const credentialGaps = assets.filter((item) => !item.credentialKnown).length;
  const matchedPolicies = assets.filter((item) => item.policy !== null).length;
  const gaps: FirstDayGap[] = [];
  if (!holderName) gaps.push("no_holder");
  if (contacts.length === 0) gaps.push("no_heirs");
  else if (!primary) gaps.push("no_primary");
  if (primary && primary.missingContact) gaps.push("no_primary_contact");
  if (credentialGaps > 0) gaps.push("missing_credentials");
  if (assets.length === 0) gaps.push("no_assets");

  return {
    scenario: input.scenario,
    holderName,
    primary,
    contacts,
    reachableContacts: contacts.filter((contact) => !contact.missingContact).length,
    assets,
    topAssets: assets.slice(0, FIRST_DAY_TOP_ASSETS),
    restAssets: assets.slice(FIRST_DAY_TOP_ASSETS),
    totalAssets: assets.length,
    credentialGaps,
    matchedPolicies,
    gaps,
  };
}

export function provenanceLabelKey(status: PolicyProvenance["status"] | string): string {
  if (status === "verified") return "firstDay.assets.policyVerified";
  if (status === "source_cited") return "firstDay.assets.policyCited";
  if (status === "disputed") return "firstDay.assets.policyDisputed";
  return "firstDay.assets.policyUnverified";
}