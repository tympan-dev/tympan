//! The colours a figure states in `[colors]`: what is said when one cannot be used, what is said
//! when one is drawn other than written (W011), and the fix for a value written where a name
//! goes ([kit format, "[colors]"]).
//!
//! [kit format, "[colors]"]: https://github.com/tympan-dev/tympan/blob/main/docs/spec/kit.md#colors

use std::collections::{BTreeMap, BTreeSet};

use tympan_kit::{KIT_FILE, Refused};
use tympan_model::diag::{Code, ColorMove, Diagnostic, Fix, Size, Subject};
use tympan_model::figure::{Figure, StatedColor};
use tympan_model::id::Name;
use tympan_model::kit::{Kit, Moved, Rgb8};

use crate::contrast;
use crate::fixes::{apply, assign};

const BLACK: Rgb8 = Rgb8 { r: 0, g: 0, b: 0 };

/// K004 or S024 for an entry of `[colors]` the kit refused.
pub(crate) fn refused(figure: &Figure, entry: &StatedColor, why: &Refused) -> Option<Diagnostic> {
    let name = entry.name.value.as_str();
    let (code, message, at) = match why {
        Refused::NotAColor(message) => (Code::K004, message.clone(), &entry.value),
        Refused::Taken => (
            Code::S024,
            format!(
                "The kit already has a colour '{name}', and a name has one meaning. Give yours \
                 another name."
            ),
            &entry.value,
        ),
    };
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic
        .subjects
        .push(figure.subject(None, &at.path, at.span));
    Some(diagnostic)
}

/// Every colour role a figure names: of boxes, edges, series, reference lines and bands
/// of every kind.
pub(crate) fn named(figure: &Figure) -> BTreeSet<&Name> {
    let boxes = figure.boxes.iter().filter_map(|b| b.look.color.as_ref());
    let edges = figure.edges.iter().filter_map(|e| e.look.color.as_ref());
    let key = figure.decor.key.iter().filter_map(|k| k.color.as_ref());
    let chart = figure.charts().all().iter().flat_map(|chart| {
        let series = chart.series.iter().filter_map(|s| s.color.as_ref());
        let lines = chart.overlays.lines.iter().filter_map(|l| l.color.as_ref());
        let bands = chart.overlays.bands.iter().filter_map(|b| b.color.as_ref());
        let spans = chart.overlays.spans.iter().filter_map(|s| s.color.as_ref());
        let ranges = chart
            .overlays
            .ranges
            .iter()
            .filter_map(|r| r.color.as_ref());
        series.chain(lines).chain(bands).chain(spans).chain(ranges)
    });
    let timeline = figure.timeline().into_iter().flat_map(|timeline| {
        let lanes = timeline.lanes.iter().filter_map(|l| l.color.as_ref());
        let items = timeline.items.iter().filter_map(|i| i.color.as_ref());
        let lines = timeline.lines.iter().filter_map(|l| l.color.as_ref());
        let bands = timeline.bands.iter().filter_map(|b| b.color.as_ref());
        lanes.chain(items).chain(lines).chain(bands)
    });
    boxes
        .chain(edges)
        .chain(key)
        .chain(chart)
        .chain(timeline)
        .map(|c| &c.value)
        .collect()
}

pub(crate) fn hex(c: Rgb8) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

/// The colours the figure names that this theme of the kit draws other than written.
pub(crate) fn moved<'k>(figure: &Figure, kit: &'k Kit) -> Vec<(&'k Name, Moved)> {
    let named = named(figure);
    kit.palette
        .moved
        .iter()
        .filter(|(name, _)| named.contains(name))
        .map(|(name, moved)| (name, *moved))
        .collect()
}

/// The figure, drawn with its source changed, in one theme.
pub(crate) struct Drawn {
    /// Whether the check passed.
    pub(crate) passed: bool,
    /// The line of each colour role in this theme.
    pub(crate) lines: BTreeMap<Name, Rgb8>,
    /// The figure's colours this theme draws other than written.
    pub(crate) moved: Vec<Name>,
    /// How many texts are low in contrast (W002).
    pub(crate) faint: usize,
    /// The canvas.
    pub(crate) canvas: Option<Size>,
}

/// W011 for each colour the figure names that the theme being drawn draws other than written.
/// `drawn` draws a source in one theme.
pub(crate) fn warnings(
    figure: &Figure,
    source: &str,
    kit: &Kit,
    drawn: &dyn Fn(&[u8], &str) -> Option<Drawn>,
) -> Vec<Diagnostic> {
    // The run's own theme first, for the canvas a fix reports.
    let others = kit
        .identity
        .themes
        .iter()
        .filter(|t| **t != kit.identity.theme);
    let themes: Vec<&str> = std::iter::once(&kit.identity.theme)
        .chain(others)
        .map(String::as_str)
        .collect();
    let mut found = Vec::new();
    for (name, Moved { from, to }) in moved(figure, kit) {
        // A move that leaves the colour what it was asks nothing of anyone; the report's
        // `colors` states it.
        if tympan_chart::alike_to_the_eye(from, to) {
            continue;
        }
        let have = contrast::ratio(from, kit.palette.paper);
        // Which way the line went says what was wrong with the value.
        let darker = contrast::ratio(to, BLACK) < contrast::ratio(from, BLACK);
        let end = if darker { "too pale" } else { "too dark" };
        let message = format!(
            "'{name}' ({}) is {end} for a line on the paper of the {} theme, {}.{:02} to 1; its \
             lines are drawn {}.",
            hex(from),
            kit.identity.theme,
            have.saturating_div(100),
            have.checked_rem(100).unwrap_or_default(),
            hex(to),
        );
        let entry = figure.style.colors.iter().find(|c| c.name.value == *name);
        let fix = entry.and_then(|entry| rewrite(source, entry, to, &themes, drawn));
        // Without a fix there is nothing to do, and the warning says so.
        let message = match &fix {
            Some(_) => message,
            None => format!("{message} {}", left(source, name, from, &themes, drawn)),
        };
        let mut diagnostic = Diagnostic::new(Code::W011, message);
        diagnostic.subjects.push(match entry {
            Some(entry) => figure.subject(None, &entry.value.path, entry.value.span),
            None => Subject {
                id: Some(name.to_string()),
                path: Some(format!("colors.{name}")),
                file: KIT_FILE.to_owned(),
                location: None,
            },
        });
        diagnostic.fixes.extend(fix);
        found.push(diagnostic);
    }
    found
}

/// Every colour the figure names that the theme draws other than written, for the report.
pub(crate) fn moves(figure: &Figure, kit: &Kit) -> Vec<ColorMove> {
    moved(figure, kit)
        .into_iter()
        .map(|(name, Moved { from, to })| ColorMove {
            name: name.to_string(),
            written: hex(from),
            drawn: hex(to),
            theme: kit.identity.theme.clone(),
        })
        .collect()
}

/// The W008s of another theme that the report does not have yet, saying which theme.
pub(crate) fn add_alike(found: &mut Vec<Diagnostic>, more: Vec<Diagnostic>, theme: &str) {
    for mut diagnostic in more {
        let known = found
            .iter()
            .any(|had| had.code() == Code::W008 && had.subjects == diagnostic.subjects);
        if diagnostic.code() == Code::W008 && !known {
            diagnostic.message = format!("In the {theme} theme: {}", diagnostic.message);
            found.push(diagnostic);
        }
    }
}

/// Why a colour that was moved may stay as written: the first theme that draws it so.
fn left(
    source: &str,
    name: &Name,
    value: Rgb8,
    themes: &[&str],
    drawn: &dyn Fn(&[u8], &str) -> Option<Drawn>,
) -> String {
    let kept = themes.iter().skip(1).find(|theme| {
        let line = drawn(source.as_bytes(), theme).and_then(|d| d.lines.get(name).copied());
        line.is_some_and(|line| tympan_chart::alike_to_the_eye(line, value))
    });
    match kept {
        Some(theme) => format!(
            "It may be left as it is: the value is kept where it reads, as in the {theme} theme."
        ),
        None => "It may be left as it is: the lines are drawn in a shade that is seen.".to_owned(),
    }
}

/// The drawn line written as the value, offered only if the theme drawn then keeps it and no
/// other theme draws the colour noticeably otherwise than before.
fn rewrite(
    source: &str,
    entry: &StatedColor,
    to: Rgb8,
    themes: &[&str],
    drawn: &dyn Fn(&[u8], &str) -> Option<Drawn>,
) -> Option<Fix> {
    let value = format!("\"{}\"", hex(to));
    let at = &entry.value;
    let edit = assign(source, &at.path, Some(at.span), 0, value.clone())?;
    let edited = apply(source, std::slice::from_ref(&edit))?;
    let name = &entry.name.value;
    let mut canvas = None;
    for (n, &theme) in themes.iter().enumerate() {
        let before = drawn(source.as_bytes(), theme)?;
        let after = drawn(edited.as_bytes(), theme)?;
        let changed = if n == 0 {
            canvas = after.canvas;
            after.moved.contains(name)
        } else {
            let lines = before.lines.get(name).zip(after.lines.get(name));
            !lines.is_some_and(|(a, b)| tympan_chart::alike_to_the_eye(*a, *b))
        };
        if changed || !after.passed || after.faint > before.faint {
            return None;
        }
    }
    let old = edit.old.clone().unwrap_or_default();
    let title = format!("Set {} from {old} to {value}", at.path);
    Some(Fix::tried(title, vec![edit], 0, canvas))
}
