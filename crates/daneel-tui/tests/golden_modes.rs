#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
//! No colour and ascii glyphs (board 39), drawn: its own test binary with one test, because both are process-wide. The names are listed in
//! golden.rs (`MODE_FRAMES`), which checks that every file belongs to a test.
#[path = "../../../tests/support/scenes.rs"]
mod scenes;

use daneel_client::panel::from_wire;
use daneel_core::config::{Glyphs, NoColor, ThemeSettings};
use daneel_core::keymap::Keymap;
use daneel_core::theme;
use daneel_lab::{check_golden, frame_text};
use daneel_term::{Cell, Frame};
use daneel_tui::{Own, Panel};

/// What the terminal is told: the cells through the switch point.
fn told(f: &Frame) -> String {
    let rows: Vec<Vec<Cell>> = (0..f.height())
        .map(|y| {
            f.row(y)
                .iter()
                .map(|c| Cell {
                    ch: c.ch,
                    style: daneel_term::plain(c.style),
                })
                .collect()
        })
        .collect();
    frame_text(rows.iter().map(Vec::as_slice))
}

fn panel(f: &mut Panel) -> Frame {
    let s = &scenes::SCENES[1];
    f.news(
        from_wire(&daneel_json::parse(s.answer).expect("JSON")).expect("an answer"),
        0,
    );
    f.render(s.w, s.h)
}

const MAPPED: [char; 7] = ['✗', '✓', '⧗', '◐', '◷', '◆', '▾'];

#[test]
fn no_colour_and_ascii_are_drawn() {
    let new = || {
        Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: Some("host-a".to_owned()),
                home: None,
            },
        )
    };
    let default = panel(&mut new());
    let drawn = frame_text((0..default.height()).map(|y| default.row(y)));
    let text = drawn.split("\n\n").next().expect("text");
    assert!(
        MAPPED.iter().any(|g| text.contains(*g)),
        "the default draws them:\n{text}"
    );

    let mut t = ThemeSettings {
        name: "dark",
        no_color: NoColor::Off,
        glyphs: Glyphs::Ascii,
        contrast: daneel_core::config::Contrast::Warn,
        own: 0,
        colours: theme::DARK,
    };
    daneel_client::install_theme(&t);
    let f = panel(&mut new());
    theme::install(&theme::DARK, "dark", false, false);
    let drawn = frame_text((0..f.height()).map(|y| f.row(y)));
    let text = drawn.split("\n\n").next().expect("text");
    assert!(!text.chars().any(|c| MAPPED.contains(&c)), "{text}");
    assert!(text.contains('x') && text.contains('+'), "{text}");
    check_golden("panel-ascii-64x24", &drawn);

    // NO_COLOR is the caller's to read: `auto` follows what it is given
    t.no_color = NoColor::Auto;
    assert!(t.plain(true) && !t.plain(false));
    t.no_color = NoColor::On;
    t.glyphs = Glyphs::Unicode;
    daneel_client::install_theme(&t);
    let r = daneel_tui::Rename::new("2 web", "web").render(120);
    let drawn = told(&r);
    daneel_client::install_theme(&ThemeSettings {
        no_color: NoColor::Off,
        ..t
    });
    assert!(!drawn.contains('#'), "no colour at all:\n{drawn}");
    assert!(
        drawn.contains("reverse") && drawn.contains("bold"),
        "{drawn}"
    );
    check_golden("rename-nocolour-120", &drawn);
    let coloured = frame_text((0..r.height()).map(|y| r.row(y)));
    assert!(coloured.contains('#'), "the cells keep their colours");
}
