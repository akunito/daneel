//! Self-test of the multi-host harness (L2.5): the hosts are real, separate, and every failure the scenarios inject is really a failure.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_lab::{Hosts, assert_fails_with, assert_ok, sshd, tmux_present};
use std::process::Command;

const VERSION: &str =
    "tmux -u -S \"$DANEEL_TMUX_SOCKET\" display-message -p '#{version} #{session_name}'";

fn stdout(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn hosts_are_reachable_and_separate() {
    let (true, Some(sshd)) = (tmux_present(), sshd()) else {
        return;
    };
    let h = Hosts::start("sep", &sshd, &["host-a", "host-b"]);
    h.tmux("host-a", &["rename-session", "only-on-a"]);
    for (host, session) in [("host-a", "only-on-a"), ("host-b", "main")] {
        let o = h.ssh(host, VERSION);
        assert_ok(&o);
        assert!(
            stdout(&o).trim().ends_with(session),
            "{host}: {}",
            stdout(&o)
        );
    }
    // A clean environment: nothing of the caller's reaches the host, and neither do the login shell's rc files.
    let o = h.ssh(
        "host-a",
        "echo \"${TMUX_TMPDIR-unset} ${TMUX-unset} $LC_ALL\"",
    );
    assert_eq!(stdout(&o), "unset unset C.UTF-8\n");
    assert_eq!(h.ssh("host-a", "exit 7").status.code(), Some(7));
    // sshd runs the forced command through the account's login shell, in its home: the lab's home, never the developer's (audit of the
    // hermetic lab, 2026-12-12: the shell read the developer's rc files and the session ran in the real home).
    let dir = h.path("host-a").canonicalize().expect("host dir");
    let o = h.ssh("host-a", "pwd -P; echo \"$DANEEL_LAB_LOGIN_HOME\"");
    assert_eq!(
        stdout(&o),
        format!("{0}\n{0}/homedir\n", dir.display()),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
}

/// The lab's tmux guard lets `tmux -V` by, which asks no server, and nothing that would find one by itself.
#[test]
fn the_guard_lets_only_the_bare_version_by() {
    let (true, Some(sshd)) = (tmux_present(), sshd()) else {
        return;
    };
    let h = Hosts::start("guardv", &sshd, &["host-a"]);
    let run = |args: &[&str]| {
        Command::new(h.path("guard/tmux"))
            .args(args)
            .output()
            .expect("spawn")
    };
    let o = run(&["-V"]);
    assert_ok(&o);
    assert!(stdout(&o).starts_with("tmux "), "{}", stdout(&o));
    assert_eq!(h.refused(), None);
    for args in [&["ls"][..], &["-V", "ls"], &["-u", "-V"], &[]] {
        assert_eq!(run(args).status.code(), Some(97), "{args:?}");
        assert_eq!(h.refused(), Some(format!("tmux {}\n", args.join(" "))));
    }
}

#[test]
fn unknown_host_key_is_refused() {
    let (true, Some(sshd)) = (tmux_present(), sshd()) else {
        return;
    };
    let h = Hosts::start("key", &sshd, &["host-a"]);
    std::fs::write(h.path("known_hosts"), "").expect("write");
    assert_fails_with(&h.ssh("host-a", "true"), "Host key verification failed");
}

#[test]
fn frozen_tmux_hangs_and_the_host_does_not() {
    let (true, Some(sshd)) = (tmux_present(), sshd()) else {
        return;
    };
    let h = Hosts::start("frz", &sshd, &["host-a", "host-b"]);
    assert_ok(&h.ssh("host-a", VERSION));
    h.freeze_tmux("host-a");
    // Output to a file: the frozen server would hold a pipe open (tests/tmux_facts.rs, frozen_server_holds_the_output_of_a_dead_client).
    let hung = h.ssh(
        "host-a",
        &format!("timeout 1 {VERSION} >\"$DANEEL_TMUX_SOCKET.out\" 2>&1"),
    );
    assert_eq!(hung.status.code(), Some(124), "a frozen server answered");
    assert_ok(&h.ssh("host-a", "true"));
    assert_ok(&h.ssh("host-b", VERSION));
    h.stop_tmux("host-a");
    assert!(
        !h.ssh("host-a", VERSION).status.success(),
        "a stopped server answered"
    );
}

/// Nothing survives the harness: no process mentions its directory once it is dropped.
#[test]
fn dropping_the_hosts_leaves_nothing_behind() {
    let (true, Some(sshd)) = (tmux_present(), sshd()) else {
        return;
    };
    let h = Hosts::start("drop", &sshd, &["host-a"]);
    assert_ok(&h.ssh("host-a", "true"));
    h.freeze_tmux("host-a");
    let root = h
        .path("")
        .to_str()
        .expect("utf-8")
        .trim_end_matches('/')
        .to_owned();
    drop(h);
    assert!(!std::path::Path::new(&root).exists());
    let o = Command::new("sh")
        .args([
            "-c",
            "grep -alz -- \"^$1/\" /proc/[0-9]*/cmdline 2>/dev/null",
            "sh",
            &root,
        ])
        .output()
        .expect("spawn sh");
    assert_eq!(stdout(&o), "");
}
