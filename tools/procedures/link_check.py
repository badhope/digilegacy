#!/usr/bin/env python3
"""Check official source links in content/procedures/procedures.json.

Read-only network audit for knowledge freshness. A non-2xx/3xx result is
recorded as a warning, not hidden; re-run before each release and when the
nextReviewAt date approaches.
"""
from __future__ import annotations

import argparse
import concurrent.futures
import datetime as dt
import json
import pathlib
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
DEFAULT_INPUT = ROOT / "content/procedures/procedures.json"
UA = "DigiLegacyLinkCheck/1.0 (+https://github.com/badhope/digilegacy)"


def check(url: str) -> dict:
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "text/html,application/xhtml+xml,application/json;q=0.9,*/*;q=0.8"})
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            return {"url": url, "status": resp.status, "reachable": 200 <= resp.status < 400, "finalUrl": resp.geturl(), "error": ""}
    except urllib.error.HTTPError as exc:
        return {"url": url, "status": exc.code, "reachable": 200 <= exc.code < 400, "finalUrl": "", "error": f"HTTP {exc.code}"}
    except Exception as exc:  # network timeout / TLS / DNS
        return {"url": url, "status": 0, "reachable": False, "finalUrl": "", "error": f"{type(exc).__name__}: {exc}"[:180]}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", default=str(DEFAULT_INPUT))
    parser.add_argument("--output", default="")
    args = parser.parse_args()
    cards = json.loads(pathlib.Path(args.input).read_text(encoding="utf-8"))
    urls: list[str] = []
    owners: dict[str, list[str]] = {}
    for card in cards:
        for source in card.get("sources", []):
            url = source["url"]
            if url not in urls:
                urls.append(url)
            owners.setdefault(url, [])
            if card["id"] not in owners[url]:
                owners[url].append(card["id"])
    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
        results = list(pool.map(check, urls))
    for item in results:
        item["cards"] = owners.get(item["url"], [])
    payload = {
        "tool": "tools/procedures/link_check.py",
        "checkedAt": dt.datetime.now().astimezone().isoformat(timespec="seconds"),
        "procedureCount": len(cards),
        "sourceLinkCount": len(urls),
        "reachableCount": sum(1 for r in results if r["reachable"]),
        "unreachableCount": sum(1 for r in results if not r["reachable"]),
        "note": "Network reachability only; it does not prove page content is unchanged. Re-verify content before nextReviewAt.",
        "results": results,
    }
    out = json.dumps(payload, ensure_ascii=False, indent=2) + "\n"
    if args.output:
        pathlib.Path(args.output).write_text(out, encoding="utf-8")
    else:
        print(out)
    return 0 if payload["unreachableCount"] == 0 else 2


if __name__ == "__main__":
    raise SystemExit(main())
