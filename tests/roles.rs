//! Roles on a session: `daneel role` gives a role of `roles.<name>` to the conversation of a pane of this machine, or takes it, from a person
//! only (a shell's pane, or none: the menu), never from an agent's pane; the service keeps it by conversation in its state folder and puts
//! it on the pane as `@daneel_roles` (names, on or off, stamps: never a text); a role of one holder ends the older holder; a restart of the
//! service puts it back on a pane that lost it.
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

/// A lab whose own machine is host-c (its tmux the lab's), with two roles.
fn lab(name: &str) -> Option<Lab> {
    Lab::with(name, r#"{"interval_ms":500}"#, &["host-c"], |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}},"roles":{{"lead":{{"holders":"one","mark":"L"}},"held":{{"hold":true}}}}"#,
            h.path("host-c/tmux").display()
        )
    })
}

/// A window of host-c running `sleep 600`, its pane carrying `conversation` (none: the person's shell); its pane id.
fn pane(l: &Lab, conversation: Option<&str>) -> String {
    let p = l.h.tmux(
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
    if let Some(c) = conversation {
        l.h.tmux(
            "host-c",
            &["set-option", "-p", "-t", &p, "@claude_session", c],
        );
    }
    p
}

/// `daneel --json ARGS` with the environment of `pane` of host-c (none: outside tmux, as the menu's run-shell is): exit code and envelope.
fn role_from(l: &Lab, pane: Option<&str>, args: &[&str]) -> (Option<i32>, Value) {
    let mut c = l.daneel(&[&["--json", "role"], args].concat());
    if let Some(p) = pane {
        let pid = l.h.tmux("host-c", &["display-message", "-p", "#{pid}"]);
        c.env(
            "TMUX",
            format!("{},{pid},0", l.h.path("host-c/tmux").display()),
        )
        .env("TMUX_PANE", p);
    }
    let o = c.output().expect("spawn");
    let text = String::from_utf8_lossy(&o.stdout);
    let v = parse(text.trim_end()).unwrap_or_else(|e| panic!("{e:?}: {text:?} {o:?}"));
    (o.status.code(), v)
}

fn args(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

/// The pane's `@daneel_roles`, empty when unset.
fn shown(l: &Lab, pane: &str) -> String {
    l.h.tmux(
        "host-c",
        &["display-message", "-p", "-t", pane, "#{@daneel_roles}"],
    )
}

/// Until the pane's `@daneel_roles` is `want` once its stamps are taken out (`c:ID%+lead%-held`).
#[track_caller]
fn wait_shown(l: &Lab, pane: &str, want: &str) {
    daneel_lab::until(
        &format!("{pane} shows {want}"),
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let v = shown(l, pane);
            let bare: String = v.chars().filter(|c| !c.is_ascii_digit()).collect();
            // the conversation's id may hold digits: compared with them
            let (conv, rest) = v.split_once('%').unwrap_or((&v, ""));
            let want_conv = want.split_once('%').map_or(want, |(c, _)| c);
            let bare_rest: String = rest.chars().filter(|c| !c.is_ascii_digit()).collect();
            let want_rest = want.split_once('%').map_or("", |(_, r)| r);
            if conv == want_conv && bare_rest == want_rest {
                Ok(())
            } else {
                Err(format!("{v:?} ({bare:?})"))
            }
        },
    );
}

/// The holders of `role` as `daneel role --json` lists them: conversation and pane.
fn holders(l: &Lab, role: &str) -> Vec<(String, Value)> {
    let (rc, v) = role_from(l, None, &[]);
    assert_eq!(rc, Some(0), "{v}");
    let roles = v
        .get("data")
        .and_then(|d| d.get("roles"))
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("{v}"));
    let r = roles
        .iter()
        .find(|r| r.get("role").and_then(Value::as_str) == Some(role))
        .unwrap_or_else(|| panic!("no {role}: {v}"));
    r.get("held_by")
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("{v}"))
        .iter()
        .map(|h| {
            (
                h.get("conversation")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                h.get("pane").cloned().unwrap_or(Value::Null),
            )
        })
        .collect()
}

/// From an agent's pane every change is refused (exit 7) and nothing reaches a pane; from a shell's pane, or none, the role goes on: the
/// pane shows the role's name and on, never a text; a role of one holder given to another conversation ends the first (its pane shows the
/// off); `daneel role` lists the holder where its pane is; the service's file keeps them, and a restart of the service puts the value back on
/// a pane that lost it. The tab menu's `daneel role @WINDOW` takes the tab's active pane.
#[test]
fn a_role_goes_on_its_pane_from_a_person_only() {
    let Some(l) = lab("roleset") else {
        return;
    };
    let one = pane(&l, Some("c-role-one"));
    let two = pane(&l, Some("c-role-two"));
    let shell = pane(&l, None);
    let server =
        l.h.tmux("host-c", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let number = |p: &str| p.trim_start_matches('%').to_owned();
    let mut service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    let lead = |p: &str, how: &str| {
        vec![
            "host-c".to_owned(),
            server.clone(),
            number(p),
            "lead".to_owned(),
            how.to_owned(),
        ]
    };
    // the negative first: from the agent's own pane and from another agent's, refused, and nothing shown
    for from in [&one, &two] {
        let (rc, v) = role_from(&l, Some(from), &args(&lead(&one, "on")));
        assert_eq!(rc, Some(7), "{v}");
        assert!(v.to_string().contains("refused"), "{v}");
    }
    assert_eq!(shown(&l, &one), "");
    assert_eq!(holders(&l, "lead"), []);
    // a role the configuration does not have
    let (rc, v) = role_from(
        &l,
        Some(&shell),
        &["host-c", &server, &number(&one), "nobody", "on"],
    );
    assert_eq!(rc, Some(2), "{v}");
    // from the person's shell
    let (rc, v) = role_from(&l, Some(&shell), &args(&lead(&one, "on")));
    assert_eq!(rc, Some(0), "{v}");
    wait_shown(&l, &one, "c:c-role-one%+lead");
    assert_eq!(
        holders(&l, "lead"),
        [(
            "c:c-role-one".to_owned(),
            Value::Int(number(&one).parse().expect("n"))
        )]
    );
    // from no pane (the menu's run-shell): one holder, so the first loses it
    let (rc, v) = role_from(&l, None, &args(&lead(&two, "on")));
    assert_eq!(rc, Some(0), "{v}");
    wait_shown(&l, &two, "c:c-role-two%+lead");
    wait_shown(&l, &one, "c:c-role-one%-lead");
    assert_eq!(
        holders(&l, "lead"),
        [(
            "c:c-role-two".to_owned(),
            Value::Int(number(&two).parse().expect("n"))
        )]
    );
    // the tab menu's form: that tab's active pane
    let window = l.h.tmux(
        "host-c",
        &["display-message", "-p", "-t", &one, "#{window_id}"],
    );
    let (rc, v) = role_from(&l, None, &[&window, "held", "on"]);
    assert_eq!(rc, Some(0), "{v}");
    // held holds (roles.held.hold): `!`, which Daneel's own doors read
    wait_shown(&l, &one, "c:c-role-one%!held%-lead");
    // the file: a line a record, names only
    let text = std::fs::read_to_string(l.h.path("state/daneel/roles")).expect("the roles' file");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "daneel-roles 1", "{text:?}");
    assert_eq!(lines.len(), 4, "{text:?}");
    // a restart of the service: what a pane lost comes back from the file
    drop(service);
    l.h.tmux(
        "host-c",
        &["set-option", "-pu", "-t", &two, "@daneel_roles"],
    );
    assert_eq!(shown(&l, &two), "");
    service = l.service();
    wait_shown(&l, &two, "c:c-role-two%+lead");
    assert_eq!(
        holders(&l, "lead"),
        [(
            "c:c-role-two".to_owned(),
            Value::Int(number(&two).parse().expect("n"))
        )]
    );
    // taken off from the shell: an off, still named on the pane
    let (rc, v) = role_from(&l, Some(&shell), &args(&lead(&two, "off")));
    assert_eq!(rc, Some(0), "{v}");
    wait_shown(&l, &two, "c:c-role-two%-lead");
    assert_eq!(holders(&l, "lead"), []);
    drop(service);
}

/// Another machine's pane's `@daneel_roles`, empty when unset.
fn far_shown(l: &Lab, host: &str) -> String {
    l.h.tmux(
        host,
        &["display-message", "-p", "-t", "main:0", "#{@daneel_roles}"],
    )
}

/// Until `host`'s main:0 shows `want` once its stamps are taken out.
#[track_caller]
fn wait_far(l: &Lab, host: &str, want: &str) {
    daneel_lab::until(
        &format!("{host} shows {want}"),
        Duration::from_secs(20),
        Duration::from_millis(50),
        || {
            let v = far_shown(l, host);
            let (conv, rest) = v.split_once('%').unwrap_or((&v, ""));
            let bare: String = rest.chars().filter(|c| !c.is_ascii_digit()).collect();
            let (want_conv, want_rest) = want.split_once('%').unwrap_or((want, ""));
            if conv == want_conv && bare == want_rest {
                Ok(())
            } else {
                Err(format!("{v:?}"))
            }
        },
    );
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Another machine's pane: a role given to it from here goes onto that pane through its agent (`role`, over the person's own login), at
/// that machine's next poll; a pane of a third machine that still says an older holder (its machine was off when the role moved) loses
/// and is written off; one that says a newer holder (given on another machine) wins here too, and the first pane is written off. The holder
/// is confirmed once every machine was asked after it.
#[test]
fn a_role_goes_onto_another_machines_pane_and_the_newest_holder_wins() {
    let Some(l) = lab("rolefar") else {
        return;
    };
    for (host, conv) in [("host-a", "c-far-a"), ("host-b", "c-far-b")] {
        l.h.tmux(
            host,
            &["set-option", "-p", "-t", "main:0", "@claude_session", conv],
        );
    }
    let a_server =
        l.h.tmux("host-a", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let a_pane = l.h.tmux(
        "host-a",
        &["display-message", "-p", "-t", "main:0", "#{pane_id}"],
    );
    let a_pane = a_pane.trim_start_matches('%').to_owned();
    let service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    let given = now_ms();
    let (rc, v) = role_from(&l, None, &["host-a", &a_server, &a_pane, "lead", "on"]);
    assert_eq!(rc, Some(0), "{v}");
    wait_far(&l, "host-a", "c:c-far-a%+lead");
    assert_eq!(holders(&l, "lead").len(), 1);
    // host-b's pane says an older holder: it loses, and its pane is told so
    let older = format!("c:c-far-b%{}+lead", given - 60_000);
    l.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:0", "@daneel_roles", &older],
    );
    wait_far(&l, "host-b", "c:c-far-b%-lead");
    assert_eq!(holders(&l, "lead")[0].0, "c:c-far-a");
    assert!(far_shown(&l, "host-a").ends_with("+lead"));
    // a newer holder given elsewhere: it wins here, and host-a's pane loses it
    let newer = format!("c:c-far-b%{}+lead", now_ms() + 5_000);
    l.h.tmux(
        "host-b",
        &["set-option", "-p", "-t", "main:0", "@daneel_roles", &newer],
    );
    wait_far(&l, "host-a", "c:c-far-a%-lead");
    assert_eq!(holders(&l, "lead")[0].0, "c:c-far-b");
    // confirmed once every machine was asked after it: within a few polls of its time
    daneel_lab::until(
        "the holder confirmed",
        Duration::from_secs(20),
        Duration::from_millis(100),
        || {
            let (_, v) = role_from(&l, None, &[]);
            let s = v.to_string();
            if s.contains("\"confirmed\":true") {
                Ok(())
            } else {
                Err(s)
            }
        },
    );
    drop(service);
}

static RUNS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// `daneel --json role ARGS` run inside `pane` itself (its process respawned: the pane keeps its id and options), with `tmux_env` for its
/// $TMUX and $TMUX_PANE: an agent there may drop them, or name another pane.
fn role_in_pane(l: &Lab, pane: &str, tmux_env: &str, args: &[&str]) -> (Option<i32>, Value) {
    let q = |a: &str| format!("'{}'", a.replace('\'', "'\\''"));
    let n = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (out, rc) = (
        l.h.path(&format!("role-{n}.out")),
        l.h.path(&format!("role-{n}.rc")),
    );
    let cmd = format!(
        "cd /; env -i {tmux_env} PATH={path} HOME={home} XDG_CONFIG_HOME={home}/c XDG_STATE_HOME={home}/state XDG_RUNTIME_DIR={run} TMUX_TMPDIR={run} CLAUDE_CONFIG_DIR={home}/.claude {bin} --json role {args} >{out} 2>&1; echo $? >{rc}.tmp; mv {rc}.tmp {rc}; exec sleep 600",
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
        "the role in the pane ends",
        Duration::from_secs(20),
        Duration::from_millis(20),
        || {
            std::fs::read_to_string(&rc)
                .map_err(|e| e.to_string())?
                .trim()
                .parse::<i32>()
                .map_err(|e| e.to_string())
        },
    );
    let text = std::fs::read_to_string(&out).expect("the role's output");
    (
        Some(code),
        parse(text.trim_end()).unwrap_or_else(|e| panic!("{e:?}: {text:?}")),
    )
}

/// The person's rule by who asks, not by what it says (the kernel's peer pid and its ancestors): an agent's pane that drops $TMUX and
/// $TMUX_PANE (as if outside tmux), or that names a person's shell pane, is refused, and nothing reaches a pane; from the person's own shell
/// pane, run there, the role goes on.
#[test]
fn a_role_is_refused_to_an_agent_that_drops_or_borrows_its_pane() {
    let Some(l) = lab("roleask") else {
        return;
    };
    let agent = pane(&l, Some("c-role-agent"));
    let shell = pane(&l, None);
    let server =
        l.h.tmux("host-c", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let number = |p: &str| p.trim_start_matches('%').to_owned();
    let _service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    let on = ["host-c", server.as_str(), &number(&agent), "lead", "on"].map(str::to_owned);
    let on: Vec<&str> = on.iter().map(String::as_str).collect();
    let pid = l.h.tmux("host-c", &["display-message", "-p", "#{pid}"]);
    let sock = l.h.path("host-c/tmux");
    for env in [
        "TMUX= TMUX_PANE=".to_owned(),
        format!("TMUX={},{pid},0 TMUX_PANE={shell}", sock.display()),
    ] {
        let (rc, v) = role_in_pane(&l, &agent, &env, &on);
        assert_eq!(rc, Some(7), "{env}: {v}");
        assert!(v.to_string().contains("refused"), "{env}: {v}");
    }
    assert_eq!(shown(&l, &agent), "");
    let (rc, v) = role_in_pane(&l, &shell, r#"TMUX="$TMUX" TMUX_PANE="$TMUX_PANE""#, &on);
    assert_eq!(rc, Some(0), "{v}");
    wait_shown(&l, &agent, "c:c-role-agent%+lead");
}
