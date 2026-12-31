//! Exact positions and ticks ([charts RFC, "Design and boundaries"]). Everything is integer:
//! a position is the exact place rounded once, half up, to a sub-unit.
//!
//! [charts RFC, "Design and boundaries"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#design-and-boundaries

mod number;
mod time;

pub use number::{
    Tick, along, axis_step, decade_down, grain, group_four, log, log_ends, log_minor, log_ticks,
    minus, multiples, numbers, points, round_down, round_up, step, up, written,
};
pub use time::{moment, x_ticks};
