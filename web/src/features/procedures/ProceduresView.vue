<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import EmergencyTabs from "@/features/emergency/EmergencyTabs.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import {
  PROCEDURE_CATEGORIES,
  PROCEDURES,
  proceduresByCategory,
  procedureCategoryLabel,
  procedureLifecycleLabel,
  procedureProvenanceLabel,
  procedureProvenanceTone,
  type ProcedureCard,
  type ProcedureCategory,
} from "./catalog";
import type { IconName } from "@/shared/icons/paths";
import {
  loadProcedureProgress,
  procedureDoneCount,
  saveProcedureProgress,
  toggleProcedureStep,
  type ProcedureProgressMap,
} from "./progress";
import { artTilt } from "@/shared/ui/artTilt";

const vArtTilt = artTilt;

const categoryIcons: Record<ProcedureCategory | "all", IconName> = {
  all: "list",
  government: "building",
  finance: "bank",
  platform: "phone",
  legal: "scale",
  funeral: "leaf",
};

const router = useRouter();
const { isEnglish } = useI18n();
const category = ref<ProcedureCategory | "all">("all");
const PAGE_SIZE = 6;
const visibleCount = ref(PAGE_SIZE);
const filtered = computed(() => proceduresByCategory(category.value));
const visible = computed(() => filtered.value.slice(0, visibleCount.value));
const hasMore = computed(() => visibleCount.value < filtered.value.length);
function isNarrowScreen(): boolean {
  return typeof window !== "undefined" && typeof window.matchMedia === "function" && window.matchMedia("(max-width: 760px)").matches;
}
const expanded = ref<string>(isNarrowScreen() ? "" : PROCEDURES[0]?.id ?? "");
const doneSteps = ref<ProcedureProgressMap>({});
const copiedId = ref("");
let copiedTimer: number | undefined;

async function copyText(text: string) {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return;
    }
  } catch {
    // HTTP or embedded contexts may block the async clipboard; fall back below.
  }
  const area = document.createElement("textarea");
  area.value = text;
  area.setAttribute("readonly", "");
  area.style.position = "fixed";
  area.style.opacity = "0";
  document.body.appendChild(area);
  area.select();
  try {
    document.execCommand("copy");
  } finally {
    area.remove();
  }
}

async function copyMaterials(item: ProcedureCard) {
  const text = `${item.title}\n可能需要带：${item.materials}\n去哪办：${item.officialEntry}\n官方电话：${item.hotline}`;
  await copyText(text);
  copiedId.value = item.id;
  if (copiedTimer) window.clearTimeout(copiedTimer);
  copiedTimer = window.setTimeout(() => {
    copiedId.value = "";
  }, 1800);
}

onBeforeUnmount(() => {
  if (copiedTimer) window.clearTimeout(copiedTimer);
});

onMounted(() => {
  doneSteps.value = loadProcedureProgress(typeof window === "undefined" ? null : window.localStorage);
});

function isStepDone(id: string, index: number) {
  return (doneSteps.value[id] ?? []).includes(index);
}

function doneCount(item: { id: string; steps: string[] }) {
  return procedureDoneCount(doneSteps.value, item.id, item.steps.length);
}

function toggleStep(id: string, index: number) {
  const stepCount = PROCEDURES.find((item) => item.id === id)?.steps.length ?? 0;
  const updated = toggleProcedureStep(doneSteps.value, id, index, stepCount);
  doneSteps.value = updated;
  saveProcedureProgress(typeof window === "undefined" ? null : window.localStorage, updated);
}

function clearProgress(id: string) {
  const updated = { ...doneSteps.value };
  delete updated[id];
  doneSteps.value = updated;
  saveProcedureProgress(typeof window === "undefined" ? null : window.localStorage, updated);
}

function toggle(id: string) {
  expanded.value = expanded.value === id ? "" : id;
}

watch(category, () => {
  visibleCount.value = PAGE_SIZE;
  expanded.value = filtered.value[0]?.id ?? "";
});

function showMore() {
  visibleCount.value += PAGE_SIZE;
}

async function printPage() {
  visibleCount.value = filtered.value.length;
  await nextTick();
  window.print();
}
</script>

<template>
  <div class="procedures-page">
    <PageHeader
      :eyebrow="isEnglish ? 'Official procedure paths' : '官方办理路径'"
      :title="isEnglish ? 'Government, finance and after-death steps: find the right door first' : '政务、金融与身后事：先找对门，再跑一趟'"
      :description="isEnglish ? '14 official paths: what to do first, what to bring, where to go and which hotline to call. Living emergencies stay separate from inheritance; official channels only.' : '14 条官方路径：先办什么、带什么、去哪办、打哪个电话。生前应急与身后继承分开，只索引官方渠道。'"
    >
    </PageHeader>

    <EmergencyTabs />

    <p v-if="isEnglish" class="proc-lang-note" role="note">
      <strong>Chinese reference content.</strong> The 14 official procedure guides below (steps, offices and
      hotlines) are currently provided in Chinese only; official names and phone numbers are kept verbatim
      to avoid translation mistakes.
    </p>

    <section class="proc-guide" aria-label="怎么使用官方办理路径">
      <img v-art-tilt class="proc-guide-art" src="/illustrations/procedures-court.webp" alt="" width="512" height="384" />
      <div class="proc-guide-copy">
        <div class="proc-guide-kicker"><AppIcon name="route" :size="15" />三步找到对的门</div>
        <ol class="proc-guide-steps">
          <li><span>1</span><div><strong>先确认场景</strong><small>人在世走生前应急，身故才走继承</small></div></li>
          <li><span>2</span><div><strong>选对办理口</strong><small>政务、金融、通信、公证各走各的官方入口</small></div></li>
          <li><span>3</span><div><strong>带齐材料再出发</strong><small>出发前拨官方电话确认材料与窗口</small></div></li>
        </ol>
      </div>
    </section>

    <section class="proc-notice" aria-label="边界说明">
      <div>
        <strong>只索引官方渠道：</strong>不卖殡葬套餐、不做收费代办、不接商业“一条龙”；出发前请拨官方电话确认材料。
      </div>
      <span class="proc-notice-count">共 {{ PROCEDURES.length }} 条 · 核对日期 2026-12-26 · 下次复核 2027-03-26</span>
    </section>

    <div class="proc-toolbar">
      <div class="proc-filters" role="group" aria-label="按类别筛选">
        <button
          v-for="item in PROCEDURE_CATEGORIES"
          :key="item.id"
          type="button"
          class="proc-filter"
          :class="{ active: category === item.id }"
          :aria-pressed="category === item.id"
          @click="category = item.id"
        >
          <AppIcon :name="categoryIcons[item.id]" :size="15" />
          {{ item.label }}
        </button>
      </div>
      <AppButton variant="secondary" size="sm" @click="printPage">
        <AppIcon name="deliverables" :size="15" />
        打印这一页
      </AppButton>
    </div>

    <div class="proc-list">
      <article v-for="item in visible" :key="item.id" class="proc-card" :class="{ 'is-open': expanded === item.id }">
        <header class="proc-card-head">
          <span class="proc-tile" :class="`is-${item.category}`" aria-hidden="true">
            <AppIcon :name="categoryIcons[item.category]" :size="20" />
          </span>
          <div class="proc-heading">
            <div class="proc-title-row">
              <span class="proc-chip">{{ procedureCategoryLabel(item.category) }}</span>
              <span class="proc-chip" :class="item.lifecycle === 'alive' ? 'is-alive' : 'is-after'">{{ procedureLifecycleLabel(item.lifecycle) }}</span>
              <h2>{{ item.title }}</h2>
            </div>
            <p class="proc-summary">{{ item.summary }}</p>
          </div>
          <div class="proc-head-actions">
            <span v-if="doneCount(item)" class="proc-progress-chip"><AppIcon name="check" :size="12" />{{ doneCount(item) }}/{{ item.steps.length }} 已办</span>
            <StatusPill :tone="procedureProvenanceTone(item.provenance)" :label="procedureProvenanceLabel(item.provenance)" />
            <button
              type="button"
              class="proc-toggle"
              :aria-expanded="expanded === item.id"
              :aria-controls="`proc-details-${item.id}`"
              @click="toggle(item.id)"
            >
              {{ expanded === item.id ? "收起" : "展开步骤" }}
              <AppIcon :name="expanded === item.id ? 'chevron-down' : 'chevron-right'" :size="14" />
            </button>
          </div>
        </header>

        <div v-show="expanded === item.id" :id="`proc-details-${item.id}`" class="proc-details">
        <div class="proc-grid">
          <div class="proc-main">
            <h3><AppIcon name="route" :size="15" />先做这几步</h3>
            <ol class="proc-steps">
              <li v-for="(step, index) in item.steps" :key="index">
                <button
                  type="button"
                  class="proc-step"
                  :class="{ 'is-done': isStepDone(item.id, index) }"
                  :aria-pressed="isStepDone(item.id, index)"
                  @click="toggleStep(item.id, index)"
                >
                  <span class="proc-step-num">
                    <AppIcon v-if="isStepDone(item.id, index)" name="check" :size="13" />
                    <template v-else>{{ index + 1 }}</template>
                  </span>
                  <span class="proc-step-text">{{ step }}</span>
                </button>
              </li>
            </ol>
            <div class="proc-materials-head">
              <h3><AppIcon name="folder" :size="15" />可能需要带</h3>
              <div class="proc-material-actions">
                <button v-if="doneCount(item)" type="button" class="proc-clear" @click="clearProgress(item.id)">清空进度</button>
                <button type="button" class="proc-copy" :aria-label="`${copiedId === item.id ? '已复制' : '复制材料清单'}：${item.title}`" @click="copyMaterials(item)">
                  <AppIcon :name="copiedId === item.id ? 'check' : 'list'" :size="12" />{{ copiedId === item.id ? "已复制" : "复制材料清单" }}
                </button>
              </div>
            </div>
            <p class="proc-materials"><AppIcon name="file" :size="15" /><span>{{ item.materials }}</span></p>
          </div>
          <aside class="proc-side">
            <div class="proc-fact">
              <span><AppIcon name="pin" :size="14" />去哪办</span>
              <strong>{{ item.officialEntry }}</strong>
            </div>
            <div class="proc-fact">
              <span><AppIcon name="phone" :size="14" />官方电话</span>
              <strong>{{ item.hotline }}</strong>
            </div>
            <div class="proc-fact">
              <span><AppIcon name="calendar" :size="14" />核对日期</span>
              <strong>{{ item.verifiedAt }}</strong>
            </div>
            <div class="proc-fact">
              <span><AppIcon name="clock" :size="14" />下次复核</span>
              <strong>{{ item.nextReviewAt }}</strong>
            </div>
            <div class="proc-sources">
              <span><AppIcon name="link" :size="14" />官方来源</span>
              <a
                v-for="source in item.sources"
                :key="source.url"
                :href="source.url"
                target="_blank"
                rel="noopener noreferrer"
              >{{ source.title }} ↗</a>
            </div>
          </aside>
        </div>

        <p class="proc-region">
          <AppIcon name="alert" :size="15" />
          <span>{{ item.regionNote }}</span>
        </p>
        </div>
      </article>
    </div>
    <div v-if="hasMore" class="proc-more-wrap">
      <AppButton variant="secondary" @click="showMore">
        <AppIcon name="chevron-down" :size="15" />
        {{ isEnglish ? `Show remaining ${filtered.length - visibleCount} paths` : `显示其余 ${filtered.length - visibleCount} 条路径` }}
      </AppButton>
      <span>{{ visibleCount }} / {{ filtered.length }}</span>
    </div>

    <p class="proc-boundary">
      这是家庭应急参考，不是法律意见或官方办事承诺；优先级：先打官方电话确认材料与窗口，再决定谁去哪一趟。如果你需要让家里人直接照着走，请回到
      <button type="button" class="proc-inline-link" @click="router.push('/first-day')">第一天行动路径</button>
      生成按你家资产排序的行动单。
    </p>
  </div>
</template>

<style scoped>
.procedures-page {
  width: min(100%, 1080px);
  margin: 0 auto;
  padding-bottom: 28px;
}

.proc-guide {
  display: grid;
  grid-template-columns: 148px minmax(0, 1fr);
  gap: 18px;
  align-items: center;
  margin-bottom: 14px;
  padding: 14px 18px;
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: linear-gradient(120deg, var(--surface) 0%, color-mix(in srgb, var(--accent-soft) 55%, var(--surface)) 100%);
  box-shadow: var(--shadow-sm);
}

.proc-guide-art {
  display: block;
  width: 148px;
  height: 112px;
  object-fit: cover;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface-soft);
}

.proc-guide-kicker {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--accent);
  font-size: 12.5px;
  font-weight: 700;
  letter-spacing: 0.04em;
}

.proc-guide-steps {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 12px;
  margin: 8px 0 0;
  padding: 0;
  list-style: none;
}

.proc-guide-steps li {
  display: flex;
  align-items: flex-start;
  gap: 8px;
}

.proc-guide-steps li > span {
  display: grid;
  flex-shrink: 0;
  width: 22px;
  height: 22px;
  margin-top: 1px;
  border-radius: 50%;
  background: var(--accent);
  color: var(--surface);
  font-size: 12px;
  font-weight: 700;
  place-items: center;
}

.proc-guide-steps strong {
  display: block;
  color: var(--ink);
  font-size: 13.5px;
  line-height: 1.4;
}

.proc-guide-steps small {
  display: block;
  margin-top: 2px;
  color: var(--muted);
  font-size: 12px;
  line-height: 1.5;
}

.proc-notice {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px 18px;
  margin-top: 18px;
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-left: 3px solid var(--accent);
  border-radius: var(--radius-md);
  background: var(--surface);
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1.65;
}

.proc-notice strong {
  color: var(--ink);
}

.proc-notice-count {
  flex: 0 1 auto;
  min-width: 0;
  max-width: 100%;
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.55;
  overflow-wrap: anywhere;
}

.proc-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-top: 16px;
}

.proc-filters {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.proc-filter {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 36px;
  padding: 0 14px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--ink-soft);
  font: inherit;
  font-size: 14px;
  cursor: pointer;
}

.proc-filter.active {
  border-color: var(--accent);
  background: var(--accent);
  color: var(--surface);
  font-weight: 600;
}

.proc-filter:focus-visible {
  outline: 2px solid var(--accent-strong);
  outline-offset: 2px;
}

.proc-list {
  display: grid;
  gap: 16px;
  margin-top: 16px;
}

.proc-card {
  padding: clamp(18px, 2.2vw, 26px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.proc-card-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.proc-title-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.proc-title-row h2 {
  margin: 0;
  font-size: clamp(20px, 2.2vw, 25px);
  line-height: 1.3;
}

.proc-chip {
  display: inline-flex;
  align-items: center;
  padding: 2px 9px;
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--muted-strong);
  font-size: 12px;
  line-height: 1.6;
  white-space: nowrap;
}

.proc-chip.is-alive {
  border-color: var(--accent);
  color: var(--accent);
  font-weight: 600;
}

.proc-heading {
  flex: 1;
  min-width: 0;
}

.proc-tile {
  display: grid;
  flex-shrink: 0;
  width: 44px;
  height: 44px;
  border-radius: 13px;
  background: var(--accent-soft);
  color: var(--accent);
  place-items: center;
}

.proc-tile.is-government {
  background: var(--accent-soft);
  color: var(--accent);
}

.proc-tile.is-finance {
  background: var(--amber-soft);
  color: var(--amber);
}

.proc-tile.is-platform {
  background: var(--info-soft);
  color: var(--info);
}

.proc-tile.is-legal {
  background: var(--clay-soft);
  color: var(--clay);
}

.proc-tile.is-funeral {
  background: var(--sage-soft);
  color: var(--sage);
}

.proc-progress-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 3px 9px;
  border-radius: 999px;
  background: var(--sage-soft);
  color: var(--sage);
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
}

.proc-head-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-shrink: 0;
}

.proc-toggle {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 34px;
  padding: 0 11px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--accent-strong);
  font: inherit;
  font-size: 13px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
}

.proc-toggle:hover {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.proc-toggle:focus-visible {
  outline: 2px solid var(--accent-strong);
  outline-offset: 2px;
}

.proc-card:not(.is-open) {
  padding: 16px 20px;
}

.proc-details {
  padding-top: 2px;
}

.proc-summary {
  margin: 8px 0 0;
  color: var(--ink-soft);
  font-size: 15px;
  line-height: 1.7;
}

.proc-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.55fr) minmax(0, 1fr);
  gap: 18px;
  margin-top: 14px;
}

.proc-main h3 {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 14px 0 0;
  color: var(--muted-strong);
  font-size: 13px;
  font-weight: 700;
  letter-spacing: 0.04em;
}

.proc-materials-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-top: 14px;
}

.proc-materials-head h3 {
  margin: 0;
}

.proc-clear {
  border: 0;
  background: none;
  color: var(--muted);
  font: inherit;
  font-size: 12px;
  text-decoration: underline;
  cursor: pointer;
}

.proc-clear:hover {
  color: var(--accent-strong);
}

.proc-material-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 10px;
}

.proc-copy {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 3px 9px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--accent-strong);
  font: inherit;
  font-size: 12px;
  line-height: 1.5;
  cursor: pointer;
  transition: border-color 0.16s ease, background 0.16s ease;
}

.proc-copy:hover {
  border-color: color-mix(in srgb, var(--accent) 38%, var(--line));
  background: var(--accent-soft);
}

.proc-main h3:first-child {
  margin-top: 0;
}

.proc-steps {
  position: relative;
  display: grid;
  gap: 8px;
  margin: 9px 0 0;
  padding: 0;
  list-style: none;
}

.proc-steps::before {
  content: "";
  position: absolute;
  top: 16px;
  bottom: 16px;
  left: 12px;
  width: 1.5px;
  background: var(--line-strong);
}

.proc-steps li {
  position: relative;
}

.proc-step {
  display: flex;
  width: 100%;
  align-items: flex-start;
  gap: 10px;
  padding: 0;
  border: 0;
  background: none;
  color: var(--ink);
  font: inherit;
  font-size: 14.5px;
  line-height: 1.65;
  text-align: left;
  cursor: pointer;
}

.proc-step:focus-visible {
  border-radius: 8px;
  outline: 2px solid var(--accent-strong);
  outline-offset: 2px;
}

.proc-step-num {
  position: relative;
  z-index: 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  width: 24px;
  height: 24px;
  margin-top: 1px;
  border-radius: 999px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-size: 13px;
  font-weight: 700;
  box-shadow: 0 0 0 4px var(--surface);
}

.proc-step.is-done .proc-step-num {
  background: var(--sage);
  color: var(--surface);
}

.proc-step.is-done .proc-step-text {
  color: var(--muted);
}

.proc-materials {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  margin: 8px 0 0;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
  color: var(--ink);
  font-size: 14px;
  line-height: 1.65;
}

.proc-materials :deep(svg) {
  flex-shrink: 0;
  margin-top: 3px;
  color: var(--muted);
}

.proc-side {
  display: grid;
  align-content: start;
  gap: 10px;
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.proc-fact span,
.proc-sources span {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-bottom: 2px;
  color: var(--muted-strong);
  font-size: 12.5px;
}

.proc-fact strong {
  display: block;
  color: var(--ink);
  font-size: 14px;
  font-weight: 600;
  line-height: 1.55;
  word-break: break-word;
}

.proc-sources a {
  display: block;
  margin-top: 4px;
  color: var(--accent-strong);
  font-size: 13px;
  line-height: 1.55;
  text-decoration: underline;
  word-break: break-word;
}

.proc-region {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  margin: 14px 0 0;
  padding-top: 12px;
  border-top: 1px dashed var(--line);
  color: var(--muted-strong);
  font-size: 13.5px;
  line-height: 1.65;
}

.proc-region :deep(svg) {
  flex-shrink: 0;
  margin-top: 3px;
  color: var(--clay);
}

.proc-boundary {
  margin: 18px 0 0;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.7;
}

.proc-inline-link {
  border: 0;
  background: none;
  color: var(--accent-strong);
  font: inherit;
  font-weight: 600;
  text-decoration: underline;
  cursor: pointer;
}

@media (max-width: 760px) {
  .proc-guide {
    grid-template-columns: 92px minmax(0, 1fr);
    gap: 12px;
    padding: 12px;
  }

  .proc-guide-art {
    width: 92px;
    height: 92px;
  }

  .proc-guide-steps {
    grid-template-columns: 1fr;
    gap: 6px;
  }

  .proc-guide-steps small {
    display: none;
  }

  .proc-grid {
    grid-template-columns: 1fr;
  }

  .proc-card-head {
    flex-direction: column;
  }

  .proc-head-actions {
    width: 100%;
    justify-content: flex-start;
    flex-wrap: wrap;
  }

  .proc-tile {
    width: 38px;
    height: 38px;
    border-radius: 11px;
  }
}

@media print {
  .proc-guide,
  .proc-toolbar,
  .proc-boundary,
  .proc-toggle,
  .proc-clear,
  .proc-copy,
  .proc-progress-chip {
    display: none;
  }

  .proc-step.is-done .proc-step-text {
    color: var(--ink);
  }

  .proc-details {
    display: block !important;
  }

  .proc-card {
    break-inside: auto;
    box-shadow: none;
  }
}

.proc-lang-note {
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

.proc-more-wrap { display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 10px; margin: 14px 0 6px; }
.proc-more-wrap span { color: var(--muted); font-size: 12px; }
@media (max-width: 640px) { .proc-more-wrap :deep(.app-button) { width: 100%; } }
</style>
