//! Figures of one width stand on axes and in cells; running words keep the widths of their
//! own figures (#491).

use tympan_model::drawing::OpKind;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::{Kit, TextStyle};
use tympan_model::text::Measure;

const SOURCE: &str = "[figure]\ntitle = \"Late loans\"\nalt = \"Late loans.\"\n\n[chart.c]\n\
x = \"week\"\ny = { unit = \"%\" }\nseries = [{ column = \"late\" }]\n\
marks = [{ x = 11, label = \"12-hour reminder\", note = \"11.1 % that week\" }]\n\
[chart.c.data]\nweek = [10, 11, 12, 13, 14]\nlate = [11, 11.1, 14, 17, 11]\n";

/// The advance of the words of every label of `part`, as drawn.
fn drawn(part: impl Fn(ChartPart) -> bool) -> (Vec<i32>, Kit, tympan_text::Fonts) {
    let figure = tympan_source::parse("w.toml", SOURCE.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let chart = figure.charts().standalone().expect("a chart");
    let placed = tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed");
    let ops = placed.drawing().ops.iter();
    let advances = ops.filter_map(|op| match (&op.kind, placed.items().iter().nth(op.item)) {
        (OpKind::Glyphs { line, .. }, Some(ItemRef::Chart(_, p))) if part(*p) => Some(line.advance),
        _ => None,
    });
    (advances.collect(), kit, fonts)
}

fn plain(fonts: &tympan_text::Fonts, words: &str, style: &TextStyle) -> i32 {
    fonts.shape(words, style).expect("set").advance
}

#[test]
fn a_mark_and_its_note_are_set_in_proportional_figures() {
    let (label, kit, fonts) = drawn(|p| matches!(p, ChartPart::Mark(_)));
    let mut strong = kit.typography.text.edge.clone();
    strong.weight = 700;
    let words = "12-hour reminder";
    assert_eq!(label, [plain(&fonts, words, &strong)]);
    let one_width = fonts.shape_figures(words, &strong).expect("set").advance;
    assert_ne!(
        label,
        [one_width],
        "the two settings must differ for this to say anything"
    );
    let (note, ..) = drawn(|p| matches!(p, ChartPart::MarkNote(_)));
    assert_eq!(
        note,
        [plain(&fonts, "11.1 % that week", &kit.typography.text.note)]
    );
}

#[test]
fn the_ticks_of_both_axes_are_set_in_figures_of_one_width() {
    let (x, kit, fonts) = drawn(|p| matches!(p, ChartPart::XTick(_)));
    let note = &kit.typography.text.note;
    let tabular = |words: &str| fonts.shape_figures(words, note).expect("set").advance;
    // Weeks 10 to 14 are all as wide as one another.
    assert!(
        x.len() > 1 && x.iter().all(|&w| w == tabular("11")),
        "{x:?}"
    );
    assert_ne!(tabular("11"), plain(&fonts, "11", note));
    let (y, ..) = drawn(|p| matches!(p, ChartPart::YTick(_)));
    assert!(
        y.iter()
            .take(y.len().saturating_sub(1))
            .all(|&w| w == tabular("12")),
        "{y:?}"
    );
}
