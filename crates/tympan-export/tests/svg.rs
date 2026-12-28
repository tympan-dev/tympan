//! The SVG writer: golden files, decimals, ids, escaping and well-formedness.
//!
//! `TYMPAN_BLESS=1 cargo test -p tympan-export` rewrites the golden files.

mod svg_support;

use std::collections::BTreeSet;

use svg_support::*;
use tympan_export::{SvgError, SvgOptions, decimal, svg};
use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::geom::Point;
use tympan_model::kit::{FontId, Rgb8};
use tympan_model::text::{FontInstance, Part};

fn golden(name: &str, drawing: &Drawing) {
    let written = write(drawing);
    let path = format!("{}/tests/golden/{name}.svg", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("TYMPAN_BLESS").is_some() {
        std::fs::write(&path, &written).unwrap();
    }
    let kept = std::fs::read_to_string(&path).unwrap();
    assert_eq!(written, kept, "{name}.svg changed");
    parse(&written).unwrap();
}

#[test]
fn golden_files() {
    golden("rect", &drawing(vec![a_box()]));
    golden("route", &drawing(vec![a_route()]));
    golden("arrowhead", &drawing(vec![an_arrowhead()]));
    golden("text", &drawing(vec![a_line_of_text()]));
    golden("symbol", &drawing(vec![a_symbol()]));
    golden("everything", &everything());
}

#[test]
fn the_same_inputs_give_the_same_bytes() {
    assert_eq!(write(&everything()), write(&everything()));
}

#[test]
fn decimals_are_exact_and_short() {
    for (subunits, written) in [
        (0, "0"),
        (1, "0.0009765625"),
        (512, "0.5"),
        (1024, "1"),
        (1536, "1.5"),
        (-1, "-0.0009765625"),
        (-512, "-0.5"),
        (-1536, "-1.5"),
        (i32::MAX, "2097151.9990234375"),
        (i32::MIN, "-2097152"),
    ] {
        assert_eq!(decimal(subunits), written);
    }
}

/// Reads a decimal back into sub-units, refusing anything inexact or not in shortest form.
fn parse_decimal(text: &str) -> i128 {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text),
    };
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    assert!(!part.ends_with('0') && !(digits.contains('.') && part.is_empty()));
    let scale = 10_i128.pow(u32::try_from(part.len()).unwrap());
    let part: i128 = if part.is_empty() {
        0
    } else {
        part.parse().unwrap()
    };
    let numerator = (whole.parse::<i128>().unwrap() * scale + part) * 1024;
    assert_eq!(numerator % scale, 0, "{text} is not a whole sub-unit");
    sign * (numerator / scale)
}

#[test]
fn decimals_round_trip() {
    let around = |v: i32| (-1100..=1100).map(move |d: i32| v.saturating_add(d));
    let swept = (i32::MIN..=i32::MAX).step_by(1_000_003);
    for v in around(0)
        .chain(around(i32::MIN))
        .chain(around(i32::MAX))
        .chain(swept)
    {
        assert_eq!(parse_decimal(&decimal(v)), i128::from(v));
    }
}

/// Every id, after checking that every reference names one of them.
fn ids(document: &str) -> BTreeSet<String> {
    let root = parse(document).unwrap();
    let mut defined = BTreeSet::new();
    for element in root.all() {
        if let Some(id) = element.get("id") {
            assert!(defined.insert(id.to_owned()), "{id} defined twice");
        }
    }
    for element in root.all() {
        for (key, value) in &element.attributes {
            let target = if key == "href" {
                Some(value.strip_prefix('#').expect("a local reference"))
            } else {
                value
                    .strip_prefix("url(#")
                    .and_then(|v| v.strip_suffix(')'))
            };
            if let Some(target) = target {
                assert!(defined.contains(target), "{target} is not defined");
            }
        }
    }
    defined
}

fn with_prefix(prefix: &str) -> BTreeSet<String> {
    let bytes = svg(&everything(), &Blocks, &options(prefix)).unwrap();
    ids(&String::from_utf8(bytes).unwrap())
}

#[test]
fn different_prefixes_share_no_id() {
    // Pairs that a careless encoding would merge.
    let prefixes = [
        "a", "b", "a-g0", "", "_-", "1", "_-1", "a b", "a_20_b", "x\")", "é",
    ];
    let mut seen = BTreeSet::new();
    for prefix in prefixes {
        let found = with_prefix(prefix);
        assert_eq!(found.len(), 4, "three glyphs and a gradient");
        for id in found {
            assert!(
                id.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)),
                "{id}"
            );
            assert!(seen.insert(id.clone()), "{id} from {prefix:?} is shared");
        }
    }
}

#[test]
fn each_glyph_and_gradient_is_defined_once() {
    let mut twice = everything();
    twice.ops.extend([a_line_of_text(), a_symbol()]);
    let written = write(&twice);
    assert_eq!(written.matches("<path id=").count(), 3);
    assert_eq!(written.matches("<linearGradient").count(), 1);
    // The blank glyph is neither defined nor used.
    assert_eq!(written.matches("<use ").count(), 10);
    ids(&written);
}

#[test]
fn selectable_text_embeds_woff2_and_stays_self_contained() {
    let options = SvgOptions {
        title: "t",
        desc: "d",
        id_prefix: "sel",
        paper: true,
        selectable_text: true,
    };
    let first = svg(&everything(), &Blocks, &options).unwrap();
    let second = svg(&everything(), &Blocks, &options).unwrap();
    assert_eq!(first, second);
    let written = String::from_utf8(first).unwrap();
    assert!(written.contains("<style>\n@font-face{"));
    assert!(written.contains("data:font/woff2;base64,"));
    assert!(written.contains("<text "));
    assert!(!written.contains("<use "));
    assert!(!written.contains("url(http") && !written.contains("href=\"http"));
    let root = parse(&written).unwrap();
    assert_eq!(root.get("role"), Some("img"));
    let allowed = [
        "svg",
        "title",
        "desc",
        "defs",
        "style",
        "path",
        "linearGradient",
        "stop",
        "rect",
        "g",
        "text",
        "tspan",
    ];
    for element in root.all() {
        assert!(allowed.contains(&element.name.as_str()), "{}", element.name);
        assert!(element.attributes.iter().all(|(k, _)| !k.starts_with("on")));
    }
}

#[test]
fn words_are_escaped() {
    let hostile = "<script>alert(\"1\")</script> & 'x' ]]> \r\u{0}\u{fffe}";
    let options = SvgOptions {
        title: hostile,
        desc: hostile,
        id_prefix: "\"/><script>",
        paper: true,
        selectable_text: false,
    };
    let written = String::from_utf8(svg(&everything(), &Blocks, &options).unwrap()).unwrap();
    assert!(!written.contains("<script"));
    assert!(written.contains("&lt;script&gt;alert(&quot;1&quot;)"));
    let root = parse(&written).unwrap();
    let title = &root.children[0];
    assert_eq!(title.name, "title");
    assert_eq!(
        title.text,
        "<script>alert(\"1\")</script> & 'x' ]]> \r\u{fffd}\u{fffd}"
    );
    assert_eq!(root.children[1].name, "desc");
}

#[test]
fn the_document_needs_nothing_from_outside() {
    let written = write(&everything());
    let root = parse(&written).unwrap();
    assert_eq!(root.get("role"), Some("img"));
    assert_eq!(root.get("viewBox"), Some("0 0 320 248"));
    let allowed = [
        "svg",
        "title",
        "desc",
        "defs",
        "path",
        "linearGradient",
        "stop",
        "rect",
        "g",
        "use",
    ];
    for element in root.all() {
        assert!(allowed.contains(&element.name.as_str()), "{}", element.name);
        assert_eq!(element.get("style"), None);
        assert_eq!(element.get("class"), None);
        assert!(element.attributes.iter().all(|(k, _)| !k.starts_with("on")));
    }
}

#[test]
fn a_missing_outline_is_an_error_not_a_gap() {
    let mut op: Op = a_line_of_text();
    if let OpKind::Glyphs { line, .. } = &mut op.kind
        && let Part::Run { run, .. } = &mut line.parts[0]
    {
        run.glyphs[2].id = 99;
    }
    assert_eq!(
        svg(&drawing(vec![op]), &Blocks, &options("t")),
        Err(SvgError::MissingOutline {
            instance: FontInstance {
                font: FontId(0),
                weight: 500,
                optical_size: 24 * U,
            },
            glyph: 99,
        })
    );
}

#[test]
fn the_xml_reader_refuses_broken_documents() {
    for broken in [
        "<a><b></a></b>",
        "<a x=1/>",
        "<a x=\"1\" x=\"2\"/>",
        "<a>&nbsp;</a>",
        "<a>& </a>",
        "<a/><b/>",
        "<a x=\"<\"/>",
        "<a>",
    ] {
        assert!(parse(broken).is_err(), "{broken}");
    }
}

/// Without the paper an entry is drawn through a mask only where a later one parts it.
#[test]
fn what_parts_is_a_mask_on_what_lies_under_it() {
    let dot = |x: i32, radius: i32, parts| Op {
        item: 0,
        parts,
        kind: OpKind::Dot {
            centre: Point {
                x: x * U,
                y: 20 * U,
            },
            radius: radius * U,
            color: Rgb8 { r: 1, g: 2, b: 3 },
            group: 0,
        },
    };
    let whole = drawing(vec![
        dot(20, 6, false),
        dot(80, 6, false),
        dot(28, 8, true),
        dot(28, 6, false),
    ]);
    let bare = SvgOptions {
        paper: false,
        ..options("t1")
    };
    let written = |d: &Drawing| String::from_utf8(svg(d, &Blocks, &bare).unwrap()).unwrap();
    let text = written(&whole);
    parse(&text).unwrap();
    assert_eq!(text.matches("<mask ").count(), 1);
    assert!(text.contains(
        "<rect width=\"320\" height=\"248\" fill=\"#ffffff\"/>\n\
         <circle cx=\"28\" cy=\"20\" r=\"8\" fill=\"#000000\"/>\n</mask>"
    ));
    let (_, body) = text.split_once("</defs>").unwrap();
    assert_eq!(
        body,
        "\n<g mask=\"url(#t1-m0)\">\n\
         <circle cx=\"20\" cy=\"20\" r=\"6\" fill=\"#010203\"/>\n</g>\n\
         <circle cx=\"80\" cy=\"20\" r=\"6\" fill=\"#010203\"/>\n\
         <circle cx=\"28\" cy=\"20\" r=\"6\" fill=\"#010203\"/>\n</svg>\n"
    );
    // With the paper the parting is painted, and a drawing without one never has a mask.
    assert_eq!(write(&whole).matches("<circle").count(), 4);
    assert!(!written(&everything()).contains("mask"));
}
