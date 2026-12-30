//! The arguments of `md check` and `md render`.

use std::ffi::OsString;
use std::path::PathBuf;

use super::{Command, Format, Settings, command};
use crate::options;

/// A run of `md check` or `md render`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MdJob {
    pub render: bool,
    pub files: Vec<PathBuf>,
    pub format: Format,
    pub deny_warnings: bool,
    pub upscale: bool,
}

/// Parses what follows `md`.
pub fn parse(mut arguments: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let (render, named) = match arguments.next().as_ref().and_then(|a| a.to_str()) {
        Some("check") => (false, &options::MD_CHECK),
        Some("render") => (true, &options::MD_RENDER),
        Some("--help" | "-h") => {
            let both = [&options::MD_RENDER, &options::MD_CHECK].map(options::help);
            return Ok(Command::Help(both.join("\n")));
        }
        _ => return Err("'md' is followed by check or render.".to_owned()),
    };
    command(named, arguments, |operands, given| {
        let settings = Settings::of(given)?;
        if operands.is_empty() {
            return Err("No Markdown file was given.".to_owned());
        }
        Ok(Command::Md(MdJob {
            render,
            files: operands.into_iter().map(PathBuf::from).collect(),
            format: settings.reporting.format(),
            deny_warnings: settings.reporting.deny_warnings,
            upscale: settings.drawing.upscale,
        }))
    })
}
