import { describe, expect, it } from "vitest";
import type { Asset, AssetKind, Heir, Policy } from "@/platform/types";
import { buildFirstDayPlan, matchPolicy, scenarioPriorityRank } from "./model";
import { buildFirstDayPackHtml, escapeHtml, firstDayPackFileName } from "./firstDayPack";
import { proceduresForScenario } from "@/features/procedures/catalog";

function asset(overrides: Partial<Asset> & { id: string; name: string; kind: AssetKind }): Asset {
  return {
    platform: "",
    status: "active",
    value: "",
    valueStatus: "unknown",
    note: "",
    identifier: "",
    ownershipShare: "",
    beneficiary: "",
    beneficiaryContact: "",
    credentialLocation: "",
    expiresAt: "",
    quantity: "",
    unit: "",
    updatedAt: "2026-12-26T10:00:00+08:00",
    ...overrides,
  };
}

function heir(overrides: Partial<Heir> & { id: string; name: string; role: string }): Heir {
  return { email: "", phone: "", ...overrides };
}

function policy(name: string, overrides: Partial<Policy> = {}): Policy {
  return {
    id: name,
    name,
    nameEn: name,
    category: "工具订阅",
    subtype: "",
    hasProperty: true,
    hasPersonality: false,
    inheritable: false,
    requiredDocuments: "死亡证明、继承人身份证",
    processDescription: "拨打官方客服确认流程",
    estimatedDifficulty: "中等",
    officialPolicyUrl: "https://example.com/official",
    estimatedTimeDays: "7-30天",
    notes: "",
    dataSource: "",
    inheritanceFormUrl: "",
    monetizationPath: "",
    legalTemplateIds: "",
    riskWarnings: "",
    tags: "",
    provenance: { status: "unverified", sourceUrl: "https://example.com/source", verifiedAt: "", note: "" },
    ...overrides,
  };
}

const policies = [
  policy("微信", { category: "社交通讯" }),
  policy("微信支付", { category: "支付金融" }),
  policy("支付宝", { category: "支付金融" }),
  policy("QQ", { category: "社交通讯" }),
  policy("公积金", { category: "政务服务" }),
  policy("社保卡", { category: "政务服务" }),
  policy("域名（阿里云万网）", { category: "工具订阅" }),
  policy("个人博客/独立站", { category: "工具订阅" }),
];

describe("first-day action path model", () => {
  it("orders assets differently for the three emergencies", () => {
    const items = [
      asset({ id: "fin", name: "定期存款", kind: "financial" }),
      asset({ id: "acc", name: "微信与聊天记录", kind: "account" }),
      asset({ id: "id", name: "社保与公积金记录", kind: "identity" }),
      asset({ id: "file", name: "云端家庭照片", kind: "file" }),
    ];
    const base = { holderName: "林建国", heirs: [], policies: [] };
    expect(buildFirstDayPlan({ ...base, scenario: "phone_unreachable", assets: items }).assets.map((i) => i.asset.id)).toEqual([
      "acc",
      "id",
      "file",
      "fin",
    ]);
    expect(buildFirstDayPlan({ ...base, scenario: "hospital", assets: items }).assets.map((i) => i.asset.id)).toEqual([
      "fin",
      "id",
      "acc",
      "file",
    ]);
    expect(buildFirstDayPlan({ ...base, scenario: "first_day", assets: items }).assets.map((i) => i.asset.id)).toEqual([
      "id",
      "fin",
      "acc",
      "file",
    ]);
    expect(scenarioPriorityRank("hospital", "financial")).toBe(0);
  });

  it("matches policies by exact platform or China-family keywords without guessing", () => {
    expect(matchPolicy(asset({ id: "1", name: "聊天", kind: "account", platform: "微信" }), policies)).toMatchObject({
      policy: { name: "微信" },
      match: "exact",
    });
    expect(matchPolicy(asset({ id: "2", name: "微信与聊天记录", kind: "account" }), policies).policy?.name).toBe("微信");
    expect(matchPolicy(asset({ id: "3", name: "微信零钱", kind: "financial" }), policies).policy?.name).toBe("微信支付");
    expect(matchPolicy(asset({ id: "4", name: "支付宝余额", kind: "financial" }), policies).policy?.name).toBe("支付宝");
    expect(matchPolicy(asset({ id: "5", name: "社保与公积金记录", kind: "identity" }), policies).policy?.name).toBe("公积金");
    expect(matchPolicy(asset({ id: "6", name: "个人域名与博客", kind: "domain" }), policies).policy?.name).toBe("域名（阿里云万网）");
    expect(matchPolicy(asset({ id: "7", name: "腾讯QQ邮箱", kind: "account" }), policies).policy).toBeNull();
    expect(matchPolicy(asset({ id: "8", name: "云端家庭照片", kind: "file" }), policies).policy).toBeNull();
    expect(matchPolicy(asset({ id: "9", name: "旧QQ号", kind: "account" }), policies).policy?.name).toBe("QQ");
  });

  it("keeps five focused assets, exposes the rest and reports gaps", () => {
    const assets = [
      asset({ id: "a1", name: "资产一", kind: "account", credentialLocation: "书桌第二层" }),
      asset({ id: "a2", name: "资产二", kind: "account" }),
      asset({ id: "a3", name: "资产三", kind: "file", credentialLocation: "移动硬盘" }),
      asset({ id: "a4", name: "资产四", kind: "financial" }),
      asset({ id: "a5", name: "资产五", kind: "identity", credentialLocation: "铁盒" }),
      asset({ id: "a6", name: "资产六", kind: "file" }),
      asset({ id: "a7", name: "已归档", kind: "account", status: "archived" }),
    ];
    const result = buildFirstDayPlan({
      scenario: "hospital",
      holderName: "林建国",
      heirs: [
        heir({ id: "1", name: "林晓梅", role: "executor", email: "x@example.com", phone: "13800000001" }),
        heir({ id: "2", name: "林晓峰", role: "" }),
      ],
      assets,
      policies,
    });
    expect(result.totalAssets).toBe(6);
    expect(result.topAssets.map((item) => item.asset.id)).toEqual(["a4", "a5", "a1", "a2", "a3"]);
    expect(result.restAssets.map((item) => item.asset.id)).toEqual(["a6"]);
    expect(result.credentialGaps).toBe(3);
    expect(result.reachableContacts).toBe(1);
    expect(result.primary?.name).toBe("林晓梅");
    expect(result.gaps).toEqual(["missing_credentials"]);
  });

  it("reports missing holder, heirs, primary contact and assets", () => {
    const result = buildFirstDayPlan({
      scenario: "phone_unreachable",
      holderName: "",
      heirs: [heir({ id: "1", name: "无联系方式", role: "executor" })],
      assets: [],
      policies: [],
    });
    expect(result.primary?.missingContact).toBe(true);
    expect(result.gaps).toEqual(["no_holder", "no_primary_contact", "no_assets"]);
  });
});

describe("first-day action sheet HTML", () => {
  it("escapes user text, includes policy source and stays zero-script", () => {
    const plan = buildFirstDayPlan({
      scenario: "hospital",
      holderName: '林<建国>',
      heirs: [heir({ id: "1", name: "林晓梅", role: "executor", email: "x@example.com", phone: "13800000001" })],
      assets: [
        asset({
          id: "a1",
          name: "<script>alert(1)</script>存单",
          kind: "financial",
          platform: "支付宝",
          beneficiary: "林晓梅",
          credentialLocation: "书房抽屉",
        }),
      ],
      policies: [policy("支付宝", { officialPolicyUrl: "javascript:alert(1)" })],
    });
    const html = buildFirstDayPackHtml({ plan, todaySteps: ["先打给林晓梅", "别发验证码"], generatedAt: new Date("2026-12-26T09:30:00") });
    expect(html.toLowerCase().split("<script").length - 1).toBe(0);
    expect(html).toContain("林&lt;建国&gt;");
    expect(html).toContain("&lt;script&gt;alert(1)&lt;/script&gt;存单");
    expect(html).toContain("第一天行动单");
    expect(html).toContain("爸爸住院急用钱");
    expect(html).toContain("先打给林晓梅");
    expect(html).toContain("支付宝");
    expect(html).not.toContain("javascript:alert");
    expect(html).toContain("未核实，以官方为准");
    expect(escapeHtml(`a&b"c'<d>`)).toBe("a&amp;b&quot;c&#39;&lt;d&gt;");
  });

  it("includes scenario-ordered official procedure cards in the sheet", () => {
    const plan = buildFirstDayPlan({
      scenario: "hospital",
      holderName: "林建国",
      heirs: [],
      assets: [],
      policies: [],
    });
    const html = buildFirstDayPackHtml({
      plan,
      todaySteps: ["先打银行官方客服"],
      procedures: proceduresForScenario("hospital"),
      generatedAt: new Date("2026-12-26T09:30:00"),
    });
    expect(html).toContain("官方办理路径");
    expect(html).toContain("银行存款与存单");
    expect(html).toContain("社保、医保与养老金");
    expect(html).toContain("住房公积金");
    expect(html).toContain("不推荐商业“一条龙”");
    expect(html).toContain("官方电话");
    expect(html).toContain("核对日期");
    expect(html.toLowerCase().split("<script").length - 1).toBe(0);
  });

  it("names the sheet by scenario and sanitizes unknown values", () => {
    const date = new Date("2026-12-26T09:30:00");
    expect(firstDayPackFileName("hospital", date)).toBe("digilegacy-first-day-hospital-2026-12-26.html");
    expect(firstDayPackFileName("../evil" as never, date)).toBe("digilegacy-first-day-hospital-2026-12-26.html");
  });
});