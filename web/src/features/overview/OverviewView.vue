<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import ErrorState from "@/shared/ui/ErrorState.vue";
import SkeletonBlock from "@/shared/ui/SkeletonBlock.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import { platformClient } from "@/platform/client";
import { useResource } from "@/platform/useResource";
import type { Approval, AssetKind, DemoStatus, DemoTriggerResult, HandoffCheckup, HandoffStatus, OverviewActivity } from "@/platform/types";
import type { IconName } from "@/shared/icons/paths";
import { assetKindLabel } from "@/features/assets/model";
import { loadOverview } from "./api";
import HandoffScene from "./handoffScene/HandoffScene.vue";
import { artTilt } from "@/shared/ui/artTilt";

const vArtTilt = artTilt;

const router = useRouter();
const { t, locale, isEnglish } = useI18n();
const { data, loading, error, reload } = useResource(loadOverview);

const handoff = ref<HandoffStatus | null>(null);
const handoffLoading = ref(true);
const demo = ref<DemoStatus | null>(null);
const demoBusy = ref<"" | "load" | "reset" | "trigger">("");
const demoError = ref("");
const triggerResult = ref<DemoTriggerResult | null>(null);
const copied = ref(false);
const checkup = ref<HandoffCheckup | null>(null);
const checkupLoading = ref(true);
const checkupError = ref("");
const fixBusy = ref(false);
const fixError = ref("");
const fixNotice = ref("");
const fixDone = ref(false);
const findingsExpanded = ref(false);
const visibleFindings = computed(() => {
  const list = checkup.value?.findings ?? [];
  return findingsExpanded.value ? list : list.slice(0, 2);
});
const pendingLabel = ref("");
const activeRunId = ref("");
const activeApproval = ref<Approval | null>(null);
const approveBusy = ref(false);
const hasWriteToken = ref(platformClient.getWriteToken().trim() !== "");
const gradeLabel = computed(() => {
  const score = checkup.value?.score ?? 0;
  if (score >= 85) return t("overview.checkup.grade.ready");
  if (score >= 60) return t("overview.checkup.grade.steady");
  return t("overview.checkup.grade.needsWork");
});

const checkupSummary = computed(() => {
  const value = checkup.value;
  if (!value) return "";
  const params = {
    ready: value.assetsReady,
    total: value.assetsScanned,
    count: value.findings.length,
    fixable: value.findings.filter((finding) => finding.autoFixable).length,
  };
  return params.fixable > 0
    ? t("overview.checkup.summary", params)
    : t("overview.checkup.summaryNoFix", params);
});

// Brand-new workspace: lead with a calm three-step start instead of an empty
// dashboard, a low score and editor-only controls. Sample mode always shows the
// full console so the walkthrough stay intact.
const isFirstRun = computed(() => {
  const value = data.value;
  if (!value) return false;
  if (demo.value?.demoMode) return false;
  return value.assetsTotal === 0 && value.heirsTotal === 0 && !value.profileReady;
});

const demoSteps = computed(() => {
  const active = demo.value;
  if (!active) return [];
  return [
    { key: "seed", label: t("overview.demo.step.seed"), done: active.demoMode },
    {
      key: "checkup",
      label: t("overview.demo.step.checkup"),
      done: active.demoMode && (fixDone.value || (!!checkup.value && checkup.value.fixSteps.length === 0)),
    },
    { key: "trigger", label: t("overview.demo.step.trigger"), done: active.triggered },
    { key: "family", label: t("overview.demo.step.family"), done: active.triggered && active.familyPath !== "" },
  ];
});

function severityLabel(severity: string): string {
  if (severity === "critical") return t("overview.checkup.severity.critical");
  if (severity === "warning") return t("overview.checkup.severity.warning");
  return t("overview.checkup.severity.info");
}

function severityIcon(severity: string): IconName {
  if (severity === "critical") return "alert";
  if (severity === "warning") return "shield";
  return "info";
}

function severityCount(severity: string): number {
  return checkup.value?.findings.filter((finding) => finding.severity === severity).length ?? 0;
}

function severityWidth(severity: string): string {
  const total = checkup.value?.findings.length ?? 0;
  const count = severityCount(severity);
  if (!total || !count) return "0%";
  return `${Math.max(8, Math.round((count / total) * 100))}%`;
}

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

const primaryNext = computed(() => nextItems.value.find((item) => item.key !== "overview.next.approval") ?? null);
const primaryNextPath = computed(() => primaryNext.value?.path ?? "/planning");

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

const stagesDone = computed(() => stages.value.filter((stage) => stage.done).length);
const gradeTone = computed<"ready" | "warn" | "danger">(() => {
  const score = checkup.value?.score ?? 0;
  if (score >= 85) return "ready";
  if (score >= 60) return "warn";
  return "danger";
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

async function loadCheckup() {
  checkupLoading.value = true;
  checkupError.value = "";
  try {
    const envelope = await platformClient.handoffCheckup();
    if (envelope.success && envelope.data) {
      checkup.value = envelope.data;
      if (!envelope.data.fixSteps.length) activeApproval.value = null;
    } else {
      checkupError.value = envelope.message || envelope.code;
    }
  } catch {
    checkupError.value = t("error.generic");
  } finally {
    checkupLoading.value = false;
  }
}

async function loadDemo() {
  try {
    const envelope = await platformClient.getDemo();
    if (envelope.success && envelope.data) demo.value = envelope.data;
  } catch {
    // Demo entry is optional; the normal overview stays usable without it.
  }
}

async function loadPendingApproval(runId: string) {
  try {
    const envelope = await platformClient.listApprovals({ status: "pending", limit: 50 });
    if (envelope.success && envelope.data) {
      activeApproval.value = envelope.data.items.find((item) => item.runId === runId && item.status === "pending") ?? null;
    }
  } catch {
    activeApproval.value = null;
  }
}

function demoFailure(envelope: { code: string; message?: string }): string {
  if (envelope.code === "AUTH_REQUIRED") return t("overview.demo.authRequired");
  return t("overview.demo.error", { message: envelope.message || envelope.code });
}

async function loadSample() {
  if (demoBusy.value) return;
  demoBusy.value = "load";
  demoError.value = "";
  const envelope = await platformClient.loadDemo();
  if (envelope.success && envelope.data) {
    demo.value = envelope.data;
    triggerResult.value = null;
    fixNotice.value = "";
    fixDone.value = false;
    activeApproval.value = null;
    pendingLabel.value = "";
    activeRunId.value = "";
    await Promise.all([loadCheckup(), loadHandoff(), reload()]);
  } else {
    demoError.value = demoFailure(envelope);
  }
  demoBusy.value = "";
}

async function resetSample() {
  if (demoBusy.value) return;
  demoBusy.value = "reset";
  demoError.value = "";
  const envelope = await platformClient.resetDemo();
  if (envelope.success && envelope.data) {
    demo.value = envelope.data;
    triggerResult.value = null;
    fixNotice.value = "";
    fixDone.value = false;
    activeApproval.value = null;
    pendingLabel.value = "";
    activeRunId.value = "";
    await Promise.all([loadCheckup(), loadHandoff(), reload()]);
  } else {
    demoError.value = demoFailure(envelope);
  }
  demoBusy.value = "";
}

async function triggerSample() {
  if (demoBusy.value) return;
  demoBusy.value = "trigger";
  demoError.value = "";
  const envelope = await platformClient.triggerDemo();
  if (envelope.success && envelope.data) {
    triggerResult.value = envelope.data;
    await Promise.all([loadDemo(), loadHandoff(), reload()]);
    if (demo.value && envelope.data.triggered) {
      demo.value = { ...demo.value, triggered: true, familyPath: envelope.data.familyPath };
    }
  } else {
    demoError.value = demoFailure(envelope);
  }
  demoBusy.value = "";
}

async function copyFamilyLink() {
  const path = demo.value?.familyPath ?? "";
  if (!path) return;
  const absolute = `${window.location.origin}${path}`;
  try {
    await navigator.clipboard.writeText(absolute);
    copied.value = true;
    window.setTimeout(() => {
      copied.value = false;
    }, 1800);
  } catch {
    copied.value = false;
  }
}

async function startFix() {
  const steps = checkup.value?.fixSteps ?? [];
  if (!steps.length || fixBusy.value) return;
  fixBusy.value = true;
  fixError.value = "";
  fixNotice.value = "";
  fixDone.value = false;
  activeApproval.value = null;
  pendingLabel.value = steps[0]?.label ?? "";
  try {
    const envelope = await platformClient.startRun(
      t("overview.checkup.agentTask"),
      steps.map((step) => ({ tool: step.tool, args: step.args })),
      20,
      Math.max(1, steps.length),
    );
    if (!envelope.success || !envelope.data) {
      fixError.value = t("overview.checkup.agentError", { message: envelope.message || envelope.code });
      return;
    }
    const run = envelope.data;
    activeRunId.value = run.id;
    if (run.status === "waiting_approval") {
      await loadPendingApproval(run.id);
      if (!activeApproval.value) {
        fixError.value = t("overview.checkup.agentError", { message: t("overview.checkup.approvalMissing") });
      }
    } else if (run.status === "succeeded") {
      fixDone.value = true;
      fixNotice.value = t("overview.checkup.fixedNotice");
      await Promise.all([loadCheckup(), reload()]);
    } else {
      fixError.value = t("overview.checkup.agentError", { message: run.finalText || run.status });
    }
  } catch {
    fixError.value = t("overview.checkup.agentError", { message: t("error.generic") });
  } finally {
    fixBusy.value = false;
  }
}

async function waitForFixRun(runId: string): Promise<string> {
  if (!runId || runId.startsWith("run_fix")) return "succeeded";
  for (let attempt = 0; attempt < 24; attempt += 1) {
    const envelope = await platformClient.getRun(runId);
    if (envelope.success && envelope.data) {
      const status = envelope.data.status;
      if (status === "succeeded" || status === "failed" || status === "rejected" || status === "cancelled") {
        return status;
      }
    }
    await new Promise((resolve) => window.setTimeout(resolve, 150));
  }
  return "";
}

async function decideFix(decision: "approve" | "reject") {
  const approval = activeApproval.value;
  if (!approval || approveBusy.value) return;
  approveBusy.value = true;
  fixError.value = "";
  try {
    const envelope = await platformClient.decideApproval(approval.id, decision, t("overview.checkup.decisionReason"));
    if (!envelope.success) {
      fixError.value = t("overview.checkup.agentError", { message: envelope.message || envelope.code });
      return;
    }
    activeApproval.value = null;
    if (decision === "approve") {
      const outcome = await waitForFixRun(activeRunId.value);
      if (outcome === "failed" || outcome === "cancelled" || outcome === "rejected") {
        fixError.value = t("overview.checkup.agentError", { message: outcome });
      } else {
        fixDone.value = true;
        fixNotice.value = t("overview.checkup.fixedNotice");
      }
    } else {
      fixNotice.value = t("overview.checkup.rejectedNotice");
    }
    await Promise.all([loadCheckup(), reload()]);
  } catch {
    fixError.value = t("overview.checkup.agentError", { message: t("error.generic") });
  } finally {
    approveBusy.value = false;
  }
}

function scrollToFindings() {
  document.getElementById("checkup")?.scrollIntoView({ behavior: "smooth", block: "start" });
}

onMounted(() => {
  void loadHandoff();
  void loadCheckup();
  void loadDemo();
});
</script>

<template>
  <div class="overview">
    <span class="sr-only">{{ t("overview.eyebrow") }}</span>

    <section v-if="demo && demo.demoMode" class="demo-panel" aria-labelledby="demo-title">
      <div class="demo-head">
        <div>
          <span class="demo-kicker">{{ t("overview.demo.eyebrow") }}</span>
          <h2 id="demo-title">{{ t("overview.demo.title") }}</h2>
          <p>{{ t("overview.demo.desc") }}</p>
        </div>
        <div class="demo-actions">
          <AppButton variant="ghost" :disabled="demoBusy !== ''" @click="resetSample">
            {{ demoBusy === "reset" ? t("overview.demo.working") : t("overview.demo.reset") }}
          </AppButton>
          <AppButton v-if="!demo.triggered" variant="primary" :disabled="demoBusy !== ''" @click="triggerSample">
            {{ demoBusy === "trigger" ? t("overview.demo.triggering") : t("overview.demo.trigger") }}
          </AppButton>
          <a v-else class="demo-open" :href="demo.familyPath" target="_blank" rel="noopener">
            {{ t("overview.demo.openFamily") }}
            <AppIcon name="external" :size="15" />
          </a>
        </div>
      </div>
      <ol class="demo-steps">
        <li v-for="(step, index) in demoSteps" :key="step.key" :class="{ 'is-done': step.done }">
          <span class="demo-step-node">
            <AppIcon v-if="step.done" name="check" :size="13" />
            <template v-else>{{ index + 1 }}</template>
          </span>
          {{ step.label }}
        </li>
      </ol>
      <div v-if="triggerResult && !triggerResult.triggered" class="demo-result demo-result-wait" role="status">
        <div>
          <strong>{{ t("overview.demo.awaitingTitle") }}</strong>
          <p>{{ t("overview.demo.awaitingDesc") }}</p>
        </div>
        <RouterLink class="visual-link" to="/deliverables">{{ t("nav.deliverables") }} →</RouterLink>
      </div>
      <div v-if="demo.triggered" class="demo-result">
        <div>
          <strong>{{ t("overview.demo.triggeredTitle") }}</strong>
          <p v-if="triggerResult">
            {{
              t("overview.demo.triggeredMeta", {
                notifications: triggerResult.notifications,
                events: triggerResult.events,
              })
            }}
          </p>
          <p v-else>{{ t("overview.demo.triggeredMetaSimple") }}</p>
          <code>{{ demo.familyPath }}</code>
        </div>
        <button type="button" class="visual-link copy-link" @click="copyFamilyLink">
          {{ copied ? t("overview.demo.copied") : t("overview.demo.copy") }}
        </button>
      </div>
      <p v-else class="demo-hint">{{ t("overview.demo.triggerHint") }}</p>
      <p v-if="demoError" class="inline-error" role="alert">{{ demoError }}</p>
    </section>

    <div v-if="loading" class="overview-loading" aria-busy="true">
      <div class="skeleton-hero">
        <SkeletonBlock width="140px" height="12px" />
        <SkeletonBlock width="340px" height="54px" />
        <SkeletonBlock width="540px" height="18px" />
      </div>
      <div class="loading-grid">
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
      <section v-if="isFirstRun" class="firstrun" aria-labelledby="firstrun-title">
        <div class="firstrun-main">
          <div class="firstrun-copy">
            <div class="firstrun-eyebrow">
              <i class="dot" aria-hidden="true" />
              <span>{{ t("overview.firstrun.eyebrow") }}</span>
            </div>
            <h1 id="firstrun-title">
              <span>{{ t("overview.hero.titleLine1") }}</span><br />
              <span>{{ t("overview.hero.titleBefore") }}<em>{{ t("overview.hero.titleEm") }}</em>{{ t("overview.hero.titleAfter") }}</span>
            </h1>
            <p class="firstrun-lead">{{ t("overview.firstrun.lead") }}</p>
            <div class="firstrun-actions">
              <AppButton variant="primary" @click="router.push('/assets?new=1')">
                {{ t("overview.demo.startOwn") }}
                <AppIcon name="arrow-right" :size="15" />
              </AppButton>
              <AppButton variant="ghost" @click="router.push('/quick-check')">
                {{ t("overview.demo.quickCheck") }}
                <AppIcon name="arrow-right" :size="14" />
              </AppButton>
            </div>
            <ul class="firstrun-trust">
              <li><AppIcon name="check" :size="14" />{{ t("overview.firstrun.trust.local") }}</li>
              <li><AppIcon name="check" :size="14" />{{ t("overview.firstrun.trust.nopass") }}</li>
              <li><AppIcon name="check" :size="14" />{{ t("overview.firstrun.trust.export") }}</li>
            </ul>
          </div>

          <aside class="firstrun-steps" aria-labelledby="firstrun-steps-title">
            <h2 id="firstrun-steps-title">{{ t("overview.firstrun.stepsTitle") }}</h2>
            <ol class="firstrun-step-list">
              <li>
                <span class="firstrun-step-num" aria-hidden="true">1</span>
                <div>
                  <strong>{{ t("overview.firstrun.step1Title") }}</strong>
                  <p>{{ t("overview.firstrun.step1Note") }}</p>
                </div>
              </li>
              <li>
                <span class="firstrun-step-num" aria-hidden="true">2</span>
                <div>
                  <strong>{{ t("overview.firstrun.step2Title") }}</strong>
                  <p>{{ t("overview.firstrun.step2Note") }}</p>
                </div>
              </li>
              <li>
                <span class="firstrun-step-num" aria-hidden="true">3</span>
                <div>
                  <strong>{{ t("overview.firstrun.step3Title") }}</strong>
                  <p>{{ t("overview.firstrun.step3Note") }}</p>
                </div>
              </li>
            </ol>
            <p class="firstrun-more">{{ t("overview.firstrun.more") }}</p>
          </aside>
        </div>

        <section class="firstrun-sample" aria-labelledby="firstrun-sample-title">
          <div class="firstrun-sample-copy">
            <strong id="firstrun-sample-title">{{ t("overview.firstrun.sampleTitle") }}</strong>
            <p>{{ t("overview.firstrun.sampleNote") }}</p>
            <p v-if="!hasWriteToken" class="demo-auth-hint">{{ t("overview.demo.authMissing") }}</p>
            <p v-if="demoError" class="inline-error" role="alert">{{ demoError }}</p>
          </div>
          <div class="firstrun-sample-actions">
            <AppButton variant="secondary" :disabled="demoBusy !== ''" @click="loadSample">
              {{ demoBusy === "load" ? t("overview.demo.loading") : t("overview.demo.load") }}
            </AppButton>
            <button type="button" class="firstrun-link" @click="router.push('/first-day')">
              {{ t("overview.demo.firstDayLink") }}
            </button>
          </div>
        </section>
      </section>

      <template v-else>
      <section class="hero">
        <div class="hero-copy">
          <div class="hero-eyebrow">
            <span class="dot" aria-hidden="true" />
            <span>{{ t("overview.hero.eyebrow", { workspace: data.workspace }) }}</span>
          </div>
          <h1>
            <span>{{ t("overview.hero.titleLine1") }}</span><br />
            <span>{{ t("overview.hero.titleBefore") }}<em>{{ t("overview.hero.titleEm") }}</em>{{ t("overview.hero.titleAfter") }}</span>
          </h1>
          <p class="hero-desc">{{ t("overview.hero.desc", { assets: data.assetsTotal, heirs: data.heirsTotal }) }}</p>
          <div class="hero-actions">
            <AppButton variant="primary" @click="router.push(primaryNextPath)">
              {{ t("overview.action.plan") }}
              <AppIcon name="arrow-right" :size="15" />
            </AppButton>
            <AppButton v-if="data.approvalsPending > 0" variant="ghost" @click="router.push('/automation?tab=approvals')">
              {{ t("overview.action.review") }}
            </AppButton>
          </div>
          <div class="hero-meta">
            <span>{{ t("overview.hero.meta.assets", { count: data.assetsTotal }) }}</span>
            <i aria-hidden="true" />
            <span>{{ t("overview.hero.meta.heirs", { count: data.heirsTotal }) }}</span>
            <i aria-hidden="true" />
            <span>{{ t("overview.hero.meta.ready", { done: stagesDone }) }}</span>
          </div>
        </div>

        <HandoffScene class="hero-art" :ariaLabel="t('overview.scene.label', { assets: data.assetsTotal, heirs: data.heirsTotal })" :hint="t('overview.scene.hint')" />

        <aside class="status-card" aria-labelledby="checkup-title">
          <div class="status-head">
            <span class="checkup-label">{{ t("overview.checkup.scoreLabel") }}</span>
            <StatusPill v-if="checkup && !checkupLoading" :tone="gradeTone" :label="gradeLabel" />
          </div>

          <div v-if="checkupLoading" class="status-loading">
            <SkeletonBlock width="150px" height="62px" />
            <SkeletonBlock width="100%" height="14px" />
            <SkeletonBlock width="84%" height="14px" />
          </div>
          <div v-else-if="checkup" class="status-body">
            <div class="status-score">
              <div class="ring-copy" role="img" :aria-label="`${t('overview.checkup.scoreLabel')} ${checkup.score}`">
                <strong>{{ checkup.score }}</strong>
                <small>/ 100</small>
              </div>
              <span id="checkup-title" class="sr-only">{{ gradeLabel }}</span>
            </div>
            <p class="status-summary">{{ checkupSummary }}</p>
            <div class="score-bar" aria-hidden="true">
              <span v-for="index in 4" :key="index" :class="{ on: index <= stagesDone }" />
            </div>
            <div class="status-foot">
              <div class="checkup-stats">
                <span>{{ t("overview.checkup.statAssets", { ready: checkup.assetsReady, total: checkup.assetsScanned }) }}</span>
                <span>{{ t("overview.checkup.statHeirs", { ready: checkup.heirsReady, total: checkup.heirsTotal }) }}</span>
              </div>
              <span class="ready-count">{{ t("overview.hero.meta.ready", { done: stagesDone }) }}</span>
            </div>
          </div>
          <div v-else class="checkup-unavailable">
            <p>{{ checkupError || t("overview.checkup.unavailable") }}</p>
            <AppButton variant="secondary" size="sm" @click="loadCheckup">{{ t("overview.checkup.retry") }}</AppButton>
          </div>
        </aside>
      </section>

      <section class="stage-panel" aria-labelledby="stage-title">
        <div class="stage-panel-head">
          <div class="stage-heading">
            <h2 id="stage-title">{{ t("overview.ready.title") }}</h2>
            <span>{{ t("overview.stagePanel.eyebrow") }}</span>
          </div>
          <p>{{ t("overview.ready.note") }}</p>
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
                <AppIcon v-if="stage.done && !stage.warn" name="check" :size="15" />
                <AppIcon v-else-if="stage.warn" name="alert" :size="14" />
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

      <div class="lower">
        <section class="next-panel" aria-labelledby="next-title">
          <div class="next-panel-head">
            <div>
              <h2 id="next-title">{{ t("overview.next.title") }}</h2>
              <p>{{ t("overview.next.subtitle") }}</p>
            </div>
            <span class="mono">{{ String(nextItems.length).padStart(2, "0") }}</span>
          </div>
          <div v-if="nextItems.length" class="next-list">
            <button
              v-for="(item, index) in nextItems"
              :key="item.key"
              class="next-row"
              type="button"
              @click="router.push(item.path)"
            >
              <span class="next-index">{{ String(index + 1).padStart(2, "0") }}</span>
              <span class="next-copy">
                <span class="next-title">{{ t(item.key) }}</span>
              </span>
              <span class="next-arrow" aria-hidden="true"><AppIcon name="arrow-right" :size="15" /></span>
            </button>
          </div>
          <p v-else class="empty-copy">{{ t("overview.checkup.allClear") }}</p>
          <div class="next-panel-foot">
            <button type="button" class="visual-link" @click="scrollToFindings">
              {{ t("overview.next.foot") }} ↓
            </button>
          </div>
        </section>

        <aside class="side">
          <section class="side-panel quick-panel" aria-labelledby="quick-title">
            <div class="side-head">
              <h2 id="quick-title">{{ t("overview.quick.title") }}</h2>
              <span>{{ t("overview.quick.eyebrow") }}</span>
            </div>
            <button type="button" class="quick-row" @click="router.push('/assets')">
              <span class="quick-icon" aria-hidden="true"><AppIcon name="assets" :size="16" /></span>
              <span class="quick-copy">
                <span class="quick-title">{{ t("overview.quick.assets") }}</span>
                <span class="quick-note">{{ t("overview.quick.assetsNote", { count: data.assetsTotal }) }}</span>
              </span>
              <AppIcon name="arrow-right" :size="14" />
            </button>
            <button type="button" class="quick-row" @click="router.push('/deliverables#handoff')">
              <span class="quick-icon" aria-hidden="true"><AppIcon name="shield" :size="16" /></span>
              <span class="quick-copy">
                <span class="quick-title">{{ t("overview.quick.family") }}</span>
                <span class="quick-note">{{ t("overview.quick.familyNote") }}</span>
              </span>
              <AppIcon name="external" :size="14" />
            </button>
            <button type="button" class="quick-row" @click="router.push('/deliverables#handoff')">
              <span class="quick-icon" aria-hidden="true"><AppIcon name="file" :size="16" /></span>
              <span class="quick-copy">
                <span class="quick-title">{{ t("overview.quick.offline") }}</span>
                <span class="quick-note">{{ t("overview.quick.offlineNote") }}</span>
              </span>
              <AppIcon name="file" :size="14" />
            </button>
          </section>

          <section class="side-panel offline-panel" aria-labelledby="offline-title">
            <span class="offline-cap"><i aria-hidden="true" />{{ t("overview.quick.offline") }}</span>
            <h2 id="offline-title">{{ t("overview.quick.footTitle") }}</h2>
            <p>{{ t("overview.quick.footNote") }}</p>
            <button type="button" class="offline-btn" @click="router.push('/deliverables#handoff')">
              {{ t("overview.quick.openOffline") }} →
            </button>
          </section>

        </aside>
      </div>

      <section id="checkup" class="checkup-card" aria-labelledby="findings-title">
        <header class="checkup-body-head">
          <div>
            <span class="checkup-label">{{ t("overview.checkup.panelEyebrow") }}</span>
            <h2 id="findings-title">
              {{ t("overview.checkup.findingsTitle") }} ·
              <template v-if="checkup">
                {{
                  checkup.findings.length
                    ? t("overview.checkup.findingsCount", { count: checkup.findings.length })
                    : t("overview.checkup.allClearShort")
                }}
              </template>
              <template v-else>{{ t("overview.checkup.unavailable") }}</template>
            </h2>
            <p v-if="checkup" class="checkup-summary">{{ checkupSummary }}</p>
            <p v-if="isEnglish" class="checkup-lang-note">
              Finding titles and details below are generated by the local checkup engine in Chinese; scores and counts are language-neutral.
            </p>
          </div>
          <AppButton
            v-if="checkup && checkup.fixSteps.length"
            variant="primary"
            :disabled="fixBusy || approveBusy"
            @click="startFix"
          >
            <AppIcon name="agent" :size="16" />
            {{ fixBusy ? t("overview.checkup.agentWorking") : t("overview.checkup.agentFix", { count: checkup.fixSteps.length }) }}
          </AppButton>
        </header>

        <div v-if="checkup && checkup.findings.length" class="severity-bars" :aria-label="t('overview.checkup.findingsTitle')">
          <div v-for="severity in ['critical', 'warning', 'info']" :key="severity" class="severity-bar-row">
            <span>{{ severityLabel(severity) }}</span>
            <span class="severity-track" aria-hidden="true">
              <span class="severity-fill" :class="`fill-${severity}`" :style="{ width: severityWidth(severity) }" />
            </span>
            <strong>{{ severityCount(severity) }}</strong>
          </div>
        </div>

        <div v-if="checkupLoading" class="checkup-skeleton">
          <SkeletonBlock width="100%" height="88px" />
          <SkeletonBlock width="100%" height="72px" />
        </div>
        <template v-else-if="checkup">
          <ul v-if="checkup.findings.length" class="finding-list">
            <li v-for="finding in visibleFindings" :key="finding.id" class="finding-row" :class="`severity-${finding.severity}`">
              <span class="finding-icon" aria-hidden="true">
                <AppIcon :name="severityIcon(finding.severity)" :size="16" />
              </span>
              <div class="finding-copy">
                <div class="finding-title-line">
                  <strong>{{ finding.title }}</strong>
                  <span class="finding-tag severity-tag">{{ severityLabel(finding.severity) }}</span>
                  <span v-if="finding.autoFixable" class="finding-tag auto-tag">{{ t("overview.checkup.finding.autoTag") }}</span>
                </div>
                <p>{{ finding.detail }}</p>
                <span class="finding-suggestion">{{ finding.suggestion }}</span>
              </div>
              <button type="button" class="finding-open" @click="router.push(finding.actionRoute)">
                {{ t("overview.checkup.finding.open") }}
                <AppIcon name="chevron-right" :size="16" />
              </button>
            </li>
          </ul>
          <button
            v-if="checkup.findings.length > 2"
            type="button"
            class="findings-toggle"
            :aria-expanded="findingsExpanded"
            @click="findingsExpanded = !findingsExpanded"
          >
            {{ findingsExpanded ? t("overview.checkup.showLess") : t("overview.checkup.showAll", { count: checkup.findings.length }) }}
            <AppIcon :name="findingsExpanded ? 'chevron-down' : 'chevron-right'" :size="15" />
          </button>
          <p v-else class="all-clear">
            <AppIcon name="check" :size="17" />
            {{ t("overview.checkup.allClear") }}
          </p>

          <div v-if="activeApproval" class="approval-box">
            <div class="approval-head">
              <span class="approval-icon" aria-hidden="true"><AppIcon name="agent" :size="18" /></span>
              <div>
                <strong>{{ t("overview.checkup.approvalTitle") }}</strong>
                <p v-if="pendingLabel">{{ pendingLabel }}</p>
              </div>
            </div>
            <p class="approval-hint">{{ t("overview.checkup.approvalHint") }}</p>
            <pre v-if="activeApproval.diff" class="approval-diff">{{ activeApproval.diff }}</pre>
            <div class="approval-actions">
              <AppButton variant="ghost" :disabled="approveBusy" @click="decideFix('reject')">
                {{ t("overview.checkup.reject") }}
              </AppButton>
              <AppButton variant="primary" :disabled="approveBusy" @click="decideFix('approve')">
                {{ approveBusy ? t("overview.checkup.approveBusy") : t("overview.checkup.approve") }}
              </AppButton>
            </div>
          </div>

          <p v-if="fixNotice" class="fix-notice" role="status">
            <AppIcon name="check" :size="15" />
            {{ fixNotice }}
          </p>
          <p v-if="fixError" class="inline-error" role="alert">{{ fixError }}</p>

          <div class="tool-links" role="navigation" :aria-label="t('overview.tools.title')">
            <span class="tool-links-label"><AppIcon name="route" :size="15" />{{ t("overview.tools.title") }}</span>
            <div class="tool-links-grid">
              <button type="button" class="tool-link" @click="router.push('/quick-check')">
                <AppIcon name="shield" :size="16" /><span>{{ t("overview.tools.quick") }}</span>
              </button>
              <button type="button" class="tool-link" @click="router.push('/first-day')">
                <AppIcon name="clock" :size="16" /><span>{{ t("overview.tools.firstDay") }}</span>
              </button>
              <button type="button" class="tool-link" @click="router.push('/procedures')">
                <AppIcon name="file" :size="16" /><span>{{ t("overview.tools.procedures") }}</span>
              </button>
              <button type="button" class="tool-link" @click="router.push('/policies')">
                <AppIcon name="list" :size="16" /><span>{{ t("overview.tools.policies") }}</span>
              </button>
            </div>
          </div>

          <footer v-if="activeRunId" class="checkup-foot">
            <button type="button" class="visual-link" @click="router.push(`/automation/runs/${activeRunId}`)">
              {{ t("overview.checkup.viewRun") }}
              <AppIcon name="arrow-right" :size="14" />
            </button>
            <button type="button" class="visual-link muted-link" @click="loadCheckup">
              {{ t("overview.checkup.retry") }}
            </button>
          </footer>
        </template>
        <p v-else class="inline-error">{{ checkupError || t("overview.checkup.unavailable") }}</p>
      </section>

      <section class="bottom-grid">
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

        <article class="visual-card handoff-card" aria-labelledby="handoff-title">
          <header class="visual-head">
            <div>
              <h2 id="handoff-title">{{ t("overview.handoff.title") }}</h2>
              <p>{{ t("overview.handoff.subtitle") }}</p>
            </div>
            <span class="visual-icon" aria-hidden="true"><AppIcon name="shield" :size="18" /></span>
          </header>
          <div v-if="handoffLoading" class="side-empty">
            <p>{{ t("overview.handoff.loading") }}</p>
          </div>
          <div v-else-if="!handoff" class="side-empty">
            <p>{{ t("overview.handoff.unavailable") }}</p>
            <button type="button" class="visual-link" @click="router.push('/deliverables#handoff')">
              {{ t("overview.handoff.open") }}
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
                  <AppIcon v-if="item.ok" name="check" :size="11" />
                </span>
                {{ item.label }}
              </li>
            </ul>
            <p v-if="demo?.demoMode && demo.triggered" class="visual-foot">{{ t("overview.handoff.demoSandbox") }}</p>
            <button type="button" class="visual-link" @click="router.push('/deliverables#handoff')">
              {{ t("overview.handoff.open") }}
              <AppIcon name="arrow-right" :size="14" />
            </button>
          </template>
        </article>

        <article class="visual-card drill-card" aria-labelledby="drill-title">
          <header class="visual-head">
            <div>
              <h2 id="drill-title">{{ t("overview.drill.title") }}</h2>
              <p>{{ t("overview.drill.rate") }}</p>
            </div>
            <span class="visual-icon" aria-hidden="true"><AppIcon name="check" :size="18" /></span>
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
          <div v-else class="side-empty">
            <p>{{ t("overview.drill.emptyShort") }}</p>
            <button type="button" class="visual-link" @click="router.push('/deliverables#drill')">
              {{ t("overview.drill.action") }}
              <AppIcon name="arrow-right" :size="14" />
            </button>
          </div>
        </article>

        <article class="visual-card">
          <header class="visual-head">
            <div>
              <h2>{{ t("overview.activity.title") }}</h2>
              <p>{{ t("overview.activity.subtitle") }}</p>
            </div>
            <span class="visual-icon"><AppIcon name="clock" :size="18" /></span>
          </header>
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
        </article>
      </section>
      </template>
    </template>
  </div>
</template>

<style scoped>
.overview {
  max-width: var(--content-max);
  margin: 0 auto;
}

/* ---------- first run ---------- */

.firstrun {
  display: grid;
  gap: 18px;
}

.firstrun-main {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 368px;
  gap: clamp(24px, 4vw, 56px);
  align-items: center;
  padding: 8px 0 6px;
}

.firstrun-copy { min-width: 0; }

.firstrun-eyebrow {
  display: flex;
  align-items: center;
  gap: 10px;
  color: var(--muted);
  font-size: 12px;
  letter-spacing: 0.02em;
}

.firstrun-eyebrow .dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--sage);
}

.firstrun h1 {
  margin: 16px 0 0;
  font-size: clamp(38px, 4.4vw, 56px);
  font-weight: 800;
  line-height: 1.24;
  letter-spacing: -0.04em;
}

.firstrun h1 em {
  position: relative;
  display: inline-block;
  color: var(--accent);
  font-style: normal;
}

.firstrun h1 em::after {
  position: absolute;
  right: 0;
  bottom: 3px;
  left: 0;
  height: 1px;
  background: color-mix(in srgb, var(--accent) 42%, transparent);
  content: "";
}

.firstrun-lead {
  max-width: 600px;
  margin: 18px 0 0;
  color: var(--muted);
  font-size: 15px;
  line-height: 1.9;
}

.firstrun-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px 10px;
  margin-top: 24px;
}

.firstrun-trust {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 18px;
  margin: 20px 0 0;
  padding: 0;
  color: var(--muted-strong);
  font-size: 12.5px;
  list-style: none;
}

.firstrun-trust li {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.firstrun-trust svg {
  flex: none;
  color: var(--sage);
}

.firstrun-steps {
  padding: 26px 26px 22px;
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-md);
}

.firstrun-steps h2 {
  margin: 0 0 18px;
  color: var(--ink);
  font-size: 18px;
  font-weight: 800;
  line-height: 1.35;
  letter-spacing: -0.02em;
}

.firstrun-step-list {
  display: grid;
  gap: 18px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.firstrun-step-list li {
  display: grid;
  grid-template-columns: 30px minmax(0, 1fr);
  gap: 12px;
  align-items: start;
}

.firstrun-step-num {
  display: grid;
  width: 30px;
  height: 30px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-family: var(--font-mono);
  font-size: 12px;
  font-weight: 700;
  place-items: center;
}

.firstrun-step-list strong {
  display: block;
  color: var(--ink);
  font-size: 14.5px;
  line-height: 1.5;
}

.firstrun-step-list p {
  margin: 3px 0 0;
  color: var(--muted);
  font-size: 12.5px;
  line-height: 1.65;
}

.firstrun-more {
  margin: 20px 0 0;
  padding-top: 16px;
  border-top: 1px solid var(--line);
  color: var(--muted);
  font-size: 12px;
  line-height: 1.6;
}

.firstrun-sample {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px 24px;
  flex-wrap: wrap;
  padding: 16px 20px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: color-mix(in srgb, var(--surface) 78%, transparent);
}

.firstrun-sample-copy {
  min-width: 0;
  max-width: 720px;
}

.firstrun-sample-copy strong {
  color: var(--ink);
  font-size: 14px;
}

.firstrun-sample-copy p {
  margin: 5px 0 0;
  color: var(--muted);
  font-size: 12.5px;
  line-height: 1.65;
}

.firstrun-sample-copy .demo-auth-hint {
  margin-top: 9px;
  padding: 8px 11px;
  border-left: 3px solid var(--amber);
  border-radius: 6px;
  background: var(--amber-soft);
  color: var(--amber);
  font-size: 11.5px;
  line-height: 1.6;
}

.firstrun-sample-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 16px;
}

.firstrun-link {
  padding: 4px 0;
  border: 0;
  background: transparent;
  color: var(--accent-strong);
  font: inherit;
  font-size: 12.5px;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
}

.firstrun-link:hover { text-decoration: underline; }

@media (max-width: 980px) {
  .firstrun-main {
    grid-template-columns: minmax(0, 1fr);
    gap: 22px;
    padding-top: 2px;
  }

  .firstrun-steps { max-width: 560px; }
}

@media (max-width: 760px) {
  .firstrun { gap: 14px; }

  .firstrun-main { gap: 18px; }

  .firstrun h1 {
    margin-top: 12px;
    font-size: clamp(32px, 9vw, 40px);
  }

  .firstrun-lead {
    margin-top: 14px;
    font-size: 13.5px;
    line-height: 1.8;
  }

  .firstrun-actions {
    align-items: stretch;
    flex-direction: column;
    margin-top: 18px;
  }

  .firstrun-actions .app-button { width: 100%; }

  .firstrun-trust {
    gap: 7px 14px;
    margin-top: 16px;
    font-size: 12px;
  }

  .firstrun-steps {
    max-width: none;
    padding: 20px 18px 18px;
    border-radius: var(--radius-md);
  }

  .firstrun-step-list { gap: 15px; }

  .firstrun-sample { padding: 14px; }

  .firstrun-sample-actions {
    align-items: flex-start;
    flex-direction: column;
    width: 100%;
  }

  .firstrun-sample-actions .app-button { width: 100%; }
}

/* ---------- demo mode / legacy welcome ---------- */

.demo-panel {
  display: grid;
  gap: 12px;
  margin-bottom: 24px;
  padding: 18px 20px;
  border: 1px solid color-mix(in srgb, var(--accent) 28%, var(--line));
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.demo-panel.is-welcome {
  display: grid;
  grid-template-columns: 132px minmax(0, 1fr);
  align-items: center;
  gap: 14px 18px;
}

/* R6: with five actions the old third `auto` column (max-content) squeezed the copy
   column to zero width on wide screens; actions now wrap under the copy instead. */
.demo-panel.is-welcome .demo-actions {
  grid-column: 2;
  justify-self: start;
}

.demo-welcome-art {
  display: block;
  width: 132px;
  height: 104px;
  border: 1px solid var(--line);
  border-radius: 16px;
  background: var(--surface-soft);
  object-fit: cover;
}

.demo-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 14px 24px;
  flex-wrap: wrap;
}

.demo-kicker {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 3px 8px;
  border-radius: 5px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-size: 10.5px;
  font-weight: 600;
  letter-spacing: 0.04em;
}

.demo-panel h2 {
  margin: 8px 0 4px;
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 20px;
  font-weight: 800;
  line-height: 1.3;
  letter-spacing: -0.025em;
}

.demo-panel p {
  max-width: 760px;
  margin: 0;
  color: var(--muted);
  font-size: 12.5px;
  line-height: 1.7;
}

.demo-panel .demo-auth-hint {
  margin-top: 9px;
  padding: 8px 11px;
  border-left: 3px solid var(--amber);
  border-radius: 6px;
  background: var(--amber-soft);
  color: var(--amber);
  font-size: 11.5px;
  line-height: 1.6;
}

.demo-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 12px;
}

.demo-open {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-height: 36px;
  padding: 0 14px;
  border-radius: var(--radius-sm);
  background: var(--accent);
  color: var(--accent-ink);
  font-size: 12.5px;
  font-weight: 600;
  text-decoration: none;
}

.demo-open:hover {
  background: var(--accent-strong);
}

.demo-steps {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 20px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.demo-steps li {
  display: flex;
  align-items: center;
  gap: 7px;
  color: var(--muted);
  font-size: 11.5px;
  font-weight: 500;
}

.demo-steps li.is-done {
  color: var(--accent-strong);
  font-weight: 600;
}

.demo-step-node {
  display: grid;
  width: 22px;
  height: 22px;
  border: 1px solid var(--line-strong);
  border-radius: 50%;
  background: var(--surface);
  font-family: var(--font-mono);
  font-size: 10px;
  place-items: center;
}

.demo-steps li.is-done .demo-step-node {
  border-color: var(--accent);
  background: var(--accent);
  color: var(--accent-ink);
}

.demo-result {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 12px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.demo-result-wait {
  border-color: #e8d3c0;
  background: #fbf4eb;
}

.demo-result strong {
  color: var(--ink);
  font-size: 13px;
}

.demo-result p {
  margin: 3px 0 5px;
  font-size: 11.5px;
}

.demo-result code {
  color: var(--muted-strong);
  font-family: var(--font-mono);
  font-size: 11px;
  word-break: break-all;
}

.demo-hint {
  color: var(--muted) !important;
  font-size: 11.5px !important;
}

.copy-link {
  flex-shrink: 0;
  margin-top: 0;
}

.inline-error {
  margin: 10px 0 0;
  padding: 9px 11px;
  border-radius: 9px;
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 12px;
  line-height: 1.6;
}

/* ---------- loading ---------- */

.overview-loading {
  display: grid;
  gap: 18px;
}

.skeleton-hero {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 14px 0 6px;
}

.loading-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 16px;
}

.panel-skeleton {
  padding: 22px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
}

/* ---------- hero ---------- */

.hero {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 268px 356px;
  gap: clamp(22px, 3vw, 44px);
  align-items: center;
  padding-bottom: 30px;
}

.hero-art {
  width: 100%;
  max-width: 268px;
  justify-self: center;
  margin: 0;
}

.hero-eyebrow {
  display: flex;
  align-items: center;
  gap: 10px;
  color: var(--muted);
  font-size: 12px;
  letter-spacing: 0.02em;
}

.hero-eyebrow .dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--sage);
}

.hero h1 {
  margin: 16px 0 0;
  font-size: clamp(38px, 4.4vw, 56px);
  font-weight: 800;
  line-height: 1.24;
  letter-spacing: -0.04em;
}

.hero h1 em {
  position: relative;
  display: inline-block;
  color: var(--accent);
  font-style: normal;
}

.hero h1 em::after {
  position: absolute;
  right: 0;
  bottom: 3px;
  left: 0;
  height: 1px;
  background: color-mix(in srgb, var(--accent) 42%, transparent);
  content: "";
}

.hero-desc {
  max-width: 560px;
  margin: 18px 0 0;
  color: var(--muted);
  font-size: 14.5px;
  line-height: 1.9;
}

.hero-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 12px;
  margin-top: 24px;
}

.hero-meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 14px;
  margin-top: 22px;
  color: var(--muted);
  font-size: 11.5px;
}

.hero-meta i {
  width: 1px;
  height: 11px;
  background: var(--line-strong);
}

/* status card */

.status-card {
  position: relative;
  padding: 20px 22px 16px;
  border: 1px solid var(--line);
  border-radius: 18px;
  background:
    radial-gradient(230px 230px at 112% -22%, transparent 0 150px, color-mix(in srgb, var(--accent) 9%, transparent) 151px 152px, transparent 153px 195px, color-mix(in srgb, var(--accent) 6%, transparent) 196px 197px, transparent 198px),
    var(--surface);
  box-shadow: var(--shadow-sm);
}

.status-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding-bottom: 13px;
  border-bottom: 1px solid var(--line);
}

.checkup-label {
  color: var(--muted);
  font-size: 10.5px;
  font-weight: 600;
  letter-spacing: 0.1em;
}

.status-loading {
  display: grid;
  gap: 10px;
  padding-top: 16px;
}

.status-score {
  display: flex;
  align-items: baseline;
  justify-content: flex-start;
  gap: 12px;
  margin-top: 14px;
}

.ring-copy {
  display: flex;
  align-items: baseline;
  gap: 6px;
}

.ring-copy strong {
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 62px;
  font-weight: 800;
  line-height: 0.92;
  letter-spacing: -0.055em;
}

.ring-copy small {
  color: var(--muted-2, var(--muted));
  font-size: 14px;
}

.status-score h2 {
  margin: 0;
  color: var(--muted);
  font-family: var(--font-body);
  font-size: 13px;
  font-weight: 600;
  letter-spacing: 0.01em;
}

.status-summary {
  margin: 10px 0 0;
  color: var(--muted);
  font-size: 12px;
  line-height: 1.75;
}

.score-bar {
  display: flex;
  gap: 4px;
  margin-top: 15px;
}

.score-bar span {
  flex: 1;
  height: 4px;
  border-radius: 99px;
  background: var(--surface-strong);
}

.score-bar span.on {
  background: var(--accent);
}

.status-foot {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  justify-content: space-between;
  gap: 8px 12px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--line);
}

.checkup-stats {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 14px;
  color: var(--muted);
  font-size: 10.5px;
}

.ready-count {
  color: var(--accent-strong);
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
}

.checkup-unavailable {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 10px;
  padding-top: 14px;
}

.checkup-unavailable p {
  margin: 0;
  color: var(--muted);
  font-size: 12.5px;
  line-height: 1.6;
}

/* ---------- stage panel ---------- */

.stage-panel {
  margin-top: 4px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
}

.stage-panel-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px 18px;
  flex-wrap: wrap;
  padding: 14px 20px 12px;
  border-bottom: 1px solid var(--line);
}

.stage-heading {
  display: flex;
  align-items: baseline;
  gap: 10px;
}

.stage-heading h2 {
  font-size: 14px;
  font-weight: 700;
}

.stage-heading span {
  color: var(--muted);
  font-size: 10.5px;
  letter-spacing: 0.06em;
}

.stage-panel-head p {
  margin: 0;
  color: var(--muted);
  font-size: 11px;
  line-height: 1.55;
}

.stage-track {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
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
  top: 16px;
  bottom: 16px;
  left: 0;
  width: 1px;
  background: var(--line);
  content: "";
}

.stage-button {
  display: flex;
  align-items: flex-start;
  gap: 11px;
  width: 100%;
  height: 100%;
  padding: 16px 18px;
  background: transparent;
  text-align: left;
  transition: background var(--fast) var(--ease);
}

.stage-button:hover {
  background: var(--surface-soft);
}

.stage-node {
  display: grid;
  flex: 0 0 24px;
  width: 24px;
  height: 24px;
  margin-top: 1px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-family: var(--font-mono);
  font-size: 10px;
  font-weight: 700;
  place-items: center;
}

.stage-button.is-done .stage-node {
  background: var(--accent);
  color: var(--accent-ink);
}

.stage-button.is-warn .stage-node {
  background: var(--amber-soft);
  color: var(--amber);
}

.stage-copy {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.stage-copy strong {
  color: var(--ink);
  font-family: var(--font-body);
  font-size: 13.5px;
  font-weight: 700;
  line-height: 1.4;
}

.stage-copy span {
  color: var(--muted);
  font-size: 11.5px;
  line-height: 1.55;
}

.stage-copy em {
  margin-top: 2px;
  color: var(--accent-strong);
  font-size: 10.5px;
  font-style: normal;
  font-weight: 600;
}

.stage-button.is-warn .stage-copy em {
  color: var(--amber);
}

/* ---------- lower: next + side ---------- */

.lower {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 328px;
  gap: 24px;
  align-items: start;
  margin-top: 28px;
}

.next-panel {
  min-width: 0;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.next-panel-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  padding: 18px 20px 12px;
}

.next-panel-head h2 {
  font-size: 22px;
  font-weight: 800;
  line-height: 1.25;
  letter-spacing: -0.03em;
}

.next-panel-head p {
  margin: 4px 0 0;
  color: var(--muted);
  font-size: 11.5px;
}

.next-panel-head > span {
  color: var(--muted);
  font-size: 11px;
  letter-spacing: 0.06em;
}

.next-list {
  display: flex;
  flex-direction: column;
}

.next-row {
  display: flex;
  align-items: center;
  gap: 16px;
  width: 100%;
  padding: 16px 20px;
  border-top: 1px solid var(--line);
  background: transparent;
  text-align: left;
  transition: background var(--fast) var(--ease);
}

.next-row:first-child {
  background: linear-gradient(90deg, color-mix(in srgb, var(--accent-soft) 78%, transparent), var(--surface) 68%);
}

.next-row:hover {
  background: var(--surface-soft);
}

.next-index {
  flex: 0 0 28px;
  color: var(--muted);
  font-family: var(--font-mono);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
}

.next-row:first-child .next-index {
  color: var(--accent-strong);
}

.next-copy {
  display: flex;
  flex: 1;
  min-width: 0;
}

.next-title {
  color: var(--ink);
  font-size: 14.5px;
  font-weight: 700;
  line-height: 1.5;
  letter-spacing: -0.01em;
}

.next-arrow {
  display: grid;
  flex: 0 0 30px;
  width: 30px;
  height: 30px;
  border: 1px solid var(--line-strong);
  border-radius: 50%;
  background: var(--surface);
  color: var(--ink-soft);
  place-items: center;
}

.next-row:first-child .next-arrow {
  border-color: var(--accent);
  background: var(--accent);
  color: var(--accent-ink);
}

.next-panel-foot {
  padding: 13px 20px;
  border-top: 1px solid var(--line);
}

.empty-copy {
  margin: 0;
  padding: 16px 20px;
  color: var(--muted);
  font-size: 13px;
}

.side {
  display: flex;
  flex-direction: column;
  gap: 14px;
  min-width: 0;
}

.side-panel {
  padding: 17px 18px 15px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.side-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 6px;
}

.side-head h2 {
  font-size: 13.5px;
  font-weight: 700;
  line-height: 1.4;
}

.side-head > span {
  color: var(--muted);
  font-size: 9px;
  letter-spacing: 0.08em;
}

.side-head > :last-child:not(span) {
  color: var(--muted);
}

.quick-panel {
  padding-bottom: 6px;
}

.quick-row {
  display: flex;
  align-items: center;
  gap: 11px;
  width: 100%;
  padding: 10px 0;
  border-top: 1px solid var(--line);
  background: transparent;
  color: var(--ink);
  text-align: left;
}

.quick-panel .side-head + .quick-row {
  border-top: 0;
  padding-top: 7px;
}

.quick-row:hover .quick-title {
  color: var(--accent-strong);
}

.quick-icon {
  display: grid;
  flex: 0 0 30px;
  width: 30px;
  height: 30px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface-soft);
  color: var(--ink-soft);
  place-items: center;
}

.quick-copy {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
}

.quick-title {
  font-size: 12.5px;
  font-weight: 600;
  line-height: 1.35;
}

.quick-note {
  margin-top: 1px;
  color: var(--muted);
  font-size: 10.5px;
  line-height: 1.45;
}

.quick-row > :last-child {
  flex-shrink: 0;
  color: var(--muted);
}

.offline-panel {
  border-color: color-mix(in srgb, var(--sage) 32%, var(--line));
  background: var(--sage-soft);
  box-shadow: none;
}

.offline-cap {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--muted-strong);
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.05em;
}

.offline-cap i {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--sage);
}

.offline-panel h2 {
  margin: 8px 0 4px;
  font-size: 15.5px;
  font-weight: 700;
  line-height: 1.4;
  letter-spacing: -0.02em;
}

.offline-panel p {
  margin: 0;
  color: var(--muted-strong);
  font-size: 11px;
  line-height: 1.7;
}

.offline-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 34px;
  margin-top: 12px;
  padding: 0 12px;
  border: 1px solid var(--accent);
  border-radius: 8px;
  background: transparent;
  color: var(--accent-strong);
  font-size: 11px;
  font-weight: 600;
}

.offline-btn:hover {
  background: var(--surface);
}

.side-empty {
  margin-top: 12px;
}

.visual-card .meter-copy {
  margin-top: 14px;
}

.visual-card .visual-big {
  font-size: 26px;
}

.visual-card .segmented-meter,
.visual-card .meter-track {
  margin-top: 13px;
}

.visual-card .visual-link {
  margin-top: 12px;
}

.visual-card .dot-list {
  margin-top: 13px;
}

.side-empty p {
  margin: 0;
  color: var(--muted);
  font-size: 11.5px;
  line-height: 1.6;
}

.meter-copy {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  justify-content: space-between;
  gap: 6px 10px;
  margin-top: 5px;
}

.visual-big {
  margin: 0;
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 24px;
  font-weight: 800;
  line-height: 1.2;
  letter-spacing: -0.035em;
}

.meter-note,
.visual-foot {
  color: var(--muted);
  font-size: 10.5px;
  line-height: 1.55;
}

.visual-foot {
  margin: 9px 0 0;
}

.meter-badge {
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-size: 10px;
  font-weight: 600;
}

.segmented-meter {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 4px;
  margin-top: 12px;
}

.segmented-meter span {
  height: 4px;
  border-radius: 999px;
  background: var(--surface-strong);
}

.segmented-meter span.is-on {
  background: var(--accent);
}

.dot-list {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 7px 10px;
  margin: 12px 0 0;
  padding: 0;
  list-style: none;
}

.dot-list li {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--muted);
  font-size: 10.5px;
  line-height: 1.45;
}

.dot-mark {
  display: grid;
  flex-shrink: 0;
  width: 15px;
  height: 15px;
  border: 1px solid var(--line-strong);
  border-radius: 50%;
  color: var(--accent-ink);
  place-items: center;
}

.dot-list li.is-on {
  color: var(--ink-soft);
}

.dot-list li.is-on .dot-mark {
  border-color: var(--accent);
  background: var(--accent);
}

.meter-track {
  height: 4px;
  margin-top: 11px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--surface-strong);
}

.meter-fill {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: var(--accent);
}

.visual-link {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  margin-top: 10px;
  padding: 0;
  color: var(--accent-strong);
  font-size: 11.5px;
  font-weight: 600;
  cursor: pointer;
}

.quick-check-row .visual-link,
.next-panel-foot .visual-link {
  margin-top: 0;
}

.visual-link:hover {
  text-decoration: underline;
}

/* ---------- checkup findings card ---------- */

.checkup-card {
  scroll-margin-top: calc(var(--topbar-h) + 20px);
  margin-top: 24px;
  padding: 22px 24px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.checkup-body-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
}

.checkup-body-head h2 {
  margin: 5px 0 0;
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 20px;
  font-weight: 800;
  line-height: 1.35;
  letter-spacing: -0.025em;
}

.checkup-summary {
  max-width: 720px;
  margin: 6px 0 0;
  color: var(--muted);
  font-size: 12.5px;
  line-height: 1.7;
}

.severity-bars {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px 24px;
  margin-top: 15px;
  padding: 11px 14px;
  border-radius: 12px;
  background: var(--surface-soft);
}

.severity-bar-row {
  display: grid;
  grid-template-columns: minmax(48px, auto) minmax(0, 1fr) 16px;
  align-items: center;
  gap: 8px;
  color: var(--muted);
  font-size: 10.5px;
}

.severity-bar-row strong {
  color: var(--ink-soft);
  font-family: var(--font-mono);
  font-size: 11px;
  text-align: right;
}

.severity-track {
  height: 5px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--surface-strong);
}

.severity-fill {
  display: block;
  height: 100%;
  border-radius: 999px;
  transition: width 400ms var(--ease);
}

.fill-critical { background: var(--danger); }
.fill-warning { background: var(--amber); }
.fill-info { background: var(--info); }

.checkup-skeleton {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin-top: 14px;
}

.finding-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 14px 0 0;
  padding: 0;
  list-style: none;
}

.finding-row {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  padding: 13px 14px;
  border: 1px solid var(--line);
  border-left-width: 3px;
  border-radius: 12px;
  background: var(--surface);
}

.finding-row.severity-critical { border-left-color: var(--danger); }
.finding-row.severity-warning { border-left-color: var(--amber); }
.finding-row.severity-info { border-left-color: var(--info); }

.finding-icon {
  display: grid;
  flex-shrink: 0;
  width: 30px;
  height: 30px;
  border-radius: 50%;
  background: var(--surface-soft);
  color: var(--muted-strong);
  place-items: center;
}

.severity-critical .finding-icon { color: var(--danger); }
.severity-warning .finding-icon { color: var(--amber); }
.severity-info .finding-icon { color: var(--info); }

.finding-copy {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.finding-title-line {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 8px;
}

.finding-title-line strong {
  color: var(--ink);
  font-size: 14px;
  font-weight: 700;
  line-height: 1.45;
}

.finding-tag {
  padding: 2px 6px;
  border-radius: 4px;
  font-size: 9.5px;
  font-weight: 600;
}

.severity-tag {
  border: 1px solid var(--line);
  background: var(--surface-soft);
  color: var(--muted-strong);
}

.auto-tag {
  background: var(--accent-soft);
  color: var(--accent-strong);
}

.finding-copy p {
  margin: 0;
  color: var(--muted);
  font-size: 12px;
  line-height: 1.6;
}

.finding-suggestion {
  color: var(--ink-soft);
  font-size: 11.5px;
  line-height: 1.55;
}

.finding-open {
  display: inline-flex;
  flex-shrink: 0;
  align-items: center;
  gap: 2px;
  margin-top: 2px;
  padding: 4px 0;
  color: var(--accent-strong);
  font-size: 11.5px;
  font-weight: 600;
  white-space: nowrap;
}

.finding-open:hover {
  text-decoration: underline;
}

.all-clear {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 14px 0 0;
  padding: 13px;
  border-radius: 12px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-size: 13px;
  font-weight: 600;
}

.approval-box {
  display: grid;
  gap: 10px;
  margin-top: 14px;
  padding: 15px;
  border: 1px solid color-mix(in srgb, var(--accent) 36%, var(--line));
  border-radius: 12px;
  background: var(--surface-soft);
}

.approval-head {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.approval-icon {
  display: grid;
  flex-shrink: 0;
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  place-items: center;
}

.approval-head strong {
  display: block;
  color: var(--ink);
  font-size: 14px;
}

.approval-head p {
  margin: 3px 0 0;
  color: var(--muted);
  font-size: 12px;
  line-height: 1.5;
}

.approval-hint {
  margin: 0;
  color: var(--muted);
  font-size: 11.5px;
  line-height: 1.6;
}

.approval-diff {
  max-height: 130px;
  margin: 0;
  padding: 10px 12px;
  overflow: auto;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink-soft);
  font-family: var(--font-mono);
  font-size: 11px;
  line-height: 1.55;
  white-space: pre-wrap;
  word-break: break-word;
}

.approval-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  flex-wrap: wrap;
}

.fix-notice {
  display: flex;
  align-items: center;
  gap: 7px;
  margin: 12px 0 0;
  padding: 9px 11px;
  border-radius: 9px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-size: 12px;
  font-weight: 600;
}

.quick-check-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 18px;
  margin-top: 15px;
  padding-top: 13px;
  border-top: 1px solid var(--line);
}

.quick-tools-label {
  width: 100%;
  color: var(--muted);
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.08em;
}

.checkup-foot {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 18px;
  margin-top: 10px;
}

.muted-link {
  color: var(--muted-strong);
}

/* ---------- bottom grid: breakdown + activity ---------- */

.bottom-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.05fr) minmax(0, 0.95fr);
  gap: 16px;
  margin-top: 20px;
}

.visual-card {
  display: flex;
  flex-direction: column;
  min-width: 0;
  padding: 20px 22px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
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
  font-size: 18px;
  font-weight: 800;
  line-height: 1.3;
  letter-spacing: -0.025em;
}

.visual-head p {
  margin: 4px 0 0;
  color: var(--muted);
  font-size: 11.5px;
  line-height: 1.55;
}

.visual-icon {
  display: grid;
  flex-shrink: 0;
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  place-items: center;
}

.visual-card > .visual-big {
  margin-top: 14px;
  font-size: 26px;
}

.bar-chart {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 14px 0 0;
  padding: 0;
  list-style: none;
}

.bar-row {
  display: grid;
  grid-template-columns: minmax(78px, 7.2em) minmax(0, 1fr) 24px;
  align-items: center;
  gap: 10px;
}

.bar-label {
  overflow: hidden;
  color: var(--ink-soft);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.bar-track {
  height: 8px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--surface-strong);
}

.bar-fill {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: var(--accent);
}

.bar-fill.tone-1 { background: var(--sage); }
.bar-fill.tone-2 { background: var(--amber); }
.bar-fill.tone-3 { background: var(--info); }

.bar-count {
  color: var(--ink-soft);
  font-family: var(--font-mono);
  font-size: 12px;
  font-weight: 600;
  text-align: right;
}

.visual-empty {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
  gap: 8px;
  margin-top: 14px;
}

.visual-empty p {
  margin: 0;
  color: var(--muted);
  font-size: 12.5px;
  line-height: 1.6;
}

.activity-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin-top: 14px;
}

.activity-row {
  display: flex;
  align-items: flex-start;
  gap: 11px;
  padding: 9px 0;
  border-top: 1px solid var(--line);
}

.activity-row:first-child {
  border-top: 0;
  padding-top: 0;
}

.activity-icon {
  display: grid;
  flex-shrink: 0;
  width: 28px;
  height: 28px;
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
  font-size: 12.5px;
  line-height: 1.5;
}

.activity-row em {
  margin-left: 4px;
  color: var(--accent-strong);
  font-family: var(--font-mono);
  font-size: 11px;
  font-style: normal;
  font-weight: 600;
}

.activity-row .activity-copy > span {
  color: var(--muted);
  font-size: 10.5px;
}

@media (max-width: 1180px) {
  .hero {
    grid-template-columns: 1fr;
    gap: 22px;
  }

  .hero-art {
    display: block;
    width: min(100%, 300px);
    max-width: 300px;
    justify-self: start;
  }

  .demo-panel.is-welcome {
    grid-template-columns: minmax(0, 1fr);
  }

  .demo-panel.is-welcome .demo-actions {
    grid-column: auto;
  }

  .demo-welcome-art {
    display: none;
  }

  .status-card {
    max-width: 560px;
  }

  .stage-track {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .stage-item:nth-child(3)::before {
    display: none;
  }

  .stage-item:nth-child(n + 3) {
    border-top: 1px solid var(--line);
  }

  .lower {
    grid-template-columns: 1fr;
  }

  .side {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: start;
  }

  .bottom-grid {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 760px) {
  .demo-panel {
    gap: 9px;
    margin-bottom: 16px;
    padding: 13px 14px;
  }

  .demo-panel h2 {
    margin: 6px 0 3px;
    font-size: 18px;
  }

  .demo-panel p {
    font-size: 12px;
    line-height: 1.55;
  }

  .demo-head {
    gap: 9px 14px;
  }

  .demo-steps {
    gap: 5px 12px;
    font-size: 12px;
  }

  .demo-step-node {
    width: 20px;
    height: 20px;
  }

  .demo-result {
    align-items: flex-start;
    flex-direction: column;
  }

  .hero {
    padding-bottom: 22px;
  }

  .hero-meta {
    display: none;
  }

  .hero h1 {
    font-size: clamp(31px, 9vw, 40px);
  }

  .hero-desc {
    font-size: 13.5px;
    line-height: 1.8;
  }

  .status-card {
    max-width: none;
    padding: 18px 18px 15px;
  }

  .ring-copy strong {
    font-size: 52px;
  }

  .status-score {
    align-items: center;
  }

  .stage-panel-head {
    align-items: flex-start;
    flex-direction: column;
    gap: 4px;
    padding: 14px 16px 11px;
  }

  .stage-track {
    grid-template-columns: 1fr;
  }

  .stage-item + .stage-item {
    border-top: 1px solid var(--line);
  }

  .stage-item + .stage-item::before {
    display: none;
  }

  .stage-button {
    padding: 13px 16px;
  }

  .next-panel-head {
    padding: 16px 16px 11px;
  }

  .next-panel-head h2 {
    font-size: 20px;
  }

  .next-row {
    gap: 12px;
    padding: 14px 16px;
  }

  .next-panel-foot {
    padding: 12px 16px;
  }

  .side {
    grid-template-columns: 1fr;
  }

  .offline-panel {
    padding: 16px;
  }

  .checkup-card {
    padding: 18px 16px;
  }

  .severity-bars {
    grid-template-columns: 1fr;
    gap: 8px;
  }

  .finding-row {
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr);
    gap: 10px;
  }

  .finding-open {
    grid-column: 2;
    justify-self: start;
    margin-top: 0;
  }

  .visual-card {
    padding: 17px 16px;
  }

  .loading-grid {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 420px) {
  .demo-actions {
    width: 100%;
  }

  .hero-actions {
    align-items: stretch;
    flex-direction: column;
  }

  .hero-actions :deep(.app-button) {
    width: 100%;
  }

  .bar-row {
    grid-template-columns: minmax(66px, 5.8em) minmax(0, 1fr) 22px;
    gap: 8px;
  }

  .quick-check-row {
    gap: 8px 12px;
  }
}

.checkup-lang-note { margin: 6px 0 0; color: var(--muted-strong); font-size: 12.5px; line-height: 1.55; }

.findings-toggle {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: 40px;
  margin-top: 10px;
  padding: 0 13px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface-soft);
  color: var(--accent-strong);
  font: inherit;
  font-size: 12.5px;
  font-weight: 600;
  cursor: pointer;
}
.findings-toggle:hover { border-color: var(--accent); }
.findings-toggle:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.tool-links {
  display: flex;
  align-items: center;
  gap: 10px 14px;
  margin-top: 15px;
  padding-top: 13px;
  border-top: 1px solid var(--line);
}
.tool-links-label {
  display: inline-flex;
  flex-shrink: 0;
  align-items: center;
  gap: 6px;
  color: var(--muted-strong);
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.04em;
  white-space: nowrap;
}
.tool-links-grid {
  display: grid;
  flex: 1;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 6px;
  min-width: 0;
}
.tool-link {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 42px;
  padding: 6px 8px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
  color: var(--ink-soft);
  font: inherit;
  font-size: 12.5px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
  transition: border-color var(--fast) var(--ease), background var(--fast) var(--ease), color var(--fast) var(--ease);
}
.tool-link:hover { border-color: var(--accent); background: var(--accent-soft); color: var(--accent-strong); }
.tool-link:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
@media (max-width: 1180px) and (min-width: 761px) {
  .tool-links { align-items: flex-start; flex-direction: column; gap: 8px; }
  .tool-links-grid { width: 100%; }
}
@media (max-width: 760px) {
  .overview { display: flex; flex-direction: column; }
  .demo-panel { order: 0; }
  .hero { order: 1; display: flex; flex-direction: column; gap: 16px; align-items: stretch; }
  .hero-copy { order: 1; }
  .status-card { order: 2; }
  .hero-art { order: 3; width: 156px; max-width: 156px; align-self: center; margin: -2px 0 0; }
  .lower { order: 2; display: flex; flex-direction: column; }
  .stage-panel { order: 3; }
  .checkup-card { order: 4; }
  .bottom-grid { order: 5; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }
  .bottom-grid .visual-card { padding: 13px 12px; border-radius: 14px; }
  .bottom-grid .visual-head { gap: 6px; }
  .bottom-grid .visual-head h2 { font-size: 14.5px; line-height: 1.35; }
  .bottom-grid .visual-head p { font-size: 10.5px; line-height: 1.45; }
  .bottom-grid .visual-icon { display: none; }
  .bottom-grid .visual-big { font-size: 21px; }
  .bottom-grid .dot-list { grid-template-columns: 1fr; gap: 5px; }
  .bottom-grid .visual-link { font-size: 11.5px; }
  .bottom-grid .bar-row { grid-template-columns: 5.5em minmax(0, 1fr) 16px; gap: 4px; font-size: 10px; }
  .bottom-grid .activity-row { gap: 7px; }
  .bottom-grid .activity-copy p { font-size: 11.5px; }
  .bottom-grid .activity-copy span { font-size: 10.5px; }
  .bottom-grid .side-empty p { font-size: 12px; }
  .stage-track { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; padding: 0 10px 10px; }
  .stage-item { border: 1px solid var(--line); border-radius: 11px; background: var(--surface); }
  .stage-item + .stage-item { border-top: 1px solid var(--line); }
  .stage-item + .stage-item::before { display: none; }
  .stage-button { align-items: center; gap: 8px; padding: 10px 9px; }
  .stage-copy { gap: 1px; }
  .stage-copy strong { font-size: 12.5px; }
  .stage-copy span { display: none; }
  .stage-copy em { font-size: 10.5px; }
  .tool-links { align-items: stretch; flex-direction: column; gap: 8px; }
  .tool-links-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .tool-link { justify-content: flex-start; min-height: 44px; padding: 8px 10px; }
}
</style>
