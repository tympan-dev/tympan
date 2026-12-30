//! `[symbol.*]`: the drawings a figure may place.

use super::faults::{Faults, join};
use super::files::{add_file, inside};
use super::node::Node;
use super::number::{milli_of, subunits_of};
use crate::sha256::Sha256;
use crate::{KitFiles, symbol};
use std::collections::BTreeMap;
use tympan_model::diag::Code;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::Name;
use tympan_model::kit::{Ports, Symbol};

/// The most symbols a kit may have, which bounds the work of reading one.
pub(super) const MOST_SYMBOLS: usize = 256;

/// `bounds = [x, y, width, height]`, as the rectangle.
pub(super) fn bounds(faults: &mut Faults, node: Node<'_>) -> Option<Rect> {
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
pub(super) fn ports(faults: &mut Faults, node: Node<'_>, bounds: Option<Rect>) -> Option<Ports> {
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
pub(super) fn symbols(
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
