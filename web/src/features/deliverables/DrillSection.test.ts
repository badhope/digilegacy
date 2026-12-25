import { RouterLinkStub, flushPromises, mount } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DrillPage, DrillRun, Envelope } from "@/platform/types";
import { platformClient } from "@/platform/client";
import { clearQueryCache } from "@/platform/queryCache";
import DrillSection from "./DrillSection.vue";

function envelope<T>(data: T): Envelope<T> {
  return { success: true, code: "OK", message: "mock", data, details: null, traceId: "test" };
}

function run(overrides: Partial<DrillRun>): DrillRun {
  return {
    id: "drill_test",
    startedAt: "2026-11-18T10:00:00+08:00",
    finishedAt: "2026-11-18T10:12:00+08:00",
    result: "partial",
    scenario: "general",
    platformCount: 6,
    checkCount: 6,
    blockerCount: 1,
    checks: [],
    blockers: "",
    suggestions: "",
    durationSeconds: 720,
    planComplete: true,
    locale: "zh-CN",
    createdAt: "2026-11-18T10:12:00+08:00",
    ...overrides,
  };
}

describe("DrillSection", () => {
  beforeEach(() => {
    clearQueryCache();
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.restoreAllMocks();
    clearQueryCache();
    vi.useRealTimers();
  });

  it("loads drill history and compares blockers with the previous run", async () => {
    vi.spyOn(platformClient, "listDrills").mockResolvedValue(
      envelope<DrillPage>({
        items: [
          run({ id: "drill_new", blockerCount: 1, blockers: "材料清单不够具体" }),
          run({ id: "drill_old", blockerCount: 3, finishedAt: "2026-11-10T10:00:00+08:00" }),
        ],
        total: 2,
      }),
    );
    const wrapper = mount(DrillSection, { global: { stubs: { RouterLink: RouterLinkStub } } });
    await flushPromises();

    expect(wrapper.text()).toContain("演练历史");
    expect(wrapper.text()).toContain("比上次少 2 个卡点");
    expect(wrapper.text()).toContain("材料清单不够具体");
    expect(wrapper.text()).toContain("共 2 次");
  });

  it("keeps save disabled until all six questions are answered, then submits them", async () => {
    vi.spyOn(platformClient, "listDrills").mockResolvedValue(envelope<DrillPage>({ items: [], total: 0 }));
    const record = vi.spyOn(platformClient, "recordDrill").mockResolvedValue(
      envelope(run({ id: "drill_saved", result: "passed", blockerCount: 0 })),
    );
    const wrapper = mount(DrillSection, { global: { stubs: { RouterLink: RouterLinkStub } } });
    await flushPromises();
    expect(wrapper.text()).toContain("还没有演练记录");

    await wrapper.find(".drill-head button").trigger("click");
    const scenes = wrapper.findAll(".drill-scene");
    expect(scenes.length).toBe(4);
    expect(scenes[0].classes()).toContain("active");
    await scenes[1].trigger("click");
    expect(wrapper.text()).toContain("爸爸住院急用钱");
    expect(wrapper.text()).toContain("哪笔存款或账户能最快用上");
    const questions = wrapper.findAll(".drill-question");
    expect(questions.length).toBe(6);
    const save = wrapper.findAll(".drill-actions button")[0];
    expect(save.attributes("disabled")).toBeDefined();

    for (const question of questions) {
      await question.findAll(".drill-choice")[1].trigger("click");
    }
    expect(wrapper.text()).toContain("已回答 6 / 6");
    for (const question of questions) {
      await question.findAll(".drill-choice")[0].trigger("click");
    }

    await save.trigger("click");
    await flushPromises();
    expect(record).toHaveBeenCalledTimes(1);
    const payload = record.mock.calls[0][0];
    expect(payload.checks).toHaveLength(6);
    expect(payload.checks.every((check) => check.ok)).toBe(true);
    expect(payload.locale).toBe("zh-CN");
    expect(payload.scenario).toBe("hospital");
    expect(wrapper.text()).toContain("独立走通");
    expect(wrapper.text()).toContain("共 1 次");
  });

  it("surfaces a write error and keeps the form open", async () => {
    vi.spyOn(platformClient, "listDrills").mockResolvedValue(envelope<DrillPage>({ items: [], total: 0 }));
    vi.spyOn(platformClient, "recordDrill").mockResolvedValue({
      success: false,
      code: "UNAUTHORIZED",
      message: "缺少写令牌",
      data: null as never,
      details: null,
      traceId: "test",
    });
    const wrapper = mount(DrillSection, { global: { stubs: { RouterLink: RouterLinkStub } } });
    await flushPromises();
    await wrapper.find(".drill-head button").trigger("click");
    for (const question of wrapper.findAll(".drill-question")) {
      await question.findAll(".drill-choice")[0].trigger("click");
    }
    await wrapper.findAll(".drill-actions button")[0].trigger("click");
    await flushPromises();

    expect(wrapper.text()).toContain("缺少写令牌");
    expect(wrapper.find(".drill-panel").exists()).toBe(true);
  });
});
