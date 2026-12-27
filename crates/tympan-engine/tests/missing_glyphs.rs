//! T001 names every distinct character the kit's fonts lack and narrows its span to the first
//! missing character across diagrams, sequences, charts, timelines, tables and math (#407).

use tympan_engine::{Code, Diagnostic, Options, Report, Want, run};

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
        .diagnostics()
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
    assert_eq!(report.counts().error, 2, "{report:?}");

    let a = t001(&report, "box.a.label");
    assert_eq!(
        a.message,
        "box.a.label has 2 characters the kit's fonts lack: \
         '✓' (U+2713) and 'Ω' (U+03A9, Greek). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(source, a), "✓");

    let b = t001(&report, "box.b.label");
    assert_eq!(
        b.message,
        "box.b.label has 5 characters the kit's fonts lack: \
         'С' (U+0421, Cyrillic), 'к' (U+043A, Cyrillic), 'л' (U+043B, Cyrillic), \
         'а' (U+0430, Cyrillic) and 'д' (U+0434, Cyrillic). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(source, b), "С");
}

#[test]
fn singular_deduplication_truncation_multiline_and_escapes() {
    // Singular (and repeated occurrences of the same character count once).
    let single = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"Done ✓ again ✓\"\n";
    let report = check(single);
    let d = t001(&report, "box.a.label");
    assert_eq!(
        d.message,
        "box.a.label has 1 character the kit's fonts lack: '✓' (U+2713). \
         Write it in words, or use a kit with a font that has it."
    );
    assert_eq!(slice_of(single, d), "✓");

    // More than 8 distinct characters: total count + first 8 + "and N more".
    let many = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"αβγδεζηθικ\"\n";
    let report = check(many);
    let d = t001(&report, "box.a.label");
    assert_eq!(
        d.message,
        "box.a.label has 10 characters the kit's fonts lack: \
         'α' (U+03B1, Greek), 'β' (U+03B2, Greek), 'γ' (U+03B3, Greek), \
         'δ' (U+03B4, Greek), 'ε' (U+03B5, Greek), 'ζ' (U+03B6, Greek), \
         'η' (U+03B7, Greek), 'θ' (U+03B8, Greek) and 2 more. \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(many, d), "α");

    // Multiline label collects missing characters across all lines and narrows accurately.
    let multi = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"First ✓\\nSecond Ω\"\n";
    let report = check(multi);
    let d = t001(&report, "box.a.label");
    assert_eq!(
        d.message,
        "box.a.label has 2 characters the kit's fonts lack: \
         '✓' (U+2713) and 'Ω' (U+03A9, Greek). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(multi, d), "✓");

    // Missing character only on line 2 of a multiline label points at line 2.
    let second_line = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"Line 1\\nСклад\"\n";
    let report = check(second_line);
    let d = t001(&report, "box.a.label");
    assert_eq!(slice_of(second_line, d), "С");

    // Escaped Unicode in a TOML basic string highlights the escape sequence.
    let escaped = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"Checked \\u2713 then \\u03A9\"\n";
    let report = check(escaped);
    let d = t001(&report, "box.a.label");
    assert_eq!(
        d.message,
        "box.a.label has 2 characters the kit's fonts lack: \
         '✓' (U+2713) and 'Ω' (U+03A9, Greek). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(escaped, d), "\\u2713");
}

#[test]
fn sequence_names_missing_characters_in_participant_and_step() {
    let source = r#"[figure]
title = "Dispatch"
alt = "A dispatch sequence."

[sequence]
lifelines = ["depot", "van"]
steps = '''
depot -> van: Checked ✓ then Ω
'''

[box.depot]
label = "Склад"
"#;
    let report = check(source);
    assert_eq!(report.counts().error, 2, "{report:?}");

    let head = t001(&report, "box.depot.label");
    assert_eq!(
        head.message,
        "box.depot.label has 5 characters the kit's fonts lack: \
         'С' (U+0421, Cyrillic), 'к' (U+043A, Cyrillic), 'л' (U+043B, Cyrillic), \
         'а' (U+0430, Cyrillic) and 'д' (U+0434, Cyrillic). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(source, head), "С");

    let step = t001(&report, "sequence.steps");
    assert_eq!(
        step.message,
        "sequence.steps has 2 characters the kit's fonts lack: \
         '✓' (U+2713) and 'Ω' (U+03A9, Greek). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(source, step), "✓");
}

#[test]
fn chart_names_missing_characters_and_narrows_span() {
    let source = r#"[figure]
title = "Visitors"
alt = "Visitors by month."

[chart.visits]
x = "month"
series = [
    { column = "north", label = "Checked ✓ then Ω" },
    { column = "south", label = "South" },
]

[chart.visits.data]
month = ["2026-01", "2026-02", "2026-03"]
north = [120, 135, 160]
south = [90, 95, 100]
"#;
    let report = check(source);
    assert_eq!(report.counts().error, 1, "{report:?}");
    let d = t001(&report, "chart.visits.series[0].label");
    assert_eq!(
        d.message,
        "chart.visits.series[0].label has 2 characters the kit's fonts lack: \
         '✓' (U+2713) and 'Ω' (U+03A9, Greek). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(source, d), "✓");

    // Chart title with Cyrillic characters.
    let title_source = source
        .replace("title = \"Visitors\"", "title = \"Склад\"")
        .replace("Checked ✓ then Ω", "North");
    let report = check(&title_source);
    let d = t001(&report, "figure.title");
    assert_eq!(
        d.message,
        "figure.title has 5 characters the kit's fonts lack: \
         'С' (U+0421, Cyrillic), 'к' (U+043A, Cyrillic), 'л' (U+043B, Cyrillic), \
         'а' (U+0430, Cyrillic) and 'д' (U+0434, Cyrillic). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(&title_source, d), "С");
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
spans = [{ lane = "ops", label = "Phase ✓\nStage Ω", from = "2026-01-01", to = "2026-02-01" }]
"#;
    let report = check(timeline);
    let d = t001(&report, "chart.plan.spans[0].label");
    assert_eq!(
        d.message,
        "chart.plan.spans[0].label has 2 characters the kit's fonts lack: \
         '✓' (U+2713) and 'Ω' (U+03A9, Greek). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(timeline, d), "✓");

    // Math label with missing characters in both words and formula.
    let math = "[figure]\nmath = true\nareas = \"a\"\n[box.a]\nlabel = 'Check ✓ and $x 中$'\n";
    let report = check(math);
    let d = t001(&report, "box.a.label");
    assert_eq!(
        d.message,
        "box.a.label has 2 characters the kit's fonts lack: \
         '✓' (U+2713) and '中' (U+4E2D, Han). \
         Write them in words, or use a kit with a font that has them."
    );
    assert_eq!(slice_of(math, d), "✓");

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
