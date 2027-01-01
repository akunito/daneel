use super::*;
use std::sync::Mutex;

/// The calls the scripted stand-in got: `HOST SERVER OP PANES NAME`.
static CALLS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// host-b answers each pane `ok` (its window 100 more) but 9, gone; host-c's server started again; host-d answers nothing; host-e timed out.
/// host-f, host-g and host-h answer as host-b, host-c and host-e, for the tests that read their calls while others run; host-i says each tab
/// moved when the call checks the old group (the check-and-set's test reads its calls).
fn scripted(
    _: &Config,
    host: &str,
    server: &str,
    op: Op,
    panes: &[u32],
    name: Option<&str>,
    only_from: Option<&str>,
) -> Vec<(u32, Outcome)> {
    let listed: Vec<String> = panes.iter().map(u32::to_string).collect();
    let from = only_from.map(|o| format!(" from {o}")).unwrap_or_default();
    CALLS.lock().expect("calls").push(format!(
        "{host} {server} {} {} {}{from}",
        op.word(),
        listed.join(","),
        name.unwrap_or("-")
    ));
    let one = |p: u32| match host {
        // a tab that left the group there since the listing: told only by the check-and-set
        "host-i" if only_from.is_some() => Outcome::Changed,
        "host-b" | "host-f" if p == 9 => Outcome::Gone,
        "host-b" | "host-f" => Outcome::Ok { window: p + 100 },
        "host-c" | "host-g" => Outcome::ServerChanged,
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
        // the check-and-set: the old ones have none, host-b's as the service says (counted out's test), the others have it
        can_if: |h| match h {
            "host-old" | "host-oldif" => Some(false),
            "host-b" => None,
            _ => Some(true),
        },
    });
}

pub(crate) fn config() -> Config {
    daneel_core::config::from_value(
        daneel_json::parse(
            r#"{"hosts":{"host-a":{},"host-b":{"alias":"bee"},"host-c":{},"host-d":{},"host-e":{},"host-f":{},"host-g":{},"host-h":{},"host-i":{},"host-old":{},"host-oldif":{},"host-s":{"deliver":"streamed"}},"self":{"name":"host-a"}}"#,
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
        let got = far_group::far_group(&c, host, "1-2", op, &[3, 4], name, None);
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
        can_group_if: None,
        can_move: None,
        can_close: None,
    };
    let host = c.enabled_hosts().find(|x| x.name == "host-b").expect("b");
    assert_eq!(
        counted_out(host, Some(std::slice::from_ref(&h))),
        Some(far_group::TOO_OLD)
    );
    h.can_group = None;
    assert_eq!(counted_out(host, Some(std::slice::from_ref(&h))), None);
    assert_eq!(counted_out(host, None), None);
    // a rename on every machine asks for the check-and-set: an agent with `group` but without `group-if`, or one the service does not say
    // has it, is counted out there, never sent the unchecked verb; the negative: the same agent saying it has it is not
    h.can_group = Some(true);
    for (no, why) in [
        (Some(false), far_group::TOO_OLD),
        (None, far_group::SERVICE_OLD),
    ] {
        h.can_group_if = no;
        assert_eq!(counted_out(host, Some(std::slice::from_ref(&h))), None);
        assert_eq!(
            counted_out_for(host, Some(std::slice::from_ref(&h)), true),
            Some(why),
            "{no:?}"
        );
    }
    let said = why_text(
        "host-b",
        &Why::Was(Outcome::Refused(far_group::SERVICE_OLD)),
    );
    assert_eq!(
        said,
        "not on host-b: the service here is older, start it again"
    );
    h.can_group_if = Some(true);
    assert_eq!(
        counted_out_for(host, Some(std::slice::from_ref(&h)), true),
        None
    );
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

pub(crate) fn host(
    name: &str,
    server: Option<(i64, i64)>,
    panes: &[(i64, i64, Option<&str>)],
) -> HostPanes {
    let row = |&(pane_id, tab, group): &(i64, i64, Option<&str>)| crate::panel::PaneRow {
        claude_session: None,
        degree: daneel_core::state::Degree::None,
        why: daneel_core::state::Why::NoAgent,
        last: None,
        group: group.map(str::to_owned),
        group_said: true,
        roles: Vec::new(),
        usage: crate::panel::Usage::None,
        review: None,
        question: None,
        session: "main".into(),
        window: tab,
        pane_id,
        window_name: "w".into(),
        command: "sh".into(),
        state: None,
        path: "/".into(),
        title: String::new(),
        activity: 0,
        since: 0,
        since_least: false,
        snoozed: 0,
        active: true,
        tab,
    };
    HostPanes {
        name: name.into(),
        health: crate::panel::Health::Ok,
        age: None,
        server: server.map(|(pid, start_time)| crate::panel::ServerId { pid, start_time }),
        panes: panes.iter().map(row).collect(),
        rejected: 0,
        stale: crate::Stale::DEFAULT,
        asleep_since: None,
        unanswered_since: None,
        down: None,
        missed: Vec::new(),
        ended: Vec::new(),
        ended_since: 0,
        usage: false,
        can_group: None,
        can_group_if: Some(true),
        can_move: None,
        can_close: None,
    }
}

/// A group's tabs on other machines, as the service lists them: one key a tab (its first pane listed), a pane of a service that sends no
/// tab one of its own, only the group's, only enabled other machines of the configuration with a server. Negatives: with the tab check left
/// out of the dedup, host-b had pane 2 too; with `!c.local` left out, this machine's (host-a) was listed; with the group check left out, pane
/// 4 (api) was in.
#[test]
fn a_groups_tabs_there_are_one_key_a_tab_of_other_configured_machines() {
    let c = config();
    let hosts = [
        host("host-a", Some((1, 2)), &[(1, 1, Some("web"))]),
        host(
            "host-b",
            Some((100, 200)),
            &[
                (1, 5, Some("web")),
                (2, 5, Some("web")),
                (3, 6, Some("web")),
                (4, 7, Some("api")),
                (5, 8, None),
                (8, -1, Some("web")),
                (9, -1, Some("web")),
            ],
        ),
        host("host-c", None, &[(1, 1, Some("web"))]),
        host("host-z", Some((1, 2)), &[(1, 1, Some("web"))]),
        host("host-e", Some((3, 4)), &[(6, 2, Some("web"))]),
    ];
    assert_eq!(
        there(&c, &hosts, "web"),
        [
            There {
                label: "bee".into(),
                keys: vec![
                    "host-b/100-200/1".into(),
                    "host-b/100-200/3".into(),
                    "host-b/100-200/8".into(),
                    "host-b/100-200/9".into(),
                ],
            },
            There {
                label: "host-e".into(),
                keys: vec!["host-e/3-4/6".into()],
            },
        ]
    );
    assert!(there(&c, &hosts, "docs").is_empty());
}

/// A rename on every machine is a check-and-set there: each call names the old group (`from web`), a tab that left it there since the listing
/// is said as moved and left as it is (nothing to apply again), and a machine whose agent has no check is counted out, never called. Negatives:
/// with over_there's group_from given None (the unchecked call), the calls had no `from` and host-oldif was called; with Changed said as
/// Gone, the words were "that tab is gone".
#[test]
fn a_rename_everywhere_checks_the_old_group_there() {
    installed();
    let c = config();
    let here = || Here {
        done: 1,
        all: 1,
        why: None,
    };
    let of = |label: &str, keys: &[&str]| There {
        label: label.into(),
        keys: keys.iter().map(|k| (*k).to_owned()).collect(),
    };
    let there = [
        of("host-i", &["host-i/1-2/6"]),
        of("host-oldif", &["host-oldif/1-2/7"]),
    ];
    let before = calls_of("host-oldif").len();
    let done = over_there(&c, &[], &there, "web", Some("api"), here());
    assert_eq!(
        done.said().1,
        "Renamed web to api: 1 of 3 · on host-i: that tab is in another group now, left as it is · host-oldif's agent is older: update it there"
    );
    assert_eq!(done.again, None);
    assert_eq!(
        calls_of("host-i").last().map(String::as_str),
        Some("host-i 1-2 set 6 api from web")
    );
    assert_eq!(
        calls_of("host-oldif").len(),
        before,
        "an agent without the check was called"
    );
}

/// A group's Rename… and Take out over other machines (everywhere's part there): each machine's outcome in the toast, and first the machines
/// where it may be done when asked again, with how: not done (its server started again) apart from maybe done (no answer in time), a gone
/// tab none of them; all done is one count. Negatives: with `again_there` None for all, the "still web on" piece was missing; with
/// Some(false) for all, host-f (whose one miss is a gone tab) was in it and host-h was "still"; with Some(true) for all, host-g was "may".
#[test]
fn a_group_everywhere_says_each_machine_and_how_to_apply_it_again() {
    installed();
    let c = config();
    let hosts = [];
    let here = || Here {
        done: 1,
        all: 1,
        why: None,
    };
    let of = |label: &str, keys: &[&str]| There {
        label: label.into(),
        keys: keys.iter().map(|k| (*k).to_owned()).collect(),
    };
    let there = [
        of("host-f", &["host-f/1-2/3", "host-f/1-2/9"]),
        of("host-h", &["host-h/1-2/4"]),
        of("host-g", &["host-g/1-2/5"]),
    ];
    let done = over_there(&c, &hosts, &there, "web", Some("api"), here());
    let (all, said) = done.said();
    assert!(!all);
    assert_eq!(done.short(), "Renamed web to api: 2 of 5");
    assert_eq!(
        said,
        "Renamed web to api: 2 of 5 · still web on host-g: rename web again to apply it there · may still be web on host-h: rename web \
         again to apply it there · on host-f: that tab is gone · on host-h: no answer in time, it may or may not be done: look at its pill · …"
    );
    assert_eq!(
        calls_of("host-h").last().map(String::as_str),
        Some("host-h 1-2 set 4 api from web")
    );
    let done = over_there(&c, &hosts, &there[2..], "web", None, here());
    assert_eq!(
        done.said().1,
        "Out of web: 1 of 2 · still in web on host-g: take web out again to apply it there · on host-g: its tmux started again, nothing changed"
    );
    assert_eq!(
        calls_of("host-g").last().map(String::as_str),
        Some("host-g 1-2 clear 5 - from web")
    );
    // all done: one count, nothing to apply again
    let done = over_there(
        &c,
        &hosts,
        &[of("host-f", &["host-f/1-2/3"])],
        "web",
        Some("api"),
        here(),
    );
    assert_eq!(done.said(), (true, "Renamed web to api: 2 tabs".to_owned()));
    assert_eq!(done.again, None);
    // the same name: nothing asked there
    let before = calls_of("host-f").len();
    let done = over_there(&c, &hosts, &there, "web", Some("web"), here());
    assert!(done.far.is_empty());
    assert_eq!(calls_of("host-f").len(), before);
}
