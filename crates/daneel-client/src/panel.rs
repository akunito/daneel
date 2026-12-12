//! What the panel shows, from the service to whoever draws it. Unlike `ls` it always gets an answer: what is not known is part of it.

use crate::STALE;
use crate::list::{Row, host_json};
use daneel_core::state::{AgentState, Block};
use daneel_json::Value;
use std::time::Duration;

/// Why there is nothing to show, or what there is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Hosts(Vec<HostPanes>),
    /// The service was started with another configuration, or before this one was changed.
    OtherConfig,
    /// One from before there was a panel.
    OtherVersion,
    NoService,
    /// There is one, and it does not say anything that is understood.
    Silent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostPanes {
    pub name: String,
    pub health: Health,
    /// Of what `panes` says; `None`: it has never answered.
    pub age: Option<Duration>,
    pub server: Option<ServerId>,
    /// Each pane once. The last known ones if the host is not well.
    pub panes: Vec<PaneRow>,
    /// Panes whose data did not make sense.
    pub rejected: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Health {
    Ok,
    /// Why it does not answer.
    Failed(String),
    /// It has not been asked yet, or not since the machine was suspended.
    Unknown,
}

/// Pane numbers start again with every tmux server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServerId {
    pub pid: i64,
    pub start_time: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaneRow {
    pub session: String,
    pub window: i64,
    pub pane_id: i64,
    pub window_name: String,
    pub command: String,
    pub state: Option<AgentState>,
    pub path: String,
    pub title: String,
    /// Unix time of the last output in its window, by that host's clock; 0: not known.
    pub activity: i64,
}

impl HostPanes {
    /// What is known of its panes is what is there, or was until just now.
    pub fn counts(&self) -> bool {
        match self.health {
            Health::Ok => true,
            Health::Failed(_) => self.age.is_some_and(|a| a < STALE),
            Health::Unknown => false,
        }
    }
}

/// The second says whether what is known about the host still holds.
pub(crate) fn to_wire<'a>(rows: impl Iterator<Item = (Row<'a>, bool)>) -> Value {
    let hosts = rows.map(|(row, current)| {
        let mut o = host_json(&row, false);
        o.push(("current".to_owned(), Value::Bool(current)));
        Value::Object(o)
    });
    Value::object([("hosts", Value::Array(hosts.collect()))])
}

pub(crate) fn other_config() -> Value {
    Value::object([("other_config", Value::Bool(true))])
}

pub const STATES: usize = 4;

/// The states that have a mark, by `rank`, as the bar's counts and `daneel panel STATE` name them.
pub const STATE_NAMES: [&str; STATES] = ["asks", "error", "done", "working"];

pub fn rank(s: Option<AgentState>) -> Option<usize> {
    match s? {
        AgentState::Blocked(_) => Some(0),
        AgentState::Error => Some(1),
        AgentState::Done => Some(2),
        AgentState::Working => Some(3),
        AgentState::Idle => None,
    }
}

/// For a person.
pub fn waits(p: &PaneRow) -> bool {
    matches!(
        p.state,
        Some(AgentState::Blocked(_) | AgentState::Error | AgentState::Done)
    )
}

/// The panel's order, which `prefix a` and the palette follow too: the most urgent first, of those that wait the oldest first, then where it is.
/// `host`: the host's place in the answer.
pub fn order(host: usize, p: &PaneRow) -> (usize, bool, i64, usize, &str, i64, i64) {
    (
        rank(p.state).unwrap_or(STATES),
        p.state.is_none(),
        match p.activity {
            _ if !waits(p) => 0,
            0 => i64::MAX,
            a => a,
        },
        host,
        &p.session,
        p.window,
        p.pane_id,
    )
}

/// What a state is called, and why it is so where that is known.
pub fn says(s: AgentState) -> (&'static str, &'static str) {
    match s {
        AgentState::Blocked(b) => (
            "asks",
            match b {
                Block::Unspecified => "",
                Block::Question => " a question",
                Block::Permission => " permission",
                Block::Auth => " to be logged in",
            },
        ),
        AgentState::Error => ("error", ""),
        AgentState::Done => ("done", ""),
        AgentState::Working => ("working", ""),
        AgentState::Idle => ("idle", ""),
    }
}

pub fn from_wire(v: &Value) -> Option<Answer> {
    if v.get("other_config").is_some() {
        return Some(Answer::OtherConfig);
    }
    let hosts = v.get("hosts")?.as_array()?.iter().map(host);
    hosts.collect::<Option<_>>().map(Answer::Hosts)
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(str::to_owned)
}

fn host(v: &Value) -> Option<HostPanes> {
    let health = match (v.get("current")?.as_bool()?, v.get("error")) {
        (false, _) => Health::Unknown,
        (true, Some(e)) => Health::Failed(text(e, "message")?),
        (true, None) => Health::Ok,
    };
    let int = |v: &Value, k| v.get(k).and_then(Value::as_i64);
    let age = int(v, "age_ms").and_then(|a| u64::try_from(a).ok());
    let server = v.get("server").and_then(|s| {
        Some(ServerId {
            pid: int(s, "pid")?,
            start_time: int(s, "start_time")?,
        })
    });
    let all = v.get("panes").and_then(Value::as_array).unwrap_or_default();
    let mut panes: Vec<PaneRow> = Vec::with_capacity(all.len());
    let mut seen = std::collections::HashSet::with_capacity(all.len());
    for p in all {
        // In a session group each pane comes once per session.
        if seen.insert(int(p, "pane_id")?) {
            panes.push(pane(p)?);
        }
    }
    Some(HostPanes {
        name: text(v, "host")?,
        health,
        age: age.map(Duration::from_millis),
        server,
        panes,
        rejected: int(v, "rejected").map_or(0, |n| n as usize),
    })
}

fn pane(v: &Value) -> Option<PaneRow> {
    let int = |k| v.get(k).and_then(Value::as_i64);
    let state = v.get("state").and_then(Value::as_str);
    let state = match (state, v.get("block").and_then(Value::as_str)) {
        (Some(s), Some(b)) => AgentState::from_wire(&format!("{s}:{b}")),
        (s, _) => s.and_then(AgentState::from_wire),
    };
    Some(PaneRow {
        session: text(v, "session")?,
        window: int("window")?,
        pane_id: int("pane_id")?,
        window_name: text(v, "window_name")?,
        command: text(v, "command")?,
        state,
        path: text(v, "path")?,
        title: text(v, "title")?,
        activity: int("activity").unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_core::state::Block;
    use daneel_core::{Code, Error};

    #[test]
    fn what_goes_in_comes_out() {
        let line = |id: u32, session: &str, state: &str| {
            let f = [
                session,
                "3",
                "@7",
                &format!("%{id}"),
                "w n",
                "vim",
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
        // The second is the first again, in another session of its group.
        let text = format!(
            "DANEEL 1 0 hello UP 42 99 3.7b\n{}\n{}\n{}\nEND n\n",
            line(5, "s", "blocked:question"),
            line(5, "twin", "blocked:question"),
            line(6, "s", "")
        );
        let reply = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        let e = Error::new(Code::HostTimeout, "no answer").at("x");
        let row = |error, reply| Row {
            host: "host-a",
            error,
            reply,
            age: reply.map(|_| Duration::from_millis(1500)),
        };
        let rows = [
            (row(None, Some(&reply)), true),
            (row(Some(&e), Some(&reply)), true),
            (row(Some(&e), None), false),
            (row(None, None), false),
        ];
        let wire = to_wire(rows.into_iter()).to_string();
        let v = daneel_json::parse(&wire).expect("JSON");
        let Some(Answer::Hosts(hosts)) = from_wire(&v) else {
            panic!("{wire}");
        };
        let health: Vec<&Health> = hosts.iter().map(|h| &h.health).collect();
        let failed = Health::Failed("no answer".to_owned());
        assert_eq!(
            health,
            [&Health::Ok, &failed, &Health::Unknown, &Health::Unknown]
        );
        let server = Some(ServerId {
            pid: 42,
            start_time: 99,
        });
        for h in &hosts[..2] {
            assert_eq!(
                (h.server, h.age),
                (server, Some(Duration::from_millis(1500)))
            );
            let ids: Vec<_> = h
                .panes
                .iter()
                .map(|p| (p.pane_id, p.session.as_str()))
                .collect();
            assert_eq!(ids, [(5, "s"), (6, "s")]);
            assert_eq!(h.panes[0].state, Some(AgentState::Blocked(Block::Question)));
            assert_eq!(h.panes[0].activity, 17);
            assert!(h.counts());
            assert_eq!(h.panes[1].state, None);
        }
        assert!(!hosts[2].counts() && !hosts[3].counts());
        let old = HostPanes {
            age: Some(STALE),
            ..hosts[1].clone()
        };
        assert!(!old.counts());
        assert_eq!((&hosts[3].age, hosts[3].panes.len()), (&None, 0));
        assert_eq!(from_wire(&other_config()), Some(Answer::OtherConfig));
        for bad in ["{}", "[]", r#"{"hosts":1}"#, r#"{"hosts":[{}]}"#] {
            assert_eq!(
                from_wire(&daneel_json::parse(bad).expect("JSON")),
                None,
                "{bad}"
            );
        }
    }
}
