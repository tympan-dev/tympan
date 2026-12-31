use tympan_kernel::{Allow, Edge, Item, Rect, Role, Rule, Scene, admit, check};
use tympan_model::drawing::OpKind;
use tympan_model::figure::Frames;
use tympan_model::id::ItemRef;

use super::{earlier, part};

fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect {
        x0: x0 * 1024,
        y0: y0 * 1024,
        x1: x1 * 1024,
        y1: y1 * 1024,
    }
}

fn boxed(r: Rect) -> Item {
    Item {
        role: Role::Box,
        rect: r,
        slot: r,
        parent: None,
        edge: None,
    }
}

/// Three boxes in a row that overlap one another, and a line from the first to the third and one
/// from the first to the second.
fn whole() -> (Scene, Vec<u8>) {
    let line = |n: usize, r: Rect| Item {
        role: Role::Segment,
        rect: r,
        slot: r,
        parent: None,
        edge: Some(n),
    };
    let items = vec![
        boxed(rect(10, 10, 50, 40)),
        boxed(rect(52, 10, 90, 40)),
        boxed(rect(92, 10, 130, 40)),
        line(0, rect(50, 20, 92, 21)),
        line(1, rect(50, 30, 52, 31)),
    ];
    let edge = |to: usize, first: usize| Edge {
        from: 0,
        to,
        first,
        count: 1,
        trunk: None,
    };
    let scene = Scene {
        canvas: rect(0, 0, 200, 100),
        clearance: 12 * 1024,
        items,
        edges: vec![edge(2, 3), edge(1, 4)],
        allows: vec![
            Allow {
                rule: Rule::BoxOverlap,
                a: 1,
                b: Some(2),
            },
            Allow {
                rule: Rule::BoxOverlap,
                a: 0,
                b: Some(1),
            },
        ],
        strokes: Vec::new(),
        groups: Vec::new(),
        curved: tympan_kernel::Curved::default(),
    };
    // The third box is in frame 3, the second in frame 2.
    (scene, vec![1, 2, 3, 3, 2])
}

#[test]
fn a_frame_holds_exactly_what_has_appeared() {
    let (whole, of) = whole();
    let (first, second) = (part(&whole, &of, 1), part(&whole, &of, 2));
    assert_eq!((first.items, first.allows), (vec![0], vec![]));
    assert_eq!(second.items, [0, 1, 4]);
    // The exception for the second and third box waits for the third.
    assert_eq!(second.allows, [1]);
    let scene = second.scene;
    assert_eq!(scene.edges.len(), 1);
    assert_eq!((scene.edges[0].from, scene.edges[0].to), (0, 1));
    assert_eq!(scene.edges[0].first, 2);
    assert_eq!(scene.items[2].edge, Some(0));
    assert_eq!(scene.allows[0].a, 0);
    assert!(admit(scene).is_ok());
}

#[test]
fn every_earlier_frame_is_checked_and_its_exceptions_are_its_own() {
    let (whole, of) = whole();
    let mut seen = Vec::new();
    let mut run = |scene: Scene| {
        seen.push(scene.items.len());
        admit(scene).ok().map(|admitted| check(&admitted))
    };
    let found = check(&admit(whole.clone()).expect("admitted"));
    let more = earlier(&whole, &of, 3, &found, &mut run).expect("admitted");
    assert_eq!(seen, [1, 3]);
    // No exception of a pair of which one has yet to appear is called unused, and none that
    // has all it is about is dropped.
    assert_eq!(more, [], "{found:?}");
}

#[test]
fn what_only_a_frame_has_is_reported_in_the_whole_numbering() {
    let (whole, of) = whole();
    // A whole that says nothing: all a frame finds is new, each once, at its first frame.
    let mut run = |scene: Scene| {
        let mut scene = scene;
        scene.allows.clear();
        admit(scene).ok().map(|admitted| check(&admitted))
    };
    let more = earlier(&whole, &of, 3, &[], &mut run).expect("admitted");
    let overlap = more
        .iter()
        .find(|(_, f)| f.rule == Rule::BoxOverlap)
        .expect("an overlap");
    assert_eq!((overlap.0, overlap.1.a, overlap.1.b), (2, 0, Some(1)));
}

/// A fork and a join, each of two colours on a neutral stem, one branch a frame after the other:
/// the shared way is there with the first of them, and nothing of the other.
#[test]
fn a_shared_stem_comes_with_the_first_of_its_edges() {
    let source = br#"[figure]
title = "Where the water goes"
alt = "A high tank feeds the village and the mill, and both return what is left to the pond."
areas = """
. village .
tank . pond
. mill .
"""
[box.tank]
label = "High tank"
[box.village]
label = "Village"
color = "blue"
reveal = 2
[box.mill]
label = "Mill"
color = "orange"
reveal = 3
[box.pond]
label = "Pond"
reveal = 4
[[edge]]
from = "tank"
to = "village"
color = "blue"
trunk = "feed"
[[edge]]
from = "tank"
to = "mill"
color = "orange"
trunk = "feed"
[[edge]]
from = "village"
to = "pond"
color = "blue"
trunk = "back"
[[edge]]
from = "mill"
to = "pond"
color = "orange"
trunk = "back"
reveal = 5
"#;
    let figure = tympan_source::parse("water.toml", source).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let placed = tympan_layout::layout(&figure, &kit, &fonts).expect("placed");
    let frames = Frames::in_figure(&figure).expect("frames");
    let of: Vec<u8> = placed.items().iter().map(|i| frames.of(i)).collect();
    // For each route of a frame: the edge, its whole way and whether it has a stem; and how
    // many arrowheads there are.
    let lines = |frame: u8| {
        let drawing = super::drawing_of(placed.drawing(), &of, frame);
        let mut routes = Vec::new();
        let mut heads = 0;
        for op in &drawing.ops {
            match (&op.kind, placed.items().get(op.item)) {
                (OpKind::Route { points, stem, .. }, Some(ItemRef::Edge(n))) => {
                    routes.push((*n, points.clone(), stem.is_some()));
                }
                (_, Some(ItemRef::EdgeMark(n))) => {
                    assert!(routes.iter().any(|(edge, ..)| edge == n));
                    heads += 1;
                }
                _ => {}
            }
        }
        (routes, heads)
    };
    let (all, _) = lines(5);
    // The village's branch alone, then both, then one branch of the join before the other.
    for (frame, edges) in [
        (2, vec![0]),
        (3, vec![0, 1]),
        (4, vec![0, 1, 2]),
        (5, vec![0, 1, 2, 3]),
    ] {
        let (routes, heads) = lines(frame);
        let shown: Vec<usize> = routes.iter().map(|r| r.0).collect();
        assert_eq!(
            (shown, heads),
            (edges.clone(), edges.len()),
            "frame {frame}"
        );
        for route in &routes {
            assert!(all.contains(route) && route.2, "frame {frame}: {route:?}");
        }
    }
}
