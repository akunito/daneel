//! The panel's selection: `a`, `A`, C-a, the count, Esc's order, and its menu, which hands this machine's chosen tabs to the door.

use crate::folders_tests::{answer, cursor_on, panel, shape, text};
use crate::model::{Tabs, Then};
use daneel_client::bar_menu::door::Act;
use daneel_client::export::Format;
use daneel_client::panel::from_wire;
use daneel_term::Key;

fn names(p: &crate::model::Panel) -> Vec<String> {
    p.chosen_rows()
        .into_iter()
        .map(|(h, q)| p.hosts[h].panes[q].window_name.clone())
        .collect()
}

/// `a` takes the row under the cursor in and out; the title counts it; its row has the bar.
#[test]
fn a_takes_a_row_in_and_out_and_the_title_counts() {
    let mut p = panel(&answer());
    cursor_on(&mut p, "deploy");
    p.key(Key::Char('a'));
    assert_eq!(names(&p), ["deploy"]);
    let t = text(&mut p, 100, 20);
    assert!(t.contains("1 selected · esc ends it"), "{t}");
    let row = t.lines().find(|l| l.contains("2 deploy")).expect("deploy");
    assert!(row.starts_with("◆▌"), "{row}");
    p.key(Key::Char('a'));
    assert!(names(&p).is_empty());
    assert!(!text(&mut p, 100, 20).contains("selected ·"));
}

/// `a` on a folder's row takes all its rows, NEED YOU's and another machine's too, and out again; `A` takes every row from the last one
/// chosen to the cursor; C-a every row of the cursor's section, and out where all are in.
#[test]
fn a_on_a_folder_a_range_and_a_section() {
    let mut p = panel(&answer());
    cursor_on(&mut p, "infra");
    p.key(Key::Char('a'));
    assert_eq!(names(&p), ["db", "api", "deploy"]);
    p.key(Key::Char('a'));
    assert!(names(&p).is_empty());
    // from front (web) up to deploy: deploy, db and web's folder (its row) on the way, not infra's above deploy
    cursor_on(&mut p, "front");
    p.key(Key::Char('a'));
    cursor_on(&mut p, "deploy");
    p.key(Key::Char('A'));
    assert_eq!(names(&p), ["db", "front", "deploy"]);
    p.key(Key::Esc);
    assert!(names(&p).is_empty());
    // to web's open folder from deploy: the lines between, not front under it; folded, its rows come in
    cursor_on(&mut p, "deploy");
    p.key(Key::Char('a'));
    cursor_on(&mut p, "web");
    p.key(Key::Char('A'));
    assert_eq!(names(&p), ["db", "deploy"]);
    p.key(Key::Esc);
    cursor_on(&mut p, "web");
    p.key(Key::Char('o'));
    assert!(!shape(&p).contains(&"front".to_owned()), "{:?}", shape(&p));
    cursor_on(&mut p, "deploy");
    p.key(Key::Char('a'));
    cursor_on(&mut p, "web");
    p.key(Key::Char('A'));
    assert_eq!(names(&p), ["db", "front", "deploy"]);
    p.key(Key::Esc);
    cursor_on(&mut p, "web");
    p.key(Key::Char('o'));
    // A with nothing chosen before is a
    cursor_on(&mut p, "notes");
    p.key(Key::Char('A'));
    assert_eq!(names(&p), ["notes"]);
    p.key(Key::Esc);
    // C-a: web's section, its folder and front
    cursor_on(&mut p, "front");
    p.key(Key::Ctrl('a'));
    assert_eq!(names(&p), ["front"]);
    cursor_on(&mut p, "deploy");
    p.key(Key::Ctrl('a'));
    assert_eq!(names(&p), ["db", "front", "api", "deploy"]);
    p.key(Key::Ctrl('a'));
    assert_eq!(names(&p), ["front"]);
}

/// Esc ends the selection first, then a filter, then closes the panel.
#[test]
fn esc_ends_the_selection_first() {
    let mut p = panel(&answer());
    cursor_on(&mut p, "deploy");
    p.key(Key::Char('a'));
    p.key(Key::Char('/'));
    p.key(Key::Char('d'));
    p.key(Key::Enter);
    assert_eq!(p.key(Key::Esc), Then::Stay);
    assert!(names(&p).is_empty());
    assert_eq!(p.filter, "d");
    assert_eq!(p.key(Key::Esc), Then::Stay);
    assert!(p.filter.is_empty());
    assert_eq!(p.key(Key::Esc), Then::Close);
}

/// The menu over a selection hands this machine's chosen tabs to the door, each item its own; another machine's rows are left out and the menu
/// says so; a pane that has gone leaves the selection.
#[test]
fn the_menu_acts_on_this_machines_chosen_tabs() {
    let mut p = panel(&answer());
    for row in ["api", "deploy", "db"] {
        cursor_on(&mut p, row);
        p.key(Key::Char('a'));
    }
    p.key(Key::Char('.'));
    assert!(p.sel_menu.is_some() && p.menu.is_none());
    let t = text(&mut p, 100, 24);
    assert!(t.contains(" 3 selected "), "{t}");
    assert!(
        t.contains("1 of another machine left out but for Mark seen, Snooze and groups"),
        "{t}"
    );
    assert!(
        t.contains("Close…") && t.contains("Restart…") && t.contains("Put in group…"),
        "{t}"
    );
    // seen: api is done; the tabs are this machine's, in the hosts' order
    assert_eq!(
        p.key(Key::Char('x')),
        Then::Door {
            act: Act::Seen,
            windows: Tabs {
                server: 1,
                ids: vec![1, 2]
            }
        }
    );
    assert!(names(&p).is_empty() && p.sel_menu.is_none());
    // snooze: none of them asks
    for row in ["deploy", "db"] {
        cursor_on(&mut p, row);
        p.key(Key::Char('a'));
    }
    p.key(Key::Char('.'));
    assert_eq!(p.key(Key::Char('z')), Then::Stay);
    assert!(text(&mut p, 100, 24).contains("none of them asks"));
    // export ▸ with its colours
    p.key(Key::Char('e'));
    assert_eq!(
        p.key(Key::Char('a')),
        Then::Door {
            act: Act::Export(Format::Ansi),
            windows: Tabs {
                server: 1,
                ids: vec![2]
            }
        }
    );
    // close: asked, as the door asks
    cursor_on(&mut p, "deploy");
    p.key(Key::Char('a'));
    p.key(Key::Char('.'));
    assert_eq!(
        p.key(Key::Char('X')),
        Then::DoorAsk {
            act: Act::Close,
            windows: Tabs {
                server: 1,
                ids: vec![2]
            }
        }
    );
    // put in group: the line, then the group
    cursor_on(&mut p, "notes");
    p.key(Key::Char('a'));
    p.key(Key::Char('.'));
    // from Export as ▸, the first it can do: Close…, Restart…, Put in group…
    for _ in 0..3 {
        p.key(Key::Down);
    }
    // while another item is done: refused at its key, said, the menu and the selection kept (its negative: without the refusal its line
    // opened, and its ⏎ was PutInGroup, refused only on the run loop's thread after the line had closed)
    p.acting = true;
    assert_eq!(p.key(Key::Enter), Then::Stay);
    assert!(p.renaming.is_none() && p.sel_menu.is_some());
    assert!(text(&mut p, 100, 24).contains("one action at a time"));
    assert_eq!(names(&p), ["notes"]);
    p.acting = false;
    p.key(Key::Enter);
    assert!(text(&mut p, 100, 24).contains("put 1 in group"));
    for c in "ops".chars() {
        p.key(Key::Char(c));
    }
    assert_eq!(
        p.key(Key::Enter),
        Then::PutInGroup {
            name: "ops".to_owned(),
            windows: Tabs {
                server: 1,
                ids: vec![6]
            },
            far: Vec::new()
        }
    );
    // only another machine's: every item dim, and says why
    p.end_selection();
    cursor_on(&mut p, "db");
    p.key(Key::Char('a'));
    p.key(Key::Char('.'));
    assert_eq!(p.key(Key::Char('X')), Then::Stay);
    assert!(text(&mut p, 100, 24).contains("no row of this machine"));
    // gone: out of the selection
    p.key(Key::Esc);
    p.key(Key::Esc);
    cursor_on(&mut p, "deploy");
    p.key(Key::Char('a'));
    let without = answer().replace(r#""pane_id":2,"#, r#""pane_id":22,"#);
    p.news(
        from_wire(&daneel_json::parse(&without).expect("JSON")).expect("an answer"),
        0,
    );
    assert!(names(&p).is_empty());
}

/// Close… and Restart… ask about one session's tabs on one client: chosen tabs of two sessions make them dim, and say so.
#[test]
fn close_over_two_sessions_is_dim() {
    let two = answer().replace(
        r#""session":"s","window":6,"#,
        r#""session":"t","window":6,"#,
    );
    let mut p = panel(&two);
    for row in ["deploy", "notes"] {
        cursor_on(&mut p, row);
        p.key(Key::Char('a'));
    }
    p.key(Key::Char('.'));
    assert_eq!(p.key(Key::Char('R')), Then::Stay);
    assert!(text(&mut p, 100, 24).contains("in 2 sessions: it asks about one"));
}

/// A right click on a chosen row opens the selection's menu; on a row not chosen, that row's own.
#[test]
fn a_right_click_on_a_chosen_row_is_the_selection() {
    use daneel_term::Mouse;
    let click = |y: usize| Mouse {
        button: 2,
        x: 10,
        y: u16::try_from(y).expect("small"),
        press: true,
    };
    let mut p = panel(&answer());
    cursor_on(&mut p, "api");
    p.key(Key::Char('a'));
    let t = text(&mut p, 100, 24);
    let row_of = |s: &str| {
        t.lines()
            .position(|l| l.contains(s))
            .unwrap_or_else(|| panic!("{s}:\n{t}"))
    };
    let (api, deploy) = (row_of(" api"), row_of(" deploy"));
    assert_eq!(p.mouse(click(api)), Then::Stay);
    assert!(p.sel_menu.is_some() && p.menu.is_none());
    p.key(Key::Esc);
    assert!(p.sel_menu.is_none() && names(&p) == ["api"]);
    assert_eq!(p.mouse(click(deploy)), Then::Stay);
    assert!(p.menu.is_some() && p.sel_menu.is_none());
}

/// Another machine's chosen rows (plans' B4, L4): Put in group… takes them by their keys (`HOST/PID-START/PANE`) with this machine's tabs,
/// Take out those of them in a group; the rest of the menu stays this machine's, and its line says so. Negative: with `chosen_far` left out
/// of Put in group…, the line said `put 1 in group` and the keys were not in its answer.
#[test]
fn another_machines_rows_go_into_a_group_and_out_of_it_there() {
    let mut p = panel(&answer());
    for row in ["db", "front", "notes"] {
        cursor_on(&mut p, row);
        p.key(Key::Char('a'));
    }
    p.key(Key::Char('.'));
    let t = text(&mut p, 100, 24);
    assert!(
        t.contains("2 of another machine left out but for Mark seen, Snooze and groups"),
        "{t}"
    );
    p.key(Key::Char('g'));
    assert!(text(&mut p, 100, 24).contains("put 3 in group"));
    // the line holds the first chosen row's group (db's infra): typed over
    for _ in 0.."infra".len() {
        p.key(Key::Backspace);
    }
    for c in "ops".chars() {
        p.key(Key::Char(c));
    }
    let Then::PutInGroup { name, windows, far } = p.key(Key::Enter) else {
        panic!("not Put in group")
    };
    assert_eq!((name.as_str(), windows.ids.as_slice()), ("ops", &[6][..]));
    assert_eq!(far.len(), 2, "{far:?}");
    assert!(
        far.iter()
            .all(|k| k.starts_with("host-b/") && daneel_client::remote::key_parts(k).is_some()),
        "{far:?}"
    );
    // Take out: db and front are in groups there, notes is in none here
    p.end_selection();
    for row in ["db", "front", "notes"] {
        cursor_on(&mut p, row);
        p.key(Key::Char('a'));
    }
    p.key(Key::Char('.'));
    let Then::TakeOut { windows, far } = p.key(Key::Char('o')) else {
        panic!("not Take out")
    };
    assert!(windows.ids.is_empty());
    assert_eq!(far.len(), 2, "{far:?}");
    // only notes: nothing of it is in a group, Take out is dim and says so
    cursor_on(&mut p, "notes");
    p.key(Key::Char('a'));
    p.key(Key::Char('.'));
    assert_eq!(p.key(Key::Char('o')), Then::Stay);
    assert!(text(&mut p, 100, 24).contains("none of them is in a group"));
}

/// Another machine's chosen rows that Mark seen or Snooze reaches go with this machine's tabs (`Then::DoorFar`), by their keys: Mark seen a
/// done one's, never a streamed one's; Snooze one that asks, not one snoozed already. The labels count what is reached of every tab; where
/// nothing there is reached it is the door's alone, as before, and where nothing at all is, the item is dim and says why.
#[test]
fn another_machines_rows_are_marked_seen_and_snoozed_there() {
    let answer = answer()
        .replace(
            r#""window_name":"db","command":"claude","state":"working""#,
            r#""window_name":"db","command":"claude","state":"done""#,
        )
        .replace(
            r#""window_name":"front","command":"claude","state":"working""#,
            r#""window_name":"front","command":"claude","state":"ask""#,
        );
    let mut p = panel(&answer);
    let choose = |p: &mut crate::model::Panel, rows: &[&str]| {
        p.end_selection();
        for row in rows {
            cursor_on(p, row);
            p.key(Key::Char('a'));
        }
        p.key(Key::Char('.'));
    };
    choose(&mut p, &["db", "front", "api", "deploy"]);
    let t = text(&mut p, 100, 24);
    assert!(t.contains("Mark seen  2 of 4"), "{t}");
    assert!(t.contains("Snooze 15 m  1 of 4"), "{t}");
    assert!(
        t.contains("2 of another machine left out but for Mark seen, Snooze"),
        "{t}"
    );
    // this machine's tabs it reaches only, as the bar's: api, not deploy, which is not done
    assert_eq!(
        p.key(Key::Char('x')),
        Then::DoorFar {
            act: Act::Seen,
            windows: Tabs {
                server: 1,
                ids: vec![1]
            },
            far: vec!["host-b/1-2/3".to_owned()]
        }
    );
    assert!(names(&p).is_empty());
    choose(&mut p, &["db", "front", "api", "deploy"]);
    assert_eq!(
        p.key(Key::Char('z')),
        Then::DoorFar {
            act: Act::Snooze,
            windows: Tabs::default(),
            far: vec!["host-b/1-2/4".to_owned()]
        }
    );
    // a group's own menu shares the items: infra's rows here and there
    let mut g = panel(&answer);
    cursor_on(&mut g, "infra");
    g.key(Key::Char('.'));
    assert!(g.sel_menu.as_ref().is_some_and(|m| m.group.is_some()));
    assert_eq!(
        g.key(Key::Char('x')),
        Then::DoorFar {
            act: Act::Seen,
            windows: Tabs {
                server: 1,
                ids: vec![1]
            },
            far: vec!["host-b/1-2/3".to_owned()]
        }
    );
    // only another machine's: Mark seen there alone, no tab here
    choose(&mut p, &["db"]);
    assert_eq!(
        p.key(Key::Char('x')),
        Then::DoorFar {
            act: Act::Seen,
            windows: Tabs::default(),
            far: vec!["host-b/1-2/3".to_owned()]
        }
    );
    // none of them asks, there either: dim, and why; the done one's Mark seen has no count where it is all
    choose(&mut p, &["db"]);
    assert_eq!(p.key(Key::Char('z')), Then::Stay);
    let t = text(&mut p, 100, 24);
    assert!(t.contains("none of them asks"), "{t}");
    assert!(
        t.contains("Mark seen ") && !t.contains("Mark seen  1 of 1"),
        "{t}"
    );
    // a streamed machine's agent keeps nothing to mark: the door's alone, and alone it is dim with why
    p.streamed(vec!["host-b".to_owned()]);
    choose(&mut p, &["db", "api"]);
    assert_eq!(
        p.key(Key::Char('x')),
        Then::Door {
            act: Act::Seen,
            windows: Tabs {
                server: 1,
                ids: vec![1]
            }
        }
    );
    // its reason beside the item, whole at 100 columns and begun at 80 (audit: the other machines' line placed it past 88), before any
    // press puts it in the footer too
    choose(&mut p, &["db"]);
    let item = |t: &str| {
        t.lines()
            .find(|l| l.contains("x   Mark seen"))
            .unwrap_or_else(|| panic!("{t}"))
            .to_owned()
    };
    let wide = item(&text(&mut p, 100, 24));
    assert!(
        wide.contains("host-b is streamed: only on its own machine"),
        "{wide}"
    );
    let narrow = item(&text(&mut p, 80, 24));
    assert!(narrow.contains("host-b is streamed"), "{narrow}");
    assert_eq!(p.key(Key::Char('x')), Then::Stay);
    // one snoozed already there is not snoozed again
    let snoozed = answer.replace(
        r#""window_name":"front","command":"claude","state":"ask","path":"/srv/example/front","title":"","activity":5"#,
        r#""window_name":"front","command":"claude","state":"ask","path":"/srv/example/front","title":"","activity":5,"snoozed_until":99"#,
    );
    assert_ne!(snoozed, answer);
    // and where every one that asks is, Snooze is left out, as the bar leaves it out
    let mut q = panel(&snoozed);
    choose(&mut q, &["front"]);
    assert_eq!(q.key(Key::Char('z')), Then::Stay);
    let t = text(&mut q, 100, 24);
    assert!(t.contains("Mark seen") && !t.contains("z   Snooze"), "{t}");
}

/// While one of the selection's items is being done on its thread, another is refused before it ends anything: said, and the selection and
/// its menu stay (audit: the refused one had ended the selection).
#[test]
fn a_refused_item_keeps_the_selection() {
    let mut p = panel(&answer());
    for row in ["api", "deploy"] {
        cursor_on(&mut p, row);
        p.key(Key::Char('a'));
    }
    p.key(Key::Char('.'));
    p.acting = true;
    for k in ['x', 'z', 'o'] {
        assert_eq!(p.key(Key::Char(k)), Then::Stay, "{k}");
        assert_eq!(names(&p), ["api", "deploy"], "{k}");
        assert!(p.sel_menu.is_some(), "{k}");
    }
    p.key(Key::Char('e'));
    assert_eq!(p.key(Key::Char('t')), Then::Stay);
    assert!(text(&mut p, 100, 24).contains("one action at a time"));
    assert_eq!(names(&p), ["api", "deploy"]);
    p.key(Key::Esc);
    if p.sel_menu.is_none() {
        p.key(Key::Char('.'));
    }
    p.acting = false;
    assert!(matches!(p.key(Key::Char('x')), Then::Door { .. }));
    assert!(names(&p).is_empty());
}
