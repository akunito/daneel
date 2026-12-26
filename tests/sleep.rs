//! `tailscale.program`: a host whose ssh fails and whose peer is offline is asleep or off. The program is a stub that says what a file
//! holds and notes its arguments; a host is made unreachable by an ssh that fails for it.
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

use daneel_client::{BAR_FORMAT, BAR_HOSTS};
use daneel_json::Value;
use daneel_lab::{until, write_program};
use std::time::{Duration, Instant};
use support::*;

const POLL: &str = r#"{"interval_ms":500}"#;

/// What `tailscale.program` is set to.
enum Set {
    Stub,
    Unset,
    Missing,
}

/// This machine is `host-c`, its bar drawn for one client; `more`: more configuration.
fn lab(test: &str, set: Set, more: &str) -> Option<Lab> {
    let l = Lab::with(test, POLL, &["host-c", "outer"], |h| {
        let program = match set {
            Set::Stub => format!(r#","tailscale":{{"program":"{}"}}"#, h.path("ts").display()),
            Set::Unset => String::new(),
            Set::Missing => {
                format!(
                    r#","tailscale":{{"program":"{}"}}"#,
                    h.path("no-ts").display()
                )
            }
        };
        format!(
            r#","self":{{"name":"host-c"}},"tmux":{{"socket":"{}","push":true}}{program}{more}"#,
            h.path("host-c/tmux").display()
        )
    })?;
    let root = l.h.path("");
    let root = root.display();
    write_program(
        &l.h.path("ts"),
        &format!("#!/bin/sh\necho \"$*\" >>'{root}/ts.log'\ncat '{root}/ts.json'\n"),
    );
    // `-G` is ssh's own answer about a name, not a call to the host: not counted and not failed; an ask of `usage` is written as
    // `<host> usage`, which `calls` does not count (support/mod.rs)
    write_program(
        &l.h.path("ssh"),
        &format!(
            "#!/bin/sh\nfor a; do [ \"$a\" = -G ] && exec ssh \"$@\"; done\n{USAGE_MARK}for a; do case $a in host-?) echo \"$a$u\" >>'{root}/calls'\nif [ -f '{root}/down-'\"$a\" ]; then echo \"ssh: connect to host $a port 22: Connection timed out\" >&2; exit 255; fi ;; esac; done\nexec ssh \"$@\"\n"
        ),
    );
    for (name, body) in [
        (
            "notify-send",
            format!("echo \"$*\" >>'{root}/notified'\necho 7"),
        ),
        ("busctl", "true".to_owned()),
    ] {
        write_program(
            &l.h.path("guard").join(name),
            &format!("#!/bin/sh\n{body}\n"),
        );
    }
    peer(&l, true);
    let t = |args: &[&str]| l.h.tmux("host-c", args);
    t(&["set-option", "-g", "status-interval", "0"]);
    t(&["set-option", "-g", "status", "2"]);
    t(&[
        "set-option",
        "-g",
        "status-right",
        &format!("[{BAR_FORMAT}]"),
    ]);
    // toasts go to the clients whose bar has the hosts line
    t(&["set-option", "-g", "status-format[1]", BAR_HOSTS]);
    l.h.tmux("outer", &["set-option", "-g", "remain-on-exit", "on"]);
    let attach = format!(
        "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 tmux -u -S {} attach -t main",
        l.h.path("host-c/tmux").display()
    );
    l.h.tmux("outer", &["respawn-pane", "-k", "-t", "main:0", &attach]);
    until(
        "a client attached",
        Duration::from_secs(20),
        Duration::from_millis(20),
        || {
            let n = l.h.tmux("host-c", &["list-clients", "-F", "c"]);
            if n.is_empty() { Err(n) } else { Ok(()) }
        },
    );
    Some(l)
}

/// What the stub says when this machine itself is off the network: every peer offline.
fn alone(l: &Lab) {
    let json = r#"{"BackendState":"Running","Self":{"Online":false},"Peer":{"k":{"HostName":"host-a","Online":false}}}"#;
    std::fs::write(l.h.path("ts.json"), json).expect("write");
}

/// What the stub says of host-a's peer.
fn peer(l: &Lab, online: bool) {
    let json = format!(
        r#"{{"BackendState":"Running","Self":{{"Online":true}},"Peer":{{"k":{{"HostName":"host-a","Online":{online}}}}}}}"#
    );
    std::fs::write(l.h.path("ts.json"), json).expect("write");
}

fn down(l: &Lab, down: bool) {
    let f = l.h.path("down-host-a");
    if down {
        std::fs::write(f, "").expect("write");
    } else {
        std::fs::remove_file(f).expect("remove");
    }
}

fn read(l: &Lab, name: &str) -> String {
    std::fs::read_to_string(l.h.path(name)).unwrap_or_default()
}

fn a<'v>(v: &'v Value, key: &str) -> Option<&'v Value> {
    host(v, "host-a")?.get(key)
}

fn ls_text(l: &Lab) -> String {
    let o = l.daneel(&["ls"]).output().expect("spawn");
    String::from_utf8(o.stdout).expect("utf-8")
}

fn expand(l: &Lab, variable: &str) -> String {
    l.h.tmux(
        "host-c",
        &["display-message", "-p", &format!("#{{{variable}}}")],
    )
}

/// Every text the toast slot had until `done`, one after the other.
#[track_caller]
fn toasts_until(l: &Lab, what: &str, done: impl Fn(&str) -> bool) -> String {
    let mut seen = String::new();
    until(
        what,
        Duration::from_secs(20),
        Duration::from_millis(20),
        || {
            let t = expand(l, "DANEEL_TOAST");
            if !seen.contains(&t) {
                seen.push_str(&t);
            }
            if done(&seen) {
                Ok(())
            } else {
                Err(seen.clone())
            }
        },
    );
    seen
}

/// The same for a while: for a toast that must not come.
fn toasts_for(l: &Lab, time: Duration) -> String {
    let end = Instant::now() + time;
    toasts_until(l, "the time given", |_| Instant::now() >= end)
}

/// A try now ("Connect now"), and waited for: the second miss is where `lost` is said.
#[track_caller]
fn try_again(l: &Lab) {
    let before = l.calls("host-a");
    let o = l.daneel(&["connect", "host-a"]).output().expect("spawn");
    assert!(o.status.success(), "{o:?}");
    until(
        "another try",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let n = l.calls("host-a");
            if n > before {
                Ok(())
            } else {
                Err(n.to_string())
            }
        },
    );
}

#[test]
fn an_offline_peer_is_asleep_until_it_answers() {
    let Some(l) = lab("sl-off", Set::Stub, "") else {
        return;
    };
    let _s = l.service();
    l.wait("both hosts", served);
    until(
        "some polls",
        Duration::from_secs(20),
        Duration::from_millis(50),
        || {
            let n = l.calls("host-a");
            if n >= 3 { Ok(()) } else { Err(n.to_string()) }
        },
    );
    assert_eq!(read(&l, "ts.log"), "", "asked while the host answers");
    peer(&l, false);
    down(&l, true);
    l.wait("asleep", |v| {
        a(v, "asleep_since").and_then(Value::as_i64).is_some()
    });
    assert_eq!(read(&l, "ts.log"), "status --json\n");
    let text = ls_text(&l);
    assert!(text.contains("host-a  -  asleep or off since "), "{text}");
    until(
        "the bar says it",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let h = expand(&l, "DANEEL_HOSTS");
            if h.contains("asleep or off since ") {
                Ok(())
            } else {
                Err(h)
            }
        },
    );
    try_again(&l);
    let seen = toasts_for(&l, Duration::from_secs(2));
    assert!(!seen.contains("lost") && !seen.contains("silent"), "{seen}");
    // where the backoff alone would have tried three times and more
    let before = l.calls("host-a");
    std::thread::sleep(Duration::from_secs(6)); // sleep: no try over a while is what is tested
    assert_eq!(l.calls("host-a"), before, "tried within 120 s");
    // what it said last is still there (that it stays current past the ordinary limit is service.rs's an_asleep_host_stays_current: with the
    // default reconnect.max_s of 120 the two limits are one here)
    let (_, v) = l.ls();
    assert!(
        a(&v, "asleep_since").is_some() && a(&v, "panes").is_some(),
        "{v}"
    );

    down(&l, false);
    try_again(&l);
    l.wait("back", |v| {
        ok(v, "host-a") && a(v, "asleep_since").is_none()
    });
    assert!(!ls_text(&l).contains("asleep"));
    until(
        "the bar is back",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let h = expand(&l, "DANEEL_HOSTS");
            if h.contains("asleep") { Err(h) } else { Ok(()) }
        },
    );
}

#[test]
fn a_host_that_goes_silent_while_it_works_is_said_at_once() {
    let Some(l) = lab("sl-work", Set::Stub, "") else {
        return;
    };
    let _s = l.service();
    l.wait("both hosts", served);
    l.set_state("host-a", "busy");
    l.wait("working", |v| state(v, "host-a") == Some("working"));
    peer(&l, false);
    down(&l, true);
    let seen = toasts_until(&l, "the toast", |t| {
        t.contains("host-a went silent, 1 working: asleep or off")
    });
    assert!(!seen.contains("lost"), "{seen}");
    let said = "-- host-a went silent with 1 session working: asleep or off";
    until(
        "the notification",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let n = read(&l, "notified");
            if n.contains(said) { Ok(()) } else { Err(n) }
        },
    );
    try_again(&l);
    std::thread::sleep(Duration::from_secs(3)); // sleep: a second notification, which must not come, is given the notification thread's turns
    let n = read(&l, "notified");
    assert_eq!(n.matches("went silent").count(), 1, "{n}");
}

#[test]
fn quiet_hours_hold_the_notification_not_the_toast() {
    let Some(l) = lab(
        "sl-quiet",
        Set::Stub,
        r#","notify":{"quiet_hours":"00:00-23:59"}"#,
    ) else {
        return;
    };
    let _s = l.service();
    l.wait("both hosts", served);
    l.set_state("host-a", "ask");
    l.wait("asking", |v| state(v, "host-a") == Some("blocked"));
    peer(&l, false);
    down(&l, true);
    toasts_until(&l, "the toast", |t| {
        t.contains("host-a went silent, 1 working: asleep or off")
    });
    std::thread::sleep(Duration::from_secs(3)); // sleep: a notification, which must not come, is given the notification thread's turns
    let n = read(&l, "notified");
    assert!(!n.contains("went silent"), "{n}");
}

#[test]
fn unset_or_missing_is_as_before() {
    for (test, set) in [("sl-unset", Set::Unset), ("sl-miss", Set::Missing)] {
        let Some(l) = lab(test, set, "") else {
            return;
        };
        let _s = l.service();
        l.wait("both hosts", served);
        peer(&l, false);
        down(&l, true);
        toasts_until(&l, "lost", |t| t.contains("host-a lost · retrying"));
        let (_, v) = l.ls();
        assert!(a(&v, "asleep_since").is_none(), "{v}");
        assert_eq!(read(&l, "ts.log"), "");
    }
}

/// A service that has just started has no "lost" to say of a host that has not answered it.
#[test]
fn a_host_not_answered_since_the_start_is_not_said_lost() {
    let Some(l) = lab("sl-start", Set::Stub, "") else {
        return;
    };
    // the peer is on: whatever the hint
    down(&l, true);
    let _s = l.service();
    l.wait("said", |v| {
        a(v, "unanswered_since").and_then(Value::as_i64).is_some()
    });
    try_again(&l);
    let seen = toasts_for(&l, Duration::from_secs(2));
    assert!(!seen.contains("lost"), "{seen}");
    let text = ls_text(&l);
    assert!(
        text.contains("host-a  -  not answered since the service started at "),
        "{text}"
    );
    assert!(a(&l.ls().1, "asleep_since").is_none());
    // and its peer going off says so instead
    peer(&l, false);
    try_again(&l);
    l.wait("asleep", |v| {
        a(v, "asleep_since").is_some() && a(v, "unanswered_since").is_none()
    });
}

#[test]
fn without_the_setting_a_host_never_answered_is_said_lost() {
    let Some(l) = lab("sl-start-un", Set::Unset, "") else {
        return;
    };
    down(&l, true);
    let _s = l.service();
    toasts_until(&l, "lost", |t| t.contains("host-a lost · retrying"));
    let (_, v) = l.ls();
    assert!(a(&v, "unanswered_since").is_none(), "{v}");
}

/// A machine back on the network whose ssh still fails (its sshd down, a key refused): the program is asked again at the next try, the hint
/// goes, and the host is lost as one never asleep would be: told once.
#[test]
fn an_asleep_host_back_on_the_network_that_still_fails_is_lost() {
    // waits of 10 s at most (reconnect.max_s's least): a try that could tell nothing is followed by the next within them, not by the asleep
    // host's 120 s
    let Some(l) = lab("sl-woke", Set::Stub, r#","reconnect":{"max_s":10}"#) else {
        return;
    };
    let _s = l.service();
    l.wait("both hosts", served);
    peer(&l, false);
    down(&l, true);
    l.wait("asleep", |v| {
        a(v, "asleep_since").and_then(Value::as_i64).is_some()
    });
    try_again(&l);
    let quiet = toasts_for(&l, Duration::from_secs(1));
    assert!(!quiet.contains("lost"), "lost while asleep: {quiet}");
    // nothing can be told (this machine just resumed, not on the network yet): the hint holds, and nothing is said
    alone(&l);
    let asked = read(&l, "ts.log").lines().count();
    try_again(&l);
    until(
        "the program asked again",
        Duration::from_secs(10),
        Duration::from_millis(20),
        || {
            let n = read(&l, "ts.log").lines().count();
            if n > asked {
                Ok(())
            } else {
                Err(n.to_string())
            }
        },
    );
    let quiet = toasts_for(&l, Duration::from_secs(1));
    assert!(
        !quiet.contains("lost"),
        "lost while nothing was told: {quiet}"
    );
    let (_, v) = l.ls();
    assert!(a(&v, "asleep_since").is_some(), "the hint went: {v}");
    // and tried again by itself soon: a machine that woke while this one was off the network is seen within seconds
    let before = l.calls("host-a");
    until(
        "another try by itself",
        Duration::from_secs(15),
        Duration::from_millis(50),
        || {
            let n = l.calls("host-a");
            if n > before {
                Ok(())
            } else {
                Err(n.to_string())
            }
        },
    );
    peer(&l, true);
    try_again(&l);
    l.wait("the hint gone, the host failing", |v| {
        a(v, "asleep_since").is_none() && a(v, "error").is_some()
    });
    let seen = toasts_until(&l, "the lost toast", |s| s.contains("host-a lost"));
    assert!(!seen.contains("asleep"), "{seen}");
    assert!(
        read(&l, "ts.log").lines().count() >= 3,
        "asked again while asleep: {}",
        read(&l, "ts.log")
    );
}
