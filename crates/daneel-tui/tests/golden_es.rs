#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
//! The row menu, the help, the command palette, the action summaries, the first-run setup and the new session dialog in Spanish: each text whole where English is (at their narrowest and widest), and their
//! golden frames. Its own test binary with one test: the language is process-wide. The frames' names are listed in golden.rs
//! (`LANG_FRAMES`).
mod lang;

#[test]
fn the_panel_in_spanish() {
    lang::the_check_finds_a_cut(daneel_i18n::Lang::Es);
    lang::the_palette_keeps_its_way_out(daneel_i18n::Lang::Es);
    lang::surfaces(daneel_i18n::Lang::Es);
}
