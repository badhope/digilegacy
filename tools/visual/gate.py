#!/usr/bin/env python3
"""Self-contained browser gate for DigiLegacy.

Starts an isolated server with a temporary vault, initializes it, loads the
sample family, then verifies critical pages, WebGL/fallback behaviour, and the
passcode / backup-import API flows in real Chromium.

Usage:
    python3 tools/visual/gate.py [--server-bin target/debug/digilegacy-server]
                                 [--json-out docs/operations/measurements/gate.json]
                                 [--screenshots-dir /tmp/dg-gate-shots]
"""

from __future__ import annotations

import argparse
import io
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from datetime import datetime, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def http_json(
    base: str,
    method: str,
    path: str,
    token: str | None = None,
    body: dict | None = None,
    timeout: float = 15.0,
) -> tuple[int, dict | str]:
    data = None if body is None else json.dumps(body).encode("utf-8")
    req = urllib.request.Request(base + path, data=data, method=method)
    if data is not None:
        req.add_header("Content-Type", "application/json")
    if token:
        req.add_header("Authorization", f"Bearer {token}")
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            raw = resp.read().decode("utf-8", "replace")
            try:
                return resp.status, json.loads(raw)
            except json.JSONDecodeError:
                return resp.status, raw
    except urllib.error.HTTPError as exc:
        raw = exc.read().decode("utf-8", "replace")
        try:
            return exc.code, json.loads(raw)
        except json.JSONDecodeError:
            return exc.code, raw


def http_form(base: str, path: str, code: str) -> tuple[int, dict[str, str], str]:
    req = urllib.request.Request(
        base + path,
        data=f"code={code}".encode("utf-8"),
        method="POST",
        headers={"Content-Type": "application/x-www-form-urlencoded"},
    )
    try:
        with urllib.request.urlopen(req, timeout=15) as resp:
            return resp.status, dict(resp.headers), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as exc:
        return exc.code, dict(exc.headers), exc.read().decode("utf-8", "replace")


def wait_health(base: str, timeout: float = 20.0) -> dict:
    deadline = time.time() + timeout
    last = ""
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(base + "/api/v1/health", timeout=1.5) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except Exception as exc:  # noqa: BLE001
            last = str(exc)
            time.sleep(0.25)
    raise RuntimeError(f"server did not become healthy: {last}")


def mean_diff(a: Image.Image, b: Image.Image) -> float:
    diff = ImageChops.difference(a.convert("RGB"), b.convert("RGB"))
    hist = diff.histogram()
    total = sum(i * count for i, count in enumerate(hist[:256]))
    for band in range(1, 3):
        total += sum(i * count for i, count in enumerate(hist[band * 256 : (band + 1) * 256]))
    pixels = diff.size[0] * diff.size[1] * 3
    return round(total / max(1, pixels), 4)


def init_script(token: str, theme: str = "light", locale: str = "zh-CN") -> str:
    return (
        "try{"
        f"localStorage.setItem('digilegacy.locale','{locale}');"
        f"localStorage.setItem('digilegacy.theme','{theme}');"
        "sessionStorage.setItem('digilegacy.setupSkipped','1');"
        f"sessionStorage.setItem('digilegacy.writeToken',{json.dumps(token)});"
        "}catch(e){}"
    )


def check_routes(browser, base: str, token: str, results: list[dict], shots_dir: Path | None) -> bool:
    routes = [
        ("overview", "/overview"),
        ("assets", "/assets"),
        ("procedures", "/procedures"),
        ("first-day", "/first-day"),
        ("policies", "/policies"),
        ("deliverables", "/deliverables"),
        ("settings-security", "/settings/security"),
        ("settings-connections", "/settings/connections"),
    ]
    contexts = [
        ("desktop", {"width": 1440, "height": 1000}, False, routes),
        ("mobile", {"width": 390, "height": 844}, True, routes[:6] + [("settings-security", "/settings/security")]),
    ]
    ok = True
    for label, viewport, mobile, route_list in contexts:
        ctx = browser.new_context(
            viewport=viewport,
            is_mobile=mobile,
            has_touch=mobile,
            device_scale_factor=1,
        )
        ctx.add_init_script(init_script(token))
        page = ctx.new_page()
        errors: list[str] = []
        page.on("pageerror", lambda err, bucket=errors: bucket.append(f"pageerror: {err}"))
        page.on(
            "console",
            lambda msg, bucket=errors: bucket.append(f"console: {msg.text}")
            if msg.type == "error"
            else None,
        )
        for name, path in route_list:
            errors.clear()
            page.goto(base + path, wait_until="networkidle", timeout=30000)
            page.wait_for_timeout(500)
            if name == "overview":
                page.wait_for_function(
                    "document.querySelector('.hs-stage')?.dataset.webgl === 'ready'",
                    timeout=20000,
                )
            info = page.evaluate(
                """() => ({
                  sw: document.documentElement.scrollWidth,
                  iw: window.innerWidth,
                  scene: document.querySelector('.hs-stage')?.dataset.webgl || null,
                  ambient: document.querySelector('.ambient')?.dataset.ambient || null,
                  importInput: !!document.querySelector('#backup-import-file'),
                  overflowers: [...document.querySelectorAll('button, a, input')]
                    .filter((el) => {
                      const cs = getComputedStyle(el);
                      if (cs.visibility === 'hidden' || cs.display === 'none') return false;
                      const r = el.getBoundingClientRect();
                      if (r.width <= 0 || r.height <= 0) return false;
                      return r.right > window.innerWidth + 2 || r.left < -2;
                    })
                    .slice(0, 5)
                    .map((el) => (el.id || el.getAttribute('aria-label') || el.textContent || el.tagName)
                      .trim().slice(0, 40)),
                })"""
            )
            passed = (
                info["sw"] <= info["iw"] + 1
                and not errors
                and not info["overflowers"]
            )
            if name == "settings-security":
                passed = passed and info["importInput"]
            if label == "desktop" and name == "overview":
                passed = passed and info["scene"] == "ready" and info["ambient"] == "live"
            if shots_dir is not None:
                shots_dir.mkdir(parents=True, exist_ok=True)
                page.screenshot(path=str(shots_dir / f"{label}-{name}.png"))
            results.append(
                {
                    "context": label,
                    "route": path,
                    "pass": passed,
                    "scrollWidth": info["sw"],
                    "innerWidth": info["iw"],
                    "scene": info["scene"],
                    "ambient": info["ambient"],
                    "importInput": info["importInput"],
                    "overflowers": info["overflowers"],
                    "errors": list(errors),
                }
            )
            if not passed:
                ok = False
        ctx.close()
    return ok


def start_fake_local_model():
    """A tiny OpenAI-compatible server used to prove the keyless local-model path."""
    records: list[dict] = []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_args):
            return

        def _send(self, code: int, payload: dict) -> None:
            data = json.dumps(payload).encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            records.append(
                {
                    "method": "GET",
                    "path": self.path,
                    "auth": self.headers.get("Authorization"),
                }
            )
            if self.path == "/v1/models":
                self._send(
                    200,
                    {
                        "object": "list",
                        "data": [{"id": "gate-local-model", "object": "model"}],
                    },
                )
            else:
                self._send(404, {"error": "not found"})

        def do_POST(self):
            length = int(self.headers.get("Content-Length", "0") or "0")
            if length:
                self.rfile.read(length)
            records.append(
                {
                    "method": "POST",
                    "path": self.path,
                    "auth": self.headers.get("Authorization"),
                }
            )
            if self.path == "/v1/chat/completions":
                content = json.dumps(
                    {"steps": [{"tool": "overview.get", "args": {}}]}
                )
                self._send(
                    200,
                    {
                        "id": "chatcmpl-gate",
                        "object": "chat.completion",
                        "choices": [
                            {
                                "index": 0,
                                "message": {"role": "assistant", "content": content},
                                "finish_reason": "stop",
                            }
                        ],
                        "usage": {
                            "prompt_tokens": 8,
                            "completion_tokens": 4,
                            "total_tokens": 12,
                        },
                    },
                )
            else:
                self._send(404, {"error": "not found"})

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = int(server.server_address[1])
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, port, records


def check_local_model(
    base: str,
    token: str,
    chromium: str,
    fake_port: int,
    records: list[dict],
    result: dict,
) -> bool:
    with sync_playwright() as pw:
        browser = pw.chromium.launch(
            headless=True, executable_path=chromium, args=["--no-sandbox"]
        )
        ctx = browser.new_context(
            viewport={"width": 390, "height": 844},
            is_mobile=True,
            has_touch=True,
            device_scale_factor=1,
        )
        ctx.add_init_script(init_script(token))
        page = ctx.new_page()
        errors: list[str] = []
        page.on("pageerror", lambda err, bucket=errors: bucket.append(str(err)))
        page.goto(base + "/settings/connections", wait_until="networkidle", timeout=30000)
        card = page.locator(".local-service-card")
        card.first.wait_for(timeout=12000)
        card_text = card.first.inner_text()
        card.locator("button.solid-mini").click()
        page.wait_for_function(
            "document.querySelector('.local-model-block .connection-notice')?.textContent?.includes('已设为规划模型')",
            timeout=12000,
        )
        notice = (
            page.locator(".local-model-block .connection-notice").first.inner_text()
        )
        browser.close()

    _status, harness = http_json(base, "GET", "/api/v1/agent/harness", token)
    planner = harness.get("data", {}).get("planner", {}) if isinstance(harness, dict) else {}
    _status, plan = http_json(
        base, "POST", "/api/v1/agent/plan", token, {"task": "读取概览", "maxSteps": 3}
    )
    plan_data = plan.get("data", {}) if isinstance(plan, dict) else {}
    steps = plan_data.get("steps", [])
    paths = [(item.get("method"), item.get("path")) for item in records]
    auth_headers = [item.get("auth") for item in records]
    result.update(
        {
            "serviceCard": "Ollama" in card_text and f"127.0.0.1:{fake_port}/v1" in card_text,
            "savedNotice": notice,
            "planner": {
                "configured": planner.get("configured"),
                "model": planner.get("model"),
                "source": planner.get("source"),
                "timeoutSecs": planner.get("timeoutSecs"),
                "endpointHost": planner.get("endpointHost"),
            },
            "planModel": plan_data.get("model"),
            "planTool": steps[0].get("tool") if steps else None,
            "probeCalls": paths[:6],
            "authHeaderOmitted": all(value in (None, "") for value in auth_headers),
            "pageErrors": errors[:2],
            "pass": bool(
                "Ollama" in card_text
                and f"127.0.0.1:{fake_port}/v1" in card_text
                and planner.get("configured") is True
                and planner.get("model") == "gate-local-model"
                and planner.get("source") == "stored"
                and planner.get("timeoutSecs") == 180
                and plan_data.get("model") == "gate-local-model"
                and steps
                and steps[0].get("tool") == "overview.get"
                and ("GET", "/v1/models") in paths
                and ("POST", "/v1/chat/completions") in paths
                and all(value in (None, "") for value in auth_headers)
                and not errors
            ),
        }
    )
    return bool(result["pass"])


def check_mobile_agent(base: str, token: str, chromium: str, result: dict) -> bool:
    """On a phone the topbar Agent button is hidden; the command palette must open it."""
    with sync_playwright() as pw:
        browser = pw.chromium.launch(
            headless=True, executable_path=chromium, args=["--no-sandbox"]
        )
        ctx = browser.new_context(
            viewport={"width": 390, "height": 844},
            is_mobile=True,
            has_touch=True,
            device_scale_factor=1,
        )
        ctx.add_init_script(init_script(token))
        page = ctx.new_page()
        errors: list[str] = []
        page.on("pageerror", lambda err, bucket=errors: bucket.append(str(err)))
        page.goto(base + "/overview", wait_until="networkidle", timeout=30000)
        page.wait_for_timeout(500)
        topbar_agent_hidden = not page.locator(".topbar .agent-trigger").is_visible()
        page.locator(".search-trigger").click()
        page.locator(".palette-row").first.wait_for(timeout=5000)
        rows = page.locator(".palette-row")
        labels = rows.all_inner_texts()
        agent_row = None
        for index, label in enumerate(labels):
            if any(token in label for token in ("Agent", "打开智能助手", "Open assistant")):
                agent_row = index
                break
        opened = False
        drawer_text = ""
        if agent_row is not None:
            rows.nth(agent_row).click()
            page.locator(".agent-drawer").wait_for(timeout=5000)
            opened = page.locator(".agent-drawer").is_visible()
            drawer_text = page.locator(".agent-drawer").inner_text()[:120]
        palette_closed = not page.locator(".palette-panel").is_visible()
        browser.close()
    result.update(
        {
            "topbarAgentHiddenOnMobile": topbar_agent_hidden,
            "paletteHasAgentAction": agent_row is not None,
            "drawerOpened": opened,
            "paletteClosed": palette_closed,
            "drawerText": drawer_text,
            "pageErrors": errors[:2],
            "pass": bool(topbar_agent_hidden and agent_row is not None and opened and palette_closed and not errors),
        }
    )
    return bool(result["pass"])


def check_scene(browser, base: str, token: str, result: dict) -> bool:
    ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
    ctx.add_init_script(init_script(token))
    page = ctx.new_page()
    page.goto(base + "/overview", wait_until="networkidle", timeout=30000)
    page.wait_for_function(
        "document.querySelector('.hs-stage')?.dataset.webgl === 'ready'",
        timeout=20000,
    )
    page.wait_for_timeout(700)
    stage = page.locator(".hs-stage")
    box = stage.bounding_box()
    first = Image.open(io.BytesIO(stage.screenshot())).convert("RGB")
    page.wait_for_timeout(650)
    second = Image.open(io.BytesIO(stage.screenshot())).convert("RGB")
    idle = mean_diff(first, second)
    cx, cy = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
    page.mouse.move(cx, cy)
    page.mouse.down()
    page.mouse.move(cx + 65, cy + 12, steps=6)
    page.wait_for_timeout(80)
    page.mouse.up()
    page.wait_for_timeout(100)
    dragged = Image.open(io.BytesIO(stage.screenshot())).convert("RGB")
    drag_diff = mean_diff(second, dragged)
    aria = page.locator(".hs-canvas").get_attribute("aria-label") or ""
    assets_ok = True
    for path in [
        "/textures/dawn-pano.webp",
        "/textures/ceramic-normal.webp",
        "/illustrations/hero-webgl-still.webp",
    ]:
        try:
            with urllib.request.urlopen(base + path, timeout=5) as resp:
                assets_ok = assets_ok and resp.status == 200 and len(resp.read()) > 1000
        except Exception:  # noqa: BLE001
            assets_ok = False
    ctx.close()
    result.update(
        {
            "state": "ready",
            "idleDiff": idle,
            "dragDiff": drag_diff,
            "ariaHasCounts": "6" in aria,
            "assetsOk": assets_ok,
            "pass": idle > 0.2 and drag_diff > 0.5 and "6" in aria and assets_ok,
        }
    )
    return bool(result["pass"])


def check_fallbacks(pw, base: str, token: str, result: dict) -> bool:
    chromium = os.environ.get("CHROMIUM", "/usr/local/bin/chromium")
    # Reduced motion
    browser = pw.chromium.launch(headless=True, executable_path=chromium, args=["--no-sandbox"])
    ctx = browser.new_context(viewport={"width": 1440, "height": 1000}, reduced_motion="reduce")
    ctx.add_init_script(init_script(token))
    page = ctx.new_page()
    page.goto(base + "/overview", wait_until="networkidle", timeout=30000)
    page.wait_for_timeout(900)
    reduced = {
        "state": page.locator(".hs-stage").get_attribute("data-webgl"),
        "fallbackLoaded": page.locator(".hs-fallback").evaluate(
            "e=>e.complete&&e.naturalWidth>0"
        ),
        "photoAnim": page.evaluate(
            "getComputedStyle(document.querySelector('.ambient-photo')).animationName"
        ),
    }
    browser.close()
    # No WebGL
    browser = pw.chromium.launch(
        headless=True,
        executable_path=chromium,
        args=["--no-sandbox", "--disable-webgl", "--disable-webgl2"],
    )
    ctx = browser.new_context(viewport={"width": 1440, "height": 1000})
    ctx.add_init_script(init_script(token))
    page = ctx.new_page()
    errors: list[str] = []
    page.on("pageerror", lambda err, bucket=errors: bucket.append(str(err)))
    page.goto(base + "/overview", wait_until="networkidle", timeout=30000)
    page.wait_for_timeout(900)
    no_webgl = {
        "state": page.locator(".hs-stage").get_attribute("data-webgl"),
        "fallbackLoaded": page.locator(".hs-fallback").evaluate(
            "e=>e.complete&&e.naturalWidth>0"
        ),
        "errors": errors[:2],
    }
    browser.close()
    result["reducedMotion"] = reduced
    result["noWebgl"] = no_webgl
    result["pass"] = (
        reduced["state"] == "fallback"
        and reduced["fallbackLoaded"]
        and reduced["photoAnim"] == "none"
        and no_webgl["state"] == "fallback"
        and no_webgl["fallbackLoaded"]
        and not no_webgl["errors"]
    )
    return bool(result["pass"])


def check_api(base: str, token: str, results: dict) -> bool:
    _status, created = http_json(
        base, "POST", "/api/v1/checkpoints", token, {"label": "gate 导入源"}
    )
    ckpt_id = created.get("data", {}).get("id", "") if isinstance(created, dict) else ""
    imported_ok = False
    pending_ok = False
    if ckpt_id:
        status, exported = http_json(
            base, "GET", f"/api/v1/checkpoints/{ckpt_id}/download", token
        )
        payload = exported.get("data", {}) if isinstance(exported, dict) else {}
        if status == 200 and payload.get("manifest") and payload.get("databaseBase64"):
            status, imported = http_json(
                base,
                "POST",
                "/api/v1/checkpoints/import",
                token,
                {
                    "fileName": payload.get("fileName", "gate.backup.json"),
                    "manifest": payload["manifest"],
                    "databaseBase64": payload["databaseBase64"],
                },
            )
            body = imported.get("data", {}) if isinstance(imported, dict) else {}
            imported_ok = status == 200 and body.get("scheduled") is True
            if imported_ok:
                status, page = http_json(base, "GET", "/api/v1/checkpoints", token)
                data = page.get("data", {}) if isinstance(page, dict) else {}
                pending_ok = (
                    status == 200
                    and isinstance(data.get("pendingRestore"), dict)
                    and data["pendingRestore"].get("checkpointId") == body.get("checkpointId")
                )
    results["backupImport"] = {
        "create": bool(ckpt_id),
        "importScheduled": imported_ok,
        "pendingRestore": pending_ok,
        "pass": bool(ckpt_id) and imported_ok and pending_ok,
    }

    # Passcode throttle via family link
    _status, trigger = http_json(base, "POST", "/api/v1/demo/trigger", token, {})
    family_path = (
        trigger.get("data", {}).get("familyPath", "") if isinstance(trigger, dict) else ""
    )
    set_resp = http_json(
        base, "POST", "/api/v1/handoff/passcode", token, {"passcode": "246810"}
    )[1]
    statuses: list[int] = []
    retry_after = ""
    last_html = ""
    if family_path and isinstance(set_resp, dict) and set_resp.get("success"):
        for attempt in range(5):
            status, _headers, html = http_form(base, family_path, "000000")
            statuses.append(status)
            last_html = html
        correct_status, headers, _html = http_form(base, family_path, "246810")
        retry_after = headers.get("Retry-After", "") or headers.get("retry-after", "")
        throttled = (
            statuses == [401, 401, 401, 401, 429]
            and correct_status == 429
            and retry_after.isdigit()
            and "口令错误次数过多" in last_html
            and "林建国" not in last_html
            and "<script" not in last_html
        )
        # Owner resets the passcode so the temporary instance is left usable.
        http_json(base, "POST", "/api/v1/handoff/passcode", token, {"passcode": ""})
    else:
        throttled = False
    results["passcodeThrottle"] = {
        "statuses": statuses,
        "correctWhileLocked": correct_status if family_path else None,
        "retryAfter": retry_after,
        "pass": throttled,
    }
    return results["backupImport"]["pass"] and results["passcodeThrottle"]["pass"]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--server-bin",
        default=str(ROOT / "target" / "debug" / "digilegacy-server"),
    )
    parser.add_argument("--json-out", default="")
    parser.add_argument("--screenshots-dir", default="")
    args = parser.parse_args()

    chromium = os.environ.get("CHROMIUM", "/usr/local/bin/chromium")
    if not Path(chromium).exists():
        print(f"gate: chromium not found at {chromium}", file=sys.stderr)
        return 2
    server_bin = Path(args.server_bin)
    if not server_bin.exists():
        print(f"gate: server binary not found at {server_bin}", file=sys.stderr)
        return 2
    web_dir = ROOT / "web" / "dist"
    if not (web_dir / "index.html").exists():
        print("gate: web/dist is missing; build web first", file=sys.stderr)
        return 2

    temp_dir = Path(tempfile.mkdtemp(prefix="dg-gate-"))
    port = free_port()
    base = f"http://127.0.0.1:{port}"
    token = "dg-gate-token-0123456789abcdef0123456789"
    fake_server, fake_port, fake_records = start_fake_local_model()
    env = os.environ.copy()
    env.update(
        {
            "DIGILEGACY_BIND": f"127.0.0.1:{port}",
            "DIGILEGACY_WEB_DIR": str(web_dir),
            "DIGILEGACY_API_TOKEN": token,
            "DIGILEGACY_DB": str(temp_dir / "digilegacy.db"),
            "DIGILEGACY_CONFIG_KEY_FILE": str(temp_dir / "config.key"),
            "DIGILEGACY_DB_KEY_FILE": str(temp_dir / "db.key"),
            "DIGILEGACY_LOCAL_MODEL_PORTS": f"ollama:Ollama:{fake_port}",
        }
    )
    log = open(temp_dir / "server.log", "w", encoding="utf-8")
    proc = subprocess.Popen(
        [str(server_bin)], cwd=str(ROOT), env=env, stdout=log, stderr=subprocess.STDOUT
    )
    report: dict = {
        "version": "0.0.63",
        "generatedAt": datetime.now(timezone.utc).isoformat(),
        "checks": {},
    }
    try:
        health = wait_health(base)
        report["health"] = health.get("data", {})
        status, init = http_json(
            base,
            "POST",
            "/api/v1/security/init",
            token,
            {"password": "DigiLegacy-gate-063"},
        )
        if status != 200:
            raise RuntimeError(f"security.init failed: {status} {init}")
        status, loaded = http_json(base, "POST", "/api/v1/demo/load", token, {})
        if status != 200:
            raise RuntimeError(f"demo.load failed: {status} {loaded}")

        shots = Path(args.screenshots_dir) if args.screenshots_dir else None
        with sync_playwright() as pw:
            browser = pw.chromium.launch(
                headless=True,
                executable_path=chromium,
                args=[
                    "--no-sandbox",
                    "--use-gl=swiftshader",
                    "--enable-unsafe-swiftshader",
                    "--ignore-gpu-blocklist",
                ],
            )
            route_results: list[dict] = []
            routes_ok = check_routes(browser, base, token, route_results, shots)
            scene: dict = {}
            scene_ok = check_scene(browser, base, token, scene)
            browser.close()
            fallback: dict = {}
            fallback_ok = check_fallbacks(pw, base, token, fallback)
        report["checks"]["routes"] = {
            "items": route_results,
            "pass": routes_ok,
            "count": len(route_results),
            "failures": sum(1 for item in route_results if not item["pass"]),
        }
        report["checks"]["webglScene"] = scene
        report["checks"]["fallbacks"] = fallback
        api_results: dict = {}
        api_ok = check_api(base, token, api_results)
        report["checks"].update(api_results)
        local_result: dict = {}
        local_ok = check_local_model(
            base, token, chromium, fake_port, fake_records, local_result
        )
        report["checks"]["localModel"] = local_result
        mobile_agent_result: dict = {}
        mobile_agent_ok = check_mobile_agent(base, token, chromium, mobile_agent_result)
        report["checks"]["mobileAgent"] = mobile_agent_result
        report["pass"] = bool(
            routes_ok and scene_ok and fallback_ok and api_ok and local_ok and mobile_agent_ok
        )
        report["summary"] = {
            "routeChecks": len(route_results),
            "routeFailures": sum(1 for item in route_results if not item["pass"]),
            "webgl": scene_ok,
            "fallbacks": fallback_ok,
            "api": api_ok,
            "localModel": local_ok,
            "mobileAgent": mobile_agent_ok,
            "pass": report["pass"],
        }
    except Exception as exc:  # noqa: BLE001
        report["pass"] = False
        report["error"] = f"{type(exc).__name__}: {exc}"
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
        log.close()
        fake_server.shutdown()
        fake_server.server_close()
        shutil.rmtree(temp_dir, ignore_errors=True)

    if args.json_out:
        out = Path(args.json_out)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report.get("summary", report), ensure_ascii=False))
    return 0 if report.get("pass") else 1


if __name__ == "__main__":
    raise SystemExit(main())