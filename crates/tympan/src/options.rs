//! Every command and every option it takes, once: the parser accepts what stands here and
//! nothing else, and `--help` prints it.

use std::ffi::OsString;

/// What an option means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flag {
    Out,
    Theme,
    Kit,
    Format,
    Geometry,
    Plan,
    Before,
    DenyWarnings,
    Width,
    Scale,
    Upscale,
    SnapWidth,
    SelectableText,
    Themes,
    Transparent,
    Frames,
    Code,
    Fix,
    DryRun,
    Keep,
    All,
}

/// One option of a command.
pub struct Opt {
    pub flag: Flag,
    /// `-o`, or empty.
    pub short: &'static str,
    pub long: &'static str,
    /// The name of its value in the help; empty when it takes none.
    pub value: &'static str,
    /// What it does and what holds without it, in one line.
    pub help: &'static str,
}

/// One command.
pub struct Cmd {
    pub name: &'static str,
    /// What follows `tympan` on its line of usage.
    pub usage: &'static str,
    /// Its line in `tympan --help`; empty where the usage leaves no room.
    pub short: &'static str,
    /// What it does, in one line.
    pub about: &'static str,
    pub options: &'static [Opt],
    /// What follows `tympan` in the example.
    pub example: &'static str,
    /// What exit status 0, 1 and 2 mean; empty for a status the command never has.
    pub exit: [&'static str; 3],
}

const fn opt(flag: Flag, long: &'static str, value: &'static str, help: &'static str) -> Opt {
    Opt {
        flag,
        short: "",
        long,
        value,
        help,
    }
}

const fn out(help: &'static str) -> Opt {
    Opt {
        flag: Flag::Out,
        short: "-o",
        long: "--output",
        value: "OUT",
        help,
    }
}

const THEME: Opt = opt(
    Flag::Theme,
    "--theme",
    "NAME",
    "the kit theme (default: the figure's theme, else light)",
);
const KIT: Opt = opt(
    Flag::Kit,
    "--kit",
    "DIR",
    "the kit in DIR (default: the figure's, else built-in)",
);
const FORMAT: Opt = opt(
    Flag::Format,
    "--format",
    "json|text",
    "how the report is printed (default: json)",
);
const GEOMETRY: Opt = opt(
    Flag::Geometry,
    "--geometry",
    "",
    "add where every item was placed (json only)",
);
const PLAN: Opt = opt(
    Flag::Plan,
    "--plan",
    "",
    "check: add how to draw it in another app (json only)",
);
const BEFORE: Opt = opt(
    Flag::Before,
    "--before",
    "OLD",
    "check: what changed since OLD; - is standard input",
);
const DENY_WARNINGS: Opt = opt(
    Flag::DenyWarnings,
    "--deny-warnings",
    "",
    "warnings fail the run",
);
const WIDTH: Opt = opt(
    Flag::Width,
    "--width",
    "PX",
    "png, gif: maximum width in pixels (default: natural)",
);
const SCALE: Opt = opt(
    Flag::Scale,
    "--scale",
    "N",
    "device pixels per pixel of width (default: 1)",
);
const UPSCALE: Opt = opt(
    Flag::Upscale,
    "--upscale",
    "",
    "allow a wider page to enlarge the figure",
);
const SNAP_WIDTH: Opt = opt(
    Flag::SnapWidth,
    "--snap-width",
    "PX",
    "svg: snap to whole pixels up to this width",
);
const SELECTABLE_TEXT: Opt = opt(
    Flag::SelectableText,
    "--selectable-text",
    "",
    "svg: write <text> with embedded subsetted WOFF2 fonts",
);
const THEMES: Opt = opt(
    Flag::Themes,
    "--themes",
    "light,dark",
    "render: a file to each theme, as OUT.light.svg",
);

const TRANSPARENT: Opt = opt(
    Flag::Transparent,
    "--transparent",
    "",
    "svg, png: leave the theme's paper out",
);

const FRAMES: Opt = opt(
    Flag::Frames,
    "--frames",
    "",
    "svg, png: a file to each `reveal` frame, f.1.png on",
);

const CODE: Opt = opt(
    Flag::Code,
    "--code",
    "CODE",
    "fix: limit to this code (repeatable)",
);

const FIX_INDEX: Opt = opt(
    Flag::Fix,
    "--fix",
    "N",
    "fix: take the Nth fix (needs one --code)",
);

const DRY_RUN: Opt = opt(
    Flag::DryRun,
    "--dry-run",
    "",
    "report what would change; write nothing",
);

const KEEP: Opt = opt(
    Flag::Keep,
    "--keep",
    "",
    "arrange: keep boxes already in areas pinned (default)",
);

const ALL: Opt = opt(
    Flag::All,
    "--all",
    "",
    "arrange: re-arrange every box, ignoring prior areas",
);

const JUDGED: [&str; 3] = [
    "the figure passed",
    "it has findings",
    "the input could not be used",
];

pub const CHECK: Cmd = Cmd {
    name: "check",
    usage: "check FIGURE [options]",
    short: "report only",
    about: "Lay out a figure and report on it; nothing is written.",
    options: &[
        THEME,
        KIT,
        FORMAT,
        GEOMETRY,
        PLAN,
        BEFORE,
        DENY_WARNINGS,
        Opt {
            help: "width to check (default: target.width_px, else 830)",
            ..WIDTH
        },
        SCALE,
        UPSCALE,
    ],
    example: "check figure.toml --format text",
    exit: JUDGED,
};

pub const RENDER: Cmd = Cmd {
    name: "render",
    usage: "render FIGURE -o OUT.svg|OUT.png|OUT.gif [options]",
    short: "",
    about: "Draw a figure and report on it; a failed run writes nothing.",
    options: &[
        out("the file to write: .svg, .png or .gif (required)"),
        THEME,
        KIT,
        FORMAT,
        GEOMETRY,
        DENY_WARNINGS,
        WIDTH,
        SCALE,
        SNAP_WIDTH,
        SELECTABLE_TEXT,
        UPSCALE,
        THEMES,
        TRANSPARENT,
        FRAMES,
    ],
    example: "render figure.toml -o figure.png --width 830",
    exit: JUDGED,
};

pub const FIX: Cmd = Cmd {
    name: "fix",
    usage: "fix FIGURE [options]",
    short: "apply tried fixes to a figure",
    about: "Apply tried fixes to a figure, checking after each; keep only improvements.",
    options: &[
        CODE,
        FIX_INDEX,
        DRY_RUN,
        out("write the fixed figure to OUT (default: in place)"),
        THEME,
        KIT,
        FORMAT,
        DENY_WARNINGS,
        Opt {
            help: "width to check (default: target.width_px, else 830)",
            ..WIDTH
        },
        SCALE,
        UPSCALE,
    ],
    example: "fix figure.toml --dry-run --format text",
    exit: JUDGED,
};

pub const MD_RENDER: Cmd = Cmd {
    name: "md render",
    usage: "md render FILE.md...",
    short: "write the figures Markdown files name",
    about: "Draw the figures Markdown files name, light and dark.",
    options: &[FORMAT, DENY_WARNINGS, UPSCALE],
    example: "md render README.md",
    exit: [
        "the images and the markup are written",
        "a figure has findings",
        "a file, a marker or a figure could not be used",
    ],
};

pub const MD_CHECK: Cmd = Cmd {
    name: "md check",
    usage: "md check FILE.md...",
    short: "exit 1 if any of them is out of date",
    about: "Tell whether the figures of Markdown files are up to date.",
    options: &[FORMAT, DENY_WARNINGS, UPSCALE],
    example: "md check README.md",
    exit: [
        "every image and its markup are up to date",
        "one is stale or missing, or a figure has findings",
        "a file, a marker or a figure could not be used",
    ],
};

pub const EXPLAIN: Cmd = Cmd {
    name: "explain",
    usage: "explain CODE",
    short: "what a diagnostic code means",
    about: "Print what a diagnostic code means and what to do about it.",
    options: &[],
    example: "explain G004",
    exit: ["the entry is printed", "", "there is no such code"],
};

pub const GUIDE: Cmd = Cmd {
    name: "guide",
    usage: "guide [TOPIC]",
    short: "how to write a figure; read it first",
    about: "Print the guide to writing a figure, or its part on TOPIC.",
    options: &[],
    example: "guide charts",
    exit: ["the guide is printed", "", "there is no such topic"],
};

pub const KIT_CHECK: Cmd = Cmd {
    name: "kit check",
    usage: "kit check DIR [-o OUT.svg|.png]",
    short: "read a kit alone, draw its specimen",
    about: "Read a kit by itself and report its faults.",
    options: &[
        out("draw the specimen to OUT.svg or OUT.png (default: no)"),
        FORMAT,
        DENY_WARNINGS,
    ],
    example: "kit check house -o specimen.svg",
    exit: [
        "the kit passed",
        "it has findings",
        "the kit could not be used",
    ],
};

pub const SCHEMA: Cmd = Cmd {
    name: "schema",
    usage: "schema figure|kit|plan",
    short: "the JSON Schema of each format",
    about: "Print the JSON Schema of a figure, a kit's kit.toml or a drawing plan.",
    options: &[],
    example: "schema figure",
    exit: ["the schema is printed", "", "there is no such schema"],
};

pub const ARRANGE: Cmd = Cmd {
    name: "arrange",
    usage: "arrange FIGURE [options]",
    short: "find and write a clean areas grid",
    about: "Search grid arrangements, check finalists, and write `areas` back.",
    options: &[
        KEEP,
        ALL,
        DRY_RUN,
        out("write the arranged figure to OUT instead of FIGURE"),
        THEME,
        KIT,
        FORMAT,
        DENY_WARNINGS,
        Opt {
            help: "width to check (default: target.width_px, else 830)",
            ..WIDTH
        },
        SCALE,
        UPSCALE,
    ],
    example: "arrange passes.toml --format text",
    exit: JUDGED,
};

pub const MCP: Cmd = Cmd {
    name: "mcp",
    usage: "mcp",
    short: "JSON-RPC 2.0 MCP server on stdio",
    about: "Serve Tympan tools (guide, check, render, fix, arrange) over stdio.",
    options: &[],
    example: "mcp",
    exit: ["closed cleanly on EOF", "", "bad arguments"],
};

/// Every command, in the order `tympan --help` lists them.
pub const COMMANDS: [&Cmd; 11] = [
    &CHECK, &RENDER, &FIX, &ARRANGE, &MCP, &MD_RENDER, &MD_CHECK, &EXPLAIN, &GUIDE, &KIT_CHECK,
    &SCHEMA,
];

/// An option that was given.
pub struct Given {
    pub flag: Flag,
    /// As it was typed, such as `-o`.
    pub name: &'static str,
    /// Empty for an option without a value.
    pub value: OsString,
}

/// The arguments of one command.
pub enum Read {
    /// `--help` or `-h` was among them.
    Help,
    Arguments {
        operands: Vec<OsString>,
        options: Vec<Given>,
    },
}

/// Sorts what follows a command's name into operands and the options of its table.
pub fn read(command: &Cmd, mut arguments: impl Iterator<Item = OsString>) -> Result<Read, String> {
    let (mut operands, mut options) = (Vec::new(), Vec::new());
    let mut ended = false;
    while let Some(argument) = arguments.next() {
        let bytes = argument.as_encoded_bytes();
        // A lone `-` is no option.
        if ended || bytes.len() < 2 || !bytes.starts_with(b"-") {
            operands.push(argument);
            continue;
        }
        let text = argument.to_string_lossy();
        let (typed, joined) = match text.split_once('=') {
            Some((typed, value)) if typed.starts_with("--") => (typed, Some(OsString::from(value))),
            _ => (&*text, None),
        };
        match (typed, &joined) {
            ("--help" | "-h", None) => return Ok(Read::Help),
            ("--", None) => {
                ended = true;
                continue;
            }
            _ => {}
        }
        let Some((option, name)) = find(command, typed) else {
            return Err(refusal(command, typed));
        };
        let value = if option.value.is_empty() {
            if joined.is_some() {
                return Err(format!("'{name}' takes no value."));
            }
            OsString::new()
        } else {
            joined
                .or_else(|| arguments.next())
                .filter(|v| !v.is_empty())
                .ok_or_else(|| format!("'{name}' needs a value."))?
        };
        options.push(Given {
            flag: option.flag,
            name,
            value,
        });
    }
    Ok(Read::Arguments { operands, options })
}

/// The option of `command` that is typed `typed`, and that spelling of it.
fn find(command: &Cmd, typed: &str) -> Option<(&'static Opt, &'static str)> {
    command.options.iter().find_map(|option| {
        [option.short, option.long]
            .into_iter()
            .find(|name| !name.is_empty() && *name == typed)
            .map(|name| (option, name))
    })
}

/// The commands that take the option typed `typed`, as `check and render`.
pub fn owners(typed: &str) -> Option<String> {
    let names: Vec<&str> = COMMANDS
        .iter()
        .filter(|command| find(command, typed).is_some())
        .map(|command| command.name)
        .collect();
    match names.split_last() {
        None => None,
        Some((last, [])) => Some((*last).to_owned()),
        Some((last, others)) => Some(format!("{} and {last}", others.join(", "))),
    }
}

/// Why `command` does not take `typed`, and which command does.
fn refusal(command: &Cmd, typed: &str) -> String {
    let name = command.name;
    let whose = match owners(typed) {
        Some(owners) => format!("It is an option of {owners}. "),
        None => String::new(),
    };
    // The kit of an embedded figure is named where the figure is.
    let marker = match typed {
        "--kit" if name.starts_with("md ") => "A kit is named in the marker, as kit=DIR. ",
        _ => "",
    };
    format!("'{typed}' is not an option of '{name}'. {whose}{marker}See 'tympan {name} --help'.")
}

/// The line of one option: its names and value, then what it does.
fn line(option: &Opt) -> String {
    let mut name = match option.short {
        "" => option.long.to_owned(),
        short => format!("{short}, {}", option.long),
    };
    if !option.value.is_empty() {
        name = format!("{name} {}", option.value);
    }
    format!("  {name:<19} {}\n", option.help)
}

/// What `tympan COMMAND --help` prints.
pub fn help(command: &Cmd) -> String {
    let Cmd {
        usage,
        about,
        example,
        ..
    } = command;
    let mut out = format!("usage: tympan {usage}\n\n{about}\n\noptions:\n");
    out.extend(command.options.iter().map(line));
    out.push_str("  -h, --help          print this help\n");
    out.push_str(&format!("\nexample:\n  tympan {example}\n\nexit status:\n"));
    for (status, meaning) in command.exit.iter().enumerate() {
        if !meaning.is_empty() {
            out.push_str(&format!("  {status}  {meaning}\n"));
        }
    }
    out
}

/// What `tympan --help` prints.
pub fn usage() -> String {
    let mut out = String::from("usage:\n");
    for command in COMMANDS {
        let start = format!("  tympan {}", command.usage);
        match command.short {
            "" => out.push_str(&format!("{start}\n")),
            short => out.push_str(&format!("{start:<43}{short}\n")),
        }
    }
    out.push_str("  tympan COMMAND --help                    its options and an example\n");
    out.push_str("  tympan --version | --help\n\noptions:\n");
    let mut listed: Vec<Flag> = vec![Flag::Out];
    for option in COMMANDS.iter().flat_map(|command| command.options) {
        if !listed.contains(&option.flag) {
            listed.push(option.flag);
            out.push_str(&line(option));
        }
    }
    out.push_str(
        "\nA Markdown file names a figure with <!-- tympan: path/figure.toml --> on a\n\
         line of its own.\n\n\
         exit status: 0 the figure passed, 1 it has findings, 2 the input could not\n\
         be used.\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::{self, Command};

    fn parsed(words: &[&str]) -> Result<Command, String> {
        args::parse(
            words
                .iter()
                .flat_map(|w| w.split(' '))
                .map(OsString::from)
                .collect(),
        )
    }

    fn fits(text: &str) {
        for line in text.lines() {
            assert!(line.chars().count() <= 80, "{line}");
        }
    }

    #[test]
    fn every_command_explains_itself_and_every_option_of_it() {
        fits(&usage());
        for command in COMMANDS {
            let text = help(command);
            fits(&text);
            for asked in ["--help", "-h"] {
                assert_eq!(
                    parsed(&[command.name, asked]),
                    Ok(Command::Help(text.clone()))
                );
            }
            assert!(usage().contains(&format!("  tympan {}", command.usage)));
            assert!(!command.about.is_empty());
            assert!(command.exit.iter().any(|meaning| !meaning.is_empty()));
            for option in command.options {
                assert!(!option.help.is_empty(), "{}", option.long);
                assert!(text.contains(&line(option)), "{}", option.long);
                assert!(usage().contains(option.long) || option.flag == Flag::Out);
            }
            let example = parsed(&[command.example]);
            assert!(
                matches!(&example, Ok(c) if !matches!(c, Command::Help(_))),
                "{}: {example:?}",
                command.example
            );
        }
    }

    #[test]
    fn every_option_of_every_command_is_read() {
        for command in COMMANDS {
            for option in command.options {
                let value = match option.flag {
                    Flag::Out => "b.png",
                    Flag::Theme => "dark",
                    Flag::Kit => "house",
                    Flag::Format => "text",
                    Flag::Before => "old.toml",
                    Flag::Width | Flag::Scale | Flag::SnapWidth | Flag::Fix => "2",
                    Flag::Code => "G004",
                    Flag::Themes => "light,dark",
                    Flag::Transparent
                    | Flag::SelectableText
                    | Flag::Upscale
                    | Flag::Frames
                    | Flag::Geometry
                    | Flag::Plan
                    | Flag::DenyWarnings
                    | Flag::DryRun
                    | Flag::Keep
                    | Flag::All => "",
                };
                let mut without = vec![command.name, "a.toml"];
                if command.name == RENDER.name && option.flag != Flag::Out {
                    let drawn = match option.flag {
                        Flag::SnapWidth | Flag::SelectableText => "-o b.svg",
                        _ => "-o b.png",
                    };
                    without.push(drawn);
                }
                if command.name == FIX.name && option.flag == Flag::Fix {
                    without.push("--code G004");
                }
                for name in [option.short, option.long] {
                    if name.is_empty() {
                        continue;
                    }
                    let mut with = without.clone();
                    with.push(name);
                    if !value.is_empty() {
                        with.push(value);
                    }
                    let read = parsed(&with);
                    assert!(read.is_ok(), "{} {name}: {read:?}", command.name);
                    assert_ne!(read, parsed(&without), "{} {name}", command.name);
                }
            }
        }
    }

    #[test]
    fn a_refused_option_names_who_takes_it() {
        for (words, part) in [
            ("check a.toml --snap-width 830", "an option of render."),
            (
                "md check a.md --kit k",
                "check, render, fix and arrange. A kit is named",
            ),
            (
                "check a.toml -o b.svg",
                "an option of render, fix, arrange and kit check.",
            ),
            (
                "guide --format text",
                "'--format' is not an option of 'guide'",
            ),
            ("check --bogus", "not an option of 'check'. See"),
            (
                "--theme=dark check",
                "'--theme' is an option of check, render, fix and arrange",
            ),
            ("check a.toml --geometry=1", "takes no value"),
        ] {
            let refused = parsed(&[words]);
            assert!(
                matches!(&refused, Err(why) if why.contains(part)),
                "{words}: {refused:?}"
            );
        }
        for words in ["md --help", "kit --help", "render a.toml --bogus -h"] {
            let asked = parsed(&[words]);
            assert_eq!(
                matches!(asked, Ok(Command::Help(_))),
                words != "render a.toml --bogus -h",
                "{words}"
            );
        }
    }
}
