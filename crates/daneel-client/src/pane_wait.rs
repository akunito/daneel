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
    /// Lines were left out of that answer (a bad line, past MAX_PANES): a pane it lacks may be there still.
    pub partial: bool,
    /// Its state as judged: none when its agent ended or says none.
    pub state: Option<AgentState>,
    /// Seconds since its host last answered the service; none since the service started.
    pub answered_s: Option<i64>,
    /// The asks' rule (service.rs `stale_after`): not answered within three polls, and never less than 5 s.
    pub stale: bool,
    /// The number of the host's poll that answer came from (0: none), and how many of its polls had started when the service answered, both
    /// counted by the service in its run.
    pub poll: u64,
    pub polls: u64,
    /// The service's run (its process id and start): another one counts its polls from 0.
    pub run: (u32, i64),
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
        let count = |k| {
            v.get(k)
                .and_then(Value::as_i64)
                .and_then(|n| u64::try_from(n).ok())
        };
        let (pid, at) = v.get("run")?.as_str()?.split_once('-')?;
        Some(Seen {
            server,
            found: v.get("found")?.as_bool()?,
            partial: v.get("partial")?.as_bool()?,
            // a word this version does not know is no state: never one waited for
            state: v
                .get("state")
                .and_then(Value::as_str)
                .and_then(AgentState::from_wire),
            answered_s: v.get("answered_s").and_then(Value::as_i64),
            stale: v.get("stale")?.as_bool()?,
            poll: count("poll")?,
            polls: count("polls")?,
            run: (pid.parse().ok()?, at.parse().ok()?),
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
    /// It was in none of PARTIAL_MOST answers in a row, each with lines left out.
    Unseen,
}

/// How many partial answers in a row may lack the pane before it is not known: one may leave out a line of a pane that is there, but not
/// for long (a bad line is the pane's own text, or more than MAX_PANES panes).
const PARTIAL_MOST: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Reached(AgentState),
    Wait,
    /// A partial answer without the pane: it may be there still (counted in `wait`, at most PARTIAL_MOST in a row).
    Partial,
    /// Its host has not answered since the service started (a restart): waited through for WAIT_GAP.
    NotYet,
    Gone(Gone),
}

/// Where the wait began on the service's count of the host's polls: the `polls` of its first answer, in that run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Began {
    run: (u32, i64),
    polls: u64,
}

impl Began {
    pub fn at(first: &Seen) -> Began {
        Began {
            run: first.run,
            polls: first.polls,
        }
    }
}

/// One answer against what is waited for. Freshness first: a stale answer may show a state that is over, so it ends nothing but the wait.
/// Then only an answer of a poll that started after the wait began counts, for a state, a closed pane or another server alike: the service
/// holds an answer up to `stale_after` old and fresh, so a wait begun right after a prompt saw last turn's `done` in it (audit of the first
/// version). Another run of the service started after the wait began: every poll of it counts.
pub fn step(seen: &Seen, began: Began, server: (u32, u64), until: Until) -> Step {
    if seen.answered_s.is_none() {
        return Step::NotYet;
    }
    if seen.stale {
        return Step::Gone(Gone::Silent);
    }
    // the same run's count gone below where the wait began is another run (started again within the same second, the same pid)
    if seen.run == began.run && seen.polls >= began.polls && seen.poll <= began.polls {
        return Step::Wait;
    }
    if seen.server != Some(server) {
        return Step::Gone(Gone::Server);
    }
    if !seen.found {
        return if seen.partial {
            Step::Partial
        } else {
            Step::Gone(Gone::Closed)
        };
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
        Gone::Unseen => format!(
            "the pane was in none of {PARTIAL_MOST} answers in a row, each with lines left out: closed or not seen"
        ),
    };
    Error::new(Code::NotKnown, text)
}

/// Until the pane is in one of `until`'s states: that state. `seen_now` is the service's answer; the first one says where the wait began
/// (`Began`), and a state counts only from a later poll (`step`), so a pane already there returns at the first poll after that. It is asked
/// again every WAIT_STEP (no poll interval is shorter: `poll.interval_ms` is 500 at least), so the wait ends within one poll after the
/// service saw the change; the socket
/// answers one peer at a time, so a request held open would hold up `ls` and the bar (asks.rs `wait`, measured). `NotKnown` when the pane
/// can no longer be known (`step`); a service that stops answering after it had is waited for WAIT_GAP (a restart), then its error.
pub fn wait(
    seen_now: impl Fn() -> Result<Seen, Error>,
    server: (u32, u64),
    until: Until,
    timeout: Option<Duration>,
) -> Result<AgentState, Error> {
    let start = Instant::now();
    let first = seen_now()?;
    let began = Began::at(&first);
    let mut seen = Some(first);
    let mut failing: Option<Instant> = None;
    let mut unanswered: Option<Instant> = None;
    // the last partial poll counted, by run and number (it is asked more than once), and how many in a row
    let mut counted: Option<((u32, i64), u64)> = None;
    let mut partial = 0;
    loop {
        if let Some(s) = &seen {
            match step(s, began, server, until) {
                Step::Reached(state) => return Ok(state),
                Step::Gone(why) => return Err(not_known(why, Some(s))),
                Step::NotYet => {
                    partial = 0;
                    if unanswered.get_or_insert_with(Instant::now).elapsed() >= WAIT_GAP {
                        return Err(not_known(Gone::Silent, Some(s)));
                    }
                }
                Step::Partial => {
                    unanswered = None;
                    if counted != Some((s.run, s.poll)) {
                        counted = Some((s.run, s.poll));
                        partial += 1;
                    }
                    if partial >= PARTIAL_MOST {
                        return Err(not_known(Gone::Unseen, Some(s)));
                    }
                }
                Step::Wait => {
                    unanswered = None;
                    partial = 0;
                }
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
    const RUN: (u32, i64) = (7, 100);
    /// A wait that began before any poll of the run.
    const B0: Began = Began { run: RUN, polls: 0 };

    /// An answer of poll 1, the only one started.
    fn seen(state: Option<AgentState>) -> Seen {
        Seen {
            server: Some(S),
            found: true,
            partial: false,
            state,
            answered_s: Some(0),
            stale: false,
            poll: 1,
            polls: 1,
            run: RUN,
        }
    }

    /// `f`'s answer as poll n of n at the n-th ask: each ask sees a poll that started after the one before.
    fn polled(f: impl Fn(u64) -> Seen) -> impl Fn() -> Result<Seen, Error> {
        let n = Cell::new(0);
        move || {
            n.set(n.get() + 1);
            let mut s = f(n.get());
            s.poll = n.get();
            s.polls = n.get();
            Ok(s)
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

    /// A pane in one of the states in a poll after the wait began returns; one in another waits; one with no state (its agent ended, or says
    /// none) waits. Already there: at the first poll after the wait began, one step of the wait.
    #[test]
    fn already_there_returns_at_the_next_poll_and_another_state_waits() {
        let done = Until::DONE;
        assert_eq!(
            step(&seen(Some(AgentState::Done)), B0, S, done),
            Step::Reached(AgentState::Done)
        );
        assert_eq!(
            step(&seen(Some(AgentState::Working)), B0, S, done),
            Step::Wait
        );
        assert_eq!(step(&seen(None), B0, S, done), Step::Wait);
        let t = Instant::now();
        let got = wait(polled(|_| seen(Some(AgentState::Done))), S, done, None);
        assert_eq!(got, Ok(AgentState::Done));
        assert!(
            t.elapsed() >= WAIT_STEP && t.elapsed() < 2 * WAIT_STEP,
            "{:?}",
            t.elapsed()
        );
        let asks = Until::parse("asks,error").expect("words");
        assert_eq!(
            step(
                &seen(Some(AgentState::Blocked(Block::Permission))),
                B0,
                S,
                asks
            ),
            Step::Reached(AgentState::Blocked(Block::Permission))
        );
    }

    /// The false done after a prompt: the service holds an answer up to a few seconds old, fresh by the stale rule, so the first answer of a
    /// wait may show last turn's done. A state, a closed pane or another server counts only from a poll that started after the wait began
    /// (a poll under way at the first ask started before it); a stale answer is not known whatever its poll; another run of the service
    /// started after the wait began, so every poll of it counts.
    #[test]
    fn a_state_counts_only_from_a_poll_that_started_after_the_wait_began() {
        let done = Until::DONE;
        let began = Began { run: RUN, polls: 5 };
        let at = |poll: u64, f: &dyn Fn(&mut Seen)| {
            let mut s = seen(Some(AgentState::Done));
            s.poll = poll;
            s.polls = poll;
            f(&mut s);
            step(&s, began, S, done)
        };
        assert_eq!(at(4, &|s| s.polls = 5), Step::Wait);
        assert_eq!(at(5, &|_| {}), Step::Wait);
        assert_eq!(at(6, &|_| {}), Step::Reached(AgentState::Done));
        assert_eq!(at(5, &|s| s.found = false), Step::Wait);
        assert_eq!(at(6, &|s| s.found = false), Step::Gone(Gone::Closed));
        assert_eq!(at(5, &|s| s.server = None), Step::Wait);
        assert_eq!(at(6, &|s| s.server = None), Step::Gone(Gone::Server));
        assert_eq!(
            at(5, &|s| {
                s.stale = true;
                s.answered_s = Some(9);
            }),
            Step::Gone(Gone::Silent)
        );
        assert_eq!(
            at(1, &|s| s.run = (8, 200)),
            Step::Reached(AgentState::Done)
        );
        // the wait: last turn's done at the first ask (poll 3 of 4 started) and while poll 4 is under way, then the prompt's busy in poll
        // 5, then done in poll 6
        let asked = Cell::new(0);
        let got = wait(
            || {
                asked.set(asked.get() + 1);
                let (poll, state) = match asked.get() {
                    1 | 2 => (3, AgentState::Done),
                    3 => (4, AgentState::Done),
                    4 => (5, AgentState::Working),
                    _ => (6, AgentState::Done),
                };
                let mut s = seen(Some(state));
                s.poll = poll;
                s.polls = poll.max(4);
                Ok(s)
            },
            S,
            done,
            Some(Duration::from_secs(10)),
        );
        assert_eq!(got, Ok(AgentState::Done));
        assert_eq!(asked.get(), 5);
    }

    /// The same run's count gone below where the wait began is another run (a service started again within the same second, in a pid
    /// namespace that gave it the same pid): every poll of it counts.
    #[test]
    fn a_count_that_went_back_is_another_run() {
        let began = Began { run: RUN, polls: 5 };
        let mut s = seen(Some(AgentState::Done));
        s.poll = 2;
        s.polls = 2;
        assert_eq!(
            step(&s, began, S, Until::DONE),
            Step::Reached(AgentState::Done)
        );
        // a poll under way: polls 6, its answer of poll 5 is still the old one
        s.poll = 5;
        s.polls = 6;
        assert_eq!(step(&s, began, S, Until::DONE), Step::Wait);
    }

    /// A pane missing from partial answers keeps the wait going for at most three such polls in a row (each counted once, however often it
    /// is asked); then it is not known. A whole answer, or one that has the pane, starts the count again.
    #[test]
    fn three_partial_answers_without_the_pane_are_not_known() {
        let missing = |n: u64| Seen {
            found: false,
            partial: true,
            state: None,
            poll: n,
            polls: n,
            ..seen(None)
        };
        let asked = Cell::new(0);
        let e = wait(
            || {
                asked.set(asked.get() + 1);
                // each poll asked twice: poll 1 (the wait's start), then 2, 2, 3, 3, 4
                Ok(missing(1 + asked.get() / 2))
            },
            S,
            Until::DONE,
            Some(Duration::from_secs(10)),
        )
        .expect_err("not known");
        assert_eq!(e.code, Code::NotKnown, "{e}");
        assert!(e.message.contains("lines left out"), "{e}");
        assert_eq!(asked.get(), 6);
        // two partial polls, then one with the pane, then two more partial, then done: never not known
        let got = wait(
            polled(|n| match n {
                2 | 3 | 5 | 6 => missing(n),
                7 => seen(Some(AgentState::Done)),
                _ => seen(Some(AgentState::Working)),
            }),
            S,
            Until::DONE,
            Some(Duration::from_secs(10)),
        );
        assert_eq!(got, Ok(AgentState::Done));
    }

    /// Stale (its host has not answered within the rule), closed (not in the answer), another server or none: not known, never reached, even
    /// when the stale answer shows the state waited for. Not answered since the service started: not yet. A partial answer that lacks the
    /// pane says nothing of it: the wait goes on.
    #[test]
    fn stale_closed_and_another_server_are_not_known() {
        let done = Until::DONE;
        let mut s = seen(Some(AgentState::Done));
        s.stale = true;
        s.answered_s = Some(30);
        assert_eq!(step(&s, B0, S, done), Step::Gone(Gone::Silent));
        let mut s = seen(Some(AgentState::Done));
        s.found = false;
        s.state = None;
        assert_eq!(step(&s, B0, S, done), Step::Gone(Gone::Closed));
        s.partial = true;
        assert_eq!(step(&s, B0, S, done), Step::Partial);
        let mut s = seen(Some(AgentState::Done));
        s.server = Some((43, 99));
        assert_eq!(step(&s, B0, S, done), Step::Gone(Gone::Server));
        s.server = Some((42, 100));
        assert_eq!(step(&s, B0, S, done), Step::Gone(Gone::Server));
        s.server = None;
        assert_eq!(step(&s, B0, S, done), Step::Gone(Gone::Server));
        let mut s = seen(Some(AgentState::Done));
        s.answered_s = None;
        s.stale = true;
        assert_eq!(step(&s, B0, S, done), Step::NotYet);
        // the stale answer that shows done ends the wait as not known, exit 8
        let mut s = seen(Some(AgentState::Done));
        s.stale = true;
        let e = wait(|| Ok(s.clone()), S, done, None).expect_err("not known");
        assert_eq!(e.code, Code::NotKnown);
        assert_eq!(e.code.exit() as u8, 8);
        let e = wait(
            polled(|_| Seen {
                found: false,
                ..seen(Some(AgentState::Working))
            }),
            S,
            done,
            None,
        )
        .expect_err("closed");
        assert_eq!(e.code, Code::NotKnown, "{e}");
        assert!(e.message.contains("closed"), "{e}");
        // partial, then whole with the pane done
        let got = wait(
            polled(|n| Seen {
                found: n >= 3,
                partial: n < 3,
                ..seen(Some(AgentState::Done))
            }),
            S,
            done,
            Some(Duration::from_secs(10)),
        );
        assert_eq!(got, Ok(AgentState::Done));
    }

    /// The wait goes on until the state comes, asked every WAIT_STEP; a host that goes silent during it ends it not known; the time up is
    /// Timeout; a host never answered is waited for WAIT_GAP; a service that fails at the first ask fails at once.
    #[test]
    fn the_wait_ends_at_the_change_or_not_known() {
        let done = Until::DONE;
        let asked = Cell::new(0);
        let got = wait(
            polled(|n| {
                asked.set(n);
                seen(Some(if n < 3 {
                    AgentState::Working
                } else {
                    AgentState::Done
                }))
            }),
            S,
            done,
            Some(Duration::from_secs(10)),
        );
        assert_eq!(got, Ok(AgentState::Done));
        assert_eq!(asked.get(), 3);
        let e = wait(
            polled(|n| {
                let mut s = seen(Some(AgentState::Working));
                if n >= 2 {
                    s.stale = true;
                    s.answered_s = Some(20);
                    // what it showed last was done: still never 0
                    s.state = Some(AgentState::Done);
                }
                s
            }),
            S,
            done,
            Some(Duration::from_secs(10)),
        )
        .expect_err("silent");
        assert_eq!(e.code, Code::NotKnown, "{e}");
        let t = Instant::now();
        let e = wait(
            polled(|_| seen(Some(AgentState::Working))),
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
        let got = wait(
            polled(|n| {
                if n < 3 {
                    Seen {
                        server: None,
                        found: false,
                        state: None,
                        answered_s: None,
                        stale: true,
                        ..seen(None)
                    }
                } else {
                    seen(Some(AgentState::Done))
                }
            }),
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
                r#"{"server":"42-99","found":true,"partial":false,"state":"blocked:permission","answered_s":1,"stale":false,"poll":3,"polls":4,"run":"7-100"}"#
            )),
            Some(Seen {
                server: Some(S),
                found: true,
                partial: false,
                state: Some(AgentState::Blocked(Block::Permission)),
                answered_s: Some(1),
                stale: false,
                poll: 3,
                polls: 4,
                run: RUN,
            })
        );
        assert_eq!(
            Seen::from_wire(&v(
                r#"{"server":null,"found":false,"partial":true,"state":"later","answered_s":null,"stale":true,"poll":0,"polls":0,"run":"7-100"}"#
            )),
            Some(Seen {
                server: None,
                found: false,
                partial: true,
                state: None,
                answered_s: None,
                stale: true,
                poll: 0,
                polls: 0,
                run: RUN,
            })
        );
        for bad in [
            r#"{"asks":[],"next":1}"#,
            r#"{"server":"x","found":true,"stale":false}"#,
            // the first version of the answer, with no poll: never taken as fresh
            r#"{"server":"42-99","found":true,"state":"done","answered_s":1,"stale":false}"#,
            "{}",
        ] {
            assert_eq!(Seen::from_wire(&v(bad)), None, "{bad}");
        }
    }
}
