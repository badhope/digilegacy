<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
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

const activeLinks = computed(() => (status.value?.links ?? []).filter((link) => !link.revokedAt));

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
      path: "/settings",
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

onMounted(() => {
  void load();
});
</script>

<template>
  <section id="handoff" class="handoff-section" aria-labelledby="handoff-title">
    <div class="handoff-head">
      <div>
        <span class="eyebrow">{{ t("handoff.eyebrow") }}</span>
        <h2 id="handoff-title">{{ t("handoff.title") }}</h2>
        <p class="handoff-sub">{{ t("handoff.subtitle") }}</p>
      </div>
      <StatusPill
        v-if="status"
        :tone="status.released ? 'ready' : 'planned'"
        :label="status.released ? t('handoff.status.released') : t('handoff.status.pending')"
      />
    </div>

    <p class="handoff-note">{{ t("handoff.note") }}</p>

    <p v-if="loadError" class="handoff-error" role="alert">
      {{ loadError }}
      <button type="button" class="handoff-retry" @click="load">{{ t("handoff.retry") }}</button>
    </p>
    <p v-else-if="loading" class="handoff-empty">{{ t("handoff.loading") }}</p>

    <template v-else-if="status">
      <div v-if="!status.released" class="handoff-ready">
        <h3>{{ t("handoff.ready.title") }}</h3>
        <ul class="handoff-ready-list">
          <li v-for="item in checklist" :key="item.key" class="handoff-ready-row">
            <StatusPill
              :tone="item.ok ? 'ready' : 'planned'"
              :label="item.ok ? t('handoff.ready.ok') : t('handoff.ready.todo')"
            />
            <span class="handoff-ready-label">{{ item.label }}</span>
            <button
              v-if="!item.ok && item.path"
              type="button"
              class="handoff-fix"
              @click="router.push(item.path)"
            >
              {{ item.fix }}
            </button>
            <span v-else-if="!item.ok" class="handoff-ready-hint">{{ t("handoff.ready.baseUrlHint") }}</span>
          </li>
        </ul>
      </div>

      <div v-else class="handoff-links">
        <p v-if="status.heirsWithEmail === 0" class="handoff-warn" role="alert">{{ t("handoff.warn.email") }}</p>
        <p v-if="!status.channelConfigured" class="handoff-warn" role="alert">{{ t("handoff.warn.channel") }}</p>

        <div class="handoff-links-head">
          <h3>{{ t("handoff.links.title") }}</h3>
          <span class="mono">{{ t("handoff.links.count", { total: status.links.length }) }}</span>
        </div>

        <p v-if="!status.links.length" class="handoff-empty">{{ t("handoff.released.empty") }}</p>
        <ol v-else class="handoff-link-list">
          <li
            v-for="link in status.links"
            :key="link.id"
            class="handoff-link"
            :class="{ 'is-revoked': Boolean(link.revokedAt) }"
          >
            <div class="handoff-link-head">
              <StatusPill
                :tone="link.revokedAt ? 'danger' : 'ready'"
                :label="link.revokedAt ? t('handoff.link.revoked') : t('handoff.link.active')"
              />
              <span class="handoff-link-meta">{{ t("handoff.link.created", { when: formatTime(link.createdAt) }) }}</span>
              <span class="handoff-link-meta">{{ t("handoff.link.uses", { count: link.useCount }) }}</span>
              <span class="handoff-link-meta">
                {{ link.lastUsedAt ? t("handoff.link.lastUsed", { when: formatTime(link.lastUsedAt) }) : t("handoff.link.neverUsed") }}
              </span>
              <span v-if="link.revokedAt" class="handoff-link-meta">
                {{ t("handoff.link.revokedAt", { when: formatTime(link.revokedAt) }) }}
              </span>
            </div>
          </li>
        </ol>

        <p class="handoff-secret">{{ t("handoff.secret") }}</p>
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
  margin-top: 26px;
  padding: 22px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  scroll-margin-top: 20px;
}

.handoff-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}

.handoff-head h2 {
  margin: 4px 0 0;
  font-size: 24px;
}

.handoff-sub {
  margin: 6px 0 0;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.7;
}

.handoff-note {
  margin: 10px 0 0;
  color: var(--muted);
  font-size: 10px;
  line-height: 1.6;
}

.handoff-ready,
.handoff-links {
  margin-top: 18px;
  padding-top: 16px;
  border-top: 1px solid var(--line);
}

.handoff-ready h3,
.handoff-links-head h3 {
  margin: 0;
  font-size: 17px;
}

.handoff-links-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  color: var(--muted);
  font-size: 10px;
}

.handoff-ready-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 12px 0 0;
  padding: 0;
  list-style: none;
}

.handoff-ready-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.handoff-ready-label {
  flex: 1;
  min-width: 180px;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.6;
}

.handoff-ready-hint {
  color: var(--muted);
  font-size: 10px;
  line-height: 1.5;
}

.handoff-fix,
.handoff-retry {
  border: 0;
  background: none;
  color: var(--accent-strong);
  font: inherit;
  font-size: 11px;
  text-decoration: underline;
  cursor: pointer;
}

.handoff-warn {
  margin: 10px 0 0;
  padding: 10px 12px;
  border: 1px dashed var(--line);
  border-radius: var(--radius-sm);
  color: var(--ink-soft);
  font-size: 11px;
  line-height: 1.6;
}

.handoff-link-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin: 12px 0 0;
  padding: 0;
  list-style: none;
}

.handoff-link {
  padding: 12px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.handoff-link.is-revoked {
  border-style: dashed;
  background: var(--surface);
}

.handoff-link-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
}

.handoff-link-meta {
  color: var(--muted);
  font-size: 11px;
}

.handoff-secret {
  margin: 12px 0 0;
  color: var(--muted);
  font-size: 10px;
  line-height: 1.6;
}

.handoff-done {
  margin: 10px 0 0;
  color: var(--accent-strong);
  font-size: 11px;
}

.handoff-revoke {
  margin-top: 14px;
}

.handoff-confirm {
  margin: 0;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.6;
}

.handoff-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 10px;
}

.handoff-error {
  margin: 10px 0 0;
  color: var(--danger, #b33a3a);
  font-size: 11px;
}

.handoff-empty {
  margin: 14px 0 0;
  color: var(--muted);
  font-size: 12px;
}

@media (max-width: 780px) {
  .handoff-head {
    flex-direction: column;
  }
}
</style>