import { beforeEach, describe, expect, it, vi } from "vitest";
import { consumeTokenFromLocation } from "./bootstrapToken";

describe("local quick-start token bootstrap", () => {
  beforeEach(() => {
    window.sessionStorage.clear();
  });

  it("stores a fragment token and removes it from the address bar", () => {
    const replaceState = vi.fn();
    const token = consumeTokenFromLocation(
      { pathname: "/overview", search: "", hash: "#token=local-secret" },
      { replaceState },
    );
    expect(token).toBe("local-secret");
    expect(window.sessionStorage.getItem("digilegacy.writeToken")).toBe("local-secret");
    expect(replaceState).toHaveBeenCalledWith(null, "", "/overview");
  });

  it("ignores and scrubs a legacy query token instead of storing it", () => {
    const replaceState = vi.fn();
    const token = consumeTokenFromLocation(
      { pathname: "/assets", search: "?tab=all&token=query-secret", hash: "#section" },
      { replaceState },
    );
    expect(token).toBeNull();
    expect(window.sessionStorage.getItem("digilegacy.writeToken")).toBeNull();
    expect(replaceState).toHaveBeenCalledWith(null, "", "/assets?tab=all#section");
  });

  it("prefers the fragment token and removes any query token alongside it", () => {
    const replaceState = vi.fn();
    const token = consumeTokenFromLocation(
      { pathname: "/overview", search: "?tab=all&token=query-secret", hash: "#token=fragment-secret" },
      { replaceState },
    );
    expect(token).toBe("fragment-secret");
    expect(window.sessionStorage.getItem("digilegacy.writeToken")).toBe("fragment-secret");
    expect(replaceState).toHaveBeenCalledWith(null, "", "/overview?tab=all");
  });

  it("does nothing when no token is present", () => {
    const replaceState = vi.fn();
    const token = consumeTokenFromLocation(
      { pathname: "/overview", search: "?tab=all", hash: "#section" },
      { replaceState },
    );
    expect(token).toBeNull();
    expect(window.sessionStorage.getItem("digilegacy.writeToken")).toBeNull();
    expect(replaceState).not.toHaveBeenCalled();
  });
});