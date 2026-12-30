//! Why a formula was refused, said so that it can be repaired.

use std::ops::Range;

use tympan_model::near;

use super::super::symbols::{
    self, ACCENTS, LARGE, OPERATORS, SPACES, SWITCHES, SYMBOLS, TAKING, Unsupported,
};
use super::{ATOMS, DEPTH};

/// Why a label's math was refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    /// A `\name` that is no command.
    UnknownCommand,
    /// Something LaTeX has and the subset has not.
    Unsupported(Unsupported),
    /// A `{` without its `}`, or the reverse.
    Unbalanced,
    /// A second `^` or `_` on one base.
    DoubleScript,
    /// A `^`, a `_` or a command without the argument it needs.
    Argument,
    /// A `#`, `%`, `&` or `$` that is not escaped.
    Bare,
    /// A control character or a line break, usually a TOML escape inside a basic string.
    Control,
    /// Nested deeper, or longer, than a formula may be.
    TooLarge,
    /// A `$` with no partner.
    Unpaired,
    /// `$$..$$`.
    Display,
    /// `\left` without `\right`, or the reverse.
    Fence,
    /// `\limits` with no operator before it.
    Limits,
}

/// A [`Fault`] and the bytes it is at.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Refusal {
    /// The offending bytes of the text that was read.
    pub span: Range<usize>,
    /// What is wrong there.
    pub fault: Fault,
}

impl Refusal {
    pub(crate) fn new(start: usize, end: usize, fault: Fault) -> Refusal {
        Refusal {
            span: start..end,
            fault,
        }
    }

    /// The sentence to report, about `text`, the string the span is in.
    #[must_use]
    pub fn message(&self, text: &str) -> String {
        let at = text.get(self.span.clone()).unwrap_or_default();
        match self.fault {
            Fault::UnknownCommand => {
                let name = at.trim_start_matches('\\');
                if let Some(meant) = meant(name) {
                    format!(
                        "`{at}` is not a command of the subset{}",
                        near::its("word", meant)
                    )
                } else if let Some(close) = near::only(name, commands_like(name)) {
                    format!("`{at}` is not a command; did you mean `\\{close}`?")
                } else {
                    format!("`{at}` is not a command.")
                }
            }
            Fault::Unsupported(why) => match why {
                Unsupported::NotYet => format!("`{at}` is not supported yet."),
                Unsupported::Environment => {
                    format!("`{at}` (matrices and environments) is not supported.")
                }
                Unsupported::Colour => format!("`{at}` (colour) is not supported."),
                Unsupported::Macro => format!("`{at}` (macros) is not supported."),
                Unsupported::Chemistry => format!("`{at}` (chemistry) is not supported."),
            },
            Fault::Unbalanced if at.starts_with('{') => "this `{` has no `}`.".to_owned(),
            Fault::Unbalanced => "this `}` has no `{`.".to_owned(),
            Fault::DoubleScript => {
                format!("a second `{at}` on one base; group them with braces.")
            }
            Fault::Argument if at.is_empty() => "the formula ends where an argument is due.".into(),
            Fault::Argument => format!("`{at}` lacks its argument."),
            Fault::Bare => format!("`{at}` means something else in LaTeX; write `\\{at}`."),
            Fault::Control => "a control character or line break between dollars, which a TOML \
                \"..\" string makes of `\\f`, `\\n` or `\\t`; write the label in single quotes, or \
                `\\$` for a dollar sign."
                .to_owned(),
            Fault::TooLarge => {
                format!("more than {DEPTH} levels or {ATOMS} symbols in one formula.")
            }
            Fault::Unpaired => "this `$` has no partner; `\\$` is a dollar sign.".to_owned(),
            Fault::Display => "`$$` is not supported; write `$..$`.".to_owned(),
            Fault::Fence if at == "\\left" => "`\\left` has no `\\right`.".to_owned(),
            Fault::Fence => "`\\right` has no `\\left`.".to_owned(),
            Fault::Limits => format!("`{at}` follows no operator."),
        }
    }

    /// `text` with the one repair worth trying, where there is one.
    #[must_use]
    pub fn fix(&self, text: &str) -> Option<String> {
        let at = text.get(self.span.clone())?;
        let with = match self.fault {
            Fault::UnknownCommand => {
                let name = at.trim_start_matches('\\');
                meant(name).map(str::to_owned).or_else(|| {
                    near::only(name, commands_like(name)).map(|close| format!("\\{close}"))
                })?
            }
            Fault::Bare | Fault::Unpaired => format!("\\{at}"),
            Fault::Display => "$".to_owned(),
            Fault::Unsupported(_)
            | Fault::Unbalanced
            | Fault::DoubleScript
            | Fault::Argument
            | Fault::Control
            | Fault::TooLarge
            | Fault::Fence
            | Fault::Limits => return None,
        };
        let mut fixed = text.to_owned();
        fixed.replace_range(self.span.clone(), &with);
        Some(fixed)
    }
}

fn meant(name: &str) -> Option<&'static str> {
    symbols::MEANT
        .iter()
        .find(|(word, _)| *word == name)
        .map(|(_, meant)| *meant)
}

/// The commands that start with a letter of the same case: `\Delta` is no misspelling of
/// `\delta`.
fn commands_like(name: &str) -> impl Iterator<Item = &'static str> {
    let capital = name.starts_with(|c: char| c.is_ascii_uppercase());
    SYMBOLS
        .iter()
        .map(|(name, ..)| *name)
        .chain(SPACES.iter().map(|(name, _)| *name))
        .chain(OPERATORS.iter().copied())
        .chain(TAKING.iter().copied())
        .chain(LARGE.iter().map(|(name, ..)| *name))
        .chain(ACCENTS.iter().map(|(name, _)| *name))
        .chain(SWITCHES.iter().copied())
        .filter(move |known| {
            !known.is_empty() && known.starts_with(|c: char| c.is_ascii_uppercase()) == capital
        })
}
