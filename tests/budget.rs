//! The bar's one list to tmux over its budget, as `doctor` and `ls` say it; and a tmux program of another version, as `doctor` notes it.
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

use daneel_json::{Value, parse};
use std::fmt::Write as _;
use std::time::Duration;
use support::*;

/// `daneel --json ARGS` in the lab: its `data`, and its text without `--json`.
fn both(l: &Lab, args: &[&str], path: Option<&std::ffi::OsStr>) -> (Value, String) {
    let run = |json: bool| {
        let mut c = l.daneel(&[]);
        if json {
            c.arg("--json");
        }
        c.args(args);
        if let Some(p) = path {
            c.env("PATH", p);
        }
        let o = c.output().expect("spawn");
        String::from_utf8(o.stdout).expect("utf-8")
    };
    let v = parse(run(true).trim_end()).expect("JSON");
    let data = v.get("data").unwrap_or_else(|| panic!("no data: {v}"));
    (data.clone(), run(false))
}

fn over(v: &Value) -> Option<bool> {
    v.get("bar_budget")?.get("over")?.as_bool()
}

/// 150 machines more, with long names, that ssh never reaches (the lab's ssh gives up on them at once): their chips are more than the room
/// that tmux's one list leaves, so the service cuts them, and `doctor` and `ls --json` say so.
#[test]
fn a_bar_over_budget_is_said_by_doctor_and_ls() {
    let Some(l) = Lab::with("budget", r#"{"interval_ms":500}"#, &["here"], |_| {
        String::new()
    }) else {
        return;
    };
    let ssh = l.h.path("ssh-x");
    daneel_lab::write_program(
        &ssh,
        &format!(
            "#!/bin/sh\nfor a; do case $a in x-*) exit 255 ;; esac; done\nexec '{}' \"$@\"\n",
            l.h.path("ssh").display()
        ),
    );
    let mut hosts = String::from(r#""host-a":{},"host-b":{}"#);
    for i in 0..150 {
        let _ = write!(hosts, r#","x-a-machine-with-a-long-name-{i:02}":{{}}"#);
    }
    let config = format!(
        r#"{{"self":{{"name":"here"}},"hosts":{{{hosts}}},"ssh":{{"config":"{}","program":"{}"}},"poll":{{"interval_ms":500}},"tmux":{{"socket":"{}","push":true}}}}"#,
        l.h.ssh_config().display(),
        ssh.display(),
        l.h.path("here/tmux").display()
    );
    std::fs::write(l.h.path("c/daneel/config.json"), config).expect("write");
    // no service: nobody to say it
    let (v, _) = both(&l, &["ls"], None);
    assert_eq!(v.get("bar_budget"), Some(&Value::Null), "{v}");
    let _s = l.service();
    daneel_lab::until(
        "the service to cut the bar",
        Duration::from_secs(20),
        Duration::from_millis(100),
        || {
            let (v, _) = both(&l, &["ls"], None);
            if over(&v) == Some(true) {
                Ok(())
            } else {
                Err(v
                    .get("bar_budget")
                    .map(Value::to_string)
                    .unwrap_or_default())
            }
        },
    );
    let (v, text) = both(&l, &["doctor"], None);
    assert_eq!(over(&v), Some(true), "{v}");
    let lean = v.get("bar_budget").and_then(|b| b.get("lean"));
    assert_eq!(lean.and_then(Value::as_bool), Some(true), "{v}");
    let line = text
        .lines()
        .find(|l| l.starts_with("warn  budget: "))
        .unwrap_or_else(|| panic!("no budget line:\n{text}"));
    assert!(
        line.contains("the chips without their words")
            && line.ends_with("(the bar's list for tmux is over 16,364 bytes)"),
        "{line}"
    );
    let refused = l.h.refused();
    assert!(refused.is_none(), "{refused:?}");
}

/// The tmux program here (`tmux -V`) is what the bar, the service and its client run: another version than the supported one is noted,
/// the supported one is not.
#[test]
fn doctor_notes_a_tmux_program_of_another_version() {
    let Some(l) = Lab::new("tmuxv", r#"{"interval_ms":500}"#) else {
        return;
    };
    let fake = l.h.path("fake");
    std::fs::create_dir_all(&fake).expect("mkdir");
    daneel_lab::write_program(
        &fake.join("tmux"),
        &format!(
            "#!/bin/sh\nfor a; do [ \"$a\" = -V ] && echo 'tmux 3.7b' && exit 0; done\nexec '{}' \"$@\"\n",
            l.h.path("guard/tmux").display()
        ),
    );
    let path = std::env::join_paths(
        std::iter::once(fake).chain(std::env::split_paths(&l.h.client_path())),
    )
    .expect("PATH");
    let supported = daneel_client::supported_tmux().expect("a supported version");
    let (v, text) = both(&l, &["doctor"], Some(&path));
    assert_eq!(
        v.get("tmux_program").and_then(Value::as_str),
        Some("3.7b"),
        "{v}"
    );
    let want = format!(
        "warn  tmux: the tmux found on PATH here is tmux 3.7b (tmux -V), the one most of the bar's commands run; Daneel is tested only on {supported}"
    );
    assert!(text.lines().any(|l| l.starts_with(&want)), "{text}");
    // the supported one: no note
    let (v, text) = both(&l, &["doctor"], None);
    assert_eq!(
        v.get("tmux_program").and_then(Value::as_str),
        Some(supported),
        "{v}"
    );
    assert!(!text.contains("tmux program is"), "{text}");
    let refused = l.h.refused();
    assert!(refused.is_none(), "{refused:?}");
}
