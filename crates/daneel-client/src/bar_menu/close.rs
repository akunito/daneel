//! Close… and Restart… over a selection or a group: one question, then the tabs it counted, one after the other. They do what the tab
//! menu's Kill (or Close view) and Respawn do (nix/tmux/bar.nix), always ask, and touch no tab but the question's: its answer carries their
//! window ids, each with the panes it had then. Who works or asks is as it was when the question opened: a tab that began since is acted on.
//!
//! The question takes no mouse (no `-M`, so a click only closes it) and opens at the client's centre: Close… is a menu's last line, and a
//! question there took its second click for a yes (3.8a menu.c: a release chooses the line under the pointer), and one motion over the yes
//! line let a later Enter take it. Without a mouse tmux highlights the first answer, Keep them; the other needs `y` (or an arrow and Enter).
//! Keys only, then: the mouse closes the question, a mere motion too where the terminal reports it (menu.c, MENU_NOMOUSE).
//!
//! Where the session ends with its last tab, the toast about skipped tabs goes with the client: the question says the end before.

use super::{Entry, Menu, Reach, Tab, client, item, read, run, tmux};
use crate::own::VIEW_PANE;
use daneel_core::config::Config;
use daneel_core::{Code, Error};
use daneel_i18n::menus as text;

/// How many names a question lists before "and N more".
const NAMES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Close,
    Restart,
}

impl Act {
    fn word(self) -> &'static str {
        match self {
            Act::Close => "close",
            Act::Restart => "restart",
        }
    }

    fn of(word: &str) -> Option<Act> {
        [Act::Close, Act::Restart]
            .into_iter()
            .find(|a| a.word() == word)
    }
}

/// A pane of the session.
#[derive(Debug, PartialEq, Eq)]
pub struct Pane {
    pub window: u32,
    pub id: u32,
    /// The view of another machine's pane.
    pub view: bool,
    /// An agent is in it: it said a state, or its program is in front (bar.nix's `runs`).
    pub agent: bool,
    pub works: bool,
    pub asks: bool,
}

/// One line of `panes`' list.
fn pane(line: &str) -> Option<Pane> {
    let mut f = line.splitn(5, '|');
    let window = f.next()?.strip_prefix('@')?.parse().ok()?;
    let id = f.next()?.strip_prefix('%')?.parse().ok()?;
    let view = f.next()? == "1";
    let claude = f.next()?;
    let program = f.next()?;
    Some(Pane {
        window,
        id,
        view,
        agent: !claude.is_empty() || program == "claude" || program == "opencode",
        works: claude == "working" || claude == "busy",
        asks: claude == "ask" || claude.starts_with("blocked"),
    })
}

fn panes(config: &Config, session: &str) -> Result<Vec<Pane>, Error> {
    // the program last: a name may hold the `|`
    let format =
        format!("#{{window_id}}|#{{pane_id}}|{VIEW_PANE}|#{{@claude}}|#{{pane_current_command}}");
    let listed = tmux(config, &["list-panes", "-s", "-t", session, "-F", &format])?;
    Ok(listed.lines().filter_map(pane).collect())
}

/// `@3/4,7`: a tab of the question and its panes then.
fn token(window: u32, panes: &[Pane]) -> String {
    let ids: Vec<String> = panes
        .iter()
        .filter(|p| p.window == window)
        .map(|p| p.id.to_string())
        .collect();
    format!("@{window}/{}", ids.join(","))
}

fn parse(token: &str) -> Option<(u32, Vec<u32>)> {
    let (window, panes) = token.strip_prefix('@')?.split_once('/')?;
    let panes = panes
        .split(',')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    Some((window.parse().ok()?, panes))
}

/// `name` in `room` columns, a … where it is cut.
fn cut(name: &str, room: usize) -> String {
    if daneel_term::columns(name) <= room {
        return name.to_owned();
    }
    let mut out = String::new();
    let mut left = room.saturating_sub(1);
    let mut one = [0u8; 4];
    for c in name.chars() {
        let columns = daneel_term::columns(c.encode_utf8(&mut one));
        if columns > left {
            break;
        }
        out.push(c);
        left -= columns;
    }
    out.push('…');
    out
}

/// What the question is over.
pub struct Ask<'a> {
    pub act: Act,
    /// The group that the menu was of.
    pub group: Option<&'a str>,
    /// The tabs of the menu that asked, in the bar's order.
    pub targets: &'a [&'a Tab],
    pub panes: &'a [Pane],
    /// The session's windows that another session has too.
    pub elsewhere: &'a [u32],
    /// The client's: rows a menu may use, and columns.
    pub rows: usize,
    pub width: usize,
}

/// The question; `None` where it would be over no tab.
pub fn question(a: &Ask, r: &Reach) -> Option<Menu> {
    let view = |t: &Tab| a.panes.iter().any(|p| p.window == t.id && p.view);
    // Restart is what Respawn does, which a view's tab does not have
    let counted: Vec<&Tab> = a
        .targets
        .iter()
        .copied()
        .filter(|t| a.act == Act::Close || !view(t))
        .collect();
    if counted.is_empty() {
        return None;
    }
    let n = counted.len() as u64;
    let many = text::TABS_PIECE.fill(n, &[&n]).to_string();
    // borders, their blanks and a margin
    let room = a.width.saturating_sub(6).max(4);
    let title = match (a.act, a.group) {
        (Act::Close, None) => text::CLOSE_ASK.fill(&[&many]).to_string(),
        (Act::Restart, None) => text::RESTART_ASK.fill(&[&many]).to_string(),
        (Act::Close, Some(g)) => text::CLOSE_GROUP_ASK.fill(&[&many, &g]).to_string(),
        (Act::Restart, Some(g)) => text::RESTART_GROUP_ASK.fill(&[&many, &g]).to_string(),
    };
    let has = |t: &Tab, f: fn(&Pane) -> bool| a.panes.iter().any(|p| p.window == t.id && f(p));
    // one count a tab, asking before working; the tab's own state is what a view's pill shows
    let asking = counted
        .iter()
        .filter(|t| t.state == "ask" || has(t, |p| p.asks))
        .count();
    let working = counted
        .iter()
        .filter(|t| {
            !(t.state == "ask" || has(t, |p| p.asks)) && (t.state == "busy" || has(t, |p| p.works))
        })
        .count();
    let mut facts = Vec::with_capacity(5);
    facts.push(if asking + working == 0 {
        text::NONE_BUSY.get().to_owned()
    } else {
        text::BUSY_COUNTS.fill(&[&working, &asking]).to_string()
    });
    let mut windows: Vec<u32> = a.panes.iter().map(|p| p.window).collect();
    windows.dedup();
    let panes_of = |w: u32| a.panes.iter().filter(|p| p.window == w).count();
    // a view's Close takes its pane only: what was split off beside it keeps the tab, and so the session
    if a.act == Act::Close
        && windows.iter().all(|w| {
            counted
                .iter()
                .any(|t| t.id == *w && !(view(t) && panes_of(*w) > 1))
        })
    {
        facts.push(text::SESSION_ENDS.get().to_owned());
    }
    // a restart leaves a tab its first pane only, as Respawn does
    if a.act == Act::Restart {
        let beside: usize = counted
            .iter()
            .map(|t| panes_of(t.id).saturating_sub(1))
            .sum();
        if beside > 0 {
            facts.push(
                text::PANES_BESIDE
                    .fill(beside as u64, &[&beside])
                    .to_string(),
            );
        }
        // the first pane is the one that is kept (`one`): an agent only in another one is not started again
        let lost = counted
            .iter()
            .filter(|t| {
                let mut of = a.panes.iter().filter(|p| p.window == t.id);
                of.next().is_some_and(|first| !first.agent) && of.any(|p| p.agent)
            })
            .count();
        if lost > 0 {
            facts.push(
                text::AGENT_NOT_FIRST
                    .fill(lost as u64, &[&lost])
                    .to_string(),
            );
        }
    }
    let linked = counted
        .iter()
        .filter(|t| a.elsewhere.contains(&t.id))
        .count();
    if linked > 0 {
        facts.push(text::LINKED.fill(linked as u64, &[&linked]).to_string());
    }
    let views = (a.targets.len() - counted.len()) as u64;
    if views > 0 {
        facts.push(text::VIEWS_STAY.fill(views, &[&views]).to_string());
    }
    // a menu taller than its client is not drawn: the names give way (the title has the number). Borders, the rule, the two answers
    let free = a.rows.saturating_sub(facts.len() + 5);
    let mut names = counted.len().min(NAMES).min(free);
    if names < counted.len() && names == free {
        names = names.saturating_sub(1);
    }
    // a greyed line runs nothing
    let line = |label: String| Entry::Item {
        label: cut(&label, room),
        key: "",
        run: r.run(&["keep"], &[]),
        grey: true,
        unbuilt: false,
    };
    let mut entries: Vec<Entry> = counted[..names]
        .iter()
        .map(|t| line(t.name.clone()))
        .collect();
    if names > 0 && names < counted.len() {
        entries.push(line(
            text::AND_MORE.fill(&[&(counted.len() - names)]).to_string(),
        ));
    }
    entries.extend(facts.into_iter().map(line));
    entries.push(Entry::Line);
    let tokens: Vec<String> = counted.iter().map(|t| token(t.id, a.panes)).collect();
    let words: Vec<&str> = [a.act.word(), r.session]
        .into_iter()
        .chain(tokens.iter().map(String::as_str))
        .collect();
    // first of what can be chosen: Enter takes this one or nothing
    entries.push(item(
        text::KEEP_THEM.get().to_owned(),
        "n",
        r.run(&["keep"], &[]),
    ));
    let yes = match a.act {
        Act::Close => &text::CLOSE_YES,
        Act::Restart => &text::RESTART_YES,
    };
    entries.push(item(
        yes.fill(&[&many]).to_string(),
        "y",
        r.run(&words, &[]),
    ));
    Some(Menu {
        title: cut(&title, room),
        entries,
    })
}

/// The session's windows that another session has too: a Kill takes them from there as well. A view's own session is not one: the agent
/// marks those (`@dnl_agent`), and a name proves nothing.
fn elsewhere(config: &Config, session: &str) -> Result<Vec<u32>, Error> {
    let format = "#{window_id} #{session_id} #{?#{@dnl_agent},v,}";
    let listed = tmux(config, &["list-windows", "-a", "-F", format])?;
    Ok(listed.lines().filter_map(|l| other(l, session)).collect())
}

/// The window of that line, where its session is another one.
fn other(line: &str, session: &str) -> Option<u32> {
    let mut f = line.splitn(3, ' ');
    let window = f.next()?;
    let (id, view) = (f.next()?, f.next()?);
    (id != session && view.is_empty()).then(|| super::number(window))?
}

/// The question's argv: at the client's centre, and no mouse (the module's doc).
fn keyboard_only(argv: &mut Vec<String>) {
    // the flags come first, before the title and its items
    if let Some(y) = argv.iter().position(|a| a == "-y") {
        "C".clone_into(&mut argv[y + 1]);
    }
    for flag in ["-O", "-M"] {
        if argv.get(1).is_some_and(|a| a == flag) {
            argv.remove(1);
        }
    }
}

/// Opens the question of Close… (`what` = `close`) or Restart…: over the group that `member` is in, else over what the client has chosen.
/// The tabs are read here, and the question's count is of these: its answer touches no other.
pub fn open_ask(
    config: &Config,
    client_name: &str,
    what: &str,
    session: &str,
    x: &str,
    member: Option<&str>,
    program: &str,
) -> Result<(), Error> {
    let act =
        Act::of(what).ok_or_else(|| Error::new(Code::Usage, "bar-menu ask close|restart …"))?;
    let c = client(config, client_name)?;
    let tabs = read(config, session)?;
    let member = member.and_then(super::number);
    let group = tabs
        .iter()
        .find(|t| Some(t.id) == member)
        .and_then(|t| t.group.as_deref());
    let targets: Vec<&Tab> = if member.is_some() {
        // the group went since its menu: nothing
        tabs.iter()
            .filter(|t| group.is_some() && t.group.as_deref() == group)
            .collect()
    } else {
        let chosen: Vec<u32> = crate::select::chosen(client_name, session)?
            .iter()
            .filter_map(|w| super::number(w))
            .collect();
        tabs.iter().filter(|t| chosen.contains(&t.id)).collect()
    };
    let panes = panes(config, session)?;
    let r = Reach {
        program,
        session,
        x,
    };
    let elsewhere = elsewhere(config, session)?;
    let ask = Ask {
        act,
        group,
        targets: &targets,
        panes: &panes,
        elsewhere: &elsewhere,
        rows: c.height as usize,
        width: c.width,
    };
    let Some(mut m) = question(&ask, &r) else {
        return Ok(());
    };
    // a menu taller than its client is not drawn: its rule goes first
    if m.entries.len() + 2 > c.height as usize {
        m.entries.retain(|e| !matches!(e, Entry::Line));
    }
    let mut argv = m.argv_for(c.name, "C", &c.pane, c.height);
    keyboard_only(&mut argv);
    run(config, argv)
}

/// The question's order (the bar's), the tab the client is on last: closing it first would move the client under the person's eyes.
pub fn order<'a>(tokens: &[&'a str], current: Option<u32>) -> Vec<&'a str> {
    let mut out = tokens.to_vec();
    out.sort_by_key(|t| parse(t).map(|p| p.0) == current);
    out
}

/// May the tab still be acted on: it is in the session, with no pane that the question did not have.
fn still(now: &[Pane], window: u32, asked: &[u32]) -> Result<(), &'static daneel_i18n::T> {
    let mut any = false;
    for p in now.iter().filter(|p| p.window == window) {
        if !asked.contains(&p.id) {
            return Err(&text::PANE_CAME);
        }
        any = true;
    }
    if any { Ok(()) } else { Err(&text::HAD_CLOSED) }
}

fn one(config: &Config, act: Act, session: &str, token: &str) -> Result<(), Error> {
    let (window, asked) =
        parse(token).ok_or_else(|| Error::new(Code::Usage, "bar-menu: not a tab of a question"))?;
    // read anew for each: the ones before took their time
    let now = panes(config, session)?;
    still(&now, window, &asked).map_err(|why| Error::new(Code::PaneGone, why.get().to_owned()))?;
    let target = format!("{session}:@{window}");
    match act {
        Act::Close => match now.iter().find(|p| p.window == window && p.view) {
            // as the tab menu's Close view: the view ends there first, and what somebody split off beside it stays
            Some(view) => crate::own::close_view_pane(config, &format!("%{}", view.id))
                .map(|_| ())
                .map_err(|m| Error::new(Code::Unknown, m)),
            None => tmux(config, &["kill-window", "-t", &target]).map(|_| ()),
        },
        // never respawn-window: on a looked-at tab of two panes or more 3.8a's `respawn-window -k` ends the whole server (its issue 5757,
        // 5 of 5 on bare lab servers; nix/tmux-patches 0006 repairs it, and Daneel runs
        // on a stock 3.8a too). The same by panes: all but the first go, then that one starts again
        Act::Restart => {
            // The pane kept is the tab's first in its list, respawn-window's (and bar.nix `firstPane`'s), taken from the list just read and
            // targeted by its id, which no other pane gets: nothing here names the window, as a format asked of `$S:@W` for a window that
            // is gone answers with the current window's, and `set-option -w` succeeds on it (measured on 3.8a)
            let first = now.iter().find(|p| p.window == window);
            let kept = first.filter(|p| asked.contains(&p.id)).map(|p| p.id);
            let kept =
                kept.ok_or_else(|| Error::new(Code::PaneGone, text::HAD_CLOSED.get().to_owned()))?;
            let kept = format!("%{kept}");
            tmux(
                config,
                &[
                    "kill-pane",
                    "-a",
                    "-t",
                    &kept,
                    ";",
                    "respawn-pane",
                    "-k",
                    "-t",
                    &kept,
                    ";",
                    "set-option",
                    "-w",
                    "-t",
                    &kept,
                    "pane-border-status",
                    "off",
                ],
            )
            .map(|_| ())
        }
    }
}

/// The question's yes: each of its tabs, whatever the ones before came to; where some were not, the error says how many and why.
pub fn act(
    config: &Config,
    client_name: &str,
    what: &str,
    session: &str,
    tokens: &[&str],
) -> Result<(), Error> {
    let act = Act::of(what).ok_or_else(|| Error::new(Code::Usage, "bar-menu close|restart …"))?;
    let current = tmux(
        config,
        &["display-message", "-p", "-c", client_name, "#{window_id}"],
    )?;
    let current = super::number(current.trim_end());
    let (mut done, mut not, mut first) = (0u32, 0u32, None);
    for token in order(tokens, current) {
        match one(config, act, session, token) {
            Ok(()) => done += 1,
            Err(e) => {
                not += 1;
                first.get_or_insert(e);
            }
        }
    }
    let Some(e) = first else {
        return Ok(());
    };
    let counted = match act {
        Act::Close => &text::CLOSED_SOME,
        Act::Restart => &text::RESTARTED_SOME,
    };
    Err(Error::new(
        e.code,
        counted.fill(&[&done, &not, &e.message]).to_string(),
    ))
}

#[cfg(test)]
#[path = "close_tests.rs"]
mod tests;
