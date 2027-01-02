# Changelog

## [Unreleased]

### 新增

- **使用者视角体验改版（R10）。** 空库首次进入不再先看到 22 分、“0 项中 0 项完整”、空图表和指向空工作的按钮，而是只渲染一个平静的首次引导区（`.firstrun`）：唯一主按钮“从空白开始：登记第一项资产”跳到 `/assets?new=1` 并自动展开新增资产表单，次按钮“2 分钟体检”，右侧三步卡（登记一项资产→指定交给谁→开启安全签到），隐私三要点，样例家庭降为折叠线以下的紧凑体验条（保留 `载入样例家庭` 按钮与 `.demo-auth-hint`，`quick_start.py` 仍通过）。已有数据的总览主按钮按 `nextItems[0].path` 直达真正卡点，不再固定跳 `/planning`；“查看审批”只在有 0 条以上待审批时显示；不可自动修复时体检摘要改用无“0 项可修”措辞。面向用户的术语全量替换（中英文与后端/mock 同步）：`DMS`/`触发链`/`布防`→`安全签到`/`守护中`，`Agent`→`智能助手`，`比赛演示模式`→`样例体验`，`Store`/`HTTP write`/`DIGILEGACY_API_TOKEN`→保险库 / 修改授权 / 写令牌，`新建运行`/`运行定义`/`工具目录`→`开始新任务`/`这次想做什么`/`可用能力`；导航 `应急`→`指南`。设置默认落地 **安全与数据**（`/settings/security`），标签改为 `安全与数据 / 连接与通知 / 高级`，连接页把通知渠道引导移到本地模型面板之前，安全/连接提示去掉环境变量与 CLI 命令名。手机端资产页把筛选器与清单/空状态排在“家庭构成”图之前（桌面顺序不变）。中英文字典仍各 1020 键；entry 预算 188→190 KB（实测 188.95）。完整报告：`docs/benchmark/R10-ux-review.md`。

- **深度安全检查与第二轮库替换（R9）。** 规划器端点接入与 integrations 相同的出站策略（`resolve_external_url`、固定解析、禁重定向、禁系统代理、4 MiB 响应上限）；MCP 探测、模型列表、政策同步与本地模型探测的 HTTP 读取全部有界（2/8 MiB 及本地上限）。服务端对非白名单 `Host` 返回 `403 FORBIDDEN` 防 DNS 重绑定（放行 `localhost`、`*.localhost`、IP 字面量、`DIGILEGACY_ALLOWED_HOSTS` 与 `DIGILEGACY_PUBLIC_URL` 的主机）；导出下载增加 `no-store`/`nosniff`/`no-referrer`/CSP 响应头并清洗 `Content-Disposition` 文件名；控制台不再接受 `?token=` 查询串令牌（发现即清除、不保存）。`policies.provenance.set` 从 `draft` 收紧为 `write`、强制 Agent 人工审批、不再通过 MCP 暴露（MCP 工具 20→19、写 3→4、草稿 2→1；生成物、harness mock 计数、内置目录与 MCP 分页测试同步）。修改/清除家人领取口令后轮换全部按链接的 `claim.action.*` 凭证；KDF 解析在 v1/v2/v3 均拒绝空盐与超过 64 字节的盐。密钥环首次启动改用 `tempfile` + `persist_noclobber`；备份/恢复/锚点/检查点均为私有临时文件原子写入；检查点 sidecar 路径保留非 UTF-8 文件名；表名引用按 SQL 双引号规则转义；十六进制统一 `HEXLOWER`；本地模型侧车进程识别/终止改用 `sysinfo`，不再读 `/proc` 或调用外部 `kill`。跨 crate `test_lock()` 串行化进程级保险库测试（修复 PR #82 的 CI 偶发失败）；rustls 测试辅助改用 `ServerConfig::builder_with_provider()`，仅对 `ring::default_provider()` 做窄范围 `#[allow(deprecated)]`，在 rustls 0.23.46 与 0.23.49 下都能无警告通过（修复 PR #84/#85 的 clippy 失败）。完整报告：`docs/benchmark/R9-deep-audit.md`。

- **Shamir 恢复份额成为完整可用流程（补齐 SEC-03）。** `security.shares.create` 把保险库数据密钥拆成 2–10 份可打印份额（可选共享口令），一次返回份额码与可打印恢复包 HTML；数据库只保存恢复元数据（门限、份数、批次指纹、生成时间、口令标记、KDF 盐）——份额不落库。`security.shares.recover` 用任意门限份份额重建密钥，经保险库校验器确认后解锁会话，与恢复码共用同一把解锁限速器。已接入契约（76 命令 / 100 schema）、`POST /api/v1/security/shares` 与 `POST /api/v1/security/shares/recover`、CLI（`digilegacy-cli security shares create|recover`）、设置 → 安全与数据 新增「恢复份额（Shamir 恢复包）」面板（份额只显示一次、可打印/下载 HTML），以及锁屏新增「使用恢复份额」解锁模式。

- **签到提醒与阶梯式继承人通知（R2 对标批次）。** `plan::evaluate` 现在会给持有人入队签到提醒（`trigger.remind`，到期前 7 天 / 1 天两档）并在触发启动时发超期通知（`trigger.overdue`）；每个签到周期靠 `trigger_events`（`remind.7d` / `remind.1d`）与 `(trigger_event_id, recipient)` 唯一键去重，不改 schema。stage 1–3 会向继承人 / 紧急联系人入队 `trigger.stage1..3` 阶梯通知，正文只说明阶段，不含链接、口令或资产信息。
- **邮件一键签到链接 + 两步确认（防邮件预取）。** 新增公开路由 `/checkin/{token}`：GET 只渲染「我一切安好，确认签到」按钮（扫描器预取不改状态），POST 才完成签到。令牌只以 SHA-256 摘要存进 `app_settings`（`checkin.token`），每次提醒轮换、任何一次成功签到（控制台或链接）即清空。新增 `core/domains/src/checkin.rs`（`issue_token` / `verify_token` / `clear_token` / `checkin_url`）、`Application::checkin_via_token` / `checkin_link_state`；失效链接返回 410「签到链接已失效」。
- **持有人提醒邮箱。** `plan.profile.set` 新增可选 `email`（省略保留原值、空串清空），`plan.output.json` 增加 `holder.email`；规划页资料表单新增「提醒邮箱（可选）」+ 前端格式校验并展示在持有人卡片；触发卡片脚注说明提醒节奏（中英各 +6 键，982 → 988）。

- **离线交接包现在可以自证（R3 对标批次）。** 导出的单文件 HTML 页脚新增自校验块：「内容自校验（SHA-256）」+ 64 位校验和 + 一行 `sha256sum` 自检方法。校验和是对「整份文档（校验位写成 64 个 0 时）」求的，任何人把显示值改回 64 个 0 再算一遍哈希即可比对——正文被改任何一个字等式都不成立；不需要第二个文件、脚本或联网。页面仍为零脚本、内联 CSS（无 `<link>`/`<img>`/`@import`/`url(`/`<iframe>`/`<form>`），并有新测试断言。
- **持有人能看到导出文件的 SHA-256。** 在「家人领取」点「下载离线交接包」后，离线框内显示「文件 SHA-256：…」（取自导出任务结果，轮询合并），持有人可对下载文件跑 `sha256sum` 确认没损坏或被换。新增 i18n 键 `handoff.offline.hash`（988 → 989），未新增 CSS。

- **审计链校验 + 库外锚点（R4 对标批次，参照 immudb 客户端审计器）。** 新命令 `audit.verify`（read）重新校验哈希链，并把链头与数据库目录里的 `audit-anchor.json` 比对——锚点故意放在数据库之外，这样用旧库覆盖恢复时证明不会跟着回滚。锚点状态为 `created / advanced / ok / rollback / none`；锚定条目不见了或哈希变了时返回 `valid:false, chainValid:true, anchorStatus:"rollback"`，并**保留旧锚点不覆盖**。`audit.reanchor`（write）只在链本身完整时才允许显式接受当前链头（链断返回 `CONFLICT`），先记一条 `audit.reanchor` 审计，再把含它的新链头写成锚点。已接入 `POST /api/v1/audit/verify`、`POST /api/v1/audit/reanchor`、CLI `audit verify` / `audit reanchor --allow-write`，以及设置 → 安全与数据 审计卡片的「校验审计链 / 以当前链头重新锚定」红色回滚提示。契约：**79 命令 / 102 schema**（`audit.verify.output.json` 两条命令共用，另加 3 个 mock fixture）。
- **检查点恢复演练（R4）。** `security.checkpoint.drill`（read）先校验检查点文件，再恢复到一次性的 `digilegacy-drill-<pid>-<纳秒>` 临时目录，用与线上相同的 `Store::open`（含 SQLCipher 密钥与 schema 迁移）打开，跑 `integrity_check()`、`schema_version()`、`table_count()`、`verify_audit_chain()`，最后删除临时目录——线上数据库完全不碰。返回 `{id, ok, integrity, schemaVersion, tables, auditValid, auditChecked, auditHead}`。已接入 `POST /api/v1/checkpoints/{id}/drill`、CLI `security drill <id>`，以及 BackupPanel 每行的「恢复演练」按钮（`演练通过 / 演练失败` 胶囊 + 明细行；中英各 +15 键，989 → 1004；未新增 CSS）。

- **MCP 服务端升级到 2026-07-28 规范形状（R5 对标批次，参照 rust-sdk / rmcp）。** `apps/mcp/src/main.rs` 现在通过 `initialize` 协商协议：请求版本在 `2024-11-05 / 2025-03-26 / 2025-06-18 / 2025-11-25` 内就原样回显，其余（含没有握手阶段的 `2026-07-28`）回退 `2025-11-25`，并附 `instructions`。通知（无 `id`）永不应答；坏消息体 `-32600`、坏 JSON `-32700`；`capabilities` 只声明 `tools`，所以删掉了 `resources/list` 捷径（`-32601`）。`tools/list` 分页（每页 10 个、十进制 `cursor`、非法游标 `-32602`）。未知工具与非对象 `arguments` 是 JSON-RPC `-32602`；业务失败保持 `isError:true` 结果体带 `{code,message}`；成功的对象结果在 pretty text 之外再带 `structuredContent`。请求 `params._meta` 声明 2026-07-28 内联生命周期（`io.modelcontextprotocol/protocolVersion >= 2026-07-28` + `clientCapabilities`）时结果补 `resultType:"complete"`，`tools/list` 另补 `ttlMs:60000` + `cacheScope:"private"`；未知版本回 `-32022` 并带 `{requested, supported}`；新增 `server/discover`（5 个版本、capabilities、`ttlMs:0`、`cacheScope:"private"`、`_meta["io.modelcontextprotocol/serverInfo"]`）。旧版对端看到的字节形状保持不变。`tools/generate.mjs` 给全部 20 个 MCP 工具写入 `outputSchema`（仅对象根）与 `annotations.openWorldHint:false`（`cargo test -p digilegacy-mcp`：新增 10 个单测）。
- **本机模型探测读懂 Ollama 与 llama.cpp 的状态（R5）。** `apps/server/src/local_models.rs` 保留 `/v1/models` 主路径，另加按服务区分的探针：Ollama 先问原生 `/api/tags`（模型列表 + `modelDetails{parameterSize, quantization, family, sizeBytes}`）与 `/api/version`（设置页卡片显示 `v0.5.7`），失败退回 `/v1/models`；`/v1/models` 返回 401/403 时标记 `status:"auth_required"` 而不是整条服务消失（`llama-server --api-key …`）；`/v1/models` 其它失败再探 `/health`——200 表示 `status:"ready"`（模型列表为空），503 且正文含 “loading” 表示 `status:"loading"`。探测只走 loopback、不跟随重定向（`Policy::none()`）、响应体超过 512 KiB 判失败。服务对象新增可选字段 `probe`（`ollama-tags / openai-models / health`）、`status`、`version`、`modelDetails`，旧字段不动。`core/integrations` 的 `llm_models_url` 现在去掉尾斜杠，并把粘贴的完整 `…/v1/chat/completions` 归一为 `…/v1/models`。设置 → 连接的本机服务卡片显示版本号标签与「模型正在加载…」/「该服务要求 API Key…」提示，复用 `.local-service-empty`（无新 CSS）。

- **契约夹具与 OpenAPI 文档现在像代码一样被检查（R6 对标批次，参照 typeshare / specta / utoipa）。** 新增 `tools/contract-check.mjs`：零依赖 JSON Schema 子集校验器（type/required/properties/additionalProperties/items/enum/const/长度/pattern/min-max 与同目录 `$ref`），校验全部 102 个 schema（26 处引用）并把 `contracts/mocks.json` 每条样例对回对应命令的 output schema——当场抓出 4 条过期样例（`plan.get` 缺 `holder.email` / `trigger.lastCheckIn` / `trigger.nextCheckAt`；`agent.approvals.decide` 缺 `runId` / `tool` / `createdAt`；`agent.harness.status` 缺 `skills.builtin` 与 6 条 `builtinMcp` 且工具计数陈旧；`skills.upsert` 缺 `builtin`），已全部修正；79 个命令中 56 个有样例且 56/56 符合。`tools/arch-check.mjs` 接入夹具校验并断言 `Cargo.toml` 工作区版本 == `web/package.json` 版本（0.0.63）。`contracts/openapi.json` 新增 `components.securitySchemes.bearerAuth`，38 个 write 操作全部挂 `security` 并恒带 `401 AUTH_REQUIRED`（与服务端写令牌闸门一致）；200 信封 required 补全为 `success/code/message/data/details/traceId` 且 `success/code` 用 `const`；新增 `ErrorEnvelope`（20 个错误码枚举、`data: null`），每条 4xx/5xx 按 `errors.json.http` 分组引用它；每个操作补 `x-cli / x-tool / x-mcp / x-agent` 入口互链；顶层 13 个 domain `tags`。
- **路由标题与焦点移交（R6）。** 新增 `web/src/app/routeA11y.ts` 并在 `main.ts` 路由启动前安装：把此前无人读取的 `meta.titleKey` 写入 `document.title`（「总览 · DigiLegacy」/「Overview · DigiLegacy」），切语言时同步刷新；应用内跳转后在 `#main` 不含当前焦点且无 hash 锚点时把焦点移到 `#main`（`preventScroll`）；首次进入（直接打开链接）不抢焦点。
- **`prefers-reduced-motion` 改为实时响应而非只读一次（R6，参照 VueUse `usePreferredReducedMotion`）。** 新增 `web/src/shared/useReducedMotion.ts` 订阅媒体查询 `change` 事件并在卸载时移除。`AmbientBackdrop.vue` 双向跟随：`reduce` 时取消动画帧并加 `.is-static`（`data-ambient="static"`），`no-preference` 时补绑监听、重绘并恢复播放；`HandoffScene.vue` 在系统会话中途切到 reduce 时停止 WebGL 渲染并切到静态回退图。
- **全仓缺陷扫描与依赖替换（R8）。** 依赖升级清零已知漏洞：`rusqlite` 0.40→0.44（`libsqlite3-sys` 0.41 / `sqlcipher-src` 422，CVE-2026-119375）、yanked 的 `serde`/`serde_core`/`serde_derive` 1.0.229→1.0.230、`serde_json` 1.0.154→1.0.158（RUSTSEC-2026-0649/0650/0659）、`url` 2.5.8→2.5.9（RUSTSEC-2026-0592）；`web/` 的 `npm audit` 4 个 moderate dev 漏洞→0；`chrono 0.4.45` 仍有 unmaintained 警告（上游无修复版本，迁移 `time` 会改变持久化时间语义，保留并记录）。修复缺陷：`vault.rs` 外部 URL/IP 校验改用 `url::Url`，拒绝反斜杠/userinfo/控制字符并规范化主机名，`ipv4_from_v6` 补齐 IPv4-mapped、IPv4-compatible、NAT64（`64:ff9b::/96`）、6to4（`2002::/16`）与 `0/8` SSRF 绕过判定；`backup.rs` 64 KiB 流式哈希、`fs::copy` 0600 复制、HMAC 常量时间校验；`shares.rs`/`render` 统一 `html-escape`；`connections_health::host_port` 为裸 IPv6 主机补方括号；`local_models` 下载 rename 前先删旧目标、`active_port` 改用 `url::Url`；`handoff::resolve` 区分 90 天首次打开与 30 天活跃窗口；`tools/visual` 脚本事件回调绑定循环变量（`ruff` B023，37 处）。手写改库：SMTP 状态机→`lettre 0.11`、邮箱校验→`email_address`、MIME→`mime`/`mime_guess`、表单解码→`url::form_urlencoded`、`tools/contract-check.mjs` 的 JSON Schema 校验→`ajv`+`ajv-formats`、reduced-motion→`@vueuse/core` `usePreferredReducedMotion`、对话框焦点陷阱→`focus-trap`、base64→`js-base64`、HTML 转义→`escape-html`、十六进制→`data_encoding::HEXLOWER`。前端预算上调：entry 166→188 KB（实测 186.04）、JS gzip 248→260 KB（实测 257.44）、总 gzip 301→312 KB（实测 309.46），CSS 53 不变。完整报告：`docs/benchmark/R8-full-audit.md`。

### 改进

- **R9 带来的安全行为变化。** 非本机 `Host` 头只有在主机名列入 `DIGILEGACY_ALLOWED_HOSTS` 或 `DIGILEGACY_PUBLIC_URL` 时才放行；反向代理转发 `proxy_set_header Host $host` 时必须配置其一（见 RUNBOOK / INSTALL）。`policies.provenance.set` 现在需要写令牌与人工审批，且不能通过 MCP 调用。`?token=` 链接会被忽略并从地址栏清除而不会保存（请使用 `#token=`）。
- **恢复份额口令升级强化档 Argon2id（ADR-0005）。** 保险库解锁保持 `m=19 MiB, t=2, p=1`；恢复包共享口令改用 `m=64 MiB, t=3, p=1`，仍在同一个自描述的 `v3.<m>.<t>.<p>.<salt>` 格式内，旧恢复包照常可用、解析上限不变。
- **恢复包 HTML 自带说明。** 新增 5 步恢复步骤、批次指纹核对、整包校验和（全部份额码 SHA-256 的前 16 位，印在每张卡上），并按是否设置口令给出对应步骤。
- **领取页口令限速改为持久化，不再放内存（R3）。** 失败计数从进程内 `PasscodeGuard` 表（重启即清零）搬到 `app_settings` 的 `handoff.passcode.guard.<linkId>`（`{failures, windowStart, blockedUntil}`）。`handoff::attempt_passcode` 在一个 SQLite 写事务内完成「判封锁 → 验口令 → 记账」（15 分钟窗口 5 次失败 → 封锁 15 分钟；封锁中连正确口令也返回 `RATE_LIMITED` + `retryAfterSeconds`/`Retry-After`；成功清零；改口令/关口令清全部计数）。删除 `Application.passcode_guard` 字段与 5 处构造；schema 不变（仍 v22 / 34 表）。
- **前端体积预算按惯例上调**：entry 158→164 KB（实测 161.32）、JS gzip 242→247 KB（实测 244.33）、总 gzip 294→299 KB（实测 296.29）；CSS 不变（51.96/52）。
- **审计与备份 UI 复用既有样式（R4）。** 审计校验 / 重新锚定控件与检查点演练胶囊、明细行复用 `.audit-toolbar`、`.audit-total`、`.link-button`、`.empty-note`、`StatusPill`、`.backup-meta`，只加内联 flex 与颜色，CSS gzip 保持 51.99/52 KB；只上调了入口预算：entry 164→166 KB（实测 165.23），JS gzip 246.76/247、总 gzip 298.75/299。
- **再锚定的审计记录保持紧凑。** `audit.reanchor` 的 subject 记为 `previous=#<id> hash=<前 12 位>…`，审计表格列宽不被撑开；锚点文件里仍保存完整 64 位哈希。
- **前端体积预算按 R5 提示上调**：JS gzip 247→248 KB（实测 247.03），总 gzip 299→300 KB（实测 299.03）；entry 166 KB（实测 165.23）与 CSS gzip 52 KB（实测 51.99）不变。

- **前端体积预算按 R6 上调**：CSS gzip 52→53 KB（实测 52.02）、总 gzip 300→301 KB（实测 299.78）；JS gzip 248 KB（实测 247.76）与 entry 166 KB 不变。
- **总览首跑欢迎卡在宽屏不再挤扁文案列**：原三列网格的第 3 列 `auto` 被 5 个操作撑成 max-content，把中间 `minmax(0,1fr)` 文案列压成 0 宽（1440 px 下）；改为两列（图 + 文案），操作换行排在文案下方（`≤1180px` 仍单列）。
- **对标批次验证事实回写（R7 收口）。** README 的验证段更新为当前真实门禁：299 Rust + 174 Web 测试（33 文件）、契约 79 命令 / 23 工具 / 102 schema / 21 错误码（mock 样例 56/79 覆盖且 56/56 符合，Cargo/web 版本锁 0.0.63）、Web 预算 JS 247.76/248 KB、CSS 52.02/53 KB、总 299.78/301 KB、浏览器门禁 15 条路由。R5/R6 端到端脚本从 `/tmp` 收进 `tools/visual/benchmark_r5_mcp_models.py` 与 `tools/visual/benchmark_r6_frontend_a11y.py`（仓库相对路径、`DG_BENCH_SHOTS` 可覆盖截图目录）并加入 `verify.sh` 的 `py_compile` 列表。收口报告：`docs/benchmark/R7-regression-closure.md`。
- **R8 前端预算与库选型。** `web/package.json` 新增运行时依赖 `@vueuse/core`、`focus-trap`、`escape-html`、`js-base64`（dev：`@types/escape-html`）；`tools/bench/budgets.json` 记录 entry 166→188、JS gzip 248→260、总 gzip 301→312。R6 笔记「不引入 VueUse」的口径按 R8「能用库就不手写」指令更新（保留薄封装与同一组合式 API），Pinia / naive-ui / reka-ui / shadcn-vue 仍未引入。`tools/contract-check.mjs` 现需根目录 `npm ci`（`ajv`、`ajv-formats`），`tools/verify.sh` 与 CI contracts job 已自动安装。

### 验证

- R10：`./tools/verify.sh` 退出 0——契约 79 命令 / 23 工具 / 102 schema / 21 错误码（56/79 夹具，56/56 符合）；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` **307 passed / 0 failed**；`vue-tsc --noEmit` 干净；`vitest run` **33 文件 / 174 测试** 通过（新增 1 个 OverviewView 空库首访用例）；构建 + `web-budget` OK（entry 188.95/190 KB，JS gzip 256.78/260 KB，CSS gzip 52.59/53 KB，总 gzip 309.38/312 KB）；浏览器门禁 15 条路由 / 0 失败（`webgl/fallbacks/api/localModel/mobileAgent` 全 true）；`tools/visual/quick_start.py` `pass: true`；headless Chromium（1440×1000 与 390×844）实测空库首次引导、`/assets?new=1` 自动展开编辑器、样例总览无 `Agent`/`DMS`、`/settings` 默认落在安全与数据、`安全签到与释放` 文案、手机资产清单排在家庭构成之前且无溢出/控制台错误。详见 `docs/benchmark/R10-ux-review.md`。
- R9：`cargo audit` 0 漏洞（1 条警告：`chrono 0.4.46` unmaintained，无修复版本）；`web/` `npm audit` 0 漏洞；`ruff check tools/ --select F,E9,B023` 干净；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 与 `cargo test --workspace` **307 passed / 0 failed**；`vue-tsc --noEmit` 干净；`vitest run` **33 文件 / 173 测试**全过；`npm run build` + `web-budget` OK（合并 PR #82/#85 后入口 185.76/188 KB，JS gzip 255.62/260 KB，CSS gzip 52.01/53 KB，总 gzip 307.63/312 KB）；浏览器门禁 15 路由 0 失败；完整 `./tools/verify.sh` 退出码 0。详见 `docs/benchmark/R9-deep-audit.md`。
- R8：`cargo audit` 0 漏洞（1 条警告：`chrono 0.4.45` unmaintained，上游无修复版本）；`web/` `npm audit` 0 漏洞；`ruff check tools/ --select F,E9,B023` 干净；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 300 通过 / 0 失败（23 个测试二进制）；`vue-tsc --noEmit` 干净；`vitest run` 33 文件 / 172 测试通过；`npm run build` + `web-budget` OK（entry 186.04/188 KB、JS gzip 257.44/260 KB、CSS gzip 52.01/53 KB、总 gzip 309.46/312 KB）；浏览器门禁 15 条路由 / 0 失败（`webgl`、`fallbacks`、`api`、`localModel`、`mobileAgent` 全 true；Chromium 146 在旧参数 `--use-gl=angle --use-angle=swiftshader` 下只加载 16 张纹理中的 6 张，改为 `--use-gl=swiftshader --enable-unsafe-swiftshader` 后通过）；完整 `./tools/verify.sh` 退出 0（`verify: OK`）。无头 Chromium 抽查：点击打开命令面板后焦点进入搜索框，Shift+Tab 在面板内回绕，Escape 关闭后焦点回到「搜索或命令」按钮；桌面/手机总览截图显示 WebGL 场景 `ready`。报告：`docs/benchmark/R8-full-audit.md`。
- `node tools/generate.mjs --check`、`node tools/arch-check.mjs` 通过（R4：79 命令 / 23 工具 / 102 schema / 21 错误码；README 计数同步）。
- R5：`cargo test -p digilegacy-mcp` 10 通过（全部新增）；`cargo test -p digilegacy-integrations` 12 通过（+1 `llm_models_url`）；`cargo test -p digilegacy-server` 41 通过（+5 本机模型探测 mock：Ollama 原生、llama.cpp 加载中、需要 Key、health 回落、不跟随重定向）；`cargo clippy -p digilegacy-mcp -p digilegacy-server -p digilegacy-integrations --all-targets -- -D warnings` 无告警；`generate --check`、`arch-check` 仍为 79 命令 / 23 工具 / 102 schema / 21 错误码；`vue-tsc` 干净；`web-budget` OK（entry 165.23/166、JS gzip 247.03/248、CSS 51.99/52、总 299.03/300）。
- R5 `/tmp/dg_r5_check.py`：40/40 PASS —— stdio MCP 23 项（协商与回退、通知静默、`-32700/-32600/-32601/-32602/-32022`、10+10 分页、`outputSchema` + `openWorldHint:false`、`structuredContent`、未知工具、内联 `_meta` + `resultType/ttlMs/cacheScope`、`server/discover`）、三个 mock loopback 服务的发现 API（4 项）+ 安全初始化（1 项）、无头 Chromium 1440×960 与 390×844（12 项：Ollama 卡显示 `v0.5.7` 与两个模型，llama.cpp 卡显示模型加载中提示，LM Studio 卡显示需要 API Key 提示，无横向溢出、无 console 错误）。
- `cargo test -p digilegacy-store`：21 通过（R4 新增 2：锚点往返、审计链头查询）；`cargo test -p digilegacy-security`：55 单测 + 4 个 fuzz 冒烟通过；`cargo test -p digilegacy-domains`：72 通过（R3 新增 2、扩 1；R2 新增 4）；`cargo test -p digilegacy-application`：69 通过（R4 新增 2：审计锚定全生命周期、检查点演练；R3 新增 1 个 deliver 测试并替换 1 个内存 guard 测试；R2 新增 2；R1 3 个份额测试）；`cargo test -p digilegacy-server`：36 通过（R4 新增 1 个审计路由测试）。
- `cargo fmt --all -- --check` 与 `cargo clippy -p digilegacy-store -p digilegacy-domains -p digilegacy-application -p digilegacy-server -p digilegacy-cli --all-targets -- -D warnings` 通过（R1 另跑过 `-p digilegacy-security -p digilegacy-cli`）。
- 前端：`vue-tsc --noEmit` 无错误；R2 全量 `vitest run` 31 文件 / 167 测试通过，R4 跑 `vitest run src/features/routesA11y.test.ts src/platform/demoMock.test.ts src/features/deliverables/HandoffSection.test.ts` 3 文件 / 26 测试通过（R3/R4 未重跑全量 vitest）；`npm run build` + `tools/bench/web-budget.mjs` 通过（R4 只上调入口预算 164→166：实测 entry 165.23/166、JS gzip 246.76/247、CSS gzip 51.99/52、总 298.75/299）。
- 无头 Chromium + HTTP 端到端（R4，`/tmp/dg_r4_ui_check.py`）：21/21 PASS —— 首次 `POST /api/v1/audit/verify` 返回 `anchorStatus:"created"` 并在数据库同目录写出 `audit-anchor.json`，再验 `ok`；设置页审计卡显示「审计链完整：已校验 3 条，链头 #3 · 已锚定 #3」；把锚点指向不存在的条目后 API 与页面都报 `rollback` 且不改写锚点文件；点「以当前链头重新锚定」后列表首行出现 `audit.reanchor`、锚点改写为新链头、下一次校验 `ok`；随后创建的检查点在 BackupPanel 点「恢复演练」显示 `演练通过`（完整性 ok、schema v22、34 张表、审计链校验 4 条），与 `POST /api/v1/checkpoints/{id}/drill` 一致；390 px 回滚与演练视图无横向溢出、无 console 报错。
- 无头 Chromium + HTTP 端到端（R3，`/tmp/dg_r3_ui_check.py`）：24/24 PASS —— 4×401 后第 5 次 429 且 `Retry-After` ≤ 900；**服务端重启（解锁后）正确口令仍 429**；持有人在 UI 下载离线包并显示整文件 SHA-256 且等于下载文件 sha256；下载文件 `id="dgl-checksum"` 置 0 重算相等、改一字不等，`file://` 打开无 console 报错；被锁家人页提示重试秒数且不含继承人姓名；390 px 无横向溢出。
- 无头 Chromium（R2）：20/20 PASS
- 本轮未跑完整 `./tools/verify.sh`（全量 cargo test/clippy、浏览器闸门）。

- R6：`node tools/contract-check.mjs` 通过（102 schema、26 处 `$ref`、56/79 样例覆盖、56/56 符合；反向用例抓出缺必填/越界/多余字段）；`node tools/arch-check.mjs` 通过（79 命令 / 23 工具 / 102 schema / 21 错误码，夹具 note，`version lock: Cargo.toml == web/package.json (0.0.63)`）；`generate.mjs --check` 通过；`vue-tsc --noEmit` 干净；`vitest run src/app/routeA11y.test.ts src/shared/useReducedMotion.test.ts` 7/7 通过；既有 `src/app/a11y.test.ts` + `src/app/router.test.ts` 11/11 通过；`npm run build` + `web-budget` 通过（JS 247.76/248、CSS 52.02/53、总 299.78/301）。
- R6 `/tmp/dg_r6_check.py`：40/40 PASS —— 契约/OpenAPI 检查 12 项（bearerAuth、38 个 write 操作挂 security、401 只在写操作出现、200 信封 required/const、ErrorEnvelope 20 码枚举、4xx/5xx 引用、入口互链、13 个 tags、contract-check、arch-check）＋实时 HTTP 3 项（读命令 200 信封六键齐全；写路由无令牌/错令牌 → 401 `AUTH_REQUIRED` 信封且 `data:null`）、`security/init` 1 项，以及无头 Chromium 1440×960 与 390×844 各 12 项（加载即设标题、首跳不抢焦点、ambient 初始 live、运行时 `reduced_motion="reduce"` → `data-ambient="static"` + `.is-static` + HandoffScene `data-webgl="fallback"`、切回 `no-preference` ambient 恢复、激活「资产」导航后焦点落 `#main` 且标题更新、切语言标题刷新、无横向溢出、无 console 错误）。
- R7：完整运行 `./tools/verify.sh` 退出码 0（`verify: OK`）——R1 以来首次全量跑通：contracts（`generate --check` 79 命令 / 23 工具 / 102 schema / 21 错误码；`arch-check` OK：102 schema、26 处 `$ref`、mock 样例 56/79 覆盖且 56/56 符合、`version lock: Cargo.toml == web/package.json (0.0.63)`）、ops 24 个脚本 `py_compile`、`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 299 通过 / 0 失败（23 个测试二进制）、`vue-tsc --noEmit`、`npm test` 33 文件 / 174 测试通过、`npm run build`、`web-budget` OK（JS 247.76/248、CSS 52.02/53、总 299.78/301）、浏览器门禁 15 条路由 0 失败（`webgl`/`fallbacks`/`api`/`localModel`/`mobileAgent` 全 true）。收进仓库的两个脚本重跑各 40/40 PASS（`R5 E2E: 40/40 PASS`、`R6 E2E: 40/40 PASS`）。
## [0.0.63] - 2026-12-28

### 修复

- **「扫描本机服务」禁用态对比度修复。** 之前禁用态依赖全局 `button:disabled { opacity: .45 }`，在 Wine 下本机模型扫描进行中时偶发 axe color-contrast 失败；现在固定 `opacity: 1` 并明确边框/底色/文字色；Windows 0.0.63 的 Wine 12 live smoke 连续两次 24/24 路由、axe 0 违规。
- **Agent「新建运行」不再撑爆手机屏幕。** 根因是 `.run-form` 用了没有声明列宽的 CSS Grid（隐式 `auto` 列）；在 Android WebView 里，步骤 JSON 文本框的固有最小宽度把表单、卡片和整个页面撑到视口之外，任务名称、文本框和按钮右侧被裁掉。现在 `.run-form` 与 label 改为 `minmax(0, 1fr)` 轨道并加 `width/max-width: 100%`，textarea 换行（`overflow-x: hidden`、`overflow-wrap: anywhere`），页面裁掉多余横向溢出。实测 390px 输入框/文本框宽 308px、320px 宽 238px，均在卡片内；320/390/1440px `scrollWidth == innerWidth`，零页面错误。

### 改进

- **新建运行不用先手写 JSON。** 新增 4 个常用模板（检查交接概览 / 盘点资产清单 / 查看交接规划 / 查看最近审计），点一下自动填好任务名称与合法的只读步骤；下方实时显示「将依次执行 N 步：tool → tool」；「格式化 JSON」按钮可把压缩 JSON 排版并内联报语法错误。模板统一使用已注册工具名（`overview.get`、`assets.list`、`plan.get`、`audit.list`），默认示例与报错示例从命令别名 `app.overview` 改为 `overview.get`。手机上模板变 2×2 按钮，主操作 / AI 生成 / 工具目录按钮转为全宽 44px。已用真实只读运行验证（提交 `overview.get` 后跳到 `/automation/runs/1`，运行详情同样无横向溢出），并补 2 条单元测试。

### 验证

- `./tools/verify.sh` exit 0：**263 Rust + 163 Web（31 文件）**，严格 fmt/clippy，契约 74/23/97/21，浏览器门禁 PASS（15 路由、WebGL/回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口），预算 PASS（entry 156.12/158、JS gzip 240.48/242、CSS gzip 51.26/52、总 gzip 291.74/294 KB）。
- `tools/visual/responsive_063.py`：**121/121 PASS**（16 路由 × 320/360/414/768/1024/1440 亮色 + 暗色抽查）。
- Chromium 实测：`/automation/runs/new` 在 320/390/1440px 与英文 390px 无横向溢出；模板填充、压缩 JSON 格式化、非法 JSON 报错、非法提交被拦截、真实只读运行提交均通过。截图见 `docs/assets/screenshots/0.0.63/`（`desktop-run-new.png`、`mobile-run-new.png`、`mobile-320-run-new.png`、`mobile-en-run-new.png`）。

### 边界

本次仅修改 Web 控制台的新建运行页、翻译、测试与构建预算；命令、schema、API 路由与存储不变（74/23/97/21，schema v22 / 34 表）。

## [0.0.62] - 2026-12-28

### 改进

- **批量添加页分页 + 吸顶导入栏**：`/assets/discover` 桌面每次显示 12 条、手机 8 条，底部「显示其余 N 项建议」继续展开；可添加项排在「已在库」之前，首屏不再被锁定卡片占满。勾选任意一项后，顶栏下方出现吸顶操作栏（已选数量 / 清空 / 导入 N 项 / 内联错误），底部保留已选标签托盘用于单独移除；移除永远禁用的底部「导入 0 项」。搜索/切换分类重置分页，空状态重置搜索与分类。手机初始高度 2,876 → 1,315px。
- **设置 → 连接把主任务放回最前**：先显示「连接列表」标题与「新增连接 / 刷新」、已保存连接列表，再看「本地模型与 API 兼容」和账号接入引导，不必先滑过两千像素的说明内容才能新增连接。

### 文档

- **README 围绕品牌与产品重写。** `README.md` 与 `README.zh-CN.md` 从 260 行的更新日志堆积压到 122 行：新增 `docs/assets/brand/` 生成的 README 横幅、版本/许可/技术栈徽章、6 张 0.0.62 实拍截图、6 项核心能力、当前 0.0.62 安装命令、安全边界、精简验证摘要与仓库结构；版本历史统一指向 `CHANGELOG.md`。

### 验证

- `./tools/verify.sh` exit 0：**263 Rust + 161 Web（30 文件）**，严格 fmt/clippy，契约 74/23/97/21，浏览器门禁 PASS（15 路由、WebGL/回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口），预算 PASS（entry 155.47/156、JS gzip 239.77/240、CSS 50.78/51、总 290.55/291 KB）。
- `tools/visual/responsive_062.py`：**121/121 PASS**（16 路由 × 320/360/414/768/1024/1440 亮色 + 暗色抽查）。
- Chromium 交互实测：桌面初始 12 条、手机 8 条，「显示其余」分别 12→24、8→16；可添加项排在前面；选一项后吸顶栏桌面 y=78、手机 y=74 并随滚动保持；模拟批量导入失败时错误显示在吸顶栏；清空后吸顶栏消失；空搜索重置搜索与分类；零页面错误。设置连接页在桌面与手机上「连接列表 / 新增连接 / 刷新」位于卡片最上方，320–1440px 无横向溢出。

### 边界

本次仅调整前端顺序、分页与勾选操作：命令、schema、API 路由与存储不变（74 命令 / 23 工具 / 97 schema / 21 错误码，schema v22 / 34 表）。原生 Windows、Android 真机、真实家庭试点与公网演示部署仍未验证。

## [0.0.61] - 2026-12-28

### 改进

- **顶栏和手机底栏导航更清楚**：新增「应急」一级入口（2 分钟体检 / 第一天路径 / 官方办理路径），原「交接」标签改为「规划」，抽屉分组保持一致；桌面折叠断点从 1100 调到 1180px，避免英文六个标签与工具栏相撞。
- **交付页拆成四步工作台，不再是一条超长页**：交付包 / 可信释放 / 认领案件 / 家人领取四个页签，支持 `?tab=release|claim|handoff` 深链；其他页面的 `#handoff`、`#drill` 会自动切到对应页签。每个页签显示实时状态（`2/5 已生成`、可信释放状态、`done/total 已办结`、已释放/待触发），桌面端页签吸附在顶栏下方，只挂载当前面板。认领案件默认每次 3 条，状态统计卡可点击筛选，支持「展开其余」。交付页高度桌面 4,885 → 1,692px，390px 手机 8,145 → 2,451px。
- **应急三页统一子导航**：2 分钟体检、第一天路径、官方办理路径共用 `EmergencyTabs`，彼此一键直达，移除各页头重复的互跳按钮。第一天路径新增吸顶本页跳转（先打电话 / 资产 / 今日五步 / 办理路径），手机场景卡改为三列紧凑选项，资产默认显示 2 项并可展开，只完整展示 1 条办理路径、其余折叠，手机隐藏装饰插画（手机 5,348 → 3,571px）。
- **官方办理路径改为分页**：每次 6 条 +「显示其余 N 条路径」，手机默认全部收起，打印前先展开全部（手机 5,793 → 2,748px）。
- **政策库手机端改为真正的列表 → 详情切换**：≤980px 点选政策后详情替换列表并提供「返回政策列表」，不再把详情堆在 20 条列表下方；手机首屏只加载 8 条并隐藏概览块；修复「继承申请表」显示两个对勾的问题。政策库手机高度 4,161 → 1,499px。
- **总览页减负**：体检发现默认显示前 2 项并可展开全部；细小的应急文字链接改为 4 个 42–44px 的明确工具按钮（2 分钟体检 / 第一天行动 / 官方办理路径 / 平台政策库）；手机顺序调整为标题 → 健康分 → 小尺寸 3D 场景 → 接下来 → 快捷入口 → 2×2 四步 → 体检 → 2×2 底部卡，并修复资产构成标签被截断。

### 验证

- `./tools/verify.sh` exit 0：**263 Rust + 161 Web（30 文件）**，严格 fmt/clippy，契约 74/23/97/21，浏览器门禁 PASS（15 路由、WebGL、回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口），预算 PASS（entry 155.14/156、JS gzip 239.41/240、CSS 50.57/51、总 289.97/291 KB）。
- `tools/visual/responsive_061.py`：**121/121 PASS**（16 路由 × 320/360/414/768/1024/1440 亮色 + 暗色抽查）。
- Chromium 交互实测：交付四个页签均更新 URL 且只挂载对应面板；`#handoff` 正确选中家人领取；认领状态筛选、清除筛选、展开其余 6 条均正常；总览发现 2 → 3 项展开、工具入口直达应急页；应急三页子导航互切；第一天资产 2 → 5 项；办理路径 6 → 12 → 14 条后按钮消失；政策库 390px 点选后仅显示详情（返回后回到列表且 scrollY=0），零页面错误。

### 边界

本次仅调整导航与呈现：命令、schema、API 路由与存储不变（74 命令 / 23 工具 / 97 schema / 21 错误码，schema v22 / 34 表）。原生 Windows、Android 真机、真实家庭试点与公网演示部署仍未验证。

## [0.0.60] - 2026-12-28

### 新增

- **可信释放门槛（见证人确认 + 冷却期）**：签到超期并走完等待期后，不再立刻打开家人领取链接。交付页 → 可信释放可启用门槛、选择 1 或 2 人确认门槛、冷却期（0/24/48/72/168 小时）并登记最多 3 位见证人（姓名、关系、邮箱或电话）。等待期结束时进入 `awaiting`，为每位见证人生成 `/verify/<token>` 确认链接；达到门槛后进入 `cooldown`，冷却结束才执行释放（stage 4、最终通知、家人链接、`released`）。见证人拒绝会暂停本轮；持有人签到或重配触发会重置本轮并撤销链接。新增 `deliver.release.get` / `deliver.release.configure` 命令；`demo.trigger` 也遵守门槛，演示时会显示等待确认而不是绕过。
- **家庭认领案件中心**：每项资产一条认领任务（待准备/材料准备中/办理中/已办结/受阻），包含负责人、备注、更新人与时间，并保留最多 60 条动态。交付页 → 认领案件中心显示五状态统计与逐资产卡片，通过 `deliver.claim.update` 保存并记审计 `claim.task.update`。
- **一资产一认领包**：每条任务带一份由资产 + 匹配政策生成的认领包：所需材料、办理步骤、官方政策/帮助链接、官方表格入口、风险提示、预计时间、难度、凭证位置、受益人，以及诚实的政策核实徽标（未人工核实的政策明确标注）。零脚本家人页（口令门后的 `/family/<token>`）用折叠区展示认领包，并通过每链接独立的 action secret 接受进度/负责人/备注更新；控制台用 `deliver.claim.get` 读取，两端都不需要 JavaScript。
- **契约**：新增 4 个命令（74 命令 / 23 工具 / 97 schema / 21 错误码）和 4 个 schema；schema 仍为 v22 / 34 表，释放、认领与 action secret 状态全部落在 `app_settings` JSON。

### 变更

- 版本升级到 0.0.60：Cargo workspace、web 包、Android manifest（versionCode 60）、OpenAPI、门禁口令与新的 `tools/visual/responsive_060.py`。体积预算调整为 entry 155 / JS gzip 236 / CSS 49 / 总 gzip 285 KB。
- 总览演示触发在开启可信释放时显示等待确认提示并链到交付页 → 可信释放，不再在家人链接尚未生成时强制 `triggered: true`。

### 验证

- `./tools/verify.sh` exit 0：**263 Rust + 161 Web（30 文件）**，严格 fmt/clippy，契约 74/23/97/21，浏览器门禁 PASS（15 路由、WebGL、回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口），预算 PASS（entry 154.18/155、JS gzip 235.39/236、CSS gzip 48.44/49、总 283.83/285 KB）。
- `tools/visual/responsive_060.py`：**121/121 PASS**（16 路由 × 320/360/414/768/1024/1440 亮色 + 暗色抽查）。
- 0.0.60 实时服务 Chromium 端到端：保存可信释放（1 位见证人、门槛 1、冷却 0）→ 演示触发返回 `triggered: false` 且状态 `awaiting` → 在 390px 视口打开见证人链接并确认 → 状态 `released`，最终通知带 `/family/<token>` → 390px 打开家人页，看到 6 份认领包和 6 个进度表单 → 提交 `done` + 备注 → 页面重渲染为“认领案件中心（1/6 已办结）”并显示备注，控制台同步看到更新；零页面错误。交付页面板在 390/320 中文与 390 英文下均无横向溢出。
- 三端包与 Windows/Android 证据见 `docs/operations/releases/0.0.60.md`。

### 边界

- 见证人确认基于能力链接（拿到链接的人即可确认/拒绝），不是身份证、视频或公证级身份核验，也不替代合法遗嘱或平台继承审核。
- 家人页仍是所有继承人共用一个链接；按继承人分别限定可见资产的 scoped 链接尚未实现。
- 认领包来自内置政策库；未匹配资产会明确提示走平台官方渠道核实，未人工核实的政策条目保持“尚未人工核实”标识。
- 释放/认领的 JSON 状态没有新增数据表；schema 仍为 v22 / 34 表。

## [0.0.59] - 2026-12-28

### 修复与体验优化

- **细节打磨版本**：命令面板行高 42px、正文 14px、↑/↓ 选行与行上打字续输，ESC 提示修复 axe 名称不匹配；手机抽屉锁定背景滚动并重试聚焦关闭按钮；设置里备份/审计时间按本地格式显示，审计筛选补到 31 种事件并支持“加载更多”，原生 `Choose File` 换成中文本地化按钮；连接地址改客户端即时校验并放在按钮上方；内置 GGUF 下载前显示体积并二次确认；规划页缺继承人邮箱不再显示 100%，未启用触发时禁用“暂停”；资产新建滚动到表单、发现页增加“去创建 →”、外链触控目标 28px；体检 blocked 分支真实触发行动卡下载；政策库手机端点选后滚动到详情并支持返回列表；第一天英文标签/复制/空库 CTA 本地化；空工作区交付页禁用生成并提示先添加资产；英文页补诚实说明（体检发现、内置 MCP/Skill 目录、政策与办理正文仍为中文）；离线家庭交接包时间统一北京时间。
- **验证**：`./tools/verify.sh` exit 0，**255 Rust + 161 Web（30 文件）**，契约 70/23/93/21；预算 entry 153.11/154、JS gzip 228.37/230、CSS 47.06/48、总 275.43/279 KB；`responsive_059.py` **121/121 PASS**；浏览器门禁 PASS；Linux 干净机 14/14；Windows exe Wine 12 实跑 live smoke 24/24 路由 axe 0 违规（修复了备份导入隐藏文件输入缺少 aria-label 的问题）。
- **边界**：体检/政策/办理/内置目录等正文仍为中文；真实家庭试点、公网演示、原生 Windows 双击/签名、Android 真机、真实小电脑 Ollama 质量与法律审阅仍未完成。

## [0.0.56] - 2026-12-27

### 新增

- **家人领取口令防暴力尝试。** 每条领取链接独立记录失败次数：15 分钟内输错 5 次，该链接锁定 15 分钟。锁定期间返回 `RATE_LIMITED` / HTTP 429、`Retry-After` 响应头与零脚本 HTML 页面，不泄露持有人、继承人或资产；即使输入正确口令也会被拒绝。持有人在控制台更新或关闭口令会重置限速；失败审计增加 `locked=true|false`。限速为单进程内存状态（重启清零），不替代强身份认证。
- **JSON 备份一键导回。** 新增 `security.checkpoint.import` 命令（`POST /api/v1/checkpoints/import`，写权限、需解锁；70 命令 / 23 工具 / 93 schema / 21 错误码）。校验 Base64（上限 128 MB）、清单格式、大小/SHA-256、HMAC 认证标签、空库与 schema 版本一致后，保存为本地检查点并安排下次启动恢复，写 `backup.import` 审计。设置 → 安全与数据新增「导入 JSON 备份」文件选择、二次确认、无效包提示与既有的“等待重启生效”横幅；中英文案、mock 与 OpenAPI 已同步。
- **浏览器自动门禁与可复现 E2E。** `tools/visual/gate.py` 自动起隔离服务、初始化临时保险库并载入样例家庭，检查 15 个路由/视口组合、总览 WebGL ready/静止与拖拽帧差、3D 资源 HTTP 200、减少动效/无 WebGL 回退、备份导入与待恢复 API、口令限流（401×4→429、`Retry-After`、无内容泄露），已接入 `tools/verify.sh` 末尾。`tools/visual/responsive_056.py` 审计 16 路由 × 320/360/414/768/1024/1440 宽度与暗色抽查（105 项），含被裁切交互控件与顶栏重叠检查；`tools/visual/smtp_trigger.py` 用本地捕获 SMTP 服务验证真实发信链路。

### 变更

- 备份导入界面后的体积：入口 149.75/152 KB，SettingsView 23.88/47 KB，JS gzip 总 220.83/222 KB，CSS 45.32/47 KB，总 266.16/268 KB。契约 70 命令 / 23 工具 / 93 schema / 21 错误码；schema 仍 v22 / 34 表。

### 验证

- `./tools/verify.sh` 退出码 0：**250 Rust + 159 Web 测试（30 文件）**，并新增浏览器门禁 **PASS**（15 路由，WebGL 静止/拖拽帧差 6.048/7.597，减少动效与无 WebGL 回退，备份导入+待恢复，口令限流）。
- 多宽度审计：16 路由 × 6 宽度（320–1440）加暗色抽查共 **105/105 通过**：零横向溢出、零被裁切交互控件、零顶栏重叠、零控制台/页面错误；证据 `responsive-0.0.56-2026-12-27.json` 与 `docs/assets/screenshots/0.0.56/03-responsive-320-768.png`。
- 真实 SMTP + 触发链路 E2E PASS：演示触发写入 2 条通知；`notifications.send` 通过真实 SMTP 客户端向执行人邮箱发信，捕获邮件包含 `DIGILEGACY_PUBLIC_URL` 拼出的 `/family/<token>` 链接；仅有手机号的儿子一行以清晰“收件人不是有效邮箱地址”失败，而非伪造成功；签到前领取链接 200 且含持有人内容，`trigger.checkin` 将触发阶段重置为 0 且同一链接返回 404。证据 `smtp-trigger-0.0.56-2026-12-27.json`。
- 备份导入浏览器流程：无效 JSON 提示错误且不出现确认；有效导出备份出现确认卡，导入后提示“已导入备份…”，出现等待重启横幅，`pendingRestore` 跨重启保留；测试检查点在重启后恢复生效。截图 `01-import-backup-confirm.png`、`02-import-backup-scheduled.png`。
- 干净机安装演练 PASS 14/14 步（`install-0.0.56-2026-12-27.json`）：全新临时 HOME/前缀/数据目录解压 Linux 发布包、安装、启动、健康与指标、导出诊断、创建并校验检查点、卸载保留数据、重装读取保留数据库，最后清理数据目录。
- 最终 release 服务端检查：live smoke **24/24 PASS**、axe 0（`live-browser-0.0.56-2026-12-27.json`），口令流程 PASS（`passcode-0.0.56-2026-12-27.json`），浏览器门禁 PASS（`browser-gate-0.0.56-2026-12-27.json`），多宽度审计 105/105（`responsive-0.0.56-2026-12-27.json`）；链接巡检 18 个官方 URL：17 可达，1 个国家卫健委页面 HTTP 412（`procedure-links-0.0.56-2026-12-27.json`）。
- 三端包重建：Linux tar.gz（`217417f251125d0d19a481030dcc00336d34c0c8961aa5fad34b91593f1de929`，20,987,864 字节）、Windows 便携 zip（`3fb8298c92119637057ca3d5bd90878fee4a53359f5804b155409cdadba15274`，26,073,722 字节）、Android APK versionCode 56 / versionName 0.0.56（`f57fecf532e93722643d62eeaf57535aa203f7e29c0a05ea2c6a26a0e23fd9bb`，8,688,719 字节，v2/v3 签名通过；内嵌 arm64 server SHA-256 `93e36165d47cec5b75d753d9b2464d052452f1b2ae286914207b1ffe8b26fd3f` 与交叉编译产物一致，内嵌 `index.html` 与 `web/dist` 一致）。Windows 包在 Wine 实跑：health 0.0.56 / 70 契约 / schema 22 / 34 表；`security.init` 成功；live smoke **24/24 PASS**、axe 0（`windows056-wine-live-2026-12-27.json`）；口令流程 PASS（`windows056-wine-passcode-2026-12-27.json`）；检查点导出→导入返回 scheduled 且 pendingRestore 存在。Android 仍只做构建/签名/静态验证；原生 Windows 双击/SmartScreen/商业签名与 Android 真机安装仍未测。
- 静态 mock 演示站已重建到 0.0.56：`packages/digilegacy-demo-site.zip`（1.4 MB，107 个文件，含 `404.html` SPA 回退，纯 UI 演示数据）；当前环境未提供公网托管目标/授权，因此未部署。
- 口令限流浏览器/HTTP：连续 4 次错误 401，第 5 次 429 且 `Retry-After: 900`、无持有人内容；锁定期间正确口令仍 429；持有人在控制台更新口令后解除；Rust 应用层与服务端测试覆盖锁定过期与 429 HTML。

### 边界

- 口令限速为单进程内存状态：重启清零，不是分布式限流；6–12 位口令仍是软性二次确认，不是家属账号认证。
- 导入的 JSON 备份必须匹配当前 schema 且 SHA-256（以及存在时的 HMAC）校验通过；恢复仍需重启服务后生效。备份包含加密数据库，应按敏感数据保存；导入上限 128 MB。
- SMTP E2E 用本地明文捕获服务器验证 outbox 发信与链接链路，不代表第三方邮箱可达率；样例儿子只有手机号，outbox 的邮件行标记失败，不发短信。
- 多宽度审计在无 GPU 的 headless 浏览器运行；WebGL 帧差门禁用 SwiftShader 验证。真机 FPS 与原生 Windows/Android 验收仍未做。

## [0.0.55] - 2026-12-27

### 新增

- **真实 WebGL2 PBR 3D 交接箱。** 总览首屏由静态插画升级为真实 WebGL2 场景（`web/src/features/overview/handoffScene/`：`math.ts`、`geometry.ts`、`physics.ts`、`renderer.ts`、`HandoffScene.vue`）：Cook-Torrance GGX PBR 奶油陶瓷交接箱、暖铜绑带与锁扣、石板蓝提手/徽章/锁孔、悬挂纸签、铜钥匙与 5 张环绕文档卡，配 3 方向光、阴影、尘埃粒子与脉冲环。`web/public/textures/` 新增 15 张生成式 PBR 材质贴图（ceramic、slate、copper、sage、doc 各 albedo/normal/roughness）与 1 张 2048×1024 等距柱状清晨山峦全景，共 16 个 WebP（约 1.0 MB），用于反照率、法线细节与环境反射。确定性弹簧物理驱动拖拽惯性、指针视差、点击/空格脉冲、方向键、粒子斥力与卡片抖动。渲染器拆成独立懒加载 chunk；离屏或页面隐藏暂停动画，慢帧自动降低 DPR。Canvas 可聚焦，带 `role="img"` 与含真实资产/家人数的 aria-label；WebGL2 不可用或 `prefers-reduced-motion` 时回退到真实渲染静帧（`web/public/illustrations/hero-webgl-still.webp`）并带描述性 alt。
- **全站动态晨雾背景与弹簧透视插画。** `web/src/app/AmbientBackdrop.vue` 提供固定晨雾全景层、3 个呼吸光斑、随视口缩放的 Canvas 2D 尘埃连线（28/22/15 颗粒）与三条带流动光点的贝塞尔交接弧，带指针斥力与阻尼弹簧视差（`--px`/`--py`）。暗色有独立处理，减少动效时静态，打印隐藏，页面隐藏暂停。新增 `v-art-tilt` 指令（`web/src/shared/ui/artTilt.ts`）为 5 张 3D 插画加上跟随指针的弹簧透视倾斜，离开回正，忽略触屏与减少动效。
- **命令面板快捷入口与一键复制。** 命令面板新增「应急与查询」分组（`/quick-check`、`/first-day`、`/procedures`、`/policies`），支持按路由或译文过滤。办理路径新增「复制材料清单」按钮（标题、材料、去哪办、官方电话；「已复制」反馈；Clipboard API 失败时回退 textarea）。第一天路径新增「复制联系方式」（角色、电话、邮箱；「已复制联系方式」反馈）。两处 1.8 秒后恢复，卸载时清理定时器，中英文案齐全。

### 变更

- **为 3D 场景与背景重新校准体积预算。** 入口保持 152 KB（实测 148.22）；单路由 45→47 KB（FirstDayView 45.37；OverviewView 33.17；懒加载 renderer chunk 26.62/47）；JS gzip 总 207→222 KB（220.00）、CSS 44→47 KB（45.23）、总 gzip 251→268 KB（265.23）。贴图与回退静帧为静态资源，不计入 gzip 预算。
- 修复截图巡检发现的两个层叠回归：`.content` 建立高于固定背景层的层叠上下文；暗色覆盖移出 Vue scoped 样式（scoped 选择器曾命中 `<html>` 导致整页模糊）。英文顶栏隐藏紧凑本机状态标签，避免 “Settings” 与状态文字挤在一起。
- 不变更 API、契约、schema、CLI/MCP：仍为 69 命令 / 23 工具 / 91 schema / 21 错误码，schema v22 / 34 表。

### 验证

- `./tools/verify.sh` 退出码 0：**245 Rust + 159 Web 测试（30 文件）**，严格未使用检查干净，预算 OK。
- 真实 0.0.55 服务端 + Chromium：live smoke **24/24 路由 PASS**、axe 0；领取口令流程 PASS；全路由审计 **48/48 通过**（16 路由 × 亮色桌面 1440×1000、暗色桌面 1440×1000、手机 390×844，零横向溢出、零控制台/页面错误、零 5xx、暗色无 html filter、背景 live）。证据：`live-browser-0.0.55-2026-12-27.json`、`passcode-0.0.55-2026-12-27.json`、`ui-audit-0.0.55-2026-12-27.json`、`visual-0.0.55-2026-12-27.json`、`interaction-0.0.55-2026-12-27.json`；截图 `docs/assets/screenshots/0.0.55/`（11 张精选、4 张口令、3 张全路由缩略汇总）。
- WebGL 交互实测：状态 `ready`；静止帧差 5.132、拖拽帧差 8.083、点击脉冲帧差 16.080、键盘空格脉冲帧差 18.081；Canvas aria-label 含真实资产/家人数。背景帧差 0.408、指针视差 `--px=0.123`。插画悬停出现 `perspective(760px) rotateX(0.4deg) rotateY(-0.65deg)`，离开后回正接近零。减少动效与 `--disable-webgl` 均进入 `fallback`，静帧加载成功，提示/背景动画/插画倾斜关闭且零页面错误。
- 视觉回归基线刷新到 0.0.55 并复检：9/9 通过（overview-dark 0.050%，其余 0.000%）。
- 三端包重建：Linux tar.gz（`e23290da94d55cb730df9850f62b3714029746f1378bac28ed991ffe452d600c`，20,943,248 字节）、Windows 便携 zip（`a9530e41606ab1964ac8e09421e1d6040da2e29fb3986405202af6fbd6780099`，25,982,030 字节）、Android APK versionCode 55 / versionName 0.0.55（`4d94e6a5a6f8e04f8f024474703f70d087db84f03b4ca71d19722ae36fe419e9`，8,668,239 字节，v2/v3 签名通过；内嵌 arm64 server SHA-256 与交叉编译产物一致，内嵌 `index.html` 与 `web/dist` 一致，16 个贴图文件与回退静帧均已打包）。0.0.55 Windows 包在 Wine 实跑：`/api/v1/health` 返回 `version 0.0.55` / 69 契约 / schema 22 / 34 表；`security.init` 成功；Chromium live smoke **24/24 PASS**、axe 0（`windows055-wine-live-2026-12-27.json`）；领取口令浏览器流程 PASS（`windows055-wine-passcode-2026-12-27.json`）；3D 贴图、renderer chunk 与回退静帧均 HTTP 200。Android 仍只做构建/签名/静态验证（无设备或模拟器）；Wine 不代表原生 Windows 双击、SmartScreen 或代码签名。
- 交互检查：命令面板 17 行含 4 个快捷入口，搜索「体检」只剩 `/quick-check` 并成功跳转；办理路径复制按钮“复制材料清单→已复制→复位”，剪贴板含材料清单，进度 1/3 刷新保留并可清空；第一天复制按钮“复制联系方式→已复制联系方式”且剪贴板含联系人，今日 1/5 刷新保留并清除，`tel:` 链接存在；政策搜索「微信」20→5 行并打开微信公众号；资产添加菜单可打开；英文顶栏无挤压且分组标题为 `EMERGENCY & REFERENCE`；暗色无 html filter；手机抽屉无溢出、底部导航跳到 `/assets`；Agent 抽屉可见。

### 边界

- WebGL 场景需要支持 WebGL2 的浏览器/GPU；不可用或用户要求减少动效时，首屏为真实渲染的静态静帧，没有拖拽/脉冲交互。贴图与环境为生成式近似，不是实物扫描；3D 场景、粒子与背景只作视觉呈现，不构成真实资产或已办理证明。复制按钮使用浏览器剪贴板并提供本地回退，不持久化任何内容。懒加载渲染器会离屏/隐藏暂停并在慢帧降 DPR，但尚未在低端 Android 真机测 FPS；Android 仍只做构建/签名/静态验证。

## [0.0.54] - 2026-12-27

### 新增

- **图文并茂与 3D 视觉层。** `web/src/shared/icons/paths.ts` 新增 26 个共享内联线性图标（电话、邮箱、定位、文件夹、日历、路线、下载、钥匙、链接、钱包、房子、爱心、银行、楼宇、家人、消息、叶子、天平、清单、打印、星芒、下箭头、医院、箱子、图层、云）；`web/public/illustrations/` 新增 5 张 3D 风格 WebP 场景插画（合计约 100 KB：交接主视觉、政务大厅、第一天家庭、政策卡、交接信封）。总览首屏、办理路径引导条、第一天摘要、政策库概览、交付页说明条均已接入，悬停有轻微 3D 倾斜并遵守 `prefers-reduced-motion`。
- **官方办理路径变成可勾选的清单。** `/procedures` 增加“三步找到对的门”引导条（带 3D 图）、带图标的分类筛选，以及每张卡左侧的分类色块图标。展开后为纵向步骤轨道，每一步可勾选；进度按路径保存在本机（`digilegacy.procedureProgress.v1`），显示“x/y 已办”进度胶囊并可清空。规范化逻辑抽成 `web/src/features/procedures/progress.ts`，附 3 条单测。
- **第一天行动路径：今日清单可持久勾选，联系方式可直接拨打。** 场景卡改为带色调的图标块；摘要内嵌家庭 3D 图；联系人显示首字头像、图标行与真实 `tel:` 拨号链接；资产卡显示类型图标与图标化事实项。今日五步可按场景勾选，保存在 `digilegacy.firstDayProgress.v1`，显示“已完成 x/5”。
- **政策库更像索引，不再是一堵字墙。** 平台列表行增加 8 色首字色块；概览带入政策卡 3D 图；详情头部增加 50px 平台标识与 4 个带图标的信息砖（难度三格条、预计时间、分类、继承申请表）；所需材料改为文件胶囊，办理流程按换行拆成编号步骤。
- **交付页：一键生成全部 + 领取三段链路可见。** 五类交付物使用分色图标块与 HTML / 本机生成·可打印标签，顶部说明条加入交接信封 3D 图。新增“一键生成全部”按钮，按顺序生成五类交付物并跳过已成功的。家人领取区新增三段链路——触发链路 → 只读家人领取页 → 家人打开——并随已释放 / 触发已启用 / 口令已启用实时显示状态。

### 变更

- **为视觉层重新校准体积预算。** 入口上限保持 152 KB（实测 147.53）；单路由 44→45 KB（FirstDayView 44.17）；JS gzip 总 204→207（205.55）、CSS 42→44（43.52）、总 gzip 245→251（249.08）。5 张插画为静态资源，不计入 gzip 脚本/样式预算。
- 不变更 API、契约、schema、CLI/MCP：仍为 69 命令 / 23 工具 / 91 schema / 21 错误码，schema v22 / 34 表。

### 验证

- 预算修正后 `./tools/verify.sh` 退出码 0：**245 Rust + 152 Web 测试（28 文件）**，严格未使用检查通过，预算 OK。
- 真实 0.0.54 服务端 + Chromium：1440×1000 与 390×844 下五个页面 3D 图均加载成功、0 横向溢出、0 控制台/页面错误；live smoke **24/24 路由 PASS**、axe 0 违规；领取口令流程 PASS。证据：`visual-0.0.54-2026-12-27.json`、`interaction-0.0.54-2026-12-27.json`、`live-browser-0.0.54-2026-12-27.json`、`passcode-0.0.54-2026-12-27.json`；截图 `docs/assets/screenshots/0.0.54/`。
- 交互实测：勾选办理步骤 →“1/3 已办”，刷新保留，可清空；第一天今日清单 →“已完成 1/5”，刷新保留，`tel:13800000001` 存在；政策库 21 个平台色块 / 4 个详情信息砖 / 1 个难度条；交付链路 3 段，“一键生成全部”在 1 秒内产出 **5 个可下载文件**。
- 视觉回归基线刷新为 0.0.54，9/9 图通过（最大差异 0.002%，overview-dark；其余 0.000%）。
- 三端包重建：Linux tar.gz（`0ebb0e7ce3fdc3248a07fef68d638cb1953ac9bc23e7918291b694346bded135`，19 MB）、Windows 便携 zip（`40670b19f3c1c12c37ce1079e52b5bf8f67aa5815000c68fb4da28858c82bcc0`，24 MB）、Android APK versionCode 54（`bbd525b1f28413bf1784e1a94f83c16159483775552188664741fe2cc681d1a8`，7.3 MB，v2/v3 签名通过）。Windows 0.0.54 exe 在 Wine 12 中实跑：health 0.0.54 / 69 契约 / schema 22 / 34 表，live smoke 24/24、axe 0、口令流程 PASS（`windows054-wine-live-2026-12-27.json`、`windows054-wine-passcode-2026-12-27.json`）。Android 仍只做构建/签名/静态验证（当前环境无设备或模拟器）；Wine 不代表原生 Windows 双击、SmartScreen 或代码签名。

### 边界

- 本地勾选仅是本机浏览器里的便利记录，不写入保险库、不进审计链，也不构成已办理的法律证明。插画为生成的 3D 风格视觉图，不是真实政务系统或平台页面截图。

## [0.0.53] - 2026-12-27

### 变更

- **展示减负——字少一半，信息不丢。** `ProceduresView` 改为一次只展开一张的手风琴（首卡默认展开，14 条路径均可收起，打印时强制展开全部）；`/procedures` 在 1440×1000 下从 8,254px / 7,834 字降到 2,669px / 1,956 字。`FirstDayView` 将“人还在世”提示只显示一次，政策溯源折叠进 `<details>`，每条手续的步骤/材料/来源折叠进“办理步骤与材料”；`/first-day` 从 4,844px / 2,808 字降到 3,505px / 1,471 字。`PoliciesView` 每次加载 20 条（加载更多每次 20 条）、自动选中首条、列表限制在 72vh 滚动区；`/policies` 从 10,203px / 2,567 字降到 1,942px / 1,048 字。`HandoffSection` 把长段落换成三枚规则胶囊，隐私/链接规则折叠进详情；交付页从 2,320px / 1,056 字降到 2,263px / 943 字。手机 390px 12 个路由仍为 0 横向溢出、0 页面/控制台错误。
- **全仓代码审计——无消费者的旧代码全部清掉。** 删除 `core/store/src/legacy_import.rs`（594 行，旧 v5 备份导入，应用/CLI/HTTP/Web 均无调用方，只有自身测试）及其模块/导出接线；删除无引用 Rust API：`PlatformError::with_details`、`Permission::allowed_on_mcp`、`Permission::allowed_for_agent`、`Application::runs_plan`、`Usage::total_tokens`、`plan_usage`、`policy::find_by_name`。删除未引用组件 `web/src/shared/ui/MetricCard.vue`、清理 Assets/Overview/QuickCheck/Harness/FirstDay 的未用导入与计算值、每语言删除 72 个无引用 i18n key、删除未用导出 `FIRST_DAY_SCENARIOS`。`vue-tsc --noEmit --noUnusedLocals --noUnusedParameters` 严格检查零告警。
- **旧兼容路由彻底退场。** 删除 `/settings/{workspace,appearance,about,data,audit}` 五条 redirect 与 `/automation/{tools,approvals}` 两条别名；这些路径现在统一落入 `not-found`。设置路由只接受 `connections|security|harness`；自动化深链统一为 `/automation?tab=tools|approvals`。路由测试改为断言 7 条退役路径均为 `not-found`。ADR-0004、VERIFICATION 与 WP-12 文档同步说明新构建不再导入旧桌面端备份。

### 验证

- `./tools/verify.sh` exit 0：**245 Rust + 149 Web 测试（27 文件）**；契约不变 69 命令 / 23 工具 / 91 schema / 21 错误码；schema v22 / 34 表。预算：入口 143.82/152 KB、JS gzip 200.66/204 KB、CSS gzip 41.34/42 KB、总 gzip 242.00/245 KB。
- 视觉回归基线刷新为 0.0.53，9/9 图 0.000% 差异（`tools/visual/baseline/`）。
- 真实 0.0.53 服务端 + Chromium：24/24 路由 PASS、axe WCAG A/AA 0 违规、家人领取口令流程 PASS；证据 `docs/operations/measurements/live-browser-0.0.53-2026-12-27.json`、`passcode-0.0.53-2026-12-27.json`、`declutter-0.0.53-2026-12-27.json`；截图 `docs/assets/screenshots/0.0.53/`。
- 0.0.53 三端包重建：Linux tar.gz（`056e88416e72b0a8d72997b77b8f869ebe90dc8c02c8ee595c271cd571cac6e7`，19 MB）、Windows 便携 zip（`9d38d7c82f839922ba60991916c8fe5cc9c28eede4124302cdde0712fcee3a9b`，24 MB）、Android APK versionCode 53（`be7ec1f2bab8f019b6af32d80fc5f67a62c3203b746c2f12a4170910ed4da09c`，7.2 MB，v2/v3 签名通过）。Windows 0.0.53 exe 在 Wine 12.0-rc2 运行：health 0.0.53 / 69 契约 / schema 22 / 34 表，真实 Chromium 冒烟 24/24 PASS、axe 0，领取口令流程 PASS（`windows053-wine-live-2026-12-27.json`、`windows053-wine-passcode-2026-12-27.json`）。Android 仍为构建/签名/静态校验，本环境无真机或模拟器可安装实测；Windows 原生双击、SmartScreen 与商业代码签名仍未覆盖。


## [0.0.52] - 2026-12-27

### 新增

- **可选的家人领取口令。** 交付页的家人领取区可以设置、更新或关闭 6–12 位数字口令。开启后，打开家人领取链接只会看到零脚本的 HTML 口令表单，不返回任何家人或资产信息；输入正确口令后才渲染正常的零脚本领取页。口令以加盐 SHA-256 摘要保存在 `app_settings`（不存明文、不写日志），对已签发和之后签发的链接立即生效，schema v22 / 34 表不变。
- **新契约命令 `deliver.handoff.passcode`**（`POST /api/v1/handoff/passcode`，需写令牌 + 保险库解锁 + 审计，需人审，不暴露给 MCP/Agent）。`deliver.handoff.list` 新增 `passcodeEnabled`。契约数量变为 69 命令 / 23 工具 / 91 schema / 21 错误码。
- **领取口径页加固。** 口令页使用纯 HTML `POST` 表单提交到同一链接，保持 no-store/no-referrer/noindex，并把家人页 CSP 从 `form-action 'none'` 收紧为 `form-action 'self'`。失败尝试写 `handoff.passcode_failed` 审计，不记录口令。交付页隐私说明与中英文文案同步更新。
- **视觉回归基线刷新。** `tools/visual/baseline/` 更新为 0.0.51 现代克制版界面；`tools/visual/regress.py` 在 mock 模式设置跳过首次设置标志，让 9 张基线真正覆盖页面而不是首次设置弹层，9/9 检查 0.000% 差异通过。

### 验证

- `./tools/verify.sh` 退出码 0：**248 Rust + 151 Web 测试（27 文件）**；预算 OK — 入口 151.03/152 KB，JS gzip 202.34/204 KB，CSS gzip 40.83/42 KB，总 gzip 243.17/245 KB。
- 真实 0.0.52 服务端 + Chromium（`tools/visual/passcode_052.py`）：客户端拦截非法 123；保存 246810；GET 家人链接 → 401 口令页，0 个 `<script>`，不泄露林建国或继承人邮箱；错误 000000 → “口令不正确”；246810 → 完整家人领取页；390px 口令页与交付页口令卡 0 溢出；关闭口令后恢复 200 直达。证据 `docs/operations/measurements/passcode-0.0.52-2026-12-27.json`，截图 `docs/assets/screenshots/0.0.52/`。
- 真实生产包浏览器冒烟：**24/24 路由 PASS**，axe WCAG A/AA/2.2 AA 0 违规（`docs/operations/measurements/live-browser-0.0.52-2026-12-27.json`）。
- 视觉回归：9/9 张基线 0.000% 差异通过。
- 重建 0.0.52 三端包：Linux tar.gz（`e9e22086bc2494fba11bc3b274184278f6b5b53a820fe50ba5d716b9f7f09d2c`）、Windows 便携 zip（`a96d04dbbd21d1d34738b1c25476793cf813fd783a83c3b8b8b9eb4fe19273bb`）、Android APK versionCode 52（`70d2cda220422c669513d30f7252fada7381d30bb471b0eb610fcc049513147b`）。Windows 0.0.52 exe 在 Wine 12.0-rc2 真实运行：health 0.0.52 / 69 契约 / schema 22 / 34 表，`security.init` 成功，Chromium 冒烟 24/24 PASS、axe 0，领取口令完整浏览器流程 PASS（`windows052-wine-live-2026-12-27.json`、`windows052-wine-passcode-2026-12-27.json`）；本轮 Wine 12 下未复验 CLI/MCP 控制台输出。Android APK v2/v3 签名通过，内嵌 `index-V7csGEDP.js` / `index-IjOyq6vc.css` 与重编 arm64 服务端。

### 边界

- 领取口令是“二次确认”的软门槛（例如防止链接被随手转发），没有按链接的失败锁定/限速，不替代平台官方身份核验，也不是家属账号体系；请让口令与链接分开渠道传递。

## [0.0.51] - 2026-12-26

### 变更

- **「清楚的交接」现代克制版界面改版。** 去掉上一版的旧纸档案感（暖纸底、墨绿宽侧栏、宋体标题），也去掉被否决的热闹方案，改成安静可信的当代产品视觉：雾白画布 `#F2F4F1`、纸白卡片、唯一主色深石板蓝 `#24415F`、低饱和鼠尾草/赭石/锈红状态色、思源黑体 800/700/600/400 字重层级、10px 按钮、16px 卡片、1px 细线。亮/暗两套主题全部 15 组语义配色保持 WCAG AA 以上（`tokens.css`，30 条对比度测试）。
- **新导航壳层。** 移除 248px 深色侧栏：桌面改为 70px 顶栏（品牌标、`总览 / 资产 / 交接 / 交付 / 设置` 下划线标签、本机已解锁提示、搜索命令、Agent、主题、语言、锁定、设置）；平板/手机用白色滑出抽屉，手机底部固定 4 项导航；焦点陷阱/焦点归还、背景 inert、模态语义全部保留。
- **总览重做。** 两栏 Hero（“把数字生活，交到家人手里。”）+ 交接健康分状态卡（`.ring-copy` 大数字、等级标签、四段进度）；细线四步面板；「接下来」行动面板；交接包与离线兜底卡；AI 交接体检发现卡（内联审批）；底部 2×2 状态卡（资产构成、家人领取准备、家人演练、最近活动）。演示模式、81→89 审批、2 分钟体检/第一天路径/官方路径入口全部保留。
- **资产页重做为清晰表格。** 页头显示登记估值（样例家庭 ¥186,100）；家底构成卡保留可点选类型筛选；搜索/状态/类型筛选；桌面六列表格（资产、平台+官方入口、交给谁、凭证放在哪、登记估值、下一步），未指定受益人行用浅赭底高亮并提供“去指定 →”；右侧受益人完整度（`6 / 6`）、缺口、常用凭证位置与离线交接包入口。≤860px 自动变堆叠卡片；320/390/768/1440 无横向溢出。
- **共享组件与其余页面统一。** `AppButton`、`PageHeader`、`SectionCard`、`StatusPill`、`MetricCard`、`AssetTabs` 与自动化标签页统一圆角/字阶/配色；交接规划、交付、2 分钟体检、第一天路径、官方路径、政策库、自动化、设置、资产详情、首次设置与锁屏继承新 token（无衬线标题、纸白卡片、石板蓝按钮）。
- **服务端渲染的家人领取页与提示页同步换色**（`#F2F4F1` 画布、`#FFFFFF` 卡片、`#24415F` 主色、无衬线标题、8px 标签），仍保持零脚本、可打印、原 CSP 与缓存头。
- 导航文案对齐新布局（`总览`、`交接`、`交接规划`、`交付`、`设置`），补齐 Hero、交接包、资产表格与侧栏的中英文 key。不改 API、契约、schema、CLI/MCP：仍为 68 命令 / 23 工具 / 89 schema / 21 错误码，schema v22 / 34 表。

### 验证

- `./tools/verify.sh` 退出码 0：**245 Rust + 150 Web 测试（27 文件）**，fmt/clippy/typecheck/build 通过；预算 OK — 入口 148.87/150 KB，JS gzip 201.22/203 KB，CSS gzip 40.67/42 KB，总 gzip 241.89/244 KB。
- 真实 Chromium 连接真实 0.0.51 服务端 + 样例家庭（`tools/visual/redesign_051.py`）：总览 81 分 → Agent 审批 → 89 分（剩 2 个发现）；资产表 6 行、合计 ¥186,100、1 行待指定高亮；44 项响应式检查（11 路由 × 320/390/768/1440）**0 横向溢出**；手机底部导航 4 项与抽屉 4 组正常；暗色主题 0 溢出；0 控制台/页面错误。证据 `docs/operations/measurements/redesign-0.0.51-2026-12-26.json`。
- 真实服务端渲染家人领取页：HTTP 200、**0 个 `<script>` 标签**、新配色存在、旧纸配色/宋体已移除；桌面与 390px 截图在 `docs/assets/screenshots/0.0.51/06-family-handoff-desktop.png`、`07-family-handoff-mobile.png`。
- 真实生产包 live smoke：**24/24 路由 PASS**，axe WCAG A/AA 0 违规（`docs/operations/measurements/live-browser-0.0.51-2026-12-26.json`）。
- 截图 12 张在 `docs/assets/screenshots/0.0.51/`：桌面总览/整页、AI 审批、资产桌面/整页、家人领取页桌面/手机、手机总览/抽屉/资产/整页、暗色总览。
- 重建 0.0.51 三端包：Linux tar.gz（`17334956038a180cc70e36984c3c5bf1e1287751d286f586fa99f61c6a8b110e`）、Windows 便携 zip（`5affbf89d37f5c689ffd9dc87e40936756c7feb439228c8bd6ed3bc6830dec42`）、Android APK（versionCode 51，`12f0b6490ecd70d860e2fabf0d45285301551275d6c9e6f8cc8c505ac41b65ef`）；各自 `.sha256` 一致。
- Windows 便携包在 Wine 8 复验：`digilegacy-server.exe` 0.0.51 `/api/v1/health` → 68 契约 / schema 22 / 34 表；`security.init` 成功；Chromium 冒烟 24/24 PASS（`docs/operations/measurements/windows051-wine-live-2026-12-26.json`）；`digilegacy-cli.exe health` → `ok · schema 22 · 34 tables`；`digilegacy-mcp.exe initialize` → `digilegacy-mcp 0.0.51`。
- Android APK 0.0.51：v2/v3 签名校验通过，内嵌最终 Web 产物 `index-DDcx1La2.js` / `index-IjOyq6vc.css` 与重新编译的 arm64 `libdigilegacy_server.so`。

### 边界

- 0.0.51 是界面/体验版本，不新增后端能力、契约、schema 或平台接入；原有 bearer 链接、本机兜底、离线包边界不变。
- Android APK 0.0.51 已构建/签名/静态校验；当前环境无真机/模拟器（无 `/dev/kvm`）未实测。Windows exe 未商业签名，原生 Windows 10/11 双击与 SmartScreen 仍需手动验收。
- 真实家庭试点（3–5 组）与人工屏幕阅读器走查仍未开展。

## [0.0.50] - 2026-12-26

### 新增

- **控制台首次设置保险库（Windows / Android / Web）。** 新契约命令 `security.init`（`POST /api/v1/security/init`，`write` 权限、必须携带本机写令牌，只在保险库未初始化时可成功，不向 MCP/Agent 开放）。新装首次打开显示全屏「首次设置保险库」：输入两次主密码（至少 8 位）→ 显示只出现一次的恢复码（可复制/下载文本）→ 勾选“已离线保存”→ 完成进入控制台；可跳过，之后在「设置 → 安全与数据」补设。本地 CLI `digilegacy security init` 仍保留。Android 离线模式不再需要电脑或 CLI；重启后显示既有锁屏（主密码或恢复码解锁）。
- **家人领取链接有期限。** 新链接首次签发 90 天内有效；首次成功打开后，30 天无访问自动失效，每次访问刷新 `last_used_at` 并顺延；签到或手动撤销立即关闭全部链接。schema 不变（仍 v22 / 34 表）。`deliverables.handoff` 为每条链接返回 `expiresAt`，交付页显示“有效期至 …”。
- **本机模式警示与一键离线兜底。** 未配置 `DIGILEGACY_PUBLIC_URL` 时，交付页「家人领取页」直接提示“这台电脑关机或离线时，家人打不开领取页”，并提供「下载离线交接包」按钮，生成并下载单文件 HTML 交接包（18 KB、零脚本、可打印）。就绪清单四项保留。
- **主屏幕 Web App 元数据。** 新增 `manifest.webmanifest`、192/512 PNG 图标、`icon.svg`、`apple-touch-icon` 与 Apple/Android 主屏幕 meta，iPhone Safari 与 Android 浏览器可“添加到主屏幕”（Web App 需连接运行中的服务；离线兜底仍是零脚本交接包 HTML）。
- **常驻部署指南。** `RUNBOOK` 中英文新增「常驻守护模式」：用 systemd/进程守护 + 持久数据目录、仅监听回环并由 TLS 反代、设置 `DIGILEGACY_PUBLIC_URL`、配置并测试 SMTP/飞书/企业微信/Webhook、启用 DMS 与签到、用蜂窝网络实测领取链接、保留纸质/加密 U 盘离线包。

### 变更

- 版本 0.0.50；契约 68 命令 / 23 工具 / 89 schema / 21 错误码；schema v22 / 34 表不变。
- 为真实首次设置功能调整预算：入口 134→142 KB，JS gzip 193→202 KB，CSS gzip 38→40 KB，总 gzip 231→237 KB（记录于 `tools/bench/budgets.json`）。当前构建：入口 140.62/142、JS 197.48/202、CSS 38.57/40、总 236.05/237。
- `platforms/android/AndroidManifest.xml` 与 `tools/package/build_android.sh` 升到 versionCode 50 / versionName 0.0.50。
- 安全文档移除“首次设置只走 CLI”的旧限制，写明写令牌鉴权的首次设置与领取链接过期/撤销模型；DESKTOP-ANDROID 指南补首次设置保险库步骤。

### 验证

- `./tools/verify.sh` 退出码 0：**245 Rust + 150 Web 测试**，fmt/clippy/typecheck/build 通过；预算 OK（见上）。
- 真实 Chromium（390px）首次设置端到端：新库显示「首次设置保险库」→ 两次密码不一致不发请求 → 提交创建保险库 → 恢复码格式 `XXXX-XXXX-XXXX-XXXX-XXXX-XXXX` → 未勾选离线保存时完成按钮禁用 → 完成后进入控制台 → API 锁定并刷新显示锁屏 → 错密码提示「主密码不正确」→ 主密码解锁；0 页面错误；320/390/1280 首次设置横向溢出为 0（证据 `docs/operations/measurements/real-use-0.0.50-2026-12-26.json`，截图 `docs/assets/screenshots/0.0.50/`）。
- HTTP 鉴权/一次性实测：无令牌 → 401 `AUTH_REQUIRED`；短密码 → `INVALID_ARGS`；合法 → `configured: true`、`locked: false`、返回恢复码；二次初始化 → `CONFLICT`。
- 领取链接过期实测：样例触发的新链接 HTTP 200 且含持有人内容；把链接时间改为久远值后同一链接返回 404 且包含“过期”。单测覆盖 90 天首次窗口、30 天活跃窗口、近期访问保持有效。
- 交付 UI 端到端（Chromium，390px）：本机模式警示可见，离线包按钮生成并下载 `digilegacy-handoff-*.html`（18,414 字节、合法 HTML），返回链接 `expiresAt`；截图 `05-local-fallback-offline-390.png`。
- 重建 0.0.50 包：Linux tar.gz、Windows 便携 zip（真实 `x86_64-pc-windows-gnu` exe）、Android APK（versionCode 50、内嵌真实 arm64 服务端、v2/v3 签名、含 `platform-guides.json` 与 manifest/图标）。哈希见各 `.sha256`；Windows 0.0.50 exe 在 Wine 8 重跑：health 返回 0.0.50 / 68 契约 / schema 22 / 34 表；无令牌 `POST /api/v1/security/init` 返回 `AUTH_REQUIRED`，带令牌成功创建保险库并返回恢复码；Chromium 24/24 PASS（`windows050-wine-live-2026-12-26.json`）；带保险库口令的 CLI health 输出 `ok · schema 22 · 34 tables`；MCP initialize 返回 `digilegacy-mcp 0.0.50`。

### 边界

- 家人领取页仍是只读 bearer 链接：过期 + 撤销降低暴露，但没有家属账号或第二因子（访问码/2FA）。
- 本机/便携包在电脑/手机关机时仍无法提供领取页；自动释放需按 RUNBOOK 常驻部署。应用已明确警示并提供离线包，但不会替用户托管服务器。
- Android APK 0.0.50 已构建/签名/静态校验，当前环境无真机/模拟器（无 `/dev/kvm`）未实测。iOS 为 Safari 主屏幕 Web App，不是原生 iOS 应用；macOS 原生包仍未提供。
- Windows exe 未商业代码签名；0.0.50 已在 Wine 8 运行，原生 Windows 10/11 双击与 SmartScreen 仍需手动验收。真实家庭试点仍未开展。

## [0.0.49] - 2026-12-26

### 新增

- **资产平台官方入口与授权边界。** 资产卡片在识别到平台后显示「官方入口」小按钮；资产详情新增官方入口面板：直达平台官网、到官方平台做什么、以及可展开的边界说明（为什么不能一键自动读余额/聊天记录/存单）。资产编辑时输入已知平台会提示官方入口；`/assets/discover` 每张建议卡也有独立官方入口且不影响勾选。首批收录 7 个高频平台（微信、支付宝、中国银行、iCloud、阿里云、国家社会保险公共服务平台、腾讯QQ邮箱），使用最小别名匹配；`微信 / 支付宝 / 运营商` 这类混合值故意不跳任意一个平台。链接在新窗口打开（`rel="noopener noreferrer"`），Android WebView 增加多窗口处理，把 `target="_blank"` 官方链接交给系统浏览器。入口步骤与面板文案从同源 `/platform-guides.json` 加载，JS chunk 仅 1.57 KB gzip。`platformLinks.test.ts` 新增 4 条测试。
- **不代登录、不抓取。** 微信/支付宝开放平台授权通常只返回用户标识/昵称/头像，不提供钱包、账单、聊天记录或存单；银行、运营商、社保没有面向个人开发者的通用资产查询 API。本系统不收集平台密码、验证码或 Cookie；用户在官方平台核对/导出后，可把官方导出文件加密上传到「凭证附件」。
- **320–1440px 全站响应式溢出修复。** ≤520px 隐藏顶栏重复面包屑（此前被挤成几像素）；`/procedures` 说明计数换行；`/automation/runs/new` 表单移除固定宽度溢出；`/settings` 栅格改为 `minmax(0,1fr)`；资产「添加」下拉在手机上改为左对齐；运行详情 JSON/步骤卡自动换行并约束宽度；工具目录工具栏与卡片重排；资产卡片栅格与超长名称/平台约束；安全页“最近备份”时间戳可换行；全局标题与正文增加 `overflow-wrap:anywhere`。
- **0.0.49 响应式证据：** 112 个路由×宽度检查（16 路由 × 7 宽度）、234 个交互状态（抽屉、编辑器、向导步骤、场景、筛选、表单、生成预览、运行详情）、40 个补充状态（政策详情、5 种交付物预览、检查点列表、设置表单）和 12 个超长内容检查全部零页面溢出、零离屏/截断元素；家人领取页在 320/390/1280px 无页面溢出（6 列联系人表在 `.table-wrap` 内横向滚动）。证据：`docs/operations/measurements/responsive-platform-0.0.49-2026-12-26.json`。

### 变更

- 版本 0.0.49；契约不变（67 命令 / 23 工具 / 87 schema / 21 错误码）；schema v22 / 34 表不变。
- 为真实平台入口功能调整预算：JS gzip 总计 190→193 KB、总 gzip 228→231 KB（懒加载 `platformLinks` 1.57 KB + 资产详情面板；步骤/文案放 5.5 KB 同源 JSON）。当前：入口 133.83/134 KB、vendor 101.83/130 KB、最大路由 41.33/44 KB（FirstDayView）、JS gzip 192.41/193 KB、CSS 37.68/38 KB、总 230.08/231 KB。
- `platforms/android/AndroidManifest.xml` 与 `tools/package/build_android.sh` 升到 versionCode 49 / versionName 0.0.49；`MainActivity` 新增 `onCreateWindow` 将官方平台链接交给系统浏览器。

### 验证

- `./tools/verify.sh` 退出码 0：**242 Rust + 147 Web 测试**（27 个 Web 文件，新增 `platformLinks.test.ts` 4 条通过），fmt/clippy/typecheck/build 通过；预算 OK。
- 真实 Chromium 在 320/360/390/414/768/1280/1440px 对构建后的 0.0.49 控制台做响应式审计：112 路由 + 234 交互状态 + 40 补充状态 + 12 超长内容全部通过；平台入口端到端验证：点卡片主体进入详情、点「官方入口」开外部弹窗且当前页不跳转、目录页点官方入口不改变勾选、详情展开边界说明、附件锚点滚动到加密凭证附件区。
- 重新构建 0.0.49 Linux 包、Windows 便携包（真实 `x86_64-pc-windows-gnu` exe）和 Android APK（arm64-v8a、内嵌真实 arm64 服务端、versionCode 49 / versionName 0.0.49、v2/v3 签名、仅 `INTERNET` 权限、内含 `platform-guides.json`）。哈希见各 `.sha256` 文件。
- **Windows 0.0.49 真实执行：** 解压后的 0.0.49 `digilegacy-server.exe` 在 Wine 8 中运行，`/api/v1/health` 返回 `version 0.0.49` / schema 22 / 34 表 / 67 契约；真实 Chromium 冒烟 **24/24 PASS**（`docs/operations/measurements/windows049-wine-live-2026-12-26.json`）；`digilegacy-cli.exe health` 输出 `ok · schema 22 · 34 tables`；`digilegacy-mcp.exe` 对 `initialize` 返回 serverInfo `digilegacy-mcp` 版本 `0.0.49`（Wine 缺 `bcryptprimitives.dll`，仅在测试目录临时放 shim，不随包分发）。

### 边界

- 平台自动取数有意不做：这些消费级平台的官方 OAuth 只返回身份信息，银行/运营商/社保没有个人资产接口；资产金额、凭证位置仍由用户确认后填写，官方入口只是减少查入口的麻烦，不替代官方授权。
- Android APK 已重建并通过静态校验，但当前环境仍无真机/模拟器（无 `/dev/kvm`）；外部浏览器跳转与内嵌服务端仍需真机过一遍。
- Windows exe 未做商业代码签名；0.0.49 已在 Wine 8 真实执行，但仍需在原生 Windows 10/11 上手动验证双击、默认浏览器打开与 SmartScreen；macOS 原生包仍未提供。

## [0.0.48] - 2026-12-26

### 新增

- **真实 Windows 便携包。** `packages/digilegacy-0.0.48-windows-x86_64.zip` 包含交叉编译的真实 `digilegacy-server.exe`、`digilegacy-cli.exe`、`digilegacy-mcp.exe`（PE32+ x86_64，不捆绑 MinGW 运行库，只依赖 Windows 系统 DLL/UCRT）、完整 Web 控制台、内容库、运维文档，以及 `Start-DigiLegacy.cmd` / `Stop-DigiLegacy.cmd` 和 PowerShell 脚本。启动器把数据放在 `%LOCALAPPDATA%\DigiLegacy`（可用 `DIGILEGACY_HOME` 覆盖），首次生成随机写令牌存入 `etc\config.json`，默认绑定 `127.0.0.1:8787`（占用则顺延到 8810），启动真实服务、轮询 `/api/v1/health`，就绪后用默认浏览器打开 `http://127.0.0.1:<port>/#token=<token>`。`tools/package/build_windows.sh` 可重新生成 zip 与 SHA-256。
- **真实 Android APK（内嵌服务端）。** `packages/digilegacy-0.0.48-android-arm64.apk`（7.1 MB，`com.badhope.digilegacy`，versionCode 48，minSdk 24，targetSdk 34，arm64-v8a，本地密钥 v2/v3 签名且密钥不入库）打包真实 arm64 `libdigilegacy_server.so` 与 Web 控制台。`MainActivity` 是零第三方依赖的 Java 外壳：**本机模式**在随机回环端口启动内嵌服务并生成随机写令牌，用 WebView 打开真实控制台；**服务器模式**连接 Windows/Linux 局域网或 HTTPS 服务；可直接打开家人领取链接（`/family/<token>` 或完整 URL）；下载文件保存到 `下载/DigiLegacy/`；返回键先走 WebView 历史；外部链接用系统浏览器打开。只申请 `INTERNET` 权限。源码在 `platforms/android/`，构建脚本 `tools/package/build_android.sh`。
- **Web → Android 下载桥。** 新增 `web/src/platform/download.ts`：存在 `window.DigiLegacyAndroid.saveBase64(name, mime, base64)` 时优先走 Android 桥，否则回退到浏览器普通 anchor 下载。第一天行动单、2 分钟体检应急行动卡/完整离线包、JSON 备份和资产附件统一走 `saveBlob` / `saveText`，Android WebView 能拿到真实文件字节。`web/src/platform/download.test.ts` 新增 3 条单元测试。
- **运维文档。** 新增 `docs/operations/DESKTOP-ANDROID.md`，写清 Windows/Android 使用方式、安全边界、启动器行为与构建命令。

### 变更

- 版本 0.0.48；契约不变（67 命令 / 23 工具 / 87 schema / 21 错误码）；schema v22 / 34 表不变。
- 体积预算仍在限额内：JS gzip 189.65/190 KB、CSS gzip 36.37/38 KB、总计 226.03/228 KB（新增懒加载 `download` chunk）。

### 验证

- `./tools/verify.sh` 退出码 0：**242 Rust + 143 Web 测试**（26 个 Web 文件，新增 `download.test.ts` 3 条通过），fmt/clippy/typecheck/build 通过；预算 OK — 入口 133.79/134 KB、vendor 101.83/130 KB、最大路由 41.33/44 KB（FirstDayView）、JS gzip 189.65/190 KB、CSS 36.37/38 KB、总计 226.03/228 KB。
- **Android 构建产物：** `build_android.sh` 退出码 0；`aapt2 dump badging` 确认包名 `com.badhope.digilegacy`、versionCode 48 / versionName 0.0.48、minSdk 24、targetSdk 34、仅 `INTERNET` 权限、native-code `arm64-v8a`；`apksigner verify` 通过 v2/v3；APK 内含 `classes.dex`（35 KB）、`lib/arm64-v8a/libdigilegacy_server.so`（ELF AArch64 PIE，19 MB，解释器 `/system/bin/linker64`，仅依赖 `libdl/liblog/libm/libc`）、Web 入口与资源、含 `DigiLegacyAndroid` 桥的 chunk；摘要见 `packages/digilegacy-0.0.48-android-arm64.apk.sha256`。
- **Windows 真实执行（Wine 8.0.2，不是重写 mock）：** 实际 `.exe` 与构建出的 Web 控制台一起运行：`digilegacy-server.exe` 的 `/api/v1/health` 返回 `version 0.0.48`、schema 22、34 表、67 契约；真实 Chromium 冒烟 **24/24 PASS**（`docs/operations/measurements/windows-wine-live-0.0.48-2026-12-26.json`）；真实 2 分钟体检写库流程 PASS、无控制台错误（`docs/operations/measurements/windows-wine-quick-check-0.0.48-2026-12-26.json`）；`digilegacy-cli.exe health` 输出 `ok · schema 22 · 34 tables`；`digilegacy-mcp.exe` 对 JSON-RPC `initialize` 返回 serverInfo `digilegacy-mcp` 版本 `0.0.48`。PowerShell 启动器已通过 pwsh 7 语法检查，并用同一套环境变量契约完成过启动/健康检查/停止逻辑测试；本次 Linux 环境未执行 Windows 原生双击路径（见边界）。
- **Android 静态验证：** APK 已构建并签名；当前环境没有 Android 设备/模拟器（无 `/dev/kvm`），不声称已完成真机安装、启动与 WebView 保存文件验证。

### 边界

- Android APK 仅 arm64-v8a，使用本地密钥签名；当前环境未在真机或模拟器安装，所以内嵌服务启动与 WebView 桥由构建产物、单元测试和主机侧等价验证支撑，不是设备实测。上架应用商店仍需自有正式签名密钥。
- Windows 可执行文件未做商业代码签名（SmartScreen 可能提示），面向 Windows 10/11 x64（UCRT），本次在 Wine 8 中真实执行而非原生 Windows 桌面；原生 `.cmd`/PowerShell 双击、Windows Defender 与默认浏览器打开行为仍需在一台真实 Windows 电脑上手动过一遍。
- Windows 默认仍只监听回环地址；公网家人领取链接仍需 HTTPS 反向代理并配置 `publicUrl`。
- 桌面与 Android 包不含统计或广告 SDK；不配置服务器/公网地址时数据只在本机。

## [0.0.47] - 2026-12-26

### 新增

- **生前应急 / 身后继承彻底分开。** `/procedures` 从 8 条扩到 **14 条官方路径**，每张卡新增 `lifecycle`（`alive` 生前应急 / `after_death` 身后继承）与 `nextReviewAt`（2027-03-26）。新增 6 条生前路径：住院时银行存款与存单（`bank-deposit-alive`）、住院医保结算与亲情账户（`medical-insurance-alive`）、潮州公积金大病提取（`housing-fund-illness`）、手机号挂失补卡保号（`mobile-carrier-alive`）、微信/支付宝账号安全与挂失（`wechat-alipay-alive`）、银行卡/支付账户挂失（`bank-card-alive`）；8 条身后路径只允许出现在「家人离世第一天」。
- **`/first-day` 生还场景不再混入继承流程。** 「联系不上爸妈」「爸爸住院急用钱」的资产卡不再匹配已故存款继承政策，改为显示“人还在世，不走继承、销户流程”；第四项统计改成当前场景官方路径数（3 / 3 / 8）；路径卡显示生命周期标签与下次复核日期。零脚本行动单在生前场景写明“当前是生前应急场景：只走生前能办的手续，不要走身故继承或销户流程”，不含任何继承材料；只有离世第一天的行动单才包含中国银行继承政策、死亡证明与殡葬路径。
- **知识保鲜工具。** 新增 `tools/procedures/link_check.py` 巡检路径库全部官方来源链接（14 张卡、23 条链接、18 个独立 URL），输出带时间戳的 JSON。2026-12-26 运行结果：17/18 可访问；国家卫健委页面返回 HTTP 412（站点反爬），保留人工浏览器复核标记。每张卡显示下次复核日期 2027-03-26。
- **家庭模式信息架构。** 侧边栏收成三组：家庭交接（概览、资产、规划、交付）、应急工具（第一天路径、官方路径）、弱化的「高级（运维）」（自动化）。`/quick-check` 下载物改名为 **2 分钟体检应急行动卡**（简版看风险），不再和「第一天行动单」「离线家庭交接包」重名；`/quick-check` 用一句话讲清三者用途。政策库顶部新增横幅：152 条平台政策多为未核实线索，先看带来源和复核日期的官方办理路径。
- **安全与恢复边界提示。** 家人领取页新增独立隐私边界提示（bearer 链接“转发即视为交给对方”，只发信任家人，不需要立刻撤销，更强保护用离线家庭交接包）。设置页说明单写令牌可修改全部数据、不要截图/投屏/转发含 `#token` 的地址，并明确 JSON 备份只作异地归档、不能一键导回（恢复用检查点）。中英文 i18n 同步补齐。
- **试点工具包与静态演示站构建脚本。** `04-真实家庭试点工具包.md` 更新到 0.0.47 口径：三个任务分别测生前/身后是否分清、三种导出物是否分清、行动单断网可用与隐私边界理解。新增 `tools/package/build_demo_site.sh`，可生成纯前端 mock 演示站 zip（`packages/digilegacy-demo-site.zip`），可上传任意静态站点；本次未擅自部署上线。
- **测试。** `procedures.test.ts` 校验 14 条完整卡、生命周期与场景互斥、6 已核对 + 8 已标注来源、下次复核日期与分类数量；`firstDay.test.ts` 新增“继承政策只在离世第一天出现”和“联系不上爸妈行动单不含继承步骤”；验收脚本 `first_day.py`、`procedures.py` 双向断言语义拆分。

### 变更

- 版本 0.0.47；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码；schema v22 / 34 表不变，无后端或数据库改动。
- 体积预算不变：入口 133.75/134 KB、vendor 101.83/130 KB、最大路由 41.50/44 KB（FirstDayView）、JS gzip 189.41/190 KB、CSS gzip 36.37/38 KB、总 225.79/228 KB。
- `tools/verify.sh` 增加 `tools/procedures/link_check.py` 编译检查。

### 验证

- `./tools/verify.sh` exit 0：**242 Rust + 140 Web 测试**，fmt/clippy/typecheck/build 干净；预算 OK（同上）。
- 已安装 0.0.47 包真实 Chromium（`tools/visual/procedures.py`）：14 张卡、6 个筛选、6 张生前应急 + 8 张身后继承、23 条官方来源链接（18 个独立 HTTPS URL）、6 张已核对 + 8 张已标注来源待逐项核实；殡葬筛选 1 张卡含 0768-6701347 与官方限定文案；金融筛选 5 张；显示下次复核 2027-03-26；390px 无溢出、零控制台错误；证据 `docs/operations/measurements/procedures-0.0.47-2026-12-26.json`。
- 已安装 0.0.47 包真实 Chromium（`tools/visual/first_day.py`）：手机场景统计 2 / 6 / 0 / 3，三条生前路径；医院场景显示生前提示，资产与路径均无继承来源链接、无「死亡证明 / 继承公证书 / 已故」字样，三条生前路径；离世第一天场景才出现死亡证明 / 殡葬 / 社保前三条与中国银行继承政策；下载的医院行动单 **12,997 字节**、0 脚本、含生前提示且不含「中国银行 / 死亡证明 / 继承公证书 / 已故存款人 / 身后继承」；下载的离世第一天行动单 **23,875 字节**、0 脚本、含继承政策与身后前三条路径；390px 无溢出、零控制台错误；证据 `docs/operations/measurements/first-day-0.0.47-2026-12-26.json`。
- 已安装包真实浏览器冒烟 **24/24 PASS**、axe 0、页面/API 错误 0、无横向溢出（`docs/operations/measurements/live-browser-0.0.47-2026-12-26.json`）；归档 `packages/digilegacy-0.0.47-linux-x86_64.tar.gz`（sha256 以同目录 `.sha256` 侧车为准）；干净机演练 **14/14 PASS**（`docs/operations/measurements/install-0.0.47-2026-12-26.json`）。
- 链接巡检证据：`docs/operations/measurements/procedure-links-0.0.47-2026-12-26.json`——18 个独立 URL，17 个可访问，1 个 HTTP 412（国家卫健委反爬，需人工浏览器核对）。

### 边界

- 路径卡仍是官方入口索引与材料/顺序提醒，不是法律意见或全国办事手册；属地窗口可能要求不同材料，8 张 `source_cited` 卡尤其需要先打官方电话。
- 家人领取页仍是无二次验证的 bearer 链接，没有家属账号；转发给他人等于交给对方，不需要时立即撤销。本机仍只有一个写令牌；JSON 备份仍不能一键导回（用检查点恢复）。
- 3–5 组真实家庭试点、Windows/macOS 原生包、公开在线演示站、真实 SMTP/跨天触发长链路、人工屏幕阅读器与老人打印体验仍未完成，0.0.47 不作已完成宣称。

## [0.0.46] - 2026-12-25

### 新增

- **官方办理路径库（`/procedures`）。** `content/procedures/procedures.json` 收录 8 条高频官方路径：死亡证明与户籍注销、民政/殡仪馆官方入口、社保医保养老金、住房公积金、银行存款与存单、手机号与运营商、微信零钱与支付宝余额、继承公证与法律咨询。每张卡包含办理步骤、可能材料、去哪办、官方电话、一条或多条官方来源链接、溯源状态（`verified` / `source_cited`）、核对日期与地区提示。页面支持按政务/金融/通信平台/公证法律/身后事筛选、打印，并有白话边界横幅。
- **殡葬官方入口（不碰商业一条龙）。** 民政/殡葬卡列出潮州市殡仪馆（0768-6701347，24 小时）、潮州市民政局（0768-2285361）、12345 与投诉电话，附 `chaozhou.gov.cn` 官方来源与核对日期；明确不卖商业“一条龙”、不做收费代办、不收转介费，只推荐官方渠道。
- **接入 `/first-day` 与行动单。** `/first-day` 按当前事故场景突出前 3 条路径（手机：运营商、微信支付宝、银行；医院：银行、社保、公积金；离世第一天：死亡证明、殡葬、社保），其余路径折叠展示，并链接完整路径库；下载的第一天行动单包含当前场景全部匹配路径——医院场景验收产物 **13,896 字节**（此前 7,854 字节）、零脚本、可打印。概览体检卡、`/first-day` 页头、`/quick-check` 报告与新路由 `/procedures` 均加入口。
- **测试与验收。** 新增 `procedures.test.ts`（4 条：元数据完整且有来源、场景排序、类别筛选与溯源标签、殡葬/银行官方边界）与 1 条行动单测试；路由无障碍门禁增至 19 条；live smoke 增加 `/procedures` 桌面与 390px 移动端（24 路由）。新增 `tools/visual/procedures.py` 在已安装 0.0.46 发布包上验收：8 张卡、6 个筛选、14 条 HTTPS 官方来源、5 张已核对 / 3 张已标注来源待核实、殡葬筛选含电话与官方限定文案、金融筛选、390/390、零控制台错误。证据 `docs/operations/measurements/procedures-0.0.46-2026-12-25.json`、`first-day-0.0.46-2026-12-25.json`；截图 `docs/assets/screenshots/0.0.46/`。

### 变更

- 版本 0.0.46；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码；schema v22 / 34 表不变。路径库为前端静态数据，不新增后端命令或数据库改动。
- 为路径库与页面上调体积预算：单路由 40→44 KB、JS gzip 178→190 KB、CSS 36→38 KB、总 214→228 KB（入口 131.97/134 KB 不变）。`tools/verify.sh` 增加 `tools/visual/procedures.py` 编译检查。
- 两份 README 增加 0.0.46 截图表与能力说明。

### 验证

- `./tools/verify.sh` exit 0：**242 Rust + 138 Web（25 文件）**测试通过，fmt/clippy/typecheck/build 干净；预算 OK（入口 131.97/134 KB、vendor 101.83/130 KB、最大路由 39.44/44 KB FirstDayView、JS gzip 185.07/190 KB、CSS 36.21/38 KB、总 221.28/228 KB）。
- 已安装发布包上的真实 Chromium：`/procedures` 显示 8 张卡、6 个筛选、**14 条 HTTPS 官方来源链接**，5 张标「已核对官方来源」、3 张标「已标注来源，待逐项核实」；筛选「身后事」只剩殡葬卡，含 0768-6701347、只列官方渠道文案与 `chaozhou.gov.cn` 来源；390px scrollWidth = 390；零控制台错误。
- 同一发布包上的 `/first-day`：手机场景显示运营商/微信支付宝/银行三张路径卡；离世第一天场景前三条为死亡证明/殡葬/社保，另折叠 5 条；下载的 **13,896 字节**行动单包含官方办理路径、不推荐商业一条龙文案、0 个 `<script>` 与打印 CSS。
- 已安装发布包上的真实浏览器冒烟 **24/24 PASS**（新增 `/procedures` 桌面与移动端），axe 0 违规、页面/API 错误 0、无横向溢出（`docs/operations/measurements/live-browser-0.0.46-2026-12-25.json`）。
- 归档 `packages/digilegacy-0.0.46-linux-x86_64.tar.gz`（sha256 `6e4c50967c45733e78365a9919c1c2dfcd7133c4f514600ddcf475e4b55b7a02`，同目录 `.sha256` 为准）；干净机演练 **14/14 PASS**（`docs/operations/measurements/install-0.0.46-2026-12-25.json`）。

### 边界

- 路径卡是官方入口索引与材料/顺序提醒，不是法律意见、官方承诺或全国办事大全；各地窗口可能要求不同材料，每张卡的地区提示已说明。
- 核实状态按卡区分：`verified` 表示 2026-12-26 打开并核对了所引官方页面中的要点（其中潮州公积金、殡葬联系方式属地方口径）；`source_cited` 表示附了官方规定/平台入口或官方公开说明，但未逐项确认属地窗口材料。
- 殡葬内容严格限定官方渠道，不接商业“一条龙”、不报价、不导流；真实家庭试点、Windows/macOS 包与公开在线演示站仍未做。

## [0.0.45] - 2026-12-25

### 新增

- **第一天行动路径（`/first-day`）。** 懒加载路由读取真实计划、在用资产与政策库（分页只读），按「联系不上爸妈 / 爸爸住院急用钱 / 家人离世第一天」三个事故场景确定性排序：先打给谁、四项实时统计（可联系家人、在用资产、缺凭证位置、匹配到路径）、优先 5 项资产及受益人与凭证位置、可展开的其余资产、今天先做的五件事。空库欢迎卡、概览体检卡与 `/quick-check` 报告都加入口。
- **平台路径预览与溯源。** 每项优先资产先按平台名精确匹配政策库，再用少量关键词规则（微信/微信支付按资产类型区分、支付宝、公积金、社保、医保、域名、博客、iCloud/Apple ID、QQ、GitHub、网盘等）。匹配到的卡片显示「材料 / 口径」、办理线索、溯源状态（默认「未核实，以官方为准」）和官方来源链接（仅接受 `http(s)://`）；未匹配的平台直接说明暂无条目，不借用别的平台材料。
- **零脚本「第一天行动单」。** 在浏览器本地生成自包含、可打印的 HTML（验收中约 7.9 KB），包含持有人、场景、联系人、按序资产、政策提示和今日步骤；用户文本与 URL 做转义/校验；文件名 `digilegacy-first-day-<scenario>-YYYY-MM-DD.html`。
- **测试与验收证据。** 新增 `firstDay.test.ts` 覆盖场景排序、政策匹配不猜测、缺口、前 5 项与其余拆分、HTML 转义、URL 清洗与文件名；路由无障碍门禁覆盖 `/first-day`（18 条）；live smoke 增加 first-day 桌面与 390px 移动端（22 路由）。新增 `tools/visual/first_day.py` 在已安装 0.0.45 发布包上走通载入样例、三场景切换、政策溯源、行动单下载与 390px 布局。证据 `docs/operations/measurements/first-day-0.0.45-2026-12-25.json`；截图 `docs/assets/screenshots/0.0.45/`。

### 变更

- 版本 0.0.45；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码；schema v22 / 34 表不变。路由文案放在 `content/i18n/first-day/{zh-CN,en-US}.json`，只随懒加载路由块加载。
- 为新懒加载路由与入口链接上调体积预算：入口 132→134 KB、单路由 28→40 KB、JS gzip 166→178 KB、CSS 34→36 KB、总 200→214 KB。`tools/verify.sh` 增加 `tools/visual/first_day.py` 编译检查。
- 两份 README 增加 0.0.45 截图表与能力说明。

### 验证

- `./tools/verify.sh` exit 0：**242 Rust + 132 Web（24 文件）**测试通过，fmt/clippy/typecheck/build 干净；预算 OK（入口 131.51/134 KB、vendor 101.83/130 KB、最大路由 34.22/40 KB FirstDayView、JS gzip 176.07/178 KB、CSS 34.78/36 KB、总 210.85/214 KB）。
- 已安装发布包上的真实 API + Chromium 第一天路径：3 个场景、默认选中「联系不上爸妈」；2 位联系人（主要执行人林晓梅）；统计 `2 / 6 / 0 / 5`；医院场景首项为「定期存款」，凭证位置「书房保险柜 · 存单夹」，政策卡「中国银行 / 未核实，以官方为准 / 材料 / 口径 / 官方来源」，「查看其余 1 项资产」，今日 5 步；离世第一天场景首项为「社保与公积金记录」；无政策条目的家庭邮箱如实显示暂无条目；下载 **7,854 字节**第一天行动单（0 个 `<script>`、打印 CSS、边界声明）；390px scrollWidth = 390；零控制台错误。
- 已安装发布包上的真实浏览器冒烟 **22/22 PASS**（新增 first-day 桌面/移动端），axe 0 违规、页面/API 错误 0、无横向溢出（`docs/operations/measurements/live-browser-0.0.45-2026-12-25.json`）。
- 归档 `packages/digilegacy-0.0.45-linux-x86_64.tar.gz`（sha256 `61d65ea520221720c2fa31d8cbfc9fc205c1fe842e0acedee6bfa28cf4ca4ef1`，同目录 `.sha256` 为准）；干净机演练 **14/14 PASS**（`docs/operations/measurements/install-0.0.45-2026-12-25.json`）。

### 边界

- 第一天路径只读组合现有记录与政策库，不新增命令、不落库、不改任何数据。
- 政策条目默认全部未核实并显示溯源状态；路径用于提示去咨询官方客服，不保证所需材料或资格；关键词匹配是尽力而为，未匹配平台如实提示。
- 行动单与其余离线包一样中文优先；政策库覆盖因平台而异，自定义资产名可能匹配不到。
- 0.0.45 仍未加入真实家庭试点、Windows/macOS 包或公开在线演示站。

## [0.0.44] - 2026-12-25

### 新增

- **场景化家人事故演练。** 现有六问家人演练先选四个场景之一：**联系不上爸妈**（`phone_unreachable`）、**爸爸住院急用钱**（`hospital`）、**家人离世第一天**（`first_day`）和**常规演练**（`general`）；每个场景在既有计时器下给出三项限时演练任务，再回答同样的六项独立走通检查；双语文案写入 `content/i18n/{zh-CN,en-US}/ui.json`。
- **历史与审计记录场景。** `drill.record` 接受可选 `scenario`（默认 `general`），`DrillRun` 返回该字段；历史列表显示场景标签，`drill.record` 审计行带 `scenario=…`。场景任务卡只是演练提示，不是法律或医疗办理指南。
- **向后兼容存储。** 新演练把 `{scenario, checks}` 写入现有 `checks_json` 列，旧数组记录自动读回 `general`；不迁移数据库，schema 仍为 v22 / 34 表。
- **验收脚本与证据。** `tools/visual/drill_scenario.py` 在已安装 0.0.44 发布包上用真实 Chromium 走通：四张场景卡、医院任务、五个「能」+ 一个「不能」、保存为部分走通、历史场景标签、刷新后仍在、API 返回 `scenario=hospital`、390px 无溢出、零控制台错误。证据 `docs/operations/measurements/drill-scenario-0.0.44-2026-12-25.json`；截图 `docs/assets/screenshots/0.0.44/`。

### 变更

- 版本 0.0.44；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码；schema v22 / 34 表不变。`drill.record.input.json` 新增可选 `scenario` 枚举，`drill.output.json` 返回该字段；OpenAPI、mock 与 TS 类型已重新生成。
- 为场景卡、任务文案与双语文案上调体积预算：入口 130→132 KB、JS gzip 163→166 KB、CSS 33→34 KB、总 196→200 KB。
- `tools/verify.sh` 增加 `tools/visual/drill_scenario.py` 编译检查；两份 README 增加 0.0.44 截图表与能力说明。

### 验证

- `./tools/verify.sh` exit 0：**242 Rust + 125 Web（23 文件）**测试通过，fmt/clippy/typecheck/build 干净；预算 OK（入口 130.88/132 KB、vendor 101.83/130 KB、最大路由 25.98/28 KB QuickCheckView、JS gzip 164.02/166 KB、CSS 32.99/34 KB、总 197.02/200 KB）。
- 已安装发布包上的真实 API + Chromium 场景演练：4 个场景，默认选中「联系不上爸妈」，医院场景显示 3 项任务；保存为 **部分走通**、1 个卡点、场景标签「爸爸住院急用钱」；刷新后场景与卡点仍在；API 返回 `scenario=hospital`、`result=partial`、`blockerCount=1`、6 项检查；390px scrollWidth = 390；零控制台错误。
- 已安装发布包上的真实浏览器冒烟 **20/20 PASS**，axe 0 违规、页面/API 错误 0、无横向溢出（`docs/operations/measurements/live-browser-0.0.44-2026-12-25.json`）。
- 归档 `packages/digilegacy-0.0.44-linux-x86_64.tar.gz`（sha256 `992479737eedecec5b1b28e9c2ab58f7e9298cab3186e657a8be3877fecb23b8`，同目录 `.sha256` 为准）；干净机演练 **14/14 PASS**（`docs/operations/measurements/install-0.0.44-2026-12-25.json`）。

### 边界

- 场景任务卡只是家庭演练用的简短提示，不替代具体平台办理流程、法律意见，也不替代更深入的交接体检与离线包。
- 0.0.44 把场景存进不透明的 `checks_json` 列而非新增数据库列：API 与审计可见，但 SQL 不能直接用 JSON 操作符按场景查询。
- 场景演练文案为双语，家人演练周边页面仍与交付页其余部分一样以中文优先。

## [0.0.43] - 2026-12-25

### 新增

- **2 分钟家庭数字交接体检（`/quick-check`）。** 8 个中国家庭问题（持有人、第一联系人、手机号/微信/支付宝、存款/存单/社保、相册/聊天/云盘、凭证位置、家庭分工、演练）按确定性规则计 100 分；报告显示等级、最危险的三个缺口、今天就能做的三件事、资产交接地图与一句总结。不需要账号或写令牌，也不问任何密码。入口：空库欢迎卡主按钮 + 已有工作区体检卡链接。
- **第一天行动交接包（浏览器本地生成）。** 用 8 个回答在浏览器内生成零脚本、自包含、可打印的单文件 HTML（约 6.6 KB）：如果今天出事先做五件事、三个缺口、今日动作、联系人与凭证提醒、资产地图、以及“不是遗嘱 / 不含密码”的边界。匿名访问即可下载，不需要登录或写令牌。
- **一键保存到计划并生成完整离线包。** 空工作区且已连接写令牌时，向导保存持有人、主要执行人和最多 3 类占位资产（手机号/微信/支付宝、银行/社保、相册/云盘），然后调用现有 `handoff` 导出并下载完整离线家庭交接包。已有资产或继承人的工作区绝不覆盖：给出明确提示，只提供第一天包下载。用户输入会 trim，并在本地 HTML 中做转义；390px 手机无横向溢出。
- **测试与视觉证据。** Rust 仍 241；Web 120 → 125（23 文件，新增体检模型/HTML 单测和一条路由 axe 用例）。新增 `tools/visual/quick_check.py` 真实 API + Chromium 走通匿名下载、写令牌报告 63 分、本地第一天包、保存并生成完整离线包、资产页回读与移动端；证据 `docs/operations/measurements/quick-check-0.0.43-2026-12-25.json`，截图 `docs/assets/screenshots/0.0.43/`。

### 变更

- 版本 0.0.43；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码；schema v22 / 34 表不变。
- 为新懒加载路由与首页入口上调体积预算：入口 128→130 KB、单路由 26→28 KB、JS gzip 152→163 KB、CSS 32→33 KB、总 183→196 KB。`tools/visual/live_smoke.py` 新增 quick-check 桌面与移动端路由。
- 两份 README 增加 0.0.43 截图与能力说明；验收文档记录新流程与证据。

### 验证

- `./tools/verify.sh` exit 0：**241 Rust + 125 Web（23 文件）** 测试通过，fmt/clippy/typecheck/build 干净；预算 OK（入口 127.20/130 KB、vendor 101.83/130 KB、最大路由 25.98/28 KB QuickCheckView、JS gzip 162.32/163 KB、CSS 32.79/33 KB、总 195.11/196 KB）。
- 真实 API + Chromium 体检流程（`tools/visual/quick_check.py`）：匿名访问完成 8 题并下载 **6,595 字节**第一天包（0 个 `<script>`）；带写令牌的空工作区体检 **63 分 / 基本稳妥**、3 个缺口、3 件今日动作，下载 **6,639 字节**第一天包与 **14,790 字节**完整离线包，写入 3 项分类资产，390px scrollWidth = 390，零控制台错误。
- 真实浏览器冒烟 **20/20 PASS**（新增 quick-check 桌面与 390px 移动端），axe 0 违规、页面/API 错误 0、无横向溢出（`docs/operations/measurements/live-browser-0.0.43-2026-12-25.json`）。
- 归档 `packages/digilegacy-0.0.43-linux-x86_64.tar.gz`（sha256 `a73526cf827a12ef01e7ca9a6b8349b8369dc9782550e730ec95449a3e3c7a78`，同目录 `.sha256` 为准）；干净机演练 **14/14 PASS**（`docs/operations/measurements/install-0.0.43-2026-12-25.json`）。体检流程在已安装发布包上也通过。

### 边界

- 2 分钟体检是简短自评，不是法律、财务或医疗评估；完整体检与离线交接包仍是更深入的路径。
- 保存只在空工作区（无资产且无继承人）开放，不合并、不覆盖已有工作区。
- 0.0.43 体检向导与第一天包文案为中文优先；路由标题保留双语标签。
- 保存的分类资产是 8 个回答生成的占位项，不是完整资产清单；凭证位置故意留空，主体验收仍会提示补全。

## [0.0.42] - 2026-12-25

### 新增

- **API 同端口托管 Web 控制台。** `digilegacy-server` 现在把构建好的 SPA 与 `/api` 从同一端口提供（优先 `DIGILEGACY_WEB_DIR`，其次安装布局 `<prefix>/web`，再次源码 `web/dist`）。本机安装后直接打开 `http://127.0.0.1:8787/`，不再需要 nginx。未知 `/api/*` 与 `/family/*` 保持原有契约；无扩展名的 GET 回退 `index.html`；`/assets/*` 带长期不可变缓存头、缺失返回 404；含 `..`、`.`、`%` 或反斜杠的路径直接拒绝，canonicalize 阻止符号链接逃逸，非 GET/HEAD 返回 405。
- **本机即开即用登录链接。** `packaging/start.sh` 打印 Web 地址和带 `#token=<写令牌>` 的本机入口链接，有桌面环境时自动用 `xdg-open` 打开（`--no-open` 可关闭）；服务已运行时再次启动也会打印该链接。令牌只存 `sessionStorage`；`bootstrapToken` 模块在 Vue Router 读取地址前执行，读取后立刻从地址栏移除片段，不影响路由解析。
- **首次使用引导。** 空库欢迎卡新增「从空白开始：登记第一项资产」；浏览器没有写令牌时显示人话提示和「去设置 → 安全与数据」入口；演示操作遇到 `AUTH_REQUIRED` 也会翻译成同一句提示，不再露出原始 Authorization 错误。

### 变更

- **打包与安装文档。** 发布包快速开始改为 `install.sh` → `digilegacy-start` → 打开打印的本机链接；`packaging/README.md`、中英文安装文档与运行手册都补充同源托管与 `DIGILEGACY_WEB_DIR`，并把过期的 `schemaVersion: 19 / 32 tables` 更正为 **v22 / 34 tables**。`tools/package/clean_drill.py` 新增对 Web 首页、SPA 回退、哈希资源、缺失资源 404、启动脚本本机链接与带令牌 `demo.load` 的检查；`tools/verify.sh` 一并编译 `tools/visual/quick_start.py`。
- **版本与预算。** 工作区与 Web 版本升到 0.0.42；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码，schema v22 / 34 表不变。体积预算：JS gzip 151 → 152 KB、总 182 → 183 KB；入口 126.55/128 KB、单路由最大 24.63/26 KB（OverviewView）、CSS 31.06/32 KB。

### 验证

- `./tools/verify.sh` exit 0：**241 Rust + 120 Web（22 文件）** 测试通过，fmt/clippy/typecheck/build 干净，预算 OK（入口 126.55/128 KB、vendor 101.83/130 KB、单路由最大 24.63/26 KB、JS gzip 151.22/152 KB、CSS 31.06/32 KB、总 182.29/183 KB）。
- 真实 API + Chromium 本机入口验收（`tools/visual/quick_start.py`）：裸访问显示无令牌人话提示，演示按钮给出友好错误；打开 `/#token=…` 后令牌进入 `sessionStorage`、地址栏移除 `token=` 并跳到 `/overview`、出现“从空白开始”入口、载入样例家庭体检 **81** 分，零控制台错误。证据 `docs/operations/measurements/quick-start-0.0.42-2026-12-25.json`，截图 `docs/assets/screenshots/0.0.42/`。
- 单元测试：服务端覆盖同源 SPA/资源/路径穿越/404 契约；Web 覆盖 fragment/query 令牌消费、地址栏清理与无令牌无操作。
- 归档 `packages/digilegacy-0.0.42-linux-x86_64.tar.gz`（sha256 `cd8abad0a458a1c16ef4e348ac7dacad4df40930be28ea2a1133cbd7012e2e46`，同目录 `.sha256` 为准）；干净机演练 **14/14 PASS**——包含同源 Web、SPA 回退、哈希资源、缺失资源 404、启动脚本本机链接与带令牌 demo.load；证据 `docs/operations/measurements/install-0.0.42-2026-12-25.json`。已安装发布包上的 quick-start 浏览器验收也通过（端口 8791）。

### 边界

- 本机即开即用仍面向 Linux x86_64 发布包；0.0.42 不含 Windows/macOS 原生包或公开托管演示站。
- 启动脚本打印的本机链接把写令牌放在 URL fragment 中；片段不会发往服务端且读取后立即从地址栏移除，但仍会短暂出现在终端/浏览器里，只能在受信任机器使用、不要转发；公网部署仍应使用 nginx/TLS 与秘密令牌。
- 静态托管只服务一个 Web 根目录，未新增多租户或每用户登录。

## [0.0.41] - 2026-12-25

### 新增

- **离线家庭交接包。** `deliver.export` 新增 `handoff` 类型，生成单文件、零脚本、可打印的 HTML（`digilegacy-handoff-<时间戳>.html`，约 18 KB），包含持有人、资产构成、继承人联系人、边界提醒、四份交付物与打印样式。独立的 `handoff_offline_page` 路径把文案改成诚实的静态副本说明：标注「离线副本」，不会随修改或撤销自动更新；在线 `/family/<token>` 领取页仍保留可撤销链接文案。不要求触发链接已释放。
- **交付页第五张卡片。** 控制台以全宽卡片展示「离线家庭交接包」，走现有任务流水线生成与下载；`contracts/schemas/export.input.json` 的 `kind` 枚举增加 `handoff`，刷新 OpenAPI 并补齐双语文案（页面说明由「四份文件」改为「所有文件」）。
- **验收脚本与证据。** `tools/visual/offline_pack.py` 在全新实例上驱动真实 API + Chromium：载入样例家庭 → 交付页 → 生成 → 下载 → `file://` 打开 → 检查内容、0 个 `<script>`、无本地外链与 390px 布局。证据：`docs/operations/measurements/offline-pack-0.0.41-2026-12-25.json`。

### 变更

- 版本号 0.0.41；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码；schema v22 / 34 表不变。
- 两份 README 增加 0.0.41 离线包截图与交付能力说明；中英文运行手册记录 `handoff` 导出类型与静态副本边界；中英文 VERIFICATION 记录证据；比赛材料更新到 0.0.41 并新增 `04-真实家庭试点工具包.md`。

### 验证

- `./tools/verify.sh` exit 0：240 Rust + 117 Web（21 文件）测试通过，fmt/clippy/typecheck/build 干净，预算 OK（JS gzip 150.63/151 KB、CSS 31.04/32 KB、总 181.67/182 KB）。
- 真实 API + Chromium 离线包流程：生成 `digilegacy-handoff-20261225-063749.html`（18,414 字节），含林建国 / 云端家庭照片 / 数字遗产报告 / 办理清单，0 个 `<script>`、0 个 localhost 引用、含 `@media print`；`file://` 打开正文 2,973 字符且含持有人与照片；390px 无横向溢出；无页面错误。证据：`docs/operations/measurements/offline-pack-0.0.41-2026-12-25.json`，截图 `docs/assets/screenshots/0.0.41/`。
- 真实 Chromium 18 路由 **18/18 PASS**，axe 0 违规，无页面/API 错误，无横向溢出（`docs/operations/measurements/live-browser-0.0.41-2026-12-25.json`）。
- 归档 `packages/digilegacy-0.0.41-linux-x86_64.tar.gz`（sha256 `6250e50b10c6f47522fe7f200ee29e4b03ad7d5da02488bd03a216167f332311`），同目录 `.sha256` 为准；干净机演练 **12/12 PASS**（`docs/operations/measurements/install-0.0.41-2026-12-25.json`）。

### 边界

- 离线包是静态快照：记录修改不会更新，链接撤销也不会让它失效，文案已明确提示；在线 bearer 链接仍依赖实例在线。
- 离线包目前仅中文（复用家人领取页渲染器），0.0.41 不含英文离线版。
- 生成离线包需要持有人已认证会话，文件写入导出目录，除数据目录的文件级保护外不做额外静态加密。

## [0.0.40] - 2026-12-25

### 新增

- **确定性交接体检。** `core/domains/src/checkup.rs` 读取持有人档案、在用资产与平台、继承人和演练记录，100 分起按高风险 -25、建议完善 -8、提示 -3 计分；≥85「交接就绪」、≥60「基本稳妥」，否则「需要完善」。发现项带严重度、建议和是否可由 Agent 修复，最多 5 条修复步骤。新命令 `handoff.checkup`（`GET /api/v1/checkup`）。
- **样例家庭演示模式。** `core/application/src/demo.rs` 播种林建国、两位继承人（林晓梅有邮箱为主要执行人、林晓峰缺邮箱）和 6 项资产（家庭邮箱、微信与聊天记录、云端家庭照片、定期存款、社保与公积金记录、个人域名与博客），DMS 已启用。新命令 `demo.status`、`demo.load`、`demo.reset`、`demo.trigger`；已有真实数据时拒绝载入（`INVALID_ARGS`）；模拟触发在一个事务内写 4 条触发事件和含真实 `/family/<token>` 链接的通知草稿，不真实外发邮件。演示状态存 `app_settings`，schema 仍为 v22 / 34 表。
- **首页围绕体检与演示动线重做。** 顶部样例家庭横幅（四步进度条、重置、模拟触发、打开领取页、复制链接、沙盒说明）与空库欢迎卡；主卡为交接体检（100 分环、等级、摘要、资产/继承人完整度、三档严重度条、发现列表、Agent 可修复标签），内联展示审批 diff 与「批准并执行 / 暂不处理」，批准后轮询运行直到后台恢复完成再刷新体检（样例 81 → 89）；保留四步基础准备与原有三张可视化卡；移动端发现行两列排布、操作在第二行，390px 无横向溢出；中英文各 803 key。
- **mock 与测试。** mock overlay 支持演示状态、体检（审批前 73 / 后 81）与 Agent 运行/审批；新增 `web/src/platform/demoMock.test.ts` 与 3 个 Rust 演示/体检测试；新增可复现脚本 `tools/visual/demo_flow.py`。

### 变更

- 命令 62 → 67，schema 84 → 87，工具 23、错误码 21 不变；3 个新 schema 文件；重新生成 OpenAPI、Rust/TS 契约代码并同步 `tools/arch-check.mjs`。
- 两份 README 增加 0.0.40 截图与功能条目；中英文运行手册补充体检与演示模式说明（`demo.load` 会清空 21 张业务表，只用于空库或演示库）；中英文 VERIFICATION 记录 0.0.40 证据。
- 体积预算：单路由 24 → 26 KB（OverviewView 24.21 KB），JS gzip 146 → 151 KB，CSS 31 → 32 KB，总 178 → 182 KB。

### 验证

- `./tools/verify.sh` exit 0：239 Rust + 117 Web（21 文件）测试全部通过，fmt/clippy/typecheck/build 干净，预算 OK（入口 127.51/128 KB，vendor 104.27/130 KB，单路由最大 24.21/26 KB，JS gzip 150.49/151 KB，CSS 31.03/32 KB，总 181.52/182 KB）。
- 真实 API + Chromium 演示全流程：欢迎卡 → 载入样例 → 81 分 → 审批 diff（受益人林晓梅、联系方式 xiaomei.lin@example.com）→ 批准 → 89 分 → 模拟触发 → `/family/<43 位令牌>` 领取页含林建国与云端家庭照片（正文 2,931 字符）→ 390px 无横向溢出。证据 `docs/operations/measurements/demo-flow-0.0.40-2026-12-25.json`，截图 `docs/assets/screenshots/0.0.40/`。
- 真实 Chromium 路由冒烟 18/18 通过，axe 0 违规，无横向溢出（`docs/operations/measurements/live-browser-0.0.40-2026-12-25.json`）。
- 归档 `packages/digilegacy-0.0.40-linux-x86_64.tar.gz`，同目录 `.sha256` 为准；干净机演练 12/12 PASS（`docs/operations/measurements/install-0.0.40-2026-12-25.json`）。

### 边界

- 演示模式仅用于空库或演示库：`demo.load` 清空 21 张业务表并保留审计日志，禁止在生产库使用；`demo.trigger` 只写本地事件与通知草稿，不发邮件。
- 体检是确定性准备度清单，不是法律或财务评估；Agent 修复只涉及 `assets.update` 的受益人/联系方式字段，且必须人审。
- 81 → 89 只描述样例家庭；尚未做真实家庭可用性研究；政策库仍全部未核实，法律文本仍是草稿。

## [0.0.38] - 2026-12-25

### 新增

- **共享可视化组件层**：`web/src/shared/ui/` 新增七个零依赖组件并配 7 个单元测试——`ProgressRing`（SVG 进度环，中心数值与 clamp）、`StatStrip`（语义化 `<dl>` 统计条）、`BarList`（可点击横向条形图，带 `aria-pressed` 与选中事件）、`MeterBar`、`StackedBar`、`JourneyTrack`（完成 / 当前 / 警告 / 待办四态，可挂路由链接）和 `SparkBars`（带坐标标签的紧凑原生柱形图）。每张图都有可读标签，没有引入图表库。
- **资产清单围绕构成重做**：页面调用总览契约里的 `assetKinds`，画出按资产类型可点选筛选的构成 `BarList`，保留搜索与状态/类型筛选，工具栏显示“当前显示 N 项”，表格改为保留状态与类型标签的两列卡片；新建资产后同步刷新构成条。
- **规划页围绕就绪度重做**：顶部是 `ProgressRing` 加三阶段 `JourneyTrack`（持有人、继承人、释放链；继承人缺邮箱为琥珀警告）；下方是持有人与继承人卡片、触发条件汇总卡、四步释放流程 `JourneyTrack`（终点跳到交付页）以及元数据块；编辑和新增继承人的表单控件与原文案保持不变。
- **政策库围绕可信度重做**：新增库内概览面板，列已载入、库内总数、分类数，以及四段可信度 `StackedBar`，并明确标注“当前筛选载入 N 条”，不拿筛选结果冒充全库；候选面板只在确实有待审核候选时出现；列表改为可点选卡片，详情区字号放大。
- **自动化页围绕用量重做**：四块 `StatStrip` 显示运行数、等待审批、失败与 Token 用量；最近运行加入运行状态 `StackedBar` 并改为卡片按钮；用量侧栏改为近 14 天 `SparkBars` 和按模型的 `BarList`；“Token 用量”替代生硬术语。
- **其余控制台页面的可读性统一提升**：基础正文从 14px 提到 15px、行高 1.6；页头、区块卡片、按钮、指标卡与状态标签整体放大。`assetDetail`、`assets.discover`、`automation.approvals`、`runs`、`automation.tools`、`notfound`、`settings` 等内部 eyebrow 代码全部换成 i18n 文案。资产发现、资产详情、审批、工具、发起运行、运行详情、设置以及本地模型/测试台面板统一放大字号、加高输入框、拉开间距。

### 变更

- **Mock 与契约**：`contracts/mocks.json` 增加 `agent.usage.summary`（2026-11-07 至 2026-11-20 共 14 天、56,500 tokens、6 plans、3 runs、6 条已计价记录、两个模型）与 `policies.candidates.list`（空 items、lastSyncAt 为 2026-11-20T09:00:00+08:00、状态 ok），并重新生成 mock 与 OpenAPI。schema 保持 v21 / 33 表，53 命令 / 23 工具 / 72 schema / 21 错误码不变。
- **包体预算**：为共享可视化层与四个主页面重做，Web 预算主动上调为入口 128 KB、vendor 130 KB、单路由最大 24 KB、JS gzip 146 KB、CSS gzip 29 KB、总计 175 KB。生产构建实测入口 109.07 KB、vendor 101.83 KB、单路由最大 22.49 KB（SettingsView）、JS gzip 139.08 KB、CSS gzip 28.37 KB、总计 167.45 KB。

### 验证

- `./tools/verify.sh` exit 0：**233 Rust + 114 Web**（19 个测试文件，原 107 + 新增 7 个可视化测试），typecheck 通过、生产构建通过、预算 OK。
- mock 预览（1440×1000 与 390×844）检查了横向溢出与页面错误；资产、规划、政策库、自动化四张截图已存入 `docs/assets/screenshots/0.0.38/`。真实 API + Chromium 冒烟 **18/18** 路由通过，axe 0 违规、页面错误 0、API 错误 0、无横向溢出（`docs/operations/measurements/live-browser-0.0.38-2026-12-25.json`）。
- 视觉回归基线已刷新（9 张 `.webp`）。
- 归档：`packages/digilegacy-0.0.38-linux-x86_64.tar.gz`（sha256 `557125a2d6f42ea4a2f99863fc6f28f72f42dc08c028dcbc56748aa9abd63a87`）；同目录 `.sha256` 为准，归档内也有 `SHA256SUMS`。干净机演练 **12/12 PASS**；证据 `docs/operations/measurements/install-0.0.38-2026-12-25.json`。

### 边界

- 这次是界面表现与组件层的改版；业务逻辑、持久化、API 路由、安全姿态与释放链行为均未改变。
- `MeterBar` 已有测试覆盖，但暂时还没有页面使用。
- 概览类图表只汇总已登记记录，不构成法律或财务意见。
- 尚未进行真实家庭可用性测试。

## [0.0.37] - 2026-12-25

### 变更

- **总览一眼看清“走到哪一步了”**：页面顶部改成 SVG 进度环（安排成熟度 0–100%）、一句人话结论和四阶段旅程（个人档案、继承人、数字资产、触发链）；已完成打勾，待补全给入口，继承人缺邮箱时用琥珀警告。三张可视化卡片取代大段文字：资产构成横向条形图（按类型）、家人领取准备四段进度条加两列勾选清单、家人演练走通率进度条与最近时间。“接下来”继续只列真正卡住的事；最近活动把 `drill.record · …`、`handoff.access`、`deliver.export` 这类审计原文翻成自然句子，连续重复的更新合并成一行并标 `×N`。
- **交付页降密度**：四份交付物改为两列卡片，大图标、序号、23px 标题、一句白话说明和状态标签，生成按钮与行为不变；去掉页眉和说明里的 `DOM-07`、`DOM-08`、“API-first … deliver.export” 等内部术语。家人领取区改成“还差这几步”标题、四段进度条和四块编号事项（各自带“去规划/去设置”入口）；触发后显示绿色“领取页已开放”横幅、大号访问次数与二次确认撤销。演练区新增统计条（演练次数、独立走通、走通率）并整体放大字号。
- **家人领取页从“结果堆”变成“指引”**：顶部摘要卡列四项数字（有效资产、继承人联系人、交付物、触发交付时间），下面是 8 个锚点的目录、带编号的正文、资产构成横条和四份交付物的跳转卡；适配到 390px，打印时隐藏目录并让每份交付物另起一页。安全姿态不变：仍然零脚本、同样的 CSP 与响应头、不含任何密码/私钥/恢复码。四份交付物的公共渲染也做了本地化：中文页不再出现 `file`、`real_estate`、`subscription`、`executor`，而是“文件与资料”“不动产”“订阅服务”“执行人”，英文页使用对应英文。
- **契约与数据**：`app.overview` 增加 `profileReady` 与 `assetKinds`（`[{ kind, count }]`，按有效资产分类计数、数量降序）；schema 仍为 v21 / 33 表；mock 与生成产物同步刷新。

### 修复

- 总览阶段按钮原先用 `aria-label` 覆盖了可见文字，触发 axe `label-content-name-mismatch`，已移除，读屏直接读按钮里可见的阶段名与状态。
- 家人页 390px 下第三个统计项单独占半行不好看；现在第三、四项都跨整行。
- 交付物 HTML 不再把数据库枚举值原样露给家人。
- 打包不再把上一次归档的 `install-*.json` 演练证据带进新归档，避免归档里的证据引用另一个 SHA；干净机演练在归档生成后再记录。

### 验证

- `./tools/verify.sh` exit 0：**233 Rust + 107 Web**；契约 **53 命令 / 23 工具 / 72 schema / 21 错误码**；schema **v21 / 33 表**。
- Web 构建：入口 104.77/105 KB，单路由最大 22.48/24 KB（SettingsView；OverviewView 12.32）；JS gzip **133.35/134 KB**，CSS **24.85/25 KB**，总 **158.19/159 KB**。这次可视化改版把预算从 99/128/23.5/152 KB 主动上调，新增约 6 KB JS gzip（进度环、条形图、进度条、图标与文案）。
- 隔离库真实 API + Chromium：34/34 通过——总览 75% 与继承人琥珀警告、6 条资产条（7 项，账号合并）、领取准备 2/4；交付页四卡且无内部术语；390px 无横向溢出；触发进入阶段 4；最终通知含 `/family/<43 位>` 链接；领取页 200，含 4 项统计、6 类资产条、8 锚点目录、4 张交付物卡，零脚本、axe 无违规；访问计数；移动端头部与资产条。证据：`docs/operations/measurements/redesign-e2e-0.0.37-2026-12-25.json`；截图在 `docs/assets/screenshots/0.0.37/`。
- 真实 Chromium 全路由：18/18 通过，axe 0 违规，页面/API 0 错误，无横向溢出。证据：`docs/operations/measurements/live-browser-0.0.37-2026-12-25.json`。
- 视觉回归基线已刷新（9 张），并人工查看总览亮/暗/移动与交付页；在像素阈值内。
- 归档：`packages/digilegacy-0.0.37-linux-x86_64.tar.gz`；同目录 `.sha256` 为准，归档内也有 `SHA256SUMS`。干净机演练 12/12 PASS；证据 `docs/operations/measurements/install-0.0.37-2026-12-25.json`。

### 边界

- 这轮只改了总览、交付页与家人领取页，不是整站重做；资产、规划、政策、自动化、设置仍沿用原布局。
- 总览只是把已登记的数据画出来，不构成法律或财务判断；“继承人未填邮箱”也只代表记录里没有邮箱。
- 体积按设计增长。没有引入新字体或图表库，进度环、条形图和进度条都是原生 SVG/CSS。
- 0.0.37 过了自动化浏览器与无障碍检查，还没有做真实家庭的可用性测试。

## [0.0.36] - 2026-12-25

### 新增

- **家人领取页（DOM-08）**：触发链进入最终交付阶段后，最终通知里不再只让人“登录控制台”，而是带一条只读链接 `/family/<token>`，家人不用账号、不用口令就能打开。页面写明持有人、有效资产数、触发时间，列出四条“这里看不到什么”的提醒，给出继承人联系人（姓名、关系、角色、电话、邮箱、留给家人的说明），并由与后台同一套渲染逻辑输出四份交付物：报告、清单、法律模板、家庭工具包。任何密码、私钥、恢复码都不会出现；没填的字段显示破折号，不替用户编。
- **一次触发一条链接，随时可关**：令牌为 256 位随机数，库里只存 SHA-256 摘要；同一次触发重复求值不会重复签发。安全签到会在同一事务里撤销全部有效链接；持有人也可以在交付页二次确认后手动全部撤销。每次打开写 `handoff.access` 审计（只记链接编号与累计次数，不记原始令牌），撤销写 `deliver.handoff.revoke`。
- **默认按最坏情况设计的页面**：页面不含任何脚本，响应带 `Cache-Control: no-store`、`Referrer-Policy: no-referrer`、`X-Robots-Tag: noindex, nofollow`、`X-Frame-Options: DENY`、`X-Content-Type-Options: nosniff` 和 `default-src 'none'` 的 CSP。未进入最终阶段访问返回 409，保险库锁定时返回 423；不存在的、格式不对的、已撤销的令牌统一返回同一张 404“领取链接无效或已撤销”页面，不透露持有人姓名。打印样式保证纸上可读，手机上表格横向滚动，不再一个一个字折行。
- **控制台里的就绪清单**：交付页新增“家人领取页”区块，先说明是否已进入最终阶段；未触发时列四项前置条件并给出对应入口——DMS 已启用、至少一位继承人填了邮箱、通知渠道已配置、平台对外地址已配置。触发后列出最近链接的访问次数、最近访问时间和状态。
- **“接下来”指向真正的阻塞项**：概览页在建议季度签到之前，先提示“继承人没填邮箱”“DMS 未启用”。历史里标为“非完整演练”的记录可以直接点去 `/planning` 补全。
- **契约与 Schema**：`deliver.handoff.list`（读，HTTP `GET /api/v1/handoff`）与 `deliver.handoff.revoke`（写、审批边界、写审计，HTTP `POST /api/v1/handoff/revoke`），CLI 与 HTTP 可用，不通过 MCP 暴露。Schema v21 新增 `handoff_links`，表数变为 33；`app.overview` 增加 `triggerEnabled` 与 `heirsMissingEmail`。
- **部署支持**：`install.sh` 新增 `--public-url`，nginx 示例与 Vite 开发代理都会把 `/family/` 转给 API；安装说明与两份 README 写明：不配 `DIGILEGACY_PUBLIC_URL` 时，通知里只有相对路径，家人自己打不开。

### 修复

- 最终通知不再把家人引向他们登不进去的控制台。
- 触发器没开、继承人也收不到通知时，概览不再一个劲推荐“完成本季度安全签到”。
- 历史里的“非完整演练”现在会说明缺什么，并给出补全入口。

### 验证

- `./tools/verify.sh` exit 0：**233 Rust + 107 Web**；契约 **53 命令 / 23 工具 / 72 schema / 21 错误码**；schema **v21 / 33 表**。
- Web 构建：入口 98.04/99 KB，vendor 101.41/130 KB，单路由最大 22.48/24 KB（SettingsView；DeliverablesView 16.41）；JS gzip **127.99/128 KB**，CSS **23.30/23.5 KB**，总 **151.29/152 KB**。
- 隔离库真实 API + Chromium（从 v20 / 32 表的旧库原地升级）：29/29 通过——未触发时概览的下一步、就绪清单、触发进入阶段 4、通知正文出现完整 `/family/<token>` 地址、领取页 200 且安全头齐全无脚本、桌面与 390px 无横向溢出、访问计数、二次确认撤销、撤销后 404 且不含持有人姓名、未知与畸形令牌同样 404、审计不含原始令牌。证据：`docs/operations/measurements/handoff-e2e-0.0.36-2026-12-25.json`；截图在 `docs/assets/screenshots/0.0.36/`。
- 真实 Chromium 全路由：18/18 通过，axe 0 违规，页面/API 0 错误，无横向溢出。证据：`docs/operations/measurements/live-browser-0.0.36-2026-12-25.json`。
- 归档：`packages/digilegacy-0.0.36-linux-x86_64.tar.gz`；同目录 `.sha256` 为准，归档内也有 `SHA256SUMS`。干净机演练 12/12 PASS；证据 `docs/operations/measurements/install-0.0.36-2026-12-25.json`。

### 边界

- 领取页跑在自托管实例上。这台机器关机、断网或服务没起时，家人打不开，只能等它恢复；DigiLegacy 不会把交付物作为附件发出去，也没有别处托管。
- 这条链接是 bearer 链接：拿到转发地址的人就能看，直到签到或手动撤销把它关掉。目前没有家属账号体系。
- 152 条平台政策仍是 `unverified`，不是官方口径；领取页开头会把这条提醒原样写给家人。
- 页面无法证明记录是最新的、完整的或具备法律效力；也还没有在项目外的真实家庭里试过。

## [0.0.35] - 2026-12-25

### 新增

- **家人演练（DOM-07）**：交付页新增「家人演练」区，站在家人视角回答六个固定检查项——找到交付包、看懂步骤、材料齐全、找到继承人或执行人、知道求助路径、能独立走完；每项选“能 / 不能”，并可留下卡点与改进建议。
- **服务端推导结果与背景**：服务端按答案推导 `passed / partial / blocked`，并记录涉及平台数（在用的资产按平台去重）、卡点数、耗时、语言，以及演练当时规划是否完整（有档案姓名、至少一位继承人、至少一条在用资产、已启用 DMS 触发）。
- **演练历史与对比**：保存后立即出现在历史里；有两次及以上记录时，直接对比最近两次——“比上次少 / 多 N 个卡点”或持平，并标出在规划不完整时留下的演练。
- **概览演练条**：概览页显示演练总次数、独立走通次数与最近演练时间，点击直达 `#drill`；从未演练时在「接下来」提示完成第一次家人演练。
- **契约**：`drills.list`（读，HTTP `GET /api/v1/drills`）与 `drills.record`（写、需审批边界、写 `drill.record` 审计，HTTP `POST /api/v1/drills`）；CLI 可通过 `invoke` 调用，两者都不暴露为 MCP 工具。
- **Schema v20**：把 v1 就存在、从未被任何命令写入过的空壳表 `drill_runs`（scenario / score / findings_json）替换为真正的演练记录表。升级只丢弃这张草稿表，其余表数据保留；表数仍为 32。

### 验证

- `./tools/verify.sh` exit 0：**219 Rust + 102 Web**；契约 **51 命令 / 23 工具 / 70 schema / 21 错误码**；schema **v20 / 32 表**。
- Web 构建：入口 92.26/95 KB，vendor 101.41/130 KB，单路由最大 22.48/24 KB；JS gzip **124.82/128 KB**，CSS **22.95/23 KB**，总 **147.77/151 KB**。体积预算因本次新增演练区而上调，并在 `tools/bench/budgets.json` 里写明了原因。
- 隔离库真实 API + Chromium：六题未答满不能保存、部分走通（2 个卡点、2 个平台）、独立走通、“比上次少 2 个卡点”、概览演练条、390px 无横向溢出、缺少写令牌返回 401、缺题返回 400 `INVALID_ARGS`、`drill.record` 审计行。证据：`docs/operations/measurements/drill-e2e-0.0.35-2026-12-25.json`；截图在 `docs/assets/screenshots/0.0.35/`。
- 真实 Chromium 全路由：18/18 通过，axe 0 违规，页面/API 0 错误，无横向溢出。证据：`docs/operations/measurements/live-browser-0.0.35-2026-12-25.json`。
- 归档：`packages/digilegacy-0.0.35-linux-x86_64.tar.gz`；同目录 `.sha256` 为准，归档内也有 `SHA256SUMS`。干净机演练 12/12 PASS；证据 `docs/operations/measurements/install-0.0.35-2026-12-25.json`。

### 边界

- 演练只记录家人视角的观察与卡点，不改动资产、继承人、释放链，也不读取任何凭证。
- 历史接口最多返回最近 50 次（`total` 仍为全量计数）；单次演练没有编辑或删除入口，保持记录不可篡改。
- `drills.record` 继续停在常规写令牌与审批边界之后，不通过 MCP 暴露给只读 Agent。

## [0.0.34] - 2026-11-22

### 新增

- **资产深度字段**：单条表单保留原有五个主字段，并通过“补充信息”展开账号/编号、权属份额、受益人、受益人联系方式、凭证位置、到期日、数量、单位八个选填字段；详情页如实展示，不补造空值。
- **估值口径**：新增市值、评估价、保额、待评估四种状态。切到“待评估”会清空金额，并在状态未改回前拒绝矛盾的非空金额。
- **类型筛选**：资产清单可按十五类筛选；翻页时保留类型与每页条数，不再退回全部。
- **保存并继续**：保存成功后保留资产类型与估值口径，清空名称、金额、平台等文本，表单不关闭，可直接录下一条。
- **草稿保护**：录入中的文本通过 `sessionStorage` 跨路由保留；回到资产页自动恢复并显示提示。带内容关闭会二次确认，“放弃草稿”才会真正清除。只有类型、没有文本的空表单不再误判为草稿。
- **归档后物理删除**：已归档资产可二次确认后永久删除；使用中的资产返回 `CONFLICT`，缺少 `confirm: true` 返回 `400`，成功删除写入 `asset.delete` 审计。

### 修复

- 资产局部更新不再把省略的 `platform` 重置为“未分类”、把省略的金额清零、把省略的备注清空；省略即保留，显式空串才清空。
- `valueStatus=unknown` 时强制清空金额，之后携带非空金额会被拒绝，避免“待评估但仍有数字”的自相矛盾。
- 详情页空估值标题区分“待评估”和“未填估值”，不再误写成“市值”。
- 删除确认的“取消”曾显示原始键名 `common.cancel`，中英文均已补齐。
- 删除确认条改为独占一行，不再挤在生命周期按钮旁。
- 到期日增加真实日期校验，`2026-02-30` 这类正则能过但不存在的日期会被拒绝。
- 估值补充负数、`NaN`、`inf` 拒绝；平台 80 字、备注 2000 字、列表状态白名单校验。
- CLI 的 `assets create/update` 补齐全部深字段参数；更新参数省略即保留，显式空串才清空。
- DELETE 路由补真实 router 测试：使用中删除失败、无 confirm 400、确认后 200、删除后 GET 404。
- `clean_drill.py` 的 schema 断言改为 19，避免 0.0.34 干净机演练误判失败。
- “更多字段”的 `+ / −` 改由 CSS 伪元素切换，压回 JS 预算，不为符号多留一个内联节点。

### 验证

- `./tools/verify.sh` exit 0：**211 Rust + 99 Web**；契约 **49 命令 / 23 工具 / 67 schema / 21 错误码**；schema **v19 / 32 表**。
- Web 构建：入口 87.36/88 KB，vendor 101.41/130 KB，单路由最大 22.48/24 KB；JS gzip **120.97/121 KB**，CSS **22.12/23 KB**，总 **143.09/144 KB**。
- 隔离库真实 Chromium：六条资产、类型筛选、深字段表单、保存并继续、草稿恢复、确认物理删除（列表 6→5、GET 404、审计有记录）。截图在 `screenshots-0.0.34-ui/`，完整记录见 `docs/zh-CN/operations/UX-ASSET-DEPTH-0.0.34-2026-11-22.md`。
- 归档：`packages/digilegacy-0.0.34-linux-x86_64.tar.gz`；干净机演练 12/12 PASS。同目录 `.sha256` 为准，归档内也有 `SHA256SUMS`。

### 调整

- Schema v19 给 `digital_assets` 增加 `ownership_share`、`credential_location`、`expires_at`、`quantity`、`unit`、`value_status` 六列，`value_status` 默认 `market`；表数仍为 32。
- `assets.delete` 已接入 HTTP、CLI 与平台命令，但不加入 MCP 工具；写操作继续停在平台审批边界。

### 边界

- 账号/编号与凭证位置只描述“是什么、放在哪”，不存口令、私钥或恢复码。
- 永久删除只对已归档资产开放；不提供批量删除、撤销窗口或“清空全部”捷径。


## [0.0.33] - 2026-11-22

### 修复

- **人民币写法**：`¥3,200`、`1,200,000`、`1.2万`、`50万`、`120万`、`3200元` 在提交前归一化为整数；`待评估`、`保额50万` 不再等后端返回“资产估值必须是数字”，表单内直接说明该怎么填。服务端仍存 `f64`，字段改为“估值（元）”并给出格式示例。
- **金额展示**：资产列表与详情标题显示 `¥3,200`、`¥1,200,000`，不再显示裸数字；空估值显示 `—`。
- **备注搜索**：界面写着“名称、平台或备注”，原 SQL 漏了备注。实测 `q=学费` 修复前 0 条、修复后 1 条；Rust 增加回归用例。
- **机构/平台文案**：`平台` 改为 `机构/平台`，示例改成银行或不动产登记中心，房产、保险、版权、身份类资产不再被硬套社交账号语境。
- **空估值重复类型**：列表副标题不再在空估值时重复一次类型；移动端隐藏类型列时仍保留一次类型。

### 验证

- 五位模拟用户（大三学生、自由插画师、中年家庭、个体商户、退休老人），16 条在用资产，覆盖 15 类；15 类另经真实单条表单逐类提交并由 API 复核。
- 空名称、仅名称保存、空平台、空估值、归档/恢复、390px 表单与列表、36 条批量建议均已在 Chromium 中走通。完整报告见 `docs/zh-CN/operations/UX-ASSET-ENTRY-2026-11-22.md`。

### 调整

- 验收：`./tools/verify.sh` exit 0；**204 Rust + 87 Web**；契约 **48 命令 / 23 工具 / 65 schema / 21 错误码**；schema v18 / 32 表；入口 83.07/84 KB，JS gzip 117.29/118 KB，CSS gzip 21.67/22 KB，总 gzip 138.96/139 KB。
- 不改 schema，不改契约形状。`value` 仍是数字；评估价、保额说明继续放备注，等“估值状态”字段设计后再进结构。

## [0.0.32] - 2026-11-22

### 新增

- **资产分类入口**：资产表单的 `kind` 从单个平铺下拉改为 11 个分组；新增金融资产、不动产、车辆/船舶、知识产权、企业经营、虚拟物品、会员/积分、身份/权益八类一等类型。
- **分类完整性测试**：Web 的 `model.test.ts` 会在某个 kind 漏分组或重复分组时失败；Rust 测试会为每个声明的 kind 创建一条资产。

### 调整

- 资产契约 enum 从 7 类扩到 15 类。原有 7 类的标识、含义和数据全部保留，只做加法，不需要迁移，schema 仍为 v18。
- Web 体积为 JS gzip 116.74 KB、总 gzip 138.39 KB；预算从 116/138 调整为 117/139 KB。

### 边界

- **负债和访问材料不是资产类型**：房贷不能计入资产总额，恢复码也不能变成可出售资产；两者保留为独立台账，本版不放假入口。
- 平台政策库仍是规则目录，不是用户资产清单。口径见 `docs/zh-CN/operations/ASSET-TAXONOMY.md`。

## [0.0.31] - 2026-11-22

### 新增

- **内置资源包**：Agent Harness 总览直接显示 23 个工具、6 条 MCP 目录、8 条内置 Skill；下方新增 MCP 目录，列出随包 `digilegacy-mcp` 与 Filesystem、MarkItDown、Memory、Sequential Thinking、Fetch 五个已核对条目，含来源、传输、真实命令与官方文档链接。
- **8 条数字遗产主题内置 Skill**：数字资产盘点、执行人交付手册、平台遗产政策核对、凭据与恢复材料交接、纪念与删除意愿、年度复核与演练、家属通知草稿、法律与管辖边界。前三条默认启用，全部可编辑/停用/删除。
- 本地模型卡片增加“内置目录”标识并写明：只预置元数据与下载地址，权重按需下载、不随包分发、不默认启用；补充 MiniCPM5-2B 基准背景与 Q4 重复循环提醒。

### 调整

- Schema v18 增加 `agent_skills.builtin`（仍为 32 张表）。v18 通过 migration ledger 只 seed 一次，删除后的内置 Skill 不会在重启时复活。
- Harness schema 增加 `skills.builtin` 与 `builtinMcp`。契约保持 **48 命令 / 23 工具 / 65 schema / 21 错误码**。

### 边界

- 随包 MCP 真实暴露 20 个只读/草稿工具；3 个写工具不通过 MCP 暴露，仍走平台审批。
- 平台 MCP 客户端只支持 HTTP JSON-RPC；内置/官方 stdio 条目在 UI 明确标注，需要外部 stdio 客户端或本地 HTTP 网关，不做假的一键连接。
- 内置 Skill 是提示词，不是法律意见，也不执行脚本。

## [0.0.30] - 2026-11-21

### 新增

- 设置新增第三个 Tab **Agent Harness**。读取 `agent.harness.status`，展示规划器来源/模型/端点主机/超时、运行与审批计数、token/成本、工具目录构成（总数、MCP 暴露、写工具、草稿工具）、MCP 服务器与 Skill 计数。所有数字来自存储或生成的工具注册表，没有占位开关。
- **MCP 客户端配置**：`mcp` 成为正式连接类型，地址与 Bearer 凭据加密保存且不回显；测试会执行 JSON-RPC `initialize` + `tools/list`，并返回发现的工具数。
- **Skill 注册表**：新增 `agent_skills` 表与 `skills.list` / `skills.upsert` / `skills.delete` 命令。启用的 Skill 指令会追加到规划器系统提示词（上限 12,000 字符）；平台不执行 Skill 内的脚本。

### 调整

- Schema v17 新增 `agent_skills`（32 张表）。契约扩至 48 命令 / 23 工具 / 65 schema / 21 错误码。
- 规划器新增带 Skill 上下界的调用；旧的 `plan_with_config` 保留为包装函数。

### 测试

- 新增 Skill 注册表/harness 状态一致性测试；规划器回归断言启用 Skill 的文本进入请求 system prompt。
- Agent Harness 路由加入 WCAG AA axe 门禁。

## [0.0.29] - 2026-11-21

### 新增

- 设置 → 连接的 LLM 类型新增“模型”输入框。模型名与加密的连接地址、凭据一起保存，连接列表会直接显示模型名和来源标签。
- 规划器优先读取已启用且地址、凭据、模型完整的已保存 LLM 连接；没有可用连接时才回退环境变量和 `data/models/active.json`。这样在界面里保存 Agnes 连接并测试通过后，规划器会真正使用它。

### 测试

- 新增连接回归：保存 Agnes 连接后，断言模型名出现在列表输出中，且凭据不会泄露。
- 新增规划器端到端回归：用本地 mock 的 OpenAI 兼容端点启动规划，断言请求体里发送的是已保存的模型名。

## [0.0.28] - 2026-11-21

### 调整

- 批量添加资产改为资产板块的第三个 Tab（资产清单 / 批量添加 / 平台政策），不再是从资产页跳出去、另带“返回资产”按钮的独立页面；`/assets`、`/assets/:id`、`/assets/discover`、`/policies` 各自只高亮对应 Tab。
- 交付页删除重复的“本次导出”列表。每张卡片已经包含生成文件、状态和下载动作；本地快照说明移到 API-first 边界说明旁。
- `tools/generate.mjs` 从 `Cargo.toml` 读取工作区版本生成 OpenAPI，发版改版本号时不会再漏掉契约版本。

## [0.0.27] - 2026-11-21

### 修复

- `GET /api/v1/exports/{job_id}` 在保险库锁定时不再返回文件，改为 `423 VAULT_LOCKED`。此前该路由绕过统一 dispatch 直接读文件，锁定实例仍会把已生成的报告暴露给任何知道 job id 的人。
- 法律文本、家人工具包在资产未匹配政策时不再输出空白：法律文本会列出未匹配资产并说明为何没有生成模板；家人工具包会为每个资产保留一张卡片，明确标注“尚未收录政策”，不再静默跳过。

### 文档

- 收紧中英文 README，只保留产品核心价值与可用的文档入口，移除宣传性表述；中文文档索引改为指向已有的运维和 ADR 页面。
- 新增 Cargo、npm 与 GitHub Actions 的 Dependabot 配置；CI 增加任务超时和重复运行取消。

### 测试

- 新增 HTTP 路由回归：配置保险库、锁定后请求导出路径，断言返回 `423`。
- 新增交付物回归：使用未匹配政策的资产，断言法律文本与家人工具包的兜底段落均渲染。
- 在 Chromium 中重跑第二轮全功能测试：连接新增/测试/编辑/删除、SMTP 探活、新建运行表单、审批通过/拒绝及拒绝必填理由、运行取消/重试、政策同步、四类交付物下载；并用真实已配置保险库数据库验证导出锁边界。

## [0.0.26] - 2026-11-21

### 修复

- 继承人邮箱、电话现在全链路保留：契约、Rust 输入输出、SQLite 新增/更新、HTTP API、生成的 mock 和规划页表单都已接通。修复前 API 能接收字段但 Serde 会静默丢弃，最终通知把继承人姓名当收件人，所有继承人的 SMTP 投递都失败。
- `GET /api/v1/notifications?limit=10` 改用类型化列表输入解析数字查询参数，不再返回 `INVALID_ARGS`。规划页调用的正是这个端点。
- 继承人邮箱校验会拒绝 `foo@`、`@bar.com`、`foo@bar` 这类畸形值；已保存邮箱仍可清空。
- 设置页“安全与数据”在 1280 px 下不再横向溢出；审计表滚动区域可用键盘聚焦和滚动。

### 测试

- 新增领域层和 HTTP 回归测试，覆盖继承人联系方式、非法邮箱和通知数字 limit。
- 用 SQLite 时间旅行重跑真实四阶段触发链，分别通过 SMTP 和 HTTPS 投递最终通知，并在 Chromium 中实测规划页表单与发送/重试按钮。

## [0.0.25] - 2026-11-21

### 修复

- `POST /api/v1/diagnostics/export` 现在与契约一致：服务端注册了路由，应用层 `dispatch` 也处理 `diagnostics.export`。修复前该 HTTP 端点返回“不支持”，文档里的 `invoke diagnostics.export` CLI 命令同样失败；只有专用命令 `diagnostics export` 可用。

### 测试

- 新增路由回归测试，真实调用 HTTP 端点并校验 `audit.valid` 与 schema 版本。
- 应用层单测改为走 `dispatch` 路径，不再直接调用方法。

[English](../../CHANGELOG.md) | 简体中文

## [0.0.24] - 2026-11-21

### 修复

- 启动时遇到损坏的 `data/models/active.json` 会直接删除，不再静默保留。运行时本来已显示未启用，但坏文件残留会给运维造成误导。
- 已完成校验的模型下载进度固定返回 `1.0`，不再停留在略低于 100% 的最后一次轮询值。

### 测试

- 新增“损坏 `active.json` 会被清理”的单测。
- 真实浏览器巡检加入设置根路径的桌面与 390px 移动端，覆盖本地模型面板本身，路由、横向溢出和 axe 检查共 16 条。

## [0.0.23] - 2026-11-21

### 调整

- 本地模型统一按“能力测试候选”呈现。删除“推荐”徽标、“默认”措辞和“默认 MiniCPM5-1B”文案；下载、启用、切换都交给用户选择。发布包不携带模型，也不会自动启用任何模型。
- 测试环境改为预装并启用 **MiniCPM5-2B**，对应要求的 2B 模型；本机 MiniCPM5-1B 文件已删除，目录里仍保留 1B 供想要轻量候选的用户自行下载。

### 测试

- 设置页和目录元数据中不再存在默认/推荐模型。
- 测试环境 API 显示 1B 为 `missing`、2B 为 `ready` 并处于启用状态；发布包不含模型文件。
- Rust workspace：**189 passed / 0 failed**；Web：**79 passed / 0 failed**。

## [0.0.22] - 2026-11-21

### 移除

- 从本地模型目录和设置页移除 **Spark-X2.5-1.7B**。它能加载并返回合法计划，但唯一差异化能力是原生 1M 上下文；当前 8K/16K 运行时和 2 核目标环境用不上，速度慢于 MiniCPM5-1B，质量定位又不如 MiniCPM5-2B 明确。
- 删除本机 `data/models/spark-x2.5-1.7b`，释放约 1.1 GB。该模型从未进入源码提交或发布包。

### 测试

- 新增目录断言：只保留 `minicpm5-1b` 与 `minicpm5-2b`，Spark 的下载和启用入口都不存在。
- Rust workspace：**189 passed / 0 failed**；Web：**79 passed / 0 failed**。

## [0.0.21] - 2026-11-21

### 修复

- 同一模型的并发启用由互斥锁串行化；两个并发请求都返回 200，指向同一 PID，只留下一个 sidecar。
- 本地规划器超时不再被悄悄压到 120 秒；本地模型默认 180 秒，可用 `DIGILEGACY_LLM_TIMEOUT_SECS` 调到 300 秒。
- 服务启动时若 `active.json` 的 PID 与端口都已失效，会删除这条过期记录，规划器不会再指向已停止的 sidecar；仍在监听的 sidecar 会保留。
- 英文设置页补齐“推荐”徽标、上下文标签、参数字符串和三款模型描述，不再在中英文之间混排。
- 平台 API 或本地模型路由不可达时，面板显示“暂不可用”的可读提示，不再直接暴露 `Unexpected end of JSON input`。

### 新增

- `DIGILEGACY_LOCAL_MODEL_CTX` 可配置 sidecar 上下文，范围 2,048–131,072，默认 8,192。9,028-token prompt 在 8K 下失败，调到 16K 后成功。

### 测试

- Rust workspace：**187 passed / 0 failed**；Web：**79 passed / 0 failed**；`./tools/verify.sh` OK。
- 已实测并发启用、损坏 `active.json`、幽灵 PID 清理、端口耗尽、只读模型目录、文件写配额、路径穿越和完整中英文界面，记录见 `docs/operations/measurements/local-models-functional-2026-11-20.md`。

## [0.0.20] - 2026-11-20

### 新增

- “设置 → 连接”加入本地模型目录。默认 **MiniCPM5-1B**：1.08B 参数、131,072 上下文、Apache-2.0、标准 Llama 架构，Q4_K_M 文件 688 MB。
- 每个模型都有真实下载按钮、进度轮询、`.part` 临时文件、流式 SHA256 校验和校验标记。服务端用 `curl` 从 ModelScope 下载，因为部分 TLS 指纹会被 CDN 拒绝。
- “启用”会启动 `tools/local_model_server.py` 这个最小 OpenAI 兼容 sidecar，并写入 `data/models/active.json`。未设置 LLM 环境变量时，规划器读取该文件，因此 Web、CLI、HTTP 都会自动使用已启用模型，不需要 Ollama，也不需要手工改环境变量。
- MiniCPM5-2B 作为质量档列出，并明确标注“实际 >2B”。Spark-X2.5-1.7B 作为严格 <2B 的长上下文实验项列出；本机 `llama-cpp-python 0.3.37` 已能加载并返回合法计划，但长上下文未压测，仍保留“实验运行时”标注。

### 修复

- 本地模型规划请求加入 JSON 语法约束，避免 1B 模型少写计划末尾的右括号。
- 服务重启后能通过 `active.json` 识别仍在运行的 sidecar；重复启用同一模型是幂等的，切换到另一个模型会按 PID 终止旧 sidecar。
- 启用失败不再一律返回 502：未知模型返回 `NOT_FOUND`，未完成文件返回 `CONFLICT`，SHA256 不匹配返回 `CORRUPT_DATA`。
- 校验增加文件大小检查，并在加载前重新计算 SHA256；伪造标记不能再让损坏文件显示为可用。
- sidecar 启动即退出时在下一次轮询就报错，不再空等 45 秒。
- Web 面板在下载结束后清除“下载中”提示；保存写令牌后按钮即时解锁。

### 测试

- 功能矩阵共 33 项，覆盖目录、鉴权、下载成功/重复/失败、SHA256 损坏、启用、切换、停止、重启恢复、PID 安全与规划器接入，全部通过；详见 `docs/operations/measurements/local-models-functional-2026-11-20.md`。
- 规划实测：MiniCPM5-1B 55 秒，MiniCPM5-2B 116 秒，Spark-X2.5-1.7B 83 秒；三者均返回合法 `assets.list` 计划。
- Rust workspace：**185 passed / 0 failed**；Web：**79 passed / 0 failed**。
- 真实 Chromium live smoke：14/14 路由通过，axe 0，页面异常 0，包含新的本地模型设置区。

## [0.0.19] - 2026-11-20

### 新增

- 恢复码解锁接入四条链路：`security.recover` 契约、`POST /api/v1/security/recover`、CLI `security recover` 与 Web 锁屏“使用恢复码”。恢复码从初始化输出中离线保存，解锁成功后只装载当前进程会话，不落盘。
- Web 锁屏保留主密码表单，增加恢复码模式切换；错误恢复码、空输入和限速分别显示本地化提示，成功后仍把焦点移到主区域。

### 安全

- `security.unlock` 与 `security.recover` 共享进程内失败限速：60 秒窗口内累计 5 次失败后锁定 30 秒，返回 `429 RATE_LIMITED`；锁定期间即使输入正确主密码也不放行。成功解锁会清零计数。
- 全局锁门禁的放行名单加入 `security.recover`，锁定时恢复码入口不会被 `VAULT_LOCKED` 误拦；其余命令仍返回 `423`。
- CLI 的 `security recover` 从标准输入读取恢复码，和 `security unlock` 一样只在当前进程生效；脚本仍可用 `DIGILEGACY_VAULT_PASSWORD` 解锁普通命令。

### 测试

- `tools/verify.sh` exit 0：**184 Rust + 79 Web**；契约 **44 命令 / 23 工具 / 60 schema / 21 错误码**；schema v16 / 31 表。入口 80.75/82 KB，JS gzip 104.95/105.2 KB，CSS gzip 20.22/21.1 KB，总 gzip 125.17/125.5 KB。
- 隔离保险库真实 API：锁定概览 `423` → 错误口令 `400` → 正确解锁 `200` → 概览 `200` → 再锁定后恢复码 `200` → 资产 `200`（1 条）→ 再锁定；连续 5 次错误口令为 `400/400/400/400/429`，限速期间正确口令仍为 `429`。证据 `security-recovery-0.0.19-2026-11-20.json`。
- CLI：锁定状态可读；无口令 `assets list` 返回 `VAULT_LOCKED`；带 `DIGILEGACY_VAULT_PASSWORD` 读到 1 条；`security recover` 成功，但进程退出后下一条命令仍被锁。真实 Chromium 覆盖密码、恢复码、再次锁定与 390px，axe 0、页面异常 0；14/14 真实路由和 9/9 视觉基线通过。

## [0.0.18] - 2026-11-20

### 新增

- 资产生命周期显式化：资产支持 `active` / `archived`，详情页可原地归档与恢复，CLI 增加 `assets update --status`。归档只从默认列表隐藏，不删除数据。
- 规划页可编辑：`plan.profile.set` 更新持有人姓名，`plan.heirs.set` 整表替换继承人，支持新增、编辑、排序、指定执行人与删除；两者返回最新的 `plan.get` 快照，并同时暴露到 CLI、HTTP 与 Web。
- 空态补齐下一步：资产真空态直接打开编辑器，筛选空结果清除筛选，自动化无运行记录时新建运行。
- 审批拒绝在 Web 表单与领域命令两侧都强制填写理由；控制台补上保存成功提示。

### 修复
- 离线 mock 模式下资产创建/更新会回显请求的名称与状态，无需真实 API 也能看到归档/恢复结果。
- 写令牌缺失提示统一指向 **设置 → 安全与数据**，与实际填写 `DIGILEGACY_API_TOKEN` 的位置一致。
- 服务端补挂契约声明的资产写路由：`POST /api/v1/assets` 与 `PATCH /api/v1/assets/{id}`。

### 安全

- 控制台锁定改为真实保险库会话，不再是本地布尔遮罩。`security.init` 由本地 CLI 引导 `security_config`，`security.unlock` 校验主密码并装载进程 DEK，`security.lock` 清除它；Web 锁屏只有在本地 API 接受口令后才放行。
- 已配置保险库且锁定时，应用层除 `security.status`、`security.unlock`、`security.lock` 外拒绝所有命令，读取返回 `423 VAULT_LOCKED`；Web 主壳不挂载，锁屏背后不会残留旧数据。
- 引导时把已有连接密钥与政策候选密文从旧文件/配置密钥迁移到保险库派生的域密钥。`security_config` 存在后，字段加密只从已解锁会话 DEK 派生，不再使用数据库密钥文件。
- Web 启动读取 `security.status`，锁定态隐藏控制台；解锁后把焦点移到主区域且不滚过顶栏；未聚焦的跳转链接完全隐藏。

### 测试

- `tools/verify.sh` exit 0：**182 Rust + 77 Web**；契约 **43 命令 / 23 工具 / 59 schema / 21 错误码**；schema v16 / 31 表。入口 79.72/82 KB，JS gzip 104.46/104.6 KB，CSS gzip 20.15/21.1 KB，总 gzip 124.61/124.8 KB。
- 隔离保险库库真实 API 演练：锁定状态、`423 VAULT_LOCKED`、错误口令 `400 INVALID_ARGS`、正确解锁 `200`、概览 `200`、再次锁定后资产 `423`。真实 Chromium 覆盖错误口令、成功解锁、再次锁定、390px 布局，axe 0 违规且无页面异常；14/14 真实路由与 9/9 视觉基线通过。

## [0.0.17] - 2026-11-20

### Security

- 可选 `DIGILEGACY_OUTBOUND_ALLOWLIST` 现在在连接 URL 校验时即生效，不再只等到探测时拒绝；不在表内的主机在 DNS 解析前就被拒绝。
- 出站 HTTP(S)、政策 feed 与 SMTP/IMAP 探针改为“解析一次、校验全部返回地址、连接钉住已验地址”。主机名不能第一次解析为公网通过检查、第二次解析为私网再连接。
- 即使打开 `DIGILEGACY_ALLOW_PRIVATE_NETWORK`，云元数据地址仍拒绝；运营商级 NAT、基准测试、保留与文档网段也一并拒绝。
- 新增可选 `DIGILEGACY_OUTBOUND_ALLOWLIST`：逗号分隔的主机 allowlist（`example.com`、`*.example.com`）；设置后不在表内的主机在 DNS 解析前即拒绝。
- 新增带版本号的 Linux 发布归档与 `install.sh`、`start.sh`、`stop.sh`、`uninstall.sh`。安装脚本升级时保留环境文件、不打印写令牌，保留数据时一并保留数据库密钥；干净机演练覆盖安装、诊断导出、检查点验证、卸载与重装读库。
- 出站客户端绕过环境 HTTP 代理。代理会绕开地址钉住、重新解析目标，因此这些连接探针明确不走代理。

### Operations

- 发布包新增同源 nginx server 块 `share/nginx/digilegacy.conf.example`：SPA 回退、`/api` 代理、哈希资源 immutable 缓存、`index.html` no-store 与安全头；已在 nginx 1.18.0 实测。
- 安装脚本在 `umask 077` 下显式把静态 Web、文档、nginx 样例与运维工具设为可读；否则非 root nginx worker 读不到 SPA。干净机演练新增精确权限断言。
- 新增政策来源预审 `tools/policies/source_audit.py` 与 152 行人工清单：报告 URL 是否存在、HTTPS、首页/深链、重复组与可达性，不改政策数据或 provenance。2026-11-20 首轮结果：150 条首页、2 条深链、17 组重复，152/152 仍需人工复核。

### Testing

- 新增真实浏览器路由冒烟：真实 API + Vue dev server + Chromium 146 覆盖 15 个路由/主题/视口组合，并在真实浏览器运行 axe WCAG A/AA/2.2 AA（含对比度），无页面异常、API 5xx 或横向溢出。首轮抓到并修复顶栏 2 个 `label-content-name-mismatch`，最终 axe 违规为 0；9 张视觉基线也复跑通过。

## [0.0.16] - 2026-11-20

### Added

- **设置 → 连接**新增可交接的账号接入引导：SMTP、Webhook、飞书、企业微信按钮会预填已有的加密连接表单，另有“复制填写说明”可直接发给账号本人。
- 新增 `docs/operations/CONNECTION-SETUP.md` 及中文镜像：列出各服务商需要的字段，明确平台写令牌与账号凭据分开交接，并给出测试后交回的检查清单。

### Accessibility

- 连接设置路由纳入全路由 axe 门禁，路由覆盖从 15 条增加到 16 条。

### Changed

- 账号引导使体积预算调整为：入口 82 KB、JS 总 gzip 103.1 KB、CSS gzip 21.1 KB、总 gzip 124.2 KB；单路由 24 KB 与 vendor 130 KB 不变，设置页路由 20.79 KB。

## [0.0.15] - 2026-11-20

### Added

- 新增只读 `GET /api/v1/metrics` JSON 快照：请求总数、状态码分类、并发中请求、延迟 p50/p95/p99/max 与延迟桶。不记录路径、姓名、标签或凭据；未知路由也计入。
- `digilegacy-cli diagnostics export --allow-write --json` 现在输出脱敏结构快照，包含 `audit.valid` 与各表行数。该契约命令此前只在清单里，没有接上实现。
- 新增可重复的 SLO 参考数据集（`seed_reference`）与严格容量脚本（`tools/bench/capacity.py`），在临时库上测真实 HTTP 读写。
- `docs/operations/measurements/` 记录容量与恢复演练证据：读 p95 9.54 ms / p99 11.09 ms，写 p95 3.70 ms，恢复到健康 158 ms，10,120 条审计有效。

### Changed

- SLO 与运行手册改用 `/api/v1/metrics`、`diagnostics export` 与 `security status` 测量，不再引用不存在的 metrics 端点。

## [0.0.14] - 2026-11-20

### Added

- 本地 CLI 新增 `security checkpoint`、`security checkpoints`、`security verify`：先做 WAL checkpoint，生成认证清单并写入 `backup.create` 审计；`security status` 现在能报告真实最近备份时间。
- 新增运维文档：暂定 SLO、月度可用性预算，以及启动、日常检查、备份、离线恢复、升级与常见故障的运行手册。
- 运行手册明确不提供在线 `security restore` 命令：覆盖在线数据库必须人工、离线执行。

## [0.0.13] - 2026-11-20

### Added

- 新增 5 个确定性模糊测试目标，随 `cargo test` 每次执行：外部 URL 校验、恢复码归一与封印解析、纸质份额解码、KDF 参数解析、HTML 转义。
- 固定种子共 45,000 组输入，失败可复现；安全 crate 原本已依赖 `rand`，render crate 仅新增 dev-dependency，生产依赖图不增加。

## [0.0.12] - 2026-11-20

### Added

- 新增轻量视觉回归基线：9 张固定视口 WebP，覆盖桌面亮色、桌面暗色与 390px 移动端概览；整套约 **292 KB**，不进入 `tools/verify.sh`，作为发布前人工门禁。
- `tools/visual/regress.py` 在加载前冻结时钟与语言，失败时只写单张 diff；允许 0.4% 像素差异，避免有损 WebP 重编码产生噪声。

### Fixed

- 窄屏页面标题不再被挤成每行两三个字：700px 以下页头改为纵向堆叠，操作按钮落到文案下方，展示标题降到 `clamp(28px, 8vw, 36px)`。

- 修移动端页头后预算小幅上升：入口 79.24 / 80 KB、vendor 99.50 / 130 KB、JS 总 gzip 101.13 / 101.15 KB、CSS 20.92 / 21 KB、总 gzip 122.04 / 122.1 KB；JS 总与总 gzip 各放宽 0.05 / 0.1 KB，入口、vendor、CSS 未放宽。

## [0.0.11] - 2026-11-20

### Accessibility

- 新增全路由 `axe-core` 门禁：15 条 Web 路由在数据落定后按 WCAG 2.0/2.1/2.2 A/AA 标签扫描，覆盖概览、资产、政策、发现、资产详情、规划、交付、自动化、新建运行、运行详情、工具、审批、两个设置分区和 404。
- 工具目录的权限筛选下拉框与搜索框补齐可访问名称；扫描只发现这一处 `select-name` 违规，修复后 15/15 通过。
- Web 测试增至 **66**；契约不变 **39 命令 / 23 工具 / 56 schema / 21 错误码**。
- 预算：入口 79.24 / 80 KB、vendor 99.50 / 130 KB、JS 总 gzip 101.09 / 101.1 KB、CSS 20.85 / 21 KB、总 gzip 121.94 / 122 KB。
- 边界：jsdom 中的 axe 不计算真实颜色对比度，对比度仍由令牌测试兜底；真实浏览器亮暗检查、读屏人工验收和视觉回归基线仍未完成。

## [0.0.10] - 2026-11-20

### Changed

- 版本号统一为 `0.0.x` 三段式；此前 `0.9.0-m5x` 标签保留为历史记录，不再用于新构建。

### Accessibility

- 壳层新增本地化“跳到主要内容”链接和“主导航”标签；移动导航改为模态抽屉：打开时焦点进入关闭按钮，背景 `inert`，`Escape` 关闭，关闭后焦点回到菜单按钮；关闭状态下用 `visibility: hidden` 移出 Tab 顺序。
- 亮色主题的 `muted`、`clay`、`amber` 与暗色主题的 `clay` 调整到 WCAG AA 对比度；新增设计令牌测试，亮暗各 15 组前景/背景组合均要求 **≥ 4.5:1**。
- 新增 `axe-core` 开发期门禁：壳层、Agent 抽屉、命令面板、锁定层按 WCAG 2.0/2.1/2.2 A/AA 标签检查；移动导航另有键盘回归测试。
- Web 测试增至 **51**；契约不变 **39 命令 / 23 工具 / 56 schema / 21 错误码**。
- 预算：入口 79.16 / 80 KB、vendor 99.50 / 130 KB、JS 总 gzip 101.07 / 101.1 KB、CSS 20.85 / 21 KB、总 gzip 121.93 / 122 KB；JS 总预算从 101 调到 101.1 KB，其他未放宽。
- 边界：axe 只覆盖壳层和三个弹层，未覆盖全部业务路由；完整全路由 axe、视觉回归基线和读屏人工验收仍在 M6 待办。

## [0.0.9] - 2026-11-20

### Accessibility

- 新增共享 `useDialogFocus`：Agent 抽屉、命令面板和锁定层打开时把焦点移入弹层，`Tab` / `Shift+Tab` 在弹层内循环，关闭后焦点回到触发按钮。
- 锁定层初始焦点落在解锁按钮；命令面板初始焦点落在搜索框；Agent 抽屉初始焦点落在面板本身。

## [0.9.0-m5f] - 2026-11-20

### Fixed

- 新增本地 rustls SMTP 服务器联调：STARTTLS 与隐式 TLS 均完成真实握手、证书校验、TLS 后 `EHLO`、`AUTH PLAIN`、`MAIL/RCPT/DATA` 和中文正文投递。
- SMTP 行读取从逐字节 Latin-1 字符拼接改为按原始字节解码 UTF-8，避免中文正文在测试服务器与错误响应中被拆坏。

## [0.9.0-m5e] - 2026-11-20

### Security

- 出站连接与政策端点增加统一地址校验：拒绝云元数据、链路本地和私网字面地址；回环地址保留给本地开发，局域网部署需显式设置 `DIGILEGACY_ALLOW_PRIVATE_NETWORK=1`。
- `policies.sync` 在拉取远端 feed 前复用同一校验，避免候选审核链路被用来访问内网服务。
- 签名政策 feed 增加真实本地 HTTP 测试：HMAC 校验、篡改拒绝、`If-None-Match`/304 链路均有覆盖。

## [0.9.0-m5d] - 2026-11-20

### Added

- `policies.sync`：HTTP `POST /api/v1/policies/sync`、CLI `policies sync`；write + approval required + audit，MCP/Agent 不暴露。远端 feed 优先取已启用 saved `policy` 连接，回退 `DIGILEGACY_POLICY_URL/TOKEN`；支持 cursor、`If-None-Match/304`、Bearer；拉取只写候选，不自动修改政策库。
- `policies.candidates.list`：HTTP `GET /api/v1/policies/candidates`、CLI `policies candidates`；只读分页，返回待审/冲突候选、字段级 diff、内容哈希、最近同步时间/状态/错误；新增 MCP 只读工具。
- `policies.candidate.decide`：HTTP `POST /api/v1/policies/candidates/{id}/decide`、CLI `policies candidates decide`；write + approval required + audit。批准才解密 payload 落库，保留 `created_at`、更新 `updated_at`，provenance 强制回 `unverified` 并写入“同步候选已批准；内容已更新，来源需重新核对”；拒绝只改候选状态。
- schema v16 / 31 表：新增 `policy_sync_state` 持久化 source/cursor/etag/lastSyncAt/lastStatus/lastError；`policy_candidates(status, fetched_at)` 加索引。领域层新增 19 字段级 diff、平台 + SHA-256 内容去重、provenance 已验证时的冲突候选。
- 集成层 `fetch_policy_sync`：HTTPS 或仅 localhost HTTP、禁用重定向、20s 超时、`If-None-Match`、Bearer、`x-digilegacy-signature` HMAC-SHA256 校验（`sha256=<hex>`、`sha256:<hex>` 或裸 hex），签名缺失/无效 fail closed；新增 3 个签名/端点单测。
- Web 政策页：同步条、上次同步本地化时间、待审核/冲突计数、候选卡片、字段级 diff、批准/拒绝、busy 态；无候选隐藏面板；移动端 390px 与亮/暗主题适配。

### Changed

- Web 版本 `0.9.0-m5d`；政策文案拆到 `content/i18n/policies/` 命名空间，Policies 路由仍懒加载；`tools/arch-check.mjs` 更新为 39 命令 / 23 工具 / 56 schema / 21 错误码。
- 新增错误码 `PROVIDER_UNCONFIGURED`（HTTP 409 / cliExit 3 / `error.providerUnconfigured`）；401/403 映射 `PROVIDER_AUTH`，429 `RATE_LIMITED`，5xx `PROVIDER_ERROR`，超时/网络分别 `TIMEOUT/NETWORK`。
- JS gzip 预算 100 → 101 KB、总 gzip 121 → 122 KB；entry 80、vendor 130、route 24、CSS 21 未放宽。
- CLI `policies provenance --allow-write` 恢复真实写入路径；CLI 实测 `policies candidates`、`policies sync`（304）、`policies decide`、`policies provenance` 均通过。

### Fixed

- Axum 候选列表查询参数改为显式字符串解析，避免 `invalid type: string "20", expected i64`。
- 政策列表两处动态 provenance 标签改用 `tp()`，不再显示 `policies.provenance.unverified` 原始 key。
- 候选 diff 行改为紧凑两列；上次同步时间从原始 ISO 串改为 `formatDateTime` 本地化显示。

### Verification

- `./tools/verify.sh` exit 0：**158 Rust + 10 Web**；契约 **39 命令 / 23 工具 / 56 schema / 21 错误码**；schema v16 / 31 表；workspace members=12。
- 预算：入口 **77.27 / 80 KB**、vendor 99.50 / 130 KB、JS gzip **100.35 / 101 KB**、CSS gzip **20.81 / 21 KB**、总 gzip **121.15 / 122 KB**；Policies 路由 15.88 / 24 KB。
- HTTP 端到端：保存 `policy` 连接 → 同步入队 1 个候选（`changed=1/queued=1/conflict=0`）→ 政策详情未变 → 候选列表返回字段 diff → 批准后落库且 provenance=`unverified`；第二次同步返回 304，feed 收到 `if_none_match=feed-etag-*`。
- Web 端到端：候选 2 页面批准后政策 notes 更新；候选 3 页面拒绝后政策不变；空候选面板自动隐藏；候选 4 展示字段 diff、390px 无横向溢出、亮/暗主题与移动端通过。
- CLI 端到端：`policies candidates --status all` 返回真实候选；`policies sync --allow-write` 返回 `notModified=true`；`policies decide 4 --action reject` 返回 rejected 且政策不变；`policies provenance 1 --status unverified --allow-write` 写回成功。

## [0.9.0-m5c] - 2026-11-20

### Added

- `connections.upsert` / `connections.delete`：HTTP `POST /api/v1/connections`、`DELETE /api/v1/connections/{id}`；CLI `connections save/delete`；MCP/Agent 不暴露。新增 `connection.upsert.input.json`、`connection.output.json`、`connection.delete.output.json`，错误码 `CONFIG_KEY_MISSING`（HTTP 409）。
- 连接配置密钥：`DIGILEGACY_CONFIG_KEY_FILE` 的 32 字节密钥；缺省由 `DIGILEGACY_DB_KEY_FILE` 经 HKDF 派生（域标签 `digilegacy/connection-config/v1`）；两者都缺失时写接口拒绝。配置以 `enc:v2` 整体加密，读模型不回显 endpoint/token/username/from/security。
- 连接来源枚举改为 `env | stored`；环境连接只读，改/删返回 `CONFLICT`；新增同类型同标签冲突，编辑必须带 id，不能改变 kind。
- Web Settings → 连接页：新增/编辑/删除表单，凭据只写不读，环境行只读，测试按钮，`CONFIG_KEY_MISSING`/写令牌缺失提示；390px 单列布局与亮/暗主题适配。
- `core/integrations` 新增 `SmtpTarget` / `send_smtp`：隐式 TLS、STARTTLS、明文、AUTH PLAIN、UTF-8 主题 base64、正文 CRLF 与 dot-stuffing；rustls + 系统 CA。
- 通知投递新增 `NotificationTarget::Smtp`：优先已启用 saved SMTP 连接，回退 `DIGILEGACY_SMTP_HOST/PORT/USERNAME/PASSWORD/FROM/SECURITY`；`DIGILEGACY_NOTIFY_CHANNEL=smtp` 可显式选择；自动顺序为 saved HTTP → env HTTP → SMTP。
- 新增本地明文 SMTP server 单测与 saved SMTP 配置解析/通知投递单测；`connections.test` 读取已保存连接的加密配置取 endpoint/token，无存储行仍可 ad-hoc，不写回。

### Changed

- Web 版本 `0.9.0-m5c`；Settings 路由新增连接管理 UI，入口预算仍 80 KB，JS gzip 预算 97 → 100 KB，总 gzip 118 → 121 KB。
- `tools/arch-check.mjs` 契约计数更新为 36 命令 / 22 工具 / 49 schema / 20 错误码。

### Fixed

- 删除连接后使用 `reload` 刷新列表，避免静默刷新留下旧行。
- 环境连接测试不再带 `id` 走存储配置读取，改为 ad-hoc 探针，避免 `config_enc='env'` 被误当加密 JSON。
- SMTP EHLO 只在明文/TLS 路径发送一次；STARTTLS 路径在 TLS 握手后重发；IPv6 主机连接地址加 `[]`。

### Verification

- `./tools/verify.sh` exit 0：**146 Rust + 10 Web**；契约 **36 命令 / 22 工具 / 49 schema / 20 错误码**；schema v15 / 30 表；workspace members=12。
- 预算：入口 **79.31 / 80 KB**、vendor 99.50 / 130 KB、JS gzip **98.75 / 100 KB**、CSS gzip **20.50 / 21 KB**、总 gzip **119.25 / 121 KB**。
- HTTP 实测：保存 SMTP 连接返回 `source=stored`，列表不回显 token；探针 `TCP 已连接` 并回写 `ok`；环境连接只读；无配置密钥返回 `CONFIG_KEY_MISSING`；Web 表单新增/编辑/删除、390px 与暗色主题通过。
- SMTP 端到端：已保存 SMTP 连接投递 1 条 outbox 到本地 sink，sink 收到中文主题/正文，outbox 置 `sent`；手动发送返回 `sent=0/pending=0`。
- 未做真实 STARTTLS/TLS 服务器联调；当前只验证安全模式解析、TLS 客户端编译与本地明文链路。

## [0.9.0-m5b] - 2026-11-19

### Added

- `connections.list` 只读连接健康页与 `connections.test` 写权限真实探针：LLM / 政策 / SMTP / IMAP / 心跳 / 通用 Webhook / 飞书 / 企业微信 8 类。
- 环境变量连接以 `config_enc='env'` 仅存元数据；`core/domains/src/connections.rs` 提供列表、单条读取、健康回写和环境种子；读模型不返回配置。
- 通知通道扩展：通用 Webhook 保留原 payload；飞书 `msg_type=text`；企业微信 `msgtype=text`；`DIGILEGACY_NOTIFY_CHANNEL` 显式选择，未设置时按已配置 URL 自动选择。
- Web 设置连接页：写令牌、连接列表、来源、最近检查、状态、失败原因、单行测试按钮、成功/失败提示。
- CLI `connections list/test`；MCP 仅暴露只读 `connections.list`；HTTP `GET /api/v1/connections` 与写 token 保护的 `POST /api/v1/connections/test`。

### Fixed

- `connections.test` 从 `network` 权限改为 `write`，HTTP 走 `DIGILEGACY_API_TOKEN`，避免网络命令被 HTTP 永久 403，同时保留出站探针的显式授权。
- reqwest blocking 探针改在普通 OS 线程创建/销毁，修复从 Tokio `spawn_blocking` 关闭内部 runtime 时的 panic；HTTP 测试返回完整 JSON，不再空响应。
- 探针错误统一脱敏 URL，防止 Webhook token 进入 `last_error`、列表或审计；成功状态不保留 `HTTP 200` 作为错误文本。
- 启动时只启用当前环境可见的通道，不用 CLI 的局部环境反向停用服务端已存在连接。

### Verification

- `./tools/verify.sh` exit 0：**138 Rust + 10 Web**；契约 **34 命令 / 22 工具 / 46 schema / 19 错误码**；schema v15 / 30 表。
- 实测 Webhook 探针返回 `ok · HTTP 200` 并回写 `last_status=ok`；Connections 页面桌面与 390px 移动端均无横向溢出，移动端 `scrollWidth=390`。
- 实测飞书与企业微信各投递 1 条真实文本 payload，发件箱置 `sent`；通知测试行与临时通道元数据已清理。
- 预算：入口 **78.85 / 80 KB**、vendor 99.50 / 130 KB、JS gzip **96.84 / 97 KB**、CSS gzip **20.24 / 21 KB**、总 gzip **117.08 / 118 KB**。

## [0.9.0-m5a] - 2026-11-19

### Added

- 新增 `notification_outbox`（schema v15 / 30 表）：final 触发阶段持久化通知，唯一约束 `(trigger_event_id, recipient)`。
- `core/domains/src/notify.rs`：收件人解析（紧急联系人/主继承人/执行人，邮箱优先）、去重、无接收人 `blocked`、pending/sent/failed 状态机。
- `notifications.list/send`：HTTP/CLI/Web 接入；后台 worker 每 60 秒处理 pending；`retryFailed` 可将 failed 行重新排队；`DIGILEGACY_WEBHOOK_URL` + 可选 Bearer token。
- Web 规划页“最终通知”发件箱：状态、失败原因、手动发送、未配置提示；CLI `notifications list/send`；MCP 只读列表。

### Fixed

- `POST /api/v1/notifications/send` 使用 `spawn_blocking` 执行 blocking webhook client，避免 Tokio 运行时 drop panic；实测发送成功。
- 发送结果 `pending` 改为查询真实剩余量，不再受 50 条批次上限影响。
- 诊断测试与 schema v15 / 30 表同步。
- UI 里程碑标识更新为 M5；入口预算 76 → 80 KB，总 gzip 仍 115.42 / 118 KB。

### Verification

- `./tools/verify.sh` exit 0：**131 Rust + 10 Web**；契约 **33 命令 / 21 工具 / 45 schema / 19 错误码**；schema v15 / 30 表。
- v14 数据库重启自动迁移 v15；final 评估生成 2 条通知；mock webhook 2 条成功并写审计；无 webhook 时 `configured=false`，无 panic。
- Web 1920 桌面与 390px 移动端通知卡片无横向溢出。

## [0.8.9-m4i] - 2026-11-19

### Changed

- 新增 `AssetEditor`：资产新增/编辑共用一套字段、校验、提交与样式，替换两处重复表单。
- 新增 `features/assets/model.ts`：统一 `ASSET_KINDS`、`assetKindKey` 与 `draftFromAsset`。
- 新增 `shared/format.ts`：统一 `formatDate` / `formatDateTime`，替换资产、规划、审批、运行、自动化页面的 5 处重复实现。
- 资产详情移除重复说明块；资产页移除重复模式胶囊；编辑时隐藏“编辑资产”按钮。
- 移动端资产表隐藏类型/平台/更新时间列，首列副标题补类型，取消 720px 固定最小宽度，避免横向溢出。
- 删除未使用的 `/deliverables/:id` 占位详情路由与 `ScaffoldView`，移除对应死翻译键；概览运行说明改用 `overview.runtime.note`。
- 版本 `0.8.9-m4i`；契约与 schema 不变。

### Verification

- `./tools/verify.sh` exit 0：127 Rust + 10 Web；契约 31/20/41/19；schema v14/29。
- 预算：入口 75.51 KB / 76 KB、JS 94.48 KB / 97 KB、CSS 19.74 KB / 21 KB、总 114.22 KB / 118 KB。
- 实测共享资产编辑器在资产页与详情页均可打开，创建/编辑逻辑保持。

## [0.8.8-m4h] - 2026-11-19

### Added

- `content/assets/catalog.json`：8 个分类、36 条资产建议，包含中英文名称/理由、类型与平台。
- `assets.discover`：按分类/关键词读取建议，按现有资产 name+platform 标记 `exists`；只读，MCP/Agent 可调用。
- `assets.bulkCreate`：预校验后批量创建，最多 50 项；同名同平台自动跳过；返回 `created/skipped/items`，写 `assets.bulk_create` 审计。
- Web `/assets/discover`：三步资产发现向导，分类卡片、建议勾选、已入库禁用、确认清单、成功统计；资产页增加“发现向导”入口。
- CLI `assets discover --category --q`、`assets bulk-create --file <json> --allow-write`。
- HTTP `GET /api/v1/assets/discover`、`POST /api/v1/assets/bulk`。

### Changed

- 契约扩至 **31 命令 / 20 工具 / 41 schema / 19 错误码**；schema 仍 v14 / 29 表。
- Web 预算调整为入口 76 KB、JS gzip 97 KB、CSS gzip 21 KB、总 gzip 118 KB。

### Verification

- Rust 127 项、Web 10 项通过；`./tools/verify.sh` exit 0。
- HTTP：无 token 批量写 401；带 token 首次 `created=2`，重跑 `created=0/skipped=1`。
- CLI：`assets discover --category finance` 返回 6 条；批量文件导入成功 1 条；无 `--allow-write` 被拒绝。
- Web：实测“资金账户 → 微信零钱/支付宝余额 → 确认”成功新建 2 条；再次进入显示“已在库”且不可勾选。
- 预算：入口 74.68 KB / 76 KB、JS gzip 95.86 KB / 97 KB、CSS gzip 20.30 KB / 21 KB、总 gzip 116.17 KB / 118 KB；发现页路由块 8.72 KB。

### Known limits

- 目录是静态建议，不是网络扫描；不会自动发现真实账号。
- 批量导入仅接受 JSON 文件，不解析 CSV/Excel；同名同平台按精确匹配跳过。
- 发现向导只创建资产记录，不写入凭据、估值或继承人；导入后仍需逐条补充。
- 一次最多 50 项；建议内容更新需改 `catalog.json` 并重新构建。

## [0.8.7-m4g] - 2026-11-19

### Added

- schema v14：`trigger_events` 事件表，`dms_config` 增加 `triggered_at` / `trigger_stage`；29 表。
- `trigger.configure`：开关、签到间隔（1..365 天）、暂停/恢复（0..3650 天）；暂停或关闭会中止当前触发。
- `trigger.evaluate`：按 stage1/stage2/stage3 等待期推进到最终阶段，阶段推进幂等，只写一次事件。
- `trigger.events.list`：只追加触发时间线，支持游标分页；MCP 只暴露读取。
- `trigger.checkin` 清空触发状态并写入 `checkin` 事件；签到后重新布防。
- HTTP `PATCH /api/v1/trigger`、`POST /api/v1/trigger/evaluate`、`GET /api/v1/trigger/events`、`POST /api/v1/trigger/checkin`。
- CLI `trigger configure / evaluate / events`。
- Web 规划页：启用开关、间隔输入、保存、暂停/恢复、评估、阶段/暂停至/事件时间线。
- server 启动 30 分钟 DMS 自动评估线程；仅在状态或阶段变化时写 `trigger.evaluate.auto` 审计。

### Changed

- `plan.get` 的 trigger 增加 `pausedUntil`、`triggeredAt`、`stage`；状态枚举增加 `triggered`。
- 契约扩至 **29 命令 / 19 工具 / 37 schema / 19 错误码**。

### Verification

- Rust 123 项、Web 10 项通过；`./tools/verify.sh` exit 0，日志 `/tmp/digilegacy-verify-m4g.log`。
- HTTP 实测：无 token 配置 401；带 token 配置 `armed`；过期签到评估 `triggered/stage=1`；事件返回 `stage1`；签到后 `armed`、`triggeredAt=''`。
- Web 实测：暂停 7 天显示 `paused` + 暂停至；恢复、评估、时间线可用。
- CLI 实测 `trigger configure/evaluate/events`。
- 预算：入口 70.41 KB / 72 KB、JS gzip 91.85 KB / 93 KB、CSS 18.78 KB / 19 KB、总 gzip 110.63 KB / 112 KB。

### Known limits

- 自动评估只在平台进程运行期间生效；关机期间不会触发。
- 外部通知/邮件发件箱尚未接入；事件只落本地时间线。
- stage 等待期使用 `dms_config.stage1_wait_days / stage2_wait_days / stage3_wait_days`，暂未提供逐阶段配置 UI。

## [0.8.6-m4f] - 2026-11-19

### Removed

- 删除 `legacy/` 整个旧应用目录（280 个 tracked 文件，本地约 390MB），不再保留旧源码、旧文档、旧脚本、旧截图。
- 删除 `apps/desktop` 桌面空壳入口；工作区从 13 个成员收敛到 12 个，产品明确为 API-first 平台，只保留 server/CLI/MCP/Web。
- 清理 `.gitignore`、`.gitattributes` 中旧 `digilegacy/src-tauri`、旧 e2e、旧桌面产物路径。
- 更新 README、ARCHITECTURE、CONTRIBUTING、SECURITY、ADR-0004 与计划文档中“legacy 暂存参考”的表述。

### Kept

- `legacy_import` 保留：它是旧备份导入能力，不是旧应用代码；用于 v4/v5 备份迁移，有独立测试。

### Verification

- Rust 119 项、Web 10 项通过；`./tools/verify.sh` exit 0，日志 `/tmp/digilegacy-verify-m4f.log`。
- 工作区 12 个成员；契约 26 命令 / 18 工具 / 33 schema / 19 错误码不变。
- 预算：入口 68 KB、JS gzip 91 KB、CSS 19 KB、总 gzip 110 KB。
- `legacy` 目录和 `apps/desktop` 已不再存在。

## [0.8.5-m4e] - 2026-11-19

### Added

- `plan.get` 新增 `trigger.lastCheckIn` / `nextCheckAt`，由 `dms_config.last_check_in` 与等待天数推导。
- 规划页“完成签到”：调用 `trigger.checkin`，成功提示并静默刷新；写令牌缺失时给出明确提示。
- 签到页展示上次/下次签到时间与触发计时说明。

### Changed

- `plan.output` schema 触发链字段补齐；Web `Plan` 类型同步。
- 版本 `0.8.5-m4e`。

### Verification

- Rust 119 项、Web 10 项通过；全仓 verify 通过。
- 浏览器实测：无令牌时提示写令牌；带令牌签到成功并显示“已签到”时间。
- 预算：入口 68 KB、JS gzip 91 KB、总 gzip 110 KB。

### Known limits

- 签到不会自动启用 DMS；启用/暂停仍由安全设置管理。
- 尚无触发链阶段时间线/邮件发件箱界面。

## [0.8.4-m4d] - 2026-11-19

### Added

- schema v13：`agent_run_log.cancel_requested`，支持运行中协作取消；仍 28 表。
- `agent.runs.cancel` 对 running 返回 `cancelling` 并置位；`waiting_approval` 仍即时取消并过期审批。
- 执行器在步骤边界检查取消标志，保留已完成步骤、取消未执行步骤并写审计；`succeeded` 落库受取消条件保护。
- Web `RunStatus` 增加 `cancelling`，运行详情显示“取消中…”并禁用重复取消。

### Changed

- 运行状态机新增 `cancelling`；契约 schema 同步。
- 版本 `0.8.4-m4d`。

### Verification

- Rust 119 项、Web 10 项通过；全仓 verify 通过。
- schema v13 / 28 表；Store 15 项测试全绿。
- Application：running 取消返回 `cancelling`；`execute_from` 在取消置位后直接落 `cancelled`，未执行工具。
- 预算：入口 68 KB、JS gzip 90 KB、总 gzip 110 KB。

### Known limits

- 协作式取消只在步骤边界生效，单个长工具调用不能被强制抢占。
- 后台 `agent.resume` Job 仍只有 queued 可取消。

## [0.8.3-m4c] - 2026-11-19

### Added

- `queryCache`：读请求 10 秒 TTL、同 key 并发去重、成功才缓存、按域前缀失效。
- 侧栏 hover/focus 路由 chunk 预取，保持首屏最小加载。
- `queryCache` 4 项前端测试：TTL 命中、并发去重、失败不缓存、前缀失效。

### Changed

- `platformClient` 稳定读命令接入缓存；运行/Job 详情显式绕过缓存，避免轮询假实时。
- 写命令按域失效 `assets/policies/agent.runs/agent.approvals/jobs/overview/agent.usage`，并统一失效 `audit`。
- 版本 `0.8.3-m4c`。

### Verification

- Web 测试 10 项通过；Rust 117 项通过；全仓 verify 通过。
- 预算：入口 68 KB、JS gzip 90 KB、总 gzip 110 KB。

### Known limits

- 外部 CLI/Agent 写入不会主动清浏览器缓存，仪表盘数据最多滞后 10 秒。
- 运行中任务协作式取消仍未实现。

## [0.8.2-m4b] - 2026-11-19

### Added

- `agent.usage.summary`：按周期汇总规划 token/成本、运行数、按日与按模型数据；输入 `days` 1..90，默认 30。
- HTTP `GET /api/v1/agent/usage`、CLI `usage summary --days 30`。
- Web 自动化页“用量”卡：规划数、运行数、token、成本、模型明细与未定价提示。

### Changed

- 契约扩至 **26 命令 / 18 工具 / 33 schema / 19 错误码**；`arch-check` 同步。
- 版本 `0.8.2-m4b`。

### Verification

- Rust 测试 **117 项**（domains 14、application 16）；全仓 verify 通过。
- 领域测试证明 token 只从 `agent_plan_log` 汇总，运行继承 token 不双计。
- Application 测试：120-token 计划启动运行后汇总仍为 120，`plans=1/runs=1`。

### Known limits

- 只汇总规划器用量，工具执行成本未计。
- 无 CSV/账单导出；`byDay` 按 UTC 切分。

## [0.8.1-m4a] - 2026-11-19

### Added

- `agent_plan_log`（schema v12，28 表）：记录每次规划调用的模型、输入/输出 token、成本与定价状态。
- `agent.runs.plan` 返回 `planId` 与 `usage`；`agent.runs.start` 支持 `planId`，把用量继承到 `agent_run_log`。
- 运行列表/详情返回真实 `tokens`、`tokensIn`、`tokensOut`、`costMicros`、`usagePriced`、`planId`。
- Web 新建运行页展示规划 token/成本；运行详情新增“用量”卡；未配置单价时明确显示“成本未配置”。

### Changed

- schema v12：`agent_run_log` 增加 `tokens_in`、`tokens_out`、`cost_micros`、`cost_priced`、`plan_id`。
- 版本 `0.8.1-m4a`。
- 契约 schema 扩展 `runs.plan.output`、`runs.start.input`、`run.detail.output`。

### Fixed

- 运行详情在切换不同 Run 时，SSE 可能继续挂在旧 `runId`；改为同时监听 `runId` 与状态，切换后立即重建事件流。
- `jobs.cancel` 先读后写存在竞态：Worker 恰好在读后领取任务时可能返回“取消成功”但实际未取消；改为条件 UPDATE 并检查影响行数，冲突返回 `CONFLICT`。
- `claim_next` 未检查 UPDATE 行数，两个 Worker 竞争同一 queued job 时可能重复执行；领取失败直接返回空，不再执行。
- `planId` 只校验存在、不校验 task，可能把 A 任务的规划成本挂到 B 运行；现在 task 不匹配返回 `INVALID_ARGS`。
- 规划器 usage 兼容 `input_tokens` / `output_tokens`，不再只认 `prompt_tokens` / `completion_tokens`。

### Verification

- Rust 测试 **115 项**（application 15、agent 4）；全仓 verify 通过。
- HTTP E2E：plan `321/87` tokens、`costMicros=495`；run #3 继承 `408 tokens`、`¥0.000495`。
- Web E2E：新建运行页显示 `输入 321 / 输出 87 tokens · ¥0.000495`；运行 #4 显示 `408 tokens · ¥0.000495`。

### Known limits

- 成本只覆盖规划器调用，工具执行成本未计入。
- 无按日/模型聚合报表。
- 真实 DeepSeek/豆包 key 未配置，E2E 使用本地 mock provider。

## [0.8.0-m3i] - 2026-11-19

### Added

- `GET /api/v1/events?runId=<id>` / `?jobId=<id>`：SSE `snapshot` 事件流，服务端 500ms 读一次当前对象，只在中转状态变化时推送，15s keepalive；Web 运行详情与交付页优先 EventSource，失败自动回退 1.5s 轮询。
- `jobs.cancel`：取消排队中的后台任务，置 `cancelled` / `CANCELLED` / `finishedAt`，写 `job.cancel` 审计；HTTP、CLI、IPC 可用，mcp/agent 关闭。

### Changed

- 契约扩至 **25 命令 / 17 工具 / 31 schema / 19 错误码**；`arch-check` 同步。
- 版本 `0.8.0-m3i`；Web 关于页同步。
- 交付页对 queued 导出显示“取消导出”；SSE 连接成功时暂停轮询，断流回退。

### Verification

- Rust 测试 **113 项**：security 49、store 15、domains 13、application 14、agent 3、server 12、foundation 5、render 2；全仓 `./tools/verify.sh` 通过。
- 运行 #2 外部批准后 **0.6s** 由 SSE 更新为“已完成”；浏览器存在 `GET /api/v1/events?runId=2`。
- CLI `jobs cancel` 对 queued job 返回 `cancelled`、`errorCode=CANCELLED`；二次取消 `CONFLICT`。

### Known limits

- SSE 为单进程 DB 轮询，不是广播总线；多实例部署需换事件总线。
- `jobs.cancel` 只支持 queued；running 导出任务无法中断。
- token/成本仍未落库，`Run.tokens` 仍为 0。

所有重要变更记录在此。格式参考 Keep a Changelog，版本按平台里程碑推进。

## [0.7.9-m3h] - 2026-11-19

### Added

- `deliver.export` 支持 `wait=false`：HTTP/Web 入队 `jobs`（kind=`deliver.export`）并立即返回 `jobId`、`status=queued`；Worker 生成 HTML、写 `deliverable_exports`，`jobs.get` 返回文件名/下载地址。
- Web 交付页轮询 `jobs.get`：0.5 秒显示 jobId 与“生成中”，完成后自动切换为“已生成 + 下载 HTML”；失败显示 `errorCode`。
- CLI `deliver export --background` 可入队；默认仍同步，保持脚本兼容。
- `requeue_stale` 覆盖 `agent.resume` 与 `deliver.export`，僵尸任务回收不再只针对审批恢复。
- 失败路径统一落 `jobs.error_code`，同步导出失败也会标记 job `failed`。

### Changed

- `export.input.json` 增加可选 `wait` 布尔，默认 true；HTTP 两条入口强制 false。
- 版本 `0.7.9-m3h`。

### Verification

- Rust 测试 **112 项**：security 49、store 15、domains 13、application 13、agent 3、server 12、foundation 5、render 2；全仓 `./tools/verify.sh` 通过。
- HTTP `POST /api/v1/deliverables/export` **1.462 ms** 返回 `queued` + `jobId`；`jobs.get` 轮询到 `succeeded`；`GET /api/v1/exports/{jobId}` 返回 `200`、1912 bytes HTML。
- Web 交付页 0.5 秒显示后台 jobId，2 秒后自动出现下载链接。
- CLI `deliver export --background` 返回 queued，`jobs get` 返回 succeeded 与文件名。
- Web 总 gzip **105.33 KB / 110 KB**，CSS **18.20 KB / 19 KB**，入口 **63.84 KB / 64 KB**，vendor **98.89 KB / 130 KB**。

## [0.7.8-m3g] - 2026-11-19

### Added

- durable `jobs` 队列：`agent.resume` 后台执行审批恢复；server 启动单进程 Worker，250ms 轮询，回收超过 120 秒的 `running` 僵尸任务。
- `jobs.get`（read）：HTTP `GET /api/v1/jobs/{id}`、CLI `jobs get`、MCP/Agent 工具；返回状态、进度、结果、错误与时间戳。
- HTTP 审批后台化：`agent.approvals.decide` 在 HTTP/通用 invoke 路径强制 `background=true`，批准只更新审批并返回 `jobId`，Resume 交给 Worker；CLI 默认同步，新增 `--background`。
- `agent_run_log.duration_ms`（schema v11，仍 27 表）：运行详情与列表返回 `durationMs`，记录从启动到终态的耗时（含等待审批）。
- Web 审批页显示“已批准，后台正在执行”、`jobId` 与“查看运行”；运行详情对 `queued/running/waiting_approval` 每 1.5 秒静默刷新，页面隐藏暂停，并显示耗时。

### Changed

- 契约扩至 **24 命令 / 17 工具 / 31 schema / 19 错误码**；`arch-check` 同步，`jobs.get` 加入工具目录。
- `useResource` 拆分 `reload` / `refresh`：重试仍显示 skeleton，轮询静默更新不闪烁。
- 版本 `0.7.8-m3g`。

### Verification

- Rust 测试 **111 项**：security 49、store 15、domains 13、application 12、agent 3、server 12、foundation 5、render 2；全仓 `./tools/verify.sh` 通过。
- HTTP 批准耗时 **1.329 ms**，返回 `jobId`；Worker 约 **45 ms** 完成；运行 1 `succeeded`、`durationMs=4330`、步骤 `done`；`jobs.get` 返回 `succeeded`、`progress=1`。
- Web 审批页显示后台提示与 `job_...`；运行 4 详情显示耗时 **8.4 s**；运行 5 在等待审批时从外部批准，2.5 秒后页面自动刷新为“已完成”。
- CLI `approvals decide --background` 返回 `jobId`，`jobs get` 返回 `succeeded`；运行 6 `succeeded`、`durationMs=6945`。
- Web 总 gzip **104.98 KB / 110 KB**，CSS **18.20 KB / 19 KB**，入口 **63.80 KB / 64 KB**，vendor **98.89 KB / 130 KB**。

## [0.7.7-m3f] - 2026-11-19

### Added

- `agent.runs.plan`（draft）：用 OpenAI 兼容接口（默认 DeepSeek）把任务拆成注册工具步骤，只生成计划、不执行；工具目录给规划器带上权限、标题、说明和输入 schema。HTTP `POST /api/v1/agent/plan`，CLI `runs plan`，Web 新建运行页“AI 生成步骤”。
- `agent.runs.cancel`（write）：取消未终态运行，步骤置 `cancelled`，该运行的 pending 审批置 `expired`，写 `agent.run.cancelled` 审计；HTTP `POST /api/v1/agent/runs/{id}/cancel`，CLI `runs cancel`，Web 运行详情“取消运行”。
- `agent.runs.retry`（write）：为 failed/rejected/cancelled 运行创建新运行，保留旧运行记录；HTTP `POST /api/v1/agent/runs/{id}/retry`，CLI `runs retry`，Web 运行详情“重试运行”。
- `agent.runs.start` 增加 `maxSteps` / `maxWriteSteps` 静态预算；超过预算直接返回 `INVALID_ARGS`，不会创建运行。
- 规划器错误映射稳定：未配置 `UNSUPPORTED`、网络 `NETWORK`、超时 `TIMEOUT`、认证 `PROVIDER_AUTH`、服务端 `PROVIDER_ERROR`、返回结构非法 `INVALID_ARGS`。
- 运行详情路由参数变化时自动重载，修复重试后跳转仍显示旧运行的前端问题。

### Changed

- `ToolSpec` 扩展为 `name/command/permission/title/description/input_schema`，生成器把工具输入 schema 嵌入 Rust 契约。
- 契约扩至 **23 命令 / 16 工具 / 30 schema / 19 错误码**；`arch-check` 同步，取消/重试加入编排命令例外。
- 版本 `0.7.7-m3f`。

### Verification

- Rust 测试 **109 项**：security 49、store 15、domains 13、application 10、agent 3、server 12、foundation 5、render 2；全仓 `./tools/verify.sh` 通过（`/tmp/digilegacy-verify-m3f.log`）。
- 本地 OpenAI 兼容 mock 规划器实测：`POST /api/v1/agent/plan` 返回 `model=mock-planner` 与 `overview.get + assets.list` 两步。
- Web 新建运行页“AI 生成步骤”填充步骤 JSON，显示规划器模型；启动后运行完成。
- HTTP 写运行取消后步骤 `cancelled`、审批 `expired`；对过期审批再次决定返回 `409 CONFLICT`。
- HTTP 拒绝运行后 `runs retry` 返回新运行 `waiting_approval`，旧运行仍为 `rejected`；Web 重试跳转新运行。
- HTTP 超预算写运行返回 `400 INVALID_ARGS`（2 个写步骤 / 预算 1）。
- CLI `runs plan` / `runs retry` / `runs cancel` 实测通过。
- Web 总 gzip **104.15 KB / 110 KB**，CSS **18.12 KB / 19 KB**，入口 **62.82 KB / 64 KB**，vendor **98.88 KB / 130 KB**。

## [0.7.6-m3e] - 2026-11-19

### Added

- `agent.runs.start`（write）：按步骤执行注册工具；只读/草稿立即执行，`write` 工具创建审批并暂停，返回 `waiting_approval`。
- `agent.runs.get`（read）：读取任务、状态、逐步工具调用、结果、工具集合与最终说明；HTTP `GET /api/v1/agent/runs/{id}`，CLI `runs get`，MCP 开放。
- 确定性 Runtime：批准审批后从当前步骤恢复执行，拒绝则终止运行；步骤落 `agent_run_log.steps_json`，并写 `agent.run.start/succeeded/rejected/resume` 审计。
- Tool Registry 双解析：`overview.get` 等工具名自动映射到 `app.overview` 等命令名；Runtime 只接受注册工具。
- Web `/automation/runs/new` 新建运行、`/automation/runs/:id` 运行详情、`/automation/tools` 工具目录；自动化页增加“新建运行”。

### Changed

- `agent.runs.list` CLI 从 `runs --status` 改为 `runs list --status`。
- 契约扩至 20 命令 / 16 工具 / 28 schema / 19 错误码；`arch-check` 同步。
- Web 预算调整：入口 60→64 KB，JS 85→88 KB，CSS 17→19 KB；总 gzip 103.41 KB / 110 KB。
- 版本 `0.7.6-m3e`。

### Verification

- `core/domains` 13 tests；`core/application` 7 tests；`apps/server` 12 tests；全仓 `./tools/verify.sh` 通过（`/tmp/digilegacy-verify-m3e.log`）。
- HTTP 只读运行成功；写运行暂停生成 `appr_2_1`，批准后运行完成、资产 value 4200→5000。
- Web 新建写运行后跳审批页，批准后运行完成、资产 value 5200。
- CLI `runs get 2` 返回完整步骤；无 token 启动运行返回 401。
- Web 总 gzip **103.41 KB / 110 KB**，入口 **61.81 KB / 64 KB**，vendor **98.88 KB / 130 KB**。

## [0.7.5-m3d] - 2026-11-19

### Added

- `agent.approvals.list`（read）与 `agent.approvals.decide`（write）：`agent_approvals` 队列读取，按状态过滤；批准/拒绝只能从 `pending` 转移一次，非 pending 返回 `409 CONFLICT`。
- `agent.approvals.decide` 写审计 `agent.approval.decide`；审批只记录人工决定，不执行工具本身。
- HTTP `GET /api/v1/agent/approvals`、`POST /api/v1/agent/approvals/{id}/decide`；CLI `approvals list/decide`；Web `/automation/approvals` 审批页与自动化页真实待批队列。
- `DomainError::Conflict` 与 `CONFLICT` 错误映射。

### Changed

- 契约扩至 18 命令 / 15 工具 / 26 schema / 19 错误码；`arch-check` 同步。
- Web CSS 预算从 16 KB 调至 17 KB（审批页 2.2 KB CSS，总 gzip 仍 95.83 KB / 110 KB）。
- 版本 `0.7.5-m3d`。

### Verification

- `core/domains` 12 tests；`apps/server` 11 tests；全仓 `./tools/verify.sh` 通过（`/tmp/digilegacy-verify-m3d.log`）。
- HTTP 无 token 审批返回 401；带 token 批准 200，二次拒绝 409；CLI 待批从 2 降到 1；审计出现 2 条 `agent.approval.decide`。
- 浏览器审批页批准后待批归零、空态出现；自动化页接入真实待批队列。
- Web 总 gzip **95.83 KB / 110 KB**，入口 **56.43 KB / 60 KB**，vendor **98.88 KB / 130 KB**。

## [0.7.4-m3c] - 2026-11-19

### Added

- `audit.list`（read）：按 id 倒序分页读取审计哈希链，支持 `cursor` 与 `kind` 过滤，返回 `items/nextCursor/total`。
- Store 新增 `audit_page` / `audit_count`，不在 Application 或 HTTP 层重复拼接 SQL。
- HTTP `GET /api/v1/audit`；CLI `audit list --kind --limit --cursor`；MCP 工具由契约生成。
- Web 设置 → 审计：事件类型过滤、总数、时间/类型/对象/结果/hash 前缀表。

### Changed

- 契约扩至 17 命令 / 14 工具 / 24 schema / 19 错误码；`arch-check` 同步。
- 版本 `0.7.4-m3c`。

### Verification

- `core/domains` 11 tests；`apps/server` 10 tests；全仓 `./tools/verify.sh` 通过（`/tmp/digilegacy-verify-m3c.log`）。
- HTTP `GET /api/v1/audit?limit=2` 返回 14 条总数与 `nextCursor=13`；`kind=asset.update` 返回 1 条。
- Web 设置 → 审计显示 14 条真实记录与 hash 前缀；筛选下拉可用。
- Web 总 gzip **92.65 KB / 110 KB**，入口 **54.24 KB / 60 KB**，vendor **98.88 KB / 130 KB**。

## [0.7.3-m3b] - 2026-11-19

### Added

- HTTP `write` 命令接 `DIGILEGACY_API_TOKEN`：`Authorization: Bearer <token>`，常量时间比较；未配置/错误 token 返回 `401 AUTH_REQUIRED`。
- Web 设置 → 连接新增平台写令牌：只存 `sessionStorage`，只对 `write` 命令附加；清除即时生效。
- 资产新增/编辑表单：`assets.create` / `assets.update` 走 Platform API；写入后刷新列表/详情，审计 `asset.create` / `asset.update`。
- 资产详情备注显示修正为 `note`，不再误显示估值。

### Changed

- `draft` 命令按契约继续开放，不要求 token；`policies.provenance.set` 的 `requiresUnlock` 明确为 `false`，避免“声明需要解锁但未执行”的假承诺。
- 契约规模保持 16 命令 / 13 工具 / 22 schema / 19 错误码；没有新增命令，只补齐既有 `write` 入口与 UI。

### Verification

- `cargo test -p digilegacy-server` 9 通过（含正确/错误 token、draft 溯源写与审计）。
- HTTP：无 token `assets.create` → 401；带 `Bearer test-write-token` → 200，返回资产 id=2；Web 创建“微信零钱”id=3、编辑估值 3500→4200 成功。
- 审计：`GET /api/v1/overview` 可见 `asset.create`、`asset.update`。
- 全仓 `./tools/verify.sh` 通过，日志 `/tmp/digilegacy-verify-m3b.log`。
- Web：总 gzip **91.66 KB / 110 KB**，入口 **53.50 KB / 60 KB**，vendor **98.88 KB / 130 KB**。

## [0.7.2-m3] - 2026-11-19

### Added

- 政策溯源写：`policies.provenance.set`（draft / 免解锁 / idempotent / audit），四态 `unverified/source_cited/verified/disputed`。
- 溯源写入规则：来源为空回退官方 URL；备注为空保留旧备注；`verified/source_cited` 写 `verified_at`；写 `policy_provenance` 后追加审计 `policy.provenance.set`。
- HTTP `PATCH /api/v1/policies/{id}/provenance`；CLI `policies provenance <id> --status ... --source-url ... --note ...`；MCP 工具由契约生成。
- Web 政策详情新增“记录来源核实”编辑器：状态下拉、来源 URL、核对备注、保存与“已保存，审计已记录”；保存后同步更新列表状态。
- 契约扩至 16 命令 / 13 工具 / 22 schema / 19 错误码；生成器与 `arch-check` 同步。

### Verification

- `cargo test -p digilegacy-domains` 10 通过；`-p digilegacy-application` 5 通过；`-p digilegacy-server` 7 通过。
- HTTP `PATCH /policies/1/provenance` 返回 `verified` 与 `verifiedAt`；CLI `policies provenance` 返回 `source_cited`。
- Web 浏览器实测：详情编辑区选“已核实”、填备注、保存，详情状态更新，提示“已保存，审计已记录”。
- `GET /api/v1/overview` 出现三条 `policy.provenance.set` 审计；`arch-check: OK`。

## [0.7.1-m2b] - 2026-11-19

### Added

- 政策库：`policies` 原生表（schema v10、27 表）、`policy_provenance` 独立溯源、152 条平台政策内容源 `content/policies/platforms.json`。
- `core/domains/policy`：`seed_if_empty`、`list`（分类 + 关键词 + 游标）、`get`、`all`、`find_by_name`；种子状态一律 `unverified`，不伪造核实。
- `core/application` 接入 `policies.list` / `policies.get`；`from_env` 打开 Store 后自动 seed，空表才写入。
- HTTP `GET /api/v1/policies`、`GET /api/v1/policies/{id}`；CLI `policies list/get`；MCP 工具由契约生成。
- 交付物：`deliver.export` 真实生成 report/checklist/legal/toolkit 四类 HTML；`jobs`、`deliverable_exports` 落库；`GET /api/v1/exports/{jobId}` 下载，路径 canonical 校验防越界。
- 法律模板内容源 `content/legal/templates.json`，四类模板进入法律文本交付物，并附“需执业律师审阅”提示。
- Web：政策库并入资产二级标签（`/policies`），列表服务端搜索/分类/游标加载更多，详情展示材料、流程、风险、来源与未核实状态。
- Web 交付页接 `deliver.export`：四类生成按钮、结果文件、下载链接、会话语义记录；资产详情可跳转对应平台政策。
- `core/render` 增加可信 body 的可打印页面壳 `render_page`，标题仍转义。

### Changed

- 概览模块把 `policy`、`deliver` 标为 `ready`。
- Web 保持 5 个主入口：政策库不是第 6 个导航，作为资产域二级视图，避免主导航膨胀。
- 契约扩至 15 命令 / 12 工具 / 21 schema / 19 错误码；生成器 domain 集合加入 `policy`。

### Verification

- `./tools/verify.sh` 全绿，日志 `/tmp/digilegacy-verify-m2b.log`。
- Rust：security 49、store 15、domains 9、application 5、server 6、foundation 5、render 2。
- Web：typecheck、6 tests、build、bundle 预算通过；总 gzip **87.29 KB / 110 KB**，入口 raw 48.77 KB / 60 KB，vendor raw 98.88 KB / 130 KB。
- CLI：`policies list --q 支付宝` 命中；`policies get 1` 返回支付宝与 `unverified`；`deliver export --kind report` 生成 HTML。
- HTTP：政策列表/详情返回真实行；`POST /api/v1/deliverables/export` 返回 `jobId`；`GET /api/v1/exports/{jobId}` 返回 `text/html` 附件。
- 浏览器：政策页 152 条、详情可展开、深/亮主题正常；交付页点击生成后出现文件名与下载链接。

### Known limitations

- 政策溯源目前只读：没有“标记已核实/争议”的写命令与审核界面。
- 交付物为同步生成；Job 状态已落库，但未接 SSE/轮询进度与取消。
- Web 写操作仍受 HTTP 写 token 与解锁流程阻塞；资产创建/更新走 CLI `--allow-write`。
- 政策内容按来源整理，尚未逐条人工核对；页面明确显示 `unverified`。

## [0.7.0-m2] - 2026-11-19

### Added

- `core/application` 用例层：HTTP、CLI、MCP 共享同一套 `Application::dispatch`，入口不再各写业务分支。
- `core/domains` 真实领域：资产列表/详情/创建/更新、规划摘要、概览投影、Agent 运行记录、安全摘要。
- 资产领域适配 v9 `digital_assets`：`name/kind/platform/value/note` 映射旧列；平台自动落 `platforms`；空平台使用 `id=0` 占位。
- 触发签到：写入 `check_in_log`、更新 `dms_config.last_check_in`、返回 `nextCheckAt` 并写审计。
- HTTP 读接口：`/api/v1/overview`、`/assets`、`/assets/{id}`、`/plan`、`/security`、`/agent/runs`；写命令仍由 token 门禁拦截。
- CLI 真实子命令：`overview`、`assets list/get/create/update`、`plan`、`security status`、`runs`；写命令要求 `--allow-write`。
- MCP `tools/call` 接真实用例：工具 `_meta["digilegacy/command"]` 映射命令，失败返回 `isError=true` 与平台错误码。
- Web 默认 live：`VITE_USE_MOCK=false`；资产搜索/状态筛选改为服务端查询，游标分页“加载更多”，前端不再重复过滤。
- 安全设置页接 `security.status`：锁定状态、恢复配置、密钥来源、最近备份。
- 架构门禁扩到 13 个 workspace 成员；`core/application` 纳入 core 边界检查。

### Changed

- 平台 API 的 `health` 返回 schema 版本、表数、Store 状态；`mode=m2`。
- 前端状态文案从 M0 骨架切换为 M2 数据在线；活动时间改为本地时间；规划页补空态与触发状态本地化。
- 概览、规划、自动化、设置页的错误标题改用通用数据错误，不再误报“能力未接入”。

### Verification

- `./tools/verify.sh` 通过，日志 `/tmp/digilegacy-verify-m2-final.log`。
- Rust：security 49、store 15、domains 7、application 3、server 6、foundation 5、render 1。
- Web：typecheck、6 tests、build、bundle 预算通过；总 gzip 80.60 KB / 110 KB。
- CLI 实测创建资产返回真实 id；HTTP 实测 overview/assets/plan/security/runs 返回真实行；MCP 实测 `overview.get` 返回真实 envelope。

### Known limitations

- Web 写操作尚未接 HTTP 写 token / 解锁流程；资产创建与更新目前走 CLI 本地特权入口。
- 资产领域暂未接批量导入导出、附件、凭据解密展示。
- 政策库 152 条、交付物、审核、演练、SSE/Job 仍未开始。
- vault 解锁未接 server/Web；`security.status` 会显示锁定，但元数据读链路可读。

## [0.7.0-m1] - 2026-11-19

### Added

- 安全内核迁入 `core/security`：AES-256-GCM、PBKDF2 v1/v2、Argon2id v3、HKDF 域分离、KEK/DEK 两层密钥、v1/v2 字段格式兼容。
- 保险库生命周期：`create_vault`、`unlock`、`unlock_with_recovery`、`lock`、`change_password`；改密只重包 DEK，不重加密全库字段。
- 恢复码封印 RS3/RS2/v1 三代兼容；Shamir 2..10 份、默认 3-of-5、份额校验和/批次指纹、可选口令保护、可打印恢复包 HTML。
- 文件 KEK 托管 `FileKeyring`（Unix 0600），用于服务器/CI 的 SQLCipher 密钥。
- `core/store`：SQLite/SQLCipher 单写连接 + 只读连接、schema v9（26 张表）、`schema_migrations`、additive 迁移、`quick_check`/`integrity_check`。
- 旧 v4/v5 JSON 备份导入：源主密码先验证、v8 表映射到 v9、连接配置合并到 `connections`、replace 前清业务表。
- 认证备份：DB 文件 SHA-256 + backup 域 HMAC；篡改 DB 或清单均拒绝。
- 命名检查点：最多 12 份、带标签/自动标记、认证备份、校验后恢复。
- 整库加密迁移：`sqlcipher_export` 明文→加密、加密→明文，保留 schema 版本。
- 审计链：每行 SHA-256(prev || at || kind || subject || outcome || detail)，`verify_audit_chain` 定位首个断点。
- 诊断包：schema、表计数、完整性、审计链状态；不导出任何数据值。

### Changed

- `core/security` 状态 `m1-security`；`core/store` 状态 `m1-store`。
- 测试基线：security 49、store 15；全仓 `tools/verify.sh` 通过。

### Known limitations

- M1 仅完成数据/安全底座，尚未把 vault/store 生命周期接到 server/CLI/Agent 工具。
- 旧备份导入已覆盖 v4/v5 主要表，尚无 10 份真实旧库样本的端到端回归清单。
- 桌面 DPAPI 密钥托管留到 M3；当前服务器/CI 使用文件 KEK。

## [0.7.0-m0] - 2026-11-19

### Added

- 新仓库骨架：`core/` 8 个 crate、`apps/` 4 个入口、`web/`、`contracts/`、`content/`、`tools/`、`docs/`。
- 契约单一事实源：13 个命令、10 个工具、18 个 schema、19 个错误码。
- `tools/generate.mjs`：生成 Web IPC/mock/tools、Rust 命令表/错误表、CLI/Server/MCP manifest、OpenAPI。
- Rust `CommandBus`、Envelope、错误映射、权限分档、trace id。
- axum Platform API：health、commands、overview、invoke；写入在 M0 返回 `AUTH_REQUIRED`，network/key/desktop 返回 `FORBIDDEN`。
- clap CLI：`commands --json`、`health`、`invoke`、生成式 help。
- stdio MCP：initialize、ping、tools/list、resources/list；`tools/call` 返回真实 tool error，不伪造成功。
- Vue 3 + Vite 控制台：概览、资产、规划、交付、自动化、设置、详情/空壳、404。
- Agent 抽屉、命令面板 `⌘K`、锁定层、亮暗主题、中英文案、mock 数据、骨架/错误/空态。
- `tools/arch-check.mjs`、`tools/bench/web-budget.mjs`、`tools/bench/core-bus.sh`、`tools/verify.sh`。
- GitHub Actions CI：contracts、rust、web 三组门禁。
- 工程治理文档：定位、架构、验收、DoR/DoD、ADR、RFC 模板、v1.2 计划。

### Changed

- 旧应用整体移入 `legacy/`，退出新构建；旧路由全部 404，不做兼容重定向。
- 平台定位明确为 API-first，Web 为主客户端，Agent 工具一等公民。
- HTTP 写权限口径改为“需要写权限 token”；M0 未接 token，因此写命令保持关闭。
- CLI 移除与 clap 内置 `help` 冲突的显式子命令。

### Known limitations

- M0 领域命令仍返回 `UNSUPPORTED`；真实数据在 M1/M2 接入。
- 安全内核与 SQLite/SQLCipher 尚未迁移，`core/security`、`core/store` 只有边界。
- 桌面 Tauri 窗口/托盘留到 M3/M5。
- `legacy/` 源码尚未删除，仅作迁移参考。

- 本轮未跑完整 `./tools/verify.sh`（全量 cargo test/clippy、浏览器闸门）。

## [0.0.63] - 2026-12-28

### 修复

- **「扫描本机服务」禁用态对比度修复。** 之前禁用态依赖全局 `button:disabled { opacity: .45 }`，在 Wine 下本机模型扫描进行中时偶发 axe color-contrast 失败；现在固定 `opacity: 1` 并明确边框/底色/文字色；Windows 0.0.63 的 Wine 12 live smoke 连续两次 24/24 路由、axe 0 违规。
- **Agent「新建运行」不再撑爆手机屏幕。** 根因是 `.run-form` 用了没有声明列宽的 CSS Grid（隐式 `auto` 列）；在 Android WebView 里，步骤 JSON 文本框的固有最小宽度把表单、卡片和整个页面撑到视口之外，任务名称、文本框和按钮右侧被裁掉。现在 `.run-form` 与 label 改为 `minmax(0, 1fr)` 轨道并加 `width/max-width: 100%`，textarea 换行（`overflow-x: hidden`、`overflow-wrap: anywhere`），页面裁掉多余横向溢出。实测 390px 输入框/文本框宽 308px、320px 宽 238px，均在卡片内；320/390/1440px `scrollWidth == innerWidth`，零页面错误。

### 改进

- **新建运行不用先手写 JSON。** 新增 4 个常用模板（检查交接概览 / 盘点资产清单 / 查看交接规划 / 查看最近审计），点一下自动填好任务名称与合法的只读步骤；下方实时显示「将依次执行 N 步：tool → tool」；「格式化 JSON」按钮可把压缩 JSON 排版并内联报语法错误。模板统一使用已注册工具名（`overview.get`、`assets.list`、`plan.get`、`audit.list`），默认示例与报错示例从命令别名 `app.overview` 改为 `overview.get`。手机上模板变 2×2 按钮，主操作 / AI 生成 / 工具目录按钮转为全宽 44px。已用真实只读运行验证（提交 `overview.get` 后跳到 `/automation/runs/1`，运行详情同样无横向溢出），并补 2 条单元测试。

### 验证

- `./tools/verify.sh` exit 0：**263 Rust + 163 Web（31 文件）**，严格 fmt/clippy，契约 74/23/97/21，浏览器门禁 PASS（15 路由、WebGL/回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口），预算 PASS（entry 156.12/158、JS gzip 240.48/242、CSS gzip 51.26/52、总 gzip 291.74/294 KB）。
- `tools/visual/responsive_063.py`：**121/121 PASS**（16 路由 × 320/360/414/768/1024/1440 亮色 + 暗色抽查）。
- Chromium 实测：`/automation/runs/new` 在 320/390/1440px 与英文 390px 无横向溢出；模板填充、压缩 JSON 格式化、非法 JSON 报错、非法提交被拦截、真实只读运行提交均通过。截图见 `docs/assets/screenshots/0.0.63/`（`desktop-run-new.png`、`mobile-run-new.png`、`mobile-320-run-new.png`、`mobile-en-run-new.png`）。

### 边界

本次仅修改 Web 控制台的新建运行页、翻译、测试与构建预算；命令、schema、API 路由与存储不变（74/23/97/21，schema v22 / 34 表）。

## [0.0.62] - 2026-12-28

### 改进

- **批量添加页分页 + 吸顶导入栏**：`/assets/discover` 桌面每次显示 12 条、手机 8 条，底部「显示其余 N 项建议」继续展开；可添加项排在「已在库」之前，首屏不再被锁定卡片占满。勾选任意一项后，顶栏下方出现吸顶操作栏（已选数量 / 清空 / 导入 N 项 / 内联错误），底部保留已选标签托盘用于单独移除；移除永远禁用的底部「导入 0 项」。搜索/切换分类重置分页，空状态重置搜索与分类。手机初始高度 2,876 → 1,315px。
- **设置 → 连接把主任务放回最前**：先显示「连接列表」标题与「新增连接 / 刷新」、已保存连接列表，再看「本地模型与 API 兼容」和账号接入引导，不必先滑过两千像素的说明内容才能新增连接。

### 文档

- **README 围绕品牌与产品重写。** `README.md` 与 `README.zh-CN.md` 从 260 行的更新日志堆积压到 122 行：新增 `docs/assets/brand/` 生成的 README 横幅、版本/许可/技术栈徽章、6 张 0.0.62 实拍截图、6 项核心能力、当前 0.0.62 安装命令、安全边界、精简验证摘要与仓库结构；版本历史统一指向 `CHANGELOG.md`。

### 验证

- `./tools/verify.sh` exit 0：**263 Rust + 161 Web（30 文件）**，严格 fmt/clippy，契约 74/23/97/21，浏览器门禁 PASS（15 路由、WebGL/回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口），预算 PASS（entry 155.47/156、JS gzip 239.77/240、CSS 50.78/51、总 290.55/291 KB）。
- `tools/visual/responsive_062.py`：**121/121 PASS**（16 路由 × 320/360/414/768/1024/1440 亮色 + 暗色抽查）。
- Chromium 交互实测：桌面初始 12 条、手机 8 条，「显示其余」分别 12→24、8→16；可添加项排在前面；选一项后吸顶栏桌面 y=78、手机 y=74 并随滚动保持；模拟批量导入失败时错误显示在吸顶栏；清空后吸顶栏消失；空搜索重置搜索与分类；零页面错误。设置连接页在桌面与手机上「连接列表 / 新增连接 / 刷新」位于卡片最上方，320–1440px 无横向溢出。

### 边界

本次仅调整前端顺序、分页与勾选操作：命令、schema、API 路由与存储不变（74 命令 / 23 工具 / 97 schema / 21 错误码，schema v22 / 34 表）。原生 Windows、Android 真机、真实家庭试点与公网演示部署仍未验证。

## [0.0.61] - 2026-12-28

### 改进

- **顶栏和手机底栏导航更清楚**：新增「应急」一级入口（2 分钟体检 / 第一天路径 / 官方办理路径），原「交接」标签改为「规划」，抽屉分组保持一致；桌面折叠断点从 1100 调到 1180px，避免英文六个标签与工具栏相撞。
- **交付页拆成四步工作台，不再是一条超长页**：交付包 / 可信释放 / 认领案件 / 家人领取四个页签，支持 `?tab=release|claim|handoff` 深链；其他页面的 `#handoff`、`#drill` 会自动切到对应页签。每个页签显示实时状态（`2/5 已生成`、可信释放状态、`done/total 已办结`、已释放/待触发），桌面端页签吸附在顶栏下方，只挂载当前面板。认领案件默认每次 3 条，状态统计卡可点击筛选，支持「展开其余」。交付页高度桌面 4,885 → 1,692px，390px 手机 8,145 → 2,451px。
- **应急三页统一子导航**：2 分钟体检、第一天路径、官方办理路径共用 `EmergencyTabs`，彼此一键直达，移除各页头重复的互跳按钮。第一天路径新增吸顶本页跳转（先打电话 / 资产 / 今日五步 / 办理路径），手机场景卡改为三列紧凑选项，资产默认显示 2 项并可展开，只完整展示 1 条办理路径、其余折叠，手机隐藏装饰插画（手机 5,348 → 3,571px）。
- **官方办理路径改为分页**：每次 6 条 +「显示其余 N 条路径」，手机默认全部收起，打印前先展开全部（手机 5,793 → 2,748px）。
- **政策库手机端改为真正的列表 → 详情切换**：≤980px 点选政策后详情替换列表并提供「返回政策列表」，不再把详情堆在 20 条列表下方；手机首屏只加载 8 条并隐藏概览块；修复「继承申请表」显示两个对勾的问题。政策库手机高度 4,161 → 1,499px。
- **总览页减负**：体检发现默认显示前 2 项并可展开全部；细小的应急文字链接改为 4 个 42–44px 的明确工具按钮（2 分钟体检 / 第一天行动 / 官方办理路径 / 平台政策库）；手机顺序调整为标题 → 健康分 → 小尺寸 3D 场景 → 接下来 → 快捷入口 → 2×2 四步 → 体检 → 2×2 底部卡，并修复资产构成标签被截断。

### 验证

- `./tools/verify.sh` exit 0：**263 Rust + 161 Web（30 文件）**，严格 fmt/clippy，契约 74/23/97/21，浏览器门禁 PASS（15 路由、WebGL、回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口），预算 PASS（entry 155.14/156、JS gzip 239.41/240、CSS 50.57/51、总 289.97/291 KB）。
- `tools/visual/responsive_061.py`：**121/121 PASS**（16 路由 × 320/360/414/768/1024/1440 亮色 + 暗色抽查）。
- Chromium 交互实测：交付四个页签均更新 URL 且只挂载对应面板；`#handoff` 正确选中家人领取；认领状态筛选、清除筛选、展开其余 6 条均正常；总览发现 2 → 3 项展开、工具入口直达应急页；应急三页子导航互切；第一天资产 2 → 5 项；办理路径 6 → 12 → 14 条后按钮消失；政策库 390px 点选后仅显示详情（返回后回到列表且 scrollY=0），零页面错误。

### 边界

本次仅调整导航与呈现：命令、schema、API 路由与存储不变（74 命令 / 23 工具 / 97 schema / 21 错误码，schema v22 / 34 表）。原生 Windows、Android 真机、真实家庭试点与公网演示部署仍未验证。

## [0.0.60] - 2026-12-28

### 新增

- **可信释放门槛（见证人确认 + 冷却期）**：签到超期并走完等待期后，不再立刻打开家人领取链接。交付页 → 可信释放可启用门槛、选择 1 或 2 人确认门槛、冷却期（0/24/48/72/168 小时）并登记最多 3 位见证人（姓名、关系、邮箱或电话）。等待期结束时进入 `awaiting`，为每位见证人生成 `/verify/<token>` 确认链接；达到门槛后进入 `cooldown`，冷却结束才执行释放（stage 4、最终通知、家人链接、`released`）。见证人拒绝会暂停本轮；持有人签到或重配触发会重置本轮并撤销链接。新增 `deliver.release.get` / `deliver.release.configure` 命令；`demo.trigger` 也遵守门槛，演示时会显示等待确认而不是绕过。
- **家庭认领案件中心**：每项资产一条认领任务（待准备/材料准备中/办理中/已办结/受阻），包含负责人、备注、更新人与时间，并保留最多 60 条动态。交付页 → 认领案件中心显示五状态统计与逐资产卡片，通过 `deliver.claim.update` 保存并记审计 `claim.task.update`。
- **一资产一认领包**：每条任务带一份由资产 + 匹配政策生成的认领包：所需材料、办理步骤、官方政策/帮助链接、官方表格入口、风险提示、预计时间、难度、凭证位置、受益人，以及诚实的政策核实徽标（未人工核实的政策明确标注）。零脚本家人页（口令门后的 `/family/<token>`）用折叠区展示认领包，并通过每链接独立的 action secret 接受进度/负责人/备注更新；控制台用 `deliver.claim.get` 读取，两端都不需要 JavaScript。
- **契约**：新增 4 个命令（74 命令 / 23 工具 / 97 schema / 21 错误码）和 4 个 schema；schema 仍为 v22 / 34 表，释放、认领与 action secret 状态全部落在 `app_settings` JSON。

### 变更

- 版本升级到 0.0.60：Cargo workspace、web 包、Android manifest（versionCode 60）、OpenAPI、门禁口令与新的 `tools/visual/responsive_060.py`。体积预算调整为 entry 155 / JS gzip 236 / CSS 49 / 总 gzip 285 KB。
- 总览演示触发在开启可信释放时显示等待确认提示并链到交付页 → 可信释放，不再在家人链接尚未生成时强制 `triggered: true`。

### 验证

- `./tools/verify.sh` exit 0：**263 Rust + 161 Web（30 文件）**，严格 fmt/clippy，契约 74/23/97/21，浏览器门禁 PASS（15 路由、WebGL、回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口），预算 PASS（entry 154.18/155、JS gzip 235.39/236、CSS gzip 48.44/49、总 283.83/285 KB）。
- `tools/visual/responsive_060.py`：**121/121 PASS**（16 路由 × 320/360/414/768/1024/1440 亮色 + 暗色抽查）。
- 0.0.60 实时服务 Chromium 端到端：保存可信释放（1 位见证人、门槛 1、冷却 0）→ 演示触发返回 `triggered: false` 且状态 `awaiting` → 在 390px 视口打开见证人链接并确认 → 状态 `released`，最终通知带 `/family/<token>` → 390px 打开家人页，看到 6 份认领包和 6 个进度表单 → 提交 `done` + 备注 → 页面重渲染为“认领案件中心（1/6 已办结）”并显示备注，控制台同步看到更新；零页面错误。交付页面板在 390/320 中文与 390 英文下均无横向溢出。
- 三端包与 Windows/Android 证据见 `docs/operations/releases/0.0.60.md`。

### 边界

- 见证人确认基于能力链接（拿到链接的人即可确认/拒绝），不是身份证、视频或公证级身份核验，也不替代合法遗嘱或平台继承审核。
- 家人页仍是所有继承人共用一个链接；按继承人分别限定可见资产的 scoped 链接尚未实现。
- 认领包来自内置政策库；未匹配资产会明确提示走平台官方渠道核实，未人工核实的政策条目保持“尚未人工核实”标识。
- 释放/认领的 JSON 状态没有新增数据表；schema 仍为 v22 / 34 表。

## [0.0.59] - 2026-12-28

### 修复与体验优化

- **细节打磨版本**：命令面板行高 42px、正文 14px、↑/↓ 选行与行上打字续输，ESC 提示修复 axe 名称不匹配；手机抽屉锁定背景滚动并重试聚焦关闭按钮；设置里备份/审计时间按本地格式显示，审计筛选补到 31 种事件并支持“加载更多”，原生 `Choose File` 换成中文本地化按钮；连接地址改客户端即时校验并放在按钮上方；内置 GGUF 下载前显示体积并二次确认；规划页缺继承人邮箱不再显示 100%，未启用触发时禁用“暂停”；资产新建滚动到表单、发现页增加“去创建 →”、外链触控目标 28px；体检 blocked 分支真实触发行动卡下载；政策库手机端点选后滚动到详情并支持返回列表；第一天英文标签/复制/空库 CTA 本地化；空工作区交付页禁用生成并提示先添加资产；英文页补诚实说明（体检发现、内置 MCP/Skill 目录、政策与办理正文仍为中文）；离线家庭交接包时间统一北京时间。
- **验证**：`./tools/verify.sh` exit 0，**255 Rust + 161 Web（30 文件）**，契约 70/23/93/21；预算 entry 153.11/154、JS gzip 228.37/230、CSS 47.06/48、总 275.43/279 KB；`responsive_059.py` **121/121 PASS**；浏览器门禁 PASS；Linux 干净机 14/14；Windows exe Wine 12 实跑 live smoke 24/24 路由 axe 0 违规（修复了备份导入隐藏文件输入缺少 aria-label 的问题）。
- **边界**：体检/政策/办理/内置目录等正文仍为中文；真实家庭试点、公网演示、原生 Windows 双击/签名、Android 真机、真实小电脑 Ollama 质量与法律审阅仍未完成。

## [0.0.56] - 2026-12-27

### 新增

- **家人领取口令防暴力尝试。** 每条领取链接独立记录失败次数：15 分钟内输错 5 次，该链接锁定 15 分钟。锁定期间返回 `RATE_LIMITED` / HTTP 429、`Retry-After` 响应头与零脚本 HTML 页面，不泄露持有人、继承人或资产；即使输入正确口令也会被拒绝。持有人在控制台更新或关闭口令会重置限速；失败审计增加 `locked=true|false`。限速为单进程内存状态（重启清零），不替代强身份认证。
- **JSON 备份一键导回。** 新增 `security.checkpoint.import` 命令（`POST /api/v1/checkpoints/import`，写权限、需解锁；70 命令 / 23 工具 / 93 schema / 21 错误码）。校验 Base64（上限 128 MB）、清单格式、大小/SHA-256、HMAC 认证标签、空库与 schema 版本一致后，保存为本地检查点并安排下次启动恢复，写 `backup.import` 审计。设置 → 安全与数据新增「导入 JSON 备份」文件选择、二次确认、无效包提示与既有的“等待重启生效”横幅；中英文案、mock 与 OpenAPI 已同步。
- **浏览器自动门禁与可复现 E2E。** `tools/visual/gate.py` 自动起隔离服务、初始化临时保险库并载入样例家庭，检查 15 个路由/视口组合、总览 WebGL ready/静止与拖拽帧差、3D 资源 HTTP 200、减少动效/无 WebGL 回退、备份导入与待恢复 API、口令限流（401×4→429、`Retry-After`、无内容泄露），已接入 `tools/verify.sh` 末尾。`tools/visual/responsive_056.py` 审计 16 路由 × 320/360/414/768/1024/1440 宽度与暗色抽查（105 项），含被裁切交互控件与顶栏重叠检查；`tools/visual/smtp_trigger.py` 用本地捕获 SMTP 服务验证真实发信链路。

### 变更

- 备份导入界面后的体积：入口 149.75/152 KB，SettingsView 23.88/47 KB，JS gzip 总 220.83/222 KB，CSS 45.32/47 KB，总 266.16/268 KB。契约 70 命令 / 23 工具 / 93 schema / 21 错误码；schema 仍 v22 / 34 表。

### 验证

- `./tools/verify.sh` 退出码 0：**250 Rust + 159 Web 测试（30 文件）**，并新增浏览器门禁 **PASS**（15 路由，WebGL 静止/拖拽帧差 6.048/7.597，减少动效与无 WebGL 回退，备份导入+待恢复，口令限流）。
- 多宽度审计：16 路由 × 6 宽度（320–1440）加暗色抽查共 **105/105 通过**：零横向溢出、零被裁切交互控件、零顶栏重叠、零控制台/页面错误；证据 `responsive-0.0.56-2026-12-27.json` 与 `docs/assets/screenshots/0.0.56/03-responsive-320-768.png`。
- 真实 SMTP + 触发链路 E2E PASS：演示触发写入 2 条通知；`notifications.send` 通过真实 SMTP 客户端向执行人邮箱发信，捕获邮件包含 `DIGILEGACY_PUBLIC_URL` 拼出的 `/family/<token>` 链接；仅有手机号的儿子一行以清晰“收件人不是有效邮箱地址”失败，而非伪造成功；签到前领取链接 200 且含持有人内容，`trigger.checkin` 将触发阶段重置为 0 且同一链接返回 404。证据 `smtp-trigger-0.0.56-2026-12-27.json`。
- 备份导入浏览器流程：无效 JSON 提示错误且不出现确认；有效导出备份出现确认卡，导入后提示“已导入备份…”，出现等待重启横幅，`pendingRestore` 跨重启保留；测试检查点在重启后恢复生效。截图 `01-import-backup-confirm.png`、`02-import-backup-scheduled.png`。
- 干净机安装演练 PASS 14/14 步（`install-0.0.56-2026-12-27.json`）：全新临时 HOME/前缀/数据目录解压 Linux 发布包、安装、启动、健康与指标、导出诊断、创建并校验检查点、卸载保留数据、重装读取保留数据库，最后清理数据目录。
- 最终 release 服务端检查：live smoke **24/24 PASS**、axe 0（`live-browser-0.0.56-2026-12-27.json`），口令流程 PASS（`passcode-0.0.56-2026-12-27.json`），浏览器门禁 PASS（`browser-gate-0.0.56-2026-12-27.json`），多宽度审计 105/105（`responsive-0.0.56-2026-12-27.json`）；链接巡检 18 个官方 URL：17 可达，1 个国家卫健委页面 HTTP 412（`procedure-links-0.0.56-2026-12-27.json`）。
- 三端包重建：Linux tar.gz（`217417f251125d0d19a481030dcc00336d34c0c8961aa5fad34b91593f1de929`，20,987,864 字节）、Windows 便携 zip（`3fb8298c92119637057ca3d5bd90878fee4a53359f5804b155409cdadba15274`，26,073,722 字节）、Android APK versionCode 56 / versionName 0.0.56（`f57fecf532e93722643d62eeaf57535aa203f7e29c0a05ea2c6a26a0e23fd9bb`，8,688,719 字节，v2/v3 签名通过；内嵌 arm64 server SHA-256 `93e36165d47cec5b75d753d9b2464d052452f1b2ae286914207b1ffe8b26fd3f` 与交叉编译产物一致，内嵌 `index.html` 与 `web/dist` 一致）。Windows 包在 Wine 实跑：health 0.0.56 / 70 契约 / schema 22 / 34 表；`security.init` 成功；live smoke **24/24 PASS**、axe 0（`windows056-wine-live-2026-12-27.json`）；口令流程 PASS（`windows056-wine-passcode-2026-12-27.json`）；检查点导出→导入返回 scheduled 且 pendingRestore 存在。Android 仍只做构建/签名/静态验证；原生 Windows 双击/SmartScreen/商业签名与 Android 真机安装仍未测。
- 静态 mock 演示站已重建到 0.0.56：`packages/digilegacy-demo-site.zip`（1.4 MB，107 个文件，含 `404.html` SPA 回退，纯 UI 演示数据）；当前环境未提供公网托管目标/授权，因此未部署。
- 口令限流浏览器/HTTP：连续 4 次错误 401，第 5 次 429 且 `Retry-After: 900`、无持有人内容；锁定期间正确口令仍 429；持有人在控制台更新口令后解除；Rust 应用层与服务端测试覆盖锁定过期与 429 HTML。

### 边界

- 口令限速为单进程内存状态：重启清零，不是分布式限流；6–12 位口令仍是软性二次确认，不是家属账号认证。
- 导入的 JSON 备份必须匹配当前 schema 且 SHA-256（以及存在时的 HMAC）校验通过；恢复仍需重启服务后生效。备份包含加密数据库，应按敏感数据保存；导入上限 128 MB。
- SMTP E2E 用本地明文捕获服务器验证 outbox 发信与链接链路，不代表第三方邮箱可达率；样例儿子只有手机号，outbox 的邮件行标记失败，不发短信。
- 多宽度审计在无 GPU 的 headless 浏览器运行；WebGL 帧差门禁用 SwiftShader 验证。真机 FPS 与原生 Windows/Android 验收仍未做。

## [0.0.55] - 2026-12-27

### 新增

- **真实 WebGL2 PBR 3D 交接箱。** 总览首屏由静态插画升级为真实 WebGL2 场景（`web/src/features/overview/handoffScene/`：`math.ts`、`geometry.ts`、`physics.ts`、`renderer.ts`、`HandoffScene.vue`）：Cook-Torrance GGX PBR 奶油陶瓷交接箱、暖铜绑带与锁扣、石板蓝提手/徽章/锁孔、悬挂纸签、铜钥匙与 5 张环绕文档卡，配 3 方向光、阴影、尘埃粒子与脉冲环。`web/public/textures/` 新增 15 张生成式 PBR 材质贴图（ceramic、slate、copper、sage、doc 各 albedo/normal/roughness）与 1 张 2048×1024 等距柱状清晨山峦全景，共 16 个 WebP（约 1.0 MB），用于反照率、法线细节与环境反射。确定性弹簧物理驱动拖拽惯性、指针视差、点击/空格脉冲、方向键、粒子斥力与卡片抖动。渲染器拆成独立懒加载 chunk；离屏或页面隐藏暂停动画，慢帧自动降低 DPR。Canvas 可聚焦，带 `role="img"` 与含真实资产/家人数的 aria-label；WebGL2 不可用或 `prefers-reduced-motion` 时回退到真实渲染静帧（`web/public/illustrations/hero-webgl-still.webp`）并带描述性 alt。
- **全站动态晨雾背景与弹簧透视插画。** `web/src/app/AmbientBackdrop.vue` 提供固定晨雾全景层、3 个呼吸光斑、随视口缩放的 Canvas 2D 尘埃连线（28/22/15 颗粒）与三条带流动光点的贝塞尔交接弧，带指针斥力与阻尼弹簧视差（`--px`/`--py`）。暗色有独立处理，减少动效时静态，打印隐藏，页面隐藏暂停。新增 `v-art-tilt` 指令（`web/src/shared/ui/artTilt.ts`）为 5 张 3D 插画加上跟随指针的弹簧透视倾斜，离开回正，忽略触屏与减少动效。
- **命令面板快捷入口与一键复制。** 命令面板新增「应急与查询」分组（`/quick-check`、`/first-day`、`/procedures`、`/policies`），支持按路由或译文过滤。办理路径新增「复制材料清单」按钮（标题、材料、去哪办、官方电话；「已复制」反馈；Clipboard API 失败时回退 textarea）。第一天路径新增「复制联系方式」（角色、电话、邮箱；「已复制联系方式」反馈）。两处 1.8 秒后恢复，卸载时清理定时器，中英文案齐全。

### 变更

- **为 3D 场景与背景重新校准体积预算。** 入口保持 152 KB（实测 148.22）；单路由 45→47 KB（FirstDayView 45.37；OverviewView 33.17；懒加载 renderer chunk 26.62/47）；JS gzip 总 207→222 KB（220.00）、CSS 44→47 KB（45.23）、总 gzip 251→268 KB（265.23）。贴图与回退静帧为静态资源，不计入 gzip 预算。
- 修复截图巡检发现的两个层叠回归：`.content` 建立高于固定背景层的层叠上下文；暗色覆盖移出 Vue scoped 样式（scoped 选择器曾命中 `<html>` 导致整页模糊）。英文顶栏隐藏紧凑本机状态标签，避免 “Settings” 与状态文字挤在一起。
- 不变更 API、契约、schema、CLI/MCP：仍为 69 命令 / 23 工具 / 91 schema / 21 错误码，schema v22 / 34 表。

### 验证

- `./tools/verify.sh` 退出码 0：**245 Rust + 159 Web 测试（30 文件）**，严格未使用检查干净，预算 OK。
- 真实 0.0.55 服务端 + Chromium：live smoke **24/24 路由 PASS**、axe 0；领取口令流程 PASS；全路由审计 **48/48 通过**（16 路由 × 亮色桌面 1440×1000、暗色桌面 1440×1000、手机 390×844，零横向溢出、零控制台/页面错误、零 5xx、暗色无 html filter、背景 live）。证据：`live-browser-0.0.55-2026-12-27.json`、`passcode-0.0.55-2026-12-27.json`、`ui-audit-0.0.55-2026-12-27.json`、`visual-0.0.55-2026-12-27.json`、`interaction-0.0.55-2026-12-27.json`；截图 `docs/assets/screenshots/0.0.55/`（11 张精选、4 张口令、3 张全路由缩略汇总）。
- WebGL 交互实测：状态 `ready`；静止帧差 5.132、拖拽帧差 8.083、点击脉冲帧差 16.080、键盘空格脉冲帧差 18.081；Canvas aria-label 含真实资产/家人数。背景帧差 0.408、指针视差 `--px=0.123`。插画悬停出现 `perspective(760px) rotateX(0.4deg) rotateY(-0.65deg)`，离开后回正接近零。减少动效与 `--disable-webgl` 均进入 `fallback`，静帧加载成功，提示/背景动画/插画倾斜关闭且零页面错误。
- 视觉回归基线刷新到 0.0.55 并复检：9/9 通过（overview-dark 0.050%，其余 0.000%）。
- 三端包重建：Linux tar.gz（`e23290da94d55cb730df9850f62b3714029746f1378bac28ed991ffe452d600c`，20,943,248 字节）、Windows 便携 zip（`a9530e41606ab1964ac8e09421e1d6040da2e29fb3986405202af6fbd6780099`，25,982,030 字节）、Android APK versionCode 55 / versionName 0.0.55（`4d94e6a5a6f8e04f8f024474703f70d087db84f03b4ca71d19722ae36fe419e9`，8,668,239 字节，v2/v3 签名通过；内嵌 arm64 server SHA-256 与交叉编译产物一致，内嵌 `index.html` 与 `web/dist` 一致，16 个贴图文件与回退静帧均已打包）。0.0.55 Windows 包在 Wine 实跑：`/api/v1/health` 返回 `version 0.0.55` / 69 契约 / schema 22 / 34 表；`security.init` 成功；Chromium live smoke **24/24 PASS**、axe 0（`windows055-wine-live-2026-12-27.json`）；领取口令浏览器流程 PASS（`windows055-wine-passcode-2026-12-27.json`）；3D 贴图、renderer chunk 与回退静帧均 HTTP 200。Android 仍只做构建/签名/静态验证（无设备或模拟器）；Wine 不代表原生 Windows 双击、SmartScreen 或代码签名。
- 交互检查：命令面板 17 行含 4 个快捷入口，搜索「体检」只剩 `/quick-check` 并成功跳转；办理路径复制按钮“复制材料清单→已复制→复位”，剪贴板含材料清单，进度 1/3 刷新保留并可清空；第一天复制按钮“复制联系方式→已复制联系方式”且剪贴板含联系人，今日 1/5 刷新保留并清除，`tel:` 链接存在；政策搜索「微信」20→5 行并打开微信公众号；资产添加菜单可打开；英文顶栏无挤压且分组标题为 `EMERGENCY & REFERENCE`；暗色无 html filter；手机抽屉无溢出、底部导航跳到 `/assets`；Agent 抽屉可见。

### 边界

- WebGL 场景需要支持 WebGL2 的浏览器/GPU；不可用或用户要求减少动效时，首屏为真实渲染的静态静帧，没有拖拽/脉冲交互。贴图与环境为生成式近似，不是实物扫描；3D 场景、粒子与背景只作视觉呈现，不构成真实资产或已办理证明。复制按钮使用浏览器剪贴板并提供本地回退，不持久化任何内容。懒加载渲染器会离屏/隐藏暂停并在慢帧降 DPR，但尚未在低端 Android 真机测 FPS；Android 仍只做构建/签名/静态验证。

## [0.0.54] - 2026-12-27

### 新增

- **图文并茂与 3D 视觉层。** `web/src/shared/icons/paths.ts` 新增 26 个共享内联线性图标（电话、邮箱、定位、文件夹、日历、路线、下载、钥匙、链接、钱包、房子、爱心、银行、楼宇、家人、消息、叶子、天平、清单、打印、星芒、下箭头、医院、箱子、图层、云）；`web/public/illustrations/` 新增 5 张 3D 风格 WebP 场景插画（合计约 100 KB：交接主视觉、政务大厅、第一天家庭、政策卡、交接信封）。总览首屏、办理路径引导条、第一天摘要、政策库概览、交付页说明条均已接入，悬停有轻微 3D 倾斜并遵守 `prefers-reduced-motion`。
- **官方办理路径变成可勾选的清单。** `/procedures` 增加“三步找到对的门”引导条（带 3D 图）、带图标的分类筛选，以及每张卡左侧的分类色块图标。展开后为纵向步骤轨道，每一步可勾选；进度按路径保存在本机（`digilegacy.procedureProgress.v1`），显示“x/y 已办”进度胶囊并可清空。规范化逻辑抽成 `web/src/features/procedures/progress.ts`，附 3 条单测。
- **第一天行动路径：今日清单可持久勾选，联系方式可直接拨打。** 场景卡改为带色调的图标块；摘要内嵌家庭 3D 图；联系人显示首字头像、图标行与真实 `tel:` 拨号链接；资产卡显示类型图标与图标化事实项。今日五步可按场景勾选，保存在 `digilegacy.firstDayProgress.v1`，显示“已完成 x/5”。
- **政策库更像索引，不再是一堵字墙。** 平台列表行增加 8 色首字色块；概览带入政策卡 3D 图；详情头部增加 50px 平台标识与 4 个带图标的信息砖（难度三格条、预计时间、分类、继承申请表）；所需材料改为文件胶囊，办理流程按换行拆成编号步骤。
- **交付页：一键生成全部 + 领取三段链路可见。** 五类交付物使用分色图标块与 HTML / 本机生成·可打印标签，顶部说明条加入交接信封 3D 图。新增“一键生成全部”按钮，按顺序生成五类交付物并跳过已成功的。家人领取区新增三段链路——触发链路 → 只读家人领取页 → 家人打开——并随已释放 / 触发已启用 / 口令已启用实时显示状态。

### 变更

- **为视觉层重新校准体积预算。** 入口上限保持 152 KB（实测 147.53）；单路由 44→45 KB（FirstDayView 44.17）；JS gzip 总 204→207（205.55）、CSS 42→44（43.52）、总 gzip 245→251（249.08）。5 张插画为静态资源，不计入 gzip 脚本/样式预算。
- 不变更 API、契约、schema、CLI/MCP：仍为 69 命令 / 23 工具 / 91 schema / 21 错误码，schema v22 / 34 表。

### 验证

- 预算修正后 `./tools/verify.sh` 退出码 0：**245 Rust + 152 Web 测试（28 文件）**，严格未使用检查通过，预算 OK。
- 真实 0.0.54 服务端 + Chromium：1440×1000 与 390×844 下五个页面 3D 图均加载成功、0 横向溢出、0 控制台/页面错误；live smoke **24/24 路由 PASS**、axe 0 违规；领取口令流程 PASS。证据：`visual-0.0.54-2026-12-27.json`、`interaction-0.0.54-2026-12-27.json`、`live-browser-0.0.54-2026-12-27.json`、`passcode-0.0.54-2026-12-27.json`；截图 `docs/assets/screenshots/0.0.54/`。
- 交互实测：勾选办理步骤 →“1/3 已办”，刷新保留，可清空；第一天今日清单 →“已完成 1/5”，刷新保留，`tel:13800000001` 存在；政策库 21 个平台色块 / 4 个详情信息砖 / 1 个难度条；交付链路 3 段，“一键生成全部”在 1 秒内产出 **5 个可下载文件**。
- 视觉回归基线刷新为 0.0.54，9/9 图通过（最大差异 0.002%，overview-dark；其余 0.000%）。
- 三端包重建：Linux tar.gz（`0ebb0e7ce3fdc3248a07fef68d638cb1953ac9bc23e7918291b694346bded135`，19 MB）、Windows 便携 zip（`40670b19f3c1c12c37ce1079e52b5bf8f67aa5815000c68fb4da28858c82bcc0`，24 MB）、Android APK versionCode 54（`bbd525b1f28413bf1784e1a94f83c16159483775552188664741fe2cc681d1a8`，7.3 MB，v2/v3 签名通过）。Windows 0.0.54 exe 在 Wine 12 中实跑：health 0.0.54 / 69 契约 / schema 22 / 34 表，live smoke 24/24、axe 0、口令流程 PASS（`windows054-wine-live-2026-12-27.json`、`windows054-wine-passcode-2026-12-27.json`）。Android 仍只做构建/签名/静态验证（当前环境无设备或模拟器）；Wine 不代表原生 Windows 双击、SmartScreen 或代码签名。

### 边界

- 本地勾选仅是本机浏览器里的便利记录，不写入保险库、不进审计链，也不构成已办理的法律证明。插画为生成的 3D 风格视觉图，不是真实政务系统或平台页面截图。

## [0.0.53] - 2026-12-27

### 变更

- **展示减负——字少一半，信息不丢。** `ProceduresView` 改为一次只展开一张的手风琴（首卡默认展开，14 条路径均可收起，打印时强制展开全部）；`/procedures` 在 1440×1000 下从 8,254px / 7,834 字降到 2,669px / 1,956 字。`FirstDayView` 将“人还在世”提示只显示一次，政策溯源折叠进 `<details>`，每条手续的步骤/材料/来源折叠进“办理步骤与材料”；`/first-day` 从 4,844px / 2,808 字降到 3,505px / 1,471 字。`PoliciesView` 每次加载 20 条（加载更多每次 20 条）、自动选中首条、列表限制在 72vh 滚动区；`/policies` 从 10,203px / 2,567 字降到 1,942px / 1,048 字。`HandoffSection` 把长段落换成三枚规则胶囊，隐私/链接规则折叠进详情；交付页从 2,320px / 1,056 字降到 2,263px / 943 字。手机 390px 12 个路由仍为 0 横向溢出、0 页面/控制台错误。
- **全仓代码审计——无消费者的旧代码全部清掉。** 删除 `core/store/src/legacy_import.rs`（594 行，旧 v5 备份导入，应用/CLI/HTTP/Web 均无调用方，只有自身测试）及其模块/导出接线；删除无引用 Rust API：`PlatformError::with_details`、`Permission::allowed_on_mcp`、`Permission::allowed_for_agent`、`Application::runs_plan`、`Usage::total_tokens`、`plan_usage`、`policy::find_by_name`。删除未引用组件 `web/src/shared/ui/MetricCard.vue`、清理 Assets/Overview/QuickCheck/Harness/FirstDay 的未用导入与计算值、每语言删除 72 个无引用 i18n key、删除未用导出 `FIRST_DAY_SCENARIOS`。`vue-tsc --noEmit --noUnusedLocals --noUnusedParameters` 严格检查零告警。
- **旧兼容路由彻底退场。** 删除 `/settings/{workspace,appearance,about,data,audit}` 五条 redirect 与 `/automation/{tools,approvals}` 两条别名；这些路径现在统一落入 `not-found`。设置路由只接受 `connections|security|harness`；自动化深链统一为 `/automation?tab=tools|approvals`。路由测试改为断言 7 条退役路径均为 `not-found`。ADR-0004、VERIFICATION 与 WP-12 文档同步说明新构建不再导入旧桌面端备份。

### 验证

- `./tools/verify.sh` exit 0：**245 Rust + 149 Web 测试（27 文件）**；契约不变 69 命令 / 23 工具 / 91 schema / 21 错误码；schema v22 / 34 表。预算：入口 143.82/152 KB、JS gzip 200.66/204 KB、CSS gzip 41.34/42 KB、总 gzip 242.00/245 KB。
- 视觉回归基线刷新为 0.0.53，9/9 图 0.000% 差异（`tools/visual/baseline/`）。
- 真实 0.0.53 服务端 + Chromium：24/24 路由 PASS、axe WCAG A/AA 0 违规、家人领取口令流程 PASS；证据 `docs/operations/measurements/live-browser-0.0.53-2026-12-27.json`、`passcode-0.0.53-2026-12-27.json`、`declutter-0.0.53-2026-12-27.json`；截图 `docs/assets/screenshots/0.0.53/`。
- 0.0.53 三端包重建：Linux tar.gz（`056e88416e72b0a8d72997b77b8f869ebe90dc8c02c8ee595c271cd571cac6e7`，19 MB）、Windows 便携 zip（`9d38d7c82f839922ba60991916c8fe5cc9c28eede4124302cdde0712fcee3a9b`，24 MB）、Android APK versionCode 53（`be7ec1f2bab8f019b6af32d80fc5f67a62c3203b746c2f12a4170910ed4da09c`，7.2 MB，v2/v3 签名通过）。Windows 0.0.53 exe 在 Wine 12.0-rc2 运行：health 0.0.53 / 69 契约 / schema 22 / 34 表，真实 Chromium 冒烟 24/24 PASS、axe 0，领取口令流程 PASS（`windows053-wine-live-2026-12-27.json`、`windows053-wine-passcode-2026-12-27.json`）。Android 仍为构建/签名/静态校验，本环境无真机或模拟器可安装实测；Windows 原生双击、SmartScreen 与商业代码签名仍未覆盖。


## [0.0.52] - 2026-12-27

### 新增

- **可选的家人领取口令。** 交付页的家人领取区可以设置、更新或关闭 6–12 位数字口令。开启后，打开家人领取链接只会看到零脚本的 HTML 口令表单，不返回任何家人或资产信息；输入正确口令后才渲染正常的零脚本领取页。口令以加盐 SHA-256 摘要保存在 `app_settings`（不存明文、不写日志），对已签发和之后签发的链接立即生效，schema v22 / 34 表不变。
- **新契约命令 `deliver.handoff.passcode`**（`POST /api/v1/handoff/passcode`，需写令牌 + 保险库解锁 + 审计，需人审，不暴露给 MCP/Agent）。`deliver.handoff.list` 新增 `passcodeEnabled`。契约数量变为 69 命令 / 23 工具 / 91 schema / 21 错误码。
- **领取口径页加固。** 口令页使用纯 HTML `POST` 表单提交到同一链接，保持 no-store/no-referrer/noindex，并把家人页 CSP 从 `form-action 'none'` 收紧为 `form-action 'self'`。失败尝试写 `handoff.passcode_failed` 审计，不记录口令。交付页隐私说明与中英文文案同步更新。
- **视觉回归基线刷新。** `tools/visual/baseline/` 更新为 0.0.51 现代克制版界面；`tools/visual/regress.py` 在 mock 模式设置跳过首次设置标志，让 9 张基线真正覆盖页面而不是首次设置弹层，9/9 检查 0.000% 差异通过。

### 验证

- `./tools/verify.sh` 退出码 0：**248 Rust + 151 Web 测试（27 文件）**；预算 OK — 入口 151.03/152 KB，JS gzip 202.34/204 KB，CSS gzip 40.83/42 KB，总 gzip 243.17/245 KB。
- 真实 0.0.52 服务端 + Chromium（`tools/visual/passcode_052.py`）：客户端拦截非法 123；保存 246810；GET 家人链接 → 401 口令页，0 个 `<script>`，不泄露林建国或继承人邮箱；错误 000000 → “口令不正确”；246810 → 完整家人领取页；390px 口令页与交付页口令卡 0 溢出；关闭口令后恢复 200 直达。证据 `docs/operations/measurements/passcode-0.0.52-2026-12-27.json`，截图 `docs/assets/screenshots/0.0.52/`。
- 真实生产包浏览器冒烟：**24/24 路由 PASS**，axe WCAG A/AA/2.2 AA 0 违规（`docs/operations/measurements/live-browser-0.0.52-2026-12-27.json`）。
- 视觉回归：9/9 张基线 0.000% 差异通过。
- 重建 0.0.52 三端包：Linux tar.gz（`e9e22086bc2494fba11bc3b274184278f6b5b53a820fe50ba5d716b9f7f09d2c`）、Windows 便携 zip（`a96d04dbbd21d1d34738b1c25476793cf813fd783a83c3b8b8b9eb4fe19273bb`）、Android APK versionCode 52（`70d2cda220422c669513d30f7252fada7381d30bb471b0eb610fcc049513147b`）。Windows 0.0.52 exe 在 Wine 12.0-rc2 真实运行：health 0.0.52 / 69 契约 / schema 22 / 34 表，`security.init` 成功，Chromium 冒烟 24/24 PASS、axe 0，领取口令完整浏览器流程 PASS（`windows052-wine-live-2026-12-27.json`、`windows052-wine-passcode-2026-12-27.json`）；本轮 Wine 12 下未复验 CLI/MCP 控制台输出。Android APK v2/v3 签名通过，内嵌 `index-V7csGEDP.js` / `index-IjOyq6vc.css` 与重编 arm64 服务端。

### 边界

- 领取口令是“二次确认”的软门槛（例如防止链接被随手转发），没有按链接的失败锁定/限速，不替代平台官方身份核验，也不是家属账号体系；请让口令与链接分开渠道传递。

## [0.0.51] - 2026-12-26

### 变更

- **「清楚的交接」现代克制版界面改版。** 去掉上一版的旧纸档案感（暖纸底、墨绿宽侧栏、宋体标题），也去掉被否决的热闹方案，改成安静可信的当代产品视觉：雾白画布 `#F2F4F1`、纸白卡片、唯一主色深石板蓝 `#24415F`、低饱和鼠尾草/赭石/锈红状态色、思源黑体 800/700/600/400 字重层级、10px 按钮、16px 卡片、1px 细线。亮/暗两套主题全部 15 组语义配色保持 WCAG AA 以上（`tokens.css`，30 条对比度测试）。
- **新导航壳层。** 移除 248px 深色侧栏：桌面改为 70px 顶栏（品牌标、`总览 / 资产 / 交接 / 交付 / 设置` 下划线标签、本机已解锁提示、搜索命令、Agent、主题、语言、锁定、设置）；平板/手机用白色滑出抽屉，手机底部固定 4 项导航；焦点陷阱/焦点归还、背景 inert、模态语义全部保留。
- **总览重做。** 两栏 Hero（“把数字生活，交到家人手里。”）+ 交接健康分状态卡（`.ring-copy` 大数字、等级标签、四段进度）；细线四步面板；「接下来」行动面板；交接包与离线兜底卡；AI 交接体检发现卡（内联审批）；底部 2×2 状态卡（资产构成、家人领取准备、家人演练、最近活动）。演示模式、81→89 审批、2 分钟体检/第一天路径/官方路径入口全部保留。
- **资产页重做为清晰表格。** 页头显示登记估值（样例家庭 ¥186,100）；家底构成卡保留可点选类型筛选；搜索/状态/类型筛选；桌面六列表格（资产、平台+官方入口、交给谁、凭证放在哪、登记估值、下一步），未指定受益人行用浅赭底高亮并提供“去指定 →”；右侧受益人完整度（`6 / 6`）、缺口、常用凭证位置与离线交接包入口。≤860px 自动变堆叠卡片；320/390/768/1440 无横向溢出。
- **共享组件与其余页面统一。** `AppButton`、`PageHeader`、`SectionCard`、`StatusPill`、`MetricCard`、`AssetTabs` 与自动化标签页统一圆角/字阶/配色；交接规划、交付、2 分钟体检、第一天路径、官方路径、政策库、自动化、设置、资产详情、首次设置与锁屏继承新 token（无衬线标题、纸白卡片、石板蓝按钮）。
- **服务端渲染的家人领取页与提示页同步换色**（`#F2F4F1` 画布、`#FFFFFF` 卡片、`#24415F` 主色、无衬线标题、8px 标签），仍保持零脚本、可打印、原 CSP 与缓存头。
- 导航文案对齐新布局（`总览`、`交接`、`交接规划`、`交付`、`设置`），补齐 Hero、交接包、资产表格与侧栏的中英文 key。不改 API、契约、schema、CLI/MCP：仍为 68 命令 / 23 工具 / 89 schema / 21 错误码，schema v22 / 34 表。

### 验证

- `./tools/verify.sh` 退出码 0：**245 Rust + 150 Web 测试（27 文件）**，fmt/clippy/typecheck/build 通过；预算 OK — 入口 148.87/150 KB，JS gzip 201.22/203 KB，CSS gzip 40.67/42 KB，总 gzip 241.89/244 KB。
- 真实 Chromium 连接真实 0.0.51 服务端 + 样例家庭（`tools/visual/redesign_051.py`）：总览 81 分 → Agent 审批 → 89 分（剩 2 个发现）；资产表 6 行、合计 ¥186,100、1 行待指定高亮；44 项响应式检查（11 路由 × 320/390/768/1440）**0 横向溢出**；手机底部导航 4 项与抽屉 4 组正常；暗色主题 0 溢出；0 控制台/页面错误。证据 `docs/operations/measurements/redesign-0.0.51-2026-12-26.json`。
- 真实服务端渲染家人领取页：HTTP 200、**0 个 `<script>` 标签**、新配色存在、旧纸配色/宋体已移除；桌面与 390px 截图在 `docs/assets/screenshots/0.0.51/06-family-handoff-desktop.png`、`07-family-handoff-mobile.png`。
- 真实生产包 live smoke：**24/24 路由 PASS**，axe WCAG A/AA 0 违规（`docs/operations/measurements/live-browser-0.0.51-2026-12-26.json`）。
- 截图 12 张在 `docs/assets/screenshots/0.0.51/`：桌面总览/整页、AI 审批、资产桌面/整页、家人领取页桌面/手机、手机总览/抽屉/资产/整页、暗色总览。
- 重建 0.0.51 三端包：Linux tar.gz（`17334956038a180cc70e36984c3c5bf1e1287751d286f586fa99f61c6a8b110e`）、Windows 便携 zip（`5affbf89d37f5c689ffd9dc87e40936756c7feb439228c8bd6ed3bc6830dec42`）、Android APK（versionCode 51，`12f0b6490ecd70d860e2fabf0d45285301551275d6c9e6f8cc8c505ac41b65ef`）；各自 `.sha256` 一致。
- Windows 便携包在 Wine 8 复验：`digilegacy-server.exe` 0.0.51 `/api/v1/health` → 68 契约 / schema 22 / 34 表；`security.init` 成功；Chromium 冒烟 24/24 PASS（`docs/operations/measurements/windows051-wine-live-2026-12-26.json`）；`digilegacy-cli.exe health` → `ok · schema 22 · 34 tables`；`digilegacy-mcp.exe initialize` → `digilegacy-mcp 0.0.51`。
- Android APK 0.0.51：v2/v3 签名校验通过，内嵌最终 Web 产物 `index-DDcx1La2.js` / `index-IjOyq6vc.css` 与重新编译的 arm64 `libdigilegacy_server.so`。

### 边界

- 0.0.51 是界面/体验版本，不新增后端能力、契约、schema 或平台接入；原有 bearer 链接、本机兜底、离线包边界不变。
- Android APK 0.0.51 已构建/签名/静态校验；当前环境无真机/模拟器（无 `/dev/kvm`）未实测。Windows exe 未商业签名，原生 Windows 10/11 双击与 SmartScreen 仍需手动验收。
- 真实家庭试点（3–5 组）与人工屏幕阅读器走查仍未开展。

## [0.0.50] - 2026-12-26

### 新增

- **控制台首次设置保险库（Windows / Android / Web）。** 新契约命令 `security.init`（`POST /api/v1/security/init`，`write` 权限、必须携带本机写令牌，只在保险库未初始化时可成功，不向 MCP/Agent 开放）。新装首次打开显示全屏「首次设置保险库」：输入两次主密码（至少 8 位）→ 显示只出现一次的恢复码（可复制/下载文本）→ 勾选“已离线保存”→ 完成进入控制台；可跳过，之后在「设置 → 安全与数据」补设。本地 CLI `digilegacy security init` 仍保留。Android 离线模式不再需要电脑或 CLI；重启后显示既有锁屏（主密码或恢复码解锁）。
- **家人领取链接有期限。** 新链接首次签发 90 天内有效；首次成功打开后，30 天无访问自动失效，每次访问刷新 `last_used_at` 并顺延；签到或手动撤销立即关闭全部链接。schema 不变（仍 v22 / 34 表）。`deliverables.handoff` 为每条链接返回 `expiresAt`，交付页显示“有效期至 …”。
- **本机模式警示与一键离线兜底。** 未配置 `DIGILEGACY_PUBLIC_URL` 时，交付页「家人领取页」直接提示“这台电脑关机或离线时，家人打不开领取页”，并提供「下载离线交接包」按钮，生成并下载单文件 HTML 交接包（18 KB、零脚本、可打印）。就绪清单四项保留。
- **主屏幕 Web App 元数据。** 新增 `manifest.webmanifest`、192/512 PNG 图标、`icon.svg`、`apple-touch-icon` 与 Apple/Android 主屏幕 meta，iPhone Safari 与 Android 浏览器可“添加到主屏幕”（Web App 需连接运行中的服务；离线兜底仍是零脚本交接包 HTML）。
- **常驻部署指南。** `RUNBOOK` 中英文新增「常驻守护模式」：用 systemd/进程守护 + 持久数据目录、仅监听回环并由 TLS 反代、设置 `DIGILEGACY_PUBLIC_URL`、配置并测试 SMTP/飞书/企业微信/Webhook、启用 DMS 与签到、用蜂窝网络实测领取链接、保留纸质/加密 U 盘离线包。

### 变更

- 版本 0.0.50；契约 68 命令 / 23 工具 / 89 schema / 21 错误码；schema v22 / 34 表不变。
- 为真实首次设置功能调整预算：入口 134→142 KB，JS gzip 193→202 KB，CSS gzip 38→40 KB，总 gzip 231→237 KB（记录于 `tools/bench/budgets.json`）。当前构建：入口 140.62/142、JS 197.48/202、CSS 38.57/40、总 236.05/237。
- `platforms/android/AndroidManifest.xml` 与 `tools/package/build_android.sh` 升到 versionCode 50 / versionName 0.0.50。
- 安全文档移除“首次设置只走 CLI”的旧限制，写明写令牌鉴权的首次设置与领取链接过期/撤销模型；DESKTOP-ANDROID 指南补首次设置保险库步骤。

### 验证

- `./tools/verify.sh` 退出码 0：**245 Rust + 150 Web 测试**，fmt/clippy/typecheck/build 通过；预算 OK（见上）。
- 真实 Chromium（390px）首次设置端到端：新库显示「首次设置保险库」→ 两次密码不一致不发请求 → 提交创建保险库 → 恢复码格式 `XXXX-XXXX-XXXX-XXXX-XXXX-XXXX` → 未勾选离线保存时完成按钮禁用 → 完成后进入控制台 → API 锁定并刷新显示锁屏 → 错密码提示「主密码不正确」→ 主密码解锁；0 页面错误；320/390/1280 首次设置横向溢出为 0（证据 `docs/operations/measurements/real-use-0.0.50-2026-12-26.json`，截图 `docs/assets/screenshots/0.0.50/`）。
- HTTP 鉴权/一次性实测：无令牌 → 401 `AUTH_REQUIRED`；短密码 → `INVALID_ARGS`；合法 → `configured: true`、`locked: false`、返回恢复码；二次初始化 → `CONFLICT`。
- 领取链接过期实测：样例触发的新链接 HTTP 200 且含持有人内容；把链接时间改为久远值后同一链接返回 404 且包含“过期”。单测覆盖 90 天首次窗口、30 天活跃窗口、近期访问保持有效。
- 交付 UI 端到端（Chromium，390px）：本机模式警示可见，离线包按钮生成并下载 `digilegacy-handoff-*.html`（18,414 字节、合法 HTML），返回链接 `expiresAt`；截图 `05-local-fallback-offline-390.png`。
- 重建 0.0.50 包：Linux tar.gz、Windows 便携 zip（真实 `x86_64-pc-windows-gnu` exe）、Android APK（versionCode 50、内嵌真实 arm64 服务端、v2/v3 签名、含 `platform-guides.json` 与 manifest/图标）。哈希见各 `.sha256`；Windows 0.0.50 exe 在 Wine 8 重跑：health 返回 0.0.50 / 68 契约 / schema 22 / 34 表；无令牌 `POST /api/v1/security/init` 返回 `AUTH_REQUIRED`，带令牌成功创建保险库并返回恢复码；Chromium 24/24 PASS（`windows050-wine-live-2026-12-26.json`）；带保险库口令的 CLI health 输出 `ok · schema 22 · 34 tables`；MCP initialize 返回 `digilegacy-mcp 0.0.50`。

### 边界

- 家人领取页仍是只读 bearer 链接：过期 + 撤销降低暴露，但没有家属账号或第二因子（访问码/2FA）。
- 本机/便携包在电脑/手机关机时仍无法提供领取页；自动释放需按 RUNBOOK 常驻部署。应用已明确警示并提供离线包，但不会替用户托管服务器。
- Android APK 0.0.50 已构建/签名/静态校验，当前环境无真机/模拟器（无 `/dev/kvm`）未实测。iOS 为 Safari 主屏幕 Web App，不是原生 iOS 应用；macOS 原生包仍未提供。
- Windows exe 未商业代码签名；0.0.50 已在 Wine 8 运行，原生 Windows 10/11 双击与 SmartScreen 仍需手动验收。真实家庭试点仍未开展。

## [0.0.49] - 2026-12-26

### 新增

- **资产平台官方入口与授权边界。** 资产卡片在识别到平台后显示「官方入口」小按钮；资产详情新增官方入口面板：直达平台官网、到官方平台做什么、以及可展开的边界说明（为什么不能一键自动读余额/聊天记录/存单）。资产编辑时输入已知平台会提示官方入口；`/assets/discover` 每张建议卡也有独立官方入口且不影响勾选。首批收录 7 个高频平台（微信、支付宝、中国银行、iCloud、阿里云、国家社会保险公共服务平台、腾讯QQ邮箱），使用最小别名匹配；`微信 / 支付宝 / 运营商` 这类混合值故意不跳任意一个平台。链接在新窗口打开（`rel="noopener noreferrer"`），Android WebView 增加多窗口处理，把 `target="_blank"` 官方链接交给系统浏览器。入口步骤与面板文案从同源 `/platform-guides.json` 加载，JS chunk 仅 1.57 KB gzip。`platformLinks.test.ts` 新增 4 条测试。
- **不代登录、不抓取。** 微信/支付宝开放平台授权通常只返回用户标识/昵称/头像，不提供钱包、账单、聊天记录或存单；银行、运营商、社保没有面向个人开发者的通用资产查询 API。本系统不收集平台密码、验证码或 Cookie；用户在官方平台核对/导出后，可把官方导出文件加密上传到「凭证附件」。
- **320–1440px 全站响应式溢出修复。** ≤520px 隐藏顶栏重复面包屑（此前被挤成几像素）；`/procedures` 说明计数换行；`/automation/runs/new` 表单移除固定宽度溢出；`/settings` 栅格改为 `minmax(0,1fr)`；资产「添加」下拉在手机上改为左对齐；运行详情 JSON/步骤卡自动换行并约束宽度；工具目录工具栏与卡片重排；资产卡片栅格与超长名称/平台约束；安全页“最近备份”时间戳可换行；全局标题与正文增加 `overflow-wrap:anywhere`。
- **0.0.49 响应式证据：** 112 个路由×宽度检查（16 路由 × 7 宽度）、234 个交互状态（抽屉、编辑器、向导步骤、场景、筛选、表单、生成预览、运行详情）、40 个补充状态（政策详情、5 种交付物预览、检查点列表、设置表单）和 12 个超长内容检查全部零页面溢出、零离屏/截断元素；家人领取页在 320/390/1280px 无页面溢出（6 列联系人表在 `.table-wrap` 内横向滚动）。证据：`docs/operations/measurements/responsive-platform-0.0.49-2026-12-26.json`。

### 变更

- 版本 0.0.49；契约不变（67 命令 / 23 工具 / 87 schema / 21 错误码）；schema v22 / 34 表不变。
- 为真实平台入口功能调整预算：JS gzip 总计 190→193 KB、总 gzip 228→231 KB（懒加载 `platformLinks` 1.57 KB + 资产详情面板；步骤/文案放 5.5 KB 同源 JSON）。当前：入口 133.83/134 KB、vendor 101.83/130 KB、最大路由 41.33/44 KB（FirstDayView）、JS gzip 192.41/193 KB、CSS 37.68/38 KB、总 230.08/231 KB。
- `platforms/android/AndroidManifest.xml` 与 `tools/package/build_android.sh` 升到 versionCode 49 / versionName 0.0.49；`MainActivity` 新增 `onCreateWindow` 将官方平台链接交给系统浏览器。

### 验证

- `./tools/verify.sh` 退出码 0：**242 Rust + 147 Web 测试**（27 个 Web 文件，新增 `platformLinks.test.ts` 4 条通过），fmt/clippy/typecheck/build 通过；预算 OK。
- 真实 Chromium 在 320/360/390/414/768/1280/1440px 对构建后的 0.0.49 控制台做响应式审计：112 路由 + 234 交互状态 + 40 补充状态 + 12 超长内容全部通过；平台入口端到端验证：点卡片主体进入详情、点「官方入口」开外部弹窗且当前页不跳转、目录页点官方入口不改变勾选、详情展开边界说明、附件锚点滚动到加密凭证附件区。
- 重新构建 0.0.49 Linux 包、Windows 便携包（真实 `x86_64-pc-windows-gnu` exe）和 Android APK（arm64-v8a、内嵌真实 arm64 服务端、versionCode 49 / versionName 0.0.49、v2/v3 签名、仅 `INTERNET` 权限、内含 `platform-guides.json`）。哈希见各 `.sha256` 文件。
- **Windows 0.0.49 真实执行：** 解压后的 0.0.49 `digilegacy-server.exe` 在 Wine 8 中运行，`/api/v1/health` 返回 `version 0.0.49` / schema 22 / 34 表 / 67 契约；真实 Chromium 冒烟 **24/24 PASS**（`docs/operations/measurements/windows049-wine-live-2026-12-26.json`）；`digilegacy-cli.exe health` 输出 `ok · schema 22 · 34 tables`；`digilegacy-mcp.exe` 对 `initialize` 返回 serverInfo `digilegacy-mcp` 版本 `0.0.49`（Wine 缺 `bcryptprimitives.dll`，仅在测试目录临时放 shim，不随包分发）。

### 边界

- 平台自动取数有意不做：这些消费级平台的官方 OAuth 只返回身份信息，银行/运营商/社保没有个人资产接口；资产金额、凭证位置仍由用户确认后填写，官方入口只是减少查入口的麻烦，不替代官方授权。
- Android APK 已重建并通过静态校验，但当前环境仍无真机/模拟器（无 `/dev/kvm`）；外部浏览器跳转与内嵌服务端仍需真机过一遍。
- Windows exe 未做商业代码签名；0.0.49 已在 Wine 8 真实执行，但仍需在原生 Windows 10/11 上手动验证双击、默认浏览器打开与 SmartScreen；macOS 原生包仍未提供。

## [0.0.48] - 2026-12-26

### 新增

- **真实 Windows 便携包。** `packages/digilegacy-0.0.48-windows-x86_64.zip` 包含交叉编译的真实 `digilegacy-server.exe`、`digilegacy-cli.exe`、`digilegacy-mcp.exe`（PE32+ x86_64，不捆绑 MinGW 运行库，只依赖 Windows 系统 DLL/UCRT）、完整 Web 控制台、内容库、运维文档，以及 `Start-DigiLegacy.cmd` / `Stop-DigiLegacy.cmd` 和 PowerShell 脚本。启动器把数据放在 `%LOCALAPPDATA%\DigiLegacy`（可用 `DIGILEGACY_HOME` 覆盖），首次生成随机写令牌存入 `etc\config.json`，默认绑定 `127.0.0.1:8787`（占用则顺延到 8810），启动真实服务、轮询 `/api/v1/health`，就绪后用默认浏览器打开 `http://127.0.0.1:<port>/#token=<token>`。`tools/package/build_windows.sh` 可重新生成 zip 与 SHA-256。
- **真实 Android APK（内嵌服务端）。** `packages/digilegacy-0.0.48-android-arm64.apk`（7.1 MB，`com.badhope.digilegacy`，versionCode 48，minSdk 24，targetSdk 34，arm64-v8a，本地密钥 v2/v3 签名且密钥不入库）打包真实 arm64 `libdigilegacy_server.so` 与 Web 控制台。`MainActivity` 是零第三方依赖的 Java 外壳：**本机模式**在随机回环端口启动内嵌服务并生成随机写令牌，用 WebView 打开真实控制台；**服务器模式**连接 Windows/Linux 局域网或 HTTPS 服务；可直接打开家人领取链接（`/family/<token>` 或完整 URL）；下载文件保存到 `下载/DigiLegacy/`；返回键先走 WebView 历史；外部链接用系统浏览器打开。只申请 `INTERNET` 权限。源码在 `platforms/android/`，构建脚本 `tools/package/build_android.sh`。
- **Web → Android 下载桥。** 新增 `web/src/platform/download.ts`：存在 `window.DigiLegacyAndroid.saveBase64(name, mime, base64)` 时优先走 Android 桥，否则回退到浏览器普通 anchor 下载。第一天行动单、2 分钟体检应急行动卡/完整离线包、JSON 备份和资产附件统一走 `saveBlob` / `saveText`，Android WebView 能拿到真实文件字节。`web/src/platform/download.test.ts` 新增 3 条单元测试。
- **运维文档。** 新增 `docs/operations/DESKTOP-ANDROID.md`，写清 Windows/Android 使用方式、安全边界、启动器行为与构建命令。

### 变更

- 版本 0.0.48；契约不变（67 命令 / 23 工具 / 87 schema / 21 错误码）；schema v22 / 34 表不变。
- 体积预算仍在限额内：JS gzip 189.65/190 KB、CSS gzip 36.37/38 KB、总计 226.03/228 KB（新增懒加载 `download` chunk）。

### 验证

- `./tools/verify.sh` 退出码 0：**242 Rust + 143 Web 测试**（26 个 Web 文件，新增 `download.test.ts` 3 条通过），fmt/clippy/typecheck/build 通过；预算 OK — 入口 133.79/134 KB、vendor 101.83/130 KB、最大路由 41.33/44 KB（FirstDayView）、JS gzip 189.65/190 KB、CSS 36.37/38 KB、总计 226.03/228 KB。
- **Android 构建产物：** `build_android.sh` 退出码 0；`aapt2 dump badging` 确认包名 `com.badhope.digilegacy`、versionCode 48 / versionName 0.0.48、minSdk 24、targetSdk 34、仅 `INTERNET` 权限、native-code `arm64-v8a`；`apksigner verify` 通过 v2/v3；APK 内含 `classes.dex`（35 KB）、`lib/arm64-v8a/libdigilegacy_server.so`（ELF AArch64 PIE，19 MB，解释器 `/system/bin/linker64`，仅依赖 `libdl/liblog/libm/libc`）、Web 入口与资源、含 `DigiLegacyAndroid` 桥的 chunk；摘要见 `packages/digilegacy-0.0.48-android-arm64.apk.sha256`。
- **Windows 真实执行（Wine 8.0.2，不是重写 mock）：** 实际 `.exe` 与构建出的 Web 控制台一起运行：`digilegacy-server.exe` 的 `/api/v1/health` 返回 `version 0.0.48`、schema 22、34 表、67 契约；真实 Chromium 冒烟 **24/24 PASS**（`docs/operations/measurements/windows-wine-live-0.0.48-2026-12-26.json`）；真实 2 分钟体检写库流程 PASS、无控制台错误（`docs/operations/measurements/windows-wine-quick-check-0.0.48-2026-12-26.json`）；`digilegacy-cli.exe health` 输出 `ok · schema 22 · 34 tables`；`digilegacy-mcp.exe` 对 JSON-RPC `initialize` 返回 serverInfo `digilegacy-mcp` 版本 `0.0.48`。PowerShell 启动器已通过 pwsh 7 语法检查，并用同一套环境变量契约完成过启动/健康检查/停止逻辑测试；本次 Linux 环境未执行 Windows 原生双击路径（见边界）。
- **Android 静态验证：** APK 已构建并签名；当前环境没有 Android 设备/模拟器（无 `/dev/kvm`），不声称已完成真机安装、启动与 WebView 保存文件验证。

### 边界

- Android APK 仅 arm64-v8a，使用本地密钥签名；当前环境未在真机或模拟器安装，所以内嵌服务启动与 WebView 桥由构建产物、单元测试和主机侧等价验证支撑，不是设备实测。上架应用商店仍需自有正式签名密钥。
- Windows 可执行文件未做商业代码签名（SmartScreen 可能提示），面向 Windows 10/11 x64（UCRT），本次在 Wine 8 中真实执行而非原生 Windows 桌面；原生 `.cmd`/PowerShell 双击、Windows Defender 与默认浏览器打开行为仍需在一台真实 Windows 电脑上手动过一遍。
- Windows 默认仍只监听回环地址；公网家人领取链接仍需 HTTPS 反向代理并配置 `publicUrl`。
- 桌面与 Android 包不含统计或广告 SDK；不配置服务器/公网地址时数据只在本机。

## [0.0.47] - 2026-12-26

### 新增

- **生前应急 / 身后继承彻底分开。** `/procedures` 从 8 条扩到 **14 条官方路径**，每张卡新增 `lifecycle`（`alive` 生前应急 / `after_death` 身后继承）与 `nextReviewAt`（2027-03-26）。新增 6 条生前路径：住院时银行存款与存单（`bank-deposit-alive`）、住院医保结算与亲情账户（`medical-insurance-alive`）、潮州公积金大病提取（`housing-fund-illness`）、手机号挂失补卡保号（`mobile-carrier-alive`）、微信/支付宝账号安全与挂失（`wechat-alipay-alive`）、银行卡/支付账户挂失（`bank-card-alive`）；8 条身后路径只允许出现在「家人离世第一天」。
- **`/first-day` 生还场景不再混入继承流程。** 「联系不上爸妈」「爸爸住院急用钱」的资产卡不再匹配已故存款继承政策，改为显示“人还在世，不走继承、销户流程”；第四项统计改成当前场景官方路径数（3 / 3 / 8）；路径卡显示生命周期标签与下次复核日期。零脚本行动单在生前场景写明“当前是生前应急场景：只走生前能办的手续，不要走身故继承或销户流程”，不含任何继承材料；只有离世第一天的行动单才包含中国银行继承政策、死亡证明与殡葬路径。
- **知识保鲜工具。** 新增 `tools/procedures/link_check.py` 巡检路径库全部官方来源链接（14 张卡、23 条链接、18 个独立 URL），输出带时间戳的 JSON。2026-12-26 运行结果：17/18 可访问；国家卫健委页面返回 HTTP 412（站点反爬），保留人工浏览器复核标记。每张卡显示下次复核日期 2027-03-26。
- **家庭模式信息架构。** 侧边栏收成三组：家庭交接（概览、资产、规划、交付）、应急工具（第一天路径、官方路径）、弱化的「高级（运维）」（自动化）。`/quick-check` 下载物改名为 **2 分钟体检应急行动卡**（简版看风险），不再和「第一天行动单」「离线家庭交接包」重名；`/quick-check` 用一句话讲清三者用途。政策库顶部新增横幅：152 条平台政策多为未核实线索，先看带来源和复核日期的官方办理路径。
- **安全与恢复边界提示。** 家人领取页新增独立隐私边界提示（bearer 链接“转发即视为交给对方”，只发信任家人，不需要立刻撤销，更强保护用离线家庭交接包）。设置页说明单写令牌可修改全部数据、不要截图/投屏/转发含 `#token` 的地址，并明确 JSON 备份只作异地归档、不能一键导回（恢复用检查点）。中英文 i18n 同步补齐。
- **试点工具包与静态演示站构建脚本。** `04-真实家庭试点工具包.md` 更新到 0.0.47 口径：三个任务分别测生前/身后是否分清、三种导出物是否分清、行动单断网可用与隐私边界理解。新增 `tools/package/build_demo_site.sh`，可生成纯前端 mock 演示站 zip（`packages/digilegacy-demo-site.zip`），可上传任意静态站点；本次未擅自部署上线。
- **测试。** `procedures.test.ts` 校验 14 条完整卡、生命周期与场景互斥、6 已核对 + 8 已标注来源、下次复核日期与分类数量；`firstDay.test.ts` 新增“继承政策只在离世第一天出现”和“联系不上爸妈行动单不含继承步骤”；验收脚本 `first_day.py`、`procedures.py` 双向断言语义拆分。

### 变更

- 版本 0.0.47；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码；schema v22 / 34 表不变，无后端或数据库改动。
- 体积预算不变：入口 133.75/134 KB、vendor 101.83/130 KB、最大路由 41.50/44 KB（FirstDayView）、JS gzip 189.41/190 KB、CSS gzip 36.37/38 KB、总 225.79/228 KB。
- `tools/verify.sh` 增加 `tools/procedures/link_check.py` 编译检查。

### 验证

- `./tools/verify.sh` exit 0：**242 Rust + 140 Web 测试**，fmt/clippy/typecheck/build 干净；预算 OK（同上）。
- 已安装 0.0.47 包真实 Chromium（`tools/visual/procedures.py`）：14 张卡、6 个筛选、6 张生前应急 + 8 张身后继承、23 条官方来源链接（18 个独立 HTTPS URL）、6 张已核对 + 8 张已标注来源待逐项核实；殡葬筛选 1 张卡含 0768-6701347 与官方限定文案；金融筛选 5 张；显示下次复核 2027-03-26；390px 无溢出、零控制台错误；证据 `docs/operations/measurements/procedures-0.0.47-2026-12-26.json`。
- 已安装 0.0.47 包真实 Chromium（`tools/visual/first_day.py`）：手机场景统计 2 / 6 / 0 / 3，三条生前路径；医院场景显示生前提示，资产与路径均无继承来源链接、无「死亡证明 / 继承公证书 / 已故」字样，三条生前路径；离世第一天场景才出现死亡证明 / 殡葬 / 社保前三条与中国银行继承政策；下载的医院行动单 **12,997 字节**、0 脚本、含生前提示且不含「中国银行 / 死亡证明 / 继承公证书 / 已故存款人 / 身后继承」；下载的离世第一天行动单 **23,875 字节**、0 脚本、含继承政策与身后前三条路径；390px 无溢出、零控制台错误；证据 `docs/operations/measurements/first-day-0.0.47-2026-12-26.json`。
- 已安装包真实浏览器冒烟 **24/24 PASS**、axe 0、页面/API 错误 0、无横向溢出（`docs/operations/measurements/live-browser-0.0.47-2026-12-26.json`）；归档 `packages/digilegacy-0.0.47-linux-x86_64.tar.gz`（sha256 以同目录 `.sha256` 侧车为准）；干净机演练 **14/14 PASS**（`docs/operations/measurements/install-0.0.47-2026-12-26.json`）。
- 链接巡检证据：`docs/operations/measurements/procedure-links-0.0.47-2026-12-26.json`——18 个独立 URL，17 个可访问，1 个 HTTP 412（国家卫健委反爬，需人工浏览器核对）。

### 边界

- 路径卡仍是官方入口索引与材料/顺序提醒，不是法律意见或全国办事手册；属地窗口可能要求不同材料，8 张 `source_cited` 卡尤其需要先打官方电话。
- 家人领取页仍是无二次验证的 bearer 链接，没有家属账号；转发给他人等于交给对方，不需要时立即撤销。本机仍只有一个写令牌；JSON 备份仍不能一键导回（用检查点恢复）。
- 3–5 组真实家庭试点、Windows/macOS 原生包、公开在线演示站、真实 SMTP/跨天触发长链路、人工屏幕阅读器与老人打印体验仍未完成，0.0.47 不作已完成宣称。

## [0.0.46] - 2026-12-25

### 新增

- **官方办理路径库（`/procedures`）。** `content/procedures/procedures.json` 收录 8 条高频官方路径：死亡证明与户籍注销、民政/殡仪馆官方入口、社保医保养老金、住房公积金、银行存款与存单、手机号与运营商、微信零钱与支付宝余额、继承公证与法律咨询。每张卡包含办理步骤、可能材料、去哪办、官方电话、一条或多条官方来源链接、溯源状态（`verified` / `source_cited`）、核对日期与地区提示。页面支持按政务/金融/通信平台/公证法律/身后事筛选、打印，并有白话边界横幅。
- **殡葬官方入口（不碰商业一条龙）。** 民政/殡葬卡列出潮州市殡仪馆（0768-6701347，24 小时）、潮州市民政局（0768-2285361）、12345 与投诉电话，附 `chaozhou.gov.cn` 官方来源与核对日期；明确不卖商业“一条龙”、不做收费代办、不收转介费，只推荐官方渠道。
- **接入 `/first-day` 与行动单。** `/first-day` 按当前事故场景突出前 3 条路径（手机：运营商、微信支付宝、银行；医院：银行、社保、公积金；离世第一天：死亡证明、殡葬、社保），其余路径折叠展示，并链接完整路径库；下载的第一天行动单包含当前场景全部匹配路径——医院场景验收产物 **13,896 字节**（此前 7,854 字节）、零脚本、可打印。概览体检卡、`/first-day` 页头、`/quick-check` 报告与新路由 `/procedures` 均加入口。
- **测试与验收。** 新增 `procedures.test.ts`（4 条：元数据完整且有来源、场景排序、类别筛选与溯源标签、殡葬/银行官方边界）与 1 条行动单测试；路由无障碍门禁增至 19 条；live smoke 增加 `/procedures` 桌面与 390px 移动端（24 路由）。新增 `tools/visual/procedures.py` 在已安装 0.0.46 发布包上验收：8 张卡、6 个筛选、14 条 HTTPS 官方来源、5 张已核对 / 3 张已标注来源待核实、殡葬筛选含电话与官方限定文案、金融筛选、390/390、零控制台错误。证据 `docs/operations/measurements/procedures-0.0.46-2026-12-25.json`、`first-day-0.0.46-2026-12-25.json`；截图 `docs/assets/screenshots/0.0.46/`。

### 变更

- 版本 0.0.46；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码；schema v22 / 34 表不变。路径库为前端静态数据，不新增后端命令或数据库改动。
- 为路径库与页面上调体积预算：单路由 40→44 KB、JS gzip 178→190 KB、CSS 36→38 KB、总 214→228 KB（入口 131.97/134 KB 不变）。`tools/verify.sh` 增加 `tools/visual/procedures.py` 编译检查。
- 两份 README 增加 0.0.46 截图表与能力说明。

### 验证

- `./tools/verify.sh` exit 0：**242 Rust + 138 Web（25 文件）**测试通过，fmt/clippy/typecheck/build 干净；预算 OK（入口 131.97/134 KB、vendor 101.83/130 KB、最大路由 39.44/44 KB FirstDayView、JS gzip 185.07/190 KB、CSS 36.21/38 KB、总 221.28/228 KB）。
- 已安装发布包上的真实 Chromium：`/procedures` 显示 8 张卡、6 个筛选、**14 条 HTTPS 官方来源链接**，5 张标「已核对官方来源」、3 张标「已标注来源，待逐项核实」；筛选「身后事」只剩殡葬卡，含 0768-6701347、只列官方渠道文案与 `chaozhou.gov.cn` 来源；390px scrollWidth = 390；零控制台错误。
- 同一发布包上的 `/first-day`：手机场景显示运营商/微信支付宝/银行三张路径卡；离世第一天场景前三条为死亡证明/殡葬/社保，另折叠 5 条；下载的 **13,896 字节**行动单包含官方办理路径、不推荐商业一条龙文案、0 个 `<script>` 与打印 CSS。
- 已安装发布包上的真实浏览器冒烟 **24/24 PASS**（新增 `/procedures` 桌面与移动端），axe 0 违规、页面/API 错误 0、无横向溢出（`docs/operations/measurements/live-browser-0.0.46-2026-12-25.json`）。
- 归档 `packages/digilegacy-0.0.46-linux-x86_64.tar.gz`（sha256 `6e4c50967c45733e78365a9919c1c2dfcd7133c4f514600ddcf475e4b55b7a02`，同目录 `.sha256` 为准）；干净机演练 **14/14 PASS**（`docs/operations/measurements/install-0.0.46-2026-12-25.json`）。

### 边界

- 路径卡是官方入口索引与材料/顺序提醒，不是法律意见、官方承诺或全国办事大全；各地窗口可能要求不同材料，每张卡的地区提示已说明。
- 核实状态按卡区分：`verified` 表示 2026-12-26 打开并核对了所引官方页面中的要点（其中潮州公积金、殡葬联系方式属地方口径）；`source_cited` 表示附了官方规定/平台入口或官方公开说明，但未逐项确认属地窗口材料。
- 殡葬内容严格限定官方渠道，不接商业“一条龙”、不报价、不导流；真实家庭试点、Windows/macOS 包与公开在线演示站仍未做。

## [0.0.45] - 2026-12-25

### 新增

- **第一天行动路径（`/first-day`）。** 懒加载路由读取真实计划、在用资产与政策库（分页只读），按「联系不上爸妈 / 爸爸住院急用钱 / 家人离世第一天」三个事故场景确定性排序：先打给谁、四项实时统计（可联系家人、在用资产、缺凭证位置、匹配到路径）、优先 5 项资产及受益人与凭证位置、可展开的其余资产、今天先做的五件事。空库欢迎卡、概览体检卡与 `/quick-check` 报告都加入口。
- **平台路径预览与溯源。** 每项优先资产先按平台名精确匹配政策库，再用少量关键词规则（微信/微信支付按资产类型区分、支付宝、公积金、社保、医保、域名、博客、iCloud/Apple ID、QQ、GitHub、网盘等）。匹配到的卡片显示「材料 / 口径」、办理线索、溯源状态（默认「未核实，以官方为准」）和官方来源链接（仅接受 `http(s)://`）；未匹配的平台直接说明暂无条目，不借用别的平台材料。
- **零脚本「第一天行动单」。** 在浏览器本地生成自包含、可打印的 HTML（验收中约 7.9 KB），包含持有人、场景、联系人、按序资产、政策提示和今日步骤；用户文本与 URL 做转义/校验；文件名 `digilegacy-first-day-<scenario>-YYYY-MM-DD.html`。
- **测试与验收证据。** 新增 `firstDay.test.ts` 覆盖场景排序、政策匹配不猜测、缺口、前 5 项与其余拆分、HTML 转义、URL 清洗与文件名；路由无障碍门禁覆盖 `/first-day`（18 条）；live smoke 增加 first-day 桌面与 390px 移动端（22 路由）。新增 `tools/visual/first_day.py` 在已安装 0.0.45 发布包上走通载入样例、三场景切换、政策溯源、行动单下载与 390px 布局。证据 `docs/operations/measurements/first-day-0.0.45-2026-12-25.json`；截图 `docs/assets/screenshots/0.0.45/`。

### 变更

- 版本 0.0.45；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码；schema v22 / 34 表不变。路由文案放在 `content/i18n/first-day/{zh-CN,en-US}.json`，只随懒加载路由块加载。
- 为新懒加载路由与入口链接上调体积预算：入口 132→134 KB、单路由 28→40 KB、JS gzip 166→178 KB、CSS 34→36 KB、总 200→214 KB。`tools/verify.sh` 增加 `tools/visual/first_day.py` 编译检查。
- 两份 README 增加 0.0.45 截图表与能力说明。

### 验证

- `./tools/verify.sh` exit 0：**242 Rust + 132 Web（24 文件）**测试通过，fmt/clippy/typecheck/build 干净；预算 OK（入口 131.51/134 KB、vendor 101.83/130 KB、最大路由 34.22/40 KB FirstDayView、JS gzip 176.07/178 KB、CSS 34.78/36 KB、总 210.85/214 KB）。
- 已安装发布包上的真实 API + Chromium 第一天路径：3 个场景、默认选中「联系不上爸妈」；2 位联系人（主要执行人林晓梅）；统计 `2 / 6 / 0 / 5`；医院场景首项为「定期存款」，凭证位置「书房保险柜 · 存单夹」，政策卡「中国银行 / 未核实，以官方为准 / 材料 / 口径 / 官方来源」，「查看其余 1 项资产」，今日 5 步；离世第一天场景首项为「社保与公积金记录」；无政策条目的家庭邮箱如实显示暂无条目；下载 **7,854 字节**第一天行动单（0 个 `<script>`、打印 CSS、边界声明）；390px scrollWidth = 390；零控制台错误。
- 已安装发布包上的真实浏览器冒烟 **22/22 PASS**（新增 first-day 桌面/移动端），axe 0 违规、页面/API 错误 0、无横向溢出（`docs/operations/measurements/live-browser-0.0.45-2026-12-25.json`）。
- 归档 `packages/digilegacy-0.0.45-linux-x86_64.tar.gz`（sha256 `61d65ea520221720c2fa31d8cbfc9fc205c1fe842e0acedee6bfa28cf4ca4ef1`，同目录 `.sha256` 为准）；干净机演练 **14/14 PASS**（`docs/operations/measurements/install-0.0.45-2026-12-25.json`）。

### 边界

- 第一天路径只读组合现有记录与政策库，不新增命令、不落库、不改任何数据。
- 政策条目默认全部未核实并显示溯源状态；路径用于提示去咨询官方客服，不保证所需材料或资格；关键词匹配是尽力而为，未匹配平台如实提示。
- 行动单与其余离线包一样中文优先；政策库覆盖因平台而异，自定义资产名可能匹配不到。
- 0.0.45 仍未加入真实家庭试点、Windows/macOS 包或公开在线演示站。

## [0.0.44] - 2026-12-25

### 新增

- **场景化家人事故演练。** 现有六问家人演练先选四个场景之一：**联系不上爸妈**（`phone_unreachable`）、**爸爸住院急用钱**（`hospital`）、**家人离世第一天**（`first_day`）和**常规演练**（`general`）；每个场景在既有计时器下给出三项限时演练任务，再回答同样的六项独立走通检查；双语文案写入 `content/i18n/{zh-CN,en-US}/ui.json`。
- **历史与审计记录场景。** `drill.record` 接受可选 `scenario`（默认 `general`），`DrillRun` 返回该字段；历史列表显示场景标签，`drill.record` 审计行带 `scenario=…`。场景任务卡只是演练提示，不是法律或医疗办理指南。
- **向后兼容存储。** 新演练把 `{scenario, checks}` 写入现有 `checks_json` 列，旧数组记录自动读回 `general`；不迁移数据库，schema 仍为 v22 / 34 表。
- **验收脚本与证据。** `tools/visual/drill_scenario.py` 在已安装 0.0.44 发布包上用真实 Chromium 走通：四张场景卡、医院任务、五个「能」+ 一个「不能」、保存为部分走通、历史场景标签、刷新后仍在、API 返回 `scenario=hospital`、390px 无溢出、零控制台错误。证据 `docs/operations/measurements/drill-scenario-0.0.44-2026-12-25.json`；截图 `docs/assets/screenshots/0.0.44/`。

### 变更

- 版本 0.0.44；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码；schema v22 / 34 表不变。`drill.record.input.json` 新增可选 `scenario` 枚举，`drill.output.json` 返回该字段；OpenAPI、mock 与 TS 类型已重新生成。
- 为场景卡、任务文案与双语文案上调体积预算：入口 130→132 KB、JS gzip 163→166 KB、CSS 33→34 KB、总 196→200 KB。
- `tools/verify.sh` 增加 `tools/visual/drill_scenario.py` 编译检查；两份 README 增加 0.0.44 截图表与能力说明。

### 验证

- `./tools/verify.sh` exit 0：**242 Rust + 125 Web（23 文件）**测试通过，fmt/clippy/typecheck/build 干净；预算 OK（入口 130.88/132 KB、vendor 101.83/130 KB、最大路由 25.98/28 KB QuickCheckView、JS gzip 164.02/166 KB、CSS 32.99/34 KB、总 197.02/200 KB）。
- 已安装发布包上的真实 API + Chromium 场景演练：4 个场景，默认选中「联系不上爸妈」，医院场景显示 3 项任务；保存为 **部分走通**、1 个卡点、场景标签「爸爸住院急用钱」；刷新后场景与卡点仍在；API 返回 `scenario=hospital`、`result=partial`、`blockerCount=1`、6 项检查；390px scrollWidth = 390；零控制台错误。
- 已安装发布包上的真实浏览器冒烟 **20/20 PASS**，axe 0 违规、页面/API 错误 0、无横向溢出（`docs/operations/measurements/live-browser-0.0.44-2026-12-25.json`）。
- 归档 `packages/digilegacy-0.0.44-linux-x86_64.tar.gz`（sha256 `992479737eedecec5b1b28e9c2ab58f7e9298cab3186e657a8be3877fecb23b8`，同目录 `.sha256` 为准）；干净机演练 **14/14 PASS**（`docs/operations/measurements/install-0.0.44-2026-12-25.json`）。

### 边界

- 场景任务卡只是家庭演练用的简短提示，不替代具体平台办理流程、法律意见，也不替代更深入的交接体检与离线包。
- 0.0.44 把场景存进不透明的 `checks_json` 列而非新增数据库列：API 与审计可见，但 SQL 不能直接用 JSON 操作符按场景查询。
- 场景演练文案为双语，家人演练周边页面仍与交付页其余部分一样以中文优先。

## [0.0.43] - 2026-12-25

### 新增

- **2 分钟家庭数字交接体检（`/quick-check`）。** 8 个中国家庭问题（持有人、第一联系人、手机号/微信/支付宝、存款/存单/社保、相册/聊天/云盘、凭证位置、家庭分工、演练）按确定性规则计 100 分；报告显示等级、最危险的三个缺口、今天就能做的三件事、资产交接地图与一句总结。不需要账号或写令牌，也不问任何密码。入口：空库欢迎卡主按钮 + 已有工作区体检卡链接。
- **第一天行动交接包（浏览器本地生成）。** 用 8 个回答在浏览器内生成零脚本、自包含、可打印的单文件 HTML（约 6.6 KB）：如果今天出事先做五件事、三个缺口、今日动作、联系人与凭证提醒、资产地图、以及“不是遗嘱 / 不含密码”的边界。匿名访问即可下载，不需要登录或写令牌。
- **一键保存到计划并生成完整离线包。** 空工作区且已连接写令牌时，向导保存持有人、主要执行人和最多 3 类占位资产（手机号/微信/支付宝、银行/社保、相册/云盘），然后调用现有 `handoff` 导出并下载完整离线家庭交接包。已有资产或继承人的工作区绝不覆盖：给出明确提示，只提供第一天包下载。用户输入会 trim，并在本地 HTML 中做转义；390px 手机无横向溢出。
- **测试与视觉证据。** Rust 仍 241；Web 120 → 125（23 文件，新增体检模型/HTML 单测和一条路由 axe 用例）。新增 `tools/visual/quick_check.py` 真实 API + Chromium 走通匿名下载、写令牌报告 63 分、本地第一天包、保存并生成完整离线包、资产页回读与移动端；证据 `docs/operations/measurements/quick-check-0.0.43-2026-12-25.json`，截图 `docs/assets/screenshots/0.0.43/`。

### 变更

- 版本 0.0.43；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码；schema v22 / 34 表不变。
- 为新懒加载路由与首页入口上调体积预算：入口 128→130 KB、单路由 26→28 KB、JS gzip 152→163 KB、CSS 32→33 KB、总 183→196 KB。`tools/visual/live_smoke.py` 新增 quick-check 桌面与移动端路由。
- 两份 README 增加 0.0.43 截图与能力说明；验收文档记录新流程与证据。

### 验证

- `./tools/verify.sh` exit 0：**241 Rust + 125 Web（23 文件）** 测试通过，fmt/clippy/typecheck/build 干净；预算 OK（入口 127.20/130 KB、vendor 101.83/130 KB、最大路由 25.98/28 KB QuickCheckView、JS gzip 162.32/163 KB、CSS 32.79/33 KB、总 195.11/196 KB）。
- 真实 API + Chromium 体检流程（`tools/visual/quick_check.py`）：匿名访问完成 8 题并下载 **6,595 字节**第一天包（0 个 `<script>`）；带写令牌的空工作区体检 **63 分 / 基本稳妥**、3 个缺口、3 件今日动作，下载 **6,639 字节**第一天包与 **14,790 字节**完整离线包，写入 3 项分类资产，390px scrollWidth = 390，零控制台错误。
- 真实浏览器冒烟 **20/20 PASS**（新增 quick-check 桌面与 390px 移动端），axe 0 违规、页面/API 错误 0、无横向溢出（`docs/operations/measurements/live-browser-0.0.43-2026-12-25.json`）。
- 归档 `packages/digilegacy-0.0.43-linux-x86_64.tar.gz`（sha256 `a73526cf827a12ef01e7ca9a6b8349b8369dc9782550e730ec95449a3e3c7a78`，同目录 `.sha256` 为准）；干净机演练 **14/14 PASS**（`docs/operations/measurements/install-0.0.43-2026-12-25.json`）。体检流程在已安装发布包上也通过。

### 边界

- 2 分钟体检是简短自评，不是法律、财务或医疗评估；完整体检与离线交接包仍是更深入的路径。
- 保存只在空工作区（无资产且无继承人）开放，不合并、不覆盖已有工作区。
- 0.0.43 体检向导与第一天包文案为中文优先；路由标题保留双语标签。
- 保存的分类资产是 8 个回答生成的占位项，不是完整资产清单；凭证位置故意留空，主体验收仍会提示补全。

## [0.0.42] - 2026-12-25

### 新增

- **API 同端口托管 Web 控制台。** `digilegacy-server` 现在把构建好的 SPA 与 `/api` 从同一端口提供（优先 `DIGILEGACY_WEB_DIR`，其次安装布局 `<prefix>/web`，再次源码 `web/dist`）。本机安装后直接打开 `http://127.0.0.1:8787/`，不再需要 nginx。未知 `/api/*` 与 `/family/*` 保持原有契约；无扩展名的 GET 回退 `index.html`；`/assets/*` 带长期不可变缓存头、缺失返回 404；含 `..`、`.`、`%` 或反斜杠的路径直接拒绝，canonicalize 阻止符号链接逃逸，非 GET/HEAD 返回 405。
- **本机即开即用登录链接。** `packaging/start.sh` 打印 Web 地址和带 `#token=<写令牌>` 的本机入口链接，有桌面环境时自动用 `xdg-open` 打开（`--no-open` 可关闭）；服务已运行时再次启动也会打印该链接。令牌只存 `sessionStorage`；`bootstrapToken` 模块在 Vue Router 读取地址前执行，读取后立刻从地址栏移除片段，不影响路由解析。
- **首次使用引导。** 空库欢迎卡新增「从空白开始：登记第一项资产」；浏览器没有写令牌时显示人话提示和「去设置 → 安全与数据」入口；演示操作遇到 `AUTH_REQUIRED` 也会翻译成同一句提示，不再露出原始 Authorization 错误。

### 变更

- **打包与安装文档。** 发布包快速开始改为 `install.sh` → `digilegacy-start` → 打开打印的本机链接；`packaging/README.md`、中英文安装文档与运行手册都补充同源托管与 `DIGILEGACY_WEB_DIR`，并把过期的 `schemaVersion: 19 / 32 tables` 更正为 **v22 / 34 tables**。`tools/package/clean_drill.py` 新增对 Web 首页、SPA 回退、哈希资源、缺失资源 404、启动脚本本机链接与带令牌 `demo.load` 的检查；`tools/verify.sh` 一并编译 `tools/visual/quick_start.py`。
- **版本与预算。** 工作区与 Web 版本升到 0.0.42；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码，schema v22 / 34 表不变。体积预算：JS gzip 151 → 152 KB、总 182 → 183 KB；入口 126.55/128 KB、单路由最大 24.63/26 KB（OverviewView）、CSS 31.06/32 KB。

### 验证

- `./tools/verify.sh` exit 0：**241 Rust + 120 Web（22 文件）** 测试通过，fmt/clippy/typecheck/build 干净，预算 OK（入口 126.55/128 KB、vendor 101.83/130 KB、单路由最大 24.63/26 KB、JS gzip 151.22/152 KB、CSS 31.06/32 KB、总 182.29/183 KB）。
- 真实 API + Chromium 本机入口验收（`tools/visual/quick_start.py`）：裸访问显示无令牌人话提示，演示按钮给出友好错误；打开 `/#token=…` 后令牌进入 `sessionStorage`、地址栏移除 `token=` 并跳到 `/overview`、出现“从空白开始”入口、载入样例家庭体检 **81** 分，零控制台错误。证据 `docs/operations/measurements/quick-start-0.0.42-2026-12-25.json`，截图 `docs/assets/screenshots/0.0.42/`。
- 单元测试：服务端覆盖同源 SPA/资源/路径穿越/404 契约；Web 覆盖 fragment/query 令牌消费、地址栏清理与无令牌无操作。
- 归档 `packages/digilegacy-0.0.42-linux-x86_64.tar.gz`（sha256 `cd8abad0a458a1c16ef4e348ac7dacad4df40930be28ea2a1133cbd7012e2e46`，同目录 `.sha256` 为准）；干净机演练 **14/14 PASS**——包含同源 Web、SPA 回退、哈希资源、缺失资源 404、启动脚本本机链接与带令牌 demo.load；证据 `docs/operations/measurements/install-0.0.42-2026-12-25.json`。已安装发布包上的 quick-start 浏览器验收也通过（端口 8791）。

### 边界

- 本机即开即用仍面向 Linux x86_64 发布包；0.0.42 不含 Windows/macOS 原生包或公开托管演示站。
- 启动脚本打印的本机链接把写令牌放在 URL fragment 中；片段不会发往服务端且读取后立即从地址栏移除，但仍会短暂出现在终端/浏览器里，只能在受信任机器使用、不要转发；公网部署仍应使用 nginx/TLS 与秘密令牌。
- 静态托管只服务一个 Web 根目录，未新增多租户或每用户登录。

## [0.0.41] - 2026-12-25

### 新增

- **离线家庭交接包。** `deliver.export` 新增 `handoff` 类型，生成单文件、零脚本、可打印的 HTML（`digilegacy-handoff-<时间戳>.html`，约 18 KB），包含持有人、资产构成、继承人联系人、边界提醒、四份交付物与打印样式。独立的 `handoff_offline_page` 路径把文案改成诚实的静态副本说明：标注「离线副本」，不会随修改或撤销自动更新；在线 `/family/<token>` 领取页仍保留可撤销链接文案。不要求触发链接已释放。
- **交付页第五张卡片。** 控制台以全宽卡片展示「离线家庭交接包」，走现有任务流水线生成与下载；`contracts/schemas/export.input.json` 的 `kind` 枚举增加 `handoff`，刷新 OpenAPI 并补齐双语文案（页面说明由「四份文件」改为「所有文件」）。
- **验收脚本与证据。** `tools/visual/offline_pack.py` 在全新实例上驱动真实 API + Chromium：载入样例家庭 → 交付页 → 生成 → 下载 → `file://` 打开 → 检查内容、0 个 `<script>`、无本地外链与 390px 布局。证据：`docs/operations/measurements/offline-pack-0.0.41-2026-12-25.json`。

### 变更

- 版本号 0.0.41；契约仍为 67 命令 / 23 工具 / 87 schema / 21 错误码；schema v22 / 34 表不变。
- 两份 README 增加 0.0.41 离线包截图与交付能力说明；中英文运行手册记录 `handoff` 导出类型与静态副本边界；中英文 VERIFICATION 记录证据；比赛材料更新到 0.0.41 并新增 `04-真实家庭试点工具包.md`。

### 验证

- `./tools/verify.sh` exit 0：240 Rust + 117 Web（21 文件）测试通过，fmt/clippy/typecheck/build 干净，预算 OK（JS gzip 150.63/151 KB、CSS 31.04/32 KB、总 181.67/182 KB）。
- 真实 API + Chromium 离线包流程：生成 `digilegacy-handoff-20261225-063749.html`（18,414 字节），含林建国 / 云端家庭照片 / 数字遗产报告 / 办理清单，0 个 `<script>`、0 个 localhost 引用、含 `@media print`；`file://` 打开正文 2,973 字符且含持有人与照片；390px 无横向溢出；无页面错误。证据：`docs/operations/measurements/offline-pack-0.0.41-2026-12-25.json`，截图 `docs/assets/screenshots/0.0.41/`。
- 真实 Chromium 18 路由 **18/18 PASS**，axe 0 违规，无页面/API 错误，无横向溢出（`docs/operations/measurements/live-browser-0.0.41-2026-12-25.json`）。
- 归档 `packages/digilegacy-0.0.41-linux-x86_64.tar.gz`（sha256 `6250e50b10c6f47522fe7f200ee29e4b03ad7d5da02488bd03a216167f332311`），同目录 `.sha256` 为准；干净机演练 **12/12 PASS**（`docs/operations/measurements/install-0.0.41-2026-12-25.json`）。

### 边界

- 离线包是静态快照：记录修改不会更新，链接撤销也不会让它失效，文案已明确提示；在线 bearer 链接仍依赖实例在线。
- 离线包目前仅中文（复用家人领取页渲染器），0.0.41 不含英文离线版。
- 生成离线包需要持有人已认证会话，文件写入导出目录，除数据目录的文件级保护外不做额外静态加密。

## [0.0.40] - 2026-12-25

### 新增

- **确定性交接体检。** `core/domains/src/checkup.rs` 读取持有人档案、在用资产与平台、继承人和演练记录，100 分起按高风险 -25、建议完善 -8、提示 -3 计分；≥85「交接就绪」、≥60「基本稳妥」，否则「需要完善」。发现项带严重度、建议和是否可由 Agent 修复，最多 5 条修复步骤。新命令 `handoff.checkup`（`GET /api/v1/checkup`）。
- **样例家庭演示模式。** `core/application/src/demo.rs` 播种林建国、两位继承人（林晓梅有邮箱为主要执行人、林晓峰缺邮箱）和 6 项资产（家庭邮箱、微信与聊天记录、云端家庭照片、定期存款、社保与公积金记录、个人域名与博客），DMS 已启用。新命令 `demo.status`、`demo.load`、`demo.reset`、`demo.trigger`；已有真实数据时拒绝载入（`INVALID_ARGS`）；模拟触发在一个事务内写 4 条触发事件和含真实 `/family/<token>` 链接的通知草稿，不真实外发邮件。演示状态存 `app_settings`，schema 仍为 v22 / 34 表。
- **首页围绕体检与演示动线重做。** 顶部样例家庭横幅（四步进度条、重置、模拟触发、打开领取页、复制链接、沙盒说明）与空库欢迎卡；主卡为交接体检（100 分环、等级、摘要、资产/继承人完整度、三档严重度条、发现列表、Agent 可修复标签），内联展示审批 diff 与「批准并执行 / 暂不处理」，批准后轮询运行直到后台恢复完成再刷新体检（样例 81 → 89）；保留四步基础准备与原有三张可视化卡；移动端发现行两列排布、操作在第二行，390px 无横向溢出；中英文各 803 key。
- **mock 与测试。** mock overlay 支持演示状态、体检（审批前 73 / 后 81）与 Agent 运行/审批；新增 `web/src/platform/demoMock.test.ts` 与 3 个 Rust 演示/体检测试；新增可复现脚本 `tools/visual/demo_flow.py`。

### 变更

- 命令 62 → 67，schema 84 → 87，工具 23、错误码 21 不变；3 个新 schema 文件；重新生成 OpenAPI、Rust/TS 契约代码并同步 `tools/arch-check.mjs`。
- 两份 README 增加 0.0.40 截图与功能条目；中英文运行手册补充体检与演示模式说明（`demo.load` 会清空 21 张业务表，只用于空库或演示库）；中英文 VERIFICATION 记录 0.0.40 证据。
- 体积预算：单路由 24 → 26 KB（OverviewView 24.21 KB），JS gzip 146 → 151 KB，CSS 31 → 32 KB，总 178 → 182 KB。

### 验证

- `./tools/verify.sh` exit 0：239 Rust + 117 Web（21 文件）测试全部通过，fmt/clippy/typecheck/build 干净，预算 OK（入口 127.51/128 KB，vendor 104.27/130 KB，单路由最大 24.21/26 KB，JS gzip 150.49/151 KB，CSS 31.03/32 KB，总 181.52/182 KB）。
- 真实 API + Chromium 演示全流程：欢迎卡 → 载入样例 → 81 分 → 审批 diff（受益人林晓梅、联系方式 xiaomei.lin@example.com）→ 批准 → 89 分 → 模拟触发 → `/family/<43 位令牌>` 领取页含林建国与云端家庭照片（正文 2,931 字符）→ 390px 无横向溢出。证据 `docs/operations/measurements/demo-flow-0.0.40-2026-12-25.json`，截图 `docs/assets/screenshots/0.0.40/`。
- 真实 Chromium 路由冒烟 18/18 通过，axe 0 违规，无横向溢出（`docs/operations/measurements/live-browser-0.0.40-2026-12-25.json`）。
- 归档 `packages/digilegacy-0.0.40-linux-x86_64.tar.gz`，同目录 `.sha256` 为准；干净机演练 12/12 PASS（`docs/operations/measurements/install-0.0.40-2026-12-25.json`）。

### 边界

- 演示模式仅用于空库或演示库：`demo.load` 清空 21 张业务表并保留审计日志，禁止在生产库使用；`demo.trigger` 只写本地事件与通知草稿，不发邮件。
- 体检是确定性准备度清单，不是法律或财务评估；Agent 修复只涉及 `assets.update` 的受益人/联系方式字段，且必须人审。
- 81 → 89 只描述样例家庭；尚未做真实家庭可用性研究；政策库仍全部未核实，法律文本仍是草稿。

## [0.0.38] - 2026-12-25

### 新增

- **共享可视化组件层**：`web/src/shared/ui/` 新增七个零依赖组件并配 7 个单元测试——`ProgressRing`（SVG 进度环，中心数值与 clamp）、`StatStrip`（语义化 `<dl>` 统计条）、`BarList`（可点击横向条形图，带 `aria-pressed` 与选中事件）、`MeterBar`、`StackedBar`、`JourneyTrack`（完成 / 当前 / 警告 / 待办四态，可挂路由链接）和 `SparkBars`（带坐标标签的紧凑原生柱形图）。每张图都有可读标签，没有引入图表库。
- **资产清单围绕构成重做**：页面调用总览契约里的 `assetKinds`，画出按资产类型可点选筛选的构成 `BarList`，保留搜索与状态/类型筛选，工具栏显示“当前显示 N 项”，表格改为保留状态与类型标签的两列卡片；新建资产后同步刷新构成条。
- **规划页围绕就绪度重做**：顶部是 `ProgressRing` 加三阶段 `JourneyTrack`（持有人、继承人、释放链；继承人缺邮箱为琥珀警告）；下方是持有人与继承人卡片、触发条件汇总卡、四步释放流程 `JourneyTrack`（终点跳到交付页）以及元数据块；编辑和新增继承人的表单控件与原文案保持不变。
- **政策库围绕可信度重做**：新增库内概览面板，列已载入、库内总数、分类数，以及四段可信度 `StackedBar`，并明确标注“当前筛选载入 N 条”，不拿筛选结果冒充全库；候选面板只在确实有待审核候选时出现；列表改为可点选卡片，详情区字号放大。
- **自动化页围绕用量重做**：四块 `StatStrip` 显示运行数、等待审批、失败与 Token 用量；最近运行加入运行状态 `StackedBar` 并改为卡片按钮；用量侧栏改为近 14 天 `SparkBars` 和按模型的 `BarList`；“Token 用量”替代生硬术语。
- **其余控制台页面的可读性统一提升**：基础正文从 14px 提到 15px、行高 1.6；页头、区块卡片、按钮、指标卡与状态标签整体放大。`assetDetail`、`assets.discover`、`automation.approvals`、`runs`、`automation.tools`、`notfound`、`settings` 等内部 eyebrow 代码全部换成 i18n 文案。资产发现、资产详情、审批、工具、发起运行、运行详情、设置以及本地模型/测试台面板统一放大字号、加高输入框、拉开间距。

### 变更

- **Mock 与契约**：`contracts/mocks.json` 增加 `agent.usage.summary`（2026-11-07 至 2026-11-20 共 14 天、56,500 tokens、6 plans、3 runs、6 条已计价记录、两个模型）与 `policies.candidates.list`（空 items、lastSyncAt 为 2026-11-20T09:00:00+08:00、状态 ok），并重新生成 mock 与 OpenAPI。schema 保持 v21 / 33 表，53 命令 / 23 工具 / 72 schema / 21 错误码不变。
- **包体预算**：为共享可视化层与四个主页面重做，Web 预算主动上调为入口 128 KB、vendor 130 KB、单路由最大 24 KB、JS gzip 146 KB、CSS gzip 29 KB、总计 175 KB。生产构建实测入口 109.07 KB、vendor 101.83 KB、单路由最大 22.49 KB（SettingsView）、JS gzip 139.08 KB、CSS gzip 28.37 KB、总计 167.45 KB。

### 验证

- `./tools/verify.sh` exit 0：**233 Rust + 114 Web**（19 个测试文件，原 107 + 新增 7 个可视化测试），typecheck 通过、生产构建通过、预算 OK。
- mock 预览（1440×1000 与 390×844）检查了横向溢出与页面错误；资产、规划、政策库、自动化四张截图已存入 `docs/assets/screenshots/0.0.38/`。真实 API + Chromium 冒烟 **18/18** 路由通过，axe 0 违规、页面错误 0、API 错误 0、无横向溢出（`docs/operations/measurements/live-browser-0.0.38-2026-12-25.json`）。
- 视觉回归基线已刷新（9 张 `.webp`）。
- 归档：`packages/digilegacy-0.0.38-linux-x86_64.tar.gz`（sha256 `557125a2d6f42ea4a2f99863fc6f28f72f42dc08c028dcbc56748aa9abd63a87`）；同目录 `.sha256` 为准，归档内也有 `SHA256SUMS`。干净机演练 **12/12 PASS**；证据 `docs/operations/measurements/install-0.0.38-2026-12-25.json`。

### 边界

- 这次是界面表现与组件层的改版；业务逻辑、持久化、API 路由、安全姿态与释放链行为均未改变。
- `MeterBar` 已有测试覆盖，但暂时还没有页面使用。
- 概览类图表只汇总已登记记录，不构成法律或财务意见。
- 尚未进行真实家庭可用性测试。

## [0.0.37] - 2026-12-25

### 变更

- **总览一眼看清“走到哪一步了”**：页面顶部改成 SVG 进度环（安排成熟度 0–100%）、一句人话结论和四阶段旅程（个人档案、继承人、数字资产、触发链）；已完成打勾，待补全给入口，继承人缺邮箱时用琥珀警告。三张可视化卡片取代大段文字：资产构成横向条形图（按类型）、家人领取准备四段进度条加两列勾选清单、家人演练走通率进度条与最近时间。“接下来”继续只列真正卡住的事；最近活动把 `drill.record · …`、`handoff.access`、`deliver.export` 这类审计原文翻成自然句子，连续重复的更新合并成一行并标 `×N`。
- **交付页降密度**：四份交付物改为两列卡片，大图标、序号、23px 标题、一句白话说明和状态标签，生成按钮与行为不变；去掉页眉和说明里的 `DOM-07`、`DOM-08`、“API-first … deliver.export” 等内部术语。家人领取区改成“还差这几步”标题、四段进度条和四块编号事项（各自带“去规划/去设置”入口）；触发后显示绿色“领取页已开放”横幅、大号访问次数与二次确认撤销。演练区新增统计条（演练次数、独立走通、走通率）并整体放大字号。
- **家人领取页从“结果堆”变成“指引”**：顶部摘要卡列四项数字（有效资产、继承人联系人、交付物、触发交付时间），下面是 8 个锚点的目录、带编号的正文、资产构成横条和四份交付物的跳转卡；适配到 390px，打印时隐藏目录并让每份交付物另起一页。安全姿态不变：仍然零脚本、同样的 CSP 与响应头、不含任何密码/私钥/恢复码。四份交付物的公共渲染也做了本地化：中文页不再出现 `file`、`real_estate`、`subscription`、`executor`，而是“文件与资料”“不动产”“订阅服务”“执行人”，英文页使用对应英文。
- **契约与数据**：`app.overview` 增加 `profileReady` 与 `assetKinds`（`[{ kind, count }]`，按有效资产分类计数、数量降序）；schema 仍为 v21 / 33 表；mock 与生成产物同步刷新。

### 修复

- 总览阶段按钮原先用 `aria-label` 覆盖了可见文字，触发 axe `label-content-name-mismatch`，已移除，读屏直接读按钮里可见的阶段名与状态。
- 家人页 390px 下第三个统计项单独占半行不好看；现在第三、四项都跨整行。
- 交付物 HTML 不再把数据库枚举值原样露给家人。
- 打包不再把上一次归档的 `install-*.json` 演练证据带进新归档，避免归档里的证据引用另一个 SHA；干净机演练在归档生成后再记录。

### 验证

- `./tools/verify.sh` exit 0：**233 Rust + 107 Web**；契约 **53 命令 / 23 工具 / 72 schema / 21 错误码**；schema **v21 / 33 表**。
- Web 构建：入口 104.77/105 KB，单路由最大 22.48/24 KB（SettingsView；OverviewView 12.32）；JS gzip **133.35/134 KB**，CSS **24.85/25 KB**，总 **158.19/159 KB**。这次可视化改版把预算从 99/128/23.5/152 KB 主动上调，新增约 6 KB JS gzip（进度环、条形图、进度条、图标与文案）。
- 隔离库真实 API + Chromium：34/34 通过——总览 75% 与继承人琥珀警告、6 条资产条（7 项，账号合并）、领取准备 2/4；交付页四卡且无内部术语；390px 无横向溢出；触发进入阶段 4；最终通知含 `/family/<43 位>` 链接；领取页 200，含 4 项统计、6 类资产条、8 锚点目录、4 张交付物卡，零脚本、axe 无违规；访问计数；移动端头部与资产条。证据：`docs/operations/measurements/redesign-e2e-0.0.37-2026-12-25.json`；截图在 `docs/assets/screenshots/0.0.37/`。
- 真实 Chromium 全路由：18/18 通过，axe 0 违规，页面/API 0 错误，无横向溢出。证据：`docs/operations/measurements/live-browser-0.0.37-2026-12-25.json`。
- 视觉回归基线已刷新（9 张），并人工查看总览亮/暗/移动与交付页；在像素阈值内。
- 归档：`packages/digilegacy-0.0.37-linux-x86_64.tar.gz`；同目录 `.sha256` 为准，归档内也有 `SHA256SUMS`。干净机演练 12/12 PASS；证据 `docs/operations/measurements/install-0.0.37-2026-12-25.json`。

### 边界

- 这轮只改了总览、交付页与家人领取页，不是整站重做；资产、规划、政策、自动化、设置仍沿用原布局。
- 总览只是把已登记的数据画出来，不构成法律或财务判断；“继承人未填邮箱”也只代表记录里没有邮箱。
- 体积按设计增长。没有引入新字体或图表库，进度环、条形图和进度条都是原生 SVG/CSS。
- 0.0.37 过了自动化浏览器与无障碍检查，还没有做真实家庭的可用性测试。

## [0.0.36] - 2026-12-25

### 新增

- **家人领取页（DOM-08）**：触发链进入最终交付阶段后，最终通知里不再只让人“登录控制台”，而是带一条只读链接 `/family/<token>`，家人不用账号、不用口令就能打开。页面写明持有人、有效资产数、触发时间，列出四条“这里看不到什么”的提醒，给出继承人联系人（姓名、关系、角色、电话、邮箱、留给家人的说明），并由与后台同一套渲染逻辑输出四份交付物：报告、清单、法律模板、家庭工具包。任何密码、私钥、恢复码都不会出现；没填的字段显示破折号，不替用户编。
- **一次触发一条链接，随时可关**：令牌为 256 位随机数，库里只存 SHA-256 摘要；同一次触发重复求值不会重复签发。安全签到会在同一事务里撤销全部有效链接；持有人也可以在交付页二次确认后手动全部撤销。每次打开写 `handoff.access` 审计（只记链接编号与累计次数，不记原始令牌），撤销写 `deliver.handoff.revoke`。
- **默认按最坏情况设计的页面**：页面不含任何脚本，响应带 `Cache-Control: no-store`、`Referrer-Policy: no-referrer`、`X-Robots-Tag: noindex, nofollow`、`X-Frame-Options: DENY`、`X-Content-Type-Options: nosniff` 和 `default-src 'none'` 的 CSP。未进入最终阶段访问返回 409，保险库锁定时返回 423；不存在的、格式不对的、已撤销的令牌统一返回同一张 404“领取链接无效或已撤销”页面，不透露持有人姓名。打印样式保证纸上可读，手机上表格横向滚动，不再一个一个字折行。
- **控制台里的就绪清单**：交付页新增“家人领取页”区块，先说明是否已进入最终阶段；未触发时列四项前置条件并给出对应入口——DMS 已启用、至少一位继承人填了邮箱、通知渠道已配置、平台对外地址已配置。触发后列出最近链接的访问次数、最近访问时间和状态。
- **“接下来”指向真正的阻塞项**：概览页在建议季度签到之前，先提示“继承人没填邮箱”“DMS 未启用”。历史里标为“非完整演练”的记录可以直接点去 `/planning` 补全。
- **契约与 Schema**：`deliver.handoff.list`（读，HTTP `GET /api/v1/handoff`）与 `deliver.handoff.revoke`（写、审批边界、写审计，HTTP `POST /api/v1/handoff/revoke`），CLI 与 HTTP 可用，不通过 MCP 暴露。Schema v21 新增 `handoff_links`，表数变为 33；`app.overview` 增加 `triggerEnabled` 与 `heirsMissingEmail`。
- **部署支持**：`install.sh` 新增 `--public-url`，nginx 示例与 Vite 开发代理都会把 `/family/` 转给 API；安装说明与两份 README 写明：不配 `DIGILEGACY_PUBLIC_URL` 时，通知里只有相对路径，家人自己打不开。

### 修复

- 最终通知不再把家人引向他们登不进去的控制台。
- 触发器没开、继承人也收不到通知时，概览不再一个劲推荐“完成本季度安全签到”。
- 历史里的“非完整演练”现在会说明缺什么，并给出补全入口。

### 验证

- `./tools/verify.sh` exit 0：**233 Rust + 107 Web**；契约 **53 命令 / 23 工具 / 72 schema / 21 错误码**；schema **v21 / 33 表**。
- Web 构建：入口 98.04/99 KB，vendor 101.41/130 KB，单路由最大 22.48/24 KB（SettingsView；DeliverablesView 16.41）；JS gzip **127.99/128 KB**，CSS **23.30/23.5 KB**，总 **151.29/152 KB**。
- 隔离库真实 API + Chromium（从 v20 / 32 表的旧库原地升级）：29/29 通过——未触发时概览的下一步、就绪清单、触发进入阶段 4、通知正文出现完整 `/family/<token>` 地址、领取页 200 且安全头齐全无脚本、桌面与 390px 无横向溢出、访问计数、二次确认撤销、撤销后 404 且不含持有人姓名、未知与畸形令牌同样 404、审计不含原始令牌。证据：`docs/operations/measurements/handoff-e2e-0.0.36-2026-12-25.json`；截图在 `docs/assets/screenshots/0.0.36/`。
- 真实 Chromium 全路由：18/18 通过，axe 0 违规，页面/API 0 错误，无横向溢出。证据：`docs/operations/measurements/live-browser-0.0.36-2026-12-25.json`。
- 归档：`packages/digilegacy-0.0.36-linux-x86_64.tar.gz`；同目录 `.sha256` 为准，归档内也有 `SHA256SUMS`。干净机演练 12/12 PASS；证据 `docs/operations/measurements/install-0.0.36-2026-12-25.json`。

### 边界

- 领取页跑在自托管实例上。这台机器关机、断网或服务没起时，家人打不开，只能等它恢复；DigiLegacy 不会把交付物作为附件发出去，也没有别处托管。
- 这条链接是 bearer 链接：拿到转发地址的人就能看，直到签到或手动撤销把它关掉。目前没有家属账号体系。
- 152 条平台政策仍是 `unverified`，不是官方口径；领取页开头会把这条提醒原样写给家人。
- 页面无法证明记录是最新的、完整的或具备法律效力；也还没有在项目外的真实家庭里试过。

## [0.0.35] - 2026-12-25

### 新增

- **家人演练（DOM-07）**：交付页新增「家人演练」区，站在家人视角回答六个固定检查项——找到交付包、看懂步骤、材料齐全、找到继承人或执行人、知道求助路径、能独立走完；每项选“能 / 不能”，并可留下卡点与改进建议。
- **服务端推导结果与背景**：服务端按答案推导 `passed / partial / blocked`，并记录涉及平台数（在用的资产按平台去重）、卡点数、耗时、语言，以及演练当时规划是否完整（有档案姓名、至少一位继承人、至少一条在用资产、已启用 DMS 触发）。
- **演练历史与对比**：保存后立即出现在历史里；有两次及以上记录时，直接对比最近两次——“比上次少 / 多 N 个卡点”或持平，并标出在规划不完整时留下的演练。
- **概览演练条**：概览页显示演练总次数、独立走通次数与最近演练时间，点击直达 `#drill`；从未演练时在「接下来」提示完成第一次家人演练。
- **契约**：`drills.list`（读，HTTP `GET /api/v1/drills`）与 `drills.record`（写、需审批边界、写 `drill.record` 审计，HTTP `POST /api/v1/drills`）；CLI 可通过 `invoke` 调用，两者都不暴露为 MCP 工具。
- **Schema v20**：把 v1 就存在、从未被任何命令写入过的空壳表 `drill_runs`（scenario / score / findings_json）替换为真正的演练记录表。升级只丢弃这张草稿表，其余表数据保留；表数仍为 32。

### 验证

- `./tools/verify.sh` exit 0：**219 Rust + 102 Web**；契约 **51 命令 / 23 工具 / 70 schema / 21 错误码**；schema **v20 / 32 表**。
- Web 构建：入口 92.26/95 KB，vendor 101.41/130 KB，单路由最大 22.48/24 KB；JS gzip **124.82/128 KB**，CSS **22.95/23 KB**，总 **147.77/151 KB**。体积预算因本次新增演练区而上调，并在 `tools/bench/budgets.json` 里写明了原因。
- 隔离库真实 API + Chromium：六题未答满不能保存、部分走通（2 个卡点、2 个平台）、独立走通、“比上次少 2 个卡点”、概览演练条、390px 无横向溢出、缺少写令牌返回 401、缺题返回 400 `INVALID_ARGS`、`drill.record` 审计行。证据：`docs/operations/measurements/drill-e2e-0.0.35-2026-12-25.json`；截图在 `docs/assets/screenshots/0.0.35/`。
- 真实 Chromium 全路由：18/18 通过，axe 0 违规，页面/API 0 错误，无横向溢出。证据：`docs/operations/measurements/live-browser-0.0.35-2026-12-25.json`。
- 归档：`packages/digilegacy-0.0.35-linux-x86_64.tar.gz`；同目录 `.sha256` 为准，归档内也有 `SHA256SUMS`。干净机演练 12/12 PASS；证据 `docs/operations/measurements/install-0.0.35-2026-12-25.json`。

### 边界

- 演练只记录家人视角的观察与卡点，不改动资产、继承人、释放链，也不读取任何凭证。
- 历史接口最多返回最近 50 次（`total` 仍为全量计数）；单次演练没有编辑或删除入口，保持记录不可篡改。
- `drills.record` 继续停在常规写令牌与审批边界之后，不通过 MCP 暴露给只读 Agent。

## [0.0.34] - 2026-11-22

### 新增

- **资产深度字段**：单条表单保留原有五个主字段，并通过“补充信息”展开账号/编号、权属份额、受益人、受益人联系方式、凭证位置、到期日、数量、单位八个选填字段；详情页如实展示，不补造空值。
- **估值口径**：新增市值、评估价、保额、待评估四种状态。切到“待评估”会清空金额，并在状态未改回前拒绝矛盾的非空金额。
- **类型筛选**：资产清单可按十五类筛选；翻页时保留类型与每页条数，不再退回全部。
- **保存并继续**：保存成功后保留资产类型与估值口径，清空名称、金额、平台等文本，表单不关闭，可直接录下一条。
- **草稿保护**：录入中的文本通过 `sessionStorage` 跨路由保留；回到资产页自动恢复并显示提示。带内容关闭会二次确认，“放弃草稿”才会真正清除。只有类型、没有文本的空表单不再误判为草稿。
- **归档后物理删除**：已归档资产可二次确认后永久删除；使用中的资产返回 `CONFLICT`，缺少 `confirm: true` 返回 `400`，成功删除写入 `asset.delete` 审计。

### 修复

- 资产局部更新不再把省略的 `platform` 重置为“未分类”、把省略的金额清零、把省略的备注清空；省略即保留，显式空串才清空。
- `valueStatus=unknown` 时强制清空金额，之后携带非空金额会被拒绝，避免“待评估但仍有数字”的自相矛盾。
- 详情页空估值标题区分“待评估”和“未填估值”，不再误写成“市值”。
- 删除确认的“取消”曾显示原始键名 `common.cancel`，中英文均已补齐。
- 删除确认条改为独占一行，不再挤在生命周期按钮旁。
- 到期日增加真实日期校验，`2026-02-30` 这类正则能过但不存在的日期会被拒绝。
- 估值补充负数、`NaN`、`inf` 拒绝；平台 80 字、备注 2000 字、列表状态白名单校验。
- CLI 的 `assets create/update` 补齐全部深字段参数；更新参数省略即保留，显式空串才清空。
- DELETE 路由补真实 router 测试：使用中删除失败、无 confirm 400、确认后 200、删除后 GET 404。
- `clean_drill.py` 的 schema 断言改为 19，避免 0.0.34 干净机演练误判失败。
- “更多字段”的 `+ / −` 改由 CSS 伪元素切换，压回 JS 预算，不为符号多留一个内联节点。

### 验证

- `./tools/verify.sh` exit 0：**211 Rust + 99 Web**；契约 **49 命令 / 23 工具 / 67 schema / 21 错误码**；schema **v19 / 32 表**。
- Web 构建：入口 87.36/88 KB，vendor 101.41/130 KB，单路由最大 22.48/24 KB；JS gzip **120.97/121 KB**，CSS **22.12/23 KB**，总 **143.09/144 KB**。
- 隔离库真实 Chromium：六条资产、类型筛选、深字段表单、保存并继续、草稿恢复、确认物理删除（列表 6→5、GET 404、审计有记录）。截图在 `screenshots-0.0.34-ui/`，完整记录见 `docs/zh-CN/operations/UX-ASSET-DEPTH-0.0.34-2026-11-22.md`。
- 归档：`packages/digilegacy-0.0.34-linux-x86_64.tar.gz`；干净机演练 12/12 PASS。同目录 `.sha256` 为准，归档内也有 `SHA256SUMS`。

### 调整

- Schema v19 给 `digital_assets` 增加 `ownership_share`、`credential_location`、`expires_at`、`quantity`、`unit`、`value_status` 六列，`value_status` 默认 `market`；表数仍为 32。
- `assets.delete` 已接入 HTTP、CLI 与平台命令，但不加入 MCP 工具；写操作继续停在平台审批边界。

### 边界

- 账号/编号与凭证位置只描述“是什么、放在哪”，不存口令、私钥或恢复码。
- 永久删除只对已归档资产开放；不提供批量删除、撤销窗口或“清空全部”捷径。


## [0.0.33] - 2026-11-22

### 修复

- **人民币写法**：`¥3,200`、`1,200,000`、`1.2万`、`50万`、`120万`、`3200元` 在提交前归一化为整数；`待评估`、`保额50万` 不再等后端返回“资产估值必须是数字”，表单内直接说明该怎么填。服务端仍存 `f64`，字段改为“估值（元）”并给出格式示例。
- **金额展示**：资产列表与详情标题显示 `¥3,200`、`¥1,200,000`，不再显示裸数字；空估值显示 `—`。
- **备注搜索**：界面写着“名称、平台或备注”，原 SQL 漏了备注。实测 `q=学费` 修复前 0 条、修复后 1 条；Rust 增加回归用例。
- **机构/平台文案**：`平台` 改为 `机构/平台`，示例改成银行或不动产登记中心，房产、保险、版权、身份类资产不再被硬套社交账号语境。
- **空估值重复类型**：列表副标题不再在空估值时重复一次类型；移动端隐藏类型列时仍保留一次类型。

### 验证

- 五位模拟用户（大三学生、自由插画师、中年家庭、个体商户、退休老人），16 条在用资产，覆盖 15 类；15 类另经真实单条表单逐类提交并由 API 复核。
- 空名称、仅名称保存、空平台、空估值、归档/恢复、390px 表单与列表、36 条批量建议均已在 Chromium 中走通。完整报告见 `docs/zh-CN/operations/UX-ASSET-ENTRY-2026-11-22.md`。

### 调整

- 验收：`./tools/verify.sh` exit 0；**204 Rust + 87 Web**；契约 **48 命令 / 23 工具 / 65 schema / 21 错误码**；schema v18 / 32 表；入口 83.07/84 KB，JS gzip 117.29/118 KB，CSS gzip 21.67/22 KB，总 gzip 138.96/139 KB。
- 不改 schema，不改契约形状。`value` 仍是数字；评估价、保额说明继续放备注，等“估值状态”字段设计后再进结构。

## [0.0.32] - 2026-11-22

### 新增

- **资产分类入口**：资产表单的 `kind` 从单个平铺下拉改为 11 个分组；新增金融资产、不动产、车辆/船舶、知识产权、企业经营、虚拟物品、会员/积分、身份/权益八类一等类型。
- **分类完整性测试**：Web 的 `model.test.ts` 会在某个 kind 漏分组或重复分组时失败；Rust 测试会为每个声明的 kind 创建一条资产。

### 调整

- 资产契约 enum 从 7 类扩到 15 类。原有 7 类的标识、含义和数据全部保留，只做加法，不需要迁移，schema 仍为 v18。
- Web 体积为 JS gzip 116.74 KB、总 gzip 138.39 KB；预算从 116/138 调整为 117/139 KB。

### 边界

- **负债和访问材料不是资产类型**：房贷不能计入资产总额，恢复码也不能变成可出售资产；两者保留为独立台账，本版不放假入口。
- 平台政策库仍是规则目录，不是用户资产清单。口径见 `docs/zh-CN/operations/ASSET-TAXONOMY.md`。

## [0.0.31] - 2026-11-22

### 新增

- **内置资源包**：Agent Harness 总览直接显示 23 个工具、6 条 MCP 目录、8 条内置 Skill；下方新增 MCP 目录，列出随包 `digilegacy-mcp` 与 Filesystem、MarkItDown、Memory、Sequential Thinking、Fetch 五个已核对条目，含来源、传输、真实命令与官方文档链接。
- **8 条数字遗产主题内置 Skill**：数字资产盘点、执行人交付手册、平台遗产政策核对、凭据与恢复材料交接、纪念与删除意愿、年度复核与演练、家属通知草稿、法律与管辖边界。前三条默认启用，全部可编辑/停用/删除。
- 本地模型卡片增加“内置目录”标识并写明：只预置元数据与下载地址，权重按需下载、不随包分发、不默认启用；补充 MiniCPM5-2B 基准背景与 Q4 重复循环提醒。

### 调整

- Schema v18 增加 `agent_skills.builtin`（仍为 32 张表）。v18 通过 migration ledger 只 seed 一次，删除后的内置 Skill 不会在重启时复活。
- Harness schema 增加 `skills.builtin` 与 `builtinMcp`。契约保持 **48 命令 / 23 工具 / 65 schema / 21 错误码**。

### 边界

- 随包 MCP 真实暴露 20 个只读/草稿工具；3 个写工具不通过 MCP 暴露，仍走平台审批。
- 平台 MCP 客户端只支持 HTTP JSON-RPC；内置/官方 stdio 条目在 UI 明确标注，需要外部 stdio 客户端或本地 HTTP 网关，不做假的一键连接。
- 内置 Skill 是提示词，不是法律意见，也不执行脚本。

## [0.0.30] - 2026-11-21

### 新增

- 设置新增第三个 Tab **Agent Harness**。读取 `agent.harness.status`，展示规划器来源/模型/端点主机/超时、运行与审批计数、token/成本、工具目录构成（总数、MCP 暴露、写工具、草稿工具）、MCP 服务器与 Skill 计数。所有数字来自存储或生成的工具注册表，没有占位开关。
- **MCP 客户端配置**：`mcp` 成为正式连接类型，地址与 Bearer 凭据加密保存且不回显；测试会执行 JSON-RPC `initialize` + `tools/list`，并返回发现的工具数。
- **Skill 注册表**：新增 `agent_skills` 表与 `skills.list` / `skills.upsert` / `skills.delete` 命令。启用的 Skill 指令会追加到规划器系统提示词（上限 12,000 字符）；平台不执行 Skill 内的脚本。

### 调整

- Schema v17 新增 `agent_skills`（32 张表）。契约扩至 48 命令 / 23 工具 / 65 schema / 21 错误码。
- 规划器新增带 Skill 上下界的调用；旧的 `plan_with_config` 保留为包装函数。

### 测试

- 新增 Skill 注册表/harness 状态一致性测试；规划器回归断言启用 Skill 的文本进入请求 system prompt。
- Agent Harness 路由加入 WCAG AA axe 门禁。

## [0.0.29] - 2026-11-21

### 新增

- 设置 → 连接的 LLM 类型新增“模型”输入框。模型名与加密的连接地址、凭据一起保存，连接列表会直接显示模型名和来源标签。
- 规划器优先读取已启用且地址、凭据、模型完整的已保存 LLM 连接；没有可用连接时才回退环境变量和 `data/models/active.json`。这样在界面里保存 Agnes 连接并测试通过后，规划器会真正使用它。

### 测试

- 新增连接回归：保存 Agnes 连接后，断言模型名出现在列表输出中，且凭据不会泄露。
- 新增规划器端到端回归：用本地 mock 的 OpenAI 兼容端点启动规划，断言请求体里发送的是已保存的模型名。

## [0.0.28] - 2026-11-21

### 调整

- 批量添加资产改为资产板块的第三个 Tab（资产清单 / 批量添加 / 平台政策），不再是从资产页跳出去、另带“返回资产”按钮的独立页面；`/assets`、`/assets/:id`、`/assets/discover`、`/policies` 各自只高亮对应 Tab。
- 交付页删除重复的“本次导出”列表。每张卡片已经包含生成文件、状态和下载动作；本地快照说明移到 API-first 边界说明旁。
- `tools/generate.mjs` 从 `Cargo.toml` 读取工作区版本生成 OpenAPI，发版改版本号时不会再漏掉契约版本。

## [0.0.27] - 2026-11-21

### 修复

- `GET /api/v1/exports/{job_id}` 在保险库锁定时不再返回文件，改为 `423 VAULT_LOCKED`。此前该路由绕过统一 dispatch 直接读文件，锁定实例仍会把已生成的报告暴露给任何知道 job id 的人。
- 法律文本、家人工具包在资产未匹配政策时不再输出空白：法律文本会列出未匹配资产并说明为何没有生成模板；家人工具包会为每个资产保留一张卡片，明确标注“尚未收录政策”，不再静默跳过。

### 文档

- 收紧中英文 README，只保留产品核心价值与可用的文档入口，移除宣传性表述；中文文档索引改为指向已有的运维和 ADR 页面。
- 新增 Cargo、npm 与 GitHub Actions 的 Dependabot 配置；CI 增加任务超时和重复运行取消。

### 测试

- 新增 HTTP 路由回归：配置保险库、锁定后请求导出路径，断言返回 `423`。
- 新增交付物回归：使用未匹配政策的资产，断言法律文本与家人工具包的兜底段落均渲染。
- 在 Chromium 中重跑第二轮全功能测试：连接新增/测试/编辑/删除、SMTP 探活、新建运行表单、审批通过/拒绝及拒绝必填理由、运行取消/重试、政策同步、四类交付物下载；并用真实已配置保险库数据库验证导出锁边界。

## [0.0.26] - 2026-11-21

### 修复

- 继承人邮箱、电话现在全链路保留：契约、Rust 输入输出、SQLite 新增/更新、HTTP API、生成的 mock 和规划页表单都已接通。修复前 API 能接收字段但 Serde 会静默丢弃，最终通知把继承人姓名当收件人，所有继承人的 SMTP 投递都失败。
- `GET /api/v1/notifications?limit=10` 改用类型化列表输入解析数字查询参数，不再返回 `INVALID_ARGS`。规划页调用的正是这个端点。
- 继承人邮箱校验会拒绝 `foo@`、`@bar.com`、`foo@bar` 这类畸形值；已保存邮箱仍可清空。
- 设置页“安全与数据”在 1280 px 下不再横向溢出；审计表滚动区域可用键盘聚焦和滚动。

### 测试

- 新增领域层和 HTTP 回归测试，覆盖继承人联系方式、非法邮箱和通知数字 limit。
- 用 SQLite 时间旅行重跑真实四阶段触发链，分别通过 SMTP 和 HTTPS 投递最终通知，并在 Chromium 中实测规划页表单与发送/重试按钮。

## [0.0.25] - 2026-11-21

### 修复

- `POST /api/v1/diagnostics/export` 现在与契约一致：服务端注册了路由，应用层 `dispatch` 也处理 `diagnostics.export`。修复前该 HTTP 端点返回“不支持”，文档里的 `invoke diagnostics.export` CLI 命令同样失败；只有专用命令 `diagnostics export` 可用。

### 测试

- 新增路由回归测试，真实调用 HTTP 端点并校验 `audit.valid` 与 schema 版本。
- 应用层单测改为走 `dispatch` 路径，不再直接调用方法。

[English](../../CHANGELOG.md) | 简体中文

## [0.0.24] - 2026-11-21

### 修复

- 启动时遇到损坏的 `data/models/active.json` 会直接删除，不再静默保留。运行时本来已显示未启用，但坏文件残留会给运维造成误导。
- 已完成校验的模型下载进度固定返回 `1.0`，不再停留在略低于 100% 的最后一次轮询值。

### 测试

- 新增“损坏 `active.json` 会被清理”的单测。
- 真实浏览器巡检加入设置根路径的桌面与 390px 移动端，覆盖本地模型面板本身，路由、横向溢出和 axe 检查共 16 条。

## [0.0.23] - 2026-11-21

### 调整

- 本地模型统一按“能力测试候选”呈现。删除“推荐”徽标、“默认”措辞和“默认 MiniCPM5-1B”文案；下载、启用、切换都交给用户选择。发布包不携带模型，也不会自动启用任何模型。
- 测试环境改为预装并启用 **MiniCPM5-2B**，对应要求的 2B 模型；本机 MiniCPM5-1B 文件已删除，目录里仍保留 1B 供想要轻量候选的用户自行下载。

### 测试

- 设置页和目录元数据中不再存在默认/推荐模型。
- 测试环境 API 显示 1B 为 `missing`、2B 为 `ready` 并处于启用状态；发布包不含模型文件。
- Rust workspace：**189 passed / 0 failed**；Web：**79 passed / 0 failed**。

## [0.0.22] - 2026-11-21

### 移除

- 从本地模型目录和设置页移除 **Spark-X2.5-1.7B**。它能加载并返回合法计划，但唯一差异化能力是原生 1M 上下文；当前 8K/16K 运行时和 2 核目标环境用不上，速度慢于 MiniCPM5-1B，质量定位又不如 MiniCPM5-2B 明确。
- 删除本机 `data/models/spark-x2.5-1.7b`，释放约 1.1 GB。该模型从未进入源码提交或发布包。

### 测试

- 新增目录断言：只保留 `minicpm5-1b` 与 `minicpm5-2b`，Spark 的下载和启用入口都不存在。
- Rust workspace：**189 passed / 0 failed**；Web：**79 passed / 0 failed**。

## [0.0.21] - 2026-11-21

### 修复

- 同一模型的并发启用由互斥锁串行化；两个并发请求都返回 200，指向同一 PID，只留下一个 sidecar。
- 本地规划器超时不再被悄悄压到 120 秒；本地模型默认 180 秒，可用 `DIGILEGACY_LLM_TIMEOUT_SECS` 调到 300 秒。
- 服务启动时若 `active.json` 的 PID 与端口都已失效，会删除这条过期记录，规划器不会再指向已停止的 sidecar；仍在监听的 sidecar 会保留。
- 英文设置页补齐“推荐”徽标、上下文标签、参数字符串和三款模型描述，不再在中英文之间混排。
- 平台 API 或本地模型路由不可达时，面板显示“暂不可用”的可读提示，不再直接暴露 `Unexpected end of JSON input`。

### 新增

- `DIGILEGACY_LOCAL_MODEL_CTX` 可配置 sidecar 上下文，范围 2,048–131,072，默认 8,192。9,028-token prompt 在 8K 下失败，调到 16K 后成功。

### 测试

- Rust workspace：**187 passed / 0 failed**；Web：**79 passed / 0 failed**；`./tools/verify.sh` OK。
- 已实测并发启用、损坏 `active.json`、幽灵 PID 清理、端口耗尽、只读模型目录、文件写配额、路径穿越和完整中英文界面，记录见 `docs/operations/measurements/local-models-functional-2026-11-20.md`。

## [0.0.20] - 2026-11-20

### 新增

- “设置 → 连接”加入本地模型目录。默认 **MiniCPM5-1B**：1.08B 参数、131,072 上下文、Apache-2.0、标准 Llama 架构，Q4_K_M 文件 688 MB。
- 每个模型都有真实下载按钮、进度轮询、`.part` 临时文件、流式 SHA256 校验和校验标记。服务端用 `curl` 从 ModelScope 下载，因为部分 TLS 指纹会被 CDN 拒绝。
- “启用”会启动 `tools/local_model_server.py` 这个最小 OpenAI 兼容 sidecar，并写入 `data/models/active.json`。未设置 LLM 环境变量时，规划器读取该文件，因此 Web、CLI、HTTP 都会自动使用已启用模型，不需要 Ollama，也不需要手工改环境变量。
- MiniCPM5-2B 作为质量档列出，并明确标注“实际 >2B”。Spark-X2.5-1.7B 作为严格 <2B 的长上下文实验项列出；本机 `llama-cpp-python 0.3.37` 已能加载并返回合法计划，但长上下文未压测，仍保留“实验运行时”标注。

### 修复

- 本地模型规划请求加入 JSON 语法约束，避免 1B 模型少写计划末尾的右括号。
- 服务重启后能通过 `active.json` 识别仍在运行的 sidecar；重复启用同一模型是幂等的，切换到另一个模型会按 PID 终止旧 sidecar。
- 启用失败不再一律返回 502：未知模型返回 `NOT_FOUND`，未完成文件返回 `CONFLICT`，SHA256 不匹配返回 `CORRUPT_DATA`。
- 校验增加文件大小检查，并在加载前重新计算 SHA256；伪造标记不能再让损坏文件显示为可用。
- sidecar 启动即退出时在下一次轮询就报错，不再空等 45 秒。
- Web 面板在下载结束后清除“下载中”提示；保存写令牌后按钮即时解锁。

### 测试

- 功能矩阵共 33 项，覆盖目录、鉴权、下载成功/重复/失败、SHA256 损坏、启用、切换、停止、重启恢复、PID 安全与规划器接入，全部通过；详见 `docs/operations/measurements/local-models-functional-2026-11-20.md`。
- 规划实测：MiniCPM5-1B 55 秒，MiniCPM5-2B 116 秒，Spark-X2.5-1.7B 83 秒；三者均返回合法 `assets.list` 计划。
- Rust workspace：**185 passed / 0 failed**；Web：**79 passed / 0 failed**。
- 真实 Chromium live smoke：14/14 路由通过，axe 0，页面异常 0，包含新的本地模型设置区。

## [0.0.19] - 2026-11-20

### 新增

- 恢复码解锁接入四条链路：`security.recover` 契约、`POST /api/v1/security/recover`、CLI `security recover` 与 Web 锁屏“使用恢复码”。恢复码从初始化输出中离线保存，解锁成功后只装载当前进程会话，不落盘。
- Web 锁屏保留主密码表单，增加恢复码模式切换；错误恢复码、空输入和限速分别显示本地化提示，成功后仍把焦点移到主区域。

### 安全

- `security.unlock` 与 `security.recover` 共享进程内失败限速：60 秒窗口内累计 5 次失败后锁定 30 秒，返回 `429 RATE_LIMITED`；锁定期间即使输入正确主密码也不放行。成功解锁会清零计数。
- 全局锁门禁的放行名单加入 `security.recover`，锁定时恢复码入口不会被 `VAULT_LOCKED` 误拦；其余命令仍返回 `423`。
- CLI 的 `security recover` 从标准输入读取恢复码，和 `security unlock` 一样只在当前进程生效；脚本仍可用 `DIGILEGACY_VAULT_PASSWORD` 解锁普通命令。

### 测试

- `tools/verify.sh` exit 0：**184 Rust + 79 Web**；契约 **44 命令 / 23 工具 / 60 schema / 21 错误码**；schema v16 / 31 表。入口 80.75/82 KB，JS gzip 104.95/105.2 KB，CSS gzip 20.22/21.1 KB，总 gzip 125.17/125.5 KB。
- 隔离保险库真实 API：锁定概览 `423` → 错误口令 `400` → 正确解锁 `200` → 概览 `200` → 再锁定后恢复码 `200` → 资产 `200`（1 条）→ 再锁定；连续 5 次错误口令为 `400/400/400/400/429`，限速期间正确口令仍为 `429`。证据 `security-recovery-0.0.19-2026-11-20.json`。
- CLI：锁定状态可读；无口令 `assets list` 返回 `VAULT_LOCKED`；带 `DIGILEGACY_VAULT_PASSWORD` 读到 1 条；`security recover` 成功，但进程退出后下一条命令仍被锁。真实 Chromium 覆盖密码、恢复码、再次锁定与 390px，axe 0、页面异常 0；14/14 真实路由和 9/9 视觉基线通过。

## [0.0.18] - 2026-11-20

### 新增

- 资产生命周期显式化：资产支持 `active` / `archived`，详情页可原地归档与恢复，CLI 增加 `assets update --status`。归档只从默认列表隐藏，不删除数据。
- 规划页可编辑：`plan.profile.set` 更新持有人姓名，`plan.heirs.set` 整表替换继承人，支持新增、编辑、排序、指定执行人与删除；两者返回最新的 `plan.get` 快照，并同时暴露到 CLI、HTTP 与 Web。
- 空态补齐下一步：资产真空态直接打开编辑器，筛选空结果清除筛选，自动化无运行记录时新建运行。
- 审批拒绝在 Web 表单与领域命令两侧都强制填写理由；控制台补上保存成功提示。

### 修复
- 离线 mock 模式下资产创建/更新会回显请求的名称与状态，无需真实 API 也能看到归档/恢复结果。
- 写令牌缺失提示统一指向 **设置 → 安全与数据**，与实际填写 `DIGILEGACY_API_TOKEN` 的位置一致。
- 服务端补挂契约声明的资产写路由：`POST /api/v1/assets` 与 `PATCH /api/v1/assets/{id}`。

### 安全

- 控制台锁定改为真实保险库会话，不再是本地布尔遮罩。`security.init` 由本地 CLI 引导 `security_config`，`security.unlock` 校验主密码并装载进程 DEK，`security.lock` 清除它；Web 锁屏只有在本地 API 接受口令后才放行。
- 已配置保险库且锁定时，应用层除 `security.status`、`security.unlock`、`security.lock` 外拒绝所有命令，读取返回 `423 VAULT_LOCKED`；Web 主壳不挂载，锁屏背后不会残留旧数据。
- 引导时把已有连接密钥与政策候选密文从旧文件/配置密钥迁移到保险库派生的域密钥。`security_config` 存在后，字段加密只从已解锁会话 DEK 派生，不再使用数据库密钥文件。
- Web 启动读取 `security.status`，锁定态隐藏控制台；解锁后把焦点移到主区域且不滚过顶栏；未聚焦的跳转链接完全隐藏。

### 测试

- `tools/verify.sh` exit 0：**182 Rust + 77 Web**；契约 **43 命令 / 23 工具 / 59 schema / 21 错误码**；schema v16 / 31 表。入口 79.72/82 KB，JS gzip 104.46/104.6 KB，CSS gzip 20.15/21.1 KB，总 gzip 124.61/124.8 KB。
- 隔离保险库库真实 API 演练：锁定状态、`423 VAULT_LOCKED`、错误口令 `400 INVALID_ARGS`、正确解锁 `200`、概览 `200`、再次锁定后资产 `423`。真实 Chromium 覆盖错误口令、成功解锁、再次锁定、390px 布局，axe 0 违规且无页面异常；14/14 真实路由与 9/9 视觉基线通过。

## [0.0.17] - 2026-11-20

### Security

- 可选 `DIGILEGACY_OUTBOUND_ALLOWLIST` 现在在连接 URL 校验时即生效，不再只等到探测时拒绝；不在表内的主机在 DNS 解析前就被拒绝。
- 出站 HTTP(S)、政策 feed 与 SMTP/IMAP 探针改为“解析一次、校验全部返回地址、连接钉住已验地址”。主机名不能第一次解析为公网通过检查、第二次解析为私网再连接。
- 即使打开 `DIGILEGACY_ALLOW_PRIVATE_NETWORK`，云元数据地址仍拒绝；运营商级 NAT、基准测试、保留与文档网段也一并拒绝。
- 新增可选 `DIGILEGACY_OUTBOUND_ALLOWLIST`：逗号分隔的主机 allowlist（`example.com`、`*.example.com`）；设置后不在表内的主机在 DNS 解析前即拒绝。
- 新增带版本号的 Linux 发布归档与 `install.sh`、`start.sh`、`stop.sh`、`uninstall.sh`。安装脚本升级时保留环境文件、不打印写令牌，保留数据时一并保留数据库密钥；干净机演练覆盖安装、诊断导出、检查点验证、卸载与重装读库。
- 出站客户端绕过环境 HTTP 代理。代理会绕开地址钉住、重新解析目标，因此这些连接探针明确不走代理。

### Operations

- 发布包新增同源 nginx server 块 `share/nginx/digilegacy.conf.example`：SPA 回退、`/api` 代理、哈希资源 immutable 缓存、`index.html` no-store 与安全头；已在 nginx 1.18.0 实测。
- 安装脚本在 `umask 077` 下显式把静态 Web、文档、nginx 样例与运维工具设为可读；否则非 root nginx worker 读不到 SPA。干净机演练新增精确权限断言。
- 新增政策来源预审 `tools/policies/source_audit.py` 与 152 行人工清单：报告 URL 是否存在、HTTPS、首页/深链、重复组与可达性，不改政策数据或 provenance。2026-11-20 首轮结果：150 条首页、2 条深链、17 组重复，152/152 仍需人工复核。

### Testing

- 新增真实浏览器路由冒烟：真实 API + Vue dev server + Chromium 146 覆盖 15 个路由/主题/视口组合，并在真实浏览器运行 axe WCAG A/AA/2.2 AA（含对比度），无页面异常、API 5xx 或横向溢出。首轮抓到并修复顶栏 2 个 `label-content-name-mismatch`，最终 axe 违规为 0；9 张视觉基线也复跑通过。

## [0.0.16] - 2026-11-20

### Added

- **设置 → 连接**新增可交接的账号接入引导：SMTP、Webhook、飞书、企业微信按钮会预填已有的加密连接表单，另有“复制填写说明”可直接发给账号本人。
- 新增 `docs/operations/CONNECTION-SETUP.md` 及中文镜像：列出各服务商需要的字段，明确平台写令牌与账号凭据分开交接，并给出测试后交回的检查清单。

### Accessibility

- 连接设置路由纳入全路由 axe 门禁，路由覆盖从 15 条增加到 16 条。

### Changed

- 账号引导使体积预算调整为：入口 82 KB、JS 总 gzip 103.1 KB、CSS gzip 21.1 KB、总 gzip 124.2 KB；单路由 24 KB 与 vendor 130 KB 不变，设置页路由 20.79 KB。

## [0.0.15] - 2026-11-20

### Added

- 新增只读 `GET /api/v1/metrics` JSON 快照：请求总数、状态码分类、并发中请求、延迟 p50/p95/p99/max 与延迟桶。不记录路径、姓名、标签或凭据；未知路由也计入。
- `digilegacy-cli diagnostics export --allow-write --json` 现在输出脱敏结构快照，包含 `audit.valid` 与各表行数。该契约命令此前只在清单里，没有接上实现。
- 新增可重复的 SLO 参考数据集（`seed_reference`）与严格容量脚本（`tools/bench/capacity.py`），在临时库上测真实 HTTP 读写。
- `docs/operations/measurements/` 记录容量与恢复演练证据：读 p95 9.54 ms / p99 11.09 ms，写 p95 3.70 ms，恢复到健康 158 ms，10,120 条审计有效。

### Changed

- SLO 与运行手册改用 `/api/v1/metrics`、`diagnostics export` 与 `security status` 测量，不再引用不存在的 metrics 端点。

## [0.0.14] - 2026-11-20

### Added

- 本地 CLI 新增 `security checkpoint`、`security checkpoints`、`security verify`：先做 WAL checkpoint，生成认证清单并写入 `backup.create` 审计；`security status` 现在能报告真实最近备份时间。
- 新增运维文档：暂定 SLO、月度可用性预算，以及启动、日常检查、备份、离线恢复、升级与常见故障的运行手册。
- 运行手册明确不提供在线 `security restore` 命令：覆盖在线数据库必须人工、离线执行。

## [0.0.13] - 2026-11-20

### Added

- 新增 5 个确定性模糊测试目标，随 `cargo test` 每次执行：外部 URL 校验、恢复码归一与封印解析、纸质份额解码、KDF 参数解析、HTML 转义。
- 固定种子共 45,000 组输入，失败可复现；安全 crate 原本已依赖 `rand`，render crate 仅新增 dev-dependency，生产依赖图不增加。

## [0.0.12] - 2026-11-20

### Added

- 新增轻量视觉回归基线：9 张固定视口 WebP，覆盖桌面亮色、桌面暗色与 390px 移动端概览；整套约 **292 KB**，不进入 `tools/verify.sh`，作为发布前人工门禁。
- `tools/visual/regress.py` 在加载前冻结时钟与语言，失败时只写单张 diff；允许 0.4% 像素差异，避免有损 WebP 重编码产生噪声。

### Fixed

- 窄屏页面标题不再被挤成每行两三个字：700px 以下页头改为纵向堆叠，操作按钮落到文案下方，展示标题降到 `clamp(28px, 8vw, 36px)`。

- 修移动端页头后预算小幅上升：入口 79.24 / 80 KB、vendor 99.50 / 130 KB、JS 总 gzip 101.13 / 101.15 KB、CSS 20.92 / 21 KB、总 gzip 122.04 / 122.1 KB；JS 总与总 gzip 各放宽 0.05 / 0.1 KB，入口、vendor、CSS 未放宽。

## [0.0.11] - 2026-11-20

### Accessibility

- 新增全路由 `axe-core` 门禁：15 条 Web 路由在数据落定后按 WCAG 2.0/2.1/2.2 A/AA 标签扫描，覆盖概览、资产、政策、发现、资产详情、规划、交付、自动化、新建运行、运行详情、工具、审批、两个设置分区和 404。
- 工具目录的权限筛选下拉框与搜索框补齐可访问名称；扫描只发现这一处 `select-name` 违规，修复后 15/15 通过。
- Web 测试增至 **66**；契约不变 **39 命令 / 23 工具 / 56 schema / 21 错误码**。
- 预算：入口 79.24 / 80 KB、vendor 99.50 / 130 KB、JS 总 gzip 101.09 / 101.1 KB、CSS 20.85 / 21 KB、总 gzip 121.94 / 122 KB。
- 边界：jsdom 中的 axe 不计算真实颜色对比度，对比度仍由令牌测试兜底；真实浏览器亮暗检查、读屏人工验收和视觉回归基线仍未完成。

## [0.0.10] - 2026-11-20

### Changed

- 版本号统一为 `0.0.x` 三段式；此前 `0.9.0-m5x` 标签保留为历史记录，不再用于新构建。

### Accessibility

- 壳层新增本地化“跳到主要内容”链接和“主导航”标签；移动导航改为模态抽屉：打开时焦点进入关闭按钮，背景 `inert`，`Escape` 关闭，关闭后焦点回到菜单按钮；关闭状态下用 `visibility: hidden` 移出 Tab 顺序。
- 亮色主题的 `muted`、`clay`、`amber` 与暗色主题的 `clay` 调整到 WCAG AA 对比度；新增设计令牌测试，亮暗各 15 组前景/背景组合均要求 **≥ 4.5:1**。
- 新增 `axe-core` 开发期门禁：壳层、Agent 抽屉、命令面板、锁定层按 WCAG 2.0/2.1/2.2 A/AA 标签检查；移动导航另有键盘回归测试。
- Web 测试增至 **51**；契约不变 **39 命令 / 23 工具 / 56 schema / 21 错误码**。
- 预算：入口 79.16 / 80 KB、vendor 99.50 / 130 KB、JS 总 gzip 101.07 / 101.1 KB、CSS 20.85 / 21 KB、总 gzip 121.93 / 122 KB；JS 总预算从 101 调到 101.1 KB，其他未放宽。
- 边界：axe 只覆盖壳层和三个弹层，未覆盖全部业务路由；完整全路由 axe、视觉回归基线和读屏人工验收仍在 M6 待办。

## [0.0.9] - 2026-11-20

### Accessibility

- 新增共享 `useDialogFocus`：Agent 抽屉、命令面板和锁定层打开时把焦点移入弹层，`Tab` / `Shift+Tab` 在弹层内循环，关闭后焦点回到触发按钮。
- 锁定层初始焦点落在解锁按钮；命令面板初始焦点落在搜索框；Agent 抽屉初始焦点落在面板本身。

## [0.9.0-m5f] - 2026-11-20

### Fixed

- 新增本地 rustls SMTP 服务器联调：STARTTLS 与隐式 TLS 均完成真实握手、证书校验、TLS 后 `EHLO`、`AUTH PLAIN`、`MAIL/RCPT/DATA` 和中文正文投递。
- SMTP 行读取从逐字节 Latin-1 字符拼接改为按原始字节解码 UTF-8，避免中文正文在测试服务器与错误响应中被拆坏。

## [0.9.0-m5e] - 2026-11-20

### Security

- 出站连接与政策端点增加统一地址校验：拒绝云元数据、链路本地和私网字面地址；回环地址保留给本地开发，局域网部署需显式设置 `DIGILEGACY_ALLOW_PRIVATE_NETWORK=1`。
- `policies.sync` 在拉取远端 feed 前复用同一校验，避免候选审核链路被用来访问内网服务。
- 签名政策 feed 增加真实本地 HTTP 测试：HMAC 校验、篡改拒绝、`If-None-Match`/304 链路均有覆盖。

## [0.9.0-m5d] - 2026-11-20

### Added

- `policies.sync`：HTTP `POST /api/v1/policies/sync`、CLI `policies sync`；write + approval required + audit，MCP/Agent 不暴露。远端 feed 优先取已启用 saved `policy` 连接，回退 `DIGILEGACY_POLICY_URL/TOKEN`；支持 cursor、`If-None-Match/304`、Bearer；拉取只写候选，不自动修改政策库。
- `policies.candidates.list`：HTTP `GET /api/v1/policies/candidates`、CLI `policies candidates`；只读分页，返回待审/冲突候选、字段级 diff、内容哈希、最近同步时间/状态/错误；新增 MCP 只读工具。
- `policies.candidate.decide`：HTTP `POST /api/v1/policies/candidates/{id}/decide`、CLI `policies candidates decide`；write + approval required + audit。批准才解密 payload 落库，保留 `created_at`、更新 `updated_at`，provenance 强制回 `unverified` 并写入“同步候选已批准；内容已更新，来源需重新核对”；拒绝只改候选状态。
- schema v16 / 31 表：新增 `policy_sync_state` 持久化 source/cursor/etag/lastSyncAt/lastStatus/lastError；`policy_candidates(status, fetched_at)` 加索引。领域层新增 19 字段级 diff、平台 + SHA-256 内容去重、provenance 已验证时的冲突候选。
- 集成层 `fetch_policy_sync`：HTTPS 或仅 localhost HTTP、禁用重定向、20s 超时、`If-None-Match`、Bearer、`x-digilegacy-signature` HMAC-SHA256 校验（`sha256=<hex>`、`sha256:<hex>` 或裸 hex），签名缺失/无效 fail closed；新增 3 个签名/端点单测。
- Web 政策页：同步条、上次同步本地化时间、待审核/冲突计数、候选卡片、字段级 diff、批准/拒绝、busy 态；无候选隐藏面板；移动端 390px 与亮/暗主题适配。

### Changed

- Web 版本 `0.9.0-m5d`；政策文案拆到 `content/i18n/policies/` 命名空间，Policies 路由仍懒加载；`tools/arch-check.mjs` 更新为 39 命令 / 23 工具 / 56 schema / 21 错误码。
- 新增错误码 `PROVIDER_UNCONFIGURED`（HTTP 409 / cliExit 3 / `error.providerUnconfigured`）；401/403 映射 `PROVIDER_AUTH`，429 `RATE_LIMITED`，5xx `PROVIDER_ERROR`，超时/网络分别 `TIMEOUT/NETWORK`。
- JS gzip 预算 100 → 101 KB、总 gzip 121 → 122 KB；entry 80、vendor 130、route 24、CSS 21 未放宽。
- CLI `policies provenance --allow-write` 恢复真实写入路径；CLI 实测 `policies candidates`、`policies sync`（304）、`policies decide`、`policies provenance` 均通过。

### Fixed

- Axum 候选列表查询参数改为显式字符串解析，避免 `invalid type: string "20", expected i64`。
- 政策列表两处动态 provenance 标签改用 `tp()`，不再显示 `policies.provenance.unverified` 原始 key。
- 候选 diff 行改为紧凑两列；上次同步时间从原始 ISO 串改为 `formatDateTime` 本地化显示。

### Verification

- `./tools/verify.sh` exit 0：**158 Rust + 10 Web**；契约 **39 命令 / 23 工具 / 56 schema / 21 错误码**；schema v16 / 31 表；workspace members=12。
- 预算：入口 **77.27 / 80 KB**、vendor 99.50 / 130 KB、JS gzip **100.35 / 101 KB**、CSS gzip **20.81 / 21 KB**、总 gzip **121.15 / 122 KB**；Policies 路由 15.88 / 24 KB。
- HTTP 端到端：保存 `policy` 连接 → 同步入队 1 个候选（`changed=1/queued=1/conflict=0`）→ 政策详情未变 → 候选列表返回字段 diff → 批准后落库且 provenance=`unverified`；第二次同步返回 304，feed 收到 `if_none_match=feed-etag-*`。
- Web 端到端：候选 2 页面批准后政策 notes 更新；候选 3 页面拒绝后政策不变；空候选面板自动隐藏；候选 4 展示字段 diff、390px 无横向溢出、亮/暗主题与移动端通过。
- CLI 端到端：`policies candidates --status all` 返回真实候选；`policies sync --allow-write` 返回 `notModified=true`；`policies decide 4 --action reject` 返回 rejected 且政策不变；`policies provenance 1 --status unverified --allow-write` 写回成功。

## [0.9.0-m5c] - 2026-11-20

### Added

- `connections.upsert` / `connections.delete`：HTTP `POST /api/v1/connections`、`DELETE /api/v1/connections/{id}`；CLI `connections save/delete`；MCP/Agent 不暴露。新增 `connection.upsert.input.json`、`connection.output.json`、`connection.delete.output.json`，错误码 `CONFIG_KEY_MISSING`（HTTP 409）。
- 连接配置密钥：`DIGILEGACY_CONFIG_KEY_FILE` 的 32 字节密钥；缺省由 `DIGILEGACY_DB_KEY_FILE` 经 HKDF 派生（域标签 `digilegacy/connection-config/v1`）；两者都缺失时写接口拒绝。配置以 `enc:v2` 整体加密，读模型不回显 endpoint/token/username/from/security。
- 连接来源枚举改为 `env | stored`；环境连接只读，改/删返回 `CONFLICT`；新增同类型同标签冲突，编辑必须带 id，不能改变 kind。
- Web Settings → 连接页：新增/编辑/删除表单，凭据只写不读，环境行只读，测试按钮，`CONFIG_KEY_MISSING`/写令牌缺失提示；390px 单列布局与亮/暗主题适配。
- `core/integrations` 新增 `SmtpTarget` / `send_smtp`：隐式 TLS、STARTTLS、明文、AUTH PLAIN、UTF-8 主题 base64、正文 CRLF 与 dot-stuffing；rustls + 系统 CA。
- 通知投递新增 `NotificationTarget::Smtp`：优先已启用 saved SMTP 连接，回退 `DIGILEGACY_SMTP_HOST/PORT/USERNAME/PASSWORD/FROM/SECURITY`；`DIGILEGACY_NOTIFY_CHANNEL=smtp` 可显式选择；自动顺序为 saved HTTP → env HTTP → SMTP。
- 新增本地明文 SMTP server 单测与 saved SMTP 配置解析/通知投递单测；`connections.test` 读取已保存连接的加密配置取 endpoint/token，无存储行仍可 ad-hoc，不写回。

### Changed

- Web 版本 `0.9.0-m5c`；Settings 路由新增连接管理 UI，入口预算仍 80 KB，JS gzip 预算 97 → 100 KB，总 gzip 118 → 121 KB。
- `tools/arch-check.mjs` 契约计数更新为 36 命令 / 22 工具 / 49 schema / 20 错误码。

### Fixed

- 删除连接后使用 `reload` 刷新列表，避免静默刷新留下旧行。
- 环境连接测试不再带 `id` 走存储配置读取，改为 ad-hoc 探针，避免 `config_enc='env'` 被误当加密 JSON。
- SMTP EHLO 只在明文/TLS 路径发送一次；STARTTLS 路径在 TLS 握手后重发；IPv6 主机连接地址加 `[]`。

### Verification

- `./tools/verify.sh` exit 0：**146 Rust + 10 Web**；契约 **36 命令 / 22 工具 / 49 schema / 20 错误码**；schema v15 / 30 表；workspace members=12。
- 预算：入口 **79.31 / 80 KB**、vendor 99.50 / 130 KB、JS gzip **98.75 / 100 KB**、CSS gzip **20.50 / 21 KB**、总 gzip **119.25 / 121 KB**。
- HTTP 实测：保存 SMTP 连接返回 `source=stored`，列表不回显 token；探针 `TCP 已连接` 并回写 `ok`；环境连接只读；无配置密钥返回 `CONFIG_KEY_MISSING`；Web 表单新增/编辑/删除、390px 与暗色主题通过。
- SMTP 端到端：已保存 SMTP 连接投递 1 条 outbox 到本地 sink，sink 收到中文主题/正文，outbox 置 `sent`；手动发送返回 `sent=0/pending=0`。
- 未做真实 STARTTLS/TLS 服务器联调；当前只验证安全模式解析、TLS 客户端编译与本地明文链路。

## [0.9.0-m5b] - 2026-11-19

### Added

- `connections.list` 只读连接健康页与 `connections.test` 写权限真实探针：LLM / 政策 / SMTP / IMAP / 心跳 / 通用 Webhook / 飞书 / 企业微信 8 类。
- 环境变量连接以 `config_enc='env'` 仅存元数据；`core/domains/src/connections.rs` 提供列表、单条读取、健康回写和环境种子；读模型不返回配置。
- 通知通道扩展：通用 Webhook 保留原 payload；飞书 `msg_type=text`；企业微信 `msgtype=text`；`DIGILEGACY_NOTIFY_CHANNEL` 显式选择，未设置时按已配置 URL 自动选择。
- Web 设置连接页：写令牌、连接列表、来源、最近检查、状态、失败原因、单行测试按钮、成功/失败提示。
- CLI `connections list/test`；MCP 仅暴露只读 `connections.list`；HTTP `GET /api/v1/connections` 与写 token 保护的 `POST /api/v1/connections/test`。

### Fixed

- `connections.test` 从 `network` 权限改为 `write`，HTTP 走 `DIGILEGACY_API_TOKEN`，避免网络命令被 HTTP 永久 403，同时保留出站探针的显式授权。
- reqwest blocking 探针改在普通 OS 线程创建/销毁，修复从 Tokio `spawn_blocking` 关闭内部 runtime 时的 panic；HTTP 测试返回完整 JSON，不再空响应。
- 探针错误统一脱敏 URL，防止 Webhook token 进入 `last_error`、列表或审计；成功状态不保留 `HTTP 200` 作为错误文本。
- 启动时只启用当前环境可见的通道，不用 CLI 的局部环境反向停用服务端已存在连接。

### Verification

- `./tools/verify.sh` exit 0：**138 Rust + 10 Web**；契约 **34 命令 / 22 工具 / 46 schema / 19 错误码**；schema v15 / 30 表。
- 实测 Webhook 探针返回 `ok · HTTP 200` 并回写 `last_status=ok`；Connections 页面桌面与 390px 移动端均无横向溢出，移动端 `scrollWidth=390`。
- 实测飞书与企业微信各投递 1 条真实文本 payload，发件箱置 `sent`；通知测试行与临时通道元数据已清理。
- 预算：入口 **78.85 / 80 KB**、vendor 99.50 / 130 KB、JS gzip **96.84 / 97 KB**、CSS gzip **20.24 / 21 KB**、总 gzip **117.08 / 118 KB**。

## [0.9.0-m5a] - 2026-11-19

### Added

- 新增 `notification_outbox`（schema v15 / 30 表）：final 触发阶段持久化通知，唯一约束 `(trigger_event_id, recipient)`。
- `core/domains/src/notify.rs`：收件人解析（紧急联系人/主继承人/执行人，邮箱优先）、去重、无接收人 `blocked`、pending/sent/failed 状态机。
- `notifications.list/send`：HTTP/CLI/Web 接入；后台 worker 每 60 秒处理 pending；`retryFailed` 可将 failed 行重新排队；`DIGILEGACY_WEBHOOK_URL` + 可选 Bearer token。
- Web 规划页“最终通知”发件箱：状态、失败原因、手动发送、未配置提示；CLI `notifications list/send`；MCP 只读列表。

### Fixed

- `POST /api/v1/notifications/send` 使用 `spawn_blocking` 执行 blocking webhook client，避免 Tokio 运行时 drop panic；实测发送成功。
- 发送结果 `pending` 改为查询真实剩余量，不再受 50 条批次上限影响。
- 诊断测试与 schema v15 / 30 表同步。
- UI 里程碑标识更新为 M5；入口预算 76 → 80 KB，总 gzip 仍 115.42 / 118 KB。

### Verification

- `./tools/verify.sh` exit 0：**131 Rust + 10 Web**；契约 **33 命令 / 21 工具 / 45 schema / 19 错误码**；schema v15 / 30 表。
- v14 数据库重启自动迁移 v15；final 评估生成 2 条通知；mock webhook 2 条成功并写审计；无 webhook 时 `configured=false`，无 panic。
- Web 1920 桌面与 390px 移动端通知卡片无横向溢出。

## [0.8.9-m4i] - 2026-11-19

### Changed

- 新增 `AssetEditor`：资产新增/编辑共用一套字段、校验、提交与样式，替换两处重复表单。
- 新增 `features/assets/model.ts`：统一 `ASSET_KINDS`、`assetKindKey` 与 `draftFromAsset`。
- 新增 `shared/format.ts`：统一 `formatDate` / `formatDateTime`，替换资产、规划、审批、运行、自动化页面的 5 处重复实现。
- 资产详情移除重复说明块；资产页移除重复模式胶囊；编辑时隐藏“编辑资产”按钮。
- 移动端资产表隐藏类型/平台/更新时间列，首列副标题补类型，取消 720px 固定最小宽度，避免横向溢出。
- 删除未使用的 `/deliverables/:id` 占位详情路由与 `ScaffoldView`，移除对应死翻译键；概览运行说明改用 `overview.runtime.note`。
- 版本 `0.8.9-m4i`；契约与 schema 不变。

### Verification

- `./tools/verify.sh` exit 0：127 Rust + 10 Web；契约 31/20/41/19；schema v14/29。
- 预算：入口 75.51 KB / 76 KB、JS 94.48 KB / 97 KB、CSS 19.74 KB / 21 KB、总 114.22 KB / 118 KB。
- 实测共享资产编辑器在资产页与详情页均可打开，创建/编辑逻辑保持。

## [0.8.8-m4h] - 2026-11-19

### Added

- `content/assets/catalog.json`：8 个分类、36 条资产建议，包含中英文名称/理由、类型与平台。
- `assets.discover`：按分类/关键词读取建议，按现有资产 name+platform 标记 `exists`；只读，MCP/Agent 可调用。
- `assets.bulkCreate`：预校验后批量创建，最多 50 项；同名同平台自动跳过；返回 `created/skipped/items`，写 `assets.bulk_create` 审计。
- Web `/assets/discover`：三步资产发现向导，分类卡片、建议勾选、已入库禁用、确认清单、成功统计；资产页增加“发现向导”入口。
- CLI `assets discover --category --q`、`assets bulk-create --file <json> --allow-write`。
- HTTP `GET /api/v1/assets/discover`、`POST /api/v1/assets/bulk`。

### Changed

- 契约扩至 **31 命令 / 20 工具 / 41 schema / 19 错误码**；schema 仍 v14 / 29 表。
- Web 预算调整为入口 76 KB、JS gzip 97 KB、CSS gzip 21 KB、总 gzip 118 KB。

### Verification

- Rust 127 项、Web 10 项通过；`./tools/verify.sh` exit 0。
- HTTP：无 token 批量写 401；带 token 首次 `created=2`，重跑 `created=0/skipped=1`。
- CLI：`assets discover --category finance` 返回 6 条；批量文件导入成功 1 条；无 `--allow-write` 被拒绝。
- Web：实测“资金账户 → 微信零钱/支付宝余额 → 确认”成功新建 2 条；再次进入显示“已在库”且不可勾选。
- 预算：入口 74.68 KB / 76 KB、JS gzip 95.86 KB / 97 KB、CSS gzip 20.30 KB / 21 KB、总 gzip 116.17 KB / 118 KB；发现页路由块 8.72 KB。

### Known limits

- 目录是静态建议，不是网络扫描；不会自动发现真实账号。
- 批量导入仅接受 JSON 文件，不解析 CSV/Excel；同名同平台按精确匹配跳过。
- 发现向导只创建资产记录，不写入凭据、估值或继承人；导入后仍需逐条补充。
- 一次最多 50 项；建议内容更新需改 `catalog.json` 并重新构建。

## [0.8.7-m4g] - 2026-11-19

### Added

- schema v14：`trigger_events` 事件表，`dms_config` 增加 `triggered_at` / `trigger_stage`；29 表。
- `trigger.configure`：开关、签到间隔（1..365 天）、暂停/恢复（0..3650 天）；暂停或关闭会中止当前触发。
- `trigger.evaluate`：按 stage1/stage2/stage3 等待期推进到最终阶段，阶段推进幂等，只写一次事件。
- `trigger.events.list`：只追加触发时间线，支持游标分页；MCP 只暴露读取。
- `trigger.checkin` 清空触发状态并写入 `checkin` 事件；签到后重新布防。
- HTTP `PATCH /api/v1/trigger`、`POST /api/v1/trigger/evaluate`、`GET /api/v1/trigger/events`、`POST /api/v1/trigger/checkin`。
- CLI `trigger configure / evaluate / events`。
- Web 规划页：启用开关、间隔输入、保存、暂停/恢复、评估、阶段/暂停至/事件时间线。
- server 启动 30 分钟 DMS 自动评估线程；仅在状态或阶段变化时写 `trigger.evaluate.auto` 审计。

### Changed

- `plan.get` 的 trigger 增加 `pausedUntil`、`triggeredAt`、`stage`；状态枚举增加 `triggered`。
- 契约扩至 **29 命令 / 19 工具 / 37 schema / 19 错误码**。

### Verification

- Rust 123 项、Web 10 项通过；`./tools/verify.sh` exit 0，日志 `/tmp/digilegacy-verify-m4g.log`。
- HTTP 实测：无 token 配置 401；带 token 配置 `armed`；过期签到评估 `triggered/stage=1`；事件返回 `stage1`；签到后 `armed`、`triggeredAt=''`。
- Web 实测：暂停 7 天显示 `paused` + 暂停至；恢复、评估、时间线可用。
- CLI 实测 `trigger configure/evaluate/events`。
- 预算：入口 70.41 KB / 72 KB、JS gzip 91.85 KB / 93 KB、CSS 18.78 KB / 19 KB、总 gzip 110.63 KB / 112 KB。

### Known limits

- 自动评估只在平台进程运行期间生效；关机期间不会触发。
- 外部通知/邮件发件箱尚未接入；事件只落本地时间线。
- stage 等待期使用 `dms_config.stage1_wait_days / stage2_wait_days / stage3_wait_days`，暂未提供逐阶段配置 UI。

## [0.8.6-m4f] - 2026-11-19

### Removed

- 删除 `legacy/` 整个旧应用目录（280 个 tracked 文件，本地约 390MB），不再保留旧源码、旧文档、旧脚本、旧截图。
- 删除 `apps/desktop` 桌面空壳入口；工作区从 13 个成员收敛到 12 个，产品明确为 API-first 平台，只保留 server/CLI/MCP/Web。
- 清理 `.gitignore`、`.gitattributes` 中旧 `digilegacy/src-tauri`、旧 e2e、旧桌面产物路径。
- 更新 README、ARCHITECTURE、CONTRIBUTING、SECURITY、ADR-0004 与计划文档中“legacy 暂存参考”的表述。

### Kept

- `legacy_import` 保留：它是旧备份导入能力，不是旧应用代码；用于 v4/v5 备份迁移，有独立测试。

### Verification

- Rust 119 项、Web 10 项通过；`./tools/verify.sh` exit 0，日志 `/tmp/digilegacy-verify-m4f.log`。
- 工作区 12 个成员；契约 26 命令 / 18 工具 / 33 schema / 19 错误码不变。
- 预算：入口 68 KB、JS gzip 91 KB、CSS 19 KB、总 gzip 110 KB。
- `legacy` 目录和 `apps/desktop` 已不再存在。

## [0.8.5-m4e] - 2026-11-19

### Added

- `plan.get` 新增 `trigger.lastCheckIn` / `nextCheckAt`，由 `dms_config.last_check_in` 与等待天数推导。
- 规划页“完成签到”：调用 `trigger.checkin`，成功提示并静默刷新；写令牌缺失时给出明确提示。
- 签到页展示上次/下次签到时间与触发计时说明。

### Changed

- `plan.output` schema 触发链字段补齐；Web `Plan` 类型同步。
- 版本 `0.8.5-m4e`。

### Verification

- Rust 119 项、Web 10 项通过；全仓 verify 通过。
- 浏览器实测：无令牌时提示写令牌；带令牌签到成功并显示“已签到”时间。
- 预算：入口 68 KB、JS gzip 91 KB、总 gzip 110 KB。

### Known limits

- 签到不会自动启用 DMS；启用/暂停仍由安全设置管理。
- 尚无触发链阶段时间线/邮件发件箱界面。

## [0.8.4-m4d] - 2026-11-19

### Added

- schema v13：`agent_run_log.cancel_requested`，支持运行中协作取消；仍 28 表。
- `agent.runs.cancel` 对 running 返回 `cancelling` 并置位；`waiting_approval` 仍即时取消并过期审批。
- 执行器在步骤边界检查取消标志，保留已完成步骤、取消未执行步骤并写审计；`succeeded` 落库受取消条件保护。
- Web `RunStatus` 增加 `cancelling`，运行详情显示“取消中…”并禁用重复取消。

### Changed

- 运行状态机新增 `cancelling`；契约 schema 同步。
- 版本 `0.8.4-m4d`。

### Verification

- Rust 119 项、Web 10 项通过；全仓 verify 通过。
- schema v13 / 28 表；Store 15 项测试全绿。
- Application：running 取消返回 `cancelling`；`execute_from` 在取消置位后直接落 `cancelled`，未执行工具。
- 预算：入口 68 KB、JS gzip 90 KB、总 gzip 110 KB。

### Known limits

- 协作式取消只在步骤边界生效，单个长工具调用不能被强制抢占。
- 后台 `agent.resume` Job 仍只有 queued 可取消。

## [0.8.3-m4c] - 2026-11-19

### Added

- `queryCache`：读请求 10 秒 TTL、同 key 并发去重、成功才缓存、按域前缀失效。
- 侧栏 hover/focus 路由 chunk 预取，保持首屏最小加载。
- `queryCache` 4 项前端测试：TTL 命中、并发去重、失败不缓存、前缀失效。

### Changed

- `platformClient` 稳定读命令接入缓存；运行/Job 详情显式绕过缓存，避免轮询假实时。
- 写命令按域失效 `assets/policies/agent.runs/agent.approvals/jobs/overview/agent.usage`，并统一失效 `audit`。
- 版本 `0.8.3-m4c`。

### Verification

- Web 测试 10 项通过；Rust 117 项通过；全仓 verify 通过。
- 预算：入口 68 KB、JS gzip 90 KB、总 gzip 110 KB。

### Known limits

- 外部 CLI/Agent 写入不会主动清浏览器缓存，仪表盘数据最多滞后 10 秒。
- 运行中任务协作式取消仍未实现。

## [0.8.2-m4b] - 2026-11-19

### Added

- `agent.usage.summary`：按周期汇总规划 token/成本、运行数、按日与按模型数据；输入 `days` 1..90，默认 30。
- HTTP `GET /api/v1/agent/usage`、CLI `usage summary --days 30`。
- Web 自动化页“用量”卡：规划数、运行数、token、成本、模型明细与未定价提示。

### Changed

- 契约扩至 **26 命令 / 18 工具 / 33 schema / 19 错误码**；`arch-check` 同步。
- 版本 `0.8.2-m4b`。

### Verification

- Rust 测试 **117 项**（domains 14、application 16）；全仓 verify 通过。
- 领域测试证明 token 只从 `agent_plan_log` 汇总，运行继承 token 不双计。
- Application 测试：120-token 计划启动运行后汇总仍为 120，`plans=1/runs=1`。

### Known limits

- 只汇总规划器用量，工具执行成本未计。
- 无 CSV/账单导出；`byDay` 按 UTC 切分。

## [0.8.1-m4a] - 2026-11-19

### Added

- `agent_plan_log`（schema v12，28 表）：记录每次规划调用的模型、输入/输出 token、成本与定价状态。
- `agent.runs.plan` 返回 `planId` 与 `usage`；`agent.runs.start` 支持 `planId`，把用量继承到 `agent_run_log`。
- 运行列表/详情返回真实 `tokens`、`tokensIn`、`tokensOut`、`costMicros`、`usagePriced`、`planId`。
- Web 新建运行页展示规划 token/成本；运行详情新增“用量”卡；未配置单价时明确显示“成本未配置”。

### Changed

- schema v12：`agent_run_log` 增加 `tokens_in`、`tokens_out`、`cost_micros`、`cost_priced`、`plan_id`。
- 版本 `0.8.1-m4a`。
- 契约 schema 扩展 `runs.plan.output`、`runs.start.input`、`run.detail.output`。

### Fixed

- 运行详情在切换不同 Run 时，SSE 可能继续挂在旧 `runId`；改为同时监听 `runId` 与状态，切换后立即重建事件流。
- `jobs.cancel` 先读后写存在竞态：Worker 恰好在读后领取任务时可能返回“取消成功”但实际未取消；改为条件 UPDATE 并检查影响行数，冲突返回 `CONFLICT`。
- `claim_next` 未检查 UPDATE 行数，两个 Worker 竞争同一 queued job 时可能重复执行；领取失败直接返回空，不再执行。
- `planId` 只校验存在、不校验 task，可能把 A 任务的规划成本挂到 B 运行；现在 task 不匹配返回 `INVALID_ARGS`。
- 规划器 usage 兼容 `input_tokens` / `output_tokens`，不再只认 `prompt_tokens` / `completion_tokens`。

### Verification

- Rust 测试 **115 项**（application 15、agent 4）；全仓 verify 通过。
- HTTP E2E：plan `321/87` tokens、`costMicros=495`；run #3 继承 `408 tokens`、`¥0.000495`。
- Web E2E：新建运行页显示 `输入 321 / 输出 87 tokens · ¥0.000495`；运行 #4 显示 `408 tokens · ¥0.000495`。

### Known limits

- 成本只覆盖规划器调用，工具执行成本未计入。
- 无按日/模型聚合报表。
- 真实 DeepSeek/豆包 key 未配置，E2E 使用本地 mock provider。

## [0.8.0-m3i] - 2026-11-19

### Added

- `GET /api/v1/events?runId=<id>` / `?jobId=<id>`：SSE `snapshot` 事件流，服务端 500ms 读一次当前对象，只在中转状态变化时推送，15s keepalive；Web 运行详情与交付页优先 EventSource，失败自动回退 1.5s 轮询。
- `jobs.cancel`：取消排队中的后台任务，置 `cancelled` / `CANCELLED` / `finishedAt`，写 `job.cancel` 审计；HTTP、CLI、IPC 可用，mcp/agent 关闭。

### Changed

- 契约扩至 **25 命令 / 17 工具 / 31 schema / 19 错误码**；`arch-check` 同步。
- 版本 `0.8.0-m3i`；Web 关于页同步。
- 交付页对 queued 导出显示“取消导出”；SSE 连接成功时暂停轮询，断流回退。

### Verification

- Rust 测试 **113 项**：security 49、store 15、domains 13、application 14、agent 3、server 12、foundation 5、render 2；全仓 `./tools/verify.sh` 通过。
- 运行 #2 外部批准后 **0.6s** 由 SSE 更新为“已完成”；浏览器存在 `GET /api/v1/events?runId=2`。
- CLI `jobs cancel` 对 queued job 返回 `cancelled`、`errorCode=CANCELLED`；二次取消 `CONFLICT`。

### Known limits

- SSE 为单进程 DB 轮询，不是广播总线；多实例部署需换事件总线。
- `jobs.cancel` 只支持 queued；running 导出任务无法中断。
- token/成本仍未落库，`Run.tokens` 仍为 0。

所有重要变更记录在此。格式参考 Keep a Changelog，版本按平台里程碑推进。

## [0.7.9-m3h] - 2026-11-19

### Added

- `deliver.export` 支持 `wait=false`：HTTP/Web 入队 `jobs`（kind=`deliver.export`）并立即返回 `jobId`、`status=queued`；Worker 生成 HTML、写 `deliverable_exports`，`jobs.get` 返回文件名/下载地址。
- Web 交付页轮询 `jobs.get`：0.5 秒显示 jobId 与“生成中”，完成后自动切换为“已生成 + 下载 HTML”；失败显示 `errorCode`。
- CLI `deliver export --background` 可入队；默认仍同步，保持脚本兼容。
- `requeue_stale` 覆盖 `agent.resume` 与 `deliver.export`，僵尸任务回收不再只针对审批恢复。
- 失败路径统一落 `jobs.error_code`，同步导出失败也会标记 job `failed`。

### Changed

- `export.input.json` 增加可选 `wait` 布尔，默认 true；HTTP 两条入口强制 false。
- 版本 `0.7.9-m3h`。

### Verification

- Rust 测试 **112 项**：security 49、store 15、domains 13、application 13、agent 3、server 12、foundation 5、render 2；全仓 `./tools/verify.sh` 通过。
- HTTP `POST /api/v1/deliverables/export` **1.462 ms** 返回 `queued` + `jobId`；`jobs.get` 轮询到 `succeeded`；`GET /api/v1/exports/{jobId}` 返回 `200`、1912 bytes HTML。
- Web 交付页 0.5 秒显示后台 jobId，2 秒后自动出现下载链接。
- CLI `deliver export --background` 返回 queued，`jobs get` 返回 succeeded 与文件名。
- Web 总 gzip **105.33 KB / 110 KB**，CSS **18.20 KB / 19 KB**，入口 **63.84 KB / 64 KB**，vendor **98.89 KB / 130 KB**。

## [0.7.8-m3g] - 2026-11-19

### Added

- durable `jobs` 队列：`agent.resume` 后台执行审批恢复；server 启动单进程 Worker，250ms 轮询，回收超过 120 秒的 `running` 僵尸任务。
- `jobs.get`（read）：HTTP `GET /api/v1/jobs/{id}`、CLI `jobs get`、MCP/Agent 工具；返回状态、进度、结果、错误与时间戳。
- HTTP 审批后台化：`agent.approvals.decide` 在 HTTP/通用 invoke 路径强制 `background=true`，批准只更新审批并返回 `jobId`，Resume 交给 Worker；CLI 默认同步，新增 `--background`。
- `agent_run_log.duration_ms`（schema v11，仍 27 表）：运行详情与列表返回 `durationMs`，记录从启动到终态的耗时（含等待审批）。
- Web 审批页显示“已批准，后台正在执行”、`jobId` 与“查看运行”；运行详情对 `queued/running/waiting_approval` 每 1.5 秒静默刷新，页面隐藏暂停，并显示耗时。

### Changed

- 契约扩至 **24 命令 / 17 工具 / 31 schema / 19 错误码**；`arch-check` 同步，`jobs.get` 加入工具目录。
- `useResource` 拆分 `reload` / `refresh`：重试仍显示 skeleton，轮询静默更新不闪烁。
- 版本 `0.7.8-m3g`。

### Verification

- Rust 测试 **111 项**：security 49、store 15、domains 13、application 12、agent 3、server 12、foundation 5、render 2；全仓 `./tools/verify.sh` 通过。
- HTTP 批准耗时 **1.329 ms**，返回 `jobId`；Worker 约 **45 ms** 完成；运行 1 `succeeded`、`durationMs=4330`、步骤 `done`；`jobs.get` 返回 `succeeded`、`progress=1`。
- Web 审批页显示后台提示与 `job_...`；运行 4 详情显示耗时 **8.4 s**；运行 5 在等待审批时从外部批准，2.5 秒后页面自动刷新为“已完成”。
- CLI `approvals decide --background` 返回 `jobId`，`jobs get` 返回 `succeeded`；运行 6 `succeeded`、`durationMs=6945`。
- Web 总 gzip **104.98 KB / 110 KB**，CSS **18.20 KB / 19 KB**，入口 **63.80 KB / 64 KB**，vendor **98.89 KB / 130 KB**。

## [0.7.7-m3f] - 2026-11-19

### Added

- `agent.runs.plan`（draft）：用 OpenAI 兼容接口（默认 DeepSeek）把任务拆成注册工具步骤，只生成计划、不执行；工具目录给规划器带上权限、标题、说明和输入 schema。HTTP `POST /api/v1/agent/plan`，CLI `runs plan`，Web 新建运行页“AI 生成步骤”。
- `agent.runs.cancel`（write）：取消未终态运行，步骤置 `cancelled`，该运行的 pending 审批置 `expired`，写 `agent.run.cancelled` 审计；HTTP `POST /api/v1/agent/runs/{id}/cancel`，CLI `runs cancel`，Web 运行详情“取消运行”。
- `agent.runs.retry`（write）：为 failed/rejected/cancelled 运行创建新运行，保留旧运行记录；HTTP `POST /api/v1/agent/runs/{id}/retry`，CLI `runs retry`，Web 运行详情“重试运行”。
- `agent.runs.start` 增加 `maxSteps` / `maxWriteSteps` 静态预算；超过预算直接返回 `INVALID_ARGS`，不会创建运行。
- 规划器错误映射稳定：未配置 `UNSUPPORTED`、网络 `NETWORK`、超时 `TIMEOUT`、认证 `PROVIDER_AUTH`、服务端 `PROVIDER_ERROR`、返回结构非法 `INVALID_ARGS`。
- 运行详情路由参数变化时自动重载，修复重试后跳转仍显示旧运行的前端问题。

### Changed

- `ToolSpec` 扩展为 `name/command/permission/title/description/input_schema`，生成器把工具输入 schema 嵌入 Rust 契约。
- 契约扩至 **23 命令 / 16 工具 / 30 schema / 19 错误码**；`arch-check` 同步，取消/重试加入编排命令例外。
- 版本 `0.7.7-m3f`。

### Verification

- Rust 测试 **109 项**：security 49、store 15、domains 13、application 10、agent 3、server 12、foundation 5、render 2；全仓 `./tools/verify.sh` 通过（`/tmp/digilegacy-verify-m3f.log`）。
- 本地 OpenAI 兼容 mock 规划器实测：`POST /api/v1/agent/plan` 返回 `model=mock-planner` 与 `overview.get + assets.list` 两步。
- Web 新建运行页“AI 生成步骤”填充步骤 JSON，显示规划器模型；启动后运行完成。
- HTTP 写运行取消后步骤 `cancelled`、审批 `expired`；对过期审批再次决定返回 `409 CONFLICT`。
- HTTP 拒绝运行后 `runs retry` 返回新运行 `waiting_approval`，旧运行仍为 `rejected`；Web 重试跳转新运行。
- HTTP 超预算写运行返回 `400 INVALID_ARGS`（2 个写步骤 / 预算 1）。
- CLI `runs plan` / `runs retry` / `runs cancel` 实测通过。
- Web 总 gzip **104.15 KB / 110 KB**，CSS **18.12 KB / 19 KB**，入口 **62.82 KB / 64 KB**，vendor **98.88 KB / 130 KB**。

## [0.7.6-m3e] - 2026-11-19

### Added

- `agent.runs.start`（write）：按步骤执行注册工具；只读/草稿立即执行，`write` 工具创建审批并暂停，返回 `waiting_approval`。
- `agent.runs.get`（read）：读取任务、状态、逐步工具调用、结果、工具集合与最终说明；HTTP `GET /api/v1/agent/runs/{id}`，CLI `runs get`，MCP 开放。
- 确定性 Runtime：批准审批后从当前步骤恢复执行，拒绝则终止运行；步骤落 `agent_run_log.steps_json`，并写 `agent.run.start/succeeded/rejected/resume` 审计。
- Tool Registry 双解析：`overview.get` 等工具名自动映射到 `app.overview` 等命令名；Runtime 只接受注册工具。
- Web `/automation/runs/new` 新建运行、`/automation/runs/:id` 运行详情、`/automation/tools` 工具目录；自动化页增加“新建运行”。

### Changed

- `agent.runs.list` CLI 从 `runs --status` 改为 `runs list --status`。
- 契约扩至 20 命令 / 16 工具 / 28 schema / 19 错误码；`arch-check` 同步。
- Web 预算调整：入口 60→64 KB，JS 85→88 KB，CSS 17→19 KB；总 gzip 103.41 KB / 110 KB。
- 版本 `0.7.6-m3e`。

### Verification

- `core/domains` 13 tests；`core/application` 7 tests；`apps/server` 12 tests；全仓 `./tools/verify.sh` 通过（`/tmp/digilegacy-verify-m3e.log`）。
- HTTP 只读运行成功；写运行暂停生成 `appr_2_1`，批准后运行完成、资产 value 4200→5000。
- Web 新建写运行后跳审批页，批准后运行完成、资产 value 5200。
- CLI `runs get 2` 返回完整步骤；无 token 启动运行返回 401。
- Web 总 gzip **103.41 KB / 110 KB**，入口 **61.81 KB / 64 KB**，vendor **98.88 KB / 130 KB**。

## [0.7.5-m3d] - 2026-11-19

### Added

- `agent.approvals.list`（read）与 `agent.approvals.decide`（write）：`agent_approvals` 队列读取，按状态过滤；批准/拒绝只能从 `pending` 转移一次，非 pending 返回 `409 CONFLICT`。
- `agent.approvals.decide` 写审计 `agent.approval.decide`；审批只记录人工决定，不执行工具本身。
- HTTP `GET /api/v1/agent/approvals`、`POST /api/v1/agent/approvals/{id}/decide`；CLI `approvals list/decide`；Web `/automation/approvals` 审批页与自动化页真实待批队列。
- `DomainError::Conflict` 与 `CONFLICT` 错误映射。

### Changed

- 契约扩至 18 命令 / 15 工具 / 26 schema / 19 错误码；`arch-check` 同步。
- Web CSS 预算从 16 KB 调至 17 KB（审批页 2.2 KB CSS，总 gzip 仍 95.83 KB / 110 KB）。
- 版本 `0.7.5-m3d`。

### Verification

- `core/domains` 12 tests；`apps/server` 11 tests；全仓 `./tools/verify.sh` 通过（`/tmp/digilegacy-verify-m3d.log`）。
- HTTP 无 token 审批返回 401；带 token 批准 200，二次拒绝 409；CLI 待批从 2 降到 1；审计出现 2 条 `agent.approval.decide`。
- 浏览器审批页批准后待批归零、空态出现；自动化页接入真实待批队列。
- Web 总 gzip **95.83 KB / 110 KB**，入口 **56.43 KB / 60 KB**，vendor **98.88 KB / 130 KB**。

## [0.7.4-m3c] - 2026-11-19

### Added

- `audit.list`（read）：按 id 倒序分页读取审计哈希链，支持 `cursor` 与 `kind` 过滤，返回 `items/nextCursor/total`。
- Store 新增 `audit_page` / `audit_count`，不在 Application 或 HTTP 层重复拼接 SQL。
- HTTP `GET /api/v1/audit`；CLI `audit list --kind --limit --cursor`；MCP 工具由契约生成。
- Web 设置 → 审计：事件类型过滤、总数、时间/类型/对象/结果/hash 前缀表。

### Changed

- 契约扩至 17 命令 / 14 工具 / 24 schema / 19 错误码；`arch-check` 同步。
- 版本 `0.7.4-m3c`。

### Verification

- `core/domains` 11 tests；`apps/server` 10 tests；全仓 `./tools/verify.sh` 通过（`/tmp/digilegacy-verify-m3c.log`）。
- HTTP `GET /api/v1/audit?limit=2` 返回 14 条总数与 `nextCursor=13`；`kind=asset.update` 返回 1 条。
- Web 设置 → 审计显示 14 条真实记录与 hash 前缀；筛选下拉可用。
- Web 总 gzip **92.65 KB / 110 KB**，入口 **54.24 KB / 60 KB**，vendor **98.88 KB / 130 KB**。

## [0.7.3-m3b] - 2026-11-19

### Added

- HTTP `write` 命令接 `DIGILEGACY_API_TOKEN`：`Authorization: Bearer <token>`，常量时间比较；未配置/错误 token 返回 `401 AUTH_REQUIRED`。
- Web 设置 → 连接新增平台写令牌：只存 `sessionStorage`，只对 `write` 命令附加；清除即时生效。
- 资产新增/编辑表单：`assets.create` / `assets.update` 走 Platform API；写入后刷新列表/详情，审计 `asset.create` / `asset.update`。
- 资产详情备注显示修正为 `note`，不再误显示估值。

### Changed

- `draft` 命令按契约继续开放，不要求 token；`policies.provenance.set` 的 `requiresUnlock` 明确为 `false`，避免“声明需要解锁但未执行”的假承诺。
- 契约规模保持 16 命令 / 13 工具 / 22 schema / 19 错误码；没有新增命令，只补齐既有 `write` 入口与 UI。

### Verification

- `cargo test -p digilegacy-server` 9 通过（含正确/错误 token、draft 溯源写与审计）。
- HTTP：无 token `assets.create` → 401；带 `Bearer test-write-token` → 200，返回资产 id=2；Web 创建“微信零钱”id=3、编辑估值 3500→4200 成功。
- 审计：`GET /api/v1/overview` 可见 `asset.create`、`asset.update`。
- 全仓 `./tools/verify.sh` 通过，日志 `/tmp/digilegacy-verify-m3b.log`。
- Web：总 gzip **91.66 KB / 110 KB**，入口 **53.50 KB / 60 KB**，vendor **98.88 KB / 130 KB**。

## [0.7.2-m3] - 2026-11-19

### Added

- 政策溯源写：`policies.provenance.set`（draft / 免解锁 / idempotent / audit），四态 `unverified/source_cited/verified/disputed`。
- 溯源写入规则：来源为空回退官方 URL；备注为空保留旧备注；`verified/source_cited` 写 `verified_at`；写 `policy_provenance` 后追加审计 `policy.provenance.set`。
- HTTP `PATCH /api/v1/policies/{id}/provenance`；CLI `policies provenance <id> --status ... --source-url ... --note ...`；MCP 工具由契约生成。
- Web 政策详情新增“记录来源核实”编辑器：状态下拉、来源 URL、核对备注、保存与“已保存，审计已记录”；保存后同步更新列表状态。
- 契约扩至 16 命令 / 13 工具 / 22 schema / 19 错误码；生成器与 `arch-check` 同步。

### Verification

- `cargo test -p digilegacy-domains` 10 通过；`-p digilegacy-application` 5 通过；`-p digilegacy-server` 7 通过。
- HTTP `PATCH /policies/1/provenance` 返回 `verified` 与 `verifiedAt`；CLI `policies provenance` 返回 `source_cited`。
- Web 浏览器实测：详情编辑区选“已核实”、填备注、保存，详情状态更新，提示“已保存，审计已记录”。
- `GET /api/v1/overview` 出现三条 `policy.provenance.set` 审计；`arch-check: OK`。

## [0.7.1-m2b] - 2026-11-19

### Added

- 政策库：`policies` 原生表（schema v10、27 表）、`policy_provenance` 独立溯源、152 条平台政策内容源 `content/policies/platforms.json`。
- `core/domains/policy`：`seed_if_empty`、`list`（分类 + 关键词 + 游标）、`get`、`all`、`find_by_name`；种子状态一律 `unverified`，不伪造核实。
- `core/application` 接入 `policies.list` / `policies.get`；`from_env` 打开 Store 后自动 seed，空表才写入。
- HTTP `GET /api/v1/policies`、`GET /api/v1/policies/{id}`；CLI `policies list/get`；MCP 工具由契约生成。
- 交付物：`deliver.export` 真实生成 report/checklist/legal/toolkit 四类 HTML；`jobs`、`deliverable_exports` 落库；`GET /api/v1/exports/{jobId}` 下载，路径 canonical 校验防越界。
- 法律模板内容源 `content/legal/templates.json`，四类模板进入法律文本交付物，并附“需执业律师审阅”提示。
- Web：政策库并入资产二级标签（`/policies`），列表服务端搜索/分类/游标加载更多，详情展示材料、流程、风险、来源与未核实状态。
- Web 交付页接 `deliver.export`：四类生成按钮、结果文件、下载链接、会话语义记录；资产详情可跳转对应平台政策。
- `core/render` 增加可信 body 的可打印页面壳 `render_page`，标题仍转义。

### Changed

- 概览模块把 `policy`、`deliver` 标为 `ready`。
- Web 保持 5 个主入口：政策库不是第 6 个导航，作为资产域二级视图，避免主导航膨胀。
- 契约扩至 15 命令 / 12 工具 / 21 schema / 19 错误码；生成器 domain 集合加入 `policy`。

### Verification

- `./tools/verify.sh` 全绿，日志 `/tmp/digilegacy-verify-m2b.log`。
- Rust：security 49、store 15、domains 9、application 5、server 6、foundation 5、render 2。
- Web：typecheck、6 tests、build、bundle 预算通过；总 gzip **87.29 KB / 110 KB**，入口 raw 48.77 KB / 60 KB，vendor raw 98.88 KB / 130 KB。
- CLI：`policies list --q 支付宝` 命中；`policies get 1` 返回支付宝与 `unverified`；`deliver export --kind report` 生成 HTML。
- HTTP：政策列表/详情返回真实行；`POST /api/v1/deliverables/export` 返回 `jobId`；`GET /api/v1/exports/{jobId}` 返回 `text/html` 附件。
- 浏览器：政策页 152 条、详情可展开、深/亮主题正常；交付页点击生成后出现文件名与下载链接。

### Known limitations

- 政策溯源目前只读：没有“标记已核实/争议”的写命令与审核界面。
- 交付物为同步生成；Job 状态已落库，但未接 SSE/轮询进度与取消。
- Web 写操作仍受 HTTP 写 token 与解锁流程阻塞；资产创建/更新走 CLI `--allow-write`。
- 政策内容按来源整理，尚未逐条人工核对；页面明确显示 `unverified`。

## [0.7.0-m2] - 2026-11-19

### Added

- `core/application` 用例层：HTTP、CLI、MCP 共享同一套 `Application::dispatch`，入口不再各写业务分支。
- `core/domains` 真实领域：资产列表/详情/创建/更新、规划摘要、概览投影、Agent 运行记录、安全摘要。
- 资产领域适配 v9 `digital_assets`：`name/kind/platform/value/note` 映射旧列；平台自动落 `platforms`；空平台使用 `id=0` 占位。
- 触发签到：写入 `check_in_log`、更新 `dms_config.last_check_in`、返回 `nextCheckAt` 并写审计。
- HTTP 读接口：`/api/v1/overview`、`/assets`、`/assets/{id}`、`/plan`、`/security`、`/agent/runs`；写命令仍由 token 门禁拦截。
- CLI 真实子命令：`overview`、`assets list/get/create/update`、`plan`、`security status`、`runs`；写命令要求 `--allow-write`。
- MCP `tools/call` 接真实用例：工具 `_meta["digilegacy/command"]` 映射命令，失败返回 `isError=true` 与平台错误码。
- Web 默认 live：`VITE_USE_MOCK=false`；资产搜索/状态筛选改为服务端查询，游标分页“加载更多”，前端不再重复过滤。
- 安全设置页接 `security.status`：锁定状态、恢复配置、密钥来源、最近备份。
- 架构门禁扩到 13 个 workspace 成员；`core/application` 纳入 core 边界检查。

### Changed

- 平台 API 的 `health` 返回 schema 版本、表数、Store 状态；`mode=m2`。
- 前端状态文案从 M0 骨架切换为 M2 数据在线；活动时间改为本地时间；规划页补空态与触发状态本地化。
- 概览、规划、自动化、设置页的错误标题改用通用数据错误，不再误报“能力未接入”。

### Verification

- `./tools/verify.sh` 通过，日志 `/tmp/digilegacy-verify-m2-final.log`。
- Rust：security 49、store 15、domains 7、application 3、server 6、foundation 5、render 1。
- Web：typecheck、6 tests、build、bundle 预算通过；总 gzip 80.60 KB / 110 KB。
- CLI 实测创建资产返回真实 id；HTTP 实测 overview/assets/plan/security/runs 返回真实行；MCP 实测 `overview.get` 返回真实 envelope。

### Known limitations

- Web 写操作尚未接 HTTP 写 token / 解锁流程；资产创建与更新目前走 CLI 本地特权入口。
- 资产领域暂未接批量导入导出、附件、凭据解密展示。
- 政策库 152 条、交付物、审核、演练、SSE/Job 仍未开始。
- vault 解锁未接 server/Web；`security.status` 会显示锁定，但元数据读链路可读。

## [0.7.0-m1] - 2026-11-19

### Added

- 安全内核迁入 `core/security`：AES-256-GCM、PBKDF2 v1/v2、Argon2id v3、HKDF 域分离、KEK/DEK 两层密钥、v1/v2 字段格式兼容。
- 保险库生命周期：`create_vault`、`unlock`、`unlock_with_recovery`、`lock`、`change_password`；改密只重包 DEK，不重加密全库字段。
- 恢复码封印 RS3/RS2/v1 三代兼容；Shamir 2..10 份、默认 3-of-5、份额校验和/批次指纹、可选口令保护、可打印恢复包 HTML。
- 文件 KEK 托管 `FileKeyring`（Unix 0600），用于服务器/CI 的 SQLCipher 密钥。
- `core/store`：SQLite/SQLCipher 单写连接 + 只读连接、schema v9（26 张表）、`schema_migrations`、additive 迁移、`quick_check`/`integrity_check`。
- 旧 v4/v5 JSON 备份导入：源主密码先验证、v8 表映射到 v9、连接配置合并到 `connections`、replace 前清业务表。
- 认证备份：DB 文件 SHA-256 + backup 域 HMAC；篡改 DB 或清单均拒绝。
- 命名检查点：最多 12 份、带标签/自动标记、认证备份、校验后恢复。
- 整库加密迁移：`sqlcipher_export` 明文→加密、加密→明文，保留 schema 版本。
- 审计链：每行 SHA-256(prev || at || kind || subject || outcome || detail)，`verify_audit_chain` 定位首个断点。
- 诊断包：schema、表计数、完整性、审计链状态；不导出任何数据值。

### Changed

- `core/security` 状态 `m1-security`；`core/store` 状态 `m1-store`。
- 测试基线：security 49、store 15；全仓 `tools/verify.sh` 通过。

### Known limitations

- M1 仅完成数据/安全底座，尚未把 vault/store 生命周期接到 server/CLI/Agent 工具。
- 旧备份导入已覆盖 v4/v5 主要表，尚无 10 份真实旧库样本的端到端回归清单。
- 桌面 DPAPI 密钥托管留到 M3；当前服务器/CI 使用文件 KEK。

## [0.7.0-m0] - 2026-11-19

### Added

- 新仓库骨架：`core/` 8 个 crate、`apps/` 4 个入口、`web/`、`contracts/`、`content/`、`tools/`、`docs/`。
- 契约单一事实源：13 个命令、10 个工具、18 个 schema、19 个错误码。
- `tools/generate.mjs`：生成 Web IPC/mock/tools、Rust 命令表/错误表、CLI/Server/MCP manifest、OpenAPI。
- Rust `CommandBus`、Envelope、错误映射、权限分档、trace id。
- axum Platform API：health、commands、overview、invoke；写入在 M0 返回 `AUTH_REQUIRED`，network/key/desktop 返回 `FORBIDDEN`。
- clap CLI：`commands --json`、`health`、`invoke`、生成式 help。
- stdio MCP：initialize、ping、tools/list、resources/list；`tools/call` 返回真实 tool error，不伪造成功。
- Vue 3 + Vite 控制台：概览、资产、规划、交付、自动化、设置、详情/空壳、404。
- Agent 抽屉、命令面板 `⌘K`、锁定层、亮暗主题、中英文案、mock 数据、骨架/错误/空态。
- `tools/arch-check.mjs`、`tools/bench/web-budget.mjs`、`tools/bench/core-bus.sh`、`tools/verify.sh`。
- GitHub Actions CI：contracts、rust、web 三组门禁。
- 工程治理文档：定位、架构、验收、DoR/DoD、ADR、RFC 模板、v1.2 计划。

### Changed

- 旧应用整体移入 `legacy/`，退出新构建；旧路由全部 404，不做兼容重定向。
- 平台定位明确为 API-first，Web 为主客户端，Agent 工具一等公民。
- HTTP 写权限口径改为“需要写权限 token”；M0 未接 token，因此写命令保持关闭。
- CLI 移除与 clap 内置 `help` 冲突的显式子命令。

### Known limitations

- M0 领域命令仍返回 `UNSUPPORTED`；真实数据在 M1/M2 接入。
- 安全内核与 SQLite/SQLCipher 尚未迁移，`core/security`、`core/store` 只有边界。
- 桌面 Tauri 窗口/托盘留到 M3/M5。
- `legacy/` 源码尚未删除，仅作迁移参考。
