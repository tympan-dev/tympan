//! Automatic balanced wrapping at kit `wrap_width` measures, overrides (`wrap = true | false`),
//! fixed-width boxes, `shape = "text"` footnotes, sequences, and timelines (#388).

use serde_json::Value;
use tympan_engine::{KitFiles, Options, Outcome, Want, run};
use tympan_model::scale::Scale;

struct WrapKit(&'static str);

impl KitFiles for WrapKit {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        (path == "kit.toml").then(|| self.0.as_bytes().to_vec())
    }
}

const CALIBRATED: &str = r#"
kit = 1
name = "wrapped"
extends = "tympan"

[text.title]
wrap_width = 720

[text.box]
wrap_width = 168

[text.note]
wrap_width = 168

[text.edge]
wrap_width = 128
"#;

fn check(source: &str, kit: Option<&dyn KitFiles>) -> Outcome {
    let options = Options {
        theme: "light",
        want: Want::Svg,
        geometry: true,
    };
    run("figure.toml", source.as_bytes(), kit, &options)
}

fn geometry(outcome: &Outcome) -> Value {
    let json = serde_json::to_value(&outcome.report).expect("report json");
    json["geometry"].clone()
}

fn item_rect(geom: &Value, id: &str, role: &str) -> (f64, f64) {
    let b = geom["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|b| b["id"] == id && b["role"] == role)
        .unwrap_or_else(|| panic!("item {id} ({role}) not found: {geom}"));
    (
        b["rect"]["width"].as_f64().expect("width"),
        b["rect"]["height"].as_f64().expect("height"),
    )
}

fn box_rect(geom: &Value, id: &str) -> (f64, f64) {
    item_rect(geom, id, "box")
}

/// Counts `<g class="text">` or `<text` glyph groups, or checks canvas/box dimensions.
/// Here we inspect both geometry dimensions and SVG text accessibility/structure.
fn canvas(outcome: &Outcome) -> (f64, f64) {
    let json = serde_json::to_value(&outcome.report).expect("report json");
    (
        json["canvas"]["width"].as_f64().expect("canvas width"),
        json["canvas"]["height"].as_f64().expect("canvas height"),
    )
}

fn unwrap_figure(source: &str) -> String {
    source.replacen("[figure]\n", "[figure]\nwrap = false\n", 1)
}

#[test]
fn box_labels_notes_and_edge_labels_wrap_automatically_and_respect_overrides() {
    let kit = WrapKit(CALIBRATED);
    let source = r#"
[figure]
alt = "Donation reception sends clean seed to storage."
areas = "desk store"

[box.desk]
label = "Donation reception and sorting desk"
note = "logs every incoming packet by batch and harvest date"
color = "blue"

[box.store]
label = "Long-term cold storage vault"
color = "jade"

[[edge]]
from = "desk"
to = "store"
label = "passes dried and tested seed packets"
from_label = "verified outgoing seed batch"
to_label = "sealed vault inventory entry"
"#;

    let wrapped = check(source, Some(&kit));
    assert!(wrapped.report.ok(), "{:#?}", wrapped.report);
    // Built-in kit wraps by default too!
    let builtin_wrapped = check(source, None);
    assert!(builtin_wrapped.report.ok(), "{:#?}", builtin_wrapped.report);
    let unwrapped = check(&unwrap_figure(source), None);
    assert!(unwrapped.report.ok(), "{:#?}", unwrapped.report);

    let (w_desk_w, w_desk_h) = box_rect(&geometry(&wrapped), "desk");
    let (u_desk_w, u_desk_h) = box_rect(&geometry(&unwrapped), "desk");
    // Wrapping makes the box narrower and taller.
    assert!(
        w_desk_w < u_desk_w - 60.0 && w_desk_h > u_desk_h + 15.0,
        "wrapped=({w_desk_w}, {w_desk_h}) vs unwrapped=({u_desk_w}, {u_desk_h})"
    );
    // Overall canvas is much narrower because both boxes and the edge label wrapped.
    assert!(
        canvas(&wrapped).0 < canvas(&unwrapped).0 - 150.0,
        "wrapped={:?} vs unwrapped={:?}",
        canvas(&wrapped),
        canvas(&unwrapped)
    );

    // Figure-level `wrap = false` restores the exact unwrapped layout even with the WrapKit.
    let fig_off = source.replace(
        "areas = \"desk store\"",
        "areas = \"desk store\"\nwrap = false",
    );
    let off = check(&fig_off, Some(&kit));
    assert!(off.report.ok(), "{:#?}", off.report);
    assert_eq!(canvas(&off), canvas(&unwrapped));
    assert_eq!(box_rect(&geometry(&off), "desk"), (u_desk_w, u_desk_h));

    // Box-level `wrap = true` overrides figure-level `wrap = false`.
    let box_override = fig_off.replace("color = \"blue\"", "color = \"blue\"\nwrap = true");
    let over = check(&box_override, Some(&kit));
    assert!(over.report.ok(), "{:#?}", over.report);
    assert_eq!(box_rect(&geometry(&over), "desk"), (w_desk_w, w_desk_h));
    // `store` stays unwrapped because `[figure] wrap = false` (its width and label match
    // unwrapped, though row height grows to match wrapped `desk`).
    assert_eq!(
        box_rect(&geometry(&over), "store").0,
        box_rect(&geometry(&unwrapped), "store").0
    );
    assert_eq!(
        item_rect(&geometry(&over), "store.label", "label"),
        item_rect(&geometry(&unwrapped), "store.label", "label")
    );

    // Box-level `wrap = false` overrides default wrapping on one box only.
    let box_off = source.replace("color = \"blue\"", "color = \"blue\"\nwrap = false");
    let one_off = check(&box_off, Some(&kit));
    assert!(one_off.report.ok(), "{:#?}", one_off.report);
    assert_eq!(box_rect(&geometry(&one_off), "desk").0, u_desk_w);
    assert_eq!(
        item_rect(&geometry(&one_off), "desk.label", "label"),
        item_rect(&geometry(&unwrapped), "desk.label", "label")
    );
    assert_eq!(
        box_rect(&geometry(&one_off), "store").0,
        box_rect(&geometry(&wrapped), "store").0
    );
    assert_eq!(
        item_rect(&geometry(&one_off), "store.label", "label"),
        item_rect(&geometry(&wrapped), "store.label", "label")
    );

    // Edge-level `wrap = false` keeps the edge label on a single line (wider gap),
    // while `wrap = true` overrides `[figure] wrap = false` for that edge.
    let edge_off = source.replace(
        "label = \"passes dried and tested seed packets\"",
        "label = \"passes dried and tested seed packets\"\nwrap = false",
    );
    let e_off = check(&edge_off, Some(&kit));
    assert!(e_off.report.ok(), "{:#?}", e_off.report);
    assert!(
        canvas(&e_off).0 > canvas(&wrapped).0 + 50.0,
        "edge wrap=false should widen canvas: {:?} vs {:?}",
        canvas(&e_off),
        canvas(&wrapped)
    );

    let edge_on = fig_off.replace(
        "label = \"passes dried and tested seed packets\"",
        "label = \"passes dried and tested seed packets\"\nwrap = true",
    );
    let e_on = check(&edge_on, Some(&kit));
    assert!(e_on.report.ok(), "{:#?}", e_on.report);
    assert!(
        canvas(&e_on).0 < canvas(&off).0 - 50.0,
        "edge wrap=true should narrow canvas over figure wrap=false: {:?} vs {:?}",
        canvas(&e_on),
        canvas(&off)
    );
}

#[test]
fn fixed_width_box_wraps_to_room_inside_border_padding_and_symbol() {
    // With `wrap = false`, this fixed-width box overflows (G004).
    // With the built-in kit's default wrapping, the label wraps to the room left inside
    // border, padding, and symbol, fitting cleanly without G004.
    let source = r#"
[figure]
alt = "A fixed-width box with a symbol."
areas = "desk"

[box.desk]
label = "Donation reception and sorting desk"
symbol = "service"
width = 160
color = "blue"
"#;
    let unwrapped = check(&unwrap_figure(source), None);
    assert!(
        !unwrapped.report.ok(),
        "wrap = false keeps existing G004 behaviour"
    );

    let wrapped = check(source, None);
    assert!(
        wrapped.report.ok(),
        "fixed-width box with symbol should wrap cleanly inside its room: {:#?}",
        wrapped.report
    );
    let (w, h) = box_rect(&geometry(&wrapped), "desk");
    assert_eq!(w, 160.0);
    assert!(h > 50.0, "wrapped into multiple lines: height={h}");
}

#[test]
fn text_note_footnote_wraps_at_560_and_container_heading_stays_single_line() {
    // A `shape = "text"` box with `text = "note"` and no `width` wraps at 560, not at
    // `text.note.wrap_width`. So a medium footnote (< 560 units) stays on one line!
    let footnote_300 = r#"
[figure]
alt = "A container and a medium footnote."
areas = """
group
foot
"""

[box.group]
label = "Long container heading that stays on a single line"
areas = "inner"

[box.inner]
label = "Inner"

[box.foot]
shape = "text"
text = "note"
label = "Source: annual seed library ledger compiled across all regional gardens."
"#;
    let med_wrapped = check(footnote_300, None);
    let med_unwrapped = check(&unwrap_figure(footnote_300), None);
    assert!(med_wrapped.report.ok(), "{:#?}", med_wrapped.report);
    assert!(med_unwrapped.report.ok(), "{:#?}", med_unwrapped.report);
    // Medium footnote (< 560 units) and container heading (text.group.wrap_width = None) both
    // stay single-line!
    assert_eq!(
        box_rect(&geometry(&med_wrapped), "foot"),
        box_rect(&geometry(&med_unwrapped), "foot")
    );
    assert_eq!(
        box_rect(&geometry(&med_wrapped), "group"),
        box_rect(&geometry(&med_unwrapped), "group")
    );

    // A very long footnote (> 560 units) DOES wrap at 560.
    let footnote_long = footnote_300.replace(
        "Source: annual seed library ledger compiled across all regional gardens.",
        "Source: annual seed library ledger compiled across all regional gardens during spring, summer and autumn harvests and audited by volunteer botanists before winter storage.",
    );
    let long_wrapped = check(&footnote_long, None);
    let long_unwrapped = check(&unwrap_figure(&footnote_long), None);
    assert!(long_wrapped.report.ok(), "{:#?}", long_wrapped.report);
    assert!(long_unwrapped.report.ok(), "{:#?}", long_unwrapped.report);
    let (lw, lh) = box_rect(&geometry(&long_wrapped), "foot");
    let (uw, uh) = box_rect(&geometry(&long_unwrapped), "foot");
    assert!(
        lw <= 580.0 && lw < uw - 100.0 && lh > uh + 10.0,
        "long footnote should wrap at ~560: wrapped=({lw}, {lh}) vs unwrapped=({uw}, {uh})"
    );
}

#[test]
fn explicit_newline_and_math_and_code_spans_are_respected() {
    let explicit = r#"
[figure]
alt = "Explicit newline is preserved."
areas = "desk"

[box.desk]
label = "Donation reception and sorting desk\nfloor two"
"#;
    let w = check(explicit, None);
    let u = check(&unwrap_figure(explicit), None);
    assert!(w.report.ok(), "{:#?}", w.report);
    assert_eq!(
        geometry(&w),
        geometry(&u),
        "explicit \\n suppresses automatic wrapping"
    );

    // Math formula `$x + y + z$` stays intact while wrapping around it.
    let math_fig = r#"
[figure]
alt = "Math label wraps outside formula."
math = true
areas = "calc"

[box.calc]
label = "Compute the weighted sum $x + y + z$ across every batch"
"#;
    let mw = check(math_fig, None);
    let mu = check(&unwrap_figure(math_fig), None);
    assert!(mw.report.ok(), "{:#?}", mw.report);
    assert!(mu.report.ok(), "{:#?}", mu.report);
    assert!(
        box_rect(&geometry(&mw), "calc").0 < box_rect(&geometry(&mu), "calc").0 - 80.0,
        "math box should still wrap at spaces outside $...$"
    );

    // Paired backtick code span stays unbroken while surrounding words wrap.
    let code_fig = r#"
[figure]
alt = "Code span stays unbroken."
areas = "api"

[box.api]
label = "Accepts `POST /v1/seed/orders` from clients"
"#;
    let cw = check(code_fig, None);
    let cu = check(&unwrap_figure(code_fig), None);
    assert!(cw.report.ok(), "{:#?}", cw.report);
    assert!(cu.report.ok(), "{:#?}", cu.report);
    let (cw_w, cw_h) = box_rect(&geometry(&cw), "api");
    let (cu_w, cu_h) = box_rect(&geometry(&cu), "api");
    assert!(
        cw_w < cu_w - 60.0 && cw_h > cu_h + 15.0,
        "code span box should wrap around backticks: wrapped=({cw_w}, {cw_h}) vs unwrapped=({cu_w}, {cu_h})"
    );
}

#[test]
fn sequence_message_words_wrap_at_edge_wrap_width() {
    let source = r#"
[figure]
title = "Loan check"
alt = "Reader asks the desk a long question."

[sequence]
lifelines = ["reader", "desk"]
steps = '''
reader -> desk: ask whether the atlas of the northern coast can be taken home
desk --> reader: it stays in the reading room
'''
"#;
    let wrapped = check(source, None);
    let unwrapped = check(&unwrap_figure(source), None);
    assert!(wrapped.report.ok(), "{:#?}", wrapped.report);
    assert!(unwrapped.report.ok(), "{:#?}", unwrapped.report);
    // Wrapping the long message makes the sequence diagram narrower and taller.
    assert!(
        canvas(&wrapped).0 < canvas(&unwrapped).0 - 100.0
            && canvas(&wrapped).1 > canvas(&unwrapped).1 + 10.0,
        "wrapped={:?} vs unwrapped={:?}",
        canvas(&wrapped),
        canvas(&unwrapped)
    );
}

#[test]
fn timeline_span_label_beside_bar_wraps_at_edge_wrap_width() {
    // A short span whose label cannot fit inside the bar (even on 2 lines), so it is placed
    // beside the bar. With `text.edge.wrap_width`, the outside label wraps into multiple
    // lines (taller lane) instead of running off the right side or triggering G004.
    let source = r#"
[figure]
title = "Bakery launch"
alt = "A short inspection task with a long label near the right side."

[chart.launch]
kind = "timeline"
lanes = ["Shop"]
x = { from = "2027-01-01", to = "2027-06-30" }
spans = [
  { lane = "Shop", label = "Final municipal safety and hygiene inspection signoff", from = "2027-05-15", to = "2027-05-18" },
]
"#;
    let unwrapped = check(&unwrap_figure(source), None);
    let wrapped = check(source, None);
    assert!(wrapped.report.ok(), "{:#?}", wrapped.report);
    assert!(unwrapped.report.ok(), "{:#?}", unwrapped.report);
    // Because the outside label wrapped into multiple lines, the timeline canvas becomes taller.
    assert!(
        canvas(&wrapped).1 > canvas(&unwrapped).1 + 10.0,
        "wrapped={:?} vs unwrapped={:?}",
        canvas(&wrapped),
        canvas(&unwrapped)
    );
}

#[test]
fn finish_line_388_figures_pass_at_830px_with_no_hand_newlines_or_w014() {
    let arch17 = include_str!("fixtures/arch-17.toml")
        .replace("target = { width_px = 830 }", "target = \"wide\"");
    let newsroom18 = include_str!("fixtures/newsroom-18.toml")
        .replace("target = { width_px = 830 }", "target = \"wide\"");
    let cases = [
        (
            "09-seed-library.toml",
            include_str!("../../../gallery/tympan/09-seed-library.toml"),
            830,
        ),
        (
            "waterworks.toml",
            include_str!("../../../gallery/showcase/waterworks.toml"),
            830,
        ),
        // Wide 4-column architectures: Kit v2.1 targets 1120px (`target = "wide"`) rather than
        // squeezing wide multi-stage diagrams into 830px.
        ("arch-17.toml", arch17.as_str(), 1120),
        ("newsroom-18.toml", newsroom18.as_str(), 1120),
    ];
    for (name, source, width) in cases {
        assert!(
            !source.contains("\\n"),
            "{name} should not contain hand \\n breaks"
        );
        let outcome = run(
            name,
            source.as_bytes(),
            None,
            &Options {
                theme: "light",
                want: Want::Check {
                    width: Some(width),
                    scale: Scale::ONE,
                    upscale: false,
                    plan: false,
                },
                geometry: false,
            },
        );
        assert!(
            outcome.report.ok(),
            "{name}: {:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
        assert!(
            outcome
                .report
                .findings()
                .diagnostics
                .iter()
                .all(|d| d.code() != tympan_model::diag::Code::W014),
            "{name} emitted W014: {:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
    }
}
