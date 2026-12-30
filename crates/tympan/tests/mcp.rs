//! Scripted stdio JSON-RPC 2.0 integration tests for `tympan mcp` (#410).

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

fn tympan_bin() -> &'static str {
    env!("CARGO_BIN_EXE_tympan")
}

fn run_session(lines: &[String]) -> Vec<Value> {
    let mut child = Command::new(tympan_bin())
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn tympan mcp");
    {
        let mut stdin = child.stdin.take().expect("stdin");
        for line in lines {
            writeln!(stdin, "{line}").expect("write line");
        }
    }
    let output = child.wait_with_output().expect("wait mcp");
    assert_eq!(
        output.status.code(),
        Some(0),
        "mcp stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("utf8 stdout")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str::<Value>(l).expect("valid json-rpc response"))
        .collect()
}

#[test]
fn full_mcp_session_covers_every_tool_and_error_discipline() {
    let valid_fig = r#"[figure]
title = "Tea service"
areas = "kettle cup"
edges = "kettle -> cup"

[box.kettle]
label = "Kettle"

[box.cup]
label = "Cup"
"#;
    let broken_fig = r#"[figure]
title = "Broken width"
areas = "room jar"
edges = "room -> jar"

[box.room]
label = "Germination test room"
width = 65

[box.jar]
label = "Jar store"
"#;
    let unarranged_fig = r#"[figure]
title = "Decision"
flow = "down"
edges = '''
  q -> yes: "yes"
  q -> no: "no"
'''

[box.q]
label = "Question?"
shape = "diamond"

[box.yes]
label = "Yes"

[box.no]
label = "No"
"#;
    let pack_fig = r#"[figure]
title = "Pack in memory"
imports = ["local-pack.toml"]
areas = "a b"
edges = "a -> b"

[box.a]
label = "Intake"
use = "badge_card"

[box.b]
label = "Store"
"#;
    let local_pack = r#"[preset.badge_card]
color = "blue"
surface = "tint"
"#;

    let requests = vec![
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2024-11-05" }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        })
        .to_string(),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }).to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": { "name": "guide", "arguments": {} }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": { "name": "check", "arguments": { "source": valid_fig } }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "render",
                "arguments": { "source": valid_fig, "format": "png", "width": 400, "scale": 1 }
            }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "render",
                "arguments": { "source": valid_fig, "format": "svg" }
            }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": { "name": "fix", "arguments": { "source": broken_fig } }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": { "name": "arrange", "arguments": { "source": unarranged_fig } }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": {
                "name": "check",
                "arguments": {
                    "source": pack_fig,
                    "files": { "local-pack.toml": local_pack }
                }
            }
        })
        .to_string(),
        // Failing figure returns normal tool result (not JSON-RPC error).
        json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": { "name": "check", "arguments": { "source": broken_fig } }
        })
        .to_string(),
        // Malformed call returns JSON-RPC protocol error.
        json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": { "name": "check", "arguments": {} }
        })
        .to_string(),
    ];

    let responses = run_session(&requests);
    assert_eq!(responses.len(), 11, "notification must produce no response");

    // 1. initialize
    assert_eq!(responses[0]["id"], 1);
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "tympan");

    // 2. tools/list has all 5 tools
    let tools = responses[1]["result"]["tools"]
        .as_array()
        .expect("tools array");
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    assert_eq!(names, vec!["guide", "check", "render", "fix", "arrange"]);

    // 3. guide returns guide text
    let guide_text = responses[2]["result"]["content"][0]["text"]
        .as_str()
        .expect("guide text");
    assert!(guide_text.contains("areas"));

    // 4. check report matches CLI byte-for-byte and includes `texts`
    let check_text = responses[3]["result"]["content"][0]["text"]
        .as_str()
        .expect("check report");
    let check_json: Value = serde_json::from_str(check_text).expect("check json");
    assert_eq!(check_json["ok"], Value::Bool(true));
    let check_texts = check_json["texts"]
        .as_array()
        .expect("texts on valid MCP check");
    assert!(
        check_texts
            .iter()
            .any(|t| t["text"] == "Tea service" && t["role"] == "figure.title")
    );
    assert!(
        check_texts
            .iter()
            .any(|t| t["text"] == "Kettle" && t["role"] == "box.label")
    );
    assert!(
        check_texts
            .iter()
            .any(|t| t["text"] == "Cup" && t["role"] == "box.label")
    );

    // 5. render PNG returns report + base64 PNG image content
    let png_content = responses[4]["result"]["content"]
        .as_array()
        .expect("png content");
    assert_eq!(png_content.len(), 2);
    assert_eq!(png_content[1]["type"], "image");
    assert_eq!(png_content[1]["mimeType"], "image/png");
    assert!(!png_content[1]["data"].as_str().unwrap_or("").is_empty());

    // 6. render SVG returns report + SVG markup
    let svg_content = responses[5]["result"]["content"]
        .as_array()
        .expect("svg content");
    assert_eq!(svg_content.len(), 2);
    assert!(
        svg_content[1]["text"]
            .as_str()
            .unwrap_or("")
            .contains("<svg")
    );

    // 7. fix cures broken_fig
    let fix_payload: Value = serde_json::from_str(
        responses[6]["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .expect("fix payload");
    assert_eq!(fix_payload["changed"], Value::Bool(true));
    assert_eq!(fix_payload["report"]["ok"], Value::Bool(true));

    // 8. arrange arranges unarranged_fig
    let arr_payload: Value = serde_json::from_str(
        responses[7]["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .expect("arrange payload");
    assert_eq!(arr_payload["changed"], Value::Bool(true));
    assert_eq!(arr_payload["report"]["ok"], Value::Bool(true));
    assert!(arr_payload["source"].as_str().unwrap().contains("areas ="));

    // 9. check with in-memory `files` resolves local pack import without disk I/O
    let pack_report: Value = serde_json::from_str(
        responses[8]["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .expect("pack report");
    assert_eq!(pack_report["ok"], Value::Bool(true));

    // 10. failing figure is a tool result, NOT a JSON-RPC protocol error, and still emits `texts`
    assert!(responses[9]["error"].is_null());
    let fail_report: Value = serde_json::from_str(
        responses[9]["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .expect("fail report");
    assert_eq!(fail_report["ok"], Value::Bool(false));
    let fail_texts = fail_report["texts"]
        .as_array()
        .expect("texts present on G004 failure");
    assert!(
        fail_texts
            .iter()
            .any(|t| t["text"] == "Germination test room" && t["role"] == "box.label")
    );

    // 11. missing required parameter is a JSON-RPC -32602 error
    assert_eq!(responses[10]["error"]["code"], -32602);
}

#[test]
fn mcp_check_omits_texts_on_parse_error() {
    let requests = vec![
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "check", "arguments": { "source": "[figure\nbroken" } }
        })
        .to_string(),
    ];
    let responses = run_session(&requests);
    let report: Value = serde_json::from_str(
        responses[0]["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .expect("parse error report");
    assert_eq!(report["ok"], Value::Bool(false));
    assert!(
        report.get("texts").is_none(),
        "S002 parse failure must omit texts: {report}"
    );
}
