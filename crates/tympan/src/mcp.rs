//! Stateless JSON-RPC 2.0 MCP server over stdin/stdout (`tympan mcp`, #410).
//!
//! Exposes five read-only, in-memory tools over `tympan-engine`:
//! - `guide`: returns `tympan guide [topic]`
//! - `check`: returns the `tympan.report/v1` JSON report (byte-identical to `tympan check`)
//! - `render`: returns the report plus PNG image content (base64) or SVG text when `ok`
//! - `fix`: runs `tympan fix` in memory and returns `{ source, report }`
//! - `arrange`: runs `tympan arrange` in memory and returns `{ source, report }`
//!
//! Zero files are read from or written to disk; auxiliary packs, kits, or data files are passed
//! explicitly in the optional `files` map. Follows `spec/McpServer.tla` clean-drain discipline.

use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};

use serde_json::{Value, json};
use tympan_engine::{
    ArrangeConfig, Bare, Before, Code, DataFiles, FixOptions, KitFiles, Options, VERSION, Want,
    arrange, fix, report, run_against_with, run_with,
};

use crate::command;

const DEFAULT_PROTOCOL: &str = "2024-11-05";

/// Pure in-memory file map for MCP calls (`files: { "rel/path": "content" }`).
struct MapFiles {
    files: BTreeMap<String, Vec<u8>>,
}

impl MapFiles {
    fn from_value(value: Option<&Value>) -> Self {
        let mut files = BTreeMap::new();
        if let Some(obj) = value.and_then(Value::as_object) {
            for (k, v) in obj {
                if let Some(text) = v.as_str() {
                    let norm = k.trim_start_matches("./").to_owned();
                    files.insert(norm, text.as_bytes().to_vec());
                }
            }
        }
        Self { files }
    }

    fn has_kit(&self) -> bool {
        self.files.contains_key("kit.toml")
    }
}

impl DataFiles for MapFiles {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let norm = path.trim_start_matches("./");
        self.files.get(norm).cloned()
    }
}

impl KitFiles for MapFiles {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let norm = path.trim_start_matches("./");
        self.files.get(norm).cloned()
    }
}

/// Runs the stdio JSON-RPC 2.0 MCP loop until EOF, flushing each response line immediately.
pub fn serve() -> u8 {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line_res in stdin.lock().lines() {
        let Ok(line) = line_res else {
            return 2;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(reply) = handle_line(trimmed) {
            let Ok(encoded) = serde_json::to_string(&reply) else {
                continue;
            };
            if writeln!(out, "{encoded}").is_err() || out.flush().is_err() {
                return 2;
            }
        }
    }
    0
}

/// Handles one JSON-RPC 2.0 request or notification line. Returns `None` for notifications.
pub(crate) fn handle_line(line: &str) -> Option<Value> {
    let req: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(err) => {
            return Some(rpc_error(
                Value::Null,
                -32700,
                &format!("Parse error: {err}"),
            ));
        }
    };
    let Some(obj) = req.as_object() else {
        return Some(rpc_error(Value::Null, -32600, "Invalid Request"));
    };
    let id = obj.get("id").cloned();
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return id.map(|id| rpc_error(id, -32600, "Missing method"));
    };
    let params = obj.get("params");

    // Notifications (no `id`) receive no response.
    let id = id?;

    match method {
        "initialize" => {
            let proto = params
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_PROTOCOL);
            Some(rpc_ok(
                id,
                json!({
                    "protocolVersion": proto,
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "tympan",
                        "version": VERSION
                    }
                }),
            ))
        }
        "ping" => Some(rpc_ok(id, json!({}))),
        "tools/list" => Some(rpc_ok(id, json!({ "tools": tool_definitions() }))),
        "tools/call" => Some(handle_tool_call(id, params)),
        _ => Some(rpc_error(
            id,
            -32601,
            &format!("Method not found: {method}"),
        )),
    }
}

fn handle_tool_call(id: Value, params: Option<&Value>) -> Value {
    let Some(obj) = params.and_then(Value::as_object) else {
        return rpc_error(id, -32602, "tools/call requires params object");
    };
    let Some(name) = obj.get("name").and_then(Value::as_str) else {
        return rpc_error(id, -32602, "tools/call requires string `name`");
    };
    let args = obj.get("arguments").and_then(Value::as_object);
    match name {
        "guide" => call_guide(id, args),
        "check" => call_check(id, args),
        "render" => call_render(id, args),
        "fix" => call_fix(id, args),
        "arrange" => call_arrange(id, args),
        _ => rpc_error(id, -32602, &format!("Unknown tool: {name}")),
    }
}

fn call_guide(id: Value, args: Option<&serde_json::Map<String, Value>>) -> Value {
    let topic = args
        .and_then(|a| a.get("topic"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    match command::guide_text(topic) {
        Ok(text) => rpc_ok(
            id,
            json!({
                "content": [{ "type": "text", "text": text }],
                "isError": false
            }),
        ),
        Err(msg) => rpc_error(id, -32602, &msg),
    }
}

fn call_check(id: Value, args: Option<&serde_json::Map<String, Value>>) -> Value {
    let Some(source) = args.and_then(|a| a.get("source")).and_then(Value::as_str) else {
        return rpc_error(id, -32602, "check requires string `source`");
    };
    let file_name = args
        .and_then(|a| a.get("figure"))
        .and_then(Value::as_str)
        .unwrap_or("figure.toml");
    let theme = args
        .and_then(|a| a.get("theme"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let width = args
        .and_then(|a| a.get("width"))
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());
    let scale = args
        .and_then(|a| a.get("scale"))
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n > 0)
        .unwrap_or(1);
    let upscale = args
        .and_then(|a| a.get("upscale"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let geometry = args
        .and_then(|a| a.get("geometry"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let before = args.and_then(|a| a.get("before")).and_then(Value::as_str);
    let map_files = MapFiles::from_value(args.and_then(|a| a.get("files")));
    let kit = map_files.has_kit().then_some(&map_files as &dyn KitFiles);
    let options = Options {
        theme,
        want: Want::Check {
            width,
            scale,
            plan: false,
            upscale,
        },
        geometry,
    };
    let outcome = match before {
        Some(old) => run_against_with(
            file_name,
            source.as_bytes(),
            Before {
                name: "before.toml",
                source: Ok(old.as_bytes()),
            },
            kit,
            &map_files,
            &map_files,
            &options,
        ),
        None => run_with(file_name, source.as_bytes(), kit, &map_files, &options),
    };
    let encoded = String::from_utf8(report::encode(&outcome.report)).unwrap_or_default();
    rpc_ok(
        id,
        json!({
            "content": [{ "type": "text", "text": encoded }],
            "isError": false
        }),
    )
}

fn call_render(id: Value, args: Option<&serde_json::Map<String, Value>>) -> Value {
    let Some(source) = args.and_then(|a| a.get("source")).and_then(Value::as_str) else {
        return rpc_error(id, -32602, "render requires string `source`");
    };
    let format = args
        .and_then(|a| a.get("format"))
        .and_then(Value::as_str)
        .unwrap_or("png");
    if format != "png" && format != "svg" {
        return rpc_error(id, -32602, "render `format` must be \"png\" or \"svg\"");
    }
    let file_name = args
        .and_then(|a| a.get("figure"))
        .and_then(Value::as_str)
        .unwrap_or("figure.toml");
    let theme = args
        .and_then(|a| a.get("theme"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let width = args
        .and_then(|a| a.get("width"))
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());
    let scale = args
        .and_then(|a| a.get("scale"))
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n > 0)
        .unwrap_or(1);
    let upscale = args
        .and_then(|a| a.get("upscale"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let transparent = args
        .and_then(|a| a.get("transparent"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let map_files = MapFiles::from_value(args.and_then(|a| a.get("files")));
    let kit = map_files.has_kit().then_some(&map_files as &dyn KitFiles);
    let want = match (format, transparent) {
        ("png", false) => Want::Png {
            width,
            scale,
            upscale,
        },
        ("png", true) => Want::Bare(Bare::Png {
            width,
            scale,
            upscale,
        }),
        ("svg", false) => Want::Svg,
        _ => Want::Bare(Bare::Svg),
    };
    let options = Options {
        theme,
        want,
        geometry: false,
    };
    let outcome = run_with(file_name, source.as_bytes(), kit, &map_files, &options);
    let report_text = String::from_utf8(report::encode(&outcome.report)).unwrap_or_default();
    let mut content = vec![json!({ "type": "text", "text": report_text })];
    if outcome.report.ok()
        && let Some(bytes) = outcome.artifact
    {
        if format == "png" {
            content.push(json!({
                "type": "image",
                "data": base64_encode(&bytes),
                "mimeType": "image/png"
            }));
        } else if let Ok(svg) = String::from_utf8(bytes) {
            content.push(json!({ "type": "text", "text": svg }));
        }
    }
    rpc_ok(
        id,
        json!({
            "content": content,
            "isError": false
        }),
    )
}

fn call_fix(id: Value, args: Option<&serde_json::Map<String, Value>>) -> Value {
    let Some(source) = args.and_then(|a| a.get("source")).and_then(Value::as_str) else {
        return rpc_error(id, -32602, "fix requires string `source`");
    };
    let file_name = args
        .and_then(|a| a.get("figure"))
        .and_then(Value::as_str)
        .unwrap_or("figure.toml");
    let theme = args
        .and_then(|a| a.get("theme"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let width = args
        .and_then(|a| a.get("width"))
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());
    let scale = args
        .and_then(|a| a.get("scale"))
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n > 0)
        .unwrap_or(1);
    let mut codes = Vec::new();
    if let Some(arr) = args.and_then(|a| a.get("codes")).and_then(Value::as_array) {
        for item in arr {
            let Some(s) = item.as_str() else {
                return rpc_error(id, -32602, "fix `codes` entries must be strings");
            };
            let Some(code) = Code::parse(s) else {
                return rpc_error(id, -32602, &format!("Unknown diagnostic code: {s}"));
            };
            codes.push(code);
        }
    }
    let map_files = MapFiles::from_value(args.and_then(|a| a.get("files")));
    let kit = map_files.has_kit().then_some(&map_files as &dyn KitFiles);
    let options = FixOptions {
        check: Options {
            theme,
            want: Want::Check {
                width,
                scale,
                plan: false,
                upscale: false,
            },
            geometry: false,
        },
        codes,
        pick: None,
        dry_run: true,
    };
    let fixed = fix(file_name, source.as_bytes(), kit, &map_files, &options);
    let report_val: Value =
        serde_json::from_slice(&report::encode(&fixed.report)).unwrap_or(Value::Null);
    let payload = json!({
        "source": fixed.source.as_deref().unwrap_or(source),
        "changed": fixed.source.is_some(),
        "report": report_val
    });
    let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
    rpc_ok(
        id,
        json!({
            "content": [{ "type": "text", "text": text }],
            "isError": false
        }),
    )
}

fn call_arrange(id: Value, args: Option<&serde_json::Map<String, Value>>) -> Value {
    let Some(source) = args.and_then(|a| a.get("source")).and_then(Value::as_str) else {
        return rpc_error(id, -32602, "arrange requires string `source`");
    };
    let file_name = args
        .and_then(|a| a.get("figure"))
        .and_then(Value::as_str)
        .unwrap_or("figure.toml");
    let keep = args
        .and_then(|a| a.get("keep"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let theme = args
        .and_then(|a| a.get("theme"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let width = args
        .and_then(|a| a.get("width"))
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());
    let scale = args
        .and_then(|a| a.get("scale"))
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n > 0)
        .unwrap_or(1);
    let map_files = MapFiles::from_value(args.and_then(|a| a.get("files")));
    let kit = map_files.has_kit().then_some(&map_files as &dyn KitFiles);
    let config = ArrangeConfig {
        check: Options {
            theme,
            want: Want::Check {
                width,
                scale,
                plan: false,
                upscale: false,
            },
            geometry: false,
        },
        keep,
        dry_run: true,
    };
    let arranged = arrange(file_name, source.as_bytes(), kit, &map_files, &config);
    let report_val: Value =
        serde_json::from_slice(&report::encode(&arranged.report)).unwrap_or(Value::Null);
    let payload = json!({
        "source": arranged.source.as_deref().unwrap_or(source),
        "changed": arranged.source.is_some(),
        "report": report_val
    });
    let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
    rpc_ok(
        id,
        json!({
            "content": [{ "type": "text", "text": text }],
            "isError": false
        }),
    )
}

fn rpc_ok(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn rpc_error(id: Value, code: i32, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message
        }
    })
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "guide",
            "description": "Return the Tympan authoring guide or one of its named topics (charts, frames, kit, math, plan, recipes, sequence, timelines, trees).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "topic": { "type": "string", "description": "Optional guide topic name." }
                }
            }
        },
        {
            "name": "check",
            "description": "Check a Tympan TOML figure in memory and return the tympan.report/v1 JSON report, including its reading summary and tried fixes.",
            "inputSchema": {
                "type": "object",
                "required": ["source"],
                "properties": {
                    "source": { "type": "string" },
                    "before": { "type": "string" },
                    "width": { "type": "integer" },
                    "scale": { "type": "integer" },
                    "theme": { "type": "string" },
                    "geometry": { "type": "boolean" },
                    "files": { "type": "object", "additionalProperties": { "type": "string" } }
                }
            }
        },
        {
            "name": "render",
            "description": "Check and render a Tympan TOML figure in memory as PNG (base64 image content) or SVG text.",
            "inputSchema": {
                "type": "object",
                "required": ["source"],
                "properties": {
                    "source": { "type": "string" },
                    "format": { "type": "string", "enum": ["png", "svg"] },
                    "width": { "type": "integer" },
                    "scale": { "type": "integer" },
                    "theme": { "type": "string" },
                    "transparent": { "type": "boolean" },
                    "files": { "type": "object", "additionalProperties": { "type": "string" } }
                }
            }
        },
        {
            "name": "fix",
            "description": "Apply tried fixes to a Tympan TOML figure in memory and return the improved source and report.",
            "inputSchema": {
                "type": "object",
                "required": ["source"],
                "properties": {
                    "source": { "type": "string" },
                    "codes": { "type": "array", "items": { "type": "string" } },
                    "width": { "type": "integer" },
                    "scale": { "type": "integer" },
                    "theme": { "type": "string" },
                    "files": { "type": "object", "additionalProperties": { "type": "string" } }
                }
            }
        },
        {
            "name": "arrange",
            "description": "Search grid arrangements for an unarranged or partially arranged Tympan TOML figure, check finalists through the kernel, and return the arranged source and report.",
            "inputSchema": {
                "type": "object",
                "required": ["source"],
                "properties": {
                    "source": { "type": "string" },
                    "keep": { "type": "boolean" },
                    "width": { "type": "integer" },
                    "scale": { "type": "integer" },
                    "theme": { "type": "string" },
                    "files": { "type": "object", "additionalProperties": { "type": "string" } }
                }
            }
        }
    ])
}

/// Minimal zero-dependency RFC 4648 base64 encoder for PNG image payloads.
fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3).saturating_mul(4));
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(*chunk.first().unwrap_or(&0));
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        let idx = |shift: u32| -> usize { usize::try_from((triple >> shift) & 0x3f).unwrap_or(0) };
        out.push(char::from(TABLE.get(idx(18)).copied().unwrap_or(b'A')));
        out.push(char::from(TABLE.get(idx(12)).copied().unwrap_or(b'A')));
        if chunk.len() > 1 {
            out.push(char::from(TABLE.get(idx(6)).copied().unwrap_or(b'A')));
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(char::from(TABLE.get(idx(0)).copied().unwrap_or(b'A')));
        } else {
            out.push('=');
        }
    }
    out
}
