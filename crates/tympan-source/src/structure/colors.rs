//! `[colors]`, and the parts a figure starts from.

use toml::de::DeTable;
use tympan_model::diag::Code;
use tympan_model::figure::{FigureParts, Grid, StatedColor};
use tympan_model::id::Name;
use tympan_model::span::{LineIndex, Located, Span};

use crate::areas::{self};
use crate::read::{Node, bad_name, entries, kind};
use crate::sink::Sink;

/// The most entries of `[colors]`.
const MAX_COLORS: usize = 64;

/// `[colors]`: names and the values they stand for. The values are the kit's to read.
pub(crate) fn colors(sink: &mut Sink, section: Option<Node<'_, '_>>) -> Vec<StatedColor> {
    let mut out = Vec::new();
    let Some(node) = section else {
        return out;
    };
    let Some(table) = node.value.as_table() else {
        sink.error(Code::S004, None, Some("colors"), node.span, || {
            format!("colors must be a table [colors], not {}.", kind(node.value))
        });
        return out;
    };
    let entries = entries(table);
    if entries.len() > MAX_COLORS {
        let many = entries.len();
        sink.whole_file(
            Code::S016,
            format!("[colors] has {many} entries; at most {MAX_COLORS} are accepted."),
        );
        return out;
    }
    for (key, span, value) in entries {
        let path = format!("colors.{key}");
        let Some(name) = Name::new(key) else {
            sink.error(Code::S005, Some(key), Some(&path), span, || {
                bad_name(&path, key)
            });
            continue;
        };
        let Some(text) = value.value.as_str() else {
            sink.error(Code::S004, Some(key), Some(&path), value.span, || {
                if value.value.as_table().is_some() {
                    format!(
                        "{path} is one colour, a string. For a colour of its own in each theme, \
                         write [theme.<name>.color.{key}] in a kit."
                    )
                } else {
                    format!("{path} must be a string, not {}.", kind(value.value))
                }
            });
            continue;
        };
        out.push(StatedColor {
            name: Located::new(name, span, path.clone()),
            value: Located::new(text.to_owned(), value.span, path),
        });
    }
    out
}

/// `[colors]` as a source writes it.
#[derive(Default)]
pub struct Written {
    /// Each name and value.
    pub entries: Vec<(String, String)>,
    /// The byte after which another entry goes; `None` for a source without the table.
    pub after: Option<usize>,
}

/// The `[colors]` of a source. `None` for a source that is not TOML.
#[must_use]
pub fn stated_colors(source: &str) -> Option<Written> {
    let root = DeTable::parse(source).ok()?;
    let top = entries(root.get_ref());
    let Some((_, _, node)) = top.iter().find(|(k, _, _)| *k == "colors") else {
        return Some(Written::default());
    };
    let table = entries(node.value.as_table()?);
    let last = table.iter().map(|(_, _, value)| value.span.end()).max();
    let after = last.unwrap_or_else(|| node.span.end());
    let pairs = table
        .iter()
        .filter_map(|(key, _, value)| Some(((*key).to_owned(), value.value.as_str()?.to_owned())))
        .collect();
    Some(Written {
        entries: pairs,
        after: Some(after),
    })
}

/// The parts of a figure before its tables are read: the file, and an empty grid.
pub(super) fn blank(source: &str, file: &str) -> Option<FigureParts> {
    // The figure's grid until its own has been read.
    let blank = areas::nothing(Span::default(), "figure.areas".to_owned())?;
    Some(FigureParts {
        file: file.to_owned(),
        lines: LineIndex::new(source),
        title: None,
        subtitle: None,
        alt: None,
        kit: None,
        theme: None,
        edge_color: None,
        grid: Grid::new(blank.areas),
        boxes: Vec::new(),
        edges: Vec::new(),
        zones: Vec::new(),
        callouts: Vec::new(),
        key: Vec::new(),
        key_card: Default::default(),
        allows: Vec::new(),
        warning_allows: Vec::new(),
        target: None,
        math: false,
        colors: Vec::new(),
        wrap: None,
        flow: None,
        imports: Vec::new(),
        shapes: Default::default(),
        imports_digest: String::new(),
    })
}
