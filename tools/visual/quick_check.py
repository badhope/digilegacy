#!/usr/bin/env python3
"""0.0.43 quick-check flow: 8 questions -> report -> local first-day pack -> saved full offline pack.

Runs against a fresh server with a write token. Verifies both the authenticated
save path and the no-token experience path (download first-day pack only).
"""
import argparse
import json
import os
from datetime import datetime, timezone
from pathlib import Path
from playwright.sync_api import sync_playwright

CHROMIUM = os.environ.get("CHROMIUM_PATH", "/usr/local/bin/chromium")


def click_next(page):
    page.get_by_role("button", name="下一题").click()


def fill_wizard(page, holder: str, executor: str, contact: str):
    page.wait_for_selector("text=先怎么称呼爸妈？", timeout=10000)
    page.locator("input[placeholder='例如：林建国']").fill(holder)
    click_next(page)
    page.wait_for_selector("text=万一出事，第一个找谁？", timeout=10000)
    page.locator("input[placeholder='例如：林晓梅']").fill(executor)
    page.locator("input[placeholder='例如：xiaomei@example.com']").fill(contact)
    click_next(page)
    page.wait_for_selector("text=手机号、微信、支付宝，家人知道怎么处理吗？", timeout=10000)
    page.locator("label.choice-card").filter(has_text="有，但没写下来").click()
    click_next(page)
    page.wait_for_selector("text=存款、存单、社保公积金，家人知道在哪吗？", timeout=10000)
    page.locator("label.choice-card").filter(has_text="知道，也写清楚了").click()
    click_next(page)
    page.wait_for_selector("text=手机相册、聊天记录、云盘，家人知道在哪吗？", timeout=10000)
    page.locator("label.choice-card").filter(has_text="知道有，但不知道怎么取").click()
    click_next(page)
    page.wait_for_selector("text=密码、存单、旧手机放在哪，家人知道吗？", timeout=10000)
    page.locator("label.choice-card").filter(has_text="只有持有人自己知道").click()
    click_next(page)
    page.wait_for_selector("text=家人知道出事先找谁、怎么分工吗？", timeout=10000)
    page.locator("label.choice-card").filter(has_text="大概知道，但没写下来").click()
    click_next(page)
    page.wait_for_selector("text=你们一起打开过交接包、走过一遍流程吗？", timeout=10000)
    page.locator("label.choice-card").filter(has_text="还没有").click()
    page.get_by_role("button", name="生成体检报告").click()


def verify_first_day_pack(path: Path) -> dict:
    text = path.read_text(encoding="utf-8")
    return {
        "bytes": path.stat().st_size,
        "hasTitle": "2 分钟体检应急行动卡" in text,
        "hasHolder": "林建国" in text,
        "hasExecutor": "林晓梅" in text,
        "hasPrintCss": "@media print" in text,
        "scriptTags": text.lower().count("<script"),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="http://127.0.0.1:8787")
    ap.add_argument("--token", default="")
    ap.add_argument("--out-dir", default="/tmp/dg043")
    ap.add_argument("--shots-dir", default="/tmp/dg043")
    ap.add_argument("--json-out", default="")
    args = ap.parse_args()
    os.makedirs(args.shots_dir, exist_ok=True)
    os.makedirs(args.out_dir, exist_ok=True)
    errors = []
    result = {"version": "0.0.43", "base": args.base, "capturedAt": datetime.now(timezone.utc).isoformat()}

    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=CHROMIUM, headless=True, args=["--no-sandbox"])

        # 1) No-token visitor: first-day pack works without login or write token.
        anon = browser.new_context(viewport={"width": 1280, "height": 1000}, accept_downloads=True)
        apage = anon.new_page()
        apage.goto(f"{args.base}/quick-check", wait_until="networkidle")
        apage.wait_for_selector("text=先怎么称呼爸妈？", timeout=10000)
        apage.wait_for_selector("text=1 / 8", timeout=10000)
        # defaults already have partial answers; walk through all 8 questions
        for index in range(8):
            apage.wait_for_timeout(50)
            if index == 0:
                apage.locator("input[placeholder='例如：林建国']").fill("王阿姨")
            elif index == 1:
                apage.locator("input[placeholder='例如：林晓梅']").fill("小王")
            if index < 7:
                apage.get_by_role("button", name="下一题").click()
            else:
                apage.get_by_role("button", name="生成体检报告").click()
        apage.wait_for_selector("text=交接体检结果", timeout=10000)
        with apage.expect_download(timeout=10000) as dl_info:
            apage.get_by_role("button", name="下载 2 分钟应急行动卡").click()
        anon_file = Path(args.out_dir) / "anon-first-day.html"
        dl_info.value.save_as(str(anon_file))
        anon_text = anon_file.read_text(encoding="utf-8")
        result["anonymous"] = {
            "downloadBytes": anon_file.stat().st_size,
            "hasTitle": "2 分钟体检应急行动卡" in anon_text,
            "hasHolder": "王阿姨" in anon_text,
            "scriptTags": anon_text.lower().count("<script"),
            "reportVisible": True,
        }
        apage.screenshot(path=f"{args.shots_dir}/01-anon-report.png", full_page=True)
        anon.close()

        # 2) Authenticated empty workspace: 8 answers -> report 63 -> download + save full offline pack.
        ctx = browser.new_context(viewport={"width": 1440, "height": 1000}, accept_downloads=True)
        page = ctx.new_page()
        page.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.goto(f"{args.base}/#token={args.token}", wait_until="networkidle")
        page.wait_for_selector("text=2 分钟体检：给爸妈做一次数字交接", timeout=10000)
        page.screenshot(path=f"{args.shots_dir}/02-welcome-with-quick-check.png", full_page=True)
        page.get_by_role("button", name="2 分钟体检：给爸妈做一次数字交接").click()
        fill_wizard(page, "林建国", "林晓梅", "xiaomei@example.com")
        page.wait_for_selector("text=交接体检结果", timeout=10000)
        page.wait_for_timeout(300)
        score = page.locator(".score-copy strong").first.inner_text()
        result["report"] = {
            "score": score,
            "gradeVisible": page.get_by_text("基本稳妥").first.is_visible(),
            "findingCount": page.locator(".finding-list li").count(),
            "actionCount": page.locator(".today-list li").count(),
        }
        page.screenshot(path=f"{args.shots_dir}/03-quick-check-report.png", full_page=True)

        with page.expect_download(timeout=10000) as dl_info:
            page.get_by_role("button", name="下载 2 分钟应急行动卡").click()
        first_day = Path(args.out_dir) / "first-day.html"
        dl_info.value.save_as(str(first_day))
        result["firstDayPack"] = verify_first_day_pack(first_day)

        with page.expect_download(timeout=30000) as dl_info:
            page.get_by_role("button", name="保存到我的计划并生成完整离线包").click()
        full_pack = Path(args.out_dir) / "full-handoff.html"
        dl_info.value.save_as(str(full_pack))
        page.wait_for_selector("text=已保存到你的交接计划", timeout=15000)
        page.wait_for_timeout(300)
        full_text = full_pack.read_text(encoding="utf-8")
        result["fullPack"] = {
            "bytes": full_pack.stat().st_size,
            "hasHolder": "林建国" in full_text,
            "hasExecutor": "林晓梅" in full_text,
            "scriptTags": full_text.lower().count("<script"),
            "savedNotice": "已保存到你的交接计划" in page.locator("body").inner_text(),
        }
        page.screenshot(path=f"{args.shots_dir}/04-saved-full-pack.png", full_page=True)

        # 3) Assets page reflects saved intake without overwriting anything.
        page.goto(f"{args.base}/assets", wait_until="networkidle")
        page.wait_for_selector("text=手机号、微信与支付宝", timeout=10000)
        assets_text = page.locator("body").inner_text()
        result["assetsAfterSave"] = {
            "hasAccountsAsset": "手机号、微信与支付宝" in assets_text,
            "hasFinanceAsset": "银行存款、存单与社保公积金" in assets_text,
            "hasMemoriesAsset": "手机相册、聊天记录与云盘" in assets_text,
        }
        page.screenshot(path=f"{args.shots_dir}/05-assets-after-quick-check.png", full_page=True)

        # 4) Mobile report viewport has no horizontal overflow.
        mobile = browser.new_context(viewport={"width": 390, "height": 844})
        mp = mobile.new_page()
        mp.goto(f"{args.base}/quick-check", wait_until="networkidle")
        mp.wait_for_selector("text=先怎么称呼爸妈？", timeout=10000)
        mp.screenshot(path=f"{args.shots_dir}/06-quick-check-mobile.png", full_page=True)
        dims = mp.evaluate("({sw:document.documentElement.scrollWidth, iw:window.innerWidth})")
        result["mobile"] = dims
        mobile.close()

        ctx.close()
        browser.close()

    result["consoleErrors"] = errors[:10]
    result["pass"] = (
        result["anonymous"]["hasTitle"]
        and result["anonymous"]["hasHolder"]
        and result["anonymous"]["scriptTags"] == 0
        and result["report"]["score"] == "63"
        and result["report"]["findingCount"] == 3
        and result["report"]["actionCount"] == 3
        and result["firstDayPack"]["hasTitle"]
        and result["firstDayPack"]["hasHolder"]
        and result["firstDayPack"]["hasExecutor"]
        and result["firstDayPack"]["scriptTags"] == 0
        and result["fullPack"]["hasHolder"]
        and result["fullPack"]["hasExecutor"]
        and result["fullPack"]["scriptTags"] == 0
        and result["fullPack"]["savedNotice"]
        and result["assetsAfterSave"]["hasAccountsAsset"]
        and result["assetsAfterSave"]["hasFinanceAsset"]
        and result["assetsAfterSave"]["hasMemoriesAsset"]
        and result["mobile"]["sw"] == result["mobile"]["iw"]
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