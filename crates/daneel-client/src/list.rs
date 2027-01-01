use crate::{Report, Source, ask_all, verdict};
use daneel_core::Error;
use daneel_core::config::Config;
use daneel_core::state::{AgentState, Counts, Degree, believe};
use daneel_json::Value;
use daneel_proto::{Pane, Reply, Server};
use std::fmt::Write;
use std::path::Path;
use std::time::Duration;

/// What is known about one host: an answer, an error, or an error and an older answer.
pub(crate) struct Row<'a> {
    pub host: &'a str,
    pub error: Option<&'a Error>,
    pub reply: Option<&'a Reply>,
    /// How old the answer is.
    pub age: Option<Duration>,
    /// Asks that a snooze of the service holds off, each pane once, and when it ends (Unix time): still listed, not counted (as on the bar), and
    /// said apart. None without the service.
    pub snoozed: Vec<(u32, i64)>,
    /// Each pane's state, when the service saw it begin (Unix time), and whether that is only a lower bound (service.rs Since). The panel's
    /// wire alone takes it (panel::to_wire); none without the service.
    pub since: &'a [crate::service::Since],
    /// Unix seconds: asleep or off since then, or not answered since the service started then. None without the service.
    pub asleep_since: Option<i64>,
    pub unanswered_since: Option<i64>,
    /// Its plan's limits while they count: this machine's file for a host here, another's as its agent last sent them (`usage2`); None
    /// not known.
    pub limits: Option<crate::limits::Limits>,
}

/// Every pane of every enabled host. A host without a tmux server is not a failure here: it has no panes.
pub fn list(config: &Config, runtime: Option<&Path>) -> Result<Report, Error> {
    let answers = ask_all(config, daneel_transport::Role::Ctl, runtime, "snapshot")?;
    // this machine's plan, as its status line wrote it (limits.rs); another machine's is asked by the service only (usage2)
    let here = crate::limits::here();
    let rows: Vec<Row> = answers
        .iter()
        .map(|(h, a)| Row {
            host: &h.name,
            error: a.as_ref().err(),
            reply: a.as_ref().ok(),
            age: a.as_ref().ok().map(|_| Duration::ZERO),
            snoozed: Vec::new(),
            since: &[],
            asleep_since: None,
            unanswered_since: None,
            limits: if h.local { here } else { None },
        })
        .collect();
    // without the service no marks are known: the key with the setting, and no question
    let everything = crate::private::Privacy::everything();
    let mut r = render(
        &rows,
        Source::Hosts,
        config.open.ask_text.then_some(&everything),
    );
    // what a running service last cut of the bar: it knows that, whoever was asked for the panes
    let budget = runtime.and_then(|rt| crate::service::budget(config, rt));
    r.push_data("bar_budget", crate::status::Cut::json(budget));
    r.push_data("limits", crate::limits::json(here.as_ref()));
    Ok(r)
}

/// `questions`: with the asker's panel.ask_text, what keeps a pane's question back (pane_json); none: no `question` key.
pub(crate) fn render(
    rows: &[Row],
    source: Source,
    questions: Option<&crate::private::Privacy>,
) -> Report {
    let mut text = String::new();
    let mut hosts = Vec::with_capacity(rows.len());
    let mut total = Counts::default();
    let mut snoozed = 0;
    for row in rows {
        if let Some(e) = row.error {
            let _ = writeln!(text, "{}  -  {e}", row.host);
        }
        for (since, words) in [
            (row.asleep_since, &daneel_i18n::client::ASLEEP_SINCE),
            (row.unanswered_since, &daneel_i18n::client::UNANSWERED_SINCE),
        ] {
            if let Some(t) = since {
                let at = crate::clock::hm(t.max(0) as u64, crate::clock::utc_offset_cached());
                let _ = writeln!(text, "{}  -  {}", row.host, words.fill(&[&at]));
            }
        }
        // An older answer is shown, but what its agents wait for is no longer known to be true.
        if let Some(r) = row.reply {
            if row.error.is_none() {
                let (c, z) = counts_of(row, r);
                total.add(c);
                snoozed += z;
            }
            describe(&mut text, row.host, r);
        }
        hosts.push(Value::Object(host_json(row, true, questions)));
    }
    let data = Value::object([
        ("source", Value::from(source.name())),
        ("counts", counts_json(total, snoozed)),
        ("hosts", Value::Array(hosts)),
    ]);
    Report::new(
        text,
        data,
        verdict(rows.iter().filter_map(|r| r.error), rows.len()),
    )
}

/// `counts`: they take a while where there are very many panes.
pub(crate) fn host_json(
    row: &Row,
    counts: bool,
    questions: Option<&crate::private::Privacy>,
) -> Vec<(String, Value)> {
    let mut o = vec![
        ("host".to_owned(), Value::from(row.host)),
        ("ok".to_owned(), Value::Bool(row.error.is_none())),
    ];
    if let Some(e) = row.error {
        o.push(("error".to_owned(), e.to_json()));
    }
    for (key, since) in [
        ("asleep_since", row.asleep_since),
        ("unanswered_since", row.unanswered_since),
    ] {
        if let Some(t) = since {
            o.push((key.to_owned(), Value::Int(t)));
        }
    }
    o.push((
        "limits".to_owned(),
        crate::limits::json(row.limits.as_ref()),
    ));
    if let Some(r) = row.reply {
        let age = row
            .age
            .map_or(0, |a| i64::try_from(a.as_millis()).unwrap_or(i64::MAX));
        o.extend([
            ("age_ms".to_owned(), Value::Int(age)),
            (
                "server".to_owned(),
                r.server.as_ref().map_or(Value::Null, server_json),
            ),
            ("rejected".to_owned(), Value::Int(r.rejected as i64)),
            // the agent that answered: a service's own connection may still run the one of before a deploy (doctor compares)
            ("agent".to_owned(), Value::from(r.agent.version.as_str())),
            // what a remote tab's Put in group asks first (far_group.rs CAPABILITY): an older agent is counted out before any login
            (
                "group_verb".to_owned(),
                Value::Bool(r.agent.can(crate::far_group::CAPABILITY)),
            ),
            // what a group's rename or take-out on every machine asks first (far_group.rs CAPABILITY_IF)
            (
                "group_if_verb".to_owned(),
                Value::Bool(r.agent.can(crate::far_group::CAPABILITY_IF)),
            ),
            // what Move here… asks first (move_here.rs CAPABILITY): an older agent's sessions are dim, nothing is asked of it
            (
                "move_verb".to_owned(),
                Value::Bool(r.agent.can(crate::move_here::CAPABILITY)),
            ),
            // what Close… of another machine's tab asks first (far_close.rs CAPABILITY): an older agent's tabs are counted out with words
            (
                "close_verb".to_owned(),
                Value::Bool(r.agent.can(crate::far_close::CAPABILITY)),
            ),
            (
                "panes".to_owned(),
                Value::Array(
                    r.panes
                        .iter()
                        .map(|p| {
                            let private = |p: &Pane| {
                                questions.map(|q| {
                                    r.server
                                        .as_ref()
                                        .is_none_or(|s| q.pane(row.host, (s.pid, s.start_time), p))
                                })
                            };
                            pane_json(p, &row.snoozed, private(p))
                        })
                        .collect(),
                ),
            ),
        ]);
        if counts {
            let (c, z) = counts_of(row, r);
            o.push(("counts".to_owned(), counts_json(c, z)));
        }
    }
    o
}

fn describe(text: &mut String, host: &str, r: &Reply) {
    if r.server.is_none() {
        let _ = writeln!(text, "{host}  -  no tmux server");
    }
    for p in &r.panes {
        let b = believe(p);
        let state = match b.state {
            Some(s) => s.name(),
            None if b.degree == Degree::Ended => "ended",
            None => "-",
        };
        let _ = writeln!(
            text,
            "{host}  {state}  {}:{}.%{}  {}  {}",
            p.session, p.window_index, p.pane_id, p.window_name, p.path
        );
    }
    if r.rejected > 0 {
        let _ = writeln!(
            text,
            "{host}  -  {} panes left out: their data did not make sense",
            r.rejected
        );
    }
}

/// A host's counts as the bar has them (L5 run, 2026-12-14: `ls --json` counted a snoozed ask the bar did not), and its snoozed asks.
fn counts_of(row: &Row, r: &Reply) -> (Counts, usize) {
    let mut c = Counts::of(&r.panes);
    let z = row.snoozed.len().min(c.blocked);
    c.blocked -= z;
    (c, z)
}

fn counts_json(c: Counts, snoozed: usize) -> Value {
    let n = |n: usize| Value::Int(n as i64);
    Value::object([
        ("blocked", n(c.blocked)),
        ("snoozed", n(snoozed)),
        ("error", n(c.error)),
        ("done", n(c.done)),
        ("working", n(c.working)),
        ("idle", n(c.idle)),
    ])
}

/// Numbers from a host that do not fit are capped rather than wrapped.
fn int(n: u64) -> Value {
    Value::Int(i64::try_from(n).unwrap_or(i64::MAX))
}

fn server_json(s: &Server) -> Value {
    Value::object([
        ("pid", int(s.pid.into())),
        ("start_time", int(s.start_time)),
        ("version", Value::from(s.version.as_str())),
    ])
}

/// `snoozed`: when its snooze ends (Unix time), 0 when none holds it (the panel's rows say it so too; hand check, 2026-12-14). `private`:
/// with panel.ask_text, whether the pane is private (`private::Privacy`): the pane gets `question`, its agent's question (`question_of`), null
/// when none or private; none (the setting off): no such key, and the text nowhere.
pub(crate) fn pane_json(p: &Pane, snoozed: &[(u32, i64)], private: Option<bool>) -> Value {
    let until = snoozed.iter().find(|z| z.0 == p.pane_id).map_or(0, |z| z.1);
    let state = AgentState::from_wire(&p.state);
    let shown = believe(p);
    let text = |s: &str| {
        if s.is_empty() {
            Value::Null
        } else {
            Value::from(s)
        }
    };
    let mut v = Value::object([
        ("session", Value::from(p.session.as_str())),
        ("window", int(p.window_index.into())),
        ("window_id", int(p.window_id.into())),
        ("pane_id", int(p.pane_id.into())),
        ("window_name", Value::from(p.window_name.as_str())),
        ("command", Value::from(p.command.as_str())),
        (
            "state",
            state.map_or(Value::Null, |s| Value::from(s.name())),
        ),
        (
            "block",
            state
                .and_then(AgentState::block)
                .map_or(Value::Null, Value::from),
        ),
        ("claude_session", text(&p.claude_session)),
        ("opencode_session", text(&p.opencode_session)),
        ("window_active", Value::Bool(p.window_active)),
        ("pane_active", Value::Bool(p.pane_active)),
        ("attached", int(p.attached.into())),
        ("activity", int(p.activity)),
        ("path", Value::from(p.path.as_str())),
        ("title", Value::from(p.title.as_str())),
        ("snoozed", Value::Int(until)),
        // believe's: `state` above is the hook's word as it is, `shown` what is counted (null when ended or none)
        (
            "shown",
            shown.state.map_or(Value::Null, |s| Value::from(s.name())),
        ),
        ("degree", Value::from(shown.degree.word())),
        ("why", Value::from(shown.why.word())),
    ]);
    // snapshot4's group of the pane's window, as its own machine's tmux holds it: a name by the bar's rule (group::name_ok), else null; no key
    // where the snapshot does not say (an agent of before); group::tag_panes puts a view tab here's group over either
    if let (Some(g), Value::Object(o)) = (&p.group, &mut v) {
        let named = Some(g.as_str()).filter(|g| crate::group::name_ok(g));
        o.push(("group".to_owned(), named.map_or(Value::Null, Value::from)));
    }
    // the roles its conversation holds, as its pane says them (the services keep that value in step with their records): names only, and only
    // of the pane's own conversation; no key without one
    if let (Some(r), Value::Object(o)) = (p.roles.as_deref().filter(|r| !r.is_empty()), &mut v)
        && let Some((conv, said)) = crate::roles::parse_value(r)
        && conv.holds(p)
    {
        let on: Vec<Value> = said
            .iter()
            .filter(|s| s.on)
            .map(|s| Value::from(s.role.as_str()))
            .collect();
        if !on.is_empty() {
            o.push(("roles".to_owned(), Value::Array(on)));
        }
    }
    if let (Some(private), Value::Object(o)) = (private, &mut v) {
        let q = if private { None } else { question_of(p) };
        o.push(("question".to_owned(), q.map_or(Value::Null, Value::from)));
    }
    v
}

/// The question a pane's agent asks (snapshot5), only while the pane asks as believe judges it: a question kept beside a working state (an
/// agent of another make) or an ended agent's is none. Conversation text, redacted where the snapshot arrived (daneel-transport); shown only
/// with panel.ask_text, never logged, never in the inbox report.
pub fn question_of(p: &Pane) -> Option<&str> {
    match believe(p).state {
        Some(AgentState::Blocked(_)) => p.question.as_deref(),
        _ => None,
    }
}

/// The panes of a list (`Report::json`) as lines to pick from: host, pane id, state, session:window, window name and path, separated by tabs. No field can
/// hold a tab or a line end: `daneel_proto` replaces control characters.
pub fn picker(list: &Value) -> String {
    let mut out = String::new();
    let hosts = list
        .get("data")
        .and_then(|d| d.get("hosts"))
        .and_then(Value::as_array)
        .unwrap_or_default();
    for h in hosts {
        let host = h.get("host").and_then(Value::as_str).unwrap_or_default();
        let failed = h
            .get("error")
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str);
        let panes = h.get("panes").and_then(Value::as_array).unwrap_or_default();
        let rejected = h.get("rejected").and_then(Value::as_i64).unwrap_or(0) > 0;
        if failed.is_none() && rejected {
            let _ = writeln!(out, "{host}\t-\trejected\t-\t-\t-");
        } else if panes.is_empty() {
            let _ = writeln!(out, "{host}\t-\t{}\t-\t-\t-", failed.unwrap_or("empty"));
        }
        let mut seen = Vec::with_capacity(panes.len());
        for p in panes {
            let text = |k| p.get(k).and_then(Value::as_str).unwrap_or("-");
            let int = |k| p.get(k).and_then(Value::as_i64).unwrap_or(-1);
            // In a session group each pane comes once per session.
            let id = int("pane_id");
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            // The last known panes of a host that fails: the reason takes the place of a state that may no longer be so.
            let state = failed.unwrap_or_else(|| text("state"));
            let _ = writeln!(
                out,
                "{host}\t%{id}\t{state}\t{}:{}\t{}\t{}",
                text("session"),
                int("window"),
                text("window_name"),
                text("path")
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ls --json` keeps the hook's word in `state` and adds believe's `shown`, `degree` and `why`; the counts are believe's. A pane killed
    /// with a shell in front again (snapshot2's flags 0 0) is not counted; negative: the agent in front, counted.
    #[test]
    fn ls_says_what_believe_shows() {
        let of = |command: &str| {
            let f = [
                "s", "1", "@7", "%5", "w", command, "ask", "", "", "1", "1", "0", "17", "/tmp/x",
                "t", "0", "0",
            ];
            let line = f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"));
            let text = format!("DANEEL 1 0 hello,snapshot2 UP 42 99 3.8a\n{line}\nEND n\n");
            let reply = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
            let row = Row {
                host: "host-a",
                error: None,
                reply: Some(&reply),
                age: Some(Duration::ZERO),
                snoozed: Vec::new(),
                since: &[],
                asleep_since: None,
                unanswered_since: None,
                limits: None,
            };
            let v = render(&[row], Source::Hosts, None).json;
            let data = v.get("data").expect("data").clone();
            let pane = data
                .get("hosts")
                .and_then(|h| h.as_array())
                .and_then(|h| h.first())
                .and_then(|h| h.get("panes"))
                .and_then(|p| p.as_array())
                .and_then(|p| p.first())
                .expect("a pane")
                .clone();
            let s = |k: &str| pane.get(k).map(Value::to_string).unwrap_or_default();
            let blocked = data
                .get("counts")
                .and_then(|c| c.get("blocked"))
                .and_then(Value::as_i64);
            (s("state"), s("shown"), s("degree"), s("why"), blocked)
        };
        let q = |s: &str| format!("\"{s}\"");
        assert_eq!(
            of("zsh"),
            (
                q("blocked"),
                "null".to_owned(),
                q("ended"),
                q("ended"),
                Some(0)
            )
        );
        assert_eq!(
            of("claude"),
            (
                q("blocked"),
                q("blocked"),
                q("confirmed"),
                q("in_front"),
                Some(1)
            )
        );
    }

    /// L5 run (2026-12-14): the counts of `ls --json` are the bar's, a snoozed ask said apart.
    #[test]
    fn a_snoozed_ask_is_counted_apart() {
        let line = |id: u32, state: &str| {
            let f = [
                "s",
                "1",
                "@7",
                &format!("%{id}"),
                "w n",
                "claude",
                state,
                "",
                "",
                "1",
                "1",
                "0",
                "17",
                "/tmp/x",
                "t",
            ];
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        };
        let text = format!(
            "DANEEL 1 0 hello UP 42 99 3.7b\n{}\n{}\n{}\nEND n\n",
            line(5, "blocked:question"),
            line(6, "ask"),
            line(7, "done")
        );
        let reply = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        // n snoozes, of the panes from %5 on, until 1000 + the pane
        let row = |n: u32| Row {
            host: "host-a",
            error: None,
            reply: Some(&reply),
            age: Some(Duration::ZERO),
            snoozed: (5..5 + n).map(|p| (p, 1000 + i64::from(p))).collect(),
            since: &[],
            asleep_since: None,
            unanswered_since: None,
            limits: None,
        };
        let counts = |rows: &[Row]| {
            let v = render(rows, Source::Service, None).json;
            let data = v.get("data").expect("data").clone();
            let get = |c: &Value, k: &str| c.get(k).and_then(Value::as_i64);
            let total = data.get("counts").expect("counts").clone();
            let host = data
                .get("hosts")
                .and_then(|h| h.as_array())
                .and_then(|h| h.first())
                .and_then(|h| h.get("counts"))
                .expect("host")
                .clone();
            [
                get(&total, "blocked"),
                get(&total, "snoozed"),
                get(&host, "blocked"),
                get(&host, "snoozed"),
                get(&total, "done"),
            ]
        };
        assert_eq!(
            counts(&[row(0)]),
            [Some(2), Some(0), Some(2), Some(0), Some(1)]
        );
        assert_eq!(
            counts(&[row(1)]),
            [Some(1), Some(1), Some(1), Some(1), Some(1)]
        );
        // more snoozes than asks (an ask that ended within the poll): never below none
        assert_eq!(
            counts(&[row(5)]),
            [Some(0), Some(2), Some(0), Some(2), Some(1)]
        );
        // and each pane says whether, and until when
        let v = render(&[row(1)], Source::Service, None).json;
        let panes = v
            .get("data")
            .and_then(|d| d.get("hosts"))
            .and_then(|h| h.as_array())
            .and_then(|h| h.first())
            .and_then(|h| h.get("panes"))
            .and_then(|p| p.as_array())
            .expect("panes");
        let of = |i: usize| panes[i].get("snoozed").and_then(Value::as_i64);
        assert_eq!((of(0), of(1), of(2)), (Some(1005), Some(0), Some(0)));
    }

    /// `ls --json` gives an asking pane's question only with panel.ask_text: off, no `question` key at all, the text nowhere in the
    /// answer; on, the question of a pane that asks and null for every other (a working pane's stale question never, an ended agent's never).
    #[test]
    fn ls_gives_the_question_only_with_the_setting() {
        const Q: &str = "Allow Bash: rm -rf build?";
        // the pane's own shell in front of one whose start command names no agent: an agent that ended
        let line = |id: u32, state: &str, command: &str| {
            let pane = format!("%{id}");
            let (start, own) = if command == "zsh" {
                ("0", "1")
            } else {
                ("1", "-")
            };
            let f = [
                "s", "1", "@7", &pane, "w", command, state, "", "", "1", "1", "0", "17", "/tmp/x",
                "t", "0", start, own, "", Q,
            ];
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        };
        let text = format!(
            "DANEEL 1 0 hello,snapshot5 UP 42 99 3.8a\n{}\n{}\n{}\nEND n\n",
            line(5, "blocked:permission", "claude"),
            line(6, "busy", "claude"),
            line(7, "ask", "zsh")
        );
        let reply = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        assert!(reply.panes.iter().all(|p| p.question.as_deref() == Some(Q)));
        let row = Row {
            host: "host-a",
            error: None,
            reply: Some(&reply),
            age: Some(Duration::ZERO),
            snoozed: Vec::new(),
            since: &[],
            asleep_since: None,
            unanswered_since: None,
            limits: None,
        };
        let panes = |on: bool| {
            let nothing = crate::private::Privacy::default();
            let v = render(
                std::slice::from_ref(&row),
                Source::Service,
                on.then_some(&nothing),
            )
            .json;
            let panes = v
                .get("data")
                .and_then(|d| d.get("hosts"))
                .and_then(|h| h.as_array())
                .and_then(|h| h.first())
                .and_then(|h| h.get("panes"))
                .and_then(|p| p.as_array())
                .expect("panes")
                .to_vec();
            (v.to_string(), panes)
        };
        let (all, off) = panes(false);
        assert!(!all.contains(Q), "{all}");
        assert!(off.iter().all(|p| p.get("question").is_none()), "{all}");
        let (_, on) = panes(true);
        let q = |i: usize| on[i].get("question").cloned();
        assert_eq!(q(0), Some(Value::from(Q)));
        assert_eq!(
            q(1),
            Some(Value::Null),
            "a working pane's question is stale"
        );
        assert_eq!(q(2), Some(Value::Null), "an ended agent asks nothing");
    }
}
