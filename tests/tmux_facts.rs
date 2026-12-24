//! Characterisation of the installed tmux: facts the design relies on. A test that goes red here means tmux changed, so the design note that cites it must be revisited.
//! Measured on 3.7b, 3.7c, 3.8 and 3.8a (identical, but for the menu that ends the server of 3.8).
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

/// Whether `wait-for CHANNEL` returns within 400 ms.
fn wakes(s: &Server, channel: &str) -> bool {
    let mut c = s
        .command()
        .args(["wait-for", channel])
        .spawn()
        .expect("spawn tmux");
    let end = Instant::now() + Duration::from_millis(400);
    while Instant::now() < end {
        if let Some(st) = c.try_wait().expect("wait") {
            assert!(st.success(), "wait-for failed");
            return true;
        }
        std::thread::sleep(Duration::from_millis(5)); // sleep: not woken within 400 ms is the answer: the time itself is waited for
    }
    let _ = c.kill();
    let _ = c.wait();
    false
}

/// N1: pending `wait-for -S` signals toggle, they neither latch nor count.
#[test]
fn n1_wait_for_signals_have_parity() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("n1");
    for (signals, expected) in [(0, false), (1, true), (2, false), (3, true), (4, false)] {
        let ch = format!("c{signals}");
        for _ in 0..signals {
            s.ok(&["wait-for", "-S", &ch]);
        }
        assert_eq!(wakes(&s, &ch), expected, "{signals} pending signals");
    }
}

/// B1: with -l every argument is literal, so a trailing `Enter` is typed as text; text and key need two calls.
#[test]
fn b1_send_keys_literal_types_the_word_enter() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("b1");
    s.ok(&["new-session", "-d", "-s", "b", "cat"]);
    s.ok(&["send-keys", "-t", "b:", "-l", "abc", "Enter"]);
    let cap = ["capture-pane", "-p", "-t", "b:"];
    s.wait(&cap, |f| f.starts_with("abcEnter"));
    s.ok(&["send-keys", "-t", "b:", "Enter"]);
    // cat echoes the line back: the key, unlike the word, submits it.
    s.wait(&cap, |f| f.lines().take(2).eq(["abcEnter", "abcEnter"]));
}

/// C4: `tmux -V` is the client binary; only `#{version}` is the running server. Needs a second tmux (DANEEL_TMUX_ALT) to tell them apart.
#[test]
fn c4_version_format_is_the_servers() {
    if !tmux_present() {
        return;
    }
    let version = |bin: &str| {
        let o = Command::new(bin).arg("-V").output().expect("tmux -V");
        let v = String::from_utf8_lossy(&o.stdout).into_owned();
        v.trim().trim_start_matches("tmux ").to_owned()
    };
    let s = Server::start("c4");
    assert_eq!(
        s.ok(&["display-message", "-p", "#{version}"]),
        version("tmux")
    );
    let Some(alt) = std::env::var_os("DANEEL_TMUX_ALT") else {
        eprintln!("note: DANEEL_TMUX_ALT unset, client/server version skew not tested");
        return;
    };
    let alt = alt.to_str().expect("utf-8 path");
    assert_ne!(
        version(alt),
        version("tmux"),
        "DANEEL_TMUX_ALT must be another version"
    );
    let o = Command::new(alt)
        .args(["-S", s.sock(), "display-message", "-p", "#{version}"])
        .env_remove("TMUX")
        .output()
        .expect("alt tmux");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), version("tmux"));
}

/// C2: a control client fires client-attached and client-detached. On attach `client_control_mode` tells it apart; on detach it does NOT:
/// it is empty, or the value of another attached client. Only `hook_client` names the client that left (`client-<pid>` for a control client, a tty path for a terminal).
#[test]
fn c2_control_clients_fire_attach_hooks_and_detach_hides_the_mode() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("c2");
    s.ok(&[
        "set-hook",
        "-g",
        "client-attached",
        "set -gaF @log 'A[#{client_control_mode}|#{hook_client}]'",
    ]);
    s.ok(&[
        "set-hook",
        "-g",
        "client-detached",
        "set -gaF @log 'D[#{client_control_mode}|#{hook_client}]'",
    ]);
    let log = ["show-options", "-gqv", "@log"];
    let control = || {
        s.ok(&["set-option", "-g", "@log", ""]);
        let mut c = s
            .command()
            .args(["-C", "attach-session", "-t", "lab"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .expect("control client");
        let name = format!("client-{}", c.id());
        s.wait(&log, |l| l.contains(&format!("A[1|{name}]")));
        drop(c.stdin.take());
        c.wait().expect("control client exit");
        (s.wait(&log, |l| l.contains("D[")), name)
    };

    let (l, name) = control();
    assert!(l.ends_with(&format!("D[|{name}]")), "{l}");

    // With a terminal attached, the detach hook reports the terminal's mode (0) for the control client that left.
    let outer = format!(
        "exec env -u TMUX TERM=xterm-256color tmux -S {} attach -t lab",
        s.sock()
    );
    s.ok(&["new-session", "-d", "-s", "outer", &outer]);
    s.wait(&["list-clients", "-F", "#{client_tty}"], |l| {
        l.starts_with("/dev/")
    });
    let (l, name) = control();
    assert!(l.ends_with(&format!("D[0|{name}]")), "{l}");
}

/// A3: a new grouped session starts on the lowest-index window, not on the origin's current one; a view must select-window, which leaves the origin alone.
#[test]
fn a3_view_lands_on_lowest_window_unless_selected() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("a3");
    s.ok(&["new-window", "-t", "lab:"]);
    s.ok(&["new-window", "-t", "lab:"]);
    let current = |ses: &str| s.ok(&["display-message", "-p", "-t", ses, "#{window_index}"]);
    assert_eq!(current("lab:"), "2");
    s.ok(&["new-session", "-d", "-t", "lab", "-s", "plain"]);
    assert_eq!(current("plain:"), "0");
    s.ok(&[
        "new-session",
        "-d",
        "-t",
        "lab",
        "-s",
        "view",
        ";",
        "select-window",
        "-t",
        ":1",
    ]);
    assert_eq!(current("view:"), "1");
    assert_eq!(current("lab:"), "2");
    // list-panes -a repeats every pane once per session of the group: snapshots must drop the views.
    assert_eq!(s.ok(&["list-panes", "-a", "-F", "x"]).lines().count(), 9);
}

/// A stock tmux cannot bind a mouse move ("unknown key"); our patch 0002 can. Daneel binds the moves over the bar and does without hover when the
/// bind is refused.
#[test]
fn mouse_moves_are_bindable_only_with_our_patch() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("mm");
    let patched = has_patch("DANEEL_TMUX_PATCHES", "0002-mouse-move-status");
    for key in ["MouseMovePane", "MouseMoveStatus", "MouseLeaveStatus"] {
        let o = s.tmux(&["bind-key", "-n", key, "display-message", "x"]);
        match patched {
            Some(true) => daneel_lab::assert_ok(&o),
            Some(false) => {
                let err = String::from_utf8_lossy(&o.stderr);
                assert!(err.contains(&format!("unknown key: {key}")), "{err}");
            }
            None => {}
        }
    }
    // The same command with a bindable key works, so a failure above is about the key.
    s.ok(&["bind-key", "-n", "MouseDown1Pane", "display-message", "x"]);
}

/// `-f /dev/null` is reported as-is (not empty) and an unknown format is empty: an "is empty" check would pass vacuously.
/// `pane_start_command` is stable from the start; `pane_current_command` can say `tmux` just after the fork.
#[test]
fn config_files_and_start_command_formats() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("cf");
    let f = "#{config_files}|#{no_such_format}|#{pane_start_command}";
    assert_eq!(
        s.ok(&["display-message", "-p", "-t", "lab:", f]),
        "/dev/null||/bin/sh"
    );
}

/// A tmux client passes its stdin and stdout to the server over the socket. While the server is frozen those descriptors sit in its queue, so the pipe stays
/// open after the client is dead: whoever reads it (sshd, for a remote command) never sees the end. A deadline on tmux alone is not enough, the output must not be a pipe.
#[test]
fn frozen_server_holds_the_output_of_a_dead_client() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("frozen");
    let server = s.ok(&["display-message", "-p", "#{pid}"]);
    let kill = |sig: &str| {
        let st = Command::new("kill").args([sig, &server]).status();
        assert!(st.expect("spawn kill").success(), "kill {sig}");
    };
    // Whether a reader of `script`'s output reaches the end within 2 s of its start.
    let ends = |script: &str| {
        let out = Command::new("sh")
            .args(["-c", script, "sh", s.sock()])
            .env("OUT", s.root().join("out"))
            .env_remove("TMUX")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn sh")
            .stdout
            .take()
            .expect("stdout");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(std::io::read_to_string(out)));
        rx.recv_timeout(Duration::from_secs(2))
            .ok()
            .map(|r| r.expect("read"))
    };
    kill("-STOP");
    let piped = ends("timeout 0.3 tmux -S \"$1\" display-message -p x 2>/dev/null");
    let filed = ends(
        "timeout 0.3 tmux -S \"$1\" display-message -p x </dev/null >\"$OUT\" 2>/dev/null; echo rc=$?",
    );
    kill("-CONT");
    assert_eq!(
        piped, None,
        "the pipe closed: tmux no longer passes its output to the server"
    );
    assert_eq!(filed.as_deref(), Some("rc=124\n"));
}

/// Is the server gone after the program of a pane ended while a menu that was opened for that pane is open? `tmux`: the program for the server and
/// its client, which is in a pane of `out`.
fn dies_under_a_menu(out: &Server, tmux: &str, round: usize) -> bool {
    let sock = out.root().join(format!("s.m{round}")); // `s.*`: a panic's clean-up finds it
    let sock = sock.to_str().expect("UTF-8");
    let go = out.root().join(format!("go{round}"));
    // no core of the server that is to die
    let run = |args: &[&str]| {
        let mut c = Command::new("sh");
        daneel_lab::lab_env(&mut c, out.root())
            .args(["-c", "ulimit -c 0; exec \"$0\" -u -S \"$@\"", tmux, sock])
            .args(args)
            .output()
            .expect("spawn")
    };
    let ok = |args: &[&str]| {
        let o = run(args);
        daneel_lab::assert_ok(&o);
        String::from_utf8_lossy(&o.stdout).trim().to_owned()
    };
    ok(&[
        "-f",
        "/dev/null",
        "new-session",
        "-d",
        "-s",
        "m",
        "-x",
        "100",
        "-y",
        "20",
        "exec cat",
    ]);
    ok(&["set-option", "-g", "default-shell", "/bin/sh"]);
    let ends = format!("until [ -e {} ]; do sleep 0.02; done", go.display()); // sleep: the step of a loop in a pane
    let pane = ok(&["split-window", "-h", "-P", "-F", "#{pane_id}", &ends]);
    let attach = format!("exec env -u TMUX TERM=xterm-256color {tmux} -u -S {sock} attach");
    out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    let (secs, step) = (Duration::from_secs(5), Duration::from_millis(10));
    daneel_lab::until("a client", secs, step, || {
        let c = ok(&["list-clients", "-F", "#{client_name}"]);
        if c.is_empty() { Err(c) } else { Ok(()) }
    });
    let client = ok(&["list-clients", "-F", "#{client_name}"]);
    let menu = [
        "display-menu",
        "-c",
        &client,
        "-t",
        &pane,
        "-x",
        "P",
        "-y",
        "P",
    ];
    ok(&[&menu[..], &["first item", "a", "", "second item", "b", ""]].concat());
    out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        t.contains("second item")
    });
    std::fs::write(&go, "").expect("write");
    // the pane goes, or the server; then what redraws the menu, a few times
    daneel_lab::until("the pane's end", secs, step, || {
        let o = run(&["list-panes", "-a", "-F", "#{pane_id}"]);
        let all = String::from_utf8_lossy(&o.stdout).into_owned();
        if o.status.success() && all.lines().any(|p| p == pane) {
            Err(all)
        } else {
            Ok(())
        }
    });
    for _ in 0..5 {
        run(&["refresh-client", "-t", &client]);
    }
    let gone = !run(&["display-message", "-p", "#{pid}"]).status.success();
    if !gone {
        // still drawn, without its pane: that is what was to be survived
        out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
            t.contains("second item")
        });
    }
    run(&["kill-server"]);
    gone
}

/// tmux 3.8's server, with every session in it, died when the program of a pane ended while a menu opened for that pane was open: the menu kept the
/// pane it was opened for and read it, freed, at its next drawing (menu.c, menu_reapply_styles; tmux's issue 5722, repaired in 3.8a). On private
/// servers, 2026-12-21: 23 of 25 on 3.8, tmux's own menus too, 0 of 75 on 3.8a. It is why the supported one is 3.8a.
#[test]
fn a_menu_outlives_the_pane_it_was_opened_for() {
    if !tmux_present() {
        return;
    }
    let out = Server::start("menuend");
    out.ok(&["set-option", "-g", "remain-on-exit", "on"]);
    // a round sees it on 3.8 in a third to nearly all cases, by the machine: 25 do not all miss it
    for round in 0..25 {
        assert!(!dies_under_a_menu(&out, "tmux", round), "round {round}");
    }
    // The check can fail: it does on 3.8 itself, which is there as long as nix/versions.txt says that the other version is 3.8. When that moves, this
    // half goes, and the commit says so (docs/tmux-versions.md, Upgrading tmux).
    let versions = include_str!("../nix/versions.txt");
    if versions.lines().any(|l| l == "tmux-next 3.8") {
        let Ok(alt) = std::env::var("DANEEL_TMUX_ALT") else {
            eprintln!("note: DANEEL_TMUX_ALT unset, the crash itself not seen");
            return;
        };
        let version = Command::new(&alt).arg("-V").output().expect("tmux -V");
        assert_eq!(version.stdout, b"tmux 3.8\n", "DANEEL_TMUX_ALT is {alt}");
        let died = (25..45).any(|round| dies_under_a_menu(&out, &alt, round));
        assert!(died, "20 rounds on 3.8, and its server lived");
    }
}

/// Whether the tmux on PATH (`DANEEL_TMUX_PATCHES`) or DANEEL_TMUX_ALT (`DANEEL_TMUX_ALT_PATCHES`) carries one of our patches, as the flake says
/// (patch names, nix/tmux-patches): None when the variable is unset, which DANEEL_REQUIRE_TMUX makes a failure.
fn has_patch(var: &str, name: &str) -> Option<bool> {
    match std::env::var(var) {
        Ok(v) => Some(v.split(' ').any(|p| p == name)),
        Err(_) => {
            assert!(
                std::env::var_os("DANEEL_REQUIRE_TMUX").is_none(),
                "{var} unset"
            );
            None
        }
    }
}

/// A client of `inner` in `out`'s window, 100 by 30: the terminal its mouse events come from.
fn attach_in(out: &Server, inner: &Server) {
    out.ok(&["set-option", "-g", "window-size", "manual"]);
    out.ok(&["resize-window", "-t", "lab", "-x", "100", "-y", "30"]);
    let attach = format!(
        "exec env -u TMUX TERM=xterm-256color tmux -u -S {} attach -t lab",
        inner.sock()
    );
    out.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    inner.wait(&["list-clients", "-F", "#{client_height}"], |h| h == "30");
}

/// Patch 0006 (upstream's own fix, nix/tmux-patches/README.md): `respawn-window -k` on a window of two panes or more that a client is
/// looking at ended the whole server on 3.8a (stale pane references in the redraw; 5 of 5, measured with an attached client), and with it
/// every session; with the fix the server lives and the window has the one new pane. The client must draw after the respawn: a marker in the
/// status line, seen on the outer screen, is that draw.
#[test]
fn respawn_window_keeps_the_server() {
    if !tmux_present() {
        return;
    }
    const P: &str = "0006-respawn-window-stale-panes";
    let Some(patched) = has_patch("DANEEL_TMUX_PATCHES", P) else {
        eprintln!("note: DANEEL_TMUX_PATCHES unset, the patch not tested");
        return;
    };
    let out = Server::start("rwo");
    let inner = Server::start("rwi");
    inner.ok(&["split-window", "-t", "lab:0", "sleep 600"]);
    attach_in(&out, &inner);
    let w = inner.ok(&["display-message", "-p", "-t", "lab:0", "#{window_id}"]);
    let _ = inner.tmux(&["respawn-window", "-k", "-t", w.trim(), "sleep 600"]);
    if !patched {
        daneel_lab::until(
            "a stock 3.8a to end",
            Duration::from_secs(10),
            Duration::from_millis(20),
            || {
                if inner.tmux(&["list-sessions"]).status.success() {
                    Err("alive".to_owned())
                } else {
                    Ok(())
                }
            },
        );
        return;
    }
    inner.ok(&["set-option", "-g", "status-left", "RESPAWNED "]);
    out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        t.contains("RESPAWNED")
    });
    let panes = inner.ok(&["list-panes", "-t", "lab:0", "-F", "#{pane_id}"]);
    assert_eq!(panes.lines().count(), 1, "{panes}");
}

/// Our patch 0001 (nix/tmux-patches): `status` takes up to 13 lines, each drawn from its `status-format` and clicked like the first. A stock tmux
/// refuses 6 and up ("unknown value: 13", measured on 3.8 and 3.8a): Daneel tries the number and keeps 5 lines when it is refused.
#[test]
fn status_takes_up_to_13_lines() {
    if !tmux_present() {
        return;
    }
    const P: &str = "0001-status-lines-13";
    let out = Server::start("slo");
    if let (Some(false), Some(alt)) = (
        has_patch("DANEEL_TMUX_ALT_PATCHES", P),
        std::env::var_os("DANEEL_TMUX_ALT"),
    ) {
        let o = stock(
            &out,
            alt.to_str().expect("utf-8 path"),
            "set-option -g status 13",
        );
        assert!(
            String::from_utf8_lossy(&o.stderr).contains("unknown value: 13"),
            "{o:?}"
        );
    }
    let inner = Server::start("sli");
    match has_patch("DANEEL_TMUX_PATCHES", P) {
        Some(true) => {}
        Some(false) => {
            let o = inner.tmux(&["set-option", "-g", "status", "13"]);
            assert!(
                String::from_utf8_lossy(&o.stderr).contains("unknown value: 13"),
                "{o:?}"
            );
            return;
        }
        None => {
            eprintln!("note: DANEEL_TMUX_PATCHES unset, the patch not tested");
            return;
        }
    }
    for (k, v) in [
        ("mouse", "on"),
        ("status", "13"),
        ("status-format[9]", "#[range=user|ten]TEN#[norange] line 10"),
        ("status-format[12]", "LAST line 13"),
    ] {
        inner.ok(&["set-option", "-g", k, v]);
    }
    let hit = "set-option -gF @hit '#{mouse_status_line} #{mouse_status_range}'";
    inner.ok(&["bind-key", "-n", "MouseDown1Status", hit]);
    attach_in(&out, &inner);
    let screen = out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        t.lines()
            .nth(29)
            .is_some_and(|l| l.starts_with("LAST line 13"))
    });
    assert!(
        screen
            .lines()
            .nth(26)
            .is_some_and(|l| l.starts_with("TEN line 10")),
        "{screen}"
    );
    assert_eq!(
        inner.ok(&["display-message", "-p", "-t", "lab", "#{pane_height}"]),
        "17"
    );
    // a click on line 10 (y 27) is a click on its range
    out.press_when(
        "lab:0",
        "TEN line 10",
        &["-l", "\x1b[<0;2;27M\x1b[<0;2;27m"],
    );
    inner.wait(&["show-options", "-gqv", "@hit"], |h| h == "9 ten");
    let o = inner.tmux(&["set-option", "-g", "status", "14"]);
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("unknown value: 14"),
        "{o:?}"
    );
}

/// A server of the stock tmux `alt` in `out`'s lab root, which runs `command` and stops (a refused command ends a sequence, so three calls): the
/// command's output.
fn stock(out: &Server, alt: &str, command: &str) -> std::process::Output {
    let sock = out.root().join("s.stock"); // `s.*`: a panic's clean-up finds it
    let run = |args: &[&str]| {
        let mut c = Command::new(alt);
        daneel_lab::lab_env(&mut c, out.root())
            .arg("-S")
            .arg(&sock)
            .args(args);
        c.output().expect("alt tmux")
    };
    daneel_lab::assert_ok(&run(&[
        "-f",
        "/dev/null",
        "new-session",
        "-d",
        "-s",
        "st",
        "exec cat",
    ]));
    let o = run(&command.split(' ').collect::<Vec<_>>());
    daneel_lab::assert_ok(&run(&["kill-server"]));
    o
}

/// Our patch 0002: moves over the status line reach the root table, in copy mode too, without leaving the prefix table; `MouseLeaveStatus` fires
/// once when the pointer goes from the bar to a pane; a pane gets moves only if it asked for them; and the terminal is asked for every move only while
/// one of those keys is bound (the outer pane's `mouse_all_flag`).
#[test]
fn moves_over_the_status_line_and_leaving_it() {
    if !tmux_present() || has_patch("DANEEL_TMUX_PATCHES", "0002-mouse-move-status") != Some(true) {
        return;
    }
    let (out, inner) = (Server::start("mvo"), Server::start("mvi"));
    for (k, v) in [
        ("mouse", "on"),
        ("status", "2"),
        ("status-format[1]", "#[range=user|r1]R1#[norange] bar"),
    ] {
        inner.ok(&["set-option", "-g", k, v]);
    }
    inner.ok(&["respawn-pane", "-k", "-t", "lab:0", "exec cat -v"]);
    let sync = "set-option -gF @sync '#{e|+:#{@sync},1}'";
    inner.ok(&["bind-key", "-n", "MouseDown1Status", sync]);
    attach_in(&out, &inner);
    let all = || out.ok(&["display-message", "-p", "-t", "lab:0", "#{mouse_all_flag}"]);
    out.wait(
        &[
            "display-message",
            "-p",
            "-t",
            "lab:0",
            "#{mouse_button_flag}",
        ],
        |f| f == "1",
    );
    assert_eq!(all(), "0", "nothing bound: no motion asked");
    let mv = "set-option -gF @mv '#{mouse_status_line} #{mouse_status_range}'";
    inner.ok(&["bind-key", "-n", "MouseMoveStatus", mv]);
    inner.ok(&[
        "bind-key",
        "-n",
        "MouseLeaveStatus",
        "set-option -gF @left '#{e|+:#{@left},1}'",
    ]);
    out.wait(
        &["display-message", "-p", "-t", "lab:0", "#{mouse_all_flag}"],
        |f| f == "1",
    );
    let at =
        |x: u32, y: u32| out.press_when("lab:0", "R1 bar", &["-l", &format!("\x1b[<35;{x};{y}M")]);
    // a click on the bar after the moves: when it is seen, every move before it was handled
    let synced = |n: &str| {
        out.press_when("lab:0", "R1 bar", &["-l", "\x1b[<0;1;30M\x1b[<0;1;30m"]);
        inner.wait(&["show-options", "-gqv", "@sync"], |v| v == n);
    };
    let opt = |k: &str| inner.ok(&["show-options", "-gqv", k]);
    at(2, 30);
    inner.wait(&["show-options", "-gqv", "@mv"], |v| v == "1 r1");
    at(5, 5);
    at(6, 5);
    at(7, 5);
    synced("1");
    assert_eq!(opt("@left"), "1", "once, at the first move off the bar");
    let screen = inner.ok(&["capture-pane", "-p", "-t", "lab:0"]);
    assert!(!screen.contains("^["), "cat asked for no mouse: {screen}");
    // copy mode: the move reaches the root table, and so does leaving
    inner.ok(&["set-option", "-gu", "@mv"]);
    inner.ok(&["copy-mode", "-t", "lab:0"]);
    at(2, 30);
    inner.wait(&["show-options", "-gqv", "@mv"], |v| v == "1 r1");
    at(5, 5);
    inner.wait(&["show-options", "-gqv", "@left"], |v| v == "2");
    inner.ok(&["copy-mode", "-q", "-t", "lab:0"]); // leaves every mode, no key
    inner.wait(
        &["display-message", "-p", "-t", "lab:0", "#{pane_in_mode}"],
        |m| m == "0",
    );
    // a move does not leave the prefix table
    inner.ok(&["bind-key", "-T", "prefix", "z", "set-option -g @z 1"]);
    out.press_when("lab:0", "R1 bar", &["C-b"]);
    at(2, 30);
    out.press_when("lab:0", "R1 bar", &["z"]);
    inner.wait(&["show-options", "-gqv", "@z"], |v| v == "1");
    // a program that asks for every move still gets those over its pane
    let asks = "printf '\\033[?1003h\\033[?1006h'; exec cat -v";
    inner.ok(&["respawn-pane", "-k", "-t", "lab:0", asks]);
    inner.wait(
        &["display-message", "-p", "-t", "lab:0", "#{mouse_all_flag}"],
        |f| f == "1",
    );
    at(7, 6);
    inner.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        t.contains("^[[<35;7;6M")
    });
    // nothing bound again: no motion asked of the terminal
    inner.ok(&["respawn-pane", "-k", "-t", "lab:0", "exec cat -v"]);
    inner.ok(&["unbind-key", "-n", "MouseMoveStatus"]);
    inner.ok(&["unbind-key", "-n", "MouseLeaveStatus"]);
    out.wait(
        &["display-message", "-p", "-t", "lab:0", "#{mouse_all_flag}"],
        |f| f == "0",
    );
}

/// A PNG of `w` by `h` pixels of one colour: one bit a pixel, zlib's stored blocks, no compression (a test needs the bytes, not the size).
fn flat_png(w: u32, h: u32) -> Vec<u8> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for &b in data {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 == 1 {
                    0xedb8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend_from_slice(&u32::try_from(data.len()).expect("small").to_be_bytes());
        let start = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let sum = crc(&out[start..]);
        out.extend_from_slice(&sum.to_be_bytes());
    }
    // one bit a pixel, one colour (a palette of one): a row is its filter byte and w/8 bytes, so a status area fits in tmux's limit unpacked
    let row_len = 1 + usize::try_from(w.div_ceil(8)).expect("small");
    let raw = vec![0u8; row_len * usize::try_from(h).expect("small")];
    let (mut z, mut a, mut b) = (vec![0x78, 0x01], 1u32, 0u32);
    for &x in &raw {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (i, block) in blocks.iter().enumerate() {
        let n = u16::try_from(block.len()).expect("a block");
        z.push(u8::from(i + 1 == blocks.len()));
        z.extend_from_slice(&n.to_le_bytes());
        z.extend_from_slice(&(!n).to_le_bytes());
        z.extend_from_slice(block);
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[1, 3, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"PLTE", &[40, 60, 90]);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// #{client_picture} (our patch 0004): 1 only while tmux would draw the client's stored picture. Every change of it comes with a redraw of the
/// status that tmux makes anyway (a picture given, refused or removed, a new feature, a resize, the status lines): each is checked here by
/// what the client's status line was drawn with, and an idle client is not drawn again. The first status line shows the format, so every
/// status draw of the inner client leaves `PIC=` in its raw output.
#[test]
fn client_picture_follows_what_tmux_would_draw() {
    if !tmux_present() {
        return;
    }
    const P: &str = "0004-client-picture-format";
    let (out, inner) = (Server::start("cpo"), Server::start("cpi"));
    match has_patch("DANEEL_TMUX_PATCHES", P) {
        Some(true) => {}
        // a stock tmux knows no such format: it expands to nothing
        Some(false) => {
            assert_eq!(
                inner.ok(&["display-message", "-p", "#{client_picture}"]),
                ""
            );
            return;
        }
        None => return,
    }
    for (k, v) in [
        ("status", "2"),
        ("status-interval", "0"),
        ("status-format[0]", "PIC=#{client_picture}"),
        ("status-format[1]", "line two"),
    ] {
        inner.ok(&["set-option", "-g", k, v]);
    }
    inner.ok(&["respawn-pane", "-k", "-t", "lab:0", "exec cat -v"]);
    let raw = out.root().join("raw");
    std::fs::write(&raw, "").expect("write");
    out.ok(&[
        "pipe-pane",
        "-O",
        "-t",
        "lab:0",
        &format!("cat >> {}", raw.display()),
    ]);
    attach_in(&out, &inner);
    let got = || String::from_utf8_lossy(&std::fs::read(&raw).expect("read")).into_owned();
    let n = |what: &str| got().matches(what).count();
    let client = inner.ok(&["list-clients", "-F", "#{client_name}"]);
    let fmt = |f: &str| inner.ok(&["display-message", "-p", "-c", &client, f]);
    // the format as the client's status line was last drawn with it
    let drawn = || {
        let g = got();
        match (g.rfind("PIC=0"), g.rfind("PIC=1")) {
            (Some(a), Some(b)) => {
                if a > b {
                    '0'
                } else {
                    '1'
                }
            }
            (Some(_), None) => '0',
            (None, Some(_)) => '1',
            (None, None) => '-',
        }
    };
    let shows = |want: char, what: &str| {
        daneel_lab::until(
            what,
            Duration::from_secs(5),
            Duration::from_millis(20),
            || {
                let (f, d) = (fmt("#{client_picture}"), drawn());
                if f == want.to_string() && d == want {
                    Ok(())
                } else {
                    Err(format!("format {f}, drawn {d}"))
                }
            },
        );
    };
    // idle: the line that shows the format is not drawn again
    let idle = |what: &str| {
        let before = n("PIC=");
        std::thread::sleep(Duration::from_secs(2)); // sleep: counting draws over an idle time is the test; nothing is to come
        assert_eq!(n("PIC="), before, "{what}: drawn again while idle");
    };
    shows('0', "no feature yet");
    let (cw, ch): (u32, u32) = (
        fmt("#{client_cell_width}").parse().expect("n"),
        fmt("#{client_cell_height}").parse().expect("n"),
    );
    assert!(cw > 0 && ch > 0, "the lab terminal has a cell size");
    let file = |name: &str, bytes: &[u8]| {
        let p = out.root().join(name);
        std::fs::write(&p, bytes).expect("write");
        p.display().to_string()
    };
    let bar = file("bar.png", &flat_png(100 * cw, 2 * ch));
    // a picture of the right size, but the terminal has not answered: not drawn
    inner.ok(&["refresh-client", "-t", &client, "-P", &bar]);
    std::thread::sleep(Duration::from_millis(300)); // sleep: what must not change has no event to wait for
    shows('0', "a picture, no feature");
    // the answer turns it on (the new feature redraws the client)
    let hex = |s: &str| s.bytes().map(|b| format!("{b:02x}")).collect::<Vec<_>>();
    let ok = hex("\x1b_Gi=1140850687;OK\x1b\\");
    let keys: Vec<&str> = std::iter::once("-H")
        .chain(ok.iter().map(String::as_str))
        .collect();
    out.press_when("lab:0", "line two", &keys);
    shows('1', "the feature came");
    idle("drawn");
    // the wrong size: not drawn; the right one again: drawn
    let wrong = file("wrong.png", &flat_png(100 * cw - 1, 2 * ch));
    inner.ok(&["refresh-client", "-t", &client, "-P", &wrong]);
    shows('0', "a picture of another size");
    idle("not drawn");
    inner.ok(&["refresh-client", "-t", &client, "-P", &bar]);
    shows('1', "the right size again");
    // other status lines: the area changed
    inner.ok(&["set-option", "-g", "status", "3"]);
    shows('0', "three status lines");
    inner.ok(&["set-option", "-g", "status", "2"]);
    shows('1', "two again");
    // a resize: the client is narrower than the picture
    out.ok(&["resize-window", "-t", "lab:0", "-x", "90"]);
    shows('0', "a narrower client");
    out.ok(&["resize-window", "-t", "lab:0", "-x", "100"]);
    shows('1', "as wide as the picture");
    // a message on the default background covers the picture for a while: the format stays
    inner.ok(&["set-option", "-g", "message-style", "bg=default"]);
    inner.ok(&["display-message", "-c", &client, "-d", "800", "a message"]);
    assert_eq!(fmt("#{client_picture}"), "1", "covered by a message");
    // refused: the picture before it is dropped
    let text = file("text.png", b"not a picture at all, but long enough");
    let o = inner.tmux(&["refresh-client", "-t", &client, "-P", &text]);
    assert!(!o.status.success(), "{o:?}");
    shows('0', "a refused file");
    inner.ok(&["refresh-client", "-t", &client, "-P", &bar]);
    shows('1', "given again");
    // another client (the command client of list-sessions, which has no picture) reads 0 while this one reads 1
    assert_eq!(inner.ok(&["list-sessions", "-F", "#{client_picture}"]), "0");
    assert_eq!(fmt("#{client_picture}"), "1");
    // removed
    inner.ok(&["refresh-client", "-t", &client, "-P", ""]);
    shows('0', "no picture");
}

/// Our patch 0003: a picture under the status line by the kitty graphics protocol. The outer lab server is the terminal: `pipe-pane -O` records
/// what the inner client writes (raw, before the outer tmux parses it) and `send-keys -H` types the terminal's answers.
#[test]
fn a_picture_under_the_status_line() {
    if !tmux_present() {
        return;
    }
    const P: &str = "0003-status-picture";
    let (out, inner) = (Server::start("pio"), Server::start("pii"));
    match has_patch("DANEEL_TMUX_PATCHES", P) {
        Some(true) => {}
        Some(false) => {
            let o = inner.tmux(&["refresh-client", "-P", "/x.png"]);
            assert!(!o.status.success(), "{o:?}");
            return;
        }
        None => return,
    }
    for (k, v) in [("status", "2"), ("status-format[1]", "line two")] {
        inner.ok(&["set-option", "-g", k, v]);
    }
    inner.ok(&["respawn-pane", "-k", "-t", "lab:0", "exec cat -v"]);
    let raw = out.root().join("raw");
    std::fs::write(&raw, "").expect("write");
    out.ok(&[
        "pipe-pane",
        "-O",
        "-t",
        "lab:0",
        &format!("cat >> {}", raw.display()),
    ]);
    attach_in(&out, &inner);
    let got = || String::from_utf8_lossy(&std::fs::read(&raw).expect("read")).into_owned();
    let n = |what: &str| got().matches(what).count();
    let wait_n = |what: &str, want: usize| {
        daneel_lab::until(
            &format!("{want} of {what}"),
            Duration::from_secs(5),
            Duration::from_millis(20),
            || {
                let have = n(what);
                if have == want {
                    Ok(())
                } else {
                    Err(have.to_string())
                }
            },
        );
    };
    wait_n("\x1b_Gi=1140850687,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\", 1);
    let client = inner.ok(&["list-clients", "-F", "#{client_name}"]);
    let fmt = |f: &str| inner.ok(&["display-message", "-p", "-c", &client, f]);
    assert!(!fmt("#{client_termfeatures}").contains("kitty-graphics"));
    let hex = |s: &str| s.bytes().map(|b| format!("{b:02x}")).collect::<Vec<_>>();
    let ok = hex("\x1b_Gi=1140850687;OK\x1b\\");
    let keys: Vec<&str> = std::iter::once("-H")
        .chain(ok.iter().map(String::as_str))
        .collect();
    out.press_when("lab:0", "line two", &keys);
    inner.wait(
        &[
            "display-message",
            "-p",
            "-c",
            &client,
            "#{client_termfeatures}",
        ],
        |f| f.contains("kitty-graphics"),
    );
    let screen = inner.ok(&["capture-pane", "-p", "-t", "lab:0"]);
    assert!(
        !screen.contains("^["),
        "the answer reached the pane: {screen}"
    );
    // a reply to a program in a pane (another id, as long as ours, so a parser that took every reply would take it) is that program's: it reaches the pane as on a stock tmux
    let theirs = hex("\x1b_Gi=777777777777;OK\x1b\\");
    let keys: Vec<&str> = std::iter::once("-H")
        .chain(theirs.iter().map(String::as_str))
        .collect();
    out.press_when("lab:0", "line two", &keys);
    inner.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        t.contains("_Gi=777777777777;OK")
    });
    let (cw, ch): (u32, u32) = (
        fmt("#{client_cell_width}").parse().expect("n"),
        fmt("#{client_cell_height}").parse().expect("n"),
    );
    assert!(cw > 0 && ch > 0, "the lab terminal has a cell size");
    let file = |name: &str, bytes: &[u8]| {
        let p = out.root().join(name);
        std::fs::write(&p, bytes).expect("write");
        p.display().to_string()
    };
    let bar = file("bar.png", &flat_png(100 * cw, 2 * ch));
    let place = "a=p,i=";
    inner.ok(&["refresh-client", "-t", &client, "-P", &bar]);
    wait_n("a=t,f=100,t=d,i=", 1);
    wait_n(place, 1);
    assert!(
        got().contains(",p=1,z=-1073741825,C=1,c=100,r=2,q=2\x1b\\"),
        "placed under the text and under every cell with a background of its own, over the whole status"
    );
    // the same bytes again: nothing sent
    inner.ok(&["refresh-client", "-t", &client, "-P", &bar]);
    let at_least = |what: &str, want: usize| {
        daneel_lab::until(
            &format!("{want} or more of {what}"),
            Duration::from_secs(5),
            Duration::from_millis(20),
            || {
                let have = n(what);
                if have >= want {
                    Ok(())
                } else {
                    Err(have.to_string())
                }
            },
        );
    };
    // a message on a background of its own (tmux's default message-style, yellow) covers its line itself: the picture stays, placed again
    inner.ok(&["display-message", "-c", &client, "-d", "500", "a message"]);
    at_least(place, 3);
    assert_eq!(n("a=d,d=i,i="), 0, "hidden for a message with a background");
    // a prompt too, on the same style
    inner.ok(&["command-prompt", "-b", "-t", &client, "-p", "ask"]);
    out.press_when("lab:0", "ask", &["Escape"]);
    out.wait(&["capture-pane", "-p", "-t", "lab:0"], |t| {
        !t.contains("ask")
    });
    assert_eq!(n("a=d,d=i,i="), 0, "hidden for a prompt with a background");
    // on the default background it would show through the text: hidden for a message and for a prompt, placed again after each
    inner.ok(&["set-option", "-g", "message-style", "bg=default"]);
    inner.ok(&["set-option", "-g", "message-command-style", "bg=default"]);
    // placed again after the last hide: only the end of what hid it does that (a count taken before could be met by a late placement of the step before, the message still up)
    let placed_after_hide = || {
        got()
            .rsplit_once("a=d,d=i,i=")
            .map_or(0, |(_, after)| after.matches(place).count())
    };
    let shown_again = |what: &str| {
        daneel_lab::until(
            what,
            Duration::from_secs(5),
            Duration::from_millis(20),
            || {
                if placed_after_hide() > 0 {
                    Ok(())
                } else {
                    Err(got().len().to_string())
                }
            },
        );
    };
    inner.ok(&["display-message", "-c", &client, "-d", "500", "a message"]);
    wait_n("a=d,d=i,i=", 1);
    shown_again("placed again after the message");
    inner.ok(&["command-prompt", "-b", "-t", &client, "-p", "ask"]);
    wait_n("a=d,d=i,i=", 2);
    out.press_when("lab:0", "ask", &["Escape"]);
    shown_again("placed again after the prompt");
    assert_eq!(n("a=t,f=100"), 1, "the same picture is sent once");
    // a picture of another size than the status area is kept, never sent or placed; the one it replaces, which was placed, is deleted
    let wrong = file("wrong.png", &flat_png(100 * cw - 1, 2 * ch));
    inner.ok(&["refresh-client", "-t", &client, "-P", &wrong]);
    wait_n("a=d,d=I,i=", 1);
    assert_eq!(n("a=t,f=100"), 1);
    // refused: a relative path, a device, a directory, a file over 128 KiB (a PNG's own start, so only its size refuses it), a FIFO, a text;
    // the server answers after each
    let mut big = flat_png(100 * cw, 2 * ch);
    big.resize(128 * 1024 + 1, 0);
    let big = file("big", &big);
    let text = file(
        "text.png",
        b"this is not a picture, only some text of thirty bytes or so",
    );
    let fifo = out.root().join("fifo");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo")
            .success()
    );
    // the limit from both sides: exactly 128 KiB is taken (another size, so it is stored and nothing is sent), one byte more is refused for its size
    let mut edge = flat_png(100 * cw - 1, 2 * ch);
    edge.resize(128 * 1024, 0);
    let edge = file("edge", &edge);
    inner.ok(&["refresh-client", "-t", &client, "-P", &edge]);
    let o = inner.tmux(&["refresh-client", "-t", &client, "-P", &big]);
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("of 24 to 131072 bytes"),
        "{o:?}"
    );
    let root = out.root().display().to_string();
    for bad in [
        "x.png",
        "/dev/zero",
        root.as_str(),
        big.as_str(),
        &fifo.display().to_string(),
        text.as_str(),
    ] {
        let o = inner.tmux(&["refresh-client", "-t", &client, "-P", bad]);
        assert!(!o.status.success(), "{bad} was taken");
        assert!(!fmt("#{pid}").is_empty(), "the server answers");
    }
    // detach: the end of any APC, then the delete, before the terminal is given back
    inner.ok(&["refresh-client", "-t", &client, "-P", &bar]);
    wait_n("a=t,f=100", 2);
    inner.ok(&["detach-client", "-t", &client]);
    daneel_lab::until(
        "the delete",
        Duration::from_secs(5),
        Duration::from_millis(20),
        || {
            if got().contains("\x1b\\\x1b_Ga=d,d=I,i=") {
                Ok(())
            } else {
                Err(got())
            }
        },
    );
}
