//! What own.rs answers keeps its English for the CLI and is drawn in ui.lang where it is told: a binary of its own, as the language is
//! process-wide.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing"
)]

use daneel_i18n::{Lang, Surface, own::OWN, said_for};

const SOURCES: [&str; 2] = [
    include_str!("../src/own.rs"),
    include_str!("../src/menu.rs"),
];

/// The entries whose English is no literal of the sources (with a `{0}` end, its head is): a stale entry would never be found.
fn stale(surface: &Surface, sources: &[&str]) -> Vec<&'static str> {
    surface
        .entries
        .iter()
        .filter(|e| {
            // a {0} entry is the head of a literal; any other is a whole literal, its closing quote included
            let quoted = match e.t.en.strip_suffix("{0}") {
                Some(head) => format!("\"{}", head.replace('"', "\\\"")),
                None => format!("\"{}\"", e.t.en.replace('"', "\\\"")),
            };
            !sources.iter().any(|s| s.contains(&quoted))
        })
        .map(|e| e.id)
        .collect()
}

#[test]
fn every_answer_of_the_table_is_one_of_the_code() {
    assert_eq!(stale(&OWN, &SOURCES), Vec::<&str>::new());
    // it can fail: the same table over code that says none of it
    assert_eq!(stale(&OWN, &["fn x() {}"]).len(), OWN.entries.len());
}

#[test]
fn an_answer_is_drawn_in_spanish_and_its_english_kept() {
    assert_eq!(said_for(&OWN, "that pane is gone"), "that pane is gone");
    daneel_i18n::set(Lang::Es);
    assert_eq!(
        said_for(&OWN, "that pane is gone"),
        daneel_i18n::own::OWN_PANE_GONE.es
    );
    // a text that ends with its value keeps the value
    let seen = said_for(&OWN, "not marked seen: tmux said no");
    assert!(
        seen.ends_with("tmux said no") && seen != "not marked seen: tmux said no",
        "{seen}"
    );
    // what the table does not hold passes as it is
    assert_eq!(said_for(&OWN, "something else"), "something else");
    daneel_i18n::set(Lang::En);
}
