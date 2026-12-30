//! A set box: its glyphs, rules and ink.

/// A glyph in a box: its origin from the box's, y upwards.
#[derive(Clone, Copy)]
pub(super) struct Placed {
    pub(super) glyph: u16,
    pub(super) x: i64,
    pub(super) y: i64,
    pub(super) size: i64,
}

/// A rule from its lower left to its upper right.
#[derive(Clone, Copy)]
pub(super) struct Bar {
    pub(super) left: i64,
    pub(super) bottom: i64,
    pub(super) right: i64,
    pub(super) top: i64,
}

#[derive(Default)]
pub(super) struct Block {
    pub(super) glyphs: Vec<Placed>,
    pub(super) rules: Vec<Bar>,
    pub(super) width: i64,
    /// The highest and lowest ink, the second counted downwards; `None` while nothing paints.
    pub(super) ink: Option<Bar>,
    /// The italic correction of the last glyph.
    pub(super) italic: i64,
    /// Characters standing on the line, one or a word of them, which scripts are placed on by
    /// the font's shifts alone: a `_2` sits as low after `\log` as after `x`.
    pub(super) characters: bool,
    /// A large operator, whose italic correction moves its subscript in.
    pub(super) large: bool,
}

impl Block {
    pub(super) fn height(&self) -> i64 {
        self.ink.map_or(0, |ink| ink.top.max(0))
    }

    pub(super) fn depth(&self) -> i64 {
        self.ink.map_or(0, |ink| ink.bottom.saturating_neg().max(0))
    }

    pub(super) fn cover(&mut self, bar: Bar) {
        self.ink = Some(self.ink.map_or(bar, |ink| Bar {
            left: ink.left.min(bar.left),
            bottom: ink.bottom.min(bar.bottom),
            right: ink.right.max(bar.right),
            top: ink.top.max(bar.top),
        }));
    }

    pub(super) fn rule(&mut self, bar: Bar) {
        self.rules.push(bar);
        self.cover(bar);
    }

    /// Puts `other` at (`x`, `y`) without moving the width.
    pub(super) fn place(&mut self, other: &Block, x: i64, y: i64) {
        let moved = |bar: Bar| Bar {
            left: bar.left.saturating_add(x),
            bottom: bar.bottom.saturating_add(y),
            right: bar.right.saturating_add(x),
            top: bar.top.saturating_add(y),
        };
        self.glyphs.extend(other.glyphs.iter().map(|g| Placed {
            x: g.x.saturating_add(x),
            y: g.y.saturating_add(y),
            ..*g
        }));
        self.rules.extend(other.rules.iter().map(|bar| moved(*bar)));
        if let Some(ink) = other.ink {
            self.cover(moved(ink));
        }
    }

    pub(super) fn append(&mut self, other: &Block) {
        self.place(other, self.width, 0);
        self.width = self.width.saturating_add(other.width);
    }
}
