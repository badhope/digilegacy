<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import { platformClient } from "@/platform/client";
import type { HandoffStatus } from "@/platform/types";

const { t, locale } = useI18n();
const router = useRouter();

const loading = ref(true);
const loadError = ref("");
const status = ref<HandoffStatus | null>(null);
const confirming = ref(false);
const revoking = ref(false);
const revokeError = ref("");
const revokedNote = ref("");
const offlineBusy = ref(false);
const offlineError = ref("");
const offlineUrl = ref("");
const offlineHash = ref("");
const passcodeInput = ref("");
const passcodeBusy = ref(false);
const passcodeError = ref("");
const passcodeNote = ref("");

const passcodeEnabled = computed(() => Boolean(status.value?.passcodeEnabled));

const activeLinks = computed(() => (status.value?.links ?? []).filter((link) => !link.revokedAt));
const localOnly = computed(() => Boolean(status.value) && !status.value?.publicBaseUrl.trim());

async function downloadOfflinePack() {
  if (offlineBusy.value) return;
  offlineBusy.value = true;
  offlineError.value = "";
  offlineUrl.value = "";
  offlineHash.value = "";
  try {
    const envelope = await platformClient.exportDeliverable("handoff", locale.value);
    if (!envelope.success || !envelope.data) {
      offlineError.value = envelope.message || envelope.code;
      return;
    }
    let job = envelope.data;
    for (let attempt = 0; attempt < 20 && job.status !== "succeeded" && job.status !== "failed"; attempt += 1) {
      await new Promise((resolve) => window.setTimeout(resolve, 400));
      const detail = await platformClient.getJob(job.jobId);
      if (detail.success && detail.data) {
        const result = (detail.data.result ?? {}) as Partial<typeof job>;
        job = {
          ...job,
          status: detail.data.status === "succeeded" ? "succeeded" : detail.data.status === "failed" ? "failed" : job.status,
          progress: detail.data.progress ?? job.progress,
          downloadUrl: result.downloadUrl ?? job.downloadUrl,
          hash: result.hash ?? job.hash,
        };
      }
    }
    if (job.status !== "succeeded" || !job.downloadUrl) {
      offlineError.value = t("handoff.offline.failed");
      return;
    }
    offlineUrl.value = platformClient.exportUrl(job.downloadUrl);
    offlineHash.value = job.hash ?? "";
    const anchor = document.createElement("a");
    anchor.href = offlineUrl.value;
    anchor.download = job.fileName || "digilegacy-handoff.html";
    anchor.click();
  } catch (cause) {
    offlineError.value = cause instanceof Error ? cause.message : t("handoff.offline.failed");
  } finally {
    offlineBusy.value = false;
  }
}

const checklist = computed(() => {
  const current = status.value;
  if (!current) return [];
  return [
    {
      key: "dms",
      ok: current.triggerEnabled,
      label: t("handoff.ready.dms"),
      fix: t("handoff.fix.planning"),
      path: "/planning",
    },
    {
      key: "email",
      ok: current.heirsWithEmail > 0,
      label: t("handoff.ready.email"),
      fix: t("handoff.fix.planning"),
      path: "/planning",
    },
    {
      key: "channel",
      ok: current.channelConfigured,
      label: t("handoff.ready.channel"),
      fix: t("handoff.fix.settings"),
      path: "/settings/connections",
    },
    {
      key: "baseUrl",
      ok: current.publicBaseUrl.trim() !== "",
      label: t("handoff.ready.baseUrl"),
      fix: "",
      path: "",
    },
  ];
});

const readyCount = computed(() => checklist.value.filter((item) => item.ok).length);

function formatTime(value: string): string {
  if (!value) return "";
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
    const envelope = await platformClient.handoffStatus();
    if (!envelope.success || !envelope.data) {
      loadError.value = envelope.message || envelope.code;
      return;
    }
    status.value = envelope.data;
  } catch (cause) {
    loadError.value = cause instanceof Error ? cause.message : t("deliverables.error");
  } finally {
    loading.value = false;
  }
}

async function revoke() {
  if (revoking.value) return;
  revoking.value = true;
  revokeError.value = "";
  try {
    const envelope = await platformClient.revokeHandoff();
    if (!envelope.success || !envelope.data) {
      revokeError.value = envelope.message || envelope.code;
      return;
    }
    const current = status.value;
    if (current) {
      const at = envelope.data.revokedAt;
      status.value = {
        ...current,
        links: current.links.map((link) => (link.revokedAt ? link : { ...link, revokedAt: at })),
      };
    }
    revokedNote.value = t("handoff.revoke.done", { count: envelope.data.revoked });
    confirming.value = false;
  } catch (cause) {
    revokeError.value = cause instanceof Error ? cause.message : t("deliverables.error");
  } finally {
    revoking.value = false;
  }
}

async function savePasscode(clear: boolean) {
  if (passcodeBusy.value) return;
  const value = clear ? "" : passcodeInput.value.trim();
  if (!clear && !/^[0-9]{6,12}$/.test(value)) {
    passcodeError.value = t("handoff.passcode.invalid");
    passcodeNote.value = "";
    return;
  }
  passcodeBusy.value = true;
  passcodeError.value = "";
  passcodeNote.value = "";
  try {
    const envelope = await platformClient.setHandoffPasscode(value);
    if (!envelope.success || !envelope.data) {
      passcodeError.value = envelope.message || envelope.code;
      return;
    }
    if (status.value) {
      status.value = { ...status.value, passcodeEnabled: envelope.data.passcodeEnabled };
    }
    passcodeInput.value = "";
    passcodeNote.value = envelope.data.passcodeEnabled
      ? t("handoff.passcode.saved")
      : t("handoff.passcode.cleared");
  } catch (cause) {
    passcodeError.value = cause instanceof Error ? cause.message : t("deliverables.error");
  } finally {
    passcodeBusy.value = false;
  }
}

onMounted(() => {
  void load();
});
</script>

<template>
  <section id="handoff" class="handoff-section" aria-labelledby="handoff-title">
    <div class="handoff-head">
      <div class="handoff-title-block">
        <span class="eyebrow">{{ t("handoff.eyebrow") }}</span>
        <h2 id="handoff-title">{{ t("handoff.title") }}</h2>
        <p class="handoff-sub">{{ t("handoff.subtitle") }}</p>
        <ul class="handoff-rules" :aria-label="t('handoff.rules.label')">
          <li>{{ t("handoff.rules.firstOpen") }}</li>
          <li>{{ t("handoff.rules.idle") }}</li>
          <li>{{ t("handoff.rules.readonly") }}</li>
        </ul>
      </div>
      <StatusPill
        v-if="status"
        :tone="status.released ? 'ready' : 'planned'"
        :label="status.released ? t('handoff.status.released') : t('handoff.status.pending')"
      />
    </div>

    <p v-if="loadError" class="handoff-error" role="alert">
      {{ loadError }}
      <button type="button" class="handoff-retry" @click="load">{{ t("handoff.retry") }}</button>
    </p>
    <p v-else-if="loading" class="handoff-empty">{{ t("handoff.loading") }}</p>

    <template v-else-if="status">
      <ol class="handoff-chain" :aria-label="t('handoff.chain.label')">
        <li class="handoff-chain-step" :class="{ 'is-done': status.released || status.triggerEnabled }">
          <span class="handoff-chain-icon" aria-hidden="true"><AppIcon name="route" :size="18" /></span>
          <div>
            <span class="handoff-chain-num">01</span>
            <strong>{{ t("handoff.chain.trigger") }}</strong>
            <small>
              {{
                status.released
                  ? t("handoff.chain.triggerReleased")
                  : status.triggerEnabled
                    ? t("handoff.chain.triggerOn")
                    : t("handoff.chain.triggerOff")
              }}
            </small>
          </div>
        </li>
        <li class="handoff-chain-arrow" aria-hidden="true"><AppIcon name="arrow-right" :size="16" /></li>
        <li class="handoff-chain-step" :class="{ 'is-done': passcodeEnabled }">
          <span class="handoff-chain-icon" aria-hidden="true"><AppIcon name="shield" :size="18" /></span>
          <div>
            <span class="handoff-chain-num">02</span>
            <strong>{{ t("handoff.chain.gate") }}</strong>
            <small>{{ passcodeEnabled ? t("handoff.chain.gateOn") : t("handoff.chain.gateOff") }}</small>
          </div>
        </li>
        <li class="handoff-chain-arrow" aria-hidden="true"><AppIcon name="arrow-right" :size="16" /></li>
        <li class="handoff-chain-step">
          <span class="handoff-chain-icon" aria-hidden="true"><AppIcon name="users" :size="18" /></span>
          <div>
            <span class="handoff-chain-num">03</span>
            <strong>{{ t("handoff.chain.family") }}</strong>
            <small>{{ t("handoff.chain.familyNote") }}</small>
          </div>
        </li>
      </ol>

      <div v-if="localOnly" class="handoff-local-warn" role="alert">
        <strong>{{ t("handoff.localOnly.title") }}</strong>
        <p>{{ t("handoff.localOnly.body") }}</p>
      </div>

      <div class="handoff-offline">
        <div>
          <strong>{{ t("handoff.offline.title") }}</strong>
          <p>{{ t("handoff.offline.body") }}</p>
        </div>
        <AppButton size="sm" :disabled="offlineBusy" @click="downloadOfflinePack">
          {{ offlineBusy ? t("handoff.offline.busy") : t("handoff.offline.action") }}
        </AppButton>
        <p v-if="offlineError" class="handoff-error" role="alert">{{ offlineError }}</p>
        <a v-if="offlineUrl" class="handoff-offline-link" :href="offlineUrl">{{ t("handoff.offline.ready") }}</a>
        <p v-if="offlineHash" class="handoff-offline-hash" style="flex-basis: 100%; overflow-wrap: anywhere">
          {{ t("handoff.offline.hash", { hash: offlineHash }) }}
        </p>
      </div>

      <div class="handoff-passcode">
        <div class="handoff-passcode-copy">
          <span class="eyebrow">{{ t("handoff.passcode.eyebrow") }}</span>
          <strong>{{ t("handoff.passcode.title") }}</strong>
          <p>{{ passcodeEnabled ? t("handoff.passcode.onBody") : t("handoff.passcode.offBody") }}</p>
        </div>
        <div class="handoff-passcode-form">
          <label class="sr-only" for="handoff-passcode-input">{{ t("handoff.passcode.label") }}</label>
          <input
            id="handoff-passcode-input"
            v-model="passcodeInput"
            class="handoff-passcode-input"
            type="password"
            inputmode="numeric"
            autocomplete="off"
            maxlength="12"
            :placeholder="t('handoff.passcode.placeholder')"
            :aria-invalid="Boolean(passcodeError)"
          />
          <AppButton
            variant="primary"
            size="sm"
            :disabled="passcodeBusy"
            @click="savePasscode(false)"
          >
            {{
              passcodeBusy
                ? t("handoff.passcode.saving")
                : passcodeEnabled
                  ? t("handoff.passcode.update")
                  : t("handoff.passcode.save")
            }}
          </AppButton>
          <AppButton v-if="passcodeEnabled" size="sm" :disabled="passcodeBusy" @click="savePasscode(true)">
            {{ t("handoff.passcode.clear") }}
          </AppButton>
        </div>
        <p v-if="passcodeError" class="handoff-error" role="alert">{{ passcodeError }}</p>
        <p v-if="passcodeNote" class="handoff-done" role="status">{{ passcodeNote }}</p>
        <p class="handoff-passcode-hint">{{ t("handoff.passcode.hint") }}</p>
      </div>

      <div v-if="!status.released" class="handoff-ready">
        <div class="handoff-progress-head">
          <h3>
            {{
              readyCount === checklist.length
                ? t("handoff.ready.titleDone")
                : t("handoff.ready.title")
            }}
          </h3>
          <span class="handoff-progress-count">
            {{ t("handoff.readyCount", { ready: readyCount, total: checklist.length }) }}
          </span>
        </div>
        <div
          class="handoff-meter"
          role="progressbar"
          :aria-valuenow="readyCount"
          aria-valuemin="0"
          :aria-valuemax="checklist.length"
          :aria-label="t('handoff.ready.title')"
        >
          <span v-for="item in checklist" :key="item.key" :class="{ 'is-on': item.ok }" />
        </div>
        <ul class="handoff-ready-list">
          <li
            v-for="(item, index) in checklist"
            :key="item.key"
            class="handoff-ready-row"
            :class="{ 'is-ok': item.ok }"
          >
            <span class="handoff-ready-mark" aria-hidden="true">
              <AppIcon v-if="item.ok" name="check" :size="16" />
              <template v-else>{{ index + 1 }}</template>
            </span>
            <div class="handoff-ready-copy">
              <span class="handoff-ready-label">{{ item.label }}</span>
              <span v-if="!item.ok && !item.path" class="handoff-ready-hint">
                {{ t("handoff.ready.baseUrlHint") }}
              </span>
            </div>
            <StatusPill
              :tone="item.ok ? 'ready' : 'planned'"
              :label="item.ok ? t('handoff.ready.ok') : t('handoff.ready.todo')"
            />
            <button
              v-if="!item.ok && item.path"
              type="button"
              class="handoff-fix"
              @click="router.push(item.path)"
            >
              {{ item.fix }}
              <AppIcon name="arrow-right" :size="14" />
            </button>
          </li>
        </ul>
      </div>

      <div v-else class="handoff-links">
        <div class="handoff-live">
          <span class="handoff-live-mark" aria-hidden="true"><AppIcon name="check" :size="18" /></span>
          <div>
            <strong>{{ t("handoff.live.title") }}</strong>
            <p>{{ t("handoff.live.subtitle") }}</p>
          </div>
        </div>

        <p v-if="status.heirsWithEmail === 0" class="handoff-warn" role="alert">{{ t("handoff.warn.email") }}</p>
        <p v-if="!status.channelConfigured" class="handoff-warn" role="alert">{{ t("handoff.warn.channel") }}</p>

        <div class="handoff-links-head">
          <h3>{{ t("handoff.links.title") }}</h3>
          <span class="handoff-link-total">{{ t("handoff.links.count", { total: status.links.length }) }}</span>
        </div>

        <p v-if="!status.links.length" class="handoff-empty">{{ t("handoff.released.empty") }}</p>
        <ol v-else class="handoff-link-list">
          <li
            v-for="link in status.links"
            :key="link.id"
            class="handoff-link"
            :class="{ 'is-revoked': Boolean(link.revokedAt) }"
          >
            <div class="handoff-link-main">
              <div class="handoff-link-head">
                <StatusPill
                  :tone="link.revokedAt ? 'danger' : 'ready'"
                  :label="link.revokedAt ? t('handoff.link.revoked') : t('handoff.link.active')"
                />
                <span class="handoff-link-meta">{{ t("handoff.link.created", { when: formatTime(link.createdAt) }) }}</span>
              </div>
              <div class="handoff-link-times">
                <span class="handoff-link-meta">
                  {{ link.lastUsedAt ? t("handoff.link.lastUsed", { when: formatTime(link.lastUsedAt) }) : t("handoff.link.neverUsed") }}
                </span>
                <span v-if="link.revokedAt" class="handoff-link-meta">
                  {{ t("handoff.link.revokedAt", { when: formatTime(link.revokedAt) }) }}
                </span>
                <span v-else-if="link.expiresAt" class="handoff-link-meta">
                  {{ t("handoff.link.expires", { when: formatTime(link.expiresAt) }) }}
                </span>
              </div>
            </div>
            <div class="handoff-link-count">
              <strong>{{ link.useCount }}</strong>
              <span>{{ t("handoff.links.usesLabel") }}</span>
            </div>
          </li>
        </ol>

        <details class="handoff-more">
          <summary>{{ t("handoff.details.summary") }}</summary>
          <div class="handoff-more-body" role="note">
            <p>{{ t("handoff.risk") }}</p>
            <p>{{ t("handoff.secret") }}</p>
            <p>{{ t("handoff.note") }}</p>
          </div>
        </details>
        <p v-if="revokedNote" class="handoff-done" role="status">{{ revokedNote }}</p>
        <p v-if="revokeError" class="handoff-error" role="alert">{{ revokeError }}</p>

        <div v-if="activeLinks.length" class="handoff-revoke">
          <AppButton v-if="!confirming" size="sm" @click="confirming = true">
            {{ t("handoff.revoke") }}
          </AppButton>
          <template v-else>
            <p class="handoff-confirm">{{ t("handoff.revoke.confirm") }}</p>
            <div class="handoff-actions">
              <AppButton variant="primary" size="sm" :disabled="revoking" @click="revoke">
                {{ revoking ? t("handoff.revoke.saving") : t("handoff.revoke.confirmYes") }}
              </AppButton>
              <AppButton size="sm" :disabled="revoking" @click="confirming = false">
                {{ t("handoff.revoke.cancel") }}
              </AppButton>
            </div>
          </template>
        </div>
      </div>
    </template>
  </section>
</template>

<style scoped>
.handoff-section {
  margin-top: 22px;
  padding: clamp(22px, 2.6vw, 30px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  scroll-margin-top: 20px;
}

.handoff-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 18px;
}

.handoff-title-block {
  max-width: 760px;
}

.handoff-head h2 {
  margin: 8px 0 0;
  font-size: clamp(24px, 2.6vw, 30px);
  line-height: 1.2;
}

.handoff-sub {
  margin: 12px 0 0;
  color: var(--ink-soft);
  font-size: 15px;
  line-height: 1.7;
}

.handoff-rules {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin: 12px 0 0;
  padding: 0;
  list-style: none;
}

.handoff-rules li {
  padding: 4px 10px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface-strong);
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.5;
}

.handoff-more {
  margin-top: 14px;
  padding: 0 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.handoff-more summary {
  padding: 10px 0;
  color: var(--ink-soft);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}

.handoff-more-body {
  display: grid;
  gap: 8px;
  padding: 2px 0 12px;
  border-top: 1px solid var(--line);
}

.handoff-more-body p {
  margin: 8px 0 0;
  color: var(--ink-soft);
  font-size: 13px;
  line-height: 1.65;
}

.handoff-risk {
  margin: 14px 0 0;
  padding: 11px 14px;
  border: 1px solid var(--line);
  border-left: 3px solid var(--accent);
  border-radius: var(--radius-md);
  background: var(--surface-strong);
  color: var(--ink-soft);
  font-size: 13px;
  line-height: 1.65;
}

.handoff-risk strong {
  color: var(--ink);
}

.handoff-ready,
.handoff-links {
  margin-top: 24px;
  padding-top: 22px;
  border-top: 1px solid var(--line);
}

.handoff-progress-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  justify-content: space-between;
  gap: 10px;
}

.handoff-progress-head h3,
.handoff-links-head h3 {
  margin: 0;
  font-size: 20px;
}

.handoff-progress-count {
  color: var(--accent-strong);
  font-size: 14px;
  font-weight: 600;
}

.handoff-meter {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 8px;
  margin-top: 14px;
}

.handoff-meter span {
  height: 10px;
  border-radius: 999px;
  background: var(--surface-strong);
  transition: background var(--normal) var(--ease);
}

.handoff-meter span.is-on {
  background: var(--accent);
}

.handoff-ready-list {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
  margin: 18px 0 0;
  padding: 0;
  list-style: none;
}

.handoff-ready-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  padding: 16px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.handoff-ready-row.is-ok {
  background: var(--surface);
}

.handoff-ready-mark {
  display: grid;
  flex-shrink: 0;
  width: 34px;
  height: 34px;
  border: 1px solid var(--line-strong);
  border-radius: 50%;
  background: var(--surface);
  color: var(--muted-strong);
  font-family: var(--font-mono);
  font-size: 13px;
  font-weight: 600;
  place-items: center;
}

.handoff-ready-row.is-ok .handoff-ready-mark {
  border-color: var(--accent);
  background: var(--accent);
  color: var(--accent-ink);
}

.handoff-ready-copy {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 4px;
  min-width: 160px;
}

.handoff-ready-label {
  color: var(--ink);
  font-size: 14px;
  line-height: 1.5;
}

.handoff-ready-hint {
  color: var(--muted);
  font-size: 12px;
  line-height: 1.5;
}

.handoff-fix,
.handoff-retry {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 0;
  border: 0;
  background: none;
  color: var(--accent-strong);
  font: inherit;
  font-size: 13px;
  font-weight: 600;
  text-decoration: underline;
  cursor: pointer;
}

.handoff-live {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 16px 18px;
  border: 1px solid color-mix(in srgb, var(--accent) 35%, var(--line));
  border-radius: var(--radius-md);
  background: var(--accent-soft);
}

.handoff-live-mark {
  display: grid;
  flex-shrink: 0;
  width: 40px;
  height: 40px;
  border-radius: 50%;
  background: var(--accent);
  color: var(--accent-ink);
  place-items: center;
}

.handoff-live strong {
  display: block;
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 500;
}

.handoff-live p {
  margin: 3px 0 0;
  color: var(--ink-soft);
  font-size: 13px;
  line-height: 1.55;
}

.handoff-warn {
  margin: 12px 0 0;
  padding: 12px 14px;
  border: 1px dashed var(--line-strong);
  border-radius: var(--radius-sm);
  color: var(--ink-soft);
  font-size: 13px;
  line-height: 1.6;
}

.handoff-links-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
  margin-top: 22px;
}

.handoff-link-total {
  color: var(--muted);
  font-size: 13px;
}

.handoff-link-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
  margin: 14px 0 0;
  padding: 0;
  list-style: none;
}

.handoff-link {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 18px;
  padding: 16px 18px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.handoff-link.is-revoked {
  border-style: dashed;
  background: var(--surface);
}

.handoff-link-main {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-width: 0;
}

.handoff-link-head,
.handoff-link-times {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 12px;
}

.handoff-link-meta {
  color: var(--muted-strong);
  font-size: 13px;
}

.handoff-link-count {
  display: flex;
  flex-shrink: 0;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  min-width: 82px;
  padding-left: 18px;
  border-left: 1px solid var(--line);
}

.handoff-link-count strong {
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 34px;
  font-weight: 500;
  line-height: 1;
}

.handoff-link-count span {
  color: var(--muted);
  font-size: 12px;
}

.handoff-secret {
  margin: 14px 0 0;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.65;
}

.handoff-done {
  margin: 12px 0 0;
  color: var(--accent-strong);
  font-size: 14px;
  font-weight: 600;
}

.handoff-revoke {
  margin-top: 16px;
}

.handoff-confirm {
  margin: 0;
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1.6;
}

.handoff-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 10px;
}

.handoff-error {
  margin: 12px 0 0;
  color: var(--danger);
  font-size: 13px;
}

.handoff-empty {
  margin: 14px 0 0;
  color: var(--muted);
  font-size: 14px;
}

@media (max-width: 820px) {
  .handoff-head {
    flex-direction: column;
  }

  .handoff-ready-list {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 560px) {
  .handoff-link {
    align-items: flex-start;
    flex-direction: column;
  }

  .handoff-link-count {
    flex-direction: row;
    align-items: baseline;
    gap: 8px;
    padding-top: 10px;
    padding-left: 0;
    border-top: 1px solid var(--line);
    border-left: 0;
  }

  .handoff-link-count strong {
    font-size: 28px;
  }
}

.handoff-local-warn {
  margin: 0 0 14px;
  padding: 13px 15px;
  border: 1px solid color-mix(in srgb, var(--warning) 48%, var(--line));
  border-radius: var(--radius-md, 10px);
  background: color-mix(in srgb, var(--warning) 10%, var(--surface));
}

.handoff-local-warn strong {
  display: block;
  margin-bottom: 4px;
  font-size: 13px;
}

.handoff-local-warn p {
  margin: 0;
  color: var(--muted-strong);
  font-size: 12px;
  line-height: 1.7;
}

.handoff-offline {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px 16px;
  margin: 0 0 14px;
  padding: 13px 15px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md, 10px);
  background: var(--surface-soft);
}

.handoff-offline > div {
  flex: 1 1 240px;
  min-width: 0;
}

.handoff-offline strong {
  display: block;
  margin-bottom: 3px;
  font-size: 13px;
}

.handoff-offline p {
  margin: 0;
  color: var(--muted);
  font-size: 12px;
  line-height: 1.65;
}

.handoff-offline .handoff-error {
  flex-basis: 100%;
  margin: 0;
}

.handoff-offline-link {
  flex-basis: 100%;
  color: var(--accent-strong);
  font-size: 12px;
  overflow-wrap: anywhere;
}

.handoff-passcode {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(280px, 360px);
  gap: 14px 24px;
  align-items: center;
  margin-top: 18px;
  padding: 18px 20px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-strong);
}

.handoff-passcode-copy strong {
  display: block;
  margin: 4px 0 2px;
  font-size: 16px;
  color: var(--ink);
}

.handoff-passcode-copy p {
  margin: 0;
  color: var(--ink-soft);
  font-size: 13px;
  line-height: 1.65;
}

.handoff-passcode-form {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: center;
}

.handoff-passcode-input {
  flex: 1 1 150px;
  min-width: 0;
  height: 36px;
  padding: 0 11px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  font-size: 14px;
  letter-spacing: 0.08em;
}

.handoff-passcode-input:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.handoff-passcode .handoff-error,
.handoff-passcode .handoff-done,
.handoff-passcode-hint {
  grid-column: 1 / -1;
  margin: 0;
}

.handoff-passcode-hint {
  color: var(--muted);
  font-size: 12px;
  line-height: 1.6;
}

@media (max-width: 720px) {
  .handoff-passcode {
    grid-template-columns: 1fr;
    padding: 16px;
  }
}

.handoff-chain {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 24px minmax(0, 1fr) 24px minmax(0, 1fr);
  align-items: stretch;
  gap: 0;
  margin: 16px 0 14px;
  padding: 0;
  list-style: none;
}

.handoff-chain-step {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 11px 12px;
  border: 1px solid var(--line);
  border-radius: 13px;
  background: var(--bg-elevated);
}

.handoff-chain-step.is-done {
  border-color: color-mix(in srgb, var(--sage) 40%, var(--line));
  background: var(--sage-soft);
}

.handoff-chain-icon {
  display: grid;
  flex-shrink: 0;
  width: 36px;
  height: 36px;
  border-radius: 11px;
  background: var(--accent-soft);
  color: var(--accent);
  place-items: center;
}

.handoff-chain-step.is-done .handoff-chain-icon {
  background: var(--surface);
  color: var(--sage);
}

.handoff-chain-step > div {
  min-width: 0;
}

.handoff-chain-num {
  display: block;
  color: var(--muted);
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: 0.08em;
  line-height: 1.2;
}

.handoff-chain-step strong {
  display: block;
  margin-top: 1px;
  color: var(--ink);
  font-size: 13px;
  font-weight: 800;
  line-height: 1.35;
}

.handoff-chain-step small {
  display: block;
  margin-top: 2px;
  color: var(--muted);
  font-size: 11.5px;
  line-height: 1.45;
}

.handoff-chain-arrow {
  display: grid;
  color: var(--line-strong);
  place-items: center;
}

@media (max-width: 760px) {
  .handoff-chain {
    grid-template-columns: 1fr;
    gap: 6px;
  }

  .handoff-chain-arrow {
    display: none;
  }
}

@media print {
  .handoff-chain {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
}

</style>
