//! Close… of other machines' tabs, in the one question that lists every tab with its machine first (close.rs), over the person's own
//! login (never the poller's key: its forced list has no close-tab), through the agent's `close-tab` there (its last look and the kill one tmux
//! call).
//!
//! What is closed is only what the question listed, by machine, window and panes: each far line's token (`token`) carries the window there,
//! its panes, what the question showed of it (D1: a pane that works or asks now and was not shown so is left, and said) and a hash of the
//! sessions that held it (their names never ride in a tmux command here; they go to the agent on stdin, read from the listing at the yes and
//! checked against the hash). A machine the service does not believe now (quiet), a service of before (no tab number, no capability word),
//! an agent of before, a streamed one: left out of the question and said there. At the yes: nothing from an agent's pane (the service's
//! `far_close_in`, restart clear's rule: a guard against a slip, no boundary), each tab held by the service while it is closed (two yeses at
//! once close it once), the machines side by side, each within `DEADLINE`; an unreachable one ends nothing and says so, an answer lost on the
//! way says "may or may not have closed" and nothing here is touched for it.

use crate::panel::HostPanes;
use daneel_core::config::Config;
use daneel_core::state::AgentState;
use daneel_core::{Code, Error};
use daneel_transport::{ClosedTab, FarTab};
use std::fmt::Write as _;
use std::time::Duration;

/// The capability word of an agent that has the verb.
pub const CAPABILITY: &str = "close-tab";
/// One call's deadline: far_group's (its measurement there: a login and the agent's start) and `PER_TAB` for each tab of it. Measured
/// 1 Jan 2027 on host-a (16 CPUs, load 6.6): one close-tab call over 64 tabs of a lab server, run straight (no ssh), 3067 ms, about 48 ms a
/// tab (a look and the kill, two tmux calls each); 250 ms a tab is five times that, for a busier machine (audit of the far Close, M3).
pub const DEADLINE: Duration = crate::far_group::DEADLINE;
pub const PER_TAB: Duration = Duration::from_millis(250);

/// A tab of another machine as the question lists it, read from the service's listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FarLine {
    /// The configuration's name, and the machine as shown (its alias).
    pub host: String,
    pub label: String,
    /// `PID-START` of its tmux server.
    pub server: String,
    /// `@N` there.
    pub window: u32,
    pub panes: Vec<u32>,
    /// The sessions that held it there, as the listing has them (a view's and __bootstrap are not in it).
    pub sessions: Vec<String>,
    /// Its first session, its number and name there: `host-b · main:3 db`.
    pub session: String,
    pub index: i64,
    pub name: String,
    pub works: bool,
    pub asks: bool,
    pub done: bool,
    /// Its first session there holds no other tab: it ends with it.
    pub alone: bool,
    /// What the hook's word of a pane says, believed or not (PaneRow::last): what the agent compares there (a crashed Claude's stale
    /// `working` is not believed here, and is no change since the question: audit of the far Close, M1). The token carries these.
    pub said_works: bool,
    pub said_asks: bool,
}

/// Why a machine's tabs were left out of the question, said there by machine: its words.
pub fn out_words(id: &str) -> &'static str {
    match id {
        QUIET => "no fresh answer from it now: not closed",
        SERVICE_OLD => "this machine's service is of before: restart it to close them from here",
        crate::far_group::TOO_OLD => {
            "its daneel-agent is of before close-tab: install it again there to close them from here"
        }
        crate::far_group::STREAMED => {
            "its agent is sent along with every call: only its own bar closes them"
        }
        NOT_PERSON => "asked from an agent's pane: only a person closes another machine's tabs",
        NO_LISTING => "no listing from the service: not checked",
        NO_SERVICE => "the service did not answer whether a person asks: not closed from here",
        _ => "not closed from here",
    }
}

pub const QUIET: &str = "quiet";
pub const SERVICE_OLD: &str = crate::far_group::SERVICE_OLD;
pub const NOT_PERSON: &str = "not_person";
pub const NO_LISTING: &str = "no_listing";
pub const NO_SERVICE: &str = "no_service";

/// A machine left out: its label, the id of why, and how many of its tabs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Out {
    pub label: String,
    pub why: &'static str,
    pub tabs: usize,
}

fn add_out(out: &mut Vec<Out>, label: &str, why: &'static str) {
    match out.iter_mut().find(|o| o.label == label && o.why == why) {
        Some(o) => o.tabs += 1,
        None => out.push(Out {
            label: label.to_owned(),
            why,
            tabs: 1,
        }),
    }
}

/// The far lines of these keys (`HOST/SERVER/PANE`), one a tab there whichever pane a key names (a view tab here and its session's pill
/// chosen both: one line), in the keys' order, and the machines left out. A key whose session the listing has no more is dropped: nothing
/// draws it.
pub fn lines(
    config: &Config,
    hosts: Option<&[HostPanes]>,
    keys: &[String],
) -> (Vec<FarLine>, Vec<Out>) {
    let mut got: Vec<FarLine> = Vec::new();
    let mut out: Vec<Out> = Vec::new();
    for key in keys {
        let Some((host, server, pane)) = crate::remote::key_parts(key) else {
            continue;
        };
        let Some(conf) = config.enabled_hosts().find(|h| h.name == host && !h.local) else {
            continue;
        };
        let label = conf.label();
        let Some(hosts) = hosts else {
            add_out(&mut out, label, NO_LISTING);
            continue;
        };
        let Some(h) = hosts.iter().find(|h| h.name == host) else {
            add_out(&mut out, label, NO_LISTING);
            continue;
        };
        let Some(s) = h.server else { continue };
        if format!("{}-{}", s.pid, s.start_time) != server {
            continue;
        }
        let Some(row) = h.panes.iter().find(|p| p.pane_id == i64::from(pane)) else {
            continue;
        };
        let why = if conf.streamed {
            Some(crate::far_group::STREAMED)
        } else if !h.counts() {
            Some(QUIET)
        } else if row.tab < 0 {
            Some(SERVICE_OLD)
        } else {
            match h.can_close {
                Some(true) => None,
                Some(false) => Some(crate::far_group::TOO_OLD),
                None => Some(SERVICE_OLD),
            }
        };
        let Ok(window) = u32::try_from(row.tab) else {
            add_out(&mut out, label, why.unwrap_or(SERVICE_OLD));
            continue;
        };
        if got
            .iter()
            .any(|l| l.host == host && l.server == server && l.window == window)
        {
            continue;
        }
        if let Some(why) = why {
            add_out(&mut out, label, why);
            continue;
        }
        let mut line = FarLine {
            host: host.to_owned(),
            label: label.to_owned(),
            server: server.to_owned(),
            window,
            panes: Vec::new(),
            sessions: Vec::new(),
            session: row.session.clone(),
            index: row.window,
            name: row.window_name.clone(),
            works: false,
            asks: false,
            done: false,
            alone: h
                .panes
                .iter()
                .all(|p| p.session != row.session || p.tab == row.tab),
            said_works: false,
            said_asks: false,
        };
        for p in h.panes.iter().filter(|p| p.tab == row.tab) {
            if let Ok(id) = u32::try_from(p.pane_id)
                && !line.panes.contains(&id)
            {
                line.panes.push(id);
                match p.state {
                    Some(AgentState::Working) => line.works = true,
                    Some(AgentState::Blocked(_)) => line.asks = true,
                    Some(AgentState::Done) => line.done = true,
                    _ => {}
                }
                match p.last.or(p.state) {
                    Some(AgentState::Working) => line.said_works = true,
                    Some(AgentState::Blocked(_)) => line.said_asks = true,
                    _ => {}
                }
            }
            if !line.sessions.contains(&p.session) {
                line.sessions.push(p.session.clone());
            }
        }
        got.push(line);
    }
    (got, out)
}

/// FNV-1a over the names, in order, each ended by a 0: the token's word for the sessions that held the tab, so that no name rides in a tmux
/// command (a name may hold anything but control characters).
fn sessions_hash(names: &[String]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut sorted: Vec<&str> = names.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    for n in sorted {
        for b in n.bytes().chain([0]) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

/// `HOST/SERVER/@W/P,P/SHOWN/HASH`: what the yes words carry of a far line (`SHOWN`: `-`, `w`, `a`, `wa`).
pub fn token(l: &FarLine) -> String {
    let mut t = format!("{}/{}/@{}/", l.host, l.server, l.window);
    for (i, p) in l.panes.iter().enumerate() {
        let _ = write!(t, "{}{p}", if i == 0 { "" } else { "," });
    }
    let shown = match (l.works || l.said_works, l.asks || l.said_asks) {
        (false, false) => "-",
        (true, false) => "w",
        (false, true) => "a",
        (true, true) => "wa",
    };
    let _ = write!(t, "/{shown}/{:016x}", sessions_hash(&l.sessions));
    t
}

/// A far token read back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub host: String,
    pub server: String,
    pub window: u32,
    pub panes: Vec<u32>,
    pub works: bool,
    pub asks: bool,
    pub hash: u64,
}

impl Token {
    pub fn key(&self) -> String {
        format!("{}/{}/@{}", self.host, self.server, self.window)
    }
}

/// Whether a yes word is a far token (a local one begins with `@`).
pub fn is_far(word: &str) -> bool {
    !word.starts_with('@')
}

pub fn parse(t: &str) -> Option<Token> {
    let mut f = t.split('/');
    let (host, server, window, panes, shown, hash) = (
        f.next()?,
        f.next()?,
        f.next()?,
        f.next()?,
        f.next()?,
        f.next()?,
    );
    if f.next().is_some()
        || !daneel_core::config::valid_name(host)
        || server.is_empty()
        || !server.bytes().all(|b| b.is_ascii_digit() || b == b'-')
        || hash.len() != 16
    {
        return None;
    }
    let window = window.strip_prefix('@')?.parse().ok()?;
    let panes: Vec<u32> = panes
        .split(',')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let (works, asks) = match shown {
        "-" => (false, false),
        "w" => (true, false),
        "a" => (false, true),
        "wa" => (true, true),
        _ => return None,
    };
    Some(Token {
        host: host.to_owned(),
        server: server.to_owned(),
        window,
        panes,
        works,
        asks,
        hash: u64::from_str_radix(hash, 16).ok()?,
    })
}

/// What came of one far tab at the yes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Came {
    Closed {
        last: bool,
    },
    /// Left as it is: the agent's id (`gone`, `at_it`, `moving`, `changed`, `changed panes|sessions|group|working|asking|view`), or one given
    /// here (`busy`: another yes closes it; `not_person`; `changed sessions` by the listing; `gone` the listing has it no more).
    Left(String),
    /// Nothing was asked there: ssh did not connect or log in, or the machine is not configured now.
    NotReached(String),
    /// Past the deadline or an answer lost once it was asked: it may or may not be closed.
    Unknown(String),
    /// That machine's tmux server started again since: nothing was touched.
    ServerChanged,
    /// Refused as a whole there (its words).
    Refused(String),
}

/// One far tab's outcome: its machine as shown, its line's name, what came.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub label: String,
    pub name: String,
    pub came: Came,
}

/// The call there, or what stands in for it in a lab build (`stand_in`).
pub type Call = fn(
    &Config,
    &daneel_core::config::Host,
    &str,
    Option<&str>,
    &[u64],
    &[FarTab],
) -> Result<Vec<(u32, ClosedTab)>, Error>;

fn real(
    config: &Config,
    host: &daneel_core::config::Host,
    server: &str,
    group: Option<&str>,
    views: &[u64],
    tabs: &[FarTab],
) -> Result<Vec<(u32, ClosedTab)>, Error> {
    let n = u32::try_from(tabs.len()).unwrap_or(u32::MAX);
    daneel_transport::remote_close_tabs(
        config,
        host,
        server,
        group,
        views,
        tabs,
        DEADLINE + PER_TAB * n,
    )
}

static STAND_IN: std::sync::OnceLock<Call> = std::sync::OnceLock::new();

/// Puts `c` in the call's place for this process (daneel-cli's testkit only); false where one is there already.
pub fn stand_in(c: Call) -> bool {
    STAND_IN.set(c).is_ok()
}

/// The numbers of this machine's views of `host` (`_dnl_N`, own.rs `@daneel_view_session`): their clients there are the asker's own, not
/// somebody at the tab (D3).
fn own_views(config: &Config, host: &str) -> Vec<u64> {
    let fmt = format!(
        "#{{?{},#{{@daneel_target}},}}\t#{{@daneel_view_session}}",
        crate::own::VIEW_PANE
    );
    let listed = daneel_transport::local_tmux(
        config,
        &["list-panes", "-a", "-F", &fmt],
        Duration::from_secs(3),
    )
    .unwrap_or_default();
    let mut out = Vec::new();
    for l in listed.lines() {
        let Some((target, named)) = l.split_once('\t') else {
            continue;
        };
        let Some(n) = named.strip_prefix("_dnl_").and_then(|n| n.parse().ok()) else {
            continue;
        };
        if crate::remote::key_parts(target).is_some_and(|k| k.0 == host) && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

fn from_error(e: &Error) -> Came {
    let words = e.said_bare().to_string();
    match crate::far_group::outcome_of(e) {
        crate::far_group::Outcome::NotReached => Came::NotReached(words),
        crate::far_group::Outcome::Unknown => Came::Unknown(words),
        crate::far_group::Outcome::Refused(crate::far_group::TOO_OLD) => {
            Came::Refused(out_words(crate::far_group::TOO_OLD).to_owned())
        }
        _ => Came::Refused(words),
    }
}

/// The far part of a yes: `tokens` as the question gave them, `group` a group's Close's name, `caller` as restart clear gives it. Each token
/// answered once, in order. `hosts`: the service's listing now, for the sessions' names; none: nothing is asked.
pub fn act(
    config: &Config,
    runtime: Option<&std::path::Path>,
    caller: Option<(u32, u32)>,
    group: Option<&str>,
    tokens: &[&str],
) -> Vec<Said> {
    // `!TOKEN`: a view tab's session there, in no group of the question's (close.rs yes_words): asked with no group
    let grouped: Vec<bool> = tokens.iter().map(|t| !t.starts_with('!')).collect();
    let parsed: Vec<Option<Token>> = tokens
        .iter()
        .map(|t| parse(t.strip_prefix('!').unwrap_or(t)))
        .collect();
    let mut said: Vec<Said> = parsed
        .iter()
        .zip(tokens)
        .map(|(t, raw)| Said {
            label: t.as_ref().map_or_else(
                || raw.split('/').next().unwrap_or(raw).to_owned(),
                |t| {
                    config
                        .enabled_hosts()
                        .find(|h| h.name == t.host)
                        .map_or_else(|| t.host.clone(), |h| h.label().to_owned())
                },
            ),
            name: String::new(),
            // a word that is no far token is no tab of a question; one the listing has no more is gone
            came: if t.is_some() {
                Came::Left("gone".to_owned())
            } else {
                Came::Refused("not a tab of a question".to_owned())
            },
        })
        .collect();
    let hosts = crate::bar_menu::far_hosts(config, runtime);
    let Some(runtime) = runtime else {
        for s in &mut said {
            s.came = Came::Refused("no service to ask whether a person asks".to_owned());
        }
        return said;
    };
    // the sessions' names from the listing now, checked against what the question saw
    let mut ready: Vec<(usize, FarTab)> = Vec::new();
    for (i, t) in parsed.iter().enumerate() {
        let Some(t) = t else { continue };
        let (name, got) = at_yes(hosts.iter().flatten().find(|h| h.name == t.host), t);
        if let Some(n) = name {
            said[i].name = n;
        }
        match got {
            Ok(tab) => ready.push((i, tab)),
            Err(came) => said[i].came = came,
        }
    }
    if ready.is_empty() {
        return said;
    }
    let keys: Vec<String> = ready
        .iter()
        .filter_map(|(i, _)| parsed[*i].as_ref().map(Token::key))
        .collect();
    match crate::far_close_now(config, runtime, caller, "claim", &keys) {
        Ok(crate::FarClaim::Ok) => {}
        Ok(crate::FarClaim::Refused) => {
            for (i, _) in &ready {
                said[*i].came = Came::Left(NOT_PERSON.to_owned());
            }
            return said;
        }
        Ok(crate::FarClaim::Busy(busy)) => {
            for (i, _) in &ready {
                let k = parsed[*i].as_ref().map(Token::key).unwrap_or_default();
                said[*i].came = if busy.contains(&k) {
                    Came::Left("busy".to_owned())
                } else {
                    Came::Left("busy_beside".to_owned())
                };
            }
            return said;
        }
        Err(e) => {
            for (i, _) in &ready {
                said[*i].came = Came::Refused(e.said_bare().to_string());
            }
            return said;
        }
    }
    // one call a machine and server, 64 tabs a chunk, the machines side by side
    let mut machines: Vec<(String, String, bool, Vec<usize>)> = Vec::new();
    for (at, (i, _)) in ready.iter().enumerate() {
        let Some(t) = parsed[*i].as_ref() else {
            continue;
        };
        let g = grouped[*i] && group.is_some();
        match machines
            .iter_mut()
            .find(|m| m.0 == t.host && m.1 == t.server && m.2 == g)
        {
            Some(m) => m.3.push(at),
            None => machines.push((t.host.clone(), t.server.clone(), g, vec![at])),
        }
    }
    let call = STAND_IN.get().copied().unwrap_or(real as Call);
    let results: Vec<Vec<(usize, Came)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = machines
            .iter()
            .map(|(host, server, g, ats)| {
                let ready = &ready;
                let group = if *g { group } else { None };
                let went = std::thread::Builder::new().spawn_scoped(scope, move || {
                    let Some(h) = config.enabled_hosts().find(|h| h.name == *host && !h.local)
                    else {
                        return ats
                            .iter()
                            .map(|&a| (a, Came::NotReached("not configured now".to_owned())))
                            .collect::<Vec<_>>();
                    };
                    let views = own_views(config, host);
                    let mut came = Vec::with_capacity(ats.len());
                    // at most 64 tabs and 16 KiB of stdin a call: long names in several sessions fill the bytes first (audit, L4)
                    let mut chunks: Vec<Vec<usize>> = Vec::new();
                    for &a in ats {
                        let fits = chunks.last().is_some_and(|c| {
                            c.len() < daneel_transport::CLOSE_TABS_MAX && {
                                let tabs: Vec<FarTab> =
                                    c.iter().chain([&a]).map(|&x| ready[x].1.clone()).collect();
                                daneel_transport::close_tabs_input(group, &views, &tabs).is_some()
                            }
                        });
                        match chunks.last_mut() {
                            Some(c) if fits => c.push(a),
                            _ => chunks.push(vec![a]),
                        }
                    }
                    for chunk in &chunks {
                        let tabs: Vec<FarTab> = chunk.iter().map(|&a| ready[a].1.clone()).collect();
                        match call(config, h, server, group, &views, &tabs) {
                            Ok(answers) => {
                                for (&a, (_, c)) in chunk.iter().zip(answers) {
                                    came.push((
                                        a,
                                        match c {
                                            ClosedTab::Closed { last } => Came::Closed { last },
                                            ClosedTab::Left(why) => Came::Left(why),
                                            ClosedTab::Unconfirmed => {
                                                Came::Unknown("its answer did not say".to_owned())
                                            }
                                            ClosedTab::ServerChanged => Came::ServerChanged,
                                        },
                                    ));
                                }
                            }
                            Err(e) => {
                                let c = from_error(&e);
                                came.extend(chunk.iter().map(|&a| (a, c.clone())));
                            }
                        }
                    }
                    came
                });
                // no thread left: that machine is not asked, and says so
                went.map_err(|_| {
                    ats.iter()
                        .map(|&a| {
                            (
                                a,
                                Came::Refused("no thread left here: not asked".to_owned()),
                            )
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| match h {
                Ok(h) => h.join().unwrap_or_default(),
                Err(not) => not,
            })
            .collect()
    });
    let _ = crate::far_close_now(config, runtime, caller, "done", &keys);
    for (at, came) in results.into_iter().flatten() {
        said[ready[at].0].came = came;
    }
    said
}

/// A far token at the yes, against the service's listing now (`h`, its machine's): the tab's name there, and the tab to send with the
/// sessions' names the listing has, or why not: none of that machine (no listing), another server, gone, or another set of sessions than
/// the question's (their hash: `changed sessions`, said without asking).
fn at_yes(h: Option<&HostPanes>, t: &Token) -> (Option<String>, Result<FarTab, Came>) {
    let Some(h) = h else {
        return (None, Err(Came::Refused(out_words(NO_LISTING).to_owned())));
    };
    let rows: Vec<&crate::panel::PaneRow> = h
        .panes
        .iter()
        .filter(|p| p.tab == i64::from(t.window))
        .collect();
    let name = rows
        .first()
        .map(|r| format!("{}:{} {}", r.session, r.window, r.window_name));
    let same = h
        .server
        .is_some_and(|s| format!("{}-{}", s.pid, s.start_time) == t.server);
    if !same {
        return (name, Err(Came::ServerChanged));
    }
    if rows.is_empty() {
        return (name, Err(Came::Left("gone".to_owned())));
    }
    let mut sessions: Vec<String> = Vec::new();
    for r in &rows {
        if !sessions.contains(&r.session) {
            sessions.push(r.session.clone());
        }
    }
    if sessions_hash(&sessions) != t.hash {
        return (name, Err(Came::Left("changed sessions".to_owned())));
    }
    (
        name,
        Ok(FarTab {
            window: t.window,
            panes: t.panes.clone(),
            working: t.works,
            asking: t.asks,
            sessions,
        }),
    )
}

/// What a toast says of the far part: each tab that was not closed first, machine and tab, then why (D1's words say which thing changed, and
/// that asking again shows it), so that a toast cut at its width still says it; then each such machine's count. `None` where every far tab
/// closed.
pub fn told(said: &[Said]) -> Option<String> {
    let mut out = String::new();
    for s in said
        .iter()
        .filter(|s| !matches!(s.came, Came::Closed { .. }))
    {
        if !out.is_empty() {
            out.push_str("; ");
        }
        let name = if s.name.is_empty() { "a tab" } else { &s.name };
        let _ = write!(out, "{} {name}: {}", s.label, why(&s.came));
    }
    if out.is_empty() {
        return None;
    }
    let mut labels: Vec<&str> = Vec::new();
    for s in said {
        if !labels.contains(&s.label.as_str()) {
            labels.push(&s.label);
        }
    }
    for label in labels {
        let of: Vec<&Said> = said.iter().filter(|s| s.label == label).collect();
        let closed = of
            .iter()
            .filter(|s| matches!(s.came, Came::Closed { .. }))
            .count();
        if closed < of.len() {
            let _ = write!(out, "; {label}: {closed} of {} closed", of.len());
        }
    }
    Some(out)
}

fn why(c: &Came) -> String {
    match c {
        Came::Closed { .. } => "closed".to_owned(),
        Came::Left(id) => match id.as_str() {
            "gone" => "is gone".to_owned(),
            "at_it" => "left, somebody there typed at it in the last minute".to_owned(),
            "moving" => "left, a Move holds a pane of it".to_owned(),
            "busy" => "left, another Close closes it now".to_owned(),
            "busy_beside" => "left, another Close closes some of these now; ask again".to_owned(),
            NOT_PERSON => format!("left, {}", out_words(NOT_PERSON)),
            "changed working" => {
                "left, it works now and did not when asked; ask again to see it".to_owned()
            }
            "changed asking" => {
                "left, it asks now and did not when asked; ask again to see it".to_owned()
            }
            "changed panes" => {
                "left, its panes changed since the question; ask again to see it".to_owned()
            }
            "changed sessions" => {
                "left, another session holds it now; ask again to see it".to_owned()
            }
            "changed group" => "left, it is in another group now; ask again to see it".to_owned(),
            "changed view" => "left, a view of another machine is in it now".to_owned(),
            _ => "left, it changed as it was being closed; ask again to see it".to_owned(),
        },
        Came::NotReached(w) => format!("not closed: not reached ({w})"),
        Came::Unknown(w) => format!("may or may not have closed ({w})"),
        Came::ServerChanged => "left, its tmux started again since the question".to_owned(),
        Came::Refused(w) => format!("not closed: {w}"),
    }
}

/// Whether the caller may have far lines in its question: `Ok(true)` a person (the service's `place`), `Ok(false)` not, `Err(NO_SERVICE)`
/// where the service did not answer (said as that, not as an agent's pane: audit of the far Close, L2).
pub fn person(
    config: &Config,
    runtime: Option<&std::path::Path>,
    caller: Option<(u32, u32)>,
) -> Result<bool, &'static str> {
    let Some(r) = runtime else {
        return Err(NO_SERVICE);
    };
    match crate::far_close_now(config, r, caller, "place", &[]) {
        Ok(crate::FarClaim::Ok) => Ok(true),
        Ok(_) => Ok(false),
        Err(_) => Err(NO_SERVICE),
    }
}

/// The caller as `$TMUX` and `$TMUX_PANE` give it (restart clear's way); `Err` where a pane is named that cannot be read.
pub fn caller() -> Result<Option<(u32, u32)>, Error> {
    let var = |k: &str| std::env::var(k).ok();
    let caller = crate::asks::caller_from(var("TMUX").as_deref(), var("TMUX_PANE").as_deref());
    if var("TMUX_PANE").is_some_and(|p| !p.is_empty()) && caller.is_none() {
        return Err(Error::new(
            Code::Refused,
            "this pane's $TMUX and $TMUX_PANE cannot be read",
        ));
    }
    Ok(caller)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line() -> FarLine {
        FarLine {
            host: "host-b".into(),
            label: "bee".into(),
            server: "12-34".into(),
            window: 7,
            panes: vec![3, 9],
            sessions: vec!["main".into(), "a\"b;c #{pid}".into()],
            session: "main".into(),
            index: 2,
            name: "db".into(),
            works: true,
            asks: false,
            done: false,
            alone: false,
            said_works: true,
            said_asks: false,
        }
    }

    /// A far line's token reads back as it was, and carries no session name (a hostile one included): only its hash, the same whatever the
    /// order. Negative: a token of another form (a local `@N`, a shown word not of the four, a short hash) is not read.
    #[test]
    fn a_far_token_reads_back_and_carries_no_name() {
        let l = line();
        let t = token(&l);
        assert!(!t.contains("main") && !t.contains("pid"), "{t}");
        let p = parse(&t).expect("token");
        assert_eq!(
            (
                p.host.as_str(),
                p.server.as_str(),
                p.window,
                p.panes.as_slice(),
                p.works,
                p.asks
            ),
            ("host-b", "12-34", 7, &[3u32, 9][..], true, false)
        );
        let mut other = l.clone();
        other.sessions.reverse();
        assert_eq!(parse(&token(&other)).map(|p| p.hash), Some(p.hash));
        other.sessions.push("x".into());
        assert_ne!(parse(&token(&other)).map(|p| p.hash), Some(p.hash));
        assert!(!is_far("@3/4,7") && is_far(&t));
        for bad in [
            "@3/4,7",
            "host-b/12-34/@7/3/q/0123456789abcdef",
            "host-b/12-34/@7/3/-/0123",
            "host-b/12-34/7/3/-/0123456789abcdef",
            "Host B/12-34/@7/3/-/0123456789abcdef",
            "host-b/12-34/@7/3/-/0123456789abcdef/x",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    /// The yes-side check (the audit's hash rule): a tab is sent with the sessions the listing has now only where they are the ones the
    /// question saw (their hash); another session holding it since, another server or no row: not sent, and said. Negative: with the hash
    /// compare out, the second assert is red.
    #[test]
    fn at_the_yes_a_tab_held_by_another_session_since_is_left() {
        let mut h = crate::bar_menu::far::tests::host("host-b", Some((12, 34)), &[(9, 7, None)]);
        let tok = |sessions: &[&str]| Token {
            host: "host-b".into(),
            server: "12-34".into(),
            window: 7,
            panes: vec![9],
            works: false,
            asks: false,
            hash: sessions_hash(&sessions.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>()),
        };
        let (name, got) = at_yes(Some(&h), &tok(&["main"]));
        assert_eq!(name.as_deref(), Some("main:7 w"));
        assert_eq!(got.map(|t| t.sessions), Ok(vec!["main".to_owned()]));
        // a second session holds it now: the question saw one
        let mut second = h.panes[0].clone();
        second.session = "other".into();
        h.panes.push(second);
        assert_eq!(
            at_yes(Some(&h), &tok(&["main"])).1,
            Err(Came::Left("changed sessions".into()))
        );
        assert!(at_yes(Some(&h), &tok(&["other", "main"])).1.is_ok());
        let other_server = Token {
            server: "12-35".into(),
            ..tok(&["main"])
        };
        assert_eq!(at_yes(Some(&h), &other_server).1, Err(Came::ServerChanged));
        let gone = Token {
            window: 8,
            ..tok(&["main"])
        };
        assert_eq!(at_yes(Some(&h), &gone).1, Err(Came::Left("gone".into())));
        assert!(matches!(
            at_yes(None, &tok(&["main"])).1,
            Err(Came::Refused(_))
        ));
    }

    /// The toast names each machine first with its count, and each left tab with the one thing that changed (D1) and that asking again shows
    /// it; a machine whose tabs all closed says nothing; "may or may not" only where it may have been done.
    #[test]
    fn the_toast_names_the_machine_and_what_changed() {
        let s = |label: &str, name: &str, came: Came| Said {
            label: label.into(),
            name: name.into(),
            came,
        };
        assert_eq!(
            told(&[s("bee", "main:1 a", Came::Closed { last: false })]),
            None
        );
        let t = told(&[
            s("bee", "main:1 a", Came::Closed { last: false }),
            s("bee", "main:2 b", Came::Left("changed working".into())),
            s(
                "cee",
                "w:0 c",
                Came::NotReached("ssh: connect to host c".into()),
            ),
            s("cee", "w:1 d", Came::Unknown("no answer within 5 s".into())),
        ])
        .expect("said");
        assert_eq!(
            t,
            "bee main:2 b: left, it works now and did not when asked; ask again to see it; cee w:0 c: not closed: not reached (ssh: connect to host c); cee w:1 d: may or may not have closed (no answer within 5 s); bee: 1 of 2 closed; cee: 0 of 2 closed"
        );
    }
}
