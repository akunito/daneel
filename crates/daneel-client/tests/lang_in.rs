//! A popup whose configuration may not load takes its language from the folder: a binary of its own, as the language is process-wide.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing"
)]

use daneel_i18n::Lang;
use daneel_lab::LabRoot;

#[test]
fn a_popup_takes_ui_lang_from_its_folder_and_the_locale_without_one() {
    let root = LabRoot::new("lang-in");
    let dir = root.path().join("config");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(dir.join("config.toml"), "[ui]\nlang = \"es\"\n").expect("write");
    assert_eq!(daneel_client::lang::install_in(&dir), Lang::Es);
    assert_eq!(daneel_i18n::now(), Lang::Es);
    // a folder whose configuration does not load: the locale, English with no reviewed language (the lab's is C)
    std::fs::write(dir.join("config.toml"), "[ui\n").expect("write");
    assert_eq!(daneel_client::lang::install_in(&dir), Lang::En);
    assert_eq!(daneel_i18n::now(), Lang::En);
}
