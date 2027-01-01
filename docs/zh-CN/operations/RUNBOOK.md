# 运行手册

本手册假设数据库、密钥文件与 CLI 在同一台单节点主机上。命令使用 `digilegacy-cli`；从源码运行时等价于 `cargo run -q -p digilegacy-cli --`。

## 环境变量

把变量放进 root 所有、权限 `0600` 的环境文件。不要把密钥写进仓库、shell history 或 unit 文件。

| 变量 | 必需 | 含义 |
|---|---|---|
| `DIGILEGACY_DB` | 建议 | 数据库绝对路径，例如 `/var/lib/digilegacy/digilegacy.db`；默认相对工作目录的 `data/digilegacy.db`。 |
| `DIGILEGACY_DB_KEY_FILE` | 加密部署必需 | 32 字节 SQLCipher 密钥文件。丢失后数据库无法解密；必须与数据库分开备份。 |
| `DIGILEGACY_CONFIG_KEY_FILE` | 可选 | 连接配置的独立密钥。缺省时从数据库密钥派生域密钥。 |
| `DIGILEGACY_BIND` | 是 | API 与 Web 控制台的绑定地址，默认 `127.0.0.1:8787`；远程访问应经反向代理。 |
| `DIGILEGACY_WEB_DIR` | 可选 | 构建好的 Web 控制台目录；缺省自动寻找安装布局 `<prefix>/web` 或源码目录 `web/dist`。找不到时仅提供 API。 |
| `DIGILEGACY_API_TOKEN` | 写入需要 | 写路由的 Bearer token。未配置时写路由保持关闭。 |
| `DIGILEGACY_ALLOW_PRIVATE_NETWORK` | 仅 LAN 集成 | `1`、`true` 或 `yes` 放行 DNS 解析后的私网地址；云元数据始终拒绝。 |
| `DIGILEGACY_OUTBOUND_ALLOWLIST` | 可选 | 逗号分隔的主机 allowlist，例如 `smtp.example.com,*.feishu.cn`；设置后其他出站主机在 DNS 解析前即拒绝。 |
| `DIGILEGACY_ALLOWED_HOSTS` | 域名或反向代理访问需要 | 除 `localhost` / `*.localhost` 和 IP 字面量之外，允许出现在 HTTP `Host` 头里的主机名，逗号分隔，例如 `legacy.example.com`；`DIGILEGACY_PUBLIC_URL` 的主机自动放行。其他 `Host` 一律返回 `403 FORBIDDEN`（防 DNS 重绑定）。 |
| `DIGILEGACY_POLICY_URL` / `TOKEN` | 可选 | 远端政策 feed 回退；优先使用已保存的 `policy` 连接。 |
| `DIGILEGACY_SMTP_*`、`DIGILEGACY_WEBHOOK_*` | 可选 | 通知回退；优先使用已保存连接。 |

### Host 头校验（防 DNS 重绑定）

读接口无需写令牌，本机服务不能对任意域名都作出响应，否则恶意网页可通过 DNS 重绑定指向 `127.0.0.1` 读取数据。`Host` 为 `localhost`、`*.localhost`、IPv4/IPv6 字面量，或列在 `DIGILEGACY_ALLOWED_HOSTS` / `DIGILEGACY_PUBLIC_URL` 中的主机才放行，其他 `Host` 返回 `403 FORBIDDEN`。nginx 配置了 `proxy_set_header Host $host` 时，必须把公网域名加入 `DIGILEGACY_ALLOWED_HOSTS`（或设置 `DIGILEGACY_PUBLIC_URL`），否则所有经代理的请求都会失败。不带 `Host` 的请求（HTTP/1.0）交给路由处理；浏览器请求总会带 `Host`。

### 出站网络

连接测试、政策同步与 SMTP 投递都只解析一次目标、校验全部返回地址，再连接这批已验地址，消除“校验后连接时重新解析”的 DNS rebinding 窗口。私网地址需要 `DIGILEGACY_ALLOW_PRIVATE_NETWORK`；云元数据地址始终拒绝。出站客户端有意忽略 `HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY`，因为代理会重新解析目标。若部署必须走出口代理，应在受控代理处终止连接并单独放行代理，不要把这些客户端指向代理。

生产环境应设置 `DIGILEGACY_OUTBOUND_ALLOWLIST`，只列出实际使用的邮件、Webhook、飞书与企业微信主机。通配符只匹配子域名（`*.example.com` 不匹配 `example.com` 本身）。

### DNS 重绑定演练

解析器有单元测试，端到端行为可在隔离的 user/network/mount 命名空间中复现：

```bash
cargo build -p digilegacy-security --example dns_rebind_probe
unshare -Urnm python3 tools/security/dns_rebind_drill.py
```

演练在 `127.0.0.1:53` 起假 DNS，在 `8.8.8.8` 起 TCP 服务。探针只解析一次
`rebind.test`，随后 DNS 答案切到 `10.0.0.1`，探针仍必须用第一次校验过的
`8.8.8.8` 建连，且 A 查询恰好 1 次；另起进程在切换后解析必须被拒绝。该演练只用于源码检出目录下的测试机，依赖 Linux 用户命名空间，不能对生产解析器运行。

启动 API：

```bash
set -a
. /etc/digilegacy.env
set +a
exec /opt/digilegacy/bin/digilegacy-server
```

健康检查：

```bash
curl -fsS http://127.0.0.1:8787/api/v1/health
```

期望包含 `success: true`、`schemaVersion: 22`、`tables: 34`。健康响应只证明进程能打开存储，不证明写 token 或外部集成可用。

**本机直接打开：** 发布包运行 `digilegacy-start` 后，API 会从同源托管 `<prefix>/web`，终端打印 `http://127.0.0.1:8787/` 与本机登录链接（`#token=…`，只在当前浏览器会话生效、读取后从地址栏移除）。本机使用不需要 nginx；公网部署仍建议用 nginx 终止 TLS 并代理 `/api/` 与 `/family/`。

## 常驻守护模式（让家人领取页真正可用）

本机/便携包适合整理、体检、演练和导出离线交接包；**电脑关机、休眠或断网时，家人领取页打不开，签到过期也不会被评估**。要让“自动触发 + 家人领取”成立，必须把同一个 `digilegacy-server` 常驻在一直开机的设备或云服务器上：

1. **常驻运行**：用 systemd / 进程守护启动 `digilegacy-server`，数据目录挂持久盘并定期做检查点备份；不要只在本机双击运行。
2. **HTTPS 与外网入口**：服务只监听 `127.0.0.1:8787`，由 nginx/Caddy 终止 TLS，反代 `/api/`、`/family/` 与静态 Web；在反向代理层加请求限速与访问日志。把 `DIGILEGACY_PUBLIC_URL=https://your-domain` 设成外部可访问地址（不带末尾斜杠），其主机会自动放行，也可用 `DIGILEGACY_ALLOWED_HOSTS` 列出域名。
3. **首次设置保险库**：通过带 `#token=…` 的管理入口打开控制台，在“首次设置保险库”里设主密码并离线保存恢复码；或继续用 `digilegacy security init`。
4. **通知渠道**：在“设置 → 连接”配置 SMTP 或飞书/企业微信/Webhook，点测试；再在规划页发一条测试通知，确认家人邮箱真的收得到。最终通知正文里有家人领取链接，链接明文只发一次，控制台不再显示。
5. **触发链与签到**：启用 DMS，设置签到间隔和阶段等待；每次签到会撤销旧领取链接并重新布防。持有人长期不签到后，后台线程按阶段推进到最终交付并发通知。
6. **外网实测**：用手机蜂窝网络（不要连家里 Wi‑Fi）打开一次测试领取链接，确认能打开、显示正确、页面只读；测完手动撤销或签到撤销。正式使用前不要拿真实密码做测试。
7. **兜底**：仍在“交付 → 家人领取页”下载离线交接包，打印或存加密 U 盘交给信任的家人。服务故障、欠费或域名过期时，这份离线包是唯一不依赖平台的退路。

领取链接有效期：首次签发 90 天内有效；首次打开后 30 天内无访问自动失效，每次访问顺延；签到或手动撤销立即失效。

## 日常检查

```bash
# 进程与 API
curl -fsS http://127.0.0.1:8787/api/v1/health

# 备份新鲜度与恢复状态
digilegacy-cli security status --json

# schema、完整性与审计链
digilegacy-cli invoke diagnostics.export --json
```

通过条件：

- 健康检查成功
- `audit.valid` 为 `true`
- `lastBackupAt` 不超过 24 小时
- 代理日志无异常 5xx 峰值

## 检查点与备份

检查点是数据库的认证副本加清单。清单保存 SHA-256；数据库密钥可用时再加 HMAC。检查点放在数据库旁的 `checkpoints/`，最多保留 12 个。

```bash
# 升级、迁移或高风险修复前创建
digilegacy-cli security checkpoint --label before-upgrade --json

# 列出检查点及绝对路径
digilegacy-cli security checkpoints --json

# 只读校验大小、哈希与 HMAC
digilegacy-cli security verify <checkpoint-id> --json
```

命令会先做 WAL checkpoint 再复制，因此 API 运行中也可执行。它会写入 `backup.create` 审计，并更新 `security status` 的 `lastBackupAt`。

检查点也可在 Web 控制台（设置 → 安全与数据）或 HTTP 命令 `security.checkpoint.{list,create,verify,export,restore}` 中管理（CLI 可用 `invoke security.checkpoint.list`）。响应不会暴露服务器路径；写命令需要 Bearer 令牌。`export` 返回 JSON 包（`fileName`、`manifest`、`databaseBase64`、`size`、`sha256`）用于异地归档。`restore` 只**安排恢复**：它在数据库旁写 `.restore-pending.json`，下次服务启动时再次校验检查点、删除 `-wal`/`-shm`、覆盖数据库并记录 `backup.restore`。**本地 CLI 命令**（`security checkpoint`、`security checkpoints`、`security verify`）仍直接操作存储，供 cron 与离线恢复使用；检查点命令不作为 MCP 工具暴露。

每日调度示例（按实际路径与用户调整）：

```cron
0 3 * * * cd /opt/digilegacy && set -a && . /etc/digilegacy.env && set +a && /opt/digilegacy/bin/digilegacy-cli security checkpoint --label scheduled >> /var/log/digilegacy/checkpoint.log 2>&1
```

密钥文件必须单独备份。没有匹配密钥的检查点在密码学上不可用。

## 演示模式与交接体检

`handoff.checkup`（`GET /api/v1/checkup`）读取持有人档案、在用资产与平台、继承人和演练记录，按确定性规则给交接健康分：100 分起，高风险每项 -25、建议完善 -8、提示 -3；返回每条发现的严重度、是否可由 Agent 修复，以及最多 5 条修复步骤。Agent 只会提交字段级 `assets.update`（资产的受益人与联系方式）；在审批决定之前不会写入任何数据。

`deliver.export` 还接受 `kind: "handoff"`，生成单文件自包含的离线家庭交接包（`digilegacy-handoff-<时间戳>.html`）：与家人领取页相同的零脚本 HTML，包含持有人、资产构成、联系人、四份交付物与打印样式，但明确标注为离线副本——不会过期也不会自动更新。它按当前记录生成，不要求触发链接已释放；请像对待交接包原件一样妥善保管，只交给信任的家人。

样例家庭演示只用于隔离实例，不是生产导入。`demo.status`（`GET /api/v1/demo`）返回演示状态；`demo.load` 仅在空库或已是演示模式时写入林建国、两位继承人和 6 项资产（已有真实数据返回 `INVALID_ARGS`）；`demo.reset` 只清理演示记录并重新播种；`demo.trigger` 在一个事务里写入 4 条触发事件和带真实 `/family/<token>` 链接的通知草稿，并标记 `demo.triggered`，不真实外发邮件。`demo.load` 会清空 21 张业务表（保留审计日志），因此只能在全新库或演示库上使用，禁止在生产库开启演示模式。

## 恢复

恢复刻意保持谨慎并先校验：覆盖在线数据库是最高风险操作。在 Web 控制台或 `security.checkpoint.restore` 中提交的恢复只会排队，等服务重启后才应用（`.restore-pending.json`）；重启前请停止写入，重启后确认审计出现 `backup.restore`，再检查健康与核心记录。需要完全离线恢复或服务无法启动时，按下面的人工步骤处理。

1. 宣布维护窗口，停止 API，确认端口已关闭。
2. 数据库仍可读时，先创建最后一个检查点。
3. 加载服务使用的同一环境文件。
4. 列出并校验选中的检查点：
   ```bash
   digilegacy-cli security checkpoints --json
   digilegacy-cli security verify <checkpoint-id> --json
   ```
5. 把校验过的 `.db` 复制到新目标，例如 `/var/lib/digilegacy/restore/digilegacy.db`；此时不要覆盖在线文件。
6. 用备用端口启动临时 API，`DIGILEGACY_DB` 指向恢复副本，密钥文件保持一致：
   ```bash
   DIGILEGACY_BIND=127.0.0.1:8788 DIGILEGACY_DB=/var/lib/digilegacy/restore/digilegacy.db \
     /opt/digilegacy/bin/digilegacy-server
   curl -fsS http://127.0.0.1:8788/api/v1/health
   ```
7. 做读 smoke：打开概览、读取一个资产、核对审计数量。
8. 停止临时 API。把旧库及 `-wal`、`-shm` 移到事故目录，再把恢复库移到在线路径。
9. 启动正式服务，再跑健康与读 smoke。
10. 创建 `after-restore` 检查点，记录事故编号、恢复耗时与所用检查点。

第 6 或第 9 步失败时立即停止并放回旧库。不要让两个进程同时操作同一个数据库文件。

## 常见故障

| 现象 | 检查 | 处理 |
|---|---|---|
| 写操作 `401` / `403` | `DIGILEGACY_API_TOKEN` 与 Web 写令牌 | 服务端与设置页使用同一 token；不要关闭门禁。 |
| `unable to open database file` | 路径、属主、磁盘空间、密钥文件 | 修权限或从已校验检查点恢复；不要为了“能打开”删除密钥。 |
| `file is not a database` | 密钥不匹配或副本损坏 | 用匹配密钥；恢复前先 `security verify`。 |
| 政策同步失败 | URL allowlist、HMAC 密钥、`If-None-Match`、远端状态 | 用 `curl` 检查 feed；候选批准前不要改政策库。 |
| SMTP 或 Webhook 测试失败 | DNS、TLS、token、服务商状态 | 用连接测试行；不要绕过证书校验。 |
| 审批队列增长 | worker、`jobs.get`、`approvals.list` | 检查点后重启服务；不要批量批准来清队列。 |
| 审计链无效 | `diagnostics.export` → `audit.valid=false` | 停止写入、保留数据库、开事故、恢复最后验证过的检查点。 |
| 健康正常但读失败 | 密钥/配置不匹配、存储锁 | 查日志与诊断包；健康不等于可读。 |

## 演练

以下演练只在临时库执行，禁止对线上库操作：

- **容量**：用 `cargo run -q -p digilegacy-server --example seed_reference`
  灌入 1,000 资产、250 继承人、10,000 条审计，再以 `--strict` 跑
  `tools/bench/capacity.py`。最新结果在 `docs/operations/measurements/`。
- **恢复**：创建检查点、复制 `.db`、启动临时实例、探测 health 与行数、校验
  审计链。2026-11-20 演练达到健康耗时 158 ms，校验 10,120 条审计。
- **通知**：使用真实 SMTP 或 Webhook 账号，分别记录“已接受”与“最终送达”。
  本地 TLS 测试只能证明握手。

记录数据规模、构建版本、主机、结果文件与耗时。缺这些字段就不算证据。

## 升级与回滚

1. 创建并校验 `before-upgrade` 检查点。
2. 对新构建运行 `./tools/verify.sh`。
3. 停止 API。
4. 保留旧二进制与数据库，直到新实例通过健康与读 smoke。
5. 只有检查点校验通过后，才允许对在线副本跑迁移。
6. schema 或读 smoke 失败时，停止、恢复升级前检查点、启动旧二进制；记录失败版本与 schema。

没有已验证检查点时，禁止跑迁移。

## 事故交接

记录：

- 开始时间、发现来源、受影响入口
- 最后一次成功健康检查
- 所用检查点 ID 与 `security verify` 结果
- 恢复开始/结束时间与 RTO
- 数据丢失窗口（最后检查点到事故之间）
- 后续动作与负责人

不要把 token、密钥字节、个人资产值或连接密码写进事故工单。
