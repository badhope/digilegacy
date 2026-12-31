#!/usr/bin/env python3
"""R6 end-to-end check: contract fixtures/OpenAPI + route a11y (title/focus) + reactive reduced-motion."""
import json
import os
import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path

import requests
from playwright.sync_api import sync_playwright

REPO = Path(__file__).resolve().parents[2]
SHOTS = Path(os.environ.get("DG_BENCH_SHOTS", "/tmp/dg-r6-shots"))
TMP = Path("/tmp/dg-r6-check")
TOKEN = "r6-ui-check-token"
PASSWORD = "DigiLegacy-ui-check-1"

RESULTS = []


def check(name, condition, detail=""):
    RESULTS.append({"name": name, "ok": bool(condition), "detail": str(detail)[:400]})
    print(("PASS " if condition else "FAIL ") + name + (f" :: {detail}" if detail and not condition else ""))


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def contract_checks():
    openapi = json.loads((REPO / "contracts/openapi.json").read_text())
    schemes = openapi["components"].get("securitySchemes", {})
    check("openapi has bearerAuth securityScheme", schemes.get("bearerAuth", {}).get("scheme") == "bearer", schemes)
    ops = [(p, m, op) for p, ms in openapi["paths"].items() for m, op in ms.items()]
    secured = [(p, m) for p, m, op in ops if op.get("security")]
    check("openapi marks write ops with bearerAuth", len(secured) > 0 and all(
        op.get("x-permission") == "write" for _, _, op in ops if op.get("security")), len(secured))
    check("openapi leaves read/draft ops open", all(
        not op.get("security") for _, _, op in ops if op.get("x-permission") != "write"))
    check("every secured op documents 401", all("401" in op["responses"] for _, _, op in ops if op.get("security")))
    check("no insecure op documents 401", all("401" not in op["responses"] for _, _, op in ops if not op.get("security")))
    ok_resp = openapi["paths"]["/api/v1/overview"]["get"]["responses"]["200"]
    schema = ok_resp["content"]["application/json"]["schema"]
    check("200 envelope requires details+traceId and consts success/code",
          set(schema["required"]) == {"success", "code", "message", "data", "details", "traceId"}
          and schema["properties"]["success"].get("const") is True
          and schema["properties"]["code"].get("const") == "OK", schema["required"])
    err = openapi["components"]["schemas"].get("ErrorEnvelope", {})
    check("ErrorEnvelope schema present with 20-code enum + const success/code + null data",
          err.get("properties", {}).get("success", {}).get("const") is False
          and err["properties"]["data"].get("type") == "null"
          and len(err["properties"]["code"].get("enum", [])) == 20
          and "OK" not in err["properties"]["code"]["enum"], len(err["properties"]["code"].get("enum", [])))
    err_ref_ok = all(
        any(v.get("content", {}).get("application/json", {}).get("schema", {}).get("$ref") == "#/components/schemas/ErrorEnvelope"
            for k, v in op["responses"].items() if str(k).startswith(("4", "5")))
        for _, _, op in ops if any(str(k).startswith(("4", "5")) for k in op["responses"]))
    check("all 4xx/5xx responses reference ErrorEnvelope", err_ref_ok)
    check("operations link CLI/Tool/MCP/Agent entry points",
          all(all(k in op for k in ("x-cli", "x-tool", "x-mcp", "x-agent")) for _, _, op in ops))
    check("top-level tags list all domains",
          len(openapi.get("tags", [])) == 13 and openapi["tags"][0]["name"] == "assets", openapi.get("tags"))
    cc = subprocess.run(["node", "tools/contract-check.mjs"], cwd=REPO, capture_output=True, text=True)
    check("contract-check passes", cc.returncode == 0 and "OK" in cc.stdout, cc.stdout + cc.stderr)
    ac = subprocess.run(["node", "tools/arch-check.mjs"], cwd=REPO, capture_output=True, text=True)
    check("arch-check passes with fixture + version notes",
          ac.returncode == 0 and "version lock: Cargo.toml == web/package.json (0.0.63)" in ac.stdout
          and "56/56 conform" in ac.stdout, ac.stdout[-500:] + ac.stderr)


def ui_checks(tmp):
    port = free_port()
    env = os.environ.copy()
    env.update({
        "DIGILEGACY_BIND": f"127.0.0.1:{port}",
        "DIGILEGACY_DB": str(tmp / "ui.db"),
        "DIGILEGACY_DB_KEY_FILE": str(tmp / "ui.db.key"),
        "DIGILEGACY_CONFIG_KEY_FILE": str(tmp / "ui.config.key"),
        "DIGILEGACY_API_TOKEN": TOKEN,
        "DIGILEGACY_WEB_DIR": str(REPO / "web/dist"),
    })
    server = subprocess.Popen(
        [str(REPO / "target/debug/digilegacy-server")],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env, cwd=str(REPO),
    )
    base = f"http://127.0.0.1:{port}"
    try:
        for _ in range(120):
            try:
                if requests.get(base + "/", timeout=1).status_code == 200:
                    break
            except Exception:
                pass
            time.sleep(0.25)
        else:
            check("server started", False)
            return

        # HTTP envelope shape + write-token gate, matching what OpenAPI now declares.
        read = requests.get(base + "/api/v1/overview", timeout=10)
        rj = read.json()
        check("read command answers 200 with full envelope keys",
              read.status_code == 200 and rj.get("success") is True and rj.get("code") == "OK"
              and {"success", "code", "message", "data", "details", "traceId"} <= set(rj), list(rj))
        openapi = json.loads((REPO / "contracts/openapi.json").read_text())
        write_post = next(p for p, ms in openapi["paths"].items()
                          if "post" in ms and ms["post"].get("security") and "{" not in p)
        no_token = requests.post(base + write_post, json={}, timeout=10)
        nj = no_token.json()
        check("write command without token -> 401 AUTH_REQUIRED envelope",
              no_token.status_code == 401 and nj.get("success") is False and nj.get("code") == "AUTH_REQUIRED"
              and nj.get("data") is None and "details" in nj and "traceId" in nj, nj)
        bad_token = requests.post(base + write_post, headers={"Authorization": "Bearer wrong"}, json={}, timeout=10)
        check("write command with wrong token -> 401 AUTH_REQUIRED",
              bad_token.status_code == 401 and bad_token.json().get("code") == "AUTH_REQUIRED", bad_token.text[:200])

        init = requests.post(base + "/api/v1/security/init",
                             headers={"Authorization": f"Bearer {TOKEN}"},
                             json={"password": PASSWORD}, timeout=10)
        check("security init ok", init.status_code == 200, init.text[:200])

        SHOTS.mkdir(parents=True, exist_ok=True)
        with sync_playwright() as pw:
            browser = pw.chromium.launch(executable_path="/usr/local/bin/chromium", args=["--no-sandbox"])

            def run_viewport(name, width, height):
                context = browser.new_context(viewport={"width": width, "height": height}, locale="zh-CN")
                page = context.new_page()
                errors = []
                page.on("pageerror", lambda err: errors.append(str(err)))
                page.on("console", lambda msg: errors.append(msg.text) if msg.type == "error" else None)
                page.goto(f"{base}/overview", wait_until="networkidle")
                page.wait_for_selector("#main", timeout=15000)
                page.wait_for_function("document.querySelector('[data-ambient]') !== null", timeout=15000)

                check(f"[{name}] initial route sets document.title", page.title() == "总览 · DigiLegacy", page.title())
                check(f"[{name}] first navigation does not steal focus",
                      page.evaluate("document.activeElement && document.activeElement.id") != "main")
                check(f"[{name}] ambient starts live without reduced-motion",
                      page.get_attribute("[data-ambient]", "data-ambient") == "live")

                # OS toggle -> reduce: canvas stops + becomes static, WebGL scene falls back to still image.
                page.emulate_media(reduced_motion="reduce")
                page.wait_for_function(
                    "document.querySelector('[data-ambient]')?.getAttribute('data-ambient') === 'static' && "
                    "document.querySelector('.ambient-canvas')?.classList.contains('is-static')", timeout=5000)
                check(f"[{name}] runtime reduced-motion stops ambient canvas",
                      page.evaluate("document.querySelector('.ambient-canvas').classList.contains('is-static')"))
                page.wait_for_function(
                    "document.querySelector('[data-scene=\"handoff\"]')?.getAttribute('data-webgl') === 'fallback'", timeout=5000)
                check(f"[{name}] runtime reduced-motion switches handoff scene to static fallback",
                      page.get_attribute("[data-scene='handoff']", "data-webgl") == "fallback")
                page.screenshot(path=str(SHOTS / f"r6-{name}-overview-reduced.png"))

                # Toggle back -> ambient canvas resumes (HandoffScene intentionally stays on the still image).
                page.emulate_media(reduced_motion="no-preference")
                page.wait_for_function(
                    "document.querySelector('[data-ambient]')?.getAttribute('data-ambient') === 'live' && "
                    "!document.querySelector('.ambient-canvas')?.classList.contains('is-static')", timeout=5000)
                check(f"[{name}] runtime no-preference resumes ambient canvas",
                      page.evaluate("!document.querySelector('.ambient-canvas').classList.contains('is-static')"))

                # In-app navigation: title follows route, focus lands on #main.
                link = page.locator('.top-tabs button:visible, .mobile-dock button:visible').filter(has_text="资产").first
                link.focus()
                check(f"[{name}] nav button holds focus before activation",
                      page.evaluate("document.activeElement?.textContent?.includes('资产')") is True)
                link.click()
                page.wait_for_url("**/assets", timeout=10000)
                page.wait_for_function("document.title === '资产 · DigiLegacy'", timeout=5000)
                page.wait_for_function("document.activeElement && document.activeElement.id === 'main'", timeout=5000)
                check(f"[{name}] navigation updates document.title", page.title() == "资产 · DigiLegacy", page.title())
                check(f"[{name}] navigation moves focus to #main",
                      page.evaluate("document.activeElement.id") == "main")
                page.wait_for_timeout(400)
                page.screenshot(path=str(SHOTS / f"r6-{name}-assets.png"))

                # Locale switch re-applies the title in the new language.
                page.locator(".locale-button").click()
                page.wait_for_function("document.title === 'Assets · DigiLegacy'", timeout=5000)
                check(f"[{name}] locale switch refreshes document.title", page.title() == "Assets · DigiLegacy", page.title())

                overflow = page.evaluate("document.documentElement.scrollWidth - window.innerWidth")
                check(f"[{name}] no horizontal overflow", overflow <= 0, overflow)
                check(f"[{name}] no console/page errors", not errors, errors[:3])
                context.close()

            run_viewport("01-desktop", 1440, 960)
            run_viewport("02-mobile", 390, 844)
            browser.close()
    finally:
        server.terminate()
        try:
            server.wait(timeout=4)
        except Exception:
            server.kill()


def main():
    if TMP.exists():
        shutil.rmtree(TMP)
    TMP.mkdir(parents=True)
    contract_checks()
    ui_checks(TMP)
    passed = sum(1 for r in RESULTS if r["ok"])
    total = len(RESULTS)
    print(f"\nR6 E2E: {passed}/{total} PASS")
    SHOTS.mkdir(parents=True, exist_ok=True)
    (SHOTS / "result.json").write_text(json.dumps({"passed": passed, "total": total, "results": RESULTS}, ensure_ascii=False, indent=2))
    sys.exit(0 if passed == total else 1)


if __name__ == "__main__":
    main()
