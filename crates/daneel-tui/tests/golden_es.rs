#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
//! The row menu, the help and the command palette in Spanish: each text whole where English is (at their narrowest and widest), and their
//! golden frames. Its own test binary with one test: the language is process-wide. The frames' names are listed in golden.rs
//! (`LANG_FRAMES`).
mod lang;

#[test]
fn the_panel_in_spanish() {
    lang::the_check_finds_a_cut(daneel_i18n::Lang::Es);
    let [row_menu, help, palette] = lang::surfaces(daneel_i18n::Lang::Es);
    // distinct texts the English draws whole in the places looked at (measured: 39, 69 of 110, 26 of 43; the rest need tmux's prefix
    // table or are cut in English too): floors, so that a scene that stopped drawing a surface cannot pass
    assert!(
        row_menu >= 39 && help >= 69 && palette >= 26,
        "{row_menu} {help} {palette}"
    );
}
