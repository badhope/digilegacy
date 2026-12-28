# DigiLegacy

English | [简体中文](README.zh-CN.md)

Self-hosted digital legacy planning for the accounts, files and property you leave behind. Map what you own, name who receives it, define when it is released, and export instructions your family can actually use.

[Documentation](docs/README.md) · [Architecture](docs/ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

## What it covers

- **Bulk-add and connection settings tidy-up (0.0.62).** Bulk add is paged (12 desktop / 8 phone) with available suggestions before already-added ones, and selecting anything opens a sticky “selected / clear / import N items” bar—mobile initial height drops from 2,876 to 1,315 px. Settings → Connections now puts the saved-connection list, Add connection and Refresh at the top, with local-model compatibility and the hand-off guide below. 263 Rust + 161 Web tests pass, browser gate PASS, 121/121 responsive checks.
- **Navigation and long-page relief (0.0.61).** The top bar and mobile dock gain an Emergency entry (2-min checkup, first-day path, official procedures) and Handoff is renamed Plan. Deliverables is now a four-step workspace with deep-linkable tabs (Deliverable packs / Trusted release / Claim case / Family handoff via `?tab=`) showing live status and mounting only the active panel; claim tasks support status filtering and three-at-a-time paging. The three emergency pages share one sub-nav; First-day adds a sticky in-page jump bar, compact three-column scenario chips and collapsible assets/paths; Procedures paginates six cards at a time; Policies on phones now switches from list to a full detail view instead of stacking detail below the list. Overview shows two findings with expand, replaces tiny emergency links with four clear tool buttons, and reorders phones with a compact 2×2 stage grid and 2×2 summary cards. Measured heights: Deliverables 4,885→1,692 px desktop and 8,145→2,451 px mobile; Policies mobile 4,161→1,499 px; Procedures mobile 5,793→2,748 px. 263 Rust + 161 Web tests pass, browser gate PASS, 121/121 responsive checks.
- **Commercial core loop: trusted release + family claim case center (0.0.60).** Deliverables gains Trusted release: after waiting periods end, the family link is not exposed immediately. A quorum of 1–2 named verifiers (up to three registered, each with a `/verify/<token>` capability link) must confirm, then a cooling window (0/24/48/72/168 hours) must pass before stage 4 releases the link. A decline pauses the round; an owner check-in or trigger reconfiguration resets it. The new Claim case center gives every asset a task (todo / preparing / in progress / done / blocked) with owner, notes and activity, plus one claim pack per asset (required documents, ordered steps, official URLs, risk warnings and policy-verification status). The zero-script family page shows the packs after the passcode gate and posts progress updates back directly. Four new contract commands (74 commands / 23 tools / 97 schemas / 21 errors); schema stays v22 with 34 tables. 263 Rust + 161 Web tests pass, browser gate PASS, 121/121 responsive checks; Linux/Windows/Android 0.0.60 packages are on the Release page.
- **Detail polish and experience fixes (0.0.59).** A multi-role pass across Chinese/English, light/dark and 320–1440 px fixed the rough edges: the command palette now has 42 px rows, readable 14 px labels, ↑/↓ navigation and type-through back into search (ESC hint a11y fixed); the phone drawer locks body scroll and reliably moves focus into the close button; Settings formats backup/audit timestamps locally, lists all 31 audit event kinds with load-more paging and replaces the native `Choose File` control with a localized button; connection endpoints are validated client-side above the buttons (backend wording updated); built-in GGUF downloads require a size confirmation; Planning no longer shows 100% with a missing heir email and disables pause when triggering is off; Assets scrolls the create form into view, adds a discover "去创建 →" shortcut and 28 px platform jump targets; QuickCheck's blocked branch really downloads the action card; English pages gained localized headers/errors and honest notices where content remains Chinese-only; policy details scroll into view on phones; handoff pack times use Beijing time; and an empty workspace's Deliverables page disables empty template generation. 255 Rust + 161 Web tests pass; gate PASS; 121/121 responsive checks.
- **Closure pass (0.0.58).** The command palette gains an always-reachable "Open Agent assistant" action so phones (where the topbar Agent button is hidden below 560 px) can open the Agent drawer; covered by a unit test and a 390 px browser-gate check. `tools/package/build_android.sh --build` now builds web + arm64 server + signed APK in one reproducible command with persistent NDK `ranlib`/`ar` wrappers. Added `tools/visual/ollama_smoke.py` for real Ollama acceptance on a small computer (discover → keyless connection → connection test → Harness → real `/api/v1/agent/plan` with latency). Rebuilt the 0.0.58 static demo site; competition folder gains a one-page PDF, PPT outline, recording script and a captioned demo video. 255 Rust + 160 Web tests pass; gate PASS including mobile Agent; 121/121 responsive checks.

- **Local model & API compatibility and mobile layout fixes (0.0.57).** Settings → Connections discovers loopback Ollama / LM Studio / llama.cpp / vLLM OpenAI-compatible servers, shows their real model lists and sets one as the Agent planner model in a click; saved LLM connections no longer require an API key for local servers, keyless requests omit `Authorization`, local endpoints get a 180 s timeout and the latest-updated saved profile wins. Cloud OpenAI-compatible APIs use the same form with the user's own key; the built-in GGUF catalog remains optional (requires Python + llama-cpp-python). A fresh 320–390 px screenshot audit fixed the first-day stat grid, long-email wrapping in asset detail, clipped audit rows, oversized discovery cards (now two-column), Harness metric cards/actions, duplicate overview grade text and a 320 px topbar collision. 255 Rust + 159 Web tests pass; browser gate includes a keyless local-model E2E; 121/121 multi-width checks pass; JS gzip 224.26/226 KB, CSS 46.60/47 KB. Linux, Windows and Android 0.0.57 packages rebuilt; Windows exe passed Wine 12 local-model E2E; clean-host install drill 14/14.

- **Passcode throttle, backup import and automated browser gates (0.0.56).** Family handoff links now lock for 15 minutes after 5 wrong passcodes in 15 minutes, returning HTTP 429 (`Retry-After`) with a zero-script page that never leaks content; owner passcode updates reset the throttle. Settings → Security & data can import an exported JSON backup (`security.checkpoint.import`, validates Base64/size/SHA-256/HMAC/schema, saves a checkpoint and schedules a restore after restart). Added `tools/visual/gate.py` (15 routes, WebGL/fallback, backup import and passcode throttle) wired into `tools/verify.sh`, a 105-check 320–1440 multi-width audit (`responsive_056.py`) and a real local-SMTP trigger/check-in E2E (`smtp_trigger.py`). 250 Rust + 159 Web tests pass; browser gate PASS; responsive 105/105; contracts 70 commands / 23 tools / 93 schemas / 21 errors.

- **Real WebGL2 PBR 3D scene, ambient backdrop and handoff quick actions (0.0.55).** The overview hero now renders a real WebGL2 Cook-Torrance PBR handoff box (cream ceramic body, copper bands and buckle, slate handle/badge/keyhole, hanging tag, copper key and five orbiting document cards) with generated PBR texture sets (albedo/normal/roughness), equirectangular dawn environment reflection, shadow, particles and pulse rings. Drag with inertia, pointer parallax, click/Space pulse and arrow keys are driven by deterministic spring physics; the renderer is a lazy chunk, pauses off-screen or hidden and gracefully falls back to a real rendered still frame when WebGL2 is unavailable or reduced motion is requested. A site-wide ambient dawn backdrop adds breathing light fields, constellation dust with pointer repulsion and three flowing handoff arcs; the five 3D illustrations use a spring-based perspective tilt (`v-art-tilt`). The command palette gains an "Emergency & reference" group (`/quick-check`, `/first-day`, `/procedures`, `/policies`), procedures adds "Copy materials checklist" and the first-day path adds "Copy contacts" with clipboard fallback and "copied" feedback. 245 Rust + 159 Web tests pass, 24/24 live routes axe 0, 48/48 route checks across light/dark desktop and 390 px mobile pass with 0 overflow/errors; WebGL drag/pulse/keyboard, ambient parallax, copy, palette, reduced-motion and no-WebGL fallback are covered by browser evidence.

- **Illustrated, 3D-rich visual layer and usable checklists (0.0.54).** Added 26 shared line icons and five 3D-style WebP scene illustrations used across the overview, procedures, first-day path, policy library and deliverables. Procedures expanded cards now have tickable step checklists with local per-path progress + clear; the first-day path's five today steps are checkable per scenario and contacts use real `tel:` links; the policy library adds platform color tiles, metric tiles with a difficulty meter and numbered procedural steps; deliverables adds per-kind colored icons, a one-click "Generate all" action and a three-step handoff chain status. 245 Rust + 152 Web tests pass, 24/24 live routes axe 0, 5 routes checked on desktop + 390 px with 0 overflow, 9/9 visual baselines pass (max 0.002%).

- **Codebase audit and display declutter (0.0.53).** Removed the unused v5 legacy backup importer, dead Rust/TypeScript/i18n exports, the unused `MetricCard` component, and all retired settings redirects and automation aliases (they now return not-found). Procedures is a single-open accordion (8,254→2,669 px), FirstDay collapses policy and procedure details (4,844→3,505 px), Policies loads 20 rows at a time with auto-selection (10,203→1,942 px), and handoff rules fold into chips/details. 245 Rust + 149 Web tests pass; 24/24 live routes with 0 axe violations; Linux/Windows/Android 0.0.53 packages rebuilt.

- **Assets.** A practical inventory of accounts, subscriptions, devices and other digital property, with the inheritance rules for each platform. Encrypted evidence attachments (2 MB each, up to 20 per asset) live inside the vault database.
- **Planning.** Heirs, an executor and a release chain that records check-ins and can pause before anything is delivered.
- **Delivery.** Reports, checklists, legal templates and a family toolkit generated from the same records — plus a single-file **offline family handoff pack** that opens, prints and stays usable without the server.
- **Handoff.** When the trigger chain reaches final delivery, the final notice carries a read-only family link: no account needed to read the asset list, steps and deliverables. A check-in or manual revoke closes it immediately.
- **Handoff checkup and demo mode (0.0.40).** The overview scores handoff readiness from real records (100 points minus 25 per critical gap, 8 per warning, 3 per note), lists findings with severity bars, and lets the Agent propose a field-level fix that only runs after you approve it. A one-click sample family walks through checkup → approval → simulated trigger → zero-account family page in about three minutes and can be reset at any time.
- **Automation.** An Agent that can read, plan and draft. Any action that changes data waits for human approval.
- **Operations.** Encrypted connections, notification channels, background jobs and an audit hash chain. Checkpoints can be created, verified, downloaded and scheduled for restore from the console or HTTP API.
- **Ready out of the box (0.0.42).** The API serves the Web console from the same origin. `digilegacy-start` prints a local sign-in link carrying the write token in the URL fragment (`#token=…`, kept only in the browser session and removed from the address bar) and opens the browser on desktop sessions. Local use no longer needs nginx; a bare visit without a token shows a plain-language hint instead of a raw auth error.
- **2-minute family handoff checkup (0.0.43).** `/quick-check` asks eight China-family questions (phone/WeChat/Alipay, deposits and social insurance, photos, credential location, first contact, drill) and deterministically scores readiness out of 100 with the three riskiest gaps and three actions for today. Without logging in it generates a single-file **2-minute checkup action card** in the browser; on an empty workspace it can save the intake and export the full offline family handoff pack in one click.
- **Official platform entries + responsive fixes (0.0.49).** Asset cards, detail, editor and bulk-add catalog now offer official entries for 7 common platforms (WeChat, Alipay, Bank of China, iCloud, Alibaba Cloud, National Social Insurance Platform, QQ Mail): you sign in or export yourself on the official app/site; DigiLegacy never receives platform passwords, codes or cookies and never proxies login or scrapes data. A panel explains why WeChat/Alipay OAuth only returns identity and banks/social insurance have no personal-asset API. A further 320–1440 px responsive pass fixes the clipped mobile topbar title, procedure notice wrap, run-start/run-detail overflow, settings tabs, asset add menu and long names, tools directory and security timestamp: 112 route + 234 interactive + 40 extra + 12 long-content checks clean.
- **Calm-modern redesign — "Clear Handoff" (0.0.51).** Replaces both the archive-like warm-paper look and the rejected flashy concept with a quiet contemporary system: mist canvas `#F2F4F1`, white cards, deep slate blue `#24415F` as the single primary accent, low-saturation sage/amber/rust statuses, sans-serif weight hierarchy and 1 px hairlines, in light and dark themes with WCAG AA contrast. Navigation moves to a 70 px top bar (Overview / Assets / Handoff / Deliverables / Settings), a mobile drawer and a fixed 4-tab phone dock. The overview is rebuilt around the handoff score, four-step journey, next actions, handoff kit, offline fallback and AI checkup approval; Assets becomes a clear six-column table with registered total, beneficiary readiness, credential locations and amber rows for unassigned items (stacked cards on phones). The server-rendered family claim page uses the same palette and stays zero-script. No contract, schema or API change; real-server Chromium checks cover 44 responsive combinations with 0 overflow, 81→89 approval, 24/24 live routes with 0 axe violations.
- **Family access passcode — a second confirmation step for claim links (0.0.52).** The Deliverables page can set a 6–12 digit passcode (update or turn off any time). While enabled, opening the link returns only a zero-script passcode form with no asset or heir data; the handoff page renders after the correct code is submitted. Only a salted digest is stored, never plaintext or logs. New write command `deliver.handoff.passcode` (69 commands / 23 tools / 91 schemas / 21 errors; schema v22 / 34 tables unchanged); the family page CSP is tightened to `form-action 'self'`. Verified on desktop and 390 px mobile with 0 overflow, 0 `<script>` in the gate, wrong-code rejection, correct-code unlock, and plain link access restored after clearing.
- **No-CLI first-run vault, time-limited family links, visible local fallback (0.0.50).** Windows/Android/Web show a first-run vault setup directly in the console (master password + one-time recovery code via token-authenticated `security.init`; skippable and available later under Settings → Security & data). Family handoff links are valid for 90 days from issue; after first open they expire after 30 days without a visit, refreshed on each visit, and check-in/revoke closes them immediately. The deliverables page now warns clearly that local-only mode cannot serve family when the computer is off and offers a one-click offline handoff pack. Added a web manifest, icons and home-screen metadata for iOS Safari and Android browsers.
- **Real desktop and phone packages (0.0.48).** A real Windows portable zip (cross-compiled `digilegacy-server.exe` / `digilegacy-cli.exe` / `digilegacy-mcp.exe`, the full Web console and one-click start/stop scripts; data under `%LOCALAPPDATA%\DigiLegacy`, loopback-only `127.0.0.1:8787` by default) and a real Android APK (embedded arm64 server + WebView; offline local mode, LAN/HTTPS server mode and family receive links; only `INTERNET` permission; downloads saved to `下载/DigiLegacy/`). The Windows `.exe` build passed a 24/24 Chromium smoke and the real quick-check write flow under Wine 8; the APK is built, signed and statically verified but has not yet been installed on a device or emulator. Boundaries are documented in `docs/operations/DESKTOP-ANDROID.md`.
- **Living emergency vs. after-death split (0.0.47).** In `/first-day`, “Can’t reach parents” and “A parent is hospitalized” now show only what can be done while the person is alive: six living-emergency official paths and three top paths per scenario (bank withdrawal/deposit advice, medical insurance family account, housing-fund critical-illness extraction; mobile line suspension/replacement, WeChat/Alipay account safety, bank-card loss report). Asset cards no longer show inheritance policies in those scenarios, and the downloaded sheet states “this is a living emergency; do not use inheritance or account-closing steps.” Death certificate, notarized inheritance and deceased-depositor steps appear only on “First day after a death” (8 paths). `/procedures` grows to **14 paths** (6 living + 8 after-death), **18 unique official source links**, 6 verified + 8 source-cited cards, and a “next review 2027-03-26” field; `tools/procedures/link_check.py` audits link reachability. The sidebar is grouped into Family handoff / Emergency tools / Advanced (ops); the three exports are named **2-minute checkup emergency card** (short risk snapshot), **First-day action sheet** (use on the day), and **Offline family handoff pack** (long-term). The policy library shows an honest “mostly unverified — start with official paths” banner, and handoff, write-token and backup panels explain their bearer-link, single-token and restore boundaries.
- **Official procedure paths (0.0.46).** `/procedures` collects eight high-frequency official paths — death certificate & household cancellation, civil affairs/funeral official channels, social insurance/medical/pension, housing fund, bank deposits, mobile carriers, WeChat/Alipay balances, and notary/legal help — each with ordered steps, likely documents, where to go, official hotline, source links, provenance status, checked date and region notes. The page filters by category and prints cleanly. `/first-day` now shows the top three paths for the selected emergency and includes all matching paths in the downloaded action sheet. The funeral entry lists official civil-affairs/funeral-parlor channels only: no commercial “one-stop” packages, no referral fees.
- **First-day action path (0.0.45).** `/first-day` reads the real assets, heirs and platform policy library, then orders the first day for three emergencies: can't reach parents, a parent hospitalized, or the first day after a death. It shows who to call first, the top five assets in scenario order, missing credential locations, matched platform policy paths with provenance status and an official source link, and five concrete steps for today. Unmatched platforms say so instead of borrowing another platform's paperwork. A zero-script printable **First-Day Action Sheet** downloads straight from the browser.
- **Scenario-based family emergency drill (0.0.44).** The family drill starts by choosing a real emergency — can't reach parents, a parent hospitalized, or the first day after a death — plus a general run. Each scenario gives a three-task mission under a stopwatch, keeps the six independent walkthrough checks, and stores the scenario with the result so the history and blocker comparison show which emergency was rehearsed. Existing drill rows read back as `general` without a database migration.

Sensitive fields are encrypted before they reach the database, and exports are blocked while the vault is locked.

## Screenshots

**Local model compatibility and mobile polish (0.0.57)**

| Local Ollama detected and set as planner | LLM form with local presets and optional key | 390px overview |
| :---: | :---: | :---: |
| ![Local Ollama server discovered with one-click planner setup on mobile](docs/assets/screenshots/0.0.57/01-local-model-mobile-390.png) | ![LLM form with Ollama, LM Studio, llama.cpp and vLLM presets on mobile](docs/assets/screenshots/0.0.57/02-llm-form-mobile-390.png) | ![Compact overview hero on a 390px phone](docs/assets/screenshots/0.0.57/03-overview-mobile-390.png) |
| Scans loopback ports, tests and saves without an API key | Key optional for local servers; cloud APIs use the same form | No clipped stats row above the dock |
| **Two-column batch discovery** | **Readable audit rows** | **Harness planner source** |
| ![Compact two-column asset discovery cards on mobile](docs/assets/screenshots/0.0.57/05-discover-mobile-390.png) | ![Stacked audit entries with full event names and timestamps](docs/assets/screenshots/0.0.57/07-audit-mobile-390.png) | ![Harness overview showing saved local planner model and 180s timeout](docs/assets/screenshots/0.0.57/08-harness-mobile-390.png) |
| 390px list shortened from 5240 to 2876px | No clipped mid-word event names | Keyless local connection reports stored · 127.0.0.1 · 180s |

**Living emergency vs. after-death split (0.0.47)**

| Hospital scenario: no inheritance steps | 14 procedure paths (6 living + 8 after-death) | 390px mobile |
| :---: | :---: | :---: |
| ![Hospital scenario shows living-emergency note and three living official paths](docs/assets/screenshots/0.0.47/01-hospital-alive-path.png) | ![Procedure cards tagged living emergency or after-death](docs/assets/screenshots/0.0.47/02-procedures-lifecycle.png) | ![First-day action path on a 390px phone](docs/assets/screenshots/0.0.47/03-first-day-mobile.png) |
| No death certificate or inheritance notarization in the hospital scenario | Each card shows living/after-death, provenance and next review date | Single column, no horizontal overflow |

**Official procedure paths (0.0.46)**

| Eight sourced official paths | Official-only funeral entry | 390px mobile |
| :---: | :---: | :---: |
| ![Procedure cards with steps, hotlines and official source links](docs/assets/screenshots/0.0.46/01-procedures-desktop.png) | ![Funeral official channels filtered with hotline and no commercial referral](docs/assets/screenshots/0.0.46/02-procedures-funeral.png) | ![Official procedure cards on a 390px phone](docs/assets/screenshots/0.0.46/03-procedures-mobile.png) |
| 8 cards, 14 official source links, provenance and checked date | Only civil affairs and funeral parlor official channels | Single column, no horizontal overflow |

**First-day action path (0.0.45)**

| Emergency picker and family summary | Ordered assets with platform path | 390px mobile |
| :---: | :---: | :---: |
| ![Three emergency scenarios and the sample-family summary](docs/assets/screenshots/0.0.45/01-scenario-summary.png) | ![Hospital scenario ordered assets with Bank of China policy source](docs/assets/screenshots/0.0.45/02-priority-assets.png) | ![First-day path on a 390px phone](docs/assets/screenshots/0.0.45/03-first-day-mobile.png) |
| Pick an emergency; contacts and four live counts update | Top five assets, credential locations and unverified policy links | Single column, no horizontal overflow |

**Scenario-based family emergency drill (0.0.44)**

| Pick a real family emergency | Three-task mission and result history | 390px mobile |
| :---: | :---: | :---: |
| ![Four scenario cards with the hospital emergency selected](docs/assets/screenshots/0.0.44/01-drill-scenario-picker.png) | ![Saved partial drill with the hospital scenario label and blocker](docs/assets/screenshots/0.0.44/02-drill-saved.png) | ![Scenario picker and drill on a 390px phone](docs/assets/screenshots/0.0.44/03-drill-mobile.png) |
| Choose an emergency, then run it | Six checks plus scenario, result and blockers | Single-column scenario cards, no overflow |

**2-minute family handoff checkup (0.0.43)**

| Entry on the overview | Report: score, gaps and today's actions | 390px mobile wizard |
| :---: | :---: | :---: |
| ![2-minute checkup entry on the welcome card](docs/assets/screenshots/0.0.43/02-welcome-with-quick-check.png) | ![63-point report with three gaps and three actions](docs/assets/screenshots/0.0.43/03-quick-check-report.png) | ![One-question-per-screen wizard at 390px](docs/assets/screenshots/0.0.43/06-quick-check-mobile.png) |
| Checkup sits beside the sample family | 63 / basic steady; eight answers become an actionable list | Large single-column layout, no horizontal overflow |

**Ready out of the box (0.0.42)**

| Bare visit without a token | Console after the local sign-in link | Sample family loaded |
| :---: | :---: | :---: |
| ![Plain-language hint when a bare local visit has no write token](docs/assets/screenshots/0.0.42/01-bare-visit-hint.png) | ![Console after the local link connected this browser session](docs/assets/screenshots/0.0.42/02-quick-start.png) | ![Sample family loaded with checkup score 81](docs/assets/screenshots/0.0.42/03-loaded-with-token.png) |
| No raw technical error; explains how to connect | Token removed from the address bar and writes work | Checkup 81 proves the one-click demo path |

**Offline family handoff pack (0.0.41)**

| Generate one self-contained file | Opens offline from `file://` |
| :---: | :---: |
| ![Deliverables page with the fifth offline family handoff pack card](docs/assets/screenshots/0.0.41/deliverables-offline-pack.png) | ![The downloaded offline pack opened without a server](docs/assets/screenshots/0.0.41/offline-pack-file.png) |
| One click packages the report, checklist, legal templates and toolkit | No script tags, no local links, print-ready, about 18 KB |

**Handoff checkup, one-click demo and zero-account family page (0.0.40)**

| Handoff checkup on the overview | Agent fix waiting for approval |
| :---: | :---: |
| ![Overview with 81-point handoff checkup, severity bars and findings](docs/assets/screenshots/0.0.40/02-checkup.png) | ![Inline approval diff for the beneficiary fix](docs/assets/screenshots/0.0.40/03-approval.png) |
| Sample family at 81 / basic; severity bars and auto-fixable finding | The Agent only proposes; approve to apply the field-level fix |
| **Approved, score rises to 89 (handoff ready)** | **Simulated trigger and family link** |
| ![Overview after approval showing 89 points and handoff ready](docs/assets/screenshots/0.0.40/04-fixed.png) | ![Triggered demo bar with family link and sandbox note](docs/assets/screenshots/0.0.40/05-triggered.png) |
| Assets complete 6/6; two manual findings remain | Local trigger events and notification drafts; no real email sent |
| **Zero-account family page** | **Mobile overview at 390px** |
| ![Read-only family page for 林建国](docs/assets/screenshots/0.0.40/06-family.png) | ![Mobile overview showing checkup findings stacked](docs/assets/screenshots/0.0.40/07-mobile.png) |
| Opens from a one-time token link without an account; no scripts | Findings become two-column rows; no horizontal overflow |

**Encrypted attachments and checkpoint restore (0.0.39)**

| Encrypted evidence attachments | Checkpoints, verification and restore |
| :---: | :---: |
| ![Asset detail with encrypted attachment card](docs/assets/screenshots/0.0.39/asset-attachments.png) | ![Settings checkpoint panel with summary tiles and checkpoint list](docs/assets/screenshots/0.0.39/backup-panel.png) |
| Upload, download and delete files encrypted inside the vault, up to 2 MB each | Create, verify, download or schedule a restore; pending state survives reload |
| **Restore queued, restart required** | **Mobile checkpoint panel** |
| ![Checkpoint restore queued banner and disabled restore target](docs/assets/screenshots/0.0.39/backup-restore-scheduled.png) | ![Checkpoint panel at 390px](docs/assets/screenshots/0.0.39/backup-panel-mobile.png) |
| Clear restart notice and persisted pending state | Summary tiles stack and actions stay reachable at 390px |

**Assets, planning, policies and automation (0.0.38)**

| Asset list: composition bars and cards | Planning: readiness ring and journey |
| :---: | :---: |
| ![Asset list with composition bars and two-column cards](docs/assets/screenshots/0.0.38/assets.png) | ![Planning with progress ring, three-stage journey and release flow](docs/assets/screenshots/0.0.38/planning.png) |
| Clickable composition bars filter the list; rows became roomy asset cards | Readiness ring, readiness journey and four-step release flow at a glance |
| **Policy library: overview and provenance mix** | **Automation: run mix and 14-day usage** |
| ![Policy library with overview and provenance stacked bar](docs/assets/screenshots/0.0.38/policies.png) | ![Automation with run mix, spark bars and model usage bars](docs/assets/screenshots/0.0.38/automation.png) |
| Loaded, total and category counts sit together; provenance uses a stacked bar | Run states roll into a stacked bar; usage uses native spark bars and bar lists |

**Overview, deliverables and the family page (0.0.37)**

| Overview: progress ring and four-stage journey | The same page at 390px |
| :---: | :---: |
| ![Overview with progress ring, four stages, asset bars and handoff readiness](docs/assets/screenshots/0.0.37/overview.png) | ![Overview at 390px](docs/assets/screenshots/0.0.37/overview-mobile.png) |
| Maturity ring, amber heir warning, asset composition, handoff checklist and drill rate | Single column, no horizontal scroll, same visual cards |
| **Deliverables page** | **Handoff section before trigger** |
| ![Deliverables cards with plain-language descriptions](docs/assets/screenshots/0.0.37/deliverables.png) | ![Handoff readiness meter and numbered tiles](docs/assets/screenshots/0.0.37/handoff-pending.png) |
| Four deliverables as calm two-column cards; internal codes removed | “2 / 4 ready” with a segmented meter and a go-fix link per tile |
| **Family handoff page** | **Family page at 390px** |
| ![Family handoff page with hero stats, TOC and asset composition bars](docs/assets/screenshots/0.0.37/family-desktop.png) | ![Family handoff hero on a phone](docs/assets/screenshots/0.0.37/family-mobile.png) |
| Hero stats, eight-anchor contents, numbered sections and asset-composition bars | Summary cards stack cleanly; zero script, same CSP |
| **Overview after release** | **Handoff section after trigger** |
| ![Overview at 100% with all four stages done](docs/assets/screenshots/0.0.37/overview-released.png) | ![Released handoff link with visit count and revoke](docs/assets/screenshots/0.0.37/handoff-released.png) |
| 100%, all stages done, live handoff badge | Green live banner, large visit counter and two-step revoke |

**Family drill (0.0.35)**

| Six questions answered from the family's side | History and blocker comparison |
| :---: | :---: |
| ![Family drill form with six checks](docs/assets/screenshots/0.0.35/drill-form.png) | ![Drill history with blocker comparison](docs/assets/screenshots/0.0.35/drill-history-after.png) |
| All six checks must be answered before saving; blockers and suggestions are kept | Two runs are compared directly on blockers |

**Asset list and depth-field entry**

| Asset list | Single-record form |
| :---: | :---: |
| ![Asset list with type filters](docs/assets/screenshots/0.0.34/asset-list.png) | ![Asset form with depth fields expanded](docs/assets/screenshots/0.0.34/asset-form-depth.png) |
| Type filters and archived state | Base fields plus the expanded depth fields |

**Valuation and permanent delete**

| Asset detail | Delete confirmation |
| :---: | :---: |
| ![Asset detail with valuation basis and beneficiary](docs/assets/screenshots/0.0.34/asset-detail.png) | ![Permanent delete confirmation for an archived asset](docs/assets/screenshots/0.0.34/delete-confirm.png) |
| Valuation basis, ownership and beneficiary details | Permanent delete after archive, with confirmation |

Screens taken from the 0.0.47, 0.0.46, 0.0.45, 0.0.44, 0.0.43, 0.0.42, 0.0.41, 0.0.40, 0.0.39, 0.0.38, 0.0.37, 0.0.35 and 0.0.34 browser acceptance runs against isolated demo databases.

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

Every entry point calls the same command layer. Commands are declared once in `contracts/` and generated into Rust, TypeScript, OpenAPI and tool manifests, so the interfaces stay in sync. The backend is a Rust modular monolith; the console is Vue 3; storage is SQLCipher with field-level encryption for secrets and personal data.

## Quick start

**Release package (recommended, ready to use):** unpack the Linux x86_64 archive, run the installer and start script; no nginx required:

```bash
tar -xzf digilegacy-0.0.42-linux-x86_64.tar.gz
cd digilegacy-0.0.42
./install.sh --prefix "$HOME/digilegacy" --data-dir "$HOME/digilegacy-data"
"$HOME/digilegacy/bin/digilegacy-start"
```

The start script prints `http://127.0.0.1:8787/` and a local sign-in link that connects the browser session automatically; it opens the browser on desktop sessions. Add `--no-open` to only print the address and local link.

**From source:** you need Rust, Node.js and a C toolchain for SQLCipher.

```bash
node tools/generate.mjs

DIGILEGACY_BIND=127.0.0.1:8787 \
DIGILEGACY_API_TOKEN=change-me \
DIGILEGACY_PUBLIC_URL=https://digilegacy.example.com \
cargo run -p digilegacy-server

cd web
npm install
npm run dev
```

Open `http://127.0.0.1:5173`. Write actions use the token configured in **Settings → Connections**. `DIGILEGACY_PUBLIC_URL` is the public origin of the deployment (no trailing slash); the family handoff link in the final notice is prefixed with it. Without it the notice only carries the relative path `/family/<token>`, which you must join with your platform URL before forwarding.

CLI and MCP are local entry points too:

```bash
cargo run -p digilegacy-cli -- health
cargo run -p digilegacy-cli -- commands --json

printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | cargo run -p digilegacy-mcp
```

## Repository layout

```text
core/          domain logic, contracts, storage, security, integrations
apps/          HTTP server, CLI and MCP entry points
web/           Vue console
contracts/     commands, tools, errors, schemas and generated OpenAPI
content/       policy data and translations
docs/          product, architecture, operations and delivery docs
tools/         generators, architecture checks and release gates
```

## Documentation

- [Documentation index](docs/README.md)
- [Product positioning](docs/POSITIONING.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Verification and release gates](docs/VERIFICATION.md)
- [Operations](docs/operations/README.md)
- [Governance](docs/GOVERNANCE.md)
- [简体中文文档](docs/zh-CN/README.md)

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before changing a command, schema or policy. Report security issues through [SECURITY.md](SECURITY.md), not a public issue.

## License

MIT. See [LICENSE](LICENSE).
