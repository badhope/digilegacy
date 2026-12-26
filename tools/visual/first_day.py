#!/usr/bin/env python3
"""0.0.45 first-day action path: sample family -> ordered assets -> policy path -> offline sheet.

Runs against an installed/same-origin server with a write token and a fresh
database. Proves the page reads real assets/heirs/policies, orders them by
scenario, shows provenance and downloads a zero-script printable sheet.
"""
import argparse
import json
import os
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from playwright.sync_api import sync_playwright

CHROMIUM = os.environ.get("CHROMIUM_PATH", "/usr/local/bin/chromium")


def invoke(base: str, token: str, name: str, args: dict | None = None) -> dict:
    request = urllib.request.Request(
        f"{base.rstrip('/')}/api/v1/invoke",
        data=json.dumps({"name": name, "args": args or {}}).encode("utf-8"),
        headers={"Content-Type": "application/json", "Authorization": f"Bearer {token}"},
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=15) as response:
        return json.loads(response.read().decode("utf-8"))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="http://127.0.0.1:8787")
    ap.add_argument("--token", default="")
    ap.add_argument("--shots-dir", default="/tmp/dg045")
    ap.add_argument("--out-dir", default="/tmp/dg045")
    ap.add_argument("--json-out", default="")
    args = ap.parse_args()
    os.makedirs(args.shots_dir, exist_ok=True)
    os.makedirs(args.out_dir, exist_ok=True)
    errors: list[str] = []
    result = {"version": "0.0.45", "base": args.base, "capturedAt": datetime.now(timezone.utc).isoformat()}

    result["sampleLoad"] = invoke(args.base, args.token, "demo.load").get("success")

    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=CHROMIUM, headless=True, args=["--no-sandbox"])
        ctx = browser.new_context(viewport={"width": 1440, "height": 1100}, accept_downloads=True)
        page = ctx.new_page()

        def on_console(message):
            if message.type == "error" and "Failed to load resource: the server responded with a status of 404" not in message.text:
                errors.append(message.text)

        page.on("console", on_console)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.goto(f"{args.base}/#token={args.token}", wait_until="networkidle")
        page.goto(f"{args.base}/first-day", wait_until="networkidle")
        page.wait_for_selector(".fd-scene", timeout=10000)
        page.add_style_tag(content=".topbar{display:none!important}")

        result["picker"] = {
            "sceneCount": page.locator(".fd-scene").count(),
            "defaultActive": page.locator(".fd-scene.active").first.inner_text().splitlines()[0],
            "contactCount": page.locator(".fd-contact").count(),
            "primaryName": page.locator(".fd-contact.is-primary strong").first.inner_text(),
        }
        stats = page.locator(".fd-stat strong").all_inner_texts()
        result["summary"] = {"stats": [item.strip() for item in stats], "title": page.locator("#fd-summary-title").inner_text()}
        result["phoneTop"] = page.locator(".fd-asset h3").all_inner_texts()
        result["phoneProcedures"] = page.locator(".fd-proc h3").all_inner_texts()
        result["familyMailPolicy"] = page.locator(".fd-asset").filter(has_text="家庭邮箱").first.locator(".fd-policy").inner_text()

        page.locator(".fd-scene").filter(has_text="爸爸住院急用钱").click()
        page.wait_for_timeout(250)
        page.wait_for_selector("text=定期存款", timeout=5000)
        result["hospitalTop"] = page.locator(".fd-asset h3").all_inner_texts()
        result["hospitalProcedures"] = page.locator(".fd-proc h3").all_inner_texts()
        result["hospitalTitles"] = {
            "firstAsset": page.locator(".fd-asset h3").first.inner_text(),
            "firstFacts": page.locator(".fd-asset .fd-facts").first.inner_text(),
            "firstPolicy": page.locator(".fd-asset .fd-policy").first.inner_text(),
            "restSummary": page.locator(".fd-more summary").inner_text(),
            "todayCount": page.locator(".fd-steps li").count(),
        }
        result["bankPolicy"] = {
            "hasUnverified": "未核实" in page.locator(".fd-asset .fd-policy").first.inner_text(),
            "hasSourceLink": page.locator(".fd-asset .fd-policy .fd-source-link").first.count() == 1,
        }
        page.evaluate("window.scrollTo(0,0)")
        page.screenshot(path=f"{args.shots_dir}/01-scenario-summary.png")
        page.locator(".fd-assets").scroll_into_view_if_needed()
        page.wait_for_timeout(200)
        page.screenshot(path=f"{args.shots_dir}/02-priority-assets.png")

        # The QQ mailbox asset is ordered first for phone_unreachable and has no policy row.
        page.locator(".fd-scene").filter(has_text="联系不上爸妈").click()
        page.wait_for_timeout(200)
        family_mail_card = page.locator(".fd-asset").filter(has_text="家庭邮箱").first
        result["unmatched"] = {
            "firstAsset": family_mail_card.locator("h3").first.inner_text(),
            "firstPolicy": family_mail_card.locator(".fd-policy").first.inner_text(),
        }

        # First-day-after-death ordering puts the identity/social-insurance record first.
        page.locator(".fd-scene").filter(has_text="家人离世第一天").click()
        page.wait_for_timeout(200)
        result["firstDayTop"] = page.locator(".fd-asset h3").all_inner_texts()
        result["firstDayProcedures"] = page.locator(".fd-proc h3").all_inner_texts()
        result["firstDayRestProcedures"] = page.locator(".fd-procedures .fd-more summary").inner_text()
        result["allProceduresLink"] = page.locator(".fd-all-procedures").inner_text()

        page.locator(".fd-scene").filter(has_text="爸爸住院急用钱").click()
        page.wait_for_timeout(200)
        with page.expect_download(timeout=10000) as dl_info:
            page.get_by_role("button", name="下载第一天行动单").click()
        sheet = Path(args.out_dir) / "first-day-action-sheet.html"
        dl_info.value.save_as(str(sheet))
        text = sheet.read_text(encoding="utf-8")
        result["sheet"] = {
            "bytes": sheet.stat().st_size,
            "hasTitle": "第一天行动单" in text,
            "hasHolder": "林建国" in text,
            "hasScenario": "爸爸住院急用钱" in text,
            "hasBankPolicy": "中国银行" in text and "材料 / 口径" in text,
            "hasToday": "今天先做这几件事" in text,
            "hasBoundary": "不是遗嘱或法律意见" in text,
            "hasProcedures": "官方办理路径" in text and "银行存款与存单" in text,
            "noCommercial": "不推荐商业" in text,
            "scriptTags": text.lower().count("<script"),
            "printCss": "@media print" in text,
            "noticeVisible": page.locator(".fd-notice").is_visible(),
        }
        ctx.close()

        mobile = browser.new_context(viewport={"width": 390, "height": 844})
        mp = mobile.new_page()
        mp.goto(f"{args.base}/#token={args.token}", wait_until="networkidle")
        mp.goto(f"{args.base}/first-day", wait_until="networkidle")
        mp.wait_for_selector(".fd-scene", timeout=10000)
        mp.add_style_tag(content=".topbar{display:none!important}")
        dims = mp.evaluate("({sw:document.documentElement.scrollWidth, iw:window.innerWidth})")
        result["mobile"] = {
            "scrollWidth": dims["sw"],
            "innerWidth": dims["iw"],
            "sceneCount": mp.locator(".fd-scene").count(),
            "assetCards": mp.locator(".fd-asset").count(),
        }
        mp.screenshot(path=f"{args.shots_dir}/03-first-day-mobile.png")
        mobile.close()
        browser.close()

    result["consoleErrors"] = errors[:10]
    result["pass"] = (
        result["sampleLoad"] is True
        and result["picker"]["sceneCount"] == 3
        and result["picker"]["defaultActive"] == "联系不上爸妈"
        and result["picker"]["contactCount"] == 2
        and result["picker"]["primaryName"] == "林晓梅"
        and result["summary"]["stats"] == ["2", "6", "0", "5"]
        and set(result["phoneTop"][:2]) == {"家庭邮箱", "微信与聊天记录"}
        and "政策库暂无这项平台的条目" in result["familyMailPolicy"]
        and result["hospitalProcedures"] == ["银行存款与存单", "社保、医保与养老金", "住房公积金"]
        and result["hospitalTop"][0] == "定期存款"
        and result["hospitalTitles"]["firstAsset"] == "定期存款"
        and "书房保险柜 · 存单夹" in result["hospitalTitles"]["firstFacts"]
        and "中国银行" in result["hospitalTitles"]["firstPolicy"]
        and result["hospitalTitles"]["todayCount"] == 5
        and result["bankPolicy"]["hasUnverified"]
        and result["bankPolicy"]["hasSourceLink"]
        and result["unmatched"]["firstAsset"] == "家庭邮箱"
        and "政策库暂无这项平台的条目" in result["unmatched"]["firstPolicy"]
        and result["firstDayTop"][0] == "社保与公积金记录"
        and result["firstDayProcedures"] == ["死亡证明与户籍注销", "民政与殡仪馆官方入口", "社保、医保与养老金"]
        and "其余 5 条官方路径" in result["firstDayRestProcedures"]
        and "查看全部 8 条" in result["allProceduresLink"]
        and result["sheet"]["hasTitle"]
        and result["sheet"]["hasHolder"]
        and result["sheet"]["hasScenario"]
        and result["sheet"]["hasBankPolicy"]
        and result["sheet"]["hasToday"]
        and result["sheet"]["hasBoundary"]
        and result["sheet"]["hasProcedures"]
        and result["sheet"]["noCommercial"]
        and result["sheet"]["scriptTags"] == 0
        and result["sheet"]["printCss"]
        and result["sheet"]["noticeVisible"]
        and result["mobile"]["sceneCount"] == 3
        and result["mobile"]["assetCards"] == 5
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