//! What the server says of its tools.

use super::*;

pub(super) fn tool_definitions() -> Value {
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
