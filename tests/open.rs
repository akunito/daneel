//! A pane of another machine in a tab of this one's tmux, over ssh.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

mod support;

use daneel_lab::Server;
use support::*;

/// A machine with a tmux that somebody is in, and others that it can reach.
struct Desk {
    lab: Lab,
    /// Whose window is the terminal of who is in `here`.
    out: Server,
}

impl Desk {
    fn new(test: &str) -> Option<Self> {
        Desk::with(test, false)
    }

    /// `push`: the service keeps the bar's variables and its client list in `here` (tmux.push), as with Daneel's bar.
    fn with(test: &str, push: bool) -> Option<Self> {
        Desk::with_poll(test, push, r#"{"interval_ms":500}"#)
    }

    /// `poll`: the configuration's poll table.
    fn with_poll(test: &str, push: bool, poll: &str) -> Option<Self> {
        let lab = Lab::with(test, poll, &["here"], |h| {
            let push = if push {
                r#","push":true},"self":{"name":"here""#
            } else {
                ""
            };
            format!(
                r#","tmux":{{"socket":"{}"{push}}}"#,
                h.path("here/tmux").display()
            )
        })?;
        let out = Server::start(&format!("{test}o"));
        for (k, v) in lab.daneel(&[]).get_envs() {
            let (k, v) = (k.to_str().expect("UTF-8"), v.and_then(|v| v.to_str()));
            lab.h
                .tmux("here", &["set-environment", "-g", k, v.expect("UTF-8")]);
        }
        lab.h.tmux("here", &["set-option", "-g", "status", "off"]);
        let d = Desk { lab, out };
        // The shell that was there before has none of that.
        d.here(&["respawn-pane", "-k", "-t", "main:0", "exec /bin/sh"]);
        d.attach(0, "main");
        for h in ["host-a", "host-b"] {
            // an agent in front (the lab's fake): the tests set its @claude, and believe ends a state over cat
            let says = d.lab.h.as_agent(h, &format!("printf 'THIS IS {h}'; cat"));
            d.lab.h.tmux(
                h,
                &[
                    "new-window",
                    "-d",
                    "-t",
                    "main:1",
                    "-n",
                    // tmux expands it, here.
                    "x'$(x) ##{pid}",
                    &says,
                ],
            );
        }
        Some(d)
    }

    fn here(&self, args: &[&str]) -> String {
        self.lab.h.tmux("here", args)
    }

    /// The lab's panes run its fake agent (believe), and an agent with no state is a row: these panes run cat instead, no agent's.
    fn no_agent(&self, panes: &[(&str, &str)]) {
        for (host, at) in panes {
            self.lab
                .h
                .tmux(host, &["respawn-pane", "-k", "-t", at, "exec cat"]);
        }
    }

    #[track_caller]
    fn wait(&self, args: &[&str], pred: impl Fn(&str) -> bool) {
        self.wait_within(5, args, pred);
    }

    #[track_caller]
    fn wait_within(&self, secs: u64, args: &[&str], pred: impl Fn(&str) -> bool) {
        let what = format!("{args:?}");
        daneel_lab::until(
            &what,
            std::time::Duration::from_secs(secs),
            std::time::Duration::from_millis(5),
            || {
                let got = self.here(args);
                if pred(&got) {
                    Ok(())
                } else {
                    Err(format!("{got:?}"))
                }
            },
        )
    }

    fn attach(&self, window: usize, session: &str) {
        let line = format!(
            "env -u TMUX tmux -u -S {} attach -t {session}",
            self.lab.h.path("here/tmux").display()
        );
        let w = format!("lab:{window}");
        if window == 0 {
            self.out.ok(&["respawn-pane", "-k", "-t", &w, &line]);
        } else {
            self.out.ok(&["new-window", "-d", "-t", &w, &line]);
        }
        self.wait(&["list-clients", "-F", "x"], |c| c.lines().count() > window);
    }

    /// Waits until tmux's messages have one with `what`. Slowly: each show-messages is a message itself, and at a poll every 5 ms the one looked
    /// for left the list (message-limit) before it was found.
    #[track_caller]
    fn said(&self, what: &str) {
        // Every 100 ms: each show-messages is itself logged as a message, and faster polls pushed what is looked for out of message-limit.
        daneel_lab::until(
            what,
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(100),
            || {
                let got = self.here(&["show-messages"]);
                if got.contains(what) { Ok(()) } else { Err(got) }
            },
        )
    }

    fn server(&self, host: &str) -> String {
        self.lab
            .h
            .tmux(host, &["display-message", "-p", "#{pid}-#{start_time}"])
    }

    fn pane(&self, host: &str) -> String {
        let id = self.lab.h.tmux(
            host,
            &["display-message", "-p", "-t", "main:1", "#{pane_id}"],
        );
        id.trim_start_matches('%').to_owned()
    }

    /// What somebody types at the terminal in that window.
    fn press(&self, window: usize, keys: &[&str]) {
        let w = format!("lab:{window}");
        self.out.ok(&[&["send-keys", "-t", &w], keys].concat());
    }

    /// A line and its Enter typed at once at the shell of window 0: a wait for the echo between them never ended under a long checkout path,
    /// which wraps the line inside the words waited for.
    #[track_caller]
    fn type_line(&self, line: &str) {
        self.out
            .press_when("lab:0", "$", &["-l", &format!("{line}\r")]);
    }

    /// The panel in that window, filtered to the panes named `x'$(x)`, on host-b's, which asks: the first row, under NEED YOU. Only once the service has
    /// seen it ask: before that it is the last row of the hosts' lists, after host-a's (the test once pressed End on whichever came first).
    #[track_caller]
    fn filtered(&self, window: usize) {
        self.press(window, &["/", "x'", "Enter"]);
        let w = format!("lab:{window}");
        self.out.wait(&["capture-pane", "-p", "-t", &w], |t| {
            t.contains("NEED YOU") && t.contains("x'$(x)")
        });
        self.press(window, &["Home"]);
    }

    /// ⏎ in the panel in that window, until `what` shows. The panel holds a ⏎ once when what was selected left the list (the filter, or the
    /// service's news, took it: cursor.rs), and says "press again"; Home on the row it is already on is no choice either. Seen on the gate
    /// once in 49 (client 0's panel stayed open, its ⏎ held, the message gone after its 1.5 s): pressed again only when the panel says so.
    #[track_caller]
    fn open_from_panel(&self, window: usize, what: &str, why: &dyn Fn(String) -> String) {
        let w = format!("lab:{window}");
        let capture = || self.out.ok(&["capture-pane", "-p", "-t", &w]);
        self.press(window, &["Enter"]);
        let (mut again, started) = (true, std::time::Instant::now());
        while started.elapsed() < std::time::Duration::from_secs(5) {
            let t = capture();
            if t.contains(what) {
                return;
            }
            if again && t.contains("press again for this one") {
                again = false;
                self.press(window, &["Enter"]);
            }
            std::thread::sleep(std::time::Duration::from_millis(5)); // sleep: until's poll by hand: until panics at its end, before the diagnosis
        }
        // what the failure says: was the ⏎ held (the message seen), and does the panel still answer a key (a lost key, or an open that hangs)
        let last = capture();
        self.out.press_when(&w, "? keys", &["?"]);
        std::thread::sleep(std::time::Duration::from_millis(500)); // sleep: a live panel draws its keys after ? within it; a dead one never
        let after = capture();
        panic!(
            "never: {w} to show {what:?}; held and pressed again: {}; the panel answers ?: {}; last: {}; after ?: {after:?}",
            !again,
            after != last,
            why(last)
        );
    }

    /// The palette's key (`C-b v`, which the test binds), once no popup frame is on that window's screen, then the palette open, in a frame
    /// (Server::press_when_no_popup and popup). The palette never opened once in a loaded gate, 26 Dec, pressed when only its text was gone.
    #[track_caller]
    fn palette(&self, window: usize) {
        let w = format!("lab:{window}");
        self.out.press_when_no_popup(&w, &["C-b", "v"]);
        self.out.popup(&w, "esc close");
    }

    #[track_caller]
    fn sees(&self, window: usize, what: &str) -> String {
        let w = format!("lab:{window}");
        self.out
            .wait(&["capture-pane", "-p", "-t", &w], |t| t.contains(what))
    }

    /// What only comes after a view has looked for its pane for its whole 5 s (tab.rs find_again: none is final only then).
    #[track_caller]
    fn sees_after_looking(&self, window: usize, what: &str) -> String {
        let w = format!("lab:{window}");
        daneel_lab::until(
            what,
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(50),
            || {
                let t = self.out.ok(&["capture-pane", "-p", "-t", &w]);
                if t.contains(what) { Ok(t) } else { Err(t) }
            },
        )
    }

    fn open(&self, host: &str) {
        self.open_pane(host, &self.pane(host));
    }

    fn open_pane(&self, host: &str, pane: &str) {
        let line = format!(
            "clear; {} open {host} {} {pane}",
            env!("CARGO_BIN_EXE_daneel"),
            self.server(host),
        );
        self.here(&["send-keys", "-t", "main:0", &line, "Enter"]);
    }

    fn tabs(&self) -> Vec<String> {
        let all = self.here(&[
            "list-windows",
            "-a",
            "-F",
            "#{session_name} #{window_name} #{@daneel_host}",
        ]);
        all.lines().map(str::to_owned).collect()
    }

    fn views(&self, host: &str) -> String {
        self.lab
            .h
            .tmux(host, &["list-sessions", "-F", "#{session_name}"])
    }

    #[track_caller]
    fn no_view(&self, host: &str) {
        daneel_lab::until(
            "no view",
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(10),
            || {
                let v = self.views(host);
                if v.contains("_dnl_") { Err(v) } else { Ok(()) }
            },
        )
    }
}

/// An APC that an app on the other machine prints by passthrough (a kitty graphics query) is not this machine's: tmux 3.8a makes an APC its
/// pane's title (input.c), and a tmux that draws kitty pictures would draw it. Views drop it, as a PM, an SOS and a rename string, also
/// behind an ESC and a C0 byte, which keep tmux in its escape state (daneel-transport's osc). Every title the panes here take is recorded
/// as the event gave it (`hook_new_title`: a hook's format is expanded when it runs, and `pane_title` then is the burst's last; a later
/// title of the view's own would hide one read at the end), and a title by OSC, which passes on purpose, proves that the
/// passthrough reached this machine. A rename string is sent too but not looked for: Daneel sets allow-rename off on a view's window
/// (own.rs), which a global on does not reach, so that check could not fail (seen: green with the filter's rule for it taken out);
/// osc.rs's units cover it.
#[test]
fn a_view_brings_no_apc() {
    let Some(d) = Desk::new("oapc") else { return };
    d.lab
        .h
        .tmux("host-a", &["set-option", "-g", "allow-passthrough", "on"]);
    d.here(&["set-option", "-g", "@t", ""]);
    d.here(&[
        "set-hook",
        "-g",
        "pane-title-changed",
        "set -gaF @t '#{hook_new_title}|'",
    ]);
    // It can fail: a pane here that prints one has it as its title, and the record has it.
    d.here(&[
        "new-window",
        "-d",
        "-t",
        "main:7",
        "printf '\\033_LOCALAPC\\033\\\\'; exec cat",
    ]);
    d.wait(&["show-options", "-gqv", "@t"], |t| t.contains("LOCALAPC|"));
    d.here(&["kill-window", "-t", "main:7"]);
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    let writes = concat!(
        "printf '\\033Ptmux;\\033\\033_Gi=31,a=q;REMOTEAPC\\033\\033\\\\\\033\\\\'; ",
        "printf '\\033Ptmux;\\033\\033\\001_REMOTEC0\\033\\033\\\\\\033\\\\'; ",
        "printf '\\033Ptmux;\\033\\033^REMOTEPM\\033\\033\\\\\\033\\\\'; ",
        "printf '\\033Ptmux;\\033\\033kREMOTEK\\033\\033\\\\\\033\\\\'; ",
        "printf '\\033Ptmux;\\033\\033]2;PASSEDOK\\007\\033\\\\'; ",
        "printf 'AFTER IT'; exec cat"
    );
    d.lab
        .h
        .tmux("host-a", &["respawn-pane", "-k", "-t", "main:1", writes]);
    d.sees(0, "AFTER IT");
    d.wait(&["show-options", "-gqv", "@t"], |t| t.contains("PASSEDOK|"));
    let seen = d.here(&["show-options", "-gqv", "@t"]);
    assert!(!seen.contains("REMOTE"), "{seen}");
}

/// A DCS from the other machine that never ends (here by passthrough, which that tmux unwraps and writes raw to its client) is over 5 s after it
/// began, as tmux ends one: what comes later shows. Before, the filter waited for its `ESC \\` and the view showed nothing more, for good
/// (measured). Its text comes 6 s after the DCS; that machine's tmux redraws it as escape sequences, which a DCS's data takes. Text 1 s after
/// it is the DCS's, and never shows: that proves the DCS reached the filter.
#[test]
fn a_view_goes_on_after_a_dcs_that_never_ends() {
    let Some(d) = Desk::new("odcs") else { return };
    d.lab
        .h
        .tmux("host-a", &["set-option", "-g", "allow-passthrough", "on"]);
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    d.lab.h.tmux(
        "host-a",
        &[
            "respawn-pane",
            "-k",
            "-t",
            "main:1",
            "printf '\\033Ptmux;\\033\\033PqNEVER ENDS\\033\\\\'; sleep 1; printf 'EARLY TEXT '; sleep 5; printf 'LATER TEXT'; exec cat",
        ],
    );
    daneel_lab::until(
        "the text after the DCS",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(100),
        || {
            let t = d.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
            if t.contains("LATER TEXT") {
                Ok(())
            } else {
                Err(t)
            }
        },
    );
    let t = d.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
    assert!(!t.contains("EARLY TEXT"), "{t}");
}

/// What an app on the other machine writes to the clipboard, plainly or by passthrough, stays there (views strip it, daneel-transport's osc). Both
/// servers as a user may have them: set-clipboard on, allow-passthrough on.
#[test]
fn a_view_brings_no_clipboard_write() {
    let Some(d) = Desk::new("oclip") else { return };
    for (h, s) in [("here", "set-clipboard"), ("host-a", "set-clipboard")] {
        d.lab.h.tmux(h, &["set-option", "-s", s, "on"]);
        d.lab
            .h
            .tmux(h, &["set-option", "-g", "allow-passthrough", "on"]);
    }
    // It can fail: a pane here that writes one gives this server a buffer.
    d.here(&[
        "new-window",
        "-d",
        "-t",
        "main:7",
        "printf '\\033]52;c;%s\\007' $(printf LOCALX52 | base64); exec cat",
    ]);
    d.wait(&["list-buffers", "-F", "#{buffer_sample}"], |b| {
        b.contains("LOCALX52")
    });
    d.here(&["kill-window", "-t", "main:7"]);
    d.here(&["delete-buffer"]);
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    let writes = concat!(
        "printf '\\033]52;c;%s\\007' $(printf PLAINX52 | base64); ",
        "printf '\\033Ptmux;\\033\\033]52;c;%s\\007\\033\\\\' $(printf PASSX52 | base64); ",
        // spellings tmux reads as OSC 52 too (input.c of 3.7b and 3.8): leading zeros, and a C0 byte it skips inside the number
        "printf '\\033Ptmux;\\033\\033]052;c;%s\\007\\033\\\\' $(printf ZEROX52 | base64); ",
        "printf '\\033Ptmux;\\033\\033]5\\0012;c;%s\\007\\033\\\\' $(printf CTRLX52 | base64); ",
        // and one it ignores, which the filter lets through: that it is nothing to tmux is measured here
        "printf '\\033Ptmux;\\033\\033]52a;c;%s\\007\\033\\\\' $(printf SKIPX52 | base64); ",
        "printf 'AFTER IT'; exec cat"
    );
    d.lab
        .h
        .tmux("host-a", &["respawn-pane", "-k", "-t", "main:1", writes]);
    d.sees(0, "AFTER IT");
    // that machine's tmux had it, and sent it on to its clients: the view's among them
    daneel_lab::until(
        "host-a's buffer",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(20),
        || {
            let b = d
                .lab
                .h
                .tmux("host-a", &["list-buffers", "-F", "#{buffer_sample}"]);
            if b.contains("PLAINX52") {
                Ok(())
            } else {
                Err(b)
            }
        },
    );
    assert_eq!(d.here(&["list-buffers", "-F", "#{buffer_sample}"]), "");
}

#[test]
fn a_tab_for_each_and_only_one() {
    let Some(d) = Desk::new("otab") else { return };
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    assert_eq!(d.tabs()[1..], ["main host-a host-a"]);
    // What is typed goes there.
    d.press(0, &["hola", "Enter"]);
    d.sees(0, "hola\nhola");
    // Its name and what its agent does are the title, as they are there.
    d.wait(
        &["display-message", "-p", "-t", "main:1", "#{pane_title}"],
        |t| t.starts_with("|x'$(x) #{pid}|1 "),
    );
    // The same again: the tab that there is.
    d.here(&["select-window", "-t", "main:0"]);
    d.open("host-a");
    d.sees(0, "hola\nhola");
    assert_eq!(d.tabs().len(), 2);
    // Another.
    d.here(&["select-window", "-t", "main:0"]);
    d.open("host-b");
    d.sees(0, "THIS IS host-b");
    assert_eq!(d.tabs()[1..], ["main host-a host-a", "main host-b host-b"]);
    // Nobody here takes them for panes of this machine.
    let (_, v) = d.lab.ls();
    assert!(!v.to_string().contains("_dnl_"), "{v}");
    // Closing the tab closes it there, and nothing else.
    d.here(&["kill-window", "-t", "main:1"]);
    d.no_view("host-a");
    let panes = d.lab.h.tmux(
        "host-a",
        &["list-windows", "-t", "main", "-F", "#{window_index}"],
    );
    assert_eq!(panes, "0\n1");
    // Its window goes there: the tab goes here.
    d.lab.h.tmux("host-b", &["kill-window", "-t", "main:1"]);
    d.wait(&["list-windows", "-F", "#{window_name}"], |w| {
        !w.contains("host-b")
    });
}

/// A pane of here that somebody splits off beside a view, before it in tmux's order, is not the view (audit of the split's title row): opening
/// goes to the view's own pane, not to a shell of this machine; and once the view has ended, the pane left over is no view that is open.
#[test]
fn a_pane_split_off_beside_a_view_is_not_the_view() {
    let Some(d) = Desk::new("osplit") else { return };
    d.open("host-b");
    d.sees(0, "THIS IS host-b");
    let panes = || d.here(&["list-panes", "-t", "main:host-b", "-F", "#{pane_id}"]);
    let view = panes().trim().to_owned();
    d.here(&["split-window", "-hb", "-t", &view, "exec cat"]);
    let two = panes();
    let own = two.lines().next().expect("a pane").to_owned();
    assert_ne!(own, view, "the split is not first: {two}");
    let at = |want: &str| {
        d.wait(
            &["display-message", "-p", "-t", "main:", "#{pane_id}"],
            |p| p.trim() == want,
        )
    };
    at(&own);
    d.here(&["select-window", "-t", "main:0"]);
    d.open("host-b");
    at(&view);
    assert_eq!(
        d.tabs().iter().filter(|t| t.ends_with(" host-b")).count(),
        1
    );
    // the view ends, the pane beside it stays: that host's pane opens again, in a tab of its own
    d.here(&["kill-pane", "-t", &view]);
    d.here(&["select-window", "-t", "main:0"]);
    d.open("host-b");
    d.wait(
        &["list-windows", "-t", "main", "-F", "#{@daneel_host}"],
        |w| w.lines().filter(|l| *l == "host-b").count() == 2,
    );
    d.sees(0, "THIS IS host-b");
    // nor does a client in the tab that is left look at that pane, which it once showed: that hid its asks (audit)
    let at = |window: &str| {
        d.here(&["select-window", "-t", window]);
        d.here(&["list-clients", "-F", daneel_client::own::SHOWN_TARGET])
    };
    let new = d.here(&["display-message", "-p", "-t", "main:", "#{window_id}"]);
    assert!(at(&new).starts_with("host-b/"), "the view");
    let old = d.here(&["display-message", "-p", "-t", &own, "#{window_id}"]);
    assert_eq!(at(&old), "", "the tab that is left");
    let left = d.here(&["list-panes", "-a", "-F", "#{pane_id}"]);
    assert!(left.lines().any(|p| p == own), "{own} is gone: {left}");
}

/// The panes of a host that `ls` lists, as `%N state`.
fn listed(v: &daneel_json::Value, name: &str) -> Vec<String> {
    use daneel_json::Value;
    let panes = host(v, name)
        .and_then(|h| h.get("panes"))
        .and_then(Value::as_array);
    let line = |p: &Value| {
        let id = p.get("pane_id").map(ToString::to_string);
        let state = p.get("state").and_then(Value::as_str);
        format!("%{} {}", id.unwrap_or_default(), state.unwrap_or(""))
    };
    panes.unwrap_or_default().iter().map(line).collect()
}

/// An agent in a pane that somebody split off beside a view is one of that machine (the owner's answer, 2026-12-21): listed and counted from
/// another machine, over its ssh and its agent, and opened from there; the view beside it is not.
#[test]
fn an_agent_beside_a_view_is_listed_from_another_machine() {
    let Some(d) = Desk::new("obeside") else {
        return;
    };
    let b = |a: &[&str]| d.lab.h.tmux("host-b", a);
    let view = b(&["new-window", "-d", "-P", "-F", "#{pane_id}", "-t", "main:5"]);
    daneel_lab::view_tab(b, "main:5", "host-c/1-1/7");
    let split = [
        "split-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        "main:5",
    ];
    let own = b(&[&split[..], &["printf 'BESIDE IT'; exec cat"]].concat());
    b(&["set-option", "-p", "-t", &own, "@claude", "ask"]);
    b(&["set-option", "-p", "-t", &view, "@claude", "ask"]);
    // more of them, to the left of the view and between: the walk of list-panes and the order they were made in differ (audit: a filter with a
    // loop in it listed one twice and another not at all); and a view of a third machine that was joined to this tab, which is no pane of host-b
    let left = [
        "split-window",
        "-d",
        "-hb",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        &view,
        "exec cat",
    ];
    let mut mine = vec![own.clone(), b(&left), b(&left)];
    mine.sort();
    b(&["new-window", "-d", "-t", "main:6"]);
    daneel_lab::view_tab(b, "main:6", "host-d/2-2/9");
    b(&["join-pane", "-d", "-s", "main:6", "-t", &own]);
    let count = b(&["list-panes", "-t", "main:5", "-F", "x"])
        .lines()
        .count();
    assert_eq!(count, 5);
    let _service = d.lab.service();
    let asks = format!("{own} blocked");
    d.lab.wait("the pane beside the view", |v| {
        listed(v, "host-b").contains(&asks)
    });
    // whichever of the two is the tab's active one
    for active in [&own, &view] {
        b(&["select-pane", "-t", active]);
        let (_, v) = d.lab.ls();
        let mut all = listed(&v, "host-b");
        assert!(all.contains(&asks), "{all:?}");
        // main:0 and main:1 are the lab's own
        let lab =
            ["main:0", "main:1"].map(|w| b(&["display-message", "-p", "-t", w, "#{pane_id}"]));
        all.retain(|l| !lab.iter().any(|p| l.starts_with(&format!("{p} "))));
        let mut ids: Vec<&str> = all.iter().filter_map(|l| l.split(' ').next()).collect();
        ids.sort_unstable();
        assert_eq!(ids, mine, "{all:?}");
    }
    d.open_pane("host-b", own.trim_start_matches('%'));
    d.sees(0, "BESIDE IT");
}

/// The same on this machine: prefix a goes to it, and from it to the view beside it that asks too, and to neither where the client is already.
#[test]
fn prefix_a_tells_a_view_from_the_pane_beside_it() {
    let Some(d) = Desk::with("oaside", true) else {
        return;
    };
    let _service = d.lab.service();
    d.lab.wait("both", served);
    d.open("host-b");
    d.sees(0, "THIS IS host-b");
    let at = || d.here(&["display-message", "-p", "-t", "main:", "#{pane_id}"]);
    let view = at();
    // the view's asks first: ahead of the other in the queue
    let ask = ["set-option", "-p", "-t", "main:1", "@claude", "ask"];
    d.lab.h.tmux("host-b", &ask);
    d.lab.wait("host-b's asks", |v| {
        listed(v, "host-b").iter().any(|l| l.ends_with(" blocked"))
    });
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: tmux's times are whole seconds, and the queue goes by them
    let split = ["split-window", "-P", "-F", "#{pane_id}", "-t", &view];
    let own = d.here(
        &[
            &split[..],
            &[d.lab.h.as_agent("here", "printf x; cat").as_str()],
        ]
        .concat(),
    );
    d.here(&["set-option", "-p", "-t", &own, "@claude", "ask"]);
    let mine = format!("{own} blocked");
    d.lab
        .wait("both ask", |v| listed(v, "here").contains(&mine));
    // the command that daneel really starts a view with, against the filter of the lists (PANE_FILTER): the view is no pane of here
    let all = listed(&d.lab.ls().1, "here");
    let shown = all.iter().find(|l| l.starts_with(&format!("{view} ")));
    assert_eq!(shown, None, "{all:?}");
    let me = d.here(&["list-clients", "-F", "#{client_name}"]);
    let tmux = d.here(&["display-message", "-p", "#{socket_path},#{pid},0"]);
    let next = || {
        let mut c = d.lab.daneel(&["next"]);
        c.env("DANEEL_CLIENT", &me).env("TMUX", &tmux);
        let o = c.output().expect("spawn");
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        (at(), said)
    };
    assert_eq!(at(), own);
    assert_eq!(next().0, view, "from the pane beside it to the view");
    // that chain has been at both; another one from the view goes to the pane beside it
    d.here(&["select-window", "-t", "main:0"]);
    d.here(&["select-window", "-t", "main:host-b"]);
    let pid = d.here(&["list-clients", "-F", "#{client_pid}"]);
    d.here(&["set-environment", "-gu", &format!("DANEEL_NEXT_{pid}")]);
    assert_eq!(at(), view);
    let (to, said) = next();
    assert_eq!(to, own, "from the view to the pane beside it: {said}");
}

#[test]
fn what_breaks_says_so_and_waits() {
    let Some(d) = Desk::new("obreak") else { return };
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    let shows = |what: &str| d.sees(0, what);
    let off = || {
        d.wait(
            &["display-message", "-p", "-t", "main:1", "#{pane_title}"],
            |t| t == "off|host-a",
        )
    };
    // The connection.
    let cut = || {
        let pid = d.here(&["display-message", "-p", "-t", "main:1", "#{pane_pid}"]);
        let o = d.out.sh(&format!("pkill -9 -P {pid} -x ssh"));
        assert!(o.status.success());
    };
    cut();
    shows("host-a is not shown here any more");
    // Something that was being typed is not an answer: the keys go as soon as the frame is seen, inside its deaf second, which started
    // before it was drawn; each query made before them used up part of that second (audit: a stall of the rest would let r through)
    d.press(0, &["r", "q", "Enter"]);
    off();
    d.no_view("host-a");
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    shows("r tries again");
    d.press(0, &["r"]);
    shows("THIS IS host-a");
    // The other machine's tmux, which another one takes the place of.
    d.lab.h.stop_tmux("host-a");
    shows("its tmux has ended");
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    d.press(0, &["r"]);
    shows("no tmux server answers there");
    d.lab.h.start_tmux("host-a");
    d.lab.h.tmux(
        "host-a",
        &[
            "new-window",
            "-d",
            "-t",
            "main:1",
            "printf 'SOMETHING ELSE'; exec cat",
        ],
    );
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    d.press(0, &["r"]);
    // r1b-2b: its pane is looked for again; with no service running here the view kept no keys, so none, and r looks again (by place and by
    // agent: the tests below, with the service)
    let t = shows("view of host-a: not found");
    assert!(t.contains("r tries again"), "{t}");
    off();
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    // r starts the view again in its pane (an exec), and the screen said these words before: they stay until the old view has read the r,
    // so seeing them proved nothing, and under load the Enter below came inside the new view's deaf second (red in 2 of 20 slowed rounds,
    // 2026-12-25). A new view's first act is ESC c and the title off|host-a (tab.rs, before its deaf second starts); its frame comes after
    // that second has begun. So the title is made something else first: off|host-a again means the new view has started.
    d.here(&["select-pane", "-t", "main:1", "-T", "restarting"]);
    d.press(0, &["r"]);
    off();
    shows("view of host-a: not found");
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    d.press(0, &["Enter"]);
    d.wait(&["list-windows", "-F", "#{window_name}"], |w| {
        !w.contains("host-a")
    });
    // A host that cannot be reached, and one whose agent does not know how.
    let mend = d.lab.h.ssh_config();
    let good = std::fs::read_to_string(&mend).expect("read");
    std::fs::write(
        &mend,
        good.replace("ProxyCommand ", "ProxyCommand /nonexistent"),
    )
    .expect("write");
    d.open("host-a");
    shows("Enter closes this");
    std::fs::write(&mend, good).expect("write");
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    d.press(0, &["r"]);
    shows("SOMETHING ELSE");
    d.here(&["kill-window", "-t", "main:1"]);
    for (agent, says) in [
        ("#!/bin/sh\necho ERR unknown_verb; exit 2\n", "too old"),
        ("#!/nonexistent/sh\n", "not installed"),
    ] {
        d.lab.h.install_agent("host-a", agent);
        d.open("host-a");
        shows(says);
        d.here(&["kill-window", "-t", "main:1"]);
    }
}

/// A view keeps its keys, and finds its pane again, by its own host's answer alone: the service's `ls` answers nothing while any host has not
/// answered yet or its answer is old (service.rs is_current), and the view kept no keys (measured 1 Jan on the builders: 7 of 62 views), then
/// said "not found" for a pane that was there. Here every poll of host-b hangs (its ssh, 60 s a poll), and a view of host-a opens before its
/// first answer.
#[test]
fn a_view_keeps_its_keys_while_another_host_has_not_answered() {
    let Some(d) = Desk::with_poll("okeys", false, r#"{"interval_ms":500,"timeout_ms":60000}"#)
    else {
        return;
    };
    let good = std::fs::read_to_string(d.lab.h.ssh_config()).expect("read");
    let (head, rest) = good.split_once("Host host-b\n").expect("host-b's block");
    let hung = format!(
        "{head}Host host-b\n{}",
        rest.replacen("ProxyCommand ", "ProxyCommand sleep 65; ", 1)
    );
    std::fs::write(d.lab.h.ssh_config(), hung).expect("write");
    let id = "5f0c2a1e-0000-4000-8000-000000000009";
    d.lab.h.tmux(
        "host-a",
        &["set-option", "-p", "-t", "main:1", "@claude_session", id],
    );
    // an agent's own state there, which `wait state` counts
    d.lab.h.tmux(
        "host-a",
        &["set-option", "-p", "-t", "main:1", "@claude", "idle"],
    );
    let _service = d.lab.service();
    // host-b's first answer, an error, comes after its poll's 60 s at the earliest: until then the whole `ls` answers nothing. A run slower
    // than that proves nothing and fails nothing; with the view on the whole `ls` this test was red 3 of 3 (1 Jan)
    // the service has host-a's answer, with its agent's session (its `pane` verb: that host alone); host-b's is still out
    let (server, pane) = (d.server("host-a"), d.pane("host-a"));
    daneel_lab::until(
        "the service has host-a's pane",
        std::time::Duration::from_secs(20),
        std::time::Duration::from_millis(100),
        || {
            let o = d
                .lab
                .daneel(&[
                    "wait",
                    "state",
                    "host-a",
                    server.trim(),
                    &pane,
                    "--until",
                    "idle,busy,done,error,asks",
                    "--timeout",
                    "5",
                ])
                .output()
                .expect("daneel wait");
            if o.status.success() {
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&o.stdout).into_owned())
            }
        },
    );
    d.open("host-a");
    // a view's start and its login: longer than the lab's 5 s on a busy builder (measured 1 Jan: up to 27 s)
    daneel_lab::until(
        "host-a's screen",
        std::time::Duration::from_secs(40),
        std::time::Duration::from_millis(50),
        || {
            let t = d.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
            if t.contains("THIS IS host-a") {
                Ok(())
            } else {
                Err(t)
            }
        },
    );
    d.wait_within(
        10,
        &[
            "display-message",
            "-p",
            "-t",
            "main:1",
            "#{@daneel_view_agent}",
        ],
        |t| t == id,
    );
}

/// A new view says what it waits for until the other machine's screen comes: a process start and an ssh login, with no word the tab was empty
/// for as long (measured on busy builders, 1 Jan: up to 27 s; a person on a slow link sees the same). Here the agent there holds its `view`
/// for 8 s: the words come within the lab's 5 s, then that machine's screen over them.
#[test]
fn a_new_view_says_it_is_connecting_until_the_screen_comes() {
    let Some(d) = Desk::new("oconn") else { return };
    let bin = d.lab.h.path("host-a").join("bin");
    std::fs::copy(bin.join("daneel-agent"), bin.join("daneel-agent-real")).expect("copy the agent");
    d.lab.h.install_agent(
        "host-a",
        &format!(
            "#!/bin/sh\ncase \"$1\" in view) sleep 8 ;; esac\nexec {} \"$@\"\n",
            bin.join("daneel-agent-real").display()
        ),
    );
    d.open("host-a");
    // the lab's 5 s are short for `daneel open`, a new window and the view's start on a busy builder (one tmux call's process start took
    // 21 s there: 1 Jan); the words stay 8 s and more, so a longer wait keeps the test red without them (the audit)
    daneel_lab::until(
        "the words",
        std::time::Duration::from_secs(30),
        std::time::Duration::from_millis(20),
        || {
            let t = d.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
            if t.contains("view of host-a: connecting") {
                Ok(())
            } else {
                Err(t)
            }
        },
    );
    daneel_lab::until(
        "host-a's screen over the words",
        std::time::Duration::from_secs(48),
        std::time::Duration::from_millis(50),
        || {
            let t = d.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
            if t.contains("THIS IS host-a") && !t.contains("connecting") {
                Ok(())
            } else {
                Err(t)
            }
        },
    );
}

/// From the panel, in a popup over whatever somebody is doing.
/// R1b, r1b-2b (coordinator 04:20): a view whose tmux there started again finds its pane again by its agent's session id (the pane is in
/// another window now), and views that one, its tab's target that one; with no such pane, it says so and r looks again. Never a guess.
#[test]
fn a_view_finds_its_pane_again_after_that_tmux_started_again() {
    let Some(d) = Desk::new("oagain") else { return };
    // its last answers are what the view looks in
    let _service = d.lab.service();
    let id = "5f0c2a1e-0000-4000-8000-000000000001";
    d.lab.h.tmux(
        "host-a",
        &["set-option", "-p", "-t", "main:1", "@claude_session", id],
    );
    // the service has seen it, so the view keeps it
    daneel_lab::until(
        "the service lists the agent's session",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(100),
        || {
            let o = d.lab.daneel(&["ls", "--json"]).output().expect("daneel ls");
            let said = String::from_utf8_lossy(&o.stdout).into_owned();
            // the service's own listing: `ls` asks the hosts itself while the service has not heard every one yet, and a view opened
            // then keeps no keys, rightly (1 Jan: 2 of 20 rounds)
            if said.contains(id) && said.contains("\"source\":\"service\"") {
                Ok(())
            } else {
                Err(said)
            }
        },
    );
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    d.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "main:1",
            "#{@daneel_view_agent}",
        ],
        |t| t == id,
    );
    d.lab.h.stop_tmux("host-a");
    d.sees(0, "its tmux has ended");
    by_r_only(&d, "main:1");
    d.lab.h.start_tmux("host-a");
    d.lab.h.tmux(
        "host-a",
        &[
            "new-window",
            "-d",
            "-t",
            "main:3",
            "-n",
            "moved",
            "printf 'BACK AGAIN'; exec cat",
        ],
    );
    d.lab.h.tmux(
        "host-a",
        &["set-option", "-p", "-t", "main:3", "@claude_session", id],
    );
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    d.out.press_when("lab:0", "r tries again", &["r"]);
    // the pane found: this view starts again as that one's, a process start and an ssh login before its first frame, longer than the lab's
    // 5 s on a busy builder (measured 1 Jan, 36 rounds beside two suites: 0.6 s as a rule, six over 2 s, up to 27 s; the view alive every
    // time, never ended): the wait is for that, not the lab's
    daneel_lab::until(
        "BACK AGAIN, the pane found again",
        std::time::Duration::from_secs(40),
        std::time::Duration::from_millis(50),
        || {
            let t = d.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
            if t.contains("BACK AGAIN") {
                Ok(())
            } else {
                Err(t)
            }
        },
    );
    let target = format!(
        "host-a/{}/{}",
        d.server("host-a").trim(),
        d.lab
            .h
            .tmux(
                "host-a",
                &["display-message", "-p", "-t", "main:3", "#{pane_id}"]
            )
            .trim()
            .trim_start_matches('%')
    );
    d.wait(
        &["display-message", "-p", "-t", "main:1", "#{@daneel_target}"],
        |t| t == target,
    );
    let started = d.here(&[
        "display-message",
        "-p",
        "-t",
        "main:1",
        "#{pane_start_command}",
    ]);
    assert!(
        started.trim_end().ends_with(
            &target
                .replacen("host-a/", "view host-a ", 1)
                .replace('/', " ")
        ),
        "{started}"
    );
    // again, and nothing there is that agent: none
    d.lab.h.stop_tmux("host-a");
    d.sees(0, "its tmux has ended");
    by_r_only(&d, "main:1");
    d.lab.h.start_tmux("host-a");
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    d.out.press_when("lab:0", "r tries again", &["r"]);
    let t = d.sees_after_looking(0, "view of host-a: not found");
    assert!(t.contains("r tries again"), "{t}");
}

/// What the service says of a host now: `ok` true or false in its last answer.
fn host_ok(d: &Desk, host: &str, ok: bool) {
    let want = format!("\"host\":\"{host}\",\"ok\":{ok}");
    daneel_lab::until(
        &want,
        std::time::Duration::from_secs(15),
        std::time::Duration::from_millis(100),
        || {
            let o = d.lab.daneel(&["ls", "--json"]).output().expect("daneel ls");
            let said = String::from_utf8_lossy(&o.stdout).into_owned();
            if said.contains(&want) {
                Ok(())
            } else {
                Err(said)
            }
        },
    );
}

/// The view's connection goes, and r finds the host not answering. `at`: the view's pane (its program the pane's, or a shell's child).
fn unreachable_now(d: &Desk, ssh_config: &str) {
    unreachable_at(d, ssh_config, "main:1");
}

fn unreachable_at(d: &Desk, ssh_config: &str, at: &str) {
    std::fs::write(d.lab.h.ssh_config(), ssh_config).expect("write");
    // the service's own connections end too (as tests/service.rs ends them), so that its next poll goes by that configuration
    let masters =
        std::fs::read_dir(d.lab.h.runtime().join("daneel/c")).expect("the service's masters");
    for m in masters {
        let _ = std::process::Command::new("ssh")
            .args(["-F", "/dev/null", "-O", "exit", "-S"])
            .arg(m.expect("entry").path())
            .arg("x")
            .output();
    }
    let pid = d.here(&["display-message", "-p", "-t", at, "#{pane_pid}"]);
    let pid = pid.trim();
    let o = d.out.sh(&format!(
        "for p in {pid} $(pgrep -P {pid}); do pkill -9 -P \"$p\" -x ssh; done; true"
    ));
    assert!(o.status.success());
    // the frame that the cut ends in first: its deaf second starts as it is drawn, not at the cut (audit)
    d.sees_after_looking(0, "r tries again");
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    // r starts the view again in its pane, and its next frame shares words with this one: every caller's configuration fails again, so the
    // new view writes ESC c and the title off|<host> before its deaf second starts (tab.rs). A marker title before r makes that seen, and
    // what the callers wait for after it can only be the new view's (audit: three tests waited for words both frames draw)
    d.here(&["select-pane", "-t", at, "-T", "restarting"]);
    d.out.press_when("lab:0", "r tries again", &["r"]);
    d.wait(&["display-message", "-p", "-t", at, "#{pane_title}"], |t| {
        t.starts_with("off|")
    });
}

/// Only r starts this view again: its mark taken off by hand, so that the service, which sees the host fail and answer again as its tmux
/// stops and starts, does not start it first (r1b-2c; the race was seen under load).
fn by_r_only(d: &Desk, at: &str) {
    d.wait(
        &["display-message", "-p", "-t", at, "#{@daneel_view_wait}"],
        |t| !t.is_empty(),
    );
    d.here(&["set-option", "-p", "-u", "-t", at, "@daneel_view_wait"]);
}

/// Another view of host-a at `at`, started as main:1's is.
fn another_view(d: &Desk, at: &str) {
    let started = d.here(&[
        "display-message",
        "-p",
        "-t",
        "main:1",
        "#{pane_start_command}",
    ]);
    // as words, as the panel starts it: one string would be kept in quotes, and neither guard of r1b-2c would take it for a view
    let mut new = vec!["new-window", "-d", "-t", at];
    new.extend(started.split_whitespace());
    d.here(&new);
    d.wait(&["capture-pane", "-p", "-t", at], |t| {
        t.contains("THIS IS host-a")
    });
}

/// The configuration from now on, the service's own connections ended (as tests/service.rs ends them) so that its next poll goes by it.
fn ssh_config_now(d: &Desk, ssh_config: &str) {
    std::fs::write(d.lab.h.ssh_config(), ssh_config).expect("write");
    for m in std::fs::read_dir(d.lab.h.runtime().join("daneel/c")).expect("the service's masters") {
        let _ = std::process::Command::new("ssh")
            .args(["-F", "/dev/null", "-O", "exit", "-S"])
            .arg(m.expect("entry").path())
            .arg("x")
            .output();
    }
}

/// The connection of the view at `at` goes; its tab waits for host-a.
fn cut(d: &Desk, at: &str) {
    let pid = d.here(&["display-message", "-p", "-t", at, "#{pane_pid}"]);
    let o = d
        .out
        .sh(&format!("pkill -9 -P {} -x ssh; true", pid.trim()));
    assert!(o.status.success());
    d.wait(
        &["display-message", "-p", "-t", at, "#{@daneel_view_wait}"],
        |t| t == "host-a",
    );
}

/// R1b, r1b-2c (coordinator 07:45): a view whose host stopped answering tries again by itself once the service says that host is back (its
/// own poll, the change, not a timer), and only then.
#[test]
fn a_view_tries_again_when_its_host_is_back() {
    let Some(d) = Desk::new("oback") else { return };
    let _service = d.lab.service();
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    another_view(&d, "main:2");
    let good = std::fs::read_to_string(d.lab.h.ssh_config()).expect("read");
    unreachable_now(
        &d,
        &good.replace("ProxyCommand ", "ProxyCommand /nonexistent"),
    );
    d.sees_after_looking(
        0,
        "or by itself the next time the service sees host-a come back",
    );
    d.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "main:1",
            "#{@daneel_view_wait}",
        ],
        |t| t == "host-a",
    );
    cut(&d, "main:2");
    host_ok(&d, "host-a", false);
    std::fs::write(d.lab.h.ssh_config(), &good).expect("write");
    // no key: the service's good answer after the failed ones brings one back, and its login the other (coordinator 09:45)
    d.sees_after_looking(0, "THIS IS host-a");
    d.wait_within(10, &["capture-pane", "-p", "-t", "main:2"], |t| {
        t.contains("THIS IS host-a")
    });
    d.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "main:1",
            "#{@daneel_view_wait}",
        ],
        str::is_empty,
    );
}

/// A view shown and then lost while its host answers all along (its own connection gone, or the service's back before the view saw it go)
/// starts again by itself at one of the service's next looks (audit: it waited for a change that had come and gone). One the service started
/// that is lost again within a minute waits for the next change: views never start each other again at every look (audit).
#[test]
fn a_view_lost_while_its_host_answers_tries_again_by_itself() {
    let Some(d) = Desk::new("olost") else { return };
    let _service = d.lab.service();
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    host_ok(&d, "host-a", true);
    let shown = daneel_client::again::LOGGED_FOR + std::time::Duration::from_millis(500);
    std::thread::sleep(shown); // sleep: a view the person started counts as shown this long after its login (again.rs LOGGED_FOR)
    let pid = |d: &Desk| {
        d.here(&[
            "display-message",
            "-p",
            "-t",
            "main:1",
            "#{@daneel_view_pid}",
        ])
    };
    let ended = |d: &Desk| {
        // the frame first: the old view's screen is there until it draws (audit)
        d.wait(&["capture-pane", "-p", "-t", "main:1"], |t| {
            t.contains("r tries again")
        });
    };
    cut(&d, "main:1");
    ended(&d);
    // no key, and the service saw no failure
    d.wait_within(15, &["capture-pane", "-p", "-t", "main:1"], |t| {
        t.contains("THIS IS host-a")
    });
    d.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "main:1",
            "#{@daneel_view_wait}",
        ],
        str::is_empty,
    );
    // lost again within its minute: it waits for the next change, through the service's looks
    cut(&d, "main:1");
    ended(&d);
    let waits = pid(&d);
    std::thread::sleep(std::time::Duration::from_secs(8)); // sleep: three looks of the service (5 polls of 500 ms each)
    host_ok(&d, "host-a", true);
    assert_eq!(pid(&d), waits, "started again at a look");
    assert_eq!(
        d.here(&[
            "display-message",
            "-p",
            "-t",
            "main:1",
            "#{@daneel_view_wait}"
        ])
        .trim(),
        "host-a"
    );
}

/// A view opened from the bar (a click's run-shell: no shell of the person's in between) has the tmux server's PATH, which may hold no ssh (a
/// server started by a service manager with a few packages: a click opened "cannot run ssh: No such file or directory" under "is not shown
/// here any more"). Its frame says it could not be opened, and names ssh.program.
#[test]
fn a_view_opened_where_the_servers_path_has_no_ssh_names_ssh_program() {
    let Some(d) = Desk::new("onossh") else { return };
    // ssh by its bare name, as a configuration that does not set it has it (the lab's is a wrapper that runs ssh from sh: a 127 there)
    let file = d.lab.h.path("c/daneel/config.json");
    let c = std::fs::read_to_string(&file).expect("read");
    let wrapper = format!(r#""program":"{}""#, d.lab.h.path("ssh").display());
    assert!(c.contains(&wrapper), "{c}");
    std::fs::write(&file, c.replace(&wrapper, r#""program":"ssh""#)).expect("write");
    let path = std::env::var_os("PATH").expect("PATH");
    let kept: Vec<_> = std::env::split_paths(&path)
        .filter(|p| !p.join("ssh").exists())
        .collect();
    // a folder with ssh and tmux together (a system profile outside the sandbox) would take tmux too, and the test would fail for that
    assert!(
        kept.iter().any(|d| d.join("tmux").is_file()),
        "tmux beside ssh on this PATH: {path:?}"
    );
    let kept = std::env::join_paths(kept).expect("PATH");
    d.here(&[
        "set-environment",
        "-g",
        "PATH",
        kept.to_str().expect("UTF-8"),
    ]);
    // as a pill's click runs it: run-shell, with the client's name (bar.nix)
    let client = d.here(&["list-clients", "-F", "#{client_name}"]);
    let line = format!(
        "DANEEL_CLIENT='{}' {} open host-a {} {}",
        client.lines().next().expect("a client"),
        env!("CARGO_BIN_EXE_daneel"),
        d.server("host-a").trim(),
        d.pane("host-a"),
    );
    let said = d.here(&["run-shell", &line]);
    eprintln!("open said: {said:?}");
    // the tab first: a capture of a window not there yet is refused
    d.wait_within(
        15,
        &["list-windows", "-t", "main", "-F", "#{window_index}"],
        |t| t.lines().any(|l| l == "1"),
    );
    d.wait_within(15, &["capture-pane", "-p", "-t", "main:1"], |t| {
        t.contains("host-a could not be opened") && t.contains("ssh.program")
    });
    // the host coming back mends nothing: r only, and no mark for the service to start it again
    let frame = d.here(&["capture-pane", "-p", "-J", "-t", "main:1"]);
    assert!(
        !frame.contains("by itself") && frame.contains("r tries again"),
        "{frame}"
    );
    let wait = d.here(&[
        "display-message",
        "-p",
        "-t",
        "main:1",
        "#{@daneel_view_wait}",
    ]);
    assert_eq!(wait.trim(), "", "marked to wait");
}

/// The guard that keeps the person's shell safe (audit, critical): a `daneel view` typed in a shell that ended as its host did not answer, the
/// frame closed with Enter: when the host is back, the shell is not started again (only a pane started as that view is marked, and only a
/// pane started as a view of that host is retried).
#[test]
fn a_shell_that_ran_a_view_is_never_started_again() {
    let Some(d) = Desk::new("oshell") else { return };
    let _service = d.lab.service();
    let line = format!(
        "{} view host-a {} {}",
        env!("CARGO_BIN_EXE_daneel"),
        d.server("host-a").trim(),
        d.pane("host-a")
    );
    d.type_line(&line);
    d.sees(0, "THIS IS host-a");
    let shell = d.here(&["display-message", "-p", "-t", "main:0", "#{pane_pid}"]);
    let good = std::fs::read_to_string(d.lab.h.ssh_config()).expect("read");
    unreachable_at(
        &d,
        &good.replace("ProxyCommand ", "ProxyCommand /nonexistent"),
        "main:0",
    );
    let t = d.sees_after_looking(0, "Enter closes this");
    // guard 1: only a pane started as that view is marked
    assert!(!t.contains("by itself"), "{t}");
    assert_eq!(
        d.here(&[
            "display-message",
            "-p",
            "-t",
            "main:0",
            "#{@daneel_view_wait}"
        ])
        .trim(),
        ""
    );
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    d.out.press_when("lab:0", "Enter closes this", &["Enter"]);
    d.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "main:0",
            "#{pane_current_command}",
        ],
        |c| c == "sh",
    );
    // guard 2, alone: a mark on a pane that is not a view of that host (here put by hand) is never acted on
    d.here(&[
        "set-option",
        "-p",
        "-t",
        "main:0",
        "@daneel_view_wait",
        "host-a",
    ]);
    host_ok(&d, "host-a", false);
    std::fs::write(d.lab.h.ssh_config(), &good).expect("write");
    host_ok(&d, "host-a", true);
    std::thread::sleep(std::time::Duration::from_secs(2)); // sleep: a retry would follow the service's good answer within a poll (500 ms here)
    assert_eq!(
        d.here(&["display-message", "-p", "-t", "main:0", "#{pane_pid}"]),
        shell,
        "the person's shell is the same process"
    );
}

/// Closed with Enter, a view waits for nothing (audit: with remain-on-exit the dead pane kept its mark, and the view came back).
#[test]
fn a_view_closed_waits_for_nothing() {
    let Some(d) = Desk::new("oclosed") else {
        return;
    };
    let _service = d.lab.service();
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    d.here(&["set-option", "-w", "-t", "main:1", "remain-on-exit", "on"]);
    let good = std::fs::read_to_string(d.lab.h.ssh_config()).expect("read");
    unreachable_now(
        &d,
        &good.replace("ProxyCommand ", "ProxyCommand /nonexistent"),
    );
    d.sees_after_looking(0, "or by itself the next time");
    d.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "main:1",
            "#{@daneel_view_wait}",
        ],
        |t| t == "host-a",
    );
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    d.out.press_when("lab:0", "Enter closes this", &["Enter"]);
    d.wait(
        &["display-message", "-p", "-t", "main:1", "#{pane_dead}"],
        |t| t == "1",
    );
    assert_eq!(
        d.here(&[
            "display-message",
            "-p",
            "-t",
            "main:1",
            "#{@daneel_view_wait}"
        ])
        .trim(),
        ""
    );
}

/// Coordinator 09:45: with three views waiting, the host back and the login refused (a key taken off while it was down, say), one login is
/// tried, not three (sshd penalises an address for failed logins at once, OpenSSH 10 PerSourcePenalties); none waits after it, and each says so.
#[test]
fn one_view_is_tried_first_and_a_refused_login_stops_the_others() {
    let Some(d) = Desk::new("oone") else { return };
    let _service = d.lab.service();
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    another_view(&d, "main:2");
    another_view(&d, "main:3");
    let good = std::fs::read_to_string(d.lab.h.ssh_config()).expect("read");
    // a view started by itself (DANEEL_VIEW_AUTO) logs in as nobody that host has, refused; the service's polls log in as before
    let auto = format!(
        "Match host host-a exec \"test -n \\\"$DANEEL_VIEW_AUTO\\\"\"\n  User nobody-here\n{good}"
    );
    ssh_config_now(
        &d,
        &auto.replace("ProxyCommand ", "ProxyCommand /nonexistent"),
    );
    for at in ["main:1", "main:2", "main:3"] {
        cut(&d, at);
    }
    host_ok(&d, "host-a", false);
    ssh_config_now(&d, &auto);
    host_ok(&d, "host-a", true);
    let wait = |at: &str| d.here(&["display-message", "-p", "-t", at, "#{@daneel_view_wait}"]);
    d.wait_within(
        10,
        &["list-panes", "-a", "-F", "#{@daneel_view_wait}"],
        |t| t.trim().is_empty(),
    );
    std::thread::sleep(std::time::Duration::from_secs(2)); // sleep: a second login would follow within a poll (500 ms here)
    let log = std::fs::read_to_string(d.lab.h.path("host-a").join("sshd.log")).expect("sshd.log");
    assert_eq!(log.matches("nobody-here").count(), 1, "{log}");
    let mut said = (0, 0);
    for at in ["main:1", "main:2", "main:3"] {
        assert_eq!(wait(at).trim(), "", "{at}");
        let t = d.here(&["capture-pane", "-p", "-t", at]);
        if t.contains("refused the SSH login") {
            said.0 += 1;
        } else {
            d.wait(&["capture-pane", "-p", "-t", at], |t| {
                t.contains("another view of host-a was refused")
            });
            said.1 += 1;
        }
    }
    assert_eq!(said, (1, 2));
}

/// Audit of r1b-2c: views that end after their login (the tmux there is not running) never start each other again; the service's change
/// starts one, its login the rest, and they wait for the next change.
#[test]
fn views_that_end_after_their_login_do_not_start_each_other_again() {
    let Some(d) = Desk::new("oloop") else { return };
    let _service = d.lab.service();
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    another_view(&d, "main:2");
    let good = std::fs::read_to_string(d.lab.h.ssh_config()).expect("read");
    ssh_config_now(
        &d,
        &good.replace("ProxyCommand ", "ProxyCommand /nonexistent"),
    );
    cut(&d, "main:1");
    cut(&d, "main:2");
    host_ok(&d, "host-a", false);
    d.lab.h.stop_tmux("host-a");
    let log = d.lab.h.path("host-a").join("sshd.log");
    let logins = || {
        std::fs::read_to_string(&log)
            .expect("sshd.log")
            .matches("Accepted ")
            .count()
    };
    let before = logins();
    std::fs::write(d.lab.h.ssh_config(), &good).expect("write");
    host_ok(&d, "host-a", true);
    // both views try once, end after their login and wait again
    for at in ["main:1", "main:2"] {
        d.wait_within(10, &["capture-pane", "-p", "-t", at], |t| {
            t.contains("no tmux server answers there")
        });
    }
    std::thread::sleep(std::time::Duration::from_secs(5)); // sleep: two views starting each other again did so about once a second
    // the service's own connection, and one login of each view
    assert!(
        logins() - before <= 3,
        "{}",
        std::fs::read_to_string(&log).expect("sshd.log")
    );
    for at in ["main:1", "main:2"] {
        assert_eq!(
            d.here(&["display-message", "-p", "-t", at, "#{@daneel_view_wait}"])
                .trim(),
            "host-a",
            "{at}"
        );
    }
}

/// Audit of r1b-2c (low): a view the service started that finds its pane again starts that view as one the service started still (BatchMode,
/// and its login starts what such a view starts), not as one the person started: respawn-pane gives the new process tmux's environment, not
/// the old view's.
#[test]
fn a_view_found_again_is_still_one_the_service_started() {
    let Some(d) = Desk::new("oauto") else { return };
    let _service = d.lab.service();
    let id = "5f0c2a1e-0000-4000-8000-000000000002";
    d.lab.h.tmux(
        "host-a",
        &["set-option", "-p", "-t", "main:1", "@claude_session", id],
    );
    daneel_lab::until(
        "the service lists the agent's session",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(100),
        || {
            let o = d.lab.daneel(&["ls", "--json"]).output().expect("daneel ls");
            let said = String::from_utf8_lossy(&o.stdout).into_owned();
            // the service's own listing: `ls` asks the hosts itself while the service has not heard every one yet, and a view opened
            // then keeps no keys, rightly (1 Jan: 2 of 20 rounds)
            if said.contains(id) && said.contains("\"source\":\"service\"") {
                Ok(())
            } else {
                Err(said)
            }
        },
    );
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    d.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "main:1",
            "#{@daneel_view_agent}",
        ],
        |t| t == id,
    );
    let good = std::fs::read_to_string(d.lab.h.ssh_config()).expect("read");
    ssh_config_now(
        &d,
        &good.replace("ProxyCommand ", "ProxyCommand /nonexistent"),
    );
    cut(&d, "main:1");
    host_ok(&d, "host-a", false);
    // its tmux there starts again meanwhile, the agent in another window
    d.lab.h.stop_tmux("host-a");
    d.lab.h.start_tmux("host-a");
    d.lab.h.tmux(
        "host-a",
        &[
            "new-window",
            "-d",
            "-t",
            "main:3",
            "printf 'BACK AGAIN'; exec cat",
        ],
    );
    d.lab.h.tmux(
        "host-a",
        &["set-option", "-p", "-t", "main:3", "@claude_session", id],
    );
    std::fs::write(d.lab.h.ssh_config(), &good).expect("write");
    // the service starts it (DANEEL_VIEW_AUTO=first), it finds the agent's pane and starts that view in its place
    d.sees_after_looking(0, "BACK AGAIN");
    let pid = d.here(&["display-message", "-p", "-t", "main:1", "#{pane_pid}"]);
    let env = std::fs::read(format!("/proc/{}/environ", pid.trim())).expect("environ");
    assert!(
        env.split(|b| *b == 0)
            .any(|v| v == b"DANEEL_VIEW_AUTO=first"),
        "{}",
        String::from_utf8_lossy(&env).replace('\0', " ")
    );
}

/// Panel item 5: Mark seen and Rename… of another machine's pane, from the panel, over the person's own ssh (never the service's key): host-b's
/// own tmux has it, and the name as it was typed.
#[test]
fn the_panel_marks_seen_and_renames_another_machines_pane() {
    let Some(d) = Desk::new("oseen") else { return };
    let _service = d.lab.service();
    d.lab
        .h
        .tmux("host-b", &["rename-window", "-t", "main:1", "mine"]);
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "done"],
    );
    d.lab.wait("it is done", |v| {
        v.get("counts")
            .and_then(|c| c.get("done"))
            .and_then(daneel_json::Value::as_i64)
            == Some(1)
    });
    d.here(&[
        "new-window",
        "-t",
        "main:5",
        env!("CARGO_BIN_EXE_daneel"),
        "panel",
    ]);
    // the one that is done is the first row, under NEED YOU; renamed first: once seen, a pane that runs no agent is no row (as here)
    d.out.press_when("lab:0", "NEED YOU", &["Home"]);
    d.out.press_when("lab:0", "host-b 1 mine", &["."]);
    d.out.press_when("lab:0", "Rename…", &["r"]);
    d.out.press_when("lab:0", "rename 1 mine", &["C-u"]);
    // `\;`: tmux ends a command at any word that ends in `;`, send-keys -l's too (measured)
    d.out
        .press_when("lab:0", "rename 1 mine", &["-l", r"#{pid} x\;"]);
    d.out.press_when("lab:0", "#{pid} x;", &["Enter"]);
    d.sees(0, "renamed");
    let name = d.lab.h.tmux(
        "host-b",
        &["display-message", "-p", "-t", "main:1", "#{window_name}"],
    );
    assert_eq!(
        name.trim_end_matches('\n'),
        "#{pid} x;",
        "host-b's own tmux, as typed"
    );
    d.out.press_when("lab:0", "host-b 1 #{pid} x;", &["Home"]);
    d.out.press_when("lab:0", "host-b 1 #{pid} x;", &["."]);
    d.out.press_when("lab:0", "Mark seen", &["x"]);
    d.sees(0, "seen: it no longer waits");
    let claude = d.lab.h.tmux(
        "host-b",
        &["display-message", "-p", "-t", "main:1", "#{@claude}"],
    );
    assert_eq!(claude.trim(), "idle", "host-b's own tmux");
}

/// The row of host-b's main:1 under host-b's name, as an agent's with no state.
// three spaces before it: the preview's title says "host-b 1 x'$(x)" (the test once took that for the row); an idle row shows the title after it
const AGENT_ROW: &str = "   1 x'$(x) #{pid}";

/// Panel release check F2: a pane that runs an agent stays a row once its done is seen (no state, out of NEED YOU), so that its view can still be
/// closed from the row menu; before, seen unset its state and the row went, Close view with it. The agent is one by its name as tmux reads it
/// (argv[0]: measured on 3.8a, `exec -a claude bash` shows `claude`; coreutils programs are one program that goes by argv[0], and end).
#[test]
fn a_seen_agent_stays_a_row_and_its_view_closes_from_it() {
    let Some(d) = Desk::new("oagent") else { return };
    d.no_agent(&[
        ("host-a", "main:0"),
        ("host-a", "main:1"),
        ("host-b", "main:0"),
    ]);
    let _service = d.lab.service();
    d.lab.h.tmux(
        "host-b",
        &[
            "respawn-pane",
            "-k",
            "-t",
            "main:1",
            r#"printf 'THIS IS host-b'; exec bash -c 'exec -a claude bash -c "while :; do sleep 1; done"'"#,
        ],
    );
    let of = |f: &str| {
        let t = d
            .lab
            .h
            .tmux("host-b", &["display-message", "-p", "-t", "main:1", f]);
        t.trim().to_owned()
    };
    daneel_lab::until(
        "the agent runs",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
        || {
            let c = of("#{pane_current_command}");
            if c == "claude" { Ok(()) } else { Err(c) }
        },
    );
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "done"],
    );
    let done = |n: i64| {
        move |v: &daneel_json::Value| {
            v.get("counts")
                .and_then(|c| c.get("done"))
                .and_then(daneel_json::Value::as_i64)
                == Some(n)
        }
    };
    d.lab.wait("it is done", done(1));
    d.here(&[
        "new-window",
        "-t",
        "main:5",
        env!("CARGO_BIN_EXE_daneel"),
        "panel",
    ]);
    // the one row under NEED YOU; once seen, the one row of all (no other pane here or there runs an agent)
    d.out.press_when("lab:0", "NEED YOU", &["Home"]);
    d.out.press_when("lab:0", "host-b 1 x'$(x)", &["."]);
    d.out.press_when("lab:0", "Mark seen", &["x"]);
    d.sees(0, "seen: it no longer waits");
    assert_eq!(
        of("#{@claude}"),
        "idle",
        "host-b's own tmux: its agent's still"
    );
    d.lab.wait("seen", done(0));
    // listed still, under its host and not NEED YOU, with no state
    let row = || {
        daneel_lab::until(
            "the row without a state",
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(20),
            || {
                let t = d.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
                // the row under host-b's name (the preview's title says "host-b 1 x'$(x)" too: the test once took that for the row)
                let row = t.lines().find(|l| l.contains(AGENT_ROW)).unwrap_or("");
                if !t.contains("NEED YOU") && !row.is_empty() && !row.contains("done") {
                    Ok(())
                } else {
                    Err(t)
                }
            },
        )
    };
    row();
    // its view (a view shown is seen there too, by the agent's hook: it had no done left to lose), then closed from the row menu
    d.here(&["select-window", "-t", "main:0"]);
    d.open("host-b");
    d.sees(0, "THIS IS host-b");
    d.here(&["select-window", "-t", "main:5"]);
    row();
    // the view's tab moved the list under the cursor (model.rs SLID): the first key may only say so, and then the next is meant. Pressed at
    // most once more (audit: a second press while the capture was old closed the menu the first one opened)
    d.out.press_when("lab:0", AGENT_ROW, &["Home"]);
    d.out.press_when("lab:0", AGENT_ROW, &["."]);
    let first = daneel_lab::until(
        "the row menu, or the slide said",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(20),
        || {
            let t = d.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
            if t.contains("Close view") || t.contains("press again for this one") {
                Ok(t)
            } else {
                Err(t)
            }
        },
    );
    if !first.contains("Close view") {
        d.out
            .press_when("lab:0", "press again for this one", &["."]);
        d.sees(0, "Close view");
    }
    d.out.press_when("lab:0", "Close view", &["X"]);
    d.no_view("host-b");
}

/// Item 14 landing B (10:45): `u` undoes another machine's rename and seen from the panel, through its agent's retitle, unrename and unseen
/// over the person's own login; against an agent of before (no retitle) it renames as before and has nothing to undo.
#[test]
fn u_undoes_another_machines_rename_and_seen() {
    let Some(d) = Desk::new("oundo") else { return };
    // the done row alone: a row of the lab's fake agent drawn before it would keep the selection
    d.no_agent(&[
        ("host-a", "main:0"),
        ("host-a", "main:1"),
        ("host-b", "main:0"),
    ]);
    let _service = d.lab.service();
    d.lab
        .h
        .tmux("host-b", &["rename-window", "-t", "main:1", "mine"]);
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "done"],
    );
    d.lab.wait("it is done", |v| {
        v.get("counts")
            .and_then(|c| c.get("done"))
            .and_then(daneel_json::Value::as_i64)
            == Some(1)
    });
    let there = |f: &str| {
        d.lab
            .h
            .tmux("host-b", &["display-message", "-p", "-t", "main:1", f])
            .trim_end_matches('\n')
            .to_owned()
    };
    d.here(&[
        "new-window",
        "-t",
        "main:5",
        env!("CARGO_BIN_EXE_daneel"),
        "panel",
    ]);
    // renamed, then u: its name back, its own automatic-rename still off (rename-window had set it)
    d.out.press_when("lab:0", "NEED YOU", &["Home"]);
    d.out.press_when("lab:0", "✓ host-b 1 mine", &["."]);
    d.out.press_when("lab:0", "Rename…", &["r"]);
    d.out.press_when("lab:0", "rename 1 mine", &["C-u"]);
    d.out.press_when("lab:0", "rename 1 mine", &["-l", "new"]);
    d.out.press_when("lab:0", "rename 1 mine › new", &["Enter"]);
    d.sees(0, "renamed");
    assert_eq!(there("#{window_name}"), "new");
    d.out.press_when("lab:0", "renamed", &["u"]);
    d.sees(0, "undone: mine again");
    assert_eq!(there("#{window_name}"), "mine");
    assert_eq!(
        d.lab
            .h
            .tmux(
                "host-b",
                &["show-options", "-w", "-t", "main:1", "automatic-rename"]
            )
            .trim(),
        "automatic-rename off"
    );
    // seen, then u: done again there (the row's program, cat, still in front)
    // the row, done, by its mark: "host-b 1 mine" is in the preview's title too, which stays while the row is gone (a pane that runs no agent
    // is a row only while done, so between seen and the service's next answer after u there is none; 8 of 40 slowed rounds sent `.` then)
    d.out.press_when("lab:0", "✓ host-b 1 mine", &["."]);
    d.out.press_when("lab:0", "Mark seen", &["x"]);
    d.sees(0, "seen: it no longer waits");
    assert_eq!(there("[#{@claude}]"), "[idle]");
    d.out.press_when("lab:0", "no longer waits", &["u"]);
    d.sees(0, "undone: done again");
    let undone = std::time::Instant::now();
    assert_eq!(there("[#{@claude}]"), "[done]");
    // the service's answer from a poll begun before the undo says it seen, and takes the row away for a while: the menu opened meanwhile went
    // with it (traced, 5 of 12 slowed rounds: the row gone 30 ms after `.`, back 500 ms later). Its first answer since the undo, done, first.
    d.lab.wait("an answer since the undo", |v| {
        let fresh = v
            .get("hosts")
            .and_then(daneel_json::Value::as_array)
            .is_some_and(|hs| {
                hs.iter().any(|h| {
                    h.get("host").and_then(daneel_json::Value::as_str) == Some("host-b")
                        && h.get("age_ms")
                            .and_then(daneel_json::Value::as_i64)
                            .is_some_and(|a| {
                                u128::try_from(a).unwrap_or(u128::MAX)
                                    < undone.elapsed().as_millis()
                            })
                })
            });
        fresh
            && v.get("counts")
                .and_then(|c| c.get("done"))
                .and_then(daneel_json::Value::as_i64)
                == Some(1)
    });
    // an agent of before, that has no retitle: renamed with rename, nothing to undo (put in place atomically: the service polls meanwhile)
    let bin = d.lab.h.path("host-b").join("bin");
    std::fs::copy(bin.join("daneel-agent"), bin.join("daneel-agent.real")).expect("cp");
    let wrapper = format!(
        "#!/bin/sh\ncase \"$1\" in retitle) echo 'ERR unknown_verb'; exit 2 ;; esac\nexec sh {} \"$@\"\n",
        bin.join("daneel-agent.real").display()
    );
    daneel_lab::write_program(&bin.join("daneel-agent.next"), &wrapper);
    std::fs::rename(bin.join("daneel-agent.next"), bin.join("daneel-agent")).expect("mv");
    d.out.press_when("lab:0", "✓ host-b 1 mine", &["."]);
    d.out.press_when("lab:0", "Rename…", &["r"]);
    d.out.press_when("lab:0", "rename 1 mine", &["C-u"]);
    d.out
        .press_when("lab:0", "rename 1 mine", &["-l", "before"]);
    d.out
        .press_when("lab:0", "rename 1 mine › before", &["Enter"]);
    d.sees(0, "renamed");
    assert_eq!(there("#{window_name}"), "before");
    d.out.press_when("lab:0", "renamed", &["u"]);
    d.sees(0, "nothing to undo");
    assert_eq!(there("#{window_name}"), "before");
}

/// The verbs that host's agent runs from now on, as it runs them: the preview's `history` apart from the service's `snapshot`. sshd's log is no
/// count of them: measured, a login at every half second before the panel opened in one test's lab (three windows made on host-b) and none
/// over 3 s in a quiet one, where the service's polls ride the connection it holds.
fn verbs(d: &Desk, host: &str) -> impl Fn(&str) -> usize {
    let bin = d.lab.h.path(host).join("bin");
    let real = bin.join("daneel-agent.real");
    // the service polls meanwhile: never a moment with no agent there, or one that cannot run (re-audit)
    std::fs::copy(bin.join("daneel-agent"), &real).expect("cp");
    let log = d.lab.h.path(host).join("verbs");
    let wrapper = format!(
        "#!/bin/sh\necho \"$1\" >>{}\nexec sh {} \"$@\"\n",
        log.display(),
        real.display()
    );
    let next = bin.join("daneel-agent.next");
    daneel_lab::write_program(&next, &wrapper);
    std::fs::rename(&next, bin.join("daneel-agent")).expect("mv");
    move |verb| {
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .filter(|l| *l == verb)
            .count()
    }
}

/// Panel item 6: the preview of another machine's pane, over the person's own ssh: what it shows, once each time it is chosen (one call, not
/// one at every half second as this machine's are looked at again).
#[test]
fn the_panel_previews_another_machines_pane_once_when_chosen() {
    let Some(d) = Desk::new("opeek") else { return };
    let _service = d.lab.service();
    d.lab.h.tmux(
        "host-b",
        &[
            "respawn-pane",
            "-k",
            "-t",
            "main:1",
            &d.lab.h.as_agent("host-b", "printf 'PEEK MARK 42'; cat"),
        ],
    );
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "done"],
    );
    d.lab.wait("it is done", |v| {
        v.get("counts")
            .and_then(|c| c.get("done"))
            .and_then(daneel_json::Value::as_i64)
            == Some(1)
    });
    let asked = verbs(&d, "host-b");
    d.here(&[
        "new-window",
        "-t",
        "main:5",
        env!("CARGO_BIN_EXE_daneel"),
        "panel",
    ]);
    // the one that is done is the first row, under NEED YOU
    d.out.press_when("lab:0", "NEED YOU", &["Home"]);
    let t = d.sees(0, "PEEK MARK 42");
    assert!(t.contains("as it was when chosen"), "{t}");
    assert_eq!(asked("history"), 1, "one call for the choice (audit)");
    std::thread::sleep(std::time::Duration::from_secs(3)); // sleep: looked at again, it would be asked once at every half second
    assert_eq!(asked("history"), 1);
}

/// Panel item 6, audit: rows stepped over are not asked for, only the one the selection stays on (each would be an ssh).
#[test]
fn stepping_over_rows_asks_for_none_of_them() {
    let Some(d) = Desk::new("opeekstep") else {
        return;
    };
    let _service = d.lab.service();
    for (w, says) in [
        ("main:1", "ROW ONE"),
        ("main:2", "ROW TWO"),
        ("main:3", "ROW THREE"),
    ] {
        let run = d.lab.h.as_agent("host-b", &format!("printf '{says}'; cat"));
        if w == "main:1" {
            d.lab
                .h
                .tmux("host-b", &["respawn-pane", "-k", "-t", w, &run]);
        } else {
            d.lab.h.tmux("host-b", &["new-window", "-d", "-t", w, &run]);
        }
        d.lab
            .h
            .tmux("host-b", &["set-option", "-p", "-t", w, "@claude", "done"]);
    }
    d.lab.wait("three done", |v| {
        v.get("counts")
            .and_then(|c| c.get("done"))
            .and_then(daneel_json::Value::as_i64)
            == Some(3)
    });
    let asked = verbs(&d, "host-b");
    // a settle of 3 s, not 250 ms (a testkit build reads it): the two steps below are two tmux calls, and on a loaded machine the second came
    // more than 250 ms after the first, so the row between was held long enough to be asked for, as it should (red in 1 of 19 gates)
    d.here(&[
        "new-window",
        "-t",
        "main:5",
        "-e",
        "DANEEL_LAB_SETTLE_MS=3000",
        env!("CARGO_BIN_EXE_daneel"),
        "panel",
    ]);
    // three choices within a few milliseconds: the last one stays
    // the first row, answered; then two steps a moment apart (two tmux calls, each its own read: re-audit, one call's keys came as one batch,
    // and no row was stepped over): the row between is never asked for, the last one is
    // each answer comes 3 s after its choice, then an ssh: more than the lab's 5 s waits on a loaded machine
    let after_settle = |what: &str, pred: &dyn Fn(&str) -> bool| {
        daneel_lab::until(
            what,
            std::time::Duration::from_secs(15),
            std::time::Duration::from_millis(50),
            || {
                let t = d.out.ok(&["capture-pane", "-p", "-t", "lab:0"]);
                if pred(&t) { Ok(t) } else { Err(t) }
            },
        )
    };
    let chosen = std::time::Instant::now();
    d.out.press_when("lab:0", "NEED YOU", &["Home"]);
    after_settle("the first row's answer", &|t| t.contains("ROW ONE"));
    // the settle above was taken (a build that ignored it would be back at 250 ms, and this test at its old odds)
    assert!(
        chosen.elapsed() >= std::time::Duration::from_millis(2900),
        "the first answer came {:?} after its choice: the lab's settle time was not taken",
        chosen.elapsed()
    );
    assert_eq!(asked("history"), 1);
    d.out.press_when("lab:0", "ROW ONE", &["Down"]);
    d.out.press_when("lab:0", "NEED YOU", &["Down"]);
    after_settle("the last row's answer", &|t| {
        t.contains("ROW THREE") && !t.contains("ROW ONE")
    });
    std::thread::sleep(std::time::Duration::from_secs(1)); // sleep: a third ask would follow the last one's answer
    assert_eq!(asked("history"), 2, "the row stepped over was asked for");
}

/// Panel item 6, audit: a host that refuses the person's own login is asked once in the panel's run, not once for each of its rows chosen (sshd
/// holds failed logins against the address, OpenSSH 10 PerSourcePenalties); the preview says so.
#[test]
fn a_host_that_refused_the_preview_is_not_asked_again() {
    let Some(d) = Desk::new("opeekno") else {
        return;
    };
    let _service = d.lab.service();
    for w in ["main:1", "main:2"] {
        if w == "main:2" {
            d.lab.h.tmux(
                "host-b",
                &[
                    "new-window",
                    "-d",
                    "-t",
                    w,
                    &d.lab.h.as_agent("host-b", "cat"),
                ],
            );
        }
        d.lab
            .h
            .tmux("host-b", &["set-option", "-p", "-t", w, "@claude", "done"]);
    }
    d.lab.wait("both done", |v| {
        v.get("counts")
            .and_then(|c| c.get("done"))
            .and_then(daneel_json::Value::as_i64)
            == Some(2)
    });
    // a login of the panel's is refused, a user host-b does not have, and only the panel's (OWN_ONLY: under load the service makes a new
    // connection too and reads the edited file: 2 refused logins, measured in item 5's test of the same shape)
    let good = std::fs::read_to_string(d.lab.h.ssh_config()).expect("read");
    std::fs::write(d.lab.h.ssh_config(), format!("{OWN_ONLY}{good}")).expect("write");
    d.here(&[
        "new-window",
        "-t",
        "main:5",
        "env",
        "DANEEL_LAB_OWN=1",
        env!("CARGO_BIN_EXE_daneel"),
        "panel",
    ]);
    d.out.press_when("lab:0", "NEED YOU", &["Home"]);
    d.sees(0, "not asked again in this panel");
    d.out.press_when("lab:0", "not asked again", &["Down"]);
    d.sees(0, "host-b refused your login");
    d.out
        .press_when("lab:0", "host-b refused your login", &["Up"]);
    std::thread::sleep(std::time::Duration::from_secs(1)); // sleep: a second ask would come a quarter second after the choice
    let log = std::fs::read_to_string(d.lab.h.path("host-b").join("sshd.log")).expect("sshd.log");
    // sshd may also log "Connection closed by invalid user nobody-here" for the same login
    assert_eq!(log.matches("Invalid user nobody-here").count(), 1, "{log}");
}

/// A login the host refused is never tried again by itself: sshd holds failed logins against the address (OpenSSH 10 PerSourcePenalties),
/// which would hold back the person's own ssh too (coordinator 07:45). The tab says so and waits for r.
#[test]
fn a_refused_login_is_not_tried_again_by_itself() {
    let Some(d) = Desk::new("orefused") else {
        return;
    };
    let _service = d.lab.service();
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    let good = std::fs::read_to_string(d.lab.h.ssh_config()).expect("read");
    assert!(good.contains("/client_key"), "{good}");
    unreachable_now(&d, &good.replace("/client_key", "/no_such_key"));
    let t = d.sees_after_looking(0, "refused the SSH login");
    assert!(t.contains("not by itself"), "{t}");
    host_ok(&d, "host-a", false);
    std::fs::write(d.lab.h.ssh_config(), &good).expect("write");
    host_ok(&d, "host-a", true);
    std::thread::sleep(std::time::Duration::from_secs(2)); // sleep: a retry would follow the service's good answer within a poll (500 ms here)
    let t = d.sees(0, "refused the SSH login");
    assert!(!t.contains("THIS IS host-a"), "{t}");
    assert_eq!(
        d.here(&[
            "display-message",
            "-p",
            "-t",
            "main:1",
            "#{@daneel_view_wait}"
        ])
        .trim(),
        ""
    );
}

/// The guard that keeps a pane of the person's safe (coordinator 09:00): a view found again starts again only in a pane that was started as
/// that view. A `daneel view` typed in the person's shell finds its pane, and the shell stays: the pane says why.
#[test]
fn a_pane_not_started_as_the_view_is_not_started_again() {
    let Some(d) = Desk::new("ononview") else {
        return;
    };
    let _service = d.lab.service();
    let id = "5f0c2a1e-0000-4000-8000-000000000002";
    d.lab.h.tmux(
        "host-a",
        &["set-option", "-p", "-t", "main:1", "@claude_session", id],
    );
    daneel_lab::until(
        "the service lists the agent's session",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(100),
        || {
            let o = d.lab.daneel(&["ls", "--json"]).output().expect("daneel ls");
            let said = String::from_utf8_lossy(&o.stdout).into_owned();
            // the service's own listing: `ls` asks the hosts itself while the service has not heard every one yet, and a view opened
            // then keeps no keys, rightly (1 Jan: 2 of 20 rounds)
            if said.contains(id) && said.contains("\"source\":\"service\"") {
                Ok(())
            } else {
                Err(said)
            }
        },
    );
    let shell = d.here(&[
        "display-message",
        "-p",
        "-t",
        "main:0",
        "#{pane_start_command}",
    ]);
    let line = format!(
        "{} view host-a {} {}",
        env!("CARGO_BIN_EXE_daneel"),
        d.server("host-a").trim(),
        d.pane("host-a")
    );
    d.type_line(&line);
    d.sees(0, "THIS IS host-a");
    d.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "main:0",
            "#{@daneel_view_agent}",
        ],
        |t| t == id,
    );
    d.lab.h.stop_tmux("host-a");
    d.sees(0, "its tmux has ended");
    d.lab.h.start_tmux("host-a");
    d.lab.h.tmux(
        "host-a",
        &[
            "new-window",
            "-d",
            "-t",
            "main:3",
            "printf 'BACK AGAIN'; exec cat",
        ],
    );
    d.lab.h.tmux(
        "host-a",
        &["set-option", "-p", "-t", "main:3", "@claude_session", id],
    );
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    d.out.press_when("lab:0", "r tries again", &["r"]);
    let t = d.sees_after_looking(0, "found again, not shown in this pane");
    assert!(t.contains("not started as that view"), "{t}");
    assert_eq!(
        d.here(&[
            "display-message",
            "-p",
            "-t",
            "main:0",
            "#{pane_start_command}"
        ]),
        shell,
        "the shell's pane was not started again"
    );
    assert_eq!(
        d.here(&["display-message", "-p", "-t", "main:0", "#{@daneel_target}"])
            .trim(),
        ""
    );
}

/// Two views in one tab: the one found again does not take the tab's target, which is the other's (audit).
#[test]
fn the_other_view_of_a_tab_keeps_its_target() {
    let Some(d) = Desk::new("otwo") else { return };
    let _service = d.lab.service();
    daneel_lab::until(
        "the service lists host-b's window",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(100),
        || {
            let o = d.lab.daneel(&["ls", "--json"]).output().expect("daneel ls");
            let said = String::from_utf8_lossy(&o.stdout).into_owned();
            if said.contains("\"host\":\"host-b\",\"ok\":true") {
                Ok(())
            } else {
                Err(said)
            }
        },
    );
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    let target = d.here(&["display-message", "-p", "-t", "main:1", "#{@daneel_target}"]);
    let daneel = env!("CARGO_BIN_EXE_daneel");
    let (server, pane) = (d.server("host-b"), d.pane("host-b"));
    let b = d.here(&[
        "split-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        "main:1",
        daneel,
        "view",
        "host-b",
        server.trim(),
        &pane,
    ]);
    let b = b.trim();
    d.here(&["select-pane", "-t", b]);
    d.sees(0, "THIS IS host-b");
    d.wait(
        &["display-message", "-p", "-t", b, "#{@daneel_view_where}"],
        |t| t.starts_with("main:"),
    );
    let place = d.here(&["display-message", "-p", "-t", b, "#{@daneel_view_where}"]);
    let name = place.trim().trim_start_matches("main:").to_owned();
    d.lab.h.stop_tmux("host-b");
    d.sees(0, "its tmux has ended");
    by_r_only(&d, b);
    d.lab.h.start_tmux("host-b");
    // the place it was, `x'$(x) #{pid}`, given as tmux expands a name
    let given = name.replace('#', "##");
    d.lab.h.tmux(
        "host-b",
        &[
            "new-window",
            "-d",
            "-t",
            "main:4",
            "-n",
            &given,
            "printf 'B AGAIN'; exec cat",
        ],
    );
    std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
    d.out.press_when("lab:0", "r tries again", &["r"]);
    d.sees(0, "B AGAIN");
    assert_eq!(
        d.here(&["display-message", "-p", "-t", "main:1", "#{@daneel_target}"]),
        target,
        "the tab's target is host-a's still"
    );
    let started = d.here(&["display-message", "-p", "-t", b, "#{pane_start_command}"]);
    assert!(started.contains(" view host-b "), "{started}");
}

/// By the place where the pane had no agent: one window of that name in that session there is the one; two are none (audit: no e2e of either).
/// A name ending in `;`, which tmux takes for the end of a command when it is the last word, is kept whole (audit: `b;` was kept as `b`).
#[test]
fn a_view_finds_its_pane_again_by_its_place_and_only_one() {
    let Some(d) = Desk::new("oplace") else { return };
    // tmux ends a command at a word that ends in `;` (measured: at any word, not only the last), so escaped as daneel_transport::last_arg does
    d.lab
        .h
        .tmux("host-b", &["rename-window", "-t", "main:1", r"b\;"]);
    let _service = d.lab.service();
    daneel_lab::until(
        "the service lists host-b's window",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(100),
        || {
            let o = d.lab.daneel(&["ls", "--json"]).output().expect("daneel ls");
            let said = String::from_utf8_lossy(&o.stdout).into_owned();
            if said.contains("\"window_name\":\"b;\"") {
                Ok(())
            } else {
                Err(said)
            }
        },
    );
    d.open("host-b");
    d.sees(0, "THIS IS host-b");
    d.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "main:1",
            "#{@daneel_view_where}",
        ],
        |t| t == "main:b;",
    );
    let again = |windows: &[&str]| {
        d.lab.h.stop_tmux("host-b");
        d.sees(0, "its tmux has ended");
        by_r_only(&d, "main:1");
        d.lab.h.start_tmux("host-b");
        for (i, says) in windows.iter().enumerate() {
            let at = format!("main:{}", i + 4);
            let says = d.lab.h.as_agent("host-b", &format!("printf '{says}'; cat"));
            d.lab.h.tmux(
                "host-b",
                &["new-window", "-d", "-t", &at, "-n", r"b\;", &says],
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a tab view takes no key in its first second (DEAF, tab.rs)
        d.out.press_when("lab:0", "r tries again", &["r"]);
    };
    again(&["SAME PLACE"]);
    d.sees(0, "SAME PLACE");
    again(&["ONE", "TWO"]);
    let t = d.sees_after_looking(0, "view of host-b: not found");
    assert!(t.contains("r tries again"), "{t}");
}

#[test]
fn enter_in_the_panel() {
    let Some(d) = Desk::new("openter") else {
        return;
    };
    let _service = d.lab.service();
    d.lab.wait("both", served);
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "ask"],
    );
    d.lab.wait("it asks", |v| {
        v.get("counts")
            .and_then(|c| c.get("blocked"))
            .and_then(daneel_json::Value::as_i64)
            == Some(1)
    });
    // The gate on 3.8a once showed client 0's panel still open 5 s after its ⏎, with nothing to tell whether the panel got the key, ended, or
    // ended with the client left elsewhere (0 of 44 runs here, 24 of them under 8× load). Each popup's script now says in panel.log which client
    // it started for and how the panel ended, and the last wait prints that and where every client is.
    let log = d.out.root().join("panel.log");
    let script = d.out.root().join("panel.sh");
    std::fs::write(
        &script,
        format!(
            "echo \"start $DANEEL_CLIENT\" >>{1}\n{0} panel\necho \"rc $? $DANEEL_CLIENT\" >>{1}\n",
            env!("CARGO_BIN_EXE_daneel"),
            log.display()
        ),
    )
    .expect("write");
    let popup = format!(
        "display-popup -E -w 90% -h 90% -e DANEEL_CLIENT=#{{client_name}} 'sh {}'",
        script.display()
    );
    d.here(&["bind-key", "g", "run-shell", "-C", &popup]);
    // what a failure says besides the screen: what the panels said in panel.log, and where every client is
    let why = |t: String| {
        let log = std::fs::read_to_string(&log).unwrap_or_default();
        let clients = d.here(&[
            "list-clients",
            "-F",
            "#{client_name} #{session_name}:#{window_index} #{window_name} #{pane_current_command}",
        ]);
        format!("{t:?}; panel.log: {log:?}; clients: {clients:?}")
    };
    d.here(&["new-session", "-d", "-s", "b", "exec /bin/sh"]);
    d.attach(1, "b");
    // The second of two people, though it was the first who did something last.
    d.press(1, &["C-b", "g"]);
    d.sees(1, "host-b");
    d.filtered(1);
    d.press(0, &["x"]);
    d.open_from_panel(1, "THIS IS host-", &|t| t);
    let tabs = d.tabs();
    assert!(
        tabs.iter().any(|t| t == "b host-b host-b") && tabs.len() == 3,
        "{tabs:?}"
    );
    // From the other one's session it is the same tab, where it is.
    d.press(0, &["C-b", "g"]);
    d.sees(0, "host-b");
    d.filtered(0);
    d.open_from_panel(0, "THIS IS host-b", &why);
    assert_eq!(d.tabs().len(), 3);
}

/// View only (board 45): `v` in the panel on another machine's row opens a view whose client there is read-only: what is typed reaches nothing
/// and tmux there says so; `i` opens it again, in the same tab, as a view to type into.
/// Peek (board 45): `daneel peek`, what the panel's ␣ runs in a popup, shows another machine's pane live and read-only; Escape closes it with
/// nothing left there, v opens it View only, Enter opens it to type into (one tab for one pane, as ever).
#[test]
fn peek_shows_it_live_and_its_keys_close_or_open_it() {
    let Some(d) = Desk::new("opk") else { return };
    let line = format!(
        "clear; {} peek host-b {} {}; echo rc $?",
        env!("CARGO_BIN_EXE_daneel"),
        d.server("host-b").trim(),
        d.pane("host-b"),
    );
    let peek = |key: &str| {
        d.lab.h.press_when("here", "main:0", "$", &[&line, "Enter"]);
        d.sees(0, "THIS IS host-b");
        d.out.press_when("lab:0", "THIS IS host-b", &[key]);
        // the client is on the new tab by then: the pane that ran it is read
        d.wait(&["capture-pane", "-p", "-t", "main:0"], |t| {
            t.contains("rc 0")
        });
        // the peek's session and its sinks gone; the tab's view, the one left
        daneel_lab::until(
            "the peek gone",
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(10),
            || {
                let v = d.views("host-b");
                if only_the_tabs_view(&v) {
                    Ok(())
                } else {
                    Err(v)
                }
            },
        );
    };
    // live: a program there that writes what a file holds (send-keys there is refused while a read-only client is the newest, 3.8a)
    let live = d.lab.h.path("host-b/live");
    let program = format!(
        "printf 'THIS IS host-b'; while :; do [ -f {0} ] && cat {0} && rm -f {0}; sleep 0.05; done",
        live.display()
    );
    d.lab
        .h
        .tmux("host-b", &["respawn-pane", "-k", "-t", "main:1", &program]);
    d.lab.h.press_when("here", "main:0", "$", &[&line, "Enter"]);
    d.sees(0, "THIS IS host-b");
    std::fs::write(&live, "LIVE-1").expect("write");
    d.sees(0, "LIVE-1");
    // read-only: the terminal there echoes what reaches it
    d.out.press_when("lab:0", "LIVE-1", &["x", "y", "z"]);
    d.out.press_when("lab:0", "LIVE-1", &["Escape"]);
    d.sees(0, "rc 0");
    d.no_view("host-b");
    let there = d
        .lab
        .h
        .tmux("host-b", &["capture-pane", "-p", "-t", "main:1"]);
    assert!(!there.contains("xyz"), "{there}");
    assert!(
        d.tabs().iter().all(|t| !t.ends_with(" host-b")),
        "{:?}",
        d.tabs()
    );
    let views = || {
        let all = d.here(&[
            "list-panes",
            "-a",
            "-F",
            "#{@daneel_view_ro}|#{pane_start_command}",
        ]);
        all.lines()
            .filter(|l| l.contains(" view host-b "))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    peek("v");
    d.wait(
        &[
            "list-panes",
            "-a",
            "-F",
            "#{@daneel_view_ro}|#{pane_start_command}",
        ],
        |a| {
            a.lines()
                .any(|l| l.starts_with("1|") && l.contains(" view host-b "))
        },
    );
    assert_eq!(views().len(), 1, "{:?}", views());
    let tab = d.here(&[
        "list-panes",
        "-a",
        "-f",
        "#{m:* view host-b *,#{pane_start_command}}",
        "-F",
        "#{window_id}",
    ]);
    d.here(&["kill-window", "-t", tab.trim()]);
    d.here(&["select-window", "-t", "main:0"]);
    peek("Enter");
    d.wait(
        &[
            "list-panes",
            "-a",
            "-F",
            "#{@daneel_view_ro}|#{pane_start_command}",
        ],
        |a| {
            a.lines()
                .any(|l| l.starts_with("|") && l.contains(" view host-b "))
        },
    );
    assert_eq!(views().len(), 1, "{:?}", views());
}

/// Peek types: `daneel peek` sends the person's tmux prefix as the stop key (read from the server it runs in), and with an agent there `i`
/// lets the person's own keys through: `1` arrives, Esc arrives and Peek stays; the prefix makes it read-only again ("i types again"),
/// what is typed then reaches nothing, and Esc closes it with nothing left there and no tab made. Here Peek runs in a pane of the person's
/// tmux, which takes the first C-b as its own prefix: C-b C-b sends it on (tmux's send-prefix); in the panel's popup the key goes straight
/// to Peek.
#[test]
fn peek_types_into_an_agent_until_the_prefix() {
    let Some(d) = Desk::new("opktyp") else { return };
    // an agent as tmux names it (the lab's fake runs `printf …; cat`, and bash execs that last cat, which is then in front): a bash named
    // claude that waits, whose tty echoes what reaches it
    d.lab.h.tmux(
        "host-b",
        &[
            "respawn-pane",
            "-k",
            "-t",
            "main:1",
            "exec bash -c 'printf \"THIS IS host-b\"; exec -a claude bash -c \"while :; do sleep 100; done\"'",
        ],
    );
    daneel_lab::until(
        "claude in front there",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
        || {
            let c = d.lab.h.tmux(
                "host-b",
                &[
                    "display-message",
                    "-p",
                    "-t",
                    "main:1",
                    "#{pane_current_command}",
                ],
            );
            if c.trim() == "claude" { Ok(()) } else { Err(c) }
        },
    );
    let line = format!(
        "clear; {} peek host-b {} {}; echo rc $?",
        env!("CARGO_BIN_EXE_daneel"),
        d.server("host-b").trim(),
        d.pane("host-b"),
    );
    let there = || {
        d.lab
            .h
            .tmux("host-b", &["capture-pane", "-p", "-t", "main:1"])
            .replace("THIS IS host-b", "")
            .split_whitespace()
            .collect::<String>()
    };
    let reached = |want: &str| {
        daneel_lab::until(
            &format!("{want:?} there"),
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(10),
            || {
                let t = there();
                if t == want { Ok(()) } else { Err(t) }
            },
        )
    };
    d.lab.h.press_when("here", "main:0", "$", &[&line, "Enter"]);
    d.sees(0, "i types");
    d.out.press_when("lab:0", "i types", &["x"]);
    d.out.press_when("lab:0", "i types", &["i"]);
    d.sees(0, "C-b stops");
    d.out.press_when("lab:0", "C-b stops", &["1"]);
    reached("1");
    d.out.press_when("lab:0", "C-b stops", &["Escape"]);
    reached("1^[");
    assert!(
        !d.here(&["capture-pane", "-p", "-t", "main:0"])
            .contains("rc "),
        "Esc closed Peek"
    );
    d.out.press_when("lab:0", "C-b stops", &["C-b", "C-b"]);
    d.sees(0, "i types again");
    d.out.press_when("lab:0", "i types again", &["y"]);
    d.out.press_when("lab:0", "i types again", &["Escape"]);
    d.sees(0, "rc 0");
    d.no_view("host-b");
    assert_eq!(
        there(),
        "1^[",
        "only what was typed after i reached the pane"
    );
    assert!(
        d.tabs().iter().all(|t| !t.ends_with(" host-b")),
        "{:?}",
        d.tabs()
    );
}

/// Peek of this machine's pane types too, and its stop key is the person's prefix as their tmux has it now: with prefix C-a it is C-a (`1`
/// arrives, C-a makes it read-only, `y` then reaches nothing), with no prefix it is C-]. Peek runs in a pane of the person's tmux, whose own
/// prefix takes the first key: C-a C-b sends C-a on (tmux's built-in `C-b send-prefix` sends the prefix that is set); in the panel's popup
/// the key goes straight to Peek.
#[test]
fn peek_here_types_and_stops_by_the_prefix_tmux_has() {
    let Some(d) = Desk::with("opkhty", true) else {
        return;
    };
    d.here(&[
        "new-window",
        "-d",
        "-t",
        "main:2",
        "exec bash -c 'printf \"THIS IS here\"; exec -a claude bash -c \"while :; do sleep 100; done\"'",
    ]);
    d.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "main:2",
            "#{pane_current_command}",
        ],
        |c| c.trim() == "claude",
    );
    let pane = d.here(&["display-message", "-p", "-t", "main:2", "#{pane_id}"]);
    let line = format!(
        "clear; {} peek here {} {}; echo rc $?",
        env!("CARGO_BIN_EXE_daneel"),
        d.here(&["display-message", "-p", "#{pid}-#{start_time}"])
            .trim(),
        pane.trim().trim_start_matches('%'),
    );
    let reached = || {
        d.here(&["capture-pane", "-p", "-t", "main:2"])
            .replace("THIS IS here", "")
            .split_whitespace()
            .collect::<String>()
    };
    d.here(&["set-option", "-g", "prefix", "C-a"]);
    d.lab.h.press_when("here", "main:0", "$", &[&line, "Enter"]);
    d.sees(0, "i types");
    d.out.press_when("lab:0", "i types", &["i"]);
    d.sees(0, "C-a stops");
    d.out.press_when("lab:0", "C-a stops", &["1"]);
    d.wait(&["capture-pane", "-p", "-t", "main:2"], |t| t.contains('1'));
    d.out.press_when("lab:0", "C-a stops", &["C-a", "C-b"]);
    d.sees(0, "i types again");
    d.out.press_when("lab:0", "i types again", &["y"]);
    d.out.press_when("lab:0", "i types again", &["Escape"]);
    d.wait(&["capture-pane", "-p", "-t", "main:0"], |t| {
        t.contains("rc 0")
    });
    assert_eq!(
        reached(),
        "1",
        "only what was typed after i reached the pane"
    );
    // no prefix: C-]
    d.here(&["set-option", "-g", "prefix", "None"]);
    d.lab.h.press_when("here", "main:0", "$", &[&line, "Enter"]);
    d.sees(0, "i types");
    d.out.press_when("lab:0", "i types", &["i"]);
    d.sees(0, "C-] stops");
    d.out.press_when("lab:0", "C-] stops", &["2"]);
    d.wait(&["capture-pane", "-p", "-t", "main:2"], |t| t.contains('2'));
    d.out.press_when("lab:0", "C-] stops", &["C-]"]);
    d.sees(0, "i types again");
    d.out.press_when("lab:0", "i types again", &["Escape"]);
    d.wait(&["capture-pane", "-p", "-t", "main:0"], |t| {
        t.contains("rc 0")
    });
    assert_eq!(
        reached(),
        "12",
        "only what was typed after i reached the pane"
    );
}

/// The panel's ␣ (board 45): the panel goes and Peek's popup comes, its header and keys in its border; Escape closes it with nothing left
/// there, and from the next one Enter opens the pane in a tab.
#[test]
fn space_in_the_panel_peeks() {
    let Some(d) = Desk::new("opkp") else { return };
    d.no_agent(&[
        ("host-a", "main:0"),
        ("host-a", "main:1"),
        ("host-b", "main:0"),
    ]);
    let _service = d.lab.service();
    d.lab
        .h
        .tmux("host-b", &["rename-window", "-t", "main:1", "mine"]);
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "done"],
    );
    d.lab.wait("it is done", |v| {
        v.get("counts")
            .and_then(|c| c.get("done"))
            .and_then(daneel_json::Value::as_i64)
            == Some(1)
    });
    // a peek shows it, and shown is seen: done the first time, a row without its ✓ the second
    for (key, row) in [("Escape", "✓ host-b 1 mine"), ("Enter", "1 mine")] {
        if key == "Enter" {
            // the service has seen the first peek's seen: before the panel starts, which draws what it last heard (re-review: one poll later)
            d.lab.wait("seen", |v| {
                v.get("counts")
                    .and_then(|c| c.get("done"))
                    .and_then(daneel_json::Value::as_i64)
                    == Some(0)
            });
        }
        d.here(&[
            "new-window",
            "-t",
            "main:5",
            env!("CARGO_BIN_EXE_daneel"),
            "panel",
        ]);
        let panel = d.out.press_when("lab:0", row, &["Space"]);
        if key == "Enter" {
            assert!(!panel.contains("✓ host-b 1 mine"), "seen: {panel}");
        }
        // at this width the title keeps its keys whole, `esc` last, and leaves out "live, read-only" (release check N3: tmux cut it at
        // "v view only")
        d.sees(0, "peek host-b 1 mine · ⏎ open · v view only · esc");
        d.out.press_when("lab:0", "THIS IS host-b", &[key]);
        // the key closed the popup (the panel's window went before it)
        d.out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
            !t.contains("peek host-b")
        });
        if key == "Escape" {
            d.no_view("host-b");
            let state = ["display-message", "-p", "-t", "main:1", "#{@claude}"];
            assert_eq!(d.lab.h.tmux("host-b", &state), "idle", "seen by the peek");
            assert!(
                d.tabs().iter().all(|t| !t.ends_with(" host-b")),
                "{:?}",
                d.tabs()
            );
        }
    }
    d.wait(&["list-panes", "-a", "-F", "#{pane_start_command}"], |a| {
        a.lines().any(|l| l.contains(" view host-b "))
    });
}

/// A peek is gone from that server: of its sessions there only one view's is left, the tab's, and its View only sink (`_24`) if it has one;
/// nothing else of Daneel's, a session still ending (`_dnl_N_`, renamed) and a peek's sinks (`_25` … `_27`) neither (audit: an ending one
/// counted as nothing).
fn only_the_tabs_view(sessions: &str) -> bool {
    let ours: Vec<&str> = sessions
        .lines()
        .filter(|s| s.starts_with("_dnl_"))
        .collect();
    let views: Vec<&str> = ours
        .iter()
        .copied()
        .filter(|s| s[5..].bytes().all(|b| b.is_ascii_digit()) && s.len() > 5)
        .collect();
    let [view] = views[..] else { return false };
    let sink = format!("{view}_24");
    ours.iter().all(|s| *s == view || *s == sink)
}

#[test]
fn only_the_tabs_view_sees_what_is_still_there() {
    assert!(only_the_tabs_view("main\n_dnl_7\n_dnl_7_24\n"));
    assert!(only_the_tabs_view("_dnl_7\n"));
    for left in ["_dnl_9_", "_dnl_9", "_dnl_9_25", "_dnl_9_27_", "_dnl_7_25"] {
        let v = format!("_dnl_7\n_dnl_7_24\n{left}\n");
        assert!(!only_the_tabs_view(&v), "{left}");
    }
    assert!(!only_the_tabs_view("main\n"));
}

/// The tab menu's Peek runs `daneel peek @W`: what that tab shows, in Peek's popup on the client that chose it; a view's tab the pane of the
/// other machine (its @daneel_target), a tab of this machine its pane here.
#[test]
fn peek_of_a_tab_shows_what_it_shows() {
    let Some(d) = Desk::with("opkt", true) else {
        return;
    };
    d.here(&[
        "new-window",
        "-d",
        "-t",
        "main:2",
        "printf 'THIS IS here'; exec cat",
    ]);
    d.open("host-b");
    d.sees(0, "THIS IS host-b");
    let view = d.here(&[
        "list-panes",
        "-a",
        "-f",
        "#{m:* view host-b *,#{pane_start_command}}",
        "-F",
        "#{window_id}",
    ]);
    let local = d.here(&["display-message", "-p", "-t", "main:2", "#{window_id}"]);
    // a view's tab is named as its pill: the other machine's window, whose name is hostile (`x'$(x) #{pid}` there), drawn as it is
    let at = d.here(&[
        "display-message",
        "-p",
        "-t",
        view.trim(),
        "#{window_index}",
    ]);
    let theirs = format!("peek host-b {} x'$(x) #{{pid}}", at.trim());
    d.here(&["select-window", "-t", "main:0"]);
    let client = d.here(&["list-clients", "-F", "#{client_name}"]);
    for (tab, shows, title) in [
        (view.trim(), "THIS IS host-b", theirs.as_str()),
        (local.trim(), "THIS IS here", "peek here 2 "),
    ] {
        let line = format!(
            "clear; DANEEL_CLIENT={} {} peek {tab}; echo rc $?",
            client.trim(),
            env!("CARGO_BIN_EXE_daneel")
        );
        d.lab.h.press_when("here", "main:0", "$", &[&line, "Enter"]);
        d.sees(0, title);
        d.sees(0, shows);
        d.out.press_when("lab:0", shows, &["Escape"]);
        d.out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
            !t.contains(title)
        });
        d.wait(&["capture-pane", "-p", "-t", "main:0"], |t| {
            t.contains("rc 0")
        });
    }
    // the view tab's own view, and none of the peek's (its sinks go a moment after it: audit), on host-b; none here
    daneel_lab::until(
        "the peek gone there",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
        || {
            let v = d.views("host-b");
            if only_the_tabs_view(&v) {
                Ok(())
            } else {
                Err(v)
            }
        },
    );
    d.wait(&["list-sessions", "-F", "#{session_name}"], |s| {
        !s.contains("_dnl_")
    });
}

/// Peek of this machine's own pane: the built-in agent's peek, attached from inside a pane of that same tmux; Enter goes to the pane itself.
#[test]
fn peek_of_this_machines_pane_goes_to_it() {
    let Some(d) = Desk::with("opkh", true) else {
        return;
    };
    d.here(&[
        "new-window",
        "-d",
        "-t",
        "main:2",
        "printf 'THIS IS here'; exec cat",
    ]);
    let pane = d.here(&["display-message", "-p", "-t", "main:2", "#{pane_id}"]);
    // another pane in that window, the active one: a peek changes nothing there (audit: it selected the pane it showed)
    d.here(&["split-window", "-t", "main:2", "exec cat"]);
    let active = || d.here(&["display-message", "-p", "-t", "main:2", "#{pane_id}"]);
    let split = active();
    assert_ne!(split, pane);
    let line = format!(
        "clear; {} peek here {} {}; echo rc $?",
        env!("CARGO_BIN_EXE_daneel"),
        d.here(&["display-message", "-p", "#{pid}-#{start_time}"])
            .trim(),
        pane.trim().trim_start_matches('%'),
    );
    for key in ["Escape", "Enter"] {
        d.lab.h.press_when("here", "main:0", "$", &[&line, "Enter"]);
        d.sees(0, "THIS IS here");
        d.out.press_when("lab:0", "THIS IS here", &[key]);
        d.wait(&["list-sessions", "-F", "#{session_name}"], |s| {
            !s.contains("_dnl_")
        });
        if key == "Escape" {
            d.wait(&["capture-pane", "-p", "-t", "main:0"], |t| {
                t.contains("rc 0")
            });
            assert_eq!(d.here(&["list-clients", "-F", "#{window_index}"]), "0");
            assert_eq!(active(), split);
        }
    }
    d.wait(&["list-clients", "-F", "#{window_index}"], |w| {
        w.trim() == "2"
    });
    d.here(&["select-window", "-t", "main:0"]);
    d.sees(0, "rc 0");
}

#[test]
fn view_only_from_the_panel_types_nothing_until_i() {
    let Some(d) = Desk::new("olook") else { return };
    // the done row alone: a row of the lab's fake agent drawn before it would keep the selection
    d.no_agent(&[
        ("host-a", "main:0"),
        ("host-a", "main:1"),
        ("host-b", "main:0"),
    ]);
    let _service = d.lab.service();
    d.lab
        .h
        .tmux("host-b", &["rename-window", "-t", "main:1", "mine"]);
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "done"],
    );
    d.lab.wait("it is done", |v| {
        v.get("counts")
            .and_then(|c| c.get("done"))
            .and_then(daneel_json::Value::as_i64)
            == Some(1)
    });
    d.here(&[
        "new-window",
        "-t",
        "main:5",
        env!("CARGO_BIN_EXE_daneel"),
        "panel",
    ]);
    d.out.press_when("lab:0", "✓ host-b 1 mine", &["v"]);
    d.sees(0, "THIS IS host-b");
    let view = || {
        let all = d.here(&[
            "list-panes",
            "-a",
            "-F",
            "#{@daneel_view_ro}|#{pane_start_command}",
        ]);
        all.lines()
            .filter(|l| l.contains(" view "))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    // its start command is a view's as ever, which every finder of a view tab goes by (audit: a word in it hid the tab from all of them);
    // View only is the pane's option
    let one = view();
    assert!(
        one.len() == 1
            && one[0].starts_with("1|")
            && one[0].contains(" view host-b ")
            && !one[0].contains("read-only"),
        "{one:?}"
    );
    let clients = || {
        d.lab.h.tmux(
            "host-b",
            &["list-clients", "-F", "#{session_name} #{client_readonly}"],
        )
    };
    assert!(
        clients()
            .lines()
            .any(|l| l.starts_with("_dnl_") && l.ends_with(" 1")),
        "{}",
        clients()
    );
    d.out
        .press_when("lab:0", "THIS IS host-b", &["z", "q", "Enter"]);
    d.sees(0, "Client is read-only");
    let there = || {
        d.lab
            .h
            .tmux("host-b", &["capture-pane", "-p", "-t", "main:1"])
    };
    assert!(!there().contains("zq"), "{}", there());
    // i: the same tab, a view to type into
    d.out.press_when("lab:0", "THIS IS host-b", &["i"]);
    daneel_lab::until(
        "a view to type into",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            let c = clients();
            let v = view();
            (v.len() == 1
                && v[0].starts_with('|')
                && c.lines()
                    .any(|l| l.starts_with("_dnl_") && l.ends_with(" 0")))
            .then_some(())
            .ok_or(format!("{v:?} {c:?}"))
        },
    );
    d.out
        .press_when("lab:0", "THIS IS host-b", &["hello", "Enter"]);
    daneel_lab::until(
        "typed there",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(20),
        || there().contains("hello").then_some(()).ok_or_else(there),
    );
    assert!(!there().contains("zq"), "{}", there());
    let tabs = || d.tabs().iter().filter(|t| t.ends_with(" host-b")).count();
    assert_eq!(tabs(), 1, "{:?}", d.tabs());
    // now a view to type into: v on it is refused, never a way into it (audit); Enter goes to that same tab. Shown is seen (a view, View only
    // too, unsets done there): done again for its row, and the service's answer of it first (red in the whole file's run, not alone)
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "done"],
    );
    d.lab.wait("done again", |v| {
        v.get("counts")
            .and_then(|c| c.get("done"))
            .and_then(daneel_json::Value::as_i64)
            == Some(1)
    });
    d.here(&[
        "new-window",
        "-t",
        "main:6",
        env!("CARGO_BIN_EXE_daneel"),
        "panel",
    ]);
    // F3 (Panel release check): the row menu says it on View only before the key, once it has looked at the views here
    d.out.press_when("lab:0", "✓ host-b 1 mine", &["."]);
    d.out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        t.lines()
            .any(|l| l.contains("View only") && l.contains("a view to type"))
    });
    d.out.press_when("lab:0", "Close view", &["Escape"]);
    d.out.press_when("lab:0", "✓ host-b 1 mine", &["v"]);
    d.sees(0, "a view to type into is open for it: Enter goes to it");
    d.out
        .press_when("lab:0", "a view to type into is open", &["Enter"]);
    d.sees(0, "hello");
    assert_eq!(tabs(), 1, "{:?}", d.tabs());
}

/// View only holds whatever the person's hooks do after a new window (re-audit): one that splits it makes the split the pane that
/// `set-option -t SESSION:` names, so the view's pane is View only by its own environment.
#[test]
fn view_only_holds_with_a_hook_that_splits_the_new_window() {
    let Some(d) = Desk::new("olookhook") else {
        return;
    };
    // the done row alone: a row of the lab's fake agent drawn before it would keep the selection
    d.no_agent(&[
        ("host-a", "main:0"),
        ("host-a", "main:1"),
        ("host-b", "main:0"),
    ]);
    let _service = d.lab.service();
    d.lab
        .h
        .tmux("host-b", &["rename-window", "-t", "main:1", "mine"]);
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "done"],
    );
    d.lab.wait("it is done", |v| {
        v.get("counts")
            .and_then(|c| c.get("done"))
            .and_then(daneel_json::Value::as_i64)
            == Some(1)
    });
    d.here(&[
        "new-window",
        "-t",
        "main:5",
        env!("CARGO_BIN_EXE_daneel"),
        "panel",
    ]);
    // the hook after the panel's own window is made: only the view's window is split
    d.sees(0, "✓ host-b 1 mine");
    d.here(&[
        "set-hook",
        "-g",
        "after-new-window",
        "split-window 'exec sleep 1000'",
    ]);
    d.out.press_when("lab:0", "✓ host-b 1 mine", &["v"]);
    let clients = || {
        d.lab.h.tmux(
            "host-b",
            &["list-clients", "-F", "#{session_name} #{client_readonly}"],
        )
    };
    daneel_lab::until(
        "a read-only client there, and the view's pane View only",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            let c = clients();
            let panes = d.here(&[
                "list-panes",
                "-a",
                "-F",
                "#{@daneel_view_ro}|#{pane_start_command}",
            ]);
            let view = panes.lines().find(|l| l.contains(" view host-b "));
            (c.lines()
                .any(|l| l.starts_with("_dnl_") && l.ends_with(" 1"))
                && view.is_some_and(|v| v.starts_with("1|")))
            .then_some(())
            .ok_or(format!("{c:?} {panes:?}"))
        },
    );
    assert!(
        !clients().lines().any(|l| l.ends_with(" 0")),
        "never a client there to type into: {}",
        clients()
    );
    // respawned with a stray 0 in its environment (one set by hand in tmux's): its option says View only, and so it stays (re-audit)
    let pane = d.here(&["list-panes", "-a", "-F", "#{pane_id}|#{pane_start_command}"]);
    let pane = pane
        .lines()
        .find(|l| l.contains(" view host-b "))
        .and_then(|l| l.split('|').next())
        .expect("the view's pane")
        .to_owned();
    d.here(&["respawn-pane", "-k", "-e", "DANEEL_VIEW_RO=0", "-t", &pane]);
    daneel_lab::until(
        "a read-only client there again",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            let c = clients();
            (c.lines().count() == 1
                && c.lines()
                    .all(|l| l.starts_with("_dnl_") && l.ends_with(" 1")))
            .then_some(())
            .ok_or(c)
        },
    );
}

/// Panel item 9: the row menu's Export ▸ Copy as Markdown puts the pane's transcript on the clipboard (here: tmux's buffer), whole even past what
/// one word of argv may hold (128 KiB), redacted, its newest 1 MiB, and says only what that part had; Markdown transcript saves it as a .md.
#[test]
fn copy_as_markdown_from_the_panel() {
    let Some(d) = Desk::new("omdcopy") else {
        return;
    };
    // the done row alone: a row of the lab's fake agent drawn before it would keep the selection (red 1 of 20 slow rounds)
    d.no_agent(&[
        ("host-a", "main:0"),
        ("host-a", "main:1"),
        ("host-b", "main:0"),
    ]);
    let _service = d.lab.service();
    // a secret before the newest 1 MiB, 1.35 MB of lines, a secret in it; all in tmux's history, so only the cut leaves the first one out.
    // Measured on 3.8a: respawn-pane takes the global history-limit, which counts rows (a 150-byte line is two at the pane's 80 columns;
    // at the default 2000 rows only 1003 lines were left)
    d.lab
        .h
        .tmux("host-b", &["set-option", "-g", "history-limit", "30000"]);
    d.lab.h.tmux(
        "host-b",
        &[
            "respawn-pane",
            "-k",
            "-t",
            "main:1",
            &d.lab.h.as_agent(
                "host-b",
                &format!(
                    "printf 'API_KEY=CANARYold1234567\\n'; yes {} | head -n 9000; printf 'API_KEY=CANARYnew1234567\\nTHIS IS host-b'; cat",
                    "a".repeat(149)
                ),
            ),
        ],
    );
    // all of it printed before it is copied (audit: no wait here raced the end of the buffer)
    daneel_lab::until(
        "host-b printed it all",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            let s = d
                .lab
                .h
                .tmux("host-b", &["capture-pane", "-p", "-t", "main:1"]);
            s.contains("THIS IS host-b").then_some(()).ok_or(s)
        },
    );
    d.lab
        .h
        .tmux("host-b", &["rename-window", "-t", "main:1", "mine"]);
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "done"],
    );
    d.lab.wait("it is done", |v| {
        v.get("counts")
            .and_then(|c| c.get("done"))
            .and_then(daneel_json::Value::as_i64)
            == Some(1)
    });
    d.here(&[
        "new-window",
        "-t",
        "main:5",
        env!("CARGO_BIN_EXE_daneel"),
        "panel",
    ]);
    d.out.press_when("lab:0", "✓ host-b 1 mine", &["."]);
    d.out.press_when("lab:0", "Export as", &["e"]);
    d.out.press_when("lab:0", "Copy as Markdown", &["y"]);
    let said = d.sees(0, "copied as Markdown");
    assert!(
        said.contains("1 redacted: api_key, the oldest lines left out"),
        "{said}"
    );
    let buffer = d.here(&["show-buffer"]);
    let head = &buffer[..buffer.len().min(400)];
    assert!(buffer.starts_with("# host\\-b 1 mine\n"), "{head}");
    assert!(
        // and that the redaction is at best (export.rs summary)
        head.contains(
            ", 1 redacted: api_key, the oldest lines left out, redacted at best: read it before you share it."
        ),
        "{head}"
    );
    assert!(
        buffer.len() > 1_000_000 && buffer.len() < (1 << 20) + 1000,
        "{}",
        buffer.len()
    );
    assert!(
        !buffer.contains("CANARY")
            && buffer.contains("API_KEY=«redacted:api_key»\nTHIS IS host-b\n```"),
        "{}",
        &buffer[buffer.len().saturating_sub(300)..]
    );
    d.out.press_when("lab:0", "copied as Markdown", &["."]);
    d.out.press_when("lab:0", "Export as", &["e"]);
    d.out.press_when("lab:0", "Markdown transcript", &["2"]);
    // the status line's, never the menu's own "saved to <folder>" (it was read with the menu still open, 1 round in 60)
    let said = d.sees(0, ".md (");
    assert!(said.contains("saved to "), "{said}");
}

/// `prefix a`: what asks, then what is done, round again, and a word when nothing waits.
#[test]
fn prefix_a_goes_down_the_queue() {
    let Some(d) = Desk::new("opnext") else {
        return;
    };
    let _service = d.lab.service();
    d.lab.wait("both", served);
    let set = |h: &str, s: &str| {
        d.lab
            .h
            .tmux(h, &["set-option", "-p", "-t", "main:1", "@claude", s]);
    };
    set("host-a", "done");
    set("host-b", "ask");
    // next's own tmux, slow to list the clients while `slow` exists: a list-clients past 1 s made next start the queue over (the gate's
    // "stayed host-b", 3.8a; this stand-in gave the same failure before the fix).
    let wrap = d.out.root().join("wrap");
    std::fs::create_dir_all(&wrap).expect("mkdir");
    let real = std::env::var("PATH")
        .expect("PATH")
        .split(':')
        .map(|p| std::path::Path::new(p).join("tmux"))
        .find(|p| p.exists())
        .expect("a tmux on PATH");
    let stand_in = wrap.join("tmux");
    daneel_lab::write_program(
        &stand_in,
        &format!(
            "#!/bin/sh\ncase \" $* \" in *\" list-clients \"*) [ -e {0}/slow ] && sleep 1.2 ;; esac\nexec {1} \"$@\"\n",
            wrap.display(),
            real.display()
        ),
    );
    let next = format!(
        "PATH={}:$PATH DANEEL_CLIENT='#{{client_name}}' {} next",
        wrap.display(),
        env!("CARGO_BIN_EXE_daneel")
    );
    d.here(&["bind-key", "a", "run-shell", "-b", &next]);
    let current = || d.here(&["display-message", "-p", "#{@daneel_host}"]);
    d.lab.wait("one asks, one is done", |v| {
        let s = v.to_string();
        s.contains("\"state\":\"blocked\"") && s.contains("\"state\":\"done\"")
    });
    // next writes where the chain is just after the client has moved: the next a waits for that, or it may run on the value before (as
    // two quick presses by hand could: found with 3.8a as the server, once in five runs).
    let next_var = || {
        let pid = d.here(&["list-clients", "-F", "#{client_pid}"]);
        format!("DANEEL_NEXT_{}", pid.lines().next().unwrap_or("").trim())
    };
    // Not `show-environment -gh VAR`: that fails while VAR does not exist yet.
    let value = |all: &str, var: &str| {
        let key = format!("{var}=");
        all.lines().find(|l| l.starts_with(&key)).map(str::to_owned)
    };
    // within: next's slow step makes three list-clients of 1.2 s before it moves and one more before it writes where it is, each with up to
    // next's 3 s deadline; 5 s was its whole margin: 8 concurrent runs x 3 (tmux 3.8a) failed 24/24 here, every one at this wait on host-b.
    let a_to = |want: &str, within: u64| {
        let var = next_var();
        let before = value(&d.here(&["show-environment", "-gh"]), &var);
        d.press(0, &["C-b", "a"]);
        d.wait_within(within, &["display-message", "-p", "#{@daneel_host}"], |h| {
            h.trim() == want
        });
        d.wait_within(within, &["show-environment", "-gh"], |all| {
            value(all, &var) != before
        });
    };
    for want in ["host-b", "host-a", "host-b"] {
        let slow = wrap.join("slow");
        let within = if want == "host-a" {
            std::fs::write(&slow, "").expect("write");
            20
        } else {
            5
        };
        a_to(want, within);
        let _ = std::fs::remove_file(&slow);
        d.sees(0, &format!("THIS IS {want}"));
        // what tells the pane that `own.rs` opens from one that somebody splits off beside it
        let view = d.here(&["display-message", "-p", daneel_client::own::VIEW_PANE]);
        assert_eq!(view.trim(), "1");
    }
    assert_eq!(d.tabs().len(), 3, "{:?} {}", d.tabs(), current());
    // prefix b: back to where the first a of the chain started (this machine's own window, no host), not to the stop before; and from there back
    // again (found by hand: b went one stop back, and then between the last two).
    let back = format!(
        "DANEEL_CLIENT='#{{client_name}}' {} back",
        env!("CARGO_BIN_EXE_daneel")
    );
    d.here(&["bind-key", "b", "run-shell", "-b", &back]);
    for want in ["", "host-b", ""] {
        d.press(0, &["C-b", "b"]);
        d.wait(&["display-message", "-p", "#{@daneel_host}"], |h| {
            h.trim() == want
        });
    }
    // A new chain from here: b comes back here, however many stops it had. (Looking at host-a's done pane marked it seen: done again.)
    set("host-a", "done");
    d.lab.wait("one asks, one is done again", |v| {
        let s = v.to_string();
        s.contains("\"state\":\"blocked\"") && s.contains("\"state\":\"done\"")
    });
    for want in ["host-b", "host-a"] {
        a_to(want, 5);
    }
    d.press(0, &["C-b", "b"]);
    d.wait(&["display-message", "-p", "#{@daneel_host}"], |h| {
        h.trim().is_empty()
    });
    d.press(0, &["C-b", "b"]);
    d.wait(&["display-message", "-p", "#{@daneel_host}"], |h| {
        h.trim() == "host-a"
    });
    set("host-a", "busy");
    set("host-b", "busy");
    d.lab.wait("none waiting", |v| {
        let s = v.to_string();
        // Neither: one that is still done is where a goes.
        !s.contains("\"state\":\"blocked\"") && !s.contains("\"state\":\"done\"")
    });
    d.press(0, &["C-b", "a"]);
    d.said("nothing needs you");
    // An a that went nowhere changes nothing: b still goes to where the last chain began.
    let pid = d.here(&["list-clients", "-F", "#{client_pid}"]);
    let var = format!("DANEEL_BACK_{}", pid.lines().next().unwrap_or("").trim());
    let before = d.here(&["show-environment", "-gh", &var]);
    d.press(0, &["C-b", "b"]);
    d.wait(&["display-message", "-p", "#{@daneel_host}"], |h| {
        h.trim().is_empty()
    });
    // back writes where it came from just after the client moved: only then is the next value the test's own.
    d.wait(&["show-environment", "-gh", &var], |v| v != before);
    // What is there is followed only if it is ids: anything else is refused, and said.
    // A name, not ids: a target tmux would take, and that back must not.
    d.here(&["set-environment", "-gh", &var, "main:1.0"]);
    d.press(0, &["C-b", "b"]);
    d.said("no place to go back to");
    assert_eq!(current().trim(), "");
}

/// The corners of prefix a and b that the audit found: another client's keys in between, an a that has nowhere else to go, a chain left long
/// ago, and a start of the chain that is gone.
#[test]
fn prefix_a_and_b_in_their_corners() {
    let Some(d) = Desk::new("opab") else {
        return;
    };
    let _service = d.lab.service();
    d.lab.wait("both", served);
    let set = |h: &str, s: &str| {
        d.lab
            .h
            .tmux(h, &["set-option", "-p", "-t", "main:1", "@claude", s]);
    };
    let bin = env!("CARGO_BIN_EXE_daneel");
    // A moment before it asks where the client is, in which the other client is used.
    d.here(&[
        "bind-key",
        "a",
        "run-shell",
        "-b",
        &format!("sleep 0.6; DANEEL_CLIENT='#{{client_name}}' {bin} next"),
    ]);
    d.here(&[
        "bind-key",
        "b",
        "run-shell",
        "-b",
        &format!("DANEEL_CLIENT='#{{client_name}}' {bin} back"),
    ]);
    let host = |want: &'static str| {
        d.wait(
            &["display-message", "-p", "-t", "main:", "#{@daneel_host}"],
            move |h| h.trim() == want,
        );
    };
    let key = |k: &str| d.press(0, &["C-b", k]);
    let var = |v: &str| {
        let pid = d.here(&["list-clients", "-t", "main", "-F", "#{client_pid}"]);
        format!("DANEEL_{v}_{}", pid.trim())
    };
    set("host-b", "ask");
    d.lab.wait("it asks", |v| {
        v.to_string().contains("\"state\":\"blocked\"")
    });
    // 1. Another client, in a session of its own, types while this one's next runs: it is still this client's chain.
    d.here(&["new-session", "-d", "-s", "other"]);
    d.attach(1, "other");
    key("a");
    std::thread::sleep(std::time::Duration::from_millis(200)); // sleep: the other client types while this one's next is under way
    d.press(1, &["x"]);
    host("host-b");
    let other = d.here(&["list-clients", "-t", "other", "-F", "#{client_pid}"]);
    // next writes it just after the client has moved.
    d.wait(&["show-environment", "-gh"], |e| {
        e.contains(&format!("{}=", var("NEXT")))
    });
    let all = d.here(&["show-environment", "-gh"]);
    assert!(
        all.contains(&format!("{}=", var("BACK"))) && !all.contains(&format!("_{}=", other.trim())),
        "{all}"
    );
    // 2. With one pane waiting and the client on it, a goes nowhere and changes nothing: b still goes back.
    key("b");
    host("");
    key("b");
    host("host-b");
    key("a");
    std::thread::sleep(std::time::Duration::from_millis(1200)); // sleep: an a that goes nowhere shows nothing to wait for; it is over well within this
    key("b");
    host("");
    // 3. A chain left long ago does not go on: the a pressed now begins one, and b comes back to where it was pressed.
    set("host-a", "done");
    d.lab.wait("one is done", |v| {
        v.to_string().contains("\"state\":\"done\"")
    });
    key("a");
    host("host-b");
    d.wait(&["show-environment", "-gh"], |e| {
        e.contains(&format!("{}=", var("NEXT")))
    });
    let next = d.here(&["show-environment", "-gh", &var("NEXT")]);
    let (place, _) = next
        .trim()
        .split_once('=')
        .unwrap()
        .1
        .split_once(' ')
        .expect("a place and a time");
    d.here(&[
        "set-environment",
        "-gh",
        &var("NEXT"),
        &format!("{place} 1000"),
    ]);
    key("a");
    host("host-a");
    key("b");
    host("host-b");
    // 4. Where the chain began is gone: said, and forgotten, so that b is not stuck on it. (Once back has written its own: NEXT is its last.)
    d.wait(&["show-environment", "-gh"], |e| {
        !e.contains(&format!("{}=", var("NEXT")))
    });
    d.here(&["set-environment", "-gh", &var("BACK"), "$0:@999.%999"]);
    key("b");
    d.said("that place is gone");
    d.wait(&["show-environment", "-gh"], |e| !e.contains(&var("BACK")));
}

/// A snoozed ask is off prefix a's queue, and on it again once it is back.
#[test]
fn prefix_a_skips_a_snoozed_ask() {
    let Some(d) = Desk::new("opsnz") else {
        return;
    };
    let _service = d.lab.service();
    d.lab.wait("both", served);
    let set = |h: &str, s: &str| {
        d.lab
            .h
            .tmux(h, &["set-option", "-p", "-t", "main:1", "@claude", s]);
    };
    // The snoozed ask is the only one that waits: a goes nowhere (the order alone would put it after a done one, so none here).
    set("host-a", "busy");
    set("host-b", "ask");
    d.lab.wait("one asks", |v| {
        v.to_string().contains("\"state\":\"blocked\"")
    });
    let bin = env!("CARGO_BIN_EXE_daneel");
    d.here(&[
        "bind-key",
        "a",
        "run-shell",
        "-b",
        &format!("DANEEL_CLIENT='#{{client_name}}' {bin} next"),
    ]);
    let snooze = |verb: &str| {
        let o = d
            .lab
            .daneel(&[verb, "host-b", &d.server("host-b"), &d.pane("host-b")])
            .output()
            .expect("spawn");
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    };
    snooze("snooze");
    d.press(0, &["C-b", "a"]);
    d.said("nothing needs you");
    assert_eq!(
        d.here(&["display-message", "-p", "#{@daneel_host}"]).trim(),
        ""
    );
    snooze("unsnooze");
    d.press(0, &["C-b", "a"]);
    d.wait(&["display-message", "-p", "#{@daneel_host}"], |h| {
        h.trim() == "host-b"
    });
    // From the tab that shows it, by the tab's window, as its menu runs it: host-b's ask, not one of this machine; and said to the client.
    d.lab.wait_status("it asks", |s| s.contains('!'));
    let menu = format!("DANEEL_CLIENT='#{{client_name}}' {bin} snooze #{{window_id}}");
    d.here(&["bind-key", "Z", "run-shell", "-b", &menu]);
    d.press(0, &["C-b", "Z"]);
    // a service that does not push to tmux has no client to toast: tmux's own message says it
    d.said("snoozed 15 m");
    d.lab
        .wait_status("snoozed from its tab", |s| !s.contains('!'));
    // A tab closed since its menu opened (measured on 3.7b: display-message -t of a gone window succeeds, with an empty pane_id).
    let o = d.lab.daneel(&["snooze", "@99999"]).output().expect("spawn");
    assert!(!o.status.success());
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("that window is gone"), "{e}");
}

/// Hand check: with two that asked and one failed, `prefix a` from the first ask went to the error, past the ask that still waited. An agent
/// draws again when somebody looks at it, so what one looks at becomes the newest of its kind and "the one after it" is no longer an ask. Every
/// one that waits gets its turn before any gets a second, also when the first was picked by hand.
#[test]
fn prefix_a_passes_no_ask_that_still_waits() {
    let Some(d) = Desk::new("opredraw") else {
        return;
    };
    let _service = d.lab.service();
    d.lab.wait("both", served);
    let on = |args: &[&str]| d.lab.h.tmux("host-b", args);
    // three asks and an error, the first the oldest; `cat` says what it is sent, as an agent that draws again
    let mut panes = Vec::new();
    for state in ["ask", "ask", "ask", "error"] {
        let id = on(&[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            "main:",
            &d.lab.h.as_agent("host-b", "cat"),
        ]);
        let id = id.trim().to_owned();
        on(&["set-option", "-p", "-t", &id, "@claude", state]);
        panes.push(id);
        std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: window_activity has whole seconds, and the order is by it
    }
    let activity = |id: &str| -> i64 {
        on(&["display-message", "-p", "-t", id, "#{window_activity}"])
            .trim()
            .parse()
            .expect("seconds")
    };
    d.lab.wait("all four wait", |v| {
        let s = v.to_string();
        s.matches("\"state\":\"blocked\"").count() == 3 && s.contains("\"state\":\"error\"")
    });
    let redraw = |id: &str| {
        std::thread::sleep(std::time::Duration::from_millis(1100)); // sleep: a later second than the last one's
        let before = activity(id);
        // window_activity moves at send-keys itself (measured on 3.8a: already later at the first read after it, 6 of 6), in whole seconds:
        // keys sent in the second of the pane's last activity leave it where it was, and the service's order with it. So the keys go in a
        // later second than that one, by the clock tmux reads too (the lab's server is on this machine).
        daneel_lab::until(
            "a second past the pane's last activity",
            std::time::Duration::from_secs(3),
            std::time::Duration::from_millis(20),
            || match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
                Ok(t) if t.as_secs() as i64 > before => Ok(()),
                t => Err(format!("{t:?}, last activity {before}")),
            },
        );
        on(&["send-keys", "-t", id, "again", "Enter"]);
        let now = daneel_lab::until(
            "the pane drew again",
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(30),
            || match activity(id) {
                a if a > before => Ok(a),
                a => Err(format!("activity {a}, before {before}")),
            },
        );
        // at or past that second: cat's echo may move it once more (a later second than the keys'); a miss says what tmux has, to tell a
        // service that has not polled from one that lists an old value
        let pane: i64 = id[1..].parse().expect("pane id");
        daneel_lab::until(
            "the service knows it drew again",
            std::time::Duration::from_secs(15),
            std::time::Duration::from_millis(50),
            || {
                let (_, v) = d.lab.ls();
                let seen = host(&v, "host-b")
                    .and_then(|h| h.get("panes"))
                    .and_then(daneel_json::Value::as_array)
                    .and_then(|ps| {
                        ps.iter().find(|p| {
                            p.get("pane_id").and_then(daneel_json::Value::as_i64) == Some(pane)
                        })
                    })
                    .and_then(|p| p.get("activity"))
                    .and_then(daneel_json::Value::as_i64);
                match seen {
                    Some(a) if a >= now => Ok(()),
                    a => Err(format!(
                        "the service has {a:?}, tmux {}, drawn at {now}, age {:?}",
                        activity(id),
                        host(&v, "host-b")
                            .and_then(|h| h.get("age_ms"))
                            .map(ToString::to_string)
                    )),
                }
            },
        );
    };
    let bin = env!("CARGO_BIN_EXE_daneel");
    let next = format!("DANEEL_CLIENT='#{{client_name}}' {bin} next");
    d.here(&["bind-key", "a", "run-shell", "-b", &next]);
    let kept = || {
        d.here(&["show-environment", "-gh"])
            .lines()
            .find(|l| l.starts_with("DANEEL_NEXT_"))
            .unwrap_or("")
            .to_owned()
    };
    let a_to = |want: &str| {
        let before = kept();
        d.press(0, &["C-b", "a"]);
        d.wait(&["display-message", "-p", "#{@daneel_target}"], |t| {
            t.trim().ends_with(&format!("/{}", &want[1..]))
        });
        // where the chain is comes just after the move
        d.wait(&["show-environment", "-gh"], |_| kept() != before);
    };
    for id in &panes {
        a_to(id);
        redraw(id);
    }
    // round again: the asks first, the one looked at longest ago
    a_to(&panes[0]);
    // picked by hand: its chain begins with it, and it has drawn again
    let first = d.here(&["display-message", "-p", "#{window_id}"]);
    d.here(&["select-window", "-t", "main:0"]);
    d.here(&["select-window", "-t", first.trim()]);
    let pid = d.here(&["list-clients", "-F", "#{client_pid}"]);
    let var = format!("DANEEL_NEXT_{}", pid.lines().next().unwrap_or("").trim());
    d.here(&["set-environment", "-gh", "-u", &var]);
    redraw(&panes[0]);
    a_to(&panes[1]);
    a_to(&panes[2]);
    // answered, and it asks again while the client is elsewhere by hand (audit B1): the asks come first, not the error that is left of the round
    let state = |s: &str| on(&["set-option", "-p", "-t", &panes[2], "@claude", s]);
    let asks = |n: usize| {
        d.lab.wait("so many ask", |v| {
            v.to_string().matches("\"state\":\"blocked\"").count() == n
        });
    };
    d.here(&["select-window", "-t", "main:0"]);
    state("busy");
    asks(2);
    state("ask");
    asks(3);
    d.press(0, &["C-b", "a"]);
    d.wait(&["display-message", "-p", "#{@daneel_target}"], |t| {
        !t.trim().is_empty()
    });
    let at = d.here(&["display-message", "-p", "#{@daneel_target}"]);
    assert!(
        !at.trim().ends_with(&format!("/{}", &panes[3][1..])),
        "{at}"
    );
}

/// Audit A7: the oldest ask is on a machine whose tabs cannot be opened (streamed). It is said once, and the next `prefix a` goes on.
#[test]
fn prefix_a_is_not_stuck_on_what_cannot_be_opened() {
    let Some(d) = Desk::new("opstuck") else {
        return;
    };
    let file = d.lab.h.path("c/daneel/config.json");
    let c = std::fs::read_to_string(&file).expect("read");
    let streamed = c.replace(r#""host-a":{}"#, r#""host-a":{"deliver":"streamed"}"#);
    assert_ne!(c, streamed, "{c}");
    std::fs::write(&file, streamed).expect("write");
    let _service = d.lab.service();
    d.lab.wait("both", served);
    let ask = |h: &str| {
        d.lab
            .h
            .tmux(h, &["set-option", "-p", "-t", "main:1", "@claude", "ask"])
    };
    ask("host-a");
    ask("host-b");
    d.lab.wait("both ask", |v| {
        v.to_string().matches("\"state\":\"blocked\"").count() == 2
    });
    let next = || {
        d.here(&[
            "run-shell",
            &format!(
                "DANEEL_CLIENT='#{{client_name}}' {} next || :",
                env!("CARGO_BIN_EXE_daneel")
            ),
        ]);
        d.here(&["display-message", "-p", "#{@daneel_host}"])
            .trim()
            .to_owned()
    };
    // host-a first or second (equal ages): in two presses the client is on host-b, and stays there while only host-a is left
    let went = [next(), next()];
    assert!(went.contains(&"host-b".to_owned()), "{went:?}");
}

/// Audit D3 M4: with a service that pushes, a client whose bar has no hosts line (here tmux's own) is told by tmux's message, not by a toast
/// that nothing would show.
#[test]
fn a_client_without_the_hosts_line_still_hears_it() {
    let Some(d) = Desk::with("opnoslot", true) else {
        return;
    };
    let _service = d.lab.service();
    d.lab.wait("both", served);
    // the service knows the client: it has pushed the bar's variables (its client list comes with them)
    d.wait(&["display-message", "-p", "[#{DANEEL_UNTIL}]"], |v| {
        v.trim() != "[]"
    });
    let bin = env!("CARGO_BIN_EXE_daneel");
    // by its id: `-t ":-d x"` finds another window (measured: it gave @0)
    let w = d
        .here(&["new-window", "-d", "-P", "-F", "#{window_id}", "-n", "-d x"])
        .trim()
        .to_owned();
    assert!(w.starts_with('@'), "{w:?}");
    d.here(&["set-option", "-p", "-t", &w, "@claude", "done"]);
    let cmd = format!("DANEEL_CLIENT='#{{client_name}}' {bin} seen {w}");
    d.here(&["bind-key", "Y", "run-shell", "-b", &cmd]);
    d.press(0, &["C-b", "Y"]);
    // `--`: a name that begins with a minus is no flag of display-message (audit D3 L5)
    d.said("-d x · seen");
}

/// Mark seen of a view's tab says the tab as its pill names it, the other machine's window (`x'$(x) #{pid}` there, drawn as it is), not the
/// host's name the tab has here (second Panel release check, part 1 N5).
#[test]
fn seen_of_a_view_tab_names_it_as_its_pill() {
    let Some(d) = Desk::new("opseenv") else {
        return;
    };
    d.open("host-b");
    d.sees(0, "THIS IS host-b");
    let view = d.here(&[
        "list-panes",
        "-a",
        "-f",
        "#{m:* view host-b *,#{pane_start_command}}",
        "-F",
        "#{window_id} #{@daneel_target}",
    ]);
    let (view, target) = view.trim().split_once(' ').expect("a view tab");
    // the viewed pane, by its id there (the target's last part)
    let pane = format!("%{}", target.rsplit('/').next().unwrap_or(""));
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", &pane, "@claude", "done"],
    );
    let cmd = format!(
        "DANEEL_CLIENT='#{{client_name}}' {} seen {view}",
        env!("CARGO_BIN_EXE_daneel")
    );
    d.here(&["bind-key", "Y", "run-shell", "-b", &cmd]);
    d.out.press_when("lab:0", "THIS IS host-b", &["C-b", "Y"]);
    // tmux's message log has it as given, # doubled so that tmux draws it as it is (own.rs message())
    d.said("x'$(x) ##{pid} · seen");
}

/// Board 23: an export run for a client (a menu, a key) tells it the file's name, or why not (with no service that pushes, by tmux's message).
#[test]
fn an_export_says_where_it_went() {
    let Some(d) = Desk::new("opexp") else {
        return;
    };
    let bin = env!("CARGO_BIN_EXE_daneel");
    let cmd = format!(
        "DANEEL_CLIENT='#{{client_name}}' {bin} export host-b {} {}",
        d.server("host-b"),
        d.pane("host-b")
    );
    d.here(&["bind-key", "Y", "run-shell", "-b", &cmd]);
    d.press(0, &["C-b", "Y"]);
    d.said(" · exported");
    let bad = format!(
        "DANEEL_CLIENT='#{{client_name}}' {bin} export host-b {} 99999",
        d.server("host-b")
    );
    d.here(&["bind-key", "Y", "run-shell", "-b", &bad]);
    d.press(0, &["C-b", "Y"]);
    d.said("export failed · ");
}

/// The tab menu's "Mark seen" (`daneel seen WINDOW`): the done mark goes and the client that chose it is told the tab's name; a tab with
/// nothing done says so and keeps what it has. With no service that pushes, by tmux's own message (board 23's toast otherwise).
#[test]
fn mark_seen_from_a_tab() {
    let Some(d) = Desk::new("opseen") else {
        return;
    };
    let bin = env!("CARGO_BIN_EXE_daneel");
    d.here(&["new-window", "-d", "-n", "web #x"]);
    let w = d
        .here(&["display-message", "-p", "-t", ":web #x", "#{window_id}"])
        .trim()
        .to_owned();
    d.here(&["set-option", "-p", "-t", &w, "@claude", "done"]);
    let cmd = format!("DANEEL_CLIENT='#{{client_name}}' {bin} seen {w}");
    d.here(&["bind-key", "Y", "run-shell", "-b", &cmd]);
    d.press(0, &["C-b", "Y"]);
    // the log has the command: its # doubled, as tmux draws a message
    d.said("web ##x · seen");
    d.wait(&["display-message", "-p", "-t", &w, "[#{@claude}]"], |v| {
        v.trim() == "[idle]"
    });
    // busy: nothing to mark, and it stays busy
    d.here(&["set-option", "-p", "-t", &w, "@claude", "busy"]);
    d.press(0, &["C-b", "Y"]);
    d.said("that tab has nothing done to mark seen");
    assert_eq!(
        d.here(&["display-message", "-p", "-t", &w, "#{@claude}"])
            .trim(),
        "busy"
    );
}

/// host-b refuses the logins of a process with DANEEL_LAB_OWN in its environment, by a user it does not have (ssh runs Match exec with its own
/// environment, as r1b-2c's test measured with DANEEL_VIEW_AUTO).
const OWN_ONLY: &str =
    "Match host host-b exec \"test -n \\\"$DANEEL_LAB_OWN\\\"\"\n  User nobody-here\n";

/// Item 5: the tab menu's Mark seen on a view's tab marks the pane it shows, on its machine, over the person's own ssh: the menu offers it by
/// the state the view's title carries, and the pane here has no @claude ("that tab has nothing done to mark seen" before). A view in sight
/// marks it seen there by itself (the agent's focus hook): the case is a view's tab out of sight whose pane gets done.
#[test]
fn mark_seen_from_a_view_tab_marks_it_there() {
    let Some(d) = Desk::new("opvseen") else {
        return;
    };
    let _service = d.lab.service();
    d.lab.wait("both", served);
    // the view's title carries the state only of an agent (agent VIEW_TITLE: claude, opencode or bwrap in front): bash by that name, as tmux
    // takes a pane's command from its argv[0] (measured: a script by that name read `sh`; the nix cat is coreutils, which refuses a name it
    // does not know); it draws a dot every 0.2 s with the shell's own read, so it stays in front, and the view's client, which writes its
    // title when it draws, keeps the title as the state there is
    let bash = std::env::var_os("PATH")
        .and_then(|p| {
            std::env::split_paths(&p)
                .map(|d| d.join("bash"))
                .find(|c| c.is_file())
        })
        .expect("bash on PATH");
    let agent = d.lab.h.path("host-b").join("claude");
    std::os::unix::fs::symlink(&bash, &agent).expect("symlink");
    let run = format!(
        "exec {} -c 'printf \"SHOWN THERE\\n\"; while :; do read -r -t 0.2 _; printf .; done'",
        agent.display()
    );
    d.lab
        .h
        .tmux("host-b", &["respawn-pane", "-k", "-t", "main:1", &run]);
    daneel_lab::until(
        "claude in front",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(20),
        || {
            let c = d.lab.h.tmux(
                "host-b",
                &[
                    "display-message",
                    "-p",
                    "-t",
                    "main:1",
                    "#{pane_current_command}",
                ],
            );
            if c.trim() == "claude" { Ok(()) } else { Err(c) }
        },
    );
    d.open_pane("host-b", &d.pane("host-b"));
    d.sees(0, "SHOWN THERE");
    let w = d
        .here(&["list-windows", "-F", "#{window_id} #{@daneel_host}"])
        .lines()
        .find_map(|l| l.strip_suffix(" host-b").map(str::to_owned))
        .expect("the view's tab");
    d.here(&["select-window", "-t", "main:0"]);
    // the view's title carries the state there: what the tab, and its menu, go by. Done is set again while waiting: a focus-in of the
    // view's that comes late (from its opening) would take it, as a pane shown is seen (audit)
    let done = || {
        d.lab.h.tmux(
            "host-b",
            &["set-option", "-p", "-t", "main:1", "@claude", "done"],
        );
    };
    done();
    daneel_lab::until(
        "the view's title says done",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(50),
        || {
            let t = d.here(&["display-message", "-p", "-t", &w, "#{pane_title}"]);
            if t.starts_with("done") {
                return Ok(());
            }
            done();
            Err(t)
        },
    );
    let out = d.lab.daneel(&["seen", &w]).output().expect("run");
    assert!(out.status.success(), "{out:?}");
    let claude = d.lab.h.tmux(
        "host-b",
        &["display-message", "-p", "-t", "main:1", "[#{@claude}]"],
    );
    assert_eq!(claude.trim(), "[idle]", "host-b's own tmux");
    // nothing done there any more: said so, nothing changed
    let out = d.lab.daneel(&["seen", &w]).output().expect("run");
    assert!(
        !out.status.success()
            && String::from_utf8_lossy(&out.stderr)
                .contains("that tab has nothing done to mark seen"),
        "{out:?}"
    );
}

/// Item 5: the counts menu's Mark all done seen (`seen --all`) marks every machine's done panes, another's over the person's own ssh, one
/// call each; a host that refuses that login is asked once in the run, not once for each of its panes (sshd holds failed logins against the
/// address, OpenSSH 10 PerSourcePenalties).
#[test]
fn mark_all_done_seen_marks_every_machines() {
    let Some(d) = Desk::new("opallseen") else {
        return;
    };
    let _service = d.lab.service();
    let done_everywhere = || {
        for w in ["main:1", "main:2"] {
            if d.lab
                .h
                .tmux("host-b", &["list-windows", "-F", "#{window_index}"])
                .lines()
                .all(|i| format!("main:{i}") != w)
            {
                d.lab.h.tmux(
                    "host-b",
                    &[
                        "new-window",
                        "-d",
                        "-t",
                        w,
                        &d.lab.h.as_agent("host-b", "cat"),
                    ],
                );
            }
            d.lab
                .h
                .tmux("host-b", &["set-option", "-p", "-t", w, "@claude", "done"]);
        }
        d.lab.h.tmux(
            "host-a",
            &["set-option", "-p", "-t", "main:1", "@claude", "done"],
        );
        d.here(&["set-option", "-p", "-t", "main:0", "@claude", "done"]);
        // the service's three: `here` is the tmux of this machine, not one of its hosts
        d.lab.wait("three done", |v| {
            v.get("counts")
                .and_then(|c| c.get("done"))
                .and_then(daneel_json::Value::as_i64)
                == Some(3)
        });
    };
    done_everywhere();
    let out = d.lab.daneel(&["seen", "--all"]).output().expect("run");
    assert!(out.status.success(), "{out:?}");
    let claude = |h: &str, w: &str| {
        d.lab
            .h
            .tmux(h, &["display-message", "-p", "-t", w, "[#{@claude}]"])
            .trim()
            .to_owned()
    };
    for (h, w) in [
        ("host-b", "main:1"),
        ("host-b", "main:2"),
        ("host-a", "main:1"),
        ("here", "main:0"),
    ] {
        assert_eq!(claude(h, w), "[idle]", "{h} {w}");
    }
    // host-b refuses this command's logins, a user it does not have, and only them (OWN_ONLY: under load the service makes a new connection
    // too and reads the edited file: 2 refused logins, measured)
    done_everywhere();
    let good = std::fs::read_to_string(d.lab.h.ssh_config()).expect("read");
    std::fs::write(d.lab.h.ssh_config(), format!("{OWN_ONLY}{good}")).expect("write");
    let out = d
        .lab
        .daneel(&["seen", "--all"])
        .env("DANEEL_LAB_OWN", "1")
        .output()
        .expect("run");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("2 marked seen, 2 not: host-b"),
        "{out:?}"
    );
    let log = std::fs::read_to_string(d.lab.h.path("host-b").join("sshd.log")).expect("sshd.log");
    assert_eq!(log.matches("Invalid user nobody-here").count(), 1, "{log}");
    assert_eq!(claude("host-b", "main:2"), "[done]");
    assert_eq!(claude("host-a", "main:1"), "[idle]");
    // a failure of the host's that is no refusal stops it too (audit: a dead host cost 20 s a pane): its agent's seen says its tmux is down,
    // and it is asked once (the service's snapshot goes on as it was, put in place atomically: it polls meanwhile)
    std::fs::write(d.lab.h.ssh_config(), &good).expect("write");
    done_everywhere();
    let bin = d.lab.h.path("host-b").join("bin");
    let asked = d.lab.h.path("host-b").join("asked");
    std::fs::copy(bin.join("daneel-agent"), bin.join("daneel-agent.real")).expect("cp");
    let wrapper = format!(
        "#!/bin/sh\ncase \"$1\" in seen) echo seen >>{}; exit 22 ;; esac\nexec sh {} \"$@\"\n",
        asked.display(),
        bin.join("daneel-agent.real").display()
    );
    daneel_lab::write_program(&bin.join("daneel-agent.next"), &wrapper);
    std::fs::rename(bin.join("daneel-agent.next"), bin.join("daneel-agent")).expect("mv");
    let out = d.lab.daneel(&["seen", "--all"]).output().expect("run");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("2 marked seen, 2 not: host-b"),
        "{out:?}"
    );
    let asked = std::fs::read_to_string(&asked).unwrap_or_default();
    assert_eq!(asked.lines().count(), 1, "{asked}");
}

/// A tab without an agent, by its name, its session or its folder, of two machines (release check of f893cde, F1): and the
/// pane that was active in it still is.
#[test]
fn the_palette_goes_to_a_tab_without_an_agent() {
    let Some(d) = Desk::new("optab") else {
        return;
    };
    let _service = d.lab.service();
    d.lab.wait("both", served);
    for (host, session) in [("host-a", "kitchen"), ("host-b", "garage")] {
        let made = [
            "new-session",
            "-d",
            "-s",
            session,
            "-n",
            "recipes",
            "-c",
            "/usr",
            // no agent: a shell, not the lab's fake agent of its default-command
            "/bin/sh",
        ];
        d.lab.h.tmux(host, &made);
        d.lab.h.tmux(
            host,
            &["split-window", "-t", &format!("{session}:"), "/bin/sh"],
        );
        d.lab
            .h
            .tmux(host, &["select-pane", "-t", &format!("{session}:.0")]);
    }
    d.lab.wait("the new tabs", |v| {
        let v = v.to_string();
        v.contains("kitchen") && v.contains("garage")
    });
    // the popup outlives the palette by half a second, as a slow reap makes it: a key pressed before the popup is gone is red here every time
    let popup = format!(
        "display-popup -E -w 90% -h 90% -e DANEEL_CLIENT=#{{client_name}} '{} palette; sleep 0.5'",
        env!("CARGO_BIN_EXE_daneel")
    );
    d.here(&["bind-key", "v", "run-shell", "-C", &popup]);
    let ask = |text: &str, rows: &[&str]| {
        d.palette(0);
        d.out.press_when("lab:0", "esc close", &["-l", text]);
        for r in rows {
            d.sees(0, r);
        }
    };
    ask("recipes", &["host-a 0 recipes", "host-b 0 recipes"]);
    d.out.press_when("lab:0", "2 of ", &["Escape"]);
    d.out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        !t.contains("esc close")
    });
    for (host, session, text) in [
        ("host-a", "kitchen", "kitch"),
        ("host-b", "garage", "garage"),
    ] {
        ask(text, &[&format!("{host} 0 recipes · session {session}")]);
        d.out.press_when("lab:0", "1 of ", &["Enter"]);
        d.wait(&["display-message", "-p", "#{@daneel_host}"], |h| {
            h.trim() == host
        });
        let active = [
            "display-message",
            "-p",
            "-t",
            &format!("{session}:"),
            "#{pane_index}",
        ];
        assert_eq!(d.lab.h.tmux(host, &active).trim(), "0");
    }
}

/// `prefix v`: a pane of another machine by a few letters; a host, in the panel that takes the palette's place; and what was used is remembered.
#[test]
fn the_palette_finds_and_goes() {
    let Some(d) = Desk::new("oppal") else {
        return;
    };
    let _service = d.lab.service();
    d.lab.wait("both", served);
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "ask"],
    );
    d.lab.wait("it asks", |v| {
        v.to_string().contains("\"state\":\"blocked\"")
    });
    let popup = format!(
        // the popup outlives the palette by half a second (its frame drawn, its text gone): what a slow reap makes it, every time, so that a
        // key pressed before the popup is gone is red here and not once in a loaded gate (Desk::palette)
        "display-popup -E -w 90% -h 90% -e DANEEL_CLIENT=#{{client_name}} '{} palette; sleep 0.5'",
        env!("CARGO_BIN_EXE_daneel")
    );
    d.here(&["bind-key", "v", "run-shell", "-C", &popup]);
    d.palette(0);
    d.sees(0, "host-b 1");
    d.press(0, &["#", "h", "o", "s", "t", "-", "b"]);
    // the agent, before the tab that has none
    d.sees(0, "2 of ");
    d.press(0, &["Enter"]);
    d.sees(0, "THIS IS host-b");
    d.wait(&["display-message", "-p", "#{@daneel_host}"], |h| {
        h.trim() == "host-b"
    });
    let state = d.lab.h.path("state/daneel/palette");
    // Written once the tab is there.
    let used = daneel_lab::until(
        "the palette's uses written",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
        || {
            let u = std::fs::read_to_string(&state).unwrap_or_default();
            if u.is_empty() {
                Err("nothing yet".to_owned())
            } else {
                Ok(u)
            }
        },
    );
    assert!(
        used.starts_with("session:host-b/") && used.lines().count() == 1,
        "{used:?}"
    );
    // A host: the panel, only its panes, in the same popup.
    d.palette(0);
    d.press(0, &["@", "h", "o", "s", "t", "-", "a"]);
    d.press(0, &["Enter"]);
    d.sees(0, "@host-a");
    // Esc: every machine; again: closed.
    d.press(0, &["Escape"]);
    // (a popup of under 80 columns draws no filter row, board 48: every machine is the other host's heading coming back)
    d.sees(0, "host-b ●");
    d.press(0, &["Escape"]);
    d.out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        !t.contains("2 hosts")
    });
    // Esc closes it and remembers nothing.
    d.palette(0);
    d.press(0, &["Escape"]);
    d.out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        !t.contains("esc close")
    });
    let used = std::fs::read_to_string(&state).unwrap_or_default();
    assert_eq!(used.lines().count(), 2, "{used:?}");
    assert!(used.contains("host:host-a 1 "), "{used:?}");
    // `>next` from here: to the one that asks, on the other machine.
    d.here(&["select-window", "-t", "main:0"]);
    d.wait(&["display-message", "-p", "#{@daneel_host}"], |h| {
        h.trim().is_empty()
    });
    d.palette(0);
    d.press(0, &[">", "n", "e", "x", "t", "Enter"]);
    d.wait(&["display-message", "-p", "#{@daneel_host}"], |h| {
        h.trim() == "host-b"
    });
    daneel_lab::until(
        "next remembered",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
        || {
            let u = std::fs::read_to_string(&state).unwrap_or_default();
            if u.contains("client.next 1 ") {
                Ok(())
            } else {
                Err(u)
            }
        },
    );
}

/// D16: one question that two machines show in a tab is still one question, in `ls` and in its counts: host-a, which the service asks too, and this
/// one look at the same pane of host-b.
#[test]
fn a_question_seen_twice_counts_once() {
    let Some(d) = Desk::new("opd16") else {
        return;
    };
    let _service = d.lab.service();
    d.lab.wait("both", served);
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:1", "@claude", "ask"],
    );
    let blocked = |v: &daneel_json::Value, host: Option<&str>| {
        let counts = match host {
            None => v.get("counts"),
            Some(h) => v
                .get("hosts")
                .and_then(|a| a.as_array())
                .and_then(|a| {
                    a.iter()
                        .find(|x| x.get("host").and_then(|n| n.as_str()) == Some(h))
                })
                .and_then(|x| x.get("counts")),
        };
        counts
            .and_then(|c| c.get("blocked"))
            .and_then(|b| b.as_i64())
    };
    d.lab.wait("it asks", |v| blocked(v, None) == Some(1));
    // Here.
    d.open("host-b");
    d.sees(0, "THIS IS host-b");
    // On host-a, with a client in front of it, as `daneel open` does it there.
    let (here, at_a) = (d.lab.h.path("here/tmux"), d.lab.h.path("host-a/tmux"));
    let config = std::fs::read_to_string(d.lab.h.path("c/daneel/config.json")).expect("config");
    let other = d.lab.h.path("c-host-a.json");
    std::fs::write(
        &other,
        config.replace(here.to_str().expect("UTF-8"), at_a.to_str().expect("UTF-8")),
    )
    .expect("write");
    for (k, v) in d.lab.daneel(&[]).get_envs() {
        let (k, v) = (
            k.to_str().expect("UTF-8"),
            v.and_then(|v| v.to_str()).expect("UTF-8"),
        );
        d.lab.h.tmux("host-a", &["set-environment", "-g", k, v]);
    }
    let attach = format!("env -u TMUX tmux -u -S {} attach -t main", at_a.display());
    d.out.ok(&["new-window", "-d", "-t", "lab:5", &attach]);
    let client = daneel_lab::until(
        "a client on host-a",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
        || {
            let c = d
                .lab
                .h
                .tmux("host-a", &["list-clients", "-F", "#{client_name}"]);
            c.lines().next().map(str::to_owned).ok_or(c)
        },
    );
    let line = format!(
        "DANEEL_CLIENT='{client}' {} --config {} open host-b {} {}",
        env!("CARGO_BIN_EXE_daneel"),
        other.display(),
        d.server("host-b"),
        d.pane("host-b")
    );
    d.lab
        .h
        .tmux("host-a", &["new-window", "-d", "-t", "main:7", &line]);
    daneel_lab::until(
        "two views",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(10),
        || {
            let v = d.views("host-b");
            if v.matches("_dnl_").count() < 2 {
                Err(v)
            } else {
                Ok(())
            }
        },
    );
    let tabs = d.lab.h.tmux(
        "host-a",
        &["list-windows", "-t", "main", "-F", "#{@daneel_host}"],
    );
    assert!(tabs.lines().any(|t| t == "host-b"), "{tabs:?}");
    // A few rounds of the service, all with both tabs open.
    let polls = d.lab.calls("host-a");
    daneel_lab::until(
        "three more polls of host-a",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(10),
        || {
            let n = d.lab.calls("host-a");
            if n < polls + 3 {
                Err(format!("{n} calls"))
            } else {
                Ok(())
            }
        },
    );
    let (_, v) = d.lab.ls();
    // The tab on host-a is not one of its panes: a mirror has no state of its own (it never has @claude), and is not listed either.
    let a_panes = v
        .get("hosts")
        .and_then(|a| a.as_array())
        .and_then(|a| {
            a.iter()
                .find(|x| x.get("host").and_then(|n| n.as_str()) == Some("host-a"))
        })
        .and_then(|x| x.get("panes"))
        .map(|p| p.to_string())
        .unwrap_or_default();
    assert!(!a_panes.contains("\"window_name\":\"host-b\""), "{a_panes}");
    assert_eq!(
        (
            blocked(&v, None),
            blocked(&v, Some("host-a")),
            blocked(&v, Some("host-b"))
        ),
        (Some(1), Some(0), Some(1)),
        "{v}"
    );
}

#[derive(Clone, Debug)]
enum Chain {
    /// prefix a
    A,
    /// prefix b
    B,
    /// To that window of this machine by hand.
    Hand(usize),
    /// host-a's (0) or host-b's (1) agent asks, or works.
    Ask(usize, bool),
    /// Another client comes, has an a of its own, and goes.
    Other,
}

/// P1-2 of the methodology handoff (the class of 668b6bc): random a, b, moves by hand, asks that come and go, and another client that comes
/// and goes, against a model of the chain. An a that moves lands on a pane that waits, other than the one it left; the first a of a chain
/// keeps where the client was, later ones keep that; an a with nowhere else to go changes nothing; b goes to where the chain began, and b
/// again comes back; nothing is kept for a client that is gone. Run as the keys run them (DANEEL_CLIENT), so each step ends when it ends.
/// Only asks: looking at a done pane marks it seen a little later, which would move the queue under the model.
#[test]
fn next_and_back_keep_to_the_chain() {
    let Some(d) = Desk::new("opchain") else {
        return;
    };
    let _service = d.lab.service();
    d.lab.wait("both", served);
    d.here(&["new-window", "-d", "-t", "main:2", "exec cat"]);
    d.here(&["new-session", "-d", "-s", "other", "exec cat"]);
    let me = d.here(&["list-clients", "-F", "#{client_name}"]);
    let hosts = ["host-a", "host-b"];
    // As run-shell gives it: socket, server, session.
    let tmux = d.here(&["display-message", "-p", "#{socket_path},#{pid},0"]);
    let run = |client: &str, verb: &str| {
        let o = d
            .lab
            .daneel(&[verb])
            .env("DANEEL_CLIENT", client)
            .env("TMUX", tmux.trim())
            .output()
            .expect("spawn");
        String::from_utf8_lossy(&o.stderr).into_owned()
    };
    // Where this client is, and the host its tab shows ("" for this machine's own).
    let place = || {
        let all = d.here(&[
            "list-clients",
            "-F",
            "#{client_name}\t#{session_id}:#{window_id}.#{pane_id}\t#{@daneel_host}",
        ]);
        let line = all
            .lines()
            .find(|l| l.split('\t').next() == Some(me.as_str()))
            .unwrap_or("")
            .to_owned();
        let mut f = line.split('\t').skip(1);
        (
            f.next().unwrap_or("").to_owned(),
            f.next().unwrap_or("").to_owned(),
        )
    };
    let vars = || {
        let all = d.here(&["show-environment", "-gh"]);
        let mut v: Vec<String> = all
            .lines()
            .filter(|l| l.starts_with("DANEEL_BACK_") || l.starts_with("DANEEL_NEXT_"))
            .map(str::to_owned)
            .collect();
        v.sort();
        v
    };
    let pid = || {
        let all = d.here(&["list-clients", "-F", "#{client_name} #{client_pid}"]);
        let line = all
            .lines()
            .find(|l| l.split(' ').next() == Some(me.as_str()));
        line.and_then(|l| l.split(' ').nth(1))
            .unwrap_or("")
            .to_owned()
    };
    let asks = |v: &daneel_json::Value, host: &str| {
        v.get("hosts")
            .and_then(daneel_json::Value::as_array)
            .unwrap_or_default()
            .iter()
            .any(|h| {
                h.get("host").and_then(daneel_json::Value::as_str) == Some(host)
                    && h.to_string().contains("\"state\":\"blocked\"")
            })
    };
    let set = |h: usize, ask: bool| {
        d.lab.h.tmux(
            hosts[h],
            &[
                "set-option",
                "-p",
                "-t",
                "main:1",
                "@claude",
                if ask { "ask" } else { "busy" },
            ],
        );
        d.lab
            .wait("the service to see it", |v| asks(v, hosts[h]) == ask);
    };
    daneel_lab::prop::check(
        "chain",
        &[0xf1bb_cdcb_fa53_e0a8, 0x1500_8779_d575_14ec],
        8,
        // Steps, and runs of them that the properties need and single steps reach seldom (audit: one sequence each): a chain and b twice
        // after it, another client then an a, both asking then a chain.
        |r| {
            let mut v = Vec::new();
            while v.len() < r.range(4, 12) {
                match r.below(13) {
                    0..=3 => v.push(Chain::A),
                    4 | 5 => v.push(Chain::B),
                    6 => v.push(Chain::Hand(*r.pick(&[0, 2]))),
                    7 | 8 => v.push(Chain::Ask(r.range(0, 1), r.below(3) != 0)),
                    9 => v.push(Chain::Other),
                    10 => v.extend([Chain::A, Chain::A, Chain::B, Chain::B]),
                    11 => v.extend([Chain::Ask(r.range(0, 1), true), Chain::Other, Chain::A]),
                    _ => v.extend([
                        Chain::Ask(0, true),
                        Chain::Ask(1, true),
                        Chain::A,
                        Chain::A,
                        Chain::B,
                    ]),
                }
            }
            v
        },
        |steps| {
            // From scratch: this machine's first window, nobody asks, nothing kept.
            for v in vars() {
                let name = v.split('=').next().unwrap_or("").to_owned();
                d.here(&["set-environment", "-gu", &name]);
            }
            // Every run alone (shrinking runs it again and again): no tab left by one before, the other session anew, the client on main:0.
            d.here(&["switch-client", "-c", &me, "-t", "main:0"]);
            for w in d
                .here(&["list-windows", "-t", "main", "-F", "#{window_index}"])
                .lines()
            {
                if w != "0" && w != "2" {
                    d.here(&["kill-window", "-t", &format!("main:{w}")]);
                }
            }
            d.here(&["kill-session", "-t", "other"]);
            d.here(&["new-session", "-d", "-s", "other", "exec cat"]);
            let mut wait = [false, false];
            for h in 0..2 {
                set(h, false);
            }
            let (mut start, mut chain): (Option<String>, Option<String>) = (None, None);
            for (i, s) in steps.iter().enumerate() {
                let (p0, h0) = place();
                match s {
                    Chain::A => {
                        // This client's own: an a also forgets the chains of clients that are gone (audit: comparing them all called that a bug).
                        let own = || {
                            let tag = format!("_{}=", pid());
                            vars()
                                .into_iter()
                                .filter(|l| l.contains(&tag))
                                .collect::<Vec<_>>()
                        };
                        let v0 = own();
                        let said = run(&me, "next");
                        let (p1, h1) = place();
                        let q: Vec<&str> = (0..2).filter(|&h| wait[h]).map(|h| hosts[h]).collect();
                        if q.is_empty() || (q.len() == 1 && q[0] == h0) {
                            if p1 != p0 || own() != v0 {
                                return Err(format!(
                                    "step {i}: an a with nowhere to go moved or changed {p0} -> {p1}, {v0:?} -> {:?} {said}",
                                    vars()
                                ));
                            }
                            continue;
                        }
                        if p1 == p0 || !q.contains(&h1.as_str()) || h1 == h0 {
                            return Err(format!(
                                "step {i}: a from {h0:?} went to {h1:?} ({p1}), waiting: {q:?} {said}"
                            ));
                        }
                        if chain.as_deref() != Some(p0.as_str()) {
                            start = Some(p0);
                        }
                        chain = Some(p1);
                    }
                    Chain::B => {
                        let said = run(&me, "back");
                        let (p1, _) = place();
                        let want = start.clone().unwrap_or_else(|| p0.clone());
                        if p1 != want {
                            return Err(format!(
                                "step {i}: b went to {p1}, not to where the chain began: {want} {said}"
                            ));
                        }
                        if start.is_some() {
                            start = Some(p0);
                        }
                        chain = None;
                    }
                    Chain::Hand(w) => {
                        d.here(&["select-window", "-t", &format!("main:{w}")]);
                    }
                    Chain::Ask(h, ask) => {
                        set(*h, *ask);
                        wait[*h] = *ask;
                    }
                    Chain::Other => {
                        d.attach(1, "other");
                        let all = d.here(&["list-clients", "-F", "#{client_name}"]);
                        let other = all.lines().find(|c| *c != me).unwrap_or("").to_owned();
                        run(&other, "next");
                        d.out.ok(&["kill-window", "-t", "lab:1"]);
                        d.wait(&["list-clients", "-F", "x"], |c| c.lines().count() == 1);
                    }
                }
                // What is kept: where this client's chain began, and where its last a put it; nothing of a client that is gone.
                if matches!(s, Chain::A | Chain::B) {
                    let v = vars();
                    let mine = pid();
                    if let Some(gone) = v.iter().find(|l| !l.contains(&format!("_{mine}="))) {
                        return Err(format!(
                            "step {i}: kept for a client that is gone: {gone} (clients: {:?}, mine {mine:?})",
                            d.here(&[
                                "list-clients",
                                "-F",
                                "#{client_pid} #{session_name} #{client_name}"
                            ])
                        ));
                    }
                    let back = v
                        .iter()
                        .find_map(|l| l.strip_prefix(&format!("DANEEL_BACK_{mine}=")));
                    if back != start.as_deref() {
                        return Err(format!(
                            "step {i}: the chain began at {back:?}, the model says {start:?}"
                        ));
                    }
                }
            }
            Ok(())
        },
    );
}

/// The tab menu's View only and Type into it (board 45): `daneel view-mode PANE only|type` sets the mode, ends the view's client there as Close
/// view does (no hook of the user's runs there) and starts the same pane again in that mode: a read-only client there, then one to type into.
#[test]
fn a_view_mode_ends_the_client_there_and_starts_the_pane_again() {
    let Some(d) = Desk::new("oviewmode") else {
        return;
    };
    let log = d.lab.h.path("host-a-saves");
    for i in [0, 9] {
        let save = format!("run-shell \"echo saved >>{}\"", log.display());
        d.lab.h.tmux(
            "host-a",
            &["set-hook", "-g", &format!("client-detached[{i}]"), &save],
        );
    }
    let daneel = env!("CARGO_BIN_EXE_daneel");
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    let all = d.here(&[
        "list-panes",
        "-a",
        "-F",
        "#{pane_id} #{@daneel_view_session}",
    ]);
    let pane = all
        .lines()
        .find_map(|l| l.split_once(" _dnl_").map(|(p, _)| p.to_owned()))
        .expect("the view's pane");
    let clients = |ro: &str| {
        daneel_lab::until(
            "one client there, in that mode",
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(20),
            || {
                let c = d.lab.h.tmux(
                    "host-a",
                    &["list-clients", "-F", "#{session_name} #{client_readonly}"],
                );
                (c.lines().count() == 1
                    && c.lines().all(|l| l.starts_with("_dnl_") && l.ends_with(ro)))
                .then_some(())
                .ok_or(c)
            },
        );
    };
    let option = || {
        d.here(&["display-message", "-p", "-t", &pane, "#{@daneel_view_ro}"])
            .trim()
            .to_owned()
    };
    let said = d.here(&["run-shell", &format!("{daneel} view-mode {pane} only")]);
    assert_eq!(
        said.trim(),
        "the view is closed",
        "the agent there ended it"
    );
    clients(" 1");
    assert_eq!(option(), "1");
    let said = d.here(&["run-shell", &format!("{daneel} view-mode {pane} type")]);
    assert_eq!(
        said.trim(),
        "the view is closed",
        "the agent there ended it"
    );
    clients(" 0");
    assert_eq!(option(), "");
    // the same pane all along
    let panes = d.here(&["list-panes", "-a", "-F", "#{pane_id}"]);
    assert!(panes.lines().any(|l| l == pane), "{panes}");
    d.lab.h.tmux("host-a", &["run-shell", "sleep 0.5"]);
    assert_eq!(
        std::fs::read_to_string(&log).unwrap_or_default(),
        "",
        "a hook of the user's ran there"
    );
}

/// R1b, "closing a view does not trigger a save": Close view first asks the agent there to end the view's client outright, so that no hook of
/// the user's runs there (a hangup ran client-detached in 2 of 20 slowed rounds, and a save hooked on it with it). The pane here keeps the view's
/// session name for that. Where the agent cannot (an agent of before, a name it does not know), the view is closed as before all the same.
#[test]
fn closing_a_view_runs_no_save_there() {
    let Some(d) = Desk::new("oclose") else { return };
    let log = d.lab.h.path("host-a-saves");
    // A hangup ran these now and then (2 of 20 slowed rounds), not every time; that Close view went the agent's way is what it says ("the
    // view is closed"), and that the agent's way runs no hook at all is held by tests/view.rs (the close way).
    for i in [0, 9] {
        let save = format!("run-shell \"echo saved >>{}\"", log.display());
        d.lab.h.tmux(
            "host-a",
            &["set-hook", "-g", &format!("client-detached[{i}]"), &save],
        );
    }
    let daneel = env!("CARGO_BIN_EXE_daneel");
    let view = || {
        let all = d.here(&[
            "list-panes",
            "-a",
            "-F",
            "#{pane_id} #{@daneel_view_session}",
        ]);
        all.lines().find_map(|l| {
            l.split_once(" _dnl_")
                .map(|(p, n)| (p.to_owned(), format!("_dnl_{n}")))
        })
    };
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    let (pane, name) = view().expect("the view's pane keeps its session's name");
    assert!(
        name[5..].bytes().all(|b| b.is_ascii_digit()) && name.len() > 5,
        "{name}"
    );
    d.lab
        .h
        .tmux("host-a", &["has-session", "-t", &format!("={name}")]);
    let said = d.here(&["run-shell", &format!("{daneel} close-view {pane}")]);
    assert_eq!(
        said.trim(),
        "the view is closed",
        "the agent there closed it"
    );
    d.no_view("host-a");
    d.wait(&["list-panes", "-a", "-F", "#{pane_id}"], |t| {
        !t.lines().any(|l| l == pane)
    });
    d.lab.h.tmux("host-a", &["run-shell", "sleep 0.5"]);
    assert_eq!(
        std::fs::read_to_string(&log).unwrap_or_default(),
        "",
        "a hook of the user's ran there"
    );
    // a name the agent there does not know: closed as before
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    let (pane, _) = view().expect("a view again");
    d.here(&[
        "set-option",
        "-p",
        "-t",
        &pane,
        "@daneel_view_session",
        "_dnl_1",
    ]);
    let said = d.here(&["run-shell", &format!("{daneel} close-view {pane}")]);
    assert!(said.contains("closed by a hangup"), "{said}");
    d.no_view("host-a");
    d.wait(&["list-panes", "-a", "-F", "#{pane_id}"], |t| {
        !t.lines().any(|l| l == pane)
    });
    // two views of one pane: close-view closes the one it is given, not the first of that target (audit)
    d.open("host-a");
    d.sees(0, "THIS IS host-a");
    let (first, _) = view().expect("a view");
    let target = d.here(&["display-message", "-p", "-t", &first, "#{@daneel_target}"]);
    let (host, at) = target.trim().split_once('/').expect("host/server/pane");
    let (server, pane) = at.split_once('/').expect("server/pane");
    let line = format!("{daneel} view {host} {server} {pane}");
    let second = d.here(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        "main:8",
        &line,
    ]);
    let second = second.trim().to_owned();
    d.here(&["set-option", "-w", "-t", &second, "@daneel_host", "host-a"]);
    d.here(&[
        "set-option",
        "-w",
        "-t",
        &second,
        "@daneel_target",
        target.trim(),
    ]);
    d.wait(
        &[
            "display-message",
            "-p",
            "-t",
            &second,
            "#{@daneel_view_session}",
        ],
        |t| t.starts_with("_dnl_"),
    );
    // its session there exists only once its login is through: closed before, the agent there does not know the name and it goes the hangup
    // way (seen once in the gate, under load)
    let name = d.here(&[
        "display-message",
        "-p",
        "-t",
        &second,
        "#{@daneel_view_session}",
    ]);
    let name = format!("={}", name.trim());
    daneel_lab::until(
        "the second view's session there",
        std::time::Duration::from_secs(10),
        std::time::Duration::from_millis(20),
        || {
            d.lab
                .h
                .try_tmux("host-a", &["has-session", "-t", &name])
                .map(drop)
        },
    );
    let said = d.here(&["run-shell", &format!("{daneel} close-view {second}")]);
    assert_eq!(said.trim(), "the view is closed", "{said}");
    d.wait(&["list-panes", "-a", "-F", "#{pane_id}"], |t| {
        !t.lines().any(|l| l == second)
    });
    assert!(
        d.here(&["list-panes", "-a", "-F", "#{pane_id}"])
            .lines()
            .any(|l| l == first),
        "the other view of that pane was closed too"
    );
}

/// Send a file's tests: an agent as tmux names it on host-b, bracketed paste on, at its prompt, whose tty echoes what reaches it; -icrnl, so
/// that an Enter would show as ^M where it can be seen (tests/client.rs send_file_pastes_its_path_into_an_agent_and_never_sends).
const AN_AGENT: &str = "exec bash -c 'stty -icrnl; printf \"\\033[?2004hREADY\"; exec -a claude bash -c \"while :; do sleep 100; done\"'";

impl Desk {
    /// A window of host-b at `at` that runs `program`, once `command` is in front there: its pane's number.
    fn pane_running(&self, at: &str, program: &str, command: &str) -> String {
        self.lab
            .h
            .tmux("host-b", &["new-window", "-d", "-t", at, program]);
        daneel_lab::until(
            &format!("{command} in front at {at}"),
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(10),
            || {
                let c = self.lab.h.tmux(
                    "host-b",
                    &["display-message", "-p", "-t", at, "#{pane_current_command}"],
                );
                if c.trim() == command { Ok(()) } else { Err(c) }
            },
        );
        let id = self
            .lab
            .h
            .tmux("host-b", &["display-message", "-p", "-t", at, "#{pane_id}"]);
        id.trim().trim_start_matches('%').to_owned()
    }

    /// The folders of Daneel's files on host-b, each a send's.
    fn files_there(&self) -> Vec<std::path::PathBuf> {
        let dir = self.lab.h.path("host-b/homedir/.local/state/daneel/files");
        let mut all: Vec<_> = std::fs::read_dir(dir)
            .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        all.sort();
        all
    }

    #[track_caller]
    fn files_become(&self, n: usize) -> Vec<std::path::PathBuf> {
        daneel_lab::until(
            &format!("{n} folders of files on host-b"),
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(20),
            || {
                let f = self.files_there();
                if f.len() == n {
                    Ok(f)
                } else {
                    Err(format!("{f:?}"))
                }
            },
        )
    }

    /// Send a file's popup for host-b's pane `pane`, in the pane of `here` that this terminal shows, until its field asks for a file.
    fn send_popup(&self, pane: &str) {
        let line = format!(
            "clear; {} send-file --popup host-b {} {pane}; echo rc $?",
            env!("CARGO_BIN_EXE_daneel"),
            self.server("host-b").trim(),
        );
        self.lab
            .h
            .press_when("here", "main:0", "$", &[&line, "Enter"]);
        self.sees(0, "drop a file here");
    }

    /// What a terminal does with a drop (kitty pastes the paths as text): a bracketed paste into the terminal of `here`, once `when` shows.
    fn drop_in(&self, when: &str, text: &str) {
        let pasted = format!("\x1b[200~{text}\x1b[201~");
        self.out.press_when("lab:0", when, &["-l", &pasted]);
    }

    /// host-b's pane at `at` as its tty echoed it, wrapped lines joined.
    fn shows_there(&self, at: &str) -> String {
        self.lab
            .h
            .tmux("host-b", &["capture-pane", "-p", "-J", "-t", at])
    }

    /// The path of a send's file there ends that pane's last line, between the paste's markers, and nothing after it: no Enter (^M).
    #[track_caller]
    fn pasted_last(&self, at: &str, folder: &std::path::Path, name: &str) {
        let hex = folder.file_name().expect("name").to_str().expect("UTF-8");
        let end = format!("/daneel/files/{hex}/{name}^[[201~");
        daneel_lab::until(
            "the path in the prompt, its markers closed",
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(10),
            || {
                let t = self.shows_there(at);
                if t.contains(&end) { Ok(()) } else { Err(t) }
            },
        );
        let shown = self.shows_there(at);
        assert_eq!(
            shown.trim_end().lines().last().map(str::trim_end),
            shown.lines().find(|l| l.contains(&end)).map(str::trim_end),
            "something came after the path: {shown:?}"
        );
        assert!(
            shown.trim_end().ends_with("^[[201~"),
            "an Enter after it: {shown:?}"
        );
    }
}

/// A file with a blank in its name, dropped on Send a file's popup as it is and quoted as a shell prompt's drop is: ⏎ says what would be
/// sent (its name there, its size, the machine), ⏎ again sends it, and its path there alone goes into the agent's prompt, no Enter after it.
#[test]
fn send_a_file_pastes_a_dropped_path_and_never_sends() {
    let Some(d) = Desk::new("osend") else { return };
    let pane = d.pane_running("main:7", AN_AGENT, "claude");
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:7", "@claude", "idle"],
    );
    let dir = d.lab.h.path("drop");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let file = dir.join("report 1.txt");
    std::fs::write(&file, b"hello there").expect("write");
    let f = file.to_str().expect("UTF-8");
    for (n, dropped) in [(1, f.to_owned()), (2, format!("'{f}'"))] {
        let before = d.files_there();
        d.send_popup(&pane);
        d.drop_in("drop a file here", &dropped);
        d.out.press_when("lab:0", "report 1.txt", &["Enter"]);
        d.out.press_when(
            "lab:0",
            "report 1.txt → report_1.txt · 11 B · to host-b",
            &["Enter"],
        );
        d.sees(0, "rc 0");
        let all = d.files_become(n);
        let newest = all
            .iter()
            .find(|p| !before.contains(p))
            .expect("a new folder");
        assert_eq!(
            std::fs::read(newest.join("report_1.txt")).expect("read there"),
            b"hello there",
            "{dropped}"
        );
        d.pasted_last("main:7", newest, "report_1.txt");
    }
}

/// The negatives of the paste: into a pane that runs a shell nothing goes, the file is there and the popup says where, c copies the path
/// and p is not offered (Daneel types nothing into a shell); into an agent that works nothing goes either, and p pastes once it is at its
/// prompt again.
#[test]
fn send_a_file_pastes_nothing_into_a_shell_or_an_agent_that_works() {
    let Some(d) = Desk::new("osendno") else {
        return;
    };
    let shell = d.pane_running("main:8", "exec sh", "sh");
    let agent = d.pane_running("main:7", AN_AGENT, "claude");
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:7", "@claude", "working"],
    );
    let file = d.lab.h.path("note.txt");
    std::fs::write(&file, b"hello there").expect("write");
    let f = file.to_str().expect("UTF-8");
    d.send_popup(&shell);
    d.drop_in("drop a file here", f);
    d.out.press_when("lab:0", "note.txt", &["Enter"]);
    d.out.press_when("lab:0", "to host-b", &["Enter"]);
    let seen = d.sees(0, "c copy the path");
    assert!(
        seen.contains("not pasted: it runs no agent") && !seen.contains("p try again"),
        "{seen}"
    );
    let folder = d.files_become(1).remove(0);
    assert!(folder.join("note.txt").is_file());
    let there = d.shows_there("main:8");
    assert!(
        !there.contains("note.txt") && !there.contains("daneel"),
        "something reached the shell: {there:?}"
    );
    d.out.press_when("lab:0", "c copy the path", &["c"]);
    // (a long path there is wrapped: its words are not on one line)
    d.sees(0, "copied:");
    let hex = folder.file_name().expect("name").to_str().expect("UTF-8");
    let copied = d.here(&["show-buffer"]);
    assert!(
        copied.ends_with(&format!("/daneel/files/{hex}/note.txt")),
        "{copied:?}"
    );
    d.out.press_when("lab:0", "copied:", &["Escape"]);
    d.sees(0, "rc 0");
    // an agent that works: nothing pasted, p offered; at its prompt again p pastes it
    d.send_popup(&agent);
    d.drop_in("drop a file here", f);
    d.out.press_when("lab:0", "note.txt", &["Enter"]);
    d.out.press_when("lab:0", "to host-b", &["Enter"]);
    let seen = d.sees(0, "p try again");
    assert!(seen.contains("not pasted: it is working"), "{seen}");
    let all = d.files_become(2);
    let newest = all.iter().find(|p| **p != folder).expect("the second");
    assert!(
        !d.shows_there("main:7").contains("daneel/files"),
        "something reached the agent that works"
    );
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:7", "@claude", "idle"],
    );
    d.out.press_when("lab:0", "p try again", &["p"]);
    d.sees(0, "rc 0");
    d.pasted_last("main:7", newest, "note.txt");
}

/// A drop on a tab itself is never a wish to send a file: a path dropped on a view of host-b's pane arrives there as text, and no
/// file goes.
#[test]
fn a_path_dropped_on_a_tab_sends_no_file() {
    let Some(d) = Desk::new("osendtab") else {
        return;
    };
    let file = d.lab.h.path("note.txt");
    std::fs::write(&file, b"hello there").expect("write");
    d.open("host-b");
    d.sees(0, "THIS IS host-b");
    d.drop_in("THIS IS host-b", file.to_str().expect("UTF-8"));
    daneel_lab::until(
        "the path there as text",
        std::time::Duration::from_secs(5),
        std::time::Duration::from_millis(10),
        || {
            let t = d.shows_there("main:1");
            if t.contains("note.txt") {
                Ok(())
            } else {
                Err(t)
            }
        },
    );
    assert!(d.files_there().is_empty(), "{:?}", d.files_there());
}

/// Esc while a file is sent: ssh ends at once (the stop flag), and the far side, its input cut, leaves nothing there. Here ssh is given one
/// block of the file and then nothing for 30 s, so that the send is caught with its folder made there.
#[test]
fn esc_while_a_file_is_sent_leaves_nothing_there() {
    let Some(d) = Desk::new("osendesc") else {
        return;
    };
    let agent = d.pane_running("main:7", AN_AGENT, "claude");
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:7", "@claude", "idle"],
    );
    let slow = "#!/bin/sh\ncase \"$*\" in *' put '*) { dd bs=4096 count=1 2>/dev/null; sleep 30; cat; } | ssh \"$@\"; exit $? ;; esac\nexec ssh \"$@\"\n";
    daneel_lab::write_program(&d.lab.h.path("ssh"), slow);
    let file = d.lab.h.path("big.bin");
    std::fs::write(&file, vec![b'x'; 1_000_000]).expect("write");
    d.send_popup(&agent);
    d.drop_in("drop a file here", file.to_str().expect("UTF-8"));
    d.out.press_when("lab:0", "big.bin", &["Enter"]);
    d.out.press_when("lab:0", "to host-b", &["Enter"]);
    d.sees(0, "sending");
    // its folder is made there before a byte is read: the send is under way
    d.files_become(1);
    d.out.press_when("lab:0", "sending", &["Escape"]);
    d.sees(0, "rc 0");
    d.files_become(0);
    assert!(
        !d.shows_there("main:7").contains("daneel/files"),
        "a path reached the agent"
    );
}

/// The file confirmed is the one sent: another put at its path between the confirm and its ⏎ (renamed over it) is refused, and nothing goes.
#[test]
fn a_file_swapped_after_its_confirm_is_not_sent() {
    let Some(d) = Desk::new("osendswap") else {
        return;
    };
    let agent = d.pane_running("main:7", AN_AGENT, "claude");
    d.lab.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:7", "@claude", "idle"],
    );
    let shown = d.lab.h.path("shown.txt");
    std::fs::write(&shown, b"hello there").expect("write");
    let other = d.lab.h.path("other.txt");
    std::fs::write(&other, b"a secret!!!").expect("write");
    d.send_popup(&agent);
    d.drop_in("drop a file here", shown.to_str().expect("UTF-8"));
    d.out.press_when("lab:0", "shown.txt", &["Enter"]);
    let confirm = "shown.txt → shown.txt · 11 B · to host-b";
    d.sees(0, confirm);
    std::fs::rename(&other, &shown).expect("rename");
    d.out.press_when("lab:0", confirm, &["Enter"]);
    d.sees(0, "not the file that was shown");
    assert!(d.files_there().is_empty(), "{:?}", d.files_there());
    assert!(!d.shows_there("main:7").contains("daneel/files"));
    d.out
        .press_when("lab:0", "not the file that was shown", &["Escape"]);
    d.sees(0, "rc 0");
}

impl Desk {
    /// A window of `here` at `at` that runs `program`, once `command` is in front: its pane's number.
    fn here_running(&self, at: &str, program: &str, command: &str) -> String {
        self.here(&["new-window", "-d", "-t", at, program]);
        self.wait(
            &["display-message", "-p", "-t", at, "#{pane_current_command}"],
            |c| c.trim() == command,
        );
        let id = self.here(&["display-message", "-p", "-t", at, "#{pane_id}"]);
        id.trim().trim_start_matches('%').to_owned()
    }
}

/// On this machine nothing is copied: the popup pastes the file's own path, a blank in it, into an agent's prompt here, no Enter after it;
/// into a shell here nothing goes.
#[test]
fn send_a_file_on_this_machine_pastes_its_own_path() {
    let Some(d) = Desk::with("osendhere", true) else {
        return;
    };
    let agent = d.here_running("main:7", AN_AGENT, "claude");
    d.here(&["set-option", "-p", "-t", "main:7", "@claude", "idle"]);
    let shell = d.here_running("main:8", "exec sh", "sh");
    let dir = d.lab.h.path("drop");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let file = dir.join("report 1.txt");
    std::fs::write(&file, b"hello there").expect("write");
    let real = std::fs::canonicalize(&file).expect("real");
    let real = real.to_str().expect("UTF-8");
    let server = d.here(&["display-message", "-p", "#{pid}-#{start_time}"]);
    let popup = |pane: &str| {
        let line = format!(
            "clear; {} send-file --popup here {} {pane}; echo rc $?",
            env!("CARGO_BIN_EXE_daneel"),
            server.trim(),
        );
        d.lab.h.press_when("here", "main:0", "$", &[&line, "Enter"]);
        d.sees(0, "drop a file here");
        d.drop_in("drop a file here", file.to_str().expect("UTF-8"));
        d.out.press_when("lab:0", "report 1.txt", &["Enter"]);
        d.out
            .press_when("lab:0", "report 1.txt · 11 B · on this machine", &["Enter"]);
    };
    popup(&agent);
    d.sees(0, "rc 0");
    let end = format!("{real}^[[201~");
    d.wait(&["capture-pane", "-p", "-J", "-t", "main:7"], |t| {
        t.contains(&end)
    });
    let shown = d.here(&["capture-pane", "-p", "-J", "-t", "main:7"]);
    assert!(
        shown.trim_end().ends_with(&end),
        "something came after the path: {shown:?}"
    );
    popup(&shell);
    // (wrapped where the path is long)
    d.sees(0, "not pasted: it runs");
    assert!(
        !d.here(&["capture-pane", "-p", "-t", "main:8"])
            .contains("report"),
        "something reached the shell"
    );
    d.out.press_when("lab:0", "c copy the path", &["Escape"]);
    d.sees(0, "rc 0");
    assert!(
        d.files_there().is_empty(),
        "nothing is copied: {:?}",
        d.files_there()
    );
}
