//! One height for the diamonds, and ovals, of a column.

use std::collections::BTreeMap;

use tympan_model::figure::Grid;
use tympan_model::id::Name;
use tympan_model::outline::BoxShape;

use super::sizing::content;
use super::{Measured, MeasuredBox, Size};
use crate::block::{add, even_up, half, sub};

/// A box that takes the height of its column: its name, itself and its size on its own.
type Member<'n, 'm, 'a> = (&'n Name, &'m MeasuredBox<'a>, Size);

/// Diamonds, and ovals, that stand alone in cells of one column take one height, each as wide
/// as its words then ask. It is the lowest of theirs, unless one of them would then be more
/// than a quarter wider than the widest was: the height goes up until none is. For diamonds,
/// equal column heights are not applied where they would make any diamond wider than 2.2 to 1.
/// A height the author chose is kept, and the others take it where all of them can within that
/// width and no two chosen ones differ.
pub(super) fn level_columns<'n>(
    measured: &Measured<'_>,
    grid: &'n Grid,
    sizes: &mut BTreeMap<&'n Name, Size>,
) {
    let mut columns: BTreeMap<(usize, &str), Vec<&Name>> = BTreeMap::new();
    for area in grid.areas.value.areas() {
        let Some(b) = measured.boxes.get(&area.name) else {
            continue;
        };
        let shape = b.style.shape;
        if matches!(shape, BoxShape::Diamond | BoxShape::Oval)
            && (area.columns, area.rows) == (1, 1)
            && b.decl.inside.container.is_none()
        {
            let column = columns.entry((area.column, shape.name())).or_default();
            column.push(&area.name);
        }
    }
    for names in columns.values().filter(|names| names.len() > 1) {
        let (chosen, members): (Vec<_>, Vec<_>) = names
            .iter()
            .filter_map(|&name| Some((name, measured.boxes.get(name)?, *sizes.get(name)?)))
            .partition(|m: &Member<'_, '_, '_>| m.1.decl.geometry.height.is_some());
        let widest = members.iter().map(|m| m.2.width).max().unwrap_or(0);
        let cap = add(widest, widest >> 2);
        let height = common_height(&chosen, &members, cap);
        for (name, b, size) in members {
            let words = content(b);
            let holds = |wide| b.style.shape.holds((wide, height), words);
            let limit = across(b, size, height, cap);
            let width = match b.decl.geometry.width {
                Some(_) => size.width,
                None => least_from(size.width, limit.max(size.width), holds),
            };
            sizes.insert(name, Size { width, height });
        }
    }
}

/// The widest a box of a column may be at the height `tall`.
fn across(b: &MeasuredBox<'_>, size: Size, tall: i64, cap: i64) -> i64 {
    match b.decl.geometry.width {
        Some(_) => size.width,
        None if b.style.shape == BoxShape::Diamond => {
            // Equal column heights never make a diamond wider than 2.2 to 1 (11/5).
            let limit = tall.saturating_mul(11).checked_div(5).unwrap_or(i64::MAX);
            cap.min(limit).max(size.width)
        }
        None => cap,
    }
}

fn diamond_fits(b: &MeasuredBox<'_>, wide: i64, tall: i64) -> bool {
    b.style.shape != BoxShape::Diamond
        || b.decl.geometry.width.is_some()
        || wide.saturating_mul(5) <= tall.saturating_mul(11)
}

fn common_height(chosen: &[Member<'_, '_, '_>], members: &[Member<'_, '_, '_>], cap: i64) -> i64 {
    let asked = |b: &MeasuredBox<'_>| {
        even_up(
            b.decl
                .geometry
                .min_height
                .as_ref()
                .map_or(0, |l| i64::from(l.value)),
        )
    };
    // The one height chosen among them, if it does for all the others.
    let stated = chosen
        .first()
        .map(|m| m.2.height)
        .filter(|&tall| chosen.iter().all(|m| m.2.height == tall))
        .filter(|&tall| {
            members.iter().all(|&(_, b, size)| {
                let room = (across(b, size, tall, cap), tall);
                asked(b) <= tall
                    && diamond_fits(b, size.width, tall)
                    && b.style.shape.holds(room, content(b))
            })
        });
    let lowest = members.iter().map(|m| m.2.height).min().unwrap_or(0);
    let mut height = stated.unwrap_or(lowest);
    for &(_, b, size) in members.iter().filter(|_| stated.is_none()) {
        let words = content(b);
        let holds = |tall| {
            let width = across(b, size, tall, cap);
            diamond_fits(b, size.width, tall) && b.style.shape.holds((width, tall), words)
        };
        // Its own height holds its words at its own width, and so at any wider.
        let least = least_from(height, size.height, holds);
        height = height.max(least).max(asked(b));
    }
    height
}

/// The least even length from `low` that `holds`, given that `high` does and that whatever is
/// longer than one that does holds too.
fn least_from(low: i64, high: i64, holds: impl Fn(i64) -> bool) -> i64 {
    if holds(low) {
        return low;
    }
    let (mut short, mut enough) = (low, high.max(low));
    while sub(enough, short) > even_up(1) {
        let middle = even_up(half(add(short, enough)));
        if holds(middle) {
            enough = middle;
        } else {
            short = middle;
        }
    }
    enough
}
