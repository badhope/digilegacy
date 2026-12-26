#!/usr/bin/env python3
"""0.0.51 visual acceptance: calm-modern redesign on a real API, desktop + mobile.

Captures the redesigned overview, assets table, mobile dock/drawer, dark theme,
AI-approval flow and the server-rendered family handoff page, then audits
horizontal overflow across key routes at 320/390/768/1440.
"""
from __future__ import annotations

import argparse
import json
import os
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]
CHROMIUM = os.environ.get("CHROMIUM_PATH", "/usr/local/bin/chromium")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="http://127.0.0.1:8865")
    ap.add_argument("--token", required=True)
    ap.add_argument("--shots-dir", default=str(ROOT / "docs/assets/screenshots/0.0.51"))
    ap.add_argument("--json-out", default=str(ROOT / "docs/operations/measurements/redesign-0.0.51-2026-12-26.json"))
    args = ap.parse_args()
    shots = Path(args.shots_dir)
    shots.mkdir(parents=True, exist_ok=True)
    errors: list[str] = []
    result: dict = {"version": "0.0.51", "capturedAt": datetime.now(timezone.utc).isoformat(), "base": args.base}

    def api_post(path: str) -> None:
        req = urllib.request.Request(
            args.base + path,
            data=b"{}",
            method="POST",
            headers={"Content-Type": "application/json", "Authorization": f"Bearer {args.token}"},
        )
        with urllib.request.urlopen(req, timeout=15) as resp:
            resp.read()

    # Start from the untouched sample family (score 81, one unassigned asset).
    api_post("/api/v1/demo/reset")
    api_post("/api/v1/demo/load")

    def new_page(browser, width: int, height: int, theme: str = "light"):
        ctx = browser.new_context(viewport={"width": width, "height": height})
        ctx.add_init_script(
            "try{localStorage.setItem('digilegacy.locale','zh-CN');localStorage.setItem('digilegacy.theme',%s);sessionStorage.setItem('digilegacy.writeToken',%s)}catch(e){}"
            % (json.dumps(theme), json.dumps(args.token))
        )
        pg = ctx.new_page()
        pg.on("console", lambda m: errors.append(f"console:{m.text}") if m.type == "error" else None)
        pg.on("pageerror", lambda e: errors.append(f"pageerror:{e}"))
        return ctx, pg

    with sync_playwright() as p:
        browser = p.chromium.launch(headless=True, executable_path=CHROMIUM, args=["--no-sandbox"])

        # 1) Desktop overview + AI approval + assets
        ctx, pg = new_page(browser, 1440, 1000)
        pg.goto(args.base + "/overview", wait_until="networkidle")
        pg.wait_for_selector("text=交接健康分", timeout=15000)
        pg.wait_for_selector("text=林建国一家", timeout=15000)
        pg.wait_for_timeout(500)
        result["overview"] = {
            "scoreBefore": pg.locator(".ring-copy strong").inner_text(),
            "heading": pg.locator(".hero h1").inner_text().replace("\n", " "),
            "demoTitleVisible": pg.get_by_text("样例家庭：林建国一家").is_visible(),
            "overflow": pg.evaluate("document.documentElement.scrollWidth > window.innerWidth"),
            "tabLabels": pg.locator(".top-tabs .tab").all_inner_texts(),
        }
        pg.screenshot(path=str(shots / "01-overview-desktop.png"))
        pg.screenshot(path=str(shots / "02-overview-desktop-full.png"), full_page=True)

        pg.goto(args.base + "/assets", wait_until="networkidle")
        pg.wait_for_selector("text=每一项资产", timeout=15000)
        pg.wait_for_timeout(600)
        result["assets"] = {
            "rows": pg.locator(".asset-item-row").count(),
            "warnRows": pg.locator(".asset-item-row.warn").count(),
            "heading": pg.locator(".assets-head h1").inner_text(),
            "totalText": pg.locator(".assets-head-right .sum").inner_text(),
            "sideCards": pg.locator(".assets-aside .side-card").count(),
            "overflow": pg.evaluate("document.documentElement.scrollWidth > window.innerWidth"),
        }
        pg.screenshot(path=str(shots / "04-assets-desktop.png"))
        pg.screenshot(path=str(shots / "05-assets-desktop-full.png"), full_page=True)
        first_asset_href = pg.locator(".asset-name-link").first.get_attribute("href") or "/assets"

        pg.goto(args.base + "/overview", wait_until="networkidle")
        pg.wait_for_selector("text=交接健康分", timeout=15000)
        pg.wait_for_timeout(400)
        pg.get_by_role("button", name="让 Agent 修复 1 项").click()
        pg.wait_for_selector("text=Agent 已生成修改，等待你审批", timeout=15000)
        pg.wait_for_timeout(300)
        pg.screenshot(path=str(shots / "03-overview-ai-approval.png"), full_page=True)
        pg.get_by_role("button", name="批准并执行").click()
        pg.wait_for_function(
            "() => { const el = document.querySelector('.ring-copy strong'); return el && el.textContent.trim() === '89'; }",
            timeout=20000,
        )
        result["overview"]["scoreAfterApproval"] = pg.locator(".ring-copy strong").inner_text()
        result["overview"]["findingsAfterApproval"] = pg.locator(".finding-row").count()
        pg.wait_for_timeout(400)

        # 3) Mobile overview / drawer / assets
        mctx, mp = new_page(browser, 390, 844)
        mp.goto(args.base + "/overview", wait_until="networkidle")
        mp.wait_for_selector("text=交接健康分", timeout=15000)
        mp.wait_for_timeout(600)
        result["mobileOverview"] = {
            "overflow": mp.evaluate("document.documentElement.scrollWidth > window.innerWidth"),
            "dockItems": mp.locator(".mobile-dock .dock-item").count(),
            "topbarToolsVisible": mp.locator(".topbar-tools .search-trigger").is_visible(),
        }
        mp.screenshot(path=str(shots / "08-overview-mobile.png"))
        mp.locator(".menu-button").click()
        mp.wait_for_timeout(350)
        result["mobileDrawer"] = {"open": mp.locator(".rail").evaluate("el => el.classList.contains('open')"), "groups": mp.locator(".rail-group").count()}
        mp.screenshot(path=str(shots / "09-overview-mobile-drawer.png"))
        mp.keyboard.press("Escape")
        mp.wait_for_timeout(250)
        mp.locator(".mobile-dock .dock-item").nth(1).click()
        mp.wait_for_url("**/assets", timeout=10000)
        mp.wait_for_selector("text=每一项资产", timeout=15000)
        mp.wait_for_timeout(500)
        result["mobileAssets"] = {"overflow": mp.evaluate("document.documentElement.scrollWidth > window.innerWidth"), "rows": mp.locator(".asset-item-row").count()}
        mp.screenshot(path=str(shots / "10-assets-mobile.png"))
        mp.screenshot(path=str(shots / "11-assets-mobile-full.png"), full_page=True)
        mctx.close()

        # 4) Dark theme
        dctx, dp = new_page(browser, 1440, 1000, theme="dark")
        dp.goto(args.base + "/overview", wait_until="networkidle")
        dp.wait_for_selector("text=交接健康分", timeout=15000)
        dp.wait_for_timeout(500)
        result["dark"] = {
            "attribute": dp.evaluate("document.documentElement.getAttribute('data-theme')"),
            "overflow": dp.evaluate("document.documentElement.scrollWidth > window.innerWidth"),
        }
        dp.screenshot(path=str(shots / "12-overview-dark.png"))
        dctx.close()

        # 2) Demo trigger -> real server-rendered family page
        pg.goto(args.base + "/overview", wait_until="networkidle")
        pg.wait_for_selector("text=样例家庭：林建国一家", timeout=15000)
        pg.get_by_role("button", name="模拟触发（不发送邮件）").click()
        pg.wait_for_selector("a.demo-open", timeout=15000)
        family_path = pg.locator("a.demo-open").get_attribute("href") or ""
        fam = ctx.new_page()
        resp = fam.goto(args.base + family_path, wait_until="networkidle")
        fam.wait_for_timeout(300)
        fam_html = fam.content()
        result["familyPage"] = {
            "status": resp.status if resp else None,
            "hasScriptTag": "<script" in fam_html.lower(),
            "legacyPaperColors": any(c in fam_html for c in ("#f3f0e7", "#fffdf8", "Noto Serif SC", "Songti SC")),
            "newPalette": "#f2f4f1" in fam_html and "#24415f" in fam_html,
            "title": fam.title(),
        }
        fam.set_viewport_size({"width": 1440, "height": 1000})
        fam.screenshot(path=str(shots / "06-family-handoff-desktop.png"))
        fam.set_viewport_size({"width": 390, "height": 844})
        fam.screenshot(path=str(shots / "07-family-handoff-mobile.png"))
        ctx.close()

        # 5) Responsive overflow audit across key routes
        paths = ["/overview", "/assets", first_asset_href, "/planning", "/deliverables", "/quick-check", "/first-day", "/procedures", "/policies", "/automation", "/settings/connections"]
        widths = [320, 390, 768, 1440]
        audit = []
        for w in widths:
            actx, apg = new_page(browser, w, 900)
            for path in paths:
                apg.goto(args.base + path, wait_until="networkidle")
                apg.wait_for_timeout(350)
                metrics = apg.evaluate("() => ({sw: document.documentElement.scrollWidth, iw: window.innerWidth, title: document.title})")
                audit.append({"width": w, "path": path, "scrollWidth": metrics["sw"], "overflow": metrics["sw"] > metrics["iw"]})
            actx.close()
        result["responsiveAudit"] = {"checks": len(audit), "overflowCount": sum(1 for a in audit if a["overflow"]), "overflows": [a for a in audit if a["overflow"]]}
        browser.close()

    result["consoleErrors"] = errors[:10]
    result["pass"] = (
        result["overview"]["scoreBefore"] == "81"
        and result["overview"]["scoreAfterApproval"] == "89"
        and not result["overview"]["overflow"]
        and result["assets"]["rows"] >= 1
        and not result["assets"]["overflow"]
        and not result["familyPage"]["hasScriptTag"]
        and not result["familyPage"]["legacyPaperColors"]
        and result["familyPage"]["newPalette"]
        and not result["mobileOverview"]["overflow"]
        and not result["mobileAssets"]["overflow"]
        and result["dark"]["overflow"] is False
        and result["responsiveAudit"]["overflowCount"] == 0
        and not errors
    )
    out = Path(args.json_out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0 if result["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
