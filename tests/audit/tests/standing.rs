//! Where text stands ([type RFC, "Where a line stands"]), with the fonts of the built-in kit:
//! baselines on whole units, lines centred by their capitals, flush text by its ink.
//!
//! [type RFC, "Where a line stands"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#where-a-line-stands

use crate::support::overlap::{Subject, before_snap};
use crate::support::{generate, parallel, passing, root};
use tympan_kernel::{Rect, SUBUNITS_PER_UNIT};
use tympan_model::drawing::OpKind;
use tympan_model::figure::Heading;
use tympan_model::id::{FigurePart, ItemRef, Name};
use tympan_model::text::capitals;

const U: i32 = SUBUNITS_PER_UNIT;

/// The committed figures that pass: of the corpus and the showcase.
fn committed() -> Vec<(String, Vec<u8>)> {
    let mut found = passing();
    for entry in std::fs::read_dir(root().join("gallery/showcase")).expect("the showcase") {
        let path = entry.expect("a directory entry").path();
        if path.extension().is_some_and(|e| e == "toml") {
            let source = std::fs::read(&path).expect("a figure");
            found.push((path.display().to_string(), source));
        }
    }
    found
}

/// The baselines of an item's lines, from the top one down.
fn baselines(subject: &Subject, what: &ItemRef) -> Vec<i32> {
    let Some(index) = subject.placed.items().iter().position(|r| r == what) else {
        return Vec::new();
    };
    let ops = subject.placed.drawing().ops.iter();
    let mut found: Vec<i32> = ops
        .filter(|op| op.item == index)
        .filter_map(|op| match &op.kind {
            OpKind::Glyphs { origin, .. } => Some(origin.y),
            _ => None,
        })
        .collect();
    found.sort_unstable();
    found
}

fn rect(subject: &Subject, what: &ItemRef) -> Option<(Rect, Rect)> {
    let index = subject.placed.items().iter().position(|r| r == what)?;
    let item = subject.placed.scene().items.get(index)?;
    Some((item.rect, item.slot))
}

/// The baselines of a figure that are not on a whole unit. A label its author moves by a part
/// of a unit (`label_offset`) stands where it is put, and is not looked at.
fn off_the_grid(source: &[u8]) -> Option<Vec<i32>> {
    let subject = Subject::new(source)?;
    let moved = |what: &ItemRef| match what {
        ItemRef::EdgeLabel(edge) => {
            let decl = subject.figure.edges.get(*edge);
            decl.is_some_and(|e| e.labels.offset.is_some())
        }
        _ => false,
    };
    let items = subject.placed.items();
    let ops = subject.placed.drawing().ops.iter();
    let found = ops
        .filter(|op| !items.get(op.item).is_some_and(moved))
        .filter_map(|op| match &op.kind {
            OpKind::Glyphs { origin, .. } => Some(origin.y),
            _ => None,
        })
        .filter(|y| y.rem_euclid(U) != 0)
        .collect();
    Some(found)
}

#[test]
fn every_baseline_is_on_a_whole_unit() {
    let committed = committed();
    let looked = parallel(committed.len(), |i| off_the_grid(&committed[i].1));
    for ((name, _), found) in committed.iter().zip(looked) {
        let found = found.unwrap_or_default();
        assert!(found.is_empty(), "{name}: {found:?}");
    }
    whole_units(generate::numbered, 1500);
    whole_units(generate::tabled, 600);
}

/// Of the generated figures, those that pass: a figure that is refused is not drawn.
fn whole_units(write: generate::Figures, count: usize) {
    let looked = parallel(count, |i| {
        let source = write(28, i as u64);
        let passes = before_snap(source.as_bytes()).ok();
        off_the_grid(source.as_bytes()).filter(|_| passes)
    });
    let drawn = looked.iter().flatten().count();
    let off: Vec<usize> = looked
        .iter()
        .enumerate()
        .filter(|(_, found)| found.as_ref().is_some_and(|found| !found.is_empty()))
        .map(|(i, _)| i)
        .collect();
    println!(
        "{drawn} figures drawn; a baseline off the grid in {} {off:?}",
        off.len()
    );
    // Text whose ink fills its room, so that no whole baseline holds it, stands where the
    // room is. No figure here has such text: a number never to be raised.
    assert!(off.is_empty(), "{off:?}");
    assert!(drawn * 8 > count, "only {drawn} of {count} are drawn");
}

/// A box that holds only its text, in the type of a box, and that text only words: no grid of its own, no symbol
/// and no formula. Text that a formula makes taller is centred by its line boxes, and which
/// formula is taller is not read here, so a box with any formula is left out; the two ways
/// are told apart by a test of the layout itself.
fn plain(subject: &Subject) -> Vec<&Name> {
    let math = subject.figure.settings.math;
    let formula = |text: &str| math && text.contains('$');
    let boxes = subject.figure.boxes.iter();
    boxes
        .filter(|b| {
            b.inside.container.is_none() && b.look.symbol.is_none() && b.geometry.offset.is_none()
        })
        .filter(|b| {
            b.inside.table.is_none()
                && b.inside.slots.is_none()
                && b.look.text.is_none()
                && !b.is_key
                && b.inside.kind != tympan_model::figure::BoxContentKind::Ellipsis
        })
        .filter(|b| !formula(&b.label.value))
        .filter(|b| !b.note.as_ref().is_some_and(|note| formula(&note.value)))
        .map(|b| &b.name.value)
        .collect()
}

#[test]
fn a_plain_box_is_centred_by_the_capitals_of_its_text() {
    let kit = tympan_kit::builtin("light").expect("the built-in kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let capital = capitals(&fonts, &kit.typography.text.label);
    assert!(capital > 0);
    let mut seen = 0;
    for (name, source) in committed() {
        let Some(subject) = Subject::new(&source) else {
            continue;
        };
        if subject.figure.charts().standalone().is_some() {
            continue;
        }
        for id in plain(&subject) {
            let label = baselines(&subject, &ItemRef::BoxLabel(id.clone()));
            let note = baselines(&subject, &ItemRef::BoxNote(id.clone()));
            let room = rect(&subject, &ItemRef::BoxLabel(id.clone()));
            let (Some(first), Some((_, top))) = (label.first(), room) else {
                continue;
            };
            let last = note.last().or(label.last()).unwrap_or(first);
            // The inside of the box, within its padding: the label's room and the note's.
            let under = rect(&subject, &ItemRef::BoxNote(id.clone()));
            let bottom = under.map_or(top.y1, |(_, slot)| slot.y1);
            // Twice the middle of the text, from the top of its first capitals to its last
            // baseline, against twice the middle of that inside: within half a unit.
            let text = (first - capital) + last;
            let middle = top.y0 + bottom;
            assert!(
                (text - middle).abs() <= U,
                "{name}: {id} is off by {} / 2048",
                text - middle
            );
            seen += 1;
        }
    }
    assert!(seen >= 100, "only {seen} plain boxes were looked at");
}

#[test]
fn flush_text_starts_with_its_ink_on_the_edge() {
    let (mut titles, mut headings) = (0, 0);
    for (name, source) in committed() {
        let Some(subject) = Subject::new(&source) else {
            continue;
        };
        let figure = &subject.figure;
        let theme = figure
            .style
            .theme
            .as_ref()
            .map_or("light", |t| t.value.as_str());
        let kit = tympan_kit::builtin(theme).expect("the built-in kit");
        if let Some((ink, _)) = rect(&subject, &ItemRef::Figure(FigurePart::Title)) {
            assert_eq!(ink.x0, kit.spacing.margin.left, "{name}: the title");
            titles += 1;
        }
        for b in &figure.boxes {
            let Some(container) = &b.inside.container else {
                continue;
            };
            let at = container.heading.as_ref().map(|h| h.value);
            let left = matches!(at, None | Some(Heading::Nw | Heading::Sw));
            let found = rect(&subject, &ItemRef::BoxLabel(b.name.value.clone()));
            if let (true, None, Some((ink, slot))) = (left, &b.look.symbol, found) {
                assert_eq!(ink.x0, slot.x0, "{name}: the heading of {}", b.name.value);
                headings += 1;
            }
        }
    }
    assert!(
        titles >= 20 && headings >= 10,
        "{titles} titles, {headings} headings"
    );
}
