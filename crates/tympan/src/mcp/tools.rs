//! The tools a client calls: each reads its arguments, runs the engine and answers.

use super::*;

pub(super) fn handle_tool_call(id: Value, params: Option<&Value>) -> Value {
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

pub(super) fn call_guide(id: Value, args: Option<&serde_json::Map<String, Value>>) -> Value {
    let topic = args
        .and_then(|a| a.get("topic"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    match guide::text(topic) {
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

pub(super) fn call_check(id: Value, args: Option<&serde_json::Map<String, Value>>) -> Value {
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

pub(super) fn call_render(id: Value, args: Option<&serde_json::Map<String, Value>>) -> Value {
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

pub(super) fn call_fix(id: Value, args: Option<&serde_json::Map<String, Value>>) -> Value {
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

pub(super) fn call_arrange(id: Value, args: Option<&serde_json::Map<String, Value>>) -> Value {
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

/// Minimal zero-dependency RFC 4648 base64 encoder for PNG image payloads.
pub(super) fn base64_encode(bytes: &[u8]) -> String {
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
