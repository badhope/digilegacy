import type { FirstDayPlan, FirstDayScenario } from "./model";
import type { ProcedureCard } from "@/features/procedures/catalog";

const SCENARIO_ZH: Record<FirstDayScenario, string> = {
  phone_unreachable: "联系不上爸妈",
  hospital: "爸爸住院急用钱",
  first_day: "家人离世第一天",
};

const PROVENANCE_ZH: Record<string, string> = {
  verified: "已核实",
  source_cited: "已标注来源",
  unverified: "未核实，以官方为准",
  disputed: "有争议，先打官方客服",
};

export function escapeHtml(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function safeUrl(value: string): string {
  const trimmed = value.trim();
  return /^https?:\/\//i.test(trimmed) ? trimmed : "";
}

function formatDate(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export interface FirstDayPackInput {
  plan: FirstDayPlan;
  todaySteps: string[];
  procedures?: ProcedureCard[];
  generatedAt?: Date;
}

export function firstDayPackFileName(scenario: FirstDayScenario, date = new Date()): string {
  const safeScenario = SCENARIO_ZH[scenario] ? scenario : "hospital";
  return `digilegacy-first-day-${safeScenario}-${formatDate(date)}.html`;
}

export function buildFirstDayPackHtml(input: FirstDayPackInput): string {
  const { plan, todaySteps, procedures = [] } = input;
  const now = input.generatedAt ?? new Date();
  const holder = plan.holderName || "你家的";
  const scenario = SCENARIO_ZH[plan.scenario] ?? SCENARIO_ZH.hospital;
  const aliveScenario = plan.scenario !== "first_day";
  const generated = `${formatDate(now)} ${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`;

  const contactRows = plan.contacts.length
    ? plan.contacts
        .map((contact) => {
          const tags = [
            contact.isPrimary ? '<span class="tag tag-primary">主要执行人</span>' : "",
            contact.missingContact ? '<span class="tag tag-warn">缺电话和邮箱</span>' : "",
          ]
            .filter(Boolean)
            .join("");
          const lines = [
            contact.phone ? `<div>电话：${escapeHtml(contact.phone)}</div>` : "",
            contact.email ? `<div>邮箱：${escapeHtml(contact.email)}</div>` : "",
            contact.missingContact ? "<div>还没填联系方式，现在补。</div>" : "",
          ]
            .filter(Boolean)
            .join("");
          return `<li><div class="row-head"><strong>${escapeHtml(contact.name || "未写姓名")}</strong>${tags}</div>${lines}</li>`;
        })
        .join("")
    : '<li class="empty">还没登记继承人。先补上“出事第一个找谁”。</li>';

  const assetRows = plan.assets.length
    ? plan.assets
        .map((item, index) => {
          const asset = item.asset;
          const policy = item.policy;
          const source = policy ? safeUrl(policy.officialPolicyUrl || policy.provenance.sourceUrl) : "";
          const policyBlock = policy
            ? `<div class="policy">
  <div class="policy-head">平台路径参考 <span class="tag">${escapeHtml(PROVENANCE_ZH[policy.provenance.status] ?? PROVENANCE_ZH.unverified)}</span></div>
  ${policy.requiredDocuments ? `<div><strong>材料 / 口径：</strong>${escapeHtml(policy.requiredDocuments)}</div>` : ""}
  ${policy.processDescription ? `<div><strong>办理线索：</strong>${escapeHtml(policy.processDescription)}</div>` : ""}
  ${source ? `<div><strong>官方来源：</strong><a href="${escapeHtml(source)}">${escapeHtml(source)}</a></div>` : ""}
</div>`
            : aliveScenario
              ? '<div class="policy muted">人还在世：不走继承、销户流程；按下方「官方办理路径」先处理医保结算、银行/支付安全和手机号。</div>'
              : '<div class="policy muted">政策库暂无匹配条目，办理前先打官方客服确认材料。</div>';
          return `<li class="asset">
  <div class="row-head"><span class="rank">${String(index + 1).padStart(2, "0")}</span><strong>${escapeHtml(asset.name)}</strong></div>
  <div class="meta">平台：${escapeHtml(asset.platform || "未写平台")}</div>
  <div class="meta">受益人：${asset.beneficiary.trim() ? escapeHtml(asset.beneficiary) : "未指定受益人"}</div>
  <div class="meta ${item.credentialKnown ? "" : "warn"}">凭证位置：${item.credentialKnown ? escapeHtml(asset.credentialLocation) : "未写凭证位置，家人找不到"}</div>
  ${policyBlock}
</li>`;
        })
        .join("")
    : '<li class="empty">还没有登记在用资产。</li>';

  const steps = todaySteps.length
    ? todaySteps.map((step) => `<li>${escapeHtml(step)}</li>`).join("")
    : "<li>打开交接包，先联系主要执行人。</li>";

  const procedureRows = procedures
    .map((proc, index) => {
      const sourceLinks = proc.sources
        .map((source) => safeUrl(source.url))
        .filter(Boolean)
        .map((url) => `<a href="${escapeHtml(url)}">${escapeHtml(url)}</a>`)
        .join(" · ");
      const procSteps = proc.steps.map((step) => `<li>${escapeHtml(step)}</li>`).join("");
      return `<li class="procedure">
  <div class="row-head"><span class="rank">${String(index + 1).padStart(2, "0")}</span><strong>${escapeHtml(proc.title)}</strong><span class="tag">${proc.lifecycle === "alive" ? "生前应急" : "身后继承"}</span><span class="tag">${escapeHtml(PROVENANCE_ZH[proc.provenance] ?? PROVENANCE_ZH.unverified)}</span></div>
  <div class="proc-summary">${escapeHtml(proc.summary)}</div>
  <ol class="proc-steps">${procSteps}</ol>
  <div class="meta"><strong>可能需要带：</strong>${escapeHtml(proc.materials)}</div>
  <div class="meta"><strong>去哪办：</strong>${escapeHtml(proc.officialEntry)}</div>
  <div class="meta"><strong>官方电话：</strong>${escapeHtml(proc.hotline)}</div>
  <div class="meta"><strong>核对日期：</strong>${escapeHtml(proc.verifiedAt)} · <strong>下次复核：</strong>${escapeHtml(proc.nextReviewAt)}</div>
  <div class="meta">${escapeHtml(proc.regionNote)}</div>
  ${sourceLinks ? `<div class="meta"><strong>官方来源：</strong>${sourceLinks}</div>` : ""}
</li>`;
    })
    .join("");

  return `<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>第一天行动单 · ${escapeHtml(holder)} · ${escapeHtml(scenario)}</title>
<style>
:root{color-scheme:light;--ink:#23261f;--muted:#686b5c;--line:#d9d5c7;--paper:#fbfaf4;--soft:#f3efe2;--accent:#405d44;--warn:#9a4e24}
*{box-sizing:border-box}body{margin:0;background:#ece9dc;color:var(--ink);font-family:"Noto Sans SC","PingFang SC","Microsoft YaHei",sans-serif;line-height:1.7}
main{max-width:840px;margin:0 auto;padding:32px 22px;background:var(--paper);min-height:100vh}
header{border-bottom:2px solid var(--ink);padding-bottom:18px;margin-bottom:18px}
.kicker{color:var(--accent);font-size:13px;letter-spacing:.12em;font-weight:700}
h1{font-size:32px;line-height:1.25;margin:8px 0 6px;font-family:"Noto Serif SC","Songti SC",serif}
.sub{color:var(--muted);font-size:14px;margin:0}
.notice{border:1px solid var(--line);background:var(--soft);padding:12px 14px;border-radius:10px;font-size:13px;margin:14px 0 22px}
h2{font-size:22px;margin:20px 0 10px}
ul{padding-left:0;list-style:none;margin:0;display:grid;gap:10px}
li, .policy{border:1px solid var(--line);border-radius:10px;padding:12px 14px;background:#fff}
.row-head{display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin-bottom:4px}
.tag{font-size:12px;border:1px solid var(--line);border-radius:999px;padding:2px 8px;color:var(--muted);background:var(--soft)}
.tag-primary{color:var(--accent);font-weight:700}.tag-warn{color:var(--warn);border-color:#e3bfa7}
.asset .rank{font-size:12px;color:var(--muted);font-weight:700}
.meta{font-size:14px;color:var(--muted)}.meta.warn{color:var(--warn);font-weight:600}
.policy{margin-top:10px;background:var(--soft);font-size:13px;display:grid;gap:4px}
.policy-head{font-weight:700;color:var(--ink);display:flex;gap:8px;align-items:center;flex-wrap:wrap}
.muted{color:var(--muted)}
ol{padding-left:22px;margin:0;display:grid;gap:8px;font-size:15px}
.procedure{margin-top:10px;background:#fff}
.proc-summary{font-size:14px;margin:4px 0 8px;color:var(--ink)}
.proc-steps{font-size:13px;gap:5px;padding-left:20px;color:var(--ink-soft);margin-bottom:8px}
footer{margin-top:24px;border-top:1px solid var(--line);padding-top:12px;color:var(--muted);font-size:12px}
a{color:var(--accent);word-break:break-all}
@media print{body{background:#fff}main{padding:0;max-width:none}li{break-inside:avoid}}
</style>
</head>
<body>
<main>
<header>
  <div class="kicker">DIGILEGACY · 第一天行动单</div>
  <h1>${escapeHtml(holder)}家的第一天行动单</h1>
  <p class="sub">场景：${escapeHtml(scenario)} · 生成时间：${escapeHtml(generated)}</p>
</header>
<div class="notice">${escapeHtml(aliveScenario ? "当前是生前应急场景：只走生前能办的手续，不要走身故继承或销户流程。这是家庭应急参考，不是法律意见；办理前请打官方客服确认。页面不含密码、验证码或私钥。" : "当前是身后继承场景：只适用家人身故后的继承、销户与身后事办理。这是家庭应急参考，不是遗嘱或法律意见；办理前请打官方客服确认。页面不含密码、验证码或私钥。")}</div>
<h2>先联系谁</h2>
<ul>${contactRows}</ul>
<h2>按顺序先处理</h2>
<ul>${assetRows}</ul>
<h2>今天先做这几件事</h2>
<ol>${steps}</ol>
${procedureRows ? `<h2>官方办理路径</h2><p class="sub">只列官方渠道与来源，不推荐商业“一条龙”，不做收费代办；政策会变，办理前先拨官方电话确认。</p><ul>${procedureRows}</ul>` : ""}
<footer>只保存这份文件，不保存密码、验证码或私钥；政策库与官方路径请以官方客服最新要求为准。</footer>
</main>
</body>
</html>`;
}