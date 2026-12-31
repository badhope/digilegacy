<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import ErrorState from "@/shared/ui/ErrorState.vue";
import JourneyTrack from "@/shared/ui/JourneyTrack.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import ProgressRing from "@/shared/ui/ProgressRing.vue";
import SectionCard from "@/shared/ui/SectionCard.vue";
import SkeletonBlock from "@/shared/ui/SkeletonBlock.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { formatDate } from "@/shared/format";
import { useI18n } from "@/platform/i18n";
import { useResource } from "@/platform/useResource";
import { platformClient } from "@/platform/client";
import type { HeirDraft, NotificationItem, TriggerEvent } from "@/platform/types";
import { loadPlan } from "./api";

const router = useRouter();
const { t, locale } = useI18n();
const { data, loading, error, reload, refresh } = useResource(loadPlan);

const heirCount = computed(() => data.value?.heirs.length ?? 0);
const missingEmails = computed(() => (data.value?.heirs ?? []).filter((heir) => !heir.email.trim()).length);
const triggerMode = computed(() => {
  const mode = data.value?.trigger.mode ?? "";
  return mode === "dms" ? t("planning.trigger.mode.dms") : mode;
});
const triggerStatus = computed(() => {
  const status = data.value?.trigger.status ?? "";
  const key = `planning.trigger.status.${status}`;
  return t(key) === key ? status : t(key);
});
const triggerEnabled = computed(() => Boolean(data.value) && data.value?.trigger.status !== "off");
const holderReady = computed(() => Boolean(data.value?.holder.name.trim()));
// "Ready" must match the handoff checklist: an heir without an email cannot
// receive the final notice, so heirs are only ready when everyone is reachable.
const heirsReady = computed(() => heirCount.value > 0 && missingEmails.value === 0);
const triggerPaused = computed(() => data.value?.trigger.status === "paused");
const doneCount = computed(
  () => [holderReady.value, heirsReady.value, triggerEnabled.value].filter(Boolean).length,
);
const readinessPercent = computed(() => Math.round((doneCount.value / 3) * 100));
const readinessNote = computed(() =>
  doneCount.value >= 3
    ? t("planning.readiness.complete")
    : t("planning.readiness.remaining", { count: 3 - doneCount.value }),
);
const triggerTone = computed<"ready" | "planned" | "warn" | "danger">(() => {
  const status = data.value?.trigger.status ?? "off";
  if (status === "paused") return "warn";
  if (status === "triggered") return "danger";
  if (status === "armed") return "ready";
  return "planned";
});
const readinessSteps = computed(() => {
  const value = data.value;
  if (!value) return [];
  return [
    {
      key: "holder",
      label: t("planning.stage.holder"),
      note: holderReady.value ? value.holder.name : t("planning.stage.holderNote"),
      state: holderReady.value ? ("done" as const) : ("todo" as const),
    },
    {
      key: "heirs",
      label: t("planning.stage.heirs"),
      note: heirCount.value
        ? missingEmails.value
          ? t("planning.stage.heirsWarn", { count: missingEmails.value })
          : t("planning.stage.heirsNote", { count: heirCount.value })
        : t("planning.stage.todo"),
      state: !heirCount.value ? ("todo" as const) : missingEmails.value ? ("warn" as const) : ("done" as const),
    },
    {
      key: "trigger",
      label: t("planning.stage.trigger"),
      note: triggerEnabled.value
        ? t("planning.stage.triggerNote", { days: value.trigger.days })
        : t("planning.stage.triggerOff"),
      state: triggerEnabled.value ? (triggerPaused.value ? ("warn" as const) : ("done" as const)) : ("todo" as const),
    },
  ];
});
const flowSteps = computed(() => {
  const trigger = data.value?.trigger;
  if (!trigger) return [];
  const enabled = trigger.status !== "off";
  const sent = notifications.value.some((item) => item.status === "sent");
  return [
    {
      key: "enable",
      label: t("planning.trigger.step1"),
      note: t("planning.trigger.step1Note"),
      state: enabled ? (trigger.status === "paused" ? ("warn" as const) : ("done" as const)) : ("todo" as const),
    },
    {
      key: "wait",
      label: t("planning.trigger.step2"),
      note: t("planning.trigger.step2Note"),
      state: trigger.stage >= 1 ? ("done" as const) : enabled ? ("active" as const) : ("todo" as const),
    },
    {
      key: "notify",
      label: t("planning.trigger.step3"),
      note: t("planning.trigger.step3Note"),
      state: sent ? ("done" as const) : trigger.stage >= 1 ? ("active" as const) : ("todo" as const),
    },
    {
      key: "family",
      label: t("planning.trigger.step4"),
      note: t("planning.trigger.step4Note"),
      state: sent ? ("active" as const) : ("todo" as const),
      to: "/deliverables",
    },
  ];
});

const acting = ref(false);
const actionError = ref("");
const notice = ref("");
const draftDays = ref(30);
const draftEnabled = ref(false);
const triggerBusy = ref(false);
const triggerError = ref("");
const triggerNotice = ref("");
const events = ref<TriggerEvent[]>([]);
const eventsLoading = ref(false);
const eventsError = ref("");
const notifications = ref<NotificationItem[]>([]);
const notificationsLoading = ref(false);
const notificationsError = ref("");
const notificationsNotice = ref("");
const notifying = ref(false);
const profileEditing = ref(false);
const profileName = ref("");
const profileEmail = ref("");
const profileBusy = ref(false);
const profileError = ref("");
const profileNotice = ref("");
const heirsEditing = ref(false);
const heirDrafts = ref<HeirDraft[]>([]);
const heirsBusy = ref(false);
const heirsError = ref("");
const heirsNotice = ref("");

watch(
  data,
  (value) => {
    if (!value) return;
    draftDays.value = value.trigger.days;
    draftEnabled.value = value.trigger.status !== "off";
  },
  { immediate: true },
);

async function loadEvents() {
  eventsLoading.value = true;
  eventsError.value = "";
  try {
    const envelope = await platformClient.triggerEvents({ limit: 10 });
    if (!envelope.success || !envelope.data) {
      eventsError.value = envelope.message || envelope.code;
      return;
    }
    events.value = envelope.data.items;
  } catch (cause) {
    eventsError.value = cause instanceof Error ? cause.message : "trigger events failed";
  } finally {
    eventsLoading.value = false;
  }
}

async function loadNotifications() {
  notificationsLoading.value = true;
  notificationsError.value = "";
  try {
    const envelope = await platformClient.listNotifications({ limit: 10 });
    if (!envelope.success || !envelope.data) {
      notificationsError.value = envelope.message || envelope.code;
      return;
    }
    notifications.value = envelope.data.items;
  } catch (cause) {
    notificationsError.value = cause instanceof Error ? cause.message : "notifications failed";
  } finally {
    notificationsLoading.value = false;
  }
}

onMounted(() => {
  void loadEvents();
  void loadNotifications();
});

function notificationStatus(status: string): string {
  const key = `planning.notification.status.${status}`;
  return t(key) === key ? status : t(key);
}

function notificationTone(status: string): "ready" | "planned" | "danger" | "warn" {
  if (status === "sent") return "ready";
  if (status === "failed") return "danger";
  if (status === "blocked") return "warn";
  return "planned";
}

async function sendNotifications() {
  notifying.value = true;
  notificationsNotice.value = "";
  notificationsError.value = "";
  try {
    const envelope = await platformClient.sendNotifications({ retryFailed: true });
    if (!envelope.success || !envelope.data) {
      notificationsError.value = envelope.code === "AUTH_REQUIRED" ? t("runs.detail.tokenRequired") : envelope.message || envelope.code;
      return;
    }
    const result = envelope.data;
    notificationsNotice.value = result.configured
      ? t("planning.notifications.sent", { sent: result.sent, failed: result.failed, pending: result.pending })
      : t("planning.notifications.notConfigured");
    await loadNotifications();
  } catch (cause) {
    notificationsError.value = cause instanceof Error ? cause.message : "notification send failed";
  } finally {
    notifying.value = false;
  }
}

function eventKind(kind: string): string {
  const key = `planning.event.kind.${kind}`;
  return t(key) === key ? kind : t(key);
}

async function saveTrigger(pauseDays?: number) {
  triggerBusy.value = true;
  triggerError.value = "";
  triggerNotice.value = "";
  try {
    const args: { enabled: boolean; days: number; pauseDays?: number } = {
      enabled: draftEnabled.value,
      days: Number(draftDays.value),
    };
    if (pauseDays !== undefined) args.pauseDays = pauseDays;
    const envelope = await platformClient.configureTrigger(args);
    if (!envelope.success || !envelope.data) {
      triggerError.value = envelope.code === "AUTH_REQUIRED" ? t("runs.detail.tokenRequired") : envelope.message || envelope.code;
      return;
    }
    triggerNotice.value =
      pauseDays === 0
        ? t("planning.trigger.resumed")
        : pauseDays
          ? t("planning.trigger.pausedFor", { days: pauseDays })
          : t("planning.trigger.saved");
    await refresh();
    await loadEvents();
  } catch (cause) {
    triggerError.value = cause instanceof Error ? cause.message : "trigger update failed";
  } finally {
    triggerBusy.value = false;
  }
}

async function togglePause() {
  draftEnabled.value = true;
  await saveTrigger(data.value?.trigger.status === "paused" ? 0 : 7);
}

async function evaluateTrigger() {
  triggerBusy.value = true;
  triggerError.value = "";
  triggerNotice.value = "";
  try {
    const envelope = await platformClient.evaluateTrigger();
    if (!envelope.success || !envelope.data) {
      triggerError.value = envelope.code === "AUTH_REQUIRED" ? t("runs.detail.tokenRequired") : envelope.message || envelope.code;
      return;
    }
    triggerNotice.value = t("planning.trigger.evaluated", { status: triggerStatus.value });
    await refresh();
    await loadEvents();
    await loadNotifications();
  } catch (cause) {
    triggerError.value = cause instanceof Error ? cause.message : "trigger evaluation failed";
  } finally {
    triggerBusy.value = false;
  }
}

async function checkIn() {
  acting.value = true;
  actionError.value = "";
  notice.value = "";
  try {
    const envelope = await platformClient.checkin();
    if (!envelope.success || !envelope.data) {
      actionError.value = envelope.code === "AUTH_REQUIRED" ? t("runs.detail.tokenRequired") : envelope.message || envelope.code;
      return;
    }
    notice.value = t("planning.checkin.done", { date: formatDate(envelope.data.checkedInAt, locale.value) });
    await refresh();
  } catch (cause) {
    actionError.value = cause instanceof Error ? cause.message : "check-in failed";
  } finally {
    acting.value = false;
  }
}

function startProfileEdit() {
  profileName.value = data.value?.holder.name ?? "";
  profileEmail.value = data.value?.holder.email ?? "";
  profileError.value = "";
  profileNotice.value = "";
  profileEditing.value = true;
}

async function saveProfile() {
  const name = profileName.value.trim();
  if (!name) {
    profileError.value = t("planning.form.nameRequired");
    return;
  }
  const email = profileEmail.value.trim();
  if (email && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
    profileError.value = t("planning.profile.emailInvalid");
    return;
  }
  profileBusy.value = true;
  profileError.value = "";
  try {
    const envelope = await platformClient.setPlanProfile(name, email);
    if (!envelope.success || !envelope.data) {
      profileError.value =
        envelope.code === "AUTH_REQUIRED"
          ? t("runs.detail.tokenRequired")
          : envelope.message || envelope.code;
      return;
    }
    data.value = envelope.data;
    profileEditing.value = false;
    profileNotice.value = t("planning.profile.saved");
  } catch (cause) {
    profileError.value = cause instanceof Error ? cause.message : "profile update failed";
  } finally {
    profileBusy.value = false;
  }
}

function startHeirsEdit(addBlank = false) {
  heirDrafts.value = (data.value?.heirs ?? []).map((heir) => ({
    id: heir.id,
    name: heir.name,
    role: heir.role === "executor" ? "" : heir.role,
    email: heir.email,
    phone: heir.phone,
    isExecutor: heir.role === "executor",
  }));
  heirsError.value = "";
  heirsNotice.value = "";
  heirsEditing.value = true;
  if (!heirDrafts.value.length || addBlank) addHeirDraft();
}

function addHeirDraft() {
  if (heirDrafts.value.length >= 20) {
    heirsError.value = t("planning.form.maxHeirs");
    return;
  }
  heirDrafts.value.push({ name: "", role: "", email: "", phone: "", isExecutor: false });
}

function removeHeirDraft(index: number) {
  heirDrafts.value.splice(index, 1);
}

function toggleExecutor(index: number) {
  const next = !heirDrafts.value[index]?.isExecutor;
  heirDrafts.value.forEach((heir, current) => {
    heir.isExecutor = next && current === index;
  });
}

async function saveHeirs() {
  const drafts = heirDrafts.value.map((heir) => ({
    id: heir.id,
    name: heir.name.trim(),
    role: (heir.role ?? "").trim(),
    email: (heir.email ?? "").trim(),
    phone: (heir.phone ?? "").trim(),
    isExecutor: Boolean(heir.isExecutor),
  }));
  if (drafts.some((heir) => !heir.name)) {
    heirsError.value = t("planning.form.nameRequired");
    return;
  }
  heirsBusy.value = true;
  heirsError.value = "";
  try {
    const envelope = await platformClient.setPlanHeirs(
      drafts.map((heir) => ({
        ...(heir.id ? { id: heir.id } : {}),
        name: heir.name,
        role: heir.role,
        email: heir.email,
        phone: heir.phone,
        isExecutor: heir.isExecutor,
      })),
    );
    if (!envelope.success || !envelope.data) {
      heirsError.value =
        envelope.code === "AUTH_REQUIRED"
          ? t("runs.detail.tokenRequired")
          : envelope.message || envelope.code;
      return;
    }
    data.value = envelope.data;
    heirsEditing.value = false;
    heirsNotice.value = t("planning.heirs.saved");
  } catch (cause) {
    heirsError.value = cause instanceof Error ? cause.message : "heirs update failed";
  } finally {
    heirsBusy.value = false;
  }
}
</script>

<template>
  <div class="planning-page">
    <PageHeader :eyebrow="t('planning.eyebrow')" :title="t('planning.title')" :description="t('planning.description')" />

    <div v-if="loading" class="planning-loading" aria-busy="true">
      <div class="readiness-skeleton">
        <SkeletonBlock width="112px" height="112px" rounded />
        <div class="readiness-skeleton-copy">
          <SkeletonBlock width="160px" height="14px" />
          <SkeletonBlock width="240px" height="30px" />
          <SkeletonBlock width="300px" height="14px" />
        </div>
      </div>
      <div class="plans-skeleton">
        <div v-for="index in 2" :key="index" class="plan-skeleton">
          <SkeletonBlock width="100px" height="13px" />
          <SkeletonBlock width="220px" height="28px" />
          <SkeletonBlock width="100%" height="72px" />
        </div>
      </div>
    </div>

    <ErrorState
      v-else-if="error"
      :title="t('error.generic')"
      :message="error"
      :retry-label="t('common.retry')"
      @retry="reload"
    />

    <template v-else-if="data">
      <section class="readiness-panel" aria-labelledby="readiness-title">
        <div class="readiness-intro">
          <ProgressRing :value="readinessPercent" :label="t('planning.readiness.ring', { count: readinessPercent })" :size="108" />
          <div class="readiness-copy">
            <span class="readiness-kicker">{{ t("planning.readiness.label") }}</span>
            <h2 id="readiness-title">{{ t("planning.readiness.score", { done: doneCount, total: 3 }) }}</h2>
            <p>{{ readinessNote }}</p>
          </div>
        </div>
        <JourneyTrack :steps="readinessSteps" :ariaLabel="t('planning.readiness.label')" />
      </section>

      <div class="people-grid">
        <SectionCard :title="t('planning.holder')" :subtitle="t('planning.updated')">
          <template #action>
            <AppButton v-if="!profileEditing" variant="ghost" size="sm" @click="startProfileEdit">
              {{ t("planning.profile.edit") }}
            </AppButton>
          </template>
          <div v-if="profileEditing" class="edit-form">
            <label class="form-field">
              <span>{{ t("planning.profile.name") }}</span>
              <input v-model="profileName" type="text" maxlength="120" @keyup.enter="saveProfile" />
            </label>
            <label class="form-field">
              <span>{{ t("planning.profile.email") }}</span>
              <input v-model="profileEmail" type="email" maxlength="254" autocomplete="email" @keyup.enter="saveProfile" />
              <small class="form-hint">{{ t("planning.profile.emailHint") }}</small>
            </label>
            <div class="form-actions">
              <AppButton variant="primary" size="sm" :disabled="profileBusy" @click="saveProfile">
                {{ profileBusy ? t("planning.form.saving") : t("common.save") }}
              </AppButton>
              <AppButton variant="ghost" size="sm" :disabled="profileBusy" @click="profileEditing = false">
                {{ t("planning.form.cancel") }}
              </AppButton>
            </div>
            <div v-if="profileError" class="form-error" role="alert">{{ profileError }}</div>
          </div>
          <div v-else class="holder-block">
            <span class="holder-mark"><AppIcon name="shield" :size="24" /></span>
            <div>
              <h3>{{ data.holder.name || t("planning.holder.empty") }}</h3>
              <p v-if="data.holder.email" class="holder-email">{{ data.holder.email }}</p>
              <p class="mono">{{ formatDate(data.holder.updatedAt, locale) }}</p>
            </div>
          </div>
          <div v-if="profileNotice" class="trigger-notice" role="status">{{ profileNotice }}</div>
        </SectionCard>

        <SectionCard :title="t('planning.heirs')" :subtitle="`${heirCount} ${t('overview.unit.people')}`">
          <template #action>
            <AppButton
              v-if="!heirsEditing"
              variant="ghost"
              size="sm"
              @click="startHeirsEdit(!heirCount)"
            >
              {{ heirCount ? t("planning.heirs.manage") : t("planning.heirs.add") }}
            </AppButton>
          </template>
          <div v-if="heirsEditing" class="edit-form heir-edit-form">
            <div v-for="(heir, index) in heirDrafts" :key="heir.id ?? `new-${index}`" class="heir-edit-row">
              <label class="form-field">
                <span>{{ t("planning.heirs.name") }}</span>
                <input v-model="heir.name" type="text" maxlength="120" />
              </label>
              <label class="form-field">
                <span>{{ t("planning.heirs.role") }}</span>
                <input v-model="heir.role" type="text" maxlength="80" />
              </label>
              <label class="form-field">
                <span>{{ t("planning.heirs.email") }}</span>
                <input v-model="heir.email" type="email" maxlength="254" autocomplete="email" />
              </label>
              <label class="form-field">
                <span>{{ t("planning.heirs.phone") }}</span>
                <input v-model="heir.phone" type="tel" maxlength="40" autocomplete="tel" />
              </label>
              <label class="executor-toggle">
                <input
                  type="checkbox"
                  :checked="Boolean(heir.isExecutor)"
                  @change="toggleExecutor(index)"
                />
                <span>{{ t("planning.heirs.executor") }}</span>
              </label>
              <AppButton variant="ghost" size="sm" :disabled="heirsBusy" @click="removeHeirDraft(index)">
                {{ t("planning.heirs.remove") }}
              </AppButton>
            </div>
            <AppButton variant="ghost" size="sm" :disabled="heirsBusy || heirDrafts.length >= 20" @click="addHeirDraft">
              {{ t("planning.heirs.add") }}
            </AppButton>
            <p class="form-note">{{ t("planning.heirs.note") }}</p>
            <div v-if="heirsError" class="form-error" role="alert">{{ heirsError }}</div>
            <div class="form-actions">
              <AppButton variant="primary" size="sm" :disabled="heirsBusy" @click="saveHeirs">
                {{ heirsBusy ? t("planning.form.saving") : t("common.save") }}
              </AppButton>
              <AppButton variant="ghost" size="sm" :disabled="heirsBusy" @click="heirsEditing = false">
                {{ t("planning.form.cancel") }}
              </AppButton>
            </div>
          </div>
          <template v-else>
            <div v-if="!heirCount" class="heir-empty">{{ t("planning.heirs.empty") }}</div>
            <div v-else class="heir-list">
              <div v-for="heir in data.heirs" :key="heir.id" class="heir-row">
                <span class="heir-avatar">{{ heir.name.slice(0, 1) }}</span>
                <span class="heir-copy">
                  <strong>{{ heir.name }}</strong>
                  <small v-if="heir.role">{{ heir.role === "executor" ? t("planning.heirs.executor") : heir.role }}</small>
                  <small v-if="heir.email">{{ heir.email }}</small>
                  <small v-else class="heir-contact-warning">{{ t("planning.heirs.emailMissing") }}</small>
                  <small v-if="heir.phone">{{ heir.phone }}</small>
                </span>
              </div>
            </div>
            <div v-if="heirsNotice" class="trigger-notice" role="status">{{ heirsNotice }}</div>
          </template>
        </SectionCard>
      </div>

      <SectionCard class="trigger-card" :title="t('planning.trigger')" :subtitle="t('planning.trigger.status')">
        <div class="trigger-summary">
          <div class="trigger-mode">
            <span class="trigger-mode-mark" aria-hidden="true"><AppIcon name="clock" :size="20" /></span>
            <div>
              <span class="trigger-mode-kicker">{{ t("planning.trigger.mode") }}</span>
              <strong>{{ triggerMode }}</strong>
            </div>
          </div>
          <StatusPill :tone="triggerTone" :label="triggerStatus" />
          <div class="trigger-meta">
            <div>
              <span>{{ t("planning.trigger.days") }}</span>
              <strong>{{ data.trigger.days }}</strong>
            </div>
            <div>
              <span>{{ t("planning.checkin.last") }}</span>
              <strong>{{ formatDate(data.trigger.lastCheckIn, locale) }}</strong>
            </div>
            <div>
              <span>{{ t("planning.checkin.next") }}</span>
              <strong>{{ formatDate(data.trigger.nextCheckAt, locale) }}</strong>
            </div>
            <div>
              <span>{{ t("planning.trigger.stage") }}</span>
              <strong>{{ data.trigger.stage || "—" }}</strong>
            </div>
            <div v-if="data.trigger.pausedUntil">
              <span>{{ t("planning.trigger.pausedUntil") }}</span>
              <strong>{{ formatDate(data.trigger.pausedUntil, locale) }}</strong>
            </div>
          </div>
        </div>

        <div class="trigger-flow">
          <div class="flow-heading">
            <h3>{{ t("planning.trigger.flow") }}</h3>
            <p>{{ t("planning.trigger.flowNote") }}</p>
          </div>
          <JourneyTrack :steps="flowSteps" :ariaLabel="t('planning.trigger.flow')" />
        </div>

        <div class="trigger-controls">
          <label class="trigger-toggle">
            <input v-model="draftEnabled" type="checkbox" />
            <span>{{ t("planning.trigger.enable") }}</span>
          </label>
          <label class="trigger-days">
            <span>{{ t("planning.trigger.days") }}</span>
            <input v-model.number="draftDays" type="number" min="1" max="365" />
          </label>
          <AppButton variant="ghost" size="sm" :disabled="triggerBusy" @click="saveTrigger()">
            {{ t("common.save") }}
          </AppButton>
          <AppButton variant="ghost" size="sm" :disabled="triggerBusy || !triggerEnabled" @click="togglePause">
            {{ data.trigger.status === "paused" ? t("planning.trigger.resume") : t("planning.trigger.pause") }}
          </AppButton>
          <AppButton variant="ghost" size="sm" :disabled="triggerBusy" @click="evaluateTrigger">
            {{ triggerBusy ? t("planning.trigger.evaluating") : t("planning.trigger.evaluate") }}
          </AppButton>
        </div>
        <div class="trigger-actions-line">
          <AppButton variant="primary" size="sm" :disabled="acting" @click="checkIn">
            {{ acting ? t("planning.checkin.acting") : t("planning.checkin.action") }}
            <AppIcon name="check" :size="14" />
          </AppButton>
          <span class="trigger-foot">
            <AppIcon name="clock" :size="15" />
            <span>{{ t("planning.trigger.note") }}</span>
          </span>
          <span class="trigger-foot">
            <AppIcon name="mail" :size="15" />
            <span>{{ t("planning.trigger.remindNote") }}</span>
          </span>
        </div>
        <div v-if="triggerNotice" class="trigger-notice" role="status">{{ triggerNotice }}</div>
        <div v-else-if="triggerError" class="trigger-error" role="alert">{{ triggerError }}</div>
        <div v-if="notice" class="trigger-notice" role="status">{{ notice }}</div>
        <div v-else-if="actionError" class="trigger-error" role="alert">{{ actionError }}</div>
      </SectionCard>

      <div class="records-grid">
        <SectionCard class="trigger-events" :title="t('planning.events.title')" :subtitle="t('planning.events.subtitle')">
          <div v-if="eventsLoading" class="events-loading" aria-busy="true">
            <SkeletonBlock width="100%" height="48px" />
            <SkeletonBlock width="82%" height="48px" />
            <SkeletonBlock width="70%" height="48px" />
          </div>
          <div v-else-if="eventsError" class="events-error">{{ eventsError }}</div>
          <div v-else-if="!events.length" class="events-empty">{{ t("planning.events.empty") }}</div>
          <div v-else class="event-timeline">
            <div v-for="event in events" :key="event.id" class="event-row">
              <span class="event-dot" />
              <div class="event-copy">
                <div class="event-head">
                  <strong>{{ eventKind(event.kind) }}</strong>
                  <span class="mono">{{ formatDate(event.createdAt, locale) }} · {{ event.stage || "—" }}</span>
                </div>
                <p>{{ event.detail }}</p>
              </div>
            </div>
          </div>
        </SectionCard>

        <SectionCard
          class="notification-outbox"
          :title="t('planning.notifications.title')"
          :subtitle="t('planning.notifications.subtitle')"
        >
          <div class="notification-head">
            <span class="notification-count">{{ t("planning.notifications.count", { count: notifications.length }) }}</span>
            <AppButton variant="secondary" size="sm" :disabled="notifying" @click="sendNotifications">
              {{ notifying ? t("planning.notifications.sending") : t("planning.notifications.send") }}
            </AppButton>
          </div>
          <div v-if="notificationsLoading" class="events-loading" aria-busy="true">
            <SkeletonBlock width="100%" height="48px" />
            <SkeletonBlock width="80%" height="48px" />
          </div>
          <div v-else-if="notificationsError" class="events-error">{{ notificationsError }}</div>
          <div v-else-if="!notifications.length" class="events-empty">{{ t("planning.notifications.empty") }}</div>
          <div v-else class="notification-list">
            <div v-for="item in notifications" :key="item.id" class="notification-row">
              <StatusPill :tone="notificationTone(item.status)" :label="notificationStatus(item.status)" />
              <div class="notification-copy">
                <strong>{{ item.recipient || t("planning.notifications.noRecipient") }}</strong>
                <small>{{ item.recipientRole }} · {{ item.subject }}</small>
                <p v-if="item.lastError">{{ item.lastError }}</p>
              </div>
              <span class="mono notification-time">{{ formatDate(item.createdAt, locale) }}</span>
            </div>
          </div>
          <div v-if="notificationsNotice" class="trigger-notice">{{ notificationsNotice }}</div>
        </SectionCard>
      </div>

      <div class="planning-note">
        <AppButton variant="ghost" size="sm" @click="router.push('/deliverables')">
          {{ t("nav.deliverables") }}
          <AppIcon name="arrow-right" :size="14" />
        </AppButton>
      </div>
    </template>
  </div>
</template>

<style scoped>
.planning-page {
  max-width: var(--content-max);
  margin: 0 auto;
}

.readiness-panel {
  display: grid;
  gap: 22px;
  margin-bottom: 20px;
  padding: clamp(20px, 2.6vw, 30px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background:
    radial-gradient(circle at 100% 0%, color-mix(in srgb, var(--accent) 9%, transparent), transparent 50%),
    var(--surface);
  box-shadow: var(--shadow-sm);
}

.readiness-intro {
  display: flex;
  align-items: center;
  gap: clamp(18px, 2.6vw, 28px);
}

.readiness-copy {
  display: grid;
  gap: 4px;
}

.readiness-kicker {
  color: var(--muted);
  font-size: 13px;
  letter-spacing: 0.04em;
}

.readiness-copy h2 {
  font-family: var(--font-display);
  font-size: clamp(25px, 2.8vw, 33px);
  font-weight: 500;
  line-height: 1.2;
}

.readiness-copy p {
  margin: 4px 0 0;
  color: var(--muted-strong);
  font-size: 14.5px;
  line-height: 1.6;
}

.people-grid {
  display: grid;
  grid-template-columns: minmax(0, 0.82fr) minmax(0, 1.18fr);
  gap: 16px;
  margin-bottom: 16px;
}

.holder-block {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 6px 0 4px;
}

.holder-mark {
  display: grid;
  width: 54px;
  height: 54px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-strong);
  place-items: center;
}

.holder-block h3 {
  font-family: var(--font-display);
  font-size: 27px;
  font-weight: 500;
  line-height: 1.2;
}

.holder-block p {
  margin: 4px 0 0;
  color: var(--muted);
  font-size: 12.5px;
}

.holder-block .holder-email {
  color: var(--accent-strong);
}

.form-hint {
  display: block;
  margin-top: 4px;
  color: var(--muted);
  font-size: 12px;
}

.heir-list {
  display: grid;
  gap: 12px;
}

.heir-row {
  display: flex;
  align-items: flex-start;
  gap: 14px;
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.heir-avatar {
  display: grid;
  flex: 0 0 auto;
  width: 42px;
  height: 42px;
  border-radius: 50%;
  background: var(--clay-soft);
  color: var(--clay);
  font-family: var(--font-display);
  font-size: 19px;
  place-items: center;
}

.heir-copy {
  display: grid;
  gap: 2px;
  min-width: 0;
}

.heir-copy strong {
  font-size: 17px;
  font-weight: 600;
}

.heir-copy small {
  color: var(--muted-strong);
  font-size: 13.5px;
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.heir-copy .heir-contact-warning {
  color: var(--amber);
}

.heir-empty {
  padding: 22px 0;
  color: var(--muted-strong);
  font-size: 15px;
}

.edit-form {
  display: grid;
  gap: 14px;
}

.form-field {
  display: grid;
  gap: 6px;
}

.form-field span {
  color: var(--muted-strong);
  font-size: 13px;
  font-weight: 600;
}

.form-field input {
  width: 100%;
  min-height: 46px;
  padding: 0 14px;
  border: 1px solid var(--line-strong);
  border-radius: var(--radius-sm);
  background: var(--bg-elevated);
  color: var(--ink);
  font-size: 15px;
}

.form-field input:focus {
  border-color: var(--accent);
  outline: 2px solid var(--accent-soft);
  outline-offset: 1px;
}

.heir-edit-row {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
  padding: 16px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.executor-toggle {
  display: flex;
  align-items: center;
  gap: 9px;
  grid-column: 1 / -1;
  min-height: 40px;
  color: var(--ink-soft);
  font-size: 14px;
  cursor: pointer;
}

.executor-toggle input {
  width: 18px;
  height: 18px;
  accent-color: var(--accent);
}

.heir-edit-row > button {
  grid-column: 1 / -1;
  justify-self: start;
}

.form-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}

.form-note {
  margin: 0;
  color: var(--muted);
  font-size: 13.5px;
  line-height: 1.55;
}

.form-error,
.trigger-error,
.events-error {
  padding: 10px 14px;
  border: 1px solid color-mix(in srgb, var(--danger) 35%, var(--line));
  border-radius: var(--radius-sm);
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 14px;
  line-height: 1.5;
}

.trigger-notice {
  margin-top: 12px;
  padding: 10px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1.5;
}

.trigger-card {
  margin-bottom: 16px;
}

.trigger-summary {
  display: grid;
  grid-template-columns: auto auto 1fr;
  align-items: center;
  gap: 16px;
}

.trigger-mode {
  display: flex;
  align-items: center;
  gap: 12px;
}

.trigger-mode-mark {
  display: grid;
  width: 46px;
  height: 46px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-strong);
  place-items: center;
}

.trigger-mode-kicker {
  display: block;
  color: var(--muted);
  font-size: 12.5px;
}

.trigger-mode strong {
  display: block;
  margin-top: 2px;
  font-family: var(--font-display);
  font-size: 22px;
  font-weight: 500;
  line-height: 1.25;
}

.trigger-meta {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 10px;
  grid-column: 1 / -1;
}

.trigger-meta > div {
  display: grid;
  gap: 4px;
  padding: 12px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.trigger-meta span {
  color: var(--muted);
  font-size: 12.5px;
}

.trigger-meta strong {
  font-size: 15px;
  font-weight: 600;
  line-height: 1.35;
}

.trigger-flow {
  margin: 22px 0;
  padding: 20px 0 4px;
  border-top: 1px solid var(--line);
}

.flow-heading {
  margin-bottom: 16px;
}

.flow-heading h3 {
  font-family: var(--font-display);
  font-size: 22px;
  font-weight: 500;
}

.flow-heading p {
  margin: 5px 0 0;
  color: var(--muted-strong);
  font-size: 14px;
  line-height: 1.55;
}

.trigger-controls {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  padding-top: 18px;
  border-top: 1px solid var(--line);
}

.trigger-toggle {
  display: flex;
  align-items: center;
  gap: 9px;
  min-height: 42px;
  padding: 0 14px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface-soft);
  color: var(--ink-soft);
  font-size: 14px;
  cursor: pointer;
}

.trigger-toggle input {
  width: 18px;
  height: 18px;
  accent-color: var(--accent);
}

.trigger-days {
  display: flex;
  align-items: center;
  gap: 9px;
  min-height: 42px;
  padding: 0 14px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface-soft);
  color: var(--muted-strong);
  font-size: 13.5px;
}

.trigger-days input {
  width: 68px;
  min-height: 32px;
  padding: 0 8px;
  border: 1px solid var(--line-strong);
  border-radius: 8px;
  background: var(--bg-elevated);
  color: var(--ink);
  font-size: 15px;
}

.trigger-actions-line {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 14px;
  margin-top: 14px;
}

.trigger-foot {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.5;
}

.records-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}

.events-loading {
  display: grid;
  gap: 10px;
}

.events-empty {
  padding: 12px 0;
  color: var(--muted-strong);
  font-size: 15px;
}

.event-timeline {
  display: grid;
  gap: 16px;
}

.event-row {
  display: flex;
  gap: 13px;
}

.event-dot {
  flex: 0 0 auto;
  width: 10px;
  height: 10px;
  margin-top: 6px;
  border-radius: 50%;
  background: var(--accent);
  box-shadow: 0 0 0 4px var(--accent-soft);
}

.event-copy {
  min-width: 0;
}

.event-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 4px 10px;
}

.event-head strong {
  font-size: 15px;
  font-weight: 600;
}

.event-head span {
  color: var(--muted);
  font-size: 12px;
}

.event-copy p {
  margin: 5px 0 0;
  color: var(--muted-strong);
  font-size: 13.5px;
  line-height: 1.55;
  overflow-wrap: anywhere;
}

.notification-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-bottom: 14px;
}

.notification-count {
  color: var(--muted);
  font-size: 13.5px;
}

.notification-list {
  display: grid;
  gap: 12px;
}

.notification-row {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 8px 12px;
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.notification-copy {
  display: grid;
  gap: 2px;
  min-width: 0;
}

.notification-copy strong {
  font-size: 15px;
  font-weight: 600;
}

.notification-copy small {
  color: var(--muted-strong);
  font-size: 13.5px;
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.notification-copy p {
  margin: 4px 0 0;
  color: var(--danger);
  font-size: 13px;
}

.notification-time {
  grid-column: 1 / -1;
  color: var(--muted);
  font-size: 12px;
}

.planning-note {
  display: flex;
  justify-content: flex-end;
  padding-top: 8px;
}

.planning-loading {
  display: grid;
  gap: 16px;
}

.readiness-skeleton {
  display: flex;
  align-items: center;
  gap: 24px;
  padding: 28px;
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
}

.readiness-skeleton-copy {
  display: grid;
  gap: 10px;
}

.plans-skeleton {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}

.plan-skeleton {
  display: grid;
  gap: 12px;
  padding: 22px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
}

@media (max-width: 960px) {
  .people-grid,
  .records-grid,
  .plans-skeleton {
    grid-template-columns: 1fr;
  }

  .trigger-meta {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 640px) {
  .readiness-intro {
    flex-direction: column;
    align-items: flex-start;
  }

  .trigger-summary {
    grid-template-columns: 1fr;
    gap: 12px;
  }

  .trigger-mode {
    justify-content: flex-start;
  }

  .heir-edit-row {
    grid-template-columns: 1fr;
  }

  .trigger-controls {
    align-items: stretch;
  }

  .trigger-toggle,
  .trigger-days {
    justify-content: space-between;
  }

  .notification-row {
    grid-template-columns: 1fr;
  }
}
</style>