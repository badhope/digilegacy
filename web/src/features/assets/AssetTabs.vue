<script setup lang="ts">
import { useRoute } from "vue-router";
import { useI18n } from "@/platform/i18n";

const route = useRoute();
const { t } = useI18n();
const tabs = [
  { path: "/assets", key: "assets.tab.assets" },
  { path: "/policies", key: "assets.tab.policies" },
  { path: "/assets/discover", key: "assets.tab.discover" },
];
function isActive(path: string): boolean {
  if (path === "/assets") {
    return route.path === "/assets" || (route.path.startsWith("/assets/") && route.path !== "/assets/discover");
  }
  return route.path === path || route.path.startsWith(`${path}/`);
}
</script>

<template>
  <nav class="asset-tabs" :aria-label="t('assets.tabs.aria')">
    <RouterLink
      v-for="tab in tabs"
      :key="tab.path"
      :to="tab.path"
      class="asset-tab"
      :class="{ active: isActive(tab.path) }"
    >
      {{ t(tab.key) }}
    </RouterLink>
  </nav>
</template>

<style scoped>
.asset-tabs {
  display: flex;
  align-items: center;
  gap: 24px;
  margin-bottom: 22px;
  border-bottom: 1px solid var(--line);
}
.asset-tab {
  position: relative;
  padding: 0 0 9px;
  color: var(--muted);
  font-size: 12.5px;
  text-decoration: none;
}
.asset-tab:hover { color: var(--ink); }
.asset-tab.active { color: var(--ink); font-weight: 700; }
.asset-tab.active::after {
  position: absolute;
  right: 0;
  bottom: -1px;
  left: 0;
  height: 2px;
  background: var(--accent);
  content: "";
}
</style>