#!/usr/bin/env python3
"""R5 end-to-end check: MCP stdio conformance + local model discovery UI."""
import json
import os
import select
import shutil
import socket
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import requests
from playwright.sync_api import sync_playwright

REPO = Path(__file__).resolve().parents[2]
SHOTS = Path(os.environ.get("DG_BENCH_SHOTS", "/tmp/dg-r5-shots"))
TMP = Path("/tmp/dg-r5-check")
TOKEN = "r5-ui-check-token"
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


def start_mock(routes):
    """routes: dict path -> (status, body dict or str)"""

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            path = self.path.split("?")[0]
            status, body = routes.get(path, (404, {"error": "not found"}))
            raw = body.encode() if isinstance(body, str) else json.dumps(body).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, port


# ---------------------------------------------------------------- Part A: MCP stdio
def read_line(proc, timeout=6.0):
    deadline = time.time() + timeout
    while time.time() < deadline:
        ready, _, _ = select.select([proc.stdout], [], [], max(0.0, deadline - time.time()))
        if ready:
            line = proc.stdout.readline()
            if line == "":
                return None
            return line.strip()
    return None


def send_raw(proc, text):
    proc.stdin.write(text + "\n")
    proc.stdin.flush()


def send(proc, obj):
    send_raw(proc, json.dumps(obj, ensure_ascii=False))
    line = read_line(proc)
    return json.loads(line) if line else None


def mcp_checks(tmp):
    env = os.environ.copy()
    env["DIGILEGACY_DB"] = str(tmp / "mcp.db")
    env["DIGILEGACY_DB_KEY_FILE"] = str(tmp / "mcp.db.key")
    env["DIGILEGACY_CONFIG_KEY_FILE"] = str(tmp / "mcp.config.key")
    env.pop("DIGILEGACY_API_TOKEN", None)
    proc = subprocess.Popen(
        [str(REPO / "target/debug/digilegacy-mcp")],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        env=env,
    )
    try:
        # 1. initialize negotiation
        init = send(proc, {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "r5", "version": "1"}}})
        check("mcp initialize echoes 2025-06-18", init and init["result"]["protocolVersion"] == "2025-06-18", init)
        check("mcp initialize has tools capability + instructions",
              init and init["result"]["capabilities"] == {"tools": {}} and bool(init["result"].get("instructions")), init)
        modern_init = send(proc, {"jsonrpc": "2.0", "id": 2, "method": "initialize", "params": {
            "protocolVersion": "2026-07-28", "capabilities": {}, "clientInfo": {"name": "r5", "version": "1"}}})
        check("mcp initialize falls back from 2026-07-28 to 2025-11-25",
              modern_init and modern_init["result"]["protocolVersion"] == "2025-11-25", modern_init)

        # 2. notifications are silent: the next line must be the ping response, not a notification reply
        send_raw(proc, json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}))
        send_raw(proc, json.dumps({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 99}}))
        send_raw(proc, json.dumps({"jsonrpc": "2.0", "method": "notifications/unknown"}))
        pong = send(proc, {"jsonrpc": "2.0", "id": 3, "method": "ping", "params": {}})
        check("mcp notifications produce no output", pong is not None and pong.get("id") == 3 and pong.get("result") == {}, pong)

        # 3. malformed envelopes
        send_raw(proc, "{broken json")
        parse_err = json.loads(read_line(proc))
        check("mcp parse error is -32700", parse_err["error"]["code"] == -32700, parse_err)
        batch = send(proc, [{"jsonrpc": "2.0", "id": 1, "method": "ping"}])
        check("mcp batch array is -32600", batch["error"]["code"] == -32600, batch)

        # 4. undeclared method
        resources = send(proc, {"jsonrpc": "2.0", "id": 4, "method": "resources/list", "params": {}})
        check("mcp resources/list is -32601", resources["error"]["code"] == -32601, resources)

        # 5. tools/list pagination + manifest fields
        page1 = send(proc, {"jsonrpc": "2.0", "id": 5, "method": "tools/list", "params": {}})
        tools1 = page1["result"]["tools"]
        check("mcp tools/list page1 has 10 tools + nextCursor 10",
              len(tools1) == 10 and page1["result"].get("nextCursor") == "10", page1["result"].get("nextCursor"))
        check("mcp tools carry outputSchema + openWorldHint false",
              tools1[0].get("outputSchema", {}).get("type") == "object"
              and tools1[0]["annotations"].get("openWorldHint") is False, tools1[0].get("annotations"))
        check("mcp legacy result has no resultType", "resultType" not in page1["result"], page1["result"].keys())
        page2 = send(proc, {"jsonrpc": "2.0", "id": 6, "method": "tools/list", "params": {"cursor": "10"}})
        check("mcp tools/list page2 has 10 tools, no nextCursor",
              len(page2["result"]["tools"]) == 10 and "nextCursor" not in page2["result"], page2["result"].keys())
        bad_cursor = send(proc, {"jsonrpc": "2.0", "id": 7, "method": "tools/list", "params": {"cursor": "abc"}})
        check("mcp invalid cursor is -32602", bad_cursor["error"]["code"] == -32602, bad_cursor)

        # 6. tools/call success with structuredContent
        call = send(proc, {"jsonrpc": "2.0", "id": 8, "method": "tools/call",
                           "params": {"name": "security.status", "arguments": {}}})
        res = call["result"]
        structured = res.get("structuredContent")
        check("mcp tools/call returns structuredContent object + text",
              res.get("isError") is False and isinstance(structured, dict) and len(structured) > 0
              and json.loads(res["content"][0]["text"]) == structured, list(res.keys()))
        check("mcp legacy tools/call has no resultType", "resultType" not in res, res.keys())

        # 7. unknown tool / bad arguments
        unknown = send(proc, {"jsonrpc": "2.0", "id": 9, "method": "tools/call",
                              "params": {"name": "nope.tool", "arguments": {}}})
        check("mcp unknown tool is -32602 with data.tool",
              unknown["error"]["code"] == -32602 and unknown["error"]["data"]["tool"] == "nope.tool", unknown)
        bad_args = send(proc, {"jsonrpc": "2.0", "id": 10, "method": "tools/call",
                               "params": {"name": "security.status", "arguments": [1]}})
        check("mcp non-object arguments is -32602", bad_args["error"]["code"] == -32602, bad_args)

        # 8. inline 2026-07-28 lifecycle
        missing_caps = send(proc, {"jsonrpc": "2.0", "id": 11, "method": "ping", "params": {
            "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"}}})
        check("mcp 2026-07-28 without clientCapabilities is -32602",
              missing_caps["error"]["code"] == -32602
              and "clientCapabilities" in missing_caps["error"]["message"], missing_caps)
        unsupported = send(proc, {"jsonrpc": "2.0", "id": 12, "method": "ping", "params": {
            "_meta": {"io.modelcontextprotocol/protocolVersion": "2099-01-01",
                      "io.modelcontextprotocol/clientCapabilities": {}}}})
        check("mcp unknown protocol version is -32022 with supported list",
              unsupported["error"]["code"] == -32022
              and len(unsupported["error"]["data"]["supported"]) == 5
              and unsupported["error"]["data"]["requested"] == "2099-01-01", unsupported)
        modern_meta = {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
                       "io.modelcontextprotocol/clientCapabilities": {}}
        modern_list = send(proc, {"jsonrpc": "2.0", "id": 13, "method": "tools/list", "params": {"_meta": modern_meta}})
        ml = modern_list["result"]
        check("mcp modern tools/list carries resultType + ttlMs + cacheScope",
              ml.get("resultType") == "complete" and ml.get("ttlMs") == 60000 and ml.get("cacheScope") == "private", ml.keys())
        modern_call = send(proc, {"jsonrpc": "2.0", "id": 14, "method": "tools/call",
                                  "params": {"name": "security.status", "arguments": {}, "_meta": modern_meta}})
        check("mcp modern tools/call carries resultType + structuredContent",
              modern_call["result"].get("resultType") == "complete"
              and isinstance(modern_call["result"].get("structuredContent"), dict), modern_call["result"].keys())
        old_declared = send(proc, {"jsonrpc": "2.0", "id": 15, "method": "ping", "params": {
            "_meta": {"io.modelcontextprotocol/protocolVersion": "2025-06-18",
                      "io.modelcontextprotocol/clientCapabilities": {}}}})
        check("mcp declared 2025-06-18 stays legacy shape", old_declared["result"] == {}, old_declared)

        # 9. server/discover
        bare = send(proc, {"jsonrpc": "2.0", "id": 16, "method": "server/discover", "params": {}})
        check("mcp server/discover without _meta is -32602", bare["error"]["code"] == -32602, bare)
        discover = send(proc, {"jsonrpc": "2.0", "id": 17, "method": "server/discover", "params": {"_meta": modern_meta}})
        d = discover["result"]
        check("mcp server/discover lists 5 versions + serverInfo + resultType",
              d.get("resultType") == "complete" and len(d.get("supportedVersions", [])) == 5
              and d["_meta"]["io.modelcontextprotocol/serverInfo"]["name"] == "digilegacy-mcp"
              and d.get("ttlMs") == 0 and d.get("cacheScope") == "private", d)
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=3)
        except Exception:
            proc.kill()


# ---------------------------------------------------------------- Part B: browser UI
def ui_checks(tmp):
    ollama_mock, ollama_port = start_mock({
        "/api/tags": (200, {"models": [
            {"name": "qwen2.5:1.5b", "model": "qwen2.5:1.5b", "size": 986308096,
             "details": {"family": "qwen2", "parameter_size": "1.5B", "quantization_level": "Q4_K_M"}},
            {"name": "llama3.2:latest", "model": "llama3.2:latest", "size": 2019393189,
             "details": {"family": "llama", "parameter_size": "3.2B", "quantization_level": "Q4_K_M"}},
        ]}),
        "/api/version": (200, {"version": "0.5.7"}),
    })
    llama_mock, llama_port = start_mock({
        "/v1/models": (503, {"error": {"code": 503, "message": "Loading model", "type": "unavailable_error"}}),
        "/health": (503, {"error": {"code": 503, "message": "Loading model", "type": "unavailable_error"}}),
    })
    auth_mock, auth_port = start_mock({
        "/v1/models": (401, {"error": "unauthorized"}),
        "/health": (200, {"status": "ok"}),
    })

    port = free_port()
    env = os.environ.copy()
    env.update({
        "DIGILEGACY_BIND": f"127.0.0.1:{port}",
        "DIGILEGACY_DB": str(tmp / "ui.db"),
        "DIGILEGACY_DB_KEY_FILE": str(tmp / "ui.db.key"),
        "DIGILEGACY_CONFIG_KEY_FILE": str(tmp / "ui.config.key"),
        "DIGILEGACY_API_TOKEN": TOKEN,
        "DIGILEGACY_WEB_DIR": str(REPO / "web/dist"),
        "DIGILEGACY_LOCAL_MODEL_PORTS": (
            f"ollama:Ollama:{ollama_port},llama-cpp:llama.cpp:{llama_port},lm-studio:LM Studio:{auth_port}"
        ),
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

        # API-level discovery shape
        raw = requests.get(base + "/api/v1/local-models/discover", timeout=10).json()
        body = raw.get("data", raw)
        services = {s["id"]: s for s in body["services"]}
        check("discover API sees 3 mock services", set(services) == {"ollama", "llama-cpp", "lm-studio"}, list(services))
        ol = services.get("ollama", {})
        check("discover ollama native: probe/status/version/models/details",
              ol.get("probe") == "ollama-tags" and ol.get("status") == "ready" and ol.get("version") == "0.5.7"
              and ol.get("models") == ["llama3.2:latest", "qwen2.5:1.5b"]
              and ol["modelDetails"][1].get("parameterSize") == "1.5B"
              and ol["modelDetails"][1].get("quantization") == "Q4_K_M", ol)
        lc = services.get("llama-cpp", {})
        check("discover llama.cpp loading via health",
              lc.get("probe") == "health" and lc.get("status") == "loading" and lc.get("models") == [], lc)
        ls = services.get("lm-studio", {})
        check("discover auth-required server",
              ls.get("probe") == "openai-models" and ls.get("status") == "auth_required" and ls.get("models") == [], ls)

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
                page.goto(f"{base}/settings/connections", wait_until="networkidle")
                page.wait_for_selector(".local-service-card", timeout=15000)
                page.wait_for_function("document.querySelectorAll('.local-service-card').length === 3", timeout=15000)
                cards = page.locator(".local-service-card")
                texts = [cards.nth(i).inner_text() for i in range(cards.count())]
                ollama_card = next((t for t in texts if "Ollama" in t), "")
                llama_card = next((t for t in texts if "llama.cpp" in t), "")
                auth_card = next((t for t in texts if "LM Studio" in t), "")
                check(f"[{name}] ollama card shows version + models",
                      "v0.5.7" in ollama_card and "qwen2.5:1.5b" in ollama_card, ollama_card)
                check(f"[{name}] llama.cpp card shows loading hint",
                      "模型正在加载" in llama_card and page.locator('[data-testid="local-service-loading"]').count() == 1, llama_card)
                check(f"[{name}] LM Studio card shows API key hint",
                      "API Key" in auth_card and page.locator('[data-testid="local-service-auth"]').count() == 1, auth_card)
                options = page.locator(".local-service-card select option").all_inner_texts()
                check(f"[{name}] ollama select lists both models",
                      sorted(options) == ["llama3.2:latest", "qwen2.5:1.5b"], options)
                page.locator(".local-services").scroll_into_view_if_needed()
                page.wait_for_timeout(300)
                page.screenshot(path=str(SHOTS / f"r5-{name}.png"))
                page.locator(".local-services").screenshot(path=str(SHOTS / f"r5-{name}-panel.png"))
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
        for mock in (ollama_mock, llama_mock, auth_mock):
            mock.shutdown()


def main():
    if TMP.exists():
        shutil.rmtree(TMP)
    TMP.mkdir(parents=True)
    mcp_checks(TMP)
    ui_checks(TMP)
    passed = sum(1 for r in RESULTS if r["ok"])
    total = len(RESULTS)
    print(f"\nR5 E2E: {passed}/{total} PASS")
    SHOTS.mkdir(parents=True, exist_ok=True)
    (SHOTS / "result.json").write_text(json.dumps({"passed": passed, "total": total, "results": RESULTS}, ensure_ascii=False, indent=2))
    sys.exit(0 if passed == total else 1)


if __name__ == "__main__":
    main()
