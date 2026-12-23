//! The text between two dollars, as a tree. Letters are mapped to the code points of their
//! alphabet here, so that layout only ever asks a font for a character.

use std::ops::Range;

use tympan_model::near;

use super::symbols::{
    self, ACCENTS, Alphabet, LARGE, LIMITED, OPERATORS, SPACES, SWITCHES, SYMBOLS, TAKING,
    Unsupported,
};

/// How many groups, scripts and fractions may sit inside one another.
const DEPTH: usize = 16;
/// How many symbols one formula may hold.
const ATOMS: usize = 512;
/// How many plain letters in a row read as a word.
const WORD: usize = 3;

/// The kind of an atom, which decides the space beside it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Class {
    /// A variable, a digit, a constant.
    Ord,
    /// A named operator, such as `sin`.
    Op,
    /// A binary operator.
    Bin,
    /// A relation.
    Rel,
    /// An opening delimiter.
    Open,
    /// A closing delimiter.
    Close,
    /// A comma or semicolon.
    Punct,
    /// A fraction or dots.
    Inner,
}

/// One part of a formula.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Node {
    /// One character, as the font is asked for it.
    Symbol { c: char, class: Class },
    /// Characters shaped together: a named operator or `\text{..}`.
    Word { text: String, class: Class },
    /// A space, in eighteenths of an em.
    Space(i32),
    /// A braced group.
    Group(Vec<Node>),
    /// A base with a subscript, a superscript or both.
    Script {
        base: Box<Node>,
        sub: Option<Box<Node>>,
        sup: Option<Box<Node>>,
    },
    /// `\frac{..}{..}`; `display` is set by `\dfrac` and `\tfrac`.
    Frac {
        num: Vec<Node>,
        den: Vec<Node>,
        display: Option<bool>,
    },
    /// `\sqrt[degree]{body}`.
    Root {
        degree: Option<Vec<Node>>,
        body: Vec<Node>,
    },
    /// A named or large operator, whose scripts may go under and over it.
    Operator {
        /// A [`Node::Word`], or the [`Node::Symbol`] of a large operator.
        nucleus: Box<Node>,
        /// Scripts go under and over it in display style.
        movable: bool,
        /// Set by `\limits` and `\nolimits`.
        limits: Option<bool>,
    },
    /// `\left..\right`; a delimiter written `.` is none.
    Fenced {
        left: Option<char>,
        body: Vec<Node>,
        right: Option<char>,
    },
    /// A mark over its argument.
    Accent { mark: char, body: Vec<Node> },
    /// A rule over its argument.
    Overline(Vec<Node>),
    /// `\displaystyle`: what follows in the group is in display style.
    Display,
}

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

fn operator(nucleus: Node, movable: bool) -> Node {
    Node::Operator {
        nucleus: Box::new(nucleus),
        movable,
        limits: None,
    }
}

/// A formula as read: its tree, and the runs of plain letters that look like words.
#[derive(Debug)]
pub(crate) struct Parsed {
    pub(crate) nodes: Vec<Node>,
    pub(crate) words: Vec<Range<usize>>,
}

/// Reads a formula.
pub(crate) fn parse(source: &str) -> Result<Parsed, Refusal> {
    let mut reader = Reader {
        source,
        at: 0,
        atoms: 0,
        alphabet: Alphabet::Italic,
        letters: Vec::new(),
    };
    if let Some((at, c)) = source.char_indices().find(|(_, c)| c.is_control()) {
        return Err(Refusal::new(
            at,
            at.saturating_add(c.len_utf8()),
            Fault::Control,
        ));
    }
    let nodes = reader.list(0, None)?;
    if reader.peek().is_some() {
        if reader.at_command("right") {
            let end = reader.at.saturating_add("\\right".len());
            return Err(Refusal::new(reader.at, end, Fault::Fence));
        }
        return Err(reader.here(Fault::Unbalanced));
    }
    let words = reader
        .letters
        .into_iter()
        .filter(|run| run.len() >= WORD)
        .collect();
    Ok(Parsed { nodes, words })
}

struct Reader<'a> {
    source: &'a str,
    at: usize,
    atoms: usize,
    alphabet: Alphabet,
    /// The runs of letters typed side by side and set as variables.
    letters: Vec<Range<usize>>,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.source.get(self.at..)?.chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at = self.at.saturating_add(c.len_utf8());
        Some(c)
    }

    /// A refusal of the character about to be read.
    fn here(&self, fault: Fault) -> Refusal {
        let width = self.peek().map_or(0, char::len_utf8);
        Refusal::new(self.at, self.at.saturating_add(width), fault)
    }

    fn blanks(&mut self) {
        while self.peek() == Some(' ') {
            self.bump();
        }
    }

    /// Whether `\name`, and no longer name, is what comes next.
    fn at_command(&self, name: &str) -> bool {
        self.source
            .get(self.at..)
            .and_then(|rest| rest.strip_prefix('\\'))
            .and_then(|rest| rest.strip_prefix(name))
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphabetic()))
    }

    /// Atoms up to the end, an unopened `}`, a `\right` or the `stop` character.
    fn list(&mut self, depth: usize, stop: Option<char>) -> Result<Vec<Node>, Refusal> {
        let mut nodes: Vec<Node> = Vec::new();
        loop {
            self.blanks();
            if self.at_command("right") || stop.is_some() && self.peek() == stop {
                return Ok(nodes);
            }
            let forced = [("limits", true), ("nolimits", false)]
                .into_iter()
                .find(|(name, _)| self.at_command(name));
            if let Some((name, over)) = forced {
                let start = self.at;
                self.at = start.saturating_add(name.len()).saturating_add(1);
                match nodes.last_mut() {
                    Some(Node::Operator { limits, .. }) => *limits = Some(over),
                    _ => return Err(Refusal::new(start, self.at, Fault::Limits)),
                }
                continue;
            }
            match self.peek() {
                None | Some('}') => return Ok(nodes),
                Some('^' | '_' | '\'') => {
                    // A script with no base hangs on an empty group, as in LaTeX.
                    let base = nodes.pop().unwrap_or(Node::Group(Vec::new()));
                    nodes.push(self.scripts(base, depth)?);
                }
                Some(_) => nodes.push(self.atom(depth)?),
            }
        }
    }

    fn scripts(&mut self, base: Node, depth: usize) -> Result<Node, Refusal> {
        let (mut sub, mut sup) = (None, None);
        let mut primes = Vec::new();
        while self.peek() == Some('\'') {
            self.bump();
            primes.push(Node::Symbol {
                c: '\u{2032}',
                class: Class::Ord,
            });
        }
        loop {
            self.blanks();
            let slot = match self.peek() {
                Some('^') => &mut sup,
                Some('_') => &mut sub,
                _ => break,
            };
            if slot.is_some() {
                return Err(self.here(Fault::DoubleScript));
            }
            let start = self.at;
            self.bump();
            *slot = Some(Box::new(self.argument(depth, start)?));
        }
        if !primes.is_empty() {
            primes.extend(sup.take().map(|node| *node));
            sup = Some(Box::new(Node::Group(primes)));
        }
        Ok(Node::Script {
            base: Box::new(base),
            sub,
            sup,
        })
    }

    /// A braced group or one atom, as `^`, `_` and the commands that start at `asked` take.
    fn argument(&mut self, depth: usize, asked: usize) -> Result<Node, Refusal> {
        let end = self.at;
        self.blanks();
        match self.peek() {
            None | Some('}' | '^' | '_' | '\'') => Err(Refusal::new(asked, end, Fault::Argument)),
            Some(_) => self.atom(depth.saturating_add(1)),
        }
    }

    fn atom(&mut self, depth: usize) -> Result<Node, Refusal> {
        self.atoms = self.atoms.saturating_add(1);
        let start = self.at;
        if depth > DEPTH || self.atoms > ATOMS {
            return Err(self.here(Fault::TooLarge));
        }
        let Some(c) = self.bump() else {
            return Err(Refusal::new(start, start, Fault::Argument));
        };
        match c {
            '{' => {
                let nodes = self.list(depth.saturating_add(1), None)?;
                if self.bump() != Some('}') {
                    return Err(Refusal::new(
                        start,
                        start.saturating_add(1),
                        Fault::Unbalanced,
                    ));
                }
                Ok(Node::Group(nodes))
            }
            '\\' => self.command(start, depth),
            '#' | '%' | '&' | '$' => Err(Refusal::new(start, self.at, Fault::Bare)),
            '~' => Ok(Node::Space(6)),
            c => Ok(self.character(c, start)),
        }
    }

    /// A character typed as it is.
    fn character(&mut self, c: char, start: usize) -> Node {
        if c.is_ascii_alphabetic() && self.alphabet == Alphabet::Italic {
            match self.letters.last_mut() {
                Some(run) if run.end == start => run.end = self.at,
                Some(_) | None => self.letters.push(start..self.at),
            }
        }
        let c = match c {
            '-' => '\u{2212}',
            '*' => '\u{2217}',
            c => c,
        };
        let class = SYMBOLS
            .iter()
            .find(|(_, known, _)| *known == c)
            .map_or(Class::Ord, |(.., class)| *class);
        Node::Symbol {
            c: symbols::styled(c, self.alphabet),
            class,
        }
    }

    fn command(&mut self, start: usize, depth: usize) -> Result<Node, Refusal> {
        let from = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.bump();
        }
        if self.at == from {
            // One character that is not a letter: a space or an escaped sign.
            return match self.bump() {
                Some(',') => Ok(Node::Space(3)),
                Some(':') => Ok(Node::Space(4)),
                Some(';') => Ok(Node::Space(5)),
                Some(' ') => Ok(Node::Space(6)),
                Some('{') => Ok(Node::Symbol {
                    c: '{',
                    class: Class::Open,
                }),
                Some('}') => Ok(Node::Symbol {
                    c: '}',
                    class: Class::Close,
                }),
                Some('|') => Ok(Node::Symbol {
                    c: '\u{2016}',
                    class: Class::Ord,
                }),
                Some(c @ ('$' | '%' | '#' | '&' | '_')) => Ok(Node::Symbol {
                    c,
                    class: Class::Ord,
                }),
                _ => Err(Refusal::new(start, self.at, Fault::UnknownCommand)),
            };
        }
        let end = self.at;
        let name = self.source.get(from..end).unwrap_or_default();
        let alphabet = match name {
            "mathrm" => Some(Alphabet::Roman),
            "mathit" => Some(Alphabet::Italic),
            "mathbf" => Some(Alphabet::Bold),
            "mathbb" => Some(Alphabet::Blackboard),
            "mathcal" => Some(Alphabet::Script),
            _ => None,
        };
        if let Some(alphabet) = alphabet {
            return self.in_alphabet(alphabet, start, depth);
        }
        if let "frac" | "dfrac" | "tfrac" = name {
            let display = match name {
                "dfrac" => Some(true),
                "tfrac" => Some(false),
                _ => None,
            };
            let num = self.group(depth, start)?;
            let den = self.group(depth, start)?;
            return Ok(Node::Frac { num, den, display });
        }
        if name == "sqrt" {
            return self.root(start, depth);
        }
        if name == "overline" {
            return Ok(Node::Overline(self.group(depth, start)?));
        }
        if let Some((_, mark)) = ACCENTS.iter().find(|(known, _)| *known == name) {
            let body = self.group(depth, start)?;
            return Ok(Node::Accent { mark: *mark, body });
        }
        if let Some((_, c, movable)) = LARGE.iter().find(|(known, ..)| *known == name) {
            let nucleus = Node::Symbol {
                c: *c,
                class: Class::Op,
            };
            return Ok(operator(nucleus, *movable));
        }
        if name == "left" {
            return self.fenced(start, depth);
        }
        if name == "displaystyle" {
            return Ok(Node::Display);
        }
        if name == "text" || name == "operatorname" {
            let text = self.literal(start)?;
            if name == "text" {
                let class = Class::Ord;
                return Ok(Node::Word { text, class });
            }
            let class = Class::Op;
            return Ok(operator(Node::Word { text, class }, false));
        }
        if OPERATORS.contains(&name) {
            let word = Node::Word {
                text: name.to_owned(),
                class: Class::Op,
            };
            return Ok(operator(word, LIMITED.contains(&name)));
        }
        if let Some((_, mu)) = SPACES.iter().find(|(known, _)| *known == name) {
            return Ok(Node::Space(*mu));
        }
        if let Some((_, c, class)) = SYMBOLS.iter().find(|(known, ..)| *known == name) {
            // TeX leans the small Greek letters and the partial sign, and stands the capitals.
            return Ok(Node::Symbol {
                c: symbols::styled(*c, self.alphabet),
                class: *class,
            });
        }
        let fault = symbols::unsupported(name).map_or(Fault::UnknownCommand, Fault::Unsupported);
        Err(Refusal::new(start, end, fault))
    }

    fn in_alphabet(
        &mut self,
        alphabet: Alphabet,
        start: usize,
        depth: usize,
    ) -> Result<Node, Refusal> {
        let outer = std::mem::replace(&mut self.alphabet, alphabet);
        // `\mathit` says the letters are meant to stand together.
        let letters = self.letters.len();
        let node = self.argument(depth, start);
        self.letters.truncate(letters);
        self.alphabet = outer;
        node
    }

    fn group(&mut self, depth: usize, asked: usize) -> Result<Vec<Node>, Refusal> {
        Ok(match self.argument(depth, asked)? {
            Node::Group(nodes) => nodes,
            node @ (Node::Symbol { .. }
            | Node::Word { .. }
            | Node::Space(_)
            | Node::Script { .. }
            | Node::Frac { .. }
            | Node::Root { .. }
            | Node::Operator { .. }
            | Node::Fenced { .. }
            | Node::Accent { .. }
            | Node::Overline(_)
            | Node::Display) => vec![node],
        })
    }

    fn root(&mut self, start: usize, depth: usize) -> Result<Node, Refusal> {
        self.blanks();
        let degree = if self.peek() == Some('[') {
            let open = self.at;
            self.bump();
            let nodes = self.list(depth.saturating_add(1), Some(']'))?;
            if self.bump() != Some(']') {
                return Err(Refusal::new(
                    open,
                    open.saturating_add(1),
                    Fault::Unbalanced,
                ));
            }
            Some(nodes)
        } else {
            None
        };
        let body = self.group(depth, start)?;
        Ok(Node::Root { degree, body })
    }

    /// What `\left` at `start` opens, up to and with its `\right`.
    fn fenced(&mut self, start: usize, depth: usize) -> Result<Node, Refusal> {
        let asked = self.at;
        let left = self.delimiter(start)?;
        self.atoms = self.atoms.saturating_add(1);
        if depth > DEPTH {
            return Err(Refusal::new(start, asked, Fault::TooLarge));
        }
        let body = self.list(depth.saturating_add(1), None)?;
        if !self.at_command("right") {
            return Err(Refusal::new(start, asked, Fault::Fence));
        }
        let closing = self.at;
        self.at = closing.saturating_add("\\right".len());
        let right = self.delimiter(closing)?;
        Ok(Node::Fenced { left, body, right })
    }

    /// The delimiter after the `\left` or `\right` at `asked`; `None` for `.`.
    fn delimiter(&mut self, asked: usize) -> Result<Option<char>, Refusal> {
        let missing = Refusal::new(asked, self.at, Fault::Argument);
        self.blanks();
        Ok(Some(match self.bump() {
            Some('.') => return Ok(None),
            Some(c @ ('(' | ')' | '[' | ']' | '|')) => c,
            Some('<') => '\u{27e8}',
            Some('>') => '\u{27e9}',
            Some('\\') => {
                let from = self.at;
                while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
                    self.bump();
                }
                if self.at == from {
                    match self.bump() {
                        Some(c @ ('{' | '}')) => c,
                        Some('|') => '\u{2016}',
                        _ => return Err(missing),
                    }
                } else {
                    match self.source.get(from..self.at).unwrap_or_default() {
                        "langle" => '\u{27e8}',
                        "rangle" => '\u{27e9}',
                        "lfloor" => '\u{230a}',
                        "rfloor" => '\u{230b}',
                        "lceil" => '\u{2308}',
                        "rceil" => '\u{2309}',
                        "vert" => '|',
                        "Vert" => '\u{2016}',
                        _ => return Err(missing),
                    }
                }
            }
            _ => return Err(missing),
        }))
    }

    /// The braces of `\text` and `\operatorname`, taken as written.
    fn literal(&mut self, asked: usize) -> Result<String, Refusal> {
        let end = self.at;
        self.blanks();
        let open = self.at;
        if self.bump() != Some('{') {
            return Err(Refusal::new(asked, end, Fault::Argument));
        }
        let mut text = String::new();
        loop {
            let start = self.at;
            self.atoms = self.atoms.saturating_add(1);
            if self.atoms > ATOMS {
                return Err(self.here(Fault::TooLarge));
            }
            match self.bump() {
                None => {
                    return Err(Refusal::new(
                        open,
                        open.saturating_add(1),
                        Fault::Unbalanced,
                    ));
                }
                Some('}') => return Ok(text),
                Some('\\') => match self.bump() {
                    Some(c @ ('{' | '}' | '$' | '%' | '#' | '&' | '_' | ' ')) => text.push(c),
                    _ => return Err(Refusal::new(start, self.at, Fault::UnknownCommand)),
                },
                Some(c) => text.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nodes(source: &str) -> Vec<Node> {
        parse(source).expect(source).nodes
    }

    fn symbols_of(source: &str) -> String {
        fn walk(nodes: &[Node], out: &mut String) {
            for node in nodes {
                match node {
                    Node::Symbol { c, .. } => out.push(*c),
                    Node::Word { text, .. } => out.push_str(text),
                    Node::Group(nodes) => walk(nodes, out),
                    Node::Operator { nucleus, .. } => {
                        walk(std::slice::from_ref(&**nucleus), out);
                    }
                    Node::Space(_)
                    | Node::Script { .. }
                    | Node::Frac { .. }
                    | Node::Root { .. }
                    | Node::Fenced { .. }
                    | Node::Accent { .. }
                    | Node::Overline(_)
                    | Node::Display => {}
                }
            }
        }
        let mut out = String::new();
        walk(&parse(source).expect(source).nodes, &mut out);
        out
    }

    fn refused(source: &str) -> (&str, Fault) {
        let refusal = parse(source).expect_err(source);
        (&source[refusal.span], refusal.fault)
    }

    #[test]
    fn letters_take_their_alphabet() {
        assert_eq!(symbols_of("ah-2"), "\u{1d44e}\u{210e}\u{2212}2");
        assert_eq!(
            symbols_of("\\mathbb{R} \\mathcal{L} \\mathrm{m s} \\mathbf{v1}"),
            "\u{211d}\u{2112}ms\u{1d42f}\u{1d7cf}"
        );
        // Small Greek leans, capitals stand.
        assert_eq!(
            symbols_of("\\alpha\\Delta\\partial\\phi"),
            "\u{1d6fc}\u{394}\u{1d715}\u{1d719}"
        );
    }

    #[test]
    fn every_name_is_read() {
        for (name, ..) in SYMBOLS.iter().filter(|(name, ..)| !name.is_empty()) {
            assert_eq!(nodes(&format!("\\{name}")).len(), 1, "{name}");
        }
        for name in OPERATORS {
            assert_eq!(nodes(&format!("\\{name}")).len(), 1, "{name}");
        }
        assert_eq!(symbols_of("\\text{per day}"), "per day");
    }

    #[test]
    fn scripts_take_one_atom_or_a_group_in_either_order() {
        assert_eq!(nodes("x_i^2"), nodes("x^2_i"));
        assert_eq!(nodes("x'"), nodes("x^{\\prime}"));
        assert_eq!(nodes("x^12").len(), 2, "only the 1 is raised");
    }

    #[test]
    fn what_is_wrong_is_said_where_it_is() {
        use Fault::{Argument, Bare, Control, DoubleScript, Unbalanced, UnknownCommand};
        assert_eq!(refused("a + \\frc{1}{2}"), ("\\frc", UnknownCommand));
        assert_eq!(refused("{a"), ("{", Unbalanced));
        assert_eq!(refused("a}"), ("}", Unbalanced));
        assert_eq!(refused("x^"), ("^", Argument));
        assert_eq!(refused("x^1^2"), ("^", DoubleScript));
        assert_eq!(refused("\\frac{1}"), ("\\frac{1}", Argument));
        assert_eq!(refused("50%"), ("%", Bare));
        assert_eq!(refused("a\u{c}rac"), ("\u{c}", Control));
        assert_eq!(
            refused("\\underline{x}"),
            ("\\underline", Fault::Unsupported(Unsupported::NotYet))
        );
        assert_eq!(refused("\\left( x"), ("\\left", Fault::Fence));
        assert_eq!(refused("x \\right)"), ("\\right", Fault::Fence));
        assert_eq!(refused("\\left x"), ("\\left", Argument));
        assert_eq!(refused("x\\limits_1"), ("\\limits", Fault::Limits));
        assert_eq!(refused("\\sqrt[3{x}"), ("[", Unbalanced));
        assert_eq!(
            refused("\\begin{matrix}"),
            ("\\begin", Fault::Unsupported(Unsupported::Environment))
        );
    }

    #[test]
    fn a_close_name_is_offered_and_tried() {
        let said = |source: &str| {
            let refusal = parse(source).expect_err(source);
            (refusal.message(source), refusal.fix(source))
        };
        assert_eq!(
            said("2\\lamda"),
            (
                "`\\lamda` is not a command; did you mean `\\lambda`?".to_owned(),
                Some("2\\lambda".to_owned())
            )
        );
        assert_eq!(said("\\Dleta").1.as_deref(), Some("\\Delta"));
        assert_eq!(said("p\\land q").1.as_deref(), Some("p\\wedge q"));
        assert_eq!(said("9%").1.as_deref(), Some("9\\%"));
        assert_eq!(said("\\zzzzz").1, None);
        // Every word offered in place of another is itself read.
        for (word, meant) in symbols::MEANT {
            let tried = if TAKING.contains(&meant.trim_start_matches('\\')) {
                format!("{meant}{{a}}")
            } else {
                (*meant).to_owned()
            };
            assert!(parse(&tried).is_ok(), "{word}: {meant}");
        }
    }

    #[test]
    fn three_plain_letters_in_a_row_are_a_word() {
        let words = |source: &str| {
            let parsed = parse(source).expect(source);
            parsed
                .words
                .into_iter()
                .map(|run| source[run].to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(words("rate = 5"), ["rate"]);
        assert_eq!(words("5 and "), ["and"]);
        assert_eq!(words("x_{max}"), ["max"]);
        assert_eq!(words("abc^2"), ["abc"]);
        for fine in [
            "ab",
            "a b c",
            "\\mathrm{rate}",
            "\\mathit{rate}",
            "\\text{rate}",
            "\\max_i",
            "x_{\\mathrm{max}}",
        ] {
            assert!(words(fine).is_empty(), "{fine}");
        }
    }

    #[test]
    fn depth_and_length_are_bounded() {
        let deep = format!("{}x{}", "{".repeat(64), "}".repeat(64));
        let fault = |source: &str| parse(source).map(|_| ()).map_err(|e| e.fault);
        assert_eq!(fault(&deep), Err(Fault::TooLarge));
        assert_eq!(fault(&"x".repeat(600)), Err(Fault::TooLarge));
    }
}
