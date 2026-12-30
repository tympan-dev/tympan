//! A route follows from the arrangement, not from how long a title or label is, nor from an edge
//! added elsewhere.

use tympan_engine::report::encode;
use tympan_engine::{Before, Options, Want, run_against};

const CAFE: &str = r#"[figure]
title = "A repair cafe"
areas = "queue bench test"
[box.queue]
label = "Waiting"
[box.bench]
label = "Bench"
[box.test]
label = "Test"
[[edge]]
from = "queue"
to = "bench"
[[edge]]
from = "bench"
to = "test"
[[edge]]
from = "test"
to = "queue"
label = "still broken"
lane = "column:1"
"#;

const RADIO: &str = r#"[figure]
title = "A community radio evening"
alt = "Callers, field reporters and the music archive feed a studio desk, which goes on air through a transmitter; the broadcast is also recorded and published as a podcast."
areas = """
callers    .     .         .
reporters  desk  onair     transmitter
music      desk  record    podcast
"""

[box.callers]
label = "Callers"
note = "phone line"
color = "blue"

[box.reporters]
label = "Field reporters"
color = "blue"

[box.music]
label = "Music archive"
symbol = "store"
color = "jade"

[box.desk]
label = "Studio desk"
color = "iris"
wrap = false

[box.onair]
label = "On air"
color = "orange"

[box.transmitter]
label = "Transmitter"

[box.record]
label = "Recorder"

[box.podcast]
label = "Podcast feed"
wrap = false

[[edge]]
from = "callers"
to = "desk"
label = "calls"

[[edge]]
from = "reporters"
to = "desk"
label = "clips"

[[edge]]
from = "music"
to = "desk"

[[edge]]
from = "desk"
to = "onair"
label = "live"

[[edge]]
from = "onair"
to = "transmitter"

[[edge]]
from = "desk"
to = "record"
label = "copy"

[[edge]]
from = "record"
to = "podcast"
label = "nightly"

[[edge]]
from = "podcast"
to = "callers"
label = "listeners ring back"
lane = "column:2"
"#;

/// The edges an edit sent another way without naming them.
fn rerouted(before: &str, after: &str) -> Vec<String> {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    let earlier = Before {
        name: "before.toml",
        source: Ok(before.as_bytes()),
    };
    let outcome = run_against("after.toml", after.as_bytes(), earlier, None, &options);
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    let report: serde_json::Value = serde_json::from_slice(&encode(&outcome.report)).unwrap();
    report["changes"]["routes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["change"] == "rerouted" && r["named"] == false)
        .map(ToString::to_string)
        .collect()
}

/// Makes the text after `before` longer.
fn longer(source: &str, before: &str) -> String {
    assert!(source.contains(before), "{before}");
    source.replacen(before, &format!("{before} and a good deal more"), 1)
}

#[test]
fn a_title_does_not_choose_a_side() {
    let title = "title = \"A repair cafe\"\n";
    assert_eq!(rerouted(CAFE, &CAFE.replace(title, "")), [""; 0]);
    assert_eq!(rerouted(CAFE, &longer(CAFE, "title = \"A repair")), [""; 0]);
}

#[test]
fn an_edge_keeps_its_way_when_another_is_added_or_a_label_grows() {
    let added =
        format!("{RADIO}\n[[edge]]\nfrom = \"reporters\"\nto = \"onair\"\nlabel = \"breaking\"\n");
    assert_eq!(rerouted(RADIO, &added), [""; 0]);
    for label in [
        "\"calls",
        "\"clips",
        "\"live",
        "\"copy",
        "\"Studio",
        "\"Podcast",
    ] {
        let after = longer(RADIO, &format!("label = {label}"));
        assert_eq!(rerouted(RADIO, &after), [""; 0], "{label}");
    }
}
