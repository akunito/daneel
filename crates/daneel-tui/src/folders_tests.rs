//! Groups in the panel: folders (this machine's first), `o` and Enter to fold, `group:NAME` in the filter, panel.groups off.

use crate::model::{Line, Own, Panel, Then};
use daneel_client::group::GroupLook;
use daneel_client::panel::from_wire;
use daneel_core::keymap::Keymap;
use daneel_term::Key;

fn pane(id: u32, name: &str, state: &str, group: Option<&str>) -> String {
    let group = group.map_or(String::new(), |g| format!(r#","group":"{g}""#));
    format!(
        r#"{{"session":"s","window":{id},"window_id":{id},"pane_id":{id},"window_name":"{name}","command":"claude","state":{state},"path":"/srv/example/{name}","title":"","activity":5{group}}}"#
    )
}

fn host(name: &str, panes: &[String]) -> String {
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
