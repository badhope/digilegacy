import { nextTick } from "vue";
import { createMemoryHistory, createRouter } from "vue-router";
import { afterEach, describe, expect, it, vi } from "vitest";
import { locale, setLocale } from "@/platform/i18n";
import { installRouteA11y, routeTitle } from "./routeA11y";

function makeRouter() {
  return createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: "/", redirect: "/overview" },
      { path: "/overview", name: "overview", component: { template: "<div>Overview</div>" }, meta: { titleKey: "nav.overview" } },
      { path: "/assets", name: "assets", component: { template: "<div>Assets</div>" }, meta: { titleKey: "nav.assets" } },
      { path: "/bare", name: "bare", component: { template: "<div>Bare</div>" } },
    ],
  });
}

function shell(): { main: HTMLElement; nav: HTMLElement } {
  document.body.innerHTML = `<nav><a id="nav-assets" href="#">Assets</a></nav><main id="main" tabindex="-1"></main>`;
  return {
    main: document.getElementById("main") as HTMLElement,
    nav: document.getElementById("nav-assets") as HTMLElement,
  };
}

afterEach(() => {
  document.body.innerHTML = "";
  setLocale("zh-CN");
});

describe("routeA11y", () => {
  it("formats titles from titleKey with a safe fallback", () => {
    setLocale("zh-CN");
    expect(routeTitle("nav.overview")).toBe("总览 · DigiLegacy");
    setLocale("en-US");
    expect(routeTitle("nav.overview")).toBe("Overview · DigiLegacy");
    expect(routeTitle(undefined)).toBe("DigiLegacy");
  });

  it("sets document.title on the first navigation and keeps it in sync with locale", async () => {
    setLocale("zh-CN");
    const router = makeRouter();
    const dispose = installRouteA11y(router);
    await router.push("/overview");
    await router.isReady();
    await nextTick();
    expect(document.title).toBe("总览 · DigiLegacy");

    setLocale("en-US");
    await nextTick();
    expect(document.title).toBe("Overview · DigiLegacy");
    dispose();
  });

  it("moves focus to #main on in-app navigations but not on the first navigation", async () => {
    const { main, nav } = shell();
    nav.focus();
    expect(document.activeElement).toBe(nav);

    vi.spyOn(main, "focus");
    const router = makeRouter();
    const dispose = installRouteA11y(router);
    await router.push("/overview");
    await router.isReady();
    await nextTick();
    expect(document.activeElement).toBe(nav);
    expect(main.focus).not.toHaveBeenCalled();

    await router.push("/assets");
    await nextTick();
    await nextTick();
    expect(document.activeElement).toBe(main);
    expect(main.focus).toHaveBeenCalledWith({ preventScroll: true });
    dispose();
  });

  it("leaves focus alone when it is already inside main or targets a hash anchor", async () => {
    const { main } = shell();
    const inside = document.createElement("button");
    inside.id = "inside";
    main.appendChild(inside);

    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: "/overview", name: "overview", component: { template: "<div>Overview</div>" }, meta: { titleKey: "nav.overview" } },
        { path: "/assets", name: "assets", component: { template: "<div>Assets</div>" }, meta: { titleKey: "nav.assets" } },
      ],
    });
    const dispose = installRouteA11y(router);
    await router.push("/overview");
    await router.isReady();
    await nextTick();

    inside.focus();
    await router.push("/assets");
    await nextTick();
    await nextTick();
    expect(document.activeElement).toBe(inside);

    main.focus();
    const spy = vi.spyOn(main, "focus");
    await router.push("/assets#later");
    await nextTick();
    await nextTick();
    expect(spy).not.toHaveBeenCalled();
    spy.mockRestore();
    dispose();
  });
});
