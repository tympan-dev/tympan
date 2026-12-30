//! A container's symbol is kept clear like a text.

use tympan_engine::{Options, Outcome, Want, run};
use tympan_kernel::Role;
use tympan_text::Fonts;

/// An edge that went straight down through the symbol in the heading of `b1`.
const FIGURE: &str = r#"[figure]
areas = """
b0
b1
"""

[box.b0]
label = "x"
areas = """
b0-0 .
"""

[box.b0-0]
label = "Harbour"

[box.b1]
label = "(draft) Bake"
symbol = "queue"
areas = """
b1-0
"""
heading = "ne"

[box.b1-0]
label = "x"

[[edge]]
from = "b1-0"
to = "b1-0"
lane = "above"

[[edge]]
from = "b0-0"
to = "b1-0"
"#;

fn drawn(source: &str) -> Outcome {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options)
}

#[test]
fn a_route_goes_round_the_symbol_of_a_container() {
    assert!(drawn(FIGURE).report.ok());
    let figure = tympan_source::parse("f.toml", FIGURE.as_bytes()).expect("parsed");
    let kit = tympan_kit::builtin("light").expect("the built-in kit");
    let placed =
        tympan_layout::layout(&figure, &kit, &Fonts::new(&kit.typography.fonts)).expect("placed");
    let items = &placed.scene().items;
    // A label that goes by its box's name is that box's symbol.
    let symbol = items
        .iter()
        .zip(placed.items().iter())
        .find(|(item, what)| item.role == Role::Label && what.to_string() == "b1")
        .map(|(item, _)| item.rect)
        .expect("an item for the symbol");
    for segment in items.iter().filter(|item| item.role == Role::Segment) {
        let r = segment.rect;
        assert!(
            r.x0 >= symbol.x1 || r.x1 <= symbol.x0 || r.y0 >= symbol.y1 || r.y1 <= symbol.y0,
            "{r:?} is drawn over the symbol at {symbol:?}"
        );
    }
}

#[test]
fn a_route_written_through_the_symbol_is_refused_and_names_it() {
    let through = FIGURE.replace(
        "from = \"b0-0\"\nto = \"b1-0\"",
        "from = \"b0-0\"\nto = \"b1-0\"\nvia = [[52, 166], [68, 166]]",
    );
    let outcome = drawn(&through);
    assert!(!outcome.report.ok() && outcome.artifact.is_none());
    let found = outcome.report.findings().diagnostics.as_slice();
    assert!(
        found
            .iter()
            .any(|d| d.message.contains("the symbol of box 'b1'")),
        "{found:?}"
    );
}
