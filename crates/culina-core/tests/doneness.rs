//! Doneness conditions (design.md, Timing): the worked cases from the field
//! grammar, the insertion point renderers share, and the duplicate-cue lint.

use culina_core::ast::{Block, Seg, Step};
use culina_core::doneness::{condition, place, Place};
use culina_core::error::ParseError;
use culina_core::fmt::prepare;
use culina_core::grid::{grid, CellKind};
use culina_core::parse::parse;

fn first_step(input: &str) -> Step {
    let doc = parse(input).expect("parse");
    match doc.blocks.into_iter().next() {
        Some(Block::Step(s)) => s,
        other => panic!("expected a step, got {other:?}"),
    }
}

fn cue(input: &str) -> Option<String> {
    condition(&first_step(input)).and_then(|f| f.cue().map(str::to_string))
}

fn warnings(body: &str) -> Vec<String> {
    let src = format!(">> title: T\n>> servings: 1\n\n{body}");
    prepare(&src, None).expect("recipe prepares").2
}

// Worked cases, case for case.

#[test]
fn time_then_condition() {
    let s = first_step(":{rest|12-14 hours|until doubled} _dough.\n");
    assert!(s.action.fields[0].quantity().is_some_and(|q| q.is_time()));
    assert_eq!(s.action.fields[1].cue(), Some("doubled"));
}

#[test]
fn marker_ignores_case() {
    assert_eq!(cue(":{rest|Until cool} _loaf.\n").as_deref(), Some("cool"));
    assert_eq!(cue(":{rest|UNTIL cool} _loaf.\n").as_deref(), Some("cool"));
}

#[test]
fn marker_alone_or_glued_is_a_note() {
    assert_eq!(cue(":{rest|until} _loaf.\n"), None);
    assert_eq!(cue(":{rest|untilcool} _loaf.\n"), None);
    assert_eq!(cue(":{rest|until   } _loaf.\n"), None);
}

#[test]
fn fuzzy_duration_is_a_note() {
    let s = first_step(":{rest|overnight} _dough.\n");
    assert!(condition(&s).is_none());
    assert!(!s.action.fields[0].is_quantity());
}

#[test]
fn conditions_are_on_actions_only() {
    let s = first_step(":mix @{dough|until doubled}.\n");
    let Seg::Tag(t) = &s.head[1] else {
        panic!("expected a tag: {:?}", s.head)
    };
    assert!(!t.fields[0].is_condition());
}

#[test]
fn second_condition_is_an_error() {
    let err = parse(":{rest|until a|until b} _dough.\n").expect_err("two conditions");
    assert!(
        matches!(err, ParseError::SecondCondition { line: 1, .. }),
        "{err:?}"
    );
}

#[test]
fn quantity_after_condition_is_an_error() {
    // A condition is a note for the partition rule.
    let err = parse(":{rest|until doubled|1 hour} _dough.\n").expect_err("quantity after note");
    assert!(
        matches!(err, ParseError::QuantityAfterNote { .. }),
        "{err:?}"
    );
}

#[test]
fn padded_field_keeps_its_cue() {
    assert_eq!(
        cue(":{rest| until doubled } _dough.\n").as_deref(),
        Some("doubled")
    );
}

#[test]
fn formatter_round_trips_a_condition() {
    let src = ">> title: T\n>> servings: 1\n\n:{rest|12-14 hours|until doubled} @dough at room temperature.\n";
    let out = culina_core::fmt::canonicalize(src, None).expect("canonical");
    assert!(out.contains(":{rest|12-14 hours|until doubled} @dough at room temperature."));
}

// The insertion point.

fn place_of(input: &str) -> (Place, Vec<Seg>) {
    let s = first_step(input);
    (place(&s.head), s.head)
}

/// The head text before the insertion point, sigils flattened to their names.
fn lead(input: &str) -> String {
    let (p, head) = place_of(input);
    let mut out = String::new();
    for (i, s) in head.iter().enumerate() {
        if i > p.seg || (i == p.seg && !matches!(s, Seg::Prose(_))) {
            break;
        }
        match s {
            Seg::Prose(t) if i == p.seg => out.push_str(&t[..p.at]),
            Seg::Prose(t) => out.push_str(t),
            Seg::Tag(t) => out.push_str(&t.name),
            Seg::Plus => out.push('+'),
            Seg::Arrow => {}
        }
    }
    out
}

#[test]
fn places_before_the_full_stop() {
    assert_eq!(
        lead(":{rest|until doubled} _dough at room temperature.\n"),
        " dough at room temperature"
    );
}

#[test]
fn commas_in_a_list_do_not_end_the_clause() {
    assert_eq!(
        lead(":{stir|until dissolved} @water, @yeast, @honey in #bowl => _yeast.\n"),
        " water, yeast, honey in bowl "
    );
}

#[test]
fn production_ends_the_clause() {
    let (p, head) = place_of(":{stir|until dissolved} @water in #bowl => _yeast.\n");
    assert!(matches!(head[p.seg], Seg::Arrow));
}

#[test]
fn semicolon_ends_the_clause() {
    assert_eq!(
        lead(":{bake|40-50 min|until edges set} _pie; the center stays loose.\n"),
        " pie"
    );
}

#[test]
fn punctuation_inside_parentheses_does_not_count() {
    assert_eq!(
        lead(":{bake|until golden} _loaf on #stone (or a sheet pan; either works).\n"),
        " loaf on stone (or a sheet pan; either works)"
    );
}

#[test]
fn decimal_point_does_not_count() {
    assert_eq!(
        lead(":{press|until 1.5 cm thick} _dough into a 1.5 cm sheet.\n"),
        " dough into a 1.5 cm sheet"
    );
}

#[test]
fn no_break_places_at_the_end_of_the_head() {
    let (p, head) = place_of(":{rest|until cool} _loaf before slicing\n");
    assert_eq!(p.seg, head.len());
}

#[test]
fn empty_head_places_at_the_end() {
    let (p, head) = place_of(":{cook|2 min|until done}\n");
    assert!(head.is_empty());
    assert_eq!(p, Place { seg: 0, at: 0 });
}

#[test]
fn continuation_lines_do_not_move_the_point() {
    let (p, head) = place_of(":{rest|until cool} _loaf\n  then slice; serve.\n");
    assert_eq!(p.seg, head.len());
}

// The lint.

#[test]
fn cue_said_twice_warns() {
    let w = warnings(":{rest|until doubled} @dough until puffy => _dough.\n:bake _dough.\n");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("line 4") && w[0].contains("twice"), "{w:?}");
}

#[test]
fn capitalized_marker_in_prose_warns() {
    let w = warnings(":{rest|until doubled} @dough Until puffy => _dough.\n:bake _dough.\n");
    assert_eq!(w.len(), 1, "{w:?}");
}

#[test]
fn marker_after_the_cue_point_does_not_warn() {
    // A second clause's "until" belongs to another verb.
    let w = warnings(
        ":{rest|until doubled} @dough; then knead until smooth => _dough.\n:bake _dough.\n",
    );
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn marker_inside_a_word_does_not_warn() {
    let w = warnings(":{rest|until doubled} @dough untilled => _dough.\n:bake _dough.\n");
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn prose_until_without_a_condition_does_not_warn() {
    let w = warnings(":rest @dough until doubled => _dough.\n:bake _dough.\n");
    assert!(w.is_empty(), "{w:?}");
}

// The grid's time fallback.

fn grid_time(body: &str, verb: &str) -> Option<String> {
    let src = format!(">> title: T\n>> servings: 1\n\n{body}");
    let (doc, _, _) = prepare(&src, None).expect("recipe prepares");
    let g = grid(&doc);
    g.rows
        .iter()
        .flatten()
        .find_map(|c| match &c.kind {
            CellKind::Step { ops, .. } => ops.iter().find(|o| o.verb == verb).cloned(),
            _ => None,
        })
        .and_then(|o| o.time)
}

#[test]
fn grid_time_skips_a_condition_but_keeps_a_fuzzy_duration() {
    assert_eq!(
        grid_time(
            ":{rest|until doubled} @dough => _dough.\n:bake _dough.\n",
            "rest"
        ),
        None
    );
    assert_eq!(
        grid_time(
            ":{rest|overnight} @dough => _dough.\n:bake _dough.\n",
            "rest"
        )
        .as_deref(),
        Some("overnight")
    );
    assert_eq!(
        grid_time(
            ":{rest|1 hour|until doubled} @dough => _dough.\n:bake _dough.\n",
            "rest"
        )
        .as_deref(),
        Some("1 hour")
    );
}

// The card: the condition goes back into the sentence.

fn texts(body: &str) -> Vec<String> {
    let src = format!(">> title: T\n>> servings: 1\n\n{body}");
    let (doc, _, _) = prepare(&src, None).expect("recipe prepares");
    culina_core::render::card(&doc)
        .sections
        .iter()
        .flat_map(|(_, s)| s.iter().map(|m| m.text.clone()))
        .collect()
}

#[test]
fn card_puts_the_cue_before_the_full_stop() {
    let t = texts(":{rest|12-14 hours|until at least doubled} @dough at room temperature.\n");
    assert_eq!(
        t[0],
        "rest dough at room temperature (12-14 hours) until at least doubled."
    );
}

#[test]
fn card_puts_the_cue_before_the_production() {
    let t = texts(
        ":{stir|until dissolved} @water, @yeast, @honey in #{medium bowl} => _yeast.\n:mix _yeast.\n",
    );
    assert_eq!(
        t[0],
        "stir water, yeast, honey in medium bowl until dissolved."
    );
}

#[test]
fn card_puts_the_cue_before_a_semicolon() {
    let t = texts(":{bake|40-50 min|until edges set} @pie; the center stays slightly loose.\n");
    assert_eq!(
        t[0],
        "bake pie (40-50 min) until edges set; the center stays slightly loose."
    );
}

#[test]
fn card_puts_the_cue_after_a_tool_state() {
    let t = texts(":{bake|until golden} @loaf in #{oven|400F}.\n");
    assert_eq!(t[0], "bake loaf in oven (400F) until golden.");
}

#[test]
fn card_puts_the_cue_at_the_end_of_a_head_without_a_break() {
    let t = texts(":{rest|until cool} @loaf\n  then slice.\n");
    assert_eq!(t[0], "rest loaf until cool then slice.");
}

#[test]
fn card_puts_the_cue_after_a_bare_verb() {
    let t = texts(":mix @flour => _dough.\n:{cook|2 min|until done}\n");
    assert_eq!(t[1], "cook (2 min) until done");
}

#[test]
fn card_keeps_a_capitalized_cue_as_written() {
    let t = texts(":{rest|Until cool} @loaf.\n");
    assert_eq!(t[0], "rest loaf Until cool.");
}

#[test]
fn card_html_wraps_the_cue_and_jsonld_carries_it() {
    let src = ">> title: T\n>> servings: 1\n\n:{rest|until doubled} @dough.\n";
    let (doc, _, _) = prepare(src, None).expect("recipe prepares");
    let c = culina_core::render::card(&doc);
    let html = culina_core::render::html_fragment(&c);
    assert!(
        html.contains("<span class=\"culina-condition\">until doubled</span>."),
        "{html}"
    );
    let ld = culina_core::render::jsonld(&c);
    assert_eq!(ld["recipeInstructions"][0], "Rest dough until doubled.");
}

// The grid: the cue line.

#[test]
fn grid_shows_the_cue_without_its_marker() {
    let src = ">> title: T\n>> servings: 1\n\n:{rest|1 hour|until doubled} @dough => _dough.\n:bake _dough.\n";
    let (doc, _, _) = prepare(src, None).expect("recipe prepares");
    let g = grid(&doc);
    let op = g
        .rows
        .iter()
        .flatten()
        .find_map(|c| match &c.kind {
            CellKind::Step { ops, .. } => ops.iter().find(|o| o.verb == "rest").cloned(),
            _ => None,
        })
        .expect("rest op");
    assert_eq!(op.cue.as_deref(), Some("doubled"));
    assert!(op.prose.contains("until doubled"), "{}", op.prose);
    let html = culina_core::grid::html_grid(&g);
    assert!(
        html.contains("<br><span class=\"culina-grid-cue\">doubled</span>"),
        "{html}"
    );
}

#[test]
fn grid_without_a_condition_has_no_cue() {
    let src = ">> title: T\n>> servings: 1\n\n:{rest|overnight} @dough => _dough.\n:bake _dough.\n";
    let (doc, _, _) = prepare(src, None).expect("recipe prepares");
    let html = culina_core::grid::html_grid(&grid(&doc));
    assert!(!html.contains("culina-grid-cue"), "{html}");
}

#[test]
fn grid_footer_keeps_the_cue() {
    let src = ">> title: T\n>> servings: 1\n\n:mix @flour => _loaf.\n:{rest|until cool} _loaf; then slice.\n:serve _loaf.\n";
    let (doc, _, _) = prepare(src, None).expect("recipe prepares");
    assert_eq!(grid(&doc).footer, vec!["rest until cool", "serve"]);
}
