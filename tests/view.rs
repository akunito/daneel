//! What `daneel-agent view` does to a tmux server that somebody is using: its windows in one server, the view in a pane of another.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_lab::{Server, tmux_present};
use std::path::PathBuf;

const AGENT: &str = include_str!("../agent/daneel-agent");

/// Every event that a user may have a hook for, at two of the places where hooks are put.
const EVENTS: [&str; 16] = [
    "client-attached",
    "client-detached",
    "client-focus-in",
    "client-session-changed",
    "session-created",
    "session-closed",
    "session-renamed",
    "session-window-changed",
    "window-linked",
    "window-unlinked",
    "window-renamed",
    "window-pane-changed",
    "pane-exited",
    "pane-died",
    "after-kill-pane",
    "window-layout-changed",
];

/// `there`: the machine that is looked at, with a session of two windows; `here`: where the views are.
struct Two {
    there: Server,
    here: Server,
    agent: PathBuf,
}

impl Two {
    fn new(test: &str, script: &str) -> Self {
        let there = Server::start(&format!("{test}t"));
        let here = Server::start(&format!("{test}h"));
        there.ok(&["rename-window", "-t", "lab:0", "first"]);
        there.ok(&[
            "new-window",
            "-d",
            "-t",
            "lab:1",
            "-n",
            "second",
            "printf SECOND; exec cat",
        ]);
        let agent = there.root().join("agent");
        std::fs::write(&agent, script).expect("write");
        Two { there, here, agent }
    }

    fn server(&self) -> String {
        self.there
            .ok(&["display-message", "-p", "#{pid}-#{start_time}"])
    }

    fn pane(&self, at: &str) -> String {
        let id = self
            .there
            .ok(&["display-message", "-p", "-t", at, "#{pane_id}"]);
        id.trim_start_matches('%').to_owned()
    }

    /// A shell line that does it, and then says how it ended.
    fn line(&self, server: &str, pane: &str) -> String {
        format!(
            "DANEEL_TMUX_SOCKET={} sh {} view {server} {pane}; echo rc $?; exec sleep 1000",
            self.there.sock(),
            self.agent.display()
        )
    }

    /// A view of that pane, in the window that the tests look at.
    fn open(&self, at: &str) {
        self.open_line(&self.line(&self.server(), &self.pane(at)));
    }

    /// The same, of a session named as a client of R1b names it: `_dnl_` and its number.
    fn open_as(&self, at: &str, n: &str) {
        let line = format!(
            "DANEEL_TMUX_SOCKET={} sh {} view {} {} '' {n}; echo rc $?; exec sleep 1000",
            self.there.sock(),
            self.agent.display(),
            self.server().trim(),
            self.pane(at)
        );
        self.open_line(&line);
    }

    fn open_line(&self, line: &str) {
        self.here.ok(&["respawn-pane", "-k", "-t", "lab:0", line]);
        self.there
            .wait(&["list-clients", "-F", "#{session_name}"], |c| {
                c.contains("_dnl_")
            });
    }

    /// `close` with `ps` and `date` of the test's own first on its PATH: what ps says of the client, and the time now.
    fn close_seeing(&self, name: &str, ps: &str, now: u64) -> String {
        let bin = self.there.root().join("stubs");
        std::fs::create_dir_all(&bin).expect("mkdir");
        for (tool, says) in [("ps", ps.to_owned()), ("date", now.to_string())] {
            let path = bin.join(tool);
            daneel_lab::write_program(&path, &format!("#!/bin/sh\nprintf '%s\\n' '{says}'\n"));
        }
        let line = format!(
            "PATH='{}':$PATH DANEEL_TMUX_SOCKET={} sh {} close {} '{name}'; echo rc $?",
            bin.display(),
            self.there.sock(),
            self.agent.display(),
            self.server().trim()
        );
        String::from_utf8_lossy(&self.there.sh(&line).stdout).into_owned()
    }

    /// The agent's `close` there, as Close view asks for it: what it said, and its exit code.
    fn close(&self, name: &str) -> String {
        let line = format!(
            "DANEEL_TMUX_SOCKET={} sh {} close {} '{name}'; echo rc $?",
            self.there.sock(),
            self.agent.display(),
            self.server().trim()
        );
        String::from_utf8_lossy(&self.there.sh(&line).stdout).into_owned()
    }

    fn sees(&self, what: &str) {
        self.here
            .wait(&["capture-pane", "-p", "-t", "lab:0"], |t| t.contains(what));
    }

    fn views(&self) -> usize {
        let all = self.there.ok(&["list-sessions", "-F", "#{session_name}"]);
        all.lines().filter(|s| s.starts_with("_dnl_")).count()
    }

    /// The view's session is gone after `how` closed it. Once (2026-12-13, checks.test-tmux-alt, 3.8a) a `_dnl_` session was still there,
    /// unrenamed, after 5 s and it did not happen again in 20 runs, 12 of them under load: so a failure says which way, what is there, and
    /// whether it went later or never, before it fails.
    fn no_view(&self, how: &str) {
        let sessions = || self.there.ok(&["list-sessions", "-F", "#{session_name}"]);
        let gone = || {
            let t = sessions();
            if t.contains("_dnl_") { Err(t) } else { Ok(()) }
        };
        let ms = std::time::Duration::from_millis;
        let start = std::time::Instant::now();
        let Err(last) = daneel_lab::try_until("the view gone", ms(5000), ms(5), gone) else {
            return;
        };
        let clients = self.there.ok(&[
            "list-clients",
            "-F",
            "#{client_name} #{client_pid} #{session_name}",
        ]);
        let later = match daneel_lab::try_until("the view gone", ms(20_000), ms(50), gone) {
            Ok(()) => format!("gone after {:?}", start.elapsed()),
            Err(e) => format!("still there after {:?}: {e}", start.elapsed()),
        };
        panic!("closed by {how}: {last}; clients {clients:?}; then {later}");
    }
}

#[test]
fn it_shows_the_window_and_passes_the_keys() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vshow", AGENT);
    // Called that, as what tmux goes by.
    let program = t.there.root().join("claude");
    let sh = t
        .there
        .sh(&format!("ln -s \"$(command -v sh)\" {}", program.display()));
    assert!(sh.status.success());
    let line = format!("exec {} -c 'printf SECOND; cat; :'", program.display());
    t.there.ok(&["respawn-pane", "-k", "-t", "lab:1", &line]);
    let claude = |v: &str| {
        t.there
            .ok(&["set-option", "-p", "-t", "lab:1", "@claude", v])
    };
    t.there
        .ok(&["set-option", "-p", "-t", "lab:1", "@claude", "done"]);
    t.open("lab:1");
    t.sees("SECOND");
    // The other machine is where it was, and has no second line of its own here.
    assert_eq!(
        t.there
            .ok(&["display-message", "-p", "-t", "lab:", "#{window_index}"]),
        "0"
    );
    t.here
        .ok(&["send-keys", "-t", "lab:0", "C-b", "d", "x", "Enter"]);
    // `cat` gives back what it gets: C-b is not the prefix there.
    t.sees("^Bdx");
    // What was done has been seen.
    t.there
        .wait(&["show-options", "-pqv", "-t", "lab:1", "@claude"], |v| {
            v.trim() == "idle"
        });
    let title = |want: &str| {
        t.here.wait(
            &["display-message", "-p", "-t", "lab:0", "#{pane_title}"],
            |g| g == want,
        );
    };
    // seen leaves it idle, its agent's still (Panel release check F2), and the title says it
    title("idle|second");
    claude("ask");
    title("ask|second");
    claude("");
    title("|second");
    // a state of the other host's choosing shifts no field and sends no escape: `|` and control characters become `_`
    claude("busy|spoof\u{1b}]0;x\u{7}");
    title("busy_spoof_]0;x_|second");
    claude("busy");
    t.there.ok(&[
        "rename-window",
        "-t",
        "lab:1",
        // That expands it once, and makes #( harmless.
        "a|b ##{pid} ##(x) name that is much longer than forty columns",
    ]);
    title("busy|a_b #{pid} _(x) name that is much longer");
    t.there
        .ok(&["respawn-pane", "-k", "-t", "lab:1", "exec sh"]);
    title("|a_b #{pid} _(x) name that is much longer");
    // Its window goes, and the view with it.
    t.there.ok(&["kill-window", "-t", "lab:1"]);
    t.sees("rc 0");
    assert_eq!(t.views(), 0);
}

/// View only (board 45): `look` shows the window as `view` does, its client read-only there: what is typed reaches nothing, any key but `i`
/// shows tmux's own read-only line, and `i` ends it with 24 for the client here to open a view to type into, the view's session gone.
#[test]
fn look_shows_the_window_and_passes_no_key() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vlook", AGENT);
    // i ends the client outright, through a sink: a detach-client from the key ran the user's client-detached there, 2 of 2
    let hooks = t.there.root().join("user-hooks");
    let save = format!("run-shell 'echo detached >> {}'", hooks.display());
    t.there.ok(&["set-hook", "-g", "client-detached", &save]);
    let line = format!(
        "DANEEL_TMUX_SOCKET={} sh {} look {} {}; echo rc $?; exec sleep 1000",
        t.there.sock(),
        t.agent.display(),
        t.server().trim(),
        t.pane("lab:1")
    );
    t.open_line(&line);
    t.sees("SECOND");
    assert_eq!(
        t.there
            .ok(&["list-clients", "-F", "#{session_name} #{client_readonly}"])
            .trim(),
        format!(
            "{} 1",
            t.there
                .ok(&["list-clients", "-F", "#{session_name}"])
                .trim()
        )
    );
    t.here.press_when("lab:0", "SECOND", &["x", "y", "Enter"]);
    t.sees("Client is read-only");
    // cat there would have given back what reached it
    assert_eq!(
        t.there
            .ok(&["capture-pane", "-p", "-t", "lab:1"])
            .trim_end(),
        "SECOND"
    );
    t.here.press_when("lab:0", "SECOND", &["i"]);
    t.sees("rc 24");
    t.no_view("i");
    assert!(
        !t.there.ok(&["list-keys"]).contains("_keys "),
        "the view's table is left"
    );
    assert_eq!(
        std::fs::read_to_string(&hooks).unwrap_or_default(),
        "",
        "a hook of the user's ran there"
    );
    assert_eq!(
        t.there
            .ok(&["capture-pane", "-p", "-t", "lab:1"])
            .trim_end(),
        "SECOND"
    );
}

/// A view marks seen (done or wait to idle) the pane it was asked for, by that pane's own state: the condition was read on the window's
/// active pane, as the view's session has it before the view selects the asked one, and the mark written on the asked one. A window of two
/// there, the asked pane not the active one: an asked pane that asks keeps its question beside a done neighbour (it went idle), and a done
/// asked pane beside an asking neighbour is seen (it stayed done); the neighbour as it was both times.
#[test]
fn a_view_marks_seen_the_pane_it_was_asked_for_by_its_own_state() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vseen", AGENT);
    let asked = t.pane("lab:1");
    let at = format!("%{asked}");
    t.there
        .ok(&["split-window", "-d", "-t", "lab:1", "exec sleep 1000"]);
    let other = t
        .there
        .ok(&["display-message", "-p", "-t", "lab:1.1", "#{pane_id}"])
        .trim()
        .to_owned();
    let state = |p: &str| {
        t.there
            .ok(&["show-options", "-pqv", "-t", p, "@claude"])
            .trim()
            .to_owned()
    };
    for (mine, theirs, after) in [
        ("blocked:permission", "done", "blocked:permission"),
        ("done", "ask", "idle"),
    ] {
        t.there.ok(&["select-pane", "-t", &other]);
        t.there
            .ok(&["set-option", "-p", "-t", &at, "@claude", mine]);
        t.there
            .ok(&["set-option", "-p", "-t", &other, "@claude", theirs]);
        t.open_line(&t.line(t.server().trim(), &asked));
        // the mark is in the command list before the attach: done once the view shows the pane
        t.sees("SECOND");
        assert_eq!(state(&at), after, "the asked pane, {mine} beside {theirs}");
        assert_eq!(state(&other), theirs, "its neighbour, {theirs}");
        t.here
            .ok(&["respawn-pane", "-k", "-t", "lab:0", "exec sleep 1000"]);
        t.no_view("its pane here started again");
    }
}

/// Peek (board 45, coordinator 16:05: B, the read-only attach): `peek` shows the window as `look` does, its client read-only, with a key table
/// of the view's own: Escape and q end it with 25 (closed), Enter with 26 (open it here), v with 27 (View only), any other key reaches nothing;
/// each time the view's session, its sinks and its table gone, and a client-detached hook of the user's never ran (a detach-client from the key
/// ran it, 4 of 4: the agent's sinks end the client outright).
#[test]
fn peek_closes_or_hands_over_by_a_key() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vpeek", AGENT);
    let hooks = t.there.root().join("user-hooks");
    let save = format!("run-shell 'echo detached >> {}'", hooks.display());
    t.there.ok(&["set-hook", "-g", "client-detached", &save]);
    let line = format!(
        "DANEEL_TMUX_SOCKET={} sh {} peek {} {}; echo rc $?; exec sleep 1000",
        t.there.sock(),
        t.agent.display(),
        t.server().trim(),
        t.pane("lab:1")
    );
    // the window's active pane is another, and stays so: a peek shows the window as it is and selects nothing there (audit)
    let first = format!("%{}", t.pane("lab:1"));
    t.there
        .ok(&["split-window", "-d", "-t", "lab:1", "exec sleep 1000"]);
    let other = t
        .there
        .ok(&["display-message", "-p", "-t", "lab:1.1", "#{pane_id}"]);
    t.there.ok(&["select-pane", "-t", &other]);
    for (keys, rc) in [
        (&["x", "y", "Escape"][..], "rc 25"),
        (&["q"][..], "rc 25"),
        (&["Enter"][..], "rc 26"),
        (&["v"][..], "rc 27"),
    ] {
        t.open_line(&line);
        t.sees("SECOND");
        assert_eq!(
            t.there
                .ok(&[
                    "list-clients",
                    "-F",
                    "#{client_readonly} #{client_key_table}"
                ])
                .trim(),
            format!(
                "1 {}_keys",
                t.there
                    .ok(&["list-clients", "-F", "#{session_name}"])
                    .trim()
            )
        );
        t.here.press_when("lab:0", "SECOND", keys);
        t.sees(rc);
        t.no_view(rc);
        assert_eq!(
            t.there
                .ok(&["display-message", "-p", "-t", "lab:1", "#{pane_id}"]),
            other,
            "{keys:?}"
        );
        // cat there would have given back what reached it
        assert_eq!(
            t.there.ok(&["capture-pane", "-p", "-t", &first]).trim_end(),
            "SECOND",
            "{keys:?}"
        );
    }
    let keys = t.there.ok(&["list-keys"]);
    assert!(!keys.contains("_keys "), "a view's table is left: {keys}");
    assert_eq!(
        std::fs::read_to_string(&hooks).unwrap_or_default(),
        "",
        "a hook of the user's ran there"
    );
}

/// Typing from Peek: lab:1 runs an agent as tmux names it (claude), whose tty echoes what reaches it, at its prompt, with a
/// conversation id, and a client-detached hook of the user's that writes down if it ran; then a Peek of it with the stop key C-b.
fn typing_peek(t: &Two) -> (String, std::path::PathBuf) {
    typing_peek_with(t, "")
}

/// As typing_peek, the pane's program asking first for what `modes` turns on (bracketed paste, mouse reporting).
fn typing_peek_with(t: &Two, modes: &str) -> (String, std::path::PathBuf) {
    // tmux names a pane's program by its argv[0] (Linux), and the echo of the pane's tty shows what reached it: a bash named claude that
    // waits (a link named claude to cat did not run: cat is coreutils' multi-call program, which goes by that name)
    let run = format!(
        "exec bash -c 'printf \"{modes}SECOND\"; exec -a claude bash -c \"while :; do sleep 100; done\"'"
    );
    t.there.ok(&["respawn-pane", "-k", "-t", "lab:1", &run]);
    t.there.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "lab:1",
            "#{pane_current_command}",
        ],
        |c| c.trim() == "claude",
    );
    t.there
        .ok(&["set-option", "-p", "-t", "lab:1", "@claude", "idle"]);
    t.there.ok(&[
        "set-option",
        "-p",
        "-t",
        "lab:1",
        "@claude_session",
        "conv-1",
    ]);
    let hooks = t.there.root().join("user-hooks");
    let save = format!("run-shell 'echo detached >> {}'", hooks.display());
    t.there.ok(&["set-hook", "-g", "client-detached", &save]);
    let line = format!(
        "DANEEL_TMUX_SOCKET={} sh {} peek {} {} '' 7 C-b; echo rc $?; exec sleep 1000",
        t.there.sock(),
        t.agent.display(),
        t.server().trim(),
        t.pane("lab:1")
    );
    (line, hooks)
}

/// The client there: read-only or not, and its key table.
fn client_state(t: &Two) -> String {
    t.there
        .ok(&[
            "list-clients",
            "-F",
            "#{client_readonly} #{client_key_table}",
        ])
        .trim()
        .to_owned()
}

/// What reached the agent's pane: what it shows past SECOND.
fn reached(t: &Two) -> String {
    // what a respawn left (blank lines around SECOND) is not a key
    let s = t.there.ok(&["capture-pane", "-p", "-t", "lab:1"]);
    s.replace("SECOND", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Typing from Peek: before `i` nothing reaches the pane; `i` lets the person's own keys through (after a deaf start that drops keys typed ahead),
/// the stop key makes it read-only again in the same popup, and Escape ends it as before. No session or table of the view's stays, and the
/// user's client-detached never ran.
#[test]
fn peek_types_after_i_and_stops_by_the_stop_key() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vtype", AGENT);
    let (line, hooks) = typing_peek(&t);
    t.open_line(&line);
    t.sees("i types");
    t.here.press_when("lab:0", "i types", &["x"]);
    // `i`, and a key typed ahead of the typing client: the deaf start drops it
    t.here.press_when("lab:0", "i types", &["i", "k"]);
    t.sees("TYPING");
    t.there.wait(
        &[
            "list-clients",
            "-F",
            "#{client_readonly} #{client_key_table}",
        ],
        |c| c.trim().ends_with("_type"),
    );
    assert_eq!(reached(&t), "", "x before i, or k typed ahead, reached it");
    t.here.press_when("lab:0", "TYPING", &["1"]);
    t.there.wait(&["capture-pane", "-p", "-t", "lab:1"], |c| {
        c.contains("SECOND1")
    });
    t.here.press_when("lab:0", "TYPING", &["C-b"]);
    t.sees("i types again");
    t.there.wait(
        &[
            "list-clients",
            "-F",
            "#{client_readonly} #{client_key_table}",
        ],
        |c| c.trim().starts_with("1 ") && c.trim().ends_with("_keys"),
    );
    t.here.press_when("lab:0", "i types again", &["y"]);
    assert_eq!(reached(&t), "1", "y after the stop reached it");
    t.here.press_when("lab:0", "i types again", &["Escape"]);
    t.sees("rc 25");
    t.no_view("Escape");
    let keys = t.there.ok(&["list-keys"]);
    assert!(
        !keys.contains("_keys ") && !keys.contains("_type ") && !keys.contains("_deaf "),
        "a view's table is left: {keys}"
    );
    assert_eq!(
        std::fs::read_to_string(&hooks).unwrap_or_default(),
        "",
        "a hook of the user's ran there"
    );
}

/// Typing from Peek: the pane's state class changes after `i`: the next key reaches nothing, and Peek is read-only again with the words that say why.
#[test]
fn peek_typing_stops_when_the_question_changes() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vtchg", AGENT);
    let (line, _) = typing_peek(&t);
    t.open_line(&line);
    t.here.press_when("lab:0", "i types", &["i"]);
    t.there.wait(
        &[
            "list-clients",
            "-F",
            "#{client_readonly} #{client_key_table}",
        ],
        |c| c.trim().ends_with("_type"),
    );
    t.there
        .ok(&["set-option", "-p", "-t", "lab:1", "@claude", "busy"]);
    t.here.press_when("lab:0", "TYPING", &["z"]);
    t.sees("question changed");
    assert_eq!(reached(&t), "", "z reached a pane whose state changed");
    assert!(client_state(&t).starts_with("1 "), "{}", client_state(&t));
    t.here.press_when("lab:0", "question changed", &["Escape"]);
    t.sees("rc 25");
    t.no_view("Escape");
}

/// Typing from Peek, each part of the guard: after `i` one thing of the pane changes, then a key: not one byte reaches the pane (or the pane made
/// active instead), the typing client ends, and Peek is read-only again with the words that say so. Each part has a mutant of the agent
/// that turns its case red (plans: the mutant list).
#[test]
fn peek_typing_reaches_nothing_once_the_pane_is_another() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vtneg", AGENT);
    let (line, hooks) = typing_peek(&t);
    // a respawn keeps the screen: each run clears it first, so that what reached a pane is only what this round's key brought
    let agent_run = "exec bash -c 'printf \"\\033[H\\033[2JSECOND\"; exec -a claude bash -c \"while :; do sleep 100; done\"'";
    let other_run = "exec bash -c 'printf \"\\033[H\\033[2JSECOND\"; exec -a opencode bash -c \"while :; do sleep 100; done\"'";
    // `exec -a` is bash's: /bin/sh ran coreutils by the name claude, whose error stayed on the screen
    let dead_run =
        "exec bash -c 'printf \"\\033[H\\033[2JSECOND\"; exec -a claude bash -c \"exit 0\"'";
    type Change<'a> = (&'a str, Box<dyn Fn(&Two) + 'a>, Box<dyn Fn(&Two) + 'a>);
    let cases: Vec<Change> = vec![
        (
            "its program",
            Box::new(|t: &Two| {
                t.there
                    .ok(&["respawn-pane", "-k", "-t", "lab:1", other_run]);
                t.there.wait(
                    &[
                        "display-message",
                        "-p",
                        "-t",
                        "lab:1",
                        "#{pane_current_command}",
                    ],
                    |c| c.trim() == "opencode",
                );
            }),
            Box::new(|t: &Two| {
                t.there
                    .ok(&["respawn-pane", "-k", "-t", "lab:1", agent_run]);
                t.there.wait(
                    &[
                        "display-message",
                        "-p",
                        "-t",
                        "lab:1",
                        "#{pane_current_command}",
                    ],
                    |c| c.trim() == "claude",
                );
            }),
        ),
        (
            "its conversation",
            Box::new(|t: &Two| {
                t.there
                    .ok(&[
                        "set-option",
                        "-p",
                        "-t",
                        "lab:1",
                        "@claude_session",
                        "conv-2",
                    ])
                    .clear()
            }),
            Box::new(|t: &Two| {
                t.there
                    .ok(&[
                        "set-option",
                        "-p",
                        "-t",
                        "lab:1",
                        "@claude_session",
                        "conv-1",
                    ])
                    .clear()
            }),
        ),
        (
            "its state",
            Box::new(|t: &Two| {
                t.there
                    .ok(&[
                        "set-option",
                        "-p",
                        "-t",
                        "lab:1",
                        "@claude",
                        "blocked:permission",
                    ])
                    .clear()
            }),
            Box::new(|t: &Two| {
                t.there
                    .ok(&["set-option", "-p", "-t", "lab:1", "@claude", "idle"])
                    .clear()
            }),
        ),
        (
            "another pane active",
            // the same agent in every other way (program, conversation, state): only the pane itself tells them apart (its mutant was green
            // with a cat there, which the program check refused)
            Box::new(move |t: &Two| {
                t.there.ok(&["split-window", "-t", "lab:1", agent_run]);
                t.there.wait(
                    &[
                        "display-message",
                        "-p",
                        "-t",
                        "lab:1",
                        "#{pane_current_command}",
                    ],
                    |c| c.trim() == "claude",
                );
                t.there
                    .ok(&["set-option", "-p", "-t", "lab:1", "@claude", "idle"]);
                t.there.ok(&[
                    "set-option",
                    "-p",
                    "-t",
                    "lab:1",
                    "@claude_session",
                    "conv-1",
                ]);
            }),
            Box::new(|t: &Two| {
                let p = t
                    .there
                    .ok(&["display-message", "-p", "-t", "lab:1", "#{pane_id}"]);
                let got = t.there.ok(&["capture-pane", "-p", "-t", p.trim()]);
                assert_eq!(
                    got.replace("SECOND", "")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" "),
                    "",
                    "a byte reached the pane made active"
                );
                t.there.ok(&["kill-pane", "-t", p.trim()]);
            }),
        ),
        (
            "copy mode",
            Box::new(|t: &Two| t.there.ok(&["copy-mode", "-t", "lab:1"]).clear()),
            // copy-mode -q leaves it, as a cancel would, and is no key press (tests/guards.rs counts those)
            Box::new(|t: &Two| t.there.ok(&["copy-mode", "-q", "-t", "lab:1"]).clear()),
        ),
        (
            "synchronised panes",
            Box::new(|t: &Two| {
                t.there
                    .ok(&["set-option", "-w", "-t", "lab:1", "synchronize-panes", "on"])
                    .clear()
            }),
            Box::new(|t: &Two| {
                t.there
                    .ok(&[
                        "set-option",
                        "-w",
                        "-t",
                        "lab:1",
                        "synchronize-panes",
                        "off",
                    ])
                    .clear()
            }),
        ),
        (
            "the other agent's conversation",
            Box::new(|t: &Two| {
                t.there
                    .ok(&[
                        "set-option",
                        "-p",
                        "-t",
                        "lab:1",
                        "@opencode_session",
                        "conv-3",
                    ])
                    .clear()
            }),
            Box::new(|t: &Two| {
                t.there
                    .ok(&["set-option", "-p", "-u", "-t", "lab:1", "@opencode_session"])
                    .clear()
            }),
        ),
        (
            "a dead pane",
            Box::new(|t: &Two| {
                t.there
                    .ok(&["set-option", "-w", "-t", "lab:1", "remain-on-exit", "on"]);
                t.there.ok(&["respawn-pane", "-k", "-t", "lab:1", dead_run]);
                t.there.wait(
                    &["display-message", "-p", "-t", "lab:1", "#{pane_dead}"],
                    |c| c.trim() == "1",
                );
            }),
            Box::new(|t: &Two| {
                t.there
                    .ok(&["set-option", "-w", "-t", "lab:1", "remain-on-exit", "off"]);
                t.there
                    .ok(&["respawn-pane", "-k", "-t", "lab:1", agent_run]);
                t.there.wait(
                    &[
                        "display-message",
                        "-p",
                        "-t",
                        "lab:1",
                        "#{pane_current_command}",
                    ],
                    |c| c.trim() == "claude",
                );
            }),
        ),
        (
            "its input off",
            Box::new(|t: &Two| t.there.ok(&["select-pane", "-d", "-t", "lab:1"]).clear()),
            Box::new(|t: &Two| t.there.ok(&["select-pane", "-e", "-t", "lab:1"]).clear()),
        ),
    ];
    for (what, change, undo) in &cases {
        t.open_line(&line);
        t.here.press_when("lab:0", "i types", &["i"]);
        t.there.wait(
            &[
                "list-clients",
                "-F",
                "#{client_readonly} #{client_key_table}",
            ],
            |c| c.trim().ends_with("_type"),
        );
        change(&t);
        t.here.press_when("lab:0", "TYPING", &["z"]);
        t.sees("question changed");
        assert!(
            client_state(&t).starts_with("1 "),
            "{what}: {}",
            client_state(&t)
        );
        undo(&t);
        assert_eq!(reached(&t), "", "{what}: z reached the pane");
        t.here.press_when("lab:0", "question changed", &["Escape"]);
        t.sees("rc 25");
        t.no_view(what);
    }
    assert_eq!(
        std::fs::read_to_string(&hooks).unwrap_or_default(),
        "",
        "a hook of the user's ran there"
    );
    let keys = t.there.ok(&["list-keys"]);
    assert!(
        !keys.contains("_type ") && !keys.contains("_deaf "),
        "a view's table is left: {keys}"
    );
}

/// Typing from Peek: a client of before sends four words: Peek is read-only as it was, `i` reaches nothing and types nothing; and a stop key that is
/// not one key name is refused before anything is made.
#[test]
fn peek_without_a_stop_key_never_types() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vtold", AGENT);
    let (line, _) = typing_peek(&t);
    let old = line.replace(" '' 7 C-b;", " '' 7;");
    assert_ne!(old, line);
    t.open_line(&old);
    t.sees("SECOND");
    t.here.press_when("lab:0", "SECOND", &["i", "z"]);
    t.here.press_when("lab:0", "SECOND", &["Escape"]);
    t.sees("rc 25");
    t.no_view("Escape");
    assert_eq!(
        reached(&t),
        "",
        "a key reached the pane from a read-only Peek"
    );
    // names that could never stop it are refused too (audits): Any, a mouse key, Escape, an option, in any case, a code, a name ending in [
    // each run says its own word: a respawn keeps the screen, and "rc 2" was already there in "rc 25" (it passed on that)
    for (i, odd) in [
        "C-b;kill-server",
        "Any",
        "MouseDown1Pane",
        "Escape",
        "-x",
        "any",
        "ESCAPE",
        "0x1b",
        "wheeluppane",
        "C-M-[",
    ]
    .iter()
    .enumerate()
    {
        let bad = line
            .replace(" '' 7 C-b;", &format!(" '' 7 '{odd}';"))
            .replace("echo rc $?", &format!("echo refused{i} $?"));
        assert_ne!(bad, line);
        t.here.ok(&["respawn-pane", "-k", "-t", "lab:0", &bad]);
        t.sees(&format!("refused{i} 2"));
        assert_eq!(t.views(), 0, "a view was made for the stop key {odd}");
    }
}

/// Typing from Peek, what tmux passes on before any key table (audit, HIGH, 5 of 5 each before the fix): a paste and a mouse click. The pane asks for
/// bracketed paste and mouse reporting, so a byte of either that reached it shows (its tty echoes it). A paste typed ahead of the typing
/// client lands in the deaf start's own window; a paste after the pane changed lands in the sink's own window; a click reaches nothing,
/// changed or not; and a key after all that still types, as before.
#[test]
fn peek_typing_passes_no_paste_or_click_around_the_guard() {
    if !tmux_present() {
        return;
    }
    const PASTE: [&str; 17] = [
        "-H", "1b", "5b", "32", "30", "30", "7e", "50", "41", "53", "54", "45", "1b", "5b", "32",
        "30", "31",
    ];
    const CLICK: [&str; 19] = [
        "-H", "1b", "5b", "3c", "30", "3b", "35", "3b", "35", "4d", "1b", "5b", "3c", "30", "3b",
        "35", "3b", "35", "6d",
    ];
    let t = Two::new("vtpst", AGENT);
    let (line, hooks) = typing_peek_with(&t, "\\\\033[?2004h\\\\033[?1000h\\\\033[?1006h");
    // a paste typed ahead of the typing client
    t.open_line(&line);
    // `i` and the paste in one write (69 is i): the paste comes before the typing client, or in its deaf start
    let mut ahead = vec!["-H", "69"];
    ahead.extend_from_slice(&PASTE[1..]);
    ahead.push("7e");
    t.here.press_when("lab:0", "i types", &ahead);
    t.there.wait(
        &[
            "list-clients",
            "-F",
            "#{client_readonly} #{client_key_table}",
        ],
        |c| c.trim().ends_with("_type"),
    );
    assert_eq!(reached(&t), "", "a paste typed ahead reached the pane");
    // a click with nothing changed reaches nothing either, and a key after it types
    t.here.press_when("lab:0", "TYPING", &CLICK);
    t.here.press_when("lab:0", "TYPING", &["1"]);
    t.there
        .wait(&["capture-pane", "-p", "-t", "lab:1"], |c| c.contains('1'));
    assert_eq!(reached(&t), "1", "a click reached the pane");
    // the pane changes; then a paste, then a click: nothing
    t.there
        .ok(&["set-option", "-p", "-t", "lab:1", "@claude", "busy"]);
    let mut paste = PASTE.to_vec();
    paste.push("7e");
    t.here.press_when("lab:0", "TYPING", &paste);
    t.sees("question changed");
    t.here.press_when("lab:0", "question changed", &CLICK);
    assert_eq!(
        reached(&t),
        "1",
        "a paste or a click after the change reached the pane"
    );
    t.here.press_when("lab:0", "question changed", &["Escape"]);
    t.sees("rc 25");
    t.no_view("Escape");
    assert_eq!(
        std::fs::read_to_string(&hooks).unwrap_or_default(),
        "",
        "a hook of the user's ran there"
    );
    let keys = t.there.ok(&["list-keys"]);
    assert!(
        !keys.contains("_type ") && !keys.contains("_deaf "),
        "a view's table is left: {keys}"
    );
}

/// Typing from Peek, the deaf start (audit, HIGH-2): a paste read while the typing client's table drops keys went to the real pane, as tmux passes a
/// paste on before any table. The paste goes out the moment the client shows its deaf table, with the pane changed at once: read in the
/// deaf start it falls in that start's own window; read after it, it fails the guard and falls in the sink's own window. Not one byte
/// either way (with the agent before the fix, both ways reached the pane).
#[test]
fn peek_typing_passes_no_paste_in_its_deaf_start() {
    if !tmux_present() {
        return;
    }
    const PASTE: [&str; 18] = [
        "-H", "1b", "5b", "32", "30", "30", "7e", "50", "41", "53", "54", "45", "1b", "5b", "32",
        "30", "31", "7e",
    ];
    let t = Two::new("vtdeaf", AGENT);
    let (line, _) = typing_peek_with(&t, "\\\\033[?2004h");
    t.open_line(&line);
    t.here.press_when("lab:0", "i types", &["i"]);
    t.there.wait(
        &[
            "list-clients",
            "-F",
            "#{client_readonly} #{client_key_table}",
        ],
        |c| c.trim().ends_with("_deaf"),
    );
    t.there
        .ok(&["set-option", "-p", "-t", "lab:1", "@claude", "busy"]);
    t.here.press_when("lab:0", "TYPING", &PASTE);
    // the deaf start (read-only itself, in a table of its own) ends in typing (a paste read in it) or the guard sent it to the read-only
    // round's table (a paste read after it): a key settles both
    let state = t.there.wait(
        &[
            "list-clients",
            "-F",
            "#{client_readonly} #{client_key_table}",
        ],
        |c| {
            let c = c.trim();
            c.ends_with("_type") || c.ends_with("_keys")
        },
    );
    if state.trim().ends_with("_type") {
        t.here.press_when("lab:0", "TYPING", &["z"]);
    }
    t.sees("question changed");
    assert_eq!(
        reached(&t),
        "",
        "a paste around the deaf start reached the pane"
    );
    t.here.press_when("lab:0", "question changed", &["Escape"]);
    t.sees("rc 25");
    t.no_view("Escape");
}

/// Typing from Peek (re-audit, HIGH: a file was made): the user's own global hooks that split a new window or session, with a shell there, while a
/// paste comes into the deaf start and after the pane changed: the hooks that a window of Daneel's own once ran (re-audits: after a new
/// window or session, a window, pane or session made). The deaf start and a client after a failed key are read-only, which tmux passes
/// no paste for, whatever window it shows: the command in the paste never runs.
#[test]
fn peek_typing_runs_no_paste_in_a_shell_a_user_hook_made() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vthook", AGENT);
    let (line, _) = typing_peek_with(&t, "\\\\033[?2004h");
    t.there
        .ok(&["set-option", "-g", "default-shell", "/bin/sh"]);
    t.there
        .ok(&["set-hook", "-g", "after-new-window", "split-window"]);
    t.there
        .ok(&["set-hook", "-g", "after-new-session", "split-window"]);
    for hook in ["window-created", "pane-created", "session-created"] {
        t.there.ok(&["set-hook", "-g", hook, "split-window"]);
    }
    let paste = |file: &std::path::Path| -> Vec<String> {
        let text = format!("\x1b[200~touch {}\r\x1b[201~", file.display());
        let mut v = vec!["-H".to_owned()];
        v.extend(text.bytes().map(|b| format!("{b:02x}")));
        v
    };
    let first = t.there.root().join("ran-in-the-deaf-start");
    let second = t.there.root().join("ran-after-the-change");
    t.open_line(&line);
    t.here.press_when("lab:0", "i types", &["i"]);
    t.there.wait(
        &[
            "list-clients",
            "-F",
            "#{client_readonly} #{client_key_table}",
        ],
        |c| c.trim().ends_with("_deaf"),
    );
    let p1 = paste(&first);
    let p1: Vec<&str> = p1.iter().map(String::as_str).collect();
    t.here.press_when("lab:0", "TYPING", &p1);
    t.there.wait(
        &[
            "list-clients",
            "-F",
            "#{client_readonly} #{client_key_table}",
        ],
        |c| c.trim().ends_with("_type"),
    );
    t.there
        .ok(&["set-option", "-p", "-t", "lab:1", "@claude", "busy"]);
    let p2 = paste(&second);
    let p2: Vec<&str> = p2.iter().map(String::as_str).collect();
    t.here.press_when("lab:0", "TYPING", &p2);
    t.sees("question changed");
    t.here.press_when("lab:0", "question changed", &["Escape"]);
    t.sees("rc 25");
    t.no_view("Escape");
    // a shell that took a line runs it at once; the view is gone by now, its panes with it
    assert!(
        !first.exists(),
        "a paste in the deaf start ran in a shell a hook made"
    );
    assert!(
        !second.exists(),
        "a paste after the change ran in a shell a hook made"
    );
}

/// The limit of tmux's read-only client that docs/concepts.md gives (coordinator 18:25, option a): while a View only tab or a Peek is open there,
/// `send-keys` without -c is refused when tmux takes our client for its target ("client is read-only": the most recently active one). Pinned on
/// the tmux the gate runs: a tmux that changes it fails here, and the docs change with it. (What a script uses instead, -c with a client of its
/// own or set-buffer with paste-buffer, was measured once on 3.8a: a probe, as a test of it would be one more blind press, tests/guards.rs.)
#[test]
fn a_script_there_is_refused_send_keys_while_a_view_only_is_open() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vpaste", AGENT);
    let line = format!(
        "DANEEL_TMUX_SOCKET={} sh {} look {} {}; echo rc $?; exec sleep 1000",
        t.there.sock(),
        t.agent.display(),
        t.server().trim(),
        t.pane("lab:1")
    );
    t.open_line(&line);
    t.sees("SECOND");
    let refused = t.there.try_press_when("lab:1", "SECOND", &["-l", "typed"]);
    assert_eq!(
        (
            refused.status.code(),
            String::from_utf8_lossy(&refused.stderr).trim()
        ),
        (Some(1), "client is read-only")
    );
    assert_eq!(
        t.there
            .ok(&["capture-pane", "-p", "-t", "lab:1"])
            .trim_end(),
        "SECOND"
    );
    t.here.press_when("lab:0", "SECOND", &["i"]);
    t.sees("rc 24");
    t.no_view("i");
}

/// A sink of Peek's ends only the client of its view (audit, HIGH): another client of the person's that gets there (choose-tree, prefix `(`
/// and `)`) is sent back where it was, alive, and writes down no key; the peek goes on, and its own key ends it as before.
#[test]
fn a_sink_ends_only_its_own_client() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vsink", AGENT);
    let line = format!(
        "DANEEL_TMUX_SOCKET={} sh {} peek {} {}; echo rc $?; exec sleep 1000",
        t.there.sock(),
        t.agent.display(),
        t.server().trim(),
        t.pane("lab:1")
    );
    t.open_line(&line);
    t.sees("SECOND");
    let view = t.there.ok(&["list-clients", "-F", "#{session_name}"]);
    let view = view.trim().to_owned();
    // the person's own client of that server, on lab
    let other = format!(
        "env -u TMUX tmux -S {} attach-session -t =lab; echo other gone; exec sleep 1000",
        t.there.sock()
    );
    t.here.ok(&["new-window", "-d", "-t", "lab:5", &other]);
    let theirs = t.there.wait(
        &["list-clients", "-F", "#{session_name} #{client_name}"],
        |c| c.lines().any(|l| l.starts_with("lab ")),
    );
    let theirs = theirs
        .lines()
        .find_map(|l| l.strip_prefix("lab "))
        .expect("the other client")
        .to_owned();
    for code in ["25", "26", "27"] {
        t.there.ok(&[
            "switch-client",
            "-c",
            &theirs,
            "-t",
            &format!("={view}_{code}"),
        ]);
        t.there.wait(
            &["list-clients", "-F", "#{client_name} #{session_name}"],
            |c| c.lines().any(|l| l == format!("{theirs} lab")),
        );
    }
    // one attached straight to a sink has no last session (switch-client -l fails there, re-review): it goes to the pane's session
    let straight = format!(
        "env -u TMUX tmux -S {} attach-session -t ={view}_26; echo straight gone; exec sleep 1000",
        t.there.sock()
    );
    t.here.ok(&["new-window", "-d", "-t", "lab:6", &straight]);
    t.there
        .wait(&["list-clients", "-F", "#{session_name}"], |c| {
            c.lines().filter(|l| *l == "lab").count() == 2
        });
    assert_eq!(
        t.there.ok(&[
            "show-options",
            "-qv",
            "-t",
            &format!("={view}:"),
            "@dnl_end"
        ]),
        ""
    );
    for w in ["lab:5", "lab:6"] {
        let screen = t.here.ok(&["capture-pane", "-p", "-t", w]);
        assert!(!screen.contains("gone"), "{screen}");
    }
    t.here.press_when("lab:0", "SECOND", &["Escape"]);
    t.sees("rc 25");
    t.no_view("Escape");
    let left = t.there.ok(&["list-sessions", "-F", "#{session_name}"]);
    assert!(!left.contains("_dnl_"), "{left}");
    assert!(
        t.there
            .ok(&["list-clients", "-F", "#{client_name} #{session_name}"])
            .lines()
            .any(|l| l == format!("{theirs} lab")),
        "the other client went"
    );
}

/// A third word, `where`, puts the window's index and its folder after its name; without it, or with a word that this agent does not know (one of a
/// later client), the title is what it was. A folder's name is anybody's: no `|` of it, nor a control character, which tmux writes as it is.
#[test]
fn the_title_says_where_to_who_asks() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vwhere", AGENT);
    let dir = t.there.root().join("a|b\x1b]2;x\x07c");
    std::fs::create_dir(&dir).expect("mkdir");
    let run = format!("cd {}/a*c && exec cat", t.there.root().display());
    t.there.ok(&["respawn-pane", "-k", "-t", "lab:1", &run]);
    t.there.ok(&["rename-window", "-t", "lab:1", "web"]);
    t.there.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "lab:1",
            "#{pane_current_command}",
        ],
        |c| c == "cat",
    );
    for (word, want) in [
        ("", "|web"),
        (" later", "|web"),
        (" where", "|web|1 a_b_]2;x_c"),
    ] {
        let pane = t.pane("lab:1");
        let line = t.line(&t.server(), &pane);
        let line = line.replace(&format!(" {pane};"), &format!(" {pane}{word};"));
        t.here.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
        t.here.wait(
            &["display-message", "-p", "-t", "lab:0", "#{pane_title}"],
            |g| g == want,
        );
    }
    // the index as it is there now, once tmux looks at the title again: a state or a name that changes (the output of a program is not enough)
    t.there.ok(&["move-window", "-s", "lab:1", "-t", "lab:7"]);
    t.there
        .ok(&["set-option", "-p", "-t", "lab:7", "@claude", ""]);
    t.here.wait(
        &["display-message", "-p", "-t", "lab:0", "#{pane_title}"],
        |g| g == "|web|7 a_b_]2;x_c",
    );
}

/// Opens and closes a view in every way there is; gives what ran of the hooks of whoever uses that server while it was closed.
fn hooks(test: &str, script: &str) -> String {
    let t = Two::new(test, script);
    let log = t.there.root().join("hooks");
    for e in EVENTS {
        for i in [0, 9] {
            let what = format!("run-shell \"echo {e} >>{}\"", log.display());
            t.there.ok(&["set-hook", "-g", &format!("{e}[{i}]"), &what]);
        }
    }
    let read = || std::fs::read_to_string(&log).unwrap_or_default();
    let settle = || {
        // What a hook runs is done in order, and before what comes after it.
        t.there.ok(&["run-shell", "sleep 0.3"]);
    };
    // Somebody else's client, as a check that the log says what happens.
    let attach = format!("env -u TMUX tmux -S {} attach -t lab", t.there.sock());
    t.here.ok(&["new-window", "-d", "-t", "lab:5", &attach]);
    t.there
        .wait(&["list-clients", "-F", "x"], |c| !c.is_empty());
    t.here.ok(&["kill-window", "-t", "lab:5"]);
    t.there.wait(&["list-clients", "-F", "x"], str::is_empty);
    settle();
    let check = read();
    assert!(
        check.contains("client-attached") && check.contains("client-detached"),
        "{check}"
    );

    let mut ran = String::new();
    let view = || t.there.ok(&["list-clients", "-F", "#{session_name}"]);
    let client = || t.there.ok(&["list-clients", "-F", "#{client_pid}"]);
    let ways: [(&str, &dyn Fn()); 6] = [
        ("HUP", &|| {
            drop(
                t.here
                    .ok(&["respawn-pane", "-k", "-t", "lab:0", "exec sleep 1000"]),
            )
        }),
        ("TERM", &|| drop(t.there.sh(&format!("kill {}", client())))),
        ("KILL", &|| {
            drop(t.there.sh(&format!("kill -9 {}", client())))
        }),
        ("detach", &|| {
            drop(t.there.ok(&["detach-client", "-s", &view()]))
        }),
        ("by name", &|| {
            let tty = t.there.ok(&["list-clients", "-F", "#{client_name}"]);
            t.there.ok(&["detach-client", "-t", &tty]);
        }),
        // Close view (R1b): the agent there ends the view's client outright, before the pane here goes
        ("close", &|| {
            let said = t.close(&format!("_dnl_{NAMED}"));
            assert!(
                said.contains("OK closed") && said.contains("rc 0"),
                "{said}"
            );
        }),
    ];
    for (name, close) in ways {
        if name == "close" {
            t.open_as("lab:1", NAMED);
        } else {
            t.open("lab:1");
        }
        t.sees("SECOND");
        settle();
        std::fs::write(&log, "").expect("write");
        close();
        t.no_view(name);
        settle();
        for l in read().lines() {
            ran.push_str(&format!("{name}: {l}\n"));
        }
        // The window is nobody's but its own session's.
        t.there.ok(&["has-session", "-t", "lab:1"]);
    }
    ran
}

/// A hangup takes the agent's shell with the client, and the client's hook alone does not always close the view (tmux's client takes a HUP as a
/// TERM, and then client-detached often finds no session): with that hook doing nothing the shell's rename must still close it, every time.
#[test]
fn a_hangup_closes_it_without_the_client_hook() {
    if !tmux_present() {
        return;
    }
    let own = "set-hook -t \"=$view:\" client-detached \"kill-session -t '=$view:'\"";
    assert_eq!(AGENT.matches(own).count(), 1);
    let t = Two::new(
        "vhup",
        &AGENT.replace(own, "set-hook -t \"=$view:\" client-detached ''"),
    );
    for _ in 0..3 {
        t.open("lab:1");
        t.sees("SECOND");
        t.there.ok(&["run-shell", "sleep 0.3"]);
        t.here
            .ok(&["respawn-pane", "-k", "-t", "lab:0", "exec sleep 1000"]);
        t.no_view("HUP, no client hook");
    }
}

/// While its shell ignores HUP, a server that does not answer must not keep it: the rename after a hangup has the agent's time limit too, so the
/// shell ends and no tmux client of that server is left (a tmux that never answers rename-session stands in for a hung server).
#[test]
fn a_hangup_leaves_nothing_running_when_the_server_hangs() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vhang", AGENT);
    let real = std::process::Command::new("sh")
        .args(["-c", "command -v tmux"])
        .output()
        .expect("sh");
    let real = String::from_utf8(real.stdout).expect("utf-8");
    let bin = t.there.root().join("bin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let fake = bin.join("tmux");
    daneel_lab::write_program(
        &fake,
        &format!(
            "#!/bin/sh\ncase \" $* \" in *\" rename-session \"*) while :; do sleep 1; done ;; esac\nexec {} \"$@\"\n",
            real.trim()
        ),
    );
    let line = format!(
        "PATH={}:$PATH DANEEL_TMUX_TIMEOUT=1 {}",
        bin.display(),
        t.line(&t.server(), &t.pane("lab:1"))
    );
    t.here.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    t.there
        .wait(&["list-clients", "-F", "#{session_name}"], |c| {
            c.contains("_dnl_")
        });
    t.sees("SECOND");
    t.here
        .ok(&["respawn-pane", "-k", "-t", "lab:0", "exec sleep 1000"]);
    let server = t.there.ok(&["display-message", "-p", "#{pid}"]);
    let agent = t.agent.to_str().expect("utf-8").to_owned();
    let sock = t.there.sock().to_string();
    let left = || {
        let mut found = Vec::new();
        for pattern in [&agent, &sock] {
            let o = std::process::Command::new("pgrep")
                .args(["-a", "-f", pattern])
                .output()
                .expect("pgrep");
            for l in String::from_utf8_lossy(&o.stdout).lines() {
                if l.split(' ').next() != Some(server.trim()) {
                    found.push(l.to_owned());
                }
            }
        }
        if found.is_empty() {
            Ok(())
        } else {
            Err(found.join("\n"))
        }
    };
    let ms = std::time::Duration::from_millis;
    if let Err(e) = daneel_lab::try_until("nothing left", ms(8000), ms(50), left) {
        panic!("still running 8 s after the hangup:\n{e}");
    }
}

/// The number a client of R1b names its view's session by (random, 64 bits, in Daneel).
const NAMED: &str = "18446744073709551615";

#[test]
fn closing_it_runs_no_hook_of_the_user() {
    if tmux_present() {
        // Those that nothing here does: tmux itself tells everybody of a client that is detached by somebody, and only that.
        let all = hooks("vhook", AGENT);
        assert!(foreign(&all).is_empty(), "{all}");
        // R1b, done when 2: a save hooked on client-detached (resurrect's users have one) must not run when a view is closed. A hangup (the pane
        // here killed) ran the user's client-detached in 2 of 20 slowed rounds (3.8a, 2026-12-22): Close view asks the agent there to end the
        // client outright first, and that way runs no hook of the user's at all, client-detached neither.
        let closed: Vec<&str> = all.lines().filter(|l| l.starts_with("close:")).collect();
        assert!(closed.is_empty(), "{all}");
    }
}

/// The user's hooks that ran, beyond the one tmux itself runs for a client detached by somebody. A hangup is one of those: tmux's client takes a
/// HUP as it takes TERM (client.c, 3.7b and 3.8: MSG_EXITING, exit 1), and then, as for TERM, the server tells everybody's client-detached now
/// and then (checks.test-tmux-alt, 3.8a, 2026-12-15, once the view no longer stayed: HUP's two lines and nothing else). A client killed outright
/// is lost by the server with its session, so only the view's own hook runs.
fn foreign(all: &str) -> Vec<&str> {
    all.lines()
        .filter(|l| !l.ends_with(": client-detached") || l.starts_with("KILL"))
        .collect()
}

/// The test before this one can fail: the view's hook made a global one (after the user's [0] and [9]) lets theirs run.
/// Not with destroy-unattached on, as it was: that also lets them run, but tmux's server can crash then (2026-12-14, 3.7b, once in a pre-push
/// run: SIGSEGV in server_client_get_pane from cmd_find_from_client, a hook's client still holding the session destroy-unattached had
/// destroyed, curw NULL; 3.8's cmd_find_from_client reads c->session->curw->window the same way).
#[test]
fn without_its_own_hook_it_would() {
    if !tmux_present() {
        return;
    }
    let own = "set-hook -t \"=$view:\" client-detached \"kill-session -t '=$view:'\"";
    assert_eq!(AGENT.matches(own).count(), 1);
    // Only for the view's client: from the second round on it also ran for a client whose session read as lab, before the view's attach,
    // which then found no view (measured, 3.7b).
    let other = AGENT.replace(
        own,
        "set-hook -g 'client-detached[99]' \"if -F '#{==:#{session_name},$view}' { kill-session -t '=$view:' }\"",
    );
    let ran = hooks("vhookn", &other);
    assert!(
        foreign(&ran)
            .iter()
            .any(|l| l.ends_with(": client-detached")),
        "{ran}"
    );
}

#[test]
fn whoever_is_there_keeps_their_size() {
    if !tmux_present() {
        return;
    }
    for mode in ["latest", "smallest", "largest"] {
        let t = Two::new(&format!("vsize{mode}"), AGENT);
        t.there.ok(&["set-option", "-g", "window-size", mode]);
        let size = || {
            t.there.ok(&[
                "list-windows",
                "-t",
                "lab",
                "-F",
                "#{window_width}x#{window_height}",
            ])
        };
        let attach = format!("env -u TMUX tmux -S {} attach -t lab", t.there.sock());
        t.here.ok(&[
            "new-session",
            "-d",
            "-s",
            "theirs",
            "-x",
            "120",
            "-y",
            "40",
            &attach,
        ]);
        t.there
            .wait(&["list-clients", "-F", "x"], |c| !c.is_empty());
        t.there.ok(&["select-window", "-t", "lab:1"]);
        t.there.wait(
            &["list-windows", "-t", "lab", "-F", "#{window_width}"],
            |w| w.contains("120"),
        );
        let before = size();
        // In a terminal of 80 x 24, and with something typed into it.
        t.open("lab:1");
        t.sees("SECOND");
        t.here.ok(&["send-keys", "-t", "lab:0", "x", "Enter"]);
        t.there
            .wait(&["capture-pane", "-p", "-t", "lab:1"], |c| c.contains('x'));
        assert_eq!(size(), before, "{mode}");
        t.there.ok(&["select-window", "-t", "lab:0"]);
        t.here
            .ok(&["resize-window", "-t", "lab:0", "-x", "50", "-y", "10"]);
        t.here.ok(&["run-shell", "sleep 0.3"]);
        assert_eq!(size(), before, "{mode}");
    }
}

#[test]
fn what_it_does_not_show() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vnot", AGENT);
    let (server, pane) = (t.server(), t.pane("lab:1"));
    let run = |line: &str, rc: u32| {
        t.here.ok(&["respawn-pane", "-k", "-t", "lab:0", line]);
        t.sees(&format!("rc {rc}"));
        assert_eq!(t.views(), 0);
    };
    run(&t.line(&server, "77"), 21);
    run(&t.line("1-1", &pane), 20);
    for (server, pane) in [
        ("x", pane.as_str()),
        (&server, "%1"),
        (&server, "1,1"),
        ("'#{pid}'", "1"),
        ("", "1"),
    ] {
        run(&t.line(server, &format!("'{pane}'")), 2);
    }
    // A tab that shows another machine: that would be a mirror of a mirror.
    daneel_lab::view_tab(|a| t.there.ok(a), "lab:1", "host-c/1-1/7");
    run(&t.line(&server, &pane), 21);
    t.there
        .ok(&["respawn-pane", "-k", "-t", "lab:1", "exec sleep 1000"]);
    t.there
        .ok(&["new-session", "-d", "-s", "__bootstrap", "exec sleep 1000"]);
    run(&t.line(&server, &t.pane("__bootstrap:")), 21);
    let down = t
        .line(&server, &pane)
        .replace(t.there.sock(), "/nonexistent");
    run(&down, 22);
    // What cannot be shown leaves nothing behind.
    let dumb = t
        .line(&server, &pane)
        .replace(" sh ", " sh -c 'exec </dev/null >/dev/null; . \"$0\"' ");
    t.here.ok(&["respawn-pane", "-k", "-t", "lab:0", &dumb]);
    t.sees("rc 1");
    assert_eq!(t.views(), 0);
    // The server goes while somebody looks.
    t.open("lab:1");
    t.there.ok(&["kill-server"]);
    t.sees("rc 1");
}

/// Somebody at that machine who ends up in a view, as by `tmux attach` alone, would have no prefix key there.
#[test]
fn nobody_else_stays_in_a_view() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vother", AGENT);
    t.open("lab:1");
    let view = t.there.ok(&["list-clients", "-F", "#{session_name}"]);
    let attach = format!("env -u TMUX tmux -S {} attach -t lab", t.there.sock());
    t.here.ok(&["new-window", "-d", "-t", "lab:5", &attach]);
    let clients = |want: &str| {
        t.there.wait(
            &["list-clients", "-F", "#{client_tty} #{session_name}"],
            |c| {
                let mut s: Vec<_> = c
                    .lines()
                    .filter_map(|l| l.split_once(' '))
                    .map(|l| l.1)
                    .collect();
                s.sort();
                s.join(" ") == want
            },
        )
    };
    let both = format!("{view} lab");
    let c = clients(&both);
    let theirs = c
        .lines()
        .find_map(|l| l.strip_suffix(" lab"))
        .expect("theirs");
    t.there
        .ok(&["switch-client", "-c", theirs, "-t", &format!("={view}:")]);
    clients(&both);
    // And one that comes from outside.
    let attach = format!("env -u TMUX tmux -S {} attach -t '={view}'", t.there.sock());
    t.here.ok(&["kill-window", "-t", "lab:5"]);
    clients(&view);
    t.here.ok(&["new-window", "-d", "-t", "lab:5", &attach]);
    clients(&both);
    t.sees("SECOND");
}

/// R1b's `close`: a view's session only (`_dnl_` and digits, whole), and its one client only; nothing of the person's, nothing where there is no
/// client or two. And two views never share a name: the second is refused, and the first is left as it was (a failed new-session once let the
/// agent's rename after it rename the other viewer's session, and that session's own hook end it).
#[test]
fn close_ends_a_views_one_client_and_nothing_else() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vclose", AGENT);
    let sock = t.there.sock();
    let attach = |at: &str, session: &str| {
        let line = format!("env -u TMUX tmux -S {sock} attach -t '={session}'");
        t.here.ok(&["new-window", "-d", "-t", at, &line]);
    };
    let clients = |session: &str| {
        let all = t.there.ok(&["list-clients", "-F", "#{session_name}"]);
        all.lines().filter(|l| *l == session).count()
    };
    // the person's session, with a client: no name but a view's is taken
    t.there.ok(&["new-session", "-d", "-s", "work", "exec cat"]);
    attach("lab:6", "work");
    t.there
        .wait(&["list-clients", "-F", "#{session_name}"], |c| {
            c.contains("work")
        });
    for bad in [
        "work",
        // tmux names a session by a number when nobody names it: a person's session
        "0",
        "12",
        "_dnl_",
        "_dnl_1x",
        "x_dnl_1",
        "_dnl_1;kill-server",
        "_dnl_-1",
        "_dnl_1 work",
    ] {
        let said = t.close(bad);
        assert!(
            said.contains("ERR bad_name") && said.contains("rc 2"),
            "{bad:?}: {said}"
        );
    }
    assert_eq!(clients("work"), 1);
    // two views given one number: the second is refused, the first stays as it was
    t.open_as("lab:1", "4242");
    t.sees("SECOND");
    let second = format!(
        "DANEEL_TMUX_SOCKET={sock} sh {} view {} {} '' 4242; echo rc $?; exec sleep 1000",
        t.agent.display(),
        t.server().trim(),
        t.pane("lab:1")
    );
    t.here.ok(&["new-window", "-d", "-t", "lab:9", &second]);
    t.here.wait(&["capture-pane", "-p", "-t", "lab:9"], |c| {
        c.contains("rc 2")
    });
    let refused = t.here.ok(&["capture-pane", "-p", "-t", "lab:9"]);
    assert!(
        refused.contains("ERR name_taken") && refused.contains("rc 23"),
        "{refused}"
    );
    t.there.ok(&["run-shell", "sleep 0.3"]);
    assert_eq!(clients("_dnl_4242"), 1);
    // still that client (audit: nothing tested it): its tty, its start, a tmux. Each of these leaves it; ps and date are stand-ins.
    let me = t.there.ok(&[
        "list-clients",
        "-t",
        "=_dnl_4242",
        "-F",
        "#{client_tty} #{client_created}",
    ]);
    let (tty, created) = me.trim().split_once(' ').expect("one client");
    let tty = tty.trim_start_matches("/dev/");
    let created: u64 = created.parse().expect("a time");
    for (ps, now) in [
        ("pts/99999 00:08 tmux: client".to_owned(), created + 8),
        (format!("{tty} 1-00:00:08 tmux: client"), created + 8),
        (format!("{tty} 00:08 bash"), created + 8),
        (format!("{tty} 00:08 tmux: client"), created + 60),
    ] {
        let said = t.close_seeing("_dnl_4242", &ps, now);
        assert!(
            said.contains("ERR not_that_client") && said.contains("rc 2"),
            "{ps:?}: {said}"
        );
        assert_eq!(clients("_dnl_4242"), 1, "{ps:?}");
    }
    // and close ends that one view's client: its session goes by its own hook. Leading zeros (08) are no octal numbers.
    let said = t.close_seeing(
        "_dnl_4242",
        &format!("{tty} 00:08 tmux: client"),
        created + 8,
    );
    assert!(
        said.contains("OK closed") && said.contains("rc 0"),
        "{said}"
    );
    t.no_view("close");
    // no such session, no client, two clients: nothing is killed, and it says which
    let said = t.close("_dnl_79");
    assert!(
        said.contains("ERR no_view") && said.contains("rc 2"),
        "{said}"
    );
    t.there
        .ok(&["new-session", "-d", "-s", "_dnl_77", "exec cat"]);
    let said = t.close("_dnl_77");
    assert!(
        said.contains("ERR no_client") && said.contains("rc 2"),
        "{said}"
    );
    t.there.ok(&["has-session", "-t", "=_dnl_77"]);
    t.there
        .ok(&["new-session", "-d", "-s", "_dnl_78", "exec cat"]);
    attach("lab:7", "_dnl_78");
    attach("lab:8", "_dnl_78");
    t.there
        .wait(&["list-clients", "-F", "#{session_name}"], |c| {
            c.lines().filter(|l| *l == "_dnl_78").count() == 2
        });
    let said = t.close("_dnl_78");
    assert!(
        said.contains("ERR clients") && said.contains("rc 2"),
        "{said}"
    );
    assert_eq!(clients("_dnl_78"), 2);
    // one client left, a person's (attached without ignore-size, as every view is): not that client
    t.here.ok(&["kill-window", "-t", "lab:8"]);
    t.there
        .wait(&["list-clients", "-F", "#{session_name}"], |c| {
            c.lines().filter(|l| *l == "_dnl_78").count() == 1
        });
    let said = t.close("_dnl_78");
    assert!(
        said.contains("ERR not_that_client") && said.contains("rc 2"),
        "{said}"
    );
    assert_eq!(clients("_dnl_78"), 1);
    assert_eq!(clients("work"), 1);
}

/// tmux-resurrect's own save of a lab server, as its key or continuum runs it, with the pane contents too, and Daneel's filter installed over
/// hooks of the user's at both places (post-save-layout, post-save-all): each copies what it is given and adds a line to `ran` (`layout`, `all`).
/// The save (the file `last` names), the pane contents' members, what the user's layout hook saw and `ran`. None without tmux-resurrect.
struct Saved {
    rows: String,
    contents: String,
    seen: String,
    ran: String,
}

fn resurrect_save(server: &Server, agent: &std::path::Path, user_hooks: bool) -> Option<Saved> {
    let Some(res) = std::env::var_os("DANEEL_RESURRECT") else {
        assert!(
            std::env::var_os("DANEEL_REQUIRE_TMUX").is_none(),
            "DANEEL_RESURRECT is not set (the flake's tools.tmux-resurrect)"
        );
        eprintln!("skipped: DANEEL_RESURRECT is not set");
        return None;
    };
    let dir = server.root().join("resurrect");
    let (seen, ran) = (server.root().join("seen"), server.root().join("ran"));
    let _ = std::fs::remove_file(&seen);
    server.ok(&[
        "set-option",
        "-g",
        "@resurrect-dir",
        dir.to_str().expect("UTF-8"),
    ]);
    server.ok(&["set-option", "-g", "@resurrect-capture-pane-contents", "on"]);
    if user_hooks {
        let layout = format!(
            "sh -c 'cp \"$0\" {}; echo layout >>{}'",
            seen.display(),
            ran.display()
        );
        let all = format!("echo all >>{}", ran.display());
        let restored = format!("echo restored >>{}", ran.display());
        server.ok(&[
            "set-option",
            "-g",
            "@resurrect-hook-post-restore-all",
            &restored,
        ]);
        server.ok(&[
            "set-option",
            "-g",
            "@resurrect-hook-post-save-layout",
            &layout,
        ]);
        server.ok(&["set-option", "-g", "@resurrect-hook-post-save-all", &all]);
    }
    server.ok(&[
        "run-shell",
        &format!("sh {} save-filter install", agent.display()),
    ]);
    // resurrect keeps a pane's contents only where it has history, its cursor below the first line, or two lines with text (save.sh
    // pane_has_any_content): the panes a test looks for print a line first (no key pressed, tests/guards.rs), and are waited for
    server.wait(
        &[
            "list-panes",
            "-a",
            "-F",
            "#{pane_start_command} #{cursor_y}",
        ],
        |c| c.lines().all(|l| !l.contains("\\n") || !l.ends_with(" 0")),
    );
    let save = format!(
        "bash {}/scripts/save.sh quiet",
        std::path::Path::new(&res).display()
    );
    server.ok(&["run-shell", &save]);
    let rows = std::fs::read_to_string(dir.join("last")).expect("a save");
    let list = format!(
        "gzip -d <{} | tar tf -",
        dir.join("pane_contents.tar.gz").display()
    );
    let contents = String::from_utf8_lossy(&server.sh(&list).stdout).into_owned();
    let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap_or_default();
    Some(Saved {
        rows,
        contents,
        seen: read(&seen),
        ran: read(&ran),
    })
}

/// R1b, "views are never saved as sessions": a view's session there (`_dnl_N`, a window of the user's linked into it) is in no save, nor its
/// pane contents, which a restore would make a session of its own; and the user's hooks at the same places still run, once each, the layout's
/// on the save without it (coordinator 04:20: Daneel's filter composes with a hook that is set, never replaces it).
#[test]
fn a_views_session_is_in_no_save() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vsave", AGENT);
    // a window of two lines, so that resurrect keeps its contents (and the view session's, the same pane, would be kept too)
    t.there.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:2",
        "printf 'THIRD\\nTWO LINES\\n'; exec cat",
    ]);
    t.open_as("lab:2", "4343");
    t.sees("TWO LINES");
    let Some(s) = resurrect_save(&t.there, &t.agent, true) else {
        return;
    };
    assert!(
        s.rows.lines().any(|l| l.starts_with("pane\tlab\t1\t")),
        "the user's own window is saved: {}",
        s.rows
    );
    assert!(
        !s.rows.contains("_dnl_") && !s.contents.contains("_dnl_"),
        "{}{}",
        s.rows,
        s.contents
    );
    assert!(s.contents.contains("pane-lab:2.0"), "{}", s.contents);
    assert_eq!(s.seen, s.rows, "the user's hook ran on the filtered save");
    assert_eq!(s.ran, "layout\nall\n");
    // installed again (a configuration read again): each hook of the user's runs once still. resurrect names a save by the second, and removes a
    // second one of that second that is the same as `last`, which then names nothing.
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a save of another second
    let Some(s) = resurrect_save(&t.there, &t.agent, false) else {
        return;
    };
    assert_eq!(s.seen, s.rows);
    assert_eq!(s.ran, "layout\nall\nlayout\nall\n");
    // a hook of the user's that says save-filter is theirs, kept (audit)
    let theirs = "sh -c 'echo mine' # save-filter";
    t.there
        .ok(&["set-option", "-g", "@resurrect-hook-post-save-all", theirs]);
    t.there.ok(&[
        "run-shell",
        &format!("sh {} save-filter install", t.agent.display()),
    ]);
    let hook = t
        .there
        .ok(&["show-options", "-gqv", "@resurrect-hook-post-save-all"]);
    assert!(hook.trim_end().ends_with(&format!("; {theirs}")), "{hook}");
}

/// The other side: a tab here that shows another machine's pane is in no save (restored, it would be a shell, not the view); a view's pane beside
/// a pane of here keeps its row as a shell with no program, so that the next pane keeps its number and its program (audit); no view's contents.
#[test]
fn a_view_tab_here_is_in_no_save() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vsavehere", AGENT);
    // started as Daneel starts a view, by its words (one string with blanks would be kept quoted in pane_start_command)
    let view = [
        "sh",
        "-c",
        "printf 'on host-b\\n'; exec cat",
        "daneel",
        "view",
        "host-b",
        "1-2",
        "3",
    ];
    t.here.ok(&[
        &["new-window", "-d", "-t", "lab:4", "-n", "alone"][..],
        &view,
    ]
    .concat());
    t.here.ok(&[
        &["new-window", "-d", "-t", "lab:5", "-n", "mixed"][..],
        &view,
    ]
    .concat());
    t.here.ok(&[
        "split-window",
        "-d",
        "-t",
        "lab:5",
        "printf 'here\\n'; exec cat",
    ]);
    let Some(s) = resurrect_save(&t.here, &t.agent, false) else {
        return;
    };
    let rows = |kind: &str, window: &str| -> Vec<Vec<String>> {
        let at = format!("{kind}\tlab\t{window}\t");
        s.rows
            .lines()
            .filter(|l| l.starts_with(&at))
            .map(|l| l.split('\t').map(str::to_owned).collect())
            .collect()
    };
    assert!(
        rows("window", "4").is_empty() && rows("pane", "4").is_empty(),
        "{}",
        s.rows
    );
    assert_eq!(rows("window", "5").len(), 1, "{}", s.rows);
    let panes = rows("pane", "5");
    // fields: 6 the pane's number, 7 its title, 10 its program, 11 its command line
    let view_row: Vec<&str> = [&panes[0][5], &panes[0][6], &panes[0][9], &panes[0][10]]
        .map(String::as_str)
        .to_vec();
    assert_eq!(view_row, ["0", "", "", ":"], "{}", s.rows);
    assert_eq!(
        (panes[1][5].as_str(), panes[1][9].as_str()),
        ("1", "cat"),
        "{}",
        s.rows
    );
    assert_eq!(rows("window", "0").len(), 1, "{}", s.rows);
    assert!(
        !s.contents.contains("pane-lab:4.") && !s.contents.contains("pane-lab:5.0"),
        "{}",
        s.contents
    );
    assert!(s.contents.contains("pane-lab:5.1"), "{}", s.contents);
}

/// The rows the lab cannot make: a view's session while it ends (`_dnl_N_`), a group that names one, the clients' sessions.
#[test]
fn the_save_filter_reads_every_kind_of_row() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vsaverows", AGENT);
    let file = t.there.root().join("save.txt");
    let rows = [
        "grouped_session\t_dnl_7\twork\t:\t:0",
        "grouped_session\tmine\twork\t:\t:0",
        "pane\t_dnl_7_\t0\t1\t:*\t0\tt\t:/\t1\tcat\t:cat",
        "pane\t__bootstrap\t0\t1\t:*\t0\tt\t:/\t1\tsh\t:",
        "pane\twork\t0\t1\t:*\t0\tt\t:/\t1\tvim\t:vim x",
        "pane\t_dnl_x\t0\t1\t:*\t0\tt\t:/\t1\tsh\t:",
        "pane\t_dnl_1_2\t0\t1\t:*\t0\tt\t:/\t1\tsh\t:",
        "window\t_dnl_7_\t0\t:w\t1\t:*\tlayout\t:",
        // a read-only view's sinks, and one while it ends (audit of Peek's client)
        "pane\t_dnl_7_24\t0\t1\t:*\t0\tt\t:/\t1\tcat\t:cat",
        "window\t_dnl_7_27_\t0\t:w\t1\t:*\tlayout\t:",
        // the typing client's sinks of Peek, 28 to 31 (they stayed: the filter knew 24 to 27)
        "pane\t_dnl_7_28\t0\t1\t:*\t0\tt\t:/\t1\tcat\t:cat",
        "window\t_dnl_7_31_\t0\t:w\t1\t:*\tlayout\t:",
        "window\twork\t0\t:w\t1\t:*\tlayout\t:",
        // no sink's: kept (audit: a looser rule than 24 to 31 would pass the rows above)
        "pane\t_dnl_7_23\t0\t1\t:*\t0\tt\t:/\t1\tsh\t:",
        "pane\t_dnl_7_32\t0\t1\t:*\t0\tt\t:/\t1\tsh\t:",
        "pane\t_dnl_7_3\t0\t1\t:*\t0\tt\t:/\t1\tsh\t:",
        "pane\t_dnl_7_310\t0\t1\t:*\t0\tt\t:/\t1\tsh\t:",
        "window\t_dnl_7_31__\t0\t:w\t1\t:*\tlayout\t:",
        "state\t_dnl_7\twork",
    ];
    std::fs::write(&file, rows.join("\n") + "\n").expect("write");
    let line = format!(
        "sh {} save-filter {}; echo rc $?",
        t.agent.display(),
        file.display()
    );
    t.there.ok(&["run-shell", &line]);
    let kept = std::fs::read_to_string(&file).expect("read");
    let want = [
        rows[1],
        rows[4],
        rows[5],
        rows[6],
        rows[12],
        rows[13],
        rows[14],
        rows[15],
        rows[16],
        rows[17],
        "state\t\twork",
    ];
    assert_eq!(kept, want.join("\n") + "\n");
    // the pane contents: the same sessions go, by the same rule (re-review: `__bootstrap` stayed, `_dnl_1_2` went)
    let names = [
        "_dnl_7",
        "_dnl_7_",
        "__bootstrap",
        "work",
        "_dnl_x",
        "_dnl_1_2",
        "_dnl_7_25",
        "_dnl_7_28",
        "_dnl_7_31",
    ];
    let made = names
        .map(|n| format!("echo x >\"$d/pane_contents/pane-{n}:0.0\""))
        .join("; ");
    let archive = t.there.root().join("contents.tar.gz");
    let a = archive.display();
    let o = t.there.sh(&format!(
        "d=$DANEEL_LAB_ROOT/contents; mkdir -p \"$d/pane_contents\"; {made}; tar cf - -C \"$d\" ./pane_contents/ | gzip >{a}"
    ));
    assert!(o.status.success(), "{o:?}");
    let line = format!("sh {} save-filter all {a}; echo rc $?", t.agent.display());
    t.there.ok(&["run-shell", &line]);
    let o = t.there.sh(&format!("gzip -d <{a} | tar tf - | sort"));
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "./pane_contents/\n./pane_contents/pane-_dnl_1_2:0.0\n./pane_contents/pane-_dnl_x:0.0\n./pane_contents/pane-work:0.0\n"
    );
    // a corrupt archive is left as it is
    std::fs::write(&archive, "not gzip").expect("write");
    t.there.ok(&["run-shell", &line]);
    assert_eq!(std::fs::read_to_string(&archive).expect("read"), "not gzip");
}

/// tmux-resurrect's own restore into a lab server, as its key or continuum at the server's start runs it, with the configuration a server
/// reads at its start (resurrect's folder, Daneel's hooks over a restore hook of the person's that writes to `ran` whether the view tab of
/// `lab:4` is there by then).
fn resurrect_restore(server: &Server, agent: &std::path::Path) {
    let res = std::env::var_os("DANEEL_RESURRECT").expect("DANEEL_RESURRECT");
    let dir = server.root().join("resurrect");
    server.ok(&[
        "set-option",
        "-g",
        "@resurrect-dir",
        dir.to_str().expect("UTF-8"),
    ]);
    let ran = server.root().join("ran");
    let theirs = format!(
        "sh -c 'if tmux list-panes -t =lab:4 -F \"#{{pane_start_command}}\" 2>/dev/null | grep -q \" view \"; then echo restored-after; else echo restored-before; fi >>{}'",
        ran.display()
    );
    server.ok(&[
        "set-option",
        "-g",
        "@resurrect-hook-post-restore-all",
        &theirs,
    ]);
    server.ok(&[
        "run-shell",
        &format!("sh {} save-filter install", agent.display()),
    ]);
    let restore = format!(
        "bash {}/scripts/restore.sh",
        std::path::Path::new(&res).display()
    );
    server.ok(&["run-shell", &restore]);
}

/// This machine's tmux started again: the server ends, and another starts on the same socket with the lab's environment, as at a login.
fn restart(server: &Server) {
    let sock = server.sock();
    let o = server.sh(&format!(
        "tmux -S {sock} kill-server; i=0; while tmux -S {sock} has-session 2>/dev/null; do i=$((i+1)); [ $i -lt 100 ] || exit 1; sleep 0.05; done; \
         tmux -S {sock} -f /dev/null new-session -d -s lab -x 80 -y 24 /bin/sh \\; set-option -g default-shell /bin/sh"
    )); // sleep: the old server's end, at most 5 s
    assert!(o.status.success(), "{o:?}");
}

/// A stand-in for daneel in a lab: started as a view tab's program, it prints its words and stays.
fn stand_in(server: &Server) -> String {
    let bin = server.root().join("bin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let program = bin.join("daneel");
    daneel_lab::write_program(
        &program,
        "#!/bin/sh\nprintf 'SHOWS %s RO=%s\\n' \"$*\" \"${DANEEL_VIEW_RO-}\"\nexec cat\n",
    );
    program.to_str().expect("UTF-8").to_owned()
}

/// The record of this server's view tabs: one a socket, by its cksum.
fn views_record(server: &Server) -> std::path::PathBuf {
    let o = std::process::Command::new("sh")
        .args(["-c", "printf %s \"$1\" | cksum", "sh", server.sock()])
        .output()
        .expect("cksum");
    let sum = String::from_utf8_lossy(&o.stdout);
    let sum = sum.split(' ').next().expect("a sum");
    server
        .root()
        .join(format!("home/.local/state/daneel/views.{sum}"))
}

fn server_id(server: &Server) -> String {
    server
        .ok(&["display-message", "-p", "#{pid}-#{start_time}"])
        .trim()
        .to_owned()
}

fn shows(server: &Server, at: &str, what: &str) {
    server.wait(&["capture-pane", "-p", "-t", at], |s| s.contains(what));
}

fn view_count(server: &Server) -> usize {
    let all = server.ok(&["list-panes", "-a", "-F", "#{pane_start_command}"]);
    all.lines().filter(|l| l.contains(" view host-b ")).count()
}

/// R1b restore (r1b-2a, coordinator 04:20): the tabs here that show another machine are in no save, so a restore of this machine's tmux brings
/// back the person's sessions without them; Daneel's record of them, written at each save, brings them back where they were after this tmux
/// started again: a tab of its own as a tab (two view panes of one window in one), a view's pane beside a pane of here in its place (the
/// window a view again: @daneel_host, @daneel_target), a session of view tabs only. A restore by hand in the server that runs changes nothing
/// (audit: the view closed since came back, and a shell split in a view's place was killed). The person's restore hook runs after.
#[test]
fn a_view_tab_comes_back_after_a_restart() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vrestore", AGENT);
    let daneel = stand_in(&t.here);
    let view = |at: &[&str], server: &str, pane: &str| {
        t.here
            .ok(&[at, &[daneel.as_str(), "view", "host-b", server, pane]].concat());
    };
    view(&["new-window", "-d", "-t", "lab:4"], "1-2", "3");
    t.here
        .ok(&["set-option", "-w", "-t", "lab:4", "@daneel_host", "host-b"]);
    t.here.ok(&[
        "set-option",
        "-w",
        "-t",
        "lab:4",
        "@daneel_target",
        "host-b/1-2/3",
    ]);
    // the keys it is found again by (r1b-2b), as the view tab keeps them
    t.here.ok(&[
        "set-option",
        "-p",
        "-t",
        "lab:4.0",
        "@daneel_view_agent",
        "id-1",
    ]);
    t.here.ok(&[
        "set-option",
        "-p",
        "-t",
        "lab:4.0",
        "@daneel_view_where",
        "main:x'$(x) #{pid}",
    ]);
    // View only (its pane's option) is kept, and comes back in the pane's own environment (re-audit: it came back a view to type into)
    t.here
        .ok(&["set-option", "-p", "-t", "lab:4.0", "@daneel_view_ro", "1"]);
    view(&["new-window", "-d", "-t", "lab:5"], "4-5", "6");
    t.here.ok(&[
        "split-window",
        "-d",
        "-t",
        "lab:5",
        "printf 'here\\n'; exec cat",
    ]);
    view(&["new-window", "-d", "-t", "lab:6"], "7-7", "7");
    view(&["split-window", "-d", "-t", "lab:6"], "8-8", "8");
    view(&["new-session", "-d", "-s", "views"], "9-9", "9");
    // at a number that is not the base-index, which a session made again begins with
    t.here
        .ok(&["move-window", "-s", "views:0", "-t", "views:2"]);
    // a view beside the person's first pane, whose place a pane of theirs will take before the restore (re-review)
    view(&["split-window", "-d", "-t", "lab:0"], "3-3", "3");
    // one View only by the second way too (a place taken: a tab of its own at the end)
    t.here
        .ok(&["set-option", "-p", "-t", "lab:0.1", "@daneel_view_ro", "1"]);
    let Some(_) = resurrect_save(&t.here, &t.agent, true) else {
        return;
    };
    let was = server_id(&t.here);
    let record = std::fs::read_to_string(views_record(&t.here)).expect("the record");
    let d = &daneel;
    assert_eq!(
        record,
        format!(
            "#\t{was}\nlab\t0\t1\t0\t{d}\thost-b\t3-3\t3\t-\t-\t1\nlab\t4\t0\t1\t{d}\thost-b\t1-2\t3\tid-1\tmain:x'$(x) #{{pid}}\t1\n\
             lab\t5\t0\t0\t{d}\thost-b\t4-5\t6\t-\t-\t0\nlab\t6\t0\t1\t{d}\thost-b\t7-7\t7\t-\t-\t0\n\
             lab\t6\t1\t1\t{d}\thost-b\t8-8\t8\t-\t-\t0\nviews\t2\t0\t1\t{d}\thost-b\t9-9\t9\t-\t-\t0\n"
        )
    );
    // by hand in this server: the view closed since stays closed, and the shell put in a view's place stays a shell
    t.here.ok(&["kill-window", "-t", "lab:4"]);
    t.here.ok(&["kill-pane", "-t", "lab:5.0"]);
    t.here.ok(&["split-window", "-d", "-b", "-t", "lab:5"]);
    resurrect_restore(&t.here, &t.agent);
    assert_eq!(view_count(&t.here), 4);
    let windows = t
        .here
        .ok(&["list-windows", "-t", "=lab", "-F", "#{window_index}"]);
    assert!(!windows.lines().any(|l| l == "4"), "{windows}");
    // this machine's tmux starts again, the person opens a pane of their own where a view was, and restores by hand: resurrect brings back the
    // sessions, Daneel the views, and the person's pane stays theirs (a view in its place goes to a tab of its own)
    restart(&t.here);
    // Daneel's hooks (nix/tmux/pane.nix) decide a tab's header as the tab is linked and as its layout changes, by `titled` (copied here: a
    // view tab's, or two panes not zoomed): a view tab has one once its host is set
    let titled = "#{?#{@daneel_host},top,#{?#{&&:#{e|>:#{n:#{P:#{?pane_floating_flag,,x}}},1},#{!:#{window_zoomed_flag}}},top,off}}";
    for hook in ["window-linked[12]", "window-layout-changed[12]"] {
        let set = format!("set -wF pane-border-status \"{titled}\"");
        t.here.ok(&["set-hook", "-g", hook, &set]);
    }
    t.here.ok(&["split-window", "-d", "-t", "lab:0"]);
    resurrect_restore(&t.here, &t.agent);
    // each view tab the restore made has its header: its host was there when the hook ran (release checks of R1b F4 and the Panel: none had one)
    let tabs = t.here.ok(&[
        "list-windows",
        "-a",
        "-F",
        "#{@daneel_host}|#{pane-border-status}|#{session_name}:#{window_index}",
    ]);
    let views: Vec<&str> = tabs.lines().filter(|l| !l.starts_with('|')).collect();
    assert!(!views.is_empty(), "{tabs}");
    assert!(views.iter().all(|v| v.contains("|top|")), "{tabs}");
    assert_eq!(
        t.here
            .ok(&[
                "display-message",
                "-p",
                "-t",
                "lab:0.1",
                "#{pane_start_command}|#{pane_current_command}"
            ])
            .trim(),
        "|sh"
    );
    shows(&t.here, "lab:4.0", "SHOWS view host-b 1-2 3 RO=1");
    shows(&t.here, "lab:5.0", "SHOWS view host-b 4-5 6 RO=0");
    shows(&t.here, "lab:6.0", "SHOWS view host-b 7-7 7 RO=0");
    shows(&t.here, "lab:6.1", "SHOWS view host-b 8-8 8 RO=0");
    shows(&t.here, "views:2.0", "SHOWS view host-b 9-9 9 RO=0");
    shows(&t.here, "lab:7.0", "SHOWS view host-b 3-3 3 RO=1");
    let options = |w: &str| {
        let f = "#{@daneel_host} #{@daneel_target} #{window_panes}";
        t.here
            .ok(&["display-message", "-p", "-t", w, f])
            .trim()
            .to_owned()
    };
    assert_eq!(options("lab:4"), "host-b host-b/1-2/3 1");
    let keys = t.here.ok(&[
        "display-message",
        "-p",
        "-t",
        "lab:4.0",
        "#{@daneel_view_agent}|#{@daneel_view_where}",
    ]);
    assert_eq!(
        keys.trim(),
        "id-1|main:x'$(x) #{pid}",
        "the keys come back on the pane, as words (no format of theirs expanded)"
    );
    assert_eq!(options("lab:5"), "host-b host-b/4-5/6 2");
    assert_eq!(options("lab:6"), "host-b host-b/7-7/7 2");
    let ran = std::fs::read_to_string(t.here.root().join("ran")).expect("ran");
    assert!(ran.ends_with("restored-after\n"), "{ran}");
    // again in this server: nothing twice, and a view closed after the restore stays closed (once a server)
    t.here.ok(&["kill-window", "-t", "lab:4"]);
    resurrect_restore(&t.here, &t.agent);
    assert_eq!(view_count(&t.here), 5);
}

/// A view beside a pane of here comes back in its own place whatever the server's default-command: resurrect makes the pane at the view's
/// place with none of its own, so tmux takes default-command as its start command and prints it as tmux escapes an argument (measured on
/// 3.8a: `"/bin/sh -l"` with its quotes, `\` `"` and a `$` before a name escaped inside them), never equal to the option's text where
/// it has a blank. The pane then stayed an empty shell and the view went to a tab of its own, one more at each restart. Red with the
/// option's text compared alone, and with every $ escaped.
#[test]
fn a_view_beside_a_pane_of_here_comes_back_in_its_place_whatever_the_default_command() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vdefault", AGENT);
    let daneel = stand_in(&t.here);
    t.here.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:5",
        &daneel,
        "view",
        "host-b",
        "4-5",
        "6",
    ]);
    t.here
        .ok(&["set-option", "-w", "-t", "lab:5", "@daneel_host", "host-b"]);
    t.here.ok(&[
        "set-option",
        "-w",
        "-t",
        "lab:5",
        "@daneel_target",
        "host-b/4-5/6",
    ]);
    t.here.ok(&[
        "split-window",
        "-d",
        "-t",
        "lab:5",
        "printf 'here\\n'; exec cat",
    ]);
    let Some(_) = resurrect_save(&t.here, &t.agent, true) else {
        return;
    };
    // tmux's quotes; its \" \${ and \\ in them, and a $0 as it is (agent tmux_word); none; no default-command
    for default in [
        "/bin/sh -l",
        "/bin/sh -c \"exec /bin/sh\" $0 ${HOME}x\\y",
        "/bin/sh",
        "",
    ] {
        restart(&t.here);
        t.here.ok(&["set-option", "-g", "default-command", default]);
        resurrect_restore(&t.here, &t.agent);
        let windows = t.here.ok(&[
            "list-windows",
            "-a",
            "-F",
            "#{session_name}:#{window_index} #{window_panes} #{@daneel_host}",
        ]);
        assert_eq!(view_count(&t.here), 1, "{default:?}: {windows}");
        assert!(
            windows.lines().any(|l| l == "lab:5 2 host-b"),
            "{default:?}: the view in its window, beside the pane of here: {windows}"
        );
        assert_eq!(
            windows.lines().count(),
            2,
            "{default:?}: no tab of its own: {windows}"
        );
        shows(&t.here, "lab:5.0", "SHOWS view host-b 4-5 6 RO=0");
    }
}

/// A view tab comes back in a session whose name has a blank or a letter past ASCII, as tmux allows: the restore refused such a name, and the
/// tab, out of resurrect's save, was in neither (lost). One in `work` beside them, as before.
#[test]
fn a_view_tab_comes_back_in_a_session_named_with_a_blank_or_an_accent() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vnames", AGENT);
    let daneel = stand_in(&t.here);
    let names = ["my work", "café", "work"];
    for (i, s) in names.iter().enumerate() {
        let pane = (i + 3).to_string();
        // -u: a client not in UTF-8 gives tmux `caf_` for `café` (measured in the gate's sandbox, which has no UTF-8 locale)
        t.here.ok(&[
            "-u",
            "new-session",
            "-d",
            "-s",
            s,
            &daneel,
            "view",
            "host-b",
            "1-1",
            &pane,
        ]);
        let w = format!("={s}:");
        t.here
            .ok(&["-u", "set-option", "-w", "-t", &w, "@daneel_host", "host-b"]);
        let target = format!("host-b/1-1/{pane}");
        t.here.ok(&[
            "-u",
            "set-option",
            "-w",
            "-t",
            &w,
            "@daneel_target",
            &target,
        ]);
    }
    let Some(_) = resurrect_save(&t.here, &t.agent, true) else {
        return;
    };
    restart(&t.here);
    resurrect_restore(&t.here, &t.agent);
    let views = t.here.ok(&[
        "-u",
        "list-panes",
        "-a",
        "-F",
        "#{session_name}|#{@daneel_host}|#{pane_start_command}",
    ]);
    for (i, s) in names.iter().enumerate() {
        let want = format!("{s}|host-b|{daneel} view host-b 1-1 {}", i + 3);
        assert!(views.lines().any(|l| l == want), "{s}: {views}");
    }
}

/// A record line is taken only whole and in its form: what it says never reaches a tmux format or a shell, nor makes a tab of what is not a
/// view, nor goes over a pane of the person's. A save with no view tab leaves a record without views, so that an older one brings back nothing.
#[test]
fn a_record_line_that_is_not_one_is_skipped() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vrecord", AGENT);
    let daneel = stand_in(&t.here);
    // a view's session of a machine that views this one (its window linked into it): in no save, and in no record
    t.here.ok(&[
        "new-session",
        "-d",
        "-s",
        "_dnl_5",
        &daneel,
        "view",
        "host-b",
        "2-2",
        "2",
    ]);
    let Some(_) = resurrect_save(&t.here, &t.agent, false) else {
        return;
    };
    let record = views_record(&t.here);
    let now = server_id(&t.here);
    assert_eq!(
        std::fs::read_to_string(&record).expect("the record"),
        format!("#\t{now}\n")
    );
    // a program that is there and runs, but whose name could end a quote
    let quoted = format!("{daneel}'");
    std::fs::copy(&daneel, &quoted).expect("copy");
    let other = t.here.root().join("bin/other");
    std::fs::copy(&daneel, &other).expect("copy");
    let other = other.display();
    let canary = t.here.root().join("canary");
    let c = canary.display();
    let lines = [
        // as if from a server before this one
        "#\t1-1".to_owned(),
        format!("lab\t7\t0\t1\t{daneel}\t#(touch {c})\t1-2\t3"),
        format!("lab\t7\t0\t1\t{quoted}\thost-b\t1-2\t3"),
        // a host name begins with a letter or a digit, and is made of those and dashes only (each of the two checks alone)
        format!("lab\t7\t0\t1\t{daneel}\t-host\t1-2\t3"),
        format!("lab\t7\t0\t1\t{daneel}\th_st\t1-2\t3"),
        format!("lab\tx\t0\t1\t{daneel}\thost-b\t1-2\t3"),
        "lab\t7\t0\t1\trelative/daneel\thost-b\t1-2\t3".to_owned(),
        format!("lab\t7\t0\t1\t{other}\thost-b\t1-2\t3"),
        format!("lab\t7\t0\t1\t{daneel}\thost-b\t1-2\t3\t-\t-\textra"),
        // View only is 0 or 1, and nothing after it
        format!("lab\t7\t0\t1\t{daneel}\thost-b\t1-2\t3\t-\t-\t1\textra"),
        format!("lab\t7\t0\t1\t{daneel}\thost-b\t1-2\t3\t-\t-\t2"),
        // keys: an agent's id may begin with a dash (the wire's); one holding a blank, or a place without its colon, is dropped and the view
        // kept (audit); a place ending in `;` comes back whole (tmux ends a command at a last `;`)
        format!("lab\t20\t0\t1\t{daneel}\thost-b\t20-20\t20\t-x\t-"),
        format!("lab\t21\t0\t1\t{daneel}\thost-b\t21-21\t21\ta b\tmain:w"),
        format!("lab\t22\t0\t1\t{daneel}\thost-b\t22-22\t22\tid-2\tnocolon"),
        format!("lab\t23\t0\t1\t{daneel}\thost-b\t23-23\t23\t-\tmain:build;"),
        format!("l#b\t7\t0\t1\t{daneel}\thost-b\t1-2\t3"),
        // a view's own session, a sink of Peek's typing client that a record of before kept: a tab there would run unseen (audit)
        format!("_dnl_7_28\t1\t1\t1\t{daneel}\thost-b\t1-2\t3"),
        format!("lab\t7\t0\t2\t{daneel}\thost-b\t1-2\t3"),
        // said of the person's own first pane, which is no shell resurrect left there: a tab of its own at the end instead
        format!("lab\t0\t0\t0\t{daneel}\thost-b\t4-4\t4"),
        format!("lab\t8\t0\t1\t{daneel}\thost-b\t7-8\t9"),
        // a program that is gone (a store path after a collection): daneel on PATH
        "lab\t11\t0\t1\t/nonexistent/daneel\thost-b\t5-5\t5".to_owned(),
        // gone and not in its form: not taken for daneel on PATH
        "lab\t13\t0\t1\t/nonexistent/daneel'x\thost-b\t6-6\t6".to_owned(),
    ];
    std::fs::write(&record, lines.join("\n") + "\n").expect("write");
    t.here.ok(&[
        "run-shell",
        &format!(
            "PATH={}:$PATH sh {} save-filter restored",
            t.here.root().join("bin").display(),
            t.agent.display()
        ),
    ]);
    shows(&t.here, "lab:8.0", "SHOWS view host-b 7-8 9");
    // after the others: the end is after lab:23, made in the first pass
    shows(&t.here, "lab:24.0", "SHOWS view host-b 4-4 4");
    let keys = |at: &str| {
        let f = "#{@daneel_view_agent}|#{@daneel_view_where}";
        t.here
            .ok(&["display-message", "-p", "-t", at, f])
            .trim()
            .to_owned()
    };
    assert_eq!(keys("lab:20.0"), "-x|");
    assert_eq!(keys("lab:21.0"), "|main:w");
    assert_eq!(keys("lab:22.0"), "id-2|");
    assert_eq!(keys("lab:23.0"), "|main:build;");
    shows(&t.here, "lab:11.0", "SHOWS view host-b 5-5 5");
    assert_eq!(view_count(&t.here), 8, "with the one of _dnl_5");
    assert!(
        !t.here
            .tmux(&["has-session", "-t", "=_dnl_7_28"])
            .status
            .success()
    );
    assert!(!canary.exists());
    assert!(
        !t.here
            .ok(&[
                "display-message",
                "-p",
                "-t",
                "lab:0.0",
                "#{pane_start_command}"
            ])
            .contains("view")
    );
    // a record of this very server: nothing (a restore by hand)
    std::fs::write(
        &record,
        format!("#\t{now}\nlab\t10\t0\t1\t{daneel}\thost-b\t1-1\t1\n"),
    )
    .expect("write");
    t.here.ok(&["set-option", "-gu", "@daneel_views_restored"]);
    let before = view_count(&t.here);
    t.here.ok(&[
        "run-shell",
        &format!(
            "PATH={}:$PATH sh {} save-filter restored",
            t.here.root().join("bin").display(),
            t.agent.display()
        ),
    ]);
    assert_eq!(view_count(&t.here), before);
}

/// An agent killed outright (SIGKILL, OOM) never ends its view: the view, its sinks and its two tables stayed, unattached, after its client went by a
/// key (measured on 3.8a; by a hangup the same), and the next view left them. The next view's agent ends them: each holds its agent's pid.
#[test]
fn what_an_agent_killed_outright_left_goes_with_the_next_view() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vkill", AGENT);
    let line = format!(
        "DANEEL_TMUX_SOCKET={} sh {} peek {} {}; echo rc $?; exec sleep 1000",
        t.there.sock(),
        t.agent.display(),
        t.server().trim(),
        t.pane("lab:1")
    );
    let ours = || {
        t.there
            .ok(&["list-sessions", "-F", "#{session_name}"])
            .lines()
            .filter(|s| s.starts_with("_dnl_"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let tables = || {
        t.there
            .ok(&["list-keys", "-a"])
            .lines()
            .filter(|l| l.contains("_dnl_"))
            .count()
    };
    t.open_line(&line);
    t.sees("SECOND");
    let client = t.there.ok(&["list-clients", "-F", "#{client_pid}"]);
    let ps = std::process::Command::new("ps")
        .args(["-o", "ppid=", "-p", client.trim()])
        .output()
        .expect("ps");
    let agent = String::from_utf8(ps.stdout).expect("UTF-8");
    let killed = std::process::Command::new("kill")
        .args(["-KILL", agent.trim()])
        .status()
        .expect("kill");
    assert!(killed.success());
    t.sees("rc 137");
    // its client goes by its key, killed by the sink, and nothing ends the rest
    t.here.press_when("lab:0", "SECOND", &["q"]);
    t.there.wait(&["list-clients"], |c| c.trim().is_empty());
    let left = ours();
    assert_eq!(left.len(), 4, "a view and three sinks: {left:?}");
    assert!(tables() > 0);
    // ones whose agent lives stay, unattached as they are: this test's pid, and pid 1, another user's where this is no root (kill -0 refuses it);
    // a sink whose view went already, of an agent gone, goes, and its view's table with it (audit). Names no agent makes (audit: a pid's prefix).
    let me = std::process::id().to_string();
    let mut gone = std::process::Command::new("true").spawn().expect("true");
    let dead = gone.id().to_string();
    gone.wait().expect("wait");
    for (name, pid) in [
        ("_dnl_live", me.as_str()),
        ("_dnl_root", "1"),
        ("_dnl_orphan_25", &dead),
    ] {
        t.there
            .ok(&["new-session", "-d", "-s", name, "exec sleep 1000"]);
        let at = format!("={name}:");
        t.there.ok(&["set-option", "-t", &at, "@dnl_agent", pid]);
    }
    // as the agent makes a sink: its renaming ends it
    t.there.ok(&[
        "set-hook",
        "-t",
        "=_dnl_orphan_25:",
        "session-renamed",
        "kill-session -t '=_dnl_orphan_25_'",
    ]);
    t.there
        .ok(&["bind-key", "-T", "_dnl_orphan_keys", "x", "refresh-client"]);
    // the next view
    t.open_line(&line);
    t.sees("SECOND");
    daneel_lab::until(
        "the first view's leftovers gone",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
        || {
            let now = ours();
            let was = |n: &String| left.iter().any(|s| *n == *s || *n == format!("{s}_"));
            if now.iter().any(|n| was(n) || n.starts_with("_dnl_orphan")) {
                Err(format!("{now:?}"))
            } else {
                Ok(())
            }
        },
    );
    let now = ours();
    assert_eq!(
        now.len(),
        6,
        "the new view, its sinks and the two living ones: {now:?}"
    );
    for kept in ["_dnl_live", "_dnl_root"] {
        assert!(now.iter().any(|s| s == kept), "{kept}: {now:?}");
        t.there.ok(&["kill-session", "-t", &format!("={kept}")]);
    }
    t.here.press_when("lab:0", "SECOND", &["q"]);
    t.sees("rc 25");
    t.no_view("rc 25");
    assert_eq!(tables(), 0, "no table of either view");
}

/// A tab's group (the bar's @daneel_group) comes back with resurrect's restore after the server starts again, a view tab's too, once; one set
/// since by the person is theirs; a group of `#`, `%` or a control character (set in tmux by hand) is not recorded.
#[test]
fn a_tabs_group_comes_back_after_a_restart() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("grestore", AGENT);
    let daneel = stand_in(&t.here);
    t.here.ok(&["new-window", "-d", "-t", "lab:1", "/bin/sh"]);
    t.here.ok(&["new-window", "-d", "-t", "lab:2", "/bin/sh"]);
    t.here.ok(&["new-window", "-d", "-t", "lab:3", "/bin/sh"]);
    t.here.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:4",
        &daneel,
        "view",
        "host-b",
        "1-2",
        "3",
    ]);
    t.here
        .ok(&["set-option", "-w", "-t", "lab:4", "@daneel_host", "host-b"]);
    t.here.ok(&[
        "set-option",
        "-w",
        "-t",
        "lab:4",
        "@daneel_target",
        "host-b/1-2/3",
    ]);
    let set = |w: &str, g: &str| {
        t.here
            .ok(&["set-option", "-w", "-t", w, "@daneel_group", g])
    };
    set("lab:1", "api $(touch planted)");
    set("lab:2", "web");
    set("lab:3", "a#{pid}");
    set("lab:4", "web");
    // a group the layout took from the view's session there (bar_layout TAKEN, the tab's group equal to it) is that machine's, not
    // recorded while the view is there (re-audit M2: it came back after a restart as a person's); lab:4's web is the person's over another
    // name taken, and lab:8, a tab whose view has ended (a tab of here), keeps what it has
    let taken = |w: &str, g: &str| {
        t.here
            .ok(&["set-option", "-w", "-t", w, "@daneel_gtaken", g])
    };
    taken("lab:4", "ops");
    t.here.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:7",
        &daneel,
        "view",
        "host-b",
        "1-2",
        "4",
    ]);
    t.here
        .ok(&["set-option", "-w", "-t", "lab:7", "@daneel_host", "host-b"]);
    t.here.ok(&[
        "set-option",
        "-w",
        "-t",
        "lab:7",
        "@daneel_target",
        "host-b/1-2/4",
    ]);
    set("lab:7", "ops");
    taken("lab:7", "ops");
    t.here.ok(&["new-window", "-d", "-t", "lab:8", "/bin/sh"]);
    t.here
        .ok(&["set-option", "-w", "-t", "lab:8", "@daneel_host", "host-b"]);
    set("lab:8", "ended");
    taken("lab:8", "ended");
    // the conversations a tab's panes hold go with its group: each once, a Claude and an OpenCode one, an id the wire would refuse left out
    t.here.ok(&["split-window", "-d", "-t", "lab:2", "/bin/sh"]);
    let conv = |p: &str, o: &str, v: &str| t.here.ok(&["set-option", "-p", "-t", p, o, v]);
    conv("lab:2.0", "@claude_session", "c-one");
    conv("lab:2.1", "@claude_session", "c-one");
    conv("lab:2.1", "@opencode_session", "o_two");
    conv("lab:1", "@claude_session", "bad $(touch planted2)");
    conv("lab:1", "@opencode_session", "o-1");
    // refused as the wire refuses them: a leading dash or underscore (read as an option), 65 characters; 64 kept; a tab with none of its
    // conversations kept has three fields, as a reader of before takes it
    t.here.ok(&["new-window", "-d", "-t", "lab:6", "/bin/sh"]);
    set("lab:6", "lead");
    conv("lab:6", "@claude_session", "-rf");
    conv("lab:6", "@opencode_session", "_lead");
    conv("lab:4", "@claude_session", &"x".repeat(65));
    conv("lab:4", "@opencode_session", &"x".repeat(64));
    // at most 16 a tab: 20 panes, each its own conversation, keep the first 16
    t.here.ok(&["new-window", "-d", "-t", "lab:5", "/bin/sh"]);
    set("lab:5", "many");
    for _ in 1..20 {
        t.here.ok(&["split-window", "-d", "-t", "lab:5", "/bin/sh"]);
        t.here.ok(&["select-layout", "-t", "lab:5", "tiled"]);
    }
    let panes = t
        .here
        .ok(&["list-panes", "-t", "lab:5", "-F", "#{pane_id}"]);
    for (i, p) in panes.lines().enumerate() {
        conv(p, "@claude_session", &format!("id{i}"));
    }
    let Some(_) = resurrect_save(&t.here, &t.agent, true) else {
        return;
    };
    let was = server_id(&t.here);
    let record = views_record(&t.here).with_file_name(
        views_record(&t.here)
            .file_name()
            .and_then(|n| n.to_str())
            .expect("a name")
            .replacen("views.", "groups.", 1),
    );
    assert_eq!(
        std::fs::read_to_string(&record).expect("the groups' record"),
        format!(
            "#\t{was}\nlab\t1\tapi $(touch planted)\to:o-1\nlab\t2\tweb\tc:c-one,o:o_two\nlab\t4\tweb\to:{}\nlab\t5\tmany\t{}\nlab\t6\tlead\nlab\t8\tended\n",
            "x".repeat(64),
            (0..16)
                .map(|i| format!("c:id{i}"))
                .collect::<Vec<_>>()
                .join(",")
        )
    );
    restart(&t.here);
    // the person's own, set before the restore: kept
    t.here.ok(&["new-window", "-d", "-t", "lab:2", "/bin/sh"]);
    set("lab:2", "mine");
    resurrect_restore(&t.here, &t.agent);
    let group = |w: &str| {
        t.here
            .ok(&["show-options", "-wqv", "-t", w, "@daneel_group"])
            .trim()
            .to_owned()
    };
    t.here.wait(
        &["list-windows", "-t", "=lab", "-F", "#{window_index}"],
        |l| l.lines().any(|w| w == "4"),
    );
    assert_eq!(group("lab:1"), "api $(touch planted)");
    assert_eq!(group("lab:2"), "mine");
    assert_eq!(group("lab:3"), "");
    assert_eq!(group("lab:4"), "web");
    assert!(!t.here.root().join("planted").exists() && !std::path::Path::new("planted").exists());
    assert!(!t.here.root().join("planted2").exists() && !std::path::Path::new("planted2").exists());
    // once: a second restore in the same server sets nothing again
    set("lab:1", "");
    t.here
        .ok(&["set-option", "-wu", "-t", "lab:1", "@daneel_group"]);
    resurrect_restore(&t.here, &t.agent);
    assert_eq!(group("lab:1"), "");
}

/// The groups' record as the restore reads it, written by hand so that its own checks are reached (the save's format stops them first): a line
/// is taken only whole, a group of `#` or `%` is left out, a missing index sets nothing (tmux's target would fall back to a window's name, audit),
/// a final `;` comes back whole, and a record of this same server, or a second restore, sets nothing.
#[test]
fn a_hand_written_groups_record_is_taken_only_whole() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("ghand", AGENT);
    for (w, name) in [
        ("lab:1", "one"),
        ("lab:2", "two"),
        ("lab:3", "three"),
        ("lab:7", "4x"),
    ] {
        t.here
            .ok(&["new-window", "-d", "-t", w, "-n", name, "/bin/sh"]);
    }
    let path = {
        let v = views_record(&t.here);
        let n = v
            .file_name()
            .and_then(|n| n.to_str())
            .expect("a name")
            .replacen("views.", "groups.", 1);
        v.with_file_name(n)
    };
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("mkdir");
    let group = |w: &str| {
        t.here
            .ok(&["show-options", "-wqv", "-t", w, "@daneel_group"])
            .trim()
            .to_owned()
    };
    let restored = || {
        t.here.ok(&["set-option", "-gu", "@daneel_groups_restored"]);
        t.here.ok(&[
            "run-shell",
            &format!("sh {} save-filter restored", t.agent.display()),
        ]);
    };
    std::fs::write(
        &path,
        "#\t0-0\nlab\t1\tweb;\nlab\t4\tghost\nlab\t2\ta#b\nlab\t3\ta%b\nlab\t3\textra\tfield\tmore\nlab\tx\tbad\nnone\t1\tlost\nlab\t7\tfour\tc:abc,o:def\n",
    )
    .expect("record");
    restored();
    assert_eq!(group("lab:1"), "web;");
    // no index 4: nothing, not the window named 4x; the line of four fields (its conversations) sets lab:7 by its index
    assert_eq!(group("lab:7"), "four");
    assert_eq!(group("lab:2"), "");
    assert_eq!(group("lab:3"), "");
    // a second restore in the same server, after the first: nothing (the mark is set only by a restore that ran)
    std::fs::write(&path, "#\t0-0\nlab\t3\tagain\n").expect("record");
    t.here.ok(&[
        "run-shell",
        &format!("sh {} save-filter restored", t.agent.display()),
    ]);
    assert_eq!(group("lab:3"), "");
    // a record of this very server: nothing
    let now = t
        .here
        .ok(&["display-message", "-p", "#{pid}-#{start_time}"]);
    std::fs::write(&path, format!("#\t{}\nlab\t2\tnow\n", now.trim())).expect("record");
    restored();
    assert_eq!(group("lab:2"), "");
    // the person's own windows (a pane from before the restore's start mark) get nothing; resurrect's do; a group named 0 is one
    let mark = t
        .here
        .ok(&["display-message", "-p", "-t", "lab:2", "#{pane_id}"]);
    t.here.ok(&[
        "set-option",
        "-g",
        "@daneel_restore_from",
        mark.trim().trim_start_matches('%'),
    ]);
    t.here
        .ok(&["set-option", "-w", "-t", "lab:7", "@daneel_group", "0"]);
    std::fs::write(&path, "#\t0-0\nlab\t2\tmine\nlab\t3\tours\nlab\t7\tother\n").expect("record");
    restored();
    assert_eq!(group("lab:2"), "");
    assert_eq!(group("lab:3"), "ours");
    assert_eq!(group("lab:7"), "0");
}

/// The groups' place for the test's own server, as the agent names it (views.SUM's sister).
fn groups_record(server: &Server) -> std::path::PathBuf {
    let v = views_record(server);
    let n = v
        .file_name()
        .and_then(|n| n.to_str())
        .expect("a name")
        .replacen("views.", "groups.", 1);
    v.with_file_name(n)
}

/// A view tab of host-b at `w`, as the restore of views brings it back (its program, @daneel_host, @daneel_target).
fn view_tab(t: &Two, daneel: &str, w: &str, pane: &str) {
    t.here.ok(&[
        "new-window",
        "-d",
        "-t",
        w,
        daneel,
        "view",
        "host-b",
        "1-2",
        pane,
    ]);
    t.here
        .ok(&["set-option", "-w", "-t", w, "@daneel_host", "host-b"]);
    let target = format!("host-b/1-2/{pane}");
    t.here
        .ok(&["set-option", "-w", "-t", w, "@daneel_target", &target]);
}

/// After a restart the restore of the groups and the layout's take of a view tab's group (bar_layout TAKEN) meet in either order (audit of the
/// upgrade to 2264c275, finding 1): a group the layout took first is none to the restore, which puts the person's recorded group over it and
/// takes the mark away in the same command list; and the person's recorded none (`-`, finding 2) comes back as the mark `-`, over a group
/// taken too, on a view tab only. A group a person set since the restart stands.
#[test]
fn the_restore_puts_the_persons_word_over_a_take() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("gtake", AGENT);
    let daneel = stand_in(&t.here);
    view_tab(&t, &daneel, "lab:1", "3");
    view_tab(&t, &daneel, "lab:2", "4");
    t.here.ok(&["new-window", "-d", "-t", "lab:3", "/bin/sh"]);
    view_tab(&t, &daneel, "lab:5", "5");
    view_tab(&t, &daneel, "lab:6", "6");
    let opt = |w: &str, o: &str, v: &str| t.here.ok(&["set-option", "-w", "-t", w, o, v]);
    // the layout took first: lab:1 and lab:2 in ops, the group their session has on host-b
    for w in ["lab:1", "lab:2"] {
        opt(w, "@daneel_group", "ops");
        opt(w, "@daneel_gtaken", "ops");
    }
    // a person's since the restart
    opt("lab:6", "@daneel_group", "mine");
    let path = groups_record(&t.here);
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("mkdir");
    std::fs::write(
        &path,
        "#\t0-0\nlab\t1\tweb\nlab\t2\t\t\t-\nlab\t3\t\t\t-\nlab\t5\t\t\t-\nlab\t6\tweb\n",
    )
    .expect("record");
    t.here.ok(&[
        "run-shell",
        &format!("sh {} save-filter restored", t.agent.display()),
    ]);
    let get = |w: &str, o: &str| {
        t.here
            .ok(&["show-options", "-wqv", "-t", w, o])
            .trim()
            .to_owned()
    };
    let both = |w: &str| (get(w, "@daneel_group"), get(w, "@daneel_gtaken"));
    let s = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(
        both("lab:1"),
        s("web", ""),
        "the person's group over the take"
    );
    assert_eq!(both("lab:2"), s("", "-"), "the person's none over the take");
    assert_eq!(both("lab:3"), s("", ""), "a none only on a view tab");
    assert_eq!(both("lab:5"), s("", "-"), "the person's none");
    assert_eq!(
        both("lab:6"),
        s("mine", ""),
        "a person's group since stands"
    );
}

/// A person's none on a view tab (`@daneel_gtaken -`, group.rs's clear) is recorded and comes back after the server started again, as a line
/// of five fields that readers of before leave out (finding 2); a tab that is not a view records no none.
#[test]
fn a_persons_none_on_a_view_tab_comes_back_after_a_restart() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("gnone", AGENT);
    let daneel = stand_in(&t.here);
    t.here.ok(&["new-window", "-d", "-t", "lab:1", "/bin/sh"]);
    t.here
        .ok(&["set-option", "-w", "-t", "lab:1", "@daneel_group", "web"]);
    view_tab(&t, &daneel, "lab:2", "3");
    t.here
        .ok(&["set-option", "-w", "-t", "lab:2", "@daneel_gtaken", "-"]);
    t.here.ok(&["new-window", "-d", "-t", "lab:3", "/bin/sh"]);
    t.here
        .ok(&["set-option", "-w", "-t", "lab:3", "@daneel_gtaken", "-"]);
    let Some(_) = resurrect_save(&t.here, &t.agent, true) else {
        return;
    };
    let was = server_id(&t.here);
    assert_eq!(
        std::fs::read_to_string(groups_record(&t.here)).expect("the groups' record"),
        format!("#\t{was}\nlab\t1\tweb\nlab\t2\t\t\t-\n")
    );
    restart(&t.here);
    resurrect_restore(&t.here, &t.agent);
    t.here.wait(
        &["list-windows", "-t", "=lab", "-F", "#{window_index}"],
        |l| l.lines().any(|w| w == "2"),
    );
    let get = |w: &str, o: &str| {
        t.here
            .ok(&["show-options", "-wqv", "-t", w, o])
            .trim()
            .to_owned()
    };
    assert_eq!(get("lab:2", "@daneel_gtaken"), "-");
    assert_eq!(get("lab:2", "@daneel_group"), "");
}

/// A record with a person's none read by an agent of before (1d94e7bb's restore, tests/fixtures/groups-restore-1d94e7bb.sh, verbatim): the
/// none's line is left out whole, no group `-` or other word is set; its other lines come back as ever.
#[test]
fn an_agent_of_before_leaves_a_persons_none_out() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("gold", AGENT);
    let daneel = stand_in(&t.here);
    t.here.ok(&["new-window", "-d", "-t", "lab:1", "/bin/sh"]);
    view_tab(&t, &daneel, "lab:2", "3");
    let dir = t.here.root().join("old");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let old = dir.join("restore.sh");
    std::fs::write(&old, include_str!("fixtures/groups-restore-1d94e7bb.sh")).expect("write");
    let record = dir.join("groups");
    std::fs::write(&record, "#\t0-0\nlab\t1\tweb\nlab\t2\t\t\t-\n").expect("record");
    t.here.ok(&[
        "run-shell",
        &format!("sh {} {}", old.display(), record.display()),
    ]);
    let get = |w: &str, o: &str| {
        t.here
            .ok(&["show-options", "-wqv", "-t", w, o])
            .trim()
            .to_owned()
    };
    assert_eq!(get("lab:1", "@daneel_group"), "web");
    assert_eq!(get("lab:2", "@daneel_group"), "");
    assert_eq!(get("lab:2", "@daneel_gtaken"), "");
}

/// A save the filter cannot check (tmux killed during it: its tmux calls fail) is made the same as resurrect's `last`, which resurrect then
/// drops, so its views do not come back as plain shells and the records stay matched with last. Before, the views' rows stayed in the save
/// as plain ones (recovery F1). With no last, the save is filtered by the views' session names alone, as before.
#[test]
fn a_save_that_cannot_be_checked_is_the_last_one_again() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vsavegone", AGENT);
    let dir = t.there.root().join("resurrect");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let before = "pane\twork\t0\t1\t:*\t0\tt\t:/\t1\tvim\t:vim x\nwindow\twork\t0\t:w\t1\t:*\tlayout\t:\nstate\twork\t\n";
    std::fs::write(dir.join("tmux_resurrect_1.txt"), before).expect("write");
    // a view pane in a session of its own, beside a pane of here: the rows that come back as shells when they stay
    let now = "pane\twork\t0\t1\t:*\t0\tt\t:/\t1\tvim\t:vim x\npane\twork\t1\t1\t:*\t0\tt\t:/\t1\tssh\t:daneel view host-b 1-2 3\n\
               pane\t_dnl_7\t0\t1\t:*\t0\tt\t:/\t1\tcat\t:cat\nwindow\twork\t0\t:w\t1\t:*\tlayout\t:\nstate\twork\t\n";
    let file = dir.join("tmux_resurrect_2.txt");
    let gone = t.there.root().join("gone");
    let run = |file: &std::path::Path| {
        // a socket that is no server's: the lab's own path, never the default one
        let line = format!(
            "TMUX='{},1,0' sh {} save-filter '{}'; echo rc $?",
            gone.display(),
            t.agent.display(),
            file.display()
        );
        let o = t.there.sh(&line);
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    // no last: filtered by the names alone, as before
    std::fs::write(&file, now).expect("write");
    let said = run(&file);
    let kept = std::fs::read_to_string(&file).expect("read");
    assert!(!kept.contains("_dnl_7"), "{kept}");
    assert!(kept.contains("vim x"), "{kept}");
    assert!(!said.contains("save_unchecked"), "{said}");
    // with last: the save is last's again, and the filter says so
    std::os::unix::fs::symlink("tmux_resurrect_1.txt", dir.join("last")).expect("symlink");
    std::fs::write(&file, now).expect("write");
    let said = run(&file);
    assert_eq!(
        std::fs::read_to_string(&file).expect("read"),
        before,
        "{said}"
    );
    assert!(said.contains("ERR save_unchecked"), "{said}");
    // nothing of the filter's is left beside it
    let left: Vec<_> = std::fs::read_dir(&dir)
        .expect("dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("tmux_resurrect_2.txt."))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

/// The filter's second look, after its awk: a save file that another save rewrote meanwhile is not this one's to keep, and becomes resurrect's
/// `last` again, the filter's own temporary file gone (the audit of the check found this path untested). A tmux on PATH appends a line to the
/// file at the filter's second `#{pid}-#{start_time}`, which comes after the awk.
#[test]
fn a_save_rewritten_while_it_is_filtered_is_the_last_one_again() {
    if !tmux_present() {
        return;
    }
    let t = Two::new("vsavemid", AGENT);
    let dir = t.there.root().join("resurrect");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let before = "pane\twork\t0\t1\t:*\t0\tt\t:/\t1\tvim\t:vim x\nwindow\twork\t0\t:w\t1\t:*\tlayout\t:\nstate\twork\t\n";
    std::fs::write(dir.join("tmux_resurrect_1.txt"), before).expect("write");
    std::os::unix::fs::symlink("tmux_resurrect_1.txt", dir.join("last")).expect("symlink");
    let file = dir.join("tmux_resurrect_2.txt");
    std::fs::write(
        &file,
        "pane\twork\t0\t1\t:*\t0\tt\t:/\t1\tsh\t:\nstate\twork\t\n",
    )
    .expect("write");
    let real = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .map(|d| d.join("tmux"))
        .find(|p| p.is_file())
        .expect("tmux on PATH");
    let bin = t.there.root().join("midtmux");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let count = t.there.root().join("count");
    daneel_lab::write_program(
        &bin.join("tmux"),
        &format!(
            "#!/bin/sh\ncase \"$*\" in *'#{{pid}}-#{{start_time}}'*) n=$(cat '{c}' 2>/dev/null || echo 0); n=$((n + 1)); echo $n >'{c}'; [ $n -eq 2 ] && echo 'pane\tother\t0' >>'{f}' ;; esac\nexec '{r}' \"$@\"\n",
            c = count.display(),
            f = file.display(),
            r = real.display()
        ),
    );
    let out = t.there.root().join("said");
    let line = format!(
        "PATH='{}':\"$PATH\" sh {} save-filter '{}' >'{}' 2>&1; true",
        bin.display(),
        t.agent.display(),
        file.display(),
        out.display()
    );
    t.there.ok(&["run-shell", &line]);
    let said = std::fs::read_to_string(&out).unwrap_or_default();
    assert!(
        std::fs::read_to_string(&count)
            .is_ok_and(|n| n.trim().parse::<u32>().is_ok_and(|n| n >= 2)),
        "the second look never came: {said}"
    );
    assert_eq!(
        std::fs::read_to_string(&file).expect("read"),
        before,
        "{said}"
    );
    assert!(said.contains("ERR save_unchecked"), "{said}");
    let left: Vec<_> = std::fs::read_dir(&dir)
        .expect("dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("tmux_resurrect_2.txt."))
        .collect();
    assert!(left.is_empty(), "the filter's own file stayed: {left:?}");
}
