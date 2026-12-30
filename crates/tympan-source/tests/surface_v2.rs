//! Integration tests for Surface v2 syntax (`#425`), unified `slots` cards (`#88`),
//! hermetic pack imports (`#427`), and declarative shapes (`#233`).

use std::collections::BTreeMap;

use tympan_model::chart::NoData;
use tympan_model::diag::Code;
use tympan_model::figure::{BoxContentKind, HeadingMode, JoinStyle, RouteStyle, Side, Surface};
use tympan_model::pack::PackFiles;
use tympan_model::shape_pack::audit_template;
use tympan_source::{parse, parse_with_packs};

struct MemPacks(BTreeMap<String, Vec<u8>>);

impl PackFiles for MemPacks {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned()
    }
}

#[test]
fn parses_surface_v2_edges_slots_zones_callouts_key_and_editorial_pack() {
    let src = r#"
[figure]
title = "Order Pipeline"
subtitle = "End-to-end fulfillment topology"
target = "wide"
imports = ["editorial"]
areas = """
  client  sub    key
  client  store  dots
"""
edges = '''
  client -> sub.item_a: "submit" [color = "blue"]
  sub.item_b ~> store: "archive" [bow = "n", join = "whisker"]
  client -- store [quiet = true]
'''

[box.client]
use = "service_card"
shape = "parallelogram"
color = "blue"
copies = 2

[box.sub]
label = "Fulfillment"
heading = "banner"
footer = "SLA < 120ms"
border = "dashed"
surface = "wash"
slots = '''
  item_a: "Validate" [meta = "sync", color = "blue", surface = "tint"]
  ---
  item_b: "Dispatch" [meta = "async"]
  ... 4 more stages
'''

[box.store]
use = "vault"
color = "teal"

[box.dots]
kind = "ellipsis"

[zone.cloud_net]
over = ["client", "store"]
shape = "cloud-backdrop"
use = "soft_zone"
label = "Edge fabric"
footer = "Multi-region"

[callout.note_store]
to = "store"
side = "s"
label = "Replicated across 3 zones"
leader = true

[key]
title = "Legend"
surface = "card"
columns = 2

[[key.entry]]
color = "blue"
role = "primary"
surface = "tint"
label = "Active path"

[[key.entry]]
color = "teal"
label = "Storage"
"#;

    let fig = parse("test.toml", src.as_bytes()).expect("must parse");
    assert_eq!(
        fig.header.subtitle.as_ref().map(|s| s.value.as_str()),
        Some("End-to-end fulfillment topology")
    );
    assert!(
        fig.settings
            .target
            .as_ref()
            .is_some_and(|t| t.screen.is_some())
    );
    assert!(!fig.imports.digest.is_empty());
    assert!(
        fig.imports
            .shapes
            .contains_key(&tympan_model::id::Name::new("parallelogram").expect("n"))
    );
    assert!(
        fig.imports
            .shapes
            .contains_key(&tympan_model::id::Name::new("cloud-backdrop").expect("n"))
    );

    // Audit every shape loaded from built-in `packs/editorial.toml` with the proved kernel.
    for (name, tmpl) in &fig.imports.shapes {
        let audit = audit_template(tmpl);
        assert!(
            audit.is_empty(),
            "editorial shape `{name}` failed kernel audit: {audit:?}"
        );
    }

    // Check `use = "service_card"` preset merge on `client`.
    let client = fig
        .boxes
        .iter()
        .find(|b| b.name.value.as_str() == "client")
        .expect("client");
    assert_eq!(
        client.look.surface.as_ref().map(|s| s.value),
        Some(Surface::Card)
    );
    assert_eq!(client.look.accent.as_ref().map(|s| s.value), Some(Side::W));
    assert_eq!(client.look.copies.as_ref().map(|c| c.value), Some(2));
    assert_eq!(
        client.look.custom_shape.as_ref().map(|s| s.value.as_str()),
        Some("parallelogram")
    );

    // Check `sub` slots + heading_mode + footer.
    let sub = fig
        .boxes
        .iter()
        .find(|b| b.name.value.as_str() == "sub")
        .expect("sub");
    assert_eq!(
        sub.inside.heading_mode.as_ref().map(|m| m.value),
        Some(HeadingMode::Banner)
    );
    assert_eq!(
        sub.inside.footer.as_ref().map(|f| f.value.as_str()),
        Some("SLA < 120ms")
    );
    let slots = sub.inside.slots.as_ref().expect("slots");
    assert_eq!(slots.rows.len(), 4);

    // Check `dots` ellipsis box.
    let dots = fig
        .boxes
        .iter()
        .find(|b| b.name.value.as_str() == "dots")
        .expect("dots");
    assert_eq!(dots.inside.kind, BoxContentKind::Ellipsis);

    // Check synthesized grid-placed `key` box and `[key]` card settings.
    assert!(fig.decor.key_card.in_grid);
    assert_eq!(
        fig.decor.key_card.title.as_ref().map(|t| t.value.as_str()),
        Some("Legend")
    );
    assert_eq!(
        fig.decor.key_card.columns.as_ref().map(|c| c.value),
        Some(2)
    );
    assert_eq!(fig.decor.key.len(), 2);
    assert!(fig.boxes.iter().any(|b| b.is_key));

    // Check `[zone.*]` and `[callout.*]`.
    assert_eq!(fig.decor.zones.len(), 1);
    assert_eq!(fig.decor.zones[0].over.len(), 2);
    assert_eq!(
        fig.decor.zones[0].surface.as_ref().map(|s| s.value),
        Some(Surface::Wash)
    );
    assert_eq!(fig.decor.callouts.len(), 1);
    assert!(fig.decor.callouts[0].leader);

    // Check `edges = '''...'''` parsed 3 edges with curve, whisker, quiet tie, and slot ports.
    assert_eq!(fig.edges.len(), 3);
    assert_eq!(fig.edges[0].to.value.as_str(), "sub");
    assert_eq!(
        fig.edges[0].to_end.row.as_ref().map(|r| r.value.as_str()),
        Some("item_a")
    );
    assert_eq!(
        fig.edges[1].routing.style.as_ref().map(|r| r.value),
        Some(RouteStyle::Curve)
    );
    assert_eq!(
        fig.edges[1].routing.join.as_ref().map(|j| j.value),
        Some(JoinStyle::Whisker)
    );
    assert_eq!(
        fig.edges[1].from_end.row.as_ref().map(|r| r.value.as_str()),
        Some("item_b")
    );
    assert!(fig.edges[2].look.quiet);
}

#[test]
fn refuses_missing_pack_s032_cycle_s033_and_bad_digest_s034() {
    // S032: missing pack
    let src_missing = r#"
[figure]
imports = ["packs/does-not-exist.toml"]
areas = "a"
[box.a]
"#;
    let err = parse("test.toml", src_missing.as_bytes()).expect_err("must fail with S032");
    assert!(err.iter().any(|d| d.code() == Code::S032), "got {err:?}");

    // S033: import cycle A -> B -> A
    let mut files = BTreeMap::new();
    files.insert(
        "a.toml".to_owned(),
        b"pack = 1\nimports = [\"b.toml\"]\n".to_vec(),
    );
    files.insert(
        "b.toml".to_owned(),
        b"pack = 1\nimports = [\"a.toml\"]\n".to_vec(),
    );
    let src_cycle = r#"
[figure]
imports = ["a.toml"]
areas = "a"
[box.a]
"#;
    let err = parse_with_packs("test.toml", src_cycle.as_bytes(), &NoData, &MemPacks(files))
        .expect_err("must fail with S033");
    assert!(err.iter().any(|d| d.code() == Code::S033), "got {err:?}");

    // S034: digest mismatch
    let mut files2 = BTreeMap::new();
    files2.insert("p.toml".to_owned(), b"pack = 1\n".to_vec());
    let src_digest = r#"
[figure]
imports = [{ path = "p.toml", sha256 = "0000000000000000000000000000000000000000000000000000000000000000" }]
areas = "a"
[box.a]
"#;
    let err = parse_with_packs(
        "test.toml",
        src_digest.as_bytes(),
        &NoData,
        &MemPacks(files2),
    )
    .expect_err("must fail with S034");
    assert!(err.iter().any(|d| d.code() == Code::S034), "got {err:?}");
}

#[test]
fn parses_chained_and_list_edges_in_edges_block() {
    let src = r#"
[figure]
areas = """
  a b c
  d e .
"""
edges = '''
  a -> b -> c: "flow"
  a -> [d, e] [color = "teal"]
  d <-> e
'''
[box.a]
[box.b]
[box.c]
[box.d]
[box.e]
"#;
    let fig = parse("test.toml", src.as_bytes()).expect("must parse");
    assert_eq!(fig.edges.len(), 5);
    assert_eq!(fig.edges[0].from.value.as_str(), "a");
    assert_eq!(fig.edges[0].to.value.as_str(), "b");
    assert_eq!(fig.edges[1].from.value.as_str(), "b");
    assert_eq!(fig.edges[1].to.value.as_str(), "c");
    assert_eq!(fig.edges[2].to.value.as_str(), "d");
    assert_eq!(fig.edges[3].to.value.as_str(), "e");
    assert!(fig.edges[4].from_end.head.is_some());
}
