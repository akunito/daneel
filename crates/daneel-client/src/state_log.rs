//! The service's log of what each pane shows: one line a change, from the answer a poll already has (docs/configuration.md, "The service's
//! log"). Only fixed words go in: the host's configuration key, the pane's number, `believe`'s words and the hook's word when it is a known
//! one. Never a name, a title, a path or a command: those are text a program in the pane can set.

use daneel_core::log::{Level, Logger};
use daneel_core::state::{Degree, Shown, Why, believe, wire_word};
use daneel_json::Value;
use daneel_proto::Reply;
use std::io::Write;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// What the log said last of one host's panes. One per host, in its poll thread; empty when the service starts.
#[derive(Default)]
pub(crate) struct Seen {
    /// The tmux server the panes are of: `None` before the first answer, `Some(None)` after an answer that had no server.
    server: Option<Option<(u32, u64)>>,
    panes: Vec<One>,
}

struct One {
    pane: u32,
    shown: Shown,
    raw: &'static str,
    /// Listed in the answer being read; a session group lists a pane once for each of its sessions.
    here: bool,
}

/// Measured 2026-12-26 on a Ryzen 7 5850U laptop under `taskset -c 0-3` (release, `cargo test --release -p daneel-client --lib
/// state_log::tests::cost_of_a_state_log_poll -- --ignored --nocapture`), 50 panes, 20 000 polls each, three runs, logger writing to `io::sink`: nothing changed
/// 0.55 to 0.61 µs a poll (about 11 ns a pane: a `believe` and a compare); all 50 changed 43 to 49 µs a poll (under 1 µs a line: its JSON,
/// its four strings and a lock). Nothing changed allocates nothing: `believe` and `wire_word` build nothing, the vector is updated in place,
/// and the log is not locked. Not counted by an allocator (that needs `unsafe`, which only daneel-sys has): by reading.
pub(crate) fn note<W: Write>(seen: &mut Seen, host: &str, r: &Reply, log: &Mutex<Logger<W>>) {
    let server = r.server.as_ref().map(|s| (s.pid, s.start_time));
    if seen.server != Some(server) {
        // First sight (the service started, or the host's tmux server is another run, or gone): one line for all, no change per pane.
        // Pane numbers belong to a server run: the old run's panes are not compared with the new one's.
        let after = if seen.server.is_none() {
            "start"
        } else {
            "server"
        };
        seen.server = Some(server);
        seen.panes.clear();
        for p in &r.panes {
            if seen.panes.iter().any(|o| o.pane == p.pane_id) {
                continue;
            }
            seen.panes.push(One {
                pane: p.pane_id,
                shown: believe(p),
                raw: wire_word(&p.state),
                here: false,
            });
        }
        let mut log = lock(log);
        if log.enabled(Level::Info) {
            let agents = seen.panes.iter().filter(|o| o.shown.listed()).count();
            log.event(
                Level::Info,
                "state.first",
                &[
                    ("host", Value::from(host)),
                    ("after", Value::from(after)),
                    ("panes", Value::Int(seen.panes.len() as i64)),
                    ("agents", Value::Int(agents as i64)),
                ],
            );
        }
        return;
    }
    for o in &mut seen.panes {
        o.here = false;
    }
    let mut out: Option<MutexGuard<'_, Logger<W>>> = None;
    for (i, p) in r.panes.iter().enumerate() {
        // the order of the poll before, mostly: its place first
        let at = match seen.panes.get(i) {
            Some(o) if o.pane == p.pane_id => Some(i),
            _ => seen.panes.iter().position(|o| o.pane == p.pane_id),
        };
        let shown = believe(p);
        let raw = wire_word(&p.state);
        let Some(at) = at else {
            seen.panes.push(One {
                pane: p.pane_id,
                shown,
                raw,
                here: true,
            });
            if shown.listed() {
                let from = Value::from("new");
                change(&mut out, log, host, p.pane_id, from, &shown, rule(&shown));
            }
            continue;
        };
        let o = &mut seen.panes[at];
        if o.here {
            continue;
        }
        o.here = true;
        let same =
            (o.shown.state, o.shown.degree, o.shown.why) == (shown.state, shown.degree, shown.why);
        if same && o.raw == raw {
            continue;
        }
        let (was, was_raw) = (o.shown, o.raw);
        o.shown = shown;
        o.raw = raw;
        if !same {
            // the degree and its reason as before: the hook's word moved the state; else the rule did
            let source = if (was.degree, was.why) == (shown.degree, shown.why) {
                Value::Str(format!("hook:{raw}"))
            } else {
                rule(&shown)
            };
            change(&mut out, log, host, p.pane_id, word(&was), &shown, source);
        } else {
            let log = out.get_or_insert_with(|| lock(log));
            if log.enabled(Level::Info) {
                log.event(
                    Level::Info,
                    "state.raw",
                    &[
                        ("host", Value::from(host)),
                        ("pane", Value::Str(format!("%{}", p.pane_id))),
                        ("from", Value::from(was_raw)),
                        ("to", Value::from(raw)),
                        ("shown", word(&shown)),
                    ],
                );
            }
        }
    }
    if seen.panes.iter().all(|o| o.here) {
        return;
    }
    seen.panes.retain(|o| {
        if !o.here && o.shown.listed() {
            let log = out.get_or_insert_with(|| lock(log));
            if log.enabled(Level::Info) {
                log.event(
                    Level::Info,
                    "state.change",
                    &[
                        ("host", Value::from(host)),
                        ("pane", Value::Str(format!("%{}", o.pane))),
                        ("from", word(&o.shown)),
                        ("to", Value::from("gone")),
                        ("source", Value::from("gone")),
                    ],
                );
            }
        }
        o.here
    });
}

fn change<'l, W: Write>(
    out: &mut Option<MutexGuard<'l, Logger<W>>>,
    log: &'l Mutex<Logger<W>>,
    host: &str,
    pane: u32,
    from: Value,
    to: &Shown,
    source: Value,
) {
    let log = out.get_or_insert_with(|| lock(log));
    if !log.enabled(Level::Info) {
        return;
    }
    log.event(
        Level::Info,
        "state.change",
        &[
            ("host", Value::from(host)),
            ("pane", Value::Str(format!("%{pane}"))),
            ("from", from),
            ("to", word(to)),
            ("source", source),
        ],
    );
}

/// `STATE/DEGREE`: `working/confirmed`, `blocked:permission/unconfirmed`, `-/ended` (no state shown).
fn word(s: &Shown) -> Value {
    let state = s.state.map_or("-", |a| a.full_name());
    Value::Str(format!("{state}/{}", s.degree.word()))
}

/// `DEGREE:WHY`, the rule `judge` took: `ended:dead`, `ended:shell`, `unconfirmed:not_in_front`, `confirmed:in_front`…
fn rule(s: &Shown) -> Value {
    let why = match s.why {
        // a shell in front, and no agent in the start command
        Why::Ended => "shell",
        w => w.word(),
    };
    let degree = match s.degree {
        Degree::None => "none",
        d => d.word(),
    };
    Value::Str(format!("{degree}:{why}"))
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing"
)]
mod tests {
    use super::*;
    use daneel_json::parse;
    use daneel_proto::{Agent, Pane, Server};
    use std::sync::Arc;

    #[derive(Clone, Default)]
    struct Buf(Arc<Mutex<Vec<u8>>>);

    impl Write for Buf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            lock(&self.0).extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Buf {
        /// The lines written since the last take, as (ev, k).
        fn take(&self) -> Vec<(String, Value)> {
            let text = String::from_utf8(std::mem::take(&mut *lock(&self.0))).unwrap();
            text.lines()
                .map(|l| {
                    let v = parse(l).expect("every line is JSON");
                    let ev = v.get("ev").and_then(Value::as_str).unwrap().to_owned();
                    (ev, v.get("k").cloned().unwrap_or(Value::Null))
                })
                .collect()
        }
    }

    const HOSTILE: &str = "HOSTILE-4e1a\x1b[31m#{pane_title}\"q'\nNL-9c\x07";

    fn pane(id: u32, command: &str, state: &str) -> Pane {
        Pane {
            session: HOSTILE.to_owned(),
            window_index: 0,
            window_id: id,
            pane_id: id,
            window_name: HOSTILE.to_owned(),
            command: command.to_owned(),
            state: state.to_owned(),
            claude_session: HOSTILE.to_owned(),
            opencode_session: String::new(),
            window_active: true,
            pane_active: true,
            attached: 1,
            activity: 17,
            path: HOSTILE.to_owned(),
            title: HOSTILE.to_owned(),
            dead: false,
            agent_start: Some(false),
        }
    }

    fn reply(pid: u32, panes: Vec<Pane>) -> Reply {
        Reply {
            agent: Agent {
                version: "0".to_owned(),
                capabilities: Vec::new(),
            },
            server: Some(Server {
                pid,
                start_time: 99,
                version: "3.8a".to_owned(),
            }),
            panes,
            rejected: 0,
        }
    }

    fn lab() -> (Buf, Mutex<Logger<Buf>>) {
        let buf = Buf::default();
        let log = Mutex::new(Logger::new(buf.clone(), Level::Info, "client"));
        (buf, log)
    }

    fn k<'v>(v: &'v Value, key: &str) -> &'v str {
        v.get(key)
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("{key} in {v}"))
    }

    #[test]
    fn first_sight_is_one_summary_and_the_same_again_is_nothing() {
        let (buf, log) = lab();
        let mut seen = Seen::default();
        let r = reply(
            42,
            vec![
                pane(1, "claude", "busy"),
                pane(2, "claude", "ask"),
                pane(3, "bash", ""),
            ],
        );
        note(&mut seen, "host-a", &r, &log);
        let lines = buf.take();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0].0, "state.first");
        let v = &lines[0].1;
        assert_eq!((k(v, "host"), k(v, "after")), ("host-a", "start"));
        assert_eq!(v.get("panes"), Some(&Value::Int(3)));
        assert_eq!(v.get("agents"), Some(&Value::Int(2)));
        for _ in 0..3 {
            note(&mut seen, "host-a", &r, &log);
        }
        assert!(buf.take().is_empty());
        // another run of the host's tmux: first sight again, nothing of the old run's panes
        note(
            &mut seen,
            "host-a",
            &reply(43, vec![pane(1, "claude", "done")]),
            &log,
        );
        let lines = buf.take();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(
            (lines[0].0.as_str(), k(&lines[0].1, "after")),
            ("state.first", "server")
        );
    }

    #[test]
    fn a_change_of_what_is_shown_is_one_line_with_its_fields() {
        let (buf, log) = lab();
        let mut seen = Seen::default();
        note(
            &mut seen,
            "host-a",
            &reply(
                42,
                vec![pane(1, "claude", "busy"), pane(2, "claude", "busy")],
            ),
            &log,
        );
        buf.take();
        // the hook's word: ask
        let r = reply(
            42,
            vec![
                pane(1, "claude", "blocked:permission"),
                pane(2, "claude", "busy"),
            ],
        );
        note(&mut seen, "host-a", &r, &log);
        note(&mut seen, "host-a", &r, &log);
        let lines = buf.take();
        assert_eq!(lines.len(), 1, "{lines:?}");
        let (ev, v) = &lines[0];
        assert_eq!(ev, "state.change");
        assert_eq!(
            [
                k(v, "host"),
                k(v, "pane"),
                k(v, "from"),
                k(v, "to"),
                k(v, "source")
            ],
            [
                "host-a",
                "%1",
                "working/confirmed",
                "blocked:permission/confirmed",
                "hook:blocked:permission"
            ]
        );
        // the rule: a shell in front ends it, the word unchanged; a dead pane; another program in front
        let mut dead = pane(2, "claude", "busy");
        dead.dead = true;
        note(
            &mut seen,
            "host-a",
            &reply(42, vec![pane(1, "bash", "blocked:permission"), dead]),
            &log,
        );
        let lines = buf.take();
        assert_eq!(lines.len(), 2, "{lines:?}");
        let got: Vec<_> = lines
            .iter()
            .map(|(_, v)| (k(v, "pane"), k(v, "from"), k(v, "to"), k(v, "source")))
            .collect();
        assert_eq!(
            got,
            [
                (
                    "%1",
                    "blocked:permission/confirmed",
                    "-/ended",
                    "ended:shell"
                ),
                ("%2", "working/confirmed", "-/ended", "ended:dead"),
            ]
        );
        note(
            &mut seen,
            "host-a",
            &reply(42, vec![pane(1, "vi", "blocked:permission")]),
            &log,
        );
        let lines = buf.take();
        let got: Vec<_> = lines
            .iter()
            .map(|(e, v)| {
                (
                    e.as_str(),
                    k(v, "pane"),
                    k(v, "from"),
                    k(v, "to"),
                    k(v, "source"),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                (
                    "state.change",
                    "%1",
                    "-/ended",
                    "blocked:permission/unconfirmed",
                    "unconfirmed:not_in_front"
                ),
                ("state.change", "%2", "-/ended", "gone", "gone"),
            ]
        );
    }

    #[test]
    fn gone_and_new_are_one_line_each_and_a_shell_pane_none() {
        let (buf, log) = lab();
        let mut seen = Seen::default();
        note(
            &mut seen,
            "host-a",
            &reply(42, vec![pane(1, "claude", "busy"), pane(2, "bash", "")]),
            &log,
        );
        buf.take();
        // a session group lists %1 twice: still one pane
        let mut twin = pane(1, "claude", "busy");
        twin.session = "twin".to_owned();
        note(
            &mut seen,
            "host-a",
            &reply(
                42,
                vec![
                    pane(1, "claude", "busy"),
                    twin,
                    pane(4, "claude", "done"),
                    pane(5, "bash", ""),
                ],
            ),
            &log,
        );
        let lines = buf.take();
        let got: Vec<_> = lines
            .iter()
            .map(|(_, v)| (k(v, "pane"), k(v, "from"), k(v, "to"), k(v, "source")))
            .collect();
        // %2, a shell, went: nothing; %5, a shell, came: nothing
        assert_eq!(got, [("%4", "new", "done/confirmed", "confirmed:in_front")]);
        note(
            &mut seen,
            "host-a",
            &reply(42, vec![pane(4, "claude", "done"), pane(5, "bash", "")]),
            &log,
        );
        let lines = buf.take();
        let got: Vec<_> = lines
            .iter()
            .map(|(_, v)| (k(v, "pane"), k(v, "from"), k(v, "to"), k(v, "source")))
            .collect();
        assert_eq!(got, [("%1", "working/confirmed", "gone", "gone")]);
        note(
            &mut seen,
            "host-a",
            &reply(42, vec![pane(4, "claude", "done"), pane(5, "bash", "")]),
            &log,
        );
        assert!(buf.take().is_empty());
    }

    #[test]
    fn a_change_of_the_word_alone_is_logged_as_raw() {
        let (buf, log) = lab();
        let mut seen = Seen::default();
        note(
            &mut seen,
            "host-a",
            &reply(
                42,
                vec![
                    pane(1, "claude", "busy"),
                    pane(2, "bash", "done"),
                    pane(3, "bash", ""),
                ],
            ),
            &log,
        );
        buf.take();
        // busy and working are one state; an ended pane's word moves and it stays ended; a word not known on a shell is `unknown`, never itself
        note(
            &mut seen,
            "host-a",
            &reply(
                42,
                vec![
                    pane(1, "claude", "working"),
                    pane(2, "bash", "busy"),
                    pane(3, "bash", ""),
                ],
            ),
            &log,
        );
        note(
            &mut seen,
            "host-a",
            &reply(
                42,
                vec![
                    pane(1, "claude", "working"),
                    pane(2, "bash", "busy"),
                    pane(3, "bash", "CANARY-51d0"),
                ],
            ),
            &log,
        );
        let lines = buf.take();
        let got: Vec<_> = lines
            .iter()
            .map(|(e, v)| {
                (
                    e.as_str(),
                    k(v, "pane"),
                    k(v, "from"),
                    k(v, "to"),
                    k(v, "shown"),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("state.raw", "%1", "busy", "working", "working/confirmed"),
                ("state.raw", "%2", "done", "busy", "-/ended"),
                ("state.raw", "%3", "-", "unknown", "-/none"),
            ]
        );
        // an unknown word over an agent in front is a change of what is shown: no state any more
        note(
            &mut seen,
            "host-a",
            &reply(
                42,
                vec![
                    pane(1, "claude", "CANARY-51d0"),
                    pane(2, "bash", "busy"),
                    pane(3, "bash", "CANARY-51d0"),
                ],
            ),
            &log,
        );
        let lines = buf.take();
        let got: Vec<_> = lines
            .iter()
            .map(|(e, v)| {
                (
                    e.as_str(),
                    k(v, "pane"),
                    k(v, "from"),
                    k(v, "to"),
                    k(v, "source"),
                )
            })
            .collect();
        assert_eq!(
            got,
            [(
                "state.change",
                "%1",
                "working/confirmed",
                "-/no_state",
                "no_state:no_state"
            )]
        );
    }

    /// The negative of the guard below: a line that said a pane's names would carry the marker, and the check sees it.
    #[test]
    fn no_name_reaches_the_log() {
        let (buf, log) = lab();
        let mut seen = Seen::default();
        for r in [
            reply(
                42,
                vec![pane(1, "claude", "busy"), pane(2, "claude", HOSTILE)],
            ),
            reply(
                42,
                vec![
                    pane(1, "claude", "ask"),
                    pane(2, "claude", "busy"),
                    pane(3, "claude", "done"),
                ],
            ),
            reply(42, vec![pane(1, "bash", "ask")]),
            reply(43, vec![pane(1, "claude", "ask")]),
        ] {
            note(&mut seen, "host-a", &r, &log);
        }
        let text = String::from_utf8(lock(&buf.0).clone()).unwrap();
        assert!(text.lines().count() >= 6, "{text}");
        assert!(!marked(&text), "{text}");
        let mut said = String::new();
        daneel_json::write_str(&mut said, HOSTILE);
        assert!(marked(&said), "the check cannot see the marker");
    }

    /// Any part of `HOSTILE`, raw or as JSON writes it.
    pub(crate) fn marked(text: &str) -> bool {
        [
            "HOSTILE-4e1a",
            "#{",
            "\x1b",
            "\\u001b",
            "q'",
            "\"q",
            "NL-9c",
            "\x07",
            "\\u0007",
        ]
        .iter()
        .any(|p| text.contains(p))
    }

    /// The cost per poll written at `note`. `cargo test --release -p daneel-client state_log::tests::cost_of_a_state_log_poll -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement"]
    fn cost_of_a_state_log_poll() {
        let log = Mutex::new(Logger::new(std::io::sink(), Level::Info, "client"));
        let words = ["busy", "ask"];
        let polls: Vec<Reply> = (0..2)
            .map(|n| reply(42, (0..50).map(|i| pane(i, "claude", words[n])).collect()))
            .collect();
        let rounds = 20_000;
        let mut seen = Seen::default();
        note(&mut seen, "host-a", &polls[0], &log);
        let t = std::time::Instant::now();
        for _ in 0..rounds {
            note(&mut seen, "host-a", std::hint::black_box(&polls[0]), &log);
        }
        let same = t.elapsed() / rounds;
        let t = std::time::Instant::now();
        for n in 0..rounds {
            note(
                &mut seen,
                "host-a",
                std::hint::black_box(&polls[(n % 2) as usize]),
                &log,
            );
        }
        let all = t.elapsed() / rounds;
        println!("50 panes: nothing changed {same:?} a poll, all changed {all:?} a poll");
    }
}
