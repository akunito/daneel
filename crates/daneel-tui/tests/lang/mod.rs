//! A language's own drawing, for golden_es.rs and golden_pl.rs: each is a test binary of its own with one test, as the language is
//! process-wide (daneel_i18n::set) and golden.rs draws English in parallel tests.

use daneel_client::panel::from_wire;
use daneel_core::keymap::Keymap;
use daneel_i18n::{Lang, Surface};
use daneel_lab::{check_golden, frame_text};
use daneel_term::{Frame, Key};
use daneel_tui::{Own, Panel};
use std::cell::RefCell;
use std::collections::HashSet;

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
    let mut p = scene();
    p.render(w, h);
    for k in keys {
        p.key(key(k));
        p.render(w, h);
    }
    p.render(w, h)
}

/// The row menu's scene, as golden.rs loads it.
fn scene() -> Panel {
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
    p
}

/// The panel's messages, each said in the footer of the row menu's scene at every width (a message can be cut at one width only), its
/// slot filled with a host of the scene; and the screen of a configuration that does not load, for both popups, with S and without.
/// OWN_HERE is the banner's, looked at with the panel's own words.
fn message_places(s: &Surface, with_settings: bool) -> Vec<Place> {
    let mut v = Vec::new();
    for w in 24..=120 {
        // a fresh panel each width: its bare frame says nothing (one panel kept the last width's last message in its bare frame, so that
        // message was never looked at: NOTHING_TO_UNDO, found by unseen)
        let mut p = scene();
        let bare = plain(&p.render(w, 24));
        for e in s
            .entries
            .iter()
            .filter(|e| !e.id.starts_with("UNLOADED_") && e.id != "OWN_HERE")
        {
            p.say(e.t.get().replace("{0}", "host-b"));
            v.push((
                plain(&p.render(w, 24)),
                bare.clone(),
                format!("panel {w}x24 saying {}", e.id),
            ));
        }
    }
    let err = daneel_core::Error::new(
        daneel_core::Code::Unknown,
        "a/b/config.toml:3: bogus: unknown key",
    );
    for what in ["panel", "palette"] {
        for settings in [false, with_settings] {
            for w in 24..=120 {
                let f = daneel_tui::unloaded::frame(what, &err, settings, (w, 12));
                v.push((
                    plain(&f),
                    String::new(),
                    format!("unloaded {what} {w}x12 settings {settings}"),
                ));
            }
        }
    }
    v
}

/// The first-run setup at each of its steps, with every line a step can draw: the name's sources, the names left out and why, files
/// not read, a check that answered and one that failed, the plan of both kinds, and the footers of an error and of a check running.
fn setup_states() -> Vec<(String, daneel_tui::Setup)> {
    use daneel_i18n::setup as t;
    use daneel_tui::{Checked, Offered, Plan, Setup};
    let offered = |on: bool| {
        vec![
            Offered {
                name: "host-a".into(),
                ssh: "host-a".into(),
                on,
            },
            Offered {
                name: "host-b".into(),
                ssh: "host-b".into(),
                on: false,
            },
        ]
    };
    let at = |step: usize, on: bool, from: &'static str| {
        let mut s = Setup::new("host-a".into(), from, offered(on), &["default", "vim"]);
        s.step = step;
        s
    };
    let mut v = Vec::new();
    for from in [
        "as configured",
        "from the hostname",
        "r gives it one",
        "typed",
    ] {
        v.push((format!("step 1 {from}"), at(1, true, from)));
    }
    let mut s = Setup::new(
        String::new(),
        "r gives it one",
        offered(true),
        &["default", "vim"],
    );
    s.step = 1;
    v.push(("step 1 no name".into(), s));
    let mut s = at(1, true, "typed");
    s.naming = true;
    v.push(("step 1 naming".into(), s));
    let mut s = at(1, true, "typed");
    s.error = Some(t::NAME_CHARS.get().to_owned());
    v.push(("step 1 name rule".into(), s));
    let mut s = at(2, true, "as configured");
    s.left_out = vec![
        ("host-e".into(), "this machine"),
        ("host-d".into(), "this machine, by name"),
        ("host-c".into(), "git"),
    ];
    s.not_read = 1;
    v.push(("step 2 left out, one file".into(), s));
    let mut s = at(2, true, "as configured");
    s.unfit = vec!["host-c".into()];
    v.push(("step 2 no host name".into(), s));
    for (n, files) in [
        (2, vec![]),
        (1, vec!["extra.conf"]),
        (2, vec!["extra.conf", "extra.conf"]),
    ] {
        let mut s = at(2, true, "as configured");
        s.not_read = n;
        s.not_read_files = files.into_iter().map(String::from).collect();
        v.push((format!("step 2 not read {n}"), s));
    }
    let mut s = Setup::new("host-c".into(), "as configured", Vec::new(), &["default"]);
    s.step = 2;
    v.push(("step 2 no host".into(), s));
    let mut s = at(3, true, "as configured");
    s.checks = vec![
        (
            "host-a".into(),
            Checked::Ok {
                agent: "1".into(),
                tmux: "2".into(),
            },
        ),
        (
            "host-b".into(),
            Checked::Failed(daneel_core::Error::new(
                daneel_core::Code::Unknown,
                "no answer",
            )),
        ),
    ];
    v.push(("step 3 checked".into(), s));
    v.push((
        "step 3 nothing ticked".into(),
        at(3, false, "as configured"),
    ));
    let mut s = at(3, true, "as configured");
    s.busy = Some(t::CHECKING.get());
    v.push(("step 3 checking".into(), s));
    v.push(("step 4".into(), at(4, true, "as configured")));
    for (name, error) in [
        ("", None),
        (" home manager", Some(&t::HM_CLOSES)),
        (" home manager + local", Some(&t::HM_WRITES_LOCAL)),
    ] {
        let mut s = at(5, true, "as configured");
        s.plan = Some(vec![
            Plan {
                file: t::WOULD_BECOME.fill(&[&"extra.conf"]).to_string(),
                diff: vec!["+ self = \"host-c\"".into()],
            },
            Plan {
                file: t::ADD_THERE.fill(&[&"extra.conf"]).to_string(),
                diff: vec![t::NIX_ADD.get().into()],
            },
        ]);
        s.error = error.map(|e| daneel_core::theme::keys_text(e.get()).into_owned());
        v.push((format!("step 5{name}"), s));
    }
    v
}

/// The new-session dialog: hosts with each reason, the folder field with its notes and suggestions, a program not on PATH, a name taken,
/// both kinds of "then", what it says while it creates, and no host at all.
fn new_session_states() -> Vec<(String, daneel_tui::Dialog, Vec<String>, Option<String>)> {
    use daneel_i18n::newsession as t;
    use daneel_tui::{Dialog, NewField, Offer, Seen};
    let host = |name: &str, why: Option<String>| Offer {
        name: name.into(),
        label: name.into(),
        why,
        taken: vec!["src".into()],
    };
    // each reason a host is not offered, on host-b (the slots take the scene's values)
    let reasons = || {
        vec![
            daneel_i18n::rowmenu::IS_RECONNECTING
                .fill(&[&"host-b"])
                .to_string(),
            t::NEW_HOST_AUTH.fill(&[&"host-b"]).to_string(),
            t::NO_HOST_NAMED.fill(&[&"host-b"]).to_string(),
            daneel_i18n::rowmenu::IS_OFF.fill(&[&"host-b"]).to_string(),
        ]
    };
    let offers = || vec![host("host-a", None), host("host-b", reasons().pop())];
    let seen = || Seen {
        at: "~/".into(),
        programs: vec!["claude".into()],
        home: Some("/srv/example".into()),
        dirs: vec!["src".into(), "notes".into()],
        recent: vec!["~/src".into()],
    };
    let mut v = Vec::new();
    for (here, other) in [("host-a", "here"), ("host-b", "other")] {
        for at in [NewField::Host, NewField::Folder, NewField::Then] {
            for folder in ["~/", "~/src/"] {
                let mut d = Dialog::new(offers(), Some("host-a"), Some(here), folder, true);
                d.seen = Some(seen());
                d.at = at;
                d.program = 1;
                v.push((
                    format!("{other} at {at:?} in {folder}"),
                    d,
                    Vec::new(),
                    None,
                ));
            }
        }
    }
    for (i, why) in reasons().into_iter().enumerate() {
        let mut d = Dialog::new(
            vec![host("host-a", None), host("host-b", Some(why))],
            Some("host-a"),
            Some("host-a"),
            "~/",
            true,
        );
        d.host = 1;
        v.push((format!("reason {i}"), d, Vec::new(), None));
    }
    let mut d = Dialog::new(offers(), Some("host-a"), Some("host-a"), "~/src/", true);
    d.name = Some("src".into());
    d.note = Some(t::MORE_FOLDERS.get().into());
    d.at = NewField::Folder;
    v.push(("name typed, more folders".into(), d, Vec::new(), None));
    let made = t::WINDOW_MADE.fill(&[&"2", &"src", &"src"]).to_string();
    for (local, last) in [(true, t::GOING_THERE.get()), (false, t::OPENING_VIEW.get())] {
        let d = Dialog::new(offers(), Some("host-a"), Some("host-a"), "~/src/", local);
        let progress = vec![
            t::CREATING_ON.fill(&[&"host-a"]).to_string(),
            format!("{} {made}", daneel_core::theme::glyph("✓")),
            format!(
                "{} {}",
                daneel_core::theme::glyph("✓"),
                t::STARTED.fill(&[&"agent"])
            ),
            format!("{} {last}", daneel_core::theme::glyph("⧗")),
        ];
        v.push((
            format!("creating, local {local}"),
            d,
            progress,
            Some(t::CREATING_BUSY.fill(&[&"host-a"]).to_string()),
        ));
    }
    let d = Dialog::new(offers(), Some("host-a"), Some("host-a"), "~/", true);
    v.push((
        "asking".into(),
        d,
        Vec::new(),
        Some(t::ASKING.fill(&[&"host-a"]).to_string()),
    ));
    let mut d = Dialog::new(offers(), Some("host-a"), Some("host-a"), "~/", true);
    d.maybe = Some(format!(
        "{} · {}",
        t::CREATED_ON.fill(&[&"src", &"host-a"]),
        t::ESC_CLOSES.get()
    ));
    v.push(("maybe there".into(), d, Vec::new(), None));
    v.push((
        "no host".into(),
        Dialog::new(Vec::new(), None, None, "~/", true),
        Vec::new(),
        None,
    ));
    v
}

/// The palette with scenes::HOSTS, as golden_light.rs draws it, after typing `typed`.
fn palette(w: usize, h: usize, typed: &str) -> Frame {
    palette_at(w, h, typed, 0)
}

/// The same, with the selection moved `down` rows: the line under the list says the selected one's summary.
fn palette_at(w: usize, h: usize, typed: &str, down: usize) -> Frame {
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
    for _ in 0..down {
        p.key(Key::Down);
    }
    p.render(w, h)
}

/// A frame's rows, each trimmed, joined by one space: a text the palette wraps over two lines (the line under the list) reads whole, as
/// it does to a person; a cut one still ends in "…".
fn joined(f: &Frame) -> String {
    plain(f)
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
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

/// The values the scenes give the slots: their hosts, a tab, the snooze minutes, the keys preset, the other close key, counts. KIND_WHY and
/// TABS_FROM_SERVICE take texts of the table and a reason no scene draws: not looked at (UNSEEN).
const VALUES: [&str; 19] = [
    "extra.conf",
    "src",
    "~/src",
    "~",
    "q",
    "26",
    "29",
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
const COUNTS: [u64; 7] = [0, 1, 2, 3, 4, 5, 6];

type Form = (&'static str, usize, String);

/// Every text of the surface in one language, each slot filled with each of VALUES (a plural at each of COUNTS): (id, which filling,
/// the text).
fn forms(s: &Surface, l: Lang, values: &[&str]) -> Vec<Form> {
    let mut out = Vec::new();
    for e in s.entries {
        let t = e.t.of(l);
        let slots = daneel_i18n::slots(e.t.en);
        // a slot the text has not: one pass, whatever the values (with no value in a frame, a text with no slot still has its form; the
        // negative below found it missing)
        let pick = |bit| if slots & bit != 0 { values } else { &[""][..] };
        let (a, b, c) = (pick(1), pick(2), pick(4));
        for (x, vx) in a.iter().enumerate() {
            for (y, vy) in b.iter().enumerate() {
                for (z, vz) in c.iter().enumerate() {
                    let at = (x * values.len() + y) * values.len() + z;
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
    let at: Vec<usize> = frame.match_indices(form).map(|(i, _)| i).collect();
    if at.is_empty() {
        return 0;
    }
    // An occurrence inside a longer text of the table or the scene, where that text is drawn, is that text's, once: counted by place,
    // not by text (two ids with one Spanish text, ADD_ITS and ADD_THEIR's "equipos: a mano", subtracted it twice and "equipos" read as
    // cut; a text nested in two longer ones would have been too).
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for g in all
        .iter()
        .map(|(_, _, g)| g.as_str())
        .chain(DATA)
        .filter(|g| g.len() > form.len() && g.contains(form))
    {
        spans.extend(frame.match_indices(g).map(|(i, m)| (i, i + m.len())));
    }
    at.iter()
        .filter(|&&i| !spans.iter().any(|&(a, b)| a <= i && i + form.len() <= b))
        .count()
}

/// A place: its frame, its bare frame (what is drawn there without the surface: the panel alone under the row menu, nothing under the
/// help and the palette, which take the whole screen), what it is.
type Place = (String, String, String);

/// Every text of `s` that English draws whole somewhere is drawn whole in `l` there too: counted where the place draws it more often than
/// its bare frame. A cut_ok text may be cut anywhere, a cut_with_line one only where English cuts another of its line. `frames` draws
/// every place in the language set. Returns the ids looked at.
fn whole(l: Lang, s: &Surface, frames: &dyn Fn() -> Vec<Place>) -> HashSet<&'static str> {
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

/// Of `whole`: the ids looked at, and each cut found.
fn cuts(
    l: Lang,
    s: &Surface,
    en: &[Place],
    there: &[Place],
) -> (HashSet<&'static str>, Vec<String>) {
    // only the values some frame holds: a form with another value is in no frame (exact). Every value, cubed in a text of three slots,
    // made the new-session pass take 247 s a language.
    let values: Vec<&str> = VALUES
        .iter()
        .copied()
        .filter(|v| en.iter().chain(there).any(|(f, _, _)| f.contains(v)))
        .collect();
    let (en_forms, forms_there) = (forms(s, Lang::En, &values), forms(s, l, &values));
    // a form that is in no frame of its language changes no count: dropped, and a place drawn as another is looked at once (both exact).
    // Without them the panel's words, thousands of forms over thousands of places, took minutes.
    let held = |places: &[Place]| -> String {
        let mut seen = HashSet::new();
        places
            .iter()
            // the bare frame too: its forms are counted against the place's
            .flat_map(|(f, bare, _)| f.lines().chain(bare.lines()))
            .filter(|line| seen.insert(*line))
            .fold(String::new(), |all, line| all + line + "\n")
    };
    let (en_held, held_there) = (held(en), held(there));
    let (en_forms, forms_there): (Vec<Form>, Vec<Form>) = en_forms
        .into_iter()
        .zip(forms_there)
        .filter(|(a, b)| en_held.contains(&a.2) || held_there.contains(&b.2))
        .unzip();
    let mut seen = HashSet::new();
    let (en, there): (Vec<&Place>, Vec<&Place>) = en
        .iter()
        .zip(there)
        .filter(|(a, b)| seen.insert((&a.0, &a.1, &b.0, &b.1)))
        .unzip();
    let mark = |id: &str| {
        s.entries
            .iter()
            .find(|e| e.id == id)
            .map_or((false, false), |e| (e.cut_ok, e.cut_with_line))
    };
    // English whole, by form and place
    let en_whole: Vec<Vec<bool>> = en_forms
        .iter()
        .map(|(_, _, form)| {
            en.iter()
                .map(|(f, bare, _)| {
                    drawn_as_itself(form, f, &en_forms) > drawn_as_itself(form, bare, &en_forms)
                })
                .collect()
        })
        .collect();
    // where English cuts a cut_with_line text it draws whole at another place
    let line_cut: Vec<bool> = (0..en.len())
        .map(|p| {
            en_forms
                .iter()
                .zip(&en_whole)
                .any(|((id, _, _), w)| mark(id).1 && !w[p] && w.iter().any(|&b| b))
        })
        .collect();
    let mut looked = HashSet::new();
    let mut cut = Vec::new();
    for (((id, at, form_en), (_, _, form)), whole_at) in
        en_forms.iter().zip(&forms_there).zip(&en_whole)
    {
        let (ok, with_line) = mark(id);
        // texts with one English are one on the screen (the help's "back" of the prefix table and of its footer): their translations,
        // each counted once, are drawn whole as often as that English, up to how many ids share it (audit: "any of them" let one cut hide
        // behind another; the cap: an English text cut at its edge still holds a shorter one, "next that needs you (prefi…")
        let ids = en_forms
            .iter()
            .filter(|(i, _, e)| e == form_en && i != id)
            .map(|(i, _, _)| *i)
            .collect::<HashSet<_>>()
            .len()
            + 1;
        let mut alike: Vec<&str> = en_forms
            .iter()
            .zip(&forms_there)
            .filter(|((_, _, e), _)| e == form_en)
            .map(|(_, (_, _, t))| t.as_str())
            .collect();
        alike.sort_unstable();
        alike.dedup();
        for (p, ((g, gbare, place), (f, bare, _))) in there.iter().zip(&en).enumerate() {
            if !whole_at[p] {
                continue;
            }
            looked.insert(*id);
            let more = |t: &str, x: &str, y: &str, all: &[Form]| {
                drawn_as_itself(t, x, all).saturating_sub(drawn_as_itself(t, y, all))
            };
            let want = more(form_en, f, bare, &en_forms).min(ids);
            let drawn = alike
                .iter()
                .map(|t| more(t, g, gbare, &forms_there))
                .sum::<usize>()
                >= want;
            if !drawn && !ok && !(with_line && line_cut[p]) {
                cut.push(format!("{id} #{at} at {place}: {form:?} not whole"));
            }
        }
    }
    (looked, cut)
}

/// The negative of `whole`: a text English draws whole and `l` draws cut is found, the whole one is not; a cut_with_line one is found
/// where its English line is whole and not where English cuts another of it; and a cut text is found though a longer text that holds it
/// is drawn whole (the subtraction).
pub fn the_check_finds_a_cut(l: Lang) {
    let place = |t: &str| (format!(" {t} \n"), String::new(), "made".to_owned());
    let cut = |t: &str| format!("{}…", t.chars().take(3).collect::<String>());
    let (rows, help) = (&daneel_i18n::rowmenu::ROWMENU, &daneel_i18n::help::HELP);
    let peek = &daneel_i18n::rowmenu::PEEK;
    let en = [place(peek.en)];
    let found = cuts(l, rows, &en, &[place(&cut(peek.of(l)))]).1;
    assert!(found.iter().any(|c| c.starts_with("PEEK ")), "{found:?}");
    let found = cuts(l, rows, &en, &[place(peek.of(l))]).1;
    assert!(found.is_empty(), "{found:?}");
    // a text with a slot, filled with a value the frames hold: found cut, and not when whole (audit: the values a frame holds are the
    // only ones filled, and every negative above has no slot)
    // a word drawn alone and inside a text two ids share (ADD_ITS and ADD_THEIR, one text in es and pl): that text counts once by place,
    // so the word alone is not reported while whole, and is when cut (the count by place; the old one subtracted the shared text twice)
    {
        use daneel_i18n::setup as t;
        let (word, both) = (t::STEP_HOSTS.of(l), t::ADD_ITS.of(l));
        assert!(
            both == t::ADD_THEIR.of(l) && both.contains(word),
            "the case needs a shared text holding the word"
        );
        let two = |a: &str, b: &str| (format!(" {a} \n {b} \n"), String::new(), "made".to_owned());
        let en = [two(t::STEP_HOSTS.en, t::ADD_ITS.en)];
        let found = cuts(l, &t::SETUP, &en, &[two(word, both)]).1;
        assert!(
            !found.iter().any(|c| c.starts_with("STEP_HOSTS ")),
            "{found:?}"
        );
        let found = cuts(l, &t::SETUP, &en, &[two(&cut(word), both)]).1;
        assert!(
            found.iter().any(|c| c.starts_with("STEP_HOSTS ")),
            "{found:?}"
        );
    }
    let off = &daneel_i18n::rowmenu::IS_OFF;
    let en = [place(&off.en.replace("{0}", "host-b"))];
    let found = cuts(
        l,
        rows,
        &en,
        &[place(&cut(&off.of(l).replace("{0}", "host-b")))],
    )
    .1;
    assert!(found.iter().any(|c| c.starts_with("IS_OFF ")), "{found:?}");
    let found = cuts(l, rows, &en, &[place(&off.of(l).replace("{0}", "host-b"))]).1;
    assert!(found.is_empty(), "{found:?}");
    // the legend: A cut where its line is whole in English is found; where English cuts B, it is not
    let (a, b) = (
        &daneel_i18n::help::LEGEND_DONE,
        &daneel_i18n::help::LEGEND_PERSON_MUST_FIX,
    );
    let line = |x: &str, y: &str| place(&format!("{x}  {y}"));
    let en = [line(a.en, b.en), line(a.en, &cut(b.en))];
    let found = cuts(
        l,
        help,
        &en,
        &[
            line(&cut(a.of(l)), b.of(l)),
            line(&cut(a.of(l)), &cut(b.of(l))),
        ],
    )
    .1;
    assert!(
        found.len() == 1 && found[0].starts_with("LEGEND_DONE #0 at made"),
        "{found:?}"
    );
    assert!(en[0].0 != en[1].0);
    let found = cuts(
        l,
        help,
        &en,
        &[line(a.of(l), b.of(l)), line(&cut(a.of(l)), &cut(b.of(l)))],
    )
    .1;
    assert!(found.is_empty(), "{found:?}");
    // two texts with one English, both drawn: one cut is found though the other is whole
    let (x, y) = (&daneel_i18n::help::BACK, &daneel_i18n::help::FOOT_BACK);
    assert_eq!(x.en, y.en);
    let two = |p: &str, q: &str| (format!(" {p} \n {q} \n"), String::new(), "made".to_owned());
    let found = cuts(l, help, &[two(x.en, y.en)], &[two(&cut(x.of(l)), y.of(l))]).1;
    assert!(!found.is_empty(), "one of two alike cut: {found:?}");
    let found = cuts(l, help, &[two(x.en, y.en)], &[two(x.of(l), y.of(l))]).1;
    assert!(found.is_empty(), "{found:?}");
    // the subtraction: a short text cut, a longer one that holds it whole
    let pair = daneel_i18n::SURFACES
        .iter()
        .flat_map(|s| s.entries.iter().map(move |e| (*s, e)))
        .find_map(|(s, short)| {
            s.entries
                .iter()
                .find(|long| {
                    long.id != short.id
                        && daneel_i18n::slots(short.t.en) == 0
                        && daneel_i18n::slots(long.t.en) == 0
                        && long.t.en.contains(short.t.en)
                        && long.t.of(l).contains(short.t.of(l))
                        && !short.cut_ok
                        && !short.cut_with_line
                })
                .map(|long| (s, short, long))
        });
    let (s, short, long) = pair.expect("a text inside a longer one");
    let both = |x: &str, y: &str| (format!(" {x} \n {y} \n"), String::new(), "made".to_owned());
    let found = cuts(
        l,
        s,
        &[both(short.t.en, long.t.en)],
        &[both(&cut(short.t.of(l)), long.t.of(l))],
    )
    .1;
    assert!(
        found
            .iter()
            .any(|c| c.starts_with(&format!("{} ", short.id))),
        "{} in {}: {found:?}",
        short.id,
        long.id
    );
    the_reading_drops_only_what_is_not_drawn(l);
}

/// The negative of `read`: the start of a cut text goes, a text that ends in "…" itself and a whole one before a cut stay; a longer order
/// reads as the shortest; the stale edge's words stand for the appended ones, the heading's do not.
fn the_reading_drops_only_what_is_not_drawn(l: Lang) {
    use daneel_i18n::panelview as pv;
    daneel_i18n::set(l);
    let row = |t: &str, words: &[&str]| {
        let mut f = Frame::new(200, 1);
        f.put(0, 0, t, daneel_term::Style::default(), 200);
        read(&f, words)
    };
    let words = ["filter by host", "filter", "asking…"];
    let got = row("/ filter by ho…", &words);
    assert!(!got.contains("filter"), "{got:?}");
    for kept in ["asking…", "filter by host…", "filter · x…"] {
        let got = row(kept, &words);
        assert!(got.contains(kept), "{got:?}");
    }
    // two cuts in one row: both starts go
    let got = row("/ filter by ho… · aski…", &words);
    assert!(!got.contains("filter") && !got.contains("aski"), "{got:?}");
    let got = row(&format!("X{}", pv::ORDER_ALL.of(l)), &[]);
    assert!(
        got.contains(pv::ORDER_SHORT.of(l).trim()) && !got.contains(pv::ORDER_ALL.of(l).trim()),
        "{got:?}"
    );
    let stale = pv::STALE_SEEN_AGO.fill_in(l, &[&"5m"]).to_string();
    let appended = pv::STALE_APPEND.of(l);
    let got = row(&format!("x  {stale}"), &[]);
    assert!(got.contains(appended), "{got:?}");
    let got = row(&format!("x ◐ {stale}"), &[]);
    assert!(!got.contains(appended), "{got:?}");
    daneel_i18n::set(Lang::En);
}

fn panel_places(places: &[(usize, usize, &[&str])], bare: bool) -> Vec<Place> {
    places
        .iter()
        .map(|(w, h, k)| {
            (
                plain(&panel(*w, *h, k)),
                if bare {
                    plain(&panel(*w, *h, &[]))
                } else {
                    String::new()
                },
                format!("{w}x{h} {k:?}"),
            )
        })
        .collect()
}

/// The texts of each surface its places do not draw whole in English, so not looked at: each by name, so that a scene that stops drawing
/// one fails here and says which.
const UNSEEN_ROW_MENU: &[&str] = &[
    "AGENT_SENT_CHANGE",
    "AGENT_SENT_SHOW",
    "DOES_NOT_ASK",
    "EXPORT",
    "HIDE_FROM_BAR",
    "IS_OFF",
    "IS_ONLINE",
    "ITEM_WHY",
    "MUST_FIX",
    "NOTHING_SELECTED",
    "NOT_ONLINE",
    "NOT_OPEN_HERE",
    "NO_SERVER",
    "OFF",
    "ONLINE",
    "ONLY_HERE_SO_FAR",
    "PANE_GONE",
    "PERSON_MUST_FIX",
    "RETRY_NOW",
    "SHOW_IN_BAR",
    "SNOOZED",
    "THIS_DOES_NOT_ANSWER",
    "TYPING_VIEW_OPEN",
    "UNSNOOZE",
    "WHAT_TO_DO",
];
const UNSEEN_HELP: &[&str] = &[
    "A_TAB",
    "BACK_TO_QUEUE",
    "BREAK_PANE",
    "CLOSE_BACK",
    "CLOSE_VIEW_KILL",
    "DETACH",
    "FOOT_CLEAR",
    "FOOT_FOUND",
    "HELP_TITLE_TAKEN",
    "JOIN_PANE",
    "KEY_TO_PRESS",
    "KILL_PANE",
    "KILL_TAB",
    "LAST_TAB",
    "MOUSE_HINT",
    "NEW_TAB",
    "NEXT",
    "NOTHING_FOUND",
    "NOT_BUILT_YET",
    "PANES",
    "PANE_BACK_IN_SIGHT",
    "PASTE",
    "PREFIX_KEY",
    "PREFIX_NOT_BOUND",
    "PREFIX_TAKEN",
    "PREVIOUS",
    "PROMPT",
    "RELOAD",
    "RESIZE",
    "SESSIONS",
    "SPLIT",
    "SWAP_LEFT_RIGHT",
    "TAKEN",
    "TMUX_LIST_KEYS",
    "YOURS",
    "YOUR_MENU",
];
const UNSEEN_PALETTE: &[&str] = &[
    "ALSO_FOLDER",
    "ALSO_SESSION",
    "CLOSES",
    "CLOSEST",
    "HEALTH_OK",
    "KIND_WHY",
    "NEW_AT",
    "NEW_SESSION_ON_HOST",
    "NOTHING_MATCHES",
    "NOTHING_NEEDS_YOU",
    "NOTHING_TO_RUN",
    "NOT_HEARD",
    "NO_OTHER_HOST",
    "SELECTS_CLOSEST",
    "SERVICE_NOT_ANSWERED",
    "TABS_FROM_SERVICE",
];

/// The toast after writing: the bar's, not the setup's frame.
const UNSEEN_SETUP: &[&str] = &["STILL_OFF", "WRITTEN"];
/// The toast after creating: the bar's (CREATED_ON is also in the dialog's "may be there" line).
const UNSEEN_NEW_SESSION: &[&str] = &["NOT_OPENED_HERE", "NO_SERVER_ID"];

/// A surface's entries in two, as `pick` says: (those, the rest), each a surface of its own for `whole`.
fn split(
    s: &'static Surface,
    pick: impl Fn(&daneel_i18n::Entry) -> bool,
) -> (&'static Surface, &'static Surface) {
    let part = |want: bool| -> &'static Surface {
        let entries: &'static [daneel_i18n::Entry] = Box::leak(
            s.entries
                .iter()
                .filter(|e| pick(e) == want)
                .map(|e| daneel_i18n::Entry {
                    id: e.id,
                    t: e.t,
                    same: e.same,
                    cut_ok: e.cut_ok,
                    cut_with_line: e.cut_with_line,
                    note: e.note,
                })
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        );
        Box::leak(Box::new(Surface {
            name: s.name,
            entries,
            plurals: if want { &[] } else { s.plurals },
        }))
    };
    (part(true), part(false))
}

/// The banner's, drawn only when no host answers: with the panel's own words.
const UNSEEN_MESSAGES: &[&str] = &["OWN_HERE"];

fn unseen(s: &Surface, looked: &HashSet<&'static str>, want: &[&str]) {
    let mut not: Vec<&str> = s
        .entries
        .iter()
        .map(|e| e.id)
        .chain(s.plurals.iter().map(|p| p.id))
        .filter(|id| !looked.contains(id))
        .collect();
    not.sort_unstable();
    let mut want = want.to_vec();
    want.sort_unstable();
    assert_eq!(not, want, "{}: the texts not looked at", s.name);
}

/// The palette's footer at every width from 24 (the smallest it draws, view::MIN) to 80, in English and `l`: esc, the way out, always
/// there, and no word cut.
pub fn the_palette_keeps_its_way_out(l: Lang) {
    for lang in [Lang::En, l] {
        daneel_i18n::set(lang);
        for w in 24..=80 {
            let f = palette(w, 20, "");
            let foot: String = f
                .row(f.height() - 1)
                .iter()
                .filter(|c| c.ch != '\0')
                .map(|c| c.ch)
                .collect();
            assert!(
                foot.contains("esc") && !foot.contains('…'),
                "{} at {w}: {foot:?}",
                lang.code()
            );
        }
    }
    daneel_i18n::set(Lang::En);
}

/// An answer of the service, made: a host with its panes (`error`: why it failed; `extra`: more fields of the host).
fn host(name: &str, extra: &str, panes: &[String]) -> String {
    format!(
        r#"{{"host":"{name}",{extra}"server":{{"pid":1,"start_time":2}},"panes":[{}]}}"#,
        panes.join(",")
    )
}

fn pane(id: u32, state: &str, extra: &str) -> String {
    format!(
        r#"{{"session":"s","window":{id},"pane_id":{id},"window_name":"w{id}","command":"zsh","state":{state},{extra}"path":"/","title":"","activity":5}}"#
    )
}

const OK: &str = r#""current":true,"age_ms":1,"#;
const AGO: &str = r#""current":true,"age_ms":15000,"#;
const UNHEARD: &str = r#""current":false,"#;
const STALE: &str =
    r#""current":true,"age_ms":300000,"error":{"code":"host_timeout","message":"no answer"},"#;
const OFF: &str =
    r#""current":true,"age_ms":7200000,"error":{"code":"host_timeout","message":"no answer"},"#;
const DOWN: &str = r#""current":true,"age_ms":1,"down_at":958,"error":{"code":"host_timeout","message":"no answer"},"#;
const NEVER: &str =
    r#""current":true,"down_at":3600,"error":{"code":"host_timeout","message":"no answer"},"#;
const STUCK: &str =
    r#""current":true,"age_ms":1,"error":{"code":"host_auth","message":"no login"},"#;

fn answer(hosts: &[String]) -> String {
    format!(r#"{{"hosts":[{}]}}"#, hosts.join(","))
}

/// A state of the panel: what the service said and when, what was set on the panel, the keys after that.
struct State {
    name: String,
    /// None: nothing has been heard from the service yet.
    answer: Option<String>,
    now: i64,
    set: fn(&mut Panel),
    keys: &'static str,
    h: usize,
    /// Drawn at the widths under this only.
    below: usize,
}

fn state(name: &str, answer: String, keys: &'static str) -> State {
    State {
        name: name.to_owned(),
        answer: Some(answer),
        now: 0,
        set: |_| {},
        keys,
        h: 24,
        below: usize::MAX,
    }
}

fn states() -> Vec<State> {
    let mut v = Vec::new();
    // every answer of the scenes (the scenes differ by size and keys: every width and these keys are drawn here)
    let mut seen = HashSet::new();
    for s in scenes::SCENES {
        if !seen.insert(s.answer) {
            continue;
        }
        for keys in [
            "", "N", "!", "!!", "!!!", "!!!!", "/zz", "/zz\n", "/host", ".",
        ] {
            v.push(state(s.name, s.answer.to_owned(), keys));
        }
        // the long list whole
        v.push(State {
            h: 40,
            ..state(s.name, s.answer.to_owned(), "")
        });
    }
    let working = |name, extra| host(name, extra, &[pane(1, r#""working""#, "")]);
    let asks = |name, extra| host(name, extra, &[pane(1, r#""blocked""#, "")]);
    let here = || working("host-a", OK);
    v.push(State {
        answer: None,
        ..state("nothing heard", String::new(), "")
    });
    v.push(State {
        answer: None,
        ..state("nothing heard, missed", String::new(), "N")
    });
    v.push(state("old settings", scenes::OTHER.to_owned(), ""));
    v.push(state("no hosts", answer(&[]), ""));
    v.push(state(
        "unheard",
        answer(&[host("host-a", UNHEARD, &[]), host("host-b", UNHEARD, &[])]),
        "",
    ));
    v.push(state(
        "unheard, a filter",
        answer(&[host("host-a", UNHEARD, &[]), host("host-b", UNHEARD, &[])]),
        "/zz",
    ));
    v.push(State {
        below: 56,
        ..state(
            "two not read",
            answer(&[
                here(),
                host("host-b", UNHEARD, &[]),
                host("host-c", UNHEARD, &[]),
            ]),
            "",
        )
    });
    v.push(state(
        "nothing waits",
        answer(&[here(), working("host-b", AGO)]),
        "",
    ));
    v.push(state(
        "a host of each health",
        answer(&[
            here(),
            asks("host-b", STALE),
            asks("host-c", STUCK),
            host("host-d", UNHEARD, &[pane(1, r#""done""#, "")]),
            asks("host-e", OK),
        ]),
        "/zz",
    ));
    for (name, extra) in [
        ("stale", STALE),
        ("off", OFF),
        ("reconnecting", DOWN),
        ("never answered", NEVER),
    ] {
        v.push(State {
            now: 1000,
            ..state(name, answer(&[here(), asks("host-b", extra)]), "")
        });
    }
    v.push(state(
        "no host answers",
        answer(&[here(), working("host-b", STALE)]),
        "",
    ));
    v.push(state(
        "calm",
        answer(&[
            host("host-a", OK, &[pane(1, "null", "")]),
            host("host-b", OK, &[pane(1, "null", ""), pane(2, "null", "")]),
            host("host-c", OK, &[]),
        ]),
        "",
    ));
    v.push(State {
        set: |p| p.show_shells(true),
        ..state(
            "shells",
            answer(&[host("host-a", OK, &[pane(1, "null", "")])]),
            "",
        )
    });
    v.push(state("alone", answer(&[here()]), ""));
    v.push(State {
        now: 1000,
        ..state(
            "snoozed",
            answer(&[host(
                "host-a",
                OK,
                &[pane(1, r#""done""#, r#""snoozed_until":1900,"#)],
            )]),
            "",
        )
    });
    v.push(State {
        now: 305,
        ..state("an age", answer(&[here()]), "")
    });
    v.push(State {
        set: |p| p.hidden = vec!["host-b".to_owned()],
        ..state("hidden", answer(&[here(), working("host-b", OK)]), "")
    });
    v.push(State {
        set: |p| p.only_host("host-b"),
        ..state("another's pane", answer(&[here(), asks("host-b", OK)]), "")
    });
    for keys in ["!", "!!", "!!!", "!!!!"] {
        v.push(State {
            set: |p| p.only_host("host-d"),
            ..state("one host, one state", scenes::HOSTS.to_owned(), keys)
        });
    }
    for keys in ["!", "!!", "!!!", "!!!!"] {
        // no pane in that state on any host
        let shell = host("host-a", OK, &[pane(1, r#""idle""#, "")]);
        v.push(state("no pane in that state", answer(&[shell]), keys));
    }
    v.push(State {
        set: |p| p.only_host("host-z"),
        ..state("a host that is not there", answer(&[here()]), "")
    });
    v
}

/// The panel in that state, at that size.
fn drawn(s: &State, w: usize, h: usize) -> Frame {
    let mut p = Panel::new(
        Keymap::preset("default").expect("there is one"),
        Own {
            name: Some("host-a".to_owned()),
            home: None,
        },
    );
    if let Some(a) = &s.answer {
        p.news(
            from_wire(&daneel_json::parse(a).expect("JSON")).expect("an answer"),
            s.now,
        );
    }
    (s.set)(&mut p);
    p.render(w, h);
    for c in s.keys.chars() {
        p.key(match c {
            '\n' => Key::Enter,
            c => Key::Char(c),
        });
        p.render(w, h);
    }
    p.render(w, h)
}

/// The height of the screen under the panel's smallest.
const LOW: usize = 5;

/// A frame's rows as the word pass reads them, so that only a text drawn as itself counts:
/// - a text cut with `…` is no drawing of a shorter one it starts with ("filter by ho…" held the footer's "filter", "seen 5m a…" its
///   "seen"): the cut start of any of `words` goes;
/// - the queue's order is one of three, as long as fits: read as the shortest (ORDER_SHORT), so a language must say an order wherever
///   English does, not the same one;
/// - a stale row whose right edge did not take STALE_SEEN_AGO says STALE_APPEND after the state: the edge's counts as that too, as a
///   language whose edge text still fits shows more, which is no cut.
fn read(f: &Frame, words: &[&str]) -> String {
    use daneel_i18n::panelview as pv;
    let l = daneel_i18n::now();
    let mut out = String::new();
    for row in plain(f).lines() {
        let mut row = row.trim().to_owned();
        let mut from = 0;
        while let Some(end) = row[from..].find('…').map(|i| from + i) {
            from = end + '…'.len_utf8();
            let before = &row[..end];
            let cut = before.char_indices().map(|(i, _)| i).find(|&i| {
                let start = &before[i..];
                start.len() >= 4
                    && words
                        .iter()
                        .any(|w| w.len() > start.len() && w.starts_with(start))
            });
            // not a text that ends in "…" itself
            if let Some(i) = cut.filter(|&i| {
                !words
                    .iter()
                    .any(|w| w.ends_with('…') && row[i..].starts_with(w))
            }) {
                row.replace_range(i..end, "");
                from = i + '…'.len_utf8();
            }
        }
        for t in [&pv::ORDER_ALL, &pv::ORDER_MID] {
            if row.contains(t.of(l)) {
                row = row.replace(t.of(l), pv::ORDER_SHORT.of(l));
            }
        }
        // the heading says it too, after its mark
        if !row.contains('◐')
            && ["0s", "5m"]
                .iter()
                .any(|a| row.contains(&pv::STALE_SEEN_AGO.fill_in(l, &[a]).to_string()))
        {
            row.push_str(pv::STALE_APPEND.of(l));
        }
        out.push_str(&row);
        out.push(' ');
    }
    out
}

/// Every state of the panel at every width, and the screen under its smallest size; each frame's rows joined, as the banners and the
/// no-match screen wrap. Under the row menu only the footer's note is the panel's: the box and the footer's hints are the row menu's
/// surface's, and hold some of these words ("here", "back to the list", "choose").
fn word_places(words: &Surface) -> Vec<Place> {
    let states = states();
    let l = daneel_i18n::now();
    let texts: Vec<&str> = words.entries.iter().map(|e| e.t.of(l)).collect();
    let note = daneel_i18n::panelview::KEYS_WORK_ON_LIST.of(l);
    let mut v = Vec::new();
    for w in 24..=120 {
        for s in &states {
            // from 56 columns its title is the common table's ("nothing yet: 2 hosts not read"): another surface's words
            if w >= s.below {
                continue;
            }
            let f = drawn(s, w, s.h);
            let text = if s.keys != "." {
                read(&f, &texts)
            } else if plain(&f).contains(note) {
                note.to_owned()
            } else {
                String::new()
            };
            v.push((
                text,
                String::new(),
                format!("{} {w}x{} {:?}", s.name, s.h, s.keys),
            ));
        }
        v.push((
            joined(&drawn(&states[0], w, LOW)),
            String::new(),
            format!("too small {w}x{LOW}"),
        ));
    }
    v
}

/// One text written out in each language: what `forms` cannot fill (more than three slots, a plural's second number, a slot that holds
/// another text of the table).
fn filled(id: &'static str, text: impl Fn(Lang) -> String) -> daneel_i18n::Entry {
    let leak = |l| -> &'static str { text(l).leak() };
    daneel_i18n::Entry {
        id,
        t: Box::leak(Box::new(daneel_i18n::T {
            en: leak(Lang::En),
            es: leak(Lang::Es),
            pl: leak(Lang::Pl),
        })),
        same: false,
        cut_ok: false,
        cut_with_line: false,
        note: "",
    }
}

/// The panel's words as they are drawn. A text with a slot is written out with each value the states give it: `forms` cannot fill more
/// than three slots, a plural's second number or a slot that holds another text of the table, and a short value inside a longer one ("5",
/// "5m") made the Spanish "visto hace 5" count twice in one drawn row. The words drawn only inside another's slot (why a host was not
/// searched, the states' empty words, where) are looked at there.
fn words() -> &'static Surface {
    use daneel_i18n::panelview as pv;
    let all = &pv::WORDS;
    // and the queue's longer orders, read as the shortest (`read`)
    const INSIDE: [&str; 11] = [
        "ORDER_ALL",
        "ORDER_MID",
        "WHY_RECONNECTING",
        "WHY_NEEDS_A_PERSON",
        "WHY_NOT_KNOWN_YET",
        "NOTHING_ASKS",
        "NO_ERROR",
        "NOTHING_DONE",
        "NOTHING_WORKING",
        "ANYWHERE",
        "ON_HOST",
    ];
    let mut entries: Vec<daneel_i18n::Entry> = Vec::new();
    let mut with = |t: &'static daneel_i18n::T, id: &'static str, args: &[&str]| {
        entries.push(filled(id, |l| {
            let args: Vec<&dyn std::fmt::Display> =
                args.iter().map(|a| a as &dyn std::fmt::Display).collect();
            t.fill_in(l, &args).to_string()
        }));
    };
    for (shown, of) in [
        ("0", "1"),
        ("0", "5"),
        ("0", "9"),
        ("1", "2"),
        ("2", "9"),
        ("9", "9"),
    ] {
        with(&pv::FILTER_COUNT, "FILTER_COUNT", &[shown, of]);
    }
    with(&pv::MISSED_COUNT, "MISSED_COUNT", &["0"]);
    with(&pv::MISSED_COUNT, "MISSED_COUNT", &["5"]);
    with(&pv::MISSED_FOOTER, "MISSED_FOOTER", &["5"]);
    // the state's words are not the table's yet: the same in each language
    with(&pv::GONE_AFTER, "GONE_AFTER", &["asks"]);
    with(&pv::NOW_AFTER, "NOW_AFTER", &["asks", "working"]);
    with(&pv::NO_SESSION_MATCHES, "NO_SESSION_MATCHES", &["zz"]);
    with(&pv::ESC_CLEARS_FILTER, "ESC_CLEARS_FILTER", &["⌫"]);
    with(&pv::ESC_CLEARS_FILTER, "ESC_CLEARS_FILTER", &["/"]);
    with(&pv::STALE_SEEN_AGO, "STALE_SEEN_AGO", &["0s"]);
    with(&pv::STALE_SEEN_AGO, "STALE_SEEN_AGO", &["5m"]);
    with(&pv::OFF_SEEN_AGO, "OFF_SEEN_AGO", &["2h"]);
    with(&pv::LAST_OUTPUT_AGO, "LAST_OUTPUT_AGO", &["5m"]);
    with(&pv::LAST_OUTPUT_AGO, "LAST_OUTPUT_AGO", &["16m"]);
    with(&pv::AGO_AFTER, "AGO_AFTER", &["15s"]);
    with(&pv::RECONNECTING_MM_SS, "RECONNECTING_MM_SS", &["0", "40"]);
    with(&pv::RECONNECTING_SINCE, "RECONNECTING_SINCE", &["01:00"]);
    with(&pv::PREVIEW_HOST, "PREVIEW_HOST", &["host-a"]);
    with(&pv::PREVIEW_HOST, "PREVIEW_HOST", &["host-b"]);
    with(&pv::SNOOZED_BACK, "SNOOZED_BACK", &["00", "31"]);
    with(
        &pv::SNOOZED_LEFT,
        "SNOOZED_LEFT",
        &["done", "", "15", "00", "31", "zsh"],
    );
    for w in 24..=120 {
        with(
            &pv::TOO_SMALL,
            "TOO_SMALL",
            &[&w.to_string(), "5", "24", "6"],
        );
    }
    for (host, why) in [
        ("host-b", &pv::WHY_RECONNECTING),
        ("host-c", &pv::WHY_NEEDS_A_PERSON),
        ("host-d", &pv::WHY_NOT_KNOWN_YET),
    ] {
        entries.push(filled("HOST_WHY_SEARCHED", |l| {
            pv::HOST_WHY_SEARCHED
                .fill_in(l, &[&host, &why.of(l)])
                .to_string()
        }));
    }
    for none in [
        &pv::NOTHING_ASKS,
        &pv::NO_ERROR,
        &pv::NOTHING_DONE,
        &pv::NOTHING_WORKING,
    ] {
        entries.push(filled("ONLY_NONE_OF_ALL", |l| {
            pv::ONLY_NONE_OF_ALL
                .fill_in(l, &[&"1", &none.of(l), &pv::ANYWHERE.of(l)])
                .to_string()
        }));
        entries.push(filled("ONLY_NONE_OF_ALL", |l| {
            let place = pv::ON_HOST.fill_in(l, &[&"host-d"]).to_string();
            pv::ONLY_NONE_OF_ALL
                .fill_in(l, &[&"9", &none.of(l), &place])
                .to_string()
        }));
    }
    for (hosts, online) in [(2, 0), (2, 1), (5, 2), (5, 3)] {
        entries.push(filled("HOSTS_AND_ONLINE", |l| {
            pv::HOSTS_AND_ONLINE
                .of(l, hosts)
                .replace("{0}", &hosts.to_string())
                .replace("{1}", &online.to_string())
        }));
    }
    // other tables' words that the panel draws: checked where it draws them, and each holds an "open" or a "go" of its own
    for (id, t) in [
        ("NOTHING_OPEN", &daneel_i18n::client::NOTHING_OPEN),
        ("GO_TO_IT", &daneel_i18n::newsession::GO_TO_IT),
    ] {
        entries.push(filled(id, |l| t.of(l).to_owned()));
    }
    // the rest as they are (one with a slot that nothing above writes out goes through `forms`, and `unseen` says it if no place has it)
    for e in all.entries {
        if !INSIDE.contains(&e.id) && !entries.iter().any(|w| w.id == e.id) {
            entries.push(daneel_i18n::Entry {
                id: e.id,
                t: e.t,
                same: e.same,
                cut_ok: e.cut_ok,
                cut_with_line: e.cut_with_line,
                note: e.note,
            });
        }
    }
    let plurals: Vec<_> = all
        .plurals
        .iter()
        .filter(|p| p.id != "HOSTS_AND_ONLINE")
        .map(|p| daneel_i18n::Plural {
            id: p.id,
            p: p.p,
            same: p.same,
            note: p.note,
        })
        .collect();
    Box::leak(Box::new(Surface {
        name: all.name,
        entries: entries.leak(),
        plurals: plurals.leak(),
    }))
}

/// Where a slotted template, cut at its slots into `parts`, ends in `text` from `at` (just after parts[0]): each slot a run of
/// non-blanks, the longest that lets the rest match.
fn slot_end(text: &str, at: usize, parts: &[&str]) -> Option<usize> {
    let Some((next, rest)) = parts.split_first() else {
        return Some(at);
    };
    let run = text[at..].find([' ', '…']).map_or(text.len(), |i| at + i);
    if next.is_empty() {
        // the template ends in the slot
        return (run > at).then_some(run);
    }
    (at..=run)
        .rev()
        .filter(|&i| text.is_char_boundary(i) && text[i..].starts_with(next))
        .find_map(|i| slot_end(text, i + next.len(), rest))
}

/// The guard of `words`' values written by hand: every instance of a slotted text of the panel's table that an English place draws is one
/// of the forms of `s`, or lies inside one ("5m ago" in "stale, seen 5m ago"). Another value would be checked in no language.
fn unfilled(s: &Surface, en: &[Place]) -> Vec<String> {
    let mut all = forms(s, Lang::En, &VALUES);
    // no slot, but a name after it, which reads as ON_HOST
    let here = format!("{}host-a", daneel_i18n::panelview::YOU_ARE_ON.en);
    all.push(("YOU_ARE_ON", 0, here));
    let known: HashSet<&str> = all.iter().map(|f| f.2.as_str()).collect();
    let mut out = Vec::new();
    for e in daneel_i18n::panelview::WORDS.entries {
        if daneel_i18n::slots(e.t.en) == 0 {
            continue;
        }
        // the literals between the slots, adjacent slots as one ({0}{1}: the second may be empty); the first and last may be empty
        let cut: Vec<&str> =
            e.t.en
                .split('{')
                .enumerate()
                .map(|(i, p)| if i == 0 { p } else { &p[2..] })
                .collect();
        let last = cut.len() - 1;
        let parts: Vec<&str> = cut
            .iter()
            .enumerate()
            .filter(|(i, p)| *i == 0 || *i == last || !p.is_empty())
            .map(|(_, p)| *p)
            .collect();
        // a template that starts with a slot is found by its next literal, and starts at that word
        let lead = parts[0].is_empty();
        let anchor = if lead { parts[1] } else { parts[0] };
        for (text, _, place) in en {
            if !parts.iter().all(|p| text.contains(p)) {
                continue;
            }
            for (i, _) in text.match_indices(anchor) {
                let (start, end) = if lead {
                    let start = text[..i].rfind(' ').map_or(0, |b| b + 1);
                    if start == i {
                        continue;
                    }
                    (start, slot_end(text, i + anchor.len(), &parts[2..]))
                } else {
                    if text[..i].ends_with(char::is_alphanumeric)
                        && anchor.starts_with(char::is_alphanumeric)
                    {
                        continue;
                    }
                    (i, slot_end(text, i + anchor.len(), &parts[1..]))
                };
                let Some(end) = end else {
                    continue;
                };
                let drawn = &text[start..end];
                // a cut one is not an instance
                if text[end..].starts_with('…')
                    || known.contains(drawn)
                    || all.iter().any(|(_, _, f)| {
                        f.len() > drawn.len()
                            && text
                                .match_indices(f.as_str())
                                .any(|(a, m)| a <= start && end <= a + m.len())
                    })
                {
                    continue;
                }
                let said = format!("{}: {drawn:?}", e.id);
                if !out.iter().any(|o: &String| o.starts_with(&said)) {
                    out.push(format!("{said} at {place}"));
                }
            }
        }
    }
    out
}

/// HOSTS_LABEL is cut_ok, the footer's last hint dropped whole where it has no room; from this width it has room in every language, so a
/// hint never drawn does not pass. Returns how many places were looked at, and where it is missing.
fn hosts_hint_missing(l: Lang, en: &[Place], there: &[Place]) -> (usize, Vec<String>) {
    const WIDE: usize = 100;
    let hint = |l| {
        format!(
            "{} {}",
            daneel_core::theme::glyph("←→"),
            daneel_i18n::panelview::HOSTS_LABEL.of(l)
        )
    };
    let (in_en, in_l) = (hint(Lang::En), hint(l));
    let (mut looked, mut missing) = (0, Vec::new());
    for ((e, _, place), (t, _, _)) in en.iter().zip(there) {
        // "NAME WxH KEYS"; the screen under the smallest has no footer
        let width = place
            .rsplit(' ')
            .nth(1)
            .and_then(|size| size.split_once('x'))
            .and_then(|(w, _)| w.parse::<usize>().ok());
        if width.is_some_and(|w| w >= WIDE) && e.contains(&in_en) {
            looked += 1;
            if !t.contains(&in_l) {
                missing.push(place.clone());
            }
        }
    }
    (looked, missing)
}

/// No place draws these: the preview's error is what a look at this machine's pane failed with, and `Panel::look` takes a type the crate
/// does not export.
const UNSEEN_WORDS: &[&str] = &["NOT_SHOWN"];

/// The row menu, the help and the palette in `l`: each whole where English is, the texts not looked at named, and each its golden frame
/// (`NAME-<code>`).
pub fn surfaces(l: Lang) {
    let (rows, help, pal) = (
        &daneel_i18n::rowmenu::ROWMENU,
        &daneel_i18n::help::HELP,
        &daneel_i18n::palette::PALETTE,
    );
    let looked = whole(l, rows, &|| panel_places(&ROW_MENU, true));
    unseen(rows, &looked, UNSEEN_ROW_MENU);
    let looked = whole(l, help, &|| panel_places(&HELP, false));
    unseen(help, &looked, UNSEEN_HELP);
    let looked = whole(l, pal, &|| {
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
    unseen(pal, &looked, UNSEEN_PALETTE);
    // the actions' summaries: the selected one's, under the list, for each of the palette's own nine rows, narrowest to wide (audit:
    // one summary only was looked at)
    // only the selected one's summary is drawn there: the check is over the six the palette lists (noted "drawn:", held equal to its
    // list by palette.rs's the_drawn_summaries_are_the_palettes), not over a short one seen inside a cut English ("the next pane")
    let all = &daneel_i18n::actions::SUMMARIES;
    let drawn: &'static [daneel_i18n::Entry] = Box::leak(
        all.entries
            .iter()
            .filter(|e| e.note.contains("drawn:"))
            .map(|e| daneel_i18n::Entry {
                id: e.id,
                t: e.t,
                same: e.same,
                cut_ok: e.cut_ok,
                cut_with_line: e.cut_with_line,
                note: e.note,
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    let acts: &'static Surface = Box::leak(Box::new(Surface {
        name: all.name,
        entries: drawn,
        plurals: &[],
    }));
    let looked = whole(l, acts, &|| {
        let mut v = Vec::new();
        // every width: a summary can be cut at one width only (audit: es SESSION_NEW at 41, estimated)
        for w in 24..=64 {
            for down in 0..9 {
                v.push((
                    joined(&palette_at(w, 24, "", down)),
                    String::new(),
                    format!("palette {w}x24 down {down}"),
                ));
            }
        }
        v
    });
    unseen(acts, &looked, &[]);
    // the setup and the new-session dialog, every width from their smallest to wide (they had no golden frame before)
    let setup = &daneel_i18n::setup::SETUP;
    let looked = whole(l, setup, &|| {
        let states = setup_states();
        let mut v = Vec::new();
        for w in 24..=100 {
            for (name, s) in &states {
                v.push((
                    joined(&s.render(w, 24)),
                    String::new(),
                    format!("setup {w}x24 {name}"),
                ));
            }
        }
        v
    });
    unseen(setup, &looked, UNSEEN_SETUP);
    let new = &daneel_i18n::newsession::NEW_SESSION;
    let looked = whole(l, new, &|| {
        let states = new_session_states();
        // up to 80 columns, where the longest line already fits; the focus states that change what is drawn (the program and name
        // fields draw their reasons whatever has the focus): every width and state took 247 s a language
        let mut v = Vec::new();
        for w in 24..=80 {
            for (name, d, progress, busy) in &states {
                v.push((
                    plain(&d.render(progress, busy.as_deref(), w, 24)),
                    String::new(),
                    format!("new session {w}x24 {name}"),
                ));
            }
        }
        v
    });
    unseen(new, &looked, UNSEEN_NEW_SESSION);

    // the bare keys line only where it is drawn, without S: where the line with S drops "S settings" at a narrow width, the English is the
    // bare line's, and a language that still draws the whole line would count as a cut (measured: es at 35 columns)
    let msgs = &daneel_i18n::panel::MESSAGES;
    let (bare, rest) = split(msgs, |e| e.id == "UNLOADED_KEYS_BARE");
    let mut looked = whole(l, rest, &|| message_places(msgs, true));
    looked.extend(whole(l, bare, &|| message_places(msgs, false)));
    unseen(msgs, &looked, UNSEEN_MESSAGES);
    let words = words();
    // the places of both languages, kept for the two checks after `whole`
    let (en, there) = (RefCell::new(Vec::new()), RefCell::new(Vec::new()));
    let looked = whole(l, words, &|| {
        let places = word_places(words);
        let keep = if daneel_i18n::now() == Lang::En {
            &en
        } else {
            &there
        };
        keep.borrow_mut().clone_from(&places);
        places
    });
    unseen(words, &looked, UNSEEN_WORDS);
    let (en, there) = (en.into_inner(), there.into_inner());
    let found = unfilled(words, &en);
    assert!(
        found.is_empty(),
        "drawn with a value `words` does not fill:\n{}",
        found.join("\n")
    );
    // its negative: the list without one value reports it
    let mut fewer: Vec<daneel_i18n::Entry> = Vec::new();
    for e in words.entries.iter().filter(|e| e.t.en != "missed · 0") {
        fewer.push(daneel_i18n::Entry {
            id: e.id,
            t: e.t,
            same: e.same,
            cut_ok: e.cut_ok,
            cut_with_line: e.cut_with_line,
            note: e.note,
        });
    }
    let fewer = Surface {
        name: words.name,
        entries: fewer.leak(),
        plurals: words.plurals,
    };
    let found = unfilled(&fewer, &en);
    // (the footer's "missed {0}" reads the orphaned "missed ·" too)
    assert!(
        found
            .iter()
            .any(|f| f.starts_with("MISSED_COUNT: \"missed · 0\"")),
        "{found:?}"
    );
    let (wide, missing) = hosts_hint_missing(l, &en, &there);
    assert!(wide > 0 && missing.is_empty(), "{wide}: {missing:?}");
    // its negative: a language that never draws the hint is found at every one of those places
    let label = daneel_i18n::panelview::HOSTS_LABEL.of(l);
    let dropped: Vec<Place> = there
        .iter()
        .map(|(f, bare, place)| (f.replace(label, ""), bare.clone(), place.clone()))
        .collect();
    let (again, missing) = hosts_hint_missing(l, &en, &dropped);
    assert!(again == wide && missing.len() == wide, "{again} {wide}");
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
    let states = setup_states();
    golden(
        "setup-64x24",
        states
            .iter()
            .find(|s| s.0 == "step 2 left out, one file")
            .expect("the state")
            .1
            .render(64, 24),
    );
    let states = new_session_states();
    let d = &states
        .iter()
        .find(|s| s.0 == "other at Folder in ~/src/")
        .expect("the state");
    golden(
        "new-session-64x24",
        d.1.render(&d.2, d.3.as_deref(), 64, 24),
    );
    daneel_i18n::set(Lang::En);
}
