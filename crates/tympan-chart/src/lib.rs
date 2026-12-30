//! Charts from data: scales, ticks, exact positions, label placement and the drawing of a chart
//! ([charts RFC]). The crate does no I/O and takes its measurements through the model's
//! `Measure`, as layout does.
//!
//! [`place`] builds the scene and the drawing; the kernel judges the scene as it does a
//! diagram's, and [`findings`] adds what it cannot yet see: a label on a line.
//!
//! [charts RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#design-and-boundaries

mod apart;
mod findings;
mod leaders;
mod place;
pub mod scale;
pub mod stroke;
mod summary;

pub use apart::tenths as distance_to_the_eye;
pub use findings::{
    alike_to_the_eye, crowded, crowded_in, findings, looks_like_unix_time, stroke_finding,
    stroke_finding_in_group,
};
pub use place::{
    MIN_STEP_APART, Widening, default_size, diverging_ramp, pick_text_color, place, place_timeline,
    sequential_ramp, timeline_findings, timeline_stroke_finding, tints, tones, widenings,
};
pub use summary::summary;
