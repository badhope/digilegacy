import { describe, expect, it } from "vitest";
import { platformClient } from "./client";

describe("mock attachments and checkpoints", () => {
  it("round-trips an encrypted attachment through list, content and delete", async () => {
    const initial = await platformClient.listAttachments("ast_01");
    expect(initial.success).toBe(true);
    expect(initial.data?.total).toBe(1);

    const contentBase64 = btoa("recovery note");
    const created = await platformClient.createAttachment({
      assetId: "ast_01",
      name: "recovery.txt",
      mime: "text/plain",
      contentBase64,
    });
    expect(created.success).toBe(true);
    expect(created.data?.name).toBe("recovery.txt");

    const listed = await platformClient.listAttachments("ast_01");
    expect(listed.data?.total).toBe(2);
    const content = await platformClient.getAttachment(created.data!.id);
    expect(content.data?.contentBase64).toBe(contentBase64);

    const removed = await platformClient.deleteAttachment(created.data!.id);
    expect(removed.data?.deleted).toBe(true);
    expect((await platformClient.listAttachments("ast_01")).data?.total).toBe(1);
  });

  it("creates, verifies, restores and exports a checkpoint", async () => {
    const before = await platformClient.listCheckpoints();
    expect(before.success).toBe(true);
    const count = before.data?.total ?? 0;

    const created = await platformClient.createCheckpoint("升级前");
    expect(created.data?.label).toBe("升级前");
    expect((await platformClient.listCheckpoints()).data?.total).toBe(count + 1);

    const verified = await platformClient.verifyCheckpoint(created.data!.id);
    expect(verified.data?.verified).toBe(true);
    const restored = await platformClient.restoreCheckpoint(created.data!.id);
    expect(restored.data?.scheduled).toBe(true);
    expect(restored.data?.restartRequired).toBe(true);
    const exported = await platformClient.exportCheckpoint(created.data!.id);
    expect(exported.data?.fileName).toContain(created.data!.id);
    expect(exported.data?.databaseBase64).toBeTruthy();
  });
});
