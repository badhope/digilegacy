import { nextTick, watch } from "vue";
import type { RouteLocationNormalized, Router } from "vue-router";
import { locale, t } from "@/platform/i18n";

/**
 * Route-level accessibility glue (R6 · C-22a/C-22b).
 *
 * A client-side route change has no full page load: the browser announces
 * neither a new page title nor a new focus target. vue-router does not provide
 * either, so every route record already carries `meta.titleKey`; this module
 * turns it into `document.title` (WCAG 2.4.2 Page Titled), keeps it in sync
 * when the locale switches, and moves focus to the shell's `<main id="main">`
 * after in-app navigations (unless focus is already inside main, e.g. a dialog
 * owns it, or the navigation targets a `#hash` anchor).
 *
 * The very first navigation (opening a URL directly) deliberately leaves focus
 * alone: the user has not interacted with an in-app nav link yet.
 */
const APP_NAME = "DigiLegacy";

export function routeTitle(titleKey: string | undefined): string {
  const page = titleKey ? t(titleKey) : "";
  return page ? `${page} · ${APP_NAME}` : APP_NAME;
}

export function applyRouteTitle(route: Pick<RouteLocationNormalized, "meta"> | undefined): void {
  if (typeof document === "undefined") return;
  document.title = routeTitle(route?.meta?.titleKey);
}

export function installRouteA11y(router: Router): () => void {
  let navigations = 0;

  const stopNavigation = router.afterEach(async (to) => {
    navigations += 1;
    applyRouteTitle(to);
    if (navigations <= 1 || to.hash) return;
    await nextTick();
    if (typeof document === "undefined") return;
    const main = document.getElementById("main");
    if (!main) return;
    const active = document.activeElement;
    if (active === main || (active instanceof HTMLElement && main.contains(active))) return;
    main.focus({ preventScroll: true });
  });

  const stopLocale = watch(locale, () => {
    applyRouteTitle(router.currentRoute.value);
  });

  return () => {
    stopNavigation();
    stopLocale();
  };
}
