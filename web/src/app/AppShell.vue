<script setup lang="ts">
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, ref, shallowRef, watch, type Component } from "vue";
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

const AmbientBackdrop = defineAsyncComponent(() => import("./AmbientBackdrop.vue"));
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

const primaryTabs: Array<{ path: string; labelKey: string }> = [
  { path: "/overview", labelKey: "nav.overview" },
  { path: "/assets", labelKey: "nav.assets" },
  { path: "/planning", labelKey: "nav.planning" },
  { path: "/deliverables", labelKey: "nav.deliverables" },
  { path: "/quick-check", labelKey: "nav.emergency" },
  { path: "/settings/connections", labelKey: "nav.settings" },
];

const dockTabs: Array<{ path: string; labelKey: string; icon: IconName }> = [
  { path: "/overview", labelKey: "nav.overview", icon: "overview" },
  { path: "/assets", labelKey: "nav.assets", icon: "assets" },
  { path: "/planning", labelKey: "nav.planning", icon: "planning" },
  { path: "/deliverables", labelKey: "nav.deliverables", icon: "deliverables" },
  { path: "/quick-check", labelKey: "nav.emergency", icon: "shield" },
];

const navGroups: Array<{ id: string; labelKey: string; items: Array<{ path: string; labelKey: string; icon: IconName }> }> = [
  {
    id: "family",
    labelKey: "nav.group.family",
    items: [
      { path: "/overview", labelKey: "nav.overview", icon: "overview" },
      { path: "/assets", labelKey: "nav.assets", icon: "assets" },
      { path: "/planning", labelKey: "nav.planning", icon: "planning" },
      { path: "/deliverables", labelKey: "nav.deliverables", icon: "deliverables" },
    ],
  },
  {
    id: "emergency",
    labelKey: "nav.group.emergency",
    items: [
      { path: "/quick-check", labelKey: "nav.quickCheck", icon: "shield" },
      { path: "/first-day", labelKey: "nav.firstDay", icon: "clock" },
      { path: "/procedures", labelKey: "nav.procedures", icon: "file" },
    ],
  },
  {
    id: "advanced",
    labelKey: "nav.group.advanced",
    items: [{ path: "/automation", labelKey: "nav.automation", icon: "automation" }],
  },
  {
    id: "system",
    labelKey: "nav.group.system",
    items: [{ path: "/settings/connections", labelKey: "nav.settings", icon: "settings" }],
  },
];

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
  if (path === "/quick-check") return ["/quick-check", "/first-day", "/procedures"].includes(route.path);
  if (path === "/settings/connections") return route.path.startsWith("/settings");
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
  if (window.innerWidth > 1180) mobileOpen.value = false;
}

watch(
  () => route.fullPath,
  () => {
    mobileOpen.value = false;
  },
);

// The rail animates from visibility:hidden, so focus() during the first tick is
// ignored by browsers. Lock background scroll while open and move focus once
// the drawer is actually visible, otherwise keyboard users land on <body>.
let savedBodyOverflow: string | null = null;
let drawerFocusTimer: number | undefined;
watch(mobileOpen, (open) => {
  if (typeof window === "undefined") return;
  if (open) {
    if (savedBodyOverflow === null) savedBodyOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    if (drawerFocusTimer) window.clearTimeout(drawerFocusTimer);
    let attempts = 0;
    const moveFocusIntoRail = () => {
      drawerFocusTimer = undefined;
      if (!mobileOpen.value) return;
      if (rail.value?.contains(document.activeElement)) return;
      const close = rail.value?.querySelector<HTMLElement>(".rail-close");
      close?.focus();
      // The visibility transition can still reject focus on slower frames.
      if (document.activeElement !== close && attempts < 6) {
        attempts += 1;
        drawerFocusTimer = window.setTimeout(moveFocusIntoRail, 50);
      }
    };
    drawerFocusTimer = window.setTimeout(moveFocusIntoRail, 30);
  } else {
    if (drawerFocusTimer) {
      window.clearTimeout(drawerFocusTimer);
      drawerFocusTimer = undefined;
    }
    if (savedBodyOverflow !== null) {
      document.body.style.overflow = savedBodyOverflow;
      savedBodyOverflow = null;
    }
  }
});

onMounted(() => {
  window.addEventListener("resize", closeOnDesktop);
  window.addEventListener("keydown", onKeydown);
  void hydrateSecurity();
});
onBeforeUnmount(() => {
  window.removeEventListener("resize", closeOnDesktop);
  window.removeEventListener("keydown", onKeydown);
  if (drawerFocusTimer) window.clearTimeout(drawerFocusTimer);
  if (savedBodyOverflow !== null) document.body.style.overflow = savedBodyOverflow;
});
</script>

<template>
  <div class="shell">
    <AmbientBackdrop v-if="ui.securityReady && !ui.locked" />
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
      <div class="rail-head">
        <div class="rail-brand">
          <span class="brand-mark" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
              <circle cx="9" cy="12" r="4.2" />
              <circle cx="15" cy="12" r="4.2" opacity=".55" />
              <path d="M12 8.2v7.6" />
            </svg>
          </span>
          <span class="rail-brand-copy">
            <strong>{{ t("app.name") }}</strong>
            <small>{{ t("app.tagline") }}</small>
          </span>
        </div>
        <button class="rail-close" type="button" :aria-label="t('common.close')" @click="mobileOpen = false">
          <AppIcon name="close" :size="18" />
        </button>
      </div>

      <div class="rail-section">
        <div v-for="group in navGroups" :key="group.id" class="rail-group" :class="{ 'is-advanced': group.id === 'advanced' || group.id === 'system' }">
          <span class="rail-label">{{ t(group.labelKey) }}</span>
          <nav class="rail-nav" :aria-label="t(group.labelKey)">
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
        <span class="rail-version mono">v{{ appVersion }}</span>
        <span class="rail-version-note">{{ t("app.workspace") }}</span>
      </div>
    </aside>

    <div v-if="ui.securityReady && !ui.locked && mobileOpen" class="rail-scrim" aria-hidden="true" @click="mobileOpen = false" />

    <div v-if="ui.securityReady && !ui.locked" class="frame" :inert="mobileOpen || undefined">
      <header class="topbar">
        <div class="topbar-inner">
          <button
            class="tool-button menu-button"
            type="button"
            :aria-label="t('topbar.menu')"
            :aria-expanded="mobileOpen"
            @click="mobileOpen = true"
          >
            <AppIcon name="menu" :size="18" />
          </button>

          <button class="brand" type="button" @click="go('/overview')">
            <span class="brand-mark" aria-hidden="true">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
                <circle cx="9" cy="12" r="4.2" />
                <circle cx="15" cy="12" r="4.2" opacity=".55" />
                <path d="M12 8.2v7.6" />
              </svg>
            </span>
            <span class="brand-word">{{ t("app.name") }}</span>
            <span class="brand-sub">{{ t("app.tagline") }}</span>
          </button>

          <nav class="top-tabs" :aria-label="t('a11y.primaryNav')">
            <button
              v-for="tab in primaryTabs"
              :key="tab.path"
              type="button"
              class="tab"
              :class="{ active: isActive(tab.path) }"
              :aria-current="isActive(tab.path) ? 'page' : undefined"
              @mouseenter="prefetch(tab.path)"
              @focus="prefetch(tab.path)"
              @click="go(tab.path)"
            >
              {{ t(tab.labelKey) }}
            </button>
          </nav>

          <div class="topbar-tools">
            <span class="status-mini"><i aria-hidden="true" />{{ t("topbar.unlocked") }}</span>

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
              <span class="online-dot" aria-hidden="true" />
            </button>

            <span class="tool-divider" aria-hidden="true" />

            <button class="tool-button theme-button" type="button" :aria-label="t('topbar.theme')" @click="toggleTheme()">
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

            <button class="avatar-button" type="button" :aria-label="t('topbar.settings')" @click="go('/settings/connections')">
              <AppIcon name="settings" :size="16" />
            </button>
          </div>
        </div>
      </header>

      <main id="main" class="content" tabindex="-1">
        <RouterView />
      </main>

      <nav class="mobile-dock" :aria-label="t('a11y.primaryNav')">
        <button
          v-for="item in dockTabs"
          :key="item.path"
          type="button"
          class="dock-item"
          :class="{ active: isActive(item.path) }"
          :aria-current="isActive(item.path) ? 'page' : undefined"
          @click="go(item.path)"
        >
          <AppIcon :name="item.icon" :size="19" />
          <span>{{ t(item.labelKey) }}</span>
        </button>
      </nav>
    </div>

    <AgentDrawer />
    <component :is="CommandPalette" v-if="ui.paletteOpen && CommandPalette" />
    <component :is="LockScreen" v-if="LockScreen" />
  </div>
</template>

<style scoped>
.shell {
  position: relative;
  z-index: 1;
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
  box-shadow: var(--shadow-md);
  transform: translateY(calc(-100% - 20px));
}

.skip-link:focus {
  transform: translateY(0);
}

/* ---------- mobile drawer (rail) ---------- */

.rail {
  position: fixed;
  top: 0;
  left: 0;
  bottom: 0;
  z-index: 45;
  display: flex;
  flex-direction: column;
  width: min(var(--rail-w), calc(100vw - 48px));
  padding: 20px 16px 16px;
  overflow: hidden;
  border-right: 1px solid var(--line);
  background: var(--surface);
  box-shadow: var(--shadow-float);
  visibility: hidden;
  transform: translateX(-102%);
  transition:
    transform var(--normal) var(--ease),
    visibility var(--normal) var(--ease);
}

.rail.open {
  visibility: visible;
  transform: translateX(0);
}

.rail-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 0 4px 18px;
  border-bottom: 1px solid var(--line);
}

.rail-brand {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.rail-brand-copy {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.rail-brand-copy strong {
  color: var(--ink);
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.025em;
}

.rail-brand-copy small {
  color: var(--muted);
  font-size: 11px;
}

.rail-close {
  display: inline-grid;
  flex: 0 0 34px;
  width: 34px;
  height: 34px;
  border: 1px solid var(--line);
  border-radius: var(--radius-sm);
  color: var(--muted-strong);
  place-items: center;
}

.rail-close:hover {
  background: var(--surface-soft);
  color: var(--ink);
}

.rail-section {
  flex: 1;
  padding-top: 14px;
  overflow-y: auto;
}

.rail-group + .rail-group {
  margin-top: 16px;
}

.rail-label {
  display: block;
  padding: 0 10px 7px;
  color: var(--muted);
  font-size: 10.5px;
  font-weight: 600;
  letter-spacing: 0.08em;
}

.rail-nav {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.rail-item {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 38px;
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  color: var(--muted-strong);
  font-size: 13px;
  text-align: left;
  transition:
    color var(--fast) var(--ease),
    background var(--fast) var(--ease);
}

.rail-item:hover {
  background: var(--surface-soft);
  color: var(--ink);
}

.rail-item.active {
  background: var(--accent-soft);
  color: var(--accent-strong);
  font-weight: 700;
}

.rail-icon {
  display: grid;
  width: 20px;
  height: 20px;
  color: var(--muted);
  place-items: center;
}

.rail-item.active .rail-icon {
  color: var(--accent-strong);
}

.active-mark {
  width: 5px;
  height: 5px;
  margin-left: auto;
  border-radius: 50%;
  background: var(--accent);
}

.rail-group.is-advanced .rail-label {
  color: var(--muted);
}

.rail-bottom {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 6px 0;
  border-top: 1px solid var(--line);
  color: var(--muted);
  font-size: 10.5px;
}

.brand-mark {
  display: grid;
  flex: 0 0 30px;
  width: 30px;
  height: 30px;
  border-radius: 9px;
  background: var(--accent);
  color: var(--accent-ink);
  place-items: center;
}

.brand-mark svg {
  width: 18px;
  height: 18px;
}

/* ---------- top navigation ---------- */

.frame {
  min-width: 0;
}

.topbar {
  position: sticky;
  top: 0;
  z-index: 20;
  border-bottom: 1px solid var(--line);
  background: color-mix(in srgb, var(--bg) 90%, transparent);
  backdrop-filter: blur(14px);
}

.topbar-inner {
  display: flex;
  align-items: center;
  width: 100%;
  max-width: var(--content-max);
  height: var(--topbar-h);
  margin: 0 auto;
  padding: 0 var(--gutter);
}

.brand {
  display: inline-flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 9px;
  padding: 0;
  color: var(--ink);
}

.brand-word {
  font-size: 18px;
  font-weight: 700;
  letter-spacing: -0.03em;
}

.brand-sub {
  margin-left: 3px;
  padding-left: 11px;
  border-left: 1px solid var(--line-strong);
  color: var(--muted);
  font-size: 11.5px;
  letter-spacing: 0.02em;
}

.top-tabs {
  display: flex;
  align-self: stretch;
  gap: 22px;
  margin-left: 30px;
}

.tab {
  position: relative;
  display: inline-flex;
  align-items: center;
  height: 100%;
  padding: 0;
  color: var(--muted);
  font-size: 13.5px;
  font-weight: 500;
  white-space: nowrap;
  transition: color var(--fast) var(--ease);
}

.tab:hover {
  color: var(--ink);
}

.tab.active {
  color: var(--ink);
  font-weight: 700;
}

.tab.active::after {
  position: absolute;
  right: 0;
  bottom: -1px;
  left: 0;
  height: 2px;
  background: var(--accent);
  content: "";
}

.topbar-tools {
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 2px;
  margin-left: auto;
}

:lang(en) .status-mini {
  display: none;
}

.status-mini {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  margin-right: 12px;
  color: var(--muted);
  font-size: 11.5px;
  white-space: nowrap;
}

.status-mini i {
  display: block;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--sage);
}

.search-trigger {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-height: 34px;
  margin-right: 6px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface);
  color: var(--muted);
  font-size: 11px;
  white-space: nowrap;
  transition:
    border-color var(--fast) var(--ease),
    color var(--fast) var(--ease);
}

.search-trigger:hover {
  border-color: var(--line-strong);
  color: var(--ink-soft);
}

kbd {
  padding: 1px 4px;
  border: 1px solid var(--line);
  border-radius: 4px;
  color: var(--muted);
  font-size: 9px;
}

.tool-button {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-width: 34px;
  min-height: 34px;
  padding: 0 7px;
  border-radius: 9px;
  color: var(--muted-strong);
  font-size: 11px;
  white-space: nowrap;
}

.tool-button:hover {
  background: var(--surface-soft);
  color: var(--ink);
}

.agent-trigger {
  color: var(--ink-soft);
}

.agent-trigger .online-dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--sage);
}

.tool-label {
  display: none;
}

.tool-divider {
  width: 1px;
  height: 18px;
  margin: 0 6px;
  background: var(--line);
}

.locale-button {
  min-width: 32px;
  min-height: 34px;
  border-radius: 9px;
  color: var(--muted);
  font-size: 10px;
  letter-spacing: 0.06em;
}

.locale-button:hover {
  background: var(--surface-soft);
  color: var(--ink);
}

.avatar-button {
  display: grid;
  flex: 0 0 32px;
  width: 32px;
  height: 32px;
  margin-left: 6px;
  border-radius: 50%;
  background: var(--accent);
  color: var(--accent-ink);
  place-items: center;
}

.avatar-button:hover {
  background: var(--accent-strong);
}

.menu-button {
  display: none;
  margin-right: 6px;
}

.content {
  position: relative;
  z-index: 1;
  width: 100%;
  max-width: var(--content-max);
  min-height: calc(100vh - var(--topbar-h));
  margin: 0 auto;
  padding: 40px var(--gutter) 64px;
}

.rail-scrim {
  position: fixed;
  inset: 0;
  z-index: 40;
  background: rgba(14, 24, 36, 0.32);
}

.mobile-dock {
  display: none;
}

@media (min-width: 1300px) {
  .tool-label {
    display: inline;
  }
}

@media (max-width: 1180px) {
  .status-mini {
    display: none;
  }

  .top-tabs {
    gap: 20px;
    margin-left: 28px;
  }
}

@media (max-width: 1180px) {
  .menu-button {
    display: inline-flex;
  }

  .top-tabs {
    display: none;
  }

  .brand-sub {
    display: none;
  }

  .content {
    padding-top: 28px;
  }
}

@media (max-width: 760px) {
  .search-trigger {
    min-width: 34px;
    justify-content: center;
    padding: 0;
  }

  .search-trigger span,
  .search-trigger kbd {
    display: none;
  }

  .tool-divider {
    display: none;
  }

  .brand-word {
    font-size: 16.5px;
  }

  .brand-mark {
    flex-basis: 27px;
    width: 27px;
    height: 27px;
    border-radius: 8px;
  }

  .brand-mark svg {
    width: 16px;
    height: 16px;
  }

  .content {
    padding-bottom: 96px;
  }

  .mobile-dock {
    position: fixed;
    right: 0;
    bottom: 0;
    left: 0;
    z-index: 30;
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    min-height: 64px;
    padding: 6px 10px calc(8px + env(safe-area-inset-bottom));
    border-top: 1px solid var(--line);
    background: color-mix(in srgb, var(--surface) 94%, transparent);
    backdrop-filter: blur(14px);
  }

  .dock-item {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 3px;
    min-height: 48px;
    border-radius: var(--radius-sm);
    color: var(--muted);
    font-size: 10.5px;
  }

  .dock-item.active {
    color: var(--accent-strong);
    font-weight: 700;
  }
}

@media (max-width: 560px) {
  .agent-trigger,
  .theme-button {
    display: none;
  }
}

@media (max-width: 420px) {
  .tool-label {
    display: none;
  }

  .topbar-tools {
    gap: 0;
  }

  .search-trigger {
    margin-right: 0;
  }
}

@media (max-width: 340px) {
  .topbar-inner {
    padding: 0 12px;
  }

  .brand-word {
    display: none;
  }
}
</style>