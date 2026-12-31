# R2 · 签到与触发链 · lastsignal（主参照）/ healthchecks · deadcheck（对照）

> 状态：**实施中（第一批已落地）** · 2026-12-30 · 覆盖 C-06..C-12
> 说明：lastsignal 行号以 2026-12-30 的 `references/lastsignal` 克隆为准；我方行号为第一批改动后的 `core/**`、`apps/server/**`。

## 1. 参照机制 — lastsignal

- **提醒节奏（attempt-based）**：`app/jobs/process_checkins_job.rb`
  - `process_initial_attempts`：`next_checkin_at <= Time.current` 且 `checkin_attempts_sent == 0` → 第 1 封提醒；
  - `process_followup_attempts`：`next_attempt_due_at <= now` → 第 2..N 封（`effective_checkin_attempts` 封顶，最后一封是 cooldown warning）；
  - 状态机 `active → grace → cooldown → delivered`：第 1 封留在 active，第 2 封起进 grace，最后一封进 cooldown 并开始交付倒计时（`cooldown_warning_sent_at` 起算 `delivery_due_at`）；
  - `process_delivery`：`delivery_due_at <= now` 且无 trusted-contact 暂停 → 交付；
  - `process_trusted_contact_pings`：进 cooldown 后 ping 紧急联系人（`TrustedContactMailer.ping`），联系人可暂停交付。
- **一次性签到令牌 + 防预取**：
  - `generate_checkin_token(user)`：`SecureRandom.urlsafe_base64(32)`，只存 **SHA-256 摘要**（`checkin_token_digest`），每发一封提醒就 `update_columns` 轮换 —— 旧链接立即失效；
  - `CheckinsController#confirm`（`GET /checkin/confirm/:token`）只渲染确认页；`#complete`（POST）在行锁事务里 `confirm_checkin!`；`after_action :prevent_public_checkin_caching` 禁缓存；
  - `ExternalCheckinsController`：独立 `external_checkin_token`，Bearer 认证，供自动化脚本替用户签到（`POST /api/v1/external_checkin`）。
- **邮件种类**（`app/mailers/checkin_mailer.rb`）：`reminder`（第一次）、`grace_period_warning`（中间）、`cooldown_warning`（最后警告，带 `delivery_due_at`）、`delivery_notice`、`reset_after_delivery_notice`；邮件在「决定发送的那一刻」把下次时间/交付时间算好传入，避免 worker 渲染时读到过期时间。
- **对照 healthchecks / deadcheck**：healthchecks 用 `Period + Grace` 模型（`hc/api/models.py:123,202,300-360`），到期后先进 grace，grace 内 ping 仍算准时；deadcheck 把「外部存活」外包给 Healthchecks.io 的 schedule+grace（`internal/provider/healthchecksio/healthchecksio.go:116-126,207-213`），解决单机停摆时还能触发（对应 C-09）。

## 2. 我方现状（本批之前）

- `core/domains/src/plan.rs::evaluate` 只在 `now >= last_check_in + days` 后启动 stage 1；stage 1→2→3 只 `insert_event`，只有 stage 4 才 `notify::enqueue_final`；全仓无 `remind` 逻辑（C-06 / C-07）。
- `notify.rs` 的接收人来自 `recipient_rows`（紧急联系人 / 主继承人 / `heirs` 表），**不包含持有人本人**；`user_profile.email` 列存在但 `plan.profile.set` 只接收 `name`（C-06 的投递前置缺口）。
- 签到只有 `POST /api/v1/trigger/checkin` 与控制台按钮（`core/application/src/lib.rs::checkin`）；没有邮件链接、没有两步确认（C-08）。
- `plan::evaluate` 的 stage 事件没有把 `event_id` 暴露出来（`insert_event` 返回 `()`），无法按事件去重地挂通知（`notification_outbox` 的唯一键是 `(trigger_event_id, recipient)`）。

## 3. 差距与判定

| # | 差距 | 判定 | 两边依据 | 影响 / 下一步 |
|---|---|---|---|---|
| C-06 | 到期前没有任何提醒（无 T-7d / T-1d / 当日） | **ADOPT · 已实施（第一批）** | lastsignal `process_checkins_job.rb` 提醒节奏 ↔ `plan.rs::evaluate` | 到期前 7 天 / 1 天各一档，超期当日在触发启动时补一封「已超期」；每档每个签到周期只发一次（`trigger_events` 去重）；`plan.profile.set` 新增 `email` 作为收件人 |
| C-07 | stage 1–3 不对外发任何通知（只写 `trigger_events`） | **ADOPT · 已实施（第一批）** | lastsignal 逐封升级的措辞（reminder → grace → cooldown）↔ `plan.rs` stage 循环 | stage1/2/3 各 `enqueue_stage` 一封给继承人/紧急联系人，正文只做确认提示与阶段说明，**不含**任何链接、密码或资产信息 |
| C-08 | 签到只有控制台按钮 / `POST /api/v1/trigger/checkin`；无邮件签到链接、无「打开≠签到」防预取设计 | **ADAPT · 已实施（第一批）** | lastsignal `CheckinsController` 两步确认 + `generate_checkin_token` 摘要轮换 ↔ `application::checkin()`、`main.rs:228` | 新增 `/checkin/{token}`：GET 只渲染按钮、POST 才签到；令牌摘要存 `app_settings.checkin.token`、每次发提醒轮换、任何一次签到即清空。**仍未做**：面向自动化的外部签到 API（lastsignal 的 `ExternalCheckinsController`） |
| C-09 | 单机存活假设：关机/宕机则整条触发链停摆 | **DEFER（记录方案）** | healthchecks `Period+Grace`、deadcheck `provider/healthchecksio` | 需要外部 provider 抽象与出站依赖；留给 R4（健康检查 / 心跳）一起评估，本轮不改 |
| C-10 | 无多节点互看 / 双组件密钥分离 | **DEFER** | posthumous 联邦、dead-man-hand（DMH + Vault） | 不是本轮范围；记入后续候选 |
| C-11 | 通知渠道只有 SMTP + Webhook | **待 R4 评估** | shoutrrr / apprise | 本轮新增的三类通知都走既有 `notification_outbox`，渠道扩展留给 R4 |
| C-12 | verifier 邀请/确认生命周期（有效期、撤销、改派、确认截止）待核对 | **未开始** | Bitwarden EA、`release.rs` `Verifier` | 留下批：读 Bitwarden EA 的邀请 5 天 / wait time ≥1 天 / takeover 流程后逐项对照 |

## 4. 机制设计（为什么这样做）

1. **提醒去重用事件而不是加列**：`notification_outbox` 已有 `UNIQUE(trigger_event_id, recipient)`。每档提醒先写一条 `trigger_events`（kind=`remind.7d` / `remind.1d`），再用它的 id 挂 outbox 行；判断「本轮是否已发」= `SELECT created_at FROM trigger_events WHERE kind=? ORDER BY id DESC LIMIT 1` 是否晚于 `last_check_in`。签到会推进 `last_check_in`，自然开启下一轮；无需改 schema（仍 v22 / 34 表）。
2. **提醒文案只给「下一步」**：到期前邮件写剩余天数 + 快捷签到链接；超期邮件（`trigger.overdue`）在 stage 1 启动的同一事务里入队，说明「触发链已启动」并给签到链接（签到会重置并撤回）。
3. **令牌单活 + 轮换**：参考 lastsignal，`checkin.token` 只存摘要；每次发提醒（7d / 1d / 超期）都会 `issue_token` 覆盖旧摘要，旧邮件里的链接立即 410；这与 lastsignal「每封提醒 `generate_checkin_token` 覆盖 digest」一致，不引入多令牌表。
4. **GET ≠ 签到**：`/checkin/{token}` 的 GET 只做 `verify_token` 渲染页面（无状态写入），POST 才在事务内 `verify_token` 再执行签到并 `clear_token` —— 邮件扫描器/链接预览只会命中 GET。响应沿用 `family_html_response`（no-store / no-referrer / noindex / CSP `default-src 'none'`、`form-action 'self'`）。
5. **持有人邮箱作为一等字段**：`Holder.email` + `plan.profile.set.email`（省略 = 不改，空串 = 清空），`notify::enqueue_holder_reminder` 读 `user_profile.email`；为空时 outbox 行落 `blocked` 并写明「未配置持有人邮箱」，和现有「未配置接收人」行为一致。
6. **阶段通知的接收人**复用 `recipient_rows`（紧急联系人 → 主继承人 → 全部继承人，按值去重），与最终通知同源，不新增名单概念。

## 5. 改动清单（第一批，已落地）

- **`core/domains/src/checkin.rs`（新）**：`TOKEN_KEY="checkin.token"`、`CheckinToken{digest,issued_at}`、`issue_token` / `verify_token` / `clear_token` / `token_active` / `checkin_url` / `public_url`；摘要用 `handoff::hash_token`（SHA-256），比较用常量时间；2 个单测（轮换后旧令牌失效、URL 拼接）。
- **`core/domains/src/lib.rs`**：注册 `pub mod checkin;`。
- **`core/domains/src/notify.rs`**：
  - 常量 `REMIND_LEAD_7D` / `REMIND_LEAD_1D` / `REMIND_DUE`（`"7d"` / `"1d"` / `"due"`）；
  - `enqueue_holder_reminder(conn, at, event_id, bucket, checkin_token)`（kind `trigger.remind` / `trigger.overdue`，recipient = 持有人邮箱，role `持有人`，`blocked` 兜底）；
  - `enqueue_stage(conn, at, event_id, stage)`（kind `trigger.stage1|2|3`，recipient = `recipient_rows`，正文只含阶段说明）。
- **`core/domains/src/plan.rs`**：
  - `Holder` 增 `email`；`ProfileInput` 增 `email: Option<String>`；`set_profile` 用 `CASE WHEN ?4=1` 实现「省略不改、空串清空」；`get()` 读取 `coalesce(email,'')`；
  - `insert_event` 返回 `i64`（rowid）；
  - `evaluate`：armed 分支按剩余时间分档（≤1 天 → `remind.1d`，≤7 天 → `remind.7d`），`reminder_sent_since(kind, last_check_in)` 去重，写事件 → `issue_token` → `enqueue_holder_reminder`；stage 推进循环与触发启动处 `enqueue_stage`；触发启动额外发 `trigger.overdue` 给持有人。
- **`core/application/src/lib.rs`**：`checkin()` → `checkin_with(None)`；新增 `checkin_via_token`（事务内先 `verify_token`，失败 `INVALID_ARGS` 且不落任何行）、`checkin_link_state`（只读 `{valid}`）；任何成功签到在同一事务里 `checkin::clear_token`，audit 为 `trigger.checkin`（`via=email_link`）。
- **`apps/server/src/main.rs`**：路由 `.route("/checkin/{token}", get(checkin_link_get).post(checkin_link_post))`；`checkin_page`（无脚本零依赖，样式与见证人页同族）；GET 有效 200 / 无效 410 Gone；POST 成功显示「下一次签到日期」；静态回退对 `/checkin`、`/verify` 也返回 404 而不是 `index.html`。
- **契约**：`contracts/schemas/plan.profile.input.json` 增 `email`（≤254，可选）；`contracts/schemas/plan.output.json` 的 `holder` 增 `email`（required）。命令 / 工具 / schema / 错误码数量不变（76 / 23 / 100 / 21）。
- **Web**：`platform/types.ts` `Plan.holder.email`；`platform/client.ts` `setPlanProfile(name, email?)`（`undefined` 不传 → 保留原值）；`PlanningView.vue` 资料表单加「提醒邮箱（可选）」+ 前端格式校验 + holder 卡片展示邮箱 + 触发卡片脚注「到期前 7 天、1 天会发邮件提醒持有人；触发后按阶段通知继承人。」；i18n 中英各 +6 键（982 → 988）；`PlanningView.test.ts` 3 个新/改测试。
- **测试**：`plan.rs` 新增 `pre_due_reminders_fire_once_per_bucket_with_checkin_link`、`overdue_start_notifies_holder_and_heirs_in_stages`，并升级 `evaluate_due_trigger_starts_once_then_advances` 的 outbox 断言（9 行：final×2 / overdue×1 / stage1..3 各×2）；`checkin.rs` 2 个；application 新增 `checkin_link_token_is_single_use_and_resets_trigger`、`profile_set_keeps_or_clears_holder_email_for_reminders`；server 新增 `checkin_link_get_is_read_only_and_post_is_single_use`。

## 6. 不学什么

- **不学** lastsignal 的多封 attempt 节奏（N 封可配、grace/cooldown 两段状态机）：我们的等待期已经是 stage1→2→3 三段固定天数，再叠 N 封提醒会让用户困惑；只取「到期前 7d / 1d + 超期当日」三档。
- **不学** trusted-contact ping / 联系人暂停交付：现有见证人（verifier）+ 冷却期已覆盖「外部人叫停」的职责，不重复造第二套。
- **不学** 外部签到 token（`ExternalCheckinsController`）的存储放在 `users` 表上的做法；若做，直接复用 `checkin.rs` 的摘要存储与轮换规则即可（见 §7.3）。
- **不照搬** Rails job / mailer 的分层与文案；文案按我们既有中文语气与 `family_html_response` 风格重写。
- **不引入** healthchecks / deadcheck 的外部托管依赖（C-09 继续 DEFER，留 R4）。

## 7. 实施记录（2026-12-30，第一批）

### 7.1 已落地

见 §5 改动清单。行为闭环：`plan.profile.set{email}` → `trigger.evaluate`（到期前 ≤7d / ≤1d）→ `notification_outbox(kind=trigger.remind, 带 /checkin/<token>)` → 邮件链接 GET 确认页 → POST 签到 → `trigger_events(checkin)` + `triggered_at=''` + `release::reset_round_in` + `handoff::revoke_all_in` + `checkin::clear_token`。超期：`trigger.evaluate` 启动 stage1 → `trigger.stage1`（继承人）+ `trigger.overdue`（持有人，带链接）。

### 7.2 测试与验证（本批）

- `cargo test -p digilegacy-domains`：70 通过（含新增 4 个）。
- `cargo test -p digilegacy-application`：66 通过（新增 2 个）。
- `cargo test -p digilegacy-server`：35 通过（新增 1 个）。
- 前端：`vue-tsc --noEmit` 干净；`vitest run` 31 文件 / 167 通过（PlanningView 新增 2 个 + 改 1 个）；`npm run build` + `tools/bench/web-budget.mjs` 通过（未上调预算：JS gzip 244.90/247、CSS gzip 51.99/52、总 296.89/299）。
- 无头浏览器（`/tmp/dg_r2_ui_check.py`，Chromium 1440×1000 / 820×900 / 390×844）：**20/20 PASS** —— 资料表单邮箱 + 提示、无效邮箱前端拦截、「持有人」卡片展示邮箱、触发卡提醒脚注；`trigger.checkin` + `trigger.configure{days:1}` + `trigger.evaluate` 后 outbox 恰好 1 条 `trigger.remind`（收件人 holder@example.com、正文含 `/checkin/<43 字符令牌>`），二次 evaluate 不重复；事件时间线显示「到期前 1 天提醒」；邮件链接页 GET 只渲染按钮（`lastCheckIn` 不变）→ 点击 POST 后「已确认签到」并显示下一次签到日期 → `lastCheckIn` 前移、事件新增 `checkin` → 旧链接再开 410「签到链接已失效」；390px 编辑表单无横向溢出、无页面报错。截图：`/tmp/dg-r2-shots/`（`r2-01..r2-10`）。
- `node tools/generate.mjs --check`、`node tools/arch-check.mjs`：通过（76 / 23 / 100 / 21）。
- `cargo fmt --all -- --check`、`cargo clippy -p digilegacy-domains -p digilegacy-application -p digilegacy-server --all-targets -- -D warnings` 通过。

### 7.3 仍未做（留下批）

- **C-08 剩余**：自动化签到 API（Bearer token，对应 lastsignal `ExternalCheckinsController`）——需要新契约命令或公开路由 + 令牌管理 UI；本轮不做。
- **C-09 / C-10**：外部存活 provider、多节点 / 双组件；DEFER。
- **C-11**：通知渠道扩展（shoutrrr / apprise 对照）；R4 处理。
- **C-12**：verifier 邀请生命周期对照；未开始。
- 全量 `./tools/verify.sh` 未在本批重跑（只跑分项测试与构建）。