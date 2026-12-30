//! The file of a figure that passed.

use super::*;
use tympan_model::figure::Frames;

/// W014 for a width asked on the command line, unless the figure's own page has said it.
pub(super) fn narrow(
    asked: u32,
    figure: &Figure,
    kit: &Kit,
    placed: &Placed,
    found: &[Diagnostic],
    shown: Option<&Shown>,
) -> Option<Diagnostic> {
    if found.iter().any(|d| d.code() == Code::W014) {
        return None;
    }
    let width = page_units(asked);
    let small = legible::small(
        figure,
        placed,
        width.min(placed.drawing().width),
        kit.typography.min_px,
    )?;
    // Routes are meant to read as the stronger line.
    let thin = kit.edges.default.stroke > kit.boxes.plain.stroke
        && shown.is_some_and(|s| s.route_px.is_some() && s.route_px <= s.border_px);
    Some(small.said(Code::W014, thin))
}

/// A file of a run, and what goes with it.
pub(super) struct Written {
    pub(super) bytes: Vec<u8>,
    pub(super) size: Size,
    /// The files of the frames before the last, when they were asked for.
    pub(super) earlier: Vec<Vec<u8>>,
}

/// The file asked for and, with it, that of each earlier frame: one layout and one snapping
/// serve them all, so that nothing moves from one to the next.
pub(super) fn output(
    (want, paper, every_frame): (Want, bool, bool),
    figure: &Figure,
    kit: &Kit,
    source: &[u8],
    placed: &Placed,
    fonts: &Fonts,
    snapped: Option<raster::Snapped>,
) -> Result<Written, Vec<Diagnostic>> {
    let selectable_text = matches!(
        want,
        Want::SelectableSvg | Want::SelectableSnappedSvg { .. }
    );
    // A snapped or selectable file draws something else than the plain one, so its ids are its own.
    let ids = match want {
        Want::SnappedSvg { .. } => {
            let width = snapped.as_ref().map_or(0, |s| s.size.width.0 >> 10);
            format!("{}@{width}", kit.identity.theme)
        }
        Want::SelectableSnappedSvg { .. } => {
            let width = snapped.as_ref().map_or(0, |s| s.size.width.0 >> 10);
            format!("{}@{width}+selectable", kit.identity.theme)
        }
        Want::SelectableSvg => format!("{}+selectable", kit.identity.theme),
        Want::Svg
        | Want::Bare(_)
        | Want::Png { .. }
        | Want::Gif { .. }
        | Want::ReportOnly
        | Want::Check { .. }
        | Want::Plan => kit.identity.theme.clone(),
    };
    let svg = |drawing: &Drawing, ids: &str| {
        draw(
            figure,
            kit,
            source,
            ids,
            (drawing, paper, selectable_text),
            fonts,
        )
        .map_err(|why| vec![of_file(&figure.source.name, Code::I001, why)])
    };
    // The frames before the last: what of the whole drawing has appeared by each.
    let stated = Frames::in_figure(figure);
    let of: Vec<u8> = stated.as_ref().map_or_else(Vec::new, |revealed| {
        placed
            .items()
            .iter()
            .map(|item| revealed.of(item))
            .collect()
    });
    let count = stated.as_ref().map_or(1, Frames::count);
    let part = |whole: &Drawing, frame| (frame, frames::drawing_of(whole, &of, frame));
    let before = |whole: &Drawing| -> Vec<(u8, Drawing)> {
        let count = if every_frame { count } else { 1 };
        (1..count).map(|frame| part(whole, frame)).collect()
    };
    let drawn = |whole: &Drawing, size: Size| {
        // Their ids are their own, so that the frames can stand in one page.
        let earlier = before(whole)
            .iter()
            .map(|(frame, part)| svg(part, &format!("{ids}#{frame}")))
            .collect::<Result<_, _>>()?;
        Ok(Written {
            bytes: svg(whole, &ids)?,
            size,
            earlier,
        })
    };
    let canvas = placed.scene().canvas;
    match (want, snapped) {
        (Want::Png { .. }, Some(mut snapped)) => {
            let bytes = raster::raster(figure, placed, (&snapped, paper), fonts)?;
            let mut earlier = Vec::new();
            for (_, part) in before(&snapped.drawing) {
                snapped.drawing = part;
                earlier.push(raster::raster(figure, placed, (&snapped, paper), fonts)?);
            }
            Ok(Written {
                bytes,
                size: snapped.size,
                earlier,
            })
        }
        (Want::Gif { .. }, Some(snapped)) => {
            let bytes = if stated.is_some() {
                let frames: Vec<Drawing> = (1..=count)
                    .map(|frame| part(&snapped.drawing, frame).1)
                    .collect();
                raster::stepped(figure, &frames, fonts)?
            } else {
                raster::animation(figure, placed, &snapped, fonts)?
            };
            Ok(Written {
                bytes,
                size: snapped.size,
                earlier: Vec::new(),
            })
        }
        (Want::SnappedSvg { .. } | Want::SelectableSnappedSvg { .. }, Some(snapped)) => {
            drawn(&snapped.drawing, snapped.size)
        }
        (Want::Svg | Want::SelectableSvg, None) => {
            let size = Size {
                width: Units(canvas.x1),
                height: Units(canvas.y1),
            };
            drawn(placed.drawing(), size)
        }
        _ => Err(vec![of_file(
            &figure.source.name,
            Code::I001,
            "The checked drawing does not match the requested file.".to_owned(),
        )]),
    }
}

/// A drawing of the figure as SVG.
pub(super) fn draw(
    figure: &Figure,
    kit: &Kit,
    source: &[u8],
    variant: &str,
    (drawing, paper, selectable_text): (&Drawing, bool, bool),
    fonts: &Fonts,
) -> Result<Vec<u8>, String> {
    // A chart's picture depends on its data too.
    let mut of = source.to_vec();
    for chart in figure.charts().all() {
        of.extend(format!("{:?}{:?}", chart.x.values, chart.series).into_bytes());
    }
    let prefix = id_prefix(&of, &kit.identity.digest, variant);
    let options = SvgOptions {
        title: written(figure.header.title.as_ref()),
        desc: written(figure.header.alt.as_ref()),
        id_prefix: &prefix,
        paper,
        selectable_text,
    };
    svg(drawing, fonts, &options).map_err(|error| format!("The SVG could not be written: {error}."))
}

/// The text of an optional value, empty when absent.
pub(super) fn written(value: Option<&Located<String>>) -> &str {
    value.map_or("", |v| v.value.as_str())
}

/// A prefix for the ids of the SVG, from what is drawn: FNV-1a over the source, the kit's
/// digest and the theme, with the width of a snapped file.
pub(super) fn id_prefix(source: &[u8], digest: &str, theme: &str) -> String {
    let parts = [source, digest.as_bytes(), theme.as_bytes()];
    let hash = parts
        .iter()
        .flat_map(|part| part.iter().chain([&0]))
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    format!("t{hash:016x}")
}
