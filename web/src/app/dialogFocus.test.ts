import { createApp, h, nextTick, ref } from "vue";
import { afterEach, describe, expect, it } from "vitest";
import { useDialogFocus } from "./dialogFocus";

function key(key: string, options: KeyboardEventInit = {}): KeyboardEvent {
  return new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...options });
}

const mounted: Array<{ unmount: () => void; host: HTMLElement }> = [];

function mountDialog(initial: "panel" | "first" = "first") {
  const host = document.createElement("div");
  document.body.appendChild(host);
  const open = ref(true);
  const app = createApp({
    setup() {
      const panel = ref<HTMLElement | null>(null);
      useDialogFocus(open, panel, initial);
      return () =>
        h("div", { id: "panel", ref: panel, tabindex: -1 }, [
          h("button", { id: "first", type: "button" }, "First"),
          h("button", { id: "last", type: "button" }, "Last"),
        ]);
    },
  });
  app.mount(host);
  let unmounted = false;
  const unmount = () => {
    if (unmounted) return;
    unmounted = true;
    app.unmount();
  };
  mounted.push({ host, unmount });
  return { open, host, unmount };
}

afterEach(() => {
  for (const probe of mounted.splice(0)) {
    probe.unmount();
    probe.host.remove();
  }
  document.body.innerHTML = "";
});

describe("dialog focus (focus-trap)", () => {
  it("focuses the first control when opened and restores the opener on close", async () => {
    const opener = document.createElement("button");
    opener.id = "opener";
    document.body.appendChild(opener);
    opener.focus();

    const { open } = mountDialog("first");
    await nextTick();
    await nextTick();
    expect(document.activeElement?.id).toBe("first");

    open.value = false;
    await nextTick();
    await nextTick();
    expect(document.activeElement?.id).toBe("opener");
  });

  it("returns focus to the opener when the dialog unmounts while open", async () => {
    const opener = document.createElement("button");
    opener.id = "opener";
    document.body.appendChild(opener);
    opener.focus();

    const { host, unmount } = mountDialog("first");
    await nextTick();
    await nextTick();
    expect(document.activeElement?.id).toBe("first");

    unmount();
    host.remove();
    expect(document.activeElement?.id).toBe("opener");
  });

  it("wraps Tab from the last control back to the first", async () => {
    mountDialog("first");
    await nextTick();
    await nextTick();
    expect(document.activeElement?.id).toBe("first");
    (document.getElementById("last") as HTMLElement).focus();
    document.dispatchEvent(key("Tab"));
    expect(document.activeElement?.id).toBe("first");
  });
});
