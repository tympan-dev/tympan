//! Regression suite for Tympan `0.11.1` (`#441`, `#442`, `#443`, `#444` and sibling defects).

use tympan_engine::{Bare, Options, Want, run};
use tympan_model::diag::{Code, Report};
use tympan_model::scale::Scale;

fn check_figure(toml: &str, theme: &str) -> Report {
    run(
        "repro.toml",
        toml.as_bytes(),
        None,
        &Options {
            theme,
            want: Want::Bare(Bare::Svg),
            geometry: false,
        },
    )
    .report
}

fn check_snapped_png(toml: &str, theme: &str, width_px: u32) -> Report {
    run(
        "repro.toml",
        toml.as_bytes(),
        None,
        &Options {
            theme,
            want: Want::Bare(Bare::Png {
                width: Some(width_px),
                scale: Scale::ONE,
                upscale: false,
            }),
            geometry: false,
        },
    )
    .report
}

fn has_code(report: &Report, code: Code) -> bool {
    report
        .findings()
        .diagnostics
        .iter()
        .any(|d| d.code() == code)
}

#[test]
fn issue_441_accent_all_sides_service_card_banner_copies_and_slots_zero_k009() {
    let fig = r#"
[figure]
title = "Accent and Banner Chrome"
imports = ["editorial"]
areas = """
  n_box  s_box  e_box  w_box
  svc    copies slots_c slots_c
  grp    grp    grp    grp
"""

[box.n_box]
label = "North Accent"
color = "blue"
accent = "n"

[box.s_box]
label = "South Accent"
color = "jade"
accent = "s"

[box.e_box]
label = "East Accent"
color = "iris"
accent = "e"

[box.w_box]
label = "West Accent"
color = "orange"
accent = "w"

[box.svc]
label = "Service Card"
note = "From editorial pack"
use = "service_card"

[box.copies]
label = "Replicas"
color = "cyan"
copies = 2
accent = "w"

[box.slots_c]
label = "Pipeline"
color = "blue"
heading = "banner"
accent = "w"
slots = '''
  ingest: "Ingest" [meta = "40 ms"]
  verify: "Verify" [meta = "12 ms", color = "jade", surface = "tint"]
'''

[box.grp]
label = "Banner Container"
color = "iris"
heading = "banner"
areas = "child_a child_b"

[box.child_a]
label = "Worker A"

[box.child_b]
label = "Worker B"
"#;
    for theme in ["light", "dark"] {
        let rep = check_figure(fig, theme);
        assert!(
            rep.ok(),
            "theme={theme} expected ok, got: {:#?}",
            rep.findings().diagnostics.as_slice()
        );
        assert!(!has_code(&rep, Code::K009), "K009 in {theme}");
        for w in [360_u32, 520, 760, 1024] {
            let png_rep = check_snapped_png(fig, theme, w);
            assert!(
                png_rep.ok(),
                "snapped png theme={theme} width={w} failed: {:#?}",
                png_rep.findings().diagnostics.as_slice()
            );
            assert!(!has_code(&png_rep, Code::K009));
        }
    }
}

#[test]
fn issue_442_and_443_builtin_surface_role_matrix_zero_w002_w026() {
    let colors = [
        "slate", "iris", "orange", "jade", "blue", "red", "green", "pink", "cyan",
    ];
    let surfaces = ["card", "tint", "solid", "wash"];
    let roles = [None, Some("primary"), Some("quiet")];

    for color in colors {
        for surface in surfaces {
            for role in roles {
                let role_line = role.map_or(String::new(), |r| format!("role = \"{r}\"\n"));
                let fig = format!(
                    r#"[figure]
areas = "outer"

[box.outer]
label = "Container {color}"
color = "{color}"
surface = "{surface}"
{role_line}areas = "leaf"

[box.leaf]
label = "Service Node"
note = "12px note text"
color = "{color}"
surface = "{surface}"
{role_line}"#
                );
                for theme in ["light", "dark"] {
                    let rep = check_figure(&fig, theme);
                    assert!(
                        !has_code(&rep, Code::W002),
                        "W002 on theme={theme} color={color} surface={surface} role={role:?}: {:#?}",
                        rep.findings().diagnostics.as_slice()
                    );
                    assert!(
                        !has_code(&rep, Code::W026),
                        "W026 on theme={theme} color={color} surface={surface} role={role:?}: {:#?}",
                        rep.findings().diagnostics.as_slice()
                    );
                }
            }
        }
    }
}

#[test]
fn issue_443_custom_colors_torture_sweep_and_custom_shape_solid_zero_w002_w026() {
    let hexes = [
        ("steel", "#3B7AA6"),
        ("navy", "#0A192F"),
        ("crimson", "#E63946"),
        ("teal_c", "#2A9D8F"),
        ("amber_c", "#F4A261"),
        ("gold_c", "#FFD166"),
        ("muted_g", "#6C757D"),
    ];
    for (name, hex) in hexes {
        let fig = format!(
            r#"[figure]
imports = ["editorial"]
areas = """
  c_card c_tint c_wash
  c_solid c_para .
"""

[colors]
{name} = "{hex}"

[box.c_card]
label = "Card"
note = "Custom note"
color = "{name}"
surface = "card"

[box.c_tint]
label = "Tint"
note = "Custom note"
color = "{name}"
surface = "tint"

[box.c_wash]
label = "Wash"
note = "Custom note"
color = "{name}"
surface = "wash"

[box.c_solid]
label = "Solid"
note = "Custom note"
color = "{name}"
surface = "solid"

[box.c_para]
label = "Intake"
note = "Custom shape"
shape = "parallelogram"
color = "{name}"
surface = "solid"
"#
        );
        for theme in ["light", "dark"] {
            let rep = check_figure(&fig, theme);
            assert!(
                !has_code(&rep, Code::W002),
                "W002 on custom {name}={hex} theme={theme}: {:#?}",
                rep.findings().diagnostics.as_slice()
            );
            assert!(
                !has_code(&rep, Code::W026),
                "W026 on custom {name}={hex} theme={theme}: {:#?}",
                rep.findings().diagnostics.as_slice()
            );
        }
    }
}

#[test]
fn issue_444_spanned_and_wide_stretched_boxes_reflow_text_without_w034() {
    let fig = r#"
[figure]
title = "Verification Pipeline"
areas = """
  a      b      c
  proofs proofs proofs
"""

[box.a]
label = "Stage One"
note = "Parse and validate input schema"

[box.b]
label = "Stage Two"
note = "Solve integer layout constraints"

[box.c]
label = "Stage Three"
note = "Emit deterministic vector bytes"

[box.proofs]
label = "Formal Proof & Bounded Verification Layer"
note = "Charon + Aeneas translate the integer kernel to Lean 4 while Alloy 6 and TLC verify structural invariants across all states"
align = "stretch"
color = "iris"
surface = "tint"
"#;
    let rep = check_figure(fig, "light");
    assert!(rep.ok(), "{:#?}", rep.findings().diagnostics.as_slice());
    assert!(
        !has_code(&rep, Code::W034),
        "spanned align=stretch box must reflow and avoid W034 hollow-box: {:#?}",
        rep.findings().diagnostics.as_slice()
    );

    // Single-column align=stretch inside a wider column also reflows cleanly.
    let wide_col = r#"
[figure]
areas = """
  wide_top
  stretched_sub
"""

[box.wide_top]
label = "Wide Parent Track Anchor"
areas = "w_left w_right"

[box.w_left]
label = "Left Upstream Stage"
note = "Ingest and normalize payloads"

[box.w_right]
label = "Right Downstream Stage"
note = "Verify and persist results"

[box.stretched_sub]
label = "Subordinate Stretched Box"
note = "This descriptive note should spread comfortably across the wide column instead of stacking into a tall narrow pillar"
align = "stretch"
"#;
    let rep2 = check_figure(wide_col, "light");
    assert!(rep2.ok(), "{:#?}", rep2.findings().diagnostics.as_slice());
    assert!(
        !has_code(&rep2, Code::W034),
        "wide-column align=stretch must reflow without W034: {:#?}",
        rep2.findings().diagnostics.as_slice()
    );
}
