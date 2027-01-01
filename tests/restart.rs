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

/// host-c as this machine, with the role restart.by names and a sync program whose lease is this machine's (the dry run asks it, as the
/// restart does before its TERM).
fn lab(name: &str) -> Option<Lab> {
    let l = Lab::with(name, r#"{"interval_ms":500}"#, &["host-c"], |h| {
        let stub = h.path("sync");
        daneel_lab::write_program(
            &stub,
            "#!/bin/sh\ncase $1 in\nlease) echo 'held LAB 2 1200 yes' ;;\n*) exit 9 ;;\nesac\n",
        );
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}},"sync":{{"command":"{}"}},"roles":{{"lead":{{"holders":"one","mark":"L"}}}},"restart":{{"by":"role:lead"}}"#,
            h.path("host-c/tmux").display(),
            stub.display()
        )
    })?;
    sync_name(&l);
    Some(l)
}

/// This machine's word in the sync program's lease line.
fn sync_name(l: &Lab) {
    let conf = l.h.path("c/daneel/config.json");
    let text = std::fs::read_to_string(&conf).expect("config");
    let text = text.replacen(
        r#""hosts":{"#,
        r#""hosts":{"host-c":{"sync_name":"LAB"},"#,
        1,
    );
    std::fs::write(&conf, text).expect("config");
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

/// `screen`'s stand-in with a command of its own still running, as Claude Code runs one: its direct child, writing to `…/tasks/ID.output`
/// (the agent's works count, measured on 2.1.354).
fn screen_working(l: &Lab) -> String {
    let claude = daneel_lab::fake_agent(&l.h.path("bin"));
    let tasks = l.h.path("work/tasks");
    std::fs::create_dir_all(&tasks).expect("tasks");
    let fifo = l.h.path("bin/idle-w");
    let script = format!(
        "sleep 600 >{t} & printf '%s\\n' '● Reply 2.' \"❯{nb}\" '  ? for shortcuts'; [ -p {f} ] || mkfifo {f}; exec 9<>{f}; read -r _ <&9",
        t = q(&tasks.join("w1.output").to_string_lossy()),
        nb = '\u{a0}',
        f = q(&fifo.to_string_lossy())
    );
    format!("exec {} -c {} x", q(&claude.to_string_lossy()), q(&script))
}

fn envelope(stdout: &[u8]) -> Value {
    let text = String::from_utf8_lossy(stdout);
    parse(text.trim_end()).unwrap_or_else(|e| panic!("{e:?}: {text:?}"))
}

/// `in_pane`'s `extra` that starts the restart in the pane and does not wait for its end (the words it is given: none).
const NO_WAIT: &str = " ";

static RUNS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// `daneel --json restart ARGS --dry-run` as run in `pane` itself (its process respawned: the pane keeps its id and options, measured on
/// 3.8a), as review_from in tests/asks.rs: exit code, envelope, and the output's bytes.
fn restart_from(l: &Lab, pane: &str, args: &[&str]) -> (Option<i32>, Value, String) {
    restart_in_pane(l, pane, args, "--dry-run")
}

/// `restart_from` with `extra` after the words (`--dry-run`, or nothing: the restart itself).
fn restart_in_pane(
    l: &Lab,
    pane: &str,
    args: &[&str],
    extra: &str,
) -> (Option<i32>, Value, String) {
    in_pane(
        l,
        pane,
        r#"TMUX="$TMUX" TMUX_PANE="$TMUX_PANE""#,
        args,
        extra,
    )
}

/// `daneel --json restart ARGS EXTRA` run in `pane`, with `tmux_env` for its $TMUX and $TMUX_PANE (empty ones: as an agent that drops them).
fn in_pane(
    l: &Lab,
    pane: &str,
    tmux_env: &str,
    args: &[&str],
    extra: &str,
) -> (Option<i32>, Value, String) {
    let n = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (out, rc) = (
        l.h.path(&format!("restart-{n}.out")),
        l.h.path(&format!("restart-{n}.rc")),
    );
    let cmd = format!(
        "cd /; env -i {tmux_env} PATH={path} HOME={home} XDG_CONFIG_HOME={home}/c XDG_STATE_HOME={home}/state XDG_RUNTIME_DIR={run} TMUX_TMPDIR={run} CLAUDE_CONFIG_DIR={home}/.claude {bin} --json restart {args} {extra} >{out} 2>&1; echo $? >{rc}.tmp; mv {rc}.tmp {rc}; exec sleep 600",
        path = q(&l.h.client_path().to_string_lossy()),
        home = q(&l.h.path("").to_string_lossy()),
        run = q(&l.h.runtime().to_string_lossy()),
        bin = q(env!("CARGO_BIN_EXE_daneel")),
        args = args.iter().map(|a| q(a)).collect::<Vec<_>>().join(" "),
        tmux_env = tmux_env,
        out = q(&out.to_string_lossy()),
        rc = q(&rc.to_string_lossy()),
    );
    l.h.tmux("host-c", &["respawn-pane", "-k", "-t", pane, &cmd]);
    if extra == NO_WAIT {
        return (None, Value::Null, String::new());
    }
    let code = daneel_lab::until(
        "the restart's check in the pane ends",
        Duration::from_secs(90),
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

/// `lab`'s, with a lease that waits while `hold` is there, after leaving `asked`: the moment between the checks' first look and their last.
fn lab_holding(name: &str) -> Option<Lab> {
    let l = Lab::with(name, r#"{"interval_ms":500}"#, &["host-c"], |h| {
        let stub = h.path("sync");
        daneel_lab::write_program(
            &stub,
            &format!(
                "#!/bin/sh\ncase $1 in\nlease) if [ -e {hold} ]; then : >{asked}; while [ -e {hold} ]; do sleep 0.05; done; fi; echo 'held LAB 2 1200 yes' ;;\n*) exit 9 ;;\nesac\n",
                hold = q(&h.path("hold").to_string_lossy()),
                asked = q(&h.path("asked").to_string_lossy()),
            ),
        );
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}},"sync":{{"command":"{}"}},"roles":{{"lead":{{"holders":"one","mark":"L"}}}},"restart":{{"by":"role:lead"}}"#,
            h.path("host-c/tmux").display(),
            stub.display()
        )
    })?;
    sync_name(&l);
    Some(l)
}

/// `screen`'s stand-in with its prompt box drawn last, the cursor in it: what a person types there echoes into the box (the tty's echo).
fn screen_last(l: &Lab) -> String {
    let claude = daneel_lab::fake_agent(&l.h.path("bin"));
    let fifo = l.h.path("bin/idle-last");
    let script = format!(
        "printf '%s\\n%s\\n%s' '● Reply 2.' '  ? for shortcuts' \"❯{nb}\"; [ -p {f} ] || mkfifo {f}; exec 9<>{f}; read -r _ <&9",
        nb = '\u{a0}',
        f = q(&fifo.to_string_lossy())
    );
    format!("exec {} -c {}", q(&claude.to_string_lossy()), q(&script))
}

/// A pane of `screen_last` made ready for a restart of conversation `sid`: idle, its turn's record of prompt p-7, its transcript.
fn ready_last(l: &Lab, sid: &str) -> String {
    let pane = window(l, &screen_last(l));
    set(l, &pane, "@claude_session", sid);
    set(l, &pane, "@claude", "idle");
    set(l, &pane, "@daneel_prompt", &format!("{sid} p-7"));
    set(
        l,
        &pane,
        "@daneel_stop",
        &format!("1 1798560000 {sid} p-7 claude-opus-5-6 low acceptEdits 0 0 1000000"),
    );
    let project = l.h.path(".claude/projects/-work");
    std::fs::create_dir_all(&project).expect("project");
    std::fs::write(
        project.join(format!("{sid}.jsonl")),
        r#"{"type":"permission-mode","permissionMode":"acceptEdits"}
{"type":"assistant","isSidechain":false,"requestedModel":"claude-opus-5-6","effort":"low","message":{"model":"claude-opus-5-6","content":[{"type":"text","text":"SECRETWORD"}]}}
"#,
    )
    .expect("transcript");
    pane
}

/// What changes between the checks' first look and the TERM is looked at again, last before the TERM: a draft typed into the box, a turn
/// that came and went (its record, its prompt), its state turned done, its pane joined into another window, the transcript grown, a
/// sub-agent's file new; each refuses at `again`, the dry run and the
/// restart alike, the restart with nothing written and no TERM (the audit of the upgrade, 30 Dec, M1). Nothing changed: it passes.
#[test]
fn what_changed_since_the_checks_began_refuses_before_the_term() {
    let Some(l) = lab_holding("restartagain") else {
        return;
    };
    let lead = window(&l, "sleep 600");
    set(&l, &lead, "@claude_session", "c-lead");
    let server =
        l.h.tmux("host-c", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let _service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    give_lead(&l, &server, &lead);
    let project = l.h.path(".claude/projects/-work");
    let (hold, asked) = (l.h.path("hold"), l.h.path("asked"));
    // the dry run (or the restart, `extra` empty) of `pane`, with `change` made while its lease is asked
    let run = |pane: &str, extra: &str, change: &dyn Fn()| {
        std::fs::write(&hold, "").expect("hold");
        let _ = std::fs::remove_file(&asked);
        let t = pane.trim_start_matches('%').to_owned();
        std::thread::scope(|s| {
            let r = s.spawn(|| restart_in_pane(&l, &lead, &["host-c", &t], extra));
            daneel_lab::until(
                "the checks ask the lease",
                Duration::from_secs(30),
                Duration::from_millis(20),
                || {
                    if asked.exists() {
                        Ok(())
                    } else {
                        Err(String::new())
                    }
                },
            );
            change();
            std::fs::remove_file(&hold).expect("release the hold");
            r.join().expect("the run")
        })
    };
    let again = |v: &Value| refused(v) == Some("again");
    // a new pane passes the checks once a poll has seen it with its options (before: no_pane, or changed), the hold not there
    let polled = |pane: &str| {
        daneel_lab::until(
            "the new pane passes the checks",
            Duration::from_secs(20),
            Duration::from_millis(200),
            || {
                let r = restart_from(&l, &lead, &["host-c", pane.trim_start_matches('%')]);
                if r.0 == Some(0) {
                    Ok(())
                } else {
                    Err(r.1.to_string())
                }
            },
        );
    };
    // nothing changed: the dry run passes (the hold itself refuses nothing)
    let calm = ready_last(&l, "11111111-2222-4333-8444-555555555555");
    polled(&calm);
    let (rc, v, _) = run(&calm, "--dry-run", &|| {});
    assert_eq!(rc, Some(0), "{v}");
    // a draft typed into the box meanwhile
    let draft = ready_last(&l, "22222222-3333-4444-8555-666666666666");
    polled(&draft);
    let (rc, v, _) = run(&draft, "--dry-run", &|| {
        l.h.press_when("host-c", &draft, "? for shortcuts", &["-l", "a draft"]);
        daneel_lab::until(
            "the draft shows",
            Duration::from_secs(10),
            Duration::from_millis(20),
            || {
                let c = l.h.tmux("host-c", &["capture-pane", "-p", "-t", &draft]);
                if c.contains("a draft") {
                    Ok(())
                } else {
                    Err(c)
                }
            },
        );
    });
    assert!(rc == Some(7) && again(&v), "{v}");
    // a turn came and went: a new prompt and its record
    let sid = "33333333-4444-4555-8666-777777777777";
    let turn = ready_last(&l, sid);
    polled(&turn);
    let (rc, v, _) = run(&turn, "--dry-run", &|| {
        set(&l, &turn, "@daneel_prompt", &format!("{sid} p-8"));
        set(
            &l,
            &turn,
            "@daneel_stop",
            &format!("1 1798560100 {sid} p-8 claude-opus-5-6 low acceptEdits 0 1 1000000"),
        );
    });
    assert!(rc == Some(7) && again(&v), "{v}");
    // the transcript grew, the pane as it was
    let sid = "44444444-5555-4666-8777-888888888888";
    let grew = ready_last(&l, sid);
    polled(&grew);
    let (rc, v, _) = run(&grew, "--dry-run", &|| {
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(project.join(format!("{sid}.jsonl")))
            .expect("open");
        std::io::Write::write_all(
            &mut f,
            b"{\"type\":\"user\",\"message\":{\"content\":\"x\"}}\n",
        )
        .expect("append");
    });
    assert!(rc == Some(7) && again(&v), "{v}");
    // a sub-agent's file new
    let sid = "55555555-6666-4777-8888-999999999999";
    let sub = ready_last(&l, sid);
    polled(&sub);
    let (rc, v, _) = run(&sub, "--dry-run", &|| {
        let d = project.join(sid).join("subagents");
        std::fs::create_dir_all(&d).expect("subagents");
        std::fs::write(d.join("agent-a1.jsonl"), "{\"type\":\"user\"}\n").expect("agent");
    });
    assert!(rc == Some(7) && again(&v), "{v}");
    // its state another (a turn's end seen as done), and its pane joined into another window
    let done = ready_last(&l, "77777777-8888-4999-8aaa-bbbbbbbbbbbb");
    polled(&done);
    let (rc, v, _) = run(&done, "--dry-run", &|| set(&l, &done, "@claude", "done"));
    // the pane's compare, not the box's (a joined pane is resized: the re-audit of restart-stale)
    assert!(
        rc == Some(7) && again(&v) && v.to_string().contains("the pane changed"),
        "{v}"
    );
    let moved = ready_last(&l, "88888888-9999-4aaa-8bbb-cccccccccccc");
    polled(&moved);
    // into another window (break-pane of a window's only pane keeps that window's id: 20 rounds of 20 on 3.8a, 30 Dec)
    let other = window(&l, "sleep 600");
    let (rc, v, _) = run(&moved, "--dry-run", &|| {
        l.h.tmux("host-c", &["join-pane", "-d", "-s", &moved, "-t", &other]);
    });
    // the pane's compare, not the box's (a joined pane is resized: the re-audit of restart-stale)
    assert!(
        rc == Some(7) && again(&v) && v.to_string().contains("the pane changed"),
        "{v}"
    );
    // the restart itself: refused at the same step, no stop file, its Claude still running
    let sid = "66666666-7777-4888-8999-aaaaaaaaaaaa";
    let real = ready_last(&l, sid);
    polled(&real);
    let (rc, v, _) = run(&real, "", &|| {
        set(&l, &real, "@daneel_prompt", &format!("{sid} p-8"));
    });
    assert!(
        rc == Some(7) && v.to_string().contains("refused: again"),
        "{v}"
    );
    assert!(!l.h.path("state/daneel/restart-stopped").exists());
    assert_eq!(
        l.h.tmux(
            "host-c",
            &[
                "display-message",
                "-p",
                "-t",
                &real,
                "#{pane_dead}|#{pane_current_command}|#{@daneel_moving}"
            ]
        ),
        "0|claude|"
    );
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
    // a person's pane (a shell, here a sleep), there before the service's first look
    let shell = window(&l, "sleep 600");
    let target = window(&l, &screen(&l, ""));
    set(
        &l,
        &target,
        "@claude_session",
        "4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d",
    );
    set(&l, &target, "@claude", "idle");
    set(
        &l,
        &target,
        "@daneel_prompt",
        "4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d p-7",
    );
    set(
        &l,
        &target,
        "@daneel_stop",
        "1 1798560000 4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d p-7 claude-opus-5-6 low acceptEdits 0 0 1000000",
    );
    let project = l.h.path(".claude/projects/-work");
    std::fs::create_dir_all(&project).expect("project");
    let transcript = project.join("4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d.jsonl");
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
    // given as the bar's menu gives it: a job of the terminal server (the test itself is nobody: no pane, no terminal)
    give_lead(&l, &server, &lead);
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
    // and the whole command that would bring the conversation back by hand, before anyone says yes: its folder (Claude's, as tmux reads
    // it), the sync program and what the stop file would hold
    let folder = l.h.tmux(
        "host-c",
        &[
            "display-message",
            "-p",
            "-t",
            &format!("%{t}"),
            "#{pane_current_path}",
        ],
    );
    let by_hand = v
        .get("data")
        .and_then(|d| d.get("resume"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    assert!(
        !folder.is_empty()
            && by_hand.starts_with(&format!("cd {folder} && "))
            && by_hand.contains(" wrap-strict --resume ")
            && by_hand.ends_with(" --model claude-opus-5-6 --effort low"),
        "{folder} {v}"
    );
    // the checks before the TERM are the dry run's too: the lease, the works, the shell, the words
    let names: Vec<&str> = v
        .get("data")
        .and_then(|d| d.get("checks"))
        .and_then(Value::as_array)
        .map(|c| {
            c.iter()
                .filter_map(|c| c.get("name").and_then(Value::as_str))
                .collect()
        })
        .unwrap_or_default();
    for want in ["lease", "works", "person", "beside", "again"] {
        assert!(names.contains(&want), "{want}: {v}");
    }
    // a pane whose Claude still runs a command: the dry run refuses it, as the restart would before its TERM (it once said "would restart")
    let working = window(&l, &screen_working(&l));
    for (k, val) in [
        ("@claude_session", "4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d"),
        ("@claude", "idle"),
        ("@daneel_prompt", "4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d p-7"),
        (
            "@daneel_stop",
            "1 1798560000 4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d p-7 claude-opus-5-6 low acceptEdits 0 0 1000000",
        ),
    ] {
        set(&l, &working, k, val);
    }
    let (rc, v, _) = daneel_lab::until(
        "the poll shows the working pane with its options",
        Duration::from_secs(10),
        Duration::from_millis(100),
        || {
            // before a poll shows it (no_pane), or one showed it before its options were set (`changed`): asked again
            let r = restart_from(&l, &lead, &["host-c", &number(&working)]);
            if refused(&r.1).is_some() {
                Ok(r)
            } else {
                Err(r.1.to_string())
            }
        },
    );
    assert_eq!((rc, refused(&v)), (Some(7), Some("works")), "{v}");
    assert!(v.to_string().contains("1 still run"), "{v}");
    l.h.tmux("host-c", &["kill-pane", "-t", &working]);
    // a shell that runs its Claude and, beside it, a job of its own (a person's `sleep 600 &`, a prompt's helper): refused before anything
    // is ended, the job named; after the TERM it would keep the shell from being given the resume (the coordinator's note of 30 Dec 02:45)
    let job = window(
        &l,
        &format!(
            "exec /bin/sh -i -c {}",
            // a command after the Claude, as a tab's `claude; exec zsh -l`: a -c's last command is exec'd by dash and busybox, and the
            // job would be the Claude's own child then
            q(&format!(
                "sleep 600 & {}; exec /bin/sh",
                screen(&l, "").trim_start_matches("exec ")
            ))
        ),
    );
    for (k, val) in [
        ("@claude_session", "4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d"),
        ("@claude", "idle"),
        ("@daneel_prompt", "4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d p-7"),
        (
            "@daneel_stop",
            "1 1798560000 4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d p-7 claude-opus-5-6 low acceptEdits 0 0 1000000",
        ),
    ] {
        set(&l, &job, k, val);
    }
    let (rc, v, _) = daneel_lab::until(
        "the poll shows the pane with a job beside its Claude",
        Duration::from_secs(10),
        Duration::from_millis(100),
        || {
            let r = restart_from(&l, &lead, &["host-c", &number(&job)]);
            if refused(&r.1).is_some() {
                Ok(r)
            } else {
                Err(r.1.to_string())
            }
        },
    );
    assert_eq!((rc, refused(&v)), (Some(7), Some("beside")), "{v}");
    assert!(v.to_string().contains("(sleep)"), "{v}");
    l.h.tmux("host-c", &["kill-pane", "-t", &job]);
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
        ("@claude_session", "4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d"),
        ("@claude", "idle"),
        ("@daneel_prompt", "4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d p-7"),
    ] {
        set(&l, &crashed, k, v);
    }
    set(
        &l,
        &crashed,
        "@daneel_stop",
        "1 1798560000 4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d p-7 claude-opus-5-6 low acceptEdits 0 0 1000000",
    );
    let (rc, v, _) = daneel_lab::until(
        "the poll shows the crashed pane with its options",
        Duration::from_secs(10),
        Duration::from_millis(100),
        || {
            let r = restart_from(&l, &lead, &["host-c", &number(&crashed)]);
            if refused(&r.1).is_some() {
                Ok(r)
            } else {
                Err(r.1.to_string())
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
    std::fs::write(
        &stopf,
        "1 host-c 2 4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d end\n",
    )
    .expect("stop");
    // a program in no pane, with no terminal and no job of the server (left by its parents) cannot be told from an agent's orphan:
    // refused; the bar's menu (a job of the server) is a person
    let (rc, text) = l.daneel_as(By::Gone(None), &["--json", "restart", "clear"]);
    assert_eq!(rc, 7, "{text}");
    assert!(stopf.exists());
    let (rc, text) = l.daneel_as(By::Menu(None), &["--json", "restart", "clear"]);
    assert_eq!(rc, 0, "{text}");
    assert!(!stopf.exists());
    // typed in a pane (the re-audit's LOW 7): the lead's, an agent's (its conversation on it), as it is or with $TMUX dropped, refused; a
    // person's pane taken, with $TMUX dropped too (the walk up the caller's processes finds that pane: a rule that refused every caller who
    // names no pane would be red there)
    std::fs::write(
        &stopf,
        "1 host-c 2 4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d end\n",
    )
    .expect("stop");
    let own = r#"TMUX="$TMUX" TMUX_PANE="$TMUX_PANE""#;
    for env in [own, "TMUX= TMUX_PANE="] {
        let (rc, text) = l.daneel_as(By::Pane(&lead, env, false), &["--json", "restart", "clear"]);
        assert_eq!(rc, 7, "{env}: {text}");
        assert!(stopf.exists(), "{env}");
    }
    for env in [own, "TMUX= TMUX_PANE="] {
        std::fs::write(
            &stopf,
            "1 host-c 2 4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d end\n",
        )
        .expect("stop");
        let (rc, text) = l.daneel_as(
            By::Pane(&shell, env, false),
            &["--json", "restart", "clear"],
        );
        assert_eq!(rc, 0, "{env}: {text}");
        assert!(!stopf.exists(), "{env}");
    }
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
    set(
        &l,
        &target,
        "@daneel_prompt",
        "4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d p-8",
    );
    let (rc, v, _) = restart_from(&l, &lead, &["host-c", &t]);
    assert_eq!((rc, refused(&v)), (Some(7), Some("crons")), "{v}");
    // and the sub-agents' files count too
    std::fs::write(&transcript, lines.join("\n") + "\n").expect("transcript");
    let sub = project.join("4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d/subagents");
    std::fs::create_dir_all(&sub).expect("subagents");
    std::fs::write(
        sub.join("agent-a1.jsonl"),
        cron.replace(r#""isSidechain":false"#, r#""isSidechain":true"#) + "\n",
    )
    .expect("agent");
    let (rc, v, _) = restart_from(&l, &lead, &["host-c", &t]);
    assert_eq!((rc, refused(&v)), (Some(7), Some("crons")), "{v}");
    std::fs::remove_file(sub.join("agent-a1.jsonl")).expect("unagent");
    set(
        &l,
        &target,
        "@daneel_prompt",
        "4f0b2d6a-1c3e-4a5b-8d7c-9e0f1a2b3c4d p-7",
    );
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

const SID: &str = "5a1c3e7b-2d4f-4a6b-9c8d-0e1f2a3b4c5d";
const SID2: &str = "6b2d4f8c-3e5a-4b7c-8d9e-1f2a3b4c5d6e";
const SID3: &str = "7c3e5a9d-4f6b-4c8d-9e0f-2a3b4c5d6e7f";
const SID4: &str = "8d4f6b0e-5a7c-4d9e-8f1a-3b4c5d6e7f80";
const SID5: &str = "9e5a7c1f-6b8d-4e0f-9a2b-4c5d6e7f8091";
const SID6: &str = "af6b8d2a-7c9e-4f1a-8b3c-5d6e7f8091a2";
const SID7: &str = "b07c9e3b-8d0f-4a2b-9c4d-6e7f8091a2b3";

/// The restart itself, from the lead's pane: the stand-in Claude ended by its one TERM (its trap marks the lease released, as SessionEnd's
/// push would), the same pane respawned through the login shell with the strict wrap's `--resume ID --model M --effort E`, the
/// conversation back there; the mark and remain-on-exit given back, no stop file. One that does not end on its TERM is left as it is: no
/// second TERM, the stop file written, and every restart refused until a person takes it away. An end whose answer is lost holds its pane
/// (remain-on-exit kept on, the pane's own beside it).
#[test]
fn a_restart_ends_the_claude_and_resumes_the_same_conversation_in_its_pane() {
    let Some(l) = Lab::with("restartgo", r#"{"interval_ms":500}"#, &["host-c"], |h| {
        // past the lab's own check of its tools (a missing tmux is then a failure, never a skip)
        let tmux = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
            .map(|d| d.join("tmux"))
            .find(|p| p.is_file())
            .expect("tmux on PATH");
        let stub = h.path("sync");
        daneel_lab::write_program(
            &stub,
            &format!(
                "#!/bin/sh\ncase $1 in\nlease) if [ -e '{rel}' ]; then echo 'released LAB 0 1200 yes'; else echo 'held LAB 2 1200 yes'; fi ;;\n\
                 wrap-strict) [ \"$2\" = --resume ] || exit 2\n  rm -f '{rel}'\n  echo \"$*\" >'{args}'\n  \
                 [ ! -e '{other}' ] || printf '%s\\n' '{{\"type\":\"permission-mode\",\"permissionMode\":\"plan\"}}' >>'{proj}/'\"$3\".jsonl\n  \
                 '{tmux}' -S '{sock}' set-option -p -t \"$TMUX_PANE\" @claude_session \"$3\"\n  \
                 exec {again} x \"$@\" ;;\n*) exit 9 ;;\nesac\n",
                rel = h.path("released").display(),
                args = h.path("args").display(),
                other = h.path("other-mode").display(),
                proj = h.path(".claude/projects/-work").display(),
                tmux = tmux.display(),
                sock = h.path("host-c/tmux").display(),
                again = stand_in(h, true).trim_start_matches("exec "),
            ),
        );
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}},"sync":{{"command":"{}"}},"roles":{{"lead":{{"holders":"one","mark":"L"}}}},"restart":{{"by":"role:lead"}}"#,
            h.path("host-c/tmux").display(),
            stub.display()
        )
    }) else {
        return;
    };
    sync_name(&l);
    let lead = window(&l, "sleep 600");
    set(&l, &lead, "@claude_session", "c-lead");
    let target = window(&l, &stand_in(&l.h, true));
    let stubborn = window(&l, &stand_in(&l.h, false));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_secs();
    let project = l.h.path(".claude/projects/-work");
    std::fs::create_dir_all(&project).expect("project");
    for (pane, sid) in [(&target, SID), (&stubborn, SID2)] {
        set(&l, pane, "@claude_session", sid);
        set(&l, pane, "@claude", "idle");
        set(&l, pane, "@daneel_prompt", &format!("{sid} p-7"));
        set(
            &l,
            pane,
            "@daneel_stop",
            &format!("1 {now} {sid} p-7 claude-opus-5-6 low acceptEdits 0 0 1000000"),
        );
        let lines = [
            r#"{"type":"permission-mode","permissionMode":"acceptEdits"}"#,
            r#"{"type":"assistant","isSidechain":false,"requestedModel":"claude-opus-5-6","effort":"low","message":{"model":"claude-opus-5-6","content":[{"type":"text","text":"SECRETWORD"}]}}"#,
        ];
        std::fs::write(
            project.join(format!("{sid}.jsonl")),
            lines.join("\n") + "\n",
        )
        .expect("transcript");
        set(&l, pane, "remain-on-exit", "off");
    }
    let server =
        l.h.tmux("host-c", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let number = |p: &str| p.trim_start_matches('%').to_owned();
    let service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    // given as the bar's menu gives it: a job of the terminal server (the test itself is nobody: no pane, no terminal)
    give_lead(&l, &server, &lead);
    // the checks pass first (the role confirmed), then the restart itself
    daneel_lab::until(
        "the checks pass",
        Duration::from_secs(20),
        Duration::from_millis(200),
        || {
            let r = restart_from(&l, &lead, &["host-c", &number(&target)]);
            if r.0 == Some(0) {
                Ok(())
            } else {
                Err(r.1.to_string())
            }
        },
    );
    let (rc, v, out) = restart_in_pane(&l, &lead, &["host-c", &number(&target)], "");
    assert_eq!(rc, Some(0), "{v}");
    assert_eq!(
        v.get("data")
            .and_then(|d| d.get("outcome"))
            .and_then(Value::as_str),
        Some("restarted"),
        "{v}"
    );
    // the resumed Claude has written no mode line yet (it writes it with its first prompt): said, and no change
    let step = |v: &Value, name: &str| {
        v.get("data")
            .and_then(|d| d.get("steps"))
            .and_then(Value::as_array)
            .and_then(|s| {
                s.iter()
                    .find(|x| x.get("name").and_then(Value::as_str) == Some(name))
                    .and_then(|x| x.get("said").and_then(Value::as_str))
                    .map(str::to_owned)
            })
    };
    assert!(
        step(&v, "mode_after").is_some_and(|s| s.contains("not yet known")),
        "{v}"
    );
    assert!(!out.contains("SECRETWORD"), "{out}");
    let args = std::fs::read_to_string(l.h.path("args")).expect("the wrap ran");
    assert_eq!(
        args.trim(),
        format!("wrap-strict --resume {SID} --model claude-opus-5-6 --effort low")
    );
    let opt = |p: &str, o: &str| {
        l.h.tmux("host-c", &["show-options", "-pqv", "-t", p, o])
            .trim()
            .to_owned()
    };
    assert_eq!(
        (
            opt(&target, "@daneel_moving").as_str(),
            opt(&target, "remain-on-exit").as_str()
        ),
        ("", "off")
    );
    assert_eq!(opt(&target, "@claude_session"), SID);
    assert_eq!(
        l.h.tmux(
            "host-c",
            &[
                "display-message",
                "-p",
                "-t",
                &target,
                "#{pane_dead}|#{pane_current_command}"
            ]
        ),
        "0|claude"
    );
    assert!(!l.h.path("state/daneel/restart-stopped").exists());
    // again, the same pane: its Claude now runs under the login shell that outlives it (`SHELL -c '"$@"; exec "$0" -l'`)
    std::fs::remove_file(l.h.path("args")).expect("args");
    daneel_lab::until(
        "the restarted pane passes the checks",
        Duration::from_secs(20),
        Duration::from_millis(200),
        || {
            let r = restart_from(&l, &lead, &["host-c", &number(&target)]);
            if r.0 == Some(0) {
                Ok(())
            } else {
                Err(r.1.to_string())
            }
        },
    );
    let (rc, v, _) = restart_in_pane(&l, &lead, &["host-c", &number(&target)], "");
    assert_eq!(rc, Some(0), "{v}");
    assert_eq!(
        v.get("data")
            .and_then(|d| d.get("outcome"))
            .and_then(Value::as_str),
        Some("restarted"),
        "{v}"
    );
    let args = std::fs::read_to_string(l.h.path("args")).expect("the wrap ran again");
    assert_eq!(
        args.trim(),
        format!("wrap-strict --resume {SID} --model claude-opus-5-6 --effort low")
    );
    assert_eq!(
        l.h.tmux(
            "host-c",
            &[
                "display-message",
                "-p",
                "-t",
                &target,
                "#{pane_dead}|#{pane_current_command}"
            ]
        ),
        "0|claude"
    );
    // one that ignores its TERM: left running, no second TERM, the stop file, and the next restart refused by it
    let (rc, v, _) = restart_in_pane(&l, &lead, &["host-c", &number(&stubborn)], "");
    assert_eq!(rc, Some(3), "{v}");
    assert_eq!(
        v.get("data")
            .and_then(|d| d.get("outcome"))
            .and_then(Value::as_str),
        Some("stopped"),
        "{v}"
    );
    assert_eq!(
        l.h.tmux(
            "host-c",
            &["display-message", "-p", "-t", &stubborn, "#{pane_dead}"]
        ),
        "0"
    );
    // end-agent took its mark away and holds the pane (remain-on-exit kept on, its own beside it): a Claude that ends later keeps its pane
    // and text (audit of the hold, M1)
    assert_eq!(
        (
            opt(&stubborn, "@daneel_moving").as_str(),
            opt(&stubborn, "remain-on-exit").as_str(),
            opt(&stubborn, "@daneel_hold_exit").as_str()
        ),
        ("", "on", "off")
    );
    assert_eq!(
        std::fs::read_to_string(l.h.path("terms"))
            .unwrap_or_default()
            .lines()
            .count(),
        1
    );
    let stopped =
        std::fs::read_to_string(l.h.path("state/daneel/restart-stopped")).expect("the stop file");
    assert!(
        stopped.contains(SID2) && stopped.trim_end().ends_with(" end"),
        "{stopped}"
    );
    let (rc, v, _) = restart_from(&l, &lead, &["host-c", &number(&target)]);
    assert_eq!((rc, refused(&v)), (Some(7), Some("stopped")), "{v}");
    // the stop file is a person's to take away: the lead's pane (an agent's, here), with its $TMUX and $TMUX_PANE dropped, is refused by
    // the kernel's word for who asks; from outside tmux it goes
    let (rc, v, _) = in_pane(&l, &lead, "TMUX= TMUX_PANE=", &["clear"], "");
    assert_eq!((rc, code(&v)), (Some(7), Some("refused")), "{v}");
    let (rc, v, _) = in_pane(
        &l,
        &lead,
        r#"TMUX="$TMUX" TMUX_PANE="$TMUX_PANE""#,
        &["clear"],
        "",
    );
    assert_eq!((rc, code(&v)), (Some(7), Some("refused")), "{v}");
    assert!(l.h.path("state/daneel/restart-stopped").exists());
    let (rc, text) = l.daneel_as(By::Menu(None), &["--json", "restart", "clear"]);
    assert_eq!(rc, 0, "{text}");
    assert!(!l.h.path("state/daneel/restart-stopped").exists());
    let mode = std::fs::metadata(l.h.path("state/daneel")).map(|m| m.is_dir());
    assert_eq!(mode.ok(), Some(true));
    // a tab's shell that outlives its Claude and starts a child as it draws its prompt (starship, atuin: a child of `zsh -l` on a person's
    // machine): the respawn asks again while the child runs, the mark kept between its asks, and restarts once the shell is idle
    // 3 s: past the first ask on a slow round too, inside the asks' 5 s (the audit of e1d6a26c, L9)
    let short = window(&l, &under_shell(&l.h, 3));
    ready_pane(&l, &short, SID4, now);
    daneel_lab::until(
        "the short-child pane passes the checks",
        Duration::from_secs(20),
        Duration::from_millis(200),
        || {
            let r = restart_from(&l, &lead, &["host-c", &number(&short)]);
            if r.0 == Some(0) {
                Ok(())
            } else {
                Err(r.1.to_string())
            }
        },
    );
    let (rc, v, _) = restart_in_pane(&l, &lead, &["host-c", &number(&short)], "");
    assert_eq!(rc, Some(0), "{v}");
    assert_eq!(
        v.get("data")
            .and_then(|d| d.get("outcome"))
            .and_then(Value::as_str),
        Some("restarted"),
        "{v}"
    );
    assert_eq!(
        (
            opt(&short, "@daneel_moving").as_str(),
            opt(&short, "remain-on-exit").as_str()
        ),
        ("", "off")
    );
    // one whose child stays: refused after the last ask, the mark and remain-on-exit given back; the answer and doctor give the resume
    let long = window(&l, &under_shell(&l.h, 600));
    ready_pane(&l, &long, SID5, now);
    daneel_lab::until(
        "the long-child pane passes the checks",
        Duration::from_secs(20),
        Duration::from_millis(200),
        || {
            let r = restart_from(&l, &lead, &["host-c", &number(&long)]);
            if r.0 == Some(0) {
                Ok(())
            } else {
                Err(r.1.to_string())
            }
        },
    );
    let (rc, v, _) = restart_in_pane(&l, &lead, &["host-c", &number(&long)], "");
    assert_eq!(rc, Some(3), "{v}");
    let said = v.to_string();
    assert!(
        said.contains("respawn")
            && said.contains("running")
            && said.contains(&format!(
                "wrap-strict --resume {SID5} --model claude-opus-5-6 --effort low"
            )),
        "{v}"
    );
    assert_eq!(
        (
            opt(&long, "@daneel_moving").as_str(),
            opt(&long, "remain-on-exit").as_str()
        ),
        ("", "off")
    );
    let o = l.daneel(&["doctor"]).output().expect("spawn");
    let text = String::from_utf8_lossy(&o.stdout);
    let line = text
        .lines()
        .find(|t| t.starts_with("warn  restart: "))
        .unwrap_or_else(|| panic!("no restart line:\n{text}"));
    assert!(
        line.contains(&format!("pane {long} of host-c"))
            && line.contains("respawn")
            && line.contains(&format!("--resume {SID5}")),
        "{line}"
    );
    let (rc, text) = l.daneel_as(By::Menu(None), &["--json", "restart", "clear"]);
    assert_eq!(rc, 0, "{text}");
    // its TERM left the lease released, and no wrap took it since: the next one must wait for its own
    std::fs::remove_file(l.h.path("released")).expect("released");
    // an end whose answer is lost (here the agent's call that marks the pane outlives its limit: tmux may still take it, and whether its TERM
    // went is not known to the restart): the mark goes, remain-on-exit stays on with the pane's own beside it (the hold: a Claude that ends
    // later keeps its pane), and the answer says the resume only for where Claude does not run already
    let lost = window(&l, &stand_in_with(&l.h, "idle-d", "exit 0"));
    ready_pane(&l, &lost, SID6, now);
    daneel_lab::until(
        "the lost-answer pane passes the checks",
        Duration::from_secs(20),
        Duration::from_millis(200),
        || {
            let r = restart_from(&l, &lead, &["host-c", &number(&lost)]);
            if r.0 == Some(0) {
                Ok(())
            } else {
                Err(r.1.to_string())
            }
        },
    );
    let stalled = Stalled::new(&l);
    let (rc, v, _) = restart_in_pane(&l, &lead, &["host-c", &number(&lost)], "");
    drop(stalled);
    assert_eq!(rc, Some(3), "{v}");
    let said = v.to_string();
    assert!(
        said.contains("stopped at term")
            && said.contains("if Claude does not run there already")
            && said.contains("respawn-pane")
            && said.contains("cd ")
            && said.contains(&format!("--resume {SID6}")),
        "{v}"
    );
    assert_eq!(
        (
            opt(&lost, "@daneel_moving").as_str(),
            opt(&lost, "remain-on-exit").as_str(),
            opt(&lost, "@daneel_hold_exit").as_str()
        ),
        ("", "on", "off")
    );
    assert_eq!(
        l.h.tmux(
            "host-c",
            &[
                "display-message",
                "-p",
                "-t",
                &lost,
                "#{pane_dead}|#{pane_current_command}"
            ]
        ),
        "0|claude"
    );
    let (rc, text) = l.daneel_as(By::Menu(None), &["--json", "restart", "clear"]);
    assert_eq!(rc, 0, "{text}");
    // the resumed Claude says another permission mode: restarted, but changed, the stop file's last step compare
    let other = window(&l, &stand_in(&l.h, true));
    ready_pane(&l, &other, SID7, now);
    daneel_lab::until(
        "the other-mode pane passes the checks",
        Duration::from_secs(20),
        Duration::from_millis(200),
        || {
            let r = restart_from(&l, &lead, &["host-c", &number(&other)]);
            if r.0 == Some(0) {
                Ok(())
            } else {
                Err(r.1.to_string())
            }
        },
    );
    std::fs::write(l.h.path("other-mode"), "").expect("other mode");
    let (rc, v, _) = restart_in_pane(&l, &lead, &["host-c", &number(&other)], "");
    std::fs::remove_file(l.h.path("other-mode")).expect("other mode");
    assert_eq!(
        (
            rc,
            v.get("data")
                .and_then(|d| d.get("outcome"))
                .and_then(Value::as_str)
        ),
        (Some(3), Some("restarted_but")),
        "{v}"
    );
    assert!(v.to_string().contains("another one"), "{v}");
    let stopped =
        std::fs::read_to_string(l.h.path("state/daneel/restart-stopped")).expect("the stop file");
    assert!(stopped.trim_end().ends_with(" compare"), "{stopped}");
    let (rc, text) = l.daneel_as(By::Menu(None), &["--json", "restart", "clear"]);
    assert_eq!(rc, 0, "{text}");
    // a service that ends between the TERM and the respawn (a deploy, a reload, a crash: here killed while it waits for the release): the
    // stop file, with the resume, was written before the TERM; doctor and the next service's start name the pane, and no restart runs over it
    let cut = window(&l, &stand_in_holding(&l.h));
    set(&l, &cut, "@claude_session", SID3);
    set(&l, &cut, "@claude", "idle");
    set(&l, &cut, "@daneel_prompt", &format!("{SID3} p-7"));
    set(
        &l,
        &cut,
        "@daneel_stop",
        &format!("1 {now} {SID3} p-7 claude-opus-5-6 low acceptEdits 0 0 1000000"),
    );
    set(&l, &cut, "remain-on-exit", "off");
    std::fs::write(
        project.join(format!("{SID3}.jsonl")),
        r#"{"type":"permission-mode","permissionMode":"acceptEdits"}
{"type":"assistant","isSidechain":false,"requestedModel":"claude-opus-5-6","effort":"low","message":{"model":"claude-opus-5-6","content":[{"type":"text","text":"SECRETWORD"}]}}
"#,
    )
    .expect("transcript");
    daneel_lab::until(
        "the cut pane passes the checks",
        Duration::from_secs(20),
        Duration::from_millis(200),
        || {
            let r = restart_from(&l, &lead, &["host-c", &number(&cut)]);
            if r.0 == Some(0) {
                Ok(())
            } else {
                Err(r.1.to_string())
            }
        },
    );
    in_pane(
        &l,
        &lead,
        r#"TMUX="$TMUX" TMUX_PANE="$TMUX_PANE""#,
        &["host-c", &number(&cut)],
        NO_WAIT,
    );
    daneel_lab::until(
        "the cut pane's Claude ends on its TERM",
        Duration::from_secs(30),
        Duration::from_millis(50),
        || {
            let d = l.h.tmux(
                "host-c",
                &["display-message", "-p", "-t", &cut, "#{pane_dead}"],
            );
            if d == "1" { Ok(()) } else { Err(d) }
        },
    );
    drop(service);
    let stopped =
        std::fs::read_to_string(l.h.path("state/daneel/restart-stopped")).expect("the stop file");
    let last = stopped.lines().last().unwrap_or_default();
    assert!(
        last.contains(&format!(" host-c {} {SID3} going ", number(&cut)))
            && last.ends_with(&format!(
                "wrap-strict --resume {SID3} --model claude-opus-5-6 --effort low"
            )),
        "{stopped}"
    );
    assert_ne!(opt(&cut, "@daneel_moving"), "");
    let o = l.daneel(&["doctor"]).output().expect("spawn");
    let text = String::from_utf8_lossy(&o.stdout);
    let line = text
        .lines()
        .find(|t| t.starts_with("warn  restart: "))
        .unwrap_or_else(|| panic!("no restart line:\n{text}"));
    assert!(
        line.contains(&format!("pane {cut} of host-c"))
            && line.contains(&format!("--resume {SID3}"))
            && !line.contains("SECRETWORD"),
        "{line}"
    );
    let _again = l.service();
    daneel_lab::until(
        "the next service names the restart that was cut off",
        Duration::from_secs(20),
        Duration::from_millis(100),
        || {
            let log = std::fs::read_to_string(l.h.path("service.log")).unwrap_or_default();
            if log.contains("restart.left") {
                Ok(())
            } else {
                Err(log)
            }
        },
    );
    let log = std::fs::read_to_string(l.h.path("service.log")).expect("log");
    assert!(!log.contains(SID3), "{log}");
    l.wait("every host again", |v| served(v) && ok(v, "host-c"));
    // the new service confirms the lead's role again at its first polls
    let (rc, v, _) = daneel_lab::until(
        "the new service confirms the lead",
        Duration::from_secs(20),
        Duration::from_millis(200),
        || {
            let r = restart_from(&l, &lead, &["host-c", &number(&target)]);
            if code(&r.1) == Some("not_restarter") {
                Err(r.1.to_string())
            } else {
                Ok(r)
            }
        },
    );
    assert_eq!((rc, refused(&v)), (Some(7), Some("stopped")), "{v}");
}

/// The stand-in Claude (the lab's fake agent: bash under the name claude, as tmux and ps name it) at a free prompt; `ends`: its TERM ends
/// it and leaves the lease released (as SessionEnd's push and release would), else it counts the TERM in `terms` and goes on.
fn stand_in(h: &daneel_lab::Hosts, ends: bool) -> String {
    let on_term = if ends {
        format!("touch {}; exit 0", q(&h.path("released").to_string_lossy()))
    } else {
        format!("echo term >>{}", q(&h.path("terms").to_string_lossy()))
    };
    stand_in_with(h, if ends { "idle-a" } else { "idle-b" }, &on_term)
}

/// The stand-in Claude run by a shell that stays after it ends (job control on, as a tab's `zsh -l -i -c 'claude; exec zsh -l'`), and a
/// child of that shell that lives `secs` once the Claude has ended (a prompt's helpers).
fn under_shell(h: &daneel_lab::Hosts, secs: u32) -> String {
    let script = format!(
        "{}; sleep {secs} & exec /bin/sh",
        stand_in(h, true).trim_start_matches("exec ")
    );
    format!("exec /bin/sh -i -c {}", q(&script))
}

/// A pane of the go test made ready for a restart: its conversation, idle, its turn's record and transcript, remain-on-exit off.
fn ready_pane(l: &Lab, pane: &str, sid: &str, now: u64) {
    set(l, pane, "@claude_session", sid);
    set(l, pane, "@claude", "idle");
    set(l, pane, "@daneel_prompt", &format!("{sid} p-7"));
    set(
        l,
        pane,
        "@daneel_stop",
        &format!("1 {now} {sid} p-7 claude-opus-5-6 low acceptEdits 0 0 1000000"),
    );
    set(l, pane, "remain-on-exit", "off");
    std::fs::write(
        l.h.path(".claude/projects/-work").join(format!("{sid}.jsonl")),
        r#"{"type":"permission-mode","permissionMode":"acceptEdits"}
{"type":"assistant","isSidechain":false,"requestedModel":"claude-opus-5-6","effort":"low","message":{"model":"claude-opus-5-6","content":[{"type":"text","text":"SECRETWORD"}]}}
"#,
    )
    .expect("transcript");
}

/// The lead's role given as the bar's menu gives it, and waited for on its pane: the CLI's own wait for the answer is 4 × the peer timeout
/// (2 s) and past it the CLI says the role may still be set (exit 124), which a busy builder met at the service's start (round 19 of 20 on 30
/// Dec): what the tests need is the role on the pane, not the answer within 2 s.
fn give_lead(l: &Lab, server: &str, lead: &str) {
    let (rc, text) = l.daneel_as(
        By::Menu(None),
        &[
            "--json",
            "role",
            "host-c",
            server,
            lead.trim_start_matches('%'),
            "lead",
            "on",
        ],
    );
    assert!(
        rc == 0 || (rc == 124 && text.contains("\"code\":\"timeout\"")),
        "{rc} {text}"
    );
    daneel_lab::until(
        "the lead's pane shows its role",
        Duration::from_secs(20),
        Duration::from_millis(50),
        || {
            let v = l.h.tmux(
                "host-c",
                &["display-message", "-p", "-t", lead, "#{@daneel_roles}"],
            );
            if v.contains("+lead") { Ok(()) } else { Err(v) }
        },
    );
}

/// The guard's tmux (the service's) made to hang after the end's mark, its one call that sets remain-on-exit on, for as long as the `Stalled` guard lives: the
/// agent's limit kills it, so end-agent answers an error with the mark on, as an answer lost on its way would leave it.
fn stall_the_mark(l: &Lab) {
    let (guard, real) = (l.h.path("guard/tmux"), l.h.path("guard/tmux-real"));
    daneel_lab::copy_program(&guard, &real);
    // written aside and renamed over the guard: no moment without a tmux there
    let next = l.h.path("guard/tmux-next");
    daneel_lab::write_program(
        &next,
        &format!(
            "#!/bin/sh\ncase \"$*\" in *'remain-on-exit on'*) '{r}' \"$@\"; exec sleep 30 ;; esac\nexec '{r}' \"$@\"\n",
            r = real.display()
        ),
    );
    std::fs::rename(&next, &guard).expect("rename");
}

/// The stall for as long as it lives: a failing call between does not leave it on the rest of the test.
struct Stalled<'a>(&'a Lab);

impl<'a> Stalled<'a> {
    fn new(l: &'a Lab) -> Self {
        stall_the_mark(l);
        Stalled(l)
    }
}

impl Drop for Stalled<'_> {
    fn drop(&mut self) {
        let back = std::fs::rename(
            self.0.h.path("guard/tmux-real"),
            self.0.h.path("guard/tmux"),
        );
        if !std::thread::panicking() {
            back.expect("unstall");
        }
    }
}

/// The stand-in whose TERM ends it with its lease still held (its last turns not pushed: the restart waits for the release).
fn stand_in_holding(h: &daneel_lab::Hosts) -> String {
    stand_in_with(h, "idle-c", "exit 0")
}

fn stand_in_with(h: &daneel_lab::Hosts, fifo: &str, on_term: &str) -> String {
    let fifo = h.path(fifo);
    daneel_lab::as_agent_in(
        &h.path("bin"),
        &format!(
            "printf '%s\\n' '● Reply 2.' '❯{nb}' '  ? for shortcuts'; trap {t} TERM; [ -p {f} ] || mkfifo {f}; exec 9<>{f}; while :; do read -r _ <&9; done",
            nb = '\u{a0}',
            t = q(on_term),
            f = q(&fifo.to_string_lossy()),
        ),
    )
}

/// restart.by may name a conversation id, as asks.reviewer does: only the pane that carries it passes the restarter's rule, another pane is
/// refused (`other`), and a second pane that carries it too stops it (`twice`).
#[test]
fn restart_by_a_conversation_id_is_the_reviewers_rule() {
    let Some(l) = Lab::with("restartid", r#"{"interval_ms":500}"#, &["host-c"], |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}},"restart":{{"by":"c-lead-1"}}"#,
            h.path("host-c/tmux").display()
        )
    }) else {
        return;
    };
    let lead = window(&l, "sleep 600");
    set(&l, &lead, "@claude_session", "c-lead-1");
    let other = window(&l, "sleep 600");
    set(&l, &other, "@claude_session", "c-other");
    let target = window(&l, &screen(&l, ""));
    set(&l, &target, "@claude_session", SID);
    set(&l, &target, "@claude", "idle");
    let _service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    let t = target.trim_start_matches('%').to_owned();
    let gate = |from: &str| restart_from(&l, from, &["host-c", &t]).1;
    // the lead's pane passes the restarter's rule (what refuses after it is a check's)
    let v = daneel_lab::until(
        "the poll shows the lead's conversation",
        Duration::from_secs(15),
        Duration::from_millis(200),
        || {
            let v = gate(&lead);
            if code(&v) == Some("not_restarter") {
                Err(v.to_string())
            } else {
                Ok(v)
            }
        },
    );
    assert_ne!(code(&v), Some("not_restarter"), "{v}");
    // and got to the checks: refused by one of them (its lab has no sync program), not by the asking
    assert!(refused(&v).is_some(), "{v}");
    // another pane: not that conversation's
    let v = gate(&other);
    assert_eq!(code(&v), Some("not_restarter"), "{v}");
    assert!(
        v.to_string().contains("not the pane restart.by names"),
        "{v}"
    );
    // a second pane carrying the id: refused while it is there
    set(&l, &other, "@claude_session", "c-lead-1");
    let v = daneel_lab::until(
        "the poll shows the copy",
        Duration::from_secs(15),
        Duration::from_millis(200),
        || {
            let v = gate(&lead);
            if v.to_string().contains("carries the conversation") {
                Ok(v)
            } else {
                Err(v.to_string())
            }
        },
    );
    assert_eq!(code(&v), Some("not_restarter"), "{v}");
    let refused = l.h.refused();
    assert!(refused.is_none(), "{refused:?}");
}
