export const WRITE_TOKEN_KEY = "digilegacy.writeToken";

function persistWriteToken(token: string): void {
  if (typeof window === "undefined") return;
  if (token) {
    window.sessionStorage.setItem(WRITE_TOKEN_KEY, token);
  } else {
    window.sessionStorage.removeItem(WRITE_TOKEN_KEY);
  }
}

/**
 * Local quick-start entries (`digilegacy-start`) open the console with
 * `#token=<write token>`. The fragment never reaches the server, and we remove
 * it from the address bar immediately after keeping it in sessionStorage.
 * Called from `main.ts` before Vue Router reads the initial location.
 */
export function consumeTokenFromLocation(
  locationLike?: Pick<Location, "hash" | "search" | "pathname">,
  historyLike?: Pick<History, "replaceState">,
): string | null {
  if (!locationLike) {
    if (typeof window === "undefined") return null;
    locationLike = window.location;
  }
  if (!historyLike) {
    if (typeof window === "undefined") return null;
    historyLike = window.history;
  }
  const rawHash = locationLike.hash.startsWith("#") ? locationLike.hash.slice(1) : "";
  const rawSearch = locationLike.search.startsWith("?") ? locationLike.search.slice(1) : "";
  const hashParams = new URLSearchParams(rawHash.includes("=") ? rawHash : "");
  const searchParams = new URLSearchParams(rawSearch);
  const token = (hashParams.get("token") ?? "").trim();
  if (!token) {
    // A `?token=` query is never trusted: it leaks via request logs, history
    // and referrers before the page can scrub it. Drop it defensively.
    if (searchParams.has("token")) {
      searchParams.delete("token");
      const nextSearch = searchParams.toString();
      historyLike.replaceState(
        null,
        "",
        `${locationLike.pathname}${nextSearch ? `?${nextSearch}` : ""}${locationLike.hash}`,
      );
    }
    return null;
  }
  persistWriteToken(token);
  hashParams.delete("token");
  searchParams.delete("token");
  const nextHashParams = hashParams.toString();
  const nextHash = nextHashParams ? `#${nextHashParams}` : rawHash && !rawHash.includes("=") ? `#${rawHash}` : "";
  const nextSearch = searchParams.toString();
  historyLike.replaceState(null, "", `${locationLike.pathname}${nextSearch ? `?${nextSearch}` : ""}${nextHash}`);
  return token;
}

if (typeof window !== "undefined") {
  consumeTokenFromLocation();
}