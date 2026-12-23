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
const VALUES: [&str; 15] = [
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
    let n = frame.matches(form).count();
    if n == 0 {
        return 0;
    }
    let longer = all
        .iter()
        .map(|(_, _, g)| g.as_str())
        .chain(DATA)
        .filter(|g| g.len() > form.len() && g.contains(form));
    let inside: usize = longer
        .map(|g| frame.matches(g).count() * g.matches(form).count())
        .sum();
    n.saturating_sub(inside)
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
    let (en_forms, forms_there) = (forms(s, Lang::En), forms(s, l));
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
}
