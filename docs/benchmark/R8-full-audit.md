# R8 · 全仓缺陷扫描与「能交给库就不手写」替换（2026-12-31）

> 用户指令：先把所有部分的 bug 全部找到并处理，全部代码做扫描检查；凡是能找到库、更好的外部依赖或开源项目来替代的手写实现，直接替换，不要手写。
>
> 本轮不改对外契约：仍为 **79 命令 / 23 工具 / 102 schema / 21 错误码**，版本锁 0.0.63。R1–R7 的机制学习结论不变，本笔记只记录审计、修复与依赖替换。

## 1. 审计范围与方法

| 面 | 方法 | 结果 |
|---|---|---|
| Rust 依赖漏洞 | `cargo audit`（升级前） | 5 个漏洞 + 1 个 unmaintained 警告 + yanked 版本 |
| Node 依赖漏洞 | `npm audit`（web 与根工具链） | 4 个 moderate dev 漏洞 → 修复后 0 |
| Rust 代码 | `cargo clippy --workspace --all-targets -- -D warnings` + 额外风险 lint（`unwrap_used/expect_used/string_slice/integer_division/cast_*`）逐条复核 | 无测试外实质 panic 点；修复 2 个 clippy 回归 |
| Rust 测试 | `cargo test --workspace` | 全绿（见 §5） |
| Python 工具脚本（30 个） | `ruff check tools/` + `pyflakes tools/` + AST 裸 `except` 扫描 | 37 处循环闭包延迟绑定（B023）已修复；无裸 except；未使用导入/变量仅清理登记 |
| 前端 | `vue-tsc --noEmit`、`vitest run`、`npm run build`、`tools/bench/web-budget.mjs`、浏览器 gate + 无头截图自查 | 全绿（见 §5） |
| 契约门禁 | `node tools/generate.mjs --check`、`node tools/contract-check.mjs`、`node tools/arch-check.mjs` | 通过，计数不变 |

## 2. 依赖漏洞与升级

| 依赖 | 升级 | 解决的问题 |
|---|---|---|
| `rusqlite` 0.40 → 0.44（`libsqlite3-sys` 0.41，`sqlcipher-src` 422） | workspace | CVE-2026-119375（SQLite） |
| `serde` / `serde_core` / `serde_derive` 1.0.229 → 1.0.230 | workspace（yanked 版本） | 拉回非 yanked 版本 |
| `serde_json` 1.0.154 → 1.0.158 | workspace | RUSTSEC-2026-0649 / 0650 / 0659 |
| `url` 2.5.8 → 2.5.9 | workspace | RUSTSEC-2026-0592 |
| `npm audit fix`（web，dev 依赖） | `web/package-lock.json` | 4 个 moderate → 0 |
| 新增运行时依赖 | `@vueuse/core` 15.1、`focus-trap` 8.2、`escape-html` 1.0、`js-base64` 3.9 | 替换手写实现（§4） |
| 新增根工具链依赖 | `ajv` 8.21、`ajv-formats` 3.0（`package.json` / `package-lock.json`） | 替换手写 JSON Schema 校验器（§4） |

**保留项**：`chrono 0.4.45` 仍有 RUSTSEC-2026-0543（unmaintained）警告，上游暂无修复版本。全仓日期格式化/解析深度依赖 `chrono` 的 `DateTime<Utc>` / `FixedOffset` 与 serde 形状，迁移 `time` 会改动持久化时间语义与解析边界，风险远大于收益，本轮保留并记录为已知警告（`cargo audit` 记录 0 漏洞 + 1 警告）。

## 3. 发现的缺陷与加固

### 3.1 安全（SSRF / 备份 / 分享页）

- **外部 URL / IP 校验绕过（`core/security/src/vault.rs`）**：原手写 `host_and_port` / `host_from_authority` 不识别反斜杠、userinfo、控制字符，IPv4-mapped 只处理 `::ffff:a.b.c.d` 一种，`::169.254.169.254`、`64:ff9b::a9fe:a9fe`（NAT64）、`2002::/16`（6to4）等可绕过私网/链路本地拦截。改为 `url::Url` 解析（`parse_external_url`），拒绝反斜杠/userinfo/控制字符并规范化 host；`resolve_external_url` 用 `port_or_known_default()`；`ipv4_from_v6` 覆盖 IPv4-mapped、IPv4-compatible、NAT64、6to4 与 IPv4 `0.0.0.0/8`。新增回归测试 `url_parser_hardening_rejects_browser_confusion_and_embedded_ipv4`。
- **备份校验与内存占用（`core/security/src/backup.rs`）**：`sha256_file` 改为 64 KiB 流式哈希；`create_backup` 用 `fs::copy` 不再把整库读进内存并设 0600；`verify_backup` 的 MAC 改为 `HEXLOWER.decode` + HMAC `verify_slice`（常量时间）。
- **分享套件 XSS（`core/security/src/shares.rs`）**：删除手写 `html_escape`，统一 `html_escape::encode_quoted_attribute`（`pretty_created_at` 也转义）。
- **HTML 渲染转义（`core/render/src/lib.rs`）**：`escape_html` 改用 `html_escape::encode_quoted_attribute`（fuzz 要求 `< > & " '` 全转义）。

### 3.2 协议与解析

- **SMTP 客户端（`core/integrations/src/lib.rs`）**：整套手写 SMTP 状态机（greet/EHLO/STARTTLS/AUTH/read_response/TLS 构造/引号可打印解码）替换为 `lettre 0.11`（`Async` 不启用，阻塞 `SmtpTransport`）；`SmtpTarget::parse` 改用 `url::Url`（保留无 scheme→25、`smtp://`→587、`smtps://`→465，拒绝 userinfo/path）；多地址逐个 `resolve_tcp_host` 建连（保留内网目标过滤与自签证书 `extra_roots`）；保留 `pub fn send_smtp` 行为与测试用的 EHLO/AUTH 广告模拟；`decode_hex` 改 `HEXLOWER_PERMISSIVE`。
- **邮箱校验（`core/domains/src/plan.rs`、`release.rs`）**：`clean_email` 改用 `email_address::EmailAddress` 解析并保留「域名必须含点」的旧语义（`foo@bar` 仍无效）。
- **HTTP 表单/MIME/静态类型（`apps/server/src/main.rs`）**：删除手写 `form_decode`/`escape_family_text`/`static_mime`，分别改用 `url::form_urlencoded::parse`、`html_escape`、`mime_guess`（`text/*`、`json/js/xml/manifest+json` 补 charset）。
- **附件 MIME 与哈希（`core/application/src/attachments.rs`）**：`sanitize_mime` 改用 `mime` crate 解析并拒绝通配符；`file_sha256` 改 `HEXLOWER.encode`。
- **统一十六进制编码**：`core/domains/handoff.rs`、`core/store/{lib,cipher_migrate}.rs`、`apps/server/local_models.rs` 的手写 `format!("{:02x}")` 全部改 `data_encoding::HEXLOWER`。
- **工具脚本 JSON Schema 校验（`tools/contract-check.mjs`）**：原手写 ~290 行子集校验器改为 `Ajv2020`（`ajv/dist/2020`）+ `ajv-formats`；全部 102 schema 以 `$id` 注册、相对 `$ref` 解析、编译全部、校验 56 条 mock；保留原静态作者检查与 3 条反向自测；`verify.sh` 与 CI contracts job 加 `npm ci`。

### 3.3 Bug 修复

- **IPv6 端点显示（`core/application/src/connections_health.rs`）**：`host_port` 对未加括号的 IPv6 主机补 `[host]:port`，避免 `::1:11434` 歧义。
- **本地模型下载覆盖（`apps/server/src/local_models.rs`）**：rename 前先 `remove_file`，修复 Windows 目标存在时覆盖失败；`active_port` 改用 `url::Url` 取端口。
- **交接过期提示（`core/domains/src/handoff.rs`）**：`resolve` 区分「自创建起超过 90 天未打开」与「超过 30 天未活跃」，不再混为同一句过期提示。
- **交付物哈希（`core/application/src/deliver.rs`）**：`hash()` 改 `HEXLOWER.encode(Sha256::digest)`。
- **前端对话框焦点（`web/src/app/dialogFocus.ts`）**：手写 focusable 收集/Tab 回绕/焦点还原替换为 `focus-trap`（`delayInitialFocus:false`、`escapeDeactivates:false`、`returnFocusOnDeactivate:false`，自行按 `restoreFocus` 还原 opener；`onBeforeUnmount` 清理；generation 号防异步竞态）。 **实测修复**：`v-if` 渲染的浮层（如命令面板）在关闭时先卸载组件、`open` watcher 来不及运行，旧实现与首版替换都会把焦点掉到 `body`；现于 `onBeforeUnmount` 也执行 `restorePrevious()`，真实 Chromium 中验证 Escape 后焦点回到「搜索或命令」按钮（新增单测「unmounts while open」）。
- **前端 reduced-motion（`web/src/shared/useReducedMotion.ts`）**：手写 `matchMedia` 订阅替换为 VueUse `usePreferredReducedMotion` 的 `computed` 薄封装，API 仍返回 `ComputedRef<boolean>`。
- **Python 工具循环闭包（`tools/visual/gate.py`、`live_smoke.py`、`responsive_056..063.py`）**：`page.on(...)` 的 lambda/嵌套函数在循环内闭包捕获循环变量（latent late-binding bug），统一用默认参数绑定到当次迭代的 `errors` / `dark_errors` / `console_errors` / `api_errors` / `page_errors` 列表。
- **浏览器门禁 GL 启动参数（`tools/visual/gate.py`）**：Chromium 146 在 `--use-gl=angle --use-angle=swiftshader` 下只发出 16 张场景纹理中的前 6 张请求（WebGL 场景卡在 `loading`，等待 `.hs-stage[data-webgl=ready]` 超时）；改为 `--use-gl=swiftshader --enable-unsafe-swiftshader --ignore-gpu-blocklist` 后 16 张纹理全部加载、15 路由门禁通过（`webgl/fallbacks/api/localModel/mobileAgent` 全 true）。

## 4. 手写 → 库替换总表

| 位置 | 原手写实现 | 替换为 |
|---|---|---|
| `core/integrations/src/lib.rs` | SMTP 协议状态机、MIME 解码、URL 解析 | `lettre`、`url`、`base64`/`data-encoding` |
| `core/security/src/vault.rs` | authority/host 解析、IPv6 内嵌 IPv4 判定 | `url::{Url, Host}` + 完整 IPv4-mapped/NAT64/6to4 判定 |
| `core/security/src/{backup,shares}.rs` | hex、HTML 转义、hex 解码 MAC | `data-encoding`、`html-escape`、`hmac::verify_slice` |
| `core/render/src/lib.rs` | `escape_html` | `html_escape` |
| `core/domains/src/{plan,release}.rs` | 邮箱校验 | `email_address` |
| `core/domains/src/handoff.rs`、`core/store/*`、`apps/server/local_models.rs`、`core/application/{deliver,attachments}.rs` | 手写 `{:02x}` hex | `data_encoding::HEXLOWER` |
| `core/application/src/attachments.rs` | MIME 字符串判断 | `mime` crate |
| `apps/server/src/main.rs` | `form_decode`、`escape_family_text`、`static_mime` | `url::form_urlencoded`、`html-escape`、`mime_guess` |
| `tools/contract-check.mjs` | 手写 JSON Schema 子集校验器 | `ajv` + `ajv-formats` |
| `web/src/shared/useReducedMotion.ts` | 手写 matchMedia 监听 | `@vueuse/core` `usePreferredReducedMotion` |
| `web/src/app/dialogFocus.ts` | 手写 focusable/Tab 陷阱 | `focus-trap` |
| `web/src/features/{first-day,quick-check}/firstDayPack.ts` | 手写 HTML 转义（两处重复） | `escape-html` |
| `web/src/platform/download.ts`、`web/src/features/assets/AssetAttachments.vue` | 手写 chunked `btoa`/`atob` | `js-base64` |

**前端依赖体积变化**：`entryRawKb` 166→188（实测 185.91，focus-trap+tabbable 约 15 KB raw + VueUse 依赖链）、`totalJsGzipKb` 248→260（实测 257.44）、`totalGzipKb` 301→312（实测 309.46），`totalCssGzipKb` 53 不变（实测 52.01）；`tools/bench/budgets.json` 的 `_note` 已记录两段 R8 说明。

## 5. 验证结果

- `cargo audit`：**0 vulnerabilities**（1 warning：`chrono 0.4.45` unmaintained，RUSTSEC-2026-0543，无修复版本）
- `npm audit`（web）：**0 vulnerabilities**
- `ruff check tools/ --select F,E9,B023`：**All checks passed**（30 个 Python 工具脚本；verify 后另清理 4 处未使用导入与 gate.py 1 处未使用局部变量，py_compile 与 gate 复跑通过）
- 契约：**79 命令 / 23 工具 / 102 schema / 21 错误码**；mock 56/79 覆盖、56/56 符合；版本锁 Cargo == web/package.json == 0.0.63；Ajv `contract-check: OK`
- Rust：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets -- -D warnings` 通过；`cargo test --workspace` **300 passed / 0 failed**（23 个测试二进制）
- Web：`vue-tsc --noEmit` 干净；`vitest run` **33 文件 / 172 测试全过**；`npm run build` 通过；`web-budget` OK（entry 186.04/188 KB、JS gzip 257.44/260 KB、CSS gzip 52.01/53 KB、总 gzip 309.46/312 KB）
- 浏览器门禁：`tools/visual/gate.py` **15 路由 / 0 失败**，`webgl`、`fallbacks`、`api`、`localModel`、`mobileAgent` 全 true，`pass: true`（使用修正后的 `--use-gl=swiftshader --enable-unsafe-swiftshader` 参数）
- 无头 Chromium 自查：命令面板点击打开后焦点进入搜索输入框、Shift+Tab 在面板内回绕到末尾快捷动作、Escape 关闭后焦点回到 `.search-trigger` 按钮；桌面 1440×1000 与手机 390×844 总览截图（`/tmp/r8_gate_shots/desktop-overview.png`、`mobile-overview.png`）显示页面正常、3D 交接箱 `data-webgl="ready"`、无横向溢出；命令面板截图 `/tmp/r8_palette.png` 正常。

### 5.1 最终门禁输出（`./tools/verify.sh`）

```
== contracts ==
contract check: 79 commands, 23 tools, 102 schemas, 21 error codes
arch-check: OK
- version lock: Cargo.toml == web/package.json (0.0.63)
== ops tools ==   (py_compile 24 个脚本通过)
== rust ==        (fmt --check + clippy -D warnings + cargo test --workspace 300 passed)
== web ==         (vue-tsc + vitest 33 files / 172 tests + build + web-budget OK)
== browser gate ==
{"routeChecks": 15, "routeFailures": 0, "webgl": true, "fallbacks": true, "api": true, "localModel": true, "mobileAgent": true, "pass": true}
verify: OK
EXIT:0
```

> 备注：门禁全绿之后只做了「未使用 Python 导入/变量」的清理（`drill_scenario.py`、`live_smoke.py`、`ollama_smoke.py`、`procedures.py`、`gate.py`），随后重跑 `py_compile`、`ruff --select F,E9,B023` 与 `gate.py` 均通过；前端与 Rust 产物未再改动。

## 6. 未替换 / 暂缓评估（有理由）

| 代码 | 候选库 | 暂缓理由 |
|---|---|---|
| `apps/server/src/main.rs` 静态文件回退 | `tower-http` `ServeDir` | 现实现已做 `%`/`..`/`\` 拒绝 + 规范化防 symlink 逃逸 + SPA 回退 + 缓存头；`ServeDir` 无法直接满足 SPA 回退与自定义拒绝规则，且需调整 fallback 类型与测试，收益低风险高。 |
| `core/application/src/deliver.rs` 离线包 HTML 模板 | `minijinja` / `askama` | 离线包是安全关键产物（零脚本、自校验块、转义边界），模板重写会改变字节级输出与校验和测试；当前所有插值已走 `html_escape`，保留并继续由测试锁定。 |
| `web/src/platform/client.ts` 手写 fetch/缓存层 | `@tanstack/vue-query` | 体积（约 +12–15 KB gzip）与全局缓存语义改造远超本轮预算；现有层已覆盖 token、离线错误、SSE 与单飞请求。 |
| `web/src/platform/types.ts` 手写领域类型 | typeshare / specta（Rust→TS 生成） | 与 R6 结论一致：事实源为 `contracts/*.json`（4 种语言共用），不从 Rust 反向生成；若改由 schema 生成 TS 留待单独批次。 |
| `chrono` | `time` | 上游 unmaintained 警告暂无修复版本；迁移会改变时间序列化与解析边界，暂保留，记入已知警告。 |
| `core/security/src/keyring.rs` 文件密钥 | OS keyring crate | 现有文件密钥（0600）是跨平台无桌面依赖设计，换 OS keyring 会改变部署与测试前提，非缺陷。 |

## 7. 与既有文档口径的差异

- `docs/benchmark/R6-frontend-eng.md` §6 第 3 条曾写「不加入 VueUse / Pinia / naive-ui / reka-ui / shadcn-vue 依赖」，本轮按用户「能用库替代就不要手写」的要求改为直接依赖 `@vueuse/core` 与 `focus-trap`（保留薄封装与原有 API），预算相应上调并记录。Pinia / naive-ui / reka-ui / shadcn-vue 仍未引入（无对应的手写缺口）。
- `docs/plan/06-项目管理与缺口登记.md` C-21 的「NOT ADOPT（过程宏）」仍适用；contract-check 原有的手写校验器已替换为 Ajv，OpenAPI 页面服务化仍 OPEN。
