//! The bar's menus in the panel (groups.md, right click): a group's own menu on its folder's line, and the selection's items that hold only
//! for some selections (Swap the two, Show side by side, Join the groups, Fold the groups), each by the bar's same verb.

use crate::choose::{ITEMS, Item};
use crate::folders_tests::{cursor_on, host, pane, panel, text};
use crate::model::{Panel, Tabs, Then};
use daneel_client::bar_menu::door::Act;
use daneel_client::panel::from_wire;
use daneel_term::Key;

/// host-a (here): api done and deploy working in infra, front asking and docs done in web, notes working in none; host-b: db working in infra.
fn two_groups() -> String {
    format!(
        r#"{{"hosts":[{},{}]}}"#,
        host(
            "host-a",
            &[
                pane(1, "api", r#""done""#, Some("infra")),
                pane(2, "deploy", r#""working""#, Some("infra")),
                pane(4, "front", r#""blocked""#, Some("web")),
                pane(5, "docs", r#""done""#, Some("web")),
                pane(6, "notes", r#""working""#, None),
            ]
        ),
        host("host-b", &[pane(3, "db", r#""working""#, Some("infra"))]),
    )
}

fn choose(p: &mut Panel, rows: &[&str]) {
    p.end_selection();
    for r in rows {
        cursor_on(p, r);
        p.key(Key::Char('a'));
    }
}

fn names(p: &Panel) -> Vec<String> {
    p.chosen_rows()
        .into_iter()
        .map(|(h, q)| p.hosts[h].panes[q].window_name.clone())
        .collect()
}

/// The open menu's items.
fn items(p: &Panel) -> Vec<Option<Item>> {
    p.sel_items()
}

fn has(p: &Panel, i: Item) -> bool {
    items(p).contains(&Some(i))
}

/// `.` on a group's folder: its own menu, titled as the bar's, its own items over the selection's, which act on its rows and leave the
/// selection as it was. Negatives: a machine's folder has none; where the group is wholly chosen with others it is the selection's menu.
#[test]
fn a_groups_folder_has_its_own_menu() {
    let mut p = panel(&two_groups());
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    assert!(p.sel_menu.as_ref().is_some_and(|m| m.group.is_some()));
    let t = text(&mut p, 100, 30);
    for want in [
        " web group · 2 tabs ",
        "s   Select its tabs",
        "f   Fold",
        "r   Rename…",
        "c   Colour ▸",
        "w   Swap the two",
        "v   Show side by side in one tab",
        "x   Mark seen",
        "X   Close…",
        "g   Put in group…",
    ] {
        assert!(t.contains(want), "{want}:\n{t}");
    }
    // nothing is chosen: no selection to end
    assert!(!t.contains("End the selection"), "{t}");
    // seen over the group's tabs, which the door takes as it takes a selection's (docs is done); nothing was chosen, nothing is now
    assert_eq!(
        p.key(Key::Char('x')),
        Then::Door {
            act: Act::Seen,
            windows: Tabs {
                server: 1,
                ids: vec![4, 5]
            }
        }
    );
    assert!(p.sel_menu.is_none() && names(&p).is_empty());

    // a selection elsewhere stays through the group's items
    choose(&mut p, &["notes"]);
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    assert!(text(&mut p, 100, 30).contains("End the selection"));
    assert!(matches!(
        p.key(Key::Char('v')),
        Then::Door { act: Act::Side, .. }
    ));
    assert_eq!(names(&p), ["notes"]);

    // Select its tabs: the group's rows join the selection, counted where some are in already
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    assert_eq!(p.key(Key::Char('s')), Then::Stay);
    assert_eq!(names(&p), ["front", "docs", "notes"]);
    // wholly chosen with others: the selection's menu
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    assert!(p.sel_menu.as_ref().is_some_and(|m| m.group.is_none()));
    assert!(text(&mut p, 100, 30).contains(" 3 selected "));
    p.key(Key::Esc);
    // wholly chosen alone: still the group's, and Select its tabs is not there (all are in)
    choose(&mut p, &["front", "docs"]);
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    assert!(p.sel_menu.as_ref().is_some_and(|m| m.group.is_some()));
    assert!(!has(&p, Item::SelectTabs));
    p.key(Key::Esc);
    p.end_selection();
    choose(&mut p, &["front"]);
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    assert!(text(&mut p, 100, 30).contains("Select its tabs  1 of 2"));
    p.key(Key::Esc);
    p.end_selection();

    // Fold, by its name, here at once
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    assert_eq!(
        p.key(Key::Char('f')),
        Then::Fold {
            name: "web".to_owned(),
            folded: true
        }
    );
    assert!(p.folders.iter().any(|f| f.name == "web" && f.folded));
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    assert!(text(&mut p, 100, 30).contains("f   Unfold"));
    p.key(Key::Esc);

    // Rename… while another item is done: refused at its key, said, the group's menu kept (its negative: without the refusal its line
    // opened, and its ⏎ was RenameGroup, which run.rs does at once for a group of this machine only)
    p.key(Key::Char('.'));
    p.acting = true;
    assert_eq!(p.key(Key::Char('r')), Then::Stay);
    assert!(p.renaming.is_none());
    assert!(p.sel_menu.as_ref().is_some_and(|m| m.group.is_some()));
    assert!(text(&mut p, 100, 30).contains("one action at a time"));
    p.acting = false;
    p.key(Key::Esc);

    // Rename…: the line holds its name, typed over
    p.key(Key::Char('.'));
    p.key(Key::Char('r'));
    assert!(text(&mut p, 100, 30).contains("rename web group ›"));
    for _ in 0.."web".len() {
        p.key(Key::Backspace);
    }
    for c in "ui".chars() {
        p.key(Key::Char(c));
    }
    assert_eq!(
        p.key(Key::Enter),
        Then::RenameGroup {
            old: "web".to_owned(),
            new: "ui".to_owned()
        }
    );

    // Colour ▸: a swatch a slot with the groups that show it, then automatic; by key or ⏎
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    p.key(Key::Char('c'));
    let t = text(&mut p, 100, 30);
    assert!(t.contains(" colour of web "), "{t}");
    assert!(t.contains("0   Automatic"), "{t}");
    let web_slot = p.folders.iter().find(|f| f.name == "web").map(|f| f.slot);
    let line = format!("{}   ■■■■ web", web_slot.expect("web"));
    assert!(t.contains(&line), "{line}:\n{t}");
    assert_eq!(
        p.key(Key::Char('3')),
        Then::Colour {
            name: "web".to_owned(),
            slot: 3
        }
    );
    // an automatic group's opens on Automatic, so ⏎ at once pins nothing (negative: on the slot drawn, ⏎ pinned it); esc goes back to the
    // menu, not to the list
    let web_slot = web_slot.expect("web");
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    p.key(Key::Char('c'));
    p.key(Key::Down);
    p.key(Key::Esc);
    assert!(p.sel_menu.as_ref().is_some_and(|m| m.colour.is_none()));
    p.key(Key::Char('c'));
    assert_eq!(
        p.key(Key::Enter),
        Then::Colour {
            name: "web".to_owned(),
            slot: 0
        }
    );
    // one set by hand opens on its slot (negative: opened on slot 1 or on Automatic)
    let pinned = if web_slot == 6 { 4 } else { 6 };
    p.group_looks(vec![daneel_client::group::GroupLook {
        name: "web".to_owned(),
        slot: pinned,
        folded: false,
        pinned: true,
    }]);
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    p.key(Key::Char('c'));
    assert_eq!(
        p.key(Key::Enter),
        Then::Colour {
            name: "web".to_owned(),
            slot: pinned
        }
    );

    // infra over two machines: its tabs counted as the bar's, and the line says what of another machine is left out
    cursor_on(&mut p, "infra");
    p.key(Key::Char('.'));
    let t = text(&mut p, 100, 30);
    assert!(t.contains(" infra group · 3 tabs "), "{t}");
    assert!(
        t.contains("1 of another machine left out but for Mark seen, Snooze and groups"),
        "{t}"
    );
    // two tabs here and one there: no Swap; side by side holds for this machine's two
    assert!(!has(&p, Item::Swap));
    // Mark seen reaches api here, nothing there (db works): the door's alone, counted of the group's three
    assert!(t.contains("Mark seen  1 of 3"), "{t}");
    assert!(t.contains("Show side by side in one tab  2 of 3"), "{t}");
    // Rename… renames it on every machine that has it (bar_menu/far.rs everywhere): not dim, its line opens
    assert!(!t.contains("Rename… ·") && !t.contains("Rename…:"), "{t}");
    assert_eq!(p.key(Key::Char('r')), Then::Stay);
    assert!(p.renaming.is_some());
    p.key(Key::Esc);
    assert!(p.renaming.is_none());
    // Take out on its own menu: the group by its name, on every machine, not the rows on screen; refused while another item is done (its
    // negative: without refused_busy in that arm, this was GroupOut)
    cursor_on(&mut p, "infra");
    p.key(Key::Char('.'));
    p.acting = true;
    assert_eq!(p.key(Key::Char('o')), Then::Stay);
    assert!(text(&mut p, 100, 30).contains("one action at a time"));
    // the group's menu stays open (reopening it here hid whether it had)
    assert!(p.sel_menu.as_ref().is_some_and(|m| m.group.is_some()));
    p.acting = false;
    assert_eq!(
        p.key(Key::Char('o')),
        Then::GroupOut {
            name: "infra".to_owned()
        }
    );

    // a machine's folder has no group's menu
    let mut q = panel(&crate::folders_tests::remote_answer());
    cursor_on(&mut q, "host-b");
    q.key(Key::Char('.'));
    assert!(q.sel_menu.is_none());
}

/// A right click on a group's folder line opens its menu.
#[test]
fn a_right_click_on_a_folder_is_its_groups_menu() {
    use daneel_term::Mouse;
    let mut p = panel(&two_groups());
    let t = text(&mut p, 100, 30);
    let y = t
        .lines()
        .position(|l| l.contains("▾ web"))
        .unwrap_or_else(|| panic!("web:\n{t}"));
    let click = Mouse {
        button: 2,
        x: 4,
        y: u16::try_from(y).expect("small"),
        press: true,
    };
    assert_eq!(p.mouse(click), Then::Stay);
    assert!(p.sel_menu.as_ref().is_some_and(|m| m.group.is_some()) && p.menu.is_none());
    assert!(text(&mut p, 100, 30).contains(" web group · 2 tabs "));
}

/// A group's menu whose folder goes (its rows all gone) goes with it, and says so; the selection's menu is not taken for it.
#[test]
fn a_groups_menu_goes_with_its_folder() {
    let mut p = panel(&two_groups());
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    let without = two_groups().replace(r#""group":"web""#, r#""group":"ops""#);
    p.news(
        from_wire(&daneel_json::parse(&without).expect("JSON")).expect("an answer"),
        0,
    );
    assert!(p.sel_menu.is_none());
    assert!(text(&mut p, 100, 30).contains(crate::model::SLID));
}

/// ⏎ on an item that news took out of the menu (the selection is two tabs no more) does nothing it did not show, says so, and moves to one
/// that is there. Negative: ⏎ went on to do the item.
#[test]
fn enter_on_an_item_that_left_the_menu_says_so() {
    let mut p = panel(&two_groups());
    choose(&mut p, &["front", "docs"]);
    p.key(Key::Char('.'));
    if let Some(m) = &mut p.sel_menu {
        m.at = Item::Swap;
    }
    let without = two_groups().replace(r#""pane_id":5,"#, r#""pane_id":55,"#);
    p.news(
        from_wire(&daneel_json::parse(&without).expect("JSON")).expect("an answer"),
        0,
    );
    assert!(!has(&p, Item::Swap));
    assert_eq!(p.key(Key::Enter), Then::Stay);
    assert!(text(&mut p, 100, 30).contains(crate::model::SLID));
    assert!(p.sel_menu.as_ref().is_some_and(|m| m.at != Item::Swap));
}

/// Whole groups are the bar's, of every pane the service sent: a tab hidden from the list (a shell, panel.show_shells off) or a row a filter
/// leaves out keeps its group from being whole. Negatives of `whole` reading the folders' listed rows: both offered Join.
#[test]
fn a_group_is_whole_by_every_pane_not_the_rows_on_screen() {
    let shell = two_groups().replace(
        r#"{"session":"s","window":6,"#,
        r#"{"session":"s","window":7,"window_id":7,"pane_id":7,"window_name":"sh","command":"bash","state":null,"path":"/srv/example","title":"","activity":5,"group":"web"},{"session":"s","window":6,"#,
    );
    let mut p = panel(&shell);
    assert!(!crate::folders_tests::shape(&p).contains(&"sh".to_owned()));
    choose(&mut p, &["api", "deploy", "db", "front", "docs"]);
    p.key(Key::Char('.'));
    assert!(!has(&p, Item::Join) && !has(&p, Item::FoldGroups));
    // a state filter: only the done rows, api of infra and docs of web
    let mut q = panel(&two_groups());
    for _ in 0..6 {
        let shown = crate::folders_tests::shape(&q);
        if shown.contains(&"api".to_owned()) && !shown.contains(&"deploy".to_owned()) {
            break;
        }
        q.key(Key::Char('!'));
    }
    let shown = crate::folders_tests::shape(&q);
    assert!(
        shown.contains(&"docs".to_owned()) && !shown.contains(&"front".to_owned()),
        "{shown:?}"
    );
    choose(&mut q, &["api", "docs"]);
    q.key(Key::Char('.'));
    assert!(!has(&q, Item::Join) && !has(&q, Item::FoldGroups));
}

/// A tab is in where any pane of it is, as the bar counts by tab: front's agent split beside a shell pane that is hidden, both groups whole
/// with their agents chosen. Negative of `whole` asking for every pane: Join and Fold the groups were not there.
#[test]
fn a_tab_split_beside_a_hidden_shell_is_in_by_its_agent() {
    let split = two_groups().replace(
        r#"{"session":"s","window":6,"#,
        r#"{"session":"s","window":4,"window_id":4,"pane_id":10,"window_name":"front","command":"bash","state":null,"path":"/srv/example","title":"","activity":5,"group":"web"},{"session":"s","window":6,"#,
    );
    let mut p = panel(&split);
    assert_eq!(
        crate::folders_tests::shape(&p)
            .iter()
            .filter(|r| *r == "front")
            .count(),
        1,
        "the shell pane is hidden"
    );
    choose(&mut p, &["api", "deploy", "db", "front", "docs"]);
    p.key(Key::Char('.'));
    assert!(has(&p, Item::Join) && has(&p, Item::FoldGroups));
}

/// "N of M" counts tabs as the bar's does: a tab with two agent panes is one. Negatives: rows counted, `Select its tabs  2 of 3` and
/// `Join … 6 of 7`.
#[test]
fn counts_are_of_tabs_not_rows() {
    let two_panes = two_groups().replace(
        r#"{"session":"s","window":5,"#,
        r#"{"session":"s","window":4,"window_id":4,"pane_id":8,"window_name":"front","command":"claude","state":"working","path":"/srv/example/front","title":"","activity":5,"group":"web"},{"session":"s","window":5,"#,
    );
    let mut p = panel(&two_panes);
    choose(&mut p, &["docs"]);
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    let t = text(&mut p, 100, 30);
    assert!(t.contains(" web group · 2 tabs "), "{t}");
    assert!(t.contains("Select its tabs  1 of 2"), "{t}");
    p.key(Key::Esc);
    p.end_selection();
    cursor_on(&mut p, "infra");
    p.key(Key::Char('a'));
    cursor_on(&mut p, "web");
    p.key(Key::Char('a'));
    cursor_on(&mut p, "notes");
    p.key(Key::Char('a'));
    p.key(Key::Char('.'));
    let t = text(&mut p, 100, 30);
    assert!(t.contains("Join the groups into one…  5 of 6"), "{t}");
}

/// Swap the two: exactly two tabs, both of this machine, and nothing else; dim where they are in two groups or two sessions (group.rs swap
/// refuses both). Negative: with another machine's row too it is not there.
#[test]
fn swap_the_two_holds_for_two_tabs_of_this_machine() {
    let mut p = panel(&two_groups());
    choose(&mut p, &["front", "docs"]);
    p.key(Key::Char('.'));
    assert!(has(&p, Item::Swap));
    assert_eq!(
        p.key(Key::Char('w')),
        Then::Swap {
            server: 1,
            one: 4,
            other: 5
        }
    );
    assert!(names(&p).is_empty() && p.sel_menu.is_none());
    // of two groups: dim, says why, does nothing
    choose(&mut p, &["api", "front"]);
    p.key(Key::Char('.'));
    assert!(has(&p, Item::Swap));
    assert_eq!(p.key(Key::Char('w')), Then::Stay);
    assert!(text(&mut p, 100, 30).contains("Swap the two: not in one group"));
    // another machine's row with them: not there
    choose(&mut p, &["front", "db"]);
    p.key(Key::Char('.'));
    assert!(!has(&p, Item::Swap));
    // three: not there
    choose(&mut p, &["front", "docs", "notes"]);
    p.key(Key::Char('.'));
    assert!(!has(&p, Item::Swap));
    // two sessions: dim
    let two = two_groups().replace(
        r#""session":"s","window":5,"#,
        r#""session":"t","window":5,"#,
    );
    let mut q = panel(&two);
    choose(&mut q, &["front", "docs"]);
    q.key(Key::Char('.'));
    assert_eq!(q.key(Key::Char('w')), Then::Stay);
    assert!(text(&mut q, 100, 30).contains("in 2 sessions: tabs trade places in one"));
    // and side by side says why too
    assert_eq!(q.key(Key::Char('v')), Then::Stay);
    assert!(text(&mut q, 100, 30).contains("in 2 sessions: it joins one session's tabs"));
}

/// Show side by side in one tab: two to four tabs of this machine (side.rs rule), counted against all where some are another machine's;
/// it hands them to the door. Negatives: one tab of this machine, or five tabs, and it is not there.
#[test]
fn side_by_side_holds_for_two_to_four_of_this_machine() {
    let mut p = panel(&two_groups());
    choose(&mut p, &["api", "front", "db"]);
    p.key(Key::Char('.'));
    assert!(text(&mut p, 100, 30).contains("v   Show side by side in one tab  2 of 3"));
    assert_eq!(
        p.key(Key::Char('v')),
        Then::Door {
            act: Act::Side,
            windows: Tabs {
                server: 1,
                ids: vec![1, 4]
            }
        }
    );
    assert!(names(&p).is_empty());
    // where the bar dims it, dim with the bar's why: one tab of this machine, five tabs
    choose(&mut p, &["api", "db"]);
    p.key(Key::Char('.'));
    assert_eq!(p.key(Key::Char('v')), Then::Stay);
    assert!(text(&mut p, 100, 30).contains("this machine's tabs only"));
    choose(&mut p, &["api", "deploy", "front", "docs", "notes"]);
    p.key(Key::Char('.'));
    assert_eq!(p.key(Key::Char('v')), Then::Stay);
    let five = daneel_i18n::menus::SIDE_TOO_MANY_TABS
        .fill(&[&5])
        .to_string();
    assert!(text(&mut p, 100, 30).contains(&five), "{five}");
    // one row alone: not there
    choose(&mut p, &["api"]);
    p.key(Key::Char('.'));
    assert!(!has(&p, Item::Side));
    // a tab whose rows are in two sessions is linked: it would close in the other one, and the bar leaves it out
    let linked = two_groups().replace(
        r#"{"session":"s","window":5,"window_id":5,"pane_id":5,"#,
        r#"{"session":"t","window":4,"window_id":4,"pane_id":9,"window_name":"front2","command":"claude","state":"working","path":"/srv/example/front","title":"","activity":5},{"session":"s","window":5,"window_id":5,"pane_id":5,"#,
    );
    let mut q = panel(&linked);
    choose(&mut q, &["front", "docs"]);
    q.key(Key::Char('.'));
    assert_eq!(q.key(Key::Char('v')), Then::Stay);
    let why = daneel_i18n::menus::SIDE_LINKED.get();
    assert!(text(&mut q, 100, 30).contains(why), "{why}");
}

/// Join the groups into one… and Fold the groups: two whole groups or more among the chosen rows, another machine's rows of them too.
/// Join is Put in group… over the whole groups' rows, the first group's name to keep or type over; Fold the groups folds the open ones.
/// Negative: one whole group and part of another, and neither is there.
#[test]
fn two_whole_groups_join_or_fold() {
    let mut p = panel(&two_groups());
    choose(&mut p, &["api", "deploy", "db", "front", "docs", "notes"]);
    p.key(Key::Char('.'));
    let t = text(&mut p, 100, 30);
    assert!(t.contains("i   Join the groups into one…  5 of 6"), "{t}");
    assert!(t.contains("f   Fold the groups"), "{t}");
    // refused at its key while another item is done, its menu kept (negative: without the refusal its line opened)
    p.acting = true;
    assert_eq!(p.key(Key::Char('i')), Then::Stay);
    assert!(p.renaming.is_none() && p.sel_menu.is_some());
    p.acting = false;
    p.key(Key::Char('i'));
    assert!(text(&mut p, 100, 30).contains("rename join 2 groups into ›"));
    for _ in 0.."infra".len() {
        p.key(Key::Backspace);
    }
    for c in "all".chars() {
        p.key(Key::Char(c));
    }
    let Then::PutInGroup { name, windows, far } = p.key(Key::Enter) else {
        panic!("not Put in group")
    };
    assert_eq!(name, "all");
    assert_eq!(windows.ids, [1, 2, 4, 5]);
    assert_eq!(far, ["host-b/1-2/3"]);
    // Fold the groups: both open, both folded
    choose(&mut p, &["api", "deploy", "db", "front", "docs"]);
    p.key(Key::Char('.'));
    assert_eq!(
        p.key(Key::Char('f')),
        Then::FoldGroups(vec!["infra".to_owned(), "web".to_owned()])
    );
    assert!(p.folders.iter().filter(|f| f.folded).count() == 2);
    assert!(names(&p).is_empty());
    // both folded: nothing to fold, the item goes; Join stays
    choose(&mut p, &["api", "front", "docs"]);
    // db and deploy are under infra's folded folder: `a` on it takes them
    cursor_on(&mut p, "infra");
    p.key(Key::Char('a'));
    p.key(Key::Char('.'));
    assert!(has(&p, Item::Join) && !has(&p, Item::FoldGroups));
    p.key(Key::Esc);
    // one whole group and part of another: neither
    let mut q = panel(&two_groups());
    choose(&mut q, &["front", "docs", "api"]);
    q.key(Key::Char('.'));
    assert!(!has(&q, Item::Join) && !has(&q, Item::FoldGroups));
}

/// Where none of them holds the menu is `ITEMS`, row for row: the golden frames of the selection's menu keep their height.
#[test]
fn where_none_holds_the_menu_is_as_before() {
    let mut p = panel(&two_groups());
    choose(&mut p, &["notes"]);
    p.key(Key::Char('.'));
    assert_eq!(items(&p), ITEMS);
    // two rows: side by side is there, dim with the bar's why where it cannot join (one tab here, one there)
    choose(&mut p, &["front", "db"]);
    p.key(Key::Char('.'));
    let mut with_side = ITEMS[..4].to_vec();
    with_side.extend([Some(Item::Side), None]);
    with_side.extend_from_slice(&ITEMS[4..]);
    assert_eq!(items(&p), with_side);
    assert_eq!(p.key(Key::Char('v')), Then::Stay);
    assert!(
        text(&mut p, 100, 30).contains("Show side by side in one tab: this machine's tabs only")
    );
}

/// A group's own menu acts on every pane of the group, not only its folder's rows on screen: a shell tab of web, hidden, is among its targets
/// and in its title's count, so Put in group… and Take out do not split the group. Negative: with the folder's rows on screen, sh is not.
#[test]
fn a_groups_menu_acts_on_its_hidden_rows_too() {
    let shell = two_groups().replace(
        r#"{"session":"s","window":6,"#,
        r#"{"session":"s","window":7,"window_id":7,"pane_id":7,"window_name":"sh","command":"bash","state":null,"path":"/srv/example","title":"","activity":5,"group":"web"},{"session":"s","window":6,"#,
    );
    let mut p = panel(&shell);
    assert!(!crate::folders_tests::shape(&p).contains(&"sh".to_owned()));
    cursor_on(&mut p, "web");
    p.key(Key::Char('.'));
    let of: Vec<&str> = p
        .targets()
        .into_iter()
        .map(|(h, q)| p.hosts[h].panes[q].window_name.as_str())
        .collect();
    assert!(
        of.contains(&"sh") && of.contains(&"front") && of.contains(&"docs"),
        "{of:?}"
    );
    assert!(!of.contains(&"api"), "{of:?}");
    assert!(text(&mut p, 100, 30).contains(" web group · 3 tabs "));
}

/// A group only another machine has (host-b's ops, as after a rename that did not reach it): its folder's Rename… and Take out are not dim
/// for having no tab here, and go by its name (bar_menu/far.rs `everywhere` reaches it there): what "rename web again" in a result means.
/// Negative: with Rename…'s early `None` in sel_why taken out, Rename… was dim with "none of this machine" and its line did not open.
#[test]
fn a_group_only_another_machine_has_is_renamed_and_taken_out_by_its_name() {
    let answer = format!(
        r#"{{"hosts":[{},{}]}}"#,
        host("host-a", &[pane(1, "api", r#""done""#, None)]),
        host("host-b", &[pane(3, "db", r#""working""#, Some("ops"))]),
    );
    let mut p = panel(&answer);
    cursor_on(&mut p, "ops");
    p.key(Key::Char('.'));
    assert!(p.sel_menu.as_ref().is_some_and(|m| m.group.is_some()));
    assert_eq!(p.sel_why(Item::Rename), None);
    assert_eq!(p.sel_why(Item::TakeOut), None);
    p.key(Key::Char('r'));
    assert!(p.renaming.is_some());
    for _ in 0.."ops".len() {
        p.key(Key::Backspace);
    }
    for c in "infra".chars() {
        p.key(Key::Char(c));
    }
    assert_eq!(
        p.key(Key::Enter),
        Then::RenameGroup {
            old: "ops".to_owned(),
            new: "infra".to_owned()
        }
    );
    cursor_on(&mut p, "ops");
    p.key(Key::Char('.'));
    assert_eq!(
        p.key(Key::Char('o')),
        Then::GroupOut {
            name: "ops".to_owned()
        }
    );
}
