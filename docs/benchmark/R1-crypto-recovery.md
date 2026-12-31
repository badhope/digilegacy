# R1 · 加密与恢复 · rememory（主参照）/ lastsignal（对照）

> 状态：**实施中（第一批已落地）** · 2026-12-30 · 覆盖 C-01..C-05
> 说明：以下行号以 2026-12-30 的 references 克隆（rememory `f23a3dc`）与 digilegacy `287c147` 为准；正式动手前需复核。

## 1. 参照机制 — rememory

- **加密**：`references/rememory/internal/core/age.go` — 用户文件用 age 加密成 `MANIFEST.age`。
- **分片**：`internal/core/shamir.go`、`internal/core/share.go:64-112` — 人读分享块：`-----BEGIN REMEMORY SHARE-----` 头 + `Version / Index / Total / Threshold / Holder / Created / Checksum` 字段 + base64 数据；`ParseShare`（同文件）容忍从 PDF/README 复制过来的块。
- **分发包**：`internal/bundle/bundle.go:229-234` — 每位亲友一个 zip：`README.txt`、`README.pdf`、`recover.html`、`MANIFEST.age`（`ManifestEmbedded` 时 manifest 直接内嵌进 recover.html，不再单独给文件）。
- **离线恢复**：`internal/html/recover.go:60` `GenerateRecoverHTML`；`:82` 明确写 “app.js (offline) — zero HTTP calls, no tlock/drand code”；`:117-119` CSP meta 为 `default-src 'none'; script-src 'nonce-…' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; img-src blob: data:; connect-src …; form-action 'none'`，connect-src 仅在启用 tlock 时放行 drand。文档原话：「No servers, no need for this website to exist」。
- **时间锁**：`internal/core/tlock.go`、`tlock_container.go` — 可选 tlock；恢复时需要一次短时联网取 drand 轮次。
- **校验**：share checksum（SHA-256）、`README` 里记录 `ManifestChecksum` / `RecoverChecksum`（`internal/bundle/readme.go` 的 `ReadmeData`）。
- **QR**：`internal/core/share.go:19-20` `DefaultRecoveryURL`；README/PDF 里放恢复地址二维码。
- **边界**：tlock 需要联网；recover.html 的 JS 由发布方内嵌（要信任代码）；没有服务端审批（纯门限）。

## 2. 我方现状

- `core/security/src/shares.rs:18-20`：`SHARE_PREFIX = "DGL1"`、`MIN_THRESHOLD = 2`、`MAX_SHARES = 10`。
- `shares.rs:65-81` `encode_share`：`DGL1-` + base32(share bytes ‖ sha256[:2])，每 8 字符分组；`decode_share` 校验。
- `shares.rs:23-36`：`KitMeta { threshold, total, fingerprint, created_at, passphrase_protected }`、`ShareKit`；`fingerprint_of` = SHA-256 前 8 字节 hex。
- `shares.rs:108-126` `generate_shares`（blahaj Sharks），可选恢复口令（≥8 字符；`build_payload` 先 Argon2id 派生再 AES-GCM 包住 key 后切分）。
- `shares.rs:140+` `recover_from_shares`；单测已覆盖 3-of-5 恢复、2-of-5 拒绝、损坏份拒绝、混批次拒绝。
- `shares.rs:204-262` `render_kit_html`：可打印卡片（每页一张：份额编号 / 指纹 / 门限 / 时间 / 份额码 / 口令提示），文中写明「集齐 k 份后在 DigiLegacy 中选择『用恢复份额解锁』」——**恢复动作仍然依赖本程序**。
- `core/security/src/recovery.rs`：24 字符恢复码（4 位一组），Argon2id 派生后盖 `RS3.` 封套（v1/v2 可读）。
- `core/security/src/crypto.rs:34-42`：Argon2id `m=19 MiB, t=2, p=1`；参数随盐串自描述，上限 64 MiB / t10 / p4。
- `core/application/src/deliver.rs:536`：`handoff_offline_page`（单文件离线交接页，与恢复不是同一件东西）。
- `apps/server/src/main.rs:288`：`POST /api/v1/security/recover`（在程序内用恢复码解锁）。

## 3. 差距与判定（初稿）

| # | 差距 | 判定 | 两边依据 | 影响 / 下一步 |
|---|---|---|---|---|
| C-01 | 没有「不依赖本程序的离线恢复工具」：kit 只是份额卡；恢复要装 DigiLegacy | **ADAPT（待设计）** | rememory `internal/html/recover.go:60-119` + `bundle.go:229-234` ↔ `shares.rs:204-262`、`main.rs:288` | 先定形态（独立恢复二进制 / 单文件可执行 / 浏览器 WASM 解 SQLCipher 成本高）；最小可做的是「恢复步骤手册 + 备份校验和 + 恢复入口 QR」 |
| C-05 | 份额只有 base32 行内串；无词表、无 QR、无多语言 README/PDF | **PARTIAL-ADOPT（步骤/校验和已加，QR/词表未做）** | rememory `share.go:64-112`、`readme.go`、`share.go:19-20` ↔ `shares.rs:65-81` | 低成本：kit 卡片加 QR（恢复入口/说明）、kit 里补「校验和 + 批次指纹 + 步骤」；词表先不做 |
| C-02 | KDF 强度偏保守（19 MiB/t2/p1） | **ADOPT（分级）· 已实施（ADR-0005）** | `crypto.rs:34-42` ↔ lastsignal（Argon2id 256 MB，`references/lastsignal/docs` / README） | 写 ADR：解锁级保留 19 MiB；导出/恢复/备份口令级上调；v3 盐串已自描述参数，可平滑上调 |
| C-03 | 无后量子混合密钥封装 | **DEFER** | `Cargo.toml` 无 X25519/ML-KEM | 记录路线：交付包/分片封装引入 X25519 + ML-KEM-768（参照 lastsignal、dead-man-hand）；R1 不改代码 |
| C-04 | 无时间锁（tlock） | **DEFER** | 无 tlock 依赖；参照 rememory `internal/core/tlock.go`、hereditas | 与 C-01 一起评估；默认不启用（依赖 drand 公网信标） |

## 4. 改动清单（待确认后执行）

| # | 改动 | 文件 | 验收 | 关联 G / WP |
|---|---|---|---|---|
| 1 | 新增 ADR：KDF 分级参数（解锁级 vs 导出/恢复级） | `docs/adr/` | ADR 评审通过 | 待登记 |
| 2 | 恢复卡 HTML 增加 QR 与恢复步骤/校验和（不改格式） | `core/security/src/shares.rs` `render_kit_html` | 单测/快照 + `verify.sh` | 待登记 |
| 3 | （若采纳）离线恢复工具最小可用形态设计稿 | `docs/adr/` | 评审 | 待登记 |

## 5. 不学什么

- **不直接照搬 recover.html 的「内嵌 JS 信任链」**：除非同时完成 CSP、nonce、完整性校验和专门测试（rememory 是 Go 生成 WASM/JS 再嵌入 HTML，我们是 Rust 栈）。
- **不默认启用 tlock**：drand 是公网信标，默认开启会把「本机离线可用」的承诺打折扣。
- **不照抄 lastsignal 的 server-generated salt 权衡**：它 README 明说 salt 落库后会引入离线暴力面；我们保持盐随密文存储的现有做法。

## 6. 待验证 / 风险

- lastsignal 的实际 KDF 与封装细节（`docs/encryption.md`、`app/models/*`）尚未逐行读，C-02/C-03 的「参照值」需复核。
- 我们的备份是 SQLCipher 整库 + manifest HMAC；浏览器内离线恢复需要 SQLCipher WASM 或 SQL 解析能力——成本高，需先做可行性评估，不要承诺做不到的形态。
- `render_kit_html` 目前不含 QR 依赖；加 QR 要评估新 crate 与离线可用性。

## 7. 实施记录（2026-12-30，第一批）

| # | 改动 | 文件 | 状态 |
|---|---|---|---|
| 1 | 新增 ADR-0005：KDF 分级（解锁级 19 MiB 保留；恢复份额口令升级化档 64 MiB / t3 / p1） | `docs/adr/0005-kdf-tiers.md`、`docs/zh-CN/adr/0005-kdf-tiers.md`、ADR 索引 | 已落地 |
| 2 | `crypto.rs` 新增强化档：`ARGON2_STRONG_M_COST/T_COST/P_COST`、`generate_salt_v3_strong()`，盐串仍是 `v3.<m>.<t>.<p>.<salt>`；单测钉死常量不降档 | `core/security/src/crypto.rs` | 已落地；`cargo test -p digilegacy-security` 通过 |
| 3 | 恢复包共享口令封装改用强化档盐（`build_payload`） | `core/security/src/shares.rs` | 已落地 |
| 4 | `render_kit_html` 重写：加「恢复步骤」5 步、批次指纹核对、整包校验和（全部份额码 SHA-256 前 16 位）、口令提示步骤化；卡片加「本包校验和」 | `core/security/src/shares.rs` | 已落地；新增 `kit_html_contains_codes_but_not_key_bytes` 断言与 `kit_html_checksum_is_stable_for_same_codes` |
| 5 | **补缺口（非计划内发现）**：`shares.rs` 的生成/恢复此前只被 crate 内测试调用，未接进契约/应用/服务端/前端。本轮接成两条命令 | 见下 | 已落地 |

### 7.1 Shamir 份额接入（SEC-03 闭环）

- 契约：`contracts/commands.json` +3 个 schema（`security.shares.create.input/output.json`、`security.shares.recover.input.json`），命令数 74 → 76、schema 数 97 → 100；`tools/arch-check.mjs` 期望值与 README 当前计数同步更新。
- `security.shares.create`（`write`，需解锁）：取当前 DEK 调 `generate_shares` → `render_kit_html`，份额只在本次响应出现一次，不落库；`app_settings` 只存元数据（门限、份数、指纹、时间、口令标记、KDF 盐）。写 `security.shares.create` 审计。
- `security.shares.recover`（`draft`，锁态可达）：读元数据 → `recover_from_shares` → `vault::verify_key` 校验主密钥 → `set_key` 解锁；失败走同一把解锁限速器（5 次/窗口，超限 `RATE_LIMITED`）；写 `security.shares.recover` 审计。
- 服务端：`POST /api/v1/security/shares`、`POST /api/v1/security/shares/recover`。
- CLI：`digilegacy-cli security shares create --threshold 3 --total 5 [--passphrase]`、`digilegacy-cli security shares recover`（份额从 stdin 逐行读；口令从 `DIGILEGACY_SHARE_PASSPHRASE` 读）；`recover` 走 `security_passthrough` 不再先要主密码。
- Web：设置 → 安全与数据 新增「恢复份额（Shamir 恢复包）」面板（门限/份数/口令、一次性展示份额码、打印/下载 HTML）；锁屏新增「使用恢复份额」模式（多行份额码 + 可选口令）。
- 测试：`core/security` 55 单测 + 4 fuzz 通过；`core/application` 新增 3 个份额测试；Web `LockScreen.test.ts` 新增 2 个份额模式断言。

### 7.2 仍未做（留给后续批次）

- C-01：离线恢复工具形态未定（需先做可行性 ADR；先评估「恢复手册 + 备份校验和 + 恢复入口说明」最小形态）。
- C-05 剩余：QR 码、错字纠正词表、多语言 README/PDF。
- C-03 PQ 混合、C-04 tlock：按初稿 DEFER。
- 全量 `./tools/verify.sh`（含 clippy / 全量 cargo test / web 全量 vitest / 浏览器闸门）尚未在本轮跑完。
