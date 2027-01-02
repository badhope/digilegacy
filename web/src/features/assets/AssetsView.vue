<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch, nextTick } from "vue";
import { RouterLink, useRoute, useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import BarList from "@/shared/ui/BarList.vue";
import EmptyState from "@/shared/ui/EmptyState.vue";
import ErrorState from "@/shared/ui/ErrorState.vue";
import AssetTabs from "./AssetTabs.vue";
import AssetEditor from "./AssetEditor.vue";
import { ASSET_KIND_GROUPS, assetGroupLabel, assetKindLabel, assetValueStatusLabel, formatAssetValue, type AssetDraft } from "./model";
import SkeletonBlock from "@/shared/ui/SkeletonBlock.vue";
import { useI18n } from "@/platform/i18n";
import { formatDate } from "@/shared/format";
import { useResource } from "@/platform/useResource";
import { loadOverview } from "@/features/overview/api";
import type { Asset, AssetKind } from "@/platform/types";
import { loadAssets } from "./api";
import { platformClient } from "@/platform/client";
import { readAssetDraft, clearAssetDraft } from "./draftStorage";
import { platformEntry, platformJump, platformText } from "./platformLinks";

const route = useRoute();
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

function numericValue(raw: string): number {
  const parsed = Number(String(raw ?? "").replace(/[,\s¥￥]/g, ""));
  return Number.isFinite(parsed) && parsed > 0 ? parsed : 0;
}

const unknownValueCount = computed(
  () => items.value.filter((asset) => asset.valueStatus === "unknown" || numericValue(asset.value) === 0).length,
);

const estimatedTotal = computed(() => {
  const sum = items.value.reduce((acc, asset) => {
    if (asset.valueStatus === "unknown") return acc;
    return acc + numericValue(asset.value);
  }, 0);
  return sum > 0 ? formatAssetValue(String(sum), locale.value) : "—";
});

const missingBeneficiary = computed(() => items.value.filter((asset) => !asset.beneficiary.trim()));
const assignedCount = computed(() => items.value.length - missingBeneficiary.value.length);
const filledLocationCount = computed(() => items.value.filter((asset) => asset.credentialLocation.trim()).length);

const topPlaces = computed(() => {
  const counts = new Map<string, number>();
  for (const asset of items.value) {
    const place = asset.credentialLocation.trim();
    if (place) counts.set(place, (counts.get(place) ?? 0) + 1);
  }
  return Array.from(counts, ([place, count]) => ({ place, count }))
    .sort((a, b) => b.count - a.count || a.place.localeCompare(b.place))
    .slice(0, 3);
});

const unplacedCount = computed(() => items.value.filter((asset) => !asset.credentialLocation.trim()).length);
const reviewTarget = computed(() => {
  const first = missingBeneficiary.value[0];
  return first ? `/assets/${first.id}` : "/assets";
});

function kindGlyph(assetKind: AssetKind): string {
  const glyphs: Partial<Record<AssetKind, string>> = {
    account: "账",
    file: "件",
    device: "机",
    domain: "域",
    subscription: "订",
    physical: "物",
    financial: "款",
    real_estate: "房",
    vehicle: "车",
    intellectual_property: "知",
    business: "企",
    virtual_item: "虚",
    membership: "会",
    identity: "证",
    other: "他",
  };
  return glyphs[assetKind] ?? "项";
}

function ownerInitial(name: string): string {
  return name.trim().slice(0, 1) || "?";
}

function assetSubtitle(asset: Asset): string {
  const kind = assetKindLabel(asset.kind, locale.value);
  const note = asset.note.trim();
  return note ? `${kind} · ${note}` : kind;
}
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
  void nextTick(() => {
    document.querySelector(".asset-editor")?.scrollIntoView({ behavior: "smooth", block: "start" });
  });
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
  if (route.query.new === "1" || readAssetDraft()) createOpen.value = true;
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
    <header class="assets-head">
      <div class="assets-head-copy">
        <span class="eyebrow"><i class="eyebrow-dot" aria-hidden="true" />{{ t("assets.eyebrow") }}</span>
        <h1>{{ t("assets.title") }}</h1>
        <p>{{ t("assets.description") }}</p>
      </div>
      <div class="assets-head-right">
        <div class="sum">{{ estimatedTotal }}</div>
        <div class="cap">
          {{ t("assets.sum.estimated") }}
          <template v-if="unknownValueCount > 0"> · {{ t("assets.sum.unknown", { count: unknownValueCount }) }}</template>
        </div>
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
      </div>
    </header>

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
        <SkeletonBlock width="120px" height="20px" />
        <SkeletonBlock width="100%" height="44px" />
      </div>
      <div class="toolbar-skeleton">
        <SkeletonBlock width="320px" height="42px" />
        <SkeletonBlock width="150px" height="42px" />
      </div>
      <div class="card-skeleton">
        <SkeletonBlock v-for="index in 4" :key="index" width="100%" height="64px" />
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
          <h2 id="asset-overview-title">{{ t("assets.overview.title") }}</h2>
          <p>{{ t("assets.overview.note") }}</p>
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
        <div class="overview-total">
          <strong>{{ activeTotal }}</strong>
          <span>{{ t("assets.overview.total") }}</span>
        </div>
      </section>

      <div class="asset-toolbar">
        <label class="search-field">
          <AppIcon name="search" :size="16" />
          <input v-model="query" type="search" :aria-label="t('assets.search')" :placeholder="t('assets.search')" />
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
        <span class="asset-count">{{ t("assets.toolbar.note", { count: items.length }) }}</span>
      </div>

      <div v-if="items.length" class="assets-body">
        <section class="asset-panel" :aria-label="t('assets.eyebrow')">
          <div class="asset-row asset-head-row" aria-hidden="true">
            <span>{{ t("assets.table.asset") }}</span>
            <span>{{ t("assets.table.platform") }}</span>
            <span>{{ t("assets.table.owner") }}</span>
            <span>{{ t("assets.table.place") }}</span>
            <span>{{ t("assets.table.value") }}</span>
            <span>{{ t("assets.table.next") }}</span>
          </div>

          <article
            v-for="asset in items"
            :key="asset.id"
            class="asset-row asset-item-row"
            :class="{ warn: !asset.beneficiary.trim() }"
          >
            <div class="asset-id">
              <span class="asset-glyph" aria-hidden="true">{{ kindGlyph(asset.kind) }}</span>
              <div class="asset-id-copy">
                <div class="asset-name">
                  <RouterLink :to="`/assets/${asset.id}`" class="asset-name-link">{{ asset.name }}</RouterLink>
                  <span v-if="!asset.beneficiary.trim()" class="flag">{{ t("assets.table.unassigned") }}</span>
                </div>
                <div class="asset-sub">{{ assetSubtitle(asset) }} · {{ formatDate(asset.updatedAt, locale) }}</div>
              </div>
            </div>

            <div class="platform-cell">
              <span class="platform-name">{{ asset.platform || "—" }}</span>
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
              </a>
            </div>

            <div class="owner-cell">
              <span v-if="asset.beneficiary.trim()" class="owner">
                <i aria-hidden="true">{{ ownerInitial(asset.beneficiary) }}</i>{{ asset.beneficiary }}
              </span>
              <span v-else class="owner none">
                <i aria-hidden="true">?</i>{{ t("assets.table.unassigned") }}
              </span>
            </div>

            <div class="place" :class="{ 'is-empty': !asset.credentialLocation.trim() }">
              {{ asset.credentialLocation.trim() || t("assets.table.unplaced") }}
            </div>

            <div class="value-cell">
              <template v-if="asset.valueStatus !== 'unknown' && numericValue(asset.value) > 0">
                <strong class="amount">{{ formatAssetValue(asset.value, locale) }}</strong>
                <small v-if="asset.valueStatus && asset.valueStatus !== 'market'">
                  {{ t("assets.row.estimatedNote", { status: assetValueStatusLabel(asset.valueStatus, locale) }) }}
                </small>
              </template>
              <span v-else class="amount unknown">{{ t("assets.table.unknownValue") }}</span>
            </div>

            <div class="next-cell">
              <RouterLink :to="`/assets/${asset.id}`" class="row-link" :class="{ hot: !asset.beneficiary.trim() }">
                {{ asset.beneficiary.trim() ? t("assets.table.view") : t("assets.table.assign") }}
              </RouterLink>
            </div>
          </article>
        </section>

        <aside class="assets-aside">
          <section class="side-card" aria-labelledby="readiness-title">
            <div class="sh">
              <h2 id="readiness-title">{{ t("assets.aside.readiness") }}</h2>
              <span>READINESS</span>
            </div>
            <div class="ratio">
              <strong>{{ assignedCount }}</strong>
              <span>/ {{ items.length }}</span>
              <em>{{ t("assets.aside.assigned") }}</em>
            </div>
            <div class="seg" aria-hidden="true">
              <span
                v-for="asset in items"
                :key="asset.id"
                :class="{ on: asset.beneficiary.trim(), warn: !asset.beneficiary.trim() }"
              />
            </div>
            <div class="kv">
              <span>{{ t("assets.aside.missing") }}</span>
              <b>{{ missingBeneficiary.length ? t("assets.aside.missingCount", { count: missingBeneficiary.length }) : t("assets.aside.missingNone") }}</b>
            </div>
            <div v-if="missingBeneficiary.length" class="kv">
              <span>首项</span>
              <b class="kv-ellipsis">{{ missingBeneficiary[0].name }}</b>
            </div>
            <AppButton variant="primary" size="sm" class="side-btn solid" @click="router.push(reviewTarget)">
              {{ missingBeneficiary.length ? t("assets.aside.review") : t("assets.aside.allSet") }}
            </AppButton>
          </section>

          <section class="side-card" aria-labelledby="places-title">
            <div class="sh">
              <h2 id="places-title">{{ t("assets.aside.where") }}</h2>
              <span>WHERE</span>
            </div>
            <div v-if="topPlaces.length" class="place-list">
              <div v-for="place in topPlaces" :key="place.place" class="place-item">
                <span class="pn"><i aria-hidden="true" />{{ place.place }}</span>
                <span class="pc">{{ place.count }}</span>
              </div>
              <div v-if="unplacedCount > 0" class="place-item">
                <span class="pn"><i class="off" aria-hidden="true" />{{ t("assets.table.unplaced") }}</span>
                <span class="pc">{{ unplacedCount }}</span>
              </div>
            </div>
            <p v-else class="side-empty">{{ t("assets.aside.whereEmpty") }}</p>
            <p class="side-foot">{{ t("assets.aside.whereMore", { filled: filledLocationCount, total: items.length }) }}</p>
            <AppButton variant="secondary" size="sm" class="side-btn" @click="router.push('/deliverables#handoff')">
              {{ t("assets.aside.offline") }}
            </AppButton>
          </section>
        </aside>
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

.assets-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 36px;
  padding-bottom: 22px;
}

.assets-head-copy {
  min-width: 0;
}

.eyebrow-dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--sage);
}

.assets-head h1 {
  margin: 13px 0 0;
  font-size: clamp(34px, 4.2vw, 46px);
  font-weight: 800;
  line-height: 1.24;
  letter-spacing: -0.04em;
}

.assets-head p {
  max-width: 600px;
  margin: 14px 0 0;
  color: var(--muted);
  font-size: 14px;
  line-height: 1.85;
}

.assets-head-right {
  flex: none;
  padding-bottom: 2px;
  text-align: right;
}

.assets-head-right .sum {
  color: var(--ink);
  font-size: clamp(30px, 3vw, 40px);
  font-weight: 800;
  line-height: 1;
  letter-spacing: -0.045em;
}

.assets-head-right .cap {
  margin-top: 7px;
  color: var(--muted);
  font-size: 11px;
}

.add-menu-wrap {
  position: relative;
  display: inline-block;
  margin-top: 14px;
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
  background: var(--surface);
  box-shadow: var(--shadow-float);
}

.add-menu button {
  display: block;
  width: 100%;
  padding: 10px 12px;
  border-radius: 8px;
  color: var(--ink-soft);
  font-size: 13px;
  text-align: left;
}

.add-menu button:hover {
  background: var(--surface-soft);
  color: var(--accent-strong);
}

.save-note {
  margin-bottom: 14px;
  padding: 10px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: var(--ink-soft);
  font-size: 12.5px;
}

/* ---------- asset composition ---------- */

.asset-overview {
  display: grid;
  grid-template-columns: minmax(180px, 0.85fr) minmax(0, 1.7fr) auto;
  gap: 24px;
  align-items: center;
  margin-bottom: 16px;
  padding: 15px 20px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.overview-copy h2 {
  margin: 0;
  font-size: 13.5px;
  font-weight: 700;
  line-height: 1.4;
}

.overview-copy p {
  margin: 3px 0 0;
  color: var(--muted);
  font-size: 11px;
  line-height: 1.55;
}

.overview-chart {
  min-width: 0;
}

.overview-chart :deep(.bar-list) {
  gap: 2px;
}

.overview-chart :deep(.bar-row) {
  min-height: 31px;
  padding: 2px 4px;
  gap: 10px;
  grid-template-columns: minmax(76px, 6.5em) minmax(0, 1fr) 30px;
}

.overview-chart :deep(.bar-label) {
  font-size: 12px;
}

.overview-chart :deep(.bar-track) {
  height: 8px;
}

.overview-chart :deep(.bar-count) {
  font-size: 11.5px;
}

.assets-aside {
  position: sticky;
  top: calc(var(--topbar-h) + 16px);
}

.overview-total {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 2px;
  white-space: nowrap;
}

.overview-total strong {
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 36px;
  font-weight: 800;
  line-height: 1;
  letter-spacing: -0.045em;
}

.overview-total span {
  color: var(--muted);
  font-size: 10.5px;
}

/* ---------- toolbar ---------- */

.asset-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-bottom: 12px;
}

.search-field {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 8px;
  max-width: 360px;
  min-height: 40px;
  padding: 0 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: var(--muted);
}

.search-field:focus-within {
  border-color: var(--accent);
}

.search-field input {
  width: 100%;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--ink);
  font-size: 12.5px;
}

.search-field input::placeholder {
  color: var(--muted);
}

.select-field {
  display: flex;
  align-items: center;
  gap: 6px;
  min-height: 40px;
  padding: 0 11px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: var(--muted);
  font-size: 11.5px;
  white-space: nowrap;
}

.select-field select {
  max-width: 150px;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--ink);
  font-size: 12px;
}

.asset-count {
  margin-left: auto;
  color: var(--muted);
  font-size: 10.5px;
}

/* ---------- table ---------- */

.assets-body {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 282px;
  gap: 20px;
  align-items: start;
}

.asset-panel {
  min-width: 0;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.asset-row {
  display: grid;
  grid-template-columns: minmax(0, 1.65fr) 0.72fr 0.8fr 1.05fr 0.72fr 0.62fr;
  align-items: center;
  gap: 12px;
  padding: 0 18px;
  border-bottom: 1px solid var(--line);
}

.asset-head-row {
  min-height: 38px;
  background: var(--surface-soft);
  color: var(--muted);
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.04em;
}

.asset-item-row {
  min-height: 68px;
  padding-top: 10px;
  padding-bottom: 10px;
}

.asset-item-row:last-child {
  border-bottom: 0;
}

.asset-item-row.warn {
  background: linear-gradient(90deg, var(--amber-soft), var(--surface) 68%);
  box-shadow: inset 3px 0 0 color-mix(in srgb, var(--amber) 62%, transparent);
}

.asset-id {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.asset-glyph {
  display: grid;
  flex: 0 0 32px;
  width: 32px;
  height: 32px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface-soft);
  color: var(--ink-soft);
  font-size: 11.5px;
  font-weight: 600;
  place-items: center;
}

.asset-id-copy {
  min-width: 0;
}

.asset-name {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  font-size: 13.5px;
  font-weight: 700;
  line-height: 1.35;
  letter-spacing: -0.015em;
}

.asset-name-link {
  overflow: hidden;
  color: var(--ink);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.asset-name-link:hover {
  color: var(--accent-strong);
  text-decoration: underline;
}

.flag {
  flex-shrink: 0;
  padding: 2px 5px;
  border-radius: 4px;
  background: var(--amber-soft);
  color: var(--amber);
  font-size: 9px;
  font-weight: 600;
  line-height: 1.4;
}

.asset-sub {
  margin-top: 2px;
  overflow: hidden;
  color: var(--muted);
  font-size: 10.5px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.platform-cell {
  display: flex;
  align-items: center;
  gap: 3px;
  min-width: 0;
}

.platform-name {
  overflow: hidden;
  color: var(--ink-soft);
  font-size: 11.5px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.platform-jump {
  display: inline-grid;
  flex: 0 0 28px;
  width: 28px;
  height: 28px;
  border-radius: 7px;
  color: var(--muted);
  place-items: center;
}

.platform-jump:hover {
  background: var(--accent-soft);
  color: var(--accent-strong);
}

.owner {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--ink-soft);
  font-size: 11px;
  white-space: nowrap;
}

.owner i {
  display: grid;
  flex: 0 0 20px;
  width: 20px;
  height: 20px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-size: 8px;
  font-style: normal;
  font-weight: 700;
  place-items: center;
}

.owner.none {
  color: var(--amber);
  font-weight: 600;
}

.owner.none i {
  background: var(--amber-soft);
  color: var(--amber);
}

.place {
  color: var(--muted);
  font-size: 10.5px;
  line-height: 1.45;
}

.place.is-empty {
  color: var(--amber);
}

.value-cell {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.amount {
  color: var(--ink);
  font-size: 13.5px;
  font-weight: 700;
  letter-spacing: -0.02em;
  white-space: nowrap;
}

.amount.unknown {
  color: var(--muted);
  font-size: 10.5px;
  font-weight: 500;
}

.value-cell small {
  color: var(--muted);
  font-size: 9px;
  line-height: 1.35;
}

.next-cell {
  justify-self: start;
}

.row-link {
  padding: 0 0 2px;
  border-bottom: 1px solid transparent;
  color: var(--muted);
  font-size: 10.5px;
  white-space: nowrap;
}

.row-link:hover {
  color: var(--accent-strong);
}

.row-link.hot {
  border-bottom-color: color-mix(in srgb, var(--accent) 42%, transparent);
  color: var(--accent-strong);
  font-weight: 600;
}

/* ---------- aside ---------- */

.assets-aside {
  display: flex;
  flex-direction: column;
  gap: 14px;
  min-width: 0;
}

.side-card {
  padding: 17px 18px 15px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}

.sh {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 7px;
}

.sh h2 {
  margin: 0;
  font-size: 13.5px;
  font-weight: 700;
  line-height: 1.4;
}

.sh span {
  color: var(--muted);
  font-size: 9px;
  letter-spacing: 0.07em;
}

.ratio {
  display: flex;
  align-items: baseline;
  gap: 4px;
  margin-top: 2px;
}

.ratio strong {
  color: var(--ink);
  font-family: var(--font-display);
  font-size: 38px;
  font-weight: 800;
  line-height: 1;
  letter-spacing: -0.045em;
}

.ratio span {
  color: var(--muted);
  font-size: 14px;
}

.ratio em {
  margin-left: auto;
  color: var(--muted);
  font-size: 10px;
  font-style: normal;
}

.seg {
  display: flex;
  gap: 4px;
  margin: 11px 0 10px;
}

.seg span {
  flex: 1;
  height: 5px;
  border-radius: 99px;
  background: var(--surface-strong);
}

.seg span.on {
  background: var(--accent);
}

.seg span.warn {
  background: color-mix(in srgb, var(--amber) 62%, var(--surface));
}

.kv {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 0;
  border-top: 1px solid var(--line);
  color: var(--muted);
  font-size: 10.5px;
}

.kv b {
  color: var(--ink-soft);
  font-weight: 600;
  text-align: right;
}

.kv-ellipsis {
  max-width: 138px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.side-btn {
  width: 100%;
  margin-top: 10px;
}

.side-btn.solid {
  margin-top: 12px;
}

.side-btn :deep(.app-button),
.side-btn.app-button {
  width: 100%;
}

.place-list {
  display: flex;
  flex-direction: column;
  margin-top: 2px;
}

.place-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 8px 0;
  border-top: 1px solid var(--line);
  font-size: 11px;
}

.place-item:first-child {
  border-top: 0;
}

.place-item .pn {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-width: 0;
  color: var(--ink-soft);
  line-height: 1.45;
}

.place-item .pn i {
  flex: 0 0 5px;
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--accent);
}

.place-item .pn i.off {
  background: var(--amber);
}

.place-item .pc {
  flex-shrink: 0;
  color: var(--muted);
  font-size: 10.5px;
}

.side-empty {
  margin: 8px 0 0;
  color: var(--muted);
  font-size: 11.5px;
  line-height: 1.6;
}

.side-foot {
  margin: 8px 0 0;
  padding-top: 8px;
  border-top: 1px solid var(--line);
  color: var(--muted);
  font-size: 10.5px;
}

/* ---------- loading / loading more ---------- */

.assets-loading {
  display: grid;
  gap: 12px;
}

.overview-skeleton {
  display: grid;
  gap: 10px;
  padding: 16px 20px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
}

.toolbar-skeleton {
  display: flex;
  gap: 10px;
}

.card-skeleton {
  display: grid;
  gap: 10px;
  padding: 18px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: var(--surface);
}

.load-more {
  display: flex;
  justify-content: center;
  padding: 18px 0 4px;
}

@media (max-width: 1120px) {
  .assets-body {
    grid-template-columns: 1fr;
  }

  .assets-aside {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: start;
  }
}

@media (max-width: 980px) {
  .cost-overview,
  .asset-overview {
    grid-template-columns: 1fr;
    gap: 10px;
  }

  .overview-total {
    flex-direction: row;
    align-items: baseline;
    gap: 8px;
  }
}

@media (max-width: 860px) {
  .asset-head-row {
    display: none;
  }

  .asset-panel {
    display: flex;
    flex-direction: column;
    gap: 10px;
    overflow: visible;
    border: 0;
    background: transparent;
    box-shadow: none;
  }

  .asset-item-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 6px 12px;
    align-items: start;
    padding: 14px 15px;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--surface);
    box-shadow: var(--shadow-sm);
  }

  .asset-item-row.warn {
    box-shadow:
      inset 3px 0 0 color-mix(in srgb, var(--amber) 62%, transparent),
      var(--shadow-sm);
  }

  .asset-id {
    grid-column: 1 / -1;
    grid-row: 1;
  }

  .platform-cell {
    grid-column: 1;
    grid-row: 2;
  }

  .value-cell {
    grid-column: 2;
    grid-row: 2;
    align-items: flex-end;
    justify-self: end;
    text-align: right;
  }

  .owner-cell {
    grid-column: 1;
    grid-row: 3;
  }

  .place {
    grid-column: 1;
    grid-row: 4;
  }

  .next-cell {
    grid-column: 2;
    grid-row: 3 / span 2;
    align-self: center;
    justify-self: end;
  }
}

@media (max-width: 760px) {
  /* Phones: show the list (or empty state) before the kind chart so the
     first viewport is about the user's own items, not aggregate stats. */
  .assets-page {
    display: flex;
    flex-direction: column;
  }

  .assets-page > * { order: 3; }

  .assets-head {
    order: 1;
    align-items: flex-start;
    flex-direction: column;
    gap: 18px;
    padding-bottom: 18px;
  }

  .asset-tabs { order: 2; }

  .asset-toolbar { order: 4; }

  .assets-body,
  .load-more,
  .empty-state,
  .error-state { order: 5; }

  .asset-overview { order: 6; }

  .assets-head h1 {
    font-size: clamp(29px, 8vw, 36px);
  }

  .assets-head p {
    font-size: 13px;
    line-height: 1.75;
  }

  .assets-head-right {
    width: 100%;
    text-align: left;
  }

  .assets-head-right .sum {
    font-size: 34px;
  }

  .add-menu-wrap {
    margin-top: 12px;
  }

  .add-menu {
    right: auto;
    left: 0;
  }

  .asset-toolbar {
    align-items: stretch;
  }

  .search-field {
    flex-basis: 100%;
    max-width: none;
  }

  .select-field {
    flex: 1;
    min-width: 0;
    padding: 0 9px;
  }

  .select-field select {
    max-width: 128px;
    min-width: 0;
  }

  .asset-count {
    width: 100%;
    margin-left: 0;
    text-align: right;
  }

  .assets-aside {
    position: static;
    grid-template-columns: 1fr;
  }
}

@media (max-width: 420px) {
  .asset-overview {
    padding: 14px 15px;
  }

  .asset-item-row {
    padding: 13px 13px;
  }
}
</style>
