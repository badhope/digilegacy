<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { RouterLink, useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import BarList from "@/shared/ui/BarList.vue";
import EmptyState from "@/shared/ui/EmptyState.vue";
import ErrorState from "@/shared/ui/ErrorState.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import AssetTabs from "./AssetTabs.vue";
import AssetEditor from "./AssetEditor.vue";
import { ASSET_KIND_GROUPS, assetGroupLabel, assetKindLabel, assetValueStatusLabel, formatAssetValue, type AssetDraft } from "./model";
import SkeletonBlock from "@/shared/ui/SkeletonBlock.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import { formatDate } from "@/shared/format";
import { useResource } from "@/platform/useResource";
import { loadOverview } from "@/features/overview/api";
import type { AssetKind } from "@/platform/types";
import { loadAssets } from "./api";
import { platformClient } from "@/platform/client";
import { readAssetDraft, clearAssetDraft } from "./draftStorage";
import { platformEntry, platformJump, platformText } from "./platformLinks";

const router = useRouter();
const { t, locale } = useI18n();
const pj = computed(() => platformJump(locale.value));
const query = ref("");
const status = ref<"all" | "active" | "archived">("all");
const kind = ref("");
const loadingMore = ref(false);
const createOpen = ref(false);
const addMenuOpen = ref(false);
const addMenu = ref<HTMLElement | null>(null);
const creating = ref(false);
const createError = ref("");
const createNotice = ref("");
const tokenMissing = ref(false);
const editorRef = ref<{ resetDraft: (previous?: AssetDraft) => void } | null>(null);
const overviewResource = useResource(loadOverview);

const loadPage = () =>
  loadAssets({
    status: status.value,
    limit: 50,
    ...(kind.value ? { kind: kind.value } : {}),
    ...(query.value.trim() ? { q: query.value.trim() } : {}),
  });
const { data, loading, error, reload } = useResource(loadPage);
const items = computed(() => data.value?.items ?? []);
const total = computed(() => data.value?.total ?? items.value.length);
const nextCursor = computed(() => data.value?.nextCursor ?? null);
const hasFilters = computed(
  () => Boolean(query.value.trim()) || status.value !== "all" || Boolean(kind.value),
);
const emptyTitle = computed(() => (hasFilters.value ? t("assets.table.empty") : t("assets.empty")));
const emptyActionLabel = computed(() =>
  hasFilters.value ? t("assets.filter.clear") : t("assets.add.open"),
);

const overview = computed(() => overviewResource.data.value);
const activeTotal = computed(() => overview.value?.assetsTotal ?? total.value);
const kindBars = computed(() => {
  const counts = new Map<string, number>();
  for (const asset of items.value) counts.set(asset.kind, (counts.get(asset.kind) ?? 0) + 1);
  const source = overview.value?.assetKinds?.length
    ? overview.value.assetKinds.map((item) => ({ kind: item.kind, count: item.count }))
    : Array.from(counts, ([key, count]) => ({ kind: key, count }));
  return source
    .map((item, index) => ({
      key: item.kind,
      label: assetKindLabel(item.kind as AssetKind, locale.value),
      value: item.count,
      index,
    }))
    .sort((a, b) => b.value - a.value || a.label.localeCompare(b.label));
});

function pickKind(next: string) {
  kind.value = kind.value === next ? "" : next;
}

function kindTone(assetKind: AssetKind): string {
  if (["financial", "real_estate", "vehicle", "business"].includes(assetKind)) return "tone-clay";
  if (["file", "device", "domain", "intellectual_property"].includes(assetKind)) return "tone-info";
  if (["other", "physical", "virtual_item", "identity", "membership"].includes(assetKind)) return "tone-amber";
  return "tone-accent";
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch([query, status, kind], () => {
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => reload(), 250);
});

async function loadMore() {
  if (!nextCursor.value || loadingMore.value) return;
  loadingMore.value = true;
  const envelope = await loadAssets({
    status: status.value,
    limit: 50,
    ...(kind.value ? { kind: kind.value } : {}),
    ...(query.value.trim() ? { q: query.value.trim() } : {}),
    cursor: nextCursor.value,
  });
  loadingMore.value = false;
  if (!envelope.success || !envelope.data) return;
  data.value = {
    ...envelope.data,
    items: [...items.value, ...envelope.data.items],
  };
}

function openCreate() {
  addMenuOpen.value = false;
  createNotice.value = "";
  createOpen.value = true;
}

function resetFilters() {
  query.value = "";
  status.value = "all";
  kind.value = "";
}

function handleEmptyAction() {
  if (hasFilters.value) {
    resetFilters();
    return;
  }
  openCreate();
}

function openDiscover() {
  addMenuOpen.value = false;
  router.push("/assets/discover");
}

function closeAddMenu(event: MouseEvent) {
  if (addMenu.value && !addMenu.value.contains(event.target as Node)) addMenuOpen.value = false;
}

onMounted(() => {
  document.addEventListener("click", closeAddMenu);
  if (readAssetDraft()) createOpen.value = true;
});
onBeforeUnmount(() => document.removeEventListener("click", closeAddMenu));

async function createAsset(draft: AssetDraft, options: { continue: boolean }) {
  createError.value = "";
  tokenMissing.value = false;
  creating.value = true;
  try {
    const envelope = await platformClient.createAsset(draft);
    if (!envelope.success || !envelope.data) {
      tokenMissing.value = envelope.code === "AUTH_REQUIRED";
      createError.value = tokenMissing.value ? t("assets.create.tokenRequired") : envelope.message || envelope.code;
      return;
    }
    clearAssetDraft();
    if (options.continue) {
      editorRef.value?.resetDraft(draft);
      createNotice.value = t("assets.create.savedContinue");
    } else {
      createOpen.value = false;
      createNotice.value = t("assets.create.saved");
    }
    await Promise.all([reload(), overviewResource.refresh()]);
  } finally {
    creating.value = false;
  }
}
</script>

<template>
  <div class="assets-page">
    <PageHeader :eyebrow="t('assets.eyebrow')" :title="t('assets.title')" :description="t('assets.description')">
      <template #actions>
        <div ref="addMenu" class="add-menu-wrap">
          <AppButton variant="primary" size="sm" @click="addMenuOpen = !addMenuOpen">
            {{ t("assets.add.open") }}
            <AppIcon name="plus" :size="14" />
          </AppButton>
          <div v-if="addMenuOpen" class="add-menu">
            <button type="button" @click="openCreate">{{ t("assets.add.single") }}</button>
            <button type="button" @click="openDiscover">{{ t("assets.add.bulk") }}</button>
          </div>
        </div>
      </template>
    </PageHeader>

    <AssetTabs />

    <AssetEditor
      ref="editorRef"
      v-if="createOpen"
      mode="create"
      :saving="creating"
      :error="createError"
      :token-missing="tokenMissing"
      @submit="createAsset"
      @cancel="createOpen = false"
    />

    <div v-if="createNotice" class="save-note" role="status">{{ createNotice }}</div>

    <div v-if="loading" class="assets-loading" aria-busy="true">
      <div class="overview-skeleton">
        <div class="overview-skeleton-copy">
          <SkeletonBlock width="140px" height="22px" />
          <SkeletonBlock width="210px" height="14px" />
          <SkeletonBlock width="120px" height="38px" />
        </div>
        <div class="overview-skeleton-bars">
          <SkeletonBlock v-for="index in 4" :key="index" width="100%" height="18px" />
        </div>
      </div>
      <div class="toolbar-skeleton">
        <SkeletonBlock width="320px" height="46px" />
        <SkeletonBlock width="150px" height="46px" />
      </div>
      <div class="card-skeleton-grid">
        <div v-for="index in 4" :key="index" class="card-skeleton">
          <SkeletonBlock width="46px" height="46px" />
          <SkeletonBlock width="62%" height="20px" />
          <SkeletonBlock width="42%" height="14px" />
          <SkeletonBlock width="100%" height="40px" />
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
      <section v-if="kindBars.length" class="asset-overview" aria-labelledby="asset-overview-title">
        <div class="overview-copy">
          <span class="overview-mark" aria-hidden="true"><AppIcon name="assets" :size="22" /></span>
          <h2 id="asset-overview-title">{{ t("assets.overview.title") }}</h2>
          <p>{{ t("assets.overview.note") }}</p>
          <div class="overview-total">
            <strong>{{ activeTotal }}</strong>
            <span>{{ t("common.active") }}</span>
          </div>
        </div>
        <div class="overview-chart">
          <BarList
            :items="kindBars"
            :ariaLabel="t('assets.overview.title')"
            interactive
            :active-key="kind"
            @select="pickKind"
          />
        </div>
      </section>

      <div class="asset-toolbar">
        <label class="search-field">
          <AppIcon name="search" :size="18" />
          <input v-model="query" type="search" :placeholder="t('assets.search')" />
        </label>
        <label class="select-field">
          <span>{{ t("assets.filter") }}</span>
          <select v-model="status">
            <option value="all">{{ t("common.all") }}</option>
            <option value="active">{{ t("common.active") }}</option>
            <option value="archived">{{ t("common.archived") }}</option>
          </select>
        </label>
        <label class="select-field">
          <span>{{ t("assets.filter.type") }}</span>
          <select v-model="kind">
            <option value="">{{ t("assets.filter.allKinds") }}</option>
            <optgroup v-for="group in ASSET_KIND_GROUPS" :key="group.label" :label="assetGroupLabel(group.label, locale)">
              <option v-for="item in group.kinds" :key="item" :value="item">{{ assetKindLabel(item, locale) }}</option>
            </optgroup>
          </select>
        </label>
        <span class="asset-count">{{ t("assets.loadedCount", { count: items.length }) }}</span>
      </div>

      <div v-if="items.length" class="asset-grid">
        <article
          v-for="asset in items"
          :key="asset.id"
          class="asset-card"
        >
          <div class="asset-card-top">
            <span class="asset-glyph" :class="kindTone(asset.kind)" aria-hidden="true">
              <AppIcon name="assets" :size="20" />
            </span>
            <StatusPill
              :tone="asset.status === 'active' ? 'ready' : 'planned'"
              :label="asset.status === 'active' ? t('common.active') : t('common.archived')"
            />
          </div>
          <div class="asset-card-main">
            <span class="asset-kind">{{ assetKindLabel(asset.kind, locale) }}</span>
            <RouterLink :to="`/assets/${asset.id}`" class="asset-card-link">
              <h3>{{ asset.name }}</h3>
            </RouterLink>
            <p class="asset-platform">
              <span class="asset-platform-name">{{ asset.platform || "—" }}</span>
              <a
                v-if="platformEntry(asset.platform)"
                class="platform-jump"
                :href="platformEntry(asset.platform)!.officialUrl"
                target="_blank"
                rel="noopener noreferrer"
                :title="pj.title"
                :aria-label="platformText(pj.aria, platformEntry(asset.platform)!.label)"
              >
                <AppIcon name="external" :size="11" />
                {{ pj.jump }}
              </a>
            </p>
          </div>
          <div class="asset-card-foot">
            <div class="asset-value">
              <strong>{{ formatAssetValue(asset.value, locale) || "—" }}</strong>
              <small v-if="asset.valueStatus && asset.valueStatus !== 'market' && asset.value">
                {{ assetValueStatusLabel(asset.valueStatus, locale) }}
              </small>
            </div>
            <span class="asset-date">{{ formatDate(asset.updatedAt, locale) }}</span>
            <AppIcon name="arrow-right" :size="16" />
          </div>
        </article>
      </div>

      <div v-if="nextCursor" class="load-more">
        <AppButton variant="secondary" size="sm" :disabled="loadingMore" @click="loadMore">
          {{ loadingMore ? t("common.loading") : t("common.loadMore") }}
        </AppButton>
      </div>

      <EmptyState v-if="!items.length" :title="emptyTitle" :note="t('empty.note')" icon="assets">
        <template #action>
          <AppButton variant="secondary" size="sm" @click="handleEmptyAction">{{ emptyActionLabel }}</AppButton>
        </template>
      </EmptyState>
    </template>
  </div>
</template>

<style scoped>
.assets-page {
  max-width: var(--content-max);
  margin: 0 auto;
}

.save-note {
  margin-bottom: 16px;
  padding: 11px 15px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface-soft);
  color: var(--ink-soft);
  font-size: 14px;
}

.add-menu-wrap {
  position: relative;
}

@media (max-width: 700px) {
  /* The actions row stacks at the left on phones; anchor the dropdown to the
     button's left edge so it cannot slide off the left of the viewport. */
  .add-menu {
    left: 0;
    right: auto;
  }
}

.add-menu {
  position: absolute;
  top: calc(100% + 8px);
  right: 0;
  z-index: 12;
  min-width: 200px;
  padding: 6px;
  border: 1px solid var(--line-strong);
  border-radius: var(--radius-sm);
  background: var(--bg-elevated);
  box-shadow: var(--shadow-float);
}

.add-menu button {
  display: block;
  width: 100%;
  padding: 10px 12px;
  border-radius: calc(var(--radius-sm) - 2px);
  color: var(--ink-soft);
  font-size: 14px;
  text-align: left;
}

.add-menu button:hover {
  background: var(--surface-soft);
  color: var(--accent-strong);
}

.asset-overview {
  display: grid;
  grid-template-columns: minmax(230px, 0.72fr) minmax(0, 1.4fr);
  gap: clamp(20px, 3vw, 40px);
  align-items: center;
  margin-bottom: 22px;
  padding: clamp(20px, 2.4vw, 28px);
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background:
    radial-gradient(circle at 0% 0%, color-mix(in srgb, var(--accent) 10%, transparent), transparent 55%),
    var(--surface);
  box-shadow: var(--shadow-sm);
}

.overview-copy {
  display: grid;
  gap: 6px;
}

.overview-mark {
  display: grid;
  width: 42px;
  height: 42px;
  margin-bottom: 6px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-strong);
  place-items: center;
}

.overview-copy h2 {
  font-family: var(--font-display);
  font-size: clamp(24px, 2.4vw, 30px);
  font-weight: 500;
  line-height: 1.2;
}

.overview-copy p {
  margin: 0;
  color: var(--muted-strong);
  font-size: 14px;
  line-height: 1.6;
}

.overview-total {
  display: flex;
  align-items: baseline;
  gap: 8px;
  margin-top: 10px;
}

.overview-total strong {
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 38px;
  font-weight: 500;
  line-height: 1;
}

.overview-total span {
  color: var(--muted);
  font-size: 14px;
}

.overview-chart {
  min-width: 0;
}

.asset-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  margin-bottom: 18px;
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
  width: 100%;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--ink);
  font-size: 14.5px;
}

.search-field input::placeholder {
  color: var(--muted);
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
  outline: 0;
  background: transparent;
  color: var(--ink);
  font-size: 14px;
}

.asset-count {
  margin-left: auto;
  color: var(--muted);
  font-size: 13.5px;
}

.asset-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}

.asset-card {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 14px;
  min-width: 0;
  padding: 20px 22px 18px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  transition:
    border-color var(--fast) var(--ease),
    box-shadow var(--fast) var(--ease),
    transform var(--fast) var(--ease);
}

.asset-card:hover {
  border-color: color-mix(in srgb, var(--accent) 45%, var(--line));
  box-shadow: var(--shadow-md);
  transform: translateY(-1px);
}

.asset-card-top {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.asset-glyph {
  display: grid;
  width: 46px;
  height: 46px;
  border-radius: 13px;
  background: var(--accent-soft);
  color: var(--accent-strong);
  place-items: center;
}

.asset-glyph.tone-clay {
  background: var(--clay-soft);
  color: var(--clay);
}

.asset-glyph.tone-info {
  background: var(--info-soft);
  color: var(--info);
}

.asset-glyph.tone-amber {
  background: var(--amber-soft);
  color: var(--amber);
}

.asset-card-main {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 4px;
  min-width: 0;
  max-width: 100%;
}

.asset-kind {
  color: var(--muted);
  font-size: 13px;
}

.asset-card-main h3 {
  overflow: hidden;
  font-family: var(--font-display);
  font-size: 23px;
  font-weight: 500;
  line-height: 1.25;
  text-overflow: ellipsis;
  white-space: nowrap;
  overflow-wrap: anywhere;
}

.asset-card-link {
  display: block;
  width: 100%;
  min-width: 0;
  max-width: 100%;
  overflow: hidden;
  color: inherit;
}

.asset-card-link::after {
  position: absolute;
  inset: 0;
  z-index: 1;
  border-radius: inherit;
  content: "";
}

.asset-card-link:focus-visible {
  outline: none;
}

.asset-card-link:focus-visible::after {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.asset-platform {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 8px;
  min-height: 28px;
  margin: 0;
  color: var(--muted-strong);
  font-size: 14px;
}

.asset-platform-name {
  min-width: 0;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.platform-jump {
  position: relative;
  z-index: 2;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  flex: 0 0 auto;
  min-height: 28px;
  padding: 2px 8px;
  border: 1px solid color-mix(in srgb, var(--accent) 32%, var(--line));
  border-radius: 999px;
  background: color-mix(in srgb, var(--accent) 6%, var(--surface));
  color: var(--accent-strong);
  font-size: 11.5px;
  font-weight: 600;
  line-height: 1.2;
  text-decoration: none;
  white-space: nowrap;
}

.platform-jump:hover {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.asset-card-foot {
  display: flex;
  align-items: flex-end;
  gap: 12px;
  margin-top: auto;
  padding-top: 14px;
  border-top: 1px solid var(--line);
  color: var(--muted);
}

.asset-value {
  display: grid;
  gap: 2px;
  min-width: 0;
  margin-right: auto;
}

.asset-value strong {
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 21px;
  font-weight: 500;
  line-height: 1.2;
}

.asset-value small,
.asset-date {
  color: var(--muted);
  font-size: 12.5px;
}

.asset-date {
  white-space: nowrap;
}

.assets-loading {
  display: grid;
  gap: 16px;
}

.overview-skeleton {
  display: grid;
  grid-template-columns: 0.72fr 1.4fr;
  gap: 32px;
  padding: 26px;
  border: 1px solid var(--line);
  border-radius: var(--radius-lg);
  background: var(--surface);
}

.overview-skeleton-copy,
.overview-skeleton-bars {
  display: grid;
  gap: 12px;
  align-content: start;
}

.toolbar-skeleton {
  display: flex;
  gap: 12px;
}

.card-skeleton-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}

.card-skeleton {
  display: grid;
  gap: 10px;
  padding: 20px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
}

.load-more {
  display: flex;
  justify-content: center;
  padding: 18px 0 4px;
}

@media (max-width: 900px) {
  .asset-overview,
  .overview-skeleton {
    grid-template-columns: 1fr;
    gap: 18px;
  }

  .asset-grid,
  .card-skeleton-grid {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 640px) {
  .asset-toolbar {
    align-items: stretch;
  }

  .search-field {
    max-width: none;
    flex-basis: 100%;
  }

  .select-field {
    flex: 1;
    min-width: 0;
    padding: 0 12px;
  }

  .select-field select {
    max-width: 132px;
  }

  .asset-count {
    width: 100%;
    margin-left: 0;
    text-align: right;
  }

  .asset-card {
    padding: 16px 16px 14px;
  }

  .asset-card-main h3 {
    font-size: 21px;
    white-space: normal;
  }
}
</style>