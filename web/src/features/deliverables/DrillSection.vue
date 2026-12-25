<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref } from "vue";
import { RouterLink } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import { platformClient } from "@/platform/client";
import type { DrillCheckId, DrillResult, DrillRun, DrillScenario } from "@/platform/types";

const { t, locale } = useI18n();

const questions: Array<{ id: DrillCheckId; key: string }> = [
  { id: "found_package", key: "drills.q.foundPackage" },
  { id: "understood_steps", key: "drills.q.understoodSteps" },
  { id: "materials_ready", key: "drills.q.materialsReady" },
  { id: "reach_heir", key: "drills.q.reachHeir" },
  { id: "support_path", key: "drills.q.supportPath" },
  { id: "independent", key: "drills.q.independent" },
];

const scenarios: Array<{ id: DrillScenario; titleKey: string; descKey: string; taskKeys: string[] }> = [
  {
    id: "phone_unreachable",
    titleKey: "drills.scene.phoneUnreachable.title",
    descKey: "drills.scene.phoneUnreachable.desc",
    taskKeys: [
      "drills.scene.phoneUnreachable.task1",
      "drills.scene.phoneUnreachable.task2",
      "drills.scene.phoneUnreachable.task3",
    ],
  },
  {
    id: "hospital",
    titleKey: "drills.scene.hospital.title",
    descKey: "drills.scene.hospital.desc",
    taskKeys: ["drills.scene.hospital.task1", "drills.scene.hospital.task2", "drills.scene.hospital.task3"],
  },
  {
    id: "first_day",
    titleKey: "drills.scene.firstDay.title",
    descKey: "drills.scene.firstDay.desc",
    taskKeys: ["drills.scene.firstDay.task1", "drills.scene.firstDay.task2", "drills.scene.firstDay.task3"],
  },
  {
    id: "general",
    titleKey: "drills.scene.general.title",
    descKey: "drills.scene.general.desc",
    taskKeys: ["drills.scene.general.task1", "drills.scene.general.task2", "drills.scene.general.task3"],
  },
];

const loading = ref(true);
const loadError = ref("");
const runs = ref<DrillRun[]>([]);
const total = ref(0);

const open = ref(false);
const selectedScenario = ref<DrillScenario>("phone_unreachable");
const activeScenario = computed(
  () => scenarios.find((scene) => scene.id === selectedScenario.value) ?? scenarios[0],
);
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

const passedCount = computed(() => runs.value.filter((run) => run.result === "passed").length);
const passRate = computed(() => {
  if (!runs.value.length) return 0;
  return Math.round((passedCount.value / runs.value.length) * 100);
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

function scenarioLabel(id: string): string {
  const scene = scenarios.find((item) => item.id === id);
  return scene ? t(scene.titleKey) : t("drills.scene.general.title");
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
      scenario: selectedScenario.value,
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

    <div v-if="runs.length && !loading" class="drill-stats">
      <div class="drill-stat">
        <span>{{ t("drills.stat.total") }}</span>
        <strong>{{ total }}</strong>
      </div>
      <div class="drill-stat">
        <span>{{ t("drills.stat.passed") }}</span>
        <strong>{{ passedCount }}</strong>
      </div>
      <div class="drill-stat drill-stat-bar">
        <div class="drill-stat-bar-head">
          <span>{{ t("drills.stat.rate") }}</span>
          <strong>{{ passRate }}%</strong>
        </div>
        <div class="drill-stat-track" aria-hidden="true">
          <span :style="{ width: `${Math.max(4, passRate)}%` }" />
        </div>
      </div>
    </div>

    <div v-if="open" class="drill-panel">
      <div class="drill-panel-top">
        <span class="mono">{{ t("drills.progress", { done: answered, total: questions.length }) }}</span>
        <span class="mono">{{ t("drills.elapsed", { time: elapsed }) }}</span>
      </div>

      <fieldset class="drill-scenes">
        <legend>{{ t("drills.scene.legend") }}</legend>
        <div class="drill-scene-grid">
          <button
            v-for="scene in scenarios"
            :key="scene.id"
            type="button"
            class="drill-scene"
            :class="{ active: selectedScenario === scene.id }"
            :aria-pressed="selectedScenario === scene.id"
            @click="selectedScenario = scene.id"
          >
            <strong>{{ t(scene.titleKey) }}</strong>
            <span>{{ t(scene.descKey) }}</span>
          </button>
        </div>
      </fieldset>

      <div class="drill-mission">
        <span class="eyebrow">{{ t("drills.mission") }} · {{ t(activeScenario.titleKey) }}</span>
        <p>{{ t("drills.missionLead") }}</p>
        <ol>
          <li v-for="taskKey in activeScenario.taskKeys" :key="taskKey">{{ t(taskKey) }}</li>
        </ol>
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
            <span class="drill-run-scene">{{ scenarioLabel(run.scenario) }}</span>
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
  margin-top: 22px;
  padding: clamp(22px, 2.6vw, 30px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  scroll-margin-top: 20px;
}

.drill-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 18px;
}

.drill-head h2 {
  margin: 8px 0 0;
  font-size: clamp(24px, 2.6vw, 30px);
  line-height: 1.2;
}

.drill-sub {
  max-width: 720px;
  margin: 12px 0 0;
  color: var(--ink-soft);
  font-size: 15px;
  line-height: 1.7;
}

.drill-note {
  margin: 8px 0 0;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.65;
}

.drill-stats {
  display: grid;
  grid-template-columns: 0.8fr 0.8fr 1.6fr;
  gap: 12px;
  margin-top: 20px;
}

.drill-stat {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.drill-stat span {
  color: var(--muted-strong);
  font-size: 13px;
}

.drill-stat strong {
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 28px;
  font-weight: 500;
  line-height: 1.1;
}

.drill-stat-bar-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 10px;
}

.drill-stat-track {
  height: 10px;
  margin-top: 10px;
  overflow: hidden;
  border-radius: 999px;
  background: var(--surface-strong);
}

.drill-stat-track span {
  display: block;
  height: 100%;
  border-radius: 999px;
  background: linear-gradient(90deg, var(--accent), var(--clay));
}

.drill-panel {
  margin-top: 18px;
  padding: 18px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.drill-panel-top,
.drill-history-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  color: var(--muted);
  font-size: 13px;
}

.drill-scenes {
  margin: 14px 0 0;
  padding: 0;
  border: 0;
}

.drill-scenes legend {
  margin-bottom: 8px;
  color: var(--ink-soft);
  font-size: 14px;
  font-weight: 600;
}

.drill-scene-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.drill-scene {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 12px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: border-color var(--fast) var(--ease), background var(--fast) var(--ease);
}

.drill-scene strong {
  font-size: 15px;
}

.drill-scene span {
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.5;
}

.drill-scene.active {
  border-color: var(--accent);
  background: var(--accent-soft);
  box-shadow: inset 0 0 0 1px var(--accent);
}

.drill-scene:focus-visible {
  outline: 2px solid var(--accent-strong);
  outline-offset: 2px;
}

.drill-mission {
  margin-top: 12px;
  padding: 14px 16px;
  border-left: 3px solid var(--accent);
  border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
  background: var(--surface);
}

.drill-mission p {
  margin: 8px 0 0;
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1.65;
}

.drill-mission ol {
  margin: 8px 0 0;
  padding-left: 20px;
  color: var(--ink);
  font-size: 14px;
  line-height: 1.7;
}

.drill-run-scene {
  padding: 3px 10px;
  border-radius: 999px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-size: 12px;
  font-weight: 600;
}

.drill-questions {
  display: flex;
  flex-direction: column;
  margin: 12px 0 0;
  padding: 0;
  list-style: none;
}

.drill-question {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 13px 0;
  border-top: 1px solid var(--line);
}

.drill-question-copy {
  display: flex;
  gap: 12px;
  color: var(--ink);
  font-size: 14px;
  line-height: 1.55;
}

.drill-index {
  color: var(--muted);
  font-size: 12px;
}

.drill-choices {
  display: inline-flex;
  flex-shrink: 0;
  overflow: hidden;
  border: 1px solid var(--line-strong);
  border-radius: 999px;
  background: var(--surface);
}

.drill-choice {
  min-height: 34px;
  padding: 0 16px;
  border: 0;
  background: transparent;
  color: var(--muted-strong);
  font-size: 13px;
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
  gap: 6px;
  margin-top: 14px;
  color: var(--ink-soft);
  font-size: 13px;
}

.drill-field textarea {
  width: 100%;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  font-size: 14px;
  line-height: 1.6;
  resize: vertical;
}

.drill-actions {
  display: flex;
  gap: 8px;
  margin-top: 16px;
}

.drill-error {
  margin: 12px 0 0;
  color: var(--danger);
  font-size: 13px;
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
  margin: 16px 0 0;
  color: var(--muted);
  font-size: 14px;
}

.drill-history {
  margin-top: 20px;
  padding-top: 20px;
  border-top: 1px solid var(--line);
}

.drill-history-head h3 {
  margin: 0;
  font-size: 20px;
}

.drill-compare {
  margin: 8px 0 0;
  color: var(--accent-strong);
  font-size: 14px;
  font-weight: 600;
}

.drill-run-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
  margin: 14px 0 0;
  padding: 0;
  list-style: none;
}

.drill-run {
  padding: 16px 18px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.drill-run-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 12px;
}

.drill-run-time {
  color: var(--muted);
  font-size: 13px;
}

.drill-run-meta {
  color: var(--ink-soft);
  font-size: 13px;
}

.drill-run-flag {
  display: inline-flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  padding: 3px 10px;
  border: 1px dashed var(--line-strong);
  border-radius: 999px;
  color: var(--muted-strong);
  font-size: 12px;
}

.drill-run-fix {
  color: var(--accent-strong);
  font-weight: 600;
  text-decoration: underline;
}

.drill-run-text {
  margin: 10px 0 0;
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1.65;
}

.drill-run-text strong {
  margin-right: 8px;
  color: var(--muted-strong);
  font-weight: 600;
}

@media (max-width: 780px) {
  .drill-head,
  .drill-question {
    flex-direction: column;
    align-items: flex-start;
  }

  .drill-stats {
    grid-template-columns: 1fr 1fr;
  }

  .drill-stat-bar {
    grid-column: 1 / -1;
  }

  .drill-choices {
    align-self: stretch;
  }

  .drill-scene-grid {
    grid-template-columns: 1fr;
  }

  .drill-choice {
    flex: 1;
  }
}
</style>
