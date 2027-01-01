//! Move here (plans' move.md, its "Corrections after the re-audit" over the rest; measured: plans' move-measurements.md): a Claude
//! conversation of another machine (host-b) goes on in a tab of this one and ends there. The panel asks (`ask`: what is known before the
//! question, the lease held by host-b's `hosts.<name>.sync_name` among it), the person answers its one question, and the panel starts a
//! detached child (`start`: a plan in a 0600 file under the runtime dir, the child in a session of its own, so that it outlives the popup:
//! measured, move measurement 6). The child (`child`) has no command-line verb: it takes its plan only from that file, and refuses a caller
//! that runs in an agent's pane, as `daneel private` does. Both are guards, not a boundary: any process of the user can write such a file
//! and start the binary so, or run the agent's verb over the person's ssh itself.
//!
//! The order (`go`), each step said in a toast: the lease held by that word again; `end-agent` there (one TERM, Claude's own way out, its
//! SessionEnd hooks run on it: measured); the lease RELEASED by the same word, asked every 5 s for up to 150 s (the sync program's own lock
//! wait), never `expired` or `none` (a release follows only a push that worked); the tab here through Continue here's path (the folder
//! again, the strict wrap as its program, the group, host-b's window name through name_ok and `literal`); the tab answers (its
//! `@claude_session`, which the person's hook sets) within 90 s; only then `close-moved` there. Whatever fails before the tab leaves no tab
//! here and asks nothing of host-b's tab.

use crate::toast::Kind;
use daneel_core::config::{Config, Host};
use daneel_core::state::AgentState;
use daneel_core::{Code, Error};
use daneel_json::Value;
use daneel_proto::SessionId;
use daneel_transport::MoveEnded;
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// How long the agent waits there for Claude to end after its TERM (claude 2.1.354 was gone 0.11-0.38 s after it in 20 of 20: measured).
pub const END_WAIT_S: u32 = 20;
/// The release is asked this often: the sync program's own lease command logs in to the hub each time (its rule: never in a loop).
pub const RELEASE_STEP: Duration = Duration::from_secs(5);
/// The sync program's path after SessionEnd: a 1 s sleep, then up to 120 s for its lock, then the push and the release (plans' audit, M4).
pub const RELEASE_MOST: Duration = Duration::from_secs(150);
/// Past the strict wrap's own 60 s plan deadline, and claude's start (audit M9).
pub const ANSWER_MOST: Duration = Duration::from_secs(90);
pub const ANSWER_STEP: Duration = Duration::from_millis(500);
/// close-moved: own_login's ConnectTimeout (10 s), then the agent's tmux calls.
pub const CLOSE_DEADLINE: Duration = Duration::from_secs(20);
/// "Wait until it is done": one wait, as long as a person may leave a turn running.
pub const WAIT_MOST: Duration = Duration::from_secs(4 * 3600);
/// The lease is asked of the sync program within this (it says rc 3 itself when the hub does not answer).
const LEASE_DEADLINE: Duration = Duration::from_secs(10);
/// The environment variable that names the child's plan file. Not a verb: the binary started with it and no command word is the child.
pub const PLAN_VAR: &str = "DANEEL_MOVE_PLAN";
/// The capability word of an agent that has Move's verbs (daneel-proto CAPABILITIES).
pub const CAPABILITY: &str = "end-agent";
/// The toasts' subject: each step's toast takes the place of the one before.
const SUBJECT: &str = "move";
/// The agent's count of what still runs there: own_login's ConnectTimeout (10 s) and its tmux calls. Past it the question gives no number.
const WORKS_DEADLINE: Duration = Duration::from_secs(12);

// The outcomes as the hosts line has them, first and at most 30 cells: a toast has 45, and where the rest is comes after (own.rs outcome_line).
/// It goes on there, untouched.
const NOT_MOVED: &str = "not moved";
/// Whatever became of Claude there (ended, or it may have): only this is sure in every such case.
const NOTHING_OPENED: &str = "nothing opened here";
const MAYBE_OPENED: &str = "may have opened here";
const OLD_TAB_LEFT: &str = "moved here, old tab left";

/// What the child does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Move,
    /// "Wait until it is done": the service is asked until that pane is done or idle, then a toast says to Move again (no second question).
    Wait,
}

/// One move, as the panel wrote it for the child.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub does: Does,
    pub host: String,
    /// host-b's tmux server, `PID-START`.
    pub server: String,
    pub pane: u32,
    pub id: SessionId,
    /// 8 to 32 of [0-9a-z]: the agent's `@daneel_moving` mark carries it, and close-moved closes only a tab marked with it.
    pub nonce: String,
    /// The tab's name here: host-b's, where transport's name_ok takes it, else `continue`.
    pub name: String,
    /// The folder, as host-b's pane has it: checked here again by Continue here's rules before the tab opens.
    pub path: String,
    pub group: Option<String>,
    /// The client the toasts go to, and the tmux session here the tab opens in.
    pub client: String,
    pub session: String,
    /// Its tab's index and name there, for the outcome's line in the panel's missed list.
    pub window: i64,
    pub window_name: String,
    /// The commands counted in the question the person said yes to, by pid: the agent refuses the end where another one runs by then. `None`: the
    /// question gave no number and said that all of it ends, and nothing is compared.
    pub works: Option<Vec<u32>>,
}

/// The nonce of a move: the time in nanoseconds and the process id, in base 36 (13 and up to 7 characters), from no secret.
pub fn nonce() -> String {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut s = base36(t);
    s.push_str(&base36(u128::from(std::process::id())));
    s.truncate(32);
    s
}

fn base36(mut n: u128) -> String {
    const D: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::with_capacity(26);
    loop {
        out.push(D[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

fn nonce_ok(n: &str) -> bool {
    (8..=32).contains(&n.len())
        && n.bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

fn server_ok(s: &str) -> bool {
    s.split_once('-').is_some_and(|(p, t)| {
        !p.is_empty()
            && !t.is_empty()
            && p.bytes().all(|b| b.is_ascii_digit())
            && t.bytes().all(|b| b.is_ascii_digit())
    })
}

/// A word of another machine (a holder, a window name) as a screen shows it: what an order's title may not hold reaches it as `?`.
pub fn shown(word: &str) -> String {
    word.chars()
        .map(|c| {
            if daneel_proto::order::text_rule(c.encode_utf8(&mut [0; 4]), true) {
                c
            } else {
                '?'
            }
        })
        .collect()
}

/// The tab's name here: host-b's window name where transport's new::name_ok takes it (it goes to `new-window -n` through `literal`), else
/// the fixed `continue`.
pub fn tab_name(said: &str) -> String {
    if daneel_transport::new::name_ok(said).is_ok() && crate::folder::name(said).is_ok() {
        said.to_owned()
    } else {
        "continue".to_owned()
    }
}

impl Plan {
    pub fn to_json(&self) -> String {
        Value::object([
            (
                "does",
                Value::from(match self.does {
                    Does::Move => "move",
                    Does::Wait => "wait",
                }),
            ),
            ("host", Value::from(self.host.as_str())),
            ("server", Value::from(self.server.as_str())),
            ("pane", Value::Int(i64::from(self.pane))),
            ("id", Value::from(self.id.as_str())),
            ("nonce", Value::from(self.nonce.as_str())),
            ("name", Value::from(self.name.as_str())),
            ("path", Value::from(self.path.as_str())),
            (
                "group",
                self.group.as_deref().map_or(Value::Null, Value::from),
            ),
            ("client", Value::from(self.client.as_str())),
            ("session", Value::from(self.session.as_str())),
            ("window", Value::Int(self.window)),
            ("window_name", Value::from(self.window_name.as_str())),
            (
                "works",
                self.works.as_ref().map_or(Value::Null, |l| {
                    Value::Array(l.iter().map(|p| Value::Int(i64::from(*p))).collect())
                }),
            ),
        ])
        .to_string()
    }

    /// Every word checked again as the panel checked it: the file is data, whoever wrote it.
    pub fn from_json(text: &str) -> Option<Plan> {
        let v = daneel_json::parse(text).ok()?;
        let s = |k: &str| v.get(k).and_then(Value::as_str);
        let does = match s("does")? {
            "move" => Does::Move,
            "wait" => Does::Wait,
            _ => return None,
        };
        let host = s("host")?;
        let server = s("server")?;
        let pane = u32::try_from(v.get("pane")?.as_i64()?).ok()?;
        let id = SessionId::parse(s("id")?)?;
        let nonce = s("nonce")?;
        let name = s("name")?;
        let path = s("path")?;
        let group = match v.get("group")? {
            Value::Null => None,
            Value::Str(g) if crate::group::name_ok(g) => Some(g.clone()),
            _ => return None,
        };
        let (client, session) = (s("client")?, s("session")?);
        let window_name = s("window_name")?;
        let works = match v.get("works")? {
            Value::Null => None,
            l => Some(
                l.as_array()?
                    .iter()
                    .map(|p| p.as_i64().and_then(|p| u32::try_from(p).ok()))
                    .collect::<Option<Vec<u32>>>()?,
            ),
        };
        let word = |w: &str| !w.is_empty() && w.len() <= 256 && !w.chars().any(char::is_control);
        if !daneel_core::config::valid_name(host)
            || !server_ok(server)
            || !nonce_ok(nonce)
            || tab_name(name) != name
            || !path.starts_with('/')
            || !word(path)
            || !word(client)
            || !word(session)
            || window_name.len() > 256
            || works
                .as_ref()
                .is_some_and(|l| l.len() > daneel_transport::WORKS_MOST)
        {
            return None;
        }
        Some(Plan {
            does,
            host: host.to_owned(),
            server: server.to_owned(),
            pane,
            id,
            nonce: nonce.to_owned(),
            name: name.to_owned(),
            path: path.to_owned(),
            group,
            client: client.to_owned(),
            session: session.to_owned(),
            window: v.get("window")?.as_i64()?,
            window_name: window_name.to_owned(),
            works,
        })
    }

    fn place(&self) -> crate::OutcomeAt<'_> {
        crate::OutcomeAt {
            host: &self.host,
            server: &self.server,
            pane: self.pane,
            window: self.window,
            name: &self.window_name,
        }
    }
}

/// How a move or a wait ended, said to the person: short on the hosts line, whole in the panel's missed list.
fn outcome(config: &Config, plan: &Plan, kind: Kind, short: &str, whole: &str) {
    let (client, at) = (&plan.client, plan.place());
    crate::own::tell_outcome(config, client, kind, SUBJECT, &at, short, whole);
}

/// The panel could not start what the person answered.
pub fn not_started(config: &Config, plan: &Plan, why: &str) {
    // never "nothing was asked there": the agent was, for the question's count
    let whole = format!("not moved: {why}; it goes on on {}", plan.host);
    outcome(config, plan, Kind::Failure, NOT_MOVED, &whole);
}

/// The lease line as Move reads it, against host-b's word (`holder`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leased {
    /// `held HOLDER … no`: host-b holds it, as before the end.
    Held,
    /// `released HOLDER …`: host-b released it, which the sync program does only after its push worked (plans' audit, H2).
    Released,
    Expired,
    None,
    /// Held or released under another word: another machine's.
    Other(String),
    /// FREE yes from a held line: this machine's own sync holds it.
    Here,
    NoAnswer,
    NoCommand,
    NotAnId,
    Failed,
}

/// `SYNC lease ID`'s answer (rc 0 and one line `STATE HOLDER AGE TTL FREE`; rc 2 not an id, rc 3 no answer: the contract), read against
/// `holder`. An older sync program answers the unknown verb with its help and rc 0: anything but five words and FREE yes|no is that.
pub fn leased(rc: Option<i32>, out: &str, holder: &str) -> Leased {
    match rc {
        Some(0) => {}
        Some(2) => return Leased::NotAnId,
        Some(3) => return Leased::NoAnswer,
        _ => return Leased::Failed,
    }
    let mut lines = out.lines();
    let (Some(line), None) = (lines.next(), lines.next()) else {
        return Leased::NoCommand;
    };
    let w: Vec<&str> = line.split_whitespace().collect();
    let [state, who, _, _, free] = w.as_slice() else {
        return Leased::NoCommand;
    };
    if !matches!(*free, "yes" | "no") {
        return Leased::NoCommand;
    }
    match (*state, *who == holder, *free) {
        ("held", true, "no") => Leased::Held,
        ("held", _, "yes") => Leased::Here,
        ("released", true, _) => Leased::Released,
        ("expired", _, _) => Leased::Expired,
        ("none", _, _) => Leased::None,
        ("held" | "released", false, _) => Leased::Other(shown(who)),
        _ => Leased::NoCommand,
    }
}

/// Why a lease that is not host-b's (before the end) stops the move, in words; `host`: host-b.
fn not_held(l: &Leased, host: &str) -> String {
    match l {
        Leased::Held => format!("{host} holds it"),
        Leased::Released => {
            format!(
                "{host} has released it already: it has ended there, and Continue here takes it"
            )
        }
        Leased::Expired => format!(
            "its lease on the hub has expired: {host}'s sync may not reach the hub, so its last turns may not be there"
        ),
        Leased::None => {
            format!("the hub has no lease of it: {host}'s claude runs without the sync program")
        }
        Leased::Other(who) => format!("it is open on {who}, not on {host}"),
        Leased::Here => "this machine's sync holds it".to_owned(),
        Leased::NoAnswer => "the hub did not answer".to_owned(),
        Leased::NoCommand => "the sync program has no lease command".to_owned(),
        Leased::NotAnId => "the sync program refused the id".to_owned(),
        Leased::Failed => "the sync program's lease failed".to_owned(),
    }
}

/// `SYNC lease ID`, read against `holder`.
pub fn lease_now(sync: &str, id: &SessionId, holder: &str) -> Leased {
    match daneel_transport::run(
        Command::new(sync).args(["lease", id.as_str()]),
        LEASE_DEADLINE,
        64 * 1024,
    ) {
        Ok(f) => leased(f.status.code(), &String::from_utf8_lossy(&f.stdout), holder),
        Err(daneel_transport::RunError::Timeout) => Leased::NoAnswer,
        Err(_) => Leased::Failed,
    }
}

/// What the tab here says, at one look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tab {
    /// Its `@claude_session` is the id: the conversation runs here.
    Answered,
    /// Another id: not this conversation.
    Other,
    /// Dead with this code (the strict wrap's refusals are 20-26 and 2).
    Dead(i32),
    /// No such pane any more (a good end closes the tab: remain-on-exit failed-key).
    Gone,
    NotYet,
}

/// Why there is no pane to look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoTab {
    /// Nothing opened here.
    None(Cow<'static, str>),
    /// It may have opened, or open yet.
    Unsure(Cow<'static, str>),
}

/// What the move does on the machines and the person's screen: the real one (`Real`), or the unit tests' stand-in.
pub trait Ways {
    fn lease(&mut self) -> Leased;
    fn end(&mut self) -> Result<MoveEnded, Error>;
    /// The tab here: its pane (`%N`).
    fn open(&mut self) -> Result<String, NoTab>;
    fn look(&mut self, pane: &str) -> Tab;
    fn close(&mut self) -> Result<bool, Error>;
    /// host-b's pane back as it was before the end, the mark gone: after a failure past the end.
    /// `hold`: an end whose answer was lost (Claude may still run there): remain-on-exit stays on, its own value kept beside it.
    fn unmark(&mut self, hold: bool) -> Result<daneel_transport::Unmarked, Error>;
    /// A step.
    fn say(&mut self, kind: Kind, what: &str);
    /// The end: `short` where it is seen, `whole` where it can be read.
    fn outcome(&mut self, kind: Kind, short: &str, whole: &str);
    fn pause(&mut self, d: Duration);
}

/// How it ended, for the child's exit and the tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Moved, host-b's tab closed.
    Moved,
    /// Moved, host-b's tab left (it still runs something, someone is at it, or it could not be asked).
    MovedLeft,
    /// Nothing ended there, nothing opened here.
    NotMoved,
    /// Claude ended there (or may have), nothing opened here.
    EndedThere,
    /// The tab here opened, or may have, and has not answered (or refused): host-b's tab left as it was.
    Unanswered,
}

/// The end of every failure after Claude ended there (audit M6).
fn go_on(host: &str, id: &SessionId) -> String {
    format!(
        "it can go on on {host} with `claude --resume {}` there, or here with Continue here once {host} has released it",
        id.as_str()
    )
}

/// end-agent's refusal ids, in words (agent/daneel-agent end_agent_verb).
fn refused(id: &str, host: &str) -> String {
    match id {
        "not_that_session" => format!("{host}'s pane is no longer that conversation's"),
        "working" => format!("it is working on {host}: wait until it is done"),
        "asking" => format!("it asks on {host}: answer it first"),
        "moving" => "another move of it is under way".to_owned(),
        "no_state" => format!(
            "Claude on {host} has said no state yet: wait a moment, or look at its hooks there"
        ),
        "at_it" => format!("someone is at it on {host} (typed in the last minute)"),
        "no_agent" => format!("no claude runs in that pane on {host}"),
        "two_agents" => format!("two claude processes run in that pane on {host}"),
        "works_changed" => format!(
            "something new seems to run on {host} since the question: a sub-agent there may be starting commands one after another; wait until it has finished, then Move again"
        ),
        "changed" => format!("that pane changed on {host} while it was checked"),
        other => format!("{host}'s agent refused it ({})", shown(other)),
    }
}

/// The strict wrap's refusals, as Continue here's tab end says them.
fn wrap_said(code: i32) -> String {
    match code {
        20 => "it is open on another machine now".to_owned(),
        21 => "the hub gave no lease answer".to_owned(),
        22 => "the hub's newest turns could not be brought here".to_owned(),
        23 => "the session is neither here nor on the hub".to_owned(),
        24 => "the sync program found no plan in time".to_owned(),
        25 => "it is open in a claude of this machine".to_owned(),
        26 => "there is no hub".to_owned(),
        2 => "the sync program refused the id".to_owned(),
        n => format!("it ended with code {n}"),
    }
}

/// ssh's own words for a connection that never was (far_group's rule, audit of B4 R3): only then is it sure that nothing was asked there.
fn never_reached(e: &Error) -> bool {
    match e.code {
        Code::HostAuth | Code::HostKeyChanged | Code::HostKeyUnknown | Code::Spawn => true,
        Code::HostUnreachable => crate::far_group::before_the_command(&e.message),
        _ => false,
    }
}

/// A failure past the end with nothing opened here (re-audit R5): host-b's pane gets back its own remain-on-exit and loses this move's
/// mark (the agent's `unmark-moved`, only where the mark is this move's), and the outcome says so after `what`. `hold`: the end's answer was
/// lost, so Claude may still run there: its pane keeps remain-on-exit on, so that its exit leaves the pane and its text (the 15:35 rule).
fn back(w: &mut impl Ways, host: &str, short: &str, what: &str, hold: bool) {
    use daneel_transport::Unmarked;
    let back = match w.unmark(hold) {
        Ok(Unmarked::GivenBack) => format!("; {host}'s tab is given back"),
        Ok(Unmarked::Held) => format!(
            "; {host}'s tab is given back, kept open should Claude still end there (`daneel doctor` there gives the line that ends that)"
        ),
        Ok(Unmarked::Left) => String::new(),
        // no answer in time, a connection lost once it ran, an answer too large: it may be given back already
        Err(e) if crate::far_group::maybe_done(&e) => format!(
            "; {host}'s tab may or may not be given back ({}): if not, Move is refused there for 5 minutes",
            e.said_bare()
        ),
        Err(e) => format!(
            "; {host}'s tab could not be given back ({}): Move is refused there for 5 minutes",
            e.said_bare()
        ),
    };
    w.outcome(Kind::Failure, short, &format!("{what}{back}"));
}

/// The move, in its order. Each step is said, and only the last toast is the outcome (`Ways::outcome`, but for a move with nothing left over).
pub fn go(plan: &Plan, w: &mut impl Ways) -> Outcome {
    let host = plan.host.as_str();
    w.say(Kind::Result, &format!("checking that {host} holds it"));
    let l = w.lease();
    if l != Leased::Held {
        w.outcome(
            Kind::Failure,
            NOT_MOVED,
            &format!("not moved: {}; it goes on on {host}", not_held(&l, host)),
        );
        return Outcome::NotMoved;
    }
    w.say(Kind::Result, &format!("ending Claude on {host}"));
    match w.end() {
        Ok(MoveEnded::Ended) => {}
        Ok(MoveEnded::NotEnded) => {
            w.outcome(
                Kind::Failure,
                NOTHING_OPENED,
                &format!(
                    "Claude did not end on {host} within {END_WAIT_S} s (it may still end there: its tab there is kept open should it, `daneel doctor` there gives the line that ends that): nothing was opened here; {}",
                    go_on(host, &plan.id)
                ),
            );
            return Outcome::NotMoved;
        }
        Ok(MoveEnded::Refused(id)) => {
            w.outcome(
                Kind::Failure,
                NOT_MOVED,
                &format!("not moved: {}; it goes on on {host}", refused(&id, host)),
            );
            return Outcome::NotMoved;
        }
        Ok(MoveEnded::ServerChanged) => {
            w.outcome(
                Kind::Failure,
                NOT_MOVED,
                &format!("not moved: {host}'s tmux started again since; it goes on there"),
            );
            return Outcome::NotMoved;
        }
        Err(e) if never_reached(&e) => {
            w.outcome(
                Kind::Failure,
                NOT_MOVED,
                &format!(
                    "not moved: {host} could not be reached ({}); it goes on there",
                    e.said_bare()
                ),
            );
            return Outcome::NotMoved;
        }
        // refused by the agent before anything (its exit codes and an older agent), never a connection lost after the command went
        Err(e)
            if matches!(
                e.code,
                Code::AgentMissing | Code::PaneGone | Code::TmuxDown | Code::Usage
            ) =>
        {
            w.outcome(
                Kind::Failure,
                NOT_MOVED,
                &format!("not moved: {host} says {}; it goes on there", e.said_bare()),
            );
            return Outcome::NotMoved;
        }
        Err(_) => {
            back(
                w,
                host,
                NOTHING_OPENED,
                &format!(
                    "{host} did not answer: Claude may or may not have ended there; nothing was opened here; {}",
                    go_on(host, &plan.id)
                ),
                true,
            );
            return Outcome::EndedThere;
        }
    }
    w.say(
        Kind::Result,
        &format!("Claude ended on {host}: waiting for it to release the session"),
    );
    let mut waited = Duration::ZERO;
    let mut last;
    loop {
        match w.lease() {
            Leased::Released => break,
            // still held, or the hub not answering this time: asked again
            l @ (Leased::Held | Leased::NoAnswer) => last = l,
            Leased::Other(who) => {
                back(
                    w,
                    host,
                    NOTHING_OPENED,
                    &format!(
                        "Claude has ended on {host}, and it is open on {who} now: nothing was opened here"
                    ),
                    false,
                );
                return Outcome::EndedThere;
            }
            l => {
                back(
                    w,
                    host,
                    NOTHING_OPENED,
                    &format!(
                        "Claude has ended on {host}, but {host} has not released it ({}): nothing was opened here; {}",
                        not_held(&l, host),
                        go_on(host, &plan.id)
                    ),
                    false,
                );
                return Outcome::EndedThere;
            }
        }
        if waited >= RELEASE_MOST {
            let why = if last == Leased::NoAnswer {
                "the hub has not answered".to_owned()
            } else {
                format!("{host} has not released it")
            };
            back(
                w,
                host,
                NOTHING_OPENED,
                &format!(
                    "Claude has ended on {host}, but {why} within {} s: nothing was opened here; {}",
                    RELEASE_MOST.as_secs(),
                    go_on(host, &plan.id)
                ),
                false,
            );
            return Outcome::EndedThere;
        }
        w.pause(RELEASE_STEP);
        waited += RELEASE_STEP;
    }
    w.say(
        Kind::Result,
        &format!("{host} released it: opening it here"),
    );
    let pane = match w.open() {
        Ok(p) => p,
        // host-b's mark stays, as for a tab that is silent: it may go on here
        Err(NoTab::Unsure(why)) => {
            w.outcome(
                Kind::Failure,
                MAYBE_OPENED,
                &format!(
                    "Claude has ended on {host}; its tab may or may not have opened here ({why}): look for it here first; {host}'s tab is left as it is and Move is refused there for 5 minutes; if there is none here, {}",
                    go_on(host, &plan.id)
                ),
            );
            return Outcome::Unanswered;
        }
        Err(NoTab::None(why)) => {
            back(
                w,
                host,
                NOTHING_OPENED,
                &format!(
                    "Claude has ended on {host}; the tab here did not open: {why}; {}",
                    go_on(host, &plan.id)
                ),
                false,
            );
            return Outcome::EndedThere;
        }
    };
    w.say(Kind::Result, "waiting for the tab here to answer");
    let mut waited = Duration::ZERO;
    loop {
        match w.look(&pane) {
            Tab::Answered => break,
            Tab::Dead(code) => {
                back(
                    w,
                    host,
                    "the tab here ended",
                    &format!(
                        "Claude has ended on {host}; the tab here says: {}; {}",
                        wrap_said(code),
                        go_on(host, &plan.id)
                    ),
                    false,
                );
                return Outcome::Unanswered;
            }
            Tab::Gone => {
                back(
                    w,
                    host,
                    "the tab here ended",
                    &format!(
                        "Claude has ended on {host}; the tab here closed before it answered; {}",
                        go_on(host, &plan.id)
                    ),
                    false,
                );
                return Outcome::Unanswered;
            }
            Tab::Other => {
                w.outcome(
                    Kind::Failure,
                    "the tab here is another one",
                    &format!(
                        "the tab here holds another conversation: {host}'s tab is left as it was"
                    ),
                );
                return Outcome::Unanswered;
            }
            Tab::NotYet => {}
        }
        if waited >= ANSWER_MOST {
            w.outcome(
                Kind::Failure,
                "the tab here did not answer",
                &format!(
                    "Claude has ended on {host}; the tab here has not answered within {} s: {host}'s tab is left as it is; {}",
                    ANSWER_MOST.as_secs(),
                    go_on(host, &plan.id)
                ),
            );
            return Outcome::Unanswered;
        }
        w.pause(ANSWER_STEP);
        waited += ANSWER_STEP;
    }
    let moved = match &plan.group {
        Some(g) => format!("moved here, in {g}"),
        None => "moved here".to_owned(),
    };
    w.say(
        Kind::Result,
        &format!("the tab here answered: closing {host}'s tab"),
    );
    match w.close() {
        Ok(true) => {
            w.say(Kind::Result, &moved);
            Outcome::Moved
        }
        Ok(false) => {
            w.outcome(
                Kind::Result,
                OLD_TAB_LEFT,
                &format!(
                    "{moved}; {host}'s tab is left open: something still runs there, someone is at it, or it changed"
                ),
            );
            Outcome::MovedLeft
        }
        Err(e) if crate::far_group::maybe_done(&e) => {
            w.outcome(
                Kind::Result,
                "moved here, old tab maybe left",
                &format!(
                    "{moved}; {host}'s tab may or may not be closed: {}",
                    e.said_bare()
                ),
            );
            Outcome::MovedLeft
        }
        Err(e) => {
            w.outcome(
                Kind::Result,
                OLD_TAB_LEFT,
                &format!(
                    "{moved}; {host}'s tab could not be closed: {}",
                    e.said_bare()
                ),
            );
            Outcome::MovedLeft
        }
    }
}

/// What the panel knows before the question, and what the child is given.
pub struct Asked {
    pub plan: Plan,
    /// The row's state, as the menu saw it: working or asking adds "Wait until it is done" to the question.
    pub state: Option<AgentState>,
    /// The question's lines, without its answers.
    pub lines: Vec<String>,
}

impl Asked {
    /// Whether the question offers "Wait until it is done".
    pub fn waits(&self) -> bool {
        matches!(
            self.state,
            Some(AgentState::Working | AgentState::Blocked(_))
        )
    }
}

/// The session's row, as the panel's menu has it.
pub struct Row<'a> {
    pub host: &'a str,
    pub server: &'a str,
    pub pane: u32,
    pub id: SessionId,
    /// Its tab there: `SESSION:INDEX` and its name.
    pub session: &'a str,
    pub window: i64,
    pub window_name: &'a str,
    pub path: &'a str,
    pub group: Option<&'a str>,
    pub state: Option<AgentState>,
}

/// The host of `name`, another enabled machine of the configuration whose agent is installed there.
fn far_host<'c>(config: &'c Config, name: &str) -> Result<&'c Host, Cow<'static, str>> {
    let h = config
        .hosts
        .iter()
        .find(|h| h.name == name && h.enabled && !h.local)
        .ok_or("that machine is not another one of this configuration")?;
    if h.streamed {
        return Err(
            "its agent is sent along with every call: install it there (hosts.<name>.deliver), then Move".into(),
        );
    }
    Ok(h)
}

/// The question's lines: the session by its row (machine, session:index, the name as text, the folder's last part), what ends there, and
/// what a working one does. Plain text drawn by the panel, never a tmux format (audit M7). `works`: how many commands of that Claude still run
/// there, as its agent counted them (`None`: not known, and then no number is said). Not called background commands: a sub-agent's own look
/// the same.
pub fn question(row: &Row<'_>, waits: bool, works: Option<usize>) -> Vec<String> {
    let folder = row.path.rsplit('/').find(|p| !p.is_empty()).unwrap_or("/");
    let host = row.host;
    let mut lines = vec![
        format!(
            "Move {host} · {}:{} {} (in {}) here?",
            shown(row.session),
            row.window,
            shown(row.window_name),
            shown(folder)
        ),
        String::new(),
        // first of all that ends there: work that is lost is what a person would keep it for
        match works {
            Some(0) => format!(
                "No command of its Claude still runs on {host}. A sub-agent still at work there would end too: it cannot be seen from here."
            ),
            Some(1) => format!(
                "1 command of its Claude still runs on {host} and ends with it. So would a sub-agent still at work there, which cannot be counted."
            ),
            Some(n) => format!(
                "{n} commands of its Claude still run on {host} and end with it. So would a sub-agent still at work there, which cannot be counted."
            ),
            None => format!(
                "Whatever it still runs in the background on {host} ends with it: how much that is could not be told."
            ),
        },
        format!(
            "Claude ends on {host}: it gets its own signal to end (SIGTERM), its hooks push the conversation, and the hub's lease is released."
        ),
        format!(
            "Then it goes on in a tab here, and {host}'s tab closes once the tab here answers."
        ),
        format!(
            "A turn begun on {host} in the last instant would end with it; Move is refused there while someone types."
        ),
    ];
    if waits {
        lines.push(String::new());
        lines.push(format!(
            "It works or asks on {host} now: Move is refused until it is done. Wait until it is done says so in a toast, and you Move again."
        ));
    }
    lines
}

/// Before the question: everything that can be known here (the configuration, the folder, the lease held by host-b's word). Takes up to
/// the lease's deadline and that agent's (WORKS_DEADLINE): the panel runs it on a thread. `Err`: what the panel says, and nothing is asked;
/// its line may be cut, so the missed list has it whole too.
pub fn ask(config: &Config, row: &Row<'_>) -> Result<Asked, Cow<'static, str>> {
    known(config, row).map_err(|why| {
        let whole = format!("{NOT_MOVED}: {why}");
        let at = crate::OutcomeAt {
            host: row.host,
            server: row.server,
            pane: row.pane,
            window: row.window,
            name: row.window_name,
        };
        crate::own::keep_outcome(config, &at, true, NOT_MOVED, &whole);
        whole.into()
    })
}

fn known(config: &Config, row: &Row<'_>) -> Result<Asked, Cow<'static, str>> {
    let sync = config
        .sync_command
        .as_deref()
        .ok_or("moving is off: set sync.command")?;
    let h = far_host(config, row.host)?;
    if let Some(n) = [Some(h), config.hosts.iter().find(|h| h.local)]
        .into_iter()
        .flatten()
        .find(|h| !h.sync)
    {
        return Err(daneel_i18n::rowmenu::NO_SYNC_THERE
            .fill(&[&n.name])
            .to_string()
            .into());
    }
    let holder = config
        .open
        .sync_name(&h.name)
        .ok_or_else(|| format!("hosts.{}.sync_name is not set", h.name))?;
    if !server_ok(row.server) {
        return Err("that machine's tmux server is not known".into());
    }
    let real = crate::own::continue_folder(config, row.path)?;
    let real = real
        .to_str()
        .ok_or("that folder's name is not UTF-8 here")?
        .to_owned();
    let l = lease_now(sync, &row.id, holder);
    if l != Leased::Held {
        return Err(not_held(&l, &h.name).into());
    }
    let (client, session) = crate::own::client_session(config)?;
    let waits = matches!(
        row.state,
        Some(AgentState::Working | AgentState::Blocked(_))
    );
    // While it works, what it waits for would be counted too, and Move is refused then anyway. No answer, an older agent (it refuses the
    // verb) and one that cannot tell are the same to the person: not known.
    let works = if waits {
        None
    } else {
        daneel_transport::remote_move_works(
            config,
            h,
            row.server,
            row.pane,
            row.id.as_str(),
            WORKS_DEADLINE,
        )
        .ok()
        .flatten()
    };
    let count = works.as_ref().map(Vec::len);
    Ok(Asked {
        plan: Plan {
            does: Does::Move,
            host: h.name.clone(),
            server: row.server.to_owned(),
            pane: row.pane,
            id: row.id,
            nonce: nonce(),
            name: tab_name(row.window_name),
            path: real,
            group: row
                .group
                .filter(|g| crate::group::name_ok(g))
                .map(str::to_owned),
            client,
            session,
            window: row.window,
            window_name: row.window_name.chars().take(64).collect(),
            works,
        },
        state: row.state,
        lines: question(row, waits, count),
    })
}

/// Where plans wait for their child: `RUNTIME/daneel/move`, a folder only its owner can use.
fn plans(runtime: &Path) -> Result<PathBuf, Cow<'static, str>> {
    daneel_transport::private_dir(runtime, "move")
        .map_err(|e| Cow::Owned(e.said_bare().to_string()))
}

/// The person answered Move (or Wait): the plan into a 0600 file, then the child, in a session of its own (it outlives the popup), which
/// takes the file. Its stdin, stdout and stderr are nothing: it says what it does in toasts.
pub fn start(plan: &Plan, config_file: Option<&Path>) -> Result<(), Cow<'static, str>> {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or("XDG_RUNTIME_DIR is not set")?;
    let file = plans(&runtime)?.join(&plan.nonce);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&file)
        .map_err(|e| Cow::Owned(format!("the move's plan could not be written: {e}")))?;
    f.write_all(plan.to_json().as_bytes())
        .map_err(|e| Cow::Owned(format!("the move's plan could not be written: {e}")))?;
    drop(f);
    let program = std::env::current_exe().map_err(|_| "cannot tell where daneel is")?;
    let mut c = Command::new(program);
    if let Some(conf) = config_file {
        c.arg("--config").arg(conf);
    }
    c.env(PLAN_VAR, &file)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    daneel_sys::detach(&mut c);
    match c.spawn() {
        // never waited for: it outlives this process, and its parent then is whoever reaps orphans
        Ok(_) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&file);
            Err(Cow::Owned(format!("the move could not start: {e}")))
        }
    }
}

/// The plan of `file`, read once: a regular file of this user's, mode 0600, in the plans' folder; it is taken away before anything is done.
fn take_plan(file: &Path) -> Result<Plan, &'static str> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or("XDG_RUNTIME_DIR is not set")?;
    let dir = plans(&runtime).map_err(|_| "the plans' folder is not this user's alone")?;
    take_from(file, &dir)
}

/// `take_plan` in the plans' folder `dir`.
fn take_from(file: &Path, dir: &Path) -> Result<Plan, &'static str> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    if file.parent() != Some(dir) {
        return Err("not a plan of the panel's");
    }
    let m = std::fs::symlink_metadata(file).map_err(|_| "no such plan")?;
    if !m.is_file() || m.uid() != daneel_sys::uid() || m.permissions().mode() & 0o777 != 0o600 {
        return Err("not a plan of the panel's");
    }
    let text = std::fs::read_to_string(file).map_err(|_| "the plan could not be read")?;
    std::fs::remove_file(file).map_err(|_| "the plan could not be taken")?;
    if text.len() > 16 * 1024 {
        return Err("not a plan of the panel's");
    }
    Plan::from_json(&text).ok_or("not a plan of the panel's")
}

/// Whether this process runs in a pane of an agent, by `$TMUX_PANE` (as `daneel private`'s caller check: a label). A popup's command has no
/// `$TMUX_PANE` (measured on tmux 3.8a: `TMUX` only), so the panel's child has none; a pane named that this tmux cannot show counts as one.
fn in_an_agents_pane(config: &Config) -> bool {
    let Some(pane) = std::env::var("TMUX_PANE").ok().filter(|p| !p.is_empty()) else {
        return false;
    };
    let args = [
        "display-message",
        "-p",
        "-t",
        pane.as_str(),
        "#{pane_current_command}|#{@claude}|#{@claude_session}|#{@opencode_session}|#{pane_start_command}",
    ];
    agents_pane(daneel_transport::local_tmux(config, &args, Duration::from_secs(3)).as_deref())
}

/// What tmux said of the caller's pane (none: it could not show it), as `daneel private`'s place sees an agent's: failing closed.
fn agents_pane(said: Option<&str>) -> bool {
    let Some(said) = said else {
        return true;
    };
    let f: Vec<&str> = said.trim_end_matches('\n').splitn(5, '|').collect();
    let [command, state, claude, opencode, start] = f.as_slice() else {
        return true;
    };
    matches!(
        *command,
        "claude" | ".claude-wrapped" | "opencode" | "bwrap"
    ) || !state.is_empty()
        || !claude.is_empty()
        || !opencode.is_empty()
        || start.contains("claude")
        || start.contains("opencode")
}

/// The real ways: this machine's tmux and sync program, host-b over the person's own login, toasts to the plan's client.
struct Real<'a> {
    config: &'a Config,
    host: &'a Host,
    sync: &'a str,
    holder: &'a str,
    plan: &'a Plan,
}

impl Ways for Real<'_> {
    fn lease(&mut self) -> Leased {
        lease_now(self.sync, &self.plan.id, self.holder)
    }

    fn end(&mut self) -> Result<MoveEnded, Error> {
        daneel_transport::remote_end_agent(
            self.config,
            self.host,
            &self.plan.server,
            self.plan.pane,
            self.plan.id.as_str(),
            &self.plan.nonce,
            END_WAIT_S,
            self.plan.works.as_deref(),
        )
    }

    fn open(&mut self) -> Result<String, NoTab> {
        crate::own::move_open(self.config, self.sync, self.plan)
    }

    fn look(&mut self, pane: &str) -> Tab {
        let args = [
            "list-panes",
            "-a",
            "-f",
            &format!("#{{==:#{{pane_id}},{pane}}}"),
            "-F",
            "#{pane_dead}|#{pane_dead_status}|#{@claude_session}",
        ];
        let Some(said) = daneel_transport::local_tmux(self.config, &args, Duration::from_secs(3))
        else {
            return Tab::NotYet;
        };
        let Some(line) = said.lines().next() else {
            return Tab::Gone;
        };
        let f: Vec<&str> = line.splitn(3, '|').collect();
        match f.as_slice() {
            ["1", code, _] => Tab::Dead(code.parse().unwrap_or(-1)),
            [_, _, id] if *id == self.plan.id.as_str() => Tab::Answered,
            [_, _, ""] => Tab::NotYet,
            _ => Tab::Other,
        }
    }

    fn close(&mut self) -> Result<bool, Error> {
        daneel_transport::remote_close_moved(
            self.config,
            self.host,
            &self.plan.server,
            self.plan.pane,
            self.plan.id.as_str(),
            &self.plan.nonce,
            CLOSE_DEADLINE,
        )
    }

    fn unmark(&mut self, hold: bool) -> Result<daneel_transport::Unmarked, Error> {
        daneel_transport::remote_unmark_moved(
            self.config,
            self.host,
            &self.plan.server,
            self.plan.pane,
            &self.plan.nonce,
            hold,
            CLOSE_DEADLINE,
        )
    }

    fn say(&mut self, kind: Kind, what: &str) {
        crate::own::tell(self.config, &self.plan.client, kind, SUBJECT, what);
    }

    fn outcome(&mut self, kind: Kind, short: &str, whole: &str) {
        outcome(self.config, self.plan, kind, short, whole);
    }

    fn pause(&mut self, d: Duration) {
        std::thread::sleep(d);
    }
}

/// The child: the plan of `file`, then the move or the wait. Its exit: 0 moved (or the wait reached its state), 1 anything else, 2 a
/// refused caller or plan (nothing done, nothing said).
pub fn child(config: &Config, file: &Path) -> i32 {
    if in_an_agents_pane(config) {
        // the plan stays where it is: it was not this caller's to take
        return 2;
    }
    let Ok(plan) = take_plan(file) else {
        return 2;
    };
    let say = |kind, what: &str| crate::own::tell(config, &plan.client, kind, SUBJECT, what);
    let host = match far_host(config, &plan.host) {
        Ok(h) => h,
        Err(why) => {
            not_started(config, &plan, &why);
            return 1;
        }
    };
    if plan.does == Does::Wait {
        return wait(config, &plan, &say);
    }
    let (Some(sync), Some(holder)) = (
        config.sync_command.as_deref(),
        config.open.sync_name(&host.name),
    ) else {
        let why = format!(
            "sync.command or hosts.{}.sync_name is not set any more",
            host.name
        );
        not_started(config, &plan, &why);
        return 1;
    };
    let mut real = Real {
        config,
        host,
        sync,
        holder,
        plan: &plan,
    };
    match go(&plan, &mut real) {
        Outcome::Moved | Outcome::MovedLeft => 0,
        _ => 1,
    }
}

/// "Wait until it is done": the service is asked about that pane until it is done or idle (pane_wait, as `daneel wait state`), then the
/// toast says to Move again. Nothing is asked of that machine but what the service polls anyway.
fn wait(config: &Config, plan: &Plan, say: &dyn Fn(Kind, &str)) -> i32 {
    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) else {
        // no service is found without it either: said here, whole
        say(Kind::Failure, "not waiting: XDG_RUNTIME_DIR is not set");
        return 1;
    };
    let Some(server) = plan
        .server
        .split_once('-')
        .and_then(|(p, t)| Some((p.parse::<u32>().ok()?, t.parse::<u64>().ok()?)))
    else {
        return 2;
    };
    let until =
        crate::pane_wait::Until::parse("done,idle").unwrap_or(crate::pane_wait::Until::DONE);
    say(
        Kind::Result,
        &format!("waiting until it is done on {}", plan.host),
    );
    match crate::pane_wait::wait(
        || crate::pane_now(config, &runtime, &plan.host, &plan.server, plan.pane),
        server,
        until,
        Some(WAIT_MOST),
    ) {
        Ok(_) => {
            say(Kind::Result, "it is done: Move again from the panel");
            0
        }
        Err(e) => {
            let whole = format!(
                "stopped waiting for it on {}: {}; nothing was moved, it goes on there",
                plan.host,
                e.said_bare()
            );
            outcome(
                config,
                plan,
                Kind::Failure,
                "stopped waiting for it",
                &whole,
            );
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";

    fn plan() -> Plan {
        Plan {
            does: Does::Move,
            host: "host-b".into(),
            server: "123-456".into(),
            pane: 4,
            id: SessionId::parse(ID).expect("an id"),
            nonce: "abcdefgh12".into(),
            name: "dbx".into(),
            path: "/srv/example/proj".into(),
            group: Some("infra".into()),
            client: "/dev/pts/9".into(),
            session: "main".into(),
            window: 1,
            window_name: "dbx".into(),
            works: Some(vec![12, 34]),
        }
    }

    /// A scripted stand-in: the lease answers in turn (the last one again once they run out), each call recorded.
    #[derive(Default)]
    struct Script {
        leases: Vec<Leased>,
        asked: usize,
        end: Option<Result<MoveEnded, Error>>,
        open: Option<Result<String, NoTab>>,
        looks: Vec<Tab>,
        looked: usize,
        close: Option<Result<bool, Error>>,
        unmark: Option<Result<daneel_transport::Unmarked, Error>>,
        calls: Vec<&'static str>,
        said: Vec<(Kind, String)>,
        /// The outcome's short words.
        short: Option<String>,
        slept: Duration,
    }

    impl Ways for Script {
        fn lease(&mut self) -> Leased {
            self.calls.push("lease");
            let i = self.asked.min(self.leases.len().saturating_sub(1));
            self.asked += 1;
            self.leases.get(i).cloned().unwrap_or(Leased::Failed)
        }
        fn end(&mut self) -> Result<MoveEnded, Error> {
            self.calls.push("end");
            self.end.take().unwrap_or(Ok(MoveEnded::Ended))
        }
        fn open(&mut self) -> Result<String, NoTab> {
            self.calls.push("open");
            self.open.take().unwrap_or(Ok("%7".into()))
        }
        fn look(&mut self, _: &str) -> Tab {
            self.calls.push("look");
            let i = self.looked.min(self.looks.len().saturating_sub(1));
            self.looked += 1;
            self.looks.get(i).cloned().unwrap_or(Tab::NotYet)
        }
        fn close(&mut self) -> Result<bool, Error> {
            self.calls.push("close");
            self.close.take().unwrap_or(Ok(true))
        }
        fn unmark(&mut self, hold: bool) -> Result<daneel_transport::Unmarked, Error> {
            use daneel_transport::Unmarked;
            self.calls.push(if hold { "unmark-hold" } else { "unmark" });
            self.unmark.take().unwrap_or(Ok(if hold {
                Unmarked::Held
            } else {
                Unmarked::GivenBack
            }))
        }
        fn say(&mut self, kind: Kind, what: &str) {
            self.said.push((kind, what.to_owned()));
        }
        fn outcome(&mut self, kind: Kind, short: &str, whole: &str) {
            assert!(self.short.is_none(), "one outcome");
            self.short = Some(short.to_owned());
            self.said.push((kind, whole.to_owned()));
        }
        fn pause(&mut self, d: Duration) {
            self.slept += d;
        }
    }

    /// The bar cuts a toast's text at 45 cells (toast.rs): the outcome and where the rest is are both read.
    fn fits_the_line(short: &str) {
        let line = crate::own::outcome_line(short, "N");
        assert!(line.starts_with(short) && line.ends_with("panel N: why"));
        assert!(daneel_term::columns(&line) <= 45, "{line}");
    }

    fn last(s: &Script) -> (Kind, &str) {
        let (k, t) = s.said.last().expect("a toast");
        (*k, t.as_str())
    }

    /// The good path, in its order: held, end, released, the tab, its answer, and only then the close. Negative: a tab that never answers
    /// keeps host-b's (below).
    #[test]
    fn the_old_tab_closes_only_after_the_new_one_answers() {
        let mut s = Script {
            leases: vec![Leased::Held, Leased::Held, Leased::Held, Leased::Released],
            looks: vec![Tab::NotYet, Tab::NotYet, Tab::Answered],
            ..Script::default()
        };
        assert_eq!(go(&plan(), &mut s), Outcome::Moved);
        assert_eq!(
            s.calls,
            [
                "lease", "end", "lease", "lease", "lease", "open", "look", "look", "look", "close"
            ]
        );
        assert_eq!(last(&s), (Kind::Result, "moved here, in infra"));
        // every step said before it is done
        let steps: Vec<&str> = s.said.iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(steps[0], "checking that host-b holds it");
        assert_eq!(steps[1], "ending Claude on host-b");
        assert!(steps.iter().any(|t| t.contains("waiting for the tab here")));
    }

    /// A tab that never answers keeps host-b's: no close is ever asked, and the toast does not say "not moved" (the tab may still become
    /// the conversation: audit M9).
    #[test]
    fn a_tab_that_never_answers_keeps_the_old_one() {
        let mut s = Script {
            leases: vec![Leased::Held, Leased::Released],
            looks: vec![Tab::NotYet],
            ..Script::default()
        };
        assert_eq!(go(&plan(), &mut s), Outcome::Unanswered);
        assert!(!s.calls.contains(&"close"), "{:?}", s.calls);
        assert_eq!(s.slept, ANSWER_MOST);
        let (k, t) = last(&s);
        assert_eq!(k, Kind::Failure);
        assert_eq!(
            t,
            format!(
                "Claude has ended on host-b; the tab here has not answered within 90 s: host-b's tab is left as it is; {}",
                go_on("host-b", &plan().id)
            )
        );
        for (look, said) in [
            (
                Tab::Dead(22),
                "the hub's newest turns could not be brought here",
            ),
            (Tab::Gone, "closed before it answered"),
            (Tab::Other, "another conversation"),
        ] {
            let mut s = Script {
                leases: vec![Leased::Held, Leased::Released],
                looks: vec![look.clone()],
                ..Script::default()
            };
            assert_eq!(go(&plan(), &mut s), Outcome::Unanswered, "{look:?}");
            assert!(!s.calls.contains(&"close"), "{look:?}: {:?}", s.calls);
            assert!(last(&s).1.contains(said), "{look:?}: {}", last(&s).1);
            fits_the_line(s.short.as_deref().expect("an outcome"));
        }
    }

    /// Every failure before the tab leaves no tab here and asks nothing of host-b's tab (no open, no close): each lease that is not held
    /// before the end, each refusal and answer of end-agent, and every way the release can fail.
    #[test]
    fn every_failure_before_the_tab_opens_nothing_and_closes_nothing() {
        let e = |c: Code, m: &str| Error::new(c, m);
        let mut cases: Vec<(Script, Outcome, &str)> = Vec::new();
        for l in [
            Leased::Released,
            Leased::Expired,
            Leased::None,
            Leased::Other("HOST_C".into()),
            Leased::Here,
            Leased::NoAnswer,
            Leased::NoCommand,
            Leased::NotAnId,
            Leased::Failed,
        ] {
            cases.push((
                Script {
                    leases: vec![l],
                    ..Script::default()
                },
                Outcome::NotMoved,
                "not moved: ",
            ));
        }
        for (ended, out, said) in [
            (
                Ok(MoveEnded::NotEnded),
                Outcome::NotMoved,
                "did not end on host-b within 20 s",
            ),
            (
                Ok(MoveEnded::Refused("working".into())),
                Outcome::NotMoved,
                "it is working on host-b",
            ),
            (
                Ok(MoveEnded::Refused("asking".into())),
                Outcome::NotMoved,
                "answer it first",
            ),
            (
                Ok(MoveEnded::Refused("at_it".into())),
                Outcome::NotMoved,
                "someone is at it on host-b",
            ),
            (
                Ok(MoveEnded::Refused("moving".into())),
                Outcome::NotMoved,
                "another move",
            ),
            (
                Ok(MoveEnded::Refused("not_that_session".into())),
                Outcome::NotMoved,
                "no longer that conversation's",
            ),
            (
                Ok(MoveEnded::Refused("no_agent".into())),
                Outcome::NotMoved,
                "no claude runs",
            ),
            (
                Ok(MoveEnded::Refused("two_agents".into())),
                Outcome::NotMoved,
                "two claude",
            ),
            (
                Ok(MoveEnded::Refused("works_changed".into())),
                Outcome::NotMoved,
                "something new seems to run on host-b",
            ),
            (
                Ok(MoveEnded::Refused("changed".into())),
                Outcome::NotMoved,
                "changed on host-b",
            ),
            (
                Ok(MoveEnded::ServerChanged),
                Outcome::NotMoved,
                "started again since",
            ),
            (
                Err(e(
                    Code::HostUnreachable,
                    "ssh: connect to host host-b port 22: Connection refused",
                )),
                Outcome::NotMoved,
                "could not be reached",
            ),
            (
                Err(e(Code::AgentMissing, "older")),
                Outcome::NotMoved,
                "host-b says",
            ),
            // a connection lost once the command went: it may have ended there
            (
                Err(e(
                    Code::HostUnreachable,
                    "Connection to host-b closed by remote host.",
                )),
                Outcome::EndedThere,
                "may or may not have ended there",
            ),
            (
                Err(e(Code::HostTimeout, "late")),
                Outcome::EndedThere,
                "may or may not have ended there",
            ),
        ] {
            cases.push((
                Script {
                    leases: vec![Leased::Held],
                    end: Some(ended),
                    ..Script::default()
                },
                out,
                said,
            ));
        }
        for (after, said) in [
            (Leased::Expired, "has expired"),
            (Leased::None, "no lease of it"),
            (Leased::Other("HOST_C".into()), "open on HOST_C now"),
            (Leased::Here, "this machine's sync holds it"),
            (Leased::NoCommand, "no lease command"),
            (Leased::Failed, "lease failed"),
        ] {
            cases.push((
                Script {
                    leases: vec![Leased::Held, Leased::Held, after],
                    ..Script::default()
                },
                Outcome::EndedThere,
                said,
            ));
        }
        // held past the 150 s, and a hub that stops answering: asked every 5 s, about 30 times, never in a tight loop
        for (still, said) in [
            (Leased::Held, "host-b has not released it within 150 s"),
            (Leased::NoAnswer, "the hub has not answered within 150 s"),
        ] {
            cases.push((
                Script {
                    leases: vec![Leased::Held, still],
                    ..Script::default()
                },
                Outcome::EndedThere,
                said,
            ));
        }
        cases.push((
            Script {
                leases: vec![Leased::Held, Leased::Released],
                open: Some(Err(NoTab::None("that folder does not exist here".into()))),
                ..Script::default()
            },
            Outcome::EndedThere,
            "the tab here did not open: that folder does not exist here",
        ));
        for (mut s, want, said) in cases {
            let got = go(&plan(), &mut s);
            assert_eq!(got, want, "{said}: {:?}", s.said);
            let opened = s.calls.iter().filter(|c| **c == "open").count();
            assert!(
                opened <= usize::from(said.contains("did not open")),
                "{said}: {:?}",
                s.calls
            );
            assert!(!s.calls.contains(&"close"), "{said}: {:?}", s.calls);
            assert!(!s.calls.contains(&"look"), "{said}: {:?}", s.calls);
            // past the end, host-b's pane is given back; before it (refused, never reached, not ended) nothing is asked of it; an end
            // whose answer was lost holds it (remain-on-exit kept on, its own beside it: Claude may still run there), every other gives it back
            let unmarked = s.calls.contains(&"unmark") || s.calls.contains(&"unmark-hold");
            assert_eq!(
                unmarked,
                want == Outcome::EndedThere,
                "{said}: {:?}",
                s.calls
            );
            assert_eq!(
                s.calls.contains(&"unmark-hold"),
                said.contains("may or may not have ended"),
                "{said}: {:?}",
                s.calls
            );
            if s.calls.contains(&"unmark-hold") {
                assert!(
                    last(&s)
                        .1
                        .contains("kept open should Claude still end there"),
                    "{said}"
                );
            }
            let (k, t) = last(&s);
            assert_eq!(k, Kind::Failure, "{said}");
            assert!(t.contains(said), "{said}: {t}");
            // each has its outcome, short: "not moved" only where nothing was sent to Claude there, and all of it on the hosts line
            let short = s
                .short
                .as_deref()
                .unwrap_or_else(|| panic!("no outcome: {t}"));
            let untouched = want == Outcome::NotMoved && !said.contains("did not end");
            let wanted = if untouched { NOT_MOVED } else { NOTHING_OPENED };
            assert_eq!(short, wanted, "{said}");
            fits_the_line(short);
            // after the end the person is told where it can go on, by hand there or here once released (audit M6)
            if want == Outcome::EndedThere && !said.contains("now") {
                assert!(t.contains(&format!("claude --resume {ID}")), "{said}: {t}");
            }
            // end-agent only after a held lease
            if s.calls.first() == Some(&"lease") && s.leases.first() != Some(&Leased::Held) {
                assert_eq!(s.calls, ["lease"], "{said}");
            }
        }
        // the release is asked every 5 s, 31 times in 150 s at most
        let mut s = Script {
            leases: vec![Leased::Held],
            ..Script::default()
        };
        go(&plan(), &mut s);
        assert_eq!(s.slept, RELEASE_MOST);
        assert_eq!(s.calls.iter().filter(|c| **c == "lease").count(), 1 + 31);
    }

    /// A failure past the end with nothing opened here gives host-b's pane back (unmark-moved, re-audit R5) and says so; one the agent says
    /// is not this move's any more adds nothing; one that cannot be asked says what that leaves. A tab here that is open and silent, or holds
    /// another conversation, keeps host-b's mark: something may still continue here. Negatives: a refusal, a pane never reached and a
    /// Claude that did not end are never unmarked (every_failure_before_the_tab_opens_nothing_and_closes_nothing).
    #[test]
    fn a_failure_past_the_end_gives_the_tab_back_and_says_so() {
        let past = || Script {
            leases: vec![Leased::Held, Leased::Expired],
            ..Script::default()
        };
        let mut s = past();
        assert_eq!(go(&plan(), &mut s), Outcome::EndedThere);
        assert_eq!(s.calls.last(), Some(&"unmark"));
        assert!(
            last(&s).1.ends_with("; host-b's tab is given back"),
            "{}",
            last(&s).1
        );
        let mut s = Script {
            unmark: Some(Ok(daneel_transport::Unmarked::Left)),
            ..past()
        };
        go(&plan(), &mut s);
        assert!(!last(&s).1.contains("given back"), "{}", last(&s).1);
        // a timeout may have given it back already; a refusal did not (audit of the too-large mapping)
        let mut s = Script {
            unmark: Some(Err(Error::new(Code::HostTimeout, "late"))),
            ..past()
        };
        go(&plan(), &mut s);
        assert!(
            last(&s).1.contains("may or may not be given back"),
            "{}",
            last(&s).1
        );
        let mut s = Script {
            unmark: Some(Err(Error::new(
                Code::AgentError,
                "its agent said something else",
            ))),
            ..past()
        };
        go(&plan(), &mut s);
        assert!(
            last(&s).1.contains("could not be given back"),
            "{}",
            last(&s).1
        );
        for (look, back) in [
            (Tab::Dead(23), true),
            (Tab::Gone, true),
            (Tab::Other, false),
            (Tab::NotYet, false),
        ] {
            let mut s = Script {
                leases: vec![Leased::Held, Leased::Released],
                looks: vec![look.clone()],
                ..Script::default()
            };
            assert_eq!(go(&plan(), &mut s), Outcome::Unanswered, "{look:?}");
            assert_eq!(s.calls.contains(&"unmark"), back, "{look:?}: {:?}", s.calls);
            assert!(!s.calls.contains(&"close"), "{look:?}");
        }
        // a tab that may have opened: not said that none did, where to look first, and then how it goes on
        let mut s = Script {
            leases: vec![Leased::Held, Leased::Released],
            open: Some(Err(NoTab::Unsure(
                "tmux here did not answer in time".into(),
            ))),
            ..Script::default()
        };
        assert_eq!(go(&plan(), &mut s), Outcome::Unanswered);
        assert!(!s.calls.contains(&"unmark") && !s.calls.contains(&"close"));
        assert_eq!(s.short.as_deref(), Some(MAYBE_OPENED));
        fits_the_line(MAYBE_OPENED);
        let t = last(&s).1;
        assert!(
            t.contains("may or may not have opened here") && t.contains("look for it here first"),
            "{t}"
        );
        assert!(t.contains(&format!("claude --resume {ID}")), "{t}");
        assert!(!t.contains("nothing was opened"), "{t}");
        // the good path asks nothing of the kind
        let mut s = Script {
            leases: vec![Leased::Held, Leased::Released],
            looks: vec![Tab::Answered],
            ..Script::default()
        };
        assert_eq!(go(&plan(), &mut s), Outcome::Moved);
        assert!(!s.calls.contains(&"unmark"));
    }

    /// The tab here answered and host-b's agent left its tab, or could not be asked: moved, said so, never as a failure.
    #[test]
    fn a_tab_there_that_is_left_is_said() {
        for (close, said) in [
            (Ok(false), "host-b's tab is left open"),
            (
                Err(Error::new(Code::HostTimeout, "late")),
                "may or may not be closed",
            ),
            (
                Err(Error::new(
                    Code::AgentError,
                    "its agent said something else",
                )),
                "could not be closed",
            ),
        ] {
            let mut s = Script {
                leases: vec![Leased::Held, Leased::Released],
                looks: vec![Tab::Answered],
                close: Some(close),
                ..Script::default()
            };
            assert_eq!(go(&plan(), &mut s), Outcome::MovedLeft);
            let (k, t) = last(&s);
            assert_eq!(k, Kind::Result);
            let short = s.short.as_deref().expect("an outcome");
            assert!(short.starts_with("moved here, old tab"), "{short}");
            fits_the_line(short);
            assert!(
                t.starts_with("moved here, in infra; ") && t.contains(said),
                "{t}"
            );
        }
    }

    /// The lease line against host-b's word: only `held WORD … no` before and `released WORD` after count; expired, none and another word
    /// never do (audit H2). An older sync program's help is no lease command.
    #[test]
    fn the_lease_is_read_against_the_holders_word() {
        let l = |rc, out| leased(rc, out, "HOST_B");
        assert_eq!(l(Some(0), "held HOST_B 3 1200 no\n"), Leased::Held);
        assert_eq!(l(Some(0), "released HOST_B 0 1200 yes\n"), Leased::Released);
        assert_eq!(
            l(Some(0), "held HOST_C 3 1200 no\n"),
            Leased::Other("HOST_C".into())
        );
        assert_eq!(
            l(Some(0), "released HOST_C 0 1200 yes\n"),
            Leased::Other("HOST_C".into())
        );
        assert_eq!(l(Some(0), "expired HOST_B 900 1200 yes\n"), Leased::Expired);
        assert_eq!(l(Some(0), "none - - 1200 yes\n"), Leased::None);
        assert_eq!(l(Some(0), "held HOST_B 3 1200 yes\n"), Leased::Here);
        assert_eq!(
            l(Some(0), "usage: sync-tool init|sync\n"),
            Leased::NoCommand
        );
        assert_eq!(
            l(Some(0), "held HOST_B 3 1200 no\nmore\n"),
            Leased::NoCommand
        );
        assert_eq!(l(Some(0), "held HOST_B 3 1200 maybe\n"), Leased::NoCommand);
        assert_eq!(l(Some(2), ""), Leased::NotAnId);
        assert_eq!(l(Some(3), ""), Leased::NoAnswer);
        assert_eq!(l(None, ""), Leased::Failed);
        // a holder that is a prefix of host-b's word is another one
        assert_eq!(
            leased(Some(0), "held HOST_B 3 1200 no\n", "HOST"),
            Leased::Other("HOST_B".into())
        );
        // another machine's word shown as text
        assert_eq!(
            l(Some(0), "held X\u{202e}Y 3 1200 no\n"),
            Leased::Other("X?Y".into())
        );
    }

    /// The plan the child takes: every word checked again; a plan whose words the panel would not have written is none.
    #[test]
    fn a_plan_is_read_back_and_a_forged_one_is_refused() {
        let p = plan();
        assert_eq!(Plan::from_json(&p.to_json()), Some(p.clone()));
        let w = Plan {
            does: Does::Wait,
            group: None,
            ..p.clone()
        };
        assert_eq!(Plan::from_json(&w.to_json()), Some(w));
        let bad = |f: &dyn Fn(&mut Plan)| {
            let mut q = p.clone();
            f(&mut q);
            Plan::from_json(&q.to_json())
        };
        assert_eq!(bad(&|q| q.nonce = "short".into()), None);
        assert_eq!(bad(&|q| q.nonce = "UPPERCASE1".into()), None);
        assert_eq!(bad(&|q| q.server = "12 34".into()), None);
        assert_eq!(bad(&|q| q.server = "1234".into()), None);
        assert_eq!(bad(&|q| q.host = "Host B".into()), None);
        assert_eq!(bad(&|q| q.name = "a\\b".into()), None);
        assert_eq!(bad(&|q| q.path = "relative".into()), None);
        assert_eq!(bad(&|q| q.group = Some("a#b".into())), None);
        assert_eq!(bad(&|q| q.client = "a\nb".into()), None);
        assert_eq!(bad(&|q| q.works = Some(vec![1; 65])), None);
        let unknown = Plan {
            works: None,
            ..p.clone()
        };
        assert_eq!(Plan::from_json(&unknown.to_json()), Some(unknown));
        let forged = p
            .to_json()
            .replace(ID, "0F8E2C1A-9B3D-4E5F-A6B7-C8D9E0F1A2B3");
        assert_eq!(Plan::from_json(&forged), None);
        assert_eq!(Plan::from_json("not json"), None);
    }

    /// The child's caller check: an agent's pane by its command, its state, either conversation or its start command; a pane tmux cannot show
    /// is one too. Negative: a shell's pane is none.
    #[test]
    fn a_caller_in_an_agents_pane_is_refused() {
        assert!(!agents_pane(Some("sh||||/bin/sh\n")));
        for said in [
            "claude||||sh",
            ".claude-wrapped||||sh",
            "bwrap||||sh",
            "sh|idle|||sh",
            &format!("sh||{ID}||sh"),
            "sh|||ses_1|sh",
            "sh||||claude --resume x",
            "garbled",
        ] {
            assert!(agents_pane(Some(said)), "{said}");
        }
        assert!(agents_pane(None));
    }

    /// The child takes only a regular 0600 file of its user's in the plans' folder, reads it once (it is gone after), and none of another
    /// shape: a link, another mode, another folder.
    #[test]
    fn a_plan_is_taken_once_from_its_folder_only() {
        use std::os::unix::fs::PermissionsExt;
        let lab = daneel_lab::LabRoot::new("move-plan");
        let dir = lab.path().join("move");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let put = |name: &str, mode: u32| {
            let f = dir.join(name);
            std::fs::write(&f, plan().to_json()).expect("write");
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(mode)).expect("chmod");
            f
        };
        let good = put("good", 0o600);
        assert_eq!(take_from(&good, &dir), Ok(plan()));
        assert!(!good.exists(), "read once");
        assert!(take_from(&good, &dir).is_err(), "and not again");
        let wide = put("wide", 0o644);
        assert!(take_from(&wide, &dir).is_err());
        assert!(wide.exists(), "a refused one is not taken");
        let link = dir.join("link");
        std::os::unix::fs::symlink(put("target", 0o600), &link).expect("symlink");
        assert!(take_from(&link, &dir).is_err());
        let elsewhere = lab.path().join("elsewhere");
        std::fs::write(&elsewhere, plan().to_json()).expect("write");
        std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o600))
            .expect("chmod");
        assert!(take_from(&elsewhere, &dir).is_err());
        let forged = put("forged", 0o600);
        std::fs::write(&forged, plan().to_json().replace("123-456", "x")).expect("write");
        assert!(take_from(&forged, &dir).is_err());
    }

    /// The nonce is 8 to 32 of [0-9a-z], as the agent takes it, and two in a row differ.
    #[test]
    fn a_nonce_is_what_the_agent_takes() {
        let (a, b) = (nonce(), nonce());
        assert!(nonce_ok(&a) && nonce_ok(&b), "{a} {b}");
        assert_ne!(a, b);
        assert_eq!(base36(0), "0");
        assert_eq!(base36(35), "z");
        assert_eq!(base36(36), "10");
    }

    /// The question says what ends there in so many words, names the session by its row as text, and offers the wait only for one that
    /// works or asks.
    #[test]
    fn the_question_says_claude_ends_on_host_b() {
        let row = Row {
            host: "host-b",
            server: "1-2",
            pane: 3,
            id: SessionId::parse(ID).expect("an id"),
            session: "main",
            window: 1,
            window_name: "#(touch planted)\u{202e}",
            path: "/srv/example/proj/",
            group: None,
            state: None,
        };
        let q = question(&row, false, Some(0));
        assert_eq!(
            q[0],
            "Move host-b · main:1 #(touch planted)? (in proj) here?"
        );
        assert!(
            q.iter().any(|l| l.starts_with("Claude ends on host-b")),
            "{q:?}"
        );
        assert!(!q.iter().any(|l| l.contains("Wait until it is done")));
        assert!(
            question(&row, true, None)
                .iter()
                .any(|l| l.contains("Wait until it is done"))
        );
        // nothing for a person names a board, phase or ticket
        let digit = |l: &str| l.contains(|c: char| c.is_ascii_digit());
        // a number only where there is one, and in every case that background work ends there
        let said = |n| question(&row, false, n)[2].clone();
        assert!(said(Some(0)).starts_with("No command of its Claude still runs on host-b."));
        assert!(
            said(Some(1))
                .starts_with("1 command of its Claude still runs on host-b and ends with it.")
        );
        assert!(
            said(Some(3))
                .starts_with("3 commands of its Claude still run on host-b and end with it.")
        );
        let unknown = said(None);
        assert!(
            unknown.contains("in the background on host-b ends with it") && !digit(&unknown),
            "{unknown}"
        );
        // a sub-agent's own commands look the same: never called background ones where they are counted
        for n in [0, 1, 3] {
            assert!(!said(Some(n)).contains("background"), "{n}");
        }
        for l in question(&row, true, None) {
            for w in ["board", "phase", "ticket", "plan"] {
                assert!(
                    !l.to_lowercase()
                        .split(|c: char| !c.is_alphanumeric())
                        .any(|x| x == w),
                    "{l}"
                );
            }
        }
    }

    /// host-b's window name is the tab's name here only where transport's name_ok and the agent's rule take it; else `continue`.
    #[test]
    fn the_carried_name_passes_name_ok_or_is_continue() {
        assert_eq!(tab_name("dbx"), "dbx");
        assert_eq!(tab_name("#(touch planted)"), "#(touch planted)");
        for bad in ["", "a'b", "a!b", "a\\b", "a\u{1b}b", &"x".repeat(65)] {
            assert_eq!(tab_name(bad), "continue", "{bad:?}");
        }
    }
}
