//! A language's own drawing, for golden_es.rs and golden_pl.rs: each is a test binary of its own with one test, as the language is
//! process-wide (daneel_i18n::set) and golden.rs draws English in parallel tests.

use daneel_client::panel::from_wire;
use daneel_core::keymap::Keymap;
use daneel_i18n::{Lang, Surface};
use daneel_lab::{check_golden, frame_text};
use daneel_term::{Frame, Key};
use daneel_tui::{Own, Panel};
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
const COUNTS: [u64; 6] = [0, 1, 2, 3, 4, 6];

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
        for (p, ((g, gbare, place), (f, bare, _))) in there.iter().zip(en).enumerate() {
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
