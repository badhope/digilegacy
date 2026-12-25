import { afterEach, describe, expect, it } from "vitest";
import { platformClient } from "./client";
import { clearQueryCache } from "./queryCache";

describe("demo mode mock overlay", () => {
  afterEach(() => {
    clearQueryCache();
  });

  it("walks from sample family to checkup approval and family handoff", async () => {
    const initial = await platformClient.getDemo();
    expect(initial.success).toBe(true);
    expect(initial.data?.demoMode).toBe(false);

    const loaded = await platformClient.loadDemo();
    expect(loaded.success).toBe(true);
    expect(loaded.data?.sampleAssets).toBe(6);
    expect(loaded.data?.holderName).toBe("林建国");

    const before = await platformClient.handoffCheckup();
    expect(before.success).toBe(true);
    expect(before.data?.score).toBe(73);
    expect(before.data?.fixSteps.length).toBe(1);

    const steps = (before.data?.fixSteps ?? []).map((step) => ({ tool: step.tool, args: step.args }));
    const run = await platformClient.startRun("修复交接体检发现的问题", steps, 20, 2);
    expect(run.success).toBe(true);
    expect(run.data?.status).toBe("waiting_approval");
    const approvals = await platformClient.listApprovals({ status: "pending" });
    const approval = approvals.data?.items.find((item) => item.runId === run.data?.id);
    expect(approval?.id).toBe("apr_fix_mock");
    expect(approval?.diff).toContain("林晓梅");

    const decided = await platformClient.decideApproval("apr_fix_mock", "approve", "演示审批");
    expect(decided.success).toBe(true);
    expect(decided.data?.status).toBe("approved");

    const after = await platformClient.handoffCheckup();
    expect(after.data?.score).toBe(81);
    expect(after.data?.fixSteps.length).toBe(0);

    const triggered = await platformClient.triggerDemo();
    expect(triggered.success).toBe(true);
    expect(triggered.data?.familyPath).toBe("/family/demo-family-token");
    expect(triggered.data?.events).toBe(4);

    const reset = await platformClient.resetDemo();
    expect(reset.success).toBe(true);
    expect(reset.data?.triggered).toBe(false);
    expect(reset.data?.familyPath).toBe("");
  });
});
