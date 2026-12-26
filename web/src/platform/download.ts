/**
 * Shared browser download helper.
 *
 * In a normal browser this clicks a temporary anchor (the behaviour every
 * feature already relied on). Inside the DigiLegacy Android WebView the page
 * exposes `window.DigiLegacyAndroid.saveBase64(name, mime, base64)` so blob
 * downloads (offline packs, action sheets, backup JSON, attachments) are saved
 * to the phone's Downloads folder instead of being silently ignored by WebView.
 */

export interface AndroidDownloadBridge {
  saveBase64(name: string, mime: string, base64: string): void;
}

declare global {
  interface Window {
    DigiLegacyAndroid?: AndroidDownloadBridge;
  }
}

export function androidDownloadBridge(): AndroidDownloadBridge | null {
  if (typeof window === "undefined") return null;
  const bridge = window.DigiLegacyAndroid;
  return bridge && typeof bridge.saveBase64 === "function" ? bridge : null;
}

export function arrayBufferToBase64(buffer: ArrayBuffer): string {
  const bytes = new Uint8Array(buffer);
  const chunk = 0x8000;
  let binary = "";
  for (let index = 0; index < bytes.length; index += chunk) {
    binary += String.fromCharCode(...bytes.subarray(index, index + chunk));
  }
  return btoa(binary);
}

/** Returns true when the download was handed to the native Android bridge. */
export function downloadBlobViaAndroid(blob: Blob, fileName: string): boolean {
  const bridge = androidDownloadBridge();
  if (!bridge) return false;
  void blob
    .arrayBuffer()
    .then((buffer) => {
      bridge.saveBase64(fileName, blob.type || "application/octet-stream", arrayBufferToBase64(buffer));
    })
    .catch(() => {
      // A rejected native save leaves the UI usable; the user can retry.
    });
  return true;
}

/** Save a Blob: native Android bridge first when present, otherwise a normal anchor download. */
export function saveBlob(blob: Blob, fileName: string): void {
  if (downloadBlobViaAndroid(blob, fileName)) return;
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = fileName;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1500);
}

/** Save UTF-8 text (HTML/JSON) through the same bridge-aware path. */
export function saveText(text: string, fileName: string, mime = "text/html;charset=utf-8"): void {
  saveBlob(new Blob([text], { type: mime }), fileName);
}
