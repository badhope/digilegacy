<p align="center">
  <img src="docs/assets/brand/readme-banner-en.png" alt="DigiLegacy — Your digital life, handed over with care." width="100%">
</p>

<p align="center">
  <a href="https://github.com/badhope/digilegacy/releases/tag/v0.0.63"><img src="https://img.shields.io/badge/version-v0.0.63-24415F?style=flat-square" alt="version"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2F6F57?style=flat-square" alt="license"></a>
  <img src="https://img.shields.io/badge/Rust%20%2B%20Vue%203-24415F?style=flat-square" alt="Rust + Vue 3">
  <img src="https://img.shields.io/badge/local--first-SQLCipher-2F6F57?style=flat-square" alt="local-first">
</p>

<p align="center"><strong>English</strong> | <a href="README.zh-CN.md">简体中文</a></p>

**DigiLegacy is a local-first, self-hosted digital legacy planner.** It keeps the accounts, subscriptions, devices, files and property you leave behind in one place, records who should receive them, and defines how they are released. When the time comes, your family does not get a password dump — they get a zero-script claim link, a per-asset claim pack, and a single-file offline handoff pack they can open and print without the server.

> DigiLegacy never takes over platform accounts, stores platform passwords, verification codes or cookies, or proxies logins and scraping. It only records where things are, who should get them, and how to find them.

## Screenshots

| Overview: handoff score and four-step path | Mobile overview |
| :---: | :---: |
| <img src="docs/assets/screenshots/0.0.63/desktop-overview.png" alt="DigiLegacy desktop overview with handoff score, 3D handoff box and four steps" width="100%"> | <img src="docs/assets/screenshots/0.0.63/mobile-overview.png" alt="DigiLegacy mobile overview" width="100%"> |
| Real WebGL2 PBR handoff box, score, four-step status and next actions | Phone order puts the score and next actions first |

| Deliverables: four-step workspace | Mobile deliverables |
| :---: | :---: |
| <img src="docs/assets/screenshots/0.0.63/desktop-deliverables.png" alt="Deliverables workspace with four tabs: packs, trusted release, claim case, family handoff" width="100%"> | <img src="docs/assets/screenshots/0.0.63/mobile-deliverables.png" alt="Deliverables four-step entries on a phone" width="100%"> |
| Deliverable packs / Trusted release / Claim case / Family handoff, each with live status | Every step is one tap away instead of one very long page |

| First-day action path | Mobile bulk add |
| :---: | :---: |
| <img src="docs/assets/screenshots/0.0.63/desktop-first-day.png" alt="First-day action path ordered by emergency scenario" width="100%"> | <img src="docs/assets/screenshots/0.0.63/mobile-discover.png" alt="Mobile bulk add with paged suggestions" width="100%"> |
| Living emergencies and after-death steps stay separate, with contacts and official paths | Common-asset suggestions are paged; selecting anything opens the import bar at the top |

More captures live in [docs/assets/screenshots/0.0.63/](docs/assets/screenshots/0.0.63/).

## What it does

- **Asset inventory.** Track accounts, subscriptions, devices, domains, balances, property, vehicles and documents. Built-in bulk-add suggestions cover 36 common items, and seven high-frequency platforms (WeChat, Alipay, Bank of China, iCloud, Alibaba Cloud, National Social Insurance Public Service Platform, QQ Mail) have official entry links — signing in and exporting always happen in the official app or site.
- **Handoff planning.** Name the owner, heirs and executor; configure DMS check-ins and waiting days. The overview turns a 2-minute checkup into a handoff score, risk gaps and today's actions; a sample family and scenario drills walk through the full flow.
- **Trusted release.** When the waiting period expires, the family link is not exposed immediately. One or two verifiers (up to three registered, each with an independent capability link) must confirm, then a 0/24/48/72/168-hour cooling window must pass before release. A decline pauses the round; an owner check-in or trigger change resets it.
- **Family claim desk.** Every asset gets a claim task (todo / preparing / in progress / done / blocked) with assignee, notes and activity, plus one claim pack listing required documents, ordered steps, official URLs, risk notes and policy-verification status. After the passcode gate, family members update progress directly on the zero-script page; an offline single-file handoff pack stays printable without the server.
- **Emergency & reference tools.** `/quick-check` scores family handoff readiness in two minutes; `/first-day` turns “can't reach parents / a parent is hospitalized / the first day after a death” into doable steps; `/procedures` holds 14 sourced official paths (6 living emergencies + 8 after-death) with order, likely documents, hotlines, official sources and next review date; `/policies` is the platform inheritance and procedure library.
- **Local-first & automation.** SQLCipher vault encryption plus field-level encryption for sensitive values. It discovers loopback Ollama / LM Studio / llama.cpp / vLLM OpenAI-compatible servers, sets one as the Agent planner in a click, and also accepts your own cloud API key. The Agent reads, plans and drafts; any data-changing action waits for human approval. The audit log is hash-chained, with checkpoints and JSON backup import.

## How it works

```text
Web console        CLI        MCP        HTTP clients
      \             |          |            /
       \            |          |           /
        └────── Platform API / CommandBus ──────┘
                           |
                 domains and application
                           |
              store · security · integrations
                           |
                 audit · jobs · approvals
```

- **Backend.** A Rust modular monolith. Every entry point calls the same command layer; commands, tools, error codes and schemas are declared once in `contracts/` and generated into Rust, TypeScript, OpenAPI and MCP manifests (79 commands / 23 tools / 102 schemas / 21 errors).
- **Console.** Vue 3 + Vite, light and dark themes, responsive from 320 to 1440 px. The overview hero is a real WebGL2 Cook-Torrance PBR handoff box that falls back to a rendered still when WebGL2 is unavailable or reduced motion is requested.
- **Storage.** SQLCipher (schema v22, 34 tables) with key files at mode 0600; exports are blocked while the vault is locked.

## Download and run

Latest release: [**v0.0.63**](https://github.com/badhope/digilegacy/releases/tag/v0.0.63) — Linux, Windows, Android packages and the demo site are attached to the Release.

| Platform | How to run |
| --- | --- |
| **Linux x86_64** | Unpack `digilegacy-0.0.63-linux-x86_64.tar.gz`, run `./install.sh --prefix "$HOME/digilegacy" --data-dir "$HOME/digilegacy-data"`, then `"$HOME/digilegacy/bin/digilegacy-start"`. It listens on `127.0.0.1:8787` only and prints a local sign-in link. |
| **Windows x86_64** | Unpack `digilegacy-0.0.63-windows-x86_64.zip` and double-click `Start-DigiLegacy.cmd`. The portable zip carries the server, CLI, MCP, full web console and start/stop scripts; data lives in `%LOCALAPPDATA%\DigiLegacy`. |
| **Android arm64** | Install `digilegacy-0.0.63-android-arm64.apk` (versionCode 63, v2/v3 signed). An embedded arm64 server and WebView support local offline use, a LAN/HTTPS server, or opening family claim links. Only `INTERNET` is requested. |
| **Static demo site** | `digilegacy-demo-site.zip` in the Release is a mock UI showcase, not a real backend. |

Running from source needs Rust, Node.js and a C toolchain for SQLCipher:

```bash
node tools/generate.mjs

DIGILEGACY_BIND=127.0.0.1:8787 \
DIGILEGACY_API_TOKEN=change-me \
cargo run -p digilegacy-server
```

In another terminal: `cd web && npm install && npm run dev`, then open `http://127.0.0.1:5173`. Enter the write token under Settings → Security & data; set `DIGILEGACY_PUBLIC_URL` when family claim links must be reachable from the public internet.

## Security and boundaries

- Vault data is encrypted with SQLCipher and keys stay local; the write token lives only in the current browser session and is never written to local storage.
- The family claim page is a zero-script server-rendered page under a strict CSP. An optional 6–12 digit passcode is stored only as a salted digest; five wrong attempts in 15 minutes trigger a 15-minute lockout. Claim links expire after 90 days and after 30 days without a visit once opened.
- Platform sign-in, export and filing happen in the official app or site by the owner. DigiLegacy never receives platform passwords, verification codes or cookies.
- Policies and procedure paths are reference material: each card states verified / source-cited and its next review date, and is not legal advice. Confirm with the local authority before acting.
- In local mode a family link cannot be opened while the computer is off — export the offline handoff pack as well. The Windows package has passed Wine 12 smoke and static checks; the Android APK is signed but has not been installed on a real device. No real-family pilot or public demo deployment has been run yet.

## Verification

Release evidence for 0.0.63 is in [release-0.0.63-2026-12-28.json](docs/operations/measurements/release-0.0.63-2026-12-28.json); gates are described in [docs/VERIFICATION.md](docs/VERIFICATION.md). The latest full gate run after the R1–R7 benchmark batches is recorded in [R7-regression-closure.md](docs/benchmark/R7-regression-closure.md).

- `./tools/verify.sh` exits 0: **300 Rust + 172 Web tests (33 files)**, strict `fmt` / `clippy`, contract checks (**79 commands / 23 tools / 102 schemas / 21 errors**, 56/79 mock fixtures with 56/56 conforming, Cargo/web version lock 0.0.63), web budget PASS (entry 186.04/188 KB, JS gzip 257.44/260 KB, CSS gzip 52.01/53 KB, total gzip 309.46/312 KB), and a 15-route browser gate PASS (WebGL and fallback, backup import, passcode throttle, keyless local-model E2E, mobile Agent entry).
- 0.0.63 release audit: responsive check **121/121 PASS** across 16 routes at 320/360/414/768/1024/1440 px in light mode plus dark spot checks.
- Windows 0.0.63 exe under Wine 12: 24/24 route smoke PASS, 0 axe violations; Linux clean-host install drill 14/14 PASS.

## Repository layout

```text
core/         domain logic, contracts, storage, security and integrations
apps/         HTTP server, CLI and MCP entry points
web/          Vue 3 console
contracts/    commands, tools, errors, schemas and generated OpenAPI
content/      policy data and translations
docs/         product, architecture, operations, screenshots and release evidence
tools/        generators, architecture checks, browser gates and packaging scripts
```

## Docs and license

- [Documentation index](docs/README.md) · [Architecture](docs/ARCHITECTURE.md) · [Verification](docs/VERIFICATION.md) · [Operations](docs/operations/README.md)
- [Full changelog](CHANGELOG.md) · [Security policy](SECURITY.md) · [Contributing](CONTRIBUTING.md)
- Brand assets: [docs/assets/brand/](docs/assets/brand/) (logo and English/Chinese README banners)

MIT License © 2026 DigiLegacy Team — see [LICENSE](LICENSE).