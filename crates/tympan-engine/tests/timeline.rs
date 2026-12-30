//! A timeline through the whole pipeline: placed, judged and drawn, or refused by name.

use tympan_engine::{Options, Outcome, Want, run};
use tympan_kernel::Role;
use tympan_model::drawing::OpKind;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::placed::Placed;

const U: i32 = 1024;
const HEAD: &str = "[figure]\ntitle = \"t\"\nalt = \"a\"\n[chart.c]\nkind = \"timeline\"\n";

fn source(body: &str) -> String {
    format!("{HEAD}{body}")
}

fn checked(body: &str) -> Outcome {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    run("f.toml", source(body).as_bytes(), None, &options)
}

fn said(outcome: &Outcome) -> Vec<String> {
    let found = outcome.report.findings().diagnostics.as_slice();
    found
        .iter()
        .map(|d| format!("{} {}", d.code(), d.message))
        .collect()
}

fn placed(body: &str) -> Placed {
    let figure = tympan_source::parse("f.toml", source(body).as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let timeline = figure.timeline().expect("a timeline");
    tympan_chart::place_timeline(&figure, timeline, &kit, &fonts).expect("placed")
}

/// The left, top, right and bottom of the bar of item `n`, and of its words.
fn parts(placed: &Placed, n: usize) -> [[i32; 4]; 2] {
    let found = |want: fn(&ChartPart) -> Option<usize>| {
        let items = placed.scene().items.iter().enumerate();
        let mut of = items.filter(|(at, _)| {
            matches!(placed.items().get(*at), Some(ItemRef::Chart(_, part)) if want(part) == Some(n))
        });
        let r = of.next().expect("the item").1.rect;
        [r.x0, r.y0, r.x1, r.y1]
    };
    [
        found(|p| match p {
            ChartPart::Item(n) => Some(*n),
            _ => None,
        }),
        found(|p| match p {
            ChartPart::ItemLabel(n) => Some(*n),
            _ => None,
        }),
    ]
}

/// Where the ticks of the axis stand.
fn ticks(placed: &Placed) -> Vec<i32> {
    let ops = placed.drawing().ops.iter();
    ops.filter_map(|op| match &op.kind {
        OpKind::Rule { from, to, .. } if from.x == to.x && to.y - from.y == 5 * U => Some(from.x),
        _ => None,
    })
    .collect()
}

const DAYS: &str = "lanes = [\"a\"]\nx = { from = \"2027-03-01\", to = \"2027-03-10\" }\n";

#[test]
fn a_bar_stands_half_the_gap_inside_the_stretch_to_the_end_of_its_last_day() {
    let body = format!(
        "{DAYS}spans = [\n  {{ lane = \"a\", label = \"one\", from = \"2027-03-01\", to = \
         \"2027-03-04\" }},\n  {{ lane = \"a\", label = \"two\", from = \"2027-03-05\", to = \
         \"2027-03-10\" }},\n]\n"
    );
    let outcome = checked(&body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    let placed = placed(&body);
    let ends = ticks(&placed);
    let (first, last) = (ends[0], ends[ends.len() - 1]);
    let [one, _] = parts(&placed, 0);
    let [two, _] = parts(&placed, 1);
    // Both edges of both bars, not only where the two meet.
    assert!((one[0] - first - 3 * U).abs() <= U, "{one:?} {first}");
    assert!((last - two[2] - 3 * U).abs() <= U, "{two:?} {last}");
    assert!((two[0] - one[2] - 6 * U).abs() <= U, "{one:?} {two:?}");
    assert_eq!(one[1], two[1], "back to back stretches share a row");
    // Four days of ten.
    let four = i64::from(last - first) * 4 / 10;
    assert!((i64::from(one[2] - one[0]) + i64::from(6 * U) - four).abs() <= i64::from(2 * U));
}

#[test]
fn a_stretch_too_short_to_see_keeps_eight_units() {
    let body = "lanes = [\"a\"]\nx = { from = \"2027-01-01\", to = \"2029-12-31\" }\nspans = \
                [{ lane = \"a\", label = \"a day\", from = \"2028-01-01\", to = \"2028-01-01\" }]\n";
    let outcome = checked(body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    let [bar, _] = parts(&placed(body), 0);
    assert_eq!(bar[2] - bar[0], 8 * U);
}

#[test]
fn a_least_bar_at_either_end_of_the_axis_stays_on_it() {
    let body = "lanes = [\"a\", \"b\"]\nx = { from = \"2027-01-01\", to = \"2029-12-31\" }\n\
                spans = [\n  { lane = \"a\", label = \"first\", from = \"2027-01-01\", to = \
                \"2027-01-01\" },\n  { lane = \"b\", label = \"last\", from = \"2029-12-31\", to = \
                \"2029-12-31\" },\n]\n";
    let outcome = checked(body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    let placed = placed(body);
    let ticks = ticks(&placed);
    let [first, _] = parts(&placed, 0);
    let [last, _] = parts(&placed, 1);
    assert_eq!((first[2] - first[0], last[2] - last[0]), (8 * U, 8 * U));
    assert!(first[0] >= ticks[0] - U / 2, "{first:?} {ticks:?}");
    // The axis ends at its stated date, past the last tick.
    let base = placed.drawing().ops.iter().filter_map(|op| match &op.kind {
        OpKind::Rule { from, to, .. } if from.y == to.y => Some(to.x),
        _ => None,
    });
    let end = base.max().expect("an axis");
    assert!(last[2] <= end + U / 2, "{last:?} {end}");
}

/// The rectangle of the name of line or band `want`.
fn name_of(placed: &Placed, want: ChartPart) -> [i32; 4] {
    let mut items = placed.scene().items.iter().enumerate();
    let found = items.find(
        |(at, _)| matches!(placed.items().get(*at), Some(ItemRef::Chart(_, part)) if *part == want),
    );
    let r = found.expect("the name").1.rect;
    [r.x0, r.y0, r.x1, r.y1]
}

/// The dashed lines, each as its group, its x and the ends of each piece.
fn dashed(placed: &Placed) -> Vec<(usize, i32, i32, i32)> {
    let ops = placed.drawing().ops.iter();
    ops.filter_map(|op| match &op.kind {
        OpKind::Rule {
            from,
            to,
            group,
            dash: Some(_),
            ..
        } => Some((*group, from.x, from.y, to.y)),
        _ => None,
    })
    .collect()
}

const ONE: &str = "spans = [{ id = \"one\", lane = \"a\", label = \"one\", from = \"2027-03-02\", to = \"2027-03-04\" }]\n";

#[test]
fn a_line_stands_at_the_beginning_of_its_day_and_a_band_runs_to_the_end_of_its_last() {
    let body = format!(
        "{DAYS}spans = [\n  {{ lane = \"a\", label = \"one\", from = \"2027-03-02\", to = \
         \"2027-03-04\" }},\n  {{ lane = \"a\", label = \"two\", from = \"2027-03-07\", to = \
         \"2027-03-08\" }},\n]\nlines = [{{ x = \"2027-03-05\", label = \"here\" }}]\nbands = [{{ x = \
         [\"2027-03-07\", \"2027-03-08\"], label = \"there\" }}]\n"
    );
    let outcome = checked(&body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    assert!(said(&outcome).is_empty(), "{:?}", said(&outcome));
    let placed = placed(&body);
    let line = dashed(&placed);
    // The bar of the days before it ends half the gap short of the line.
    let [bar, _] = parts(&placed, 0);
    assert!(
        line.iter().all(|l| l.1 - bar[2] == 3 * U),
        "{line:?} {bar:?}"
    );
    // The band is the first thing painted: from the seventh to the end of the eighth.
    let OpKind::Polygon { points, .. } = &placed.drawing().ops[0].kind else {
        panic!("a band first: {:?}", placed.drawing().ops[0]);
    };
    let [held, _] = parts(&placed, 1);
    assert_eq!(
        (held[0] - points[0].x, points[1].x - held[2]),
        (3 * U, 3 * U)
    );
    // Both names are level, centred and over the lanes.
    let (here, there) = (
        name_of(&placed, ChartPart::Line(0)),
        name_of(&placed, ChartPart::Band(0)),
    );
    assert!((here[1] - there[1]).abs() <= U, "{here:?} {there:?}");
    assert!((here[0].midpoint(here[2]) - line[0].1).abs() <= U);
    assert!(here[3] < points[0].y && line[0].2 > here[3]);
    // No gridline fills the gaps of the dashes.
    let solid = placed.drawing().ops.iter().any(|op| {
        matches!(&op.kind, OpKind::Rule { from, to, dash: None, .. }
            if from.x == to.x && to.y - from.y > 6 * U && (from.x - line[0].1).abs() < 2 * U)
    });
    assert!(!solid);
}

#[test]
fn paint_goes_bands_gridlines_lines_bars_arrows_words() {
    let body = format!(
        "{DAYS}spans = [\n  {{ id = \"one\", lane = \"a\", label = \"one\", from = \
         \"2027-03-01\", to = \"2027-03-03\" }},\n  {{ lane = \"a\", label = \"two\", from = \
         \"2027-03-06\", to = \"2027-03-09\", after = \"one\" }},\n]\nlines = [{{ x = \
         \"2027-03-05\", label = \"here\" }}]\nbands = [{{ x = [\"2027-03-05\", \
         \"2027-03-08\"] }}]\n"
    );
    let outcome = checked(&body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    let placed = placed(&body);
    let ops = &placed.drawing().ops;
    let first = |want: fn(&OpKind) -> bool| ops.iter().position(|op| want(&op.kind)).expect("one");
    let order = [
        first(|k| matches!(k, OpKind::Polygon { .. })),
        first(
            |k| matches!(k, OpKind::Rule { dash: None, from, to, .. } if from.x == to.x && to.y - from.y > 6 * U),
        ),
        first(|k| matches!(k, OpKind::Rule { dash: Some(_), .. })),
        first(|k| matches!(k, OpKind::Rect { .. })),
        first(|k| matches!(k, OpKind::Route { .. })),
    ];
    // The ticks' stubs and the title are nobody's to be over.
    assert!(order.is_sorted(), "{order:?}");
}

#[test]
fn names_that_would_meet_turn_away_from_each_other_or_take_a_second_row() {
    let lines = |days: &[&str]| {
        let all: Vec<String> = days
            .iter()
            .map(|d| format!("{{ x = \"2027-03-{d}\", label = \"a day that matters\" }}"))
            .collect();
        let body = format!("{DAYS}{ONE}lines = [{}]\n", all.join(", "));
        let outcome = checked(&body);
        assert!(outcome.report.ok(), "{:?}", said(&outcome));
        placed(&body)
    };
    // Two: back to back, in one row, each beside its line.
    let two = lines(&["05", "06"]);
    let names = [0, 1].map(|n| name_of(&two, ChartPart::Line(n)));
    let at = |placed: &Placed, n: usize| {
        let all = dashed(placed);
        all.iter().find(|l| l.0 == n + 1).expect("a line").1
    };
    assert!((names[0][1] - names[1][1]).abs() <= U, "{names:?}");
    assert!(names[0][2] + 12 * U <= names[1][0], "{names:?}");
    assert!(names[0][2] + 4 * U <= at(&two, 1) && at(&two, 0) + 4 * U <= names[1][0]);
    // Four in a row need more rows, and no line runs through a name.
    let four = lines(&["04", "05", "06", "07"]);
    let names: Vec<_> = (0..4).map(|n| name_of(&four, ChartPart::Line(n))).collect();
    let heights: std::collections::BTreeSet<i32> = names.iter().map(|r| r[1] / (4 * U)).collect();
    assert!(heights.len() > 1, "{names:?}");
    for (_, x, from, to) in dashed(&four) {
        let through = names
            .iter()
            .any(|r| r[0] - 2 * U < x && x < r[2] + 2 * U && from < r[1] && r[3] < to);
        assert!(!through, "{x} {names:?}");
    }
    // Each line is whole from its name down: only bars and words break it.
    for (n, name) in names.iter().enumerate() {
        let top = dashed(&four)
            .iter()
            .filter(|l| l.0 == n + 1)
            .map(|l| l.2)
            .min();
        assert!(top.expect("a line") <= name[3] + 6 * U, "{n}");
    }
}

#[test]
fn a_line_on_the_first_or_the_last_day_of_the_axis_keeps_its_name_in_the_chart() {
    let body = format!(
        "lanes = [\"a\"]\nx = {{ from = 1, to = 10 }}\nspans = [{{ lane = \"a\", label = \"one\", \
         from = 1, to = 10 }}]\nlines = [{}, {}]\n",
        "{ x = 1, label = \"a rather long name of the first\" }",
        "{ x = 10, label = \"a rather long name of the last\" }"
    );
    let outcome = checked(&body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    let placed = placed(&body);
    let chart = placed.scene().items[0].rect;
    let names = [0, 1].map(|n| name_of(&placed, ChartPart::Line(n)));
    for r in names {
        assert!(chart.x0 <= r[0] && r[2] <= chart.x1, "{r:?} {chart:?}");
    }
    assert!((names[0][1] - names[1][1]).abs() <= U);
}

#[test]
fn an_axis_that_is_not_stated_holds_the_lines_and_bands_as_well() {
    let body = "lanes = [\"a\"]\nspans = [{ lane = \"a\", label = \"one\", from = \"2027-03-02\", to = \
                \"2027-03-20\" }]\nlines = [{ x = \"2027-01-05\", label = \"before\" }]\nbands = [{ x = \
                [\"2027-06-01\", \"2027-06-20\"], label = \"after\" }]\n";
    let outcome = checked(body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    let placed = placed(body);
    let ticks = ticks(&placed);
    let line = dashed(&placed)[0].1;
    let OpKind::Polygon { points, .. } = &placed.drawing().ops[0].kind else {
        panic!("a band first");
    };
    assert!(
        ticks[0] < line && points[1].x < ticks[ticks.len() - 1],
        "{ticks:?}"
    );
}

#[test]
fn label_offset_moves_the_name_of_a_line_and_is_judged_where_it_lands() {
    let line =
        |by: &str| format!("{DAYS}{ONE}lines = [{{ x = \"2027-03-06\", label = \"here\"{by} }}]\n");
    let was = name_of(&placed(&line("")), ChartPart::Line(0));
    let now = name_of(
        &placed(&line(", label_offset = [30, -4]")),
        ChartPart::Line(0),
    );
    assert_eq!((now[0] - was[0], now[1] - was[1]), (30 * U, -4 * U));
    // Down on the axis, and out of the figure.
    let on_axis = checked(&line(", label_offset = [40, 58]"));
    let out = checked(&line(", label_offset = [900, 0]"));
    assert!(
        said(&on_axis)
            .iter()
            .any(|d| d.starts_with("G013 The name \"here\" stands on the axis")),
        "{:?}",
        said(&on_axis)
    );
    assert!(!out.report.ok() && !said(&out).iter().any(|d| d.starts_with("I001")));
    assert!(
        said(&out)
            .iter()
            .any(|d| d.contains("The name of a line, \"here\"")),
        "{:?}",
        said(&out)
    );
}

#[test]
fn a_name_wider_than_the_chart_is_refused_with_a_break_that_was_tried() {
    let long = "the day on which the last of the old kilns goes cold for good, after forty years \
                of work and one more winter than anybody had planned";
    let body = format!(
        "{DAYS}{ONE}bands = [{{ x = [\"2027-03-05\", \"2027-03-06\"], label = \"{long}\" }}]\n"
    );
    let outcome = checked(&body);
    let said = said(&outcome);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("G004 The name \"the day on"),
        "{said:?}"
    );
    let found = outcome.report.findings().diagnostics.as_slice();
    let fix = found[0].fixes.first().expect("a fix");
    assert!(
        fix.title().starts_with("Set chart.c.bands[0].label"),
        "{fix:?}"
    );
}

#[test]
fn names_that_stand_in_each_others_way_are_all_named_and_a_tried_fix_breaks_them() {
    // Each is too wide to stand outside the two lines.
    let long = "a name of some length for one of two days that lie close to each other here";
    let body = format!(
        "{DAYS}size = [600, 300]\n{ONE}lines = [{{ x = \"2027-03-05\", label = \"{long}\" }}, {{ x = \
         \"2027-03-06\", label = \"{long}\" }}]\n"
    );
    let outcome = checked(&body);
    let said = said(&outcome);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said.iter().all(|d| d.starts_with("G004 The name")),
        "{said:?}"
    );
    let found = outcome.report.findings().diagnostics.as_slice();
    assert!(found.iter().any(|d| !d.fixes.is_empty()), "{found:?}");
}

#[test]
fn lines_too_close_to_tell_apart_are_warned_of_and_a_line_on_the_edge_of_a_band_is_not() {
    let wide = "lanes = [\"a\"]\nx = { from = \"2027\", to = \"2029\" }\n";
    let warned = |rest: &str| -> Vec<String> {
        let outcome = checked(&format!("{wide}{ONE}{rest}\n"));
        assert!(outcome.report.ok(), "{:?}", said(&outcome));
        said(&outcome)
    };
    let two = warned("lines = [{ x = \"2027-06-01\" }, { x = \"2027-06-02\" }]");
    assert_eq!(two.len(), 1, "{two:?}");
    assert!(
        two[0].starts_with("W007 chart.c.lines[0].x (2027-06-01) and"),
        "{two:?}"
    );
    let near = warned(
        "lines = [{ x = \"2027-06-02\" }]\nbands = [{ x = [\"2027-06-01\", \"2027-08-01\"] }]",
    );
    assert!(
        near.len() == 1 && near[0].contains("an edge of the band"),
        "{near:?}"
    );
    let on = warned(
        "lines = [{ x = \"2027-06-01\" }]\nbands = [{ x = [\"2027-06-01\", \"2027-08-01\"] }]",
    );
    assert!(on.is_empty(), "{on:?}");
}

/// Any lines and bands are drawn, whatever their number and their words, or a name is said to
/// have no place.
#[test]
fn any_lines_and_bands_are_drawn_or_say_which_name_has_no_place() {
    const NAMES: [&str; 5] = [
        "go",
        "a day",
        "the old lease ends",
        "two\\nlines",
        "a name of some length, by the river",
    ];
    let mut seed = 0x51ed_270b_a1c3_9f17_u64;
    let mut next = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % below as u64).unwrap_or(0)
    };
    let mut drawn = 0;
    for _ in 0..200 {
        let day = |n: usize| format!("2027-{:02}-{:02}", 1 + n / 28, 1 + n % 28);
        let reach = [20, 90, 200][next(3)];
        let most = [2, 5, 17][next(3)];
        let (mut lines, mut bands) = (Vec::new(), Vec::new());
        for _ in 0..next(most) {
            let name = NAMES[next(NAMES.len())];
            lines.push(format!(
                "{{ x = \"{}\", label = \"{name}\" }}",
                day(next(reach))
            ));
        }
        for _ in 0..next(most) {
            let name = NAMES[next(NAMES.len())];
            let from = next(reach);
            let (from, to) = (day(from), day(from + next(reach / 3)));
            bands.push(format!(
                "{{ x = [\"{from}\", \"{to}\"], label = \"{name}\" }}"
            ));
        }
        let body = format!(
            "lanes = [\"a\", \"b\"]\nspans = [{{ lane = \"a\", label = \"go\", from = \"{}\", to = \
             \"{}\" }}]\nlines = [{}]\nbands = [{}]\n",
            day(0),
            day(reach),
            lines.join(", "),
            bands.join(", ")
        );
        let outcome = checked(&body);
        let said = said(&outcome);
        drawn += usize::from(outcome.report.ok());
        assert!(
            said.iter()
                .all(|d| d.starts_with("G004") || d.starts_with("W0")),
            "{body}: {said:?}"
        );
    }
    println!("{drawn} drawn");
    assert!(drawn > 190, "{drawn}");
}

#[test]
fn the_words_of_the_first_tick_stay_in_the_chart_under_a_short_lane_name() {
    let body = "lanes = [\"a\"]\npoints = [{ lane = \"a\", label = \"go\", at = 1000000 }]\n";
    let outcome = checked(body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
}

#[test]
fn a_row_holds_the_words_beside_a_bar_as_well_as_the_bar() {
    // The words of the first stand right of its bar, over the dates of the second.
    let body = format!(
        "{DAYS}spans = [\n  {{ lane = \"a\", label = \"a longer name for a single day\", from = \
         \"2027-03-02\", to = \"2027-03-02\" }},\n  {{ lane = \"a\", label = \"next\", from = \
         \"2027-03-04\", to = \"2027-03-06\" }},\n]\n"
    );
    let source = format!(
        "[figure]\ntitle = \"Plan\"\nalt = \"A plan.\"\nwrap = false\n[chart.c]\nkind = \"timeline\"\n{body}"
    );
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let outcome = run("plan.toml", source.as_bytes(), None, &options);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    let figure = tympan_source::parse("plan.toml", source.as_bytes()).expect("parses");
    let chart = figure.timeline().expect("a timeline");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let placed = tympan_chart::place_timeline(
        &figure,
        chart,
        &kit,
        &tympan_text::Fonts::new(&kit.typography.fonts),
    )
    .expect("placed");
    let [one, words] = parts(&placed, 0);
    let [two, _] = parts(&placed, 1);
    assert!(words[0] >= one[2], "outside its bar");
    assert!(two[1] > one[3], "so the next takes a second row");
}

#[test]
fn what_cannot_be_drawn_is_refused_by_name() {
    let long = "words so long that no side of the bar can hold them, ".repeat(5);
    for (body, code) in [
        (
            format!(
                "{DAYS}spans = [{{ lane = \"a\", label = \"{long}\", from = \"2027-03-02\", to = \
                 \"2027-03-03\" }}]\n"
            ),
            "G004",
        ),
        (
            format!(
                "{DAYS}spans = [{{ lane = \"a\", label = \"x\", from = \"2027-03-02\", to = \
                 \"2027-03-11\" }}]\n"
            ),
            "S013",
        ),
        (
            "lanes = [\"a\"]\nsize = [600, 10]\nspans = [{ lane = \"a\", label = \"x\", from = 1, \
             to = 2 }]\n"
                .to_owned(),
            "S013",
        ),
    ] {
        let outcome = checked(&body);
        assert!(!outcome.report.ok() && outcome.artifact.is_none(), "{body}");
        let said = said(&outcome);
        assert!(said.iter().any(|d| d.starts_with(code)), "{body}: {said:?}");
        assert!(!said.iter().any(|d| d.starts_with("I001")), "{said:?}");
    }
}

/// Plans of any shape are drawn: rows, sides and gridlines follow from the words, so the only
/// thing left to refuse is words with no place.
#[test]
fn any_plan_is_drawn_or_says_which_words_have_no_place() {
    const WORDS: [&str; 6] = [
        "x",
        "go",
        "a few words",
        "gypsy jog, quietly",
        "two\\nlines of it",
        "a sentence long enough to need the room beside a bar",
    ];
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % below as u64).unwrap_or(0)
    };
    let mut drawn = 0;
    for _ in 0..200 {
        let lanes = 1 + next(4);
        let names: Vec<String> = (0..lanes).map(|n| format!("\"lane {n}\"")).collect();
        let day = |n: usize| format!("2027-{:02}-{:02}", 1 + n / 28, 1 + n % 28);
        let reach = [20, 90, 200][next(3)];
        let (mut spans, mut points) = (Vec::new(), Vec::new());
        for n in 0..1 + next(14) {
            let lane = next(lanes);
            let word = WORDS[next(WORDS.len())];
            let from = next(reach);
            let at = format!("lane = \"lane {lane}\", label = \"{word}\", id = \"i{n}\"");
            if next(4) == 0 {
                points.push(format!("{{ {at}, at = \"{}\" }}", day(from)));
            } else {
                let to = from + next(reach / 2);
                let dates = format!("from = \"{}\", to = \"{}\"", day(from), day(to));
                spans.push(format!("{{ {at}, {dates} }}"));
            }
        }
        let body = format!(
            "lanes = [{}]\nspans = [{}]\npoints = [{}]\n",
            names.join(", "),
            spans.join(", "),
            points.join(", ")
        );
        let outcome = checked(&body);
        let said = said(&outcome);
        if outcome.report.ok() {
            drawn += 1;
            let placed = placed(&body);
            let held = placed
                .scene()
                .items
                .iter()
                .filter(|i| i.role == Role::Label);
            assert!(held.count() > lanes);
        } else {
            assert!(
                said.iter().all(|d| d.starts_with("G004")),
                "{body}: {said:?}"
            );
        }
    }
    assert!(drawn > 120, "{drawn}");
}

/// The arrows' corners, each arrow from its start.
fn routes(placed: &Placed) -> Vec<Vec<(i32, i32)>> {
    let ops = placed.drawing().ops.iter();
    ops.filter_map(|op| match &op.kind {
        OpKind::Route { points, .. } => Some(points.iter().map(|p| (p.x, p.y)).collect()),
        _ => None,
    })
    .collect()
}

const WEEKS: &str = "lanes = [\"a\", \"b\"]\nx = { from = \"2027-03-01\", to = \"2027-03-28\" }\n";

#[test]
fn after_draws_an_arrow_straight_along_a_row_and_with_one_bend_across_lanes() {
    let body = format!(
        "{WEEKS}spans = [\n  {{ id = \"one\", lane = \"a\", label = \"one\", from = \"2027-03-01\", \
         to = \"2027-03-07\" }},\n  {{ id = \"two\", lane = \"a\", label = \"two\", from = \
         \"2027-03-10\", to = \"2027-03-14\", after = \"one\" }},\n  {{ lane = \"b\", label = \
         \"three\", from = \"2027-03-18\", to = \"2027-03-26\", after = \"two\" }},\n]\n"
    );
    let outcome = checked(&body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    let placed = placed(&body);
    let [one, _] = parts(&placed, 0);
    let [two, _] = parts(&placed, 1);
    let [three, _] = parts(&placed, 2);
    let routes = routes(&placed);
    assert_eq!(routes.len(), 2);
    let middle = |r: [i32; 4]| (r[1] + r[3]) / 2;
    // Along the row: from the end of one to the head at the start of the next.
    assert_eq!(routes[0].len(), 2, "{routes:?}");
    assert_eq!(routes[0][0], (one[2], middle(one)));
    assert_eq!(routes[0][1].1, middle(two));
    // Across: down out of the earlier bar and level into the later one.
    assert_eq!(routes[1].len(), 3, "{routes:?}");
    assert_eq!(routes[1][0], (two[2] - 8 * U, two[3]));
    assert_eq!(routes[1][2].1, middle(three));
}

/// Plans with arrows are drawn, or refused for words or an arrow with no place: never for
/// anything the checker finds that the stage did not foresee.
#[test]
fn any_arrows_are_drawn_or_refused_by_name() {
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % below as u64).unwrap_or(0)
    };
    let (mut drawn, mut crossed) = (0, 0);
    for _ in 0..300 {
        let lanes = 1 + next(4);
        let names: Vec<String> = (0..lanes).map(|n| format!("\"lane {n}\"")).collect();
        let day = |n: usize| format!("2027-{:02}-{:02}", 1 + n / 28, 1 + n % 28);
        let reach = [30, 90, 200][next(3)];
        // The last day of each item so far, for an `after` that the dates agree with.
        let mut ends: Vec<usize> = Vec::new();
        let (mut spans, mut points) = (Vec::new(), Vec::new());
        for n in 0..2 + next(9) {
            let lane = next(lanes);
            let from = next(reach);
            let before: Vec<String> = (0..ends.len())
                .filter(|&e| ends[e] <= from && next(3) == 0)
                .take(3)
                .map(|e| format!("\"i{e}\""))
                .collect();
            let at = format!(
                "lane = \"lane {lane}\", label = \"go\", id = \"i{n}\", after = [{}]",
                before.join(", ")
            );
            if next(4) == 0 {
                points.push(format!("{{ {at}, at = \"{}\" }}", day(from)));
                ends.push(from);
            } else {
                let to = from + next(reach / 3);
                let dates = format!("from = \"{}\", to = \"{}\"", day(from), day(to));
                spans.push(format!("{{ {at}, {dates} }}"));
                ends.push(to);
            }
        }
        let body = format!(
            "lanes = [{}]\nspans = [{}]\npoints = [{}]\n",
            names.join(", "),
            spans.join(", "),
            points.join(", ")
        );
        let outcome = checked(&body);
        let said = said(&outcome);
        if outcome.report.ok() {
            drawn += 1;
        }
        crossed += usize::from(said.iter().any(|d| d.starts_with("W001")));
        assert!(
            said.iter().all(|d| ["G004", "G018", "W001", "W014", "W021"]
                .iter()
                .any(|c| d.starts_with(c))),
            "{body}: {said:?}"
        );
    }
    assert!(
        drawn > 150 && crossed > 0,
        "{drawn} drawn, {crossed} with a crossing"
    );
}

#[test]
fn the_fixture_of_an_arrow_with_no_way_is_refused_once() {
    let fixture = include_str!("fixtures/g018-arrow-has-no-way.toml");
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let outcome = run("g018.toml", fixture.as_bytes(), None, &options);
    let said = said(&outcome);
    assert!(outcome.artifact.is_none());
    let said: Vec<String> = said
        .into_iter()
        .filter(|d| !d.starts_with("W001"))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    let start = "G018 No way is found for the arrow from 'i1' to 'i2': the most direct one runs \
                 into 'i12'";
    assert!(said[0].starts_with(start), "{said:?}");
}

#[test]
fn plans_that_once_ran_an_arrow_through_a_bar_are_drawn() {
    let fixtures = [
        include_str!("fixtures/timeline-arrow-by-a-bar.toml"),
        include_str!("fixtures/timeline-arrow-by-another.toml"),
    ];
    for fixture in fixtures {
        let options = Options {
            theme: "",
            want: Want::Svg,
            geometry: false,
        };
        let outcome = run("plan.toml", fixture.as_bytes(), None, &options);
        assert!(outcome.artifact.is_some(), "{:?}", said(&outcome));
    }
}

/// A kit whose neutral line is too pale to be seen, in both themes.
struct Pale;

impl tympan_engine::KitFiles for Pale {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let kit = "kit = 1\nname = \"pale\"\nextends = \"tympan\"\n\
                   [theme.light.color.slate]\nline = \"#eceef2\"\n\
                   [theme.dark.color.slate]\nline = \"#22252c\"\n";
        (path == "kit.toml").then(|| kit.as_bytes().to_vec())
    }
}

#[test]
fn an_arrow_stands_against_the_paper_as_a_line_must() {
    let body = format!(
        "{WEEKS}spans = [\n  {{ id = \"one\", lane = \"a\", label = \"one\", from = \"2027-03-01\", \
         to = \"2027-03-07\" }},\n  {{ lane = \"a\", label = \"two\", from = \"2027-03-10\", to = \
         \"2027-03-14\", after = \"one\" }},\n]\n"
    );
    let figure = tympan_source::parse("f.toml", source(&body).as_bytes()).expect("parses");
    let timeline = figure.timeline().expect("a timeline");
    for theme in ["light", "dark"] {
        let built_in = tympan_kit::builtin(theme).expect("a kit");
        let pale = tympan_kit::resolve(&Pale, theme).expect("a kit");
        let drawn = |kit: &tympan_model::kit::Kit| {
            let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
            let placed =
                tympan_chart::place_timeline(&figure, timeline, kit, &fonts).expect("placed");
            let mut colors = placed.drawing().ops.iter().filter_map(|op| match &op.kind {
                OpKind::Route { color, .. } => Some(*color),
                _ => None,
            });
            colors.next().expect("an arrow")
        };
        let stands = tympan_model::contrast::apca_lc(drawn(&built_in), built_in.palette.paper)
            .unsigned_abs();
        assert!(
            stands >= tympan_model::contrast::APCA_NON_TEXT,
            "{theme}: {stands}"
        );
        // Where no mix of a line with the paper stands, the line is drawn as the kit gives it.
        assert_eq!(drawn(&pale), pale.palette.neutral.line, "{theme}");
    }
}

#[test]
fn the_fixture_of_an_arrow_of_many_corners_is_drawn_and_warned_of() {
    let fixture = include_str!("fixtures/w021-arrow-turns-too-often.toml");
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let outcome = run("w021.toml", fixture.as_bytes(), None, &options);
    let said = said(&outcome);
    assert!(outcome.artifact.is_some(), "{said:?}");
    assert_eq!(said.len(), 1, "{said:?}");
    let start = "W021 The arrow from 'i0' to 'i3' turns 5 corners";
    assert!(said[0].starts_with(start), "{said:?}");
}

/// A plan `check` passes draws as a picture of pixels at its own size and larger. This one did
/// not: the head of an arrow stood a quarter of a unit from a leg of its own line, which
/// snapping put under it (X002).
#[test]
fn an_arrows_head_keeps_off_its_own_line_when_snapped() {
    let fixture = include_str!("fixtures/timeline-head-by-its-line.toml");
    let drawn = |want| {
        let options = Options {
            theme: "",
            want,
            geometry: false,
        };
        run("plan.toml", fixture.as_bytes(), None, &options)
    };
    let own = drawn(Want::ReportOnly);
    assert!(own.report.ok(), "{:?}", said(&own));
    // Its own width is 830.
    for width in [830, 900, 1000, 1660] {
        let outcome = drawn(Want::SnappedSvg {
            width,
            upscale: true,
        });
        assert!(outcome.artifact.is_some(), "{width}: {:?}", said(&outcome));
    }
}

#[test]
fn a_short_bar_breaks_its_label_into_two_balanced_lines_before_going_outside() {
    // One day of ten is ~68 units wide: too narrow for "Sound check" on one line (~86), wide
    // enough for "Sound\ncheck" (~41 plus padding).
    let body = format!(
        "{DAYS}spans = [\n  {{ lane = \"a\", label = \"Sound check\", from = \"2027-03-02\", to = \
         \"2027-03-02\" }},\n  {{ lane = \"a\", label = \"Next\", from = \"2027-03-03\", to = \
         \"2027-03-05\" }},\n]\n"
    );
    let outcome = checked(&body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    let placed = placed(&body);
    let kit = tympan_kit::builtin("light").expect("a kit");
    let [bar, words] = parts(&placed, 0);
    let [next, _] = parts(&placed, 1);
    assert!(
        words[0] >= bar[0] && words[2] <= bar[2] && words[1] >= bar[1] && words[3] <= bar[3],
        "label should stay inside its bar on two lines: bar={bar:?} words={words:?}"
    );
    assert!(
        bar[3] - bar[1] > kit.timeline.bar_height,
        "bar should grow to hold two lines: {bar:?}"
    );
    let label_item = placed
        .scene()
        .items
        .iter()
        .enumerate()
        .find(|(at, _)| {
            matches!(
                placed.items().get(*at),
                Some(ItemRef::Chart(_, ChartPart::ItemLabel(0)))
            )
        })
        .expect("label item")
        .0;
    let lines = placed
        .drawing()
        .ops
        .iter()
        .filter(|op| op.item == label_item && matches!(op.kind, OpKind::Glyphs { .. }))
        .count();
    assert_eq!(lines, 2, "broken into two lines");
    // The next span shares the same row rather than being pushed down by outside words.
    assert!(
        next[1] < bar[3] && bar[1] < next[3],
        "next bar should share the row: bar={bar:?} next={next:?}"
    );
}

#[test]
fn the_town_clock_short_bar_ties_its_outside_label_to_its_bar() {
    let fixture = include_str!("fixtures/timeline-short-bar.toml");
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let outcome = run("clock.toml", fixture.as_bytes(), None, &options);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    assert!(said(&outcome).is_empty(), "{:?}", said(&outcome));
    let figure = tympan_source::parse("clock.toml", fixture.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let timeline = figure.timeline().expect("a timeline");
    let placed = tympan_chart::place_timeline(&figure, timeline, &kit, &fonts).expect("placed");
    let [cast, words] = parts(&placed, 0);
    let [hang, _] = parts(&placed, 1);
    let label_gap = kit.edges.default.label_gap;
    assert!(words[0] > cast[2], "still outside the 50-unit bar");
    assert!(
        words[0] - cast[2] <= label_gap,
        "tied within label_gap ({label_gap}): cast={cast:?} words={words:?}"
    );
    assert!(
        hang[0] - words[2] >= 2 * label_gap,
        "next bar at least twice label_gap from words: words={words:?} hang={hang:?}"
    );
}

#[test]
fn a_next_item_closer_than_twice_the_label_gap_to_outside_words_takes_another_row() {
    let kit = tympan_kit::builtin("light").expect("a kit");
    let label_gap = kit.edges.default.label_gap;
    // On a 1..1000 numeric axis (~744 units), 1 unit is ~0.74 scene units, so we can place the
    // second bar ~7 units after the first bar's outside label: past timeline.gap (6) yet under
    // 2 * label_gap (8).
    let body = "lanes = [\"a\"]\nx = { from = 1, to = 1000 }\nspans = [\n  \
                { lane = \"a\", label = \"Cast the new bell\", from = 1, to = 60 },\n  \
                { lane = \"a\", label = \"Hang it\", from = 204, to = 900 },\n]\n";
    let outcome = checked(body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    let right_placed = placed(body);
    let [cast, words] = parts(&right_placed, 0);
    let [hang, _] = parts(&right_placed, 1);
    assert!(words[0] > cast[2] && words[0] - cast[2] <= label_gap);
    // Confirm the horizontal gap really lies in (timeline.gap, 2 * label_gap) before row split.
    let gap_x = hang[0] - words[2];
    assert!(
        gap_x > kit.timeline.gap && gap_x < 2 * label_gap,
        "expected gap between timeline.gap and 2*label_gap, got {gap_x} (words={words:?} hang={hang:?})"
    );
    assert!(
        hang[1] >= cast[3],
        "second bar must move to another row when closer than 2*label_gap: cast={cast:?} hang={hang:?}"
    );

    // Symmetrically, an outside label on the left end of a bar near the right edge of the axis
    // sits within label_gap of its bar and pushes a close bar before it onto another row.
    let left_body = "lanes = [\"a\"]\nx = { from = 1, to = 1000 }\nspans = [\n  \
                     { lane = \"a\", label = \"Cast the new bell\", from = 940, to = 1000 },\n  \
                     { lane = \"a\", label = \"Early\", from = 100, to = 796 },\n]\n";
    let left_outcome = checked(left_body);
    assert!(left_outcome.report.ok(), "{:?}", said(&left_outcome));
    let left_placed = placed(left_body);
    let [late, late_words] = parts(&left_placed, 0);
    let [early, _] = parts(&left_placed, 1);
    assert!(late_words[2] < late[0], "label goes left near right edge");
    assert!(
        late[0] - late_words[2] <= label_gap,
        "left label tied within label_gap ({label_gap}): words={late_words:?} bar={late:?}"
    );
    let left_gap = late_words[0] - early[2];
    assert!(
        left_gap > kit.timeline.gap && left_gap < 2 * label_gap,
        "expected left gap between timeline.gap and 2*label_gap, got {left_gap} (early={early:?} words={late_words:?})"
    );
    assert!(
        early[1] >= late[3],
        "preceding bar must move to another row when closer than 2*label_gap: late={late:?} early={early:?}"
    );
}

#[test]
fn rows_inside_a_lane_are_chosen_for_short_same_lane_and_cross_lane_arrows() {
    // An unrelated middle item written before a same-lane successor no longer steals the row
    // right after its predecessor; and items linked to lanes above/below sit at the top/bottom of
    // their lane so cross-lane arrows stay short.
    let body = "lanes = [\"top\", \"mid\", \"bot\"]\n\
                x = { from = \"2027-03-01\", to = \"2027-03-28\" }\n\
                spans = [\n\
                  { id = \"t1\", lane = \"top\", label = \"Top\", from = \"2027-03-02\", to = \"2027-03-06\" },\n\
                  { id = \"m_fill\", lane = \"mid\", label = \"Filler\", from = \"2027-03-10\", to = \"2027-03-15\" },\n\
                  { id = \"m_down\", lane = \"mid\", label = \"To bot\", from = \"2027-03-08\", to = \"2027-03-16\" },\n\
                  { id = \"m_up\", lane = \"mid\", label = \"From top\", from = \"2027-03-08\", to = \"2027-03-14\", after = \"t1\" },\n\
                  { id = \"m_next\", lane = \"mid\", label = \"After up\", from = \"2027-03-17\", to = \"2027-03-24\", after = \"m_up\" },\n\
                  { id = \"b1\", lane = \"bot\", label = \"Bot\", from = \"2027-03-18\", to = \"2027-03-26\", after = \"m_down\" },\n\
                ]\n";
    let outcome = checked(body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    assert!(said(&outcome).is_empty(), "{:?}", said(&outcome));
    let placed = placed(body);
    let [m_down, _] = parts(&placed, 2);
    let [m_up, _] = parts(&placed, 3);
    let [m_next, _] = parts(&placed, 4);
    // `m_up` (coming from the top lane) stands above `m_down` (going to the bottom lane), and
    // `m_next` (after `m_up`) shares `m_up`'s row for a straight 0-corner arrow.
    assert!(m_up[1] < m_down[1], "m_up={m_up:?} m_down={m_down:?}");
    assert_eq!(m_up[1], m_next[1], "m_up={m_up:?} m_next={m_next:?}");
    let routes = routes(&placed);
    assert_eq!(routes.len(), 3);
    // Every arrow is straight (0 corners) or a single L (1 corner).
    for r in &routes {
        assert!(r.len() <= 3, "expected <= 1 corner, got {r:?}");
    }
}

#[test]
fn editing_one_lane_leaves_the_rows_of_other_lanes_alone() {
    let make = |extra_in_a: &str, a_label: &str| {
        format!(
            "lanes = [\"a\", \"b\"]\n\
             x = {{ from = \"2027-03-01\", to = \"2027-03-31\" }}\n\
             spans = [\n\
               {{ id = \"a1\", lane = \"a\", label = \"{a_label}\", from = \"2027-03-02\", to = \"2027-03-08\" }},\n\
               {{ id = \"a2\", lane = \"a\", label = \"A2\", from = \"2027-03-12\", to = \"2027-03-18\", after = \"a1\" }},\n\
               {extra_in_a}\
               {{ id = \"b1\", lane = \"b\", label = \"B1\", from = \"2027-03-04\", to = \"2027-03-14\" }},\n\
               {{ id = \"b2\", lane = \"b\", label = \"B2\", from = \"2027-03-09\", to = \"2027-03-14\", after = \"a1\" }},\n\
               {{ id = \"b3\", lane = \"b\", label = \"B3\", from = \"2027-03-16\", to = \"2027-03-26\", after = \"b2\" }},\n\
             ]\n"
        )
    };
    let base = make("", "A1");
    let edited = make(
        "{ id = \"a3\", lane = \"a\", label = \"Extra work\", from = \"2027-03-04\", to = \"2027-03-16\" },\n",
        "Renamed A1",
    );
    let p_base = placed(&base);
    let p_edit = placed(&edited);
    // Relative vertical order and row offsets of b1, b2, b3 inside lane b stay identical even
    // though lane a gained an extra row and renamed an item.
    let rel_rows = |p: &Placed, ids: [usize; 3]| {
        let ys: Vec<i32> = ids.iter().map(|&n| parts(p, n)[0][1]).collect();
        let top = *ys.iter().min().expect("min");
        ys.into_iter().map(|y| y - top).collect::<Vec<_>>()
    };
    assert_eq!(rel_rows(&p_base, [2, 3, 4]), rel_rows(&p_edit, [3, 4, 5]));
    // Determinism: identical source gives byte-for-byte identical SVG.
    let svg1 = checked(&base).artifact.expect("svg1");
    let svg2 = checked(&base).artifact.expect("svg2");
    assert_eq!(svg1, svg2);
}

#[test]
fn a_long_arrow_with_one_short_leg_keeps_round_corners_on_its_long_legs() {
    // `permit -> roof` in boathouse is a Z-arrow with a shorter first vertical drop and a long
    // second drop; per-corner radius clamping keeps each corner bounded only by its own two
    // adjoining legs, and both SVG and snapped PNGs pass cleanly.
    let fixture = include_str!("../../../gallery/showcase/boathouse.toml");
    let figure = tympan_source::parse("boathouse.toml", fixture.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let tl = figure.timeline().expect("timeline");
    let placed = tympan_chart::place_timeline(&figure, tl, &kit, &fonts).expect("placed");
    let mut saw_multi_corner = false;
    for op in &placed.drawing().ops {
        if let OpKind::Route {
            points,
            radius,
            width,
            ..
        } = &op.kind
        {
            assert_eq!(*radius, kit.edges.default.corner);
            let turns = tympan_model::drawing::bends(points, *radius, *width);
            if turns.iter().flatten().count() >= 2 {
                saw_multi_corner = true;
            }
            for (idx, bend) in turns.iter().enumerate() {
                let Some(bend) = bend else { continue };
                let l1 = points[idx]
                    .x
                    .abs_diff(points[idx + 1].x)
                    .max(points[idx].y.abs_diff(points[idx + 1].y));
                let l2 = points[idx + 1]
                    .x
                    .abs_diff(points[idx + 2].x)
                    .max(points[idx + 1].y.abs_diff(points[idx + 2].y));
                if l1 >= (kit.edges.default.corner * 2) as u32
                    && l2 >= (kit.edges.default.corner * 2) as u32
                {
                    assert_eq!(bend.radius, kit.edges.default.corner);
                }
            }
        }
    }
    assert!(saw_multi_corner, "expected at least one multi-corner arrow");
    for width in [830, 1660] {
        let options = Options {
            theme: "",
            want: Want::SnappedSvg {
                width,
                upscale: true,
            },
            geometry: false,
        };
        let outcome = run("boathouse.toml", fixture.as_bytes(), None, &options);
        assert!(outcome.report.ok(), "{width}: {:?}", said(&outcome));
        assert!(outcome.artifact.is_some());
    }
}

#[test]
fn previously_tangled_timelines_now_draw_cleanly_without_w021_or_g018() {
    // Regression: these two plans previously triggered W021 (5 corners) and G018 (no way) before
    // dependency-aware row selection and per-corner radii.
    let former_w021 = "lanes = [\"lane 0\", \"lane 1\", \"lane 2\", \"lane 3\"]\n\
        spans = [\n\
          { id = \"i0\", lane = \"lane 3\", label = \"Foundations\", from = \"2027-03-04\", to = \"2027-03-08\" },\n\
          { id = \"i3\", lane = \"lane 2\", label = \"Move stock\", from = \"2027-03-20\", to = \"2027-03-29\" },\n\
          { id = \"i4\", lane = \"lane 1\", label = \"Dry\", from = \"2027-03-13\", to = \"2027-03-26\" },\n\
          { id = \"i11\", lane = \"lane 1\", label = \"Invite guests\", from = \"2027-03-27\", to = \"2027-04-05\", after = [\"i8\"] },\n\
        ]\n\
        points = [\n\
          { id = \"i1\", lane = \"lane 1\", label = \"Clean up\", at = \"2027-03-12\", after = [\"i0\"] },\n\
          { id = \"i2\", lane = \"lane 2\", label = \"Deliver\", at = \"2027-03-18\", after = [\"i1\"] },\n\
          { id = \"i8\", lane = \"lane 0\", label = \"Write rules\", at = \"2027-03-20\" },\n\
        ]\n";
    let out_w021 = checked(former_w021);
    assert!(out_w021.report.ok(), "{:?}", said(&out_w021));
    assert!(said(&out_w021).is_empty(), "{:?}", said(&out_w021));

    let former_g018 = "lanes = [\"lane 0\", \"lane 1\", \"lane 2\", \"lane 3\", \"lane 4\", \"lane 5\"]\n\
        spans = [\n\
          { id = \"i0\", lane = \"lane 5\", label = \"Open day\", from = \"2027-03-08\", to = \"2027-03-17\" },\n\
          { id = \"i2\", lane = \"lane 4\", label = \"Sign off\", from = \"2027-03-20\", to = \"2027-03-22\", after = [\"i0\"] },\n\
          { id = \"i6\", lane = \"lane 4\", label = \"Paint\", from = \"2027-03-26\", to = \"2027-03-28\", after = [\"i2\"] },\n\
          { id = \"i7\", lane = \"lane 3\", label = \"Survey\", from = \"2027-04-25\", to = \"2027-05-15\" },\n\
          { id = \"i9\", lane = \"lane 5\", label = \"Clean up\", from = \"2027-03-31\", to = \"2027-04-04\", after = [\"i6\", \"i0\"] },\n\
          { id = \"i10\", lane = \"lane 2\", label = \"Sign off\", from = \"2027-04-26\", to = \"2027-04-28\", after = [\"i6\"] },\n\
          { id = \"i11\", lane = \"lane 3\", label = \"Survey\", from = \"2027-05-17\", to = \"2027-05-26\", after = [\"i6\"] },\n\
          { id = \"i15\", lane = \"lane 5\", label = \"Order parts\", from = \"2027-04-18\", to = \"2027-04-24\", after = [\"i2\", \"i6\"] },\n\
          { id = \"i27\", lane = \"lane 4\", label = \"Invite guests\", from = \"2027-08-01\", to = \"2027-08-05\", after = [\"i15\"] },\n\
        ]\n";
    let out_g018 = checked(former_g018);
    assert!(out_g018.report.ok(), "{:?}", said(&out_g018));
    assert!(
        !said(&out_g018)
            .iter()
            .any(|d| d.starts_with("G018") || d.starts_with("W021")),
        "{:?}",
        said(&out_g018)
    );
}
