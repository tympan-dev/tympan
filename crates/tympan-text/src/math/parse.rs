//! The text between two dollars, as a tree. Letters are mapped to the code points of their
//! alphabet here, so that layout only ever asks a font for a character.

mod cursor;
mod fault;

use std::ops::Range;

use super::symbols::{self, ACCENTS, Alphabet, LARGE, LIMITED, OPERATORS, SPACES, SYMBOLS};
use cursor::Cursor;
pub use fault::{Fault, Refusal};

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
        cursor: Cursor { source, at: 0 },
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
    if reader.cursor.peek().is_some() {
        if reader.cursor.at_command("right") {
            let end = reader.cursor.at.saturating_add("\\right".len());
            return Err(Refusal::new(reader.cursor.at, end, Fault::Fence));
        }
        return Err(reader.cursor.here(Fault::Unbalanced));
    }
    let words = reader
        .letters
        .into_iter()
        .filter(|run| run.len() >= WORD)
        .collect();
    Ok(Parsed { nodes, words })
}

struct Reader<'a> {
    cursor: Cursor<'a>,
    atoms: usize,
    alphabet: Alphabet,
    /// The runs of letters typed side by side and set as variables.
    letters: Vec<Range<usize>>,
}

impl Reader<'_> {
    /// Atoms up to the end, an unopened `}`, a `\right` or the `stop` character.
    fn list(&mut self, depth: usize, stop: Option<char>) -> Result<Vec<Node>, Refusal> {
        let mut nodes: Vec<Node> = Vec::new();
        loop {
            self.cursor.blanks();
            if self.cursor.at_command("right") || stop.is_some() && self.cursor.peek() == stop {
                return Ok(nodes);
            }
            let forced = [("limits", true), ("nolimits", false)]
                .into_iter()
                .find(|(name, _)| self.cursor.at_command(name));
            if let Some((name, over)) = forced {
                let start = self.cursor.at;
                self.cursor.at = start.saturating_add(name.len()).saturating_add(1);
                match nodes.last_mut() {
                    Some(Node::Operator { limits, .. }) => *limits = Some(over),
                    _ => return Err(Refusal::new(start, self.cursor.at, Fault::Limits)),
                }
                continue;
            }
            match self.cursor.peek() {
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
        while self.cursor.peek() == Some('\'') {
            self.cursor.bump();
            primes.push(Node::Symbol {
                c: '\u{2032}',
                class: Class::Ord,
            });
        }
        loop {
            self.cursor.blanks();
            let slot = match self.cursor.peek() {
                Some('^') => &mut sup,
                Some('_') => &mut sub,
                _ => break,
            };
            if slot.is_some() {
                return Err(self.cursor.here(Fault::DoubleScript));
            }
            let start = self.cursor.at;
            self.cursor.bump();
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
        let end = self.cursor.at;
        self.cursor.blanks();
        match self.cursor.peek() {
            None | Some('}' | '^' | '_' | '\'') => Err(Refusal::new(asked, end, Fault::Argument)),
            Some(_) => self.atom(depth.saturating_add(1)),
        }
    }

    fn atom(&mut self, depth: usize) -> Result<Node, Refusal> {
        self.atoms = self.atoms.saturating_add(1);
        let start = self.cursor.at;
        if depth > DEPTH || self.atoms > ATOMS {
            return Err(self.cursor.here(Fault::TooLarge));
        }
        let Some(c) = self.cursor.bump() else {
            return Err(Refusal::new(start, start, Fault::Argument));
        };
        match c {
            '{' => {
                let nodes = self.list(depth.saturating_add(1), None)?;
                if self.cursor.bump() != Some('}') {
                    return Err(Refusal::new(
                        start,
                        start.saturating_add(1),
                        Fault::Unbalanced,
                    ));
                }
                Ok(Node::Group(nodes))
            }
            '\\' => self.command(start, depth),
            '#' | '%' | '&' | '$' => Err(Refusal::new(start, self.cursor.at, Fault::Bare)),
            '~' => Ok(Node::Space(6)),
            c => Ok(self.character(c, start)),
        }
    }

    /// A character typed as it is.
    fn character(&mut self, c: char, start: usize) -> Node {
        if c.is_ascii_alphabetic() && self.alphabet == Alphabet::Italic {
            match self.letters.last_mut() {
                Some(run) if run.end == start => run.end = self.cursor.at,
                Some(_) | None => self.letters.push(start..self.cursor.at),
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
        let from = self.cursor.at;
        let name = self.cursor.name();
        if name.is_empty() {
            // One character that is not a letter: a space or an escaped sign.
            return match self.cursor.bump() {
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
                _ => Err(Refusal::new(start, self.cursor.at, Fault::UnknownCommand)),
            };
        }
        let end = from.saturating_add(name.len());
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
        self.cursor.blanks();
        let degree = if self.cursor.peek() == Some('[') {
            let open = self.cursor.at;
            self.cursor.bump();
            let nodes = self.list(depth.saturating_add(1), Some(']'))?;
            if self.cursor.bump() != Some(']') {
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
        let asked = self.cursor.at;
        let left = self.cursor.delimiter(start)?;
        self.atoms = self.atoms.saturating_add(1);
        if depth > DEPTH {
            return Err(Refusal::new(start, asked, Fault::TooLarge));
        }
        let body = self.list(depth.saturating_add(1), None)?;
        if !self.cursor.at_command("right") {
            return Err(Refusal::new(start, asked, Fault::Fence));
        }
        let closing = self.cursor.at;
        self.cursor.at = closing.saturating_add("\\right".len());
        let right = self.cursor.delimiter(closing)?;
        Ok(Node::Fenced { left, body, right })
    }

    /// The braces of `\text` and `\operatorname`, taken as written.
    fn literal(&mut self, asked: usize) -> Result<String, Refusal> {
        let end = self.cursor.at;
        self.cursor.blanks();
        let open = self.cursor.at;
        if self.cursor.bump() != Some('{') {
            return Err(Refusal::new(asked, end, Fault::Argument));
        }
        let mut text = String::new();
        loop {
            let start = self.cursor.at;
            self.atoms = self.atoms.saturating_add(1);
            if self.atoms > ATOMS {
                return Err(self.cursor.here(Fault::TooLarge));
            }
            match self.cursor.bump() {
                None => {
                    return Err(Refusal::new(
                        open,
                        open.saturating_add(1),
                        Fault::Unbalanced,
                    ));
                }
                Some('}') => return Ok(text),
                Some('\\') => match self.cursor.bump() {
                    Some(c @ ('{' | '}' | '$' | '%' | '#' | '&' | '_' | ' ')) => text.push(c),
                    _ => return Err(Refusal::new(start, self.cursor.at, Fault::UnknownCommand)),
                },
                Some(c) => text.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::symbols::{TAKING, Unsupported};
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
