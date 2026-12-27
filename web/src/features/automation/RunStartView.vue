<script setup lang="ts">
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import SectionCard from "@/shared/ui/SectionCard.vue";
import { useI18n } from "@/platform/i18n";
import { platformClient } from "@/platform/client";
import type { RunPlanUsage } from "@/platform/types";

const router = useRouter();
const { t, locale } = useI18n();
const task = ref("");
const stepsText = ref('[\n  { "tool": "app.overview", "args": {} }\n]');
const submitting = ref(false);
const planning = ref(false);
const planModel = ref("");
const planId = ref("");
const planUsage = ref<RunPlanUsage | null>(null);
const error = ref("");

function invalidatePlan() {
  planId.value = "";
  planUsage.value = null;
  planModel.value = "";
}

function formatTokens(value: number): string {
  return new Intl.NumberFormat(locale.value).format(value);
}

function formatCny(micros: number): string {
  return `¥${(micros / 1_000_000).toFixed(6)}`;
}

const planUsageLabel = computed(() => {
  const usage = planUsage.value;
  if (!usage) return "";
  const tokens = t("runs.start.planUsage", {
    input: formatTokens(usage.tokensIn),
    output: formatTokens(usage.tokensOut),
  });
  return usage.priced ? `${tokens} · ${formatCny(usage.costMicros)}` : `${tokens} · ${t("runs.start.costUnknown")}`;
});

async function generatePlan() {
  error.value = "";
  planModel.value = "";
  if (!task.value.trim()) {
    error.value = t("runs.start.taskRequired");
    return;
  }
  planning.value = true;
  try {
    const envelope = await platformClient.planRun(task.value.trim());
    if (!envelope.success || !envelope.data) {
      error.value = envelope.code === "UNSUPPORTED" ? t("runs.start.plannerMissing") : envelope.message || envelope.code;
      return;
    }
    stepsText.value = JSON.stringify(envelope.data.steps, null, 2);
    planModel.value = envelope.data.model;
    planId.value = envelope.data.planId;
    planUsage.value = envelope.data.usage;
  } finally {
    planning.value = false;
  }
}

async function submit() {
  error.value = "";
  let parsed: unknown;
  try {
    parsed = JSON.parse(stepsText.value);
  } catch {
    error.value = t("runs.start.stepsInvalid");
    return;
  }
  if (!Array.isArray(parsed)) {
    error.value = t("runs.start.stepsArray");
    return;
  }
  const steps = parsed as Array<{ tool: string; args: Record<string, unknown> }>;
  if (!task.value.trim()) {
    error.value = t("runs.start.taskRequired");
    return;
  }
  submitting.value = true;
  try {
    const envelope = await platformClient.startRun(task.value.trim(), steps, 20, 5, planId.value);
    if (!envelope.success || !envelope.data) {
      error.value = envelope.code === "AUTH_REQUIRED" ? t("runs.start.tokenRequired") : envelope.message || envelope.code;
      return;
    }
    if (envelope.data.status === "waiting_approval") {
      router.push({ path: "/automation", query: { tab: "approvals" } });
    } else {
      router.push(`/automation/runs/${envelope.data.id}`);
    }
  } finally {
    submitting.value = false;
  }
}
</script>

<template>
  <div class="run-start-page">
    <PageHeader :eyebrow="t('runs.eyebrow')" :title="t('runs.start.title')" :description="t('runs.start.subtitle')">
      <template #actions>
        <AppButton variant="secondary" size="sm" @click="router.push('/automation')">
          <AppIcon name="arrow-right" :size="14" class="back-arrow" />
          {{ t("runs.detail.back") }}
        </AppButton>
      </template>
    </PageHeader>

    <SectionCard :title="t('runs.start.formTitle')" :subtitle="t('runs.start.formSubtitle')">
      <div class="run-form">
        <label>
          <span>{{ t("runs.start.task") }}</span>
          <input v-model="task" type="text" maxlength="200" :placeholder="t('runs.start.taskPlaceholder')" @input="invalidatePlan" />
        </label>
        <label>
          <span>{{ t("runs.start.steps") }}</span>
          <textarea v-model="stepsText" rows="9" spellcheck="false" @input="invalidatePlan" />
        </label>
        <p class="run-hint">{{ t("runs.start.hint") }}</p>
        <p v-if="planModel" class="run-plan-model mono">{{ t("runs.start.planModel", { model: planModel }) }}</p>
        <p v-if="planUsageLabel" class="run-plan-model mono">{{ planUsageLabel }}</p>
        <div v-if="error" class="run-error" role="alert">{{ error }}</div>
        <div class="run-actions">
          <AppButton variant="primary" :disabled="submitting || planning" @click="submit">
            {{ submitting ? t("runs.start.submitting") : t("runs.start.submit") }}
            <AppIcon name="arrow-right" :size="14" />
          </AppButton>
          <AppButton variant="secondary" :disabled="submitting || planning" @click="generatePlan">
            {{ planning ? t("runs.start.planning") : t("runs.start.plan") }}
          </AppButton>
          <AppButton variant="ghost" @click="router.push({ path: '/automation', query: { tab: 'tools' } })">{{ t("runs.start.tools") }}</AppButton>
        </div>
      </div>
    </SectionCard>
  </div>
</template>

<style scoped>
.back-arrow { transform: rotate(180deg); }
.run-start-page { max-width: 760px; margin: 0 auto; min-width: 0; }
.run-form { display: grid; gap: 14px; min-width: 0; }
.run-form label { display: grid; gap: 7px; min-width: 0; }
.run-form label > span { color: var(--muted-strong); font-size: 13.5px; font-weight: 600; }
.run-form input, .run-form textarea { width: 100%; min-width: 0; max-width: 100%; box-sizing: border-box; min-height: 46px; padding: 11px 13px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--surface-soft); color: var(--ink); font: inherit; font-size: 14.5px; line-height: 1.6; }
.run-form textarea { resize: vertical; font-family: var(--font-mono); line-height: 1.55; }
.run-hint { margin: 0; color: var(--muted-strong); font-size: 13.5px; line-height: 1.6; }
.run-plan-model { margin: 0; color: var(--muted); font-size: 12.5px; overflow-wrap: anywhere; }
.run-error { padding: 9px 11px; border: 1px solid var(--line); border-radius: var(--radius-sm); color: var(--danger, #b42318); font-size: 14px; overflow-wrap: anywhere; }
.run-actions { display: flex; flex-wrap: wrap; gap: 9px; }
</style>
