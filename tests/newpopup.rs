//! `daneel new --popup` on this machine's own host, driven: the dialog in a pane of a lab tmux (this machine), a second lab tmux that holds a real
//! client attached to the first. Board 46: with "go to it" the client that ran the dialog is taken to the new window.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_lab::{Server, tmux_present, until};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Lab {
    /// This machine's tmux: the dialog runs in its window 0, the new window is made in it.
    me: Server,
    /// Holds the attached client.
    _outer: Server,
}

impl Lab {
    fn new(test: &str) -> Self {
        let me = Server::start(test);
        let outer = Server::start(&format!("{test}-o"));
        let cfg = me.root().join("home/.config/daneel");
        std::fs::create_dir_all(&cfg).expect("config dir");
        std::fs::write(
            cfg.join("config.toml"),
            format!("[tmux]\nsocket = \"{}\"\n", me.sock()),
        )
        .unwrap();
        std::fs::write(cfg.join("local.toml"), "[self]\nname = \"host-b\"\n").unwrap();
        std::fs::create_dir_all(me.root().join("home/proj")).unwrap();
        me.ok(&["resize-window", "-t", "lab:0", "-x", "120", "-y", "30"]);
        let attach = format!(
            "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 tmux -u -S {} attach -t lab",
            me.sock()
        );
        outer.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
        Lab { me, _outer: outer }
    }

    fn client(&self) -> String {
        until(
            "a client attached to this machine's tmux",
            Duration::from_secs(5),
            Duration::from_millis(10),
            || {
                let l = self.me.ok(&["list-clients", "-F", "#{client_name}"]);
                l.lines().next().map(str::to_owned).ok_or(l)
            },
        )
    }

    fn screen(&self) -> String {
        self.me.ok(&["capture-pane", "-p", "-t", "lab:0"])
    }

    #[track_caller]
    fn sees(&self, what: &str) -> String {
        until(
            &format!("the dialog to say {what:?}"),
            Duration::from_secs(5),
            Duration::from_millis(10),
            || {
                let s = self.screen();
                if s.contains(what) { Ok(s) } else { Err(s) }
            },
        )
    }

    fn send(&self, keys: &[&str]) {
        for k in keys {
            self.me.ok(&["send-keys", "-t", "lab:0", k]);
        }
    }
}

#[test]
fn it_takes_the_client_to_the_window_it_made_on_this_machine() {
    if !tmux_present() {
        return;
    }
    let l = Lab::new("newpop");
    let client = l.client();
    let first = l.me.ok(&["list-clients", "-F", "#{window_id}"]);
    assert_eq!(
        first,
        l.me.ok(&["display-message", "-p", "-t", "lab:0", "#{window_id}"])
    );
    let folder = l.me.root().join("home/proj");
    let line = format!(
        "DANEEL_CLIENT='{client}' {} new --popup --on host-b '{}'; echo rc $?; exec sleep 1000",
        env!("CARGO_BIN_EXE_daneel"),
        folder.display()
    );
    l.me.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    let s = l.sees("go to it");
    assert!(s.contains("host-b"), "{s}");
    assert!(
        s.contains("tab completes, on host-b") && !s.contains("[host-b]"),
        "board 46: the folder's hint, the host chosen without brackets: {s}"
    );
    // shell is the last program: the agent programs are not on the lab's PATH
    l.send(&["Tab"]);
    let s = l.sees("(•) claude");
    // each Right waits for its redraw: checked before the screen moved, four quick Rights went round to claude again under a loaded run
    let chosen = |s: &str| {
        s.split("(•) ")
            .nth(1)
            .and_then(|r| r.split_whitespace().next())
            .unwrap_or("")
            .to_owned()
    };
    for _ in 0..4 {
        let now = chosen(&l.screen());
        if now == "shell" {
            break;
        }
        l.send(&["Right"]);
        until(
            "Right to move the choice",
            Duration::from_secs(10),
            Duration::from_millis(10),
            || {
                let s = l.screen();
                if chosen(&s) != now { Ok(()) } else { Err(s) }
            },
        );
    }
    let s2 = l.sees("(•) shell");
    assert!(s2.contains("go to it"), "{s}\n{s2}");
    l.send(&["Enter"]);
    let made = l.me.wait(
        &["list-windows", "-F", "#{window_id} #{pane_current_path}"],
        |w| w.lines().any(|x| x.ends_with(folder.to_str().unwrap())),
    );
    let new = made
        .lines()
        .find(|x| x.ends_with(folder.to_str().unwrap()))
        .and_then(|x| x.split(' ').next())
        .unwrap()
        .to_owned();
    let want = format!("{client} {new}");
    until(
        "the client on the new window",
        Duration::from_secs(5),
        Duration::from_millis(10),
        || {
            let c =
                l.me.ok(&["list-clients", "-F", "#{client_name} #{window_id}"]);
            if c.lines().any(|x| x == want) {
                Ok(())
            } else {
                Err(c)
            }
        },
    );
    let seen = l.me.ok(&["capture-pane", "-p", "-t", "lab:0"]);
    assert!(!seen.contains("not opened here"), "{seen}");
}

/// Stands for the service: it answers the panel's question with what it is told (tests/panel.rs's, without snoozes).
struct Fake;

impl Fake {
    fn start(runtime: &Path, answer: &str) -> Self {
        let dir = runtime.join("daneel/s");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let l = UnixListener::bind(dir.join("client")).expect("bind");
        let answer = Arc::new(Mutex::new(answer.to_owned()));
        let says = answer.clone();
        // ends with the test
        std::thread::spawn(move || {
            for peer in l.incoming() {
                let mut peer = peer.expect("a peer");
                let mut line = String::new();
                let _ = BufReader::new(&peer).read_line(&mut line);
                if line.starts_with("panel ") {
                    let text = says.lock().expect("lock").clone();
                    let _ = peer.write_all(text.as_bytes());
                }
            }
        });
        Fake
    }
}

fn pane(path: &str) -> String {
    format!(
        r#"{{"session":"main","window":0,"window_id":0,"pane_id":0,"window_name":"shell","command":"sh","state":"idle","block":null,"claude_session":null,"opencode_session":null,"window_active":true,"pane_active":true,"attached":0,"activity":9999999999,"path":"{path}","title":""}}"#
    )
}

/// Five hosts as the service says them: host-a this machine and ready, host-b ready (its pane in /srv/y, last in the answer), host-c reconnecting, host-d
/// off (silent for over a day), host-e that a person must fix.
fn states() -> String {
    let up = |n: &str, panes: &str| {
        format!(
            r#"{{"host":"{n}","ok":true,"current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{panes}]}}"#
        )
    };
    let err = |n: &str, code: &str, age: u64| {
        format!(
            r#"{{"host":"{n}","ok":false,"current":true,"age_ms":{age},"error":{{"code":"{code}","message":"gone"}},"panes":[]}}"#
        )
    };
    format!(
        r#"{{"hosts":[{},{{"host":"host-c","ok":false,"current":false,"age_ms":1,"panes":[]}},{},{},{}]}}"#,
        up("host-a", &pane("/srv/x")),
        err("host-d", "host_timeout", 100_000_000),
        err("host-e", "host_auth", 1),
        up("host-b", &pane("/srv/y"))
    )
}

/// A lab tmux whose window 0 runs `daneel ARGS` as the service's client, with a fake service.
struct Fed {
    s: Server,
    runtime: std::path::PathBuf,
    _fake: Fake,
}

impl Fed {
    fn new(test: &str) -> Self {
        let s = Server::start(test);
        s.ok(&["resize-window", "-t", "lab:0", "-x", "120", "-y", "40"]);
        let dir = s.root().join("c/daneel");
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(
            dir.join("config.json"),
            r#"{"self":{"name":"host-a"},"hosts":{"host-a":{},"host-b":{},"host-c":{},"host-d":{},"host-e":{}},"ssh":{"program":"/bin/false"}}"#,
        )
        .expect("write");
        let runtime = s.root().join("r");
        std::fs::create_dir_all(&runtime).expect("mkdir");
        let fake = Fake::start(&runtime, &states());
        Fed {
            s,
            runtime,
            _fake: fake,
        }
    }

    fn run(&self, args: &str) {
        let cmd = format!(
            "cd /; env -u TMUX TZ=UTC HOME={0} XDG_CONFIG_HOME={0}/c XDG_RUNTIME_DIR={1} TMUX_TMPDIR={1} {2} {args}; echo rc $?; exec sleep 1000",
            self.s.root().display(),
            self.runtime.display(),
            env!("CARGO_BIN_EXE_daneel")
        );
        self.s.ok(&["respawn-pane", "-k", "-t", "lab:0", &cmd]);
    }

    #[track_caller]
    fn sees(&self, what: &str) -> String {
        self.s
            .wait(&["capture-pane", "-p", "-t", "lab:0"], |t| t.contains(what))
    }

    fn key(&self, k: &str) {
        self.s.ok(&["send-keys", "-t", "lab:0", k]);
    }
}

/// Audit 5: the service's states reach the dialog: ready hosts first, a reconnecting one and one that a person must fix greyed with their
/// reason and ⏎ off, an off one not offered; asked for by name an off one is shown, chosen, ⏎ off, and never becomes this machine.
#[test]
fn the_hosts_are_as_the_service_says() {
    if !tmux_present() {
        return;
    }
    let f = Fed::new("newstates");
    f.run("new --popup");
    let s = f.sees("not now");
    let row = s
        .lines()
        .find(|l| l.contains("host-a"))
        .expect("the host row");
    assert!(
        row.contains("host-b")
            && row.contains("host-c ◐ not now")
            && row.contains("host-e ◐ not now"),
        "{s}"
    );
    assert!(!s.contains("host-d"), "an off host is not offered: {s}");
    let (a, b, c, e) = (
        row.find("host-a"),
        row.find("host-b"),
        row.find("host-c"),
        row.find("host-e"),
    );
    assert!(
        a < b && b < c && c < e,
        "ready first, the others after: {s}"
    );
    // host, then ←→ to host-c (reconnecting), then host-e (a person must fix it)
    f.key("BTab");
    f.key("Right");
    f.key("Right");
    let s = f.sees("host-c is reconnecting");
    f.key("Enter");
    f.key("Right");
    let s2 = f.sees("host-e needs you to fix its connection");
    assert!(
        !s.contains("creating on") && !s2.contains("creating on"),
        "{s2}"
    );
    // asked for by name, off: shown with its reason, chosen, and ⏎ stays off
    f.run("new --popup --on host-d /srv/x");
    let s = f.sees("host-d is off");
    assert!(
        s.contains("host-d ◐ not now") && s.contains("tab completes, on host-d"),
        "{s}"
    );
    f.key("Enter");
    let s = f.sees("host-d is off");
    assert!(!s.contains("creating on"), "{s}");
    // not in the configuration: the command says so, nothing is opened
    f.run("new --popup --on nowhere");
    f.sees("rc 2");
    let s = f.sees("no host \"nowhere\"");
    assert!(!s.contains("new session"), "{s}");
}

/// Audit 5: `n` in a running panel opens the dialog with the row's host and folder.
#[test]
fn n_in_the_panel_opens_the_dialog_for_the_row() {
    if !tmux_present() {
        return;
    }
    let f = Fed::new("newpanel");
    f.run("panel");
    f.sees("/srv/y");
    // the last row: host-b's pane
    f.key("End");
    f.key("n");
    let s = f.sees("tab completes, on host-b");
    assert!(s.contains("/srv/y"), "{s}");
}

/// Audit 5: the palette's `@host › new` opens the dialog on that host.
#[test]
fn the_palettes_host_new_opens_the_dialog_on_that_host() {
    if !tmux_present() {
        return;
    }
    let f = Fed::new("newpalette");
    f.run("palette");
    f.sees("esc close");
    f.s.ok(&["send-keys", "-t", "lab:0", "-l", "host-b › new"]);
    f.sees("1 of ");
    f.key("Enter");
    let s = f.sees("tab completes, on host-b");
    assert!(s.contains("new session"), "{s}");
}

/// Audit 1, driven: `new --popup` in the login's home folder lists it itself: the parent's refusal is no error on the folder.
#[test]
fn the_home_folder_handed_over_is_valid() {
    if !tmux_present() {
        return;
    }
    let l = Lab::new("newhome");
    let home = l.me.root().join("home");
    let line = format!(
        "{} new --popup --on host-b '{}'; echo rc $?; exec sleep 1000",
        env!("CARGO_BIN_EXE_daneel"),
        home.display()
    );
    l.me.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    let s = l.sees("go to it");
    // the answer of the host to the first ask comes before the footer says anything else
    let s2 = until(
        "the footer",
        Duration::from_secs(5),
        Duration::from_millis(10),
        || {
            let t = l.screen();
            if t.contains("tab completes") && !t.contains("asking") {
                Ok(t)
            } else {
                Err(t)
            }
        },
    );
    assert!(
        !s.contains("is not in your home") && !s2.contains("is not in your home"),
        "{s2}"
    );
    assert!(!s2.contains("outside_home"), "{s2}");
}

/// Audit 3: the real agent says the login's home, so a recent folder in it reads `~/…` in the dialog (it is sent absolute).
#[test]
fn a_recent_folder_in_the_home_is_shown_from_it() {
    if !tmux_present() {
        return;
    }
    let l = Lab::new("newrecent");
    let deep = l.me.root().join("home/proj/deep");
    std::fs::create_dir_all(&deep).expect("mkdir");
    let deep = deep.to_str().expect("UTF-8");
    l.me.ok(&[
        "new-window",
        "-d",
        "-t",
        "lab:",
        "-c",
        deep,
        "exec sleep 1000",
    ]);
    let line = format!(
        "{} new --popup --on host-b; echo rc $?; exec sleep 1000",
        env!("CARGO_BIN_EXE_daneel")
    );
    l.me.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    let s = l.sees("~/proj/deep");
    assert!(!s.contains(deep), "{s}");
}

/// Audit 5: the time on the last progress line is the time since ⏎, not since the dialog opened. The popup closes as the tab opens, so the
/// frame is read from what the pane was sent (pipe-pane).
#[test]
fn the_time_counts_from_enter() {
    if !tmux_present() {
        return;
    }
    let l = Lab::new("newtime");
    // a tmux that takes 0.6 s to make the window: a time that is not counted at all would say 0.0
    let slow = l.me.root().join("slow");
    std::fs::create_dir_all(&slow).expect("mkdir");
    let real = std::env::var_os("PATH")
        .and_then(|p| std::env::split_paths(&p).find(|d| d.join("tmux").is_file()))
        .expect("tmux on the PATH")
        .join("tmux");
    daneel_lab::write_program(
        &slow.join("tmux"),
        &format!(
            "#!/bin/sh\ncase \"$*\" in *new-window*) sleep 0.6 ;; esac\nexec '{}' \"$@\"\n",
            real.display()
        ),
    );
    let folder = l.me.root().join("home/proj");
    let line = format!(
        "PATH='{}':$PATH {} new --popup --on host-b '{}'; exec sleep 1000",
        slow.display(),
        env!("CARGO_BIN_EXE_daneel"),
        folder.display()
    );
    l.me.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    l.sees("go to it");
    let log = l.me.root().join("pane.log");
    l.me.ok(&[
        "pipe-pane",
        "-t",
        "lab:0",
        &format!("cat >> '{}'", log.display()),
    ]);
    l.send(&["Tab"]);
    for p in ["opencode", "codex", "shell"] {
        l.send(&["Right"]);
        l.sees(&format!("(•) {p}"));
    }
    std::thread::sleep(Duration::from_millis(2500)); // sleep: the dialog stays open this long before ⏎; counted from its start the line would say 2.5 s or more
    l.send(&["Enter"]);
    let said = until(
        "the last progress line",
        Duration::from_secs(10),
        Duration::from_millis(10),
        || {
            let t = std::fs::read(&log).unwrap_or_default();
            let t = String::from_utf8_lossy(&t).into_owned();
            // the frame is drawn by cells that changed: the escape sequences between the words go
            let mut plain = String::new();
            let mut cs = t.chars();
            while let Some(c) = cs.next() {
                if c == '\u{1b}' {
                    if cs.next() == Some('[') {
                        for e in cs.by_ref() {
                            if ('@'..='~').contains(&e) {
                                break;
                            }
                        }
                    }
                } else {
                    plain.push(c);
                }
            }
            let t = plain;
            let n: Option<f64> = t.split("going there… ").nth(1).and_then(|a| {
                a.chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect::<String>()
                    .parse()
                    .ok()
            });
            n.ok_or_else(|| format!("{t:?}"))
        },
    );
    assert!(
        (0.5..2.4).contains(&said),
        "{said} s: under 0.5 it was not counted, over 2.4 from the dialog's start"
    );
}

/// New session…'s name field: a name that begins with a minus and reads as a command line is the new window's name, and nothing else changes.
#[test]
fn a_new_session_takes_a_name_that_is_a_command_line() {
    if !tmux_present() {
        return;
    }
    let l = Lab::new("newminus");
    let client = l.client();
    l.me.ok(&["set-option", "-g", "automatic-rename", "off"]);
    let tabs = || {
        l.me.ok(&["list-windows", "-a", "-F", "#{window_id} #{window_name}"])
    };
    let server = || l.me.ok(&["display-message", "-p", "#{pid}"]);
    let (before, was) = (tabs(), server());
    let line = format!(
        "DANEEL_CLIENT='{client}' {} new --popup --on host-b '{}'; echo rc $?; exec sleep 1000",
        env!("CARGO_BIN_EXE_daneel"),
        l.me.root().join("home/proj").display()
    );
    l.me.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    l.me.press_when("lab:0", "go to it", &["Tab"]);
    for program in ["(•) claude", "(•) opencode", "(•) codex"] {
        l.me.press_when("lab:0", program, &["Right"]);
    }
    let name = "-t x; kill-server #{pid}";
    l.me.press_when("lab:0", "(•) shell", &["Tab"]);
    l.me.press_when("lab:0", "(•) shell", &["-l", "--", name]);
    l.me.press_when("lab:0", name, &["Enter"]);
    let after = l.me.wait(
        &["list-windows", "-a", "-F", "#{window_id} #{window_name}"],
        |t| t.lines().count() > before.lines().count(),
    );
    let new: Vec<&str> = after
        .lines()
        .filter(|l| !before.lines().any(|b| b == *l))
        .collect();
    assert_eq!(new.len(), 1, "{before}\n--\n{after}");
    assert_eq!(
        new[0].split_once(' ').map(|(_, n)| n),
        Some(name),
        "{after}"
    );
    assert!(
        before.lines().all(|b| after.lines().any(|a| a == b)),
        "{after}"
    );
    assert_eq!(server(), was);
}
