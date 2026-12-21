#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
//! The light theme, drawn: its own test binary, with one test, because the theme is process-wide and tests/golden.rs draws DARK in parallel
//! tests of its own. The names are listed in golden.rs (`LIGHT_FRAMES`), which checks that every file belongs to a test.
#[path = "../../../tests/support/scenes.rs"]
mod scenes;

use daneel_client::panel::from_wire;
use daneel_core::theme;
use daneel_lab::{check_golden, frame_text};

/// Back to DARK when the test ends, also by a failed assertion.
struct Light;

impl Light {
    fn on() -> Light {
        theme::install(&theme::LIGHT, "light", false, false);
        Light
    }
}

impl Drop for Light {
    fn drop(&mut self) {
        theme::install(&theme::DARK, "dark", false, false);
    }
}

#[test]
fn the_light_theme_is_drawn_with_the_light_colours() {
    let light = Light::on();
    let uses = daneel_tui::Uses::parse("panel.show 9 1799999000\n");
    let keys = vec![
        ("a".to_owned(), "client.next"),
        ("g".to_owned(), "panel.show"),
    ];
    let mut p =
        daneel_tui::Palette::new(uses, keys, Some("host-a".to_owned()), None, 1_800_000_000);
    let Some(daneel_client::panel::Answer::Hosts(h)) =
        from_wire(&daneel_json::parse(scenes::HOSTS).expect("JSON"))
    else {
        panic!("hosts");
    };
    p.news(&h);
    let f = p.render(120, 30);
    check_golden(
        "palette-light-120x30",
        &frame_text((0..f.height()).map(|y| f.row(y))),
    );
    // the extras too: the selected text of a line editor is on `selection`
    let r = daneel_tui::Rename::new("2 web", "web");
    let f = r.render(120);
    let drawn = frame_text((0..f.height()).map(|y| f.row(y)));
    assert!(
        drawn.contains(&format!("{:06x}", theme::LIGHT_EXTRAS.selection)),
        "{drawn}"
    );
    check_golden("rename-light-120", &drawn);
    drop(light);
    let f = daneel_tui::Rename::new("2 web", "web").render(120);
    assert!(
        frame_text((0..f.height()).map(|y| f.row(y)))
            .contains(&format!("{:06x}", theme::DARK_EXTRAS.selection))
    );
}
