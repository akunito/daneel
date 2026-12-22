//! A language's own drawing, for golden_es.rs and golden_pl.rs: each is a test binary of its own with one test, as the language is
//! process-wide (daneel_i18n::set) and golden.rs draws English in parallel tests.

use daneel_client::panel::from_wire;
use daneel_core::keymap::Keymap;
use daneel_i18n::{Lang, Surface};
use daneel_lab::{check_golden, frame_text};
use daneel_term::{Frame, Key};
use daneel_tui::{Own, Panel};

#[path = "../../../../tests/support/scenes.rs"]
mod scenes;

fn key(name: &str) -> Key {
    match name {
        "Down" => Key::Down,
        n => Key::Char(n.chars().next().expect("a character")),
    }
}

/// The panel of the row menu's scene after those keys, as golden.rs draws a scene.
fn panel(w: usize, h: usize, keys: &[&str]) -> Frame {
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

/// The palette with scenes::HOSTS, as golden_light.rs draws it, after typing `typed`.
fn palette(w: usize, h: usize, typed: &str) -> Frame {
    let uses = daneel_tui::Uses::parse("panel.show 9 1799999000\n");
    let keys = vec![
        ("a".to_owned(), "client.next"),
        ("g".to_owned(), "panel.show"),
    ];
    let mut p =
        daneel_tui::Palette::new(uses, keys, Some("host-a".to_owned()), None, 1_800_000_000);
    let Some(daneel_client::panel::Answer::Hosts(hosts)) =
        from_wire(&daneel_json::parse(scenes::HOSTS).expect("JSON"))
    else {
        panic!("hosts");
    };
    p.news(&hosts);
    for c in typed.chars() {
        p.key(Key::Char(c));
    }
    p.render(w, h)
}

fn plain(f: &Frame) -> String {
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

/// Where each surface is drawn, narrowest and widest: (width, height, keys or typed text).
const ROW_MENU: [(usize, usize, &[&str]); 8] = [
    // the menu (.), Export (e), Host (@), and the second row's menu (another state, other reasons)
    (45, 24, &["."]),
    (45, 24, &["e"]),
    (45, 24, &["@"]),
    (45, 24, &["Down", "."]),
    (64, 24, &["."]),
    (64, 24, &["e"]),
    (64, 24, &["@"]),
    (64, 24, &["Down", "."]),
];
const HELP: [(usize, usize, &[&str]); 3] = [(45, 24, &["?"]), (64, 30, &["?"]), (120, 40, &["?"])];
const PALETTE: [(usize, usize, &str); 5] = [
    (45, 20, ""),
    (64, 24, ""),
    (120, 30, ""),
    (64, 24, "zzqq"),
    (120, 30, "zzqq"),
];

/// The values the scenes give the slots: their hosts, a tab, the snooze minutes, the keys preset, counts.
const VALUES: [&str; 12] = [
    "host-a",
    "host-b",
    "15",
    "review the change",
    "agent",
    "default",
    "0",
    "1",
    "2",
    "3",
    "4",
    "6",
];
/// The counts a plural is drawn with.
const COUNTS: [u64; 6] = [0, 1, 2, 3, 4, 6];

type Form = (&'static str, usize, String);

/// Every text of the surface in one language, each slot filled with each of VALUES (a plural at each of COUNTS): (id, which filling,
/// the text).
fn forms(s: &Surface, l: Lang) -> Vec<Form> {
    let mut out = Vec::new();
    for e in s.entries {
        let t = e.t.of(l);
        let slots = daneel_i18n::slots(e.t.en);
        let n = |bit| if slots & bit != 0 { VALUES.len() } else { 1 };
        let (a, b, c) = (n(1), n(2), n(4));
        for (x, vx) in VALUES.iter().enumerate().take(a) {
            for (y, vy) in VALUES.iter().enumerate().take(b) {
                for (z, vz) in VALUES.iter().enumerate().take(c) {
                    let at = (x * VALUES.len() + y) * VALUES.len() + z;
                    let text = t.replace("{0}", vx).replace("{1}", vy).replace("{2}", vz);
                    out.push((e.id, at, text));
                }
            }
        }
    }
    for p in s.plurals {
        for (i, n) in COUNTS.iter().enumerate() {
            out.push((p.id, i, p.p.of(l, *n).replace("{0}", &n.to_string())));
        }
    }
    out
}

/// The scenes' own words, which hold short texts of the table: the English "host" is in every "host-a".
const DATA: [&str; 5] = ["host-a", "host-b", "host-c", "host-d", "host-e"];

/// How often a text is drawn as itself: its matches less those inside a longer text of the table or of the scene that holds it
/// ("apagado" inside "host-b está apagado", "Export" inside "Export as ▸"; audit; "host" inside "host-a").
fn drawn_as_itself(form: &str, frame: &str, all: &[Form]) -> usize {
    let longer = all
        .iter()
        .map(|(_, _, g)| g.as_str())
        .chain(DATA)
        .filter(|g| g.len() > form.len() && g.contains(form));
    let inside: usize = longer
        .map(|g| frame.matches(g).count() * g.matches(form).count())
        .sum();
    frame.matches(form).count().saturating_sub(inside)
}

/// A place: its frame, its bare frame (the panel alone, whose own words are not all translated yet), what it is.
type Place = (String, String, String);

/// Every text of `s` that English draws whole somewhere is drawn whole in `l` there too, unless marked cut_ok: counted where the place
/// draws it more often than its bare frame. `frames` draws every place in the language set. Returns how many distinct texts were looked
/// at, for the caller's floor.
fn whole(l: Lang, s: &Surface, frames: &dyn Fn() -> Vec<Place>) -> usize {
    daneel_i18n::set(Lang::En);
    let en = frames();
    daneel_i18n::set(l);
    let there = frames();
    daneel_i18n::set(Lang::En);
    let (looked, cut) = cuts(l, s, &en, &there);
    assert!(
        cut.is_empty(),
        "{}: cut in {} where English is whole:\n{}\n{}",
        s.name,
        l.code(),
        cut.join("\n"),
        there
            .iter()
            .map(|t| t.0.as_str())
            .collect::<Vec<_>>()
            .join("\n---\n")
    );
    looked
}

/// Of `whole`: the distinct texts looked at, and each cut found.
fn cuts(l: Lang, s: &Surface, en: &[Place], there: &[Place]) -> (usize, Vec<String>) {
    let (en_forms, forms_there) = (forms(s, Lang::En), forms(s, l));
    let cut_ok = |id: &str| s.entries.iter().any(|e| e.id == id && e.cut_ok);
    let mut looked = std::collections::HashSet::new();
    let mut cut = Vec::new();
    for ((id, at, form_en), (_, _, form)) in en_forms.iter().zip(&forms_there) {
        for ((f, bare, place), (g, gbare, _)) in en.iter().zip(there) {
            if drawn_as_itself(form_en, f, &en_forms) <= drawn_as_itself(form_en, bare, &en_forms) {
                continue;
            }
            looked.insert(*id);
            if drawn_as_itself(form, g, &forms_there) <= drawn_as_itself(form, gbare, &forms_there)
                && !cut_ok(id)
            {
                cut.push(format!("{id} #{at} at {place}: {form:?} not whole"));
            }
        }
    }
    (looked.len(), cut)
}

/// The negative of `whole`: a text English draws whole and `l` draws cut is found, the whole one is not, and neither is a cut one
/// marked cut_ok (the help's legend).
pub fn the_check_finds_a_cut(l: Lang) {
    let place = |t: &str| (format!(" {t} \n"), String::new(), "made".to_owned());
    let (help, peek, ok) = (
        &daneel_i18n::help::HELP,
        &daneel_i18n::rowmenu::PEEK,
        &daneel_i18n::help::LEGEND_PERSON_MUST_FIX,
    );
    let en = [place(peek.en)];
    let cut = |t: &str| format!("{}…", t.chars().take(3).collect::<String>());
    let found = cuts(
        l,
        &daneel_i18n::rowmenu::ROWMENU,
        &en,
        &[place(&cut(peek.of(l)))],
    )
    .1;
    assert!(found.iter().any(|c| c.starts_with("PEEK ")), "{found:?}");
    let found = cuts(l, &daneel_i18n::rowmenu::ROWMENU, &en, &[place(peek.of(l))]).1;
    assert!(found.is_empty(), "{found:?}");
    let found = cuts(l, help, &[place(ok.en)], &[place(&cut(ok.of(l)))]).1;
    assert!(found.is_empty(), "{found:?}");
}

fn panel_places(places: &[(usize, usize, &[&str])]) -> Vec<Place> {
    places
        .iter()
        .map(|(w, h, k)| {
            (
                plain(&panel(*w, *h, k)),
                plain(&panel(*w, *h, &[])),
                format!("{w}x{h} {k:?}"),
            )
        })
        .collect()
}

/// The row menu, the help and the palette in `l`: each whole where English is, and each its golden frame (`NAME-<code>`). Returns the
/// distinct texts looked at per surface, for the caller's floors.
pub fn surfaces(l: Lang) -> [usize; 3] {
    let row_menu = whole(l, &daneel_i18n::rowmenu::ROWMENU, &|| {
        panel_places(&ROW_MENU)
    });
    let help = whole(l, &daneel_i18n::help::HELP, &|| panel_places(&HELP));
    let in_palette = whole(l, &daneel_i18n::palette::PALETTE, &|| {
        PALETTE
            .iter()
            .map(|(w, h, typed)| {
                (
                    plain(&palette(*w, *h, typed)),
                    String::new(),
                    format!("palette {w}x{h} {typed:?}"),
                )
            })
            .collect()
    });
    daneel_i18n::set(l);
    let golden = |name: &str, f: Frame| {
        check_golden(
            &format!("{name}-{}", l.code()),
            &frame_text((0..f.height()).map(|y| f.row(y))),
        );
    };
    golden("menu-64x24", panel(64, 24, &["."]));
    golden("help-64x30", panel(64, 30, &["?"]));
    golden("palette-64x24", palette(64, 24, ""));
    daneel_i18n::set(Lang::En);
    [row_menu, help, in_palette]
}
