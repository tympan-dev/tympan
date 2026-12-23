//! The names of the subset, the alphabets letters are set in, and what is known to LaTeX and
//! refused.

use super::parse::Class;

/// Which of the math alphabets letters and digits are taken from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Alphabet {
    Italic,
    Roman,
    Bold,
    Blackboard,
    Script,
}

/// `\name`, the character it stands for before any alphabet, and its class.
pub(crate) const SYMBOLS: &[(&str, char, Class)] = {
    use Class::{Bin, Close, Inner, Open, Ord, Punct, Rel};
    &[
        ("alpha", '\u{3b1}', Ord),
        ("beta", '\u{3b2}', Ord),
        ("gamma", '\u{3b3}', Ord),
        ("delta", '\u{3b4}', Ord),
        ("epsilon", '\u{3f5}', Ord),
        ("varepsilon", '\u{3b5}', Ord),
        ("zeta", '\u{3b6}', Ord),
        ("eta", '\u{3b7}', Ord),
        ("theta", '\u{3b8}', Ord),
        ("vartheta", '\u{3d1}', Ord),
        ("iota", '\u{3b9}', Ord),
        ("kappa", '\u{3ba}', Ord),
        ("lambda", '\u{3bb}', Ord),
        ("mu", '\u{3bc}', Ord),
        ("nu", '\u{3bd}', Ord),
        ("xi", '\u{3be}', Ord),
        ("pi", '\u{3c0}', Ord),
        ("rho", '\u{3c1}', Ord),
        ("varrho", '\u{3f1}', Ord),
        ("sigma", '\u{3c3}', Ord),
        ("varsigma", '\u{3c2}', Ord),
        ("tau", '\u{3c4}', Ord),
        ("upsilon", '\u{3c5}', Ord),
        ("phi", '\u{3d5}', Ord),
        ("varphi", '\u{3c6}', Ord),
        ("chi", '\u{3c7}', Ord),
        ("psi", '\u{3c8}', Ord),
        ("omega", '\u{3c9}', Ord),
        ("Gamma", '\u{393}', Ord),
        ("Delta", '\u{394}', Ord),
        ("Theta", '\u{398}', Ord),
        ("Lambda", '\u{39b}', Ord),
        ("Xi", '\u{39e}', Ord),
        ("Pi", '\u{3a0}', Ord),
        ("Sigma", '\u{3a3}', Ord),
        ("Upsilon", '\u{3a5}', Ord),
        ("Phi", '\u{3a6}', Ord),
        ("Psi", '\u{3a8}', Ord),
        ("Omega", '\u{3a9}', Ord),
        ("pm", '\u{b1}', Bin),
        ("mp", '\u{2213}', Bin),
        ("times", '\u{d7}', Bin),
        ("cdot", '\u{22c5}', Bin),
        ("div", '\u{f7}', Bin),
        ("circ", '\u{2218}', Bin),
        ("cup", '\u{222a}', Bin),
        ("cap", '\u{2229}', Bin),
        ("setminus", '\u{2216}', Bin),
        ("wedge", '\u{2227}', Bin),
        ("vee", '\u{2228}', Bin),
        ("oplus", '\u{2295}', Bin),
        ("otimes", '\u{2297}', Bin),
        ("le", '\u{2264}', Rel),
        ("leq", '\u{2264}', Rel),
        ("ge", '\u{2265}', Rel),
        ("geq", '\u{2265}', Rel),
        ("ne", '\u{2260}', Rel),
        ("neq", '\u{2260}', Rel),
        ("approx", '\u{2248}', Rel),
        ("equiv", '\u{2261}', Rel),
        ("sim", '\u{223c}', Rel),
        ("simeq", '\u{2243}', Rel),
        ("cong", '\u{2245}', Rel),
        ("propto", '\u{221d}', Rel),
        ("ll", '\u{226a}', Rel),
        ("gg", '\u{226b}', Rel),
        ("to", '\u{2192}', Rel),
        ("rightarrow", '\u{2192}', Rel),
        ("leftarrow", '\u{2190}', Rel),
        ("leftrightarrow", '\u{2194}', Rel),
        ("Rightarrow", '\u{21d2}', Rel),
        ("Leftarrow", '\u{21d0}', Rel),
        ("iff", '\u{27fa}', Rel),
        ("mapsto", '\u{21a6}', Rel),
        ("in", '\u{2208}', Rel),
        ("notin", '\u{2209}', Rel),
        ("ni", '\u{220b}', Rel),
        ("subset", '\u{2282}', Rel),
        ("subseteq", '\u{2286}', Rel),
        ("supset", '\u{2283}', Rel),
        ("supseteq", '\u{2287}', Rel),
        ("perp", '\u{22a5}', Rel),
        ("parallel", '\u{2225}', Rel),
        ("emptyset", '\u{2205}', Ord),
        ("forall", '\u{2200}', Ord),
        ("exists", '\u{2203}', Ord),
        ("neg", '\u{ac}', Ord),
        ("angle", '\u{2220}', Ord),
        ("infty", '\u{221e}', Ord),
        ("partial", '\u{2202}', Ord),
        ("nabla", '\u{2207}', Ord),
        ("degree", '\u{b0}', Ord),
        ("prime", '\u{2032}', Ord),
        ("hbar", '\u{210f}', Ord),
        ("ell", '\u{2113}', Ord),
        ("langle", '\u{27e8}', Open),
        ("rangle", '\u{27e9}', Close),
        ("lfloor", '\u{230a}', Open),
        ("rfloor", '\u{230b}', Close),
        ("lceil", '\u{2308}', Open),
        ("rceil", '\u{2309}', Close),
        ("vert", '|', Ord),
        ("Vert", '\u{2016}', Ord),
        ("ldots", '\u{2026}', Inner),
        ("cdots", '\u{22ef}', Inner),
        // Signs that are typed, with no name of their own here.
        ("", '(', Open),
        ("", '[', Open),
        ("", ')', Close),
        ("", ']', Close),
        ("", '!', Close),
        ("", '?', Close),
        ("", ',', Punct),
        ("", ';', Punct),
        ("", '+', Bin),
        ("", '\u{2212}', Bin),
        ("", '\u{2217}', Bin),
        ("", '=', Rel),
        ("", '<', Rel),
        ("", '>', Rel),
        ("", ':', Rel),
    ]
};

/// The operators set upright by name.
pub(crate) const OPERATORS: &[&str] = &[
    "sin", "cos", "tan", "log", "ln", "exp", "min", "max", "lim", "det", "gcd",
];

/// Those of [`OPERATORS`] whose scripts go under and over them in display style.
pub(crate) const LIMITED: &[&str] = &["min", "max", "lim", "det", "gcd"];

/// The large operators, and whether their scripts go under and over them in display style.
pub(crate) const LARGE: &[(&str, char, bool)] = &[
    ("sum", '\u{2211}', true),
    ("prod", '\u{220f}', true),
    ("int", '\u{222b}', false),
    ("oint", '\u{222e}', false),
];

/// The accents, and the mark each puts over its argument.
pub(crate) const ACCENTS: &[(&str, char)] = &[
    ("hat", '\u{302}'),
    ("tilde", '\u{303}'),
    ("bar", '\u{304}'),
    ("dot", '\u{307}'),
    ("ddot", '\u{308}'),
    ("vec", '\u{20d7}'),
];

/// The commands that stand alone and are not a symbol.
pub(crate) const SWITCHES: &[&str] = &["left", "right", "limits", "nolimits", "displaystyle"];

/// The commands that take an argument.
pub(crate) const TAKING: &[&str] = &[
    "frac",
    "dfrac",
    "tfrac",
    "sqrt",
    "overline",
    "text",
    "operatorname",
    "mathrm",
    "mathbf",
    "mathit",
    "mathbb",
    "mathcal",
];

/// The named spaces, in eighteenths of an em.
pub(crate) const SPACES: &[(&str, i32)] = &[("quad", 18), ("qquad", 36)];

/// Why something LaTeX knows is refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unsupported {
    /// Math that may come later.
    NotYet,
    /// Matrices, cases and alignment.
    Environment,
    /// Colour.
    Colour,
    /// Macros of the author's own.
    Macro,
    /// Chemistry.
    Chemistry,
}

pub(crate) fn unsupported(name: &str) -> Option<Unsupported> {
    match name {
        "underline" | "widehat" | "widetilde" | "overrightarrow" | "middle" | "binom" | "iint"
        | "iiint" | "bigcup" | "bigcap" | "bigoplus" | "coprod" | "big" | "Big" | "bigl"
        | "bigr" => Some(Unsupported::NotYet),
        "begin" | "end" | "matrix" | "pmatrix" | "cases" | "substack" => {
            Some(Unsupported::Environment)
        }
        "color" | "textcolor" => Some(Unsupported::Colour),
        "def" | "newcommand" | "renewcommand" => Some(Unsupported::Macro),
        "ce" => Some(Unsupported::Chemistry),
        _ => None,
    }
}

/// What the subset writes for a command of another name.
pub(crate) const MEANT: &[(&str, &str)] = &[
    ("land", "\\wedge"),
    ("lor", "\\vee"),
    ("lnot", "\\neg"),
    ("implies", "\\Rightarrow"),
    ("varnothing", "\\emptyset"),
    ("leqslant", "\\le"),
    ("geqslant", "\\ge"),
    ("lt", "<"),
    ("gt", ">"),
    ("ast", "*"),
    ("rm", "\\mathrm"),
    ("textrm", "\\text"),
    ("mbox", "\\text"),
    ("textit", "\\mathit"),
    ("textbf", "\\mathbf"),
    ("boldsymbol", "\\mathbf"),
    ("micro", "\\mu"),
    ("dots", "\\ldots"),
];

/// The character for `c` in an alphabet; `c` itself where the alphabet has none.
pub(crate) fn styled(c: char, alphabet: Alphabet) -> char {
    // Capital Latin, small Latin, digits, capital Greek, small Greek, and the variants.
    let (capital, small, digit, greek, lower, variant) = match alphabet {
        Alphabet::Roman => return c,
        Alphabet::Italic => (0x1D434, 0x1D44E, None, None, Some(0x1D6FC), Some(0x1D716)),
        Alphabet::Bold => (
            0x1D400,
            0x1D41A,
            Some(0x1D7CE),
            Some(0x1D6A8),
            Some(0x1D6C2),
            Some(0x1D6DC),
        ),
        Alphabet::Blackboard => (0x1D538, 0x1D552, Some(0x1D7D8), None, None, None),
        Alphabet::Script => (0x1D49C, 0x1D4B6, None, None, None, None),
    };
    // Letters that were encoded before the alphabets were, and left holes in them.
    let older = match (alphabet, c) {
        (Alphabet::Italic, 'h') => Some('\u{210e}'),
        (Alphabet::Blackboard, 'C') => Some('\u{2102}'),
        (Alphabet::Blackboard, 'H') => Some('\u{210d}'),
        (Alphabet::Blackboard, 'N') => Some('\u{2115}'),
        (Alphabet::Blackboard, 'P') => Some('\u{2119}'),
        (Alphabet::Blackboard, 'Q') => Some('\u{211a}'),
        (Alphabet::Blackboard, 'R') => Some('\u{211d}'),
        (Alphabet::Blackboard, 'Z') => Some('\u{2124}'),
        (Alphabet::Script, 'B') => Some('\u{212c}'),
        (Alphabet::Script, 'E') => Some('\u{2130}'),
        (Alphabet::Script, 'F') => Some('\u{2131}'),
        (Alphabet::Script, 'H') => Some('\u{210b}'),
        (Alphabet::Script, 'I') => Some('\u{2110}'),
        (Alphabet::Script, 'L') => Some('\u{2112}'),
        (Alphabet::Script, 'M') => Some('\u{2133}'),
        (Alphabet::Script, 'R') => Some('\u{211b}'),
        (Alphabet::Script, 'e') => Some('\u{212f}'),
        (Alphabet::Script, 'g') => Some('\u{210a}'),
        (Alphabet::Script, 'o') => Some('\u{2134}'),
        _ => None,
    };
    if let Some(older) = older {
        return older;
    }
    let from = |first: char, to: Option<u32>| {
        let offset = u32::from(c).checked_sub(u32::from(first))?;
        to?.checked_add(offset).and_then(char::from_u32)
    };
    let nth = |n: u32| {
        variant
            .and_then(|v: u32| v.checked_add(n))
            .and_then(char::from_u32)
    };
    match c {
        'A'..='Z' => from('A', Some(capital)),
        'a'..='z' => from('a', Some(small)),
        '0'..='9' => from('0', digit),
        '\u{391}'..='\u{3a9}' => from('\u{391}', greek),
        '\u{3b1}'..='\u{3c9}' => from('\u{3b1}', lower),
        '\u{3f5}' => nth(0),
        '\u{3d1}' => nth(1),
        '\u{3d5}' => nth(3),
        '\u{3f1}' => nth(4),
        // The partial sign sits just before the variants, and leans as they do.
        '\u{2202}' => variant
            .and_then(|v| v.checked_sub(1))
            .and_then(char::from_u32),
        _ => None,
    }
    .unwrap_or(c)
}
