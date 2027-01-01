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
//!
//! Other machines: by a group's name the door also takes the group's sessions on every other machine as this machine's service lists them
//! (`far_keys`: one a tab, by the pane the item holds for), and with `--select` the chosen remote pills; each is listed with its machine. Seen reaches
//! them as the bar's Mark seen does (their agents' `seen`, over the person's own login), Snooze as the bar's Snooze (this machine's service
//! keeps the list); close lists them in its one question, with their machines, in the first question only and only where the command runs in
//! a person's place (the service's `place`: from an agent's pane they are left out and said), and closes them there at the yes (far_close.rs);
//! with none of this machine's the question opens on the caller's client; restart, export and side leave them and say so (only that machine's
//! own bar ends or moves its processes). Without
//! the service's listing nothing of theirs is known: this machine's part is done all the same, and the answer says the others were not
//! checked (`far_checked`), as nothing is split by it (a rename, which would split the group, refuses then: far.rs `everywhere`).

use super::far::tab_of;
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

/// Other machines' sessions of what the door acts on (bar_menu `far_of`, with their states as the service has them). `checked`: false where
/// other machines are configured and the service gave no listing. `quiet`: the machines whose listing the service no longer believes
/// (`HostPanes::counts`, as the bar's Mark seen skips them): their sessions are said and not asked.
struct Elsewhere {
    far: Vec<super::Far>,
    checked: bool,
    quiet: Vec<String>,
}

const NONE_ELSEWHERE: Elsewhere = Elsewhere {
    far: Vec::new(),
    checked: true,
    quiet: Vec::new(),
};

/// Why an unchecked one is left, or the door says it checked none.
const UNCHECKED: &str = "no listing from the service: other machines were not checked";
/// Set's and clear's without the listing: each machine is asked, and a session there that was in no group is said done by clear.
const UNASKED_GROUPS: &str =
    "no listing from the service: other machines were asked without knowing their groups";

/// Whether `act` holds for that pane of another machine, as the service lists it: Mark seen a done one, Snooze one that asks and is not
/// snoozed (the bar's rules for a remote pill).
fn holds_far(act: Act, p: &crate::panel::PaneRow) -> bool {
    use daneel_core::state::AgentState as S;
    match act {
        Act::Seen => matches!(p.state, Some(S::Done)),
        Act::Snooze => matches!(p.state, Some(S::Blocked(_))) && p.snoozed == 0,
        _ => false,
    }
}

/// The machine, server and tab there of a key, as `hosts` lists it.
fn tab_at<'h>(hosts: &'h [crate::panel::HostPanes], key: &str) -> Option<(&'h str, i64, i64, i64)> {
    let (host, server, pane) = crate::remote::key_parts(key)?;
    let h = hosts.iter().find(|h| h.name == host)?;
    let s = h.server?;
    if format!("{}-{}", s.pid, s.start_time) != server {
        return None;
    }
    let p = h.panes.iter().find(|p| p.pane_id == i64::from(pane))?;
    Some((h.name.as_str(), s.pid, s.start_time, tab_of(p)))
}

/// The keys (`HOST/SERVER/PANE`) the door takes on other machines, one a tab: by a group's name each tab of the group on an enabled other
/// machine with a server, as `hosts` lists them, by the pane that `act` holds for, else its first listed (a tab says the state that needs
/// you most of all its panes: its first pane alone missed an agent in a second one, audit); with a selection, its chosen keys. A tab that a
/// view tab here shows (`views`: the panes they target, as tab_pane gives them) is left out whichever of its panes the view targets: the
/// view's own tab acts for it, once.
fn far_keys(
    config: &Config,
    hosts: Option<&[crate::panel::HostPanes]>,
    act: Act,
    group: Option<&str>,
    chosen: &[String],
    views: &[String],
) -> Vec<String> {
    let Some(hosts) = hosts else {
        // nothing is known there: a selection's keys are said as unchecked, a group's are none
        return match group {
            Some(_) => Vec::new(),
            None => chosen
                .iter()
                .filter(|k| !views.contains(k))
                .cloned()
                .collect(),
        };
    };
    let viewed: Vec<(&str, i64, i64, i64)> =
        views.iter().filter_map(|k| tab_at(hosts, k)).collect();
    let Some(name) = group else {
        return chosen
            .iter()
            .filter(|k| !views.contains(k) && tab_at(hosts, k).is_none_or(|t| !viewed.contains(&t)))
            .cloned()
            .collect();
    };
    let mut keys = Vec::new();
    for h in hosts {
        let Some(s) = h.server else { continue };
        if !config.enabled_hosts().any(|c| c.name == h.name && !c.local) {
            continue;
        }
        let mut taken: Vec<i64> = Vec::new();
        for p in h.panes.iter().filter(|p| p.group.as_deref() == Some(name)) {
            let tab = tab_of(p);
            if taken.contains(&tab) || viewed.contains(&(h.name.as_str(), s.pid, s.start_time, tab))
            {
                continue;
            }
            taken.push(tab);
            let pick = h
                .panes
                .iter()
                .find(|q| tab_of(q) == tab && holds_far(act, q))
                .unwrap_or(p);
            let Ok(pane) = u32::try_from(pick.pane_id) else {
                continue;
            };
            keys.push(format!("{}/{}-{}/{pane}", h.name, s.pid, s.start_time));
        }
    }
    keys
}

/// Other machines' sessions of a group's name or a selection's keys, for `act`. This server's view tabs are read only where another
/// machine is configured and something is asked there: for a group every one of them, for a selection the chosen tabs (`tabs`) alone.
fn elsewhere(
    config: &Config,
    runtime: Option<&std::path::Path>,
    act: Act,
    group: Option<&str>,
    chosen: &[String],
    tabs: &[u32],
) -> Elsewhere {
    if !config.enabled_hosts().any(|h| !h.local) || (group.is_none() && chosen.is_empty()) {
        return NONE_ELSEWHERE;
    }
    let views = viewed(config, group.is_none().then_some(tabs));
    let hosts = super::far_hosts(config, runtime);
    let keys = far_keys(config, hosts.as_deref(), act, group, chosen, &views);
    let quiet = hosts
        .iter()
        .flatten()
        .filter(|h| !h.counts())
        .map(|h| h.name.clone())
        .collect();
    Elsewhere {
        far: super::far_of(config, &keys, hosts.as_deref()),
        checked: hosts.is_some(),
        quiet,
    }
}

/// The panes that this server's view tabs show, as keys. By a group's name every one of them (`only` none): a session a view tab here
/// shows stands here under that tab's group (one name on one screen), so a door by another group's name leaves it, and one of the same
/// group acts on it by the view's own tab. For a selection only the chosen tabs' (`only`, window numbers): a chosen pill that a view tab in
/// another session shows is still its machine's to act on, as no chosen tab acts on it (re-audit M3: the door said nothing is chosen).
/// Only where the tab's active pane is its view, as own.rs `seen_tab` takes the target (a tab whose view has ended beside a pane of here
/// keeps the options, acts here, and hid the tab there: audit). One call (`list-windows -a` reads each window's active pane).
fn viewed(config: &Config, only: Option<&[u32]>) -> Vec<String> {
    let fmt = format!(
        "#{{window_id}}\t#{{?{},#{{@daneel_target}},}}",
        crate::own::VIEW_PANE
    );
    local_tmux(config, &["list-windows", "-a", "-F", &fmt], DEADLINE)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(id, _)| only.is_none_or(|o| super::number(id).is_some_and(|n| o.contains(&n))))
        .map(|(_, k)| k)
        .filter(|k| crate::remote::key_parts(k).is_some())
        .map(str::to_owned)
        .collect()
}

/// What a result says of another machine's session: its machine as shown, then `SESSION:WINDOW NAME` there.
fn far_json(f: &super::Far) -> (String, Vec<(String, Value)>) {
    let machine = crate::remote::key_parts(&f.key).map_or("", |k| k.0);
    let shown = if f.named.is_empty() {
        f.label.clone()
    } else {
        format!("{} {}", f.label, f.named)
    };
    let o = vec![
        ("machine".to_owned(), Value::from(machine)),
        ("label".to_owned(), Value::from(f.label.as_str())),
        ("key".to_owned(), Value::from(f.key.as_str())),
        ("named".to_owned(), Value::from(f.named.as_str())),
    ];
    (shown, o)
}

/// Other machines' sessions left by close, restart, export and side, each said: the lines of the text and the JSON's.
fn far_left(act: Act, e: &Elsewhere, text: &mut String) -> Vec<Value> {
    let why = match act {
        Act::Close => "another machine's session: not closed from here",
        Act::Restart => "another machine's session: not restarted from here",
        Act::Export(_) => "another machine's session: not exported from here",
        Act::Side => "another machine's session: not joined",
        Act::Seen | Act::Snooze => unreachable!("they reach it"),
    };
    let mut out = Vec::with_capacity(e.far.len());
    for f in &e.far {
        let (shown, mut o) = far_json(f);
        let _ = writeln!(text, "{shown}  left: {why}");
        o.push(("done".to_owned(), Value::Bool(false)));
        o.push(("left".to_owned(), Value::Bool(true)));
        o.push(("why".to_owned(), Value::from(why)));
        out.push(Value::Object(o));
    }
    if !e.checked {
        let _ = writeln!(text, "{UNCHECKED}");
    }
    out
}

fn tmux(config: &Config, args: &[&str]) -> Result<String, Error> {
    local_tmux(config, args, DEADLINE)
        .ok_or_else(|| Error::new(Code::TmuxDown, "tmux did not answer"))
}

/// The tabs of the group on the bars of this tmux, each session's as its bar has them (a view's own session is no bar); none: an empty list.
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
    each_once(config, listed.lines(), first, |t| {
        t.group.as_deref() == Some(name)
    })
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
    let (sessions, far): (Vec<(String, Vec<Tab>)>, Elsewhere) = match over {
        Over::Group(name) => {
            let sessions = group_tabs(config, name, own().as_deref())?;
            let far = elsewhere(config, runtime, act, Some(name), &[], &[]);
            if sessions.is_empty() && far.far.is_empty() {
                let unchecked = if far.checked {
                    String::new()
                } else {
                    format!("; {UNCHECKED}")
                };
                return Err(Error::new(
                    Code::Usage,
                    format!("no tab is in a group {name:?} here{unchecked}"),
                ));
            }
            (sessions, far)
        }
        Over::Windows(ids, server) => (
            windows_tabs(config, ids, server, own().as_deref())?,
            NONE_ELSEWHERE,
        ),
        Over::Chosen => {
            let client = caller.as_deref().ok_or_else(|| {
                Error::new(
                    Code::Usage,
                    "--select is the selection of the client it runs in: run it from tmux",
                )
            })?;
            let session = session_of(config, client)?;
            let (picked, keys) = crate::select::chosen_both(client, &session)?;
            let chosen: Vec<u32> = picked.iter().filter_map(|w| super::number(w)).collect();
            let tabs: Vec<Tab> = super::read(config, &session)?
                .into_iter()
                .filter(|t| chosen.contains(&t.id))
                .collect();
            let sessions = if tabs.is_empty() {
                Vec::new()
            } else {
                vec![(session, tabs)]
            };
            let far = elsewhere(config, runtime, act, None, &keys, &chosen);
            if sessions.is_empty() && far.far.is_empty() {
                return Err(Error::new(
                    Code::Usage,
                    "nothing is chosen on this client's bar",
                ));
            }
            (sessions, far)
        }
    };
    let here = config
        .self_name
        .clone()
        .unwrap_or_else(daneel_sys::hostname);
    let mut head = vec![
        ("verb".to_owned(), Value::from(act.word())),
        (
            "group".to_owned(),
            match over {
                Over::Group(n) => Value::from(n),
                Over::Chosen | Over::Windows(..) => Value::Null,
            },
        ),
    ];
    head.push(("far_checked".to_owned(), Value::Bool(far.checked)));
    // Close reaches other machines' tabs in its one question; with none of this machine's it opens on the caller's client
    let mut sessions = sessions;
    if sessions.is_empty()
        && act == Act::Close
        && !far.far.is_empty()
        && let Some(s) = caller.as_deref().and_then(|c| session_of(config, c).ok())
    {
        sessions.push((s, Vec::new()));
    }
    if sessions.is_empty() && !matches!(act, Act::Seen | Act::Snooze) {
        let mut said = String::new();
        far_left(act, &far, &mut said);
        return Err(Error::new(
            Code::Usage,
            format!(
                "{} does not reach another machine's sessions from here, and none of these is this machine's: nothing was done ({})",
                act.word(),
                said.trim_end().replace('\n', "; ")
            ),
        ));
    }
    let mut done = match act {
        Act::Close | Act::Restart => ask(
            config,
            runtime,
            act,
            over,
            &sessions,
            caller.as_deref(),
            program,
            head,
        )?,
        Act::Seen | Act::Snooze => {
            return each(config, runtime, act, &sessions, &far, &here, head);
        }
        Act::Export(_) => each(
            config,
            runtime,
            act,
            &sessions,
            &NONE_ELSEWHERE,
            &here,
            head,
        )?,
        Act::Side => side(config, over, &sessions, caller.as_deref(), &here, head)?,
    };
    // Close's question lists them, or says why it leaves them out
    if act != Act::Close && (!far.far.is_empty() || !far.checked) {
        let elsewhere = far_left(act, &far, &mut done.text);
        if let Value::Object(o) = &mut done.data {
            o.push(("elsewhere".to_owned(), Value::Array(elsewhere)));
        }
    }
    Ok(done)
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

/// Close and restart: the question on a client of each session, which a person answers there. Other machines' tabs (Close) are in
/// the first question only, and only where the command runs in a person's place (the service's `place`): from an agent's pane they are
/// left out and the question says so.
#[allow(
    clippy::too_many_arguments,
    reason = "the door's parts, each given once"
)]
fn ask(
    config: &Config,
    runtime: Option<&std::path::Path>,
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
    for (session, tabs) in sessions {
        let client = match over {
            // the selection is that client's, on its own bar; the panel's tabs are asked about where the panel was
            Over::Chosen | Over::Windows(..) => caller.map(str::to_owned),
            // only other machines' tabs: the caller's client
            Over::Group(_) if tabs.is_empty() => caller.map(str::to_owned),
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
    let mut opened_on: Vec<String> = Vec::with_capacity(on.len());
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
        let first =
            asked.is_empty() && act == Act::Close && config.enabled_hosts().any(|h| !h.local);
        let (person, not) = if first {
            match crate::far_close::person(config, runtime, crate::far_close::caller()?) {
                Ok(p) => (p, crate::far_close::NOT_PERSON),
                Err(not) => (false, not),
            }
        } else {
            (false, crate::far_close::NOT_PERSON)
        };
        let far = super::close::Far {
            runtime: if first { runtime } else { None },
            person,
            not,
        };
        let opened = super::close::open_door(config, &client, what, session, of, program, far);
        let n = match opened {
            Ok(Some(n)) => n,
            Ok(None) => continue,
            // the questions already open are closed again, as the header says no question is left open by a refusal (hunt: one stayed, and
            // a yes there acted): `display-popup -C` closes the client's popup, which is that question, opened a moment ago (line.rs
            // popup_replacing, measured on 3.8a)
            Err(e) if !asked.is_empty() => {
                for client in &opened_on {
                    super::close::close_door(config, client);
                }
                return Err(Error::new(
                    e.code,
                    format!(
                        "{}; asked already, and closed again: {}",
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
        opened_on.push(client.clone());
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

/// Seen, snooze and export: each tab that the item holds for, what came of it; the others said as left. Then other machines' sessions (seen
/// and snooze only), by the bar's rules: Mark seen a done one, never a streamed machine's (its agent keeps nothing); Snooze one that asks and
/// is not snoozed already.
fn each(
    config: &Config,
    runtime: Option<&std::path::Path>,
    act: Act,
    sessions: &[(String, Vec<Tab>)],
    far: &Elsewhere,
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
    let mut far_left = 0usize;
    let mut far_first: Option<Error> = None;
    if !far.far.is_empty() {
        let streamed = |f: &super::Far| f.out == Some(crate::far_group::STREAMED);
        let why_not = |f: &super::Far| -> Option<String> {
            if !far.checked {
                return Some(UNCHECKED.to_owned());
            }
            let host = crate::remote::key_parts(&f.key).map_or("", |k| k.0);
            if far.quiet.iter().any(|q| q == host) {
                return Some("its machine does not answer now: not asked".to_owned());
            }
            match act {
                Act::Seen if streamed(f) => Some(super::far::why_text(
                    &f.label,
                    &super::far::Why::Was(crate::far_group::Outcome::Refused(
                        crate::far_group::STREAMED,
                    )),
                )),
                // the service's state, known whether or not this machine's bar is loaded
                Act::Seen if f.state != "done" => Some("nothing done to mark seen".to_owned()),
                Act::Snooze if f.state != "ask" => Some("it does not ask".to_owned()),
                Act::Snooze if f.snoozed => Some("snoozed already".to_owned()),
                _ => None,
            }
        };
        let (acted, left): (Vec<&super::Far>, Vec<&super::Far>) =
            far.far.iter().partition(|f| why_not(f).is_none());
        let keys: Vec<&str> = acted.iter().map(|f| f.key.as_str()).collect();
        // each failure keeps a code of its kind, which the exit says where nothing else was done
        let got: Vec<Result<(), Error>> = match act {
            Act::Seen => super::far::seen(config, &keys)
                .into_iter()
                .map(|o| {
                    o.got.map_err(|w| {
                        use crate::far_group::Outcome as O;
                        let code = match &w {
                            super::far::Why::Was(O::Gone) => Code::PaneGone,
                            super::far::Why::Was(O::NotReached) => Code::HostUnreachable,
                            super::far::Why::Was(O::Unknown) => Code::HostTimeout,
                            _ => Code::Unknown,
                        };
                        Error::new(code, super::far::why_text(&o.label, &w))
                    })
                })
                .collect(),
            Act::Snooze => {
                let runtime = runtime
                    .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
                super::snooze_each(config, runtime, &keys)
                    .into_iter()
                    .map(|r| r.map(drop))
                    .collect()
            }
            _ => unreachable!("only seen and snooze reach another machine"),
        };
        for (f, r) in acted.iter().zip(&got) {
            let (shown, mut o) = far_json(f);
            match r {
                Ok(()) => {
                    done += 1;
                    o.push(("done".to_owned(), Value::Bool(true)));
                    let _ = writeln!(text, "{shown}  {}", act.word());
                }
                Err(e) => {
                    not += 1;
                    far_first.get_or_insert_with(|| e.clone());
                    o.push(("done".to_owned(), Value::Bool(false)));
                    o.push(("why".to_owned(), Value::from(e.message.as_str())));
                    let _ = writeln!(text, "{shown}  not: {}", e.message);
                }
            }
            out.push(Value::Object(o));
        }
        for f in &left {
            let why = why_not(f).unwrap_or_default();
            let (shown, mut o) = far_json(f);
            o.push(("done".to_owned(), Value::Bool(false)));
            o.push(("left".to_owned(), Value::Bool(true)));
            o.push(("why".to_owned(), Value::from(why.as_str())));
            let _ = writeln!(text, "{shown}  left: {why}");
            out.push(Value::Object(o));
        }
        far_left = left.len();
    }
    if !far.checked {
        let _ = writeln!(text, "{UNCHECKED}");
    }
    if done == 0 && not > 0 {
        let first = got
            .iter()
            .find_map(|r| r.as_ref().err())
            .cloned()
            .or(far_first);
        return Err(first.unwrap_or_else(|| Error::new(Code::Unknown, "nothing was done")));
    }
    head.extend([
        ("states_known".to_owned(), Value::Bool(known)),
        ("done".to_owned(), Value::Int(done as i64)),
        ("not".to_owned(), Value::Int(not as i64)),
        (
            "left".to_owned(),
            Value::Int((left.len() + far_left) as i64),
        ),
        ("tabs".to_owned(), Value::Array(out)),
    ]);
    Ok(Done {
        text,
        data: Value::Object(head),
    })
}

/// `group set NAME --select` and `group clear --select`: the caller's client's selection into the group `to`, or out of its group, by the
/// code of the selection menu's Put in group and Take out (bar_menu `put`, `out`): this machine's tabs here, the chosen remote pills on
/// their machines through far_group (one call per machine, side by side, each within its 5 s), each listed with its machine. What the menu
/// counts out is left and said (a streamed machine, an older agent; for clear a tab in no group). Without the service's listing a remote
/// pill's group there is not known: clear asks its machine all the same, which leaves a tab in no group as it was. The selection stays.
pub fn regroup(
    config: &Config,
    runtime: Option<&std::path::Path>,
    to: Option<&str>,
) -> Result<Done, Error> {
    if let Some(name) = to {
        crate::group::checked(name)?;
    }
    let client = caller(config).ok_or_else(|| {
        Error::new(
            Code::Usage,
            "--select is the selection of the client it runs in: run it from tmux",
        )
    })?;
    let session = session_of(config, &client)?;
    let (picked, keys) = crate::select::chosen_both(&client, &session)?;
    let chosen: Vec<u32> = picked.iter().filter_map(|w| super::number(w)).collect();
    let tabs: Vec<Tab> = super::read(config, &session)?
        .into_iter()
        .filter(|t| chosen.contains(&t.id))
        .collect();
    let hosts = if keys.is_empty() {
        None
    } else {
        super::far_hosts(config, runtime)
    };
    let checked = keys.is_empty() || hosts.is_some();
    // far_of drops a key the listing no longer has: one whose session ended is no choice, as the door's other verbs count it
    let far = super::far_of(config, &keys, hosts.as_deref());
    if tabs.is_empty() && far.is_empty() {
        return Err(Error::new(
            Code::Usage,
            "nothing is chosen on this client's bar",
        ));
    }
    let here = config
        .self_name
        .clone()
        .unwrap_or_else(daneel_sys::hostname);
    let word = match to {
        Some(name) => format!("into {name}"),
        None => "out of its group".to_owned(),
    };
    const NO_GROUP: &str = "it is in no group";
    let (acted, left): (Vec<&Tab>, Vec<&Tab>) =
        tabs.iter().partition(|t| to.is_some() || t.group.is_some());
    let windows: Vec<String> = acted
        .iter()
        .map(|t| format!("{session}:@{}", t.id))
        .collect();
    let windows: Vec<&str> = windows.iter().map(String::as_str).collect();
    let mine = match (windows.is_empty(), to) {
        (true, _) => Ok(()),
        (false, Some(name)) => crate::group::set(config, name, &windows),
        (false, None) => crate::group::clear(config, &windows),
    };
    let far_why = |f: &super::Far| -> Option<String> {
        if let Some(id) = f.out {
            return Some(super::far::why_text(
                &f.label,
                &super::far::Why::Was(crate::far_group::Outcome::Refused(id)),
            ));
        }
        (to.is_none() && hosts.is_some() && f.group.is_none()).then(|| NO_GROUP.to_owned())
    };
    let (far_do, far_left): (Vec<&super::Far>, Vec<&super::Far>) =
        far.iter().partition(|f| far_why(f).is_none());
    let far_keys: Vec<&str> = far_do.iter().map(|f| f.key.as_str()).collect();
    let op = if to.is_some() {
        crate::far_group::Op::Set
    } else {
        crate::far_group::Op::Clear
    };
    let far_got = if far_keys.is_empty() {
        Vec::new()
    } else {
        super::far::group(config, hosts.as_deref(), op, &far_keys, to)
    };
    let mut text = String::new();
    let mut out = Vec::with_capacity(tabs.len() + far.len());
    let (mut done, mut not) = (0usize, 0usize);
    let mut first: Option<Error> = None;
    for t in &acted {
        let (shown, mut o) = tab_json(t, &session, &here);
        match &mine {
            Ok(()) => {
                done += 1;
                o.push(("done".to_owned(), Value::Bool(true)));
                let _ = writeln!(text, "{shown}  {word}");
            }
            Err(e) => {
                not += 1;
                first.get_or_insert_with(|| e.clone());
                o.push(("done".to_owned(), Value::Bool(false)));
                o.push(("why".to_owned(), Value::from(e.message.as_str())));
                let _ = writeln!(text, "{shown}  not: {}", e.message);
            }
        }
        out.push(Value::Object(o));
    }
    for t in &left {
        let (shown, mut o) = tab_json(t, &session, &here);
        o.push(("done".to_owned(), Value::Bool(false)));
        o.push(("left".to_owned(), Value::Bool(true)));
        o.push(("why".to_owned(), Value::from(NO_GROUP)));
        let _ = writeln!(text, "{shown}  left: {NO_GROUP}");
        out.push(Value::Object(o));
    }
    // far::group answers each key in its order
    for (f, one) in far_do.iter().zip(&far_got) {
        let (shown, mut o) = far_json(f);
        match &one.got {
            Ok(()) => {
                done += 1;
                o.push(("done".to_owned(), Value::Bool(true)));
                let _ = writeln!(text, "{shown}  {word}");
            }
            Err(w) => {
                use crate::far_group::Outcome as O;
                let code = match w {
                    super::far::Why::Was(O::Gone | O::ServerChanged | O::Changed) => Code::PaneGone,
                    super::far::Why::Was(O::NotReached) => Code::HostUnreachable,
                    super::far::Why::Was(O::Unknown | O::Unconfirmed) => Code::HostTimeout,
                    _ => Code::Unknown,
                };
                let why = super::far::why_text(&one.label, w);
                not += 1;
                first.get_or_insert_with(|| Error::new(code, why.as_str()));
                o.push(("done".to_owned(), Value::Bool(false)));
                o.push(("why".to_owned(), Value::from(why.as_str())));
                let _ = writeln!(text, "{shown}  not: {why}");
            }
        }
        out.push(Value::Object(o));
    }
    for f in &far_left {
        let why = far_why(f).unwrap_or_default();
        let (shown, mut o) = far_json(f);
        o.push(("done".to_owned(), Value::Bool(false)));
        o.push(("left".to_owned(), Value::Bool(true)));
        o.push(("why".to_owned(), Value::from(why.as_str())));
        let _ = writeln!(text, "{shown}  left: {why}");
        out.push(Value::Object(o));
    }
    if !checked {
        // asked all the same (far_group goes to each machine itself), unlike the door's other verbs, which leave them
        let _ = writeln!(text, "{UNASKED_GROUPS}");
    }
    if done == 0 && not > 0 {
        return Err(first.unwrap_or_else(|| Error::new(Code::Unknown, "nothing was done")));
    }
    Ok(Done {
        text,
        data: Value::Object(vec![
            (
                "verb".to_owned(),
                Value::from(if to.is_some() { "set" } else { "clear" }),
            ),
            ("group".to_owned(), to.map_or(Value::Null, Value::from)),
            ("far_checked".to_owned(), Value::Bool(checked)),
            ("done".to_owned(), Value::Int(done as i64)),
            ("not".to_owned(), Value::Int(not as i64)),
            (
                "left".to_owned(),
                Value::Int((left.len() + far_left.len()) as i64),
            ),
            ("tabs".to_owned(), Value::Array(out)),
        ]),
    })
}

#[cfg(test)]
#[path = "door_tests.rs"]
mod tests;
