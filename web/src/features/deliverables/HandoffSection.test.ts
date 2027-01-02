import { flushPromises, mount } from "@vue/test-utils";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createMemoryHistory, createRouter } from "vue-router";
import type { Envelope, HandoffPasscodeResult, HandoffRevokeResult, HandoffStatus } from "@/platform/types";
import { platformClient } from "@/platform/client";
import { clearQueryCache } from "@/platform/queryCache";
import HandoffSection from "./HandoffSection.vue";

const router = createRouter({
  history: createMemoryHistory(),
  routes: [
    { path: "/", component: { template: "<div />" } },
    { path: "/planning", component: { template: "<div />" } },
    { path: "/settings", component: { template: "<div />" } },
  ],
});

function envelope<T>(data: T): Envelope<T> {
  return { success: true, code: "OK", message: "mock", data, details: null, traceId: "test" };
}

function status(overrides: Partial<HandoffStatus> = {}): HandoffStatus {
  return {
    released: false,
    triggerEnabled: false,
    heirsWithEmail: 0,
    channelConfigured: false,
    publicBaseUrl: "",
    passcodeEnabled: false,
    links: [],
    ...overrides,
  };
}

function mountSection() {
  return mount(HandoffSection, { global: { plugins: [router] } });
}

describe("HandoffSection", () => {
  beforeEach(() => {
    clearQueryCache();
  });

  afterEach(() => {
    vi.restoreAllMocks();
    clearQueryCache();
  });

  it("shows the readiness checklist while the handoff page is not open yet", async () => {
    vi.spyOn(platformClient, "handoffStatus").mockResolvedValue(envelope(status()));
    const wrapper = mountSection();
    await flushPromises();

    expect(wrapper.text()).toContain("家人领取页");
    expect(wrapper.text()).toContain("尚未触发");
    expect(wrapper.text()).toContain("开启安全签到：到期未签到才会通知家人、进入最终交付");
    expect(wrapper.text()).toContain("至少一位继承人填了邮箱");
    expect(wrapper.text()).toContain("配置通知渠道");
    expect(wrapper.text()).toContain("DIGILEGACY_PUBLIC_URL");
    expect(wrapper.findAll(".handoff-ready-row").length).toBe(4);
    expect(wrapper.findAll(".handoff-ready-row .status-pill.tone-planned").length).toBe(4);

    await wrapper.find(".handoff-fix").trigger("click");
    await flushPromises();
    expect(router.currentRoute.value.path).toBe("/planning");
  });

  it("lists issued links and revokes them only after confirmation", async () => {
    vi.spyOn(platformClient, "handoffStatus").mockResolvedValue(
      envelope(
        status({
          released: true,
          triggerEnabled: true,
          heirsWithEmail: 1,
          channelConfigured: true,
          publicBaseUrl: "https://legacy.example.com",
          links: [
            {
              id: 7,
              triggerEventId: 3,
              createdAt: "2026-12-25T10:00:00+08:00",
              lastUsedAt: "2026-12-25T10:30:00+08:00",
              expiresAt: "2027-01-24T10:30:00+08:00",
              useCount: 2,
              revokedAt: "",
            },
          ],
        }),
      ),
    );
    const revoke = vi
      .spyOn(platformClient, "revokeHandoff")
      .mockResolvedValue(envelope<HandoffRevokeResult>({ revoked: 1, revokedAt: "2026-12-25T18:00:00+08:00" }));
    const wrapper = mountSection();
    await flushPromises();

    expect(wrapper.text()).toContain("已进入最终阶段");
    expect(wrapper.text()).toContain("有效");
    expect(wrapper.text()).toContain("访问次数");
    expect(wrapper.text()).toContain("2");
    expect(wrapper.text()).toContain("最近访问");
    expect(wrapper.text()).toContain("撤销领取链接");

    await wrapper.find(".handoff-revoke button").trigger("click");
    expect(revoke).not.toHaveBeenCalled();
    expect(wrapper.text()).toContain("撤销后");

    await wrapper.findAll(".handoff-actions button")[0].trigger("click");
    await flushPromises();
    expect(revoke).toHaveBeenCalledTimes(1);
    expect(wrapper.text()).toContain("已撤销 1 条链接");
    expect(wrapper.text()).toContain("已撤销");
    expect(wrapper.find(".handoff-revoke").exists()).toBe(false);
  });

  it("sets and clears the family access passcode", async () => {
    vi.spyOn(platformClient, "handoffStatus").mockResolvedValue(envelope(status()));
    const setPasscode = vi
      .spyOn(platformClient, "setHandoffPasscode")
      .mockResolvedValueOnce(envelope<HandoffPasscodeResult>({ passcodeEnabled: true, updatedAt: "2026-12-27T09:30:00+08:00" }))
      .mockResolvedValueOnce(envelope<HandoffPasscodeResult>({ passcodeEnabled: false, updatedAt: "2026-12-27T09:31:00+08:00" }));
    const wrapper = mountSection();
    await flushPromises();

    expect(wrapper.find(".handoff-passcode").exists()).toBe(true);
    expect(wrapper.text()).toContain("家人领取口令");
    expect(wrapper.text()).toContain("当前未设置");

    await wrapper.find("#handoff-passcode-input").setValue("123");
    await wrapper.find(".handoff-passcode-form button").trigger("click");
    expect(setPasscode).not.toHaveBeenCalled();
    expect(wrapper.text()).toContain("请输入 6–12 位数字口令");

    await wrapper.find("#handoff-passcode-input").setValue("246810");
    await wrapper.find(".handoff-passcode-form button").trigger("click");
    await flushPromises();
    expect(setPasscode).toHaveBeenCalledWith("246810");
    expect(wrapper.text()).toContain("已开启");
    expect(wrapper.text()).toContain("口令已设置");

    const buttons = wrapper.findAll(".handoff-passcode-form button");
    await buttons[1].trigger("click");
    await flushPromises();
    expect(setPasscode).toHaveBeenLastCalledWith("");
    expect(wrapper.text()).toContain("当前未设置");
    expect(wrapper.text()).toContain("口令已关闭");
  });

  it("warns when no heir has an email or no channel is configured after release", async () => {
    vi.spyOn(platformClient, "handoffStatus").mockResolvedValue(
      envelope(status({ released: true, triggerEnabled: true })),
    );
    const wrapper = mountSection();
    await flushPromises();

    expect(wrapper.text()).toContain("还没有继承人填写邮箱");
    expect(wrapper.text()).toContain("没有配置通知渠道");
    expect(wrapper.text()).toContain("还没有签发链接");
  });

  it("surfaces a read error with retry", async () => {
    vi.spyOn(platformClient, "handoffStatus").mockResolvedValue({
      success: false,
      code: "INTERNAL",
      message: "读取失败",
      data: null as never,
      details: null,
      traceId: "test",
    });
    const wrapper = mountSection();
    await flushPromises();
    expect(wrapper.text()).toContain("读取失败");
    expect(wrapper.find(".handoff-retry").exists()).toBe(true);
  });

  it("shows the local-only warning and lets the owner download the offline fallback pack", async () => {
    vi.spyOn(platformClient, "handoffStatus").mockResolvedValue(envelope(status()));
    const exportDeliverable = vi.spyOn(platformClient, "exportDeliverable").mockResolvedValue(
      envelope({
        jobId: "job_handoff_1",
        status: "succeeded",
        progress: 1,
        fileName: "digilegacy-handoff.html",
        downloadUrl: "/api/v1/exports/job_handoff_1",
        generatedAt: "2026-12-26T10:00:00+08:00",
        hash: "a".repeat(64),
      }),
    );
    vi.spyOn(platformClient, "exportUrl").mockReturnValue("/api/v1/exports/job_handoff_1");
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    const wrapper = mountSection();
    await flushPromises();

    expect(wrapper.find(".handoff-local-warn").exists()).toBe(true);
    expect(wrapper.text()).toContain("当前是本机模式");
    expect(wrapper.text()).toContain("不依赖这台电脑");

    await wrapper.find(".handoff-offline button").trigger("click");
    await flushPromises();
    expect(exportDeliverable).toHaveBeenCalledWith("handoff", "zh-CN");
    expect(wrapper.text()).toContain("离线交接包已生成");
    expect(wrapper.find(".handoff-offline-link").attributes("href")).toBe("/api/v1/exports/job_handoff_1");
    expect(wrapper.find(".handoff-offline-hash").text()).toContain("a".repeat(64));
  });
});
