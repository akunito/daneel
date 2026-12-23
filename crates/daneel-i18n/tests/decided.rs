//! A process has decided its language once something set it: own::tell decides only where nothing has (the service and the popups keep
//! theirs). Its own binary: the language is process-wide.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing"
)]

#[test]
fn a_set_language_is_decided() {
    assert!(!daneel_i18n::decided());
    assert_eq!(daneel_i18n::now(), daneel_i18n::Lang::En);
    daneel_i18n::set(daneel_i18n::Lang::Es);
    assert!(daneel_i18n::decided());
    // English set on purpose is a decision too
    daneel_i18n::set(daneel_i18n::Lang::En);
    assert!(daneel_i18n::decided());
}
