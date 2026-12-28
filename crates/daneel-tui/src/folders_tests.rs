//! Groups in the panel: folders (this machine's first), `o` and Enter to fold, `group:NAME` in the filter, panel.groups off.

use crate::model::{Line, Own, Panel, Then};
use daneel_client::group::GroupLook;
use daneel_client::panel::from_wire;
use daneel_core::keymap::Keymap;
use daneel_term::Key;

pub(crate) fn pane(id: u32, name: &str, state: &str, group: Option<&str>) -> String {
    let group = group.map_or(String::new(), |g| format!(r#","group":"{g}""#));
    format!(
        r#"{{"session":"s","window":{id},"window_id":{id},"pane_id":{id},"window_name":"{name}","command":"claude","state":{state},"path":"/srv/example/{name}","title":"","activity":5{group}}}"#
    )
}

/// A host that has not answered for 15 minutes (off: `stale.after` is 10), its last panes kept.
fn away(name: &str, panes: &[String]) -> String {
    format!(
        r#"{{"host":"{name}","ok":false,"current":true,"error":{{"code":"host_timeout","message":"no answer"}},"age_ms":900000,"server":{{"pid":3,"start_time":4}},"panes":[{}]}}"#,
        panes.join(",")
    )
}

/// host-b: db working in infra, front working in web (a group only it has), logs working in none; host-a (here): api done and deploy working in
/// infra, notes in none; host-c, not reached: cache working in infra, old asking in none.
pub(crate) fn remote_answer() -> String {
    format!(
        r#"{{"hosts":[{},{},{}]}}"#,
        host(
            "host-b",
            &[
                pane(3, "db", r#""working""#, Some("infra")),
                pane(4, "front", r#""working""#, Some("web")),
                pane(5, "logs", r#""working""#, None),
            ]
        ),
        host(
            "host-a",
            &[
                pane(1, "api", r#""done""#, Some("infra")),
                pane(2, "deploy", r#""working""#, Some("infra")),
                pane(6, "notes", r#""working""#, None),
            ]
        ),
        away(
            "host-c",
            &[
                pane(7, "cache", r#""working""#, Some("infra")),
                pane(8, "old", r#""blocked""#, None),
            ]
        ),
    )
}

pub(crate) fn host(name: &str, panes: &[String]) -> String {
    format!(
        r#"{{"host":"{name}","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{}]}}"#,
        panes.join(",")
    )
}

/// host-a (this machine): api done in infra, deploy working in infra, notes working in none; host-b: db working in infra, front working in web.
pub(crate) fn answer() -> String {
    format!(
        r#"{{"hosts":[{},{}]}}"#,
        host(
            "host-b",
            &[
                pane(3, "db", r#""working""#, Some("infra")),
                pane(4, "front", r#""working""#, Some("web")),
            ]
        ),
        host(
            "host-a",
            &[
                pane(1, "api", r#""done""#, Some("infra")),
                pane(2, "deploy", r#""working""#, Some("infra")),
                pane(6, "notes", r#""working""#, None),
            ]
        ),
    )
}

pub(crate) fn panel(answer: &str) -> Panel {
    let mut p = Panel::new(
        Keymap::preset("default").expect("there is one"),
        Own {
            name: Some("host-a".to_owned()),
            home: None,
        },
    );
    p.news(
        from_wire(&daneel_json::parse(answer).expect("JSON")).expect("an answer"),
        0,
    );
    p
}

/// Each line as a word: folders by name, rows by window name, headings by host.
pub(crate) fn shape(p: &Panel) -> Vec<String> {
    p.lines
        .iter()
        .map(|l| match *l {
            Line::Folder(i) if p.folders[i].machine.is_some() => {
                format!("[@{}]", p.folders[i].name)
            }
            Line::Folder(i) => format!("[{}]", p.folders[i].name),
            Line::Pane { host, pane, .. } => p.hosts[host].panes[pane].window_name.clone(),
            Line::Host(h) => format!("<{}>", p.hosts[h].name),
            Line::Waiting(_) => "NEED".to_owned(),
            Line::Blank => "-".to_owned(),
            _ => "?".to_owned(),
        })
        .collect()
}

pub(crate) fn text(p: &mut Panel, w: usize, h: usize) -> String {
    let f = p.render(w, h);
    (0..f.height())
        .map(|y| {
            f.row(y)
                .iter()
                .map(|c| c.ch)
                .collect::<String>()
                .trim_end()
                .to_owned()
                + "\n"
        })
        .collect()
}

fn type_filter(p: &mut Panel, s: &str) {
    p.key(Key::Char('/'));
    for c in s.chars() {
        p.key(Key::Char(c));
    }
    p.key(Key::Enter);
}

pub(crate) fn cursor_on(p: &mut Panel, name: &str) {
    p.key(Key::Home);
    for _ in 0..p.lines.len() {
        let on = match p.lines.get(p.cur.at()) {
            Some(Line::Pane { host, pane, .. }) => p.hosts[*host].panes[*pane].window_name == name,
            Some(Line::Folder(i)) => p.folders[*i].name == name,
            _ => false,
        };
        if on {
            return;
        }
        p.key(Key::Down);
    }
    panic!("no row {name}: {:?}", shape(p));
}

/// A group's rows stand under its folder, this machine's rows first and its folders first; NEED YOU keeps its own and says their group; rows of
/// no group stay under their host.
#[test]
fn a_groups_rows_stand_under_its_folder_this_machine_first() {
    let mut p = panel(&answer());
    assert_eq!(
        shape(&p),
        [
            "NEED", "api", "-", "[infra]", "deploy", "db", "[web]", "front", "<host-b>",
            "<host-a>", "notes"
        ]
    );
    let t = text(&mut p, 100, 20);
    assert!(
        t.contains(" ▾ infra · host-a, host-b · 1 in NEED YOU"),
        "{t}"
    );
    assert!(t.contains(" ▾ web · host-b"), "{t}");
    // under a folder each row says its machine
    assert!(t.contains("host-b 3 db"), "{t}");
    // NEED YOU's row ends with its group
    let api = t.lines().find(|l| l.contains(" api")).expect("api's row");
    assert!(api.contains("▸infra"), "{api}");
    // the folder's counts: two working
    let infra = t.lines().find(|l| l.contains("▾ infra")).expect("infra");
    assert!(infra.trim_end().ends_with("✓1 ⧗2"), "{infra}");
    // the filter's hint names group:NAME where there are groups
    assert!(t.contains("group:NAME"), "{t}");
    // with no group at all it is as before
    let mut plain = panel(
        &answer()
            .replace(r#","group":"infra""#, "")
            .replace(r#","group":"web""#, ""),
    );
    assert!(!shape(&plain).iter().any(|l| l.starts_with('[')));
    assert!(!text(&mut plain, 100, 20).contains("group:NAME"));
}

/// `o` folds the folder of the row under the cursor, the cursor going to the folder; Enter on a folder unfolds it; the fold is asked of the bar
/// (`Then::Fold`). Negative: Enter on a row is still Open, never a fold.
#[test]
fn o_and_enter_fold_and_unfold() {
    let mut p = panel(&answer());
    cursor_on(&mut p, "db");
    assert_eq!(
        p.key(Key::Char('o')),
        Then::Fold {
            name: "infra".to_owned(),
            folded: true
        }
    );
    assert_eq!(
        shape(&p),
        [
            "NEED", "api", "-", "[infra]", "[web]", "front", "<host-b>", "<host-a>", "notes"
        ]
    );
    assert!(
        matches!(p.lines[p.cur.at()], Line::Folder(_)),
        "{:?}",
        shape(&p)
    );
    let t = text(&mut p, 100, 20);
    assert!(
        t.contains("▸ infra · host-a, host-b · folded · 1 in NEED YOU"),
        "{t}"
    );
    // folded rows are still counted as listed: the filter's "N of M"
    assert_eq!(p.counted, (5, 5));
    // a news that says the same keeps it folded (the wish, then the look)
    p.group_looks(vec![GroupLook {
        name: "infra".to_owned(),
        slot: 3,
        folded: true,
        pinned: false,
    }]);
    p.news(
        from_wire(&daneel_json::parse(&answer()).expect("JSON")).expect("an answer"),
        0,
    );
    assert!(!shape(&p).contains(&"deploy".to_owned()));
    assert_eq!(p.folders[0].slot, 3);
    assert_eq!(
        p.key(Key::Enter),
        Then::Fold {
            name: "infra".to_owned(),
            folded: false
        }
    );
    assert!(shape(&p).contains(&"deploy".to_owned()));
    // a row of no group says so
    cursor_on(&mut p, "notes");
    assert_eq!(p.key(Key::Char('o')), Then::Stay);
    assert!(text(&mut p, 100, 20).contains("this row is in no group"));
    // Enter on a row opens it
    cursor_on(&mut p, "front");
    assert!(!matches!(p.key(Key::Enter), Then::Fold { .. }));
}

/// The look of a group folded on the bar folds its folder from the start; what `o` asked for wins over a look that has not caught up yet.
#[test]
fn a_folded_look_folds_the_folder() {
    let mut p = Panel::new(
        Keymap::preset("default").expect("there is one"),
        Own {
            name: Some("host-a".to_owned()),
            home: None,
        },
    );
    p.group_looks(vec![GroupLook {
        name: "web".to_owned(),
        slot: 5,
        folded: true,
        pinned: false,
    }]);
    p.news(
        from_wire(&daneel_json::parse(&answer()).expect("JSON")).expect("an answer"),
        0,
    );
    assert_eq!(
        shape(&p),
        [
            "NEED", "api", "-", "[infra]", "deploy", "db", "[web]", "<host-b>", "<host-a>", "notes"
        ]
    );
    cursor_on(&mut p, "web");
    p.key(Key::Char('o'));
    p.news(
        from_wire(&daneel_json::parse(&answer()).expect("JSON")).expect("an answer"),
        0,
    );
    assert!(shape(&p).contains(&"front".to_owned()), "{:?}", shape(&p));
}

/// `group:NAME` keeps that group's rows, NEED YOU's too, whatever the case; the name is whole (`group:inf` is none); text before it narrows
/// further; a plain word finds a group's rows by its name.
#[test]
fn group_name_in_the_filter_keeps_that_groups_rows() {
    let mut p = panel(&answer());
    type_filter(&mut p, "group:infra");
    assert_eq!(shape(&p), ["NEED", "api", "-", "[infra]", "deploy", "db"]);
    p.key(Key::Esc);
    type_filter(&mut p, "group:INFRA");
    assert_eq!(shape(&p), ["NEED", "api", "-", "[infra]", "deploy", "db"]);
    p.key(Key::Esc);
    type_filter(&mut p, "group:inf");
    assert!(
        !shape(&p)
            .iter()
            .any(|l| ["api", "deploy", "db", "front", "notes"].contains(&l.as_str()))
    );
    p.key(Key::Esc);
    type_filter(&mut p, "db group:infra");
    assert_eq!(shape(&p), ["[infra]", "db"]);
    p.key(Key::Esc);
    type_filter(&mut p, "web");
    assert_eq!(shape(&p), ["[web]", "front"]);
    p.key(Key::Esc);
    // `group:` alone keeps any
    type_filter(&mut p, "group:");
    assert!(shape(&p).contains(&"notes".to_owned()));
    assert_eq!(
        crate::model::filter_parts("a group:two words"),
        ("a".to_owned(), Some("two words".to_owned()))
    );
    // not a word of its own: text, not the group's key
    assert_eq!(
        crate::model::filter_parts("xgroup:a"),
        ("xgroup:a".to_owned(), None)
    );
}

/// Tab goes from folder to folder as from host to host.
#[test]
fn tab_goes_folder_to_folder() {
    let mut p = panel(&answer());
    cursor_on(&mut p, "api");
    p.key(Key::Tab);
    assert!(
        matches!(p.lines[p.cur.at()], Line::Folder(0)),
        "{:?}",
        shape(&p)
    );
    p.key(Key::Tab);
    assert!(
        matches!(p.lines[p.cur.at()], Line::Folder(1)),
        "{:?}",
        shape(&p)
    );
    p.key(Key::Tab);
    cursor_is(&p, "notes");
    p.key(Key::BackTab);
    assert!(
        matches!(p.lines[p.cur.at()], Line::Folder(1)),
        "{:?}",
        shape(&p)
    );
}

fn cursor_is(p: &Panel, name: &str) {
    match p.lines.get(p.cur.at()) {
        Some(Line::Pane { host, pane, .. }) => {
            assert_eq!(p.hosts[*host].panes[*pane].window_name, name)
        }
        other => panic!("{other:?}"),
    }
}

/// panel.groups off: no folder, every row under its host as before; `o` says why.
#[test]
fn with_groups_off_every_row_is_under_its_host() {
    let mut p = panel(&answer());
    p.groups_on(false);
    assert_eq!(
        shape(&p),
        [
            "NEED", "api", "-", "<host-b>", "db", "front", "<host-a>", "deploy", "notes"
        ]
    );
    cursor_on(&mut p, "deploy");
    assert_eq!(p.key(Key::Char('o')), Then::Stay);
    assert!(text(&mut p, 100, 20).contains("panel.groups is off"));
    // group:NAME still filters
    type_filter(&mut p, "group:web");
    assert_eq!(shape(&p), ["<host-b>", "front"]);
}

/// Another machine's rows stand in their group's folder beside this machine's, a group only another machine has comes after this machine's,
/// and another machine's rows in no group stand in a folder of its own, after the groups; this machine's rows in no group stay under its
/// heading. A machine not reached keeps its rows there, dim, "not reached" where the age goes, and they are not counted as live. Negative: the
/// counts of infra would be ⧗3 with host-c's cache counted.
#[test]
fn another_machines_rows_stand_in_their_groups_and_its_own_folder() {
    let mut p = panel(&remote_answer());
    assert_eq!(
        shape(&p),
        [
            "NEED",
            "api",
            "-",
            "[infra]",
            "deploy",
            "db",
            "cache",
            "[web]",
            "front",
            "[@host-b]",
            "logs",
            "[@host-c]",
            "old",
            "<host-a>",
            "notes"
        ]
    );
    let t = text(&mut p, 120, 40);
    let line = |what: &str| {
        t.lines()
            .find(|l| l.contains(what))
            .unwrap_or_else(|| panic!("no {what}: {t}"))
            .to_owned()
    };
    let infra = line("▾ infra");
    assert!(
        infra.contains("▾ infra · host-a, host-b, host-c not reached · 1 in NEED YOU"),
        "{infra}"
    );
    // deploy and db work; host-c's cache is not counted
    assert!(infra.trim_end().ends_with("✓1 ⧗2"), "{infra}");
    // a machine's folder says what its heading says; its rows need not say their machine
    assert!(line("▾ host-b").contains("▾ host-b ● · in no group"), "{t}");
    assert!(line(" logs").contains("⧗ 5 logs"), "{t}");
    assert!(line("▾ host-c").contains("off, seen 15m ago"), "{t}");
    // host-c's rows: there, with their last state, and "not reached" where the age goes
    for row in ["7 cache", "8 old"] {
        let l = line(row);
        assert!(l.trim_end().ends_with("not reached"), "{l}");
    }
    assert!(line(" cache").contains("host-c 7 cache"), "{t}");
    assert!(!line(" db").contains("not reached"), "{t}");
    // the selection reaches a machine's rows through its folder: chosen, dim, left out of the door
    cursor_on(&mut p, "host-b");
    p.key(Key::Char('a'));
    assert_eq!(p.chosen.len(), 1);
    assert_eq!(p.chosen_tabs().1, 1);
}

/// One rule for "not reached" and counted (P1's audit, LOW 3): a machine that stopped answering a moment ago, within stale.after, its last
/// answer still counted (stale.counts), is not said not reached anywhere: its rows are counted and say their age; past stale.after they say
/// it and are not counted (the test above). Negative: with the words on health, as before, its folder line and its row said "not reached"
/// while infra counted its row.
#[test]
fn not_reached_is_said_where_rows_are_not_counted() {
    let lately = away("host-c", &[pane(7, "cache", r#""working""#, Some("infra"))])
        .replace("900000", "2000");
    let answer = format!(
        r#"{{"hosts":[{},{lately}]}}"#,
        host("host-a", &[pane(1, "api", r#""done""#, Some("infra"))])
    );
    let mut p = panel(&answer);
    let t = text(&mut p, 120, 40);
    let line = |what: &str| {
        t.lines()
            .find(|l| l.contains(what))
            .unwrap_or_else(|| panic!("no {what}: {t}"))
            .to_owned()
    };
    let infra = line("▾ infra");
    assert!(infra.contains("▾ infra · host-a, host-c"), "{infra}");
    assert!(!infra.contains("not reached"), "{infra}");
    assert!(infra.trim_end().ends_with("✓1 ⧗1"), "{infra}");
    assert!(!line(" cache").contains("not reached"), "{t}");
}

/// `o` on a machine's folder, or on a row of it, folds it here only (nothing for the bar); Enter on it unfolds it; the cursor stays on the
/// folder; Tab goes to it as to any folder.
#[test]
fn a_machines_folder_folds_here() {
    let mut p = panel(&remote_answer());
    cursor_on(&mut p, "logs");
    assert_eq!(p.key(Key::Char('o')), Then::Stay);
    assert!(!shape(&p).contains(&"logs".to_owned()), "{:?}", shape(&p));
    assert!(
        matches!(p.lines[p.cur.at()], Line::Folder(i) if p.folders[i].name == "host-b"),
        "{:?}",
        shape(&p)
    );
    assert!(text(&mut p, 120, 40).contains("▸ host-b ●"));
    // a news keeps it folded
    p.news(
        from_wire(&daneel_json::parse(&remote_answer()).expect("JSON")).expect("an answer"),
        0,
    );
    assert!(!shape(&p).contains(&"logs".to_owned()));
    assert_eq!(p.key(Key::Enter), Then::Stay);
    assert!(shape(&p).contains(&"logs".to_owned()));
    // a group named as a machine is its own folder
    let mut q = panel(&remote_answer().replace(r#""group":"web""#, r#""group":"host-b""#));
    assert_eq!(
        shape(&q).iter().filter(|l| l.contains("host-b]")).count(),
        2,
        "{:?}",
        shape(&q)
    );
    cursor_on(&mut q, "front");
    assert!(matches!(q.key(Key::Char('o')), Then::Fold { .. }));
    assert!(shape(&q).contains(&"logs".to_owned()), "{:?}", shape(&q));
    // the machine's folder folded first: o on the group of its name still folds the group (audit: it asked to unfold it)
    let mut q = panel(&remote_answer().replace(r#""group":"web""#, r#""group":"host-b""#));
    cursor_on(&mut q, "logs");
    assert_eq!(q.key(Key::Char('o')), Then::Stay);
    let machine = q.cur.at();
    assert!(matches!(q.lines[machine], Line::Folder(i) if q.folders[i].machine.is_some()));
    // a news keeps the cursor on the machine's folder, not on the group's of the same name, listed first (the folder key)
    q.news(
        from_wire(
            &daneel_json::parse(
                &remote_answer().replace(r#""group":"web""#, r#""group":"host-b""#),
            )
            .expect("JSON"),
        )
        .expect("an answer"),
        0,
    );
    assert!(
        matches!(q.lines[q.cur.at()], Line::Folder(i) if q.folders[i].machine.is_some()),
        "{:?}",
        shape(&q)
    );
    cursor_on(&mut q, "front");
    assert!(
        matches!(q.key(Key::Char('o')), Then::Fold { folded: true, .. }),
        "{:?}",
        shape(&q)
    );
    // Tab: infra, web, host-b's, host-c's, then this machine's heading's row
    cursor_on(&mut p, "api");
    let mut seen = Vec::new();
    for _ in 0..5 {
        p.key(Key::Tab);
        seen.push(match p.lines[p.cur.at()] {
            Line::Folder(i) => p.folders[i].name.clone(),
            Line::Pane { host, pane, .. } => p.hosts[host].panes[pane].window_name.clone(),
            _ => "?".to_owned(),
        });
    }
    assert_eq!(seen, ["infra", "web", "host-b", "host-c", "notes"]);
}

#[test]
fn a_rows_group_is_never_a_machines_folder_of_its_name() {
    let folder = |name: &str, machine: Option<usize>| crate::model::Folder {
        name: name.to_owned(),
        key: name.to_owned(),
        machine,
        slot: 0,
        folded: false,
        counts: Default::default(),
        snoozed: 0,
        idle: 0,
        machines: Vec::new(),
        waiting: 0,
        rows: Vec::new(),
    };
    // a machine's folder listed before the group of its name (blocks lists groups first; this is the guard, not the order)
    let folders = [folder("host-b", Some(1)), folder("host-b", None)];
    assert_eq!(
        crate::model::folder_of(&folders, 0, Some("host-b")),
        Some(1)
    );
    assert_eq!(crate::model::folder_of(&folders, 1, None), Some(0));
    assert_eq!(crate::model::folder_of(&folders, 2, None), None);
}

/// Home on the first pane, End on the last, then a key, as the panel's loop has them in one batch: a render between them (run.rs) ends the
/// `beyond` of a move past the edge whose row is still in sight, so the key does what it says (the row menu's '.' was used up silently, 1 in
/// 240 presses under load). Its negatives: panel.rs every_machine_can_be_seen (Home and End past the edge still show the machines beyond),
/// and a_key_that_only_brings_the_pane_back_says_so (no render between: the key says so).
#[test]
fn home_on_the_first_pane_and_end_on_the_last_leave_the_next_key_its_own() {
    for edge in [Key::Home, Key::End] {
        let mut p = panel(&answer());
        p.key(edge);
        p.key(edge);
        drop(p.render(80, 40));
        assert!(!p.beyond, "{edge:?} twice, then a render");
        p.key(Key::Char('.'));
        assert!(
            p.menu.is_some(),
            "the row menu after {edge:?} twice and a render"
        );
    }
}

/// A key that brings an out-of-sight pane back, and so does nothing else, says so: Down past the last pane, then '.' in the same batch (no
/// draw between), and then Enter (audit of the row-menu repair: both returned without a word).
#[test]
fn a_key_that_only_brings_the_pane_back_says_so() {
    for k in [Key::Char('.'), Key::Enter] {
        let mut p = panel(&answer());
        p.key(Key::End);
        p.key(Key::Down);
        assert!(p.beyond);
        assert_eq!(p.key(k), Then::Stay);
        assert!(p.menu.is_none(), "{k:?}");
        assert_eq!(
            p.message.as_ref().map(|m| m.as_ref()),
            Some(daneel_i18n::help::PANE_BACK_IN_SIGHT.get()),
            "{k:?}"
        );
    }
}

/// New and Enter on a folder's row, out of sight, only bring it back and say so, as Open and the menu do; the next key acts (audit of the
/// row-menu repair, LOW: both acted on a row not in sight). Negative: without the check, n opens New at once.
#[test]
fn new_and_a_folders_enter_out_of_sight_only_bring_it_back() {
    let back = Some(daneel_i18n::help::PANE_BACK_IN_SIGHT.get());
    let mut p = panel(&answer());
    p.key(Key::End);
    p.key(Key::Down);
    assert!(p.beyond);
    assert_eq!(p.key(Key::Char('n')), Then::Stay);
    assert_eq!(p.message.as_ref().map(|m| m.as_ref()), back);
    assert!(!p.beyond);
    assert!(
        matches!(p.key(Key::Char('n')), Then::NewAt(..)),
        "the next n acts"
    );
    let mut p = panel(&answer());
    for _ in 0..p.lines.len() {
        if matches!(p.lines[p.cur.at()], Line::Folder(_)) {
            break;
        }
        p.key(Key::Down);
    }
    assert!(
        matches!(p.lines[p.cur.at()], Line::Folder(_)),
        "{:?}",
        shape(&p)
    );
    let was = shape(&p);
    p.beyond = true;
    assert_eq!(p.key(Key::Enter), Then::Stay);
    assert_eq!(p.message.as_ref().map(|m| m.as_ref()), back);
    assert_eq!(shape(&p), was, "nothing folded or unfolded");
    p.key(Key::Enter);
    assert_ne!(shape(&p), was, "the next Enter folds or unfolds it");
}
