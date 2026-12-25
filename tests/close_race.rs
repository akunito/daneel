//! Close… and Restart… over several tabs act on the yes only while the one `if-shell -F` check of close.rs (`unchanged`) still holds: the same
//! server, the window, no pane of a view, no session that the question did not have. Each test here changes one of those after `one()` has read
//! the tab and before that `if-shell`, so that the check of that clause alone stands between the change and the act. (The pane that came since:
//! tests/bar_menu.rs, `split_at_the_last_moment`.)
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;

use daneel_i18n::{Lang, menus as text};
use desk::{Desk, READY, SEE, desk};
use std::time::Duration;

const CTRL: u8 = 16;

/// A desk with these tabs after its first one: zulu, then alpha and bravo (group api), charlie and delta (web), echo, foxtrot.
fn tabs(name: &str) -> Option<Desk> {
    let d = desk(name)?;
    let dir = d.here.root().join("home/.config/daneel");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let config = format!(r#"{{"tmux":{{"socket":"{}"}}}}"#, d.here.sock());
    std::fs::write(dir.join("config.json"), config).expect("write");
    d.here.ok(&["set-option", "-g", "automatic-rename", "off"]);
    // no saver: the stub configuration's path does not exist, and tmux shows that failure over the pane in view mode
    d.here.ok(&["set-option", "-g", "@daneel_save", ""]);
    d.here.ok(&["rename-window", "-t", ":0", "zulu"]);
    for (tab, group) in [
        ("alpha", "api"),
        ("bravo", "api"),
        ("charlie", "web"),
        ("delta", "web"),
        ("echo", ""),
        ("foxtrot", ""),
    ] {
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
        if !group.is_empty() {
            d.here
                .ok(&["set-option", "-w", "-t", &made, "@daneel_group", group]);
        }
    }
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    d.out
        .wait(&SEE, |t| t.contains("foxtrot") && t.contains("▾ web"));
    Some(d)
}

fn key(d: &Desk, on: &str, key: &str) {
    d.out.press_when("lab:0", on, &[key]);
}

/// Chooses those tabs by Ctrl+clicks and waits for the bar to say how many.
fn choose(d: &Desk, names: &[&str]) {
    for (n, name) in names.iter().enumerate() {
        let (x, y) = d.at(name);
        let keys = format!("\x1b[<{CTRL};{x};{y}M\x1b[<{CTRL};{x};{y}m");
        d.out.press_when("lab:0", READY, &["-l", &keys]);
        d.out
            .wait(&SEE, |t| t.contains(&format!("{} selected", n + 1)));
    }
}

/// The right button down and, as a hand does, up a moment later, on that text.
fn right_click(d: &Desk, on: &str) {
    let (x, y) = d.at(on);
    std::thread::sleep(Duration::from_millis(350)); // sleep: tmux takes a second press within 300 ms for a double click, and has no option for it
    let button = |end| format!("\x1b[<2;{};{y}{end}", x + 1);
    d.out.press_when("lab:0", READY, &["-l", &button('M')]);
    std::thread::sleep(Duration::from_millis(80)); // sleep: a button is held for about that long
    d.out.press_when("lab:0", READY, &["-l", &button('m')]);
}

/// The menu on the screen, by its title.
fn opened(d: &Desk, title: &str) -> String {
    d.out.wait(&SEE, |t| {
        t.lines().any(|l| l.contains('╭') && l.contains(title))
    })
}

/// Chooses alpha and bravo, opens their menu and takes Close… (`X`) or Restart… (`R`), whose question is on the screen then.
fn question(d: &Desk, key_of: &str, title: &str) {
    choose(d, &["alpha", "bravo"]);
    right_click(d, "alpha");
    opened(d, "2 tabs");
    let item = if key_of == "X" {
        "Close…"
    } else {
        "Restart…"
    };
    key(d, item, key_of);
    opened(d, title);
}

fn names(d: &Desk, session: &str) -> String {
    let all = d
        .here
        .ok(&["list-windows", "-t", session, "-F", "#{window_name}"]);
    all.lines().collect::<Vec<_>>().join(" ")
}

/// `then` runs once, right after close.rs's own `list-windows` (its `elsewhere`, the last read of `one()` before the `if-shell`), in the same
/// command queue: the read has been answered and checked, and the act has not been asked yet. The yes takes alpha before bravo (the bar's order,
/// the client being on zulu), so it is alpha that changes. tmux 3.8a gives a hook `hook_flag_F`, the -F of the command it follows (measured:
/// `list-windows -a -F 'abc #{window_id}'` gives `abc #{window_id}`), and only that `list-windows` asks for `@dnl_agent` in its -F: the bar's own
/// `list-windows -a`, which runs at any time, leaves the hook alone.
fn after_the_last_read(d: &Desk, then: &str) {
    let hook = format!(
        "if-shell -F '#{{m:*dnl_agent*,#{{hook_flag_F}}}}' \"set-hook -gu after-list-windows ; {then}\""
    );
    d.here.ok(&["set-hook", "-g", "after-list-windows", &hook]);
}

/// The toast of a yes that left `not` of its tabs alone, the first for the one reason that the act's own check gives (`guarded`): where a
/// precheck of `one()` or `act()` refused the tab instead, it says another reason, and the clause under test was not what held.
fn refused_at_the_act(counted: &daneel_i18n::T, done: u32, not: u32) -> String {
    let why = text::CHANGED.of(Lang::En);
    counted.fill_in(Lang::En, &[&done, &not, &why]).to_string()
}

fn id(d: &Desk, target: &str, format: &str) -> String {
    d.here.ok(&["display-message", "-p", "-t", target, format])
}

/// Whether the pane runs the very process of `@before` (respawn-pane keeps a pane's options and gives it a new pid).
fn same_process(d: &Desk, pane: &str) -> String {
    id(d, pane, "#{==:#{pane_pid},#{@before}}")
}

/// Clause `held`: another session takes alpha after `one()` read the sessions that have it. A Kill takes a window from every session.
#[test]
fn a_tab_linked_elsewhere_as_it_closes_is_left_alone() {
    let Some(d) = tabs("racelink") else {
        return;
    };
    let alpha = id(&d, ":1", "#{window_id}");
    question(&d, "X", "close 2 tabs?");
    after_the_last_read(
        &d,
        &format!(
            "new-session -d -s other 'exec sleep 1000' ; link-window -d -s '{alpha}' -t other:"
        ),
    );
    key(&d, "Close 2 tabs", "y");
    let said = refused_at_the_act(&text::CLOSED_SOME, 1, 1);
    d.out.wait(&SEE, |t| t.contains(&said));
    assert_eq!(names(&d, "lab"), "zulu alpha charlie delta echo foxtrot");
    assert!(
        names(&d, "other").contains("alpha"),
        "{}",
        names(&d, "other")
    );
}

/// Clause `views`: alpha becomes a view of another machine after `one()` read its panes. A restart of it would connect there again.
#[test]
fn a_tab_that_becomes_a_view_as_it_restarts_is_not_started_again() {
    let Some(d) = tabs("raceview") else {
        return;
    };
    let pane = id(&d, ":1", "#{pane_id}");
    question(&d, "R", "restart 2 tabs?");
    after_the_last_read(
        &d,
        &format!(
            "set-option -w -t '{pane}' @daneel_host host-b ; respawn-pane -k -t '{pane}' 'exec sleep 1000 # view host-b x' ; set-option -F -p -t '{pane}' @before '#{{pane_pid}}'"
        ),
    );
    key(&d, "Restart 2 tabs", "y");
    let said = refused_at_the_act(&text::RESTARTED_SOME, 1, 1);
    d.out.wait(&SEE, |t| t.contains(&said));
    assert_eq!(same_process(&d, &pane), "1");
}

/// Clause `here`: alpha's window goes after `one()` read its panes, and alpha's first pane, the one a restart keeps, is now alone in a new tab
/// that is the current one. The target `$S:@W` of a window that is gone resolves to the current window (if-shell's -t may fail; measured on
/// 3.8a by this test: with the clause out the restart takes that pane), whose panes are all the question's.
#[test]
fn a_tab_whose_window_goes_as_it_restarts_is_left_alone() {
    let Some(d) = tabs("racehere") else {
        return;
    };
    let first = id(&d, ":1", "#{pane_id}");
    let beside = d.here.ok(&[
        "split-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        ":1",
        "exec sleep 999",
    ]);
    d.here.ok(&[
        "set-option",
        "-F",
        "-p",
        "-t",
        &first,
        "@before",
        "#{pane_pid}",
    ]);
    question(&d, "R", "restart 2 tabs?");
    after_the_last_read(
        &d,
        &format!("break-pane -s '{first}' ; kill-pane -t '{beside}'"),
    );
    key(&d, "Restart 2 tabs", "y");
    let said = refused_at_the_act(&text::RESTARTED_SOME, 1, 1);
    d.out.wait(&SEE, |t| t.contains(&said));
    assert_eq!(same_process(&d, &first), "1");
}

/// Clause `server`: the server starts anew after the yes checked it (`act`) and before `one()` reads the tab. No hook can run on a server that
/// is not there yet, so a `tmux` of the test's own, first on the yes's PATH, stands for it: what `one()` asks (`list-panes`, `list-windows`,
/// `if-shell`) goes to a second server, made with the same session, window and pane ids, and the rest (the check of `act`, its toast) to the
/// first. Only the menu's commands have DANEEL_CLIENT: the bar's own calls are not sent there.
#[test]
fn a_server_started_anew_as_the_tabs_close_loses_none() {
    let Some(d) = tabs("raceserver") else {
        return;
    };
    let b = daneel_lab::Server::start("raceserver-b");
    b.ok(&["set-option", "-g", "default-shell", "/bin/sh"]);
    b.ok(&["set-option", "-g", "automatic-rename", "off"]);
    b.ok(&["rename-window", "-t", "lab:0", "new0"]);
    for n in 1..7 {
        let name = format!("new{n}");
        b.ok(&["new-window", "-d", "-n", &name, "exec sleep 1000"]);
    }
    let layout = "#{session_id} #{window_id} #{pane_id}";
    let of = |s: &daneel_lab::Server| s.ok(&["list-panes", "-s", "-t", "lab", "-F", layout]);
    // the yes's ids name tabs of the new server too
    assert_eq!(of(&b), of(&d.here));
    let path = std::env::var_os("PATH").expect("a PATH");
    let real = std::env::split_paths(&path)
        .map(|p| p.join("tmux"))
        .find(|p| p.is_file())
        .expect("tmux");
    let bin = d.here.root().join("bin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    // daneel's argv is `-N -u -S SOCKET VERB …` (daneel-transport local.rs)
    daneel_lab::write_program(
        &bin.join("tmux"),
        &format!(
            "#!/bin/sh\nif [ -n \"${{DANEEL_CLIENT-}}\" ] && [ \"$3\" = -S ]; then\n  case $5 in list-panes | list-windows | if-shell)\n    a=$1 b=$2; shift 4; set -- \"$a\" \"$b\" -S '{}' \"$@\" ;;\n  esac\nfi\nexec '{}' \"$@\"\n",
            b.sock(),
            real.display()
        ),
    );
    question(&d, "X", "close 2 tabs?");
    let path = format!("{}:{}", bin.display(), path.to_str().expect("a UTF-8 PATH"));
    d.here.ok(&["set-environment", "-g", "PATH", &path]);
    key(&d, "Close 2 tabs", "y");
    let said = refused_at_the_act(&text::CLOSED_SOME, 0, 2);
    let all = "new0 new1 new2 new3 new4 new5 new6";
    let b_names = || {
        let w = b.ok(&["list-windows", "-t", "lab", "-F", "#{window_name}"]);
        w.lines().collect::<Vec<_>>().join(" ")
    };
    daneel_lab::until(
        "the yes refused, or a tab gone",
        Duration::from_secs(10),
        Duration::from_millis(30),
        || {
            let seen = d.out.ok(&SEE);
            if seen.contains(&said) || b_names() != all {
                return Ok(());
            }
            Err(seen)
        },
    );
    assert_eq!(b_names(), all);
    assert_eq!(
        names(&d, "lab"),
        "zulu alpha bravo charlie delta echo foxtrot"
    );
}
