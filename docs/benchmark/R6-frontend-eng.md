# R6 · 前端与工程化 · typeshare / specta / utoipa（代码生成，主参照）/ VueUse · Vue Router · reka-ui（前端与可访问性对照，只读）

> 状态：**实施中（第一批已落地）** · 2026-12-31 · 覆盖 C-21..C-22
> 说明：typeshare / specta / utoipa 行号以 2026-12-30 克隆的 `references/**` 为准；directus / hoppscotch / shadcn-vue / naive-ui / vueuse 未克隆（只读对照，按官方文档与公开资料核对：VueUse `usePreferredReducedMotion` 文档、Vue Router 导航守卫文档、SPA 可访问性指南）；我方行号为第一批改动后的 `tools/**`、`contracts/**`、`web/src/**`。

## 1. 参照机制

**typeshare（Rust → 多语言绑定）**

- 定位是把 Rust 定义当作跨语言单一来源，`typeshare` CLI 读源码目录、按目标语言写出绑定文件（`README.md:22,47`）。
- 写文件时只改内容变化的文件：`cli/src/writer.rs:56-80` `check_write_file` 内容相同就跳过并保留 mtime（「avoid writing the file to leave the mtime intact for tools which might use it to know when to rebuild」）。
- 生成前先解决「顺序与名字」：`core/src/topsort.rs` 按依赖拓扑排序类型保证输出可编译；`core/src/rename.rs` 处理目标语言关键字冲突；`core/src/reconcile.rs` 合并多文件解析出的同名类型。

**specta（Rust 类型 → 多目标导出：TS / JSON Schema / …）**

- `Types` / `TypeCollection` 收集 `#[derive(Type)]` 注册的类型，再由语言导出器输出：`specta-typescript/src/exporter.rs:70-71,172-207` 可配置文件 header 并 `export(&types, format)`；同目录 `jsdoc.rs` / `reserved_names.rs` / `map_keys.rs` 处理文档注释、保留字与键名映射。
- 同一份类型还能再导出 JSON Schema（`specta-jsonschema/src/lib.rs:1-19` 的 `JsonSchema::default().export(&types, Format)`），即**多消费面共用一个源**而不是各写一套。

**utoipa（Rust → OpenAPI 3.1）**

- `README.md:145-181`：`#[derive(ToSchema)]` 定义 schema，`#[utoipa::path(... responses(...))]` 给每个操作挂**响应**（含非 200 错误响应），`#[derive(OpenApi)]` 汇总到文档。
- `utoipa/src/openapi/security.rs:1-20,170`：`SecurityRequirement` 说明「哪些操作需要哪个鉴权方案、作用域是什么」，`SecurityScheme` 定义方案本身——**鉴权与错误响应是 OpenAPI 合同的一部分**，不是只写 200。

**Vue 3 生态（只读对照）**

- **VueUse `usePreferredReducedMotion`**（https://vueuse.org/core/usepreferredreducedmotion/）：把 `prefers-reduced-motion` 做成**响应式**值（内部监听 `matchMedia` 的 `change` 事件）；手写 `window.matchMedia(...).matches` 只读一次，系统设置变化不会更新。
- **Vue Router 导航守卫 + SPA 可访问性**（https://router.vuejs.org/guide/advanced/navigation-guards 、accessibility.build/guides/vue-accessibility）：客户端路由跳转没有整页加载，浏览器不会自动播报新标题，也不会重置焦点；SPA 要在 `router.afterEach` 里 `await nextTick()` 后更新 `document.title` 并 `main.focus()`（WCAG 2.4.2 Page Titled；atyantik 2026 同一结论：67.8% 读屏用户按标题导航）。
- **reka-ui / shadcn-vue 的 FocusScope 机制**（对话框内焦点约束与归还）：我方 `web/src/app/dialogFocus.ts` 已有 Escape、焦点环与归还实现，本轮只核对，不改。

## 2. 我方现状（本批之前）

- **C-21（`tools/generate.mjs` 528 行 + `contracts/**`）**：contracts JSON（commands / errors / tools / schemas / mocks）是单一事实源，生成 10 个消费物（web `ipc.ts`/`mock.ts`/`tools.ts`、`core/contracts/src/{generated,errors}.rs`、CLI/Server `generated.rs`、`apps/mcp/tools.generated.json`、`contracts/generated/tool-manifest.json`、`contracts/openapi.json`），`--check` 做漂移门禁，`tools/arch-check.mjs` 校验数量/引用存在性/生成的产物存在。但：
  - **56 条 `contracts/mocks.json` fixture 从未被校验是否满足各自命令的 output schema**；用 JSON Schema 子集校验器实测立刻发现 **4 条已过期**：`plan.get` 缺 `holder.email` / `trigger.lastCheckIn` / `trigger.nextCheckAt`（`plan.output.json` required）；`agent.approvals.decide` 缺 `runId` / `tool` / `createdAt`（`approval.output.json` required）；`agent.harness.status` 缺 `skills.builtin` 与必填的 `builtinMcp` 数组（6 条内置 MCP），且 `tools.{mcp,write,draft}` 还是旧数字（13/8/2，实际 20/3/2）；`skills.upsert` 缺 `builtin`（`skill.output.json` required）。
  - **OpenAPI 合同不完整**：每个操作只有 `200` 响应，且信封 `required` 只有 `success/code/message/data`（真实 `Envelope` 总是序列化 `details` 与 `traceId`）；**没有 `components.securitySchemes`，写命令必须带 `Authorization: Bearer <DIGILEGACY_API_TOKEN>` 这件事在 OpenAPI 里完全不可见**（`core/foundation/src/lib.rs:119-121` `Permission::requires_http_write_token` 只对 `write` 为真，`apps/server/src/main.rs:1589-1600` 在 dispatch 最前面就拒绝缺令牌的写命令）；21 个错误码（`contracts/errors.json` 的 `http`：400/401/403/404/409/413/423/429/500/501/502/503/504）映射的**错误响应一条也没声明**；操作上只有 `x-command/x-permission/x-requires-unlock/x-audit`，没有 CLI / Tool / MCP 入口的互链。
  - **版本号两处手改**：`Cargo.toml` 工作区版本与 `web/package.json` 版本号（都 0.0.63）没有门禁保证一致。
  - 评估：typeshare / specta / utoipa 都是「Rust 类型为源 → 生成绑定/文档」；我们是「JSON Schema 为源 → 生成 4 种语言」。**不把事实源迁回 Rust、不引入过程宏生成**；采纳它们「生成物要被消费面校验」「文档包含鉴权与错误」「只在变化时写文件」「版本/头信息一致」的机制。
- **C-22（`web/src/**`）**：
  - `web/src/app/router.ts` 给 15 条路由都写了 `meta.titleKey`，但全仓**没有任何地方读取它**，`document.title` 始终是 `index.html` 里的静态「DigiLegacy · 平台控制台」；`<html lang>` 已由 `platform/i18n.ts` 的 `applyDocumentLocale` 随 locale 更新（无缺口）。
  - 路由切换后 `AppShell.vue:162-167` 只做 `mobileOpen = false`，**不移动焦点**；跳转后焦点仍留在导航链接上（WCAG 2.4.3 / 读屏体验缺口）。
  - `web/src/app/AmbientBackdrop.vue:216` 与 `web/src/features/overview/handoffScene/HandoffScene.vue:112` 在 `onMounted` 里各读一次 `matchMedia("(prefers-reduced-motion: reduce)").matches` 存进 `let reduced`，**没有监听 `change`**：会话中把系统切到「减弱动态效果」，背景 canvas 与 WebGL 场景仍继续跑，直到刷新页面（纯 CSS 动画已由 `base.css:178` 等 `@media (prefers-reduced-motion: reduce)` 覆盖）。
  - 已达标、本轮核对后判 ALREADY 的项：skip-link + `#main[tabindex="-1"]`（`AppShell.vue:222,370`）、axe-core WCAG A/AA 闸门（`src/app/a11y.test.ts`）、对话框焦点约束/Escape/归还（`src/app/dialogFocus.ts` + `dialogFocus.test.ts`）、`<html lang>` 更新、路由级懒加载 + `defineAsyncComponent` 重面板 + `prefetchRoute` 预取（`AppShell.vue:106`）、`prefers-reduced-motion` CSS 基线、visibilitychange 暂停动画（两处均有）。

## 3. 差距与判定

| # | 差距 | 判定 | 两边依据 | 影响 / 下一步 |
|---|---|---|---|---|
| C-21a | 56 条 mocks fixture 不受任何 schema 约束，4 条已过期；OpenAPI 错误/鉴权缺失 | **ADOPT · 已实施（第一批）** | typeshare `cli/src/writer.rs:56-80`、specta `specta-jsonschema/src/lib.rs:1-19`、utoipa `README.md:145-181` + `openapi/security.rs:1-20,170` ↔ `tools/generate.mjs`、`tools/arch-check.mjs` | 新增 `tools/contract-check.mjs`：零依赖 JSON Schema 子集校验器（覆盖我们用到的 17 个关键字 + 同目录 `$ref`），逐条校验 `mocks.json` ↔ 命令 output schema、schema `$ref` 目标存在、object schema 的 `required` 键在 `properties` 中声明、每个 mock 对应已知命令；接入 `arch-check.mjs`（进而在 `verify.sh` 里）。修正 4 条过期 mock |
| C-21b | OpenAPI 只有 200、无鉴权方案、无错误响应、无跨入口互链 | **ADOPT · 已实施（第一批）** | utoipa `openapi/security.rs:1-20,170`、`README.md:164`（`responses(...)`）↔ `tools/generate.mjs:451-524`、`apps/server/src/main.rs:1589-1600` | 生成：`components.securitySchemes.bearerAuth`（http bearer）；`write` 操作加 `security:[{bearerAuth:[]}]`；200 信封 required 补 `details/traceId` 且 `success:{const:true}`、`code:{const:"OK"}`；`components.schemas.ErrorEnvelope`（`success:{const:false}`、`code` 枚举 20 个非 OK 错误码、`data:{type:"null"}`）；按 `command.errors[]` + `errors.json.http` 分组生成 4xx/5xx 响应，`write` 命令恒带 401（dispatch 在错误表之前先拒）；操作补 `x-cli` / `x-tool` / `x-mcp`；顶层 `tags` 列出全部 domain |
| C-21c | `Cargo.toml` 与 `web/package.json` 版本号无一致性门禁 | **ADOPT · 已实施（第一批）** | typeshare 保留头部/mtime 的「生成物身份」思路 | `arch-check.mjs` 增版本一致检查并记 note |
| C-21d | 引入 typeshare/specta/utoipa 过程宏，把类型源迁回 Rust | **NOT ADOPT（边界）** | 三仓均为 Rust 源 → 绑定；我方 `contracts/*.json` 同时喂 web/rust/mcp/openapi（4 种语言、10 个产物） | 不引入新工具链；TS 领域类型（`web/src/platform/types.ts` 1004 行手写）从 schema 生成留后续（§7.3） |
| C-22a | 路由 `meta.titleKey` 是死字段，`document.title` 不随路由/locale 变化 | **ADOPT · 已实施（第一批）** | Vue Router afterEach + WCAG 2.4.2（accessibility.build 指南）↔ `web/src/app/router.ts`、`main.ts` | 新增 `web/src/app/routeA11y.ts`：`installRouteA11y(router)` 在 `afterEach` 设 `document.title = "{t(titleKey)} · DigiLegacy"`，`watch(locale)` 重套；`main.ts` 安装；新增单测 |
| C-22b | 路由切换后焦点不移动 | **ADOPT · 已实施（第一批）** | Vue Router `afterEach` + `nextTick` → `main.focus()`（同上）↔ `AppShell.vue:162-167` | `routeA11y.ts` 在非首次导航的 `afterEach` 里 `await nextTick()`，焦点不在 `#main` 内时 `main.focus({ preventScroll: true })`；首次进入/带 hash 目标不动焦点 |
| C-22c | `prefers-reduced-motion` 只在挂载时读一次，系统中途切换不生效 | **ADOPT · 已实施（第一批）** | VueUse `usePreferredReducedMotion`（响应式 + change 监听）↔ `AmbientBackdrop.vue:216`、`HandoffScene.vue:112` | 新增 `web/src/shared/useReducedMotion.ts`（`prefersReducedMotion()` + `useReducedMotion()`：初始值 + `change` 监听 + 卸载移除 + SSR/无 matchMedia 兜底）；AmbientBackdrop 支持 reduce↔no-preference 双向（reduced 时 `cancelAnimationFrame` + `is-static`，恢复时补绑监听/`resize/paint/syncPlayback`）；HandoffScene 在切到 reduce 时 `renderer.stop()` + 静态回退图（切回不热重建 WebGL）；新增单测 |
| C-22d | skip-link、axe 闸门、对话框焦点管理、lang、懒加载、CSS reduced-motion | **ALREADY** | Vue Router / reka-ui FocusScope 对照 | 核对无缺口，不改 |

## 4. 机制设计（为什么这样做）

1. **schema-first 架构里的「编译期类型检查」等价物 = fixture 对 schema 的校验**：typeshare/specta/utoipa 靠 Rust 编译器保证绑定与类型一致；我们的消费物由生成器保证名字与枚举一致，但 `mocks.json` 是手写数据，字段缺失不会被任何人发现。`tools/contract-check.mjs` 用 ~150 行零依赖代码实现我们 schema 用到的全部关键字（`type/required/properties/additionalProperties/items/minItems/maxItems/enum/const/minLength/maxLength/pattern/minimum/maximum/$ref` + `type` 数组），把 mock 当「类型断言」来跑；挂在 `arch-check` 里，`verify.sh` 的 contracts 步骤自动覆盖。它只校验 mocks 与 schema 的**声明关系**（`$ref` 目标文件存在、object schema 的 `required` 键必须在 `properties` 里声明），不尝试完整 JSON Schema 实现。
2. **OpenAPI 是给外部消费者的合同，鉴权与错误必须写进去**（utoipa 的 `SecurityScheme` / `responses(...)`）：`write` 权限命令在 dispatch 入口就要求 Bearer 写令牌，所以 `write` 操作挂 `security:[{bearerAuth:[]}]` 并恒带 `401 AUTH_REQUIRED` 响应；其余操作 openness 明确（不写全局 security）。200 信封按真实 `Envelope` 序列化形状补全 required（`details`、`traceId` 恒在），`success/code` 用 `const` 固定；错误统一 `ErrorEnvelope`（`data:null`），按 `command.errors[]` 的 HTTP 状态分组，避免每个操作抄 21 条错误码。`x-cli`/`x-tool`/`x-mcp` 把「同一命令在四个入口的名字」写进合同，方便外部 Agent 与文档交叉引用。`tags` 按 domain 列出，替代每个操作自造 tag。
3. **版本号是一份身份**：`Cargo.toml` 工作区版本已进入 OpenAPI `info.version` 与 `SERVER_VERSION`，`web/package.json` 却手改；`arch-check` 加一条相等断言即可在 verify 前拦截漂移。
4. **路由标题与焦点是 SPA 自己必须做的两件事**（vue-router 没有内置）：`installRouteA11y(router)` 在 `afterEach` 里先设标题（`t(titleKey) · DigiLegacy`；`titleKey` 缺失时退回 `DigiLegacy`），`watch(locale)` 让切换语言后标题也跟着变。焦点：**首次导航不抢焦点**（用户是直接打开链接，焦点本来在地址栏/页面开头）；之后的导航 `await nextTick()` 后如果焦点不在 `#main` 内部（例如页内对话框正拿着焦点）且目标不是 `#hash` 锚点，就把焦点移到 `#main`（`preventScroll: true`，滚动由 `scrollBehavior: () => ({ top: 0 })` 负责）。不引入 announcer live region——标题变化 + 焦点落主区已足够，常驻 live region 会重复播报。
5. **`useReducedMotion` 学 VueUse 的响应式包装**：`prefersReducedMotion()` 读初值（无 `matchMedia` 的环境返回 false），`useReducedMotion()` 在 `onMounted` 绑定 `MediaQueryList` 的 `change` 事件、`onBeforeUnmount` 移除，返回 `Ref<boolean>`。AmbientBackdrop 把它作为唯一 `reduced` 真相源：挂载时若已 reduce 只画静态帧并停止；之后 `watch(reducedMotion)` 处理双向切换——转 reduce 立刻 `cancelAnimationFrame` + 加 `is-static`（监听保持绑定，回调内部本就 `if (reduced) return`），转回 no-preference 时补齐监听/ResizeObserver、`resize()`/`paint()`/`syncPlayback()` 续跑。HandoffScene 在切到 reduce 时 `renderer.stop()` 并置 `fallback = true` 显示静态 WebP 回退图，切回不再热重建 WebGL 上下文（会话中途重启 GPU 渲染器风险大于收益，记录在 §6）。

## 5. 改动清单（第一批，已落地）

- `tools/contract-check.mjs`（新）：零依赖校验器 `validateSchema` / `checkRefs` / `checkMocks`；CLI 输出 `contract check: … mocks …`；任何失败打印 `path: reason` 并以非零退出。
- `tools/arch-check.mjs`：spawn `tools/contract-check.mjs` 并纳入失败判定；新增 `Cargo.toml` 与 `web/package.json` 版本一致检查；notes 增加 mock 校验数与版本一致。
- `contracts/mocks.json`：修 4 条过期 fixture（`plan.get` 补 `holder.email` + `trigger.lastCheckIn`/`nextCheckAt`；`agent.approvals.decide` 补 `runId`/`tool`/`objectKey`/`diff`/`reason`（对齐 `agent.approvals.list` 的 `apr_demo_01`）；`agent.harness.status` 补 `skills.builtin:0` + `builtinMcp` 6 条（与 `core/application/src/builtin_mcp.rs` 一致）+ 修正 `tools` 计数为 23/20/3/2；`skills.upsert` 补 `builtin:false`）。
- `tools/generate.mjs`：OpenAPI 生成增强（见 §4.2）→ 重生成 `contracts/openapi.json`；其余产物不变，计数仍 79 命令 / 23 工具 / 102 schema / 21 错误码。
- `web/src/app/routeA11y.ts`（新）、`web/src/main.ts` 安装、`web/src/app/routeA11y.test.ts`（新）。
- `web/src/shared/useReducedMotion.ts`（新）、`web/src/shared/useReducedMotion.test.ts`（新）、`web/src/app/AmbientBackdrop.vue`、`web/src/features/overview/handoffScene/HandoffScene.vue` 接入。
- 文档：本文件、`docs/plan/10-对标学习计划.md` §8/§9、`docs/plan/06-项目管理与缺口登记.md` §33、`CHANGELOG.md` / `docs/zh-CN/CHANGELOG.md`、`tools/bench/budgets.json`（若超预算需记 `_note`）。

## 6. 不学什么

1. **不引入 typeshare / specta / utoipa 或任何过程宏生成器**：它们要求「Rust 类型是源」；我方事实源是 `contracts/*.json`（同一份喂 web 的 TS、Rust 生成表、MCP manifest、OpenAPI），换成 Rust-first 会把 Web/MCP 推回「从 Rust 反推 schema」。C-21 只学「消费面必须被校验」与「文档写全鉴权/错误」。
2. **不从 JSON Schema 生成完整的 `web/src/platform/types.ts`**：1004 行手写类型带领域注释与联合类型，生成器需处理 `oneOf/discriminated union/optional/nullable` 映射与命名策略，改动面大且收益在本批不可验证；记为 §7.3 遗留。
3. **不加入 VueUse / Pinia / naive-ui / reka-ui / shadcn-vue 依赖**：`web/package.json` 运行时依赖只有 `vue` 与 `vue-router`，JS gzip 预算 248 KB 极紧；只学机制手写 ~60 行的 `useReducedMotion`，不引整个库。**（R8 口径更新：按用户「能找到库替代的直接替代，不要手写」的新指令，已改为直接依赖 `@vueuse/core` 的 `usePreferredReducedMotion` 与 `focus-trap`，原手写实现只留薄封装；预算同步上调，见 `docs/benchmark/R8-full-audit.md`。）**
4. **不做路由切换的 announcer 实时区域、页面过渡动画、全局 `<Suspense>`**：标题 + 焦点已满足 WCAG 2.4.2/SPA 读屏惯例；常驻 live region 会重复播报，过渡动画在 reduced-motion 下反而要关掉。
5. **HandoffScene 从 reduced 切回 no-preference 时不热重建 WebGL**：会话中途重新初始化 GPU 上下文风险大，保留静态回退图到下次进入页面；AmbientBackdrop（2D canvas）则是双向热切换。
6. **不把 `mocks.json` 补到 79/79**：还差 23 条（写命令与敏感命令），fixture 的价值在 Web demo mock 的只读路径；缺的由校验器标「未覆盖」而不是硬编敏感假数据；记 §7.3。

## 7. 实施记录（2026-12-31，第一批）

### 7.1 已落地

- **C-21a 契约夹具校验**：新增 `tools/contract-check.mjs`（零依赖，约 290 行）：`validate()` 覆盖 schema 实际用到的关键字（`type`/`type[]`、`required`、`properties`、`additionalProperties`（false 或 schema）、`items`、`minItems`/`maxItems`、`enum`、`const`、`minLength`/`maxLength`、`pattern`、`minimum`/`maximum`、同目录 `$ref`），忽略 `$schema`/`title`/`description`/`default`/`format`；另做静态体检（`$ref` 目标存在、object schema 的 `required` 必须在 `properties` 声明、`pattern` 可编译、min≤max、enum 非空）；逐条校验 `mocks.json` 对应命令 output schema，未知命令 mock 报错，列出覆盖数。**反向验证**：临时删 `skills.upsert.builtin`、把 `trigger.stage` 改成 9、加未知字段 `extra`，分别报「missing required property」「9 > maximum 4」「unexpected property (additionalProperties: false)」并退出 1。
- **C-21a fixture 修正**：`contracts/mocks.json` 修 4 条过期数据——`plan.get` 补 `holder.email`、`trigger.lastCheckIn`、`trigger.nextCheckAt`；`agent.approvals.decide` 补齐 `runId`/`tool`/`objectKey`/`diff`/`reason`/`createdAt`（与 `agent.approvals.list` 的 `apr_demo_01` 对齐）；`agent.harness.status` 补 `skills.builtin` 与 `builtinMcp` 6 条（照 `core/application/src/builtin_mcp.rs` 的 `BUILTIN_MCP` 原文）并把 `tools` 计数改成真实 `23/20/3/2`（`harness.rs:135-145`：`mcp = tool.mcp`、`write = permission=="write"`、`draft = permission=="draft"`；tools.json 统计 23 工具、20 MCP、write 3、draft 2）；`skills.upsert` 补 `builtin:false`。`node tools/generate.mjs` 重生成 `web/src/platform/generated/mock.ts`；契约计数不变 **79 命令 / 23 工具 / 102 schema / 21 错误码**。
- **C-21b OpenAPI 合同**（`tools/generate.mjs` → `contracts/openapi.json`）：
  - `components.securitySchemes.bearerAuth = {type:"http", scheme:"bearer", description: DIGILEGACY_API_TOKEN…}`；`permission === "write"` 操作加 `security:[{bearerAuth:[]}]`（79 个操作中 38 个 write，全部带；read/draft 39 个保持开放且不写 `security`）。
  - 200 信封 `required` 补全为 `success/code/message/data/details/traceId`，`success:{const:true}`、`code:{const:"OK"}`。
  - 新增 `components.schemas.ErrorEnvelope`（`additionalProperties:false`、`success:{const:false}`、`code` 枚举 20 个非 OK 错误码、`data:{type:"null"}`、`details:{type:["object","null"]}`、`traceId`）；每个操作按 `command.errors[]` 经 `errors.json.http` 分组成 4xx/5xx 响应统一 `$ref ErrorEnvelope`（如 `plan.get` → 423「unlock the vault first」/ 500 / 503；`agent.approvals.decide` → 400/401「send Authorization: Bearer <DIGILEGACY_API_TOKEN>」/404/409/500）；所有 write 操作强制含 401（`main.rs` dispatch 入口先于错误码表拒绝缺/错写令牌，E2E 实测 401 `AUTH_REQUIRED`）。
  - 每个操作补 `x-cli`（`transports.cli`）、`x-tool`（`human_equivalent` 反查 tools.json，23 条）、`x-mcp`（tool.mcp，20 条 true）、`x-agent`（`transports.agent`）；顶层 `tags` 为 13 个 domain（按命令首次出现顺序：assets, app, audit, plan, policy, trigger, deliver, agent, security, connections, diagnostics, jobs, drill）。
- **C-21c 门禁接入**：`tools/arch-check.mjs` spawn `tools/contract-check.mjs`（失败则 fail，并输出 `schemas validated: 102 (26 $ref resolved)`、`mock fixtures: 56/79 commands covered, 56/56 conform to output schemas` 两条 note）；新增 `Cargo.toml` 工作区版本 == `web/package.json` 版本断言（`version lock: Cargo.toml == web/package.json (0.0.63)`）。`node tools/arch-check.mjs` OK：12 members、9 core + 3 app、79/23/102/21、legacy 8、generated artifacts 10、version lock 0.0.63。
- **C-22a/22b 路由标题与焦点**：新增 `web/src/app/routeA11y.ts`（`routeTitle(titleKey)` → `"{t(key)} · DigiLegacy"`，缺 key 退回 `DigiLegacy`；`applyRouteTitle`；`installRouteA11y(router)` 在 `router.afterEach` 设 `document.title`，**首次导航**（`navigations <= 1`）或带 `to.hash` 的导航不动焦点，其余 `await nextTick()` 后若 `#main` 不存在或 `document.activeElement` 已在 `#main` 内则不抢焦点，否则 `main.focus({preventScroll:true})`；`watch(locale)` 让切语言后标题即时跟着变；返回 dispose 函数）；`web/src/platform/i18n.ts` 导出 `locale`；`web/src/main.ts` 在 `.use(router)` 之前调用 `installRouteA11y(router)`。新增 `web/src/app/routeA11y.test.ts` 4 个单测（标题格式化 zh/en/缺省；首跳设标题 + locale 切换；首次导航不抢焦点、第二次导航焦点落 `#main` 且 `focus({preventScroll:true})`；焦点在 main 内或带 hash 时不抢）——4 pass。
- **C-22c 响应式 reduced-motion**：新增 `web/src/shared/useReducedMotion.ts`（`prefersReducedMotion()` 初值；`useReducedMotion()` 返回 `readonly Ref<boolean>`，`onMounted` 取 `matchMedia("(prefers-reduced-motion: reduce)")` 并 `addEventListener("change")`，`onBeforeUnmount` 移除；无 `matchMedia` 环境恒 false）。`AmbientBackdrop.vue`：`reduced` 只来自 `reducedMotion`；抽出 `bindLive()`（幂等绑定 resize/pointermove/pointerleave/visibilitychange/ResizeObserver）与 `applyReduced(next)`（转 reduce：`running=false` + `cancelAnimationFrame` + `is-static`；转 no-preference：移除 `is-static`、`bindLive()`、`resize()`、`paint()`、`syncPlayback()` 续跑）；根元素 `:data-ambient="reducedMotion ? 'static' : 'live'"` 作可观测状态。`HandoffScene.vue`：`reduced` 初值取 `reducedMotion.value`；`watch(reducedMotion)` 转 reduce 时 `renderer?.stop()` + `fallback=true` + `ready=false` 显示静态回退图；初始化 `await renderer.init()` 后若已 reduce 则销毁 renderer 并切回退；`onReady` 在 reduce 下不再抢 ready。新增 `web/src/shared/useReducedMotion.test.ts` 3 个单测（无 matchMedia → false；初始 reduce → reduce；change 双向更新 + 卸载后监听归零）——3 pass。
- **顺手修复（截图发现）**：`OverviewView.vue` 首跑欢迎卡 `.demo-panel.is-welcome` 原三列 `132px minmax(0,1fr) auto` 在 1440 宽屏被第 3 列 `auto`（5 个操作的 max-content）把文案列挤成 0 宽（`no-preference` 与 `reduce` 都复现，非 R6 改动引入）。改为两列 `132px minmax(0,1fr)` + `.demo-actions { grid-column: 2 }` 换行排在文案下方（`≤1180px` 单列断点恢复 `grid-column:auto`）。
- **预算**：`npm run build` 后实测 JS gzip **247.76** / 248（entry 166 内、route renderer 26.62/47、新增 `useReducedMotion` 共享块 0.48 KB）、CSS gzip **52.02**（R6 CSS 增量 0.03 KB）→ `tools/bench/budgets.json` 调 `totalCssGzipKb 52→53`、`totalGzipKb 300→301`（JS 上限 248 不变），`_note` 追加 R6 说明；`node tools/bench/web-budget.mjs` OK（总 299.78/301）。

### 7.2 测试与验证

| 项 | 命令 / 方式 | 结果 |
|---|---|---|
| 夹具 + schema 校验 | `node tools/contract-check.mjs` | OK：102 schemas（26 `$ref`）、56/79 覆盖、56/56 符合；反向用例 3/3 抓出 |
| 架构门禁 | `node tools/arch-check.mjs` | OK：79 命令 / 23 工具 / 102 schema / 21 错误码；mock 夹具 56/56；version lock 0.0.63 |
| 漂移检查 | `node tools/generate.mjs --check` | OK：`contract check: 79 commands, 23 tools, 102 schemas, 21 error codes` |
| 类型检查 | `cd web && npx vue-tsc --noEmit` | 干净 |
| Web 单测 | `npx vitest run src/app/routeA11y.test.ts src/shared/useReducedMotion.test.ts` | 2 文件 7/7 pass |
| 既有 a11y / 路由测试 | `npx vitest run src/app/a11y.test.ts src/app/router.test.ts` | 2 文件 11/11 pass（axe WCAG AA 7 + 路由 4） |
| 构建 + 预算 | `cd web && npm run build` → `node tools/bench/web-budget.mjs` | OK：JS 247.76/248、CSS 52.02/53、总 299.78/301 |
| 端到端 `/tmp/dg_r6_check.py` | 契约/OpenAPI/HTTP 16 项 + Chromium 桌面 1440×960 与移动 390×844 各 12 项（初始标题、首跳不抢焦点、ambient 初始 live、运行时 reduce → `data-ambient=static` + canvas `.is-static` + HandoffScene `data-webgl=fallback`、切回 no-preference → ambient 恢复 live、导航按钮聚焦后激活 → 标题更新 + `activeElement.id==main`、切语言标题刷新、无横向溢出、无 console 错；`/api/v1/overview` 200 信封六键、write 路由无令牌/错令牌 → 401 `AUTH_REQUIRED` 信封 `data:null`） | **40/40 PASS**，截图 `/tmp/dg-r6-shots/`（`r6-01-desktop-overview-reduced.png`、`r6-01-desktop-assets.png`、`r6-02-mobile-overview-reduced.png`、`r6-02-mobile-assets.png`），已逐张查看确认 |

### 7.3 仍未做（后续）

- TS 领域类型（`web/src/platform/types.ts`）从 schema 生成：需要 union/`oneOf`/optional 映射，不在第一批。
- `mocks.json` 仍差 23 个命令（写命令与敏感命令）未覆盖，校验器如实显示 56/79；不硬编敏感假数据。
- HandoffScene 从 reduced 切回 no-preference 不热重建 WebGL（静态回退保持到下次进页）；如需要可加「点击重新启用动态效果」。
- OpenAPI 文档没有 HTTP 端点对外提供（只作仓内产物），也未接 Swagger/Redoc 页面。
- directus / hoppscotch / shadcn-vue / naive-ui 未克隆逐行对照，本轮只按 VueUse / Vue Router / SPA 可访问性公开资料核对机制。
- 全量 `npm test`（vitest 全部文件）与 `./tools/verify.sh` 全量仍未跑；本轮只跑了新增 + 受影响的 4 个测试文件。

