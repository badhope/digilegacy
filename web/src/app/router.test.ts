import { describe, expect, it } from "vitest";
import { router } from "./router";

describe("router contract", () => {
  it("keeps the five primary entrances reachable", () => {
    expect(router.resolve("/overview").name).toBe("overview");
    expect(router.resolve("/quick-check").name).toBe("quick-check");
    expect(router.resolve("/first-day").name).toBe("first-day");
    expect(router.resolve("/procedures").name).toBe("procedures");
    expect(router.resolve("/assets").name).toBe("assets");
    expect(router.resolve("/policies").name).toBe("policies");
    expect(router.resolve("/planning").name).toBe("planning");
    expect(router.resolve("/deliverables").name).toBe("deliverables");
    expect(router.resolve("/automation").name).toBe("automation");
  });

  it("keeps settings as a global tool route, not a primary entrance", () => {
    expect(router.resolve("/settings").name).toBe("settings");
    expect(router.resolve("/settings/security").name).toBe("settings");
  });

  it("sends retired routes to not-found instead of redirecting", () => {
    for (const path of [
      "/settings/workspace",
      "/settings/appearance",
      "/settings/about",
      "/settings/data",
      "/settings/audit",
      "/automation/tools",
      "/automation/approvals",
    ]) {
      expect(router.resolve(path).name, path).toBe("not-found");
    }
  });

  it("resolves implemented detail routes", () => {
    expect(router.resolve("/assets/discover").name).toBe("asset-discover");
    expect(router.resolve("/assets/ast_01").name).toBe("asset-detail");
    expect(router.resolve("/automation/runs/run_01").name).toBe("run-detail");
  });
});
