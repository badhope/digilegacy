<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch, type Component } from "vue";
import { RouterView, useRoute, useRouter } from "vue-router";
import { prefetchRoute } from "./router";
import AppIcon from "@/shared/icons/AppIcon.vue";
import type { IconName } from "@/shared/icons/paths";
import AgentDrawer from "./AgentDrawer.vue";
import { useDialogFocus } from "./dialogFocus";
import { useI18n } from "@/platform/i18n";
import { useTheme } from "@/platform/theme";
import { fetchSecurityStatus, lockVault } from "@/platform/security";
import { markLocked, openAgent, openPalette, ui } from "@/platform/ui";

const CommandPalette = shallowRef<Component>();
const LockScreen = shallowRef<Component>();

async function loadCommandPalette() {
  if (!CommandPalette.value) CommandPalette.value = (await import("./CommandPalette.vue")).default;
}

async function loadLockScreen() {
  if (!LockScreen.value) LockScreen.value = (await import("./LockScreen.vue")).default;
}

const appVersion = __APP_VERSION__;

const route = useRoute();
const router = useRouter();
const { t, locale, toggleLocale } = useI18n();
const { theme, toggleTheme } = useTheme();
const mobileOpen = ref(false);
const rail = ref<HTMLElement | null>(null);
useDialogFocus(computed(() => mobileOpen.value), rail, "first");

const navGroups: Array<{ id: string; label: string; items: Array<{ path: string; labelKey: string; icon: IconName }> }> = [
  {
    id: "family",
    label: "家庭交接",
    items: [
      { path: "/overview", labelKey: "nav.overview", icon: "overview" },
      { path: "/assets", labelKey: "nav.assets", icon: "assets" },
      { path: "/planning", labelKey: "nav.planning", icon: "planning" },
      { path: "/deliverables", labelKey: "nav.deliverables", icon: "deliverables" },
    ],
  },
  {
    id: "emergency",
    label: "应急工具",
    items: [
      { path: "/first-day", labelKey: "nav.firstDay", icon: "clock" },
      { path: "/procedures", labelKey: "nav.procedures", icon: "file" },
    ],
  },
  {
    id: "advanced",
    label: "高级（运维）",
    items: [{ path: "/automation", labelKey: "nav.automation", icon: "automation" }],
  },
];

const currentTitle = computed(() => t(String(route.meta.titleKey ?? "nav.overview")));

const prefetchNames: Record<string, string> = {
  "/overview": "overview",
  "/assets": "assets",
  "/planning": "planning",
  "/deliverables": "deliverables",
  "/first-day": "first-day",
  "/procedures": "procedures",
  "/automation": "automation",
  "/settings/connections": "settings",
};

function isActive(path: string) {
  if (path === "/overview") return route.path === "/overview";
  if (path === "/assets") return route.path.startsWith("/assets") || route.path === "/policies";
  return route.path.startsWith(path);
}

function prefetch(path: string) {
  const name = prefetchNames[path];
  if (name) prefetchRoute(name);
}

function go(path: string) {
  mobileOpen.value = false;
  router.push(path);
}

async function hydrateSecurity() {
  const status = await fetchSecurityStatus();
  if (status) {
    ui.securityConfigured = status.configured;
    const skipped =
      typeof window !== "undefined" &&
      window.sessionStorage.getItem("digilegacy.setupSkipped") === "1";
    ui.setupRequired = !status.configured && !skipped;
    ui.locked = status.configured && status.locked;
  }
  ui.securityReady = true;
}

async function handleLock() {
  if (!ui.securityConfigured || !(await lockVault())) {
    go("/settings/security");
    return;
  }
  markLocked();
}

watch(
  () => ui.paletteOpen,
  (open) => {
    if (open) void loadCommandPalette();
  },
);
watch(
  () => ui.locked || ui.setupRequired,
  (needsOverlay) => {
    if (needsOverlay) void loadLockScreen();
  },
  { immediate: true },
);

function onKeydown(event: KeyboardEvent) {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
    event.preventDefault();
    openPalette();
    return;
  }
  if (event.key === "Escape") mobileOpen.value = false;
}

function closeOnDesktop() {
  if (window.innerWidth > 1100) mobileOpen.value = false;
}

watch(
  () => route.fullPath,
  () => {
    mobileOpen.value = false;
  },
);

onMounted(() => {
  window.addEventListener("resize", closeOnDesktop);
  window.addEventListener("keydown", onKeydown);
  void hydrateSecurity();
});
onBeforeUnmount(() => {
  window.removeEventListener("resize", closeOnDesktop);
  window.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <div class="shell">
    <a v-if="ui.securityReady && !ui.locked" class="skip-link" href="#main">{{ t("a11y.skipToMain") }}</a>

    <aside
      v-if="ui.securityReady && !ui.locked"
      ref="rail"
      class="rail"
      :class="{ open: mobileOpen }"
      :role="mobileOpen ? 'dialog' : undefined"
      :aria-modal="mobileOpen ? 'true' : undefined"
      :aria-label="t('a11y.primaryNav')"
    >
      <div class="brand">
        <span class="brand-mark">DL</span>
        <span class="brand-copy">
          <strong>{{ t("app.name") }}</strong>
          <small>{{ t("app.tagline") }}</small>
        </span>
        <button class="rail-close" type="button" :aria-label="t('common.close')" @click="mobileOpen = false">
          <AppIcon name="close" :size="18" />
        </button>
      </div>

      <div class="rail-section">
        <div v-for="group in navGroups" :key="group.id" class="rail-group" :class="{ 'is-advanced': group.id === 'advanced' }">
          <span class="rail-label">{{ group.label }}</span>
          <nav class="rail-nav" :aria-label="group.label">
            <button
              v-for="item in group.items"
              :key="item.path"
              type="button"
              class="rail-item"
              :class="{ active: isActive(item.path) }"
              :aria-current="isActive(item.path) ? 'page' : undefined"
              @mouseenter="prefetch(item.path)"
              @focus="prefetch(item.path)"
              @click="go(item.path)"
            >
              <span class="rail-icon"><AppIcon :name="item.icon" :size="17" /></span>
              <span>{{ t(item.labelKey) }}</span>
              <span v-if="isActive(item.path)" class="active-mark" />
            </button>
          </nav>
        </div>
      </div>

      <div class="rail-bottom">
        <div class="rail-meta mono">
          <span>v{{ appVersion }}</span>
          <span>{{ t("app.tagline") }}</span>
        </div>
      </div>
    </aside>

    <div v-if="ui.securityReady && !ui.locked && mobileOpen" class="rail-scrim" aria-hidden="true" @click="mobileOpen = false" />

    <div v-if="ui.securityReady && !ui.locked" class="frame" :inert="mobileOpen || undefined">
      <header class="topbar">
        <div class="topbar-left">
          <button
            class="tool-button menu-button"
            type="button"
            :aria-label="t('topbar.menu')"
            :aria-expanded="mobileOpen"
            @click="mobileOpen = true"
          >
            <AppIcon name="menu" :size="18" />
          </button>
          <div class="breadcrumb">
            <span class="mono">DIGILEGACY</span>
            <span class="breadcrumb-slash">/</span>
            <strong>{{ currentTitle }}</strong>
          </div>
        </div>

        <div class="topbar-tools">
          <button
            class="search-trigger"
            type="button"
            :aria-label="`${t('topbar.search')} ⌘K`"
            @click="openPalette()"
          >
            <AppIcon name="search" :size="15" />
            <span>{{ t("topbar.search") }}</span>
            <kbd class="mono" aria-hidden="true">⌘K</kbd>
          </button>

          <button class="tool-button agent-trigger" type="button" :aria-label="t('topbar.agent')" @click="openAgent()">
            <AppIcon name="agent" :size="17" />
            <span class="tool-label">{{ t("topbar.agent") }}</span>
            <span class="online-dot" />
          </button>

          <span class="tool-divider" />

          <button class="tool-button" type="button" :aria-label="t('topbar.theme')" @click="toggleTheme()">
            <AppIcon :name="theme === 'light' ? 'moon' : 'sun'" :size="17" />
          </button>

          <button
            class="locale-button mono"
            type="button"
            :aria-label="`${t('topbar.language')} ${locale === 'zh-CN' ? 'EN' : '中'}`"
            @click="toggleLocale()"
          >
            {{ locale === "zh-CN" ? "EN" : "中" }}
          </button>

          <button class="tool-button" type="button" :aria-label="t('topbar.lock')" @click="handleLock()">
            <AppIcon name="lock" :size="16" />
          </button>

          <button class="tool-button" type="button" :aria-label="t('topbar.settings')" @click="go('/settings/connections')">
            <AppIcon name="settings" :size="17" />
          </button>
        </div>
      </header>

      <main id="main" class="content" tabindex="-1">
        <RouterView />
      </main>
    </div>

    <AgentDrawer />
    <component :is="CommandPalette" v-if="ui.paletteOpen && CommandPalette" />
    <component :is="LockScreen" v-if="LockScreen" />
  </div>
</template>

<style scoped>
.shell {
  display: grid;
  grid-template-columns: var(--rail-w) minmax(0, 1fr);
  min-height: 100vh;
}

.skip-link {
  position: fixed;
  top: 12px;
  left: 12px;
  z-index: 100;
  padding: 8px 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  background: var(--surface);
  color: var(--ink);
  transform: translateY(calc(-100% - 20px));
}

.skip-link:focus {
  transform: translateY(0);
}

.rail {
  position: sticky;
  top: 0;
  display: flex;
  flex-direction: column;
  width: var(--rail-w);
  height: 100vh;
  padding: 26px 18px 18px;
  overflow: hidden;
  color: #e9eee3;
  background:
    radial-gradient(circle at 10% 0, rgba(145, 173, 134, 0.16), transparent 18rem),
    #1b211c;
  border-right: 1px solid rgba(255, 255, 255, 0.06);
}

.brand {
  display: flex;
  align-items: center;
  gap: 11px;
  padding: 0 8px 32px;
}

.brand-mark {
  display: grid;
  width: 34px;
  height: 34px;
  border: 1px solid rgba(233, 238, 227, 0.22);
  border-radius: 8px;
  color: #dce7d3;
  font-family: var(--font-display);
  font-size: 13px;
  letter-spacing: -0.03em;
  place-items: center;
  background: rgba(255, 255, 255, 0.06);
}

.brand-copy {
  display: flex;
  flex-direction: column;
}

.brand-copy strong {
  color: #f2f5ec;
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 500;
  letter-spacing: -0.02em;
}

.brand-copy small {
  margin-top: 1px;
  color: rgba(233, 238, 227, 0.5);
  font-family: var(--font-mono);
  font-size: 8px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}

.rail-close {
  display: none;
  width: 34px;
  height: 34px;
  margin-left: auto;
  border: 1px solid rgba(233, 238, 227, 0.18);
  border-radius: 50%;
  color: rgba(233, 238, 227, 0.72);
  place-items: center;
}

.rail-section {
  flex: 1;
  overflow-y: auto;
}

.rail-group + .rail-group {
  margin-top: 14px;
}

.rail-group.is-advanced .rail-item {
  color: rgba(233, 238, 227, 0.42);
  font-size: 11px;
}

.rail-group.is-advanced .rail-label {
  opacity: 0.75;
}

.rail-label {
  display: block;
  padding: 0 10px 9px;
  color: rgba(233, 238, 227, 0.38);
  font-family: var(--font-mono);
  font-size: 8px;
  letter-spacing: 0.14em;
}

.rail-nav {
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.rail-item {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  padding: 10px 10px;
  border-radius: 8px;
  color: rgba(233, 238, 227, 0.62);
  font-size: 12px;
  text-align: left;
  transition:
    color var(--fast) var(--ease),
    background var(--fast) var(--ease);
}

.rail-item:hover {
  background: rgba(255, 255, 255, 0.055);
  color: #edf2e9;
}

.rail-item.active {
  background: rgba(145, 173, 134, 0.16);
  color: #f2f6ed;
  font-weight: 600;
}

.rail-icon {
  display: grid;
  width: 20px;
  height: 20px;
  color: rgba(233, 238, 227, 0.5);
  place-items: center;
}

.rail-item.active .rail-icon {
  color: #b5cba8;
}

.active-mark {
  width: 5px;
  height: 5px;
  margin-left: auto;
  border-radius: 50%;
  background: #b5cba8;
}

.rail-bottom {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-top: 16px;
}

.online-dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: #a9c49b;
  box-shadow: 0 0 0 3px rgba(169, 196, 155, 0.16);
}

.rail-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 2px 0;
  color: rgba(233, 238, 227, 0.3);
  font-size: 7px;
  letter-spacing: 0.08em;
}

.frame {
  min-width: 0;
}

.topbar {
  position: sticky;
  top: 0;
  z-index: 20;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  height: var(--topbar-h);
  padding: 0 var(--gutter);
  border-bottom: 1px solid var(--line);
  background: color-mix(in srgb, var(--bg) 82%, transparent);
  backdrop-filter: blur(14px);
}

.topbar-left {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.breadcrumb {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
  color: var(--muted);
  font-size: 11px;
}

.breadcrumb .mono {
  color: var(--muted);
  font-size: 9px;
  letter-spacing: 0.08em;
}

.breadcrumb strong {
  overflow: hidden;
  color: var(--ink);
  font-size: 12px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.breadcrumb-slash {
  color: var(--line-strong);
}

.topbar-tools {
  display: flex;
  align-items: center;
  gap: 4px;
}

.search-trigger {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 32px;
  margin-right: 4px;
  padding: 0 9px;
  border: 1px solid var(--line);
  border-radius: 999px;
  color: var(--muted);
  font-size: 10px;
  background: var(--surface);
}

.search-trigger:hover {
  border-color: var(--line-strong);
  color: var(--ink-soft);
}

kbd {
  padding: 2px 5px;
  border: 1px solid var(--line);
  border-radius: 4px;
  color: var(--muted);
  font-size: 8px;
}

.tool-button {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 32px;
  min-height: 32px;
  padding: 0 7px;
  border-radius: 7px;
  color: var(--muted-strong);
  font-size: 10px;
}

.tool-button:hover {
  background: var(--surface-soft);
  color: var(--ink);
}

.agent-trigger {
  color: var(--accent-strong);
}

.tool-label {
  display: none;
}

.tool-divider {
  width: 1px;
  height: 18px;
  margin: 0 4px;
  background: var(--line);
}

.locale-button {
  min-width: 30px;
  min-height: 30px;
  border-radius: 7px;
  color: var(--muted);
  font-size: 9px;
  letter-spacing: 0.08em;
}

.locale-button:hover {
  background: var(--surface-soft);
  color: var(--ink);
}

.menu-button {
  display: none;
}

.content {
  max-width: 1600px;
  min-height: calc(100vh - var(--topbar-h));
  margin: 0 auto;
  padding: clamp(24px, 3.4vw, 46px) var(--gutter) 70px;
}

.rail-scrim {
  display: none;
}

@media (min-width: 1300px) {
  .tool-label {
    display: inline;
  }
}

@media (max-width: 1100px) {
  .shell {
    grid-template-columns: 1fr;
  }

  .rail {
    position: fixed;
    left: 0;
    top: 0;
    z-index: 45;
    visibility: hidden;
    transform: translateX(-102%);
    transition: transform var(--normal) var(--ease);
    box-shadow: var(--shadow-float);
  }

  .rail.open {
    visibility: visible;
    transform: translateX(0);
  }

  .rail-scrim {
    position: fixed;
    inset: 0;
    z-index: 40;
    display: block;
    background: rgba(18, 22, 17, 0.28);
  }

  .menu-button {
    display: inline-flex;
  }

  .rail-close {
    display: inline-grid;
  }
}

@media (max-width: 760px) {
  .search-trigger span,
  .search-trigger kbd {
    display: none;
  }

  .search-trigger {
    min-width: 32px;
    justify-content: center;
    padding: 0;
  }

  .topbar {
    gap: 8px;
  }

  .tool-divider {
    display: none;
  }
}

@media (max-width: 520px) {
  .topbar-left {
    flex: 0 0 auto;
    gap: 0;
  }

  /* On narrow phones the page heading only a few pixels beside the menu looks
     broken; the page renders the same title in its own header right below. */
  .breadcrumb {
    display: none;
  }

  .topbar-tools {
    gap: 2px;
    min-width: 0;
  }
}
</style>
