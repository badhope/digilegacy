<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { RouterLink, useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import EmptyState from "@/shared/ui/EmptyState.vue";
import ErrorState from "@/shared/ui/ErrorState.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import EmergencyTabs from "@/features/emergency/EmergencyTabs.vue";
import SkeletonBlock from "@/shared/ui/SkeletonBlock.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { assetKindLabel } from "@/features/assets/model";
import { platformClient } from "@/platform/client";
import { saveText } from "@/platform/download";
import { useI18n } from "@/platform/i18n";
import type { Asset, Heir, Locale, Policy } from "@/platform/types";
import {
  buildFirstDayPlan,
  provenanceLabelKey,
  type FirstDayGap,
  type FirstDayScenario,
} from "./model";
import { buildFirstDayPackHtml, firstDayPackFileName } from "./firstDayPack";
import { useFirstDayI18n } from "./messages";
import {
  proceduresForScenario,
  procedureLifecycleLabel,
  procedureProvenanceLabel,
  procedureProvenanceTone,
  type ProcedureCard,
} from "@/features/procedures/catalog";

const router = useRouter();
const { locale } = useI18n();
const { tf } = useFirstDayI18n();

import type { IconName } from "@/shared/icons/paths";
import { artTilt } from "@/shared/ui/artTilt";

const vArtTilt = artTilt;

const scenarios: Array<{ id: FirstDayScenario; titleKey: string; descKey: string; icon: IconName; tone: "slate" | "sage" | "amber" }> = [
  {
    id: "phone_unreachable",
    titleKey: "firstDay.scene.phone_unreachable.title",
    descKey: "firstDay.scene.phone_unreachable.desc",
    icon: "phone",
    tone: "slate",
  },
  { id: "hospital", titleKey: "firstDay.scene.hospital.title", descKey: "firstDay.scene.hospital.desc", icon: "hospital", tone: "sage" },
  { id: "first_day", titleKey: "firstDay.scene.first_day.title", descKey: "firstDay.scene.first_day.desc", icon: "leaf", tone: "amber" },
];

const assetIcons: Record<string, IconName> = {
  account: "wallet",
  file: "folder",
  device: "phone",
  domain: "link",
  subscription: "calendar",
  physical: "box",
  financial: "bank",
  real_estate: "home",
  vehicle: "route",
  intellectual_property: "sparkle",
  business: "building",
  virtual_item: "layers",
  membership: "list",
  identity: "file",
  other: "list",
};

function assetIcon(kind: string): IconName {
  return assetIcons[kind] ?? "file";
}

function contactInitial(name: string): string {
  const trimmed = name.trim();
  return trimmed ? trimmed.slice(0, 1).toUpperCase() : "?";
}

const loading = ref(true);
const error = ref("");
const holderName = ref("");
const heirs = ref<Heir[]>([]);
const assets = ref<Asset[]>([]);
const policies = ref<Policy[]>([]);
const scenario = ref<FirstDayScenario>("phone_unreachable");
const downloadNotice = ref("");
const DAY_PROGRESS_KEY = "digilegacy.firstDayProgress.v1";
const copiedContacts = ref(false);
let copiedContactsTimer: number | undefined;

async function copyContacts() {
  const missing = tf("firstDay.copy.missing");
  const lines = plan.value.contacts.map((contact) => {
    const role = contact.isPrimary ? tf("firstDay.copy.primary") : "";
    return tf("firstDay.copy.line", {
      name: contact.name || tf("firstDay.copy.unnamed"),
      role,
      phone: contact.phone || missing,
      email: contact.email || missing,
    });
  });
  const text = `${tf("firstDay.copy.header")}\n${lines.join("\n")}`;
  try {
    if (navigator.clipboard?.writeText) await navigator.clipboard.writeText(text);
    else throw new Error("clipboard unavailable");
  } catch {
    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.appendChild(area);
    area.select();
    try {
      document.execCommand("copy");
    } finally {
      area.remove();
    }
  }
  copiedContacts.value = true;
  if (copiedContactsTimer) window.clearTimeout(copiedContactsTimer);
  copiedContactsTimer = window.setTimeout(() => {
    copiedContacts.value = false;
  }, 1800);
}
const doneToday = ref<Record<string, number[]>>({});

function loadTodayProgress(): Record<string, number[]> {
  try {
    const raw = window.localStorage.getItem(DAY_PROGRESS_KEY);
    const parsed: unknown = raw ? JSON.parse(raw) : {};
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const next: Record<string, number[]> = {};
    for (const [key, value] of Object.entries(parsed as Record<string, unknown>)) {
      if (Array.isArray(value)) {
        next[key] = value.filter((index): index is number => Number.isInteger(index) && index >= 0);
      }
    }
    return next;
  } catch {
    return {};
  }
}

function isTodayDone(index: number) {
  return (doneToday.value[scenario.value] ?? []).includes(index);
}

function toggleTodayStep(index: number) {
  const current = doneToday.value[scenario.value] ?? [];
  const next = current.includes(index) ? current.filter((value) => value !== index) : [...current, index].sort((a, b) => a - b);
  const updated = { ...doneToday.value, [scenario.value]: next };
  if (!next.length) delete updated[scenario.value];
  doneToday.value = updated;
  try {
    window.localStorage.setItem(DAY_PROGRESS_KEY, JSON.stringify(updated));
  } catch {
    // Local checklist is a convenience; ignore storage failures.
  }
}

const plan = computed(() =>
  buildFirstDayPlan({
    scenario: scenario.value,
    holderName: holderName.value,
    heirs: heirs.value,
    assets: assets.value,
    policies: policies.value,
  }),
);

const hasData = computed(
  () => Boolean(holderName.value.trim()) || heirs.value.length > 0 || assets.value.length > 0,
);

const todaySteps = computed(() =>
  [1, 2, 3, 4, 5].map((index) => tf(`firstDay.today.${scenario.value}.${index}`)),
);
const todayDoneCount = computed(() => todaySteps.value.filter((_, index) => isTodayDone(index)).length);

const assetsExpanded = ref(false);
const visibleTopAssets = computed(() =>
  assetsExpanded.value ? plan.value.topAssets : plan.value.topAssets.slice(0, 2),
);
const hiddenTopAssetCount = computed(() => Math.max(0, plan.value.topAssets.length - 2));
watch(scenario, () => {
  assetsExpanded.value = false;
});

const scenarioProcedures = computed<ProcedureCard[]>(() => proceduresForScenario(scenario.value));
const topProcedures = computed(() => scenarioProcedures.value.slice(0, 1));
const restProcedures = computed(() => scenarioProcedures.value.slice(1));

const warningKeys: Record<FirstDayGap, string> = {
  no_holder: "firstDay.warn.noHolder",
  no_heirs: "firstDay.warn.noHeirs",
  no_primary: "firstDay.warn.noPrimaryContact",
  no_primary_contact: "firstDay.warn.noPrimaryContact",
  missing_credentials: "firstDay.warn.missingCredentials",
  no_assets: "firstDay.warn.noAssets",
};

function warningTarget(gap: FirstDayGap): string {
  if (gap === "missing_credentials" || gap === "no_assets") return "/assets";
  return "/planning";
}

function warningText(gap: FirstDayGap): string {
  if (gap === "missing_credentials") return tf(warningKeys[gap], { count: plan.value.credentialGaps });
  if (gap === "no_primary") return tf("firstDay.contacts.empty");
  return tf(warningKeys[gap]);
}

function policyTone(status: string): "ready" | "planned" | "warn" | "danger" {
  if (status === "verified") return "ready";
  if (status === "source_cited") return "planned";
  if (status === "disputed") return "danger";
  return "warn";
}

function policyHref(policy: Policy): string {
  const value = (policy.officialPolicyUrl || policy.provenance.sourceUrl || "").trim();
  return /^https?:\/\//i.test(value) ? value : "";
}

async function load() {
  loading.value = true;
  error.value = "";
  try {
    const planEnvelope = await platformClient.getPlan();
    if (!planEnvelope.success || !planEnvelope.data) {
      error.value = planEnvelope.message || planEnvelope.code;
      return;
    }
    const allAssets: Asset[] = [];
    let assetCursor: string | null = null;
    for (let page = 0; page < 5; page += 1) {
      const envelope = await platformClient.listAssets({
        limit: 100,
        ...(assetCursor ? { cursor: assetCursor } : {}),
      });
      if (!envelope.success || !envelope.data) {
        error.value = envelope.message || envelope.code;
        return;
      }
      allAssets.push(...envelope.data.items);
      assetCursor = envelope.data.nextCursor;
      if (!assetCursor) break;
    }
    const allPolicies: Policy[] = [];
    let policyCursor: string | null = null;
    for (let page = 0; page < 3; page += 1) {
      const envelope = await platformClient.listPolicies({
        limit: 100,
        ...(policyCursor ? { cursor: policyCursor } : {}),
      });
      if (!envelope.success || !envelope.data) {
        error.value = envelope.message || envelope.code;
        return;
      }
      allPolicies.push(...envelope.data.items);
      policyCursor = envelope.data.nextCursor;
      if (!policyCursor) break;
    }
    holderName.value = planEnvelope.data.holder.name;
    heirs.value = planEnvelope.data.heirs;
    assets.value = allAssets;
    policies.value = allPolicies;
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : tf("firstDay.error");
  } finally {
    loading.value = false;
  }
}

function downloadHtml(html: string, fileName: string) {
  saveText(html, fileName);
}

function downloadSheet() {
  const html = buildFirstDayPackHtml({
    plan: plan.value,
    todaySteps: todaySteps.value,
    procedures: scenarioProcedures.value,
  });
  downloadHtml(html, firstDayPackFileName(scenario.value));
  downloadNotice.value = tf("firstDay.download.notice");
}

function jumpTo(id: string) {
  document.getElementById(id)?.scrollIntoView({ behavior: "smooth", block: "start" });
}

onMounted(() => {
  doneToday.value = loadTodayProgress();
  void load();
});

onBeforeUnmount(() => {
  if (copiedContactsTimer) window.clearTimeout(copiedContactsTimer);
});
</script>

<template>
  <div class="first-day-page">
    <PageHeader
      :eyebrow="tf('firstDay.eyebrow')"
      :title="tf('firstDay.title')"
      :description="tf('firstDay.description')"
    >
    </PageHeader>

    <EmergencyTabs />

    <nav class="fd-jump" :aria-label="tf('firstDay.jump.aria')">
      <span class="fd-jump-label"><AppIcon name="route" :size="14" />{{ tf("firstDay.jump.label") }}</span>
      <button type="button" class="fd-jump-btn" @click="jumpTo('fd-contacts-title')">{{ tf("firstDay.jump.contacts") }}</button>
      <button type="button" class="fd-jump-btn" @click="jumpTo('fd-assets-title')">{{ tf("firstDay.jump.assets") }}</button>
      <button type="button" class="fd-jump-btn" @click="jumpTo('fd-today-title')">{{ tf("firstDay.jump.today") }}</button>
      <button type="button" class="fd-jump-btn" @click="jumpTo('fd-procedures-title')">{{ tf("firstDay.jump.procedures") }}</button>
    </nav>

    <section v-if="loading" class="fd-card fd-loading" aria-live="polite">
      <SkeletonBlock width="180px" height="18px" />
      <SkeletonBlock width="62%" height="32px" />
      <SkeletonBlock width="100%" height="92px" radius="14px" />
      <div class="fd-skeleton-grid">
        <SkeletonBlock width="100%" height="120px" radius="14px" />
        <SkeletonBlock width="100%" height="120px" radius="14px" />
      </div>
      <p class="fd-loading-copy">{{ tf("firstDay.loading") }}</p>
    </section>

    <ErrorState v-else-if="error" :title="tf('firstDay.error')" :message="error" :retry-label="tf('firstDay.retry')" @retry="load" />

    <section v-else-if="!hasData" class="fd-card">
      <EmptyState :title="tf('firstDay.empty.title')" :note="tf('firstDay.empty.desc')" icon="deliverables">
        <template #action>
          <div class="fd-empty-actions">
            <AppButton variant="primary" @click="router.push('/quick-check')">{{ tf("firstDay.actions.quickCheck") }}</AppButton>
            <AppButton variant="secondary" @click="router.push('/planning')">{{ tf("firstDay.actions.planning") }}</AppButton>
            <AppButton variant="ghost" @click="router.push('/overview')">{{ tf("firstDay.actions.overview") }}</AppButton>
          </div>
        </template>
      </EmptyState>
    </section>

    <template v-else>
      <fieldset class="fd-scenes">
        <legend>{{ tf("firstDay.scene.legend") }}</legend>
        <div class="fd-scene-grid">
          <button
            v-for="item in scenarios"
            :key="item.id"
            type="button"
            class="fd-scene"
            :class="{ active: scenario === item.id }"
            :aria-pressed="scenario === item.id"
            @click="scenario = item.id; downloadNotice = ''"
          >
            <span class="fd-scene-icon" :class="`is-${item.tone}`" aria-hidden="true">
              <AppIcon :name="item.icon" :size="22" />
            </span>
            <span class="fd-scene-copy">
              <strong>{{ tf(item.titleKey) }}</strong>
              <span>{{ tf(item.descKey) }}</span>
            </span>
            <AppIcon class="fd-scene-arrow" name="chevron-right" :size="16" />
          </button>
        </div>
      </fieldset>

      <section class="fd-summary" aria-labelledby="fd-summary-title">
        <div class="fd-summary-copy">
          <span class="fd-kicker">{{ tf("firstDay.summary.tag") }} · {{ tf(`firstDay.scene.${scenario}.title`) }}</span>
          <h2 id="fd-summary-title">
            {{ tf("firstDay.summary.title", { holder: plan.holderName || tf("firstDay.summary.holderFallback") }) }}
          </h2>
        </div>
        <img v-art-tilt class="fd-summary-art" src="/illustrations/first-day-family.webp" alt="" width="512" height="384" loading="lazy" />
        <div class="fd-stats">
          <div class="fd-stat">
            <span>{{ tf("firstDay.stat.contacts") }}</span>
            <strong>{{ plan.reachableContacts }}</strong>
          </div>
          <div class="fd-stat">
            <span>{{ tf("firstDay.stat.assets") }}</span>
            <strong>{{ plan.totalAssets }}</strong>
          </div>
          <div class="fd-stat" :class="{ 'is-warn': plan.credentialGaps > 0 }">
            <span>{{ tf("firstDay.stat.credentialGaps") }}</span>
            <strong>{{ plan.credentialGaps }}</strong>
          </div>
          <div class="fd-stat">
            <span>{{ tf("firstDay.stat.procedures") }}</span>
            <strong>{{ scenarioProcedures.length }}</strong>
          </div>
        </div>
      </section>

      <ul v-if="plan.gaps.length" class="fd-warnings" aria-label="缺口提示">
        <li v-for="gap in plan.gaps" :key="gap">
          <span><AppIcon name="alert" :size="16" />{{ warningText(gap) }}</span>
          <RouterLink :to="warningTarget(gap)">{{ tf("firstDay.warn.see") }}</RouterLink>
        </li>
      </ul>

      <section class="fd-section" aria-labelledby="fd-contacts-title">
        <div class="fd-section-head">
          <h2 id="fd-contacts-title">{{ tf("firstDay.contacts.title") }}</h2>
          <button v-if="plan.contacts.length" type="button" class="fd-copy-btn" @click="copyContacts">
            <AppIcon :name="copiedContacts ? 'check' : 'list'" :size="13" />{{ copiedContacts ? tf("firstDay.contacts.copied") : tf("firstDay.contacts.copy") }}
          </button>
        </div>
        <p v-if="plan.contacts.length === 0" class="fd-empty-line">
          {{ tf("firstDay.contacts.empty") }}
          <RouterLink to="/planning">{{ tf("firstDay.contacts.fix") }} →</RouterLink>
        </p>
        <div v-else class="fd-contacts">
          <article
            v-for="contact in plan.contacts"
            :key="contact.id"
            class="fd-contact"
            :class="{ 'is-primary': contact.isPrimary, 'is-missing': contact.missingContact }"
          >
            <div class="fd-contact-top">
              <span class="fd-contact-avatar" :class="{ 'is-primary': contact.isPrimary }" aria-hidden="true">{{ contactInitial(contact.name) }}</span>
              <div class="fd-contact-body">
                <div class="fd-contact-head">
                  <strong>{{ contact.name || "—" }}</strong>
                  <span v-if="contact.isPrimary" class="fd-chip is-primary">{{ tf("firstDay.contacts.primary") }}</span>
                  <span v-else class="fd-chip">{{ tf("firstDay.contacts.other") }}</span>
                </div>
                <p v-if="contact.phone"><AppIcon name="phone" :size="14" /><span>{{ tf("firstDay.contacts.phoneLabel") }}</span><a class="fd-phone-link" :href="`tel:${contact.phone}`">{{ contact.phone }}</a></p>
                <p v-else class="is-missing-text"><AppIcon name="phone" :size="14" /><span>{{ tf("firstDay.contacts.phoneLabel") }}</span>{{ tf("firstDay.contacts.noPhone") }}</p>
                <p v-if="contact.email"><AppIcon name="mail" :size="14" /><span>{{ tf("firstDay.contacts.emailLabel") }}</span>{{ contact.email }}</p>
                <p v-else class="is-missing-text"><AppIcon name="mail" :size="14" /><span>{{ tf("firstDay.contacts.emailLabel") }}</span>{{ tf("firstDay.contacts.noEmail") }}</p>
                <p v-if="contact.missingContact" class="fd-missing-note">{{ tf("firstDay.contacts.missingContact") }}</p>
              </div>
            </div>
          </article>
        </div>
      </section>

      <section class="fd-section" aria-labelledby="fd-assets-title">
        <div class="fd-section-head">
          <h2 id="fd-assets-title">{{ tf("firstDay.assets.title") }}</h2>
          <p>{{ tf("firstDay.assets.subtitle", { scenario: tf(`firstDay.scene.${scenario}.title`) }) }}</p>
        </div>
        <p v-if="scenario !== 'first_day' && plan.topAssets.length" class="fd-inline-note">{{ tf("firstDay.assets.policyAliveNote") }}</p>

        <p v-if="plan.assets.length === 0" class="fd-empty-line">
          {{ tf("firstDay.warn.noAssets") }}
          <RouterLink to="/assets">{{ tf("firstDay.warn.see") }} →</RouterLink>
        </p>

        <ol v-else class="fd-assets">
          <li v-for="(item, index) in visibleTopAssets" :key="item.asset.id" class="fd-asset">
            <div class="fd-asset-head">
              <span class="fd-asset-icon" aria-hidden="true"><AppIcon :name="assetIcon(item.asset.kind)" :size="20" /></span>
              <div class="fd-asset-title">
                <span class="fd-rank">{{ String(index + 1).padStart(2, "0") }}</span>
                <h3>{{ item.asset.name }}</h3>
              </div>
              <RouterLink class="fd-open-asset" :to="`/assets/${item.asset.id}`">{{ tf("firstDay.assets.openAsset") }} →</RouterLink>
            </div>
            <div class="fd-asset-tags">
              <span class="fd-chip">{{ assetKindLabel(item.asset.kind, locale as Locale) }}</span>
              <span v-if="item.asset.platform" class="fd-chip">{{ item.asset.platform }}</span>
            </div>
            <dl class="fd-facts">
              <div>
                <dt><AppIcon name="users" :size="13" />{{ tf("firstDay.assets.beneficiary") }}</dt>
                <dd :class="{ 'is-missing-text': !item.asset.beneficiary.trim() }">
                  {{ item.asset.beneficiary.trim() || tf("firstDay.assets.beneficiaryMissing") }}
                </dd>
              </div>
              <div>
                <dt><AppIcon name="pin" :size="13" />{{ tf("firstDay.assets.credential") }}</dt>
                <dd :class="{ 'is-missing-text': !item.credentialKnown }">
                  {{ item.credentialKnown ? item.asset.credentialLocation : tf("firstDay.assets.credentialMissing") }}
                </dd>
              </div>
            </dl>

            <details v-if="item.policy" class="fd-policy">
              <summary class="fd-policy-summary">
                <span class="fd-policy-name">{{ tf("firstDay.assets.policy") }} · {{ item.policy.name }}</span>
                <span class="fd-summary-right">
                  <StatusPill :tone="policyTone(item.policy.provenance.status)" :label="tf(provenanceLabelKey(item.policy.provenance.status))" />
                  <span class="fd-chevron" aria-hidden="true">▾</span>
                </span>
              </summary>
              <div class="fd-policy-body">
                <p v-if="item.policy.requiredDocuments"><span>{{ tf("firstDay.assets.policyDocs") }}</span>{{ item.policy.requiredDocuments }}</p>
                <p v-if="item.policy.processDescription"><span>{{ tf("firstDay.assets.policyProcess") }}</span>{{ item.policy.processDescription }}</p>
                <a
                  v-if="policyHref(item.policy)"
                  class="fd-source-link"
                  :href="policyHref(item.policy)"
                  target="_blank"
                  rel="noopener noreferrer"
                >{{ tf("firstDay.assets.policySource") }} ↗</a>
              </div>
            </details>
            <div v-else-if="scenario === 'first_day'" class="fd-policy is-missing">
              <strong>{{ tf("firstDay.assets.policyMissing") }}</strong>
              <span>{{ tf("firstDay.assets.policyMissingNote") }}</span>
            </div>
          </li>
        </ol>
        <button
          v-if="hiddenTopAssetCount > 0"
          type="button"
          class="fd-assets-more"
          :aria-expanded="assetsExpanded"
          @click="assetsExpanded = !assetsExpanded"
        >
          <AppIcon :name="assetsExpanded ? 'chevron-down' : 'chevron-down'" :size="15" />
          {{ assetsExpanded ? tf("firstDay.assets.showLess") : tf("firstDay.assets.showAll", { count: hiddenTopAssetCount }) }}
        </button>

        <details v-if="plan.restAssets.length" class="fd-more">
          <summary>{{ tf("firstDay.assets.more", { count: plan.restAssets.length }) }}</summary>
          <ol class="fd-more-list">
            <li v-for="(item, index) in plan.restAssets" :key="item.asset.id">
              <div>
                <strong><span class="fd-rank">{{ String(index + 6).padStart(2, "0") }}</span>{{ item.asset.name }}</strong>
                <p>
                  {{ assetKindLabel(item.asset.kind, locale as Locale) }}
                  <template v-if="item.asset.platform"> · {{ item.asset.platform }}</template>
                  · {{ item.asset.beneficiary.trim() || tf("firstDay.assets.beneficiaryMissing") }}
                  · {{ item.credentialKnown ? item.asset.credentialLocation : tf("firstDay.assets.credentialMissing") }}
                </p>
              </div>
              <RouterLink class="fd-open-asset" :to="`/assets/${item.asset.id}`">{{ tf("firstDay.assets.openAsset") }} →</RouterLink>
            </li>
          </ol>
        </details>
      </section>

      <section class="fd-section fd-today" aria-labelledby="fd-today-title">
        <div class="fd-today-head">
          <h2 id="fd-today-title">{{ tf("firstDay.today.title") }}</h2>
          <span v-if="todayDoneCount" class="fd-today-progress">
            <AppIcon name="check" :size="13" />{{ tf("firstDay.today.progress", { done: todayDoneCount, total: todaySteps.length }) }}
          </span>
        </div>
        <ol class="fd-steps">
          <li v-for="(step, index) in todaySteps" :key="index" :class="{ 'is-done': isTodayDone(index) }">
            <button
              type="button"
              class="fd-step-toggle"
              :aria-pressed="isTodayDone(index)"
              @click="toggleTodayStep(index)"
            >
              <span class="fd-step-num">
                <AppIcon v-if="isTodayDone(index)" name="check" :size="14" />
                <template v-else>{{ index + 1 }}</template>
              </span>
              <span class="fd-step-text">{{ step }}</span>
            </button>
          </li>
        </ol>
      </section>

      <section class="fd-section fd-procedures" aria-labelledby="fd-procedures-title">
        <div class="fd-section-head">
          <h2 id="fd-procedures-title">{{ tf("firstDay.procedures.title") }}</h2>
          <p>{{ tf("firstDay.procedures.subtitle") }}</p>
        </div>
        <p class="fd-proc-notice">{{ tf("firstDay.procedures.notice") }}</p>
        <div class="fd-proc-list">
          <article v-for="proc in topProcedures" :key="proc.id" class="fd-proc">
            <header class="fd-proc-head">
              <h3>{{ proc.title }}</h3>
              <div class="fd-proc-badges">
                <span class="fd-chip">{{ procedureLifecycleLabel(proc.lifecycle) }}</span>
                <StatusPill :tone="procedureProvenanceTone(proc.provenance)" :label="procedureProvenanceLabel(proc.provenance)" />
              </div>
            </header>
            <p class="fd-proc-summary">{{ proc.summary }}</p>
            <p class="fd-proc-hotline"><span>{{ tf("firstDay.procedures.hotline") }}</span>{{ proc.hotline }}</p>
            <details class="fd-proc-more">
              <summary>{{ tf("firstDay.procedures.details") }}</summary>
              <ol class="fd-proc-steps">
                <li v-for="(step, index) in proc.steps" :key="index">
                  <span class="fd-proc-step-num">{{ index + 1 }}</span>
                  <span>{{ step }}</span>
                </li>
              </ol>
              <dl class="fd-proc-facts">
                <div>
                  <dt>{{ tf("firstDay.procedures.materials") }}</dt>
                  <dd>{{ proc.materials }}</dd>
                </div>
                <div>
                  <dt>{{ tf("firstDay.procedures.entry") }}</dt>
                  <dd>{{ proc.officialEntry }}</dd>
                </div>
                <div>
                  <dt>{{ tf("firstDay.procedures.verifiedAt") }}</dt>
                  <dd>{{ proc.verifiedAt }}</dd>
                </div>
                <div>
                  <dt>{{ tf("firstDay.procedures.nextReview") }}</dt>
                  <dd>{{ proc.nextReviewAt }}</dd>
                </div>
              </dl>
              <div class="fd-proc-sources">
                <span>{{ tf("firstDay.procedures.sources") }}</span>
                <a
                  v-for="source in proc.sources"
                  :key="source.url"
                  :href="source.url"
                  target="_blank"
                  rel="noopener noreferrer"
                >{{ source.title }} ↗</a>
              </div>
              <p class="fd-proc-region"><AppIcon name="alert" :size="15" /><span>{{ proc.regionNote }}</span></p>
            </details>
          </article>
        </div>
        <details v-if="restProcedures.length" class="fd-more">
          <summary>{{ tf("firstDay.procedures.more", { count: restProcedures.length }) }}</summary>
          <ul class="fd-rest-procs">
            <li v-for="proc in restProcedures" :key="proc.id">
              <strong>{{ proc.title }}</strong>
              <span>{{ proc.hotline }}</span>
            </li>
          </ul>
        </details>
        <RouterLink class="fd-all-procedures" to="/procedures">{{ tf("firstDay.procedures.all") }} →</RouterLink>
      </section>

      <section class="fd-actions" aria-label="导出与下一步">
        <div>
          <p v-if="downloadNotice" class="fd-notice" role="status">{{ downloadNotice }}</p>
          <div class="fd-action-buttons">
            <AppButton variant="primary" @click="downloadSheet">
              <AppIcon name="deliverables" :size="16" />
              {{ tf("firstDay.actions.download") }}
            </AppButton>
            <AppButton variant="secondary" @click="router.push('/deliverables#drill')">
              {{ tf("firstDay.actions.drill") }}
            </AppButton>
          </div>
        </div>
        <p class="fd-boundary">{{ tf("firstDay.boundary") }}</p>
      </section>
    </template>
  </div>
</template>

<style scoped>
.first-day-page {
  width: min(100%, 1080px);
  margin: 0 auto;
  padding-bottom: 28px;
}

.fd-card {
  margin-top: 20px;
  padding: clamp(22px, 2.6vw, 34px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.fd-loading {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.fd-skeleton-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 14px;
}

.fd-loading-copy {
  margin: 0;
  color: var(--muted);
  font-size: 15px;
}

.fd-empty-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}

.fd-scenes {
  margin: 18px 0 0;
  padding: 0;
  border: 0;
}

.fd-scenes legend {
  margin-bottom: 10px;
  color: var(--ink-soft);
  font-size: 15px;
  font-weight: 600;
}

.fd-scene-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 12px;
}

.fd-scene {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 12px 13px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: border-color var(--fast) var(--ease), background var(--fast) var(--ease);
}

.fd-scene strong {
  font-size: 15.5px;
}

.fd-scene .fd-scene-copy {
  display: flex;
  flex: 1;
  min-width: 0;
  flex-direction: column;
  gap: 2px;
}

.fd-scene .fd-scene-copy span {
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.5;
}

.fd-scene .fd-scene-icon {
  display: grid;
  flex-shrink: 0;
  width: 40px;
  height: 40px;
  border-radius: 12px;
  background: var(--accent-soft);
  color: var(--accent);
  place-items: center;
}

.fd-scene .fd-scene-icon.is-sage {
  background: var(--sage-soft);
  color: var(--sage);
}

.fd-scene .fd-scene-icon.is-amber {
  background: var(--amber-soft);
  color: var(--amber);
}

.fd-scene .fd-scene-arrow {
  flex-shrink: 0;
  color: var(--line-strong);
}

.fd-scene.active {
  border-color: var(--accent);
  background: var(--accent-soft);
  box-shadow: inset 0 0 0 1px var(--accent);
}

.fd-scene:focus-visible {
  outline: 2px solid var(--accent-strong);
  outline-offset: 2px;
}

.fd-summary {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 132px minmax(0, 1.05fr);
  gap: 18px;
  align-items: center;
  margin-top: 18px;
  padding: clamp(20px, 2.4vw, 30px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.fd-kicker {
  color: var(--accent-strong);
  font-size: 13px;
  font-weight: 700;
  letter-spacing: 0.08em;
}

.fd-summary h2 {
  margin: 8px 0 0;
  font-family: var(--font-display);
  font-size: clamp(26px, 3vw, 36px);
  line-height: 1.25;
  font-weight: 500;
}

.fd-summary-art {
  display: block;
  width: 132px;
  height: 108px;
  object-fit: cover;
  border: 1px solid var(--line);
  border-radius: 15px;
  background: var(--surface-soft);
}

.fd-stats {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.fd-stat {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 12px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.fd-stat span {
  color: var(--muted-strong);
  font-size: 13px;
}

.fd-stat strong {
  font-family: var(--font-display);
  font-size: 28px;
  font-weight: 500;
  line-height: 1.15;
}

.fd-stat.is-warn strong {
  color: var(--danger);
}

.fd-warnings {
  display: grid;
  gap: 8px;
  margin: 14px 0 0;
  padding: 0;
  list-style: none;
}

.fd-warnings li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 11px 14px;
  border: 1px solid var(--line);
  border-left: 3px solid var(--clay);
  border-radius: var(--radius-sm);
  background: var(--surface);
  font-size: 14px;
  line-height: 1.55;
}

.fd-warnings li span {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  color: var(--ink-soft);
}

.fd-warnings a {
  flex-shrink: 0;
  color: var(--accent-strong);
  font-weight: 600;
  text-decoration: underline;
}

.fd-section {
  margin-top: 22px;
  padding: clamp(20px, 2.4vw, 28px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.fd-section h2 {
  margin: 0;
  font-size: clamp(22px, 2.2vw, 26px);
  line-height: 1.25;
}

.fd-copy-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  margin-top: 8px;
  padding: 4px 10px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--accent-strong);
  font: inherit;
  font-size: 12px;
  line-height: 1.5;
  cursor: pointer;
}

.fd-copy-btn:hover {
  border-color: color-mix(in srgb, var(--accent) 38%, var(--line));
  background: var(--accent-soft);
}

.fd-section-head p {
  margin: 8px 0 0;
  color: var(--ink-soft);
  font-size: 14.5px;
  line-height: 1.65;
}

.fd-empty-line {
  margin: 14px 0 0;
  color: var(--muted);
  font-size: 14.5px;
  line-height: 1.65;
}

.fd-empty-line a {
  color: var(--accent-strong);
  font-weight: 600;
}

.fd-contacts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
  gap: 12px;
  margin-top: 14px;
}

.fd-contact {
  padding: 13px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.fd-contact-top {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.fd-contact-body {
  flex: 1;
  min-width: 0;
}

.fd-contact-avatar {
  display: grid;
  flex-shrink: 0;
  width: 38px;
  height: 38px;
  border-radius: 50%;
  background: var(--surface-strong);
  color: var(--accent);
  font-size: 14px;
  font-weight: 700;
  place-items: center;
}

.fd-contact-avatar.is-primary {
  background: var(--accent);
  color: var(--surface);
}

.fd-contact.is-primary {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.fd-contact.is-missing {
  border-color: var(--clay);
}

.fd-contact-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
}

.fd-contact-head strong {
  font-size: 18px;
}

.fd-chip {
  display: inline-flex;
  align-items: center;
  padding: 2px 9px;
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--muted-strong);
  font-size: 12px;
  line-height: 1.5;
}

.fd-chip.is-primary {
  border-color: transparent;
  background: var(--accent);
  color: var(--surface);
}

.fd-contact p {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px 8px;
  margin: 4px 0 0;
  color: var(--ink);
  font-size: 14px;
  line-height: 1.6;
  word-break: break-word;
}

.fd-contact p :deep(svg) {
  flex-shrink: 0;
  color: var(--muted);
}

.fd-contact p span {
  flex-shrink: 0;
  color: var(--muted-strong);
}

.fd-phone-link {
  color: var(--ink);
  text-decoration: underline;
  text-decoration-color: var(--line-strong);
  text-underline-offset: 2px;
}

.fd-contact p.is-missing-text,
.fd-facts dd.is-missing-text {
  color: var(--danger);
  font-weight: 600;
}

.fd-missing-note {
  margin-top: 8px !important;
  color: var(--danger) !important;
  font-weight: 600;
}

.fd-assets {
  display: grid;
  gap: 10px;
  margin: 12px 0 0;
  padding: 0;
  list-style: none;
}

.fd-asset {
  padding: 13px 15px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.fd-asset-head {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.fd-asset-icon {
  display: grid;
  flex-shrink: 0;
  width: 38px;
  height: 38px;
  border-radius: 12px;
  background: var(--accent-soft);
  color: var(--accent);
  place-items: center;
}

.fd-asset-title {
  display: flex;
  align-items: baseline;
  gap: 10px;
}

.fd-asset-title h3 {
  margin: 0;
  font-size: 18px;
  line-height: 1.4;
}

.fd-rank {
  color: var(--muted);
  font-family: var(--font-mono, monospace);
  font-size: 12px;
  font-weight: 700;
  margin-right: 8px;
}

.fd-asset-title .fd-rank {
  margin-right: 0;
}

.fd-open-asset {
  margin-left: auto;
  flex-shrink: 0;
  color: var(--accent-strong);
  font-size: 13px;
  font-weight: 600;
  text-decoration: underline;
  white-space: nowrap;
}

.fd-asset-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 8px;
}

.fd-facts {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
  margin: 12px 0 0;
}

.fd-facts div {
  padding: 9px 12px;
  border-radius: var(--radius-sm);
  background: var(--surface);
  border: 1px solid var(--line);
}

.fd-facts dt {
  display: flex;
  align-items: center;
  gap: 4px;
  color: var(--muted-strong);
  font-size: 12.5px;
}

.fd-facts dd {
  margin: 3px 0 0;
  color: var(--ink);
  font-size: 14px;
  line-height: 1.55;
  word-break: break-word;
}

.fd-policy {
  display: block;
  margin-top: 10px;
  padding: 10px 12px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--line);
  background: var(--surface);
  font-size: 13.5px;
  line-height: 1.65;
}

.fd-policy-summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  cursor: pointer;
  list-style: none;
}

.fd-policy-summary::-webkit-details-marker {
  display: none;
}

.fd-policy-name {
  min-width: 0;
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 600;
}

.fd-summary-right {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}

.fd-chevron {
  color: var(--muted);
  font-size: 12px;
  transition: transform var(--fast) var(--ease);
}

.fd-policy[open] .fd-chevron,
.fd-proc-more[open] summary::after {
  transform: rotate(180deg);
}

.fd-policy-body {
  display: grid;
  gap: 5px;
  margin-top: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--line);
}

.fd-policy p {
  margin: 0;
  color: var(--ink-soft);
}

.fd-policy p span {
  margin-right: 7px;
  color: var(--muted-strong);
  font-weight: 600;
}

.fd-policy.is-missing {
  color: var(--muted-strong);
  background: var(--surface-soft);
}

.fd-policy.is-missing span {
  color: var(--muted);
  font-size: 12.5px;
}

.fd-source-link {
  width: fit-content;
  color: var(--accent-strong);
  font-weight: 600;
  text-decoration: underline;
}

.fd-more {
  margin-top: 12px;
  border: 1px dashed var(--line-strong);
  border-radius: var(--radius-sm);
  background: var(--surface);
}

.fd-more summary {
  padding: 12px 14px;
  color: var(--ink-soft);
  font-size: 14px;
  font-weight: 600;
  cursor: pointer;
}

.fd-more-list {
  display: grid;
  gap: 10px;
  margin: 0;
  padding: 0 14px 14px;
  list-style: none;
}

.fd-more-list li {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding-top: 10px;
  border-top: 1px solid var(--line);
}

.fd-more-list strong {
  font-size: 14.5px;
}

.fd-more-list p {
  margin: 4px 0 0;
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.55;
}

.fd-today {
  background: var(--surface);
}

.fd-steps {
  display: grid;
  gap: 10px;
  margin: 14px 0 0;
  padding: 0;
  list-style: none;
}

.fd-today-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.fd-today-progress {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 3px 9px;
  border-radius: 999px;
  background: var(--sage-soft);
  color: var(--sage);
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
}

.fd-steps li {
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
  transition: border-color var(--fast) var(--ease), background var(--fast) var(--ease);
}

.fd-steps li.is-done {
  border-color: color-mix(in srgb, var(--sage) 38%, var(--line));
  background: var(--sage-soft);
}

.fd-step-toggle {
  display: flex;
  width: 100%;
  align-items: flex-start;
  gap: 12px;
  padding: 11px 14px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--ink);
  font: inherit;
  font-size: 15px;
  line-height: 1.65;
  text-align: left;
  cursor: pointer;
}

.fd-step-toggle:focus-visible {
  outline: 2px solid var(--accent-strong);
  outline-offset: 2px;
}

.fd-step-num {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  width: 26px;
  height: 26px;
  border-radius: 999px;
  background: var(--accent);
  color: var(--surface);
  font-family: var(--font-display);
  font-size: 14px;
  font-weight: 600;
}

.fd-steps li.is-done .fd-step-num {
  background: var(--sage);
}

.fd-steps li.is-done .fd-step-text {
  color: var(--muted-strong);
}

.fd-step-text {
  min-width: 0;
}

.fd-proc-notice {
  margin: 12px 0 0;
  padding: 9px 12px;
  border-left: 3px solid var(--accent);
  border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
  background: var(--surface-soft);
  color: var(--ink-soft);
  font-size: 13.5px;
  line-height: 1.6;
}

.fd-proc-list {
  display: grid;
  gap: 10px;
  margin-top: 12px;
}

.fd-proc {
  padding: 13px 15px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.fd-proc-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
}

.fd-proc-badges {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
}

.fd-proc-head h3 {
  margin: 0;
  font-size: 19px;
  line-height: 1.35;
}

.fd-proc-summary {
  margin: 8px 0 0;
  color: var(--ink-soft);
  font-size: 14.5px;
  line-height: 1.65;
}

.fd-proc-hotline {
  margin: 7px 0 0;
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 600;
}

.fd-proc-hotline span {
  margin-right: 8px;
  color: var(--muted-strong);
  font-size: 12.5px;
  font-weight: 500;
}

.fd-proc-more {
  margin-top: 9px;
  padding-top: 8px;
  border-top: 1px dashed var(--line);
}

.fd-proc-more > summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  color: var(--accent-strong);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  list-style: none;
}

.fd-proc-more > summary::-webkit-details-marker {
  display: none;
}

.fd-proc-more > summary::after {
  content: "▾";
  color: var(--muted);
  font-size: 12px;
  transition: transform var(--fast) var(--ease);
}

.fd-proc-steps {
  display: grid;
  gap: 7px;
  margin: 10px 0 0;
  padding: 0;
  list-style: none;
}

.fd-proc-steps li {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  color: var(--ink);
  font-size: 14px;
  line-height: 1.65;
}

.fd-proc-step-num {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  width: 23px;
  height: 23px;
  margin-top: 1px;
  border-radius: 999px;
  background: var(--accent);
  color: var(--surface);
  font-size: 12.5px;
  font-weight: 700;
}

.fd-proc-facts {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
  margin: 12px 0 0;
}

.fd-proc-facts div {
  padding: 8px 11px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
}

.fd-proc-facts dt {
  color: var(--muted-strong);
  font-size: 12px;
}

.fd-proc-facts dd {
  margin: 2px 0 0;
  color: var(--ink);
  font-size: 13.5px;
  line-height: 1.55;
  word-break: break-word;
}

.fd-proc-sources {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 4px 12px;
  margin-top: 10px;
  font-size: 13px;
}

.fd-proc-sources span {
  color: var(--muted-strong);
  flex-shrink: 0;
}

.fd-proc-sources a {
  color: var(--accent-strong);
  text-decoration: underline;
  word-break: break-word;
}

.fd-proc-region {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  margin: 10px 0 0;
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.6;
}

.fd-proc-region :deep(svg) {
  flex-shrink: 0;
  margin-top: 2px;
  color: var(--clay);
}

.fd-rest-procs {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0 16px 14px;
  list-style: none;
}

.fd-rest-procs li {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding-top: 8px;
  border-top: 1px solid var(--line);
  font-size: 14px;
}

.fd-rest-procs span {
  color: var(--muted-strong);
  text-align: right;
}

.fd-all-procedures {
  display: inline-block;
  margin-top: 14px;
  color: var(--accent-strong);
  font-size: 14px;
  font-weight: 600;
  text-decoration: underline;
}

.fd-inline-note {
  margin: 10px 0 0;
  padding: 8px 11px;
  border-left: 3px solid var(--accent);
  border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
  background: var(--surface-soft);
  color: var(--ink-soft);
  font-size: 13px;
  line-height: 1.6;
}

.fd-actions {
  margin-top: 20px;
  padding: clamp(20px, 2.4vw, 28px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
}

.fd-notice {
  margin: 0 0 12px;
  color: var(--accent-strong);
  font-size: 14px;
  font-weight: 600;
}

.fd-action-buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}

.fd-boundary {
  margin: 16px 0 0;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.7;
}

@media (max-width: 820px) {
  .fd-scene-grid {
    grid-template-columns: 1fr;
  }

  .fd-summary {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 600px) {
  .fd-skeleton-grid,
  .fd-facts,
  .fd-proc-facts {
    grid-template-columns: 1fr;
  }

  .fd-warnings li {
    align-items: flex-start;
    flex-direction: column;
  }

  .fd-asset-head,
  .fd-more-list li {
    flex-direction: column;
  }
}

@media (min-width: 821px) and (max-width: 980px) {
  .fd-summary {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  }

  .fd-summary-art {
    display: none;
  }
}

@media (max-width: 640px) {
  .fd-stats {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .fd-stat span {
    font-size: 12.5px;
    line-height: 1.4;
  }
}

@media (max-width: 640px) {
  .fd-scene .fd-scene-icon {
    width: 36px;
    height: 36px;
    border-radius: 11px;
  }

  .fd-asset-icon {
    width: 34px;
    height: 34px;
    border-radius: 10px;
  }
}


.fd-assets-more {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 42px;
  margin-top: 8px;
  border: 1px dashed var(--line-strong);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: var(--accent-strong);
  font: inherit;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}
.fd-assets-more:hover { border-color: var(--accent); }
.fd-assets-more:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
@media (max-width: 820px) {
  .fd-scene-grid { grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
  .fd-scene { justify-content: center; gap: 4px; padding: 9px 6px; text-align: center; }
  .fd-scene .fd-scene-icon, .fd-scene .fd-scene-arrow, .fd-scene .fd-scene-copy span { display: none; }
  .fd-scene strong { font-size: 12.5px; line-height: 1.35; }
  .fd-summary-art { display: none; }
}
@media (max-width: 640px) {
  .fd-steps { gap: 6px; margin-top: 10px; }
  .fd-step-toggle { gap: 9px; padding: 9px 11px; }
  .fd-step-text { font-size: 13px; line-height: 1.55; }
  .fd-section-head { gap: 4px; }
}
@media (max-width: 420px) {
  .fd-jump { justify-content: space-between; }
  .fd-jump-label { display: none; }
  .fd-jump-btn { flex: 1 0 auto; padding: 0 8px; font-size: 12px; }
}

.fd-jump {
  position: sticky;
  top: calc(var(--topbar-h) + 6px);
  z-index: 11;
  display: flex;
  align-items: center;
  gap: 6px;
  margin: -2px 0 14px;
  padding: 6px 8px;
  overflow-x: auto;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: color-mix(in srgb, var(--surface) 92%, transparent);
  box-shadow: var(--shadow-sm);
  backdrop-filter: blur(12px);
  scrollbar-width: none;
}
.fd-jump::-webkit-scrollbar { display: none; }
.fd-jump-label {
  display: inline-flex;
  flex-shrink: 0;
  align-items: center;
  gap: 4px;
  padding: 0 6px 0 4px;
  color: var(--muted-strong);
  font-size: 11.5px;
  font-weight: 700;
  white-space: nowrap;
}
.fd-jump-btn {
  flex-shrink: 0;
  min-height: 34px;
  padding: 0 11px;
  border: 1px solid transparent;
  border-radius: 999px;
  background: var(--surface-soft);
  color: var(--ink-soft);
  font: inherit;
  font-size: 12.5px;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
}
.fd-jump-btn:hover { border-color: var(--accent); background: var(--accent-soft); color: var(--accent-strong); }
.fd-jump-btn:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
#fd-contacts-title, #fd-assets-title, #fd-today-title, #fd-procedures-title { scroll-margin-top: calc(var(--topbar-h) + 70px); }
@media (max-width: 640px) {
  .fd-jump { margin-bottom: 12px; padding: 5px 6px; }
  .fd-jump-btn { min-height: 36px; padding: 0 10px; }
}
</style>
