//! Every command and every option it takes, once: the parser accepts what stands here and
//! nothing else, and `--help` prints it.

mod catalogue;

pub use catalogue::{
    ARRANGE, CHECK, COMMANDS, EXPLAIN, FIX, GUIDE, KIT_CHECK, MCP, MD_CHECK, MD_RENDER, RENDER,
    SCHEMA,
};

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
