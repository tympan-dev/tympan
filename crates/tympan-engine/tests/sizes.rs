//! `--geometry` says what size every track and gap came to (#112): written back into the
//! figure, they draw the same figure.

use tympan_engine::{Options, Want, run};

fn report(source: &str) -> serde_json::Value {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: true,
    };
    let outcome = run("figure.toml", source.as_bytes(), None, &options);
    let report = serde_json::to_value(&outcome.report).expect("a report");
    assert_eq!(report["ok"], true, "{report}");
    report
}

/// The source with the gaps of every grid written under its table.
fn pinned(source: &str, grids: &serde_json::Value) -> String {
    let mut pinned = source.to_owned();
    for grid in grids.as_array().expect("grids") {
        let table = match grid["id"].as_str() {
            Some(name) => format!("[box.{name}]\n"),
            None => "[figure]\n".to_owned(),
        };
        let keys: String = ["column_gaps", "row_gaps"]
            .into_iter()
            .filter(|key| !grid[key].as_array().expect("sizes").is_empty())
            .map(|key| format!("{} = {}\n", key.trim_end_matches('s'), grid[key]))
            .collect();
        assert!(pinned.contains(&table), "{table}");
        pinned = pinned.replacen(&table, &format!("{table}{keys}"), 1);
    }
    pinned
}

#[test]
fn every_gap_written_back_draws_the_same_figure() {
    let figures = [
        include_str!("../../../gallery/tympan/05-school-timetable.toml"),
        include_str!("../../../gallery/tympan/06-greenhouse.toml"),
        include_str!("../../../gallery/tympan/10-ferry-terminal.toml"),
    ];
    for source in figures {
        let free = report(source);
        let grids = &free["geometry"]["grids"];
        // The figure's own grid comes first; an empty list would pin nothing and pass.
        assert!(
            !grids[0]["column_gaps"]
                .as_array()
                .expect("sizes")
                .is_empty(),
            "{grids}"
        );
        assert!(grids[0]["id"].is_null());
        let fixed = report(&pinned(source, grids));
        assert_eq!(free["geometry"], fixed["geometry"]);
        assert_eq!(free["canvas"], fixed["canvas"]);
    }
}
