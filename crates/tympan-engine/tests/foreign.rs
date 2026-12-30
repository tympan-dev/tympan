//! A label may stand only in a container that holds an end of its edge.

use tympan_engine::{Options, Want, run};

/// A label nudged wholly inside `c`, which holds neither `a` nor `b`.
const FIGURE: &str = r#"[figure]
areas = """
a b
c .
"""
[box.a]
label = "Mill"
[box.b]
label = "Bakery"
[box.c]
label = "Store"
min_width = 160
areas = "c1"
[box.c1]
label = "Shelf"
[[edge]]
from = "a"
to = "b"
label = "flour"
label_offset = [-60, 110]
"#;

#[test]
fn a_label_nudged_into_a_foreign_container_is_refused() {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let outcome = run("f.toml", FIGURE.as_bytes(), None, &options);
    assert!(!outcome.report.ok() && outcome.artifact.is_none());
    let found = outcome.report.findings().diagnostics.as_slice();
    assert!(
        found
            .iter()
            .any(|d| d.code().to_string() == "G005" && d.message.contains("overlaps box 'c'")),
        "{found:?}"
    );
}
