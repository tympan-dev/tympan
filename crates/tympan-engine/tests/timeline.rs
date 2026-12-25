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
    let found = outcome.report.diagnostics();
    found
        .iter()
        .map(|d| format!("{} {}", d.code(), d.message))
        .collect()
}

fn placed(body: &str) -> Placed {
    let figure = tympan_source::parse("f.toml", source(body).as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.fonts);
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

/// Until they are drawn, a timeline that has them is refused: a picture without them would be
/// reported `ok`.
#[test]
fn after_lines_and_bands_are_refused_until_they_are_drawn() {
    let span = "{ id = \"one\", lane = \"a\", label = \"one\", from = \"2027-03-01\", to = \"2027-03-02\" }";
    let next = "{ lane = \"a\", label = \"two\", from = \"2027-03-04\", to = \"2027-03-05\", after = \"one\" }";
    for (body, key) in [
        (format!("{DAYS}spans = [{span}, {next}]\n"), "after"),
        (
            format!("{DAYS}spans = [{span}]\nlines = [{{ x = \"2027-03-03\", label = \"l\" }}]\n"),
            "lines",
        ),
        (
            format!(
                "{DAYS}spans = [{span}]\nbands = [{{ x = [\"2027-03-03\", \"2027-03-04\"] }}]\n"
            ),
            "bands",
        ),
    ] {
        let outcome = checked(&body);
        assert!(!outcome.report.ok() && outcome.artifact.is_none(), "{body}");
        let said = said(&outcome);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with(&format!("S003 `{key}`")), "{said:?}");
    }
}

#[test]
fn a_row_holds_the_words_beside_a_bar_as_well_as_the_bar() {
    // The words of the first stand right of its bar, over the dates of the second.
    let body = format!(
        "{DAYS}spans = [\n  {{ lane = \"a\", label = \"a long name for one day\", from = \
         \"2027-03-02\", to = \"2027-03-02\" }},\n  {{ lane = \"a\", label = \"next\", from = \
         \"2027-03-04\", to = \"2027-03-06\" }},\n]\n"
    );
    let outcome = checked(&body);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    let placed = placed(&body);
    let [one, words] = parts(&placed, 0);
    let [two, _] = parts(&placed, 1);
    assert!(words[0] >= one[2], "outside its bar");
    assert!(two[1] > one[3], "so the next takes a second row");
}

#[test]
fn what_cannot_be_drawn_is_refused_by_name() {
    let long = "words so long that no side of the bar can hold them, ".repeat(3);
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
