//! A tab's Close… and Restart…, and Close pane, ask first where something would be lost (release check of f893cde). The real configuration, on a server whose
//! client is in a pane of another one; keys and the screen only.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;

use desk::{READY, SEE, desk};
use std::time::Duration;

#[test]
fn killing_a_tab_asks_where_something_runs() {
    let Some(d) = desk("kill") else { return };
    // a shell alone: at once, as before
    let (w, p) = d.tab("exec sh");
    d.runs(&p, "sh");
    d.choose("Close…", "X");
    d.gone(&w);
    // an agent behind its wrapper's shell, whatever its state (a dozen that are done are kept for days), and any other program
    for (state, program, says) in [
        (Some("working"), "sh", "agent works"),
        (Some("blocked:question"), "sh", "agent asks"),
        (Some("blocked"), "sh", "agent asks"),
        (Some("ask"), "sh", "agent asks"),
        (Some("busy"), "sh", "agent works"),
        (Some("done"), "sh", "agent done"),
        (Some("error"), "sh", "agent error"),
        (Some("idle"), "sh", "agent idle"),
        (Some("#[bg=red]"), "sh", "agent idle"),
        (None, "cat", "· cat"),
    ] {
        let (w, p) = d.tab(&format!("exec {program}"));
        d.runs(&p, program);
        if let Some(s) = state {
            d.here.ok(&["set-option", "-p", "-t", &p, "@claude", s]);
        }
        d.choose("Close…", "X");
        let line = d.asks();
        assert!(
            line.contains("web #[bg=red], #{pid}?")
                && line.contains("close ")
                && line.contains(says),
            "{line}"
        );
        // each way to say no
        for no in ["Escape", "n", "q"] {
            d.out.press_when("lab:0", "Keep it", &[no]);
            d.closed();
            assert!(d.there(&w), "{no}");
            d.choose("Close…", "X");
            d.asks();
        }
        d.out.press_when("lab:0", "Keep it", &["y"]);
        d.gone(&w);
    }
    // several panes, of shells alone
    let (w, p) = d.tab("exec sh");
    d.here.ok(&["split-window", "-t", &p, "exec sh"]);
    d.runs(&p, "sh");
    d.choose("Close…", "X");
    assert_eq!(d.asks().matches("closes · sh").count(), 2);
    d.out.press_when("lab:0", "Keep it", &["y"]);
    d.gone(&w);
    // and all of them are named
    let (w, p) = d.tab("exec sh");
    d.here.ok(&["split-window", "-t", &p, "exec cat"]);
    d.choose("Close…", "X");
    let line = d.asks();
    assert!(line.contains("· sh") && line.contains("· cat"), "{line}");
    d.out.press_when("lab:0", "Keep it", &["y"]);
    d.gone(&w);
    // a view of another machine closes at once, and alone: a pane beside it stays (what tells a view is its command, as own.rs starts it).
    // And by `daneel close-view` of that very pane (R1b), which the checks' stub daneel writes down (audit: nothing showed the menu called it).
    let log = d.here.root().join("stub.log");
    d.here.ok(&[
        "set-environment",
        "-g",
        "DANEEL_STUB_LOG",
        log.to_str().expect("UTF-8"),
    ]);
    // the program the menu runs, as the configuration names it: the stub if it writes a word down
    let conf =
        std::fs::read_to_string(std::env::var_os("DANEEL_TMUX_CONF").expect("the configuration"))
            .expect("read");
    assert!(
        conf.contains(" close-view '"),
        "the tab menu does not run close-view"
    );
    let program = conf
        .split(" close-view ")
        .next()
        .and_then(|b| b.split_whitespace().last())
        .map(|p| p.trim_start_matches(['{', '"', '\\']).to_owned())
        .expect("the tab menu runs close-view");
    let probe = d.here.root().join("probe.log");
    let _ = d.here.sh(&format!(
        "DANEEL_STUB_LOG='{}' '{program}' probe",
        probe.display()
    ));
    let stub = std::fs::read_to_string(&probe).is_ok_and(|p| p.trim() == "probe");
    // the checks say so beside the configuration (re-review: a probe that stopped working skipped the line's check quietly)
    if std::env::var_os("DANEEL_TMUX_CONF_STUB").is_some() {
        assert!(
            stub,
            "the checks' daneel is a stub, and {program} wrote nothing down"
        );
    }
    for beside in [false, true] {
        let _ = std::fs::remove_file(&log);
        let (w, view) = d.tab("exec sh -c 'exec cat' x view host-b end");
        d.runs(&view, "cat");
        d.here
            .ok(&["set-option", "-w", "-t", &w, "@daneel_host", "host-b"]);
        if beside {
            d.here
                .ok(&["split-window", "-d", "-t", &view, "exec sleep 99"]);
        }
        d.choose("Close view", "X");
        d.here.wait(&["list-panes", "-a", "-F", "#{pane_id}"], |t| {
            !t.lines().any(|l| l == view)
        });
        assert_eq!(d.there(&w), beside);
        // the checks' stub writes it down; a real daneel (.#tmux-conf) does not (re-review: a menu that never called it passed then)
        if stub {
            let ran = std::fs::read_to_string(&log).unwrap_or_default();
            assert!(
                ran.lines().any(|l| l == format!("close-view {view}")),
                "{ran:?}"
            );
        }
        if beside {
            d.here.ok(&["kill-window", "-t", &w]);
        }
    }
}

/// Another client is narrower, and so is the window: tmux draws a menu in the window (3.8).
#[test]
fn the_question_fits_a_narrow_window() {
    let Some(d) = desk("killsmall") else { return };
    d.here.ok(&["set-option", "-g", "window-size", "manual"]);
    let (w, p) = d.tab("exec cat");
    d.here.ok(&[
        "rename-window",
        "-t",
        &w,
        "a rather long name of a tab that goes on",
    ]);
    for _ in 0..4 {
        d.here.ok(&["split-window", "-t", &p, "exec sleep 99"]);
        d.here.ok(&["select-layout", "-t", &w, "tiled"]);
    }
    d.here
        .ok(&["resize-window", "-t", &w, "-x", "50", "-y", "30"]);
    d.choose("Close…", "X");
    let seen = d.out.wait(&SEE, |t| t.contains("Keep it"));
    assert!(
        seen.lines()
            .any(|l| l.contains("Keep it") && l.contains("(n) │")),
        "{seen}"
    );
}

/// And the window is wider than the client: it opens all the same, drawn where the window is, as the first menu.
#[test]
fn the_question_fits_a_client_in_a_wide_window() {
    let Some(d) = desk("killwide") else { return };
    d.here.ok(&["set-option", "-g", "window-size", "manual"]);
    let (w, p) = d.tab("exec cat");
    d.here.ok(&[
        "rename-window",
        "-t",
        &w,
        "a rather long name of a tab that goes on",
    ]);
    for _ in 0..4 {
        d.here.ok(&["split-window", "-t", &p, "exec sleep 99"]);
        d.here.ok(&["select-layout", "-t", &w, "tiled"]);
    }
    d.here
        .ok(&["resize-window", "-t", &w, "-x", "200", "-y", "40"]);
    d.out
        .ok(&["resize-window", "-t", "lab:0", "-x", "50", "-y", "40"]);
    d.here
        .wait(&["list-clients", "-F", "#{client_width}"], |t| {
            t.trim() == "50"
        });
    // the first menu's last row in sight is Restart…
    d.out.press_when("lab:0", READY, &["C-b", "u"]);
    d.out.press_when("lab:0", "Restart…", &["X"]);
    d.out.wait(&SEE, |t| {
        t.contains("Keep it") && t.contains("close 1 a rather")
    });
}

/// Every shell goes at once, and what is no shell is asked about by its name: an agent that said its state too.
#[test]
fn a_shell_by_any_name() {
    let Some(d) = desk("killnames") else { return };
    let sh = d.here.sh("command -v sh");
    let sh = String::from_utf8_lossy(&sh.stdout).trim().to_owned();
    for (name, state, asks) in [
        ("zsh", "", None),
        ("bash", "", None),
        ("fish", "", None),
        ("dash", "", None),
        ("ksh", "", None),
        ("ssh", "", Some("· ssh")),
        ("vim", "", Some("· vim")),
        ("python3", "", Some("· python3")),
        ("claude", "", Some("· claude")),
        ("claude", "working", Some("· claude works")),
        ("opencode", "done", Some("· opencode done")),
    ] {
        let at = d.here.root().join(name);
        if !at.exists() {
            daneel_lab::copy_program(sh.as_ref(), &at);
        }
        let (w, p) = d.tab(&format!("exec '{}'", at.display()));
        d.runs(&p, name);
        if !state.is_empty() {
            d.here.ok(&["set-option", "-p", "-t", &p, "@claude", state]);
        }
        d.choose("Close…", "X");
        if let Some(asks) = asks {
            let line = d.asks();
            assert!(line.contains(asks), "{line}");
            d.out.press_when("lab:0", "Keep it", &["y"]);
        }
        d.gone(&w);
    }
}

/// Many panes and a long name on a narrow screen: the question is cut, not its right edge, where the keys are.
#[test]
fn the_question_fits_a_narrow_screen() {
    let Some(d) = desk("killnarrow") else { return };
    d.out
        .ok(&["resize-window", "-t", "lab:0", "-x", "50", "-y", "40"]);
    d.here
        .wait(&["list-clients", "-F", "#{client_width}"], |t| {
            t.trim() == "50"
        });
    let (w, p) = d.tab("exec cat");
    d.here.ok(&[
        "rename-window",
        "-t",
        &w,
        "a rather long name of a tab that goes on",
    ]);
    for _ in 0..5 {
        d.here.ok(&["split-window", "-t", &p, "exec sleep 99"]);
        d.here.ok(&["select-layout", "-t", &w, "tiled"]);
    }
    d.choose("Close…", "X");
    let seen = d.out.wait(&SEE, |t| t.contains("Keep it"));
    let has = |a: &str, b: &str| seen.lines().any(|l| l.contains(a) && l.contains(b));
    assert!(has("Keep it", "(n) │") && has("Close ", "(y) │"), "{seen}");
    assert!(
        has("close 1 a rather long name of", "…─╮") && seen.contains("closes · cat"),
        "{seen}"
    );
    d.out.press_when("lab:0", "Keep it", &["y"]);
    d.gone(&w);
}

/// The question is of the tab whose menu it was, whatever tab somebody presses on meanwhile (DANEEL_TAB is the server's).
#[test]
fn the_answer_is_for_the_tab_that_was_asked_about() {
    let Some(d) = desk("killwhich") else { return };
    let (other, _) = d.tab("exec sh");
    let (w, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    let elsewhere = ["set-environment", "-gh", "DANEEL_TAB", &other];
    // while the menu is open, and while the question is
    d.out.press_when("lab:0", READY, &["C-b", "u"]);
    d.out.wait(&SEE, |t| t.contains("Close…"));
    d.here.ok(&elsewhere);
    d.out.press_when("lab:0", "Close…", &["X"]);
    let line = d.asks();
    assert!(line.contains("· cat"), "{line}");
    d.here.ok(&elsewhere);
    d.out.press_when("lab:0", "Keep it", &["y"]);
    d.gone(&w);
    assert!(d.there(&other));
}

#[test]
fn respawning_a_tab_asks_too() {
    let Some(d) = desk("respawn") else { return };
    let (_, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    let pid = || {
        d.here
            .ok(&["display-message", "-p", "-t", &p, "#{pane_pid}"])
    };
    let was = pid();
    d.choose("Restart…", "R");
    assert!(d.asks().contains("restart "));
    d.out.press_when("lab:0", "Keep it", &["n"]);
    d.closed();
    assert_eq!(pid(), was);
    d.choose("Restart…", "R");
    d.asks();
    d.out.press_when("lab:0", "Keep it", &["y"]);
    daneel_lab::until(
        "another program",
        Duration::from_secs(5),
        Duration::from_millis(20),
        || {
            if pid() == was {
                Err(was.clone())
            } else {
                Ok(())
            }
        },
    );
}

/// The pane menu, opened as a person does: a right click in the pane.
#[test]
fn closing_a_pane_asks_too() {
    let Some(d) = desk("killpane") else { return };
    let (w, first) = d.tab("exec sh");
    let split = |program: &str| {
        let made = [
            "split-window",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            &first,
            program,
        ];
        d.here.ok(&made)
    };
    let panes = || d.here.ok(&["list-panes", "-t", &w, "-F", "#{pane_id}"]);
    let menu = || {
        d.out.wait(&SEE, |t| {
            !t.contains("Close pane") && !t.contains("Keep it")
        });
        d.right_click(10, 30, "Close pane");
        d.out.press_when("lab:0", "Close pane", &["X"]);
    };
    for (program, state, asks) in [
        ("sh", None, None),
        ("sh", Some("done"), Some("agent done")),
        ("sh", Some("working"), Some("agent works")),
        ("cat", None, Some("· cat")),
    ] {
        let p = split(&format!("exec {program}"));
        d.runs(&p, program);
        if let Some(s) = state {
            d.here.ok(&["set-option", "-p", "-t", &p, "@claude", s]);
        }
        menu();
        if let Some(says) = asks {
            let line = d.asks();
            assert!(
                line.contains("close pane 1?") && line.contains(says),
                "{line}"
            );
            d.out.press_when("lab:0", "Keep it", &["n"]);
            d.closed();
            assert!(panes().contains(&p));
            menu();
            d.asks();
            d.out.press_when("lab:0", "Keep it", &["y"]);
        }
        d.here
            .wait(&["list-panes", "-t", &w, "-F", "#{pane_id}"], |t| {
                t.trim() == first
            });
    }
}

/// The tab menu's Peek (board 45): of another tab, what it shows in Peek's popup (`daneel peek @W`); of the tab that is on the screen, greyed
/// and said why.
#[test]
fn peek_from_the_tab_menu() {
    let Some(d) = desk("tabpeek") else { return };
    let log = d.here.root().join("stub.log");
    d.here.ok(&[
        "set-environment",
        "-g",
        "DANEEL_STUB_LOG",
        log.to_str().expect("UTF-8"),
    ]);
    let stub = std::env::var_os("DANEEL_TMUX_CONF_STUB").is_some();
    let (w, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    let (now, _) = d.tab("exec sh");
    d.here.ok(&["rename-window", "-t", &now, "current"]);
    d.out.wait(&SEE, |t| t.contains("current"));
    d.out.press_when("lab:0", READY, &["C-b", "u"]);
    let seen = d
        .out
        .wait(&SEE, |t| t.contains("Close…") && t.contains('╰'));
    assert!(seen.contains("Peek · it is this tab"), "{seen}");
    d.out.press_when("lab:0", "Close…", &["Escape"]);
    d.out.wait(&SEE, |t| !t.contains("Close…"));
    let (x, y) = d.at("web #[");
    d.right_click_tab(x + 1, y, "Close…");
    let seen = d
        .out
        .wait(&SEE, |t| t.contains("Close…") && t.contains('╰'));
    assert!(
        seen.contains("Peek") && !seen.contains("it is this tab"),
        "{seen}"
    );
    d.out.press_when("lab:0", "Close…", &["Space"]);
    d.out.wait(&SEE, |t| !t.contains("Close…"));
    if stub {
        let want = format!("peek {w}");
        daneel_lab::until(
            "the menu ran peek",
            Duration::from_secs(5),
            Duration::from_millis(20),
            || {
                let ran = std::fs::read_to_string(&log).unwrap_or_default();
                ran.lines().any(|l| l == want).then_some(()).ok_or(ran)
            },
        );
    }
}

/// The tab menu's Send a file…: of any tab, this one's included (its own path is pasted there), `S` runs `daneel send-file --popup @W` for
/// what that tab shows (crates/daneel-client/src/own.rs send_tab), which opens its popup on the client that chose it.
#[test]
fn send_a_file_from_the_tab_menu() {
    let Some(d) = desk("tabsend") else { return };
    let log = d.here.root().join("stub.log");
    d.here.ok(&[
        "set-environment",
        "-g",
        "DANEEL_STUB_LOG",
        log.to_str().expect("UTF-8"),
    ]);
    let stub = std::env::var_os("DANEEL_TMUX_CONF_STUB").is_some();
    let (w, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    let (now, _) = d.tab("exec sh");
    d.here.ok(&["rename-window", "-t", &now, "current"]);
    d.out.wait(&SEE, |t| t.contains("current"));
    // the tab on the screen has it too, lit
    d.out.press_when("lab:0", READY, &["C-b", "u"]);
    let seen = d
        .out
        .wait(&SEE, |t| t.contains("Close…") && t.contains('╰'));
    assert!(seen.contains("Send a file…"), "{seen}");
    d.out.press_when("lab:0", "Close…", &["Escape"]);
    d.out.wait(&SEE, |t| !t.contains("Close…"));
    let (x, y) = d.at("web #[");
    d.right_click_tab(x + 1, y, "Close…");
    d.out
        .wait(&SEE, |t| t.contains("Send a file…") && t.contains('╰'));
    d.out.press_when("lab:0", "Send a file…", &["S"]);
    d.out.wait(&SEE, |t| !t.contains("Close…"));
    if stub {
        let want = format!("send-file --popup {w}");
        daneel_lab::until(
            "the menu ran send-file",
            Duration::from_secs(5),
            Duration::from_millis(20),
            || {
                let ran = std::fs::read_to_string(&log).unwrap_or_default();
                ran.lines().any(|l| l == want).then_some(()).ok_or(ran)
            },
        );
    }
}

/// A right click on a tab that is not the current one: the question opens on the current one, and is of the tab that was clicked.
#[test]
fn a_click_on_another_tab_asks_about_that_one() {
    let Some(d) = desk("killclick") else { return };
    let (w, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    let (now, _) = d.tab("exec sh");
    d.here.ok(&["rename-window", "-t", &now, "current"]);
    let seen = d
        .out
        .wait(&SEE, |t| t.contains("web #[") && t.contains("current"));
    let at = seen
        .lines()
        .enumerate()
        .find_map(|(y, l)| l.find("web #[").map(|b| (l[..b].chars().count(), y)));
    let (x, y) = at.expect("the tab");
    d.right_click_tab(x + 2, y + 1, "Close…");
    d.out.press_when("lab:0", "Close…", &["X"]);
    let line = d.asks();
    assert!(
        line.contains("web #[bg=red]") && line.contains("· cat"),
        "{line}"
    );
    d.out.press_when("lab:0", "Keep it", &["y"]);
    d.gone(&w);
    assert!(d.there(&now));
}

/// Audit: with the mouse the item is chosen as the button goes down, and the release of that click landed in the question under it, which
/// closed it, or answered it where the pointer had moved by a cell.
#[test]
fn the_click_that_asks_does_not_answer() {
    let Some(d) = desk("killmouse") else { return };
    for (w, h) in [(120, 40), (80, 24)] {
        d.out.ok(&[
            "resize-window",
            "-t",
            "lab:0",
            "-x",
            &w.to_string(),
            "-y",
            &h.to_string(),
        ]);
        d.here.wait(
            &["list-clients", "-F", "#{client_width}x#{client_height}"],
            |t| t.trim() == format!("{w}x{h}"),
        );
        let (tab, p) = d.tab("exec cat");
        d.runs(&p, "cat");
        for (item, says) in [("Close…", "close "), ("Restart…", "restart ")] {
            for dx in [0, 8, 20] {
                let (x, y) = d.at("web #[");
                d.right_click_tab(x + 1, y, "Close…");
                d.click(item, dx);
                assert!(d.asks().contains(says), "{item}{dx}");
                // still there after the release was read
                let mark = format!("after{w}{dx}");
                d.here.ok(&["rename-window", "-t", "lab:0", &mark]);
                let seen = d.out.wait(&SEE, |t| t.contains(&mark));
                assert!(seen.contains("Keep it"), "{w}x{h} {item}{dx}:\n{seen}");
                assert!(d.there(&tab));
                d.click("Keep it", 1);
                d.closed();
            }
        }
        // and it is answered by a click too
        let (x, y) = d.at("web #[");
        d.right_click_tab(x + 1, y, "Close…");
        d.click("Close…", 8);
        d.asks();
        let (x, y) = d.at("Keep it");
        d.click_at(x, y + 1, 0, "Keep it");
        d.gone(&tab);
    }
}

/// The same of the pane menu, in every part of the pane.
#[test]
fn the_click_on_close_pane_does_not_answer() {
    let Some(d) = desk("panemouse") else { return };
    let (w, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    let mut n = 0;
    for (item, up, next) in [("Close pane", 0, "Keep it")] {
        for row in [4, 12, 20, 24, 26, 28, 30, 34, 38] {
            // at the left edge, where the pane's own corner is
            d.right_click(8, row, "Close pane");
            d.click_slipping(item, 3, up);
            n += 1;
            let mark = format!("after{n}");
            d.out.wait(&SEE, |t| t.contains(next));
            d.here.ok(&["rename-window", "-t", "lab:0", &mark]);
            let seen = d.out.wait(&SEE, |t| t.contains(&mark));
            assert!(seen.contains(next), "{item} row {row}:\n{seen}");
            d.out.press_when("lab:0", next, &["Escape"]);
            d.out.wait(&SEE, |t| !t.contains(next));
        }
    }
    assert!(d.there(&w));
    assert_eq!(d.here.ok(&["list-panes", "-t", &w]).lines().count(), 1);
}

/// Audit: `./build.sh` in a shell is `sh` for tmux too, and was ended without a question. Release check of 185f14b, D7: a job in the
/// background (`npm run dev &`) went without one too. A job asks where it has the pane's terminal on its stdin, stdout or stderr; a prompt's
/// helper lets go of it (gitstatusd: stdin closed, the rest to its log; measured with gitstatus 1.5.5 under zsh) and does not.
#[test]
fn a_script_is_no_idle_shell() {
    let Some(d) = desk("killscript") else { return };
    let script = d.here.root().join("build.sh");
    // a builtin alone, so that there is no other program to see
    let fifo = d.here.root().join("fifo");
    let text = format!("#!/bin/sh\necho building\nread x <'{}'\n", fifo.display());
    daneel_lab::write_program(&script, &text);
    daneel_lab::assert_ok(&d.here.sh(&format!("mkfifo '{}'", fifo.display())));
    let line = script.to_str().expect("UTF-8");
    // an editor that was put aside with Ctrl-Z is behind an idle shell, with what was not saved
    for (typed, waits, stop, asks) in [
        (line.to_owned(), "building", false, true),
        (format!("sh {line}"), "building", false, true),
        ("echo ope''n; cat".to_owned(), "open", true, true),
        ("true; echo do''ne".to_owned(), "done", false, false),
        (
            "sleep 60 & echo star''ted".to_owned(),
            "started",
            false,
            true,
        ),
        (
            "sleep 60 >/dev/null 2>&1 & echo star''ted".to_owned(),
            "started",
            false,
            true,
        ),
        (
            "sleep 60 </dev/null >/dev/null 2>&1 & echo star''ted".to_owned(),
            "started",
            false,
            false,
        ),
    ] {
        let (w, p) = d.tab("exec sh");
        d.runs(&p, "sh");
        d.here.press_when(&p, "$", &["-l", &typed]);
        d.here.press_when(&p, "$", &["Enter"]);
        d.here
            .wait(&["capture-pane", "-p", "-t", &p], |t| t.contains(waits));
        if stop {
            d.runs(&p, "cat");
            d.here.press_when(&p, "open", &["C-z"]);
        }
        d.runs(&p, "sh");
        d.choose("Close…", "X");
        if asks {
            d.asks();
            d.out.press_when("lab:0", "Keep it", &["y"]);
        }
        d.gone(&w);
    }
}

/// An idle shell is asked about for nobody else's sake: a container's terminal has the same name as the pane's (found when a build ran beside
/// these tests: `ps -t pts/3` had both).
#[test]
fn another_terminal_of_the_same_name_is_none_of_it() {
    let Some(d) = desk("killns") else { return };
    let (w, p) = d.tab("exec sh");
    d.runs(&p, "sh");
    let tty = d.here.ok(&[
        "display-message",
        "-p",
        "-t",
        &p,
        "#{s|^/dev/pts/||:pane_tty}",
    ]);
    // a terminal of that number in a devpts of its own, with a program in front; where no user may do that (a build sandbox) there is none to see
    let n: usize = tty.trim().parse().expect("a number");
    let inner = format!(
        "mount -t devpts -o newinstance,ptmxmode=0666 devpts /dev/pts && mount --bind /dev/pts/ptmx /dev/ptmx && i=0; while [ $i -lt {n} ]; do script -qc 'sleep 5' /dev/null & i=$((i+1)); sleep 0.05; done; exec script -qc 'sleep 5' /dev/null"
    );
    let mut other = std::process::Command::new("unshare")
        .args(["-Urm", "--propagation", "private", "sh", "-c", &inner])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("unshare");
    std::thread::sleep(Duration::from_millis(500 + 80 * n as u64)); // sleep: the other terminals open one after another
    d.choose("Close…", "X");
    let gone = ["list-windows", "-a", "-F", "#{window_id}"];
    d.here.wait(&gone, |t| !t.lines().any(|l| l == w));
    let _ = other.kill();
    let _ = other.wait();
}

/// Audit: where it could not tell it acted. A tab that went to another session meanwhile, a view with a pane of this machine beside it, and
/// programs whose names are patterns.
#[test]
fn it_asks_where_it_cannot_tell() {
    let Some(d) = desk("killdoubt") else { return };
    let (w, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    let (now, _) = d.tab("exec sh");
    d.here.ok(&["rename-window", "-t", &now, "current"]);
    // of a tab that is not the current one: that one takes its menu along
    d.out.wait(&SEE, |t| t.contains("current"));
    let (x, y) = d.at("web #[");
    d.right_click_tab(x + 1, y, "Close…");
    d.here.ok(&["new-session", "-d", "-s", "other"]);
    d.here.ok(&["move-window", "-s", &w, "-t", "other:"]);
    d.out.press_when("lab:0", "Close…", &["X"]);
    d.out.wait(&SEE, |t| t.contains("it had closed"));
    d.closed();
    assert!(d.there(&w));
    d.here.ok(&["kill-session", "-t", "other"]);

    // a tab of another machine whose view is gone: what is left in it is this machine's
    let (w, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    d.here
        .ok(&["set-option", "-w", "-t", &w, "@daneel_host", "host-b"]);
    d.choose("Close view", "X");
    assert!(d.asks().contains("cat"));
    d.out.press_when("lab:0", "Keep it", &["y"]);
    d.gone(&w);

    let sh = d.here.sh("command -v sh");
    let sh = String::from_utf8_lossy(&sh.stdout).trim().to_owned();
    for name in ["*", "?sh", "zsh:bash", "#{pid}", "#[bg=red]x"] {
        let at = d.here.root().join(name);
        daneel_lab::copy_program(sh.as_ref(), &at);
        let (w, p) = d.tab(&format!("exec '{}' -c 'read x'", at.display()));
        d.runs(&p, name);
        d.choose("Close…", "X");
        let line = d.asks();
        assert!(line.contains(&format!("· {name}")), "{line}");
        d.out.press_when("lab:0", "Keep it", &["y"]);
        d.gone(&w);
    }
}

/// The program that is asked about ends by itself while the question is there. tmux 3.8 lost its server in 2 of 25 of these (3.8a: none), and y
/// has nothing left to end but what was asked about.
#[test]
fn what_ends_by_itself_meanwhile_takes_nothing_along() {
    let Some(d) = desk("killends") else { return };
    let (other, _) = d.tab("exec cat");
    for beside in [true, false, true, true] {
        let (w, p) = d.tab("echo open; exec cat");
        d.runs(&p, "cat");
        if beside {
            d.here.ok(&["split-window", "-d", "-t", &p, "exec cat"]);
        }
        d.choose("Close…", "X");
        d.asks();
        // its end of input: cat ends by itself
        d.here.press_when(&p, "open", &["C-d"]);
        d.here.wait(&["list-panes", "-a", "-F", "#{pane_id}"], |t| {
            !t.lines().any(|l| l == p)
        });
        if beside {
            d.out.press_when("lab:0", "Keep it", &["y"]);
            d.gone(&w);
        }
        d.closed();
        assert!(d.there(&other), "{beside}");
    }
}

/// The question is about what the tab held when it was asked: a pane that came meanwhile is not ended by its y, which says so (re-review).
/// Opened by keys and answered by the mouse: a question that heard no mouse there lived (re-review's mutation without -M).
#[test]
fn a_pane_that_came_meanwhile_is_not_in_the_answer() {
    let Some(d) = desk("killlate") else { return };
    let (w, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    d.choose("Close…", "X");
    assert!(!d.asks().contains("sleep"));
    d.here
        .ok(&["split-window", "-d", "-t", &p, "exec sleep 99"]);
    d.out.press_when("lab:0", "Keep it", &["y"]);
    d.out.wait(&SEE, |t| t.contains("a pane came into it"));
    assert!(d.there(&w));
    // asked again, it names both, and y ends them
    d.choose("Close…", "X");
    assert!(d.asks().contains("sleep"));
    d.click("Close ", 2);
    d.gone(&w);
    // by keys, answered by the mouse: Keep it keeps
    let (w, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    d.choose("Close…", "X");
    d.asks();
    d.click("Keep it", 1);
    d.closed();
    assert!(d.there(&w));
}

/// View only from the tab menu (board 45; Menu-inventory: v on a view's tab, none on a tab of this machine): it runs `daneel view-mode PANE
/// only` (i: `type`) on the view's pane, which the checks' stub writes down; what view-mode does is tests/open.rs
/// `a_view_mode_ends_the_client_there_and_starts_the_pane_again`. The menu says the mode of the tab's first view, the one it acts on.
#[test]
fn view_only_from_the_tab_menu() {
    let Some(d) = desk("tabro") else { return };
    let log = d.here.root().join("stub.log");
    d.here.ok(&[
        "set-environment",
        "-g",
        "DANEEL_STUB_LOG",
        log.to_str().expect("UTF-8"),
    ]);
    let stub = std::env::var_os("DANEEL_TMUX_CONF_STUB").is_some();
    // the whole menu, to its last row (audit: a capture half drawn passed for one without the item)
    let menu = |last: &str| {
        d.out.press_when("lab:0", READY, &["C-b", "u"]);
        d.out.wait(&SEE, |t| t.contains(last) && t.contains('╰'))
    };
    // a tab of this machine: neither item
    let (_, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    let seen = menu("Close…");
    assert!(
        !seen.contains("View only") && !seen.contains("Type into it"),
        "{seen}"
    );
    d.out.press_when("lab:0", "Close…", &["Escape"]);
    d.out.wait(&SEE, |t| !t.contains("Close…"));
    // a view's tab
    let (w, view) = d.tab("exec sh -c 'exec cat' x view host-b end");
    d.runs(&view, "cat");
    d.here
        .ok(&["set-option", "-w", "-t", &w, "@daneel_host", "host-b"]);
    // with the stub: what the menu ran; then the mode as view-mode leaves it, set here (this tab is no real view: a real daneel's view-mode
    // answers "it is no view", re-review), so that the menu's next state is what is looked at
    let ran = |mode: &str, ro: &str| {
        if stub {
            let want = format!("view-mode {view} {mode}");
            daneel_lab::until(
                "the menu ran view-mode",
                Duration::from_secs(5),
                Duration::from_millis(20),
                || {
                    let ran = std::fs::read_to_string(&log).unwrap_or_default();
                    ran.lines().any(|l| l == want).then_some(()).ok_or(ran)
                },
            );
            let _ = std::fs::remove_file(&log);
        }
        if ro.is_empty() {
            d.here
                .ok(&["set-option", "-p", "-u", "-t", &view, "@daneel_view_ro"]);
        } else {
            d.here
                .ok(&["set-option", "-p", "-t", &view, "@daneel_view_ro", ro]);
        }
    };
    // the title its agent gives a view's pane: the menu names the tab as its pill does, the other machine's name (Panel release check F8:
    // "host-b · host-b"); the Export submenu reads the same (own.rs SHOWN_NAME: tests/menus.rs)
    d.here
        .ok(&["select-pane", "-t", &view, "-T", "done|review|6 /srv"]);
    let seen = menu("Close view");
    assert!(
        seen.contains("View only") && !seen.contains("Type into it"),
        "{seen}"
    );
    assert!(seen.contains("host-b · review"), "{seen}");
    d.out.press_when("lab:0", "Close view", &["v"]);
    ran("only", "1");
    // View only now: its menu offers the other way, not View only again
    let seen = menu("Close view");
    assert!(
        seen.contains("Type into it") && !seen.contains("View only"),
        "{seen}"
    );
    d.out.press_when("lab:0", "Close view", &["i"]);
    ran("type", "");
    // a second view beside it, View only: the menu is the first's, which its items act on (audit: any one's offered Type into it)
    let second = d.here.ok(&[
        "split-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        &view,
        "exec sh -c 'exec cat' y view host-b end",
    ]);
    d.here.ok(&[
        "set-option",
        "-p",
        "-t",
        second.trim(),
        "@daneel_view_ro",
        "1",
    ]);
    let seen = menu("Close view");
    assert!(
        seen.contains("View only") && !seen.contains("Type into it"),
        "{seen}"
    );
    d.out.press_when("lab:0", "Close view", &["Escape"]);
}

/// A tab of two panes, the client looking at it, its second pane active: what Respawn and the bare command do to the server.
fn two_panes(d: &desk::Desk) -> (String, String, String) {
    let (w, first) = d.tab("exec cat");
    d.runs(&first, "cat");
    let second = d.here.ok(&[
        "split-window",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        &w,
        "exec cat",
    ]);
    let second = second.trim().to_owned();
    d.here.ok(&["select-pane", "-t", &second]);
    (w, first, second)
}

fn alive(d: &desk::Desk) -> bool {
    d.here
        .tmux(&["display-message", "-p", "#{pid}"])
        .status
        .success()
}

/// tmux 3.8a's `respawn-window -k` on a tab of two panes that a client looks at ends the whole server, every session with it (measured on
/// private servers 2026-12-25: 5 of 5; 1 pane 0 of 5; tmux's issue 5757, repaired on the 3.8b branch). So Respawn kills the other panes and
/// respawns the first: the server lives, the tab keeps its first pane, as respawn-window does.
#[test]
fn respawning_a_tab_of_two_panes_keeps_the_server_and_its_first_pane() {
    let Some(d) = desk("respawn2") else { return };
    let (w, first, _) = two_panes(&d);
    let pid = || {
        d.here
            .ok(&["display-message", "-p", "-t", &first, "#{pane_pid}"])
    };
    let was = pid();
    d.choose("Restart…", "R");
    d.asks();
    d.out.press_when("lab:0", "Keep it", &["y"]);
    daneel_lab::until(
        "one pane, respawned",
        Duration::from_secs(5),
        Duration::from_millis(20),
        || {
            let panes = d.here.ok(&["list-panes", "-t", &w, "-F", "#{pane_id}"]);
            if panes.trim() == first && pid() != was {
                Ok(())
            } else {
                Err(panes)
            }
        },
    );
    assert!(alive(&d), "the server ended");
}

/// Respawn's question names a tab; when that tab ends while the question is open, y must not reach the window the client is on:
/// an empty target is tmux's current pane, and `kill-pane -a` there would close its other panes (audit of the safe Respawn).
#[test]
fn a_respawn_whose_tab_ended_meanwhile_leaves_the_current_window_alone() {
    let Some(d) = desk("respawngone") else { return };
    let (other, keep) = d.tab("exec cat");
    d.runs(&keep, "cat");
    let beside = d.here.ok(&[
        "split-window",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        &other,
        "exec cat",
    ]);
    let beside = beside.trim().to_owned();
    d.runs(&beside, "cat");
    let panes = || {
        d.here
            .ok(&["list-panes", "-t", &other, "-F", "#{pane_id} #{pane_pid}"])
    };
    let was = panes();
    // the question asks for a tab the client is not on, by its pill: the client's own tab ending closes the menu (measured on 3.8a: no
    // question left to answer), another one does not
    let (w, _, _) = two_panes(&d);
    d.here.ok(&["rename-window", "-t", &w, "gonetab"]);
    d.here.ok(&["select-window", "-t", &other]);
    let (x, y) = d.at("gonetab");
    d.right_click_tab(x + 1, y, "Restart…");
    d.out.press_when("lab:0", "Restart…", &["R"]);
    d.asks();
    d.here.ok(&["kill-window", "-t", &w]);
    d.gone(&w);
    d.out.press_when("lab:0", "Keep it", &["y"]);
    d.closed();
    assert!(alive(&d), "the server ended");
    assert_eq!(panes(), was, "the current window's panes changed");
}

/// The negative, a fact of the supported tmux: the bare command ends the server, on a server of tmux's own settings with a client looking at
/// the tab (the same with Daneel's configuration loaded did not end in one builder's runs: a fact of the plain server is what is pinned).
/// The tmux with our patch 0006 (upstream's repair, nix/tmux-patches/README.md) keeps its server and the tab's one new pane. Respawn stays as
/// it is either way: Daneel runs on a stock 3.8a too.
#[test]
fn a_bare_respawn_window_ends_this_tmux_server() {
    if std::env::var_os("DANEEL_TMUX_CONF").is_none() {
        return;
    }
    let repaired = std::env::var("DANEEL_TMUX_PATCHES")
        .unwrap_or_default()
        .split(' ')
        .any(|p| p == "0006-respawn-window-stale-panes");
    let here = daneel_lab::Server::start("respawnbare-in");
    here.ok(&["set-option", "-g", "default-shell", "/bin/sh"]);
    let made = here.ok(&["new-window", "-P", "-F", "#{window_id}", "exec cat"]);
    let w = made.trim().to_owned();
    here.ok(&["split-window", "-t", &w, "exec cat"]);
    let out = daneel_lab::Server::start("respawnbare-out");
    let attach = format!("exec env -u TMUX tmux -u -S '{}' attach", here.sock());
    out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    here.wait(&["list-clients", "-F", "#{window_id}"], |t| t.trim() == w);
    let _ = here.tmux(&["respawn-window", "-k", "-t", &w]);
    if repaired {
        // the client draws after it: a marker in the status line, seen on the outer screen
        here.ok(&["set-option", "-g", "status-left", "RESPAWNED "]);
        out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
            t.contains("RESPAWNED")
        });
        let panes = here.ok(&["list-panes", "-t", &w, "-F", "#{pane_id}"]);
        assert_eq!(panes.lines().count(), 1, "{panes}");
        return;
    }
    daneel_lab::until(
        "the server gone",
        Duration::from_secs(5),
        Duration::from_millis(20),
        || {
            if here
                .tmux(&["display-message", "-p", "#{pid}"])
                .status
                .success()
            {
                Err("alive".to_owned())
            } else {
                Ok(())
            }
        },
    );
}

/// The pane kept is the first in the tab's list, as respawn-window keeps it: after a split before the first, that is not the oldest one.
#[test]
fn respawning_a_tab_keeps_the_first_pane_of_its_list() {
    let Some(d) = desk("respawnfirst") else {
        return;
    };
    let (w, first, _) = two_panes(&d);
    let new = d.here.ok(&[
        "split-window",
        "-b",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        &first,
        "exec sleep 999",
    ]);
    d.choose("Restart…", "R");
    d.asks();
    d.out.press_when("lab:0", "Keep it", &["y"]);
    d.here
        .wait(&["list-panes", "-t", &w, "-F", "#{pane_id}"], |t| {
            t.trim() == new.trim()
        });
}

/// Where a right click on a tab opens tmux's own menu (`mouse.right_click_menu` off; also what the bar's undo puts back): a tab of its own that
/// is not the current one, and its menu's Rename up to the prompt. The button is let go once the prompt is there (that menu has no -O).
fn stock_rename(d: &desk::Desk) -> String {
    d.here
        .ok(&["set-environment", "-g", "DANEEL_RIGHT_MENU", "0"]);
    let (_, p) = d.tab("exec cat");
    d.runs(&p, "cat");
    let w = d
        .here
        .ok(&["display-message", "-p", "-t", &p, "#{window_id}"]);
    let (now, _) = d.tab("exec cat");
    d.here.ok(&["rename-window", "-t", &now, "current"]);
    w.trim().to_owned()
}

fn open_rename(d: &desk::Desk, shown: &str) {
    let (x, y) = d.at(shown);
    let press = |up| format!("\x1b[<2;{};{y}{}", x + 1, if up { 'm' } else { 'M' });
    std::thread::sleep(Duration::from_millis(350)); // sleep: tmux takes a second press within 300 ms for a double click
    d.out.press_when("lab:0", READY, &["-l", &press(false)]);
    d.out.press_when("lab:0", "New At End", &["n"]);
    d.out
        .press_when("lab:0", "(rename-window)", &["-l", &press(true)]);
}

/// The name in tmux once the prompt is gone and the item's whole list has run (it unsets its options last).
fn renamed(d: &desk::Desk, w: &str) -> String {
    d.out.wait(&SEE, |t| !t.contains("(rename-window)"));
    d.here
        .wait(&["show-options", "-g"], |t| !t.contains("@rename_"));
    d.here.wait(&["show-options", "-w", "-t", w], |t| {
        !t.contains("@rename_")
    });
    d.here
        .ok(&["display-message", "-p", "-t", w, "#{window_name}"])
}

/// Every `@rename_` option left on the server: global, and each window's.
fn left(d: &desk::Desk) -> String {
    let mut all = d.here.ok(&["show-options", "-g"]);
    for w in d
        .here
        .ok(&["list-windows", "-a", "-F", "#{window_id}"])
        .lines()
    {
        all.push('\n');
        all.push_str(&d.here.ok(&["show-options", "-w", "-t", w]));
    }
    all.lines().filter(|l| l.contains("@rename_")).collect()
}

/// A window's name comes from outside (an agent's title, a cloned folder's name), and a typed one may hold anything: tmux's own Rename item
/// pastes the first into command text and rename-window expands the second (`#(…)` runs). bar.nix's copy does neither.
#[test]
fn the_stock_menus_rename_takes_a_name_as_data() {
    let Some(d) = desk("stockname") else { return };
    let w = stock_rename(&d);
    let planted = d.here.root().join("planted");
    let p = planted.to_str().expect("UTF-8");
    // the first is a command line of its own where an item pastes it: tmux's own `-I "#W"` became a prompt with the name's command as its
    // template, which Enter ran
    let hostile = [
        format!("tgt\" -p \"(rename-window) tgt\" \"run-shell 'touch {p}'\" ; #"),
        format!("tgt}} ; run-shell \"touch {p}\" ; {{"),
        format!("tgt#(touch {p})"),
        "tgt'q\"b {;} #{pid} $HOME %1 %%".to_owned(),
    ];
    // as a program sets one: rename-window expands its argument, so # is doubled for it to be stored. The prompt shows the tab's name, not the
    // current one's, and accepting it changes nothing
    for name in &hostile {
        d.here
            .ok(&["rename-window", "-t", &w, "--", &name.replace('#', "##")]);
        let kept = d
            .here
            .ok(&["display-message", "-p", "-t", &w, "#{window_name}"]);
        open_rename(&d, "tgt");
        d.out.press_when("lab:0", "(rename-window) tgt", &["Enter"]);
        assert_eq!(renamed(&d, &w), kept, "{name}");
        assert!(!planted.exists(), "{name}");
    }
    // typed at the prompt: the name is what tmux itself keeps of these very characters (it doubles a backslash)
    let typed = ["-tgt", "tgt\\b"];
    for name in hostile.iter().map(String::as_str).chain(typed) {
        d.here.ok(&["rename-window", "-t", &w, "tgt"]);
        d.here.ok(&[
            "rename-window",
            "-t",
            "lab:0",
            "--",
            &name.replace('#', "##"),
        ]);
        let want = d
            .here
            .ok(&["display-message", "-p", "-t", "lab:0", "#{window_name}"]);
        d.here.ok(&["rename-window", "-t", "lab:0", "sh"]);
        open_rename(&d, "tgt");
        d.out.press_when("lab:0", "(rename-window)", &["C-u"]);
        d.out
            .press_when("lab:0", "(rename-window)", &["-l", "--", name]);
        d.out.press_when("lab:0", "(rename-window)", &["Enter"]);
        assert_eq!(renamed(&d, &w), want, "{name}");
        assert!(!planted.exists(), "{name}");
    }
    // the tab closed while its prompt is open: the rename fails and tmux drops the rest of that list, so nothing may have been set before it
    d.here.ok(&["rename-window", "-t", &w, "tgt"]);
    open_rename(&d, "tgt");
    d.here.ok(&["kill-window", "-t", &w]);
    d.out.press_when("lab:0", "(rename-window) tgt", &["Enter"]);
    d.out.wait(&SEE, |t| !t.contains("(rename-window)"));
    assert_eq!(left(&d), "");
    // and it would be seen: the same words run by a shell
    d.here.ok(&["run-shell", &format!("true $(touch '{p}')")]);
    assert!(planted.exists());
}
