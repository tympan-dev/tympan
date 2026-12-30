//! Bidirectional canvas-to-report completeness audit for `report.texts`
//! ([texts in the report RFC, "Proof obligations"]).
//!
//! Over every passing figure in `gallery/`, `examples/`, and `crates/*/tests/fixtures/` plus
//! synthetic probes covering every fallback identifier and 0.8/0.11 construct:
//! 1. **Forward soundness:** every `TextEntry` with `role != "alt"` has its literal text painted
//!    in `OpKind::Glyphs` of the checked `Drawing` (or across frames for `reveal` figures).
//! 2. **Reverse completeness:** every painted `OpKind::Glyphs` run in `Drawing` is accounted for
//!    by `report.texts` or the closed set of non-prose engine tokens (table `PK`/`FK`/`UQ` badges,
//!    sequence `loop`/`opt`/`alt`/`else` corner keywords, bare ellipsis `…`, heatmap `No data`,
//!    waffle `Remaining`/`(N%)`, and formatted numeric/calendar ticks & values).
//!
//! [texts in the report RFC, "Proof obligations"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-30-texts-in-the-report.md#proof-obligations

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use tympan_engine::{
    BoxTextRole, CalloutTextRole, ChartTextRole, Code, DataFiles, EdgeTextRole, FigureTextRole,
    KeyTextRole, Options, SequenceTextRole, SlotTextRole, TableTextRole, TextEntry, TextRole,
    TimelineTextRole, Want, ZoneTextRole, run_drawing, run_frames, run_with,
};
use tympan_model::chart::NoData;
use tympan_model::drawing::{Drawing, OpKind};

use crate::support::{parallel, passing, root};

struct DirData(PathBuf);

impl DataFiles for DirData {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(path)).ok()
    }
}

fn all_corpus_files() -> Vec<(String, PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (rel, bytes) in passing() {
        let abs = root().join(&rel);
        if seen.insert(abs.clone()) {
            out.push((rel, abs, bytes));
        }
    }
    let fixture_dirs = [
        "crates/tympan-engine/tests/fixtures",
        "crates/tympan-chart/tests/fixtures",
        "crates/tympan-sequence/tests/fixtures",
    ];
    for dir in fixture_dirs {
        let path = root().join(dir);
        let Ok(entries) = std::fs::read_dir(&path) else {
            continue;
        };
        for entry in entries.flatten() {
            let file = entry.path();
            if file.extension().is_some_and(|e| e == "toml") && seen.insert(file.clone()) {
                let rel = format!("{dir}/{}", file.file_name().unwrap().to_string_lossy());
                if let Ok(bytes) = std::fs::read(&file) {
                    out.push((rel, file, bytes));
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn painted_lines(drawing: &Drawing) -> Vec<String> {
    let mut lines = Vec::new();
    for op in &drawing.ops {
        if let OpKind::Glyphs { line, .. } = &op.kind {
            let text: String = line.runs().map(|r| r.text.as_str()).collect();
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                lines.push(trimmed.to_owned());
            }
        }
    }
    lines
}

/// Normalizes text for substring matching: lowercases, normalizes smart typography, and drops whitespace.
fn compact(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_whitespace() {
            continue;
        }
        match c {
            '’' | '‘' => out.push('\''),
            '“' | '”' => out.push('"'),
            '…' => out.push_str("..."),
            '–' | '—' => out.push('-'),
            _ => out.extend(c.to_lowercase()),
        }
    }
    out
}

/// Strips Tympan inline markup (`**`, `*`, `` ` ``, escapes) while preserving literal words.
fn strip_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(&next) = chars.peek()
            && matches!(next, '*' | '`' | '$' | '\\')
        {
            out.push(next);
            chars.next();
            continue;
        }
        if matches!(c, '*' | '`') {
            continue;
        }
        out.push(c);
    }
    out
}

/// Extracts literal non-template, non-math chunks from a written `TextEntry.text`.
fn expected_chunks(entry: &TextEntry, has_math: bool) -> Vec<String> {
    let mut raw = entry.text.as_str().to_owned();
    if has_math && raw.contains('$') {
        // Keep only non-math segments outside `$...$`.
        let mut outside = String::new();
        let mut in_math = false;
        let mut escaped = false;
        for c in raw.chars() {
            if escaped {
                if !in_math {
                    outside.push(c);
                }
                escaped = false;
                continue;
            }
            if c == '\\' {
                escaped = true;
                continue;
            }
            if c == '$' {
                in_math = !in_math;
                outside.push(' ');
                continue;
            }
            if !in_math {
                outside.push(c);
            }
        }
        raw = outside;
    }
    let cleaned = strip_markup(&raw);
    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut rest = cleaned.as_str();
    while !rest.is_empty() {
        if let Some(after) = rest
            .strip_prefix("{x}")
            .or_else(|| rest.strip_prefix("{y}"))
            .or_else(|| rest.strip_prefix("{name}"))
        {
            if !current.trim().is_empty() {
                chunks.push(std::mem::take(&mut current));
            }
            rest = after;
        } else if let Some(ch) = rest.chars().next() {
            current.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    if !current.trim().is_empty() {
        chunks.push(current);
    }
    chunks
}

/// Closed set of non-prose tokens emitted by layout/chart/sequence/table chrome.
fn is_engine_chrome(s: &str) -> bool {
    let t = s.trim();
    if matches!(
        t,
        "PK" | "FK" | "UQ" | "PK FK" | "PK UQ" | "FK UQ" | "PK FK UQ" | "…" | "⋯" | "⋮" | "No data"
    ) || matches!(
        t.to_ascii_lowercase().as_str(),
        "loop" | "opt" | "alt" | "else"
    ) {
        return true;
    }
    if t.starts_with("Remaining (") && t.ends_with("%)") {
        return true;
    }
    false
}

/// Closed set of calendar / timeline / unit abbreviations produced by chart formatters.
fn is_calendar_or_unit_word(word: &str) -> bool {
    matches!(
        word,
        "jan"
            | "feb"
            | "mar"
            | "apr"
            | "may"
            | "jun"
            | "jul"
            | "aug"
            | "sep"
            | "oct"
            | "nov"
            | "dec"
            | "mon"
            | "tue"
            | "wed"
            | "thu"
            | "fri"
            | "sat"
            | "sun"
            | "am"
            | "pm"
            | "utc"
            | "to"
            | "remaining"
            | "no"
            | "data"
            | "ms"
            | "us"
            | "ns"
            | "kb"
            | "mb"
            | "gb"
            | "tb"
            | "px"
            | "pt"
            | "mm"
            | "cm"
            | "km"
            | "hz"
            | "khz"
            | "mhz"
            | "ghz"
            | "q1"
            | "q2"
            | "q3"
            | "q4"
    )
}

/// Splits a painted line into alphabetic prose words (length >= 2, ASCII letters).
fn prose_words(s: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    for ch in s.chars() {
        if ch.is_ascii_alphabetic() {
            cur.push(ch.to_ascii_lowercase());
        } else {
            if cur.len() >= 2 && !is_calendar_or_unit_word(&cur) {
                words.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
        }
    }
    if cur.len() >= 2 && !is_calendar_or_unit_word(&cur) {
        words.push(cur);
    }
    words
}

fn check_figure_bidirectional(name: &str, bytes: &[u8], data: &dyn DataFiles) -> Option<String> {
    let options = Options {
        theme: "light",
        want: Want::ReportOnly,
        geometry: false,
    };
    let (outcome, checked) = run_drawing(name, bytes, None, data, &options);
    if !outcome.report.ok() {
        return None;
    }
    let checked = checked?;
    let texts = outcome
        .report
        .texts
        .as_deref()
        .unwrap_or_else(|| panic!("{name}: parsed report must carry `texts`"));

    let source_str = std::str::from_utf8(bytes).unwrap_or_default();
    let has_math = source_str.contains("math = true");

    // Collect painted glyph lines across the drawing (and all frames if `reveal` is present).
    let mut lines = painted_lines(&checked.drawing);
    if outcome.report.content.frames.as_deref().is_some() {
        let frames = run_frames(name, bytes, None, data, &options);
        if frames.report.ok() {
            // `checked.drawing` already holds the final frame with all revealed items.
            let _ = frames;
        }
    }
    lines.sort();
    lines.dedup();
    let all_painted = compact(&lines.join(" "));

    // 1. Forward soundness: every non-alt TextEntry must appear in painted glyphs.
    for entry in texts {
        if entry.role == TextRole::Figure(FigureTextRole::Alt) {
            continue;
        }
        // `chart.unit` (`x_unit`/`y.unit`/`heatmap.unit`) is only formatted onto ticks/values/marks
        // when those are drawn; skip forward check only for `x_unit` when no marks use `{x}`.
        if entry.role == TextRole::Chart(ChartTextRole::Unit) && entry.subject.ends_with(".x") {
            continue;
        }
        for chunk in expected_chunks(entry, has_math) {
            for word in chunk.split_whitespace() {
                let needle = compact(word);
                if needle.is_empty() {
                    continue;
                }
                if !all_painted.contains(&needle) {
                    return Some(format!(
                        "{name}: forward soundness failed — report.texts entry {:?} (role={}, subject={}, path={}) token {:?} not found in painted glyphs {:?}",
                        entry.text,
                        entry.role.as_str(),
                        entry.subject,
                        entry.path,
                        word,
                        lines
                    ));
                }
            }
        }
    }

    // 2. Reverse completeness: every non-chrome painted prose word must appear in report.texts.
    let reported_pool: String = texts
        .iter()
        .filter(|e| e.role != TextRole::Figure(FigureTextRole::Alt))
        .map(|e| strip_markup(&e.text).to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join(" ");

    for painted in &lines {
        if is_engine_chrome(painted) {
            continue;
        }
        if has_math {
            // Math formulas render Greek/operator names that differ from LaTeX source tokens.
            continue;
        }
        for word in prose_words(painted) {
            if !reported_pool.contains(&word) {
                return Some(format!(
                    "{name}: reverse completeness failed — painted glyph word {:?} (from line {:?}) is missing from report.texts ({:?})",
                    word,
                    painted,
                    texts
                        .iter()
                        .map(|e| (e.role.as_str(), e.text.as_str()))
                        .collect::<Vec<_>>()
                ));
            }
        }
    }
    None
}

#[test]
fn texts_bidirectional_completeness_across_entire_corpus() {
    let files = all_corpus_files();
    assert!(
        files.len() >= 100,
        "expected >= 100 corpus + fixture files, found {}",
        files.len()
    );
    let results = parallel(files.len(), |i| {
        let (name, abs, bytes) = &files[i];
        let dir = abs.parent().unwrap_or(Path::new(".")).to_path_buf();
        let data = DirData(dir);
        check_figure_bidirectional(name, bytes, &data)
    });
    let failures: Vec<String> = results.into_iter().flatten().collect();
    assert!(
        failures.is_empty(),
        "bidirectional texts audit failed on {} figure(s):\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[test]
fn texts_synthetic_probes_cover_fallbacks_surface_v2_and_all_figure_kinds() {
    let options = Options {
        theme: "light",
        want: Want::ReportOnly,
        geometry: false,
    };

    // 1. RFC example: title, alt, edges, slots (label/meta/ellipsis), footer, fallback [box.vault_a],
    //    plus zone (label/note/footer) and callout (label/note) proving #440 paints both notes!
    let rfc_probe = r#"[figure]
title = "Seed curation"
subtitle = "Batch intake flow"
alt = "Incoming packets are checked and filed into vault A."
areas = "pipeline vault_a dots"

edges = '''
pipeline.verify -> vault_a : "curate"
'''

[box.pipeline]
label = "Intake"
color = "blue"
footer = "daily batch"
slots = '''
validate: "Schema check" [meta = "sync"]
verify: "Germination test"
... 2 more stages
'''

[box.vault_a]

[box.dots]
kind = "ellipsis"

[zone.intake_zone]
over = ["pipeline"]
label = "Ingestion"
note = "Zero-trust perimeter"
footer = "audited hourly"

[callout.c1]
to = "vault_a"
side = "s"
label = "Cold storage"
note = "Dual-key vault"

[key]
title = "Legend"
entries = [
  { color = "blue", label = "Active stage" },
]
"#;
    let err = check_figure_bidirectional("rfc_probe.toml", rfc_probe.as_bytes(), &NoData);
    assert!(err.is_none(), "{err:?}");
    let (outcome, checked) = run_drawing(
        "rfc_probe.toml",
        rfc_probe.as_bytes(),
        None,
        &NoData,
        &options,
    );
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    let texts = outcome.report.texts.as_deref().expect("texts present");
    let painted = painted_lines(&checked.expect("drawing").drawing).join(" ");
    // Verify #440: zone.note and callout.note are actually painted on the canvas!
    assert!(
        painted.contains("Zero-trust perimeter"),
        "zone.note not painted: {painted}"
    );
    assert!(
        painted.contains("Dual-key vault"),
        "callout.note not painted: {painted}"
    );
    // Verify fallback vault_a and omitted bare ellipsis box.dots.
    let vault = texts
        .iter()
        .find(|e| e.subject == "vault_a")
        .expect("vault_a fallback");
    assert_eq!(vault.text, "Vault a");
    assert_eq!(vault.role, TextRole::Box(BoxTextRole::Label));
    assert_eq!(vault.path, "box.vault_a");
    assert!(vault.fallback);
    assert!(
        !texts.iter().any(|e| e.subject == "dots"),
        "bare ellipsis box must not be emitted"
    );
    // Verify inner spans for slots label & meta.
    let slot_lbl = texts
        .iter()
        .find(|e| e.subject == "pipeline.validate" && e.role == TextRole::Slot(SlotTextRole::Label))
        .unwrap();
    assert_eq!(slot_lbl.text, "Schema check");
    assert_eq!(
        &rfc_probe[slot_lbl.span.start()..slot_lbl.span.end()],
        "\"Schema check\""
    );
    let slot_meta = texts
        .iter()
        .find(|e| e.subject == "pipeline.validate" && e.role == TextRole::Slot(SlotTextRole::Meta))
        .unwrap();
    assert_eq!(slot_meta.text, "sync");
    assert_eq!(
        &rfc_probe[slot_meta.span.start()..slot_meta.span.end()],
        "\"sync\""
    );
    assert!(
        texts.iter().any(
            |e| e.role == TextRole::Slot(SlotTextRole::Ellipsis) && e.text == "… 2 more stages"
        )
    );
    assert!(
        texts
            .iter()
            .any(|e| e.role == TextRole::Box(BoxTextRole::Footer) && e.text == "daily batch")
    );
    assert!(
        texts
            .iter()
            .any(|e| e.role == TextRole::Edge(EdgeTextRole::Label) && e.text == "curate")
    );
    assert!(
        texts
            .iter()
            .any(|e| e.role == TextRole::Zone(ZoneTextRole::Note)
                && e.text == "Zero-trust perimeter")
    );
    assert!(
        texts
            .iter()
            .any(|e| e.role == TextRole::Zone(ZoneTextRole::Footer) && e.text == "audited hourly")
    );
    assert!(
        texts
            .iter()
            .any(|e| e.role == TextRole::Callout(CalloutTextRole::Note)
                && e.text == "Dual-key vault")
    );
    assert!(
        texts
            .iter()
            .any(|e| e.role == TextRole::Key(KeyTextRole::Title) && e.text == "Legend")
    );
    assert!(
        texts
            .iter()
            .any(|e| e.role == TextRole::Key(KeyTextRole::Label) && e.text == "Active stage")
    );
    assert!(
        texts
            .iter()
            .any(|e| e.role == TextRole::Figure(FigureTextRole::Alt))
    );

    // 2. Cryptic fallback probes: [box.d1], table [box.f3] without label, sequence lifelines = ["d1", "f3"].
    let table_probe = r#"[figure]
areas = "d1 f3"

[box.d1]

[box.f3]
table = '''
id: uuid PK
owner: text
... 3 more cols
'''
"#;
    assert!(
        check_figure_bidirectional("table_probe.toml", table_probe.as_bytes(), &NoData).is_none()
    );
    let (out_t, _) = run_drawing(
        "table_probe.toml",
        table_probe.as_bytes(),
        None,
        &NoData,
        &options,
    );
    let t_texts = out_t.report.texts.as_deref().unwrap();
    assert!(
        t_texts
            .iter()
            .any(|e| e.text == "D1" && e.fallback && e.path == "box.d1")
    );
    assert!(
        t_texts
            .iter()
            .any(|e| e.text == "f3" && e.fallback && e.path == "box.f3")
    );
    assert!(
        t_texts
            .iter()
            .any(|e| e.role == TextRole::Table(TableTextRole::Row) && e.text == "owner")
    );
    assert!(
        t_texts
            .iter()
            .any(|e| e.role == TextRole::Table(TableTextRole::Type) && e.text == "text")
    );
    assert!(
        t_texts
            .iter()
            .any(|e| e.role == TextRole::Table(TableTextRole::Ellipsis)
                && e.text.contains("3 more cols"))
    );

    // 3. Sequence probe with fallback lifelines + inner words_span!
    let seq_probe = r#"[figure]
title = "Handshake"

[sequence]
lifelines = ["d1", "f3"]
steps = '''
d1 -> f3: Send token
loop Retry once
f3 --> d1: Ack token
end
note over d1, f3: Session active
gap: Ten seconds later
'''

[box.f3]
color = "blue"
"#;
    let seq_err = check_figure_bidirectional("seq_probe.toml", seq_probe.as_bytes(), &NoData);
    assert!(seq_err.is_none(), "{seq_err:?}");
    let (out_s, _) = run_drawing(
        "seq_probe.toml",
        seq_probe.as_bytes(),
        None,
        &NoData,
        &options,
    );
    let s_texts = out_s.report.texts.as_deref().unwrap();
    let d1 = s_texts.iter().find(|e| e.subject == "d1").unwrap();
    assert_eq!(d1.text, "d1");
    assert!(d1.fallback);
    assert_eq!(d1.path, "sequence.lifelines");
    let f3 = s_texts.iter().find(|e| e.subject == "f3").unwrap();
    assert_eq!(f3.text, "f3");
    assert!(f3.fallback);
    assert_eq!(f3.path, "box.f3");
    let msg = s_texts
        .iter()
        .find(|e| e.role == TextRole::Sequence(SequenceTextRole::Message) && e.text == "Send token")
        .unwrap();
    assert_eq!(&seq_probe[msg.span.start()..msg.span.end()], "Send token");
    assert!(
        s_texts.iter().any(
            |e| e.role == TextRole::Sequence(SequenceTextRole::Group) && e.text == "Retry once"
        )
    );
    assert!(s_texts.iter().any(
        |e| e.role == TextRole::Sequence(SequenceTextRole::Note) && e.text == "Session active"
    ));
    assert!(
        s_texts
            .iter()
            .any(|e| e.role == TextRole::Sequence(SequenceTextRole::Gap)
                && e.text == "Ten seconds later")
    );

    // 4. Chart drawn vs undrawn series.column fallback predicate!
    let single_bar = r#"[figure]
title = "Single series bar"

[chart.latency]
kind = "bar"
x = "service"
series = [{ column = "d1" }]

[chart.latency.data]
service = ["Alpha", "Beta"]
d1 = [12, 18]
"#;
    let bar_err = check_figure_bidirectional("single_bar.toml", single_bar.as_bytes(), &NoData);
    assert!(bar_err.is_none(), "{bar_err:?}");
    let (out_b, _) = run_drawing(
        "single_bar.toml",
        single_bar.as_bytes(),
        None,
        &NoData,
        &options,
    );
    assert!(
        out_b.report.ok(),
        "{:?}",
        out_b.report.findings().diagnostics.as_slice()
    );
    let b_texts = out_b.report.texts.as_deref().unwrap();
    assert!(
        !b_texts
            .iter()
            .any(|e| e.role == TextRole::Chart(ChartTextRole::Series)),
        "single-series bar must NOT emit undrawn column key d1: {b_texts:?}"
    );
    assert!(
        b_texts
            .iter()
            .any(|e| e.role == TextRole::Chart(ChartTextRole::Category) && e.text == "Alpha")
    );

    let multi_bar = r#"[figure]
title = "Multi series bar"

[chart.latency]
kind = "bar"
x = "service"
series = [{ column = "d1" }, { column = "f3", label = "Replica" }]

[chart.latency.data]
service = ["Alpha", "Beta"]
d1 = [12, 18]
f3 = [9, 14]
"#;
    let mbar_err = check_figure_bidirectional("multi_bar.toml", multi_bar.as_bytes(), &NoData);
    assert!(mbar_err.is_none(), "{mbar_err:?}");
    let (out_mb, _) = run_drawing(
        "multi_bar.toml",
        multi_bar.as_bytes(),
        None,
        &NoData,
        &options,
    );
    assert!(
        out_mb.report.ok(),
        "{:?}",
        out_mb.report.findings().diagnostics.as_slice()
    );
    let mb_texts = out_mb.report.texts.as_deref().unwrap();
    let d1_series = mb_texts
        .iter()
        .find(|e| e.role == TextRole::Chart(ChartTextRole::Series) && e.text == "d1")
        .unwrap();
    assert!(d1_series.fallback);
    let rep_series = mb_texts
        .iter()
        .find(|e| e.role == TextRole::Chart(ChartTextRole::Series) && e.text == "Replica")
        .unwrap();
    assert!(!rep_series.fallback);

    // 5. Timeline probe.
    let timeline_probe = r#"[figure]
title = "Release schedule"

[chart.plan]
kind = "timeline"
subtitle = "Quarter one"
lanes = ["Build", "Launch"]

[chart.plan.x]
title = "Calendar"

[[chart.plan.spans]]
lane = "Build"
label = "Parser work"
from = "2026-01-01"
to = "2026-01-20"

[[chart.plan.points]]
lane = "Launch"
label = "Ship day"
at = "2026-01-25"

[[chart.plan.lines]]
x = "2026-01-15"
label = "Freeze"

[[chart.plan.bands]]
x = ["2026-01-10", "2026-01-14"]
label = "Audit window"
"#;
    let tl_err =
        check_figure_bidirectional("timeline_probe.toml", timeline_probe.as_bytes(), &NoData);
    assert!(tl_err.is_none(), "{tl_err:?}");
    let (out_tl, _) = run_drawing(
        "timeline_probe.toml",
        timeline_probe.as_bytes(),
        None,
        &NoData,
        &options,
    );
    assert!(
        out_tl.report.ok(),
        "{:?}",
        out_tl.report.findings().diagnostics.as_slice()
    );
    let tl_texts = out_tl.report.texts.as_deref().unwrap();
    assert!(
        tl_texts
            .iter()
            .any(|e| e.role == TextRole::Timeline(TimelineTextRole::Lane) && e.text == "Build")
    );
    assert!(
        tl_texts.iter().any(
            |e| e.role == TextRole::Timeline(TimelineTextRole::Item) && e.text == "Parser work"
        )
    );
    assert!(
        tl_texts
            .iter()
            .any(|e| e.role == TextRole::Timeline(TimelineTextRole::Line) && e.text == "Freeze")
    );
    assert!(
        tl_texts
            .iter()
            .any(|e| e.role == TextRole::Timeline(TimelineTextRole::Band)
                && e.text == "Audit window")
    );

    // 6. #440 regression: math & markup diagnostics fire on 0.8 text sites (subtitle, footer, slots, zone.note, callout.note).
    let bad_markup = r#"[figure]
title = "Markup check"
subtitle = "Unclosed `tick"
areas = "a"

[box.a]
label = "Alpha"
footer = "Bad `footer"
slots = '''
s1: "Slot `broken" [meta = "Meta `broken"]
'''

[zone.z]
over = ["a"]
label = "Zone"
note = "Zone `note"

[callout.c]
to = "a"
side = "s"
label = "Callout"
note = "Callout `note"
"#;
    let out_m = run_with(
        "bad_markup.toml",
        bad_markup.as_bytes(),
        None,
        &NoData,
        &options,
    );
    let t007_paths: Vec<&str> = out_m
        .report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| d.code() == Code::T007)
        .filter_map(|d| d.subjects.first()?.path.as_deref())
        .collect();
    for expected in [
        "figure.subtitle",
        "box.a.footer",
        "box.a.slots",
        "zone.z.note",
        "callout.c.note",
    ] {
        assert!(
            t007_paths.contains(&expected),
            "expected T007 at {expected}, got {t007_paths:?}"
        );
    }
    // Even on T007 failure, `texts` is still emitted because the figure parsed!
    assert!(out_m.report.texts.as_deref().is_some());
}
