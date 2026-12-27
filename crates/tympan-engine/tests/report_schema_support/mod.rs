//! A validator for the part of JSON Schema that `schema/report-v1.json` uses. A keyword it
//! does not know is an error, so the schema cannot say something that goes unchecked.

use serde_json::Value;

pub const SCHEMA: &str = include_str!("../../../../schema/report-v1.json");

const ANNOTATIONS: [&str; 5] = ["$schema", "$id", "$defs", "title", "description"];

/// Checks a report's bytes against the committed schema.
pub fn validate(report: &str) -> Result<(), String> {
    validate_with(SCHEMA, report)
}

/// Checks a document against a schema of the same keywords.
pub fn validate_with(schema: &str, report: &str) -> Result<(), String> {
    let root: Value = serde_json::from_str(schema).map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_str(report).map_err(|e| e.to_string())?;
    against(&root, &root, &value, "$")
}

fn kind_is(value: &Value, kind: &str) -> bool {
    match kind {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "string" => value.is_string(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        _ => false,
    }
}

fn against(root: &Value, schema: &Value, value: &Value, at: &str) -> Result<(), String> {
    let fail = |what: &str| Err(format!("{at}: {what}, found {value}"));
    let schema = schema.as_object().ok_or("a schema is not an object")?;
    for (keyword, want) in schema {
        match keyword.as_str() {
            "$ref" => {
                let pointer = want.as_str().and_then(|r| r.strip_prefix('#'));
                let target = pointer.and_then(|p| root.pointer(p));
                against(root, target.ok_or("an unresolved $ref")?, value, at)?;
            }
            "type" => {
                let kinds = match want {
                    Value::Array(kinds) => kinds.clone(),
                    one => vec![one.clone()],
                };
                let ok = kinds
                    .iter()
                    .any(|k| k.as_str().is_some_and(|k| kind_is(value, k)));
                if !ok {
                    return fail("wrong type");
                }
            }
            "const" if value != want => return fail("not the constant"),
            "enum" if !want.as_array().is_some_and(|w| w.contains(value)) => {
                return fail("not one of the values");
            }
            "minimum" => {
                let minimum = want.as_f64().ok_or("a bad minimum")?;
                if value.as_f64().is_some_and(|n| n < minimum) {
                    return fail("below the minimum");
                }
            }
            "maximum" => {
                let maximum = want.as_f64().ok_or("a bad maximum")?;
                if value.as_f64().is_some_and(|n| n > maximum) {
                    return fail("above the maximum");
                }
            }
            "minItems" | "maxItems" => {
                let limit = want.as_u64().ok_or("a bad limit")?;
                if let Some(list) = value.as_array() {
                    let length = list.len() as u64;
                    if (keyword == "minItems" && length < limit)
                        || (keyword == "maxItems" && length > limit)
                    {
                        return fail("wrong length");
                    }
                }
            }
            "items" => {
                for (i, item) in value.as_array().into_iter().flatten().enumerate() {
                    against(root, want, item, &format!("{at}[{i}]"))?;
                }
            }
            "required" => {
                if let Some(object) = value.as_object() {
                    for key in want.as_array().into_iter().flatten() {
                        if !key.as_str().is_some_and(|k| object.contains_key(k)) {
                            return fail(&format!("missing {key}"));
                        }
                    }
                }
            }
            "anyOf" => {
                let any = want.as_array().ok_or("a bad anyOf")?;
                if !any.iter().any(|sub| against(root, sub, value, at).is_ok()) {
                    return fail("none of the forms");
                }
            }
            "properties" => {
                for (key, inner) in value.as_object().into_iter().flatten() {
                    if let Some(sub) = want.get(key) {
                        against(root, sub, inner, &format!("{at}.{key}"))?;
                    }
                }
            }
            "additionalProperties" => {
                let named = schema.get("properties");
                for (key, inner) in value.as_object().into_iter().flatten() {
                    if named.and_then(|p| p.get(key)).is_some() {
                        continue;
                    }
                    if want == &Value::Bool(false) {
                        return fail(&format!("unexpected key {key}"));
                    }
                    against(root, want, inner, &format!("{at}.{key}"))?;
                }
            }
            "const" | "enum" => {}
            other if ANNOTATIONS.contains(&other) => {}
            other => return Err(format!("unknown schema keyword {other}")),
        }
    }
    Ok(())
}
