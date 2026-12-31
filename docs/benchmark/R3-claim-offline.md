# R3 · 认领与离线交付 · rememory（主参照）/ SingleFile · hereditas（对照）

> 状态：**实施中（第一批已落地）** · 2026-12-30 · 覆盖 C-13..C-15
> 说明：参照行号以 2026-12-30 的 `references/**` 克隆为准；我方行号为第一批改动后的 `core/**`、`apps/server/**`、`web/**`。

## 1. 参照机制

**rememory（离线恢复包标准）**

- **bundle 把「怎么用」写成一个读者能独立看完的文件**：`internal/bundle/readme.go::GenerateReadme` 先写「这是什么 / 现在该做什么 / 其他人持有什么 / 如何转交」，最后固定输出一段可核对的清单：`checksum-manifest: <sha256>`、`checksum-recover-html: <sha256>`（`readme.go:198-203`），拿到包的人可以用系统自带的哈希工具验证文件没被改过。
- **单文件自包含**：`internal/html/embed.go`、`embed_create.go` 把恢复页做成一个自带全部资源的 `recover.html`（内联 CSS/JS、可内嵌 manifest）；`internal/html/csp.go` 为恢复页收紧 CSP；`internal/html/recover.go` 负责页面渲染与按份额恢复的交互。
- **可打印/可邮寄**：README 里有二维码（`sharing_qr_mail`）和词表格式（BIP39 风格的 `writeWordGrid`），照顾纸面转交。

**SingleFile（单文件交付的底线）**

- `README.MD`：「save a complete web page into a single HTML file」——单文件必须内联样式与资源、不依赖任何外部请求、断网可打开。我们据此把「无 `<script>/<link>/<img>/@import/url(`/iframe/form/base`」写成可断言的测试。

**hereditas（对照：静态盒的另一种信任模型）**

- 生成「fully-trustless digital legacy boxes」静态站点；`app/lib/Box.js::fetchContent` 用主密钥解 `wrappedKey(40)+iv(12)` 的密文内容（客户端解密）；`cli/commands/wait-time/get.js` 说明普通用户登录后要等 `waitTime` 秒 Auth0 才会发 application token，owner 登录则停表——**身份与等待外包给外部 IdP**。
- 与我们的差别：我们的离线包按设计**不含任何密码、私钥或恢复码**（页首「开始之前请先读」已写明），它是一份「家人怎么办」的办理指引，不是需要口令才能打开的机密盒。所以不学客户端解密盒，只学它的「静态文件 = 不依赖服务器也能读」这一定位。

**对照：服务端持久限速（lastsignal / Bitwarden EA 的原则，R2 已记录其实现）**

- 领取口令是「公开链接 + 第二因子」的软门；失败计数必须放在服务端持久层（数据库），而不是进程内存——否则进程重启即可清零重试，多实例部署时各算各的。

## 2. 我方现状（本批之前）

- **C-13**：`core/application/src/handoff.rs` 的 `PasscodeGuard`（`failures / window_start / blocked_until: Instant`）挂在 `Application.passcode_guard: Arc<Mutex<HashMap<String, PasscodeGuard>>>` 上，文件头注释自认「restarting the server clears the counters」。5 次失败 / 15 分钟窗口 / 15 分钟封锁的规则是对的，但账本只在内存里。
- **C-14**：`deliver::handoff_offline_page = handoff_page_inner(store, generated_at, true, None)` —— 单文件、内联 `HANDOFF_CSS`、零 `<script>`、有 `@media print` 与移动端断点、页脚写明「离线副本不会随系统修改或撤销自动更新」。**但**：文件自身没有任何可核对的校验和（导出任务的整文件 `hash` 只写进 `jobs.result_json` 和 `deliverable_exports.file_hash`，Web 端从不显示）；「自包含」也没有测试断言。
- **C-15**：`core/domains/src/handoff.rs::resolve` 已做：令牌只存 SHA-256（`token_hash`）、首次 90 天 / 活跃后 30 天滑动窗口（`expires_at`）、已撤销与不存在返回同一句「领取链接无效或已撤销」、未到 stage 4 返回 409；并有 `token_is_256_bit_urlsafe_and_only_its_hash_is_stored`、`link_expiry_uses_90_day_first_window_and_30_day_active_window`、`expired_links_are_rejected_and_recent_access_keeps_them_open`、`unknown_malformed_and_revoked_links_look_the_same` 四个测试。

## 3. 差距与判定

| # | 差距 | 判定 | 两边依据 | 影响 / 下一步 |
|---|---|---|---|---|
| C-13 | 领取页口令节流是进程内内存态，重启清零 | **ADOPT · 已实施（第一批）** | 服务端持久限速原则 ↔ `PasscodeGuard` / `passcode_guard()` | 计数落到 `app_settings`（每链接一键 `handoff.passcode.guard.<linkId>`），在单个 SQLite 写事务内「判封锁 → 验口令 → 记账」；5 次 / 15 分钟窗口 → 封锁 15 分钟；封锁中连正确口令也 429（带 `Retry-After` / `retryAfterSeconds`）；成功即清零；改口令/关口令清全部计数；重启与并发都不能绕过 |
| C-14 | 离线交付页的自包含 / 可自证程度未核对 | **PARTIAL · 已实施（第一批）** | rememory `readme.go:198-203` 校验和、`embed*.go` 单文件；SingleFile 单文件自包含 ↔ `handoff_offline_page` / `run_job` | **已做**：页脚自校验块（`内容自校验（SHA-256）` + 64 位校验和 + `sha256sum` 自检方法，占位符方案，可在无外部文件时重算）+ 自包含断言测试 + Web 导出后显示整文件 SHA-256（可 `sha256sum` 核对下载件）。**未做**：QR 码、独立 README/manifest 文件（我方是单 HTML 形态，不做） |
| C-15 | 领取链接 90 天 / 活跃 30 天窗口、令牌只存哈希、版本化过期 | **ALREADY（本批补测试）** | rememory / hereditas ↔ `handoff.rs` `resolve` / `expires_at` | 逐项核对无缺口：只存哈希、双窗口、撤销/不存在同文案、stage<4 关闭。补 1 条域测试：**打开过的链接按 30 天活跃窗口过期**（创建 50 天但 40 天未打开 → NotFound「过期」），即使首开窗口（90 天）未用完 |

## 4. 机制设计（为什么这样做）

1. **限速账本放 `app_settings` 而不是新表**：schema 保持 v22 / 34 表（`diagnostics_export_reports_valid_chain_without_row_values` 断言这两个数）。每个链接一个键 `handoff.passcode.guard.<linkId>`，值是一行 JSON `{failures, windowStart, blockedUntil}`（Unix 秒）；`clear_passcode_throttle` 用 `DELETE ... WHERE key LIKE 'handoff.passcode.guard.%'` 一次清空。
2. **一个事务里完成「检查 → 校验 → 记账」**：`handoff::attempt_passcode(conn: &mut Connection, link_id, code, now)` 先 `conn.transaction()`，再读状态、判封锁（`blocked_until > now` → `Locked{retry_after_seconds}`，早退不提交）、过了窗口就重开计数、`verify_passcode` 成功则删键提交返回 `Ok`；失败则 `failures += 1`，到 5 次写 `blocked_until = now + 900` 并把 `failures` 归零，提交返回 `Wrong{blocked}`。SQLite 写事务串行化 + 逻辑全在事务内，并发猜口令不会各读各的旧计数。
3. **为什么按链接分键**：一位家人的链接被爆破不该连坐其他家人的链接（域测试断言 link 7 封锁时 link 8 仍可正确口令通过）；改口令是全局动作，所以清全部。
4. **封锁中连正确口令也拒绝**：与旧内存版语义一致（`check_at` 在验证之前调用），也让「被爆破时换对的口令立刻放行」的探测窗口消失；剩余秒数随 `RATE_LIMITED` 的 `details.retryAfterSeconds` 与 HTTP `Retry-After` 返回，页面提示「口令尝试次数过多，请在 N 秒后重试」。
5. **自校验和用「64 个 0 占位」**：单文件 HTML 不能包含它自己的最终哈希。做法是先把校验位写成 64 个 `0`，对整串 HTML 求 SHA-256，再把占位符替换成这个摘要写进 `<code id="dgl-checksum">`。自检规则写在同一行：**把这串十六进制改回 64 个 0 再对整份文件 `sha256sum`，结果应等于这串校验和**——不改文件就必然相等，正文被改任何一个字都会破坏等式（测试里改一个人名断言不相等）。不需要第二个文件、不需要脚本、不需要联网。
6. **两种哈希分工不同，都保留**：导出任务结果的整文件 SHA-256（`deliverable_exports.file_hash`）给**持有人**在下载后核对（Web 离线导出框里显示「文件 SHA-256：… · 下载后可用 sha256sum 核对」）；页内自校验块给**家人**在拿到文件后核对文件内容没在转交途中被改（文件里没有、也不该有持有人的界面可比）。
7. **页面仍不加密、不放机密**：沿用「本页只记录资产在哪里、怎么办理，不包含任何密码、私钥或恢复码」的边界；所以不学 hereditas 的客户端解密盒与 Auth0 waitTime——离线包的价值是断网可读，而不是把机密装进去。

## 5. 改动清单（第一批，已落地）

- **`core/domains/src/handoff.rs`**
  - 新增常量 `THROTTLE_PREFIX="handoff.passcode.guard."`、`PASSCODE_MAX_FAILURES=5`、`PASSCODE_WINDOW_SECS=900`、`PASSCODE_BLOCK_SECS=900`；`ThrottleState{failures, window_start, blocked_until}`（camelCase JSON）；`PasscodeOutcome::{Ok, Wrong{blocked}, Locked{retry_after_seconds}}`；`throttle_key` / `load_throttle` / `save_throttle` / `clear_passcode_throttle(conn)` / `attempt_passcode(conn: &mut Connection, link_id, code, now: DateTime<Utc>)`。
  - 测试：`passcode_throttle_blocks_fifth_failure_and_ignores_correct_code_while_locked`（4 错 → 第 5 次 `Wrong{blocked:true}` → 封锁中正确口令 `Locked` 且 `Retry-After ≤ 900` → 别的链接不受影响 → 封锁结束后正确口令 `Ok` 且计数清零）、`passcode_throttle_state_lives_in_app_settings_and_window_expires`（`app_settings` 里只有计数不含口令明文；15 分钟窗口过后重新计数；改口令 + 清计数后归零）；扩充 `expired_links_are_rejected_and_recent_access_keeps_them_open`（活跃 30 天窗口过期）。
- **`core/application/src/handoff.rs`**
  - 删除 `PasscodeGuard`、`PASSCODE_MAX_FAILURES/WINDOW/BLOCK` 与 `Instant/Duration` 依赖；`passcode_limited(seconds, message)` 保留。
  - `handoff_set_passcode`：同一写事务里 `set_passcode` 后 `clear_passcode_throttle`。
  - `family_handoff_verify`：无口令 → 直接渲染；有口令 → `store.write(|conn| attempt_passcode(...))` → `Ok` 渲染 / `Locked{retry_after_seconds}` → `RATE_LIMITED`「口令尝试次数过多，请在 N 秒后重试」/ `Wrong{blocked}` → audit `handoff.passcode_failed`（`link=..;locked=..`），`blocked` 时 `RATE_LIMITED` 900 秒「口令错误次数过多，请在 900 秒后重新打开领取链接」，否则 `AUTH_REQUIRED`「口令不正确，请重新输入」。
  - 测试：旧的内存结构单测 `passcode_guard_locks_after_five_failures_and_recovers_after_window` 删除，替换为 `passcode_throttle_survives_an_application_restart`（同一 `Arc<Store>` 上先后建两个 `Application`：第二个实例对正确口令仍返回 429，`set_passcode` 新口令后立即放行）。
- **`core/application/src/lib.rs`**：移除 `Application.passcode_guard` 字段、5 处构造、`passcode_guard()` 方法与不再使用的 `HashMap` 导入。
- **`core/application/src/deliver.rs`**
  - `OFFLINE_CHECKSUM_PLACEHOLDER`（64 个 `0`）、`stamp_offline_checksum(html)`（在 `</footer>` 前插入 `<p class="checksum">内容自校验（SHA-256）：<code class="mono" id="dgl-checksum">…</code><br>自检方法：…sha256sum…</p>`，对含占位的整串求 SHA-256 后替换占位符）；`handoff_offline_page` 返回盖章后的页面（未改 `handoff_page` / `handoff_page_with_link`）。
  - 测试：`offline_pack_is_self_contained_and_carries_a_recomputable_checksum` —— 自包含（无 `<script>/<link>/<img>/ src=/@import/url(/iframe/object/embed/form/base`，含 `@media print`、`viewport`）；自证（显示值置回 64 个 0 后 `hash == 显示值`，把「林建国」改成「林建X」后不相等；页面含「自检方法」「sha256sum」）。
- **`web/src/platform/types.ts`**：`DeliverableExport.hash?: string`。
- **`web/src/features/deliverables/HandoffSection.vue`**：保留导出后整文件 `hash`（初始响应 + `getJob` 轮询结果合并），下载成功后在离线框内显示「文件 SHA-256：{hash} · 下载后可用 sha256sum 核对这份文件是否被改动（页脚另有文件内自校验和）」；不新增 CSS（该行用内联 `flex-basis: 100%; overflow-wrap: anywhere`）。
- **`content/i18n/{zh-CN,en-US}/ui.json`**：+1 键 `handoff.offline.hash`（988 → 989）。
- **`web/src/features/deliverables/HandoffSection.test.ts`**：mock 的导出结果带 `hash`，断言 `.handoff-offline-hash` 显示该 64 位摘要。
- **契约**：无变更（76 命令 / 23 工具 / 100 schema / 21 错误码；schema v22 / 34 表）。

## 6. 不学什么

- **不学** hereditas 的客户端解密盒与 Auth0 waitTime：身份与等待外包给外部 IdP，家人还得先注册/登录；我方是本地可信发布 + 冷却期，离线包按设计不含机密。
- **不学** rememory 的 README.txt / 独立 MANIFEST 文件 / 二维码邮寄 / 词表：我们是单 HTML 形态，不拆成多文件（避免「只转发了 HTML 丢了说明」的半包）；QR 需要新增二维码生成依赖，本批不引。
- **不学** SingleFile 的「抓取任意网页」通用引擎：我们只导出自己的模板页面，自包含靠单一模板 + 内联 CSS 实现，不需要注入/资源内联框架。
- **不引入** 新表或新依赖：限速计数复用 `app_settings`，自校验用已有的 `sha2`。

## 7. 实施记录（2026-12-30，第一批）

### 7.1 已落地

见 §5。行为闭环：
- **口令限速**：`handoff.passcode = 246810` → 家人页连续 4 次错口令 401「口令不正确，请重新输入」 → 第 5 次 429 + `Retry-After: 900`「口令错误次数过多」 → **重启服务端进程**（重启后保险库自动上锁，家人页暂时关闭）→ 解锁 → 再提交**正确**口令仍是 429（`app_settings` 里的 `blockedUntil` 还在）→ 持有人改口令即清空。
- **离线包**：交付页「家人领取」→ 下载离线交接包 → 框内显示整文件 SHA-256（与下载文件 `sha256` 一致）→ 用 `file://` 直接打开下载的 HTML：页脚有「内容自校验（SHA-256）」+ 64 位校验和 + 自检方法；把校验和改回 64 个 0 后重算 `sha256` 等于显示值；无任何脚本/外链资源。

### 7.2 测试与验证（本批）

- `cargo test -p digilegacy-domains`：**72 通过**（R3 新增 2 个、扩充 1 个）。
- `cargo test -p digilegacy-application`：**67 通过**（R3 新增 1 个 deliver 测试；handoff 测试数不变——删 1 个内存结构测试、加 1 个重启持久化测试）。
- `cargo test -p digilegacy-server`：**35 通过**（未改，回归；其中 `family_passcode_failures_are_throttled_with_429_and_retry_after` 原样通过）。
- `cargo fmt --all`；`cargo clippy -p digilegacy-domains -p digilegacy-application -p digilegacy-server --all-targets -- -D warnings` 通过。
- 前端：`vue-tsc --noEmit` 干净；`vitest run src/features/deliverables/HandoffSection.test.ts` 6 通过（全量 vitest 未重跑）；`npm run build` + `tools/bench/web-budget.mjs` OK：**JS gzip 245.18/247、CSS gzip 51.99/52、总 gzip 297.17/299**（未上调预算）。
- 无头浏览器 + HTTP 端到端（`/tmp/dg_r3_ui_check.py`，Chromium 1440×960 / 390×844，`/tmp/dg-r3-shots/result.json`）：**24/24 PASS**
  - HTTP：4×401 + 第 5 次 429 且 `Retry-After ≤ 900`；**重启 + 解锁后正确口令仍 429（`retry=899`）**；
  - Web（持有人）：切到「家人领取」标签 → 点「下载离线交接包」→ 下载到 `digilegacy-offline-pack.html`（28,543 字节）→ 框内出现「文件 SHA-256：d289…6532」且等于该文件 sha256；
  - 离线文件：`id="dgl-checksum"` 为 64 位十六进制，置 0 重算相等；无 `<script>/<link>/<img>/@import/url(`；`file://` 打开页脚渲染校验块、无 console 报错；390px 无溢出；
  - 家人页：口令表单 → 提交后显示「口令尝试次数过多，请在 880 秒后重试」且页面不含继承人姓名。
  - 截图：`/tmp/dg-r3-shots/`（`r3-00-deliverables.png`、`r3-01-handoff-section.png`、`r3-02-owner-export-hash.png`、`r3-03-offline-desktop-top.png`、`r3-04-offline-desktop-footer.png`、`r3-05-offline-mobile-top.png`、`r3-06-offline-mobile-footer.png`、`r3-07-family-passcode-form.png`、`r3-08-family-locked.png`）。

### 7.3 仍未做（留下批）

- **C-14 剩余**：二维码（需引依赖，未做）、离线包多语言（随页面语言 zh-CN；en-US 导出未在离线页验证）、独立 README/manifest（单文件形态不做）。
- **限速范围**：本批只持久化了**领取页口令**的限速；保险库解锁的 `UnlockGuard` 仍是进程内状态（另一条线，未动）。
- 全量 `./tools/verify.sh` 与全量 `vitest run` 未在本批重跑（只跑受影响文件与构建）。