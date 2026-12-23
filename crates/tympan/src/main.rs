//! The `tympan` command line.
//!
//! No command exists yet: this binary reports its version and refuses everything else with
//! exit status 2, the status the CLI contract reserves for input it cannot act on
//! (`docs/rfcs/2026-12-23-diagnostics-and-cli.md`).
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    match (arguments.next().as_deref(), arguments.next()) {
        (Some("--version" | "-V"), None) => {
            println!("tympan {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!(
                "tympan {}: no commands are implemented yet; see https://github.com/tympan-dev/tympan/milestones",
                env!("CARGO_PKG_VERSION")
            );
            ExitCode::from(2)
        }
    }
}
