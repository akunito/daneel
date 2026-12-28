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
    if h.streamed {
        return Some(far_group::STREAMED);
    }
    let known = hosts
        .and_then(|all| all.iter().find(|x| x.name == h.name))
        .and_then(|x| x.can_group);
    (far_group::capable(&h.name, known) == Some(false)).then_some(far_group::TOO_OLD)
}

/// Those sessions into the group `name` (Set) or out of theirs (Clear): what came of each, in their order.
pub fn group(
    config: &Config,
    hosts: Option<&[HostPanes]>,
    op: Op,
    keys: &[&str],
    name: Option<&str>,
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
        let refused = counted_out(h, hosts).or((!name_ok).then_some(far_group::BAD_NAME));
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
            got.extend(far_group::call(config, m.host, m.server, op, chunk, name));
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
mod tests;
