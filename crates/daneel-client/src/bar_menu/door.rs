//! `daneel group close|restart|seen|snooze|export|side NAME`, and the same with `--select` over the caller's client's selection: the door of
//! people and assistants to what the bar's menus over a group or a selection do, by the same code (the menus' `snooze_each`, `export_each`,
//! `seen_each`, `holds`, Close… and Restart…'s question, and side.rs's `join`).
//!
//! Side joins the tabs of one session that are this machine's own and no other session holds, two to four, four panes at most, into the
//! first (side.rs); views and tabs another session holds are left and said. It asks nothing: nothing closes but the emptied windows, and every
//! process keeps running. With `--select` the joined tab is shown on that client's session and the selection ends; by a group's name it is
//! shown only where the session's current tab was one that closes, and the caller's selection ends where it held one of them.
//!
//! Close and restart do nothing by themselves: they open the question, always as the popup in its command's form (close.rs `open_door`,
//! daneel-tui's question.rs `Mode::Door`: it says a command asked, takes no key for a second, and its yes is the word `yes` and Enter), on the
//! session's latest client; with `--select` on the client whose selection it is. With no client, or a menu or popup open on it, they refuse
//! and say why, and no question is left open by a refusal. This guards against a slip (a person's stray key, an assistant's guess); it is
//! no boundary against a program of the same user, which can close a tab, or run what the yes runs, by itself.

use super::{Tab, Verb, holds};
use daneel_core::config::Config;
use daneel_core::{Code, Error};
use daneel_json::Value;
use daneel_transport::local_tmux;
use std::fmt::Write as _;
use std::time::Duration;

const DEADLINE: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Close,
    Restart,
    Seen,
    Snooze,
    Export(crate::export::Format),
    Side,
}

impl Act {
    pub fn of(word: &str, format: crate::export::Format) -> Option<Act> {
        Some(match word {
            "close" => Act::Close,
            "restart" => Act::Restart,
            "seen" => Act::Seen,
            "snooze" => Act::Snooze,
            "export" => Act::Export(format),
            "side" => Act::Side,
            _ => return None,
        })
    }

    pub fn word(self) -> &'static str {
        match self {
            Act::Close => "close",
            Act::Restart => "restart",
            Act::Seen => "seen",
            Act::Snooze => "snooze",
            Act::Export(_) => "export",
            Act::Side => "side",
        }
    }
}

/// What the door acts on.
#[derive(Clone, Copy, Debug)]
pub enum Over<'a> {
    Group(&'a str),
    /// The selection of the caller's client.
    Chosen,
    /// These tabs of this tmux, by number, whatever their sessions: the panel's chosen rows (`daneel group windows ACT PID @N…`). The pid
    /// is the server's that the numbers were read from: tab numbers start again with a new server, which is refused.
    Windows(&'a [u32], i64),
}

pub struct Done {
    pub text: String,
    pub data: Value,
}

fn tmux(config: &Config, args: &[&str]) -> Result<String, Error> {
    local_tmux(config, args, DEADLINE)
        .ok_or_else(|| Error::new(Code::TmuxDown, "tmux did not answer"))
}

/// The tabs of the group on the bars of this tmux, each session's as its bar has them (a view's own session is no bar).
fn group_tabs(
    config: &Config,
    name: &str,
    first: Option<&str>,
) -> Result<Vec<(String, Vec<Tab>)>, Error> {
    let listed = tmux(
        config,
        &[
            "list-sessions",
            "-f",
            "#{!:#{@dnl_agent}}",
            "-F",
            "#{session_id}",
        ],
    )?;
    let out = each_once(config, listed.lines(), first, |t| {
        t.group.as_deref() == Some(name)
    })?;
    if out.is_empty() {
        return Err(Error::new(
            Code::Usage,
            format!("no tab is in a group {name:?} here"),
        ));
    }
    Ok(out)
}

/// The tabs that `keep` keeps on the bars of these sessions, by session, each once: a window is in every session of a session group, and in
/// every session it is linked to, and is one tab (audit: Close… was refused as over two sessions, Export wrote two files, Seen counted two).
/// `first`, the caller's session, takes what it holds; then the others, in tmux's order.
fn each_once<'a>(
    config: &Config,
    listed: impl Iterator<Item = &'a str>,
    first: Option<&str>,
    keep: impl Fn(&Tab) -> bool,
) -> Result<Vec<(String, Vec<Tab>)>, Error> {
    let mut sessions: Vec<&str> = listed.filter(|l| l.starts_with('$')).collect();
    if let Some(at) = first.and_then(|f| sessions.iter().position(|s| *s == f)) {
        let own = sessions.remove(at);
        sessions.insert(0, own);
    }
    let mut out = Vec::new();
    let mut taken: Vec<u32> = Vec::new();
    for session in sessions {
        let tabs: Vec<Tab> = super::read(config, session)?
            .into_iter()
            .filter(|t| keep(t) && !taken.contains(&t.id))
            .collect();
        taken.extend(tabs.iter().map(|t| t.id));
        if !tabs.is_empty() {
            out.push((session.to_owned(), tabs));
        }
    }
    Ok(out)
}

/// The tabs of these numbers on the bars of this tmux, each once (`each_once`). A server that is not `server` (it started again: other tabs
/// under the same numbers), or none of them left, is refused.
fn windows_tabs(
    config: &Config,
    ids: &[u32],
    server: i64,
    first: Option<&str>,
) -> Result<Vec<(String, Vec<Tab>)>, Error> {
    let listed = tmux(
        config,
        &[
            "display-message",
            "-p",
            "#{pid}",
            ";",
            "list-sessions",
            "-f",
            "#{!:#{@dnl_agent}}",
            "-F",
            "#{session_id}",
        ],
    )?;
    let mut lines = listed.lines();
    if lines.next().and_then(|p| p.trim().parse::<i64>().ok()) != Some(server) {
        return Err(Error::new(
            Code::PaneGone,
            "the tmux server started again since those tabs were read: nothing was done",
        ));
    }
    let out = each_once(config, lines, first, |t| ids.contains(&t.id))?;
    if out.is_empty() {
        return Err(Error::new(
            Code::PaneGone,
            "none of those tabs is here any more",
        ));
    }
    Ok(out)
}

/// The caller's client: run from one, as the menus are (DANEEL_CLIENT, or the client of the pane it runs in).
fn caller(config: &Config) -> Option<String> {
    crate::own::whose(config)
}

/// The session a client looks at.
fn session_of(config: &Config, client: &str) -> Result<String, Error> {
    let got = tmux(
        config,
        &["display-message", "-p", "-c", client, "#{session_id}"],
    )?;
    let s = got.trim();
    if s.starts_with('$') {
        Ok(s.to_owned())
    } else {
        Err(Error::new(Code::PaneGone, "that client is gone"))
    }
}

/// The client of `session` that was active last; none: nobody is there to answer.
fn latest(config: &Config, session: &str) -> Result<Option<String>, Error> {
    let listed = tmux(
        config,
        &[
            "list-clients",
            "-t",
            session,
            "-F",
            "#{client_activity} #{client_name}",
        ],
    )?;
    Ok(listed
        .lines()
        .filter_map(|l| {
            let (at, name) = l.split_once(' ')?;
            Some((at.parse::<u64>().ok()?, name))
        })
        .max_by_key(|c| c.0)
        .map(|c| c.1.to_owned()))
}

/// Whether the tabs' states are known: Daneel's tmux bar writes them (bar.nix, `@daneel_tab_state`); without it every tab says none.
pub fn states_known(config: &Config) -> bool {
    tmux(config, &["show-options", "-gqv", "@daneel_tab_state"]).is_ok_and(|v| !v.trim().is_empty())
}

/// What a result says of a tab: its machine first, then its session, number and name. The JSON's window id is a number, as `ls --json`'s.
fn tab_json(t: &Tab, session: &str, here: &str) -> (String, Vec<(String, Value)>) {
    let machine = if t.machine.is_empty() {
        here
    } else {
        &t.machine
    };
    let shown = format!("{machine} {session}:{} {}", t.index, t.name);
    let o = vec![
        ("machine".to_owned(), Value::from(machine)),
        ("session".to_owned(), Value::from(session)),
        ("window_id".to_owned(), Value::Int(i64::from(t.id))),
        ("index".to_owned(), Value::Int(i64::from(t.index))),
        ("name".to_owned(), Value::from(t.name.as_str())),
    ];
    (shown, o)
}

/// The door. `program`: this program, which the question's items run.
pub fn run(
    config: &Config,
    runtime: Option<&std::path::Path>,
    act: Act,
    over: Over<'_>,
    program: &str,
) -> Result<Done, Error> {
    let caller = caller(config);
    let own = || caller.as_deref().and_then(|c| session_of(config, c).ok());
    let sessions: Vec<(String, Vec<Tab>)> = match over {
        Over::Group(name) => group_tabs(config, name, own().as_deref())?,
        Over::Windows(ids, server) => windows_tabs(config, ids, server, own().as_deref())?,
        Over::Chosen => {
            let client = caller.as_deref().ok_or_else(|| {
                Error::new(
                    Code::Usage,
                    "--select is the selection of the client it runs in: run it from tmux",
                )
            })?;
            let session = session_of(config, client)?;
            let chosen: Vec<u32> = crate::select::chosen(client, &session)?
                .iter()
                .filter_map(|w| super::number(w))
                .collect();
            let tabs: Vec<Tab> = super::read(config, &session)?
                .into_iter()
                .filter(|t| chosen.contains(&t.id))
                .collect();
            if tabs.is_empty() {
                return Err(Error::new(
                    Code::Usage,
                    "nothing is chosen on this client's bar",
                ));
            }
            vec![(session, tabs)]
        }
    };
    let here = config
        .self_name
        .clone()
        .unwrap_or_else(daneel_sys::hostname);
    let head = vec![
        ("verb".to_owned(), Value::from(act.word())),
        (
            "group".to_owned(),
            match over {
                Over::Group(n) => Value::from(n),
                Over::Chosen | Over::Windows(..) => Value::Null,
            },
        ),
    ];
    match act {
        Act::Close | Act::Restart => ask(
            config,
            act,
            over,
            &sessions,
            caller.as_deref(),
            program,
            head,
        ),
        Act::Seen | Act::Snooze | Act::Export(_) => {
            each(config, runtime, act, &sessions, &here, head)
        }
        Act::Side => side(config, over, &sessions, caller.as_deref(), &here, head),
    }
}

/// Side: this machine's own tabs of one session that no other session holds, joined into the first; the others said as left, and the tabs
/// that a list stopped on its way did not join as missed.
fn side(
    config: &Config,
    over: Over<'_>,
    sessions: &[(String, Vec<Tab>)],
    caller: Option<&str>,
    here: &str,
    mut head: Vec<(String, Value)>,
) -> Result<Done, Error> {
    use super::side::MOST;
    let [(session, tabs)] = sessions else {
        return Err(Error::new(
            Code::PaneGone,
            format!(
                "side by side joins one session's tabs: these are in {} sessions, and nothing was joined",
                sessions.len()
            ),
        ));
    };
    let linked: Vec<u32> = tabs
        .iter()
        .filter(|t| t.machine.is_empty() && t.linked)
        .map(|t| t.id)
        .collect();
    let held = if linked.is_empty() {
        Vec::new()
    } else {
        super::side::held_elsewhere(config, session, &linked)?
    };
    let mut own: Vec<&Tab> = Vec::with_capacity(tabs.len());
    let mut left: Vec<(&Tab, String)> = Vec::new();
    for t in tabs {
        if !t.machine.is_empty() {
            left.push((t, "a view of another machine is not joined".to_owned()));
        } else if t.linked {
            let why = match held.iter().find(|h| h.0 == t.id) {
                Some((_, other)) => format!("in session {other} too: it would close there"),
                None => "in another session too: it would close there".to_owned(),
            };
            left.push((t, why));
        } else {
            own.push(t);
        }
    }
    if own.len() < 2 {
        return Err(Error::new(
            Code::PaneGone,
            format!(
                "side by side takes 2 to {MOST} tabs of this machine that no other session holds, and {} of these are (a view of another machine, or a tab another session holds, is not joined): nothing was joined",
                own.len()
            ),
        ));
    }
    let ids: Vec<u32> = own.iter().map(|t| t.id).collect();
    let show = matches!(over, Over::Chosen);
    // the caller's selection, read before the windows go: it ends where it held one of them, as the menu's does (with --select it holds them
    // all); after a refusal only where one of them is gone since
    let chosen = match (over, caller) {
        (Over::Group(_) | Over::Chosen, Some(client)) => {
            crate::select::chosen(client, session).unwrap_or_default()
        }
        _ => Vec::new(),
    };
    let joined = super::side::join(config, session, &ids, show);
    if let Some(client) = caller {
        super::end_selection(client, session, &ids, &chosen, joined.is_ok())?;
    }
    let joined = joined?;
    let mut text = String::new();
    let mut done = Vec::with_capacity(own.len());
    let mut into = Value::Null;
    let mut missed = Vec::with_capacity(joined.missed.len());
    for t in &own {
        let (shown, mut o) = tab_json(t, session, here);
        if t.id == joined.window {
            let _ = writeln!(
                text,
                "{shown}  holds {} tabs side by side, {} panes, tiled",
                joined.tabs, joined.panes
            );
            into = Value::Object(o.clone());
        } else if let Some((_, _, why)) = joined.missed.iter().find(|m| m.0 == t.id) {
            let _ = writeln!(text, "{shown}  not joined: {}", why.said());
            o.push(("why".to_owned(), Value::from(why.said())));
            missed.push(Value::Object(o));
            continue;
        } else {
            let _ = writeln!(text, "{shown}  joined");
        }
        done.push(Value::Object(o));
    }
    if let Some(views) = joined.views_said() {
        let _ = writeln!(text, "{views}");
    }
    let views_end: Vec<Value> = joined
        .views_end
        .iter()
        .map(|(_, name)| Value::from(name.as_str()))
        .collect();
    let mut out = Vec::with_capacity(left.len());
    for (t, why) in &left {
        let (shown, mut o) = tab_json(t, session, here);
        let _ = writeln!(text, "{shown}  left: {why}");
        o.push(("why".to_owned(), Value::from(why.as_str())));
        out.push(Value::Object(o));
    }
    head.extend([
        ("into".to_owned(), into),
        ("panes".to_owned(), Value::Int(joined.panes as i64)),
        ("joined".to_owned(), Value::Array(done)),
        ("missed".to_owned(), Value::Array(missed)),
        ("views_end".to_owned(), Value::Array(views_end)),
        ("left".to_owned(), Value::Array(out)),
    ]);
    Ok(Done {
        text,
        data: Value::Object(head),
    })
}

/// Close and restart: the question on a client of each session, which a person answers there.
fn ask(
    config: &Config,
    act: Act,
    over: Over<'_>,
    sessions: &[(String, Vec<Tab>)],
    caller: Option<&str>,
    program: &str,
    mut head: Vec<(String, Value)>,
) -> Result<Done, Error> {
    let what = act.word();
    // the panel's tabs are asked about on its own client, which holds one question at a time
    if matches!(over, Over::Windows(..)) && sessions.len() > 1 {
        return Err(Error::new(
            Code::Usage,
            format!(
                "{what} asks on one client about one session's tabs: these are in {} sessions, and nothing was asked",
                sessions.len()
            ),
        ));
    }
    // every session has somebody to ask before any question opens: a refusal leaves no question behind
    let mut on = Vec::with_capacity(sessions.len());
    for (session, _) in sessions {
        let client = match over {
            // the selection is that client's, on its own bar; the panel's tabs are asked about where the panel was
            Over::Chosen | Over::Windows(..) => caller.map(str::to_owned),
            Over::Group(_) => latest(config, session)?,
        };
        let Some(client) = client else {
            return Err(Error::new(
                Code::NoTerminal,
                format!(
                    "no tmux client is on session {session} to ask on: {what} waits for a person's yes there, and nothing was done"
                ),
            ));
        };
        on.push((session, client));
    }
    let mut text = String::new();
    let mut asked = Vec::with_capacity(on.len());
    let ids = match over {
        Over::Windows(ids, _) => ids
            .iter()
            .map(|w| format!("@{w}"))
            .collect::<Vec<_>>()
            .join(","),
        _ => String::new(),
    };
    for (session, client) in on {
        let of = match over {
            Over::Group(name) => super::close::Of::Named(name),
            Over::Chosen => super::close::Of::Chosen,
            Over::Windows(..) => super::close::Of::Ids(&ids),
        };
        let opened = super::close::open_door(config, &client, what, session, of, program);
        let n = match opened {
            Ok(Some(n)) => n,
            Ok(None) => continue,
            // the questions already open stay, and are said: each is a question of its own
            Err(e) if !asked.is_empty() => {
                return Err(Error::new(
                    e.code,
                    format!(
                        "{}; asked already: {}",
                        e.message,
                        text.trim_end().replace('\n', "; ")
                    ),
                ));
            }
            Err(e) => return Err(e),
        };
        let _ = writeln!(
            text,
            "asked on {client}: {what} {n} tabs of session {session}? Nothing is done without a yes there."
        );
        asked.push(Value::object([
            ("session", Value::from(session.as_str())),
            ("client", Value::from(client.as_str())),
            ("tabs", Value::Int(n as i64)),
        ]));
    }
    if asked.is_empty() {
        let _ = writeln!(text, "nothing to ask: no tab there to {what}");
    }
    head.push(("asked".to_owned(), Value::Array(asked)));
    Ok(Done {
        text,
        data: Value::Object(head),
    })
}

/// A tab and the session it is in.
type Placed<'a> = (&'a str, &'a Tab);

/// Seen, snooze and export: each tab that the item holds for, what came of it; the others said as left.
fn each(
    config: &Config,
    runtime: Option<&std::path::Path>,
    act: Act,
    sessions: &[(String, Vec<Tab>)],
    here: &str,
    mut head: Vec<(String, Value)>,
) -> Result<Done, Error> {
    let verb = match act {
        Act::Seen => Verb::Seen,
        Act::Snooze => Verb::Snooze,
        _ => Verb::Export,
    };
    let known = verb == Verb::Export || states_known(config);
    let tabs: Vec<Placed> = sessions
        .iter()
        .flat_map(|(s, tabs)| tabs.iter().map(move |t| (s.as_str(), t)))
        .collect();
    let (acted, left): (Vec<Placed>, Vec<Placed>) = tabs.iter().partition(|(_, t)| holds(verb, t));
    let ids: Vec<String> = acted.iter().map(|(_, t)| format!("@{}", t.id)).collect();
    let windows: Vec<&str> = ids.iter().map(String::as_str).collect();
    let got = match act {
        Act::Seen => super::seen_each(config, &windows),
        Act::Snooze => {
            let runtime = runtime
                .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
            super::snooze_each(config, runtime, &windows)
        }
        Act::Export(format) => super::export_each(config, &windows, format),
        Act::Close | Act::Restart | Act::Side => unreachable!("not each"),
    };
    let why_left = match (verb, known) {
        (_, false) => "its state is not known: Daneel's tmux bar is not loaded",
        (Verb::Seen, true) => "nothing done to mark seen",
        (Verb::Snooze, true) => "it does not ask",
        (Verb::Export, true) => "",
    };
    let mut text = String::new();
    let mut out = Vec::with_capacity(tabs.len());
    let (mut done, mut not) = (0usize, 0usize);
    for ((session, t), r) in acted.iter().zip(&got) {
        let (shown, mut o) = tab_json(t, session, here);
        match r {
            Ok(said) => {
                done += 1;
                o.push(("done".to_owned(), Value::Bool(true)));
                if matches!(act, Act::Export(_)) {
                    o.push(("path".to_owned(), Value::from(said.as_str())));
                    let _ = writeln!(text, "{shown}  exported · {said}");
                } else {
                    let _ = writeln!(text, "{shown}  {}", act.word());
                }
            }
            Err(e) => {
                not += 1;
                o.push(("done".to_owned(), Value::Bool(false)));
                o.push(("why".to_owned(), Value::from(e.message.as_str())));
                let _ = writeln!(text, "{shown}  not: {}", e.message);
            }
        }
        out.push(Value::Object(o));
    }
    for (session, t) in &left {
        let (shown, mut o) = tab_json(t, session, here);
        o.push(("done".to_owned(), Value::Bool(false)));
        o.push(("left".to_owned(), Value::Bool(true)));
        o.push(("why".to_owned(), Value::from(why_left)));
        let _ = writeln!(text, "{shown}  left: {why_left}");
        out.push(Value::Object(o));
    }
    if done == 0 && not > 0 {
        let first = got.iter().find_map(|r| r.as_ref().err()).cloned();
        return Err(first.unwrap_or_else(|| Error::new(Code::Unknown, "nothing was done")));
    }
    head.extend([
        ("states_known".to_owned(), Value::Bool(known)),
        ("done".to_owned(), Value::Int(done as i64)),
        ("not".to_owned(), Value::Int(not as i64)),
        ("left".to_owned(), Value::Int(left.len() as i64)),
        ("tabs".to_owned(), Value::Array(out)),
    ]);
    Ok(Done {
        text,
        data: Value::Object(head),
    })
}
