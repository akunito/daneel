//! The bar's one list to tmux over its budget, as `doctor` and `ls` say it; a tmux program of another version, as `doctor` notes it; and a
//! prompt hook wired in Claude Code's settings that has left no turn's record on any idle Claude pane here.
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

/// Claude Code's settings.json (the lab's CLAUDE_CONFIG_DIR) with these hook events running `command`, and `extra` keys at its top.
fn wire_with(l: &Lab, events: &[&str], command: &str, extra: &str) {
    let hooks: Vec<String> = events
        .iter()
        .map(|e| {
            format!(
                r#""{e}":[{{"matcher":"","hooks":[{{"type":"command","command":{}}}]}}]"#,
                Value::from(command)
            )
        })
        .collect();
    let dir = l.h.path(".claude");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(
        dir.join("settings.json"),
        format!(r#"{{"model":"x"{extra},"hooks":{{{}}}}}"#, hooks.join(",")),
    )
    .expect("settings");
}

fn wire(l: &Lab, events: &[&str], command: &str) {
    wire_with(l, events, command, "");
}

/// A pane that keeps remain-on-exit on after an end whose answer was lost (`@daneel_hold_exit`, the agent's `unmark-moved … hold`) is named by
/// doctor with the one tmux line that gives it back, and that line does; a value the agent never writes is no hold. Nothing where none holds.
#[test]
fn doctor_names_a_held_pane_with_the_line_that_gives_it_back() {
    let Some(l) = Lab::with("holdex", r#"{"interval_ms":500}"#, &["host-c"], |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}}"#,
            h.path("host-c/tmux").display()
        )
    }) else {
        return;
    };
    let pane = l.h.tmux(
        "host-c",
        &[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            "main:",
            "sleep 600",
        ],
    );
    let pane = pane.trim().to_owned();
    let odd = l.h.tmux(
        "host-c",
        &[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            "main:",
            "sleep 600",
        ],
    );
    let odd = odd.trim().to_owned();
    let held = |text: &str| {
        text.lines()
            .filter(|l| l.starts_with("warn  hold: "))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (v, text) = both(&l, &["doctor"], None);
    assert!(held(&text).is_empty(), "{text}");
    assert_eq!(
        v.get("held_exit").map(ToString::to_string).as_deref(),
        Some("[]"),
        "{v}"
    );
    for (p, o, w) in [
        (&pane, "remain-on-exit", "on"),
        (&pane, "@daneel_hold_exit", "off"),
        (&odd, "@daneel_hold_exit", "maybe"),
    ] {
        l.h.tmux("host-c", &["set-option", "-p", "-t", p, o, w]);
    }
    let (v, text) = both(&l, &["doctor"], None);
    let lines = held(&text);
    assert_eq!(lines.len(), 1, "{text}");
    let n = pane.trim_start_matches('%');
    assert!(
        lines[0].starts_with(&format!("warn  hold: pane {pane} keeps remain-on-exit on")),
        "{}",
        lines[0]
    );
    assert_eq!(
        v.get("held_exit").map(ToString::to_string),
        Some(format!(r#"[{{"pane":{n},"own":"off"}}]"#)),
        "{v}"
    );
    // the line, run as it is said (its `\;` is tmux's own separator): the pane's own back, the hold gone
    let said = lines[0]
        .split_once("give it back: tmux ")
        .expect("the line")
        .1;
    // the configured server's socket first (audit of the hold, L2: the default server's %N is another pane)
    let sock = l.h.path("host-c/tmux").display().to_string();
    let said = said
        .strip_prefix(&format!("-S '{sock}' "))
        .unwrap_or_else(|| panic!("not on {sock}: {said}"));
    let words: Vec<&str> = said
        .split(' ')
        .map(|w| if w == "\\;" { ";" } else { w })
        .collect();
    l.h.tmux("host-c", &words);
    let opt = |o: &str| {
        l.h.tmux("host-c", &["show-options", "-pqv", "-t", &pane, o])
            .trim()
            .to_owned()
    };
    assert_eq!(
        (opt("remain-on-exit"), opt("@daneel_hold_exit")),
        ("off".to_owned(), String::new())
    );
    let (_, text) = both(&l, &["doctor"], None);
    assert!(held(&text).is_empty(), "{text}");
}

/// The prompt hook fails open without a word (no tmux or jq on the PATH Claude Code gives its hooks): where Claude Code's settings wire it,
/// a Claude pane here has had a turn (its prompt, or done) and none has a turn's record of its own conversation, `doctor` says so in one
/// line, by what the panes show; a hook not wired for Stop or for UserPromptSubmit, or hooks disabled, said as that. Nothing where nothing
/// wires it, where no pane had a turn yet (a fresh session, or all after a tmux restart), where a record is there, or for a pane that is
/// no Claude's (as restart in place counts them).
#[test]
fn doctor_says_a_wired_prompt_hook_that_left_no_record() {
    let Some(l) = Lab::with("hookrec", r#"{"interval_ms":500}"#, &["host-c"], |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}}"#,
            h.path("host-c/tmux").display()
        )
    }) else {
        return;
    };
    let window = |cmd: &str| {
        l.h.tmux(
            "host-c",
            &[
                "new-window",
                "-d",
                "-P",
                "-F",
                "#{pane_id}",
                "-t",
                "main:",
                cmd,
            ],
        )
    };
    let pane = window(&daneel_lab::as_agent_in(
        &l.h.path("bin"),
        "while :; do sleep 1000; done",
    ));
    let set = |p: &str, o: &str, v: &str| {
        l.h.tmux("host-c", &["set-option", "-p", "-t", p, o, v]);
    };
    let unset = |o: &str| {
        l.h.tmux("host-c", &["set-option", "-pu", "-t", &pane, o]);
    };
    set(&pane, "@claude_session", "s-1");
    set(&pane, "@claude", "idle");
    // a shell's pane that kept a Claude's options (one that crashed): no Claude of restart's, never counted
    let shell = window("sleep 600");
    set(&shell, "@claude_session", "s-2");
    set(&shell, "@claude", "done");
    set(&shell, "@daneel_prompt", "s-2 p-1");
    let line = |text: &str| {
        text.lines()
            .find(|l| l.starts_with("warn  hook: "))
            .map(str::to_owned)
    };
    let hook = |v: &Value| v.get("prompt_hook").cloned().unwrap_or(Value::Null);
    let int = |v: &Value, k: &str| hook(v).get(k).and_then(Value::as_i64);
    // nothing wires it: nothing said
    let (v, text) = both(&l, &["doctor"], None);
    assert_eq!(line(&text), None, "{text}");
    assert_eq!(hook(&v), Value::Null, "{v}");
    // another verb of the agent is no prompt hook
    wire(&l, &["Stop"], "/nix/store/x-daneel/bin/daneel-agent role");
    let (v, text) = both(&l, &["doctor"], None);
    assert_eq!(line(&text), None, "{text}");
    assert_eq!(hook(&v), Value::Null, "{v}");
    // as a wiring by a store path writes it, its PATH first
    let cmd = r#"out=$(PATH=/nix/store/a-tmux/bin:/nix/store/b-jq/bin:$PATH /nix/store/x-daneel-agent/bin/daneel-agent prompt-hook) || exit 0; printf '%s' "$out""#;
    let all = ["UserPromptSubmit", "SessionStart", "Stop"];
    wire(&l, &all, cmd);
    // wired, and no turn yet on its one Claude pane (the shell's pane is none): nothing to tell by
    let (v, text) = both(&l, &["doctor"], None);
    assert_eq!(line(&text), None, "{text}");
    assert_eq!(
        (int(&v, "idle"), int(&v, "turned")),
        (Some(1), Some(0)),
        "{v}"
    );
    // a prompt a hold refused had no turn: none either
    set(&pane, "@daneel_prompt", "s-1 p-1 held");
    let (v, text) = both(&l, &["doctor"], None);
    assert_eq!(line(&text), None, "{text}");
    assert_eq!(int(&v, "turned"), Some(0), "{v}");
    unset("@daneel_prompt");
    // a turn ended (done), and nothing of the hook on the pane
    set(&pane, "@claude", "done");
    let (v, text) = both(&l, &["doctor"], None);
    let said = line(&text).unwrap_or_else(|| panic!("no hook line:\n{text}"));
    assert!(
        said.contains("1 Claude pane here")
            && said.contains("no prompt's either")
            && said.contains("tmux or jq"),
        "{said}"
    );
    let h = hook(&v);
    assert_eq!(
        h.get("stop_wired").and_then(Value::as_bool),
        Some(true),
        "{v}"
    );
    assert_eq!(
        h.get("prompt_wired").and_then(Value::as_bool),
        Some(true),
        "{v}"
    );
    assert_eq!(h.get("read").and_then(Value::as_bool), Some(true), "{v}");
    assert_eq!(
        (
            int(&v, "turned"),
            int(&v, "with_prompt"),
            int(&v, "with_stop")
        ),
        (Some(1), Some(0), Some(0)),
        "{v}"
    );
    // its prompts reach the pane, its turns' ends do not
    set(&pane, "@claude", "idle");
    set(&pane, "@daneel_prompt", "s-1 p-7");
    let (v, text) = both(&l, &["doctor"], None);
    let said = line(&text).unwrap_or_else(|| panic!("no hook line:\n{text}"));
    assert!(said.contains("prompts are recorded"), "{said}");
    assert_eq!(int(&v, "with_prompt"), Some(1), "{v}");
    // a record of another conversation (one before, which the broken hook could not clear) is none of this one's
    set(
        &pane,
        "@daneel_stop",
        "1 1798560000 s-0 p-3 claude-opus-5-6 low default 0 0 200000",
    );
    let (v, text) = both(&l, &["doctor"], None);
    assert!(line(&text).is_some(), "{text}");
    assert_eq!(int(&v, "with_stop"), Some(0), "{v}");
    // a record of its conversation that is no record (another shape): none either (restart refuses it as bad_record)
    set(&pane, "@daneel_stop", "2 1798560000 s-1 p-7 x");
    let (v, text) = both(&l, &["doctor"], None);
    assert!(line(&text).is_some(), "{text}");
    assert_eq!(int(&v, "with_stop"), Some(0), "{v}");
    // its own record: nothing said
    set(
        &pane,
        "@daneel_stop",
        "1 1798560000 s-1 p-7 claude-opus-5-6 low default 0 0 200000",
    );
    let (v, text) = both(&l, &["doctor"], None);
    assert_eq!(line(&text), None, "{text}");
    assert_eq!(int(&v, "with_stop"), Some(1), "{v}");
    // no Claude idle: nothing to tell by
    unset("@daneel_stop");
    set(&pane, "@claude", "working");
    let (v, text) = both(&l, &["doctor"], None);
    assert_eq!(line(&text), None, "{text}");
    assert_eq!(int(&v, "idle"), Some(0), "{v}");
    // wired, but not for Stop: said as that
    set(&pane, "@claude", "idle");
    wire(&l, &["UserPromptSubmit"], cmd);
    let (v, text) = both(&l, &["doctor"], None);
    let said = line(&text).unwrap_or_else(|| panic!("no hook line:\n{text}"));
    assert!(said.contains("not for Stop"), "{said}");
    assert_eq!(
        hook(&v).get("stop_wired").and_then(Value::as_bool),
        Some(false),
        "{v}"
    );
    // wired for Stop but not for UserPromptSubmit: its records never match a prompt, restart refuses each (stale_record), records or not
    wire(&l, &["SessionStart", "Stop"], cmd);
    set(
        &pane,
        "@daneel_stop",
        "1 1798560000 s-1 p-7 claude-opus-5-6 low default 0 0 200000",
    );
    let (v, text) = both(&l, &["doctor"], None);
    let said = line(&text).unwrap_or_else(|| panic!("no hook line:\n{text}"));
    assert!(said.contains("not for UserPromptSubmit"), "{said}");
    assert_eq!(
        hook(&v).get("prompt_wired").and_then(Value::as_bool),
        Some(false),
        "{v}"
    );
    // all wired, and Claude Code's hooks turned off in the same file
    unset("@daneel_stop");
    wire_with(&l, &all, cmd, r#","disableAllHooks":true"#);
    let (v, text) = both(&l, &["doctor"], None);
    let said = line(&text).unwrap_or_else(|| panic!("no hook line:\n{text}"));
    assert!(said.contains("disableAllHooks"), "{said}");
    assert_eq!(
        hook(&v).get("disabled").and_then(Value::as_bool),
        Some(true),
        "{v}"
    );
    // said with no turn yet too: with every hook off nothing on a pane ever shows one (the re-audit of doctor-stop, 1)
    unset("@daneel_prompt");
    set(&pane, "@claude", "idle");
    let (v, text) = both(&l, &["doctor"], None);
    assert_eq!(int(&v, "turned"), Some(0), "{v}");
    let said = line(&text).unwrap_or_else(|| panic!("no hook line:\n{text}"));
    assert!(said.contains("disableAllHooks"), "{said}");
    let refused = l.h.refused();
    assert!(refused.is_none(), "{refused:?}");
}
