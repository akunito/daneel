use super::*;
use std::sync::Mutex;

/// The calls the scripted stand-in got: `HOST SERVER OP PANES NAME`.
static CALLS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// host-b answers each pane `ok` (its window 100 more) but 9, gone; host-c's server started again; host-d answers nothing; host-e timed out.
fn scripted(
    _: &Config,
    host: &str,
    server: &str,
    op: Op,
    panes: &[u32],
    name: Option<&str>,
) -> Vec<(u32, Outcome)> {
    let listed: Vec<String> = panes.iter().map(u32::to_string).collect();
    CALLS.lock().expect("calls").push(format!(
        "{host} {server} {} {} {}",
        op.word(),
        listed.join(","),
        name.unwrap_or("-")
    ));
    let one = |p: u32| match host {
        "host-b" if p == 9 => Outcome::Gone,
        "host-b" => Outcome::Ok { window: p + 100 },
        "host-c" => Outcome::ServerChanged,
        _ => Outcome::Unknown,
    };
    if host == "host-d" {
        return Vec::new();
    }
    panes.iter().map(|&p| (p, one(p))).collect()
}

fn installed() {
    far_group::stand_in(far_group::StandIn {
        call: scripted,
        can: |h| (h == "host-old").then_some(false),
    });
}

fn config() -> Config {
    daneel_core::config::from_value(
        daneel_json::parse(
            r#"{"hosts":{"host-a":{},"host-b":{"alias":"bee"},"host-c":{},"host-d":{},"host-e":{},"host-old":{},"host-s":{"deliver":"streamed"}},"self":{"name":"host-a"}}"#,
        )
        .expect("JSON"),
    )
    .expect("valid")
}

fn calls_of(host: &str) -> Vec<String> {
    CALLS
        .lock()
        .expect("calls")
        .iter()
        .filter(|c| c.starts_with(&format!("{host} ")))
        .cloned()
        .collect()
}

/// What far_group cannot ask is answered before ssh, for every pane: a machine not configured (or this one), a streamed one, a Set without a
/// name; each case's id differs, so a check that let one through to another would be red here. No mutant run: one that lets a host through
/// would make this unit test try a real ssh login (the driven test over the lab's sshd is where the call itself is shown).
#[test]
fn far_group_answers_what_it_cannot_ask_before_ssh() {
    let c = config();
    for (host, op, name, want) in [
        ("host-z", Op::Set, Some("web"), far_group::UNCONFIGURED),
        ("host-a", Op::Clear, None, far_group::UNCONFIGURED),
        ("host-s", Op::Set, Some("web"), far_group::STREAMED),
        ("host-b", Op::Set, None, far_group::BAD_NAME),
    ] {
        let got = far_group::far_group(&c, host, "1-2", op, &[3, 4], name);
        assert_eq!(
            got,
            [(3, Outcome::Refused(want)), (4, Outcome::Refused(want))],
            "{host}"
        );
    }
}

/// One call per machine and server, its panes sorted once, the name with it; what cannot be grouped from here is counted out before any
/// call (streamed, an agent without the verb, a machine not configured, a bad name), and each answer lands on its own key, a pane that the
/// answer does not name as unconfirmed. Negative: with `counted_out` taken out of `group`, host-s and host-old were called and this test's
/// call list was red; with the answers zipped by order and not by pane, host-b's gone 9 landed on 7.
#[test]
fn far_tabs_are_grouped_by_machine_and_counted_out_before_any_call() {
    installed();
    let c = config();
    let keys = [
        "host-b/1-2/9",
        "host-s/1-2/3",
        "host-b/1-2/7",
        "host-c/5-6/1",
        "host-old/1-2/4",
        "host-z/1-2/4",
        "host-d/1-2/8",
        "host-b/1-2/7",
        "host-e/1-2/2",
    ];
    let got = group(&c, None, Op::Set, &keys, Some("web"));
    let outcome = |i: usize| got[i].got.clone();
    assert_eq!(outcome(0), Err(Why::Was(Outcome::Gone)));
    assert_eq!(
        outcome(1),
        Err(Why::Was(Outcome::Refused(far_group::STREAMED)))
    );
    assert_eq!(outcome(2), Ok(()));
    assert_eq!(outcome(3), Err(Why::Was(Outcome::ServerChanged)));
    assert_eq!(
        outcome(4),
        Err(Why::Was(Outcome::Refused(far_group::TOO_OLD)))
    );
    assert_eq!(
        outcome(5),
        Err(Why::Was(Outcome::Refused(far_group::UNCONFIGURED)))
    );
    assert_eq!(outcome(6), Err(Why::Was(Outcome::Unconfirmed)));
    assert_eq!(outcome(7), Ok(()));
    assert_eq!(outcome(8), Err(Why::Was(Outcome::Unknown)));
    assert_eq!(
        (got[0].label.as_str(), got[5].label.as_str()),
        ("bee", "host-z")
    );
    assert_eq!(calls_of("host-b"), ["host-b 1-2 set 7,9 web"]);
    assert!(calls_of("host-s").is_empty() && calls_of("host-old").is_empty());
    // a name that breaks the rule asks nothing: each counted out by it
    let bad = group(&c, None, Op::Set, &["host-c/5-6/1"], Some("a#b"));
    assert_eq!(
        bad[0].got,
        Err(Why::Was(Outcome::Refused(far_group::BAD_NAME)))
    );
    assert_eq!(calls_of("host-c").len(), 1, "{:?}", calls_of("host-c"));
    // Take out needs no name
    let out = group(&c, None, Op::Clear, &["host-b/1-2/5"], None);
    assert_eq!(out[0].got, Ok(()));
    assert!(calls_of("host-b").contains(&"host-b 1-2 clear 5 -".to_owned()));
}

/// The service's word on an agent counts it out where the stand-in says nothing, and a stand-in's word wins. Negative: with `known`
/// ignored in `capable`, host-b's old agent was called.
#[test]
fn an_agent_the_service_saw_without_the_verb_is_counted_out() {
    installed();
    let c = config();
    let mut h = crate::panel::HostPanes {
        name: "host-b".into(),
        health: crate::panel::Health::Ok,
        age: None,
        server: None,
        panes: Vec::new(),
        rejected: 0,
        stale: crate::Stale::DEFAULT,
        asleep_since: None,
        unanswered_since: None,
        down: None,
        missed: Vec::new(),
        ended: Vec::new(),
        ended_since: 0,
        usage: false,
        can_group: Some(false),
        can_move: None,
    };
    let host = c.enabled_hosts().find(|x| x.name == "host-b").expect("b");
    assert_eq!(
        counted_out(host, Some(std::slice::from_ref(&h))),
        Some(far_group::TOO_OLD)
    );
    h.can_group = None;
    assert_eq!(counted_out(host, Some(std::slice::from_ref(&h))), None);
    assert_eq!(counted_out(host, None), None);
}

/// Every outcome is said in words of its own, the machine named in each. Negative: with Unconfirmed said as Unknown, the set had a
/// duplicate and this was red.
#[test]
fn each_outcome_is_told_apart() {
    let all = [
        Why::Was(Outcome::Gone),
        Why::Was(Outcome::Refused(far_group::TOO_OLD)),
        Why::Was(Outcome::Refused(far_group::STREAMED)),
        Why::Was(Outcome::Refused(far_group::NO_TMUX)),
        Why::Was(Outcome::Refused(far_group::AGENT)),
        Why::Was(Outcome::Refused(far_group::BAD_NAME)),
        Why::Was(Outcome::Refused(far_group::UNCONFIGURED)),
        Why::Was(Outcome::Refused("view")),
        Why::Was(Outcome::Refused("other")),
        Why::Was(Outcome::ServerChanged),
        Why::Was(Outcome::NotReached),
        Why::Was(Outcome::Unknown),
        Why::Was(Outcome::Unconfirmed),
        Why::Said("its agent says x".into()),
    ];
    let said: Vec<String> = all.iter().map(|w| why_text("host-b", w)).collect();
    for (i, s) in said.iter().enumerate() {
        assert!(s.contains("host-b"), "{s}");
        assert!(!said[..i].contains(s), "twice: {s}");
    }
    assert_eq!(said[1], "host-b's agent is older: update it there");
    assert_eq!(said[2], "host-b is streamed: only on its own machine");
    let unknown = why_text("host-b", &Why::Was(Outcome::Unknown));
    assert!(unknown.contains("may or may not"), "{unknown}");
}

/// A toast says all where all were done, else how many of how many and each reason once, counted; this machine's failure first, and past
/// three reasons `…`. Negative: with `done` counting the far tabs that failed, the toast said 3 of 3.
#[test]
fn the_toast_counts_and_names_each_machine() {
    let one = |label: &str, got| One {
        label: label.into(),
        got,
    };
    let gone = || Err(Why::Was(Outcome::Gone));
    let (ok, s) = said(
        "Into web",
        &Here::default(),
        &[one("bee", Ok(())), one("hc", Ok(()))],
    );
    assert!(ok);
    assert_eq!(s, "Into web: 2 tabs");
    let here = Here {
        done: 1,
        all: 1,
        why: None,
    };
    let (ok, s) = said(
        "Into web",
        &here,
        &[one("bee", Ok(())), one("hc", gone()), one("hc", gone())],
    );
    assert!(!ok);
    assert_eq!(s, "Into web: 2 of 4 · on hc: that tab is gone (2)");
    let here = Here {
        done: 0,
        all: 1,
        why: Some("that window is gone".into()),
    };
    let many = [
        one("b", Err(Why::Was(Outcome::NotReached))),
        one("c", Err(Why::Was(Outcome::Unknown))),
        one("d", gone()),
    ];
    let (_, s) = said("Marked seen", &here, &many);
    assert!(
        s.starts_with("Marked seen: 0 of 4 · here: that window is gone · b not reached"),
        "{s}"
    );
    assert!(s.ends_with(" · …"), "{s}");
}

/// Mark seen goes pane by pane; a failure of the machine's leaves its other panes unasked and said the same, a pane gone since leaves the
/// rest asked, and one that is no longer done is said. Negative: without `left`, host-c's second pane was called after its failed login.
#[test]
fn mark_seen_leaves_a_machine_at_its_first_failure() {
    let c = config();
    let mut asked = Vec::new();
    let got = seen_with(
        &c,
        &[
            "host-b/1-2/1",
            "host-b/1-2/2",
            "host-c/1-2/3",
            "host-c/1-2/4",
            "host-b/1-2/5",
            "host-s/1-2/6",
        ],
        |h, _, pane| {
            asked.push(format!("{}/{pane}", h.name));
            match (h.name.as_str(), pane) {
                ("host-b", 1) => Err(Error::new(Code::PaneGone, "that pane is gone")),
                ("host-b", 2) => Ok(false),
                ("host-c", _) => Err(Error::new(Code::HostAuth, "the host refused the SSH login")),
                _ => Ok(true),
            }
        },
    );
    assert_eq!(asked, ["host-b/1", "host-b/2", "host-c/3", "host-b/5"]);
    assert_eq!(got[0].got, Err(Why::Was(Outcome::Gone)));
    assert!(matches!(&got[1].got, Err(Why::Said(_))));
    assert_eq!(got[2].got, Err(Why::Was(Outcome::NotReached)));
    assert_eq!(got[3].got, Err(Why::Was(Outcome::NotReached)));
    assert_eq!(got[4].got, Ok(()));
    assert_eq!(
        got[5].got,
        Err(Why::Was(Outcome::Refused(far_group::STREAMED)))
    );
}
