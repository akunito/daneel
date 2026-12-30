//! The ask inbox of the client service, `daneel asks`, `daneel wait` and `daneel review`: an ask stays until its pane no longer asks, across a
//! restart of the service, apart by machine; the wait returns, times out, refuses without a service; a review is kept from the reviewer's pane
//! only and shown labelled; and none of it ever reaches a pane's input.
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
use std::process::{Child, Output, Stdio};
use std::time::{Duration, Instant};
use support::*;

/// `daneel --json ARGS`: its exit code and envelope.
fn run(l: &Lab, args: &[&str]) -> (Option<i32>, Value) {
    let o = l
        .daneel(&[&["--json"], args].concat())
        .output()
        .expect("spawn");
    envelope(&o)
}

fn envelope(o: &Output) -> (Option<i32>, Value) {
    let text = String::from_utf8_lossy(&o.stdout);
    let v = parse(text.trim_end()).unwrap_or_else(|e| panic!("{e:?}: {text:?} {o:?}"));
    (o.status.code(), v)
}

fn asks(l: &Lab) -> Vec<Value> {
    let (rc, v) = run(l, &["asks"]);
    assert_eq!(rc, Some(0), "{v}");
    v.get("data")
        .and_then(|d| d.get("asks"))
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("{v}"))
        .to_vec()
}

fn field<'v>(a: &'v Value, k: &str) -> &'v Value {
    a.get(k).unwrap_or_else(|| panic!("no {k}: {a}"))
}

/// Polls `daneel asks` until `pred` holds; the list then.
#[track_caller]
fn wait_asks(l: &Lab, what: &str, pred: impl Fn(&[Value]) -> bool) -> Vec<Value> {
    daneel_lab::until(
        what,
        Duration::from_secs(15),
        Duration::from_millis(20),
        || {
            // a service that starts: no_service until it listens
            let (rc, v) = run(l, &["asks"]);
            let list = match (rc, v.get("data").and_then(|d| d.get("asks"))) {
                (Some(0), Some(Value::Array(a))) => a.clone(),
                _ => return Err(v.to_string()),
            };
            if pred(&list) {
                Ok(list)
            } else {
                Err(format!("{list:?}"))
            }
        },
    )
}

fn pane_id(l: &Lab, host: &str, target: &str) -> i64 {
    l.h.tmux(host, &["display-message", "-p", "-t", target, "#{pane_id}"])
        .trim_start_matches('%')
        .parse()
        .expect("pane id")
}

fn server(l: &Lab, host: &str) -> String {
    l.h.tmux(host, &["display-message", "-p", "#{pid}-#{start_time}"])
}

fn log_events(log: &str, ev: &str) -> Vec<Value> {
    log.lines()
        .map(|line| parse(line).expect("every line is JSON"))
        .filter(|v| v.get("ev").and_then(Value::as_str) == Some(ev))
        .collect()
}

/// A pane that asks opens an entry; one that works closes it; a restart of the service keeps what is open, with its number and time, also while
/// its host does not answer, and closes it at the first poll that shows it answered; a pane killed closes; two machines' asks are apart. The log
/// says each by host and pane number, never a name.
#[test]
fn an_ask_stays_until_its_pane_no_longer_asks() {
    let Some(l) = Lab::new("asks", r#"{"interval_ms":500,"timeout_ms":600}"#) else {
        return;
    };
    let canary = "ASKNAME-7f3c";
    l.h.tmux("host-a", &["rename-window", "-t", "main:0", canary]);
    l.h.tmux("host-b", &["rename-window", "-t", "main:0", canary]);
    let mut service = l.service();
    // each service writes its log anew
    let mut log = String::new();
    let keep_log = |log: &mut String| {
        log.push_str(&std::fs::read_to_string(l.h.path("service.log")).expect("log"));
    };
    l.wait("both hosts", served);
    assert!(asks(&l).is_empty());
    let a0 = pane_id(&l, "host-a", "main:0");
    l.set_state("host-a", "blocked:permission");
    let list = wait_asks(&l, "host-a's ask", |v| v.len() == 1);
    let a = list[0].clone();
    assert_eq!(field(&a, "host").as_str(), Some("host-a"), "{a}");
    assert_eq!(field(&a, "pane").as_i64(), Some(a0), "{a}");
    assert_eq!(field(&a, "kind").as_str(), Some("permission"), "{a}");
    assert_eq!(field(&a, "seen").as_bool(), Some(false), "{a}");
    assert_eq!(
        field(&a, "server").as_str(),
        Some(server(&l, "host-a").as_str())
    );
    // the other machine's ask is another entry, after it
    l.set_state("host-b", "ask");
    let list = wait_asks(&l, "both asks", |v| v.len() == 2);
    assert_eq!(field(&list[1], "host").as_str(), Some("host-b"), "{list:?}");
    assert_eq!(field(&list[1], "kind").as_str(), Some("other"), "{list:?}");
    assert_eq!(field(&list[0], "id"), field(&a, "id"), "{list:?}");
    // answered: host-a's closes, host-b's stays
    l.set_state("host-a", "busy");
    let list = wait_asks(&l, "host-a answered", |v| v.len() == 1);
    let b = list[0].clone();
    assert_eq!(field(&b, "host").as_str(), Some("host-b"), "{b}");

    // a restart keeps it: served from the file while host-b does not answer, the same number and time
    let file = l.h.path("state/daneel/asks");
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file)
            .expect("the file")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    // the file is written after the list shows the change (outside the inbox's lock): a kill now could leave host-a's closed ask in it, to
    // come back stale and close at the first poll (3 of 20 slow rounds, 2026-12-26). Here the kill waits for the write.
    daneel_lab::until(
        "host-a's ask out of the file",
        Duration::from_secs(5),
        Duration::from_millis(20),
        || {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            if text.contains("\thost-b\t") && !text.contains("\thost-a\t") {
                Ok(())
            } else {
                Err(text)
            }
        },
    );
    drop(service);
    keep_log(&mut log);
    let frozen = l.h.freeze_tmux("host-b");
    service = l.service();
    let list = wait_asks(&l, "the restored ask", |v| !v.is_empty());
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(field(&list[0], "stale").as_bool(), Some(true), "{list:?}");
    assert_eq!(field(&list[0], "answered_s"), &Value::Null, "{list:?}");
    // a plain wait does not take an ask of a host that has not answered
    let (rc, v) = run(&l, &["wait", "--timeout", "1"]);
    assert_eq!(rc, Some(124), "{v}");
    for k in [
        "id",
        "host",
        "server",
        "pane",
        "agent",
        "conversation",
        "kind",
        "since",
        "seen",
    ] {
        assert_eq!(
            field(&list[0], k),
            field(&b, k),
            "{k}: {list:?} against {b}"
        );
    }
    frozen.resume();
    l.wait("both hosts after the restart", served);
    let list = wait_asks(&l, "fresh again", |v| {
        v.len() == 1 && field(&v[0], "stale").as_bool() == Some(false)
    });
    assert_eq!(field(&list[0], "id"), field(&b, "id"));
    assert_eq!(field(&list[0], "since"), field(&b, "since"));
    // answered while no service ran: closed at the first poll
    drop(service);
    keep_log(&mut log);
    l.set_state("host-b", "done");
    service = l.service();
    wait_asks(&l, "closed after the restart", <[Value]>::is_empty);

    // a pane that is killed closes its ask
    let agent = l.h.as_agent("host-a", "sleep 600; true");
    let p = l.h.tmux(
        "host-a",
        &[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            "-n",
            canary,
            "-t",
            "main:",
            &agent,
        ],
    );
    l.h.tmux(
        "host-a",
        &["set-option", "-p", "-t", &p, "@claude", "blocked:question"],
    );
    let list = wait_asks(&l, "the second window's ask", |v| v.len() == 1);
    assert_eq!(field(&list[0], "kind").as_str(), Some("question"));
    l.h.tmux("host-a", &["kill-pane", "-t", &p]);
    wait_asks(&l, "the killed pane's ask closed", <[Value]>::is_empty);

    drop(service);
    keep_log(&mut log);
    let opened = log_events(&log, "ask.open");
    let closed = log_events(&log, "ask.close");
    let why: Vec<&str> = closed
        .iter()
        .filter_map(|v| v.get("k")?.get("why")?.as_str())
        .collect();
    assert_eq!(opened.len(), 3, "{opened:?}");
    assert_eq!(why, ["left", "left", "gone"], "{closed:?}");
    assert_eq!(log_events(&log, "ask.restored").len(), 2, "{log}");
    assert!(!log.contains(canary), "{log}");
    assert!(
        !std::fs::read_to_string(&file)
            .expect("file")
            .contains(canary)
    );
}

/// The pane shown on a client of its tmux (its session attached, its window current, the active pane) is seen; until then it is not.
#[test]
fn an_ask_shown_on_a_client_is_seen() {
    let Some(l) = Lab::new("askseen", r#"{"interval_ms":500}"#) else {
        return;
    };
    let _service = l.service();
    l.set_state("host-a", "ask");
    let list = wait_asks(&l, "the ask", |v| v.len() == 1);
    assert_eq!(field(&list[0], "seen").as_bool(), Some(false));
    // a client of host-a's server, in a window of host-b's (both the lab's)
    let sock = l.h.path("host-a/tmux");
    let attach = format!(
        "env -u TMUX tmux -S '{}' attach-session -t main",
        sock.display()
    );
    l.h.tmux("host-b", &["new-window", "-d", "-t", "main:", &attach]);
    daneel_lab::until(
        "a client on host-a",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let n = l.h.tmux("host-a", &["list-clients"]);
            if n.is_empty() {
                Err("none".to_owned())
            } else {
                Ok(())
            }
        },
    );
    wait_asks(&l, "seen", |v| {
        v.len() == 1 && field(&v[0], "seen").as_bool() == Some(true)
    });
    // detached again: it stays seen, also after the polls that saw it detached
    l.h.tmux("host-a", &["detach-client", "-s", "main"]);
    let calls = l.calls("host-a");
    daneel_lab::until(
        "two polls more",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || {
            if l.calls("host-a") >= calls + 2 {
                Ok(())
            } else {
                Err(String::new())
            }
        },
    );
    assert_eq!(l.h.tmux("host-a", &["list-clients"]), "");
    let list = asks(&l);
    assert_eq!(field(&list[0], "seen").as_bool(), Some(true), "{list:?}");
    // no tmux server there any more (tmux_down): the ask has ended, as `server`
    l.h.stop_tmux("host-a");
    wait_asks(&l, "closed with its server", <[Value]>::is_empty);
    let log = std::fs::read_to_string(l.h.path("service.log")).expect("log");
    let why: Vec<String> = log_events(&log, "ask.close")
        .iter()
        .filter_map(|v| Some(v.get("k")?.get("why")?.as_str()?.to_owned()))
        .collect();
    assert_eq!(why, ["server"], "{log}");
}

fn spawn_wait(l: &Lab, args: &[&str]) -> Child {
    l.daneel(&[&["--json", "wait"], args].concat())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn")
}

/// Waits for the child to end, at most `limit`; its output then.
#[track_caller]
fn ended(mut c: Child, limit: Duration) -> Output {
    let t = Instant::now();
    loop {
        if c.try_wait().expect("wait").is_some() {
            return c.wait_with_output().expect("output");
        }
        if t.elapsed() > limit {
            let _ = c.kill();
            panic!("still waiting after {limit:?}");
        }
        std::thread::sleep(Duration::from_millis(20)); // sleep: a poll of a child process
    }
}

/// `daneel wait`: refused at once without a service (exit 1, no_service); 124 when the time is up; returns when a pane asks, with it; `--new`
/// leaves an ask already open alone.
#[test]
fn wait_returns_when_a_pane_asks() {
    let Some(l) = Lab::new("askwait", r#"{"interval_ms":500}"#) else {
        return;
    };
    let t = Instant::now();
    let o = ended(spawn_wait(&l, &["--timeout", "30"]), Duration::from_secs(5));
    let (rc, v) = envelope(&o);
    assert_eq!(rc, Some(1), "{v}");
    assert_eq!(
        v.get("error")
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str),
        Some("no_service"),
        "{v}"
    );
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    let (rc, v) = run(&l, &["asks"]);
    assert_eq!(rc, Some(1), "{v}");

    let _service = l.service();
    l.wait("both hosts", served);
    let t = Instant::now();
    let (rc, v) = run(&l, &["wait", "--timeout", "1"]);
    let took = t.elapsed();
    assert_eq!(rc, Some(124), "{v}");
    assert_eq!(
        v.get("error")
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str),
        Some("timeout"),
        "{v}"
    );
    assert!(
        took >= Duration::from_secs(1) && took < Duration::from_millis(2500),
        "{took:?}"
    );

    let waiting = spawn_wait(&l, &["asks", "--timeout", "30"]);
    l.set_state("host-a", "blocked:permission");
    let (rc, v) = envelope(&ended(waiting, Duration::from_secs(15)));
    assert_eq!(rc, Some(0), "{v}");
    let got = v.get("data").and_then(|d| d.get("ask")).expect("ask");
    assert_eq!(field(got, "host").as_str(), Some("host-a"), "{v}");
    assert_eq!(field(got, "kind").as_str(), Some("permission"), "{v}");
    // the line without --json: host, server, pane, kind, age, seen
    let o = l.daneel(&["wait"]).output().expect("spawn");
    let line = String::from_utf8(o.stdout).expect("utf-8");
    let words: Vec<&str> = line.split_whitespace().collect();
    assert!(
        o.status.code() == Some(0)
            && words.len() == 8
            && words[0] == "host-a"
            && words[1] == server(&l, "host-a")
            && words[3] == "permission"
            && words[5] == "unseen"
            && words[6] == "fresh"
            && words[7] == "-",
        "{line:?}"
    );

    // --new: host-a's open ask is not new
    let (rc, v) = run(&l, &["wait", "--new", "--timeout", "1"]);
    assert_eq!(rc, Some(124), "{v}");
    let mut waiting = spawn_wait(&l, &["--new", "--timeout", "30"]);
    std::thread::sleep(Duration::from_millis(1200)); // sleep: that it keeps waiting through an open ask is what is tested
    assert!(
        waiting.try_wait().expect("wait").is_none(),
        "--new took the open ask"
    );
    l.set_state("host-b", "ask");
    let (rc, v) = envelope(&ended(waiting, Duration::from_secs(15)));
    assert_eq!(rc, Some(0), "{v}");
    let got = v.get("data").and_then(|d| d.get("ask")).expect("ask");
    assert_eq!(field(got, "host").as_str(), Some("host-b"), "{v}");
}

/// The hard limit: `daneel asks` and `daneel wait` only watch. A pane that asks, whose program takes every byte typed into it (raw, into a
/// file), gets none, its screen and history stay as they were, and its input is not turned off.
#[test]
fn asks_and_wait_never_touch_the_pane() {
    let Some(l) = Lab::new("asknotouch", r#"{"interval_ms":500}"#) else {
        return;
    };
    let typed = l.h.path("typed");
    let script = format!(
        "stty raw -echo; printf \"READY-1d\\n\"; cat >{}; true",
        typed.display()
    );
    let agent = l.h.as_agent("host-a", &script);
    let p = l.h.tmux(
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
    daneel_lab::until(
        "the pane ready",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let s = l.h.tmux("host-a", &["capture-pane", "-p", "-t", &p]);
            if s.contains("READY-1d") && typed.exists() {
                Ok(())
            } else {
                Err(s)
            }
        },
    );
    l.h.tmux(
        "host-a",
        &[
            "set-option",
            "-p",
            "-t",
            &p,
            "@claude",
            "blocked:permission",
        ],
    );
    let look = || {
        (
            l.h.tmux(
                "host-a",
                &["capture-pane", "-p", "-e", "-S", "-", "-E", "-", "-t", &p],
            ),
            l.h.tmux(
                "host-a",
                &[
                    "display-message",
                    "-p",
                    "-t",
                    &p,
                    "#{pane_input_off} #{history_size} #{cursor_x},#{cursor_y}",
                ],
            ),
        )
    };
    let before = look();
    assert!(before.1.starts_with("0 "), "{before:?}");
    let _service = l.service();
    wait_asks(&l, "the ask", |v| v.len() == 1);
    for args in [
        &["asks"][..],
        &["wait"],
        &["wait", "asks"],
        &["wait", "--timeout", "1"],
    ] {
        let (rc, v) = run(&l, args);
        assert_eq!(rc, Some(0), "{args:?}: {v}");
        let o = l.daneel(args).output().expect("spawn");
        assert_eq!(o.status.code(), Some(0), "{args:?}: {o:?}");
    }
    let (rc, _) = run(&l, &["wait", "--new", "--timeout", "1"]);
    assert_eq!(rc, Some(124));
    // two polls more of the service on top
    let calls = l.calls("host-a");
    daneel_lab::until(
        "two polls more",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || {
            if l.calls("host-a") >= calls + 2 {
                Ok(())
            } else {
                Err(String::new())
            }
        },
    );
    assert_eq!(look(), before);
    assert_eq!(
        std::fs::read(&typed).expect("typed"),
        b"",
        "something was typed into the pane"
    );
    // the negative: a key typed into the pane is seen by this test (here, from the test itself)
    l.h.press_when("host-a", &p, "READY-1d", &["-l", "z"]);
    daneel_lab::until(
        "the typed key in the file",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || match std::fs::read(&typed) {
            Ok(b) if b == b"z" => Ok(()),
            other => Err(format!("{other:?}")),
        },
    );
}

/// This machine is `host-c`: its asks are the ones the doubt reads.
fn with_this_machine(name: &str) -> Option<Lab> {
    Lab::with(name, r#"{"interval_ms":500}"#, &["host-c"], |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}}"#,
            h.path("host-c/tmux").display()
        )
    })
}

fn of_this_machine(list: &[Value]) -> Option<Value> {
    list.iter()
        .find(|a| field(a, "host").as_str() == Some("host-c"))
        .cloned()
}

/// After Esc on a permission prompt no hook fires and the state stays `ask`: an ask of this machine whose pane draws nothing for 10 s is
/// doubted. The replay: a pane in `ask` that prints a byte a second is never doubted, and `wait` takes it; quiet with no hook, it is doubted
/// (listed, `doubted` in the line, `wait` passes it over); printing again undoes it; the state leaving `ask` closes it.
#[test]
fn a_quiet_ask_of_this_machine_is_doubted() {
    let Some(l) = with_this_machine("askdoubt") else {
        return;
    };
    let flag = l.h.path("draws");
    std::fs::write(&flag, "").expect("flag");
    let script = format!(
        "while :; do if [ -e {} ]; then printf .; fi; sleep 1; done",
        flag.display()
    );
    let agent = l.h.as_agent("host-c", &script);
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
            &agent,
        ],
    );
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-p",
            "-t",
            &p,
            "@claude",
            "blocked:permission",
        ],
    );
    let _service = l.service();
    let doubted = |what: &str, want: bool, limit: u64| -> Duration {
        let t = Instant::now();
        daneel_lab::until(
            what,
            Duration::from_secs(limit),
            Duration::from_millis(100),
            || {
                let (rc, v) = run(&l, &["asks"]);
                let a = v
                    .get("data")
                    .and_then(|d| d.get("asks"))
                    .and_then(Value::as_array)
                    .and_then(of_this_machine);
                match (rc, a) {
                    (Some(0), Some(a)) if field(&a, "doubted").as_bool() == Some(want) => {
                        Ok(t.elapsed())
                    }
                    _ => Err(v.to_string()),
                }
            },
        )
    };
    doubted("this machine's ask", false, 15);
    // the negative: never doubted while it draws, past DOUBT_AFTER
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(13) {
        let a = of_this_machine(&asks(&l)).expect("the ask");
        assert_eq!(field(&a, "doubted").as_bool(), Some(false), "{a}");
        std::thread::sleep(Duration::from_millis(500)); // sleep: that it stays undoubted over time is what is tested
    }
    let (rc, v) = run(&l, &["wait", "--timeout", "5"]);
    assert_eq!(rc, Some(0), "{v}");
    // quiet, no hook: doubted after about 10 s of no output, not before 8
    std::fs::remove_file(&flag).expect("rm flag");
    let took = doubted("doubted", true, 30);
    assert!(took >= Duration::from_secs(8), "doubted after {took:?}");
    let line =
        String::from_utf8(l.daneel(&["asks"]).output().expect("spawn").stdout).expect("utf-8");
    let words: Vec<&str> = line
        .lines()
        .find(|w| w.starts_with("host-c "))
        .map(|w| w.split_whitespace().collect())
        .unwrap_or_default();
    assert_eq!(words.get(7), Some(&"doubted"), "{line:?}");
    let (rc, v) = run(&l, &["wait", "--timeout", "1"]);
    assert_eq!(rc, Some(124), "{v}");
    // it draws again: undoubted; the state leaves ask: closed
    std::fs::write(&flag, "").expect("flag");
    doubted("undoubted", false, 15);
    l.h.tmux("host-c", &["set-option", "-p", "-t", &p, "@claude", "busy"]);
    wait_asks(&l, "closed", |v| of_this_machine(v).is_none());
}

/// The reviewer's conversation (asks.reviewer) in these labs.
const REVIEWER: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";

/// `with_this_machine` with asks.reviewer set: host-c is this machine, whose panes the reviewer check reads.
fn with_reviewer(name: &str) -> Option<Lab> {
    Lab::with(name, r#"{"interval_ms":500}"#, &["host-c"], |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}},"asks":{{"reviewer":"{REVIEWER}"}}"#,
            h.path("host-c/tmux").display()
        )
    })
}

/// A pane of this machine (host-c) that carries `conversation` as its Claude session; its id. The window and its option in one tmux command,
/// at an index chosen before: a poll between two commands saw a plain pane, which a shell's caller is (a flaky reviewer check, re-audit).
fn conversation_pane(l: &Lab, conversation: &str) -> String {
    let at =
        l.h.tmux(
            "host-c",
            &["list-windows", "-t", "main", "-F", "#{window_index}"],
        )
        .lines()
        .filter_map(|i| i.trim().parse::<u32>().ok())
        .max()
        .map_or(1, |i| i + 1);
    let target = format!("main:{at}");
    l.h.tmux(
        "host-c",
        &[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            &target,
            "sleep 600",
            ";",
            "set-option",
            "-p",
            "-t",
            &target,
            "@claude_session",
            conversation,
        ],
    )
}

/// `daneel --json review ARGS` as run in `pane` of host-c (none: run outside tmux): exit code and envelope. Run by the pane itself, its
/// process respawned (`respawn-pane -k` keeps the pane's id and options, measured on 3.8a): the service checks that the pane is the asking
/// process's ancestor, by the socket's peer pid, so a CLI of the test's with the pane's $TMUX_PANE is refused (`review_as`).
fn review_from(l: &Lab, pane: Option<&str>, args: &[&str]) -> (Option<i32>, Value) {
    let Some(p) = pane else {
        return envelope(
            &l.daneel(&[&["--json", "review"], args].concat())
                .output()
                .expect("spawn"),
        );
    };
    let q = |a: &str| format!("'{}'", a.replace('\'', "'\\''"));
    let n = REVIEWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (out, rc) = (
        l.h.path(&format!("review-{n}.out")),
        l.h.path(&format!("review-{n}.rc")),
    );
    let cmd = format!(
        "cd /; env -i TMUX=\"$TMUX\" TMUX_PANE=\"$TMUX_PANE\" PATH={path} HOME={home} XDG_CONFIG_HOME={home}/c XDG_STATE_HOME={home}/state XDG_RUNTIME_DIR={run} TMUX_TMPDIR={run} CLAUDE_CONFIG_DIR={home}/.claude {bin} --json review {args} >{out} 2>&1; echo $? >{rc}.tmp; mv {rc}.tmp {rc}; exec sleep 600",
        path = q(&l.h.client_path().to_string_lossy()),
        home = q(&l.h.path("").to_string_lossy()),
        run = q(&l.h.runtime().to_string_lossy()),
        bin = q(env!("CARGO_BIN_EXE_daneel")),
        args = args.iter().map(|a| q(a)).collect::<Vec<_>>().join(" "),
        out = q(&out.to_string_lossy()),
        rc = q(&rc.to_string_lossy()),
    );
    l.h.tmux("host-c", &["respawn-pane", "-k", "-t", p, &cmd]);
    let code = daneel_lab::until(
        "the review in the pane ends",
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
    let o = Output {
        status: std::os::unix::process::ExitStatusExt::from_raw(code << 8),
        stdout: std::fs::read(&out).expect("the review's output"),
        stderr: Vec::new(),
    };
    envelope(&o)
}

static REVIEWS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// `daneel --json review ARGS` from the test's own process with `pane`'s $TMUX and $TMUX_PANE: what any process of the user could claim.
fn review_as(l: &Lab, pane: &str, args: &[&str]) -> (Option<i32>, Value) {
    let mut c = l.daneel(&[&["--json", "review"], args].concat());
    let pid = l.h.tmux("host-c", &["display-message", "-p", "#{pid}"]);
    c.env(
        "TMUX",
        format!("{},{pid},0", l.h.path("host-c/tmux").display()),
    )
    .env("TMUX_PANE", pane);
    envelope(&c.output().expect("spawn"))
}

fn code(v: &Value) -> Option<&str> {
    v.get("error")
        .and_then(|e| e.get("code"))
        .and_then(Value::as_str)
}

/// The panel of this lab in a window of host-b's tmux (a lab server; `env -u TMUX`, every folder the lab's), 160 columns wide: its window.
fn panel_window(l: &Lab) -> String {
    let root = l.h.path("");
    let cmd = format!(
        "cd /; env -u TMUX TZ=UTC PATH='{path}' HOME='{home}' XDG_CONFIG_HOME='{home}/c' XDG_STATE_HOME='{home}/state' XDG_DATA_HOME='{home}/data' XDG_CACHE_HOME='{home}/cache' XDG_RUNTIME_DIR='{run}' TMUX_TMPDIR='{run}' CLAUDE_CONFIG_DIR='{home}/.claude' '{bin}' panel; exec sleep 1000",
        path = l.h.client_path().to_string_lossy(),
        home = root.display(),
        run = l.h.runtime().display(),
        bin = env!("CARGO_BIN_EXE_daneel"),
    );
    let w = l.h.tmux(
        "host-b",
        &[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{window_id}",
            "-t",
            "main:",
            &cmd,
        ],
    );
    l.h.tmux(
        "host-b",
        &["resize-window", "-t", &w, "-x", "160", "-y", "30"],
    );
    w
}

/// The reviewer reviews an open ask: `daneel review` from its pane keeps it, `asks` (plain and `--json`) shows it labelled, the panel's row of
/// that ask says `review: …`, a restart of the service keeps it, and it ends with its ask. Negatives: a pane of another conversation and a
/// call outside tmux are refused (exit 5, not_reviewer), a pane with no open ask too (exit 6, no_ask), a hostile or long text (exit 2), and
/// none of them changes what is kept. The log says `ask.review` by host and pane, never the text.
#[test]
fn the_reviewer_reviews_an_open_ask() {
    let Some(l) = with_reviewer("askreview") else {
        return;
    };
    let reviewer = conversation_pane(&l, REVIEWER);
    let other = conversation_pane(&l, "2f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3");
    let a0 = pane_id(&l, "host-a", "main:0");
    // a short title that the shell's prompt does not set again: the row's words leave the review its room (the panel draws a review whole
    // or not at all; a title of the clone's path took it, 2026-12-26)
    l.h.tmux(
        "host-a",
        &["set-option", "-p", "-t", "main:0", "allow-set-title", "off"],
    );
    l.h.tmux("host-a", &["select-pane", "-t", "main:0", "-T", "t"]);
    l.set_state("host-a", "blocked:permission");
    let mut service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    wait_asks(&l, "host-a's ask", |v| {
        v.iter()
            .any(|a| field(a, "host").as_str() == Some("host-a"))
    });
    let a = a0.to_string();
    let text = "REVIEW-CANARY-5e: only reads the log, fine \u{2764}\u{fe0f}";
    // the negatives first: nothing is kept by any of them
    let (rc, v) = review_from(&l, Some(&other), &["host-a", &a, text]);
    assert_eq!((rc, code(&v)), (Some(5), Some("not_reviewer")), "{v}");
    let (rc, v) = review_from(&l, None, &["host-a", &a, text]);
    assert_eq!((rc, code(&v)), (Some(5), Some("not_reviewer")), "{v}");
    let b0 = pane_id(&l, "host-b", "main:0").to_string();
    let (rc, v) = review_from(&l, Some(&reviewer), &["host-b", &b0, text]);
    assert_eq!((rc, code(&v)), (Some(6), Some("no_ask")), "{v}");
    let hostile = "fine\u{1b}]52;c;cm0gLXJmIH4=\u{7}";
    let long = "a".repeat(201);
    for bad in [hostile, "a\u{202e}b", "two\nlines", long.as_str()] {
        let (rc, v) = review_from(&l, Some(&reviewer), &["host-a", &a, bad]);
        assert_eq!((rc, code(&v)), (Some(2), Some("usage")), "{bad:?}: {v}");
    }
    // the reviewer's $TMUX and $TMUX_PANE claimed by a process outside its pane (any process of the user could): refused by the asker's pid
    let (rc, v) = review_as(&l, &reviewer, &["host-a", &a, text]);
    assert_eq!((rc, code(&v)), (Some(5), Some("not_reviewer")), "{v}");
    assert!(v.to_string().contains("does not run in the pane"), "{v}");
    let host_a = |list: &[Value]| -> Value {
        list.iter()
            .find(|x| field(x, "host").as_str() == Some("host-a"))
            .cloned()
            .expect("host-a's ask")
    };
    assert_eq!(field(&host_a(&asks(&l)), "review"), &Value::Null);

    // the reviewer's pane: kept, and shown
    let (rc, v) = review_from(&l, Some(&reviewer), &["host-a", &format!("%{a}"), text]);
    assert_eq!(rc, Some(0), "{v}");
    let got = host_a(&asks(&l));
    assert_eq!(field(&got, "review").as_str(), Some(text), "{got}");
    let line =
        String::from_utf8(l.daneel(&["asks"]).output().expect("spawn").stdout).expect("utf-8");
    let line = line
        .lines()
        .find(|w| w.starts_with("host-a "))
        .unwrap_or_default()
        .to_owned();
    assert!(line.ends_with(&format!(" review: {text}")), "{line:?}");
    let window = panel_window(&l);
    let screen = || l.h.tmux("host-b", &["capture-pane", "-p", "-t", &window]);
    let shown = daneel_lab::until(
        "the panel's row with its review",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let t = screen();
            if t.contains("review: REVIEW-CANARY-5e") {
                Ok(t)
            } else {
                Err(t)
            }
        },
    );
    let row = shown
        .lines()
        .find(|r| r.contains("review: REVIEW-CANARY-5e"))
        .unwrap_or_default();
    assert!(
        row.contains("host-a") || row.contains("permission"),
        "{shown}"
    );

    // a restart keeps it (the inbox's file)
    drop(service);
    let mut log = std::fs::read_to_string(l.h.path("service.log")).expect("log");
    service = l.service();
    let got = wait_asks(&l, "the review after a restart", |v| {
        v.iter().any(|x| field(x, "review").as_str() == Some(text))
    });
    assert_eq!(field(&host_a(&got), "pane").as_i64(), Some(a0));
    // answered: the ask and its review are gone, from the list, the panel and the file
    l.set_state("host-a", "busy");
    wait_asks(&l, "host-a answered", |v| {
        !v.iter()
            .any(|x| field(x, "host").as_str() == Some("host-a"))
    });
    daneel_lab::until(
        "the panel without the review",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let t = screen();
            if t.contains("review:") {
                Err(t)
            } else {
                Ok(())
            }
        },
    );
    let file = l.h.path("state/daneel/asks");
    daneel_lab::until(
        "the review out of the file",
        Duration::from_secs(5),
        Duration::from_millis(20),
        || {
            let t = std::fs::read_to_string(&file).unwrap_or_default();
            if t.contains("REVIEW-CANARY") {
                Err(t)
            } else {
                Ok(())
            }
        },
    );
    // and a closed ask takes none
    let (rc, v) = review_from(&l, Some(&reviewer), &["host-a", &a, text]);
    assert_eq!((rc, code(&v)), (Some(6), Some("no_ask")), "{v}");
    drop(service);
    log.push_str(&std::fs::read_to_string(l.h.path("service.log")).expect("log"));
    let reviewed = log_events(&log, "ask.review");
    assert_eq!(reviewed.len(), 1, "{log}");
    let k = reviewed[0].get("k").expect("fields");
    assert_eq!(k.get("host").and_then(Value::as_str), Some("host-a"), "{k}");
    assert_eq!(
        k.get("pane").and_then(Value::as_str),
        Some(format!("%{a}").as_str()),
        "{k}"
    );
    for never in ["REVIEW-CANARY", "52;c;", "cm0gLXJmIH4"] {
        assert!(!log.contains(never), "{never} in the log: {log}");
    }
}

/// The hard limit, for the review: `daneel review` keeps a note in the service and reaches no pane. The asking pane's program takes every
/// byte typed into it (raw, into a file); after a review it got none, its screen and history are as they were. Negative: a key typed by the
/// test lands in the file.
#[test]
fn a_review_never_touches_the_pane() {
    let Some(l) = with_reviewer("askrevtouch") else {
        return;
    };
    let reviewer = conversation_pane(&l, REVIEWER);
    let typed = l.h.path("typed");
    let script = format!(
        "stty raw -echo; printf \"READY-2e\\n\"; cat >{}; true",
        typed.display()
    );
    let agent = l.h.as_agent("host-a", &script);
    let p = l.h.tmux(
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
    daneel_lab::until(
        "the pane ready",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let s = l.h.tmux("host-a", &["capture-pane", "-p", "-t", &p]);
            if s.contains("READY-2e") && typed.exists() {
                Ok(())
            } else {
                Err(s)
            }
        },
    );
    l.h.tmux(
        "host-a",
        &[
            "set-option",
            "-p",
            "-t",
            &p,
            "@claude",
            "blocked:permission",
        ],
    );
    let look = || {
        (
            l.h.tmux(
                "host-a",
                &["capture-pane", "-p", "-e", "-S", "-", "-E", "-", "-t", &p],
            ),
            l.h.tmux(
                "host-a",
                &[
                    "display-message",
                    "-p",
                    "-t",
                    &p,
                    "#{pane_input_off} #{history_size} #{cursor_x},#{cursor_y}",
                ],
            ),
        )
    };
    let before = look();
    let _service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    let n = p.trim_start_matches('%').to_owned();
    wait_asks(&l, "the ask", |v| {
        v.iter()
            .any(|a| field(a, "pane").as_i64().map(|x| x.to_string()) == Some(n.clone()))
    });
    // a review that reads like an answer, and one like a key: neither goes anywhere but the inbox
    for text in ["y", "1 yes, allow", "/exit"] {
        let (rc, v) = review_from(&l, Some(&reviewer), &["host-a", &n, text]);
        assert_eq!(rc, Some(0), "{text}: {v}");
    }
    let calls = l.calls("host-a");
    daneel_lab::until(
        "two polls more",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || {
            if l.calls("host-a") >= calls + 2 {
                Ok(())
            } else {
                Err(String::new())
            }
        },
    );
    assert_eq!(look(), before);
    assert_eq!(
        std::fs::read(&typed).expect("typed"),
        b"",
        "something was typed into the pane"
    );
    // the negative: a key typed into the pane is seen by this test
    l.h.press_when("host-a", &p, "READY-2e", &["-l", "z"]);
    daneel_lab::until(
        "the typed key in the file",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || match std::fs::read(&typed) {
            Ok(b) if b == b"z" => Ok(()),
            other => Err(format!("{other:?}")),
        },
    );
}

/// A Claude at a permission prompt redraws every second: a review of such a pane (the lab's printing fake, on this machine, where the output
/// counts are read too) stays poll after poll, until the ask closes.
#[test]
fn a_review_outlives_a_pane_that_redraws() {
    let Some(l) = with_reviewer("askrevdraw") else {
        return;
    };
    let reviewer = conversation_pane(&l, REVIEWER);
    let agent =
        l.h.as_agent("host-c", "while :; do printf .; sleep 1; done");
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
            &agent,
        ],
    );
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-p",
            "-t",
            &p,
            "@claude",
            "blocked:permission",
        ],
    );
    let _service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    let n = p.trim_start_matches('%').to_owned();
    let mine = |v: &[Value]| {
        v.iter()
            .find(|a| {
                field(a, "host").as_str() == Some("host-c")
                    && field(a, "pane").as_i64().map(|x| x.to_string()) == Some(n.clone())
            })
            .cloned()
    };
    wait_asks(&l, "the printing pane's ask", |v| mine(v).is_some());
    let (rc, v) = review_from(&l, Some(&reviewer), &["host-c", &n, "fine to allow"]);
    assert_eq!(rc, Some(0), "{v}");
    // five polls and more, the pane printing all along: the review is there at each look
    let count_before = l.h.tmux(
        "host-c",
        &[
            "display-message",
            "-p",
            "-t",
            &p,
            "#{pane_output_generation}",
        ],
    );
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(4) {
        let a = mine(&asks(&l)).expect("the ask");
        assert_eq!(
            field(&a, "review").as_str(),
            Some("fine to allow"),
            "after {:?}: {a}",
            t.elapsed()
        );
        std::thread::sleep(Duration::from_millis(250)); // sleep: that it stays over time is what is tested
    }
    let now = l.h.tmux(
        "host-c",
        &[
            "display-message",
            "-p",
            "-t",
            &p,
            "#{pane_output_generation}",
        ],
    );
    assert_ne!(count_before, now, "the pane did not print");
    // closed: gone with its ask
    l.h.tmux("host-c", &["set-option", "-p", "-t", &p, "@claude", "busy"]);
    wait_asks(&l, "closed", |v| mine(v).is_none());
}

/// `daneel --json ARGS` as run in `pane` of host-c (its `$TMUX` and `$TMUX_PANE`; none: outside tmux): exit code and envelope.
fn from_pane(l: &Lab, pane: Option<&str>, args: &[&str]) -> (Option<i32>, Value) {
    envelope(
        &in_pane(l, pane, &[&["--json"], args].concat())
            .output()
            .expect("spawn"),
    )
}

/// `daneel ARGS` with the environment of `pane` of host-c (none: outside tmux).
fn in_pane(l: &Lab, pane: Option<&str>, args: &[&str]) -> std::process::Command {
    let mut c = l.daneel(args);
    if let Some(p) = pane {
        let pid = l.h.tmux("host-c", &["display-message", "-p", "#{pid}"]);
        c.env(
            "TMUX",
            format!("{},{pid},0", l.h.path("host-c/tmux").display()),
        )
        .env("TMUX_PANE", p);
    }
    c
}

/// `daneel asks --json` from `pane`: the asks it lists and how many private ones it says.
fn asks_from(l: &Lab, pane: Option<&str>) -> (Vec<Value>, i64) {
    let (rc, v) = from_pane(l, pane, &["asks"]);
    assert_eq!(rc, Some(0), "{v}");
    let d = v.get("data").unwrap_or_else(|| panic!("{v}"));
    let list = d
        .get("asks")
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("{v}"));
    let private = d
        .get("private")
        .and_then(Value::as_i64)
        .unwrap_or_else(|| panic!("{v}"));
    (list.to_vec(), private)
}

fn hosts_of(list: &[Value]) -> Vec<String> {
    list.iter()
        .map(|a| field(a, "host").as_str().unwrap_or("").to_owned())
        .collect()
}

/// A pane of this machine (host-c) with no agent in it: the person's shell, which gets every ask.
fn shell_pane(l: &Lab) -> String {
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
            "sleep 600",
        ],
    )
}

/// `with_reviewer` with asks.private_groups too.
fn with_private_groups(name: &str, groups: &str) -> Option<Lab> {
    Lab::with(name, r#"{"interval_ms":500}"#, &["host-c"], |h| {
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":false}},"asks":{{"reviewer":"{REVIEWER}","private_groups":{groups}}}"#,
            h.path("host-c/tmux").display()
        )
    })
}

/// A private ask, by its window's group (asks.private_groups): the reviewer's `asks` lists the public one and says `1 private`, and nothing of
/// the private one (its host, pane, window name); outside tmux the same, and another agent's pane too, one known by its command alone as well;
/// the person's shell pane gets both. `review` of it is refused exactly as a
/// pane with no open ask is. The log names neither its host nor its pane. The negative first: before its group is set, the reviewer sees it.
#[test]
fn a_private_ask_is_withheld_from_the_reviewer() {
    let Some(l) = with_private_groups("askprivgroup", r#"["secret work"]"#) else {
        return;
    };
    let reviewer = conversation_pane(&l, REVIEWER);
    let person = shell_pane(&l);
    let canary = "PRIVNAME-3a";
    // a pane number that host-b's asking pane (main:0) does not have too
    l.h.tmux(
        "host-a",
        &[
            "new-window",
            "-d",
            "-t",
            "main:7",
            "-n",
            canary,
            "sleep 600",
        ],
    );
    let a0 = pane_id(&l, "host-a", "main:7").to_string();
    assert_ne!(a0, pane_id(&l, "host-b", "main:0").to_string());
    let a_server = server(&l, "host-a");
    let set = |state: &str| {
        l.h.tmux(
            "host-a",
            &["set-option", "-p", "-t", "main:7", "@claude", state],
        );
    };
    set("blocked:permission");
    l.set_state("host-b", "ask");
    let _service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    // nothing private yet: the reviewer sees both
    let both = daneel_lab::until(
        "both asks, for the reviewer",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let (list, private) = asks_from(&l, Some(&reviewer));
            if list.len() == 2 && private == 0 {
                Ok(list)
            } else {
                Err(format!("{list:?} {private}"))
            }
        },
    );
    let mut seen = hosts_of(&both);
    seen.sort();
    assert_eq!(seen, ["host-a", "host-b"]);
    // host-a's tab joins a private group: withheld from the next poll on
    l.h.tmux(
        "host-a",
        &[
            "set-option",
            "-w",
            "-t",
            "main:7",
            "@daneel_group",
            "secret work",
        ],
    );
    let (list, _) = daneel_lab::until(
        "host-a's ask withheld",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let (list, private) = asks_from(&l, Some(&reviewer));
            if private == 1 {
                Ok((list, private))
            } else {
                Err(format!("{list:?} {private}"))
            }
        },
    );
    assert_eq!(hosts_of(&list), ["host-b"]);
    let text = String::from_utf8(
        in_pane(&l, Some(&reviewer), &["asks"])
            .output()
            .expect("spawn")
            .stdout,
    )
    .expect("utf-8");
    assert_eq!(text.lines().count(), 2, "{text:?}");
    assert!(
        text.lines().next().unwrap_or("").starts_with("host-b "),
        "{text:?}"
    );
    assert_eq!(text.lines().nth(1), Some("1 private"), "{text:?}");
    for never in ["host-a", canary, &a_server, &format!(" {a0} ")] {
        assert!(!text.contains(never), "{never} in {text:?}");
    }
    let (rc, v) = from_pane(&l, Some(&reviewer), &["asks"]);
    assert_eq!(rc, Some(0));
    let json = v.to_string();
    assert!(!json.contains("host-a") && !json.contains(canary), "{json}");
    // outside tmux: it might be the reviewer
    let (list, private) = asks_from(&l, None);
    assert_eq!((hosts_of(&list), private), (vec!["host-b".to_owned()], 1));
    let plain =
        String::from_utf8(l.daneel(&["asks"]).output().expect("spawn").stdout).expect("utf-8");
    assert!(
        plain.ends_with("\n1 private\n") && !plain.contains("host-a"),
        "{plain:?}"
    );
    // another agent's pane: withheld too; and one whose command is an agent with no conversation yet, once a poll has seen it
    let agent = conversation_pane(&l, "3f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3");
    let (list, private) = asks_from(&l, Some(&agent));
    assert_eq!((hosts_of(&list), private), (vec!["host-b".to_owned()], 1));
    let starting = l.h.as_agent("host-c", "while :; do sleep 1; done");
    let fresh = l.h.tmux(
        "host-c",
        &[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            "main:",
            &starting,
        ],
    );
    daneel_lab::until(
        "the fresh agent's pane in a poll",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let (_, v) = l.ls();
            let seen = v
                .to_string()
                .contains(&format!("\"pane_id\":{}", fresh.trim_start_matches('%')));
            if seen { Ok(()) } else { Err(v.to_string()) }
        },
    );
    assert_eq!(
        l.h.tmux(
            "host-c",
            &[
                "display-message",
                "-p",
                "-t",
                &fresh,
                "#{pane_current_command} #{@claude_session}"
            ]
        ),
        "claude ",
        "an agent by its command, with no conversation"
    );
    let (list, private) = asks_from(&l, Some(&fresh));
    assert_eq!((hosts_of(&list), private), (vec!["host-b".to_owned()], 1));
    // the person's shell pane: both, nothing withheld
    let (list, private) = asks_from(&l, Some(&person));
    let mut seen = hosts_of(&list);
    seen.sort();
    assert_eq!(
        (seen, private),
        (vec!["host-a".to_owned(), "host-b".to_owned()], 0)
    );
    let theirs = String::from_utf8(
        in_pane(&l, Some(&person), &["asks"])
            .output()
            .expect("spawn")
            .stdout,
    )
    .expect("utf-8");
    assert!(!theirs.contains("private"), "{theirs:?}");
    // review of the private ask: what a pane with no open ask gets, word for word but its number
    let (rc, v) = review_from(&l, Some(&reviewer), &["host-a", &a0, "fine"]);
    assert_eq!((rc, code(&v)), (Some(6), Some("no_ask")), "{v}");
    let (rc2, v2) = review_from(&l, Some(&reviewer), &["host-a", "999", "fine"]);
    assert_eq!((rc2, code(&v2)), (Some(6), Some("no_ask")), "{v2}");
    let message = |v: &Value| {
        v.get("error")
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    assert_eq!(
        message(&v).replace(&a0, "N"),
        message(&v2).replace("999", "N")
    );
    // answered: it closes, unnamed in the log
    set("busy");
    daneel_lab::until(
        "host-a answered",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let (list, private) = asks_from(&l, Some(&person));
            if hosts_of(&list) == ["host-b"] && private == 0 {
                Ok(())
            } else {
                Err(format!("{list:?}"))
            }
        },
    );
    let log = std::fs::read_to_string(l.h.path("service.log")).expect("log");
    assert!(!log.contains(canary), "{log}");
    let closed: Vec<Value> = log_events(&log, "ask.close")
        .into_iter()
        .filter(|v| v.get("k").and_then(|k| k.get("private")).is_some())
        .collect();
    assert_eq!(closed.len(), 1, "{log}");
    let k = closed[0].get("k").expect("fields");
    assert!(k.get("host").is_none() && k.get("pane").is_none(), "{k}");
}

/// `wait` from the reviewer does not return when only a private ask opens (by a mark of its conversation, set by `daneel private`), and does
/// for a public one; the person's pane sees the private one meanwhile.
#[test]
fn wait_never_returns_a_private_ask_to_the_reviewer() {
    let Some(l) = with_private_groups("askprivwait", "[]") else {
        return;
    };
    let reviewer = conversation_pane(&l, REVIEWER);
    let person = shell_pane(&l);
    l.h.tmux(
        "host-a",
        &[
            "set-option",
            "-p",
            "-t",
            "main:0",
            "@claude_session",
            "c-priv-wait",
        ],
    );
    let a0 = pane_id(&l, "host-a", "main:0").to_string();
    let _service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    let (rc, v) = run(&l, &["private", "host-a", &server(&l, "host-a"), &a0, "on"]);
    assert_eq!(rc, Some(0), "{v}");
    assert_eq!(
        v.get("data")
            .and_then(|d| d.get("private"))
            .and_then(Value::as_str),
        Some("on"),
        "{v}"
    );
    let waiting = in_pane(&l, Some(&reviewer), &["--json", "wait", "--timeout", "30"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn");
    let mut waiting = waiting;
    l.set_state("host-a", "blocked:permission");
    daneel_lab::until(
        "the private ask, for the person",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let (list, _) = asks_from(&l, Some(&person));
            if hosts_of(&list) == ["host-a"] {
                Ok(())
            } else {
                Err(format!("{list:?}"))
            }
        },
    );
    std::thread::sleep(Duration::from_millis(1500)); // sleep: that the reviewer's wait goes on through the open private ask is what is tested
    assert!(
        waiting.try_wait().expect("wait").is_none(),
        "the reviewer's wait took the private ask"
    );
    assert_eq!(asks_from(&l, Some(&reviewer)), (Vec::new(), 1));
    l.set_state("host-b", "ask");
    let (rc, v) = envelope(&ended(waiting, Duration::from_secs(15)));
    assert_eq!(rc, Some(0), "{v}");
    let got = v.get("data").and_then(|d| d.get("ask")).expect("ask");
    assert_eq!(field(got, "host").as_str(), Some("host-b"), "{v}");
}

/// A mark survives a restart of the service (its file), and is taken off again; the tab menu's toggle (`daneel private @WINDOW`) marks a tab of
/// this machine by its active pane (here one with no conversation: by its window) and unmarks it.
#[test]
fn a_mark_survives_a_service_restart() {
    let Some(l) = with_private_groups("askprivmark", "[]") else {
        return;
    };
    let reviewer = conversation_pane(&l, REVIEWER);
    let shell = shell_pane(&l);
    l.h.tmux(
        "host-a",
        &[
            "set-option",
            "-p",
            "-t",
            "main:0",
            "@claude_session",
            "c-priv-mark",
        ],
    );
    let a0 = pane_id(&l, "host-a", "main:0").to_string();
    let a_server = server(&l, "host-a");
    l.set_state("host-a", "blocked:permission");
    let mut service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    let out = l
        .daneel(&["private", "host-a", &a_server, &a0, "on"])
        .output()
        .expect("spawn");
    let said = String::from_utf8(out.stdout).expect("utf-8");
    assert!(out.status.success() && said.contains("private"), "{said:?}");
    let file = l.h.path("state/daneel/private");
    let text = std::fs::read_to_string(&file).expect("the marks' file");
    let window = l.h.tmux(
        "host-a",
        &["display-message", "-p", "-t", "main:0", "#{window_id}"],
    );
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text:?}");
    assert_eq!(lines[0], "daneel-private 1");
    // the conversation's mark with the time a poll last showed it
    assert!(
        lines[1]
            .strip_prefix("c:c-priv-mark ")
            .is_some_and(|t| t.parse::<i64>().is_ok()),
        "{text:?}"
    );
    assert_eq!(
        lines[2],
        format!("w:host-a {a_server} {}", window.trim_start_matches('@'))
    );
    let withheld = |what: &str| {
        daneel_lab::until(
            what,
            Duration::from_secs(15),
            Duration::from_millis(50),
            || {
                let r = asks_from(&l, Some(&reviewer));
                if r == (Vec::new(), 1) {
                    Ok(())
                } else {
                    Err(format!("{r:?}"))
                }
            },
        );
    };
    withheld("host-a's ask withheld");
    // a new conversation in the marked tab (/clear, another agent): still withheld, by the tab's mark; then the first again
    let conversation = |id: &str| {
        l.h.tmux(
            "host-a",
            &["set-option", "-p", "-t", "main:0", "@claude_session", id],
        );
    };
    conversation("c-priv-mark-2");
    let calls = l.calls("host-a");
    daneel_lab::until(
        "two polls more",
        Duration::from_secs(10),
        Duration::from_millis(50),
        || {
            if l.calls("host-a") >= calls + 2 {
                Ok(())
            } else {
                Err(String::new())
            }
        },
    );
    let (list, _) = asks_from(&l, Some(&shell));
    assert_eq!(
        field(&list[0], "conversation").as_str(),
        Some("c-priv-mark-2"),
        "{list:?}"
    );
    assert_eq!(asks_from(&l, Some(&reviewer)), (Vec::new(), 1));
    conversation("c-priv-mark");
    drop(service);
    service = l.service();
    // from the file at once: the conversation is known before host-a answers again
    daneel_lab::until(
        "withheld after the restart",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || match from_pane(&l, Some(&reviewer), &["asks"]) {
            (Some(0), v) => {
                let d = v.get("data").expect("data");
                let n = d
                    .get("asks")
                    .and_then(Value::as_array)
                    .map_or(9, <[Value]>::len);
                let p = d.get("private").and_then(Value::as_i64);
                if n == 0 && p == Some(1) {
                    Ok(())
                } else {
                    Err(v.to_string())
                }
            }
            (_, v) => Err(v.to_string()),
        },
    );
    // a mark is set on what the service's latest answer shows: host-a's, after the restart
    l.wait("every host after the restart", |v| {
        served(v) && ok(v, "host-c")
    });
    let (rc, v) = from_pane(
        &l,
        Some(&shell),
        &["private", "host-a", &a_server, &a0, "off"],
    );
    assert_eq!(rc, Some(0), "{v}");
    assert_eq!(
        std::fs::read_to_string(&file).expect("file"),
        "daneel-private 1\n"
    );
    let (list, private) = asks_from(&l, Some(&reviewer));
    assert_eq!((hosts_of(&list), private), (vec!["host-a".to_owned()], 0));

    // the tab menu's toggle, on a tab of this machine whose pane has no conversation
    let w = l.h.tmux(
        "host-c",
        &[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{window_id}",
            "-t",
            "main:",
            "sleep 600",
        ],
    );
    let p =
        l.h.tmux("host-c", &["display-message", "-p", "-t", &w, "#{pane_id}"]);
    l.h.tmux(
        "host-c",
        &[
            "set-option",
            "-p",
            "-t",
            &p,
            "@claude",
            "blocked:permission",
        ],
    );
    let n = p.trim_start_matches('%').to_owned();
    daneel_lab::until(
        "host-c's ask",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let (list, _) = asks_from(&l, Some(&reviewer));
            if list
                .iter()
                .any(|a| field(a, "pane").as_i64().map(|x| x.to_string()) == Some(n.clone()))
            {
                Ok(())
            } else {
                Err(format!("{list:?}"))
            }
        },
    );
    let (rc, v) = from_pane(&l, Some(&shell), &["private", &w]);
    assert_eq!(rc, Some(0), "{v}");
    assert_eq!(
        v.get("data")
            .and_then(|d| d.get("private"))
            .and_then(Value::as_str),
        Some("on"),
        "{v}"
    );
    let text = std::fs::read_to_string(&file).expect("file");
    assert!(
        text.starts_with("daneel-private 1\nw:host-c ")
            && text.ends_with(&format!(" {}\n", w.trim_start_matches('@'))),
        "{text:?}"
    );
    assert_eq!(asks_from(&l, Some(&reviewer)).1, 1);
    let (rc, v) = from_pane(&l, Some(&shell), &["private", &w]);
    assert_eq!(rc, Some(0), "{v}");
    assert_eq!(
        v.get("data")
            .and_then(|d| d.get("private"))
            .and_then(Value::as_str),
        Some("off"),
        "{v}"
    );
    assert_eq!(asks_from(&l, Some(&reviewer)).1, 0);
    drop(service);
}

/// Only a shell's pane of this machine takes a mark off: the reviewer's off is refused (exit 7, `refused`) and the mark stays, its toggle of
/// the tab too; its `on` answers the same for a pane marked and not; the person's shell pane takes it off.
#[test]
fn only_a_shell_pane_takes_a_mark_off() {
    let Some(l) = with_private_groups("askprivoff", "[]") else {
        return;
    };
    let reviewer = conversation_pane(&l, REVIEWER);
    let shell = shell_pane(&l);
    let a0 = pane_id(&l, "host-a", "main:0").to_string();
    let a_server = server(&l, "host-a");
    l.h.tmux(
        "host-a",
        &[
            "set-option",
            "-p",
            "-t",
            "main:0",
            "@claude_session",
            "c-priv-off",
        ],
    );
    l.set_state("host-a", "blocked:permission");
    let _service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    daneel_lab::until(
        "host-a's ask",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let (list, _) = asks_from(&l, Some(&shell));
            if hosts_of(&list) == ["host-a"] {
                Ok(())
            } else {
                Err(format!("{list:?}"))
            }
        },
    );
    let on = ["private", "host-a", a_server.as_str(), a0.as_str(), "on"];
    let first = in_pane(&l, Some(&reviewer), &on).output().expect("spawn");
    let again = in_pane(&l, Some(&reviewer), &on).output().expect("spawn");
    assert!(first.status.success(), "{first:?}");
    assert_eq!(
        (first.status.code(), &first.stdout, &first.stderr),
        (again.status.code(), &again.stdout, &again.stderr),
        "on said something else for a pane already marked"
    );
    let file = l.h.path("state/daneel/private");
    let marked = std::fs::read_to_string(&file).expect("the marks' file");
    assert_eq!(asks_from(&l, Some(&reviewer)), (Vec::new(), 1));
    // the reviewer, and a caller outside tmux, may not take it off, nor toggle the tab: one refusal, nothing changes
    let w = l.h.tmux(
        "host-c",
        &["display-message", "-p", "-t", &reviewer, "#{window_id}"],
    );
    for (pane, args) in [
        (Some(reviewer.as_str()), vec!["private", "list"]),
        (None, vec!["private", "list"]),
        (
            Some(reviewer.as_str()),
            vec!["private", "off", "c:c-priv-off"],
        ),
        (
            Some(reviewer.as_str()),
            vec!["private", "host-a", a_server.as_str(), a0.as_str(), "off"],
        ),
        (
            None,
            vec!["private", "host-a", a_server.as_str(), a0.as_str(), "off"],
        ),
        (Some(reviewer.as_str()), vec!["private", w.as_str()]),
    ] {
        let (rc, v) = from_pane(&l, pane, &args);
        assert_eq!((rc, code(&v)), (Some(7), Some("refused")), "{args:?}: {v}");
    }
    assert_eq!(std::fs::read_to_string(&file).expect("file"), marked);
    assert_eq!(asks_from(&l, Some(&reviewer)), (Vec::new(), 1));
    // the person's shell pane takes it off
    let (rc, v) = from_pane(
        &l,
        Some(&shell),
        &["private", "host-a", &a_server, &a0, "off"],
    );
    assert_eq!(rc, Some(0), "{v}");
    let (list, private) = asks_from(&l, Some(&reviewer));
    assert_eq!((hosts_of(&list), private), (vec!["host-a".to_owned()], 0));
    // the shell's pane lists the marks and takes them off by their lines, as an ended conversation's would be
    let (rc, v) = from_pane(
        &l,
        Some(&reviewer),
        &["private", "host-a", &a_server, &a0, "on"],
    );
    assert_eq!(rc, Some(0), "{v}");
    let listing = in_pane(&l, Some(&shell), &["private", "list"])
        .output()
        .expect("spawn");
    let listed = String::from_utf8(listing.stdout).expect("utf-8");
    let window = l.h.tmux(
        "host-a",
        &["display-message", "-p", "-t", "main:0", "#{window_id}"],
    );
    let tab = format!("w:host-a {a_server} {}", window.trim_start_matches('@'));
    assert_eq!(listed, format!("c:c-priv-off\n{tab}\n"));
    for mark in ["c:c-priv-off", tab.as_str()] {
        let (rc, v) = from_pane(&l, Some(&shell), &["private", "off", mark]);
        assert_eq!(rc, Some(0), "{mark}: {v}");
    }
    let (rc, v) = from_pane(&l, Some(&shell), &["private", "off", "c:c-priv-off"]);
    assert_eq!((rc, code(&v)), (Some(2), Some("usage")), "{v}");
    let (rc, v) = from_pane(&l, Some(&shell), &["private", "list"]);
    assert_eq!(rc, Some(0), "{v}");
    assert_eq!(
        v.get("data")
            .and_then(|d| d.get("marks"))
            .and_then(Value::as_array)
            .map(<[Value]>::len),
        Some(0),
        "{v}"
    );
    // a change of the marks is logged without host, pane or id
    let log = std::fs::read_to_string(l.h.path("service.log")).expect("log");
    // every accepted on, the second on of the marked pane too
    let marked: Vec<Value> = log_events(&log, "private.marked");
    assert_eq!(marked.len(), 6, "{log}");
    for m in &marked {
        let k = m.get("k").expect("fields").to_string();
        assert!(
            !k.contains("host") && !k.contains(&a0) && !k.contains("pane") && !k.contains("c-priv"),
            "{k}"
        );
    }
}

fn error_code(v: &Value) -> Option<&str> {
    v.get("error")?.get("code")?.as_str()
}

fn reached(v: &Value) -> Option<&str> {
    v.get("data")?.get("state")?.as_str()
}

/// Until `ls` shows `host`'s pane `pane` in `state` (as `ls --json` names it: `busy` is `working`): the service has seen it.
#[track_caller]
fn seen_as(l: &Lab, host: &str, pane: i64, state: &str) {
    l.wait(&format!("{host} %{pane} {state}"), |v| {
        support::host(v, host)
            .and_then(|h| h.get("panes"))
            .and_then(Value::as_array)
            .is_some_and(|ps| {
                ps.iter().any(|p| {
                    p.get("pane_id").and_then(Value::as_i64) == Some(pane)
                        && p.get("state").and_then(Value::as_str) == Some(state)
                })
            })
    });
}

/// `daneel wait done` and `wait state --until`: refused at once without a service (1), on a wrong word, pane or server (2); at once when the
/// pane is already there; otherwise it ends within a poll after the agent's hook says done (asked every 500 ms, the poll 500 ms here), with the
/// state, as a line too; 124 when the time is up.
#[test]
fn wait_done_ends_within_a_poll_of_the_agents_done() {
    let Some(l) = Lab::new("waitdone", r#"{"interval_ms":500,"timeout_ms":600}"#) else {
        return;
    };
    let p = pane_id(&l, "host-a", "main:0").to_string();
    let s = server(&l, "host-a");
    let (rc, v) = run(&l, &["wait", "done", "host-a", &s, &p, "--timeout", "30"]);
    assert_eq!((rc, error_code(&v)), (Some(1), Some("no_service")), "{v}");
    for args in [
        &["wait", "state", "host-a", &s, &p, "--until", "quiet"][..],
        &["wait", "state", "host-a", &s, &p, "--until", "done,"],
        &["wait", "state", "host-a", &s, &p, "--until", "doubted"],
        &["wait", "state", "host-a", &s, &p],
        &["wait", "done", "host-a", &s, &p, "--until", "done"],
        &["wait", "done", "host-a", &s, "x"],
        &["wait", "done", "host-a", "42", &p],
        &["wait", "done", "host-z", &s, &p],
        &["wait", "done", "host-a", &s],
        &["wait", "done", "host-a", &s, &p, "--new"],
    ] {
        let (rc, v) = run(&l, args);
        assert_eq!(
            (rc, error_code(&v)),
            (Some(2), Some("usage")),
            "{args:?}: {v}"
        );
    }
    let _service = l.service();
    l.wait("both hosts", served);
    let pane: i64 = p.parse().expect("pane");
    l.set_state("host-a", "busy");
    seen_as(&l, "host-a", pane, "working");
    // already there: at the first poll that started after the wait began (500 ms, its ssh at most 600), one step of the wait after it
    let t = Instant::now();
    let (rc, v) = run(
        &l,
        &[
            "wait",
            "state",
            "host-a",
            &s,
            &format!("%{p}"),
            "--until",
            "done,busy",
        ],
    );
    assert_eq!((rc, reached(&v)), (Some(0), Some("busy")), "{v}");
    assert!(
        t.elapsed() < Duration::from_millis(2600),
        "{:?}",
        t.elapsed()
    );
    // the time up
    let t = Instant::now();
    let (rc, v) = run(&l, &["wait", "done", "host-a", &s, &p, "--timeout", "1"]);
    let took = t.elapsed();
    assert_eq!((rc, error_code(&v)), (Some(124), Some("timeout")), "{v}");
    assert!(
        took >= Duration::from_secs(1) && took < Duration::from_millis(2500),
        "{took:?}"
    );
    // it waits through busy, and ends within a poll of done
    let mut waiting = spawn_wait(&l, &["done", "host-a", &s, &p, "--timeout", "30"]);
    std::thread::sleep(Duration::from_millis(1200)); // sleep: that it keeps waiting while the pane works is what is tested
    assert!(
        waiting.try_wait().expect("wait").is_none(),
        "it ended while the pane worked"
    );
    let set = Instant::now();
    l.set_state("host-a", "done");
    let o = ended(waiting, Duration::from_secs(15));
    let took = set.elapsed();
    let (rc, v) = envelope(&o);
    assert_eq!((rc, reached(&v)), (Some(0), Some("done")), "{v}");
    assert_eq!(
        field(v.get("data").expect("data"), "pane").as_i64(),
        Some(pane),
        "{v}"
    );
    assert_eq!(
        field(v.get("data").expect("data"), "server").as_str(),
        Some(s.as_str()),
        "{v}"
    );
    // the service's poll (500 ms, its ssh at most 600) and one ask of the wait (500 ms) after it, and the processes' start and end
    assert!(took < Duration::from_millis(2600), "{took:?}");
    // the line without --json
    let o = l
        .daneel(&["wait", "done", "host-a", &s, &p])
        .output()
        .expect("spawn");
    assert_eq!(
        (o.status.code(), o.stdout.as_slice()),
        (Some(0), &b"done\n"[..]),
        "{o:?}"
    );
    // an ask is `asks`, whatever its kind; error by its word
    l.set_state("host-a", "blocked:question");
    let (rc, v) = run(
        &l,
        &[
            "wait",
            "state",
            "host-a",
            &s,
            &p,
            "--until",
            "asks",
            "--timeout",
            "15",
        ],
    );
    assert_eq!((rc, reached(&v)), (Some(0), Some("asks")), "{v}");
    l.set_state("host-a", "error");
    let (rc, v) = run(
        &l,
        &[
            "wait",
            "state",
            "host-a",
            &s,
            &p,
            "--until",
            "done,error",
            "--timeout",
            "15",
        ],
    );
    assert_eq!((rc, reached(&v)), (Some(0), Some("error")), "{v}");
}

/// The negative: a pane whose agent prints, then goes quiet with its hook saying busy, is never done (nor idle): only the agent's own state
/// counts, never quiet output. Polls every 4 s, so the stale rule is 12 s: at 500 ms (5 s) one round of 20 under load got exit 8 at the last
/// wait, its host unanswered for 5 s (slow rounds of 2026-12-27), and that is the product right, not what this test is about.
#[test]
fn a_quiet_pane_is_never_done() {
    let Some(l) = Lab::new("waitquiet", r#"{"interval_ms":4000}"#) else {
        return;
    };
    let agent =
        l.h.as_agent("host-a", "printf 'QUIET-4e\\n'; sleep 600; true");
    let p = l.h.tmux(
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
    l.h.tmux("host-a", &["set-option", "-p", "-t", &p, "@claude", "busy"]);
    let s = server(&l, "host-a");
    let _service = l.service();
    let pane: i64 = p.trim_start_matches('%').parse().expect("pane");
    seen_as(&l, "host-a", pane, "working");
    // two polls of 4 s that started after the wait began; idle,done holds wherever done alone would
    let (rc, v) = run(
        &l,
        &[
            "wait",
            "state",
            "host-a",
            &s,
            &p,
            "--until",
            "idle,done",
            "--timeout",
            "9",
        ],
    );
    assert_eq!((rc, error_code(&v)), (Some(124), Some("timeout")), "{v}");
    assert!(
        l.h.tmux("host-a", &["capture-pane", "-p", "-t", &p])
            .contains("QUIET-4e")
    );
    // the same pane's hook saying done ends it: the wait above was on the right pane
    l.h.tmux("host-a", &["set-option", "-p", "-t", &p, "@claude", "done"]);
    let (rc, v) = run(&l, &["wait", "done", "host-a", &s, &p, "--timeout", "15"]);
    assert_eq!((rc, reached(&v)), (Some(0), Some("done")), "{v}");
}

/// Exit 8 (`not_known`), never 0: a server that was never the host's; the pane closes; the pane's host goes silent (its tmux server frozen:
/// stale after 5 s at this poll), also for a wait begun after; its tmux server is another one (stopped and started again).
#[test]
fn wait_state_is_not_known_when_its_pane_cannot_be() {
    let Some(l) = Lab::new("waitgone", r#"{"interval_ms":500,"timeout_ms":600}"#) else {
        return;
    };
    let agent = l.h.as_agent("host-a", "sleep 600; true");
    let p = l.h.tmux(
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
    l.h.tmux("host-a", &["set-option", "-p", "-t", &p, "@claude", "busy"]);
    let s = server(&l, "host-a");
    let _service = l.service();
    l.wait("both hosts", served);
    let not_known = |o: &Output, what: &str| {
        let (rc, v) = envelope(o);
        assert_eq!(
            (rc, error_code(&v)),
            (Some(8), Some("not_known")),
            "{what}: {v}"
        );
    };
    // never the host's server
    let (rc, v) = run(
        &l,
        &["wait", "done", "host-a", "1-2", &p, "--timeout", "15"],
    );
    assert_eq!((rc, error_code(&v)), (Some(8), Some("not_known")), "{v}");
    // the pane closes
    let waiting = spawn_wait(&l, &["done", "host-a", &s, &p, "--timeout", "30"]);
    std::thread::sleep(Duration::from_millis(800)); // sleep: the wait is asking the service when the pane goes
    l.h.tmux("host-a", &["kill-pane", "-t", &p]);
    not_known(&ended(waiting, Duration::from_secs(10)), "closed");
    // the host goes silent: not known within the stale rule, not before it
    let b = pane_id(&l, "host-b", "main:0").to_string();
    let sb = server(&l, "host-b");
    l.set_state("host-b", "busy");
    seen_as(&l, "host-b", b.parse().expect("pane"), "working");
    let waiting = spawn_wait(&l, &["done", "host-b", &sb, &b, "--timeout", "60"]);
    std::thread::sleep(Duration::from_millis(800)); // sleep: the wait is asking the service when the host goes silent
    let frozen = l.h.freeze_tmux("host-b");
    let t = Instant::now();
    not_known(&ended(waiting, Duration::from_secs(20)), "silent");
    assert!(t.elapsed() >= Duration::from_secs(4), "{:?}", t.elapsed());
    let (rc, v) = run(&l, &["wait", "done", "host-b", &sb, &b, "--timeout", "15"]);
    assert_eq!((rc, error_code(&v)), (Some(8), Some("not_known")), "{v}");
    frozen.resume();
    l.wait("host-b back", served);
    // another tmux server
    let a = pane_id(&l, "host-a", "main:0").to_string();
    l.set_state("host-a", "busy");
    let waiting = spawn_wait(&l, &["done", "host-a", &s, &a, "--timeout", "30"]);
    std::thread::sleep(Duration::from_millis(800)); // sleep: the wait is asking the service when the server goes
    l.h.stop_tmux("host-a");
    l.h.start_tmux("host-a");
    not_known(&ended(waiting, Duration::from_secs(10)), "server");
    assert_ne!(s, server(&l, "host-a"));
}

/// The audit's false done: right after a prompt the service still holds last turn's answer, `done`, fresh by the stale rule until its next
/// poll (3 s here). A `wait done` begun then, the pane busy again, takes no state from that answer: only from a poll that started after the
/// wait began. It ends when done is set again, by the first poll that starts after that, counted in the call log, not by the clock: under
/// load one round of 20 took 7.55 s from the set to the end (slow rounds of 2026-12-27), and a poll's ssh then runs to its timeout (the
/// default 5 s here, so that a slow one is not a failure either).
#[test]
fn a_wait_right_after_a_prompt_never_takes_last_turns_done() {
    let Some(l) = Lab::new("waitprompt", r#"{"interval_ms":3000}"#) else {
        return;
    };
    let p = pane_id(&l, "host-a", "main:0").to_string();
    let pane: i64 = p.parse().expect("pane");
    let s = server(&l, "host-a");
    l.set_state("host-a", "done");
    let _service = l.service();
    // just after the poll that saw it
    seen_as(&l, "host-a", pane, "done");
    // the prompt: the agent works again; the service's answer says done until its next poll
    l.set_state("host-a", "busy");
    let mut waiting = spawn_wait(&l, &["done", "host-a", &s, &p, "--timeout", "30"]);
    std::thread::sleep(Duration::from_millis(4000)); // sleep: past the next poll, that it keeps waiting through last turn's done is what is tested
    if waiting.try_wait().expect("wait").is_some() {
        let o = waiting.wait_with_output().expect("output");
        panic!("the wait took last turn's done: {:?}", envelope(&o));
    }
    let polls = l.calls("host-a");
    l.set_state("host-a", "done");
    let o = ended(waiting, Duration::from_secs(25));
    let (rc, v) = envelope(&o);
    assert_eq!((rc, reached(&v)), (Some(0), Some("done")), "{v}");
    // the poll that starts after the set (one under way at the set may read it too), and one more for the one under way that did not
    let after = l.calls("host-a") - polls;
    assert!((1..=2).contains(&after), "{after} polls after the set");
}

/// Least data: with panel.ask_text off the service asks no host for `snapshot5` or `snapshot7`, though its agent offers them, so no question's text leaves that
/// host; on, it asks it. A change of the setting counts from the next poll, with no restart. The stand-in is the service's ssh program, which
/// writes down each call's words.
#[test]
fn questions_are_asked_for_only_with_the_setting() {
    const ON: &str = r#","panel":{"ask_text":true}"#;
    let Some(l) = Lab::new("askv", r#"{"interval_ms":500}"#) else {
        return;
    };
    let verbs = l.h.path("verbs");
    daneel_lab::write_program(
        &l.h.path("ssh"),
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >>'{}'\nexec ssh \"$@\"\n",
            verbs.display()
        ),
    );
    let file = l.h.path("c/daneel/config.json");
    let off = std::fs::read_to_string(&file).expect("read");
    let on = off.replacen(r#","ssh""#, &format!(r#"{ON},"ssh""#), 1);
    assert_ne!(on, off);
    // renamed over it, as an editor and `daneel config set` do
    let write = |text: &str| {
        let new = l.h.path("c/daneel/.new");
        std::fs::write(&new, text).expect("write");
        std::fs::rename(&new, &file).expect("rename");
    };
    let asked = || -> Vec<String> {
        std::fs::read_to_string(&verbs)
            .unwrap_or_default()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| w.starts_with("snapshot"))
            .map(str::to_owned)
            .collect()
    };
    // eight polls (both hosts') in a row with `verb`, after `from`
    let settled = |from: usize, verb: &str| {
        daneel_lab::until(
            verb,
            Duration::from_secs(15),
            Duration::from_millis(20),
            || {
                let a = asked();
                match a.iter().skip(from).rposition(|v| v != verb) {
                    None if a.len() >= from + 8 => Ok(()),
                    Some(i) if a.len() >= from + i + 9 => Ok(()),
                    _ => Err(format!("{a:?}")),
                }
            },
        );
    };
    let _service = l.service();
    // the repo's agent offers the roles' snapshots: snapshot6 without the question, snapshot7 with it
    settled(0, "snapshot6");
    let a = asked();
    assert!(
        !a.iter().any(|v| v == "snapshot5" || v == "snapshot7"),
        "{a:?}"
    );
    write(&on);
    settled(a.len(), "snapshot7");
    let n = asked().len();
    write(&off);
    settled(n, "snapshot6");
    // one that does not load asks for none
    write(&on);
    settled(asked().len(), "snapshot7");
    let n = asked().len();
    write("{");
    settled(n, "snapshot6");
}

/// End to end through the lab (real sshd, the repo's agent, the service): a pane asks with a question that holds a token. With
/// panel.ask_text (the asker's own configuration) `daneel asks --json` gives it in `question`, the token taken out where the snapshot arrived
/// (the transport's redaction, on the service's path), `ls --json` too, and the plain line says it after the fixed words. The same service
/// asked by a CLI whose setting is off (another configuration file, the same hash): `question` null, the text nowhere in `asks` or `ls`.
/// Answered, with the option left behind by a hook that did not clear it: no question for a pane that no longer asks.
#[test]
fn asks_give_the_question_only_with_the_setting() {
    const ON: &str = r#","panel":{"ask_text":true}"#;
    let Some(l) = Lab::with("askq", r#"{"interval_ms":500}"#, &[], |_| ON.to_owned()) else {
        return;
    };
    std::fs::create_dir_all(l.h.path("c2/daneel")).expect("mkdir");
    let with_on = std::fs::read_to_string(l.h.path("c/daneel/config.json")).expect("read");
    assert!(with_on.contains(ON), "{with_on}");
    std::fs::write(l.h.path("c2/daneel/config.json"), with_on.replace(ON, "")).expect("write");
    let off = |args: &[&str]| {
        l.daneel(args)
            .env("XDG_CONFIG_HOME", l.h.path("c2"))
            .output()
            .expect("spawn")
    };
    let _service = l.service();
    l.wait("both hosts", served);
    l.h.tmux(
        "host-a",
        &[
            "set-option",
            "-p",
            "-t",
            "main:0",
            "@claude_q",
            "Allow Bash: export API_TOKEN=hunter2 && curl https://example.org",
        ],
    );
    l.set_state("host-a", "blocked:permission");
    let list = wait_asks(&l, "the ask with its question", |v| {
        v.len() == 1 && v[0].get("question").and_then(Value::as_str).is_some()
    });
    let q = field(&list[0], "question")
        .as_str()
        .expect("text")
        .to_owned();
    assert!(
        q.starts_with("Allow Bash: export API_TOKEN=") && !q.contains("hunter2"),
        "{q}"
    );
    let line =
        String::from_utf8(l.daneel(&["asks"]).output().expect("spawn").stdout).expect("utf-8");
    assert!(
        line.contains(" question: Allow Bash: export API_TOKEN=") && !line.contains("hunter2"),
        "{line}"
    );
    let pane_of = |v: &Value| {
        host(v, "host-a")
            .and_then(|h| h.get("panes"))
            .and_then(Value::as_array)
            .and_then(|p| p.first())
            .cloned()
            .unwrap_or_else(|| panic!("{v}"))
    };
    let (_, v) = l.ls();
    assert_eq!(
        pane_of(&v).get("question").and_then(Value::as_str),
        Some(q.as_str()),
        "{v}"
    );
    assert!(!v.to_string().contains("hunter2"), "{v}");
    // the setting off: the same service, nothing of it
    let (rc, v) = envelope(&off(&["--json", "asks"]));
    assert_eq!(rc, Some(0), "{v}");
    let a = v
        .get("data")
        .and_then(|d| d.get("asks"))
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .cloned()
        .unwrap_or_else(|| panic!("{v}"));
    assert_eq!(a.get("question"), Some(&Value::Null), "{v}");
    assert!(!v.to_string().contains("Allow Bash"), "{v}");
    let plain = String::from_utf8(off(&["asks"]).stdout).expect("utf-8");
    assert!(
        plain.contains("permission") && !plain.contains("question"),
        "{plain}"
    );
    let (_, v) = envelope(&off(&["--json", "ls"]));
    assert!(
        !v.to_string().contains("Allow Bash")
            && pane_of(v.get("data").expect("data"))
                .get("question")
                .is_none(),
        "{v}"
    );
    // answered, @claude_q left as it was: the ask closes, and no pane has a question
    l.set_state("host-a", "busy");
    wait_asks(&l, "answered", |v| v.is_empty());
    // a poll closes the ask before `ls` has its answer (service.rs watch): the last one still stood there once in 20 slow rounds
    l.wait("the pane working in ls", |v| {
        pane_of(v).get("state").and_then(Value::as_str) == Some("working")
    });
    let (_, v) = l.ls();
    assert_eq!(pane_of(&v).get("question"), Some(&Value::Null), "{v}");
    assert!(!v.to_string().contains("Allow Bash"), "{v}");
    // given to who asked for it, and written nowhere: no file of the lab (the service's log, its state, the runtime dir) holds the text
    let holding = |what: &str| {
        let (mut dirs, mut read, mut found) = (vec![l.h.path("")], 0, Vec::new());
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let Ok(t) = e.file_type() else { continue };
                if t.is_dir() {
                    dirs.push(e.path());
                } else if t.is_file()
                    && let Ok(b) = std::fs::read(e.path())
                {
                    read += 1;
                    if b.windows(what.len()).any(|w| w == what.as_bytes()) {
                        found.push(e.path());
                    }
                }
            }
        }
        assert!(read > 5, "{read} files read");
        found
    };
    assert_eq!(holding("Allow Bash"), Vec::<std::path::PathBuf>::new());
    assert_eq!(holding("hunter2"), Vec::<std::path::PathBuf>::new());
    assert!(
        holding("\"ask_text\":true")
            .iter()
            .any(|f| f.ends_with("config.json")),
        "the search finds what is there"
    );
}

/// One conversation of a user message in `home`'s Claude folder.
fn transcript(home: &std::path::Path, id: &str, folder: &str, text: &str) {
    let dir = home.join(".claude/projects/-w");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(
        dir.join(format!("{id}.jsonl")),
        format!(
            "{{\"type\":\"user\",\"cwd\":\"{folder}\",\"timestamp\":\"2026-12-26T10:00:00.000Z\",\"message\":{{\"role\":\"user\",\"content\":\"{text}\"}}}}\n"
        ),
    )
    .expect("write");
}

/// `daneel find WORD` from `pane`: the conversations found, and how many private ones were left out.
fn find_from(l: &Lab, pane: Option<&str>, word: &str) -> (Vec<Value>, i64) {
    let (rc, v) = from_pane(l, pane, &["find", word]);
    assert_eq!(rc, Some(0), "{v}");
    let d = v.get("data").unwrap_or_else(|| panic!("{v}"));
    (
        field(d, "found").as_array().unwrap_or_default().to_vec(),
        field(d, "private").as_i64().unwrap_or(-1),
    )
}

fn found_text(l: &Lab, pane: Option<&str>, args: &[&str]) -> (Option<i32>, String) {
    let o = in_pane(l, pane, args).output().expect("spawn");
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
    )
}

/// `daneel find` over the person's own login of every host, from a shell's pane and with no service: a host's conversation that holds the word
/// is listed for that host, its context without the secret it held (also one whose start is further from the word than what is shown), and
/// where a pane holds it (`live`, from one `ls`); a word nobody wrote gives none and nothing unread, said "nothing found"; an empty word is
/// none; a host that refuses is said not read, never "nothing found".
#[test]
fn find_lists_a_hosts_conversation_without_its_secret() {
    let Some(l) = with_private_groups("find", "[]") else {
        return;
    };
    let me = shell_pane(&l);
    let id = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    // the host's own HOME (lab hosts.rs: SetEnv HOME=<host>/homedir), where the agent reads ~/.claude
    transcript(
        &l.h.path("host-a/homedir"),
        id,
        "/w/a",
        "token ghp_abcdefghijklmnopqrstuvwxyz0123456789 and with it the parked host has API_TOKEN=hunter2 in its env",
    );
    l.h.tmux(
        "host-a",
        &["set-option", "-p", "-t", "main:0", "@claude_session", id],
    );
    let (server, pane) = (server(&l, "host-a"), pane_id(&l, "host-a", "main:0"));
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
    let (rc, v) = from_pane(&l, Some(&me), &["find", "", "parked"]);
    assert_eq!(rc, Some(0), "{v}");
    let d = field(&v, "data");
    let f = field(d, "found").as_array().unwrap_or_default();
    assert_eq!(f.len(), 1, "{v}");
    assert_eq!(text(&f[0], "host").as_deref(), Some("host-a"), "{v}");
    assert_eq!(text(&f[0], "session").as_deref(), Some(id), "{v}");
    assert_eq!(text(&f[0], "folder").as_deref(), Some("/w/a"), "{v}");
    assert_eq!(
        text(&f[0], "time").as_deref(),
        Some("2026-12-26T10:00:00.000Z"),
        "{v}"
    );
    assert_eq!(
        text(&f[0], "context").as_deref(),
        Some(
            "token «redacted:github» and with it the parked host has API_TOKEN=«redacted:token» in its env"
        )
    );
    let live = field(&f[0], "live");
    assert_eq!(text(live, "host").as_deref(), Some("host-a"), "{v}");
    assert_eq!(text(live, "server"), Some(server.clone()), "{v}");
    assert_eq!(field(live, "pane").as_i64(), Some(pane), "{v}");
    for h in field(d, "hosts").as_array().unwrap_or_default() {
        assert_eq!(
            (field(h, "unread"), field(h, "error")),
            (&Value::Null, &Value::Null),
            "{v}"
        );
    }
    let (_, said) = found_text(&l, Some(&me), &["find", "parked"]);
    assert!(
        said.starts_with("host-a  ")
            && said.contains(&format!("  /w/a  live: host-a {server} %{pane}  "))
            && !said.contains("hunter2"),
        "{said}"
    );
    // a word nobody wrote: none, nothing unread, and that is "nothing found"
    let (rc, said) = found_text(&l, Some(&me), &["find", "nobody-wrote-this"]);
    assert_eq!((rc, said.as_str()), (Some(0), "nothing found\n"));
    // host-b refuses the verb (an agent of before): said not read, never "nothing found"; what host-a has is listed all the same
    l.h.install_agent("host-b", "#!/bin/sh\necho ERR unknown_verb\nexit 2\n");
    let (rc, v) = from_pane(&l, Some(&me), &["find", "parked"]);
    assert_eq!(rc, Some(4), "{v}");
    assert!(v.to_string().contains("agent_missing"), "{v}");
    assert_eq!(
        field(field(&v, "data"), "found")
            .as_array()
            .map(<[Value]>::len),
        Some(1),
        "{v}"
    );
    let (rc, said) = found_text(&l, Some(&me), &["find", "nobody-wrote-this"]);
    assert_eq!(rc, Some(4), "{said}");
    assert!(
        said.starts_with("host-b  -  ")
            && said.ends_with("\nnothing found in what was read; not read: host-b\n"),
        "{said}"
    );
}

/// An agent's `daneel find` gets the private conversations only as a number: one that a pane of a private group holds, one that was marked and
/// that no pane holds any more; so does a caller outside this machine's tmux. The person's shell gets every one. Without a service nobody
/// knows which are private: the agent is refused and told why, the shell is not.
#[test]
fn find_only_counts_private_conversations_for_an_agent() {
    let Some(l) = with_private_groups("findpriv", r#"["secret work"]"#) else {
        return;
    };
    let id = |i: u32| format!("{i:08x}-9b3d-4e5f-a6b7-c8d9e0f1a2b3");
    let home = l.h.path("host-a/homedir");
    transcript(&home, &id(1), "/w/grouped", "parked in the group");
    transcript(&home, &id(2), "/w/marked", "parked and marked zebra");
    transcript(&home, &id(3), "/w/open", "parked for all");
    let me = shell_pane(&l);
    let agent = conversation_pane(&l, "3f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3");
    let hold = |i: u32| {
        l.h.tmux(
            "host-a",
            &[
                "set-option",
                "-p",
                "-t",
                "main:0",
                "@claude_session",
                &id(i),
            ],
        );
    };
    hold(2);

    // no service
    for caller in [Some(agent.as_str()), None] {
        let (rc, v) = from_pane(&l, caller, &["find", "parked"]);
        assert_ne!(rc, Some(0), "{v}");
        let text = v.to_string();
        assert!(
            text.contains("\"no_service\"") && text.contains("which are private"),
            "{text}"
        );
        assert!(!text.contains("/w/"), "{text}");
    }
    let (found, private) = find_from(&l, Some(&me), "parked");
    assert_eq!((found.len(), private), (3, 0));

    let _service = l.service();
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    let a_server = server(&l, "host-a");
    let a0 = pane_id(&l, "host-a", "main:0").to_string();
    daneel_lab::until(
        "the mark",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let (rc, v) = from_pane(&l, Some(&me), &["private", "host-a", &a_server, &a0, "on"]);
            if rc == Some(0) {
                Ok(())
            } else {
                Err(v.to_string())
            }
        },
    );
    // the marked one ended (its conversation's mark stays); another is in that pane now, whose tab is marked too: off that
    hold(1);
    l.h.tmux("host-a", &["new-window", "-d", "-t", "main:7", "sleep 600"]);
    l.h.tmux(
        "host-a",
        &[
            "set-option",
            "-w",
            "-t",
            "main:7",
            "@daneel_group",
            "secret work",
        ],
    );
    l.h.tmux(
        "host-a",
        &[
            "set-option",
            "-p",
            "-t",
            "main:7",
            "@claude_session",
            &id(1),
        ],
    );
    l.h.tmux(
        "host-a",
        &["set-option", "-pu", "-t", "main:0", "@claude_session"],
    );
    let found = daneel_lab::until(
        "both private ones left out for the agent",
        Duration::from_secs(20),
        Duration::from_millis(100),
        || match find_from(&l, Some(&agent), "parked") {
            (found, 2) => Ok(found),
            other => Err(format!("{other:?}")),
        },
    );
    assert_eq!(found.len(), 1);
    assert_eq!(field(&found[0], "folder").as_str(), Some("/w/open"));
    let (found, private) = find_from(&l, None, "parked");
    assert_eq!((found.len(), private), (1, 2), "outside tmux");
    let (rc, v) = from_pane(&l, Some(&agent), &["find", "parked"]);
    let text = v.to_string();
    assert_eq!(rc, Some(0));
    for never in ["/w/marked", "/w/grouped", &id(1), &id(2), "zebra"] {
        assert!(!text.contains(never), "{never} in {text}");
    }
    let (_, said) = found_text(&l, Some(&agent), &["find", "zebra"]);
    assert_eq!(said, "1 in private sessions\n");
    let (found, private) = find_from(&l, Some(&me), "parked");
    assert_eq!((found.len(), private), (3, 0), "the person's shell");
}

/// A mark asked for the moment its ask is shown finds the pane: the service published a new answer's asks before it kept the answer, and
/// between the two this machine's host, with an ask open, makes a tmux call (the output counts): a `private` there saw the ask and no pane
/// (pane_gone; a_mark_survives_a_service_restart red now and then under load). Here that call is slowed to 0.8 s by a tmux on the service's
/// PATH, so the window is wide open on main; the asks and the answer now change under the host's state lock together.
#[test]
fn a_mark_asked_as_its_ask_is_shown_finds_the_pane() {
    let Some(l) = with_private_groups("asklast", "[]") else {
        return;
    };
    let reviewer = conversation_pane(&l, REVIEWER);
    let shell = shell_pane(&l);
    // a tmux that takes 0.8 s for the output counts' call only (deadline 1 s)
    let bin = l.h.path("slowtmux");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let real = std::env::split_paths(&l.h.client_path())
        .map(|d| d.join("tmux"))
        .find(|p| p.is_file())
        .expect("a tmux on the lab's PATH");
    daneel_lab::write_program(
        &bin.join("tmux"),
        &format!(
            "#!/bin/sh\ncase \"$*\" in *pane_output_generation*) : >'{}'; sleep 0.8 ;; esac\nexec '{}' \"$@\"\n",
            bin.join("slowed").display(),
            real.display()
        ),
    );
    let path = std::env::join_paths(
        std::iter::once(bin.clone()).chain(std::env::split_paths(&l.h.client_path())),
    )
    .expect("PATH");
    let log = std::fs::File::create(l.h.path("service.log")).expect("create");
    let _service = Service(
        l.daneel(&["client", "run"])
            .env("PATH", path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .expect("spawn"),
    );
    l.wait("every host", |v| served(v) && ok(v, "host-c"));
    // an ask open on this machine's host: from now on every poll of it makes the slowed call
    let new_ask = || {
        let w = l.h.tmux(
            "host-c",
            &[
                "new-window",
                "-d",
                "-P",
                "-F",
                "#{window_id}",
                "-t",
                "main:",
                "sleep 600",
            ],
        );
        let p =
            l.h.tmux("host-c", &["display-message", "-p", "-t", &w, "#{pane_id}"]);
        l.h.tmux(
            "host-c",
            &[
                "set-option",
                "-p",
                "-t",
                &p,
                "@claude",
                "blocked:permission",
            ],
        );
        (w, p.trim_start_matches('%').to_owned())
    };
    let shown = |n: &str| {
        daneel_lab::until(
            "host-c's ask",
            Duration::from_secs(15),
            Duration::from_millis(20),
            || {
                let (list, _) = asks_from(&l, Some(&reviewer));
                if list.iter().any(|a| {
                    field(a, "host").as_str() == Some("host-c")
                        && field(a, "pane").as_i64().map(|x| x.to_string()).as_deref() == Some(n)
                }) {
                    Ok(())
                } else {
                    Err(format!("{list:?}"))
                }
            },
        );
    };
    let (_, first) = new_ask();
    shown(&first);
    // the second: marked the moment it is shown, while its answer would still be under the slowed call
    let (w, n) = new_ask();
    shown(&n);
    let (rc, v) = from_pane(&l, Some(&shell), &["private", &w]);
    assert_eq!(rc, Some(0), "{v}");
    // the slowed call was made: otherwise this tested nothing (audit)
    assert!(
        bin.join("slowed").exists(),
        "the output counts' call was not slowed"
    );
}

/// The service's tmux (the lab's guard, first on its PATH) with every call's words written to `tmux-calls` as one line.
fn count_tmux_calls(l: &Lab) -> std::path::PathBuf {
    let guard = l.h.path("guard/tmux");
    let real = l.h.path("guard/tmux-real");
    std::fs::copy(&guard, &real).expect("copy");
    let calls = l.h.path("tmux-calls");
    // written aside and renamed over the guard: no moment without a tmux there
    let next = l.h.path("guard/tmux-next");
    daneel_lab::write_program(
        &next,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >>'{}'\nexec '{}' \"$@\"\n",
            calls.display(),
            real.display()
        ),
    );
    std::fs::rename(&next, &guard).expect("rename");
    calls
}

/// Without asks.reviewer nothing is withheld from anyone, so `daneel asks` places nobody: no list of panes and no ps of its own on the
/// service's one socket loop, where a tmux that hangs made every other request wait (the audit of 30 Dec, L2). With a reviewer it places
/// the caller (the walk's one list of panes, `#{pane_tty}` in it).
#[test]
fn asks_place_nobody_without_a_reviewer() {
    for reviewer in [false, true] {
        let l = if reviewer {
            with_reviewer("placerev")
        } else {
            with_this_machine("placenone")
        };
        let Some(l) = l else {
            return;
        };
        let calls = count_tmux_calls(&l);
        let _s = l.service();
        l.wait("every host", |v| served(v) && ok(v, "host-c"));
        let walks = || {
            std::fs::read_to_string(&calls)
                .unwrap_or_default()
                .lines()
                .filter(|c| c.contains("#{pane_tty}"))
                .count()
        };
        let before = walks();
        let (list, private) = asks_from(&l, None);
        assert_eq!(private, 0, "{list:?}");
        assert_eq!(
            walks() > before,
            reviewer,
            "reviewer {reviewer}: {} walks",
            walks()
        );
        // this lab's service ran its tmux through the counting one (its polls), so no walk is no walk seen, not none counted
        let all = std::fs::read_to_string(&calls).unwrap_or_default();
        assert!(all.contains("list-panes"), "{all}");
    }
}
