//! Restart in place, its checks (`daneel restart HOST PANE --dry-run`): only from the pane of the confirmed holder of the role restart.by
//! names, run in that pane itself; never over its own pane, nor a private one; each check and what it said, no text of the conversation;
//! exit 0 when nothing refuses, 7 with the check that does.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

mod support;

use daneel_json::{Value, parse};
use std::time::Duration;
use support::*;

fn lab(name: &str) -> Option<Lab> {
    Lab::with(name, r#"{"interval_ms":500}"#, &["host-c"], |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}},"roles":{{"lead":{{"holders":"one","mark":"L"}}}},"restart":{{"by":"role:lead"}}"#,
            h.path("host-c/tmux").display()
        )
    })
}

fn q(a: &str) -> String {
    format!("'{}'", a.replace('\'', "'\\''"))
}

/// A window of host-c running `cmd`; its pane id.
fn window(l: &Lab, cmd: &str) -> String {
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
}

fn set(l: &Lab, pane: &str, option: &str, value: &str) {
    l.h.tmux("host-c", &["set-option", "-p", "-t", pane, option, value]);
}

/// A stand-in named claude (`daneel_lab::fake_agent`: bash under that name, as tmux reads `pane_current_command` from argv[0]; not /bin/sh,
/// busybox in the flake's sandbox) that draws what Claude Code's screen shows at a free prompt (2.1.354: `❯`, a no-break space, the
/// footer), `typed` in its box, then waits on a fifo, forking nothing.
fn screen(l: &Lab, typed: &str) -> String {
    let claude = daneel_lab::fake_agent(&l.h.path("bin"));
    let fifo = l.h.path("bin/idle");
    let script = format!(
        "printf '%s\\n' '● Reply 2 to SECRETWORD.' \"❯{nb}$1\" '  ? for shortcuts'; [ -p {f} ] || mkfifo {f}; exec 9<>{f}; read -r _ <&9",
        nb = '\u{a0}',
        f = q(&fifo.to_string_lossy())
    );
    // exec: under `sh -c` the shell would stay the pane's foreground program
    format!(
        "exec {} -c {} x {}",
        q(&claude.to_string_lossy()),
        q(&script),
        q(typed)
    )
}

fn envelope(stdout: &[u8]) -> Value {
    let text = String::from_utf8_lossy(stdout);
    parse(text.trim_end()).unwrap_or_else(|e| panic!("{e:?}: {text:?}"))
}

static RUNS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// `daneel --json restart ARGS --dry-run` as run in `pane` itself (its process respawned: the pane keeps its id and options, measured on
/// 3.8a), as review_from in tests/asks.rs: exit code, envelope, and the output's bytes.
fn restart_from(l: &Lab, pane: &str, args: &[&str]) -> (Option<i32>, Value, String) {
    let n = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (out, rc) = (
        l.h.path(&format!("restart-{n}.out")),
        l.h.path(&format!("restart-{n}.rc")),
    );
    let cmd = format!(
        "cd /; env -i TMUX=\"$TMUX\" TMUX_PANE=\"$TMUX_PANE\" PATH={path} HOME={home} XDG_CONFIG_HOME={home}/c XDG_STATE_HOME={home}/state XDG_RUNTIME_DIR={run} TMUX_TMPDIR={run} CLAUDE_CONFIG_DIR={home}/.claude {bin} --json restart {args} --dry-run >{out} 2>&1; echo $? >{rc}.tmp; mv {rc}.tmp {rc}; exec sleep 600",
        path = q(&l.h.client_path().to_string_lossy()),
        home = q(&l.h.path("").to_string_lossy()),
        run = q(&l.h.runtime().to_string_lossy()),
        bin = q(env!("CARGO_BIN_EXE_daneel")),
        args = args.iter().map(|a| q(a)).collect::<Vec<_>>().join(" "),
        out = q(&out.to_string_lossy()),
        rc = q(&rc.to_string_lossy()),
    );
    l.h.tmux("host-c", &["respawn-pane", "-k", "-t", pane, &cmd]);
    let code = daneel_lab::until(
        "the restart's check in the pane ends",
        Duration::from_secs(30),
        Duration::from_millis(20),
        || {
            std::fs::read_to_string(&rc)
                .map_err(|e| e.to_string())?
                .trim()
                .parse::<i32>()
                .map_err(|e| e.to_string())
        },
    );
    let bytes = std::fs::read(&out).expect("the restart's output");
    (
        Some(code),
        envelope(&bytes),
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

fn code(v: &Value) -> Option<&str> {
    v.get("error")
        .and_then(|e| e.get("code"))
        .and_then(Value::as_str)
}

fn refused(v: &Value) -> Option<&str> {
    v.get("data")
        .and_then(|d| d.get("refused"))
        .and_then(Value::as_str)
}

/// The lead's pane may check a restart of another idle Claude pane: everything said, the model and the effort it would give back, nothing
/// of the conversation; each thing that is not sure refuses it, with its check; another process with the lead's $TMUX_PANE, the lead's own
/// pane and a private pane are refused before any check.
#[test]
fn a_restart_is_checked_only_from_the_leads_pane() {
    let Some(l) = lab("restart") else {
        return;
    };
    let lead = window(&l, "sleep 600");
    set(&l, &lead, "@claude_session", "c-lead");
    let target = window(&l, &screen(&l, ""));
    set(&l, &target, "@claude_session", "s-1");
    set(&l, &target, "@claude", "idle");
    set(&l, &target, "@daneel_prompt", "s-1 p-7");
    set(
        &l,
        &target,
        "@daneel_stop",
        "1 1798560000 s-1 p-7 claude-opus-5-6 low acceptEdits 0 0 1000000",
    );
    let project = l.h.path(".claude/projects/-work");
    std::fs::create_dir_all(&project).expect("project");
    let transcript = project.join("s-1.jsonl");
    let lines = [
        r#"{"type":"permission-mode","permissionMode":"acceptEdits"}"#,
        r#"{"type":"user","isSidechain":false,"message":{"role":"user","content":"SECRETWORD hello"}}"#,
        r#"{"type":"assistant","isSidechain":false,"requestedModel":"claude-opus-5-6","effort":"low","perTurnEffort":"low","message":{"model":"claude-opus-5-6","content":[{"type":"text","text":"SECRETWORD reply"}]}}"#,
    ];
    std::fs::write(&transcript, lines.join("\n") + "\n").expect("transcript");
    let server =
        l.h.tmux("host-c", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let number = |p: &str| p.trim_start_matches('%').to_owned();
    let t = number(&target);
    let _service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    // before the role: nobody holds it
    let (rc, v, _) = restart_from(&l, &lead, &["host-c", &t]);
    assert_eq!((rc, code(&v)), (Some(7), Some("not_restarter")), "{v}");
    let o = l
        .daneel(&[
            "--json",
            "role",
            "host-c",
            &server,
            &number(&lead),
            "lead",
            "on",
        ])
        .output()
        .expect("spawn");
    assert_eq!(o.status.code(), Some(0), "{o:?}");
    daneel_lab::until(
        "the lead's pane shows its role",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let v = l.h.tmux(
                "host-c",
                &["display-message", "-p", "-t", &lead, "#{@daneel_roles}"],
            );
            if v.contains("+lead") { Ok(()) } else { Err(v) }
        },
    );
    // everything as it must be
    let (rc, v, out) = daneel_lab::until(
        "the lead's role is confirmed",
        Duration::from_secs(15),
        Duration::from_millis(200),
        || {
            let r = restart_from(&l, &lead, &["host-c", &t]);
            if code(&r.1) == Some("not_restarter") {
                Err(r.1.to_string())
            } else {
                Ok(r)
            }
        },
    );
    assert_eq!(rc, Some(0), "{v}");
    let give = v
        .get("data")
        .and_then(|d| d.get("give"))
        .map(Value::to_string)
        .unwrap_or_default();
    assert!(
        give.contains("--model")
            && give.contains("claude-opus-5-6")
            && give.contains("--effort")
            && give.contains("low"),
        "{v}"
    );
    assert!(!out.contains("SECRETWORD"), "{out}");
    // another process of the user's with the lead's $TMUX and $TMUX_PANE: refused
    let pid = l.h.tmux("host-c", &["display-message", "-p", "#{pid}"]);
    let o = l
        .daneel(&["--json", "restart", "host-c", &t, "--dry-run"])
        .env(
            "TMUX",
            format!("{},{pid},0", l.h.path("host-c/tmux").display()),
        )
        .env("TMUX_PANE", &lead)
        .output()
        .expect("spawn");
    let v = envelope(&o.stdout);
    assert_eq!(
        (o.status.code(), code(&v)),
        (Some(7), Some("not_restarter")),
        "{v}"
    );
    assert!(v.to_string().contains("does not run in the pane"), "{v}");
    // its own pane
    let (rc, v, _) = restart_from(&l, &lead, &["host-c", &number(&lead)]);
    assert_eq!((rc, code(&v)), (Some(7), Some("not_restarter")), "{v}");
    assert!(v.to_string().contains("own session"), "{v}");
    // a crashed Claude's pane: its options stay, a shell (here a sleep) runs: refused by the agent check
    let crashed = window(&l, "sleep 600");
    for (k, v) in [
        ("@claude_session", "s-1"),
        ("@claude", "idle"),
        ("@daneel_prompt", "s-1 p-7"),
    ] {
        set(&l, &crashed, k, v);
    }
    set(
        &l,
        &crashed,
        "@daneel_stop",
        "1 1798560000 s-1 p-7 claude-opus-5-6 low acceptEdits 0 0 1000000",
    );
    let (rc, v, _) = daneel_lab::until(
        "the poll shows the crashed pane",
        Duration::from_secs(10),
        Duration::from_millis(100),
        || {
            let r = restart_from(&l, &lead, &["host-c", &number(&crashed)]);
            if code(&r.1) == Some("no_pane") || code(&r.1) == Some("pane_gone") {
                Err(r.1.to_string())
            } else {
                Ok(r)
            }
        },
    );
    assert_eq!((rc, refused(&v)), (Some(7), Some("agent")), "{v}");
    // the restart itself from outside the lead's pane: refused before anything, the pane as it was
    let o = l
        .daneel(&["--json", "restart", "host-c", &t])
        .output()
        .expect("spawn");
    let v = envelope(&o.stdout);
    assert_eq!(
        (o.status.code(), code(&v)),
        (Some(7), Some("not_restarter")),
        "{v}"
    );
    // the stop file is a person's to take away: from outside tmux taken
    let stopf = l.h.path("state/daneel/restart-stopped");
    std::fs::create_dir_all(stopf.parent().expect("parent")).expect("state");
    std::fs::write(&stopf, "1 host-c 2 s-1 end\n").expect("stop");
    let o = l
        .daneel(&["--json", "restart", "clear"])
        .output()
        .expect("spawn");
    assert_eq!(o.status.code(), Some(0), "{o:?}");
    assert!(!stopf.exists());
    // each refusal, with its check, then put back
    set(&l, &target, "@claude", "busy");
    let (rc, v, _) = restart_from(&l, &lead, &["host-c", &t]);
    assert_eq!((rc, refused(&v)), (Some(7), Some("state")), "{v}");
    set(&l, &target, "@claude", "idle");
    l.h.tmux(
        "host-c",
        &[
            "respawn-pane",
            "-k",
            "-t",
            &target,
            &screen(&l, "unsent words"),
        ],
    );
    let (rc, v, out) = daneel_lab::until(
        "the typed screen is drawn",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || {
            let r = restart_from(&l, &lead, &["host-c", &t]);
            if refused(&r.1) == Some("input") {
                Ok(r)
            } else {
                Err(r.1.to_string())
            }
        },
    );
    assert_eq!(rc, Some(7), "{v}");
    assert!(!out.contains("unsent words"), "{out}");
    l.h.tmux(
        "host-c",
        &["respawn-pane", "-k", "-t", &target, &screen(&l, "")],
    );
    let stop = l.h.path("state/daneel/restart-stopped");
    std::fs::create_dir_all(stop.parent().expect("parent")).expect("state");
    std::fs::write(&stop, "").expect("stop");
    let (rc, v, _) = daneel_lab::until(
        "the free screen is drawn again",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || {
            let r = restart_from(&l, &lead, &["host-c", &t]);
            if refused(&r.1) == Some("stopped") {
                Ok(r)
            } else {
                Err(r.1.to_string())
            }
        },
    );
    assert_eq!(rc, Some(7), "{v}");
    std::fs::remove_file(&stop).expect("unstop");
    // a call made before the record (its time is read: one with none counts as after it)
    let cron = r#"{"type":"assistant","isSidechain":false,"timestamp":"2026-12-01T00:00:00.000Z","requestedModel":"claude-opus-5-6","effort":"low","perTurnEffort":"low","message":{"model":"claude-opus-5-6","content":[{"type":"tool_use","id":"t1","name":"CronCreate","input":{"cron":"1 1 * * *","prompt":"p"}}]}}"#;
    std::fs::write(&transcript, [lines[0], lines[1], cron].join("\n") + "\n").expect("cron");
    // this turn's record says no cron: Claude's own list decides (one of an earlier process ended with it)
    let (rc, v, _) = restart_from(&l, &lead, &["host-c", &t]);
    assert_eq!(rc, Some(0), "{v}");
    // a prompt after the record (a turn stopped with Esc writes no Stop): the transcript decides, and its cron refuses
    set(&l, &target, "@daneel_prompt", "s-1 p-8");
    let (rc, v, _) = restart_from(&l, &lead, &["host-c", &t]);
    assert_eq!((rc, refused(&v)), (Some(7), Some("crons")), "{v}");
    // and the sub-agents' files count too
    std::fs::write(&transcript, lines.join("\n") + "\n").expect("transcript");
    let sub = project.join("s-1/subagents");
    std::fs::create_dir_all(&sub).expect("subagents");
    std::fs::write(
        sub.join("agent-a1.jsonl"),
        cron.replace(r#""isSidechain":false"#, r#""isSidechain":true"#) + "\n",
    )
    .expect("agent");
    let (rc, v, _) = restart_from(&l, &lead, &["host-c", &t]);
    assert_eq!((rc, refused(&v)), (Some(7), Some("crons")), "{v}");
    std::fs::remove_file(sub.join("agent-a1.jsonl")).expect("unagent");
    set(&l, &target, "@daneel_prompt", "s-1 p-7");
    let (rc, v, _) = restart_from(&l, &lead, &["host-c", &t]);
    assert_eq!(rc, Some(0), "{v}");
    // a private pane: refused before any check
    let o = l
        .daneel(&["--json", "private", "host-c", &server, &t, "on"])
        .output()
        .expect("spawn");
    assert_eq!(o.status.code(), Some(0), "{o:?}");
    let (rc, v, _) = daneel_lab::until(
        "the mark is kept",
        Duration::from_secs(10),
        Duration::from_millis(100),
        || {
            let r = restart_from(&l, &lead, &["host-c", &t]);
            if r.0 == Some(7) && code(&r.1) == Some("refused") {
                Ok(r)
            } else {
                Err(r.1.to_string())
            }
        },
    );
    assert!(v.to_string().contains("private"), "{rc:?} {v}");
}
