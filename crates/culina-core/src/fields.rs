//! The field grammar: split, classify, partition.
//!
//! Split happens in the inline scanner; classify and partition live here.
//! A field is a quantity only if the quantity grammar consumes it fully —
//! approx prefix, number (decimal, fraction, mixed, range), optional unit
//! by longest match, nothing left over. Otherwise it is a note. This
//! full-consumption rule is what makes parse-or-note deterministic.
//!
//! Approx and lower-bound prefixes and the unit dictionary come from the
//! lexicon (design.md, Lexicons); the partition rule is: quantities first, the
//! first note ends the amount list, and a quantity after a note is a
//! syntax error, not a demotion.

use crate::error::{ParseError, Result};
use crate::lexicon::Lexicon;
use crate::units::{Dimension, Unit};

/// One `|` field of a tag or action: the raw text (printed verbatim) plus
/// its classification.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub raw: String,
    pub kind: FieldKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FieldKind {
    Quantity(Quantity),
    Note,
    /// An action note that opens with a doneness marker (design.md, Timing):
    /// `until doubled`. `cue` is the byte offset where the words after the
    /// marker start. Only actions carry it; on a tag the same text is a note.
    Condition {
        cue: usize,
    },
    /// An action note that is a whole fuzzy-duration entry ("overnight").
    /// Only actions carry it; on a tag the same text is a note.
    Fuzzy,
}

impl Field {
    pub fn quantity(&self) -> Option<&Quantity> {
        match &self.kind {
            FieldKind::Quantity(q) => Some(q),
            FieldKind::Note | FieldKind::Condition { .. } | FieldKind::Fuzzy => None,
        }
    }

    pub fn is_quantity(&self) -> bool {
        matches!(self.kind, FieldKind::Quantity(_))
    }

    pub fn is_condition(&self) -> bool {
        matches!(self.kind, FieldKind::Condition { .. })
    }

    /// A time quantity or a fuzzy duration: what a grid or a timer reads as
    /// the step's time (design.md, Timing).
    pub fn is_duration(&self) -> bool {
        match &self.kind {
            FieldKind::Quantity(q) => q.is_time(),
            FieldKind::Fuzzy => true,
            _ => false,
        }
    }

    /// A condition's words after the marker: "doubled" for `until doubled`.
    pub fn cue(&self) -> Option<&str> {
        match self.kind {
            FieldKind::Condition { cue } => Some(self.raw[cue..].trim_end()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Quantity {
    pub approx: bool,
    /// A lower-bound prefix ("at least") opened the field.
    pub at_least: bool,
    pub value: Value,
    /// `None` means a plain count (`@{egg|1}`).
    pub unit: Option<Unit>,
}

impl Quantity {
    pub fn dim(&self) -> Option<Dimension> {
        self.unit.as_ref().map(|u| u.dim)
    }

    pub fn is_time(&self) -> bool {
        self.dim() == Some(Dimension::Time)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Single(f64),
    Range(f64, f64),
}

/// Classify one raw field against a lexicon. Never fails: an unparseable
/// field is a note.
pub fn classify(lex: &Lexicon, raw: &str) -> FieldKind {
    match parse_quantity(lex, raw) {
        Some(q) => FieldKind::Quantity(q),
        None => FieldKind::Note,
    }
}

/// Quantities must precede notes. A quantity after a note fails loudly —
/// silent demotion would drop the amount from scaling.
pub fn check_partition(line_no: usize, fields: &[Field]) -> Result<()> {
    let mut seen_note = false;
    for f in fields {
        match &f.kind {
            FieldKind::Note | FieldKind::Condition { .. } | FieldKind::Fuzzy => seen_note = true,
            FieldKind::Quantity(_) if seen_note => {
                return Err(ParseError::QuantityAfterNote {
                    line: line_no,
                    field: f.raw.clone(),
                });
            }
            FieldKind::Quantity(_) => {}
        }
    }
    Ok(())
}

/// Reclassify an action's notes: a marker-led note is a condition, a whole
/// fuzzy-duration entry is a duration. Fail on a second of either — two
/// cues would render as "until a until b", and two durations give a timer
/// no one value.
pub fn mark_action_fields(lex: &Lexicon, line_no: usize, fields: &mut [Field]) -> Result<()> {
    let mut seen_condition = false;
    let mut seen_duration = false;
    for f in fields.iter_mut() {
        if matches!(f.kind, FieldKind::Note) {
            if let Some(cue) = lex
                .doneness
                .words
                .iter()
                .find_map(|m| marker_prefix(&f.raw, m))
            {
                if seen_condition {
                    return Err(ParseError::SecondCondition {
                        line: line_no,
                        field: f.raw.clone(),
                    });
                }
                seen_condition = true;
                f.kind = FieldKind::Condition { cue };
                continue;
            }
            if lex.fuzzy(&f.raw).is_some() {
                f.kind = FieldKind::Fuzzy;
            }
        }
        if f.is_duration() {
            if seen_duration {
                return Err(ParseError::SecondDuration {
                    line: line_no,
                    field: f.raw.clone(),
                });
            }
            seen_duration = true;
        }
    }
    Ok(())
}

/// Where the cue starts, if `raw` opens with `marker` as a whole word
/// (ignoring case) followed by more words. The marker alone is no cue.
pub fn marker_prefix(raw: &str, marker: &str) -> Option<usize> {
    let start = raw.len() - raw.trim_start().len();
    let text = &raw[start..];
    // Walk chars, not bytes: lowercasing can change a char's byte length,
    // so the prefix is cut at the marker's char count.
    let n = marker.chars().count();
    let end = text.char_indices().nth(n).map_or(text.len(), |(i, _)| i);
    if text[..end].to_lowercase() != marker.to_lowercase() {
        return None;
    }
    let rest = &text[end..];
    let words = rest.trim_start();
    if words.len() == rest.len() || words.trim_end().is_empty() {
        return None; // glued ("untilX") or nothing after the marker
    }
    Some(start + end + (rest.len() - words.len()))
}

pub fn parse_quantity(lex: &Lexicon, raw: &str) -> Option<Quantity> {
    let chars: Vec<char> = raw.trim().chars().collect();
    let mut i = 0;

    // One hedge at most: "about" or "at least", not both.
    let mut approx = false;
    let mut at_least = false;
    if let Some(len) = prefix_len(&lex.lower_bound.words, &chars) {
        at_least = true;
        i = len;
    } else if let Some(len) = prefix_len(&lex.approx.words, &chars) {
        approx = true;
        i = len;
    }

    let (value, next) = parse_number(&chars, i)?;
    i = next;
    let (unit, next) = parse_unit(lex, &chars, i)?;
    i = next;

    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    if i != chars.len() {
        return None; // leftover text — the whole field is a note
    }
    Some(Quantity {
        approx,
        at_least,
        value,
        unit,
    })
}

fn prefix_len(words: &[String], chars: &[char]) -> Option<usize> {
    let word: &str = &chars.iter().collect::<String>();
    let mut best: Option<usize> = None;
    for w in words {
        if word.starts_with(w.as_str()) {
            let len = w.chars().count();
            if best.is_none_or(|b| len > b) {
                best = Some(len);
            }
        }
    }
    let mut i = best?;
    while chars.get(i).is_some_and(|c| c.is_whitespace()) {
        i += 1;
    }
    if i >= chars.len() {
        return None; // prefix with nothing after it — not a quantity
    }
    Some(i)
}

fn parse_number(chars: &[char], start: usize) -> Option<(Value, usize)> {
    let (first, i) = parse_single(chars, start)?;

    // Range: 1-2 (spaces around the dash are lenient input)
    let k = skip_ws(chars, i);
    if chars.get(k) == Some(&'-') {
        let k2 = skip_ws(chars, k + 1);
        if let Some((second, end)) = parse_single(chars, k2) {
            return Some((Value::Range(first, second), end));
        }
    }

    // Mixed number: 1 1/3
    let k = skip_ws(chars, i);
    if k > i {
        if let Some((frac, end)) = parse_fraction(chars, k) {
            return Some((Value::Single(first + frac), end));
        }
    }

    Some((Value::Single(first), i))
}

fn parse_single(chars: &[char], start: usize) -> Option<(f64, usize)> {
    if let Some((v, end)) = parse_fraction(chars, start) {
        return Some((v, end));
    }
    parse_decimal(chars, start)
}

fn parse_fraction(chars: &[char], start: usize) -> Option<(f64, usize)> {
    let (num, i) = parse_digits(chars, start)?;
    if chars.get(i) != Some(&'/') {
        return None;
    }
    let (den, j) = parse_digits(chars, i + 1)?;
    if den == 0.0 {
        return None;
    }
    Some((num / den, j))
}

fn parse_decimal(chars: &[char], start: usize) -> Option<(f64, usize)> {
    let (int, i) = parse_digits(chars, start)?;
    if chars.get(i) == Some(&'.') {
        if let Some((frac, j)) = parse_digits(chars, i + 1) {
            let scale = 10f64.powi((j - (i + 1)) as i32);
            return Some((int + frac / scale, j));
        }
    }
    Some((int, i))
}

fn parse_digits(chars: &[char], start: usize) -> Option<(f64, usize)> {
    let mut i = start;
    let mut value: f64 = 0.0;
    while chars.get(i).is_some_and(|c| c.is_ascii_digit()) {
        value = value * 10.0 + chars[i].to_digit(10).unwrap() as f64;
        i += 1;
    }
    if i == start {
        return None;
    }
    Some((value, i))
}

/// Units are optional (a count has none) and come from the lexicon: the
/// key, short, and long spellings, each plus its +s plural. Longest match
/// wins; the character after the unit must end the field or be whitespace.
/// Always succeeds; the caller's full-consumption check catches leftovers.
fn parse_unit(lex: &Lexicon, chars: &[char], start: usize) -> Option<(Option<Unit>, usize)> {
    let j = skip_ws(chars, start);

    // % escape: force an unknown unit (`1%glug`).
    if chars.get(j) == Some(&'%') {
        let mut k = j + 1;
        let word_start = k;
        while k < chars.len() && !chars[k].is_whitespace() {
            k += 1;
        }
        if k == word_start {
            return None;
        }
        let name: String = chars[word_start..k].iter().collect();
        return Some((
            Some(Unit {
                spelling: name.clone(),
                name,
                dim: Dimension::Other,
                factor: None,
            }),
            k,
        ));
    }

    let spellings = lex.unit_spellings();
    let mut best: Option<usize> = None;
    for (idx, (spelling, _, _)) in spellings.iter().enumerate() {
        if starts_with_at(chars, j, spelling) {
            let end = j + spelling.chars().count();
            let boundary = end == chars.len() || chars[end].is_whitespace();
            let longer =
                best.is_none_or(|b| spelling.chars().count() > spellings[b].0.chars().count());
            if boundary && longer {
                best = Some(idx);
            }
        }
    }
    match best {
        Some(idx) => {
            let (spelling, key, def) = &spellings[idx];
            Some((
                Some(Unit {
                    name: key.clone(),
                    spelling: spelling.clone(),
                    dim: def.dim,
                    factor: def.factor,
                }),
                j + spelling.chars().count(),
            ))
        }
        None => Some((None, j)),
    }
}

fn starts_with_at(chars: &[char], at: usize, prefix: &str) -> bool {
    let mut prefix_chars = prefix.chars();
    for &c in &chars[at..] {
        match prefix_chars.next() {
            Some(p) if p == c => {}
            _ => return false,
        }
    }
    // The prefix must be fully consumed — zip alone would truncate-match
    // "hour" against the "hours" entry and overflow the slice.
    prefix_chars.next().is_none()
}

fn skip_ws(chars: &[char], at: usize) -> usize {
    let mut i = at;
    while chars.get(i).is_some_and(|c| c.is_whitespace()) {
        i += 1;
    }
    i
}
