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

mod definitions;
mod tools;

use definitions::tool_definitions;
use tools::handle_tool_call;

use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};

use serde_json::{Value, json};
use tympan_engine::{
    ArrangeConfig, Bare, Before, Code, DataFiles, FixOptions, KitFiles, Options, VERSION, Want,
    arrange, fix, report, run_against_with, run_with,
};

use crate::guide;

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
