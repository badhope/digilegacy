<script setup lang="ts">
import { computed, reactive, ref } from "vue";
import { useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import EmergencyTabs from "@/features/emergency/EmergencyTabs.vue";
import ProgressRing from "@/shared/ui/ProgressRing.vue";
import { platformClient } from "@/platform/client";
import { useI18n } from "@/platform/i18n";
import { saveBlob, saveText } from "@/platform/download";
import type { AssetMutationInput, JobDetail } from "@/platform/types";
import { EMPTY_QUICK_ANSWERS, evaluateQuickCheck, presenceLabel, credentialLabel, contactLabel, drillLabel, type QuickAnswers } from "./model";
import { buildFirstDayPackHtml, firstDayPackFileName } from "./firstDayPack";

const router = useRouter();
const { isEnglish } = useI18n();

const answers = reactive<QuickAnswers>({ ...EMPTY_QUICK_ANSWERS });
const step = ref(0);
const finished = ref(false);
const hasWriteToken = ref(platformClient.getWriteToken().trim() !== "");
const saveBusy = ref<"" | "checking" | "saving" | "exporting">("");
const saveState = ref<"idle" | "saved" | "blocked" | "error">("idle");
const saveMessage = ref("");
const downloadNotice = ref("");

type ChoiceKey = "accounts" | "finance" | "memories" | "credential" | "emergencyContact" | "drill";
type StepDef =
  | { kind: "holder"; title: string; hint: string }
  | { kind: "executor"; title: string; hint: string }
  | { kind: "choice"; key: ChoiceKey; title: string; hint: string; options: Array<{ value: string; label: string; desc: string }> };

const steps: StepDef[] = [
  { kind: "holder", title: "先怎么称呼爸妈？", hint: "只用来生成你的体检报告和交接卡；不填也能看结果，只是会少 10 分。" },
  { kind: "executor", title: "万一出事，第一个找谁？", hint: "写下主要执行人的姓名和联系方式。可以是子女，也可以是信任的亲戚。" },
  {
    kind: "choice",
    key: "accounts",
    title: "手机号、微信、支付宝，家人知道怎么处理吗？",
    hint: "手机号往往绑着银行卡、微信和支付宝，是数字资产的总入口。",
    options: [
      { value: "clear", label: "有，位置和归属都写清楚了", desc: "知道有哪些平台、大概有什么、找谁确认。" },
      { value: "vague", label: "有，但没写下来", desc: "大概知道，但家人真要办时还得四处问。" },
      { value: "none", label: "没有，或我不确定", desc: "不确定有没有余额、账号或绑定关系。" },
    ],
  },
  {
    kind: "choice",
    key: "finance",
    title: "存款、存单、社保公积金，家人知道在哪吗？",
    hint: "不用写金额和密码，只要知道“在哪家、放哪、找谁”。",
    options: [
      { value: "clear", label: "知道，也写清楚了", desc: "哪家银行、存单/卡放哪、社保找谁问，都有人知道。" },
      { value: "vague", label: "知道有，但没整理", desc: "知道大概有哪些，但没写下来。" },
      { value: "none", label: "不清楚", desc: "家人完全不知道从哪查起。" },
    ],
  },
  {
    kind: "choice",
    key: "memories",
    title: "手机相册、聊天记录、云盘，家人知道在哪吗？",
    hint: "这些是家人最想留住的记忆；账号被回收或手机锁住就可能再也打不开。",
    options: [
      { value: "clear", label: "知道在哪、怎么取", desc: "知道存在哪台手机、哪个账号或云盘。" },
      { value: "vague", label: "知道有，但不知道怎么取", desc: "知道大概在手机里，但没想过怎么备份。" },
      { value: "none", label: "没人知道", desc: "家人不知道照片和记录存在哪。" },
    ],
  },
  {
    kind: "choice",
    key: "credential",
    title: "密码、存单、旧手机放在哪，家人知道吗？",
    hint: "我们只记录“东西放在哪、找谁要”，绝不记录密码本身。",
    options: [
      { value: "family", label: "知道，也告诉了家人", desc: "至少一位家人知道去哪找，不需要密码。" },
      { value: "self", label: "只有持有人自己知道", desc: "东西放在哪，爸妈自己清楚。" },
      { value: "none", label: "没人知道 / 没整理", desc: "完全没想过这事。" },
    ],
  },
  {
    kind: "choice",
    key: "emergencyContact",
    title: "家人知道出事先找谁、怎么分工吗？",
    hint: "没有第一联系人和分工，出事时容易所有人都在问、没人动手。",
    options: [
      { value: "clear", label: "知道，有明确第一联系人", desc: "谁先到场、谁管证件、谁管银行，都说好了。" },
      { value: "vague", label: "大概知道，但没写下来", desc: "心里有数，但没明确说过。" },
      { value: "none", label: "不知道 / 没约定", desc: "真到那天只能临时商量。" },
    ],
  },
  {
    kind: "choice",
    key: "drill",
    title: "你们一起打开过交接包、走过一遍流程吗？",
    hint: "纸上有清单不等于家人会用；演练一次，才能发现真正会卡住的地方。",
    options: [
      { value: "done", label: "走过一遍", desc: "家人打开过交接包，知道第一步做什么。" },
      { value: "not_yet", label: "还没有", desc: "等有空再一起看。" },
    ],
  },
];

const total = steps.length;
const current = computed(() => steps[Math.min(step.value, total - 1)]);
const report = computed(() => evaluateQuickCheck(answers));
const progressPercent = computed(() => Math.round(((step.value + 1) / total) * 100));

function holderName(): string {
  return answers.holder.trim() || "这个家";
}

function currentChoice(): string {
  const unit = current.value;
  if (unit.kind !== "choice") return "";
  return String(answers[unit.key] ?? "");
}

function choose(value: string) {
  const unit = current.value;
  if (unit.kind !== "choice") return;
  (answers[unit.key] as string) = value;
}

function next() {
  if (step.value < total - 1) {
    step.value += 1;
    window.scrollTo({ top: 0, behavior: "smooth" });
    return;
  }
  finished.value = true;
  window.scrollTo({ top: 0, behavior: "smooth" });
}

function back() {
  if (step.value > 0) {
    step.value -= 1;
    window.scrollTo({ top: 0, behavior: "smooth" });
  }
}

function restart() {
  Object.assign(answers, EMPTY_QUICK_ANSWERS);
  step.value = 0;
  finished.value = false;
  saveState.value = "idle";
  saveMessage.value = "";
  downloadNotice.value = "";
  window.scrollTo({ top: 0, behavior: "smooth" });
}

function downloadHtml(html: string, fileName: string) {
  saveText(html, fileName);
}

function downloadFirstDayPack() {
  const html = buildFirstDayPackHtml(answers, report.value);
  downloadHtml(html, firstDayPackFileName(answers));
  downloadNotice.value = "已生成「2 分钟体检应急行动卡」并下载。文件不依赖服务器，断网也能打开、打印；要按真实资产排当天顺序，去「第一天路径」生成行动单。";
}

function buildAssets(): AssetMutationInput[] {
  const beneficiary = answers.executorName.trim();
  const beneficiaryContact = answers.executorContact.trim();
  const baseNote = "来自 2 分钟体检；请补充实际凭证位置与细节。";
  const items: AssetMutationInput[] = [];
  if (answers.accounts !== "none") {
    items.push({
      name: "手机号、微信与支付宝",
      kind: "account",
      platform: "微信 / 支付宝 / 运营商",
      beneficiary,
      beneficiaryContact,
      note: `${baseNote} 体检回答：${presenceLabel(answers.accounts)}。`,
    });
  }
  if (answers.finance !== "none") {
    items.push({
      name: "银行存款、存单与社保公积金",
      kind: "financial",
      platform: "银行 / 社保",
      beneficiary,
      beneficiaryContact,
      note: `${baseNote} 体检回答：${presenceLabel(answers.finance)}。`,
    });
  }
  if (answers.memories !== "none") {
    items.push({
      name: "手机相册、聊天记录与云盘",
      kind: "file",
      platform: "手机 / 云盘",
      beneficiary,
      beneficiaryContact,
      note: `${baseNote} 体检回答：${presenceLabel(answers.memories)}。`,
    });
  }
  return items;
}

async function waitForHandoff(jobId: string): Promise<JobDetail | null> {
  for (let attempt = 0; attempt < 30; attempt += 1) {
    const envelope = await platformClient.getJob(jobId);
    if (!envelope.success || !envelope.data) return null;
    if (envelope.data.status === "succeeded" || envelope.data.status === "failed" || envelope.data.status === "cancelled") {
      return envelope.data;
    }
    await new Promise((resolve) => window.setTimeout(resolve, 400));
  }
  return null;
}

async function saveAndGenerate() {
  if (saveBusy.value) return;
  saveState.value = "idle";
  saveMessage.value = "";
  if (!hasWriteToken.value) {
    saveState.value = "error";
    saveMessage.value = "当前浏览器还没有本机写令牌。可以先下载「2 分钟体检应急行动卡」；要保存并生成完整离线包，请从 digilegacy-start 打印的本机入口打开，或到设置 → 安全与数据填写令牌。";
    return;
  }
  const holder = answers.holder.trim();
  if (!holder) {
    saveState.value = "error";
    saveMessage.value = "请先返回第 1 题填写爸妈的称呼或姓名，再保存到交接计划。";
    return;
  }

  saveBusy.value = "checking";
  const overview = await platformClient.getOverview();
  if (!overview.success || !overview.data) {
    saveBusy.value = "";
    saveState.value = "error";
    saveMessage.value = overview.message || "读取工作区失败，请稍后重试。";
    return;
  }
  if (overview.data.assetsTotal > 0 || overview.data.heirsTotal > 0) {
    saveBusy.value = "";
    saveState.value = "blocked";
    saveMessage.value = "当前工作区已经有资产或继承人；为避免覆盖已有记录，已为你下载「2 分钟体检应急行动卡」，不会自动写入。你可以到概览页继续补充。";
    downloadFirstDayPack();
    return;
  }

  saveBusy.value = "saving";
  try {
    const profile = await platformClient.setPlanProfile(holder);
    if (!profile.success) throw new Error(profile.message || profile.code);
    const executorName = answers.executorName.trim() || "主要执行人";
    const contact = answers.executorContact.trim();
    const heir = await platformClient.setPlanHeirs([
      {
        name: executorName,
        role: "主要执行人",
        isExecutor: true,
        ...(contact.includes("@") ? { email: contact } : contact ? { phone: contact } : {}),
      },
    ]);
    if (!heir.success) throw new Error(heir.message || heir.code);
    for (const asset of buildAssets()) {
      const created = await platformClient.createAsset(asset);
      if (!created.success) throw new Error(created.message || created.code);
    }

    saveBusy.value = "exporting";
    const exported = await platformClient.exportDeliverable("handoff", "zh-CN");
    if (!exported.success || !exported.data) throw new Error(exported.message || exported.code);
    let result = exported.data;
    if (result.status !== "succeeded") {
      const job = await waitForHandoff(result.jobId);
      if (!job || job.status !== "succeeded") throw new Error("完整离线交接包生成超时，请到交付页重试。");
      result = { ...result, ...(job.result as Partial<typeof result>) };
    }
    if (!result.downloadUrl) throw new Error("离线交接包没有返回下载地址，请到交付页查看。");
    const response = await fetch(platformClient.exportUrl(result.downloadUrl));
    if (!response.ok) throw new Error("下载离线交接包失败，请稍后重试。");
    const blob = await response.blob();
    saveBlob(blob, result.fileName || "digilegacy-handoff.html");
    saveState.value = "saved";
    saveMessage.value = "已保存到你的交接计划，并生成完整离线家庭交接包；触发链可在规划页继续开启。";
  } catch (cause) {
    saveState.value = "error";
    saveMessage.value = cause instanceof Error ? cause.message : "保存失败，请稍后重试。";
  } finally {
    saveBusy.value = "";
  }
}
</script>

<template>
  <div class="quick-check-page">
    <PageHeader
      :eyebrow="isEnglish ? '2-minute checkup for parents' : '给爸妈的 2 分钟体检'"
      :title="isEnglish ? 'Run a 2-minute digital handoff checkup' : '给爸妈做一次数字交接体检'"
      :description="isEnglish ? '8 questions, no passwords, nothing uploaded. See the risks first, then download a take-home emergency action card. Use the first-day path for real assets and the offline handoff pack for long-term keeping.' : '8 个问题，不填密码、不上传资料；先看风险，再下载一份家人拿得走的「2 分钟体检应急行动卡」（简版）。要按真实资产排当天顺序，用「第一天行动单」；长期保存用「离线家庭交接包」。'"
    >
      <template #actions>
        <AppButton variant="ghost" @click="router.push('/overview')">
          <AppIcon name="arrow-right" :size="15" />
          {{ isEnglish ? "Back to overview" : "回到概览" }}
        </AppButton>
      </template>
    </PageHeader>

    <EmergencyTabs />

    <p v-if="isEnglish" class="qc-lang-note" role="note">
      <strong>Chinese checkup content.</strong> The 8 questions, scoring details and downloadable action card are
      currently written in Chinese only. You can still complete the checkup, save results, or use browser
      translation while we prepare a full English edition.
    </p>

    <section v-if="!finished" class="wizard-card" aria-labelledby="quick-question-title">
      <div class="wizard-top">
        <span class="step-count">{{ step + 1 }} / {{ total }}</span>
        <div class="progress-track" role="progressbar" :aria-valuenow="step + 1" aria-valuemin="1" :aria-valuemax="total" aria-label="体检进度">
          <span :style="{ width: `${progressPercent}%` }" />
        </div>
      </div>

      <div v-if="current.kind === 'holder'" class="question-block">
        <h2 id="quick-question-title">{{ current.title }}</h2>
        <p class="question-hint">{{ current.hint }}</p>
        <label class="text-field">
          <span>爸妈的称呼或姓名</span>
          <input v-model="answers.holder" type="text" maxlength="120" placeholder="例如：林建国" autocomplete="off" />
        </label>
      </div>

      <div v-else-if="current.kind === 'executor'" class="question-block">
        <h2 id="quick-question-title">{{ current.title }}</h2>
        <p class="question-hint">{{ current.hint }}</p>
        <div class="two-fields">
          <label class="text-field">
            <span>主要执行人姓名</span>
            <input v-model="answers.executorName" type="text" maxlength="120" placeholder="例如：林晓梅" autocomplete="off" />
          </label>
          <label class="text-field">
            <span>邮箱或手机号</span>
            <input v-model="answers.executorContact" type="text" maxlength="254" placeholder="例如：xiaomei@example.com" autocomplete="off" />
          </label>
        </div>
      </div>

      <fieldset v-else class="question-block choice-set">
        <legend id="quick-question-title">{{ current.title }}</legend>
        <p class="question-hint">{{ current.hint }}</p>
        <div class="choice-list">
          <label v-for="option in current.options" :key="option.value" class="choice-card" :class="{ 'is-selected': currentChoice() === option.value }">
            <input type="radio" :name="current.key" :value="option.value" :checked="currentChoice() === option.value" @change="choose(option.value)" />
            <span>
              <strong>{{ option.label }}</strong>
              <em>{{ option.desc }}</em>
            </span>
          </label>
        </div>
      </fieldset>

      <div class="wizard-actions">
        <AppButton variant="ghost" :disabled="step === 0" @click="back">上一题</AppButton>
        <AppButton variant="primary" @click="next">{{ step === total - 1 ? "生成体检报告" : "下一题" }}</AppButton>
      </div>
      <p class="privacy-note">填写内容只存在当前浏览器页面；只有你点“保存到我的交接计划”时才会写入本机数据库。</p>
    </section>

    <template v-else>
      <section class="report-hero" aria-labelledby="quick-report-title">
        <ProgressRing :value="report.score" :label="`体检得分 ${report.score} 分`" :size="132" :stroke="10">
          <div class="score-copy"><strong>{{ report.score }}</strong><small>/100</small></div>
        </ProgressRing>
        <div class="report-copy">
          <span class="report-eyebrow">交接体检结果</span>
          <h2 id="quick-report-title">{{ holderName() }} · {{ report.gradeLabel }}</h2>
          <p>{{ report.summary }}</p>
          <div class="report-chips">
            <span>第一联系人：{{ answers.executorName.trim() || "还没写" }}</span>
            <span>凭证位置：{{ credentialLabel(answers.credential) }}</span>
            <span>演练：{{ drillLabel(answers.drill) }}</span>
          </div>
        </div>
      </section>

      <div class="report-grid">
        <section class="report-card">
          <h3><AppIcon name="alert" :size="17" /> 最危险的三个缺口</h3>
          <ul v-if="report.findings.length" class="finding-list">
            <li v-for="(item, index) in report.findings" :key="item.id">
              <span class="finding-num">{{ index + 1 }}</span>
              <div>
                <strong>{{ item.title }}</strong>
                <p>{{ item.detail }}</p>
              </div>
            </li>
          </ul>
          <p v-else class="all-clear">目前没有明显缺口，记得把清单交给家人并演练一次。</p>
        </section>
        <section class="report-card is-actions">
          <h3><AppIcon name="check" :size="17" /> 今天就能做的三件事</h3>
          <ol class="today-list">
            <li v-for="action in report.todayActions" :key="action">{{ action }}</li>
          </ol>
        </section>
      </div>

      <section class="report-card asset-map">
        <h3>资产交接地图</h3>
        <div class="map-grid">
          <div class="map-item">
            <span>手机号 / 微信 / 支付宝</span>
            <strong :class="`tone-${answers.accounts}`">{{ presenceLabel(answers.accounts) }}</strong>
          </div>
          <div class="map-item">
            <span>银行存款 / 存单 / 社保</span>
            <strong :class="`tone-${answers.finance}`">{{ presenceLabel(answers.finance) }}</strong>
          </div>
          <div class="map-item">
            <span>相册 / 聊天记录 / 云盘</span>
            <strong :class="`tone-${answers.memories}`">{{ presenceLabel(answers.memories) }}</strong>
          </div>
          <div class="map-item">
            <span>第一联系人 / 分工</span>
            <strong :class="`tone-${answers.emergencyContact}`">{{ contactLabel(answers.emergencyContact) }}</strong>
          </div>
        </div>
      </section>

      <section class="report-actions">
        <div class="action-copy">
          <h3>把体检变成家人拿得走的东西</h3>
          <p>三层东西别混：这里下载「2 分钟体检应急行动卡」（先看风险，简版）；按真实资产排当天顺序用「第一天行动单」；长期保存给家人用「离线家庭交接包」。</p>
          <p v-if="downloadNotice" class="success-note" role="status">{{ downloadNotice }}</p>
          <p v-if="saveMessage" class="save-note" :class="`is-${saveState}`" role="status">{{ saveMessage }}</p>
        </div>
        <div class="action-buttons">
          <AppButton variant="primary" @click="downloadFirstDayPack">
            <AppIcon name="deliverables" :size="16" />
            下载 2 分钟应急行动卡
          </AppButton>
          <AppButton variant="secondary" :disabled="saveBusy !== '' || !hasWriteToken" @click="saveAndGenerate">
            <AppIcon name="agent" :size="16" />
            {{
              saveBusy === "checking"
                ? "正在检查工作区…"
                : saveBusy === "saving"
                  ? "正在保存…"
                  : saveBusy === "exporting"
                    ? "正在生成完整离线包…"
                    : "保存到我的计划并生成完整离线包"
            }}
          </AppButton>
          <button type="button" class="visual-link" @click="router.push('/first-day')">
            用真实资产排出第一天行动路径 →
          </button>
          <button type="button" class="visual-link" @click="router.push('/procedures')">
            查看官方办理路径（政务 / 身后事）→
          </button>
          <button v-if="!hasWriteToken" type="button" class="visual-link" @click="router.push('/settings/security')">
            去设置连接本机写令牌
          </button>
          <button type="button" class="visual-link" @click="restart">重新体检</button>
        </div>
      </section>
      <p class="boundary-note">这是家庭应急准备清单，不是遗嘱或法律意见；所有平台办理流程和材料请以官方最新要求为准。我们不保存密码、验证码或私钥。</p>
    </template>
  </div>
</template>

<style scoped>
.quick-check-page {
  max-width: 980px;
  margin: 0 auto;
}

.wizard-card,
.report-card,
.report-hero,
.report-actions {
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.wizard-card {
  padding: clamp(22px, 4vw, 36px);
}

.wizard-top {
  display: flex;
  align-items: center;
  gap: 14px;
  margin-bottom: 26px;
}

.step-count {
  flex-shrink: 0;
  color: var(--muted-strong);
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}

.progress-track {
  flex: 1;
  height: 8px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--surface-soft, var(--line));
}

.progress-track span {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: var(--accent);
  transition: width 0.25s var(--ease);
}

.question-block {
  margin: 0;
  padding: 0;
  border: 0;
}

.question-block h2,
.choice-set legend {
  margin: 0;
  padding: 0;
  color: var(--ink);
  font-family: var(--font-display);
  font-size: clamp(24px, 3.2vw, 34px);
  font-weight: 500;
  line-height: 1.25;
}

.question-hint {
  max-width: 660px;
  margin: 10px 0 22px;
  color: var(--muted-strong);
  font-size: 15px;
  line-height: 1.65;
}

.text-field {
  display: grid;
  gap: 8px;
  color: var(--ink);
  font-size: 14px;
  font-weight: 600;
}

.text-field input {
  width: 100%;
  min-height: 48px;
  padding: 0 14px;
  border: 1px solid var(--line-strong);
  border-radius: 10px;
  background: var(--surface);
  color: var(--ink);
  font-size: 16px;
}

.two-fields {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}

.choice-list {
  display: grid;
  gap: 10px;
}

.choice-card {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface);
  cursor: pointer;
  transition: border-color var(--fast) var(--ease), background var(--fast) var(--ease);
}

.choice-card:hover,
.choice-card.is-selected {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.choice-card input {
  width: 18px;
  height: 18px;
  margin-top: 2px;
  accent-color: var(--accent);
}

.choice-card span {
  display: grid;
  gap: 3px;
}

.choice-card strong {
  color: var(--ink);
  font-size: 15px;
}

.choice-card em {
  color: var(--muted-strong);
  font-size: 13px;
  font-style: normal;
  line-height: 1.55;
}

.wizard-actions {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  margin-top: 28px;
}

.privacy-note,
.boundary-note {
  margin: 16px 0 0;
  color: var(--muted-strong);
  font-size: 12.5px;
  line-height: 1.65;
}

.report-hero {
  display: flex;
  align-items: center;
  gap: 24px;
  padding: clamp(22px, 3.2vw, 32px);
  margin-bottom: 16px;
}

.score-copy {
  display: flex;
  align-items: baseline;
  gap: 2px;
}

.score-copy strong {
  color: var(--ink);
  font-size: 32px;
  line-height: 1;
}

.score-copy small {
  color: var(--muted);
  font-size: 12px;
}

.report-copy {
  min-width: 0;
}

.report-eyebrow {
  color: var(--muted);
  font-size: 12px;
  letter-spacing: 0.12em;
}

.report-copy h2 {
  margin: 5px 0 6px;
  color: var(--ink);
  font-family: var(--font-display);
  font-size: clamp(24px, 3.2vw, 34px);
  font-weight: 500;
  line-height: 1.25;
}

.report-copy p {
  margin: 0;
  color: var(--muted-strong);
  font-size: 15px;
  line-height: 1.65;
}

.report-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
}

.report-chips span {
  padding: 4px 10px;
  border-radius: 999px;
  background: var(--surface-soft, var(--accent-soft));
  color: var(--ink-soft, var(--muted-strong));
  font-size: 12px;
}

.report-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
  margin-bottom: 16px;
}

.report-card {
  padding: 20px 22px;
}

.report-card h3 {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0 0 14px;
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 19px;
  font-weight: 500;
}

.finding-list,
.today-list {
  margin: 0;
  padding: 0;
}

.finding-list {
  display: grid;
  gap: 12px;
  list-style: none;
}

.finding-list li {
  display: flex;
  gap: 10px;
}

.finding-num {
  display: grid;
  flex-shrink: 0;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  background: var(--amber-soft);
  color: var(--amber);
  font-size: 12px;
  font-weight: 700;
  place-items: center;
}

.finding-list strong {
  color: var(--ink);
  font-size: 14px;
}

.finding-list p {
  margin: 3px 0 0;
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.6;
}

.today-list {
  display: grid;
  gap: 10px;
  padding-left: 20px;
  color: var(--ink-soft, var(--ink));
  font-size: 14px;
  line-height: 1.65;
}

.all-clear {
  margin: 0;
  color: var(--muted-strong);
  font-size: 14px;
}

.asset-map {
  margin-bottom: 16px;
}

.map-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.map-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 11px 12px;
  border: 1px solid var(--line);
  border-radius: 10px;
}

.map-item span {
  color: var(--muted-strong);
  font-size: 13px;
}

.map-item strong {
  font-size: 13px;
  text-align: right;
}

.map-item .tone-clear,
.map-item .tone-family,
.map-item .tone-done {
  color: var(--accent-strong);
}

.map-item .tone-vague,
.map-item .tone-self {
  color: var(--amber);
}

.map-item .tone-none,
.map-item .tone-not_yet {
  color: var(--clay);
}

.report-actions {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 24px;
  padding: 22px;
  flex-wrap: wrap;
}

.action-copy {
  max-width: 480px;
}

.action-copy h3 {
  margin: 0 0 6px;
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 20px;
  font-weight: 500;
}

.action-copy p {
  margin: 0;
  color: var(--muted-strong);
  font-size: 14px;
  line-height: 1.65;
}

.action-copy .success-note {
  margin-top: 8px;
  color: var(--accent-strong);
}

.action-copy .save-note {
  margin-top: 8px;
  padding: 9px 12px;
  border-radius: 8px;
  background: var(--surface-soft, var(--accent-soft));
}

.action-copy .save-note.is-error {
  background: var(--amber-soft);
  color: var(--amber);
}

.action-buttons {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 8px;
  min-width: min(100%, 280px);
}

.action-buttons .visual-link {
  text-align: center;
}

@media (max-width: 720px) {
  .two-fields,
  .report-grid,
  .map-grid {
    grid-template-columns: 1fr;
  }

  .report-hero {
    align-items: flex-start;
    flex-direction: column;
    gap: 16px;
  }

  .report-actions {
    flex-direction: column;
  }

  .action-buttons {
    width: 100%;
  }
}

.qc-lang-note {
  margin: 0 0 16px;
  padding: 12px 16px;
  border: 1px solid var(--line);
  border-left: 3px solid var(--accent);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: var(--ink-soft);
  font-size: 13.5px;
  line-height: 1.65;
}
</style>