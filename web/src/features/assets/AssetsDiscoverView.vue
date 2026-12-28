<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import ErrorState from "@/shared/ui/ErrorState.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import SkeletonBlock from "@/shared/ui/SkeletonBlock.vue";
import AssetTabs from "./AssetTabs.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import { useResource } from "@/platform/useResource";
import { platformClient } from "@/platform/client";
import { platformEntry, platformJump, platformText } from "./platformLinks";
import type { BulkCreateResult, DiscoveryCategory, DiscoverySuggestion } from "@/platform/types";

const router = useRouter();
const { t, locale, isEnglish } = useI18n();
const pj = computed(() => platformJump(locale.value));
const activeCategory = ref("");
const query = ref("");
const selected = ref<DiscoverySuggestion[]>([]);
const submitting = ref(false);
const submitError = ref("");
const result = ref<BulkCreateResult | null>(null);
const pageSize = typeof window !== "undefined" && typeof window.matchMedia === "function" && window.matchMedia("(max-width: 720px)").matches ? 8 : 12;
const visibleCount = ref(pageSize);

const loadDiscovery = () =>
  platformClient.discoverAssets({
    ...(activeCategory.value ? { category: activeCategory.value } : {}),
    ...(query.value.trim() ? { q: query.value.trim() } : {}),
  });
const { data, loading, error, reload } = useResource(loadDiscovery);
let timer: ReturnType<typeof setTimeout> | undefined;
watch(activeCategory, () => {
  visibleCount.value = pageSize;
  reload();
});
watch(query, () => {
  visibleCount.value = pageSize;
  submitError.value = "";
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => reload(), 250);
});
const categories = computed<DiscoveryCategory[]>(() => data.value?.categories ?? []);
const suggestions = computed<DiscoverySuggestion[]>(() => data.value?.suggestions ?? []);
const orderedSuggestions = computed(() =>
  [...suggestions.value].sort((left, right) => Number(left.exists) - Number(right.exists)),
);
const visibleSuggestions = computed(() => orderedSuggestions.value.slice(0, visibleCount.value));
const remainingSuggestions = computed(() => Math.max(0, orderedSuggestions.value.length - visibleCount.value));
const catalogTotal = computed(() => data.value?.total ?? 36);
const selectedCount = computed(() => selected.value.length);

function categoryLabel(category: DiscoveryCategory): string {
  return isEnglish.value ? category.labelEn || category.label : category.label;
}
function suggestionReason(suggestion: DiscoverySuggestion): string {
  return isEnglish.value ? suggestion.reasonEn || suggestion.reason : suggestion.reason;
}
function categoryOf(id: string): string {
  const category = categories.value.find((item) => item.id === id);
  return category ? categoryLabel(category) : id;
}
function isSelected(id: string): boolean {
  return selected.value.some((item) => item.id === id);
}
function chooseCategory(id: string) {
  activeCategory.value = id;
  query.value = "";
  submitError.value = "";
}
function toggleSuggestion(suggestion: DiscoverySuggestion) {
  if (suggestion.exists) return;
  submitError.value = "";
  if (isSelected(suggestion.id)) {
    selected.value = selected.value.filter((item) => item.id !== suggestion.id);
  } else {
    selected.value = [...selected.value, suggestion];
  }
}
function toggleCurrent() {
  submitError.value = "";
  const available = suggestions.value.filter((item) => !item.exists);
  const allSelected = available.length > 0 && available.every((item) => isSelected(item.id));
  if (allSelected) {
    const ids = new Set(available.map((item) => item.id));
    selected.value = selected.value.filter((item) => !ids.has(item.id));
  } else {
    const current = new Set(selected.value.map((item) => item.id));
    selected.value = [
      ...selected.value,
      ...available.filter((item) => !current.has(item.id)),
    ];
  }
}
function removeSelected(id: string) {
  submitError.value = "";
  selected.value = selected.value.filter((item) => item.id !== id);
}
function clearSelected() {
  submitError.value = "";
  selected.value = [];
}
function showMoreSuggestions() {
  visibleCount.value += pageSize;
}
function resetFilters() {
  activeCategory.value = "";
  query.value = "";
  visibleCount.value = pageSize;
  submitError.value = "";
  void reload();
}
async function submit() {
  submitError.value = "";
  if (!selected.value.length) {
    submitError.value = t("assets.discover.selectRequired");
    return;
  }
  submitting.value = true;
  try {
    const envelope = await platformClient.bulkCreateAssets(
      selected.value.map((item) => ({
        name: item.name,
        kind: item.kind,
        platform: item.platform,
        note: suggestionReason(item),
      })),
    );
    if (!envelope.success || !envelope.data) {
      submitError.value =
        envelope.code === "AUTH_REQUIRED"
          ? t("assets.create.tokenRequired")
          : envelope.message || envelope.code;
      return;
    }
    result.value = envelope.data;
    selected.value = [];
    await reload();
  } finally {
    submitting.value = false;
  }
}
function discoverMore() {
  result.value = null;
  activeCategory.value = "";
  query.value = "";
  selected.value = [];
  submitError.value = "";
  visibleCount.value = pageSize;
  void reload();
}
function backToAssets() {
  router.push("/assets");
}
</script>

<template>
  <div class="discover-page">
    <PageHeader :eyebrow="t('assets.discover.eyebrow')" :title="t('assets.discover.title')" :description="t('assets.discover.description')" />

    <AssetTabs />

    <ErrorState v-if="error" :title="t('error.generic')" :message="error" :retry-label="t('common.retry')" @retry="reload" />

    <div v-else-if="result" class="panel result-panel">
      <span class="result-icon"><AppIcon name="check" :size="22" /></span>
      <h2>{{ t("assets.discover.created") }}</h2>
      <p>{{ t("assets.discover.createdHint", { created: result?.created ?? 0, skipped: result?.skipped ?? 0 }) }}</p>
      <div class="result-stats">
        <div><span class="mono">{{ result?.created ?? 0 }}</span><small>{{ t("assets.discover.createdLabel") }}</small></div>
        <div><span class="mono">{{ result?.skipped ?? 0 }}</span><small>{{ t("assets.discover.skippedLabel") }}</small></div>
      </div>
      <div class="panel-actions">
        <AppButton variant="secondary" size="sm" @click="discoverMore">{{ t("assets.discover.addMore") }}</AppButton>
        <AppButton variant="primary" size="sm" @click="backToAssets">{{ t("assets.discover.viewAssets") }}</AppButton>
      </div>
    </div>

    <template v-else>
      <div class="category-strip" role="group" :aria-label="t('assets.discover.step.category')">
        <button
          type="button"
          class="category-chip"
          :class="{ active: activeCategory === '' }"
          @click="chooseCategory('')"
        >
          <span>{{ t("assets.discover.allCategories") }}</span>
          <small class="mono">{{ catalogTotal }}</small>
        </button>
        <button
          v-for="category in categories"
          :key="category.id"
          type="button"
          class="category-chip"
          :class="{ active: activeCategory === category.id }"
          @click="chooseCategory(category.id)"
        >
          <span>{{ categoryLabel(category) }}</span>
          <small class="mono">{{ category.count }}</small>
        </button>
      </div>

      <div class="panel">
        <div class="panel-head">
          <div>
            <h2>{{ activeCategory ? categoryOf(activeCategory) : t("assets.discover.allCategories") }}</h2>
            <p>{{ t("assets.discover.selectHint") }}</p>
          </div>
          <div class="panel-head-side">
            <StatusPill tone="ready" :label="t('assets.discover.selected', { count: selectedCount })" />
          </div>
        </div>

        <div class="discover-toolbar">
          <label class="search-field">
            <AppIcon name="search" :size="16" />
            <input v-model="query" type="search" :placeholder="t('assets.discover.search')" />
          </label>
          <AppButton variant="secondary" size="sm" :disabled="loading || !suggestions.length" @click="toggleCurrent">
            {{ t("assets.discover.toggleAll") }}
          </AppButton>
        </div>

        <div v-if="selectedCount" class="picked-bar" role="region" :aria-label="t('assets.discover.selectedBarAria')">
          <div class="picked-bar-info">
            <StatusPill tone="ready" :label="t('assets.discover.selected', { count: selectedCount })" />
            <button type="button" class="link-button picked-clear" @click="clearSelected">{{ t("common.clear") }}</button>
            <span v-if="submitError" class="action-error" role="alert">{{ submitError }}</span>
          </div>
          <AppButton variant="primary" size="sm" :disabled="submitting || !selectedCount" @click="submit">
            {{ submitting ? t("assets.discover.creating") : t("assets.discover.create", { count: selectedCount }) }}
          </AppButton>
        </div>

        <div v-if="loading" class="suggestion-grid" aria-busy="true">
          <div v-for="index in 6" :key="index" class="suggestion-skeleton"><SkeletonBlock width="65%" height="16px" /><SkeletonBlock width="90%" height="12px" /></div>
        </div>
        <div v-else-if="suggestions.length" class="suggestion-grid">
          <div
            v-for="suggestion in visibleSuggestions"
            :key="suggestion.id"
            class="suggestion-card"
            :class="{ picked: isSelected(suggestion.id), exists: suggestion.exists }"
          >
            <button
              type="button"
              class="suggestion-pick"
              :disabled="suggestion.exists"
              @click="toggleSuggestion(suggestion)"
            >
              <span class="check-mark"><AppIcon v-if="isSelected(suggestion.id)" name="check" :size="14" /><AppIcon v-else-if="suggestion.exists" name="lock" :size="13" /></span>
              <strong>{{ suggestion.name }}</strong>
              <small class="suggestion-platform">{{ suggestion.platform }} · {{ t(`asset.kind.${suggestion.kind}`) }}</small>
              <span class="suggestion-reason">{{ suggestionReason(suggestion) }}</span>
              <span v-if="suggestion.exists" class="exists-label">{{ t("assets.discover.exists") }}</span>
            </button>
            <a
              v-if="platformEntry(suggestion.platform)"
              class="suggestion-jump"
              :href="platformEntry(suggestion.platform)!.officialUrl"
              target="_blank"
              rel="noopener noreferrer"
              :title="pj.title"
              :aria-label="platformText(pj.aria, platformEntry(suggestion.platform)!.label)"
            >
              <AppIcon name="external" :size="11" />
              {{ pj.jump }}
            </a>
          </div>
        </div>
        <div v-if="!loading && remainingSuggestions > 0" class="more-row">
          <AppButton variant="ghost" size="sm" @click="showMoreSuggestions">
            {{ t("assets.discover.showMore", { count: remainingSuggestions }) }}
          </AppButton>
        </div>
        <div v-if="!loading && !suggestions.length" class="empty-panel">
          <p>{{ t("assets.discover.empty") }}</p>
          <AppButton variant="secondary" size="sm" @click="resetFilters">{{ t("common.all") }}</AppButton>
        </div>

        <div v-if="selectedCount" class="selected-tray">
          <div class="selected-tray-head">
            <strong>{{ t("assets.discover.selected", { count: selectedCount }) }}</strong>
            <button type="button" class="link-button" @click="clearSelected">{{ t("common.clear") }}</button>
          </div>
          <div class="selected-chips">
            <button v-for="item in selected" :key="item.id" type="button" class="selected-chip" @click="removeSelected(item.id)">
              <span>{{ item.name }}</span>
              <span aria-hidden="true">×</span>
            </button>
          </div>
        </div>

      </div>
    </template>
  </div>
</template>

<style scoped>
.discover-page { max-width: var(--content-max); margin: 0 auto; }
.category-strip { display: flex; flex-wrap: wrap; gap: 9px; margin-bottom: 18px; }
.category-chip { display: inline-flex; align-items: center; gap: 8px; min-height: 38px; padding: 7px 14px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface); color: var(--muted-strong); font-size: 13.5px; }
.category-chip:hover { border-color: var(--accent); color: var(--ink); }
.category-chip.active { border-color: var(--accent); background: var(--accent-soft); color: var(--accent-strong); font-weight: 600; }
.category-chip small { color: var(--muted); font-size: 12px; }
.panel { border: 1px solid var(--line); border-radius: var(--radius-lg); background: var(--surface); box-shadow: var(--shadow-sm); padding: clamp(18px, 2.4vw, 26px); }
.panel-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; margin-bottom: 18px; }
.panel-head h2 { margin: 0 0 5px; font-family: var(--font-display); font-size: clamp(23px, 2.4vw, 28px); font-weight: 500; }
.panel-head p { margin: 0; color: var(--muted-strong); font-size: 14px; line-height: 1.55; }
.panel-head-side { display: flex; flex-direction: column; align-items: flex-end; gap: 4px; }
.picked-bar { position: sticky; top: calc(var(--topbar-h) + 8px); z-index: 12; display: flex; align-items: center; justify-content: space-between; gap: 10px; margin: 0 0 14px; padding: 8px 10px 8px 12px; border: 1px solid color-mix(in srgb, var(--accent) 28%, var(--line)); border-radius: 14px; background: color-mix(in srgb, var(--surface) 94%, transparent); box-shadow: var(--shadow-sm); backdrop-filter: blur(12px); }
.picked-bar-info { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; min-width: 0; }
.picked-bar .picked-clear { min-height: 36px; padding: 0 6px; font-size: 13px; }
.picked-bar .action-error { flex-basis: 100%; margin: 0; font-size: 12.5px; }
.more-row { display: flex; justify-content: center; margin-top: 14px; }

.discover-toolbar { display: flex; align-items: center; gap: 10px; margin-bottom: 16px; }
.search-field { display: flex; align-items: center; gap: 9px; flex: 1; max-width: 420px; min-height: 46px; padding: 0 14px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface-soft); color: var(--muted); }
.search-field input { width: 100%; height: 42px; border: 0; background: transparent; color: var(--ink); outline: none; font-size: 14.5px; }
.suggestion-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); gap: 12px; }
.suggestion-card { position: relative; display: flex; flex-direction: column; align-items: stretch; padding: 0; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--surface-soft); text-align: left; }
.suggestion-card:hover:not(.exists) { border-color: var(--accent); background: var(--surface); }
.suggestion-card.picked { border-color: var(--accent); background: var(--accent-soft); }
.suggestion-pick { position: relative; display: flex; flex-direction: column; align-items: flex-start; gap: 5px; width: 100%; min-width: 0; padding: 16px 16px 10px; border-radius: inherit; background: transparent; text-align: left; cursor: pointer; }
.suggestion-card.exists .suggestion-pick { opacity: .62; cursor: default; }
.suggestion-card strong { padding-right: 22px; font-size: 16px; font-weight: 600; line-height: 1.35; }
.suggestion-platform { color: var(--muted); font-size: 12.5px; }
.suggestion-reason { color: var(--muted-strong); font-size: 13.5px; line-height: 1.55; }
.suggestion-jump { display: inline-flex; align-items: center; align-self: flex-start; gap: 3px; min-height: 28px; margin: 0 12px 10px 16px; padding: 2px 8px; border: 1px solid color-mix(in srgb, var(--accent) 30%, var(--line)); border-radius: 999px; background: var(--surface); color: var(--accent-strong); font-size: 11.5px; font-weight: 600; line-height: 1.2; text-decoration: none; white-space: nowrap; }
.suggestion-jump:hover { border-color: var(--accent); background: var(--accent-soft); }
.check-mark { position: absolute; top: 13px; right: 13px; display: inline-grid; place-items: center; width: 20px; height: 20px; border: 1px solid var(--line); border-radius: 50%; color: var(--accent); background: var(--surface); }
.suggestion-card.picked .check-mark { border-color: var(--accent); background: var(--accent); color: var(--accent-fg); }
.exists-label { color: var(--muted); font-size: 12.5px; }
.suggestion-skeleton { display: flex; flex-direction: column; gap: 8px; padding: 16px; border: 1px solid var(--line); border-radius: var(--radius-sm); }
.empty-panel { display: flex; flex-direction: column; align-items: center; gap: 12px; padding: 32px 10px; color: var(--muted-strong); font-size: 14px; }
.selected-tray { margin-top: 18px; padding-top: 16px; border-top: 1px solid var(--line); }
.selected-tray-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.selected-tray-head strong { font-size: 15px; color: var(--ink); }
.selected-tray-head .link-button { min-height: 32px; font-size: 13.5px; }
.selected-chips { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 10px; }
.selected-chip { display: inline-flex; align-items: center; gap: 6px; min-height: 32px; padding: 5px 11px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface-soft); color: var(--ink-soft); font-size: 13px; }
.selected-chip:hover { border-color: var(--accent); color: var(--accent-strong); }
.panel-actions { display: flex; align-items: center; justify-content: flex-end; gap: 10px; margin-top: 18px; padding-top: 16px; border-top: 1px solid var(--line); flex-wrap: wrap; }
.action-error { margin-right: auto; color: var(--danger); font-size: 13.5px; }
.result-panel { text-align: center; padding: 40px 22px; }
.result-icon { display: inline-grid; place-items: center; width: 52px; height: 52px; margin-bottom: 10px; border-radius: 50%; background: var(--ok-soft); color: var(--ok); }
.result-panel h2 { margin: 0 0 6px; font-family: var(--font-display); font-size: 27px; font-weight: 500; }
.result-panel p { margin: 0; color: var(--muted-strong); font-size: 14.5px; line-height: 1.6; }
.result-stats { display: flex; justify-content: center; gap: 40px; margin: 24px 0 4px; }
.result-stats span { display: block; font-size: 30px; color: var(--accent); }
.result-stats small { color: var(--muted); font-size: 13px; }
.result-panel .panel-actions { justify-content: center; }
@media (max-width: 640px) {
  .panel { padding: 16px 14px; }
  .category-strip { flex-wrap: nowrap; overflow-x: auto; gap: 7px; margin: 0 -2px 14px; padding: 2px 2px 6px; scrollbar-width: thin; }
  .category-chip { flex: 0 0 auto; min-height: 34px; padding: 6px 11px; font-size: 13px; }
  .discover-toolbar { flex-direction: column; align-items: stretch; }
  .search-field { max-width: none; }
  .panel-head { flex-direction: column; gap: 8px; margin-bottom: 14px; }
  .suggestion-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  .suggestion-pick { gap: 3px; padding: 11px 11px 8px; }
  .suggestion-card strong { padding-right: 20px; font-size: 14px; }
  .suggestion-platform { font-size: 11.5px; }
  .suggestion-reason { font-size: 12px; line-height: 1.45; }
  .suggestion-jump { margin: 0 9px 8px 11px; min-height: 24px; padding: 1px 6px; font-size: 10.5px; }
  .check-mark { top: 10px; right: 10px; width: 18px; height: 18px; }
  .picked-bar { top: calc(var(--topbar-h) + 4px); margin-bottom: 12px; padding: 7px 8px 7px 10px; border-radius: 12px; }
  .picked-bar .picked-clear { min-height: 40px; }
  .more-row { margin-top: 12px; }
}
</style>
