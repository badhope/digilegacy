# Windows 与 Android 安装包（0.0.63）

这两个包是真实的客户端/服务端构建，不是 mock 演示站：

- **Windows 便携包**（`digilegacy-<ver>-windows-x86_64.zip`）：包含 `digilegacy-server.exe`、`digilegacy-cli.exe`、`digilegacy-mcp.exe`、完整 Web 控制台与一键启动脚本；在本机启动真实 API、真实加密库，并用默认浏览器打开。
- **Android APK**（`digilegacy-<ver>-android-arm64.apk`）：内置真实 `digilegacy-server`（arm64-v8a，作为 native lib 打包）与 WebView 外壳；首次可「一键开始（本机离线使用）」，在手机上启动本地服务并打开真实 Web 控制台；也可以「连接电脑/服务器」或「打开家人领取链接」。

## Windows 使用

1. 解压 zip，保持目录完整。要求 Windows 10/11 x64（可执行文件只依赖系统 DLL 与 UCRT，不捆绑 MinGW 运行库）。
2. 双击 `Start-DigiLegacy.cmd`。PowerShell 脚本会：
   - 在 `%LOCALAPPDATA%\DigiLegacy`（可用 `DIGILEGACY_HOME` 覆盖）创建 `data`、`etc`、`logs`、`run`；
   - 首次生成 32 字节随机写令牌与 `etc\config.json`；
   - 默认绑定 `127.0.0.1:8787`，若端口被占用则顺延到 8810；
   - 启动 `bin\digilegacy-server.exe`，轮询 `/api/v1/health`，就绪后打开 `http://127.0.0.1:<port>/#token=<token>`。
3. 首次打开控制台会进入「首次设置保险库」：输入两次主密码（至少 8 位），保存只显示一次的恢复码；不需要运行 CLI。之后每次重启服务都需输入主密码解锁（忘记时用恢复码）。也可以跳过，稍后在「设置 → 安全与数据」设置。
4. `Stop-DigiLegacy.cmd` 按 PID 文件停止服务，数据保留。
4. 需要异地家人领取时，自行配置 HTTPS 反代并在 `etc\config.json` 填 `publicUrl`；默认只监听回环地址。

本地模型（0.0.57）：
- 最省事的方式不需要 Python：在本机安装 Ollama（或 LM Studio / llama.cpp / vLLM）并启动本地服务，然后在控制台「设置 → 连接 → 本地模型与 API 兼容」点「扫描本机服务」，选择模型后一键「设为规划模型」。本机回环服务不需要 API Key；云端 OpenAI 兼容 API 在同一页「新增连接 → LLM」填写你自己的地址、模型和 Key。
- 内置 GGUF 目录是可选方案：需要本机已安装 Python 3 及 `fastapi uvicorn jinja2 llama-cpp-python`（不随包分发依赖）；Windows 包已附带 `tools/local_model_server.py`，可用 `DIGILEGACY_PYTHON` 指定 Python 路径。
- 如果模型跑在局域网另一台电脑，请给服务进程设置 `DIGILEGACY_ALLOW_PRIVATE_NETWORK=1`；默认仅允许回环与公网地址。

安全边界：
- 未做商业代码签名，Windows Defender SmartScreen 可能提示「仍要运行」。
- 写令牌在 `etc\config.json` 明文保存（用户目录、仅本机）；不要截图或转发带 `#token` 的地址。
- 数据目录不自动备份；卸载/换机前在「设置 → 安全与数据」下载检查点/备份 JSON，或保留整个 `%LOCALAPPDATA%\DigiLegacy`。

构建：
```bash
# 需要 llvm-mingw（x86_64 Windows GNU target）与 Rust target x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu -p digilegacy-server -p digilegacy-cli -p digilegacy-mcp
(cd web && npm run build)
./tools/package/build_windows.sh
```

## Android 使用

### 本机模式（默认推荐，离线可用）
1. 首次打开点「一键开始（本机离线使用）」。
2. App 把内置的 `libdigilegacy_server.so` 作为本地服务启动在 `127.0.0.1:<随机空闲端口>`，数据库与密钥放在应用私有目录，首次约 2–5 秒、之后约 1–2 秒。
3. 首次进入控制台会显示「首次设置保险库」：设置主密码（至少 8 位）并保存一次性恢复码，不需要电脑或 CLI；重启 App 后输入主密码解锁，忘记时用恢复码。
4. 之后即可使用完整控制台：2 分钟体检、资产、家人演练、第一天路径、14 条官方路径、离线家庭交接包等。
5. 下载的离线家庭交接包、第一天行动单、2 分钟体检应急行动卡、备份 JSON 与附件会保存到 **下载/DigiLegacy/**（Android 10+）；Android 7–9 保存在应用外部下载目录。
6. 本机模式的自动触发/签到只在本应用运行时有效；需要长期在线或发家人领取链接，请用 Windows/Linux 服务器模式，或导出离线家庭交接包当面/加密交付。

### 服务器模式
- 填入 Windows/Linux 上的 DigiLegacy 地址（如 `http://192.168.1.10:8787` 或 HTTPS 域名），可选填本机写令牌。
- 同一局域网可用 `http://`（App 已允许 cleartext）；公网请用 HTTPS 反代。
- 家人可直接粘贴 `/family/<token>` 或完整领取链接打开；不需要写令牌。

### 边界与构建
- APK 只有 `arm64-v8a`（绝大多数 2017 年后的 Android 手机）；`minSdkVersion 24`、`targetSdkVersion 34`。
- 本机服务随 App 进程退出而停止；卸载 App 会删除本机数据，请先导出离线包。
- APK 使用本地自签名密钥（`build/android-signing/`，不入库），不是应用商店发布签名。
- 无统计/广告 SDK；只申请 `INTERNET` 权限；WebView 禁止 file/content 访问；外部链接用系统浏览器打开。
- 构建：
```bash
# 需要 Android SDK build-tools 35.0.0 + platform android-35、JDK 17、Android NDK r27c、Rust target aarch64-linux-android
cargo build --release --target aarch64-linux-android -p digilegacy-server
(cd web && npm run build)
./tools/package/build_android.sh
```

## 验证记录（0.0.63，2026-12-28）

- 版本与契约：0.0.63；契约 74 命令 / 23 工具 / 97 schema / 21 错误码；schema v22 / 34 表不变。
- `./tools/verify.sh` exit 0：**263 Rust + 163 Web（31 文件）**；`gate.py` PASS（15 路由、WebGL/回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口）；`responsive_063.py` **121/121**；预算 entry 156.12/158、JS gzip 240.48/242、CSS 51.26/52、总 291.74/294 KB。
- 本次修复 Android WebView 中 `/automation/runs/new` 因 CSS Grid 隐式列撑宽导致的横向溢出，新增 4 个常用模板、实时步骤预览、JSON 格式化与 44px 全宽手机操作按钮；并修复「扫描本机服务」禁用态 opacity 造成的高对比度偶发失败。
- Windows 0.0.63 exe 在 Wine 12：`/api/v1/health` → 0.0.63 / 74 契约 / schema 22 / 34 表；`live_smoke.py` 连续两次 **24/24 路由 PASS、axe 0 违规**（`windows063-wine-live-2026-12-28.json`）；CLI/MCP 0.0.63。
- Linux 干净机安装演练：**14/14 PASS**（`install-0.0.63-2026-12-28.json`）。
- Android：`build_android.sh --build` 默认 versionCode 63，APK 8,856,834 B sha256 `33fb719f7cacc227074958d3f17ba2cc4e848407db8829230971c43f88d3cd7a`，v2/v3 签名通过；内嵌 `lib/arm64-v8a/libdigilegacy_server.so` sha256 `ccd8eeb07f10882838d4be98b330cc624a4057e5e5e8c6909e8b1e161fab6736` = `target-android` 产物，内嵌 `web/index.html` sha256 `2fef5c742fcce366599cd56fef1d5ecfa5c48b80a69ccbf5260eb29784606cde` = 最终 `web/dist`；仍无 Android 真机/模拟器安装条件。
- 三端包与演示站（`release-0.0.63-2026-12-28.json`）：Linux 21,458,010 B sha256 `7d7b1a2d…9123`；Windows 26,607,458 B sha256 `23e57a92…9ebf`；Android 如上；demo site 1,477,142 B sha256 `8975f177…377d`（mock UI，未部署）。

## 验证记录（0.0.62，2026-12-28）

- 版本与契约：0.0.62；契约 74 命令 / 23 工具 / 97 schema / 21 错误码；schema v22 / 34 表不变。
- `./tools/verify.sh` exit 0：**263 Rust + 161 Web（30 文件）**；`gate.py` PASS（15 路由、WebGL/回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口）；`responsive_062.py` **121/121**；预算 entry 155.47/156、JS gzip 239.77/240、CSS 50.78/51、总 290.55/291 KB。
- Windows 0.0.62 exe 在 Wine 12：`/api/v1/health` → version 0.0.62 / 74 契约 / schema 22 / 34 表；`live_smoke.py` **24/24 路由 PASS、axe 0 违规**（`windows062-wine-live-2026-12-28.json`）；`digilegacy-cli.exe --version` → 0.0.62；MCP `initialize` → version 0.0.62。
- Linux 干净机安装演练：**14/14 PASS**（`install-0.0.62-2026-12-28.json`）。
- Android：`build_android.sh --build` 默认 versionCode 62，JDK17 打包 APK 8,856,834 B sha256 `81ecdfb9787a3f46e646539d7d3c265bc3ec0e8877fc2b460244410cdaf521e9`，v2/v3 签名通过；内嵌 `lib/arm64-v8a/libdigilegacy_server.so` sha256 `80d4522aedb1be58606bd2c81588dc20da2d68f12e23fca4d8470122d9313c1e` = `target-android` 产物，内嵌 `web/index.html` sha256 `17eca1049bc096d7e6f1514c36449e6cb9e0c97bbac1b31ac1460ca61a1cd7ce` = 最终 `web/dist`；仍无 Android 真机/模拟器安装条件。
- 三端包与演示站（`release-0.0.62-2026-12-28.json`）：Linux 21,451,625 B sha256 `681b68b3…2899`；Windows 26,594,758 B sha256 `ab7ed2bd…d972`；Android 如上；demo site 1,475,923 B sha256 `394f7626…8c7f`（mock UI，未部署）。

## 验证记录（0.0.61，2026-12-28）

- 版本与契约：0.0.61；契约 74 命令 / 23 工具 / 97 schema / 21 错误码；schema v22 / 34 表不变。
- `./tools/verify.sh` exit 0：**263 Rust + 161 Web（30 文件）**；`gate.py` PASS（15 路由、WebGL/回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口）；`responsive_061.py` **121/121**；预算 entry 155.14/156、JS gzip 239.41/240、CSS 50.57/51、总 289.97/291 KB。
- Windows 0.0.61 exe 在 Wine 12：`/api/v1/health` → version 0.0.61 / 74 契约 / schema 22 / 34 表；`live_smoke.py` **24/24 路由 PASS、axe 0 违规**（`windows061-wine-live-2026-12-28.json`）；`digilegacy-cli.exe --version` → 0.0.61；MCP `initialize` → version 0.0.61。
- Linux 干净机安装演练：**14/14 PASS**（`install-0.0.61-2026-12-28.json`）。
- Android：`build_android.sh --build` 默认 versionCode 61，JDK17 打包 APK 8,856,834 B sha256 `91e8dceebc8719b43664da3995a38c22d55330971842f2f91587881ce5b69d63`，v2/v3 签名通过；内嵌 `lib/arm64-v8a/libdigilegacy_server.so` sha256 `0c2e63c77335d0b57510698a2749de38a75c5ee95e2d90f42034568b99b3820e` = `target-android` 产物，内嵌 `web/index.html` sha256 `77f11a7fa2bd3cf7b91a565f096e2a80026d406695f7f97a6f8f9d10a3397385` = 最终 `web/dist`；仍无 Android 真机/模拟器安装条件。
- 三端包与演示站（`release-0.0.61-2026-12-28.json`）：Linux 21,447,103 B sha256 `b91596e7…735d`；Windows 26,578,815 B sha256 `b857ce2c…ab7e`；Android 如上；demo site 1,475,402 B sha256 `a64473c7…ccb2`（mock UI，未部署）。

## 验证记录（0.0.60，2026-12-28）

- 版本与契约：0.0.60；契约 74 命令 / 23 工具 / 97 schema / 21 错误码；schema v22 / 34 表不变（可信释放、认领案件与 action secret 存 `app_settings` JSON）。
- `./tools/verify.sh` exit 0：**263 Rust + 161 Web（30 文件）**；`gate.py` PASS（15 路由、WebGL/回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口）；`responsive_060.py` **121/121**；预算 entry 154.18/155、JS gzip 235.39/236、CSS 48.44/49、总 283.83/285 KB。
- Windows 0.0.60 exe 在 Wine 12：`/api/v1/health` → version 0.0.60 / 74 契约 / schema 22 / 34 表；`live_smoke.py` **24/24 路由 PASS、axe 0 违规**（`windows060-wine-live-2026-12-28.json`）；`digilegacy-cli.exe --version` → 0.0.60；MCP `initialize` → version 0.0.60。构建注意：交叉编译前需 `unset CC CXX CFLAGS` 并显式指定 `CC_x86_64_pc_windows_gnu` 等与 `X86_64_PC_WINDOWS_GNU_OPENSSL_DIR=/home/user/tools/openssl-win/mingw64`，否则 host gcc 会把 `ring`/`libsqlite3-sys` 的 C 对象编成 ELF。
- Linux 干净机安装演练：**14/14 PASS**（`install-0.0.60-2026-12-28.json`）。
- Android：`build_android.sh --build` 默认 versionCode 60；本轮用 JDK17 生成 APK（8,848,463 B，sha256 `bca1176f4cf586661bfeac879e5f648535e080551f8068ad908530706b21b25c`），v2/v3 签名通过；内嵌 `lib/arm64-v8a/libdigilegacy_server.so` sha256 `8dd498e2a7b7e37dff5dcbaa56818ac44ed6a48fb020f543c0d1d4cfe4c7c485` = `target-android` 产物，内嵌 `web/index.html` sha256 `7466fe8e3c36d12735e6878f7f99c5bf40e65b1e4cab4c440cac85a608195f49` = 最终 `web/dist`；仍无 Android 真机/模拟器安装条件。
- 三端包与演示站（`release-0.0.60-2026-12-28.json`）：Linux 21,429,087 B sha256 `a0dbf60c…dfa9`；Windows 26,558,290 B sha256 `41d503fa…41d4`；Android 如上；demo site 1,468,653 B sha256 `e313a4a3…1850`（mock UI，未部署）。

## 验证记录（0.0.59，2026-12-28）

- 版本与契约：0.0.59；契约仍 70 命令 / 23 工具 / 93 schema / 21 错误码；schema v22 / 34 表不变。
- `./tools/verify.sh` exit 0：**255 Rust + 161 Web（30 文件）**；`gate.py` PASS（15 路由、WebGL/回退、备份导入、口令限流、无 Key 本地模型 E2E、手机 Agent 入口）；`responsive_059.py` **121/121**；预算 entry 153.11/154、JS gzip 228.37/230、CSS 47.06/48、总 275.43/279 KB。
- Windows 0.0.59 exe 在 Wine 12：`/api/v1/health` → version 0.0.59 / 70 契约 / schema 22 / 34 表；`live_smoke.py` **24/24 路由 PASS、axe 0 违规**（`windows059-wine-live-2026-12-28.json`）；`digilegacy-cli.exe --version` → 0.0.59；MCP `initialize` → version 0.0.59。本轮 Wine 冒烟在 `/settings/security` 发现并修复了备份导入隐藏文件输入缺少 `aria-label` 的 axe 级回归。
- Linux 干净机安装演练：**14/14 PASS**（`install-0.0.59-2026-12-28.json`）。
- Android：`build_android.sh --build` 默认 versionCode 59，打包 8,725,583 B APK（sha256 `cf08efd208bf218b1a405e9af2bb1942162ef1112c851cce39f40d513692f368`）；v2/v3 签名通过；内嵌 `lib/arm64-v8a/libdigilegacy_server.so` sha256 `4566325595340cad0ea1397b69a897c7f09a5d026d1408d9fb5df15cae3a9d09` 与 `target-android` 产物一致，内嵌 `web/index.html` sha256 `e173f19f659814c24c96f6e6581ee36b8cc1638ecac825ff118a00a7d6acc197` 与最终 `web/dist` 一致；仍无 Android 真机/模拟器安装条件。
- 三端包与演示站（`release-0.0.59-2026-12-28.json`）：Linux 21,089,409 B sha256 `38622d25…a669d`；Windows 26,188,207 B sha256 `32fd34e9…b50a`；Android 如上；demo site 1,459,755 B sha256 `f94f0ab3…3a0f1`（mock UI，未部署）。

## 验证记录（0.0.58，2026-12-28）

- Android 一键构建：`tools/package/build_android.sh --build` 解析 NDK 27，在 `build/android-tools-bin/` 生成 `aarch64-linux-android-ranlib` / `-ar` 包装（指向 NDK `llvm-ranlib` / `llvm-ar`），依次构建 `web/dist`、交叉编译 arm64 `digilegacy-server` 并打包签名 APK；默认 versionCode 58。仍无 Android 真机/模拟器安装条件。
- 手机 Agent 入口：顶栏 Agent 按钮在 ≤560px 保持隐藏；命令面板新增「打开 Agent 助手」动作（中英双语），390px 浏览器门禁验证「搜索按钮 → 命令面板 → 打开 Agent 助手 → Agent 抽屉可见、面板关闭、零页面错误」PASS。
- 真实 Ollama 验收脚本：`tools/visual/ollama_smoke.py --base http://127.0.0.1:8787 --token … --ollama-url http://127.0.0.1:11434/v1 --model qwen2.5:1.5b --json-out …`，按「直连 `/v1/models` → DigiLegacy 发现 → 保存/更新无 Key `local-ollama` 连接 → 连接测试 → Harness 规划器核对 → 真实 `/api/v1/agent/plan`（记录耗时与步骤）」输出证据；本仓库环境仅用假服务校验了协议流程，真实模型需在有 Ollama 的小电脑上运行并留证。
- 三端包哈希与验证汇总见 `docs/operations/measurements/release-0.0.58-2026-12-28.json`：Linux 21,071,091 B sha256 `cda03cde…42bf0f`、Windows 26,152,180 B sha256 `07e7ecaa…1090cb`、Android 8,721,487 B sha256 `b0269307…24da8b`（v2/v3 签名通过，versionCode 58）；Windows exe 在 Wine 12 真实 Chromium 冒烟 24/24 路由 PASS、axe 0 违规（`windows058-wine-live-2026-12-28.json`）；Linux 干净机安装演练 14/14 PASS（`install-0.0.58-2026-12-28.json`）；`verify.sh` = **255 Rust + 160 Web（30 文件）** + 浏览器门禁（新增 mobileAgent 检查）；`responsive_058.py` **121/121**；演示站 `packages/digilegacy-demo-site.zip` 已按 0.0.58 重建（107 文件，1.4 MB，仍仅 mock UI，未部署）。

## 验证记录（0.0.57，2026-12-27）

- 本地模型/API：设置→连接自动发现本机模型服务（Ollama :11434 / LM Studio :1234 / llama.cpp :8080 / vLLM :8000）并一键保存为本机 LLM 连接；无 API Key 请求不带 `Authorization`，本机/局域网端点 180 秒超时，多个已保存 LLM 配置时最近更新的生效；内置 GGUF 若缺少 Python 依赖，错误信息直接回显 `runtime.log` 尾部与安装提示。浏览器门禁用隔离的假 OpenAI 服务验证「发现→一键设为规划模型→连接测试→Harness 显示已保存本机模型→真实 `/api/v1/agent/plan` 返回步骤→请求头无 Authorization」（见 `browser-gate-0.0.57-2026-12-27.json`）。注意：这是协议/兼容性端到端，不是真实小电脑上的模型质量跑分；未接入任何真实云端 API Key。
- 验证口径：`./tools/verify.sh` 通过 = **255 Rust + 159 Web（30 文件）** + 浏览器门禁（15 路由、WebGL/回退、备份导入、口令限流、本地模型 E2E）；`responsive_057.py` **121/121**（16 路由 × 320/360/390/414/768/1024/1440 + 暗色抽查，增加第一天统计卡/资产详情断行/审计堆叠/本地模型面板/发现双列布局断言）；截图见 `docs/assets/screenshots/0.0.57/`。
- 产物：Linux `packages/digilegacy-0.0.57-linux-x86_64.tar.gz`（21,066,953 字节，SHA-256 `b5bcd468ecb17a16c09612d1415fd8758945c1c68408910e182021697364608b`；干净机 `clean_drill.py` **14/14 PASS**，`install-0.0.57-2026-12-27.json`）、Windows `packages/digilegacy-0.0.57-windows-x86_64.zip`（26,147,247 字节，SHA-256 `262ac52721a2697151f0e2879b6cf428decbd6c4418c8fb5d592313aa93617a9`；内含 `tools/local_model_server.py`）、Android `packages/digilegacy-0.0.57-android-arm64.apk`（8,721,487 字节，SHA-256 `7e0ee2f0eda823df9f8d5838c05582d5a3569437de28c45e9ab0acf437abec89`）；sidecar `.sha256` 一致，汇总见 `docs/operations/measurements/release-0.0.57-2026-12-27.json`。
- Windows（Wine 12 实跑）：PE32+ x86_64 `digilegacy-server.exe` / `cli.exe` / `mcp.exe`；`health` 返回 `version 0.0.57` / 70 契约 / schema 22 / 34 表；live smoke **24/24 PASS** axe 0（`windows057-wine-live-2026-12-27.json`）、口令流程 PASS（`windows057-wine-passcode-2026-12-27.json`）、**无 Key 本地模型 E2E PASS**（发现 Ollama → 一键设为规划模型 → 连接测试通过 → Harness 已保存/127.0.0.1/180s → `/api/v1/agent/plan` 返回 `overview.get`，`windows057-wine-local-model-2026-12-27.json`）；未做原生双击/SmartScreen/商业签名。
- Android：versionCode 57 / versionName 0.0.57，minSdk 24 / targetSdk 34，仅 `arm64-v8a` 与 `INTERNET` 权限，v2/v3 签名通过；内嵌 `libdigilegacy_server.so` SHA-256 `4e25b88244be7bc78ac53ae18876cf31f0e954933d337bac354cbcdb2b432411` 与 `target-android` 编译产物一致，内嵌 `web/index.html` SHA-256 `604ea4d6b6336946e65b01b71461271d478424932680348f60f4c611f0a3bd86` 与 `web/dist` 一致；仍无真机/模拟器安装条件，未做低端 Android WebGL FPS 基准。
- 边界：本地服务发现只探测回环端口，局域网模型需 `DIGILEGACY_ALLOW_PRIVATE_NETWORK=1`；Android 内嵌服务没有局域网开关 UI，手机端本地模型或自备 API 需按文档自行配置；原生 Windows 双击/SmartScreen/商业签名与 Android 真机安装仍未做。

## 验证记录（0.0.56，2026-12-27）

- 产物：`packages/digilegacy-0.0.56-windows-x86_64.zip`（25 MB / 26,073,722 字节，SHA-256 `3fb8298c92119637057ca3d5bd90878fee4a53359f5804b155409cdadba15274`）、`packages/digilegacy-0.0.56-android-arm64.apk`（8.3 MB / 8,688,719 字节，SHA-256 `f57fecf532e93722643d62eeaf57535aa203f7e29c0a05ea2c6a26a0e23fd9bb`）、`packages/digilegacy-0.0.56-linux-x86_64.tar.gz`（20 MB / 20,987,864 字节，SHA-256 `217417f251125d0d19a481030dcc00336d34c0c8961aa5fad34b91593f1de929`）；sidecar `.sha256` 一致。
- 干净机安装演练：`tools/package/clean_drill.py --archive packages/digilegacy-0.0.56-linux-x86_64.tar.gz` **14/14 PASS**（`docs/operations/measurements/install-0.0.56-2026-12-27.json`）。
- Android：versionCode 56 / versionName 0.0.56，minSdk 24 / targetSdk 34，仅 `arm64-v8a` 与 `INTERNET` 权限，v2/v3 签名通过；APK 内含重新交叉编译的 arm64 `libdigilegacy_server.so`（SHA-256 `93e36165d47cec5b75d753d9b2464d052452f1b2ae286914207b1ffe8b26fd3f`，与 `target-android` 产物一致）与最终 Web 包（`index.html` 哈希与 `web/dist` 一致，含 70 命令客户端、备份导入 UI、WebGL chunk/贴图/回退静帧）；仍无真机/模拟器安装条件，未做低端 Android WebGL FPS 基准。
- Windows：0.0.56 PE32+ x86_64 `digilegacy-server.exe` / `cli.exe` / `mcp.exe` 重新交叉编译并打进便携 zip；导入表仅 Windows 系统 DLL + UCRT。解压后的 `server.exe` 在 Wine 12.0-rc2 中真实运行：`/api/v1/health` 返回 `version 0.0.56` / 70 契约 / schema 22 / 34 表；`security.init` 成功；Chromium 冒烟 **24/24 PASS**、axe 0（`windows056-wine-live-2026-12-27.json`）；领取口令流程 **PASS**（`windows056-wine-passcode-2026-12-27.json`）；检查点导出→导入返回 `scheduled=true` / schema 22 且列表出现 `pendingRestore`。
- 新增验证口径：`tools/visual/gate.py` 已接入 `tools/verify.sh`（15 路由、WebGL/回退、备份导入、口令 401×4→429）；`responsive_056.py` 105/105；`smtp_trigger.py` PASS；仍明确未做原生 Windows 双击、默认浏览器打开与 SmartScreen、商业代码签名、Android 真机安装与低端 GPU FPS 基准。详见 `CHANGELOG.md` 0.0.56、`docs/operations/measurements/browser-gate-0.0.56-2026-12-27.json`、`responsive-0.0.56-2026-12-27.json`、`smtp-trigger-0.0.56-2026-12-27.json`、`install-0.0.56-2026-12-27.json`。

## 验证记录（0.0.55，2026-12-27）

- 产物：`packages/digilegacy-0.0.55-windows-x86_64.zip`（25 MB / 25,982,030 字节，SHA-256 `a9530e41606ab1964ac8e09421e1d6040da2e29fb3986405202af6fbd6780099`）、`packages/digilegacy-0.0.55-android-arm64.apk`（8.3 MB / 8,668,239 字节，SHA-256 `4d94e6a5a6f8e04f8f024474703f70d087db84f03b4ca71d19722ae36fe419e9`）、`packages/digilegacy-0.0.55-linux-x86_64.tar.gz`（20 MB / 20,943,248 字节，SHA-256 `e23290da94d55cb730df9850f62b3714029746f1378bac28ed991ffe452d600c`）；sidecar `.sha256` 一致。
- Android：versionCode 55 / versionName 0.0.55，minSdk 24 / targetSdk 34，仅 `arm64-v8a` 与 `INTERNET` 权限，v2/v3 签名通过；APK 内含重新交叉编译的 arm64 `libdigilegacy_server.so`（0.0.55，SHA-256 `ba8acbfe310a13251ca24119423905b49d4c30526b1e828ce64b49693c8b608b`，与 `target-android` 产物一致）与最终 Web 包（`index.html` 哈希与 `web/dist` 一致，含独立 `renderer-B8n9uVyJ.js` chunk、16 个贴图与回退静帧）；仍无真机/模拟器安装条件，未做低端 Android WebGL FPS 基准。
- Windows：0.0.55 PE32+ x86_64 `digilegacy-server.exe` / `cli.exe` / `mcp.exe` 重新交叉编译并打进便携 zip；导入表仅 Windows 系统 DLL + UCRT（`bcryptprimitives.dll` 为 Win10+ 系统自带，不捆绑 MinGW 运行库）。解压后的 0.0.55 `server.exe` 在 Wine 12.0-rc2 中真实运行：`/api/v1/health` 返回 `version 0.0.55` / 69 契约 / schema 22 / 34 表；带令牌 `POST /api/v1/security/init` 成功返回恢复码且 `configured=true`；真实 Chromium 冒烟 **24/24 PASS**、axe 0（`docs/operations/measurements/windows055-wine-live-2026-12-27.json`）；领取口令完整浏览器流程 **PASS**（`docs/operations/measurements/windows055-wine-passcode-2026-12-27.json`）；3D 贴图 `dawn-pano.webp`、`ceramic-normal.webp`、`renderer-B8n9uVyJ.js` 与回退静帧 `hero-webgl-still.webp` 均由包内服务端返回 HTTP 200。
- 本轮资源/性能口径：WebGL 渲染器独立 chunk（26.62 KB gzip），离屏/页面隐藏暂停，慢帧降 DPR；WebGL2 不可用或 `prefers-reduced-motion` 时回退到真实渲染静帧；浏览器实机仅做 1440×1000（SwiftShader）与 390×844 响应式审计，未做真机 GPU 帧率对比。
- 仍明确未做：原生 Windows 10/11 双击、默认浏览器打开与 SmartScreen；商业代码签名；Android 真机安装。详见 `CHANGELOG.md` 0.0.55、`docs/operations/measurements/visual-0.0.55-2026-12-27.json`、`interaction-0.0.55-2026-12-27.json`、`ui-audit-0.0.55-2026-12-27.json`。

## 验证记录（0.0.54，2026-12-27）

- 产物：`packages/digilegacy-0.0.54-windows-x86_64.zip`（24 MB，SHA-256 `40670b19f3c1c12c37ce1079e52b5bf8f67aa5815000c68fb4da28858c82bcc0`）、`packages/digilegacy-0.0.54-android-arm64.apk`（7.3 MB，SHA-256 `bbd525b1f28413bf1784e1a94f83c16159483775552188664741fe2cc681d1a8`）、`packages/digilegacy-0.0.54-linux-x86_64.tar.gz`（19 MB，SHA-256 `0ebb0e7ce3fdc3248a07fef68d638cb1953ac9bc23e7918291b694346bded135`）；sidecar `.sha256` 一致。
- Android：versionCode 54 / versionName 0.0.54，minSdk 24 / targetSdk 34，仅 `arm64-v8a` 与 `INTERNET` 权限，v2/v3 签名通过；APK 内含重新交叉编译的 arm64 `libdigilegacy_server.so`（0.0.54）与最终 Web 包（`index-BIFh-1xL.js`、含 5 张 3D 插画 `illustrations/*.webp`）；仍无真机/模拟器安装条件。
- Windows：0.0.54 PE32+ x86_64 `digilegacy-server.exe` / `cli.exe` / `mcp.exe` 重新交叉编译并打进便携 zip；导入表仅 Windows 系统 DLL + UCRT（`bcryptprimitives.dll` 为 Win10+ 系统自带，不捆绑 MinGW 运行库）。解压后的 0.0.54 `server.exe` 在 Wine 12.0-rc2 中真实运行：`/api/v1/health` 返回 `version 0.0.54` / 69 契约 / schema 22 / 34 表；带令牌 `POST /api/v1/security/init` 成功返回恢复码且 `configured=true`；真实 Chromium 冒烟 **24/24 PASS**、axe 0（`docs/operations/measurements/windows054-wine-live-2026-12-27.json`）；领取口令完整浏览器流程 **PASS**（`docs/operations/measurements/windows054-wine-passcode-2026-12-27.json`）。
- 仍明确未做：原生 Windows 10/11 双击、默认浏览器打开与 SmartScreen；商业代码签名；Android 真机安装。详见 `CHANGELOG.md` 0.0.54、`docs/operations/measurements/visual-0.0.54-2026-12-27.json`、`interaction-0.0.54-2026-12-27.json`。

## 验证记录（0.0.53，2026-12-27）

- 产物：`packages/digilegacy-0.0.53-windows-x86_64.zip`（24 MB，SHA-256 `9d38d7c82f839922ba60991916c8fe5cc9c28eede4124302cdde0712fcee3a9b`）、`packages/digilegacy-0.0.53-android-arm64.apk`（7.2 MB，SHA-256 `be7ec1f2bab8f019b6af32d80fc5f67a62c3203b746c2f12a4170910ed4da09c`）、`packages/digilegacy-0.0.53-linux-x86_64.tar.gz`（19 MB，SHA-256 `056e88416e72b0a8d72997b77b8f869ebe90dc8c02c8ee595c271cd571cac6e7`）；各包同目录 `.sha256` 同步更新。
- Android：versionCode 53 / versionName 0.0.53，minSdk 24 / targetSdk 34，仅 `arm64-v8a` 与 `INTERNET` 权限，v2/v3 签名通过；APK 内含重新交叉编译的 arm64 `libdigilegacy_server.so`（0.0.53，19.3 MB）、`classes.dex`、0.0.53 最终 Web 产物（`index-CNiopHnQ.js` / `index-IjOyq6vc.css`、manifest、platform-guides.json）。**未做真机/模拟器安装实测（环境无设备、无 `/dev/kvm`）**。
- Windows：0.0.53 PE32+ x86_64 `digilegacy-server.exe` / `cli.exe` / `mcp.exe` 重新交叉编译并打进便携 zip；导入表仅 Windows 系统 DLL + UCRT（`bcryptprimitives.dll` 为 Win10+ 系统自带，不捆绑 MinGW 运行库）。解压后的 0.0.53 `server.exe` 在 Wine 12.0-rc2 中真实运行：`/api/v1/health` 返回 `version 0.0.53` / **69 契约** / schema 22 / 34 表；带令牌 `POST /api/v1/security/init` 成功返回恢复码且 `configured=true`；真实 Chromium 冒烟 **24/24 PASS**、axe 0（`docs/operations/measurements/windows053-wine-live-2026-12-27.json`）；领取口令完整浏览器流程（设置→401 零脚本口令页→错误拒绝→正确解锁→关闭恢复）**PASS**（`docs/operations/measurements/windows053-wine-passcode-2026-12-27.json`）。本轮 Wine 12 下未复验 Windows 版 CLI/MCP 控制台输出（启动挂起；0.0.51 曾在 Wine 8 通过 CLI health 与 MCP initialize）；未做原生 Windows 10/11 双击、SmartScreen 与商业代码签名。构建时同样仅在构建机 `/tmp` 使用 llvm-mingw + 预编译 MinGW-w64 OpenSSL 3.6.3 及本地 `libgcc`/`_vsnprintf` 兼容符号，不进入仓库或产物。
- 仍明确未做：原生 Windows 10/11 双击、默认浏览器打开与 SmartScreen；商业代码签名；Android 真机安装。详见 `CHANGELOG.md` 0.0.53、`docs/operations/measurements/declutter-0.0.53-2026-12-27.json` 与 `passcode-0.0.53-2026-12-27.json`。

## 验证记录（0.0.52，2026-12-27）

- 产物：`packages/digilegacy-0.0.52-windows-x86_64.zip`（24 MB，SHA-256 `a96d04dbbd21d1d34738b1c25476793cf813fd783a83c3b8b8b9eb4fe19273bb`）、`packages/digilegacy-0.0.52-android-arm64.apk`（7.2 MB，SHA-256 `70d2cda220422c669513d30f7252fada7381d30bb471b0eb610fcc049513147b`）、`packages/digilegacy-0.0.52-linux-x86_64.tar.gz`（19 MB，SHA-256 `e9e22086bc2494fba11bc3b274184278f6b5b53a820fe50ba5d716b9f7f09d2c`）；各包同目录 `.sha256` 同步更新。
- Android：versionCode 52 / versionName 0.0.52，minSdk 24 / targetSdk 34，仅 `arm64-v8a` 与 `INTERNET` 权限，v2/v3 签名通过；APK 内含重新交叉编译的 arm64 `libdigilegacy_server.so`（0.0.52，19.3 MB）、`classes.dex`、最终 Web 产物（`index-V7csGEDP.js` / `index-IjOyq6vc.css`、manifest、platform-guides.json）。**未做真机/模拟器安装实测（环境无设备、无 `/dev/kvm`）**。
- Windows：0.0.52 PE32+ x86_64 `digilegacy-server.exe` / `cli.exe` / `mcp.exe` 重新交叉编译并打进便携 zip；导入表仅 Windows 系统 DLL + UCRT（`bcryptprimitives.dll` 为 Win10+ 系统自带，不捆绑 MinGW 运行库）。解压后的 0.0.52 `server.exe` 在 Wine 12.0-rc2 中真实运行：`/api/v1/health` 返回 `version 0.0.52` / **69 契约** / schema 22 / 34 表；带令牌 `POST /api/v1/security/init` 成功返回恢复码且 `configured=true`；真实 Chromium 冒烟 **24/24 PASS**、axe 0（`docs/operations/measurements/windows052-wine-live-2026-12-27.json`）；领取口令完整浏览器流程（设置→401 零脚本口令页→错误拒绝→正确解锁→关闭恢复）**PASS**（`docs/operations/measurements/windows052-wine-passcode-2026-12-27.json`）。本轮 Wine 12 下未复验 Windows 版 CLI/MCP 控制台输出（启动挂起；0.0.51 曾在 Wine 8 通过 CLI health 与 MCP initialize）；未做原生 Windows 10/11 双击、SmartScreen 与商业代码签名。
- 仍明确未做：原生 Windows 10/11 双击、默认浏览器打开与 SmartScreen；商业代码签名；Android 真机安装。详见 `CHANGELOG.md` 0.0.52 与 `docs/operations/measurements/passcode-0.0.52-2026-12-27.json`。

## 验证记录（0.0.51，2026-12-26）

- 产物：`packages/digilegacy-0.0.51-windows-x86_64.zip`（24 MB，SHA-256 `5affbf89d37f5c689ffd9dc87e40936756c7feb439228c8bd6ed3bc6830dec42`）、`packages/digilegacy-0.0.51-android-arm64.apk`（7.2 MB，SHA-256 `12f0b6490ecd70d860e2fabf0d45285301551275d6c9e6f8cc8c505ac41b65ef`）、`packages/digilegacy-0.0.51-linux-x86_64.tar.gz`（19 MB，SHA-256 `17334956038a180cc70e36984c3c5bf1e1287751d286f586fa99f61c6a8b110e`）；各包同目录 `.sha256` 同步更新。
- Android：versionCode 51 / versionName 0.0.51，minSdk 24 / targetSdk 34，仅 `arm64-v8a` 与 `INTERNET` 权限，v2/v3 签名通过；APK 内含真实 arm64 `libdigilegacy_server.so`（0.0.51 重新交叉编译，19.2 MB）、`classes.dex`、Web 控制台最终 0.0.51 产物（`index-DDcx1La2.js` / `index-IjOyq6vc.css`、manifest 与图标、platform-guides.json）。**未做真机/模拟器安装实测（环境无设备、无 `/dev/kvm`）**。
- Windows：0.0.51 PE32+ x86_64 `digilegacy-server.exe` / `cli.exe` / `mcp.exe` 重新交叉编译并打进便携 zip；导入表仅 Windows 系统 DLL + UCRT（`bcryptprimitives.dll` 为 Win10+ 系统自带，不捆绑 MinGW 运行库）。解压后的 0.0.51 `server.exe` 在 Wine 8 中运行，`/api/v1/health` 返回 `version 0.0.51` / schema 22 / 34 表 / **68 契约**；带令牌 `POST /api/v1/security/init` 成功返回恢复码且 `configured=true`；真实 Chromium 冒烟 **24/24 PASS**（`docs/operations/measurements/windows051-wine-live-2026-12-26.json`）；`digilegacy-cli.exe health`（带 `DIGILEGACY_VAULT_PASSWORD`）输出 `ok · schema 22 · 34 tables`；`digilegacy-mcp.exe` 对 `initialize` 返回 `digilegacy-mcp 0.0.51`。Wine 测试使用测试目录里的临时 `bcryptprimitives.dll` 兼容 shim，不随包分发。**构建备注**：本次为节省交叉编译时间，Windows 侧链接预编译的 MinGW-w64 OpenSSL 3.6.3 静态库并本地补 `libgcc`/`_vsnprintf` 兼容符号，均只在构建机 `/tmp` 生效，不进入仓库或产物；可执行文件仍只依赖系统 DLL。
- 仍明确未做：原生 Windows 10/11 双击、默认浏览器打开与 SmartScreen；商业代码签名；Android 真机安装。详见 `CHANGELOG.md` 0.0.51 与 `docs/operations/measurements/redesign-0.0.51-2026-12-26.json`。

## 验证记录（0.0.50，2026-12-26）

- 产物：`packages/digilegacy-0.0.50-windows-x86_64.zip`、`packages/digilegacy-0.0.50-android-arm64.apk`、`packages/digilegacy-0.0.50-linux-x86_64.tar.gz`；SHA-256 以各自 `.sha256` 为准。
- Android：versionCode 50 / versionName 0.0.50，minSdk 24 / targetSdk 34，仅 `arm64-v8a` 与 `INTERNET` 权限，v2/v3 签名通过；APK 内含真实 arm64 `libdigilegacy_server.so`（0.0.50，带 `security.init` 新路由）、`classes.dex`、Web 控制台（含首次设置保险库界面、manifest 与图标、platform-guides.json）。**未做真机/模拟器安装实测（环境无设备、无 `/dev/kvm`）**。
- Windows：0.0.50 PE32+ x86_64 `digilegacy-server.exe` / `cli.exe` / `mcp.exe` 重新交叉编译并打进便携 zip；解压后的 0.0.50 `server.exe` 在 Wine 8 中运行，`/api/v1/health` 返回 `version 0.0.50` / schema 22 / 34 表 / **68 契约**；首次设置：无令牌 `POST /api/v1/security/init` → `AUTH_REQUIRED`，带令牌成功返回恢复码且 `configured=true`；真实 Chromium 冒烟 **24/24 PASS**（`docs/operations/measurements/windows050-wine-live-2026-12-26.json`）；`digilegacy-cli.exe health`（带 `DIGILEGACY_VAULT_PASSWORD`）输出 `ok · schema 22 · 34 tables`；`digilegacy-mcp.exe` 对 `initialize` 返回 `digilegacy-mcp 0.0.50`。Wine 测试使用测试目录里的临时 `bcryptprimitives.dll` 兼容 shim，不随包分发。
- 仍明确未做：原生 Windows 10/11 双击、默认浏览器打开与 SmartScreen；商业代码签名；Android 真机安装。详见 `CHANGELOG.md` 0.0.50 与 `docs/operations/measurements/real-use-0.0.50-2026-12-26.json`。

## 验证记录（0.0.49，2026-12-26）

- 产物：`packages/digilegacy-0.0.49-windows-x86_64.zip`、`packages/digilegacy-0.0.49-android-arm64.apk`、`packages/digilegacy-0.0.49-linux-x86_64.tar.gz`；SHA-256 以各自 `.sha256` 为准。
- Android：versionCode 49 / versionName 0.0.49，minSdk 24 / targetSdk 34，仅 `arm64-v8a` 与 `INTERNET` 权限，v2/v3 签名通过；APK 内含真实 arm64 `libdigilegacy_server.so`（0.0.49）、`classes.dex`、Web 控制台与 `platform-guides.json`。`MainActivity` 新增 `onCreateWindow`，把资产页 `target="_blank"` 的官方平台链接交给系统浏览器打开；WebView 本机模式/服务器模式/家人链接逻辑不变。**仍未真机安装验证**（环境无设备/模拟器、无 `/dev/kvm`）。
- Windows：0.0.49 PE32+ x86_64 `digilegacy-server.exe` / `cli.exe` / `mcp.exe` 已重新交叉编译并打进便携 zip；解压后的 0.0.49 `server.exe` 在 Wine 8 中运行，`/api/v1/health` 返回 `version 0.0.49` / schema 22 / 34 表 / 67 契约，真实 Chromium 24/24 PASS（`docs/operations/measurements/windows049-wine-live-2026-12-26.json`），CLI `health` 为 `ok · schema 22 · 34 tables`，MCP `initialize` 返回 `digilegacy-mcp 0.0.49`；未做商业代码签名，原生 Windows 桌面双击/SmartScreen 仍需手动过一遍。
- 详见 `CHANGELOG.md` 0.0.49 与 `docs/operations/measurements/responsive-platform-0.0.49-2026-12-26.json`。

## 验证记录（0.0.48，2026-12-26，历史）

**Android APK**

- 产物：`packages/digilegacy-0.0.48-android-arm64.apk`（7.1 MB），SHA-256 `2c2b1d0e786aeb7a37e67920b23aa7083ae381754ba1867f6e7d3ab2c6e56653`（以同名 `.sha256` 为准）。
- `aapt2 dump badging`：`com.badhope.digilegacy`，versionCode 48 / versionName 0.0.48，minSdk 24，targetSdk 34，仅 `android.permission.INTERNET`，`native-code: arm64-v8a`。
- `apksigner verify`：v2、v3 签名均通过；签名证书 `CN=DigiLegacy Local Build, O=badhope, C=CN`，SHA-256 `bcf6886baed332177d08df69a310c4e1d511065ce56e9062c7403cc3c2aceb00`（本地签名，非商店正式签名）。
- APK 内含：`classes.dex`（35,100 字节）、`lib/arm64-v8a/libdigilegacy_server.so`（19 MB，ELF AArch64 PIE，interpreter `/system/bin/linker64`，仅依赖 `libdl.so/liblog.so/libm.so/libc.so`）、`assets/web/index.html` 及构建好的 JS/CSS chunk（含 `DigiLegacyAndroid` 桥的懒加载 `download` chunk）。
- 宿主侧验证：`download.test.ts` 3 条通过（base64 分块转换、优先 Android 桥、无桥回退 anchor），`npm run typecheck` / `npm run build` / `web-budget` 通过。
- **未验证：**当前 Linux 环境没有 Android 设备、模拟器或 `/dev/kvm`，因此尚未做真机安装、内嵌服务启动、WebView 下载保存与返回键实测；这些必须在真机上补一次验收。

**Windows 便携包**

- 产物：`packages/digilegacy-0.0.48-windows-x86_64.zip`（23 MB），SHA-256 见同名 `.sha256` 文件。
- 交叉编译产物（llvm-mingw，PE32+ x86_64）：`digilegacy-server.exe`（22 MB）、`digilegacy-cli.exe`（20 MB）、`digilegacy-mcp.exe`（19 MB）；`llvm-objdump -p` 显示只导入 Windows 系统 DLL（`kernel32/advapi32/bcrypt/crypt32/ncrypt/ntdll/secur32/USER32/USERENV/ws2_32` 与 `api-ms-win-crt-*`），无 `libgcc`/`libwinpthread` 等额外运行库。
- Wine 8.0.2 真实执行（不是 mock 服务）：解压后的 `bin/digilegacy-server.exe` 通过环境变量指向包内 `web/`，`/api/v1/health` 返回 `version 0.0.48`、`schemaVersion 22`、`tables 34`、`contracts 67`，`/` 返回控制台标题、`/procedures` 返回 200；真实 Chromium 冒烟 **24/24 PASS**（`docs/operations/measurements/windows-wine-live-0.0.48-2026-12-26.json`）；真实 2 分钟体检写库与导出流程通过（`docs/operations/measurements/windows-wine-quick-check-0.0.48-2026-12-26.json`）；`digilegacy-cli.exe health` 输出 `ok · schema 22 · 34 tables`；`digilegacy-mcp.exe` 对 JSON-RPC `initialize` 返回 serverInfo `digilegacy-mcp` / version `0.0.48`。
- PowerShell 7 语法检查通过；`Start-DigiLegacy.ps1` / `Stop-DigiLegacy.ps1` 的启动、健康轮询与 PID 停止逻辑用 Linux pwsh 7 + 同环境变量契约的 Linux 服务跑通。
- **未验证：**未在原生 Windows 10/11 桌面上双击 `Start-DigiLegacy.cmd`、未测试默认浏览器自动打开、SmartScreen/Defender 提示和系统休眠后的行为；可执行文件未做商业代码签名，公开分发时用户可能看到 SmartScreen 提示。

**测试用兼容层说明：**Wine 6/8 不提供 `bcryptprimitives.dll`（Windows 10+ 系统自带），Wine 实测时临时在解压目录放入一个仅转发 `ProcessPrng` 到 `advapi32!SystemFunction036` 的本地 shim DLL（不进入 zip/APK/仓库）并已删除；真实 Windows 使用系统自带 DLL，不需要该文件。
