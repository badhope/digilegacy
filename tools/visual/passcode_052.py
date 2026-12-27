#!/usr/bin/env python3
"""Family passcode acceptance on a real server + real Chromium (introduced in 0.0.52).

Checks the owner card (set / update / clear), the zero-script gate page on
desktop and mobile, wrong-code rejection, successful unlock, and that clearing
the passcode restores plain link access. Writes evidence JSON + screenshots.
"""
from __future__ import annotations

import argparse
import json
import os
import urllib.error
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]
CHROMIUM = os.environ.get("CHROMIUM_PATH", "/usr/local/bin/chromium")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="http://127.0.0.1:8866")
    ap.add_argument("--token", required=True)
    ap.add_argument("--shots-dir", default=str(ROOT / "docs/assets/screenshots/0.0.53"))
    ap.add_argument("--json-out", default=str(ROOT / "docs/operations/measurements/passcode-0.0.53-2026-12-27.json"))
    args = ap.parse_args()
    shots = Path(args.shots_dir)
    shots.mkdir(parents=True, exist_ok=True)
    errors: list[str] = []
    try:
        with __import__("urllib.request").request.urlopen(f"{args.base.rstrip('/')}/api/v1/health", timeout=5) as resp:
            health = __import__("json").loads(resp.read().decode("utf-8"))
        version = health.get("data", {}).get("version", "unknown")
    except Exception:
        version = "unknown"
    result: dict = {"version": version, "capturedAt": datetime.now(timezone.utc).isoformat(), "base": args.base}
    auth = {"Content-Type": "application/json", "Authorization": f"Bearer {args.token}"}

    def api(method: str, path: str, body: dict | None = None):
        data = json.dumps(body).encode() if body is not None else None
        req = urllib.request.Request(args.base + path, data=data, method=method, headers=auth)
        try:
            with urllib.request.urlopen(req, timeout=15) as resp:
                return json.loads(resp.read().decode())
        except urllib.error.HTTPError as exc:
            return json.loads(exc.read().decode())

    def raw_get(url: str):
        try:
            with urllib.request.urlopen(url, timeout=15) as resp:
                return resp.status, resp.read().decode()
        except urllib.error.HTTPError as exc:
            return exc.code, exc.read().decode()

    api("POST", "/api/v1/demo/reset", {})
    api("POST", "/api/v1/demo/load", {})
    api("POST", "/api/v1/handoff/passcode", {"passcode": ""})
    trigger = api("POST", "/api/v1/demo/trigger", {})
    family_path = trigger["data"]["familyPath"]
    family_url = args.base + family_path
    code, html = raw_get(family_url)
    result["before"] = {"status": code, "hasScript": "<script" in html, "showsFamily": "林建国" in html}

    def new_page(browser, width: int, height: int):
        ctx = browser.new_context(viewport={"width": width, "height": height})
        ctx.add_init_script(
            "try{localStorage.setItem('digilegacy.locale','zh-CN');"
            "localStorage.setItem('digilegacy.theme','light');"
            "sessionStorage.setItem('digilegacy.writeToken',%s)}catch(e){}" % json.dumps(args.token)
        )
        pg = ctx.new_page()
        def on_console(m):
            if m.type != "error":
                return
            location = m.location or {}
            if "/family/" in location.get("url", "") and "401" in m.text:
                return  # expected gate response before the passcode is entered
            errors.append(f"console:{m.text}")

        pg.on("console", on_console)
        pg.on("pageerror", lambda e: errors.append(f"pageerror:{e}"))
        return ctx, pg

    with sync_playwright() as p:
        browser = p.chromium.launch(headless=True, executable_path=CHROMIUM, args=["--no-sandbox"])

        # 1) Owner sets passcode on the deliverables page.
        ctx, pg = new_page(browser, 1440, 1000)
        pg.goto(args.base + "/deliverables", wait_until="networkidle")
        pg.wait_for_selector(".handoff-passcode", timeout=15000)
        pg.wait_for_timeout(500)
        pg.locator(".handoff-section").scroll_into_view_if_needed()
        pg.wait_for_timeout(300)
        pg.screenshot(path=str(shots / "01-deliverables-passcode-off.png"), full_page=False)
        pg.locator("#handoff-passcode-input").fill("123")
        pg.locator(".handoff-passcode-form button").first.click()
        pg.wait_for_timeout(200)
        invalid_msg = pg.locator(".handoff-passcode .handoff-error").inner_text() if pg.locator(".handoff-passcode .handoff-error").count() else ""
        pg.locator("#handoff-passcode-input").fill("246810")
        pg.locator(".handoff-passcode-form button").first.click()
        pg.wait_for_selector(".handoff-passcode >> text=已开启", timeout=10000)
        pg.wait_for_timeout(400)
        pg.locator(".handoff-section").scroll_into_view_if_needed()
        pg.screenshot(path=str(shots / "02-deliverables-passcode-on.png"), full_page=False)
        owner_text = pg.locator(".handoff-passcode").inner_text()
        status_on = api("GET", "/api/v1/handoff")["data"]
        result["owner"] = {
            "invalidMessage": invalid_msg.strip(),
            "passcodeEnabled": status_on.get("passcodeEnabled"),
            "showsOn": "已开启" in owner_text,
            "showsSaved": "口令已设置" in owner_text,
            "overflow": pg.evaluate("document.documentElement.scrollWidth > window.innerWidth"),
            "screens": ["01-deliverables-passcode-off.png", "02-deliverables-passcode-on.png"],
        }

        # 2) Desktop gate: no content before code; wrong code rejected; right code opens.
        code, gate_html = raw_get(family_url)
        ctx2, gate = new_page(browser, 1200, 900)
        resp = gate.goto(family_url, wait_until="load")
        gate.wait_for_selector("#family-code", timeout=10000)
        gate.screenshot(path=str(shots / "03-family-passcode-gate.png"))
        gate_text = gate.locator("body").inner_text()
        result["gate"] = {
            "httpStatus": resp.status if resp else None,
            "leaksBeforeCode": ("林建国" in gate_text) or ("sister@example.com" in gate_text),
            "hasScript": gate.locator("script").count(),
            "hasForm": gate.locator("form").count() == 1,
            "rawStatus": code,
            "rawHasScript": "<script" in gate_html,
            "rawLeaksBeforeCode": ("林建国" in gate_html) or ("sister@example.com" in gate_html),
        }
        gate.fill("#family-code", "000000")
        gate.click("button[type=submit]")
        gate.wait_for_selector(".gate-error", timeout=10000)
        wrong_text = gate.locator(".gate-error").inner_text()
        gate.fill("#family-code", "246810")
        gate.click("button[type=submit]")
        gate.wait_for_selector("text=林建国", timeout=10000)
        gate.wait_for_timeout(300)
        unlocked_text = gate.locator("body").inner_text()
        gate.screenshot(path=str(shots / "05-family-unlocked.png"))
        result["unlock"] = {
            "wrongMessage": wrong_text.strip(),
            "showsFamily": "林建国" in unlocked_text,
            "hasScript": gate.locator("script").count(),
            "overflow": gate.evaluate("document.documentElement.scrollWidth > window.innerWidth"),
        }

        # 3) Mobile gate: 390px no overflow, zero script.
        ctx3, mobile = new_page(browser, 390, 844)
        resp = mobile.goto(family_url, wait_until="load")
        mobile.wait_for_selector("#family-code", timeout=10000)
        mobile.screenshot(path=str(shots / "04-family-passcode-gate-mobile.png"))
        result["mobileGate"] = {
            "httpStatus": resp.status if resp else None,
            "overflow": mobile.evaluate("document.documentElement.scrollWidth > window.innerWidth"),
            "hasScript": mobile.locator("script").count(),
            "width": mobile.evaluate("document.documentElement.scrollWidth"),
        }

        # 4) Owner clears passcode; plain link works again.
        pg.locator(".handoff-passcode-form button").nth(1).click()
        pg.wait_for_selector(".handoff-passcode >> text=当前未设置", timeout=10000)
        pg.wait_for_timeout(300)
        pg.screenshot(path=str(shots / "06-deliverables-passcode-cleared.png"))
        code_after, html_after = raw_get(family_url)
        result["after"] = {
            "status": code_after,
            "showsFamily": "林建国" in html_after,
            "hasScript": "<script" in html_after,
            "uiOff": "当前未设置" in pg.locator(".handoff-passcode").inner_text(),
            "showsCleared": "口令已关闭" in pg.locator(".handoff-passcode").inner_text(),
            "apiEnabled": api("GET", "/api/v1/handoff")["data"].get("passcodeEnabled"),
        }

        # 5) Mobile deliverables: passcode card stacks without overflow.
        pg.set_viewport_size({"width": 390, "height": 844})
        pg.goto(args.base + "/deliverables", wait_until="networkidle")
        pg.wait_for_selector(".handoff-passcode", timeout=10000)
        pg.locator(".handoff-section").scroll_into_view_if_needed()
        pg.wait_for_timeout(300)
        pg.screenshot(path=str(shots / "07-deliverables-passcode-mobile.png"))
        result["mobileOwner"] = {
            "overflow": pg.evaluate("document.documentElement.scrollWidth > window.innerWidth"),
            "cardPresent": pg.locator(".handoff-passcode").is_visible(),
        }
        ctx.close(); ctx2.close(); ctx3.close()
        browser.close()

    passed = (
        result["before"]["status"] == 200
        and result["before"]["showsFamily"]
        and not result["before"]["hasScript"]
        and result["owner"]["passcodeEnabled"] is True
        and result["owner"]["showsOn"] and result["owner"]["showsSaved"]
        and result["owner"]["overflow"] is False
        and result["gate"]["httpStatus"] == 401
        and result["gate"]["leaksBeforeCode"] is False
        and result["gate"]["rawStatus"] == 401
        and result["gate"]["rawLeaksBeforeCode"] is False
        and result["gate"]["hasScript"] == 0 and result["gate"]["rawHasScript"] is False
        and result["gate"]["hasForm"]
        and "口令不正确" in result["unlock"]["wrongMessage"]
        and result["unlock"]["showsFamily"] and result["unlock"]["hasScript"] == 0
        and result["unlock"]["overflow"] is False
        and result["mobileGate"]["httpStatus"] == 401
        and result["mobileGate"]["overflow"] is False
        and result["mobileGate"]["hasScript"] == 0
        and result["after"]["status"] == 200 and result["after"]["showsFamily"]
        and not result["after"]["hasScript"] and result["after"]["uiOff"] and result["after"]["showsCleared"]
        and result["after"]["apiEnabled"] is False
        and result["mobileOwner"]["overflow"] is False and result["mobileOwner"]["cardPresent"]
        and "注入" not in result["owner"]["invalidMessage"]
        and "6–12" in result["owner"]["invalidMessage"]
        and not errors
    )
    result["errors"] = errors
    result["pass"] = passed
    result["screenshots"] = sorted(p.name for p in shots.glob("*.png"))
    Path(args.json_out).parent.mkdir(parents=True, exist_ok=True)
    Path(args.json_out).write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")
    print(json.dumps({"pass": passed, "errors": errors[:5], "owner": result["owner"], "gate": result["gate"]}, ensure_ascii=False))
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
