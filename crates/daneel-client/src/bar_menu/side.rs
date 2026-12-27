//! Show side by side in one tab: two to four tabs of this machine joined into one (`daneel bar-menu side`, `daneel group side NAME|--select`).
//! The first in the bar's order keeps its name, number and group; the others' panes go into it by join-pane, each after the last one there
//! (after the first tab's last tiled pane to begin with), and it is laid out `tiled`. Their windows, emptied, close. Nothing is killed: every
//! pane keeps its id and its process, so no question comes before it. Not joined, counted out with why:
//! - a view's tab (`@daneel_host`, `@daneel_target`: another machine's pane shown here) and another machine's session: that would be that
//!   machine's tmux;
//! - a tab that another session holds too (linked there; the sessions of one session group are one): its window would close in that session
//!   as well, and end that session where it is its only window. Close… asks about that; side by side does not close what another session
//!   shows, so it leaves such a tab out (the menu, the door) or refuses it after the first (the act, given one anyway; the first stays, and
//!   only shows the others' panes in that session too).
//!
//! A view's own session (`_dnl_N`, `@dnl_agent`: another machine viewing a tab here, agent/daneel-agent) is not another session, as Close…
//! has it: such a tab is joined, its processes keep running, and the view of it from that machine ends with its window (that machine's
//! session `_dnl_N` with it); the first tab's views stay. The toast says so ("the view of bravo from another machine ends"); the machine is
//! not named, as the view's session holds no name of it.
//!
//! Four panes at most in all, the tabs' own splits counted and floating panes too (`window_panes` counts them) (the owner's "two to four").
//! The pill of the joined tab shows its active pane's state (bar.nix stateText); each agent's ask still counts in the counts, the panel and the
//! toasts, which are per pane.
//!
//! Measured on tmux 3.8a (a lab server, 80x24, renumber-windows on):
//! - `join-pane -d -s %P -t %Q` keeps %P's id and its process (the pids the panes wrote were alive after), puts it after %Q and leaves the
//!   active pane as it was; the window it leaves closes when that was its last pane, in every session it is linked to, and the rest renumber.
//! - Joined into the window (`-t @W`) each new pane went after the active one, so the order came out reversed; each after the last joined
//!   keeps the tabs' order. `select-layout tiled` then gave 39x11 40x11 / 39x12 40x12 for four.
//! - Four joins with no layout between them left panes of 80x1: a tiled after each keeps them usable.
//! - A pane that is gone: `can't find pane: %999`, exit 1; what came before it in the list is done, what comes after is not (the layout and
//!   the saver neither): a list that fails is read again and said as what it joined (`outcome`), and the saver run after.
//! - With the client's current window emptied and nothing selected, tmux shows the window that was current before it, not the joined one:
//!   the joined one is selected first, before any window closes (a select-window after a renumber in the same list aborts 3.8 and 3.8a:
//!   group.rs drop_chosen).
//! - A window linked into a session marked `@dnl_agent` (as the agent's view does): `window_linked_sessions` 2; `list-windows -a` lists it
//!   in that session with `#{@dnl_agent}` set (a session option, seen from the window's line); its pane joined elsewhere, that session ends.
//! - `#{window_linked_sessions}` counts a session group once: 1 for a window of a group of two sessions, 2 with a third session linked to it
//!   (`window_linked_sessions_list` names all three). `list-windows -a` lists a window once a session, with `#{session_group}`.
//! - A floating pane (`break-pane -W`) is listed last in its window. `join-pane -t` it fails `size or position can't split a floating pane`;
//!   one joined from another window (`-s` it) comes in tiled (`pane_floating_flag` 0), and a chain after it holds.

use super::Tab;
use crate::group;
use daneel_core::config::Config;
use daneel_core::{Code, Error};
use daneel_i18n::menus as text;

/// Tabs, and panes in all.
pub const MOST: usize = 4;

/// What Show side by side is over a menu's tabs, with `far` other machines' sessions beside them.
#[derive(Debug, PartialEq, Eq)]
pub enum Rule<'a> {
    /// Fewer than two of anything: not offered.
    Absent,
    /// This machine's own tabs among them that no other session holds, in the bar's order: the item acts on these.
    Joins(Vec<&'a Tab>),
    /// Dim, with why.
    Dim(String),
}

pub fn rule<'a>(targets: &[&'a Tab], far: usize) -> Rule<'a> {
    if targets.len() + far < 2 {
        return Rule::Absent;
    }
    let own = targets.iter().filter(|t| t.machine.is_empty()).count();
    let joins: Vec<&Tab> = targets
        .iter()
        .copied()
        .filter(|t| t.machine.is_empty() && !t.linked)
        .collect();
    if joins.len() < 2 {
        let why = if own < 2 {
            &text::SIDE_HERE_ONLY
        } else {
            &text::SIDE_LINKED
        };
        return Rule::Dim(why.get().to_owned());
    }
    if joins.len() > MOST {
        return Rule::Dim(text::SIDE_TOO_MANY_TABS.fill(&[&joins.len()]).to_string());
    }
    // a window has one pane at least: a Tab made by hand with none counts one
    let panes: u32 = joins.iter().map(|t| t.panes.max(1)).sum();
    if panes as usize > MOST {
        return Rule::Dim(text::SIDE_TOO_MANY_PANES.fill(&[&panes]).to_string());
    }
    Rule::Joins(joins)
}

/// Why a tab was not joined after all, or not whole, when the list failed on its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missed {
    /// Its panes are nowhere in the session: they exited (or went) between the read and the act.
    Ended,
    /// Its panes are still there: tmux had no room for them in the tab.
    NoRoom,
    /// So many of its panes are in the tab, of so many it had; the others still in its own.
    Part(usize, usize),
}

impl Missed {
    pub fn said(self) -> String {
        match self {
            Missed::Ended => text::SIDE_ENDED.get().to_owned(),
            Missed::NoRoom => text::SIDE_NO_ROOM.get().to_owned(),
            Missed::Part(n, of) => text::SIDE_PART.fill(&[&n, &of]).to_string(),
        }
    }
}

/// What a join came to.
#[derive(Debug, PartialEq, Eq)]
pub struct Joined {
    /// The tab that holds them now, as tmux names it.
    pub name: String,
    pub window: u32,
    /// Tabs in it now, its own counted.
    pub tabs: usize,
    /// Tabs that were to be.
    pub asked: usize,
    pub panes: usize,
    /// The tabs not joined (or not whole) when the list failed on its way: window, name, why.
    pub missed: Vec<(u32, String, Missed)>,
    /// The joined tabs that another machine was viewing (linked into a view's session, `@dnl_agent`): their window closed, and that view
    /// with it. Window, name.
    pub views_end: Vec<(u32, String)>,
}

impl Joined {
    /// `bravo: it ended meanwhile; charlie: no room for it`.
    pub fn missed_said(&self) -> String {
        let mut out = String::new();
        for (_, name, why) in &self.missed {
            if !out.is_empty() {
                out.push_str("; ");
            }
            out.push_str(name);
            out.push_str(": ");
            out.push_str(&why.said());
        }
        out
    }

    /// `the view of bravo from another machine ends`, or nothing. The machine is not named: the view's session holds no name of it (the agent
    /// marks it with its pid only, agent/daneel-agent view_on), and its `_dnl_N` name is no word for a person.
    pub fn views_said(&self) -> Option<String> {
        if self.views_end.is_empty() {
            return None;
        }
        let mut names = String::new();
        for (_, name) in &self.views_end {
            if !names.is_empty() {
                names.push_str(", ");
            }
            names.push_str(name);
        }
        let n = self.views_end.len() as u64;
        Some(text::SIDE_VIEWS_END.fill(n, &[&names]).to_string())
    }

    /// What the toast says.
    pub fn said(&self) -> String {
        let n = self.tabs as u64;
        let mut out = if self.missed.is_empty() {
            let tabs = text::TABS_PIECE.fill(n, &[&n]).to_string();
            text::SIDE_DONE.fill(&[&tabs, &self.name]).to_string()
        } else {
            text::SIDE_PARTLY
                .fill(&[&self.tabs, &self.asked, &self.name, &self.missed_said()])
                .to_string()
        };
        if let Some(views) = self.views_said() {
            out.push_str("; ");
            out.push_str(&views);
        }
        out
    }
}

/// A pane of the session as `join` reads it.
#[derive(Debug, PartialEq, Eq)]
struct Pane<'a> {
    window: u32,
    id: &'a str,
    view: bool,
    active: bool,
    floating: bool,
    name: &'a str,
}

/// What the act reads, in one command list: the session's panes, every session's windows (`w`), every session (`s`). Names last: they may
/// hold a tab.
const PANES: &str = "#{window_id}\t#{pane_id}\t#{@daneel_host}#{@daneel_target}\t#{window_active}\t#{pane_floating_flag}\t#{window_name}";
/// `v` for a view's own session (the agent's `@dnl_agent`, a session option), as Close's `elsewhere` tells them.
const HOLDS: &str = "w\t#{window_id}\t#{session_id}\t#{?#{@dnl_agent},v,}\t#{session_group}";
const SESSIONS: &str = "s\t#{session_id}\t#{?#{@dnl_agent},v,}\t#{session_group}\t#{session_name}";

fn read_args(session: &str) -> [&str; 15] {
    [
        "list-panes",
        "-s",
        "-t",
        session,
        "-F",
        PANES,
        ";",
        "list-windows",
        "-a",
        "-F",
        HOLDS,
        ";",
        "list-sessions",
        "-F",
        SESSIONS,
    ]
}

/// The lines of `read_args`.
#[derive(Debug, Default)]
struct Facts<'a> {
    panes: Vec<Pane<'a>>,
    /// Window, session, whether that session is a view's own, its group.
    holds: Vec<(u32, &'a str, bool, &'a str)>,
    /// Session, whether it is a view's own, its group, its name.
    sessions: Vec<(&'a str, bool, &'a str, &'a str)>,
}

fn facts(listed: &str) -> Facts<'_> {
    let mut f = Facts::default();
    for line in listed.lines() {
        if let Some(rest) = line.strip_prefix("w\t") {
            let mut w = rest.splitn(4, '\t');
            if let (Some(Some(window)), Some(session), Some(view), Some(group)) = (
                w.next()
                    .map(|id| id.strip_prefix('@').and_then(|n| n.parse().ok())),
                w.next(),
                w.next(),
                w.next(),
            ) {
                f.holds.push((window, session, view == "v", group));
            }
        } else if let Some(rest) = line.strip_prefix("s\t") {
            let mut s = rest.splitn(4, '\t');
            if let (Some(id), Some(view), Some(group), Some(name)) =
                (s.next(), s.next(), s.next(), s.next())
            {
                f.sessions.push((id, view == "v", group, name));
            }
        } else if let Some(p) = pane(line) {
            f.panes.push(p);
        }
    }
    f
}

impl Facts<'_> {
    /// The name of another session that holds that window too, not one of `session`'s group, nor a view's own (whose view a join ends:
    /// `viewed`).
    fn elsewhere(&self, session: &str, window: u32) -> Option<&str> {
        let group = self
            .sessions
            .iter()
            .find(|s| s.0 == session)
            .map_or("", |s| s.2);
        self.holds
            .iter()
            .filter(|h| {
                h.0 == window && h.1 != session && !h.2 && (group.is_empty() || h.3 != group)
            })
            .find_map(|h| self.sessions.iter().find(|s| s.0 == h.1).map(|s| s.3))
    }

    /// Whether another machine views that window: a view's own session holds it.
    fn viewed(&self, window: u32) -> bool {
        self.holds.iter().any(|h| h.0 == window && h.2)
    }
}

fn pane(line: &str) -> Option<Pane<'_>> {
    let mut f = line.splitn(6, '\t');
    let window = f.next()?.strip_prefix('@')?.parse().ok()?;
    let id = f.next().filter(|p| p.starts_with('%'))?;
    let view = !f.next()?.is_empty();
    let active = f.next()? == "1";
    let floating = f.next()? == "1";
    Some(Pane {
        window,
        id,
        view,
        active,
        floating,
        name: f.next()?,
    })
}

/// A tab of a join: its window, its panes, its name.
#[derive(Debug, PartialEq, Eq)]
struct Member {
    window: u32,
    panes: Vec<String>,
    name: String,
}

/// The command list of a join, from what `read_args` read, or why it is refused. `show`: the first tab is made the session's current one; so it
/// is where the current one is among those that close.
fn plan(
    f: &Facts,
    session: &str,
    ids: &[u32],
    show: bool,
) -> Result<(Vec<String>, Joined, Vec<Member>), Error> {
    let mut gone = 0usize;
    let mut each: Vec<Vec<&Pane>> = Vec::with_capacity(ids.len());
    for (n, id) in ids.iter().enumerate() {
        let of: Vec<&Pane> = f.panes.iter().filter(|p| p.window == *id).collect();
        let name = of.first().map_or("", |p| p.name);
        if of.is_empty() {
            gone += 1;
        } else if of.iter().any(|p| p.view) {
            return Err(Error::new(
                Code::PaneGone,
                format!(
                    "@{id} shows another machine's pane: a view is not joined, and nothing was done"
                ),
            ));
        } else if n > 0
            && let Some(other) = f.elsewhere(session, *id)
        {
            return Err(Error::new(
                Code::PaneGone,
                format!(
                    "{name} is in session {other} too: it would close there, and nothing was done"
                ),
            ));
        }
        each.push(of);
    }
    if gone > 0 {
        return Err(Error::new(
            Code::PaneGone,
            format!("{gone} of those tabs are not in session {session} any more: nothing was done"),
        ));
    }
    let total: usize = each.iter().map(Vec::len).sum();
    if total > MOST {
        return Err(Error::new(
            Code::TooLarge,
            format!(
                "those tabs hold {total} panes, and side by side holds at most {MOST}: nothing was done"
            ),
        ));
    }
    let (first, rest) = each.split_first().ok_or_else(too_few)?;
    if rest.is_empty() {
        return Err(too_few());
    }
    // tmux cannot split a floating pane: the chain begins after the last tiled one
    let mut last = first
        .iter()
        .rev()
        .find(|p| !p.floating)
        .map(|p| p.id)
        .ok_or_else(|| {
            Error::new(
                Code::PaneGone,
                format!(
                    "{} holds floating panes only, which nothing can be put beside: nothing was done",
                    first.first().map_or("", |p| p.name)
                ),
            )
        })?;
    let window = ids[0];
    let w = format!("@{window}");
    let current_goes = rest.iter().flatten().any(|p| p.active);
    let mut args: Vec<String> = Vec::with_capacity(4 + total * 10);
    if show || current_goes {
        args.extend(["select-window", "-t"].map(str::to_owned));
        args.push(format!("{session}:{w}"));
        args.push(";".to_owned());
    }
    for p in rest.iter().flatten() {
        args.extend(
            [
                "join-pane",
                "-d",
                "-s",
                p.id,
                "-t",
                last,
                ";",
                "select-layout",
                "-t",
                &w,
                "tiled",
                ";",
            ]
            .map(str::to_owned),
        );
        last = p.id;
    }
    // the last `;` goes: AFTER begins with its own
    args.pop();
    args.extend(group::AFTER.map(str::to_owned));
    let members = each
        .iter()
        .zip(ids)
        .map(|(of, id)| Member {
            window: *id,
            panes: of.iter().map(|p| p.id.to_owned()).collect(),
            name: of.first().map_or("", |p| p.name).to_owned(),
        })
        .collect();
    let views_end = ids[1..]
        .iter()
        .zip(&each[1..])
        .filter(|(id, _)| f.viewed(**id))
        .map(|(id, of)| (*id, of.first().map_or("", |p| p.name).to_owned()))
        .collect();
    let joined = Joined {
        name: first.first().map_or("", |p| p.name).to_owned(),
        window,
        tabs: ids.len(),
        asked: ids.len(),
        panes: total,
        missed: Vec::new(),
        views_end,
    };
    Ok((args, joined, members))
}

/// What a list that failed on its way did, read again: the tabs (after the first) whose panes are all in the first's window now, and why each
/// other was not joined. `None`: the first tab is gone itself.
/// `outcome`'s: the tabs wholly joined after the first, the panes in the first's window now, the tabs not joined (or not whole) and why,
/// and whether any pane of them came into the first.
#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    joined: usize,
    panes: usize,
    missed: Vec<(u32, String, Missed)>,
    moved: bool,
}

/// What a list that failed on its way did, read again. A tab is joined when every pane of it that is still there is in the first's window
/// and one is; part of it there is said as such. `None`: the first tab is gone itself.
fn outcome(members: &[Member], again: &Facts) -> Option<Outcome> {
    let (first, rest) = members.split_first()?;
    let into = |id: &String| again.panes.iter().find(|p| p.id == id).map(|p| p.window);
    if !again.panes.iter().any(|p| p.window == first.window) {
        return None;
    }
    let mut joined = 0usize;
    let mut moved = false;
    let mut missed = Vec::new();
    for m in rest {
        let there = m.panes.iter().filter(|p| into(p).is_some()).count();
        let inside = m
            .panes
            .iter()
            .filter(|p| into(p) == Some(first.window))
            .count();
        moved |= inside > 0;
        let why = if there > 0 && inside == there {
            joined += 1;
            continue;
        } else if inside > 0 {
            Missed::Part(inside, m.panes.len())
        } else if there > 0 {
            Missed::NoRoom
        } else {
            Missed::Ended
        };
        missed.push((m.window, m.name.clone(), why));
    }
    let panes = again
        .panes
        .iter()
        .filter(|p| p.window == first.window)
        .count();
    Some(Outcome {
        joined,
        panes,
        missed,
        moved,
    })
}

fn too_few() -> Error {
    Error::new(
        Code::PaneGone,
        "side by side takes 2 to 4 tabs of this machine: nothing was done",
    )
}

/// The names of other sessions that hold those windows too (`Facts::elsewhere`), each with its window: the door says them of the tabs it leaves.
pub fn held_elsewhere(
    config: &Config,
    session: &str,
    ids: &[u32],
) -> Result<Vec<(u32, String)>, Error> {
    let listed = group::tmux(config, &read_args(session))?;
    let f = facts(&listed);
    Ok(ids
        .iter()
        .filter_map(|id| f.elsewhere(session, *id).map(|n| (*id, n.to_owned())))
        .collect())
}

/// The panes of these windows of `session`, in this order, joined into the first's tab. `show`: that tab is made the session's current one.
/// A list that fails on its way is read again: where any pane moved that is said (`Joined::missed`), where none an error says why, never in
/// tmux's words; either way the layout and the saver run, which the failed list stopped before.
pub fn join(config: &Config, session: &str, ids: &[u32], show: bool) -> Result<Joined, Error> {
    let mut seen: Vec<u32> = Vec::with_capacity(ids.len());
    for id in ids {
        if !seen.contains(id) {
            seen.push(*id);
        }
    }
    if seen.len() < 2 {
        return Err(too_few());
    }
    if seen.len() > MOST {
        return Err(Error::new(
            Code::TooLarge,
            format!(
                "{} tabs, and side by side takes at most {MOST}: nothing was done",
                seen.len()
            ),
        ));
    }
    let listed = group::tmux(config, &read_args(session))?;
    let (args, joined, members) = plan(&facts(&listed), session, &seen, show)?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match group::tmux(config, &args) {
        Ok(_) => Ok(joined),
        Err(e) if e.code == Code::PaneGone => {
            let again = group::tmux(config, &read_args(session));
            // harmless where nothing changed
            let _ = group::tmux(config, &group::AFTER[1..]);
            match again {
                Ok(again) => settled(joined, &members, &facts(&again)),
                Err(_) => Err(Error::new(
                    Code::PaneGone,
                    "side by side stopped on its way, and tmux did not say again what it holds: some of those tabs may be joined",
                )),
            }
        }
        Err(e) => Err(e),
    }
}

/// `join`'s end after a list that failed on its way, from what was read again (the layout and the saver run by `join`).
fn settled(joined: Joined, members: &[Member], again: &Facts) -> Result<Joined, Error> {
    let Outcome {
        joined: n,
        panes,
        missed,
        moved,
    } = outcome(members, again).ok_or_else(|| {
        Error::new(
            Code::PaneGone,
            format!("{} ended meanwhile: nothing was joined", joined.name),
        )
    })?;
    let mut partly = Joined {
        tabs: 1 + n,
        panes,
        missed,
        ..joined
    };
    // a view ends with its window only: a tab not whole keeps its window and its view
    let kept: Vec<u32> = partly.missed.iter().map(|m| m.0).collect();
    partly.views_end.retain(|v| !kept.contains(&v.0));
    if !moved {
        return Err(Error::new(
            Code::PaneGone,
            format!("nothing was joined: {}", partly.missed_said()),
        ));
    }
    Ok(partly)
}

/// The windows of `session` that another session holds too (`Facts::elsewhere`: not one of its group, nor a view's own): the bar menu's
/// `Tab::linked`, where `window_linked_sessions` alone counts a view's session too.
pub fn linked(config: &Config, session: &str) -> Result<Vec<u32>, Error> {
    let listed = group::tmux(config, &read_args(session))?;
    let f = facts(&listed);
    let mut out: Vec<u32> = Vec::new();
    for h in &f.holds {
        if h.1 == session && !out.contains(&h.0) && f.elsewhere(session, h.0).is_some() {
            out.push(h.0);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(id: u32, machine: &str, panes: u32) -> Tab {
        Tab {
            id,
            index: id,
            name: format!("t{id}"),
            machine: machine.to_owned(),
            panes,
            ..Tab::default()
        }
    }

    fn ruled(tabs: &[Tab], far: usize) -> Result<Vec<u32>, String> {
        let targets: Vec<&Tab> = tabs.iter().collect();
        match rule(&targets, far) {
            Rule::Joins(own) => Ok(own.iter().map(|t| t.id).collect()),
            Rule::Dim(why) => Err(why),
            Rule::Absent => Err("absent".to_owned()),
        }
    }

    #[test]
    fn two_to_four_of_this_machine_are_joined_and_no_more() {
        let local = |n: u32| (1..=n).map(|id| tab(id, "", 1)).collect::<Vec<_>>();
        assert_eq!(ruled(&local(1), 0), Err("absent".to_owned()));
        assert_eq!(ruled(&local(2), 0), Ok(vec![1, 2]));
        assert_eq!(ruled(&local(4), 0), Ok(vec![1, 2, 3, 4]));
        assert_eq!(ruled(&local(5), 0), Err("5 tabs, at most 4".to_owned()));
        // a view is left out, and said where it leaves fewer than two
        let mut with_view = local(3);
        with_view.push(tab(9, "host-b", 1));
        assert_eq!(ruled(&with_view, 0), Ok(vec![1, 2, 3]));
        let one_and_view = [tab(1, "", 1), tab(9, "host-b", 1)];
        assert_eq!(
            ruled(&one_and_view, 0),
            Err("this machine's tabs only".to_owned())
        );
        // another machine's session the same
        assert_eq!(
            ruled(&local(1), 1),
            Err("this machine's tabs only".to_owned())
        );
        assert_eq!(ruled(&local(2), 3), Ok(vec![1, 2]));
        assert_eq!(ruled(&[], 2), Err("this machine's tabs only".to_owned()));
        // the tabs' own splits count against the four
        let split = [tab(1, "", 2), tab(2, "", 2)];
        assert_eq!(ruled(&split, 0), Ok(vec![1, 2]));
        let over = [tab(1, "", 3), tab(2, "", 2)];
        assert_eq!(ruled(&over, 0), Err("5 panes, at most 4".to_owned()));
        // a view's panes are not counted: it is not joined
        let view_split = [tab(1, "", 2), tab(2, "", 2), tab(9, "host-b", 3)];
        assert_eq!(ruled(&view_split, 0), Ok(vec![1, 2]));
    }

    #[test]
    fn a_tab_another_session_holds_is_counted_out() {
        let mut tabs = vec![tab(1, "", 1), tab(2, "", 1), tab(3, "", 1)];
        tabs[1].linked = true;
        assert_eq!(ruled(&tabs, 0), Ok(vec![1, 3]));
        tabs[2].linked = true;
        assert_eq!(ruled(&tabs, 0), Err("in another session too".to_owned()));
        // a view and a linked one: the view's reason is not the one
        let mixed = [tab(1, "", 1), tab(9, "host-b", 1)];
        assert_eq!(ruled(&mixed, 0), Err("this machine's tabs only".to_owned()));
    }

    /// zulu alpha bravo(2 panes, current) charlie delta(a view) echo(a tiled and a floating pane), foxtrot linked into session $1 (other),
    /// golf in session $2 too, which is of $0's group, hotel viewed from another machine (in the view's session $3, `@dnl_agent`).
    const LISTED: &str = "@0\t%0\t\t0\t0\tzulu\n@1\t%1\t\t0\t0\talpha\n@2\t%2\t\t1\t0\tbravo\n@2\t%5\t\t1\t0\tbravo\n@3\t%3\t\t0\t0\tcharlie\n@4\t%4\thost-b/1-2/3\t0\t0\tdelta\n@5\t%6\t\t0\t0\techo\n@5\t%7\t\t0\t1\techo\n@6\t%8\t\t0\t0\tfoxtrot\n@7\t%9\t\t0\t0\tgolf\n@8\t%10\t\t0\t0\thotel\nw\t@0\t$0\t\tg\nw\t@6\t$0\t\tg\nw\t@6\t$1\t\t\nw\t@7\t$0\t\tg\nw\t@7\t$2\t\tg\nw\t@8\t$0\t\tg\nw\t@8\t$3\tv\t\ns\t$0\t\tg\tmain\ns\t$1\t\t\tother\ns\t$2\t\tg\tmain-2\ns\t$3\tv\t\t_dnl_7";

    fn planned(ids: &[u32], show: bool) -> Result<(String, Joined), Error> {
        let f = facts(LISTED);
        plan(&f, "$0", ids, show).map(|(a, j, _)| (a.join(" "), j))
    }

    #[test]
    fn a_join_chains_each_pane_after_the_last_and_tiles_after_each() {
        let (args, joined) = planned(&[1, 2, 3], false).expect("a plan");
        // bravo is current and goes: alpha is selected first
        let head = "select-window -t $0:@1 ; join-pane -d -s %2 -t %1 ; select-layout -t @1 tiled ; join-pane -d -s %5 -t %2 ; select-layout -t @1 tiled ; join-pane -d -s %3 -t %5 ; select-layout -t @1 tiled ; if-shell";
        assert!(args.starts_with(head), "{args}");
        assert!(args.ends_with("run-shell -b \"#{@daneel_save}\""), "{args}");
        assert_eq!(
            joined,
            Joined {
                name: "alpha".to_owned(),
                window: 1,
                tabs: 3,
                asked: 3,
                panes: 4,
                missed: Vec::new(),
                views_end: Vec::new(),
            }
        );
        // nothing current goes, and not shown: no select
        let (args, _) = planned(&[3, 1], false).expect("a plan");
        assert!(
            args.starts_with("join-pane -d -s %1 -t %3 ; select-layout -t @3 tiled ; if-shell"),
            "{args}"
        );
        let (args, _) = planned(&[3, 1], true).expect("a plan");
        assert!(
            args.starts_with("select-window -t $0:@3 ; join-pane"),
            "{args}"
        );
    }

    /// A first tab with a floating pane: the chain begins after its last tiled one (a join onto the floating one fails, lab); a floating pane
    /// of another tab is joined as any.
    #[test]
    fn a_join_begins_after_the_first_tabs_last_tiled_pane() {
        let (args, joined) = planned(&[5, 1], false).expect("a plan");
        assert!(
            args.starts_with("join-pane -d -s %1 -t %6 ; select-layout -t @5 tiled ; if-shell"),
            "{args}"
        );
        assert_eq!(joined.panes, 3);
        let (args, _) = planned(&[1, 5], false).expect("a plan");
        assert!(
            args.starts_with(
                "join-pane -d -s %6 -t %1 ; select-layout -t @1 tiled ; join-pane -d -s %7 -t %6 ;"
            ),
            "{args}"
        );
        let floating_only = "@1\t%1\t\t0\t1\talpha\n@3\t%3\t\t0\t0\tcharlie";
        let e = plan(&facts(floating_only), "$0", &[1, 3], false).expect_err("refused");
        assert_eq!(e.code, Code::PaneGone);
        assert!(
            e.message.contains("alpha holds floating panes only"),
            "{e:?}"
        );
    }

    /// A tab another session holds (not one of the same group) is refused after the first: it would close there; the first stays, so it may.
    #[test]
    fn a_join_refuses_a_tab_another_session_holds() {
        let e = planned(&[1, 6], false).expect_err("linked");
        assert_eq!(e.code, Code::PaneGone);
        assert!(
            e.message
                .starts_with("foxtrot is in session other too: it would close there"),
            "{e:?}"
        );
        // the same group's session is the same bar
        assert!(planned(&[1, 7], false).is_ok());
        assert!(planned(&[6, 1], false).is_ok());
        let f = facts(LISTED);
        assert_eq!(f.elsewhere("$0", 6), Some("other"));
        assert_eq!(f.elsewhere("$0", 7), None);
        assert_eq!(f.elsewhere("$1", 6), Some("main"));
    }

    #[test]
    fn a_join_refuses_a_view_a_gone_tab_one_tab_and_more_than_four_panes() {
        let why =
            |r: Result<(String, Joined), Error>| r.map(|_| ()).map_err(|e| (e.code, e.message));
        let view = why(planned(&[1, 4], false)).expect_err("a view");
        assert_eq!(view.0, Code::PaneGone);
        assert!(
            view.1.contains("@4 shows another machine's pane"),
            "{view:?}"
        );
        let gone = why(planned(&[1, 70], false)).expect_err("gone");
        assert_eq!(gone.0, Code::PaneGone);
        assert!(
            gone.1.starts_with("1 of those tabs are not in session $0"),
            "{gone:?}"
        );
        let many = why(planned(&[0, 1, 2, 3], false)).expect_err("five panes");
        assert_eq!(many.0, Code::TooLarge);
        assert!(many.1.contains("hold 5 panes"), "{many:?}");
        let one = why(planned(&[1], false)).expect_err("one tab");
        assert_eq!(one.0, Code::PaneGone);
        assert!(one.1.starts_with("side by side takes 2 to 4"), "{one:?}");
        // a line that is not a pane is no pane, not a crash
        assert_eq!(pane("@x\t%1\t\t0\t0\tn"), None);
        assert_eq!(pane("@1\tx\t\t0\t0\tn"), None);
        assert_eq!(
            pane("@1\t%1\t\t1\t1\ta\tb").map(|p| (p.active, p.floating, p.name)),
            Some((true, true, "a\tb"))
        );
    }

    /// A list that failed on its way, read again: what is in the first tab now is joined, a pane still elsewhere had no room, one nowhere
    /// ended; with none joined, or the first tab gone, an error says so.
    #[test]
    fn a_list_that_failed_on_its_way_is_said_as_what_it_joined() {
        let f = facts(LISTED);
        let (_, joined, members) = plan(&f, "$0", &[1, 2, 3], false).expect("a plan");
        // bravo's two in alpha, charlie's pane gone
        let again = facts(
            "@1\t%1\t\t0\t0\talpha\n@1\t%2\t\t0\t0\talpha\n@1\t%5\t\t0\t0\talpha\n@0\t%0\t\t0\t0\tzulu",
        );
        let o = outcome(&members, &again).expect("alpha is there");
        assert_eq!((o.joined, o.panes, o.moved), (1, 3, true));
        assert_eq!(o.missed, [(3, "charlie".to_owned(), Missed::Ended)]);
        let partly = settled(
            Joined {
                missed: Vec::new(),
                ..joined
            },
            &members,
            &again,
        )
        .expect("bravo joined");
        assert_eq!(
            partly.said(),
            "2 of 3 side by side in alpha; charlie: it ended meanwhile"
        );
        // one of bravo's two in alpha, its other ended: bravo is joined; charlie still in its own
        let (_, joined, members) = plan(&f, "$0", &[1, 2, 3], false).expect("a plan");
        let again = facts("@1\t%1\t\t0\t0\talpha\n@1\t%2\t\t0\t0\talpha\n@3\t%3\t\t0\t0\tcharlie");
        let o = outcome(&members, &again).expect("alpha is there");
        assert_eq!(o.joined, 1);
        assert_eq!(o.missed, [(3, "charlie".to_owned(), Missed::NoRoom)]);
        // half of bravo in, its other still in bravo, charlie in its own: bravo is said as half joined, and something moved
        let again = facts(
            "@1\t%1\t\t0\t0\talpha\n@1\t%2\t\t0\t0\talpha\n@2\t%5\t\t0\t0\tbravo\n@3\t%3\t\t0\t0\tcharlie",
        );
        let o = outcome(&members, &again).expect("alpha is there");
        assert_eq!((o.joined, o.moved), (0, true));
        assert_eq!(
            o.missed,
            [
                (2, "bravo".to_owned(), Missed::Part(1, 2)),
                (3, "charlie".to_owned(), Missed::NoRoom)
            ]
        );
        let partly = settled(joined, &members, &again).expect("a pane moved: no refusal");
        assert_eq!(
            partly.said(),
            "1 of 3 side by side in alpha; bravo: 1 of 2 panes; charlie: no room for it"
        );
        // nothing moved: refused, in Daneel's words
        let (_, joined, members) = plan(&f, "$0", &[1, 3], false).expect("a plan");
        let again = facts("@1\t%1\t\t0\t0\talpha\n@3\t%3\t\t0\t0\tcharlie");
        let e = settled(joined, &members, &again).expect_err("nothing moved");
        assert_eq!(e.code, Code::PaneGone);
        assert_eq!(e.message, "nothing was joined: charlie: no room for it");
        // alpha itself gone
        assert_eq!(outcome(&members, &facts("@3\t%3\t\t0\t0\tcharlie")), None);
    }

    /// A tab viewed from another machine (its window in a view's own session, `@dnl_agent`) is no tab of another session: it is joined, and
    /// the toast says that view ends; not where it is the first, which stays, nor where it was not wholly joined.
    #[test]
    fn a_tab_viewed_from_another_machine_is_joined_and_its_view_is_said_to_end() {
        let f = facts(LISTED);
        assert_eq!(f.elsewhere("$0", 8), None);
        assert!(f.viewed(8) && !f.viewed(6));
        let (_, joined) = planned(&[1, 8], false).expect("a plan");
        assert_eq!(joined.views_end, [(8, "hotel".to_owned())]);
        assert_eq!(
            joined.said(),
            "2 tabs side by side in alpha; the view of hotel from another machine ends"
        );
        let (_, first) = planned(&[8, 1], false).expect("a plan");
        assert!(first.views_end.is_empty());
        // stopped before hotel moved: its view stays, and nothing is said of it
        let (_, joined, members) = plan(&f, "$0", &[1, 3, 8], false).expect("a plan");
        let again = facts("@1\t%1\t\t0\t0\talpha\n@1\t%3\t\t0\t0\talpha\n@8\t%10\t\t0\t0\thotel");
        let partly = settled(joined, &members, &again).expect("charlie joined");
        assert!(partly.views_end.is_empty(), "{partly:?}");
        assert_eq!(
            partly.said(),
            "2 of 3 side by side in alpha; hotel: no room for it"
        );
    }
}
