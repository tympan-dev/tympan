//! Ranges between two columns, `bands = [{ y = ["low", "high"] }]`, from source to drawing.

mod report_schema_support;

use report_schema_support::validate;
use tympan_engine::{Options, Want, run};
use tympan_model::chart::DataFiles;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::Point;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::Rgb8;
use tympan_model::placed::Placed;
use tympan_model::scale::Scale;

const EXAMPLE: &str = include_str!("../../../examples/ranges.toml");
const RIVER: &str = include_str!("../../../gallery/showcase/river.toml");

/// The data beside [`RIVER`].
struct River;

impl DataFiles for River {
    fn read(&self, _: &str) -> Option<Vec<u8>> {
        Some(include_bytes!("../../../gallery/showcase/river.csv").to_vec())
    }
}

/// A line of `v` with a range from `lo` to `hi`, and `keys` on the chart.
fn figure(keys: &str, band: &str, [v, lo, hi]: [&str; 3]) -> String {
    let t: Vec<String> = (1..=v.split(',').count()).map(|n| n.to_string()).collect();
    format!(
        "[figure]\ntitle = \"Frost\"\nalt = \"Frost.\"\n\n[chart.c]\nx = \"t\"\n{keys}\nseries = \
         [{{ column = \"v\" }}]\nbands = [{{ y = [\"lo\", \"hi\"]{band} }}]\n[chart.c.data]\nt = \
         [{}]\nv = [{v}]\nlo = [{lo}]\nhi = [{hi}]\n",
        t.join(", ")
    )
}

const V: &str = "3, 4, 4, 5, 6, 5, 4, 4";
const NAMED: &str = ", label = \"Usual\"";

fn report(source: &str, theme: &str) -> (bool, String) {
    let options = Options {
        theme,
        want: Want::ReportOnly,
        geometry: false,
    };
    let outcome = run("c.toml", source.as_bytes(), None, &options);
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    assert_eq!(validate(&json), Ok(()), "{json}");
    (outcome.report.ok(), json)
}

fn refused(source: &str, code: &str, said: &str) {
    let (ok, json) = report(source, "");
    assert!(
        !ok && json.contains(&format!("\"code\": \"{code}\"")),
        "{json}"
    );
    assert!(json.contains(said), "{json}");
}

fn placed(source: &str) -> Placed {
    draw(&tympan_source::parse("c.toml", source.as_bytes()).expect("parses"))
}

fn draw(figure: &Figure) -> Placed {
    let kit = tympan_kit::builtin("light").expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let chart = figure.charts().standalone().expect("a chart");
    tympan_chart::place(figure, chart, &kit, &fonts).expect("placed")
}

fn areas(ops: &[Op]) -> Vec<(&[Point], &[Point])> {
    let area = |op: &'_ Op| matches!(op.kind, OpKind::Area { .. });
    ops.iter()
        .filter(|op| area(op))
        .filter_map(|op| match &op.kind {
            OpKind::Area { upper, lower, .. } => Some((upper.as_slice(), lower.as_slice())),
            _ => None,
        })
        .collect()
}

fn rect(placed: &Placed, part: ChartPart) -> tympan_kernel::Rect {
    let named =
        |n: &usize| matches!(placed.items().get(*n), Some(ItemRef::Chart(_, p)) if *p == part);
    let n = (0..placed.scene().items.len())
        .find(named)
        .expect("a label");
    placed.scene().items[n].rect
}

#[test]
fn the_axis_holds_both_ends_of_a_range() {
    let source = figure("", NAMED, ["5, 5, 5", "-7, 1, 2", "8, 31, 9"]);
    let placed = placed(&source);
    let axis = placed.axis();
    assert_eq!(
        (axis[0].as_str(), axis[axis.len() - 1].as_str()),
        ("−10", "40")
    );
    let (ok, json) = report(&source, "");
    assert!(ok, "{json}");
}

#[test]
fn a_stated_end_that_would_cut_a_range_is_refused_and_widened() {
    let source = figure("y = { to = 8 }", NAMED, ["5, 5, 5", "1, 1, 2", "8, 31, 9"]);
    refused(&source, "G014", "the greatest is 31 (hi, row 2)");
    refused(&source, "G014", "Widen chart.c.y.to to");
    let log = figure("y = { scale = \"log\" }", NAMED, ["5, 5", "0, 1", "8, 9"]);
    refused(&log, "G014", "lo at 1 is 0");
}

/// A hole parts the range, a row alone is an upright line, and a range may end early. The line
/// it lies under runs on through all of it.
#[test]
fn a_range_with_a_hole_and_an_early_end() {
    let source = figure(
        "",
        NAMED,
        [
            V,
            "0, 1, nan, 3, 3, nan, 2, nan",
            "6, 7, nan, 8, 9, nan, 8, nan",
        ],
    );
    let placed = placed(&source);
    let ops = &placed.drawing().ops;
    let line = ops.iter().find_map(|op| match &op.kind {
        OpKind::Line { points, .. } if points.len() == 8 => Some(points),
        _ => None,
    });
    let x: Vec<i32> = line
        .expect("an unbroken line")
        .iter()
        .map(|p| p.x)
        .collect();
    let areas = areas(ops);
    let rows: Vec<Vec<i32>> = areas
        .iter()
        .map(|(upper, lower)| {
            assert!(
                upper
                    .iter()
                    .zip(*lower)
                    .all(|(a, b)| a.x == b.x && a.y < b.y)
            );
            upper.iter().map(|p| p.x).collect()
        })
        .collect();
    assert_eq!(rows, [vec![x[0], x[1]], vec![x[3], x[4]]]);
    let alone = ops.iter().any(|op| {
        matches!(&op.kind, OpKind::Line { points, .. }
            if points.len() == 2 && points.iter().all(|p| p.x == x[6]) && points[0].y < points[1].y)
    });
    assert!(alone, "the seventh row has both ends and no neighbour");
    let (ok, json) = report(&source, "");
    assert!(ok, "{json}");
}

#[test]
fn a_name_stands_in_its_range_and_the_gridlines_give_way() {
    let placed = placed(&figure(
        "",
        NAMED,
        [V, "0, 0, 0, 0, 0, 0, 0, 0", "9, 9, 9, 9, 9, 9, 9, 9"],
    ));
    let name = rect(&placed, ChartPart::Band(0));
    let ops = &placed.drawing().ops;
    let (upper, lower) = areas(ops)[0];
    assert!(upper[0].x < name.x0 && name.x1 < upper[7].x);
    assert!(upper[0].y < name.y0 && name.y1 < lower[0].y);
    for op in ops {
        if let OpKind::Rule { from, to, .. } = &op.kind {
            let beside = to.x < name.x0 || name.x1 < from.x || to.y < name.y0 || name.y1 < from.y;
            assert!(beside, "a line runs through the name");
        }
    }
}

#[test]
fn a_name_with_no_room_inside_stands_at_the_right() {
    let source = figure(
        "",
        ", label = \"The usual range\"",
        [
            V,
            "2.9, 3.9, 3.9, 4.9, 5.9, 4.9, 3.9, 3.9",
            "3.1, 4.1, 4.1, 5.1, 6.1, 5.1, 4.1, 4.1",
        ],
    );
    let placed = placed(&source);
    let end = areas(&placed.drawing().ops)[0].0[7].x;
    assert!(rect(&placed, ChartPart::Band(0)).x0 > end);
    let (ok, json) = report(&source, "");
    assert!(ok, "{json}");
}

#[test]
fn a_range_that_cannot_be_drawn_is_refused_at_its_row() {
    let bad = figure("", "", ["5, 5, 5", "1, 6, 2", "8, 4, 9"]);
    refused(&bad, "S021", "Row 2 in the inline data");
    refused(&bad, "S021", "is above its high end");
    let never = figure("", "", ["5, 5", "1, nan", "nan, 4"]);
    refused(&never, "S021", "has both");
    let good = figure("", NAMED, ["5, 5", "1, 1", "8, 9"]);
    refused(&good.replace("\"hi\"]", "\"high\"]"), "S022", "high");
    refused(&good.replace("\"hi\"]", "9]"), "S021", "lo");
    let moved = good.replace(
        "label = \"Usual\"",
        "label = \"Usual\", label_offset = [0, 9]",
    );
    refused(&moved, "S013", "is not moved");
    refused(&good.replace("Usual", "Usual {y}"), "S013", "no one {y}");
    refused(
        &good.replace("x = \"t\"", "x = \"t\"\nkind = \"bar\""),
        "S013",
        "in a line chart",
    );
    refused(
        &good.replace("x = \"t\"", "x = \"t\"\nkind = \"area\""),
        "S013",
        "in a line chart",
    );
    refused(
        &good.replace("x = \"t\"", "x = \"t\"\npanels = true"),
        "S013",
        "in a line chart",
    );
}

/// The figure with a second range, `other` as its low ends and its high ones.
fn with(other: &str, keys: &str) -> String {
    let (low, high) = other.split_once('/').expect("two");
    figure("", "", ["5, 5, 5", "1, 1, 1", "9, 9, 9"]).replace(
        "\"hi\"] }]",
        &format!("\"hi\"] }}, {{ y = [\"a\", \"b\"]{keys} }}]"),
    ) + &format!("a = [{low}]\nb = [{high}]\n")
}

/// Two ranges may meet or lie one inside the other, and may not cross.
#[test]
fn ranges_that_cross_are_refused_at_the_row() {
    // Over the edge at one row; the wider at one row and the narrower at another; from inside to
    // outside; past the other in a row where that has a gap.
    refused(
        &with("3, 5, 5/6, 10, 6", ""),
        "S013",
        "not inside the second",
    );
    refused(
        &with("0, 3, 3/5, 6, 6", ""),
        "S013",
        "at row 1 of the inline data neither",
    );
    refused(
        &with("3, 0, 3/6, 10, 6", ""),
        "S013",
        "nor the second inside the first at row 1",
    );
    refused(&with("10, 0, 0/12, 1, 1", ""), "S013", "at row 1");
    let gap = with("3, 3, 3/6, 6, 6", "").replace("lo = [1, 1, 1]", "lo = [1, nan, 1]");
    refused(&gap, "S013", "at row 2");
    refused(
        &with("1, 1, 1/9, 9, 9", ""),
        "S013",
        "the same at every row",
    );
    refused(
        &with("3, 3, 3/6, 6, 6", ", color = \"red\""),
        "S013",
        "the same `color`",
    );
    for fine in [
        "9, 10, 9/12, 12, 12",
        "10, nan, 0/12, nan, 1",
        "3, 1, 4/6, 9, 4",
        "3, nan, 3/6, nan, 6",
        "0, 1, 0/9, 9, 10",
    ] {
        let (ok, json) = report(&with(fine, ""), "");
        assert!(ok, "{fine}: {json}");
    }
}

/// `steps` ranges inside one another, written narrowest first, in one hue.
fn fan(steps: usize, color: &str, name: &str) -> String {
    let bands: Vec<String> = (0..steps)
        .map(|n| {
            let label = name.replace('#', &(n + 1).to_string());
            format!("{{ y = [\"l{n}\", \"h{n}\"], color = \"{color}\"{label} }}")
        })
        .collect();
    let mut source = format!(
        "[figure]\ntitle = \"Frost\"\nalt = \"Frost.\"\n\n[chart.c]\nx = \"t\"\nseries = [{{ \
         column = \"v\", color = \"{color}\" }}]\nbands = [{}]\n[chart.c.data]\nt = [1, 2, 3, 4]\n\
         v = [50, 50, 52, 50]\n",
        bands.join(", ")
    );
    for n in 0..steps {
        let by = 10 * (n + 1);
        source += &format!(
            "l{n} = [50, {}, {}, {}]\nh{n} = [50, {}, {}, {}]\n",
            50 - by,
            48 - by,
            49 - by,
            50 + by,
            53 + by,
            52 + by
        );
    }
    source
}

const STEP: &str = ", label = \"Step #\"";

#[test]
fn ranges_inside_one_another_are_painted_widest_first_each_deeper() {
    let kit = tympan_kit::builtin("light").expect("a kit");
    let blue = kit
        .palette
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == "blue");
    let blue = *blue.expect("blue").1;
    for steps in 1..=3 {
        let placed = placed(&fan(steps, "blue", STEP));
        let ops = placed.drawing().ops.iter();
        let fills: Vec<_> = ops
            .filter_map(|op| match &op.kind {
                OpKind::Area {
                    upper, lower, fill, ..
                } => Some((lower[1].y - upper[1].y, *fill)),
                _ => None,
            })
            .collect();
        assert!(fills.windows(2).all(|w| w[0].0 > w[1].0), "widest first");
        let drawn: Vec<_> = fills.iter().map(|f| f.1).collect();
        assert_eq!(drawn, tympan_chart::tints(kit.palette.paper, blue, steps));
    }
    refused(&fan(4, "blue", STEP), "S016", "inside 3 other ranges");
}

/// The WCAG 2 contrast ratio.
fn contrast(a: Rgb8, b: Rgb8) -> f64 {
    let light = |c: Rgb8| {
        let channel = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                libm::pow((v + 0.055) / 1.055, 2.4)
            }
        };
        0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `panel`, the faint grey of a panel's border, is no hue: its steps are hard to tell apart.
#[test]
fn quiet_text_reads_on_every_step_and_the_steps_are_apart() {
    for theme in ["light", "dark"] {
        let kit = tympan_kit::builtin(theme).expect("a kit");
        for (name, hue) in &kit.palette.colors {
            for steps in 1..=3 {
                let mut fills = vec![kit.palette.paper];
                fills.extend(tympan_chart::tints(kit.palette.paper, *hue, steps));
                for fill in &fills {
                    for text in [kit.palette.muted, hue.text] {
                        let ratio = contrast(text, *fill);
                        assert!(ratio >= 4.5, "{theme} {name}: {ratio}");
                    }
                }
                for pair in fills.windows(2).filter(|_| name.as_str() != "panel") {
                    let apart = tympan_chart::distance_to_the_eye(pair[0], pair[1]);
                    assert!(apart >= 22, "{theme} {name}, {steps} steps: {apart}");
                }
            }
        }
    }
}

/// Every name is on the tint of its own range alone, or at the right with a leader to it.
#[test]
fn a_name_lies_across_no_edge_of_another_range() {
    let long = ", label = \"The usual range, step #\"";
    let mut inside = 0;
    for source in [
        fan(2, "blue", STEP),
        fan(3, "blue", STEP),
        fan(2, "jade", long),
        fan(3, "jade", long),
        RIVER.to_owned(),
    ] {
        let placed = if source == RIVER {
            let figure = tympan_source::parse_with("c.toml", source.as_bytes(), &River);
            draw(&figure.expect("parses"))
        } else {
            placed(&source)
        };
        let ops = &placed.drawing().ops;
        let edges = areas(ops);
        let end = edges[0].0.last().expect("a point").x;
        for n in 0..edges.len() {
            let name = rect(&placed, ChartPart::Band(n));
            if name.x0 > end {
                continue;
            }
            inside += 1;
            for (upper, lower) in &edges {
                for edge in [upper, lower] {
                    for p in edge.windows(2) {
                        // The edge at 33 places of the step from one row to the next.
                        let at = |k: i32| p[0].x + (p[1].x - p[0].x) / 32 * k;
                        let up = |k: i32| p[0].y + (p[1].y - p[0].y) / 32 * k;
                        let on = |k: &i32| {
                            (name.x0..=name.x1).contains(&at(*k))
                                && (name.y0..=name.y1).contains(&up(*k))
                        };
                        assert!(!(0..=32).any(|k| on(&k)), "an edge through {name:?}");
                    }
                }
            }
            // Of the ranges its middle is in, its own is the narrowest.
            let (x, y) = (name.x0.midpoint(name.x1), name.y0.midpoint(name.y1));
            let holds = |(upper, lower): &&(&[Point], &[Point])| {
                let i = upper.partition_point(|p| p.x < x).max(1);
                let on = |e: &[Point]| {
                    let (a, b) = (e[i - 1], e[i]);
                    a.y + (b.y - a.y) / 64 * ((x - a.x) / ((b.x - a.x) / 64))
                };
                on(upper) < y && y < on(lower)
            };
            let around = edges.iter().filter(holds).count();
            assert!(around >= 1);
            let widest_first = edges.len() - n;
            let own = if source == RIVER { n + 1 } else { widest_first };
            assert_eq!(around, own, "the name of range {n}");
        }
    }
    assert!(inside >= 3, "{inside} names in their ranges");
}

#[test]
fn a_range_among_others_without_a_name_is_told() {
    let (ok, json) = report(&fan(2, "blue", ""), "");
    assert!(ok, "{json}");
    assert_eq!(json.matches("\"code\": \"W020\"").count(), 2, "{json}");
    assert!(json.contains("`l1` to `h1`"), "{json}");
    for quiet in [
        fan(1, "blue", ""),
        fan(3, "blue", STEP),
        with("9, 9, 9/12, 12, 12", ""),
    ] {
        let (ok, json) = report(&quiet, "");
        assert!(ok && !json.contains("\"code\": \"W020\""), "{json}");
    }
}

/// The names of ranges and of the line stand at the right in the order of what they point at.
#[test]
fn a_range_with_no_room_is_pointed_at_where_nothing_else_is() {
    let source = RIVER;
    let figure = tympan_source::parse_with("c.toml", source.as_bytes(), &River);
    let placed = draw(&figure.expect("parses"));
    let (outer, inner) = (
        rect(&placed, ChartPart::Band(0)),
        rect(&placed, ChartPart::Band(1)),
    );
    let line = rect(&placed, ChartPart::SeriesName(0));
    assert!(outer.y1 < inner.y0 && inner.y1 < line.y0);
    // Of three, each a little taller under the line than over it.
    let placed = self::placed(EXAMPLE);
    let rects = [0, 1, 2].map(|n| rect(&placed, ChartPart::Band(n)));
    let line = rect(&placed, ChartPart::SeriesName(0));
    assert!(rects.windows(2).all(|w| w[0].y1 < w[1].y0) && rects[2].y1 < line.y0);
}

fn golden(name: &str, theme: &str, want: Want) {
    let options = Options {
        theme,
        want,
        geometry: false,
    };
    let outcome = run("ranges.toml", EXAMPLE.as_bytes(), None, &options);
    assert!(outcome.report.ok(), "{:?}", outcome.report);
    let drawn = outcome.artifact.expect("a drawing");
    let path = format!("{}/tests/chart_golden/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, &drawn).expect("writes");
    }
    assert!(
        std::fs::read(&path).expect("a golden") == drawn,
        "{name} has changed"
    );
}

#[test]
fn golden_in_both_themes() {
    let png = Want::Png {
        width: None,
        scale: Scale::ONE,
        upscale: true,
    };
    for theme in ["light", "dark"] {
        golden(&format!("ranges-{theme}.svg"), theme, Want::Svg);
        golden(&format!("ranges-{theme}.png"), theme, png);
    }
}

#[test]
fn numbers_in_quotes_are_still_a_band() {
    let source = figure("", NAMED, ["5, 5", "1, 1", "8, 9"]);
    let source = source.replace("[\"lo\", \"hi\"]", "[\"1\", \"2\"]");
    assert!(areas(&placed(&source).drawing().ops).is_empty());
}

#[test]
fn a_name_on_its_range_reads_in_every_hue_and_theme() {
    for theme in ["light", "dark"] {
        for hue in tympan_kit::builtin(theme)
            .expect("a kit")
            .palette
            .colors
            .keys()
        {
            let band = format!(", label = \"Usual\", color = \"{}\"", hue.as_str());
            let source = figure("", &band, ["5, 5", "1, 1", "90, 90"]);
            let (ok, json) = report(&source, theme);
            assert!(ok && !json.contains("\"W002\""), "{theme}: {json}");
        }
    }
}

/// A thin range that ends early, over a line that runs level from there on.
const EARLY: [&str; 3] = [
    "3, 4, 4, 5, 6, 5, 4, 4, 4, 3",
    "2.9, 3.9, 3.9, 4.9, 5.9, 4.9, 3.9, nan, nan, nan",
    "3.1, 4.1, 4.1, 5.1, 6.1, 5.1, 4.1, nan, nan, nan",
];

/// The name has no room in the range, and a leader from its end to the right would lie on the
/// line: the name stands beside the range and has none.
#[test]
fn a_thin_range_that_ends_early_is_named_without_a_leader_along_the_line() {
    let source = figure("", ", label = \"The usual range\"", EARLY);
    let placed = placed(&source);
    let leaders = placed
        .drawing()
        .ops
        .iter()
        .filter(|op| matches!(&op.kind, OpKind::Line { width: 1024, .. }));
    assert_eq!(leaders.count(), 0);
    let (upper, lower) = areas(&placed.drawing().ops)[0];
    let name = rect(&placed, ChartPart::Band(0));
    let near = |p: &Point| {
        let past = |v: i32, low: i32, high: i32| (low - v).max(v - high).max(0);
        past(p.x, name.x0, name.x1) < 16 * 1024 && past(p.y, name.y0, name.y1) < 24 * 1024
    };
    assert!(
        upper.iter().chain(lower).any(near),
        "{name:?} is by no point of the range"
    );
    let (ok, json) = report(&source, "");
    assert!(ok, "{json}");
}
