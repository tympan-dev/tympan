//! The command line's arguments, parsed by hand: a handful of options does not pay for a
//! dependency.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use tympan_engine::Code;

use crate::markdown::{self, MdJob};
use crate::options::{self, Cmd, Flag, Given, Read};

/// How the report is printed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Format {
    #[default]
    Json,
    Text,
}

/// What `check` or `render` produces.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Output {
    /// The report alone, with an optional plan.
    Check {
        width: Option<u32>,
        scale: u32,
        plan: bool,
    },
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
    pub output: Output,
    pub kit: Option<PathBuf>,
    /// Empty when not given.
    pub theme: String,
    /// The themes of `--themes`; empty when not given.
    pub themes: Vec<String>,
    /// Whether the paper is left out of the file.
    pub transparent: bool,
    /// Whether SVG text is emitted as `<text>` with embedded subsetted WOFF2 fonts.
    pub selectable_text: bool,
    pub upscale: bool,
    /// Whether each frame of `reveal` goes to a file of its own.
    pub frames: bool,
    pub format: Format,
    pub geometry: bool,
    pub deny_warnings: bool,
    /// The earlier version of `--before`; `-` is standard input.
    pub before: Option<PathBuf>,
}

/// A run of `fix`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FixJob {
    pub figure: PathBuf,
    /// Where to write the fixed figure; absent overwrites `figure`.
    pub out: Option<PathBuf>,
    /// Codes to limit the run to (`--code`); empty means all codes.
    pub codes: Vec<Code>,
    /// 1-based fix index (`--fix N`).
    pub pick: Option<usize>,
    pub dry_run: bool,
    pub kit: Option<PathBuf>,
    /// Empty when not given.
    pub theme: String,
    pub width: Option<u32>,
    pub scale: u32,
    pub upscale: bool,
    pub format: Format,
    pub deny_warnings: bool,
}

/// A run of `arrange`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArrangeJob {
    pub figure: PathBuf,
    /// Where to write the arranged figure; absent overwrites `figure`.
    pub out: Option<PathBuf>,
    /// Keep boxes already placed (`None`/`Some(true)` = `--keep`, `Some(false)` = `--all`).
    pub keep: Option<bool>,
    pub dry_run: bool,
    pub kit: Option<PathBuf>,
    /// Empty when not given.
    pub theme: String,
    pub width: Option<u32>,
    pub scale: u32,
    pub upscale: bool,
    pub format: Format,
    pub deny_warnings: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Command {
    /// The help that was asked for, of the program or of a command.
    Help(String),
    Version,
    /// The guide, or the part of it that is named.
    Guide(Option<String>),
    KitCheck(KitJob),
    /// The JSON Schema of the format that is named.
    Schema(String),
    Explain(String),
    Run(Job),
    Fix(FixJob),
    Arrange(ArrangeJob),
    Mcp,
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
        Some("--help" | "-h" | "help") => alone(Command::Help(options::usage()), arguments.next()),
        Some("--version" | "-V") => alone(Command::Version, arguments.next()),
        Some("check") => command(&options::CHECK, arguments, |operands, given| {
            job(false, operands, given)
        }),
        Some("render") => command(&options::RENDER, arguments, |operands, given| {
            job(true, operands, given)
        }),
        Some("fix") => command(&options::FIX, arguments, fix_job),
        Some("arrange") => command(&options::ARRANGE, arguments, arrange_job),
        Some("mcp") => command(&options::MCP, arguments, |operands, _| {
            if let Some(extra) = operands.first() {
                return Err(format!(
                    "'mcp' takes no arguments, found '{}'.",
                    extra.to_string_lossy()
                ));
            }
            Ok(Command::Mcp)
        }),
        Some("md") => markdown::parse(arguments),
        Some("kit") => match arguments.next().as_deref().and_then(OsStr::to_str) {
            Some("check") => command(&options::KIT_CHECK, arguments, kit_check),
            Some("--help" | "-h") => Ok(Command::Help(options::help(&options::KIT_CHECK))),
            _ => Err("'kit' has one command: 'tympan kit check DIR'.".to_owned()),
        },
        Some("explain") => command(&options::EXPLAIN, arguments, |operands, _| {
            one(operands)
                .map(Command::Explain)
                .ok_or_else(|| "'explain' takes one diagnostic code, such as G004.".to_owned())
        }),
        Some("schema") => command(&options::SCHEMA, arguments, |operands, _| {
            one(operands)
                .map(Command::Schema)
                .ok_or_else(|| "'schema' takes one format: figure or kit.".to_owned())
        }),
        Some("guide") => command(&options::GUIDE, arguments, |operands, _| {
            if operands.len() > 1 {
                return Err("'guide' takes at most one topic, such as charts.".to_owned());
            }
            Ok(Command::Guide(one(operands)))
        }),
        _ => Err(unknown(&first.to_string_lossy())),
    }
}

/// Why the first argument is nothing tympan knows.
fn unknown(first: &str) -> String {
    let typed = first.split_once('=').map_or(first, |(name, _)| name);
    match options::owners(typed) {
        Some(owners) => {
            format!("'{typed}' is an option of {owners}, and goes after the command.")
        }
        None => format!("'{first}' is not a command of this version; try 'tympan --help'."),
    }
}

/// Reads what follows a command's name: its help, or what `build` makes of the rest.
pub fn command(
    named: &Cmd,
    arguments: impl Iterator<Item = OsString>,
    build: impl FnOnce(Vec<OsString>, Vec<Given>) -> Result<Command, String>,
) -> Result<Command, String> {
    match options::read(named, arguments)? {
        Read::Help => Ok(Command::Help(options::help(named))),
        Read::Arguments { operands, options } => build(operands, options),
    }
}

/// The only operand, if there is exactly one.
fn one(operands: Vec<OsString>) -> Option<String> {
    match operands.as_slice() {
        [only] => Some(only.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// The values of the options that were given; which of them a command takes is in
/// [`crate::options`].
#[derive(Default)]
pub struct Settings {
    out: Option<PathBuf>,
    kit: Option<PathBuf>,
    before: Option<PathBuf>,
    theme: Option<String>,
    themes: Option<Vec<String>>,
    format: Option<Format>,
    width: Option<u32>,
    scale: Option<u32>,
    snap_width: Option<u32>,
    pub upscale: bool,
    transparent: bool,
    selectable_text: bool,
    frames: bool,
    geometry: bool,
    plan: bool,
    pub deny_warnings: bool,
    codes: Vec<Code>,
    fix: Option<usize>,
    dry_run: bool,
    keep: bool,
    all: bool,
}

impl Settings {
    pub fn of(given: Vec<Given>) -> Result<Self, String> {
        let mut all = Settings::default();
        for Given { flag, name, value } in given {
            let text = || value.to_string_lossy().into_owned();
            match flag {
                Flag::Out => once(name, &mut all.out, PathBuf::from(value))?,
                Flag::Kit => once(name, &mut all.kit, PathBuf::from(value))?,
                Flag::Before => once(name, &mut all.before, PathBuf::from(value))?,
                Flag::Theme => once(name, &mut all.theme, text())?,
                Flag::Themes => once(name, &mut all.themes, theme_list(&value)?)?,
                Flag::Format => {
                    let given = match value.to_str() {
                        Some("json") => Format::Json,
                        Some("text") => Format::Text,
                        _ => return Err("'--format' is json or text.".to_owned()),
                    };
                    once(name, &mut all.format, given)?;
                }
                Flag::Width => once(name, &mut all.width, count(name, &value)?)?,
                Flag::Scale => once(name, &mut all.scale, count(name, &value)?)?,
                Flag::SnapWidth => once(name, &mut all.snap_width, count(name, &value)?)?,
                Flag::SelectableText => all.selectable_text = true,
                Flag::Upscale => all.upscale = true,
                Flag::Transparent => all.transparent = true,
                Flag::Frames => all.frames = true,
                Flag::Geometry => all.geometry = true,
                Flag::Plan => all.plan = true,
                Flag::DenyWarnings => all.deny_warnings = true,
                Flag::Code => {
                    let parsed = value.to_str().and_then(Code::parse).ok_or_else(|| {
                        format!(
                            "'{}' is not a diagnostic code, such as G004.",
                            value.to_string_lossy()
                        )
                    })?;
                    all.codes.push(parsed);
                }
                Flag::Fix => {
                    let index = value
                        .to_str()
                        .and_then(|v| v.parse::<usize>().ok())
                        .filter(|&n| n > 0)
                        .ok_or_else(|| format!("'{name}' is a whole number of at least 1."))?;
                    once(name, &mut all.fix, index)?;
                }
                Flag::DryRun => all.dry_run = true,
                Flag::Keep => all.keep = true,
                Flag::All => all.all = true,
            }
        }
        Ok(all)
    }

    pub fn format(&self) -> Format {
        self.format.unwrap_or_default()
    }
}

fn kit_check(operands: Vec<OsString>, given: Vec<Given>) -> Result<Command, String> {
    let settings = Settings::of(given)?;
    let mut operands = operands.into_iter();
    let kit = operands.next().ok_or("No kit directory was given.")?;
    if operands.next().is_some() {
        return Err("'kit check' takes one kit directory.".to_owned());
    }
    let drawable = settings
        .out
        .as_deref()
        .is_none_or(|o: &Path| o.extension().is_some_and(|e| e == "svg" || e == "png"));
    if !drawable {
        return Err("The specimen is written as OUT.svg or OUT.png.".to_owned());
    }
    Ok(Command::KitCheck(KitJob {
        kit: PathBuf::from(kit),
        format: settings.format(),
        deny_warnings: settings.deny_warnings,
        out: settings.out,
    }))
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

fn arrange_job(operands: Vec<OsString>, given: Vec<Given>) -> Result<Command, String> {
    let settings = Settings::of(given)?;
    let mut operands = operands.into_iter();
    let figure = operands
        .next()
        .map(PathBuf::from)
        .ok_or("No figure file was given.")?;
    if let Some(next) = operands.next() {
        return Err(format!(
            "This command takes one figure, and '{}' follows '{}'.",
            next.to_string_lossy(),
            figure.display()
        ));
    }
    if settings.keep && settings.all {
        return Err("Give '--keep' or '--all', not both.".to_owned());
    }
    let format = settings.format();
    let keep = if settings.all {
        Some(false)
    } else if settings.keep {
        Some(true)
    } else {
        None
    };
    Ok(Command::Arrange(ArrangeJob {
        figure,
        out: settings.out,
        keep,
        dry_run: settings.dry_run,
        kit: settings.kit,
        theme: settings.theme.unwrap_or_default(),
        width: settings.width,
        scale: settings.scale.unwrap_or(1),
        upscale: settings.upscale,
        format,
        deny_warnings: settings.deny_warnings,
    }))
}

fn fix_job(operands: Vec<OsString>, given: Vec<Given>) -> Result<Command, String> {
    let settings = Settings::of(given)?;
    let mut operands = operands.into_iter();
    let figure = operands
        .next()
        .map(PathBuf::from)
        .ok_or("No figure file was given.")?;
    if let Some(next) = operands.next() {
        return Err(format!(
            "This command takes one figure, and '{}' follows '{}'.",
            next.to_string_lossy(),
            figure.display()
        ));
    }
    if settings.fix.is_some() && settings.codes.len() != 1 {
        return Err("'--fix' needs one '--code', such as --code G004 --fix 2.".to_owned());
    }
    let format = settings.format();
    Ok(Command::Fix(FixJob {
        figure,
        out: settings.out,
        codes: settings.codes,
        pick: settings.fix,
        dry_run: settings.dry_run,
        kit: settings.kit,
        theme: settings.theme.unwrap_or_default(),
        width: settings.width,
        scale: settings.scale.unwrap_or(1),
        upscale: settings.upscale,
        format,
        deny_warnings: settings.deny_warnings,
    }))
}

fn job(render: bool, operands: Vec<OsString>, given: Vec<Given>) -> Result<Command, String> {
    let settings = Settings::of(given)?;
    let mut operands = operands.into_iter();
    let figure = operands.next().map(PathBuf::from);
    let figure = figure.ok_or("No figure file was given.")?;
    if let Some(next) = operands.next() {
        return Err(format!(
            "This command takes one figure, and '{}' follows '{}'.",
            next.to_string_lossy(),
            figure.display()
        ));
    }
    if render && settings.out.is_none() {
        return Err("'render' needs the file to write: -o OUT.svg, OUT.png or OUT.gif.".to_owned());
    }
    let output = match &settings.out {
        Some(out) => output_of(out, settings.width, settings.scale, settings.snap_width)?,
        None => Output::Check {
            width: settings.width,
            scale: settings.scale.unwrap_or(1),
            plan: settings.plan,
        },
    };
    let format = settings.format();
    if settings.geometry && format == Format::Text {
        return Err("'--geometry' is part of the JSON report only.".to_owned());
    }
    if settings.plan && format == Format::Text {
        return Err("'--plan' is part of the JSON report only.".to_owned());
    }
    if settings.transparent && matches!(output, Output::Gif { .. }) {
        return Err(
            "'--transparent' is for SVG and PNG: a pixel of a GIF is opaque or clear, so every \
             soft edge would be fringed."
                .to_owned(),
        );
    }
    if settings.selectable_text && !matches!(output, Output::Svg { .. }) {
        return Err(
            "'--selectable-text' is for SVG only; PNG and GIF are raster images.".to_owned(),
        );
    }
    if settings.frames && matches!(output, Output::Gif { .. }) {
        return Err(
            "'--frames' writes SVG or PNG files; a GIF holds its frames in one file.".to_owned(),
        );
    }
    if settings.frames && settings.before.is_some() {
        return Err("Give '--frames' or '--before', not both.".to_owned());
    }
    if settings.themes.is_some() && settings.theme.is_some() {
        return Err("Give '--theme' or '--themes', not both.".to_owned());
    }
    Ok(Command::Run(Job {
        figure,
        out: settings.out,
        output,
        kit: settings.kit,
        theme: settings.theme.unwrap_or_default(),
        themes: settings.themes.unwrap_or_default(),
        transparent: settings.transparent,
        selectable_text: settings.selectable_text,
        upscale: settings.upscale,
        frames: settings.frames,
        format,
        geometry: settings.geometry,
        deny_warnings: settings.deny_warnings,
        before: settings.before,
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
        let Ok(Command::Fix(job)) =
            parsed("fix a.toml --code G004 --code W006 --dry-run -o b.toml --format text")
        else {
            panic!("refused");
        };
        assert_eq!(job.figure, PathBuf::from("a.toml"));
        assert_eq!(job.out, Some(PathBuf::from("b.toml")));
        assert_eq!(job.codes, vec![Code::G004, Code::W006]);
        assert!(job.dry_run);
        assert_eq!(job.format, Format::Text);
    }

    #[test]
    fn the_output_follows_the_file_name() {
        let output = |line: &str| match parsed(line) {
            Ok(Command::Run(job)) => job.output,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            output("render a.toml -o b.PNG --width 830 --scale=2"),
            Output::Png {
                width: Some(830),
                scale: 2
            }
        );
        assert_eq!(
            output("render a.toml -o b.png"),
            Output::Png {
                width: None,
                scale: 1
            }
        );
        assert_eq!(
            output("render a.toml -o b.svg --snap-width 830"),
            Output::Svg {
                snap_width: Some(830)
            }
        );
        assert_eq!(
            output("render a.toml -o b.gif --width 600"),
            Output::Gif {
                width: Some(600),
                scale: 1
            }
        );
        assert_eq!(
            output("check a.toml"),
            Output::Check {
                width: None,
                scale: 1,
                plan: false
            }
        );
        assert_eq!(
            output("check a.toml --width 800 --scale=2 --plan"),
            Output::Check {
                width: Some(800),
                scale: 2,
                plan: true
            }
        );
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
            "check a.toml --plan --format text",
            "render a.toml -o a.svg --plan",
            "check a.toml --width 0",
            "check a.toml --scale 0",
            "check a.toml --width 8.5",
            "check a.toml --width 800 --width 700",
            "check a.toml --snap-width 800",
            "check a.toml --before",
            "render a.toml -o b.svg --before c.toml",
            "render a.toml",
            "render a.toml -o b.apng",
            "render a.toml -o b.gif --snap-width 800",
            "render a.toml -o b.png --width 0",
            "render a.toml -o b.png --width 8.5",
            "render a.toml -o b.png --snap-width 800",
            "render a.toml -o b.png --selectable-text",
            "render a.toml -o b.gif --selectable-text",
            "check a.toml --selectable-text",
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
            "fix",
            "fix a.toml b.toml",
            "fix a.toml --fix 2",
            "fix a.toml --code G004 --code W006 --fix 2",
            "fix a.toml --code BAD",
            "fix a.toml --code G004 --fix 0",
            "fix a.toml --geometry",
        ] {
            assert!(parsed(line).is_err(), "{line}");
        }
    }
}
