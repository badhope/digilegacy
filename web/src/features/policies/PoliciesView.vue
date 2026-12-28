<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { RouterLink, useRoute } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import EmptyState from "@/shared/ui/EmptyState.vue";
import ErrorState from "@/shared/ui/ErrorState.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import AssetTabs from "@/features/assets/AssetTabs.vue";
import SkeletonBlock from "@/shared/ui/SkeletonBlock.vue";
import StackedBar from "@/shared/ui/StackedBar.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import { formatDateTime } from "@/shared/format";
import { usePolicyI18n } from "./messages";
import { useResource } from "@/platform/useResource";
import { platformClient } from "@/platform/client";
import type { Policy, PolicyCandidate, ProvenanceStatus } from "@/platform/types";
import { artTilt } from "@/shared/ui/artTilt";

const vArtTilt = artTilt;

const { t, locale } = useI18n();
const { tp } = usePolicyI18n();
const route = useRoute();
const query = ref(String(route.query.q ?? ""));
const category = ref("");
const mobilePane = ref<"list" | "detail">("list");
const narrow = ref(narrowPolicyLayout());
const POLICY_PAGE_SIZE = 20;
const MOBILE_PAGE_SIZE = 8;
function pageSize(): number {
  return narrow.value ? MOBILE_PAGE_SIZE : POLICY_PAGE_SIZE;
}
const { data, loading, error, reload } = useResource(() =>
  platformClient.listPolicies({
    limit: pageSize(),
    ...(query.value.trim() ? { q: query.value.trim() } : {}),
    ...(category.value ? { category: category.value } : {}),
  }),
);
const selected = ref<Policy | null>(null);
const listRef = ref<HTMLElement | null>(null);
const detailRef = ref<HTMLElement | null>(null);
const loadingMore = ref(false);
const provenanceStatus = ref("unverified");
const provenanceSource = ref("");
const provenanceNote = ref("");
const provenanceSaving = ref(false);
const provenanceSaved = ref("");
const detailLoading = ref(false);
const detailError = ref<string | null>(null);
const items = computed(() => data.value?.items ?? []);
const total = computed(() => data.value?.total ?? items.value.length);
const categories = computed(() => data.value?.categories ?? []);
const nextCursor = computed(() => data.value?.nextCursor ?? null);
const activeCandidates = ref<PolicyCandidate[]>([]);
const candidatesLoading = ref(false);
const candidatesError = ref<string | null>(null);
const syncing = ref(false);
const syncMessage = ref("");
const syncError = ref<string | null>(null);
const syncAt = ref("");
const syncAtLabel = computed(() => (syncAt.value ? formatDateTime(syncAt.value, locale.value, true) : ""));
const candidateBusy = ref("");
const activeCandidateCount = computed(() => activeCandidates.value.length);

const provenanceSegments = computed(() => {
  const count = (status: ProvenanceStatus) => items.value.filter((item) => item.provenance.status === status).length;
  return [
    { key: "verified", label: tp("policies.overview.verified"), value: count("verified"), tone: "accent" as const },
    { key: "source_cited", label: tp("policies.overview.cited"), value: count("source_cited"), tone: "info" as const },
    { key: "unverified", label: tp("policies.overview.unverified"), value: count("unverified"), tone: "amber" as const },
    { key: "disputed", label: tp("policies.overview.disputed"), value: count("disputed"), tone: "danger" as const },
  ];
});

async function reloadCandidates() {
  candidatesLoading.value = true;
  candidatesError.value = null;
  const envelope = await platformClient.listPolicyCandidates({ status: "all", limit: 100 });
  candidatesLoading.value = false;
  if (!envelope.success || !envelope.data) {
    candidatesError.value = envelope.message || envelope.code;
    return;
  }
  activeCandidates.value = envelope.data.items.filter(
    (item) => item.status === "pending" || item.status === "conflict",
  );
  syncAt.value = envelope.data.lastSyncAt;
}

async function syncPolicies() {
  if (syncing.value) return;
  syncing.value = true;
  syncMessage.value = "";
  syncError.value = null;
  try {
    const envelope = await platformClient.syncPolicies();
    if (!envelope.success || !envelope.data) {
      syncError.value = envelope.message || envelope.code;
      return;
    }
    syncMessage.value = envelope.data.message;
    syncAt.value = envelope.data.lastSyncAt;
    await reloadCandidates();
  } finally {
    syncing.value = false;
  }
}

async function decideCandidate(candidate: PolicyCandidate, action: "approve" | "reject") {
  if (candidateBusy.value) return;
  candidateBusy.value = candidate.id;
  candidatesError.value = null;
  try {
    const envelope = await platformClient.decidePolicyCandidate({
      id: candidate.id,
      action,
    });
    if (!envelope.success || !envelope.data) {
      candidatesError.value = envelope.message || envelope.code;
      return;
    }
    if (action === "approve") {
      selected.value = null;
      await reload();
    }
    await reloadCandidates();
  } finally {
    candidateBusy.value = "";
  }
}

function syncNarrow() {
  narrow.value = narrowPolicyLayout();
  if (!narrow.value) mobilePane.value = "list";
}

onMounted(() => {
  syncNarrow();
  window.addEventListener("resize", syncNarrow);
  void reloadCandidates();
});
onBeforeUnmount(() => window.removeEventListener("resize", syncNarrow));

async function loadMore() {
  if (!nextCursor.value || loadingMore.value) return;
  loadingMore.value = true;
  const envelope = await platformClient.listPolicies({
    limit: pageSize(),
    cursor: nextCursor.value,
    ...(query.value.trim() ? { q: query.value.trim() } : {}),
    ...(category.value ? { category: category.value } : {}),
  });
  loadingMore.value = false;
  if (!envelope.success || !envelope.data) return;
  data.value = {
    ...envelope.data,
    items: [...items.value, ...envelope.data.items],
  };
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch([query, category], () => {
  selected.value = null;
  mobilePane.value = "list";
  detailError.value = null;
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => reload(), 250);
});

function narrowPolicyLayout(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(max-width: 980px)").matches
  );
}

function backToList() {
  if (narrow.value) {
    mobilePane.value = "list";
    if (typeof window !== "undefined") window.scrollTo({ top: 0, behavior: "smooth" });
    return;
  }
  listRef.value?.scrollIntoView({ behavior: "smooth", block: "start" });
}

async function select(policy: Policy, fromUser = false) {
  selected.value = policy;
  provenanceStatus.value = policy.provenance.status;
  provenanceSource.value = policy.provenance.sourceUrl;
  provenanceNote.value = policy.provenance.note;
  provenanceSaved.value = "";
  detailLoading.value = true;
  detailError.value = null;
  if (fromUser && narrow.value) {
    // On narrow screens a policy replaces the list instead of stacking below it.
    mobilePane.value = "detail";
    await nextTick();
    if (typeof window !== "undefined") window.scrollTo({ top: 0, behavior: "smooth" });
  }
  const envelope = await platformClient.getPolicy(policy.id);
  detailLoading.value = false;
  if (!envelope.success || !envelope.data) {
    detailError.value = envelope.message || envelope.code;
    return;
  }
  selected.value = envelope.data;
  provenanceStatus.value = envelope.data.provenance.status;
  provenanceSource.value = envelope.data.provenance.sourceUrl;
  provenanceNote.value = envelope.data.provenance.note;
  provenanceSaved.value = "";
}

watch(
  items,
  (list) => {
    if (!selected.value && list.length) void select(list[0]);
  },
  { immediate: true },
);

async function saveProvenance() {
  if (!selected.value || provenanceSaving.value) return;
  provenanceSaving.value = true;
  provenanceSaved.value = "";
  try {
    const envelope = await platformClient.setPolicyProvenance({
      id: selected.value.id,
      status: provenanceStatus.value,
      sourceUrl: provenanceSource.value.trim(),
      note: provenanceNote.value.trim(),
    });
    if (!envelope.success || !envelope.data) {
      detailError.value = envelope.message || envelope.code;
      return;
    }
    selected.value = envelope.data;
    provenanceSaved.value = tp("policies.provenance.saved");
  } finally {
    provenanceSaving.value = false;
  }
}

function calculateCandidateTone(status: string): "planned" | "degraded" {
  return status === "conflict" ? "degraded" : "planned";
}

function statusTone(status: ProvenanceStatus): "ready" | "planned" | "degraded" {
  if (status === "verified" || status === "source_cited") return "ready";
  if (status === "disputed") return "degraded";
  return "planned";
}

function safeUrl(value: string): string | null {
  return /^https?:\/\//.test(value.trim()) ? value.trim() : null;
}

function splitList(value: string): string[] {
  return value
    .split(/[,，;；\n]/)
    .map((item) => item.trim())
    .filter(Boolean);
}

function splitSteps(value: string | undefined): string[] {
  if (!value) return [];
  return value
    .split(/\n+/)
    .map((item) => item.trim())
    .filter(Boolean);
}

const PLATFORM_TONES = ["green", "red", "amber", "blue", "clay", "purple", "teal", "slate"] as const;

function platformTone(policy: Policy): string {
  const seed = `${policy.name}${policy.category}`;
  let hash = 0;
  for (let i = 0; i < seed.length; i += 1) hash = (hash * 31 + seed.charCodeAt(i)) >>> 0;
  return PLATFORM_TONES[hash % PLATFORM_TONES.length];
}

function platformInitial(policy: Policy): string {
  return policy.name.trim().slice(0, 1).toUpperCase() || "P";
}

function difficultyLevel(value: string | undefined): number {
  if (!value) return 0;
  if (/困难|高|复杂/.test(value)) return 3;
  if (/中/.test(value)) return 2;
  if (/低|易|简单/.test(value)) return 1;
  return 0;
}
</script>

<template>
  <div class="policies-page" :class="{ 'is-mobile-detail': narrow && mobilePane === 'detail' }">
    <PageHeader :eyebrow="tp('policies.eyebrow')" :title="tp('policies.title')" :description="tp('policies.description')" />

    <section class="policy-honesty" :aria-label="tp('policies.notice.aria')">
      <div>
        <strong>{{ tp("policies.notice.lead") }}</strong>{{ tp("policies.notice.body") }}<RouterLink to="/procedures">{{ tp("policies.notice.link") }}</RouterLink>{{ tp("policies.notice.tail") }}
      </div>
    </section>

    <AssetTabs />

    <div class="policy-toolbar">
      <label class="search-field">
        <AppIcon name="search" :size="18" />
        <input v-model="query" type="search" :placeholder="tp('policies.search')" />
      </label>
      <label class="select-field">
        <span>{{ tp("policies.category") }}</span>
        <select v-model="category">
          <option value="">{{ tp("policies.category.all") }}</option>
          <option v-for="item in categories" :key="item" :value="item">{{ item }}</option>
        </select>
      </label>
      <span class="policy-count">{{ tp("policies.count", { count: total }) }}</span>
    </div>

    <section class="policy-sync">
      <div class="sync-copy">
        <strong>{{ tp("policies.sync") }}</strong>
        <span v-if="syncError" class="sync-error">{{ syncError }}</span>
        <span v-else-if="syncMessage" class="sync-message">{{ syncMessage }}</span>
        <span v-else class="muted">
          {{ syncAt ? tp("policies.lastSync", { at: syncAtLabel }) : tp("policies.neverSynced") }}
        </span>
      </div>
      <AppButton variant="primary" size="sm" :disabled="syncing" @click="syncPolicies">
        {{ syncing ? t("common.loading") : tp("policies.syncAction") }}
      </AppButton>
    </section>

    <section v-if="activeCandidateCount" class="candidate-panel" aria-live="polite">
      <header class="candidate-panel-head">
        <strong>{{ tp("policies.candidates", { count: activeCandidateCount }) }}</strong>
      </header>
      <p v-if="candidatesError" class="sync-error">{{ candidatesError }}</p>
      <article v-for="candidate in activeCandidates" :key="candidate.id" class="candidate-card">
        <header class="candidate-head">
          <div>
            <strong>{{ candidate.name }}</strong>
            <p class="mono">{{ candidate.platformId }} · {{ candidate.source }}</p>
          </div>
          <StatusPill
            :tone="calculateCandidateTone(candidate.status)"
            :label="
              candidate.status === 'conflict'
                ? tp('policies.candidateConflict')
                : tp('policies.candidatePending')
            "
          />
        </header>
        <details class="candidate-diff">
          <summary>{{ tp("policies.candidateFields", { count: candidate.changedFields.length }) }}</summary>
          <div v-for="field in candidate.diff" :key="field.field" class="diff-row">
            <span class="diff-field mono">{{ field.field }}</span>
            <span class="diff-value">{{ field.before || "—" }} → {{ field.after || "—" }}</span>
          </div>
        </details>
        <div class="candidate-actions">
          <AppButton
            variant="primary"
            size="sm"
            :disabled="candidateBusy === candidate.id"
            @click="decideCandidate(candidate, 'approve')"
          >
            {{ candidateBusy === candidate.id ? t("common.loading") : tp("policies.approve") }}
          </AppButton>
          <AppButton
            variant="ghost"
            size="sm"
            :disabled="candidateBusy === candidate.id"
            @click="decideCandidate(candidate, 'reject')"
          >
            {{ tp("policies.reject") }}
          </AppButton>
        </div>
      </article>
    </section>

    <div v-if="loading" class="policy-loading" aria-busy="true">
      <div class="summary-skeleton">
        <div class="summary-skeleton-copy">
          <SkeletonBlock width="120px" height="20px" />
          <SkeletonBlock width="240px" height="14px" />
          <SkeletonBlock width="100%" height="46px" />
        </div>
        <div class="summary-skeleton-chart">
          <SkeletonBlock width="120px" height="14px" />
          <SkeletonBlock width="100%" height="14px" />
          <SkeletonBlock width="70%" height="14px" />
        </div>
      </div>
      <div class="policy-skeleton-grid">
        <div v-for="index in 4" :key="index" class="policy-skeleton">
          <SkeletonBlock width="64%" height="18px" />
          <SkeletonBlock width="40%" height="13px" />
          <SkeletonBlock width="80%" height="26px" />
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

    <template v-else>
      <section v-if="items.length" class="policy-summary" aria-labelledby="policy-summary-title">
        <div class="summary-copy">
          <img v-art-tilt class="summary-art" src="/illustrations/policies-cards.webp" alt="" width="512" height="384" loading="lazy" />
          <h2 id="policy-summary-title">{{ tp("policies.overview.title") }}</h2>
          <p>{{ tp("policies.overview.note") }}</p>
          <div class="summary-figures">
            <div>
              <strong>{{ items.length }}</strong>
              <span>{{ tp("policies.overview.loaded") }}</span>
            </div>
            <div>
              <strong>{{ total }}</strong>
              <span>{{ tp("policies.overview.total") }}</span>
            </div>
            <div>
              <strong>{{ categories.length }}</strong>
              <span>{{ tp("policies.overview.categories") }}</span>
            </div>
          </div>
        </div>
        <div class="summary-chart">
          <div class="summary-chart-head">
            <span>{{ tp("policies.overview.composition") }}</span>
            <small>{{ tp("policies.overview.loadedHint", { count: items.length }) }}</small>
          </div>
          <StackedBar :segments="provenanceSegments" :ariaLabel="tp('policies.overview.composition')" />
        </div>
      </section>

      <div v-if="!items.length" class="policy-empty">
        <EmptyState :title="tp('policies.empty')" :note="tp('policies.emptyHint')" />
      </div>

      <div v-else class="policy-layout" :class="{ 'is-detail': narrow && mobilePane === 'detail' }">
        <aside ref="listRef" class="policy-list" :aria-label="tp('policies.title')">
          <button
            v-for="policy in items"
            :key="policy.id"
            type="button"
            class="policy-row"
            :class="{ active: selected?.id === policy.id }"
            @click="select(policy, true)"
          >
            <span class="platform-tile" :class="`is-${platformTone(policy)}`" aria-hidden="true">{{ platformInitial(policy) }}</span>
            <span class="policy-row-main">
              <strong>{{ policy.name }}</strong>
              <span>{{ policy.category }} <span v-if="policy.subtype">· {{ policy.subtype }}</span></span>
            </span>
            <span class="policy-row-side">
              <StatusPill
                :tone="statusTone(policy.provenance.status)"
                :label="tp(`policies.provenance.${policy.provenance.status}`)"
              />
              <AppIcon name="chevron-right" :size="16" />
            </span>
          </button>
          <button
            v-if="nextCursor"
            type="button"
            class="policy-more"
            :disabled="loadingMore"
            @click="loadMore"
          >
            {{ loadingMore ? t("common.loading") : t("common.loadMore") }}
          </button>
        </aside>

        <section ref="detailRef" class="policy-detail">
          <button v-if="selected" type="button" class="link-button detail-back" @click="backToList">
            {{ tp("policies.backToList") }}
          </button>
          <div v-if="detailLoading" class="detail-loading">
            <SkeletonBlock width="55%" height="26px" />
            <SkeletonBlock width="100%" height="120px" />
          </div>
          <ErrorState
            v-else-if="detailError"
            :title="t('error.generic')"
            :message="detailError"
            :retry-label="t('common.retry')"
            @retry="selected && select(selected)"
          />
          <template v-else-if="selected">
            <div class="detail-head">
              <span class="platform-tile is-lg" :class="`is-${platformTone(selected)}`" aria-hidden="true">{{ platformInitial(selected) }}</span>
              <div class="detail-title">
                <p class="detail-kicker">{{ selected.category }}<span v-if="selected.subtype"> · {{ selected.subtype }}</span></p>
                <h2>{{ selected.name }}</h2>
                <p v-if="selected.nameEn" class="detail-en">{{ selected.nameEn }}</p>
              </div>
              <StatusPill
                :tone="statusTone(selected.provenance.status)"
                :label="tp(`policies.provenance.${selected.provenance.status}`)"
              />
            </div>

            <div class="detail-meta">
              <div class="detail-meta-tile">
                <span class="detail-meta-label"><AppIcon name="route" :size="14" />{{ tp("policies.difficulty") }}</span>
                <strong>
                  {{ selected.estimatedDifficulty || "—" }}
                  <span v-if="difficultyLevel(selected.estimatedDifficulty)" class="difficulty-bars" aria-hidden="true">
                    <i v-for="bar in 3" :key="bar" :class="{ 'is-on': bar <= difficultyLevel(selected.estimatedDifficulty) }" />
                  </span>
                </strong>
              </div>
              <div class="detail-meta-tile">
                <span class="detail-meta-label"><AppIcon name="clock" :size="14" />{{ tp("policies.time") }}</span>
                <strong>{{ selected.estimatedTimeDays || "—" }}</strong>
              </div>
              <div class="detail-meta-tile">
                <span class="detail-meta-label"><AppIcon name="folder" :size="14" />{{ tp("policies.category") }}</span>
                <strong>{{ selected.category }}</strong>
              </div>
              <div class="detail-meta-tile">
                <span class="detail-meta-label"><AppIcon name="file" :size="14" />{{ tp("policies.form") }}</span>
                <strong><AppIcon v-if="selected.inheritable" name="check" :size="15" /><template v-else>—</template></strong>
              </div>
            </div>

            <section class="detail-block">
              <h3><AppIcon name="folder" :size="16" />{{ tp("policies.documents") }}</h3>
              <ul v-if="splitList(selected.requiredDocuments).length" class="detail-list detail-chips">
                <li v-for="item in splitList(selected.requiredDocuments)" :key="item"><AppIcon name="file" :size="13" />{{ item }}</li>
              </ul>
              <p v-else class="muted">—</p>
            </section>

            <section class="detail-block">
              <h3><AppIcon name="route" :size="16" />{{ tp("policies.process") }}</h3>
              <ol v-if="splitSteps(selected.processDescription).length" class="detail-steps">
                <li v-for="(step, index) in splitSteps(selected.processDescription)" :key="index">
                  <span>{{ index + 1 }}</span>
                  <p>{{ step }}</p>
                </li>
              </ol>
              <p v-else class="muted">—</p>
            </section>

            <section class="detail-block" v-if="selected.notes">
              <h3><AppIcon name="info" :size="16" />{{ tp("policies.notes") }}</h3>
              <p class="pre-line">{{ selected.notes }}</p>
            </section>

            <section class="detail-block" v-if="selected.riskWarnings">
              <h3><AppIcon name="alert" :size="16" />{{ tp("policies.risk") }}</h3>
              <p class="pre-line risk">{{ selected.riskWarnings }}</p>
            </section>

            <section class="detail-block" v-if="selected.monetizationPath">
              <h3><AppIcon name="sparkle" :size="16" />{{ tp("policies.monetization") }}</h3>
              <p class="pre-line">{{ selected.monetizationPath }}</p>
            </section>

            <section class="detail-block source-block">
              <h3><AppIcon name="shield" :size="16" />{{ tp("policies.source") }}</h3>
              <p>{{ tp(`policies.provenance.${selected.provenance.status}`) }} · {{ selected.dataSource || selected.provenance.note }}</p>
              <div class="source-actions">
                <a
                  v-if="safeUrl(selected.officialPolicyUrl)"
                  class="source-link"
                  :href="safeUrl(selected.officialPolicyUrl)!"
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  {{ tp("policies.sourceOpen") }} <AppIcon name="external" :size="13" />
                </a>
                <a
                  v-if="safeUrl(selected.inheritanceFormUrl)"
                  class="source-link"
                  :href="safeUrl(selected.inheritanceFormUrl)!"
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  {{ tp("policies.form") }} <AppIcon name="external" :size="13" />
                </a>
              </div>
            </section>

            <section class="provenance-editor">
              <h3>{{ tp("policies.provenance.edit") }}</h3>
              <p class="muted">{{ tp("policies.provenance.hint") }}</p>
              <div class="provenance-grid">
                <label>
                  <span>{{ tp("policies.provenance.status") }}</span>
                  <select v-model="provenanceStatus">
                    <option value="unverified">{{ tp("policies.provenance.unverified") }}</option>
                    <option value="source_cited">{{ tp("policies.provenance.source_cited") }}</option>
                    <option value="verified">{{ tp("policies.provenance.verified") }}</option>
                    <option value="disputed">{{ tp("policies.provenance.disputed") }}</option>
                  </select>
                </label>
                <label>
                  <span>{{ tp("policies.provenance.sourceUrl") }}</span>
                  <input v-model="provenanceSource" type="url" placeholder="https://" />
                </label>
              </div>
              <label class="provenance-note">
                <span>{{ tp("policies.provenance.note") }}</span>
                <textarea v-model="provenanceNote" rows="2" />
              </label>
              <div class="provenance-actions">
                <AppButton variant="primary" size="sm" :disabled="provenanceSaving" @click="saveProvenance">
                  {{ provenanceSaving ? tp("policies.provenance.saving") : tp("policies.provenance.save") }}
                </AppButton>
                <span v-if="provenanceSaved" class="provenance-saved">{{ provenanceSaved }}</span>
              </div>
            </section>

            <div v-if="selected.tags" class="tag-row">
              <span v-for="tag in splitList(selected.tags)" :key="tag" class="tag">#{{ tag }}</span>
            </div>
          </template>
          <div v-else class="detail-placeholder">
            <AppIcon name="database" :size="28" />
            <p>{{ tp("policies.noSelection") }}</p>
          </div>
        </section>
      </div>
    </template>
  </div>
</template>

<style scoped>
.policy-honesty {
  margin-top: 16px;
  padding: 13px 16px;
  border: 1px solid var(--line);
  border-left: 3px solid var(--accent);
  border-radius: var(--radius-md);
  background: var(--surface);
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1.65;
}

.policy-honesty strong {
  color: var(--ink);
}

.policy-honesty a {
  color: var(--accent);
  font-weight: 600;
}

.policies-page {
  max-width: var(--content-max);
  margin: 0 auto;
}

.policy-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  margin-bottom: 16px;
}

.search-field {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 10px;
  max-width: 480px;
  min-height: 46px;
  padding: 0 16px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--muted);
}

.search-field input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--ink);
  font: inherit;
  font-size: 14.5px;
}

.select-field {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 46px;
  padding: 0 16px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--muted-strong);
  font-size: 13px;
  font-weight: 600;
}

.select-field select {
  border: 0;
  outline: none;
  background: transparent;
  color: var(--ink);
  font: inherit;
  font-size: 14px;
  font-weight: 400;
}

.policy-count {
  margin-left: auto;
  color: var(--muted);
  font-size: 13.5px;
}

.policy-sync {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 16px;
  padding: 14px 18px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
}

.sync-copy {
  display: grid;
  min-width: 0;
  gap: 3px;
}

.sync-copy strong {
  font-size: 15px;
  font-weight: 600;
}

.sync-copy .muted,
.sync-message,
.sync-error {
  overflow-wrap: anywhere;
  font-size: 13.5px;
  line-height: 1.5;
}

.sync-copy .muted {
  color: var(--muted-strong);
}

.sync-message {
  color: var(--accent-strong);
}

.sync-error {
  color: var(--amber);
}

.candidate-panel {
  display: grid;
  gap: 12px;
  margin-bottom: 16px;
  padding: 18px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.candidate-panel-head strong {
  font-size: 16px;
}

.candidate-card {
  display: grid;
  gap: 10px;
  padding: 16px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
}

.candidate-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.candidate-head strong {
  font-size: 16px;
}

.candidate-head p {
  overflow: hidden;
  margin: 4px 0 0;
  color: var(--muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.candidate-diff {
  padding-top: 10px;
  border-top: 1px solid var(--line);
}

.candidate-diff summary {
  color: var(--accent-strong);
  font-size: 13.5px;
  cursor: pointer;
}

.diff-row {
  display: grid;
  grid-template-columns: minmax(96px, 150px) minmax(0, 1fr);
  gap: 12px;
  padding: 8px 0;
  border-top: 1px dashed var(--line);
}

.diff-row:first-child {
  margin-top: 8px;
}

.diff-field {
  align-self: start;
  color: var(--muted);
  font-size: 12px;
  overflow-wrap: anywhere;
}

.diff-value {
  min-width: 0;
  color: var(--ink);
  font-size: 13.5px;
  line-height: 1.55;
  overflow-wrap: anywhere;
}

.candidate-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}

.policy-summary {
  display: grid;
  grid-template-columns: minmax(0, 0.95fr) minmax(0, 1.1fr);
  gap: clamp(20px, 3vw, 40px);
  align-items: center;
  margin-bottom: 20px;
  padding: clamp(20px, 2.4vw, 28px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background:
    radial-gradient(circle at 0% 0%, color-mix(in srgb, var(--info) 8%, transparent), transparent 55%),
    var(--surface);
  box-shadow: var(--shadow-sm);
}

.summary-copy {
  display: grid;
  gap: 5px;
}

.summary-art {
  display: block;
  width: 92px;
  height: 74px;
  margin-bottom: 4px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface-soft);
  object-fit: cover;
}

.platform-tile {
  display: grid;
  flex-shrink: 0;
  width: 36px;
  height: 36px;
  border-radius: 11px;
  background: #445a70;
  color: #fff;
  font-size: 15px;
  font-weight: 800;
  letter-spacing: -0.3px;
  place-items: center;
}

.platform-tile.is-lg {
  width: 50px;
  height: 50px;
  border-radius: 15px;
  font-size: 21px;
}

.platform-tile.is-green { background: #4b8b6b; }
.platform-tile.is-red { background: #b85a4a; }
.platform-tile.is-amber { background: #a87838; }
.platform-tile.is-blue { background: #3c6a94; }
.platform-tile.is-clay { background: #9a5e3e; }
.platform-tile.is-purple { background: #6f5c8e; }
.platform-tile.is-teal { background: #377a7a; }
.platform-tile.is-slate { background: #445a70; }

.summary-copy h2 {
  font-family: var(--font-display);
  font-size: clamp(24px, 2.4vw, 30px);
  font-weight: 500;
  line-height: 1.2;
}

.summary-copy p {
  margin: 0;
  color: var(--muted-strong);
  font-size: 14px;
  line-height: 1.55;
}

.summary-figures {
  display: flex;
  flex-wrap: wrap;
  gap: 12px 28px;
  margin-top: 12px;
}

.summary-figures div {
  display: grid;
  gap: 1px;
}

.summary-figures strong {
  font-family: var(--font-display);
  font-size: 34px;
  font-weight: 500;
  line-height: 1;
}

.summary-figures span {
  color: var(--muted);
  font-size: 13px;
}

.summary-chart {
  display: grid;
  gap: 12px;
  padding: 18px 20px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
}

.summary-chart-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  justify-content: space-between;
  gap: 4px 12px;
}

.summary-chart-head span {
  color: var(--ink-soft);
  font-size: 14px;
  font-weight: 600;
}

.summary-chart-head small {
  color: var(--muted);
  font-size: 12.5px;
}

.policy-layout {
  display: grid;
  grid-template-columns: minmax(0, 0.92fr) minmax(0, 1.18fr);
  gap: 18px;
  align-items: start;
}

.policy-list {
  display: grid;
  gap: 8px;
  max-height: min(72vh, 720px);
  overflow-y: auto;
  padding-right: 4px;
  scrollbar-gutter: stable;
}

.policy-row {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 11px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  color: var(--ink);
  text-align: left;
  cursor: pointer;
  transition:
    border-color var(--fast) var(--ease),
    background var(--fast) var(--ease),
    box-shadow var(--fast) var(--ease);
}

.policy-row:hover {
  border-color: color-mix(in srgb, var(--accent) 35%, var(--line));
  box-shadow: var(--shadow-sm);
}

.policy-row.active {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.policy-more {
  display: block;
  width: 100%;
  min-height: 44px;
  padding: 10px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface-soft);
  color: var(--accent-strong);
  font-size: 13.5px;
  cursor: pointer;
}

.policy-more:disabled {
  color: var(--muted);
  cursor: wait;
}

.policy-row-main {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 2px;
}

.policy-row-main strong {
  overflow: hidden;
  font-size: 15px;
  font-weight: 600;
  line-height: 1.35;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.policy-row-main span {
  color: var(--muted);
  font-size: 13px;
}

.policy-row-side {
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 8px;
  color: var(--muted);
}

.policy-detail {
  min-height: 380px;
  padding: 24px 26px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.detail-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 14px;
}

.detail-title {
  flex: 1;
  min-width: 0;
}

.detail-kicker {
  margin: 0 0 6px;
  color: var(--muted);
  font-size: 13px;
}

.detail-head h2 {
  margin: 0 0 4px;
  font-family: var(--font-display);
  font-size: clamp(25px, 2.6vw, 31px);
  font-weight: 500;
  line-height: 1.24;
}

.detail-en {
  margin: 0;
  color: var(--muted);
  font-size: 13.5px;
}

.detail-meta {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 9px;
  margin: 20px 0;
}

.detail-meta-tile {
  min-height: 76px;
  padding: 11px 12px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface-soft);
}

.detail-meta-label {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-bottom: 5px;
  color: var(--muted);
  font-size: 12px;
}

.detail-meta strong {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 15px;
  font-weight: 700;
  line-height: 1.35;
}

.difficulty-bars {
  display: inline-flex;
  align-items: flex-end;
  gap: 3px;
}

.difficulty-bars i {
  display: block;
  width: 4px;
  border-radius: 2px;
  background: var(--line-strong);
}

.difficulty-bars i:nth-child(1) { height: 7px; }
.difficulty-bars i:nth-child(2) { height: 10px; }
.difficulty-bars i:nth-child(3) { height: 13px; }
.difficulty-bars i.is-on { background: var(--clay); }

.detail-block {
  padding: 18px 0;
  border-top: 1px solid var(--line);
}

.detail-block h3 {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0 0 8px;
  font-family: var(--font-display);
  font-size: 20px;
  font-weight: 500;
}

.detail-block h3 :deep(svg) {
  color: var(--muted);
}

.detail-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
  padding-left: 0;
  list-style: none;
}

.detail-chips li {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  margin: 0;
  padding: 5px 10px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface);
  color: var(--ink-soft);
  font-size: 13px;
  line-height: 1.5;
}

.detail-steps {
  display: grid;
  gap: 9px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.detail-steps li {
  display: flex;
  align-items: flex-start;
  gap: 9px;
}

.detail-steps li > span {
  display: grid;
  flex-shrink: 0;
  width: 22px;
  height: 22px;
  margin-top: 2px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-size: 12px;
  font-weight: 700;
  place-items: center;
}

.detail-steps p {
  margin: 0;
  color: var(--ink-soft);
  font-size: 14.5px;
  line-height: 1.7;
}

.detail-block p,
.detail-list {
  margin: 0;
  color: var(--ink-soft);
  font-size: 15px;
  line-height: 1.8;
}

.detail-list {
  padding-left: 20px;
}

.detail-list li {
  margin: 5px 0;
}

.pre-line {
  white-space: pre-line;
}

.risk {
  color: var(--amber);
}

.source-block .source-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 16px;
  margin-top: 10px;
}

.source-link {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--accent-strong);
  font-size: 14px;
  text-decoration: none;
}

.source-link:hover {
  text-decoration: underline;
}

.provenance-editor {
  margin-top: 16px;
  padding: 18px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
}

.provenance-editor h3 {
  margin: 0 0 4px;
  font-size: 17px;
  font-weight: 600;
}

.provenance-editor .muted {
  margin: 0 0 12px;
  color: var(--muted-strong);
  font-size: 13px;
  line-height: 1.5;
}

.provenance-grid {
  display: grid;
  grid-template-columns: 1fr 1.5fr;
  gap: 10px;
}

.provenance-grid label,
.provenance-note {
  display: grid;
  gap: 5px;
}

.provenance-grid span,
.provenance-note span {
  color: var(--muted-strong);
  font-size: 13px;
  font-weight: 600;
}

.provenance-grid select,
.provenance-grid input,
.provenance-note textarea {
  width: 100%;
  min-height: 44px;
  padding: 8px 10px;
  border: 1px solid var(--line-strong);
  border-radius: 8px;
  outline: none;
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  font-size: 14px;
}

.provenance-grid select:focus,
.provenance-grid input:focus,
.provenance-note textarea:focus {
  border-color: var(--accent);
  outline: 2px solid var(--accent-soft);
  outline-offset: 1px;
}

.provenance-note {
  margin-top: 10px;
}

.provenance-actions {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-top: 12px;
}

.provenance-saved {
  color: var(--accent-strong);
  font-size: 13.5px;
}

.tag-row {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  padding-top: 16px;
  border-top: 1px solid var(--line);
}

.tag {
  padding: 4px 10px;
  border: 1px solid var(--line);
  border-radius: 99px;
  color: var(--muted-strong);
  font-size: 12.5px;
}

.detail-placeholder {
  display: grid;
  min-height: 320px;
  place-items: center;
  align-content: center;
  gap: 10px;
  color: var(--muted);
  font-size: 15px;
  text-align: center;
}

.policy-empty {
  padding: 24px 0;
}

.policy-loading {
  display: grid;
  gap: 16px;
}

.summary-skeleton {
  display: grid;
  grid-template-columns: 0.95fr 1.1fr;
  gap: 32px;
  padding: 26px;
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
}

.summary-skeleton-copy,
.summary-skeleton-chart {
  display: grid;
  gap: 12px;
  align-content: start;
}

.policy-skeleton-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px;
}

.policy-skeleton {
  display: grid;
  gap: 10px;
  padding: 18px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
}

@media (max-width: 980px) {
  .policy-layout,
  .policy-summary,
  .summary-skeleton,
  .policy-skeleton-grid {
    grid-template-columns: 1fr;
  }

  .policy-list {
    max-height: none;
    overflow: visible;
    padding-right: 0;
  }

  .policy-summary,
  .summary-skeleton {
    gap: 18px;
  }

  .detail-meta {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 640px) {
  .policy-toolbar {
    align-items: stretch;
  }

  .search-field {
    max-width: none;
    flex-basis: 100%;
  }

  .select-field {
    flex: 1;
    min-width: 0;
  }

  .policy-count {
    width: 100%;
    margin-left: 0;
    text-align: right;
  }

  .policy-sync {
    align-items: flex-start;
    flex-direction: column;
  }

  .candidate-head {
    flex-direction: column;
  }

  .diff-row {
    grid-template-columns: 1fr;
    gap: 4px;
  }

  .policy-detail {
    padding: 18px 16px;
  }

  .provenance-grid {
    grid-template-columns: 1fr;
  }

  .policy-row {
    flex-wrap: wrap;
  }

  .policy-row-main strong {
    white-space: normal;
  }
}

@media (max-width: 640px) {
  .platform-tile {
    width: 32px;
    height: 32px;
    border-radius: 9px;
    font-size: 13px;
  }

  .platform-tile.is-lg {
    width: 42px;
    height: 42px;
    border-radius: 12px;
    font-size: 18px;
  }

  .summary-art {
    width: 74px;
    height: 60px;
  }

  .detail-meta-tile {
    min-height: 66px;
    padding: 9px 10px;
  }
}


.detail-back {
  display: none;
  align-items: center;
  min-height: 34px;
  margin-bottom: 10px;
  padding: 0 4px;
  font-size: 13.5px;
}

.policy-detail {
  scroll-margin-top: 84px;
}

@media (max-width: 980px) {
  .detail-back {
    display: inline-flex;
  }
}

@media (max-width: 980px) {
  .policy-layout.is-detail .policy-list { display: none; }
  .policy-layout:not(.is-detail) .policy-detail { display: none; }
  .policies-page.is-mobile-detail .policy-honesty,
  .policies-page.is-mobile-detail .policy-toolbar,
  .policies-page.is-mobile-detail .policy-sync,
  .policies-page.is-mobile-detail .candidate-panel,
  .policies-page.is-mobile-detail .policy-summary { display: none; }
  .policies-page.is-mobile-detail .policy-layout { grid-template-columns: 1fr; }
}
@media (max-width: 640px) {
  .policy-summary { display: none; }
}
</style>
