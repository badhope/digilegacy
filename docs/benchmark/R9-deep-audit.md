# R9 · 深度安全检查与第二轮「能交给库就不手写」加固（2027-01-01）

> 用户指令：在 R8 全仓扫描之后「继续深度检查」——继续往深处找缺陷、安全边界与竞态，能交给成熟库的手写实现继续替换，补测试、跑全量门禁并同步 GitHub。
>
> 对外契约计数不变：**79 命令 / 23 工具 / 102 schema / 21 错误码**，版本锁 0.0.63。但 `policies.provenance.set` 的权限从 `draft` 收紧为 `write`（要求写令牌 + Agent 人工审批，不再通过 MCP 暴露），因此 MCP 暴露工具数 **20 → 19**、写工具 **3 → 4**、draft 工具 **2 → 1**。

## 1. 审计范围与方法

| 面 | 方法 | 结果 |
|---|---|---|
| 服务端攻击面 | 逐路由复核鉴权/权限映射、`Host`/`Origin`、公开路由、下载响应头、静态文件 | 发现 DNS 重绑定缺口 1 个、导出下载头缺口 1 个、查询串令牌泄漏面 1 个，均已修复 |
| 出站网络 | 对比 `integrations` 的统一出站策略与规划器/本地模型/政策同步 | 规划器原可跟随重定向、走系统代理且无响应上限，已对齐到固定解析 + 禁重定向 + 禁代理 + 4 MiB 上限；integrations 三处 `.text()/.json()` 与本地模型探测补有界读取 |
| 文件与密钥生命周期 | 审查 keyring/backup/anchor/checkpoint 的写入原子性、权限、并发首启、sidecar 路径拼接 | 手写“直写 + 覆盖/非原子复制”改 `tempfile` 私有临时文件 + `persist`/`persist_noclobber`；修复并发首启互覆、备份恢复非原子、SQLite `-wal/-shm` lossy 拼接 |
| 权限完整性与 MCP | 逐条对照 `contracts/*.json` 的 draft 语义（“不落最终业务态”） | `policies.provenance.set` 可把政策标为 `verified` 却免令牌、免审批、MCP 暴露，已收紧为 `write` + `agentApproval: required` + `mcp: false`；同步生成物、mock、内置目录和 MCP 分页测试 |
| 会话与家族凭证 | 审查口令修改/清除后的旧页面凭证失效路径 | 修改/清除口令后轮换全部 `claim.action.*` 凭证，旧页面提交返回 `CONFLICT` |
| 进程与环境 | 审查 Unix-only `/proc` + 外部 `kill`、平台差异 | 本地模型侧车进程识别/终止改 `sysinfo` 跨平台 API；`System::new()` 的 `Result` 已适配 |
| 测试稳定性 | 复核 Dependabot PR #82/#84 CI 日志 | 根因：进程级全局 `MASTER_KEY` 测试并行互相干扰（flaky）+ rustls 0.23.49 弃用 API 致 clippy 失败；分别以跨 crate 测试锁串行化、`builder_with_provider` + 窄范围 `allow(deprecated)` ring provider（兼容 0.23.46/0.23.49）修复 |
| 回归 | `cargo fmt/clippy/test`、`vue-tsc`、`vitest`、`contract/arch/generate --check`、完整 `./tools/verify.sh`、`cargo audit`、`npm audit`、`ruff` | 见 §5 |

## 2. 依赖与手写实现替换

| 位置 | 原实现 | 替换为 |
|---|---|---|
| `core/security/src/keyring.rs` | 手写临时/写入/重命名，存在并发首启互相覆盖窗口 | `tempfile::Builder::tempfile_in` + `persist_noclobber`（已存在则重新读取收敛到同一密钥），文件 0600 由 `tempfile` 保证 |
| `core/security/src/backup.rs` | 手写 `private_write` 非原子；`create_backup`/`restore_backup` 用 `fs::copy` 直接覆盖 | `write_private_atomic`（临时文件 + `sync_all` + 原子 `persist`）；备份/恢复均流式 `std::io::copy` 到临时文件再原子替换 |
| `core/store/src/anchor.rs` | 手写锚点写入 | 复用 `write_private_atomic` |
| `core/store/src/checkpoint.rs` | 元数据直写；`schedule_restore`/`import_checkpoint` 直接覆盖；`format!("{}-wal", db_path.display())` 非 UTF-8 路径有损 | 临时文件 + 原子 `persist`（导入先写临时 db/manifest → 校验签名 → 落位）；`OsString::push("-wal"/"-shm")` 生成 sidecar 路径 |
| `core/store/src/{schema,audit}.rs` | 手写 `format!("{:02x}")` 十六进制 | `data_encoding::HEXLOWER` |
| `core/store/src/diagnostics.rs` | 表名 SQL 引用靠删除引号 | 标准双引号转义（`"` → `""`） |
| `apps/server/src/local_models.rs` | `/proc/<pid>/cmdline` + 外部 `kill` 命令（Unix-only） | `sysinfo 0.40` 进程表读取 cmdline + `Process::kill()`，跨平台且不再启动子进程 |
| `core/integrations/src/lib.rs` | 测试 TLS 配置在 rustls 0.23.48+ 因 `crypto::ring::default_provider()` 弃用而 clippy 失败；改 `ServerConfig::builder()` 后 0.23.49 又把 `builder()` 弃用 | 抽出 `test_crypto_provider()`（仅该函数 `#[allow(deprecated)]` 调 `ring::default_provider()`）+ `ServerConfig::builder_with_provider(...).with_safe_default_protocol_versions()`，在 0.23.46 与 0.23.49 下 clippy `-D warnings` 均干净 |
| 新增 workspace 依赖 | — | `tempfile = "3"`（security/store）、`sysinfo = { version = "0.40", default-features = false, features = ["system"] }`（server）；`digilegacy-agent` 新增 path 依赖 `digilegacy-security` |

## 3. 发现的缺陷与加固

### 3.1 安全

- **规划器出站 SSRF / 重定向 / 响应炸弹（`core/agent/src/planner.rs`）**：规划器端点此前直接用 `reqwest` 发请求，不校验 URL、默认跟随重定向、会走系统代理且 `.text()` 无上限，与 `integrations` 的统一出站策略不一致。现请求前调用 `digilegacy_security::resolve_external_url` 并失败映射 `PlannerError::Network("规划器端点未通过出站安全校验: …")`；Client 固定 `Policy::none()` + `.no_proxy()` + `resolve_to_addrs`（固定解析结果）；响应先看 `Content-Length` 再 `take(4 MiB + 1)` 有界读取，超限报 `PlannerError::Provider`。新增测试：拒绝 302 跳转到云元数据、连接前拒绝 `169.254.169.254`。
- **响应体无上限（`core/integrations/src/lib.rs`、`apps/server/src/local_models.rs`）**：`mcp_probe_inner`、`list_llm_models`、`fetch_policy_sync_inner` 与本地模型 `http_get_local` 此前 `.text()/.json()` 全量读入。新增 `read_bounded_body(response, limit, what)` 与常量 `MAX_PROBE_RESPONSE_BYTES = 2 MiB`、`MAX_POLICY_FEED_BYTES = 8 MiB`、`MAX_PROBE_BODY`（本地探测），先看 `Content-Length` 再 `take(limit + 1)`，超限返回明确错误。
- **服务端 Host 头校验防 DNS 重绑定（`apps/server/src/main.rs`）**：读接口无需写令牌，恶意网页可通过 DNS 重绑定让浏览器以任意域名访问 `127.0.0.1:8787` 读走全部数据。新增 axum 中间件 `host_guard`（位于 `DefaultBodyLimit` 之后、`track_metrics` 之前）与 `AppState.allowed_hosts`：`Host` 为 `localhost` / `*.localhost` / 任意 IPv4/IPv6 字面量（可带端口）放行，其他主机名必须在 `DIGILEGACY_ALLOWED_HOSTS`（逗号分隔 host 或 URL）或 `DIGILEGACY_PUBLIC_URL` 的主机内，否则返回 `403 FORBIDDEN`；无 `Host` 头（HTTP/1.0 / 单测）交给路由处理。新增纯函数策略测试与路由级 403/200 测试；RUNBOOK/INSTALL 中英文档已写明反向代理 `proxy_set_header Host $host` 场景必须配置域名。
- **导出下载响应加固（`apps/server/src/main.rs`）**：`download_export` 增加 `Cache-Control: no-store`、`X-Content-Type-Options: nosniff`、`Referrer-Policy: no-referrer`、`Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`；`Content-Disposition` 文件名经 `safe_download_name` 限定为 ASCII 字母数字 `._-`（空/点开头/超 128 回退 `digilegacy-export.html`），防止引号/CRLF 逃逸。补单测覆盖正常名、注入字符串、路径穿越与空名。
- **查询串写令牌不再被接受（`web/src/platform/bootstrapToken.ts`）**：`?token=` 会经请求行进入访问日志、浏览器历史和 Referer，而文档/启动器只使用 `#token=` 片段。前端现只消费 hash 令牌；发现遗留 `?token=` 时直接 `replaceState` 清除且不保存，hash 令牌优先并同时清掉查询串令牌。更新 4 条 Vitest 覆盖“忽略并清除 query”“hash 优先并同时清除 query”。
- **策略溯源权限完整性（`contracts/commands.json`、`contracts/tools.json`）**：`policies.provenance.set` 原为 `draft`（免写令牌、免审批、MCP 暴露），Agent/MCP 可无人工审批把政策标成 `verified`，违反 draft“不落最终业务态”定义。改为 `permission: write`、`transports.mcp: false`、`agentApproval: required`，描述注明“会改变政策可信标记，写入或 Agent 调用均需人工审批；不修改政策正文”。重新生成全部派生产物；`builtin_mcp.rs` 目录文案、`contracts/mocks.json` 的 `agent.harness.status`（`{total:23, mcp:19, write:4, draft:1}`）与 MCP 分页测试（19 个工具、末页 9 个、游标边界 19/20/99 非法、不再含 `policies.provenance.set`）同步；服务端旧测试改为验证无令牌 401、带令牌成功并审计。
- **家族认领凭证轮换（`core/domains/src/claim.rs`、`core/application/src/handoff.rs`）**：新增 `claim::clear_family_secrets(conn)` 删除 `app_settings` 中全部 `claim.action.%`；`handoff_set_passcode` 在写事务内清理旧凭证，使修改/清除口令后旧页面 `claimSecret` 立即失效。新增测试 `changing_passcode_rotates_per_link_claim_secrets`（登记资产后旧 secret 提交返回 `CONFLICT`，新旧 secret 不同）。
- **KDF 盐边界（`core/security/src/crypto.rs`）**：`parse_kdf_params` 三个分支统一走 `validated_salt`：解码失败、空盐、长度 > 64 字节均拒绝；新增覆盖 v1/v2/v3 的空盐、65 字节盐、非法 base64 与 64 字节合法上限测试。
- **并发首启密钥收敛（`core/security/src/keyring.rs`）**：`load_or_create` 用临时文件写入后 `persist_noclobber`，若另一个进程已落盘则读取同一密钥；修复 parent 为空路径问题，权限 0600。

### 3.2 稳定性与测试基础设施

- **跨 crate 测试锁修复 CI 偶发失败（`core/security/src/vault.rs`、`lib.rs`）**：Dependabot PR #82 的 Rust job 失败在 `security_init_rekeys_existing_connection_secrets`（panic `VAULT_LOCKED`），根因是多个测试并行操作进程级 `MASTER_KEY`。`TEST_SERIAL`/`test_lock()` 改为无条件编译并 `#[doc(hidden)] pub` 导出，`core/application` 6 个安全测试与 `apps/server` 的 `configured_vault_blocks_reads_until_password_unlocks` 首行取锁串行化；异步测试按 Clippy 要求标注 `#[allow(clippy::await_holding_lock)]` 并注释原因。
- **rustls 弃用 API 修复（`core/integrations/src/lib.rs`）**：Dependabot PR #84 升级 rustls 0.23.49 后 clippy `-D warnings` 失败（0.23.48 起 `ring::default_provider()` 因无后量子算法被弃用；若改用 `ServerConfig::builder()` 在 0.23.49 又被弃用）。最终 `test_crypto_provider()` 仅在自身 `#[allow(deprecated)]` 调 `ring::default_provider()`，`test_server_config` 用 `ServerConfig::builder_with_provider(...).with_safe_default_protocol_versions()`；本地分别以 rustls 0.23.46 与临时 `cargo update --precise 0.23.49` 跑 `cargo clippy -p digilegacy-integrations --all-targets -- -D warnings` 均通过。
- **原子写入与崩溃安全**：见 §2；`sync_all` + 同目录 `persist` 避免断电留下半截文件；备份恢复不再直接覆盖正在使用的数据库文件内容。
- **`diagnostics` SQL 引用**：标准 SQL 双引号转义替换裸删引号，避免表名含引号时生成非法 SQL。
- **Checkpoint sidecar 路径**：以 `OsString` 拼接 `-wal`/`-shm`，非 UTF-8 路径不再被 `display()` 破坏。

### 3.3 契约与测试同步

- `apps/mcp/src/main.rs` 的 MCP 工具数、分页断言、非法游标列表和“不得暴露溯源工具”断言同步到 19 个工具；`apps/mcp/tools.generated.json`、OpenAPI、`core/contracts`、`apps/server/src/generated.rs`、`web/src/platform/generated/*` 均由 `node tools/generate.mjs` 重新生成。
- `core/application/src/builtin_mcp.rs` 与 `contracts/mocks.json` 的内置 MCP 目录文案改为“19 个只读/草稿工具；4 个写工具（含政策溯源）”。
- `docs/operations/{RUNBOOK,INSTALL}.md` 与中文对应文档新增 `DIGILEGACY_ALLOWED_HOSTS`、Host 校验与查询串令牌说明。

## 4. 未替换 / 暂缓评估（有理由）

| 代码 | 候选库 | 暂缓理由 |
|---|---|---|
| `apps/server/src/local_models.rs` 下载模型 | `reqwest` 替代外部 `curl` | ModelScope CDN 拒绝部分 TLS 指纹，`curl` 当前最稳；换库需重新验证下载链路与进度解析，暂缓。 |
| `core/application/src/deliver.rs` 离线 HTML 模板 | `minijinja` / `askama` | 与 R8 结论一致：安全关键产物、字节级校验和测试锁定输出，插值已统一走 `html_escape`。 |
| `apps/server/src/main.rs` 静态文件回退 | `tower-http` `ServeDir` | 与 R8 结论一致：需保留 SPA 回退与 `%`/`..`/`\` 拒绝规则。 |
| `web/src/platform/client.ts` | `@tanstack/vue-query` | 与 R8 结论一致：体积与全局缓存语义改造成本高。 |
| `chrono` | `time` | 上游 unmaintained 警告暂无修复版本；迁移改变时间语义，保留并记录。 |
| `core/security/src/keyring.rs` 文件密钥 | OS keyring crate | 有意保持无桌面依赖的跨平台文件密钥设计。 |
| `deliver.export` / `agent.runs.plan` / `jobs.cancel` / 保险库解锁类命令的 `draft` 权限 | — | 逐一评估后认定属会话/草稿语义（不落最终业务态），保持 `draft`；只有 `policies.provenance.set` 会改可信标记，已收紧。 |

## 5. 验证结果

- `cargo audit`：**0 vulnerabilities**（1 warning：`chrono 0.4.46` unmaintained，RUSTSEC-2026-0543，无修复版本）
- `npm audit`（web）：**0 vulnerabilities**
- `ruff check tools/ --select F,E9,B023`：**All checks passed**
- 契约：**79 命令 / 23 工具 / 102 schema / 21 错误码**；mock 56/79 覆盖、56/56 符合；版本锁 Cargo == web/package.json == 0.0.63；`node tools/generate.mjs --check`、`contract-check`、`arch-check` 均通过
- Rust：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets -- -D warnings` 通过；`cargo test --workspace` **307 passed / 0 failed**（14 个测试二进制）
- Web：`vue-tsc --noEmit` 干净；`vitest run` **33 文件 / 173 测试全过**；`npm run build` 通过；`web-budget` OK（全量 verify 时实测 entry 186.21/188 KB、JS gzip 257.49/260 KB、CSS gzip 52.01/53 KB、总 gzip 309.50/312 KB；合并 PR #82/#85 后 GitHub CI 在 `2bfbdb1` 实测 entry 185.76/188 KB、JS gzip 255.62/260 KB、CSS gzip 52.01/53 KB、总 gzip 307.63/312 KB）
- 浏览器门禁：`tools/visual/gate.py` **15 路由 / 0 失败**，`webgl`、`fallbacks`、`api`、`localModel`、`mobileAgent` 全 true，`pass: true`
- 无头 Chromium 自查（本机真实服务 + 临时保险库 + demo 数据）：
  - `/?tab=all&token=leaked-query-token#section` → 地址栏变为 `/overview?tab=all#section`，`sessionStorage` 无 token，`?token=` 未被保存，0 页面错误；
  - `/#token=<token>` → 地址栏变为 `/overview`，token 写入 `sessionStorage`，总览页正常渲染（h1 正常、无横向溢出），0 页面错误；1440×1000 截图 `/tmp/r9_query_token_scrub.png`、`/tmp/r9_fragment_token.png` 已人工查看确认布局正常；
  - 同一服务上 `Host: evil.example` 返回 `403` 且正文含 `FORBIDDEN`，`Host: localhost:<port>` 与 `Host: 127.0.0.1:<port>` 返回 `200`。

### 5.1 最终门禁输出（`./tools/verify.sh`，在 `2ae5a44` 上运行；合并 PR #82/#85 后的 Web 预算与 CI 见 §5 与 §6）

```
== contracts ==
contract check: 79 commands, 23 tools, 102 schemas, 21 error codes
arch-check: OK
- version lock: Cargo.toml == web/package.json (0.0.63)
== ops tools ==   (py_compile 24 个脚本通过)
== rust ==        (fmt --check + clippy -D warnings + cargo test --workspace 307 passed / 0 failed, 14 test binaries)
== web ==         (vue-tsc + vitest 33 files / 173 tests + build + web-budget OK: entry 186.21/188 KB, JS gzip 257.49/260 KB, CSS gzip 52.01/53 KB, total gzip 309.50/312 KB)
== browser gate ==
{"routeChecks": 15, "routeFailures": 0, "webgl": true, "fallbacks": true, "api": true, "localModel": true, "mobileAgent": true, "pass": true}
verify: OK
EXIT:0
```

## 6. CI 与 Dependabot PR 复核

- **PR #82**（`web/package.json` + `web/package-lock.json`，7 项依赖更新）：Web 与 Contracts job 通过，Rust job 失败根因是 `core/application` 测试并行操作进程级 `MASTER_KEY` 导致 `VAULT_LOCKED`（flaky）。本轮的跨 crate `test_lock()` 串行化修复已进 main；PR 合并后 Web 变更与当前代码无冲突。
- **PR #84 / #85**（`Cargo.lock` 更新：chrono 0.4.46、rcgen 0.14.12、rustls 0.23.49、sha2 0.11.3、tokio 1.55.1、tracing 系列、windows 系列）：Rust job 失败在 rustls 0.23.49 弃用 `crypto::ring::default_provider()`；首版改成 `ServerConfig::builder()` 后 rebase 出的 PR #85 又在 0.23.49 因 `builder()` 弃用失败。最终方案见 §2/§3.2（`builder_with_provider` + 窄范围 `allow(deprecated)`），已用 0.23.46 与 0.23.49 双版本本地 clippy 验证，并再次 `@dependabot rebase`。
- **最终处理结果**：PR #82 rebase 到 `d80fd71` 后三项 CI 全绿，已 squash 合并为 `1376842`（main CI / Pages success）；PR #84 由 Dependabot 重建为 PR #85，`2ae5a44` 的兼容 helper 推上 main 后通过 GitHub `update-branch` 把 main 合入 PR 分支，PR #85 三项 CI 全绿并 squash 合并为 `2bfbdb1`（chrono 0.4.46、rustls 0.23.49、tokio 1.55.1 等；main CI / Pages success，无开放 PR）。合并后在 `2bfbdb1` 本地复跑 `cargo clippy --workspace --all-targets -- -D warnings` 与 `cargo test --workspace` 均通过（307 passed / 0 failed）。
- 两个 PR 的 `Dependabot auto-merge` workflow 均为既有 `startup_failure`（与代码无关），因此用 GitHub API 手动 squash 合并。
