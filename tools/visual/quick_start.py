#!/usr/bin/env python3
"""0.0.42 quick-start check: tokenized local link connects writes, bare link explains how.

Runs against a fresh same-origin server (empty DB) with a token. Verifies that
`#token=…` is consumed into sessionStorage, removed from the address bar, and
that loading the sample family works; also verifies a bare visit shows the
friendly missing-token hint and does not leak a raw Authorization error.
"""
import argparse
import json
import os
from datetime import datetime, timezone
from playwright.sync_api import sync_playwright

DEFAULT_BASE = "http://127.0.0.1:8787"
CHROMIUM = os.environ.get("CHROMIUM_PATH", "/usr/local/bin/chromium")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default=DEFAULT_BASE)
    ap.add_argument("--token", required=True)
    ap.add_argument("--shots-dir", default="/tmp/dg042")
    ap.add_argument("--json-out", default="")
    args = ap.parse_args()
    os.makedirs(args.shots_dir, exist_ok=True)
    errors = []
    result = {"version": "0.0.42", "base": args.base, "capturedAt": datetime.now(timezone.utc).isoformat()}
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=CHROMIUM, headless=True, args=["--no-sandbox"])

        # 1) Bare visit first (empty DB): no token; friendly hint, and a write action explains itself.
        bare = browser.new_context(viewport={"width": 1440, "height": 1000})
        bpage = bare.new_page()
        bpage.goto(f"{args.base}/overview", wait_until="networkidle")
        bpage.wait_for_selector("text=载入样例家庭", timeout=10000)
        result["bareVisit"] = {
            "authHintVisible": bpage.locator(".demo-auth-hint").is_visible(),
            "authHintText": bpage.locator(".demo-auth-hint").inner_text(),
        }
        bpage.get_by_role("button", name="载入样例家庭").click()
        bpage.wait_for_selector(".inline-error", timeout=10000)
        result["bareVisit"]["errorText"] = bpage.locator(".inline-error").first.inner_text()
        result["bareVisit"]["friendlyError"] = (
            "写令牌" in result["bareVisit"]["errorText"]
            and "Authorization" not in result["bareVisit"]["errorText"]
        )
        bpage.screenshot(path=f"{args.shots_dir}/01-bare-visit-hint.png", full_page=True)
        bare.close()

        # 2) Local sign-in link: token goes into sessionStorage, disappears from URL, demo writes work.
        ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
        page = ctx.new_page()
        page.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.goto(f"{args.base}/#token={args.token}", wait_until="networkidle")
        page.wait_for_selector("text=载入样例家庭", timeout=10000)
        result["tokenLink"] = {
            "urlAfterLoad": page.url,
            "tokenRemovedFromUrl": "token=" not in page.url,
            "storedInSession": page.evaluate("sessionStorage.getItem('digilegacy.writeToken')") == args.token,
            "startOwnVisible": page.get_by_role("button", name="从空白开始：登记第一项资产").is_visible(),
            "authHintVisible": page.locator(".demo-auth-hint").count() > 0,
        }
        page.screenshot(path=f"{args.shots_dir}/02-quick-start.png", full_page=True)
        page.get_by_role("button", name="载入样例家庭").click()
        page.wait_for_selector("text=交接健康分", timeout=10000)
        page.wait_for_selector("text=林建国一家", timeout=10000)
        page.wait_for_timeout(400)
        result["tokenLink"]["checkupScore"] = page.locator(".ring-copy strong").first.inner_text()
        page.screenshot(path=f"{args.shots_dir}/03-loaded-with-token.png", full_page=True)
        ctx.close()
        browser.close()

    result["consoleErrors"] = errors[:10]
    result["pass"] = (
        result["tokenLink"]["tokenRemovedFromUrl"]
        and result["tokenLink"]["storedInSession"]
        and result["tokenLink"]["startOwnVisible"]
        and not result["tokenLink"]["authHintVisible"]
        and result["tokenLink"]["checkupScore"] == "81"
        and result["bareVisit"]["authHintVisible"]
        and result["bareVisit"]["friendlyError"]
        and not errors
    )
    print(json.dumps(result, ensure_ascii=False, indent=2))
    if args.json_out:
        os.makedirs(os.path.dirname(args.json_out), exist_ok=True)
        with open(args.json_out, "w", encoding="utf-8") as handle:
            json.dump(result, handle, ensure_ascii=False, indent=2)
            handle.write("\n")
    return 0 if result["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())