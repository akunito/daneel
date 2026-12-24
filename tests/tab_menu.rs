//! The tab menu by the right button (nix/tmux/bar.nix), on the real configuration: it opens at the release and its items are taken at a
//! release, so that the submenu an item opens never lies under a button still held, where tmux 3.8a takes that button's release for a choice.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;

use desk::{Desk, READY, SEE, desk};
use std::time::Duration;

/// The right button, as a terminal numbers it; with motion, 32 more.
const RIGHT: u8 = 2;

/// A desk whose tab menu runs a stand-in for `daneel`: `menu export` and `menu tab-host` open, as `daneel menu` does (menu.rs argv_for: -O -M,
/// at the tab), a submenu taller than the window, so that it lies under the pointer wherever that is; a row of it that is chosen says which.
/// Its first tab, `zulu`, is current, and shows another machine by its options (so that the menu has Host ▸).
fn menu_desk(name: &str) -> Option<Desk> {
    let d = desk(name)?;
    d.here.ok(&["set-option", "-g", "automatic-rename", "off"]);
    let rows: String = (1..=36)
        .map(|n| format!(" 'row-{n:02} of the submenu' '' 'set -g @chosen {n}'"))
        .collect();
    let script = d.here.root().join("standin");
    let text = format!(
        "#!/bin/sh\ncase \"$1 $2\" in 'menu export' | 'menu tab-host') exec tmux -S '{}' display-menu -O -M -c \"$DANEEL_CLIENT\" -t lab: -x W -y W -T sub{rows} ;; esac\n",
        d.here.sock(),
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
    let Some(d) = menu_desk("tabsub") else { return };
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
    let Some(d) = menu_desk("tabrel") else { return };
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
