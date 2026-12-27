#!/usr/bin/env python3
"""Real SMTP + trigger-chain end-to-end verification.

Starts a local plaintext SMTP capture server and an isolated DigiLegacy server
configured with DIGILEGACY_NOTIFY_CHANNEL=smtp, loads the sample family,
triggers the final stage, flushes the outbox through the real SMTP client,
checks the captured email contains the family handoff URL, then checks in and
confirms the trigger resets and the family link is revoked.

Usage:
    python3 tools/visual/smtp_trigger.py --server-bin target/debug/digilegacy-server \
        --json-out docs/operations/measurements/smtp-trigger-0.0.56-2026-12-27.json
"""

from __future__ import annotations

import argparse
import base64
import json
from email.header import decode_header, make_header
import os
import quopri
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
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class SmtpCapture(threading.Thread):
    daemon = True

    def __init__(self) -> None:
        super().__init__()
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self.sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.sock.bind(("127.0.0.1", 0))
        self.sock.listen(5)
        self.port = int(self.sock.getsockname()[1])
        self.messages: list[bytes] = []
        self.recipients: list[str] = []
        self.stop = False

    def run(self) -> None:
        while not self.stop:
            try:
                conn, _ = self.sock.accept()
            except OSError:
                break
            with conn:
                self.handle(conn)

    def handle(self, conn: socket.socket) -> None:
        reader = conn.makefile("rb")
        conn.sendall(b"220 localhost ESMTP DigiLegacy capture\r\n")
        data_mode = False
        body = bytearray()
        while True:
            line = reader.readline()
            if not line:
                break
            if data_mode:
                if line in (b".\r\n", b".\n"):
                    self.messages.append(bytes(body))
                    body.clear()
                    data_mode = False
                    conn.sendall(b"250 2.0.0 queued\r\n")
                else:
                    if line.startswith(b".."):
                        line = line[1:]
                    body.extend(line)
                continue
            cmd = line.decode("utf-8", "replace").strip()
            upper = cmd.upper()
            if upper.startswith("EHLO"):
                conn.sendall(b"250-localhost\r\n250-8BITMIME\r\n250 SIZE 10485760\r\n")
            elif upper.startswith("HELO"):
                conn.sendall(b"250 localhost\r\n")
            elif upper.startswith("MAIL FROM"):
                conn.sendall(b"250 2.1.0 OK\r\n")
            elif upper.startswith("RCPT TO"):
                self.recipients.append(cmd)
                conn.sendall(b"250 2.1.5 OK\r\n")
            elif upper == "DATA":
                data_mode = True
                conn.sendall(b"354 End data with <CR><LF>.<CR><LF>\r\n")
            elif upper == "QUIT":
                conn.sendall(b"221 2.0.0 Bye\r\n")
                break
            else:
                conn.sendall(b"250 OK\r\n")
        reader.close()

    def close(self) -> None:
        self.stop = True
        try:
            self.sock.close()
        except OSError:
            pass


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def http_json(base: str, method: str, path: str, token: str | None = None, body: dict | None = None):
    data = None if body is None else json.dumps(body).encode("utf-8")
    req = urllib.request.Request(base + path, data=data, method=method)
    if data is not None:
        req.add_header("Content-Type", "application/json")
    if token:
        req.add_header("Authorization", f"Bearer {token}")
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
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


def decode_mail(raw: bytes) -> str:
    text = raw.decode("utf-8", "replace")
    if "\r\n\r\n" in text:
        headers, body = text.split("\r\n\r\n", 1)
    elif "\n\n" in text:
        headers, body = text.split("\n\n", 1)
    else:
        headers, body = "", text
    decoded_headers: list[str] = []
    for line in headers.splitlines():
        if ":" in line and not line[:1].isspace():
            name, value = line.split(":", 1)
            try:
                value = str(make_header(decode_header(value.strip())))
            except Exception:
                pass
            decoded_headers.append(f"{name}: {value}")
        else:
            decoded_headers.append(line)
    headers = "\n".join(decoded_headers)
    lower = headers.lower()
    try:
        if "content-transfer-encoding: base64" in lower:
            decoded = base64.b64decode(body.split("\r\n\r\n")[0] if False else body).decode("utf-8", "replace")
        elif "content-transfer-encoding: quoted-printable" in lower:
            decoded = quopri.decodestring(body.encode("utf-8", "replace")).decode("utf-8", "replace")
        else:
            decoded = body
    except Exception:
        decoded = body
    return headers + "\n\n" + decoded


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


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--server-bin", default=str(ROOT / "target" / "debug" / "digilegacy-server"))
    parser.add_argument("--json-out", default="")
    args = parser.parse_args()
    server_bin = Path(args.server_bin)
    if not server_bin.exists():
        print(f"server binary not found: {server_bin}", file=sys.stderr)
        return 2

    smtp = SmtpCapture()
    smtp.start()
    port = free_port()
    base = f"http://127.0.0.1:{port}"
    token = "dg-smtp-token-0123456789abcdef0123456789"
    temp_dir = Path(tempfile.mkdtemp(prefix="dg-smtp-"))
    env = os.environ.copy()
    env.update(
        {
            "DIGILEGACY_BIND": f"127.0.0.1:{port}",
            "DIGILEGACY_WEB_DIR": str(ROOT / "web" / "dist"),
            "DIGILEGACY_API_TOKEN": token,
            "DIGILEGACY_DB": str(temp_dir / "digilegacy.db"),
            "DIGILEGACY_CONFIG_KEY_FILE": str(temp_dir / "config.key"),
            "DIGILEGACY_DB_KEY_FILE": str(temp_dir / "db.key"),
            "DIGILEGACY_PUBLIC_URL": base,
            "DIGILEGACY_NOTIFY_CHANNEL": "smtp",
            "DIGILEGACY_SMTP_HOST": "127.0.0.1",
            "DIGILEGACY_SMTP_PORT": str(smtp.port),
            "DIGILEGACY_SMTP_SECURITY": "none",
            "DIGILEGACY_SMTP_FROM": "digilegacy@example.test",
        }
    )
    log = open(temp_dir / "server.log", "w", encoding="utf-8")
    proc = subprocess.Popen([str(server_bin)], cwd=str(ROOT), env=env, stdout=log, stderr=subprocess.STDOUT)
    evidence: dict = {
        "version": "0.0.56",
        "generatedAt": datetime.now(timezone.utc).isoformat(),
        "smtpPort": smtp.port,
        "checks": {},
    }
    try:
        health = wait_health(base)
        evidence["healthVersion"] = health.get("data", {}).get("version")
        status, init = http_json(
            base, "POST", "/api/v1/security/init", token, {"password": "DigiLegacy-smtp-056"}
        )
        if status != 200:
            raise RuntimeError(f"security.init failed: {status} {init}")
        status, loaded = http_json(base, "POST", "/api/v1/demo/load", token, {})
        if status != 200:
            raise RuntimeError(f"demo.load failed: {status} {loaded}")
        status, trigger = http_json(base, "POST", "/api/v1/demo/trigger", token, {})
        if status != 200:
            raise RuntimeError(f"demo.trigger failed: {status} {trigger}")
        family_path = trigger["data"]["familyPath"]
        evidence["checks"]["trigger"] = {
            "released": trigger["data"]["triggered"],
            "notifications": trigger["data"]["notifications"],
            "events": trigger["data"]["events"],
            "familyPathPresent": family_path.startswith("/family/") and len(family_path) > 20,
        }
        status, sent = http_json(
            base, "POST", "/api/v1/notifications/send", token, {"retryFailed": True}
        )
        if status != 200:
            raise RuntimeError(f"notifications.send failed: {status} {sent}")
        send_data = sent["data"]
        evidence["checks"]["send"] = send_data
        status, outbox = http_json(base, "GET", "/api/v1/notifications?limit=20", token)
        items = outbox["data"]["items"] if status == 200 else []
        evidence["checks"]["outbox"] = [
            {"recipient": item.get("recipient"), "role": item.get("recipientRole"), "status": item.get("status")}
            for item in items
        ]
        # Allow the capture thread a moment to finish reading DATA.
        for _ in range(20):
            if smtp.messages:
                break
            time.sleep(0.1)
        decoded = [decode_mail(raw) for raw in smtp.messages]
        token_tail = family_path.split("/family/", 1)[1]
        expected_url = base + family_path
        captured_has_url = any(expected_url in mail or family_path in mail for mail in decoded)
        captured_has_token = any(token_tail in mail for mail in decoded)
        captured_subject = any("DigiLegacy" in mail for mail in decoded)
        evidence["checks"]["smtp"] = {
            "messages": len(smtp.messages),
            "recipientCommands": smtp.recipients,
            "hasFamilyUrl": captured_has_url,
            "hasFamilyToken": captured_has_token,
            "hasSubjectMarker": captured_subject,
            "bodySnippet": " / ".join(
                line.strip()
                for line in decoded[0].splitlines()
                if "家人领取页" in line or "资产" in line
            )[:300]
            if decoded
            else "",
        }
        # The sample family's son has a phone but no email, so one outbox row
        # is expected to fail with a clear "not an email address" error while
        # the executor's real email is delivered. Anything beyond that fails.
        failed_rows = [item for item in items if item.get("status") == "failed"]
        failed_only_non_email = all(
            "@" not in str(item.get("recipient", "")) for item in failed_rows
        )
        send_ok = (
            send_data.get("configured") is True
            and int(send_data.get("sent", 0)) >= 1
            and len(smtp.messages) >= 1
            and captured_has_token
            and captured_subject
            and (int(send_data.get("failed", 0)) == 0 or failed_only_non_email)
        )
        # Before check-in the family link opens (read-only HTML).
        req = urllib.request.Request(base + family_path)
        try:
            with urllib.request.urlopen(req, timeout=10) as resp:
                before_status = resp.status
                before_html = resp.read().decode("utf-8", "replace")
        except urllib.error.HTTPError as exc:
            before_status = exc.code
            before_html = ""
        # Real check-in resets the trigger and revokes issued links.
        status, checkin = http_json(base, "POST", "/api/v1/trigger/checkin", token, {})
        if status != 200:
            raise RuntimeError(f"trigger.checkin failed: {status} {checkin}")
        status, plan = http_json(base, "GET", "/api/v1/plan", token)
        trig = plan["data"]["trigger"] if status == 200 else {}
        try:
            with urllib.request.urlopen(urllib.request.Request(base + family_path), timeout=10) as resp:
                after_status = resp.status
        except urllib.error.HTTPError as exc:
            after_status = exc.code
        evidence["checks"]["checkin"] = {
            "status": checkin.get("data", {}).get("status"),
            "triggerStage": trig.get("stage"),
            "triggerStatus": trig.get("triggerStatus") or trig.get("status"),
            "linkBefore": before_status,
            "linkBeforeHasHolder": "林建国" in before_html,
            "linkAfter": after_status,
        }
        checkin_ok = (
            evidence["checks"]["checkin"]["status"] == "ok"
            and evidence["checks"]["checkin"]["linkBefore"] == 200
            and evidence["checks"]["checkin"]["linkBeforeHasHolder"]
            and evidence["checks"]["checkin"]["linkAfter"] == 404
            and int(evidence["checks"]["checkin"]["triggerStage"] or 0) == 0
        )
        evidence["checks"]["pass"] = bool(
            evidence["checks"]["trigger"]["released"]
            and evidence["checks"]["trigger"]["familyPathPresent"]
            and send_ok
            and checkin_ok
        )
        evidence["pass"] = evidence["checks"]["pass"]
    except Exception as exc:  # noqa: BLE001
        evidence["pass"] = False
        evidence["error"] = f"{type(exc).__name__}: {exc}"
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
        log.close()
        smtp.close()
        shutil.rmtree(temp_dir, ignore_errors=True)
    if args.json_out:
        out = Path(args.json_out)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(evidence, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"pass": evidence.get("pass"), "error": evidence.get("error"), "checks": evidence.get("checks")}, ensure_ascii=False)[:500])
    return 0 if evidence.get("pass") else 1


if __name__ == "__main__":
    raise SystemExit(main())