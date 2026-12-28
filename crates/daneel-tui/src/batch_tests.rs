//! The list changes between the draw and what a person does (coordinator 01:15, after the row-menu flake): the row above gone, the order
//! changed, the selected row gone, each arriving as `news` before the key or the click, with the render the loop does before a key or a
//! click that follows another event of its batch (run.rs). An acting key hits the row shown or is refused; a click on a row never acts; a
//! click on a menu item acts on the menu's own pane or on nothing.

use crate::folders_tests::{cursor_on, panel};
use crate::model::{Line, Panel, Then};
use crate::rowmenu::ITEMS;
use daneel_client::panel::from_wire;
use daneel_core::keymap::Do;
use daneel_term::{Key, Mouse};

fn pane(id: u32, window: u32, name: &str, state: &str) -> String {
    format!(
        r#"{{"session":"s","window":{window},"window_id":{id},"pane_id":{id},"window_name":"{name}","command":"claude","state":"{state}","path":"/srv/example/{name}","title":"","activity":5}}"#
    )
}

fn answer(panes: &[(u32, u32, &str)]) -> String {
    let p: Vec<String> = panes
        .iter()
        .map(|&(i, w, n)| pane(i, w, n, "idle"))
        .collect();
    format!(
        r#"{{"hosts":[{{"host":"host-a","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{}]}}]}}"#,
        p.join(",")
    )
}

fn news(p: &mut Panel, a: &str) {
    p.news(
        from_wire(&daneel_json::parse(a).expect("JSON")).expect("an answer"),
        0,
    );
}

const ALL: &[(u32, u32, &str)] = &[(1, 0, "one"), (2, 1, "two"), (3, 2, "three")];
const GONE: &str = "the selected row gone";

fn changes() -> [(&'static str, String); 3] {
    [
        (
            "the row above gone",
            answer(&[(2, 1, "two"), (3, 2, "three")]),
        ),
        (
            "the order changed",
            answer(&[(3, 0, "three"), (2, 1, "two"), (1, 2, "one")]),
        ),
        (GONE, answer(&[(1, 0, "one"), (3, 2, "three")])),
    ]
}

fn on_two() -> Panel {
    let mut p = panel(&answer(ALL));
    cursor_on(&mut p, "two");
    drop(p.render(80, 30));
    p
}

/// (a) Enter after the list changed: "two" opens, or, with "two" gone, the key is refused once with the slid words (cursor.rs takes_slid).
#[test]
fn an_acting_key_after_the_list_changed_hits_the_row_shown_or_is_refused() {
    for (what, after) in changes() {
        let mut p = on_two();
        news(&mut p, &after);
        drop(p.render(80, 30));
        let got = p.key(Key::Enter);
        if what == GONE {
            assert_eq!(got, Then::Stay, "{what}");
            assert_eq!(
                p.message.as_deref(),
                Some(daneel_i18n::common::SLID.get()),
                "{what}"
            );
            // refused once: the next Enter opens the row that is selected now, the one the person sees
            drop(p.render(80, 30));
            let now = p.selected().map(|(_, r)| r.pane_id).expect("a row");
            assert!(
                matches!(p.key(Key::Enter), Then::Open { pane, .. } if pane == now),
                "{what}: the second Enter"
            );
        } else {
            assert!(matches!(got, Then::Open { pane: 2, .. }), "{what}: {got:?}");
        }
    }
}

/// (b) A click on the screen row where "two" was drawn, after the list changed: it may select the row that is there now (LOW: the click map
/// is the layout of now), but it never acts; a right click's menu stands on the row it selected, which the menu then shows.
#[test]
fn a_click_on_a_row_after_the_list_changed_never_acts() {
    // the control: no change, and a left click on that row selects "two"
    {
        let mut p = on_two();
        p.key(Key::Home);
        drop(p.render(80, 30));
        let y = (0..p.rows.len())
            .find(|&y| p.rows[y].is_some_and(|l| matches!(p.lines[l], Line::Pane { host, pane, .. } if p.hosts[host].panes[pane].window_name == "two")))
            .expect("two drawn");
        assert_eq!(
            p.mouse(Mouse {
                button: 0,
                x: 10,
                y: u16::try_from(y).expect("row"),
                press: true
            }),
            Then::Stay
        );
        assert_eq!(
            p.selected().map(|(_, r)| r.window_name.as_str()),
            Some("two")
        );
    }
    for (what, after) in changes() {
        for button in [0u16, 2] {
            let mut p = on_two();
            let y = (0..p.rows.len())
                .find(|&y| {
                    p.rows[y].is_some_and(|l| {
                        matches!(p.lines[l], Line::Pane { host, pane, .. } if p.hosts[host].panes[pane].window_name == "two")
                    })
                })
                .expect("two drawn");
            news(&mut p, &after);
            drop(p.render(80, 30));
            let got = p.mouse(Mouse {
                button,
                x: 10,
                y: u16::try_from(y).expect("row"),
                press: true,
            });
            assert_eq!(got, Then::Stay, "{what}, button {button}");
            assert!(p.renaming.is_none(), "{what}: a click started nothing");
            if button == 2 {
                let m = p.menu.as_ref().expect("a right click opens a menu");
                let (h, r) = p.selected().expect("a row under the menu");
                assert!(
                    m.pane == r.pane_id && m.host == h.name,
                    "{what}: the menu stands on the row it selected"
                );
            }
        }
    }
}

/// (c) A click on the menu's Open where it was drawn, after the list changed: it opens "two", or (the menu gone with its row, or moved) does
/// nothing; never another pane. (Snooze is dim on an idle row: its click only says why.)
#[test]
fn a_click_on_a_menu_item_after_the_list_changed_acts_on_the_menus_pane_or_not_at_all() {
    let open = ITEMS
        .iter()
        .position(|i| *i == Some(Do::Open))
        .expect("Open");
    // the control: no change, and the click where Open was drawn opens "two" (so the cases below click a real item)
    {
        let mut p = on_two();
        p.key(Key::Char('.'));
        drop(p.render(80, 30));
        let &(y, x0, _, _) = p
            .menu_rows
            .iter()
            .find(|r| r.3 == open)
            .expect("Open drawn");
        drop(p.render(80, 30));
        let got = p.mouse(Mouse {
            button: 0,
            x: u16::try_from(x0).expect("col"),
            y: u16::try_from(y).expect("row"),
            press: true,
        });
        assert!(
            matches!(got, Then::Open { pane: 2, .. }),
            "no change: {got:?}"
        );
    }
    for (what, after) in changes() {
        let mut p = on_two();
        p.key(Key::Char('.'));
        drop(p.render(80, 30));
        let &(y, x0, _, _) = p
            .menu_rows
            .iter()
            .find(|r| r.3 == open)
            .expect("Open drawn");
        news(&mut p, &after);
        drop(p.render(80, 30));
        let got = p.mouse(Mouse {
            button: 0,
            x: u16::try_from(x0).expect("col"),
            y: u16::try_from(y).expect("row"),
            press: true,
        });
        // measured: with the row above gone the menu moves up with its row, and the click lands on the item now there (Snooze, dim on an
        // idle row: it only says why; the click map is the layout of now, a LOW in backlog-bugs.md); the order kept the menu where it was,
        // and Open opens "two"; the menu went with its row
        assert!(p.renaming.is_none(), "{what}: nothing started");
        let want_open = what == "the order changed";
        assert_eq!(
            matches!(got, Then::Open { pane: 2, .. }),
            want_open,
            "{what}: {got:?}"
        );
        assert!(want_open || got == Then::Stay, "{what}: {got:?}");
    }
}
