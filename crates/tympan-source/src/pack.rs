//! Hermetic pack loader (`imports`, `[preset.*]`, `[component.*]`, `[shape.<name>]`)
//! ([shape libraries RFC], #427, #233).
//!
//! Zero filesystem I/O: external pack files are read through [`PackFiles`] supplied by the CLI.
//! Built-in `"editorial"` pack is embedded directly from `packs/editorial.toml`.

use std::collections::{BTreeMap, BTreeSet};

use toml::de::{DeTable, DeValue};
use tympan_model::diag::Code;
use tympan_model::geom::Insets;
use tympan_model::id::Name;
use tympan_model::pack::{
    ComponentDecl, ImportSpec, Pack, PackFiles, PresetDecl, PresetValue, ShapePortRule, ShapePorts,
    ShapeSizing, ShapeTemplate,
};
use tympan_model::span::{Located, Span};

use crate::MAX_BYTES;
use crate::read::entries;
use crate::sink::{Sink, quote};

/// Maximum import DAG depth.
pub const MAX_IMPORT_DEPTH: usize = 4;

/// Built-in official editorial shape & preset pack (`packs/editorial.toml`).
pub const EDITORIAL_PACK_BYTES: &[u8] = include_bytes!("../../../packs/editorial.toml");

/// Resolves a figure's `imports` list into a merged [`Pack`] (shapes, presets, components) plus
/// a combined deterministic digest string for `md check`.
pub(crate) fn load_imports(sink: &mut Sink, imports: &[ImportSpec], packs: &dyn PackFiles) -> Pack {
    let mut merged = Pack::default();
    let mut budget = MAX_BYTES;
    let mut stack = BTreeSet::new();
    let mut digest_inputs = Vec::new();
    for spec in imports {
        load_one(
            sink,
            spec,
            packs,
            0,
            &mut budget,
            &mut stack,
            &mut merged,
            &mut digest_inputs,
        );
    }
    if !digest_inputs.is_empty() {
        let joined = digest_inputs.join("|");
        merged.digest = sha256_hex(joined.as_bytes());
    }
    merged
}

#[expect(clippy::too_many_arguments, reason = "recursive DAG loader state")]
fn load_one(
    sink: &mut Sink,
    spec: &ImportSpec,
    packs: &dyn PackFiles,
    depth: usize,
    budget: &mut usize,
    stack: &mut BTreeSet<String>,
    out: &mut Pack,
    digest_inputs: &mut Vec<String>,
) {
    let path = spec.path.value.as_str();
    let span = spec.path.span;
    let field_path = spec.path.path.as_str();

    if depth >= MAX_IMPORT_DEPTH {
        sink.error(Code::S033, None, Some(field_path), span, || {
            format!("Import {path} exceeds maximum depth of {MAX_IMPORT_DEPTH}.")
        });
        return;
    }
    if path.contains("://") || path.starts_with('/') || path.starts_with('\\') {
        sink.error(Code::S032, None, Some(field_path), span, || {
            format!(
                "Import {} must be a local relative path or built-in pack name.",
                quote(path)
            )
        });
        return;
    }
    if !stack.insert(path.to_owned()) {
        sink.error(Code::S033, None, Some(field_path), span, || {
            format!("Cyclic import involving {}.", quote(path))
        });
        return;
    }

    let bytes = if path == "editorial" {
        Some(EDITORIAL_PACK_BYTES.to_vec())
    } else {
        packs.read(path)
    };

    let Some(bytes) = bytes else {
        sink.error(Code::S032, None, Some(field_path), span, || {
            format!("Imported pack {} could not be read.", quote(path))
        });
        stack.remove(path);
        return;
    };

    if bytes.len() > *budget {
        sink.error(Code::S033, None, Some(field_path), span, || {
            format!("Imported packs exceed the {MAX_BYTES}-byte combined size budget.")
        });
        *budget = 0;
        stack.remove(path);
        return;
    }
    *budget = budget.saturating_sub(bytes.len());

    let actual_digest = sha256_hex(&bytes);
    if let Some(pinned) = &spec.sha256 {
        let want = pinned
            .value
            .strip_prefix("sha256:")
            .unwrap_or(&pinned.value);
        if !want.eq_ignore_ascii_case(&actual_digest) {
            sink.error(Code::S034, None, Some(&pinned.path), pinned.span, || {
                format!(
                    "Imported pack {} has sha256:{actual_digest}, expected {}.",
                    quote(path),
                    quote(&pinned.value)
                )
            });
            stack.remove(path);
            return;
        }
    }
    digest_inputs.push(format!("{path}:{actual_digest}"));

    let Ok(text) = std::str::from_utf8(&bytes) else {
        sink.error(Code::S001, None, Some(field_path), span, || {
            format!("Imported pack {} is not valid UTF-8.", quote(path))
        });
        stack.remove(path);
        return;
    };

    let Ok(root) = DeTable::parse(text) else {
        sink.error(Code::S002, None, Some(field_path), span, || {
            format!("Imported pack {} is not valid TOML.", quote(path))
        });
        stack.remove(path);
        return;
    };

    // Recursively load any transitive `imports = [...]` inside the pack (DAG-checked by `stack`).
    for (key, _, node) in entries(root.get_ref()) {
        if key == "imports"
            && let Some(arr) = node.value.as_array()
        {
            for el in arr {
                let sub_spec = if let Some(s) = el.get_ref().as_str() {
                    Some(ImportSpec {
                        path: Located::new(s.to_owned(), span, field_path.to_owned()),
                        sha256: None,
                    })
                } else if let Some(tbl) = el.get_ref().as_table() {
                    let mut p = None;
                    let mut sha = None;
                    for (tk, _, tv) in entries(tbl) {
                        if tk == "path"
                            && let Some(s) = tv.value.as_str()
                        {
                            p = Some(Located::new(s.to_owned(), span, field_path.to_owned()));
                        } else if tk == "sha256"
                            && let Some(s) = tv.value.as_str()
                        {
                            sha = Some(Located::new(s.to_owned(), span, field_path.to_owned()));
                        }
                    }
                    p.map(|path| ImportSpec { path, sha256: sha })
                } else {
                    None
                };
                if let Some(sub) = sub_spec {
                    load_one(
                        sink,
                        &sub,
                        packs,
                        depth.saturating_add(1),
                        budget,
                        stack,
                        out,
                        digest_inputs,
                    );
                }
            }
        }
    }

    let parsed = parse_pack_table(sink, root.get_ref(), field_path, span);
    for (name, shape) in parsed.shapes {
        out.shapes.insert(name, shape);
    }
    for (name, preset) in parsed.presets {
        out.presets.insert(name, preset);
    }
    for (name, comp) in parsed.components {
        out.components.insert(name, comp);
    }
    stack.remove(path);
}

/// Parses `[shape.*]`, `[preset.*]`, and `[component.*]` tables from a pack or root figure table.
pub(crate) fn parse_pack_table(
    sink: &mut Sink,
    root: &DeTable<'_>,
    origin_path: &str,
    origin_span: Span,
) -> Pack {
    let mut pack = Pack::default();
    let top = entries(root);
    for (key, _, node) in top {
        match key {
            "shape" => {
                if let Some(tbl) = node.value.as_table() {
                    for (name_str, name_span, shape_node) in entries(tbl) {
                        let Some(name) = Name::new(name_str) else {
                            sink.error(
                                Code::S005,
                                Some(name_str),
                                Some(origin_path),
                                name_span,
                                || format!("Invalid shape name {}.", quote(name_str)),
                            );
                            continue;
                        };
                        if let Some(stbl) = shape_node.value.as_table()
                            && let Some(tpl) = parse_shape_template(
                                sink,
                                name.clone(),
                                stbl,
                                origin_path,
                                shape_node.span,
                            )
                        {
                            pack.shapes.insert(name, tpl);
                        }
                    }
                }
            }
            "preset" => {
                if let Some(tbl) = node.value.as_table() {
                    for (name_str, name_span, preset_node) in entries(tbl) {
                        let Some(name) = Name::new(name_str) else {
                            sink.error(
                                Code::S005,
                                Some(name_str),
                                Some(origin_path),
                                name_span,
                                || format!("Invalid preset name {}.", quote(name_str)),
                            );
                            continue;
                        };
                        if let Some(ptbl) = preset_node.value.as_table() {
                            pack.presets.insert(name, parse_preset(ptbl));
                        }
                    }
                }
            }
            "component" => {
                if let Some(tbl) = node.value.as_table() {
                    for (name_str, name_span, comp_node) in entries(tbl) {
                        let Some(name) = Name::new(name_str) else {
                            sink.error(
                                Code::S005,
                                Some(name_str),
                                Some(origin_path),
                                name_span,
                                || format!("Invalid component name {}.", quote(name_str)),
                            );
                            continue;
                        };
                        if let Some(ctbl) = comp_node.value.as_table()
                            && let Some(comp) = parse_component(ctbl)
                        {
                            pack.components.insert(name, comp);
                        }
                    }
                }
            }
            _ => {
                let _ = origin_span;
            }
        }
    }
    pack
}

fn parse_preset(tbl: &DeTable<'_>) -> PresetDecl {
    let mut out = PresetDecl::default();
    for (k, _, v) in entries(tbl) {
        match v.value {
            DeValue::String(s) => {
                out.entries
                    .insert(k.to_owned(), PresetValue::String(s.to_string()));
            }
            DeValue::Integer(n) => {
                if let Ok(i) = n.as_str().parse::<i64>() {
                    out.entries.insert(k.to_owned(), PresetValue::Int(i));
                }
            }
            DeValue::Boolean(b) => {
                out.entries.insert(k.to_owned(), PresetValue::Bool(*b));
            }
            _ => {}
        }
    }
    out
}

fn parse_component(tbl: &DeTable<'_>) -> Option<ComponentDecl> {
    let mut params = Vec::new();
    let mut areas = None;
    let mut boxes = BTreeMap::new();
    let mut edges = None;
    for (k, _, v) in entries(tbl) {
        match k {
            "params" => {
                if let Some(arr) = v.value.as_array() {
                    for el in arr {
                        if let Some(s) = el.get_ref().as_str() {
                            params.push(s.to_owned());
                        }
                    }
                }
            }
            "areas" => {
                if let Some(s) = v.value.as_str() {
                    areas = Some(s.to_owned());
                }
            }
            "edges" => {
                if let Some(s) = v.value.as_str() {
                    edges = Some(s.to_owned());
                }
            }
            "box" => {
                if let Some(btbl) = v.value.as_table() {
                    for (bid, _, bval) in entries(btbl) {
                        if let Some(inner) = bval.value.as_table() {
                            boxes.insert(bid.to_owned(), parse_preset(inner));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Some(ComponentDecl {
        params,
        areas: areas?,
        boxes,
        edges,
    })
}

fn parse_shape_template(
    sink: &mut Sink,
    name: Name,
    tbl: &DeTable<'_>,
    origin_path: &str,
    span: Span,
) -> Option<ShapeTemplate> {
    let mut path = None;
    let mut normalized_1000 = false;
    let mut detail = None;
    let mut sizing = ShapeSizing::NineSlice {
        insets: Insets {
            top: 10 * 1024,
            right: 14 * 1024,
            bottom: 10 * 1024,
            left: 14 * 1024,
        },
        slant: 0,
    };
    let mut ports = ShapePorts::default();

    for (k, _, v) in entries(tbl) {
        match k {
            "path" => {
                if let Some(s) = v.value.as_str() {
                    path = Some(s.to_owned());
                    normalized_1000 = false;
                }
            }
            "contour_1000" => {
                if let Some(s) = v.value.as_str() {
                    path = Some(s.to_owned());
                    normalized_1000 = true;
                }
            }
            "detail" => {
                if let Some(s) = v.value.as_str() {
                    detail = Some(s.to_owned());
                }
            }
            "sizing" => {
                if let Some(stbl) = v.value.as_table() {
                    sizing = parse_shape_sizing(stbl);
                }
            }
            "ports" => {
                if let Some(ptbl) = v.value.as_table() {
                    ports = parse_shape_ports(ptbl);
                }
            }
            _ => {}
        }
    }

    let Some(path) = path else {
        sink.error(
            Code::K005,
            Some(name.as_str()),
            Some(origin_path),
            span,
            || {
                format!(
                    "Shape '{}' must state `path` or `contour_1000`.",
                    name.as_str()
                )
            },
        );
        return None;
    };

    Some(ShapeTemplate {
        name,
        sizing,
        path,
        detail,
        normalized_1000,
        ports,
    })
}

fn parse_shape_sizing(tbl: &DeTable<'_>) -> ShapeSizing {
    let mut kind = "nine_slice";
    let mut insets = [10 * 1024, 14 * 1024, 10 * 1024, 14 * 1024];
    let mut slant = 0i32;
    let mut cap = 12 * 1024;
    let mut slot_permille = [140, 200, 860, 820];
    let mut aspect_permille = None;

    for (k, _, v) in entries(tbl) {
        match k {
            "kind" => {
                if let Some(s) = v.value.as_str() {
                    kind = match s {
                        "proportional" => "proportional",
                        "extruded" => "extruded",
                        _ => "nine_slice",
                    };
                }
            }
            "insets" => {
                if let Some(arr) = v.value.as_array() {
                    let nums: Vec<i32> = arr
                        .iter()
                        .filter_map(|e| read_subunits(e.get_ref()))
                        .collect();
                    if let [t, r, b, l] = *nums.as_slice() {
                        insets = [t, r, b, l];
                    }
                }
            }
            "slant" | "fold" => {
                if let Some(n) = read_subunits(v.value) {
                    slant = n;
                }
            }
            "cap" => {
                if let Some(n) = read_subunits(v.value) {
                    cap = n;
                }
            }
            "slot" => {
                if let Some(arr) = v.value.as_array() {
                    let nums: Vec<i32> = arr
                        .iter()
                        .filter_map(|e| read_permille(e.get_ref()))
                        .collect();
                    if let [x0, y0, x1, y1] = *nums.as_slice() {
                        slot_permille = [x0, y0, x1, y1];
                    }
                }
            }
            "aspect" => {
                if let Some(arr) = v.value.as_array() {
                    let nums: Vec<i32> = arr
                        .iter()
                        .filter_map(|e| read_permille(e.get_ref()))
                        .collect();
                    if let [lo, hi] = *nums.as_slice() {
                        aspect_permille = Some([lo, hi]);
                    }
                }
            }
            _ => {}
        }
    }

    let insets = Insets {
        top: insets[0],
        right: insets[1],
        bottom: insets[2],
        left: insets[3],
    };
    match kind {
        "proportional" => ShapeSizing::Proportional {
            slot_permille,
            aspect_permille,
        },
        "extruded" => ShapeSizing::Extruded { insets, cap },
        _ => ShapeSizing::NineSlice { insets, slant },
    }
}

fn parse_shape_ports(tbl: &DeTable<'_>) -> ShapePorts {
    let mut out = ShapePorts::default();
    for (k, _, v) in entries(tbl) {
        let rule = parse_port_rule(v.value);
        match k {
            "n" => out.n = rule,
            "e" => out.e = rule,
            "s" => out.s = rule,
            "w" => out.w = rule,
            _ => {}
        }
    }
    out
}

fn parse_port_rule(val: &DeValue<'_>) -> ShapePortRule {
    if let Some(s) = val.as_str() {
        return match s {
            "mid" => ShapePortRule::Mid,
            "slant_e" => ShapePortRule::SlantEast,
            "slant_w" => ShapePortRule::SlantWest,
            _ => ShapePortRule::All,
        };
    }
    if let Some(arr) = val.as_array()
        && arr.len() == 2
    {
        let start = read_subunits(arr[0].get_ref()).unwrap_or(0);
        let end_inset = arr[1]
            .get_ref()
            .as_str()
            .and_then(|s| {
                let inner = s.trim().strip_prefix('{')?.strip_suffix('}')?.trim();
                let (_, rhs) = inner.split_once('-')?;
                rhs.trim()
                    .parse::<i32>()
                    .ok()
                    .map(|n| n.saturating_mul(1024))
            })
            .unwrap_or(0);
        return ShapePortRule::Span { start, end_inset };
    }
    ShapePortRule::All
}

fn read_subunits(val: &DeValue<'_>) -> Option<i32> {
    match val {
        DeValue::Integer(n) => n
            .as_str()
            .parse::<i32>()
            .ok()
            .map(|v| v.saturating_mul(1024)),
        DeValue::Float(f) => crate::number::decimal(f.as_str()).ok(),
        _ => None,
    }
}

fn read_permille(val: &DeValue<'_>) -> Option<i32> {
    match val {
        DeValue::Float(f) => {
            let s = f.as_str();
            let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
            let w: i32 = whole.parse().ok()?;
            let mut f_val = 0i32;
            let mut mult = 100i32;
            for b in frac.bytes().take(3) {
                if !b.is_ascii_digit() {
                    return None;
                }
                f_val = f_val.saturating_add(i32::from(b - b'0').saturating_mul(mult));
                mult /= 10;
            }
            Some(w.saturating_mul(1000).saturating_add(f_val))
        }
        DeValue::Integer(n) => n
            .as_str()
            .parse::<i32>()
            .ok()
            .map(|v| v.saturating_mul(1000)),
        _ => None,
    }
}

/// Pure, zero-dependency FIPS 180-4 SHA-256 returning lowercase 64-char hex.
#[must_use]
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a_2f98,
        0x7137_4491,
        0xb5c0_fbcf,
        0xe9b5_dba5,
        0x3956_c25b,
        0x59f1_11f1,
        0x923f_82a4,
        0xab1c_5ed5,
        0xd807_aa98,
        0x1283_5b01,
        0x2431_85be,
        0x550c_7dc3,
        0x72be_5d74,
        0x80de_b1fe,
        0x9bdc_06a7,
        0xc19b_f174,
        0xe49b_69c1,
        0xefbe_4786,
        0x0fc1_9dc6,
        0x240c_a1cc,
        0x2de9_2c6f,
        0x4a74_84aa,
        0x5cb0_a9dc,
        0x76f9_88da,
        0x983e_5152,
        0xa831_c66d,
        0xb003_27c8,
        0xbf59_7fc7,
        0xc6e0_0bf3,
        0xd5a7_9147,
        0x06ca_6351,
        0x1429_2967,
        0x27b7_0a85,
        0x2e1b_2138,
        0x4d2c_6dfc,
        0x5338_0d13,
        0x650a_7354,
        0x766a_0abb,
        0x81c2_c92e,
        0x9272_2c85,
        0xa2bf_e8a1,
        0xa81a_664b,
        0xc24b_8b70,
        0xc76c_51a3,
        0xd192_e819,
        0xd699_0624,
        0xf40e_3585,
        0x106a_a070,
        0x19a4_c116,
        0x1e37_6c08,
        0x2748_774c,
        0x34b0_bcb5,
        0x391c_0cb3,
        0x4ed8_aa4a,
        0x5b9c_ca4f,
        0x682e_6ff3,
        0x748f_82ee,
        0x78a5_636f,
        0x84c8_7814,
        0x8cc7_0208,
        0x90be_fffa,
        0xa450_6ceb,
        0xbef9_a3f7,
        0xc671_78f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let bit_len = u64::try_from(data.len()).unwrap_or(0).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut hex = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{word:08x}");
    }
    hex
}
