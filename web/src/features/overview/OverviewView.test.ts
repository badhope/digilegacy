import { flushPromises, mount } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createMemoryHistory, createRouter } from "vue-router";
import type { Envelope, Overview } from "@/platform/types";
import { platformClient } from "@/platform/client";
import { clearQueryCache } from "@/platform/queryCache";
import OverviewView from "./OverviewView.vue";

const router = createRouter({
  history: createMemoryHistory(),
  routes: [
    { path: "/overview", name: "overview", component: { template: "<div />" } },
    { path: "/:pathMatch(.*)*", name: "not-found", component: { template: "<div />" } },
  ],
});

describe("OverviewView", () => {
  beforeEach(async () => {
    vi.useFakeTimers();
    await router.push("/overview");
    await router.isReady();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    clearQueryCache();
  });

  it("renders the workspace overview from the mock contract", async () => {
    const wrapper = mount(OverviewView, { global: { plugins: [router] } });
    expect(wrapper.text()).toContain("PLATFORM / OVERVIEW");

    await vi.advanceTimersByTimeAsync(400);
    await flushPromises();

    expect(wrapper.text()).toContain("林家数字遗产");
    expect(wrapper.text()).toContain("已登记资产");
    expect(wrapper.text()).toContain("18");
    expect(wrapper.text()).toContain("62");
    expect(wrapper.text()).toContain("家人演练");
    expect(wrapper.text()).toContain("已完成 1 次，0 次独立走通");
  });

  it("uses a skeleton instead of a full-page spinner while loading", async () => {
    const wrapper = mount(OverviewView, { global: { plugins: [router] } });
    expect(wrapper.findAll(".skeleton").length).toBeGreaterThan(0);
    expect(wrapper.text()).toContain("PLATFORM / OVERVIEW");
  });
  it("points to missing heir emails and a disabled trigger instead of the check-in fallback", async () => {
    clearQueryCache();
    const overview: Overview = {
      workspace: "林家数字遗产",
      completion: 75,
      assetsTotal: 3,
      heirsTotal: 1,
      approvalsPending: 0,
      alerts: 0,
      drillsTotal: 2,
      drillsPassed: 1,
      lastDrillAt: "2026-12-20T10:00:00+08:00",
      triggerEnabled: false,
      heirsMissingEmail: 1,
      modules: [],
      activity: [],
    };
    vi.spyOn(platformClient, "getOverview").mockResolvedValue({
      success: true,
      code: "OK",
      message: "mock",
      data: overview,
      details: null,
      traceId: "test",
    } as Envelope<Overview>);
    const wrapper = mount(OverviewView, { global: { plugins: [router] } });
    await flushPromises();

    const rows = wrapper.findAll(".next-row").map((row) => row.text());
    expect(rows.length).toBe(2);
    expect(rows[0]).toContain("给继承人补上邮箱");
    expect(rows[1]).toContain("启用触发链（DMS）");
    expect(wrapper.text()).not.toContain("完成本季度安全签到");
  });

});
