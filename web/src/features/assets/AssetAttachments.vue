<script setup lang="ts">
import { computed, ref } from "vue";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import SectionCard from "@/shared/ui/SectionCard.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import { formatDateTime } from "@/shared/format";
import { platformClient } from "@/platform/client";
import { useResource } from "@/platform/useResource";
import type { Attachment } from "@/platform/types";

const props = defineProps<{ assetId: string }>();
const { t, locale } = useI18n();
const MAX_BYTES = 2 * 1024 * 1024;
const MAX_ITEMS = 20;

const { data, loading, error, reload } = useResource(() =>
  platformClient.listAttachments(props.assetId),
);
const items = computed<Attachment[]>(() => data.value?.items ?? []);
const fileInput = ref<HTMLInputElement | null>(null);
const uploading = ref(false);
const notice = ref("");
const actionError = ref("");
const busyId = ref("");
const confirmDeleteId = ref("");

const count = computed(() => items.value.length);
const atLimit = computed(() => count.value >= MAX_ITEMS);

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function errorText(code: string, fallback: string): string {
  if (code === "AUTH_REQUIRED") return t("assets.create.tokenRequired");
  if (code === "CONFIG_KEY_MISSING") return t("attachment.keyMissing");
  if (code === "CAPACITY") return t("attachment.limit");
  return fallback || code;
}

function toBase64(buffer: ArrayBuffer): string {
  const bytes = new Uint8Array(buffer);
  let binary = "";
  const chunk = 0x8000;
  for (let index = 0; index < bytes.length; index += chunk) {
    binary += String.fromCharCode(...bytes.subarray(index, index + chunk));
  }
  return btoa(binary);
}

function fromBase64(value: string): Uint8Array {
  const binary = atob(value);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

function clearFeedback() {
  notice.value = "";
  actionError.value = "";
}

function openPicker() {
  clearFeedback();
  fileInput.value?.click();
}

async function onFileChange(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  clearFeedback();
  if (file.size > MAX_BYTES) {
    actionError.value = t("attachment.tooLarge");
    return;
  }
  if (atLimit.value) {
    actionError.value = t("attachment.limit");
    return;
  }
  uploading.value = true;
  try {
    const contentBase64 = toBase64(await file.arrayBuffer());
    const envelope = await platformClient.createAttachment({
      assetId: props.assetId,
      name: file.name,
      mime: file.type || "application/octet-stream",
      contentBase64,
    });
    if (!envelope.success || !envelope.data) {
      actionError.value = errorText(envelope.code, envelope.message);
      return;
    }
    data.value = { items: [envelope.data, ...items.value], total: count.value + 1 };
    notice.value = t("attachment.uploaded", { name: envelope.data.name });
  } catch (cause) {
    actionError.value = cause instanceof Error ? cause.message : t("attachment.failed");
  } finally {
    uploading.value = false;
  }
}

async function download(item: Attachment) {
  clearFeedback();
  busyId.value = item.id;
  try {
    const envelope = await platformClient.getAttachment(item.id);
    if (!envelope.success || !envelope.data) {
      actionError.value = errorText(envelope.code, envelope.message);
      return;
    }
    const bytes = fromBase64(envelope.data.contentBase64);
    const blob = new Blob([bytes as BlobPart], { type: envelope.data.mime || "application/octet-stream" });
    const href = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = href;
    link.download = envelope.data.name;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(href);
    notice.value = t("attachment.downloaded", { name: envelope.data.name });
  } catch (cause) {
    actionError.value = cause instanceof Error ? cause.message : t("attachment.failed");
  } finally {
    busyId.value = "";
  }
}

async function remove(item: Attachment) {
  clearFeedback();
  busyId.value = item.id;
  try {
    const envelope = await platformClient.deleteAttachment(item.id);
    if (!envelope.success) {
      actionError.value = errorText(envelope.code, envelope.message);
      return;
    }
    const next = items.value.filter((entry) => entry.id !== item.id);
    data.value = { items: next, total: next.length };
    confirmDeleteId.value = "";
    notice.value = t("attachment.deleted", { name: item.name });
  } finally {
    busyId.value = "";
  }
}

</script>

<template>
  <SectionCard :title="t('attachment.title')" :subtitle="t('attachment.subtitle')">
    <template #action>
      <StatusPill tone="ready" :label="t('attachment.count', { count })" />
    </template>

    <div class="attach-toolbar">
      <p class="attach-hint">{{ t("attachment.hint") }}</p>
      <input
        ref="fileInput"
        class="file-input"
        type="file"
        :aria-label="t('attachment.add')"
        @change="onFileChange"
      />
      <AppButton variant="primary" size="sm" :disabled="uploading || atLimit" @click="openPicker">
        <AppIcon name="file" :size="14" />
        {{ uploading ? t("attachment.adding") : t("attachment.add") }}
      </AppButton>
    </div>

    <div v-if="notice" class="attach-notice" role="status">{{ notice }}</div>
    <div v-if="actionError" class="attach-error" role="alert">{{ actionError }}</div>

    <div v-if="loading && !data" class="attach-empty">{{ t("common.loading") }}</div>
    <div v-else-if="error" class="attach-empty">
      <span>{{ error }}</span>
      <button type="button" class="link-button" @click="reload">{{ t("common.retry") }}</button>
    </div>
    <div v-else-if="!items.length" class="attach-empty">
      <div class="attach-empty-mark" aria-hidden="true">
        <AppIcon name="file" :size="22" />
      </div>
      <div>
        <strong>{{ t("attachment.empty") }}</strong>
        <p>{{ t("attachment.emptyHint") }}</p>
      </div>
    </div>
    <ul v-else class="attach-list">
      <li v-for="item in items" :key="item.id" class="attach-row">
        <div class="attach-file">
          <div class="attach-mark" aria-hidden="true">
            <AppIcon name="file" :size="17" />
          </div>
          <div class="attach-meta">
            <strong :title="item.name">{{ item.name }}</strong>
            <span class="mono">
              {{ formatSize(item.size) }} · {{ formatDateTime(item.createdAt, locale) }} · {{ item.mime }}
            </span>
          </div>
        </div>
        <div v-if="confirmDeleteId !== item.id" class="attach-actions">
          <AppButton
            variant="secondary"
            size="sm"
            :disabled="busyId === item.id"
            @click="download(item)"
          >
            {{ busyId === item.id ? t("attachment.working") : t("attachment.download") }}
          </AppButton>
          <AppButton
            variant="danger"
            size="sm"
            :disabled="busyId === item.id"
            @click="confirmDeleteId = item.id"
          >
            {{ t("attachment.delete") }}
          </AppButton>
        </div>
        <div v-else class="attach-confirm" role="alert">
          <span>{{ t("attachment.deleteConfirm", { name: item.name }) }}</span>
          <AppButton variant="secondary" size="sm" @click="confirmDeleteId = ''">
            {{ t("common.cancel") }}
          </AppButton>
          <AppButton
            variant="danger"
            size="sm"
            :disabled="busyId === item.id"
            @click="remove(item)"
          >
            {{ busyId === item.id ? t("attachment.working") : t("attachment.confirmDelete") }}
          </AppButton>
        </div>
      </li>
    </ul>
  </SectionCard>
</template>

<style scoped>
.attach-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px 20px;
  margin-bottom: 12px;
}

.attach-hint {
  flex: 1 1 320px;
  margin: 0;
  color: var(--muted-strong);
  font-size: 14px;
  line-height: 1.65;
}

.file-input {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
  white-space: nowrap;
}

.attach-notice,
.attach-error {
  margin-bottom: 12px;
  padding: 10px 13px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1.5;
}

.attach-error {
  border-color: color-mix(in srgb, var(--danger, #b42318) 45%, var(--line));
  color: var(--danger, #b42318);
}

.attach-empty {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 20px;
  border: 1px dashed var(--line);
  border-radius: var(--radius-sm);
  color: var(--muted-strong);
  font-size: 14px;
}

.attach-empty-mark {
  display: grid;
  place-items: center;
  width: 46px;
  height: 46px;
  border-radius: 12px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  flex-shrink: 0;
}

.attach-empty strong {
  display: block;
  margin-bottom: 4px;
  color: var(--ink);
  font-size: 15px;
}

.attach-empty p {
  margin: 0;
  font-size: 13.5px;
  line-height: 1.6;
}

.attach-list {
  margin: 0;
  padding: 0;
  list-style: none;
}

.attach-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px 18px;
  padding: 14px 0;
  border-top: 1px solid var(--line);
}

.attach-row:first-child {
  border-top: 0;
  padding-top: 4px;
}

.attach-file {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  flex: 1 1 280px;
}

.attach-mark {
  display: grid;
  place-items: center;
  width: 38px;
  height: 38px;
  border-radius: 10px;
  background: var(--surface-soft);
  border: 1px solid var(--line);
  color: var(--accent-strong);
  flex-shrink: 0;
}

.attach-meta {
  display: grid;
  gap: 4px;
  min-width: 0;
}

.attach-meta strong {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--ink);
  font-size: 15px;
  font-weight: 600;
}

.attach-meta span {
  color: var(--muted);
  font-size: 12.5px;
}

.attach-actions,
.attach-confirm {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.attach-confirm {
  flex: 1 0 100%;
  padding: 10px 12px;
  border: 1px solid color-mix(in srgb, var(--danger, #b42318) 40%, var(--line));
  border-radius: var(--radius-sm);
  background: color-mix(in srgb, var(--danger, #b42318) 6%, var(--surface));
  color: var(--ink-soft);
  font-size: 14px;
}

.attach-confirm span {
  flex: 1 1 220px;
  line-height: 1.5;
}

.link-button {
  color: var(--accent-strong);
  font-size: 14px;
  text-decoration: underline;
}
</style>