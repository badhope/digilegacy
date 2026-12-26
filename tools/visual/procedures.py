#!/usr/bin/env python3
"""0.0.47 official procedure paths page: 14 entries split into alive vs after-death; filters; official-only funeral card.

Runs against an installed/same-origin server. The page is static (no write
token needed), lists official sources and verifies mobile layout without overflow.
"""
import argparse
import json
import os
from datetime import datetime, timezone
from pathlib import Path
from playwright.sync_api import sync_playwright

CHROMIUM = os.environ.get("CHROMIUM_PATH", "/usr/local/bin/chromium")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="http://127.0.0.1:8787")
    ap.add_argument("--shots-dir", default="/tmp/dg046")
    ap.add_argument("--json-out", default="")
    args = ap.parse_args()
    os.makedirs(args.shots_dir, exist_ok=True)
    errors: list[str] = []
    result = {"version": "0.0.47", "base": args.base, "capturedAt": datetime.now(timezone.utc).isoformat()}

    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=CHROMIUM, headless=True, args=["--no-sandbox"])
        ctx = browser.new_context(viewport={"width": 1440, "height": 1100})
        page = ctx.new_page()

        def on_console(message):
            if message.type == "error" and "Failed to load resource: the server responded with a status of 404" not in message.text:
                errors.append(message.text)

        page.on("console", on_console)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.goto(f"{args.base}/procedures", wait_until="networkidle")
        page.wait_for_selector(".proc-card", timeout=10000)
        page.add_style_tag(content=".topbar{display:none!important}")

        pills = [text.strip() for text in page.locator(".proc-card .status-pill").all_inner_texts()]
        result["page"] = {
            "title": page.locator("h1").inner_text(),
            "cardCount": page.locator(".proc-card").count(),
            "filterCount": page.locator(".proc-filter").count(),
            "notice": page.locator(".proc-notice").inner_text(),
            "verifiedCount": sum(1 for text in pills if "已核对官方来源" in text),
            "citedCount": sum(1 for text in pills if "已标注来源" in text),
            "aliveCount": sum(1 for text in page.locator(".proc-card .proc-chip").all_inner_texts() if text.strip() == "生前应急"),
            "afterDeathCount": sum(1 for text in page.locator(".proc-card .proc-chip").all_inner_texts() if text.strip() == "身后继承"),
            "hasNextReview": "下次复核" in page.locator(".proc-card").first.inner_text() and "2027-03-26" in page.locator(".proc-card").first.inner_text(),
            "printButton": page.get_by_role("button", name="打印这一页").count() == 1,
            "sourceLinkCount": page.locator(".proc-sources a").count(),
            "allSourcesHttps": all(
                href.startswith("https://") for href in page.locator(".proc-sources a").evaluate_all("(els) => els.map((el) => el.href)")
            ),
            "hasChaozhouFuneralLink": any(
                "chaozhou.gov.cn" in href for href in page.locator(".proc-sources a").evaluate_all("(els) => els.map((el) => el.href)")
            ),
            "titles": page.locator(".proc-card h2").all_inner_texts(),
        }
        page.screenshot(path=f"{args.shots_dir}/01-procedures-desktop.png")

        page.locator(".proc-filter").filter(has_text="身后事").click()
        page.wait_for_timeout(200)
        funeral = page.locator(".proc-card").first
        result["funeralFilter"] = {
            "cardCount": page.locator(".proc-card").count(),
            "title": page.locator(".proc-card h2").first.inner_text(),
            "hasHotline": "0768-6701347" in funeral.inner_text(),
            "hasOfficialOnly": "不推荐商业" in funeral.inner_text() and "不收取任何转介费用" in funeral.inner_text(),
            "hasSource": "chaozhou.gov.cn" in funeral.locator(".proc-sources").inner_html(),
        }
        page.screenshot(path=f"{args.shots_dir}/02-procedures-funeral.png")

        page.locator(".proc-filter").filter(has_text="金融").click()
        page.wait_for_timeout(200)
        result["financeFilter"] = {
            "cardCount": page.locator(".proc-card").count(),
            "titles": page.locator(".proc-card h2").all_inner_texts(),
        }

        page.locator(".proc-filter").filter(has_text="全部").click()
        page.wait_for_timeout(200)
        result["allAgainCount"] = page.locator(".proc-card").count()
        ctx.close()

        mobile = browser.new_context(viewport={"width": 390, "height": 844})
        mp = mobile.new_page()
        mp.goto(f"{args.base}/procedures", wait_until="networkidle")
        mp.wait_for_selector(".proc-card", timeout=10000)
        mp.add_style_tag(content=".topbar{display:none!important}")
        dims = mp.evaluate("({sw:document.documentElement.scrollWidth, iw:window.innerWidth})")
        result["mobile"] = {
            "scrollWidth": dims["sw"],
            "innerWidth": dims["iw"],
            "cardCount": mp.locator(".proc-card").count(),
            "filterCount": mp.locator(".proc-filter").count(),
        }
        mp.screenshot(path=f"{args.shots_dir}/03-procedures-mobile.png")
        mobile.close()
        browser.close()

    result["consoleErrors"] = errors[:10]
    result["pass"] = (
        result["page"]["cardCount"] == 14
        and result["page"]["filterCount"] == 6
        and "不接商业" in result["page"]["notice"]
        and "共 14 条" in result["page"]["notice"]
        and result["page"]["verifiedCount"] == 6
        and result["page"]["citedCount"] == 8
        and result["page"]["aliveCount"] == 6
        and result["page"]["afterDeathCount"] == 8
        and result["page"]["hasNextReview"]
        and result["page"]["printButton"]
        and result["page"]["sourceLinkCount"] >= 23
        and result["page"]["allSourcesHttps"]
        and result["page"]["hasChaozhouFuneralLink"]
        and result["funeralFilter"]["cardCount"] == 1
        and result["funeralFilter"]["title"] == "民政与殡仪馆官方入口"
        and result["funeralFilter"]["hasHotline"]
        and result["funeralFilter"]["hasOfficialOnly"]
        and result["funeralFilter"]["hasSource"]
        and result["financeFilter"]["cardCount"] == 5
        and result["financeFilter"]["titles"] == ["住房公积金", "银行存款与存单", "住院用钱：银行存款与存单", "公积金大病提取（潮州口径）", "银行卡 / 支付账户挂失"]
        and result["allAgainCount"] == 14
        and result["mobile"]["cardCount"] == 14
        and result["mobile"]["filterCount"] == 6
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