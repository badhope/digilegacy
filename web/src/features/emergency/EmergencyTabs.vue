<script setup lang="ts">
import { computed } from "vue";
import { useRoute } from "vue-router";
import AppIcon from "@/shared/icons/AppIcon.vue";
import type { IconName } from "@/shared/icons/paths";
import { useI18n } from "@/platform/i18n";

const route = useRoute();
const { t, locale } = useI18n();
const isEnglish = computed(() => locale.value === "en-US");
const tabs: Array<{ path: string; label: string; hint: string; icon: IconName; match: string[] }> = [
  { path: "/quick-check", label: isEnglish.value ? "2-min checkup" : "2 分钟体检", hint: isEnglish.value ? "Find gaps first" : "先找出缺口", icon: "shield", match: ["/quick-check"] },
  { path: "/first-day", label: isEnglish.value ? "First-day path" : "第一天路径", hint: isEnglish.value ? "What to do first" : "今天先办什么", icon: "clock", match: ["/first-day"] },
  { path: "/procedures", label: isEnglish.value ? "Official paths" : "官方办理路径", hint: isEnglish.value ? "Find the right door" : "找对门再跑一趟", icon: "file", match: ["/procedures"] },
];
function active(tab: { match: string[] }): boolean {
  return tab.match.some((prefix) => route.path === prefix || route.path.startsWith(`${prefix}/`));
}
</script>

<template>
  <nav class="emergency-tabs" :aria-label="t('nav.group.emergency')">
    <span class="emergency-label">
      <AppIcon name="route" :size="15" />
      {{ t("nav.group.emergency") }}
    </span>
    <div class="emergency-list">
      <RouterLink
        v-for="tab in tabs"
        :key="tab.path"
        :to="tab.path"
        class="emergency-tab"
        :class="{ active: active(tab) }"
        :aria-current="active(tab) ? 'page' : undefined"
      >
        <AppIcon :name="tab.icon" :size="16" />
        <span class="emergency-tab-copy">
          <strong>{{ tab.label }}</strong>
          <small>{{ tab.hint }}</small>
        </span>
      </RouterLink>
    </div>
  </nav>
</template>

<style scoped>
.emergency-tabs {
  display: flex;
  align-items: center;
  gap: 14px;
  margin-bottom: 18px;
  padding: 8px 10px 8px 14px;
  border: 1px solid var(--line);
  border-radius: var(--radius-md);
  background: color-mix(in srgb, var(--surface) 86%, transparent);
}
.emergency-label {
  display: inline-flex;
  flex-shrink: 0;
  align-items: center;
  gap: 6px;
  color: var(--muted-strong);
  font-size: 12px;
  font-weight: 700;
  letter-spacing: 0.06em;
  white-space: nowrap;
}
.emergency-list {
  display: grid;
  flex: 1;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 6px;
  min-width: 0;
}
.emergency-tab {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 44px;
  padding: 6px 10px;
  border: 1px solid transparent;
  border-radius: 10px;
  color: var(--muted-strong);
  text-decoration: none;
  transition: background var(--fast) var(--ease), border-color var(--fast) var(--ease), color var(--fast) var(--ease);
}
.emergency-tab:hover {
  border-color: var(--line);
  background: var(--surface);
  color: var(--ink);
}
.emergency-tab.active {
  border-color: color-mix(in srgb, var(--accent) 35%, var(--line));
  background: var(--accent-soft);
  color: var(--accent-strong);
}
.emergency-tab-copy {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
}
.emergency-tab-copy strong {
  font-size: 13px;
  font-weight: 700;
  white-space: nowrap;
}
.emergency-tab-copy small {
  color: var(--muted);
  font-size: 11px;
  white-space: nowrap;
}
@media (max-width: 760px) {
  .emergency-tabs {
    align-items: stretch;
    flex-direction: column;
    gap: 7px;
    padding: 9px 10px;
  }
  .emergency-label { padding-left: 2px; }
  .emergency-list { gap: 4px; }
  .emergency-tab {
    justify-content: center;
    gap: 5px;
    min-height: 40px;
    padding: 5px 4px;
  }
  .emergency-tab-copy { align-items: center; }
  .emergency-tab-copy strong { font-size: 12px; }
  .emergency-tab-copy small { display: none; }
}
@media (max-width: 360px) {
  .emergency-tab-copy strong { font-size: 11px; }
}
</style>
