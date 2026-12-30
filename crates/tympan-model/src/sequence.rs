//! A sequence diagram as its source states it, with what follows from the text alone: the ids of
//! its steps and the extent of its activation bars ([sequence RFC]). No distance is here: those
//! are measured by the stage that places it.
//!
//! [sequence RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-sequence.md#source

use crate::figure::BoxDecl;
use crate::span::Span;

/// The participants in order, the steps in order and the bars.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sequence {
    /// Left to right, as `lifelines` names them. One with no `[box.<name>]` table has its name
    /// as its label.
    pub participants: Vec<BoxDecl>,
    /// Top to bottom, as `steps` writes them.
    pub steps: Vec<Step>,
    /// The activation bars, by lifeline and then by where they start.
    pub bars: Vec<Bar>,
}

/// One line of `steps`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Step {
    /// A name made from what the line says, not from where it stands: `app>room.hold-table-12`.
    pub id: String,
    /// The bytes of the line in the source, without its indentation.
    pub span: Span,
    /// Exact source span of the step's trailing words (`Message`, `Open`, `Else`, `Note`, `Gap`),
    /// when non-empty.
    pub words_span: Option<Span>,
    /// What it states.
    pub kind: StepKind,
}

/// What a line states. Words hold `\n` between their lines and may be empty.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StepKind {
    /// A message or a reply.
    Message(Message),
    /// The opening of a group.
    Open {
        /// Its kind.
        group: Group,
        /// Its words.
        words: String,
    },
    /// The next branch of an `alt`.
    Else {
        /// Its words.
        words: String,
    },
    /// The end of the innermost group.
    End,
    /// A note from one participant to another, by their place in
    /// [`participants`](Sequence::participants); one and the same for a note over one.
    Note {
        /// The leftmost.
        first: usize,
        /// The rightmost.
        last: usize,
        /// Its words.
        words: String,
    },
    /// Time passing.
    Gap {
        /// Its words.
        words: String,
    },
}

/// A message between two participants, or from one to itself.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Message {
    /// The sender's place in [`participants`](Sequence::participants).
    pub from: usize,
    /// The receiver's.
    pub to: usize,
    /// Written `-->`: a dashed line with an open head.
    pub reply: bool,
    /// Its words.
    pub words: String,
}

/// The kind of a group.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    /// `loop`.
    Loop,
    /// `opt`.
    Opt,
    /// `alt`.
    Alt,
}

impl Group {
    /// The word that opens it.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Group::Loop => "loop",
            Group::Opt => "opt",
            Group::Alt => "alt",
        }
    }
}

/// An activation bar: one participant at work from one step to another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bar {
    /// The participant.
    pub who: usize,
    /// The step it starts at: the message that opens it, or the `else` or `end` it goes on from.
    pub from: usize,
    /// The step it ends at: a message, or the `else` or `end` that ends its branch.
    pub to: usize,
    /// How many bars of the participant it overlaps and starts after: 0 sits on the lifeline.
    pub level: usize,
}
