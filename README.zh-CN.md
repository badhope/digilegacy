<p align="center">
  <img src="docs/assets/brand/readme-banner-zh.png" alt="DigiLegacy — 把数字生活，交到家人手里。" width="100%">
</p>

<p align="center">
  <a href="https://github.com/badhope/digilegacy/releases/tag/v0.0.63"><img src="https://img.shields.io/badge/version-v0.0.63-24415F?style=flat-square" alt="version"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2F6F57?style=flat-square" alt="license"></a>
  <img src="https://img.shields.io/badge/Rust%20%2B%20Vue%203-24415F?style=flat-square" alt="Rust + Vue 3">
  <img src="https://img.shields.io/badge/local--first-SQLCipher-2F6F57?style=flat-square" alt="local-first">
</p>

<p align="center"><a href="README.md">English</a> | <strong>简体中文</strong></p>

**DigiLegacy 是一个本地优先、可自行托管的数字遗产规划工具。** 它把账号、订阅、设备、文件与财产记在一处，指定继承人和执行人，设定可信释放门槛；真到需要时，家人拿到的不是一份“密码清单”，而是一条零脚本领取链接、逐项认领包和一份能直接打印的离线交接包。

> DigiLegacy 不接管平台账号，不保存平台密码、验证码或 Cookie，也不代登录或抓取数据；它只记录资产在哪、交给谁、怎么找。

## 界面预览

| 总览：交接健康分与四步路径 | 手机总览 |
| :---: | :---: |
| <img src="docs/assets/screenshots/0.0.63/desktop-overview.png" alt="DigiLegacy 桌面总览：交接健康分、3D 交接箱与交接四步" width="100%"> | <img src="docs/assets/screenshots/0.0.63/mobile-overview.png" alt="DigiLegacy 手机总览" width="100%"> |
| 真实 WebGL2 3D 交接箱、健康分、四步状态与下一步行动 | 手机端重排：先看健康分与行动，再展开步骤 |

| 交付：四步工作台 | 手机交付 |
| :---: | :---: |
| <img src="docs/assets/screenshots/0.0.63/desktop-deliverables.png" alt="交付页：交付包、可信释放、认领案件、家人领取四步页签" width="100%"> | <img src="docs/assets/screenshots/0.0.63/mobile-deliverables.png" alt="手机交付页四步入口" width="100%"> |
| 交付包 / 可信释放 / 认领案件 / 家人领取，各自显示实时状态 | 每个页签都能直达，手机不再是一条超长页 |

| 第一天行动路径 | 手机批量添加资产 |
| :---: | :---: |
| <img src="docs/assets/screenshots/0.0.63/desktop-first-day.png" alt="第一天行动路径：按应急场景排列先做什么、先找谁" width="100%"> | <img src="docs/assets/screenshots/0.0.63/mobile-discover.png" alt="手机批量添加资产：分页与常见资产建议" width="100%"> |
| 生前应急与身后继承分开，按场景给出可联系人与官方路径 | 常见资产建议分页展示，勾选后顶部直接出现导入栏 |

更多实拍在 [docs/assets/screenshots/0.0.63/](docs/assets/screenshots/0.0.63/)。

## 核心能力

- **资产台账**：记录账号、订阅、设备、域名、账户余额、房产车辆、证件文件等常见数字与实体资产；内置 36 项批量添加建议，并为微信、支付宝、中国银行、iCloud、阿里云、国家社会保险公共服务平台、腾讯 QQ 邮箱提供官方入口——登录、导出都由你本人在官方渠道完成。
- **交接规划**：指定持有人、继承人与执行人，配置 DMS 签到与等待天数；首页用 2 分钟体检给出交接健康分、风险缺口与今天能做的事，还可用样例家庭或场景化演练走完整个流程。
- **可信释放**：等待期结束后不会直接放出家人链接。先由 1–2 位见证人确认（最多登记 3 位，各有独立能力链接），再经过 0/24/48/72/168 小时冷却期，才进入家人领取；见证人拒绝会暂停本轮，持有人签到或重配触发会重置。
- **家庭认领**：每项资产对应一条认领任务（待准备 / 材料准备中 / 办理中 / 已办结 / 受阻），带负责人、备注与动态；一资产一份认领包，列清所需材料、办理步骤、官方入口、风险提示与政策核实状态。家人通过口令门后，在零脚本领取页直接更新进度；还可导出单文件离线交接包，不依赖服务器即可打印。
- **应急与参考**：`/quick-check` 做 2 分钟家庭数字交接体检；`/first-day` 把“联系不上爸妈 / 爸爸住院急用钱 / 家人离世第一天”拆成当天能照着做的步骤；`/procedures` 收录 14 条官方办理路径（6 条生前应急 + 8 条身后继承），附办理顺序、可能材料、官方电话、官方来源与下次复核日期；`/policies` 是平台继承与办理政策库。
- **本地优先与自动化**：SQLCipher 数据库加密 + 敏感字段级加密；自动发现本机 Ollama / LM Studio / llama.cpp / vLLM 等 OpenAI 兼容服务，一键设为 Agent 规划模型，也支持填写你自己的云端 API Key；Agent 只读取、规划、起草，任何改动数据的动作都需要人工批准；审计日志带哈希链，支持检查点与 JSON 备份导入。

## 产品结构

```text
Web 控制台        CLI        MCP        HTTP 客户端
      \             |          |            /
       \            |          |           /
        └────── Platform API / CommandBus ──────┘
                           |
                 domains and application
                           |
              store · security · integrations
                           |
                 audit · jobs · approvals
```

- **后端**：Rust 模块化单体，所有入口共用同一命令层；命令、工具、错误码与 schema 只在 `contracts/` 定义一次，再生成到 Rust、TypeScript、OpenAPI 与 MCP 清单（当前 79 命令 / 23 工具 / 102 schema / 21 错误码）。
- **控制台**：Vue 3 + Vite，亮/暗双主题，响应式适配 320–1440px；总览首屏是真实 WebGL2 PBR 3D 交接箱，WebGL 不可用或减少动效时自动回退到静帧。
- **存储**：SQLCipher（schema v22，34 张表），密钥文件权限 0600；导出时若保险库锁定会被阻止。

## 下载与运行

最新版本：[**v0.0.63**](https://github.com/badhope/digilegacy/releases/tag/v0.0.63)（Linux / Windows / Android 安装包与 demo 站均在 Release 附件中）

| 平台 | 怎么用 |
| --- | --- |
| **Linux x86_64** | 解压 `digilegacy-0.0.63-linux-x86_64.tar.gz`，执行 `./install.sh --prefix "$HOME/digilegacy" --data-dir "$HOME/digilegacy-data"`，再运行 `"$HOME/digilegacy/bin/digilegacy-start"`。默认只监听 `127.0.0.1:8787`，启动脚本会打印本机登录链接。 |
| **Windows x86_64** | 解压 `digilegacy-0.0.63-windows-x86_64.zip`，双击 `Start-DigiLegacy.cmd`。便携包包含服务端、CLI、MCP、完整 Web 控制台与启停脚本，数据在 `%LOCALAPPDATA%\DigiLegacy`。 |
| **Android arm64** | 安装 `digilegacy-0.0.63-android-arm64.apk`（versionCode 63，v2/v3 签名）。内嵌 arm64 服务端与 WebView，可本机离线使用，也可连接电脑/服务器或打开家人领取链接。仅申请 `INTERNET` 权限。 |
| **静态演示站** | Release 里的 `digilegacy-demo-site.zip` 是 mock 演示站，只用于看界面，不是真实后端。 |

从源码运行需要 Rust、Node.js 和 SQLCipher 所需的 C 工具链：

```bash
node tools/generate.mjs

DIGILEGACY_BIND=127.0.0.1:8787 \
DIGILEGACY_API_TOKEN=change-me \
cargo run -p digilegacy-server
```

另开终端运行前端开发服务器：`cd web && npm install && npm run dev`，打开 `http://127.0.0.1:5173`。写操作令牌在「设置 → 安全与数据」填写；需要把家人领取链接发到公网时，设置 `DIGILEGACY_PUBLIC_URL`。

## 安全与边界

- 保险库数据以 SQLCipher 加密，密钥留在本机；写操作令牌只保存在当前浏览器会话，不写入本地存储。
- 家人领取页是零脚本服务端页面，严格执行 CSP；可选 6–12 位数字口令只保存加盐摘要，15 分钟内输错 5 次会锁定 15 分钟；领取链接 90 天内有效，首次打开后 30 天无访问自动失效。
- 平台登录、导出与办理均由用户本人在官方 App/官网完成；DigiLegacy 不接收平台密码、验证码或 Cookie。
- 政策与办理路径只作参考：页面标注“已核对 / 来源待核实”和下次复核日期，不构成法律意见；真正办理前请以当地官方机构最新口径为准。
- 本机模式下电脑关机后家人链接无法打开，请同时导出离线交接包；Windows 包已通过 Wine 12 冒烟与静态检查，Android APK 已签名但尚未在真机安装；真实家庭试点与公网演示部署尚未进行。

## 验证

当前 0.0.63 的发布证据见 [release-0.0.63-2026-12-28.json](docs/operations/measurements/release-0.0.63-2026-12-28.json)，验证入口见 [docs/VERIFICATION.md](docs/VERIFICATION.md)。R1–R7 对标批次之后的最新全量门禁记录见 [R7-regression-closure.md](docs/benchmark/R7-regression-closure.md)。

- `./tools/verify.sh` 通过：**300 Rust + 172 Web 测试（33 文件）**、严格 `fmt` / `clippy`、契约检查（**79 命令 / 23 工具 / 102 schema / 21 错误码**，mock 样例 56/79 覆盖且 56/56 符合，Cargo/web 版本锁 0.0.63）、Web 预算通过（入口 186.04/188 KB，JS gzip 257.44/260 KB，CSS gzip 52.01/53 KB，总 gzip 309.46/312 KB）、浏览器门禁 15 条路由 PASS（WebGL 与回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口）。
- 0.0.63 发布审计：响应式 **121/121 PASS**——16 条路由 × 320/360/414/768/1024/1440 亮色 + 暗色抽查。
- Windows 0.0.63 exe 在 Wine 12：24/24 路由 smoke PASS，axe 0 违规；Linux 干净机安装演练 14/14 PASS。

## 仓库结构

```text
core/         领域逻辑、契约、存储、安全与集成
apps/         HTTP 服务端、CLI、MCP 入口
web/          Vue 3 控制台
contracts/    命令、工具、错误码、schema 与生成的 OpenAPI
content/      政策数据与中英文翻译
docs/         产品、架构、运维、截图与发布证据
tools/        生成器、架构检查、浏览器门禁与打包脚本
```

## 文档与许可

- [文档索引](docs/zh-CN/README.md) · [架构](docs/zh-CN/ARCHITECTURE.md) · [验证与门禁](docs/zh-CN/VERIFICATION.md) · [运维](docs/zh-CN/operations/README.md)
- [完整更新日志](docs/zh-CN/CHANGELOG.md) · [安全策略](SECURITY.md) · [参与贡献](docs/zh-CN/CONTRIBUTING.md)
- 品牌资产：[docs/assets/brand/](docs/assets/brand/)（logo 与中英文 README 横幅）

MIT License © 2026 DigiLegacy Team，详见 [LICENSE](LICENSE)。