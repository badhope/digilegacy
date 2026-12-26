<script setup lang="ts">
import { computed } from "vue";
import { useRoute, useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import BarList from "@/shared/ui/BarList.vue";
import ErrorState from "@/shared/ui/ErrorState.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import SectionCard from "@/shared/ui/SectionCard.vue";
import SkeletonBlock from "@/shared/ui/SkeletonBlock.vue";
import SparkBars from "@/shared/ui/SparkBars.vue";
import StackedBar from "@/shared/ui/StackedBar.vue";
import StatStrip from "@/shared/ui/StatStrip.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { formatDateTime } from "@/shared/format";
import { useI18n } from "@/platform/i18n";
import { useResource } from "@/platform/useResource";
import { platformClient } from "@/platform/client";
import type { AgentRun } from "@/platform/types";
import { loadRuns } from "./api";
import ToolsView from "./ToolsView.vue";
import ApprovalsView from "./ApprovalsView.vue";

const route = useRoute();
const router = useRouter();
const { t, locale } = useI18n();
const { data, loading, error, reload } = useResource(loadRuns);
const usageResource = useResource(() => platformClient.usageSummary(30));
const approvalResource = useResource(() => platformClient.listApprovals({ status: "pending" }));

const activeTab = computed<"runs" | "approvals" | "tools">(() => {
  const value = route.query.tab;
  return value === "approvals" || value === "tools" ? value : "runs";
});
const tabs = computed(() => [
  { id: "runs" as const, label: t("automation.runs"), count: 0 },
  { id: "approvals" as const, label: t("automation.approvals"), count: approvalResource.data.value?.pending ?? 0 },
  { id: "tools" as const, label: t("automation.tools"), count: 0 },
]);

const waiting = computed(() => approvalResource.data.value?.pending ?? 0);
const failed = computed(() => data.value?.items.filter((run) => run.status === "failed").length ?? 0);
const usage = computed(() => usageResource.data.value);
const usageLoading = usageResource.loading;
const usageError = usageResource.error;

function formatTokens(value: number | undefined): string {
  return new Intl.NumberFormat(locale.value === "zh-CN" ? "zh-CN" : "en-US").format(value ?? 0);
}

function formatCost(micros: number | undefined): string {
  if (!micros) return "—";
  return `¥${(micros / 1_000_000).toFixed(6)}`;
}

const stats = computed(() => {
  const items = data.value?.items ?? [];
  return [
    {
      key: "runs",
      label: t("automation.metric.runs"),
      value: items.length,
      unit: t("overview.unit.items"),
      tone: "accent" as const,
    },
    {
      key: "waiting",
      label: t("automation.metric.waiting"),
      value: waiting.value,
      unit: t("overview.unit.pending"),
      tone: waiting.value ? ("amber" as const) : ("plain" as const),
    },
    {
      key: "failed",
      label: t("automation.metric.failed"),
      value: failed.value,
      unit: t("overview.unit.items"),
      tone: failed.value ? ("danger" as const) : ("plain" as const),
    },
    {
      key: "tokens",
      label: t("automation.usage.tokens"),
      value: formatTokens(usage.value?.totals.tokens),
      note: t("automation.stats.tokensNote"),
      tone: "info" as const,
    },
  ];
});

const runSegments = computed(() => {
  const items = data.value?.items ?? [];
  const count = (match: (run: AgentRun) => boolean) => items.filter(match).length;
  return [
    {
      key: "succeeded",
      label: t("automation.status.succeeded"),
      value: count((run) => run.status === "succeeded"),
      tone: "accent" as const,
    },
    {
      key: "waiting",
      label: t("automation.status.waiting"),
      value: count((run) => run.status === "waiting_approval"),
      tone: "amber" as const,
    },
    {
      key: "failed",
      label: t("automation.status.failed"),
      value: count((run) => run.status === "failed"),
      tone: "danger" as const,
    },
    {
      key: "other",
      label: t("automation.status.other"),
      value: count(
        (run) => !["succeeded", "waiting_approval", "failed"].includes(run.status),
      ),
      tone: "neutral" as const,
    },
  ];
});

const usageDays = computed(() => {
  const byDay = new Map((usage.value?.byDay ?? []).map((day) => [day.day, day]));
  const today = new Date();
  return Array.from({ length: 14 }, (_, index) => {
    const date = new Date(Date.UTC(today.getUTCFullYear(), today.getUTCMonth(), today.getUTCDate() - (13 - index)));
    const day = date.toISOString().slice(0, 10);
    const tokens = byDay.get(day)?.tokens ?? 0;
    return { key: day, label: day.slice(5), value: tokens, display: formatTokens(tokens) };
  });
});

const modelBars = computed(() =>
  (usage.value?.byModel ?? []).slice(0, 4).map((model) => ({
    key: model.model,
    label: model.model,
    value: model.tokens,
    display: formatTokens(model.tokens),
  })),
);

function goTab(tab: "runs" | "approvals" | "tools") {
  if (tab === "runs") {
    router.push("/automation");
    return;
  }
  router.push({ path: "/automation", query: { tab } });
}

function tone(status: AgentRun["status"]): "ready" | "planned" | "degraded" | "danger" | "neutral" {
  if (status === "succeeded") return "ready";
  if (status === "failed") return "danger";
  if (status === "waiting_approval") return "degraded";
  if (status === "running" || status === "cancelling") return "planned";
  return "neutral";
}

function statusKey(status: AgentRun["status"]): string {
  return `run.status.${status}`;
}

function openRun(run: AgentRun) {
  router.push(`/automation/runs/${run.id}`);
}
</script>

<template>
  <div class="automation-page">
    <PageHeader
      :eyebrow="t('automation.eyebrow')"
      :title="t('automation.title')"
      :description="t('automation.description')"
    >
      <template #actions>
        <AppButton variant="primary" @click="router.push('/automation/runs/new')">
          {{ t("automation.runs.new") }}
          <AppIcon name="arrow-right" :size="14" />
        </AppButton>
      </template>
    </PageHeader>

    <nav class="automation-tabs" role="tablist" :aria-label="t('automation.title')">
      <button
        v-for="tab in tabs"
        :key="tab.id"
        type="button"
        role="tab"
        class="automation-tab"
        :class="{ active: activeTab === tab.id }"
        :aria-selected="activeTab === tab.id"
        @click="goTab(tab.id)"
      >
        <span>{{ tab.label }}</span>
        <span v-if="tab.count" class="tab-count">{{ tab.count }}</span>
      </button>
    </nav>

    <template v-if="activeTab === 'runs'">
      <div v-if="loading" class="automation-loading" aria-busy="true">
        <div class="stats-skeleton">
          <SkeletonBlock v-for="index in 4" :key="index" width="100%" height="118px" />
        </div>
        <div class="panels-skeleton">
          <SkeletonBlock width="100%" height="320px" />
          <SkeletonBlock width="100%" height="320px" />
        </div>
      </div>

      <ErrorState
        v-else-if="error"
        :title="t('error.generic')"
        :message="error"
        :retry-label="t('common.retry')"
        @retry="reload"
      />

      <template v-else-if="data">
        <StatStrip :items="stats" :ariaLabel="t('automation.title')" />

        <div class="automation-grid">
          <SectionCard :title="t('automation.runs.title')" :subtitle="t('automation.runs.subtitle')">
            <div v-if="data.items.length" class="run-mix">
              <div class="run-mix-head">
                <span>{{ t("automation.status.title") }}</span>
                <small>{{ t("automation.status.note") }}</small>
              </div>
              <StackedBar :segments="runSegments" :ariaLabel="t('automation.status.title')" />
            </div>

            <div v-if="!data.items.length" class="run-empty">
              <p>{{ t("automation.runs.empty") }}</p>
              <AppButton variant="secondary" size="sm" @click="router.push('/automation/runs/new')">
                {{ t("automation.runs.new") }}
              </AppButton>
            </div>
            <div v-else class="run-list">
              <button v-for="run in data.items" :key="run.id" class="run-row" type="button" @click="openRun(run)">
                <span class="run-glyph" aria-hidden="true"><AppIcon name="agent" :size="19" /></span>
                <span class="run-main">
                  <strong>{{ run.title }}</strong>
                  <small>{{ formatDateTime(run.startedAt, locale) }} · {{ run.steps }} {{ t("overview.unit.items") }}</small>
                </span>
                <StatusPill :tone="tone(run.status)" :label="t(statusKey(run.status))" />
                <AppIcon name="chevron-right" :size="16" />
              </button>
            </div>
          </SectionCard>

          <div class="automation-side">
            <SectionCard :title="t('automation.usage.title')" :subtitle="t('automation.usage.subtitle')">
              <div v-if="usageLoading" class="usage-empty">{{ t("common.loading") }}</div>
              <div v-else-if="usageError" class="usage-empty">{{ usageError }}</div>
              <div v-else-if="usage" class="usage-content">
                <div class="usage-grid">
                  <div><span>{{ t("automation.usage.plans") }}</span><strong>{{ usage.totals.plans }}</strong></div>
                  <div><span>{{ t("automation.usage.runs") }}</span><strong>{{ usage.totals.runs }}</strong></div>
                  <div><span>{{ t("automation.usage.tokens") }}</span><strong>{{ formatTokens(usage.totals.tokens) }}</strong></div>
                  <div><span>{{ t("automation.usage.cost") }}</span><strong>{{ formatCost(usage.totals.costMicros) }}</strong></div>
                </div>
                <div v-if="usageDays.length" class="usage-chart">
                  <SparkBars
                    :items="usageDays"
                    :ariaLabel="t('automation.usage.tokensLabel')"
                    :start-label="t('automation.usage.range')"
                    :end-label="t('automation.usage.today')"
                  />
                </div>
                <div v-if="modelBars.length" class="usage-models">
                  <BarList :items="modelBars" :ariaLabel="t('automation.usage.tokensLabel')" />
                </div>
                <p v-if="usage.totals.unpricedPlans > 0" class="usage-note">{{ t("automation.usage.unpriced", { count: usage.totals.unpricedPlans }) }}</p>
                <div v-else-if="!usage.totals.plans" class="usage-empty">{{ t("automation.usage.empty") }}</div>
              </div>
            </SectionCard>
          </div>
        </div>
      </template>
    </template>

    <ToolsView v-else-if="activeTab === 'tools'" embedded />
    <ApprovalsView v-else embedded />
  </div>
</template>

<style scoped>
.automation-page {
  max-width: var(--content-max);
  margin: 0 auto;
}

.automation-tabs {
  display: flex;
  flex-wrap: wrap;
  gap: 24px;
  margin-bottom: 18px;
  padding: 0;
  border-bottom: 1px solid var(--line);
}

.automation-tab {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-height: 36px;
  padding: 0 0 9px;
  color: var(--muted);
  font-size: 12.5px;
}

.automation-tab:hover {
  color: var(--ink);
}

.automation-tab.active {
  color: var(--ink);
  font-weight: 700;
}

.automation-tab.active::after {
  position: absolute;
  right: 0;
  bottom: -1px;
  left: 0;
  height: 2px;
  background: var(--accent);
  content: "";
}

.tab-count {
  padding: 1px 6px;
  border-radius: 999px;
  background: var(--surface-strong);
  color: var(--muted-strong);
  font-size: 10px;
  font-weight: 600;
}

.automation-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.42fr) minmax(300px, 0.82fr);
  gap: 18px;
  margin-top: 18px;
  align-items: start;
}

.run-mix {
  margin-bottom: 18px;
  padding: 16px 18px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.run-mix-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  justify-content: space-between;
  gap: 4px 12px;
  margin-bottom: 12px;
}

.run-mix-head span {
  color: var(--ink-soft);
  font-size: 14px;
  font-weight: 600;
}

.run-mix-head small {
  color: var(--muted);
  font-size: 12.5px;
}

.run-list {
  display: grid;
  gap: 10px;
}

.run-row {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto auto;
  align-items: center;
  gap: 14px;
  width: 100%;
  padding: 15px 16px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: var(--ink);
  text-align: left;
  cursor: pointer;
  transition:
    border-color var(--fast) var(--ease),
    background var(--fast) var(--ease),
    box-shadow var(--fast) var(--ease);
}

.run-row:hover {
  border-color: color-mix(in srgb, var(--accent) 35%, var(--line));
  background: var(--surface-soft);
  box-shadow: var(--shadow-sm);
}

.run-glyph {
  display: grid;
  width: 42px;
  height: 42px;
  border-radius: 12px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  place-items: center;
}

.run-main {
  display: grid;
  gap: 3px;
  min-width: 0;
}

.run-main strong {
  overflow: hidden;
  font-size: 16px;
  font-weight: 600;
  line-height: 1.35;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.run-main small {
  color: var(--muted);
  font-size: 13px;
}

.run-row > :last-child {
  color: var(--muted);
}

.run-empty {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 20px 0;
  color: var(--muted-strong);
  font-size: 15px;
}

.run-empty p {
  margin: 0;
}

.automation-side {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.usage-content {
  display: grid;
  gap: 16px;
}

.usage-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.usage-grid > div {
  display: grid;
  gap: 3px;
  padding: 12px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.usage-grid span {
  color: var(--muted);
  font-size: 12.5px;
}

.usage-grid strong {
  font-family: var(--font-display);
  font-size: 24px;
  font-weight: 500;
  line-height: 1.2;
  overflow-wrap: anywhere;
}

.usage-chart {
  padding-top: 14px;
  border-top: 1px solid var(--line);
}

.usage-models {
  padding-top: 14px;
  border-top: 1px solid var(--line);
}

.usage-note {
  margin: 0;
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.5;
}

.usage-empty {
  padding: 12px 0;
  color: var(--muted-strong);
  font-size: 14px;
}

.automation-loading {
  display: grid;
  gap: 16px;
}

.stats-skeleton {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 12px;
}

.panels-skeleton {
  display: grid;
  grid-template-columns: 1.42fr 0.82fr;
  gap: 18px;
}

@media (max-width: 1040px) {
  .automation-grid,
  .panels-skeleton {
    grid-template-columns: 1fr;
  }

  .stats-skeleton {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 640px) {
  .automation-tabs {
    display: flex;
    width: 100%;
    gap: 20px;
  }

  .automation-tab {
    flex: 0 0 auto;
    padding: 0 0 9px;
  }

  .run-row {
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: 10px;
    padding: 13px 12px;
  }

  .run-row > :last-child {
    display: none;
  }

  .run-main strong {
    white-space: normal;
  }

  .run-empty {
    align-items: flex-start;
    flex-direction: column;
  }
}
</style>