//! What the bar says of a tab, and of a drag, is what is so (release check of f893cde). The real configuration; keys, mouse and the screen only.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;

use desk::{READY, SEE, desk};

/// What stands at the right end of the pill of tab 1, named "tab": its mark, after the name padded to the cell.
fn pill_end(seen: &str) -> Option<&str> {
    let (_, rest) = seen.split_once("\u{e0b6}1 tab")?;
    rest.split_once('\u{e0b4}').map(|(end, _)| end.trim())
}

/// ⧗ and "working" are an agent's, as in the counts and the panel. A program is one that runs, by a mark and a word of its own; a shell is idle.
#[test]
fn a_program_that_runs_is_no_agent_that_works() {
    let Some(d) = desk("barwords") else { return };
    for (program, state, mark, says) in [
        ("cat", "", Some('▸'), "— runs cat"),
        ("sh", "", None, "— idle"),
        ("sh", "working", Some('⧗'), "— working"),
        ("cat", "busy", Some('⧗'), "— working"),
        ("cat", "idle", None, "— idle"),
        ("dash", "", None, "— idle"),
        ("ksh", "", None, "— idle"),
    ] {
        // a shell by its name: dash and ksh may not be installed, so sh under their names
        let path = d.here.root().join(program);
        if matches!(program, "dash" | "ksh") && !path.exists() {
            let sh = String::from_utf8_lossy(&d.here.sh("command -v sh").stdout)
                .trim()
                .to_owned();
            daneel_lab::copy_program(sh.as_ref(), &path);
        }
        let run = if path.exists() {
            path.display().to_string()
        } else {
            program.to_owned()
        };
        let (w, p) = d.tab(&format!("exec {run}"));
        d.runs(&p, program);
        d.here.ok(&["rename-window", "-t", &w, "tab"]);
        // a second pane, for the title rows
        d.here.ok(&["split-window", "-d", "-t", &p, "exec sh"]);
        if !state.is_empty() {
            d.here.ok(&["set-option", "-p", "-t", &p, "@claude", state]);
        }
        d.here.ok(&["refresh-client", "-S"]);
        let end = mark.map_or(String::new(), String::from);
        let seen = d.out.wait(&SEE, |t| pill_end(t) == Some(&end));
        let title = seen.lines().next().expect("the title row");
        let word = says
            .trim_start_matches("— ")
            .split(' ')
            .next()
            .expect("a word");
        assert!(
            title.contains(&format!(" {word}")),
            "{program} {state}: {title}"
        );
        assert_eq!(
            seen.matches('⧗').count(),
            if mark == Some('⧗') { 2 } else { 0 },
            "{seen}"
        );
        d.out.press_when("lab:0", READY, &["C-b", "u"]);
        d.out.wait(&SEE, |t| t.contains(&format!("tab {says}")));
        d.out.press_when("lab:0", "Close…", &["Escape"]);
        d.out.wait(&SEE, |t| !t.contains("Close…"));
        d.here.ok(&["kill-window", "-t", &w]);
    }
}

/// The hint of a drag over a pane promises what a release does there: a tab of several panes is swapped, one pane goes to a side as well, and a
/// tab over itself gets nothing.
#[test]
fn a_drag_promises_what_the_tab_gets() {
    let Some(d) = desk("draghint") else { return };
    let (one, _) = d.tab("exec cat");
    d.here.ok(&["rename-window", "-t", &one, "one"]);
    let (two, p) = d.tab("exec cat");
    d.here.ok(&["rename-window", "-t", &two, "two"]);
    d.here.ok(&["split-window", "-d", "-t", &p, "exec cat"]);
    for (tab, current, says) in [
        ("1 one", "lab:0", "esc cancels · release in a zone drops"),
        (
            "2 two",
            "lab:0",
            "esc cancels · release in the middle swaps",
        ),
        ("1 one", "lab:1", "esc cancels"),
    ] {
        d.here.ok(&["select-window", "-t", current]);
        d.out.wait(&SEE, |t| t.contains(tab));
        let (x, y) = d.at(tab);
        d.drag((x, y), &[(3, 0), (6, 1), (12, 8), (30, 15), (31, 15)]);
        let seen = d
            .out
            .wait(&SEE, |t| t.lines().any(|l| l.contains("esc cancels")));
        let line = seen
            .lines()
            .find(|l| l.contains("esc cancels"))
            .expect("just seen");
        // at the end of the line, or before the ghost where the ghost leaves no room after it
        let from = &line[line.find("esc cancels").expect("just seen")..];
        let said = from.split('\u{e0b6}').next().expect("a part");
        assert_eq!(
            said.split("  ").next().map(str::trim_end),
            Some(says),
            "{tab} over {current}: {line}"
        );
        d.out.press_when("lab:0", "esc cancels", &["Escape"]);
        d.out.wait(&SEE, |t| !t.contains("esc cancels"));
        d.let_go(x + 31, y - 15);
    }
}

/// A held press on a tab is in the drag's key table, and the hosts line said PREFIX and the keys of prefix until the drag started
/// (client_prefix is 1 in any table but root's): the strip is for prefix alone.
#[test]
fn a_held_press_shows_no_prefix_strip() {
    let Some(d) = desk("heldprefix") else { return };
    d.here.ok(&["set-option", "-g", "automatic-rename", "off"]);
    d.here.ok(&["rename-window", "-t", "lab:0", "zulu"]);
    let (x, y) = d.at_settled("zulu");
    d.out
        .press_when("lab:0", READY, &["-l", &format!("\x1b[<0;{};{y}M", x + 1)]);
    d.here
        .wait(&["list-clients", "-F", "#{client_key_table}"], |t| {
            t.trim() == "daneel-drag"
        });
    d.here.ok(&["rename-window", "-t", "lab:0", "held"]);
    let seen = d.out.wait(&SEE, |t| t.contains("held"));
    assert!(!seen.contains("PREFIX"), "a held press:\n{seen}");
    d.let_go(x + 1, y);
    d.out.press_when("lab:0", READY, &["C-b"]);
    d.out.wait(&SEE, |t| t.contains("PREFIX"));
}

/// A dead pane runs nothing: tmux still names its program, and it is no ▸ (audit).
#[test]
fn a_dead_pane_runs_nothing() {
    let Some(d) = desk("bardead") else { return };
    let (w, p) = d.tab("echo open; exec cat");
    d.here.ok(&["rename-window", "-t", &w, "tab"]);
    d.here
        .ok(&["set-option", "-p", "-t", &p, "remain-on-exit", "on"]);
    d.runs(&p, "cat");
    d.here.ok(&["refresh-client", "-S"]);
    d.out.wait(&SEE, |t| pill_end(t) == Some("▸"));
    d.here.press_when(&p, "open", &["C-d"]);
    d.here
        .wait(&["display-message", "-p", "-t", &p, "#{pane_dead}"], |t| {
            t.trim() == "1"
        });
    assert_eq!(
        d.here
            .ok(&["display-message", "-p", "-t", &p, "#{E:@daneel_tab_state}"]),
        ""
    );
    d.here.ok(&["refresh-client", "-S"]);
    d.out.wait(&SEE, |t| pill_end(t) == Some(""));
}

/// Rename on a client under 24 columns is tmux's own prompt, and rename-window expands formats: a name with `#{pid}` or `#[` in it changed
/// as it was kept, and what was typed changed too (audit of R3, 8).
#[test]
fn a_narrow_rename_keeps_a_name_as_it_is() {
    let Some(d) = desk("barrename") else { return };
    let (w, _) = d.tab("exec cat");
    // the name goes through @daneel_rename, and that is gone after (audit: a version that left it lived)
    let left = |w: &str| {
        d.here
            .ok(&["show-options", "-wqv", "-t", w, "@daneel_rename"])
    };
    let name = || {
        d.here
            .ok(&["display-message", "-p", "-t", &w, "#{window_name}"])
    };
    d.size(22, 20);
    // kept: Enter on the old name
    d.choose("Rename", "r");
    d.out.press_when("lab:0", "rename", &["Enter"]);
    d.out.wait(&SEE, |t| !t.contains("rename"));
    assert_eq!(name(), "web #[bg=red], #{pid}");
    assert_eq!(left(&w), "");
    // typed
    d.choose("Rename", "r");
    d.out.press_when("lab:0", "rename", &["C-u"]);
    d.out.press_when(
        "lab:0",
        "rename",
        &["-l", "--", "-x#{pid}y;z %% '\"$~ #[bg=red]"],
    );
    d.out.press_when("lab:0", "rename", &["Enter"]);
    d.out.wait(&SEE, |t| !t.contains("rename"));
    // no backslash: tmux stores one in any name as two, after every rename (docs/tmux-versions.md, 5)
    assert_eq!(name(), "-x#{pid}y;z %% '\"$~ #[bg=red]");
    assert_eq!(left(&w), "");
    // the same by the mouse, whose menu goes through run-shell -C: one escape more
    let (x, y) = d.at("-x#");
    d.right_click_tab(x + 1, y, "Rename");
    d.click("Rename", 2);
    d.out.press_when("lab:0", "rename", &["C-u"]);
    d.out
        .press_when("lab:0", "rename", &["-l", "--", "-m#{pid};'\"%%"]);
    d.out.press_when("lab:0", "rename", &["Enter"]);
    d.out.wait(&SEE, |t| !t.contains("rename"));
    assert_eq!(name(), "-m#{pid};'\"%%");
    assert_eq!(left(&w), "");
}

/// A double click on a tab renames it, below 24 columns too, where it is tmux's own prompt: it renamed nothing there, its target a format that
/// nothing expanded (audit of rename-narrow). Below 24 columns it is one tab here: tmux takes the tab under the pointer as the double click
/// fires, on the bar as it is then, and that bar moves a tab that becomes current to another line; a tab that was not current is the wide
/// case's.
#[test]
fn a_narrow_double_click_renames_the_tab_clicked() {
    let Some(d) = desk("bardouble") else { return };
    let (w, _) = d.tab("exec cat");
    // one tab: below 24 columns the bar's tabs are laid out by a #() job, so a frame drawn after a change has the layout before it, of
    // another height, and the current tab's line comes first (measured: a click on the row where a tab had been went to another one)
    d.here.ok(&["kill-window", "-t", "lab:0"]);
    d.size(22, 20);
    let name = || {
        d.here
            .ok(&["display-message", "-p", "-t", &w, "#{window_name}"])
    };
    let left = || {
        d.here
            .ok(&["show-options", "-wqv", "-t", &w, "@daneel_rename"])
    };
    for typed in ["-a#{pid};'\"%%", "b #[bg=red]$~"] {
        d.here.ok(&["rename-window", "-t", &w, "dd"]);
        let (x, y) = d.at_settled(" dd");
        d.double_click(x + 1, y);
        // it names the tab it renames, number and name
        d.out.press_when("lab:0", "rename 1 ›dd", &["C-u"]);
        d.out.press_when("lab:0", "rename", &["-l", "--", typed]);
        d.out.press_when("lab:0", "rename", &["Enter"]);
        d.out.wait(&SEE, |t| !t.contains("rename"));
        assert_eq!(name(), typed);
        assert_eq!(left(), "");
    }
    // 24 columns and more: Daneel's own editor, for the tab clicked (DANEEL_RENAMING is what the bar marks; no test drove this before). The
    // checks' daneel is a stub that ends at once and says what it was run for where DANEEL_STUB_LOG names a file. With the configuration of
    // a real daneel (.#tmux-conf) this part is red: in the lab its rename finds no configuration, or with one no server (Daneel's tmux
    // is the default socket or tmux.socket, never $TMUX), and ends at once. Given a configuration and tmux.socket, the popup opens and
    // Enter renames (measured 2026-12-22, 3 of 3 at 120 columns).
    // Another tab is current: the one clicked is renamed. Its first click makes it current before tmux sends the double click, so a binding
    // that took the current window renames the same one (the audit's M6 lives: equal where the first click selects its tab, as
    // here; a release off the tab, a drag or another key table would tell them apart, by reading). At 80 columns the tabs stay put.
    d.size(80, 20);
    d.here.ok(&["rename-window", "-t", &w, "dd"]);
    let (other, _) = d.tab("exec cat");
    d.here.ok(&["rename-window", "-t", &other, "cc"]);
    let log = d.here.root().join("stub.log");
    let _ = std::fs::remove_file(&log);
    d.here.ok(&[
        "set-environment",
        "-g",
        "DANEEL_STUB_LOG",
        log.to_str().expect("UTF-8"),
    ]);
    let (x, y) = d.at_settled(" dd");
    d.double_click(x + 1, y);
    let renaming = format!("DANEEL_RENAMING={w}");
    let ran = format!("rename {w}");
    d.here.wait(&["show-environment", "-gh"], |t| {
        t.lines().any(|l| l == renaming)
            || std::fs::read_to_string(&log).is_ok_and(|l| l.lines().any(|l| l == ran))
    });
    let _ = std::fs::remove_file(&log);
    d.out.press_when("lab:0", READY, &["Escape"]);
    d.here.wait(&["show-environment", "-gh"], |t| {
        !t.contains("DANEEL_RENAMING")
    });
    assert_eq!(name(), "dd");
    assert_eq!(
        d.here
            .ok(&["display-message", "-p", "-t", &other, "#{window_name}"]),
        "cc"
    );
}

/// Release check of 185f14b, D4: "Snooze 15 m" is in the tab menu of a tab with no agent. Greyed, as all that does not apply (no key, dim):
/// tmux has no item that is gone where it does not apply, an empty one is a rule. And every greyed item says why (Panel release check F5).
#[test]
fn snooze_is_greyed_where_nothing_asks() {
    let Some(d) = desk("barsnooze") else { return };
    let (w, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    d.out.press_when("lab:0", READY, &["C-b", "u"]);
    let line = |t: &str| t.lines().find(|l| l.contains("Snooze")).map(str::to_owned);
    let seen = d
        .out
        .wait(&["capture-pane", "-e", "-p", "-t", "lab:0"], |t| {
            line(t).is_some()
        });
    let snooze = line(&seen).expect("seen");
    assert!(
        snooze.contains("\x1b[2mSnooze") && !snooze.contains("(z)"),
        "{snooze:?}"
    );
    // Panel release check F5: every greyed item says why after " · ", as the panel's do; here at least Mark seen, Snooze and the swap at
    // the end of the row of tabs
    let dim: Vec<&str> = seen.lines().filter(|l| l.contains("\x1b[2m")).collect();
    assert!(dim.len() >= 3, "{seen:?}");
    for l in &dim {
        assert!(l.contains(" · "), "greyed without a reason: {l:?}");
    }
    assert!(
        seen.contains("Mark seen · it is not done")
            && seen.contains("Snooze 15 m · it does not ask"),
        "{seen:?}"
    );
    d.out.press_when("lab:0", "Snooze", &["Escape"]);
    let _ = w;
}

/// The same name in tmux's own prompt (the tab menu under 24 columns): it is the tab's name, the server and the other tabs as they were.
#[test]
fn a_narrow_rename_takes_a_name_that_is_a_command_line() {
    let Some(d) = desk("barminus") else { return };
    let (w, _) = d.tab("exec cat");
    let tabs = || {
        d.here
            .ok(&["list-windows", "-a", "-F", "#{window_id} #{window_name}"])
    };
    let server = || d.here.ok(&["display-message", "-p", "#{pid}"]);
    let name = "-t x; kill-server #{pid}";
    let want: Vec<String> = tabs()
        .lines()
        .map(|l| {
            if l.starts_with(&format!("{w} ")) {
                format!("{w} {name}")
            } else {
                l.to_owned()
            }
        })
        .collect();
    let was = server();
    d.size(22, 20);
    d.choose("Rename", "r");
    d.out.press_when("lab:0", "rename", &["C-u"]);
    d.out.press_when("lab:0", "rename", &["-l", "--", name]);
    d.out.press_when("lab:0", "rename", &["Enter"]);
    d.out.wait(&SEE, |t| !t.contains("rename"));
    assert_eq!(tabs(), want.join("\n"));
    assert_eq!(server(), was);
}

/// While tabs are chosen the hosts line counts them, and a `·` keeps "esc" apart from the daneel ? chip that follows: "esc daneel ?" read as
/// one phrase. At 80 columns too, where the line has the room for it.
#[test]
fn the_selection_keeps_esc_apart_from_the_daneel_chip() {
    let Some(d) = desk("barhint") else { return };
    d.here.ok(&["set-option", "-g", "automatic-rename", "off"]);
    for name in ["aa", "bb"] {
        d.here
            .ok(&["new-window", "-d", "-n", name, "exec sleep 1000"]);
    }
    d.here.ok(&["run-shell", "#{@daneel_rows}"]);
    for (n, name) in ["aa", "bb"].iter().enumerate() {
        let (x, y) = d.at_settled(&format!(" {name}"));
        let keys = format!("\x1b[<16;{};{y}M\x1b[<16;{};{y}m", x + 1, x + 1);
        d.out.press_when("lab:0", READY, &["-l", &keys]);
        d.out
            .wait(&SEE, |t| t.contains(&format!("{} selected", n + 1)));
    }
    for width in [120, 80] {
        d.size(width, 24);
        let seen = d
            .out
            .wait(&SEE, |t| t.contains("2 selected") && t.contains(READY));
        let line = seen
            .lines()
            .find(|l| l.contains("2 selected"))
            .expect("just seen");
        let (_, after) = line.split_once("2 selected · esc").expect("the hint");
        assert!(after.starts_with(" · "), "{width} columns: {line}");
        assert!(after.contains("daneel ?"), "{width} columns: {line}");
    }
}
