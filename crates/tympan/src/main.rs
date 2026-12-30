//! The `tympan` command line ([diagnostics RFC, "Commands"]).
//!
//! This is the only code that touches the world. It reads the figure, hands its bytes to
//! [`tympan_engine::run`], publishes artifacts atomically through [`tauten::durable`] and
//! [`tauten::cap`] capabilities minted inside `#[tauten::startup]`, and prints the report.
//! Every failure is a report on standard output with exit status 1 or 2, bad arguments and a
//! panic included.
//!
//! [diagnostics RFC, "Commands"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#commands

mod args;
mod command;
mod files;
mod guide;
mod human;
mod kit;
mod markdown;
mod mcp;
mod options;
mod themes;

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use tauten::cap::{CapError, ReadDir, WriteDir};

/// In the static binary, in place of musl's allocator, which returns memory to the kernel as
/// soon as a size group empties and so pays an `mmap` and a `munmap` for many an allocation
/// made and freed in a loop ([#211]).
///
/// [#211]: https://github.com/tympan-dev/tympan/issues/211
#[cfg(target_env = "musl")]
#[global_allocator]
static ALLOCATOR: dlmalloc::GlobalDlmalloc = dlmalloc::GlobalDlmalloc;

use crate::command::{Printed, guarded};

/// Mints a read-only directory capability at the CLI startup boundary (`TAU-S050`).
#[tauten::startup]
pub(crate) fn open_read_dir(root: &Path) -> Result<ReadDir, CapError> {
    ReadDir::open(root)
}

/// Mints a read-write directory capability at the CLI startup boundary (`TAU-S050`).
#[tauten::startup]
pub(crate) fn open_write_dir(root: &Path) -> Result<WriteDir, CapError> {
    WriteDir::open_existing(root)
}

/// Opens a file that a person named on the command line. It may be a pipe (`/dev/stdin`, or what
/// a shell makes of `<(...)`), which has no directory that a [`ReadDir`] could be of.
#[tauten::startup]
pub(crate) fn open_named(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::File::open(path)
}

#[tauten::startup]
fn main() -> ExitCode {
    // A panic becomes a report: the default hook would put a bare message in its place.
    std::panic::set_hook(Box::new(|_| {}));
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    if matches!(args::parse(arguments.clone()), Ok(args::Command::Mcp)) {
        return ExitCode::from(mcp::serve());
    }
    let Printed { out, status } = guarded(move || command::execute(arguments));
    let mut stdout = std::io::stdout().lock();
    match stdout.write_all(&out).and_then(|()| stdout.flush()) {
        Ok(()) => ExitCode::from(status),
        // Nobody received the report, so the run must not look clean.
        Err(_) => ExitCode::from(2),
    }
}
