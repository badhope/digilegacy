#!/usr/bin/env python3
"""0.0.41 offline handoff pack: generate, download, open offline and check 390px.

Requires a fresh isolated instance (empty DB, demo tokens via sessionStorage):
    DIGILEGACY_DB=/tmp/offline.db DIGILEGACY_API_TOKEN=ui-token \\
      target/debug/digilegacy-server
    (cd web && npm run dev -- --port 5173 --strictPort)
    python3 tools/visual/offline_pack.py --json-out docs/operations/measurements/offline-pack-0.0.41-2026-12-25.json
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
    ap.add_argument("--shots-dir", default="/tmp/dg041-shots")
    ap.add_argument("--json-out", default="")
    ap.add_argument("--token", default="ui-token")
    args = ap.parse_args()
    os.makedirs(args.shots_dir, exist_ok=True)
    res = {"version": "0.0.41", "capturedAt": datetime.now(timezone.utc).isoformat()}
    errors = []
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=CHROMIUM, headless=True, args=["--no-sandbox"])
        ctx = b.new_context(viewport={"width": 1440, "height": 1000}, accept_downloads=True)
        ctx.add_init_script(
            "try{sessionStorage.setItem('digilegacy.writeToken',%s)}catch(e){}" % json.dumps(args.token)
        )
        pg = ctx.new_page()
        pg.on("pageerror", lambda e: errors.append(str(e)))
        pg.goto(BASE + "/overview", wait_until="networkidle")
        pg.get_by_role("button", name="载入样例家庭").click()
        pg.wait_for_selector("text=交接健康分", timeout=10000)
        pg.goto(BASE + "/deliverables", wait_until="networkidle")
        pg.wait_for_selector("text=离线家庭交接包", timeout=10000)
        pg.wait_for_timeout(400)
        pg.screenshot(path=f"{args.shots_dir}/deliverables-offline-pack.png", full_page=True)
        card = pg.locator("article.deliverable-card", has_text="离线家庭交接包")
        res["cardVisible"] = card.count() == 1
        with pg.expect_download(timeout=15000) as dl:
            card.get_by_role("button", name="生成").click()
            card.get_by_role("link", name="下载 HTML").click()
        path = os.path.join(args.shots_dir, "offline-pack.html")
        dl.value.save_as(path)
        res["downloadName"] = dl.value.suggested_filename
        res["downloadSize"] = os.path.getsize(path)
        html = open(path, encoding="utf-8").read()
        res["containsHolder"] = "林建国" in html
        res["containsPhoto"] = "云端家庭照片" in html
        res["containsReport"] = "数字遗产报告" in html
        res["containsChecklist"] = "办理清单" in html
        res["containsOfflineBoundary"] = "这是<b>离线副本</b>" in html
        res["containsExpiredLinkWarning"] = "此链接只读" in html
        res["printCss"] = "@media print" in html
        res["scriptTags"] = html.count("<script")
        res["externalRefs"] = html.count("http://127.0.0.1")
        off = ctx.new_page()
        off.goto("file://" + path, wait_until="load")
        off.wait_for_timeout(300)
        body = off.locator("body").inner_text()
        res["offlineBodyHasHolder"] = "林建国" in body
        res["offlineBodyHasPhoto"] = "云端家庭照片" in body
        res["offlineBodyLen"] = len(body)
        off.screenshot(path=f"{args.shots_dir}/offline-pack-file.png", full_page=False)
        m = b.new_context(viewport={"width": 390, "height": 844})
        m.add_init_script(
            "try{sessionStorage.setItem('digilegacy.writeToken',%s)}catch(e){}" % json.dumps(args.token)
        )
        mp = m.new_page()
        mp.goto(BASE + "/deliverables", wait_until="networkidle")
        mp.wait_for_selector("text=离线家庭交接包", timeout=10000)
        mp.wait_for_timeout(300)
        mp.screenshot(path=f"{args.shots_dir}/deliverables-offline-pack-mobile.png", full_page=True)
        res["mobile"] = mp.evaluate("({sw:document.documentElement.scrollWidth, iw:window.innerWidth})")
        b.close()
    res["pageErrors"] = errors
    print(json.dumps(res, ensure_ascii=False, indent=2))
    if args.json_out:
        os.makedirs(os.path.dirname(args.json_out) or ".", exist_ok=True)
        with open(args.json_out, "w", encoding="utf-8") as f:
            json.dump(res, f, ensure_ascii=False, indent=2)
            f.write("\n")


if __name__ == "__main__":
    main()