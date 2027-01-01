//! The plan of a message to a group or to chosen tabs: which sessions would get it. It reads this machine's tmux and, for a view, what the
//! service last heard of the other machine; it writes to no pane, buffer or file, and asks no other machine. Sending is not built.

use crate::own::{SHOWN_NAME, TARGET, VIEW_PANE, view_target};
use crate::panel::{self, AGENT_COMMANDS, HostPanes};
use daneel_core::config::Config;
use daneel_core::state::AgentState;
use daneel_core::{Code, Error};
use daneel_i18n::T;
use daneel_json::Value;
use daneel_proto::{PASTE_MAX, SessionId, clean, paste_text_ok};
use daneel_transport::{local_tmux, tmux_inside};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::time::Duration;

/// The words, for the command that reads the text.
pub use daneel_i18n::send as words;

const DEADLINE: Duration = Duration::from_secs(3);
/// The most sessions a plan has; more is refused whole, never cut.
const MOST: usize = 64;
/// Claude Code folds a paste from 4 lines, or somewhere between 790 and 810 characters (measured on 2.1.354), and the model then gets it as
/// pasted content.
const FOLD_LINES: usize = 4;
const FOLD_CHARS: usize = 790;

/// Whose sessions.
#[derive(Clone, Copy)]
pub enum To<'a> {
    Group(&'a str),
    Chosen { client: &'a str, session: &'a str },
}

/// A plan, for people and for programs.
pub struct Plan {
    pub text: String,
    pub data: Value,
}

/// Why a session would not get the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Working,
    Asking,
    Error,
    NoState,
    NotAgent,
    AgentNotSupported,
    Own,
    NoConversation,
    NotRead,
    BadView,
}

impl Why {
    fn word(self) -> &'static str {
        match self {
            Why::Working => "working",
            Why::Asking => "asking",
            Why::Error => "error",
            Why::NoState => "no_state",
            Why::NotAgent => "not_agent",
            Why::AgentNotSupported => "agent_not_supported",
            Why::Own => "self",
            Why::NoConversation => "no_conversation",
            Why::NotRead => "not_read",
            Why::BadView => "bad_view",
        }
    }

    fn says(self) -> &'static T {
        match self {
            Why::Working => &words::WHY_WORKING,
            Why::Asking => &words::WHY_ASKING,
            Why::Error => &words::WHY_ERROR,
            Why::NoState => &words::WHY_NO_STATE,
            Why::NotAgent => &words::WHY_NOT_AGENT,
            Why::AgentNotSupported => &words::WHY_AGENT_NOT_SUPPORTED,
            Why::Own => &words::WHY_SELF,
            Why::NoConversation => &words::WHY_NO_CONVERSATION,
            Why::NotRead => &words::WHY_NOT_READ,
            Why::BadView => &words::WHY_BAD_VIEW,
        }
    }
}

struct Session {
    host: String,
    machine: String,
    server: String,
    pane: u32,
    conversation: Option<SessionId>,
    tab: String,
    state: Option<AgentState>,
    why: Option<Why>,
    /// Seconds since its machine last answered, where it does not answer now.
    seen: Option<u64>,
}

struct Skipped {
    tab: String,
    window: String,
    why: Why,
}

/// One pane of this machine as the list below gives it. tmux takes control characters out of every field but the name, so that no value shifts another.
struct Pane<'a> {
    server: &'a str,
    window: &'a str,
    id: u32,
    dead: bool,
    command: &'a str,
    state: &'a str,
    claude: &'a str,
    opencode: bool,
    view: bool,
    target: &'a str,
    name: &'a str,
}

fn pane(line: &str) -> Option<Pane<'_>> {
    let mut f = line.splitn(11, '\t');
    Some(Pane {
        server: f.next()?,
        window: f.next()?,
        id: f.next()?.strip_prefix('%')?.parse().ok()?,
        dead: f.next()? != "0",
        command: f.next()?,
        state: f.next()?,
        claude: f.next()?,
        opencode: f.next()? == "o",
        view: f.next()? == "v",
        target: f.next()?,
        name: f.next()?,
    })
}

fn usage(m: impl Into<String>) -> Error {
    Error::new(Code::Usage, m)
}

/// The text's rules: `paste`'s, and no command (measured on Claude Code 2.1.354: `!` plus Enter ran in the shell with no permission prompt,
/// `exit`, `quit` and `:q` ended it).
fn text_ok(text: &str) -> Result<(), &'static str> {
    if text.trim().is_empty() {
        return Err(words::NO_TEXT.en);
    }
    if text.len() > PASTE_MAX {
        return Err(words::TOO_LONG.en);
    }
    paste_text_ok(text)?;
    let t = text.trim();
    const ENDS: [&str; 6] = ["exit", "quit", ":q", ":q!", ":wq", ":wq!"];
    if t.starts_with(['!', '/']) || ENDS.iter().any(|w| t.eq_ignore_ascii_case(w)) {
        return Err(words::COMMAND_TEXT.en);
    }
    Ok(())
}

/// Only an agent at its prompt takes a text.
fn state_why(state: Option<AgentState>) -> Option<Why> {
    match state {
        Some(AgentState::Idle | AgentState::Done) => None,
        Some(AgentState::Working) => Some(Why::Working),
        Some(AgentState::Blocked(_)) => Some(Why::Asking),
        Some(AgentState::Error) => Some(Why::Error),
        None => Some(Why::NoState),
    }
}

fn state_word(state: AgentState) -> &'static str {
    match state {
        AgentState::Idle => "idle",
        AgentState::Done => "done",
        AgentState::Working => "working",
        AgentState::Blocked(_) => "asking",
        AgentState::Error => "error",
    }
}

/// Claude Code by its name, or in bwrap (which runs anything) with its conversation id; the state, then the id a later send is bound to.
fn agent_why(
    command: &str,
    claude_id: bool,
    opencode: bool,
    state: Option<AgentState>,
    conversation: Option<SessionId>,
) -> Option<Why> {
    let claude = command == "claude" || (command == "bwrap" && claude_id);
    if command == "opencode" || (command == "bwrap" && !claude && opencode) {
        Some(Why::AgentNotSupported)
    } else if !claude {
        Some(Why::NotAgent)
    } else {
        state_why(state).or_else(|| conversation.is_none().then_some(Why::NoConversation))
    }
}

/// A pane of this machine: `None` when it is no agent's (a shell is never listed, so never a target).
fn local_why(p: &Pane, own: Option<u32>) -> Option<(Option<SessionId>, Option<Why>)> {
    let named = p.command != "bwrap" && AGENT_COMMANDS.contains(&p.command);
    if !(named || !p.claude.is_empty() || p.opencode || !p.state.is_empty()) {
        return None;
    }
    let conversation = SessionId::parse(p.claude);
    let why = if own == Some(p.id) {
        Some(Why::Own)
    } else if p.dead {
        Some(Why::NotAgent)
    } else {
        agent_why(
            p.command,
            !p.claude.is_empty(),
            p.opencode,
            AgentState::from_wire(p.state),
            conversation,
        )
    };
    Some((conversation, why))
}

/// A view's session, from what the service last heard of its machine. `None`: that pane is no agent's.
fn far_session(
    hosts: &[HostPanes],
    host: &str,
    machine: &str,
    server: &str,
    pane: u32,
    tab: &str,
) -> Option<Session> {
    let mut s = Session {
        host: host.to_owned(),
        machine: machine.to_owned(),
        server: server.to_owned(),
        pane,
        conversation: None,
        tab: tab.to_owned(),
        state: None,
        why: Some(Why::NotRead),
        seen: None,
    };
    let Some(h) = hosts.iter().find(|h| h.name == host && h.counts()) else {
        return Some(s);
    };
    let same = h
        .server
        .is_some_and(|id| server == format!("{}-{}", id.pid, id.start_time));
    let found = h.panes.iter().find(|p| p.pane_id == i64::from(pane));
    let Some(p) = found.filter(|_| same) else {
        return Some(s);
    };
    if !p.agent() {
        return None;
    }
    s.state = p.state;
    s.conversation = p.claude_session;
    s.seen = (h.health != panel::Health::Ok)
        .then(|| h.age.map(|a| a.as_secs()))
        .flatten();
    let id = s.conversation.is_some();
    // believe: an agent that ended (dead, or another program in front) is no agent to send to, as a dead pane of here (local_why)
    s.why = if p.ended() {
        Some(Why::NotAgent)
    } else {
        agent_why(&p.command, id, false, s.state, s.conversation)
    };
    Some(s)
}

/// What the plan's id is made of: the text and who, never how they are now, and in an order of its own (a tab that moves changes nothing).
fn material(text: &str, sessions: &[Session]) -> Vec<u8> {
    let mut who: Vec<String> = sessions
        .iter()
        .map(|s| {
            let c = s.conversation.as_ref().map_or("-", SessionId::as_str);
            format!("{}\t{}\t{}\t{c}\n", s.host, s.server, s.pane)
        })
        .collect();
    who.sort_unstable();
    let mut m = format!("daneel-plan 1\n{}\n{text}\n", text.len()).into_bytes();
    for w in who {
        m.extend_from_slice(w.as_bytes());
    }
    m
}

/// SHA-256 by a program, as all cryptography here: coreutils' `sha256sum`, or `shasum` where there is none (macOS). The bytes hold the text,
/// which is never written to disk: they go by a pipe (`memory_file` is a file without a name on macOS), filled by a thread of its own, so that
/// whoever waits with the deadline never blocks on it.
fn sha256(bytes: &[u8]) -> Result<String, Error> {
    sha256_by(&[("sha256sum", &[]), ("shasum", &["-a", "256"])], bytes)
}

/// The first of `programs` that reads all of `bytes` and prints their hash.
fn sha256_by(programs: &[(&str, &[&str])], bytes: &[u8]) -> Result<String, Error> {
    let fail = || Error::new(Code::Spawn, words::NO_HASH.en);
    for &(program, args) in programs {
        let (read, mut write) = std::io::pipe().map_err(|_| fail())?;
        let (run, fed) = std::thread::scope(|s| {
            let writer = std::thread::Builder::new()
                .spawn_scoped(s, move || write.write_all(bytes))
                .map_err(|_| fail())?;
            // the command holds the pipe's other end: dropped before the writer is waited for, so a program that ended early leaves it none
            let run = {
                let mut c = std::process::Command::new(program);
                c.args(args);
                daneel_transport::run_with(&mut c, read.into(), DEADLINE, 1024)
            };
            Ok::<_, Error>((run, writer.join().is_ok_and(|w| w.is_ok())))
        })?;
        let Ok(f) = run else {
            continue;
        };
        let out = String::from_utf8_lossy(&f.stdout);
        let hex = out.split_whitespace().next().unwrap_or("");
        if fed
            && f.status.success()
            && hex.len() == 64
            && hex.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Ok(hex.to_owned());
        }
    }
    Err(fail())
}

/// The tmux this runs in, from the environment: its server's pid and this pane.
fn inside() -> (Option<String>, Option<u32>) {
    let var = |k| std::env::var(k).ok().filter(|v| !v.is_empty());
    let pid = var("TMUX").and_then(|t| t.rsplit(',').nth(1).map(str::to_owned));
    let pane = var("TMUX_PANE").and_then(|p| p.strip_prefix('%')?.parse().ok());
    (pid, pane)
}

/// The windows asked for, `@ID`.
fn windows(config: &Config, to: To) -> Result<Vec<String>, Error> {
    let (client, session) = match to {
        To::Group(name) => return crate::group::members(config, name),
        To::Chosen { client, session } => (client, session),
    };
    // a selection is read from the tmux this runs in, the panes from the configuration's, and window numbers are each server's own
    let here = local_tmux(config, &["display-message", "-p", "#{pid}"], DEADLINE);
    let outside = std::env::var_os("TMUX")
        .as_deref()
        .and_then(tmux_inside)
        .is_none();
    if outside || inside().0.as_deref() != here.as_deref().map(str::trim) {
        return Err(usage(words::OTHER_SERVER.en));
    }
    let ids = crate::select::chosen(client, session)?;
    if ids.is_empty() {
        return Err(usage(words::NONE_CHOSEN.en));
    }
    Ok(ids)
}

/// `daneel group send NAME --dry-run` and `daneel select send CLIENT SESSION --dry-run`.
pub fn dry_run(config: &Config, to: To, text: &str, runtime: Option<&Path>) -> Result<Plan, Error> {
    text_ok(text).map_err(usage)?;
    let windows = windows(config, to)?;
    // `[^ -~]`: all but printable ASCII, which takes tab and newline. A class with a `:` in it ends tmux's modifier there and the value
    // reads as empty (measured on 3.8a: `[^a-z:]` made every state no_state)
    let format = format!(
        "#{{pid}}-#{{start_time}}\t#{{window_id}}\t#{{pane_id}}\t#{{pane_dead}}\t#{{s/[^ -~]/_/:pane_current_command}}\t\
         #{{s/[^ -~]/_/:@claude}}\t#{{s/[^ -~]/_/:@claude_session}}\t#{{?#{{!=:#{{@opencode_session}},}},o,}}\t\
         #{{?{VIEW_PANE},v,}}\t#{{s/[^ -~]/_/:{TARGET}}}\t{SHOWN_NAME}"
    );
    let listed = local_tmux(config, &["list-panes", "-a", "-F", &format], DEADLINE)
        .ok_or_else(|| Error::new(Code::TmuxDown, "no tmux server is running here"))?;
    let panes: Vec<Pane> = listed.lines().filter_map(pane).collect();
    let (pid, own) = inside();
    // a pane's number on another server is another pane
    let server_pid = panes.first().and_then(|p| p.server.split('-').next());
    let own = own.filter(|_| server_pid == pid.as_deref());
    let me = config.hosts.iter().find(|h| h.local);
    let me_name = me.map_or("local", |h| h.name.as_str());
    let me_label = me.map_or("local", |h| h.label());
    // the service is asked only where there is a view
    let views = panes
        .iter()
        .any(|p| p.view && windows.iter().any(|w| w == p.window));
    let hosts = match runtime
        .filter(|_| views)
        .map(|r| crate::panel_now(config, r))
    {
        Some(panel::Answer::Hosts(h)) => h,
        _ => Vec::new(),
    };
    let mut sessions: Vec<Session> = Vec::new();
    let mut skipped = Vec::new();
    for window in &windows {
        let (mut agents, mut bad_view, mut name) = (false, false, "");
        for p in panes.iter().filter(|p| p.window == window) {
            name = p.name;
            let found = if p.view {
                match view_target(config, p.target) {
                    Ok((h, server, pane)) => {
                        far_session(&hosts, &h.name, h.label(), server, pane, &clean(p.name))
                    }
                    Err(_) => {
                        bad_view = true;
                        None
                    }
                }
            } else {
                local_why(p, own).map(|(conversation, why)| Session {
                    host: me_name.to_owned(),
                    machine: me_label.to_owned(),
                    server: p.server.to_owned(),
                    pane: p.id,
                    conversation,
                    tab: clean(p.name),
                    state: AgentState::from_wire(p.state),
                    why,
                    seen: None,
                })
            };
            let Some(s) = found else { continue };
            agents = true;
            // once, however many tabs show it
            let twice = |o: &Session| o.host == s.host && o.server == s.server && o.pane == s.pane;
            if !sessions.iter().any(twice) {
                sessions.push(s);
            }
        }
        // a broken view is said even beside an agent of here: what it shows is in no list
        if bad_view || !agents {
            skipped.push(Skipped {
                tab: clean(name),
                window: window.clone(),
                why: if bad_view {
                    Why::BadView
                } else {
                    Why::NotAgent
                },
            });
        }
    }
    if sessions.len() > MOST {
        let n = sessions.len();
        return Err(usage(words::TOO_MANY.fill(&[&n]).to_string()));
    }
    let id = sha256(&material(text, &sessions))?;
    let folded = text.lines().count() >= FOLD_LINES || text.chars().count() > FOLD_CHARS;
    Ok(Plan {
        text: said(&id, &sessions, &skipped, folded),
        data: data(id, &sessions, &skipped, folded),
    })
}

fn said(id: &str, sessions: &[Session], skipped: &[Skipped], folded: bool) -> String {
    let mut out = format!("{}\n", words::HEAD.fill(&[&id]));
    type Is = fn(Option<Why>) -> bool;
    let lists: [(&T, Is); 3] = [
        (&words::WOULD, |w| w.is_none()),
        (&words::REFUSED, |w| w.is_some_and(|w| w != Why::NotRead)),
        (&words::NOT_READ_HEAD, |w| w == Some(Why::NotRead)),
    ];
    if sessions.iter().all(|s| s.why.is_some()) {
        let _ = writeln!(out, "{}", words::NO_TAKER.get());
    }
    for (head, is) in lists {
        let n = sessions.iter().filter(|s| is(s.why)).count();
        if n == 0 {
            continue;
        }
        let _ = writeln!(out, "{}", head.fill(&[&n]));
        for s in sessions.iter().filter(|s| is(s.why)) {
            let _ = write!(out, "  {}  {}  %{}", s.machine, s.tab, s.pane);
            if let Some(state) = s.state {
                let _ = write!(out, "  {}", state_word(state));
            }
            if let Some(why) = s.why {
                let _ = write!(out, " · {}", why.says().get());
            }
            out.push('\n');
        }
    }
    if !skipped.is_empty() {
        let _ = writeln!(out, "{}", words::SKIPPED.fill(&[&skipped.len()]));
        for s in skipped {
            let _ = writeln!(out, "  {}  {} · {}", s.window, s.tab, s.why.says().get());
        }
    }
    if folded {
        let _ = writeln!(out, "{}", words::FOLDS.get());
    }
    out
}

fn data(id: String, sessions: &[Session], skipped: &[Skipped], folded: bool) -> Value {
    let word = |w: Option<&str>| w.map_or(Value::Null, Value::from);
    let sessions: Vec<Value> = sessions
        .iter()
        .map(|s| {
            let would = match s.why {
                None => "send",
                Some(Why::NotRead) => "not_read",
                Some(_) => "refused",
            };
            let conversation = s.conversation.as_ref().map(SessionId::as_str);
            let seen = s.seen.map_or(Value::Null, |a| Value::from(a as i64));
            Value::object([
                ("host", Value::from(s.host.as_str())),
                ("machine", Value::from(s.machine.as_str())),
                ("tab", Value::from(s.tab.as_str())),
                ("server", Value::from(s.server.as_str())),
                ("pane", Value::from(i64::from(s.pane))),
                ("conversation", word(conversation)),
                ("was", word(s.state.map(state_word))),
                ("would", Value::from(would)),
                ("why", word(s.why.map(Why::word))),
                ("last_seen_s", seen),
            ])
        })
        .collect();
    let skipped: Vec<Value> = skipped
        .iter()
        .map(|s| {
            Value::object([
                ("tab", Value::from(s.tab.as_str())),
                ("window", Value::from(s.window.as_str())),
                ("why", Value::from(s.why.word())),
            ])
        })
        .collect();
    Value::object([
        ("plan", Value::from(id)),
        ("dry_run", Value::from(true)),
        ("folded", Value::from(folded)),
        ("sessions", Value::from(sessions)),
        ("skipped", Value::from(skipped)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Stale;
    use crate::panel::{Health, PaneRow, ServerId};

    const ID: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";

    fn row(pane_id: i64, command: &str, state: Option<AgentState>) -> PaneRow {
        PaneRow {
            session: "s".into(),
            window: 0,
            pane_id,
            window_name: "w".into(),
            command: command.into(),
            state,
            path: String::new(),
            title: String::new(),
            activity: 0,
            since: 0,
            since_least: false,
            snoozed: 0,
            active: true,
            tab: 0,
            claude_session: SessionId::parse(ID),
            degree: daneel_core::state::Degree::None,
            why: daneel_core::state::Why::NoAgent,
            last: None,
            group: None,
            group_said: false,
            roles: Vec::new(),
            usage: crate::panel::Usage::None,
            review: None,
            question: None,
        }
    }

    fn host(health: Health, age: u64, panes: Vec<PaneRow>) -> Vec<HostPanes> {
        vec![HostPanes {
            name: "host-b".into(),
            health,
            age: Some(Duration::from_secs(age)),
            server: Some(ServerId {
                pid: 1,
                start_time: 1,
            }),
            panes,
            rejected: 0,
            stale: Stale::DEFAULT,
            down: None,
            asleep_since: None,
            unanswered_since: None,
            missed: Vec::new(),
            ended: Vec::new(),
            ended_since: 0,
            usage: false,
            can_group: None,
            can_group_if: None,
            can_move: None,
            can_close: None,
        }]
    }

    fn far(hosts: &[HostPanes], server: &str, pane: u32) -> Option<(Option<Why>, bool)> {
        far_session(hosts, "host-b", "b", server, pane, "t")
            .map(|s| (s.why, s.conversation.is_some()))
    }

    #[test]
    fn a_view_is_said_by_what_the_service_last_heard() {
        let mut shell = row(4, "zsh", None);
        shell.claude_session = None;
        let h = host(
            Health::Ok,
            0,
            vec![
                row(1, "claude", Some(AgentState::Done)),
                row(2, "claude", Some(AgentState::Working)),
                row(3, "opencode", Some(AgentState::Idle)),
                shell,
                row(5, "claude", None),
            ],
        );
        assert_eq!(far(&h, "1-1", 1), Some((None, true)));
        assert_eq!(far(&h, "1-1", 2), Some((Some(Why::Working), true)));
        assert_eq!(
            far(&h, "1-1", 3),
            Some((Some(Why::AgentNotSupported), true))
        );
        assert_eq!(far(&h, "1-1", 4), None, "a shell is no target");
        assert_eq!(far(&h, "1-1", 5), Some((Some(Why::NoState), true)));
        // believe: a dead claude pane, its done as it was, is no target; negative: the same pane alive is one
        let mut dead = row(6, "claude", None);
        (dead.degree, dead.why, dead.last) = (
            daneel_core::state::Degree::Ended,
            daneel_core::state::Why::Dead,
            Some(AgentState::Done),
        );
        let alive = row(7, "claude", Some(AgentState::Done));
        let both = host(Health::Ok, 0, vec![dead, alive]);
        assert_eq!(far(&both, "1-1", 6), Some((Some(Why::NotAgent), true)));
        assert_eq!(far(&both, "1-1", 7), Some((None, true)));
        let unread = Some((Some(Why::NotRead), false));
        assert_eq!(far(&h, "1-2", 1), unread, "its tmux started again");
        assert_eq!(far(&h, "1-1", 9), unread, "no such pane");
        assert_eq!(far(&[], "1-1", 1), unread, "no service");
        // silent for longer than stale.after: what it said no longer holds
        let gone = host(
            Health::Stuck("no answer".into()),
            601,
            vec![row(1, "claude", Some(AgentState::Idle))],
        );
        assert_eq!(far(&gone, "1-1", 1), unread);
        // silent, but not for that long: still said, with how long ago it was heard
        let seen =
            |h: &[HostPanes]| far_session(h, "host-b", "b", "1-1", 1, "t").and_then(|s| s.seen);
        let late = host(
            Health::Stuck("no answer".into()),
            40,
            vec![row(1, "claude", Some(AgentState::Idle))],
        );
        assert_eq!(seen(&late), Some(40));
        assert_eq!(seen(&h), None);
    }

    /// More than a pipe holds: the one who writes it is not the one who waits.
    #[test]
    fn the_hash_is_of_all_of_it() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256(b"abc").expect("sha256"), abc);
        let million = "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0";
        assert_eq!(sha256(&vec![b'a'; 1_000_000]).expect("sha256"), million);
    }

    /// A program that answers without having read the text has not hashed it, whatever it prints. More than a pipe holds, so that the write
    /// cannot end before the program closes its input.
    #[test]
    fn a_hash_of_a_text_not_read_is_refused() {
        let hex = "0".repeat(64);
        let script = format!("exec <&-; echo {hex}");
        let by = sha256_by(&[("sh", &["-c", &script])], &vec![b'a'; 1_000_000]);
        assert_eq!(by.map_err(|e| e.code), Err(Code::Spawn));
        // the same program is believed once it has read all of it
        let script = format!("cat >/dev/null; echo {hex}");
        let by = sha256_by(&[("sh", &["-c", &script])], b"a");
        assert_eq!(by.ok(), Some(hex));
    }

    fn one(pane: u32, conversation: Option<&str>, state: AgentState) -> Session {
        Session {
            host: "host-a".into(),
            machine: "a".into(),
            server: "1-1".into(),
            pane,
            conversation: conversation.and_then(SessionId::parse),
            tab: "t".into(),
            state: Some(state),
            why: state_why(Some(state)),
            seen: None,
        }
    }

    #[test]
    fn the_id_is_made_of_the_text_and_who() {
        use AgentState::{Idle, Working};
        let base = material("x", &[one(1, Some(ID), Idle), one(2, None, Idle)]);
        let same = material("x", &[one(2, None, Working), one(1, Some(ID), Working)]);
        assert_eq!(base, same, "neither a state nor the order");
        for other in [
            material("y", &[one(1, Some(ID), Idle), one(2, None, Idle)]),
            material("x", &[one(1, Some(ID), Idle)]),
            material("x", &[one(1, None, Idle), one(2, None, Idle)]),
        ] {
            assert_ne!(base, other);
        }
    }

    #[test]
    fn a_command_is_not_a_message() {
        for t in [
            "!ls", "/x", " \n !x", "exit", "quit\n", " :q", ":q!", ":wq", ":wq!",
        ] {
            assert_eq!(text_ok(t), Err(words::COMMAND_TEXT.en), "{t:?}");
        }
        for t in ["Exit", "QUIT", ":Wq"] {
            assert_eq!(text_ok(t), Err(words::COMMAND_TEXT.en), "{t:?}");
        }
        assert_eq!(text_ok(" \n\t"), Err(words::NO_TEXT.en));
        for t in ["exit now", "a!", "a /b", ":qa", "quitting"] {
            assert_eq!(text_ok(t), Ok(()), "{t:?}");
        }
        assert_eq!(text_ok(&"x".repeat(PASTE_MAX + 1)), Err(words::TOO_LONG.en));
        assert!(text_ok(&"x".repeat(PASTE_MAX)).is_ok());
    }
}
