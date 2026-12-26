import type { QuickAnswers, QuickReport } from "./model";
import { contactLabel, credentialLabel, drillLabel, presenceLabel } from "./model";

function escapeHtml(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function safeFileName(value: string): string {
  return value.replace(/[\\/:*?"<>|\s]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 40) || "family";
}

export function firstDayPackFileName(answers: QuickAnswers, now = new Date()): string {
  const stamp = `${now.getFullYear()}${String(now.getMonth() + 1).padStart(2, "0")}${String(now.getDate()).padStart(2, "0")}`;
  return `digilegacy-first-day-${safeFileName(answers.holder.trim() || "family")}-${stamp}.html`;
}

function assetRow(label: string, status: string, action: string): string {
  return `<tr><th>${escapeHtml(label)}</th><td><span class="pill">${escapeHtml(status)}</span></td><td>${escapeHtml(action)}</td></tr>`;
}

export function buildFirstDayPackHtml(
  answers: QuickAnswers,
  report: QuickReport,
  now = new Date(),
): string {
  const holder = answers.holder.trim() || "这个家";
  const executor = answers.executorName.trim() || "（还没写第一联系人）";
  const contact = answers.executorContact.trim() || "（还没留联系方式）";
  const generated = `${now.getFullYear()}年${now.getMonth() + 1}月${now.getDate()}日`;
  const credential =
    answers.credential === "family"
      ? "家人知道凭证放在哪里；先找凭证，不要猜密码、不要刷脸硬试。"
      : answers.credential === "self"
        ? "只有持有人自己知道凭证位置；先问家里人、翻找常用抽屉/旧手机/信封，找不到就先停下问平台官方。"
        : "没人知道凭证位置；先别反复尝试登录，避免账号被锁定，先联系平台官方客服。";

  const findings = report.findings
    .map(
      (item, index) =>
        `<li><strong>${index + 1}. ${escapeHtml(item.title)}</strong><span>${escapeHtml(item.detail)}</span><em>今天能做：${escapeHtml(item.action)}</em></li>`,
    )
    .join("");
  const actions = report.todayActions.map((item) => `<li>${escapeHtml(item)}</li>`).join("");
  const rows = [
    assetRow("手机号、微信与支付宝", presenceLabel(answers.accounts), presenceLabel(answers.accounts) === "已写清楚" ? "按平台官方流程核对余额与账号；手机号先别注销。" : "今天补写：在哪个平台、大概有什么、先找谁确认。"),
    assetRow("银行存款、存单与社保公积金", presenceLabel(answers.finance), presenceLabel(answers.finance) === "已写清楚" ? "带上身份证、关系证明和存单/卡，先打银行客服确认材料。" : "今天补写：哪家银行、存单/卡放哪、社保找谁问。"),
    assetRow("手机相册、聊天记录与云盘", presenceLabel(answers.memories), presenceLabel(answers.memories) === "已写清楚" ? "先保留旧手机和账号，不要恢复出厂；用家人自己的设备导出备份。" : "今天补写：照片在哪、云盘账号是什么、谁能打开。"),
    assetRow("凭证位置", credentialLabel(answers.credential), "只记“放在哪、找谁要”，不要把密码、验证码写进这份文件。"),
    assetRow("家人分工", `${contactLabel(answers.emergencyContact)}；演练：${drillLabel(answers.drill)}`, "先约定第一联系人，再拉一个小群同步进度，避免重复跑。"),
  ].join("");

  return `<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="robots" content="noindex,nofollow">
<meta name="referrer" content="no-referrer">
<title>2 分钟体检应急行动卡 · ${escapeHtml(holder)}</title>
<style>
*{box-sizing:border-box}body{margin:0;background:#f5f2ea;color:#1f2a22;font-family:system-ui,-apple-system,"Noto Sans SC",sans-serif;line-height:1.7}
.page{max-width:860px;margin:0 auto;padding:28px 20px 48px}
.hero{background:#fffdf8;border:1px solid #d8d2c4;border-radius:18px;padding:24px;margin-bottom:16px}
.eyebrow{margin:0 0 6px;color:#667069;font-size:12px;letter-spacing:.12em}
h1{margin:0 0 8px;font-family:Georgia,"Noto Serif SC",serif;font-size:28px;line-height:1.3}
.lede{margin:0 0 16px;color:#465249}
.score{display:flex;gap:14px;align-items:center;flex-wrap:wrap;padding:12px 14px;border-radius:12px;background:#edf3ec}
.score strong{font-size:30px;color:#2f4a38}.score span{color:#465249;font-size:14px}
.block{background:#fffdf8;border:1px solid #d8d2c4;border-radius:16px;padding:20px 22px;margin:14px 0;break-inside:avoid}
h2{margin:0 0 10px;font-size:18px;color:#2f4a38}
ol,ul{margin:0;padding-left:22px}li{margin:8px 0}
.findings li{list-style:none;margin:0 0 12px;padding:12px 14px;border-left:3px solid #b07a32;border-radius:8px;background:#faf4e8}
.findings span{display:block;color:#465249;font-size:14px;margin:3px 0}.findings em{display:block;color:#2f4a38;font-size:14px;font-style:normal}
table{width:100%;border-collapse:collapse;font-size:14px}th,td{padding:10px 8px;border-bottom:1px solid #e5dfd2;text-align:left;vertical-align:top}
th{width:26%;color:#2f4a38}td:first-of-type{width:22%}.pill{display:inline-block;padding:2px 8px;border-radius:999px;background:#edf3ec;color:#2f4a38;font-size:12px;white-space:nowrap}
.warn{background:#faf4e8;border-color:#e2cda4}.warn h2{color:#7a4a18}
.footer{margin-top:16px;color:#667069;font-size:12px;text-align:center}
@media print{body{background:#fff}.page{max-width:none;padding:0}.block,.hero{box-shadow:none}}
</style>
</head>
<body>
<main class="page">
<header class="hero">
  <p class="eyebrow">DigiLegacy · 2 分钟体检应急行动卡（简版）</p>
  <h1>${escapeHtml(holder)} 家的数字交接</h1>
  <p class="lede">如果今天突然联系不上爸妈，先别慌。这份清单只记录“有哪些、去哪找、先找谁”，<strong>不包含任何密码、验证码或私钥</strong>。</p>
  <div class="score"><strong>${report.score}<small> / 100</small></strong><span>${escapeHtml(report.gradeLabel)} · ${escapeHtml(report.summary)}</span></div>
</header>
<section class="block">
  <h2>如果今天出事，先做这五件事</h2>
  <ol>
    <li><strong>先联系第一联系人：</strong>${escapeHtml(executor)}（${escapeHtml(contact)}）。联系不上再依次找其他家人，并在群里同步时间。</li>
    <li><strong>不要急着猜密码、刷脸或反复登录：</strong>${escapeHtml(credential)}</li>
    <li><strong>先找齐材料再出门：</strong>身份证、户口本、关系证明、银行卡/存单；涉及医院或身故的，先拍照留档相关证明。</li>
    <li><strong>按“手机号/微信/支付宝 → 银行/社保 → 照片/云盘”的顺序确认：</strong>只走平台官方客服和官方入口；拿不准的先暂停，别把身份证和验证码发给陌生人。</li>
    <li><strong>遇到大额存款、房产或家庭争议：</strong>先停手，联系律师、公证处或银行官方客服；家人先分工，不争抢手机。</li>
  </ol>
</section>
<section class="block warn">
  <h2>最危险的三个缺口</h2>
  <ul class="findings">${findings || "<li>目前没有明显缺口，记得把这份清单交给家人并演练一次。</li>"}</ul>
  <h2>今天就能做的三件事</h2>
  <ol>${actions}</ol>
</section>
<section class="block">
  <h2>资产交接地图</h2>
  <table><thead><tr><th>项目</th><th>当前状态</th><th>家人下一步</th></tr></thead><tbody>${rows}</tbody></table>
</section>
<p class="footer">本文件由 DigiLegacy 2 分钟体检在浏览器本地生成，不依赖服务器，也不上传填写内容。<br>它是家庭应急清单，不是遗嘱或法律意见；平台流程与所需材料请以官方最新要求为准。生成时间：${escapeHtml(generated)}</p>
</main>
</body>
</html>`;
}