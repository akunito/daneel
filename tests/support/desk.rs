//! The tmux bar's real configuration on a server whose client is in a pane of another one: what a person's keys, mouse and screen are.
#![allow(dead_code, reason = "each test file uses its own part")]

use daneel_lab::Server;
use std::time::Duration;

const CONF_VAR: &str = "DANEEL_TMUX_CONF";
pub const SEE: [&str; 4] = ["capture-pane", "-p", "-t", "lab:0"];

/// On the bar once it is all there: it gets its second line a moment after the client, and moves the tabs (a click before that was on another row).
pub const READY: &str = "daneel is not running";

pub struct Desk {
    pub out: Server,
    pub here: Server,
}

/// `None`: no configuration was built (the flake's packages.tmux-conf).
pub fn desk(name: &str) -> Option<Desk> {
    let Some(conf) = std::env::var_os(CONF_VAR) else {
        assert!(
            std::env::var_os("DANEEL_REQUIRE_TMUX_CONF").is_none(),
            "{CONF_VAR} is not set"
        );
        eprintln!("skipped: {CONF_VAR} is not set");
        return None;
    };
    let here = Server::start(&format!("{name}-in"));
    bar_on(&|a| here.ok(a), conf.to_str().expect("UTF-8"));
    let out = Server::start(&format!("{name}-out"));
    out.ok(&["resize-window", "-t", "lab:0", "-x", "120", "-y", "40"]);
    out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach(&here)]);
    here.wait(&["list-clients", "-F", "#{client_width}"], |t| {
        t.trim() == "120"
    });
    out.wait(&SEE, |t| t.contains(READY));
    Some(Desk { out, here })
}

/// The configuration of `conf` on a server that `tmux` reaches, its programs this build's: what `desk` makes of its own server, for a server
/// of the lab's hosts too.
pub fn bar_on(tmux: &dyn Fn(&[&str]) -> String, conf: &str) {
    tmux(&["set-option", "-g", "default-shell", "/bin/sh"]);
    tmux(&["source-file", conf]);
    // the bar's layout and `group` by this build: the configuration's own daneel may be a stub, and without a layout no tab is named
    let daneel = env!("CARGO_BIN_EXE_daneel");
    // the layout in the configuration's own guard (bar.nix `guarded`), its program, the last word, this build
    let rows = tmux(&["show-options", "-gv", "@daneel_rows"]);
    let (guard, program) = rows
        .trim()
        .rsplit_once(' ')
        .expect("the guard and its program");
    assert!(program.ends_with("/bin/daneel"), "{rows}");
    tmux(&[
        "set-option",
        "-g",
        "@daneel_rows",
        &format!("{guard} '{daneel}'"),
    ]);
    for (option, verb) in [
        ("@daneel_group_cmd", "group"),
        ("@daneel_select_cmd", "select"),
        ("@daneel_barmenu_cmd", "bar-menu"),
        ("@daneel_open_cmd", "bar open"),
        ("@daneel_menu_cmd", "menu"),
    ] {
        tmux(&["set-option", "-g", option, &format!("'{daneel}' {verb}")]);
    }
    // the prefix keys as the bar's line binds them, by this build (a stub binds none). --load's own bound is 900 ms (a configuration's load
    // waits on it); on two busy CPUs it ran out in 1 of about 100 setups (27 Dec), which no test here is about: that one failure, and no
    // other, is tried again, at most 10 times. It is exit 1 (HostTimeout) with "did not answer in time" (audit: the pattern wanted exit 3,
    // which is no tmux server, and never matched)
    tmux(&[
        "run-shell",
        &format!(
            "n=0; while :; do e=$('{daneel}' keys apply --load 2>&1 >/dev/null); r=$?; case $r:$e in 1:*'did not answer in time'*) [ $n -lt 9 ] || break ;; *) break ;; esac; n=$((n + 1)); done; [ -z \"$e\" ] || printf '%s\\n' \"$e\" >&2; exit $r"
        ),
    ]);
    tmux(&["set-option", "-g", "prefix", "C-b"]);
}

fn attach(here: &Server) -> String {
    format!("exec env -u TMUX tmux -u -S '{}' attach", here.sock())
}

impl Desk {
    /// The configuration's saver, guarded as it writes it (bar.nix `guarded`), around `program`; `None`: the stub configuration's own path,
    /// which does not exist (a failure, said on line 0 for 5 s).
    pub fn guarded_saver(&self, program: Option<&std::path::Path>) {
        let conf = std::env::var(CONF_VAR).expect("set: a desk was made");
        let text = std::fs::read_to_string(conf).expect("read");
        let line = text
            .lines()
            .find(|l| l.starts_with("set -g @daneel_save "))
            .expect("the configuration's saver");
        assert!(line.contains("/bin/daneel-save-probe"), "{line}");
        let line = match program {
            Some(p) => line.replace("/bin/daneel-save-probe", p.to_str().expect("UTF-8")),
            None => line.to_owned(),
        };
        let file = self.here.root().join("save.conf");
        std::fs::write(&file, format!("{line}\n")).expect("write");
        self.here
            .ok(&["source-file", file.to_str().expect("UTF-8")]);
    }

    /// A saver that exists and succeeds, guarded: each save adds a line to a file of the lab's (`saves`).
    pub fn saver(&self) {
        use std::os::unix::fs::PermissionsExt;
        let mark = self.here.root().join("saved");
        let stub = self.here.root().join("save-stub");
        std::fs::write(
            &stub,
            format!("#!/bin/sh\necho saved >>'{}'\n", mark.display()),
        )
        .expect("write");
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        self.guarded_saver(Some(&stub));
    }

    /// How many saves `saver`'s stub has made.
    pub fn saves(&self) -> usize {
        std::fs::read_to_string(self.here.root().join("saved"))
            .unwrap_or_default()
            .lines()
            .count()
    }

    /// A tab of its own that runs `program`, current: its window and pane.
    pub fn tab(&self, program: &str) -> (String, String) {
        // new-window expands -n itself: ##{ is #{ in the name, and #[ stays (measured on 3.8)
        let name = "web #[bg=red], ##{pid}";
        let made = [
            "new-window",
            "-P",
            "-F",
            "#{window_id} #{pane_id}",
            "-n",
            name,
            program,
        ];
        let ids = self.here.ok(&made);
        let (w, p) = ids.split_once(' ').expect("two");
        let is = ["display-message", "-p", "-t", w, "#{window_name}"];
        assert_eq!(self.here.ok(&is), "web #[bg=red], #{pid}");
        (w.to_owned(), p.to_owned())
    }

    pub fn runs(&self, pane: &str, program: &str) {
        self.here.wait(
            &[
                "display-message",
                "-p",
                "-t",
                pane,
                "#{pane_current_command}",
            ],
            |t| t.trim() == program,
        );
    }

    /// The tab menu by its key, then one of its items.
    pub fn choose(&self, item: &str, key: &str) {
        self.out.press_when("lab:0", READY, &["C-b", "u"]);
        self.out.press_when("lab:0", item, &[key]);
    }

    /// The right button down and up there, for the menu with that item.
    pub fn right_click(&self, x: usize, y: usize, item: &str) {
        std::thread::sleep(Duration::from_millis(350)); // sleep: tmux takes a second press within 300 ms for a double click, and has no option for it
        let press = |up| format!("\x1b[<2;{x};{y}{}", if up { 'm' } else { 'M' });
        self.out.press_when("lab:0", READY, &["-l", &press(false)]);
        self.out.press_when("lab:0", item, &["-l", &press(true)]);
    }

    /// The same on a tab, whose menu opens at the release (bar.nix): there is nothing to wait for between the two.
    #[allow(dead_code, reason = "used by some of the files that include this one")]
    pub fn right_click_tab(&self, x: usize, y: usize, item: &str) {
        std::thread::sleep(Duration::from_millis(350)); // sleep: tmux takes a second press within 300 ms for a double click, and has no option for it
        let press = |up| format!("\x1b[<2;{x};{y}{}", if up { 'm' } else { 'M' });
        self.out.press_when("lab:0", READY, &["-l", &press(false)]);
        std::thread::sleep(Duration::from_millis(80)); // sleep: a button is held for about that long
        self.out.press_when("lab:0", READY, &["-l", &press(true)]);
        self.out.wait(&SEE, |t| t.contains(item));
    }

    /// Where that text is on the screen: column and row, from 1.
    pub fn at(&self, text: &str) -> (usize, usize) {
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
    pub fn click_at(&self, x: usize, y: usize, slip: isize, seen: &str) {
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

    /// Where that text is once the screen stays as it is for 150 ms: the bar is drawn again after what came before, and below 24 columns its
    /// tabs move to other lines as it is (measured: a look before that clicked a row that was gone, 1 of 20). Not a proof that it is done: a
    /// layout job that has not run yet changes it later (audit).
    #[allow(dead_code, reason = "used by some of the files that include this one")]
    pub fn at_settled(&self, text: &str) -> (usize, usize) {
        let from = std::time::Instant::now();
        let mut last = String::new();
        loop {
            let (x, y) = self.at(text);
            let seen = self.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
            if seen == last {
                return (x, y);
            }
            assert!(
                from.elapsed() < Duration::from_secs(10),
                "the screen never stayed as it was:\n{seen}"
            );
            last = seen;
            std::thread::sleep(Duration::from_millis(150)); // sleep: the screen is the same this long apart, or it is looked at again
        }
    }

    /// Two clicks there within tmux's 300 ms, after a pause longer than that.
    #[allow(dead_code, reason = "used by some of the files that include this one")]
    pub fn double_click(&self, x: usize, y: usize) {
        self.double_click_in("lab:0", x, y);
    }

    /// The same in another pane of the outer server that shows a client (`second_client`).
    #[allow(dead_code, reason = "used by some of the files that include this one")]
    pub fn double_click_in(&self, pane: &str, x: usize, y: usize) {
        std::thread::sleep(Duration::from_millis(350)); // sleep: what came before is no first click of this one
        let click = format!("\x1b[<0;{x};{y}M\x1b[<0;{x};{y}m");
        // One write: tmux counts a double click when it handles the presses, and two writes let the second come past its 300 ms on a busy
        // machine (red at a load of 25 to 30; measured in bar_grid.rs a_double_click_is_one_however_slow_the_server_and_two_late_writes_are_none).
        let both = format!("\x1b[<35;{x};{y}M{click}{click}");
        self.out.press_when(pane, READY, &["-l", &both]);
    }

    /// The command that attaches a client of `here`, as the desk's own.
    pub fn attach(&self) -> String {
        attach(&self.here)
    }

    /// Another client of `here`, of the first one's size, in the outer server's window 1: that pane and the client's name.
    #[allow(dead_code, reason = "used by some of the files that include this one")]
    pub fn second_client(&self) -> (String, String) {
        let first = self.here.ok(&["list-clients", "-F", "#{client_name}"]);
        self.out
            .ok(&["new-window", "-d", "-t", "lab:1", &self.attach()]);
        self.out
            .ok(&["resize-window", "-t", "lab:1", "-x", "120", "-y", "40"]);
        let both = self.here.wait(
            &["list-clients", "-F", "#{client_width} #{client_name}"],
            |t| t.lines().filter(|l| l.starts_with("120 ")).count() == 2,
        );
        self.out.wait(&["capture-pane", "-p", "-t", "lab:1"], |t| {
            t.contains(READY)
        });
        let name = both
            .lines()
            .filter_map(|l| l.strip_prefix("120 "))
            .find(|n| *n != first.trim());
        (
            "lab:1".to_owned(),
            name.expect("the second client").to_owned(),
        )
    }

    /// A notch of the wheel there.
    #[allow(dead_code, reason = "used by some of the files that include this one")]
    pub fn wheel(&self, x: usize, y: usize, up: bool) {
        let button = if up { 64 } else { 65 };
        self.out
            .press_when("lab:0", READY, &["-l", &format!("\x1b[<{button};{x};{y}M")]);
    }

    pub fn click(&self, item: &str, dx: usize) {
        self.click_slipping(item, dx, 0);
    }

    /// `slip`: rows that the hand slips down by before the button is let go.
    pub fn click_slipping(&self, item: &str, dx: usize, slip: isize) {
        let (x, y) = self.at(item);
        self.click_at(x + dx, y, slip, item);
    }

    pub fn there(&self, window: &str) -> bool {
        self.here
            .ok(&["list-windows", "-a", "-F", "#{window_id}"])
            .lines()
            .any(|l| l == window)
    }

    pub fn gone(&self, window: &str) {
        self.here
            .wait(&["list-windows", "-a", "-F", "#{window_id}"], |t| {
                !t.lines().any(|l| l == window)
            });
    }

    /// The screen with the question on it, once it is there.
    pub fn asks(&self) -> String {
        self.out.wait(&SEE, |t| t.contains("Keep it"))
    }

    pub fn closed(&self) {
        self.out.wait(&SEE, |t| !t.contains("Keep it"));
    }

    /// The pane menu stays open under a right click at each of these places.
    #[track_caller]
    pub fn stays_open_at(&self, places: &[(usize, usize)], what: &str) {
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

    pub fn size(&self, w: usize, h: usize) {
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

    /// The left button down there and moved, by columns to the right and rows up from there; it stays down.
    pub fn drag(&self, from: (usize, usize), by: &[(usize, usize)]) {
        std::thread::sleep(Duration::from_millis(350)); // sleep: tmux takes a second press within 300 ms for a double click, and has no option for it
        let (x, y) = from;
        self.out
            .press_when("lab:0", READY, &["-l", &format!("\x1b[<0;{x};{y}M")]);
        // the first move waits for the bar as it was; the next ones for the drag's own words (`esc cancels`, `… the bar cancels`), which may stand where READY was
        for (n, (right, up)) in by.iter().enumerate() {
            let moved = format!("\x1b[<32;{};{}M", x + right, y - up);
            let drawn = if n == 0 { READY } else { "cancels" };
            self.out.press_when("lab:0", drawn, &["-l", &moved]);
        }
    }

    pub fn let_go(&self, x: usize, y: usize) {
        self.out
            .press_when("lab:0", READY, &["-l", &format!("\x1b[<0;{x};{y}m")]);
    }
}
