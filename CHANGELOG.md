# Changelog

## [Unreleased]

### Added

- **User-first UX pass (R10).** A brand-new workspace no longer opens on a 22/100 score, empty charts, `0 of 0 complete` copy and disabled-by-empty CTAs: the overview now shows one calm first-run panel (`.firstrun`) with a single primary action “从空白开始：登记第一项资产” that opens `/assets?new=1` with the asset editor already expanded, a secondary 2-minute checkup link, a three-step card (record one asset → name who gets it → turn on safety check-in), privacy cues and a compact sample-family strip below the fold. The sample strip keeps the existing `载入样例家庭` button and `.demo-auth-hint`, so the quick-start flow still passes. On populated workspaces the hero primary button now routes to the first real next item (`primaryNextPath`) instead of always `/planning`, and “查看审批” only appears when `approvalsPending > 0`; the checkup summary switches to a no-fix copy when nothing is auto-fixable. User-facing jargon was replaced across zh-CN/en-US and matching backend/mock copy: `DMS`/`触发链`/`布防` → `安全签到`/`守护中`, `Agent` → `智能助手`, `比赛演示模式` → `样例体验`, `Store`/`HTTP write`/`DIGILEGACY_API_TOKEN` → vault / write access / write token, `新建运行`/`运行定义`/`工具目录` → `开始新任务`/`这次想做什么`/`可用能力`; navigation `应急` → `指南`; Settings now defaults to **Security & data** (`/settings/security`), labels tabs `安全与数据 / 连接与通知 / 高级`, moves the notification guide above the local-model panel, and rewrites security/connection hints without env-var or CLI names. On phones the Assets page flex-orders toolbar + list/empty state before the “家庭构成” chart (desktop order unchanged). English and Chinese dictionaries stay at 1020 keys each; entry budget 188→190 KB (measured 188.95). Report: `docs/benchmark/R10-ux-review.md`.

- **Deep security pass and second library-replacement round (R9).** Planner endpoints now go through the same outbound policy as integrations (`resolve_external_url`, pinned DNS, no redirects, no system proxy, 4 MiB response cap); MCP probe, model-list, policy-sync and local-model probe HTTP reads are bounded (2/8 MiB and a local-model cap). The server rejects foreign `Host` headers with `403 FORBIDDEN` (DNS-rebinding guard: `localhost`, `*.localhost`, IP literals, `DIGILEGACY_ALLOWED_HOSTS` and the host of `DIGILEGACY_PUBLIC_URL` pass), export downloads send `no-store` / `nosniff` / `no-referrer` / CSP and sanitize the Content-Disposition filename, and the console no longer accepts `?token=` query tokens (it scrubs them without storing). `policies.provenance.set` moves from `draft` to `write` with mandatory Agent approval and is no longer exposed over MCP (MCP tools 20 → 19, write 3 → 4, draft 2 → 1; generated artifacts, mock harness counts, built-in catalog and MCP pagination tests updated). Changing or clearing the family-page passcode rotates every per-link `claim.action.*` secret; KDF parsing rejects empty and >64-byte salts across v1/v2/v3. Keyring first-start uses `tempfile` + `persist_noclobber`, backup/restore/anchor/checkpoint writes are atomic private temp-file writes, checkpoint sidecar paths preserve non-UTF-8 names, table-name quoting follows SQL double-quote escaping, hex uses `HEXLOWER`, and local-model sidecar detection/termination uses `sysinfo` instead of `/proc` + external `kill`. Cross-crate `test_lock()` serializes process-global vault tests (fixes the PR #82 flaky CI failure) and the rustls test helper uses `ServerConfig::builder_with_provider()` with a narrowly scoped `#[allow(deprecated)]` only for `ring::default_provider()` so it builds cleanly on rustls 0.23.46 and 0.23.49 (fixes PR #84/#85 clippy). Full report: `docs/benchmark/R9-deep-audit.md`.

- **Shamir recovery shares are now a first-class flow (SEC-03 closure).** `security.shares.create` splits the vault data key into 2–10 printable shares (optional shared passphrase) and returns the share codes plus a printable kit HTML exactly once; only kit metadata (threshold, total, batch fingerprint, created time, passphrase flag, KDF salt) is stored in `app_settings` — shares never touch the database. `security.shares.recover` rebuilds the key from any threshold shares, verifies it against the vault verifier and unlocks the session through the same unlock rate limiter. Wired through contracts (76 commands / 100 schemas), `POST /api/v1/security/shares` and `POST /api/v1/security/shares/recover`, the CLI (`digilegacy-cli security shares create|recover`), a new Settings → Security & data “Recovery shares” panel (one-time codes, print / download kit HTML) and a new “Use recovery shares” mode on the lock screen.

- **Check-in reminders and staged heir notices (R2 benchmark batch).** `plan::evaluate` now queues a reminder to the holder (`trigger.remind`, buckets 7 days / 1 day before the deadline) and an overdue notice at trigger start (`trigger.overdue`), deduplicated per check-in cycle through `trigger_events` (`remind.7d` / `remind.1d`) and the `(trigger_event_id, recipient)` unique key — no schema change. Stage 1–3 now queue `trigger.stage1` / `trigger.stage2` / `trigger.stage3` notices to heirs and emergency contacts; these only explain the stage and never carry links, passcodes or asset details.
- **One-tap email check-in links with a two-step confirm page (anti-prefetch).** New public route `/checkin/{token}`: a GET only renders a “我一切安好，确认签到” button (mail scanners and link previews change nothing), a POST performs the check-in. The token is stored as a SHA-256 digest in `app_settings` (`checkin.token`), rotated by every reminder, and cleared by any successful check-in (console or link). New `core/domains/src/checkin.rs` (`issue_token` / `verify_token` / `clear_token` / `checkin_url`), `Application::checkin_via_token` / `checkin_link_state`, and 410 “签到链接已失效” for stale links.
- **Reminder email for the holder.** `plan.profile.set` accepts an optional `email` (omitted keeps the stored value, `""` clears it) and `plan.output.json` exposes `holder.email`; the Planning page profile form adds “提醒邮箱（可选）” with inline validation and shows the address on the holder card; the trigger card explains the reminder cadence (6 new i18n keys ×2 languages, 982 → 988).

- **Offline handoff pack now proves itself (R3 benchmark batch).** The exported single-file HTML ends with a self-check block: `内容自校验（SHA-256）` plus a 64-hex checksum and a one-line `sha256sum` recipe. The checksum is computed over the whole document with its own 64 zero placeholder in place, so anyone can zero the displayed value, hash the file and compare — any edit to the page breaks the equation, with no second file, script or network needed. The page stays zero-script with inline CSS only (no `<link>`, `<img>`, `@import`, `url(`, `<iframe>` or `<form>`), asserted by a new test.
- **Owner sees the exported file's SHA-256.** After “下载离线交接包”, the Handoff panel shows `文件 SHA-256: …` (from the export job result, merged across job polling) so the holder can run `sha256sum` on the downloaded file and confirm it was not corrupted or swapped. New `handoff.offline.hash` i18n key (988 → 989), no new CSS.

- **Audit chain verification with an anchor kept beside the database (R4 benchmark batch, after immudb's client auditor).** A new `audit.verify` command (read) re-checks the hash chain and compares the chain head with `audit-anchor.json` in the database directory — deliberately outside the database, so restoring an older copy cannot roll the proof back with it. Anchor status is one of `created / advanced / ok / rollback / none`; when the anchored entry is missing or its hash changed the command returns `valid:false, chainValid:true, anchorStatus:"rollback"` and leaves the old anchor untouched. `audit.reanchor` (write) accepts the current head on purpose only when the chain itself is intact (`CONFLICT` otherwise), records itself as an `audit.reanchor` entry and anchors the new head. Exposed as `POST /api/v1/audit/verify` and `POST /api/v1/audit/reanchor`, CLI `audit verify` / `audit reanchor --allow-write`, and a “校验审计链 / 以当前链头重新锚定” control on the Settings → Security & data audit card with a red rollback warning. Contracts: **79 commands / 102 schemas** (`audit.verify.output.json` reused by both commands, 3 new mock fixtures).
- **Checkpoint restore drills (R4).** `security.checkpoint.drill` (read) verifies a checkpoint file, restores it into a throw-away `digilegacy-drill-<pid>-<nanos>` directory, opens it with the same `Store::open` (SQLCipher key and schema migration included), runs `integrity_check()`, `schema_version()`, `table_count()` and `verify_audit_chain()`, then removes the scratch directory — the live database is never touched. It returns `{id, ok, integrity, schemaVersion, tables, auditValid, auditChecked, auditHead}`. Exposed as `POST /api/v1/checkpoints/{id}/drill`, CLI `security drill <id>`, and a “恢复演练” button on every BackupPanel row with a `演练通过 / 演练失败` pill and a detail line (15 new i18n keys ×2 languages, 989 → 1004; no new CSS).

- **MCP server upgraded to the 2026-07-28 protocol shape (R5 benchmark batch, after the rust-sdk / rmcp reference).** `apps/mcp/src/main.rs` now negotiates the protocol through `initialize`: it echoes a requested revision among `2024-11-05 / 2025-03-26 / 2025-06-18 / 2025-11-25` and falls back to `2025-11-25` for anything else (including `2026-07-28`, which has no initialize handshake), and adds `instructions`. Notifications (no `id`) are never answered; malformed envelopes get `-32600`, bad JSON `-32700`; `resources/list` is gone (`-32601`) because `capabilities` only declares `tools`. `tools/list` is paginated (10 per page, decimal `cursor`, invalid cursor `-32602`). Unknown tools and non-object arguments are JSON-RPC `-32602`; business failures stay `isError:true` results with `{code,message}`; successful object results also carry `structuredContent` next to the pretty text. Requests declaring the inline lifecycle in `params._meta` (`io.modelcontextprotocol/protocolVersion >= 2026-07-28` + `clientCapabilities`) get `resultType:"complete"` and, for `tools/list`, `ttlMs:60000` + `cacheScope:"private"`; unknown versions get `-32022` with `{requested, supported}`; `server/discover` reports the five versions, capabilities, `ttlMs:0`, `cacheScope:"private"` and `_meta["io.modelcontextprotocol/serverInfo"]`. Legacy peers keep the old byte shape. `tools/generate.mjs` now writes `outputSchema` (object-root schemas) and `annotations.openWorldHint:false` into all 20 MCP tools (`cargo test -p digilegacy-mcp`: 10 new tests).
- **Local model discovery understands Ollama and llama.cpp states (R5).** `apps/server/src/local_models.rs` keeps `/v1/models` as the open path but adds per-server probes: Ollama asks its native `/api/tags` first (model list plus `modelDetails{parameterSize, quantization, family, sizeBytes}`) and `/api/version` (shown as `v0.5.7` on the settings card), falling back to `/v1/models`; a 401/403 from `/v1/models` marks the server `status:"auth_required"` instead of hiding it (`llama-server --api-key …`); when `/v1/models` fails, `/health` is tried — 200 means `status:"ready"` with an empty model list, 503 containing “loading” means `status:"loading"`. Probes run on loopback only, do not follow redirects (`Policy::none()`) and reject bodies over 512 KiB. New optional service fields: `probe` (`ollama-tags / openai-models / health`), `status`, `version`, `modelDetails`; old fields stay. `core/integrations` `llm_models_url` now trims trailing slashes and turns a pasted `…/v1/chat/completions` into `…/v1/models`. The Settings → Connections local-server cards show the version chip and “模型正在加载…” / “该服务要求 API Key…” hints, reusing `.local-service-empty` (no new CSS).

- **Contract fixtures and the OpenAPI document are now checked like code (R6 benchmark batch, after typeshare / specta / utoipa).** New `tools/contract-check.mjs` is a zero-dependency JSON Schema subset validator (type/required/properties/additionalProperties/items/enum/const/length/pattern/min-max and same-directory `$ref`) that validates all 102 schemas (26 refs) and every `contracts/mocks.json` fixture against its command's output schema — it immediately caught four stale fixtures (`plan.get` missing `holder.email` / `trigger.lastCheckIn` / `trigger.nextCheckAt`, `agent.approvals.decide` missing `runId` / `tool` / `createdAt`, `agent.harness.status` missing `skills.builtin` and the six `builtinMcp` entries plus old tool counts, `skills.upsert` missing `builtin`), all fixed; 56/79 commands have fixtures and 56/56 conform. `tools/arch-check.mjs` now runs the fixture gate and asserts `Cargo.toml` workspace version == `web/package.json` version (0.0.63). `contracts/openapi.json` gained `components.securitySchemes.bearerAuth` with `security` on all 38 write operations (which always document `401 AUTH_REQUIRED`, matching the server's write-token gate), a 200 envelope requiring `success/code/message/data/details/traceId` with `const` success/code, an `ErrorEnvelope` schema (20-code enum, `data: null`) referenced by every 4xx/5xx response grouped by HTTP status, `x-cli / x-tool / x-mcp / x-agent` entry-point links on every operation, and 13 top-level `tags`.
- **Route titles and focus handoff for screen readers (R6).** New `web/src/app/routeA11y.ts`, installed in `main.ts` before the router starts, turns the previously unused `meta.titleKey` into `document.title` ("总览 · DigiLegacy" / "Overview · DigiLegacy"), re-applies it when the locale switches, and after in-app navigations moves focus to `#main` (`preventScroll`) unless focus is already inside `#main` or the target carries a hash — the first navigation never steals focus.
- **`prefers-reduced-motion` is now live, not read once (R6, after VueUse `usePreferredReducedMotion`).** New `web/src/shared/useReducedMotion.ts` subscribes to the media query's `change` event (and cleans up on unmount). `AmbientBackdrop.vue` follows it both ways: `reduce` cancels the animation frame and adds `.is-static` (`data-ambient="static"`), `no-preference` rebinds listeners, repaints and resumes; `HandoffScene.vue` stops the WebGL renderer and switches to the static still image when the OS flips to reduce mid-session.
- **Full-repository bug sweep and dependency replacements (R8).** Dependency upgrades clear every known advisory: `rusqlite` 0.40 → 0.44 (`libsqlite3-sys` 0.41 / `sqlcipher-src` 422, CVE-2026-119375), yanked `serde`/`serde_core`/`serde_derive` 1.0.229 → 1.0.230, `serde_json` 1.0.154 → 1.0.158 (RUSTSEC-2026-0649/0650/0659) and `url` 2.5.8 → 2.5.9 (RUSTSEC-2026-0592); `npm audit` in `web/` goes from 4 moderate dev advisories to 0. `chrono 0.4.45` keeps its unmaintained warning (no fixed release; migration to `time` would change persisted time semantics). Fixed defects: `vault.rs` external URL/IP validation now uses `url::Url` and rejects backslashes/userinfo/control characters while normalising hostnames, and `ipv4_from_v6` blocks IPv4-mapped, IPv4-compatible, NAT64 (`64:ff9b::/96`), 6to4 (`2002::/16`) and `0/8` SSRF bypasses; `backup.rs` hashes files in 64 KiB chunks, copies with `fs::copy` at 0600 and verifies the HMAC in constant time; `shares.rs` / `render` escape through `html-escape`; `connections_health::host_port` brackets bare IPv6 hosts; `local_models` removes an existing target before rename and reads `active_port` through `url::Url`; `handoff::resolve` distinguishes the 90-day first-open window from the 30-day active window; `tools/visual` scripts bind loop variables in event callbacks (`ruff` B023, 37 sites). Hand-written implementations replaced by libraries: SMTP state machine → `lettre 0.11`, e-mail validation → `email_address`, MIME → `mime` / `mime_guess`, form decoding → `url::form_urlencoded`, JSON Schema validation in `tools/contract-check.mjs` → `ajv` + `ajv-formats`, reduced-motion → `@vueuse/core` `usePreferredReducedMotion`, dialog focus trap → `focus-trap`, base64 → `js-base64`, HTML escaping → `escape-html`, hex → `data_encoding::HEXLOWER`. Frontend budgets raised: entry 166 → 188 KB (measured 186.04), JS gzip 248 → 260 KB (measured 257.44), total gzip 301 → 312 KB (measured 309.46); CSS 53 unchanged. Full report: `docs/benchmark/R8-full-audit.md`.

### Changed

- **Security behaviour changes from R9.** Requests with a non-local `Host` header are rejected unless the hostname is in `DIGILEGACY_ALLOWED_HOSTS` or `DIGILEGACY_PUBLIC_URL`; reverse proxies that forward `proxy_set_header Host $host` must configure one of them (see RUNBOOK / INSTALL). `policies.provenance.set` now requires the write token and human approval and is not callable via MCP. `?token=` URLs are ignored and stripped instead of being stored (use `#token=`).
- **Stronger Argon2id tier for recovery-share passphrases (ADR-0005).** Vault unlock keeps `m=19 MiB, t=2, p=1`; share-kit passphrases are now wrapped with `m=64 MiB, t=3, p=1` in the same self-describing `v3.<m>.<t>.<p>.<salt>` format, so existing kits keep working and the parse bounds stay unchanged.
- **Recovery kit HTML explains itself.** Each kit now carries a 5-step recovery guide, the batch fingerprint check, a whole-kit checksum (first 16 hex chars of the SHA-256 over all share codes) printed on every card, and passphrase-aware instructions.
- **Family-link passcode throttle is persisted, not in memory (R3).** Failed-passcode counters moved from the process-local `PasscodeGuard` map (cleared by a restart) to `app_settings` under `handoff.passcode.guard.<linkId>` (`{failures, windowStart, blockedUntil}`). `handoff::attempt_passcode` checks the block, verifies the passcode and records the outcome inside one SQLite write transaction (5 failures in a 15-minute window → 15-minute block; the block still refuses the correct passcode with `RATE_LIMITED` + `retryAfterSeconds`/`Retry-After`; a success clears the counter; setting or clearing the passcode wipes every counter). `Application.passcode_guard` and its 5 constructor sites are removed; no schema change (still v22 / 34 tables).
- **Web size budgets raised for the new panels** (following the per-feature convention): entry 158→164 KB (measured 161.32), JS gzip 242→247 KB (measured 244.33), total gzip 294→299 KB (measured 296.29); CSS gzip unchanged (51.96/52).
- **Audit and backup UI reuse existing styles (R4).** The audit verify / re-anchor controls and the checkpoint drill pill and detail line reuse `.audit-toolbar`, `.audit-total`, `.link-button`, `.empty-note`, `StatusPill` and `.backup-meta` with inline flex/color only, so CSS gzip stays 51.99/52 KB. Only the entry budget was raised: entry 164→166 KB (measured 165.23); JS gzip 246.76/247, total gzip 298.75/299.
- **Re-anchor audit trail is compact.** `audit.reanchor` records `previous=#<id> hash=<first 12 hex>…` as its subject so the audit table keeps its column widths; the stored anchor always carries the full 64-hex hash.
- **Web size budgets raised for the R5 local-model hints**: JS gzip 247→248 KB (measured 247.03), total gzip 299→300 KB (measured 299.03); entry 166 KB (measured 165.23) and CSS gzip 52 KB (measured 51.99) unchanged.

- **Web size budgets raised for R6**: CSS gzip 52→53 KB (measured 52.02), total gzip 300→301 KB (measured 299.78); JS gzip stays 248 KB (measured 247.76) and entry 166 KB.
- **First-run overview welcome card no longer collapses its copy at desktop widths.** The five actions in the old third `auto` grid column squeezed the middle `minmax(0,1fr)` text column to zero on 1440 px; the welcome panel is now two columns (art + copy) with the actions wrapping below the copy (`≤1180px` stays single column).
- **Verification facts refreshed after the R1–R7 benchmark batches (R7 closure).** README Verification now records the actual current gates — 299 Rust + 174 Web tests (33 files), contract checks 79 commands / 23 tools / 102 schemas / 21 errors with 56/79 mock fixtures (56/56 conforming) and the Cargo/web version lock (0.0.63), web budget JS 247.76/248 KB, CSS 52.02/53 KB, total 299.78/301 KB, and the 15-route browser gate. The R5/R6 end-to-end scripts moved from `/tmp` into `tools/visual/benchmark_r5_mcp_models.py` and `tools/visual/benchmark_r6_frontend_a11y.py` (repo-relative paths, `DG_BENCH_SHOTS` overrides the screenshot directory) and joined the `verify.sh` `py_compile` list. Closure report: `docs/benchmark/R7-regression-closure.md`.
- **R8 web budgets and library choices.** `web/package.json` now depends on `@vueuse/core`, `focus-trap`, `escape-html` and `js-base64` (dev: `@types/escape-html`); `tools/bench/budgets.json` records entry 166→188, JS gzip 248→260, total gzip 301→312. R6's note “no VueUse dependency” is superseded by the R8 instruction to prefer libraries over hand-written code (thin wrappers and the same public composable API are kept); Pinia / naive-ui / reka-ui / shadcn-vue remain unadopted. `tools/contract-check.mjs` now needs root `npm ci` (`ajv`, `ajv-formats`), which `tools/verify.sh` and the CI contracts job install automatically.

### Verified

- R10: `./tools/verify.sh` exits 0 — contracts 79 commands / 23 tools / 102 schemas / 21 errors (56/79 fixtures, 56/56 conform); `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` **307 passed / 0 failed**; `vue-tsc --noEmit` clean; `vitest run` **33 files / 174 tests** passed (one new first-run OverviewView test); build + `web-budget` OK (entry 188.95/190 KB, JS gzip 256.78/260 KB, CSS gzip 52.59/53 KB, total gzip 309.38/312 KB); browser gate 15 routes / 0 failures (`webgl/fallbacks/api/localModel/mobileAgent` all true); `tools/visual/quick_start.py` `pass: true`; headless Chromium (1440×1000 and 390×844) verified the empty first-run panel, `/assets?new=1` auto-open editor, sample overview without `Agent`/`DMS`, `/settings` landing on Security & data, `安全签到与释放` copy, and mobile Assets list before the chart with no overflow or console errors. Details in `docs/benchmark/R10-ux-review.md`.
- R9: `cargo audit` 0 vulnerabilities (1 warning: `chrono 0.4.46` unmaintained, no fixed release); `npm audit` in `web/` 0 vulnerabilities; `ruff check tools/ --select F,E9,B023` clean; `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` **307 passed / 0 failed**; `vue-tsc --noEmit` clean; `vitest run` **33 files / 173 tests** passed; `npm run build` + `web-budget` OK (entry 185.76/188 KB, JS gzip 255.62/260 KB, CSS gzip 52.01/53 KB, total gzip 307.63/312 KB after merging PR #82/#85); browser gate 15 routes / 0 failures; full `./tools/verify.sh` exits 0. Details in `docs/benchmark/R9-deep-audit.md`.
- R8: `cargo audit` 0 vulnerabilities (1 warning: `chrono 0.4.45` unmaintained, no fixed release); `npm audit` in `web/` 0 vulnerabilities; `ruff check tools/ --select F,E9,B023` clean; `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` 300 passed / 0 failed (23 test binaries); `vue-tsc --noEmit` clean; `vitest run` 33 files / 172 tests passed; `npm run build` + `web-budget` OK (entry 186.04/188 KB, JS gzip 257.44/260 KB, CSS gzip 52.01/53 KB, total gzip 309.46/312 KB); browser gate 15 routes / 0 failures (`webgl`, `fallbacks`, `api`, `localModel`, `mobileAgent` all true) after switching Chromium's GL flags from `--use-gl=angle --use-angle=swiftshader` to `--use-gl=swiftshader --enable-unsafe-swiftshader` (Chromium 146 stalled after 6 of 16 textures under the old flags); full `./tools/verify.sh` exits 0 (`verify: OK`). Headless Chromium spot-checks: command palette opened by click focuses its search input, Shift+Tab wraps inside the palette, Escape closes it and returns focus to the `search-trigger` button; desktop/mobile overview screenshots show the WebGL scene `ready`. `docs/benchmark/R8-full-audit.md`.
- `node tools/generate.mjs --check` and `node tools/arch-check.mjs` pass (R4: 79 commands / 23 tools / 102 schemas / 21 errors; README counters updated).
- R5: `cargo test -p digilegacy-mcp` 10 pass (all new); `cargo test -p digilegacy-integrations` 12 pass (+1 `llm_models_url`); `cargo test -p digilegacy-server` 41 pass (+5 local-model probe mocks: Ollama native, llama.cpp loading, auth-required, health fallback, no redirect); `cargo clippy -p digilegacy-mcp -p digilegacy-server -p digilegacy-integrations --all-targets -- -D warnings` clean; `generate --check` / `arch-check` still 79 commands / 23 tools / 102 schemas / 21 errors; `vue-tsc` clean; `web-budget` OK (entry 165.23/166, JS gzip 247.03/248, CSS 51.99/52, total 299.03/300).
- R5 `/tmp/dg_r5_check.py`: 40/40 PASS — stdio MCP (23 checks: negotiation and fallback, silent notifications, `-32700/-32600/-32601/-32602/-32022`, 10+10 pagination, `outputSchema` + `openWorldHint:false`, `structuredContent`, unknown tool, inline `_meta` + `resultType/ttlMs/cacheScope`, `server/discover`), discovery API against three mock loopback servers (4) + security init (1), and headless Chromium at 1440×960 and 390×844 (12: Ollama card shows `v0.5.7` and both models, llama.cpp card shows the loading hint, LM Studio card shows the API-key hint, no overflow, no console errors).
- `cargo test -p digilegacy-store`: 21 pass (R4: +2 anchor round-trip and audit head lookup); `cargo test -p digilegacy-security`: 55 unit tests + 4 fuzz smoke targets pass; `cargo test -p digilegacy-domains`: 72 pass (R3: +2, R2: 4 new); `cargo test -p digilegacy-application`: 69 pass (R4: +2 audit anchor lifecycle and checkpoint drill; R3: +1 deliver test, 1 in-memory guard test replaced by a restart test; R2: +2, R1: 3 new shares tests); `cargo test -p digilegacy-server`: 36 pass (R4: +1 audit verify/reanchor route test).
- `cargo fmt --all -- --check` and `cargo clippy -p digilegacy-store -p digilegacy-domains -p digilegacy-application -p digilegacy-server -p digilegacy-cli --all-targets -- -D warnings` pass (R1 also ran `-p digilegacy-security -p digilegacy-cli`).
- Web: `vue-tsc --noEmit` clean; R2 `vitest run` 31 files / 167 tests pass; R4: `vitest run src/features/routesA11y.test.ts src/platform/demoMock.test.ts src/features/deliverables/HandoffSection.test.ts` 3 files / 26 tests pass (full vitest not re-run in R3/R4); `npm run build` + `tools/bench/web-budget.mjs` pass (R4 raised only the entry budget 164→166: measured entry 165.23/166, JS gzip 246.76/247, CSS gzip 51.99/52, total 298.75/299).
- Headless Chromium + HTTP end-to-end (R4, `/tmp/dg_r4_ui_check.py`): 21/21 PASS — first `POST /api/v1/audit/verify` reports `anchorStatus:"created"` and writes `audit-anchor.json` beside the database, the second run reports `ok`; the Settings audit card shows “审计链完整：已校验 3 条，链头 #3 · 已锚定 #3”; pointing the anchor at a missing entry makes the API and UI report `rollback` without touching the anchor file; clicking “以当前链头重新锚定” records `audit.reanchor` at the top of the list, rewrites the anchor to the new head and the next verify is `ok`; a checkpoint created after that passes “恢复演练” in the BackupPanel (`演练通过`, integrity ok, schema v22, 34 tables, audit chain checked) matching `POST /api/v1/checkpoints/{id}/drill`; 390 px rollback and drill views have no horizontal overflow and no console errors.
- Headless Chromium + HTTP end-to-end (R3, `/tmp/dg_r3_ui_check.py`): 24/24 PASS — 4×401 then 429 with `Retry-After` ≤ 900; after a server restart (vault re-unlocked) the *correct* passcode is still 429; the owner UI downloads the offline pack and shows its whole-file SHA-256 equal to the saved file's sha256; the downloaded file's `id="dgl-checksum"` value equals sha256 of the file with that value zeroed, a one-character edit breaks it, and the file opens via `file://` with no console errors; the locked family page shows the retry message without heir names; 390 px layout has no overflow.
- Headless Chromium (R2): 20/20 checks pass — holder email form/validation/display, reminder note on the trigger card, one `trigger.remind` queued for holder@example.com with a `/checkin/<token>` link (second evaluate is a no-op), GET confirm page leaves `lastCheckIn` unchanged, POST check-in advances it, records the `checkin` event and makes the old link 410; 390 px form has no horizontal overflow.
- Full `./tools/verify.sh` (workspace-wide cargo test/clippy, browser gate) was not run in this batch.

- R6: `node tools/contract-check.mjs` OK (102 schemas, 26 `$ref`, 56/79 fixtures covered, 56/56 conform; negative cases caught missing required / out-of-range / extra property); `node tools/arch-check.mjs` OK (79 commands / 23 tools / 102 schemas / 21 errors, fixture note, `version lock: Cargo.toml == web/package.json (0.0.63)`); `generate.mjs --check` OK; `vue-tsc --noEmit` clean; `vitest run src/app/routeA11y.test.ts src/shared/useReducedMotion.test.ts` 7/7 pass; existing `src/app/a11y.test.ts` + `src/app/router.test.ts` 11/11 pass; `npm run build` + `web-budget` OK (JS 247.76/248, CSS 52.02/53, total 299.78/301).
- R6 `/tmp/dg_r6_check.py`: 40/40 PASS — contract/OpenAPI checks (12: bearerAuth, 38 write ops secured, 401 declared only on write ops, envelope required/const fields, ErrorEnvelope 20-code enum, 4xx/5xx refs, entry links, 13 tags, contract-check, arch-check) plus live HTTP checks (3: read 200 envelope has all six keys, write route without/wrong token → 401 `AUTH_REQUIRED` envelope with `data:null`), `security/init` (1), and headless Chromium at 1440×960 and 390×844 (12 each: title set on load, first navigation keeps focus, ambient starts live, runtime `reduced_motion="reduce"` → `data-ambient="static"` + `.is-static` + HandoffScene `data-webgl="fallback"`, back to `no-preference` resumes ambient, activating the Assets nav moves focus to `#main` and sets the title, locale switch refreshes the title, no horizontal overflow, no console errors).
- R7: full `./tools/verify.sh` exits 0 (`verify: OK`) — the first complete run since R1: contracts (`generate --check` 79 commands / 23 tools / 102 schemas / 21 errors; `arch-check` OK with 102 schemas, 26 `$ref`, mock fixtures 56/79 covered and 56/56 conforming, `version lock: Cargo.toml == web/package.json (0.0.63)`), ops `py_compile` for 24 scripts, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` 299 passed / 0 failed across 23 test binaries, `vue-tsc --noEmit`, `npm test` 33 files / 174 tests passed, `npm run build`, `web-budget` OK (JS 247.76/248, CSS 52.02/53, total 299.78/301), browser gate 15 routes with 0 failures (`webgl`, `fallbacks`, `api`, `localModel`, `mobileAgent` all true). The two relocated scripts re-run from the repo at 40/40 PASS each (`R5 E2E: 40/40 PASS`, `R6 E2E: 40/40 PASS`).
## [0.0.63] - 2026-12-28

### Fixed

- **Disabled “Scan local services” button contrast fixed.** The disabled pill relied on the global `button:disabled { opacity: .45 }`, which intermittently failed axe color-contrast while the local-model scan was in flight under Wine. It now keeps `opacity: 1` with explicit border/surface/text colors; the Wine 12 live smoke passed 24/24 routes with 0 axe violations on two consecutive runs.
- **Agent “New run” no longer blows out a phone screen.** The form was a CSS grid with an implicit `auto` column; on Android WebView the steps textarea's intrinsic width (the JSON sample line) stretched the grid, the card and the whole page past the viewport, clipping the task input, textarea and buttons. `.run-form` and its labels now use `minmax(0, 1fr)` tracks with `width/max-width: 100%`, the textarea wraps with `overflow-x: hidden` and `overflow-wrap: anywhere`, and the page clips stray horizontal overflow. Measured: input/textarea are 308 px wide at 390 px and 238 px at 320 px inside the card, `scrollWidth == innerWidth` at 320/390/1440, zero page errors.

### Changed

- **New run is usable without hand-writing raw JSON first.** Four quick templates (Check handoff overview / Review asset list / Read handoff plan / Read recent audit) fill the task name and a valid read-only step list in one tap; a live line shows “Will run N step(s): tool → tool”; a Format JSON button pretty-prints minified steps and reports syntax errors inline. All templates use registered tool names (`overview.get`, `assets.list`, `plan.get`, `audit.list`); the previous default/error example used the command alias `app.overview`. On phones the template chips become a 2×2 grid and the primary/AI/工具 actions stack as full-width 44 px buttons. Verified with a real read-only run (submitted `overview.get`, landed on `/automation/runs/1`; run detail has no horizontal overflow) and two new unit tests.

### Verified

- `./tools/verify.sh` exits 0: **263 Rust + 163 Web tests (31 files)**, strict fmt/clippy, contract checks 74/23/97/21, browser gate PASS (15 routes, WebGL and fallback, backup import, passcode throttle, keyless local-model E2E, mobile Agent entry), budget PASS (entry 156.12/158, JS gzip 240.48/242, CSS gzip 51.26/52, total gzip 291.74/294 KB).
- `tools/visual/responsive_063.py`: **121/121 PASS** across 16 routes at 320/360/414/768/1024/1440 light plus dark spot checks.
- Chromium: `/automation/runs/new` at 320/390/1440 px and en-US 390 px has no horizontal overflow; quick template, minified JSON format, invalid-JSON error, escaped submit block and real read-only run submission all pass. Screenshots in `docs/assets/screenshots/0.0.63/` (`desktop-run-new.png`, `mobile-run-new.png`, `mobile-320-run-new.png`, `mobile-en-run-new.png`).

### Boundary

This release only touches the web console's run-start view, its translations, tests and build budgets; commands, schemas, API routes and storage stay at 74/23/97/21, schema v22 / 34 tables.

## [0.0.62] - 2026-12-28

### Changed

- **Bulk add is paged and keeps the import action in reach.** `/assets/discover` now shows 12 suggestions per page on desktop and 8 on phones with a “Show remaining N suggestions” button; items available to add are sorted before items already in the library, so the first page is not blocked by locked cards. Selecting any item opens a sticky selection bar under the top bar (selected count, Clear, Import N items, inline error) while the full chip tray stays at the bottom; the permanently disabled “Import 0 items” footer is gone. Search/category changes reset paging, and the empty state resets both search and category. Initial mobile page height drops from 2,876 px to 1,315 px.
- **Settings → Connections puts the task first.** The saved-connection list with its “Connections” heading, Add connection and Refresh actions now sits at the top of the card; the local-model compatibility panel and the connection hand-off guide follow below instead of pushing the connection list past 2,000 px of introductory content.

### Documentation

- **README rewritten around the brand and product.** `README.md` and `README.zh-CN.md` were reduced from a 260-line changelog dump to a 122-line landing page: generated README banners in `docs/assets/brand/`, version/license/stack badges, six fresh 0.0.62 screenshots, six core capabilities, the current 0.0.62 install commands, security boundaries, a compact verification summary and repository layout. Version history now lives in `CHANGELOG.md`.

### Verified

- `./tools/verify.sh` exits 0: **263 Rust + 161 Web tests (30 files)**, strict fmt/clippy, contracts 74/23/97/21, browser gate PASS (15 routes, WebGL, fallbacks, backup import, passcode throttle, keyless local-model E2E, mobile Agent entry), budget PASS (entry 155.47/156, JS gzip 239.77/240, CSS gzip 50.78/51, total 290.55/291 KB).
- `tools/visual/responsive_062.py`: **121/121 PASS** across 16 routes at 320/360/414/768/1024/1440 light plus dark spot checks.
- Chromium interaction checks: desktop 12 and mobile 8 cards initially, “show remaining” reveals the next page (desktop 12→24, mobile 8→16), available cards sort first, selecting shows the sticky bar at 78 px desktop / 74 px phone while scrolling, simulated bulk failure renders inline in the bar, Clear removes the bar, empty search resets both search and category, zero page errors. Connections page: “Connections / Add connection / Refresh” are at the top of the card on desktop and phone, no horizontal overflow at 320–1440 px.

### Boundary

This release changes frontend ordering, paging and selection controls only: commands, schemas, API routes and storage stay at 74 commands / 23 tools / 97 schemas / 21 errors, schema v22 / 34 tables. Real Windows native, Android device, real family pilot and public demo deployment remain unverified.

## [0.0.61] - 2026-12-28

### Changed

- **Clearer top-level navigation.** The desktop top bar and mobile dock now include an **Emergency** entry (2-minute checkup / first-day path / official procedures), the Handoff tab is named **Plan**, and the drawer keeps the exact same five destinations. The desktop-to-drawer breakpoint moved from 1100 to 1180 px so the six English tabs never collide with the toolbar.
- **Deliverables is now a four-step workspace instead of one long page.** Tabs: Deliverable packs / Trusted release / Claim case / Family handoff, deep-linkable via `?tab=release|claim|handoff`; `#handoff` and `#drill` links from other pages select the right tab. Every tab shows its live status (`2/5 已生成`, release state, `done/total 已办结`, released/armed), the desktop step bar sticks under the top bar, and only the active panel mounts. The claim case shows 3 tasks at a time with clickable status counters to filter and a “show remaining” control. Deliverables height drops from 4,885 px to 1,692 px on desktop and from 8,145 px to 2,451 px on a 390 px phone.
- **Unified emergency sub-navigation.** Quick check, first-day path and official procedure paths share an `EmergencyTabs` strip so the three sibling pages are always one click apart; duplicated per-page header cross-links were removed. The first-day page adds a sticky in-page jump bar (call first / assets / today's 5 steps / official paths), compact three-column scenario chips on phones, 2 priority assets with “show remaining”, one full procedure plus a collapsed list of the rest, and hides the decorative summary art on narrow screens (mobile 5,348 → 3,571 px).
- **Procedures paginate instead of listing all 14 cards at once.** Six cards per page with “show remaining N paths”; mobile starts with all cards collapsed; printing expands all cards first so the printed sheet is complete (mobile 5,793 → 2,748 px).
- **Policies mobile becomes a real list → detail flow.** Tapping a policy on ≤980 px replaces the list with the detail page plus a “back to policy list” button instead of stacking detail below 20 rows; the list loads 8 rows on phones and hides the overview block there. Fixed the inheritance-form cell showing a duplicated check mark. Policies mobile height drops from 4,161 px to 1,499 px.
- **Overview decluttering.** Checkup findings show the top two with an expand/collapse control; the tiny emergency text links became four clear 42–44 px tool buttons (2-min checkup / first-day path / official paths / policy library); on phones the order is title → score → small 3D scene → next actions → quick access → 2×2 stage tiles → checkup → 2×2 summary cards, with full-looking bar labels.

### Verified

- `./tools/verify.sh` exits 0: **263 Rust + 161 Web tests (30 files)**, strict fmt/clippy, contracts 74/23/97/21, browser gate PASS (15 routes, WebGL, fallbacks, backup import, passcode throttle, keyless local-model E2E, mobile Agent entry), budget PASS (entry 155.14/156, JS gzip 239.41/240, CSS gzip 50.57/51, total 289.97/291 KB).
- `tools/visual/responsive_061.py`: **121/121 PASS** across 16 routes × 320/360/414/768/1024/1440 light plus dark spot checks.
- Chromium interaction checks: all four deliverable tabs update the URL and mount only their own panel; `#handoff` selects the handoff tab; claim filters show only the chosen status and “show remaining” reveals all 6; overview findings expand 2 → 3 and tool links reach the emergency pages; emergency tabs switch between the three pages; first-day assets expand 2 → 5; procedures go 6 → 12 → 14 and the show-more control disappears; policies at 390 px open the detail view without the list (back returns to the list, scroll 0); zero page errors.

### Boundary

This release changes navigation and presentation only: commands, schemas, API routes and storage stay at 74 commands / 23 tools / 97 schemas / 21 errors, schema v22 with 34 tables. Real Windows native, Android device, real family pilot and public demo deployment remain unverified.

## [0.0.60] - 2026-12-28

### Added

- **Trusted release gate (verifier confirmation + cooling window).** When a holder misses check-ins and the waiting periods end, the family handoff link no longer opens immediately. Deliverables → Trusted release lets the holder enable the gate, pick 1-or-2-person quorum, choose a 0/24/48/72/168-hour cooling window and register up to three verifiers (name, relationship, email or phone). Reaching the end of the plan enters `awaiting` and writes one notification per verifier with a capability link `/verify/<token>`; enough confirmations move the round to `cooldown` and only then release (stage 4, final notification, family link, `released`). A verifier decline pauses the round; any owner check-in or trigger reconfiguration resets confirmations and revokes links. New commands `deliver.release.get` / `deliver.release.configure`; `demo.trigger` now honours the gate so the demo shows the waiting state instead of bypassing it.
- **Family claim case center.** Every asset gets a claim task (`todo / preparing / in_progress / done / blocked`) with assignee, note, updater and timestamp plus a 60-entry activity log. Deliverables → Claim case center shows five-status counters, per-asset cards, and saves via `deliver.claim.update` with audit event `claim.task.update`.
- **One claim pack per asset.** Each task carries a claim pack generated from the asset plus its matched policy: required documents, ordered process steps, official policy/help URL, official form URL, risk warnings, estimated time, difficulty, credential location, beneficiary, and an honest policy-verification badge (matched policies that are not manually verified are marked). The zero-script family page (`/family/<token>` after the passcode gate) shows packs in collapsible sections and accepts progress/assignee/note updates through a per-link action secret (`deliver.claim.get` for the console); neither page needs JavaScript.
- **Contracts.** +4 commands (74 commands / 23 tools / 97 schemas / 21 error codes) and 4 new schemas; schema stays v22 with 34 tables — release, claim and action-secret state live in `app_settings` JSON.

### Changed

- Version bumped to 0.0.60 across Cargo workspace, web packages, Android manifest (versionCode 60), OpenAPI, gate passcode and a new `tools/visual/responsive_060.py`. Size budgets adjusted to entry 155 / JS gzip 236 / CSS 49 / total gzip 285 KB.
- The Overview sample-family trigger now shows a waiting notice linking to Deliverables → Trusted release when the gate is enabled, and no longer forces `triggered: true` before the family link exists.

### Verified

- `./tools/verify.sh` exits 0: **263 Rust + 161 Web tests (30 files)**, strict fmt/clippy, contracts 74/23/97/21, browser gate PASS (15 routes, WebGL, fallbacks, backup import, passcode throttle, keyless local-model E2E, mobile Agent entry), web budget PASS (entry 154.18/155, JS gzip 235.39/236, CSS gzip 48.44/49, total 283.83/285 KB).
- `tools/visual/responsive_060.py`: **121/121 PASS** (16 routes × 320/360/414/768/1024/1440 light + dark spot-checks).
- Chromium end-to-end on a live 0.0.60 server: save trusted release (1 verifier, quorum 1, cooling 0) → demo trigger returns `triggered: false` and state `awaiting` → open verifier link on a 390 px viewport, confirm → state `released` and final notification carries `/family/<token>` → open family page on 390 px, see 6 claim packs and 6 progress forms → submit `done` + note → page re-renders “认领案件中心（1/6 已办结）” with the note and owner console reflects the update; zero page errors. Deliverables panels checked at 390/320 zh-CN and 390 en-US with zero horizontal overflow.
- Packages and Windows/Android evidence: see `docs/operations/releases/0.0.60.md`.

### Boundary

- Verifier confirmation is capability-link based (whoever possesses the link can confirm/decline); it is not identity-verified by ID, video, or notarization, and does not replace a legal will or platform inheritance review.
- The family page is still one shared link for all heirs; per-heir scoped links (each heir sees only assigned assets) are not implemented yet.
- Claim packs come from the built-in policy library; unmatched assets show an explicit "confirm through the platform's official channel" notice, and unverified policy entries stay badged as not manually verified.
- Release/claim JSON state adds no new tables; schema remains v22 (34 tables).

## [0.0.59] - 2026-12-28

### Fixed

- **Command palette keyboard and readability.** Rows now have a 42 px minimum height and 14 px labels; ArrowDown/ArrowUp move through results, ArrowUp from the first row returns to the search box, typing while a row is focused jumps back to the search input and continues the query, and the ESC hint's accessible name includes `· ESC` (fixes axe `label-content-name-mismatch`). `CommandPalette.test.ts` now has 4 tests covering the keyboard flow.
- **Phone drawer focus and scroll lock.** Opening the mobile drawer saves `document.body.style.overflow`, sets it to `hidden`, and restores it on close/unmount. Moving focus to `.rail-close` now retries across the CSS visibility transition instead of relying on one 40 ms attempt; three consecutive opens in Chromium all ended with focus on the close button and body scroll locked.
- **Settings → Security & data.** Last backup time and audit timestamps are formatted in the current locale instead of showing raw ISO strings (raw value kept in `title`). The audit filter now lists all 31 event kinds plus "全部" and supports "加载更多" paging with a fix for totals that are an exact multiple of 20. The native browser `Choose File / No file chosen` input is replaced by a localized "选择 JSON 备份文件" button that opens the same hidden file input.
- **Settings → Connections and local models.** Invalid endpoints are caught client-side and shown above the action buttons with `role="alert"` before any request; the server's `validate_external_url` wording is now "地址需以 http:// 或 https:// 开头". Built-in GGUF downloads now require a second confirmation showing the model size (e.g. 656 MB) with a Cancel option, preventing accidental large downloads.
- **Planning readiness.** A missing heir email no longer leaves the page at "100% / 可以安心交给家人"; the header now reads `2 / 3 项已就绪 · 还差 1 步` with a warning step. The `executor` role is translated, and "暂停 7 天" is disabled when triggering is not enabled.
- **Assets.** The create form hint no longer claims a platform write token is always required and scrolls into view when opened; discovery shows a "去创建 →" shortcut in the panel header after selection; platform jump touch targets grew from 22 to 28 px; missing-asset errors are localized on English pages.
- **First day, checkup, policies, procedures and deliverables.** The QuickCheck blocked branch now really downloads the 2-minute emergency action card; English PageHeaders and honest "content currently in Chinese" notes were added to QuickCheck and Procedures; the policy library scrolls the detail into view on narrow screens with a "back to list" button and guards async selection with a sequence token; FirstDay labels, contact copying and empty-workspace CTAs are localized; an empty workspace's Deliverables page now explains that generation would only produce empty templates, disables the five generate buttons and labels cards "先添加资产".
- **English honesty and localization.** Overview checkup summary, RunStart invalid-JSON errors (`role="alert"`), VaultSetup recovery-file text/aria, BackupPanel file button and audit dates are localized; places that remain Chinese-only (checkup findings, built-in MCP/Skill catalog, policy/procedure content) now say so explicitly instead of pretending otherwise.
- **Backend timestamps and URL wording.** Handoff pack generation/trigger timestamps are converted to Beijing time (`YYYY-MM-DD HH:MM`, UTC+8) and labelled "（北京时间）"; connection URL validation text updated.

### Changed

- Version bumped to 0.0.59 across Cargo workspace, web packages, Android manifest (versionCode 59), OpenAPI contract, gate passcode and a new `tools/visual/responsive_059.py`. Size budgets adjusted to entry 154 / JS gzip 230 / CSS 48 / total gzip 279 KB (measured 153.11 / 228.37 / 47.06 / 275.43 KB).

### Verified

- `./tools/verify.sh` exits 0: **255 Rust + 161 Web tests (30 files)**, strict fmt/clippy, contracts 70 commands / 23 tools / 93 schemas / 21 error codes, browser gate PASS (15 routes, WebGL, fallbacks, backup import, passcode throttle, keyless local-model E2E, mobile Agent entry).
- `tools/visual/responsive_059.py`: **121/121 PASS** (16 routes × 320/360/390/414/768/1024/1440 + dark spot checks).
- Fix verification in Chromium: palette arrow keys/type-through, mobile drawer focus/scroll lock (3 opens), connection invalid-URL alert, audit options 32/handoff.access/20→22 rows load-more, formatted backup/audit timestamps, hidden native file input and file chooser, planning 2/3 readiness, discover "去创建", policies detail scroll/back button, QuickCheck blocked download (`digilegacy-first-day-林建国-20261228.html`), empty-workspace Deliverables gate (5 disabled buttons, "先添加资产"), local-model 656 MB confirmation/cancel, English notes on QuickCheck/Procedures/Overview/Harness, English missing-asset error, and debug-server handoff page Beijing time on 320/390 px with zero horizontal overflow.
- Packages: Linux (21,089,409 B, sha256 `38622d25…a669d`), Windows (26,188,207 B, sha256 `32fd34e9…b50a`), Android (8,725,583 B, sha256 `cf08efd2…f368`, versionCode 59, v2/v3 signed, embedded server sha `45663255…a9d09`, embedded web index sha `e173f19f…cc197`) and demo site (1,459,755 B, sha256 `f94f0ab3…3a0f1`) rebuilt. Linux clean-host drill 14/14 PASS; Windows exe in Wine 12: health 0.0.59 / 70 contracts / schema 22 / 34 tables, live Chromium smoke 24/24 routes PASS with 0 axe violations (caught and fixed a missing `aria-label` on the hidden backup file input), CLI/MCP report 0.0.59. Evidence: `docs/operations/measurements/release-0.0.59-2026-12-28.json`.

### Boundary

- Checkup questions/report/action card, policy and procedure reference content, built-in MCP/Skill catalog names/descriptions and some backend API errors remain Chinese; English UI shows explicit notices rather than a full translation.
- Local model download confirmation only prevents accidental downloads; real Ollama model quality/latency still needs a real small computer with a pulled model. Real family pilots, public demo hosting, native Windows double-click/SmartScreen/signing, Android device testing and professional legal/policy review remain outstanding.

## [0.0.58] - 2026-12-28

### Added

- **Mobile Agent entry in the command palette.** The topbar Agent button stays hidden below 560 px to keep the phone header readable, so the command palette (magnifier button) now starts with a translate-ready action "打开 Agent 助手 / Open Agent assistant": it closes the palette, opens the existing Agent drawer and is covered by both a unit test (`CommandPalette.test.ts`, 3 tests) and the browser gate's new `mobileAgent` phone check (390 px: topbar Agent hidden → palette action visible → drawer opens → palette closed, zero page errors).
- **One-command Android build (`tools/package/build_android.sh --build`).** The script resolves NDK 27, creates persistent `build/android-tools-bin/aarch64-linux-android-ranlib` and `-ar` wrappers pointing at NDK `llvm-ranlib` / `llvm-ar`, builds `web/dist`, cross-compiles `digilegacy-server` for `aarch64-linux-android` with the matching CC/AR/linker environment, then packages the signed APK. Default versionCode is now 58. Without `--build` it keeps packaging an already-built server and `web/dist`.
- **Real Ollama acceptance script (`tools/visual/ollama_smoke.py`).** For the small computer that actually hosts Ollama: probes `--ollama-url/v1/models`, checks DigiLegacy's `/api/v1/local-models/discover`, saves/updates a keyless `local-ollama` LLM connection, runs the connection test, verifies Harness reports the saved planner model and performs one real `POST /api/v1/agent/plan` with measured latency and steps; writes optional JSON evidence. This complements the fake-server gate with a repeatable real-model command.
- **0.0.58 static demo site and release kit.** `packages/digilegacy-demo-site.zip` rebuilt from the 0.0.58 mock UI (107 files, 1.4 MB, history-mode `404.html` fallback, UI-only demo data); annotated tag `v0.0.58`, release notes with package hashes, one-page PDF, PPT outline and demo recording script in the competition folder.

### Changed

- Budgets after the palette action and i18n key: entry 150.0/152 KB (verified by budget), JS gzip 224.33/226 KB, CSS 46.60/47 KB, total 270.94/273 KB. Contracts remain 70 commands / 23 tools / 93 schemas / 21 error codes; schema v22 / 34 tables unchanged. OpenAPI version regenerated for 0.0.58.

### Verified

- `./tools/verify.sh` exits 0: **255 Rust + 160 Web tests (30 files)**, strict fmt/clippy, budgets OK, browser gate PASS: 15 route checks, WebGL, fallbacks, backup import, passcode throttle, keyless local-model E2E and the new 390 px mobile Agent palette check.
- `tools/visual/responsive_058.py`: **121/121 checks PASS** (16 routes × 320/360/390/414/768/1024/1440 + dark spot checks); Android build script dry-run/packaging verified; 0.0.58 packages rebuilt and verified: Windows exe in Wine 12 passed 24/24 live-browser routes with 0 axe violations and Linux clean install drill passed 14/14 (see `docs/operations/measurements/release-0.0.58-2026-12-28.json` and `DESKTOP-ANDROID.md`).
- Competition kit: `DigiLegacy-一页纸-0.0.58.pdf` (1 page), `DigiLegacy-路演PPT骨架-0.0.58.md`, `DigiLegacy-录屏逐镜脚本-0.0.58.md`, plus a real headless-Chromium screen recording of the 0.0.58 demo flow (captioned, with real local-model panel state).

### Boundary

- The mobile Agent entry opens the existing read-first Agent drawer and does not add new write powers; writes still require human approval.
- `ollama_smoke.py` still needs a machine with a real Ollama model pulled and a running unlocked DigiLegacy instance; it was syntax-checked and its HTTP flow mirrors the gate's fake-server E2E, but a real 1.5B–3B model quality/latency run must happen on the user's small computer.
- `build_android.sh --build` still requires NDK 27, SDK build-tools 35 / platform android-35, JDK, Node and Rust with the Android target installed; the self-signed APK remains device-untested. Windows native double-click/SmartScreen/signing, real family pilots, public demo hosting and legal review remain outstanding.

## [0.0.57] - 2026-12-27

### Added

- **Local model & API compatibility for small computers.** Settings → Connections now discovers loopback OpenAI-compatible local servers automatically (`GET /api/v1/local-models/discover`: Ollama `:11434`, LM Studio `:1234`, llama.cpp `:8080`, vLLM `:8000`; parallel probes, 1.2 s timeout, no proxy) and shows each server with its real model list. One click on "Use as planner model" saves or updates an encrypted `llm` connection (`local-<runtime>`), pulls `/v1/models` as a connection test and reloads the list — no weights to download and no Python dependency. `DIGILEGACY_LOCAL_MODEL_PORTS` overrides probe targets for isolated tests. Cloud OpenAI-compatible APIs use the same form with the user's own key; the built-in MiniCPM GGUF catalog stays optional.
- **Keyless local LLM support in the planner.** Saved LLM connections now need only an endpoint and model; the API key is optional. Requests omit `Authorization` when the key is empty. Loopback and private-network endpoints get the local-inference 180 s timeout and bypass system HTTP proxies. When several saved LLM profiles exist, the most recently updated enabled one wins, so "use as planner model" is deterministic. Harness overview now reports a keyless local connection as a saved connection with model, endpoint host and 180 s timeout. Built-in GGUF activation falls back from `python3` to `python`, surfaces runtime-log tail and dependency hints on early exit, and the Windows portable package now includes `tools/local_model_server.py`.
- **Connection form local presets.** The LLM form adds one-tap presets (Ollama `:11434`, LM Studio `:1234`, llama.cpp `:8080`, vLLM `:8000`) that fill the endpoint and immediately pull the model list, explains `DIGILEGACY_ALLOW_PRIVATE_NETWORK=1` for a LAN computer, and marks the credential field as optional for local models.

### Changed

- **Mobile layout fixes from a fresh screenshot audit (390 / 360 / 320 px).** First-day summary stats now stay 2×2 with readable labels (fixed a media-query cascade that squeezed four labels into vertical one-character columns); asset detail rows stack below 560 px so emails and identifiers no longer break one trailing character per line; the security audit table becomes stacked cards below 700 px instead of clipping event names and timestamps; batch asset discovery uses a compact two-column card grid and a horizontally scrollable category strip with "All" first (390 px page height 5240→2876 px); Harness overview uses two-column metric cards, pill action buttons and a clearer planner card; Overview drops the duplicate grade text, hides the hero meta row on mobile so the fixed dock does not clip it and compacts the demo bar; the 320 px top bar hides the wordmark so it never touches the search button; the LLM model picker stacks cleanly on phones.
- Budgets: entry 149.81/152 KB, SettingsView 25.68/47 KB, FirstDayView 45.37/47 KB, OverviewView 33.19/47 KB, renderer 26.62/47 KB; JS gzip 222→226 KB (224.26), CSS 47 KB (46.60), all gzip 268→273 KB (270.87). Contracts stay 70 commands / 23 tools / 93 schemas / 21 error codes; schema v22 / 34 tables unchanged. The local-model discovery endpoint is a plain HTTP route outside the command contract.

### Verified

- `./tools/verify.sh` exits 0: **255 Rust + 159 Web tests (30 files)**, strict clippy/fmt, budgets OK, browser gate PASS: 15 route checks, WebGL idle 5.692 / drag 8.105, reduced-motion + no-WebGL fallbacks, backup import + passcode throttle, and a new local-model E2E against an in-gate fake OpenAI server (UI discovers Ollama, one click saves + tests, Harness reports `gate-local-model` stored with 180 s timeout, `/api/v1/agent/plan` returns `overview.get`, and every `/v1/models` + `/v1/chat/completions` request carries no `Authorization` header).
- `tools/visual/responsive_057.py`: **121/121 checks PASS** across 16 routes × 7 widths (320/360/390/414/768/1024/1440) plus dark spot checks, with new layout assertions for first-day stat labels, asset-detail overflow, stacked audit cells, local-model panel overflow and two-column discovery cards; evidence `docs/operations/measurements/responsive-0.0.57-2026-12-27.json`, browser gate `browser-gate-0.0.57-2026-12-27.json`, screenshots `docs/assets/screenshots/0.0.57/` (11 mobile/desktop captures plus gate shots).
- Local-model browser + API E2E against a loopback OpenAI-compatible fake server (not a real LLM quality test): the UI saved `local-ollama`, connection test passed, the planner sourced the saved connection without an API key, and real `agent.runs.plan` returned a valid step. Hitting the service again updates the same connection instead of creating duplicate labels.

- Packages rebuilt (2026-12-27): Linux `packages/digilegacy-0.0.57-linux-x86_64.tar.gz` (21,066,953 bytes, SHA-256 `b5bcd468ecb17a16c09612d1415fd8758945c1c68408910e182021697364608b`, clean-host drill 14/14), Windows `packages/digilegacy-0.0.57-windows-x86_64.zip` (26,147,247 bytes, SHA-256 `262ac52721a2697151f0e2879b6cf428decbd6c4418c8fb5d592313aa93617a9`; Wine 12 live smoke 24/24 axe 0, passcode PASS, keyless local Ollama E2E PASS), Android `packages/digilegacy-0.0.57-android-arm64.apk` (8,721,487 bytes, SHA-256 `7e0ee2f0eda823df9f8d5838c05582d5a3569437de28c45e9ab0acf437abec89`, versionCode 57 / versionName 0.0.57, v2/v3 signatures verified, embedded arm64 server SHA-256 `4e25b88244be7bc78ac53ae18876cf31f0e954933d337bac354cbcdb2b432411` matches `target-android`, embedded `index.html` SHA-256 `604ea4d6b6336946e65b01b71461271d478424932680348f60f4c611f0a3bd86` matches `web/dist`; no device/emulator). Summary `docs/operations/measurements/release-0.0.57-2026-12-27.json`.

### Boundary

- Local-server discovery probes loopback only; a model server on another LAN computer needs `DIGILEGACY_ALLOW_PRIVATE_NETWORK=1` on the DigiLegacy server. Auto-discovery covers the four listed default ports; other ports use the LLM connection form directly.
- The built-in GGUF catalog still requires Python 3 with `fastapi`, `uvicorn`, `jinja2` and `llama-cpp-python` on the host; those wheels are not bundled. On small machines without Python, run Ollama / LM Studio / llama.cpp instead. Android's embedded server has no UI switch for the LAN env flag, so phone use relies on a cloud OpenAI-compatible API or a reachable server.
- E2E uses a fake loopback server to prove protocol, keyless auth, timeout, planner precedence and UI wiring — it does not benchmark model quality on a real small computer. Real-device FPS, native Windows double-click/SmartScreen/code signing and Android device acceptance remain untested.

## [0.0.56] - 2026-12-27

### Added

- **Family-link passcode throttle.** Each handoff link now tracks failed passcode attempts: five wrong attempts in a 15-minute window lock that link for 15 minutes. A locked link returns `RATE_LIMITED` / HTTP 429 with a `Retry-After` header and a zero-script HTML page that never leaks holder, heirs or assets; even the correct passcode is rejected while locked. Updating or clearing the passcode from the owner console resets the throttle; failure audits now include `locked=true|false`. The throttle is in-memory per server process (restart clears it) and does not replace strong family authentication.
- **One-click JSON backup import.** New `security.checkpoint.import` command (`POST /api/v1/checkpoints/import`, write permission, unlock required, 70 commands / 23 tools / 93 schemas / 21 error codes). It decodes `databaseBase64` (128 MB cap), rejects malformed manifest/Base64, size or SHA-256 mismatch, invalid HMAC tag, empty database and schema mismatch against the live schema, saves the verified package as a local checkpoint, schedules a restore for the next service start, and audits `backup.import`. Settings → Security & data adds an "Import JSON backup" file picker with confirmation card, invalid-package error and the existing restart-pending banner; Chinese and English copy, mock client and OpenAPI updated.
- **Browser quality gates and repeatable E2E tools.** `tools/visual/gate.py` starts an isolated server with a temporary vault, loads the sample family and checks 15 route/viewport combinations, overview WebGL `ready`/idle/drag frame diffs, 3D asset HTTP 200, reduced-motion and no-WebGL fallbacks, backup import + pending restore API, and the passcode throttle (401×4→429, `Retry-After`, no content leak). It now runs at the end of `tools/verify.sh`. `tools/visual/responsive_056.py` audits 16 routes × 320/360/414/768/1024/1440 widths plus dark spot checks (105 checks), including clipped interactive controls and topbar overlap; `tools/visual/smtp_trigger.py` verifies the real SMTP outbox path with a local capture server.

### Changed

- Budgets after the backup-import UI: entry 149.75/152 KB, SettingsView 23.88/47 KB, JS gzip total 220.83/222 KB, CSS 45.32/47 KB, all gzip 266.16/268 KB. Contracts: 70 commands / 23 tools / 93 schemas / 21 error codes; schema v22 / 34 tables unchanged.

### Verified

- `./tools/verify.sh` exits 0: **250 Rust + 159 Web tests (30 files)**, plus the new browser gate **PASS** (15 routes, WebGL idle diff 6.048 / drag diff 7.597, reduced-motion and no-WebGL fallbacks, checkpoint import + pending restore, passcode throttle).
- Multi-width audit: **105/105 checks PASS** across 16 routes × 6 widths (320–1440) plus dark spot checks: zero horizontal overflow, zero clipped interactive controls, zero topbar overlap, zero console/page errors; evidence `responsive-0.0.56-2026-12-27.json` and `docs/assets/screenshots/0.0.56/03-responsive-320-768.png`.
- Real SMTP + trigger E2E PASS: demo trigger enqueued 2 notifications; `notifications.send` delivered the executor email through the real SMTP client (captured message contains the `/family/<token>` URL from `DIGILEGACY_PUBLIC_URL`); the phone-only son row fails with a clear "not an email address" error instead of a fake send; opening the family link returned 200 with holder content; `trigger.checkin` reset the trigger stage to 0 and the same link returned 404. Evidence `smtp-trigger-0.0.56-2026-12-27.json`.
- Backup import browser flow: invalid JSON shows the validation error without a confirmation; valid exported backup shows the confirmation, imports with notice "已导入备份…", shows the restart-pending banner and persists `pendingRestore` across a service restart; the imported checkpoint restore applied on restart. Screenshots `01-import-backup-confirm.png`, `02-import-backup-scheduled.png`.
- Clean-host install drill PASS 14/14 steps (`install-0.0.56-2026-12-27.json`): a fresh temporary HOME/prefix/data unpacked the Linux release archive, installed, started, checked health/metrics, exported diagnostics, created and verified a checkpoint, uninstalled while preserving data, reinstalled and read the preserved database, then purged data.
- Final release-server checks: live smoke **24/24 PASS** with axe 0 (`live-browser-0.0.56-2026-12-27.json`), passcode flow PASS (`passcode-0.0.56-2026-12-27.json`), browser gate PASS (`browser-gate-0.0.56-2026-12-27.json`), multi-width audit 105/105 (`responsive-0.0.56-2026-12-27.json`); link check 18 official URLs: 17 reachable, 1 NHC page HTTP 412 (`procedure-links-0.0.56-2026-12-27.json`).
- Packages rebuilt: Linux tar.gz (`217417f251125d0d19a481030dcc00336d34c0c8961aa5fad34b91593f1de929`, 20,987,864 bytes), Windows portable zip (`3fb8298c92119637057ca3d5bd90878fee4a53359f5804b155409cdadba15274`, 26,073,722 bytes), Android APK versionCode 56 / versionName 0.0.56 (`f57fecf532e93722643d62eeaf57535aa203f7e29c0a05ea2c6a26a0e23fd9bb`, 8,688,719 bytes, v2/v3 signatures verified; embedded arm64 server SHA-256 `93e36165d47cec5b75d753d9b2464d052452f1b2ae286914207b1ffe8b26fd3f` matches the cross-compiled binary, embedded `index.html` matches `web/dist`). The Windows package ran in Wine: health 0.0.56 / 70 contracts / schema 22 / 34 tables; `security.init` succeeded; live smoke **24/24 PASS** with axe 0 (`windows056-wine-live-2026-12-27.json`), passcode flow PASS (`windows056-wine-passcode-2026-12-27.json`), checkpoint export→import returned scheduled with pending restore. Android remains build/sign/static verified only; native Windows double-click/SmartScreen/code signing and Android real-device install remain untested.
- Static mock demo site rebuilt for 0.0.56: `packages/digilegacy-demo-site.zip` (1.4 MB, 107 files, `404.html` SPA fallback, UI-only demo data); not deployed because no public hosting target/authorization was provided in this environment.
- Passcode throttle browser/HTTP: 4 wrong attempts return 401, 5th returns 429 with `Retry-After: 900` and no holder content, correct passcode returns 429 while locked; owner passcode update resets; Rust application + server tests cover lock expiry and 429 HTML.

### Boundary

- Passcode throttle lives in memory per process: restarting the server clears counters, and it is not a distributed rate limiter. A 6–12 digit passcode remains a soft second factor, not family account authentication.
- Imported JSON backups must match the running schema and contain a valid SHA-256 (and HMAC when present); restore still applies only after a service restart. Backup files contain the encrypted database and should be stored like sensitive data. Max import size is 128 MB.
- The SMTP E2E uses a local plaintext capture server, proving the outbox/attachment-free email path and link flow, not third-party deliverability. The sample son has only a phone number and the outbox marks his email row failed; SMS is not sent.
- Multi-width audit runs against a headless browser without GPU; WebGL frame-diff gate runs on SwiftShader. Real device FPS and native Windows/Android acceptance remain outstanding.

## [0.0.55] - 2026-12-27

### Added

- **Real WebGL2 PBR handoff scene.** Replaced the static overview hero illustration with a live WebGL2 scene under `web/src/features/overview/handoffScene/` (`math.ts`, `geometry.ts`, `physics.ts`, `renderer.ts`, `HandoffScene.vue`): a Cook-Torrance GGX PBR cream ceramic handoff box with copper bands and buckle, slate-blue handle, badge and keyhole, hanging paper tag, copper key and five orbiting document cards, lit by three directional lights with shadows, dust particles and pulse rings. It uses 15 generated PBR material maps (ceramic, slate, copper, sage, doc × albedo/normal/roughness) plus a 2048×1024 equirectangular dawn panorama in `web/public/textures/` (16 WebPs, ~1.0 MB) for albedo, normal-mapped detail and environment reflection. Deterministic spring physics drives drag inertia, pointer parallax, click/Space pulse, arrow keys, particle repulsion and card springs. The renderer is a lazy chunk; animation pauses off-screen or when the tab is hidden, and slow frames reduce DPR. Canvas is focusable with `role="img"` and a real-data aria-label; unavailable WebGL2 or `prefers-reduced-motion` falls back to a real rendered still frame (`web/public/illustrations/hero-webgl-still.webp`) with descriptive alt text.
- **Site-wide ambient dawn backdrop and spring-tilted illustrations.** `web/src/app/AmbientBackdrop.vue` renders a fixed dawn-panorama atmospheric layer, three breathing light fields, a responsive Canvas 2D dust constellation (28/22/15 particles with linking lines) plus three Bézier handoff arcs with flowing lights, pointer repulsion and damped spring parallax (`--px`/`--py`). Dark theme has its own treatment; reduced motion is static; printing hides it; hidden tabs pause it. A new `v-art-tilt` directive (`web/src/shared/ui/artTilt.ts`) adds spring-based perspective tilt with pointer tracking and leaves reset on the five 3D illustrations, ignoring touch and reduced motion.
- **Quick actions in the command palette and one-tap copy.** The command palette adds an "Emergency & reference" group (`/quick-check`, `/first-day`, `/procedures`, `/policies`) and filters by route or translated label. Procedures adds a "Copy materials checklist" button (title, materials, where to go, official phone; "Copied" feedback; Clipboard API with textarea fallback). The first-day path adds "Copy contacts" (roles, phones, emails; "Contacts copied" feedback). Both restore after 1.8 s and clear timers on unmount; Chinese and English copy added.

### Changed

- **Budgets re-baselined for the 3D scene and background.** Entry stays 152 KB (actual 148.22); route limit 45→47 KB (FirstDayView 45.37; OverviewView 33.17; lazy renderer chunk 26.62/47); total JS gzip 207→222 KB (220.00), CSS 44→47 KB (45.23), all gzip 251→268 KB (265.23). Textures and the fallback still are static assets outside the gzip budget.
- Fixed two stacking regressions found in screenshot audit: `.content` gets its own stacking level above the fixed ambient layer, and dark-theme overrides were moved out of Vue scoped styles (a scoped selector had matched `<html>` and blurred the whole page). English top bar hides the compact local-status label so "Settings" and the status no longer collide.
- No API, contract, schema or CLI/MCP change: still 69 commands / 23 tools / 91 schemas / 21 error codes, schema v22 / 34 tables.

### Verified

- `./tools/verify.sh` exits 0: **245 Rust + 159 Web tests (30 files)**, strict unused check clean, budgets OK.
- Real Chromium against a 0.0.55 server: live smoke **24/24 routes PASS** with axe 0; passcode flow PASS; full-route audit **48/48 checks PASS** across 16 routes × light desktop 1440×1000, dark desktop 1440×1000 and mobile 390×844 (zero horizontal overflow, zero console/page errors, zero 5xx, no dark-theme html filter, ambient live). Evidence: `live-browser-0.0.55-2026-12-27.json`, `passcode-0.0.55-2026-12-27.json`, `ui-audit-0.0.55-2026-12-27.json`, `visual-0.0.55-2026-12-27.json`, `interaction-0.0.55-2026-12-27.json`; screenshots in `docs/assets/screenshots/0.0.55/` (11 selected shots, 4 passcode shots and 3 route contact sheets).
- WebGL scene interaction: state `ready`; idle frame diff 5.132, drag diff 8.083, click pulse diff 16.080, keyboard Space pulse diff 18.081; canvas aria-label carries real asset/family counts. Ambient frame diff 0.408 and pointer parallax `--px=0.123`. Art tilt showed `perspective(760px) rotateX(0.4deg) rotateY(-0.65deg)` on hover and settled back near zero after leaving. Reduced-motion and `--disable-webgl` both report `fallback`, show the loaded still image, suppress hints/ambient animation/art tilt and produce no page errors.
- Visual regression baseline refreshed to 0.0.55 and rechecked: 9/9 pass (overview-dark 0.050%, the rest 0.000%).
- Packages rebuilt: Linux tar.gz (`e23290da94d55cb730df9850f62b3714029746f1378bac28ed991ffe452d600c`, 20,943,248 bytes), Windows portable zip (`a9530e41606ab1964ac8e09421e1d6040da2e29fb3986405202af6fbd6780099`, 25,982,030 bytes), Android APK versionCode 55 / versionName 0.0.55 (`4d94e6a5a6f8e04f8f024474703f70d087db84f03b4ca71d19722ae36fe419e9`, 8,668,239 bytes, v2/v3 signatures verified; embedded arm64 server SHA-256 matches the cross-compiled binary, embedded `index.html` matches `web/dist`, 16 texture files and the fallback still are packaged). The 0.0.55 Windows package ran in Wine: `/api/v1/health` returned `version 0.0.55` / 69 contracts / schema 22 / 34 tables; `security.init` succeeded; Chromium live smoke **24/24 PASS** with axe 0 (`windows055-wine-live-2026-12-27.json`) and the passcode browser flow PASS (`windows055-wine-passcode-2026-12-27.json`); 3D textures, renderer chunk and fallback still served HTTP 200. Android remains build/sign/static verified only (no device or emulator); Wine does not cover native Windows double-click, SmartScreen or code signing.
- Interaction checks: command palette 17 rows incl. 4 utility links, search "体检" narrows to `/quick-check` and navigates; procedures copy → `已复制` → reset and clipboard contains the checklist, progress 1/3 persists across reload and clears; first-day copy → `已复制联系方式` with clipboard contacts, today 1/5 persists and clears, `tel:` link present; policies search "微信" narrows 20→5 rows and opens 微信公众号; assets add menu opens; English top bar clean and palette group reads `EMERGENCY & REFERENCE`; dark theme has no html filter; mobile drawer opens with no overflow and dock navigates to `/assets`; agent drawer visible.

### Boundary

- The WebGL scene needs a WebGL2-capable browser/GPU; when unavailable or reduced motion is requested, the hero is a static real-rendered still image without drag/pulse interaction. Textures and environment are generated approximations, not scans; the 3D scene, particles and backdrop are decorative and never evidence of real assets or completion. Copy buttons use the browser clipboard with a local fallback and persist nothing. The lazy renderer pauses off-screen/hidden and reduces DPR on slow frames, but no low-end Android device FPS benchmark has been run; Android remains build/sign/static verified only.

## [0.0.54] - 2026-12-27

### Added

- **Illustrated, 3D-rich visual layer.** Added 26 shared inline line icons (`phone`, `mail`, `pin`, `folder`, `calendar`, `route`, `download`, `key`, `link`, `wallet`, `home`, `heart`, `bank`, `building`, `users`, `message`, `leaf`, `scale`, `list`, `printer`, `sparkle`, `chevron-down`, `hospital`, `box`, `layers`, `cloud`) to `web/src/shared/icons/paths.ts`, and five 3D-style WebP scene illustrations (about 100 KB total) under `web/public/illustrations/` — handoff hero, government-hall court, first-day family, policy cards and handoff envelope. The overview hero, procedures guide strip, first-day summary, policies summary and deliverables lead strip now show them, with a subtle hover tilt that respects `prefers-reduced-motion`.
- **Procedures becomes a usable checklist.** `/procedures` opens with a three-step guide strip ("confirm scenario → choose channel → prepare materials"), category filter chips with icons, and colored category icon tiles on every path card. Expanding a path shows a vertical step rail whose steps can be ticked off; progress is saved locally per path (`digilegacy.procedureProgress.v1`), summarized as a "x/y 已办" pill and can be cleared. Step normalization lives in `web/src/features/procedures/progress.ts` with three unit tests.
- **First-day path gets a persistent today checklist and direct actions.** Scenario cards use tone icon tiles; the summary embeds the family illustration; contacts show initial avatars, icon lines and real `tel:` links; assets show kind icons and icon-labelled facts. The five "do today" steps are now checkable per scenario, saved in `digilegacy.firstDayProgress.v1` and summarized as "已完成 x/5".
- **Policy library reads like an index, not a text dump.** Platform rows get eight-tone initial tiles; the summary carries the policy-cards illustration; the detail pane opens with a 50 px platform badge and four icon metric tiles (difficulty with a three-bar meter, estimated time, category, inheritance form); required materials become file chips and procedures are split into numbered steps.
- **Deliverables: one-click generate all + visible handoff chain.** Kind cards use per-kind colored icon tiles plus HTML / local-generated / printable tags; the lead strip shows the handoff envelope illustration. A new **Generate all deliverables** button runs the five exports in sequence and skips already-succeeded ones. The handoff section now shows a three-step chain — trigger chain → read-only family claim page → family opens — with live state for released / trigger-enabled / passcode-enabled.

### Changed

- **Bundle budgets re-baselined for the visual layer.** Entry limit stays 152 KB (actual 147.53); route limit 44→45 KB (FirstDayView 44.17); total JS gzip 204→207 (205.55), CSS 42→44 (43.52), all gzip 245→251 (249.08). The five illustrations are static assets outside the gzip bundle budget.
- No API, contract, schema or CLI/MCP change: still 69 commands / 23 tools / 91 schemas / 21 error codes, schema v22 / 34 tables.

### Verified

- `./tools/verify.sh` exits 0 after the budget update: **245 Rust + 152 Web tests (28 files)**, strict unused check clean; budgets OK.
- Real Chromium against the 0.0.54 server on 1440×1000 and 390×844: five routes show loaded illustrations (`naturalWidth > 0`), zero horizontal overflow, zero console/page errors; live smoke **24/24 routes PASS** with axe 0 violations; passcode flow PASS. Evidence: `visual-0.0.54-2026-12-27.json`, `interaction-0.0.54-2026-12-27.json`, `live-browser-0.0.54-2026-12-27.json`, `passcode-0.0.54-2026-12-27.json`; screenshots `docs/assets/screenshots/0.0.54/`.
- Interaction checks: ticking a procedure step → `1/3 已办`, survives reload, clears; first-day checklist → `已完成 1/5`, survives reload, `tel:13800000001` link present; policies 21 platform tiles / 4 detail metric tiles / 1 difficulty meter; deliverables chain 3 steps, one-click generate-all produced **5 downloadable files within 1 s**.
- Visual regression baseline refreshed to 0.0.54; 9/9 shots pass (largest change 0.002%, overview-dark; the rest 0.000%).
- Packages rebuilt: Linux tar.gz (`0ebb0e7ce3fdc3248a07fef68d638cb1953ac9bc23e7918291b694346bded135`, 19 MB), Windows portable zip (`40670b19f3c1c12c37ce1079e52b5bf8f67aa5815000c68fb4da28858c82bcc0`, 24 MB), Android APK versionCode 54 (`bbd525b1f28413bf1784e1a94f83c16159483775552188664741fe2cc681d1a8`, 7.3 MB, v2/v3 signatures verified). Windows 0.0.54 exe ran in Wine 12: health 0.0.54 / 69 contracts / schema 22 / 34 tables, live smoke 24/24 PASS with axe 0, passcode flow PASS (`windows054-wine-live-2026-12-27.json`, `windows054-wine-passcode-2026-12-27.json`). Android remains build/sign/static verified only (no device or emulator in this environment); Wine does not cover native Windows double-click, SmartScreen or code signing.

### Boundary

- Local checklists are browser-local conveniences only; they are not synced to the vault, not part of the audit trail and not legal proof of completion. The illustrations are generated 3D-style artwork, not screenshots of real government systems or platform pages.

## [0.0.53] - 2026-12-27

### Changed

- **Display declutter — less text, same substance.** `ProceduresView` is now a single-open accordion (first card open, 14 official paths collapsible, print forces every detail visible); `/procedures` drops from 8,254 px / 7,834 chars to 2,669 px / 1,956 chars at 1440×1000. `FirstDayView` shows the "still alive" policy note once, folds policy provenance behind `<details>` and folds per-procedure steps/materials/sources behind a "办理步骤与材料" disclosure; `/first-day` drops from 4,844 px / 2,808 chars to 3,505 px / 1,471 chars. `PoliciesView` loads 20 records at a time (load-more 20), auto-selects the first result, keeps the list in a 72vh scroll region, and drops `/policies` from 10,203 px / 2,567 chars to 1,942 px / 1,048 chars. `HandoffSection` replaces long paragraphs with three rule chips and folds privacy/link rules into a details block; deliverables drops from 2,320 px / 1,056 chars to 2,263 px / 943 chars. Mobile 390 px across 12 routes remains 0 horizontal overflow; 0 page/console errors.
- **Full codebase audit — removed consumers with none.** Deleted `core/store/src/legacy_import.rs` (594 lines, old v5 backup importer with zero application/CLI/HTTP/Web callers and only self-tests) and its module/export wiring; removed dead Rust APIs `PlatformError::with_details`, `Permission::allowed_on_mcp`, `Permission::allowed_for_agent`, `Application::runs_plan`, `Usage::total_tokens`, `plan_usage`, and `policy::find_by_name`. Removed unused `web/src/shared/ui/MetricCard.vue`, unused imports/computed values across Assets/Overview/QuickCheck/Harness/FirstDay views, and 72 unreferenced i18n keys per locale plus the unused `FIRST_DAY_SCENARIOS` export. Strict `vue-tsc --noEmit --noUnusedLocals --noUnusedParameters` is clean.
- **Retired compatibility routes are gone.** Removed the five `/settings/{workspace,appearance,about,data,audit}` redirects and the two `/automation/{tools,approvals}` aliases; these paths now resolve to `not-found`. Settings only accepts `connections|security|harness`; automation deep links use `/automation?tab=tools|approvals`. Router tests now assert the seven retired paths hit `not-found`. ADR-0004, VERIFICATION and WP-12 docs note that old desktop backups are no longer imported.

### Verified

- `./tools/verify.sh` exit 0: **245 Rust + 149 Web tests (27 files)**; contracts unchanged 69 commands / 23 tools / 91 schemas / 21 errors; schema v22 / 34 tables. Budgets: entry 143.82/152 KB, JS gzip 200.66/204 KB, CSS gzip 41.34/42 KB, total gzip 242.00/245 KB.
- Visual regression baseline refreshed to 0.0.53 and passes 9/9 at 0.000% (`tools/visual/baseline/`).
- Live Chromium against the 0.0.53 release server: 24/24 routes PASS, 0 axe WCAG A/AA violations, family passcode flow PASS; evidence `docs/operations/measurements/live-browser-0.0.53-2026-12-27.json`, `passcode-0.0.53-2026-12-27.json`, `declutter-0.0.53-2026-12-27.json`; screenshots `docs/assets/screenshots/0.0.53/`.
- Packages rebuilt for 0.0.53: Linux tar.gz (`056e88416e72b0a8d72997b77b8f869ebe90dc8c02c8ee595c271cd571cac6e7`, 19 MB), Windows portable zip (`9d38d7c82f839922ba60991916c8fe5cc9c28eede4124302cdde0712fcee3a9b`, 24 MB), Android APK versionCode 53 (`be7ec1f2bab8f019b6af32d80fc5f67a62c3203b746c2f12a4170910ed4da09c`, 7.2 MB, v2/v3 signatures verified). Windows 0.0.53 exe ran in Wine 12.0-rc2: health 0.0.53 / 69 contracts / schema 22 / 34 tables, live smoke 24/24 PASS with 0 axe violations, passcode flow PASS (`windows053-wine-live-2026-12-27.json`, `windows053-wine-passcode-2026-12-27.json`). Android remains build/sign/static verified with no device or emulator run in this environment; Wine does not cover native Windows double-click/SmartScreen or code signing.


## [0.0.52] - 2026-12-27

### Added

- **Optional family access passcode.** The Deliverables handoff section can set, update or turn off a 6–12 digit passcode. While enabled, opening a family link returns a zero-script HTML form and reveals nothing about the family or assets; the normal zero-script handoff page renders only after the correct passcode is submitted. The passcode is stored as a salted SHA-256 digest in `app_settings` (never plaintext, never logged), applies to existing and future links immediately, and leaves schema v22 / 34 tables unchanged.
- **New contract command `deliver.handoff.passcode`** (`POST /api/v1/handoff/passcode`, write token + vault unlock + audit, Agent approval required, no MCP/Agent exposure). `deliver.handoff.list` now returns `passcodeEnabled`. Contract counts become 69 commands / 23 tools / 91 schemas / 21 errors.
- **Family gate page hardening.** The gate uses a plain HTML `POST` form to the same link, keeps no-store/no-referrer/noindex, and tightens the family-page CSP from `form-action 'none'` to `form-action 'self'`. Failed attempts audit `handoff.passcode_failed` without storing the code. Deliverables privacy copy and both locales updated.
- **Visual regression baseline refreshed.** `tools/visual/baseline/` now captures the 0.0.51 calm-modern UI; `tools/visual/regress.py` sets the mock setup-skip flag so the nine shots show the real pages instead of the first-run vault modal, and passes 9/9 at 0.000% changed.

### Verified

- `./tools/verify.sh` exit 0: **248 Rust + 151 Web tests (27 files)**. Budgets OK — entry 151.03/152 KB, JS gzip 202.34/204 KB, CSS gzip 40.83/42 KB, total gzip 243.17/245 KB.
- Real 0.0.52 server + Chromium (`tools/visual/passcode_052.py`): invalid 123 blocked client-side; 246810 saved; GET family link → 401 gate with 0 `<script>` and no leak of 林建国 or the heir email; wrong 000000 → "口令不正确"; 246810 → full family page; 390 px gate and owner card 0 overflow; clearing restores 200 plain access. Evidence `docs/operations/measurements/passcode-0.0.52-2026-12-27.json`, screenshots `docs/assets/screenshots/0.0.52/`.
- Live browser smoke against the production bundle: **24/24 routes PASS**, axe WCAG A/AA/2.2 AA 0 violations (`docs/operations/measurements/live-browser-0.0.52-2026-12-27.json`).
- Visual regression: 9/9 shots 0.000% changed against the refreshed baseline.
- Packages rebuilt for 0.0.52: Linux tar.gz (`e9e22086bc2494fba11bc3b274184278f6b5b53a820fe50ba5d716b9f7f09d2c`), Windows portable zip (`a96d04dbbd21d1d34738b1c25476793cf813fd783a83c3b8b8b9eb4fe19273bb`), Android APK versionCode 52 (`70d2cda220422c669513d30f7252fada7381d30bb471b0eb610fcc049513147b`). Windows 0.0.52 exe ran in Wine 12.0-rc2: health 0.0.52 / 69 contracts / schema 22 / 34 tables, `security.init` OK, Chromium live smoke 24/24 PASS with 0 axe violations, and the full passcode browser flow PASS (`windows052-wine-live-2026-12-27.json`, `windows052-wine-passcode-2026-12-27.json`); CLI/MCP console output was not re-verified under Wine 12 this round. Android APK v2/v3 signatures verified and embeds `index-V7csGEDP.js` / `index-IjOyq6vc.css` plus rebuilt arm64 server.

### Boundary

- The passcode is a soft second confirmation step (for example against casual link forwarding); it has no per-link lockout or rate limiting and is not a replacement for platform identity checks or a family account system. Keep the passcode on a separate channel from the link.

## [0.0.51] - 2026-12-26

### Changed

- **Calm-modern redesign — "Clear Handoff" (「清楚的交接」).** Replaced both the old-paper archive look (warm paper, moss sidebar, serif headings) and the rejected flashy concept with a restrained contemporary system: mist canvas `#F2F4F1`, paper-white cards, deep slate blue `#24415F` as the single primary accent, low-saturation sage / amber / rust status colours, Noto Sans CJK weight hierarchy (800/700/600/400), 10 px buttons, 16 px cards and 1 px hairline dividers. Light and dark themes keep all 15 semantic contrast pairs at WCAG AA or above (`tokens.css`, 30 contrast tests).
- **New shell and navigation.** The 248 px dark sidebar is gone. Desktop uses a 70 px top bar (brand mark, `总览 / 资产 / 交接 / 交付 / 设置` underline tabs, local-unlock indicator, search/command, Agent, theme, language, lock, settings). Tablets/phones get a slide-in white drawer and phones get a fixed 4-tab bottom dock; focus trap/return, inert background and modal semantics are preserved.
- **Overview rebuilt around the real handoff story.** Two-column hero ("把数字生活，交到家人手里。") with the checkup score card (`.ring-copy` 81/100, grade pill, four-step bar), a hairline four-step journey panel, a "接下来" action panel, handoff-kit and offline-fallback cards, the AI checkup findings card with inline approval, and a 2×2 status grid (asset composition, family claim readiness, family drill, recent activity). Demo mode, checkup 81→89 approval, quick-check / first-day / procedures links all remain.
- **Assets rebuilt as a clear table.** Header shows the registered total (sample family ¥186,100), composition card with clickable kind bars, search/status/kind filters, and a responsive six-column table (asset, platform + official entry, beneficiary, credential location, value, next action). Rows missing a beneficiary are highlighted in pale amber with "去指定 →". A right rail shows beneficiary readiness (`6 / 6`), missing items, most-used credential locations and the offline kit link. Below 860 px rows become stacked cards; no horizontal overflow at 320/390/768/1440.
- **Shared components and all other pages unified.** `AppButton`, `PageHeader`, `SectionCard`, `StatusPill`, `MetricCard`, `AssetTabs` and automation tabs now use the same radius/type/colour rules; planning, deliverables, quick-check, first-day, procedures, policies, automation, settings, asset detail, vault setup and lock screen inherit the new tokens (sans headings, paper-white surfaces, slate-blue actions).
- **Server-rendered family page and family message page restyled** to the same palette (`#F2F4F1` canvas, `#FFFFFF` cards, `#24415F` accent, sans headings, 8 px chips) while remaining zero-script, printable and behind the same CSP/cache headers.
- Navigation copy aligned with the new layout (`总览`, `交接`, `交接规划`, `交付`, `设置`) plus new zh-CN/en-US keys for the hero, quick-access kit, asset table and asides. No API, contract, schema or CLI/MCP change: still 68 commands / 23 tools / 89 schemas / 21 error codes, schema v22 / 34 tables.

### Verified

- `./tools/verify.sh` exit 0: **245 Rust + 150 Web tests (27 files)**, fmt/clippy/typecheck/build clean; budgets OK — entry 148.87/150 KB, JS gzip 201.22/203 KB, CSS gzip 40.67/42 KB, total gzip 241.89/244 KB.
- Real Chromium on a real 0.0.51 server + sample family (`tools/visual/redesign_051.py`): overview score 81 → Agent approval → 89 (2 findings left); assets table 6 rows, total ¥186,100, one unassigned row highlighted; 44 responsive checks (11 routes × 320/390/768/1440) with **0 horizontal overflow**; mobile dock 4 items and drawer 4 groups work; dark theme `data-theme="dark"` has 0 overflow; 0 console/page errors. Evidence `docs/operations/measurements/redesign-0.0.51-2026-12-26.json`.
- Real server-rendered family claim page: HTTP 200, **zero `<script>` tags**, new palette present, legacy paper palette/serif removed; desktop + 390 px screenshots saved (`docs/assets/screenshots/0.0.51/06-family-handoff-desktop.png`, `07-family-handoff-mobile.png`).
- Live browser smoke against the real production bundle: **24/24 routes PASS**, axe WCAG A/AA 0 violations (`docs/operations/measurements/live-browser-0.0.51-2026-12-26.json`).
- Screenshots (12) in `docs/assets/screenshots/0.0.51/`: desktop overview + full page, AI approval, assets desktop/full, family page desktop/mobile, mobile overview/drawer/assets/full, dark overview.
- Packages rebuilt for 0.0.51: Linux tar.gz (`17334956038a180cc70e36984c3c5bf1e1287751d286f586fa99f61c6a8b110e`), Windows portable zip (`5affbf89d37f5c689ffd9dc87e40936756c7feb439228c8bd6ed3bc6830dec42`), Android APK versionCode 51 (`12f0b6490ecd70d860e2fabf0d45285301551275d6c9e6f8cc8c505ac41b65ef`); sidecar `.sha256` files match.
- Windows portable zip re-tested in Wine 8: `digilegacy-server.exe` 0.0.51 `/api/v1/health` → 68 contracts / schema 22 / 34 tables; `security.init` succeeds; Chromium live smoke 24/24 PASS (`docs/operations/measurements/windows051-wine-live-2026-12-26.json`); `digilegacy-cli.exe health` → `ok · schema 22 · 34 tables`; `digilegacy-mcp.exe initialize` → `digilegacy-mcp 0.0.51`.
- Android APK 0.0.51: v2/v3 signature verified, embeds final Web bundle `index-DDcx1La2.js` / `index-IjOyq6vc.css` and rebuilt arm64 `libdigilegacy_server.so`.

### Boundary

- 0.0.51 is a visual/UX release: no new backend capability, contracts, schema or platform integration. Existing bearer-link, local-only and offline-pack boundaries are unchanged.
- Android APK 0.0.51 is built/signed/statically checked; no physical device/emulator test was possible here (no `/dev/kvm`). Windows executables are not code-signed and native Windows 10/11 double-click/SmartScreen still needs a manual pass.
- Real-family pilot (3–5 households) and human screen-reader review remain undone.

## [0.0.50] - 2026-12-26

### Added

- **First-run vault setup in the console (Windows / Android / Web).** New contract command `security.init` (`POST /api/v1/security/init`, permission `write`, requires the local write token, only succeeds while no vault exists, never exposed to MCP/Agent). Fresh installs show a full-screen "Set up your vault" flow: master password twice (8+ characters) → one-time recovery code that can be copied or downloaded as text → explicit offline-save checkbox → finish. Skippable; can be completed later under Settings → Security & data. The local CLI `digilegacy security init` remains available. Android local mode no longer needs a computer or CLI to create a master password; restarts show the existing lock screen (master password or recovery code).
- **Time-limited family handoff links.** New links are valid for 90 days from issue. After the first successful visit, a link expires after 30 days without another visit; each visit refreshes `last_used_at` and slides the window. Check-in or manual revoke closes every link immediately. No schema change (still v22 / 34 tables). `deliverables.handoff` now returns `expiresAt` per link; the delivery page shows "valid until …".
- **Local-only warning and one-click offline fallback.** When `DIGILEGACY_PUBLIC_URL` is empty, the Family handoff section on Deliverables now states plainly that a powered-off/offline computer cannot serve the family page and offers a "Download offline pack" button that generates and downloads the single-file HTML handoff pack (18 KB, zero scripts, printable). The handoff checklist still lists the four readiness items.
- **Home-screen web app metadata.** Added `manifest.webmanifest`, 192/512 PNG icons, `icon.svg`, `apple-touch-icon`, and Apple/Android web-app meta tags so iPhone Safari and Android browsers can add DigiLegacy to the home screen (web app connects to a running server; the offline family fallback remains the zero-script handoff HTML pack).
- **Always-on deployment guide.** `RUNBOOK` (Chinese and English) now has an "Always-on guardian mode" section: run under systemd/a supervisor with persistent data, bind loopback behind TLS reverse proxy, set `DIGILEGACY_PUBLIC_URL`, configure and test SMTP/Feishu/WeCom/Webhook, enable DMS/check-ins, test the claim link from cellular data, and keep a printed/USB offline pack.

### Changed

- Version 0.0.50; contracts 68 commands / 23 tools / 89 schemas / 21 error codes; schema v22 / 34 tables unchanged.
- Budgets adjusted for the real first-run feature: entry 134→142 KB, JS gzip 193→202 KB, CSS gzip 38→40 KB, total gzip 231→237 KB (recorded in `tools/bench/budgets.json`). Current build sits at 140.62/142, 197.48/202, 38.57/40, 236.05/237.
- `platforms/android/AndroidManifest.xml` and `tools/package/build_android.sh` bump to versionCode 50 / versionName 0.0.50.
- Security docs drop the "CLI-only bootstrap" restriction and document the authenticated write-token setup + link expiry/revoke model; DESKTOP-ANDROID guide adds the first-run vault steps.

### Verified

- `./tools/verify.sh` exit 0: **245 Rust + 150 Web tests**, fmt/clippy/typecheck/build clean; budgets OK (numbers above).
- Real Chromium (390 px) first-run e2e: fresh server shows "首次设置保险库" → mismatch rejected before API call → matching password creates vault → one-time recovery code (format `XXXX-XXXX-XXXX-XXXX-XXXX-XXXX`) → finish disabled until offline-save checkbox → finish enters console → lock via API + reload shows lock screen → wrong password "主密码不正确" → master password unlocks; 0 page errors; 0 horizontal overflow at 320/390/1280 (`docs/operations/measurements/real-use-0.0.50-2026-12-26.json`, screenshots `docs/assets/screenshots/0.0.50/`).
- HTTP auth/one-time checks: no token → 401 `AUTH_REQUIRED`; short password → `INVALID_ARGS`; valid → `configured: true`, `locked: false`, recovery code; second init → `CONFLICT`.
- Handoff expiry live HTTP: fresh demo trigger link returns 200 with holder content; after setting link times to old values the same link returns 404 with "过期" text. Unit tests cover 90-day first window, 30-day active window, recent access keeps open.
- Delivery UI e2e (Chromium, 390 px): local-only warning visible, offline pack button generates and downloads `digilegacy-handoff-*.html` (18,414 bytes, valid HTML), link `expiresAt` returned; screenshot `05-local-fallback-offline-390.png`.
- Rebuilt 0.0.50 packages: Linux tar.gz, Windows portable zip (real `x86_64-pc-windows-gnu` exes), Android APK (versionCode 50, embedded real arm64 server, v2/v3 signed, `platform-guides.json` + manifest/icons included). Hashes in each `.sha256` sidecar; Windows 0.0.50 exe re-run under Wine 8: health returns 0.0.50 / 68 contracts / schema 22 / 34 tables; `POST /api/v1/security/init` without token → `AUTH_REQUIRED`, with token creates the vault and returns a recovery code; Chromium 24/24 PASS (`windows050-wine-live-2026-12-26.json`); CLI health with vault password `ok · schema 22 · 34 tables`; MCP initialize `digilegacy-mcp 0.0.50`.

### Boundary

- Family links remain read-only bearer links: expiry + revoke reduce exposure, but there is no family account or second factor (e.g. access code/2FA) yet.
- Local/portable packages still cannot serve the family page when the computer/phone is off; automatic release requires always-on deployment per RUNBOOK. The app warns about this and offers the offline pack, but it does not host a server for the user.
- Android APK 0.0.50 is built/signed/statically checked; no physical device/emulator test was possible here (no `/dev/kvm`). iOS is a Safari home-screen web app, not a native iOS app; macOS native package remains unavailable.
- Windows executables are not commercially code-signed; 0.0.50 ran under Wine 8, native Windows 10/11 double-click/SmartScreen still needs a manual pass. No real-family pilot has been conducted yet.

## [0.0.49] - 2026-12-26

### Added

- **Official platform entries + authorization boundary (assets).** Asset cards now show an **Official** chip for recognised platforms; asset detail shows a panel with a direct official-site link, what to do there, and an expandable boundary note explaining why one-tap auto-read of balances/chats/deposits is not possible. The asset editor shows an inline official-entry hint when a known platform is typed, and `/assets/discover` suggestion cards get their own official link without changing selection. The directory covers 7 high-frequency platforms (WeChat, Alipay, Bank of China, iCloud, Alibaba Cloud, National Social Insurance Public Service Platform, QQ Mail) with minimal alias matching; mixed values such as `微信 / 支付宝 / 运营商` deliberately resolve to no single link. Links open in a new tab (`rel="noopener noreferrer"`) and Android WebView now enables multiple-window handling that routes `target="_blank"` official links to the system browser. Guide steps and panel copy load from same-origin `/platform-guides.json`, keeping the JS chunk at 1.6 KB gzip. `platformLinks.test.ts` adds 4 tests (matching, mixed/unknown refusals, HTTPS/unique ids, normalization).
- **No proxy login, no scraping by design.** WeChat/Alipay OAuth (where available) returns only identity/nickname/avatar, not wallet, bills, chats or deposits; banks, carriers and social insurance expose no general personal-asset API to individual developers. DigiLegacy never asks for platform passwords, SMS codes or cookies; users check/export on the official platform and may upload the official export encrypted under Attachments.
- **Responsive overflow fixes across 320–1440 px.** Hidden the redundant topbar breadcrumb on ≤520 px (it was clipped to a few pixels on phones); wrapped the `/procedures` notice count; removed fixed-width form overflow in `/automation/runs/new`; fixed the `/settings` grid track to `minmax(0, 1fr)`; anchored the asset add menu to the button's left edge on phones; made run-detail JSON/step cards wrap and constrain width; rebuilt the tools directory toolbar/cards for narrow screens; constrained asset card grids and long unbroken names/platforms; allowed the security "last backup" row timestamp to wrap; added `overflow-wrap: anywhere` for headings and prose.
- **0.0.49 responsive evidence:** 112 route×width checks (16 routes × 7 widths), 234 interactive states (overlays, editors, wizard steps, scenarios, filters, forms, generated previews, run detail), 40 extra states (policies detail, all five deliverable previews, checkpoint list, settings forms) and 12 long-content checks — all zero page overflow and zero clipped/off-screen elements. Family handoff page checked at 320/390/1280 px (no page overflow; the six-column contact table scrolls inside its `.table-wrap`). Evidence: `docs/operations/measurements/responsive-platform-0.0.49-2026-12-26.json`.

### Changed

- Version 0.0.49; contracts unchanged (67 commands / 23 tools / 87 schemas / 21 error codes); schema v22 / 34 tables unchanged.
- Budgets adjusted for the real platform-entry feature: JS gzip total 190→193 KB and total gzip 228→231 KB (`platformLinks` lazy chunk 1.57 KB + asset detail panel; guide content lives in a 5.5 KB same-origin JSON file). Current: entry 133.83/134 KB, vendor 101.83/130 KB, max route 41.33/44 KB (FirstDayView), JS gzip 192.41/193 KB, CSS 37.68/38 KB, total 230.08/231 KB.
- `platforms/android/AndroidManifest.xml` and `tools/package/build_android.sh` bump to versionCode 49 / versionName 0.0.49; Android `MainActivity` adds `onCreateWindow` external-browser routing for official platform links.

### Verified

- `./tools/verify.sh` exit 0: **242 Rust + 147 Web tests** (27 Web files; new `platformLinks.test.ts` 4 pass), fmt/clippy/typecheck/build clean; budgets OK (numbers above).
- Real Chromium responsive audit against the built 0.0.49 console at 320/360/390/414/768/1280/1440 px: 112 initial route checks + 234 interactive state checks + 40 extra checks + 12 long-content checks all clean; platform e2e: card body opens asset detail, Official chip opens an external popup while staying on page, discover chip does not alter selection, detail panel expands the boundary note and the attachments anchor scrolls to the encrypted attachment card.
- Rebuilt 0.0.49 packages: Linux tar.gz, Windows portable zip (real `x86_64-pc-windows-gnu` exes), Android APK (arm64-v8a, embedded real arm64 server, versionCode 49 / versionName 0.0.49, v2/v3 signed, only `INTERNET` permission, contains `platform-guides.json`). Hashes are listed in each `.sha256` sidecar.
- **Windows 0.0.49 real execution:** the unzipped 0.0.49 `digilegacy-server.exe` ran under Wine 8 and `/api/v1/health` returned `version 0.0.49`, schema 22, 34 tables, 67 contracts; real Chromium smoke **24/24 PASS** (`docs/operations/measurements/windows049-wine-live-2026-12-26.json`); `digilegacy-cli.exe health` printed `ok · schema 22 · 34 tables`; `digilegacy-mcp.exe` answered `initialize` with serverInfo `digilegacy-mcp` version `0.0.49`. (Wine lacks `bcryptprimitives.dll`; a temporary local shim outside the zip was used for Wine only.)

### Boundary

- Platform auto-fetch is intentionally not implemented: official OAuth on these consumer platforms only returns identity, and banks/carriers/social insurance have no personal asset API for individuals. Asset values and credential locations remain user-entered; the official entry reduces lookup friction, it does not replace official authorization.
- Android APK was rebuilt and statically verified but still not installed on a physical device/emulator in this environment (no `/dev/kvm`); the new external-browser routing and embedded server need one real-device pass.
- Windows executables are not commercially code-signed; 0.0.49 ran under Wine 8, but a native Windows 10/11 double-click/default-browser/SmartScreen pass is still required; macOS native package remains unavailable.

## [0.0.48] - 2026-12-26

### Added

- **Real Windows portable package.** `packages/digilegacy-0.0.48-windows-x86_64.zip` contains cross-compiled `digilegacy-server.exe`, `digilegacy-cli.exe` and `digilegacy-mcp.exe` (PE32+ x86_64, no bundled MinGW runtime DLLs — only Windows system DLLs including UCRT), the full built Web console, content, operations docs, and `Start-DigiLegacy.cmd` / `Stop-DigiLegacy.cmd` plus PowerShell scripts. The launcher keeps data under `%LOCALAPPDATA%\DigiLegacy` (override with `DIGILEGACY_HOME`), generates a random write token in `etc\config.json`, binds `127.0.0.1:8787` (next free port up to 8810), starts the real server, polls `/api/v1/health`, then opens `http://127.0.0.1:<port>/#token=<token>`. `tools/package/build_windows.sh` rebuilds the zip and SHA-256 sidecar.
- **Real Android APK with embedded server.** `packages/digilegacy-0.0.48-android-arm64.apk` (7.1 MB, `com.badhope.digilegacy`, versionCode 48, minSdk 24, targetSdk 34, arm64-v8a, v2/v3 signed with a local keystore kept out of git) bundles the real arm64 `libdigilegacy_server.so` and Web console. `MainActivity` is a dependency-free Java shell: **本机模式** starts the embedded server on a random loopback port with a random write token and opens the real console in a WebView; **服务器模式** connects to a Windows/Linux LAN or HTTPS server; family receive links (`/family/<token>` or full URL) open directly; Downloads are saved to `下载/DigiLegacy/`; back navigates WebView history; external links open in the system browser. Only `INTERNET` permission is requested. `platforms/android/` holds the manifest, resources, Java source and `tools/package/build_android.sh`.
- **Web → Android download bridge.** New `web/src/platform/download.ts` prefers `window.DigiLegacyAndroid.saveBase64(name, mime, base64)` when present and falls back to the normal anchor download in browsers. First-day action sheets, quick-check emergency card/full pack, JSON backups and asset attachments now go through `saveBlob` / `saveText`, so the Android WebView receives real file bytes instead of ignoring blob downloads. `web/src/platform/download.test.ts` adds 3 unit tests for base64 conversion, Android priority and fallback.
- **Operations docs.** `docs/operations/DESKTOP-ANDROID.md` documents usage, security boundaries, launcher behavior and build commands for both packages.

### Changed

- Version 0.0.48; contracts unchanged (67 commands / 23 tools / 87 schemas / 21 error codes); schema v22 / 34 tables unchanged.
- Bundle budget unchanged within limits: JS gzip 189.65/190 KB, CSS gzip 36.37/38 KB, total 226.03/228 KB (new lazy `download` chunk).
- `tools/verify.sh` covers the new Web download tests automatically; no new Python files required compilation.

### Verified

- `./tools/verify.sh` exit 0: **242 Rust + 143 Web tests** (26 Web files; new `download.test.ts` 3 pass), fmt/clippy/typecheck/build clean; budgets OK — entry 133.79/134 KB, vendor 101.83/130 KB, max route 41.33/44 KB (FirstDayView), JS gzip 189.65/190 KB, CSS 36.37/38 KB, total 226.03/228 KB.
- **Android build artifacts:** `build_android.sh` exit 0; `aapt2 dump badging` confirms package `com.badhope.digilegacy`, versionCode 48 / versionName 0.0.48, minSdk 24, targetSdk 34, only `INTERNET` permission, native-code `arm64-v8a`; `apksigner verify` reports v2 and v3 valid; APK contains `classes.dex` (35 KB), `lib/arm64-v8a/libdigilegacy_server.so` (ELF AArch64 PIE, 19 MB, interpreter `/system/bin/linker64`, NEEDED only `libdl/liblog/libm/libc`), Web index/assets, and the `DigiLegacyAndroid` bridge chunk; `packages/digilegacy-0.0.48-android-arm64.apk.sha256` records the digest.
- **Windows real execution (Wine 8.0.2, not a re-implementation):** the actual `.exe` binaries ran with the built Web console: `digilegacy-server.exe` served `/api/v1/health` returning `version 0.0.48`, schema 22, 34 tables, 67 contracts; real Chromium live smoke **24/24 PASS** (`docs/operations/measurements/windows-wine-live-0.0.48-2026-12-26.json`); real quick-check write flow PASS with no console errors (`docs/operations/measurements/windows-wine-quick-check-0.0.48-2026-12-26.json`); `digilegacy-cli.exe health` printed `ok · schema 22 · 34 tables`; `digilegacy-mcp.exe` answered JSON-RPC `initialize` with serverInfo `digilegacy-mcp` version `0.0.48`. PowerShell launcher syntax passed under pwsh 7 and its start/health/stop logic was exercised earlier with the same env contract; Windows-only `cmd`/PowerShell double-click path is not executed in this Linux environment (see Boundary).
- **Android static verification:** APK built and signed; no Android device/emulator (no `/dev/kvm`) was available, so on-device install/launch/WebView file-save are not claimed.

### Boundary

- Android APK is arm64-v8a only and locally signed; it was not installed on a physical phone or emulator in this environment, so the embedded server startup and WebView bridge are verified by build artifacts, unit tests and host-side equivalents, not by a device run. Release signing for an app store still requires the owner's own keystore.
- Windows executables are not commercially code-signed (SmartScreen may warn), target Windows 10/11 x64 (UCRT), and were executed under Wine 8 rather than on a native Windows desktop; native `.cmd`/PowerShell double-click, Windows Defender and browser default-open behavior still need one manual pass on a real Windows PC.
- Windows default bind remains loopback only; public family links still need an HTTPS reverse proxy and `publicUrl`.
- Browser/desktop/Android packages contain no telemetry or ad SDKs; data stays local unless the user configures a server/public URL.

## [0.0.47] - 2026-12-26

### Added

- **Living emergency vs. after-death procedure split.** `/procedures` grows from 8 to **14 official paths** and each card now carries `lifecycle` (`alive` / `after_death`) plus `nextReviewAt` (2027-03-26). Six living-emergency paths were added: bank deposits/deposit slips while the holder is hospitalized (`bank-deposit-alive`), hospital medical-insurance settlement and family account (`medical-insurance-alive`), Chaozhou housing-fund critical-illness extraction (`housing-fund-illness`), mobile line suspension/replacement/keep-number while alive (`mobile-carrier-alive`), WeChat/Alipay account safety and loss report while alive (`wechat-alipay-alive`), and bank-card/payment-account loss report (`bank-card-alive`). The eight after-death paths are now restricted to the `first_day` scenario only.
- **`/first-day` no longer mixes inheritance into living scenarios.** For “Can’t reach parents” and “A parent is hospitalized”, asset cards show a living-emergency note instead of matching deceased-holder policies; the fourth summary stat shows the number of official paths (3 / 3 / 8); procedure cards show a lifecycle chip and the next-review date. The zero-script action sheet states “current living-emergency scenario: do not use inheritance or account-closing steps” and omits all inheritance material; only the first-day-after-death sheet includes Bank of China inheritance policies and death-certificate/funeral paths.
- **Knowledge freshness tooling.** `tools/procedures/link_check.py` checks all official source URLs in the procedure catalog (14 cards, 23 link entries, 18 unique URLs) and writes a timestamped JSON report. The 2026-12-26 run recorded 17/18 URLs reachable; the NHC page returned HTTP 412 to the script (site anti-bot), so it remains flagged for manual browser check. Every card displays a next review date of 2027-03-26.
- **Family-mode information architecture.** The sidebar is grouped into 家庭交接 (overview, assets, planning, deliverables), 应急工具 (first-day, procedures) and a subdued 高级（运维） group (automation). The quick-check export is renamed **2 分钟体检应急行动卡** (short risk snapshot) so it no longer collides with the first-day action sheet and the offline family handoff pack; `/quick-check` describes the three exports in one sentence. The policy library shows an explicit banner that most of its 152 entries are unverified leads and points to `/procedures`.
- **Security and recovery boundary copy.** The family handoff panel now has a dedicated bearer-link warning (“whoever has the link can open it; forwarding gives it away; revoke when no longer needed; use the offline pack for stronger protection”). Settings explains that one write token can modify all data and that URLs with `#token` must not be screenshotted/shared, and clarifies that downloaded JSON backups are for off-site archiving only and cannot be imported in one click (use checkpoints). i18n keys added in both Chinese and English.
- **Pilot kit and static demo builder.** `04-真实家庭试点工具包.md` is updated to 0.0.47 tasks: living vs. after-death comprehension, three-export naming, bearer-link risk comprehension and offline sheet use. Added `tools/package/build_demo_site.sh` to build a backend-free mock static demo bundle (`packages/digilegacy-demo-site.zip`) for hosting on any static site; hosting itself is not performed.
- **Tests.** `procedures.test.ts` now validates 14 complete cards, lifecycle/scenario exclusivity, 6 verified + 8 source-cited, next-review dates and category counts; `firstDay.test.ts` adds “inheritance policies only on first day” plus a phone-unreachable sheet with no inheritance steps; acceptance scripts `first_day.py` and `procedures.py` assert the semantic split in both directions.

### Changed

- Version 0.0.47; contracts stay at 67 commands / 23 tools / 87 schemas / 21 error codes; schema v22 / 34 tables. No backend or database change.
- Bundle budgets unchanged: entry 133.75/134 KB, vendor 101.83/130 KB, max route 41.50/44 KB (FirstDayView), JS gzip 189.41/190 KB, CSS gzip 36.37/38 KB, total 225.79/228 KB.
- `tools/verify.sh` also compiles `tools/procedures/link_check.py`.

### Verified

- `./tools/verify.sh` exit 0: **242 Rust + 140 Web tests**, fmt/clippy/typecheck/build clean; budgets OK (numbers above).
- Installed 0.0.47 archive, real Chromium (`tools/visual/procedures.py`): 14 cards, 6 filters, 6 alive / 8 after-death, 23 official source link entries (18 unique HTTPS URLs), 6 verified + 8 source-cited, funeral filter 1 card with 0768-6701347 and official-only wording, finance filter 5 cards, next-review date visible, 390px no overflow, zero console errors; evidence `docs/operations/measurements/procedures-0.0.47-2026-12-26.json`.
- Installed 0.0.47 archive, real Chromium (`tools/visual/first_day.py`): phone scenario summary 2 / 6 / 0 / 3 with three living paths; hospital scenario shows living note, no inheritance source links, no “死亡证明/继承公证书/已故” in assets or procedure cards, three living paths; first-day scenario shows death certificate/funeral/social insurance top three and Bank of China inheritance policy; downloaded hospital sheet is **12,997 bytes**, 0 scripts, contains living notice and no “中国银行/死亡证明/继承公证书/已故存款人/身后继承”; downloaded after-death sheet is **23,875 bytes**, 0 scripts, contains inheritance policy and top three after-death paths; mobile 390px no overflow, zero console errors; evidence `docs/operations/measurements/first-day-0.0.47-2026-12-26.json`.
- Live Chromium smoke **24/24 PASS** on installed package, axe 0, zero page/API errors, no horizontal overflow (`docs/operations/measurements/live-browser-0.0.47-2026-12-26.json`); archive `packages/digilegacy-0.0.47-linux-x86_64.tar.gz` (sha256 as listed in the sidecar `.sha256`, authoritative); clean-host drill **14/14 PASS** (`docs/operations/measurements/install-0.0.47-2026-12-26.json`).
- Link check evidence: `docs/operations/measurements/procedure-links-0.0.47-2026-12-26.json` — 18 unique URLs, 17 reachable, 1 HTTP 412 (NHC anti-bot; manual check required).

### Boundary

- Procedure cards remain official-entry indexes and order/material reminders, not legal advice or a national handbook; local windows may ask for different documents, especially for the 8 `source_cited` living/after-death cards.
- The family handoff page is still a bearer link without a second factor or per-family account; revoke immediately if forwarded. One write token still covers all writes; JSON backups still cannot be restored in one click (checkpoints do).
- Real-family pilots (3–5 households), Windows/macOS native packages, a hosted public demo URL, real SMTP/trigger multi-day runs, and manual screen-reader/elderly print testing remain external and are not claimed by 0.0.47.

## [0.0.46] - 2026-12-25

### Added

- **Official procedure path library (`/procedures`).** Eight high-frequency official paths live in `content/procedures/procedures.json`: death certificate & household cancellation, civil-affairs/funeral official channels, social insurance/medical/pension, housing fund, bank deposits, mobile carriers, WeChat/Alipay balances, and notary/legal help. Each card carries ordered steps, likely documents, where to go, official hotline, one or more official source links, provenance (`verified` / `source_cited`), checked date and region notes. The page has category filters (government / finance / platform / legal / funeral), a print button and a plain-language boundary banner.
- **Official-only funeral entry.** The civil-affairs/funeral card lists Chaozhou Funeral Parlor (0768-6701347, 24h), Chaozhou Civil Affairs Bureau (0768-2285361), 12345 and the complaint line, with official `chaozhou.gov.cn` sources and checked date. It explicitly states no commercial “one-stop” packages, no paid agents and no referral fees; it recommends official channels only.
- **Integrated into `/first-day` and the action sheet.** `/first-day` shows the top three procedure cards for the selected emergency (phone: mobile, WeChat/Alipay, bank; hospital: bank, social insurance, housing fund; first day: death certificate, funeral, social insurance) plus the remaining paths in a collapsible list, with a link to the full library. The downloaded First-Day Action Sheet now includes every procedure matching the scenario: acceptance with the hospital scenario produced a **13,896-byte** zero-script printable sheet, up from 7,854 bytes. Entry links added on the overview checkup card, `/first-day` header, `/quick-check` report, and dedicated route `/procedures`.
- **Tests and acceptance.** New `procedures.test.ts` (4 tests: complete/sourced metadata, scenario ordering, category filtering and provenance labels, official-only funeral/bank boundaries) and one more first-day sheet test; route accessibility gate now 19 cases; live smoke adds `/procedures` desktop and 390px mobile (24 routes). New `tools/visual/procedures.py` drives the installed 0.0.46 package: 8 cards, 6 filters, 14 HTTPS source links, 5 verified / 3 source-cited, funeral filter with hotline and official-only wording, finance filter, mobile 390/390 and zero console errors. Evidence `docs/operations/measurements/procedures-0.0.46-2026-12-25.json`, `first-day-0.0.46-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.46/`.

### Changed

- Version 0.0.46; contracts stay at 67 commands / 23 tools / 87 schemas / 21 error codes; schema v22 / 34 tables. Procedure catalog is static frontend data; no backend command or database change.
- Bundle budgets raised for the catalog and page: route 40 → 44 KB, JS gzip 178 → 190 KB, CSS 36 → 38 KB, total 214 → 228 KB (entry 131.97/134 KB unchanged). `tools/verify.sh` compiles `tools/visual/procedures.py`.
- Both READMEs gain the 0.0.46 screenshot table and feature bullet.

### Verified

- `./tools/verify.sh` exit 0: **242 Rust + 138 Web tests in 25 files**, fmt/clippy/typecheck/build clean; budgets OK (entry 131.97/134 KB, vendor 101.83/130 KB, max route 39.44/44 KB FirstDayView, JS gzip 185.07/190 KB, CSS 36.21/38 KB, total 221.28/228 KB).
- Real Chromium on the installed archive: `/procedures` shows 8 cards, 6 category filters, **14 HTTPS official source links**, 5 cards marked `已核对官方来源`, 3 `已标注来源，待逐项核实`; filtering to 身后事 yields the single funeral card with 0768-6701347, official-only wording and `chaozhou.gov.cn` sources; 390px scrollWidth = 390; zero console errors.
- `/first-day` on the same installed archive: phone scenario shows mobile / WeChat-Alipay / bank procedure cards; first-day scenario shows death certificate / funeral / social insurance top three plus 5 more; downloaded **13,896-byte** sheet contains official procedure paths, no commercial wording, 0 `<script>` tags and print CSS.
- Live Chromium smoke **24/24 PASS** on the installed package (adds `/procedures` desktop and mobile), axe 0 violations, zero page/API errors and no horizontal overflow (`docs/operations/measurements/live-browser-0.0.46-2026-12-25.json`).
- Archive: `packages/digilegacy-0.0.46-linux-x86_64.tar.gz` (sha256 `6e4c50967c45733e78365a9919c1c2dfcd7133c4f514600ddcf475e4b55b7a02`; sidecar `.sha256` authoritative); clean-host drill **14/14 PASS** (`docs/operations/measurements/install-0.0.46-2026-12-25.json`).

### Boundary

- Procedure cards are official-entry indexes and document/order reminders, not legal advice, official promises or a full national guide. Local windows may require different materials; the region note on each card says so.
- Verification status is per card: `verified` means the linked official page was checked on 2026-12-26 for the cited points (some regional rules, such as Chaozhou housing fund/funeral contacts, apply locally); `source_cited` means official rules/portals or public official statements are linked but local materials were not item-by-item confirmed.
- Funeral content stays strictly official-channel-only; there is no commercial “one-stop” marketplace, pricing or referral. Real-family pilot, Windows/macOS packaging and a hosted public demo remain out of scope for 0.0.46.

## [0.0.45] - 2026-12-25

### Added

- **First-day action path (`/first-day`).** A lazy route reads the real workspace plan, active assets and the policy library (paged read-only calls), then deterministically orders the first day for three emergencies: **联系不上爸妈 / Can't reach parents**, **爸爸住院急用钱 / A parent is hospitalized**, and **家人离世第一天 / First day after a death**. It shows who to call first, four live counts (reachable contacts, active assets, missing credential locations, matched policy paths), five highest-priority assets with beneficiary and credential location, remaining assets in a collapsible list, and five concrete steps for today. Entry links appear on the empty-overview welcome card, the overview checkup card, and the `/quick-check` report.
- **Platform path preview with provenance.** Each prioritized asset is matched to the policy library by exact platform name first and then a small keyword table (WeChat/WeChat Pay by asset kind, Alipay, housing fund, social insurance, medical insurance, domains, blogs, iCloud/Apple ID, QQ, GitHub, Baidu Netdisk and Aliyun Drive). Matched cards show required-document/rule text, process clue, provenance pill (`未核实，以官方为准` by default) and an official link only when it starts with `http(s)://`. Unmatched platforms say there is no matching entry instead of borrowing another platform's paperwork.
- **Zero-script First-Day Action Sheet.** "下载第一天行动单" builds a self-contained printable HTML (about 7.9 KB in acceptance) in the browser with holder, scenario, contacts, ordered assets, policy notes and today's steps; user text and URLs are escaped/sanitized. File name follows `digilegacy-first-day-<scenario>-YYYY-MM-DD.html`.
- **Tests and acceptance evidence.** New `firstDay.test.ts` covers scenario ordering, policy matching/no-guessing, gaps, top-five split, HTML escaping, URL sanitization and file naming; route accessibility gate covers `/first-day` (18 cases); live smoke adds first-day desktop and 390px mobile (22 routes). New `tools/visual/first_day.py` drives the installed 0.0.45 archive through demo load, `/first-day`, three scenario switches, policy provenance, offline sheet download and 390px layout. Evidence `docs/operations/measurements/first-day-0.0.45-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.45/`.

### Changed

- Version 0.0.45; contracts stay at 67 commands / 23 tools / 87 schemas / 21 error codes; schema v22 / 34 tables. Route copy lives in `content/i18n/first-day/{zh-CN,en-US}.json` and loads only with the lazy route chunk.
- Bundle budgets raised for the new lazy route and entry links: entry 132 → 134 KB, route 28 → 40 KB, JS gzip 166 → 178 KB, CSS 34 → 36 KB, total 200 → 214 KB. `tools/verify.sh` compiles `tools/visual/first_day.py`.
- Both READMEs gain the 0.0.45 screenshot table and feature bullet.

### Verified

- `./tools/verify.sh` exit 0: **242 Rust + 132 Web tests in 24 files**, fmt/clippy/typecheck/build clean; budgets OK (entry 131.51/134 KB, vendor 101.83/130 KB, max route 34.22/40 KB FirstDayView, JS gzip 176.07/178 KB, CSS 34.78/36 KB, total 210.85/214 KB).
- Real API + Chromium first-day flow on the installed archive: 3 scenarios, default active `联系不上爸妈`; 2 contacts (primary 林晓梅); counts `2 / 6 / 0 / 5`; hospital scenario puts `定期存款` first with `书房保险柜 · 存单夹`, policy card `中国银行 / 未核实，以官方为准 / 材料 / 口径 / 官方来源`, `查看其余 1 项资产`, 5 today steps; first-day scenario puts `社保与公积金记录` first; family mailbox (no policy row) shows the honest unmatched notice; downloaded **7,854-byte** first-day sheet with 0 `<script>` tags, print CSS and boundary notice; 390px scrollWidth = 390; zero console errors.
- Live Chromium smoke **22/22 PASS** on the installed package (adds first-day desktop/mobile), axe 0 violations, zero page/API errors and no horizontal overflow (`docs/operations/measurements/live-browser-0.0.45-2026-12-25.json`).
- Archive: `packages/digilegacy-0.0.45-linux-x86_64.tar.gz` (sha256 `61d65ea520221720c2fa31d8cbfc9fc205c1fe842e0acedee6bfa28cf4ca4ef1`; sidecar `.sha256` authoritative); clean-host drill **14/14 PASS** (`docs/operations/measurements/install-0.0.45-2026-12-25.json`).

### Boundary

- The first-day page is a read-only composition of existing records and the policy library; it adds no new command or stored data and changes nothing.
- Policy entries remain unverified by default and are shown with their provenance; the path is a prompt for calling official support, not a guarantee of required documents or eligibility. Keyword matches are best-effort and unmatched platforms are reported honestly.
- The Action Sheet is Chinese-first like the other offline family packs; policy library coverage varies by platform and may not match custom asset names.
- No real-family pilot, Windows/macOS package or hosted public demo is added in 0.0.45.

## [0.0.44] - 2026-12-25

### Added

- **Scenario-based family emergency drill.** The existing six-question family drill now opens with four scenarios: **联系不上爸妈 / Can't reach parents** (`phone_unreachable`), **爸爸住院急用钱 / A parent is hospitalized** (`hospital`), **家人离世第一天 / First day after a death** (`first_day`), and **常规演练 / General drill** (`general`). Each scenario shows a three-task mission under the existing stopwatch before the same six independent-walkthrough checks. Copy is bilingual in `content/i18n/{zh-CN,en-US}/ui.json`.
- **Scenario in history and audit.** `drill.record` accepts optional `scenario` (default `general`) and `DrillRun` returns it; history shows a scenario pill and the `drill.record` audit entry includes `scenario=…`. Selecting a scenario is a rehearsal prompt, not a legal or medical playbook.
- **Backward-compatible storage.** New drill rows store `{scenario, checks}` in the existing `checks_json` column; old bare-array rows read back as `general`. No database migration: schema stays v22 / 34 tables.
- **Acceptance script and evidence.** `tools/visual/drill_scenario.py` drives the installed 0.0.44 package in real Chromium: four scenarios, hospital mission, five "能" + one "不能", saved partial result, history pill, reload persistence, API `scenario=hospital`, 390px layout and zero console errors. Evidence `docs/operations/measurements/drill-scenario-0.0.44-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.44/`.

### Changed

- Version 0.0.44; contracts stay at 67 commands / 23 tools / 87 schemas / 21 error codes; schema v22 / 34 tables. `drill.record.input.json` gains optional `scenario` enum; `drill.output.json` returns it; OpenAPI, mock and TS types regenerated.
- Bundle budgets raised for scenario cards, mission copy and bilingual strings: entry 130 → 132 KB, JS gzip 163 → 166 KB, CSS 33 → 34 KB, total 196 → 200 KB.
- `tools/verify.sh` also compiles `tools/visual/drill_scenario.py`; both READMEs gain the 0.0.44 screenshot table and feature bullet.

### Verified

- `./tools/verify.sh` exit 0: **242 Rust + 125 Web tests in 23 files**, fmt/clippy/typecheck/build clean; budgets OK (entry 130.88/132 KB, vendor 101.83/130 KB, max route 25.98/28 KB QuickCheckView, JS gzip 164.02/166 KB, CSS 32.99/34 KB, total 197.02/200 KB).
- Real API + Chromium scenario drill on the installed archive: 4 scenarios, default active `联系不上爸妈`, hospital mission 3 tasks; saved **部分走通** with 1 blocker and pill `爸爸住院急用钱`; reload keeps scenario/blocker; API returns `scenario=hospital`, `result=partial`, `blockerCount=1`, 6 checks; 390px scrollWidth = 390; zero console errors.
- Live Chromium smoke **20/20 PASS** on the installed package, axe 0 violations, zero page/API errors and no horizontal overflow (`docs/operations/measurements/live-browser-0.0.44-2026-12-25.json`).
- Archive: `packages/digilegacy-0.0.44-linux-x86_64.tar.gz` (sha256 `992479737eedecec5b1b28e9c2ab58f7e9298cab3186e657a8be3877fecb23b8`; sidecar `.sha256` authoritative); clean-host drill **14/14 PASS** (`docs/operations/measurements/install-0.0.44-2026-12-25.json`).

### Boundary

- Scenario task cards are short rehearsal prompts for a family exercise; they do not replace platform-specific procedures, legal advice or the deeper handoff checkup and offline pack.
- Scenario values are stored in the opaque `checks_json` column rather than a new column, so they are audit-visible in the API but not queryable with SQL JSON operators in 0.0.44.
- Scenario drill copy is bilingual, but the rest of the family drill remains Chinese-first like the surrounding deliverables page.

## [0.0.43] - 2026-12-25

### Added

- **2-minute family handoff checkup (`/quick-check`).** Eight China-family questions (holder, first contact, phone/WeChat/Alipay, deposits/social insurance, photos/chat/cloud, credential location, family division, drill) feed deterministic scoring out of 100. The report shows grade, three riskiest gaps, three actions for today, an asset map and a one-line summary. It needs no account or token and never asks for passwords. Entry points: primary CTA on the empty-overview welcome card and a checkup link for existing workspaces.
- **First-Day Action Pack (browser-only).** A zero-script, self-contained printable HTML (about 6.6 KB) is built in the browser from the eight answers: five first-day steps, top gaps, today's actions, contact/credential guidance, asset map and explicit "not a will / no passwords" boundary. Anonymous visitors can download it without logging in or connecting a write token.
- **One-click save into the plan and full offline pack.** On an empty workspace with a write token, the wizard saves the holder name, primary executor, and up to three category assets (phone/WeChat/Alipay, finance/social insurance, photos/chat/cloud), then exports the existing `handoff` offline pack and downloads it. Existing workspaces are never overwritten: the wizard reports a clear notice and offers the first-day download instead. Inputs are trimmed; user text is HTML-escaped in the client-side pack; mobile 390px layout has no horizontal overflow.
- **Tests and visual evidence.** Rust 241 unchanged; Web 120 → 125 tests in 23 files (quick-check model/HTML tests plus a new route axe case). New `tools/visual/quick_check.py` drives the real API + Chromium through anonymous download, authenticated report, local pack, saved full pack, asset verification and mobile; evidence `docs/operations/measurements/quick-check-0.0.43-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.43/`.

### Changed

- Version 0.0.43; contracts stay at 67 commands / 23 tools / 87 schemas / 21 error codes; schema v22 / 34 tables unchanged.
- Bundle budgets raised for the new lazy route and entry CTA: entry 128 → 130 KB, route 26 → 28 KB, JS gzip 152 → 163 KB, CSS gzip 32 → 33 KB, total 183 → 196 KB. `tools/visual/live_smoke.py` adds quick-check desktop/mobile routes.
- Both READMEs gain the 0.0.43 screenshots and feature bullet; verification docs record the new flow and evidence.

### Verified

- `./tools/verify.sh` exit 0: **241 Rust + 125 Web tests in 23 files**, fmt/clippy/typecheck/build clean; budgets OK (entry 127.20/130 KB, vendor 101.83/130 KB, max route 25.98/28 KB QuickCheckView, JS gzip 162.32/163 KB, CSS 32.79/33 KB, total 195.11/196 KB).
- Real API + Chromium quick-check (`tools/visual/quick_check.py`): anonymous visitor completes 8 questions and downloads a **6,595-byte** first-day pack with 0 script tags; authenticated empty workspace reports **63 / 基本稳妥**, 3 gaps, 3 today actions, downloads **6,639-byte** first-day pack and **14,790-byte** full offline pack, saves three category assets, 390px scrollWidth = 390, zero console errors.
- Live Chromium smoke **20/20 PASS** (adds quick-check desktop and 390px mobile), axe 0 violations, zero page/API errors and no horizontal overflow (`docs/operations/measurements/live-browser-0.0.43-2026-12-25.json`).
- Archive: `packages/digilegacy-0.0.43-linux-x86_64.tar.gz` (sha256 `a73526cf827a12ef01e7ca9a6b8349b8369dc9782550e730ec95449a3e3c7a78`; sidecar `.sha256` authoritative); clean-host drill **14/14 PASS** (`docs/operations/measurements/install-0.0.43-2026-12-25.json`). Quick-check browser run also passes against the installed package.

### Boundary

- The quick check is a short self-assessment, not a legal, financial or clinical assessment; the full checkup and offline pack remain the deeper paths.
- Saving is intentionally allowed only on an empty workspace (no assets or heirs); existing workspaces are not merged or overwritten.
- The checkup wizard and first-day pack copy are Chinese-first in 0.0.43; route title labels are bilingual.
- The saved category assets are placeholders from eight answers, not a complete inventory; credential locations remain intentionally empty so the main checkup still flags them for follow-up.

## [0.0.42] - 2026-12-25

### Added

- **Same-origin Web console in the API server.** `digilegacy-server` now serves the built SPA from the same port as `/api` (`DIGILEGACY_WEB_DIR`, else installed `<prefix>/web`, else `web/dist`). Local installs open `http://127.0.0.1:8787/` without nginx. Unknown `/api/*` and `/family/*` keep their existing contracts; extensionless GETs fall back to `index.html`; `/assets/*` gets long-lived immutable cache headers and missing files return 404. Paths containing `..`, `.`, `%` or `\\` are rejected, canonicalization blocks symlink escapes, and non-GET/HEAD returns 405.
- **Local quick-start sign-in link.** `packaging/start.sh` prints the Web URL plus `#token=<write token>` (and opens it with `xdg-open` on desktop sessions; `--no-open` disables that). Calling start while already running also prints the link. The token stays in `sessionStorage`; a tiny `bootstrapToken` module runs before Vue Router reads the location so the fragment is removed from the address bar and route resolution is not affected.
- **First-run guidance.** The empty-workspace welcome card adds a "从空白开始：登记第一项资产" action. If the browser has no write token, it shows a plain-language hint and a link to Settings → Security & data, and a failed demo action maps `AUTH_REQUIRED` to the same friendly message instead of exposing the raw Authorization error.

### Changed

- **Packaging and install docs.** Release quick-start instructions now use `install.sh` + `digilegacy-start` + the printed local link. `packaging/README.md`, both install docs and both runbooks describe same-origin Web hosting and `DIGILEGACY_WEB_DIR`; the stale `schemaVersion: 19 / 32 tables` references are corrected to **v22 / 34 tables**. `tools/package/clean_drill.py` now verifies the rendered console, SPA fallback, hashed asset, missing-asset 404, start script's local link and an authenticated `demo.load` over HTTP; `tools/verify.sh` also compiles `tools/visual/quick_start.py`.
- **Version and budgets.** Workspace/Web versions move to 0.0.42; contracts stay at 67 commands / 23 tools / 87 schemas / 21 error codes and schema v22 / 34 tables. Bundle budget: JS gzip 151 → 152 KB, total 182 → 183 KB; entry 126.55/128 KB, max route 24.63/26 KB (OverviewView), CSS 31.06/32 KB.

### Verified

- `./tools/verify.sh` exit 0: **241 Rust + 120 Web tests in 22 files**, fmt/clippy/typecheck/build clean, budget OK (entry 126.55/128 KB, vendor 101.83/130 KB, route max 24.63/26 KB, JS gzip 151.22/152 KB, CSS gzip 31.06/32 KB, total 182.29/183 KB).
- Real API + Chromium quick-start (`tools/visual/quick_start.py`): a bare visit shows the friendly no-token hint and a friendly demo error; opening `/#token=…` stores the token in `sessionStorage`, removes `token=` from the URL (`/overview`), shows the blank-start action, and loads the sample family at checkup **81** with zero console errors. Evidence: `docs/operations/measurements/quick-start-0.0.42-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.42/`.
- Unit coverage: server test for same-origin SPA/assets/traversal/404 contract; Web tests for fragment/query token consumption, address-bar cleanup and no-op behavior.
- Archive: `packages/digilegacy-0.0.42-linux-x86_64.tar.gz` (sha256 `cd8abad0a458a1c16ef4e348ac7dacad4df40930be28ea2a1133cbd7012e2e46`; sidecar `.sha256` authoritative). Clean-host drill **14/14 PASS** — includes same-origin Web, SPA fallback, hashed asset, missing-asset 404, local sign-in link and authenticated demo load; evidence: `docs/operations/measurements/install-0.0.42-2026-12-25.json`. Installed-package quick-start browser run also passes against port 8791.

### Boundary

- Local quick-start still targets Linux x86_64 release archives; no Windows/macOS native package or hosted public demo is added in 0.0.42.
- The printed local link contains the write token in the URL fragment. The fragment is not sent to the server and is removed from the address bar immediately, but it briefly appears in the terminal/browser; only use it on a trusted machine and never forward it. Public deployments should keep using nginx/TLS and a secret token.
- Static hosting serves one Web root; there is no multi-tenant hosting or per-user login added.

## [0.0.41] - 2026-12-25

### Added

- **Offline family handoff pack.** `deliver.export` accepts a fifth kind, `handoff`, which writes one self-contained, zero-script HTML file (`digilegacy-handoff-<timestamp>.html`, about 18 KB) containing the holder, asset mix, heir contacts, boundary notice, all four deliverables and print CSS. The pack is built by a separate `handoff_offline_page` path so its copy is honest about being a static snapshot: "离线副本", does not expire or auto-update when the holder edits or revokes, and should be kept only by trusted family. The online `/family/<token>` page keeps its existing revocable-link wording. It works without a released trigger link.
- **Fifth card on the Deliverables page.** The console shows "离线家庭交接包" as a full-width card that generates and downloads the pack through the existing job pipeline. `contracts/schemas/export.input.json` adds `handoff` to the `kind` enum, OpenAPI is refreshed, and bilingual copy is added (`deliverables.kind.handoff`, `deliverables.kind.handoff.desc`, plus the page description now says "所有文件" instead of "四份文件").
- **Acceptance script and evidence.** `tools/visual/offline_pack.py` drives the real API + Chromium flow on a fresh instance: load sample family → Deliverables → generate → download → open via `file://` → check content, zero `<script>` tags, no local links and 390px layout. Evidence: `docs/operations/measurements/offline-pack-0.0.41-2026-12-25.json`.

### Changed

- **Version and release metadata.** Workspace and Web versions move to 0.0.41; contracts stay at 67 commands / 23 tools / 87 schemas / 21 error codes; schema v22 / 34 tables unchanged.
- **Docs and runbook.** Both READMEs gain the 0.0.41 offline-pack screenshots and delivery bullet; both runbooks document the `handoff` export kind and its static-snapshot boundary; verification docs record the new evidence. The competition materials (`01`–`04`) move to 0.0.41 and add a real-family pilot kit (`04-真实家庭试点工具包.md`).

### Verified

- `./tools/verify.sh` exit 0: **240 Rust + 117 Web** tests in 21 files, fmt/clippy/typecheck/build clean, budget OK (JS gzip 150.63/151 KB, CSS gzip 31.04/32 KB, total 181.67/182 KB).
- Real API + Chromium offline-pack flow: generated `digilegacy-handoff-20261225-063749.html` (18,414 bytes), contains 林建国 / 云端家庭照片 / 数字遗产报告 / 办理清单, 0 `<script>` tags, 0 localhost references, `@media print` present; opened via `file://` shows 2,973 characters of body content with holder and photo; 390px scrollWidth equals innerWidth 390; no page errors. Evidence: `docs/operations/measurements/offline-pack-0.0.41-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.41/`.
- Real Chromium route smoke **18/18 PASS**, zero axe violations, zero page/API errors, no horizontal overflow (`docs/operations/measurements/live-browser-0.0.41-2026-12-25.json`).
- Archive: `packages/digilegacy-0.0.41-linux-x86_64.tar.gz` (sha256 `6250e50b10c6f47522fe7f200ee29e4b03ad7d5da02488bd03a216167f332311`); sidecar `.sha256` is authoritative. Clean-host drill **12/12 PASS** (`docs/operations/measurements/install-0.0.41-2026-12-25.json`).

### Boundary

- The offline pack is a static snapshot: it does not update when records change and does not expire when a link is revoked; its notice says so. The live bearer link still depends on the instance being online.
- The offline pack is Chinese-only (it reuses the family page renderer); an English offline layout is not part of 0.0.41.
- Generating the pack requires an authenticated holder session; it is written to the export directory like other deliverables and is not encrypted at rest beyond the data directory's file-level protections.

## [0.0.40] - 2026-12-25

### Added

- **Deterministic handoff checkup.** New domain module `core/domains/src/checkup.rs` reads the holder profile, active assets with their platform names, heirs and drill runs, then scores readiness from 100: −25 per critical gap, −8 per warning, −3 per note. Grades are `handoff_ready` (≥85), `mostly_ready` (≥60) and `needs_work`. Findings cover a missing holder name, no assets, no heirs, an asset without a beneficiary, an asset without a credential location, an heir without an email and no drill run, each with severity, suggestion and whether the Agent can fix it. The report also carries asset/heir completeness, severity counts and up to five fix steps. New command `handoff.checkup` (`GET /api/v1/checkup`).
- **Sample-family demo mode.** New application module `core/application/src/demo.rs` driven by `app_settings` keys (`demo.mode=sample`, `demo.seeded_at`, `demo.triggered`). The sample seeds 林建国, two heirs (林晓梅 as primary executor with email, 林晓峰 without one) and six typical assets (household email, WeChat and chat history, cloud family photos without a beneficiary, fixed deposit, social security and housing fund record, personal domain and blog) with credential locations and an enabled DMS config. New commands: `demo.status` (`GET /api/v1/demo`), `demo.load`, `demo.reset` and `demo.trigger`. `demo.load` refuses to overwrite real records (`INVALID_ARGS`) and only seeds a blank instance or an existing demo; `demo.reset` works only in demo mode; `demo.trigger` writes four trigger events and a notification draft containing a real `/family/<token>` link inside one transaction and marks `demo.triggered`. No email is sent. `overview.modules` now reports the checkup Agent as ready.
- **Overview rebuilt around the checkup and demo flow.** The home view now opens with a sample-family banner (four-step progress track, reset, simulated trigger, open family page, copy link, trigger result and sandbox note) or a welcome card on an empty workspace. The main card is the handoff checkup: 100-point ring, grade, summary, asset/heir completeness, three severity bars, finding list with “Agent can fix” badges, and an inline approval panel showing the field-level diff with “Approve and apply” / “Not now”. Approving polls the run until the background resume finishes and refreshes the checkup (sample family: 81 → 89). The four-step readiness panel and the asset composition, family handoff readiness and drill cards remain below. Mobile finding rows become a two-column grid with actions on a second row; 390px has no horizontal overflow. About 55 new bilingual keys; both locales now carry 803 keys.
- **Interactive mock coverage and tests.** `web/src/platform/client.ts` mock overlay simulates demo status/load/reset/trigger, the checkup report (73 before approval, 81 after in mock) and the Agent run/approval round-trip. New `web/src/platform/demoMock.test.ts` walks from sample family to checkup approval and family handoff. Rust tests: `demo_flow_loads_checkup_trigger_and_family_page_then_resets`, `demo_load_refuses_to_overwrite_real_records` and `demo_checkup_fix_runs_through_agent_approval_and_updates_score`.
- **Reusable demo acceptance script.** `tools/visual/demo_flow.py` runs the real API + Chromium flow (welcome → sample load → checkup 81 → approval diff → 89 → simulated trigger → family page → 390px check), writes a measurement JSON and screenshots.

### Changed

- **Contracts and generated artifacts.** Commands 62 → 67, schemas 84 → 87; tools stay 23, error codes stay 21. Schema stays v22 / 34 tables (demo state and checkup use existing tables). New schemas `handoff.checkup.output.json`, `demo.status.output.json`, `demo.trigger.output.json`; `contracts/openapi.json` and generated Rust/TS code refreshed; `tools/arch-check.mjs` updated.
- **Docs and runbook.** Both READMEs gain the 0.0.40 screenshot table and feature bullets; both runbooks document `handoff.checkup` and demo mode (including the warning that `demo.load` clears 21 business tables while keeping the audit log); `docs/VERIFICATION.md` and its Chinese counterpart record the 0.0.40 evidence.
- **Bundle budget.** Overview route max 24 → 26 KB (OverviewView 24.21 KB), JS gzip 146 → 151 KB, CSS gzip 31 → 32 KB, total 178 → 182 KB.

### Verified

- `./tools/verify.sh` exit 0: **239 Rust + 117 Web** tests in 21 files, cargo fmt/clippy clean, typecheck clean, production build clean, budget OK (entry 127.51/128 KB, vendor 104.27/130 KB, route max 24.21/26 KB OverviewView, JS gzip 150.49/151 KB, CSS gzip 31.03/32 KB, total 181.52/182 KB); 67 commands / 23 tools / 87 schemas / 21 error codes.
- Real API + Chromium demo flow (`tools/visual/demo_flow.py`): welcome card → load sample → checkup 81 / 基本稳妥 → Agent fix raised for approval → field-level diff (beneficiary 林晓梅, contact xiaomei.lin@example.com) → approve → 89 / 交接就绪 → simulated trigger → `/family/<43-char token>` page contains 林建国 and 云端家庭照片 (body 2,931 chars) → 390px scrollWidth equals innerWidth 390. Evidence: `docs/operations/measurements/demo-flow-0.0.40-2026-12-25.json`; screenshots `docs/assets/screenshots/0.0.40/01-welcome.png` … `07-mobile.png`.
- Real Chromium route smoke **18/18 PASS**, zero axe violations, zero page/API errors, no horizontal overflow; `docs/operations/measurements/live-browser-0.0.40-2026-12-25.json`.
- Archive: `packages/digilegacy-0.0.40-linux-x86_64.tar.gz`; sidecar `.sha256` is authoritative and the archive carries `SHA256SUMS`. Clean-host drill **12/12 PASS**; evidence `docs/operations/measurements/install-0.0.40-2026-12-25.json`.

### Boundary

- Demo mode is a local sandbox for fresh or demo instances: `demo.load` clears 21 business tables and keeps the audit log; it must not be used on a production database. `demo.trigger` writes trigger events and a notification draft only; no email leaves the machine.
- The checkup is a deterministic readiness checklist, not a legal or financial assessment. The Agent fix covers only `assets.update` beneficiary/contact fields and always waits for human approval.
- Demo state is stored in `app_settings`; the 81 → 89 figures describe the sample family and can change if the scoring rules change.
- No real-family usability study has been run; policy entries remain `unverified` and legal templates remain drafts.

## [0.0.39] - 2026-12-25

### Added

- **Encrypted evidence attachments.** Any asset can now carry up to 20 files (2 MB each, 120-character name cap). Bytes are stored in the new `asset_attachments` SQLCipher table as field-encrypted Base64 (`enc:v2`, SHA-256 of the plaintext, MIME and size metadata), using the vault DEK or `DIGILEGACY_DB_KEY_FILE` / `DIGILEGACY_CONFIG_KEY_FILE` key. Without a configured key upload fails closed with `CONFIG_KEY_MISSING`. Attachments travel with the database and every checkpoint; deleting an asset cascades its rows. Four new commands: `assets.attachments.list` (`GET /api/v1/assets/{id}/attachments`), `assets.attachments.create` (`POST /api/v1/assets/{id}/attachments`, bearer token, body up to 4 MB), `assets.attachments.get` (`GET /api/v1/attachments/{id}`) and `assets.attachments.delete` (`DELETE /api/v1/attachments/{id}`, bearer token). Audit kinds: `asset.attachment.create`, `asset.attachment.download`, `asset.attachment.delete`. Path segments in file names are stripped.
- **Checkpoint management in the console and over HTTP.** The asset detail page gains a readable “凭证附件” card (count badge, file picker, size/time/MIME row, download and two-step delete, client-side 2 MB and 20-file guards, key-missing and token-missing copy). Settings → Security gains a “检查点与恢复” panel with three summary tiles (count, latest, storage used), a label field, create, verify, download-JSON and two-step restore actions, plus a restart-required banner that survives reloads via `pendingRestore` in the checkpoint list. Five commands: `security.checkpoint.list` (`GET /api/v1/checkpoints`), `.create` (`POST /api/v1/checkpoints`, bearer), `.verify` (`POST /api/v1/checkpoints/{id}/verify`), `.restore` (`POST /api/v1/checkpoints/{id}/restore`, bearer) and `.export` (`GET /api/v1/checkpoints/{id}/download`). Responses never expose server paths. `export` returns a JSON bundle (`fileName`, `manifest`, `databaseBase64`, `size`, `sha256`). `restore` verifies the checkpoint, writes `.restore-pending.json` beside the database and audits `backup.restore.schedule`; on the next `Application::from_env` start it verifies again, removes `-wal`/`-shm`, swaps the file in and audits `backup.restore`. The CLI `security checkpoint` / `security checkpoints` / `security verify` commands still run directly for cron and offline recovery.
- **Interactive mock overlay and tests.** `web/src/platform/client.ts` now simulates attachment create/list/get/delete and checkpoint create/verify/restore/export in mock mode so the UI can be exercised without a server. New tests: `attachments_roundtrip_encrypt_audit_and_require_key`, `checkpoint_commands_create_list_verify_export_and_schedule_restore`, `scheduled_restore_applies_on_next_open` and two Web mock-overlay tests.

### Changed

- **Schema and contracts.** Schema v22 / 34 tables adds `asset_attachments` with `ON DELETE CASCADE`. Commands 53 → 62, schemas 72 → 84, tools stay 23, error codes stay 21; health reports 62 contracts / v22 / 34 tables; `tools/arch-check.mjs` and `tools/package/clean_drill.py` expectations updated and generated Rust/TS/OpenAPI artifacts refreshed.
- **Checkpoint list carries pending state.** `security.checkpoint.list` returns `pendingRestore` (`null` or the queued restore target) so a page reload, or a second operator, sees the restart requirement.
- **Settings copy and audit filter.** The security “data and backup” hint now says checkpoints are managed below while migrations and diagnostics remain CLI/server operations; the audit kind filter includes attachment and backup kinds.
- **Runbook and READMEs.** `docs/operations/RUNBOOK.md` documents the HTTP/console checkpoint surface, the scheduled restore semantics and `.restore-pending.json`; both READMEs gain the 0.0.39 screenshots and feature bullets.
- **Bundle budget.** CSS gzip 29 → 31 KB and all gzip 175 → 178 KB for the attachment card and backup panel; JS gzip stays 146 KB, entry 128 KB, vendor 130 KB, route max 24 KB.

### Verified

- `./tools/verify.sh` exit 0: **236 Rust + 116 Web** tests in 20 files, cargo fmt/clippy clean, typecheck clean, production build clean, budget OK (entry 116.37/128 KB, vendor 101.83/130 KB, route max 23.01/24 KB SettingsView, JS gzip 145.36/146 KB, CSS gzip 29.82/31 KB, total 175.17/178 KB).
- Isolated real API E2E: unauthenticated attachment upload 401 `AUTH_REQUIRED`; encrypted upload/list/download/delete round-trip with 17-byte content; plaintext absent from the database file; checkpoint create/list/verify/export (486,060-byte database bundle); restore of a checkpoint taken before a second asset and attachment deletion, then server restart → the second asset is gone, the deleted attachment is back, `backup.restore` is in the audit chain, and a fresh list has `pendingRestore: null`; a second schedule surfaces `pendingRestore` with the target id and survives a fresh page load. Evidence: `docs/operations/measurements/backup-attachments-e2e-0.0.39-2026-12-25.json`.
- Real Chromium UI acceptance against the real API at 1280×1000 and 390×844: asset attachment upload via file input, download (filename and bytes match), two-step delete; checkpoint create, verify, export JSON download, two-step restore and restart banner; zero axe violations, zero page errors, no horizontal overflow on desktop or mobile. Screenshots: `docs/assets/screenshots/0.0.39/{asset-attachments,backup-panel,backup-restore-scheduled,asset-attachments-mobile,backup-panel-mobile}.png`.
- Real API + Chromium route smoke **18/18 PASS**, zero axe violations, zero page/API errors; `docs/operations/measurements/live-browser-0.0.39-2026-12-25.json`.
- Archive: `packages/digilegacy-0.0.39-linux-x86_64.tar.gz`; the sidecar `.sha256` is authoritative and the archive also carries `SHA256SUMS`. Clean-host drill **12/12 PASS**; evidence `docs/operations/measurements/install-0.0.39-2026-12-25.json`.

### Boundary

- Attachments are stored encrypted inside the SQLCipher database, not on disk as loose files; 2 MB per file and 20 per asset are hard caps, and large scanned documents should stay in their original vault.
- Checkpoint `export` produces a portable JSON archive; **importing that archive back is not implemented in 0.0.39**. Restore works from checkpoints that still exist in `<db dir>/checkpoints` on the same server.
- Restore from the console/API is queued for the next service start, not immediate, and does not merge data; anything written after the checkpoint is lost. Rolling back the audit log rolls back the audit rows created after the checkpoint too; the `backup.restore` row is written after the swap.
- Checkpoint/attachment write routes use the existing bearer token gate; unconfigured vault keys fail closed. No usability test with real families has been run for these screens yet.

## [0.0.38] - 2026-12-25

### Added

- **Shared visualization layer.** Seven dependency-free components now live in `web/src/shared/ui/` and are covered by seven unit tests: `ProgressRing` (SVG ring with a center value and clamp), `StatStrip` (semantic `<dl>` stat row), `BarList` (interactive horizontal bars with `aria-pressed` and selection events), `MeterBar`, `StackedBar`, `JourneyTrack` (done / active / warn / todo stages, optional router links) and `SparkBars` (compact native column chart with axis labels). Every chart carries a readable label and no chart library was added.
- **Asset list rebuilt around composition.** The assets page now calls `assetKinds` from the overview contract, draws a clickable composition `BarList` by asset type, keeps search and the status/type filters, shows “showing N items”, and replaces the table with two-column cards that keep status and kind badges. Creating an asset refreshes the composition bars in the same pass.
- **Planning page rebuilt around readiness.** The top panel pairs a `ProgressRing` with a three-stage `JourneyTrack` (holder, heirs, release chain; missing heir email warns in amber). Below it sit holder and heir cards, a trigger summary card, a four-step release-flow `JourneyTrack` ending at deliverables, and metadata tiles. The edit and heir forms keep their existing controls and wording.
- **Policy library rebuilt around trust.** A new overview panel shows loaded count, total in the library and category count, plus a four-segment provenance `StackedBar` explicitly labelled “N currently loaded under the filter” instead of pretending the filtered rows are the entire library. The candidate review panel only renders when pending candidates actually exist. The list becomes selectable cards and the detail pane gets larger type.
- **Automation page rebuilt around usage.** Four `StatStrip` blocks cover running, waiting for approval, failed and token usage. Recent runs gain a run-state `StackedBar` and become card buttons. The usage sidebar draws 14-day `SparkBars` and a per-model `BarList`. “Token usage” replaces raw tokens jargon.
- **Readability pass on the rest of the console.** Base body type moves from 14 px to 15 px with 1.6 line height; page headers, section cards, buttons, metric cards and status pills are larger. Internal eyebrow codes everywhere (`assetDetail`, `assets.discover`, `automation.approvals`, `runs`, `automation.tools`, `notfound`, `settings`) moved to localized i18n keys. Assets discover, asset detail, approvals, tools, run start, run detail, settings and the local-models / harness panels all get larger type, taller inputs and looser spacing.

### Changed

- **Mocks and contracts.** `contracts/mocks.json` gains `agent.usage.summary` (14 days from 2026-11-07 to 2026-11-20, 56,500 tokens, 6 plans, 3 runs, 6 priced records, two models) and `policies.candidates.list` (empty items, last sync at 2026-11-20T09:00:00+08:00, status ok); generated mock and OpenAPI files are regenerated. Schema stays at v21 / 33 tables, 53 commands / 23 tools / 72 schemas / 21 error codes.
- **Bundle budget.** The Web budget is raised deliberately to entry 128 KB, vendor 130 KB, route max 24 KB, JS gzip 146 KB, CSS gzip 29 KB, total 175 KB to pay for the shared visualization layer and the four rebuilt pages. Production build lands at entry 109.07 KB, vendor 101.83 KB, route max 22.49 KB (SettingsView), JS gzip 139.08 KB, CSS gzip 28.37 KB, total 167.45 KB.

### Verified

- `./tools/verify.sh` exit 0: **233 Rust + 114 Web** tests in 19 files (107 prior + 7 new visualization tests), typecheck clean, production build clean, budget OK.
- Mock preview at 1440×1000 and 390×844 checked for horizontal overflow and page errors; screenshots for assets, planning, policies and automation are saved under `docs/assets/screenshots/0.0.38/`. Real API + Chromium smoke passed **18/18** routes with 0 axe violations, 0 page errors, 0 API errors and no horizontal overflow (`docs/operations/measurements/live-browser-0.0.38-2026-12-25.json`).
- Visual regression baseline refreshed (9 shots, `.webp`).
- Archive: `packages/digilegacy-0.0.38-linux-x86_64.tar.gz` (sha256 `557125a2d6f42ea4a2f99863fc6f28f72f42dc08c028dcbc56748aa9abd63a87`); the sidecar `.sha256` is authoritative and the archive carries `SHA256SUMS`. Clean-host drill **12/12 PASS**; evidence `docs/operations/measurements/install-0.0.38-2026-12-25.json`.

### Boundary

- This is a presentation and component pass. Business logic, persistence, API routes, security posture and the release chain behaviour are unchanged.
- `MeterBar` ships with tests but is not yet used by a page.
- The bare-number data shown in overview-style charts summarizes recorded records only; it is not a legal or financial assessment.
- No usability test with real families has been run yet.

## [0.0.37] - 2026-12-25

### Changed

- **Overview answers “where am I?” at a glance.** The page now opens with an SVG progress ring (maturity score 0–100%), a plain-language next sentence, and a four-stage track (profile, heirs, assets, trigger) whose tiles show done / to-do state and warn in amber when an heir has no email. Three visual cards replace walls of text: asset composition as horizontal bars by type, handoff readiness as a four-segment meter with a two-column checklist, and drill pass rate as a meter with the latest run time. “Next steps” keeps pointing only at real blockers, and recent activity translates raw audit wording (`drill.record · …`, `handoff.access`, `deliver.export`) into readable sentences; consecutive identical updates collapse into one row with a `×N` count.
- **Deliverables page is calmer.** The four deliverables are now a two-column grid with a large icon, index, 23 px title, one plain-language line and status pill; generation controls are unchanged. Internal codes (`DOM-07`, `DOM-08`, “API-first … deliver.export”) are gone from eyebrows and notes. The handoff section shows a readiness headline with a four-segment meter and four numbered tiles (each with a “go fix” link), a green live banner once released, the latest link as a card with a large visit counter and the existing second-confirm revoke. The drill section gains a stats strip (runs, independent passes, pass rate) and larger type.
- **Family handoff page reads like a guide, not a dump.** The read-only page now has a hero with four stats (active assets, heir contacts, four deliverables, trigger time), an eight-anchor table of contents, numbered sections, horizontal asset-composition bars, four deliverable anchor cards, responsive rules down to 390 px, and print rules that hide navigation and start each deliverable on a new page. Security posture is unchanged: no script, same CSP and headers, no secrets. The shared deliverable renderers now print localized asset categories and the executor label (Chinese `文件与资料` / `不动产` / `执行人` instead of `file` / `real_estate` / `executor`; English equivalents for `en-US`).
- **Contracts and data.** `app.overview` now returns `profileReady` and `assetKinds` (`[{ kind, count }]`, active assets grouped by category, largest first). Schema stays at v21 / 33 tables; mocks and generated artifacts are refreshed.

### Fixed

- Overview and handoff stage buttons no longer override their visible text with an `aria-label`, fixing a `label-content-name-mismatch` axe violation.
- Family page mobile stat layout no longer leaves a lone tile next to a full-width row; the third and fourth stats span the row cleanly.
- Deliverable HTML no longer leaks raw database enum values (`file`, `real_estate`, `subscription`, `executor`) into the Chinese family page.
- Release packaging no longer embeds any `install-*.json` drill evidence from an earlier archive, so a rebuilt archive can never cite a different SHA; the clean-host drill is recorded after the archive is produced.

### Verified

- `./tools/verify.sh` exit 0: **233 Rust + 107 Web** tests; **53 commands / 23 tools / 72 schemas / 21 error codes**; schema **v21 / 33 tables**.
- Web build: entry 104.77/105 KB, route max 22.48/24 KB (SettingsView; OverviewView 12.32), JS gzip 133.35/134 KB, CSS 24.85/25 KB, total 158.19/159 KB. The budget was raised deliberately from 99/128/23.5/152 KB for this visual pass (≈6 KB JS gzip for the ring, charts, meters, icons and extra copy).
- Isolated real API + Chromium: 34/34 checks — overview at 75% with amber heir warning, 6 asset bars (7 assets, accounts merged), 2/4 handoff meter; deliverables cards and no internal codes; 390 px no horizontal overflow; trigger to stage 4; final notice carries a `/family/<43-char token>` URL; released handoff card with visit count; family page 200 with 4 stats, 6 kind bars, 8-anchor TOC, 4 deliverable cards, no script tags, axe clean; visits counted; mobile hero and asset bars. Evidence: `docs/operations/measurements/redesign-e2e-0.0.37-2026-12-25.json`; screenshots in `docs/assets/screenshots/0.0.37/`.
- Real Chromium smoke: 18/18 routes, zero axe violations, zero page/API errors, no horizontal overflow. Evidence: `docs/operations/measurements/live-browser-0.0.37-2026-12-25.json`.
- Visual regression baseline refreshed (9 shots) and reviewed for overview light/dark/mobile and deliverables; all within the pixel budget.
- Archive: `packages/digilegacy-0.0.37-linux-x86_64.tar.gz`; the sidecar `.sha256` is authoritative and the archive carries `SHA256SUMS`. Clean-host drill 12/12 PASS; evidence `docs/operations/measurements/install-0.0.37-2026-12-25.json`.

### Boundary

- This is a presentation and readability pass over overview, deliverables and the family page, not the whole console; assets, planning, policies, automation and settings keep their existing layout.
- The overview summarizes recorded data; it is not a legal or financial assessment, and the amber heir warning only means “no email recorded”.
- The bundle grew by design. No new fonts or chart libraries were added: the ring, bars and meters are plain SVG/CSS.
- 0.0.37 has been checked by automated browser and accessibility runs, not yet by a usability test with real families.

## [0.0.36] - 2026-12-25

### Added

- **Family handoff page (DOM-08).** When the release chain enters final delivery, the final notice now carries a read-only link (`/family/<token>`) that a family member can open without an account. It shows the holder name, the asset count and trigger time, a plain notice of what the page cannot do, heir contacts (name, relation, role, phone, email, personal note), and all four deliverables rendered from the same records as the console: report, checklist, legal templates and family toolkit. No password, private key or recovery code is ever included; empty fields are shown as a dash, never guessed.
- **One link per trigger, closable at any time.** The token is 256 bits of randomness and only its SHA-256 hash is stored. Issuing is idempotent per trigger event. A check-in revokes every active link in the same transaction; the owner can also revoke all links from the deliverables page after a second confirmation. Every open records `handoff.access` (link id and running count, never the token) and revoke records `deliver.handoff.revoke`.
- **Hostile-by-default page.** The page ships no script and is served with `Cache-Control: no-store`, `Referrer-Policy: no-referrer`, `X-Robots-Tag: noindex, nofollow`, `X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff` and a `default-src 'none'` CSP. Before final delivery the link returns 409, a locked vault returns 423, and unknown, malformed or revoked tokens all return the same “领取链接无效或已撤销” 404 page without naming the holder. Print styles keep it usable on paper; tables scroll horizontally on a phone instead of wrapping character by character.
- **Readiness checklist in the console.** The deliverables page has a “家人领取页” section that says whether final delivery has started and, if not, lists the four prerequisites with a link to where each is fixed: DMS enabled, at least one heir with an email, a notification channel, and `DIGILEGACY_PUBLIC_URL`. After trigger it lists the latest links with access counts, last-used time and state.
- **Next-step hints that point at real blockers.** Overview now warns when heirs have no email or the DMS trigger is off before suggesting a check-in. An incomplete-family-drill row in history links straight to `/planning`.
- **Contracts and schema.** `deliver.handoff.list` (read, HTTP `GET /api/v1/handoff`) and `deliver.handoff.revoke` (write, approval boundary, audit on, HTTP `POST /api/v1/handoff/revoke`), available via CLI and HTTP and not exposed as MCP tools. Schema v21 adds `handoff_links`, taking the table count to 33. `app.overview` gains `triggerEnabled` and `heirsMissingEmail`.
- **Deployment support.** `install.sh --public-url`, the nginx sample and the Vite dev proxy route `/family/` to the API; the installer README and both READMEs explain that without `DIGILEGACY_PUBLIC_URL` the notice only contains a relative path.

### Fixed

- The final trigger notice no longer sends family members to a console they cannot sign in to.
- Overview’s “next steps” no longer recommends a quarterly check-in when the trigger is disabled or an heir is unreachable for lack of an email.
- An incomplete drill in history now tells the user what is missing and links to the planning page.

### Verified

- `./tools/verify.sh` exit 0: **233 Rust + 107 Web** tests; **53 commands / 23 tools / 72 schemas / 21 error codes**; schema **v21 / 33 tables**.
- Web build: entry 98.04/99 KB, vendor 101.41/130 KB, route max 22.48/24 KB (SettingsView; DeliverablesView 16.41); JS gzip **127.99/128 KB**, CSS **23.30/23.5 KB**, total **151.29/152 KB**.
- Isolated live API + Chromium (upgrading a v20/32-table database in place): 29/29 checks — pending overview next steps, readiness checklist, trigger to stage 4, notice containing a full `/family/<token>` URL, family page 200 with every security header and no script, desktop and 390px layouts without overflow, access count, second-confirm revoke, revoked link 404 without the holder’s name, same 404 for unknown and malformed tokens, audit rows without the raw token. Evidence: `docs/operations/measurements/handoff-e2e-0.0.36-2026-12-25.json`; screenshots in `docs/assets/screenshots/0.0.36/`.
- Real Chromium smoke: 18/18 routes, zero axe violations, zero page/API errors, no horizontal overflow. Evidence: `docs/operations/measurements/live-browser-0.0.36-2026-12-25.json`.
- Archive: `packages/digilegacy-0.0.36-linux-x86_64.tar.gz`; the sidecar `.sha256` is authoritative and the archive carries `SHA256SUMS`. Clean-host drill 12/12 PASS; evidence `docs/operations/measurements/install-0.0.36-2026-12-25.json`.

### Boundary

- The page lives on the self-hosted instance. If that machine is off, offline or unreachable, family members cannot open it until it is back; DigiLegacy does not send the deliverables as attachments or host them elsewhere.
- The link is a bearer link: anyone who receives the forwarded URL can read the page until it is revoked or a check-in closes it. There is no family account system.
- The 152 platform policies are still `unverified` and are not an official legal position; the page repeats that warning at the top.
- The page cannot confirm that a record is current, complete, or legally valid. It has not yet been tested with a real family outside the project.

## [0.0.35] - 2026-12-25

### Added

- **Family readiness drill (DOM-07).** The Deliverables page now has a “家人演练” section (English UI: “Family drill”) with six fixed checks answered from the family's point of view: find the package, understand the steps, materials ready, reach the heir or executor, know where to ask for help, and finish independently. Every check takes yes/no plus optional blockers and suggestions.
- **Server-derived outcome and context.** The server derives `passed`, `partial` or `blocked` from the answers and stores the active platform count, blocker count, duration, locale, and whether the plan was complete at drill time (profile name, at least one heir, at least one active asset, and a configured DMS trigger).
- **Drill history and comparison.** A saved drill appears in history immediately. With two or more runs, the section compares the latest run with the previous one (“2 fewer blockers” / more / same) and marks runs recorded while the plan was incomplete.
- **Overview drill strip.** The overview shows total drills, independent passes and the latest drill time, links straight to `#drill`, and adds a “next step” hint when no drill has ever been recorded.
- **Contracts.** `drills.list` (read, HTTP `GET /api/v1/drills`) and `drills.record` (write, approval boundary, audited as `drill.record`, HTTP `POST /api/v1/drills`); both are available through CLI `invoke` and deliberately not exposed as MCP tools.
- **Schema v20.** The never-used v1 stub table `drill_runs` (scenario / score / findings_json) is replaced by a real `drill_runs` table. Upgrading drops only that stub and keeps every other row; table count stays 32.

### Verified

- `./tools/verify.sh` exit 0: **219 Rust + 102 Web** tests; **51 commands / 23 tools / 70 schemas / 21 error codes**; schema **v20 / 32 tables**.
- Web build: entry 92.26/95 KB, vendor 101.41/130 KB, route max 22.48/24 KB; JS gzip **124.82/128 KB**, CSS **22.95/23 KB**, total **147.77/151 KB**. The budget file was raised deliberately for this feature and documents why.
- Isolated live API and Chromium: six-check submit gate, partial run (2 blockers, 2 platforms), passed run, “2 fewer blockers”, overview strip, 390px layout, 401 on missing write token, 400 `INVALID_ARGS` on missing checks, `drill.record` audit row. Evidence: `docs/operations/measurements/drill-e2e-0.0.35-2026-12-25.json`; screenshots in `docs/assets/screenshots/0.0.35/`.
- Real Chromium smoke: 18/18 routes, zero axe violations, zero page/API errors, no horizontal overflow. Evidence: `docs/operations/measurements/live-browser-0.0.35-2026-12-25.json`.
- Archive: `packages/digilegacy-0.0.35-linux-x86_64.tar.gz`; the sidecar `.sha256` is authoritative and the archive carries `SHA256SUMS`. Clean-host drill 12/12 PASS; evidence `docs/operations/measurements/install-0.0.35-2026-12-25.json`.

### Boundary

- A drill records what a family member observed and where they got stuck. It never edits assets, heirs or release chains, and it never reads credentials.
- History returns the latest 50 runs while `total` counts all of them; individual runs cannot be edited or deleted, keeping the record tamper-evident.
- `drills.record` stays behind the normal write-token and approval boundary and is not exposed to read-only agents over MCP.

## [0.0.34] - November 2026

### Added

- **Deep asset records.** The single-entry form now keeps the five primary fields and exposes eight optional fields behind “More details”: account identifier, ownership share, beneficiary, beneficiary contact, credential location, expiry date, quantity and unit. The detail page renders the same facts without inventing values.
- **Valuation basis.** `valueStatus` distinguishes market value, appraised value, sum insured and not yet appraised. Choosing “not yet appraised” clears the amount and blocks a contradictory amount until the status changes.
- **Kind filter.** The asset list filters by all fifteen kinds and keeps the kind and page size when pagination changes.
- **Save and continue.** A successful save keeps the asset kind and valuation basis, clears the text fields, and leaves the form open for the next record.
- **Draft protection.** Text entered in the create form survives a route change through `sessionStorage`; returning to Assets reopens the form with a visible restore notice. Closing with unsaved text asks for confirmation, and “discard draft” clears it deliberately.
- **Archived-only hard delete.** Archived assets can be permanently deleted after a second confirmation. Active assets return `CONFLICT`; missing `confirm: true` returns `400`; a successful delete is audited as `asset.delete`.

### Fixed

- Partial asset updates no longer reset an omitted platform to “uncategorised”, clear an omitted amount or erase an omitted note. Omitted fields stay unchanged; an explicit empty string still clears the field.
- `valueStatus=unknown` clears the amount and rejects later non-empty amounts, so a record cannot read “not yet appraised” while carrying a number.
- Empty valuations in the detail header now read “Not yet appraised” or “No valuation” instead of the market-value label.
- The delete confirmation’s cancel action showed the raw key `common.cancel`; both locales now provide the label.
- The delete confirmation is forced onto its own row instead of being squeezed beside lifecycle actions.
- Expiry input rejects impossible dates such as `2026-02-30` even though the string matches the date pattern.
- Negative, `NaN` and infinite valuations are rejected; platform and note length limits are enforced; list status accepts only `all`, `active` and `archived`.
- CLI `assets create/update` expose every deep field. Update flags are omit-to-preserve and explicit-empty-to-clear.
- The DELETE route has a real router test: active fails, missing confirm returns `400`, confirmed archived returns `200`, then GET returns `404`.
- `clean_drill.py` expects schema v19, so a 0.0.34 clean-host drill cannot pass against the old assertion.

### Verified

- `./tools/verify.sh` exit 0: **211 Rust + 99 Web** tests; **49 commands / 23 tools / 67 schemas / 21 error codes**; schema **v19 / 32 tables**.
- Web build: entry 87.36/88 KB, vendor 101.41/130 KB, route max 22.48/24 KB; JS gzip **120.97/121 KB**, CSS **22.12/23 KB**, total **143.09/144 KB**.
- Real Chromium on an isolated database: six records, kind filter, deep form, save-and-continue, draft restore, and a confirmed permanent delete (list 6→5, GET 404, audit row present). Screenshots are in `screenshots-0.0.34-ui/`; the UX record is `docs/zh-CN/operations/UX-ASSET-DEPTH-0.0.34-2026-11-22.md`.
- Archive: `packages/digilegacy-0.0.34-linux-x86_64.tar.gz`; clean-host drill 12/12 PASS. The sidecar `.sha256` is authoritative and the archive itself carries `SHA256SUMS`.

### Changed

- Schema v19 adds six nullable columns to `digital_assets`: `ownership_share`, `credential_location`, `expires_at`, `quantity`, `unit` and `value_status` (default `market`). Table count stays 32.
- `assets.delete` is an HTTP/CLI/platform command but is deliberately not exposed as an MCP tool; write actions stay behind the platform approval boundary.

### Boundary

- Identifier and credential-location fields describe where a credential is kept; they never store a password, private key or recovery code.
- A permanent delete is allowed only after archive. The platform does not add a bulk delete, an undo window or a “clear all” shortcut.


## [0.0.33] - November 2026

### Fixed

- **Human CNY input.** `¥3,200`, `1,200,000`, `1.2万`, `50万`, `120万` and `3200元` are normalized to an integer amount before submit. `待评估` and `保额50万` stop at the form with a plain-language hint instead of waiting for the server's `资产估值必须是数字`. The server still stores an `f64`; the field is now labelled `Value (CNY)` with a format example.
- **Currency display.** Asset lists and detail headers render `¥3,200` and `¥1,200,000` instead of bare `3200` / `1200000`. Blank valuations show `—`.
- **Note search.** The UI promised “name, platform or note”, but SQL skipped notes. `q=学费` returned zero before the fix and one after; a Rust regression test now covers note matching.
- **Non-account labels.** `Platform` became `Institution / platform`, with examples for a bank or a land registry, so real estate, insurance, IP and identity assets no longer read like social accounts.
- **Duplicate kind on empty value.** The list subline no longer repeats the kind when the value is blank; mobile still shows the kind once because the type column is hidden there.

### Verified

- Five personas (student, illustrator, family, sole trader, retiree), 16 active assets, all 15 kinds. Every kind was also submitted through the real single-entry form and checked by API.
- Empty name, name-only save, blank platform, blank value, archive/restore, 390 px form and list, and the 36-item batch-add catalog were exercised in Chromium. The full UX report is `docs/zh-CN/operations/UX-ASSET-ENTRY-2026-11-22.md`.

### Changed

- Gate: `./tools/verify.sh` exit 0; **204 Rust + 87 Web**; **48 commands / 23 tools / 65 schemas / 21 errors**; schema v18 / 32 tables; entry 83.07/84 KB, JS gzip 117.29/118 KB, CSS gzip 21.67/22 KB, total 138.96/139 KB.
- No schema or contract shape change. `value` remains numeric; appraisal/sum-insured prose belongs in the note until a valuation-status field is designed.

## [0.0.32] - November 2026

### Added

- **Grouped asset entry taxonomy.** The asset form now presents the `kind` field in eleven labeled groups instead of one flat list. New first-class kinds cover financial assets, real estate, vehicles, intellectual property, business interests, virtual items, memberships/points and identity rights.
- **Coverage guard.** `model.test.ts` fails when a kind is missing from the groups or appears in two groups, and a Rust test creates one asset of every declared kind.

### Changed

- The asset contract enum grows from seven to fifteen kinds. All seven legacy kinds keep their identifiers, meaning and rows; this is additive and needs no database migration (schema stays v18).
- Web totals are now 116.74 KB JS gzip / 138.39 KB all gzip; the budget moves from 116/138 to 117/139 KB for the taxonomy labels.

### Boundary

- Liabilities and access materials are **not** asset kinds. They remain reserved for separate ledgers so a mortgage never inflates the asset count and a recovery code never becomes a saleable asset. This release adds no fake entries for them.
- The platform policy library remains a rule catalog, not a user asset list. See `docs/operations/ASSET-TAXONOMY.md`.

## [0.0.31] - November 2026

### Added

- **Built-in starter pack** in Agent Harness: the overview counts the 23 tools, 6 MCP entries and 8 seeded digital-legacy skills, with a full MCP catalog below; the local-model panel marks catalog entries. Any fresh install sees it without configuring anything.
- **Built-in MCP catalog** exposed through `agent.harness.status.builtinMcp`: the bundled `digilegacy-mcp` (20 MCP-exposed read/draft tools) plus reviewed Filesystem, MarkItDown, Memory, Sequential Thinking and Fetch entries. Each shows source, transport, real command, copy action and official docs link.
- **Eight seeded digital-legacy skills** in schema v18: asset inventory, executor runbook, platform legacy policy check, credential handoff, memorial/deletion wishes, annual review, family notification and legal boundary. The first three are enabled; all can be edited or deleted.
- Model cards now state that metadata is built in but weights are downloaded on demand, never bundled and never enabled by default. Descriptions include the MiniCPM5-2B benchmark context and the Q4 repetition-loop warning.

### Changed

- Schema v18 adds `agent_skills.builtin` (32 tables remain). The v18 seed runs once through the migration ledger, so deleted built-in skills are not resurrected.
- The harness schema now includes `skills.builtin` and `builtinMcp`.
- Contracts remain **48 commands / 23 tools / 65 schemas / 21 error codes**.

### Boundary

- The bundled MCP catalog is metadata plus a real stdio server; the platform MCP client still only speaks HTTP JSON-RPC. The UI says this explicitly rather than faking one-click stdio support.
- Built-in skills are prompt guidance, not legal advice, and are not executable scripts.

## [0.0.30] - November 2026

### Added

- Settings now has a third **Agent Harness** tab. It reads `agent.harness.status` and shows planner source/model/endpoint host/timeout, run and approval counts, token/cost totals, tool-catalog composition (total, MCP-exposed, write, draft), MCP servers and skill counts. Every number is backed by the store or the generated tool registry; no placeholder toggles.
- **MCP client configuration**: `mcp` is a first-class connection kind. Saved endpoint and bearer credential are encrypted and never echoed. **Test** performs a JSON-RPC `initialize` + `tools/list` handshake and reports the discovered tool count.
- **Skill registry**: new `agent_skills` table and `skills.list` / `skills.upsert` / `skills.delete` commands. Enabled skills are appended to the planner system prompt (bounded to 12,000 characters); skill scripts are never executed.

### Changed

- Schema v17 adds `agent_skills` (32 tables). Contracts now expose 48 commands / 23 tools / 65 schemas / 21 error codes.
- The planner call accepts a bounded skills block; the old `plan_with_config` signature remains as a wrapper.

### Testing

- Added skill registry/status consistency test and a planner regression that asserts the enabled skill text reaches the request system prompt.
- Added the Harness route to the WCAG AA axe gate.

## [0.0.29] - November 2026

### Added

- LLM connections now have a **Model** field in Settings → Connections. The model name is stored with the encrypted endpoint and credential, and the connection list shows it next to the source badge.
- The planner now prefers an enabled, complete saved LLM connection (endpoint + credential + model) over environment variables. Environment and `data/models/active.json` remain the fallback when no saved connection is usable.

### Testing

- Added a connection regression that saves an Agnes connection and asserts the model is exposed without the credential.
- Added an end-to-end planner regression with a mock OpenAI-compatible endpoint that asserts the saved model name is sent in the request body.

## [0.0.28] - November 2026

### Changed

- Bulk asset discovery is now the third tab in the asset section (`Assets / Policies / Bulk add`) instead of a detached page with its own back button. The active tab follows `/assets`, `/assets/:id`, `/assets/discover` and `/policies` independently.
- Removed the duplicate "this session" list from Deliverables. Each card already carries the generated file, status and download action; the local-only export note now sits beside the API-first boundary note.
- `tools/generate.mjs` now reads the workspace version from `Cargo.toml` for the OpenAPI document, so a release bump cannot leave the contract version behind.

## [0.0.27] - November 2026

### Fixed

- `GET /api/v1/exports/{job_id}` now refuses to serve a generated file while the vault is locked and returns `423 VAULT_LOCKED`. The route previously bypassed the command dispatch and read the file directly, so a locked instance still exposed exported reports to anyone who knew the job id.
- Legal and toolkit deliverables no longer render empty when assets have no matching policy. The legal export lists the unmatched assets and explains why no template was generated; the toolkit renders one card per asset with a clear "policy not recorded" note instead of silently skipping it.

### Documentation

- Tightened the English and Chinese READMEs around the product's core value, removed promotional copy, and kept the language switch and working documentation links. The Chinese documentation index now points to the existing operations and ADR pages.
- Added a Dependabot configuration for Cargo, npm and GitHub Actions, and bounded CI with per-job timeouts and duplicate-run cancellation.

### Testing

- Added a router regression that locks a configured vault and asserts the export route returns `423`.
- Added a deliverable regression with an unmatched asset and verified both fallback sections render.
- Re-ran the second full-function test round in Chromium: connections add/test/edit/delete, SMTP probe, new-run form, approval approve/reject with required reason, run cancel/retry, policy sync, and four deliverable downloads. Also verified the export lock boundary against a real configured vault database.

## [0.0.26] - November 2026

### Fixed

- Heir email and phone now survive the whole path: contract, Rust input/output, SQLite insert/update, HTTP API, generated mocks and the planning form. Previously the API accepted the fields but Serde dropped them, so the final notification used the heir's name as a recipient and SMTP delivery failed for every heir.
- `GET /api/v1/notifications?limit=10` now parses the numeric query with the typed list input instead of rejecting it as `INVALID_ARGS`. The planning page calls this exact endpoint.
- Heir email validation now rejects malformed values such as `foo@`, `@bar.com` and `foo@bar`; clearing a stored email still works.
- The settings security page no longer overflows horizontally at 1280 px, and the audit table's scroll container is keyboard focusable.

### Testing

- Added domain and HTTP regressions for heir contact fields, invalid email and the numeric notification limit.
- Re-ran the real four-stage trigger chain with SQLite time travel, delivered the final outbox over SMTP and HTTPS, and exercised the planning form and the send/retry button in Chromium.

## [0.0.25] - November 2026

### Fixed

- `POST /api/v1/diagnostics/export` now matches its contract: the server registers the route and the application dispatch table handles `diagnostics.export`. Before this, the HTTP endpoint and the documented `invoke diagnostics.export` CLI command returned "not supported" even though the dedicated `diagnostics export` command worked.

### Testing

- Added a router regression test that calls the real HTTP route and checks `audit.valid` plus schema version.
- The application unit test now exercises the dispatch path instead of calling the method directly.

English | [简体中文](docs/zh-CN/CHANGELOG.md)

Notable user-facing changes. The detailed per-milestone engineering log is kept in Chinese under [docs/zh-CN/CHANGELOG.md](docs/zh-CN/CHANGELOG.md).

## [0.0.24] - November 2026

### Fixed

- A corrupt `data/models/active.json` is now deleted during startup instead of being silently ignored. Runtime state already reported "not running", but the invalid file could linger and confuse operators.
- A verified model now reports download progress `1.0` instead of leaving the last polling value slightly below 100%.

### Testing

- Added a unit test for corrupt `active.json` cleanup.
- Live browser smoke now includes the settings root on desktop and 390px mobile, so the local-model panel itself is covered by the route, overflow and axe checks (16 routes).

## [0.0.23] - November 2026

### Changed

- Local models are now presented strictly as capability-test candidates. The "recommended" badge, the "default" wording and the default MiniCPM5-1B copy were removed; users choose which model to download, enable and switch to. No model is bundled in the release package or enabled automatically.
- The test environment now preinstalls and enables **MiniCPM5-2B**, matching the requested 2B model. The local MiniCPM5-1B file was removed; 1B remains in the catalog for users who want the lighter test candidate.

### Testing

- Settings copy and catalog metadata no longer contain a default or recommended model.
- API reports 1B as `missing` and 2B as `ready`/active in the test environment; no model file is shipped in the archive.
- Rust workspace: 189 passed / 0 failed. Web: 79 passed / 0 failed.

## [0.0.22] - November 2026

### Removed

- Removed **Spark-X2.5-1.7B** from the local-model catalog and settings panel. It loaded and returned valid plans, but its only distinct capability was a native 1M context that the 8K/16K runtime on the 2-core target cannot use; it was slower than MiniCPM5-1B and less clearly positioned than MiniCPM5-2B.
- The local copy at `data/models/spark-x2.5-1.7b` was deleted, freeing about 1.1 GB. The model was never part of the source commit or release archive.

### Testing

- Catalog assertion added: only `minicpm5-1b` and `minicpm5-2b` remain, and no Spark id can be downloaded or activated.
- Rust workspace: 189 passed / 0 failed. Web: 79 passed / 0 failed.

## [0.0.21] - November 2026

### Fixed

- Concurrent activation of the same model is serialized by an activation mutex; two simultaneous requests now both return 200, share one PID and leave one sidecar.
- The local planner timeout is no longer silently capped at 120 seconds. Local models default to 180 seconds and may be raised to 300 through `DIGILEGACY_LLM_TIMEOUT_SECS`.
- On startup, a stale `active.json` whose PID and port are both dead is removed, so the planner cannot keep pointing at a stopped sidecar. A sidecar that is still listening is retained.
- The English settings page now translates the recommendation badge, context labels, parameter strings and all three model descriptions instead of mixing Chinese copy into English.
- When the platform API or local-model route is unreachable, the panel shows a readable unavailable message instead of `Unexpected end of JSON input`.

### Added

- `DIGILEGACY_LOCAL_MODEL_CTX` configures the sidecar context window (2,048–131,072, default 8,192). A 9,028-token prompt succeeds at 16K after failing at the 8K default.

### Testing

- Rust workspace: 187 passed / 0 failed. Web: 79 passed / 0 failed. `./tools/verify.sh` OK.
- Concurrent activation, damaged `active.json`, ghost PID cleanup, port exhaustion, read-only model directory, file-size quota, path traversal and full zh/en UI were exercised; results are recorded in `docs/operations/measurements/local-models-functional-2026-11-20.md`.

## [0.0.20] - November 2026

### Added

- Settings → Connections now includes a curated local-model catalog. **MiniCPM5-1B** is the default: 1.08B parameters, 131,072-token context, Apache-2.0, standard Llama architecture and a 688 MB Q4_K_M file.
- Each model has a real download action with progress, `.part` staging, streamed SHA256 verification and a persisted verification marker. The server downloads from ModelScope with `curl` because the CDN rejects some TLS fingerprints.
- "Enable" starts `tools/local_model_server.py`, a minimal OpenAI-compatible sidecar, then writes `data/models/active.json`. The planner reads that file when LLM environment variables are absent, so Web, CLI and HTTP planning all use the enabled local model without Ollama or manual env edits.
- MiniCPM5-2B is listed as a quality option with an explicit **actually >2B** label. Spark-X2.5-1.7B is listed as an experimental strict-<2B long-context option. On this build it loaded through `llama-cpp-python 0.3.37` and returned a valid plan, but it remains labelled experimental because long-context behaviour is not stress-tested.

### Fixed

- Local-model planning requests carry a JSON grammar constraint, so a 1B model cannot silently truncate the closing braces of a plan.
- A restarted server recognises an already-running sidecar through `active.json`; enabling the same model is idempotent, and enabling another model terminates the previous sidecar by PID.
- Activation now returns semantic errors (`NOT_FOUND` for unknown models, `CONFLICT` for unfinished files, `CORRUPT_DATA` for SHA256 failures) instead of mapping every failure to 502.
- Verification now checks file size and recomputes SHA256 before loading a model, so a forged marker cannot make a corrupted file look usable.
- A sidecar that exits immediately is reported within one poll instead of waiting the full 45-second readiness timeout.
- The Web panel clears the stale "downloading" notice when a download finishes and reacts immediately when the write token is saved.

### Testing

- `digilegacy-cli runs plan` against the real local sidecar returned a valid `assets.list` plan (`tokensIn=3596`, `tokensOut=19`) and a valid `assets.create` plan through the current program, with no mock provider.
- The server download manager fetched and SHA256-verified the 1.56 GB MiniCPM5-2B Q4_K_M file; MiniCPM5-1B was independently downloaded and verified at 688,065,920 B.
- Functional matrix: 33 checks across catalog, auth, download success/duplicate/failure, SHA256 corruption, activation, switching, stop, restart recovery, PID safety and planner integration; all passed. See `docs/operations/measurements/local-models-functional-2026-11-20.md`.
- Planner timings on the 2-core test host: MiniCPM5-1B 55 s, MiniCPM5-2B 116 s, Spark-X2.5-1.7B 83 s.
- Rust workspace: 185 passed / 0 failed. Web: 79 passed / 0 failed.
- Real Chromium live smoke: 14/14 routes passed, zero axe violations, zero page exceptions, including the new local-model settings block.

## [0.0.19] - November 2026

### Added

- Recovery-code unlock is wired through all four surfaces: the `security.recover` contract, `POST /api/v1/security/recover`, CLI `security recover`, and a "Use a recovery code" mode on the Web lock screen. The code is meant to be stored offline from the one-time setup output; a successful unlock only installs the current process session and is never persisted.
- The lock screen keeps the master-password form and adds a recovery mode switch. Empty input, a wrong code and rate limiting each get a localized message; focus still moves to the main region after success.

### Security

- `security.unlock` and `security.recover` share an in-process failure limiter: five failures inside a 60-second window block further attempts for 30 seconds and return `429 RATE_LIMITED`. A correct password is also refused while blocked. A successful unlock resets the counter.
- The global vault gate now allows `security.recover`, so the recovery path is not rejected with `VAULT_LOCKED`; every other command still returns `423` while locked.
- CLI `security recover` reads the code from stdin and, like `security unlock`, only affects that process. Scripts can still use `DIGILEGACY_VAULT_PASSWORD` for ordinary commands.

### Testing

- `tools/verify.sh` exit 0: **184 Rust + 79 Web** tests; contracts **44 commands / 23 tools / 60 schemas / 21 errors**; schema v16 / 31 tables. Web entry 80.75/82 KB, JS gzip 104.95/105.2 KB, CSS gzip 20.22/21.1 KB, total 125.17/125.5 KB.
- Real API drill on an isolated vault database: locked overview `423` → wrong password `400` → correct unlock `200` → overview `200` → relock, recovery code `200` → assets `200` (one item) → relock. Five wrong passwords produced `400/400/400/400/429`, and a correct password during the block still returned `429`. Evidence: `security-recovery-0.0.19-2026-11-20.json`.
- CLI: status readable while locked; `assets list` without a password returns `VAULT_LOCKED`; with `DIGILEGACY_VAULT_PASSWORD` it read one item; `security recover` succeeded, but the next process was still locked. Real Chromium covered password, recovery, relock and 390 px, with 0 axe violations and 0 page errors; 14/14 live routes and 9/9 visual baselines passed.

## [0.0.18] - November 2026

### Added

- Asset lifecycle is now explicit: assets accept `active` / `archived`, the detail page can archive and restore in place, and the CLI exposes `assets update --status`. Archiving hides an asset from the default list without deleting it.
- Planning is editable: `plan.profile.set` updates the holder name and `plan.heirs.set` replaces the heir list with add, edit, reorder, executor selection and deletion. Both return a fresh `plan.get` snapshot and are exposed through CLI, HTTP and the Web planning page.
- Empty states now carry the next action: a truly empty asset list opens the editor, a filtered empty list clears filters, and an empty automation run list starts a run.
- Approval rejection requires a reason in both the Web form and the domain command; the console also gets inline save confirmation.

### Fixed

- Offline mock mode now echoes the requested asset name and status, so archive/restore feedback works without a live API.
- Write-token guidance now points to **Settings → Security & data** everywhere, matching where `DIGILEGACY_API_TOKEN` is actually entered.
- The server now mounts the asset write routes declared by the contract: `POST /api/v1/assets` and `PATCH /api/v1/assets/{id}`.

### Security

- The console lock is now a real vault session, not a local boolean. `security.init` bootstraps `security_config` from the local CLI, `security.unlock` verifies the master password and installs the process DEK, and `security.lock` clears it. The Web lock screen only opens after the local API accepts the password.
- While a configured vault is locked, the application refuses every command except `security.status`, `security.unlock` and `security.lock`; locked reads return `423 VAULT_LOCKED`. The Web shell is not mounted behind the lock screen, so stale data is not left on screen.
- Vault bootstrap re-encrypts existing connection secrets and encrypted policy candidates from the old file/config key to a vault-derived domain key. Once `security_config` exists, field encryption derives from the unlocked session DEK, not the database key file.
- Web startup reads `security.status`, hides the console when locked, and focuses the main region after unlock without scrolling past the topbar. The skip link is fully hidden when unfocused, and the password field regains focus after a wrong attempt.
- CLI invocations are separate processes, so a standalone `security unlock` cannot carry the key forward. A locked CLI prompts for the password on a terminal, or accepts `DIGILEGACY_VAULT_PASSWORD` for scripts; the key dies with the process.

### Testing

- `tools/verify.sh` exit 0: **182 Rust + 77 Web** tests; contracts **43 commands / 23 tools / 59 schemas / 21 errors**; schema v16 / 31 tables. Web entry 79.72/82 KB, JS gzip 104.46/104.6 KB, CSS gzip 20.15/21.1 KB, total 124.61/124.8 KB.
- Real API drill on an isolated vault database: locked status, `423 VAULT_LOCKED`, wrong password `400 INVALID_ARGS`, correct unlock `200`, overview `200`, lock again, assets `423`. A real Chromium run covered wrong password, successful unlock, re-lock, 390 px layout, axe 0 violations and no page errors; 14/14 live routes and 9/9 visual baselines passed.

## [0.0.17] - November 2026

### Security

- The optional `DIGILEGACY_OUTBOUND_ALLOWLIST` is now enforced when a connection URL is validated, not only when it is probed. A disallowed host is refused before DNS resolution.
- Outbound HTTP(S), policy-feed and SMTP/IMAP probes now resolve the host once, validate every returned address, and pin the HTTP/TCP connection to that validated set. A hostname cannot pass the check as public and then connect to a private address on a second DNS answer.
- Cloud metadata addresses are rejected even when `DIGILEGACY_ALLOW_PRIVATE_NETWORK` is on; carrier-grade NAT, benchmarking, reserved and documentation ranges are rejected too.
- `DIGILEGACY_OUTBOUND_ALLOWLIST` adds an optional comma-separated host allowlist (`example.com`, `*.example.com`). When set, any host outside it is refused before DNS resolution.
- A versioned Linux release archive with `install.sh`, `start.sh`, `stop.sh` and `uninstall.sh`. The installer preserves the environment file on upgrade, never prints the write token, and keeps database keys when data is preserved. A clean-host drill installs, exports diagnostics, verifies a checkpoint, uninstalls and reinstalls against the preserved database.
- Outbound clients bypass environment HTTP proxies. A proxy would resolve the target again outside the pinned address set, so proxy routing is deliberately not used for these connection probes.

### Operations

- A same-origin nginx server block is included at `share/nginx/digilegacy.conf.example`. It covers SPA fallback, `/api` proxying, immutable asset caching, `no-store` for `index.html` and security headers; it was verified with nginx 1.18.0.
- The installer now makes static Web assets, docs, the nginx sample and operations tools readable after its private `umask 077`; without this, a non-root nginx worker could not read the SPA. The clean-host drill asserts exact modes.
- Added a policy-source precheck (`tools/policies/source_audit.py`) and a 152-row human worklist. It reports URL presence, HTTPS, root vs deep link, duplicate groups and reachability; it never edits policy data or provenance. The 2026-11-20 run found 150 root URLs, 2 deep links, 17 duplicate groups and 152/152 entries still needing human review.

### Testing

- A live Chromium smoke renders 15 route/theme/viewport combinations against the real API and Vue dev server, runs axe WCAG A/AA/2.2 AA with colour contrast, and requires no page exceptions, API 5xx or horizontal overflow. It caught and fixed two topbar `label-content-name-mismatch` issues; the final run has zero axe violations. The nine visual baseline shots also re-passed.

## [0.0.16] - November 2026

### Added

- A handoff-oriented account setup guide in **Settings → Connections**. SMTP, Webhook, Feishu and WeCom buttons prefill the existing encrypted connection form, and a copy action produces a note that can be sent to the account owner.
- `docs/operations/CONNECTION-SETUP.md` and its Chinese mirror, with the fields each provider needs, the separation between the platform write token and the account credential, and a checklist for handing the tested connection back.

### Accessibility

- The connections settings route is now part of the all-route axe gate, raising it from 15 to 16 routes.

### Changed

- Bundle budget moves to entry 82 KB, JS total 103.1 KB gzip, CSS 21.1 KB gzip and total 124.2 KB gzip for the setup guide. The 24 KB route budget and 130 KB vendor budget are unchanged; the settings route is 20.79 KB.

## [0.0.15] - November 2026

### Added

- A read-only `GET /api/v1/metrics` JSON snapshot: request totals, status classes, in-flight requests, latency p50/p95/p99/max and latency buckets. It records no paths, names, labels or credentials, and unknown routes are counted too.
- `digilegacy-cli diagnostics export --allow-write --json` now produces the sanitized structural snapshot, including `audit.valid` and per-table row counts. The contract command was listed but not wired before.
- A reproducible SLO reference dataset (`seed_reference`) and a strict capacity harness (`tools/bench/capacity.py`) that measures real HTTP reads and writes on a throwaway database.
- Capacity and restore drill evidence under `docs/operations/measurements/`: reads p95 9.54 ms / p99 11.09 ms, writes p95 3.70 ms, restore to healthy 158 ms with 10,120 valid audit rows.

### Changed

- SLO and runbook measurement now uses `/api/v1/metrics`, `diagnostics export` and `security status` instead of referring to a metrics endpoint that did not exist.

## [0.0.14] - November 2026

### Added

- A local `security checkpoint`, `security checkpoints` and `security verify` CLI surface. Checkpoints use a WAL checkpoint, an authenticated manifest and a `backup.create` audit record; `security status` now reports the real last backup time.
- An operations section with provisional SLOs, a monthly availability budget, and a runbook for startup, daily checks, backup, offline restore, upgrades and common failures.
- The runbook documents the deliberate absence of an online `security restore` command: restoring a live database stays a manual, offline operation.

## [0.0.13] - November 2026

### Added

- Five seeded fuzz smoke targets run on every Rust test pass: external URL validation, recovery-code normalization and seal parsing, paper-share decoding, KDF parameter parsing, and HTML escaping.
- The targets run 45,000 deterministic inputs with fixed seeds, so a parser panic is reproducible instead of depending on a fresh random corpus. `rand` was already a runtime dependency of the security crate and becomes dev-only for the render crate; the production dependency graph does not grow.

## [0.0.12] - November 2026

### Added

- A lightweight visual regression baseline: nine fixed-viewport WebP snapshots covering desktop light, desktop dark and a 390 px mobile overview. The whole set is about 292 KB and runs as a manual release check.
- The visual script freezes the clock and locale before load, writes per-shot diffs only on failure, and allows a 0.4% pixel budget so lossy WebP re-encoding does not produce noise.

### Fixed

- Narrow screens no longer squeeze page titles into two or three characters per line. Headers stack their actions below the copy and use a smaller display size below 700 px.
- The Web gzip budgets move from 101.1 / 122 to 101.15 / 122.1 KB for that mobile header fix; entry, vendor and CSS budgets are unchanged.

## [0.0.11] - November 2026

### Accessibility

- The axe WCAG A/AA gate now scans every Web route, not only the app shell and modal layers. Fifteen route renders are checked after their data settles: overview, assets, policies, discovery, asset detail, planning, deliverables, automation, run start, run detail, tools, approvals, both settings sections and not-found.
- The tool permission filter and its search field now have explicit accessible names.

## [0.0.10] - November 2026

### Added

- A contract-driven platform API, CLI and MCP entry point that share one command layer.
- Encrypted asset, planning, delivery and connection workflows with approvals and audit.
- A policy library with provenance, remote feed sync and a human review queue.
- Final notification delivery through Webhook, Feishu, WeCom and SMTP.
- Agent runs with planning, approval pause/resume, cancellation, budgets and usage reporting.
- Web console flows for asset discovery, planning check-ins, deliverables, policy review and connection health.

### Changed

- Version labels now follow the `0.0.x` patch scheme; older milestone tags remain historical in the detailed Chinese log.
- The desktop shell is no longer part of the product; Web, CLI, MCP and HTTP are the supported entry points.
- The Web app uses route-level loading and shared query caching instead of one large entry bundle.
- Connection credentials use a separate config key and `enc:v2` storage; read models never return secrets.

### Fixed

- Approval writes are queued durably instead of blocking the request.
- Remote policy updates no longer overwrite the library without review.
- Mobile tables no longer depend on a fixed-width horizontal scroll.
- Dynamic labels no longer leak raw translation keys.
- SMTP delivery is covered against local STARTTLS and implicit TLS servers, including certificate verification and the post-TLS `EHLO`.
- SMTP response/body lines are decoded as UTF-8 bytes instead of per-byte Latin-1 characters, so non-ASCII message bodies survive the wire.
- Modal layers keep `Tab` / `Shift+Tab` inside the active dialog and restore focus to the opener when closed; the lock screen focuses its unlock action.
- The console has a localized skip-to-main link, a labeled primary navigation, and a mobile drawer that behaves as a modal: focus moves to its close action, `Escape` closes it, the background becomes inert, and focus returns to the menu button.
- Secondary and semantic text tokens were adjusted so light and dark themes meet WCAG AA contrast for normal text; a token test now checks 15 foreground/background pairs per theme.
- An axe-core gate covers the app shell and the Agent drawer, command palette and lock screen under WCAG A/AA, and the mobile drawer has its own keyboard regression test.

### Security

- Outbound connection and policy endpoints now reject cloud metadata hosts, link-local addresses and private literal IPs before any request. Loopback stays available for local development; a LAN deployment can opt in with `DIGILEGACY_ALLOW_PRIVATE_NETWORK=1`.
- Policy sync applies the same URL guard before fetching a remote feed, so a candidate review cannot be used to reach an internal service.
- Signed policy feeds are covered by a real local HTTP test: HMAC body verification, tamper rejection and `If-None-Match` / 304 behavior.

## Earlier releases

The project previously shipped the security kernel, encrypted storage, recovery and backup flows, the first real domain services, policy and deliverable exports, triggers and integrations. See the detailed Chinese log for the full sequence.

## Unreleased

- DNS-resolved private address checks and a configurable outbound allowlist for deployments that need more than literal-IP blocking.
- Browser-level light/dark and screen-reader checks are still manual; the visual baseline is a fixed-environment reference, not a substitute for them.
