//! Lines of one text stay clear of one another, however high their marks are stacked.

use tympan_model::drawing::OpKind;
use tympan_model::placed::Placed;
use tympan_text::Fonts;

/// A label, a note, a title and an edge label, each with marks over a capital that reach into
/// the descender of the line above.
const STACKED: &str = "gy\\nZ\\u0302\\u0301\\u0308\\u030a";

fn placed(source: &str) -> Placed {
    let figure = tympan_source::parse("f.toml", source.as_bytes()).expect("parsed");
    let kit = tympan_kit::builtin("light").expect("the built-in kit");
    tympan_layout::layout(&figure, &kit, &Fonts::new(&kit.typography.fonts)).expect("placed")
}

/// The top and bottom of the ink of each line of each text, by item.
fn lines(placed: &Placed) -> Vec<(usize, i32, i32)> {
    placed
        .drawing()
        .ops
        .iter()
        .filter_map(|drawn| match &drawn.kind {
            OpKind::Glyphs { line, origin, .. } => {
                Some((drawn.item, origin.y + line.ink.y0, origin.y + line.ink.y1))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn stacked_marks_move_their_line_down() {
    let source = format!(
        "[figure]\ntitle = \"{STACKED}\"\nareas = \"a b\"\n[box.a]\nlabel = \"{STACKED}\"\n\
         note = \"{STACKED}\"\n[box.b]\nlabel = \"x\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n\
         label = \"{STACKED}\"\n"
    );
    let found = lines(&placed(&source));
    let mut pairs = 0;
    for pair in found.windows(2) {
        let [(item, _, bottom), (next, top, _)] = pair else {
            continue;
        };
        if item == next {
            pairs += 1;
            assert!(
                top > bottom,
                "the lines of item {item} meet: {bottom} {top}"
            );
        }
    }
    assert_eq!(pairs, 4);
}

/// Spacing by the font's own ink left these two meeting once their heights were fitted to the
/// grid (#287).
#[test]
fn lines_stay_apart_as_painted() {
    let source = "[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"a\"\n[box.b]\nlabel = \"b\"\n\
                  [[edge]]\nfrom = \"a\"\nto = \"b\"\nlabel = \"/\\nǺ́\"\n";
    let found = lines(&placed(source));
    let pairs: Vec<_> = found
        .windows(2)
        .filter_map(|pair| match pair {
            [(item, _, bottom), (next, top, _)] if item == next => Some(top - bottom),
            _ => None,
        })
        .collect();
    assert!(matches!(pairs.as_slice(), [air] if *air > 0), "{pairs:?}");
}

#[test]
fn ordinary_lines_keep_their_line_height() {
    let source = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"gjpqy\\nÅÉÎ Žluťoučký\"\n";
    let placed = placed(source);
    let baselines: Vec<i32> = placed
        .drawing()
        .ops
        .iter()
        .filter_map(|drawn| match &drawn.kind {
            OpKind::Glyphs { origin, .. } => Some(origin.y),
            _ => None,
        })
        .collect();
    let kit = tympan_kit::builtin("light").expect("the built-in kit");
    assert_eq!(
        baselines[1] - baselines[0],
        kit.typography.text.label.line_height
    );
}
