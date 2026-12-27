//! A resolved kit: one theme of one kit, fonts loaded and colours in sRGB ([source and kit
//! RFC, "A kit"]).
//!
//! `tympan-kit` builds [`KitParts`]; [`Kit::new`] checks that every font a text role names is
//! there. The roles every figure may rely on are fields, so a kit without them cannot be
//! written.
//!
//! [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit

use crate::near;
use crate::outline::BoxShape;
use std::collections::BTreeMap;
use std::ops::Deref;

use tympan_kernel::Rect;

use crate::geom::{Insets, PathCommand, Point};
use crate::id::Name;

/// The index of a font in [`KitParts::fonts`] ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FontId(pub usize);

/// One font file, its digest already verified ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FontData {
    /// Its place in the kit.
    pub id: FontId,
    /// The file.
    pub bytes: Vec<u8>,
}

/// An OpenType feature setting: `kern`, `tnum` ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Feature {
    tag: [u8; 4],
    value: u32,
}

impl Feature {
    /// A tag of four printable ASCII characters and its value (1 on, 0 off), else `None`.
    #[must_use]
    pub fn new(tag: &str, value: u32) -> Option<Feature> {
        let tag: [u8; 4] = tag.as_bytes().try_into().ok()?;
        tag.iter()
            .all(|b| b.is_ascii_graphic())
            .then_some(Feature { tag, value })
    }

    /// The tag.
    #[must_use]
    pub fn tag(self) -> [u8; 4] {
        self.tag
    }

    /// The value.
    #[must_use]
    pub fn value(self) -> u32 {
        self.value
    }
}

/// A text role: how a kind of text is set ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TextStyle {
    /// The face.
    pub font: FontId,
    /// The em size.
    pub size: i32,
    /// The variable font's weight.
    pub weight: u16,
    /// The variable font's optical size; absent, it follows `size`.
    pub optical_size: Option<i32>,
    /// Added after every glyph.
    pub tracking: i32,
    /// Feature settings.
    pub features: Vec<Feature>,
    /// The distance between baselines.
    pub line_height: i32,
    /// Set in capitals.
    pub uppercase: bool,
    /// Maximum line width in sub-units before automatic balanced wrapping; absent, no wrapping.
    pub wrap_width: Option<i32>,
    /// Fallback faces tried in order when the primary face lacks a character.
    pub fallbacks: Vec<FontId>,
    /// Monospace face for inline `` `code` `` spans; absent, none.
    pub mono: Option<FontId>,
    /// Italic face for inline `*italic*` spans; absent, none.
    pub italic: Option<FontId>,
}

/// The text roles every kit has ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TextRoles {
    /// `title`: the figure's title.
    pub title: TextStyle,
    /// `box`: a box's label.
    pub label: TextStyle,
    /// `note`: the quieter second line.
    pub note: TextStyle,
    /// `group`: a container's heading.
    pub group: TextStyle,
    /// `edge`: an edge's label.
    pub edge: TextStyle,
}

/// An sRGB colour ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rgb8 {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

/// One hue and its tints ([source and kit RFC, "A kit"]). An edge is drawn in `line` and its
/// label in `text`.
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ColorRole {
    /// Behind text.
    pub fill: Rgb8,
    /// Routes and emphasized borders.
    pub line: Rgb8,
    /// Default box border; equals `line` when the kit states no calmer border derivation.
    pub border: Rgb8,
    /// Text on `fill` or on paper.
    pub text: Rgb8,
    /// An area that holds text in the colour of the paper: `line`, moved from the paper in
    /// lightness until that text reads at 4.5 to 1.
    pub solid: Rgb8,
}

/// How a box's [`crate::figure::BoxRole`] alters its appearance ([the look RFC]).
///
/// [the look RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-look.md
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BoxRoleStyle {
    /// Border width in sub-units; absent keeps the box style's own stroke.
    pub stroke: Option<i32>,
    /// Whether to draw with the colour role's `solid` fill and high-contrast text on it.
    pub solid: bool,
    /// Fill tint adjustment in percent (`-100..=100`): positive mixes `fill` toward `line`
    /// (deeper tint), negative mixes `fill` toward `paper` (`-100` = `paper`).
    pub fill_shift: i8,
    /// Border colour strength (`1..=100`): percentage of `line` (the rest is `paper`). `100`
    /// keeps full `line`.
    pub border_strength: u8,
    /// Whether the label uses `kit.muted` instead of the role's `text`.
    pub muted_text: bool,
}

/// Emphasis styles for `[box.<id>]` `role = "primary" | "quiet"` ([the look RFC]).
///
/// [the look RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-look.md
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RoleStyles {
    /// `role = "primary"`.
    pub primary: BoxRoleStyle,
    /// `role = "quiet"`.
    pub quiet: BoxRoleStyle,
}

impl Default for RoleStyles {
    fn default() -> RoleStyles {
        RoleStyles {
            primary: BoxRoleStyle {
                stroke: Some(2 * 1024),
                solid: false,
                fill_shift: 14,
                border_strength: 100,
                muted_text: false,
            },
            quiet: BoxRoleStyle {
                stroke: None,
                solid: false,
                fill_shift: -100,
                border_strength: 70,
                muted_text: true,
            },
        }
    }
}

/// A line of a `[colors]` value moved in lightness until it has 3 to 1 against the paper
/// ([kit format, "[colors]"]).
///
/// [kit format, "[colors]"]: https://github.com/tympan-dev/tympan/blob/main/docs/spec/kit.md#colors
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Moved {
    /// The value as written.
    pub from: Rgb8,
    /// The line as drawn.
    pub to: Rgb8,
}

/// The geometry of a box or container ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BoxStyle {
    /// Corner radius.
    pub radius: i32,
    /// Border width, drawn inside the box; 0 for none.
    pub stroke: i32,
    /// The dash and the gap of a border that is not solid: a box has them from its `border`, and
    /// no style of a kit states them.
    pub dash: Option<(i32, i32)>,
    /// Between the border and the content.
    pub padding: Insets,
    /// The colours of a box that names none; absent, the kit's neutral.
    pub color: Option<ColorRole>,
    /// Between a container's heading and its grid.
    pub heading_gap: i32,
    /// The outline; a container is a rectangle.
    pub shape: BoxShape,
    /// Strictly ascending widths in sub-units (even whole scene units) that a box without
    /// `width` snaps up to; empty disables quantized widths.
    pub widths: Vec<i32>,
}

/// What a box's `border` makes of the border of its style ([borders RFC, "`border`"]).
///
/// [borders RFC, "`border`"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-borders-and-words.md#border
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BorderStyle {
    /// Its width; absent, the style's own.
    pub stroke: Option<i32>,
    /// Dash and gap; absent, solid.
    pub dash: Option<(i32, i32)>,
}

impl BorderStyle {
    /// A box style with this border.
    #[must_use]
    pub fn on(self, style: &BoxStyle) -> BoxStyle {
        BoxStyle {
            stroke: self.stroke.unwrap_or(style.stroke),
            dash: self.dash,
            ..style.clone()
        }
    }
}

/// An arrowhead, already scaled for its style's stroke ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ArrowHead {
    /// From the base to the tip.
    pub length: i32,
    /// Across the base.
    pub width: i32,
}

/// The geometry of an edge ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EdgeStyle {
    /// Stroke width.
    pub stroke: i32,
    /// Radius of a bend.
    pub corner: i32,
    /// The head at the `to` end.
    pub head: Option<ArrowHead>,
    /// Between a label and its line.
    pub label_gap: i32,
    /// Kept free at each end of the leg that carries a label.
    pub label_margin: i32,
    /// The dash and the gap of a line that is not solid.
    pub dash: Option<(i32, i32)>,
}

/// The kit's distances between things ([source and kit RFC, "Rules of the format" and "A
/// kit"]; [kernel RFC, "Types"]).
///
/// [source and kit RFC, "Rules of the format" and "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
/// [kernel RFC, "Types"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#types
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spacing {
    /// The gap between columns, before routes and labels widen it.
    pub column_gap: i32,
    /// The gap between rows.
    pub row_gap: i32,
    /// The least distance between unrelated boxes.
    pub clearance: i32,
    /// Between the centre lines of two routes in one channel or lane.
    pub lane_pitch: i32,
    /// Between the drawing and the canvas edge.
    pub margin: Insets,
    /// Between the title and the figure's grid.
    pub title_gap: i32,
}

/// How a table is set: `[table]` of the kit over its text roles ([tables RFC, "What is
/// measured"]).
///
/// [tables RFC, "What is measured"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-tables-and-classes.md#what-is-measured
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TableStyle {
    /// The height of the head: an even number of whole units.
    pub head: i32,
    /// The height of a row: an even number of whole units, so that its middle is a whole one.
    pub row: i32,
    /// Between the side of the box and the words.
    pub padding: i32,
    /// Above the first row and below the last: whole units.
    pub inset: i32,
    /// Between the names and the types.
    pub column_gap: i32,
    /// Before the keys.
    pub key_gap: i32,
    /// The words of the head: the `box` role at `[table]`'s size.
    pub head_text: TextStyle,
    /// The names of the rows: the `edge` role.
    pub name_text: TextStyle,
    /// The types: the `note` role.
    pub type_text: TextStyle,
    /// The keys: the `group` role.
    pub key_text: TextStyle,
}

impl TableStyle {
    /// The built-in table over these text roles, in a kit whose lanes are `lane_pitch` apart: a
    /// row is no lower than that, so that a line may end at each of two neighbouring rows.
    #[must_use]
    pub fn standard(text: &TextRoles, lane_pitch: i32) -> TableStyle {
        let units = |n: i32| n.saturating_mul(1024);
        let set = |role: &TextStyle, size: i32| TextStyle {
            size: units(size),
            wrap_width: None,
            ..role.clone()
        };
        let pair = units(2);
        let lanes = lane_pitch
            .saturating_add(pair.saturating_sub(1))
            .div_euclid(pair)
            .saturating_mul(pair);
        TableStyle {
            head: units(34),
            row: units(26).max(lanes),
            padding: units(14),
            inset: units(6),
            column_gap: units(18),
            key_gap: units(14),
            head_text: set(&text.label, 16),
            name_text: set(&text.edge, 15),
            type_text: TextStyle {
                font: text.note.mono.unwrap_or(text.note.font),
                ..set(&text.note, 14)
            },
            // Two capitals side by side need less air than a heading of small capitals.
            key_text: TextStyle {
                tracking: text.group.tracking >> 1,
                ..set(&text.group, 11)
            },
        }
    }
}

/// A colour a symbol asks for, to be resolved against the box it is drawn on ([source and kit
/// RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// The box's [`ColorRole::fill`].
    Fill,
    /// The box's [`ColorRole::line`].
    Line,
    /// The box's [`ColorRole::text`].
    Text,
    /// The theme's paper.
    Paper,
    /// The theme's ink.
    Ink,
    /// This colour whatever the box.
    Fixed(Rgb8),
}

/// A stop of a linear gradient ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stop<C> {
    /// Where on the gradient, from 0 to 1024.
    pub at: u16,
    /// The colour there.
    pub color: C,
}

/// How an area is painted ([source and kit RFC, "A kit"]). `C` is [`Tone`] in a kit and
/// [`Rgb8`] in a drawing.
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Paint<C> {
    /// One colour.
    Solid(C),
    /// A linear gradient between two points.
    Linear {
        /// Where the gradient starts.
        from: Point,
        /// Where it ends.
        to: Point,
        /// Its colours, in order.
        stops: Vec<Stop<C>>,
    },
}

/// An outline drawn around a path ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stroke<C> {
    /// Its colour.
    pub color: C,
    /// Its width.
    pub width: i32,
}

/// One painted path of a symbol ([source and kit RFC, "A kit"]), in sub-units from the
/// symbol's origin.
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Shape<C> {
    /// The path.
    pub path: Vec<PathCommand>,
    /// Its inside.
    pub fill: Option<Paint<C>>,
    /// Its outline.
    pub stroke: Option<Stroke<C>>,
    /// Whether the outline's open ends are round, not cut square at the last point.
    pub round_caps: bool,
    /// Whether the outline's corners are round, not mitred.
    pub round_joins: bool,
}

/// Where edges meet a symbol, one place a side ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ports {
    /// Top.
    pub n: Point,
    /// Right.
    pub e: Point,
    /// Bottom.
    pub s: Point,
    /// Left.
    pub w: Point,
}

/// How a timeline is spaced ([timelines RFC]). Lengths in sub-units.
///
/// [timelines RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-timelines.md
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TimelineStyle {
    /// How high a bar is.
    pub bar_height: i32,
    /// The least distance between two bars, and between words and a bar that is not theirs.
    pub gap: i32,
    /// Between a lane's edge and its first and last rows.
    pub inset: i32,
    /// How wide and high the diamond of a point is.
    pub diamond: i32,
    /// The radius of a bar's corners.
    pub radius: i32,
    /// Between a bar's ends and the words in it.
    pub padding: i32,
    /// The width of the line of an arrow; its head is four fifths of a diagram's.
    pub arrow: i32,
}

impl Default for TimelineStyle {
    fn default() -> TimelineStyle {
        TimelineStyle {
            bar_height: 26 * 1024,
            gap: 6 * 1024,
            inset: 8 * 1024,
            diamond: 12 * 1024,
            radius: 4 * 1024,
            padding: 6 * 1024,
            arrow: 1536,
        }
    }
}

/// How a sequence diagram is spaced ([sequence RFC, "Design and boundaries"]). A kit states it
/// in `[sequence]`; what it does not state is as [`Default`] has it.
///
/// [sequence RFC, "Design and boundaries"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-sequence.md#design-and-boundaries
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SequenceStyle {
    /// The least distance between two lifelines.
    pub gap: i32,
    /// The least distance between two participants' boxes.
    pub box_gap: i32,
    /// Between words and the lifelines on either side of them, and under the last step.
    pub margin: i32,
    /// How far a message to oneself goes out.
    pub loop_width: i32,
    /// How far it goes down.
    pub loop_height: i32,
    /// How much of its participant's line colour a lifeline has, in percent; the rest is paper.
    pub lifeline: i32,
    /// The width of an activation bar, an even number of units.
    pub bar_width: i32,
    /// Between a group's frame and the outermost lifeline it holds.
    pub frame_inset: i32,
}

impl Default for SequenceStyle {
    fn default() -> SequenceStyle {
        SequenceStyle {
            gap: 112 * 1024,
            box_gap: 28 * 1024,
            margin: 14 * 1024,
            loop_width: 30 * 1024,
            loop_height: 20 * 1024,
            lifeline: 50,
            bar_width: 10 * 1024,
            frame_inset: 14 * 1024,
        }
    }
}

impl Symbol {
    /// The symbol's shapes in the colours of the box it is on, on a canvas of `paper` and `ink`.
    #[must_use]
    pub fn painted(&self, color: ColorRole, paper: Rgb8, ink: Rgb8) -> Vec<Shape<Rgb8>> {
        let tone = |tone: &Tone| match *tone {
            Tone::Fill => color.fill,
            Tone::Line => color.line,
            Tone::Text => color.text,
            Tone::Paper => paper,
            Tone::Ink => ink,
            Tone::Fixed(fixed) => fixed,
        };
        let paint = |paint: &Paint<Tone>| match paint {
            Paint::Solid(t) => Paint::Solid(tone(t)),
            Paint::Linear { from, to, stops } => Paint::Linear {
                from: *from,
                to: *to,
                stops: stops
                    .iter()
                    .map(|stop| Stop {
                        at: stop.at,
                        color: tone(&stop.color),
                    })
                    .collect(),
            },
        };
        self.shapes
            .iter()
            .map(|shape| Shape {
                path: shape.path.clone(),
                fill: shape.fill.as_ref().map(paint),
                stroke: shape.stroke.map(|s| Stroke {
                    color: tone(&s.color),
                    width: s.width,
                }),
                round_caps: shape.round_caps,
                round_joins: shape.round_joins,
            })
            .collect()
    }
}

/// A symbol: kit data with declared bounds and ports ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Symbol {
    /// Contains everything the shapes paint.
    pub bounds: Rect,
    /// Where edges attach.
    pub ports: Ports,
    /// Painted in order.
    pub shapes: Vec<Shape<Tone>>,
}

/// Everything in one theme of a kit, before [`Kit::new`] has checked it ([source and kit RFC,
/// "A kit"]). The required styles are `plain`, `container` and `edge`; the maps hold the
/// further ones a kit names.
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KitParts {
    /// The kit's name.
    pub name: String,
    /// The theme's name.
    pub theme: String,
    /// `sha256:...` of the kit's files.
    pub digest: String,
    /// The fonts; `fonts[i].id` is `FontId(i)`.
    pub fonts: Vec<FontData>,
    /// The background.
    pub paper: Rgb8,
    /// Text on paper.
    pub ink: Rgb8,
    /// Quieter text on paper: notes and headings.
    pub muted: Rgb8,
    /// The colours of a thing that names no colour role.
    pub neutral: ColorRole,
    /// Container colour roles by nesting depth (0 = outermost, 1 = nested, 2 = 2+ levels deep).
    pub panel_depths: [ColorRole; 3],
    /// Emphasis styles for box `role = "primary" | "quiet"`.
    pub role_styles: RoleStyles,
    /// The colour roles.
    pub colors: BTreeMap<Name, ColorRole>,
    /// The `[colors]` whose line, as written, would not be seen on this theme's paper, and
    /// what is drawn instead.
    pub moved: BTreeMap<Name, Moved>,
    /// Every theme of the kit, by name.
    pub themes: Vec<String>,
    /// Words people write for a colour that are no role, each with the role it stands for. They
    /// are suggested, never read as the role.
    pub color_words: BTreeMap<String, Name>,
    /// The required text roles.
    pub text: TextRoles,
    /// Further text roles.
    pub text_styles: BTreeMap<Name, TextStyle>,
    /// `box.plain`.
    pub plain: BoxStyle,
    /// `box.container`.
    pub container: BoxStyle,
    /// Further box styles.
    pub box_styles: BTreeMap<Name, BoxStyle>,
    /// `[border.<name>]`.
    pub borders: BTreeMap<Name, BorderStyle>,
    /// `[table]`.
    pub table: TableStyle,
    /// `edge.default`.
    pub edge: EdgeStyle,
    /// Further edge styles.
    pub edge_styles: BTreeMap<Name, EdgeStyle>,
    /// The symbols.
    pub symbols: BTreeMap<Name, Symbol>,
    /// Gaps, clearance, lane pitch and margins.
    pub spacing: Spacing,
    /// How a sequence is spaced.
    pub sequence: SequenceStyle,
    /// How a timeline is spaced.
    pub timeline: TimelineStyle,
    /// The smallest type that reads where a figure is shown, in pixels, 1024 to one (W014).
    pub min_px: i32,
    /// What sets the math of a figure that has it; a kit without one refuses math.
    pub math: Option<MathFace>,
}

/// The math font of a kit and how small its scripts may get.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MathFace {
    /// A font with a `MATH` table.
    pub font: FontId,
    /// Scripts are not set smaller than this.
    pub smallest: i32,
}

/// A font that is not where its id says ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct UnknownFont(pub FontId);

/// One theme of a kit, checked ([source and kit RFC, "A kit"]). Read through `Deref` to
/// [`KitParts`].
///
/// The role names are those of the kit file: a figure's `style = "plain"` or `text = "note"`
/// is looked up by [`Kit::box_style`] and [`Kit::text_style`], which give `None` for a name
/// the kit lacks (K003).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Kit {
    parts: KitParts,
    /// The style of a table's border.
    table_box: BoxStyle,
}

impl Deref for Kit {
    type Target = KitParts;

    fn deref(&self) -> &KitParts {
        &self.parts
    }
}

impl Kit {
    /// Checks that each font sits at its id and that every text role names one of them.
    ///
    /// # Errors
    ///
    /// The first [`UnknownFont`].
    pub fn new(parts: KitParts) -> Result<Kit, UnknownFont> {
        for (i, font) in parts.fonts.iter().enumerate() {
            if font.id != FontId(i) {
                return Err(UnknownFont(font.id));
            }
        }
        let t = &parts.text;
        let table = &parts.table;
        let required = [
            &t.title,
            &t.label,
            &t.note,
            &t.group,
            &t.edge,
            &table.head_text,
            &table.name_text,
            &table.type_text,
            &table.key_text,
        ];
        for style in required.into_iter().chain(parts.text_styles.values()) {
            if style.font.0 >= parts.fonts.len() {
                return Err(UnknownFont(style.font));
            }
            for &fallback in &style.fallbacks {
                if fallback.0 >= parts.fonts.len() {
                    return Err(UnknownFont(fallback));
                }
            }
            if let Some(mono) = style.mono
                && mono.0 >= parts.fonts.len()
            {
                return Err(UnknownFont(mono));
            }
            if let Some(italic) = style.italic
                && italic.0 >= parts.fonts.len()
            {
                return Err(UnknownFont(italic));
            }
        }
        if let Some(math) = parts.math
            && math.font.0 >= parts.fonts.len()
        {
            return Err(UnknownFont(math.font));
        }
        let table_box = BoxStyle {
            shape: BoxShape::Rectangle,
            // The head holds the round corners at the top whole, also where a small picture
            // rounds its height down by a pixel: so three eighths of it, and not half.
            radius: parts.plain.radius.min((table.head >> 3).saturating_mul(3)),
            widths: Vec::new(),
            ..parts.plain.clone()
        };
        Ok(Kit { parts, table_box })
    }

    /// The border of a table: that of a plain box, no rounder than the head can hold, and a
    /// rectangle whatever outline the kit gives plain boxes.
    #[must_use]
    pub fn table_box(&self) -> &BoxStyle {
        &self.table_box
    }

    /// How a message goes on about a colour the kit lacks: what it calls that colour, else the
    /// one close name, else a full stop.
    #[must_use]
    pub fn color_ending(&self, word: &str) -> String {
        match self.parts.color_words.get(&word.to_ascii_lowercase()) {
            Some(role) => near::its(word, role.as_str()),
            None => near::ending(word, self.parts.colors.keys().map(Name::as_str)),
        }
    }

    /// The same of a box style, which a word for a shape may mean.
    #[must_use]
    pub fn box_style_ending(&self, word: &str) -> String {
        let meant = BoxShape::meant_by(word)
            .map(BoxShape::name)
            .filter(|name| self.box_style(name).is_some());
        match meant {
            Some(name) => near::its(word, name),
            None => near::ending(word, self.box_style_names()),
        }
    }

    /// Every text role's name, the required ones first.
    pub fn text_style_names(&self) -> impl Iterator<Item = &str> {
        let more = self.parts.text_styles.keys().map(Name::as_str);
        ["title", "box", "note", "group", "edge"]
            .into_iter()
            .chain(more)
    }

    /// Every box style's name, the required ones first.
    pub fn box_style_names(&self) -> impl Iterator<Item = &str> {
        let more = self.parts.box_styles.keys().map(Name::as_str);
        ["plain", "container"].into_iter().chain(more)
    }

    /// Every edge style's name, the required one first.
    pub fn edge_style_names(&self) -> impl Iterator<Item = &str> {
        let more = self.parts.edge_styles.keys().map(Name::as_str);
        ["default"].into_iter().chain(more)
    }

    /// The text role of this name.
    #[must_use]
    pub fn text_style(&self, name: &str) -> Option<&TextStyle> {
        match name {
            "title" => Some(&self.parts.text.title),
            "box" => Some(&self.parts.text.label),
            "note" => Some(&self.parts.text.note),
            "group" => Some(&self.parts.text.group),
            "edge" => Some(&self.parts.text.edge),
            _ => Name::new(name).and_then(|n| self.parts.text_styles.get(&n)),
        }
    }

    /// The box style of this name.
    #[must_use]
    pub fn box_style(&self, name: &str) -> Option<&BoxStyle> {
        match name {
            "plain" => Some(&self.parts.plain),
            "container" => Some(&self.parts.container),
            _ => Name::new(name).and_then(|n| self.parts.box_styles.get(&n)),
        }
    }

    /// The border of this name.
    #[must_use]
    pub fn border(&self, name: &str) -> Option<BorderStyle> {
        Name::new(name).and_then(|n| self.parts.borders.get(&n).copied())
    }

    /// Every border's name.
    pub fn border_names(&self) -> impl Iterator<Item = &str> {
        self.parts.borders.keys().map(Name::as_str)
    }

    /// The edge style of this name.
    #[must_use]
    pub fn edge_style(&self, name: &str) -> Option<&EdgeStyle> {
        match name {
            "default" => Some(&self.parts.edge),
            _ => Name::new(name).and_then(|n| self.parts.edge_styles.get(&n)),
        }
    }
}
