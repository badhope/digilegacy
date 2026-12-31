import { flushPromises, mount } from "@vue/test-utils";
import { nextTick } from "vue";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import LockScreen from "./LockScreen.vue";
import { ui } from "@/platform/ui";

const unlockVault = vi.hoisted(() => vi.fn());
const recoverVault = vi.hoisted(() => vi.fn());
const recoverVaultWithShares = vi.hoisted(() => vi.fn());
const initVault = vi.hoisted(() => vi.fn());
vi.mock("@/platform/securityUnlock", () => ({ unlockVault }));
vi.mock("@/platform/securityRecover", () => ({ recoverVault }));
vi.mock("@/platform/securitySharesRecover", () => ({ recoverVaultWithShares }));
vi.mock("@/platform/securityInit", () => ({ initVault }));

async function submit(password: string) {
  const input = document.body.querySelector<HTMLInputElement>("input[type=password]");
  expect(input).not.toBeNull();
  input!.value = password;
  input!.dispatchEvent(new Event("input"));
  await nextTick();
  document.body.querySelector("form")!.dispatchEvent(new Event("submit"));
  await flushPromises();
}

let wrapper: ReturnType<typeof mount> | null = null;

beforeEach(() => {
  ui.locked = true;
  ui.securityReady = true;
  ui.securityConfigured = true;
  ui.setupRequired = false;
  sessionStorage.clear();
  unlockVault.mockReset();
  recoverVault.mockReset();
  recoverVaultWithShares.mockReset();
  initVault.mockReset();
  document.body.innerHTML = "";
});

afterEach(() => {
  wrapper?.unmount();
  wrapper = null;
  document.body.innerHTML = "";
});

describe("LockScreen", () => {
  it("stays locked and explains a wrong password", async () => {
    unlockVault.mockResolvedValue({ success: false, code: "INVALID_ARGS", message: "主密码不正确" });
    wrapper = mount(LockScreen, { attachTo: document.body });
    await submit("wrong-password");
    expect(ui.locked).toBe(true);
    expect(document.body.textContent).toContain("主密码不正确");
    expect(unlockVault).toHaveBeenCalledWith("wrong-password");
    expect(document.activeElement).toBe(document.body.querySelector("input[type=password]"));
  });

  it("unlocks with a recovery code after the server accepts it", async () => {
    recoverVault.mockResolvedValue({ success: true, code: "OK", data: { locked: false } });
    wrapper = mount(LockScreen, { attachTo: document.body });
    document.body.querySelector<HTMLButtonElement>(".lock-switch")!.click();
    await nextTick();
    const input = document.body.querySelector<HTMLInputElement>("input[type=text]");
    expect(input).not.toBeNull();
    input!.value = "PTVC-L2HC-6EAH-LTY3-VJBS-Y6ZM";
    input!.dispatchEvent(new Event("input"));
    await nextTick();
    document.body.querySelector("form")!.dispatchEvent(new Event("submit"));
    await flushPromises();
    expect(recoverVault).toHaveBeenCalledWith("PTVC-L2HC-6EAH-LTY3-VJBS-Y6ZM");
    expect(unlockVault).not.toHaveBeenCalled();
    expect(ui.locked).toBe(false);
  });

  it("unlocks with recovery shares entered on the lock screen", async () => {
    recoverVaultWithShares.mockResolvedValue({ success: true, code: "OK", data: { locked: false } });
    wrapper = mount(LockScreen, { attachTo: document.body });
    const sharesButton = Array.from(document.body.querySelectorAll<HTMLButtonElement>(".lock-switch")).find(
      (button) => button.textContent?.includes("使用恢复份额"),
    )!;
    sharesButton.click();
    await nextTick();
    const textarea = document.body.querySelector<HTMLTextAreaElement>("textarea")!;
    expect(textarea).not.toBeNull();
    const codes = [
      "DGL1-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA",
      "DGL1-BBBB-BBBB-BBBB-BBBB-BBBB-BBBB-BBBB",
      "DGL1-CCCC-CCCC-CCCC-CCCC-CCCC-CCCC-CCCC",
    ];
    textarea.value = codes.join("\n");
    textarea.dispatchEvent(new Event("input"));
    await nextTick();
    document.body.querySelector("form")!.dispatchEvent(new Event("submit"));
    await flushPromises();
    expect(recoverVaultWithShares).toHaveBeenCalledWith(codes, "");
    expect(unlockVault).not.toHaveBeenCalled();
    expect(ui.locked).toBe(false);
  });

  it("refuses to submit fewer than two share codes", async () => {
    wrapper = mount(LockScreen, { attachTo: document.body });
    const sharesButton = Array.from(document.body.querySelectorAll<HTMLButtonElement>(".lock-switch")).find(
      (button) => button.textContent?.includes("使用恢复份额"),
    )!;
    sharesButton.click();
    await nextTick();
    const textarea = document.body.querySelector<HTMLTextAreaElement>("textarea")!;
    textarea.value = "DGL1-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA-AAAA";
    textarea.dispatchEvent(new Event("input"));
    await nextTick();
    document.body.querySelector("form")!.dispatchEvent(new Event("submit"));
    await flushPromises();
    expect(recoverVaultWithShares).not.toHaveBeenCalled();
    expect(ui.locked).toBe(true);
    expect(document.body.textContent).toContain("请至少输入 2 份份额码");
  });

  it("shows a rate-limit message and stays locked", async () => {
    unlockVault.mockResolvedValue({ success: false, code: "RATE_LIMITED", message: "too many" });
    wrapper = mount(LockScreen, { attachTo: document.body });
    await submit("wrong-password");
    expect(ui.locked).toBe(true);
    expect(document.body.textContent).toContain("尝试次数过多");
  });

  it("walks a fresh install through master password and one-time recovery code", async () => {
    ui.locked = false;
    ui.securityConfigured = false;
    ui.setupRequired = true;
    initVault.mockResolvedValue({
      success: true,
      code: "OK",
      message: "ok",
      data: {
        configured: true,
        locked: false,
        recoveryConfigured: true,
        keySource: "passphrase",
        lastBackupAt: "",
        recoveryCode: "ABCD-EFGH-IJKL-MNOP-QRST-UVWX",
      },
    });
    wrapper = mount(LockScreen, { attachTo: document.body });
    expect(document.body.textContent).toContain("首次使用，先给保险库设一把锁");
    const inputs = Array.from(document.body.querySelectorAll<HTMLInputElement>("input[type=password]"));
    expect(inputs.length).toBe(2);
    inputs[0]!.value = "correct horse battery";
    inputs[0]!.dispatchEvent(new Event("input"));
    inputs[1]!.value = "correct horse battery";
    inputs[1]!.dispatchEvent(new Event("input"));
    await nextTick();
    document.body.querySelector("form")!.dispatchEvent(new Event("submit"));
    await flushPromises();
    expect(initVault).toHaveBeenCalledWith("correct horse battery");
    expect(document.body.textContent).toContain("ABCD-EFGH-IJKL-MNOP-QRST-UVWX");
    expect(document.body.textContent).toContain("请立刻保存恢复码");
    expect(ui.securityConfigured).toBe(false);
    const checkbox = document.body.querySelector<HTMLInputElement>(".vault-saved-check input")!;
    checkbox.click();
    await nextTick();
    const finish = Array.from(document.body.querySelectorAll<HTMLButtonElement>("button")).find((button) =>
      button.textContent?.includes("完成，进入控制台"),
    )!;
    expect(finish.disabled).toBe(false);
    finish.click();
    await flushPromises();
    expect(ui.securityConfigured).toBe(true);
    expect(ui.setupRequired).toBe(false);
    expect(ui.locked).toBe(false);
  });

  it("rejects mismatched setup passwords before calling the API and can be skipped", async () => {
    ui.locked = false;
    ui.securityConfigured = false;
    ui.setupRequired = true;
    wrapper = mount(LockScreen, { attachTo: document.body });
    const inputs = Array.from(document.body.querySelectorAll<HTMLInputElement>("input[type=password]"));
    inputs[0]!.value = "correct horse battery";
    inputs[0]!.dispatchEvent(new Event("input"));
    inputs[1]!.value = "something else";
    inputs[1]!.dispatchEvent(new Event("input"));
    await nextTick();
    document.body.querySelector("form")!.dispatchEvent(new Event("submit"));
    await flushPromises();
    expect(initVault).not.toHaveBeenCalled();
    expect(document.body.textContent).toContain("两次输入的主密码不一致");
    document.body.querySelector<HTMLButtonElement>(".vault-skip")!.click();
    await flushPromises();
    expect(ui.setupRequired).toBe(false);
    expect(sessionStorage.getItem("digilegacy.setupSkipped")).toBe("1");
  });

  it("only unlocks after the server accepts the password and moves focus to main", async () => {
    unlockVault.mockResolvedValue({ success: true, code: "OK", data: { locked: false } });
    const opener = document.createElement("button");
    const main = document.createElement("main");
    main.id = "main";
    main.tabIndex = -1;
    document.body.append(opener, main);
    opener.focus();
    wrapper = mount(LockScreen, { attachTo: document.body });
    await submit("correct horse battery");
    expect(ui.locked).toBe(false);
    await nextTick();
    expect(document.activeElement).toBe(main);
  });
});
