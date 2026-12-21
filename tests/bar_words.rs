//! What the bar says of a tab, and of a drag, is what is so (release check of f893cde). The real configuration; keys, mouse and the screen only.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

#[path = "support/desk.rs"]
mod desk;

use desk::{READY, SEE, desk};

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
            std::fs::copy(sh, &path).expect("copy");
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
        let end = mark.map_or("1 tab\u{e0b4}".to_owned(), |m| format!("1 tab {m}\u{e0b4}"));
        d.here.ok(&["refresh-client", "-S"]);
        let seen = d.out.wait(&SEE, |t| t.contains(&end));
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
        // hidden behind the arrow of a full bar: the arrow has its mark, and no other (tmux compares: it prints _ for a mark without a UTF-8 locale)
        for m in ['!', '✗', '✓', '⧗', '▸'] {
            let has = format!("#{{m:*{m}*,#{{E:@daneel_arrow_r}}}}");
            let hide = [
                "set-option",
                "@scroll_r",
                "1",
                ";",
                "set-option",
                "-w",
                "-t",
                &w,
                "@row",
                "hr",
                ";",
                "display-message",
                "-p",
                &has,
            ];
            assert_eq!(
                d.here.ok(&hide) == "1",
                mark == Some(m),
                "{program} {state}: {m}"
            );
        }
        d.here.ok(&[
            "set-option",
            "-u",
            "@scroll_r",
            ";",
            "set-option",
            "-w",
            "-t",
            &w,
            "@row",
            "0",
        ]);
        d.out.press_when("lab:0", READY, &["C-b", "u"]);
        d.out.wait(&SEE, |t| t.contains(&format!("tab {says}")));
        d.out.press_when("lab:0", "Kill", &["Escape"]);
        d.out.wait(&SEE, |t| !t.contains("Kill"));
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
        assert!(
            line.trim_end().ends_with(says),
            "{tab} over {current}: {line}"
        );
        d.out.press_when("lab:0", "esc cancels", &["Escape"]);
        d.out.wait(&SEE, |t| !t.contains("esc cancels"));
        d.let_go(x + 31, y - 15);
    }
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
    d.out.wait(&SEE, |t| t.contains("1 tab ▸"));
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
    d.out.wait(&SEE, |t| t.contains("1 tab\u{e0b4}"));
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
    d.right_click(x + 1, y, "Rename");
    d.click("Rename", 2);
    d.out.press_when("lab:0", "rename", &["C-u"]);
    d.out
        .press_when("lab:0", "rename", &["-l", "--", "-m#{pid};'\"%%"]);
    d.out.press_when("lab:0", "rename", &["Enter"]);
    d.out.wait(&SEE, |t| !t.contains("rename"));
    assert_eq!(name(), "-m#{pid};'\"%%");
    assert_eq!(left(&w), "");
}
