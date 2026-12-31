# R7 · 回归收口（2026-12-31）

> 状态：**已完成（2026-12-31）** · 覆盖 R0–R6 全部产出
> 退出条件：全量 `./tools/verify.sh` 绿；缺口台账回写；复盘（采纳 / 拒绝 / 遗留风险）——三项均已完成。
> 关联：`docs/plan/10-对标学习计划.md` §4 / §8 / §9、`docs/plan/06-项目管理与缺口登记.md` §29–§34、`docs/benchmark/R1..R6-*.md`。

## 1. 全量回归结果（`./tools/verify.sh` → `verify: OK`，退出码 0）

本轮是 R1 以来**第一次完整跑通 `./tools/verify.sh`**（此前各轮只跑受影响子集）。首跑即全绿，没有需要修的失败项；总耗时约 30 分钟（大头是全量 vitest 的 jsdom 环境创建）。

| 阶段 | 实际输出 |
|---|---|
| contracts | `generate.mjs --check`：`contract check: 79 commands, 23 tools, 102 schemas, 21 error codes`；`arch-check`：OK（workspace 12 members、core 9 + app 3、79 命令 / 23 工具 / 102 schema / 21 错误码、legacy 路由守卫 8、generated artifacts 10、schemas validated 102（26 `$ref`）、mock fixtures 56/79 covered 56/56 conform、`version lock: Cargo.toml == web/package.json (0.0.63)`） |
| ops tools | 24 个 `tools/**/*.py` `py_compile` 通过（含本轮收进仓库的 2 个回归脚本） |
| rust · fmt | `cargo fmt --all -- --check` 通过 |
| rust · clippy | `cargo clippy --workspace --all-targets -- -D warnings` 通过（零告警） |
| rust · test | `cargo test --workspace`：**299 passed / 0 failed**（23 个测试二进制；application 69、domains 72、server 41、store 21、security 55 + fuzz 4、integrations 12、mcp 10、contracts 5，其余小 crate 7 + 2 + 1） |
| web · typecheck | `vue-tsc --noEmit` 干净 |
| web · test | `npm test`（vitest run）：**33 个文件 / 174 个测试全部通过**（含 R1–R6 新增：routeA11y 4、useReducedMotion 3、LockScreen 8、OverviewView、a11y 7、routesA11y 19 等） |
| web · build + budget | `npm run build` 通过；`web-budget` OK：JS gzip **247.76 / 248 KB**、CSS gzip **52.02 / 53 KB**、合计 **299.78 / 301 KB**（entry 166 内，单路由最大 47 KB 内的 renderer 26.62 KB） |
| browser gate | `tools/visual/gate.py`：`{"routeChecks": 15, "routeFailures": 0, "webgl": true, "fallbacks": true, "api": true, "localModel": true, "mobileAgent": true, "pass": true}` |
| 结论 | `verify: OK`（EXIT=0） |

## 2. 本轮收口改动

1. **耐久化各轮 E2E 脚本**：R5 / R6 的端到端检查此前只存在于 `/tmp`（R1–R4 的同类脚本已随临时目录丢失），本轮把可复用的两份收进仓库：
   - `tools/visual/benchmark_r5_mcp_models.py`（MCP stdio 23 项 + 本地模型发现 API 4 项 + 安全初始化 1 项 + Chromium 双视口 12 项）
   - `tools/visual/benchmark_r6_frontend_a11y.py`（契约/OpenAPI 12 项 + 实时 HTTP 3 项 + 安全初始化 1 项 + Chromium 双视口 24 项）
   - 两者 `REPO` 改为 `Path(__file__).resolve().parents[2]`（不再硬编码绝对路径），截图目录可用 `DG_BENCH_SHOTS` 覆盖；加入 `tools/verify.sh` 的 `py_compile` 列表；本轮从仓库路径重跑 **各 40/40 PASS**（`R5 E2E: 40/40 PASS`、`R6 E2E: 40/40 PASS`）。
2. **README 门禁事实回写**：`README.md` / `README.zh-CN.md` 的 Verification 段由 0.0.63 时的旧数字（263 Rust + 163 Web / 74/23/97/21 / 旧预算）更新为当前事实（299 Rust + 174 Web / 33 文件；79 命令 / 23 工具 / 102 schema / 21 错误码；Web 预算 JS 247.76/248、CSS 52.02/53、总 299.78/301；15 路由浏览器门禁 PASS）。
3. **计划与台账回写**：`docs/plan/10-对标学习计划.md` §8 R7 行改 ✅ 并补齐结论、§9 追加 R7 变更记录；`docs/plan/06-项目管理与缺口登记.md` 追加 §34「对标学习收口（R7）」。
4. **CHANGELOG**：`CHANGELOG.md` / `docs/zh-CN/CHANGELOG.md` `[Unreleased]` 的 Changed / Verified 追加 R7 条目（双语）。

## 3. 复盘

### 3.1 六轮采纳 / 拒绝一览（学机制、不照搬）

| 轮次 | 主参照 | 真正采纳并落地的机制 | 明确不学 / 边界 |
|---|---|---|---|
| R1 加密与恢复 | rememory · age/rage · tlock · lastsignal · dead-man-hand · vaultwarden | KDF 分级（ADR-0005：解锁 19 MiB / 恢复份额口令 64 MiB·t3）；恢复包 HTML 步骤化 + 整包校验和；Shamir 份额成一等流程（2 命令 + Web 锁屏/设置） | 后量子混合封装（C-03）、tlock 时间锁（C-04）DEFER；独立离线恢复工具（C-01）仍 OPEN；份额 QR / 词表 / 多语言 README（C-05）PARTIAL |
| R2 签到与触发链 | Death Plan Switch · lastsignal · posthumous · deadcheck · aeterna · circa10a · Bitwarden EA | 到期前 7d/1d + 超期提醒（持有人邮箱）；stage1–3 阶梯通知继承人；邮件签到两步确认（GET 不改状态，POST 才签到、令牌只存摘要并轮换）；`plan.profile.set` 邮箱 | 外部自动化签到 API（C-08 余项）未做；多节点/双组件（C-10）DEFER；verifier 邀请生命周期（C-12）未开始 |
| R3 家庭认领与离线交付 | hereditas · rememory · SingleFile · aeterna · lastsignal | 领取口令限速持久化到 `app_settings`（事务内判定，重启不清零）；离线交接包页脚 SHA-256 自校验块（占位符方案可 `sha256sum` 重算）+ 自包含断言 + 导出后显示整文件哈希；30 天活跃窗口过期测试 | QR / 独立 manifest / 多语言离线包未做（C-14 PARTIAL） |
| R4 审计与运维 | immudb · healthchecks · rekor · vaultwarden(只读) | 库外审计锚点 `audit-anchor.json` + `audit.verify` / `audit.reanchor`（回滚不覆盖旧锚点）；检查点恢复演练 `security.checkpoint.drill`（临时目录真恢复 + 完整性/schema/审计链校验） | Merkle 收据 / 外部透明日志锚定未做（C-16 PARTIAL）；常驻健康检查/心跳（C-18）与通知渠道扩展（C-11）仍 OPEN |
| R5 Agent / MCP / 本地模型 | rust-sdk(rmcp) · ollama / llama.cpp（文档） | MCP 2026-07-28 规范形状（5 版本协商 + 回退、通知静默、错误分层、`tools/list` 分页、`outputSchema`、`structuredContent`、内联 `_meta` + `resultType`/`ttlMs`/`cacheScope`、`server/discover`、10 单测）；本地模型多探针（Ollama 原生 tags/version + `modelDetails`、401/403 → `auth_required`、`/health` loading、禁重定向 + 512 KiB 上限、`llm_models_url` 归一） | 不实现 Streamable HTTP 会话/OAuth/sampling/elicitation/tasks/订阅（stdio-only 本地子进程）；未与真实 Ollama / llama-server 联调（按官方文档形状的 mock 验证）；`modelDetails` 未在 Web 下拉展开 |
| R6 前端与工程化 | typeshare · specta · utoipa · VueUse · Vue Router · reka-ui | 契约夹具校验（零依赖 JSON Schema 子集校验 102 schema / 56 mock，修 4 条过期 mock）；OpenAPI 补全（bearerAuth、38 写操作 security + 401、ErrorEnvelope 20 码、按 http 分组错误响应、入口互链、13 tags）；版本锁；路由标题 + 焦点移交 `#main`；响应式 `prefers-reduced-motion`（AmbientBackdrop 双向、HandoffScene 切静态回退）；顺手修总览首跑欢迎卡宽屏挤压 | 不引入 typeshare/specta/utoipa 过程宏、VueUse/Pinia/reka-ui 依赖；不从 schema 生成 TS 领域类型；HandoffScene 切回 no-preference 不热重建 WebGL；directus/hoppscotch 未克隆逐行对照 |

### 3.2 缺口台账终态（C-01 .. C-22，22 条）

| 状态 | 数量 | 编号 |
|---|---|---|
| **DONE**（已落地） | 9 | C-02、C-06、C-07、C-13、C-17、C-19、C-20、C-21、C-22 |
| **ALREADY**（核对无缺口，仅补测试） | 1 | C-15 |
| **PARTIAL**（第一批已做，余项明确） | 4 | C-05（QR / 词表 / 多语言 README）、C-08（外部自动化签到 API）、C-14（QR / manifest / 多语言离线包）、C-16（Merkle 收据 / 外部锚定） |
| **DEFERRED**（明确延期） | 5 | C-03（后量子混合封装）、C-04（tlock 时间锁）、C-09（外部存活监控 provider）、C-10（多节点 / 双组件）、C-18（period+grace 常驻健康检查） |
| **OPEN**（未开始） | 3 | C-01（独立离线恢复工具）、C-11（通知渠道扩展）、C-12（verifier 邀请生命周期） |

明细见 `docs/plan/06-项目管理与缺口登记.md` §29（R1–R2）、§30（R3）、§31（R4）、§32（R5）、§33（R6）、§34（R7 收口汇总）。

### 3.3 遗留风险与建议

1. **R1–R4 的浏览器级 E2E 脚本已不在仓库**：R1–R4 的验证证据只留在各轮笔记与 `/tmp`（已随会话清理）；本轮只把 R5 / R6 的脚本耐久化进 `tools/visual/`。`gate.py` 的 15 路由门禁覆盖登录/解锁/关键页/备份导入/口令限流/本地模型/手机 Agent，但**未覆盖**：恢复份额 UI 全流程、`/checkin/{token}` 两步确认、离线包自校验、审计校验/再锚定/检查点演练的浏览器路径。建议下一批把这些场景并入 `tools/visual/gate.py` 或补 `benchmark_r4_audit_ops.py` / `benchmark_r3_claim_offline.py` / `benchmark_r2_checkin.py`，并接入 `verify.sh`（当前只做 `py_compile`，不自动跑，避免 verify 时长继续膨胀）。
2. **外部真实依赖未联调**：真实 SMTP 服务商、真实 Ollama / llama-server、真实 Let's Encrypt/反向代理只做了 mock 或文档形状验证；桌面 Windows/Wine 与 Android APK 本轮未重跑（属 0.0.63 发布证据）。
3. **两份验证文档已落后于代码**：`docs/VERIFICATION.md`（最后更新到 0.0.38/0.0.33 一带）与 `docs/zh-CN/VERIFICATION.md` 没有逐轮记录 R1–R6；本轮只回写了 README（英文/中文）。各轮证据集中在 `docs/benchmark/R1..R7-*.md` 与双语 `CHANGELOG.md`；`docs/VERIFICATION.md` 的全面重写建议单独排一项文档任务（涉及 300+ 行历史结构，不宜塞进 R7）。
4. **工作区改动尚未提交**：R1–R7 全部改动（本轮开始时 `git status --short` 已 74 项，本轮新增 2 个回归脚本 + 1 篇收口笔记 + 计划/台账/CHANGELOG/README 改动）都还在工作区、未 `git add/commit`，也未推送到 GitHub / GitCode / Gitee。建议先由用户确认一批提交粒度（按轮拆分或统一提交），再推送三平台并同步 README 计数。
5. **契约计数门禁是硬编码**：`tools/arch-check.mjs` 的 `79/23/102/21`、`verify.sh` 的 py_compile 列表、README 的计数均为显式数字，新增命令/脚本时需同步（本轮已把两个新脚本加入 py_compile 列表）。这是刻意保留的「改契约要显式改门禁」，但也可能在未来轮次漏改。
6. **预算余量很小**：JS gzip 247.76 / 248 KB（余 0.24 KB）、总 299.78 / 301 KB、CSS 52.02 / 53 KB；任何新增前端逻辑都需要按既有惯例上调预算并在 `budgets.json` 的 `_note` 留痕。

## 4. 退出条件核对

| 退出条件 | 结果 | 证据 |
|---|---|---|
| 全量 `./tools/verify.sh` 绿 | ✅ `EXIT=0` / `verify: OK` | §1（contracts / ops / rust / web / browser gate 全阶段） |
| 缺口台账回写 | ✅ | `06-项目管理与缺口登记.md` §34 + 双语 CHANGELOG + 计划 §8/§9 |
| 复盘（采纳 / 拒绝 / 遗留风险） | ✅ | §3.1–§3.3 |

## 5. 本轮变更文件

- `tools/visual/benchmark_r5_mcp_models.py`（新，收进仓库的 R5 E2E）
- `tools/visual/benchmark_r6_frontend_a11y.py`（新，收进仓库的 R6 E2E）
- `tools/verify.sh`（py_compile 列表 +2）
- `README.md`、`README.zh-CN.md`（Verification 段更新为最新门禁事实）
- `docs/plan/10-对标学习计划.md`（§8 R7 ✅、§9 变更记录）
- `docs/plan/06-项目管理与缺口登记.md`（§34 对标学习收口（R7））
- `CHANGELOG.md`、`docs/zh-CN/CHANGELOG.md`（`[Unreleased]` 追加 R7 条目）
- `docs/benchmark/R7-regression-closure.md`（本文件）
