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

  it("also accepts a query token and preserves unrelated query parameters", () => {
    const replaceState = vi.fn();
    const token = consumeTokenFromLocation(
      { pathname: "/assets", search: "?tab=all&token=query-secret", hash: "" },
      { replaceState },
    );
    expect(token).toBe("query-secret");
    expect(window.sessionStorage.getItem("digilegacy.writeToken")).toBe("query-secret");
    expect(replaceState).toHaveBeenCalledWith(null, "", "/assets?tab=all");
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