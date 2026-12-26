import { afterEach, describe, expect, it, vi } from "vitest";
import { arrayBufferToBase64, saveBlob } from "./download";

afterEach(() => {
  delete window.DigiLegacyAndroid;
  vi.restoreAllMocks();
});

describe("shared download helper", () => {
  it("encodes binary data as base64", () => {
    const bytes = new Uint8Array([0, 1, 2, 251, 255]);
    expect(arrayBufferToBase64(bytes.buffer)).toBe("AAEC+/8=");
  });

  it("hands blobs to the Android bridge when present", async () => {
    const saveBase64 = vi.fn();
    window.DigiLegacyAndroid = { saveBase64 };
    const createUrl = vi.spyOn(URL, "createObjectURL");
    saveBlob(new Blob(["hello"], { type: "text/plain" }), "a.txt");
    await vi.waitFor(() => expect(saveBase64).toHaveBeenCalledTimes(1));
    expect(saveBase64).toHaveBeenCalledWith("a.txt", "text/plain", "aGVsbG8=");
    expect(createUrl).not.toHaveBeenCalled();
  });

  it("keeps the normal anchor download outside Android", () => {
    const createUrl = vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:test");
    const revoke = vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => {});
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
    saveBlob(new Blob(["x"]), "b.txt");
    expect(createUrl).toHaveBeenCalledTimes(1);
    expect(click).toHaveBeenCalledTimes(1);
    expect(revoke).not.toHaveBeenCalled();
  });
});
