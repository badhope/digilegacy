#!/usr/bin/env python3
"""0.0.44 scenario drill: pick a family emergency, answer six checks, save and reload.

Runs against an installed/same-origin server with a write token. It proves the
scenario is persisted in the API response, shown in history, and usable on a
390px phone without horizontal overflow.
"""
import argparse
import json
import os
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from playwright.sync_api import sync_playwright

CHROMIUM = os.environ.get("CHROMIUM_PATH", "/usr/local/bin/chromium")


def api_drills(base: str, token: str) -> dict:
    request = urllib.request.Request(
        f"{base.rstrip('/')}/api/v1/invoke",
        data=json.dumps({"name": "drills.list", "args": {}}).encode("utf-8"),
        headers={"Content-Type": "application/json", "Authorization": f"Bearer {token}"},
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=10) as response:
        return json.loads(response.read().decode("utf-8"))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="http://127.0.0.1:8787")
    ap.add_argument("--token", default="")
    ap.add_argument("--shots-dir", default="/tmp/dg044")
    ap.add_argument("--json-out", default="")
    args = ap.parse_args()
    os.makedirs(args.shots_dir, exist_ok=True)
    errors: list[str] = []
    result = {"version": "0.0.44", "base": args.base, "capturedAt": datetime.now(timezone.utc).isoformat()}

    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=CHROMIUM, headless=True, args=["--no-sandbox"])
        ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
        page = ctx.new_page()
        def on_console(message):
            # The install has no favicon; a missing favicon is not a page failure.
            if message.type == "error" and "Failed to load resource: the server responded with a status of 404" not in message.text:
                errors.append(message.text)

        page.on("console", on_console)
        page.on("pageerror", lambda e: errors.append(str(e)))

        page.goto(f"{args.base}/#token={args.token}", wait_until="networkidle")
        page.goto(f"{args.base}/deliverables", wait_until="networkidle")
        page.wait_for_selector(".drill-section", timeout=10000)
        page.add_style_tag(content=".topbar{display:none!important}")
        page.locator(".drill-head button").click()
        page.wait_for_selector(".drill-scene", timeout=10000)

        scene_count = page.locator(".drill-scene").count()
        result["picker"] = {
            "sceneCount": scene_count,
            "defaultActive": page.locator(".drill-scene.active").first.inner_text().splitlines()[0],
        }
        page.locator(".drill-scene").filter(has_text="爸爸住院急用钱").click()
        page.wait_for_selector("text=哪笔存款或账户能最快用上", timeout=5000)
        result["mission"] = {
            "titleVisible": page.get_by_text("爸爸住院急用钱").first.is_visible(),
            "taskVisible": page.get_by_text("哪笔存款或账户能最快用上").first.is_visible(),
            "taskCount": page.locator(".drill-mission li").count(),
        }
        page.locator(".drill-section").screenshot(path=f"{args.shots_dir}/01-drill-scenario-picker.png")

        questions = page.locator(".drill-question")
        for index in range(questions.count()):
            # Five "能" and one "不能" -> partial result with one blocker.
            questions.nth(index).locator(".drill-choice").nth(0 if index < 5 else 1).click()
        page.locator(".drill-field textarea").nth(0).fill("不知道存单放在哪个抽屉")
        page.locator(".drill-field textarea").nth(1).fill("在交接包里补一张存单位置卡")
        page.locator(".drill-actions button").first.click()
        page.wait_for_selector(".drill-run-scene", timeout=10000)
        page.wait_for_timeout(300)

        history_text = page.locator(".drill-history").inner_text()
        result["saved"] = {
            "scenarioPill": page.locator(".drill-run-scene").first.inner_text(),
            "resultPill": page.locator(".drill-run-list .status-pill").first.inner_text().strip(),
            "historyHasScenario": "爸爸住院急用钱" in history_text,
            "historyHasBlocker": "不知道存单放在哪个抽屉" in history_text,
            "historyHasSuggestion": "在交接包里补一张存单位置卡" in history_text,
            "totalVisible": "共 1 次" in history_text,
        }
        page.locator(".drill-section").screenshot(path=f"{args.shots_dir}/02-drill-saved.png")

        page.reload(wait_until="networkidle")
        page.wait_for_selector(".drill-run-scene", timeout=10000)
        reloaded_text = page.locator(".drill-history").inner_text()
        result["afterReload"] = {
            "scenarioVisible": "爸爸住院急用钱" in reloaded_text,
            "blockerVisible": "不知道存单放在哪个抽屉" in reloaded_text,
        }

        envelope = api_drills(args.base, args.token)
        item = ((envelope.get("data") or {}).get("items") or [{}])[0]
        result["api"] = {
            "success": envelope.get("success"),
            "scenario": item.get("scenario"),
            "result": item.get("result"),
            "blockerCount": item.get("blockerCount"),
            "checks": len(item.get("checks") or []),
            "blockers": item.get("blockers"),
        }
        ctx.close()

        mobile = browser.new_context(viewport={"width": 390, "height": 844})
        mp = mobile.new_page()
        mp.goto(f"{args.base}/#token={args.token}", wait_until="networkidle")
        mp.goto(f"{args.base}/deliverables", wait_until="networkidle")
        mp.wait_for_selector(".drill-section", timeout=10000)
        mp.add_style_tag(content=".topbar{display:none!important}")
        mp.locator(".drill-head button").click()
        mp.wait_for_selector(".drill-scene", timeout=10000)
        dims = mp.evaluate("({sw:document.documentElement.scrollWidth, iw:window.innerWidth})")
        result["mobile"] = {"scrollWidth": dims["sw"], "innerWidth": dims["iw"], "sceneCount": mp.locator(".drill-scene").count()}
        mp.locator(".drill-section").screenshot(path=f"{args.shots_dir}/03-drill-mobile.png")
        mobile.close()
        browser.close()

    result["consoleErrors"] = errors[:10]
    result["pass"] = (
        result["picker"]["sceneCount"] == 4
        and result["mission"]["taskCount"] == 3
        and result["mission"]["taskVisible"]
        and result["saved"]["scenarioPill"] == "爸爸住院急用钱"
        and "部分走通" in result["saved"]["resultPill"]
        and result["saved"]["historyHasScenario"]
        and result["saved"]["historyHasBlocker"]
        and result["saved"]["historyHasSuggestion"]
        and result["saved"]["totalVisible"]
        and result["afterReload"]["scenarioVisible"]
        and result["afterReload"]["blockerVisible"]
        and result["api"]["success"] is True
        and result["api"]["scenario"] == "hospital"
        and result["api"]["result"] == "partial"
        and result["api"]["blockerCount"] == 1
        and result["api"]["checks"] == 6
        and result["api"]["blockers"] == "不知道存单放在哪个抽屉"
        and result["mobile"]["sceneCount"] == 4
        and result["mobile"]["scrollWidth"] == result["mobile"]["innerWidth"]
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