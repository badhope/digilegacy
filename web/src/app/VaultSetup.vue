<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import { initVault } from "@/platform/securityInit";
import { useI18n } from "@/platform/i18n";

const emit = defineEmits<{ done: []; skip: [] }>();
const props = withDefaults(defineProps<{ allowSkip?: boolean }>(), { allowSkip: false });
const { t } = useI18n();

const step = ref<"form" | "recovery">("form");
const password = ref("");
const confirm = ref("");
const busy = ref(false);
const error = ref("");
const recoveryCode = ref("");
const copied = ref(false);
const savedConfirmed = ref(false);

const canSubmit = computed(
  () => password.value.length >= 8 && confirm.value.length > 0 && !busy.value,
);

async function submit() {
  error.value = "";
  if (password.value.length < 8) {
    error.value = t("vault.setup.tooShort");
    return;
  }
  if (password.value !== confirm.value) {
    error.value = t("vault.setup.mismatch");
    return;
  }
  busy.value = true;
  const reply = await initVault(password.value);
  busy.value = false;
  if (!reply.success || !reply.data?.recoveryCode) {
    if (reply.code === "AUTH_REQUIRED") error.value = t("vault.setup.needToken");
    else if (reply.code === "INVALID_ARGS") error.value = t("vault.setup.tooShort");
    else if (reply.code === "CONFLICT") error.value = t("vault.setup.alreadyConfigured");
    else error.value = reply.message || t("vault.setup.genericError");
    password.value = "";
    confirm.value = "";
    return;
  }
  password.value = "";
  confirm.value = "";
  recoveryCode.value = reply.data.recoveryCode;
  step.value = "recovery";
  await nextTick();
}

async function copyCode() {
  try {
    await navigator.clipboard.writeText(recoveryCode.value);
    copied.value = true;
  } catch {
    error.value = t("vault.setup.copyFailed");
  }
}

function downloadCode() {
  try {
    const text = [
      t("vault.setup.recoveryFileTitle"),
      "",
      recoveryCode.value,
      "",
      t("vault.setup.recoveryFileUse"),
      t("vault.setup.recoveryFileSave"),
      "",
    ].join("\n");
    const blob = new Blob([text], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = t("vault.setup.downloadName");
    anchor.click();
    URL.revokeObjectURL(url);
  } catch {
    error.value = t("vault.setup.copyFailed");
  }
}

function finish() {
  if (!savedConfirmed.value) return;
  emit("done");
}
</script>

<template>
  <div class="vault-setup">
    <template v-if="step === 'form'">
      <p class="vault-setup-lead">{{ t("vault.setup.note") }}</p>
      <form class="lock-form" @submit.prevent="submit">
        <label class="lock-field">
          <span>{{ t("vault.setup.password") }}</span>
          <input
            v-model="password"
            type="password"
            autocomplete="new-password"
            :disabled="busy"
            :placeholder="t('vault.setup.passwordPlaceholder')"
          />
        </label>
        <label class="lock-field">
          <span>{{ t("vault.setup.confirm") }}</span>
          <input
            v-model="confirm"
            type="password"
            autocomplete="new-password"
            :disabled="busy"
            :placeholder="t('vault.setup.confirmPlaceholder')"
          />
        </label>
        <AppButton variant="primary" type="submit" :disabled="!canSubmit">
          {{ busy ? t("vault.setup.submitting") : t("vault.setup.submit") }}
          <AppIcon name="arrow-right" :size="14" />
        </AppButton>
      </form>
      <p v-if="error" class="lock-error" role="status" aria-live="polite">{{ error }}</p>
      <button v-if="props.allowSkip" type="button" class="vault-skip" :disabled="busy" @click="emit('skip')">
        {{ t("vault.setup.skip") }}
      </button>
    </template>

    <template v-else>
      <div class="vault-recovery-head">
        <span class="vault-recovery-mark" aria-hidden="true"><AppIcon name="shield" :size="18" /></span>
        <h2>{{ t("vault.setup.recoveryTitle") }}</h2>
      </div>
      <p class="vault-setup-lead">{{ t("vault.setup.recoveryNote") }}</p>
      <code class="vault-recovery-code" :aria-label="t('vault.setup.recoveryCodeAria')">{{ recoveryCode }}</code>
      <div class="vault-recovery-actions">
        <AppButton size="sm" @click="copyCode">
          {{ copied ? t("vault.setup.copied") : t("vault.setup.copy") }}
        </AppButton>
        <AppButton size="sm" @click="downloadCode">{{ t("vault.setup.download") }}</AppButton>
      </div>
      <label class="vault-saved-check">
        <input v-model="savedConfirmed" type="checkbox" />
        <span>{{ t("vault.setup.savedCheck") }}</span>
      </label>
      <AppButton variant="primary" :disabled="!savedConfirmed" @click="finish">
        {{ t("vault.setup.finish") }}
      </AppButton>
      <p v-if="error" class="lock-error" role="status" aria-live="polite">{{ error }}</p>
    </template>
  </div>
</template>

<style scoped>
.vault-setup {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  width: 100%;
  gap: 12px;
}

.vault-setup-lead {
  margin: 6px 0 4px;
  max-width: 360px;
  color: var(--muted);
  font-size: 12px;
  line-height: 1.7;
}

.vault-recovery-head {
  display: flex;
  align-items: center;
  gap: 10px;
}

.vault-recovery-head h2 {
  margin: 0;
  font-size: 19px;
  line-height: 1.3;
}

.vault-recovery-mark {
  display: grid;
  width: 34px;
  height: 34px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-strong);
  place-items: center;
}

.vault-recovery-code {
  display: block;
  width: 100%;
  padding: 12px 14px;
  border: 1px dashed var(--line-strong);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
  color: var(--ink);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 13px;
  line-height: 1.6;
  overflow-wrap: anywhere;
  user-select: all;
}

.vault-recovery-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.vault-saved-check {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  color: var(--muted-strong);
  font-size: 12px;
  line-height: 1.6;
  cursor: pointer;
}

.vault-saved-check input {
  margin-top: 3px;
  accent-color: var(--accent);
}

.vault-setup .lock-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
  width: 100%;
}

.vault-setup .lock-field {
  display: flex;
  flex-direction: column;
  gap: 7px;
  color: var(--muted-strong);
  font-size: 12px;
}

.vault-setup .lock-field input {
  width: 100%;
  min-height: 42px;
  padding: 0 13px;
  border: 1px solid var(--line-strong);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
  color: var(--ink);
  font: inherit;
}

.vault-setup .lock-field input:focus-visible {
  border-color: var(--accent);
  outline: 2px solid var(--accent-soft);
}

.vault-setup .lock-form :deep(.app-button) {
  align-self: flex-start;
}

.vault-setup .lock-error {
  margin: 0 !important;
  color: var(--danger, #b3261e) !important;
  font-size: 12px;
}

.vault-skip {
  padding: 0;
  border: 0;
  background: none;
  color: var(--accent-strong);
  font: inherit;
  font-size: 12px;
  text-decoration: underline;
  cursor: pointer;
}

.vault-skip:disabled {
  opacity: 0.55;
  cursor: default;
}
</style>