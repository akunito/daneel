#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
//! The row menu in Spanish: whole where English is (each text, at 45 and 64 columns, with its submenus), and its golden frame. Its own test
//! binary with one test: the language is process-wide. The frame's name is listed in golden.rs (`LANG_FRAMES`).
mod lang;

#[test]
fn the_row_menu_in_spanish() {
    let looked = lang::row_menu(daneel_i18n::Lang::Es, "menu-64x24-es");
    // the scene draws most of the menu: a floor, so that a scene that stopped drawing it cannot pass
    assert!(looked > 40, "{looked}");
}
