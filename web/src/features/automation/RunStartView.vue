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

type RunStepTemplate = { id: string; labelKey: string; steps: Array<{ tool: string; args: Record<string, unknown> }> };
const STEP_TEMPLATES: RunStepTemplate[] = [
  { id: "overview", labelKey: "runs.start.templateOverview", steps: [{ tool: "overview.get", args: {} }] },
  { id: "assets", labelKey: "runs.start.templateAssets", steps: [{ tool: "assets.list", args: {} }] },
  { id: "plan", labelKey: "runs.start.templatePlan", steps: [{ tool: "plan.get", args: {} }] },
  { id: "audit", labelKey: "runs.start.templateAudit", steps: [{ tool: "audit.list", args: {} }] },
];
function templateJson(template: RunStepTemplate): string {
  return JSON.stringify(template.steps, null, 2);
}

const router = useRouter();
const { t, locale } = useI18n();
const task = ref("");
const stepsText = ref(templateJson(STEP_TEMPLATES[0]));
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

const parsedSteps = computed<Array<{ tool: string; args: Record<string, unknown> }>>(() => {
  try {
    const value: unknown = JSON.parse(stepsText.value);
    if (!Array.isArray(value)) return [];
    return value.filter(
      (step): step is { tool: string; args: Record<string, unknown> } =>
        Boolean(step) && typeof step === "object" && typeof (step as { tool?: unknown }).tool === "string",
    );
  } catch {
    return [];
  }
});
const stepToolList = computed(() => parsedSteps.value.map((step) => step.tool).filter(Boolean));

function applyTemplate(template: RunStepTemplate) {
  task.value = t(template.labelKey);
  stepsText.value = templateJson(template);
  invalidatePlan();
  error.value = "";
}
function isTemplateActive(template: RunStepTemplate): boolean {
  return task.value.trim() === t(template.labelKey) && stepsText.value.trim() === templateJson(template);
}
function formatSteps() {
  error.value = "";
  try {
    const value: unknown = JSON.parse(stepsText.value);
    if (!Array.isArray(value)) {
      error.value = t("runs.start.stepsArray");
      return;
    }
    stepsText.value = JSON.stringify(value, null, 2);
    invalidatePlan();
  } catch {
    error.value = t("runs.start.stepsInvalid");
  }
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
        <div class="run-presets">
          <span class="run-field-label">{{ t("runs.start.templates") }}</span>
          <div class="run-preset-list">
            <button
              v-for="template in STEP_TEMPLATES"
              :key="template.id"
              type="button"
              class="run-preset-chip"
              :class="{ 'is-active': isTemplateActive(template) }"
              :aria-pressed="isTemplateActive(template)"
              @click="applyTemplate(template)"
            >
              {{ t(template.labelKey) }}
            </button>
          </div>
        </div>
        <label>
          <span>{{ t("runs.start.task") }}</span>
          <input v-model="task" type="text" maxlength="200" :placeholder="t('runs.start.taskPlaceholder')" @input="invalidatePlan" />
        </label>
        <label>
          <span class="run-step-head">
            <span>{{ t("runs.start.steps") }}</span>
            <button type="button" class="run-format-btn" @click="formatSteps">{{ t("runs.start.format") }}</button>
          </span>
          <textarea v-model="stepsText" rows="7" spellcheck="false" wrap="soft" @input="invalidatePlan" />
        </label>
        <p v-if="stepToolList.length" class="run-step-preview">
          {{ t("runs.start.preview", { count: stepToolList.length, tools: stepToolList.join(" → ") }) }}
        </p>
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
.run-start-page { width: 100%; max-width: 760px; margin: 0 auto; min-width: 0; overflow-x: clip; }
.run-form { display: grid; grid-template-columns: minmax(0, 1fr); gap: 14px; width: 100%; max-width: 100%; min-width: 0; }
.run-form label { display: grid; grid-template-columns: minmax(0, 1fr); gap: 7px; width: 100%; min-width: 0; }
.run-field-label, .run-form label > span { color: var(--muted-strong); font-size: 13.5px; font-weight: 600; }
.run-presets { display: grid; gap: 8px; min-width: 0; }
.run-preset-list { display: flex; flex-wrap: wrap; gap: 7px; }
.run-preset-chip { min-height: 36px; max-width: 100%; padding: 6px 12px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface-soft); color: var(--ink-soft); font: inherit; font-size: 13px; font-weight: 600; line-height: 1.3; text-align: center; white-space: normal; cursor: pointer; }
.run-preset-chip:hover { border-color: var(--accent); color: var(--accent-strong); }
.run-preset-chip.is-active { border-color: var(--accent); background: var(--accent-soft); color: var(--accent-strong); }
.run-preset-chip:focus-visible, .run-format-btn:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.run-step-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
.run-format-btn { min-height: 30px; padding: 0 9px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface); color: var(--accent-strong); font: inherit; font-size: 12px; font-weight: 600; cursor: pointer; }
.run-format-btn:hover { border-color: var(--accent); background: var(--accent-soft); }
.run-form input, .run-form textarea { display: block; width: 100%; min-width: 0; max-width: 100%; box-sizing: border-box; min-height: 46px; padding: 11px 13px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--surface-soft); color: var(--ink); font: inherit; font-size: 14.5px; line-height: 1.6; }
.run-form textarea { resize: vertical; overflow-x: hidden; white-space: pre-wrap; overflow-wrap: anywhere; font-family: var(--font-mono); line-height: 1.55; }
.run-step-preview { margin: -4px 0 0; padding: 8px 10px; border: 1px dashed color-mix(in srgb, var(--accent) 32%, var(--line)); border-radius: var(--radius-sm); color: var(--accent-strong); font-size: 12.5px; line-height: 1.55; overflow-wrap: anywhere; }
.run-hint { margin: 0; color: var(--muted-strong); font-size: 13.5px; line-height: 1.6; }
.run-plan-model { margin: 0; color: var(--muted); font-size: 12.5px; overflow-wrap: anywhere; }
.run-error { padding: 9px 11px; border: 1px solid var(--line); border-radius: var(--radius-sm); color: var(--danger, #b42318); font-size: 14px; overflow-wrap: anywhere; }
.run-actions { display: flex; flex-wrap: wrap; gap: 9px; }
@media (max-width: 560px) {
  .run-preset-list { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .run-preset-chip { width: 100%; min-height: 40px; padding: 7px 8px; border-radius: 12px; font-size: 12.5px; }
  .run-actions { flex-direction: column; align-items: stretch; }
  .run-actions :deep(.app-button) { width: 100%; min-height: 44px; }
}
</style>
