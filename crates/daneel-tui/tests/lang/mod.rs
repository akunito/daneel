//! A language's own drawing, for golden_es.rs and golden_pl.rs: each is a test binary of its own with one test, as the language is
//! process-wide (daneel_i18n::set) and golden.rs draws English in parallel tests.

use daneel_client::panel::from_wire;
use daneel_core::keymap::Keymap;
use daneel_i18n::Lang;
use daneel_lab::{check_golden, frame_text};
use daneel_term::Key;
use daneel_tui::{Own, Panel};

#[path = "../../../../tests/support/scenes.rs"]
mod scenes;

fn key(name: &str) -> Key {
    match name {
        "Down" => Key::Down,
        n => Key::Char(n.chars().next().expect("a character")),
    }
}

/// The panel of scenes::PANES after those keys, as golden.rs draws a scene.
fn drawn(w: usize, h: usize, keys: &[&str]) -> daneel_term::Frame {
    let mut p = Panel::new(
        Keymap::preset("default").expect("there is one"),
        Own {
            name: Some("host-a".to_owned()),
            home: None,
        },
    );
    let answer = scenes::SCENES
        .iter()
        .find(|s| s.name == "menu-64x24")
        .expect("the row menu's scene")
        .answer;
    p.news(
        from_wire(&daneel_json::parse(answer).expect("JSON")).expect("an answer"),
        0,
    );
    p.export_dir("~/exports".to_owned());
    p.render(w, h);
    for k in keys {
        p.key(key(k));
        p.render(w, h);
    }
    p.render(w, h)
}

fn plain(f: &daneel_term::Frame) -> String {
    (0..f.height())
        .map(|y| {
            f.row(y)
                .iter()
                .filter(|c| c.ch != '\0')
                .map(|c| c.ch)
                .collect::<String>()
                + "\n"
        })
        .collect()
}

/// Where the row menu is drawn narrowest and widest, with each of its submenus: the menu (.), Export (e), Host (@), and the row menu
/// of the second row (another state, other reasons).
const PLACES: [(usize, usize, &[&str]); 8] = [
    (45, 24, &["."]),
    (45, 24, &["e"]),
    (45, 24, &["@"]),
    (45, 24, &["Down", "."]),
    (64, 24, &["."]),
    (64, 24, &["e"]),
    (64, 24, &["@"]),
    (64, 24, &["Down", "."]),
];

/// Every text of the row menu that English draws whole somewhere is drawn whole in `l` there too, unless marked cut_ok; a text with a
/// slot is looked for by its words before the first slot. Then its golden frame. Returns how many texts were looked at, for the caller's
/// floor.
pub fn row_menu(l: Lang, golden: &str) -> usize {
    // each place with the bare panel at its size: a text counts where the place draws it more often than the panel alone (the panel's
    // own words are not all translated yet, and "online" is one of them)
    let frames = |l| {
        daneel_i18n::set(l);
        PLACES.map(|(w, h, k)| (plain(&drawn(w, h, k)), plain(&drawn(w, h, &[]))))
    };
    let en = frames(Lang::En);
    let there = frames(l);
    let words = |s: &'static str| s.split('{').next().unwrap_or(s).trim();
    let mut looked = 0;
    let mut cut = Vec::new();
    for e in daneel_i18n::rowmenu::ROWMENU.entries {
        let (want_en, want) = (words(e.t.en), words(e.t.of(l)));
        if want_en.is_empty() || want.is_empty() {
            continue;
        }
        for (i, (f, bare)) in en.iter().enumerate() {
            if f.matches(want_en).count() > bare.matches(want_en).count() {
                looked += 1;
                let (g, gbare) = &there[i];
                if g.matches(want).count() <= gbare.matches(want).count() && !e.cut_ok {
                    cut.push(format!("{} at {:?}: {want:?} not whole", e.id, PLACES[i]));
                }
            }
        }
    }
    assert!(
        cut.is_empty(),
        "cut in {} where English is whole:\n{}\n{}",
        l.code(),
        cut.join("\n"),
        there
            .iter()
            .map(|t| t.0.as_str())
            .collect::<Vec<_>>()
            .join("\n---\n")
    );
    let f = drawn(64, 24, &["."]);
    check_golden(golden, &frame_text((0..f.height()).map(|y| f.row(y))));
    daneel_i18n::set(Lang::En);
    looked
}
