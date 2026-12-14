//! Action fields (design.md, Timing): the lexicon sorts each field into a
//! duration, a condition, or a manner note, and every one goes into the
//! sentence. Also the plain text's summed portions and the JSON-LD rule
//! that it says nothing less than the source.

use culina_core::ast::{Block, Step};
use culina_core::error::ParseError;
use culina_core::fields::FieldKind;
use culina_core::fmt::prepare;
use culina_core::grid::{grid, html_grid, CellKind, Op};
use culina_core::lexicon::Lexicon;
use culina_core::parse::parse;
use culina_core::render::{card, html_fragment, jsonld};

fn first_step(input: &str) -> Step {
    let doc = parse(input).expect("parse");
    match doc.blocks.into_iter().next() {
        Some(Block::Step(s)) => s,
        other => panic!("expected a step, got {other:?}"),
    }
}

fn kinds(input: &str) -> Vec<FieldKind> {
    first_step(input)
        .action
        .fields
        .into_iter()
        .map(|f| f.kind)
        .collect()
}

fn src(body: &str) -> String {
    format!(">> title: T\n>> servings: 1\n\n{body}")
}

fn texts(body: &str) -> Vec<String> {
    let (doc, _, _) = prepare(&src(body), None).expect("recipe prepares");
    card(&doc)
        .sections
        .iter()
        .flat_map(|(_, s)| s.iter().map(|m| m.text.clone()))
        .collect()
}

fn op(body: &str, verb: &str) -> Op {
    let (doc, _, _) = prepare(&src(body), None).expect("recipe prepares");
    grid(&doc)
        .rows
        .iter()
        .flatten()
        .find_map(|c| match &c.kind {
            CellKind::Step { ops, .. } => ops.iter().find(|o| o.verb == verb).cloned(),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no '{verb}' op"))
}

// Classification: the lexicon alone decides.

#[test]
fn at_least_is_a_lower_bound_duration() {
    match &kinds(":{cool|at least 1 hour} @loaf.\n")[0] {
        FieldKind::Quantity(q) => {
            assert!(q.is_time());
            assert!(q.at_least);
            assert!(!q.approx);
        }
        other => panic!("expected a time, got {other:?}"),
    }
}

#[test]
fn a_whole_fuzzy_entry_is_a_duration_ignoring_case() {
    assert_eq!(kinds(":{rest|overnight} @dough.\n"), vec![FieldKind::Fuzzy]);
    assert_eq!(kinds(":{rest|Overnight} @dough.\n"), vec![FieldKind::Fuzzy]);
    assert_eq!(
        kinds(":{proof|a few min} @yeast.\n"),
        vec![FieldKind::Fuzzy]
    );
    assert_eq!(
        kinds(":{rest|a few minutes} @dough.\n"),
        vec![FieldKind::Fuzzy]
    );
}

#[test]
fn a_fuzzy_entry_inside_a_longer_field_is_manner() {
    assert_eq!(
        kinds(":{rest|a few min more} @dough.\n"),
        vec![FieldKind::Note]
    );
}

#[test]
fn words_the_lexicon_does_not_know_are_manner() {
    assert_eq!(kinds(":{chop|coarsely} @pecans.\n"), vec![FieldKind::Note]);
    assert_eq!(
        kinds(":{rest|a couple of hours} @dough.\n"),
        vec![FieldKind::Note]
    );
}

#[test]
fn a_fuzzy_entry_on_a_tag_stays_a_note() {
    let step = first_step(":rest @{dough|overnight}.\n");
    let tag = step
        .head
        .iter()
        .find_map(|s| match s {
            culina_core::ast::Seg::Tag(t) => Some(t),
            _ => None,
        })
        .expect("a tag");
    assert_eq!(tag.fields[0].kind, FieldKind::Note);
}

#[test]
fn second_duration_is_an_error() {
    for input in [
        ":{rest|8 hours|overnight} @dough.\n",
        ":{bake|1 hour|60 min} @loaf.\n",
    ] {
        match parse(input) {
            Err(ParseError::SecondDuration { line: 1, .. }) => {}
            other => panic!("{input}: expected SecondDuration, got {other:?}"),
        }
    }
}

#[test]
fn a_time_after_a_fuzzy_duration_is_a_quantity_after_a_note() {
    match parse(":{rest|overnight|8 hours} @dough.\n") {
        Err(ParseError::QuantityAfterNote { .. }) => {}
        other => panic!("expected QuantityAfterNote, got {other:?}"),
    }
}

#[test]
fn a_lower_bound_overlay_unions() {
    let over = Lexicon::from_toml("[lower-bound]\nwords = [\"no less than\"]\n").expect("parses");
    let lex = Lexicon::english().overlay(&over);
    let q = culina_core::fields::parse_quantity(&lex, "no less than 2 min").expect("a time");
    assert!(q.at_least);
    let q = culina_core::fields::parse_quantity(&lex, "at least 2 min").expect("a time");
    assert!(q.at_least);
}

// The sentence: manner bare, then the duration in parentheses, then the cue.

#[test]
fn fields_go_in_manner_duration_condition_order() {
    let t = texts(":{chop|2 min|coarsely|until fine} @pecans => _chopped.\n:mix _chopped.\n");
    assert_eq!(t[0], "chop pecans coarsely (2 min) until fine.");
}

#[test]
fn manner_notes_keep_the_author_order() {
    let t = texts(":{mix|slowly|by hand} @flour.\n");
    assert_eq!(t[0], "mix flour slowly by hand.");
}

#[test]
fn a_manner_note_alone_goes_in_bare() {
    let t = texts(":{chop|coarsely} @pecans => _chopped.\n:mix _chopped.\n");
    assert_eq!(t[0], "chop pecans coarsely.");
}

#[test]
fn durations_go_in_parentheses() {
    let t = texts(":{rest|overnight} @dough.\n:{cool|at least 1 hour} @loaf.\n:{mix|6 min} @salt into @dough at medium speed.\n");
    assert_eq!(t[0], "rest dough (overnight).");
    assert_eq!(t[1], "cool loaf (at least 1 hour).");
    assert_eq!(t[2], "mix salt into dough at medium speed (6 min).");
}

#[test]
fn html_wraps_each_field_and_keeps_the_timer_hook() {
    let (doc, _, _) = prepare(
        &src(":{chop|2 min|coarsely} @pecans.\n:{rest|overnight} @dough.\n:{cool|at least 1 hour} @loaf.\n"),
        None,
    )
    .expect("recipe prepares");
    let html = html_fragment(&card(&doc));
    assert!(
        html.contains("<span class=\"culina-manner\">coarsely</span> <span class=\"culina-duration\">(2 min)</span>."),
        "{html}"
    );
    assert!(html.contains("data-duration=\"2 min\""), "{html}");
    assert!(html.contains("data-duration=\"at least 1 hour\""), "{html}");
    // A fuzzy duration has no number for a timer to start from.
    assert!(!html.contains("data-duration=\"overnight\""), "{html}");
}

// Plain text: a summed ingredient names its portion.

const SPLIT: &str =
    ":mix @{water|100 g}, @{flour|200 g} => _dough.\n:fold @{water|50 g} into _dough.\n";

#[test]
fn plain_text_names_only_a_summed_portion() {
    let t = texts(SPLIT);
    assert_eq!(t[0], "mix water (100 g), flour.");
    assert_eq!(t[1], "fold water (50 g) into dough.");
}

#[test]
fn html_keeps_portions_in_data_amounts_only() {
    let (doc, _, _) = prepare(&src(SPLIT), None).expect("recipe prepares");
    let html = html_fragment(&card(&doc));
    // The page also embeds JSON-LD, which does name the portion.
    let steps: String = html
        .lines()
        .filter(|l| l.starts_with("<li class=\"culina-step\""))
        .collect();
    assert!(!steps.contains("water (100 g)"), "{steps}");
    assert!(steps.contains("data-amounts=\"100 g\""), "{steps}");
}

#[test]
fn grid_hover_names_the_summed_portion_and_the_fields() {
    let o = op(
        ":mix @{water|100 g}, @{flour|200 g} => _dough.\n:{fold|5 min|gently} @{water|50 g} into _dough.\n",
        "fold",
    );
    assert_eq!(o.prose, "fold water (50 g) into dough gently (5 min).");
}

// JSON-LD.

#[test]
fn jsonld_capitalizes_steps_and_puts_amounts_first() {
    let (doc, _, _) = prepare(
        &src(":{mix|6 min} @{whole milk|290 g}, @{onion|diced} => _base.\n:fold _base.\n"),
        None,
    )
    .expect("recipe prepares");
    let ld = jsonld(&card(&doc));
    assert_eq!(
        ld["recipeInstructions"][0],
        "Mix whole milk, onion (6 min)."
    );
    assert_eq!(ld["recipeIngredient"][0], "290 g whole milk");
    assert_eq!(ld["recipeIngredient"][1], "onion, diced");
}

// The grid: durations in the time slot, manner with the verb.

#[test]
fn grid_time_slot_takes_only_durations() {
    let o = op(
        ":{chop|coarsely} @pecans => _chopped.\n:mix _chopped, @flour.\n",
        "chop",
    );
    assert_eq!(o.time, None);
    assert_eq!(o.manner, vec!["coarsely".to_string()]);
    let o = op(
        ":{proof|a few min} @yeast => _starter.\n:mix _starter, @flour.\n",
        "proof",
    );
    assert_eq!(o.time.as_deref(), Some("a few min"));
    assert!(o.manner.is_empty());
}

#[test]
fn grid_prints_manner_after_the_verb() {
    let (doc, _, _) = prepare(
        &src(":{chop|coarsely} @pecans => _chopped.\n:mix _chopped, @flour.\n"),
        None,
    )
    .expect("recipe prepares");
    let html = html_grid(&grid(&doc));
    assert!(
        html.contains("chop</span> <span class=\"culina-grid-manner\">coarsely</span>"),
        "{html}"
    );
    assert!(!html.contains("culina-grid-time\">coarsely"), "{html}");
}

#[test]
fn grid_footer_keeps_manner_notes() {
    let (doc, _, _) = prepare(
        &src(":mix @flour => _loaf.\n:{slice|thinly} _loaf.\n:serve _loaf.\n"),
        None,
    )
    .expect("recipe prepares");
    assert_eq!(grid(&doc).footer, vec!["slice thinly", "serve"]);
}
