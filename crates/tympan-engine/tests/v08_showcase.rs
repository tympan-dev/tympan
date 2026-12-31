//! End-to-end `0.8.0` integration tests exercising Surface v2, Kit v2.1, `slots` compartment
//! cards (`#88`), hermetic pack imports + parametric shapes (`#427`, `#233`), `[zone.*]`
//! backdrops, `[callout.*]` anchored captions, framed `[key]` cards (`#426`), and certified
//! curved / direct / quiet / whisker edges (`#428`).

use tympan_engine::{Options, Want, run};
use tympan_model::diag::Code;
use tympan_model::scale::Scale;

#[test]
fn full_v08_figure_passes_kernel_and_renders_svg_and_png() {
    let src = r#"
[figure]
title = "Herbarium Processing Pipeline"
subtitle = "Intake, verification, and archival fabric"
target = "wide"
imports = ["editorial"]
areas = """
  intake  pipeline  vault_a  key
  intake  pipeline  dots     key
  intake  pipeline  vault_b  .
"""
edges = '''
  intake -> pipeline.validate: "specimens" [color = "blue"]
  pipeline.verify ~> vault_a: "curate" [color = "cyan"]
  pipeline.index -> vault_b: "replica" [route = "direct", color = "cyan"]
  vault_a -- vault_b [quiet = true]
'''

[box.intake]
label = "Field Intake"
note = "Batch scanner"
use = "service_card"
shape = "parallelogram"
color = "blue"

[box.pipeline]
label = "Curator Engine"
heading = "banner"
footer = "p99 < 80 ms"
border = "dashed"
surface = "card"
color = "blue"
slots = '''
  validate: "Schema check" [meta = "sync", color = "blue", surface = "tint"]
  ---
  verify: "Taxonomy verify" [meta = "async"]
  index: "Catalog index" [meta = "batch"]
  ... 3 more stages
'''

[box.vault_a]
label = "Primary Vault"
use = "vault"
color = "cyan"
copies = 2

[box.dots]
kind = "ellipsis"

[box.vault_b]
label = "Cold Archive"
use = "vault"
color = "cyan"

[zone.archive_fabric]
over = ["vault_a", "vault_b"]
shape = "cloud-backdrop"
use = "soft_zone"
color = "cyan"
label = "Archive Fabric"
footer = "3-region replication"

[callout.vault_note]
to = "pipeline"
side = "s"
label = "Immutable snapshots"
leader = true

[key]
title = "Legend"
surface = "card"
columns = 1

[[key.entry]]
color = "blue"
label = "Intake & curation"

[[key.entry]]
color = "cyan"
label = "Archival storage"
"#;

    let svg_opts = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    // Below the vault the callout's line would run through the footer of the zone.
    let struck = src.replace("to = \"pipeline\"", "to = \"vault_b\"");
    let struck = run("herbarium.toml", struck.as_bytes(), None, &svg_opts);
    assert!(struck.artifact.is_none());
    let codes: Vec<String> = struck
        .report
        .findings()
        .diagnostics
        .as_slice()
        .iter()
        .map(|d| d.code().to_string())
        .collect();
    assert_eq!(codes, ["G008"]);

    let out_svg = run("herbarium.toml", src.as_bytes(), None, &svg_opts);
    assert!(
        out_svg.report.ok(),
        "expected ok SVG report, diagnostics: {:?}",
        out_svg.report.findings().diagnostics.as_slice()
    );
    let svg = out_svg.artifact.expect("must emit SVG");
    let svg_str = std::str::from_utf8(&svg).expect("valid utf8 svg");
    assert!(svg_str.contains("<svg"), "valid svg root");
    assert!(
        svg_str.contains("stroke-dasharray="),
        "dashed curve rendered"
    );

    let png_opts = Options {
        theme: "",
        want: Want::Png {
            width: Some(1120),
            scale: Scale::ONE,
            upscale: false,
        },
        geometry: false,
    };
    let out_png = run("herbarium.toml", src.as_bytes(), None, &png_opts);
    assert!(
        out_png.report.ok(),
        "expected ok PNG report, diagnostics: {:?}",
        out_png.report.findings().diagnostics.as_slice()
    );
    let png = out_png.artifact.expect("must emit PNG");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "valid png signature");
}

#[test]
fn malformed_imported_shape_is_refused_with_k011() {
    let src = r#"
[figure]
areas = "a"

[shape.broken_slot]
sizing = { kind = "nine_slice", insets = [0, 0, 0, 0] }
path = "M 0 0 L {W} 0 L {W} {H} L 0 {H} Z"
ports = { n = "all", e = "all", s = "all", w = "all" }

[box.a]
shape = "broken_slot"
label = "Unsafe"
"#;
    let out = run(
        "bad_shape.toml",
        src.as_bytes(),
        None,
        &Options {
            theme: "",
            want: Want::ReportOnly,
            geometry: false,
        },
    );
    assert!(!out.report.ok());
    assert!(
        out.report
            .findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::K011),
        "expected K011, got {:?}",
        out.report.findings().diagnostics.as_slice()
    );
}
