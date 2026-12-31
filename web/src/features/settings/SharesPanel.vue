<script setup lang="ts">
import { computed, ref, watch } from "vue";
import AppButton from "@/shared/ui/AppButton.vue";
import SectionCard from "@/shared/ui/SectionCard.vue";
import { useI18n } from "@/platform/i18n";
import { formatDateTime } from "@/shared/format";
import { platformClient } from "@/platform/client";
import { saveText } from "@/platform/download";
import { useResource } from "@/platform/useResource";
import { loadSecurity } from "./api";
import type { SecuritySharesKit } from "@/platform/types";

const { t, locale } = useI18n();
const { data: security, reload: reloadSecurity } = useResource(loadSecurity);

const threshold = ref(3);
const total = ref(5);
const passphrase = ref("");
const busy = ref(false);
const error = ref("");
const kit = ref<SecuritySharesKit | null>(null);

const totalOptions = [2, 3, 4, 5, 6, 7, 8, 9, 10];
const thresholdOptions = computed(() => {
  const list: number[] = [];
  for (let n = 2; n <= Math.min(10, Math.max(2, total.value)); n += 1) list.push(n);
  return list;
});

watch(total, (next) => {
  if (threshold.value > next) threshold.value = next;
});

async function createShares() {
  error.value = "";
  if (threshold.value < 2 || threshold.value > total.value || total.value > 10) {
    error.value = t("settings.shares.invalidRange");
    return;
  }
  const secret = passphrase.value.trim();
  if (secret && secret.length < 8) {
    error.value = t("settings.shares.passphraseTooShort");
    return;
  }
  busy.value = true;
  try {
    const envelope = await platformClient.createSecurityShares({
      threshold: threshold.value,
      total: total.value,
      ...(secret ? { passphrase: secret } : {}),
    });
    if (!envelope.success || !envelope.data) {
      if (envelope.code === "AUTH_REQUIRED") error.value = t("assets.create.tokenRequired");
      else if (envelope.code === "VAULT_LOCKED") error.value = t("settings.shares.lockedHint");
      else error.value = envelope.message || envelope.code;
      return;
    }
    kit.value = envelope.data;
    passphrase.value = "";
    reloadSecurity();
  } finally {
    busy.value = false;
  }
}

function downloadKit() {
  if (!kit.value) return;
  saveText(
    kit.value.html,
    `digilegacy-recovery-kit-${kit.value.fingerprint}.html`,
    "text/html;charset=utf-8",
  );
}

function printKit() {
  if (!kit.value) return;
  const win = window.open("", "_blank");
  if (!win) {
    downloadKit();
    return;
  }
  win.document.open();
  win.document.write(kit.value.html);
  win.document.close();
  win.focus();
  win.print();
}
</script>

<template>
  <SectionCard :title="t('settings.shares.title')" :subtitle="t('settings.shares.note')">
    <div v-if="security && !security.configured" class="shares-hint" role="status">
      {{ t("settings.shares.unconfiguredHint") }}
    </div>
    <div v-else class="shares-form">
      <div class="shares-row">
        <label class="shares-field">
          <span>{{ t("settings.shares.threshold") }}</span>
          <select v-model.number="threshold">
            <option v-for="n in thresholdOptions" :key="n" :value="n">{{ n }}</option>
          </select>
        </label>
        <label class="shares-field">
          <span>{{ t("settings.shares.total") }}</span>
          <select v-model.number="total">
            <option v-for="n in totalOptions" :key="n" :value="n">{{ n }}</option>
          </select>
        </label>
      </div>
      <label class="shares-field">
        <span>{{ t("settings.shares.passphrase") }}</span>
        <input
          v-model="passphrase"
          type="password"
          autocomplete="new-password"
          :disabled="busy"
          :placeholder="t('settings.shares.passphrasePlaceholder')"
        />
      </label>
      <p v-if="security?.locked" class="shares-hint" role="status">
        {{ t("settings.shares.lockedHint") }}
      </p>
      <p v-else class="shares-hint shares-warn">{{ t("settings.shares.oneTimeWarning") }}</p>
      <div class="shares-actions">
        <AppButton
          variant="primary"
          size="sm"
          :disabled="busy || !security || security.locked || !security.configured"
          @click="createShares"
        >
          {{ busy ? t("settings.shares.generating") : t("settings.shares.generate") }}
        </AppButton>
      </div>
      <p v-if="error" class="shares-error" role="status" aria-live="polite">{{ error }}</p>
    </div>

    <div v-if="kit" class="shares-kit" role="status">
      <strong>{{ t("settings.shares.oneTimeWarning") }}</strong>
      <dl class="shares-meta">
        <dt>{{ t("settings.shares.fingerprint") }}</dt>
        <dd class="mono">{{ kit.fingerprint }}</dd>
        <dt>{{ t("settings.shares.createdAt") }}</dt>
        <dd>{{ formatDateTime(kit.createdAt, locale, true) }}</dd>
        <dt>{{ t("settings.shares.passphraseState") }}</dt>
        <dd>
          {{ kit.passphraseProtected ? t("settings.shares.protected") : t("settings.shares.unprotected") }}
        </dd>
      </dl>
      <p class="shares-subtitle">{{ t("settings.shares.codesTitle", { count: kit.codes.length }) }}</p>
      <ol class="shares-codes">
        <li v-for="(code, index) in kit.codes" :key="code">
          <span class="shares-index">{{ index + 1 }}</span>
          <code>{{ code }}</code>
        </li>
      </ol>
      <div class="shares-actions">
        <button type="button" class="shares-link" @click="printKit">
          {{ t("settings.shares.print") }}
        </button>
        <button type="button" class="shares-link" @click="downloadKit">
          {{ t("settings.shares.download") }}
        </button>
        <button type="button" class="shares-link" @click="kit = null">
          {{ t("settings.shares.done") }}
        </button>
      </div>
      <p class="shares-hint">{{ t("settings.shares.savedHint") }}</p>
    </div>
  </SectionCard>
</template>

<style scoped>
.shares-form {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.shares-row {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
}

.shares-field {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 6px;
  min-width: 140px;
  font-size: 12px;
  color: var(--muted-strong);
}

.shares-field select,
.shares-field input {
  min-height: 38px;
  padding: 0 11px;
  border: 1px solid var(--line-strong);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
  color: var(--ink);
  font: inherit;
}

.shares-hint {
  margin: 0;
  font-size: 12px;
  line-height: 1.7;
  color: var(--muted);
}

.shares-warn {
  color: var(--danger, #b3261e);
}

.shares-error {
  margin: 0;
  font-size: 12px;
  color: var(--danger, #b3261e);
}

.shares-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
}

.shares-kit {
  display: flex;
  flex-direction: column;
  gap: 12px;
  margin-top: 16px;
  padding: 16px;
  border: 1px solid var(--line-strong);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.shares-kit strong {
  font-size: 12px;
  line-height: 1.7;
  color: var(--danger, #b3261e);
}

.shares-meta {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 4px 12px;
  margin: 0;
  font-size: 12px;
}

.shares-meta dt {
  color: var(--muted);
}

.shares-meta dd {
  margin: 0;
  word-break: break-all;
}

.shares-subtitle {
  margin: 0;
  font-size: 12px;
  font-weight: 600;
}

.shares-codes {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.shares-codes li {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 10px;
  border: 1px dashed var(--line-strong);
  border-radius: var(--radius-sm);
  background: var(--surface);
}

.shares-index {
  min-width: 18px;
  font-size: 11px;
  color: var(--muted);
  text-align: center;
}

.shares-codes code {
  font-family: ui-monospace, Consolas, monospace;
  font-size: 12px;
  line-height: 1.6;
  word-break: break-all;
}

.shares-link {
  padding: 0;
  border: 0;
  background: none;
  color: var(--accent-strong);
  font: inherit;
  font-size: 12px;
  text-decoration: underline;
  cursor: pointer;
}
</style>