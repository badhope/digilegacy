import { describe, expect, it } from "vitest";
import { PLATFORM_GUIDES, normalizePlatform, platformEntry } from "./platformLinks";

describe("platform official-entry directory", () => {
  it("matches known platforms without depending on spacing or case", () => {
    expect(platformEntry("微信")?.id).toBe("wechat");
    expect(platformEntry("  WeChat  ")?.id).toBe("wechat");
    expect(platformEntry("iCloud 共享相册")?.id).toBe("icloud");
    expect(platformEntry("中国银行")?.id).toBe("boc");
    expect(platformEntry("国家社会保险公共服务平台")?.id).toBe("si");
    expect(platformEntry("微信支付")?.id).toBe("wechat");
  });

  it("refuses to pick one link for mixed or unknown platform text", () => {
    expect(platformEntry("微信 / 支付宝 / 运营商")).toBeNull();
    expect(platformEntry("不动产登记中心")).toBeNull();
    expect(platformEntry("未分类")).toBeNull();
    expect(platformEntry("")).toBeNull();
    expect(platformEntry(null)).toBeNull();
  });

  it("keeps only HTTPS official URLs with unique ids", () => {
    const ids = new Set<string>();
    for (const item of PLATFORM_GUIDES) {
      expect(ids.has(item.id)).toBe(false);
      ids.add(item.id);
      const url = new URL(item.officialUrl);
      expect(url.protocol).toBe("https:");
      expect(item.aliases.length).toBeGreaterThan(0);
    }
  });

  it("normalizes separators and whitespace consistently", () => {
    expect(normalizePlatform(" 微信 / 支付宝 ")).toBe("微信支付宝");
    expect(normalizePlatform(null)).toBe("");
  });
});