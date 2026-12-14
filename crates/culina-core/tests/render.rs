//! Renderer conformance: the fixtures project into cards with stable
//! classes, aggregated ingredients, authored step prose, and the promised
//! schema.org JSON-LD. Step prose carries refs with `data-amounts` and
//! `data-state` — the hooks CSS experiments hang from.

use culina_core::fmt::prepare;
use culina_core::render::{card, html_fragment, jsonld, RefKind};

const CROISSANT: &str = include_str!("fixtures/croissant.culina");
const CURRY: &str = include_str!("fixtures/red-curry.culina");

fn fragment(src: &str) -> String {
    let (doc, _, _) = prepare(src, None).expect("fixtures prepare");
    html_fragment(&card(&doc))
}

#[test]
fn fixture_cards_render() {
    let (doc, _, _) = prepare(CROISSANT, None).unwrap();
    let model = card(&doc);
    let html = html_fragment(&model);

    assert!(html.contains("culina-recipe"), "stable class: {html}");
    assert!(html.contains("culina-title\">Croissants"), "{html}");
    assert!(html.contains("culina-serves\">Serves 12"), "{html}");
    assert!(html.contains("culina-ingredient"), "{html}");
    assert!(html.contains("culina-ing-name\">flour"), "{html}");
    assert!(html.contains("culina-ing-amounts\">500 g"), "{html}");
    assert!(html.contains("culina-section\">Lamination"), "{html}");

    // Plain step prose: verb + tags as names. The production clause is
    // data, not prose — a traditional card never reads "→ base".
    let step = &model.sections[2].1[0];
    assert!(
        step.text.contains("roll dough into an 8x16 in rectangle"),
        "{:?}",
        step.text
    );
    assert!(
        step.text.ends_with("rectangle."),
        "punctuation closes the sentence: {:?}",
        step.text
    );
    assert_eq!(step.produces, vec!["sheet".to_string()]);
    assert!(
        html.contains("data-produces=\"sheet\""),
        "produces ride the li: {html}"
    );
    assert!(!html.contains("→ sheet"), "no arrow in step prose: {html}");

    // The HTML target wraps refs in spans with values as data attributes.
    assert!(
        html.contains("data-amounts=\"500 g\""),
        "ingredient amounts ride the span: {html}"
    );
    assert!(
        html.contains("culina-ref-thread\">dough<"),
        "thread refs classed: {html}"
    );

    let (doc, _, _) = prepare(CURRY, None).unwrap();
    let model = card(&doc);
    let html = html_fragment(&model);
    assert!(html.contains("culina-title\">Red curry"), "{html}");
    assert!(html.contains("also known as"), "aka row: {html}");
    assert!(
        html.contains("culina-optional"),
        "makrut leaves optional: {html}"
    );
    assert!(
        html.contains("or sweet basil"),
        "alternatives join notes: {html}"
    );
    assert!(
        html.contains("data-state=\"medium heat\""),
        "tool state rides the span: {html}"
    );
}

#[test]
fn refs_carry_their_values() {
    let (doc, _, _) = prepare(CROISSANT, None).unwrap();
    let model = card(&doc);
    // The mix step's flour ref: ingredient kind, 500 g value.
    let mix = &model.sections[0].1[0];
    let flour = mix
        .segments
        .iter()
        .find_map(|s| match s {
            culina_core::render::SegModel::Ref {
                kind: RefKind::Ingredient,
                name,
                values,
            } if name == "flour" => Some(values.clone()),
            _ => None,
        })
        .expect("flour ref in the mix step");
    assert_eq!(flour, vec!["500 g".to_string()]);
}

#[test]
fn jsonld_is_schema_recipe() {
    let (doc, _, _) = prepare(CURRY, None).unwrap();
    let v = jsonld(&card(&doc));
    let s = serde_json::to_string(&v).unwrap();
    assert!(s.contains("schema.org"), "{s}");
    assert!(s.contains("Recipe"), "{s}");
    assert!(s.contains("recipeIngredient"), "{s}");
    assert!(s.contains("recipeInstructions"), "{s}");
    assert!(s.contains("recipeYield"), "serves maps to yield: {s}");
    assert!(s.contains("recipeCuisine"), "cuisine maps: {s}");
    assert!(s.contains("alternateName"), "aka maps: {s}");
    // The curry has no authored date; JSON-LD must not invent one.
    assert!(!s.contains("datePublished"), "{s}");
    // Instructions are clean prose — the production clause never leaks.
    assert!(!s.contains("→"), "no arrows in recipeInstructions: {s}");
}

#[test]
fn steps_carry_their_durations() {
    let html = fragment(">> title: T\n>> servings: 1\n\n:mix @{dough|1 cup} => _dough.\n:{bake|10 min} _dough until golden.\n");
    assert!(
        html.contains("data-duration=\"10 min\""),
        "cook-mode hook: {html}"
    );
    // A fuzzy duration has no number — no hook, no invented timer.
    let html =
        fragment(">> title: T\n>> servings: 1\n\n:mix @{flour|1 cup} => _dough.\n:{rest|overnight} _dough.\n");
    assert!(!html.contains("data-duration"), "{html}");
}

#[test]
fn production_clause_is_data_not_prose() {
    // A continuation after a production: the period closes the sentence,
    // then the continuation follows with a space.
    let (doc, _, _) = prepare(CURRY, None).unwrap();
    let model = card(&doc);
    let toss = &model.sections[0].1[0];
    assert!(
        toss.text
            .ends_with("fish sauce (1 tbsp). (start this before the paste; it needs 15 min)"),
        "period + continuation: {:?}",
        toss.text
    );
    assert_eq!(toss.produces, vec!["chicken".to_string()]);
}

#[test]
fn cuisine_rides_the_article_for_print_targets() {
    let html = fragment(CURRY);
    assert!(
        html.contains("data-cuisine=\"Thai\""),
        "the color-coded-tab hook: {html}"
    );
    let html = fragment(">> title: Plain\n>> servings: 1\n\n:mix => _dough.\n");
    assert!(
        !html.contains("data-cuisine"),
        "absent when no cuisine: {html}"
    );
}

#[test]
fn authored_prose_is_escaped() {
    let html =
        fragment(">> title: <script>alert(1)</script>\n>> servings: 2\n\n:mix @{flour|1 cup} & @{water|1 cup} well.\n");
    let amp = char::from_u32(0x26).unwrap();
    let lt = format!("{amp}lt;");
    let gt = format!("{amp}gt;");
    let amp_entity = format!("{amp}amp;");
    assert!(
        html.contains(&format!("{lt}script{gt}alert(1){lt}/script{gt}")),
        "script tag escaped: {html}"
    );
    assert!(html.contains(&amp_entity), "ampersand escaped: {html}");
    assert!(!html.contains("<script>alert"), "no raw script tag: {html}");
}

// --- Notes (design.md, key semantics) ---

#[test]
fn notes_render_after_the_method() {
    let html = fragment(
        ">> title: T\n>> servings: 1\n>> note: Make a day ahead; the braise deepens overnight.\n>> note: Save the bone & the oil\n\n:mix @{flour|1 cup} => _dough.\n",
    );
    assert!(html.contains("<aside class=\"culina-notes\">"), "{html}");
    assert!(
        html.contains(
            "<p class=\"culina-note\">Make a day ahead; the braise deepens overnight.</p>"
        ),
        "one paragraph per note line: {html}"
    );
    // Note prose escapes like all authored prose.
    let amp = char::from_u32(0x26).unwrap();
    assert!(
        html.contains(&format!(
            "<p class=\"culina-note\">Save the bone {amp}amp; the oil</p>"
        )),
        "ampersand escaped: {html}"
    );
    // The aside trails the method div.
    let method = html.find("culina-method").expect("method div");
    let notes = html.find("culina-notes").expect("notes aside");
    assert!(method < notes, "notes after the method: {html}");
    // Notes are body content, not a meta row.
    assert!(
        !html.contains("<dt class=\"culina-meta-key\">note</dt>"),
        "notes never ride the meta dl: {html}"
    );
    // No authored notes, no aside.
    let bare = fragment(">> title: T\n>> servings: 1\n\n:mix => _dough.\n");
    assert!(!bare.contains("culina-notes"), "{bare}");
}

#[test]
fn note_commas_are_content() {
    // Prose never splits — "A, B, C" is one note, not three.
    let (doc, _, _) = prepare(
        ">> title: T\n>> servings: 1\n>> note: A, B, C\n\n:mix => _dough.\n",
        None,
    )
    .unwrap();
    let model = card(&doc);
    assert_eq!(model.notes, vec!["A, B, C".to_string()]);
}

#[test]
fn notes_stay_out_of_jsonld() {
    // schema.org has no honest slot for notes — the JSON-LD omits them.
    let (doc, _, _) = prepare(
        ">> title: T\n>> servings: 1\n>> note: save the bone\n\n:mix => _dough.\n",
        None,
    )
    .unwrap();
    let s = serde_json::to_string(&jsonld(&card(&doc))).unwrap();
    assert!(!s.contains("save the bone"), "{s}");
}

// --- Meta rows (design.md, `>> source:`) ---

#[test]
fn url_meta_values_render_as_host_links() {
    // Screens show the host as link text; the full address stays in the
    // href so print stylesheets can spell it out.
    let html = fragment(
        ">> title: T\n>> servings: 1\n>> source: https://www.example.com/a/long-source-link?x=1\n>> dish: soup\n\n:mix => _dough.\n",
    );
    assert!(
        html.contains(
            "<dd class=\"culina-meta-value culina-meta-url\"><a href=\"https://www.example.com/a/long-source-link?x=1\">example.com</a></dd>"
        ),
        "url value linked by host: {html}"
    );
    assert!(
        html.contains("<dd class=\"culina-meta-value\">soup</dd>"),
        "plain values stay plain: {html}"
    );
    assert_eq!(html.matches("culina-meta-url").count(), 1, "{html}");
}

#[test]
fn meta_rows_group_each_key_with_its_value() {
    // A wrapper per pair lets stylesheets keep a key beside its value
    // instead of stranding "source:" at the end of a line.
    let html = fragment(">> title: T\n>> servings: 1\n>> dish: soup\n\n:mix => _dough.\n");
    assert!(
        html.contains(
            "<div class=\"culina-meta-item\"><dt class=\"culina-meta-key\">dish</dt><dd class=\"culina-meta-value\">soup</dd></div>"
        ),
        "{html}"
    );
}

#[test]
fn url_host_drops_credentials_port_scheme_and_www() {
    let html = fragment(
        ">> title: T\n>> servings: 1\n>> source: http://user@blog.example.org:8080/p\n\n:mix => _dough.\n",
    );
    assert!(html.contains(">blog.example.org:8080</a>"), "{html}");
}

// --- Images (design.md, key semantics) ---

#[test]
fn first_image_is_the_hero_and_the_rest_trail() {
    let html = fragment(
        ">> title: T\n>> servings: 1\n>> image: photos/top.jpg\n>> image: photos/braise.jpg\n>> note: save the bone\n\n:mix => _dough.\n",
    );
    assert!(
        html.contains("<img class=\"culina-photo\" src=\"photos/top.jpg\""),
        "first image is the hero: {html}"
    );
    assert!(
        html.contains("<img class=\"culina-gallery-item\" src=\"photos/braise.jpg\""),
        "second image rides the gallery: {html}"
    );
    // The gallery trails the notes — words finish as one run, then plates.
    let notes = html.find("culina-notes").expect("notes aside");
    let gallery = html.find("culina-gallery").expect("gallery div");
    assert!(notes < gallery, "gallery after the notes: {html}");
    // The hero never duplicates into the gallery.
    assert_eq!(html.matches("culina-gallery-item").count(), 1, "{html}");
}

#[test]
fn single_image_needs_no_gallery() {
    let html = fragment(">> title: T\n>> servings: 1\n>> image: a.jpg\n\n:mix => _dough.\n");
    assert!(
        html.contains("class=\"culina-photo\" src=\"a.jpg\" alt=\"T\" loading=\"eager\""),
        "hero loads eager — it is the largest contentful paint: {html}"
    );
    assert!(
        !html.contains("culina-gallery"),
        "no gallery div for one image: {html}"
    );
}

#[test]
fn image_jsonld_is_a_string_for_one_and_an_array_for_more() {
    let (doc, _, _) = prepare(
        ">> title: T\n>> servings: 1\n>> image: a.jpg\n\n:mix => _dough.\n",
        None,
    )
    .unwrap();
    assert_eq!(jsonld(&card(&doc))["image"], serde_json::json!("a.jpg"));

    let (doc, _, _) = prepare(
        ">> title: T\n>> servings: 1\n>> image: a.jpg\n>> image: b.jpg\n\n:mix => _dough.\n",
        None,
    )
    .unwrap();
    assert_eq!(
        jsonld(&card(&doc))["image"],
        serde_json::json!(["a.jpg", "b.jpg"])
    );
}

// --- Ingredient aggregation (design.md, Quantities and units) ---

#[test]
fn repeated_ingredients_show_a_total_with_the_breakdown_behind_it() {
    let html = fragment(
        ">> title: T\n>> servings: 1\n\n:mix @{water|2 1/2 cups|600 g}, @{salt|1 tsp} => _a.\n:pour @{water|1/3 cup|80 g} into _a.\n",
    );
    assert!(
        html.contains(
            "<span class=\"culina-ing-amounts\">2 3/4 cups + 1 tbsp + 1 tsp, 680 g</span>"
        ),
        "total leads: {html}"
    );
    assert!(
        html.contains(
            "<span class=\"culina-ing-breakdown\">2 1/2 cups (600 g) + 1/3 cup (80 g)</span>"
        ),
        "breakdown follows: {html}"
    );
    // One measured use reads as written, with no breakdown.
    assert!(
        html.contains("<span class=\"culina-ing-amounts\">1 tsp</span>"),
        "{html}"
    );
    assert_eq!(html.matches("culina-ing-breakdown").count(), 1, "{html}");
}

#[test]
fn steps_mark_the_portions_of_a_summed_ingredient() {
    // The list line shows the total, so each step's own amount is what the
    // cook needs; sheets show it from `data-amounts` on the marked ref.
    let html = fragment(
        ">> title: T\n>> servings: 1\n\n:mix @{water|2 1/2 cups|600 g}, @{salt|1 tsp} => _a.\n:pour @{water|1/3 cup|80 g} into _a.\n",
    );
    assert!(
        html.contains(
            "<span class=\"culina-ref culina-ref-ingredient culina-ref-summed\" data-amounts=\"2 1/2 cups, 600 g\">water</span>"
        ),
        "first portion: {html}"
    );
    assert!(
        html.contains(
            "<span class=\"culina-ref culina-ref-ingredient culina-ref-summed\" data-amounts=\"1/3 cup, 80 g\">water</span>"
        ),
        "second portion: {html}"
    );
    assert!(
        html.contains(
            "<span class=\"culina-ref culina-ref-ingredient\" data-amounts=\"1 tsp\">salt</span>"
        ),
        "single use stays bare: {html}"
    );
}

#[test]
fn unsummable_uses_show_the_breakdown_as_the_amount() {
    let html = fragment(
        ">> title: T\n>> servings: 1\n\n:mix @{flour|1 cup} => _a.\n:add @{flour|100 g} to _a.\n",
    );
    assert!(
        html.contains("<span class=\"culina-ing-amounts\">1 cup + 100 g</span>"),
        "{html}"
    );
    assert!(!html.contains("culina-ing-breakdown"), "{html}");
}

// --- Tool state (design.md, Tools): the worked cases, case for case ---

/// One step after a setup that makes every thread the cases consume. The
/// step's plain text, its HTML `<li>`, and its JSON-LD instruction.
fn tool_case(step: &str) -> (String, String, String) {
    let src = format!(
        ">> title: T\n>> servings: 1\n\n:mix @{{flour|1 cup}} => _paste + _dough + _loaf.\n{step}\n"
    );
    let (doc, _, _) = prepare(&src, None).expect("case prepares");
    let model = card(&doc);
    let text = model
        .sections
        .last()
        .unwrap()
        .1
        .last()
        .unwrap()
        .text
        .clone();
    let html = html_fragment(&model);
    let li = html
        .lines()
        .rfind(|l| l.starts_with("<li class=\"culina-step\""))
        .expect("a step li")
        .to_string();
    let json = jsonld(&model)["recipeInstructions"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|v| v.as_str())
        .expect("an instruction")
        .to_string();
    (text, li, json)
}

/// JSON-LD starts each step with a capital; the card keeps the author's case.
fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The state is the same text in every target: plain text, JSON-LD, and
/// the HTML span, which also keeps `data-state`.
fn assert_state_shows(step: &str, prose: &str, tool: &str, state: &str) {
    let (text, li, json) = tool_case(step);
    assert_eq!(text, prose);
    assert_eq!(json, upper_first(prose));
    let span = format!(
        "<span class=\"culina-ref culina-ref-tool\" data-state=\"{state}\">{tool} <span class=\"culina-tool-state\">({state})</span></span>"
    );
    assert!(li.contains(&span), "want {span}\nin {li}");
}

#[test]
fn magnitude_state_shows_in_the_prose() {
    assert_state_shows(
        ":preheat #{oven|400F}.",
        "preheat oven (400F).",
        "oven",
        "400F",
    );
}

#[test]
fn word_state_shows_in_the_prose() {
    assert_state_shows(
        ":fry _paste in #{wok|medium}.",
        "fry paste in wok (medium).",
        "wok",
        "medium",
    );
}

#[test]
fn several_states_join_with_commas() {
    assert_state_shows(
        ":cover #{pot|lid on|low}.",
        "cover pot (lid on, low).",
        "pot",
        "lid on, low",
    );
}

#[test]
fn sizes_show_in_the_prose_though_the_grid_drops_them() {
    assert_state_shows(
        ":spread _dough on #{sheet pan|18x13 in}.",
        "spread dough on sheet pan (18x13 in).",
        "sheet pan",
        "18x13 in",
    );
}

#[test]
fn a_bare_tool_gets_no_parens() {
    let (text, li, json) = tool_case(":slide _loaf into #oven.");
    assert_eq!(text, "slide loaf into oven.");
    assert_eq!(json, "Slide loaf into oven.");
    assert!(
        li.contains("<span class=\"culina-ref culina-ref-tool\">oven</span>"),
        "{li}"
    );
    assert!(!li.contains("culina-tool-state"), "{li}");
}
