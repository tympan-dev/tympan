//! One golden per geometry code: hand-built scenes and findings become these bytes of
//! `tympan.report/v1`. On a mismatch the bytes produced are left in the test's temporary
//! directory, to be read before they replace a golden.

use std::num::NonZeroUsize;

use tympan_engine::findings::from_findings;
use tympan_engine::report::{build, encode};
use tympan_kernel::{Allow, Edge, Finding, Item, Rect, Role, Rule, Scene, admit, check};
use tympan_model::diag::{Diagnostic, KitInfo, RunInfo, Size, Units};
use tympan_model::figure::{
    AllowDecl, AllowedRule, Allows, Areas, BoxDecl, Container, Decor, EdgeDecl, Figure,
    FigureParts, FigureStyle, Grid, Header, Imports, Lane, Settings, SourceFile,
};
use tympan_model::geom::Point;
use tympan_model::id::{FigurePart, ItemRef, ItemTable, Name};
use tympan_model::span::{LineIndex, Located, Span};

mod report_schema_support;

const SOURCE: &str = r#"[figure]
title = "Readings"
areas = """
stations  ingest      validate
forecasts quarantine  archive
"""

[box.stations]
label = "Stations"

[box.ingest]
label = "Ingest"

[box.validate]
label = "Validate incoming readings"
width = 90

[box.forecasts]
label = "Forecasts"
areas = "hourly"

[box.hourly]
label = "Hourly"
offset = [6, 0]

[box.quarantine]
label = "Quarantine"
offset = [0, -20]

[box.archive]
label = "Archive"

[[edge]]
from = "stations"
to = "ingest"
label = "readings"

[[edge]]
id = "replay"
from = "quarantine"
to = "ingest"
label = "replay"
label_offset = [0, 9]
lane = "below"

[[edge]]
from = "ingest"
to = "validate"

[[allow]]
code = "G003"
items = ["stations", "archive"]
reason = "They are meant to touch."
"#;

/// Scene units to sub-units.
fn u(units: i32) -> i32 {
    units * 1024
}

fn r(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect {
        x0: u(x0),
        y0: u(y0),
        x1: u(x1),
        y1: u(y1),
    }
}

/// The span of the `nth` occurrence (from 0) of `needle` in the source.
fn span(needle: &str, nth: usize) -> Span {
    let (start, _) = SOURCE.match_indices(needle).nth(nth).unwrap();
    Span::new(start, start + needle.len())
}

fn at<T>(value: T, needle: &str, nth: usize, path: &str) -> Located<T> {
    Located::new(value, span(needle, nth), path)
}

fn name(text: &str) -> Name {
    Name::new(text).unwrap()
}

fn decl(id: &str, label: &str) -> BoxDecl {
    let header = format!("[box.{id}]");
    BoxDecl::new(
        at(name(id), &header, 0, &format!("box.{id}")),
        at(
            label.to_owned(),
            &format!("\"{label}\""),
            0,
            &format!("box.{id}.label"),
        ),
    )
}

fn grid(rows: &[&[&str]], needle: &str) -> Grid {
    let cells = rows
        .iter()
        .map(|row| row.iter().map(|cell| Name::new(cell)).collect())
        .collect();
    Grid::new(at(Areas::new(cells).unwrap(), needle, 0, "figure.areas"))
}

fn edge(n: usize, from: &str, to: &str) -> EdgeDecl {
    EdgeDecl::new(
        span("[[edge]]", n),
        at(name(from), &format!("\"{from}\""), 0, "from"),
        at(name(to), &format!("\"{to}\""), 0, "to"),
    )
}

fn figure() -> Figure {
    let mut validate = decl("validate", "Validate incoming readings");
    validate.geometry.width = Some(at(u(90), "90", 0, "box.validate.width"));
    let mut forecasts = decl("forecasts", "Forecasts");
    forecasts.inside.container = Some(Container {
        grid: grid(&[&["hourly"]], "\"hourly\""),
        heading: None,
    });
    let mut hourly = decl("hourly", "Hourly");
    let six = Point { x: u(6), y: 0 };
    hourly.geometry.offset = Some(at(six, "[6, 0]", 0, "box.hourly.offset"));
    let mut quarantine = decl("quarantine", "Quarantine");
    let up = Point { x: 0, y: u(-20) };
    quarantine.geometry.offset = Some(at(up, "[0, -20]", 0, "box.quarantine.offset"));

    let mut readings = edge(0, "stations", "ingest");
    readings.labels.main = Some(at("readings".into(), "\"readings\"", 0, "edge[0].label"));
    let mut replay = edge(1, "quarantine", "ingest");
    replay.id = Some(at(name("replay"), "\"replay\"", 0, "edge[1].id"));
    replay.labels.main = Some(at("replay".into(), "\"replay\"", 1, "edge[1].label"));
    let nudge = Point { x: 0, y: u(9) };
    replay.labels.offset = Some(at(nudge, "[0, 9]", 0, "edge[1].label_offset"));
    replay.routing.lane = Some(at(Lane::Below, "\"below\"", 0, "edge[1].lane"));
    let third = edge(2, "ingest", "validate");

    let allow = AllowDecl {
        index: 0,
        span: span("[[allow]]", 0),
        rule: at(
            AllowedRule::from_code(tympan_model::diag::Code::G003).unwrap(),
            "\"G003\"",
            0,
            "allow[0].code",
        ),
        first: at(
            ItemRef::Box(name("stations")),
            "\"stations\"",
            1,
            "allow[0].items",
        ),
        second: Some(at(
            ItemRef::Box(name("archive")),
            "\"archive\"",
            0,
            "allow[0].items",
        )),
        reason: at("They are meant to touch.".into(), "They are", 0, "reason"),
    };
    // The lane of an inner gap is the other form a lane takes.
    assert!(matches!(
        Lane::Row(NonZeroUsize::MIN),
        Lane::Row(n) if n.get() == 1
    ));
    Figure::new(FigureParts {
        source: SourceFile {
            name: "readings.toml".into(),
            lines: LineIndex::new(SOURCE),
        },
        header: Header {
            title: Some(at("Readings".into(), "\"Readings\"", 0, "figure.title")),
            ..Header::default()
        },
        style: FigureStyle::default(),
        grid: grid(
            &[
                &["stations", "ingest", "validate"],
                &["forecasts", "quarantine", "archive"],
            ],
            "stations  ingest",
        ),
        boxes: vec![
            decl("stations", "Stations"),
            decl("ingest", "Ingest"),
            validate,
            forecasts,
            hourly,
            quarantine,
            decl("archive", "Archive"),
        ],
        edges: vec![readings, replay, third],
        decor: Decor::default(),
        allows: Allows {
            geometry: vec![allow],
            ..Allows::default()
        },
        settings: Settings::default(),
        imports: Imports::default(),
    })
    .unwrap()
}

/// A scene under construction, with what each item stands for.
struct Hand {
    scene: Scene,
    items: ItemTable,
}

impl Hand {
    fn new() -> Hand {
        Hand {
            scene: Scene {
                canvas: r(0, 0, 400, 200),
                clearance: u(8),
                items: Vec::new(),
                edges: Vec::new(),
                allows: Vec::new(),
                strokes: Vec::new(),
                groups: Vec::new(),
                curved: tympan_kernel::Curved::default(),
            },
            items: ItemTable::default(),
        }
    }

    fn push(&mut self, item: ItemRef, painted: Item) -> usize {
        self.scene.items.push(painted);
        self.items.push(item)
    }

    fn boxed(&mut self, id: &str, rect: Rect, parent: Option<usize>) -> usize {
        let painted = Item {
            role: Role::Box,
            rect,
            slot: rect,
            parent,
            edge: None,
        };
        self.push(ItemRef::Box(name(id)), painted)
    }

    fn label(&mut self, item: ItemRef, rect: Rect, slot: Rect, parent: Option<usize>) -> usize {
        let painted = Item {
            role: Role::Label,
            rect,
            slot,
            parent,
            edge: None,
        };
        self.push(item, painted)
    }

    /// The segments of figure edge `n` between two boxes already placed.
    fn route(&mut self, n: usize, from: usize, to: usize, legs: &[Rect]) -> usize {
        let e = self.scene.edges.len();
        let first = self.scene.items.len();
        for &rect in legs {
            let painted = Item {
                role: Role::Segment,
                rect,
                slot: rect,
                parent: None,
                edge: Some(e),
            };
            self.push(ItemRef::Edge(n), painted);
        }
        self.scene.edges.push(Edge {
            from,
            to,
            first,
            count: legs.len(),
            trunk: None,
        });
        first
    }

    fn checked(&self) -> Vec<Finding> {
        check(&admit(self.scene.clone()).unwrap())
    }

    fn diagnose(&self, findings: &[Finding]) -> Vec<Diagnostic> {
        from_findings(findings, &self.scene, &self.items, &figure())
    }
}

fn found(rule: Rule, a: usize, b: Option<usize>, dx: i32, dy: i32) -> Finding {
    Finding {
        rule,
        a,
        b,
        dx: u(dx),
        dy: u(dy),
    }
}

/// The bytes of a report of these diagnostics.
fn report(diagnostics: Vec<Diagnostic>) -> String {
    let run = RunInfo {
        tympan: "0.1.0".into(),
        figure: "readings.toml".into(),
        kit: Some(KitInfo {
            name: "tympan".into(),
            theme: "light".into(),
            digest: "sha256:0000".into(),
        }),
        canvas: Some(Size {
            width: Units(u(400)),
            height: Units(u(200)),
        }),
    };
    String::from_utf8(encode(&build(run, diagnostics))).unwrap()
}

fn golden(code: &str, hand: &Hand, findings: &[Finding], expected: &str) {
    let actual = report(hand.diagnose(findings));
    if actual != expected {
        let path = format!("{}/{code}.json", env!("CARGO_TARGET_TMPDIR"));
        std::fs::write(&path, &actual).unwrap();
        panic!("{code} differs from its golden; the bytes produced are in {path}:\n{actual}");
    }
    report_schema_support::validate(&actual).unwrap();
}

/// The same, with the findings the kernel itself makes of the scene.
fn golden_checked(code: &str, hand: &Hand, expected_findings: &[Finding], expected: &str) {
    assert_eq!(hand.checked(), expected_findings);
    golden(code, hand, expected_findings, expected);
}

#[test]
fn g001_names_each_side_that_sticks_out() {
    let mut hand = Hand::new();
    hand.boxed("quarantine", r(-3, -7, 117, 40), None);
    golden_checked(
        "G001",
        &hand,
        &[found(Rule::OutsideCanvas, 0, None, 3, 7)],
        include_str!("report_golden/G001.json"),
    );
}

#[test]
fn g002_points_at_the_offset_of_the_child() {
    let mut hand = Hand::new();
    let outer = hand.boxed("forecasts", r(10, 40, 110, 140), None);
    hand.boxed("hourly", r(34, 60, 114, 100), Some(outer));
    golden_checked(
        "G002",
        &hand,
        &[found(Rule::OutsideParent, 1, Some(0), 4, 0)],
        include_str!("report_golden/G002.json"),
    );
}

#[test]
fn g003_says_which_box_is_where_and_how_far_apart_they_must_be() {
    let mut hand = Hand::new();
    hand.boxed("ingest", r(120, 20, 220, 60), None);
    hand.boxed("quarantine", r(130, 55, 230, 95), None);
    let hit = Finding {
        rule: Rule::BoxOverlap,
        a: 0,
        b: Some(1),
        dx: u(98),
        dy: u(13),
    };
    golden_checked(
        "G003",
        &hand,
        &[hit],
        include_str!("report_golden/G003.json"),
    );
}

#[test]
fn g004_gives_the_ink_the_slot_and_the_fixed_width() {
    let mut hand = Hand::new();
    let owner = hand.boxed("validate", r(240, 20, 330, 60), None);
    let ink = Rect {
        x0: u(219) + 256,
        y0: u(30),
        x1: u(350) + 768,
        y1: u(50),
    };
    hand.label(
        ItemRef::BoxLabel(name("validate")),
        ink,
        r(240, 30, 330, 50),
        Some(owner),
    );
    let overflow = Finding {
        rule: Rule::LabelOverflow,
        a: 1,
        b: None,
        dx: u(20) + 768,
        dy: 0,
    };
    // The ink also leaves the box itself.
    let outside = Finding {
        rule: Rule::OutsideParent,
        a: 1,
        b: Some(0),
        dx: u(20) + 768,
        dy: 0,
    };
    assert_eq!(hand.checked(), [outside, overflow]);
    golden(
        "G004",
        &hand,
        &[overflow],
        include_str!("report_golden/G004.json"),
    );
}

#[test]
fn g005_says_where_the_other_thing_is() {
    let mut hand = Hand::new();
    hand.label(
        ItemRef::EdgeLabel(0),
        r(90, 30, 150, 44),
        r(90, 30, 150, 44),
        None,
    );
    hand.boxed("ingest", r(140, 40, 240, 80), None);
    golden_checked(
        "G005",
        &hand,
        &[found(Rule::LabelCollision, 0, Some(1), 10, 4)],
        include_str!("report_golden/G005.json"),
    );
}

/// Three boxes with `replay` leaving `quarantine` leftwards and going up into `ingest`.
fn replay(hand: &mut Hand, legs: &[Rect]) -> usize {
    let from = hand.boxed("quarantine", r(200, 120, 300, 160), None);
    let to = hand.boxed("ingest", r(120, 20, 180, 60), None);
    hand.route(1, from, to, legs)
}

const ACROSS: (i32, i32, i32, i32) = (149, 139, 200, 141);
const UP: (i32, i32, i32, i32) = (149, 60, 151, 141);

fn legs() -> [Rect; 2] {
    let (a, b) = (ACROSS, UP);
    [r(a.0, a.1, a.2, a.3), r(b.0, b.1, b.2, b.3)]
}

#[test]
fn g006_names_the_leg_the_box_and_the_way_past_it() {
    let mut hand = Hand::new();
    let first = replay(&mut hand, &legs());
    let obstacle = hand.boxed("archive", r(130, 80, 170, 110), None);
    golden_checked(
        "G006",
        &hand,
        &[found(
            Rule::EdgeThroughBox,
            first + 1,
            Some(obstacle),
            22,
            51,
        )],
        include_str!("report_golden/G006.json"),
    );
}

#[test]
fn g007_names_both_legs_and_how_far_they_share() {
    let mut hand = Hand::new();
    let first = replay(&mut hand, &legs());
    let from = hand.boxed("stations", r(10, 120, 70, 160), None);
    let third = hand.route(2, from, 1, &[r(70, 139, 180, 141)]);
    // The second route also stops short, so the kernel finds more than the one shown.
    let shared = found(Rule::EdgeOverlap, first, Some(third), 32, 3);
    assert!(hand.checked().contains(&shared));
    golden(
        "G007",
        &hand,
        &[found(Rule::EdgeOverlap, first, Some(third), 32, 3)],
        include_str!("report_golden/G007.json"),
    );
}

#[test]
fn g008_points_at_the_nudge_of_the_label() {
    let mut hand = Hand::new();
    let first = replay(&mut hand, &legs());
    let label = hand.label(
        ItemRef::EdgeLabel(1),
        r(155, 129, 195, 143),
        r(155, 129, 195, 143),
        None,
    );
    golden_checked(
        "G008",
        &hand,
        &[found(Rule::EdgeOverLabel, first, Some(label), 46, 5)],
        include_str!("report_golden/G008.json"),
    );
}

#[test]
fn g009_says_which_end_is_loose_and_by_how_much() {
    let mut hand = Hand::new();
    let short = [r(149, 139, 196, 141), r(149, 60, 151, 141)];
    let first = replay(&mut hand, &short);
    golden_checked(
        "G009",
        &hand,
        &[found(Rule::RouteBroken, first, Some(0), 0, 0)],
        include_str!("report_golden/G009.json"),
    );
}

#[test]
fn a001_names_the_declaration_not_the_scene_entry() {
    let mut hand = Hand::new();
    let a = hand.boxed("stations", r(10, 20, 70, 60), None);
    let b = hand.boxed("archive", r(240, 120, 300, 160), None);
    // Two scene entries for one declaration, named the other way round.
    hand.scene.allows = vec![Allow {
        rule: Rule::BoxOverlap,
        a: b,
        b: Some(a),
    }];
    let unused = found(Rule::UnusedAllow, 0, None, 0, 0);
    golden_checked(
        "A001",
        &hand,
        &[unused],
        include_str!("report_golden/A001.json"),
    );
}

#[test]
fn a_finding_that_cannot_be_described_is_an_internal_error() {
    let mut hand = Hand::new();
    hand.boxed("ingest", r(0, 0, 10, 10), None);
    hand.boxed("ghost", r(0, 0, 10, 10), None);
    let findings = [
        found(Rule::OutsideCanvas, 9, None, 1, 0),
        found(Rule::BoxOverlap, 0, Some(1), 1, 1),
        found(Rule::BoxOverlap, 0, None, 1, 1),
        found(Rule::UnusedAllow, 0, None, 0, 0),
    ];
    let diagnostics = hand.diagnose(&findings);
    assert_eq!(diagnostics.len(), findings.len());
    assert!(diagnostics.iter().all(|d| d.code().to_string() == "I001"));
    golden(
        "I001",
        &hand,
        &findings[..1],
        include_str!("report_golden/I001.json"),
    );
}

/// Every rule, whatever its items, gives exactly one diagnostic.
#[test]
fn no_finding_is_dropped() {
    let mut hand = Hand::new();
    let first = replay(&mut hand, &legs());
    let label = hand.label(
        ItemRef::Figure(FigurePart::Title),
        r(0, 0, 10, 10),
        r(0, 0, 10, 10),
        None,
    );
    let rules = [
        Rule::OutsideCanvas,
        Rule::OutsideParent,
        Rule::BoxOverlap,
        Rule::LabelOverflow,
        Rule::LabelCollision,
        Rule::EdgeThroughBox,
        Rule::EdgeOverlap,
        Rule::EdgeOverLabel,
        Rule::RouteBroken,
        Rule::UnusedAllow,
    ];
    let indexes = [0, 1, first, first + 1, label, 99];
    let mut findings = Vec::new();
    for rule in rules {
        for a in indexes {
            findings.push(found(rule, a, None, 1, 1));
            for b in indexes {
                findings.push(found(rule, a, Some(b), 1, 1));
            }
        }
    }
    let diagnostics = hand.diagnose(&findings);
    assert_eq!(diagnostics.len(), findings.len());
    for diagnostic in &diagnostics {
        let message = &diagnostic.message;
        assert!(message.ends_with('.'), "{message}");
        assert!(!diagnostic.subjects.is_empty(), "{message}");
    }
}

fn messages(hand: &Hand, findings: &[Finding]) -> Vec<String> {
    let diagnostics = hand.diagnose(findings);
    diagnostics.into_iter().map(|d| d.message).collect()
}

#[test]
fn the_other_shapes_of_a_finding_read_as_sentences() {
    let mut hand = Hand::new();
    hand.boxed("ingest", r(10, 10, 60, 50), None);
    hand.boxed("archive", r(63, 10, 110, 50), None);
    let label = r(200, 10, 240, 24);
    hand.label(ItemRef::EdgeLabel(0), label, label, None);
    hand.label(ItemRef::Figure(FigurePart::Title), label, label, None);
    assert_eq!(
        messages(&hand, &hand.checked()),
        [
            "Box 'ingest' and box 'archive' are only 3 units apart but need 8 units between \
             them, and to separate them 'archive' (to the right of 'ingest') would have to move \
             5 units to the right or 48 units downwards.",
            "The label \"readings\" of edge 'stations>ingest' overlaps the title \
             \"Readings\" (centred on the label) in a 40 x 14 unit area, and to clear it the \
             first label would have to move 40 units to the right or 14 units downwards.",
        ]
    );
}

#[test]
fn each_way_a_route_breaks_is_told_apart() {
    let mut hand = Hand::new();
    let torn = [r(149, 139, 200, 141), r(149, 60, 151, 130)];
    let first = replay(&mut hand, &torn);
    let mark = Item {
        role: Role::Mark,
        rect: r(300, 10, 306, 16),
        slot: r(300, 10, 306, 16),
        parent: None,
        edge: Some(0),
    };
    let mark = hand.push(ItemRef::EdgeMark(1), mark);
    let findings = hand.checked();
    assert_eq!(
        findings,
        [
            found(Rule::RouteBroken, first, Some(first + 1), 0, 0),
            found(Rule::RouteBroken, mark, None, 0, 0),
        ]
    );
    assert_eq!(
        messages(&hand, &findings),
        [
            "Leg 1 of 2 (horizontal) of edge 'replay' ('quarantine' to 'ingest') does not reach \
             leg 2: there are 9 units vertically between them (set here: lane = 'below' on edge \
             'replay').",
            "The arrowhead of edge 'replay' ('quarantine' to 'ingest') touches no leg of its \
             route (set here: lane = 'below' on edge 'replay').",
        ]
    );
}

#[test]
fn numbers_in_messages_have_at_most_two_places_rounded_up() {
    let mut hand = Hand::new();
    hand.boxed(
        "ingest",
        Rect {
            x0: -1,
            y0: 0,
            x1: u(10),
            y1: u(10),
        },
        None,
    );
    assert_eq!(
        messages(&hand, &hand.checked()),
        ["Box 'ingest' reaches outside the 400 x 200 canvas by 0.01 units on the left."]
    );
}

#[test]
fn lanes_may_bend_side_by_side_but_nothing_may_cross_a_bend() {
    use tympan_model::drawing::bends;
    // Strokes of 2, bends of 8, and a second route `apart` inside the turn of the first.
    let scene = |apart: i32| {
        let mut hand = Hand::new();
        for (n, d) in [(0, 0), (1, apart)] {
            let from = hand.boxed("stations", r(90 + d, 0, 110 + d, 10), None);
            let to = hand.boxed("ingest", r(200, 90 - d, 220, 110 - d), None);
            let points = [(100 + d, 10), (100 + d, 100 - d), (200, 100 - d)]
                .map(|(x, y)| Point { x: u(x), y: u(y) });
            let legs = [
                r(99 + d, 10, 101 + d, 101 - d),
                r(99 + d, 99 - d, 200, 101 - d),
            ];
            let first = hand.route(n, from, to, &legs);
            let ink = bends(&points, u(8), u(2))[0].unwrap().ink;
            let bend = Item {
                role: Role::Mark,
                rect: ink,
                slot: ink,
                parent: None,
                edge: hand.scene.items[first].edge,
            };
            hand.push(ItemRef::Edge(n), bend);
        }
        hand
    };
    let between = |hand: &Hand| -> Vec<Finding> {
        let found = hand.checked();
        // The two routes' boxes stand on top of one another and against the other route.
        found
            .into_iter()
            .filter(|f| !matches!(f.rule, Rule::BoxOverlap | Rule::EdgeThroughBox))
            .collect()
    };
    // The kit's lane pitch is 16.
    assert_eq!(between(&scene(16)), []);
    let close = scene(5);
    let found = between(&close);
    assert!(found.iter().all(|f| f.rule == Rule::EdgeOverlap));
    let told = messages(&close, &found).join(" ");
    assert!(told.contains("a bend of"), "{told}");
}
