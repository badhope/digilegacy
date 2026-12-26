# Verification

English | [简体中文](zh-CN/VERIFICATION.md)

Every change runs through the same gates. The goal is not a green badge; it is confidence that the contract, the data and the user path still agree.

## One command

```bash
./tools/verify.sh
```

This runs the contract check, architecture rules, Rust formatting and linting, the Rust workspace tests, Web typecheck and tests, the Web production build and bundle budgets.

Useful individual commands:

```bash
node tools/generate.mjs --check
node tools/arch-check.mjs
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd web && npm run typecheck && npm test && npm run build
node tools/bench/web-budget.mjs
```

## What each gate protects

| Gate | Question it answers |
|---|---|
| Contract generation | Did a command, tool, schema or error drift between clients? |
| Architecture check | Did an entry point grow business logic, or a removed path return? |
| Rust format and lint | Is the backend mechanically clean? |
| Rust tests | Do domain rules, storage upgrades and entry points still behave? |
| Fuzz smoke | Do seeded malformed inputs panic a parser or leak markup? |
| Backup and restore | Can an authenticated checkpoint be created, listed and verified, and does an offline restore reach health with a valid audit chain? |
| HTTP metrics | Does a read-only endpoint expose request counts, status classes and latency buckets without personal data? |
| Web typecheck | Do generated types and components agree? |
| Web tests | Do cache, routing and page states still work? |
| Web accessibility | Do every route and modal layer pass the axe WCAG A/AA rules, and do light/dark text tokens hold at least 4.5:1? |
| Visual regression (manual) | Do nine fixed-viewport snapshots still match the committed baseline, including dark and mobile overview? |
| Production build | Does the app compile without hidden runtime-only imports? |
| Bundle budget | Did a change quietly make the main experience heavier? |
| Schema diagnostics | Does a fresh database open at the expected version, and can the sanitized diagnostic export read the audit chain? |
| Capacity and restore drills (manual) | Does the reference dataset meet the latency targets, and does a checkpoint restore reach health within RTO? |
| DNS rebinding drill (manual) | Does a hostname resolved once still connect to the validated public address after the DNS answer changes to a private address, with no second query? |

## Test layers

- **Domain tests** cover state transitions, validation and provenance rules.
- **Store tests** open a database, apply migrations and verify the resulting schema.
- **Application tests** exercise use cases without HTTP.
- **Network guard tests** cover metadata/private/link-local URL rejection, loopback allowance and signed policy-feed transport against a local HTTP server.
- **SMTP TLS tests** start local STARTTLS and implicit TLS servers with a test certificate, then verify the full mail dialog and UTF-8 body.
- **Live Chromium smoke** renders the current route/theme/viewport matrix (24 combinations in 0.0.46) against the installed package or the real API + Vue dev server. It requires a `main` element, no horizontal overflow, no page exceptions, no API 5xx and no console errors, and runs axe WCAG A/AA/2.2 AA with colour contrast enabled in the real browser. The first run found two `label-content-name-mismatch` violations in the topbar (search and language buttons); both were fixed. The 0.0.34–0.0.40 runs passed all 18; 0.0.41–0.0.43 had 18–20 routes and 0.0.44–0.0.46 pass 20–24 routes with zero axe violations; evidence is `docs/operations/measurements/live-browser-0.0.34-2026-11-22.json` plus `live-browser-` snapshots for 0.0.35 through 0.0.46 dated 2026-12-25. This supplements, but does not replace, human screen-reader review.
- **Release package drill** builds a versioned tar archive, unpacks it under a fresh HOME, prefix and data directory, installs, starts, checks health and metrics, runs `diagnostics export`, creates and verifies a checkpoint, uninstalls while preserving data, reinstalls against the preserved database and finally purges. Evidence: `docs/operations/measurements/install-0.0.38-2026-12-25.json`, `install-0.0.37-2026-12-25.json` and `install-0.0.36-2026-12-25.json` (0.0.35: `install-0.0.35-2026-12-25.json`; 0.0.34: `install-0.0.34-2026-11-22.json`; the 0.0.19 drill remains as historical evidence).
- **Outbound resolution tests** resolve a loopback URL, assert every returned address passes the block rules, and reject metadata, CGNAT, benchmarking, reserved and documentation ranges. The HTTP, policy-sync and SMTP paths then connect to the resolved address list instead of resolving the hostname again.
- **Fuzz smoke tests** use fixed seeds and 45,000 inputs across five public boundaries: URL validation, recovery seals, paper shares, KDF parameters and HTML escaping. They are deterministic regression tests, not coverage-guided fuzzing.
- **Checkpoint CLI test** creates a checkpoint in a temporary encrypted store, lists it, verifies its manifest, and confirms `security status` sees the audit record.
- **Connections route test** mounts `Settings/Settings/connections` with the handoff guide and connection form, then runs the same axe gate used by every other route.
- **Server tests** cover transport behavior, error mapping, the metrics snapshot, middleware counting of both handled routes and fallback 404s, and the absence of secrets or asset names in the output.
- **Diagnostics test** exports the structural snapshot and requires `audit.valid`, the current schema version (v22 since 0.0.39), 34 tables and no row values.
- **Family handoff tests** cover 256-bit tokens with only a SHA-256 hash stored, idempotent issue per trigger event, the stage-4 requirement, identical not-found results for unknown, malformed and revoked tokens, access counts, revocation by check-in, HTML escaping on the public page, the public-route headers and body, and `/family/` endpoint behaviour through the real router.
- **Family drill tests** cover server-derived outcomes (passed / partial / blocked), six-check completeness and order normalisation, invalid input rejection, plan completeness, platform counting, history order and summary counts; the application test asserts the `drill.record` audit row and overview totals, the store test covers the v1 stub replacement, and the Web test covers history comparison, the submit gate and error retention.
- **Capacity drill** seeds 1,000 assets, 250 heirs and 10,000 audit rows, then runs 1,200 reads and 120 writes over real HTTP. The 2026-11-20 result was read p95 9.54 ms / p99 11.09 ms and write p95 3.70 ms with zero errors.
- **Restore drill** copies a verified 3.5 MB checkpoint to a new path, starts a temporary instance, probes health, reads counts and verifies 10,120 audit rows. The 2026-11-20 result was healthy in 158 ms.
- **Web tests** cover cache behavior, routing, page states, modal focus containment, the mobile navigation drawer, and axe WCAG A/AA scans of the app shell, the three dialogs and all sixteen feature routes.
- **Route accessibility tests** mount each view against the real router, settle its data, then run axe on the rendered body. A failing route reports the violation ID and help text, so a new page cannot regress silently.
- **Contrast tests** parse the light and dark design tokens and require at least 4.5:1 for 15 foreground/background pairs in each theme. This supplements axe, which cannot compute colour contrast reliably in jsdom.
- **Manual smoke** checks the path a person actually clicks.
- **Visual regression** captures nine fixed-viewport WebP shots against a mock build with a frozen clock, locale and theme. It runs outside `tools/verify.sh`; see [tools/visual/README.md](../tools/visual/README.md).

## Policy source precheck

`content/policies/platforms.json` holds 152 policies and every provenance row
starts as `unverified`. `python3 tools/policies/source_audit.py` produces a
review worklist, not a verification result.

- 2026-11-20: 152/152 URLs present and HTTPS; 150 platform root URLs, only 2
  specific deep links; 17 duplicate groups covering 38 entries.
- Reachability: 134 reachable, 2 blocked, 2 broken, 11 timeout, 3 transport
  errors. Timeout/blocked is not proof of a dead source.
- 152/152 still need human review because every row is a root URL, a duplicate,
  or did not return a clean 2xx/3xx.
- Evidence: `docs/operations/measurements/policy-sources-2026-11-20.json`;
  worklist: `docs/operations/policy-source-worklist.csv`; procedure:
  `docs/operations/POLICY-SOURCES.md`.
- Boundary: the script does not edit policy data or provenance. A reachable
  home page does not prove the page contains the cited rule.
- The verify gate now byte-compiles the policy audit, clean-host drill and
  capacity scripts; the 0.0.36 and 0.0.37 full runs are **233 Rust + 107 Web** tests, with
  **53 commands / 23 tools / 72 schemas / 21 errors** and schema v21 / 33 tables.

## Manual smoke before release

1. Start the API and the Web console with a fresh data directory.
2. Run `printf '%s\n' "<master-password>" | digilegacy security init`, save the recovery code, restart the API, and confirm `/api/v1/overview` returns `423 VAULT_LOCKED` until the Web lock screen accepts the password.
3. Run `DIGILEGACY_VAULT_PASSWORD="<master-password>" digilegacy assets list` against the same database and confirm the CLI returns the asset list; without the variable it must exit with `VAULT_LOCKED`.
4. Create an asset, edit it, and confirm the detail page and delivered report show the same value.
5. Configure an heir and complete a check-in.
6. Ask the Agent to draft a plan; confirm a write step waits for approval.
7. Approve one write and reject another with a reason; confirm both outcomes are audited.
6. Sync a policy feed and confirm the library is unchanged until a candidate is approved.
7. Open the mobile layout and the dark theme; check for overflow and unreadable text.
8. On a narrow viewport, open the navigation drawer with the keyboard: focus should enter the drawer, `Escape` should close it and return focus to the menu button.
9. Open the tools page and move through the search field and permission filter with the keyboard; both should announce a name, and the filter should expose its current value.
10. Build the mock console, start the preview server and run `python3 tools/visual/regress.py`; all nine shots should stay within the 0.4% pixel budget. Then start the API and the dev server and run `python3 tools/visual/live_smoke.py`; all 18 route/theme/viewport combinations should pass.
11. Create a checkpoint with `security checkpoint --label smoke`, list it, run `security verify <id>` and confirm `security status` reports the new `lastBackupAt`.
12. Read `/api/v1/metrics`; confirm counters increase after a few requests and contain no path, asset name or token.
13. Run `diagnostics export --allow-write --json`; confirm `audit.valid: true` and schema v20 / 32 tables.
14. Run `unshare -Urnm python3 tools/security/dns_rebind_drill.py`; confirm PASS, one A query, a pinned connection and a rejected rebound resolution.

## Release checklist

- [ ] `./tools/verify.sh` passes.
- [ ] The changelog describes user-visible changes.
- [ ] The English and Chinese docs describe the same behavior.
- [ ] No secret, token or local path is committed.
- [ ] The generated artifacts are current.
- [ ] A backup and restore path has been tested when storage changed.
- [ ] The clean-host drill passes: `python3 tools/package/clean_drill.py`; the evidence JSON records archive SHA256, install, export, checkpoint, uninstall and reinstall.
- [ ] A verified checkpoint exists before any migration or destructive repair; restore follows the offline runbook.

The detailed Chinese verification record keeps the historical evidence for each delivery. The English page describes the gates and the expected behavior, not a running tally.

## 0.0.47 living emergency vs. after-death split (2026-12-26)

- `/procedures` now holds **14 official paths** (6 `alive` + 8 `after_death`), each with `lifecycle`, `nextReviewAt` (2027-03-26), sources, provenance and region notes. Living cards: `bank-deposit-alive`, `medical-insurance-alive`, `housing-fund-illness`, `mobile-carrier-alive`, `wechat-alipay-alive`, `bank-card-alive`; the 8 existing after-death cards are restricted to the `first_day` scenario.
- `/first-day` skips inheritance policy matching in `phone_unreachable` and `hospital`, shows a living-emergency note on assets, counts official paths in the fourth summary stat (3 / 3 / 8), and tags procedure cards with `生前应急` / `身后继承` plus next-review date. The action sheet states the scenario lifecycle and omits inheritance material in living scenarios. Category counts: government 3, finance 5, platform 4, legal 1, funeral 1; provenance 6 verified / 8 source-cited; 23 source link entries, 18 unique URLs.
- `tools/procedures/link_check.py` audits the 18 unique URLs: 17 reachable, 1 NHC page returned HTTP 412 to the script (anti-bot; flagged for manual browser check). Evidence `docs/operations/measurements/procedure-links-0.0.47-2026-12-26.json`.
- Sidebar grouped into 家庭交接 / 应急工具 / 高级（运维）; quick-check export renamed 2 分钟体检应急行动卡; policy library shows an unverified-leads banner pointing to `/procedures`; handoff panel adds a bearer-link warning; settings explains single write token, `#token` exposure and JSON-backup non-import boundary.
- Tests: procedures unit tests validate 14 cards, lifecycle/scenario exclusivity, provenance counts and next-review dates; first-day tests add inheritance-only-on-first-day and phone-unreachable no-inheritance sheet. Acceptance scripts `first_day.py` and `procedures.py` updated to assert the split in both directions.
- Gate: `./tools/verify.sh` exit 0; **242 Rust + 140 Web**; budgets unchanged/OK (entry 133.75/134 KB, vendor 101.83/130 KB, max route 41.50/44 KB FirstDayView, JS gzip 189.41/190 KB, CSS 36.37/38 KB, total 225.79/228 KB).
- Installed 0.0.47 archive real Chromium: `/procedures` 14 cards (6 alive / 8 after-death), 6 filters, 23 source links (18 unique HTTPS), 6 verified + 8 source-cited, funeral filter 1 card, finance filter 5 cards, next review visible, 390px no overflow; `/first-day` phone stats 2 / 6 / 0 / 3, hospital page has living note, zero inheritance source links and no death/inheritance wording, first-day shows inheritance policy; hospital sheet **12,997 bytes** with zero `<script>` and no inheritance terms; after-death sheet **23,875 bytes** with China Bank inheritance policy. Evidence `procedure-links-0.0.47-2026-12-26.json`, `procedures-0.0.47-2026-12-26.json`, `first-day-0.0.47-2026-12-26.json`.
- Live smoke 24/24 PASS, axe 0, zero page/API errors, no horizontal overflow (`live-browser-0.0.47-2026-12-26.json`); archive `packages/digilegacy-0.0.47-linux-x86_64.tar.gz` (sha256 as listed in the sidecar `.sha256`, authoritative); clean-host drill 14/14 PASS (`install-0.0.47-2026-12-26.json`).
- Boundary: bearer family link still has no second factor/family account; one write token covers all writes; JSON backup cannot be restored in one click; real-family pilot, Windows/macOS native packages, hosted demo, real SMTP/multi-day triggers and manual accessibility testing remain undone. Static mock demo bundle can be built with `tools/package/build_demo_site.sh`; no hosting was performed.

## 0.0.46 official procedure path library (2026-12-25)

- **Catalog and page.** `content/procedures/procedures.json` holds 8 official paths (death certificate/household cancellation, funeral official channels, social insurance/medical/pension, housing fund, bank deposits, mobile carriers, WeChat/Alipay, notary/legal); `web/src/features/procedures/ProceduresView.vue` adds `/procedures` with category filters, print button, provenance pills and checked dates. Official sources were retrieved/fetched on 2026-12-26 where cited; 5 entries are `verified` against their official page, 3 are `source_cited` (official rule/portal or official public statement linked, local materials not item-by-item confirmed).
- **First-day integration.** `/first-day` adds scenario top-3 procedure cards plus a collapsible remainder and full-library link; `firstDayPack.ts` includes every scenario-matching procedure in the offline sheet; entries added on overview checkup card, `/first-day` header and `/quick-check` report. Funeral entry lists official Chaozhou civil-affairs/funeral-parlor channels only and explicitly excludes commercial “one-stop” packages/paid agents/referral fees.
- **Tests and accessibility.** New `procedures.test.ts` (4 tests) and one additional first-day sheet test; route accessibility gate has 19 cases; `router.test.ts` covers `/procedures`; live smoke adds `/procedures` desktop and mobile (24 routes).
- **Real Chromium** (`tools/visual/procedures.py`, installed 0.0.46 package): 8 cards, 6 category filters, **14 HTTPS official source links**, 5 verified / 3 source-cited; funeral filter yields one card with 0768-6701347, official-only wording and `chaozhou.gov.cn` source; finance filter yields 2 cards; 390px scrollWidth = 390; zero console errors. Evidence `docs/operations/measurements/procedures-0.0.46-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.46/`.
- **First-day regression** (`tools/visual/first_day.py`): phone scenario shows 3 procedure cards (mobile / WeChat-Alipay / bank); first-day scenario shows death certificate / funeral / social insurance plus 5 collapsed paths; downloaded sheet **13,896 bytes**, 0 `<script>` tags, print CSS, includes official procedure paths and excludes commercial “one-stop” wording. Evidence `docs/operations/measurements/first-day-0.0.46-2026-12-25.json`.
- **Gate and budgets.** `./tools/verify.sh` exit 0: **242 Rust + 138 Web tests in 25 files**; contracts 67 / 23 / 87 / 21; schema v22 / 34 tables; entry 131.97/134 KB, vendor 101.83/130 KB, max route 39.44/44 KB (FirstDayView), JS gzip 185.07/190 KB, CSS 36.21/38 KB, total 221.28/228 KB.
- **Live browser smoke.** 24/24 routes PASS on the installed package, axe 0 violations, zero page/API errors and no horizontal overflow (`docs/operations/measurements/live-browser-0.0.46-2026-12-25.json`).
- **Archive and clean host.** `packages/digilegacy-0.0.46-linux-x86_64.tar.gz` (sha256 `6e4c50967c45733e78365a9919c1c2dfcd7133c4f514600ddcf475e4b55b7a02`; sidecar `.sha256` authoritative); clean-host drill **14/14 PASS** (`docs/operations/measurements/install-0.0.46-2026-12-25.json`).

## 0.0.45 first-day action path: real assets + policy paths (2026-12-25)

- **New lazy route `/first-day`.** Reads the real plan, active assets and policy library through existing read-only commands (assets/policies paged up to five/three pages), then `web/src/features/first-day/model.ts` deterministically orders assets for `phone_unreachable`, `hospital` and `first_day`. Shows contacts with primary executor, four live counts (reachable contacts, active assets, credential gaps, matched policies), five top assets + remaining collapsible list, and five scenario steps; every asset links to `/assets/:id`.
- **Policy matching and provenance.** Exact platform/name first, then a bounded keyword table (WeChat vs WeChat Pay by asset kind, Alipay, housing fund, social insurance, medical insurance, domains, blogs, iCloud/Apple ID, QQ, GitHub, Baidu Netdisk, Aliyun Drive). Matched cards show “材料 / 口径”, process clue, provenance pill (default unverified) and an `http(s)`-only official source link; unmatched platforms show an explicit “no matching entry” notice. `firstDayPack.ts` builds a zero-script printable First-Day Action Sheet (7,854 bytes in acceptance) with HTML-escaped user text and sanitized URLs; `firstDayPackFileName` whitelists scenario values.
- **Entries and copy.** Links added on the empty-overview welcome card, overview checkup card and `/quick-check` report; route copy lives in `content/i18n/first-day/{zh-CN,en-US}.json` inside the lazy chunk; global keys `nav.firstDay`, `overview.demo.firstDayLink`, `overview.checkup.firstDayLink` added.
- **Unit and accessibility tests.** New `firstDay.test.ts` (6 tests: ordering, policy matching/no-guessing, five/rest split and gaps, missing holder/heirs/contact, HTML escaping/URL sanitization/file naming); route accessibility gate now has 18 cases; `router.test.ts` covers `/first-day`; live smoke adds first-day desktop and 390px mobile (22 routes).
- **Real API + Chromium** (`tools/visual/first_day.py`, installed 0.0.45 package): sample load true; 3 scenarios, default active `联系不上爸妈`; 2 contacts, primary `林晓梅`; counts `2 / 6 / 0 / 5`; phone scenario orders WeChat/chat then family mailbox and shows no pairing for the mailbox; hospital scenario puts `定期存款` first with `书房保险柜 · 存单夹`, `中国银行` policy card (`未核实，以官方为准`, `材料 / 口径`, official link), `查看其余 1 项资产`, 5 today steps; first-day scenario puts `社保与公积金记录` first; downloaded **7,854-byte** sheet with 0 `<script>` tags, print CSS and boundary; 390px scrollWidth = 390; zero console errors. Evidence `docs/operations/measurements/first-day-0.0.45-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.45/`.
- **Gate and budgets.** `./tools/verify.sh` exit 0: **242 Rust + 132 Web tests in 24 files**; contracts 67 / 23 / 87 / 21; schema v22 / 34 tables; entry 131.51/134 KB, vendor 101.83/130 KB, max route 34.22/40 KB (FirstDayView), JS gzip 176.07/178 KB, CSS 34.78/36 KB, total 210.85/214 KB.
- **Live browser smoke.** 22/22 routes PASS on the installed package (adds first-day desktop/mobile), axe 0 violations, zero page/API errors and no horizontal overflow (`docs/operations/measurements/live-browser-0.0.45-2026-12-25.json`).
- **Archive and clean host.** `packages/digilegacy-0.0.45-linux-x86_64.tar.gz` (sha256 `61d65ea520221720c2fa31d8cbfc9fc205c1fe842e0acedee6bfa28cf4ca4ef1`; sidecar `.sha256` authoritative); clean-host drill **14/14 PASS** (`docs/operations/measurements/install-0.0.45-2026-12-25.json`). First-day browser run also passes against the installed package.

## 0.0.44 scenario-based family emergency drill (2026-12-25)

- **Four drill scenarios.** Existing six-question family drill now starts with an emergency picker: `phone_unreachable` (联系不上爸妈), `hospital` (爸爸住院急用钱), `first_day` (家人离世第一天), and `general` (常规演练). Each scenario shows a three-task mission under the existing stopwatch, then the same six independent-walkthrough checks. Copy is bilingual in `content/i18n/{zh-CN,en-US}/ui.json`.
- **Scenario persisted without a schema migration.** `drill.record.input.json` accepts optional `scenario` (enum, default `general`); `drill.output.json` returns it. The domain stores new rows as `{scenario, checks}` in the existing `checks_json` column and reads legacy bare-array rows back as `general`; schema stays v22 / 34 tables. Contract counters stay 67 commands / 23 tools / 87 schemas / 21 error codes; OpenAPI and mock regenerated.
- **History and audit.** Saved drills show a scenario pill in history; the audit line includes `scenario=…`. `DrillSection.vue` resets answers but keeps the selected scenario for re-runs; 390px cards stack in one column.
- **Unit and accessibility tests.** New Rust domain test `legacy_array_checks_read_back_as_general_scenario` plus scenario validation/round-trip assertions; Web `DrillSection.test.ts` covers four scenario cards, hospital mission copy and `scenario: "hospital"` in the submitted payload. Route accessibility gate unchanged (23 files / 125 Web tests).
- **Real API + Chromium** (`tools/visual/drill_scenario.py`, installed 0.0.44 package): four scenario cards, default active `联系不上爸妈`, selecting `爸爸住院急用钱` shows three tasks; five "能" + one "不能" saves a **部分走通** run with one blocker, history pill `爸爸住院急用钱`, reload keeps the scenario and blocker, API returns `scenario=hospital`, `result=partial`, `blockerCount=1`, six checks; 390px scrollWidth = 390; zero console errors. Evidence `docs/operations/measurements/drill-scenario-0.0.44-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.44/`.
- **Gate and budgets.** `./tools/verify.sh` exit 0: **242 Rust + 125 Web tests in 23 files**; contracts 67 / 23 / 87 / 21; schema v22 / 34 tables; entry 130.88/132 KB, vendor 101.83/130 KB, max route 25.98/28 KB (QuickCheckView), JS gzip 164.02/166 KB, CSS 32.99/34 KB, total 197.02/200 KB.
- **Live browser smoke.** 20/20 routes PASS against the installed package, axe 0 violations, zero page/API errors and no horizontal overflow (`docs/operations/measurements/live-browser-0.0.44-2026-12-25.json`).
- **Archive and clean host.** `packages/digilegacy-0.0.44-linux-x86_64.tar.gz` (sha256 `992479737eedecec5b1b28e9c2ab58f7e9298cab3186e657a8be3877fecb23b8`; sidecar `.sha256` authoritative); clean-host drill **14/14 PASS** (`docs/operations/measurements/install-0.0.44-2026-12-25.json`). Scenario drill browser run also passes against the installed package.

## 0.0.43 2-minute family handoff checkup and First-Day Action Pack (2026-12-25)

- **New `/quick-check` route.** Eight one-per-screen questions (holder, primary executor, phone/WeChat/Alipay, deposits/social insurance, photos/chat/cloud, credential location, family division, drill); `web/src/features/quick-check/model.ts` scores deterministically out of 100 with the three riskiest gaps and three actions for today; `firstDayPack.ts` builds a zero-script printable First-Day Action Pack in the browser; `QuickCheckView.vue` supports anonymous download, empty-workspace one-click save plus full `handoff` offline export, and a no-overwrite guard for existing workspaces.
- **Overview entry and copy.** Primary welcome-card CTA "2 分钟体检：给爸妈做一次数字交接", plus a checkup link for existing workspaces; new bilingual keys `nav.quickCheck`, `overview.demo.quickCheck`, `overview.checkup.quickCheckLink`; 390px single-column layout has no horizontal overflow.
- **Unit and accessibility tests.** New `quickCheck.test.ts` (100 ready, 0 needs work, 63 partial, HTML escaping and filename); route axe gate now covers 17 routes; router contract test covers `/quick-check`.
- **Real API + Chromium** (`tools/visual/quick_check.py`): anonymous visitor completes 8 questions and downloads a 6,595-byte first-day pack (0 script tags); authenticated empty workspace reports 63 / 基本稳妥 with 3 gaps and 3 actions, downloads a 6,639-byte first-day pack and a 14,790-byte full offline pack, reads back three category assets on `/assets`; 390px scrollWidth = 390; zero console errors. Evidence: `docs/operations/measurements/quick-check-0.0.43-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.43/`.
- **Gate and budgets.** `./tools/verify.sh` exit 0: **241 Rust + 125 Web tests in 23 files**; contracts stay 67 / 23 / 87 / 21; schema v22 / 34 tables; entry 127.20/130 KB, vendor 101.83/130 KB, max route 25.98/28 KB (QuickCheckView), JS gzip 162.32/163 KB, CSS 32.79/33 KB, total 195.11/196 KB.
- **Live browser smoke.** 20/20 routes PASS (adds quick-check desktop and 390px mobile), axe 0 violations, zero page/API errors and no horizontal overflow (`docs/operations/measurements/live-browser-0.0.43-2026-12-25.json`).
- **Archive and clean host.** `packages/digilegacy-0.0.43-linux-x86_64.tar.gz` (sha256 `a73526cf827a12ef01e7ca9a6b8349b8369dc9782550e730ec95449a3e3c7a78`; sidecar `.sha256` authoritative); clean-host drill **14/14 PASS** (`docs/operations/measurements/install-0.0.43-2026-12-25.json`). Quick-check browser run also passes against the installed package.

## 0.0.42 ready out of the box: same-origin Web and local auto-connect (2026-12-25)

- **Same-origin hosting.** The `digilegacy-server` fallback serves `<prefix>/web` (or `DIGILEGACY_WEB_DIR` / source `web/dist`): `/` and `/overview` return `index.html`, `/assets/*` returns hashed assets with immutable cache headers, missing assets and path traversal return 404, `/api/*` keeps its JSON 404 contract, and non-GET/HEAD returns 405. Server test `same_origin_web_console_serves_spa_and_assets_safely` passes.
- **Start script and plain-language guidance.** `packaging/start.sh` prints (and opens on desktop sessions) `http://127.0.0.1:8787/#token=…`; `web/src/platform/bootstrapToken.ts` consumes the fragment before Router initialization, stores it in sessionStorage and removes it from the address bar; `main.ts` enforces that order. The empty welcome card adds "Start from scratch"; a missing token shows a plain-language hint and maps `AUTH_REQUIRED` to a friendly error. Three Web tests added.
- **Real API + Chromium quick-start** (`tools/visual/quick_start.py`): a bare visit shows the no-token hint and friendly error; opening `/#token=local-test-token` lands on `/overview`, stores the token in sessionStorage, shows "Start from scratch", loads the sample family at checkup 81 with zero console errors. Evidence: `docs/operations/measurements/quick-start-0.0.42-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.42/`.
- **Gate and budgets.** `./tools/verify.sh` exit 0: **241 Rust + 120 Web tests in 22 files**; 67 commands / 23 tools / 87 schemas / 21 error codes; schema v22 / 34 tables; entry 126.55/128 KB, vendor 101.83/130 KB, route max 24.63/26 KB (OverviewView), JS gzip 151.22/152 KB, CSS gzip 31.06/32 KB, total 182.29/183 KB.
- **Doc corrections.** Install docs, runbooks and packaging README now describe same-origin hosting, `DIGILEGACY_WEB_DIR` and `--no-open`, and replace stale `schemaVersion: 19 / 32 tables` with v22 / 34 tables.
- **Archive and clean host.** `packages/digilegacy-0.0.42-linux-x86_64.tar.gz` (sha256 `cd8abad0a458a1c16ef4e348ac7dacad4df40930be28ea2a1133cbd7012e2e46`; sidecar `.sha256` authoritative); clean-host drill **14/14 PASS** — same-origin Web root, `/overview` fallback, hashed asset 200, missing asset 404, start-script local link and authenticated `demo.load`; evidence: `docs/operations/measurements/install-0.0.42-2026-12-25.json`. Quick-start browser check against the installed package also passes.

## 0.0.41 offline family handoff pack (2026-12-25)

- **Export kind `handoff`.** `deliver.export` now writes a single self-contained, zero-script HTML offline family handoff pack (`digilegacy-handoff-<timestamp>.html`) with holder, asset mix, heir contacts, all four deliverables and print CSS. `handoff_offline_page` gives it separate boundary copy: it is labelled an offline copy that does not auto-update when records change or when a link is revoked. Unit test `handoff_export_is_a_self_contained_script_free_pack` plus an offline-copy assertion in `handoff_page_escapes_holder_input_and_marks_boundaries`.
- **Deliverables UI.** Fifth full-width card "离线家庭交接包" generates and downloads through the existing job pipeline; `export.input.json` kind enum gains `handoff`; mock, OpenAPI and bilingual copy updated.
- **Real API + Chromium** (`tools/visual/offline_pack.py`): card visible → generate → download `digilegacy-handoff-20261225-063749.html` (18,414 bytes) → contains 林建国, 云端家庭照片, 数字遗产报告, 办理清单, `@media print`, offline boundary; 0 `<script>` tags and 0 localhost references → opened via `file://` shows 2,973 chars → 390px scrollWidth equals innerWidth 390, no page errors. Evidence: `docs/operations/measurements/offline-pack-0.0.41-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.41/`.
- **Tests.** 240 Rust + 117 Web tests pass; contracts unchanged at 67 commands / 23 tools / 87 schemas / 21 error codes; budget 150.63/151 KB JS gzip, 31.04/32 KB CSS, 181.67/182 KB total.
- **Real Chromium route smoke:** 18/18 PASS, zero axe violations, zero page/API errors (`docs/operations/measurements/live-browser-0.0.41-2026-12-25.json`). Clean-host drill **12/12 PASS** (`docs/operations/measurements/install-0.0.41-2026-12-25.json`); archive sha256 `6250e50b10c6f47522fe7f200ee29e4b03ad7d5da02488bd03a216167f332311`.

## 0.0.40 handoff checkup, sample-family demo and overview rebuild (2026-12-25)

- **Domain and application.** `core/domains/src/checkup.rs` scores handoff readiness deterministically (100 − 25 per critical / − 8 per warning / − 3 per note), grades `handoff_ready` ≥85, `mostly_ready` ≥60 else `needs_work`, and emits findings plus up to five fix steps. `core/application/src/demo.rs` seeds sample family 林建国 (two heirs, six assets, DMS enabled), refuses to overwrite real records, resets only demo data and triggers four local events plus a notification draft with a real `/family/<token>` link without sending email.
- **Contracts and schema.** Commands 62 → 67 (`handoff.checkup`, `demo.status`, `demo.load`, `demo.reset`, `demo.trigger`), schemas 84 → 87, tools 23, error codes 21; schema remains v22 / 34 tables. `generate --check` and `arch-check` pass.
- **Unit and component tests.** 239 Rust + 117 Web tests in 21 files pass (`tools/verify.sh` exit 0), including three Rust demo/checkup tests and `web/src/platform/demoMock.test.ts`.
- **Real API + Chromium demo flow** (`tools/visual/demo_flow.py`): welcome card → load sample → checkup 81 / 基本稳妥 → Agent fix awaiting approval with field-level diff → approve → 89 / 交接就绪 → simulated trigger → `/family/<43-char token>` page contains 林建国 and 云端家庭照片 (2,931 chars) → 390px scrollWidth equals innerWidth 390. Evidence: `docs/operations/measurements/demo-flow-0.0.40-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.40/`.
- **Real API + Chromium route smoke:** 18/18 routes pass, zero axe violations, zero page/API errors, no horizontal overflow (`docs/operations/measurements/live-browser-0.0.40-2026-12-25.json`).
- **Budget.** Entry 127.51/128 KB, vendor 104.27/130 KB, route max 24.21/26 KB (OverviewView), JS gzip 150.49/151 KB, CSS gzip 31.03/32 KB, total 181.52/182 KB.
- **Archive and clean host.** `packages/digilegacy-0.0.40-linux-x86_64.tar.gz`; sidecar `.sha256` is authoritative; clean-host drill **12/12 PASS** (`docs/operations/measurements/install-0.0.40-2026-12-25.json`).

## 0.0.38 shared visualization layer and main-page rebuild

- **Seven shared components, all tested.** `ProgressRing`, `StatStrip`, `BarList`, `MeterBar`, `StackedBar`, `JourneyTrack` and `SparkBars` sit in `web/src/shared/ui/` with no chart dependency; `visualizations.test.ts` covers ring clamping and aria labelling, valid `<dl>` structure in `StatStrip`, `aria-pressed` plus selection emission in `BarList`, `StackedBar`, router links in `JourneyTrack`, axis rendering in `SparkBars` and the `progressbar` role in `MeterBar`.
- **Four main pages rebuilt.** Assets draws a clickable composition `BarList` from `app.overview.assetKinds`, keeps search and the kind/status selects, shows “showing N items” and uses two-column card links. Planning pairs a readiness `ProgressRing` with a three-stage `JourneyTrack` (amber when an heir has no email), then a four-step release-flow track. Policies shows loaded / total / category counts with a four-segment provenance `StackedBar` explicitly labelled as the filtered subset, and hides the candidate panel when empty. Automation shows four `StatStrip` blocks, a run-state `StackedBar`, 14-day `SparkBars` and a per-model `BarList`. Internal eyebrow codes across smaller pages were moved to i18n keys, and type, controls and spacing were enlarged in settings and the secondary automation/assets views.
- **Contracts and mocks.** `agent.usage.summary` and `policies.candidates.list` were added to `contracts/mocks.json`; generated mock and OpenAPI are refreshed; version 0.0.38; schema v21 / 33 tables; 53 commands / 23 tools / 72 schemas / 21 errors.
- Gate: `./tools/verify.sh` exit 0; **233 Rust + 114 Web** tests in 19 files; typecheck and production build clean; budget OK at entry 109.07/128 KB, vendor 101.83/130 KB, route max 22.49/24 KB (SettingsView), JS gzip 139.08/146 KB, CSS gzip 28.37/29 KB, total 167.45/175 KB. Budget was deliberately raised from 105/128/24/134/25/159 KB for the shared visualization layer and rebuilt pages.
- Mock preview at 1440×1000 and 390×844 confirmed no horizontal overflow and no page errors on the rebuilt pages; four screenshots live in `docs/assets/screenshots/0.0.38/` and are referenced from the READMEs. Visual regression baseline refreshed (9 shots).
- Real API + Chromium smoke: **18/18** routes, zero axe violations, zero page errors, zero API errors, no horizontal overflow (`docs/operations/measurements/live-browser-0.0.38-2026-12-25.json`).
- Archive: `packages/digilegacy-0.0.38-linux-x86_64.tar.gz` (sha256 `557125a2d6f42ea4a2f99863fc6f28f72f42dc08c028dcbc56748aa9abd63a87`); clean-host drill **12/12 PASS** (`docs/operations/measurements/install-0.0.38-2026-12-25.json`).
- Boundary: presentation and shared-component work only; business logic, storage, API routes, security posture and release-chain behaviour are unchanged; `MeterBar` is tested but not used by a page yet; no usability test with real families yet.

## 0.0.37 visual redesign

- **Overview rebuilt around a visual answer.** An SVG progress ring shows the maturity score, with a short sentence and a four-stage track (profile, heirs, assets, trigger) that marks done state and warns in amber when an heir has no email. Three cards summarize asset composition as horizontal bars (six kinds for seven demo assets), handoff readiness as a four-segment meter plus a two-column checklist, and drill pass rate as a meter with the latest run time. Next steps still list only real blockers; recent activity translates audit strings into readable sentences and collapses consecutive identical updates as `×N`. `app.overview` adds `profileReady` and `assetKinds`; schema stays at v21 / 33 tables.
- **Calmer deliverables page and family page.** Deliverables are two-column cards with an icon, index, 23 px title, one plain-language line and a status pill; internal codes (`DOM-07`, `DOM-08`, “API-first … deliver.export”) are gone. The handoff section shows a “2 / 4 ready” headline with a four-segment meter and numbered tiles, a green live banner once released, a large visit counter and the two-step revoke. The family page gains a four-stat hero, an eight-anchor table of contents, numbered sections, asset composition bars, four deliverable anchor cards, 390 px rules and print rules; it keeps zero scripts, the same CSP and headers, and no secrets. Deliverable HTML now prints localized category and executor labels instead of raw enum values.
- **Accessibility and layout fixes.** Removed the stage-button `aria-label` override that caused `label-content-name-mismatch`; fixed the 390 px stat grid so the third and fourth stats span the full row.
- Real API + Chromium: **34/34** checks — 75% overview with amber heir warning, 6 asset bars totaling 7 assets, 2/4 handoff readiness, deliverables cards without internal codes, 390 px no horizontal overflow, trigger to stage 4, final notice with a `/family/<43-char token>` URL, released link card, family page 200 with 4 stats / 6 kind bars / 8-anchor TOC / 4 deliverable cards / no script tags, axe clean (CSP-bypassed test context only for axe injection), visit counting, mobile hero and bars. Evidence: `docs/operations/measurements/redesign-e2e-0.0.37-2026-12-25.json`; screenshots in `docs/assets/screenshots/0.0.37/`.
- Gate: `./tools/verify.sh` exit 0; **233 Rust + 107 Web**; **53 commands / 23 tools / 72 schemas / 21 errors**; schema v21 / 33 tables; entry 104.77/105 KB, route max 22.48/24 KB (SettingsView; OverviewView 12.32), JS gzip 133.35/134 KB, CSS 24.85/25 KB, total 158.19/159 KB. The budget was raised deliberately from 99/128/23.5/152 KB for this pass.
- Visual regression baseline refreshed (9 shots; overview light/dark/mobile and deliverables reviewed by eye); live Chromium 18/18 routes, 0 axe violations, 0 page/API errors, no horizontal overflow (`docs/operations/measurements/live-browser-0.0.37-2026-12-25.json`).
- Archive: `packages/digilegacy-0.0.37-linux-x86_64.tar.gz`; the sidecar `.sha256` is authoritative and the archive carries `SHA256SUMS`. Clean-host drill 12/12 PASS; evidence `docs/operations/measurements/install-0.0.37-2026-12-25.json`.
- Boundary: a presentation pass over overview, deliverables and the family page, not the whole console; overview summarizes recorded data and is not a legal or financial opinion; no usability test with real families yet.

## 0.0.36 family handoff

- Schema v21 adds `handoff_links` (token hash only, trigger event, created/last-used timestamps, use count, revoked timestamp), taking the table count to 33. A v20 database with 32 tables upgrades in place and keeps its assets, heirs and drill rows.
- At trigger stage 4 the final notification includes `/family/<token>` built from `DIGILEGACY_PUBLIC_URL` (or a relative path with an explicit warning when unset). The page renders the holder, asset count, boundary notice, heir contacts and the four deliverables from the same renderer as the console, with no password, private key, recovery code or script.
- A check-in or a second-confirmed owner revoke closes active links; unknown, malformed and revoked tokens share one 404 page that does not name the holder; the page is served with no-store, no-referrer, noindex, DENY, nosniff and `default-src 'none'`.
- Commands: `deliver.handoff.list` and `deliver.handoff.revoke` (CLI and HTTP, not MCP); overview gains `triggerEnabled` and `heirsMissingEmail` so next steps point at the blocking items first. `install.sh` accepts `--public-url`.
- Real API + Chromium on an isolated upgraded database: 29/29 checks. Evidence: `docs/operations/measurements/handoff-e2e-0.0.36-2026-12-25.json`; screenshots in `docs/assets/screenshots/0.0.36/`.
- Gate: `./tools/verify.sh` exit 0; **233 Rust + 107 Web**; **53 commands / 23 tools / 72 schemas / 21 errors**; schema v21 / 33 tables; entry 98.04/99 KB, vendor 101.41/130 KB, route max 22.48/24 KB, JS gzip 127.99/128 KB, CSS 23.30/23.5 KB, total 151.29/152 KB.
- Live Chromium: 18/18 routes, 0 axe violations, 0 page or API errors, no horizontal overflow. Evidence: `docs/operations/measurements/live-browser-0.0.36-2026-12-25.json`.
- Archive: `packages/digilegacy-0.0.36-linux-x86_64.tar.gz`; the sidecar `.sha256` is authoritative and the archive carries `SHA256SUMS`. Clean-host drill 12/12 PASS; evidence `docs/operations/measurements/install-0.0.36-2026-12-25.json`.
- Boundary: the page is only reachable while the self-hosted instance is running; the link is a bearer link with no family accounts; the 152 policies remain `unverified` and the page repeats that; it is not a legal opinion and has not been tried with a real family outside the project.

## 0.0.34 asset depth

- Schema v19 adds six nullable `digital_assets` columns (`ownership_share`, `credential_location`, `expires_at`, `quantity`, `unit`, `value_status`), keeping 32 tables. The asset form exposes eight optional fields behind “More details”; the detail page renders them without inventing blanks.
- The asset list has a fifteen-kind filter that survives pagination. The create form supports "save and continue" and keeps the kind and valuation basis. Text drafts survive a route change; a type-only form does not reopen as a draft.
- Archived assets can be permanently deleted with `confirm: true`. Active assets return `CONFLICT`, missing confirmation returns `400`, and a successful delete is audited as `asset.delete`. `assets.delete` is deliberately not exposed through MCP.
- Partial updates now preserve omitted platform, amount, note and deep fields; explicit empty strings still clear them. `valueStatus=unknown` clears the amount and rejects a later non-empty amount.
- Real Chromium on an isolated database: six records, financial filter 1 item, deep form, save-and-continue (`financial` / `insured` retained), text-draft restore, type-only form not restored, archived delete list 6→5, GET 404 and audit row. Evidence: `docs/operations/measurements/ux-asset-depth-0.0.34-2026-11-22.json`; screenshots in `screenshots-0.0.34-ui/`.
- Gate: `./tools/verify.sh` exit 0; **211 Rust + 99 Web**; **49 commands / 23 tools / 67 schemas / 21 errors**; schema v19 / 32 tables; entry 87.36/88 KB, vendor 101.41/130 KB, route max 22.48/24 KB, JS gzip 120.97/121 KB, CSS 22.12/23 KB, total 143.09/144 KB.
- Live Chromium: 18/18 routes, 0 axe violations, 0 page or API errors, no horizontal overflow. Evidence: `docs/operations/measurements/live-browser-0.0.34-2026-11-22.json`.
- Archive: `packages/digilegacy-0.0.34-linux-x86_64.tar.gz`; the sidecar `.sha256` is authoritative and the archive carries `SHA256SUMS`. Clean-host drill 12/12 PASS; evidence `docs/operations/measurements/install-0.0.34-2026-11-22.json`.
- Boundary: identifiers and credential locations describe where a credential is kept; they never store a password, private key or recovery code. Hard delete is archive-only, with no bulk-delete or undo window.

## 0.0.19 recovery and failure limit

- Added `security.recover`: draft permission, `requiresUnlock=false`, `POST /api/v1/security/recover`, CLI `security recover` reading the code from stdin. The application vault gate explicitly allows the recovery command while locked.
- `security.unlock` and `security.recover` share an in-process limiter: five failures inside 60 seconds block attempts for 30 seconds and return `429 RATE_LIMITED`; a correct password is also refused while blocked, and success resets the counter. The existing `RATE_LIMITED` error keeps the total at 21.
- The Web lock screen switches between master password and recovery code. Recovery uses `autocomplete=one-time-code`; empty input, wrong code and rate limiting have localized messages. Real Chromium covered password, recovery, relock and 390 px: 0 axe violations on the lock screen and unlocked page, the wrong-password message is "主密码不正确", recovery opens the main region, 0 page errors and no mobile horizontal overflow.
- Isolated vault real API: locked overview `423` → wrong password `400` → correct unlock `200` → overview `200` → relock, recovery `200` → assets `200` (one item) → relock. Five wrong passwords were `400/400/400/400/429`; a correct password during the block still returned `429`.
- CLI: status readable while locked; `assets list` without `DIGILEGACY_VAULT_PASSWORD` exited 5 with `VAULT_LOCKED`; with the variable it read one item; `security recover` succeeded, but the next independent process was still locked. Evidence: `security-recovery-0.0.19-2026-11-20.json`.
- Gate: `./tools/verify.sh` exit 0, **184 Rust + 79 Web**, **44 commands / 23 tools / 60 schemas / 21 errors**, schema v16 / 31 tables. Entry 80.75/82 KB, JS gzip 104.95/105.2 KB, CSS gzip 20.22/21.1 KB, total 125.17/125.5 KB. Log: `/tmp/digilegacy-verify-0.0.19.log`.
- Live Chromium: 14/14 routes, 0 axe violations, no page errors, no horizontal overflow, `live-browser-0.0.19-2026-11-20.json`; 9/9 visual baselines, max 0.173%.
- Boundary: the limiter is process-local and resets on restart; the recovery code remains a one-time offline material printed only at setup; the SQLCipher file key is unchanged, and the vault DEK still covers field keys and the session only.

## 0.0.19 release archive

- `tools/package/build.sh` produced `packages/digilegacy-0.0.19-linux-x86_64.tar.gz` (18,293,344 bytes, SHA256 `53f86e570d59571dccfd27c0df789af665978551f4d413d61c14296cb805e8ee`).
- Clean-host drill: 12/12 PASS, fresh HOME/prefix/data/minimal environment; install, health v16/31, diagnostics, checkpoint verification, uninstall preserving data and keys, reinstall reading the preserved database, and full purge. Evidence: `install-0.0.19-2026-11-20.json`; the archive SHA matches the package.
- Live Chromium 0.0.19: 14/14 routes, 0 axe violations, no page errors, no 390 px horizontal overflow. Evidence: `live-browser-0.0.19-2026-11-20.json`.
- Recovery and rate limiting passed through API, CLI, desktop and mobile lock screens; evidence: `security-recovery-0.0.19-2026-11-20.json`. Visual regression: 9/9.

## 0.0.18 release archive

- `tools/package/build.sh` produced `packages/digilegacy-0.0.18-linux-x86_64.tar.gz` (18,274,248 bytes, SHA256 `0b947a3dd13f5618f0e324bf9e4182029052f3e21f6efc7b9ba941bd6f252ee6`).
- Clean-host drill: 12/12 PASS, archive unpacked, health v16/31, diagnostics valid, checkpoint verified, uninstall preserved data and keys, reinstall read the preserved database. Evidence: `docs/operations/measurements/install-0.0.18-2026-11-20.json`.
- Live Chromium 0.0.18: 14/14 routes, 0 axe violations, no page errors, no horizontal overflow. Evidence: `docs/operations/measurements/live-browser-0.0.18-2026-11-20.json`.
- Vault lock drill: locked overview 423, wrong password 400, correct unlock 200, overview 200, relock assets 423; CLI blocked without `DIGILEGACY_VAULT_PASSWORD`. Evidence: `docs/operations/measurements/security-lock-0.0.18-2026-11-20.json`.

## 0.0.31 built-in starter pack

- Schema v18 / 32 tables. `agent_skills.builtin` is added and the v18 pack is seeded once through the migration ledger. A real existing database upgraded to 8 built-in skills (3 enabled); `agent.harness.status` returned `skills.builtin: 8` and `builtinMcp: 6`.
- The bundled `digilegacy-mcp` answered `initialize` + `tools/list` with 20 read/draft tools and `overview.get` returned `isError: false`. The three write tools are intentionally absent from the MCP manifest and remain behind platform approval.
- Harness shows 23 tools, 6 MCP catalog entries and 8 skills. The MCP catalog uses native expandable rows; the bundled entry is open by default and shows source, transport, real command and official docs. Built-in skills carry a badge; local-model cards say weights are downloaded on demand and never bundled.
- Planner regression: a fresh DB system prompt contains the user skill plus 数字资产盘点, 执行人交付手册 and 平台遗产政策核对.
- Gate: `./tools/verify.sh` exit 0; 202 Rust + 83 Web; **48 commands / 23 tools / 65 schemas / 21 errors**; schema v18 / 32 tables; entry 82.70/83 KB, JS gzip 116.00/116 KB, CSS gzip 21.66/22 KB, total 137.65/138 KB.
- Live Chromium: 18/18 routes, 0 axe violations, no page errors, no 390 px overflow. Evidence: `docs/operations/measurements/live-browser-0.0.31-2026-11-22.json`; screenshots in `screenshots-0.0.31/`.
- Archive: `packages/digilegacy-0.0.31-linux-x86_64.tar.gz`; the sidecar `.sha256` is authoritative. Clean-host drill 12/12 PASS; evidence `docs/operations/measurements/install-0.0.31-2026-11-22.json`, including an archive-SHA consistency check.

## 0.0.32 grouped asset entry

- Asset `kind` expands from seven to fifteen values, grouped into eleven entry sections: financial, real estate & vehicles, physical & collectibles, intellectual property, business, digital accounts, virtual items, files/devices/domains, subscriptions & memberships, identity & rights, and other.
- All seven legacy kinds and rows remain valid. The change is additive with no migration; schema stays v18 / 32 tables.
- Boundary: liabilities and access materials are deliberately absent from the asset table. A mortgage cannot inflate the asset count, and a recovery code is not a saleable asset. Both remain separate ledgers for a later release. The policy library remains a rule catalog, not a user asset list. See `docs/operations/ASSET-TAXONOMY.md`.
- Tests: Rust creates one asset of every declared kind; Web fails if a kind is missing from the groups or appears twice.
- Gate: `./tools/verify.sh` exit 0; **203 Rust + 85 Web**; **48 commands / 23 tools / 65 schemas / 21 errors**; schema v18 / 32 tables; entry 82.70/83 KB, JS gzip 116.74/117 KB, CSS gzip 21.66/22 KB, total 138.39/139 KB.
- Live Chromium: 18/18 routes, 0 axe violations, no page errors, no 390 px overflow. Evidence: `docs/operations/measurements/live-browser-0.0.32-2026-11-22.json`.
- Archive: `packages/digilegacy-0.0.32-linux-x86_64.tar.gz`; the sidecar `.sha256` is authoritative. Clean-host drill 12/12 PASS; evidence `docs/operations/measurements/install-0.0.32-2026-11-22.json`.

## 0.0.33 asset entry UX fixes

- Human CNY values are normalized before submit (`¥3,200`, `1,200,000`, `1.2万`, `50万`, `120万`, `3200元`). Non-numeric appraisal prose stops in the form with a specific hint; the API still receives a number. Lists and detail headers render `¥3,200` / `¥1,200,000`, with `—` for a blank value.
- Asset search now matches notes as the placeholder already promised. Before the fix `q=学费` returned 0 rows; after the fix it returns the student bank asset. A Rust regression test covers the note path.
- Five personas, 16 active assets and all 15 kinds were exercised on an isolated database. Every kind was additionally submitted through the real single-entry form and verified through `assets.list`; 390 px form/list and the 36-item batch catalog were checked in Chromium. Evidence: `docs/operations/measurements/ux-asset-entry-0.0.33-2026-11-22.json`; report: `docs/zh-CN/operations/UX-ASSET-ENTRY-2026-11-22.md`.
- Gate: `./tools/verify.sh` exit 0; **204 Rust + 87 Web**; **48 commands / 23 tools / 65 schemas / 21 errors**; schema v18 / 32 tables; entry 83.07/84 KB, JS gzip 117.29/118 KB, CSS gzip 21.67/22 KB, total gzip 138.96/139 KB.
- Live Chromium: 18/18 routes, 0 axe violations, no page errors, no horizontal overflow. Evidence: `docs/operations/measurements/live-browser-0.0.33-2026-11-22.json`; screenshots in `screenshots-0.0.33/`.
- Archive: `packages/digilegacy-0.0.33-linux-x86_64.tar.gz`, 18,713,138 bytes, SHA256 `3c388e8a5d731967c1f92dd39bcaf596a03c39a23eb5d47761e1549b5be46f32`; the sidecar `.sha256` is authoritative. Clean-host drill 12/12 PASS; evidence `docs/operations/measurements/install-0.0.33-2026-11-22.json`.
- Boundary: `value` stays numeric; appraisal and sum-insured prose go to the note. The asset list still lacks a kind filter, the single form still lacks save-and-continue, and deep fields (account identifier, ownership share, beneficiary, credential location, expiry, quantity/unit) are not exposed in this release.
