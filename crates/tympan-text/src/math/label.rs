//! A label cut at its dollars.

use super::parse::{Fault, Refusal};

/// A stretch of a label.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Piece<'a> {
    /// Words, with `\$` already a dollar sign.
    Text {
        /// The byte of the label they start at.
        at: usize,
        /// The words.
        words: String,
    },
    /// The formula between two dollars, and where it starts in the label.
    Math {
        /// The byte of the label the formula starts at.
        at: usize,
        /// The formula.
        source: &'a str,
    },
}

/// Cuts a label of a figure with math at its dollars.
///
/// # Errors
///
/// A [`Refusal`] with its span in the label: a `$` with no partner, `$$`, or a control
/// character or line break between two dollars.
pub fn split(label: &str) -> Result<Vec<Piece<'_>>, Refusal> {
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut open: Option<usize> = None;
    let mut in_code = false;
    let mut escaped = false;
    let mut from_text = 0;
    for (at, c) in label.char_indices() {
        let after = at.saturating_add(c.len_utf8());
        if let Some(dollar) = open {
            if c == '$' && !escaped {
                let from = dollar.saturating_add(1);
                if from == at {
                    return Err(Refusal::new(dollar, after, Fault::Display));
                }
                if !text.is_empty() {
                    pieces.push(Piece::Text {
                        at: from_text,
                        words: std::mem::take(&mut text),
                    });
                }
                from_text = after;
                pieces.push(Piece::Math {
                    at: from,
                    source: label.get(from..at).unwrap_or_default(),
                });
                open = None;
            } else if c.is_control() {
                return Err(Refusal::new(at, after, Fault::Control));
            }
            escaped = c == '\\' && !escaped;
        } else if in_code {
            text.push(c);
            if c == '`' {
                in_code = false;
            }
            escaped = false;
        } else if c == '`'
            && !escaped
            && label
                .get(after..)
                .and_then(|rest| rest.split('\n').next())
                .is_some_and(|line| line.contains('`'))
        {
            text.push(c);
            in_code = true;
            escaped = false;
        } else if c == '$' {
            // `\$` outside math is the sign itself.
            if escaped {
                text.pop();
                text.push('$');
                escaped = false;
            } else {
                open = Some(at);
            }
        } else {
            text.push(c);
            escaped = c == '\\';
        }
    }
    if let Some(dollar) = open {
        return Err(Refusal::new(
            dollar,
            dollar.saturating_add(1),
            Fault::Unpaired,
        ));
    }
    if !text.is_empty() {
        pieces.push(Piece::Text {
            at: from_text,
            words: text,
        });
    }
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_is_cut_at_its_dollars() {
        assert_eq!(
            split("Cost \\$5, rate $r_0$ a day"),
            Ok(vec![
                Piece::Text {
                    at: 0,
                    words: "Cost $5, rate ".to_owned()
                },
                Piece::Math {
                    at: 16,
                    source: "r_0"
                },
                Piece::Text {
                    at: 20,
                    words: " a day".to_owned()
                },
            ])
        );
        assert_eq!(
            split("$\\$4$"),
            Ok(vec![Piece::Math {
                at: 1,
                source: "\\$4"
            }])
        );
        // Paired code spans disable `$` inside them while `$...$` beside them stays math.
        assert_eq!(
            split("run `echo $a` and $x^2$"),
            Ok(vec![
                Piece::Text {
                    at: 0,
                    words: "run `echo $a` and ".to_owned()
                },
                Piece::Math {
                    at: 19,
                    source: "x^2"
                },
            ])
        );
    }

    #[test]
    fn what_cannot_be_cut_is_refused_and_repaired() {
        let refused = |label: &str| {
            let refusal = split(label).expect_err(label);
            (refusal.fault, refusal.fix(label))
        };
        assert_eq!(
            refused("costs $5"),
            (Fault::Unpaired, Some("costs \\$5".to_owned()))
        );
        assert_eq!(refused("$$x$$").0, Fault::Display);
        // What `"$\nu$"` becomes in a TOML basic string.
        assert_eq!(refused("$\nu$"), (Fault::Control, None));
    }
}
