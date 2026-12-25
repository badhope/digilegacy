<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import ErrorState from "@/shared/ui/ErrorState.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import SectionCard from "@/shared/ui/SectionCard.vue";
import SkeletonBlock from "@/shared/ui/SkeletonBlock.vue";
import { useI18n } from "@/platform/i18n";
import { platformClient } from "@/platform/client";
import { useResource } from "@/platform/useResource";
import type { AssetKind, HandoffStatus, OverviewActivity } from "@/platform/types";
import type { IconName } from "@/shared/icons/paths";
import { assetKindLabel } from "@/features/assets/model";
import { loadOverview } from "./api";

const router = useRouter();
const { t, locale } = useI18n();
const { data, loading, error, reload } = useResource(loadOverview);

const handoff = ref<HandoffStatus | null>(null);
const handoffLoading = ref(true);
const RING_RADIUS = 50;
const RING_CIRCUMFERENCE = 2 * Math.PI * RING_RADIUS;

const nextItems = computed(() => {
  if (!data.value) return [];
  const items: Array<{ key: string; path: string }> = [];
  if (data.value.approvalsPending > 0) {
    items.push({ key: "overview.next.approval", path: "/automation?tab=approvals" });
  }
  if (data.value.assetsTotal === 0) {
    items.push({ key: "overview.next.asset", path: "/assets" });
  }
  if (data.value.heirsTotal === 0) {
    items.push({ key: "overview.next.heir", path: "/planning" });
  }
  if (data.value.heirsMissingEmail > 0) {
    items.push({ key: "overview.next.heirEmail", path: "/planning" });
  }
  if (!data.value.triggerEnabled) {
    items.push({ key: "overview.next.trigger", path: "/planning" });
  }
  if (data.value.drillsTotal === 0) {
    items.push({ key: "overview.next.drill", path: "/deliverables#drill" });
  }
  if (data.value.triggerEnabled && items.length < 3) {
    items.push({ key: "overview.next.checkin", path: "/planning" });
  }
  return items.slice(0, 3);
});

const stages = computed(() => {
  const current = data.value;
  if (!current) return [];
  const emailWarn = current.heirsTotal > 0 && current.heirsMissingEmail > 0;
  return [
    {
      key: "profile",
      done: current.profileReady,
      label: t("overview.stage.profile"),
      hint: current.profileReady
        ? t("overview.stage.profileHintDone")
        : t("overview.stage.profileHintTodo"),
      path: "/planning",
      warn: false,
    },
    {
      key: "heirs",
      done: current.heirsTotal > 0,
      label: t("overview.stage.heirs"),
      hint:
        current.heirsTotal === 0
          ? t("overview.stage.heirsHintTodo")
          : emailWarn
            ? t("overview.stage.heirsHintWarn", {
                count: current.heirsTotal,
                missing: current.heirsMissingEmail,
              })
            : t("overview.stage.heirsHintDone", { count: current.heirsTotal }),
      path: "/planning",
      warn: emailWarn,
    },
    {
      key: "assets",
      done: current.assetsTotal > 0,
      label: t("overview.stage.assets"),
      hint:
        current.assetsTotal > 0
          ? t("overview.stage.assetsHintDone", { count: current.assetsTotal })
          : t("overview.stage.assetsHintTodo"),
      path: "/assets",
      warn: false,
    },
    {
      key: "trigger",
      done: current.triggerEnabled,
      label: t("overview.stage.trigger"),
      hint: current.triggerEnabled
        ? t("overview.stage.triggerHintDone")
        : t("overview.stage.triggerHintTodo"),
      path: "/planning",
      warn: false,
    },
  ];
});

const remainingStages = computed(() => stages.value.filter((stage) => !stage.done).length);

const ringOffset = computed(() => {
  const value = Math.min(100, Math.max(0, data.value?.completion ?? 0));
  return RING_CIRCUMFERENCE * (1 - value / 100);
});

const assetKinds = computed(() => {
  const rows = data.value?.assetKinds ?? [];
  const max = Math.max(1, ...rows.map((row) => row.count));
  return rows.map((row, index) => ({
    ...row,
    label: assetKindLabel(row.kind as AssetKind, locale.value),
    width: `${Math.max(8, Math.round((row.count / max) * 100))}%`,
    tone: `tone-${index % 4}`,
  }));
});

const handoffChecklist = computed(() => {
  const current = handoff.value;
  if (!current) return [];
  return [
    { key: "dms", ok: current.triggerEnabled, label: t("overview.handoff.item.dms") },
    { key: "email", ok: current.heirsWithEmail > 0, label: t("overview.handoff.item.email") },
    { key: "channel", ok: current.channelConfigured, label: t("overview.handoff.item.channel") },
    { key: "baseUrl", ok: current.publicBaseUrl.trim() !== "", label: t("overview.handoff.item.baseUrl") },
  ];
});

const handoffReady = computed(() => handoffChecklist.value.filter((item) => item.ok).length);

const activityItems = computed(() => {
  const groups: Array<{ key: string; label: string; kind: string; at: string; count: number }> = [];
  for (const item of data.value?.activity ?? []) {
    const label = activityText(item);
    const last = groups[groups.length - 1];
    if (last && last.label === label && last.kind === item.kind) {
      last.count += 1;
    } else {
      groups.push({ key: `${item.at}-${item.title}`, label, kind: item.kind, at: item.at, count: 1 });
    }
  }
  return groups.slice(0, 5);
});

const drillRate = computed(() => {
  const total = data.value?.drillsTotal ?? 0;
  if (!total) return 0;
  return Math.round(((data.value?.drillsPassed ?? 0) / total) * 100);
});

function formatTime(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.valueOf())) return value;
  return new Intl.DateTimeFormat(locale.value, {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}

function activityText(item: OverviewActivity): string {
  if (item.kind === "drill.record") {
    const result = /result=(\w+)/.exec(item.title)?.[1] ?? "";
    const blockers = /blockers=(\d+)/.exec(item.title)?.[1] ?? "0";
    if (result === "passed" || result === "partial" || result === "blocked") {
      return t(`overview.activity.drill.${result}`, { blockers });
    }
    return t("overview.activity.drill.partial", { blockers });
  }
  if (item.kind === "handoff.access") return t("overview.activity.handoffAccess");
  if (item.kind === "deliver.handoff.revoke") return t("overview.activity.handoffRevoke");
  if (item.kind === "deliver.export" || item.kind === "deliverable.html") {
    return t("overview.activity.export");
  }
  if (item.kind.startsWith("asset.") || item.kind.startsWith("assets.")) {
    return t("overview.activity.asset");
  }
  if (item.kind.startsWith("plan.") || item.kind.startsWith("trigger.")) {
    return t("overview.activity.trigger");
  }
  if (item.kind.startsWith("agent.")) return t("overview.activity.agent");
  return item.title;
}

function activityIcon(kind: string): IconName {
  if (kind.includes("drill")) return "check";
  if (kind.includes("handoff")) return "shield";
  if (kind.startsWith("asset")) return "assets";
  if (kind.includes("export") || kind.includes("deliverable")) return "deliverables";
  if (kind.startsWith("agent") || kind.includes("approval")) return "agent";
  if (kind.startsWith("plan") || kind.startsWith("trigger")) return "planning";
  return "clock";
}

async function loadHandoff() {
  handoffLoading.value = true;
  try {
    const envelope = await platformClient.handoffStatus();
    if (envelope.success && envelope.data) handoff.value = envelope.data;
  } catch {
    // The overview still works without the handoff readiness card.
  } finally {
    handoffLoading.value = false;
  }
}

onMounted(() => {
  void loadHandoff();
});
</script>

<template>
  <div class="overview">
    <PageHeader
      :eyebrow="t('overview.eyebrow')"
      :title="t('overview.title')"
      :description="t('overview.description')"
    >
      <template #actions>
        <AppButton variant="secondary" @click="router.push('/automation?tab=approvals')">
          {{ t("overview.action.review") }}
          <AppIcon name="arrow-right" :size="15" />
        </AppButton>
        <AppButton variant="primary" @click="router.push('/planning')">
          {{ t("overview.action.plan") }}
        </AppButton>
      </template>
    </PageHeader>

    <div v-if="loading" class="overview-loading" aria-busy="true">
      <div class="skeleton-hero">
        <SkeletonBlock width="140px" height="12px" />
        <SkeletonBlock width="340px" height="54px" />
        <SkeletonBlock width="540px" height="18px" />
      </div>
      <div class="visual-grid">
        <div v-for="index in 3" :key="index" class="panel-skeleton">
          <SkeletonBlock width="100%" height="190px" />
        </div>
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
      <section class="hero-card" aria-labelledby="hero-title">
        <div class="hero-ring">
          <div
            class="ring-wrap"
            role="img"
            :aria-label="`${t('overview.hero.score')} ${data.completion}%`"
          >
            <svg viewBox="0 0 120 120" aria-hidden="true">
              <circle class="ring-track" cx="60" cy="60" :r="RING_RADIUS" />
              <circle
                class="ring-value"
                cx="60"
                cy="60"
                :r="RING_RADIUS"
                :stroke-dasharray="RING_CIRCUMFERENCE"
                :stroke-dashoffset="ringOffset"
                transform="rotate(-90 60 60)"
              />
            </svg>
            <div class="ring-copy">
              <strong>{{ data.completion }}</strong>
              <small>%</small>
            </div>
          </div>
          <div class="hero-ring-copy">
            <span class="hero-label">{{ t("overview.hero.score") }}</span>
            <h2 id="hero-title">
              {{
                remainingStages === 0
                  ? t("overview.hero.allDone")
                  : t("overview.hero.stepsLeft", { count: remainingStages })
              }}
            </h2>
            <span class="hero-sub">
              {{
                remainingStages === 0
                  ? t("overview.hero.complete")
                  : t("overview.hero.remaining")
              }}
            </span>
            <span class="hero-workspace">{{ data.workspace }}</span>
          </div>
        </div>

        <ol class="stage-track">
          <li v-for="(stage, index) in stages" :key="stage.key" class="stage-item">
            <button
              type="button"
              class="stage-button"
              :class="{ 'is-done': stage.done, 'is-warn': stage.warn }"
              @click="router.push(stage.path)"
            >
              <span class="stage-node">
                <AppIcon v-if="stage.done && !stage.warn" name="check" :size="18" />
                <AppIcon v-else-if="stage.warn" name="alert" :size="17" />
                <span v-else>{{ index + 1 }}</span>
              </span>
              <span class="stage-copy">
                <strong>{{ stage.label }}</strong>
                <span>{{ stage.hint }}</span>
                <em>{{ stage.done ? t("overview.stage.done") : t("overview.stage.todo") }}</em>
              </span>
            </button>
          </li>
        </ol>
      </section>

      <section class="visual-grid">
        <article class="visual-card">
          <header class="visual-head">
            <div>
              <h2>{{ t("overview.assetsBreakdown.title") }}</h2>
              <p>{{ t("overview.assetsBreakdown.subtitle") }}</p>
            </div>
            <span class="visual-icon"><AppIcon name="assets" :size="18" /></span>
          </header>
          <template v-if="assetKinds.length">
            <p class="visual-big">{{ t("overview.assetsBreakdown.total", { count: data.assetsTotal }) }}</p>
            <ul class="bar-chart">
              <li v-for="row in assetKinds" :key="row.kind" class="bar-row">
                <span class="bar-label">{{ row.label }}</span>
                <span class="bar-track" aria-hidden="true">
                  <span class="bar-fill" :class="row.tone" :style="{ width: row.width }" />
                </span>
                <span class="bar-count">{{ row.count }}</span>
              </li>
            </ul>
          </template>
          <div v-else class="visual-empty">
            <p>{{ t("overview.assetsBreakdown.empty") }}</p>
            <button type="button" class="visual-link" @click="router.push('/assets')">
              {{ t("overview.assetsBreakdown.action") }}
              <AppIcon name="arrow-right" :size="14" />
            </button>
          </div>
        </article>

        <article class="visual-card">
          <header class="visual-head">
            <div>
              <h2>{{ t("overview.handoff.title") }}</h2>
              <p>{{ t("overview.handoff.subtitle") }}</p>
            </div>
            <span class="visual-icon"><AppIcon name="shield" :size="18" /></span>
          </header>
          <div v-if="handoffLoading" class="visual-empty">
            <p>{{ t("overview.handoff.loading") }}</p>
          </div>
          <div v-else-if="!handoff" class="visual-empty">
            <p>{{ t("overview.handoff.unavailable") }}</p>
            <button type="button" class="visual-link" @click="router.push('/deliverables#handoff')">
              {{ t("overview.handoff.open") }}
              <AppIcon name="arrow-right" :size="14" />
            </button>
          </div>
          <template v-else>
            <div class="meter-copy">
              <p class="visual-big">{{ t("overview.handoff.readyCount", { ready: handoffReady, total: 4 }) }}</p>
              <span v-if="handoff.released" class="meter-badge">{{ t("overview.handoff.released") }}</span>
            </div>
            <div
              class="segmented-meter"
              role="progressbar"
              :aria-valuenow="handoffReady"
              aria-valuemin="0"
              aria-valuemax="4"
              :aria-label="t('overview.handoff.title')"
            >
              <span v-for="item in handoffChecklist" :key="item.key" :class="{ 'is-on': item.ok }" />
            </div>
            <ul class="dot-list">
              <li v-for="item in handoffChecklist" :key="item.key" :class="{ 'is-on': item.ok }">
                <span class="dot-mark" aria-hidden="true">
                  <AppIcon v-if="item.ok" name="check" :size="12" />
                </span>
                {{ item.label }}
              </li>
            </ul>
            <button type="button" class="visual-link" @click="router.push('/deliverables#handoff')">
              {{ t("overview.handoff.open") }}
              <AppIcon name="arrow-right" :size="14" />
            </button>
          </template>
        </article>

        <article class="visual-card">
          <header class="visual-head">
            <div>
              <h2>{{ t("overview.drill.title") }}</h2>
              <p>{{ t("overview.drill.rate") }}</p>
            </div>
            <span class="visual-icon"><AppIcon name="check" :size="18" /></span>
          </header>
          <template v-if="data.drillsTotal > 0">
            <div class="meter-copy">
              <p class="visual-big">{{ drillRate }}%</p>
              <span class="meter-note">{{ t("overview.drill.runsPassed", { passed: data.drillsPassed, total: data.drillsTotal }) }}</span>
            </div>
            <div class="meter-track" aria-hidden="true">
              <span class="meter-fill" :style="{ width: `${Math.max(4, drillRate)}%` }" />
            </div>
            <p class="visual-foot">{{ t("overview.drill.last", { when: formatTime(data.lastDrillAt) }) }}</p>
            <button type="button" class="visual-link" @click="router.push('/deliverables#drill')">
              {{ t("overview.drill.open") }}
              <AppIcon name="arrow-right" :size="14" />
            </button>
          </template>
          <div v-else class="visual-empty">
            <p>{{ t("overview.drill.emptyShort") }}</p>
            <button type="button" class="visual-link" @click="router.push('/deliverables#drill')">
              {{ t("overview.drill.action") }}
              <AppIcon name="arrow-right" :size="14" />
            </button>
          </div>
        </article>
      </section>

      <section class="overview-grid">
        <SectionCard :title="t('overview.next.title')" :subtitle="t('overview.next.subtitle')">
          <div class="next-list">
            <button
              v-for="(item, index) in nextItems"
              :key="item.key"
              class="next-row"
              type="button"
              @click="router.push(item.path)"
            >
              <span class="next-index">{{ index + 1 }}</span>
              <span class="next-copy">
                <span class="next-title">{{ t(item.key) }}</span>
              </span>
              <AppIcon name="chevron-right" :size="18" />
            </button>
          </div>
        </SectionCard>

        <SectionCard :title="t('overview.activity.title')" :subtitle="t('overview.activity.subtitle')">
          <div v-if="activityItems.length" class="activity-list">
            <div v-for="group in activityItems" :key="group.key" class="activity-row">
              <span class="activity-icon" aria-hidden="true">
                <AppIcon :name="activityIcon(group.kind)" :size="15" />
              </span>
              <div class="activity-copy">
                <p>
                  {{ group.label }}
                  <em v-if="group.count > 1">×{{ group.count }}</em>
                </p>
                <span>{{ formatTime(group.at) }}</span>
              </div>
            </div>
          </div>
          <p v-else class="empty-copy">{{ t("overview.activity.empty") }}</p>
        </SectionCard>
      </section>
    </template>
  </div>
</template>

<style scoped>
.overview {
  max-width: var(--content-max);
  margin: 0 auto;
}

.overview-loading {
  display: grid;
  gap: 18px;
}

.skeleton-hero {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 18px 0 8px;
}

.panel-skeleton {
  padding: 22px;
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
}

.hero-card {
  display: grid;
  grid-template-columns: minmax(280px, 0.85fr) minmax(0, 1.65fr);
  align-items: center;
  gap: clamp(22px, 3vw, 40px);
  padding: clamp(22px, 3vw, 32px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background:
    radial-gradient(circle at 0% 0%, color-mix(in srgb, var(--accent) 12%, transparent) 0, transparent 46%),
    var(--surface);
  box-shadow: var(--shadow-sm);
}

.hero-ring {
  display: flex;
  align-items: center;
  gap: 20px;
  min-width: 0;
}

.ring-wrap {
  position: relative;
  flex-shrink: 0;
  width: 112px;
  height: 112px;
}

.ring-wrap svg {
  width: 100%;
  height: 100%;
}

.ring-track {
  fill: none;
  stroke: var(--surface-strong);
  stroke-width: 9;
}

.ring-value {
  fill: none;
  stroke: var(--accent);
  stroke-linecap: round;
  stroke-width: 9;
  transition: stroke-dashoffset 600ms var(--ease);
}

.ring-copy {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: baseline;
  justify-content: center;
  gap: 2px;
  padding-top: 34px;
}

.ring-copy strong {
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 38px;
  font-weight: 500;
  line-height: 1;
}

.ring-copy small {
  color: var(--muted);
  font-family: var(--font-mono);
  font-size: 12px;
}

.hero-ring-copy {
  display: flex;
  flex-direction: column;
  gap: 7px;
  min-width: 0;
}

.hero-label {
  color: var(--muted-strong);
  font-size: 13px;
  font-weight: 600;
  letter-spacing: 0.04em;
}

.hero-ring-copy h2 {
  font-size: clamp(22px, 2.1vw, 28px);
  line-height: 1.25;
}

.hero-sub {
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1.5;
}

.hero-workspace {
  color: var(--muted);
  font-size: 13px;
}

.stage-track {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 12px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.stage-item {
  position: relative;
  min-width: 0;
}

.stage-item + .stage-item::before {
  position: absolute;
  top: 21px;
  left: -12px;
  width: 12px;
  height: 2px;
  background: var(--line);
  content: "";
}

.stage-button {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 12px;
  width: 100%;
  height: 100%;
  padding: 16px 14px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
  text-align: left;
  transition:
    border-color var(--fast) var(--ease),
    background var(--fast) var(--ease);
}

.stage-button:hover {
  border-color: var(--accent);
  background: var(--surface);
}

.stage-node {
  display: grid;
  flex-shrink: 0;
  width: 44px;
  height: 44px;
  border: 1px solid var(--line-strong);
  border-radius: 50%;
  background: var(--surface);
  color: var(--muted-strong);
  font-family: var(--font-mono);
  font-size: 15px;
  font-weight: 600;
  place-items: center;
}

.stage-button.is-done .stage-node {
  border-color: var(--accent);
  background: var(--accent);
  color: var(--accent-ink);
}

.stage-button.is-warn .stage-node {
  border-color: var(--amber);
  background: var(--amber-soft);
  color: var(--amber);
}

.stage-copy {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.stage-copy strong {
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 500;
}

.stage-copy span {
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.5;
}

.stage-copy em {
  margin-top: 2px;
  color: var(--accent-strong);
  font-size: 12px;
  font-style: normal;
  font-weight: 600;
}

.stage-button.is-warn .stage-copy em {
  color: var(--amber);
}

.stage-button:not(.is-done) .stage-copy em {
  color: var(--clay);
}

.visual-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 16px;
  margin-top: 16px;
}

.visual-card {
  display: flex;
  flex-direction: column;
  min-width: 0;
  padding: 22px;
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.visual-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.visual-head h2 {
  font-size: 21px;
}

.visual-head p {
  margin: 5px 0 0;
  color: var(--muted);
  font-size: 13px;
}

.visual-icon {
  display: grid;
  flex-shrink: 0;
  width: 38px;
  height: 38px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-strong);
  place-items: center;
}

.visual-big {
  margin: 18px 0 0;
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 26px;
  line-height: 1.2;
}

.meter-copy {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
}

.meter-note,
.visual-foot {
  color: var(--muted);
  font-size: 13px;
}

.visual-foot {
  margin: 10px 0 0;
}

.meter-badge {
  padding: 3px 9px;
  border-radius: 999px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-size: 12px;
  font-weight: 600;
}

.bar-chart {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin: 16px 0 0;
  padding: 0;
  list-style: none;
}

.bar-row {
  display: grid;
  grid-template-columns: minmax(78px, 7.5em) minmax(0, 1fr) 24px;
  align-items: center;
  gap: 10px;
}

.bar-label {
  overflow: hidden;
  color: var(--ink-soft);
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.bar-track {
  height: 12px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--surface-soft);
}

.bar-fill {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: var(--accent);
}

.bar-fill.tone-1 { background: var(--clay); }
.bar-fill.tone-2 { background: var(--amber); }
.bar-fill.tone-3 { background: var(--info); }

.bar-count {
  color: var(--ink-soft);
  font-family: var(--font-mono);
  font-size: 13px;
  text-align: right;
}

.segmented-meter {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 6px;
  margin-top: 16px;
}

.segmented-meter span {
  height: 10px;
  border-radius: 999px;
  background: var(--surface-strong);
}

.segmented-meter span.is-on {
  background: var(--accent);
}

.dot-list {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 9px 12px;
  margin: 16px 0 0;
  padding: 0;
  list-style: none;
}

.dot-list li {
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.4;
}

.dot-mark {
  display: grid;
  flex-shrink: 0;
  width: 18px;
  height: 18px;
  border: 1px solid var(--line-strong);
  border-radius: 50%;
  color: var(--accent-ink);
  place-items: center;
}

.dot-list li.is-on .dot-mark {
  border-color: var(--accent);
  background: var(--accent);
}

.dot-list li.is-on {
  color: var(--ink-soft);
}

.meter-track {
  height: 12px;
  margin-top: 16px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--surface-soft);
}

.meter-fill {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: linear-gradient(90deg, var(--accent), var(--clay));
}

.visual-empty {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
  gap: 12px;
  margin-top: 14px;
}

.visual-empty p {
  margin: 0;
  color: var(--muted-strong);
  font-size: 14px;
  line-height: 1.6;
}

.visual-link {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin-top: 14px;
  padding: 0;
  color: var(--accent-strong);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}

.visual-link:hover {
  text-decoration: underline;
}

.overview-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.25fr) minmax(300px, 0.95fr);
  gap: 16px;
  margin-top: 16px;
}

.next-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.next-row {
  display: flex;
  align-items: center;
  gap: 14px;
  width: 100%;
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
  text-align: left;
  transition:
    border-color var(--fast) var(--ease),
    background var(--fast) var(--ease);
}

.next-row:hover {
  border-color: var(--accent);
  background: var(--surface);
  color: var(--accent-strong);
}

.next-index {
  display: grid;
  flex-shrink: 0;
  width: 30px;
  height: 30px;
  border-radius: 50%;
  background: var(--surface);
  color: var(--muted-strong);
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 600;
  place-items: center;
}

.next-copy {
  display: flex;
  flex: 1;
  min-width: 0;
}

.next-title {
  color: var(--ink);
  font-size: 15px;
  line-height: 1.5;
}

.next-row > :last-child {
  flex-shrink: 0;
  color: var(--muted);
}

.activity-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.activity-row {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  padding: 10px 0;
  border-top: 1px solid var(--line);
}

.activity-row:first-child {
  border-top: 0;
  padding-top: 0;
}

.activity-icon {
  display: grid;
  flex-shrink: 0;
  width: 30px;
  height: 30px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-strong);
  place-items: center;
}

.activity-copy {
  min-width: 0;
}

.activity-row p {
  margin: 0;
  color: var(--ink);
  font-size: 14px;
  line-height: 1.45;
}

.activity-row em {
  margin-left: 4px;
  color: var(--accent-strong);
  font-family: var(--font-mono);
  font-size: 12px;
  font-style: normal;
  font-weight: 600;
}

.activity-row span:not(.activity-icon) {
  color: var(--muted);
  font-size: 12px;
}

.empty-copy {
  margin: 0;
  color: var(--muted);
  font-size: 14px;
}

@media (max-width: 1180px) {
  .hero-card {
    grid-template-columns: 1fr;
  }

  .stage-track {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .stage-item:nth-child(3)::before {
    display: none;
  }

  .visual-grid {
    grid-template-columns: 1fr 1fr;
  }

  .visual-card:last-child {
    grid-column: 1 / -1;
  }

  .overview-grid {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 760px) {
  .hero-ring {
    align-items: center;
  }

  .ring-wrap {
    width: 92px;
    height: 92px;
  }

  .ring-copy {
    padding-top: 28px;
  }

  .ring-copy strong {
    font-size: 30px;
  }

  .stage-track {
    grid-template-columns: 1fr;
  }

  .stage-item + .stage-item::before {
    display: none;
  }

  .stage-button {
    flex-direction: row;
    align-items: center;
  }

  .visual-grid {
    grid-template-columns: 1fr;
  }

  .visual-card:last-child {
    grid-column: auto;
  }
}
</style>
