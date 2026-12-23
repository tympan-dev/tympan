//! The command line's arguments, parsed by hand: a handful of options does not pay for a
//! dependency.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::markdown::{self, MdJob};

/// The help text.
pub const USAGE: &str = "\
usage:
  tympan check FIGURE [options]            report only
  tympan render FIGURE -o OUT.svg|OUT.png|OUT.gif [options]
  tympan md render FILE.md...              write the figures Markdown files name
  tympan md check FILE.md...               exit 1 if any of them is out of date
  tympan explain CODE                      the catalogue entry for a diagnostic code
  tympan guide [TOPIC]                     how to write and refine a figure; read it first
  tympan kit check DIR [-o OUT.svg|.png]   read a kit alone, and draw its specimen
  tympan schema figure|kit                 the JSON Schema of a figure or a kit
  tympan --version | --help

options:
  --theme NAME        the kit theme (default: the figure's theme, else light)
  --kit DIR           use the kit in DIR instead of the built-in one
  --format json|text  how the report is printed (default: json)
  --geometry          add where every item was placed (json only)
  --before OLD        check: what changed since OLD, an earlier source; - is standard input
  --deny-warnings     warnings fail the run
  --width PX          png, gif: the width in pixels (default: one to a scene unit)
  --scale N           png, gif: device pixels to one of --width (default: 1)
  --snap-width PX     svg: put the rules on whole pixels at this width
  --themes light,dark render: OUT.light.svg and OUT.dark.svg (or .png, .gif)

A Markdown file names a figure with <!-- tympan: path/figure.toml --> on a line of its own.
md takes only --format and --deny-warnings.

exit status: 0 the figure passed, 1 it has findings, 2 the input could not be used.
";

/// How the report is printed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Format {
    #[default]
    Json,
    Text,
}

/// What `render` writes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Output {
    /// An SVG, snapped for a width when one is given.
    Svg { snap_width: Option<u32> },
    /// A PNG.
    Png { width: Option<u32>, scale: u32 },
    /// An animated GIF.
    Gif { width: Option<u32>, scale: u32 },
}

/// A run of `check` or `render`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Job {
    pub figure: PathBuf,
    /// The file to draw; absent for `check`.
    pub out: Option<PathBuf>,
    /// The form of `out`; absent for `check`.
    pub output: Option<Output>,
    pub kit: Option<PathBuf>,
    /// Empty when not given.
    pub theme: String,
    /// The themes of `--themes`; empty when not given.
    pub themes: Vec<String>,
    pub format: Format,
    pub geometry: bool,
    pub deny_warnings: bool,
    /// The earlier version of `--before`; `-` is standard input.
    pub before: Option<PathBuf>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Command {
    Help,
    Version,
    /// The guide, or the part of it that is named.
    Guide(Option<String>),
    KitCheck(KitJob),
    /// The JSON Schema of the format that is named.
    Schema(String),
    Explain(String),
    Run(Job),
    Md(MdJob),
}

/// What `kit check` was asked for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KitJob {
    /// The kit's directory.
    pub kit: PathBuf,
    /// Where the specimen is drawn: a picture to each theme, and the figure beside them.
    pub out: Option<PathBuf>,
    pub format: Format,
    pub deny_warnings: bool,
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
        Some("guide") => match (arguments.next(), arguments.next()) {
            (topic, None) => Ok(Command::Guide(
                topic.map(|t| t.to_string_lossy().into_owned()),
            )),
            _ => Err("'guide' takes at most one topic, such as charts.".to_owned()),
        },
        Some("kit") => match arguments.next().as_deref().and_then(OsStr::to_str) {
            Some("check") => kit_check(arguments).map(Command::KitCheck),
            _ => Err("'kit' has one command: 'tympan kit check DIR'.".to_owned()),
        },
        Some("schema") => match (arguments.next(), arguments.next()) {
            (Some(format), None) => Ok(Command::Schema(format.to_string_lossy().into_owned())),
            _ => Err("'schema' takes one format: figure or kit.".to_owned()),
        },
        Some("explain") => match (arguments.next(), arguments.next()) {
            (Some(code), None) => Ok(Command::Explain(code.to_string_lossy().into_owned())),
            _ => Err("'explain' takes one diagnostic code, such as G004.".to_owned()),
        },
        Some("md") => markdown::parse(arguments).map(Command::Md),
        Some("check") => job(false, arguments),
        Some("render") => job(true, arguments),
        _ => Err(format!(
            "'{}' is not a command of this version; try 'tympan --help'.",
            first.to_string_lossy()
        )),
    }
}

fn kit_check(mut arguments: impl Iterator<Item = OsString>) -> Result<KitJob, String> {
    let (mut kit, mut out, mut format) = (None, None, None);
    let mut deny_warnings = false;
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some(name @ ("-o" | "--output")) => {
                let value = arguments.next().filter(|v| !v.is_empty());
                let value = value.ok_or_else(|| format!("'{name}' needs a value."))?;
                once(name, &mut out, PathBuf::from(value))?;
            }
            Some(name @ "--format") => {
                let given = match arguments.next().as_deref().and_then(OsStr::to_str) {
                    Some("json") => Format::Json,
                    Some("text") => Format::Text,
                    _ => return Err("'--format' is json or text.".to_owned()),
                };
                once(name, &mut format, given)?;
            }
            Some("--deny-warnings") => deny_warnings = true,
            Some(option) if option.starts_with('-') => {
                return Err(format!("'{option}' is not an option of 'kit check'."));
            }
            _ if kit.is_none() => kit = Some(PathBuf::from(argument)),
            _ => return Err("'kit check' takes one kit directory.".to_owned()),
        }
    }
    let kit = kit.ok_or("No kit directory was given.")?;
    let drawable = out
        .as_deref()
        .is_none_or(|o: &Path| o.extension().is_some_and(|e| e == "svg" || e == "png"));
    if !drawable {
        return Err("The specimen is written as OUT.svg or OUT.png.".to_owned());
    }
    Ok(KitJob {
        kit,
        out,
        format: format.unwrap_or(Format::Json),
        deny_warnings,
    })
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
    let mut figure: Option<PathBuf> = None;
    let mut out = None;
    let mut kit = None;
    let mut theme = None;
    let mut themes = None;
    let mut format = None;
    let (mut width, mut scale, mut snap_width) = (None, None, None);
    let mut geometry = false;
    let mut deny_warnings = false;
    let mut before = None;
    let mut options = true;
    while let Some(argument) = arguments.next() {
        let text = argument.to_str().unwrap_or_default();
        if !options || !argument.as_encoded_bytes().starts_with(b"-") {
            if let Some(first) = &figure {
                return Err(format!(
                    "This command takes one figure, and '{}' follows '{}'.",
                    argument.to_string_lossy(),
                    first.display()
                ));
            }
            figure = Some(PathBuf::from(argument));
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
            "--before" if !render => once(name, &mut before, PathBuf::from(value()?))?,
            "--theme" => once(name, &mut theme, value()?.to_string_lossy().into_owned())?,
            "--themes" if render => once(name, &mut themes, theme_list(&value()?)?)?,
            "--format" => {
                let given = match value()?.to_str() {
                    Some("json") => Format::Json,
                    Some("text") => Format::Text,
                    _ => return Err("'--format' is json or text.".to_owned()),
                };
                once(name, &mut format, given)?;
            }
            "--width" if render => once(name, &mut width, count(name, &value()?)?)?,
            "--scale" if render => once(name, &mut scale, count(name, &value()?)?)?,
            "--snap-width" if render => once(name, &mut snap_width, count(name, &value()?)?)?,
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
        return Err("'render' needs the file to write: -o OUT.svg, OUT.png or OUT.gif.".to_owned());
    }
    let output = match &out {
        Some(out) => Some(output_of(out, width, scale, snap_width)?),
        None => None,
    };
    let format = format.unwrap_or_default();
    if geometry && format == Format::Text {
        return Err("'--geometry' is part of the JSON report only.".to_owned());
    }
    if themes.is_some() && theme.is_some() {
        return Err("Give '--theme' or '--themes', not both.".to_owned());
    }
    Ok(Command::Run(Job {
        figure,
        out,
        output,
        kit,
        theme: theme.unwrap_or_default(),
        themes: themes.unwrap_or_default(),
        format,
        geometry,
        deny_warnings,
        before,
    }))
}

/// The form of `out`, by its extension, and the sizes that go with it.
fn output_of(
    out: &Path,
    width: Option<u32>,
    scale: Option<u32>,
    snap_width: Option<u32>,
) -> Result<Output, String> {
    let is = |extension: &str| {
        out.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(extension))
    };
    if is("svg") {
        if width.is_some() || scale.is_some() {
            return Err(
                "'--width' and '--scale' are for PNG; an SVG takes '--snap-width'.".to_owned(),
            );
        }
        Ok(Output::Svg { snap_width })
    } else if is("png") || is("gif") {
        if snap_width.is_some() {
            return Err("'--snap-width' is for SVG; a PNG or a GIF takes '--width'.".to_owned());
        }
        let scale = scale.unwrap_or(1);
        Ok(if is("gif") {
            Output::Gif { width, scale }
        } else {
            Output::Png { width, scale }
        })
    } else {
        Err(format!(
            "Tympan writes SVG, PNG and GIF, and '{}' ends in none of .svg, .png and .gif.",
            out.display()
        ))
    }
}

/// A whole number of at least 1.
fn count(name: &str, value: &OsString) -> Result<u32, String> {
    value
        .to_str()
        .and_then(|v| v.parse().ok())
        .filter(|&n| n > 0)
        .ok_or_else(|| format!("'{name}' is a whole number of at least 1."))
}

/// The names of `--themes`, each of which goes into a file name.
fn theme_list(value: &OsString) -> Result<Vec<String>, String> {
    let names: Vec<String> = value
        .to_string_lossy()
        .split(',')
        .map(str::to_owned)
        .collect();
    let plain = |name: &String| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    let twice = names
        .iter()
        .enumerate()
        .any(|(i, name)| names.iter().take(i).any(|before| before == name));
    if names.iter().all(plain) && !twice {
        Ok(names)
    } else {
        Err("'--themes' is a list of theme names such as light,dark.".to_owned())
    }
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
    fn the_output_follows_the_file_name() {
        let output = |line: &str| match parsed(line) {
            Ok(Command::Run(job)) => job.output,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            output("render a.toml -o b.PNG --width 830 --scale=2"),
            Some(Output::Png {
                width: Some(830),
                scale: 2
            })
        );
        assert_eq!(
            output("render a.toml -o b.png"),
            Some(Output::Png {
                width: None,
                scale: 1
            })
        );
        assert_eq!(
            output("render a.toml -o b.svg --snap-width 830"),
            Some(Output::Svg {
                snap_width: Some(830)
            })
        );
        assert_eq!(
            output("render a.toml -o b.gif --width 600"),
            Some(Output::Gif {
                width: Some(600),
                scale: 1
            })
        );
        assert_eq!(output("check a.toml"), None);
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
            "check a.toml --before",
            "render a.toml -o b.svg --before c.toml",
            "render a.toml",
            "render a.toml -o b.apng",
            "render a.toml -o b.gif --snap-width 800",
            "render a.toml -o b.png --width 0",
            "render a.toml -o b.png --width 8.5",
            "render a.toml -o b.png --snap-width 800",
            "render a.toml -o b.svg --width 800",
            "render a.toml -o b.svg --scale 2",
            "render a.toml -o b.png --width 1 --width 2",
            "render a.toml -o b.toml",
            "render a.toml -o b.svg -o c.svg",
            "render a.toml -o b.svg --themes light,light",
            "render a.toml -o b.svg --themes light,../x",
            "render a.toml -o b.svg --themes light --theme dark",
            "check a.toml --themes light,dark",
            "md",
            "md render",
            "md draw a.md",
            "md check a.md --kit k",
            "explain",
            "--version extra",
            "guide charts more",
        ] {
            assert!(parsed(line).is_err(), "{line}");
        }
    }
}
