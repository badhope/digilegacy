# DigiLegacy

[English](README.md) | 简体中文

自托管的数字遗产规划工具：整理你留下的账号、文件与财产，指定交给谁、何时释放，并生成家人真正能用的说明和材料。

[文档](docs/zh-CN/README.md) · [架构](docs/zh-CN/ARCHITECTURE.md) · [参与贡献](docs/zh-CN/CONTRIBUTING.md) · [安全](docs/zh-CN/SECURITY.md)

## 主要能力

- **收尾与可见性（0.0.58）。** 命令面板新增「打开 Agent 助手」快速动作，手机端（≤560px 顶栏隐藏 Agent 按钮）可通过搜索按钮唤起 Agent 抽屉；有单元测试与 390px 浏览器门禁校验。`tools/package/build_android.sh --build` 现在一条命令完成 Web 构建、arm64 服务端交叉编译（自动生成持久化的 NDK `ranlib`/`ar` 包装）、签名 APK 打包。新增 `tools/visual/ollama_smoke.py` 供真实小电脑上的 Ollama 验收（发现 → 无 Key 连接 → 连接测试 → Harness 校验 → 真实 `/api/v1/agent/plan` 与耗时）。重建 0.0.58 静态演示站；比赛材料新增一页纸 PDF、路演 PPT 骨架、录屏逐镜脚本与带字幕实拍演示视频。255 Rust + 160 Web 测试通过，浏览器门禁含手机 Agent 入口 PASS，多宽度 121/121。

- **本地模型 / API 兼容与移动端布局修复（0.0.57）。** 设置 → 连接会自动发现本机 Ollama / LM Studio / llama.cpp / vLLM 等 OpenAI 兼容服务并列出真实模型，一键「设为规划模型」即可保存并测试连接；本地 LLM 连接无需 API Key，请求不带 `Authorization`，本机/局域网端点获得 180 秒超时，多个已保存配置时最近更新的生效；云端 OpenAI 兼容 API 用同一表单填写用户自己的 Key；内置 GGUF 目录保留为可选（需要 Python + llama-cpp-python）。新一轮 320–390px 实拍巡检修复了第一天路径统计卡、资产详情长邮箱断行、审计表格截断、批量发现页过长（改为双列紧凑卡）、Harness 指标卡与操作按钮、总览重复评级文字、320px 顶栏贴碰等布局问题。255 Rust + 159 Web 测试通过；浏览器门禁新增无 Key 本地模型端到端；121/121 多宽度检查通过；JS gzip 224.26/226 KB、CSS 46.60/47 KB。Linux、Windows、Android 0.0.57 三端包已重建；Windows exe 在 Wine 12 通过本地模型 E2E；干净机安装演练 14/14。

- **口令防暴力尝试、JSON 备份一键导回与浏览器自动门禁（0.0.56）。** 家人领取链接 15 分钟内输错 5 次锁定 15 分钟，期间返回 HTTP 429（`Retry-After`）与零脚本页面且不泄露内容；持有人在控制台更新口令会重置限速。设置 → 安全与数据可导入导出的 JSON 备份（`security.checkpoint.import`，校验 Base64/大小/SHA-256/HMAC/schema，保存为检查点并安排重启后恢复）。新增接入 `tools/verify.sh` 的 `tools/visual/gate.py`（15 路由、WebGL/回退、备份导入与口令限流），105 项 320–1440 多宽度审计（`responsive_056.py`）与本地 SMTP 真实发信/签到 E2E（`smtp_trigger.py`）。250 Rust + 159 Web 测试通过，浏览器门禁 PASS，多宽度 105/105，契约 70 命令 / 23 工具 / 93 schema / 21 错误码。

- **真实 WebGL2 PBR 3D 交接箱、全站动态晨雾背景与快捷功能（0.0.55）。** 总览首屏改为真实 WebGL2 Cook-Torrance PBR 3D 交接箱：奶油陶瓷箱体、暖铜绑带与锁扣、石板蓝提手/徽章/锁孔、悬挂纸签、铜钥匙与 5 张环绕文档卡，配合 5 套生成式 PBR 贴图（albedo/normal/roughness）、等距柱状清晨山峦环境反射、阴影、尘埃粒子与脉冲环。拖拽惯性、指针视差、点击/空格脉冲与方向键由确定性弹簧物理驱动；渲染器独立懒加载 chunk，离屏或隐藏时暂停，WebGL2 不可用或用户要求减少动效时回退到真实渲染静帧。全站新增晨雾全景环境背景：呼吸光斑、随视口缩放的尘埃连线、指针斥力与三条流动交接弧；5 张 3D 插画接入弹簧透视倾斜指令 `v-art-tilt`。命令面板新增「应急与查询」分组（`/quick-check`、`/first-day`、`/procedures`、`/policies`）；办理路径新增「复制材料清单」，第一天路径新增「复制联系方式」，均带剪贴板回退与“已复制”反馈。245 Rust + 159 Web 测试通过，24/24 路由 axe 0，亮/暗桌面与 390px 手机 48/48 路由检查零溢出零错误；WebGL 拖拽/脉冲/键盘、背景视差、复制、命令面板、减少动效与无 WebGL 回退均有真实浏览器证据。

- **图文并茂与 3D 视觉层、可勾选清单（0.0.54）。** 新增 26 个共享线性图标与 5 张 3D 风格 WebP 场景插画，接入总览、官方办理路径、第一天路径、政策库与交付页。办理路径展开后支持逐步勾选、本机保存进度与清空；第一天五步今日清单按场景可勾选，联系人支持 `tel:` 直接拨打；政策库增加平台色块、信息砖与难度条、编号流程；交付页增加分色图标、一键生成全部与领取三段链路。245 Rust + 152 Web 测试通过，24/24 路由 axe 0，桌面与 390px 五页面 0 溢出，9/9 视觉基线通过（最大 0.002%）。

- **资产。** 统一登记账号、订阅、设备和其他数字财产，并关联各平台的继承规则；凭据附件加密存放在保险库数据库内（单文件 2 MB，每个资产最多 20 份）。
- **规划。** 继承人、执行人和释放链；释放前会记录签到，也可以暂停。
- **交付。** 用同一份记录生成报告、执行清单、法律文本模板和给家人的工具包，还可一键导出单文件**离线家庭交接包**——不依赖服务器，双击打开、打印都能用。
- **领取。** 触发链走到最终交付时，随最终通知发出只读领取链接，家人不用账号就能看到资产清单、办理步骤与交付物；持有人签到或手动撤销即失效。
- **交接体检与演示模式（0.0.40）。** 首页根据真实记录给交接健康分（100 分起，高风险 -25、建议完善 -8、提示 -3），用严重度条形图和发现列表说清缺口；Agent 只提交字段级修复建议，用户批准后才执行。一键载入样例家庭，3 分钟走完「体检 → 审批修复 → 模拟触发 → 零账号家人领取页」，可随时重置。
- **自动化。** Agent 可以读取、规划和起草；任何改动数据的动作都要等人批准。
- **运行。** 加密连接、通知渠道、后台任务，以及可校验的审计哈希链；检查点可在控制台或 HTTP API 创建、校验、下载并安排恢复。
- **本机即开即用（0.0.42）。** API 从同源直接托管 Web 控制台，`digilegacy-start` 打印带本机写令牌的入口链接（`#token=…`，只在当前浏览器会话生效、读取后立即从地址栏移除），有桌面环境时自动打开浏览器；本机使用不再需要 nginx，忘记连接令牌时首页会给出人话提示。
- **2 分钟家庭数字交接体检（0.0.43）。** `/quick-check` 用 8 个中国家庭问题（手机号/微信/支付宝、存单社保、相册、凭证位置、第一联系人、演练等）确定性给出 100 分体检、3 个最危险缺口与 3 件今天能做的事；不登录也能在浏览器本地生成单文件「2 分钟体检应急行动卡」（简版），空库可一键保存到交接计划并导出完整离线家庭交接包。
- **资产平台官方入口与响应式修复（0.0.49）。** 资产卡片、详情、编辑器和批量添加目录为 7 个高频平台（微信、支付宝、中国银行、iCloud、阿里云、国家社会保险公共服务平台、腾讯QQ邮箱）增加官方入口：点开由你本人在官方 App/官网登录或导出，DigiLegacy 不接收平台密码、验证码或 Cookie，也不代登录或抓取数据；面板说明为什么微信/支付宝 OAuth 只返回身份、银行/社保没有个人资产 API。全站再修一轮 320–1440px 响应式：顶栏窄屏标题裁切、流程须知换行、运行创建/详情、设置 tabs、资产下拉菜单/超长名称、自动化工具目录、安全页时间戳等；112 路由 + 234 交互 + 40 补充 + 12 超长内容审计零溢出。
- **「清楚的交接」现代克制版界面（0.0.51）。** 去掉旧纸档案感，也去掉被否决的花哨方案：雾白画布 `#F2F4F1`、纸白卡片、唯一主色深石板蓝 `#24415F`、低饱和鼠尾草/赭石/锈红状态色、无衬线字重层级与 1px 细线，亮/暗双主题均达 WCAG AA。导航改为 70px 顶栏（总览 / 资产 / 交接 / 交付 / 设置）+ 手机抽屉与底部 4 项导航；总览围绕交接健康分、四步路径、接下来行动、交接包、离线兜底与 AI 体检审批重做；资产页变成清晰六列表格（登记总额、受益人完整度、凭证位置、未指定行浅赭高亮，手机自动堆叠卡片）；服务端渲染的家人领取页同步换色且保持零脚本。不改契约、schema 或 API；真实服务端 Chromium 验收覆盖 44 项响应式组合 0 溢出、81→89 审批、24/24 路由 live smoke 与 axe 0 违规。
- **家人领取口令：给链接加一道二次确认（0.0.52）。** 交付页可为家人领取链接设置 6–12 位数字口令（可随时更新或关闭）；开启后直接打开链接只会看到零脚本口令页，不返回任何资产或继承人信息，输入正确口令才渲染领取页。口令只保存加盐摘要，不写明文、不写日志；新增 `deliver.handoff.passcode` 写命令（69 命令 / 23 工具 / 91 schema / 21 错误码，schema v22 / 34 表不变），领取页 CSP 收紧为 `form-action 'self'`。实测桌面与 390px 手机 0 溢出、口令页 0 个 `<script>`、错误口令拒绝、正确口令放行、关闭后恢复链接直达。
- **首次设置不靠命令行、领取链接有期限、本机兜底可见（0.0.50）。** Windows/Android/Web 首次打开控制台直接设主密码并一次性显示恢复码（`security.init` 写令牌鉴权，可跳过，稍后在“设置 → 安全与数据”补设）；家人领取链接首次签发 90 天内有效，首次打开后 30 天无访问自动失效、每次访问顺延，签到/撤销立即关闭；交付页在本机模式明确提示“电脑关机家人打不开”，并提供一键下载离线交接包；新增 manifest 与主屏幕图标，可在 iOS Safari 与 Android 浏览器“添加到主屏幕”。
- **真的能用在自己电脑和手机上（0.0.48）。** 提供真实 Windows 便携包（交叉编译的 `digilegacy-server.exe` / `digilegacy-cli.exe` / `digilegacy-mcp.exe` + 完整 Web 控制台 + 一键启动脚本，数据存 `%LOCALAPPDATA%\DigiLegacy`，默认只监听 `127.0.0.1:8787`）和真实 Android APK（内嵌 arm64 服务端与 WebView，本机离线一键启动，也可连电脑/服务器或打开家人领取链接；只申请 `INTERNET` 权限，下载文件进 `下载/DigiLegacy/`）。Windows 版在 Wine 8 中用真实 exe + Chromium 跑通 24/24 冒烟和体检写库流程；Android APK 完成构建、签名与静态校验，尚未在真机/模拟器安装，边界写在 `docs/operations/DESKTOP-ANDROID.md`。
- **生前应急 / 身后继承分开（0.0.47）。** `/first-day` 的「联系不上爸妈」「爸爸住院急用钱」只显示生前能办的 6 条官方路径与 3 条当日路径（银行取款/存单、医保结算与亲情账户、公积金大病提取；手机挂失保号、微信/支付宝账号安全、银行卡挂失），资产卡不再挂身故继承政策，行动单也写明“当前是生前应急场景，不要走继承或销户流程”；只有「家人离世第一天」才显示死亡证明、继承公证、已故存款提取等 8 条身后路径。`/procedures` 扩到 **14 条**（6 生前应急 + 8 身后继承）、**18 个官方来源链接**、6 张已核对 + 8 张已标注来源待逐项核实，并新增「下次复核 2027-03-26」；官方链接巡检脚本 `tools/procedures/link_check.py` 与证据 JSON 已入库。侧边栏收成「家庭交接 / 应急工具 / 高级（运维）」；三份导出物统一命名：**2 分钟体检应急行动卡**（简版看风险）、**第一天行动单**（当天照着走）、**离线家庭交接包**（长期保存）。政策库页面新增“多数未逐条核实，请先看官方路径”的边界提示；家人领取页、写令牌与备份面板补充安全与恢复边界说明。
- **官方办理路径库（0.0.46）。** `/procedures` 收录 8 条高频官方路径：死亡证明与户籍注销、民政/殡仪馆官方入口、社保医保养老金、住房公积金、银行存款与存单、手机号与运营商、微信零钱与支付宝余额、继承公证与法律咨询；每条都有办理顺序、可能材料、去哪办、官方电话、官方来源、核实状态、核对日期与地区提示。支持按类别筛选和打印。`/first-day` 会按事故场景突出前 3 条，并把匹配的官方路径一并写入下载的行动单。殡葬卡只列民政部门与殡仪馆官方渠道：不卖商业“一条龙”、不收转介费。
- **第一天行动路径（0.0.45）。** `/first-day` 读取真实资产、继承人与政策库，按「联系不上爸妈 / 爸爸住院急用钱 / 家人离世第一天」重排当天第一步：先打给谁、优先处理哪 5 项资产、哪项缺凭证位置、每项匹配到的平台路径（可能需要材料、办理线索、官方来源与核实状态）；没有匹配条目的平台直接说明，不借用别的平台材料。可一键下载零脚本、可打印的「第一天行动单」。
- **场景化家人事故演练（0.0.44）。** 家人演练不再只是六道是非题：先选一个最像自家的突发场景——联系不上爸妈、爸爸住院急用钱、家人离世第一天，或常规演练——每个场景给出三项限时演练任务，再回答同样的六项独立走通检查；场景随结果保存，历史记录与卡点对比能看出这次练的是哪种事故。旧演练记录无需迁移数据库，自动读回为「常规演练」。

敏感字段在写入数据库前加密；保险库锁定时，导出文件不会被下载。

## 界面预览

**本地模型兼容与移动端修整（0.0.57）**

| 本机 Ollama 自动发现并设为规划模型 | LLM 表单：本机预设与可选 Key | 390px 总览 |
| :---: | :---: | :---: |
| ![手机端发现本机 Ollama 并一键设为规划模型](docs/assets/screenshots/0.0.57/01-local-model-mobile-390.png) | ![含 Ollama、LM Studio、llama.cpp、vLLM 预设的 LLM 表单](docs/assets/screenshots/0.0.57/02-llm-form-mobile-390.png) | ![390px 手机端紧凑总览首屏](docs/assets/screenshots/0.0.57/03-overview-mobile-390.png) |
| 扫描本机回环端口，无 Key 保存并测试通过 | 本机模型 Key 可留空，云端 API 同一表单 | 首屏不再被底栏截断统计行 |
| **双列批量发现** | **堆叠式审计记录** | **Harness 规划器来源** |
| ![手机端双列紧凑资产发现卡片](docs/assets/screenshots/0.0.57/05-discover-mobile-390.png) | ![完整显示事件名与时间戳的移动端审计列表](docs/assets/screenshots/0.0.57/07-audit-mobile-390.png) | ![Harness 总览显示已保存本机模型与 180 秒超时](docs/assets/screenshots/0.0.57/08-harness-mobile-390.png) |
| 390px 页面高度从 5240 降到 2876px | 不再把事件名截成半截 | 无 Key 本地连接显示已保存 · 127.0.0.1 · 180s |

**生前应急 / 身后继承分开（0.0.47）**

| 住院场景：不生搬继承材料 | 官方路径库 14 条（6 生前 + 8 身后） | 390px 手机 |
| :---: | :---: | :---: |
| ![医院场景生还路径提示与三项生前官方路径](docs/assets/screenshots/0.0.47/01-hospital-alive-path.png) | ![带生前应急/身后继承标记的官方路径卡](docs/assets/screenshots/0.0.47/02-procedures-lifecycle.png) | ![390px 手机上的第一天行动路径](docs/assets/screenshots/0.0.47/03-first-day-mobile.png) |
| 医院场景只展示生前能办的路径，不出现死亡证明/继承公证 | 每张卡标明生前应急或身后继承、核实状态与下次复核 | 单列大字，无横向溢出 |

**官方办理路径库（0.0.46）**

| 8 条有来源的官方路径 | 殡葬官方入口（不推荐商业一条龙） | 390px 手机 |
| :---: | :---: | :---: |
| ![带步骤、官方电话与官方来源的路径卡](docs/assets/screenshots/0.0.46/01-procedures-desktop.png) | ![筛选后的殡葬官方入口卡：潮州市殡仪馆电话与官方来源](docs/assets/screenshots/0.0.46/02-procedures-funeral.png) | ![390px 手机上的官方路径卡](docs/assets/screenshots/0.0.46/03-procedures-mobile.png) |
| 8 张卡、14 条官方来源链接、核实状态与核对日期 | 只列民政与殡仪馆官方渠道 | 单列大字，无横向溢出 |

**第一天行动路径（0.0.45）**

| 事故场景与家庭摘要 | 资产排序与平台路径 | 390px 手机 |
| :---: | :---: | :---: |
| ![三种事故场景与样例家庭摘要](docs/assets/screenshots/0.0.45/01-scenario-summary.png) | ![医院场景下的资产排序与中国银行政策来源](docs/assets/screenshots/0.0.45/02-priority-assets.png) | ![390px 手机上的第一天行动路径](docs/assets/screenshots/0.0.45/03-first-day-mobile.png) |
| 切换事故场景，联系人与四项统计实时更新 | 优先 5 项资产、凭证位置与未核实政策链接 | 单列大字，无横向溢出 |

**场景化家人事故演练（0.0.44）**

| 选一个真实家庭事故 | 三项任务与结果历史 | 390px 手机 |
| :---: | :---: | :---: |
| ![四张事故场景卡，已选爸爸住院急用钱](docs/assets/screenshots/0.0.44/01-drill-scenario-picker.png) | ![已保存的部分走通演练：医院场景标签与卡点](docs/assets/screenshots/0.0.44/02-drill-saved.png) | ![390px 手机上的场景选择与演练](docs/assets/screenshots/0.0.44/03-drill-mobile.png) |
| 先选事故再演练 | 六问 + 场景 + 结果 + 卡点 | 单列场景卡，无横向溢出 |

**2 分钟家庭数字交接体检（0.0.43）**

| 首页体检入口 | 体检报告：评分、缺口与今日动作 | 390px 手机填写 |
| :---: | :---: | :---: |
| ![首页欢迎卡上的 2 分钟体检入口](docs/assets/screenshots/0.0.43/02-welcome-with-quick-check.png) | ![63 分体检报告、三个缺口与三件今日动作](docs/assets/screenshots/0.0.43/03-quick-check-report.png) | ![390px 下的一题一屏体检向导](docs/assets/screenshots/0.0.43/06-quick-check-mobile.png) |
| 样例家庭与 2 分钟体检并列，打开就能测 | 63 分「基本稳妥」；8 问题转成可执行清单 | 单列大字，无横向溢出 |

**本机即开即用（0.0.42）**

| 未带令牌访问的本机提示 | 本机入口自动连接后的首页 | 载入样例家庭，立即开始 |
| :---: | :---: | :---: |
| ![未带令牌时的首页提示](docs/assets/screenshots/0.0.42/01-bare-visit-hint.png) | ![通过本机入口自动连接后的首页](docs/assets/screenshots/0.0.42/02-quick-start.png) | ![载入样例家庭后的体检分数 81](docs/assets/screenshots/0.0.42/03-loaded-with-token.png) |
| 无令牌不报技术错误，说明如何连接 | 地址栏已移除令牌，写操作可用 | 样例家庭体检 81 分，证明一键链路可用 |

**离线家庭交接包（0.0.41）**

| 生成单文件交接包 | 断网后从 `file://` 打开 |
| :---: | :---: |
| ![交付页第五张卡片：离线家庭交接包](docs/assets/screenshots/0.0.41/deliverables-offline-pack.png) | ![下载后的离线交接包在无服务器下打开](docs/assets/screenshots/0.0.41/offline-pack-file.png) |
| 一次导出报告、办理清单、法律模板与工具包 | 零脚本标签、无外链、可打印，约 18 KB |

**交接体检、一键演示与零账号家人领取页（0.0.40）**

| 首页交接体检 | Agent 修复等待审批 |
| :---: | :---: |
| ![首页交接体检 81 分、严重度条与发现列表](docs/assets/screenshots/0.0.40/02-checkup.png) | ![内联审批 diff 与批准按钮](docs/assets/screenshots/0.0.40/03-approval.png) |
| 样例家庭 81 分「基本稳妥」，标出可自动修复项 | Agent 只提议，批准后才执行字段级修复 |
| **批准后 89 分「交接就绪」** | **模拟触发与家人领取链接** |
| ![批准后 89 分的交接体检](docs/assets/screenshots/0.0.40/04-fixed.png) | ![演示触发后的领取链接与沙盒说明](docs/assets/screenshots/0.0.40/05-triggered.png) |
| 资产完整 6/6，剩两项手动发现 | 本地触发事件与通知草稿，不真实发邮件 |
| **零账号家人领取页** | **390px 手机端首页** |
| ![林建国的只读家人领取页](docs/assets/screenshots/0.0.40/06-family.png) | ![移动端交接体检与发现列表](docs/assets/screenshots/0.0.40/07-mobile.png) |
| 一次性令牌链接打开，无需账号，页面零脚本 | 发现列表改两列排布，无横向溢出 |

**加密附件库与检查点恢复（0.0.39）**

| 凭证附件：加密存进保险库 | 检查点：校验、下载与恢复 |
| :---: | :---: |
| ![资产详情页的凭证附件卡片](docs/assets/screenshots/0.0.39/asset-attachments.png) | ![设置页的检查点面板](docs/assets/screenshots/0.0.39/backup-panel.png) |
| 上传、下载、删除均加密入库，单个文件不超过 2 MB | 创建、校验、下载备份或安排恢复；刷新后仍保留待恢复状态 |
| **已安排恢复，等待重启生效** | **手机端检查点面板** |
| ![待重启横幅与已禁用的恢复按钮](docs/assets/screenshots/0.0.39/backup-restore-scheduled.png) | ![390px 宽度下的检查点面板](docs/assets/screenshots/0.0.39/backup-panel-mobile.png) |
| 明确提示重启后生效，并持久化待恢复状态 | 摘要卡纵向堆叠，操作按钮在 390px 下仍可点 |
| ![390px 宽度下的凭证附件卡片](docs/assets/screenshots/0.0.39/asset-attachments-mobile.png) | |

**资产、规划、政策库与自动化（0.0.38）**

| 资产清单：构成条形图与卡片 | 规划：成熟度环与旅程 |
| :---: | :---: |
| ![资产清单：资产构成条形图与两列资产卡片](docs/assets/screenshots/0.0.38/assets.png) | ![规划：进度环、三阶段旅程与释放流程](docs/assets/screenshots/0.0.38/planning.png) |
| 按类型横向条形图可直接点选筛选，列表改为舒展的资产卡片 | 进度环、就绪度旅程与四步释放流程一眼看完 |
| **政策库：概览与可信度构成** | **自动化：运行分布与近 14 天用量** |
| ![政策库：库内概览与可信度构成条](docs/assets/screenshots/0.0.38/policies.png) | ![自动化：运行分布、Spark 柱与模型用量条](docs/assets/screenshots/0.0.38/automation.png) |
| 库内总数、已载入与分类数并排，可信度用堆叠条展示 | 运行状态用堆叠条汇总，用量用原生柱形与条形图展示 |

**总览、交付页与家人领取页（0.0.37）**

| 总览：进度环与四阶段旅程 | 390px 宽度下的同一页 |
| :---: | :---: |
| ![总览：进度环、四阶段、资产构成与领取准备](docs/assets/screenshots/0.0.37/overview.png) | ![390px 宽度下的总览](docs/assets/screenshots/0.0.37/overview-mobile.png) |
| 成熟度进度环、继承人缺邮箱警告、资产构成、领取准备与演练走通率 | 单列排布，无横向滚动，可视化卡片保留 |
| **交付页** | **触发前的家人领取区** |
| ![交付物两列卡片与白话说明](docs/assets/screenshots/0.0.37/deliverables.png) | ![领取准备四段进度条与编号事项](docs/assets/screenshots/0.0.37/handoff-pending.png) |
| 四份交付物改为舒展的两列卡片，去掉内部术语 | “2 / 4 项已就绪”，每项带“去规划/去设置”入口 |
| **桌面端家人领取页** | **390px 宽度下的家人领取页** |
| ![家人领取页：摘要、目录与资产构成条形图](docs/assets/screenshots/0.0.37/family-desktop.png) | ![手机上的家人领取页摘要卡](docs/assets/screenshots/0.0.37/family-mobile.png) |
| 顶部四项摘要、8 锚点目录、编号正文与资产构成条 | 摘要卡整齐堆叠；仍然零脚本、同样的 CSP |
| **触发后的总览** | **触发后的家人领取区** |
| ![总览 100% 与四阶段全部完成](docs/assets/screenshots/0.0.37/overview-released.png) | ![已开放的领取链接、访问次数与撤销](docs/assets/screenshots/0.0.37/handoff-released.png) |
| 100%、四步全部完成、领取页已开放徽标 | 绿色横幅、大号访问次数与二次确认撤销 |

**家人演练（0.0.35）**

| 站在家人视角回答六问 | 历史与卡点对比 |
| :---: | :---: |
| ![家人演练六问表单](docs/assets/screenshots/0.0.35/drill-form.png) | ![演练历史与对比](docs/assets/screenshots/0.0.35/drill-history-after.png) |
| 六题答满才能保存，卡点与建议一并记录 | 两次演练直接对比卡点增减 |

**资产总览与深字段录入**

| 资产列表 | 单条录入表单 |
| :---: | :---: |
| ![资产列表与类型筛选](docs/assets/screenshots/0.0.34/asset-list.png) | ![展开深字段的单条资产表单](docs/assets/screenshots/0.0.34/asset-form-depth.png) |
| 类型筛选与归档状态 | 基础字段加展开后的深字段 |

**估值口径与物理删除**

| 资产详情 | 删除确认 |
| :---: | :---: |
| ![资产详情中的估值口径与受益人](docs/assets/screenshots/0.0.34/asset-detail.png) | ![归档资产永久删除确认](docs/assets/screenshots/0.0.34/delete-confirm.png) |
| 估值口径、权属与受益人 | 归档后物理删除，二次确认 |

截图来自 0.0.47、0.0.46、0.0.45、0.0.44、0.0.43、0.0.42、0.0.41、0.0.40、0.0.39、0.0.38、0.0.37、0.0.35 与 0.0.34 隔离演示库的真实浏览器验收。

## 工作方式

```text
Web 控制台          CLI        MCP        HTTP 客户端
      \             |          |            /
       \            |          |           /
        └────── 平台 API / CommandBus ──────┘
                           |
                    领域层与应用层
                           |
              存储 · 安全 · 外部集成
                           |
                 审计 · 任务 · 审批
```

所有入口都调用同一个命令层。命令只在 `contracts/` 中声明一次，再生成到 Rust、TypeScript、OpenAPI 和工具清单，避免接口漂移。后端是 Rust 模块化单体，前端是 Vue 3，存储使用 SQLCipher，并对密钥和个人数据做字段级加密。

## 快速开始

**发布包（推荐，立刻能用）**：解压 Linux x86_64 发布包后运行安装器与启动脚本即可，无需配置 nginx：

```bash
tar -xzf digilegacy-0.0.42-linux-x86_64.tar.gz
cd digilegacy-0.0.42
./install.sh --prefix "$HOME/digilegacy" --data-dir "$HOME/digilegacy-data"
"$HOME/digilegacy/bin/digilegacy-start"
```

启动脚本会打印 `http://127.0.0.1:8787/` 和一个自动连接写令牌的本机入口链接（令牌只在当前浏览器会话生效）；有桌面环境时会自动打开浏览器。也可以加 `--no-open` 只打印地址和本机链接。

**源码开发**：需要 Rust、Node.js，以及用于编译 SQLCipher 的 C 工具链。

```bash
node tools/generate.mjs

DIGILEGACY_BIND=127.0.0.1:8787 \
DIGILEGACY_API_TOKEN=change-me \
DIGILEGACY_PUBLIC_URL=https://digilegacy.example.com \
cargo run -p digilegacy-server

cd web
npm install
npm run dev
```

打开 `http://127.0.0.1:5173`。写操作使用 **设置 → 连接** 中配置的写令牌。`DIGILEGACY_PUBLIC_URL` 是部署的对外地址（不带末尾斜杠），最终通知里的家人领取链接以它为前缀；未设置时通知里只有相对路径 `/family/<token>`，需要自行拼上平台地址再转发。

CLI 和 MCP 也是本地入口：

```bash
cargo run -p digilegacy-cli -- health
cargo run -p digilegacy-cli -- commands --json

printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | cargo run -p digilegacy-mcp
```

## 仓库结构

```text
core/          领域逻辑、契约、存储、安全、外部集成
apps/          HTTP 服务、CLI 与 MCP 入口
web/           Vue 控制台
contracts/     命令、工具、错误、schema 与生成的 OpenAPI
content/       政策数据与翻译
docs/          产品、架构、运维与交付文档
tools/         生成器、架构门禁与发布门禁
```

## 文档

- [中文文档索引](docs/zh-CN/README.md)
- [产品定位](docs/zh-CN/POSITIONING.md)
- [架构说明](docs/zh-CN/ARCHITECTURE.md)
- [验证与发布门禁](docs/zh-CN/VERIFICATION.md)
- [运维文档](docs/zh-CN/operations/README.md)
- [协作治理](docs/zh-CN/GOVERNANCE.md)
- [English documentation](docs/README.md)

## 参与贡献

修改命令、schema 或政策前，请先读 [CONTRIBUTING](docs/zh-CN/CONTRIBUTING.md)。安全问题请按 [SECURITY](docs/zh-CN/SECURITY.md) 私下报告。

## 许可证

MIT，见 [LICENSE](LICENSE)。
