<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref } from "vue";
import { RouterLink } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import { platformClient } from "@/platform/client";
import type { DrillCheckId, DrillResult, DrillRun } from "@/platform/types";

const { t, locale } = useI18n();

const questions: Array<{ id: DrillCheckId; key: string }> = [
  { id: "found_package", key: "drills.q.foundPackage" },
  { id: "understood_steps", key: "drills.q.understoodSteps" },
  { id: "materials_ready", key: "drills.q.materialsReady" },
  { id: "reach_heir", key: "drills.q.reachHeir" },
  { id: "support_path", key: "drills.q.supportPath" },
  { id: "independent", key: "drills.q.independent" },
];

const loading = ref(true);
const loadError = ref("");
const runs = ref<DrillRun[]>([]);
const total = ref(0);

const open = ref(false);
const answers = reactive<Record<string, boolean | undefined>>({});
const blockers = ref("");
const suggestions = ref("");
const saving = ref(false);
const formError = ref("");
const startedAt = ref(0);
const now = ref(0);
let ticker: number | undefined;

const answered = computed(() => questions.filter((question) => answers[question.id] !== undefined).length);
const elapsed = computed(() => {
  const seconds = startedAt.value ? Math.max(0, Math.floor((now.value - startedAt.value) / 1000)) : 0;
  const minutes = Math.floor(seconds / 60).toString().padStart(2, "0");
  const rest = (seconds % 60).toString().padStart(2, "0");
  return `${minutes}:${rest}`;
});

const comparison = computed(() => {
  if (runs.value.length < 2) return "";
  const [latest, previous] = runs.value;
  const delta = latest.blockerCount - previous.blockerCount;
  if (delta < 0) return t("drills.compare.fewer", { count: Math.abs(delta) });
  if (delta > 0) return t("drills.compare.more", { count: delta });
  return t("drills.compare.same");
});

function toneFor(result: DrillResult): "ready" | "warn" | "danger" {
  if (result === "passed") return "ready";
  if (result === "partial") return "warn";
  return "danger";
}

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

async function load() {
  loading.value = true;
  loadError.value = "";
  try {
    const envelope = await platformClient.listDrills();
    if (!envelope.success || !envelope.data) {
      loadError.value = envelope.message || envelope.code;
      return;
    }
    runs.value = envelope.data.items;
    total.value = envelope.data.total;
  } catch (cause) {
    loadError.value = cause instanceof Error ? cause.message : t("deliverables.error");
  } finally {
    loading.value = false;
  }
}

function startDrill() {
  for (const question of questions) answers[question.id] = undefined;
  blockers.value = "";
  suggestions.value = "";
  formError.value = "";
  startedAt.value = Date.now();
  now.value = startedAt.value;
  open.value = true;
  if (ticker !== undefined) window.clearInterval(ticker);
  ticker = window.setInterval(() => {
    now.value = Date.now();
  }, 1000);
  window.setTimeout(() => {
    const title = document.getElementById("drill-title");
    if (title && typeof title.scrollIntoView === "function") {
      title.scrollIntoView({ behavior: "smooth", block: "start" });
    }
  }, 0);
}

function closeDrill() {
  open.value = false;
  if (ticker !== undefined) {
    window.clearInterval(ticker);
    ticker = undefined;
  }
}

function setAnswer(id: DrillCheckId, ok: boolean) {
  answers[id] = ok;
}

async function saveDrill() {
  if (answered.value < questions.length || saving.value) return;
  saving.value = true;
  formError.value = "";
  try {
    const envelope = await platformClient.recordDrill({
      checks: questions.map((question) => ({ id: question.id, ok: answers[question.id] === true })),
      blockers: blockers.value.trim(),
      suggestions: suggestions.value.trim(),
      durationSeconds: startedAt.value ? Math.max(0, Math.floor((Date.now() - startedAt.value) / 1000)) : 0,
      locale: locale.value === "en-US" ? "en-US" : "zh-CN",
    });
    if (!envelope.success || !envelope.data) {
      formError.value = envelope.message || envelope.code;
      return;
    }
    const saved = envelope.data;
    runs.value = [saved, ...runs.value.filter((run) => run.id !== saved.id)];
    total.value += 1;
    closeDrill();
  } catch (cause) {
    formError.value = cause instanceof Error ? cause.message : t("deliverables.error");
  } finally {
    saving.value = false;
  }
}

onMounted(() => {
  void load();
});

onUnmounted(() => {
  if (ticker !== undefined) window.clearInterval(ticker);
});
</script>

<template>
  <section id="drill" class="drill-section" aria-labelledby="drill-title">
    <div class="drill-head">
      <div>
        <span class="eyebrow">{{ t("drills.eyebrow") }}</span>
        <h2 id="drill-title">{{ t("drills.title") }}</h2>
        <p class="drill-sub">{{ t("drills.subtitle") }}</p>
      </div>
      <AppButton v-if="!open" variant="primary" size="sm" @click="startDrill">
        {{ runs.length ? t("drills.again") : t("drills.start") }}
      </AppButton>
    </div>

    <p class="drill-note">{{ t("drills.note") }}</p>

    <div v-if="open" class="drill-panel">
      <div class="drill-panel-top">
        <span class="mono">{{ t("drills.progress", { done: answered, total: questions.length }) }}</span>
        <span class="mono">{{ t("drills.elapsed", { time: elapsed }) }}</span>
      </div>

      <ol class="drill-questions">
        <li v-for="(question, index) in questions" :key="question.id" class="drill-question">
          <div class="drill-question-copy">
            <span class="drill-index mono">{{ String(index + 1).padStart(2, "0") }}</span>
            <span>{{ t(question.key) }}</span>
          </div>
          <div class="drill-choices" role="group" :aria-label="t(question.key)">
            <button
              type="button"
              class="drill-choice"
              :class="{ active: answers[question.id] === true }"
              :aria-pressed="answers[question.id] === true"
              @click="setAnswer(question.id, true)"
            >
              {{ t("drills.yes") }}
            </button>
            <button
              type="button"
              class="drill-choice"
              :class="{ active: answers[question.id] === false }"
              :aria-pressed="answers[question.id] === false"
              @click="setAnswer(question.id, false)"
            >
              {{ t("drills.no") }}
            </button>
          </div>
        </li>
      </ol>

      <label class="drill-field">
        <span>{{ t("drills.blockers") }}</span>
        <textarea v-model="blockers" rows="2" maxlength="1000" :placeholder="t('drills.blockersPlaceholder')" />
      </label>
      <label class="drill-field">
        <span>{{ t("drills.suggestions") }}</span>
        <textarea v-model="suggestions" rows="2" maxlength="1000" :placeholder="t('drills.suggestionsPlaceholder')" />
      </label>

      <p v-if="formError" class="drill-error" role="alert">{{ formError }}</p>
      <div class="drill-actions">
        <AppButton variant="primary" size="sm" :disabled="answered < questions.length || saving" @click="saveDrill">
          {{ saving ? t("drills.saving") : t("drills.save") }}
        </AppButton>
        <AppButton size="sm" :disabled="saving" @click="closeDrill">{{ t("common.cancel") }}</AppButton>
      </div>
    </div>

    <p v-if="loadError" class="drill-error" role="alert">
      {{ loadError }}
      <button type="button" class="drill-retry" @click="load">{{ t("drills.retry") }}</button>
    </p>
    <p v-else-if="loading" class="drill-empty">{{ t("drills.loading") }}</p>
    <p v-else-if="!runs.length && !open" class="drill-empty">{{ t("drills.empty") }}</p>

    <div v-if="runs.length" class="drill-history">
      <div class="drill-history-head">
        <h3>{{ t("drills.history") }}</h3>
        <span class="mono">{{ t("drills.count", { total }) }}</span>
      </div>
      <p v-if="comparison" class="drill-compare">{{ comparison }}</p>
      <ol class="drill-run-list">
        <li v-for="run in runs" :key="run.id" class="drill-run">
          <div class="drill-run-head">
            <StatusPill :tone="toneFor(run.result)" :label="t(`drills.result.${run.result}`)" />
            <span class="mono drill-run-time">{{ formatTime(run.finishedAt) }}</span>
            <span class="drill-run-meta">{{ t("drills.run.meta", { platforms: run.platformCount, blockers: run.blockerCount }) }}</span>
            <span v-if="!run.planComplete" class="drill-run-flag">
              {{ t("drills.incomplete") }}
              <RouterLink class="drill-run-fix" to="/planning">{{ t("drills.planFix") }}</RouterLink>
            </span>
          </div>
          <p v-if="run.blockers" class="drill-run-text"><strong>{{ t("drills.blockers") }}</strong>{{ run.blockers }}</p>
          <p v-if="run.suggestions" class="drill-run-text"><strong>{{ t("drills.suggestions") }}</strong>{{ run.suggestions }}</p>
        </li>
      </ol>
    </div>
  </section>
</template>

<style scoped>
.drill-section {
  margin-top: 26px;
  padding: 22px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  scroll-margin-top: 20px;
}

.drill-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}

.drill-head h2 {
  margin: 4px 0 0;
  font-size: 24px;
}

.drill-sub {
  margin: 6px 0 0;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.7;
}

.drill-note {
  margin: 10px 0 0;
  color: var(--muted);
  font-size: 10px;
  line-height: 1.6;
}

.drill-panel {
  margin-top: 16px;
  padding: 16px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.drill-panel-top,
.drill-history-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  color: var(--muted);
  font-size: 10px;
}

.drill-questions {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin: 12px 0 0;
  padding: 0;
  list-style: none;
}

.drill-question {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  padding: 10px 0;
  border-top: 1px solid var(--line);
}

.drill-question-copy {
  display: flex;
  gap: 10px;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.6;
}

.drill-index {
  color: var(--muted);
  font-size: 10px;
}

.drill-choices {
  display: inline-flex;
  flex-shrink: 0;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
}

.drill-choice {
  min-height: 30px;
  padding: 0 13px;
  border: 0;
  background: transparent;
  color: var(--muted);
  font-size: 11px;
  cursor: pointer;
  transition: background var(--fast) var(--ease), color var(--fast) var(--ease);
}

.drill-choice[aria-pressed="true"] {
  background: var(--accent);
  color: var(--surface);
}

.drill-choice:focus-visible {
  outline: 2px solid var(--accent-strong);
  outline-offset: -2px;
}

.drill-field {
  display: flex;
  flex-direction: column;
  gap: 5px;
  margin-top: 12px;
  color: var(--ink-soft);
  font-size: 11px;
}

.drill-field textarea {
  width: 100%;
  padding: 9px 10px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  font-size: 12px;
  line-height: 1.6;
  resize: vertical;
}

.drill-actions {
  display: flex;
  gap: 8px;
  margin-top: 14px;
}

.drill-error {
  margin: 10px 0 0;
  color: var(--danger, #b33a3a);
  font-size: 11px;
}

.drill-retry {
  border: 0;
  background: none;
  color: var(--accent-strong);
  font: inherit;
  text-decoration: underline;
  cursor: pointer;
}

.drill-empty {
  margin: 14px 0 0;
  color: var(--muted);
  font-size: 12px;
}

.drill-history {
  margin-top: 18px;
  padding-top: 16px;
  border-top: 1px solid var(--line);
}

.drill-history-head h3 {
  margin: 0;
  font-size: 17px;
}

.drill-compare {
  margin: 8px 0 0;
  color: var(--accent-strong);
  font-size: 11px;
}

.drill-run-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin: 10px 0 0;
  padding: 0;
  list-style: none;
}

.drill-run {
  padding: 12px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.drill-run-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
}

.drill-run-time {
  color: var(--muted);
  font-size: 10px;
}

.drill-run-meta {
  color: var(--ink-soft);
  font-size: 11px;
}

.drill-run-flag {
  padding: 2px 8px;
  border: 1px dashed var(--line);
  border-radius: 999px;
  color: var(--muted);
  font-size: 10px;
}

.drill-run-fix {
  margin-left: 6px;
  color: var(--accent-strong);
  text-decoration: underline;
}

.drill-run-text {
  margin: 8px 0 0;
  color: var(--ink-soft);
  font-size: 11px;
  line-height: 1.6;
}

.drill-run-text strong {
  margin-right: 6px;
  color: var(--muted);
  font-weight: 600;
}

@media (max-width: 780px) {
  .drill-head,
  .drill-question {
    flex-direction: column;
    align-items: flex-start;
  }

  .drill-choices {
    align-self: stretch;
  }

  .drill-choice {
    flex: 1;
  }
}
</style>