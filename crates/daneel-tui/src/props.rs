//! Properties of the panel, the palette and the rename editor: random keys, pastes, answers, messages and sizes. Each one was made to find a
//! bug that once shipped, and did so with its fix reverted (log of the commit that added them): c02b1c8 (Enter after Home on the first row),
//! 2b05728 (a message in a popup under 48 columns overflowed), e157761 (Enter on the unchanged name renamed).

use crate::model::{Own, Panel, Then};
use crate::palette::{Kind, Palette};
use crate::recent::Uses;
use crate::rename::{Done, Rename};
use daneel_client::panel::{Answer, HostPanes, from_wire};
use daneel_core::keymap::Keymap;
use daneel_core::state::{AgentState, Block};
use daneel_lab::prop::{Rng, check};
use daneel_term::{Frame, Key};

const HOSTS: &str = include_str!("../../../tests/fixtures/panel.json");
const NOW: i64 = 1_800_000_000;
/// Measured (debug build, on a laptop): 2000 cases took 7.3 s for the panel, 10.5 s for the palette, 0.03 s for rename; with each fix reverted the
/// bug was found at case 2 (panel), 150 (palette) and 1 (rename). The seeds that found them run first, whatever the count.
const CASES: u64 = 500;

fn hosts() -> Vec<HostPanes> {
    match from_wire(&daneel_json::parse(HOSTS).expect("JSON")) {
        Some(Answer::Hosts(h)) => h,
        _ => panic!("the fixture is a list of hosts"),
    }
}

/// What the service may say next: the fixture with hosts and panes dropped, states shuffled and asks snoozed, or no list at all.
fn answer(seed: u64) -> Answer {
    let mut r = Rng::new(seed);
    match r.below(10) {
        0 => return Answer::NoService,
        1 => return Answer::OtherConfig,
        _ => {}
    }
    let states = [
        None,
        Some(AgentState::Idle),
        Some(AgentState::Working),
        Some(AgentState::Done),
        Some(AgentState::Error),
        Some(AgentState::Blocked(Block::Unspecified)),
    ];
    let mut hs = hosts();
    hs.retain(|_| r.below(5) != 0);
    for h in &mut hs {
        h.panes.retain(|_| r.below(4) != 0);
        for p in &mut h.panes {
            if r.below(3) == 0 {
                p.state = *r.pick(&states);
            }
            p.snoozed = if r.below(4) == 0 { NOW + 600 } else { 0 };
        }
    }
    Answer::Hosts(hs)
}

/// The size asked for. Its rows cannot be of another width (Frame::row), so what this mostly proves is that drawing did not panic.
fn rows_fit(f: &Frame, w: usize, h: usize) -> Result<(), String> {
    if f.width() != w || f.height() != h {
        return Err(format!("{w}x{h} drawn as {}x{}", f.width(), f.height()));
    }
    Ok(())
}

fn key(r: &mut Rng, of: &[Key], letters: &str) -> Key {
    if r.below(3) == 0 {
        let cs: Vec<char> = letters.chars().collect();
        Key::Char(*r.pick(&cs))
    } else {
        *r.pick(of)
    }
}

const MOVES: [Key; 14] = [
    Key::Up,
    Key::Down,
    Key::Home,
    Key::End,
    Key::PageUp,
    Key::PageDown,
    Key::Tab,
    Key::BackTab,
    Key::Enter,
    Key::Esc,
    Key::Backspace,
    Key::Left,
    Key::Right,
    Key::Ctrl('u'),
];

#[derive(Clone, Debug)]
enum Step {
    Key(Key),
    Paste(String),
    News(u64),
    Size(usize, usize),
    Say(usize),
}

const SAID: [&str; 3] = [
    "that pane is gone",
    "the service is not running: daneel client run",
    "x",
];

fn steps(r: &mut Rng, letters: &str, news: bool) -> Vec<Step> {
    let mut v = vec![Step::Size(r.range(1, 200), r.range(1, 60))];
    if news {
        v.push(Step::News(r.word()));
    }
    for _ in 0..r.range(0, 40) {
        v.push(match r.below(12) {
            0 if news => Step::News(r.word()),
            1 => Step::Size(r.range(1, 200), r.range(1, 60)),
            2 => Step::Paste(
                ["web", "a\tb\nc", "#[bg=red]", "日本語"][r.below(4) as usize].to_owned(),
            ),
            3 => Step::Say(r.below(SAID.len() as u64) as usize),
            _ => Step::Key(key(r, &MOVES, letters)),
        });
    }
    v
}

/// After each step, drawn at the size of the moment: every row as wide as asked, the selected line among the lines; in sight unless moved
/// past an edge, and when it is in sight, not marked as past one (the next Enter opens it: c02b1c8).
#[test]
fn panel() {
    check(
        "panel",
        &[0xdaa6_6d2c_7ddf_743f],
        CASES,
        |r| steps(r, "jkgG/?sz abweb>@#.vrYXcm", true),
        |steps| {
            let mut p = Panel::new(
                Keymap::preset("default").expect("there is one"),
                Own {
                    name: Some("host-a".to_owned()),
                    home: None,
                },
            );
            let (mut w, mut h) = (80, 24);
            for s in steps {
                let own = p.acted.is_some();
                let (on, missed) = (p.cur.on().cloned(), p.missed_cur.on().cloned());
                match s {
                    Step::Key(k) => drop(p.key(*k)),
                    Step::Paste(t) => p.paste(t),
                    Step::News(seed) => p.news(answer(*seed), NOW),
                    Step::Size(a, b) => (w, h) = (*a, *b),
                    Step::Say(_) => p.say("this machine does not answer"),
                }
                // R6: a cursor is on its item, and news that puts another one there says so
                if !p.cursors_hold() {
                    return Err("a cursor's item is not the one at its index".to_owned());
                }
                if matches!(s, Step::News(_)) {
                    let slid = on.is_some() && p.cur.on() != on.as_ref();
                    if slid && !own && !p.cur.slid() {
                        return Err("news put another pane under the cursor, silently".to_owned());
                    }
                    let slid = missed.is_some() && p.missed_cur.on() != missed.as_ref();
                    if p.missed_open && slid && !p.missed_cur.slid() {
                        return Err("news put another entry under the cursor, silently".to_owned());
                    }
                }
                let f = p.render(w, h);
                rows_fit(&f, w, h)?;
                // too small to draw a list (board 44): only why
                if p.help || p.lines.is_empty() || crate::view::too_small(w, h) {
                    continue;
                }
                if p.cur.at() >= p.lines.len() {
                    return Err(format!("line {} selected of {}", p.cur.at(), p.lines.len()));
                }
                let body = p.page;
                let more = p.detail_rows(body, w);
                // in screen rows: a queue row under 56 columns is two (board 48)
                let start = p.line_offset(p.cur.at(), w);
                let seen =
                    start >= p.top && start + p.line_height(p.cur.at(), w) + more <= p.top + body;
                if !p.beyond && !seen {
                    return Err(format!(
                        "line {} selected, lines {}..{} shown",
                        p.cur.at(),
                        p.top,
                        p.top + body
                    ));
                }
                if p.beyond && seen {
                    return Err(format!(
                        "line {} is in sight and marked as past an edge: Enter would not open it",
                        p.cur.at()
                    ));
                }
            }
            // What the marks above are for: Enter on a pane in sight opens it, or says why not (the bug of c02b1c8 was a silent Enter).
            let body = p.page;
            let more = p.detail_rows(body, w);
            let start = p.line_offset(p.cur.at(), w);
            let seen =
                start >= p.top && start + p.line_height(p.cur.at(), w) + more <= p.top + body;
            // in the row menu and its rename line Enter is theirs
            if !p.help
                && !crate::view::too_small(w, h)
                && !p.typing
                && p.menu.is_none()
                && p.renaming.is_none()
                && seen
                && p.selected().is_some()
                && p.key(Key::Enter) == Then::Stay
                && p.message.is_none()
            {
                return Err(format!(
                    "Enter on line {}, in sight, did nothing",
                    p.cur.at()
                ));
            }
            Ok(())
        },
    );
}

/// After each step, drawn at the size of the moment, whatever was said (2b05728); the selected item among those shown; `>`, `#`, `@`
/// show only their kind.
#[test]
fn palette() {
    let keys = vec![
        ("a".to_owned(), "client.next"),
        ("g".to_owned(), "panel.show"),
    ];
    check(
        "palette",
        &[0x52b8_cc6a_14ef_3063],
        CASES,
        |r| steps(r, ">#@ abhost-webnext", true),
        |steps| {
            let mut p = Palette::new(
                Uses::default(),
                keys.clone(),
                Some("host-a".to_owned()),
                None,
                NOW,
            );
            let (mut w, mut h) = (80, 24);
            for s in steps {
                let on = p.cur.on().cloned();
                match s {
                    Step::Key(k) => drop(p.key(*k)),
                    Step::Paste(t) => p.paste(t),
                    Step::News(seed) => match answer(*seed) {
                        Answer::Hosts(hs) => p.news(&hs),
                        _ => p.no_hosts("the service is not running: daneel client run"),
                    },
                    Step::Size(a, b) => (w, h) = (*a, *b),
                    Step::Say(i) => p.say(SAID[*i]),
                }
                let f = p.render(w, h);
                rows_fit(&f, w, h)?;
                let there = p.shown.get(p.cur.at()).map(|s| &p.items[s.1].id);
                if there.is_some() && there != p.cur.on().map(|on| &on.id) {
                    return Err("the cursor's item is not the one at its index".to_owned());
                }
                // the same tab, or the same pane of it: an agent that began in it is another item, and one that ended has left its tab
                let same = |now: &crate::palette::Known, on: &crate::palette::Known| {
                    (now.id == on.id && !on.agent)
                        || ((now.id == on.id || (!on.of.is_empty() && now.of == on.of))
                            && now.pane == on.pane)
                };
                let slid = on
                    .as_ref()
                    .is_some_and(|on| !p.cur.on().is_some_and(|now| same(now, on)));
                if matches!(s, Step::News(_)) && slid && !p.cur.slid() {
                    return Err("news put another item under the cursor, silently".to_owned());
                }
                if !p.shown.is_empty() && p.cur.at() >= p.shown.len() {
                    return Err(format!("item {} selected of {}", p.cur.at(), p.shown.len()));
                }
                let only = match p.needle.chars().next() {
                    Some('>') => Some(Kind::Action),
                    Some('#') => Some(Kind::Session),
                    Some('@') => Some(Kind::Host),
                    _ => None,
                };
                if let Some(k) = only
                    && let Some(s) = p.shown.iter().find(|s| p.items[s.1].kind != k)
                {
                    return Err(format!(
                        "{:?} shows {:?} {:?}",
                        p.needle, p.items[s.1].kind, p.items[s.1].label
                    ));
                }
            }
            Ok(())
        },
    );
}

const NAMES: [&str; 5] = [
    "web",
    "",
    "a b",
    "日本語",
    "nnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnn",
];

/// Any keys but Enter and Escape, then: drawn at any width with every row as wide; Escape keeps the name; Enter saves only a name that
/// is not blank and not the old one (e157761: saving it unchanged also stops tmux from naming the tab after its program).
#[test]
fn rename() {
    const EDIT: [Key; 8] = [
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::Backspace,
        Key::Up,
        Key::Tab,
        Key::Ctrl('u'),
    ];
    check(
        "rename",
        &[0x3c6e_f372_fe94_f82a],
        4 * CASES,
        |r| {
            let mut v = vec![
                Step::Say(r.below(NAMES.len() as u64) as usize),
                Step::Size(r.range(1, 200), 1),
            ];
            for _ in 0..r.range(0, 12) {
                v.push(match r.below(8) {
                    0 => Step::Paste(
                        ["web", "a\nb", "#{pane_id}", "日本"][r.below(4) as usize].to_owned(),
                    ),
                    _ => Step::Key(key(r, &EDIT, "webn 2日")),
                });
            }
            v
        },
        |steps| {
            let made = || {
                let mut name = "web";
                let mut w = 80;
                for s in steps {
                    match s {
                        Step::Say(i) => name = NAMES[*i],
                        Step::Size(a, _) => w = *a,
                        _ => {}
                    }
                }
                let mut r = Rename::new("2 x", name);
                for s in steps {
                    match s {
                        Step::Key(k) => assert_eq!(r.key(*k), None, "{k:?} ends nothing"),
                        Step::Paste(t) => r.paste(t),
                        _ => {}
                    }
                }
                (r, name, w)
            };
            let (r, name, w) = made();
            rows_fit(&r.render(w), w, 1)?;
            let (mut r, _, _) = made();
            if r.key(Key::Esc) != Some(Done::Cancel) {
                return Err("Escape saved".to_owned());
            }
            let (mut r, _, _) = made();
            let text = r.text();
            let want = if text.trim().is_empty() || text == Rename::new("2 x", name).text() {
                Done::Cancel
            } else {
                Done::Save(text.clone())
            };
            match r.key(Key::Enter) {
                Some(d) if d == want => Ok(()),
                got => Err(format!(
                    "Enter on {text:?} (was {name:?}) gave {got:?}, not {want:?}"
                )),
            }
        },
    );
}

/// The hostile names of daneel_lab (tests/hostile.rs), raw, as if nothing had cleaned them on the way: in every pane's text, in what is
/// typed and pasted, and as the name to rename. No cell may hold what acts on a terminal or reorders text, at any size.
#[test]
fn hostile_text_is_drawn_as_text() {
    let corpus = daneel_lab::hostile(std::path::Path::new("/nonexistent/canary"));
    let clean = |f: &Frame, what: &str| {
        for y in 0..f.height() {
            // '\0' is the frame's own mark for the second half of a wide character, never drawn (frame.rs).
            if let Some(c) = f
                .row(y)
                .iter()
                .find(|c| c.ch != '\0' && daneel_lab::acts(c.ch))
            {
                panic!("{what}: {:?} in row {y}", c.ch);
            }
        }
    };
    for s in &corpus {
        let mut hs = hosts();
        for h in &mut hs {
            for p in &mut h.panes {
                for f in [
                    &mut p.session,
                    &mut p.window_name,
                    &mut p.command,
                    &mut p.path,
                    &mut p.title,
                ] {
                    f.clone_from(s);
                }
            }
            // and an ended session's text, the E list's (audit: it was not under this guard)
            h.ended.push(daneel_client::panel::Ended {
                id: daneel_client::SessionId::parse("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3")
                    .expect("an id"),
                window_name: s.clone(),
                path: s.clone(),
                at: NOW,
                group: None,
            });
        }
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: Some("host-a".to_owned()),
                home: None,
            },
        );
        p.news(Answer::Hosts(hs.clone()), NOW);
        let mut q = Palette::new(
            Uses::default(),
            Vec::new(),
            Some("host-a".to_owned()),
            None,
            NOW,
        );
        q.news(&hs);
        q.paste(s);
        for (w, h) in [(30, 10), (64, 24), (120, 40)] {
            clean(&p.render(w, h), "panel");
            clean(&q.render(w, h), "palette");
            let mut r = Rename::new("2 x", s);
            clean(&r.render(w), "rename");
            r.paste(s);
            clean(&r.render(w), "rename, pasted");
        }
        p.key(Key::Char('E'));
        assert!(
            p.ended_open && !p.ended_rows.is_empty(),
            "the ended list is open, with the hostile entries"
        );
        for (w, h) in [(30, 10), (45, 20), (120, 40)] {
            clean(&p.render(w, h), "ended list");
        }
        p.key(Key::Esc);
        p.key(Key::Char('/'));
        p.paste(s);
        clean(&p.render(64, 24), "panel, filtered");
    }
}

/// The configuration's files as somebody else may leave them: some hosts of five, in any order, and some fields.
fn files(seed: u64) -> Vec<daneel_core::config::Explained> {
    use crate::settings::tests::ex;
    let mut r = Rng::new(seed);
    let mut names = vec!["host-a", "host-b", "host-c", "host-d", "host-e"];
    let mut v = Vec::new();
    while !names.is_empty() {
        let h = names.swap_remove(r.below(names.len() as u64) as usize);
        if r.below(3) != 0 {
            let to = Some(daneel_json::Value::Str(h.to_owned()));
            v.push(ex(&format!("hosts.{h}.ssh"), to, &["config.toml"]));
        }
    }
    for k in [
        "poll.interval_ms",
        "ssh.connect_timeout_ms",
        "bar.clock",
        "bar.rows_max",
        "theme.name",
        "mouse.right_click_menu",
    ] {
        if r.below(4) != 0 {
            v.push(ex(k, None, &[]));
        }
    }
    v
}

/// Audit of R6: the settings had no random sequence, and that is where the false stops were. After each step the cursor's item is the one at its
/// row; files that somebody else changed never put another one there silently; another section or search is a list where nothing slid.
#[test]
fn settings() {
    use crate::settings::{Section, Settings, tests};
    use daneel_core::config::keys::Scope;
    check(
        "settings",
        &[],
        CASES,
        |r| steps(r, "//ZZZXXXAAAAAuUEyIDK+ hostbarclock.12", true),
        |steps| {
            let mut s = Settings::new(files(1), Vec::new(), Section::Hosts);
            let mut r = Rng::new(steps.len() as u64);
            // what a single key at random seldom gets to: one's own removals, applied, in the table and in a search
            let whole = |step: &Step| {
                let keys = |ks: &str| {
                    ks.chars()
                        .map(|c| Step::Key(Key::Char(c)))
                        .collect::<Vec<_>>()
                };
                let find = || vec![Step::Key(Key::Char('/')), Step::Paste("日本語".to_owned())];
                let esc = || vec![Step::Key(Key::Esc)];
                match step {
                    Step::Size(n, _) => match n % 4 {
                        0 => keys("ZA"),
                        1 => keys("XA"),
                        2 => [find(), keys("ZA"), esc()].concat(),
                        _ => [keys("X"), find(), keys("A"), esc()].concat(),
                    },
                    s => vec![s.clone()],
                }
            };
            for step in &steps.iter().flat_map(whole).collect::<Vec<_>>() {
                let (on, section, was_slid) =
                    (s.cursor().on().cloned(), s.section, s.cursor().slid());
                let (searched, nothing) = tests::searching(&s);
                // whether files were read, and whether what went then went by one's own hand
                let mut read = None;
                let mut key = None;
                match step {
                    Step::Key(k) => {
                        s.said = None;
                        key = Some(*k);
                        if s.key(*k) == Some(crate::settings::Ask::Apply) {
                            read = Some((
                                s.cursor().on().cloned(),
                                tests::undoing(&s, s.cursor().on()),
                            ));
                            let all = [Scope::Shared, Scope::Machine, Scope::Local];
                            let mut now = files(r.word());
                            now.retain(|e| !tests::taken(&s, &e.key));
                            s.applied(&all, None, Some(now));
                        }
                    }
                    // what a search finds: a host's keys, one key, nothing
                    Step::Paste(t) => {
                        let to = match t.as_str() {
                            "web" => "hosts.",
                            "日本語" => "hosts.host-b.ssh",
                            t => t,
                        };
                        s.paste(to);
                        s.key(Key::Enter);
                    }
                    Step::News(seed) if seed % 2 == 0 => {
                        s.set_order(vec!["host-c".to_owned(), "host-a".to_owned()]);
                    }
                    Step::News(seed) => {
                        read = Some((on.clone(), tests::undoing(&s, on.as_ref())));
                        s.applied(&[], None, Some(files(*seed)));
                    }
                    Step::Size(..) | Step::Say(_) => {}
                }
                if !s.cursor_holds() {
                    return Err(format!(
                        "row {} is not the cursor's {:?}",
                        s.row(),
                        s.cursor()
                    ));
                }
                let slid = s.cursor().slid();
                if let Some((on, own)) = &read {
                    let moved = on.is_some() && !tests::same(s.cursor().on(), on.as_ref());
                    if moved && !own && !slid {
                        return Err(format!(
                            "the files put {:?} under the cursor for {on:?}, silently",
                            s.cursor().on()
                        ));
                    }
                    if on.is_some() && slid && !was_slid && (*own || !moved) {
                        return Err(format!(
                            "the next key is stopped, and {on:?} went by one's own hand or is there"
                        ));
                    }
                } else if slid && !was_slid && !matches!(step, Step::News(_)) {
                    return Err(format!(
                        "{step:?} is one's own, and the next key is stopped"
                    ));
                }
                if s.section != section && slid {
                    return Err("another section, and its first key is stopped".to_owned());
                }
                if key.is_some() && !was_slid && s.said.as_deref() == Some(crate::model::SLID) {
                    return Err(format!("{key:?} was stopped, and nothing had slid"));
                }
                let ended = searched && !tests::searching(&s).0;
                if ended && key == Some(Key::Esc) && nothing && s.row() != 0 {
                    return Err(format!(
                        "the end of a search that shows nothing is at row {}",
                        s.row()
                    ));
                }
            }
            Ok(())
        },
    );
}

/// R6 again, for the list of missed ones: panel.json, which the panel's sequence has, has none.
#[test]
fn missed() {
    const MISSED: &str = include_str!("../../../tests/fixtures/panel-missed.json");
    let all = || match from_wire(&daneel_json::parse(MISSED).expect("JSON")) {
        Some(Answer::Hosts(h)) => h,
        _ => panic!("the fixture is a list of hosts"),
    };
    check(
        "missed",
        &[],
        CASES,
        |r| steps(r, "jkgGNN", true),
        |steps| {
            let own = Own {
                name: Some("host-a".to_owned()),
                home: None,
            };
            let mut p = Panel::new(Keymap::preset("default").expect("there is one"), own);
            p.news(Answer::Hosts(all()), NOW);
            p.key(Key::Char('N'));
            for s in steps {
                let (open, on, slid) = (
                    p.missed_open,
                    p.missed_cur.on().cloned(),
                    p.missed_cur.slid(),
                );
                p.message = None;
                match s {
                    Step::Key(k) => drop(p.key(*k)),
                    Step::News(seed) => {
                        let mut r = Rng::new(*seed);
                        let mut hs = all();
                        for h in &mut hs {
                            h.missed.retain(|_| r.below(3) == 0);
                        }
                        p.news(Answer::Hosts(hs), NOW);
                    }
                    Step::Paste(_) | Step::Size(..) | Step::Say(_) => {}
                }
                if !p.cursors_hold() {
                    return Err("a cursor's item is not the one at its index".to_owned());
                }
                let moved = on.is_some() && p.missed_cur.on() != on.as_ref();
                if open && moved && matches!(s, Step::News(_)) && !p.missed_cur.slid() {
                    return Err("news put another entry under the cursor, silently".to_owned());
                }
                if open && !slid && p.message.as_deref() == Some(crate::model::SLID) {
                    return Err(format!("{s:?} was stopped, and nothing had slid"));
                }
            }
            Ok(())
        },
    );
}
