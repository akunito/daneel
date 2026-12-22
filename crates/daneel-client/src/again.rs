//! R1b, r1b-2b (coordinator 04:20): a view whose pane there is gone, or whose tmux there started again, finds that pane again in the service's
//! last answer: by its agent's session id where the pane had one, else by its session and window name; exactly one, or none (never a guess).

use daneel_json::Value;

/// What the view keeps of its pane: its agent's session id (Claude's or OpenCode's; empty when none) and `session:window name`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    pub agent: String,
    pub place: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// `PID-START` of its server, and its pane's number.
    Pane { server: String, pane: String },
    /// The service has no answer of that host yet that can say (none, a failed one, or still of the server that is gone).
    NotYet,
    /// None, or more than one.
    NotFound,
}

fn host<'a>(list: &'a Value, name: &str) -> Option<&'a Value> {
    let hosts = list.get("data")?.get("hosts")?.as_array()?;
    hosts
        .iter()
        .find(|h| h.get("host").and_then(Value::as_str) == Some(name))
}

fn server_of(host: &Value) -> Option<String> {
    let s = host.get("server")?;
    Some(format!(
        "{}-{}",
        s.get("pid")?.as_i64()?,
        s.get("start_time")?.as_i64()?
    ))
}

fn text<'a>(pane: &'a Value, key: &str) -> &'a str {
    pane.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn keys_of(pane: &Value) -> Keys {
    let agent = match text(pane, "claude_session") {
        "" => text(pane, "opencode_session"),
        id => id,
    };
    Keys {
        agent: agent.to_owned(),
        place: format!("{}:{}", text(pane, "session"), text(pane, "window_name")),
    }
}

/// The keys of that pane, as the service saw it last, when that answer is of that server.
pub fn keys(list: &Value, name: &str, server: &str, pane: &str) -> Option<Keys> {
    let h = host(list, name)?;
    if server_of(h)? != server {
        return None;
    }
    let p = h.get("panes")?.as_array()?.iter().find(|p| {
        p.get("pane_id")
            .and_then(Value::as_i64)
            .map(|i| i.to_string())
            .as_deref()
            == Some(pane)
    })?;
    Some(keys_of(p))
}

/// What the view was of: its server and pane, and whether that server is not there any more (agent exit 20) or only the pane (21).
pub struct Lost<'a> {
    pub server: &'a str,
    pub pane: &'a str,
    pub server_gone: bool,
}

/// The pane of these keys in the host's last good answer, if that answer is younger than `since_ms` (the time since the service was asked to
/// look at that host: an older one may still list the pane that is gone, audit). An answer still of a server that is gone says nothing yet;
/// the lost pane itself is never the one; a pane listed once a session it is in (grouped sessions) is one pane.
pub fn find(list: &Value, name: &str, keys: &Keys, lost: &Lost, since_ms: i64) -> Found {
    let Some(h) = host(list, name) else {
        return Found::NotYet;
    };
    if h.get("ok").and_then(Value::as_bool) != Some(true) {
        return Found::NotYet;
    }
    if h.get("age_ms")
        .and_then(Value::as_i64)
        .is_none_or(|age| age >= since_ms)
    {
        return Found::NotYet;
    }
    let Some(server) = server_of(h) else {
        return Found::NotYet;
    };
    if lost.server_gone && lost.server == server {
        return Found::NotYet;
    }
    let panes = h.get("panes").and_then(Value::as_array).unwrap_or_default();
    let by_agent = !keys.agent.is_empty();
    if !by_agent && keys.place == ":" {
        return Found::NotFound;
    }
    let mut one: Option<i64> = None;
    for p in panes {
        let k = keys_of(p);
        if (by_agent && k.agent != keys.agent) || (!by_agent && k.place != keys.place) {
            continue;
        }
        let Some(id) = p.get("pane_id").and_then(Value::as_i64) else {
            return Found::NotFound;
        };
        if server == lost.server && id.to_string() == lost.pane {
            continue;
        }
        match one {
            None => one = Some(id),
            Some(o) if o == id => {}
            Some(_) => return Found::NotFound,
        }
    }
    one.map_or(Found::NotFound, |id| Found::Pane {
        server,
        pane: id.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(ok: bool, server: &str, panes: &[(i64, &str, &str, &str)]) -> Value {
        aged(ok, server, 100, panes)
    }

    fn aged(ok: bool, server: &str, age: i64, panes: &[(i64, &str, &str, &str)]) -> Value {
        let (pid, start) = server.split_once('-').expect("PID-START");
        let panes: Vec<String> = panes
            .iter()
            .map(|(id, s, w, agent)| {
                let agent = if agent.is_empty() { "null".to_owned() } else { format!("\"{agent}\"") };
                format!(r#"{{"pane_id":{id},"session":"{s}","window_name":"{w}","claude_session":{agent},"opencode_session":null}}"#)
            })
            .collect();
        let text = format!(
            r#"{{"ok":true,"data":{{"hosts":[{{"host":"host-a","ok":{ok},"age_ms":{age},"server":{{"pid":{pid},"start_time":{start}}},"panes":[{}]}}]}}}}"#,
            panes.join(",")
        );
        daneel_json::parse(&text).expect("JSON")
    }

    const AFTER: i64 = 1000;

    fn of<'a>(server: &'a str, pane: &'a str, server_gone: bool) -> Lost<'a> {
        Lost {
            server,
            pane,
            server_gone,
        }
    }

    fn by(agent: &str, place: &str) -> Keys {
        Keys {
            agent: agent.to_owned(),
            place: place.to_owned(),
        }
    }

    #[test]
    fn the_keys_of_a_pane_of_that_server() {
        let l = list(
            true,
            "1-2",
            &[(3, "main", "work", "id-1"), (4, "main", "other", "")],
        );
        assert_eq!(
            keys(&l, "host-a", "1-2", "3"),
            Some(by("id-1", "main:work"))
        );
        assert_eq!(keys(&l, "host-a", "1-2", "4"), Some(by("", "main:other")));
        assert_eq!(
            keys(&l, "host-a", "9-9", "3"),
            None,
            "another server's pane 3 is another pane"
        );
        assert_eq!(keys(&l, "host-b", "1-2", "3"), None);
    }

    #[test]
    fn by_the_agent_where_it_had_one_else_by_the_place() {
        let l = list(
            true,
            "5-6",
            &[
                (7, "main", "work", "id-1"),
                (8, "main", "work", ""),
                (9, "main", "notes", ""),
            ],
        );
        let pane = |p: &str| Found::Pane {
            server: "5-6".to_owned(),
            pane: p.to_owned(),
        };
        assert_eq!(
            find(
                &l,
                "host-a",
                &by("id-1", "main:other"),
                &of("1-2", "3", true),
                AFTER
            ),
            pane("7")
        );
        assert_eq!(
            find(
                &l,
                "host-a",
                &by("", "main:notes"),
                &of("1-2", "3", true),
                AFTER
            ),
            pane("9")
        );
        // the agent decides where there was one: its id elsewhere is not the place
        assert_eq!(
            find(
                &l,
                "host-a",
                &by("id-2", "main:notes"),
                &of("1-2", "3", true),
                AFTER
            ),
            Found::NotFound
        );
        // two in that place: none
        assert_eq!(
            find(
                &l,
                "host-a",
                &by("", "main:work"),
                &of("1-2", "3", true),
                AFTER
            ),
            Found::NotFound
        );
        assert_eq!(
            find(
                &l,
                "host-a",
                &by("", "main:gone"),
                &of("1-2", "3", false),
                AFTER
            ),
            Found::NotFound
        );
        assert_eq!(
            find(&l, "host-a", &by("", ":"), &of("1-2", "3", false), AFTER),
            Found::NotFound
        );
    }

    #[test]
    fn an_answer_that_cannot_say_yet() {
        let keys = by("id-1", "main:work");
        let l = list(true, "1-2", &[(7, "main", "work", "id-1")]);
        assert_eq!(
            find(&l, "host-a", &keys, &of("1-2", "3", true), AFTER),
            Found::NotYet,
            "still of the server that is gone"
        );
        assert_eq!(
            find(&l, "host-a", &keys, &of("1-2", "3", false), AFTER),
            Found::Pane {
                server: "1-2".to_owned(),
                pane: "7".to_owned()
            },
            "a pane gone in a server that is still there"
        );
        let failed = list(false, "5-6", &[(7, "main", "work", "id-1")]);
        assert_eq!(
            find(&failed, "host-a", &keys, &of("1-2", "3", true), AFTER),
            Found::NotYet
        );
        assert_eq!(
            find(&l, "host-b", &keys, &of("1-2", "3", false), AFTER),
            Found::NotYet
        );
        // an answer from before the service was asked to look (audit: it may list the pane that is gone)
        let old = aged(true, "1-2", AFTER, &[(7, "main", "work", "id-1")]);
        assert_eq!(
            find(&old, "host-a", &keys, &of("1-2", "3", false), AFTER),
            Found::NotYet
        );
    }

    #[test]
    fn the_lost_pane_is_never_the_one_and_one_pane_is_one() {
        let keys = by("id-1", "main:work");
        // the same server, the pane that is gone still listed: it is not the one
        let l = list(true, "1-2", &[(3, "main", "work", "id-1")]);
        assert_eq!(
            find(&l, "host-a", &keys, &of("1-2", "3", false), AFTER),
            Found::NotFound
        );
        // a window in two sessions (grouped): one pane, listed twice
        let grouped = list(
            true,
            "5-6",
            &[(7, "main", "work", "id-1"), (7, "other", "work", "id-1")],
        );
        assert_eq!(
            find(&grouped, "host-a", &keys, &of("1-2", "3", true), AFTER),
            Found::Pane {
                server: "5-6".to_owned(),
                pane: "7".to_owned()
            }
        );
    }
}
