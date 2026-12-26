<script setup lang="ts">
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import AppButton from "@/shared/ui/AppButton.vue";
import AppIcon from "@/shared/icons/AppIcon.vue";
import EmptyState from "@/shared/ui/EmptyState.vue";
import PageHeader from "@/shared/ui/PageHeader.vue";
import StatusPill from "@/shared/ui/StatusPill.vue";
import { useI18n } from "@/platform/i18n";
import { TOOL_CATALOG } from "@/platform/generated/tools";

const router = useRouter();
const { t, locale } = useI18n();
defineProps<{ embedded?: boolean }>();
const query = ref("");
const permission = ref("all");

const permissions = computed(() => ["all", ...Array.from(new Set(TOOL_CATALOG.map((tool) => tool.permission)))]);
const filtered = computed(() => {
  const q = query.value.trim().toLowerCase();
  return TOOL_CATALOG.filter((tool) => {
    const matchesPermission = permission.value === "all" || tool.permission === permission.value;
    const matchesQuery = !q || tool.name.toLowerCase().includes(q) || tool.title.toLowerCase().includes(q);
    return matchesPermission && matchesQuery;
  });
});

function tone(value: string): "ready" | "planned" | "degraded" | "danger" | "neutral" {
  if (value === "read") return "ready";
  if (value === "write") return "danger";
  if (value === "draft" || value === "network") return "degraded";
  return "neutral";
}
</script>

<template>
  <div class="tools-page" :class="{ embedded }">
    <PageHeader v-if="!embedded" :eyebrow="t('automation.tools.eyebrow')" :title="t('automation.tools.title')" :description="t('automation.tools.subtitle')">
      <template #actions>
        <AppButton variant="secondary" size="sm" @click="router.push('/automation')">
          <AppIcon name="arrow-right" :size="14" class="back-arrow" />
          {{ t("tools.back") }}
        </AppButton>
        <StatusPill tone="ready" :label="t('tools.count', { count: TOOL_CATALOG.length })" />
      </template>
    </PageHeader>

    <div class="tool-toolbar">
      <input v-model="query" type="search" :placeholder="t('tools.search')" :aria-label="t('tools.search')" />
      <select v-model="permission" :aria-label="t('tools.permission')">
        <option v-for="item in permissions" :key="item" :value="item">
          {{ item === "all" ? t("common.all") : item }}
        </option>
      </select>
      <span class="mono count">{{ t("tools.count", { count: filtered.length }) }}</span>
    </div>
    <p class="tool-note">
      {{ locale === "zh-CN"
        ? "内置工具：全部随平台提供，无需下载；写工具仍需审批。"
        : "Built-in tools: shipped with the platform, no download needed; write tools still require approval." }}
    </p>

    <div v-if="filtered.length" class="tool-grid">
      <article v-for="tool in filtered" :key="tool.name" class="tool-card">
        <header>
          <div>
            <span class="mono tool-name">{{ tool.name }}</span>
            <h2>{{ tool.title }}</h2>
          </div>
          <StatusPill :tone="tone(tool.permission)" :label="tool.permission" />
        </header>
        <p class="tool-desc">{{ tool.description }}</p>
        <dl class="tool-meta mono">
          <div><dt>approval</dt><dd>{{ tool.approval }}</dd></div>
          <div><dt>mcp</dt><dd>{{ tool.mcp ? "yes" : "no" }}</dd></div>
          <div><dt>audit</dt><dd>{{ tool.audit ? "yes" : "no" }}</dd></div>
          <div><dt>rate</dt><dd>{{ tool.rateLimit }}</dd></div>
        </dl>
        <div class="tool-schemas mono">
          <span>in {{ tool.inputSchema }}</span>
          <span>out {{ tool.outputSchema }}</span>
        </div>
        <div class="tool-access">
          <span v-for="scope in tool.availableTo" :key="scope" class="scope mono">{{ scope }}</span>
        </div>
      </article>
    </div>
    <EmptyState v-else :title="t('tools.empty')" :note="t('tools.emptyNote')" icon="command" />
  </div>
</template>

<style scoped>
.tool-note { margin: 0 0 14px; color: var(--muted-strong); font-size: 14px; line-height: 1.55; }
.back-arrow { transform: rotate(180deg); }
.tools-page { max-width: var(--content-max); margin: 0 auto; min-width: 0; }
.tools-page.embedded { max-width: none; }
.tool-toolbar { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; margin-bottom: 14px; min-width: 0; }
.tool-toolbar input, .tool-toolbar select { min-width: 0; min-height: 44px; padding: 0 14px; border: 1px solid var(--line); border-radius: 999px; background: var(--surface); color: var(--ink); font: inherit; font-size: 14px; }
.tool-toolbar input { flex: 1 1 180px; width: 100%; }
.tool-toolbar select { flex: 0 1 auto; max-width: 100%; }
.count { margin-left: auto; color: var(--muted); font-size: 13px; white-space: nowrap; }
.tool-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; min-width: 0; }
.tool-card { min-width: 0; padding: 16px; border: 1px solid var(--line); border-radius: var(--radius-md); background: var(--surface); }
.tool-card header { display: flex; flex-wrap: wrap; align-items: flex-start; justify-content: space-between; gap: 8px 12px; }
.tool-card header > div { min-width: 0; }
.tool-name { color: var(--muted); font-size: 12.5px; overflow-wrap: anywhere; }
.tool-card h2 { margin: 4px 0 0; font-size: 18px; }
.tool-desc { min-height: 40px; margin: 10px 0; color: var(--ink-soft); font-size: 14px; line-height: 1.55; overflow-wrap: anywhere; }
.tool-meta { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; margin: 0; padding: 10px; border: 1px solid var(--line); border-radius: var(--radius-sm); background: var(--surface-soft); }
.tool-meta div { min-width: 0; }
.tool-meta dt { color: var(--muted); font-size: 12px; }
.tool-meta dd { margin: 3px 0 0; font-size: 13px; overflow-wrap: anywhere; }
.tool-schemas { display: flex; flex-wrap: wrap; gap: 8px 12px; margin-top: 10px; color: var(--muted); font-size: 12.5px; }
.tool-schemas span { min-width: 0; max-width: 100%; overflow-wrap: anywhere; }
.tool-access { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 10px; }
.scope { padding: 3px 9px; border: 1px solid var(--line); border-radius: 999px; color: var(--muted-strong); font-size: 12px; }
@media (max-width: 720px) {
  .tool-toolbar { align-items: stretch; }
  .tool-toolbar input { flex-basis: 100%; }
  .tool-toolbar select { flex: 1 1 120px; }
  .tool-grid { grid-template-columns: minmax(0, 1fr); }
  .tool-meta { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
</style>
