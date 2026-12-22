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

/// The values the scene gives the slots: its hosts, its tab, the snooze minutes.
const VALUES: [&str; 5] = ["host-a", "host-b", "15", "review the change", "agent"];

/// Every text of the surface in one language, each slot filled with each of VALUES: (id, the values' indexes, the text).
fn forms(l: Lang) -> Vec<(&'static str, [usize; 2], String)> {
    let mut out = Vec::new();
    for e in daneel_i18n::rowmenu::ROWMENU.entries {
        let t = e.t.of(l);
        let slots = daneel_i18n::slots(e.t.en);
        let (a, b) = (
            if slots & 1 != 0 { VALUES.len() } else { 1 },
            if slots & 2 != 0 { VALUES.len() } else { 1 },
        );
        for (x, vx) in VALUES.iter().enumerate().take(a) {
            for (y, vy) in VALUES.iter().enumerate().take(b) {
                out.push((e.id, [x, y], t.replace("{0}", vx).replace("{1}", vy)));
            }
        }
    }
    out
}

/// How often a text is drawn as itself: its matches less those inside a longer text of the table that holds it ("apagado" inside
/// "host-b está apagado", "Export" inside "Export as ▸"; audit).
fn drawn_as_itself(form: &str, frame: &str, all: &[(&str, [usize; 2], String)]) -> usize {
    let inside: usize = all
        .iter()
        .filter(|(_, _, g)| g.len() > form.len() && g.contains(form))
        .map(|(_, _, g)| frame.matches(g.as_str()).count() * g.matches(form).count())
        .sum();
    frame.matches(form).count().saturating_sub(inside)
}

/// Every text of the row menu that English draws whole somewhere is drawn whole in `l` there too, unless marked cut_ok: its slots filled
/// with the scene's values, counted where the place draws it more often than the bare panel (whose own words are not all translated
/// yet). Then its golden frame. Returns how many distinct texts were looked at, for the caller's floor.
pub fn row_menu(l: Lang, golden: &str) -> usize {
    let frames = |l| {
        daneel_i18n::set(l);
        PLACES.map(|(w, h, k)| (plain(&drawn(w, h, k)), plain(&drawn(w, h, &[]))))
    };
    let en = frames(Lang::En);
    let there = frames(l);
    let (en_forms, forms_there) = (forms(Lang::En), forms(l));
    let mut looked = std::collections::HashSet::new();
    let mut cut = Vec::new();
    for ((id, at, form_en), (_, _, form)) in en_forms.iter().zip(&forms_there) {
        let e = daneel_i18n::rowmenu::ROWMENU
            .entries
            .iter()
            .find(|e| e.id == *id)
            .expect("its entry");
        for (i, (f, bare)) in en.iter().enumerate() {
            if drawn_as_itself(form_en, f, &en_forms) <= drawn_as_itself(form_en, bare, &en_forms) {
                continue;
            }
            looked.insert(*id);
            let (g, gbare) = &there[i];
            if drawn_as_itself(form, g, &forms_there) <= drawn_as_itself(form, gbare, &forms_there)
                && !e.cut_ok
            {
                cut.push(format!(
                    "{id} {at:?} at {:?}: {form:?} not whole",
                    PLACES[i]
                ));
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
    looked.len()
}
