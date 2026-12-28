<script setup lang="ts">
import { onMounted, onUnmounted, reactive, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import DrillSection from "./DrillSection.vue";
import HandoffSection from "./HandoffSection.vue";
import TrustedReleasePanel from "./TrustedReleasePanel.vue";
import ClaimCasePanel from "./ClaimCasePanel.vue";
import { useI18n } from "@/platform/i18n";
import { platformClient } from "@/platform/client";
import type { DeliverableExport, JobDetail } from "@/platform/types";
import type { IconName } from "@/shared/icons/paths";
import { artTilt } from "@/shared/ui/artTilt";

const vArtTilt = artTilt;

const { t, locale } = useI18n();
const route = useRoute();
const router = useRouter();
const assetTotal = ref<number | null>(null);

const kinds: Array<{ kind: "report" | "checklist" | "legal" | "toolkit" | "handoff"; key: string; descKey: string; icon: IconName }> = [
  { kind: "report", key: "deliverables.kind.report", descKey: "deliverables.kind.report.desc", icon: "file" },
  { kind: "checklist", key: "deliverables.kind.checklist", descKey: "deliverables.kind.checklist.desc", icon: "list" },
  { kind: "legal", key: "deliverables.kind.legal", descKey: "deliverables.kind.legal.desc", icon: "shield" },
  { kind: "toolkit", key: "deliverables.kind.toolkit", descKey: "deliverables.kind.toolkit.desc", icon: "box" },
  { kind: "handoff", key: "deliverables.kind.handoff", descKey: "deliverables.kind.handoff.desc", icon: "layers" },
];

const busy = ref<string | null>(null);
const bulkBusy = ref(false);
const errors = reactive<Record<string, string>>({});
const results = reactive<Record<string, DeliverableExport | undefined>>({});
const pollers = new Map<string, number>();
const streams = new Map<string, EventSource>();
const cancelling = ref<string | null>(null);

function stopStream(kind: string) {
  const source = streams.get(kind);
  if (source) {
    source.close();
    streams.delete(kind);
  }
}

function stopPoll(kind: string) {
  const timer = pollers.get(kind);
  if (timer !== undefined) {
    window.clearInterval(timer);
    pollers.delete(kind);
  }
  stopStream(kind);
}

function applyJob(kind: string, job: JobDetail) {
  if (job.status === "succeeded") {
    results[kind] = {
      jobId: job.jobId,
      status: "succeeded",
      progress: 1,
      ...(job.result as Partial<DeliverableExport>),
    };
    stopPoll(kind);
    return;
  }
  if (job.status === "failed" || job.status === "cancelled") {
    errors[kind] = job.errorCode || job.status;
    delete results[kind];
    stopPoll(kind);
    return;
  }
  results[kind] = { jobId: job.jobId, status: job.status, progress: job.progress };
}

async function refreshJob(kind: string, jobId: string) {
  const envelope = await platformClient.getJob(jobId);
  if (!envelope.success || !envelope.data) {
    errors[kind] = envelope.message || envelope.code;
    stopPoll(kind);
    return;
  }
  applyJob(kind, envelope.data);
}

function startStream(kind: string, jobId: string) {
  if (typeof EventSource === "undefined") return;
  stopStream(kind);
  const source = new EventSource(platformClient.exportUrl(`/api/v1/events?jobId=${encodeURIComponent(jobId)}`));
  source.addEventListener("snapshot", (event) => {
    try {
      const payload = JSON.parse((event as MessageEvent).data) as { job?: JobDetail };
      if (payload.job) applyJob(kind, payload.job);
    } catch {
      // Keep the 1.5s fallback poller authoritative if a frame is malformed.
    }
  });
  source.addEventListener("error", () => {
    source.close();
    streams.delete(kind);
  });
  streams.set(kind, source);
}

async function cancel(kind: string) {
  const jobId = results[kind]?.jobId;
  if (!jobId || cancelling.value) return;
  cancelling.value = kind;
  errors[kind] = "";
  try {
    const envelope = await platformClient.cancelJob(jobId);
    if (!envelope.success) {
      errors[kind] = envelope.message || envelope.code;
      return;
    }
    stopPoll(kind);
    delete results[kind];
  } catch (cause) {
    errors[kind] = cause instanceof Error ? cause.message : t("deliverables.error");
  } finally {
    cancelling.value = null;
  }
}

function startPoll(kind: string, jobId: string) {
  stopPoll(kind);
  startStream(kind, jobId);
  pollers.set(
    kind,
    window.setInterval(() => {
      if (!streams.has(kind) && document.visibilityState !== "hidden") void refreshJob(kind, jobId);
    }, 1500),
  );
}

async function generateKind(kind: string) {
  errors[kind] = "";
  try {
    const envelope = await platformClient.exportDeliverable(kind, locale.value);
    if (!envelope.success || !envelope.data) {
      errors[kind] = envelope.message || envelope.code;
      return;
    }
    results[kind] = envelope.data;
    if (envelope.data.status !== "succeeded") startPoll(kind, envelope.data.jobId);
  } catch (cause) {
    errors[kind] = cause instanceof Error ? cause.message : t("deliverables.error");
  }
}

async function generate(kind: string) {
  if (busy.value || bulkBusy.value) return;
  busy.value = kind;
  try {
    await generateKind(kind);
  } finally {
    busy.value = null;
  }
}

async function generateAll() {
  if (busy.value || bulkBusy.value) return;
  bulkBusy.value = true;
  try {
    for (const kind of kinds) {
      if (results[kind.kind]?.status === "succeeded") continue;
      busy.value = kind.kind;
      await generateKind(kind.kind);
    }
  } finally {
    busy.value = null;
    bulkBusy.value = false;
  }
}

onUnmounted(() => {
  for (const timer of pollers.values()) window.clearInterval(timer);
  pollers.clear();
  for (const source of streams.values()) source.close();
  streams.clear();
});

onMounted(async () => {
  const envelope = await platformClient.listAssets({ limit: 1 });
  if (envelope.success && envelope.data) assetTotal.value = envelope.data.total;
  if (route.hash !== "#drill") return;
  window.setTimeout(() => {
    const title = document.getElementById("drill-title");
    if (title && typeof title.scrollIntoView === "function") {
      title.scrollIntoView({ behavior: "smooth", block: "start" });
    }
  }, 0);
});
</script>
<template>
  <div class="deliverables-page">
    <PageHeader
      :eyebrow="t('deliverables.eyebrow')"
      :title="t('deliverables.title')"
      :description="t('deliverables.description')"
    >
      <template #actions>
        <AppButton variant="primary" :disabled="Boolean(busy) || bulkBusy || assetTotal === 0" @click="generateAll">
          <AppIcon name="download" :size="15" />
          {{ bulkBusy ? t("deliverables.generatingAll") : t("deliverables.generateAll") }}
        </AppButton>
      </template>
    </PageHeader>

    <div class="deliverable-lead">
      <img v-art-tilt class="deliverable-lead-art" src="/illustrations/deliverables-handoff.webp" alt="" width="512" height="384" loading="lazy" />
      <p>{{ t("deliverables.boundary") }}</p>
    </div>

    <div v-if="assetTotal === 0" class="deliverable-empty" role="status">
      <div>
        <strong>{{ t("deliverables.empty.title") }}</strong>
        <p>{{ t("deliverables.empty.desc") }}</p>
      </div>
      <div class="deliverable-empty-actions">
        <AppButton variant="primary" size="sm" @click="router.push('/assets')">{{ t("deliverables.empty.assets") }}</AppButton>
        <AppButton variant="ghost" size="sm" @click="router.push('/overview')">{{ t("deliverables.empty.overview") }}</AppButton>
      </div>
    </div>

    <TrustedReleasePanel />
    <ClaimCasePanel />

    <div class="deliverable-grid">
      <article v-for="(kind, index) in kinds" :key="kind.kind" class="deliverable-card" :class="{ 'deliverable-card-wide': kind.kind === 'handoff' }">
        <div class="deliverable-top">
          <span class="deliverable-icon" :class="`is-${kind.kind}`"><AppIcon :name="kind.icon" :size="22" /></span>
          <span class="deliverable-index" aria-hidden="true">0{{ index + 1 }}</span>
          <StatusPill
            :tone="results[kind.kind]?.status === 'succeeded' ? 'ready' : 'planned'"
            :label="assetTotal === 0 ? t('deliverables.empty.badge') : results[kind.kind]?.status === 'succeeded' ? t('deliverables.generated') : results[kind.kind] ? t('deliverables.generating') : t('deliverables.ready')"
          />
        </div>
        <h2>{{ t(kind.key) }}</h2>
        <p class="deliverable-desc">{{ t(kind.descKey) }}</p>
        <div class="deliverable-tags">
          <span class="tag">HTML</span>
          <span class="tag">{{ t("deliverables.localTag") }}</span>
        </div>

        <div v-if="results[kind.kind]?.status === 'succeeded'" class="deliverable-result">
          <span class="mono">{{ results[kind.kind]?.fileName }}</span>
          <a
            v-if="results[kind.kind]?.downloadUrl"
            class="deliverable-download"
            :href="platformClient.exportUrl(results[kind.kind]!.downloadUrl!)"
            target="_blank"
            rel="noopener"
          >
            <AppIcon name="external" :size="15" />
            {{ t("deliverables.download") }}
          </a>
        </div>
        <div v-else-if="results[kind.kind]" class="deliverable-result">
          <span class="mono">{{ results[kind.kind]?.jobId }}</span>
          <span class="deliverable-meta">{{ t("deliverables.generating") }}</span>
        </div>
        <div v-if="results[kind.kind]?.status === 'queued'" class="deliverable-cancel">
          <AppButton size="sm" :disabled="Boolean(cancelling)" @click="cancel(kind.kind)">
            {{ cancelling === kind.kind ? t("deliverables.cancelling") : t("deliverables.cancel") }}
          </AppButton>
        </div>
        <p v-if="errors[kind.kind]" class="deliverable-error">{{ errors[kind.kind] }}</p>

        <div class="deliverable-actions">
          <AppButton
            variant="primary"
            size="sm"
            :disabled="Boolean(busy) || bulkBusy || assetTotal === 0"
            @click="generate(kind.kind)"
          >
            <AppIcon name="plus" :size="15" />
            {{ busy === kind.kind ? t("deliverables.generating") : t("deliverables.generate") }}
          </AppButton>
        </div>
      </article>
    </div>

    <DrillSection />

    <HandoffSection />
  </div>
</template>

<style scoped>
.deliverables-page {
  max-width: var(--content-max);
  margin: 0 auto;
}

.deliverable-lead {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  margin-bottom: 18px;
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: color-mix(in srgb, var(--surface) 75%, transparent);
}

.deliverable-lead-icon {
  display: grid;
  flex-shrink: 0;
  width: 28px;
  height: 28px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-strong);
  place-items: center;
}

.deliverable-lead-art {
  display: block;
  flex-shrink: 0;
  width: 72px;
  height: 56px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface-soft);
  object-fit: cover;
}

.deliverable-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 9px;
}

.deliverable-tags .tag {
  display: inline-flex;
  padding: 3px 9px;
  border-radius: 999px;
  background: var(--surface-soft);
  color: var(--ink-soft);
  font-size: 11.5px;
}

.deliverable-lead p {
  margin: 2px 0 0;
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1.65;
}

.deliverable-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}

.deliverable-card-wide {
  grid-column: 1 / -1;
}

.deliverable-icon.is-report {
  background: var(--accent-soft);
  color: var(--accent);
}

.deliverable-icon.is-checklist {
  background: var(--sage-soft);
  color: var(--sage);
}

.deliverable-icon.is-legal {
  background: var(--amber-soft);
  color: var(--amber);
}

.deliverable-icon.is-toolkit {
  background: var(--info-soft);
  color: var(--info);
}

.deliverable-icon.is-handoff {
  background: var(--clay-soft);
  color: var(--clay);
}

.deliverable-card {
  display: flex;
  flex-direction: column;
  padding: clamp(20px, 2.2vw, 26px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  transition:
    border-color var(--fast) var(--ease),
    transform var(--fast) var(--ease);
}

.deliverable-card:hover {
  border-color: var(--accent);
  transform: translateY(-2px);
}

.deliverable-top {
  display: flex;
  align-items: center;
  gap: 12px;
}

.deliverable-icon {
  display: grid;
  flex-shrink: 0;
  width: 50px;
  height: 50px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--accent-soft);
  color: var(--accent);
  place-items: center;
}

.deliverable-index {
  color: var(--muted);
  font-family: var(--font-mono);
  font-size: 13px;
  letter-spacing: 0.08em;
}

.deliverable-top .status-pill {
  margin-left: auto;
}

.deliverable-card h2 {
  margin-top: 18px;
  font-size: 23px;
  line-height: 1.25;
}

.deliverable-desc {
  margin: 8px 0 0;
  color: var(--muted-strong);
  font-size: 14px;
  line-height: 1.65;
}

.deliverable-result {
  display: grid;
  gap: 8px;
  margin-top: 14px;
  padding: 12px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
  color: var(--ink-soft);
  font-size: 12px;
  word-break: break-all;
}

.deliverable-download {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--accent-strong);
  font-size: 13px;
  font-weight: 600;
  text-decoration: none;
}

.deliverable-download:hover {
  text-decoration: underline;
}

.deliverable-error {
  color: var(--danger) !important;
  font-size: 13px;
}

.deliverable-cancel {
  margin-top: 10px;
}

.deliverable-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: auto;
  padding-top: 18px;
}

.deliverable-meta {
  color: var(--muted);
  font-size: 12px;
  letter-spacing: 0.04em;
}

@media (max-width: 900px) {
  .deliverable-grid {
    grid-template-columns: 1fr;
  }
}
.deliverable-empty { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 14px; margin: 0 0 18px; padding: 16px 18px; border: 1px solid color-mix(in srgb, var(--accent) 32%, var(--line)); border-radius: var(--radius-md); background: var(--accent-soft); }
.deliverable-empty strong { display: block; margin-bottom: 4px; color: var(--ink); font-size: 15px; }
.deliverable-empty p { margin: 0; max-width: 640px; color: var(--ink-soft); font-size: 13.5px; line-height: 1.65; }
.deliverable-empty-actions { display: flex; flex-wrap: wrap; gap: 8px; }
@media (max-width: 640px) { .deliverable-empty { padding: 14px; } .deliverable-empty-actions { width: 100%; } }
</style>
