import { flushPromises, mount } from "@vue/test-utils";
import { createMemoryHistory, createRouter } from "vue-router";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Envelope, RunDetail } from "@/platform/types";
import { platformClient } from "@/platform/client";
import RunStartView from "./RunStartView.vue";

function envelope<T>(data: T): Envelope<T> {
  return { success: true, code: "OK", message: "mock", data, details: null, traceId: "test" };
}

function router() {
  return createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: "/automation", name: "automation", component: { template: "<div />" } },
      { path: "/automation/runs/new", name: "run-new", component: { template: "<div />" } },
      { path: "/automation/runs/:id", name: "run-detail", component: { template: "<div />" } },
      { path: "/:pathMatch(.*)*", name: "not-found", component: { template: "<div />" } },
    ],
  });
}

async function mountView() {
  const testRouter = router();
  await testRouter.push("/automation/runs/new");
  await testRouter.isReady();
  return mount(RunStartView, { global: { plugins: [testRouter] } });
}

describe("RunStartView", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("fills task and steps from a quick template and submits them", async () => {
    const startRun = vi
      .spyOn(platformClient, "startRun")
      .mockResolvedValue(envelope({ id: 7, status: "done" } as unknown as RunDetail));
    const wrapper = await mountView();

    const chips = wrapper.findAll(".run-preset-chip");
    expect(chips).toHaveLength(4);
    await chips[1].trigger("click");

    expect((wrapper.find(".run-form input").element as HTMLInputElement).value).toBe("盘点资产清单");
    expect((wrapper.find("textarea").element as HTMLTextAreaElement).value).toContain('"assets.list"');
    expect(wrapper.find(".run-step-preview").text()).toContain("assets.list");

    await wrapper.find(".run-actions .app-button").trigger("click");
    await flushPromises();

    expect(startRun).toHaveBeenCalledWith("盘点资产清单", [{ tool: "assets.list", args: {} }], 20, 5, "");
  });

  it("formats steps JSON and reports invalid JSON", async () => {
    const wrapper = await mountView();
    const textarea = wrapper.find("textarea");

    await textarea.setValue('[{ "tool": "overview.get", "args": {} }, { "tool": "plan.get", "args": {} }]');
    expect(wrapper.find(".run-step-preview").text()).toContain("overview.get → plan.get");
    await wrapper.find(".run-format-btn").trigger("click");
    expect((textarea.element as HTMLTextAreaElement).value.split("\n").length).toBeGreaterThan(3);

    await textarea.setValue('[{"tool": "overview.get"');
    await wrapper.find(".run-format-btn").trigger("click");
    expect(wrapper.find(".run-error").text()).toContain("JSON 格式不正确");
  });
});
