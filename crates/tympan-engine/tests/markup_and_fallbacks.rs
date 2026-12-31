//! Integration tests for font fallback lists (#409) and inline `` `code` ``, `**bold**`, and
//! `*italic*` markup (#87), including pre-layout T007/T008 diagnostics and tried fixes.

use tympan_engine::{Code, KitFiles, Options, Outcome, Want, fixes, run};
use tympan_model::scale::Scale;

struct CustomKit(&'static str);

impl KitFiles for CustomKit {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        (path == "kit.toml").then(|| self.0.as_bytes().to_vec())
    }
}

/// Custom kit extending the built-in one with `fallbacks`, `mono`, and `italic` on prose roles,
/// while leaving `title` and `group` without `italic` (matching RFC #87).
const RICH_KIT: &str = r#"
kit = 1
name = "rich"
extends = "tympan"

[text.title]
fallbacks = ["math"]
mono = "display"

[text.box]
fallbacks = ["math"]
mono = "display"
italic = "display"
wrap_width = 160

[text.note]
fallbacks = ["math"]
mono = "display"
italic = "display"

[text.group]
fallbacks = ["math"]
mono = "display"

[text.edge]
fallbacks = ["math"]
mono = "display"
italic = "display"
"#;

fn run_with_kit(source: &str, kit: Option<&dyn KitFiles>, want: Want) -> Outcome {
    let options = Options {
        theme: "light",
        want,
        geometry: false,
    };
    run("figure.toml", source.as_bytes(), kit, &options)
}

fn codes(outcome: &Outcome) -> Vec<Code> {
    outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .map(|d| d.code())
        .collect()
}

#[test]
fn inline_markup_and_fallbacks_render_across_diagrams_sequences_timelines_charts_and_tables() {
    let kit = CustomKit(RICH_KIT);

    // Diagram with bold, italic, code, escapes, fallback Greek/symbols, 0..*, math beside code,
    // soft-wrapped bold/italic, and a table containing literal `*` and `` ` ``.
    let diagram = r#"
[figure]
title = "Order **Pipeline** with `POST` and Ω"
alt = "API sends orders to worker and database."
math = true
areas = """
api worker db
"""

[box.api]
label = "**Primary order** *gateway* service"
note = 'accepts `POST /v1/orders` with $r_0$ and `echo $a` (\*raw\*)'
color = "blue"

[box.worker]
label = "*Async* **worker** αβ"
note = "retries on `503` (2 * 3)"
color = "jade"

[box.db]
label = "`orders` store"
table = '''
id: uuid PK
mask: char*
note: `raw`
'''

[[edge]]
from = "api"
to = "worker"
label = "`OrderCreated`"

[[edge]]
from = "worker"
to = "db"
to_label = "0..*"
"#;
    let svg = run_with_kit(diagram, Some(&kit), Want::Svg);
    assert!(
        svg.report.ok(),
        "{:#?}",
        svg.report.findings().diagnostics.as_slice()
    );
    assert!(svg.artifact.is_some());
    let png = run_with_kit(
        diagram,
        Some(&kit),
        Want::Png {
            width: Some(830),
            scale: Scale::ONE,
            upscale: false,
        },
    );
    assert!(
        png.report.ok(),
        "{:#?}",
        png.report.findings().diagnostics.as_slice()
    );
    assert!(png.artifact.is_some());

    // Sequence diagram with inline markup and fallbacks in steps and participants.
    let sequence = r#"
[figure]
title = "Dispatch **flow**"
alt = "A sequence with code and emphasis."

[sequence]
lifelines = ["api", "db"]
steps = '''
api -> db: `SELECT` *active* **rows** Ω
db --> api: 2 * 3 rows
'''

[box.api]
label = "**API** `v2`"

[box.db]
label = "*Store*"
"#;
    let seq = run_with_kit(sequence, Some(&kit), Want::Svg);
    assert!(
        seq.report.ok(),
        "{:#?}",
        seq.report.findings().diagnostics.as_slice()
    );

    // Timeline with inline markup and fallbacks in lane and item labels.
    let timeline = r#"
[figure]
title = "Release `v1`"
alt = "A timeline with inline markup."

[chart.plan]
kind = "timeline"
lanes = ["**Core** team"]
spans = [
    { lane = "**Core** team", label = "Ship `api` *beta* Ω", from = "2026-01-01", to = "2026-02-01" },
]
"#;
    let tl = run_with_kit(timeline, Some(&kit), Want::Svg);
    assert!(
        tl.report.ok(),
        "{:#?}",
        tl.report.findings().diagnostics.as_slice()
    );

    // Chart with inline markup and fallbacks in series and subtitle.
    let chart = r#"
[figure]
title = "Throughput `req/s`"
alt = "Line chart with inline markup."

[chart.perf]
subtitle = "Measured in **prod** *cluster* Ω"
x = "day"
series = [
    { column = "fast", label = "**Fast** `v2`" },
    { column = "slow", label = "*Baseline*" },
]

[chart.perf.data]
day = [1, 2, 3]
fast = [10, 15, 22]
slow = [8, 9, 11]
"#;
    let ch = run_with_kit(chart, Some(&kit), Want::Svg);
    assert!(
        ch.report.ok(),
        "{:#?}",
        ch.report.findings().diagnostics.as_slice()
    );
}

#[test]
fn fallback_chain_passes_covered_glyphs_and_only_refuses_truly_missing_ones() {
    let kit = CustomKit(RICH_KIT);
    // Built-in Inter covers Greek Ω, α, ∑ natively; math-only ∇ needs a math fallback.
    let builtin_src = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"Rate Ω α ∑\"\n";
    let builtin_ok = run_with_kit(builtin_src, None, Want::ReportOnly);
    assert!(
        builtin_ok.report.ok(),
        "{:#?}",
        builtin_ok.report.findings().diagnostics.as_slice()
    );

    let math_only_src = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"Grad ∇ field\"\n";
    let ok = run_with_kit(math_only_src, Some(&kit), Want::ReportOnly);
    assert!(
        ok.report.ok(),
        "{:#?}",
        ok.report.findings().diagnostics.as_slice()
    );

    // Without math fallback (built-in kit), ∇ is T001.
    let builtin_err = run_with_kit(math_only_src, None, Want::ReportOnly);
    assert_eq!(codes(&builtin_err), [Code::T001]);

    // With fallbacks, ∇ passes while Han '中' is still T001 (and only '中' is named).
    let missing_src = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"Grad ∇ and 中\"\n";
    let missing = run_with_kit(missing_src, Some(&kit), Want::ReportOnly);
    assert_eq!(codes(&missing), [Code::T001]);
    let msg = &missing.report.findings().diagnostics[0].message;
    assert!(msg.contains("'中'"), "{msg}");
    assert!(!msg.contains("'∇'"), "{msg}");
}

#[test]
fn t007_unpaired_backtick_refuses_and_offers_tried_escape_fix() {
    let kit = CustomKit(RICH_KIT);
    let cases = [
        (
            "box label",
            "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"run `foo\"\n",
        ),
        (
            "box note",
            "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"API\"\nnote = \"status `503\"\n",
        ),
        (
            "edge label",
            "[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"A\"\n[box.b]\nlabel = \"B\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\nlabel = \"emit `ev\"\n",
        ),
        (
            "title",
            "[figure]\ntitle = \"Bad `title\"\nareas = \"a\"\n[box.a]\nlabel = \"A\"\n",
        ),
        (
            "sequence step",
            "[figure]\ntitle = \"Seq\"\n[sequence]\nlifelines = [\"a\", \"b\"]\nsteps = '''\na -> b: send `msg\n'''\n",
        ),
        (
            "timeline item",
            "[figure]\ntitle = \"Plan\"\n[chart.p]\nkind = \"timeline\"\nlanes = [\"ops\"]\nspans = [{ lane = \"ops\", label = \"step `1\", from = \"2026-01-01\", to = \"2026-02-01\" }]\n",
        ),
        (
            "chart subtitle",
            "[figure]\ntitle = \"Perf\"\n[chart.c]\nsubtitle = \"unit `ms\"\nx = \"d\"\nseries = [{ column = \"v\", label = \"V\" }]\n[chart.c.data]\nd = [1, 2]\nv = [3, 4]\n",
        ),
    ];

    for (name, source) in cases {
        let outcome = run_with_kit(source, Some(&kit), Want::ReportOnly);
        assert_eq!(
            codes(&outcome),
            [Code::T007],
            "{name}: {:?}",
            outcome.report
        );
        let diag = &outcome.report.findings().diagnostics[0];
        assert!(
            !diag.fixes.is_empty(),
            "{name}: expected tried fix for T007"
        );
        let fix = &diag.fixes[0];
        assert!(fix.ok(), "{name}: fix should pass: {fix:?}");
        let repaired = fixes::apply(source, fix.edits()).expect("apply edits");
        let after = run_with_kit(&repaired, Some(&kit), Want::ReportOnly);
        assert!(
            after.report.ok(),
            "{name}: repaired failed: {repaired}\n{:?}",
            after.report
        );
    }
}

#[test]
fn t008_no_italic_font_refuses_and_offers_tried_bold_rewrite_fix() {
    // Built-in Kit v2.1 supports italic on box, title, note, edge, and group.
    let box_src = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"The *important* box\"\n";
    assert!(
        run_with_kit(box_src, None, Want::ReportOnly).report.ok(),
        "built-in kit supports *italic* on box"
    );
    let title_src =
        "[figure]\ntitle = \"An *italic* title\"\nareas = \"a\"\n[box.a]\nlabel = \"A\"\n";
    assert!(
        run_with_kit(title_src, None, Want::ReportOnly).report.ok(),
        "built-in kit supports *italic* on title"
    );
    let group_src = r#"
[figure]
areas = "g"
[box.g]
label = "A *framed* group"
areas = "a"
[box.a]
label = "A"
"#;
    assert!(
        run_with_kit(group_src, None, Want::ReportOnly).report.ok(),
        "built-in Kit v2.1 supports *italic* on group"
    );

    // A text role without an italic font -> T008 and tried fix `**framed**`.
    struct NoItalicKit;
    impl KitFiles for NoItalicKit {
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            (path == "kit.toml").then(|| {
                b"kit = 1\nname = \"noitalic\"\nextends = \"tympan\"\n\
                  [text.plain_upright]\nfont = \"sans\"\nsize = 14\nweight = 500\nline_height = 18\n"
                    .to_vec()
            })
        }
    }
    let no_italic_src = r#"
[figure]
kit = "noitalic"
areas = "a"
[box.a]
label = "A *framed* box"
text = "plain_upright"
"#;
    let group_out = run_with_kit(no_italic_src, Some(&NoItalicKit), Want::ReportOnly);
    assert_eq!(codes(&group_out), [Code::T008], "{:?}", group_out.report);
    let group_fix = &group_out.report.findings().diagnostics[0].fixes[0];
    assert!(group_fix.ok());
    let group_repaired = fixes::apply(no_italic_src, group_fix.edits()).expect("apply");
    assert!(group_repaired.contains("**framed**"), "{group_repaired}");
    assert!(
        run_with_kit(&group_repaired, Some(&NoItalicKit), Want::ReportOnly)
            .report
            .ok()
    );

    // Built-in kit finish line (#87): `code` (including symbol fallback to sans), **bold**,
    // *italic*, "0..*", $...$ beside `code`, and ER table column types in mono all pass check
    // in light & dark SVG and PNG.
    let builtin_markup = r#"
[figure]
title = "Order **Pipeline** with `POST` and *retry*"
alt = "API sends orders to worker and database with inline markup."
math = true
areas = """
api worker db
"""

[box.api]
label = "**Primary** *gateway*"
note = 'accepts `POST /v1` with $r_0$ and `✓ ⇒ ⏎` (\*raw\*)'
color = "blue"

[box.worker]
label = "*Async* **worker**"
note = "retries on `503` (2 * 3)"
color = "jade"

[box.db]
label = "`orders` store"
table = '''
id: uuid PK
mask: char*
note: `raw`
'''

[[edge]]
from = "api"
to = "worker"
label = "`OrderCreated`"

[[edge]]
from = "worker"
to = "db"
to_label = "0..*"
"#;
    for theme in ["light", "dark"] {
        for want in [
            Want::Svg,
            Want::Png {
                width: Some(830),
                scale: Scale::ONE,
                upscale: false,
            },
        ] {
            let outcome = run(
                "markup.toml",
                builtin_markup.as_bytes(),
                None,
                &Options {
                    theme,
                    want,
                    geometry: false,
                },
            );
            assert!(
                outcome.report.ok(),
                "{theme} {want:?}: {:#?}",
                outcome.report.findings().diagnostics.as_slice()
            );
            assert!(outcome.artifact.is_some());
        }
    }
}
