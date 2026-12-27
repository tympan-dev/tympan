//! A box's edges to the row of boxes under it leave as one stem, with no key saying so (#174).

use serde_json::Value;
use tympan_engine::{KitFiles, Options, Want, run};

const TREE: &str = include_str!("fixtures/fork-tree.toml");
const DECISION: &str = include_str!("fixtures/fork-decision.toml");

/// Each route of the figure as its stem (`Value::Null` where it has none) and its corners.
fn routes(source: &str) -> Vec<(Value, Value)> {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: true,
    };
    let report = run("figure.toml", source.as_bytes(), None, &options).report;
    assert!(report.sound(), "{report:?}");
    let json = serde_json::to_value(&report).unwrap_or_default();
    let routes = json["geometry"]["routes"].as_array().cloned();
    routes
        .unwrap_or_default()
        .iter()
        .map(|r| (r["stem"].clone(), r["points"].clone()))
        .collect()
}

/// The stems of the routes, in order.
fn stems(routes: &[(Value, Value)]) -> Vec<&str> {
    routes
        .iter()
        .map(|(stem, _)| stem.as_str().unwrap_or("-"))
        .collect()
}

/// Whether two routes start at one point.
fn leave_as_one(routes: &[(Value, Value)], a: usize, b: usize) -> bool {
    matches!((routes.get(a), routes.get(b)), (Some(a), Some(b)) if a.1[0] == b.1[0])
}

#[test]
fn a_bare_tree_draws_as_a_tree() {
    let found = routes(TREE);
    assert_eq!(
        stems(&found),
        [
            "library>veg",
            "library>veg",
            "library>veg",
            "veg>beans",
            "veg>beans",
            "herbs>basil",
            "herbs>basil"
        ]
    );
    assert!(leave_as_one(&found, 0, 2) && leave_as_one(&found, 3, 4));
}

#[test]
fn a_decision_with_both_ways_on_one_side_forks() {
    let found = routes(DECISION);
    assert_eq!(stems(&found), ["-", "shelf>hand", "shelf>hand"]);
    assert!(leave_as_one(&found, 1, 2));
}

#[test]
fn a_stated_port_takes_one_edge_out_of_the_fork() {
    let source = TREE.replacen(
        "to = \"flowers\"\n",
        "to = \"flowers\"\nfrom_port = \"e\"\n",
        1,
    );
    assert_ne!(source, TREE);
    let found = routes(&source);
    assert_eq!(stems(&found)[..3], ["library>veg", "library>veg", "-"]);
}

/// Labelled lines in different colours fork from every shape, not only diamonds, and spanning
/// tree parents fork from their middle.
#[test]
fn labelled_lines_of_two_colours_fork_from_any_shape() {
    let rect = DECISION.replacen("shape = \"diamond\"\n", "", 1);
    assert_ne!(rect, DECISION);
    assert_eq!(stems(&routes(&rect)), ["-", "shelf>hand", "shelf>hand"]);
    let hex = DECISION.replacen("shape = \"diamond\"\n", "shape = \"hexagon\"\n", 1);
    let coloured = format!("{hex}\n")
        .replacen(
            "label = \"yes\"\n",
            "label = \"yes\"\ncolor = \"jade\"\n",
            1,
        )
        .replacen("label = \"no\"\n", "label = \"no\"\ncolor = \"red\"\n", 1);
    let found = routes(&coloured);
    assert_eq!(stems(&found), ["-", "shelf>hand", "shelf>hand"]);
    assert!(leave_as_one(&found, 1, 2));
}

#[test]
fn spanning_tree_parent_forks_from_its_middle() {
    let one = DECISION
        .replacen("shape = \"diamond\"\n", "", 1)
        .replace("color = \"pink\"", "color = \"jade\"");
    // Even though `shelf` spans both its targets, a tree parent forks from its middle.
    let found = routes(&one);
    assert_eq!(stems(&found), ["-", "shelf>hand", "shelf>hand"]);
    assert!(leave_as_one(&found, 1, 2));

    let narrow = one.replacen(
        "ask    ask\nshelf  shelf\nhand   wait\n",
        "ask  ask    ask\n.    shelf  .\nhand .      wait\n",
        1,
    );
    assert_ne!(narrow, one);
    assert_eq!(stems(&routes(&narrow)), ["-", "shelf>hand", "shelf>hand"]);
}

/// Edges of one trunk, one arriving at a box and one leaving it: each has its own port, or the
/// head would read as the leaving line's own (#278).
#[test]
fn a_trunk_keeps_arriving_and_leaving_ends_apart() {
    let found = routes(include_str!("fixtures/trunk-loop.toml"));
    let arrives = found[0].1.as_array().and_then(|p| p.last());
    let leaves = found[1].1.as_array().and_then(|p| p.first());
    assert!(arrives.is_some() && leaves.is_some());
    assert_ne!(arrives, leaves);
}

/// Lines of one trunk that would part and meet again are drawn apart (#278).
#[test]
fn a_trunk_whose_lines_would_meet_again_is_drawn_apart() {
    let found = routes(include_str!("fixtures/trunk-crossing.toml"));
    assert_eq!(stems(&found)[3], "-");
    assert_eq!(stems(&found)[5], "-");
}

/// Routes placed by hand: the second leaves its trunk mate, comes back and runs under its
/// arrowhead. The trunk excuses only what they run together before they part (#278).
#[test]
fn a_hand_placed_route_back_onto_its_trunk_mate_is_refused() {
    let source = include_str!("fixtures/trunk-returns.toml");
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let report = run("figure.toml", source.as_bytes(), None, &options).report;
    let json = serde_json::to_value(&report).unwrap_or_default();
    let codes: Vec<&str> = json["diagnostics"]
        .as_array()
        .map(|all| all.iter().filter_map(|d| d["code"].as_str()).collect())
        .unwrap_or_default();
    assert!(!codes.is_empty());
    assert!(codes.iter().all(|&code| code == "G007"), "{codes:?}");
}

/// A line of a trunk that ran on through another's head is drawn apart from it (#303).
#[test]
fn lines_of_a_trunk_keep_off_one_anothers_heads() {
    let found = routes(include_str!("fixtures/trunk-heads.toml"));
    assert_eq!(stems(&found), ["-", "-"]);
    assert!(!leave_as_one(&found, 0, 1));
}

/// A self-loop and another edge of its trunk leave one port, and the second goes round the
/// other side: nothing comes back beside the loop's head (#302).
#[test]
fn a_loop_and_its_trunk_mate_part_and_stay_apart() {
    let found = routes(include_str!("fixtures/trunk-loop-head.toml"));
    let xs = |route: usize| -> Vec<f64> {
        let points = found.get(route).and_then(|r| r.1.as_array());
        points
            .into_iter()
            .flatten()
            .filter_map(|p| p[0].as_f64())
            .collect()
    };
    let (other, looped) = (xs(1), xs(2));
    assert!(leave_as_one(&found, 1, 2));
    let port = other.first().copied().unwrap_or_default();
    assert!(other.iter().all(|&x| x <= port), "{other:?}");
    assert!(looped.iter().all(|&x| x >= port), "{looped:?}");
}

/// The built-in kit with strokes of 12 and a corner of 25.75.
struct Heavy;

impl KitFiles for Heavy {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let kit = "kit = 1\nname = \"odd\"\nextends = \"tympan\"\n\n\
                   [edge.default]\nstroke = 12\ncorner = 25.75\n";
        (path == "kit.toml").then(|| kit.as_bytes().to_vec())
    }
}

/// Two edges of one trunk on two lanes, under a heavy kit, could only be drawn with one head on
/// the other line's leg. That is refused now: there is no route for the second (#304).
#[test]
fn a_head_on_a_trunk_mates_leg_is_no_route() {
    let source = include_str!("fixtures/trunk-odd-lanes.toml");
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let report = run("figure.toml", source.as_bytes(), Some(&Heavy), &options).report;
    let json = serde_json::to_value(&report).unwrap_or_default();
    let codes: Vec<&str> = json["diagnostics"]
        .as_array()
        .map(|all| all.iter().filter_map(|d| d["code"].as_str()).collect())
        .unwrap_or_default();
    assert_eq!(codes, ["G012"]);
}

/// A stem whose lines meet again and cannot be drawn apart: the layout used to fall back to
/// the drawing with the meeting in it, and the checker passed it. It refuses it now, so the
/// figure has no route for its last edge (#278).
#[test]
fn a_stem_that_meets_again_and_cannot_be_drawn_apart_is_refused() {
    let source = include_str!("fixtures/trunk-meets-again.toml");
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let report = run("figure.toml", source.as_bytes(), None, &options).report;
    let json = serde_json::to_value(&report).unwrap_or_default();
    let codes: Vec<&str> = json["diagnostics"]
        .as_array()
        .map(|all| all.iter().filter_map(|d| d["code"].as_str()).collect())
        .unwrap_or_default();
    assert_eq!(codes, ["G012"]);
}
