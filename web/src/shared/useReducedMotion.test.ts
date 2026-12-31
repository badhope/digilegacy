import { createApp, h, nextTick } from "vue";
import { afterEach, describe, expect, it } from "vitest";
import { useReducedMotion } from "./useReducedMotion";

type Listener = (event: MediaQueryListEvent) => void;

function stubMatchMedia(initial: boolean) {
  const listeners = new Set<Listener>();
  const mql = {
    matches: initial,
    media: "(prefers-reduced-motion: reduce)",
    addEventListener: (_type: string, listener: Listener) => listeners.add(listener),
    removeEventListener: (_type: string, listener: Listener) => listeners.delete(listener),
  };
  const original = window.matchMedia;
  const queries: string[] = [];
  window.matchMedia = ((query: string) => {
    queries.push(query);
    return mql as unknown as MediaQueryList;
  }) as typeof window.matchMedia;
  return {
    queries,
    listeners,
    emit(matches: boolean) {
      mql.matches = matches;
      for (const listener of [...listeners]) listener({ matches } as MediaQueryListEvent);
    },
    restore() {
      window.matchMedia = original;
    },
  };
}

const mounted: Array<{ unmount: () => void; host: HTMLElement }> = [];

function mountProbe() {
  const host = document.createElement("div");
  document.body.appendChild(host);
  const app = createApp({
    setup() {
      const reduced = useReducedMotion();
      return () => h("span", reduced.value ? "reduce" : "no-preference");
    },
  });
  app.mount(host);
  const probe = { host, unmount: () => app.unmount() };
  mounted.push(probe);
  return probe;
}

afterEach(() => {
  for (const probe of mounted.splice(0)) {
    probe.unmount();
    probe.host.remove();
  }
});

describe("useReducedMotion", () => {
  it("returns false when matchMedia is unavailable", () => {
    const original = window.matchMedia;
    (window as unknown as { matchMedia?: unknown }).matchMedia = undefined;
    try {
      const probe = mountProbe();
      expect(probe.host.textContent).toBe("no-preference");
    } finally {
      window.matchMedia = original;
    }
  });

  it("reads the initial media-query value on mount", () => {
    const media = stubMatchMedia(true);
    try {
      const probe = mountProbe();
      expect(probe.host.textContent).toBe("reduce");
      expect(media.queries).toContain("(prefers-reduced-motion: reduce)");
    } finally {
      media.restore();
    }
  });

  it("tracks OS-level changes both ways and removes its listener on unmount", async () => {
    const media = stubMatchMedia(false);
    try {
      const probe = mountProbe();
      expect(probe.host.textContent).toBe("no-preference");
      expect(media.listeners.size).toBe(1);

      media.emit(true);
      await nextTick();
      expect(probe.host.textContent).toBe("reduce");

      media.emit(false);
      await nextTick();
      expect(probe.host.textContent).toBe("no-preference");

      probe.unmount();
      expect(media.listeners.size).toBe(0);
    } finally {
      media.restore();
    }
  });
});
