//! DigiLegacy MCP server — read/draft tools over the shared application layer.
//!
//! stdio, one JSON-RPC message per line. Protocol revisions 2024-11-05 through
//! 2026-07-28 are understood (see `docs/benchmark/R5-agent-mcp.md`):
//!
//! - `initialize` echoes a requested revision when it can still handshake,
//!   otherwise falls back to `2025-11-25`.
//! - Notifications (no `id`) never get a reply; malformed envelopes get
//!   `-32600`, bad JSON `-32700`, and methods we do not declare `-32601`.
//! - `tools/list` is paginated (10 per page, opaque decimal `cursor`).
//! - `tools/call` maps the generated tool manifest to its `digilegacy/command`;
//!   unknown tools are JSON-RPC `-32602`, business failures are
//!   `CallToolResult { isError: true }` with the platform error code, and
//!   successful object results are mirrored into `structuredContent`.
//! - Requests that declare the 2026-07-28 inline lifecycle in
//!   `params._meta` get `resultType` (and cache hints on cacheable results);
//!   `server/discover` is answered as well. Legacy peers keep the old shape.

use digilegacy_application::Application;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::sync::Arc;

const TOOLS_JSON: &str = include_str!("../tools.generated.json");
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Every protocol revision this server speaks, oldest first.
const SUPPORTED_VERSIONS: [&str; 5] = [
    "2024-11-05",
    "2025-03-26",
    "2025-06-18",
    "2025-11-25",
    "2026-07-28",
];
/// Revisions that still negotiate through `initialize`.
const HANDSHAKE_VERSIONS: [&str; 4] = ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"];
/// Newest revision that negotiates through `initialize`.
const LATEST_WITH_INITIALIZE: &str = "2025-11-25";
/// First revision with the inline lifecycle (`_meta` metadata, `resultType`, cache hints).
const INLINE_LIFECYCLE: &str = "2026-07-28";
const PROTOCOL_VERSION_META: &str = "io.modelcontextprotocol/protocolVersion";
const CLIENT_CAPABILITIES_META: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_INFO_META: &str = "io.modelcontextprotocol/serverInfo";
const TOOL_PAGE_SIZE: usize = 10;
/// Tool definitions only change with the binary, so a minute of client-side
/// caching is safe for a single-user local server.
const TOOLS_TTL_MS: u64 = 60_000;
const INSTRUCTIONS: &str = "DigiLegacy 本地数字遗产平台：MCP 只暴露只读与草稿类工具；写操作需在控制台经持有人确认。 / Read-only and draft tools only; writes are confirmed by the holder in the console.";

struct Server {
    app: Option<Arc<Application>>,
    load_error: Option<String>,
}

enum CallToolError {
    InvalidParams(String),
    UnknownTool(String),
}

impl Server {
    fn new() -> Self {
        match Application::from_env() {
            Ok(app) => Self::from_app(app),
            Err(error) => Self {
                app: None,
                load_error: Some(error),
            },
        }
    }

    fn from_app(app: Application) -> Self {
        Self {
            app: Some(Arc::new(app)),
            load_error: None,
        }
    }

    fn tools(&self) -> Vec<Value> {
        serde_json::from_str(TOOLS_JSON).unwrap_or_else(|_| Vec::new())
    }

    /// Handle one input line. `None` means "do not write anything" — used for
    /// notifications, which must never be answered.
    fn handle_line(&self, line: &str) -> Option<Value> {
        let request: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(_) => return Some(error_response(Value::Null, -32700, "parse error", None)),
        };
        let Some(object) = request.as_object() else {
            return Some(error_response(
                Value::Null,
                -32600,
                "invalid request: expected a single JSON object",
                None,
            ));
        };
        // A message without an `id` member is a notification. A present `id`
        // (even `null`) makes it a request that must be answered.
        let id = object.get("id").cloned()?;
        if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Some(error_response(
                id,
                -32600,
                "invalid request: jsonrpc must be \"2.0\"",
                None,
            ));
        }
        let Some(method) = object.get("method").and_then(Value::as_str) else {
            return Some(error_response(
                id,
                -32600,
                "invalid request: method must be a string",
                None,
            ));
        };
        let params = match object.get("params") {
            None | Some(Value::Null) => json!({}),
            Some(Value::Object(map)) => Value::Object(map.clone()),
            Some(_) => {
                return Some(error_response(
                    id,
                    -32602,
                    "invalid params: expected an object",
                    None,
                ))
            }
        };

        if method == "initialize" {
            return Some(self.initialize(id, &params));
        }

        // Non-initialize requests: validate the inline-lifecycle `_meta`.
        let meta = params.get("_meta");
        let meta_version = match meta.and_then(|value| value.get(PROTOCOL_VERSION_META)) {
            None => None,
            Some(Value::String(version)) => Some(version.as_str()),
            Some(_) => {
                return Some(error_response(
                    id,
                    -32602,
                    &format!("request _meta has malformed {PROTOCOL_VERSION_META}"),
                    None,
                ))
            }
        };
        if let Some(version) = meta_version {
            if !SUPPORTED_VERSIONS.contains(&version) {
                return Some(error_response(
                    id,
                    -32022,
                    "Unsupported protocol version",
                    Some(json!({ "requested": version, "supported": SUPPORTED_VERSIONS })),
                ));
            }
        }
        let is_discover = method == "server/discover";
        let modern = meta_version.is_some_and(|version| version >= INLINE_LIFECYCLE);
        if is_discover || modern {
            let missing = required_meta_fields(meta);
            if !missing.is_empty() {
                return Some(error_response(
                    id,
                    -32602,
                    &format!(
                        "request _meta is missing or has malformed required fields: {}",
                        missing.join(", ")
                    ),
                    None,
                ));
            }
        }

        let mut result = match method {
            "ping" => json!({}),
            "tools/list" => match self.list_tools(&params) {
                Ok(page) => page,
                Err(message) => return Some(error_response(id, -32602, &message, None)),
            },
            "tools/call" => match self.call_tool(&params) {
                Ok(result) => result,
                Err(CallToolError::InvalidParams(message)) => {
                    return Some(error_response(id, -32602, &message, None))
                }
                Err(CallToolError::UnknownTool(name)) => {
                    return Some(error_response(
                        id,
                        -32602,
                        &format!("未知工具：{name}"),
                        Some(json!({ "tool": name })),
                    ))
                }
            },
            "server/discover" => discover_result(),
            _ => return Some(error_response(id, -32601, "method not found", None)),
        };
        if modern {
            shape_modern_result(&mut result, method == "tools/list");
        }
        Some(success_response(id, result))
    }

    fn initialize(&self, id: Value, params: &Value) -> Value {
        let Some(requested) = params.get("protocolVersion").and_then(Value::as_str) else {
            return error_response(
                id,
                -32602,
                "invalid params: protocolVersion must be a string",
                None,
            );
        };
        let negotiated = if HANDSHAKE_VERSIONS.contains(&requested) {
            requested
        } else {
            LATEST_WITH_INITIALIZE
        };
        success_response(
            id,
            json!({
                "protocolVersion": negotiated,
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "digilegacy-mcp",
                    "version": SERVER_VERSION
                },
                "instructions": INSTRUCTIONS
            }),
        )
    }

    fn list_tools(&self, params: &Value) -> Result<Value, String> {
        let tools = self.tools();
        let offset = match params.get("cursor") {
            None | Some(Value::Null) => 0usize,
            Some(Value::String(cursor)) => cursor
                .parse::<usize>()
                .ok()
                .filter(|offset| *offset < tools.len())
                .ok_or_else(|| format!("invalid cursor: {cursor}"))?,
            Some(_) => return Err("invalid cursor: expected a string".to_string()),
        };
        let end = (offset + TOOL_PAGE_SIZE).min(tools.len());
        let mut page = json!({ "tools": tools[offset..end].to_vec() });
        if end < tools.len() {
            page["nextCursor"] = json!(end.to_string());
        }
        Ok(page)
    }

    fn call_tool(&self, params: &Value) -> Result<Value, CallToolError> {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return Err(CallToolError::InvalidParams(
                "invalid params: tool name must be a string".to_string(),
            ));
        };
        let tools = self.tools();
        let Some(tool) = tools.iter().find(|tool| tool["name"] == name) else {
            return Err(CallToolError::UnknownTool(name.to_string()));
        };
        let arguments = match params.get("arguments") {
            None | Some(Value::Null) => json!({}),
            Some(Value::Object(map)) => Value::Object(map.clone()),
            Some(_) => {
                return Err(CallToolError::InvalidParams(
                    "工具参数必须是 JSON 对象".to_string(),
                ))
            }
        };
        Ok(self.invoke(tool, arguments))
    }

    fn invoke(&self, tool: &Value, arguments: Value) -> Value {
        let Some(app) = &self.app else {
            return tool_error(&format!(
                "平台数据层不可用：{}",
                self.load_error.as_deref().unwrap_or("unknown")
            ));
        };
        let command = tool["_meta"]["digilegacy/command"]
            .as_str()
            .or_else(|| tool["human_equivalent"].as_str())
            .or_else(|| tool["name"].as_str())
            .unwrap_or("");
        match app.dispatch(command, arguments) {
            Ok(data) => tool_success(&data),
            Err(error) => tool_error(
                &serde_json::to_string_pretty(&json!({
                    "code": error.code,
                    "message": error.message,
                }))
                .unwrap_or_default(),
            ),
        }
    }
}

/// `_meta` keys that the 2026-07-28 inline lifecycle requires on a request.
fn required_meta_fields(meta: Option<&Value>) -> Vec<&'static str> {
    let mut missing = Vec::new();
    let version_ok = meta
        .and_then(|value| value.get(PROTOCOL_VERSION_META))
        .is_some_and(Value::is_string);
    if !version_ok {
        missing.push(PROTOCOL_VERSION_META);
    }
    let capabilities_ok = meta
        .and_then(|value| value.get(CLIENT_CAPABILITIES_META))
        .is_some_and(Value::is_object);
    if !capabilities_ok {
        missing.push(CLIENT_CAPABILITIES_META);
    }
    missing
}

/// Shape a result for a peer that declared the 2026-07-28 inline lifecycle.
/// Legacy peers never reach this function, so they keep the old byte shape.
fn shape_modern_result(result: &mut Value, cacheable: bool) {
    let Some(object) = result.as_object_mut() else {
        return;
    };
    object.insert("resultType".to_string(), json!("complete"));
    if cacheable {
        object.insert("ttlMs".to_string(), json!(TOOLS_TTL_MS));
        object.insert("cacheScope".to_string(), json!("private"));
    }
}

fn discover_result() -> Value {
    json!({
        "supportedVersions": SUPPORTED_VERSIONS,
        "capabilities": { "tools": {} },
        "instructions": INSTRUCTIONS,
        "ttlMs": 0,
        "cacheScope": "private",
        "_meta": {
            SERVER_INFO_META: {
                "name": "digilegacy-mcp",
                "version": SERVER_VERSION
            }
        }
    })
}

fn tool_success(data: &Value) -> Value {
    let text = serde_json::to_string_pretty(data).unwrap_or_default();
    let mut result = json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    });
    if data.is_object() {
        result["structuredContent"] = data.clone();
    }
    result
}

fn tool_error(text: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": true
    })
}

fn success_response(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error_response(id: Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut error = json!({ "code": code, "message": message });
    if let Some(data) = data {
        error["data"] = data;
    }
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": error
    })
}

fn main() {
    let server = Server::new();
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = server.handle_line(&line) {
            let _ = writeln!(stdout, "{response}");
            let _ = stdout.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use digilegacy_store::Store;

    fn memory_server() -> Server {
        let store = Store::open_in_memory(None).expect("in-memory store");
        Server::from_app(Application::with_config_key(Arc::new(store), [7u8; 32]))
    }

    fn send(server: &Server, request: Value) -> Option<Value> {
        server.handle_line(&request.to_string())
    }

    fn request(id: i64, method: &str, params: Value) -> Value {
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
    }

    fn error_code(response: &Value) -> i64 {
        response["error"]["code"].as_i64().expect("error code")
    }

    #[test]
    fn initialize_negotiates_supported_versions_and_falls_back() {
        let server = memory_server();
        let cases = [
            ("2025-11-25", "2025-11-25"),
            ("2025-06-18", "2025-06-18"),
            ("2025-03-26", "2025-03-26"),
            ("2024-11-05", "2024-11-05"),
            // 2026-07-28 has no initialize handshake: falls back to the newest one that does.
            ("2026-07-28", "2025-11-25"),
            ("2099-01-01", "2025-11-25"),
        ];
        for (requested, expected) in cases {
            let response = send(
                &server,
                request(
                    1,
                    "initialize",
                    json!({ "protocolVersion": requested, "capabilities": {}, "clientInfo": { "name": "t", "version": "0" } }),
                ),
            )
            .expect("initialize is answered");
            let result = &response["result"];
            assert_eq!(result["protocolVersion"], expected, "requested {requested}");
            assert_eq!(result["capabilities"], json!({ "tools": {} }));
            assert_eq!(result["serverInfo"]["name"], "digilegacy-mcp");
            assert!(result["instructions"]
                .as_str()
                .is_some_and(|text| !text.is_empty()));
            // Legacy handshake result never carries 2026-07-28 fields.
            assert!(result.get("resultType").is_none());
        }
        let missing = send(&server, request(2, "initialize", json!({}))).expect("answered");
        assert_eq!(error_code(&missing), -32602);
    }

    #[test]
    fn notifications_never_get_a_reply() {
        let server = memory_server();
        for line in [
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/whatever"}"#,
            // Broken notifications stay silent too.
            r#"{"jsonrpc":"1.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","method":7}"#,
        ] {
            assert!(
                server.handle_line(line).is_none(),
                "line should be silent: {line}"
            );
        }
    }

    #[test]
    fn malformed_envelopes_get_standard_error_codes() {
        let server = memory_server();
        let parse = server
            .handle_line("{not json")
            .expect("parse error is answered");
        assert_eq!(error_code(&parse), -32700);
        assert_eq!(parse["id"], Value::Null);

        let batch = server
            .handle_line(r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#)
            .expect("batch is rejected");
        assert_eq!(error_code(&batch), -32600);

        let no_version = send(&server, json!({ "id": 1, "method": "ping" })).expect("answered");
        assert_eq!(error_code(&no_version), -32600);
        assert_eq!(no_version["id"], 1);

        let no_method = send(&server, json!({ "jsonrpc": "2.0", "id": 2 })).expect("answered");
        assert_eq!(error_code(&no_method), -32600);
        assert_eq!(no_method["id"], 2);

        let null_params = send(&server, request(3, "ping", json!([1, 2]))).expect("answered");
        assert_eq!(error_code(&null_params), -32602);

        let null_id = send(
            &server,
            json!({ "jsonrpc": "2.0", "id": null, "method": "ping" }),
        )
        .expect("id:null is still a request");
        assert_eq!(null_id["result"], json!({}));
        assert_eq!(null_id["id"], Value::Null);
    }

    #[test]
    fn undeclared_methods_are_method_not_found() {
        let server = memory_server();
        for method in [
            "resources/list",
            "prompts/list",
            "resources/read",
            "completion/complete",
        ] {
            let response = send(&server, request(1, method, json!({}))).expect("answered");
            assert_eq!(error_code(&response), -32601, "method {method}");
        }
    }

    #[test]
    fn tools_list_paginates_and_advertises_output_schemas() {
        let server = memory_server();
        let total = server.tools().len();
        assert_eq!(
            total, 19,
            "manifest should expose 19 MCP tools after provenance moved behind write approval"
        );

        let first = send(&server, request(1, "tools/list", json!({}))).expect("answered");
        let page = &first["result"];
        assert_eq!(page["tools"].as_array().unwrap().len(), 10);
        assert_eq!(page["nextCursor"], "10");
        assert!(
            page.get("resultType").is_none(),
            "legacy peers keep the old shape"
        );
        assert!(page.get("ttlMs").is_none());

        let second =
            send(&server, request(2, "tools/list", json!({ "cursor": "10" }))).expect("answered");
        let page = &second["result"];
        assert_eq!(page["tools"].as_array().unwrap().len(), 9);
        assert!(page.get("nextCursor").is_none());

        let seen: Vec<String> = first["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .chain(second["result"]["tools"].as_array().unwrap().iter())
            .map(|tool| tool["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(seen.len(), 19);
        assert!(seen.contains(&"security.status".to_string()));
        assert!(!seen.contains(&"policies.provenance.set".to_string()));

        for tool in first["result"]["tools"].as_array().unwrap() {
            let output = &tool["outputSchema"];
            assert_eq!(output["type"], "object", "{}", tool["name"]);
            assert_eq!(tool["annotations"]["openWorldHint"], false);
            assert!(tool["annotations"]["readOnlyHint"].is_boolean());
        }

        for cursor in [
            json!("abc"),
            json!("-1"),
            json!("19"),
            json!("20"),
            json!("99"),
            json!(5),
        ] {
            let response = send(
                &server,
                request(3, "tools/list", json!({ "cursor": cursor })),
            )
            .expect("answered");
            assert_eq!(error_code(&response), -32602, "cursor {cursor}");
        }
    }

    #[test]
    fn tools_call_rejects_unknown_tools_and_bad_arguments_as_rpc_errors() {
        let server = memory_server();
        let unknown = send(
            &server,
            request(
                1,
                "tools/call",
                json!({ "name": "no.such.tool", "arguments": {} }),
            ),
        )
        .expect("answered");
        assert_eq!(error_code(&unknown), -32602);
        assert_eq!(unknown["error"]["data"]["tool"], "no.such.tool");
        assert!(unknown.get("result").is_none());

        let no_name = send(
            &server,
            request(2, "tools/call", json!({ "arguments": {} })),
        )
        .expect("answered");
        assert_eq!(error_code(&no_name), -32602);

        let bad_arguments = send(
            &server,
            request(
                3,
                "tools/call",
                json!({ "name": "security.status", "arguments": ["nope"] }),
            ),
        )
        .expect("answered");
        assert_eq!(error_code(&bad_arguments), -32602);
    }

    #[test]
    fn tools_call_returns_structured_content_for_objects() {
        let server = memory_server();
        let response = send(
            &server,
            request(
                1,
                "tools/call",
                json!({ "name": "security.status", "arguments": {} }),
            ),
        )
        .expect("answered");
        let result = &response["result"];
        assert_eq!(result["isError"], false, "{result}");
        let structured = result["structuredContent"]
            .as_object()
            .expect("object result");
        assert!(!structured.is_empty());
        let text = result["content"][0]["text"].as_str().expect("text content");
        let parsed: Value = serde_json::from_str(text).expect("text is JSON");
        assert_eq!(&parsed, &result["structuredContent"]);
        assert_eq!(result["content"][0]["type"], "text");
    }

    #[test]
    fn tools_call_reports_business_failures_as_is_error_results() {
        let server = Server {
            app: None,
            load_error: Some("store unavailable".to_string()),
        };
        let response = send(
            &server,
            request(1, "tools/call", json!({ "name": "security.status" })),
        )
        .expect("answered");
        let result = &response["result"];
        assert_eq!(result["isError"], true);
        assert!(result.get("structuredContent").is_none());
        let text = result["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("store unavailable"), "{text}");

        // Real app, invalid arguments for the command -> platform error code in text.
        let live = memory_server();
        let invalid = send(
            &live,
            request(
                1,
                "tools/call",
                json!({ "name": "audit.list", "arguments": { "limit": "not-a-number" } }),
            ),
        )
        .expect("answered");
        let result = &invalid["result"];
        assert!(
            result.get("error").is_none(),
            "business failure is not an RPC error"
        );
        assert_eq!(result["isError"], true);
        assert!(result.get("structuredContent").is_none());
        let payload: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap())
            .expect("error text is JSON");
        assert_eq!(payload["code"], "INVALID_ARGS");
    }

    #[test]
    fn inline_lifecycle_requires_meta_and_shapes_modern_results() {
        let server = memory_server();
        let modern_meta = json!({
            PROTOCOL_VERSION_META: "2026-07-28",
            CLIENT_CAPABILITIES_META: {}
        });

        // Declared version missing capabilities -> -32602.
        let missing = send(
            &server,
            request(
                1,
                "ping",
                json!({ "_meta": { PROTOCOL_VERSION_META: "2026-07-28" } }),
            ),
        )
        .expect("answered");
        assert_eq!(error_code(&missing), -32602);
        assert!(missing["error"]["message"]
            .as_str()
            .unwrap()
            .contains(CLIENT_CAPABILITIES_META));

        // Unknown version -> -32022 with requested/supported data.
        let unsupported = send(
            &server,
            request(
                2,
                "ping",
                json!({ "_meta": { PROTOCOL_VERSION_META: "2099-01-01", CLIENT_CAPABILITIES_META: {} } }),
            ),
        )
        .expect("answered");
        assert_eq!(error_code(&unsupported), -32022);
        assert_eq!(unsupported["error"]["data"]["requested"], "2099-01-01");
        assert_eq!(
            unsupported["error"]["data"]["supported"],
            json!(SUPPORTED_VERSIONS)
        );

        let non_string = send(
            &server,
            request(
                3,
                "ping",
                json!({ "_meta": { PROTOCOL_VERSION_META: 123 } }),
            ),
        )
        .expect("answered");
        assert_eq!(error_code(&non_string), -32602);

        // Modern ping carries resultType.
        let ping =
            send(&server, request(4, "ping", json!({ "_meta": modern_meta }))).expect("answered");
        assert_eq!(ping["result"]["resultType"], "complete");

        // Modern tools/list carries resultType + cache hints.
        let list = send(
            &server,
            request(5, "tools/list", json!({ "_meta": modern_meta })),
        )
        .expect("answered");
        let result = &list["result"];
        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["ttlMs"], TOOLS_TTL_MS);
        assert_eq!(result["cacheScope"], "private");
        assert_eq!(result["nextCursor"], "10");

        // Modern tools/call also carries resultType and structuredContent.
        let call = send(
            &server,
            request(
                6,
                "tools/call",
                json!({ "name": "security.status", "arguments": {}, "_meta": modern_meta }),
            ),
        )
        .expect("answered");
        assert_eq!(call["result"]["resultType"], "complete");
        assert!(call["result"]["structuredContent"].is_object());
        assert!(
            call["result"].get("ttlMs").is_none(),
            "tools/call is not cacheable"
        );

        // Older declared versions keep the legacy shape.
        let old = send(
            &server,
            request(
                7,
                "ping",
                json!({ "_meta": { PROTOCOL_VERSION_META: "2025-06-18", CLIENT_CAPABILITIES_META: {} } }),
            ),
        )
        .expect("answered");
        assert_eq!(old["result"], json!({}));
    }

    #[test]
    fn server_discover_reports_versions_and_server_info() {
        let server = memory_server();
        let bare = send(&server, request(1, "server/discover", json!({}))).expect("answered");
        assert_eq!(error_code(&bare), -32602);
        assert!(bare["error"]["message"]
            .as_str()
            .unwrap()
            .contains("missing or has malformed required fields"));

        let modern_meta = json!({
            PROTOCOL_VERSION_META: "2026-07-28",
            CLIENT_CAPABILITIES_META: {}
        });
        let response = send(
            &server,
            request(2, "server/discover", json!({ "_meta": modern_meta })),
        )
        .expect("answered");
        let result = &response["result"];
        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["supportedVersions"], json!(SUPPORTED_VERSIONS));
        assert_eq!(result["capabilities"], json!({ "tools": {} }));
        assert_eq!(result["ttlMs"], 0);
        assert_eq!(result["cacheScope"], "private");
        assert_eq!(result["_meta"][SERVER_INFO_META]["name"], "digilegacy-mcp");
        assert_eq!(result["_meta"][SERVER_INFO_META]["version"], SERVER_VERSION);

        // Declared as 2025-11-25 but still a discover opener: metadata required, legacy shape.
        let old_discover = send(
            &server,
            request(
                3,
                "server/discover",
                json!({ "_meta": { PROTOCOL_VERSION_META: "2025-11-25", CLIENT_CAPABILITIES_META: {} } }),
            ),
        )
        .expect("answered");
        assert!(old_discover["result"].get("resultType").is_none());
        assert_eq!(
            old_discover["result"]["supportedVersions"],
            json!(SUPPORTED_VERSIONS)
        );
    }
}
