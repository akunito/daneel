//! A menu stays open under the click that opened it (tmux 3.8: the release of that click lands in whatever is under the pointer then). The real
//! configuration, on a server whose client is in a pane of another one; keys and the screen only.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;

use desk::{READY, SEE, desk};
use std::time::Duration;

/// A right click opens the pane menu and leaves it open, wherever in the pane: with no room below, tmux put it under the pointer, and the
/// release of that same click closed it (found 2026-12-21, in the lowest rows of every screen).
#[test]
fn the_pane_menu_stays_open_on_every_row() {
    let Some(d) = desk("panerows") else { return };
    for row in [2, 20, 28, 29, 30, 31, 32, 34, 36, 38] {
        d.right_click(10, row, "Close pane");
        // a mark that is drawn after the release was read
        let mark = format!("row{row}");
        d.here.ok(&["rename-window", "-t", "lab:0", &mark]);
        let seen = d.out.wait(&SEE, |t| t.contains(&mark));
        assert!(seen.contains("Close pane"), "row {row}:\n{seen}");
        d.out.press_when("lab:0", "Close pane", &["Escape"]);
        d.out.wait(&SEE, |t| !t.contains("Close pane"));
    }
}

/// A client with no room for the pane menu over or under the pointer: it is beside it, whatever the folder is called.
#[test]
fn the_pane_menu_stays_open_on_a_low_screen() {
    let Some(d) = desk("panelow") else { return };
    d.size(80, 18);
    d.stays_open_at(&[(10, 2), (10, 7), (10, 9), (40, 8), (76, 8), (76, 6)], "e");
    d.size(80, 14);
    d.stays_open_at(&[(10, 2), (10, 7), (40, 8), (76, 8), (76, 6)], "l");
    let long = d
        .here
        .root()
        .join("a-folder-with-a-name-that-goes-on-and-on-and-on");
    std::fs::create_dir(&long).expect("mkdir");
    d.here.ok(&[
        "respawn-pane",
        "-k",
        "-t",
        "lab:0",
        "-c",
        long.to_str().expect("UTF-8"),
        "exec sh",
    ]);
    d.here.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "lab:0",
            "#{pane_current_path}",
        ],
        |t| t.contains("goes-on"),
    );
    d.stays_open_at(&[(20, 7), (40, 7), (60, 7)], "f");
    d.size(60, 14);
    d.stays_open_at(&[(1, 7), (29, 7), (30, 7), (31, 7), (60, 7)], "n");
}

/// Another client keeps the window smaller than this one: a menu is drawn in the window.
#[test]
fn the_pane_menu_stays_open_in_a_smaller_window() {
    let Some(d) = desk("panewin") else { return };
    d.here.ok(&["set-option", "-g", "window-size", "manual"]);
    d.here
        .ok(&["resize-window", "-t", "lab:0", "-x", "80", "-y", "14"]);
    d.here.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "lab:0",
            "#{window_width}x#{window_height}",
        ],
        |t| t.trim() == "80x14",
    );
    d.stays_open_at(&[(40, 7), (60, 7), (70, 7), (79, 7)], "s");
}

/// Split ▸ opens its menu as the button goes down: the release, on the item or a row beside it, chooses nothing there and does not close it.
#[test]
fn the_menu_of_split_stays_open() {
    let Some(d) = desk("splitmenu") else { return };
    // at the left edge, where the pane's own corner is; the first rows are those where the pane menu is at the top of the window
    for (h, rows) in [
        (40, &[1, 2, 4, 12, 20, 24, 26, 28, 30, 34, 38][..]),
        (16, &[1, 7, 12]),
        (14, &[1, 6, 11]),
    ] {
        d.size(120, h);
        for &row in rows {
            for slip in [-1, 0, 1] {
                d.right_click(8, row, "Close pane");
                d.click_slipping("Split", 3, slip);
                d.out.wait(&SEE, |t| t.contains("Right"));
                let mark = format!("split{h}.{row}.{slip}");
                d.here.ok(&["rename-window", "-t", "lab:0", &mark]);
                let seen = d.out.wait(&SEE, |t| t.contains(&mark));
                assert!(
                    seen.contains("Right"),
                    "{h} rows, row {row}, slipped {slip}:\n{seen}"
                );
                d.out.press_when("lab:0", "Right", &["Escape"]);
                d.out.wait(&SEE, |t| !t.contains("Right"));
            }
        }
    }
    // a screen with no room for both: a click that does not slip chooses nothing all the same
    for h in [12, 11] {
        d.size(120, h);
        d.right_click(8, 1, "Close pane");
        d.click_slipping("Split", 3, 0);
        let mark = format!("low{h}");
        d.here.ok(&["rename-window", "-t", "lab:0", &mark]);
        let seen = d.out.wait(&SEE, |t| t.contains(&mark));
        assert!(seen.contains("Right"), "{h} rows:\n{seen}");
        d.out.press_when("lab:0", "Right", &["Escape"]);
        d.out.wait(&SEE, |t| !t.contains("Right"));
    }
    assert_eq!(d.here.ok(&["list-panes"]).lines().count(), 1);
}

/// Rows that the tab menu has with every item (and rules), and the pane menu: the window's lines beyond them are `ROOM` (bar.nix `room`).
/// A tab of this machine has no View only (a view's tab has it or Type into it: 22 either way, Role ▸ the 22nd, bar.nix tabNeed).
const TAB_ROWS: usize = 22;
const PANE_ROWS: usize = 7;
const ROOM: usize = 2;
/// The client of `w` columns whose window is `rows` lines tall: the bar takes its own lines from the client's.
/// The client's current window `rows` high: sized again until it is, as the bar's lines may change meanwhile (slow rounds: a new tab came
/// one line short, 2 of 40).
fn window_of(d: &desk::Desk, w: usize, rows: usize) {
    d.size(w, 30);
    let client = d.here.ok(&["list-clients", "-F", "#{client_name}"]);
    let ask = |f: &str| -> usize {
        let got = d
            .here
            .ok(&["display-message", "-p", "-c", client.trim(), f]);
        got.trim().parse().expect("a number")
    };
    daneel_lab::until(
        "the window's height",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || {
            let height = ask("#{window_height}");
            if height == rows {
                return Ok(());
            }
            let bar = ask("#{e|-|:#{client_height},#{window_height}}");
            d.size(w, rows + bar);
            Err(format!("{height} lines"))
        },
    );
}
const UNBUILT: [&str; 7] = [
    "Peek",
    "Role ▸",
    "Send a file",
    "Private: not for the reviewer",
    "Move to",
    "Fork here",
    "Swap with",
];

/// The tab menu of a client one line under what it needs: no item that is not built, and New session…, Restart…, Close… and the border are on
/// the screen (measured on 3.8a: at 45x20 the whole menu was cut below its Snooze row and its last rows were out of reach); with the room, as before.
#[test]
fn the_tab_menu_drops_what_is_not_built_on_a_short_screen() {
    let Some(d) = desk("tabshort") else { return };
    for (h, built) in [(TAB_ROWS + ROOM - 1, false), (TAB_ROWS + ROOM, true)] {
        window_of(&d, 45, h);
        d.out.press_when("lab:0", READY, &["C-b", "u"]);
        let seen = d.out.wait(&SEE, |t| t.contains("Close…"));
        for item in ["New session…", "Restart…", "Close…", "Rename…"] {
            assert!(seen.contains(item), "{h} rows, no {item}:\n{seen}");
        }
        let last = seen.lines().rev().find(|l| l.contains('╰'));
        assert!(last.is_some(), "{h} rows, no bottom border:\n{seen}");
        for item in UNBUILT {
            assert_eq!(seen.contains(item), built, "{h} rows, {item}:\n{seen}");
        }
        assert!(
            !seen.contains("View only"),
            "{h} rows, a tab of this machine:\n{seen}"
        );
        d.out.press_when("lab:0", "Close…", &["Escape"]);
        d.out.wait(&SEE, |t| !t.contains("Close…"));
    }
    // a view's tab one line short: View only is built, so it stays, and so do Close view and the border
    let (w, view) = d.tab("exec sh -c 'exec cat' x view host-b end");
    d.runs(&view, "cat");
    d.here
        .ok(&["set-option", "-w", "-t", &w, "@daneel_host", "host-b"]);
    window_of(&d, 45, TAB_ROWS + ROOM - 1);
    d.out.press_when("lab:0", READY, &["C-b", "u"]);
    let seen = d.out.wait(&SEE, |t| t.contains("Close view"));
    assert!(
        seen.contains("View only") && seen.lines().any(|l| l.contains('╰')),
        "{seen}"
    );
    for item in UNBUILT {
        assert!(!seen.contains(item), "{item}:\n{seen}");
    }
}

/// Panel release check F4: with three rows of tabs at 45 columns (four status lines) the window is 16 lines at 45×20, 15 at 45×19 or with a
/// fourth row. The menu without its not-built items (15 rows and its border) is whole from 17 lines; at 16 it leaves out Copy target id, under
/// that the two swaps too, and under 14 Put in group ▸, so that it is whole down to 13 (measured on 3.8a, on a tab of this machine and on a view's).
#[test]
fn the_tab_menu_is_whole_under_three_rows_of_tabs() {
    let Some(d) = desk("tabtight") else { return };
    let (w, view) = d.tab("exec sh -c 'exec cat' x view host-b end");
    d.runs(&view, "cat");
    d.here
        .ok(&["set-option", "-w", "-t", &w, "@daneel_host", "host-b"]);
    // as `daneel` opens one: its Host ▸ is a row of its menu (audit: without it the view's menu was a row short, whole either way)
    d.here.ok(&[
        "set-option",
        "-w",
        "-t",
        &w,
        "@daneel_target",
        "host-b/1-2/3",
    ]);
    // seven tabs, as the release check had: at 45 columns the bar takes three rows of them
    for _ in 0..5 {
        d.here.ok(&["new-window", "-d", "exec cat"]);
    }
    // one column there: seven lines of tabs, of which bar.rows_max shows three, and the counts' line
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_ROWS_MAX", "3"]);
    d.size(45, 20);
    daneel_lab::until(
        "four status lines",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || {
            d.here.ok(&["refresh-client", "-S"]);
            let n = d.here.ok(&["display-message", "-p", "#{status}"]);
            if n.trim() == "4" { Ok(()) } else { Err(n) }
        },
    );
    // a tab in a group has Take out of the group and Group NAME ▸ as well: every step is two lines higher
    for (grouped, (h, copy, swaps, group)) in [
        (17, true, true, true),
        (16, false, true, true),
        (15, false, false, true),
        (14, false, false, true),
        (13, false, false, false),
    ]
    .into_iter()
    .map(|step| (false, step))
    .chain(
        [
            (19, true, true, true),
            (18, false, true, true),
            (17, false, false, true),
            (16, false, false, true),
            (15, false, false, false),
        ]
        .into_iter()
        .map(|step| (true, step)),
    ) {
        if grouped {
            for tab in ["lab:0", w.as_str()] {
                d.here
                    .ok(&["set-option", "-w", "-t", tab, "@daneel_group", "api"]);
            }
        }
        window_of(&d, 45, h);
        for (tab, last, own) in [
            ("lab:0", "Close…", "New tab after this"),
            (w.as_str(), "Close view", "Host host-b"),
        ] {
            d.here.ok(&["select-window", "-t", tab]);
            // not READY: with the tabs grouped, the scroll marks before it cut its last letter at this width
            d.out.press_when("lab:0", "daneel ?", &["C-b", "u"]);
            let seen = d.out.wait(&SEE, |t| t.contains(last));
            for item in [
                "Open here",
                "Rename…",
                "Mark seen",
                "Snooze",
                "Export as",
                "New session…",
                own,
                last,
            ] {
                assert!(seen.contains(item), "{h} rows, {tab}, no {item}:\n{seen}");
            }
            let border = seen.lines().any(|l| l.contains('╰'));
            assert!(border, "{h} rows, {tab}, no bottom border:\n{seen}");
            for (item, there) in [
                ("Copy target id", copy),
                ("Swap left", swaps),
                ("Swap right", swaps),
                ("Put in group ▸", group),
                ("Take out of the group", group && grouped),
                ("Group api ▸", group && grouped),
            ] {
                assert_eq!(
                    seen.contains(item),
                    there,
                    "{h} rows, {tab}, {item}:\n{seen}"
                );
            }
            d.out.press_when("lab:0", last, &["Escape"]);
            d.out.wait(&SEE, |t| !t.contains(last));
        }
        d.here.ok(&["select-window", "-t", "lab:0"]);
    }
}

/// The pane menu the same: Peek goes on a screen one line short of it, Close pane stays.
#[test]
fn the_pane_menu_drops_what_is_not_built_on_a_short_screen() {
    let Some(d) = desk("paneshort") else { return };
    for (h, built) in [(PANE_ROWS + ROOM - 1, false), (PANE_ROWS + ROOM, true)] {
        window_of(&d, 80, h);
        d.right_click(10, 2, "Close pane");
        let seen = d.out.wait(&SEE, |t| t.contains("Close pane"));
        // M greyed says why as its words: the shell asks for no mouse (Panel release check F5)
        for item in ["The app takes no clicks", "Swap with", "Break out", "╰"] {
            assert!(seen.contains(item), "{h} rows, no {item}:\n{seen}");
        }
        assert_eq!(seen.contains("Peek"), built, "{h} rows:\n{seen}");
        d.out.press_when("lab:0", "Close pane", &["Escape"]);
        d.out.wait(&SEE, |t| !t.contains("Close pane"));
    }
}

/// Split ▸ without Peek: its menu opens as the button goes down, and the release of a press at the left end, the middle or the right end of its
/// row, with the pane menu near either edge, must not close it or choose in it (measured: a submenu that tmux pulled back from the right edge
/// covered the right end).
#[test]
fn the_menu_of_split_stays_open_on_a_short_screen_at_both_edges() {
    let Some(d) = desk("splitshort") else { return };
    for (w, clicks) in [(80, [6, 75]), (45, [6, 40])] {
        window_of(&d, w, PANE_ROWS + ROOM - 1);
        for rc in clicks {
            // 45 columns: the menu (26 wide) leaves 19, no room on either side for a 16-column submenu (measured: it covers the last columns of the row)
            let ends = if w == 45 { 2 } else { 3 };
            for end in 0..ends {
                d.right_click(rc, 2, "Close pane");
                let seen = d.out.wait(&SEE, |t| t.contains("Close pane"));
                let (x, y) = d.at("Split");
                let line = seen.lines().nth(y - 1).expect("the row");
                // the cell before the menu's right border, 1-based
                let right = line
                    .chars()
                    .collect::<Vec<_>>()
                    .iter()
                    .rposition(|&c| c == '│')
                    .expect("the border");
                let at = [x, usize::midpoint(x, right), right][end];
                d.click_at(at, y, 0, "Split");
                let mark = format!("s{w}.{rc}.{end}");
                d.here.ok(&["rename-window", "-t", "lab:0", &mark]);
                let seen = d.out.wait(&SEE, |t| t.contains(&mark));
                assert!(
                    seen.contains("Right"),
                    "{w} columns, menu at {rc}, press {end} at {at}:\n{seen}"
                );
                d.out.press_when("lab:0", "Right", &["Escape"]);
                d.out.wait(&SEE, |t| !t.contains("Right"));
            }
        }
    }
    assert_eq!(d.here.ok(&["list-panes"]).lines().count(), 1);
}

/// A window taller than its client (window-size manual, as an ignore-size client leaves it): the client's lines decide what is left out.
#[test]
fn the_tab_menu_drops_what_is_not_built_where_the_window_is_taller_than_the_client() {
    let Some(d) = desk("tabtall") else { return };
    window_of(&d, 45, TAB_ROWS + ROOM - 1);
    d.here.ok(&["set-option", "-g", "window-size", "manual"]);
    d.here
        .ok(&["resize-window", "-t", "lab:0", "-x", "45", "-y", "28"]);
    d.here.wait(
        &["display-message", "-p", "-t", "lab:0", "#{window_height}"],
        |t| t.trim() == "28",
    );
    d.out.press_when("lab:0", READY, &["C-b", "u"]);
    // tmux puts the menu at the window's bottom, so its last rows are under the client's whatever is left out: the items are what is looked at
    let seen = d.out.wait(&SEE, |t| t.contains("Open here"));
    for item in UNBUILT {
        assert!(!seen.contains(item), "{item}:\n{seen}");
    }
}
