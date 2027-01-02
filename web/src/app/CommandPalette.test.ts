import { nextTick } from "vue";
import { flushPromises, mount } from "@vue/test-utils";
import { createMemoryHistory, createRouter } from "vue-router";
import { afterEach, describe, expect, it } from "vitest";
import CommandPalette from "./CommandPalette.vue";
import { ui } from "@/platform/ui";

const routes = [
  { path: "/overview", component: { template: "<div>Overview</div>" } },
  { path: "/quick-check", component: { template: "<div>Check</div>" } },
  { path: "/first-day", component: { template: "<div>First day</div>" } },
  { path: "/procedures", component: { template: "<div>Procedures</div>" } },
  { path: "/policies", component: { template: "<div>Policies</div>" } },
  { path: "/:pathMatch(.*)*", component: { template: "<div>Other</div>" } },
];

afterEach(() => {
  ui.paletteOpen = false;
  ui.agentOpen = false;
  document.body.innerHTML = "";
});

describe("command palette", () => {
  it("lists emergency and reference pages and navigates to them", async () => {
    const router = createRouter({ history: createMemoryHistory(), routes });
    await router.push("/overview");
    await router.isReady();
    ui.paletteOpen = true;
    const wrapper = mount(CommandPalette, { attachTo: document.body, global: { plugins: [router] } });
    await nextTick();
    await flushPromises();

    const rows = [...document.body.querySelectorAll<HTMLButtonElement>(".palette-row")];
    const labels = rows.map((row) => row.textContent || "");
    expect(labels.some((label) => label.includes("/quick-check"))).toBe(true);
    expect(labels.some((label) => label.includes("/first-day"))).toBe(true);
    expect(labels.some((label) => label.includes("/procedures"))).toBe(true);
    expect(labels.some((label) => label.includes("/policies"))).toBe(true);

    const procedures = rows.find((row) => (row.textContent || "").includes("/procedures"));
    procedures!.click();
    await nextTick();
    await flushPromises();
    expect(router.currentRoute.value.path).toBe("/procedures");
    expect(ui.paletteOpen).toBe(false);
    wrapper.unmount();
  });

  it("opens the assistant drawer from the mobile-accessible command palette", async () => {
    const router = createRouter({ history: createMemoryHistory(), routes });
    await router.push("/overview");
    await router.isReady();
    ui.paletteOpen = true;
    ui.agentOpen = false;
    const wrapper = mount(CommandPalette, { attachTo: document.body, global: { plugins: [router] } });
    await nextTick();
    const rows = [...document.body.querySelectorAll<HTMLButtonElement>(".palette-row")];
    const agent = rows.find((row) => (row.textContent || "").includes("打开智能助手"));
    expect(agent).toBeTruthy();
    agent!.click();
    await nextTick();
    expect(ui.agentOpen).toBe(true);
    expect(ui.paletteOpen).toBe(false);
    ui.agentOpen = false;
    wrapper.unmount();
  });

  it("filters utility rows by path or translated label", async () => {
    const router = createRouter({ history: createMemoryHistory(), routes });
    await router.push("/overview");
    await router.isReady();
    ui.paletteOpen = true;
    const wrapper = mount(CommandPalette, { attachTo: document.body, global: { plugins: [router] } });
    await nextTick();
    const input = document.body.querySelector<HTMLInputElement>(".palette-head input");
    input!.value = "procedures";
    input!.dispatchEvent(new Event("input"));
    await nextTick();
    const rows = [...document.body.querySelectorAll<HTMLButtonElement>(".palette-row")].map((row) => row.textContent || "");
    expect(rows).toHaveLength(1);
    expect(rows[0]).toContain("/procedures");
    wrapper.unmount();
  });

  it("moves through rows with ArrowDown/ArrowUp and returns to the search input", async () => {
    const router = createRouter({ history: createMemoryHistory(), routes });
    await router.push("/overview");
    await router.isReady();
    ui.paletteOpen = true;
    const wrapper = mount(CommandPalette, { attachTo: document.body, global: { plugins: [router] } });
    await nextTick();
    await flushPromises();
    const input = document.body.querySelector<HTMLInputElement>(".palette-head input")!;
    expect(document.activeElement).toBe(input);

    window.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true, cancelable: true }));
    const rows = [...document.body.querySelectorAll<HTMLButtonElement>(".palette-row")];
    expect(document.activeElement).toBe(rows[0]);

    window.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true, cancelable: true }));
    expect(document.activeElement).toBe(input);

    window.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true, cancelable: true }));
    expect(document.activeElement).toBe(rows[0]);
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "a", bubbles: true, cancelable: true }));
    await nextTick();
    expect(document.activeElement).toBe(input);
    expect(input.value).toBe("a");
    wrapper.unmount();
  });
});
