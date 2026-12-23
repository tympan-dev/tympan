//! The text between two dollars, as a tree. Letters are mapped to the code points of the math
//! italic alphabet here, so that layout only ever asks a font for a character.

/// How many groups, scripts and fractions may sit inside one another.
const DEPTH: usize = 16;
/// How many symbols one formula may hold.
const ATOMS: usize = 512;

/// The kind of an atom, which decides the space beside it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Class {
    /// A variable, a digit, a constant.
    Ord,
    /// A named or large operator, such as `sin`.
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
    /// A fraction.
    Inner,
}

/// One part of a formula.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Node {
    /// One character, as the font is asked for it.
    Symbol { c: char, class: Class },
    /// Upright letters shaped as a word: `\mathrm{..}` and the named operators.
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
    /// `\frac{..}{..}`.
    Frac { num: Vec<Node>, den: Vec<Node> },
}

/// Why a formula could not be read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    /// A `\name` that is not in the subset.
    UnknownCommand,
    /// A `{` without its `}`, or the reverse.
    Unbalanced,
    /// A `^` or `_` with nothing after it, or a second one on the same base.
    Script,
    /// A command without the argument it needs.
    Argument,
    /// A control character, usually a TOML escape inside a basic string.
    Control,
    /// Nested deeper, or longer, than a formula may be.
    TooLarge,
}

/// A [`Fault`] and the byte of the formula it is at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ParseError {
    /// The byte offset in the formula.
    pub at: usize,
    /// What is wrong there.
    pub fault: Fault,
}

pub(crate) fn parse(source: &str) -> Result<Vec<Node>, ParseError> {
    let mut reader = Reader {
        source,
        at: 0,
        atoms: 0,
    };
    let nodes = reader.list(0)?;
    match reader.peek() {
        None => Ok(nodes),
        Some(_) => Err(reader.fault(Fault::Unbalanced)),
    }
}

struct Reader<'a> {
    source: &'a str,
    at: usize,
    atoms: usize,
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

    fn fault(&self, fault: Fault) -> ParseError {
        ParseError { at: self.at, fault }
    }

    fn blanks(&mut self) {
        while self.peek() == Some(' ') {
            self.bump();
        }
    }

    /// Atoms up to the end or an unopened `}`.
    fn list(&mut self, depth: usize) -> Result<Vec<Node>, ParseError> {
        let mut nodes: Vec<Node> = Vec::new();
        loop {
            self.blanks();
            match self.peek() {
                None | Some('}') => return Ok(nodes),
                Some('^' | '_' | '\'') => {
                    // A script with no base hangs on an empty group, as in LaTeX.
                    let base = match nodes.pop() {
                        Some(node) => node,
                        None => Node::Group(Vec::new()),
                    };
                    nodes.push(self.scripts(base, depth)?);
                }
                Some(_) => nodes.push(self.atom(depth)?),
            }
        }
    }

    fn scripts(&mut self, base: Node, depth: usize) -> Result<Node, ParseError> {
        let (mut sub, mut sup) = (None, None);
        let mut primes = String::new();
        while self.peek() == Some('\'') {
            self.bump();
            primes.push('\u{2032}');
        }
        loop {
            self.blanks();
            let slot = match self.peek() {
                Some('^') => &mut sup,
                Some('_') => &mut sub,
                _ => break,
            };
            if slot.is_some() {
                return Err(self.fault(Fault::Script));
            }
            self.bump();
            *slot = Some(Box::new(self.argument(depth, Fault::Script)?));
        }
        if !primes.is_empty() {
            let mut raised: Vec<Node> = primes
                .chars()
                .map(|c| Node::Symbol {
                    c,
                    class: Class::Ord,
                })
                .collect();
            raised.extend(sup.take().map(|node| *node));
            sup = Some(Box::new(Node::Group(raised)));
        }
        Ok(Node::Script {
            base: Box::new(base),
            sub,
            sup,
        })
    }

    /// A braced group or one atom, as `^`, `_` and `\frac` take.
    fn argument(&mut self, depth: usize, missing: Fault) -> Result<Node, ParseError> {
        self.blanks();
        match self.peek() {
            None | Some('}' | '^' | '_' | '\'') => Err(self.fault(missing)),
            Some(_) => self.atom(depth.saturating_add(1)),
        }
    }

    fn atom(&mut self, depth: usize) -> Result<Node, ParseError> {
        self.atoms = self.atoms.saturating_add(1);
        if depth > DEPTH || self.atoms > ATOMS {
            return Err(self.fault(Fault::TooLarge));
        }
        let start = self.at;
        let Some(c) = self.bump() else {
            return Err(self.fault(Fault::Argument));
        };
        match c {
            '{' => {
                let nodes = self.list(depth.saturating_add(1))?;
                if self.bump() != Some('}') {
                    return Err(ParseError {
                        at: start,
                        fault: Fault::Unbalanced,
                    });
                }
                Ok(Node::Group(nodes))
            }
            '\\' => self.command(start, depth),
            c if c.is_control() => Err(ParseError {
                at: start,
                fault: Fault::Control,
            }),
            c => Ok(character(c)),
        }
    }

    fn command(&mut self, start: usize, depth: usize) -> Result<Node, ParseError> {
        let unknown = ParseError {
            at: start,
            fault: Fault::UnknownCommand,
        };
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
                Some(c @ ('{' | '}')) => Ok(Node::Symbol {
                    c,
                    class: if c == '{' { Class::Open } else { Class::Close },
                }),
                Some(c @ ('$' | '%' | '#' | '&' | '_')) => Ok(Node::Symbol {
                    c,
                    class: Class::Ord,
                }),
                _ => Err(unknown),
            };
        }
        let name = self.source.get(from..self.at).unwrap_or_default();
        match name {
            "frac" => {
                let num = self.group(depth)?;
                let den = self.group(depth)?;
                Ok(Node::Frac { num, den })
            }
            "mathrm" => self.upright(),
            "quad" => Ok(Node::Space(18)),
            "qquad" => Ok(Node::Space(36)),
            "sin" | "cos" | "tan" | "exp" | "log" | "ln" | "max" | "min" | "lim" => {
                Ok(Node::Word {
                    text: name.to_owned(),
                    class: Class::Op,
                })
            }
            _ => named(name)
                .map(|(c, class)| Node::Symbol { c, class })
                .ok_or(unknown),
        }
    }

    fn group(&mut self, depth: usize) -> Result<Vec<Node>, ParseError> {
        Ok(match self.argument(depth, Fault::Argument)? {
            Node::Group(nodes) => nodes,
            node @ (Node::Symbol { .. }
            | Node::Word { .. }
            | Node::Space(_)
            | Node::Script { .. }
            | Node::Frac { .. }) => vec![node],
        })
    }

    /// The braces of `\mathrm`, whose letters stand upright and whose blanks are kept out.
    fn upright(&mut self) -> Result<Node, ParseError> {
        self.blanks();
        if self.peek() != Some('{') {
            return Err(self.fault(Fault::Argument));
        }
        self.bump();
        let mut parts = Vec::new();
        let mut word = String::new();
        loop {
            let start = self.at;
            let Some(c) = self.peek() else {
                return Err(self.fault(Fault::Unbalanced));
            };
            if c.is_alphanumeric() || c == '.' || c == '-' {
                self.bump();
                word.push(c);
                continue;
            }
            if !word.is_empty() {
                parts.push(Node::Word {
                    text: std::mem::take(&mut word),
                    class: Class::Ord,
                });
            }
            match c {
                '}' => {
                    self.bump();
                    return Ok(Node::Group(parts));
                }
                ' ' => {
                    self.bump();
                }
                '\\' => {
                    self.bump();
                    let node = self.command(start, DEPTH)?;
                    parts.push(node);
                }
                '^' | '_' => {
                    let base = parts.pop().unwrap_or(Node::Group(Vec::new()));
                    parts.push(self.scripts(base, 1)?);
                }
                _ => parts.push(self.atom(1)?),
            }
        }
    }
}

/// A character typed as it is.
fn character(c: char) -> Node {
    let (c, class) = match c {
        'a'..='z' | 'A'..='Z' => (italic(c), Class::Ord),
        '-' => ('\u{2212}', Class::Bin),
        '*' => ('\u{2217}', Class::Bin),
        '+' | '\u{2212}' | '\u{b1}' | '\u{d7}' | '\u{b7}' | '\u{f7}' => (c, Class::Bin),
        '=' | '<' | '>' | ':' | '\u{2264}' | '\u{2265}' | '\u{2260}' | '\u{2248}' | '\u{2192}' => {
            (c, Class::Rel)
        }
        '(' | '[' => (c, Class::Open),
        ')' | ']' => (c, Class::Close),
        ',' | ';' => (c, Class::Punct),
        '\u{3b1}'..='\u{3c9}' => (italic(c), Class::Ord),
        c => (c, Class::Ord),
    };
    Node::Symbol { c, class }
}

/// The math italic form of a Latin or small Greek letter.
fn italic(c: char) -> char {
    let moved = |from: char, to: u32| {
        u32::from(c)
            .checked_sub(u32::from(from))
            .and_then(|offset| to.checked_add(offset))
            .and_then(char::from_u32)
    };
    match c {
        // Its place in the italic alphabet was taken by the Planck constant.
        'h' => Some('\u{210e}'),
        'a'..='z' => moved('a', 0x1D44E),
        'A'..='Z' => moved('A', 0x1D434),
        '\u{3b1}'..='\u{3c9}' => moved('\u{3b1}', 0x1D6FC),
        _ => None,
    }
    .unwrap_or(c)
}

/// The character and class of a `\name`.
fn named(name: &str) -> Option<(char, Class)> {
    use Class::{Bin, Op, Ord, Rel};
    let small = |c: char| Some((italic(c), Ord));
    let plain = |c: char, class: Class| Some((c, class));
    match name {
        "alpha" => small('\u{3b1}'),
        "beta" => small('\u{3b2}'),
        "gamma" => small('\u{3b3}'),
        "delta" => small('\u{3b4}'),
        "epsilon" => plain('\u{1d716}', Ord),
        "varepsilon" => small('\u{3b5}'),
        "zeta" => small('\u{3b6}'),
        "eta" => small('\u{3b7}'),
        "theta" => small('\u{3b8}'),
        "iota" => small('\u{3b9}'),
        "kappa" => small('\u{3ba}'),
        "lambda" => small('\u{3bb}'),
        "mu" => small('\u{3bc}'),
        "nu" => small('\u{3bd}'),
        "xi" => small('\u{3be}'),
        "pi" => small('\u{3c0}'),
        "rho" => small('\u{3c1}'),
        "sigma" => small('\u{3c3}'),
        "tau" => small('\u{3c4}'),
        "upsilon" => small('\u{3c5}'),
        "phi" => plain('\u{1d719}', Ord),
        "varphi" => small('\u{3c6}'),
        "chi" => small('\u{3c7}'),
        "psi" => small('\u{3c8}'),
        "omega" => small('\u{3c9}'),
        "Gamma" => plain('\u{393}', Ord),
        "Delta" => plain('\u{394}', Ord),
        "Theta" => plain('\u{398}', Ord),
        "Lambda" => plain('\u{39b}', Ord),
        "Pi" => plain('\u{3a0}', Ord),
        "Sigma" => plain('\u{3a3}', Ord),
        "Phi" => plain('\u{3a6}', Ord),
        "Psi" => plain('\u{3a8}', Ord),
        "Omega" => plain('\u{3a9}', Ord),
        "infty" => plain('\u{221e}', Ord),
        "partial" => plain('\u{1d715}', Ord),
        "nabla" => plain('\u{2207}', Ord),
        "degree" => plain('\u{b0}', Ord),
        "pm" => plain('\u{b1}', Bin),
        "mp" => plain('\u{2213}', Bin),
        "times" => plain('\u{d7}', Bin),
        "cdot" => plain('\u{22c5}', Bin),
        "div" => plain('\u{f7}', Bin),
        "le" | "leq" => plain('\u{2264}', Rel),
        "ge" | "geq" => plain('\u{2265}', Rel),
        "ne" | "neq" => plain('\u{2260}', Rel),
        "approx" => plain('\u{2248}', Rel),
        "equiv" => plain('\u{2261}', Rel),
        "sim" => plain('\u{223c}', Rel),
        "propto" => plain('\u{221d}', Rel),
        "in" => plain('\u{2208}', Rel),
        "to" | "rightarrow" => plain('\u{2192}', Rel),
        "leftarrow" => plain('\u{2190}', Rel),
        "Rightarrow" => plain('\u{21d2}', Rel),
        "sum" => plain('\u{2211}', Op),
        "int" => plain('\u{222b}', Op),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbol(c: char, class: Class) -> Node {
        Node::Symbol { c, class }
    }

    fn fault(source: &str) -> (usize, Fault) {
        let error = parse(source).expect_err(source);
        (error.at, error.fault)
    }

    #[test]
    fn letters_are_italic_and_h_is_the_planck_constant() {
        assert_eq!(
            parse("ah - 2"),
            Ok(vec![
                symbol('\u{1d44e}', Class::Ord),
                symbol('\u{210e}', Class::Ord),
                symbol('\u{2212}', Class::Bin),
                symbol('2', Class::Ord),
            ])
        );
    }

    #[test]
    fn scripts_take_one_atom_or_a_group_in_either_order() {
        assert_eq!(parse("x_i^2"), parse("x^2_i"));
        assert_eq!(parse("x'"), parse("x^{\u{2032}}"));
        let Ok(nodes) = parse("x^12") else {
            panic!("x^12");
        };
        assert_eq!(nodes.len(), 2, "only the 1 is raised: {nodes:?}");
    }

    #[test]
    fn what_is_wrong_is_said_where_it_is() {
        assert_eq!(fault("a + \\frc{1}{2}"), (4, Fault::UnknownCommand));
        assert_eq!(fault("{a"), (0, Fault::Unbalanced));
        assert_eq!(fault("a}"), (1, Fault::Unbalanced));
        assert_eq!(fault("x^"), (2, Fault::Script));
        assert_eq!(fault("x^1^2"), (3, Fault::Script));
        assert_eq!(fault("\\frac{1}"), (8, Fault::Argument));
        assert_eq!(fault("a\u{c}rac"), (1, Fault::Control));
    }

    #[test]
    fn depth_and_length_are_bounded() {
        let deep = format!("{}x{}", "{".repeat(64), "}".repeat(64));
        assert_eq!(parse(&deep).map_err(|e| e.fault), Err(Fault::TooLarge));
        assert_eq!(
            parse(&"x".repeat(600)).map_err(|e| e.fault),
            Err(Fault::TooLarge)
        );
    }
}
