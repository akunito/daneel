//! Getting into the terminal and out of it again, whatever the way.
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
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Not an example: `cargo test --test terminal` would run one as it was built some other time.
const KEYS: &str = env!("CARGO_BIN_EXE_keys");

const PANE: &str = "lab:0";

/// A pane in which a shell says what the terminal is like before and after.
fn pane(name: &str) -> Server {
    let s = Server::start(name);
    // Its own answer to a question that no terminal is there to answer, or every Escape takes half a second.
    s.ok(&["set-option", "-g", "window-style", "fg=white,bg=black"]);
    let sh = format!(
        "stty -g >{0}/a; echo before; {1}; echo rc $? >{0}/rc; stty -g >{0}/b; echo after; exec sleep 1000",
        s.root().display(),
        KEYS
    );
    let file = s.root().join("sh");
    std::fs::write(&file, sh).expect("write");
    s.ok(&[
        "respawn-pane",
        "-k",
        "-t",
        PANE,
        &format!("sh {}", file.display()),
    ]);
    s.wait(&["capture-pane", "-p", "-t", PANE], |t| {
        t.starts_with("80x24")
    });
    s
}

/// The program is gone, and the terminal as if it had never been there.
#[track_caller]
fn ended(s: &Server, rc: &str) {
    s.wait(&["capture-pane", "-p", "-S", "-", "-t", PANE], |t| {
        t.contains("before\n") && t.contains("after")
    });
    let read = |f: &str| std::fs::read_to_string(s.root().join(f)).expect(f);
    assert_eq!(read("rc"), format!("rc {rc}\n"));
    assert_eq!(read("a"), read("b"));
    let modes = "#{alternate_on} #{cursor_flag} #{wrap_flag} #{bracket_paste_flag}";
    let f = s.ok(&["display-message", "-p", "-t", PANE, modes]);
    assert!(f == "0 1 1 0", "{f}");
}

fn pid(s: &Server) -> String {
    let shell = s.ok(&["display-message", "-p", "-t", PANE, "#{pane_pid}"]);
    let o = Command::new("pgrep")
        .args(["-P", &shell, "keys"])
        .output()
        .expect("pgrep");
    let pid = String::from_utf8(o.stdout)
        .expect("utf-8")
        .trim()
        .to_owned();
    assert!(!pid.is_empty(), "not running");
    pid
}

/// Those in the panes and popups of this server.
#[track_caller]
fn running(s: &Server) -> String {
    let o = Command::new("pgrep")
        .args(["-fx", KEYS])
        .output()
        .expect("pgrep");
    let all = String::from_utf8(o.stdout).expect("utf-8");
    let ours = |p: &&str| {
        std::fs::read(format!("/proc/{p}/environ"))
            .is_ok_and(|e| String::from_utf8_lossy(&e).contains(s.sock()))
    };
    let mine: Vec<&str> = all.lines().filter(ours).collect();
    assert_eq!(mine.len(), 1, "{all:?}");
    mine[0].to_owned()
}

#[track_caller]
fn gone(pid: &str) {
    let end = Instant::now() + Duration::from_secs(1);
    let proc = format!("/proc/{pid}");
    daneel_lab::until(
        "it to end",
        Duration::from_secs(2),
        Duration::from_millis(10),
        || {
            if !std::path::Path::new(&proc).exists() {
                return Ok(());
            }
            if Instant::now() > end {
                let _ = Command::new("kill").args(["-KILL", pid]).status();
                panic!("still running");
            }
            Err("still running".to_owned())
        },
    );
}

#[test]
fn every_way_out_leaves_the_terminal_as_it_was() {
    if !tmux_present() {
        return;
    }
    for (i, (how, rc)) in [
        ("q", "0"),
        ("!", "134"),
        ("-TERM", "9"),
        ("-HUP", "9"),
        ("-INT", "9"),
        ("-QUIT", "9"),
    ]
    .into_iter()
    .enumerate()
    {
        let s = pane(&format!("out{i}"));
        if how.starts_with('-') {
            assert!(
                Command::new("kill")
                    .args([how, &pid(&s)])
                    .status()
                    .expect("kill")
                    .success()
            );
        } else {
            s.ok(&["send-keys", "-t", PANE, how]);
        }
        ended(&s, rc);
    }
}

#[test]
fn keys_arrive() {
    if !tmux_present() {
        return;
    }
    let s = pane("keys");
    let shows = |what: &str| {
        s.wait(&["capture-pane", "-pJ", "-t", PANE], |t| {
            t.lines().nth(1).is_some_and(|l| l.trim_end() == what)
        })
    };
    s.ok(&["send-keys", "-t", PANE, "a", "Up", "Enter", "C-c"]);
    shows("Char('a') Up Enter Ctrl('c')");
    // On its own, soon.
    let t = Instant::now();
    s.ok(&["send-keys", "-t", PANE, "Escape"]);
    shows("Char('a') Up Enter Ctrl('c') Esc");
    assert!(
        t.elapsed() < Duration::from_millis(400),
        "{:?}",
        t.elapsed()
    );
    s.ok(&["send-keys", "-t", PANE, "M-j"]);
    shows("Char('a') Up Enter Ctrl('c') Esc Esc Char('j')");
    // A paste is no keys: not its `q`, not its line end.
    s.ok(&["set-buffer", "q\nq"]);
    s.ok(&["paste-buffer", "-p", "-t", PANE]);
    shows("Char('a') Up Enter Ctrl('c') Esc Esc Char('j') \"q\\rq\"");
    s.ok(&["send-keys", "-t", PANE, "q"]);
    ended(&s, "0");
}

/// Whoever had the terminal while it was stopped has left it in another state.
#[test]
fn stopped_and_continued_it_goes_on() {
    if !tmux_present() {
        return;
    }
    let s = pane("cont");
    let pid = running(&s);
    let kill = |how: &str| {
        assert!(
            Command::new("kill")
                .args([how, &pid])
                .status()
                .expect("kill")
                .success()
        )
    };
    kill("-STOP");
    let tty = s.ok(&["display-message", "-p", "-t", PANE, "#{pane_tty}"]);
    let o = Command::new("stty")
        .args(["-F", &tty, "sane"])
        .output()
        .expect("stty");
    assert!(o.status.success(), "{o:?}");
    std::fs::write(&tty, "\x1b[?2004l\x1b[1;1Hover").expect("write");
    s.wait(&["capture-pane", "-p", "-t", PANE], |t| {
        t.starts_with("over")
    });
    kill("-CONT");
    s.wait(&["capture-pane", "-p", "-t", PANE], |t| {
        t.starts_with("80x24")
    });
    // One key, without Enter, and a paste that is one.
    s.ok(&["send-keys", "-t", PANE, "a"]);
    s.ok(&["set-buffer", "b"]);
    s.ok(&["paste-buffer", "-p", "-t", PANE]);
    s.wait(&["capture-pane", "-p", "-t", PANE], |t| {
        t.contains("Char('a') \"b\"")
    });
    s.ok(&["send-keys", "-t", PANE, "q"]);
    ended(&s, "0");
}

/// The terminal went away in the middle of a paste and came back.
#[test]
fn a_paste_without_an_end_does_not_take_the_keys() {
    if !tmux_present() {
        return;
    }
    let s = pane("endless");
    s.ok(&[
        "send-keys",
        "-t",
        PANE,
        "-H",
        "1b",
        "5b",
        "32",
        "30",
        "30",
        "7e",
        "78",
    ]);
    s.wait(&["capture-pane", "-p", "-t", PANE], |t| t.contains("\"x\""));
    s.ok(&["send-keys", "-t", PANE, "q"]);
    ended(&s, "0");
}

#[test]
fn it_follows_the_size_of_the_terminal() {
    if !tmux_present() {
        return;
    }
    let s = pane("size");
    for (w, h) in [(100, 30), (20, 5), (1, 1), (60, 10)] {
        s.ok(&[
            "resize-window",
            "-t",
            PANE,
            "-x",
            &w.to_string(),
            "-y",
            &h.to_string(),
        ]);
        let want = format!("{w}x{h}");
        s.wait(&["capture-pane", "-p", "-t", PANE], |t| {
            w == 1 || t.lines().next().is_some_and(|l| l.trim_end() == want)
        });
    }
    // Of the same size, but something else has been drawn over it.
    let tty = s.ok(&["display-message", "-p", "-t", PANE, "#{pane_tty}"]);
    std::fs::write(tty, "\x1b[1;1Hover").expect("write");
    s.wait(&["capture-pane", "-p", "-t", PANE], |t| {
        t.starts_with("over")
    });
    assert!(
        Command::new("kill")
            .args(["-WINCH", &running(&s)])
            .status()
            .expect("kill")
            .success()
    );
    s.wait(&["capture-pane", "-p", "-t", PANE], |t| {
        t.starts_with("60x10")
    });
    s.ok(&["send-keys", "-t", PANE, "q"]);
    ended(&s, "0");
}

/// No signal says so to a program in a session of its own.
#[test]
fn a_terminal_that_is_gone_ends_it() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("gone");
    // As tmux runs what is not for a pane.
    let tty = s.ok(&["display-message", "-p", "-t", PANE, "#{pane_tty}"]);
    s.ok(&["run-shell", "-b", &format!("exec {KEYS} <{tty} >{tty}")]);
    s.wait(&["capture-pane", "-p", "-t", PANE], |t| {
        t.starts_with("80x24")
    });
    let pid = running(&s);
    s.ok(&["respawn-pane", "-k", "-t", PANE, "/bin/sh"]);
    gone(&pid);
}

#[test]
fn a_popup_that_closes_ends_it() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("popin");
    let out = Server::start("popout");
    out.ok(&["set-option", "-g", "window-style", "fg=white,bg=black"]);
    let attach = format!(
        "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 tmux -u -S {} attach",
        s.sock()
    );
    out.ok(&["respawn-pane", "-k", "-t", PANE, &attach]);
    let client = s.wait(&["list-clients", "-F", "#{client_name}"], |c| !c.is_empty());
    let mut popup = s.command();
    popup
        .args([
            "display-popup",
            "-t",
            PANE,
            "-c",
            &client,
            "-EE",
            "-w",
            "50",
            "-h",
            "8",
        ])
        .arg(KEYS);
    let mut popup = popup.stdin(Stdio::null()).spawn().expect("spawn");
    out.wait(&["capture-pane", "-p", "-t", PANE], |t| t.contains("48x6"));
    let mine = running(&s);
    s.ok(&["display-popup", "-C", "-c", &client]);
    gone(&mine);
    let _ = popup.wait();
}

#[test]
fn without_a_terminal_it_is_an_error() {
    let o = Command::new(KEYS)
        .stdin(Stdio::null())
        .output()
        .expect("spawn");
    assert_eq!(o.status.code(), Some(7), "{o:?}");
    assert!(o.stdout.is_empty(), "{o:?}");
    if !tmux_present() {
        return;
    }
    // Half of one is none.
    let s = Server::start("half-tty");
    let half = format!("{KEYS} >/dev/null 2>&1; echo rc $?; exec sleep 1000");
    s.ok(&["respawn-pane", "-k", "-t", PANE, &half]);
    s.wait(&["capture-pane", "-p", "-t", PANE], |t| {
        t.starts_with("rc 7")
    });
}
