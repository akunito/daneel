//! `daneel wait state HOST SERVER PANE --until STATES` and `daneel wait done HOST SERVER PANE`: the state the running service judges for one
//! pane (`believe`, the hook's word as everything else reads it), asked again every WAIT_STEP until it is one of STATES. Only the agent's own
//! state counts: neither quiet output nor the doubt mark is a state. It reads the service's answers and nothing else: no program, no pane.

use crate::asks::{WAIT_GAP, WAIT_STEP};
use daneel_core::state::AgentState;
use daneel_core::{Code, Error};
use daneel_json::Value;
use std::time::{Duration, Instant};

/// What `--until` takes, in a usage error.
pub const WORDS: &str = "done, asks, idle, busy, error or wait";

/// A set of states, a bit each (`bit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Until(u8);

fn bit(s: AgentState) -> u8 {
    match s {
        AgentState::Idle => 1,
        AgentState::Working => 2,
        AgentState::Done => 4,
        AgentState::Error => 8,
        AgentState::Blocked(_) => 16,
    }
}

impl Until {
    /// `wait done`.
    pub const DONE: Until = Until(4);

    /// A comma list of the panel's words (`asks`, `done`, `error`, `idle`) and the hook's for the other two: `busy` is working, `wait` is idle
    /// (configuration.md: "`idle` or `wait`"). `None`: an empty item or another word.
    pub fn parse(list: &str) -> Option<Until> {
        let mut m = 0;
        for w in list.split(',') {
            m |= match w {
                "idle" | "wait" => 1,
                "busy" => 2,
                "done" => 4,
                "error" => 8,
                "asks" => 16,
                _ => return None,
            };
        }
        Some(Until(m))
    }

    pub fn holds(self, s: AgentState) -> bool {
        self.0 & bit(s) != 0
    }
}

/// A reached state as the answer names it: `--until`'s words, `idle` for both of its.
pub fn word(s: AgentState) -> &'static str {
    match s {
        AgentState::Idle => "idle",
        AgentState::Working => "busy",
        AgentState::Done => "done",
        AgentState::Error => "error",
        AgentState::Blocked(_) => "asks",
    }
}

/// What the service says of the pane, at one ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    /// The host's terminal server in its latest answer; none when that answer found none running, or there is none yet.
    pub server: Option<(u32, u64)>,
    /// The pane is in that answer, on that server.
    pub found: bool,
    /// Its state as judged: none when its agent ended or says none.
    pub state: Option<AgentState>,
    /// Seconds since its host last answered the service; none since the service started.
    pub answered_s: Option<i64>,
    /// The asks' rule (service.rs `stale_after`): not answered within three polls, and never less than 5 s.
    pub stale: bool,
}

impl Seen {
    /// The service's answer (`pane_in`); `None`: not such an answer (a service of before says nothing).
    pub fn from_wire(v: &Value) -> Option<Seen> {
        let server = match v.get("server")? {
            Value::Null => None,
            Value::Str(s) => {
                let (p, t) = s.split_once('-')?;
                Some((p.parse().ok()?, t.parse().ok()?))
            }
            _ => return None,
        };
        Some(Seen {
            server,
            found: v.get("found")?.as_bool()?,
            // a word this version does not know is no state: never one waited for
            state: v
                .get("state")
                .and_then(Value::as_str)
                .and_then(AgentState::from_wire),
            answered_s: v.get("answered_s").and_then(Value::as_i64),
            stale: v.get("stale")?.as_bool()?,
        })
    }
}

/// Why the pane cannot be known any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gone {
    /// Its host has not answered for longer than the stale rule allows (or never, past WAIT_GAP).
    Silent,
    /// Its host's answer no longer has it.
    Closed,
    /// Its host's terminal server is another one, or none runs.
    Server,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Reached(AgentState),
    Wait,
    /// Its host has not answered since the service started (a restart): waited through for WAIT_GAP.
    NotYet,
    Gone(Gone),
}

/// One answer against what is waited for. Freshness first: a stale answer may show a state that is over, so it ends nothing but the wait.
pub fn step(seen: &Seen, server: (u32, u64), until: Until) -> Step {
    if seen.answered_s.is_none() {
        return Step::NotYet;
    }
    if seen.stale {
        return Step::Gone(Gone::Silent);
    }
    if seen.server != Some(server) {
        return Step::Gone(Gone::Server);
    }
    if !seen.found {
        return Step::Gone(Gone::Closed);
    }
    match seen.state {
        Some(s) if until.holds(s) => Step::Reached(s),
        _ => Step::Wait,
    }
}

fn not_known(why: Gone, seen: Option<&Seen>) -> Error {
    let text = match why {
        Gone::Silent => match seen.and_then(|s| s.answered_s) {
            Some(s) => {
                format!("its host has not answered for {s} s: the pane's state is not known")
            }
            None => {
                "its host has not answered since the service started: the pane's state is not known"
                    .to_owned()
            }
        },
        Gone::Closed => "the pane is no longer in its host's answer: it closed".to_owned(),
        Gone::Server => {
            "its host's terminal server is another one now, or none runs: the pane is not known"
                .to_owned()
        }
    };
    Error::new(Code::NotKnown, text)
}

/// Until the pane is in one of `until`'s states: that state. `seen_now` is the service's answer; it is asked again every WAIT_STEP (no poll
/// interval is shorter: `poll.interval_ms` is 500 at least), so the wait ends within one poll after the service saw the change; the socket
/// answers one peer at a time, so a request held open would hold up `ls` and the bar (asks.rs `wait`, measured). `NotKnown` when the pane
/// can no longer be known (`step`); a service that stops answering after it had is waited for WAIT_GAP (a restart), then its error.
pub fn wait(
    seen_now: impl Fn() -> Result<Seen, Error>,
    server: (u32, u64),
    until: Until,
    timeout: Option<Duration>,
) -> Result<AgentState, Error> {
    let start = Instant::now();
    let mut seen = Some(seen_now()?);
    let mut failing: Option<Instant> = None;
    let mut unanswered: Option<Instant> = None;
    loop {
        if let Some(s) = &seen {
            match step(s, server, until) {
                Step::Reached(state) => return Ok(state),
                Step::Gone(why) => return Err(not_known(why, Some(s))),
                Step::NotYet => {
                    if unanswered.get_or_insert_with(Instant::now).elapsed() >= WAIT_GAP {
                        return Err(not_known(Gone::Silent, Some(s)));
                    }
                }
                Step::Wait => unanswered = None,
            }
        }
        let left = timeout.map(|t| t.saturating_sub(start.elapsed()));
        if left == Some(Duration::ZERO) {
            return Err(Error::new(
                Code::Timeout,
                format!(
                    "the pane did not reach it within {} s",
                    timeout.map_or(0, |t| t.as_secs())
                ),
            ));
        }
        std::thread::sleep(left.map_or(WAIT_STEP, |l| l.min(WAIT_STEP)));
        match seen_now() {
            Ok(s) => {
                failing = None;
                seen = Some(s);
            }
            Err(e) => {
                if failing.get_or_insert_with(Instant::now).elapsed() >= WAIT_GAP {
                    return Err(e);
                }
                seen = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_core::state::Block;
    use std::cell::Cell;

    const S: (u32, u64) = (42, 99);

    fn seen(state: Option<AgentState>) -> Seen {
        Seen {
            server: Some(S),
            found: true,
            state,
            answered_s: Some(0),
            stale: false,
        }
    }

    /// The words of `--until` and the states they stand for; `wait` is idle, `busy` working, `asks` every kind of block; anything else, an
    /// empty item among them too, is refused. A reached state is named by the same words.
    #[test]
    fn the_until_words_name_the_judged_states() {
        let all = [
            AgentState::Idle,
            AgentState::Working,
            AgentState::Done,
            AgentState::Error,
            AgentState::Blocked(Block::Unspecified),
            AgentState::Blocked(Block::Permission),
            AgentState::Blocked(Block::Question),
            AgentState::Blocked(Block::Auth),
        ];
        let held = |list: &str| -> Vec<AgentState> {
            let u = Until::parse(list).expect(list);
            all.iter().copied().filter(|s| u.holds(*s)).collect()
        };
        assert_eq!(held("done"), [AgentState::Done]);
        assert_eq!(held("idle"), [AgentState::Idle]);
        assert_eq!(held("wait"), [AgentState::Idle]);
        assert_eq!(held("busy"), [AgentState::Working]);
        assert_eq!(held("error"), [AgentState::Error]);
        assert_eq!(held("asks"), all[4..]);
        assert_eq!(held("done,error"), [AgentState::Done, AgentState::Error]);
        assert_eq!(Until::parse("done"), Some(Until::DONE));
        for bad in [
            "",
            "done,",
            ",done",
            "Done",
            "working",
            "ask",
            "blocked",
            "done error",
            "doubted",
            "quiet",
        ] {
            assert_eq!(Until::parse(bad), None, "{bad:?}");
        }
        let words: Vec<&str> = all.iter().map(|s| word(*s)).collect();
        assert_eq!(
            words,
            [
                "idle", "busy", "done", "error", "asks", "asks", "asks", "asks"
            ]
        );
        for w in words {
            assert!(Until::parse(w).is_some(), "{w}");
        }
    }

    /// A pane already in one of the states returns at once; one in another waits; one with no state (its agent ended, or says none) waits.
    #[test]
    fn already_there_returns_and_another_state_waits() {
        let done = Until::DONE;
        assert_eq!(
            step(&seen(Some(AgentState::Done)), S, done),
            Step::Reached(AgentState::Done)
        );
        assert_eq!(step(&seen(Some(AgentState::Working)), S, done), Step::Wait);
        assert_eq!(step(&seen(None), S, done), Step::Wait);
        let t = Instant::now();
        let got = wait(|| Ok(seen(Some(AgentState::Done))), S, done, None);
        assert_eq!(got, Ok(AgentState::Done));
        assert!(t.elapsed() < WAIT_STEP, "{:?}", t.elapsed());
        let asks = Until::parse("asks,error").expect("words");
        assert_eq!(
            step(&seen(Some(AgentState::Blocked(Block::Permission))), S, asks),
            Step::Reached(AgentState::Blocked(Block::Permission))
        );
    }

    /// Stale (its host has not answered within the rule), closed (not in the answer), another server or none: not known, never reached, even
    /// when the stale answer shows the state waited for. Not answered since the service started: not yet.
    #[test]
    fn stale_closed_and_another_server_are_not_known() {
        let done = Until::DONE;
        let mut s = seen(Some(AgentState::Done));
        s.stale = true;
        s.answered_s = Some(30);
        assert_eq!(step(&s, S, done), Step::Gone(Gone::Silent));
        let mut s = seen(Some(AgentState::Done));
        s.found = false;
        s.state = None;
        assert_eq!(step(&s, S, done), Step::Gone(Gone::Closed));
        let mut s = seen(Some(AgentState::Done));
        s.server = Some((43, 99));
        assert_eq!(step(&s, S, done), Step::Gone(Gone::Server));
        s.server = Some((42, 100));
        assert_eq!(step(&s, S, done), Step::Gone(Gone::Server));
        s.server = None;
        assert_eq!(step(&s, S, done), Step::Gone(Gone::Server));
        let mut s = seen(Some(AgentState::Done));
        s.answered_s = None;
        s.stale = true;
        assert_eq!(step(&s, S, done), Step::NotYet);
        // the stale answer that shows done ends the wait as not known, exit 8
        let mut s = seen(Some(AgentState::Done));
        s.stale = true;
        let e = wait(|| Ok(s.clone()), S, done, None).expect_err("not known");
        assert_eq!(e.code, Code::NotKnown);
        assert_eq!(e.code.exit() as u8, 8);
        let mut s = seen(Some(AgentState::Working));
        s.found = false;
        let e = wait(|| Ok(s.clone()), S, done, None).expect_err("closed");
        assert_eq!(e.code, Code::NotKnown, "{e}");
        assert!(e.message.contains("closed"), "{e}");
    }

    /// The wait goes on until the state comes, asked every WAIT_STEP; a host that goes silent during it ends it not known; the time up is
    /// Timeout; a host never answered is waited for WAIT_GAP; a service that fails at the first ask fails at once.
    #[test]
    fn the_wait_ends_at_the_change_or_not_known() {
        let done = Until::DONE;
        let asked = Cell::new(0);
        let got = wait(
            || {
                asked.set(asked.get() + 1);
                Ok(seen(Some(if asked.get() < 3 {
                    AgentState::Working
                } else {
                    AgentState::Done
                })))
            },
            S,
            done,
            Some(Duration::from_secs(10)),
        );
        assert_eq!(got, Ok(AgentState::Done));
        assert_eq!(asked.get(), 3);
        let asked = Cell::new(0);
        let e = wait(
            || {
                asked.set(asked.get() + 1);
                let mut s = seen(Some(AgentState::Working));
                if asked.get() >= 2 {
                    s.stale = true;
                    s.answered_s = Some(20);
                    // what it showed last was done: still never 0
                    s.state = Some(AgentState::Done);
                }
                Ok(s)
            },
            S,
            done,
            Some(Duration::from_secs(10)),
        )
        .expect_err("silent");
        assert_eq!(e.code, Code::NotKnown, "{e}");
        let t = Instant::now();
        let e = wait(
            || Ok(seen(Some(AgentState::Working))),
            S,
            done,
            Some(Duration::from_secs(1)),
        )
        .expect_err("time up");
        assert_eq!(e.code, Code::Timeout, "{e}");
        assert!(t.elapsed() >= Duration::from_secs(1) && t.elapsed() < Duration::from_millis(1600));
        let e = wait(
            || Err(Error::new(Code::NoService, "none")),
            S,
            done,
            Some(Duration::from_secs(5)),
        )
        .expect_err("no service");
        assert_eq!(e.code, Code::NoService);
        // never answered, then it answers: the wait goes on to the state
        let asked = Cell::new(0);
        let got = wait(
            || {
                asked.set(asked.get() + 1);
                let mut s = seen(Some(AgentState::Done));
                if asked.get() < 3 {
                    s = Seen {
                        server: None,
                        found: false,
                        state: None,
                        answered_s: None,
                        stale: true,
                    };
                }
                Ok(s)
            },
            S,
            done,
            Some(Duration::from_secs(10)),
        );
        assert_eq!(got, Ok(AgentState::Done));
    }

    /// The service's answer read back; a word of a later version is no state; what is not such an answer is none.
    #[test]
    fn the_answer_is_read_from_the_wire() {
        let v = |t: &str| daneel_json::parse(t).expect("JSON");
        assert_eq!(
            Seen::from_wire(&v(
                r#"{"server":"42-99","found":true,"state":"blocked:permission","answered_s":1,"stale":false}"#
            )),
            Some(Seen {
                server: Some(S),
                found: true,
                state: Some(AgentState::Blocked(Block::Permission)),
                answered_s: Some(1),
                stale: false,
            })
        );
        assert_eq!(
            Seen::from_wire(&v(
                r#"{"server":null,"found":false,"state":"later","answered_s":null,"stale":true}"#
            )),
            Some(Seen {
                server: None,
                found: false,
                state: None,
                answered_s: None,
                stale: true,
            })
        );
        for bad in [
            r#"{"asks":[],"next":1}"#,
            r#"{"server":"x","found":true,"stale":false}"#,
            "{}",
        ] {
            assert_eq!(Seen::from_wire(&v(bad)), None, "{bad}");
        }
    }
}
