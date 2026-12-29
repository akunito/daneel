//! Put in group, Take out and Mark seen over other machines' sessions (plans' B4), for the bar's menus, the drag and the panel alike: by
//! their keys (`HOST/SERVER/PANE`, remote.rs `key`), each checked again here, as anything on the server can set a selection's variable.
//!
//! Grouping goes through far_group.rs: one call per machine and server, the machines side by side, each within far_group's DEADLINE (5 s),
//! so the slowest bounds the whole. Mark seen keeps the agent's `seen`, one pane per call (5 s each), one machine's panes one after another,
//! a machine left at its first failure of the machine's (seen_there's rule: sshd holds failed logins against the address). Each tab's
//! outcome is told apart in the toast (`said`), machine by machine.

use crate::far_group::{self, Op, Outcome};
use crate::panel::HostPanes;
use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
use daneel_i18n::menus as text;

/// Why one tab was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    Was(Outcome),
    /// Another error, as transport said it (Mark seen's).
    Said(String),
}

/// One tab of another machine, and what came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct One {
    /// The machine as shown (its alias), or the key where it is none of the configuration's.
    pub label: String,
    pub got: Result<(), Why>,
}

/// The configured other machine of a key, and the key's parts.
fn of<'a, 'k>(config: &'a Config, key: &'k str) -> Option<(&'a Host, &'k str, u32)> {
    let (host, server, pane) = crate::remote::key_parts(key)?;
    let h = config
        .enabled_hosts()
        .find(|c| c.name == host && !c.local)?;
    Some((h, server, pane))
}

/// Why a machine's sessions cannot be grouped from here at all, before any call: streamed (its agent comes with every call and keeps
/// nothing), or an agent that the service saw without the verb. `hosts`: the service's answer, none where it gave none.
pub fn counted_out(h: &Host, hosts: Option<&[HostPanes]>) -> Option<&'static str> {
    counted_out_for(h, hosts, false)
}

/// `counted_out`, and with `checked` an agent without the check-and-set too (`group-if`): a rename or take-out on every machine goes by a
/// listing that may be a poll old, so it never sends the unchecked verb, and an agent that does not say it has the check is counted out.
pub fn counted_out_for(
    h: &Host,
    hosts: Option<&[HostPanes]>,
    checked: bool,
) -> Option<&'static str> {
    if h.streamed {
        return Some(far_group::STREAMED);
    }
    let x = hosts.and_then(|all| all.iter().find(|x| x.name == h.name));
    if checked {
        // a service that does not say (one of before the check) is this machine's to start again, not that machine's agent to update
        return match far_group::capable_if(&h.name, x.and_then(|x| x.can_group_if)) {
            Some(true) => None,
            Some(false) => Some(far_group::TOO_OLD),
            None => Some(far_group::SERVICE_OLD),
        };
    }
    (far_group::capable(&h.name, x.and_then(|x| x.can_group)) == Some(false))
        .then_some(far_group::TOO_OLD)
}

/// Those sessions into the group `name` (Set) or out of theirs (Clear): what came of each, in their order.
pub fn group(
    config: &Config,
    hosts: Option<&[HostPanes]>,
    op: Op,
    keys: &[&str],
    name: Option<&str>,
) -> Vec<One> {
    group_from(config, hosts, op, keys, name, None)
}

/// `group`, and with `only_from` only the sessions whose tab is still in that group there (the agent's `group-if`; a machine whose agent
/// does not say it has it is counted out, never asked the unchecked verb).
pub fn group_from(
    config: &Config,
    hosts: Option<&[HostPanes]>,
    op: Op,
    keys: &[&str],
    name: Option<&str>,
    only_from: Option<&str>,
) -> Vec<One> {
    struct Machine<'a> {
        host: &'a str,
        server: &'a str,
        panes: Vec<u32>,
        at: Vec<usize>,
    }
    let name_ok = op == Op::Clear || name.is_some_and(daneel_core::config::valid_group);
    let mut out: Vec<One> = Vec::with_capacity(keys.len());
    let mut machines: Vec<Machine> = Vec::new();
    for key in keys {
        let Some((h, server, pane)) = of(config, key) else {
            let label = key.split('/').next().unwrap_or(key).to_owned();
            out.push(One {
                label,
                got: Err(Why::Was(Outcome::Refused(far_group::UNCONFIGURED))),
            });
            continue;
        };
        let refused = counted_out_for(h, hosts, only_from.is_some())
            .or((!name_ok).then_some(far_group::BAD_NAME));
        out.push(One {
            label: h.label().to_owned(),
            got: match refused {
                Some(id) => Err(Why::Was(Outcome::Refused(id))),
                None => Ok(()),
            },
        });
        if refused.is_some() {
            continue;
        }
        let at = out.len() - 1;
        match machines
            .iter_mut()
            .find(|m| m.host == h.name && m.server == server)
        {
            Some(m) => {
                m.panes.push(pane);
                m.at.push(at);
            }
            None => machines.push(Machine {
                host: &h.name,
                server,
                panes: vec![pane],
                at: vec![at],
            }),
        }
    }
    let one = |m: &Machine| {
        let mut panes = m.panes.clone();
        panes.sort_unstable();
        panes.dedup();
        let mut got = Vec::with_capacity(panes.len());
        for chunk in panes.chunks(far_group::PANES_MAX) {
            got.extend(far_group::call(
                config, m.host, m.server, op, chunk, name, only_from,
            ));
        }
        got
    };
    let one = &one;
    // the machines side by side; where no thread is left, one after another (slower, as said nowhere: each still within its deadline)
    let answers: Vec<Vec<(u32, Outcome)>> = std::thread::scope(|s| {
        let running: Vec<_> = machines
            .iter()
            .map(|m| {
                std::thread::Builder::new()
                    .spawn_scoped(s, move || one(m))
                    .map_err(|_| m)
            })
            .collect();
        running
            .into_iter()
            .map(|r| match r {
                Ok(t) => t.join().unwrap_or_default(),
                Err(m) => one(m),
            })
            .collect()
    });
    for (m, answered) in machines.iter().zip(&answers) {
        for (&at, pane) in m.at.iter().zip(&m.panes) {
            // a pane the answer does not name: nothing says it was done
            let o = answered
                .iter()
                .find(|a| a.0 == *pane)
                .map_or(Outcome::Unconfirmed, |a| a.1);
            out[at].got = match o {
                Outcome::Ok { .. } => Ok(()),
                o => Err(Why::Was(o)),
            };
        }
    }
    out
}

/// Mark seen's deadline, a call each (the design's 5 s, M6).
pub const SEEN_DEADLINE: std::time::Duration = std::time::Duration::from_secs(5);

/// What `remote_seen`'s error says, and whether it is of the machine (which is then left) rather than of the pane alone.
fn seen_why(e: &Error) -> (Why, bool) {
    match e.code {
        Code::PaneGone => (Why::Was(Outcome::Gone), false),
        Code::HostTimeout => (Why::Was(Outcome::Unknown), true),
        Code::HostAuth | Code::HostKeyUnknown | Code::HostKeyChanged => {
            (Why::Was(Outcome::NotReached), true)
        }
        // ssh's 255 is also a connection lost once the command went: not reached only by ssh's own words of one that never was (R3)
        Code::HostUnreachable if far_group::before_the_command(&e.message) => {
            (Why::Was(Outcome::NotReached), true)
        }
        Code::HostUnreachable => (Why::Was(Outcome::Unknown), true),
        // an answer too large: the agent ran, and may have done it
        Code::TooLarge => (Why::Was(Outcome::Unknown), true),
        // transport's text for exit 20 (ssh.rs `changed`)
        Code::AgentError if e.message.contains("started again") => {
            (Why::Was(Outcome::ServerChanged), true)
        }
        _ => (Why::Said(e.message.clone()), true),
    }
}

/// Those sessions marked seen on their machines, through `call` (transport's `remote_seen`; a test's stand-in): what came of each.
pub fn seen_with(
    config: &Config,
    keys: &[&str],
    mut call: impl FnMut(&Host, &str, u32) -> Result<bool, Error>,
) -> Vec<One> {
    let mut out = Vec::with_capacity(keys.len());
    let mut left: Vec<(&str, Why)> = Vec::new();
    for key in keys {
        let Some((h, server, pane)) = of(config, key) else {
            let label = key.split('/').next().unwrap_or(key).to_owned();
            out.push(One {
                label,
                got: Err(Why::Was(Outcome::Refused(far_group::UNCONFIGURED))),
            });
            continue;
        };
        let label = h.label().to_owned();
        if h.streamed {
            out.push(One {
                label,
                got: Err(Why::Was(Outcome::Refused(far_group::STREAMED))),
            });
            continue;
        }
        if let Some((_, why)) = left.iter().find(|l| l.0 == h.name) {
            out.push(One {
                label,
                got: Err(why.clone()),
            });
            continue;
        }
        let got = match call(h, server, pane) {
            Ok(true) => Ok(()),
            Ok(false) => Err(Why::Said(
                daneel_i18n::menus::NOTHING_TO_SEE.get().to_owned(),
            )),
            Err(e) => {
                let (why, machine) = seen_why(&e);
                if machine {
                    left.push((&h.name, why.clone()));
                }
                Err(why)
            }
        };
        out.push(One { label, got });
    }
    out
}

/// `seen_with` over the person's own login.
pub fn seen(config: &Config, keys: &[&str]) -> Vec<One> {
    seen_with(config, keys, |h, server, pane| {
        daneel_transport::remote_seen(config, h, server, pane, SEEN_DEADLINE)
    })
}

/// How one tab's failure is said, its machine first.
pub fn why_text(label: &str, why: &Why) -> String {
    let t = |t: &daneel_i18n::T| t.fill(&[&label]).to_string();
    match why {
        Why::Said(s) => text::WHY_SAID.fill(&[&label, s]).to_string(),
        Why::Was(o) => match o {
            Outcome::Ok { .. } => String::new(),
            Outcome::Gone => t(&text::WHY_GONE),
            Outcome::Refused(id) => match *id {
                far_group::TOO_OLD => t(&text::WHY_TOO_OLD),
                far_group::SERVICE_OLD => t(&text::WHY_SERVICE_OLD),
                far_group::STREAMED => t(&text::WHY_STREAMED),
                far_group::NO_TMUX => t(&text::WHY_NO_TMUX),
                far_group::AGENT => t(&text::WHY_AGENT),
                far_group::BAD_NAME => t(&text::WHY_BAD_NAME),
                far_group::UNCONFIGURED => t(&text::WHY_UNCONFIGURED),
                id => text::WHY_REFUSED.fill(&[&label, &id]).to_string(),
            },
            Outcome::ServerChanged => t(&text::WHY_CHANGED),
            Outcome::NotReached => t(&text::WHY_NOT_REACHED),
            Outcome::Unknown => t(&text::WHY_UNKNOWN),
            Outcome::Unconfirmed => t(&text::WHY_UNCONFIRMED),
            Outcome::Changed => t(&text::WHY_MOVED),
        },
    }
}

/// This machine's part of an operation: how many of how many were done, and why not where some were not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Here {
    pub done: usize,
    pub all: usize,
    pub why: Option<String>,
}

/// How many reasons a toast lists before `…`.
const WHYS: usize = 3;

/// The toast of an operation over `here` and other machines' `far`: whether all were done, and its text (`Into web: 3 tabs`, or `Into web:
/// 2 of 3 · on host-b: that tab is gone`). Each reason once, with how many it is for where more than one.
pub fn said(what: &str, here: &Here, far: &[One]) -> (bool, String) {
    said_first(what, here, far, None)
}

/// `said` with `first` before the reasons where some were not done.
fn said_first(what: &str, here: &Here, far: &[One], first: Option<&str>) -> (bool, String) {
    let all = here.all + far.len();
    let done = here.done + far.iter().filter(|o| o.got.is_ok()).count();
    if done == all {
        let n = all as u64;
        let tabs = text::TABS_PIECE.fill(n, &[&n]).to_string();
        return (true, text::FAR_ALL.fill(&[&what, &tabs]).to_string());
    }
    let mut whys: Vec<(String, usize)> = Vec::new();
    let mut add = |w: String| match whys.iter_mut().find(|x| x.0 == w) {
        Some(x) => x.1 += 1,
        None => whys.push((w, 1)),
    };
    if let Some(w) = first {
        add(w.to_owned());
    }
    if let Some(w) = &here.why {
        add(text::WHY_HERE.fill(&[w]).to_string());
    }
    for o in far {
        if let Err(w) = &o.got {
            add(why_text(&o.label, w));
        }
    }
    let mut listed = String::new();
    for (i, (w, n)) in whys.iter().enumerate() {
        if i == WHYS {
            listed.push_str(" · …");
            break;
        }
        if i > 0 {
            listed.push_str(" · ");
        }
        listed.push_str(w);
        if *n > 1 {
            listed.push_str(&format!(" ({n})"));
        }
    }
    (
        false,
        text::FAR_SOME
            .fill(&[&what, &done, &all, &listed])
            .to_string(),
    )
}

/// A tab there: its window (`PaneRow::tab`); a service that sends no tab makes each pane one (never a window's number: those are 0 or more).
pub(crate) fn tab_of(p: &crate::panel::PaneRow) -> i64 {
    if p.tab >= 0 { p.tab } else { -1 - p.pane_id }
}

/// Another machine's tabs in a group, as the service lists them: its label and one key a tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct There {
    pub label: String,
    /// `HOST/SERVER/PANE`: the first of the tab's panes listed.
    pub keys: Vec<String>,
}

/// The tabs in the group `name` on each enabled other machine of the configuration, as the service lists them (`hosts`), in its order: what a
/// group's Rename… and Take out reach there. A tab is its window there (`PaneRow::tab`); a service that sends no tab makes each pane one.
pub fn there(config: &Config, hosts: &[HostPanes], name: &str) -> Vec<There> {
    let mut out = Vec::new();
    for h in hosts {
        let Some(conf) = config
            .enabled_hosts()
            .find(|c| c.name == h.name && !c.local)
        else {
            continue;
        };
        let Some(s) = h.server else { continue };
        let mut tabs: Vec<(bool, i64)> = Vec::new();
        let mut keys = Vec::new();
        for p in &h.panes {
            let tab = if p.tab >= 0 {
                (true, p.tab)
            } else {
                (false, p.pane_id)
            };
            if p.group.as_deref() != Some(name) || tabs.contains(&tab) {
                continue;
            }
            let Ok(pane) = u32::try_from(p.pane_id) else {
                continue;
            };
            tabs.push(tab);
            keys.push(format!("{}/{}-{}/{pane}", h.name, s.pid, s.start_time));
        }
        if !keys.is_empty() {
            out.push(There {
                label: conf.label().to_owned(),
                keys,
            });
        }
    }
    out
}

/// What a group's Rename… or Take out did on every machine that has it (`everywhere`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Everywhere {
    pub what: String,
    pub here: Here,
    pub far: Vec<One>,
    /// How it is applied again where it was not reached (`AGAIN_*`), said first among the reasons.
    pub again: Option<String>,
}

impl Everywhere {
    /// Whether all were done, and the toast's text.
    pub fn said(&self) -> (bool, String) {
        said_first(&self.what, &self.here, &self.far, self.again.as_deref())
    }

    /// What was done and how many of how many, without why: `Renamed web to api: 1 of 2`.
    pub fn short(&self) -> String {
        let done = self.here.done + self.far.iter().filter(|o| o.got.is_ok()).count();
        let all = self.here.all + self.far.len();
        let some = text::SOME_OF.fill(&[&done, &all]).to_string();
        text::FAR_ALL.fill(&[&self.what, &some]).to_string()
    }
}

/// Where the same, asked again, may be done: `Some(false)` it was not done there (not reached, its server started again), `Some(true)` it may
/// or may not be (no answer in time, not confirmed); `None` it was done, or an agent refused, which would refuse again.
fn again_there(o: &Why) -> Option<bool> {
    match o {
        Why::Was(Outcome::NotReached | Outcome::ServerChanged) => Some(false),
        Why::Was(Outcome::Unknown | Outcome::Unconfirmed) => Some(true),
        _ => None,
    }
}

/// A group's Rename… to `new` (Take out: none) on every machine that has it (groups.md §2: one name on two machines is one group): here by
/// group.rs, on each other machine through far_group over its tabs in `there` (`there` above, from the same `hosts`), one call a machine,
/// side by side. A machine where it was not done keeps the old name: the words name it and say how to apply it again (a Rename… of the old
/// name, which reaches whatever still has it). Refused before anything where the new name breaks the rule, or where no machine has the group.
pub fn everywhere(
    config: &Config,
    hosts: &[HostPanes],
    there: &[There],
    old: &str,
    new: Option<&str>,
) -> Result<Everywhere, Error> {
    if let Some(n) = new {
        crate::group::checked(n)?;
    }
    let mine = crate::group::named_here(config, old)?;
    if mine.is_empty() && there.is_empty() {
        return Err(Error::new(Code::PaneGone, "there is no such group"));
    }
    let done_here = match new {
        _ if mine.is_empty() || new == Some(old) => Ok(()),
        Some(n) => crate::group::rename_named(config, old, n),
        None => {
            let ids: Vec<&str> = mine.iter().map(String::as_str).collect();
            crate::group::clear(config, &ids)
        }
    };
    let here = Here {
        done: if done_here.is_ok() { mine.len() } else { 0 },
        all: mine.len(),
        why: done_here.err().map(|e| e.message),
    };
    Ok(over_there(config, hosts, there, old, new, here))
}

/// `everywhere`'s part on other machines, after this machine's (`here`).
fn over_there(
    config: &Config,
    hosts: &[HostPanes],
    there: &[There],
    old: &str,
    new: Option<&str>,
    here: Here,
) -> Everywhere {
    let (op, what) = match new {
        Some(n) => (Op::Set, text::FAR_RENAMED.fill(&[&old, &n]).to_string()),
        None => (Op::Clear, text::FAR_GROUP_OUT.fill(&[&old]).to_string()),
    };
    let keys: Vec<&str> = there
        .iter()
        .flat_map(|t| t.keys.iter().map(String::as_str))
        .collect();
    let far = if keys.is_empty() || new == Some(old) {
        Vec::new()
    } else {
        group_from(config, Some(hosts), op, &keys, new, Some(old))
    };
    // machines where it was not done, then those where it may not be; one where both happened is said once, as not done
    let (mut kept, mut maybe): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    for o in &far {
        let label = o.label.as_str();
        match o.got.as_ref().err().and_then(again_there) {
            Some(false) if !kept.contains(&label) => {
                maybe.retain(|m| *m != label);
                kept.push(label);
            }
            Some(true) if !kept.contains(&label) && !maybe.contains(&label) => maybe.push(label),
            _ => {}
        }
    }
    let (sure, may) = match new {
        Some(_) => (&text::AGAIN_RENAME, &text::MAYBE_RENAME),
        None => (&text::AGAIN_OUT, &text::MAYBE_OUT),
    };
    let mut pieces: Vec<String> = Vec::with_capacity(2);
    if !kept.is_empty() {
        pieces.push(sure.fill(&[&kept.join(", "), &old]).to_string());
    }
    if !maybe.is_empty() {
        pieces.push(may.fill(&[&maybe.join(", "), &old]).to_string());
    }
    let again = (!pieces.is_empty()).then(|| pieces.join(" · "));
    Everywhere {
        what,
        here,
        far,
        again,
    }
}

/// The panel's Put in group… (`name`) and Take out (none): this machine's tabs `windows` (`@N`) of the tmux server of pid `server`, and
/// other machines' sessions `far` (keys), said in one text.
pub fn panel_group(
    config: &Config,
    hosts: &[HostPanes],
    name: Option<&str>,
    server: i64,
    windows: &[&str],
    far: &[&str],
) -> String {
    let (op, what) = match name {
        Some(n) => (Op::Set, text::FAR_PUT.fill(&[&n]).to_string()),
        None => (Op::Clear, text::FAR_OUT.get().to_owned()),
    };
    let far = if far.is_empty() {
        Vec::new()
    } else {
        group(config, Some(hosts), op, far, name)
    };
    let mine = match (windows.is_empty(), name) {
        (true, _) => Ok(()),
        (false, Some(n)) => crate::group::set_on(config, server, n, windows),
        (false, None) => crate::group::clear_on(config, server, windows),
    };
    let here = Here {
        done: if mine.is_ok() { windows.len() } else { 0 },
        all: windows.len(),
        why: mine.err().map(|e| e.message),
    };
    said(&what, &here, &far).1
}

#[cfg(test)]
#[path = "far_tests.rs"]
pub(crate) mod tests;
