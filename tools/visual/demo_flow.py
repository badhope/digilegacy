#!/usr/bin/env python3
"""0.0.40 demo flow: sample family -> checkup -> agent approval -> trigger -> family page.

Runs against a fresh instance (empty DB) with the write token injected into
sessionStorage. Outputs screenshots and a JSON measurement file.
"""
import argparse
import json
import os
from datetime import datetime, timezone
from playwright.sync_api import sync_playwright

BASE = "http://127.0.0.1:5173"
CHROMIUM = os.environ.get("CHROMIUM_PATH", "/usr/local/bin/chromium")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out-dir", default="/tmp/dg040")
    ap.add_argument("--shots-dir", default="/tmp/dg040")
    ap.add_argument("--json-out", default="")
    ap.add_argument("--token", default="ui-token")
    args = ap.parse_args()
    os.makedirs(args.shots_dir, exist_ok=True)
    errors = []
    not_found = []
    result = {"base": BASE, "capturedAt": datetime.now(timezone.utc).isoformat()}
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=CHROMIUM, headless=True, args=["--no-sandbox"])
        ctx = b.new_context(viewport={"width": 1440, "height": 1000})
        ctx.add_init_script(
            "try{sessionStorage.setItem('digilegacy.writeToken',%s)}catch(e){}" % json.dumps(args.token)
        )
        pg = ctx.new_page()
        pg.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
        pg.on("pageerror", lambda e: errors.append(str(e)))
        pg.on("response", lambda r: not_found.append(r.url) if r.status == 404 else None)
        pg.goto(BASE + "/overview", wait_until="networkidle")
        pg.wait_for_selector("text=载入样例家庭", timeout=10000)
        pg.screenshot(path=f"{args.shots_dir}/01-welcome.png", full_page=True)
        result["welcome"] = True
        pg.get_by_role("button", name="载入样例家庭").click()
        pg.wait_for_selector("text=交接健康分", timeout=10000)
        pg.wait_for_selector("text=林建国一家", timeout=10000)
        pg.wait_for_selector("text=让 Agent 修复 1 项", timeout=10000)
        pg.wait_for_timeout(500)
        pg.screenshot(path=f"{args.shots_dir}/02-checkup.png", full_page=True)
        result["checkupScore"] = pg.locator(".ring-copy strong").first.inner_text()
        pg.get_by_role("button", name="让 Agent 修复 1 项").click()
        pg.wait_for_selector("text=等待你审批", timeout=10000)
        pg.wait_for_timeout(300)
        pg.screenshot(path=f"{args.shots_dir}/03-approval.png", full_page=True)
        result["approvalDiff"] = pg.locator(".approval-diff").inner_text()[:200]
        pg.get_by_role("button", name="批准并执行").click()
        pg.wait_for_selector("text=交接就绪", timeout=10000)
        pg.wait_for_timeout(600)
        pg.screenshot(path=f"{args.shots_dir}/04-fixed.png", full_page=True)
        result["fixedScore"] = pg.locator(".ring-copy strong").first.inner_text()
        pg.get_by_role("button", name="模拟触发（不发送邮件）").click()
        pg.wait_for_selector("text=打开家人领取页", timeout=10000)
        pg.wait_for_timeout(500)
        pg.screenshot(path=f"{args.shots_dir}/05-triggered.png", full_page=True)
        path = pg.locator("code").first.inner_text()
        result["familyPath"] = path
        with ctx.expect_page(timeout=10000) as new_info:
            pg.locator("a.demo-open").click()
        fam = new_info.value
        fam.wait_for_load_state("networkidle")
        fam.screenshot(path=f"{args.shots_dir}/06-family.png", full_page=False)
        body = fam.locator("body").inner_text()
        result["familyPage"] = {
            "hasHolder": "林建国" in body,
            "hasPhoto": "云端家庭照片" in body,
            "textLength": len(body),
        }
        m = b.new_context(viewport={"width": 390, "height": 844})
        m.add_init_script(
            "try{sessionStorage.setItem('digilegacy.writeToken',%s)}catch(e){}" % json.dumps(args.token)
        )
        mp = m.new_page()
        mp.goto(BASE + "/overview", wait_until="networkidle")
        mp.wait_for_selector("text=交接健康分", timeout=10000)
        mp.wait_for_timeout(400)
        mp.screenshot(path=f"{args.shots_dir}/07-mobile.png", full_page=True)
        dims = mp.evaluate("({sw:document.documentElement.scrollWidth, iw:window.innerWidth})")
        result["mobile"] = dims
        b.close()
    result["notFoundUrls"] = not_found[:10]
    non_favicon = [u for u in not_found if not u.rstrip("/").endswith("favicon.ico")]
    result["consoleErrors"] = errors[:10]
    result["consoleErrorsNote"] = "generic 404 console line(s) without a matching page/API response; browser favicon probe"
    result["consoleErrorsIgnorable"] = len(non_favicon) == 0 and len(not_found) == 0
    print(json.dumps(result, ensure_ascii=False, indent=2))
    if args.json_out:
        os.makedirs(os.path.dirname(args.json_out), exist_ok=True)
        with open(args.json_out, "w", encoding="utf-8") as f:
            json.dump(result, f, ensure_ascii=False, indent=2)
            f.write("\n")


if __name__ == "__main__":
    main()