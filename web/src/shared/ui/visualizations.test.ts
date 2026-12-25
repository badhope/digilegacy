import { mount } from "@vue/test-utils";
import { createMemoryHistory, createRouter } from "vue-router";
import { describe, expect, it } from "vitest";
import BarList from "./BarList.vue";
import JourneyTrack from "./JourneyTrack.vue";
import MeterBar from "./MeterBar.vue";
import ProgressRing from "./ProgressRing.vue";
import SparkBars from "./SparkBars.vue";
import StackedBar from "./StackedBar.vue";
import StatStrip from "./StatStrip.vue";

describe("shared visualization components", () => {
  it("renders a labelled progress ring with clamped value", () => {
    const wrapper = mount(ProgressRing, { props: { value: 140, label: "完成 100%" } });
    expect(wrapper.attributes("role")).toBe("img");
    expect(wrapper.attributes("aria-label")).toBe("完成 100%");
    expect(wrapper.text()).toContain("100%");
  });

  it("keeps StatStrip descriptions inside dd so axe accepts the definition list", () => {
    const wrapper = mount(StatStrip, {
      props: {
        items: [
          { key: "a", label: "在用资产", value: 18, unit: "项", note: "全部资产" },
          { key: "b", label: "类型", value: 7, tone: "accent" },
        ],
      },
    });
    expect(wrapper.findAll("dt")).toHaveLength(2);
    const dd = wrapper.findAll("dd")[0];
    expect(dd.text()).toContain("18");
    expect(dd.find(".stat-note").text()).toBe("全部资产");
    expect(wrapper.find("dl > p").exists()).toBe(false);
  });

  it("emits select and exposes aria-pressed on interactive bars", async () => {
    const wrapper = mount(BarList, {
      props: {
        ariaLabel: "资产构成",
        interactive: true,
        activeKey: "account",
        items: [
          { key: "account", label: "账户", value: 6 },
          { key: "file", label: "文件", value: 4 },
        ],
      },
    });
    const buttons = wrapper.findAll("button.bar-row");
    expect(buttons).toHaveLength(2);
    expect(buttons[0].attributes("aria-pressed")).toBe("true");
    await buttons[1].trigger("click");
    expect(wrapper.emitted("select")?.[0]).toEqual(["file"]);
  });

  it("renders stacked segments with counts in the legend", () => {
    const wrapper = mount(StackedBar, {
      props: {
        ariaLabel: "可信度构成",
        segments: [
          { key: "ok", label: "已核实", value: 3, tone: "accent" },
          { key: "todo", label: "待核实", value: 1, tone: "amber" },
        ],
      },
    });
    expect(wrapper.attributes("aria-label") ?? wrapper.find("[role='img']").attributes("aria-label")).toBe("可信度构成");
    expect(wrapper.findAll(".stacked-seg")).toHaveLength(2);
    expect(wrapper.find(".stacked-legend").text()).toContain("待核实");
    expect(wrapper.find(".stacked-legend").text()).toContain("1");
  });

  it("renders journey steps and turns routed steps into links", async () => {
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: "/planning", component: { template: "<div />" } },
        { path: "/deliverables", component: { template: "<div />" } },
      ],
    });
    await router.push("/planning");
    await router.isReady();
    const wrapper = mount(JourneyTrack, {
      global: { plugins: [router] },
      props: {
        ariaLabel: "释放流程",
        steps: [
          { key: "a", label: "启用签到", note: "已完成", state: "done" },
          { key: "b", label: "家人领取", state: "active", to: "/deliverables" },
        ],
      },
    });
    expect(wrapper.find("ol").attributes("aria-label")).toBe("释放流程");
    expect(wrapper.find("a.journey-step").attributes("href")).toBe("/deliverables");
    expect(wrapper.findAll(".journey-step")).toHaveLength(2);
  });

  it("renders spark bars with axis labels and values", () => {
    const wrapper = mount(SparkBars, {
      props: {
        ariaLabel: "近 14 天 Token",
        startLabel: "14 天前",
        endLabel: "今天",
        items: [
          { key: "d1", label: "11-19", value: 100, display: "100" },
          { key: "d2", label: "11-20", value: 0, display: "0" },
        ],
      },
    });
    expect(wrapper.find(".spark-bars").attributes("aria-label")).toBe("近 14 天 Token");
    expect(wrapper.text()).toContain("14 天前");
    expect(wrapper.text()).toContain("今天");
    expect(wrapper.findAll(".spark-bar")).toHaveLength(2);
  });

  it("exposes progressbar semantics on MeterBar", () => {
    const wrapper = mount(MeterBar, {
      props: { value: 3, max: 6, segments: 6, ariaLabel: "进度 3 / 6" },
    });
    expect(wrapper.attributes("role")).toBe("progressbar");
    expect(wrapper.attributes("aria-valuenow")).toBe("3");
    expect(wrapper.attributes("aria-valuemax")).toBe("6");
    expect(wrapper.findAll(".meter-segment.is-on")).toHaveLength(3);
  });
});
