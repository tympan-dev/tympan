//! The command line's arguments, parsed by hand: a handful of options does not pay for a
//! dependency.

use std::ffi::OsString;
use std::path::PathBuf;

/// The help text.
pub const USAGE: &str = "\
usage:
  tympan check FIGURE [options]            report only
  tympan render FIGURE -o OUT.svg [options]
  tympan explain CODE                      the catalogue entry for a diagnostic code
  tympan --version | --help

options:
  --theme NAME        the kit theme (default: the figure's theme, else light)
  --kit DIR           use the kit in DIR instead of the built-in one
  --format json|text  how the report is printed (default: json)
  --geometry          add where every item was placed (json only)
  --deny-warnings     warnings fail the run

exit status: 0 the figure passed, 1 it has findings, 2 the input could not be used.
";

/// How the report is printed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Format {
    #[default]
    Json,
    Text,
}

/// A run of `check` or `render`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Job {
    pub figure: PathBuf,
    /// The file to draw; absent for `check`.
    pub out: Option<PathBuf>,
    pub kit: Option<PathBuf>,
    /// Empty when not given.
    pub theme: String,
    pub format: Format,
    pub geometry: bool,
    pub deny_warnings: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Command {
    Help,
    Version,
    Explain(String),
    Run(Job),
}

/// Parses the arguments after the program's name, or says what is wrong with them.
pub fn parse(arguments: Vec<OsString>) -> Result<Command, String> {
    let mut arguments = arguments.into_iter();
    let Some(first) = arguments.next() else {
        return Err("No command was given; try 'tympan --help'.".to_owned());
    };
    match first.to_str() {
        Some("--help" | "-h" | "help") => alone(Command::Help, arguments.next()),
        Some("--version" | "-V") => alone(Command::Version, arguments.next()),
        Some("explain") => match (arguments.next(), arguments.next()) {
            (Some(code), None) => Ok(Command::Explain(code.to_string_lossy().into_owned())),
            _ => Err("'explain' takes one diagnostic code, such as G004.".to_owned()),
        },
        Some("check") => job(false, arguments),
        Some("render") => job(true, arguments),
        _ => Err(format!(
            "'{}' is not a command of this version; try 'tympan --help'.",
            first.to_string_lossy()
        )),
    }
}

fn alone(command: Command, next: Option<OsString>) -> Result<Command, String> {
    match next {
        None => Ok(command),
        Some(extra) => Err(format!(
            "Unexpected argument '{}'.",
            extra.to_string_lossy()
        )),
    }
}

fn job(render: bool, mut arguments: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut figure = None;
    let mut out = None;
    let mut kit = None;
    let mut theme = None;
    let mut format = None;
    let mut geometry = false;
    let mut deny_warnings = false;
    let mut options = true;
    while let Some(argument) = arguments.next() {
        let text = argument.to_str().unwrap_or_default();
        if !options || !argument.as_encoded_bytes().starts_with(b"-") {
            once("a second figure", &mut figure, PathBuf::from(argument))?;
            continue;
        }
        let (name, joined) = match text.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(OsString::from(value))),
            _ => (text, None),
        };
        let mut value = || {
            joined
                .clone()
                .or_else(|| arguments.next())
                .filter(|v| !v.is_empty())
                .ok_or_else(|| format!("'{name}' needs a value."))
        };
        match name {
            "--" if joined.is_none() => options = false,
            "-o" | "--output" if render => once(name, &mut out, PathBuf::from(value()?))?,
            "--kit" => once(name, &mut kit, PathBuf::from(value()?))?,
            "--theme" => once(name, &mut theme, value()?.to_string_lossy().into_owned())?,
            "--format" => {
                let given = match value()?.to_str() {
                    Some("json") => Format::Json,
                    Some("text") => Format::Text,
                    _ => return Err("'--format' is json or text.".to_owned()),
                };
                once(name, &mut format, given)?;
            }
            "--geometry" if joined.is_none() => geometry = true,
            "--deny-warnings" if joined.is_none() => deny_warnings = true,
            _ => {
                return Err(format!(
                    "'{}' is not an option of this command in this version; try 'tympan --help'.",
                    argument.to_string_lossy()
                ));
            }
        }
    }
    let figure = figure.ok_or("No figure file was given.")?;
    if render && out.is_none() {
        return Err("'render' needs the file to write: -o OUT.svg.".to_owned());
    }
    if let Some(out) = &out
        && !out
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
    {
        return Err(format!(
            "This version of Tympan writes SVG only, and '{}' does not end in .svg.",
            out.display()
        ));
    }
    let format = format.unwrap_or_default();
    if geometry && format == Format::Text {
        return Err("'--geometry' is part of the JSON report only.".to_owned());
    }
    Ok(Command::Run(Job {
        figure,
        out,
        kit,
        theme: theme.unwrap_or_default(),
        format,
        geometry,
        deny_warnings,
    }))
}

fn once<T>(what: &str, slot: &mut Option<T>, value: T) -> Result<(), String> {
    match slot.replace(value) {
        None => Ok(()),
        Some(_) => Err(format!("'{what}' was given twice.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &str) -> Result<Command, String> {
        parse(line.split(' ').map(OsString::from).collect())
    }

    #[test]
    fn options_are_read_in_any_order_and_either_form() {
        let Ok(Command::Run(job)) =
            parsed("render --theme=dark a.toml -o b.svg --format json --deny-warnings")
        else {
            panic!("refused");
        };
        assert_eq!(job.figure, PathBuf::from("a.toml"));
        assert_eq!(job.out, Some(PathBuf::from("b.svg")));
        assert_eq!((job.theme.as_str(), job.deny_warnings), ("dark", true));
        let Ok(Command::Run(job)) = parsed("check -- -odd.toml") else {
            panic!("refused");
        };
        assert_eq!(job.figure, PathBuf::from("-odd.toml"));
    }

    #[test]
    fn what_cannot_be_used_is_refused() {
        for line in [
            "draw a.toml",
            "check",
            "check a.toml b.toml",
            "check a.toml -o b.svg",
            "check a.toml --theme",
            "check a.toml --format xml",
            "check a.toml --geometry --format text",
            "check a.toml --width 800",
            "render a.toml",
            "render a.toml -o b.png",
            "render a.toml -o b.toml",
            "render a.toml -o b.svg -o c.svg",
            "explain",
            "--version extra",
        ] {
            assert!(parsed(line).is_err(), "{line}");
        }
    }
}
