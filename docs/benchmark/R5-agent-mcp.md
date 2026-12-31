# R5 · Agent / MCP / 本地模型 · rust-sdk（rmcp，主参照）/ ollama · llama.cpp（对照）

> 状态：**实施中（第一批已落地）** · 2026-12-31 · 覆盖 C-19..C-20
> 说明：rmcp 行号以 2026-12-30 克隆的 `references/rust-sdk/**` 为准；ollama / llama.cpp 未克隆，按官方文档核对（`ollama/ollama/docs/api.md`、`docs.ollama.com/openai-compatibility`、`llama.cpp/tools/server/README.md`）；我方行号为第一批改动后的 `apps/mcp/**`、`apps/server/src/local_models.rs`、`core/integrations/src/lib.rs`。

## 1. 参照机制

**rust-sdk / rmcp（MCP 2026-07-28 规范实现）**

- **版本表与协商**：`crates/rmcp/src/model.rs:169-176` 列出 5 个协议版本 `2024-11-05 / 2025-03-26 / 2025-06-18 / 2025-11-25 / 2026-07-28`，`LATEST=2026-07-28`（`:176`），`LATEST_WITH_INITIALIZE=2025-11-25`（`:201`），`has_initialize()`（`:230`）判断该版本还能不能走 `initialize` 握手（`< 2026-07-28`）。协商在 `service/server.rs:530` `negotiate_protocol_version`：客户端请求的版本服务端支持（且 `has_initialize`）→ **原样回显**；否则**回退**到 `LATEST_WITH_INITIALIZE` 一类的「仍可握手的最高版本」；服务端没有任何可握手版本时才报 `-32022`（`model.rs:705` `unsupported_protocol_version`，data 带 `requested` 与 `supported`）。
- **结果按协议版本整形**：`handler/server.rs:81` `shape_result_for_protocol_version`——对 `>= 2026-07-28` 的对端：每个结果补 `resultType`（`complete / input_required / task`，`model.rs` `ResultType`），可缓存结果补缓存提示 `ttlMs`（非负毫秒）+ `cacheScope`（`"public" | "private"`，`model.rs:1922` `CacheScope`），`fill_missing_cache_hints`（`model.rs:5421`）只作用于 `tools/list`、`resources/list`、`prompts/list`、`read_resource` 等列表/读取类结果，默认 `ttlMs=0, cacheScope=private`；对旧版对端则**剥离**这些字段（`strip_result_type_for_legacy_peer` / `strip_cache_hints_for_legacy_peer`）并丢弃非对象根的 `structuredContent`（`model.rs:5367` `strip_non_object_output_for_legacy_peer`，SEP-2106）。
- **内联生命周期（SEP-2575）**：`model/meta.rs:368-405` 定义请求 `_meta` 的保留键 `io.modelcontextprotocol/protocolVersion`、`clientInfo`、`clientCapabilities`、`logLevel`；`missing_required_keys`（`meta.rs:521`）在 2026-07-28 下要求 `protocolVersion` + `clientCapabilities` 两个键必填。`handler/server.rs:122` `validate_request_meta`：请求 `_meta` 里的版本不在支持列表 → `-32022`（data `requested/supported`）；`is_discover`、未握手会话、或请求 `_meta` 声明 `>= 2026-07-28` 时，缺必填键 → `-32602` `request _meta is missing or has malformed required fields: …`。
- **`server/discover`**：`model.rs:1510` `DiscoverRequestMethod = "server/discover"`，空参数；返回 `DiscoverResult`（`model.rs:1545-1563`）：`resultType`、`supportedVersions`、`capabilities`、`instructions?`、`ttlMs`、`cacheScope`、`_meta` 里带 `io.modelcontextprotocol/serverInfo`（`model.rs:1565-1576`）；`DiscoverResult::from_server_info`（`model.rs:1608`）默认 `ttlMs=0, cacheScope="private"`。
- **工具描述与结果**：`model/tool.rs:14-90` `Tool { name, title, description, inputSchema, outputSchema?, annotations?, icons?, _meta? }`，`ToolAnnotations` 含 `readOnlyHint / destructiveHint / idempotentHint / openWorldHint`；`CallToolResult`（`model.rs:4255` 起）含 `content[]`、`structuredContent?`（与 `outputSchema` 对应的结构化对象）、`isError?`。
- **错误分层**：未知工具是 **JSON-RPC 错误** `-32602 "tool not found"`（`handler/server/router/tool.rs:566,571`）；工具参数反序列化失败/业务失败则是 **`CallToolResult` 且 `isError: true`**（`router/tool.rs:144-156`）；未声明 `resources` 能力时 `resources/list` 走默认 `method not found`（`-32601`）；通知（无 `id`）从不应答。
- **分页**：列表结果统一 `{ resultType?, _meta?, nextCursor?, ttlMs?, cacheScope?, items }`（`model.rs:1990-2035` 一带），游标由服务端定义、客户端原样回传。

**ollama（本地模型服务 API）**

- 原生 `GET /api/tags`（`docs/api.md`）：`{"models":[{"name","model","modified_at","size","digest","details":{"family","families","parameter_size","quantization_level","format"}}]}`——比 OpenAI 兼容层的 `/v1/models` 多出**参数量/量化/家族/体积**，且不要求 `data[].id` 形状。
- 原生 `GET /api/version` → `{"version":"x.y.z"}`，可用来在界面上标注服务版本。
- OpenAI 兼容层（`docs.ollama.com/openai-compatibility`）：`GET /v1/models` 返回标准 `{"object":"list","data":[{"id":"…","object":"model","created":…,"owned_by":"library"}]}`，但与原生接口相比丢失模型细节；旧版 Ollama 或不开放 `/v1` 的部署下原生接口更可靠。

**llama.cpp `llama-server`（本地模型服务 API）**

- `GET /v1/models` 是 OpenAI 兼容模型列表；但启动 `--api-key` 后 `/v1/*` 需要 `Authorization: Bearer …`，裸探 `/v1/models` 会拿到 401/403。
- `GET /health`（`/v1/health` 同）：**加载中返回 HTTP 503** `{"error":{"code":503,"message":"Loading model","type":"unavailable_error"}}`，**就绪返回 200** `{"status":"ok"}`；该端点不校验 API Key（`tools/server/README.md`）。即「进程在线但模型还没加载完」与「根本没启动」是两种状态。

## 2. 我方现状（本批之前）

- **C-19**（`apps/mcp/src/main.rs`，147 行）：stdin 逐行 JSON-RPC、stdout 回写；`TOOLS_JSON = include_str!("../tools.generated.json")` 由 `tools/generate.mjs` 生成（20 个工具：`assets.discover … connections.list`，每项 `{name,title,description,inputSchema,annotations:{readOnlyHint,destructiveHint,idempotentHint},_meta:{"digilegacy/command"}}`，**无 `outputSchema`、无 `openWorldHint`**）。
  - `initialize` 恒回 `protocolVersion: "2025-06-18"`、`capabilities:{tools:{}}`、`serverInfo`；`ping`→`{}`；`tools/list` 一次全量返回、无分页/无 `nextCursor`；`tools/call` 找不到工具时回 `isError:true` 的文本「未知工具：…」；成功时只回 `content:[{type:"text",text}]` + `isError:false`，**无 `structuredContent`**。
  - `notifications/initialized` 之外**没有任何通知处理**：无 `id` 的通知（如 `notifications/cancelled`）会落到 `_ => error_response(Value::Null, -32601, "method not found")` 并写出一行应答，**违反「通知不得应答」**；非对象/数组/缺 `jsonrpc`/缺 `method` 的请求没有 `-32600` 特判。
  - `resources/list` 硬编码回 `{resources:[]}`，但 `initialize` 的 `capabilities` 里从未声明 `resources`（能力与行为不一致）。
  - 没有 2026-07-28 的任何内容：无内联 `_meta` 校验、无 `resultType`、无缓存提示、无 `server/discover`。
  - `apps/mcp` 没有任何单元测试（`cargo test -p digilegacy-mcp` 跑 0 个）。
- **C-20**（`apps/server/src/local_models.rs`）：`LOCAL_SERVICES = [("ollama","Ollama",11434), ("lm-studio","LM Studio",1234), ("llama-cpp","llama.cpp",8080), ("vllm","vLLM",8000)]`；`probe_local_service` 对所有服务**只做一件事**：`reqwest::blocking`（1200ms 超时、`no_proxy()`）GET `http://127.0.0.1:{port}/v1/models`，要求 2xx 且 JSON 且取 `data[].id`，否则整条服务判定为「不存在」。表现为：
  - Ollama：只拿到 `id` 列表，**丢失 `parameter_size` / `quantization_level` / `family` / 体积**与 `/api/version`；不开放 `/v1` 的部署直接漏检。
  - llama.cpp：**加载模型时 `/v1/models` 失败 → 整条服务消失**（用户看到「没有发现本机模型服务」）；带 `--api-key` 的 llama-server 因 401/403 也整条消失，且无法区分「没启动 / 加载中 / 要 Key」。
  - 请求未禁用重定向（reqwest 默认跟随），本机服务返回 302 时可能被带到其他地址；响应体无上限检查。
- **OpenAI 兼容边界**（`core/integrations/src/lib.rs:363-372` `llm_models_url`）：`endpoint` 以 `/v1` 结尾→加 `/models`；以 `/models` 结尾→原样；否则→去尾斜杠后加 `/models`。尾斜杠 `…/v1/` 会拼出 `…/v1//models`；粘贴完整 `…/v1/chat/completions` 会拼出 `…/v1/chat/completions/models`（404）。

## 3. 差距与判定

| # | 差距 | 判定 | 两边依据 | 影响 / 下一步 |
|---|---|---|---|---|
| C-19a | `initialize` 版本写死 2025-06-18，不按客户端请求协商 | **ADOPT · 已实施（第一批）** | rmcp `model.rs:169-201,230`、`service/server.rs:530` | 支持 5 个版本；请求版本可握手则回显，否则回退 `2025-11-25`；补 `instructions`；`params.protocolVersion` 缺失/非字符串 → `-32602` |
| C-19b | 通知会被应答；非对象/缺字段请求无 `-32600`；`resources/list` 声明不符 | **ADOPT · 已实施（第一批）** | rmcp `handler/server.rs:60-66`（未声明能力走 method not found）；JSON-RPC 2.0 规则 | 无 `id` → 一律静默丢弃（`initialized`/`cancelled`/未知通知）；数组、非对象、`jsonrpc != "2.0"`、`method` 非字符串 → `-32600`；删除 `resources/list` 捷径 → `-32601` |
| C-19c | `tools/list` 一次 20 个、无分页 | **ADOPT · 已实施（第一批）** | rmcp `model.rs:1990-2035`（`nextCursor`） | 每页 10 个；`params.cursor` 十进制偏移；`nextCursor` 仅非末页出现；非法/越界游标 → `-32602` |
| C-19d | 工具清单无 `outputSchema` / `openWorldHint`；调用结果无 `structuredContent` | **ADOPT · 已实施（第一批）** | rmcp `model/tool.rs:14-90`、`model.rs:4255` `CallToolResult` | `tools/generate.mjs` 给 20 个工具写 `outputSchema`（根 `type:"object"`，其余跳过）与 `annotations.openWorldHint=false`；成功结果同时带 `structuredContent`（对象）与 pretty text；非对象数据才省略 |
| C-19e | 未知工具回 `isError` 结果而非 JSON-RPC 错误；参数非对象未拒绝 | **ADOPT · 已实施（第一批）** | rmcp `router/tool.rs:566`（-32602 `tool not found`）、`router/tool.rs:144-156`（反序列化/业务失败才 isError） | 未知工具 → `-32602`（data `{tool}`）；`arguments` 非对象 → `-32602`；业务错误/`INVALID_ARGS`/数据层不可用仍 `isError:true` + `{code,message}` |
| C-19f | 无 2026-07-28 内联生命周期、结果整形、`server/discover` | **ADOPT · 已实施（第一批）** | rmcp `model/meta.rs:368-405,521`、`handler/server.rs:81,122`、`model.rs:1510-1640` | 非 `initialize` 请求：`_meta` 版本不在支持列表 → `-32022`（data `requested/supported`）；`server/discover` 或 `_meta` 声明 `>= 2026-07-28` 时缺 `protocolVersion`/`clientCapabilities` → `-32602`；声明 `>= 2026-07-28` 的请求结果补 `resultType:"complete"`，`tools/list` 补 `ttlMs:60000, cacheScope:"private"`；新增 `server/discover`（`supportedVersions/capabilities/instructions/ttlMs/cacheScope/_meta.serverInfo`）；旧版对端结果**不加**这些字段 |
| C-19g | `apps/mcp` 无单测 | **ADOPT · 已实施（第一批）** | 我方 `tools/verify.sh` `cargo test --workspace` | 重构 `Server::handle_line(&str) -> Option<Value>`；新增 `#[cfg(test)] mod tests` 覆盖协商/通知/错误码/分页/结构化/2026-07-28/未知工具/真实只读调用 |
| C-20a | 本地模型探测只认 `/v1/models`，Ollama 丢细节、llama.cpp 加载中/要 Key 整条消失 | **ADOPT · 已实施（第一批）** | ollama `api.md` `/api/tags`+`/api/version`；llama.cpp `README.md` `/health` 503/200、`--api-key` | `probe_local_service`：Ollama 先原生 `/api/tags`（模型名 + `modelDetails{id,parameterSize,quantization,family,sizeBytes}`）+ `/api/version`，失败再 `/v1/models`；其余先 `/v1/models`（401/403 → `status:"auth_required"`），失败再 `/health`（200 → ready 空列表；503 含 Loading → `status:"loading"`）；新增字段 `probe: ollama-tags|openai-models|health`、`status: ready|loading|auth_required`、`version?`、`modelDetails?`，旧字段 `id/name/port/baseUrl/models` 全保留 |
| C-20b | 本机探测跟随重定向、响应体无上限 | **ADOPT · 已实施（第一批）** | reqwest 默认 10 跳；本机服务被替换/劫持时的 SSRF 边界 | 探测客户端 `redirect(Policy::none())`；响应体超过 512 KiB 直接判失败 |
| C-20c | `llm_models_url` 不处理 `/v1/` 尾斜杠与完整 `/v1/chat/completions` 地址 | **ADOPT · 已实施（第一批）** | 我方 `core/integrations/src/lib.rs:363-372` | 去尾斜杠后：以 `/v1` 结尾→`{base}/models`；以 `/models` 结尾→原样；以 `/chat/completions` 或 `/completions` 结尾→截到 `/v1` 再 `/models`；否则 `{base}/models` |
| C-20d | Web 本机服务卡片不显示加载中/需要 Key/版本 | **ADOPT · 已实施（第一批）** | `web/src/features/settings/LocalModelsPanel.vue` | `LocalModelService` 增可选 `probe/status/version/modelDetails`；卡片标题显示 `v{version}`；`loading` / `auth_required` 用既有 `.local-service-empty` 样式给明确提示；不新增 CSS |
| — | MCP Streamable HTTP 会话、路由头、OAuth、sampling/elicitation、tasks、订阅 | **NOT ADOPT（边界）** | rmcp `transport/**`、`service/**` | 我方 MCP 是 stdio-only 本地子进程，见 §6 |

## 4. 机制设计（为什么这样做）

1. **版本协商要「能握手才回显，否则退到还能握手的最高版」**：现代客户端可能直接报 2026-07-28 或更新的日期；`initialize` 只对 `< 2026-07-28` 的版本有意义，所以回显仅在 4 个可握手版本内命中，否则回退 `2025-11-25`（rmcp `negotiate_protocol_version` 的语义），而不是把不支持的版本号原样回给客户端让它误以为能用新特性。
2. **通知永不应答、坏请求显式 `-32600`**：stdio 上每一行都是独立消息，客户端可能并发发通知（`initialized`、`cancelled`）与请求；回一行 `id:null` 的 `-32601` 会被客户端当成无法归属的响应。解不出来 → `-32700`；解出来不是单个带 `jsonrpc:"2.0"` 与字符串 `method` 的对象 → `-32600`。
3. **能力与行为一致**：`capabilities` 只声明 `tools`，就只答 `initialize / ping / tools/list / tools/call / server/discover`；删掉 `resources/list` 的假空列表，未声明的方法统一 `-32601`。
4. **结构化输出对 AI 客户端最有用**：每个 MCP 工具背后都是一条 `contracts/commands.json` 里的命令，输出 schema 本来就在 `contracts/schemas/*.output.json` 且 20 个全是 `type:"object"`——直接写进工具清单的 `outputSchema`，调用成功时把同一份数据放进 `structuredContent`（同时保留 pretty text 给只读文本的客户端）。对旧版对端没有损失：对象根 `structuredContent` 从 2025-06-18 起就合法。
5. **错误分层照 rmcp**：工具名不存在是「请求写错了」→ JSON-RPC `-32602`；工具存在但执行失败（业务错误、参数校验 `INVALID_ARGS`、数据层不可用）是「工具报告失败」→ `isError:true` 结果体带 `{code,message}`。分页游标是我们自己发的十进制偏移，任何解析不了的游标都按非法参数拒绝，不做「宽容地当第一页」。
6. **内联生命周期只做「声明 2026-07-28 时守它的规矩」**：请求 `_meta` 带未知版本 → `-32022` 并列出 `supported`；`server/discover` 或声明 `>= 2026-07-28` 必须带齐 `protocolVersion` + `clientCapabilities`；这类请求的每个结果补 `resultType:"complete"`，可缓存的 `tools/list` 给出 `ttlMs:60000, cacheScope:"private"`（工具清单只在进程启动时变化，本地单用户）。不带 `_meta` 的老客户端看到的字节形状与本批之前完全一致，只是工具多了 `outputSchema`/`openWorldHint`。
7. **本机探测按服务「多探针、说明原因」**：每个服务 1200ms 一次短请求，失败才走下一个探针（Ollama 原生 tags → v1 models；其他 v1 models → health），并且**只在 loopback 上**、`no_proxy()`、不跟重定向、响应体 ≤512 KiB：
   - Ollama 原生 `/api/tags` 成功 → `probe:"ollama-tags"`, `status:"ready"`，附 `version` 与 `modelDetails`（`parameterSize`/`quantization`/`family`/`sizeBytes`），失败退回 `/v1/models`（`probe:"openai-models"`）。
   - `/v1/models` 返回 401/403 → 服务在，但需要 API Key → `status:"auth_required"`（llama.cpp `--api-key`、带鉴权的 vLLM/LM Studio），不继续探 `/health`（/health 不校验 Key，会把「要 Key」误报成「就绪」）。
   - `/v1/models` 其它失败 → 探 `/health`：200 → `probe:"health"`, `status:"ready"`, `models:[]`；503 且正文含 `loading`（不分大小写）→ `status:"loading"`（llama.cpp 加载权重）；都不行才认为服务不存在（与原行为一致）。
8. **OpenAI 兼容地址归一**：`llm_models_url` 先 `trim_end_matches('/')`，再把「用户粘贴了完整对话地址」（`…/v1/chat/completions`、`…/v1/completions`）截回 `/v1/models`；`…/v1` → `…/v1/models`；`…/models` 原样；裸主机 → `{host}/models`（OpenAI SDK 约定的 base 自带 `/v1`）。不猜 `/api`，也不自动把 `http://host:port` 改成 `/v1`（避免把 OpenAI 官方根地址这类合法 base 拼错）。

## 5. 改动清单（第一批，已落地）

- `apps/mcp/src/main.rs`：版本常量与协商、通知静默、`-32600/-32700/-32602/-32022` 分层、`server/discover`、内联 `_meta` 校验与整形（`resultType`、`ttlMs`/`cacheScope`）、`tools/list` 分页、`tools/call` 未知工具 `-32602` + `structuredContent`、`Server::handle_line` 可测化、`#[cfg(test)] mod tests`。
- `tools/generate.mjs`：`mcpTools` 映射增 `outputSchema`（读 `contracts/<tool.output_schema>`，仅根 `type:"object"` 才写）与 `annotations.openWorldHint: false`；重生成 `apps/mcp/tools.generated.json`（`node tools/generate.mjs`，`--check` 通过）。工具/命令/schema 计数不变（79 命令 / 23 工具 / 102 schema / 21 错误码）。
- `apps/server/src/local_models.rs`：`probe_local_service` 多探针重写（Ollama 原生 tags+version、`/v1/models` 含 401/403 识别、`/health` 加载中/就绪回落、禁重定向、512 KiB 上限）；返回新字段 `probe/status/version/modelDetails`；新增本地 TcpListener 测试（Ollama 原生、llama.cpp 加载中、401 需 Key、health 200 回落、302 不跟随）。
- `core/integrations/src/lib.rs`：`llm_models_url` 尾斜杠与完整 `/chat/completions` 归一 + 单测。
- `web/src/features/settings/LocalModelsPanel.vue`、`web/src/platform/types.ts`：可选字段类型；卡片标题显示 `v{version}`；`loading` / `auth_required` 提示（复用 `.local-service-empty`，无新 CSS，文案在组件内 `copy` 双语分支）。
- `docs/benchmark/R5-agent-mcp.md`（本文件）、`docs/plan/10-对标学习计划.md` §8/§9、`docs/plan/06-项目管理与缺口登记.md` §32、`CHANGELOG.md` 与 `docs/zh-CN/CHANGELOG.md` `[Unreleased]`、`tools/bench/budgets.json`（如前端体积变动需说明）。

## 6. 不学什么

1. **MCP Streamable HTTP 传输、会话 ID、`MCP-Protocol-Version` HTTP 头、GET 流**：rmcp 的 `transport/**` 是为远程多租户 MCP 服务准备的；`digilegacy-mcp` 是随应用启动的 stdio 子进程，只服务本机，HTTP 化的鉴权面/会话面/SSE 面不引入。
2. **OAuth / 授权服务器、sampling、elicitation、roots**：我们的 Agent 工具全部是持有人确认后的本地/草稿动作，没有「让客户端代答模型采样」的场景；写操作走控制台持有人确认，不走 elicitation。
3. **tasks 长任务协议（`input_required` / 任务句柄 / 订阅推送）**：当前 20 个 MCP 工具全是毫秒级只读查询，没有长任务；`resultType` 恒 `complete`，`notifications/*` 订阅不做。
4. **把 `ping` 在 2026-07-28 内联生命周期下移除**：rmcp 对非旧式请求直接 `method not found`；我方保留 `ping` 以兼容存活探针，结果照样带 `resultType:"complete"`（多给不算错）。
5. **MCP 工具清单分页之外的其他分页**：`resources/templates/list`、`prompts/list` 等未声明能力的方法不做。
6. **Ollama 的 `/api/ps`（正在运行的模型）、`/api/show`（模型卡）、`/api/generate`**：探测只需要「有哪些模型 + 版本 + 是否加载中」；`/api/ps` 只对 Ollama 有意义、其他服务没有对应物，不做成统一字段；模型的推理仍走 OpenAI 兼容 `…/v1/chat/completions`。
7. **LM Studio `/api/v0/models`、vLLM 专有端点**：两者 `/v1/models` 已足够；没有为单个厂商加特判（Ollama / llama.cpp 原生探针只用于补齐「模型细节 / 加载状态 / 需 Key」这三类缺信息）。
8. **自动把 `127.0.0.1:11434` 之类的裸地址改写成 `/v1`**：OpenAI 兼容 base 是否带 `/v1` 由用户/连接决定，探测只做保守归一（§4.8）；跨机扫描/端口段扫描也不做（仍只扫 4 个固定 loopback 端口或 `DIGILEGACY_LOCAL_MODEL_PORTS` 显式指定的目标）。

## 7. 实施记录（2026-12-31，第一批）

### 7.1 已落地

- **MCP 服务端**（`apps/mcp/src/main.rs`）：
  - 常量：`SUPPORTED_VERSIONS = ["2024-11-05","2025-03-26","2025-06-18","2025-11-25","2026-07-28"]`、`LATEST_WITH_INITIALIZE = "2025-11-25"`、`INLINE_LIFECYCLE = "2026-07-28"`、`PROTOCOL_VERSION_META`/`CLIENT_CAPABILITIES_META`/`SERVER_INFO_META`、`TOOL_PAGE_SIZE = 10`、`TOOLS_TTL_MS = 60_000`、`INSTRUCTIONS`（中英双语一句话：仅只读/草稿工具、写操作在控制台确认）。
  - `Server::handle_line(&self, line: &str) -> Option<Value>` 纯输入输出（`None` = 不应答）；`main()` 只做逐行读入、空行跳过与写出。
  - `initialize`：`params.protocolVersion` 缺失/非字符串 → `-32602`；在 `SUPPORTED_VERSIONS[..4]` 命中则回显，否则回退 `2025-11-25`；结果含 `capabilities:{tools:{}}`、`serverInfo`、`instructions`。
  - 通知：**没有 `id` 键**才是通知（有 `id` 键——包括 `null`——按请求处理并回带同值 `id` 的响应）→ `None`，`initialized`/`cancelled`/未知通知一律不写 stdout；未通过 `jsonrpc:"2.0"` / `method` 字符串检查的「通知」同样静默。
  - 错误码：坏 JSON → `-32700`（`id:null`）；数组/非对象/`jsonrpc != "2.0"`/缺 `method`/`method` 非字符串 → `-32600`；`params` 非对象（且非 null）→ `-32602`；`resources/list` 及其它未知方法 → `-32601 "method not found"`。
  - 内联生命周期：非 `initialize` 请求读 `params._meta`——`io.modelcontextprotocol/protocolVersion` 非字符串 → `-32602`（`… has malformed io.modelcontextprotocol/protocolVersion`）；是字符串但不在 `SUPPORTED_VERSIONS` → `-32022 "Unsupported protocol version"`，`data:{requested, supported}`；`method == "server/discover"` 或 `_meta` 版本 `>= "2026-07-28"` 时要求 `_meta` 同时含 `protocolVersion`（已校验）与 `io.modelcontextprotocol/clientCapabilities` 对象，缺则 `-32602 "request _meta is missing or has malformed required fields: io.modelcontextprotocol/clientCapabilities"`。`modern = _meta 版本 >= "2026-07-28"`：现代请求的结果补 `resultType:"complete"`，`tools/list` 另补 `ttlMs:60000, cacheScope:"private"`；旧请求字节形状不变（无这些键）。
  - `server/discover`：结果 `{supportedVersions: SUPPORTED_VERSIONS, capabilities:{tools:{}}, instructions, ttlMs:0, cacheScope:"private", _meta:{"io.modelcontextprotocol/serverInfo":{name,version}}}`（现代请求由整形加 `resultType:"complete"`）。
  - `tools/list`：`params.cursor` 缺省/null → 偏移 0；字符串必须是非负十进制整数且 ≤ 工具数，否则 `-32602 "invalid cursor"`；每页 10 个；非末页带 `nextCursor: "<offset+10>"`；末页无 `nextCursor`。
  - `tools/call`：`name` 非字符串 → `-32602`；找不到工具 → JSON-RPC `-32602`（消息 `未知工具：{name}`，`data:{tool:name}`）；`arguments` 缺省/null → `{}`，非对象 → `-32602 "工具参数必须是 JSON 对象"`；成功 → `{content:[{type:"text",text:pretty}], structuredContent:<对象数据>, isError:false}`（数据非对象则省略 `structuredContent`）；业务失败/`INVALID_ARGS`/数据层不可用 → `{content:[{type:"text",text:pretty{code,message}}], isError:true}`（无 `structuredContent`）。
- **工具清单**（`tools/generate.mjs`）：`mcpTools` 对每个 `mcp:true` 的工具增加 `outputSchema`（读取 `contracts/<output_schema>`，仅当根 `type === "object"` 时写入）与 `annotations.openWorldHint: false`；重生成 `apps/mcp/tools.generated.json`（20 个工具全部带 `outputSchema`）。
- **本地模型探测**（`apps/server/src/local_models.rs`）：`http_get_local(port, path, timeout) -> Option<(u16, Vec<u8>)>`（`no_proxy()`、`redirect(Policy::none())`、超 512 KiB 视为失败、1200ms 超时）；`probe_ollama_native`（GET `/api/tags` 解析 `models[].name` 或 `model` + `details.parameter_size/quantization_level/family` + `size`，再 GET `/api/version`）；`probe_v1_models`（GET `/v1/models`：200 解析 `data[].id` 排序去重截断 80；401/403 标记 `auth_required`；其它失败 None）；`probe_health`（GET `/health`：200 → ready、503 且正文含 `loading` → loading、其它 None）；`probe_local_service` 顺序：`ollama` 先原生 tags → 失败走 `/v1/models` → `401/403` 直接 `auth_required` → 失败再 `/health`。输出服务对象 `{id,name,port,baseUrl,probe,status,version?,modelDetails?,models}`（可选字段为空时省略；旧字段不动）。
- **OpenAI 兼容边界**（`core/integrations/src/lib.rs`）：`llm_models_url` 先 `trim()` + `trim_end_matches('/')`；`/v1` 结尾 → `{base}/models`；`/models` 结尾 → 原样；`/chat/completions` 或 `/completions` 结尾 → 截掉后去尾斜杠再拼 `/models`；否则 `{base}/models`。
- **Web**（`web/src/platform/types.ts`、`web/src/features/settings/LocalModelsPanel.vue`）：`LocalModelService` 增可选 `probe`、`status`、`version`、`modelDetails`；卡片标题在 `baseUrl` 后显示 `<code v-if="service.version">v{{ service.version }}</code>`；无模型时：`status === "loading"` → `copy.loadingModel`（中「模型正在加载，稍候重新扫描即可选择。」/ 英），`status === "auth_required"` → `copy.authRequired`（中「该服务要求 API Key（/v1/models 返回 401/403）：在下方连接里填写 Key，或给服务端关闭鉴权。」/ 英），否则原 `copy.noModels`。

### 7.2 测试与验证（本批）

- `cargo test -p digilegacy-mcp`：新增单测覆盖 ① `initialize` 回显 2025-11-25 / 回显 2025-06-18 / 2026-07-28 与未知版本回退 2025-11-25 / 缺 protocolVersion → -32602；② `notifications/initialized` 与未知通知、带 id 的 `notifications/initialized` → 前者无输出；③ `-32700` / 数组 `-32600` / 缺 `jsonrpc` `-32600` / 缺 `method` `-32600`；④ `resources/list` → `-32601`；⑤ `tools/list` 两页（10 + 10、`nextCursor=="10"`、末页无 `nextCursor`）、非法/越界游标 `-32602`、20 个工具均带 `outputSchema` 与 `openWorldHint:false`；⑥ `tools/call` 未知工具 `-32602`、非对象 arguments `-32602`；⑦ 真实只读调用 `security.status`（内存库 + `Application::with_config_key`）返回 `structuredContent` 对象 + `isError:false`；⑧ 内联 `_meta`：`ping` 带 `protocolVersion:"2026-07-28"` 缺 `clientCapabilities` → `-32602`；带齐后 `ping`/`tools/list` 有 `resultType:"complete"`（`tools/list` 另有 `ttlMs/cacheScope`）；`protocolVersion:"2099-01-01"` → `-32022` 且 `data.supported` 含 5 个版本；`server/discover` 缺 `_meta` → `-32602`、带齐 → `supportedVersions` 5 项 + `_meta.serverInfo`；老请求（无 `_meta`）结果**不含** `resultType`。
- `cargo test -p digilegacy-server`：`local_models` 新增 mock 测试（Ollama `/api/tags`+`/api/version` 解析出 `probe:"ollama-tags"`、`version`、`modelDetails`；`/v1/models` 503 + `/health` 503 `Loading model` → `status:"loading"`、`probe:"health"`；`/v1/models` 401 → `status:"auth_required"` 且不探 `/health`；`/v1/models` 404 + `/health` 200 → `status:"ready"`、`models:[]`；302 → 不跟随、判定不存在）；原 `discovery_parses_openai_models_and_ignores_closed_port` 适配新字段。
- `cargo test -p digilegacy-integrations`：`llm_models_url` 单测（`…/v1`、`…/v1/`、`…/v1/chat/completions`、`…/models`、裸主机）。
- 工具链：`cargo fmt --all -- --check` 通过；`cargo clippy -p digilegacy-mcp -p digilegacy-server -p digilegacy-integrations --all-targets -- -D warnings` 通过；`node tools/generate.mjs --check` 通过；`node tools/arch-check.mjs` 通过（79 命令 / 23 工具 / 102 schema / 21 错误码，计数不变）；`cd web && npx vue-tsc --noEmit` 干净；`npm run build` 通过；`node tools/bench/web-budget.mjs` 通过（entry 165.23/166 不变、JS gzip 247→248 实测 247.03、CSS 51.99/52 不变、总 gzip 299→300 实测 299.03；`budgets.json` `_note` 已记 R5）。
- 实测计数：`cargo test -p digilegacy-mcp` **10 passed**（本批全部新增）；`cargo test -p digilegacy-integrations` **12 passed**（+1）；`cargo test -p digilegacy-server` **41 passed**（local_models +5，其余 30 + 6 为原有）。
- 端到端脚本 `/tmp/dg_r5_check.py`：**40/40 PASS**。① 用 stdio 直接驱动 `target/debug/digilegacy-mcp`（临时 `DIGILEGACY_DB`，无保险库）：`initialize` 回显 2025-06-18、2026-07-28 回退 2025-11-25、三条通知后紧接的 `ping` 响应 id 正常（证明通知零回包）、坏 JSON `-32700`、数组 `-32600`、`resources/list` `-32601`、`tools/list` 两页 10+10 且第 1 页 `nextCursor=="10"`/第 2 页无、首工具 `outputSchema.type=="object"` + `openWorldHint:false`、legacy 结果无 `resultType`、非法游标 `-32602`、`tools/call security.status` 返回 `structuredContent` 对象且与 text 内容一致、未知工具 `-32602` + `data.tool`、非对象 arguments `-32602`、2026-07-28 缺 `clientCapabilities` `-32602`、未知版本 `-32022` + 5 个 `supported`、现代 `tools/list` 带 `resultType/ttlMs=60000/cacheScope=private`、现代 `tools/call` 带 `resultType` + `structuredContent`、声明 2025-06-18 保持 `{}`、`server/discover` 缺 `_meta` `-32602`、带齐后 `supportedVersions` 5 项 + `_meta.serverInfo` + `resultType`。② 三个 Python mock 本机服务（Ollama `/api/tags`+`/api/version`=0.5.7；llama.cpp `/v1/models` 503 + `/health` 503 Loading model；LM Studio `/v1/models` 401 + `/health` 200），以 `DIGILEGACY_LOCAL_MODEL_PORTS` 让 server 只扫这三个端口：`GET /api/v1/local-models/discover` 返回 `ollama{probe:"ollama-tags",status:"ready",version:"0.5.7",models:[…],modelDetails[1].parameterSize:"1.5B",quantization:"Q4_K_M"}`、`llama-cpp{probe:"health",status:"loading",models:[]}`、`lm-studio{probe:"openai-models",status:"auth_required",models:[]}`；浏览器（Chromium 1440×960 与 390×844）打开 `/settings/connections`，自动扫描后 3 张卡：Ollama 标题含 `v0.5.7`、下拉两项模型；llama.cpp 显示「模型正在加载，稍候重新扫描即可选择。」；LM Studio 显示「该服务要求 API Key（/v1/models 返回 401/403）…」；移动端 `scrollWidth <= innerWidth`，无 console/page 错误。截图在 `/tmp/dg-r5-shots/`（`r5-01-desktop.png`、`r5-01-desktop-panel.png`、`r5-02-mobile.png`、`r5-02-mobile-panel.png`、`result.json`），已 Read 查看确认观感。

### 7.3 仍未做（留下批 / 边界）

- MCP Streamable HTTP 传输 / 会话 / OAuth / sampling / elicitation / tasks / 订阅（§6 边界）。
- 真实 Ollama 与 llama-server 进程的联调（本机无权重与二进制，只用按官方文档形状的 mock 验证）。
- `modelDetails` 未在 Web 下拉里展示参数量/量化（仅 API 层提供，留给后续「模型信息」展示一并做）。
- `core/integrations` 的 MCP 客户端探测仍固定发 `protocolVersion: "2024-11-05"`（所有现代服务端都接受并回退，未改）。
- 跨机/局域网模型服务发现、`DIGILEGACY_ALLOW_PRIVATE_NETWORK` 下的探测（C-20 只做本机 loopback 4 端口 + 显式端口覆盖）。
