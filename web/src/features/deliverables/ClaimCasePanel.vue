<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import SectionCard from "@/shared/ui/SectionCard.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import { platformClient } from "@/platform/client";
import { formatDateTime } from "@/shared/format";
import type { ClaimCaseView, ClaimTask, ClaimTaskStatus } from "@/platform/types";

const emit = defineEmits<{ (event: "changed"): void }>();
const { locale } = useI18n();
const isEnglish = computed(() => locale.value === "en-US");
const copy = computed(() =>
  isEnglish.value
    ? {
        eyebrow: "Claim case center",
        title: "Claim case center",
        desc: "One claim pack per asset: required documents, ordered steps, official entry, and a task status your family can update from the handoff page.",
        print: "Print claim checklist",
        refresh: "Refresh",
        taskProgress: "Progress",
        assignee: "Owner",
        assigneePlaceholder: "Who is handling this",
        note: "Notes",
        notePlaceholder: "e.g. called support, ticket no., missing document…",
        save: "Save progress",
        saving: "Saving…",
        saved: "Progress updated.",
        pack: "Open claim pack: documents & steps",
        docs: "Required documents",
        steps: "How to claim",
        official: "Official policy / help page",
        form: "Official form / entry",
        risk: "Risk notes",
        policy: "Matched policy",
        noPolicy: "No policy entry matched; confirm with the platform's official channel and record the ticket.",
        verified: "Manually verified",
        unverified: "Not manually verified",
        time: "Est. time",
        difficulty: "Difficulty",
        credential: "Credential location",
        beneficiary: "Beneficiary",
        emptyTitle: "No assets to claim yet",
        emptyDesc: "Add assets first; each asset will automatically get its own claim pack and task.",
        activity: "Recent activity",
        noActivity: "No claim task updates yet.",
        todo: "To prepare",
        preparing: "Gathering documents",
        in_progress: "In progress",
        done: "Done",
        blocked: "Blocked",
        errorLoad: "Could not load the claim case.",
        errorSave: "Could not update this task.",
        empty: "—",
        all: "All tasks",
        filterHint: "Tap a status to filter · 3 tasks per page",
        showMore: "Show remaining {count} claim tasks",
        noMatch: "No claim tasks with this status.",
      }
    : {
        eyebrow: "认领案件中心",
        title: "认领案件中心",
        desc: "每项资产一份认领包：所需材料、办理步骤、官方入口，以及家人可在领取页直接更新的办理进度。",
        print: "打印认领清单",
        refresh: "刷新",
        taskProgress: "办理进度",
        assignee: "负责人",
        assigneePlaceholder: "谁在办这项",
        note: "办理备注",
        notePlaceholder: "例如：已电话联系客服，工单号，缺什么材料…",
        save: "保存进度",
        saving: "保存中…",
        saved: "进度已更新。",
        pack: "查看认领包：所需材料与办理步骤",
        docs: "所需材料",
        steps: "办理步骤",
        official: "官方政策 / 帮助入口",
        form: "官方表格 / 入口",
        risk: "风险提示",
        policy: "匹配政策",
        noPolicy: "暂未匹配到政策条目；请通过平台官方渠道核实并记录工单。",
        verified: "已人工核实",
        unverified: "尚未人工核实",
        time: "预计",
        difficulty: "难度",
        credential: "凭证位置",
        beneficiary: "受益人",
        emptyTitle: "还没有可认领的资产",
        emptyDesc: "先登记资产；每项资产会自动生成一份认领包和一条认领任务。",
        activity: "最近动态",
        noActivity: "还没有认领进度更新。",
        todo: "待准备",
        preparing: "材料准备中",
        in_progress: "办理中",
        done: "已办结",
        blocked: "受阻",
        errorLoad: "读取认领案件失败。",
        errorSave: "更新认领进度失败。",
        empty: "—",
        all: "全部任务",
        filterHint: "点击状态筛选 · 每次显示 3 项",
        showMore: "展开其余 {count} 项认领任务",
        noMatch: "当前状态下没有认领任务。",
      },
);
const statuses: ClaimTaskStatus[] = ["todo", "preparing", "in_progress", "done", "blocked"];
function statusLabel(status: string): string {
  return copy.value[status as keyof typeof copy.value] as string ?? copy.value.todo;
}
function statusTone(status: string): "planned" | "ready" | "warn" {
  if (status === "done") return "ready";
  if (status === "blocked") return "warn";
  return "planned";
}

const caseView = ref<ClaimCaseView | null>(null);
const loading = ref(true);
const error = ref("");
const notice = ref("");
const busyId = ref("");
const drafts = reactive<Record<string, { status: ClaimTaskStatus; assignee: string; note: string }>>({});
const filter = ref<"all" | ClaimTaskStatus>("all");
const visibleLimit = ref(3);
const filteredTasks = computed(() => {
  const tasks = caseView.value?.tasks ?? [];
  return filter.value === "all" ? tasks : tasks.filter((task) => task.status === filter.value);
});
const visibleTasks = computed(() => filteredTasks.value.slice(0, visibleLimit.value));
const remainingTasks = computed(() => Math.max(0, filteredTasks.value.length - visibleTasks.value.length));
function toggleFilter(next: ClaimTaskStatus) {
  filter.value = filter.value === next ? "all" : next;
  visibleLimit.value = 3;
}
function setAllFilter() {
  filter.value = "all";
  visibleLimit.value = 3;
}
function showMoreTasks() {
  visibleLimit.value += 3;
}

function hydrate(view: ClaimCaseView) {
  caseView.value = view;
  for (const task of view.tasks) {
    drafts[task.assetId] = {
      status: task.status,
      assignee: task.assignee,
      note: task.note,
    };
  }
}

async function load() {
  loading.value = true;
  error.value = "";
  try {
    const envelope = await platformClient.getClaimCase();
    if (envelope.success && envelope.data) hydrate(envelope.data);
    else error.value = envelope.message || copy.value.errorLoad;
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : copy.value.errorLoad;
  } finally {
    loading.value = false;
  }
}

async function saveTask(task: ClaimTask) {
  const draft = drafts[task.assetId];
  if (!draft) return;
  error.value = "";
  notice.value = "";
  busyId.value = task.assetId;
  try {
    const envelope = await platformClient.updateClaimTask({
      id: task.assetId,
      status: draft.status,
      assignee: draft.assignee,
      note: draft.note,
    });
    if (!envelope.success || !envelope.data) {
      error.value = envelope.message || copy.value.errorSave;
      return;
    }
    hydrate(envelope.data);
    notice.value = `${task.assetName} · ${copy.value.saved}`;
    emit("changed");
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : copy.value.errorSave;
  } finally {
    busyId.value = "";
  }
}

function printChecklist() {
  if (typeof window !== "undefined") window.print();
}

function fmt(value: string): string {
  return value ? formatDateTime(value, locale.value, true) : copy.value.empty;
}

onMounted(load);
</script>

<template>
  <SectionCard :title="copy.title" :subtitle="copy.desc" class="claim-case">
    <div class="cc-toolbar">
      <div class="cc-toolbar-left">
        <span class="cc-eyebrow">{{ copy.eyebrow }}</span>
        <StatusPill
          v-if="caseView"
          :tone="caseView.total && caseView.done === caseView.total ? 'ready' : 'planned'"
          :label="`${caseView.done}/${caseView.total} ${copy.done}`"
        />
      </div>
      <div class="cc-actions">
        <AppButton size="sm" variant="ghost" :disabled="loading" @click="load">{{ copy.refresh }}</AppButton>
        <AppButton size="sm" variant="ghost" :disabled="!caseView?.total" @click="printChecklist">
          <AppIcon name="file" :size="14" />{{ copy.print }}
        </AppButton>
      </div>
    </div>

    <div v-if="loading" class="cc-skeleton" aria-hidden="true"></div>
    <template v-else>
      <p v-if="error" class="cc-error" role="alert">{{ error }}</p>
      <p v-if="notice" class="cc-notice" role="status">{{ notice }}</p>
      <div v-if="caseView && caseView.total === 0" class="cc-empty">
        <strong>{{ copy.emptyTitle }}</strong>
        <p>{{ copy.emptyDesc }}</p>
      </div>
      <template v-else-if="caseView">
        <p class="cc-filter-hint">{{ copy.filterHint }}</p>
        <div class="cc-stats" role="group" :aria-label="copy.filterHint">
          <button type="button" class="cc-stat" :class="{ 'is-active': filter === 'todo' }" :aria-pressed="filter === 'todo'" @click="toggleFilter('todo')"><span>{{ copy.todo }}</span><strong>{{ caseView.counts.todo }}</strong></button>
          <button type="button" class="cc-stat" :class="{ 'is-active': filter === 'preparing' }" :aria-pressed="filter === 'preparing'" @click="toggleFilter('preparing')"><span>{{ copy.preparing }}</span><strong>{{ caseView.counts.preparing }}</strong></button>
          <button type="button" class="cc-stat" :class="{ 'is-active': filter === 'in_progress' }" :aria-pressed="filter === 'in_progress'" @click="toggleFilter('in_progress')"><span>{{ copy.in_progress }}</span><strong>{{ caseView.counts.inProgress }}</strong></button>
          <button type="button" class="cc-stat cc-stat-done" :class="{ 'is-active': filter === 'done' }" :aria-pressed="filter === 'done'" @click="toggleFilter('done')"><span>{{ copy.done }}</span><strong>{{ caseView.counts.done }}</strong></button>
          <button type="button" class="cc-stat cc-stat-blocked" :class="{ 'is-active': filter === 'blocked' }" :aria-pressed="filter === 'blocked'" @click="toggleFilter('blocked')"><span>{{ copy.blocked }}</span><strong>{{ caseView.counts.blocked }}</strong></button>
        </div>

        <div v-if="filter !== 'all'" class="cc-filter-active">
          <span>{{ copy.filterHint }}</span>
          <button type="button" class="cc-clear-btn" @click="setAllFilter">{{ copy.all }}</button>
        </div>
        <p v-if="!filteredTasks.length" class="cc-empty">{{ copy.noMatch }}</p>
        <div v-else class="cc-list">
          <article v-for="task in visibleTasks" :key="task.assetId" class="cc-card">
            <header class="cc-card-head">
              <div>
                <h3>{{ task.assetName }}</h3>
                <p class="cc-meta">
                  {{ task.platform || copy.empty }} · {{ task.kind }}
                  <template v-if="task.beneficiary"> · {{ copy.beneficiary }}：{{ task.beneficiary }}</template>
                </p>
                <p v-if="task.credentialLocation" class="cc-meta">{{ copy.credential }}：{{ task.credentialLocation }}</p>
              </div>
              <StatusPill :tone="statusTone(drafts[task.assetId]?.status ?? task.status)" :label="statusLabel(drafts[task.assetId]?.status ?? task.status)" />
            </header>

            <details class="cc-pack">
              <summary>{{ copy.pack }}</summary>
              <div v-if="task.pack.hasPolicy" class="cc-policy">
                <strong>{{ copy.policy }}：</strong>{{ isEnglish && task.pack.policyNameEn ? task.pack.policyNameEn : task.pack.policyName }}
                <span class="cc-badge" :class="task.pack.policyStatus === 'verified' ? 'is-verified' : 'is-unverified'">
                  {{ task.pack.policyStatus === "verified" ? copy.verified : copy.unverified }}
                </span>
                <span v-if="task.pack.estimatedTime"> · {{ copy.time }} {{ task.pack.estimatedTime }}</span>
                <span v-if="task.pack.difficulty"> · {{ copy.difficulty }} {{ task.pack.difficulty }}</span>
              </div>
              <p v-else class="cc-muted">{{ copy.noPolicy }}</p>
              <h4>{{ copy.docs }}</h4>
              <ul class="cc-docs">
                <li v-for="(doc, index) in task.pack.requiredDocuments" :key="`doc-${index}`">{{ doc }}</li>
              </ul>
              <h4>{{ copy.steps }}</h4>
              <ol class="cc-steps">
                <li v-for="(step, index) in task.pack.processSteps" :key="`step-${index}`">{{ step }}</li>
              </ol>
              <p class="cc-links">
                <a v-if="/^https?:\/\//.test(task.pack.policySourceUrl)" :href="task.pack.policySourceUrl" target="_blank" rel="noreferrer">{{ copy.official }} ↗</a>
                <a v-if="/^https?:\/\//.test(task.pack.inheritanceFormUrl)" :href="task.pack.inheritanceFormUrl" target="_blank" rel="noreferrer">{{ copy.form }} ↗</a>
              </p>
              <p v-if="task.pack.riskWarnings" class="cc-risk"><strong>{{ copy.risk }}：</strong>{{ task.pack.riskWarnings }}</p>
              <p v-if="task.pack.policyProvenanceNote" class="cc-muted">{{ task.pack.policyProvenanceNote }}</p>
            </details>

            <div v-if="drafts[task.assetId]" class="cc-form">
              <label class="cc-field">
                <span>{{ copy.taskProgress }}</span>
                <select v-model="drafts[task.assetId].status">
                  <option v-for="status in statuses" :key="status" :value="status">{{ statusLabel(status) }}</option>
                </select>
              </label>
              <label class="cc-field">
                <span>{{ copy.assignee }}</span>
                <input v-model="drafts[task.assetId].assignee" type="text" maxlength="80" :placeholder="copy.assigneePlaceholder" autocomplete="off" />
              </label>
              <label class="cc-field cc-field-note">
                <span>{{ copy.note }}</span>
                <textarea v-model="drafts[task.assetId].note" rows="2" maxlength="500" :placeholder="copy.notePlaceholder"></textarea>
              </label>
              <AppButton variant="primary" size="sm" :disabled="busyId === task.assetId" @click="saveTask(task)">
                {{ busyId === task.assetId ? copy.saving : copy.save }}
              </AppButton>
            </div>
            <p v-if="task.updatedAt" class="cc-updated">{{ copy.save }} · {{ fmt(task.updatedAt) }} · {{ task.updatedBy }}</p>
          </article>
        </div>
        <div v-if="remainingTasks > 0" class="cc-more-row">
          <AppButton variant="ghost" size="sm" @click="showMoreTasks">{{ copy.showMore.replace("{count}", String(remainingTasks)) }}</AppButton>
        </div>

        <div class="cc-activity">
          <h3>{{ copy.activity }}</h3>
          <p v-if="!caseView.activity.length" class="cc-muted">{{ copy.noActivity }}</p>
          <ul v-else>
            <li v-for="(item, index) in caseView.activity.slice(0, 6)" :key="`${item.at}-${index}`">
              <span class="cc-at">{{ fmt(item.at) }}</span>
              <span><strong>{{ item.assetName }}</strong> → {{ statusLabel(item.status) }}<template v-if="item.note"> · {{ item.note }}</template> <em>({{ item.by }})</em></span>
            </li>
          </ul>
        </div>
      </template>
    </template>
  </SectionCard>
</template>

<style scoped>
.claim-case { margin-top: 22px; }
.cc-title { display: inline-flex; align-items: center; gap: 8px; }
.cc-toolbar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px; margin-bottom: 14px; }
.cc-toolbar-left { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
.cc-eyebrow { color: var(--muted-strong); font-size: 11px; font-weight: 700; letter-spacing: 0.14em; text-transform: uppercase; }
.cc-actions { display: flex; flex-wrap: wrap; gap: 6px; }
.cc-stats { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 8px; margin-bottom: 14px; }
.cc-filter-hint { margin: 0 0 6px; color: var(--muted); font-size: 11.5px; }
.cc-stat { display: flex; flex-direction: column; gap: 2px; padding: 10px 12px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--surface-soft); color: inherit; font: inherit; text-align: left; cursor: pointer; transition: border-color var(--fast) var(--ease), box-shadow var(--fast) var(--ease); }
.cc-stat:hover { border-color: var(--accent); }
.cc-stat:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.cc-stat.is-active { border-color: var(--accent); box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 22%, transparent); }
.cc-filter-active { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 10px; color: var(--muted-strong); font-size: 12.5px; }
.cc-clear-btn { min-height: 32px; padding: 0 11px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface-soft); color: var(--accent-strong); font: inherit; font-size: 12.5px; font-weight: 600; cursor: pointer; }
.cc-more-row { display: flex; justify-content: center; margin-top: 10px; }
.cc-stat span { color: var(--muted-strong); font-size: 12px; }
.cc-stat strong { color: var(--ink); font-size: 22px; line-height: 1.15; }
.cc-stat-done { border-color: #c9dfd0; background: #eef7f1; }
.cc-stat-blocked { border-color: #e8d3c0; background: #fbf4eb; }
.cc-list { display: grid; gap: 12px; }
.cc-card { padding: 14px 16px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--surface); }
.cc-card-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; }
.cc-card-head h3 { margin: 0 0 3px; color: var(--ink); font-size: 16.5px; }
.cc-meta { margin: 2px 0 0; color: var(--muted-strong); font-size: 12.5px; line-height: 1.55; overflow-wrap: anywhere; }
.cc-pack { margin-top: 10px; padding: 9px 11px; border: 1px solid var(--line); border-radius: 9px; background: var(--surface-soft); }
.cc-pack summary { color: var(--accent-strong); font-size: 13.5px; font-weight: 600; cursor: pointer; }
.cc-policy { margin: 8px 0 0; color: var(--ink-soft); font-size: 13px; line-height: 1.6; }
.cc-badge { display: inline-block; margin-left: 5px; padding: 1px 7px; border-radius: 999px; font-size: 11px; font-weight: 600; }
.cc-badge.is-verified { background: #e8f2ec; color: #1f5c3a; }
.cc-badge.is-unverified { background: #faf2e5; color: #7a4c17; }
.cc-pack h4 { margin: 10px 0 4px; color: var(--ink-soft); font-size: 12.5px; }
.cc-docs { margin: 0; padding-left: 20px; color: var(--ink-soft); font-size: 13px; line-height: 1.65; }
.cc-steps { margin: 0; padding-left: 21px; color: var(--ink-soft); font-size: 13px; line-height: 1.65; }
.cc-links { display: flex; flex-wrap: wrap; gap: 10px; margin: 8px 0 0; font-size: 13px; }
.cc-links a { color: var(--accent-strong); font-weight: 600; }
.cc-risk { margin: 8px 0 0; padding: 7px 9px; border-left: 3px solid #84561d; border-radius: 6px; background: #faf2e5; color: #5f3c12; font-size: 12.5px; line-height: 1.6; }
.cc-muted { margin: 6px 0 0; color: var(--muted-strong); font-size: 12.5px; line-height: 1.55; }
.cc-form { display: grid; grid-template-columns: 170px 170px minmax(0, 1fr) auto; align-items: end; gap: 9px; margin-top: 12px; padding-top: 12px; border-top: 1px dashed var(--line); }
.cc-field { display: flex; flex-direction: column; gap: 4px; color: var(--muted-strong); font-size: 12px; font-weight: 600; }
.cc-field select, .cc-field input, .cc-field textarea { width: 100%; min-height: 38px; padding: 7px 9px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); font: inherit; font-size: 13px; font-weight: 400; }
.cc-field textarea { resize: vertical; min-height: 38px; }
.cc-field select:focus-visible, .cc-field input:focus-visible, .cc-field textarea:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.cc-updated { margin: 7px 0 0; color: var(--muted-strong); font-size: 11.5px; }
.cc-activity { margin-top: 16px; padding-top: 12px; border-top: 1px solid var(--line); }
.cc-activity h3 { margin: 0 0 6px; color: var(--ink); font-size: 13.5px; }
.cc-activity ul { display: grid; gap: 6px; margin: 0; padding: 0; list-style: none; }
.cc-activity li { display: flex; flex-wrap: wrap; gap: 6px 10px; color: var(--ink-soft); font-size: 12.5px; line-height: 1.55; }
.cc-at { color: var(--muted-strong); white-space: nowrap; }
.cc-activity em { color: var(--muted-strong); font-style: normal; }
.cc-error { margin: 0 0 12px; padding: 10px 12px; border: 1px solid #e3c6bd; border-radius: 8px; background: #fbf1ee; color: #8a2f16; font-size: 13.5px; }
.cc-notice { margin: 0 0 12px; padding: 10px 12px; border: 1px solid #c9dfd0; border-radius: 8px; background: #eef7f1; color: #1f5c3a; font-size: 13.5px; }
.cc-empty { padding: 16px; border: 1px dashed var(--line); border-radius: var(--radius-sm); color: var(--muted-strong); font-size: 13.5px; }
.cc-empty strong { display: block; margin-bottom: 4px; color: var(--ink); }
.cc-empty p { margin: 0; line-height: 1.6; }
.cc-skeleton { height: 120px; border-radius: var(--radius-sm); background: var(--surface-soft); }
@media (max-width: 860px) {
  .cc-stats { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .cc-form { grid-template-columns: 1fr 1fr; }
  .cc-field-note { grid-column: 1 / -1; }
  .cc-form :deep(.app-button) { grid-column: 1 / -1; width: 100%; }
}
@media (max-width: 480px) { .cc-stats { grid-template-columns: repeat(2, minmax(0, 1fr)); } .cc-form { grid-template-columns: 1fr; } .cc-card { padding: 12px; } }
@media print { .cc-actions, .cc-form, .cc-updated { display: none; } }
</style>
