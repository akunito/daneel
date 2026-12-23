//! The desktop notification's buttons in Spanish, their actions as they are: a test binary of its own, as the language is process-wide.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing"
)]

use daneel_i18n::Lang;
use daneel_infra::notify::buttons;

#[test]
fn the_buttons_are_drawn_in_spanish_and_answer_as_before() {
    assert_eq!(
        buttons(false, 30, true),
        [
            "-A",
            "default=Open",
            "-A",
            "open=Open",
            "-A",
            "snooze=Snooze 30 m"
        ]
    );
    daneel_i18n::set(Lang::Es);
    assert_eq!(
        buttons(false, 30, true),
        [
            "-A",
            "default=Abrir",
            "-A",
            "open=Abrir",
            "-A",
            "snooze=Posponer 30 min"
        ]
    );
    assert_eq!(
        buttons(true, 30, false),
        [
            "-A",
            "default=Ir al siguiente",
            "-A",
            "next=Ir al siguiente",
            "-A",
            "panel=Abrir el tablero"
        ]
    );
}

/// notify-send splits a button at its first `=` (id=label): no label of any language may hold one, nor a title or line that a button
/// reuses.
#[test]
fn no_notification_text_holds_an_equals_sign() {
    for e in daneel_i18n::notify::NOTIFY.entries {
        for l in Lang::ALL {
            assert!(!e.t.of(l).contains('='), "{} {l:?}: {}", e.id, e.t.of(l));
        }
    }
}
