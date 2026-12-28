#!/usr/bin/env python3
"""Real Ollama smoke for DigiLegacy local-model compatibility.

Run this on the small computer that actually hosts Ollama (with the model
already pulled and the DigiLegacy server unlocked). It saves a keyless LLM
connection pointing at Ollama, tests /v1/models, checks the Harness planner
summary, and performs one real /api/v1/agent/plan request to prove the model
can return a valid tool plan.

Usage:
    python3 tools/visual/ollama_smoke.py \
        --base http://127.0.0.1:8787 --token "$DIGILEGACY_TOKEN" \
        --ollama-url http://127.0.0.1:11434/v1 --model qwen2.5:1.5b \
        --json-out docs/operations/measurements/ollama-smoke-<date>.json
"""

from __future__ import annotations

import argparse
import json
import sys
import time
import urllib.error
import urllib.request
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import urlparse

PREFERRED = (
    "qwen2.5:1.5b",
    "qwen2.5:3b",
    "qwen2.5:1.5b-instruct",
    "llama3.2:3b",
    "llama3.2:1b",
    "minicpm",
)


def request_json(
    method: str,
    url: str,
    token: str | None = None,
    body: dict | None = None,
    timeout: float = 30.0,
) -> tuple[int, object]:
    data = None if body is None else json.dumps(body).encode("utf-8")
    req = urllib.request.Request(url, data=data, method=method)
    req.add_header("Accept", "application/json")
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


def envelope_data(payload: object) -> dict:
    if isinstance(payload, dict) and isinstance(payload.get("data"), dict):
        return payload["data"]
    return {}


def envelope_error(payload: object) -> str:
    if isinstance(payload, dict):
        return f"{payload.get('code', 'ERROR')}: {payload.get('message', '')}"
    return str(payload)[:200]


def pick_model(models: list[str], requested: str) -> str:
    if requested:
        return requested
    for preferred in PREFERRED:
        for model in models:
            if model == preferred or model.startswith(preferred):
                return model
    return models[0] if models else ""


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", default="http://127.0.0.1:8787")
    parser.add_argument("--token", required=True)
    parser.add_argument("--ollama-url", default="http://127.0.0.1:11434/v1")
    parser.add_argument("--model", default="")
    parser.add_argument("--task", default="读取概览")
    parser.add_argument("--json-out", default="")
    args = parser.parse_args()
    base = args.base.rstrip("/")
    ollama_url = args.ollama_url.rstrip("/")
    if ollama_url.endswith("/v1"):
        models_url = f"{ollama_url}/models"
    elif ollama_url.endswith("/models"):
        models_url = ollama_url
        ollama_url = ollama_url[: -len("/models")]
    else:
        models_url = f"{ollama_url}/models"
        ollama_url = f"{ollama_url}/v1"

    report: dict = {
        "version": "0.0.61",
        "capturedAt": datetime.now(timezone.utc).isoformat(),
        "base": base,
        "ollamaUrl": ollama_url,
        "steps": {},
    }

    # 1) Direct Ollama probe (no auth).
    started = time.perf_counter()
    status, payload = request_json("GET", models_url, timeout=10)
    report["steps"]["ollamaModels"] = {
        "status": status,
        "latencyMs": round((time.perf_counter() - started) * 1000, 1),
    }
    if status != 200 or not isinstance(payload, dict):
        report["error"] = f"Ollama /v1/models failed (HTTP {status}): {str(payload)[:200]}"
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return 2
    models = sorted(
        {
            str(row.get("id"))
            for row in payload.get("data", [])
            if isinstance(row, dict) and row.get("id")
        }
    )
    model = pick_model(models, args.model.strip())
    report["steps"]["ollamaModels"]["models"] = models
    report["model"] = model
    if not model:
        report["error"] = "Ollama returned no models. Run: ollama pull qwen2.5:1.5b"
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return 2
    if args.model and models and model not in models:
        report["warning"] = f"requested model {model} is not listed by Ollama; trying anyway"

    # 2) DigiLegacy discovery endpoint.
    status, discover = request_json("GET", f"{base}/api/v1/local-models/discover", args.token, timeout=10)
    services = envelope_data(discover).get("services", [])
    report["steps"]["discover"] = {
        "status": status,
        "found": [
            {"id": s.get("id"), "name": s.get("name"), "baseUrl": s.get("baseUrl")}
            for s in services
            if isinstance(s, dict)
        ],
    }

    # 3) Save/update a keyless LLM connection.
    parsed = urlparse(ollama_url)
    port = parsed.port or (443 if parsed.scheme == "https" else 80)
    label = "local-ollama" if parsed.hostname in ("127.0.0.1", "localhost", "::1") and port == 11434 else f"local-ollama-{port}"
    status, page = request_json("GET", f"{base}/api/v1/connections", args.token, timeout=10)
    items = envelope_data(page).get("items", [])
    existing = next(
        (
            item
            for item in items
            if isinstance(item, dict)
            and item.get("kind") == "llm"
            and item.get("source") == "stored"
            and item.get("label") == label
        ),
        None,
    )
    save_body: dict = {
        "kind": "llm",
        "label": label,
        "endpoint": ollama_url,
        "model": model,
        "enabled": True,
    }
    if existing and existing.get("id"):
        save_body["id"] = str(existing["id"])
    status, saved = request_json("POST", f"{base}/api/v1/connections", args.token, save_body, timeout=15)
    saved_data = envelope_data(saved)
    report["steps"]["saveConnection"] = {
        "status": status,
        "success": bool(isinstance(saved, dict) and saved.get("success")),
        "id": saved_data.get("id"),
        "label": label,
        "updatedExisting": bool(existing),
    }
    if not (isinstance(saved, dict) and saved.get("success")) or not saved_data.get("id"):
        report["error"] = f"save connection failed: {envelope_error(saved)}"
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return 3

    # 4) Connection test through DigiLegacy (keyless).
    status, tested = request_json(
        "POST",
        f"{base}/api/v1/connections/test",
        args.token,
        {"kind": "llm", "id": int(str(saved_data["id"]))},
        timeout=20,
    )
    tested_data = envelope_data(tested)
    report["steps"]["connectionTest"] = {
        "status": status,
        "ok": bool(tested_data.get("ok")),
        "latencyMs": tested_data.get("latencyMs"),
        "message": tested_data.get("message"),
        "models": tested_data.get("models", []),
    }
    if not tested_data.get("ok"):
        report["error"] = f"connection test failed: {envelope_error(tested) or tested_data.get('message')}"
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return 4

    # 5) Harness planner summary.
    status, harness = request_json("GET", f"{base}/api/v1/agent/harness", args.token, timeout=10)
    planner = envelope_data(harness).get("planner", {})
    report["steps"]["harness"] = {
        "configured": planner.get("configured"),
        "model": planner.get("model"),
        "source": planner.get("source"),
        "endpointHost": planner.get("endpointHost"),
        "timeoutSecs": planner.get("timeoutSecs"),
    }

    # 6) Real plan call (can take up to the 180s local-model timeout).
    started = time.perf_counter()
    plan_ok = False
    plan_error = ""
    try:
        status, plan = request_json(
            "POST",
            f"{base}/api/v1/agent/plan",
            args.token,
            {"task": args.task, "maxSteps": 3},
            timeout=240,
        )
        elapsed = round(time.perf_counter() - started, 2)
        plan_data = envelope_data(plan)
        steps = plan_data.get("steps", []) if isinstance(plan_data.get("steps"), list) else []
        plan_ok = status == 200 and isinstance(plan, dict) and bool(plan.get("success")) and bool(steps)
        if not plan_ok:
            plan_error = envelope_error(plan)
        report["steps"]["plan"] = {
            "status": status,
            "success": bool(isinstance(plan, dict) and plan.get("success")),
            "latencySecs": elapsed,
            "model": plan_data.get("model"),
            "steps": steps,
            "usage": plan_data.get("usage"),
            "error": plan_error or None,
        }
    except Exception as exc:  # noqa: BLE001
        report["steps"]["plan"] = {
            "success": False,
            "latencySecs": round(time.perf_counter() - started, 2),
            "error": f"{type(exc).__name__}: {exc}",
        }

    harness_ok = (
        planner.get("configured") is True
        and planner.get("model") == model
        and planner.get("source") == "stored"
    )
    report["pass"] = bool(
        report["steps"]["connectionTest"]["ok"] and harness_ok and plan_ok
    )
    report["summary"] = {
        "model": model,
        "connectionTestPass": report["steps"]["connectionTest"]["ok"],
        "harnessPlannerOk": harness_ok,
        "planPass": plan_ok,
        "pass": report["pass"],
    }
    if args.json_out:
        out = Path(args.json_out)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report["summary"], ensure_ascii=False))
    if not report["pass"]:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
