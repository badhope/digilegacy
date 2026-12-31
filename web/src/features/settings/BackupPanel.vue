<script setup lang="ts">
import { computed, ref, watch } from "vue";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import SectionCard from "@/shared/ui/SectionCard.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import { formatDateTime } from "@/shared/format";
import { platformClient } from "@/platform/client";
import { saveBlob } from "@/platform/download";
import { useResource } from "@/platform/useResource";
import type { Checkpoint, CheckpointRestore } from "@/platform/types";
import { loadCheckpoints } from "./api";

const { t, locale } = useI18n();
const { data, loading, error, reload } = useResource(loadCheckpoints);
const items = computed<Checkpoint[]>(() => data.value?.items ?? []);
const label = ref("");
const importInput = ref<HTMLInputElement | null>(null);
const creating = ref(false);
const busyId = ref("");
const verifyResult = ref<{ id: string; verified: boolean } | null>(null);
const drillResult = ref<{ id: string; ok: boolean; detail: string } | null>(null);
const restoreTargetId = ref("");
const scheduled = ref<CheckpointRestore | null>(null);
const notice = ref("");
const actionError = ref("");
const importPackage = ref<{ fileName: string; manifest: Record<string, unknown>; databaseBase64: string } | null>(null);
const importing = ref(false);

watch(
  data,
  (page) => {
    const pending = page?.pendingRestore;
    if (pending && pending.restartRequired) scheduled.value = pending;
  },
  { immediate: true },
);

const latest = computed(() => items.value[0] ?? null);
const totalSize = computed(() => items.value.reduce((sum, item) => sum + item.size, 0));

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function clearFeedback() {
  notice.value = "";
  actionError.value = "";
}

function errorText(code: string, fallback: string): string {
  if (code === "AUTH_REQUIRED") return t("assets.create.tokenRequired");
  return fallback || code;
}

async function createCheckpoint() {
  if (!label.value.trim()) return;
  clearFeedback();
  verifyResult.value = null;
  drillResult.value = null;
  restoreTargetId.value = "";
  creating.value = true;
  try {
    const envelope = await platformClient.createCheckpoint(label.value.trim());
    if (!envelope.success || !envelope.data) {
      actionError.value = errorText(envelope.code, envelope.message);
      return;
    }
    data.value = { items: [envelope.data, ...items.value], total: items.value.length + 1 };
    label.value = "";
    notice.value = t("backup.created", { label: envelope.data.label });
  } finally {
    creating.value = false;
  }
}

async function verifyCheckpoint(item: Checkpoint) {
  clearFeedback();
  drillResult.value = null;
  restoreTargetId.value = "";
  busyId.value = item.id;
  try {
    const envelope = await platformClient.verifyCheckpoint(item.id);
    if (!envelope.success || !envelope.data) {
      actionError.value = errorText(envelope.code, envelope.message);
      return;
    }
    verifyResult.value = { id: item.id, verified: envelope.data.verified };
    if (envelope.data.verified) notice.value = t("backup.verified", { label: item.label });
  } finally {
    busyId.value = "";
  }
}

async function drillCheckpoint(item: Checkpoint) {
  clearFeedback();
  verifyResult.value = null;
  restoreTargetId.value = "";
  busyId.value = item.id;
  try {
    const envelope = await platformClient.drillCheckpoint(item.id);
    if (!envelope.success || !envelope.data) {
      actionError.value = errorText(envelope.code, envelope.message);
      return;
    }
    const data = envelope.data;
    drillResult.value = {
      id: item.id,
      ok: data.ok,
      detail: t("backup.drillDetail", {
        integrity: data.integrity,
        schema: data.schemaVersion,
        tables: data.tables,
        audit: data.auditChecked,
        head: data.auditHead ? `${data.auditHead.slice(0, 12)}…` : "—",
      }),
    };
    if (data.ok) notice.value = t("backup.drilled", { label: item.label });
    else actionError.value = t("backup.drillFail");
  } finally {
    busyId.value = "";
  }
}

async function exportCheckpoint(item: Checkpoint) {
  clearFeedback();
  verifyResult.value = null;
  restoreTargetId.value = "";
  busyId.value = item.id;
  try {
    const envelope = await platformClient.exportCheckpoint(item.id);
    if (!envelope.success || !envelope.data) {
      actionError.value = errorText(envelope.code, envelope.message);
      return;
    }
    const blob = new Blob([JSON.stringify(envelope.data, null, 2)], { type: "application/json" });
    saveBlob(blob, envelope.data.fileName || `digilegacy-${item.id}.backup.json`);
    notice.value = t("backup.exported", { name: envelope.data.fileName });
  } catch (cause) {
    actionError.value = cause instanceof Error ? cause.message : t("backup.failed");
  } finally {
    busyId.value = "";
  }
}

function onImportFile(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  clearFeedback();
  verifyResult.value = null;
  restoreTargetId.value = "";
  importPackage.value = null;
  file
    .text()
    .then((text) => {
      try {
        const parsed = JSON.parse(text) as Record<string, unknown>;
        if (
          !parsed ||
          typeof parsed !== "object" ||
          typeof parsed.databaseBase64 !== "string" ||
          !parsed.databaseBase64.trim() ||
          !parsed.manifest ||
          typeof parsed.manifest !== "object"
        ) {
          throw new Error("invalid backup package");
        }
        importPackage.value = {
          fileName: file.name,
          manifest: parsed.manifest as Record<string, unknown>,
          databaseBase64: parsed.databaseBase64,
        };
      } catch {
        actionError.value = t("backup.importInvalid");
      }
    })
    .catch(() => {
      actionError.value = t("backup.importInvalid");
    });
}

async function confirmImport() {
  if (!importPackage.value) return;
  clearFeedback();
  importing.value = true;
  const pkg = importPackage.value;
  try {
    const envelope = await platformClient.importCheckpoint({
      fileName: pkg.fileName,
      manifest: pkg.manifest,
      databaseBase64: pkg.databaseBase64,
    });
    if (!envelope.success || !envelope.data) {
      actionError.value = errorText(envelope.code, envelope.message);
      return;
    }
    scheduled.value = envelope.data;
    importPackage.value = null;
    notice.value = t("backup.imported", { label: envelope.data.label });
    await reload();
  } finally {
    importing.value = false;
  }
}

async function confirmRestore(item: Checkpoint) {
  clearFeedback();
  busyId.value = item.id;
  try {
    const envelope = await platformClient.restoreCheckpoint(item.id);
    if (!envelope.success || !envelope.data) {
      actionError.value = errorText(envelope.code, envelope.message);
      return;
    }
    scheduled.value = envelope.data;
    restoreTargetId.value = "";
  } finally {
    busyId.value = "";
  }
}
</script>

<template>
  <SectionCard :title="t('backup.title')" :subtitle="t('backup.subtitle')">
    <template #action>
      <StatusPill
        :tone="scheduled ? 'warn' : 'ready'"
        :label="scheduled ? t('backup.restartPending') : t('backup.ready')"
      />
    </template>

    <div v-if="scheduled" class="backup-banner" role="status">
      <div class="backup-banner-mark" aria-hidden="true">
        <AppIcon name="refresh" :size="18" />
      </div>
      <div>
        <strong>{{ t("backup.restartPending") }}</strong>
        <p>{{ t("backup.restartBody", { label: scheduled.label }) }}</p>
      </div>
    </div>

    <div class="backup-create">
      <label class="backup-label" for="checkpoint-label">{{ t("backup.labelField") }}</label>
      <div class="backup-create-row">
        <input
          id="checkpoint-label"
          v-model="label"
          type="text"
          maxlength="80"
          :placeholder="t('backup.labelPlaceholder')"
          @keyup.enter="createCheckpoint"
        />
        <AppButton variant="primary" size="sm" :disabled="creating || !label.trim()" @click="createCheckpoint">
          <AppIcon name="check" :size="14" />
          {{ creating ? t("backup.creating") : t("backup.create") }}
        </AppButton>
      </div>
      <p class="backup-hint">{{ t("backup.hint") }}</p>
    </div>

    <div class="backup-import">
      <span class="backup-label">{{ t("backup.import") }}</span>
      <input
        ref="importInput"
        id="backup-import-file"
        class="backup-file"
        type="file"
        accept=".json,application/json"
        :aria-label="t('backup.chooseFile')"
        :disabled="importing"
        tabindex="-1"
        @change="onImportFile"
      />
      <button type="button" class="backup-file-button" :disabled="importing" @click="importInput?.click()">
        <AppIcon name="deliverables" :size="16" />
        {{ t("backup.chooseFile") }}
      </button>
      <p class="backup-hint">{{ t("backup.importHint") }}</p>
    </div>

    <div v-if="importPackage" class="backup-confirm backup-import-confirm" role="alert">
      <div>
        <strong>{{ t("backup.importTitle") }}</strong>
        <p>{{ t("backup.importBody", { name: importPackage.fileName }) }}</p>
      </div>
      <div class="backup-confirm-actions">
        <AppButton variant="secondary" size="sm" :disabled="importing" @click="importPackage = null">
          {{ t("common.cancel") }}
        </AppButton>
        <AppButton variant="danger" size="sm" :disabled="importing" @click="confirmImport">
          {{ importing ? t("backup.working") : t("backup.importConfirm") }}
        </AppButton>
      </div>
    </div>

    <div v-if="notice" class="backup-notice" role="status">{{ notice }}</div>
    <div v-if="actionError" class="backup-error" role="alert">{{ actionError }}</div>

    <div v-if="loading && !data" class="backup-empty">{{ t("common.loading") }}</div>
    <div v-else-if="error" class="backup-empty">
      <span>{{ error }}</span>
      <button type="button" class="link-button" @click="reload">{{ t("common.retry") }}</button>
    </div>
    <template v-else>
      <div class="backup-summary">
        <div>
          <span>{{ t("backup.summary.count") }}</span>
          <strong>{{ items.length }}</strong>
        </div>
        <div>
          <span>{{ t("backup.summary.latest") }}</span>
          <strong class="mono">{{ latest ? formatDateTime(latest.createdAt, locale) : "—" }}</strong>
        </div>
        <div>
          <span>{{ t("backup.summary.total") }}</span>
          <strong class="mono">{{ formatSize(totalSize) }}</strong>
        </div>
      </div>

      <div v-if="!items.length" class="backup-empty">{{ t("backup.empty") }}</div>
      <ol v-else class="backup-list">
        <li v-for="item in items" :key="item.id" class="backup-row">
          <div class="backup-row-main">
            <span class="backup-dot" aria-hidden="true" />
            <div class="backup-info">
              <div class="backup-title">
                <strong>{{ item.label }}</strong>
                <StatusPill
                  :tone="item.auto ? 'planned' : 'ready'"
                  :label="item.auto ? t('backup.auto') : t('backup.manual')"
                />
                <StatusPill
                  v-if="verifyResult?.id === item.id"
                  :tone="verifyResult.verified ? 'ready' : 'danger'"
                  :label="verifyResult.verified ? t('backup.verifyPass') : t('backup.verifyFail')"
                />
                <StatusPill
                  v-if="drillResult?.id === item.id"
                  :tone="drillResult.ok ? 'ready' : 'danger'"
                  :label="drillResult.ok ? t('backup.drillPass') : t('backup.drillFail')"
                />
              </div>
              <span class="mono backup-meta">
                {{ formatDateTime(item.createdAt, locale, true) }} · schema v{{ item.schemaVersion }} ·
                {{ formatSize(item.size) }}
              </span>
              <span v-if="drillResult?.id === item.id" class="mono backup-meta" data-testid="drill-detail">
                {{ drillResult.detail }}
              </span>
            </div>
            <div class="backup-actions">
              <AppButton
                variant="secondary"
                size="sm"
                :disabled="busyId === item.id"
                @click="verifyCheckpoint(item)"
              >
                {{ busyId === item.id ? t("backup.working") : t("backup.verify") }}
              </AppButton>
              <AppButton
                variant="secondary"
                size="sm"
                :disabled="busyId === item.id"
                @click="drillCheckpoint(item)"
              >
                {{ t("backup.drill") }}
              </AppButton>
              <AppButton
                variant="secondary"
                size="sm"
                :disabled="busyId === item.id"
                @click="exportCheckpoint(item)"
              >
                {{ t("backup.export") }}
              </AppButton>
              <AppButton
                variant="danger"
                size="sm"
                :disabled="busyId === item.id || scheduled?.checkpointId === item.id"
                @click="restoreTargetId = item.id"
              >
                {{ t("backup.restore") }}
              </AppButton>
            </div>
          </div>

          <div v-if="restoreTargetId === item.id" class="backup-confirm" role="alert">
            <div>
              <strong>{{ t("backup.restoreTitle") }}</strong>
              <p>{{ t("backup.restoreBody", { label: item.label }) }}</p>
            </div>
            <div class="backup-confirm-actions">
              <AppButton variant="secondary" size="sm" @click="restoreTargetId = ''">
                {{ t("common.cancel") }}
              </AppButton>
              <AppButton
                variant="danger"
                size="sm"
                :disabled="busyId === item.id"
                @click="confirmRestore(item)"
              >
                {{ busyId === item.id ? t("backup.working") : t("backup.restoreConfirm") }}
              </AppButton>
            </div>
          </div>
        </li>
      </ol>
    </template>

    <p class="backup-note">{{ t("backup.note") }}</p>
  </SectionCard>
</template>

<style scoped>
.backup-banner {
  display: flex;
  gap: 12px;
  align-items: flex-start;
  margin-bottom: 16px;
  padding: 14px 16px;
  border: 1px solid color-mix(in srgb, var(--amber) 40%, var(--line));
  border-radius: var(--radius-sm);
  background: var(--amber-soft, var(--surface-soft));
}

.backup-banner-mark {
  display: grid;
  place-items: center;
  width: 34px;
  height: 34px;
  border-radius: 10px;
  background: var(--surface);
  color: var(--amber);
  flex-shrink: 0;
}

.backup-banner strong {
  display: block;
  margin-bottom: 3px;
  font-size: 15px;
}

.backup-banner p {
  margin: 0;
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1.6;
}

.backup-create {
  margin-bottom: 16px;
}

.backup-label {
  display: block;
  margin-bottom: 7px;
  color: var(--muted-strong);
  font-size: 13.5px;
  font-weight: 600;
}

.backup-create-row {
  display: flex;
  gap: 10px;
}

.backup-create-row input {
  flex: 1;
  min-width: 0;
  padding: 9px 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: var(--ink);
  font-size: 14.5px;
}

.backup-hint,
.backup-note {
  margin: 8px 0 0;
  color: var(--muted);
  font-size: 13.5px;
  line-height: 1.65;
}

.backup-note {
  margin-top: 16px;
  padding-top: 14px;
  border-top: 1px solid var(--line);
}

.backup-notice,
.backup-error {
  margin-bottom: 12px;
  padding: 10px 13px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1.5;
}

.backup-error {
  border-color: color-mix(in srgb, var(--danger, #b42318) 45%, var(--line));
  color: var(--danger, #b42318);
}

.backup-summary {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
  margin-bottom: 14px;
}

.backup-summary > div {
  display: grid;
  gap: 5px;
  padding: 12px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.backup-summary span {
  color: var(--muted);
  font-size: 12.5px;
}

.backup-summary strong {
  font-size: 16px;
  color: var(--ink);
}

.backup-empty {
  display: flex;
  gap: 10px;
  align-items: center;
  padding: 18px;
  border: 1px dashed var(--line);
  border-radius: var(--radius-sm);
  color: var(--muted-strong);
  font-size: 14px;
}

.backup-list {
  margin: 0;
  padding: 0;
  list-style: none;
}

.backup-row {
  padding: 14px 0;
  border-top: 1px solid var(--line);
}

.backup-row:first-child {
  border-top: 0;
  padding-top: 4px;
}

.backup-row-main {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px 16px;
}

.backup-dot {
  width: 9px;
  height: 9px;
  margin-top: 2px;
  border-radius: 50%;
  background: var(--accent);
  box-shadow: 0 0 0 4px var(--accent-soft);
  flex-shrink: 0;
}

.backup-info {
  display: grid;
  gap: 4px;
  min-width: 0;
  flex: 1 1 260px;
}

.backup-title {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.backup-title strong {
  font-size: 15px;
  color: var(--ink);
}

.backup-meta {
  color: var(--muted);
  font-size: 12.5px;
}

.backup-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.backup-confirm {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px 16px;
  margin: 12px 0 0 25px;
  padding: 12px 14px;
  border: 1px solid color-mix(in srgb, var(--danger, #b42318) 40%, var(--line));
  border-radius: var(--radius-sm);
  background: color-mix(in srgb, var(--danger, #b42318) 6%, var(--surface));
}

.backup-confirm strong {
  display: block;
  margin-bottom: 3px;
  font-size: 14.5px;
}

.backup-confirm p {
  margin: 0;
  color: var(--ink-soft);
  font-size: 13.5px;
  line-height: 1.6;
}

.backup-confirm > div:first-child {
  flex: 1 1 320px;
}

.backup-confirm-actions {
  display: flex;
  gap: 8px;
}

.link-button {
  color: var(--accent-strong);
  font-size: 14px;
  text-decoration: underline;
}

.backup-import {
  margin-bottom: 16px;
  padding-bottom: 16px;
  border-bottom: 1px solid var(--line);
}

.backup-file {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  opacity: 0;
  pointer-events: none;
}

.backup-file-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  width: 100%;
  min-height: 46px;
  padding: 10px 14px;
  border: 1px dashed var(--line-strong, var(--line));
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
  color: var(--ink);
  font: inherit;
  font-size: 14px;
  font-weight: 600;
  cursor: pointer;
  transition: border-color var(--fast, 0.15s) ease, background var(--fast, 0.15s) ease;
}

.backup-file-button:hover {
  border-color: var(--accent);
  background: var(--accent-soft, var(--surface-soft));
}

.backup-file-button:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.backup-file-button:disabled {
  opacity: 0.55;
  cursor: default;
}

.backup-import-confirm {
  margin-left: 0;
  margin-bottom: 14px;
}

@media (max-width: 640px) {
  .backup-summary {
    grid-template-columns: 1fr;
  }

  .backup-create-row {
    flex-direction: column;
    align-items: stretch;
  }

  .backup-confirm {
    margin-left: 0;
  }
}
</style>