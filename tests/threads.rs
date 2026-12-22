//! A machine that has no thread left. std's plain spawn panics there and the release aborts on a panic (clippy.toml forbids it): whatever needed the
//! thread says so instead. RUST_MIN_STACK, more than there are addresses, makes every spawn fail (measured on Linux: os error 11). 2^62, not 2^46: half of
//! the 47-bit addresses is a stack that a kernel with vm.overcommit_memory=1 gives, once (a builder, 2026-12-21: the palette opened).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_lab::{LabRoot, Server, lab_env, tmux_present};
use std::path::Path;
use std::process::Command;

const NONE: &str = "4611686018427387904";
const DANEEL: &str = env!("CARGO_BIN_EXE_daneel");

/// Two hosts whose ssh is there and never answers.
fn configure(root: &Path) {
    let dir = root.join("home/.config/daneel");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::create_dir_all(root.join("r")).expect("mkdir");
    let ssh = root.join("ssh");
    std::fs::write(&ssh, "#!/bin/sh\nexec sleep 1000\n").expect("write");
    std::fs::set_permissions(&ssh, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("chmod");
    std::fs::write(
        dir.join("config.toml"),
        format!(
            "[hosts.host-a]\nssh = \"host-a\"\n[hosts.host-b]\nssh = \"host-b\"\n[ssh]\nprogram = \"{}\"\n",
            ssh.display()
        ),
    )
    .expect("write");
}

fn daneel(root: &Path, args: &[&str]) -> Command {
    let mut c = Command::new("timeout");
    lab_env(&mut c, root)
        .args(["-s", "KILL", "20", DANEEL])
        .args(args)
        .env("XDG_RUNTIME_DIR", root.join("r"))
        .env("TMUX_TMPDIR", root.join("r"))
        .env("RUST_MIN_STACK", NONE);
    c
}

#[test]
fn a_command_says_it_of_each_host_and_the_service_ends_to_be_started_again() {
    let root = LabRoot::new("nothread");
    configure(root.path());
    let o = daneel(root.path(), &["ls"]).output().expect("spawn");
    let said = String::from_utf8_lossy(&o.stdout) + String::from_utf8_lossy(&o.stderr);
    assert!(o.status.code().is_some_and(|c| c < 100), "{o:?}");
    assert!(
        ["host-a", "host-b", "no thread to ask it"]
            .iter()
            .all(|w| said.contains(w)),
        "{said}"
    );
    let o = daneel(root.path(), &["client", "run"])
        .output()
        .expect("spawn");
    let said = String::from_utf8_lossy(&o.stderr);
    // 1, which Restart=on-failure takes for one
    assert_eq!(o.status.code(), Some(1), "{said}");
    assert!(said.contains("client.no_thread"), "{said}");
}

#[test]
fn what_is_on_the_screen_says_it() {
    if !tmux_present() {
        return;
    }
    let t = Server::start("nothreadt");
    configure(t.root());
    t.ok(&["resize-window", "-t", "lab:0", "-x", "120", "-y", "30"]);
    let run = |args: &str| {
        let line = format!(
            "RUST_MIN_STACK={NONE} XDG_RUNTIME_DIR={0}/r TMUX_TMPDIR={0}/r DANEEL_VIEW_RO=0 {DANEEL} {args}; echo rc $?; exec sleep 1000",
            t.root().display()
        );
        t.ok(&["respawn-pane", "-k", "-t", "lab:0", &line]);
    };
    let sees = |what: &str| {
        t.wait(&["capture-pane", "-p", "-J", "-t", "lab:0"], |s| {
            s.contains(what)
        })
    };
    for popup in ["panel", "palette"] {
        run(popup);
        let s = sees("rc ");
        assert!(s.contains("no thread to look with"), "{popup}: {s}");
    }
    // as Daneel's own view panes have it (a pane without the word asks its tmux, which does not answer here: nothing shown, View only or not)
    run("view host-a 1-2 3");
    sees("no thread for the view");
    sees("r tries again");
    run("settings hosts");
    sees("host-a");
    t.ok(&["send-keys", "-t", "lab:0", "D"]);
    sees("no doctor, no thread for it");
}
