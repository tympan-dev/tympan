//! Not a test of its own: `AUDIT_LOOK=figure.toml` (and `AUDIT_WIDTH=px`) prints what the
//! overlap detector finds in one figure, for reducing a finding by hand.

use crate::support::overlap::{Subject, detect, detect_snapped, render};
use tympan_engine::Want;

#[test]
fn look_at_one_figure() {
    let Some(path) = std::env::var_os("AUDIT_LOOK") else {
        return;
    };
    let source = std::fs::read(path).expect("the figure");
    let found = match std::env::var("AUDIT_WIDTH").ok() {
        Some(width) => detect_snapped(&source, width.parse().expect("a width")),
        None => render(&source, Want::Svg).artifact.map(|file| {
            let subject = Subject::new(&source).expect("placed");
            detect(&subject, &file)
        }),
    };
    match found {
        Some(faults) => faults.iter().for_each(|f| println!("{f}")),
        None => println!("not ok"),
    }
}
