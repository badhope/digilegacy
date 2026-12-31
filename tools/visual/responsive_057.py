#!/usr/bin/env python3
"""Multi-width responsive audit for DigiLegacy 0.0.57.

Checks 16 routes at 320/360/414/768/1024/1440 widths (light) plus a dark
spot-check, logging horizontal overflow, clipped interactive controls, console
errors and failed responses. Optionally saves key screenshots for review.

Usage:
    python3 tools/visual/responsive_057.py --base-url http://127.0.0.1:8867 \
        --token ... --json-out docs/operations/measurements/responsive-0.0.57-2026-12-27.json \
        --shots-dir /tmp/dg057-responsive
"""

from __future__ import annotations

import argparse
import json
from datetime import datetime, timezone
from pathlib import Path

from playwright.sync_api import sync_playwright

ROUTES = [
    ("overview", "/overview"),
    ("quick-check", "/quick-check"),
    ("first-day", "/first-day"),
    ("procedures", "/procedures"),
    ("assets", "/assets"),
    ("asset-detail", "/assets/18"),
    ("discover", "/assets/discover"),
    ("policies", "/policies"),
    ("planning", "/planning"),
    ("deliverables", "/deliverables"),
    ("automation", "/automation"),
    ("run-new", "/automation/runs/new"),
    ("settings-connections", "/settings/connections"),
    ("settings-security", "/settings/security"),
    ("settings-harness", "/settings/harness"),
    ("not-found", "/no-such-page"),
]
WIDTHS = [320, 360, 390, 414, 768, 1024, 1440]
SHOT_ROUTES = {"overview", "first-day", "asset-detail", "discover", "settings-connections", "settings-security", "settings-harness"}


def init_script(token: str, theme: str = "light") -> str:
    return (
        "try{"
        "localStorage.setItem('digilegacy.locale','zh-CN');"
        f"localStorage.setItem('digilegacy.theme','{theme}');"
        "sessionStorage.setItem('digilegacy.setupSkipped','1');"
        f"sessionStorage.setItem('digilegacy.writeToken',{json.dumps(token)});"
        "}catch(e){}"
    )


def audit_page(page, name: str, path: str, width: int, errors: list[str]) -> dict:
    page.goto(path, wait_until="networkidle", timeout=30000)
    page.wait_for_timeout(350)
    if name == "overview":
        page.wait_for_function(
            "document.querySelector('.hs-stage')?.dataset.webgl === 'ready' || document.querySelector('.hs-stage')?.dataset.webgl === 'fallback'",
            timeout=15000,
        )
    info = page.evaluate(
        """() => {
          const pick = (el) => (el.id || el.getAttribute('aria-label') || el.textContent || el.tagName)
            .trim().replace(/\\s+/g, ' ').slice(0, 48);
          const insideScroller = (el) => {
            let node = el.parentElement;
            while (node && node !== document.body) {
              const cs = getComputedStyle(node);
              if (/(auto|scroll)/.test(cs.overflowX) && node.scrollWidth > node.clientWidth + 2) return true;
              node = node.parentElement;
            }
            return false;
          };
          const overflowers = [...document.querySelectorAll('button, a, input, select, textarea')]
            .filter((el) => {
              const cs = getComputedStyle(el);
              if (cs.visibility === 'hidden' || cs.display === 'none') return false;
              const r = el.getBoundingClientRect();
              if (r.width <= 0 || r.height <= 0) return false;
              if (insideScroller(el)) return false;
              return r.right > window.innerWidth + 2 || r.left < -2;
            })
            .slice(0, 8)
            .map(pick);
          const topbar = document.querySelector('.topbar');
          let topbarOverlap = [];
          if (topbar) {
            const kids = [...topbar.querySelectorAll('.topbar-inner > .menu-button, .topbar-inner > .brand, .topbar-inner > .top-tabs, .topbar-inner > .topbar-tools')]
              .filter((el) => {
                const cs = getComputedStyle(el);
                const r = el.getBoundingClientRect();
                return cs.display !== 'none' && cs.visibility !== 'hidden' && r.width > 4 && r.height > 4;
              });
            for (let i = 0; i < kids.length; i++) {
              for (let j = i + 1; j < kids.length; j++) {
                const a = kids[i].getBoundingClientRect();
                const b = kids[j].getBoundingClientRect();
                const overlap = Math.min(a.right, b.right) - Math.max(a.left, b.left);
                const overlapY = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
                if (overlap > 2 && overlapY > 2) {
                  topbarOverlap.push([pick(kids[i]), pick(kids[j])]);
                }
              }
            }
          }
          const stage = document.querySelector('.hs-stage');
          const menu = document.querySelector('.menu-button');
          const menuOk = !menu || getComputedStyle(menu).display === 'none' || menu.getBoundingClientRect().right <= window.innerWidth + 1;
          const layoutIssues = [];
          // First-day summary stats must stay readable 2-column cards (no vertical single-char labels).
          const fdStat = document.querySelector('.fd-stat span');
          if (fdStat) {
            const lh = parseFloat(getComputedStyle(fdStat).lineHeight) || 18;
            if (fdStat.getBoundingClientRect().height > lh * 2.4) layoutIssues.push('first-day stat label wraps vertically');
            const stats = document.querySelector('.fd-stats');
            if (stats && getComputedStyle(stats).gridTemplateColumns.split(' ').length < 2) layoutIssues.push('first-day stats not 2 columns');
          }
          // Asset detail values must not break long emails into single trailing characters.
          for (const dd of document.querySelectorAll('.detail-list dd')) {
            if (dd.scrollWidth > dd.clientWidth + 2) { layoutIssues.push('asset detail value overflows'); break; }
          }
          // Audit rows must not be clipped mid-word on mobile.
          const auditTable = document.querySelector('.audit-table');
          if (auditTable && window.innerWidth <= 700) {
            if (getComputedStyle(auditTable).display !== 'block') layoutIssues.push('audit table not stacked on mobile');
            for (const td of auditTable.querySelectorAll('td')) {
              if (td.scrollWidth > td.clientWidth + 2 || td.getBoundingClientRect().right > window.innerWidth + 2) {
                layoutIssues.push('audit cell clipped'); break;
              }
            }
          }
          if (document.querySelector('.local-model-block')) {
            const lm = document.querySelector('.local-model-block');
            if (lm.scrollWidth > lm.clientWidth + 2) layoutIssues.push('local model panel overflows');
          }
          const grid = document.querySelector('.suggestion-grid');
          if (grid && window.innerWidth <= 640) {
            const cols = getComputedStyle(grid).gridTemplateColumns.split(' ').filter(Boolean).length;
            if (cols < 2) layoutIssues.push('discover suggestions not 2 columns');
          }
          return {
            scrollWidth: document.documentElement.scrollWidth,
            innerWidth: window.innerWidth,
            height: document.documentElement.scrollHeight,
            overflowers,
            topbarOverlap: topbarOverlap.slice(0, 3),
            layoutIssues,
            menuOk,
            scene: stage?.dataset.webgl || null,
          };
        }"""
    )
    passed = (
        info["scrollWidth"] <= info["innerWidth"] + 1
        and not info["overflowers"]
        and not info["topbarOverlap"]
        and info["menuOk"]
        and not info["layoutIssues"]
        and not errors
    )
    return {
        "route": name,
        "path": path,
        "width": width,
        "pass": passed,
        "scrollWidth": info["scrollWidth"],
        "innerWidth": info["innerWidth"],
        "height": info["height"],
        "overflowers": info["overflowers"],
        "topbarOverlap": info["topbarOverlap"],
        "layoutIssues": info["layoutIssues"],
        "scene": info["scene"],
        "errors": list(errors),
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--base-url", default="http://127.0.0.1:8867")
    parser.add_argument("--token", default="")
    parser.add_argument("--json-out", default="")
    parser.add_argument("--shots-dir", default="")
    parser.add_argument("--chromium", default="/usr/local/bin/chromium")
    args = parser.parse_args()
    base = args.base_url.rstrip("/")
    shots = Path(args.shots_dir) if args.shots_dir else None
    if args.token == "":
        print("--token is required", flush=True)
        return 2
    routes = list(ROUTES)
    try:
        import urllib.request
        req = urllib.request.Request(base + "/api/v1/assets?limit=5", headers={"Authorization": f"Bearer {args.token}"})
        with urllib.request.urlopen(req, timeout=10) as resp:
            items = json.loads(resp.read().decode("utf-8"))["data"]["items"]
        if items:
            routes = [(n, f"/assets/{items[0]['id']}" if n == "asset-detail" else p) for n, p in routes]
    except Exception:
        routes = [(n, "/assets" if n == "asset-detail" else p) for n, p in routes]

    report: dict = {
        "version": "0.0.57",
        "generatedAt": datetime.now(timezone.utc).isoformat(),
        "baseUrl": base,
        "widths": WIDTHS,
        "checks": [],
    }
    failures: list[dict] = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(
            headless=True,
            executable_path=args.chromium,
            args=["--no-sandbox"],
        )
        for width in WIDTHS:
            mobile = width < 768
            ctx = browser.new_context(
                viewport={"width": width, "height": 900 if width >= 768 else 844},
                is_mobile=mobile,
                has_touch=mobile,
                device_scale_factor=1,
            )
            ctx.add_init_script(init_script(args.token, "light"))
            page = ctx.new_page()
            errors: list[str] = []
            page.on("pageerror", lambda err, bucket=errors: bucket.append(f"pageerror: {err}"))
            page.on(
                "console",
                lambda msg, bucket=errors: bucket.append(f"console: {msg.text}") if msg.type == "error" else None,
            )
            for name, path in routes:
                errors.clear()
                result = audit_page(page, name, base + path, width, errors)
                result["pass"] = result["pass"] and not errors
                report["checks"].append(result)
                if not result["pass"]:
                    failures.append(result)
                if shots is not None and width in (320, 360, 390) and name in SHOT_ROUTES:
                    shots.mkdir(parents=True, exist_ok=True)
                    page.screenshot(path=str(shots / f"light-{width}-{name}.png"), full_page=True)
            ctx.close()
        # Dark spot-check at 360 / 768 / 1440 for overview, assets, settings-security
        for width in (360, 768, 1440):
            ctx = browser.new_context(
                viewport={"width": width, "height": 844 if width < 768 else 900},
                is_mobile=width < 768,
                has_touch=width < 768,
            )
            ctx.add_init_script(init_script(args.token, "dark"))
            page = ctx.new_page()
            dark_errors: list[str] = []
            page.on("pageerror", lambda err, bucket=dark_errors: bucket.append(f"pageerror: {err}"))
            page.on(
                "console",
                lambda msg, bucket=dark_errors: bucket.append(f"console: {msg.text}") if msg.type == "error" else None,
            )
            for name, path in [
                ("overview", "/overview"),
                ("assets", "/assets"),
                ("settings-security", "/settings/security"),
            ]:
                dark_errors.clear()
                result = audit_page(page, name, base + path, width, dark_errors)
                result["theme"] = "dark"
                report["checks"].append(result)
                if not result["pass"]:
                    failures.append(result)
            ctx.close()
        browser.close()
    report["summary"] = {
        "checks": len(report["checks"]),
        "failures": len(failures),
        "pass": not failures,
    }
    report["failures"] = failures[:20]
    if args.json_out:
        out = Path(args.json_out)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report["summary"], ensure_ascii=False))
    for item in failures[:10]:
        print("FAIL", item["theme"] if "theme" in item else "light", item["width"], item["route"], item.get("scrollWidth"), item.get("innerWidth"), item.get("overflowers"), item.get("topbarOverlap"), item.get("layoutIssues"), item.get("errors")[:2])
    return 0 if not failures else 1


if __name__ == "__main__":
    raise SystemExit(main())