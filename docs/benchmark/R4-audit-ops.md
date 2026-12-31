# R4 · 审计与运维 · immudb（主参照）/ rekor · healthchecks（对照）

> 状态：**实施中（第一批已落地）** · 2026-12-31 · 覆盖 C-16..C-18
> 说明：参照行号以 2026-12-30 克隆的 `references/**` 为准；我方行号为第一批改动后的 `core/**`、`apps/server/**`、`apps/cli/**`、`web/**`。

## 1. 参照机制

**immudb（客户端审计器：本机状态文件 + 每次比对）**

- immudb 的 `auditor` 不是只查服务端：它在**客户端本地**保存上次已验证的状态（`pkg/client/auditor/auditor.go:196-212`，`a.history.Get(serverID, dbName)` 得到 `prevState`），每轮审计拿服务端当前最新状态与它比较。
- 两条判定：**服务端变空但本地有旧状态 → 直接中止并报错**（`auditor.go:300`：`database is empty on server ... but locally a previous state exists with hash %x at id %d`）；否则请求带 `ProveSinceTx: prevState.TxId` 的一致性证明，并用 `store.VerifyDualProof(dualProof, prevState.TxId, state.TxId, prevHash, stateHash)` 验证「新状态是从旧状态延伸出来的」（`auditor.go:324`、`embedded/store/verification.go:127`）。
- 关键思想：**信任的根不在被审计的那份数据库里**——账本（状态文件）放在外面，回滚/替换才会露馅。

**rekor（透明日志收据，仅概念参照）**

- `pkg/api/entries.go:129,188,481,490` 为每条记录返回 `models.InclusionProof`（含 `rootHash`、`treeSize`、`hashes` 审计路径、签名检查点）。即：对外给出「这条记录在某一版 Merkle 树里」的可独立验证收据，并靠签名的树头（checkpoint）防伪造。
- 与我们的差别：rekor 是**多方可验证的公共日志**（Trillian + 外部见证签名）；我们是**单机自托管**的应用，没有外部见证者。所以本批只学「收据/锚点要落在可比较的外部记录上」这一点，不做 Merkle 包含证明与第三方签名。

**healthchecks（周期 + 宽限的判定模型，C-18 对照）**

- `hc/api/models.py:117-123` `CheckDict.grace`；`202` `grace = DurationField(default=DEFAULT_GRACE)`；`300` `get_grace_start()` 按 `last_ping + timeout`（simple）或 cron 下次预期时间（cron）起算宽限期；`360` `frozen_now >= self.last_start + self.grace` 才判失败。
- 即「多久必须来一次（period）+ 迟到多久才算真出事（grace）」的两段式；还有「未 ping 只是 new/paused，不报警」的状态机（`get_grace_start` 对 new/paused/down 返回 `None`）。这是我方未来「持有人失联监测」要用的模型，但需要外部定时器/心跳通道，本轮未做。

## 2. 我方现状（本批之前）

- **C-16**：`core/store/src/audit.rs` 已有哈希链（`digest(prev, at, kind, subject, outcome, detail)`，`append_audit` 取 `ORDER BY id DESC LIMIT 1` 的 `hash` 作 `prev_hash`）与 `verify_audit_chain()`（返回 `{valid, checked, broken_at}`），但**只有 `diagnostics.export` 内部调用**：没有独立命令/路由/按钮，也没有任何「上次验到哪里」的外部记录。`core/store/src/audit.rs` 无 `audit_head()` / `audit_hash_at()`。结果：把整库回滚到旧检查点（其链本身仍自洽）不会被发现——链只证明「行与行之间没断」，不证明「没有丢掉后面的行」。
- **C-17**：`security.checkpoint.{list,create,verify,restore,export,import}` 齐全；`verify_checkpoint` 只校验检查点文件自身（format / size / db_sha256 / mac），**从未真的把它恢复出来打开验证**。真正的恢复要 `schedule_restore` + 重启进程（`apply_pending_restore` 在 `from_env` 里执行），所以平时没人知道「这份检查点能不能用」。
- **C-18**：`Application::health()` 返回 `{status:"ok", mode, version, contracts, schemaVersion, tables, store}`——只在被问的时候回答；没有任何主动心跳外发。参照的 healthchecks period+grace 需要外部服务与出站通道（与我们 R2 判 DEFER 的 C-09 同源）。

## 3. 差距与判定

| # | 差距 | 判定 | 两边依据 | 影响 / 下一步 |
|---|---|---|---|---|
| C-16 | 审计链只有内部哈希 + checkpoint；无「上次状态」记录，回滚旧库不可见 | **PARTIAL · 已实施（第一批）** | immudb `auditor.go:196-212,300,324`（本地状态文件 + 比对）↔ `audit.rs::verify_audit_chain` | **已做**：库外锚点文件 `audit-anchor.json`（与 `DIGILEGACY_DB` 同目录，记 `{id, hash, verifiedAt}`）；新命令 `audit.verify`（read：校验链 + 结算锚点，状态 `created/advanced/ok/rollback/none`）与 `audit.reanchor`（write：链完整时显式接受当前链头，并自带一条 `audit.reanchor` 审计）；服务端 `/api/v1/audit/verify`、`/api/v1/audit/reanchor`；CLI `audit verify` / `audit reanchor --allow-write`；Web 设置 → 审计卡片「校验审计链」「以当前链头重新锚定」红色回滚提示。**未做**：Merkle 包含证明、外部可验证收据/第三方签名锚定（见 §6） |
| C-17 | 检查点只验文件、不真正恢复打开；无演练 | **ADOPT · 已实施（第一批）** | immudb 的校验 vs 我方 `verify_checkpoint` / `schedule_restore` ↔ `core/store/src/checkpoint.rs` | 新命令 `security.checkpoint.drill`（read）：`restore_checkpoint` 到 `temp_dir()/digilegacy-drill-<pid>-<nanos>/restored.db` → `Store::open` → `integrity_check()` + `schema_version()` + `table_count()` + `verify_audit_chain()` → 删除临时目录；服务端 `POST /api/v1/checkpoints/{id}/drill`、CLI `security drill <id>`、Web BackupPanel 每项「恢复演练」按钮 + `演练通过/演练失败` 胶囊 + 明细行。线上库完全不碰 |
| C-18 | 无常驻健康检查 / 心跳外发 | **DEFER（留 R5+ 与 C-09 同批）** | healthchecks `models.py:117-123,202,300,360`（period+grace）↔ `Application::health()` | 需要外部定时器/心跳接收方（healthchecks 式 dead-man switch 或自建 cron 探活），且要处理出站白名单与隐私；本批不引新依赖、不加后台线程，只在笔记记录机制，不改代码 |

## 4. 机制设计（为什么这样做）

1. **锚点必须放在数据库外面**：如果锚点和行一样躺在 `audit_log` 里，把整库回滚到旧检查点时锚点也跟着回去了，等于没设防。所以 `audit-anchor.json` 写到 `checkpoint_root()`（`DIGILEGACY_DB` 所在目录，与 `checkpoint/`、待恢复标记同级），由 `core/store/src/anchor.rs` 读写（`ANCHOR_FILE="audit-anchor.json"`，字段 `id / hash / verifiedAt`，camelCase）。锚点文件不存在/损坏一律当「还没有锚点」，不阻断校验；内存库（`:memory:`）没有目录可写，`anchorStatus` 恒为 `none`。
2. **五个状态，两条判定**（`Application::audit_verify`）：
   - 先 `verify_audit_chain()`；**链断** → `valid:false, chainValid:false, brokenAt:<id>`，`anchorStatus:"none"`，**不动锚点**（这时改锚点只会把现场盖掉）。
   - 链完整且有库外锚点：`audit_hash_at(anchor.id)` 与 `anchor.hash` 不同（行没了或哈希变了）→ `valid:false, anchorStatus:"rollback"`，**保留旧锚点不覆盖**（让人看到「原来信到哪」）；相同且等于当前链头 → `ok`；相同但链头前进 → 写新锚点 `advanced`；没有旧锚点且有链头 → 写 `created`。空链不写锚点。
   - 判定语义对齐 immudb：它用 `prevState` 与当前 state 的一致性证明；我们用的是「锚点那条还在不在、哈希是否一致」——在本机哈希链上等价于「新链是旧链的延伸」。
3. **回滚不自动接受，要人显式点一次**：`audit.reanchor` 是 `write` 权限（HTTP 需 Bearer token、CLI 需 `--allow-write`、Agent 需审批），且在链完整的前提下才会成功（链断返回 `CONFLICT`「审计链自身已断裂，不能重新锚定」）。它先 `self.audit("audit.reanchor", "previous=#<old> hash=<前12位>…")` 记一条审计，再把**含这条的新链头**写成锚点——所以重新锚定本身也留痕，下一次 `audit.verify` 立即 `ok`。内存库调它返回 `CONFLICT`「内存数据库没有可持久化的审计锚点」。
4. **为什么占新命令而不是塞进 `diagnostics.export`**：诊断导出会带行值/统计，不适合做日常按钮；`audit.verify` 输出只有链头/锚点状态/计数（新 schema `audit.verify.output.json`，`audit.reanchor` 复用同一输出），`checked/headId/brokenAt/anchor*` 足够 UI 直接渲染，也不泄露 `subject` 内容。
5. **恢复演练绝不碰线上库**：`security.checkpoint.drill` 先 `find_checkpoint(id)`，再 `verify_checkpoint`（文件大小/SHA-256/mac 不对直接 `INTERNAL` 报错，不进入打开阶段），然后恢复到带 pid+纳秒的临时子目录、调用和线上完全相同的 `Store::open`（含 SQLCipher 密钥与 schema 迁移），跑 `integrity_check()`（`quick_check` 语义）、`schema_version()`、`table_count()`、`verify_audit_chain()`，**无论成败都 `remove_dir_all` 清理**。`ok = integrity=="ok" && auditValid`；返回 `{id, ok, integrity, schemaVersion, tables, auditValid, auditChecked, auditHead}` 而不带任何行值或路径。`schemaVersion` 取「打开后」的版本（允许旧检查点经迁移升级）。权限定为 `read`：它只读检查点文件、只写临时目录，即使保险库锁定状态下也仍受 dispatch 的统一锁门禁（与 `security.checkpoint.verify` 一致）。
6. **为什么不给锚点加锁/签名**：锚点是本机明文 JSON，防的是「拿旧数据库文件覆盖回来」这种最常见的误操作/半懂不懂的篡改（把 `live.db` 换成三天前的备份）。对能同时改 `live.db` 和 `audit-anchor.json` 的主机级攻击者，明文本就不设防——那要的是外部见证（rekor 式透明日志 / 硬件密钥 / 异地备份），本批明确不做（见 §6）。
7. **前端零新增 CSS**：CSS gzip 预算 51.99/52 KB 已到顶。审计卡片复用 `.audit-toolbar` / `.audit-total` / `.link-button` / `.empty-note`，只加内联 flex 布局与 `color: var(--danger)`；BackupPanel 复用 `AppButton`、`StatusPill`（`ready`/`danger`）与 `.backup-meta` 展示演练明细；预算只把 `entryRawKb` 164→166（实测 165.23）。

## 5. 改动清单（第一批，已落地）

- **`core/store/src/anchor.rs`（新）**：`ANCHOR_FILE="audit-anchor.json"`、`AuditAnchor{id, hash, verified_at}`（serde camelCase）、`anchor_path(dir)`、`read_anchor(dir) -> Option<AuditAnchor>`（缺失/损坏当无锚点）、`write_anchor(dir, &anchor)`（`create_dir_all` + pretty JSON）；测试 `anchor_roundtrips_and_missing_file_reads_as_none`（往返 + `"verifiedAt"` 字段名 + 损坏文件读作 `None`）。
- **`core/store/src/audit.rs`**：`audit_head() -> Result<Option<(i64, String)>>`、`audit_hash_at(id) -> Result<Option<String>>`；测试 `head_and_lookup_track_the_last_row`。
- **`core/store/src/lib.rs`**：`pub mod anchor;`。
- **`core/application/src/lib.rs`**
  - `audit_anchor_dir()`（`:memory:` → `None`，否则 `checkpoint_root()`）；`pub fn audit_verify()`、`pub fn audit_reanchor()`；`anchor_write_error` 助手。
  - `pub fn checkpoint_drill(args)`：读 `id` → `find_checkpoint` → `verify_checkpoint` → 临时目录恢复 + `Store::open` + 四项校验 → 清理 → 返回 `{id, ok, integrity, schemaVersion, tables, auditValid, auditChecked, auditHead}`。
  - `dispatch` 新臂：`audit.verify` / `audit.reanchor` / `security.checkpoint.drill`。
  - 测试：`audit_verify_anchors_tracks_rollback_and_reanchor_accepts_restored_chain`（空链不写锚点 → `created` → `ok` → 追加两条分别 `advanced` → 删除 id≥3 模拟回滚：`valid:false, chainValid:true, anchorStatus:"rollback", anchorId:"3"` 且锚点文件保持 id 3 → `audit.reanchor` 成功、subject 为 `previous=#3 hash=<12位>…`、锚点写到新链头且审计列表多一条 `audit.reanchor` → 再验 `ok` → `UPDATE audit_log SET subject='tampered' WHERE id=1` 后 `chainValid:false, brokenAt:"1"`、`audit.reanchor` 返回 `CONFLICT`）；`checkpoint_drill_restores_into_a_scratch_dir_without_touching_the_live_store`（检查点后新增的条目不会进演练副本：`auditChecked:1`；线上仍 3 条；schema 22 / 34 表 / 完整 / 链头 64 hex；未知 id 报错）。
- **`contracts/`**
  - 新 schema：`schemas/audit.verify.output.json`（`AuditVerifyResult`，`brokenAt/anchor*` 可为 null，`anchorStatus` 枚举 `created|advanced|ok|rollback|reanchored|none`）、`schemas/checkpoint.drill.output.json`（`CheckpointDrillResult`）。
  - `commands.json` 新增 3 条（`audit.list` 之后：`audit.verify`(read)、`audit.reanchor`(write, agentApproval required, audit true)；`security.checkpoint.verify` 之后：`security.checkpoint.drill`(read)）；`mocks.json` 加 3 个 fixture；重新生成 Rust/TS/OpenAPI/清单。
  - 计数：**79 命令 / 23 工具 / 102 schema / 21 错误码**；`tools/arch-check.mjs` 的两处硬编码与 `README.md:61`、`README.zh-CN.md:61` 同步。
- **`apps/server/src/main.rs`**：路由 `POST /api/v1/audit/verify`、`POST /api/v1/audit/reanchor`（带 `headers` 走写令牌校验）、`POST /api/v1/checkpoints/{id}/drill`；测试 `audit_verify_route_is_open_and_reanchor_requires_the_write_token`（无 token 校验 200 + `anchorStatus:"none"`；reanchor 无 token 401、带 token 在内存库 409）。
- **`apps/cli/src/main.rs`**：`AuditCommand::Verify{json}` → `local(app.audit_verify(), …)`；`AuditCommand::Reanchor{allow_write,json}` → `run(&app,"audit.reanchor",…,allow_write)`；`SecurityCommand::Drill{id,json}` → `local(app.checkpoint_drill(json!({"id": id})), …)`。
- **`web/src/platform/types.ts` / `client.ts`**：`CheckpointDrillResult`、`AuditAnchorStatus`、`AuditVerifyResult`；`drillCheckpoint(id)`（`invoke`）、`verifyAudit()`（`invoke`，不走缓存——它有写锚点副作用）、`reanchorAudit()`（`write`，失效 `["audit"]`）。
- **`web/src/features/settings/SettingsView.vue`**：审计卡片工具栏右侧「校验审计链」按钮（`data-testid="audit-verify"`）+ 结果行（`data-testid="audit-verify-result"`，`role="status"`）：正常显示「审计链完整：已校验 N 条，链头 #N · 已锚定 #N」（重新锚定后为「已重新锚定到 #N」）、链断显示「审计链在第 N 条断裂…」、回滚显示红色「检测到回滚或被替换：锚点 #X 已不在当前链中…」+「以当前链头重新锚定」按钮（`data-testid="audit-reanchor"`），重新锚定后重置分页并重载列表。
- **`web/src/features/settings/BackupPanel.vue`**：每个检查点多一个「恢复演练」`AppButton`；`drillResult` 驱动标题行 `演练通过/演练失败` `StatusPill` 与第二行 `.backup-meta`（`data-testid="drill-detail"`）「临时目录恢复：完整性 ok · schema v22 · 34 张表 · 审计链校验 N 条 · 链头 <前12位>…」；成功同时弹提示条 `backup.drilled`。
- **`content/i18n/{zh-CN,en-US}/ui.json`**：+15 键 ×2（`settings.audit.verify/verifying/verifyPass/anchored/reanchored/verifyBroken/verifyRollback/verifyFail/reanchor/reanchoring`、`backup.drill/drillPass/drillFail/drillDetail/drilled`），989 → 1004。
- **`tools/bench/budgets.json`**：`entryRawKb` 164→166，`_note` 追加 R4 记录。
- **文档**：本文件；`docs/plan/10-对标学习计划.md` §8 R4 行、§9 变更记录；`docs/plan/06-项目管理与缺口登记.md` §31；`CHANGELOG.md`、`docs/zh-CN/CHANGELOG.md` `[Unreleased]`。

## 6. 不学什么

- **不做 rekor 式 Merkle 包含证明 / 签名收据**：那是给「无信任第三方」的公开日志用的（Trillian 树 + 签名检查点 + 包含/一致性证明接口）。我们单机自托管、没有外部验证者，做 Merkle 路径也只是自己证明给自己看，复杂度却很高；本机哈希链 + 库外锚点已经能抓住「用旧库覆盖」这一真实风险。
- **不做外部时间戳/透明日志锚定**（tlock / 远程见证 / 公证）：要联网依赖与身份，与本项目「离线可跑、自托管」定位冲突，留给需要合规证明的场景另议。
- **不照搬 immudb 的「每轮全量重证明 + 值完整性抽查（`verifyValuesInRange`）」**：immudb 是面向多租户 KV 的独立进程；我们的审计链只有几千行，`verify_audit_chain` 一次全量扫完，无需分批证明协议。
- **不学 healthchecks 去做周期心跳**（C-18 DEFER）：healthchecks 本体是「别人来 ping 我、超时未 ping 按 grace 判失败」的外部服务；我们既不想在应用里起常驻定时器，也不想默认往外发心跳，等有产品化的失联监测需求（与 C-09 同批）再设计。
- **不动 schema**：锚点在库外文件、演练只在临时目录，schema 保持 v22 / 34 表。

## 7. 实施记录（2026-12-31，第一批）

### 7.1 已落地

见 §5。行为闭环（浏览器 + HTTP 脚本 `/tmp/dg_r4_ui_check.py` 实测）：
- **首次校验**：API `POST /api/v1/audit/verify` → `anchorStatus:"created"`，DB 同目录出现 `audit-anchor.json`（`id/hash/verifiedAt` 与响应一致）；再验一次 → `ok`。
- **页面校验**：设置 → 安全与数据 → 「最近审计」右侧点「校验审计链」→ 结果框「审计链完整：已校验 3 条，链头 #3 · 已锚定 #3」。
- **回滚检测**：把锚点改成当前链中不存在的 `#10` → API 返回 `valid:false, chainValid:true, anchorStatus:"rollback", anchorId:"10"` 且不改写锚点文件 → 页面显示红色「检测到回滚或被替换：锚点 #10 已不在当前链中。若是你用旧检查点恢复的，请确认后重新锚定」+「以当前链头重新锚定」按钮。
- **重新锚定**：点按钮 → 「审计链完整：已校验 3 条，链头 #4 · 已重新锚定到 #4」；审计列表刷新，首行出现 `audit.reanchor / previous=#10 hash=ffffffffffff…`；锚点文件 `id=4` 与新链头一致，下一次 `audit.verify` 为 `ok`。
- **恢复演练**：创建检查点「R4 演练」→ BackupPanel 该行多出「恢复演练」→ 点击后胶囊变「演练通过」，明细行「临时目录恢复：完整性 ok · schema v22 · 34 张表 · 审计链校验 4 条 · 链头 799fc11b648c…」，顶部提示「检查点“R4 演练”已在临时目录完成恢复演练，线上数据未被改动。」；API `POST /api/v1/checkpoints/{id}/drill` 同结果。
- **移动端（390×844）**：回滚提示与再锚定按钮、演练明细均正常换行无横向溢出；桌面/移动 console 均无错误。

### 7.2 测试与验证（本批）

- `cargo test -p digilegacy-store`：**21 通过**（R4 新增 2 个：anchor 往返、audit head 查询）。
- `cargo test -p digilegacy-application`：**69 通过**（R4 新增 2 个：审计锚定全生命周期、检查点演练）。
- `cargo test -p digilegacy-server`：**36 通过**（R4 新增 1 个路由测试）。
- `cargo test -p digilegacy-domains`：**72 通过**（未改，回归）。
- `cargo fmt --all`；`cargo clippy -p digilegacy-store -p digilegacy-domains -p digilegacy-application -p digilegacy-server -p digilegacy-cli --all-targets -- -D warnings` 通过。
- 契约：`node tools/generate.mjs --check` 通过；`node tools/arch-check.mjs` OK（**79 命令 / 23 工具 / 102 schema / 21 错误码**）。
- 前端：`vue-tsc --noEmit` 干净；`vitest run src/features/routesA11y.test.ts src/platform/demoMock.test.ts src/features/deliverables/HandoffSection.test.ts` 3 文件 26 通过（全量 vitest 未重跑）；`npm run build` + `tools/bench/web-budget.mjs` OK：**entry 165.23/166、JS gzip 246.76/247、CSS gzip 51.99/52、总 gzip 298.75/299**（仅上调 entry 164→166，CSS 零改动）。
- 无头浏览器 + HTTP 端到端（`/tmp/dg_r4_ui_check.py`，Chromium 1440×960 / 390×844，`/tmp/dg-r4-shots/result.json`）：**21/21 PASS**。截图：`/tmp/dg-r4-shots/`（`r4-01-audit-verified.png`、`r4-01b-audit-verified-card.png`、`r4-02-audit-rollback.png`、`r4-03-audit-reanchored.png`、`r4-04-backup-drill.png`、`r4-04b-backup-drill-row.png`、`r4-05-mobile-audit-rollback.png`、`r4-06-mobile-backup-drill.png`）。

### 7.3 仍未做（留下批 / 边界）

- **C-16 边界**：锚点是本机明文文件，防的是「旧库覆盖/单点回滚」而非主机级攻击者；Merkle 收据、外部透明日志/签名锚定未做（§6）。「链断」分支只有 Rust 测试覆盖（要篡改加密库才能造），浏览器脚本只演练了回滚分支。
- **C-18 DEFER**：健康心跳/失联监测未做；healthchecks 的 period+grace 模型记在 §1 供后续与 C-09（外部定时/通知通道）一批设计。
- **R2 遗留 C-11**（通知渠道扩展 shoutrrr/apprise）：本轮未纳入，仍挂 OPEN。
- 全量 `./tools/verify.sh` 与全量 `vitest run` 未在本批重跑（只跑受影响文件与构建）。
