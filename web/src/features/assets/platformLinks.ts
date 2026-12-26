/**
 * Official-entry directory for asset platforms.
 *
 * Hard boundary: links go to the platform's own site / app. DigiLegacy never
 * proxies a platform login, collects passwords/cookies or scrapes account data.
 * OAuth login (where available) only returns an identity ID / nickname / avatar,
 * never wallet, bills, chats or deposits. Guide copy and steps live in
 * /platform-guides.json (same-origin, also bundled offline).
 */
export interface PlatformGuide {
  id: string;
  label: string;
  aliases: string[];
  officialUrl: string;
}

const RAW: Array<[string, string, string[], string]> = [
  ["wechat", "微信", ["微信", "wechat", "weixin"], "https://weixin.qq.com"],
  ["alipay", "支付宝", ["支付宝", "alipay", "余额宝"], "https://www.alipay.com"],
  ["boc", "中国银行", ["中国银行", "中行", "boc"], "https://www.boc.cn"],
  ["icloud", "iCloud", ["icloud", "icloud共享相册", "appleid"], "https://www.icloud.com"],
  ["aliyun", "阿里云", ["阿里云", "aliyun"], "https://www.aliyun.com"],
  ["si", "国家社会保险公共服务平台", ["国家社会保险公共服务平台", "国家社保平台", "si12333"], "https://si.12333.gov.cn"],
  ["qqmail", "腾讯QQ邮箱", ["qq邮箱", "qqmail"], "https://mail.qq.com"],
];

export function normalizePlatform(value: string | null | undefined): string {
  return (value ?? "").toLowerCase().replace(/[\s\u3000·_\-/（）()]/g, "");
}

export const PLATFORM_GUIDES: PlatformGuide[] = RAW.map(([id, label, aliases, officialUrl]) => ({
  id,
  label,
  aliases: aliases.map(normalizePlatform),
  officialUrl,
}));

export function platformEntry(platform: string | null | undefined): PlatformGuide | null {
  const normalized = normalizePlatform(platform);
  if (!normalized) return null;
  const exact = PLATFORM_GUIDES.find((item) => item.aliases.includes(normalized));
  if (exact) return exact;
  const matches = PLATFORM_GUIDES.filter((item) =>
    item.aliases.some((alias) => alias.length >= 2 && normalized.includes(alias)),
  );
  // Mixed values like "微信 / 支付宝 / 运营商" must not open one arbitrary
  // platform; the holder should open each official app separately.
  return matches.length === 1 ? matches[0] : null;
}

const JUMP = {
  zh: { jump: "官方入口", open: "打开官方入口", title: "打开官方页面（新窗口）；不代登录", aria: "打开{platform}官方入口（外部网站）", hint: "已识别为{platform}：去官方核对后再填写；不代登录、不抓取。" },
  en: { jump: "Official", open: "Open official entry", title: "Open the official page (new window); no proxy login", aria: "Open {platform}'s official entry (external site)", hint: "Recognised as {platform}: verify on the official site, then fill in. No proxy login." },
};

export function platformJump(locale: string): typeof JUMP.zh {
  return locale === "en-US" ? JUMP.en : JUMP.zh;
}

export function platformText(template: string, platform = ""): string {
  return template.replaceAll("{platform}", platform);
}
