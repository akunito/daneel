//! A menu stays open under the click that opened it (tmux 3.8: the release of that click lands in whatever is under the pointer then). The real
//! configuration, on a server whose client is in a pane of another one; keys and the screen only.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_lab::Server;
use std::time::Duration;

const CONF_VAR: &str = "DANEEL_TMUX_CONF";
const SEE: [&str; 4] = ["capture-pane", "-p", "-t", "lab:0"];

/// On the bar once it is all there: it gets its second line a moment after the client, and moves the tabs (a click before that was on another row).
const READY: &str = "daneel is not running";

struct Desk {
    out: Server,
    here: Server,
}

/// `None`: no configuration was built (the flake's packages.tmux-conf).
fn desk(name: &str) -> Option<Desk> {
    let Some(conf) = std::env::var_os(CONF_VAR) else {
        assert!(
            std::env::var_os("DANEEL_REQUIRE_TMUX_CONF").is_none(),
            "{CONF_VAR} is not set"
        );
        eprintln!("skipped: {CONF_VAR} is not set");
        return None;
    };
    let here = Server::start(&format!("{name}-in"));
    here.ok(&["set-option", "-g", "default-shell", "/bin/sh"]);
    here.ok(&["source-file", conf.to_str().expect("UTF-8")]);
    here.ok(&["set-option", "-g", "prefix", "C-b"]);
    let out = Server::start(&format!("{name}-out"));
    out.ok(&["resize-window", "-t", "lab:0", "-x", "120", "-y", "40"]);
    let attach = format!("exec env -u TMUX tmux -u -S '{}' attach", here.sock());
    out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    here.wait(&["list-clients", "-F", "#{client_width}"], |t| {
        t.trim() == "120"
    });
    out.wait(&SEE, |t| t.contains(READY));
    Some(Desk { out, here })
}

impl Desk {
    /// The right button down and up there, for the menu with that item.
    fn right_click(&self, x: usize, y: usize, item: &str) {
        std::thread::sleep(Duration::from_millis(350)); // sleep: tmux takes a second press within 300 ms for a double click, and has no option for it
        let press = |up| format!("\x1b[<2;{x};{y}{}", if up { 'm' } else { 'M' });
        self.out.press_when("lab:0", READY, &["-l", &press(false)]);
        self.out.press_when("lab:0", item, &["-l", &press(true)]);
    }

    /// Where that text is on the screen: column and row, from 1.
    fn at(&self, text: &str) -> (usize, usize) {
        let seen = self.out.wait(&SEE, |t| t.contains(text));
        let found = seen
            .lines()
            .enumerate()
            .find_map(|(y, l)| l.find(text).map(|b| (l[..b].chars().count(), y)));
        let (x, y) = found.expect("just seen");
        (x + 1, y + 1)
    }

    /// The pointer goes there, the left button down, and up one cell further on: a click as a hand makes it. (A press that no motion came before
    /// chooses nothing: docs/tmux-versions.md, 75.)
    fn click_at(&self, x: usize, y: usize, slip: isize, seen: &str) {
        let to = |keys: String| self.out.press_when("lab:0", READY, &["-l", &keys]);
        self.out
            .press_when("lab:0", seen, &["-l", &format!("\x1b[<35;{x};{y}M")]);
        to(format!("\x1b[<0;{x};{y}M"));
        std::thread::sleep(Duration::from_millis(80)); // sleep: a button is held for about that long
        to(format!(
            "\x1b[<32;{0};{1}M\x1b[<0;{0};{1}m",
            x + 1,
            y.saturating_add_signed(slip)
        ));
    }

    /// `slip`: rows that the hand slips down by before the button is let go.
    fn click_slipping(&self, item: &str, dx: usize, slip: isize) {
        let (x, y) = self.at(item);
        self.click_at(x + dx, y, slip, item);
    }
}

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

impl Desk {
    /// The pane menu stays open under a right click at each of these places.
    #[track_caller]
    fn stays_open_at(&self, places: &[(usize, usize)], what: &str) {
        for (n, &(x, row)) in places.iter().enumerate() {
            self.right_click(x, row, "Close pane");
            let mark = format!("{what}{n}.");
            self.here.ok(&["rename-window", "-t", "lab:0", &mark]);
            let seen = self.out.wait(&SEE, |t| t.contains(&mark));
            assert!(seen.contains("Close pane"), "{what}, at {x},{row}:\n{seen}");
            self.out.press_when("lab:0", "Close pane", &["Escape"]);
            self.out.wait(&SEE, |t| !t.contains("Close pane"));
        }
    }

    fn size(&self, w: usize, h: usize) {
        self.out.ok(&[
            "resize-window",
            "-t",
            "lab:0",
            "-x",
            &w.to_string(),
            "-y",
            &h.to_string(),
        ]);
        let is = format!("{w}x{h}");
        self.here.wait(
            &["list-clients", "-F", "#{client_width}x#{client_height}"],
            |t| t.trim() == is,
        );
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
