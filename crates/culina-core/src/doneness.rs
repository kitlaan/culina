//! Action fields in the sentence (design.md, Timing): a step's duration,
//! manner notes, and doneness condition, where they go in its sentence, and
//! the lint for a cue written twice. Renderers and the lint share `place`,
//! so the clause the lint checks is the clause the card prints the cue
//! after.

use crate::ast::{Document, Seg, Step};
use crate::fields::Field;
use crate::lexicon::Lexicon;

/// The step's condition, if its action has one (at most one; the parser
/// rejects a second).
pub fn condition(step: &Step) -> Option<&Field> {
    step.action.fields.iter().find(|f| f.is_condition())
}

/// The step's duration — a time quantity or a fuzzy entry (at most one;
/// the parser rejects a second).
pub fn duration(step: &Step) -> Option<&Field> {
    step.action.fields.iter().find(|f| f.is_duration())
}

/// The action's other fields, in the author's order: manner notes
/// ("coarsely"), and any quantity that is not a time.
pub fn manner(step: &Step) -> impl Iterator<Item = &Field> {
    step.action
        .fields
        .iter()
        .filter(|f| !f.is_duration() && !f.is_condition())
}

/// Where the action fields go: before byte `at` of head segment `seg`.
/// `seg == head.len()` means the end of the head line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub seg: usize,
    pub at: usize,
}

/// The insertion point: the head's first `;`, `.` or `=>` outside
/// parentheses. Commas do not count — they also separate ingredient lists.
/// A `.` before a digit is a decimal point, not the end of the clause.
pub fn place(head: &[Seg]) -> Place {
    let mut depth = 0usize;
    for (seg, s) in head.iter().enumerate() {
        match s {
            Seg::Arrow => return Place { seg, at: 0 },
            Seg::Prose(p) => {
                let mut chars = p.char_indices().peekable();
                while let Some((at, c)) = chars.next() {
                    match c {
                        '(' => depth += 1,
                        ')' => depth = depth.saturating_sub(1),
                        ';' if depth == 0 => return Place { seg, at },
                        '.' if depth == 0 => {
                            let decimal = chars.peek().is_some_and(|(_, n)| n.is_ascii_digit());
                            if !decimal {
                                return Place { seg, at };
                            }
                        }
                        _ => {}
                    }
                }
            }
            Seg::Tag(_) | Seg::Plus => {}
        }
    }
    Place {
        seg: head.len(),
        at: 0,
    }
}

/// Steps whose lead clause already says the cue's marker word: with the
/// condition inserted, the card would say "until" twice.
pub fn warnings(doc: &Document, lex: &Lexicon) -> Vec<String> {
    doc.steps()
        .filter_map(|step| {
            let cond = condition(step)?;
            let p = place(&step.head);
            let lead = step.head.iter().enumerate().filter_map(|(i, s)| match s {
                Seg::Prose(t) if i < p.seg => Some(t.as_str()),
                Seg::Prose(t) if i == p.seg => Some(&t[..p.at]),
                _ => None,
            });
            let twice = lead
                .flat_map(|t| lex.doneness.words.iter().map(move |m| (t, m)))
                .find(|(t, m)| has_word(t, m))?;
            Some(format!(
                "line {}: ':{}' has the condition '{}', and its sentence also says '{}' before the cue goes in — the card would say it twice; keep one",
                step.line_no,
                step.action.verb,
                cond.raw.trim(),
                twice.1
            ))
        })
        .collect()
}

/// Whole-word, case-insensitive match.
fn has_word(text: &str, word: &str) -> bool {
    let text = text.to_lowercase();
    let word = word.to_lowercase();
    let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    text.match_indices(&word).any(|(i, _)| {
        boundary(text[..i].chars().next_back()) && boundary(text[i + word.len()..].chars().next())
    })
}
