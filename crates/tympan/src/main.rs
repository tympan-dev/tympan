//! The `tympan` command line ([diagnostics RFC, "Commands"]).
//!
//! This is the only code that touches the world. It reads the figure, hands its bytes to
//! [`tympan_engine::run`], writes the artifact through a temporary file renamed into place and
//! prints the report. Every failure is a report on standard output with exit status 1 or 2,
//! bad arguments and a panic included.
//!
//! [diagnostics RFC, "Commands"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#commands

mod args;
mod command;
mod files;
mod human;
mod kit;
mod markdown;
mod options;
mod themes;

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

use crate::command::{Printed, guarded};

fn main() -> ExitCode {
    // A panic becomes a report: the default hook would put a bare message in its place.
    std::panic::set_hook(Box::new(|_| {}));
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Printed { out, status } = guarded(move || command::execute(arguments));
    let mut stdout = std::io::stdout().lock();
    match stdout.write_all(&out).and_then(|()| stdout.flush()) {
        Ok(()) => ExitCode::from(status),
        // Nobody received the report, so the run must not look clean.
        Err(_) => ExitCode::from(2),
    }
}
