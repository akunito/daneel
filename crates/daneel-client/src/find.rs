//! `daneel find` and the palette's Find in conversations: every enabled host asked at once for the conversations that hold some
//! words (daneel_transport::find, each context already redacted there), merged newest first by the message's time; one that a live pane holds
//! says where. A host that was not read whole, or that failed, is said: "nothing found" is never said over what was not read.
//!
//! `daneel find` run by an agent, or by a caller that cannot be placed, gets the conversations that are private here only as a number
//! (`search_for`): a label, not a sandbox, since any process of the user can read the transcripts themselves. The palette is a person's.

use crate::panel::{HostPanes, ServerId};
use crate::{Report, verdict};
use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
use daneel_json::Value;
use daneel_transport::find::{Finds, Found, Unread};
use std::fmt::Write as _;
use std::path::Path;

/// Where a found conversation runs now: the pane whose `@claude_session` it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Live<'h> {
    pub host: &'h str,
    pub server: ServerId,
    pub pane: i64,
}

/// One conversation found on one host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub host: String,
    pub found: Found,
    /// The message's time in ms since 1970, as its transcript says it; none when it says none that reads.
    pub at: Option<i64>,
    /// The live pane's host, server and pane (`Live`, owned).
    pub live: Option<(String, ServerId, i64)>,
}

/// How a host's reading went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub host: String,
    /// What of it was not read, which may hold more.
    pub unread: Option<Unread>,
    pub error: Option<Error>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Search {
    /// Newest first.
    pub hits: Vec<Hit>,
    /// In the configuration's order.
    pub hosts: Vec<Read>,
    /// How many more were found that this caller does not get (`search_for`).
    pub private: usize,
}

pub use daneel_transport::find::words_ok;

/// What `words_ok` takes, said.
pub const WORDS_RULE: &str = "at most 8 words, each 1 to 64 bytes, no control character";

/// Every enabled host at once, each on a thread of its own with its own error: one slow host holds up nothing but its own answer, at most
/// the transport's deadline. Words of another shape are refused before anything is asked.
pub fn search(config: &Config, words: &[String]) -> Result<Search, Error> {
    if !words_ok(words) {
        return Err(Error::new(Code::Usage, WORDS_RULE));
    }
    let hosts: Vec<&Host> = config.enabled_hosts().collect();
    if hosts.is_empty() {
        return Err(Error::new(
            Code::NoHosts,
            "the configuration has no enabled hosts",
        ));
    }
    let per = std::thread::scope(|s| {
        let threads: Vec<_> = hosts
            .iter()
            .map(|&h| {
                std::thread::Builder::new()
                    .spawn_scoped(s, move || daneel_transport::find::find(config, h, words))
            })
            .collect();
        hosts
            .iter()
            .zip(threads)
            .map(|(h, t)| {
                let got = match t {
                    Ok(t) => t
                        .join()
                        .unwrap_or_else(|_| Err(Error::new(Code::Spawn, "internal error"))),
                    Err(e) => Err(Error::new(Code::Spawn, format!("no thread to ask it: {e}"))),
                };
                (h.name.clone(), got)
            })
            .collect()
    });
    Ok(merge(per))
}

/// `daneel find`'s: the same for `caller` (`asks::caller_from`). A placed pane of this machine with no agent in it gets all; any other caller
/// everything but the conversations that this machine's service says are private, which are counted. Without a service nobody knows them: then
/// only such a pane, asked of the terminal server itself, gets an answer, and the rest a refusal, before any host is asked.
pub fn search_for(
    config: &Config,
    runtime: Option<&Path>,
    caller: Option<(u32, u32)>,
    words: &[String],
) -> Result<Search, Error> {
    let ask = |ids: &[&str]| match runtime {
        Some(r) => crate::service::private_found(config, r, caller, ids),
        None => Err(Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set")),
    };
    match ask(&[]) {
        Ok(None) => return search(config, words),
        Ok(Some(_)) => {}
        Err(_) if crate::service::plain_here(config, runtime, caller) => {
            return search(config, words);
        }
        Err(e) => {
            return Err(Error::new(
                e.code,
                format!(
                    "an agent, or a caller that is in no pane of this machine's terminal server, gets no conversations while no service can say which are private: {} (a shell's pane needs none)",
                    e.said_bare()
                ),
            ));
        }
    }
    let mut s = search(config, words)?;
    let ids: Vec<&str> = s.hits.iter().map(|h| h.found.session.as_str()).collect();
    if let Some(private) = ask(&ids)? {
        s.withhold(&private);
    }
    Ok(s)
}

/// The hosts' answers as one list, newest first by the message's time (a time that does not read goes last), a host's own order kept among
/// equal times; each host's cut and error kept beside.
pub fn merge(per: Vec<(String, Result<Finds, Error>)>) -> Search {
    let mut s = Search {
        hits: Vec::new(),
        hosts: Vec::with_capacity(per.len()),
        private: 0,
    };
    for (host, got) in per {
        match got {
            Ok(f) => {
                s.hits.extend(f.found.into_iter().map(|found| Hit {
                    at: crate::clock::iso_ms(&found.time),
                    host: host.clone(),
                    found,
                    live: None,
                }));
                s.hosts.push(Read {
                    host,
                    unread: f.unread,
                    error: None,
                });
            }
            Err(e) => s.hosts.push(Read {
                host,
                unread: None,
                error: Some(e),
            }),
        }
    }
    // stable: equal times keep the hosts' order and each host's own
    s.hits
        .sort_by_key(|h| std::cmp::Reverse(h.at.unwrap_or(i64::MIN)));
    s
}

impl Search {
    /// The hits of these conversations left out, and counted.
    fn withhold(&mut self, private: &[String]) {
        let all = self.hits.len();
        self.hits.retain(|h| !private.contains(&h.found.session));
        self.private += all - self.hits.len();
    }

    /// Each hit that a live pane holds, by `live(session)`.
    pub fn mark_live<'h>(&mut self, live: impl Fn(&str) -> Option<Live<'h>>) {
        for h in &mut self.hits {
            h.live = live(&h.found.session).map(|l| (l.host.to_owned(), l.server, l.pane));
        }
    }

    /// Live from the panel's rows (the running service's): the pane whose conversation it is, on a host with a server.
    pub fn live_in_rows(&mut self, hosts: &[HostPanes]) {
        self.mark_live(|id| {
            hosts.iter().find_map(|h| {
                let server = h.server?;
                let p = h
                    .panes
                    .iter()
                    .find(|p| p.claude_session.as_ref().is_some_and(|s| s.as_str() == id))?;
                Some(Live {
                    host: &h.name,
                    server,
                    pane: p.pane_id,
                })
            })
        });
    }

    /// Live from a list's envelope (`ls --json`'s: the service's cached one, or one `ls` of the hosts).
    pub fn live_in_list(&mut self, list: &Value) {
        let hosts = list
            .get("data")
            .and_then(|d| d.get("hosts"))
            .and_then(Value::as_array)
            .unwrap_or_default();
        self.mark_live(|id| {
            hosts.iter().find_map(|h| {
                let host = h.get("host")?.as_str()?;
                let server = h.get("server")?;
                let server = ServerId {
                    pid: server.get("pid")?.as_i64()?,
                    start_time: server.get("start_time")?.as_i64()?,
                };
                let pane = h
                    .get("panes")?
                    .as_array()?
                    .iter()
                    .find(|p| p.get("claude_session").and_then(Value::as_str) == Some(id))?;
                Some(Live {
                    host,
                    server,
                    pane: pane.get("pane_id")?.as_i64()?,
                })
            })
        });
    }

    /// Whether every host was read whole.
    pub fn all_read(&self) -> bool {
        self.hosts
            .iter()
            .all(|r| r.unread.is_none() && r.error.is_none())
    }

    /// What was not read, for "nothing found in what was read; not read: …": a failed host by its name, one not read whole as `part of NAME`.
    pub fn not_read(&self) -> String {
        let mut s = String::new();
        for r in &self.hosts {
            if r.error.is_none() && r.unread.is_none() {
                continue;
            }
            if !s.is_empty() {
                s.push_str(", ");
            }
            if r.error.is_none() {
                s.push_str("part of ");
            }
            s.push_str(&r.host);
        }
        s
    }

    /// The lines under the hits, or in their place: each failed host and its error, what was not read of each other one, how many private
    /// ones were left out; none found at all: "nothing found", or what was not read.
    pub fn notes(&self) -> String {
        let mut t = String::new();
        for r in &self.hosts {
            match &r.error {
                Some(e) => {
                    let _ = writeln!(t, "{}  -  {e}", r.host);
                }
                None => {
                    if let Some(u) = &r.unread {
                        let _ = writeln!(t, "not all of {} was read{}", r.host, how_far(u));
                    }
                }
            }
        }
        if self.private > 0 {
            let _ = writeln!(t, "{} in private sessions", self.private);
        }
        if self.hits.is_empty() && self.private == 0 {
            if self.all_read() {
                t.push_str("nothing found\n");
            } else {
                let _ = writeln!(
                    t,
                    "nothing found in what was read; not read: {}",
                    self.not_read()
                );
            }
        }
        t
    }

    /// One line a hit: host, time where the clock is (`now`, `offset`), folder, where it is live, the context; then the notes.
    pub fn text(&self, now: i64, offset: i64) -> String {
        let mut t = String::new();
        let times: Vec<String> = self
            .hits
            .iter()
            .map(|h| {
                h.at.map_or_else(
                    || "-".to_owned(),
                    |ms| crate::clock::short(ms.div_euclid(1000), now, offset),
                )
            })
            .collect();
        let host_w = self
            .hits
            .iter()
            .map(|h| h.host.chars().count())
            .max()
            .unwrap_or(0);
        let time_w = times.iter().map(|t| t.chars().count()).max().unwrap_or(0);
        for (h, time) in self.hits.iter().zip(&times) {
            let _ = write!(t, "{:host_w$}  {time:time_w$}  {}", h.host, h.found.folder);
            if let Some((host, server, pane)) = &h.live {
                let _ = write!(
                    t,
                    "  live: {host} {}-{} %{pane}",
                    server.pid, server.start_time
                );
            }
            if !h.found.context.is_empty() {
                let _ = write!(t, "  {}", h.found.context);
            }
            t.push('\n');
        }
        t.push_str(&self.notes());
        t
    }

    /// `--json`'s data: `found` (host, session, time, folder, context, live: {host, server, pane} or null), `private` (how many were
    /// left out) and `hosts` (host, unread: {read, all, ends, more} or null, error).
    pub fn json(&self) -> Value {
        let found = self
            .hits
            .iter()
            .map(|h| {
                Value::object([
                    ("host", Value::from(h.host.as_str())),
                    ("session", Value::from(h.found.session.as_str())),
                    ("time", Value::from(h.found.time.as_str())),
                    ("folder", Value::from(h.found.folder.as_str())),
                    ("context", Value::from(h.found.context.as_str())),
                    (
                        "live",
                        h.live.as_ref().map_or(Value::Null, |(host, server, pane)| {
                            Value::object([
                                ("host", Value::from(host.as_str())),
                                (
                                    "server",
                                    Value::from(format!("{}-{}", server.pid, server.start_time)),
                                ),
                                ("pane", Value::from(*pane)),
                            ])
                        }),
                    ),
                ])
            })
            .collect::<Vec<_>>();
        let hosts = self
            .hosts
            .iter()
            .map(|r| {
                Value::object([
                    ("host", Value::from(r.host.as_str())),
                    (
                        "unread",
                        r.unread.map_or(Value::Null, |u| {
                            Value::object([
                                ("read", Value::Int(u.read as i64)),
                                ("all", Value::Int(u.all as i64)),
                                ("ends", Value::Int(u.ends as i64)),
                                ("more", Value::from(u.more)),
                            ])
                        }),
                    ),
                    (
                        "error",
                        r.error.as_ref().map_or(Value::Null, Error::to_json),
                    ),
                ])
            })
            .collect::<Vec<_>>();
        Value::object([
            ("found", Value::from(found)),
            ("private", Value::Int(self.private as i64)),
            ("hosts", Value::from(hosts)),
        ])
    }

    /// For the CLI: the text, the envelope and the exit as the other read commands have them (some hosts failed: 4; all: the first error's).
    pub fn report(&self, now: i64, offset: i64) -> Report {
        Report::new(
            self.text(now, offset),
            self.json(),
            verdict(
                self.hosts.iter().filter_map(|r| r.error.as_ref()),
                self.hosts.len(),
            ),
        )
    }
}

/// `: searched the newest 228 of 596 conversations, of 20 only the end; some could not be read`.
fn how_far(u: &Unread) -> String {
    let mut s = String::new();
    if u.all > 0 {
        let _ = write!(
            s,
            ": searched the newest {} of {} conversations",
            u.read, u.all
        );
        if u.ends > 0 {
            let _ = write!(s, ", of {} only the end", u.ends);
        }
    }
    if u.more {
        s.push_str(if s.is_empty() { ": " } else { "; " });
        s.push_str("some could not be read");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_core::Exit;

    fn found(n: u32, time: &str, context: &str) -> Found {
        Found {
            session: format!("{n:08x}-9b3d-4e5f-a6b7-c8d9e0f1a2b3"),
            time: time.to_owned(),
            folder: format!("/w/{n}"),
            context: context.to_owned(),
        }
    }

    const CUT: Unread = Unread {
        read: 228,
        all: 596,
        ends: 20,
        more: false,
    };

    fn finds(found: Vec<Found>, cut: bool) -> Result<Finds, Error> {
        Ok(Finds {
            found,
            unread: cut.then_some(CUT),
        })
    }

    fn sessions(s: &Search) -> Vec<(String, u32)> {
        s.hits
            .iter()
            .map(|h| {
                (
                    h.host.clone(),
                    u32::from_str_radix(&h.found.session[..8], 16).unwrap_or(0),
                )
            })
            .collect()
    }

    /// Newest first across hosts by the message's time (an offset read as such), a time that does not read last, equal times in the hosts' order.
    #[test]
    fn the_hosts_finds_merge_newest_first() {
        let s = merge(vec![
            (
                "host-a".into(),
                finds(
                    vec![
                        found(1, "2026-12-27T09:00:00.000Z", "a"),
                        found(2, "2026-12-26T10:00:00Z", "b"),
                        found(3, "", "c"),
                    ],
                    false,
                ),
            ),
            (
                "host-b".into(),
                finds(
                    vec![
                        // 08:30 UTC
                        found(4, "2026-12-27T09:30:00+01:00", "d"),
                        found(5, "2026-12-26T10:00:00Z", "e"),
                    ],
                    false,
                ),
            ),
        ]);
        let host = |h: &str, n: u32| (h.to_owned(), n);
        assert_eq!(
            sessions(&s),
            [
                host("host-a", 1),
                host("host-b", 4),
                host("host-a", 2),
                host("host-b", 5),
                host("host-a", 3)
            ]
        );
        assert!(s.all_read());
    }

    /// A cut host is said as not all read, a failed one with its error; with nothing found then, never "nothing found" alone.
    #[test]
    fn a_cut_or_failed_host_is_said_and_never_nothing_found() {
        let now = 1_797_180_750;
        let failed = || {
            Err(Error::new(
                Code::HostTimeout,
                "the host did not answer in time",
            ))
        };
        let s = merge(vec![
            ("host-a".into(), finds(vec![], true)),
            ("host-b".into(), failed()),
            ("host-c".into(), finds(vec![], false)),
        ]);
        let t = s.text(now, 0);
        assert!(t.contains("not all of host-a was read: searched the newest 228 of 596 conversations, of 20 only the end\n"), "{t}");
        assert!(
            t.contains("host-b  -  the host did not answer in time\n"),
            "{t}"
        );
        assert!(
            t.ends_with("nothing found in what was read; not read: part of host-a, host-b\n"),
            "{t}"
        );
        assert!(!t.lines().any(|l| l == "nothing found"), "{t}");
        assert!(!t.contains("host-c"), "{t}");
        // everything read, nothing there: that is nothing found
        let s = merge(vec![("host-c".into(), finds(vec![], false))]);
        assert_eq!(s.text(now, 0), "nothing found\n");
        // found on one, the other cut: the hits, then the cut said
        let s = merge(vec![
            (
                "host-a".into(),
                finds(
                    vec![found(1, "2026-12-13T16:52:30Z", "the parked host")],
                    true,
                ),
            ),
            ("host-c".into(), finds(vec![], false)),
        ]);
        assert_eq!(
            s.text(now + 60, 0),
            "host-a  16:52  /w/1  the parked host\nnot all of host-a was read: searched the newest 228 of 596 conversations, of 20 only the end\n"
        );
    }

    /// Some hosts failed: 4, as `ls`; all of them: the transport's error's own exit; a cut is no failure.
    #[test]
    fn the_exit_is_the_read_commands() {
        let timeout = || Err(Error::new(Code::HostTimeout, "late"));
        let r = merge(vec![("a".into(), finds(vec![], true))]).report(0, 0);
        assert_eq!(r.exit, Exit::Ok);
        let r = merge(vec![
            ("a".into(), finds(vec![], false)),
            ("b".into(), timeout()),
        ])
        .report(0, 0);
        assert_eq!(r.exit, Exit::Partial);
        let r = merge(vec![("a".into(), timeout()), ("b".into(), timeout())]).report(0, 0);
        assert_eq!(r.exit, Code::HostTimeout.exit());
        assert_eq!(r.json.get("ok").and_then(Value::as_bool), Some(false));
    }

    /// `--json`: found entries with host, session, time, folder, context and live (null, or host, server, pane), and each host's unread and error.
    #[test]
    fn the_json_has_every_field() {
        let mut s = merge(vec![
            (
                "host-a".into(),
                finds(
                    vec![
                        found(1, "2026-12-27T09:00:00Z", "one"),
                        found(2, "2026-12-27T08:00:00Z", "two"),
                    ],
                    true,
                ),
            ),
            (
                "host-b".into(),
                Err(Error::new(Code::AgentMissing, "too old")),
            ),
        ]);
        let one = found(1, "", "").session;
        s.mark_live(|id| {
            (id == one).then_some(Live {
                host: "host-c",
                server: ServerId {
                    pid: 42,
                    start_time: 99,
                },
                pane: 7,
            })
        });
        let v = s.json();
        let text = v.to_string();
        assert_eq!(
            v.get("found")
                .and_then(Value::as_array)
                .map(|a| a[0].to_string()),
            Some(format!(
                r#"{{"host":"host-a","session":"{one}","time":"2026-12-27T09:00:00Z","folder":"/w/1","context":"one","live":{{"host":"host-c","server":"42-99","pane":7}}}}"#
            )),
            "{text}"
        );
        assert!(text.contains(r#""context":"two","live":null}"#), "{text}");
        let hosts = v.get("hosts").and_then(Value::as_array).unwrap_or_default();
        assert_eq!(
            hosts[0].to_string(),
            r#"{"host":"host-a","unread":{"read":228,"all":596,"ends":20,"more":false},"error":null}"#
        );
        assert_eq!(
            hosts[1]
                .get("error")
                .and_then(|e| e.get("code"))
                .and_then(Value::as_str),
            Some("agent_missing"),
            "{text}"
        );
        assert_eq!(hosts[1].get("unread"), Some(&Value::Null));
        // the line says where it is live, as `daneel open` takes it
        let t = s.text(1_797_180_750, 0);
        assert!(t.contains("/w/1  live: host-c 42-99 %7  one\n"), "{t}");
    }

    /// Live from a list's envelope: the pane whose claude_session it is, with its host's server.
    #[test]
    fn live_is_read_from_a_list() {
        let mut s = merge(vec![(
            "host-a".into(),
            finds(vec![found(1, "", "x"), found(2, "", "y")], false),
        )]);
        let one = found(1, "", "").session;
        let list = daneel_json::parse(&format!(
            r#"{{"ok":true,"data":{{"hosts":[{{"host":"host-b","server":null,"panes":[]}},{{"host":"host-d","server":{{"pid":5,"start_time":6}},"panes":[{{"pane_id":3,"claude_session":null}},{{"pane_id":4,"claude_session":"{one}"}}]}}]}}}}"#
        ))
        .unwrap_or(Value::Null);
        s.live_in_list(&list);
        assert_eq!(
            s.hits[0].live,
            Some((
                "host-d".to_owned(),
                ServerId {
                    pid: 5,
                    start_time: 6
                },
                4
            ))
        );
        assert_eq!(s.hits[1].live, None);
    }

    /// What was not read is said as far as it is known.
    #[test]
    fn how_far_a_host_was_read_is_said() {
        assert_eq!(how_far(&Unread::default()), "");
        let u = Unread {
            more: true,
            ..Unread::default()
        };
        assert_eq!(how_far(&u), ": some could not be read");
        let u = Unread {
            read: 5,
            all: 6,
            ends: 0,
            more: true,
        };
        assert_eq!(
            how_far(&u),
            ": searched the newest 5 of 6 conversations; some could not be read"
        );
    }

    /// Private ones are left out and counted, and nothing else of them is said; with only those found it is not "nothing found".
    #[test]
    fn private_ones_are_only_counted() {
        let mut s = merge(vec![(
            "host-a".into(),
            finds(
                vec![
                    found(1, "2026-12-27T09:00:00Z", "one"),
                    found(2, "2026-12-27T08:00:00Z", "two"),
                ],
                false,
            ),
        )]);
        s.withhold(&[found(1, "", "").session]);
        let t = s.text(1_797_180_750, 0);
        assert!(
            t.contains("two") && t.ends_with("\n1 in private sessions\n"),
            "{t}"
        );
        assert!(!t.contains("one") && !t.contains("/w/1"), "{t}");
        assert!(s.json().to_string().contains(r#""private":1"#));
        s.withhold(&[found(2, "", "").session]);
        assert_eq!(s.text(0, 0), "2 in private sessions\n");
        assert!(!s.json().to_string().contains("/w/"));
    }
}
