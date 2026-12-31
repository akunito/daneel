//! The tab menu by the right button (nix/tmux/bar.nix), on the real configuration: it opens at the release and its items are taken at a
//! release, so that the submenu an item opens never lies under a button still held, where tmux 3.8a takes that button's release for a choice.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;
#[path = "support/menu_rows.rs"]
mod menu_rows;

use desk::{Desk, READY, SEE, desk};
use std::time::Duration;

/// The right button, as a terminal numbers it; with motion, 32 more.
const RIGHT: u8 = 2;

/// A desk whose tab menu runs a stand-in for `daneel`: `menu export` and `menu tab-host` open, as `daneel menu` does (menu.rs argv_for: -O -M,
/// where the tab menu was), a submenu of `rows` rows (36: taller than the window, so that it lies under the pointer wherever that is); a row of it that is
/// chosen says which.
/// Its first tab, `zulu`, is current, and shows another machine by its options (so that the menu has Host ▸).
fn menu_desk(name: &str, rows: usize) -> Option<Desk> {
    let d = desk(name)?;
    d.here.ok(&["set-option", "-g", "automatic-rename", "off"]);
    let rows: String = (1..=rows)
        .map(|n| format!(" 'row-{n:02} of the submenu' '' 'set -g @chosen {n}'"))
        .collect();
    let script = d.here.root().join("standin");
    let text = format!(
        "#!/bin/sh\ncase \"$1 $2\" in 'menu export' | 'menu tab-host') exec tmux -S '{}' display-menu -O -M -c \"$DANEEL_CLIENT\" -t lab: -x L -y '{}' -T sub{rows} ;; esac\n",
        d.here.sock(),
        daneel_client::menu::ABOVE_PARENT,
    );
    std::fs::write(&script, text).expect("write");
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(&script, mode).expect("chmod");
    let mut keys = String::new();
    for key in ["MouseUp3Status", "MouseDown3Status", "MouseDragEnd3Status"] {
        // a filter, as `list-keys -T root KEY` fails where the key is unbound
        let all = d.here.ok(&["list-keys", "-T", "root"]);
        let of = |l: &&str| l.split_whitespace().any(|w| w == key);
        for line in all.lines().filter(of) {
            keys.push_str(&own(line, script.to_str().expect("UTF-8")));
            keys.push('\n');
        }
    }
    let file = d.here.root().join("own.conf");
    std::fs::write(&file, keys).expect("write");
    d.here.ok(&["source-file", file.to_str().expect("UTF-8")]);
    d.here.ok(&["rename-window", "-t", "lab:0", "zulu"]);
    d.here.ok(&[
        "set-option",
        "-w",
        "-t",
        "lab:0",
        "@daneel_target",
        "host-b/1-2/3",
    ]);
    d.out.wait(&SEE, |t| t.contains("zulu"));
    Some(d)
}

/// That line with every `…/bin/daneel` of the configuration as `program`.
fn own(line: &str, program: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(end) = rest.find("/bin/daneel ") {
        let from = rest[..end].rfind("/nix/store/").expect("a store path");
        out.push_str(&rest[..from]);
        out.push_str(program);
        out.push(' ');
        rest = &rest[end + "/bin/daneel ".len()..];
    }
    out.push_str(rest);
    out
}

fn mouse(d: &Desk, button: u8, x: usize, y: usize, up: bool) {
    let end = if up { 'm' } else { 'M' };
    let keys = format!("\x1b[<{button};{x};{y}{end}");
    d.out.press_when("lab:0", READY, &["-l", &keys]);
}

/// As `mouse`, where the bar's lines may have no room for READY.
fn mouse_on(d: &Desk, button: u8, x: usize, y: usize, up: bool) {
    let end = if up { 'm' } else { 'M' };
    let keys = format!("\x1b[<{button};{x};{y}{end}");
    d.out.press_when("lab:0", "tab", &["-l", &keys]);
}

fn hold(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms)); // sleep: a button is held for about that long
}

/// A mark that is drawn after what was sent before it was read.
fn settled(d: &Desk, mark: &str) -> String {
    d.here.ok(&["rename-window", "-t", "lab:0", mark]);
    d.out.wait(&SEE, |t| t.contains(mark))
}

/// Export as ▸ and Host ▸, held and quick, with the submenu under the pointer: nothing is chosen, and the submenu is open.
#[test]
fn a_click_that_opens_a_submenu_chooses_nothing_in_it() {
    let Some(d) = menu_desk("tabsub", 36) else {
        return;
    };
    let mut n = 0;
    for item in ["Export as", "Host host-b"] {
        for held in [600, 80] {
            let what = format!("{item}, held {held} ms");
            let (x, y) = d.at_settled("zulu");
            d.right_click_tab(x + 1, y, item);
            let (ix, iy) = d.at(item);
            hold(350);
            // the pointer goes there before the button: a press that no motion came before chooses nothing (docs/tmux-versions.md, 75)
            mouse(&d, 35, ix, iy, false);
            mouse(&d, 0, ix, iy, false);
            hold(held);
            // a hand moves by a cell before it lets go: a menu chooses only what a motion has highlighted (menu.c 3.8a: a release jumps to the
            // choice as it was, none without one)
            mouse(&d, 32, ix + 1, iy, false);
            mouse(&d, 0, ix + 1, iy, true);
            // the submenu, or a row of it chosen
            let chosen = || d.here.ok(&["show-options", "-gqv", "@chosen"]);
            let seen = d.out.wait(&SEE, |t| {
                t.contains("of the submenu") || !chosen().is_empty()
            });
            assert_eq!(chosen(), "", "{what}: a row was chosen");
            let row = seen.lines().nth(iy - 1).expect("the row");
            assert!(
                row.contains("of the submenu"),
                "{what}: the submenu is not under the pointer:\n{seen}"
            );
            n += 1;
            let seen = settled(&d, &format!("zulu{n}"));
            assert!(seen.contains("of the submenu"), "{what}:\n{seen}");
            assert_eq!(chosen(), "", "{what}: a row was chosen");
            d.out.press_when("lab:0", "of the submenu", &["Escape"]);
            d.out.wait(&SEE, |t| !t.contains("of the submenu"));
            d.here.ok(&["rename-window", "-t", "lab:0", "zulu"]);
        }
    }
}

/// The right press alone opens nothing; its release opens the menu, also where the hand slipped by a cell; a drag that began elsewhere and
/// ends on a tab opens none, also after a right click on that tab.
#[test]
fn the_tab_menu_opens_at_the_release() {
    let Some(d) = menu_desk("tabrel", 36) else {
        return;
    };
    let (x, y) = d.at_settled("zulu");
    let x = x + 1;
    mouse(&d, RIGHT, x, y, false);
    hold(600);
    let seen = settled(&d, "zulu1");
    assert!(!seen.contains("Export as"), "open at the press:\n{seen}");
    mouse(&d, RIGHT, x, y, true);
    d.out.wait(&SEE, |t| t.contains("Export as"));
    d.out.press_when("lab:0", "Export as", &["Escape"]);
    d.out.wait(&SEE, |t| !t.contains("Export as"));
    hold(350);
    mouse(&d, RIGHT, x, y, false);
    mouse(&d, RIGHT + 32, x + 1, y, false);
    mouse(&d, RIGHT, x + 1, y, true);
    d.out.wait(&SEE, |t| t.contains("Export as"));
    d.out.press_when("lab:0", "Export as", &["Escape"]);
    d.out.wait(&SEE, |t| !t.contains("Export as"));
    hold(350);
    // from a bare cell of the hosts line, which no binding takes and no menu opens over
    mouse(&d, RIGHT, 70, y + 1, false);
    mouse(&d, RIGHT + 32, x, y, false);
    mouse(&d, RIGHT, x, y, true);
    let seen = settled(&d, "zulu2");
    assert!(
        !seen.contains("Export as"),
        "a drag from elsewhere:\n{seen}"
    );
}

/// A double click on an item that opens a submenu, the hand moving by a cell between the two: the second press is in the submenu where it
/// covers the item, and a -O menu takes what a motion highlighted as a button goes down. So a submenu goes above the menu it comes from
/// (menu.rs ABOVE_PARENT): nothing is chosen. 16 rows, about what Export as ▸ and Host ▸ have.
#[test]
fn a_double_click_on_a_submenus_item_chooses_nothing() {
    let Some(d) = menu_desk("tabdouble", 16) else {
        return;
    };
    let chosen = || d.here.ok(&["show-options", "-gqv", "@chosen"]);
    for (n, item) in ["Export as", "Host host-b"].into_iter().enumerate() {
        let (x, y) = d.at_settled("zulu");
        d.right_click_tab(x + 1, y, item);
        let (ix, iy) = d.at(item);
        hold(350);
        mouse(&d, 35, ix, iy, false);
        mouse(&d, 0, ix, iy, false);
        mouse(&d, 0, ix, iy, true);
        // the worst case of a double click: the submenu is there when the second press comes
        d.out.wait(&SEE, |t| t.contains("of the submenu"));
        mouse(&d, 35, ix + 1, iy, false);
        mouse(&d, 0, ix + 1, iy, false);
        mouse(&d, 0, ix + 1, iy, true);
        settled(&d, &format!("zulu{n}"));
        assert_eq!(chosen(), "", "{item}: the second click chose a row");
        // a press outside a -O menu closes it
        d.out.wait(&SEE, |t| !t.contains("of the submenu"));
        d.here.ok(&["rename-window", "-t", "lab:0", "zulu"]);
    }
}

/// A double right click on a tab of an upper line of a tall bar chooses nothing, the menu open when the second click comes: tmux gives a menu
/// no position for the status lines (3.8a server-client.c, server_client_handle_menu_key), so a click there is outside it.
#[test]
fn a_double_right_click_on_an_upper_bar_line_chooses_nothing() {
    let Some(d) = menu_desk("tabupper", 8) else {
        return;
    };
    for n in 1..24 {
        let name = format!("tab{n:02}");
        d.here
            .ok(&["new-window", "-d", "-n", &name, "exec sleep 1000"]);
    }
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_ROWS_MAX", "6"]);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    d.size(45, 40);
    let tabs = || {
        d.here.ok(&[
            "list-windows",
            "-F",
            "#{window_index} #{window_name} #{window_active}",
        ])
    };
    let before = tabs();
    for line in [2, 4] {
        daneel_lab::until(
            "a tall bar",
            Duration::from_secs(10),
            Duration::from_millis(50),
            || {
                let n = d.here.ok(&["display-message", "-p", "#{status}"]);
                if n.trim().parse::<usize>().is_ok_and(|n| n >= 5) {
                    Ok(())
                } else {
                    Err(n)
                }
            },
        );
        d.at_settled("tab");
        let bar: usize = d
            .here
            .ok(&["display-message", "-p", "#{status}"])
            .trim()
            .parse()
            .expect("lines");
        // 1-based: the bar's first line is the row after the window's
        let y = 40 - bar + line;
        let seen = d.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
        let row = seen.lines().nth(y - 1).expect("the line");
        let at = row.find("tab").unwrap_or_else(|| panic!("no tab:\n{seen}"));
        let x = row[..at].chars().count() + 2;
        hold(350);
        mouse_on(&d, RIGHT, x, y, false);
        mouse_on(&d, RIGHT, x, y, true);
        let seen = d.out.wait(&SEE, |t| t.contains("Export as"));
        let bottom = seen
            .lines()
            .collect::<Vec<_>>()
            .iter()
            .rposition(|l| l.contains('╰'))
            .expect("the menu's border");
        assert!(
            bottom + 1 < y,
            "line {line}: the menu covers the pointer:\n{seen}"
        );
        mouse_on(&d, RIGHT, x, y, false);
        mouse_on(&d, RIGHT, x, y, true);
        d.out.wait(&SEE, |t| !t.contains("Export as"));
        assert_eq!(tabs(), before, "line {line}");
        assert_eq!(d.here.ok(&["show-options", "-gqv", "@chosen"]), "");
    }
}

/// A right drag from a tab to a pane ends where no tab menu binding is: what it left must not open that tab's menu when a later drag, from
/// elsewhere, ends on the tab.
#[test]
fn a_slip_off_a_tab_is_forgotten() {
    let Some(d) = menu_desk("tabforget", 8) else {
        return;
    };
    let (x, y) = d.at_settled("zulu");
    let x = x + 1;
    mouse(&d, RIGHT, x, y, false);
    mouse(&d, RIGHT + 32, 40, 3, false);
    mouse(&d, RIGHT, 40, 3, true);
    hold(350);
    mouse(&d, RIGHT, 70, y + 1, false);
    mouse(&d, RIGHT + 32, x, y, false);
    mouse(&d, RIGHT, x, y, true);
    let seen = settled(&d, "zulu1");
    assert!(!seen.contains("Export as"), "{seen}");
}

/// A right press on a tab whose drag ends at `end`, then a right drag from elsewhere that ends on that tab: it opens nothing.
fn drag_off_then_back(name: &str, end: impl Fn(&Desk) -> (usize, usize)) {
    let Some(d) = menu_desk(name, 8) else {
        return;
    };
    let (x, y) = d.at_settled("zulu");
    let x = x + 1;
    let (ex, ey) = end(&d);
    mouse(&d, RIGHT, x, y, false);
    mouse(&d, RIGHT + 32, ex, ey, false);
    mouse(&d, RIGHT, ex, ey, true);
    hold(350);
    // from the hosts line: a right press on the pane would open its menu, which takes what follows
    mouse(&d, RIGHT, 70, y + 1, false);
    mouse(&d, RIGHT + 32, x, y, false);
    mouse(&d, RIGHT, x, y, true);
    let seen = settled(&d, "zulu1");
    assert!(!seen.contains("Export as"), "{seen}");
}

/// A cell of the bar in no range is MouseDragEnd3StatusDefault, which no release binding of the tabs sees.
#[test]
fn a_slip_that_ends_beside_the_tabs_is_forgotten() {
    drag_off_then_back("tabbeside", |d| d.at("not running"));
}

#[test]
fn a_slip_that_ends_on_a_pane_in_copy_mode_is_forgotten() {
    drag_off_then_back("tabcopy", |d| {
        d.here.ok(&["copy-mode", "-t", "lab:0"]);
        (40, 3)
    });
}

/// The mark of a press says which client pressed: another client's drag that ends on the same tab opens nothing.
#[test]
fn another_clients_drag_onto_a_held_tab_opens_nothing() {
    let Some(d) = menu_desk("tabtwo", 8) else {
        return;
    };
    let attach = format!("exec env -u TMUX tmux -u -S '{}' attach", d.here.sock());
    // of the first client's size: a new window has the server's default, and the bar's lines then stand elsewhere on the second screen
    d.out
        .ok(&["new-window", "-d", "-t", "lab:1", "exec sleep 1000"]);
    d.out
        .ok(&["resize-window", "-t", "lab:1", "-x", "120", "-y", "40"]);
    d.out.ok(&["respawn-pane", "-k", "-t", "lab:1", &attach]);
    d.here.wait(&["list-clients"], |t| t.lines().count() == 2);
    let other = ["capture-pane", "-p", "-t", "lab:1"];
    d.out.wait(&other, |t| t.contains(READY));
    let (x, y) = d.at_settled("zulu");
    let x = x + 1;
    mouse(&d, RIGHT, x, y, false);
    hold(350);
    for (button, x, y, end) in [
        (RIGHT, 70, y + 1, 'M'),
        (RIGHT + 32, x, y, 'M'),
        (RIGHT, x, y, 'm'),
    ] {
        let keys = format!("\x1b[<{button};{x};{y}{end}");
        d.out.press_when("lab:1", READY, &["-l", &keys]);
    }
    d.here.ok(&["rename-window", "-t", "lab:0", "zulu1"]);
    let seen = d.out.wait(&other, |t| t.contains("zulu1"));
    assert!(!seen.contains("Export as"), "{seen}");
}

/// Where the menu titled `says` is drawn: its left column, its top row and its bottom row.
fn menu_box(seen: &str, says: &str) -> (usize, usize, usize) {
    let lines: Vec<&str> = seen.lines().collect();
    let (top, byte) = lines
        .iter()
        .enumerate()
        .find_map(|(y, l)| {
            let title = l.find(says)?;
            Some((y, l[..title].rfind('╭')?))
        })
        .unwrap_or_else(|| panic!("no menu {says} in\n{seen}"));
    let left = lines[top][..byte].chars().count();
    let bottom = (top..lines.len())
        .find(|&y| lines[y].chars().nth(left) == Some('╰'))
        .unwrap_or_else(|| panic!("no bottom of {says} in\n{seen}"));
    (left, top, bottom)
}

/// Put in group ▸ opens where the tab menu was and above it, not over the current tab, which is another one here and stands far from the
/// clicked one.
#[test]
fn put_in_group_opens_where_the_tab_menu_was() {
    let Some(d) = desk("tabaddplace") else {
        return;
    };
    // `bar-menu` reaches its server
    let dir = d.here.root().join("home/.config/daneel");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let config = format!(r#"{{"tmux":{{"socket":"{}"}}}}"#, d.here.sock());
    std::fs::write(dir.join("config.json"), config).expect("write");
    d.here.ok(&["set-option", "-g", "automatic-rename", "off"]);
    for tab in ["alpha", "bravo", "charlie", "delta", "echo"] {
        let made = d.here.ok(&[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{window_id}",
            "-n",
            tab,
            "exec sleep 1000",
        ]);
        if tab == "alpha" {
            d.here
                .ok(&["set-option", "-w", "-t", &made, "@daneel_group", "web"]);
        }
    }
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    d.here.ok(&["select-window", "-t", "lab:echo"]);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    let (x, y) = d.at_settled("bravo");
    d.right_click_tab(x + 1, y, "Put in group ▸");
    let seen = d.out.wait(&SEE, |t| t.contains("Put in group ▸"));
    let parent = menu_box(&seen, "bravo");
    d.out.press_when("lab:0", "Put in group ▸", &["p"]);
    let seen = d.out.wait(&SEE, |t| t.contains("put bravo in"));
    let sub = menu_box(&seen, "put bravo in");
    // its bottom at the parent's top (ABOVE_PARENT), or the parent's top row where the room above is less than it is tall
    assert_eq!(sub.0, parent.0, "left column\n{seen}");
    assert_eq!(sub.2 + 1, parent.1, "bottom row\n{seen}");
}

/// At 80x20 under `lines` status lines, from tabs of no group (bar.rows_max 12 shows them all) up to `to`.
fn short_room(d: &Desk, from: usize, to: usize, lines: &str) {
    for n in from..to {
        let name = format!("t{n:02}");
        d.here
            .ok(&["new-window", "-d", "-n", &name, "exec sleep 1000"]);
    }
    d.here
        .ok(&["set-environment", "-gh", "DANEEL_ROWS_MAX", "12"]);
    d.size(80, 20);
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    daneel_lab::until(
        "the status lines",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || match d.here.ok(&["display-message", "-p", "#{status}"]) {
            n if n.trim() == lines => Ok(()),
            n => Err(n),
        },
    );
    let last = format!("t{:02}", to - 1);
    d.out.wait(&SEE, |t| t.contains(&last) && t.contains(READY));
}

/// The tab menu where its least (13 lines) has no room, at 80x20 under eleven and twelve lines of tabs (8 and 7 rows): its rules go first,
/// then Export as ▸ and Host ▸, then the bottom up, never Close… or the bottom border. prefix u's keeps one rule, which a binding cannot take.
#[test]
fn a_tab_menu_in_a_short_room_keeps_close_and_its_border() {
    let Some(d) = desk("tabroom") else {
        return;
    };
    d.here.ok(&["set-option", "-g", "automatic-rename", "off"]);
    d.here.ok(&["rename-window", "-t", "lab:0", "zulu"]);
    let (w, view) = d.tab("exec sh -c 'exec cat' x view host-b end");
    d.runs(&view, "cat");
    for (option, value) in [
        ("@daneel_host", "host-b"),
        ("@daneel_target", "host-b/1-2/3"),
    ] {
        d.here.ok(&["set-option", "-w", "-t", &w, option, value]);
    }
    d.here.ok(&["rename-window", "-t", &w, "vtab"]);
    d.here.ok(&["select-window", "-t", "lab:0"]);
    // The view tab, in no group, stands in host-b's block, whose name opens the side column: two tabs a line, not three. Measured at 80x20:
    // 12 status lines with t00..t17, 13 from t00..t19 (30 and 33 tabs before machine blocks).
    short_room(&d, 0, 18, "12");
    let local = [
        "Open here",
        "Rename…",
        "Mark seen · it is not done",
        "Snooze 15 m · it does not ask",
    ];
    let open = |on: &str, title: &str| {
        let (x, y) = d.at_settled(on);
        let top = format!("╭─{title}");
        d.right_click_tab(x + 1, y, &top);
        menu_rows::rows(&d.out.wait(&SEE, |t| t.contains(&top)), title)
    };
    let close = |last: &str| {
        d.out.press_when("lab:0", last, &["Escape"]);
        d.out.wait(&SEE, |t| !t.contains(last));
    };
    let (items, whole) = open("t03", "t03");
    assert!(whole, "8 rows: no bottom border: {items:?}");
    assert_eq!(
        items,
        [&local[..], &["New tab after this", "Close…"]].concat(),
        "8 rows"
    );
    close("Close…");
    let (items, whole) = open("vtab", "host-b · vtab");
    assert!(whole, "8 rows, a view: no bottom border: {items:?}");
    assert_eq!(
        items,
        [
            "Open here",
            "View only",
            "Rename…",
            "Mark seen · it is not done",
            "Snooze 15 m · it does not ask",
            "Close view"
        ],
        "8 rows, a view"
    );
    close("Close view");
    // prefix u, on the current tab: one rule stays, and one item less
    d.out.press_when("lab:0", READY, &["C-b", "u"]);
    let seen = d.out.wait(&SEE, |t| t.contains("╭─zulu"));
    let (items, whole) = menu_rows::rows(&seen, "zulu");
    assert!(whole, "8 rows, prefix u: no bottom border: {items:?}");
    assert_eq!(
        items,
        [&local[..], &["-", "Close…"]].concat(),
        "8 rows, prefix u"
    );
    close("Close…");
    short_room(&d, 18, 20, "13");
    let (items, whole) = open("t03", "t03");
    assert!(whole, "7 rows: no bottom border: {items:?}");
    assert_eq!(items, [&local[..], &["Close…"]].concat(), "7 rows");
    close("Close…");
}
