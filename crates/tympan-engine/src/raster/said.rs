//! What the findings of a snapped drawing say, and what to do about them.

use super::*;

/// Names a width that has been snapped and checked: the next one up that passes, else the next
/// one down. Passing is not monotonic in the width, so only a width that was tried is named. With
/// a scale, only widths the author can ask for at that scale are tried.
pub(super) fn advice(figure: &Figure, placed: &Placed, asked: u64, scale: Scale) -> String {
    let canvas = placed.drawing();
    let limit = u64::from(tympan_export::SIDE_LIMIT);
    let passes = |width: u32| {
        let pixels = scale.pixels(width);
        size(canvas.width, canvas.height, pixels).is_ok()
            && i32::try_from(pixels).is_ok_and(|across| {
                attempt(figure, placed, across).is_ok_and(|tried| tried.passes())
            })
    };
    // An eighth at a time, in widths.
    let asked = scale.width_within(asked).max(1);
    let next = |width: u32| width.saturating_add((width >> 3).max(1));
    let mut up = next(asked);
    while scale.pixels(up) <= limit {
        if passes(up) {
            return names(up, scale, whole_width(canvas.width));
        }
        up = next(up);
    }
    let mut down = asked.min(scale.width_within(limit));
    while down > 1 {
        down = down.saturating_sub((down >> 3).max(1));
        if passes(down) {
            return names(down, scale, whole_width(canvas.width));
        }
    }
    "No width within the limits passes; leave more room in the figure.".to_owned()
}

/// How to ask for `width` at `scale`.
pub(super) fn names(width: u32, scale: Scale, natural: u32) -> String {
    let pixels = scale.pixels(width);
    if width > natural {
        format!("It passes {pixels} pixels wide (--width {width} --scale {scale} --upscale).")
    } else if scale > Scale::ONE {
        format!("It passes {pixels} pixels wide (--width {width} --scale {scale}).")
    } else {
        format!("It passes {pixels} pixels wide.")
    }
}

pub(super) fn findings(
    figure: &Figure,
    placed: &Placed,
    (pixels, height): (u32, u32),
    scale: Scale,
    problems: &[Problem],
) -> Vec<Diagnostic> {
    let advice = advice(figure, placed, u64::from(pixels), scale);
    let mut found: Vec<Diagnostic> = Vec::new();
    for problem in problems {
        let (a, b, what, amounts) = match *problem {
            Problem::Merged(a, b) | Problem::Corner(a, b) => (a, Some(b), None, None),
            Problem::Symbol(a) => (a, None, None, None),
            Problem::Finding(f) => (f.a, f.b, Some(f.rule), Some((f.dx, f.dy))),
        };
        let items = placed.items();
        let name = |index: usize| {
            items
                .get(index)
                .map_or_else(|| "an item".to_owned(), |item| named(figure, item))
        };
        let first = name(a);
        let second = b.map_or_else(String::new, name);
        let happens = match (problem, what) {
            (Problem::Symbol(n), _) => format!(
                "brings the symbol of {} onto its border or its text",
                name(*n)
            ),
            (Problem::Corner(..), _) => {
                format!("draws {first} across the round corner of {second}")
            }
            (_, Some(Rule::RouteBroken))
                if b.is_some() && matches!(items.get(a), Some(ItemRef::EdgeMark(_))) =>
            {
                format!("makes a G009 finding: puts {first} onto a bend of its own line")
            }
            (_, Some(Rule::RouteBroken))
                if b.is_some_and(|other| {
                    matches!(items.get(other), Some(ItemRef::EdgeMark(_)))
                }) =>
            {
                format!("makes a G009 finding: puts {second} onto a bend of its own line")
            }
            (_, Some(rule)) => format!(
                "makes a {} finding: {}",
                Code::of_rule(rule),
                happened(
                    rule,
                    &first,
                    &second,
                    if figure.sequence().is_some() {
                        "sequence"
                    } else {
                        "chart"
                    }
                )
            ),
            (Problem::Merged(..) | Problem::Finding(_), None) => {
                format!("closes the gap between {first} and {second}, so they would merge")
            }
        };
        let message =
            format!("At {pixels} x {height} pixels, snapping to whole pixels {happens}. {advice}");
        if found.iter().any(|d| d.message == message) {
            continue;
        }
        let mut diagnostic = Diagnostic::new(Code::X002, message);
        // A stroke rule's group is not an item, nor is what such a rule names first.
        let named_items = match what {
            Some(Rule::LabelOnStroke | Rule::StrokeThroughBox) => [Some(a), None],
            Some(Rule::StrokeOutsideCanvas | Rule::StrokeOutsideParent | Rule::StrokeBroken) => {
                [None, None]
            }
            Some(
                Rule::OutsideCanvas
                | Rule::OutsideParent
                | Rule::BoxOverlap
                | Rule::LabelOverflow
                | Rule::LabelCollision
                | Rule::EdgeThroughBox
                | Rule::EdgeOverlap
                | Rule::EdgeOverLabel
                | Rule::RouteBroken
                | Rule::CurveThroughBox
                | Rule::CurveOverRoute
                | Rule::CurveOverLabel
                | Rule::CurvesMeet
                | Rule::RouteOffOutline
                | Rule::CurveBroken
                | Rule::ShapeOverflow
                | Rule::UnusedAllow,
            )
            | None => [Some(a), b],
        };
        for index in named_items.into_iter().flatten() {
            if let Some(subject) = items.get(index).and_then(|item| subject(figure, item)) {
                diagnostic.subjects.push(subject);
            }
        }
        let wide = units(i32::try_from(pixels).unwrap_or(i32::MAX));
        diagnostic.measurements.set("pixels_wide", wide);
        if let Some((dx, dy)) = amounts {
            diagnostic.measurements.set("pixels_x", Units(dx));
            diagnostic.measurements.set("pixels_y", Units(dy));
        }
        found.push(diagnostic);
        if found.len() == SHOWN {
            break;
        }
    }
    found
}

pub(super) fn happened(rule: Rule, a: &str, b: &str, of: &str) -> String {
    match rule {
        Rule::OutsideCanvas => format!("{a} reaches outside the canvas"),
        Rule::OutsideParent => format!("{a} reaches outside {b}"),
        Rule::BoxOverlap => format!("{a} and {b} are closer than the clearance"),
        Rule::LabelOverflow => format!("{a} runs out of its room"),
        Rule::LabelCollision => format!("{a} meets {b}"),
        Rule::EdgeThroughBox => format!("{a} goes through {b}"),
        Rule::EdgeOverlap => format!("{a} and {b} run into each other"),
        Rule::EdgeOverLabel => format!("{a} runs through {b}"),
        Rule::RouteBroken => {
            format!("{a} no longer joins up, a leg being too short for its width")
        }
        // A stroke's index is its group, which names no item.
        Rule::StrokeOutsideCanvas => format!("a line of the {of} reaches outside the canvas"),
        Rule::StrokeOutsideParent => format!("a line of the {of} leaves it"),
        Rule::LabelOnStroke => format!("{a} meets a line of the {of}"),
        Rule::StrokeThroughBox => format!("a line of the {of} goes through {a}"),
        Rule::StrokeBroken => format!("a line of the {of} does not reach its ends"),
        Rule::CurveThroughBox => format!("{a} comes onto {b}"),
        Rule::CurveOverRoute | Rule::CurvesMeet => format!("{a} and {b} run into each other"),
        Rule::CurveOverLabel => format!("{a} runs through {b}"),
        Rule::RouteOffOutline => format!("{a} stops short of the outline of {b}"),
        Rule::CurveBroken => format!("{a} no longer joins its ends"),
        Rule::ShapeOverflow => format!("the outline of {a} runs through its own contents"),
        Rule::UnusedAllow => format!("an exception about {a} excuses nothing"),
    }
}

/// An item as a message names it.
pub(super) fn named(figure: &Figure, item: &ItemRef) -> String {
    let id = figure.report_id(item);
    match item {
        ItemRef::Box(_) | ItemRef::Chart(..) if figure.timeline().is_some() => {
            crate::findings::timed(figure, item).map_or_else(|| item.to_string(), |t| t.0)
        }
        ItemRef::Chart(..) => format!("the label {id}"),
        ItemRef::Step(_) => format!("the words of {id}"),
        ItemRef::Sequence => "the sequence".to_owned(),
        ItemRef::Box(name) if figure.charts().named(name).is_some() => format!("chart '{name}'"),
        ItemRef::Figure(part) => match part {
            FigurePart::Title => "the title",
            FigurePart::Subtitle => "the subtitle",
            FigurePart::KeyCard => "the key",
            FigurePart::KeyTitle => "the title of the key",
        }
        .to_owned(),
        ItemRef::Box(name) => format!("box '{name}'"),
        ItemRef::BoxLabel(name) => format!("the label of box '{name}'"),
        ItemRef::BoxNote(name) => format!("the note of box '{name}'"),
        ItemRef::Row(name, row, part) => match part {
            RowPart::Name => format!("the row '{row}' of box '{name}'"),
            RowPart::Kind => format!("the type of '{row}' in box '{name}'"),
            RowPart::Keys => format!("the key of '{row}' in box '{name}'"),
        },
        ItemRef::Edge(_) => format!("the line of '{id}'"),
        ItemRef::EdgeLabel(n) => format!("the label of '{}'", figure.report_id(&ItemRef::Edge(*n))),
        ItemRef::EndLabel(n, to) => format!(
            "the {} of '{}'",
            if *to { "to_label" } else { "from_label" },
            figure.report_id(&ItemRef::Edge(*n))
        ),
        ItemRef::EdgeMark(n) => format!(
            "the arrowhead of '{}'",
            figure.report_id(&ItemRef::Edge(*n))
        ),
        ItemRef::Key(n, tympan_model::id::KeyPart::Swatch) => format!("key[{n}]"),
        ItemRef::Key(n, tympan_model::id::KeyPart::Label) => format!("the label of key[{n}]"),
    }
}

/// Where an item was written.
pub(super) fn subject(figure: &Figure, item: &ItemRef) -> Option<tympan_model::diag::Subject> {
    let (path, span) = match item {
        ItemRef::Figure(part) => {
            let title = figure.text_of(*part)?;
            (title.path.clone(), title.span)
        }
        ItemRef::Box(_) | ItemRef::Chart(..) if figure.timeline().is_some() => {
            let (_, path, span) = crate::findings::timed(figure, item)?;
            (path, span)
        }
        ItemRef::Box(name) | ItemRef::Chart(name, _) if figure.charts().named(name).is_some() => {
            let name = &figure.charts().named(name)?.name;
            (name.path.clone(), name.span)
        }
        ItemRef::Step(n) => (
            "sequence.steps".to_owned(),
            figure.sequence()?.steps.get(*n)?.span,
        ),
        ItemRef::Chart(..) | ItemRef::Sequence => return None,
        ItemRef::Row(name, row, part) => {
            let table = figure.box_named(name)?.inside.table.as_ref()?;
            let (_, at) = table.word(row, *part)?;
            (at.path.clone(), at.span)
        }
        ItemRef::Box(name) | ItemRef::BoxLabel(name) | ItemRef::BoxNote(name) => {
            if let Some(decl) = figure.box_named(name) {
                (decl.name.path.clone(), decl.name.span)
            } else {
                let callout = figure
                    .decor
                    .callouts
                    .iter()
                    .find(|c| c.name.value == *name)?;
                (callout.name.path.clone(), callout.name.span)
            }
        }
        ItemRef::Edge(n)
        | ItemRef::EdgeLabel(n)
        | ItemRef::EndLabel(n, _)
        | ItemRef::EdgeMark(n) => (figure.edge_path(*n), figure.edges.get(*n)?.span),
        ItemRef::Key(n, tympan_model::id::KeyPart::Swatch) => {
            (format!("key[{n}]"), figure.decor.key.get(*n)?.span)
        }
        ItemRef::Key(n, tympan_model::id::KeyPart::Label) => {
            let label = &figure.decor.key.get(*n)?.label;
            (label.path.clone(), label.span)
        }
    };
    Some(figure.subject(Some(item), &path, span))
}
