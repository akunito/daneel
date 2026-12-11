use crate::{Report, Source, ask_all, verdict};
use daneel_core::Error;
use daneel_core::config::Config;
use daneel_core::state::{AgentState, Counts};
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
}

/// Every pane of every enabled host. A host without a tmux server is not a failure here: it has no panes.
pub fn list(config: &Config, runtime: Option<&Path>) -> Result<Report, Error> {
    let answers = ask_all(config, daneel_transport::Role::Ctl, runtime, "snapshot")?;
    let rows: Vec<Row> = answers
        .iter()
        .map(|(h, a)| Row {
            host: &h.name,
            error: a.as_ref().err(),
            reply: a.as_ref().ok(),
            age: a.as_ref().ok().map(|_| Duration::ZERO),
        })
        .collect();
    Ok(render(&rows, Source::Hosts))
}

pub(crate) fn render(rows: &[Row], source: Source) -> Report {
    let mut text = String::new();
    let mut hosts = Vec::with_capacity(rows.len());
    let mut total = Counts::default();
    for row in rows {
        if let Some(e) = row.error {
            let _ = writeln!(text, "{}  -  {e}", row.host);
        }
        // An older answer is shown, but what its agents wait for is no longer known to be true.
        if let Some(r) = row.reply {
            if row.error.is_none() {
                total.add(Counts::of(&r.panes));
            }
            describe(&mut text, row.host, r);
        }
        hosts.push(Value::Object(host_json(row, true)));
    }
    let data = Value::object([
        ("source", Value::from(source.name())),
        ("counts", counts_json(total)),
        ("hosts", Value::Array(hosts)),
    ]);
    Report::new(
        text,
        data,
        verdict(rows.iter().filter_map(|r| r.error), rows.len()),
    )
}

/// `counts`: they take a while where there are very many panes.
pub(crate) fn host_json(row: &Row, counts: bool) -> Vec<(String, Value)> {
    let mut o = vec![
        ("host".to_owned(), Value::from(row.host)),
        ("ok".to_owned(), Value::Bool(row.error.is_none())),
    ];
    if let Some(e) = row.error {
        o.push(("error".to_owned(), e.to_json()));
    }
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
            (
                "panes".to_owned(),
                Value::Array(r.panes.iter().map(pane_json).collect()),
            ),
        ]);
        if counts {
            o.push(("counts".to_owned(), counts_json(Counts::of(&r.panes))));
        }
    }
    o
}

fn describe(text: &mut String, host: &str, r: &Reply) {
    if r.server.is_none() {
        let _ = writeln!(text, "{host}  -  no tmux server");
    }
    for p in &r.panes {
        let state = AgentState::from_wire(&p.state).map_or("-", AgentState::name);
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

fn counts_json(c: Counts) -> Value {
    let n = |n: usize| Value::Int(n as i64);
    Value::object([
        ("blocked", n(c.blocked)),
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

fn pane_json(p: &Pane) -> Value {
    let state = AgentState::from_wire(&p.state);
    let text = |s: &str| {
        if s.is_empty() {
            Value::Null
        } else {
            Value::from(s)
        }
    };
    Value::object([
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
    ])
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
