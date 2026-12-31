//! The declared exceptions, `[[allow]]`, of geometry findings and of warnings.

use tympan_kernel::Rule;

use crate::diag::{Code, Diagnostic};
use crate::id::ItemRef;
use crate::span::{Located, Span};

/// A geometry rule an author may excuse: the kernel's rules G001 to G009 ([kernel RFC,
/// "Checker semantics"]; [source and kit RFC, "Declared exceptions"]).
///
/// [kernel RFC, "Checker semantics"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#checker-semantics
/// [source and kit RFC, "Declared exceptions"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#declared-exceptions
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AllowedRule(Rule);

impl AllowedRule {
    /// The rule of a code, or `None` for a code that cannot be excused.
    #[must_use]
    pub fn from_code(code: Code) -> Option<AllowedRule> {
        [
            Rule::OutsideCanvas,
            Rule::OutsideParent,
            Rule::BoxOverlap,
            Rule::LabelOverflow,
            Rule::LabelCollision,
            Rule::EdgeThroughBox,
            Rule::EdgeOverlap,
            Rule::EdgeOverLabel,
            Rule::RouteBroken,
            Rule::LabelOnStroke,
        ]
        .into_iter()
        .find(|&rule| Code::of_rule(rule) == code)
        .map(AllowedRule)
    }

    /// Whether an exception of this rule may excuse a violation of `rule`: the same rule, or the
    /// same code's rule for a line that is a curve. A finding of either names items.
    #[must_use]
    pub fn excuses(self, rule: Rule) -> bool {
        let of_curves = matches!(
            rule,
            Rule::CurveThroughBox
                | Rule::CurveOverRoute
                | Rule::CurveOverLabel
                | Rule::CurvesMeet
                | Rule::RouteOffOutline
                | Rule::CurveBroken
        );
        rule == self.0 || of_curves && Code::of_rule(rule) == Code::of_rule(self.0)
    }

    /// The kernel rule; never `UnusedAllow`.
    #[must_use]
    pub fn rule(self) -> Rule {
        self.0
    }
}

/// One `[[allow]]` ([source and kit RFC, "Declared exceptions"]; decision D4). Its items are
/// not checked against the figure: one that matches nothing is A001, found after the check.
///
/// [source and kit RFC, "Declared exceptions"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#declared-exceptions
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AllowDecl {
    /// `n` of `allow[n]`.
    pub index: usize,
    /// The `[[allow]]` table itself; its path is `allow[n]`.
    pub span: Span,
    /// The excused rule.
    pub rule: Located<AllowedRule>,
    /// The item it is about. An edge id is resolved to [`ItemRef::Edge`] and its like.
    pub first: Located<ItemRef>,
    /// The other item, for a rule about a pair.
    pub second: Option<Located<ItemRef>>,
    /// Why.
    pub reason: Located<String>,
}

/// One `[[allow]]` of a warning ([accepted warnings RFC]). It excuses every warning of its code
/// about exactly its items.
///
/// [accepted warnings RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-accepted-warnings.md
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WarningAllow {
    /// `n` of `allow[n]`.
    pub index: usize,
    /// The `[[allow]]` table itself.
    pub span: Span,
    /// The excused warning.
    pub code: Located<Code>,
    /// Its subjects as the report names them: the `id` of each, or its `path` where it has none.
    pub items: Vec<Located<String>>,
    /// Why.
    pub reason: Located<String>,
    /// For a reading rule, the largest measured value accepted (in sub-units).
    pub max: Option<Located<i32>>,
}

impl WarningAllow {
    /// Whether this is an exception for `found`: its code, and all its subjects in any order.
    #[must_use]
    pub fn names(&self, found: &Diagnostic) -> bool {
        if found.code() != self.code.value {
            return false;
        }
        let subjects = found.subjects.iter();
        let mut had: Vec<&str> = subjects
            .filter_map(|s| s.id.as_deref().or(s.path.as_deref()))
            .collect();
        let mut named: Vec<&str> = self.items.iter().map(|i| i.value.as_str()).collect();
        had.sort_unstable();
        named.sort_unstable();
        had == named
    }

    /// Whether this exception accepts `found`: it names `found` and, for a reading rule, states
    /// a `max` at least as large as the finding's primary measured value.
    #[must_use]
    pub fn accepts(&self, found: &Diagnostic) -> bool {
        if !self.names(found) {
            return false;
        }
        if !self.code.value.is_reading_rule() {
            return true;
        }
        let Some(max) = &self.max else {
            return false;
        };
        let Some((_, measured)) = found.measurements.iter().next() else {
            return false;
        };
        measured.0 <= max.value
    }
}

/// The `[[allow]]` entries of a figure.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Allows {
    /// The declared exceptions of geometry findings, in source order.
    pub geometry: Vec<AllowDecl>,
    /// The declared exceptions of warnings, in source order.
    pub warnings: Vec<WarningAllow>,
}
