//! Editorial visual architecture (`#393`, `docs/rfcs/2026-12-27-the-look.md` Steps 3 & 4):
//!
//! 1. Box emphasis hierarchy (`role = "primary" | "quiet"`) and nested container depth tones
//!    (`panel_depths`) plus paper-relative OKLab `mix`, `hue_shift`, and calmer `border`
//!    derivation in kits.
//! 2. Paper-gap cutouts (`2.5` units each side) at orthogonal route crossings and
//!    route–container-border crossings, staying transparent on `--transparent`.
//! 3. Pure unfitted optical glyph outlines in standard SVG (raster-only `fit.rs`) and dark-theme
//!    SVG optical weight compensation (`GRAD` / `+35 wght`) contained strictly inside `Run::ink`.
//! 4. Calm neutral `slate` sequence lifelines/messages and framed `ALT`/`ELSE`/`OPT`/`LOOP`
//!    corner badges.

use std::collections::BTreeMap;
use std::io::Cursor;
use tympan_model::scale::Scale;

use tympan_engine::{Bare, KitFiles, Options, Want, run, run_with};
use tympan_kit::Builtin;
use tympan_model::drawing::{CROSSING_GAP, OpKind};
use tympan_model::id::ItemRef;
use tympan_model::kit::Rgb8;

struct OverlayKit {
    kit_toml: Vec<u8>,
}

impl KitFiles for OverlayKit {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if path == "kit.toml" {
            return Some(self.kit_toml.clone());
        }
        Builtin.read(path)
    }
}

fn render(source: &str, theme: &str, want: Want) -> tympan_engine::Outcome {
    run(
        "figure.toml",
        source.as_bytes(),
        None,
        &Options {
            theme,
            want,
            geometry: false,
        },
    )
}

fn render_with_kit(
    source: &str,
    kit_toml: &str,
    theme: &str,
    want: Want,
) -> tympan_engine::Outcome {
    let overlay = OverlayKit {
        kit_toml: kit_toml.as_bytes().to_vec(),
    };
    run_with(
        "figure.toml",
        source.as_bytes(),
        Some(&overlay),
        &tympan_model::chart::NoData,
        &Options {
            theme,
            want,
            geometry: false,
        },
    )
}

#[test]
fn box_roles_primary_and_quiet_apply_on_any_shape_and_pass_contrast() {
    let source = r#"
[figure]
title = "Role hierarchy"
areas = """
normal  focus   back
shaped  store   note
"""

[box.normal]
label = "Normal"
color = "blue"

[box.focus]
label = "Focus"
color = "blue"
role = "primary"

[box.back]
label = "Background"
color = "blue"
role = "quiet"

[box.shaped]
label = "Primary pill"
shape = "pill"
color = "jade"
role = "primary"

[box.store]
label = "Quiet store"
shape = "cylinder"
color = "jade"
role = "quiet"

[box.note]
label = "Regular hex"
shape = "hexagon"
color = "iris"

[[edge]]
from = "normal"
to = "focus"

[[edge]]
from = "focus"
to = "back"

[[edge]]
from = "shaped"
to = "store"

[[edge]]
from = "store"
to = "note"
"#;

    for theme in ["light", "dark"] {
        let svg_out = render(source, theme, Want::Svg);
        assert!(
            svg_out.report.ok(),
            "{theme}: {:?}",
            svg_out.report.findings().diagnostics.as_slice()
        );
        // Zero W002 or W026 contrast warnings on primary and quiet roles.
        let contrast_warns: Vec<_> = svg_out
            .report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| matches!(d.code().to_string().as_str(), "W002" | "W026"))
            .collect();
        assert!(
            contrast_warns.is_empty(),
            "{theme} contrast warnings: {contrast_warns:?}"
        );

        let png_out = render(
            source,
            theme,
            Want::Png {
                width: Some(830),
                scale: Scale::TWO,
                upscale: false,
            },
        );
        assert!(
            png_out.report.ok(),
            "{theme} PNG: {:?}",
            png_out.report.findings().diagnostics.as_slice()
        );

        let figure = tympan_source::parse("figure.toml", source.as_bytes()).expect("parse");
        let kit = tympan_kit::builtin(theme).expect("kit");
        let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
        let placed = tympan_layout::layout(&figure, &kit, &fonts).expect("layout");
        let drawing = placed.drawing();

        let box_style = |name: &str| -> (Option<Rgb8>, Option<(Rgb8, i32)>) {
            drawing
                .ops
                .iter()
                .find_map(|op| match (&op.kind, placed.items().get(op.item)) {
                    (OpKind::Rect { fill, stroke, .. }, Some(ItemRef::Box(id)))
                        if id.as_str() == name =>
                    {
                        Some((*fill, stroke.map(|s| (s.color, s.width))))
                    }
                    _ => None,
                })
                .expect("box rect")
        };
        let label_color = |name: &str| -> Rgb8 {
            drawing
                .ops
                .iter()
                .find_map(|op| match (&op.kind, placed.items().get(op.item)) {
                    (OpKind::Glyphs { color, .. }, Some(ItemRef::BoxLabel(id)))
                        if id.as_str() == name =>
                    {
                        Some(*color)
                    }
                    _ => None,
                })
                .expect("box label")
        };

        let (normal_fill, normal_stroke) = box_style("normal");
        let (focus_fill, focus_stroke) = box_style("focus");
        let (back_fill, back_stroke) = box_style("back");

        // Primary has heavier stroke and deeper fill than normal.
        assert!(
            focus_stroke.unwrap().1 > normal_stroke.unwrap().1,
            "{theme}: focus stroke {:?} should exceed normal {:?}",
            focus_stroke,
            normal_stroke
        );
        assert_ne!(
            focus_fill, normal_fill,
            "{theme}: focus fill should shift deeper"
        );
        // Quiet has paper fill, calmer border, and muted label text.
        assert_eq!(
            back_fill,
            Some(kit.palette.paper),
            "{theme}: quiet fill is paper"
        );
        assert_ne!(
            back_stroke.unwrap().0,
            normal_stroke.unwrap().0,
            "{theme}: quiet border should be softer than normal"
        );
        assert_eq!(
            label_color("back"),
            kit.palette.muted,
            "{theme}: quiet text is muted"
        );
    }
}

#[test]
fn nested_containers_step_through_three_panel_depth_tones_and_greenhouse_steps() {
    let nested = r#"
[figure]
title = "Three-level nesting"
areas = "outer"

[box.outer]
label = "Outer"
areas = "middle"

[box.middle]
label = "Middle"
areas = "inner"

[box.inner]
label = "Inner"
areas = "leaf"

[box.leaf]
label = "Leaf"
color = "blue"
"#;

    for theme in ["light", "dark"] {
        let out = render(nested, theme, Want::Svg);
        assert!(
            out.report.ok(),
            "{theme}: {:?}",
            out.report.findings().diagnostics.as_slice()
        );

        let figure = tympan_source::parse("figure.toml", nested.as_bytes()).expect("parse");
        let kit = tympan_kit::builtin(theme).expect("kit");
        let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
        let placed = tympan_layout::layout(&figure, &kit, &fonts).expect("layout");
        let fills: BTreeMap<String, Rgb8> = placed
            .drawing()
            .ops
            .iter()
            .filter_map(|op| match (&op.kind, placed.items().get(op.item)) {
                (OpKind::Rect { fill: Some(f), .. }, Some(ItemRef::Box(name))) => {
                    Some((name.as_str().to_owned(), *f))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            fills["outer"], kit.palette.panel_depths[0].fill,
            "{theme} depth 0"
        );
        assert_eq!(
            fills["middle"], kit.palette.panel_depths[1].fill,
            "{theme} depth 1"
        );
        assert_eq!(
            fills["inner"], kit.palette.panel_depths[2].fill,
            "{theme} depth 2"
        );
        assert_ne!(fills["outer"], fills["middle"], "{theme}: depth 0 vs 1");
        assert_ne!(fills["middle"], fills["inner"], "{theme}: depth 1 vs 2");
    }

    // 06-greenhouse has nested containers and renders cleanly in both themes.
    let greenhouse = include_str!("../../../gallery/tympan/06-greenhouse.toml");
    for theme in ["light", "dark"] {
        let out = render(greenhouse, theme, Want::Svg);
        assert!(
            out.report.ok(),
            "06-greenhouse {theme}: {:?}",
            out.report.findings().diagnostics.as_slice()
        );
    }
}

#[test]
fn custom_kit_supports_oklab_mix_hue_shift_border_derive_panel_depth_and_roles() {
    let kit_toml = r##"
kit = 1
name = "editorial-test"
extends = "tympan"

[role.primary]
stroke = 3
fill_shift = 20

[role.quiet]
fill_shift = -100
border_strength = 65
muted_text = true

[theme.light.derive.fill]
mix = 0.08
hue_shift = true

[theme.light.derive.border]
mix = 0.65

[theme.light.panel_depth]
fills = ["#F4F6FA", "#EAEFF7", "#FFFFFF"]
"##;
    let source = r#"
[figure]
title = "Custom kit editorial features"
areas = "outer"

[box.outer]
label = "Outer"
areas = "a b"

[box.a]
label = "Primary"
color = "blue"
role = "primary"

[box.b]
label = "Quiet"
color = "jade"
role = "quiet"

[[edge]]
from = "a"
to = "b"
"#;
    let out = render_with_kit(source, kit_toml, "light", Want::Svg);
    assert!(
        out.report.ok(),
        "{:?}",
        out.report.findings().diagnostics.as_slice()
    );
    let svg = String::from_utf8(out.artifact.expect("svg")).expect("utf8");
    // Depth-0 container uses explicit `#f4f6fa` fill from `[theme.light.panel_depth]`.
    assert!(svg.contains("#f4f6fa"), "panel_depth fill missing in SVG");
    // Primary stroke width is 3 units (`stroke` = 3 -> inner inset 3).
    assert!(
        svg.contains("rx=\"5\""),
        "inner rect radius 8 - 3 = 5 expected"
    );
}

#[test]
fn route_and_container_border_crossings_leave_transparent_paper_gaps() {
    // Two crossing routes (`a -> d` and `b -> c`) and a container border crossed by edges.
    let source = r#"
[figure]
title = "Crossings and container border cutouts"
areas = """
grp  .
c    d
"""

[box.grp]
label = "Group"
areas = "a b"

[box.a]
label = "Alpha"
color = "blue"

[box.b]
label = "Beta"
color = "jade"

[box.c]
label = "Gamma"
color = "iris"

[box.d]
label = "Delta"
color = "orange"

[[edge]]
from = "a"
to = "d"
color = "blue"

[[edge]]
from = "b"
to = "c"
color = "orange"
"#;

    let figure = tympan_source::parse("figure.toml", source.as_bytes()).expect("parse");
    let kit = tympan_kit::builtin("light").expect("kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let placed = tympan_layout::layout(&figure, &kit, &fonts).expect("layout");
    let drawing = placed.drawing();

    // Container `grp` must have crossing gaps on its border, and the earlier route must have
    // a crossing gap where the two routes cross.
    let grp_gaps: usize = drawing
        .ops
        .iter()
        .filter_map(|op| match (&op.kind, placed.items().get(op.item)) {
            (OpKind::Rect { gaps, .. }, Some(ItemRef::Box(name))) if name.as_str() == "grp" => {
                Some(gaps.len())
            }
            _ => None,
        })
        .sum();
    assert!(
        grp_gaps >= 2,
        "expected container border crossing gaps on grp, got {grp_gaps}"
    );

    let route_gaps: Vec<_> = drawing
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Route { gaps, .. } if !gaps.is_empty() => Some(gaps.clone()),
            _ => None,
        })
        .collect();
    assert!(
        !route_gaps.is_empty(),
        "expected route-route crossing gap on background edge"
    );
    // Each gap rectangle must cover at least `2 * CROSSING_GAP` along the background leg around
    // the foreground stroke.
    for gaps in &route_gaps {
        for g in gaps {
            let w = g.x1 - g.x0;
            let h = g.y1 - g.y0;
            assert!(
                w.max(h) >= 2 * CROSSING_GAP,
                "gap rect {g:?} shorter than 2 * CROSSING_GAP ({CROSSING_GAP}) along leg"
            );
        }
    }

    // No `op.parts` paper overpaint is needed for crossing cutouts.
    assert!(
        drawing.ops.iter().all(|op| !op.parts),
        "geometric crossing cutouts should not use op.parts paper masks"
    );

    // Transparent SVG and transparent PNG both succeed and have no `<mask>` element.
    let bare_svg = render(source, "light", Want::Bare(Bare::Svg));
    assert!(
        bare_svg.report.ok(),
        "{:?}",
        bare_svg.report.findings().diagnostics.as_slice()
    );
    let svg_text = String::from_utf8(bare_svg.artifact.expect("bare svg")).expect("utf8");
    assert!(
        !svg_text.contains("<mask"),
        "geometric cutouts need no SVG mask on --transparent"
    );

    let bare_png = render(
        source,
        "light",
        Want::Bare(Bare::Png {
            width: None,
            scale: Scale::ONE,
            upscale: false,
        }),
    );
    assert!(
        bare_png.report.ok(),
        "{:?}",
        bare_png.report.findings().diagnostics.as_slice()
    );
    let png_bytes = bare_png.artifact.expect("bare png");
    let mut reader = png::Decoder::new(Cursor::new(&png_bytes))
        .read_info()
        .expect("decode");
    let mut rgba = vec![0; reader.output_buffer_size().expect("buf")];
    let info = reader.next_frame(&mut rgba).expect("frame");
    assert_eq!(info.color_type, png::ColorType::Rgba);

    // Sample the pixel just beside the route crossing on the cut background leg: it must be
    // fully transparent (`alpha == 0`) over paper!
    let gap = route_gaps[0][0];
    let cx = ((gap.x0 + gap.x1) / 2 / 1024) as usize;
    let cy = ((gap.y0 + gap.y1) / 2 / 1024) as usize;
    let w = info.width as usize;
    let alpha_at = |x: usize, y: usize| rgba[(y * w + x) * 4 + 3];
    // At least one pixel 2px away from the crossing centre along the background leg is cut open.
    let neighbours = [
        alpha_at(cx.saturating_sub(2), cy),
        alpha_at(cx + 2, cy),
        alpha_at(cx, cy.saturating_sub(2)),
        alpha_at(cx, cy + 2),
    ];
    assert!(
        neighbours.contains(&0),
        "expected transparent pixel in crossing gap around ({cx}, {cy}), got alphas {neighbours:?}"
    );
}

#[test]
fn standard_svg_emits_pure_optical_outlines_and_dark_svg_compensates_weight() {
    let source = r#"
[figure]
title = "Optical SVG"
areas = "a b"

[box.a]
label = "Heading"
note = "body copy"
color = "blue"

[box.b]
label = "Target"
color = "jade"

[[edge]]
from = "a"
to = "b"
label = "signal"
"#;

    let light_out = render(source, "light", Want::Svg);
    let dark_out = render(source, "dark", Want::Svg);
    let snapped_out = render(
        source,
        "light",
        Want::SnappedSvg {
            width: 830,
            upscale: false,
        },
    );
    assert!(
        light_out.report.ok(),
        "{:?}",
        light_out.report.findings().diagnostics.as_slice()
    );
    assert!(
        dark_out.report.ok(),
        "{:?}",
        dark_out.report.findings().diagnostics.as_slice()
    );
    assert!(
        snapped_out.report.ok(),
        "{:?}",
        snapped_out.report.findings().diagnostics.as_slice()
    );

    let light_svg = String::from_utf8(light_out.artifact.expect("light svg")).expect("utf8");
    let dark_svg = String::from_utf8(dark_out.artifact.expect("dark svg")).expect("utf8");
    let snapped_svg = String::from_utf8(snapped_out.artifact.expect("snapped svg")).expect("utf8");

    // Standard SVGs must NEVER carry raster vertical pixel-fitting (`-0.0009765625`).
    assert!(
        !light_svg.contains("-0.0009765625"),
        "standard light SVG should use pure unfitted optical outlines"
    );
    assert!(
        !dark_svg.contains("-0.0009765625"),
        "standard dark SVG should use pure unfitted optical outlines"
    );
    // Snapped SVG keeps raster pixel-fitting for its fixed pixel grid.
    assert!(
        snapped_svg.contains("-0.0009765625"),
        "snapped SVG should keep fitted vertical heights"
    );

    // Dark SVG glyph outlines differ from light SVG glyph outlines due to `+35 wght` compensation.
    let glyph_paths = |doc: &str| -> Vec<String> {
        doc.lines()
            .filter(|l| l.starts_with("<path id="))
            .filter_map(|l| {
                let (_, rest) = l.split_once(" d=\"")?;
                let (d, _) = rest.split_once('"')?;
                Some(d.to_owned())
            })
            .collect()
    };
    let light_paths = glyph_paths(&light_svg);
    let dark_paths = glyph_paths(&dark_svg);
    assert!(!light_paths.is_empty());
    assert_eq!(light_paths.len(), dark_paths.len());
    assert_ne!(
        light_paths, dark_paths,
        "dark SVG outlines should differ from light SVG outlines via optical weight compensation"
    );
}

#[test]
fn sequences_use_neutral_lifelines_and_framed_corner_badges() {
    let lending = include_str!("../../../gallery/showcase/lending.toml");
    for theme in ["light", "dark"] {
        let out = render(lending, theme, Want::Svg);
        assert!(
            out.report.ok(),
            "lending {theme}: {:?}",
            out.report.findings().diagnostics.as_slice()
        );
        let figure = tympan_source::parse_with(
            "lending.toml",
            lending.as_bytes(),
            &tympan_model::chart::NoData,
        )
        .expect("parse");
        let seq = figure.sequence().expect("sequence");
        let kit = tympan_kit::builtin(theme).expect("kit");
        let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
        let placed = tympan_sequence::place(&figure, seq, &kit, &fonts).expect("place");
        let drawing = placed.drawing();

        // Lifelines (vertical dashed rules with `ItemRef::Sequence`) all share one calm neutral
        // slate colour (faded `kit.neutral.line` toward paper), regardless of participant hues.
        let lifelines: Vec<_> = drawing
            .ops
            .iter()
            .filter_map(|op| match (&op.kind, placed.items().get(op.item)) {
                (OpKind::Rule { color, .. }, Some(ItemRef::Sequence)) => Some(*color),
                _ => None,
            })
            .collect();
        assert!(!lifelines.is_empty(), "expected lifelines");
        let first_lifeline = lifelines[0];
        for color in &lifelines {
            assert_eq!(
                *color, first_lifeline,
                "{theme}: all lifelines should share one calm neutral slate colour"
            );
            // Neutral slate has low chroma (cool slate paper tint in dark mode has spread ~31).
            let max_c = color.r.max(color.g).max(color.b);
            let min_c = color.r.min(color.g).min(color.b);
            assert!(
                max_c - min_c <= 40,
                "{theme}: lifeline {color:?} should be calm neutral slate, not participant hue"
            );
        }

        // Uncoloured message routes use neutral slate (`kit.neutral.line`), not participant colour.
        let routes: Vec<_> = drawing
            .ops
            .iter()
            .filter_map(|op| match &op.kind {
                OpKind::Route { color, .. } => Some(*color),
                _ => None,
            })
            .collect();
        assert!(!routes.is_empty(), "expected message routes");
        for color in routes {
            assert_eq!(
                color, kit.palette.neutral.line,
                "{theme}: uncoloured message arrow should be neutral slate"
            );
        }

        // Every `Open` (`alt`/`opt`/`loop`) and `Else` step emits a framed corner badge
        // (`radius == 3 * 1024`, `fill == kit.panel_depths[0].fill`).
        let badges: Vec<_> = drawing
            .ops
            .iter()
            .filter_map(|op| match (&op.kind, placed.items().get(op.item)) {
                (
                    OpKind::Rect {
                        rect,
                        radius,
                        fill,
                        stroke,
                        ..
                    },
                    Some(ItemRef::Step(_)),
                ) if *radius == 3 * 1024 && *fill == Some(kit.palette.panel_depths[0].fill) => {
                    Some((*rect, *stroke))
                }
                _ => None,
            })
            .collect();
        let expected_badges = seq
            .steps
            .iter()
            .filter(|s| {
                matches!(
                    s.kind,
                    tympan_model::sequence::StepKind::Open { .. }
                        | tympan_model::sequence::StepKind::Else { .. }
                )
            })
            .count();
        assert_eq!(
            badges.len(),
            expected_badges,
            "{theme}: lending expected {expected_badges} framed corner badges, got {badges:?}"
        );
        for (_, stroke) in badges {
            assert_eq!(
                stroke.map(|s| s.width),
                Some(1024),
                "{theme}: corner badge should have 1-unit border"
            );
        }
    }
}
