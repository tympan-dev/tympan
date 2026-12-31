//! T001 names every distinct character the kit's fonts lack and narrows its span to the first
//! missing character across diagrams, sequences, charts, timelines, tables and math (#407).

use tympan_engine::{Code, Diagnostic, Options, Report, Want, run};
use tympan_model::scale::Scale;

fn check(source: &str) -> Report {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options).report
}

fn t001<'a>(report: &'a Report, path: &str) -> &'a Diagnostic {
    assert!(!report.ok(), "{report:?}");
    report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::T001 && d.subjects[0].path.as_deref() == Some(path))
        .unwrap_or_else(|| panic!("no T001 for {path}: {report:?}"))
}

fn slice_of<'a>(source: &'a str, diagnostic: &Diagnostic) -> &'a str {
    let loc = diagnostic.subjects[0]
        .location
        .as_ref()
        .expect("subject has location");
    let span = loc.span();
    &source[span.start()..span.end()]
}

#[test]
fn diagram_names_every_missing_character_and_narrows_spans() {
    let source = include_str!("fixtures/t001-missing-glyphs.toml");
    let report = check(source);
    assert_eq!(report.findings().counts.error, 2, "{report:?}");

    let a = t001(&report, "box.a.label");
    assert_eq!(
        a.message,
        "box.a.label has 2 characters the kit's fonts lack: \
         '日' (U+65E5, Han) and 'م' (U+0645, Arabic). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(source, a), "日");

    let b = t001(&report, "box.b.label");
    assert_eq!(
        b.message,
        "box.b.label has 4 characters the kit's fonts lack: \
         'ש' (U+05E9, Hebrew), 'ל' (U+05DC, Hebrew), 'ו' (U+05D5, Hebrew) \
         and 'ם' (U+05DD, Hebrew). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(source, b), "ש");
}

#[test]
fn singular_deduplication_truncation_multiline_and_escapes() {
    // Singular (and repeated occurrences of the same character count once).
    let single = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"Done 日 again 日\"\n";
    let report = check(single);
    let d = t001(&report, "box.a.label");
    assert_eq!(
        d.message,
        "box.a.label has 1 character the kit's fonts lack: '日' (U+65E5, Han). \
         Write it in words, or use a kit with a font that has it."
    );
    assert_eq!(slice_of(single, d), "日");

    // More than 8 distinct characters: total count + first 8 + "and N more".
    let many = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"あいうえおかきくけこ\"\n";
    let report = check(many);
    let d = t001(&report, "box.a.label");
    assert_eq!(
        d.message,
        "box.a.label has 10 characters the kit's fonts lack: \
         'あ' (U+3042, Hiragana), 'い' (U+3044, Hiragana), 'う' (U+3046, Hiragana), \
         'え' (U+3048, Hiragana), 'お' (U+304A, Hiragana), 'か' (U+304B, Hiragana), \
         'き' (U+304D, Hiragana), 'く' (U+304F, Hiragana) and 2 more. \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(many, d), "あ");

    // Multiline label collects missing characters across all lines and narrows accurately.
    let multi = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"First 日\\nSecond م\"\n";
    let report = check(multi);
    let d = t001(&report, "box.a.label");
    assert_eq!(
        d.message,
        "box.a.label has 2 characters the kit's fonts lack: \
         '日' (U+65E5, Han) and 'م' (U+0645, Arabic). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(multi, d), "日");

    // Missing character only on line 2 of a multiline label points at line 2.
    let second_line = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"Line 1\\nשלום\"\n";
    let report = check(second_line);
    let d = t001(&report, "box.a.label");
    assert_eq!(slice_of(second_line, d), "ש");

    // Escaped Unicode in a TOML basic string highlights the escape sequence.
    let escaped = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"Checked \\u65E5 then \\u0645\"\n";
    let report = check(escaped);
    let d = t001(&report, "box.a.label");
    assert_eq!(
        d.message,
        "box.a.label has 2 characters the kit's fonts lack: \
         '日' (U+65E5, Han) and 'م' (U+0645, Arabic). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(escaped, d), "\\u65E5");
}

#[test]
fn sequence_names_missing_characters_in_participant_and_step() {
    let source = r#"[figure]
title = "Dispatch"
alt = "A dispatch sequence."

[sequence]
lifelines = ["depot", "van"]
steps = '''
depot -> van: Checked 日 then م
'''

[box.depot]
label = "שלום"
"#;
    let report = check(source);
    assert_eq!(report.findings().counts.error, 2, "{report:?}");

    let head = t001(&report, "box.depot.label");
    assert_eq!(
        head.message,
        "box.depot.label has 4 characters the kit's fonts lack: \
         'ש' (U+05E9, Hebrew), 'ל' (U+05DC, Hebrew), 'ו' (U+05D5, Hebrew) \
         and 'ם' (U+05DD, Hebrew). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(source, head), "ש");

    let step = t001(&report, "sequence.steps");
    assert_eq!(
        step.message,
        "sequence.steps has 2 characters the kit's fonts lack: \
         '日' (U+65E5, Han) and 'م' (U+0645, Arabic). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(source, step), "日");
}

#[test]
fn chart_names_missing_characters_and_narrows_span() {
    let source = r#"[figure]
title = "Visitors"
alt = "Visitors by month."

[chart.visits]
x = "month"
series = [
    { column = "north", label = "Checked 日 then م" },
    { column = "south", label = "South" },
]

[chart.visits.data]
month = ["2026-01", "2026-02", "2026-03"]
north = [120, 135, 160]
south = [90, 95, 100]
"#;
    let report = check(source);
    assert_eq!(report.findings().counts.error, 1, "{report:?}");
    let d = t001(&report, "chart.visits.series[0].label");
    assert_eq!(
        d.message,
        "chart.visits.series[0].label has 2 characters the kit's fonts lack: \
         '日' (U+65E5, Han) and 'م' (U+0645, Arabic). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(source, d), "日");

    // Chart title with Hebrew characters.
    let title_source = source
        .replace("title = \"Visitors\"", "title = \"שלום\"")
        .replace("Checked 日 then م", "North");
    let report = check(&title_source);
    let d = t001(&report, "figure.title");
    assert_eq!(
        d.message,
        "figure.title has 4 characters the kit's fonts lack: \
         'ש' (U+05E9, Hebrew), 'ל' (U+05DC, Hebrew), 'ו' (U+05D5, Hebrew) \
         and 'ם' (U+05DD, Hebrew). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(&title_source, d), "ש");
}

#[test]
fn timeline_table_and_math_report_all_missing_characters_with_narrow_spans() {
    // Multi-line timeline item label collects missing characters across lines.
    let timeline = r#"[figure]
title = "Plan"
alt = "A plan."

[chart.plan]
kind = "timeline"
lanes = ["ops"]
spans = [{ lane = "ops", label = "Phase 日\nStage م", from = "2026-01-01", to = "2026-02-01" }]
"#;
    let report = check(timeline);
    let d = t001(&report, "chart.plan.spans[0].label");
    assert_eq!(
        d.message,
        "chart.plan.spans[0].label has 2 characters the kit's fonts lack: \
         '日' (U+65E5, Han) and 'م' (U+0645, Arabic). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(timeline, d), "日");

    // Math label with missing characters in both words and formula.
    let math = "[figure]\nmath = true\nareas = \"a\"\n[box.a]\nlabel = 'Check م and $x 中$'\n";
    let report = check(math);
    let d = t001(&report, "box.a.label");
    assert_eq!(
        d.message,
        "box.a.label has 2 characters the kit's fonts lack: \
         'م' (U+0645, Arabic) and '中' (U+4E2D, Han). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(math, d), "م");

    // Table cell narrows to the first missing Han character.
    let table = r#"[figure]
areas = "loan"

[box.loan]
label = "Loan"
table = '''
id: integer PK
due: 日付
'''
"#;
    let report = check(table);
    let d = t001(&report, "box.loan.table");
    assert_eq!(
        d.message,
        "box.loan.table has 2 characters the kit's fonts lack: \
         '日' (U+65E5, Han) and '付' (U+4ED8, Han). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(table, d), "日");
}

#[test]
fn builtin_kit_covers_greek_cyrillic_and_common_symbols_while_refusing_unsupported_scripts() {
    // Issue #409 finish line: all 6 previously-failing labels and all 12 symbols render cleanly
    // in light & dark SVG and PNG on the built-in kit.
    let covered = r#"[figure]
title = "Greek Ω, Cyrillic Привет, and symbols ✓ ★"
alt = "Boxes showing Greek, Cyrillic, and common UI symbols."
areas = """
ohm   greek   cyr
done  implies keys
"""

[box.ohm]
label = "Ω ohm"
note = "α β γ δ"
color = "blue"

[box.greek]
label = "α β"
note = "✗ fail ⚠ warn"
color = "orange"

[box.cyr]
label = "Привет"
note = "Склад"
color = "jade"

[box.done]
label = "✓ done"
note = "★ ☆"
color = "green"

[box.implies]
label = "A ⇒ B"
note = "⇐ ⇔"
color = "iris"

[box.keys]
label = "Ctrl+C ⌘"
note = "⌥ ⇧ ⏎"
color = "cyan"

[[edge]]
from = "ohm"
to = "greek"
label = "A ⇒ B"

[[edge]]
from = "done"
to = "implies"
label = "✓ ✗"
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
                "covered.toml",
                covered.as_bytes(),
                None,
                &Options {
                    theme,
                    want,
                    geometry: false,
                },
            );
            assert!(
                outcome.report.ok(),
                "{theme} {want:?}: {:?}",
                outcome.report.findings().diagnostics.as_slice()
            );
            assert!(outcome.artifact.is_some());
        }
    }

    // Arabic, Hebrew, Chinese, and Japanese still fail with T001 naming their script.
    for (label, script) in [
        ("مرحبا", "Arabic"),
        ("שלום", "Hebrew"),
        ("中文", "Han"),
        ("かな", "Hiragana"),
    ] {
        let source = format!("[figure]\nareas = \"a\"\n[box.a]\nlabel = \"{label}\"\n");
        let report = check(&source);
        let d = t001(&report, "box.a.label");
        assert!(
            d.message.contains(script),
            "expected {script} in {}",
            d.message
        );
    }
}
