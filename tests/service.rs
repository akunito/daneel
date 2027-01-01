//! The polling service against several hosts (L2.5).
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
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use support::*;

#[test]
fn ls_comes_from_the_service_while_it_runs() {
    let Some(l) = Lab::new("svc", r#"{"interval_ms":500}"#) else {
        return;
    };
    assert_eq!(source(&l.ls().1), Some("hosts"), "no service yet");
    let first = l.service();
    l.wait("both hosts", served);
    let before = l.calls("host-a");
    let mut times: Vec<Duration> = (0..10).map(|_| l.ls().0).collect();
    times.sort();
    assert!(times[5] < Duration::from_millis(60), "{times:?}");
    let polls = l.calls("host-a") - before;
    assert!(polls <= 3, "ls asked the hosts itself: {polls} calls");

    // One service at a time.
    let mut again = l.daneel(&["--json", "client", "run"]);
    let mut again = Service(again.stdout(Stdio::piped()).spawn().expect("spawn"));
    let status = daneel_lab::until(
        "the second service to end",
        Duration::from_secs(5),
        Duration::from_millis(10),
        || {
            again
                .0
                .try_wait()
                .expect("wait")
                .ok_or_else(|| "a second service runs".to_owned())
        },
    );
    let out = again.0.stdout.take().expect("stdout");
    let text = std::io::read_to_string(out).expect("read");
    assert!(
        status.code() == Some(1) && text.contains(r#""code":"already_running""#),
        "{text}"
    );

    // Killed, it leaves its socket behind; ls manages without it, and so does the next service.
    drop(first);
    assert!(l.h.runtime().join("daneel/s/client").exists());
    assert_eq!(source(&l.ls().1), Some("hosts"));
    let _second = l.service();
    l.wait("both hosts again", served);
}

/// D2, the mechanics: a change on a host shows within one interval and what a poll takes, and polling keeps to its budget.
#[test]
fn changes_show_within_an_interval() {
    let Some(l) = Lab::new("d2", r#"{"interval_ms":500}"#) else {
        return;
    };
    l.mark_poll_ends();
    let _s = l.service();
    l.wait("both hosts", served);
    let (t, before) = (Instant::now(), l.calls("host-a"));
    // A change is shown by the first poll that starts after it: counted in polls, not milliseconds. Under two heavy runs on one machine the
    // polls themselves slowed and a change showed after 1.79 s (red against 1000 ms, green alone); on the builders with two busy CPUs 415
    // changes took 494 ms median, 522 ms at most, and each was seen by the first poll after it (measured 2026-12-25). So when it shows, at most
    // one poll has both started and ended since the change; a second one may have started, when polls outlast the interval. A service that
    // shows an answer one poll late has two ended. How often it polls is the assertion after the loop.
    for i in 0..20 {
        let (set, want) = [("ask", "blocked"), ("busy", "working"), ("done", "done")][i % 3];
        let mark = l.mark();
        l.set_state("host-a", set);
        l.wait(want, |v| state(v, "host-a") == Some(want));
        let ended = l.polls_ended_since("host-a", mark);
        assert!(ended <= 1, "change {i}: shown after {ended} whole polls");
    }
    let expected = t.elapsed().as_millis() / 500;
    let calls = l.calls("host-a") - before;
    assert!(
        (calls as u128) <= expected + 1,
        "{calls} calls in {:?}",
        t.elapsed()
    );
}

/// D3 with the service: a frozen host delays neither `ls` nor what is seen of the others, is asked less and less often, keeps what was last known of it, and comes back.
#[test]
fn a_frozen_host_affects_only_itself() {
    let Some(l) = Lab::new("svcd3", r#"{"interval_ms":500,"timeout_ms":600}"#) else {
        return;
    };
    let _s = l.service();
    l.set_state("host-a", "ask");
    l.wait("the state", |v| {
        served(v) && state(v, "host-a") == Some("blocked")
    });
    let frozen = l.h.freeze_tmux("host-a");
    l.wait("the failure", |v| !ok(v, "host-a"));
    let (t, before) = (Instant::now(), l.calls("host-a"));
    for (set, want) in [
        ("busy", "working"),
        ("done", "done"),
        ("ask", "blocked"),
        ("wait", "idle"),
    ] {
        l.set_state("host-b", set);
        let took = l.wait(want, |v| state(v, "host-b") == Some(want));
        assert!(took < Duration::from_millis(1000), "{want}: {took:?}");
        let (took, v) = l.ls();
        assert!(took < Duration::from_millis(200), "{took:?}");
        assert!(
            !ok(&v, "host-a") && state(&v, "host-a") == Some("blocked"),
            "{v}"
        );
        // Not counted: nobody knows whether it still waits.
        assert_eq!(
            v.get("counts")
                .and_then(|c| c.get("blocked"))
                .and_then(Value::as_i64),
            Some(i64::from(set == "ask")),
            "{v}"
        );
        std::thread::sleep(Duration::from_millis(700)); // sleep: how often a frozen host is asked over time is what is counted
    }
    // Twice a call: the poll, and dropping the connection that did not answer.
    let calls = l.calls("host-a") - before;
    assert!(calls <= 8, "{calls} calls in {:?}", t.elapsed());
    frozen.resume();
    l.wait("the recovery", served);
}

/// Between two polls the connection dies: one failure at most, then a new one.
#[test]
fn a_lost_connection_is_made_again() {
    let Some(l) = Lab::new("lost", r#"{"interval_ms":500}"#) else {
        return;
    };
    let _s = l.service();
    l.wait("both hosts", served);
    let sockets: Vec<_> = std::fs::read_dir(l.h.runtime().join("daneel/c"))
        .expect("dir")
        .map(|e| e.expect("entry").path())
        .collect();
    assert_eq!(sockets.len(), 2);
    for s in &sockets {
        let _ = Command::new("ssh")
            .args(["-F", "/dev/null", "-O", "exit", "-S"])
            .arg(s)
            .arg("x")
            .output();
    }
    l.set_state("host-a", "ask");
    l.wait("the change", |v| {
        served(v) && state(v, "host-a") == Some("blocked")
    });
}

/// Board 44 + ANSWER d5a-park (b): a host a person must fix is no longer polled once the same trouble has lasted 30 s; Connect now, and a change
/// of known_hosts, each bring one more try; mended, it is polled again. About a minute: the 30 s are the rule under test.
#[test]
fn a_host_for_a_person_is_parked_until_something_changes() {
    let Some(l) = Lab::with(
        "parked",
        r#"{"interval_ms":500,"timeout_ms":2000}"#,
        &[],
        |_| r#","reconnect":{"max_s":10}"#.to_owned(),
    ) else {
        return;
    };
    let _s = l.service();
    l.wait("both hosts", served);
    let agent = l.h.path("host-a/bin/daneel-agent");
    let good = std::fs::read_to_string(&agent).expect("agent");
    std::fs::remove_file(&agent).expect("rm");
    l.wait("no agent", |v| {
        host(v, "host-a")
            .and_then(|h| h.get("error"))
            .and_then(|e| e.get("human"))
            .is_some()
    });
    // with reconnect.max_s 10, a host that is not parked is tried every 10 s at most: 14 s without a try is the park
    let quiet = |what: &str| {
        let before = l.calls("host-a");
        std::thread::sleep(Duration::from_secs(14)); // sleep: no try over a while is what is tested
        assert_eq!(l.calls("host-a"), before, "{what}: tried while parked");
    };
    let tried = |what: &str, before: usize| {
        daneel_lab::until(
            what,
            Duration::from_secs(8),
            Duration::from_millis(100),
            || {
                let n = l.calls("host-a");
                if n > before {
                    Ok(())
                } else {
                    Err(n.to_string())
                }
            },
        );
    };
    // the 30 s of the same trouble, and the backoff's next try after them: parked once no try has come for 11 s (reconnect.max_s 10)
    daneel_lab::until(
        "parked",
        Duration::from_secs(70),
        Duration::from_secs(11),
        || {
            let n = l.calls("host-a");
            std::thread::sleep(Duration::from_secs(11)); // sleep: no try over a while is what is waited for
            if l.calls("host-a") == n {
                Ok(())
            } else {
                Err(n.to_string())
            }
        },
    );
    quiet("parked");
    let before = l.calls("host-a");
    let o = l.daneel(&["connect", "host-a"]).output().expect("spawn");
    assert!(o.status.success(), "{o:?}");
    tried("Connect now", before);
    quiet("parked again after Connect now");
    let before = l.calls("host-a");
    std::fs::create_dir_all(l.h.path(".ssh")).expect("mkdir");
    std::fs::write(l.h.path(".ssh/known_hosts"), "# changed\n").expect("write");
    tried("a change of known_hosts", before);
    // written beside it and renamed over it: host-a is tried meanwhile (audit)
    l.h.install_agent("host-a", &good);
    let o = l.daneel(&["connect", "host-a"]).output().expect("spawn");
    assert!(o.status.success(), "{o:?}");
    l.wait("mended", |v| ok(v, "host-a"));
}

/// The log says when a host goes and comes back, once each, and nothing of what the panes hold.
#[test]
fn the_log_has_the_changes_and_no_contents() {
    let Some(l) = Lab::new("log", r#"{"interval_ms":500,"timeout_ms":600}"#) else {
        return;
    };
    let canary = "CANARY-51d0";
    l.h.tmux("host-a", &["rename-window", "-t", "main:0", canary]);
    l.set_state("host-a", canary);
    let _s = l.service();
    l.wait("both hosts", served);
    // A busy machine may time out a host's polls (the gate, under load: host_timeout for both before they came up): those are changes too,
    // so no count of ups and downs is fixed; what holds under load is "only a change is logged" (below).
    // the agent that answers nonsense, installed before the server stops: every poll after it is agent_protocol, never agent_error
    l.h.install_agent("host-b", "#!/bin/sh\necho CANARY-51d0\n");
    l.h.stop_tmux("host-b");
    // the code itself, not any failure: a host_timeout first (a busy machine) logs a down that is not this one. The line is written
    // before the state ls reads, so it is in the log now.
    l.wait("the agent's nonsense", |v| {
        host(v, "host-b")
            .and_then(|h| h.get("error"))
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str)
            == Some("agent_protocol")
    });
    // two polls more of the failing host (one ssh call a poll; a third begun means the second logged what it had to): what a service
    // that logs every poll would have written twice. A timeout's `-O exit` counts too: under load the wait may end a poll early, which can
    // only miss that mutation, never fail the real service.
    let polls = l.calls("host-b");
    daneel_lab::until(
        "two polls more of host-b",
        Duration::from_secs(30),
        Duration::from_millis(50),
        || {
            let n = l.calls("host-b");
            if n >= polls + 3 {
                Ok(())
            } else {
                Err(format!("{} of 3", n - polls))
            }
        },
    );
    let log = std::fs::read_to_string(l.h.path("service.log")).expect("log");
    let count = |ev: &str| {
        log.lines()
            .map(|l| parse(l).expect("every line is JSON"))
            .filter(|v| v.get("ev").and_then(Value::as_str) == Some(ev))
            .count()
    };
    assert_eq!(count("client.start"), 1, "{log}");
    // each host's state is logged only when it changes (a down whose code changes is a change): never the same twice in a row; each
    // came up, and host-b's failure came after its last up
    for host in ["host-a", "host-b"] {
        let evs: Vec<(String, String)> = log
            .lines()
            .map(|l| parse(l).expect("every line is JSON"))
            .filter(|v| {
                v.get("k")
                    .and_then(|k| k.get("host"))
                    .and_then(Value::as_str)
                    == Some(host)
            })
            .filter_map(|v| {
                let ev = v.get("ev").and_then(Value::as_str)?;
                let code = v
                    .get("k")
                    .and_then(|k| k.get("code"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                (ev == "host.up" || ev == "host.down").then(|| (ev.to_owned(), code.to_owned()))
            })
            .collect();
        assert!(
            evs.iter().any(|e| e.0 == "host.up"),
            "{host} never up: {log}"
        );
        assert!(
            evs.windows(2).all(|w| w[0] != w[1]),
            "{host}: a state logged twice in a row: {log}"
        );
        if host == "host-b" {
            let up = evs.iter().rposition(|e| e.0 == "host.up").expect("up");
            assert!(
                evs[up..]
                    .iter()
                    .any(|e| e.0 == "host.down" && e.1 == "agent_protocol"),
                "{log}"
            );
        }
    }
    assert!(
        !log.contains(canary) && log.contains(r#""code":"agent_protocol""#),
        "{log}"
    );
}

/// The log of what the panes show (`state.change`): a change, a word not known and a pane gone are each a line, and none of a pane's names is in
/// the log, even names a hostile program chose. Red with a line that says the window's name (tried once, 2026-12-26).
#[test]
fn the_state_log_holds_no_names() {
    let Some(l) = Lab::new("statelog", r#"{"interval_ms":500}"#) else {
        return;
    };
    // control characters, a format's start, both quotes and a newline. tmux 3.8a takes none of these control characters into a name or a
    // title (measured 2026-12-26: rename-window, rename-session and new-window -n say "invalid window name" or "invalid session name" for
    // ESC, BEL or LF; select-pane -T and an OSC 2 with one leave the title as it was; a name by ESC k loses them): each name gets the whole
    // marker where tmux takes it, else its printable part, and both are looked for. tmux expands formats in these names: `##{` is `#{`.
    let marker = "HOSTILE-4e1a\x1b[31m#{pane_title}\"q'\nNL-9c\x07";
    let printable = "HOSTILE-4e1a #{pane_title}\"q' NL-9c";
    let parts = [
        "HOSTILE-4e1a",
        "#{",
        "\x1b",
        "\\u001b",
        "q'",
        "\"q'",
        "NL-9c",
        "\x07",
        "\\u0007",
    ];
    let name = |args: &[&str]| {
        let whole = marker.replace("#{", "##{");
        let part = printable.replace("#{", "##{");
        let with = |n: &str| -> Vec<String> {
            args.iter()
                .map(|a| if *a == "NAME" { n } else { a }.to_owned())
                .collect()
        };
        fn argv(v: &[String]) -> Vec<&str> {
            v.iter().map(String::as_str).collect()
        }
        match l.h.try_tmux("host-a", &argv(&with(&whole))) {
            Ok(out) => out,
            Err(e) => {
                assert!(e.contains("invalid"), "{e}");
                l.h.tmux("host-a", &argv(&with(&part)))
            }
        }
    };
    // the fake agent in front, and no interactive shell under it: a prompt sets the title again (the lab's bash did, red once)
    let agent = l.h.as_agent("host-a", "sleep 600; true");
    l.h.tmux("host-a", &["respawn-pane", "-k", "-t", "main:0", &agent]);
    let a = l.h.tmux(
        "host-a",
        &["display-message", "-p", "-t", "main:0", "#{pane_id}"],
    );
    let b = name(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        "main:",
        "-n",
        "NAME",
        &agent,
    ]);
    let b = b.trim_end_matches('\n').to_owned();
    name(&["rename-window", "-t", "main:0", "NAME"]);
    for p in [&a, &b] {
        l.h.tmux(
            "host-a",
            &["select-pane", "-t", p, "-T", &marker.replace("#{", "##{")],
        );
        let title = l.h.tmux(
            "host-a",
            &["display-message", "-p", "-t", p, "#{pane_title}"],
        );
        if !title.contains("HOSTILE-4e1a") {
            l.h.tmux(
                "host-a",
                &[
                    "select-pane",
                    "-t",
                    p,
                    "-T",
                    &printable.replace("#{", "##{"),
                ],
            );
        }
    }
    name(&["rename-session", "-t", "main", "NAME"]);
    let set = |p: &str, w: &str| {
        l.h.tmux("host-a", &["set-option", "-p", "-t", p, "@claude", w])
    };
    set(&a, "ask");
    set(&b, "done");
    let _s = l.service();
    l.wait("both hosts", served);
    // the names did reach the service: what it must leave out of its log
    let (_, v) = l.ls();
    let panes = host(&v, "host-a")
        .and_then(|h| h.get("panes"))
        .and_then(Value::as_array)
        .expect("panes");
    for key in ["window_name", "session", "title"] {
        assert!(
            panes.iter().all(|p| p
                .get(key)
                .and_then(Value::as_str)
                .is_some_and(|n| n.contains("HOSTILE-4e1a") && n.contains("#{"))),
            "{key}: {v}"
        );
    }
    let (pa, pb) = (a.trim_start_matches('%'), b.trim_start_matches('%'));
    let shows = |p: &str, want: &str| {
        let (_, v) = l.ls();
        host(&v, "host-a")
            .and_then(|h| h.get("panes"))
            .and_then(Value::as_array)
            .is_some_and(|ps| {
                ps.iter().any(|q| {
                    q.get("pane_id")
                        .and_then(Value::as_i64)
                        .map(|i| i.to_string())
                        .as_deref()
                        == Some(p)
                        && q.get("state").and_then(Value::as_str) == Some(want)
                })
            })
    };
    set(&a, "busy");
    l.wait("busy", |_| shows(pa, "working"));
    // the whole marker as the hook's word: tmux 3.8a's `set -p` takes ESC, BEL and LF and gives them back (measured 2026-12-26), so this is
    // the way control characters reach the agent; it is no state word, so over the agent in front there is no state at all
    set(&a, marker);
    assert_eq!(
        l.h.tmux("host-a", &["show-options", "-p", "-v", "-t", &a, "@claude"]),
        marker,
        "tmux did not keep the whole marker as the word"
    );
    l.h.tmux("host-a", &["kill-window", "-t", &b]);
    let want = [
        "state.first".to_owned(),
        format!("state.change {pa} blocked/confirmed working/confirmed hook:busy"),
        format!("state.change {pa} working/confirmed -/no_state no_state:no_state"),
        format!("state.change {pb} done/confirmed gone gone"),
    ];
    let log = daneel_lab::until(
        "the state lines",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let log = std::fs::read_to_string(l.h.path("service.log")).expect("log");
            let got: Vec<String> = log
                .lines()
                .map(|t| parse(t).expect("every line is JSON"))
                .filter(|v| {
                    v.get("k")
                        .and_then(|k| k.get("host"))
                        .and_then(Value::as_str)
                        == Some("host-a")
                })
                .filter_map(|v| {
                    let ev = v.get("ev").and_then(Value::as_str)?;
                    let k = v.get("k")?;
                    let f = |n: &str| k.get(n).and_then(Value::as_str).unwrap_or("?");
                    match ev {
                        "state.first" => Some(ev.to_owned()),
                        "state.change" => Some(format!(
                            "{ev} {} {} {} {}",
                            f("pane").trim_start_matches('%'),
                            f("from"),
                            f("to"),
                            f("source")
                        )),
                        _ => None,
                    }
                })
                .collect();
            // the word and the kill may land in one poll or two: those two in either order
            let mut sorted = got.clone();
            sorted.sort();
            let mut wanted = want.to_vec();
            wanted.sort();
            if sorted == wanted && got[..2] == want[..2] {
                Ok(log)
            } else {
                Err(format!("{got:?}"))
            }
        },
    );
    for part in parts {
        assert!(!log.contains(part), "{part:?} in the log: {log}");
    }
}

/// D2 with the real interval of 2 s: 95 of 100 changes show within 2.5 s, at no more than 35 calls a minute. A gate, not a unit test: about two seconds
/// an event. `DANEEL_D2_EVENTS=60 cargo test -p daneel-cli --test service -- --ignored --nocapture`
#[test]
#[ignore = "takes minutes"]
fn gate_d2_latency() {
    let Some(l) = Lab::new("gate", r#"{"interval_ms":2000}"#) else {
        panic!("the gate needs tmux and sshd");
    };
    let events: usize =
        std::env::var("DANEEL_D2_EVENTS").map_or(20, |n| n.parse().expect("a number"));
    let _s = l.service();
    l.wait("both hosts", served);
    let (t, before) = (Instant::now(), l.calls("host-a"));
    let mut times = Vec::with_capacity(events);
    let mut x = 0x9E37_79B9_u64;
    for i in 0..events {
        // At any moment of the interval, or every change would come right after a poll.
        x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        std::thread::sleep(Duration::from_millis((x >> 40) % 2000)); // sleep: changes spread over the interval, on purpose
        let (set, want) = [("ask", "blocked"), ("busy", "working"), ("done", "done")][i % 3];
        l.set_state("host-a", set);
        times.push(l.wait(want, |v| state(v, "host-a") == Some(want)));
    }
    let minutes = t.elapsed().as_secs_f64() / 60.0;
    let rate = (l.calls("host-a") - before) as f64 / minutes;
    times.sort();
    let p95 = times[(events * 95).div_ceil(100) - 1];
    eprintln!(
        "D2: {events} events, median {:?}, p95 {p95:?}, max {:?}, {rate:.1} calls/min",
        times[events / 2],
        times[events - 1]
    );
    assert!(p95 <= Duration::from_millis(2500) && rate <= 35.0);
    assert!(events >= 20, "too few to mean anything");
}

/// The service answers only for the configuration it runs with: after a change, or with another file, `ls` asks the hosts itself.
#[test]
fn another_configuration_is_not_served() {
    let Some(l) = Lab::new("conf", r#"{"interval_ms":500}"#) else {
        return;
    };
    let _s = l.service();
    l.wait("both hosts", served);
    let file = l.h.path("c/daneel/config.json");
    let good = std::fs::read_to_string(&file).expect("read");
    let without_b = good.replace(r#","host-b":{}"#, "");
    assert_ne!(good, without_b);
    std::fs::write(&file, &without_b).expect("write");
    let (_, v) = l.ls();
    assert!(
        source(&v) == Some("hosts") && ok(&v, "host-a") && host(&v, "host-b").is_none(),
        "{v}"
    );
    std::fs::write(&file, "{").expect("write");
    let o = l.daneel(&["--json", "ls"]).output().expect("spawn");
    assert!(
        o.status.code() == Some(1) && String::from_utf8_lossy(&o.stdout).contains("config_syntax"),
        "{o:?}"
    );
    // The same configuration in another place is the same configuration.
    std::fs::write(l.h.path("copy.json"), &good).expect("write");
    let copy = l.h.path("copy.json");
    let o = l
        .daneel(&["--json", "--config", copy.to_str().expect("utf-8"), "ls"])
        .output()
        .expect("spawn");
    assert!(
        String::from_utf8_lossy(&o.stdout).contains(r#""source":"service""#),
        "{o:?}"
    );
}

const SLOW_AGENT: &str =
    "#!/bin/sh\nsleep 1\nprintf 'DANEEL 1 0 hello UP 1 1 3.7b\\nEND %s\\n' \"$2\"\n";

/// Until every host has been asked once, `ls` asks for itself rather than report that nothing is known.
#[test]
fn a_starting_service_does_not_break_ls() {
    let Some(l) = Lab::new("start", r#"{"interval_ms":500}"#) else {
        return;
    };
    l.h.install_agent("host-b", SLOW_AGENT);
    let _s = l.service();
    let socket = l.h.runtime().join("daneel/s/client");
    daneel_lab::until(
        "the socket",
        Duration::from_secs(5),
        Duration::from_millis(2),
        || {
            if socket.exists() {
                Ok(())
            } else {
                Err("no socket".to_owned())
            }
        },
    );
    // The service listens, and host-b cannot have answered it yet.
    let (_, v) = l.ls();
    assert!(
        source(&v) == Some("hosts") && ok(&v, "host-a") && ok(&v, "host-b"),
        "{v}"
    );
    l.wait("the service", served);
}

/// A service that starts while `ls` asks the hosts does not cut the connection it uses.
#[test]
fn a_starting_service_leaves_a_running_ls_alone() {
    let Some(l) = Lab::new("mid", r#"{"interval_ms":500}"#) else {
        return;
    };
    l.h.install_agent("host-a", SLOW_AGENT);
    let ls = Service(
        l.daneel(&["--json", "ls"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn"),
    );
    std::thread::sleep(Duration::from_millis(400)); // sleep: ls has waited a while for a service that is not there yet
    let _s = l.service();
    let mut ls = ls;
    let out = std::io::read_to_string(ls.0.stdout.take().expect("stdout")).expect("read");
    assert!(ls.0.wait().expect("wait").success(), "{out}");
    l.wait("the service", served);
}

/// However many start at once, one stays.
#[test]
fn one_service_at_a_time() {
    let Some(l) = Lab::new("one", r#"{"interval_ms":500}"#) else {
        return;
    };
    let mut all: Vec<Service> = (0..6).map(|_| l.service()).collect();
    l.wait("both hosts", served);
    daneel_lab::until(
        "one service left",
        Duration::from_secs(5),
        Duration::from_millis(10),
        || {
            let mut running = 0;
            for s in &mut all {
                running += usize::from(s.0.try_wait().expect("wait").is_none());
            }
            assert!(running >= 1, "none stayed");
            if running == 1 {
                Ok(())
            } else {
                Err(format!("{running} services run"))
            }
        },
    );
}

/// Never asks a host, never blank when it should not be.
#[test]
fn the_status_line_says_what_waits() {
    let Some(l) = Lab::new("status", r#"{"interval_ms":500,"timeout_ms":600}"#) else {
        return;
    };
    // at once, with a service or without: tmux waits for it at each redraw
    let status = || {
        let t = Instant::now();
        let s = l.status();
        let took = t.elapsed();
        assert!(took < Duration::from_millis(700), "{took:?}");
        s
    };
    assert_eq!(status(), ("daneel ?\n".into(), Some(1)), "no service");
    assert_eq!(l.calls("host-a"), 0);
    l.set_state("host-a", "ask");
    l.set_state("host-b", "done");
    let service = l.service();
    l.wait_status("both", |s| s == "!1 ✓1\n");

    // An error of the host's making stays out of the line; tmux would expand it.
    l.h.install_agent(
        "host-b",
        "#!/bin/sh\necho '#[fg=red]#(id)%H' >&2\necho '#{pid}#(id)'\nexit 255\n",
    );
    l.wait_status("the failure", |s| s.starts_with("!1 host-b ◐"));
    let (s, _) = status();
    assert!(!s.contains(['#', '%', '(']), "{s:?}");

    let file = l.h.path("c/daneel/config.json");
    let good = std::fs::read_to_string(&file).expect("read");
    for bad in [good.replace("600", "700"), "{".to_owned()] {
        std::fs::write(&file, bad).expect("write");
        assert_eq!(
            status(),
            ("daneel ?\n".into(), Some(1)),
            "another configuration"
        );
    }
    std::fs::write(&file, &good).expect("write");
    drop(service);
    assert_eq!(status(), ("daneel ?\n".into(), Some(1)), "the service died");
}

/// What tmux draws is the line as it is.
#[test]
fn the_status_line_shows_in_a_bar() {
    let Some(l) = Lab::new("bar", r#"{"interval_ms":500}"#) else {
        return;
    };
    l.set_state("host-a", "ask");
    l.set_state("host-b", "busy");
    let _s = l.service();
    l.wait_status("both", |s| s == "!1 ⧗1\n");
    let s = daneel_lab::Server::start("barsut");
    let env = |k: &str| {
        format!(
            "{k}='{}'",
            l.h.path(if k == "XDG_CONFIG_HOME" { "c" } else { "r" })
                .display()
        )
    };
    let script = l.h.path("status.sh");
    let text = format!(
        "#!/bin/sh\n{} {} exec {} status\n",
        env("XDG_CONFIG_HOME"),
        env("XDG_RUNTIME_DIR"),
        env!("CARGO_BIN_EXE_daneel")
    );
    std::fs::write(&script, text).expect("write");
    s.ok(&["set-option", "-g", "status-interval", "1"]);
    s.ok(&[
        "set-option",
        "-g",
        "status-right",
        &format!("[#(sh '{}')]", script.display()),
    ]);
    let outer = daneel_lab::Server::start("barout");
    let attach = format!(
        "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 tmux -u -S {} attach",
        s.sock()
    );
    outer.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
    outer.wait(&["-u", "capture-pane", "-p", "-t", "lab:0"], |f| {
        f.contains("[!1 ⧗1]")
    });
}

#[test]
fn the_picker_has_a_line_for_every_pane_and_every_failure() {
    let Some(l) = Lab::new("fzf", r#"{"interval_ms":500}"#) else {
        return;
    };
    // A name of its own: otherwise tmux changes it from `tmux` to `sh` once the shell has started.
    l.h.tmux("host-a", &["rename-window", "-t", "main:0", "named"]);
    l.h.tmux(
        "host-a",
        &["new-session", "-d", "-t", "main", "-s", "grouped"],
    );
    l.set_state("host-a", "ask");
    l.h.stop_tmux("host-b");
    let picker = || {
        let o = l
            .daneel(&["ls", "--format", "fzf"])
            .output()
            .expect("spawn");
        String::from_utf8(o.stdout).expect("utf-8")
    };
    let direct = picker();
    let lines: Vec<Vec<&str>> = direct.lines().map(|l| l.split('\t').collect()).collect();
    assert!(
        lines.len() == 2 && lines.iter().all(|l| l.len() == 6),
        "{direct}"
    );
    assert_eq!(lines[0][..3], ["host-a", "%0", "blocked"]);
    assert_eq!(lines[1][..3], ["host-b", "-", "empty"]);
    let _s = l.service();
    l.wait("the service", served);
    assert_eq!(picker(), direct, "the service lists the same");
    l.h.install_agent("host-a", "#!/bin/sh\necho no\n");
    l.wait("the failure", |v| !ok(v, "host-a"));
    let failed = picker();
    assert!(
        failed.starts_with("host-a\t%0\tagent_protocol\t"),
        "{failed}"
    );
    // An agent that sends what ours would have cleaned.
    let record = r"P%s\037main\0370\037@0\037%%0\037a\tb\037sh\037ask\037\037\0371\0371\0370\0370\037/x\037t\nPx\n";
    let script = format!(
        "#!/bin/sh\nprintf 'DANEEL 1 0 snapshot UP 1 1 3.7b\n{record}END %s\n' \"$2\" \"$2\"\n"
    );
    l.h.install_agent("host-a", &script);
    drop(_s);
    let raw = picker();
    let rows: Vec<Vec<&str>> = raw.lines().map(|l| l.split('\t').collect()).collect();
    assert!(
        rows.len() == 3 && rows.iter().all(|r| r.len() == 6),
        "{raw:?}"
    );
    assert_eq!(
        (rows[0][2], rows[1][2], rows[1][4]),
        ("rejected", "blocked", "a\u{fffd}b")
    );
    for bad in [
        &["ls", "--format"][..],
        &["ls", "--format", "x"],
        &["--json", "ls", "--format", "fzf"],
        &["doctor", "--format", "fzf"],
    ] {
        assert_eq!(
            l.daneel(bad).output().expect("spawn").status.code(),
            Some(2),
            "{bad:?}"
        );
    }
}

/// Whatever else talks to the socket, the next request is answered.
#[test]
fn the_service_outlives_bad_peers() {
    use std::io::Write;
    let Some(l) = Lab::new("peers", r#"{"interval_ms":500}"#) else {
        return;
    };
    let _s = l.service();
    l.wait("both hosts", served);
    let socket = l.h.runtime().join("daneel/s/client");
    let connect = || std::os::unix::net::UnixStream::connect(&socket).expect("connect");
    for bytes in [&b""[..], b"ls", b"ls 0\n", b"\xff\n", &[b'x'; 5000]] {
        // Closed by the service in the middle of a write, at worst.
        let _ = connect().write_all(bytes);
    }
    let silent = connect();
    let (took, v) = l.ls();
    assert!(
        took < Duration::from_secs(2) && v.get("hosts").is_some(),
        "{took:?} {v}"
    );
    drop(silent);
    l.wait("the service", served);
}

/// D11 for polling: changes faster than the polls may go by unseen, but what they leave is never lost. A burst of a thousand, ending each time elsewhere.
#[test]
fn the_end_of_a_burst_is_never_lost() {
    let Some(l) = Lab::new("burst", r#"{"interval_ms":500}"#) else {
        return;
    };
    let _s = l.service();
    l.wait("both hosts", served);
    for (last, want) in [("ask", "blocked"), ("done", "done"), ("wait", "idle")] {
        // Ten tmux calls of a hundred changes each.
        let mut burst: Vec<&str> = Vec::new();
        for i in 0..100 {
            if i > 0 {
                burst.push(";");
            }
            burst.extend([
                "set-option",
                "-p",
                "-t",
                "main:0",
                "@claude",
                if i % 2 == 0 { "busy" } else { "ask" },
            ]);
        }
        for _ in 0..10 {
            l.h.tmux("host-a", &burst);
        }
        l.set_state("host-a", last);
        let took = l.wait(want, |v| state(v, "host-a") == Some(want));
        assert!(took < Duration::from_millis(1000), "{want}: {took:?}");
        // After a calm, it is still there.
        std::thread::sleep(Duration::from_millis(1200)); // sleep: a calm of a few polls, after which it must still be so
        let (_, v) = l.ls();
        assert_eq!(state(&v, "host-a"), Some(want));
    }
}

/// `daneel snooze`: an ask leaves the counts while it is snoozed, and comes back when unsnoozed. A snooze holds only while its pane asks: once
/// it has been answered, the next question of the same pane counts at once. Only what asks can be snoozed, and only what is snoozed unsnoozed.
#[test]
fn a_snoozed_ask_leaves_the_counts() {
    let Some(l) = Lab::new("snooze", r#"{"interval_ms":500,"timeout_ms":600}"#) else {
        return;
    };
    l.set_state("host-a", "ask");
    l.set_state("host-b", "done");
    let _service = l.service();
    l.wait_status("both", |s| s == "!1 ✓1\n");
    let server =
        l.h.tmux("host-a", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let pane = l.h.tmux(
        "host-a",
        &["display-message", "-p", "-t", "main:0", "#{pane_id}"],
    );
    let pane = pane.trim_start_matches('%');
    let run = |args: &[&str]| {
        let o = l
            .daneel(&[&["--json"], args].concat())
            .output()
            .expect("spawn");
        let v = daneel_json::parse(String::from_utf8_lossy(&o.stdout).trim()).expect("JSON");
        (o.status.code(), v)
    };
    let code = |v: &Value| {
        v.get("error")
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    // What does not ask, and a server that is not this one's, are refused.
    let bpane = l.h.tmux(
        "host-b",
        &["display-message", "-p", "-t", "main:0", "#{pane_id}"],
    );
    let bserver =
        l.h.tmux("host-b", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let (rc, v) = run(&["snooze", "host-b", &bserver, bpane.trim_start_matches('%')]);
    assert_eq!((rc, code(&v)), (Some(2), "usage".into()), "{v}");
    assert!(v.to_string().contains("does not ask"), "{v}");
    let (rc, v) = run(&["snooze", "host-a", "1-1", pane]);
    assert_eq!(rc, Some(2), "{v}");
    let (rc, v) = run(&["unsnooze", "host-a", &server, pane]);
    assert!(
        rc == Some(2) && v.to_string().contains("not snoozed"),
        "{v}"
    );
    // --dry-run (hand check, 2026-12-14: refused): the same refusals, and what it would do; nothing is done.
    let (rc, v) = run(&[
        "--dry-run",
        "snooze",
        "host-b",
        &bserver,
        bpane.trim_start_matches('%'),
    ]);
    assert!(
        rc == Some(2) && v.to_string().contains("does not ask"),
        "{v}"
    );
    let (rc, v) = run(&["--dry-run", "unsnooze", "host-a", &server, pane]);
    assert!(
        rc == Some(2) && v.to_string().contains("not snoozed"),
        "{v}"
    );
    let (rc, v) = run(&["--dry-run", "snooze", "host-a", &server, pane]);
    let would = v
        .get("data")
        .and_then(|d| d.get("would"))
        .and_then(Value::as_array)
        .map(|w| w.len());
    assert!(
        rc == Some(0) && would == Some(1) && v.to_string().contains(&format!("\"pane\":{pane}")),
        "{v}"
    );
    let (rc, v) = run(&["--dry-run", "snooze", "--all"]);
    let would = v
        .get("data")
        .and_then(|d| d.get("would"))
        .and_then(Value::as_array)
        .map(|w| w.len());
    assert!(rc == Some(0) && would == Some(1), "{v}");
    // the service takes a snooze at once: nothing taken now is nothing taken (audit: no sleep)
    let (_, v) = run(&["ls"]);
    let blocked = v
        .get("data")
        .and_then(|d| d.get("counts"))
        .and_then(|c| c.get("blocked"))
        .and_then(Value::as_i64);
    assert_eq!(blocked, Some(1), "{v}");
    // Snoozed: not counted. Unsnoozed: counted again.
    let (rc, v) = run(&["snooze", "host-a", &server, pane]);
    assert_eq!(rc, Some(0), "{v}");
    l.wait_status("snoozed", |s| s == "✓1\n");
    // `ls --json` counts as the bar does, the snoozed ask said apart (L5 run, 2026-12-14: it was still in blocked)
    let asks = |v: &Value| {
        let c = v.get("data").and_then(|d| d.get("counts"));
        let n = |k| c.and_then(|c| c.get(k)).and_then(Value::as_i64);
        (n("blocked"), n("snoozed"))
    };
    let (_, v) = run(&["ls"]);
    assert_eq!(asks(&v), (Some(0), Some(1)), "{v}");
    // and the pane says until when (hand check, 2026-12-14)
    let until = |v: &Value| {
        v.get("data")
            .and_then(|d| d.get("hosts"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|h| h.get("host").and_then(Value::as_str) == Some("host-a"))
            .flat_map(|h| {
                h.get("panes")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
            })
            .find(|p| p.get("pane_id").and_then(Value::as_i64) == pane.parse().ok())
            .and_then(|p| p.get("snoozed"))
            .and_then(Value::as_i64)
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    assert!(
        until(&v).is_some_and(|t| t > now && t <= now + 60 * 60),
        "{v}"
    );
    let (rc, v) = run(&["unsnooze", "host-a", &server, pane]);
    assert_eq!(rc, Some(0), "{v}");
    l.wait_status("back", |s| s == "!1 ✓1\n");
    let (_, v) = run(&["ls"]);
    assert_eq!(asks(&v), (Some(1), Some(0)), "{v}");
    assert_eq!(until(&v), Some(0), "{v}");
    // Answered, and asking again: that is a new question.
    let (rc, _) = run(&["snooze", "host-a", &server, pane]);
    assert_eq!(rc, Some(0));
    l.wait_status("snoozed again", |s| s == "✓1\n");
    l.set_state("host-a", "busy");
    l.wait_status("answered", |s| s == "✓1 ⧗1\n");
    l.set_state("host-a", "ask");
    l.wait_status("a new question counts", |s| s == "!1 ✓1\n");
}

/// This machine's own asks are snoozed as any other's (the CLI once refused them as "this machine").
#[test]
fn an_ask_of_this_machine_is_snoozed_too() {
    let Some(l) = Lab::with(
        "snzhere",
        r#"{"interval_ms":500,"timeout_ms":600}"#,
        &["here"],
        |h| {
            format!(
                r#","self":{{"name":"here"}},"tmux":{{"socket":"{}","push":true}}"#,
                h.path("here/tmux").display()
            )
        },
    ) else {
        return;
    };
    l.set_state("here", "ask");
    let _service = l.service();
    l.wait_status("it asks", |s| s.starts_with("!1"));
    let server =
        l.h.tmux("here", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let pane = l.h.tmux(
        "here",
        &["display-message", "-p", "-t", "main:0", "#{pane_id}"],
    );
    let o = l
        .daneel(&["snooze", "here", &server, pane.trim_start_matches('%')])
        .output()
        .expect("spawn");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    l.wait_status("snoozed", |s| !s.contains('!'));
    // And by its window, as the tab menu does it: ids only.
    let o = l
        .daneel(&["unsnooze", "here", &server, pane.trim_start_matches('%')])
        .output()
        .expect("spawn");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    l.wait_status("back", |s| s.starts_with("!1"));
    let window = l.h.tmux(
        "here",
        &["display-message", "-p", "-t", "main:0", "#{window_id}"],
    );
    let o = l.daneel(&["snooze", &window]).output().expect("spawn");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    l.wait_status("snoozed by its window", |s| !s.contains('!'));
    // The tabs learn it from the bar's variables: this machine's pane by its id, another machine's as its tab's @daneel_target names it.
    l.set_state("host-b", "ask");
    let bserver =
        l.h.tmux("host-b", &["display-message", "-p", "#{pid}-#{start_time}"]);
    let bpane = l.h.tmux(
        "host-b",
        &["display-message", "-p", "-t", "main:0", "#{pane_id}"],
    );
    let bpane = bpane.trim_start_matches('%');
    l.wait_status("host-b asks", |s| s.contains('!'));
    let o = l
        .daneel(&["snooze", "host-b", &bserver, bpane])
        .output()
        .expect("spawn");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let want = [pane.trim(), &format!("host-b/{bserver}/{bpane}")].map(|k| format!(" {k} "));
    daneel_lab::until(
        "both in the bar's variable",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let env =
                l.h.tmux("here", &["show-environment", "-gh", "DANEEL_SNOOZED"]);
            if want.iter().all(|k| env.contains(k.as_str())) {
                Ok(())
            } else {
                Err(format!("{env:?} lacks {want:?}"))
            }
        },
    );
    // Back in the queue: gone from it.
    let o = l
        .daneel(&["unsnooze", "host-b", &bserver, bpane])
        .output()
        .expect("spawn");
    assert!(o.status.success());
    daneel_lab::until(
        "host-b's out of the bar's variable",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let env =
                l.h.tmux("here", &["show-environment", "-gh", "DANEEL_SNOOZED"]);
            if env.contains("host-b/") {
                Err(env)
            } else {
                Ok(())
            }
        },
    );
    for bad in ["@x", "@999", "1", "@", "@1;kill-server"] {
        let o = l
            .daneel(&["--json", "snooze", bad])
            .output()
            .expect("spawn");
        assert_eq!(
            o.status.code(),
            Some(2),
            "{bad}: {}",
            String::from_utf8_lossy(&o.stdout)
        );
    }
}

/// DANEEL_DOUBT, the panes whose state is in doubt (here none: the lab's pane is not ended): the service pushes it empty once at its start, as a service of
/// before may have left a list, and not again while it does not change. Counted by what a push would do: a list set by hand afterwards stays
/// through frames that the service draws for new states. And with nothing snoozed DANEEL_SNOOZED is empty, not a blank (the bar tests it).
#[test]
fn the_doubt_list_is_pushed_empty_once() {
    let Some(l) = Lab::with(
        "doubt",
        r#"{"interval_ms":500,"timeout_ms":600}"#,
        &["here"],
        |h| {
            format!(
                r#","self":{{"name":"here"}},"tmux":{{"socket":"{}","push":true}}"#,
                h.path("here/tmux").display()
            )
        },
    ) else {
        return;
    };
    let env = |v: &str| l.h.tmux("here", &["show-environment", "-gh", v]);
    l.h.tmux(
        "here",
        &["set-environment", "-gh", "DANEEL_DOUBT", " %999 "],
    );
    assert_eq!(env("DANEEL_DOUBT"), "DANEEL_DOUBT= %999 ");
    let _service = l.service();
    let ms = Duration::from_millis;
    daneel_lab::until("pushed empty", Duration::from_secs(15), ms(20), || {
        let e = env("DANEEL_DOUBT");
        if e == "DANEEL_DOUBT=" { Ok(()) } else { Err(e) }
    });
    assert_eq!(env("DANEEL_SNOOZED"), "DANEEL_SNOOZED=");
    l.h.tmux("here", &["set-environment", "-gh", "DANEEL_DOUBT", " %7 "]);
    // two frames of the bar for two new states: its loop went round, past the push
    for (state, mark) in [("ask", "!1"), ("done", "✓1")] {
        l.set_state("here", state);
        daneel_lab::until(state, Duration::from_secs(15), ms(20), || {
            let e = env("DANEEL_STATUS");
            if e.contains(mark) { Ok(()) } else { Err(e) }
        });
    }
    assert_eq!(
        env("DANEEL_DOUBT"),
        "DANEEL_DOUBT= %7 ",
        "pushed again with nothing changed"
    );
}

/// An ended agent's tab keeps its pane's word (@claude), so its mark would say ask or done while the counts and the panel say ended: the
/// service names its pane in DANEEL_DOUBT, whose marks the bar draws dim and without the ask's plate. A dead pane (remain-on-exit) with an
/// ask is named; the live pane's ask beside it is not, and counts; the dead pane gone, the list is empty again.
#[test]
fn an_ended_agents_pane_is_doubted() {
    let Some(l) = Lab::with(
        "dend",
        r#"{"interval_ms":500,"timeout_ms":600}"#,
        &["here"],
        |h| {
            format!(
                r#","self":{{"name":"here"}},"tmux":{{"socket":"{}","push":true}}"#,
                h.path("here/tmux").display()
            )
        },
    ) else {
        return;
    };
    let env = |v: &str| l.h.tmux("here", &["show-environment", "-gh", v]);
    // a list of before, which the service replaces (show-environment fails on a variable not there yet)
    l.h.tmux(
        "here",
        &["set-environment", "-gh", "DANEEL_DOUBT", " %999 "],
    );
    let _service = l.service();
    let ms = Duration::from_millis;
    let until = |what: &str, want: &str, var: &str| {
        daneel_lab::until(what, Duration::from_secs(15), ms(20), || {
            let e = env(var);
            if e == want { Ok(()) } else { Err(e) }
        });
    };
    until("pushed empty", "DANEEL_DOUBT=", "DANEEL_DOUBT");
    l.set_state("here", "ask");
    daneel_lab::until("the live ask", Duration::from_secs(15), ms(20), || {
        let e = env("DANEEL_STATUS");
        if e.contains("!1") { Ok(()) } else { Err(e) }
    });
    l.h.tmux("here", &["set-option", "-g", "remain-on-exit", "on"]);
    let pane = l.h.tmux(
        "here",
        &[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            "main:",
            "exit 0",
        ],
    );
    let pane = pane.trim();
    daneel_lab::until("dead", Duration::from_secs(15), ms(20), || {
        let d = l.h.tmux(
            "here",
            &["display-message", "-p", "-t", pane, "#{pane_dead}"],
        );
        if d.trim() == "1" { Ok(()) } else { Err(d) }
    });
    l.h.tmux("here", &["set-option", "-p", "-t", pane, "@claude", "ask"]);
    until(
        "the ended ask",
        &format!("DANEEL_DOUBT= {pane} "),
        "DANEEL_DOUBT",
    );
    // the live ask alone is counted
    let status = env("DANEEL_STATUS");
    assert!(status.contains("!1") && !status.contains("!2"), "{status}");
    l.h.tmux("here", &["kill-pane", "-t", pane]);
    until("gone", "DANEEL_DOUBT=", "DANEEL_DOUBT");
}

/// `ls --json`'s `data.limits`: this machine's plan as its status line wrote it, by `ls` alone and by the service; a window not known is
/// null, nothing known is null whole. Negative first: no file, null.
#[test]
fn ls_says_the_plans_limits() {
    let Some(l) = Lab::new("ljson", r#"{"interval_ms":500}"#) else {
        return;
    };
    let ls = || {
        let o = l.daneel(&["--json", "ls"]).output().expect("spawn");
        let v = daneel_json::parse(String::from_utf8_lossy(&o.stdout).trim()).expect("JSON");
        let d = v.get("data").expect("data");
        let f = |k: &str| d.get(k).map(ToString::to_string).unwrap_or_default();
        (f("source"), f("limits"))
    };
    assert_eq!(ls(), (r#""hosts""#.to_owned(), "null".to_owned()));
    let file = l.h.path("state/daneel/limits");
    std::fs::create_dir_all(file.parent().expect("dir")).expect("mkdir");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    let (a, b) = (now + 3600, now + 7200);
    std::fs::write(&file, format!("5h 12 {a} 7d 81.5 {b}\n")).expect("write");
    let both = format!(
        r#"{{"five_hour":{{"used_percentage":12,"resets_at":{a}}},"seven_day":{{"used_percentage":81,"resets_at":{b}}}}}"#
    );
    assert_eq!(ls(), (r#""hosts""#.to_owned(), both.clone()));
    let _service = l.service();
    daneel_lab::until(
        "the service answers",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let got = ls();
            if got.0 == r#""service""# {
                Ok(())
            } else {
                Err(format!("{got:?}"))
            }
        },
    );
    // each answer said by the service itself: `ls` alone would give the same values
    let service = r#""service""#.to_owned();
    assert_eq!(ls(), (service.clone(), both));
    std::fs::write(&file, format!("5h 12 {} 7d 81 {b}\n", now - 1)).expect("write");
    assert_eq!(
        ls(),
        (
            service,
            format!(r#"{{"five_hour":null,"seven_day":{{"used_percentage":81,"resets_at":{b}}}}}"#)
        )
    );
    std::fs::remove_file(&file).expect("rm");
    assert_eq!(ls(), (r#""service""#.to_owned(), "null".to_owned()));
}

/// Another machine's plan: its agent sends its limits file's line (`usage2`, asked with the usage of others), which stands after that host's
/// chip on the hosts line and in its `ls --json` object. The negative: host-b has a file too, but its agent is one of before (no `usage2`
/// in its CAPABILITIES): it is asked `usage` and nothing of its plan is drawn or said; this machine has no file: null.
#[test]
fn another_machines_limits_come_with_its_usage() {
    let Some(l) = Lab::with(
        "lrem",
        r#"{"interval_ms":500,"timeout_ms":3000}"#,
        &["here"],
        |h| {
            format!(
                r#","self":{{"name":"here"}},"tmux":{{"socket":"{}","push":true}}"#,
                h.path("here/tmux").display()
            )
        },
    ) else {
        return;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    let (a, b) = (now + 3600, now + 7200);
    for name in ["host-a", "host-b"] {
        let f = l.h.path(name).join("homedir/.local/state/daneel/limits");
        std::fs::create_dir_all(f.parent().expect("dir")).expect("mkdir");
        std::fs::write(&f, format!("5h 12 {a} 7d 81 {b}\n")).expect("write");
    }
    let d = l.h.path("host-b");
    std::fs::create_dir(d.join("bin2")).expect("mkdir bin2");
    let agent = std::fs::read_to_string(d.join("bin/daneel-agent")).expect("agent");
    let older = agent.replacen(",usage,usage2,", ",usage,", 1);
    assert_ne!(older, agent, "the agent's CAPABILITIES line moved");
    daneel_lab::write_program(&d.join("bin2/daneel-agent"), &older);
    force_command(
        &l,
        "host-b",
        &format!("PATH={}/bin:", d.display()),
        &format!("PATH={}/bin2:", d.display()),
    );
    // show-environment fails on a variable not there yet
    l.h.tmux("here", &["set-environment", "-gh", "DANEEL_HOSTS", "-"]);
    let _service = l.service();
    let hosts_line = || {
        l.h.tmux("here", &["show-environment", "-gh", "DANEEL_HOSTS"])
    };
    daneel_lab::until(
        "host-a's plan",
        Duration::from_secs(20),
        Duration::from_millis(50),
        || {
            let h = hosts_line();
            if h.contains("7d ") { Ok(()) } else { Err(h) }
        },
    );
    // each host's part of the line (its chip's wide and narrower variants): host-a's says its plan after its own chip, host-b's nothing
    let h = hosts_line();
    let (before_b, b_part) = h.split_once(" host-b").expect("host-b's chip");
    let a_part = before_b.split_once(" host-a").expect("host-a's chip").1;
    assert!(
        a_part.contains("5h #[fg=#") && a_part.contains("7d #[fg=#"),
        "{h}"
    );
    assert!(
        !b_part.contains("5h ") && !b_part.contains("7d "),
        "an agent of before: {h}"
    );
    let o = l.daneel(&["--json", "ls"]).output().expect("spawn");
    let v = parse(String::from_utf8_lossy(&o.stdout).trim()).expect("JSON");
    let data = v.get("data").expect("data");
    let lim = |name: &str| {
        host(data, name)
            .and_then(|h| h.get("limits"))
            .map(ToString::to_string)
    };
    assert_eq!(
        lim("host-a"),
        Some(format!(
            r#"{{"five_hour":{{"used_percentage":12,"resets_at":{a}}},"seven_day":{{"used_percentage":81,"resets_at":{b}}}}}"#
        )),
        "{v}"
    );
    assert_eq!(
        lim("host-b"),
        Some("null".to_owned()),
        "an agent of before: {v}"
    );
    assert_eq!(lim("here"), Some("null".to_owned()), "no file here: {v}");
}

/// `config diff` (board 41): what the files say against what the running service runs; keys a popup reads when it opens are not the service's.
#[test]
fn diff_says_what_the_service_does_not_run_yet() {
    let Some(l) = Lab::new("cdiff", r#"{"interval_ms":500}"#) else {
        return;
    };
    let diff = || {
        let o = l
            .daneel(&["--json", "config", "diff"])
            .output()
            .expect("spawn");
        let text = String::from_utf8(o.stdout).expect("utf-8");
        (
            o.status.code(),
            parse(text.trim_end()).unwrap_or_else(|e| panic!("{e}: {text}")),
        )
    };
    let (rc, v) = diff();
    assert_eq!(
        (
            rc,
            v.get("error")
                .and_then(|e| e.get("code"))
                .and_then(Value::as_str)
        ),
        (Some(1), Some("no_service")),
        "{v}"
    );
    let s = l.service();
    l.wait("both hosts", served);
    let (rc, v) = diff();
    assert_eq!(
        (rc, v.get("data").map(Value::to_string).as_deref()),
        (Some(0), Some("[]")),
        "{v}"
    );

    let file = l.h.path("c/daneel/config.json");
    let good = std::fs::read_to_string(&file).expect("read");
    let changed = good.replacen(
        r#""interval_ms":500"#,
        r#""interval_ms":500,"timeout_ms":4000"#,
        1,
    );
    assert_ne!(good, changed);
    let changed = changed.replacen('{', r#"{"panel":{"preset":"vim"},"#, 1);
    std::fs::write(&file, &changed).expect("write");
    let (rc, v) = diff();
    assert_eq!(rc, Some(0), "{v}");
    assert_eq!(
        v.get("data").map(Value::to_string).as_deref(),
        Some(
            r#"[{"key":"poll.timeout_ms","running":5000,"configured":4000,"file":"config.json","apply":"reload"}]"#
        ),
        "{v}"
    );

    // A host added with nothing set, or taken away, is a change too (closing audit M2).
    std::fs::create_dir_all(l.h.path("c/daneel/config.d")).expect("mkdir");
    std::fs::write(l.h.path("c/daneel/config.d/more.toml"), "[hosts.host-z]\n").expect("write");
    let (_, v) = diff();
    let rows = v.get("data").map(Value::to_string).unwrap_or_default();
    assert!(rows.contains(r#"{"key":"hosts.host-z","running":"absent","configured":"present","file":"config.d/more.toml","apply":"reload"}"#), "{v}");
    // board 41: the rows are a table, each column under its own head
    let o = l.daneel(&["config", "diff"]).output().expect("spawn");
    let table = String::from_utf8(o.stdout).expect("utf-8");
    let at: Vec<usize> = table
        .lines()
        .filter(|r| r.starts_with("● "))
        .map(|r| r.rfind("reload").expect("apply"))
        .collect();
    assert!(at.len() == 2 && at[0] == at[1], "{table}");
    std::fs::remove_file(l.h.path("c/daneel/config.d/more.toml")).expect("rm");
    // board 41: since when it runs, as a time of this machine
    let o = l.daneel(&["config", "diff"]).output().expect("spawn");
    let text = String::from_utf8(o.stdout).expect("utf-8");
    let first = text.lines().next().unwrap_or("");
    let at = first
        .strip_prefix("configured, against the service that runs (since ")
        .and_then(|r| r.strip_suffix(')'));
    assert!(
        at.is_some_and(|t| t.len() == 5 && t.as_bytes()[2] == b':'),
        "{text}"
    );
    // A change says what the service runs until it reads the files again (board 41).
    let o = l
        .daneel(&["config", "set", "poll.timeout_ms", "3000"])
        .output()
        .expect("spawn");
    let said = String::from_utf8(o.stdout).expect("utf-8");
    assert_eq!(
        said,
        "local.toml changed · the service runs with 5000 until: daneel client reload\n"
    );
    // One that answers nothing to it is older than config diff.
    drop(s);
    let sock = l.h.runtime().join("daneel/s/client");
    let _ = std::fs::remove_file(&sock);
    let quiet = std::os::unix::net::UnixListener::bind(&sock).expect("bind");
    // As an older service does: it reads the line, knows no such verb, and closes.
    let t = std::thread::spawn(move || {
        let (peer, _) = quiet.accept().expect("accept");
        let mut line = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(&peer), &mut line).expect("read");
        assert_eq!(line, "config\n");
    });
    let (rc, v) = diff();
    t.join().expect("join");
    let e = v.get("error").expect("error");
    assert_eq!(rc, Some(1), "{v}");
    assert!(e.to_string().contains("older"), "{v}");
}

/// `client reload` restarts the user service with systemctl, which only reaches the bus of the runtime directory; without one (the lab, a machine
/// without a user service manager) it says what to do and runs nothing. A systemctl of the test's own stands in for the real one.
#[test]
fn reload_restarts_the_user_service_and_nothing_else() {
    let Some(l) = Lab::new("reload", r#"{"interval_ms":500}"#) else {
        return;
    };
    let service = l.service();
    l.wait("both hosts", served);
    let bin = l.h.path("fakebin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let said = l.h.path("systemctl.said");
    // What it ends with is in a file: systemctl gets no other environment than PATH, HOME and the runtime directory.
    let rc_file = bin.join("rc");
    let fake = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{s}'\nenv | sort >> '{s}'\nrc=$(cat '{r}')\n[ \"$rc\" = 0 ] || echo 'Unit daneel.service not found.' >&2\nexit \"$rc\"\n",
        s = said.display(),
        r = rc_file.display()
    );
    daneel_lab::write_program(&bin.join("systemctl"), &fake);
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let reload = |rc: &str| {
        std::fs::write(&rc_file, rc).expect("write");
        let o = l
            .daneel(&["--json", "client", "reload"])
            .env("PATH", &path)
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
            .output()
            .expect("spawn");
        let text = String::from_utf8(o.stdout).expect("utf-8");
        (
            o.status.code(),
            parse(text.trim_end()).unwrap_or_else(|e| panic!("{e}: {text}")),
        )
    };

    // No bus in the runtime directory: systemctl is not even run.
    let (rc, v) = reload("0");
    assert_eq!(rc, Some(1), "{v}");
    assert!(
        v.to_string().contains("no_service") && v.to_string().contains("daneel client run"),
        "{v}"
    );
    assert!(!said.exists());

    std::fs::write(l.h.runtime().join("bus"), "").expect("write");
    let (rc, v) = reload("0");
    assert_eq!(rc, Some(0), "{v}");
    let got = std::fs::read_to_string(&said).expect("read");
    // the unit's start counter, then the restart (main.rs `client_reload`): each with the same three variables, and no other command
    let seen: Vec<&str> = got
        .lines()
        .map(|l| l.split('=').next().unwrap_or(""))
        .filter(|k| !["PWD", "SHLVL", "_", "OLDPWD"].contains(k))
        .collect();
    let env = ["HOME", "PATH", "XDG_RUNTIME_DIR"];
    let mut want = vec!["--user reset-failed daneel.service"];
    want.extend(env);
    want.push("--user try-restart daneel.service");
    want.extend(env);
    assert_eq!(seen, want, "{got}");
    assert!(
        got.contains(&format!("XDG_RUNTIME_DIR={}\n", l.h.runtime().display())),
        "{got}"
    );

    std::fs::remove_file(&said).expect("rm");
    let (rc, v) = reload("5");
    assert_eq!(rc, Some(1), "{v}");
    assert!(
        v.to_string().contains("Unit daneel.service not found."),
        "{v}"
    );

    // With no service at all the unit is started: try-restart would leave it as it is.
    drop(service);
    std::fs::remove_file(&said).expect("rm");
    let (rc, v) = reload("5");
    assert_eq!(rc, Some(1), "{v}");
    let got = std::fs::read_to_string(&said).expect("read");
    assert!(got.contains("--user restart daneel.service\n"), "{got}");

    // A configuration that does not load is never restarted into (closing audit M3): systemctl is not run.
    std::fs::remove_file(&said).expect("rm");
    std::fs::write(l.h.path("c/daneel/local.toml"), "[poll]\ninterval_ms = 1\n").expect("write");
    let (rc, v) = reload("0");
    assert_eq!(rc, Some(1), "{v}");
    assert!(
        v.to_string().contains("config_invalid") && v.to_string().contains("nothing was restarted"),
        "{v}"
    );
    assert!(!said.exists());
}

/// Another machine's groups: the service learns from host-b's first answer that its agent offers snapshot4, asks it from then on, and `ls
/// --json` gives host-b's pane the group its own tmux holds; a name the bar's rule refuses is none. Negative: before the group is set, none.
#[test]
fn another_machines_group_comes_with_its_snapshot() {
    let Some(l) = Lab::new("grp4", r#"{"interval_ms":500}"#) else {
        return;
    };
    let _s = l.service();
    l.wait("both hosts", served);
    let group_of = |v: &Value, host: &str| -> Option<Option<String>> {
        let hosts = v.get("hosts")?.as_array()?;
        let h = hosts
            .iter()
            .find(|h| h.get("host").and_then(Value::as_str) == Some(host))?;
        let p = h.get("panes")?.as_array()?.first()?;
        Some(p.get("group").and_then(Value::as_str).map(str::to_owned))
    };
    let v = l.ls().1;
    assert_eq!(group_of(&v, "host-b"), Some(None), "none yet: {v}");
    l.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "ops"],
    );
    l.wait("host-b's group", |v| {
        group_of(v, "host-b") == Some(Some("ops".to_owned()))
    });
    // a name the bar would refuse is none: `#` is a format character there
    l.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "a#b"],
    );
    l.wait("a refused name read as none", |v| {
        group_of(v, "host-b") == Some(None)
    });
}

/// One session, one group on one screen: another machine's pane stands in `ls --json` under the group the person gave a view tab
/// here that shows it, over the group its own machine has (or none there); a view tab here of no group, or none, leaves that machine's word.
/// Negative: a view tab of another pane of host-b, in a group, changes nothing.
#[test]
fn a_view_tab_heres_group_is_its_sessions() {
    let Some(l) = Lab::with("grpview", r#"{"interval_ms":500}"#, &["host-c"], |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}"}}"#,
            h.path("host-c/tmux").display()
        )
    }) else {
        return;
    };
    let _s = l.service();
    let group_of = |v: &Value| -> Option<Option<String>> {
        let hosts = v.get("hosts")?.as_array()?;
        let h = hosts
            .iter()
            .find(|h| h.get("host").and_then(Value::as_str) == Some("host-b"))?;
        let p = h.get("panes")?.as_array()?.first()?;
        Some(p.get("group").and_then(Value::as_str).map(str::to_owned))
    };
    let at = l.h.tmux(
        "host-b",
        &[
            "display-message",
            "-p",
            "-t",
            "main:0",
            "#{pid}-#{start_time}/#{pane_id}",
        ],
    );
    let target = format!("host-b/{}", at.trim().replace('%', ""));
    l.h.tmux(
        "host-b",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "ops"],
    );
    l.wait("host-b's group", |v| {
        group_of(v) == Some(Some("ops".to_owned()))
    });
    l.h.tmux(
        "host-c",
        &["new-window", "-d", "-t", "main:", "-n", "view-b"],
    );
    daneel_lab::view_tab(|a| l.h.tmux("host-c", a), "main:view-b", &target);
    l.h.tmux(
        "host-c",
        &["new-window", "-d", "-t", "main:", "-n", "other"],
    );
    // the negative: a view of another pane of the same server
    let other = format!("{}/999", target.rsplit_once('/').expect("a key").0);
    daneel_lab::view_tab(|a| l.h.tmux("host-c", a), "main:other", &other);
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-w",
            "-t",
            "main:other",
            "@daneel_group",
            "elsewhere",
        ],
    );
    let (_, v) = l.ls();
    assert_eq!(
        group_of(&v),
        Some(Some("ops".to_owned())),
        "a view tab of none: {v}"
    );
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-w",
            "-t",
            "main:view-b",
            "@daneel_group",
            "web",
        ],
    );
    let (_, v) = l.ls();
    assert_eq!(
        group_of(&v),
        Some(Some("web".to_owned())),
        "the view tab's: {v}"
    );
    // two view tabs of one session in two groups: the first in the server's order, as the bar takes it
    l.h.tmux(
        "host-c",
        &["new-window", "-d", "-t", "main:", "-n", "view-c"],
    );
    daneel_lab::view_tab(|a| l.h.tmux("host-c", a), "main:view-c", &target);
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-w",
            "-t",
            "main:view-c",
            "@daneel_group",
            "zz",
        ],
    );
    let (_, v) = l.ls();
    assert_eq!(
        group_of(&v),
        Some(Some("web".to_owned())),
        "the first view tab's: {v}"
    );
    // the first a taken one (its group the name its machine gave, `@daneel_gtaken`): no person's word, so the second's is, as the bar's
    // first pass takes it (audit of view-group's fixes: ls took the first view tab's, taken or not)
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-w",
            "-t",
            "main:view-b",
            "@daneel_gtaken",
            "web",
        ],
    );
    let (_, v) = l.ls();
    assert_eq!(
        group_of(&v),
        Some(Some("zz".to_owned())),
        "the first person's word: {v}"
    );
    l.h.tmux(
        "host-c",
        &["set-option", "-wu", "-t", "main:view-b", "@daneel_gtaken"],
    );
    l.h.tmux("host-c", &["kill-window", "-t", "main:view-c"]);
    // taken out by a person (daneel group clear): none here, over host-b's ops
    let id = l.h.tmux(
        "host-c",
        &["display-message", "-p", "-t", "main:view-b", "#{window_id}"],
    );
    let o = l
        .daneel(&["group", "clear", id.trim()])
        .output()
        .expect("group clear");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(
        l.h.tmux(
            "host-c",
            &[
                "show-options",
                "-wqv",
                "-t",
                "main:view-b",
                "@daneel_gtaken"
            ]
        )
        .trim(),
        "-"
    );
    let (_, v) = l.ls();
    assert_eq!(group_of(&v), Some(None), "taken out by a person: {v}");
    // that mark gone (a tab of before): host-b's word again
    l.h.tmux(
        "host-c",
        &["set-option", "-wu", "-t", "main:view-b", "@daneel_gtaken"],
    );
    let (_, v) = l.ls();
    assert_eq!(
        group_of(&v),
        Some(Some("ops".to_owned())),
        "taken off here: {v}"
    );
    // host-b says none (snapshot4's null): the view tab's group stands over that too
    l.h.tmux(
        "host-b",
        &["set-option", "-wu", "-t", "main:0", "@daneel_group"],
    );
    l.wait("host-b says none", |v| group_of(v) == Some(None));
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-w",
            "-t",
            "main:view-b",
            "@daneel_group",
            "web",
        ],
    );
    let (_, v) = l.ls();
    assert_eq!(
        group_of(&v),
        Some(Some("web".to_owned())),
        "said none, the view tab's: {v}"
    );
}

/// This machine's own panes show the group its tmux holds now, not the one of a report up to a poll old (audit): set after the service has
/// learned snapshot4, it is in the next `ls` at once.
#[test]
fn this_machines_group_is_the_live_one() {
    let Some(l) = Lab::with("grplive", r#"{"interval_ms":1500}"#, &["host-c"], |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}"}}"#,
            h.path("host-c/tmux").display()
        )
    }) else {
        return;
    };
    let _s = l.service();
    let key = |v: &Value| -> Option<Option<String>> {
        let hosts = v.get("hosts")?.as_array()?;
        let h = hosts
            .iter()
            .find(|h| h.get("host").and_then(Value::as_str) == Some("host-c"))?;
        let p = h.get("panes")?.as_array()?.first()?;
        Some(p.get("group").and_then(Value::as_str).map(str::to_owned))
    };
    l.wait("this machine's pane, no group", |v| key(v) == Some(None));
    l.h.tmux(
        "host-c",
        &["set-option", "-w", "-t", "main:0", "@daneel_group", "ops"],
    );
    let (_, v) = l.ls();
    assert_eq!(key(&v), Some(Some("ops".to_owned())), "{v}");
}

/// A group follows its conversation after a restore, on this machine only. The restore set each group back by
/// session:index (here set by hand as it would, its mark too); the conversation's pane is now in another tab, as its agent's hook said later. The
/// service moves the group there and off the recorded place, once; it touches no other machine, no tab that has a group of its own, nothing for a
/// record of this same server or before the restore, nothing for an id the record does not have, and no correction twice; its log line has no
/// name. Each "nothing" is read after a barrier: a state set after the change, seen by `ls`, is a poll that came after it, and the correction runs
/// in the poll before its answer is kept.
#[test]
fn a_group_follows_its_conversation_after_a_restore() {
    let Some(l) = Lab::with(
        "gfollow",
        r#"{"interval_ms":500,"timeout_ms":600}"#,
        &["here"],
        |h| {
            format!(
                r#","self":{{"name":"here"}},"tmux":{{"socket":"{}","push":true}}"#,
                h.path("here/tmux").display()
            )
        },
    ) else {
        return;
    };
    let here = |args: &[&str]| l.h.tmux("here", args);
    for w in 1..=5 {
        here(&["new-window", "-d", "-t", &format!("main:{w}"), "/bin/sh"]);
    }
    let group = |host: &str, w: &str| {
        l.h.tmux(host, &["show-options", "-wqv", "-t", w, "@daneel_group"])
    };
    let set_group = |w: &str, name: &str| {
        here(&["set-option", "-w", "-t", w, "@daneel_group", name]);
    };
    let conversation = |host: &str, w: &str, id: &str| {
        l.h.tmux(host, &["set-option", "-p", "-t", w, "@claude_session", id]);
    };
    let (x, y, z, q) = (
        "0b1c2d3e-aaaa-4bbb-8ccc-000000000001",
        "0b1c2d3e-aaaa-4bbb-8ccc-000000000002",
        "0b1c2d3e-aaaa-4bbb-8ccc-000000000003",
        "0b1c2d3e-aaaa-4bbb-8ccc-000000000004",
    );
    let socket = here(&["display-message", "-p", "#{socket_path}"]);
    let o = Command::new("sh")
        .args(["-c", "printf %s \"$1\" | cksum", "sh", &socket])
        .output()
        .expect("cksum");
    let sum = String::from_utf8_lossy(&o.stdout);
    let record = l.h.path(&format!(
        "state/daneel/groups.{}",
        sum.split(' ').next().expect("a sum")
    ));
    std::fs::create_dir_all(record.parent().expect("a folder")).expect("mkdir");
    let running = here(&["display-message", "-p", "#{pid}-#{start_time}"]);
    // the restore as it leaves things: the groups at their recorded places, its mark
    set_group("main:1", "infra");
    set_group("main:2", "web");
    here(&["set-option", "-g", "@daneel_groups_restored", &running]);
    // x was at main:1 and is at main:3 now; y is on another machine only; z's tab has a group of the person's; q is in no record
    conversation("here", "main:3", x);
    conversation("host-b", "main:0", y);
    set_group("main:4", "mine");
    conversation("here", "main:4", z);
    conversation("here", "main:5", q);
    let lines = format!("main\t1\tinfra\tc:{x}\nmain\t2\tweb\tc:{y}\nmain\t6\tops\tc:{z}\n");
    let _service = l.service();
    let flip = std::cell::Cell::new(false);
    let barrier = || {
        let (set, want) = if flip.replace(!flip.get()) {
            ("done", "done")
        } else {
            ("ask", "blocked")
        };
        l.set_state("here", set);
        l.wait(want, |v| state(v, "here") == Some(want));
    };
    let unmoved = |why: &str| {
        assert_eq!(group("here", "main:3"), "", "{why}");
        assert_eq!(group("here", "main:1"), "infra", "{why}");
    };

    // a record of this same server: nothing
    std::fs::write(&record, format!("#\t{running}\n{lines}")).expect("record");
    barrier();
    unmoved("a record of this server");
    // a record of before, but this server has not restored groups (yet): nothing
    here(&["set-option", "-gu", "@daneel_groups_restored"]);
    std::fs::write(&record, format!("#\t1-1\n{lines}")).expect("record");
    barrier();
    unmoved("no restore yet");
    // restored: the group goes to the conversation's tab and off the recorded place
    here(&["set-option", "-g", "@daneel_groups_restored", &running]);
    daneel_lab::until(
        "infra on main:3",
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            let g = group("here", "main:3");
            if g == "infra" { Ok(()) } else { Err(g) }
        },
    );
    barrier();
    assert_eq!(group("here", "main:1"), "", "the recorded place keeps it");
    assert_eq!(
        group("here", "main:2"),
        "web",
        "another machine's pane moved it"
    );
    assert_eq!(group("here", "main:4"), "mine", "a group of the person's");
    assert_eq!(group("here", "main:5"), "", "an id of no record");
    assert_eq!(group("host-b", "main:0"), "", "another machine's tab");
    let log = std::fs::read_to_string(l.h.path("service.log")).expect("log");
    let said: Vec<&str> = log.lines().filter(|l| l.contains("group.follow")).collect();
    assert_eq!(said.len(), 1, "{log}");
    assert!(
        said[0].contains(r#""moved":1"#) && said[0].contains(r#""cleared":1"#),
        "{log}"
    );
    for name in ["infra", "web", "ops", "mine", x, "main"] {
        assert!(!said[0].contains(name), "{name} in {}", said[0]);
    }
    // the person's change after it is theirs, kept also when the record is read again: the tab taken out of the group, the old place given it
    here(&["set-option", "-w", "-u", "-t", "main:3", "@daneel_group"]);
    set_group("main:1", "infra");
    std::fs::write(&record, format!("#\t1-1\n{lines}\n")).expect("record");
    barrier();
    barrier();
    assert_eq!(group("here", "main:3"), "", "undone");
    assert_eq!(group("here", "main:1"), "infra", "undone");
    let log = std::fs::read_to_string(l.h.path("service.log")).expect("log");
    assert_eq!(log.matches("group.follow").count(), 1, "{log}");
}

/// The control sockets of the service's shared connections to a host.
fn control_sockets(l: &Lab, name: &str) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(l.h.runtime().join("daneel/c"))
        .expect("dir")
        .map(|e| e.expect("entry").path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|f| f.to_string_lossy().starts_with(&format!("{name}-")))
        })
        .collect()
}

/// The host's sshd reads its ForceCommand again for a new connection only, as sshd reads a key's options when a connection is authenticated.
fn force_command(l: &Lab, name: &str, from: &str, to: &str) {
    let f = l.h.path(name).join("sshd_config");
    let text = std::fs::read_to_string(&f).expect("sshd_config");
    assert_eq!(text.matches(from).count(), 1, "{from} in {text}");
    std::fs::write(&f, text.replace(from, to)).expect("write sshd_config");
}

/// The agent's version that answered the service's last poll of a host.
fn agent_of(v: &Value, name: &str) -> Option<String> {
    host(v, name)?.get("agent")?.as_str().map(str::to_owned)
}

/// What `daneel doctor --json` says of a host: the agent a new connection gets, and the one the service still polls when they differ.
fn doctor_of(l: &Lab, name: &str) -> (Option<String>, Value) {
    let o = l.daneel(&["--json", "doctor"]).output().expect("doctor");
    let v = parse(String::from_utf8(o.stdout).expect("utf-8").trim_end()).expect("JSON");
    let h = v
        .get("data")
        .and_then(|d| d.get("hosts"))
        .and_then(Value::as_array)
        .and_then(|a| {
            a.iter()
                .find(|h| h.get("host").and_then(Value::as_str) == Some(name))
                .cloned()
        })
        .expect("the host in doctor");
    (
        h.get("agent").and_then(Value::as_str).map(str::to_owned),
        h.get("service_agent").cloned().unwrap_or(Value::Null),
    )
}

/// Doctor says per machine whether its hooks report, from the service's last answer: host-a with two agents in front, one with a state and
/// one without, is "some" with a warning line; given a state too, "all", no line; host-b, its one agent with a state, "all", no line. Without the
/// service: cannot tell, each machine an info line. Negative: the line names host-a only.
#[test]
fn doctor_says_whether_each_machines_hooks_report() {
    let Some(l) = Lab::new("dhook", r#"{"interval_ms":500}"#) else {
        return;
    };
    let agent = l.h.as_agent("host-a", "sleep 600; true");
    l.h.tmux("host-a", &["respawn-pane", "-k", "-t", "main:0", &agent]);
    let b = l.h.tmux(
        "host-a",
        &[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            "main:",
            &agent,
        ],
    );
    let b = b.trim_end_matches('\n').to_owned();
    l.set_state("host-a", "idle");
    l.set_state("host-b", "idle");
    let hooks = |v: &Value, name: &str| -> Option<String> {
        v.get("data")?
            .get("hosts")?
            .as_array()?
            .iter()
            .find(|h| h.get("host").and_then(Value::as_str) == Some(name))?
            .get("hooks")?
            .get("report")?
            .as_str()
            .map(str::to_owned)
    };
    let doctor = || {
        let o = l.daneel(&["--json", "doctor"]).output().expect("doctor");
        parse(String::from_utf8(o.stdout).expect("utf-8").trim_end()).expect("JSON")
    };
    let text = || {
        String::from_utf8(l.daneel(&["doctor"]).output().expect("doctor").stdout).expect("utf-8")
    };
    let v = doctor();
    assert_eq!(hooks(&v, "host-a").as_deref(), Some("cannot_tell"), "{v}");
    let t = text();
    let none = "hooks: cannot tell (the service did not answer";
    assert!(
        t.contains(&format!("info  host-a: {none}"))
            && t.contains(&format!("info  host-b: {none}")),
        "{t}"
    );
    let _s = l.service();
    l.wait("both hosts", served);
    // the service answers ls only while every host is current: a poll that stalls between `served` and doctor's look leaves it silent, so
    // doctor is asked until it can tell (no wall-time verdict: the bound only ends the wait)
    let told = |what: &str| {
        daneel_lab::until(
            what,
            Duration::from_secs(15),
            Duration::from_millis(100),
            || {
                let v = doctor();
                let can = ["host-a", "host-b"]
                    .iter()
                    .all(|h| hooks(&v, h).is_some_and(|r| r != "cannot_tell"));
                if can { Ok(v) } else { Err(v.to_string()) }
            },
        )
    };
    let v = told("doctor tells by the service's answer");
    assert_eq!(hooks(&v, "host-a").as_deref(), Some("some"), "{v}");
    assert_eq!(hooks(&v, "host-b").as_deref(), Some("all"), "{v}");
    let t = daneel_lab::until(
        "doctor's line",
        Duration::from_secs(15),
        Duration::from_millis(100),
        || {
            let t = text();
            if t.contains("cannot tell") {
                Err(t)
            } else {
                Ok(t)
            }
        },
    );
    assert!(
        t.contains(
            "warn  host-a: hooks: 1 of its 2 agents say a state; the other 1 (claude) has none yet"
        ),
        "{t}"
    );
    assert!(!t.contains("host-b: hooks"), "{t}");
    l.h.tmux("host-a", &["set-option", "-p", "-t", &b, "@claude", "done"]);
    l.wait("host-a's second state", |v| {
        served(v)
            && host(v, "host-a")
                .is_some_and(|h| h.to_string().matches("\"why\":\"in_front\"").count() == 2)
    });
    let v = told("doctor tells again");
    assert_eq!(hooks(&v, "host-a").as_deref(), Some("all"), "{v}");
    let t = daneel_lab::until(
        "doctor without a hooks line",
        Duration::from_secs(15),
        Duration::from_millis(100),
        || {
            let t = text();
            if t.contains("hooks:") { Err(t) } else { Ok(t) }
        },
    );
    assert!(!t.contains("hooks:"), "no line when all report");
}

/// sshd reads a key's options, the forced command among them, when a connection is authenticated, and polls keep the service's shared connection
/// alive: after a deploy it went on with the agent of before (transport ssh.rs RENEW_AFTER). Here the forced command names another agent under a
/// live connection: polls keep the old one, the doctor (a new connection) gets the new one and says what the service still heard, and once the
/// connection is older than its greatest age (its socket's time set back) the next poll renews it.
#[test]
fn a_shared_connection_is_renewed_at_its_age() {
    let Some(l) = Lab::new("rn-a", r#"{"interval_ms":500}"#) else {
        return;
    };
    let _s = l.service();
    l.wait("both hosts", served);
    let before = agent_of(&l.ls().1, "host-a").expect("the agent's version");
    let d = l.h.path("host-a");
    std::fs::create_dir(d.join("bin2")).expect("mkdir bin2");
    let text = std::fs::read_to_string(d.join("bin/daneel-agent")).expect("the agent");
    assert_eq!(text.matches("\nDANEEL_AGENT_VERSION=0.0.0\n").count(), 1);
    daneel_lab::write_program(
        &d.join("bin2/daneel-agent"),
        &text.replace(
            "\nDANEEL_AGENT_VERSION=0.0.0\n",
            "\nDANEEL_AGENT_VERSION=9.9.9\n",
        ),
    );
    force_command(
        &l,
        "host-a",
        &format!("PATH={}/bin:", d.display()),
        &format!("PATH={}/bin2:", d.display()),
    );
    // polls go on over the live connection, with the agent it was given
    let n = l.calls("host-a");
    l.wait("two more polls", |_| l.calls("host-a") >= n + 2);
    assert_eq!(
        agent_of(&l.ls().1, "host-a").as_deref(),
        Some(before.as_str())
    );
    let (new, heard) = doctor_of(&l, "host-a");
    assert!(
        new.as_deref().is_some_and(|a| a.starts_with("9.9.9")),
        "{new:?}"
    );
    assert_eq!(heard.as_str(), Some(before.as_str()), "{heard}");
    let sockets = control_sockets(&l, "host-a");
    assert_eq!(sockets.len(), 1, "{sockets:?}");
    let old = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_secs()
        - 16 * 60;
    let o = Command::new("touch")
        .arg("-d")
        .arg(format!("@{old}"))
        .arg(&sockets[0])
        .output()
        .expect("touch");
    assert!(o.status.success(), "{o:?}");
    let took = l.wait("the renewed connection's agent", |v| {
        agent_of(v, "host-a").is_some_and(|a| a.starts_with("9.9.9")) && ok(v, "host-a")
    });
    eprintln!("renewed and answered within {took:?} at an interval of 500 ms");
    let (_, heard) = doctor_of(&l, "host-a");
    assert_eq!(heard, Value::Null, "{heard}");
}

/// A shared connection whose forced program is gone (a deploy collected it) is renewed within the same poll: the host is never down for it.
#[test]
fn a_shared_connection_whose_agent_is_gone_is_renewed_at_once() {
    let Some(l) = Lab::new("rn-g", r#"{"interval_ms":500}"#) else {
        return;
    };
    let _s = l.service();
    l.wait("both hosts", served);
    // the old connection must be a shared one, or this tests nothing (a long lab root once made the control dir too long: no sharing)
    assert_eq!(control_sockets(&l, "host-a").len(), 1);
    let d = l.h.path("host-a");
    std::fs::create_dir(d.join("bin2")).expect("mkdir bin2");
    std::fs::copy(d.join("bin/daneel-agent"), d.join("bin2/daneel-agent")).expect("copy the agent");
    force_command(
        &l,
        "host-a",
        &format!("PATH={}/bin:", d.display()),
        &format!("PATH={}/bin2:", d.display()),
    );
    std::fs::remove_file(d.join("bin/daneel-agent")).expect("take the old agent away");
    // every answer from now on: host-a ok, through the polls that find the old program gone and the new connection that follows
    let n = l.calls("host-a");
    let t = Instant::now();
    while l.calls("host-a") < n + 4 {
        let (_, v) = l.ls();
        assert!(ok(&v, "host-a"), "host-a down after its agent moved: {v}");
        assert!(t.elapsed() < Duration::from_secs(15), "no polls");
        std::thread::sleep(Duration::from_millis(50)); // sleep: between two looks at the service's answer
    }
}

/// The renewal at a missing agent is for a connection whose agent answered before and then went (a deploy): one renewal, then the host is down
/// as before. A host whose agent stays gone is not renewed at every poll: each renewal is two more ssh runs (`-O stop` and a new master), and
/// a host parked for a person was tried more than its rule allows (2026-12-27, the parked test red at 31 calls against 29).
#[test]
fn a_host_whose_agent_stays_gone_is_renewed_once() {
    let Some(l) = Lab::new("rn-o", r#"{"interval_ms":500}"#) else {
        return;
    };
    // every ssh with -O writes "<host> O" in the call log, which `calls` does not count
    let log = l.h.path("calls");
    let script = format!(
        "#!/bin/sh\n{USAGE_MARK}o=; for a; do [ \"$a\" = -O ] && o=' O'; done\nfor a; do case $a in host-?) echo \"$a$u$o\" >>'{}' ;; esac; done\nexec ssh \"$@\"\n",
        log.display()
    );
    daneel_lab::write_program(&l.h.path("ssh"), &script);
    let _s = l.service();
    l.wait("both hosts", served);
    assert_eq!(
        control_sockets(&l, "host-a").len(),
        1,
        "no shared connection: this tests nothing"
    );
    let stops = || {
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .filter(|l| *l == "host-a O")
            .count()
    };
    let before = stops();
    std::fs::remove_file(l.h.path("host-a/bin/daneel-agent"))
        .expect("take the agent away for good");
    l.wait("host-a down", |v| !ok(v, "host-a"));
    // Renewed on the way down: once, or twice when the usage thread's ask found the agent gone at the same moment as a poll. Once down, a
    // renewal needs a connection whose agent answered, and none has: no stop over the later failing polls (one each before the repair).
    assert!(
        stops() > before,
        "the connection whose agent answered was not renewed"
    );
    // one more call first: a renewal by the usage thread that saw the agent gone together with the poll has ended by then (the audit)
    let n = l.calls("host-a");
    l.wait("one more call", |_| l.calls("host-a") > n);
    let before = stops();
    // the polls of a host that is down, with the backoff's tries (reconnect.max_s defaults above this): some more failing polls
    let n = l.calls("host-a");
    let t = Instant::now();
    while l.calls("host-a") < n + 4 && t.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(100)); // sleep: between two looks at the call log
    }
    assert!(
        l.calls("host-a") >= n + 2,
        "too few polls to tell: {}",
        l.calls("host-a") - n
    );
    assert_eq!(
        stops(),
        before,
        "renewed again for an agent that stays gone"
    );
}

/// An agent that answers with an ERR line (here: its tmux frozen) is an agent that answered: a deploy that takes it away under that
/// connection still gets its renewal (the audit of the repair above: recording only good answers lost it).
#[test]
fn an_agent_that_answered_an_error_is_renewed_at_its_deploy() {
    // a host whose agent keeps failing is tried on the reconnect backoff: kept at its shortest (10 s), so that polls go on through the test
    let Some(l) = Lab::with("rn-e", r#"{"interval_ms":500}"#, &[], |_| {
        r#","reconnect":{"max_s":10}"#.to_owned()
    }) else {
        return;
    };
    let log = l.h.path("calls");
    let script = format!(
        "#!/bin/sh\n{USAGE_MARK}o=; for a; do [ \"$a\" = -O ] && o=' O'; done\nfor a; do case $a in host-?) echo \"$a$u$o\" >>'{}' ;; esac; done\nexec ssh \"$@\"\n",
        log.display()
    );
    daneel_lab::write_program(&l.h.path("ssh"), &script);
    // the agent's own wait for tmux (default 4 s) under the poll's: a frozen tmux is then the agent's ERR tmux_timeout, not a poll that ends
    force_command(
        &l,
        "host-a",
        "DANEEL_TMUX_SOCKET=",
        "DANEEL_TMUX_TIMEOUT=1 DANEEL_TMUX_SOCKET=",
    );
    let _s = l.service();
    l.wait("both hosts", served);
    assert_eq!(
        control_sockets(&l, "host-a").len(),
        1,
        "no shared connection: this tests nothing"
    );
    let stops = || {
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .filter(|l| *l == "host-a O")
            .count()
    };
    let _frozen = l.h.freeze_tmux("host-a");
    l.wait("host-a's agent answering ERR", |v| {
        host(v, "host-a")
            .and_then(|h| h.get("error"))
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
            .is_some_and(|m| m.contains("tmux_timeout"))
    });
    let quiet = stops();
    let n = l.calls("host-a");
    l.wait("two polls answered by the agent", |_| {
        l.calls("host-a") >= n + 2
    });
    // an agent that answers ERR is there: its connection is not renewed at every poll (each ERR was taken for a missing agent, 2026-12-27)
    assert_eq!(stops(), quiet, "renewed while its agent answered ERR");
    let before = stops();
    let d = l.h.path("host-a");
    std::fs::create_dir(d.join("bin2")).expect("mkdir bin2");
    std::fs::copy(d.join("bin/daneel-agent"), d.join("bin2/daneel-agent")).expect("copy the agent");
    force_command(
        &l,
        "host-a",
        &format!("PATH={}/bin:", d.display()),
        &format!("PATH={}/bin2:", d.display()),
    );
    std::fs::remove_file(d.join("bin/daneel-agent")).expect("take the old agent away");
    let t = Instant::now();
    // the next try comes within the backoff's 10 s at most
    while stops() == before && t.elapsed() < Duration::from_secs(25) {
        std::thread::sleep(Duration::from_millis(100)); // sleep: between two looks at the call log
    }
    assert!(
        stops() > before,
        "the connection whose agent answered an error was not renewed at its deploy"
    );
}

/// A call that ends badly gives the shared connection up without tearing it down: a poll running on it beside, as the usage ask beside the
/// polls, ends as it would. Before, a usage answer that timed out or was too large ran `-O exit`, which killed the poll in flight (a host
/// error, maybe a toast). Here host-a's usage answer is too large (the same path as a timeout, at a moment the test chooses) while a poll is
/// held on the connection.
#[test]
fn a_failed_call_beside_a_poll_leaves_the_poll_alone() {
    let Some(l) = Lab::new("giveup", r#"{"interval_ms":500,"timeout_ms":6000}"#) else {
        return;
    };
    let d = l.h.path("host-a");
    let (mark, held) = (d.join("usage-asked"), d.join("poll-held"));
    std::fs::create_dir(d.join("bin2")).expect("mkdir bin2");
    // usage: say so, wait (5 s at most) until a poll is held on the connection, then more than any answer may be; a snapshot asked after
    // the mark: says it is held, held 3 s, then answered. So a poll is surely on the connection when the usage call fails (audit: under load
    // the held poll could start after the flood, and the test pass without testing anything).
    let wrapper = format!(
        "#!/bin/sh\ncase \" $SSH_ORIGINAL_COMMAND \" in\n*' usage '* | *' usage2 '*) : >'{m}'; i=0; while [ ! -e '{h}' ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i + 1)); done; sleep 0.3; head -c 5000000 /dev/zero | tr '\\0' x; exit 0 ;;\n*' snapshot'*) [ -e '{m}' ] && : >'{h}' && sleep 3 ;;\nesac\nexec '{real}' \"$@\"\n",
        m = mark.display(),
        h = held.display(),
        real = d.join("bin/daneel-agent").display()
    );
    daneel_lab::write_program(&d.join("bin2/daneel-agent"), &wrapper);
    force_command(
        &l,
        "host-a",
        &format!("PATH={}/bin:", d.display()),
        &format!("PATH={}/bin2:", d.display()),
    );
    let _s = l.service();
    l.wait("both hosts", served);
    assert_eq!(
        control_sockets(&l, "host-a").len(),
        1,
        "no shared connection: this tests nothing"
    );
    let t = Instant::now();
    while !mark.exists() {
        assert!(
            t.elapsed() < Duration::from_secs(20),
            "the usage ask never came"
        );
        let (_, v) = l.ls();
        assert!(ok(&v, "host-a"), "{v}");
        std::thread::sleep(Duration::from_millis(50)); // sleep: between two looks
    }
    // the flood comes while a poll is held, and that poll ends 3 s after it began: host-a stays answered the whole time and after
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(6) {
        let (_, v) = l.ls();
        assert!(
            ok(&v, "host-a"),
            "host-a down beside a failed usage ask: {v}"
        );
        std::thread::sleep(Duration::from_millis(50)); // sleep: between two looks
    }
    assert!(
        held.exists(),
        "no poll was held beside the usage ask: this tested nothing"
    );
}

/// A stopped master whose last call never ends is ended once a call's deadline has passed: before, every timeout left one more ssh here and
/// one more sshd session on the host, for good (audit of the stop, measured: alive 42 s later). host-a's usage command never answers; the
/// call times out, the master is stopped, and its process is gone within the deadline and a little.
#[test]
fn a_stopped_connection_whose_call_never_ends_is_ended() {
    let Some(l) = Lab::new("stopend", r#"{"interval_ms":500,"timeout_ms":1500}"#) else {
        return;
    };
    let d = l.h.path("host-a");
    let mark = d.join("usage-asked");
    std::fs::create_dir(d.join("bin2")).expect("mkdir bin2");
    // usage: says so, then nothing for 30 s (its sshd session stays: the remote command is still there)
    let wrapper = format!(
        "#!/bin/sh\ncase \" $SSH_ORIGINAL_COMMAND \" in\n*' usage '* | *' usage2 '*) : >'{m}'; exec sleep 30 ;;\nesac\nexec '{real}' \"$@\"\n",
        m = mark.display(),
        real = d.join("bin/daneel-agent").display()
    );
    daneel_lab::write_program(&d.join("bin2/daneel-agent"), &wrapper);
    force_command(
        &l,
        "host-a",
        &format!("PATH={}/bin:", d.display()),
        &format!("PATH={}/bin2:", d.display()),
    );
    let _s = l.service();
    l.wait("both hosts", served);
    let sockets = control_sockets(&l, "host-a");
    assert_eq!(sockets.len(), 1, "no shared connection: this tests nothing");
    let said = Command::new("ssh")
        .args(["-F", "/dev/null", "-O", "check", "-S"])
        .arg(&sockets[0])
        .arg("x")
        .output()
        .expect("ssh -O check");
    let said = String::from_utf8_lossy(&said.stderr).into_owned();
    let pid = said
        .split("(pid=")
        .nth(1)
        .and_then(|s| s.split(')').next())
        .expect("the master's pid")
        .to_owned();
    let alive = || {
        Command::new("kill")
            .args(["-0", &pid])
            .output()
            .is_ok_and(|o| o.status.success())
    };
    let t = Instant::now();
    while !mark.exists() {
        assert!(
            t.elapsed() < Duration::from_secs(30),
            "the usage ask never came"
        );
        std::thread::sleep(Duration::from_millis(50)); // sleep: between two looks
    }
    // the call's deadline (1.5 s), then the stop, then the deadline and 2 s: gone well before the remote command ends at 30 s
    let t = Instant::now();
    while alive() {
        assert!(
            t.elapsed() < Duration::from_secs(12),
            "the stopped master {pid} still runs {:?} after the usage ask",
            t.elapsed()
        );
        std::thread::sleep(Duration::from_millis(100)); // sleep: between two looks
    }
}
