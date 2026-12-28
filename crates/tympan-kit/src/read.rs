//! Reading `kit.toml` into the model's kit ([source and kit RFC, "A kit"]). Every fault is
//! collected, so one run reports them all.
//!
//! [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit

use std::collections::{BTreeMap, BTreeSet};
use tympan_model::outline::BoxShape;

use toml::{Table, Value};
use tympan_model::diag::{Code, Diagnostic, Location, Subject};
use tympan_model::geom::{Insets, Point, Rect};
use tympan_model::id::Name;
use tympan_model::kit::{
    ArrowHead, BorderStyle, BoxRoleStyle, BoxStyle, ColorRole, EdgeStyle, Feature, FontData,
    FontId, Kit, KitParts, MathFace, Moved, Ports, Rgb8, RoleStyles, SequenceStyle, Spacing,
    Symbol, TableStyle, TextRoles, TextStyle, TimelineStyle,
};
use tympan_model::near;
use tympan_model::span::{LineIndex, Span};

use toml::de::{DeTable, DeValue};

use crate::color::{self, Color, Rule};
use crate::sha256::{Sha256, hex_digest};
use crate::symbol;
use crate::{BUILTIN_NAME, Builtin, KIT_FILE, KIT_VERSION, KitFiles, known_good};

/// Sub-units in one scene unit ([kernel RFC, "Numbers"]): the kernel's `SUBUNITS_PER_UNIT`,
/// repeated because a stage crate does not depend on the kernel.
///
/// [kernel RFC, "Numbers"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#numbers
const SUBUNITS: i64 = 1024;
/// The largest length a kit may state, in thousandths of a scene unit.
const LENGTH_LIMIT_MILLI: i64 = 16_384_000;
/// An arrowhead that is not given a size is this many strokes long and wide.
const HEAD_LENGTH_MILLI: i64 = 6000;
const HEAD_WIDTH_MILLI: i64 = 5000;

/// The faults found so far.
struct Faults {
    out: Vec<Diagnostic>,
    /// The faults that are about a key itself, not its value, by their place in `out`.
    keys: BTreeSet<usize>,
}

impl Faults {
    fn add(&mut self, code: Code, path: &str, message: String) {
        self.at(code, path, None, message);
    }

    fn at(&mut self, code: Code, path: &str, location: Option<Location>, message: String) {
        let mut diagnostic = Diagnostic::new(code, message);
        diagnostic.subjects.push(Subject {
            id: None,
            path: (!path.is_empty()).then(|| path.to_owned()),
            file: KIT_FILE.to_owned(),
            location,
        });
        self.out.push(diagnostic);
    }

    /// A fault of the file's shape: it is not a version 1 kit.
    fn shape(&mut self, path: &str, message: String) {
        self.add(
            Code::K005,
            path,
            format!("not a version {KIT_VERSION} kit: {message}"),
        );
    }
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::String(_) => "a string",
        Value::Integer(_) => "an integer",
        Value::Float(_) => "a number",
        Value::Boolean(_) => "a boolean",
        Value::Datetime(_) => "a date",
        Value::Array(_) => "an array",
        Value::Table(_) => "a table",
    }
}

/// One table of the file with its path, so that every read can name what it read.
#[derive(Clone, Copy)]
struct Node<'a> {
    table: &'a Table,
    path: &'a str,
}

impl<'a> Node<'a> {
    fn path_of(&self, key: &str) -> String {
        join(self.path, key)
    }

    /// Reports every key that is not one of `known`.
    fn only(&self, faults: &mut Faults, known: &[&str]) {
        for key in self.table.keys() {
            if !known.contains(&key.as_str()) {
                faults.keys.insert(faults.out.len());
                let meant = near::only(key, known.iter().copied()).map_or_else(
                    || ".".to_owned(),
                    |near| format!("; did you mean `{near}`?"),
                );
                let all: Vec<String> = known.iter().map(|k| format!("`{k}`")).collect();
                faults.shape(
                    &self.path_of(key),
                    format!("unknown key `{key}`{meant} Valid keys: {}.", all.join(", ")),
                );
            }
        }
    }

    fn required(&self, faults: &mut Faults, key: &str) -> Option<&'a Value> {
        let value = self.table.get(key);
        if value.is_none() {
            faults.shape(&self.path_of(key), format!("`{key}` is missing"));
        }
        value
    }

    fn wrong(&self, faults: &mut Faults, key: &str, value: &Value, wanted: &str) {
        faults.shape(
            &self.path_of(key),
            format!("`{key}` is {}, expected {wanted}", kind(value)),
        );
    }

    /// The tables under `key`, by name: `[text.box]`, `[text.note]`. Absent, none.
    fn children(&self, faults: &mut Faults, key: &str) -> Vec<(&'a str, &'a Table)> {
        let mut out = Vec::new();
        match self.table.get(key) {
            None => {}
            Some(Value::Table(table)) => {
                for (name, value) in table {
                    if let Value::Table(child) = value {
                        out.push((name.as_str(), child));
                    } else {
                        faults.shape(
                            &join(&self.path_of(key), name),
                            format!("`{name}` is {}, expected a table", kind(value)),
                        );
                    }
                }
            }
            Some(other) => self.wrong(faults, key, other, "a table"),
        }
        out
    }

    fn child(&self, faults: &mut Faults, key: &str) -> Option<&'a Table> {
        let value = self.required(faults, key)?;
        let table = value.as_table();
        if table.is_none() {
            self.wrong(faults, key, value, "a table");
        }
        table
    }

    fn text(&self, faults: &mut Faults, key: &str) -> Option<&'a str> {
        let value = self.required(faults, key)?;
        let text = value.as_str();
        if text.is_none() {
            self.wrong(faults, key, value, "a string");
        }
        text
    }

    fn optional_text(&self, faults: &mut Faults, key: &str) -> Option<&'a str> {
        self.table.get(key).and_then(|_| self.text(faults, key))
    }

    fn flag(&self, faults: &mut Faults, key: &str) -> bool {
        match self.table.get(key) {
            None => false,
            Some(Value::Boolean(flag)) => *flag,
            Some(other) => {
                self.wrong(faults, key, other, "true or false");
                false
            }
        }
    }

    /// A length in scene units as sub-units, at least `least` thousandths of a unit.
    fn length(&self, faults: &mut Faults, key: &str, least: i64) -> Option<i32> {
        let value = self.required(faults, key)?;
        length_of(faults, &self.path_of(key), key, value, least)
    }

    fn length_or(&self, faults: &mut Faults, key: &str, least: i64, default: i32) -> Option<i32> {
        match self.table.get(key) {
            None => Some(default),
            Some(_) => self.length(faults, key, least),
        }
    }

    /// A multiplier in thousandths, at least zero; absent, the default.
    fn factor_milli(&self, faults: &mut Faults, key: &str, default: i64) -> Option<i64> {
        let Some(value) = self.table.get(key) else {
            return Some(default);
        };
        let milli = milli_of(value).filter(|m| (0..=LENGTH_LIMIT_MILLI).contains(m));
        if milli.is_none() {
            faults.shape(
                &self.path_of(key),
                format!("`{key}` must be a number from 0 with at most three decimal places"),
            );
        }
        milli
    }

    /// One to four lengths in the order of CSS: all; vertical, horizontal; top, right, bottom,
    /// left.
    fn insets(&self, faults: &mut Faults, key: &str) -> Option<Insets> {
        let value = self.required(faults, key)?;
        let path = self.path_of(key);
        let values: Vec<&Value> = if let Value::Array(items) = value {
            items.iter().collect()
        } else {
            vec![value]
        };
        let sides: Vec<Option<i32>> = values
            .iter()
            .map(|v| length_of(faults, &path, key, v, 0))
            .collect();
        let sides: Vec<i32> = sides.into_iter().collect::<Option<_>>()?;
        match *sides.as_slice() {
            [all] => Some(Insets {
                top: all,
                right: all,
                bottom: all,
                left: all,
            }),
            [vertical, horizontal] => Some(Insets {
                top: vertical,
                right: horizontal,
                bottom: vertical,
                left: horizontal,
            }),
            [top, right, bottom, left] => Some(Insets {
                top,
                right,
                bottom,
                left,
            }),
            _ => {
                faults.shape(&path, format!("`{key}` takes one, two or four lengths"));
                None
            }
        }
    }
}

/// A number as thousandths, when it has at most three decimal places and a sane size.
fn milli_of(value: &Value) -> Option<i64> {
    let milli = if let Value::Integer(whole) = value {
        whole.checked_mul(1000)?
    } else {
        decimal_milli(value.as_float()?)?
    };
    (milli.checked_abs()? <= LENGTH_LIMIT_MILLI).then_some(milli)
}

/// A float as thousandths, read from the shortest decimal that gives it back: what the author
/// wrote. `None` for more than three decimal places, and for what is not a plain number.
fn decimal_milli(number: f64) -> Option<i64> {
    let text = format!("{number}");
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.as_str()),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    if whole.len() > 9 || fraction.len() > 3 {
        return None;
    }
    let thousandths: i64 = format!("{fraction:0<3}").parse().ok()?;
    let magnitude = whole
        .parse::<i64>()
        .ok()?
        .checked_mul(1000)?
        .checked_add(thousandths)?;
    if negative {
        magnitude.checked_neg()
    } else {
        Some(magnitude)
    }
}

/// Thousandths of a unit as sub-units, when that is exact.
fn subunits_of(milli: i64) -> Option<i32> {
    let scaled = milli.checked_mul(SUBUNITS)?;
    if scaled.checked_rem(1000)? != 0 {
        return None;
    }
    i32::try_from(scaled.checked_div(1000)?).ok()
}

fn length_of(faults: &mut Faults, path: &str, key: &str, value: &Value, least: i64) -> Option<i32> {
    let length = milli_of(value)
        .filter(|&m| m >= least)
        .and_then(subunits_of);
    if length.is_none() {
        let range = match least {
            i64::MIN => "a length",
            0 => "a length of 0 or more",
            _ => "a length above 0",
        };
        let meant = milli_of(value)
            .filter(|&m| m >= least && subunits_of(m).is_none())
            .and_then(rounded)
            .filter(|&m| m >= least)
            .map_or_else(|| ".".to_owned(), |m| format!("; write `{}`", decimal(m)));
        faults.shape(
            path,
            format!("`{key}` must be {range} in scene units that is a multiple of 0.125{meant}"),
        );
    }
    length
}

/// The multiple of 0.125 nearest to `milli` thousandths, in thousandths.
fn rounded(milli: i64) -> Option<i64> {
    milli.checked_add(62)?.div_euclid(125).checked_mul(125)
}

/// Thousandths written as a TOML number.
fn decimal(milli: i64) -> String {
    let sign = if milli < 0 { "-" } else { "" };
    let milli = milli.unsigned_abs();
    let whole = milli.checked_div(1000).unwrap_or(0);
    let part = format!("{:03}", milli.checked_rem(1000).unwrap_or(0));
    match part.trim_end_matches('0') {
        "" => format!("{sign}{whole}"),
        part => format!("{sign}{whole}.{part}"),
    }
}

/// A relative path that stays inside the kit.
fn inside(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// A font the file names, loaded and checked.
struct Fonts {
    ids: BTreeMap<String, FontId>,
    data: Vec<FontData>,
}

fn fonts(faults: &mut Faults, root: Node<'_>, files: &dyn KitFiles, hash: &mut Sha256) -> Fonts {
    let mut out = Fonts {
        ids: BTreeMap::new(),
        data: Vec::new(),
    };
    for (name, table) in root.children(faults, "font") {
        let path = join("font", name);
        let node = Node { table, path: &path };
        node.only(faults, &["file", "sha256"]);
        if Name::new(name).is_none() {
            faults.shape(&path, format!("`{name}` is not a name ([a-z][a-z0-9_-]*)"));
        }
        let file = node.text(faults, "file");
        // A font is never read without its digest; one whose file is there is told it.
        if let Some(file) = file
            && !table.contains_key("sha256")
            && inside(file)
            && let Some(bytes) = files.read(file)
        {
            let found = hex_digest(&bytes);
            faults.add(
                Code::K005,
                &node.path_of("sha256"),
                format!(
                    "`sha256` is missing: `{file}` has SHA-256 {found}; add `sha256 = \"{found}\"`."
                ),
            );
            continue;
        }
        let digest = node.text(faults, "sha256");
        let (Some(file), Some(digest)) = (file, digest) else {
            continue;
        };
        let bytes = if inside(file) { files.read(file) } else { None };
        let Some(bytes) = bytes else {
            faults.add(
                Code::K001,
                &node.path_of("file"),
                format!("the kit has no file `{file}`"),
            );
            continue;
        };
        if !known_good(file, &bytes, digest)
            && let found = hex_digest(&bytes)
            && !found.eq_ignore_ascii_case(digest)
        {
            faults.add(
                Code::K002,
                &node.path_of("sha256"),
                format!("`{file}` has SHA-256 {found}, the kit says {digest}; write `{found}`."),
            );
            continue;
        }
        add_file(hash, file, &bytes);
        let id = FontId(out.data.len());
        out.ids.insert(name.to_owned(), id);
        out.data.push(FontData { id, bytes });
    }
    out
}

fn add_file(hash: &mut Sha256, path: &str, bytes: &[u8]) {
    hash.update(path.as_bytes());
    hash.update(&[0]);
    hash.update(&u64::try_from(bytes.len()).unwrap_or(u64::MAX).to_be_bytes());
    hash.update(bytes);
}

fn feature(text: &str) -> Option<Feature> {
    match text.split_once('=') {
        None => Feature::new(text, 1),
        Some((tag, value)) => Feature::new(tag, value.parse().ok()?),
    }
}

fn text_style(faults: &mut Faults, node: Node<'_>, fonts: &Fonts) -> Option<TextStyle> {
    node.only(
        faults,
        &[
            "font",
            "size",
            "weight",
            "optical_size",
            "tracking",
            "features",
            "line_height",
            "uppercase",
            "wrap_width",
            "fallbacks",
            "mono",
            "italic",
        ],
    );
    let lookup_font = |faults: &mut Faults, key: &str, name: &str| {
        let id = fonts.ids.get(name).copied();
        if id.is_none() {
            let meant = near::ending(name, fonts.ids.keys().map(String::as_str));
            faults.add(
                Code::K003,
                &node.path_of(key),
                format!("the kit has no font `{name}`{meant}"),
            );
        }
        id
    };
    let font = node
        .text(faults, "font")
        .and_then(|name| lookup_font(faults, "font", name));
    let size = node.length(faults, "size", 1);
    let weight = node.required(faults, "weight").and_then(|value| {
        let weight = value
            .as_integer()
            .and_then(|w| u16::try_from(w).ok())
            .filter(|w| (1..=1000).contains(w));
        if weight.is_none() {
            faults.shape(
                &node.path_of("weight"),
                "`weight` must be a whole number from 1 to 1000".to_owned(),
            );
        }
        weight
    });
    let optical_size = match node.table.get("optical_size") {
        None => Some(None),
        Some(_) => node.length(faults, "optical_size", 1).map(Some),
    };
    let tracking = node.length_or(faults, "tracking", i64::MIN, 0);
    let line_height = node.length(faults, "line_height", 1);
    let uppercase = node.flag(faults, "uppercase");
    let wrap_width = match node.table.get("wrap_width") {
        None => Some(None),
        Some(_) => node.length(faults, "wrap_width", 1).map(Some),
    };
    let mut fallbacks = Vec::new();
    let mut fallbacks_ok = true;
    match node.table.get("fallbacks") {
        None => {}
        Some(Value::Array(items)) => {
            for item in items {
                match item.as_str() {
                    Some(name) => match lookup_font(faults, "fallbacks", name) {
                        Some(id) => fallbacks.push(id),
                        None => fallbacks_ok = false,
                    },
                    None => {
                        fallbacks_ok = false;
                        faults.shape(
                            &node.path_of("fallbacks"),
                            "`fallbacks` must be an array of font names".to_owned(),
                        );
                    }
                }
            }
        }
        Some(other) => {
            fallbacks_ok = false;
            node.wrong(faults, "fallbacks", other, "an array of font names");
        }
    }
    let mono = match node.table.get("mono") {
        None => Some(None),
        Some(_) => node
            .text(faults, "mono")
            .and_then(|name| lookup_font(faults, "mono", name))
            .map(Some),
    };
    let italic = match node.table.get("italic") {
        None => Some(None),
        Some(_) => node
            .text(faults, "italic")
            .and_then(|name| lookup_font(faults, "italic", name))
            .map(Some),
    };
    let mut features = Vec::new();
    let mut features_ok = true;
    match node.table.get("features") {
        None => {}
        Some(Value::Array(items)) => {
            for item in items {
                match item.as_str().and_then(feature) {
                    Some(feature) => features.push(feature),
                    None => {
                        features_ok = false;
                        faults.shape(
                            &node.path_of("features"),
                            "a feature is a four-letter tag, or `tag=value`: \"kern\", \"liga=0\""
                                .to_owned(),
                        );
                    }
                }
            }
        }
        Some(other) => {
            features_ok = false;
            node.wrong(faults, "features", other, "an array of strings");
        }
    }
    Some(TextStyle {
        font: font?,
        size: size?,
        weight: weight?,
        optical_size: optical_size?,
        tracking: tracking?,
        features: features_ok.then_some(features)?,
        line_height: line_height?,
        uppercase,
        wrap_width: wrap_width?,
        fallbacks: fallbacks_ok.then_some(fallbacks)?,
        mono: mono?,
        italic: italic?,
    })
}

/// `[math]`: which of the kit's fonts sets math, and the least size of a script.
fn math_face(faults: &mut Faults, node: Node<'_>, fonts: &Fonts) -> Option<MathFace> {
    node.only(faults, &["font", "smallest"]);
    let font = node.text(faults, "font").and_then(|name| {
        let id = fonts.ids.get(name).copied();
        if id.is_none() {
            faults.add(
                Code::K003,
                &node.path_of("font"),
                format!("the kit has no font `{name}`"),
            );
        }
        id
    });
    let smallest = node.length(faults, "smallest", 1);
    Some(MathFace {
        font: font?,
        smallest: smallest?,
    })
}

/// The most symbols a kit may have, which bounds the work of reading one.
const MOST_SYMBOLS: usize = 256;

/// `bounds = [x, y, width, height]`, as the rectangle.
fn bounds(faults: &mut Faults, node: Node<'_>) -> Option<Rect> {
    let value = node.required(faults, "bounds")?;
    let path = node.path_of("bounds");
    let sides: Option<Vec<i32>> = value.as_array().and_then(|items| {
        items
            .iter()
            .map(|v| milli_of(v).and_then(subunits_of))
            .collect()
    });
    let rect = match sides.as_deref() {
        Some(&[x, y, width, height]) if width > 0 && height > 0 => x
            .checked_add(width)
            .zip(y.checked_add(height))
            .map(|(x1, y1)| Rect {
                x0: x,
                y0: y,
                x1,
                y1,
            }),
        _ => None,
    };
    if rect.is_none() {
        faults.shape(
            &path,
            "`bounds` is [x, y, width, height]: four exact lengths, the last two above 0"
                .to_owned(),
        );
    }
    rect
}

/// `ports = { n = [x, y], e = ..., s = ..., w = ... }`, each inside the bounds.
fn ports(faults: &mut Faults, node: Node<'_>, bounds: Option<Rect>) -> Option<Ports> {
    let table = node.child(faults, "ports")?;
    let path = node.path_of("ports");
    let sides = Node { table, path: &path };
    sides.only(faults, &["n", "e", "s", "w"]);
    let mut port = |key: &str| {
        let value = sides.required(faults, key)?;
        let at = value.as_array().and_then(|items| match items.as_slice() {
            [x, y] => Some(Point {
                x: milli_of(x).and_then(subunits_of)?,
                y: milli_of(y).and_then(subunits_of)?,
            }),
            _ => None,
        });
        let inside = at.filter(|p| {
            bounds.is_none_or(|b| (b.x0..=b.x1).contains(&p.x) && (b.y0..=b.y1).contains(&p.y))
        });
        if inside.is_none() {
            faults.shape(
                &sides.path_of(key),
                format!("port `{key}` is [x, y] inside the symbol's bounds"),
            );
        }
        inside
    };
    let (n, e, s, w) = (port("n"), port("e"), port("s"), port("w"));
    Some(Ports {
        n: n?,
        e: e?,
        s: s?,
        w: w?,
    })
}

/// `[symbol.<name>]`: the file read and every byte of it accounted for.
fn symbols(
    faults: &mut Faults,
    root: Node<'_>,
    files: &dyn KitFiles,
    hash: &mut Sha256,
) -> Option<BTreeMap<Name, Symbol>> {
    let tables = root.children(faults, "symbol");
    if tables.len() > MOST_SYMBOLS {
        faults.shape(
            "symbol",
            format!("a kit has at most {MOST_SYMBOLS} symbols"),
        );
        return None;
    }
    let mut out = BTreeMap::new();
    let mut ok = true;
    for (name, table) in tables {
        let path = join("symbol", name);
        let node = Node { table, path: &path };
        node.only(faults, &["file", "bounds", "ports"]);
        let key = Name::new(name);
        if key.is_none() {
            faults.shape(&path, format!("`{name}` is not a name ([a-z][a-z0-9_-]*)"));
        }
        let file = node.text(faults, "file");
        let bounds = bounds(faults, node);
        let ports = ports(faults, node, bounds);
        let bytes = file.and_then(|file| {
            let bytes = if inside(file) { files.read(file) } else { None };
            match &bytes {
                Some(bytes) => add_file(hash, file, bytes),
                None => faults.add(
                    Code::K001,
                    &node.path_of("file"),
                    format!("the kit has no file `{file}`"),
                ),
            }
            bytes.map(|bytes| (file, bytes))
        });
        let shapes = bytes.zip(bounds).and_then(|((file, bytes), bounds)| {
            symbol::read(&bytes, bounds)
                .map_err(|why| {
                    faults.add(
                        Code::K007,
                        &node.path_of("file"),
                        format!("`{file}`: {why}"),
                    );
                })
                .ok()
        });
        match (key, bounds, ports, shapes) {
            (Some(key), Some(bounds), Some(ports), Some(shapes)) => {
                out.insert(
                    key,
                    Symbol {
                        bounds,
                        ports,
                        shapes,
                    },
                );
            }
            _ => ok = false,
        }
    }
    ok.then_some(out)
}

/// A box style whose colour is still a name: each theme has its own colours.
struct BoxSpec {
    path: String,
    style: BoxStyle,
    color: Option<String>,
}

fn box_style(faults: &mut Faults, node: Node<'_>) -> Option<BoxSpec> {
    node.only(
        faults,
        &[
            "radius",
            "stroke",
            "padding",
            "color",
            "heading_gap",
            "shape",
            "widths",
        ],
    );
    let radius = node.length(faults, "radius", 0);
    let stroke = node.length(faults, "stroke", 0);
    let padding = node.insets(faults, "padding");
    let heading_gap = node.length_or(faults, "heading_gap", 0, 0);
    let color = node.optional_text(faults, "color").map(str::to_owned);
    let shape = shape(faults, node, padding, stroke);
    let widths = widths(faults, node);
    // A shape has its own outline and asks its own least padding; rounded corners must clear text.
    if let (Some(shape), Some(padding), Some(radius), Some(stroke)) =
        (shape, padding, radius, stroke)
    {
        let check_padding = match shape {
            BoxShape::Rectangle | BoxShape::Person => Some(padding),
            BoxShape::Document => Some(Insets {
                bottom: radius,
                ..padding
            }),
            BoxShape::Cylinder
            | BoxShape::Hexagon
            | BoxShape::Queue
            | BoxShape::Diamond
            | BoxShape::Pill
            | BoxShape::Oval
            | BoxShape::Circle
            | BoxShape::Cloud
            | BoxShape::Text => None,
        };
        if let Some(least) = check_padding.and_then(|p| p.past_corner(radius, stroke)) {
            faults.add(
                Code::K009,
                &node.path_of("padding"),
                format!(
                    "The round corner of this box style reaches into its padding; write `{}` \
                     or more, or a smaller radius.",
                    least.written()
                ),
            );
        }
    }
    Some(BoxSpec {
        path: node.path.to_owned(),
        style: BoxStyle {
            radius: radius?,
            stroke: stroke?,
            dash: None,
            padding: padding?,
            color: None,
            heading_gap: heading_gap?,
            shape: shape?,
            widths: widths?,
        },
        color,
    })
}

/// `widths = [96, 128, 160, 208, 272]`: even positive whole scene units, strictly ascending;
/// absent or empty disables quantized widths.
fn widths(faults: &mut Faults, node: Node<'_>) -> Option<Vec<i32>> {
    let Some(value) = node.table.get("widths") else {
        return Some(Vec::new());
    };
    let path = node.path_of("widths");
    let Some(items) = value.as_array() else {
        node.wrong(
            faults,
            "widths",
            value,
            "an array of even positive whole numbers",
        );
        return None;
    };
    let max_units = LENGTH_LIMIT_MILLI.checked_div(1000).unwrap_or(0);
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let valid = item
            .as_integer()
            .filter(|&n| n > 0 && n.checked_rem(2) == Some(0) && n <= max_units)
            .and_then(|n| n.checked_mul(SUBUNITS))
            .and_then(|n| i32::try_from(n).ok());
        let Some(w) = valid else {
            faults.shape(
                &path,
                "`widths` must be strictly ascending even positive whole numbers".to_owned(),
            );
            return None;
        };
        if let Some(&prev) = out.last()
            && w <= prev
        {
            faults.shape(
                &path,
                "`widths` must be strictly ascending even positive whole numbers".to_owned(),
            );
            return None;
        }
        out.push(w);
    }
    Some(out)
}

/// `shape = "cylinder"`: absent, a rectangle. The padding leaves the outline's ends and the
/// border their room, so that no text touches either.
fn shape(
    faults: &mut Faults,
    node: Node<'_>,
    padding: Option<Insets>,
    stroke: Option<i32>,
) -> Option<BoxShape> {
    let Some(name) = node.optional_text(faults, "shape") else {
        return Some(BoxShape::Rectangle);
    };
    let Some(shape) = BoxShape::from_name(name) else {
        let names: Vec<&str> = BoxShape::names().collect();
        faults.shape(
            &node.path_of("shape"),
            format!("`shape` is one of {}", names.join(", ")),
        );
        return None;
    };
    let (padding, stroke, room) = (padding?, stroke?, shape.room());
    if shape == BoxShape::Text && stroke != 0 {
        faults.shape(
            &node.path_of("stroke"),
            "a text has no border: its `stroke` is 0".to_owned(),
        );
        return None;
    }
    // A box that asks for an outline has to get one.
    let named = node.path.rsplit('.').next().unwrap_or_default();
    let outlined = ["plain", "container"].contains(&named)
        || BoxShape::from_name(named).is_some_and(|its| its != BoxShape::Text);
    if shape == BoxShape::Text && outlined {
        faults.shape(
            &node.path_of("shape"),
            format!("the box style `{named}` has an outline: it is no text"),
        );
        return None;
    }
    let fits = |side: i32, least: i32| least == 0 || side >= least.saturating_add(stroke);
    if fits(padding.top, room.top)
        && fits(padding.right, room.right)
        && fits(padding.bottom, room.bottom)
        && fits(padding.left, room.left)
    {
        Some(shape)
    } else {
        let units = |v: i32| v.saturating_add(stroke) >> 10;
        let least = |v: i32| if v == 0 { 0 } else { units(v) };
        faults.shape(
            &node.path_of("padding"),
            format!(
                "the padding of a {name} is at least [{}, {}, {}, {}]",
                least(room.top),
                least(room.right),
                least(room.bottom),
                least(room.left)
            ),
        );
        None
    }
}

/// `dash = [on, off]`: two lengths above 0; absent, the line is solid.
fn dash(faults: &mut Faults, node: Node<'_>) -> Option<Option<(i32, i32)>> {
    let Some(value) = node.table.get("dash") else {
        return Some(None);
    };
    let path = node.path_of("dash");
    let values: Vec<&Value> = if let Value::Array(items) = value {
        items.iter().collect()
    } else {
        Vec::new()
    };
    let &[on, off] = values.as_slice() else {
        faults.shape(&path, "`dash` is two lengths, [dash, gap]".to_owned());
        return None;
    };
    let on = length_of(faults, &path, "dash", on, 1);
    let off = length_of(faults, &path, "dash", off, 1);
    Some(Some((on?, off?)))
}

/// `[border.<name>]`: what a box's `border` makes of the border of its style.
fn border_style(faults: &mut Faults, node: Node<'_>) -> Option<BorderStyle> {
    node.only(faults, &["stroke", "dash"]);
    let dash = dash(faults, node);
    let stroke = match node.table.get("stroke") {
        Some(_) => node.length(faults, "stroke", 1).map(Some),
        None => Some(None),
    };
    Some(BorderStyle {
        stroke: stroke?,
        dash: dash?,
    })
}

fn edge_style(faults: &mut Faults, node: Node<'_>) -> Option<EdgeStyle> {
    node.only(
        faults,
        &[
            "stroke",
            "corner",
            "head",
            "head_length",
            "head_width",
            "label_gap",
            "label_margin",
            "dash",
        ],
    );
    let dash = dash(faults, node);
    let stroke = node.length(faults, "stroke", 1);
    let corner = node.length(faults, "corner", 0);
    let label_gap = node.length(faults, "label_gap", 0);
    let label_margin = node.length_or(faults, "label_margin", 0, 0);
    let length = node.factor_milli(faults, "head_length", HEAD_LENGTH_MILLI);
    let width = node.factor_milli(faults, "head_width", HEAD_WIDTH_MILLI);
    let has_head = match node.text(faults, "head") {
        Some("arrow") => Some(true),
        Some("none") => Some(false),
        Some(other) => {
            faults.shape(
                &node.path_of("head"),
                format!("`head` is \"arrow\" or \"none\", not \"{other}\""),
            );
            None
        }
        None => None,
    };
    let stroke = stroke?;
    // The head's size is a multiple of the stroke, so it grows with it.
    let scaled = |faults: &mut Faults, key: &str, factor: i64| {
        let size = i64::from(stroke)
            .checked_mul(factor)
            .filter(|product| product.checked_rem(1000) == Some(0))
            .and_then(|product| product.checked_div(1000))
            .and_then(|size| i32::try_from(size).ok());
        if size.is_none() {
            faults.shape(
                &node.path_of(key),
                format!("`{key}` times the stroke is not a multiple of 1/{SUBUNITS} units"),
            );
        }
        size
    };
    let head = if has_head? {
        let length = scaled(faults, "head_length", length?);
        let width = scaled(faults, "head_width", width?);
        Some(ArrowHead {
            length: length?,
            width: width?,
        })
    } else {
        None
    };
    Some(EdgeStyle {
        stroke,
        corner: corner?,
        head,
        label_gap: label_gap?,
        label_margin: label_margin?,
        dash: dash?,
    })
}

fn spacing(faults: &mut Faults, node: Node<'_>) -> Option<Spacing> {
    node.only(
        faults,
        &[
            "column_gap",
            "row_gap",
            "clearance",
            "lane_pitch",
            "margin",
            "title_gap",
        ],
    );
    let column_gap = node.length(faults, "column_gap", 0);
    let row_gap = node.length(faults, "row_gap", 0);
    let clearance = node.length(faults, "clearance", 0);
    let lane_pitch = node.length(faults, "lane_pitch", 1);
    let margin = node.insets(faults, "margin");
    let title_gap = node.length(faults, "title_gap", 0);
    Some(Spacing {
        column_gap: column_gap?,
        row_gap: row_gap?,
        clearance: clearance?,
        lane_pitch: lane_pitch?,
        margin: margin?,
        title_gap: title_gap?,
    })
}

/// `[timeline]`: each key may be left out.
fn timeline_style(faults: &mut Faults, node: Node<'_>) -> Option<TimelineStyle> {
    node.only(
        faults,
        &[
            "bar_height",
            "gap",
            "inset",
            "diamond",
            "radius",
            "padding",
            "arrow",
        ],
    );
    let as_is = TimelineStyle::default();
    let bar_height = node.length_or(faults, "bar_height", 4096, as_is.bar_height);
    let gap = node.length_or(faults, "gap", 0, as_is.gap);
    let inset = node.length_or(faults, "inset", 0, as_is.inset);
    let diamond = node.length_or(faults, "diamond", 4096, as_is.diamond);
    let radius = node.length_or(faults, "radius", 0, as_is.radius);
    let padding = node.length_or(faults, "padding", 0, as_is.padding);
    let arrow = node.length_or(faults, "arrow", 1, as_is.arrow);
    Some(TimelineStyle {
        bar_height: bar_height?,
        gap: gap?,
        inset: inset?,
        diamond: diamond?,
        radius: radius?,
        padding: padding?,
        arrow: arrow?,
    })
}

/// `[sequence]`: each key may be left out.
fn sequence_style(faults: &mut Faults, node: Node<'_>) -> Option<SequenceStyle> {
    node.only(
        faults,
        &[
            "gap",
            "box_gap",
            "margin",
            "loop_width",
            "loop_height",
            "lifeline",
            "bar_width",
            "frame_inset",
        ],
    );
    let as_is = SequenceStyle::default();
    let gap = node.length_or(faults, "gap", 0, as_is.gap);
    let box_gap = node.length_or(faults, "box_gap", 0, as_is.box_gap);
    let margin = node.length_or(faults, "margin", 1, as_is.margin);
    let loop_width = node.length_or(faults, "loop_width", 1, as_is.loop_width);
    let loop_height = node.length_or(faults, "loop_height", 1, as_is.loop_height);
    let lifeline = match node.table.get("lifeline") {
        None => Some(as_is.lifeline),
        Some(value) => {
            let percent = value
                .as_integer()
                .and_then(|w| i32::try_from(w).ok())
                .filter(|p| (1..=100).contains(p));
            if percent.is_none() {
                faults.shape(
                    &node.path_of("lifeline"),
                    "`lifeline` must be a whole number from 1 to 100".to_owned(),
                );
            }
            percent
        }
    };
    // Even, so that its sides are whole units of a lifeline's middle.
    let bar_width = node.length_or(faults, "bar_width", 2048, as_is.bar_width);
    if bar_width.is_some_and(|w| w.checked_rem(2048) != Some(0)) {
        faults.shape(
            &node.path_of("bar_width"),
            "`bar_width` must be an even number of whole units".to_owned(),
        );
    }
    let frame_inset = node.length_or(faults, "frame_inset", 1, as_is.frame_inset);
    Some(SequenceStyle {
        bar_width: bar_width?,
        frame_inset: frame_inset?,
        gap: gap?,
        box_gap: box_gap?,
        margin: margin?,
        loop_width: loop_width?,
        loop_height: loop_height?,
        lifeline: lifeline?,
    })
}

/// The text roles every kit has.
const TEXT_ROLES: [&str; 5] = ["title", "box", "note", "group", "edge"];

fn text_roles(text: &BTreeMap<String, TextStyle>) -> Option<TextRoles> {
    let role = |name: &str| text.get(name).cloned();
    Some(TextRoles {
        title: role("title")?,
        label: role("box")?,
        note: role("note")?,
        group: role("group")?,
        edge: role("edge")?,
    })
}

/// `[table]`: the sizes of a table, each with a standard one. The words are the kit's text roles
/// at the sizes stated here.
fn table_style(
    faults: &mut Faults,
    node: Node<'_>,
    text: &TextRoles,
    lane_pitch: i32,
) -> Option<TableStyle> {
    node.only(
        faults,
        &[
            "head",
            "row",
            "padding",
            "inset",
            "column_gap",
            "key_gap",
            "head_size",
            "name_size",
            "type_size",
            "key_size",
        ],
    );
    let standard = TableStyle::standard(text, lane_pitch);
    let mut length = |key: &str, least: i64, default: i32, of: i32, wanted: &str| {
        let value = node.length_or(faults, key, least, default)?;
        if value.checked_rem(of) == Some(0) {
            return Some(value);
        }
        faults.shape(&node.path_of(key), format!("`{key}` must be {wanted}"));
        None
    };
    let even = "an even number of whole units, so that rows and their middles are on whole pixels";
    let whole = "a whole number of units, so that rows are on whole pixels";
    let head = length("head", 1, standard.head, 2048, even);
    let row = length("row", 1, standard.row, 2048, even);
    let inset = length("inset", 0, standard.inset, 1024, whole);
    let mut any = |key: &str, least: i64, default: i32| length(key, least, default, 1, "");
    let padding = any("padding", 0, standard.padding);
    let column_gap = any("column_gap", 0, standard.column_gap);
    let key_gap = any("key_gap", 0, standard.key_gap);
    let head_size = any("head_size", 1, standard.head_text.size);
    let name_size = any("name_size", 1, standard.name_text.size);
    let type_size = any("type_size", 1, standard.type_text.size);
    let key_size = any("key_size", 1, standard.key_text.size);
    if row.is_some_and(|row| row < lane_pitch) {
        faults.shape(
            &node.path_of("row"),
            "`row` must be at least `spacing.lane_pitch`, so that a line may end at each of two \
             neighbouring rows"
                .to_owned(),
        );
    }
    let sized = |style: TextStyle, size: Option<i32>| {
        Some(TextStyle {
            size: size?,
            ..style
        })
    };
    Some(TableStyle {
        head: head?,
        row: row?,
        padding: padding?,
        inset: inset?,
        column_gap: column_gap?,
        key_gap: key_gap?,
        head_text: sized(standard.head_text, head_size)?,
        name_text: sized(standard.name_text, name_size)?,
        type_text: sized(standard.type_text, type_size)?,
        key_text: sized(standard.key_text, key_size)?,
    })
}

fn colour(faults: &mut Faults, node: Node<'_>, key: &str) -> Option<Color> {
    let text = node.text(faults, key)?;
    let parsed = color::parse(text);
    if parsed.is_none() {
        faults.add(Code::K004, &node.path_of(key), color::why_not(text));
    }
    parsed
}

fn rule(faults: &mut Faults, derive: Option<Node<'_>>, key: &str) -> Option<Option<Rule>> {
    let Some(derive) = derive else {
        return Some(None);
    };
    let table = match derive.table.get(key) {
        None => return Some(None),
        Some(Value::Table(table)) => table,
        Some(other) => {
            derive.wrong(faults, key, other, "a table");
            return None;
        }
    };
    let path = derive.path_of(key);
    let node = Node { table, path: &path };
    node.only(faults, &["lightness", "chroma", "mix", "hue_shift"]);
    let mut part = |key: &str, most: f64| match node.table.get(key) {
        None => Some(None),
        Some(value) => {
            let whole = || value.as_integer().and_then(|w| i32::try_from(w).ok());
            let number = value
                .as_float()
                .or_else(|| whole().map(f64::from))
                .filter(|n| (0.0..=most).contains(n));
            if number.is_none() {
                faults.shape(
                    &node.path_of(key),
                    format!("`{key}` must be a number from 0 to {most}"),
                );
            }
            number.map(Some)
        }
    };
    let lightness = part("lightness", 1.0);
    let chroma = part("chroma", 4.0);
    let mix = part("mix", 1.0);
    let hue_shift = node.flag(faults, "hue_shift");
    Some(Some(Rule {
        lightness: lightness?,
        chroma: chroma?,
        mix: mix?,
        hue_shift,
    }))
}

/// `[role.primary]` and `[role.quiet]`: optional box emphasis overrides.
fn role_styles(faults: &mut Faults, root: Node<'_>) -> Option<RoleStyles> {
    let mut out = RoleStyles::default();
    let Some(value) = root.table.get("role") else {
        return Some(out);
    };
    let Some(table) = value.as_table() else {
        root.wrong(faults, "role", value, "a table");
        return None;
    };
    let node = Node {
        table,
        path: "role",
    };
    node.only(faults, &["primary", "quiet"]);
    let mut ok = true;
    for (name, slot) in [("primary", &mut out.primary), ("quiet", &mut out.quiet)] {
        let Some(entry) = table.get(name) else {
            continue;
        };
        let Some(child) = entry.as_table() else {
            node.wrong(faults, name, entry, "a table");
            ok = false;
            continue;
        };
        let path = node.path_of(name);
        let child_node = Node {
            table: child,
            path: &path,
        };
        match box_role_style(faults, child_node, *slot) {
            Some(style) => *slot = style,
            None => ok = false,
        }
    }
    ok.then_some(out)
}

fn box_role_style(faults: &mut Faults, node: Node<'_>, base: BoxRoleStyle) -> Option<BoxRoleStyle> {
    node.only(
        faults,
        &[
            "stroke",
            "solid",
            "fill_shift",
            "border_strength",
            "muted_text",
        ],
    );
    let stroke = match node.table.get("stroke") {
        None => Some(base.stroke),
        Some(_) => node.length(faults, "stroke", 0).map(Some),
    };
    let solid = match node.table.get("solid") {
        None => Some(base.solid),
        Some(Value::Boolean(v)) => Some(*v),
        Some(other) => {
            node.wrong(faults, "solid", other, "true or false");
            None
        }
    };
    let fill_shift = match node.table.get("fill_shift") {
        None => Some(base.fill_shift),
        Some(value) => {
            let v = value
                .as_integer()
                .and_then(|n| i8::try_from(n).ok())
                .filter(|n| (-100..=100).contains(n));
            if v.is_none() {
                faults.shape(
                    &node.path_of("fill_shift"),
                    "`fill_shift` must be a whole number from -100 to 100".to_owned(),
                );
            }
            v
        }
    };
    let border_strength = match node.table.get("border_strength") {
        None => Some(base.border_strength),
        Some(value) => {
            let v = value
                .as_integer()
                .and_then(|n| u8::try_from(n).ok())
                .filter(|n| (1..=100).contains(n));
            if v.is_none() {
                faults.shape(
                    &node.path_of("border_strength"),
                    "`border_strength` must be a whole number from 1 to 100".to_owned(),
                );
            }
            v
        }
    };
    let muted_text = match node.table.get("muted_text") {
        None => Some(base.muted_text),
        Some(Value::Boolean(v)) => Some(*v),
        Some(other) => {
            node.wrong(faults, "muted_text", other, "true or false");
            None
        }
    };
    Some(BoxRoleStyle {
        stroke: stroke?,
        solid: solid?,
        fill_shift: fill_shift?,
        border_strength: border_strength?,
        muted_text: muted_text?,
    })
}

/// Optional `[theme.<t>.panel_depth]`: 3 container tones by depth, or `flat = true`.
fn panel_depths(
    faults: &mut Faults,
    node: Node<'_>,
    panel: ColorRole,
    paper: Rgb8,
    ink: Rgb8,
) -> Option<[ColorRole; 3]> {
    let Some(value) = node.table.get("panel_depth") else {
        return Some(color::default_panel_depths(panel, paper, ink));
    };
    let Some(table) = value.as_table() else {
        node.wrong(faults, "panel_depth", value, "a table");
        return None;
    };
    let path = node.path_of("panel_depth");
    let pd = Node { table, path: &path };
    pd.only(faults, &["fills", "lines", "flat"]);
    let flat = pd.flag(faults, "flat");
    let has_fills = table.contains_key("fills");
    let has_lines = table.contains_key("lines");
    if flat && (has_fills || has_lines) {
        faults.shape(
            &pd.path_of("flat"),
            "`flat = true` cannot be combined with `fills` or `lines`".to_owned(),
        );
        return None;
    }
    if flat {
        return Some([panel, panel, panel]);
    }
    let read_three = |faults: &mut Faults, key: &str| -> Option<[Rgb8; 3]> {
        let value = pd.table.get(key)?;
        let Some(items) = value.as_array() else {
            pd.wrong(faults, key, value, "an array of 3 colours");
            return None;
        };
        if items.len() != 3 {
            faults.shape(
                &pd.path_of(key),
                format!("`{key}` must have exactly 3 colours (depths 0, 1 and 2+)"),
            );
            return None;
        }
        let mut parsed = Vec::with_capacity(3);
        for item in items {
            let Some(text) = item.as_str() else {
                pd.wrong(faults, key, item, "a colour string");
                return None;
            };
            match color::parse(text) {
                Some(c) => parsed.push(c.rgb),
                None => {
                    faults.add(Code::K004, &pd.path_of(key), color::why_not(text));
                    return None;
                }
            }
        }
        parsed.try_into().ok()
    };
    let mut depths = color::default_panel_depths(panel, paper, ink);
    if has_fills {
        let fills = read_three(faults, "fills")?;
        for (slot, fill) in depths.iter_mut().zip(fills) {
            slot.fill = fill;
        }
    }
    if has_lines {
        let lines = read_three(faults, "lines")?;
        for (slot, line) in depths.iter_mut().zip(lines) {
            slot.line = line;
            slot.border = line;
        }
    }
    Some(depths)
}

/// The colours of one theme.
struct Theme {
    paper: Rgb8,
    ink: Rgb8,
    muted: Rgb8,
    neutral: ColorRole,
    panel_depths: [ColorRole; 3],
    colors: BTreeMap<Name, ColorRole>,
    moved: BTreeMap<Name, Moved>,
}

/// A `[colors]` entry that was read.
struct Extra {
    name: Name,
    value: Color,
}

/// Why a figure's `[colors]` entry is not used ([kit format, "[colors]"]).
///
/// [kit format, "[colors]"]: https://github.com/tympan-dev/tympan/blob/main/docs/spec/kit.md#colors
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Refused {
    /// The value is not a colour; the message says why.
    NotAColor(String),
    /// The kit already has a colour of that name.
    Taken,
}

/// The most entries of a kit's `[colors]`.
const MOST_COLORS: usize = 64;

/// The colour roles of every theme, so that a `[colors]` name is refused in all or none.
fn role_names(root: &Table) -> BTreeSet<&str> {
    let themes = root.get("theme").and_then(Value::as_table);
    themes
        .into_iter()
        .flat_map(Table::values)
        .filter_map(|theme| theme.get("color").and_then(Value::as_table))
        .flat_map(Table::keys)
        .map(String::as_str)
        .collect()
}

/// The kit's `[colors]`.
fn kit_colors(faults: &mut Faults, root: Node<'_>, roles: &BTreeSet<&str>) -> Vec<Extra> {
    let mut out = Vec::new();
    let table = match root.table.get("colors") {
        None => return out,
        Some(Value::Table(table)) => table,
        Some(other) => {
            root.wrong(faults, "colors", other, "a table");
            return out;
        }
    };
    if table.len() > MOST_COLORS {
        faults.shape(
            "colors",
            format!("`colors` has at most {MOST_COLORS} entries"),
        );
        return out;
    }
    let node = Node {
        table,
        path: "colors",
    };
    for (key, value) in table {
        let path = node.path_of(key);
        let Some(name) = Name::new(key) else {
            faults.shape(&path, format!("`{key}` is not a name ([a-z][a-z0-9_-]*)"));
            continue;
        };
        if value.is_table() {
            faults.shape(
                &path,
                format!(
                    "`{key}` is one colour, a string; for a colour of its own in each theme, \
                     write [theme.<name>.color.{key}]"
                ),
            );
            continue;
        }
        if roles.contains(key.as_str()) {
            faults.add(
                Code::K003,
                &path,
                format!("the kit already has a colour `{key}`; give this one another name"),
            );
            continue;
        }
        if let Some(value) = colour(faults, node, key) {
            out.push(Extra { name, value });
        }
    }
    out
}

fn theme(faults: &mut Faults, node: Node<'_>, extra: &[Extra]) -> Option<Theme> {
    node.only(
        faults,
        &[
            "paper",
            "ink",
            "muted",
            "neutral",
            "derive",
            "color",
            "line_contrast",
            "panel_depth",
        ],
    );
    let floor = match node.table.get("line_contrast") {
        None => Some(color::LINE_CONTRAST),
        Some(value) => {
            let whole = || value.as_integer().and_then(|w| i32::try_from(w).ok());
            let number = value
                .as_float()
                .or_else(|| whole().map(f64::from))
                .filter(|n| (1.0..=7.0).contains(n));
            if number.is_none() {
                faults.shape(
                    &node.path_of("line_contrast"),
                    "`line_contrast` must be a number from 1 to 7".to_owned(),
                );
            }
            number
        }
    };
    let paper = colour(faults, node, "paper");
    let ink = colour(faults, node, "ink");
    let muted = colour(faults, node, "muted");
    let derive_path = node.path_of("derive");
    let derive = match node.table.get("derive") {
        None => Some(None),
        Some(Value::Table(table)) => {
            let derive = Node {
                table,
                path: &derive_path,
            };
            derive.only(faults, &["fill", "line", "text", "border"]);
            Some(Some(derive))
        }
        Some(other) => {
            node.wrong(faults, "derive", other, "a table");
            None
        }
    };
    let rules = derive.map(|derive| {
        [
            rule(faults, derive, "fill"),
            rule(faults, derive, "line"),
            rule(faults, derive, "text"),
            rule(faults, derive, "border"),
        ]
    });
    let dark = paper.zip(ink).is_some_and(|(p, i)| p.lch.l < i.lch.l);
    let paper_rgb = paper.map_or(
        Rgb8 {
            r: 255,
            g: 255,
            b: 255,
        },
        |p| p.rgb,
    );
    let ink_rgb = ink.map_or(Rgb8 { r: 0, g: 0, b: 0 }, |i| i.rgb);
    let mut colors = BTreeMap::new();
    let mut colors_ok = true;
    for (name, table) in node.children(faults, "color") {
        let path = join(&node.path_of("color"), name);
        let role = Node { table, path: &path };
        role.only(faults, &["base", "fill", "line", "text", "solid", "border"]);
        let Some(key) = Name::new(name) else {
            colors_ok = false;
            faults.shape(&path, format!("`{name}` is not a name ([a-z][a-z0-9_-]*)"));
            continue;
        };
        let base = match role.table.get("base") {
            None => Some(None),
            Some(_) => colour(faults, role, "base").map(Some),
        };
        let tint = |faults: &mut Faults, key: &str, at: usize| {
            if role.table.contains_key(key) {
                return colour(faults, role, key).map(|c| c.rgb);
            }
            let rule = rules.and_then(|rules| rules.get(at).copied()).flatten()?;
            match base? {
                Some(base) => Some(color::derive_on(base, rule, paper_rgb, dark)),
                None => {
                    faults.add(
                        Code::K004,
                        &role.path_of(key),
                        format!("colour role `{name}` has neither `{key}` nor a `base` to derive it from"),
                    );
                    None
                }
            }
        };
        let fill = tint(faults, "fill", 0);
        let line = tint(faults, "line", 1);
        let text = tint(faults, "text", 2);
        let border = if role.table.contains_key("border") {
            colour(faults, role, "border").map(|c| c.rgb)
        } else {
            let border_rule = rules
                .and_then(|rules| rules.get(3).copied())
                .flatten()
                .flatten();
            match (border_rule, base) {
                (Some(rule), Some(Some(base))) => {
                    Some(color::derive_on(base, Some(rule), paper_rgb, dark))
                }
                _ => line,
            }
        };
        match (fill, line, border, text) {
            (Some(fill), Some(line), Some(border), Some(text)) => {
                // Stated only where the derived tone would be taken for another hue's.
                let solid = if role.table.contains_key("solid") {
                    colour(faults, role, "solid").map_or(line, |c| c.rgb)
                } else {
                    color::solid_apca(line, paper_rgb, ink_rgb)
                };
                colors.insert(
                    key,
                    ColorRole {
                        fill,
                        line,
                        border,
                        text,
                        solid,
                    },
                );
            }
            _ => colors_ok = false,
        }
    }
    let mut moved = BTreeMap::new();
    if let (Some(paper), Some(rules), Some(floor)) = (paper, rules, floor) {
        for Extra { name, value } in extra {
            let tint = |at: usize| {
                let rule = rules.get(at).copied().flatten().flatten();
                color::derive_on(*value, rule, paper.rgb, dark)
            };
            // The theme's rule for lines is for its own hues: a stated value is its own line.
            let (fill, text) = (tint(0), tint(2));
            let from = value.rgb;
            let line = color::seen(from, paper.rgb, floor);
            if line != from {
                moved.insert(name.clone(), Moved { from, to: line });
            }
            let border = rules
                .get(3)
                .copied()
                .flatten()
                .flatten()
                .map_or(line, |r| color::derive_on(*value, Some(r), paper.rgb, dark));
            let solid = color::solid_apca(line, paper.rgb, ink_rgb);
            let role = ColorRole {
                fill,
                line,
                border,
                text,
                solid,
            };
            colors.insert(name.clone(), role);
        }
    }
    let neutral = node.text(faults, "neutral").and_then(|name| {
        let role = Name::new(name).and_then(|n| colors.get(&n)).copied();
        if role.is_none() && colors_ok {
            faults.add(
                Code::K003,
                &node.path_of("neutral"),
                format!("the theme has no colour role `{name}`"),
            );
        }
        role
    });
    let panel_base = Name::new("panel")
        .and_then(|n| colors.get(&n).copied())
        .or(neutral);
    let panel_depths = match (panel_base, paper, ink) {
        (Some(base), Some(p), Some(i)) => panel_depths(faults, node, base, p.rgb, i.rgb),
        _ => None,
    };
    Some(Theme {
        paper: paper?.rgb,
        ink: ink?.rgb,
        muted: muted?.rgb,
        neutral: neutral?,
        panel_depths: panel_depths?,
        colors: colors_ok.then_some(colors)?,
        moved,
    })
}

/// `[color_words]`: under each colour role, the words people write for it.
fn color_words(
    faults: &mut Faults,
    root: Node<'_>,
    theme: &Theme,
) -> Option<BTreeMap<String, Name>> {
    let mut out = BTreeMap::new();
    if !root.table.contains_key("color_words") {
        return Some(out);
    }
    let table = root.child(faults, "color_words")?;
    let node = Node {
        table,
        path: "color_words",
    };
    let mut ok = true;
    for (role, value) in table {
        let path = node.path_of(role);
        let Some(role) = Name::new(role).filter(|n| theme.colors.contains_key(n)) else {
            faults.add(
                Code::K003,
                &path,
                format!("the theme has no colour role `{role}`"),
            );
            ok = false;
            continue;
        };
        let words = value
            .as_array()
            .and_then(|all| all.iter().map(Value::as_str).collect::<Option<Vec<_>>>());
        let Some(words) = words else {
            faults.shape(&path, "a colour's words are an array of strings".to_owned());
            ok = false;
            continue;
        };
        for word in words {
            if out
                .insert(word.to_ascii_lowercase(), role.clone())
                .is_some()
            {
                faults.shape(&path, format!("the word `{word}` is listed twice"));
                ok = false;
            }
        }
    }
    ok.then_some(out)
}

/// A box style in one theme: its colour name looked up there.
fn themed(faults: &mut Faults, spec: &BoxSpec, name: &str, theme: &Theme) -> Option<BoxStyle> {
    let color = match &spec.color {
        None => None,
        Some(role) => {
            let found = Name::new(role).and_then(|n| theme.colors.get(&n)).copied();
            if found.is_none() {
                faults.add(
                    Code::K003,
                    &join(&spec.path, "color"),
                    format!("theme `{name}` has no colour role `{role}`"),
                );
            }
            Some(found?)
        }
    };
    Some(BoxStyle {
        color,
        ..spec.style.clone()
    })
}

/// The styles under `key`, the required ones checked for presence.
fn styles<T>(
    faults: &mut Faults,
    root: Node<'_>,
    key: &str,
    required: &[&str],
    mut read: impl FnMut(&mut Faults, Node<'_>) -> Option<T>,
) -> Option<BTreeMap<String, T>> {
    let mut out = BTreeMap::new();
    let mut ok = true;
    for (name, table) in root.children(faults, key) {
        let path = join(key, name);
        if Name::new(name).is_none() && !required.contains(&name) {
            ok = false;
            faults.shape(&path, format!("`{name}` is not a name ([a-z][a-z0-9_-]*)"));
            continue;
        }
        match read(faults, Node { table, path: &path }) {
            Some(style) => {
                out.insert(name.to_owned(), style);
            }
            None => ok = false,
        }
    }
    for name in required {
        if !root
            .table
            .get(key)
            .and_then(Value::as_table)
            .is_some_and(|t| t.contains_key(*name))
        {
            ok = false;
            faults.add(
                Code::K003,
                &join(key, name),
                format!("the kit has no `{key}.{name}`, which every kit must have"),
            );
        }
    }
    ok.then_some(out)
}

/// The rest of a style map as the model keys it, the required names taken out.
fn named<T>(map: BTreeMap<String, T>) -> BTreeMap<Name, T> {
    map.into_iter()
        .filter_map(|(name, style)| Some((Name::new(&name)?, style)))
        .collect()
}

/// `over` laid on `base`: tables merge key by key, anything else replaces.
fn merge(mut base: Table, over: &Table) -> Table {
    for (key, value) in over {
        let merged = match (base.remove(key), value) {
            (Some(Value::Table(under)), Value::Table(upper)) => Value::Table(merge(under, upper)),
            _ => value.clone(),
        };
        base.insert(key.clone(), merged);
    }
    base
}

/// The kit's own files first, then those of the kit it extends.
struct Extended<'a> {
    own: &'a dyn KitFiles,
}

impl KitFiles for Extended<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.own.read(path).or_else(|| Builtin.read(path))
    }
}

fn document(faults: &mut Faults, files: &dyn KitFiles, hash: &mut Sha256) -> Option<Table> {
    let Some(bytes) = files.read(KIT_FILE) else {
        faults.add(Code::K001, "", format!("the kit has no `{KIT_FILE}`"));
        return None;
    };
    add_file(hash, KIT_FILE, &bytes);
    let Ok(text) = std::str::from_utf8(&bytes) else {
        faults.shape("", format!("`{KIT_FILE}` is not UTF-8"));
        return None;
    };
    match text.parse::<Table>() {
        Ok(table) => Some(table),
        Err(error) => {
            let location = error.span().map(|range| {
                Location::new(&LineIndex::new(text), Span::new(range.start, range.end))
            });
            faults.at(
                Code::K005,
                "",
                location,
                format!("not a version {KIT_VERSION} kit: {}", error.message()),
            );
            None
        }
    }
}

/// The version, checked before anything else is read: a later format may mean anything.
fn version(faults: &mut Faults, table: &Table) -> Option<()> {
    match table.get("kit") {
        Some(Value::Integer(KIT_VERSION)) => Some(()),
        Some(Value::Integer(other)) => {
            faults.add(
                Code::K005,
                "kit",
                format!(
                    "kit format {other} is not supported: this Tympan reads version {KIT_VERSION}"
                ),
            );
            None
        }
        _ => {
            faults.shape(
                "kit",
                format!("the file must start with `kit = {KIT_VERSION}`"),
            );
            None
        }
    }
}

/// Gives each fault of the kit its place in the kit's own `kit.toml` and that file's name. A
/// fault at a key the file does not write is put at the nearest table above it that it does.
fn placed(faults: &mut Faults, files: &dyn KitFiles) {
    if faults.out.is_empty() {
        return;
    }
    let name = files.name_of(KIT_FILE);
    let bytes = files.read(KIT_FILE).unwrap_or_default();
    let text = std::str::from_utf8(&bytes).unwrap_or_default();
    let root = DeTable::parse(text).ok();
    let lines = LineIndex::new(text);
    for (at, diagnostic) in faults.out.iter_mut().enumerate() {
        for subject in &mut diagnostic.subjects {
            subject.file.clone_from(&name);
            if subject.location.is_some() {
                continue;
            }
            let (Some(root), Some(path)) = (&root, &subject.path) else {
                continue;
            };
            let at_key = faults.keys.contains(&at);
            subject.location =
                span_of(root.get_ref(), path, at_key).map(|span| Location::new(&lines, span));
        }
    }
}

/// The bytes of the value at the dotted `path`, or with `at_key` of its last key; else of the
/// deepest table on the way that is written.
fn span_of(root: &DeTable<'_>, path: &str, at_key: bool) -> Option<Span> {
    let mut table = root;
    let mut deepest = None;
    let mut parts = path.split('.').peekable();
    while let Some(part) = parts.next() {
        let Some((key, value)) = table.iter().find(|(k, _)| k.get_ref() == part) else {
            break;
        };
        let range = if at_key && parts.peek().is_none() {
            key.span()
        } else {
            value.span()
        };
        deepest = Some(Span::new(range.start, range.end));
        match value.get_ref() {
            DeValue::Table(child) => table = child,
            DeValue::String(_)
            | DeValue::Integer(_)
            | DeValue::Float(_)
            | DeValue::Boolean(_)
            | DeValue::Datetime(_)
            | DeValue::Array(_) => break,
        }
    }
    deepest
}

pub(crate) fn themes(files: &dyn KitFiles) -> Vec<String> {
    let mut faults = Faults {
        out: Vec::new(),
        keys: BTreeSet::new(),
    };
    let mut hash = Sha256::new();
    let Some(mut table) = document(&mut faults, files, &mut hash) else {
        return Vec::new();
    };
    if table.get("extends").and_then(Value::as_str) == Some(BUILTIN_NAME)
        && let Some(under) = document(&mut faults, &Builtin, &mut hash)
    {
        table = merge(under, &table);
    }
    let themes = table.get("theme").and_then(Value::as_table);
    themes.map_or_else(Vec::new, |t| t.keys().cloned().collect())
}

/// The floor of type size of a kit that names none: 8 pixels.
const MIN_PX: i32 = 8 * 1024;

pub(crate) fn resolve(
    files: &dyn KitFiles,
    wanted: &str,
    stated: &[(&Name, &str)],
    refused: &mut Vec<(usize, Refused)>,
) -> Result<Kit, Vec<Diagnostic>> {
    let mut faults = Faults {
        out: Vec::new(),
        keys: BTreeSet::new(),
    };
    let parts = parts(&mut faults, files, wanted, stated, refused);
    placed(&mut faults, files);
    match parts {
        Some(parts) if faults.out.is_empty() => Kit::new(parts).map_err(|unknown| {
            vec![Diagnostic::new(
                Code::K003,
                format!(
                    "a text role names font {}, which the kit lacks",
                    unknown.0.0
                ),
            )]
        }),
        _ => {
            if faults.out.is_empty() {
                faults.out.push(Diagnostic::new(
                    Code::I001,
                    "the kit could not be read and no fault was found",
                ));
            }
            Err(faults.out)
        }
    }
}

/// K010 for a box style named `text` that a kit had before the built-in one did: laid over it,
/// its boxes would lose their outline.
fn own_text_style(faults: &mut Faults, own: &mut Table) {
    let name = BoxShape::Text.name();
    let style = own.get_mut("box").and_then(|boxes| boxes.get_mut(name));
    let Some(Value::Table(style)) = style else {
        return;
    };
    if style.contains_key("shape") {
        return;
    }
    faults.add(
        Code::K010,
        &format!("box.{name}.shape"),
        format!(
            "`[box.{name}]` states no `shape`, and `{name}` is the built-in kit's style of words \
             without a box: add `shape = \"rectangle\"` to keep the boxes it drew, or \
             `shape = \"{name}\"` to change how such words are set."
        ),
    );
    // The rest is read as the box it was.
    let was = BoxShape::Rectangle.name().to_owned();
    style.insert("shape".to_owned(), Value::String(was));
}

fn parts(
    faults: &mut Faults,
    files: &dyn KitFiles,
    wanted: &str,
    stated: &[(&Name, &str)],
    refused: &mut Vec<(usize, Refused)>,
) -> Option<KitParts> {
    let mut hash = Sha256::new();
    let mut table = document(faults, files, &mut hash)?;
    version(faults, &table)?;
    let extended = Extended { own: files };
    let mut files = files;
    match table.get("extends") {
        None => {}
        Some(Value::String(base)) if base == BUILTIN_NAME => {
            let under = document(faults, &Builtin, &mut hash)?;
            own_text_style(faults, &mut table);
            table = merge(under, &table);
            files = &extended;
        }
        Some(Value::String(other)) => {
            faults.add(
                Code::K001,
                "extends",
                format!(
                    "there is no kit `{other}` to extend: only the built-in `{BUILTIN_NAME}` can be"
                ),
            );
            return None;
        }
        Some(other) => {
            faults.shape(
                "extends",
                format!("`extends` is {}, expected a string", kind(other)),
            );
            return None;
        }
    }
    let root = Node {
        table: &table,
        path: "",
    };
    root.only(
        faults,
        &[
            "kit",
            "name",
            "extends",
            "font",
            "text",
            "box",
            "role",
            "edge",
            "border",
            "spacing",
            "sequence",
            "timeline",
            "table",
            "theme",
            "symbol",
            "color_words",
            "math",
            "colors",
            "min_px",
        ],
    );
    let name = root.text(faults, "name").and_then(|name| {
        let ok = Name::new(name).is_some();
        if !ok {
            faults.shape("name", format!("`{name}` is not a name ([a-z][a-z0-9_-]*)"));
        }
        ok.then(|| name.to_owned())
    });

    let fonts = fonts(faults, root, files, &mut hash);
    let text = styles(faults, root, "text", &TEXT_ROLES, |faults, node| {
        text_style(faults, node, &fonts)
    });
    let boxes = styles(faults, root, "box", &["plain", "container"], box_style);
    let roles_cfg = role_styles(faults, root);
    let borders = styles(faults, root, "border", &[], border_style);
    let edges = styles(faults, root, "edge", &["default"], edge_style);
    let spacing = root.child(faults, "spacing").and_then(|table| {
        spacing(
            faults,
            Node {
                table,
                path: "spacing",
            },
        )
    });

    let sequence = match root.table.get("sequence") {
        None => Some(SequenceStyle::default()),
        Some(_) => root.child(faults, "sequence").and_then(|table| {
            sequence_style(
                faults,
                Node {
                    table,
                    path: "sequence",
                },
            )
        }),
    };
    let timeline = match root.table.get("timeline") {
        None => Some(TimelineStyle::default()),
        Some(_) => root.child(faults, "timeline").and_then(|table| {
            timeline_style(
                faults,
                Node {
                    table,
                    path: "timeline",
                },
            )
        }),
    };
    let required = text.as_ref().and_then(text_roles);
    let table_look = required.as_ref().zip(spacing).and_then(|(text, spacing)| {
        if root.table.get("table").is_none() {
            return Some(TableStyle::standard(text, spacing.lane_pitch));
        }
        let node = Node {
            table: root.child(faults, "table")?,
            path: "table",
        };
        table_style(faults, node, text, spacing.lane_pitch)
    });

    let symbols = symbols(faults, root, files, &mut hash);
    let math = match root.table.get("math") {
        None => Some(None),
        Some(_) => root.child(faults, "math").and_then(|table| {
            let node = Node {
                table,
                path: "math",
            };
            math_face(faults, node, &fonts).map(Some)
        }),
    };

    let min_px = root.length_or(faults, "min_px", 1, MIN_PX);
    let roles = role_names(&table);
    let mut extra = kit_colors(faults, root, &roles);
    for (at, &(name, value)) in stated.iter().enumerate() {
        let taken = roles.contains(name.as_str()) || extra.iter().any(|e| e.name == *name);
        if taken {
            refused.push((at, Refused::Taken));
            continue;
        }
        match color::parse(value) {
            Some(value) => extra.push(Extra {
                name: name.clone(),
                value,
            }),
            None => refused.push((at, Refused::NotAColor(color::why_not(value)))),
        }
    }

    // Every theme is read, so a fault in the one not asked for is still found.
    let mut chosen = None;
    let mut names = Vec::new();
    for (theme_name, table) in root.children(faults, "theme") {
        names.push(theme_name);
        let path = join("theme", theme_name);
        let read = theme(faults, Node { table, path: &path }, &extra);
        let styles = read
            .as_ref()
            .zip(boxes.as_ref())
            .and_then(|(theme, specs)| {
                let styles: Vec<(String, Option<BoxStyle>)> = specs
                    .iter()
                    .map(|(style, spec)| (style.clone(), themed(faults, spec, theme_name, theme)))
                    .collect();
                styles
                    .into_iter()
                    .map(|(style, themed)| Some((style, themed?)))
                    .collect::<Option<BTreeMap<String, BoxStyle>>>()
            });
        if theme_name == wanted {
            chosen = read.zip(styles);
        }
    }
    if !names.contains(&wanted) {
        let has = if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        };
        let meant = near::only(wanted, names.iter().copied())
            .map_or_else(String::new, |n| format!("; did you mean `{n}`?"));
        faults.add(
            Code::K006,
            "theme",
            format!("the kit has no theme `{wanted}`; it has {has}{meant}"),
        );
    }
    let (theme, mut boxes) = chosen?;
    let mut text = text?;
    for name in TEXT_ROLES {
        text.remove(name);
    }
    let mut edges = edges?;
    let plain = boxes.remove("plain")?;
    let container = boxes.remove("container")?;
    let edge = edges.remove("default")?;
    let color_words = color_words(faults, root, &theme)?;
    Some(KitParts {
        name: name?,
        theme: wanted.to_owned(),
        digest: format!("sha256:{}", hash.finish()),
        fonts: fonts.data,
        paper: theme.paper,
        ink: theme.ink,
        muted: theme.muted,
        neutral: theme.neutral,
        panel_depths: theme.panel_depths,
        role_styles: roles_cfg?,
        colors: theme.colors,
        moved: theme.moved,
        themes: names.iter().map(|&name| name.to_owned()).collect(),
        color_words,
        text: required?,
        text_styles: named(text),
        plain,
        container,
        box_styles: named(boxes),
        borders: named(borders?),
        edge,
        edge_styles: named(edges),
        symbols: symbols?,
        spacing: spacing?,
        sequence: sequence?,
        timeline: timeline?,
        table: table_look?,
        math: math?,
        min_px: min_px?,
    })
}

#[cfg(test)]
mod tests {
    use super::{inside, milli_of, subunits_of};
    use toml::Value;

    fn length(value: Value) -> Option<i32> {
        milli_of(&value).and_then(subunits_of)
    }

    #[test]
    fn a_length_is_stored_exactly_or_refused() {
        assert_eq!(length(Value::Integer(17)), Some(17 * 1024));
        assert_eq!(length(Value::Float(0.125)), Some(128));
        assert_eq!(length(Value::Float(-0.25)), Some(-256));
        assert_eq!(length(Value::Float(12.5)), Some(12_800));
        assert_eq!(length(Value::Float(0.875)), Some(896));
        assert_eq!(length(Value::Float(-0.0)), Some(0));
        // Not a whole number of sub-units, or more than three decimal places.
        assert_eq!(length(Value::Float(0.1)), None);
        assert_eq!(length(Value::Float(1.001)), None);
        assert_eq!(length(Value::Float(0.0625)), None);
        // Not a size a figure can have, or not a number.
        assert_eq!(length(Value::Integer(16_385)), None);
        assert_eq!(length(Value::Integer(i64::MAX)), None);
        assert_eq!(length(Value::Float(1e300)), None);
        assert_eq!(length(Value::Float(f64::NAN)), None);
        assert_eq!(length(Value::Float(f64::INFINITY)), None);
        assert_eq!(length(Value::String("12".to_owned())), None);
    }

    #[test]
    fn a_path_stays_inside_the_kit() {
        assert!(inside("fonts/DMSans-Variable.ttf"));
        assert!(inside("kit.toml"));
        for bad in [
            "",
            "/etc/hosts",
            "../kit.toml",
            "fonts/../../x",
            "fonts//x",
            "./x",
            "a\\b",
        ] {
            assert!(!inside(bad), "{bad:?}");
        }
    }
}
