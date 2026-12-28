//! The outputs that have one size: a PNG, or an SVG snapped for a width ([export RFC,
//! "Snapping"]).
//!
//! The snapped scene is checked again, with the figure's exceptions, so that snapping cannot
//! create an overlap unseen: every finding it has is X002 and nothing is drawn. Nor may it hide
//! one: two things the figure keeps apart must not come to touch, which the checker's half-open
//! rectangles would pass, so that is X002 too.
//!
//! [export RFC, "Snapping"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#snapping

use tympan_export::{
    ExportError, PngOptions, Step, gif, gif_frames, per_metre, png_at, png_bare, size, snapped,
    snapped_scene,
};
use tympan_kernel::geom::intersects;
use tympan_kernel::{Finding, Rule, Scene, admit, check, check_merged};
use tympan_model::diag::{Code, Diagnostic, Severity, Size, Units};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, RowPart};
use tympan_model::placed::Placed;
use tympan_model::sequence::{Sequence, StepKind};
use tympan_text::Fonts;

use crate::{allows, meets};

/// Sub-units in a scene unit, and the units of a snapped drawing in a device pixel.
const ONE: i32 = 1024;

/// The most X002 diagnostics of one run.
const SHOWN: usize = 10;

/// A drawing snapped for one size, ready to be written.
pub(crate) struct Snapped {
    pub drawing: Drawing,
    /// In device pixels.
    pub size: Size,
}

/// A page or canvas in whole pixels before scaling: nearest, ties up, at least one.
pub(crate) fn whole_width(width: i32) -> u32 {
    let units = width.saturating_add(ONE >> 1) >> 10;
    u32::try_from(units).unwrap_or(0).max(1)
}

/// The figure snapped for the requested pixel grid, when it still passes there.
pub(crate) fn snap(
    figure: &Figure,
    placed: &Placed,
    grid: PngOptions,
) -> Result<Snapped, Vec<Diagnostic>> {
    let asked = grid.pixels();
    let scale = grid.scale;
    let canvas = placed.drawing();
    let (pixels, height) = size(canvas.width, canvas.height, asked)
        .map_err(|error| vec![refused(figure, placed, asked, scale, &error)])?;
    let across = i32::try_from(pixels).unwrap_or(i32::MAX);
    let attempted = attempt(figure, placed, across);
    // Snapping moves a chart's labels and rules, never its data: what a label must not touch is
    // asked again on the grid.
    if let (Some(chart), Ok((drawing, _))) = (figure.chart(), &attempted)
        && let Ok(on_grid) = grid_scene(placed.scene(), placed, drawing, across)
        && tympan_chart::findings(figure, chart, &on_grid, placed.items(), drawing)
            .iter()
            .any(|d| d.severity() == Severity::Error)
    {
        let message = format!(
            "At {pixels} by {height} pixels a label of the chart touches a line or a point; ask \
             for a larger --width or --scale."
        );
        return Err(vec![of_file(figure, Code::X002, message)]);
    }
    match attempted {
        Ok((drawing, problems)) if problems.is_empty() => Ok(Snapped {
            drawing,
            size: Size {
                width: units(across),
                height: units(i32::try_from(height).unwrap_or(i32::MAX)),
            },
        }),
        Ok((_, problems)) => Err(findings(figure, placed, (pixels, height), scale, &problems)),
        Err(error) => Err(vec![refused(figure, placed, asked, scale, &error)]),
    }
}

/// The pixels to a metre of a PNG `pixels` wide: those that show it as wide as
/// `[figure.target]` says, or else at one unit to a CSS pixel, 96 to the inch.
fn density(figure: &Figure, placed: &Placed, pixels: i32) -> u32 {
    let pixels = u64::try_from(pixels).unwrap_or(0);
    match figure.target.as_ref().and_then(|t| t.print.as_ref()) {
        // The width is in 1024ths of a millimetre: ten times it, in 1024ths of a tenth.
        Some(target) => per_metre(
            pixels,
            u64::try_from(target.width_mm.value)
                .unwrap_or(0)
                .saturating_mul(10),
            254 * 1024,
        ),
        None => per_metre(pixels, u64::from(whole_width(placed.drawing().width)), 96),
    }
}

/// The bytes of the PNG of a snapped drawing, which states the density that shows it at the
/// figure's size.
pub(crate) fn raster(
    figure: &Figure,
    placed: &Placed,
    (snapped, paper): (&Snapped, bool),
    fonts: &Fonts,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let write = if paper { png_at } else { png_bare };
    let pixels = snapped.size.width.0.checked_div(ONE).unwrap_or(0);
    let density = density(figure, placed, pixels);
    write(&snapped.drawing, fonts, Some(density)).map_err(|error| {
        let message = format!("The PNG could not be written: {error}.");
        vec![internal(figure, message)]
    })
}

/// The edges of the figure as entries of its drawing, in the order the source states them; of a
/// sequence, its messages.
fn steps(figure: &Figure, placed: &Placed, drawing: &Drawing) -> Vec<Step> {
    if let Some(sequence) = figure.sequence() {
        return messages(sequence, placed, drawing);
    }
    let mut steps = vec![Step::default(); figure.edges.len()];
    for (at, op) in drawing.ops.iter().enumerate() {
        match placed.items().get(op.item) {
            Some(ItemRef::Edge(n)) => steps.get_mut(*n).map(|s| s.lines.push(at)),
            Some(ItemRef::EdgeMark(n)) => steps.get_mut(*n).map(|s| s.heads.push(at)),
            Some(ItemRef::EdgeLabel(n) | ItemRef::EndLabel(n, _)) => {
                steps.get_mut(*n).map(|s| s.labels.push(at))
            }
            _ => None,
        };
    }
    steps
}

/// Each message's arrow and words. Only arrows are routes and heads in a sequence, and they are
/// drawn in the order of the messages, one route each and two for a message to oneself.
fn messages(sequence: &Sequence, placed: &Placed, drawing: &Drawing) -> Vec<Step> {
    let mut lines = drawing
        .ops
        .iter()
        .enumerate()
        .filter(|(_, op)| matches!(op.kind, OpKind::Route { .. }));
    let heads: Vec<usize> = drawing
        .ops
        .iter()
        .enumerate()
        .filter(|(_, op)| matches!(op.kind, OpKind::Head { .. } | OpKind::Polygon { .. }))
        .map(|(at, _)| at)
        .collect();
    let mut heads = heads.into_iter();
    let mut steps = Vec::new();
    for (n, step) in sequence.steps.iter().enumerate() {
        let StepKind::Message(message) = &step.kind else {
            continue;
        };
        let legs = if message.from == message.to { 2 } else { 1 };
        let labels = drawing
            .ops
            .iter()
            .enumerate()
            .filter(|(_, op)| matches!(op.kind, OpKind::Glyphs { .. }))
            .filter(|(_, op)| placed.items().get(op.item) == Some(&ItemRef::Step(n)))
            .map(|(at, _)| at)
            .collect();
        steps.push(Step {
            lines: lines.by_ref().take(legs).map(|(at, _)| at).collect(),
            heads: heads.by_ref().take(1).collect(),
            labels,
        });
    }
    steps
}

/// The bytes of the animated GIF of a snapped drawing.
pub(crate) fn animation(
    figure: &Figure,
    placed: &Placed,
    snapped: &Snapped,
    fonts: &Fonts,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let steps = steps(figure, placed, &snapped.drawing);
    gif(&snapped.drawing, &steps, fonts).map_err(|error| unwritten(figure, &error))
}

/// The GIF of a figure that states a `reveal`: its frames, faded one into the next.
pub(crate) fn stepped(
    figure: &Figure,
    frames: &[Drawing],
    fonts: &Fonts,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    gif_frames(frames, fonts).map_err(|error| unwritten(figure, &error))
}

fn unwritten(figure: &Figure, error: &ExportError) -> Vec<Diagnostic> {
    match error {
        ExportError::TooLong { frames } => {
            let message = format!(
                "The animation would be {frames} frames, past the limit of {} pixels in all; \
                 lower --width or --scale.",
                tympan_export::GIF_PIXEL_LIMIT
            );
            vec![of_file(figure, Code::X001, message)]
        }
        ExportError::TooLarge { .. }
        | ExportError::TooSmall
        | ExportError::MissingOutline { .. }
        | ExportError::Encode(_) => {
            let message = format!("The GIF could not be written: {error}.");
            vec![internal(figure, message)]
        }
    }
}

fn units(pixels: i32) -> Units {
    Units(pixels.saturating_mul(ONE))
}

/// What is wrong with the figure at one size.
enum Problem {
    /// The checker's finding on the snapped scene.
    Finding(Finding),
    /// Two items the figure keeps apart, which come to touch.
    Merged(usize, usize),
    /// Something painted across the round corner of a box.
    Corner(usize, usize),
    /// A box's symbol that comes onto its border or a caption.
    Symbol(usize),
}

fn attempt(
    figure: &Figure,
    placed: &Placed,
    pixels: i32,
) -> Result<(Drawing, Vec<Problem>), ExportError> {
    let drawing = snapped(placed.drawing(), placed.drawing().width, pixels)?;
    let mut scene = placed.scene().clone();
    scene.allows.clear();
    // The figure passed with these exceptions; they are applied to the snapped scene too.
    if let Ok(admitted) = admit(scene.clone()) {
        scene.allows = allows::resolve(figure, placed.items(), &check(&admitted)).allows;
    }
    let on_grid = grid_scene(&scene, placed, &drawing, pixels)?;
    let symbols = meets::symbols(&scene, placed.drawing(), &drawing, &on_grid);
    let corners = meets::corners(&scene, &drawing);
    let Ok(before) = admit(scene.clone()) else {
        return Err(ExportError::TooSmall);
    };
    let Ok(admitted) = admit(on_grid.clone()) else {
        return Err(ExportError::TooSmall);
    };
    let mut problems: Vec<Problem> = check_merged(&before, &admitted)
        .into_iter()
        .filter(|&(a, b)| {
            on_grid
                .items
                .get(a)
                .zip(on_grid.items.get(b))
                .is_none_or(|(p, q)| !intersects(p.rect, q.rect))
        })
        .map(|(a, b)| Problem::Merged(a, b))
        .collect();
    problems.extend(symbols.iter().copied().map(Problem::Symbol));
    problems.extend(corners.into_iter().map(|(a, b)| Problem::Corner(a, b)));
    problems.extend(
        check(&admitted)
            .into_iter()
            // An exception that snapping leaves nothing to excuse hides nothing new.
            .filter(|f| f.rule != Rule::UnusedAllow)
            // A symbol over its border is said once, as a symbol.
            .filter(|f| {
                let held = matches!(f.rule, Rule::OutsideParent | Rule::LabelOverflow);
                !(held && symbols.contains(&f.a))
            })
            .map(Problem::Finding),
    );
    Ok((drawing, problems))
}

/// The scene of the snapped drawing, with its lines where that drawing has them: only charts
/// have strokes, and only the chart stage knows them.
fn grid_scene(
    scene: &Scene,
    placed: &Placed,
    drawing: &Drawing,
    pixels: i32,
) -> Result<Scene, ExportError> {
    let sequence = placed
        .items()
        .iter()
        .any(|item| matches!(item, ItemRef::Sequence));
    let mut on_grid = snapped_scene(scene, placed.drawing(), drawing, pixels)?;
    if !scene.strokes.is_empty() {
        // A sequence's lines are its own stage's to read; the others' are charts'.
        // Exclude diagram `[[key]]` swatches, whose rules are not chart strokes.
        on_grid.strokes = if sequence {
            tympan_sequence::strokes(drawing)
        } else {
            let chart_ops: Vec<_> = drawing
                .ops
                .iter()
                .filter(|op| !matches!(placed.items().get(op.item), Some(ItemRef::Key(..))))
                .cloned()
                .collect();
            tympan_chart::stroke::of_ops(&chart_ops)
        };
    }
    Ok(on_grid)
}

/// X001 or X002 for a size that cannot be exported at all.
fn refused(
    figure: &Figure,
    placed: &Placed,
    asked: u64,
    scale: u32,
    error: &ExportError,
) -> Diagnostic {
    match error {
        ExportError::TooLarge { width, height } => {
            let mut diagnostic = of_file(
                figure,
                Code::X001,
                format!(
                    "The image would be {width} x {height} pixels, past the limit of {} a side \
                     and {} in all; lower --width or --scale.",
                    tympan_export::SIDE_LIMIT,
                    tympan_export::AREA_LIMIT
                ),
            );
            let clamped = |v: &u64| units(i32::try_from(*v).unwrap_or(i32::MAX));
            diagnostic.measurements.set("pixels_wide", clamped(width));
            diagnostic.measurements.set("pixels_high", clamped(height));
            diagnostic
        }
        ExportError::TooSmall => of_file(
            figure,
            Code::X002,
            format!(
                "The figure cannot be drawn {asked} pixels wide: a side would have no pixels, or \
                 an arrowhead would be longer than its line. {}",
                advice(figure, placed, asked, scale)
            ),
        ),
        ExportError::MissingOutline { .. }
        | ExportError::Encode(_)
        | ExportError::TooLong { .. } => {
            internal(figure, format!("The image could not be drawn: {error}."))
        }
    }
}

/// Names a width that has been snapped and checked: the next one up that passes, else the next
/// one down. Passing is not monotonic in the width, so only a width that was tried is named. With
/// a scale, only widths the author can ask for at that scale are tried.
fn advice(figure: &Figure, placed: &Placed, asked: u64, scale: u32) -> String {
    let canvas = placed.drawing();
    let step = u64::from(scale.max(1));
    let passes = |pixels: u64| {
        size(canvas.width, canvas.height, pixels).is_ok()
            && i32::try_from(pixels).is_ok_and(|across| {
                attempt(figure, placed, across).is_ok_and(|(_, problems)| problems.is_empty())
            })
    };
    // An eighth at a time, in multiples of the scale.
    let next = |pixels: u64| {
        let by = (pixels >> 3).checked_div(step).unwrap_or(0).max(1);
        pixels.saturating_add(by.saturating_mul(step))
    };
    let mut up = next(asked.max(1));
    while up <= u64::from(tympan_export::SIDE_LIMIT) {
        if passes(up) {
            return names(up, scale, whole_width(canvas.width));
        }
        up = next(up);
    }
    let mut down = asked.min(u64::from(tympan_export::SIDE_LIMIT));
    while down > step {
        let by = (down >> 3).checked_div(step).unwrap_or(0).max(1);
        down = down.saturating_sub(by.saturating_mul(step));
        if passes(down) {
            return names(down, scale, whole_width(canvas.width));
        }
    }
    "No width within the limits passes; leave more room in the figure.".to_owned()
}

fn names(pixels: u64, scale: u32, natural: u32) -> String {
    match pixels.checked_div(u64::from(scale)) {
        Some(width) if width > u64::from(natural) => {
            format!("It passes {pixels} pixels wide (--width {width} --scale {scale} --upscale).")
        }
        Some(width) if scale > 1 => {
            format!("It passes {pixels} pixels wide (--width {width} --scale {scale}).")
        }
        _ => format!("It passes {pixels} pixels wide."),
    }
}

fn findings(
    figure: &Figure,
    placed: &Placed,
    (pixels, height): (u32, u32),
    scale: u32,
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

fn happened(rule: Rule, a: &str, b: &str, of: &str) -> String {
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
        Rule::UnusedAllow => format!("an exception about {a} excuses nothing"),
    }
}

/// An item as a message names it.
fn named(figure: &Figure, item: &ItemRef) -> String {
    let id = figure.report_id(item);
    match item {
        ItemRef::Box(_) | ItemRef::Chart(..) if figure.timeline().is_some() => {
            crate::findings::timed(figure, item).map_or_else(|| item.to_string(), |t| t.0)
        }
        ItemRef::Chart(..) => format!("the label {id}"),
        ItemRef::Step(_) => format!("the words of {id}"),
        ItemRef::Sequence => "the sequence".to_owned(),
        ItemRef::Box(name) if figure.chart_named(name).is_some() => format!("chart '{name}'"),
        ItemRef::Figure => "the title".to_owned(),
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
fn subject(figure: &Figure, item: &ItemRef) -> Option<tympan_model::diag::Subject> {
    let (path, span) = match item {
        ItemRef::Figure => {
            let title = figure.title.as_ref()?;
            (title.path.clone(), title.span)
        }
        ItemRef::Box(_) | ItemRef::Chart(..) if figure.timeline().is_some() => {
            let (_, path, span) = crate::findings::timed(figure, item)?;
            (path, span)
        }
        ItemRef::Box(name) | ItemRef::Chart(name, _) if figure.chart_named(name).is_some() => {
            let name = &figure.chart_named(name)?.name;
            (name.path.clone(), name.span)
        }
        ItemRef::Step(n) => (
            "sequence.steps".to_owned(),
            figure.sequence()?.steps.get(*n)?.span,
        ),
        ItemRef::Chart(..) | ItemRef::Sequence => return None,
        ItemRef::Row(name, row, part) => {
            let table = figure.box_named(name)?.table.as_ref()?;
            let (_, at) = table.word(row, *part)?;
            (at.path.clone(), at.span)
        }
        ItemRef::Box(name) | ItemRef::BoxLabel(name) | ItemRef::BoxNote(name) => {
            let decl = figure.box_named(name)?;
            (decl.name.path.clone(), decl.name.span)
        }
        ItemRef::Edge(n)
        | ItemRef::EdgeLabel(n)
        | ItemRef::EndLabel(n, _)
        | ItemRef::EdgeMark(n) => (figure.edge_path(*n), figure.edges.get(*n)?.span),
        ItemRef::Key(n, tympan_model::id::KeyPart::Swatch) => {
            (format!("key[{n}]"), figure.key.get(*n)?.span)
        }
        ItemRef::Key(n, tympan_model::id::KeyPart::Label) => {
            let label = &figure.key.get(*n)?.label;
            (label.path.clone(), label.span)
        }
    };
    Some(figure.subject(Some(item), &path, span))
}

fn of_file(figure: &Figure, code: Code, message: String) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic.subjects.push(tympan_model::diag::Subject {
        id: None,
        path: None,
        file: figure.file.clone(),
        location: None,
    });
    diagnostic
}

fn internal(figure: &Figure, message: String) -> Diagnostic {
    of_file(figure, Code::I001, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tympan_kernel::{Item, Rect, Role};
    use tympan_model::drawing::{Op, OpKind};
    use tympan_model::geom::{PathCommand, Point};
    use tympan_model::kit::{Rgb8, Shape};

    /// The charts of `examples/`, which are the goldens, and four that put other text at the
    /// edges: a value axis with a title, lines and bands with names, long series names, lying
    /// bars with their values and totals, and values under zero.
    const CHARTS: [&str; 6] = [
        include_str!("../../../examples/chart.toml"),
        include_str!("../../../examples/bars.toml"),
        "[figure]\ntitle = \"T\"\nalt = \"A.\"\n[chart.c]\nx = \"h\"\ny = { title = \
         \"Metres of water\" }\nseries = [{ column = \"a\", label = \"The mill pond\" }, { \
         column = \"b\" }]\nlines = [{ y = 4, label = \"Top of the sluice gate {y}\" }]\nbands \
         = [{ x = [1, 2], label = \"Grinding\" }, { y = [0, 1], label = \"Mud\" }]\n\
         [chart.c.data]\nh = [1, 2, 3, 4000]\na = [5, 4, 3, 12345]\nb = [1, 2, 3, 4]\n",
        "[figure]\ntitle = \"T\"\nalt = \"A.\"\n[chart.c]\nkind = \"bar\"\nhorizontal = \
         true\nstack = true\nx = \"k\"\nseries = [{ column = \"a\" }, { column = \"b\" \
         }]\nbands = [{ x = [\"Two\", \"Two\"], label = \"The week of the fair\" }]\n\
         [chart.c.data]\nk = [\"One\", \"Two\"]\na = [5000, 4000]\nb = [1000, 2345]\n",
        "[figure]\ntitle = \"T\"\nalt = \"A.\"\n[chart.c]\nkind = \"bar\"\nx = \"k\"\n\
         series = [{ column = \"a\", label = \"Harbour branch\" }, { column = \"b\", label = \
         \"Hill\" }]\nlines = [{ y = 4000, label = \"Target for the year\" }]\n\
         [chart.c.data]\nk = [\"One\", \"Two\"]\na = [5000, 4000]\nb = [1000, -2345]\n",
        "[figure]\ntitle = \"T\"\nalt = \"A.\"\n[chart.c]\nx = \"d\"\nseries = [{ column \
         = \"a\", label = \"Readings at the weir\" }]\n[chart.c.data]\nd = [\"2026-03-01\", \
         \"2026-09-30\"]\na = [-5, 7]\n",
    ];

    /// Every chart that passes is exported at every width from `from` up to `past`: snapping
    /// to whole pixels finds nothing, so text at a chart's edge has the room it needs.
    fn every_width(from: u32, past: u32) {
        exports(&CHARTS.map(|source| (source, "")), from, past);
    }

    /// A stack with thin layers, some named at the right, and a level over it.
    const LAYERS: &str = r#"[figure]
title = "Stalls at the market"
alt = "Stalls."
[chart.stalls]
kind = "area"
stack = true
x = "week"
series = [{ column = "bread" }, { column = "fruit" }, { column = "honey" }, { column = "books" }]
lines = [{ y = 22, label = "Pitches" }]
[chart.stalls.data]
week = [1, 2, 3, 4]
bread = [8, 9, 8, 10]
fruit = [6, 7, 9, 2]
honey = [1, 0, 1, 2]
books = [5, 6, 7, 8]
"#;

    /// Two ranges on a log scale, whose light lines give way to the names in them.
    const RANGES: &str = r#"[figure]
title = "Moths at the lamp"
alt = "Moths."
[chart.moths]
x = "night"
y = { scale = "log" }
series = [{ column = "count" }]
bands = [
  { y = ["low", "high"], label = "Usual" },
  { y = ["least", "most"], label = "In rain" },
]
[chart.moths.data]
night = [1, 2, 3, 4, 5]
count = [30, 40, 40, 50, 600]
low = [10, 20, 30, 40, 100]
high = [100, 200, 300, 400, 1000]
least = [1, 1, 1, 2, 2]
most = [10, 20, 20, 20, 20]
"#;

    /// Charts with marks: a mark's label is tied to its point, so it stands the nearest to
    /// lines of anything a chart writes.
    const MARKED: [(&str, &str); 17] = [
        (include_str!("../../../examples/ranges.toml"), ""),
        (
            include_str!("../../../gallery/showcase/river.toml"),
            include_str!("../../../gallery/showcase/river.csv"),
        ),
        (include_str!("../../../examples/scatter.toml"), ""),
        (
            include_str!("../../../gallery/showcase/islands.toml"),
            include_str!("../../../gallery/showcase/islands.csv"),
        ),
        (
            include_str!("../../../gallery/showcase/geyser.toml"),
            include_str!("../../../gallery/showcase/geyser.csv"),
        ),
        (LAYERS, ""),
        (
            include_str!("../../../gallery/showcase/island.toml"),
            include_str!("../../../gallery/showcase/island.csv"),
        ),
        (RANGES, ""),
        (include_str!("../../../examples/area.toml"), ""),
        (
            include_str!("../../../gallery/showcase/snow.toml"),
            include_str!("../../../gallery/showcase/snow.csv"),
        ),
        (
            include_str!("../../../gallery/showcase/river.toml"),
            include_str!("../../../gallery/showcase/river.csv"),
        ),
        (include_str!("../../../examples/math/decay.toml"), ""),
        (include_str!("../../../examples/math/fall.toml"), ""),
        (
            include_str!("../../../gallery/showcase/saturday.toml"),
            include_str!("../../../gallery/showcase/saturday.csv"),
        ),
        (
            include_str!("../../../gallery/showcase/tea.toml"),
            include_str!("../../../gallery/showcase/tea.csv"),
        ),
        (
            include_str!("../../../gallery/showcase/tides.toml"),
            include_str!("../../../gallery/showcase/tides.csv"),
        ),
        (
            include_str!("../../../gallery/showcase/rain.toml"),
            include_str!("../../../gallery/showcase/rain.csv"),
        ),
    ];

    /// The one data file a chart of these tests names.
    struct Beside(&'static str);

    impl tympan_model::chart::DataFiles for Beside {
        fn read(&self, _: &str) -> Option<Vec<u8>> {
            Some(self.0.as_bytes().to_vec())
        }
    }

    fn exports(charts: &[(&str, &'static str)], from: u32, past: u32) {
        let kit = tympan_kit::builtin("light").expect("a kit");
        let fonts = Fonts::new(&kit.fonts);
        for &(source, data) in charts {
            let figure = tympan_source::parse_with("c.toml", source.as_bytes(), &Beside(data))
                .expect("parses");
            let chart = figure.chart().expect("a chart");
            let placed = tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed");
            let failed: Vec<u32> = (from..past)
                .filter(|&w| {
                    snap(
                        &figure,
                        &placed,
                        PngOptions {
                            width_px: w,
                            scale: 1,
                        },
                    )
                    .is_err()
                })
                .collect();
            assert_eq!(failed, Vec::<u32>::new(), "{}", chart.name.value);
        }
    }

    #[test]
    fn charts_export_from_600_pixels() {
        every_width(600, 850);
    }

    #[test]
    fn charts_export_from_850_pixels() {
        every_width(850, 1100);
    }

    #[test]
    fn charts_export_from_1100_pixels() {
        every_width(1100, 1350);
    }

    #[test]
    fn charts_export_from_1350_to_1600_pixels() {
        every_width(1350, 1601);
    }

    #[test]
    fn marks_export_from_400_pixels() {
        exports(&MARKED, 400, 700);
    }

    #[test]
    fn marks_export_from_700_pixels() {
        exports(&MARKED, 700, 1000);
    }

    #[test]
    fn marks_export_from_1000_pixels() {
        exports(&MARKED, 1000, 1300);
    }

    #[test]
    fn marks_export_from_1300_pixels_to_twice_their_size() {
        exports(&MARKED, 1300, 1661);
    }

    /// Two boxes and two labels that were apart and touch on the grid are reported; a line's
    /// pairs are the checker's to report.
    #[test]
    fn boxes_and_labels_that_come_to_touch_are_merged() {
        let scene = |second: i32| {
            let item = |role, x0: i32, x1: i32| {
                let rect = Rect {
                    x0,
                    y0: 0,
                    x1,
                    y1: 10,
                };
                Item {
                    role,
                    rect,
                    slot: rect,
                    parent: None,
                    edge: None,
                }
            };
            Scene {
                canvas: Rect {
                    x0: 0,
                    y0: 0,
                    x1: 100,
                    y1: 100,
                },
                clearance: 0,
                items: vec![
                    item(Role::Box, 0, 10),
                    item(Role::Box, second, 30),
                    item(Role::Label, 30, 40),
                    Item {
                        role: Role::Segment,
                        rect: Rect {
                            x0: 10,
                            y0: 4,
                            x1: 30,
                            y1: 6,
                        },
                        slot: Rect {
                            x0: 10,
                            y0: 4,
                            x1: 30,
                            y1: 6,
                        },
                        parent: None,
                        edge: Some(0),
                    },
                    Item {
                        role: Role::Mark,
                        rect: Rect {
                            x0: 40,
                            y0: 0,
                            x1: 50,
                            y1: 10,
                        },
                        slot: Rect {
                            x0: 40,
                            y0: 0,
                            x1: 50,
                            y1: 10,
                        },
                        parent: None,
                        edge: Some(0),
                    },
                ],
                edges: vec![tympan_kernel::Edge {
                    from: 0,
                    to: 1,
                    first: 3,
                    count: 1,
                    trunk: None,
                }],
                allows: Vec::new(),
                strokes: Vec::new(),
                groups: Vec::new(),
            }
        };
        // Apart before, and on the grid flush.
        assert_eq!(
            check_merged(
                &admit(scene(11)).expect("admitted"),
                &admit(scene(10)).expect("admitted")
            ),
            [(0, 1)]
        );
        // Flush before is nothing new.
        assert_eq!(
            check_merged(
                &admit(scene(10)).expect("admitted"),
                &admit(scene(10)).expect("admitted")
            ),
            []
        );
    }

    /// A symbol against words is found whether or not the two were apart before, and so are
    /// two texts; #208 was a pair that the check passed over because it was not apart.
    #[test]
    fn a_symbol_or_a_text_that_touches_words_is_found_though_it_already_did() {
        let rect = |x0: i32, x1: i32| Rect {
            x0,
            y0: 0,
            x1,
            y1: 10,
        };
        let item = |role, at: Rect, parent| Item {
            role,
            rect: at,
            slot: at,
            parent,
            edge: None,
        };
        let scene = |items: Vec<Item>| Scene {
            canvas: rect(0, 100),
            clearance: 0,
            items,
            edges: Vec::new(),
            allows: Vec::new(),
            strokes: Vec::new(),
            groups: Vec::new(),
        };
        let texts = scene(vec![
            item(Role::Label, rect(0, 10), None),
            item(Role::Label, rect(10, 20), None),
        ]);
        let admitted_texts = admit(texts).expect("admitted");
        assert_eq!(check_merged(&admitted_texts, &admitted_texts), [(0, 1)]);

        // A box, its words from 10, and a symbol it paints that ends where they begin.
        let boxed = scene(vec![
            item(Role::Box, rect(0, 40), None),
            item(Role::Label, rect(10, 20), Some(0)),
        ]);
        let end = |x: i32| PathCommand::LineTo(Point { x, y: 0 });
        let drawing = Drawing {
            width: 100,
            height: 100,
            background: Rgb8 { r: 0, g: 0, b: 0 },
            ops: vec![Op {
                item: 0,
                parts: false,
                kind: OpKind::Symbol {
                    origin: Point { x: 0, y: 0 },
                    shapes: vec![Shape {
                        path: vec![PathCommand::MoveTo(Point { x: 2, y: 0 }), end(10)],
                        fill: None,
                        stroke: None,
                        round_caps: false,
                        round_joins: false,
                    }],
                },
            }],
        };
        assert_eq!(meets::symbols(&boxed, &drawing, &drawing, &boxed), [0]);
    }

    /// What rounding pushes past the corner of a box is found: ink in the corner of the box is,
    /// ink the round's own radius in is not, and a box inside with as round a corner is not.
    #[test]
    fn what_crosses_a_round_corner_is_found() {
        let rect = |x0: i32, y0: i32, x1: i32, y1: i32| Rect { x0, y0, x1, y1 };
        let item = |at: Rect| Item {
            role: Role::Box,
            rect: at,
            slot: at,
            parent: None,
            edge: None,
        };
        let scene = Scene {
            canvas: rect(0, 0, 100, 100),
            clearance: 0,
            items: vec![item(rect(0, 0, 80, 80)), item(rect(1, 1, 40, 40))],
            edges: Vec::new(),
            allows: Vec::new(),
            strokes: Vec::new(),
            groups: Vec::new(),
        };
        let found = |inner: Rect, radius: i32| {
            let op = |item, rect, radius| Op {
                item,
                parts: false,
                kind: OpKind::Rect {
                    rect,
                    radius,
                    fill: None,
                    stroke: None,
                    dash: None,
                    gaps: Vec::new(),
                },
            };
            let drawing = Drawing {
                width: 100,
                height: 100,
                background: Rgb8 { r: 0, g: 0, b: 0 },
                ops: vec![op(0, rect(0, 0, 80, 80), 20), op(1, inner, radius)],
            };
            meets::corners(&scene, &drawing)
        };
        assert_eq!(found(rect(1, 1, 40, 40), 0), [(1, 0)]);
        assert_eq!(found(rect(6, 6, 40, 40), 0), []);
        assert_eq!(found(rect(1, 1, 40, 40), 19), []);
        // Past one straight side alone is the rectangles' to report.
        assert_eq!(found(rect(1, 30, 40, 50), 0), []);
    }

    /// A shaped box in a round corner is judged by its outline: the rectangle round a pill, an
    /// oval or a person reaches into a corner that their ink stays out of.
    #[test]
    fn a_shape_is_judged_by_its_outline_at_a_round_corner() {
        use tympan_model::outline::BoxShape;

        let rect = |x0: i32, y0: i32, x1: i32, y1: i32| Rect {
            x0: x0 * 1024,
            y0: y0 * 1024,
            x1: x1 * 1024,
            y1: y1 * 1024,
        };
        let item = |at: Rect| Item {
            role: Role::Box,
            rect: at,
            slot: at,
            parent: None,
            edge: None,
        };
        let (frame, held) = (rect(0, 0, 300, 300), rect(4, 4, 124, 104));
        let scene = Scene {
            canvas: frame,
            clearance: 0,
            items: vec![item(frame), item(held)],
            edges: Vec::new(),
            allows: Vec::new(),
            strokes: Vec::new(),
            groups: Vec::new(),
        };
        let black = Rgb8 { r: 0, g: 0, b: 0 };
        let found = |kind: OpKind| {
            let drawing = Drawing {
                width: frame.x1,
                height: frame.y1,
                background: black,
                ops: vec![
                    Op {
                        item: 0,
                        parts: false,
                        kind: OpKind::Rect {
                            rect: frame,
                            radius: 40 * 1024,
                            fill: None,
                            stroke: None,
                            dash: None,
                            gaps: Vec::new(),
                        },
                    },
                    Op {
                        item: 1,
                        parts: false,
                        kind,
                    },
                ],
            };
            meets::corners(&scene, &drawing)
        };
        let square = OpKind::Rect {
            rect: held,
            radius: 0,
            fill: None,
            stroke: None,
            dash: None,
            gaps: Vec::new(),
        };
        assert_eq!(found(square), [(1, 0)]);
        for shape in [BoxShape::Pill, BoxShape::Oval, BoxShape::Diamond] {
            let outline = OpKind::Outline {
                rect: held,
                shape,
                unit: 1024,
                radius: 0,
                fill: black,
                stroke: None,
                dash: None,
            };
            assert_eq!(found(outline), [], "{shape:?}");
        }
    }
}
