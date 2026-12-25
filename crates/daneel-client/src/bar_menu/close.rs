//! Close… and Restart… over a tab (its menu), a selection or a group: one kind of question, then the tabs it counted, one after the other.
//! They do what Kill (or Close view) and Respawn did (nix/tmux/bar.nix, which still acts at once on a tab that loses nothing). The question
//! names no tab but its own: its answer carries their window ids, each with the panes it had then and the other sessions it was in, and the
//! server they are ids of. Who works or asks is as it was when the question opened: a tab that began since is acted on. What would go unsaid
//! is checked at the yes, and the last look and the act are one tmux call (`guarded`; not for a view's Close, where the view ends there
//! first).
//!
//! It opens at the window's centre, or clear of the rows where the pointer may be (`place`), without `-O` (a line is chosen as the button comes up, so a held
//! press chooses nothing), and takes keys and the mouse (`MOUSE`).

use super::{Entry, Menu, Reach, Tab, client, item, read, run, tmux};
use crate::line::{Checked, TmuxLine};
use crate::own::VIEW_PANE;
use daneel_core::config::Config;
use daneel_core::theme;
use daneel_core::{Code, Error};
use daneel_i18n::menus as text;
use std::fmt::Write as _;

/// How many names, and panes of one tab, a question lists before "and N more".
const NAMES: usize = 8;

/// The rows above a bottom status line where the pointer may be as the question opens: the parent menu's Restart… and Close… are its last
/// lines, or one or two above them. The question ends above these rows, where it can, so that a second press finds no line of it.
const PARENT_ROWS: u32 = 4;
/// The same under a top status line, where the parent hangs from it: the tallest parent whole, a grouped tab's menu.
const PARENT_DOWN: u32 = 22;

/// Whether the question takes the mouse; the one place that says so. tmux 3.8a marks a menu's starting line (`-C`) only where the menu has
/// no mouse (menu.c menu_display): with it nothing is marked, and Enter on the question as it opens closes it and does nothing. Without it
/// `Keep` is marked and keys alone answer.
const MOUSE: bool = true;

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
    pub done: bool,
    /// What the question says runs there, as bar.nix's `runs` does: the program ("agent" for one behind a shell), and an agent's state.
    pub runs: String,
}

/// The server that ids are of, as views name it (own.rs): `@N`, `%N` and `$N` begin again on a new one.
const SERVER: &str = "#{pid}-#{start_time}";

fn server(config: &Config) -> Result<String, Error> {
    let got = tmux(config, &["display-message", "-p", SERVER])?;
    Ok(got.trim_end().to_owned())
}

/// One line of `panes`' list.
fn pane(line: &str) -> Option<Pane> {
    let mut f = line.splitn(5, '|');
    let window = f.next()?.strip_prefix('@')?.parse().ok()?;
    let id = f.next()?.strip_prefix('%')?.parse().ok()?;
    let view = f.next()? == "1";
    let claude = f.next()?;
    let program = f.next()?;
    let known = program == "claude" || program == "opencode";
    let by = if claude.is_empty() || known {
        program
    } else {
        "agent"
    };
    let asks = claude == "ask" || claude.starts_with("blocked");
    let works = claude == "working" || claude == "busy";
    let does = match claude {
        "" => None,
        _ if asks => Some(&text::PANE_ASKS),
        _ if works => Some(&text::PANE_WORKS),
        "done" => Some(&text::PANE_DONE),
        "error" => Some(&text::PANE_ERROR),
        _ => Some(&text::PANE_IDLE),
    };
    let runs = match does {
        Some(does) => format!("{by} {}", does.get()),
        None => by.to_owned(),
    };
    Some(Pane {
        window,
        id,
        view,
        agent: !claude.is_empty() || known,
        works,
        asks,
        done: claude == "done",
        runs,
    })
}

fn panes(config: &Config, session: &str) -> Result<Vec<Pane>, Error> {
    // the program last: a name may hold the `|`
    let format =
        format!("#{{window_id}}|#{{pane_id}}|{VIEW_PANE}|#{{@claude}}|#{{pane_current_command}}");
    let listed = tmux(config, &["list-panes", "-s", "-t", session, "-F", &format])?;
    Ok(listed.lines().filter_map(pane).collect())
}

/// `@3/4,7`: a tab of the question and its panes then. `@3/4,7/1,2`: and the other sessions that had it.
fn token(window: u32, panes: &[Pane], elsewhere: &[(u32, u32)]) -> String {
    let ids: Vec<String> = panes
        .iter()
        .filter(|p| p.window == window)
        .map(|p| p.id.to_string())
        .collect();
    let mut out = format!("@{window}/{}", ids.join(","));
    let mut sep = '/';
    for (_, session) in elsewhere.iter().filter(|e| e.0 == window) {
        // writing into a String cannot fail
        let _ = write!(out, "{sep}{session}");
        sep = ',';
    }
    out
}

/// A tab as the question had it.
#[derive(Debug, PartialEq, Eq)]
struct Asked {
    window: u32,
    panes: Vec<u32>,
    sessions: Vec<u32>,
}

fn numbers(list: &str) -> Option<Vec<u32>> {
    list.split(',').map(|n| n.parse().ok()).collect()
}

fn parse(token: &str) -> Option<Asked> {
    let mut f = token.strip_prefix('@')?.split('/');
    let window = f.next()?.parse().ok()?;
    let panes = numbers(f.next()?)?;
    let sessions = f.next().map_or(Some(Vec::new()), numbers)?;
    Some(Asked {
        window,
        panes,
        sessions,
    })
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
    /// The session's windows that another session has too, each with that session; a pair for each.
    pub elsewhere: &'a [(u32, u32)],
    /// Of the server that the tabs and panes were read from (`SERVER`).
    pub server: &'a str,
    /// The client's: rows a menu may use, and columns.
    pub rows: usize,
    pub width: usize,
}

/// The tabs' names, as a warning names them.
fn named(tabs: &[&Tab]) -> String {
    let mut out = String::new();
    for t in tabs {
        if !out.is_empty() {
            out.push_str(", ");
        }
        out.push_str(&t.name);
    }
    out
}

/// A line of the question that says something and cannot be chosen. `ink` none: dim, for what cannot be done.
fn said(mark: Option<(char, u32)>, text: String, ink: Option<u32>) -> Entry {
    Entry::Said { mark, text, ink }
}

/// The question; `None` where it would be over no tab.
pub fn question(a: &Ask, r: &Reach) -> Option<Menu> {
    let view = |t: &Tab| a.panes.iter().any(|p| p.window == t.id && p.view);
    // Restart is what Respawn did, which a view's tab does not have
    let counted: Vec<&Tab> = a
        .targets
        .iter()
        .copied()
        .filter(|t| a.act == Act::Close || !view(t))
        .collect();
    let first = *counted.first()?;
    // a tab menu's, or one chosen tab: a selection that leaves one view out keeps the selection's form
    let one = a.targets.len() == 1 && a.group.is_none();
    let n = counted.len() as u64;
    // borders, their blanks and a margin
    let room = a.width.saturating_sub(6).max(4);
    let what = if one {
        format!("{} {}", first.index, first.name)
    } else {
        text::TABS_PIECE.fill(n, &[&n]).to_string()
    };
    let title = match (a.act, a.group) {
        (Act::Close, None) => text::CLOSE_ASK.fill(&[&what]).to_string(),
        (Act::Restart, None) => text::RESTART_ASK.fill(&[&what]).to_string(),
        (Act::Close, Some(g)) => text::CLOSE_GROUP_ASK.fill(&[&what, &g]).to_string(),
        (Act::Restart, Some(g)) => text::RESTART_GROUP_ASK.fill(&[&what, &g]).to_string(),
    };
    let has = |t: &Tab, f: fn(&Pane) -> bool| a.panes.iter().any(|p| p.window == t.id && f(p));
    // one sign and one count a tab, asking before working; the tab's own state is what a view's pill shows
    let asks = |t: &Tab| t.state == "ask" || has(t, |p| p.asks);
    let works = |t: &Tab| !asks(t) && (t.state == "busy" || has(t, |p| p.works));
    let mark = |t: &Tab| {
        if asks(t) {
            Some((theme::glyph_char('!'), theme::asks()))
        } else if works(t) {
            Some((theme::glyph_char('⧗'), theme::working()))
        } else if t.state == "done" || has(t, |p| p.done) {
            Some((theme::glyph_char('✓'), theme::done()))
        } else {
            None
        }
    };
    let of = |f: &dyn Fn(&Tab) -> bool| -> Vec<&Tab> {
        counted.iter().copied().filter(|t| f(t)).collect()
    };
    let text_ink = Some(theme::text());
    let warn = Some(theme::working());

    let mut facts = Vec::with_capacity(8);
    let (working, asking) = (of(&works), of(&asks));
    if working.is_empty() && asking.is_empty() {
        facts.push(said(None, text::NONE_BUSY.get().to_owned(), text_ink));
    }
    for (tabs, says) in [
        (&working, &text::WORKING_TABS),
        (&asking, &text::ASKING_TABS),
    ] {
        if !tabs.is_empty() {
            let line = says.fill(&[&tabs.len(), &named(tabs)]).to_string();
            facts.push(said(None, line, text_ink));
        }
    }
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
        facts.push(said(None, text::SESSION_ENDS.get().to_owned(), warn));
    }
    let warned = |tabs: Vec<&Tab>, says: &'static daneel_i18n::P, count: usize| {
        let names = named(&tabs);
        said(
            None,
            says.fill(count as u64, &[&count, &names]).to_string(),
            warn,
        )
    };
    // a restart leaves a tab its first pane only, as Respawn did
    if a.act == Act::Restart {
        // one tab's panes are listed one by one
        let beside = of(&|t| panes_of(t.id) > 1);
        if !one && !beside.is_empty() {
            let count = beside.iter().map(|t| panes_of(t.id) - 1).sum();
            facts.push(warned(beside, &text::PANES_BESIDE, count));
        }
        // the first pane is the one that is kept (`one`): an agent only in another one is not started again
        let lost = of(&|t| {
            let mut of = a.panes.iter().filter(|p| p.window == t.id);
            of.next().is_some_and(|first| !first.agent) && of.any(|p| p.agent)
        });
        if !lost.is_empty() {
            let count = lost.len();
            facts.push(warned(lost, &text::AGENT_NOT_FIRST, count));
        }
    }
    let linked = of(&|t| a.elsewhere.iter().any(|e| e.0 == t.id));
    if !linked.is_empty() {
        let count = linked.len();
        facts.push(warned(linked, &text::LINKED, count));
    }
    let views = (a.targets.len() - counted.len()) as u64;
    if views > 0 {
        facts.push(said(
            None,
            text::VIEWS_STAY.fill(views, &[&views]).to_string(),
            None,
        ));
    }

    // one tab: what stays of it and what goes
    let panes: Vec<String> = if one {
        a.panes
            .iter()
            .filter(|p| p.window == first.id)
            .enumerate()
            .map(|(i, p)| {
                let says = match (a.act, i) {
                    (Act::Restart, 0) => &text::PANE_STAYS,
                    _ => &text::PANE_CLOSES,
                };
                says.fill(&[&p.runs]).to_string()
            })
            .collect()
    } else {
        Vec::new()
    };
    // a menu taller than its client is not drawn, and one that reaches the parent's rows lies under the pointer that asked for it (`place`):
    // the names and then the panes give way (the title has the number), and the two rules before the last of them
    let limit = a.rows.saturating_sub(PARENT_ROWS as usize);
    // borders, two rules, two answers
    let with_rules = limit.saturating_sub(facts.len() + 6);
    let rules = with_rules > 0;
    let free = if rules {
        with_rules
    } else {
        // one line of names all the same: the question lists them
        limit.saturating_sub(facts.len() + 4).max(1)
    };
    let fit = |all: usize, free: usize| {
        let shown = all.min(NAMES).min(free);
        // "and N more" takes a row too
        if shown < all && shown == free {
            shown.saturating_sub(1)
        } else {
            shown
        }
    };
    let names = fit(counted.len(), free);
    let shown_panes = fit(panes.len(), free.saturating_sub(names));
    let mut entries = Vec::with_capacity(names + shown_panes + facts.len() + 6);
    for t in &counted[..names] {
        entries.push(said(mark(t), t.name.clone(), text_ink));
    }
    let more = |all: usize, shown: usize| {
        (shown > 0 && shown < all).then(|| {
            let line = text::AND_MORE.fill(&[&(all - shown)]).to_string();
            said(None, line, text_ink)
        })
    };
    entries.extend(more(counted.len(), names));
    // one line left: the names together, as far as they fit
    if names == 0 && free > 0 {
        entries.push(said(None, named(&counted), text_ink));
    }
    let all_panes = panes.len();
    for line in panes.into_iter().take(shown_panes) {
        entries.push(said(None, format!("  {line}"), text_ink));
    }
    entries.extend(more(all_panes, shown_panes));
    entries.push(Entry::Line);
    entries.extend(facts);
    entries.push(Entry::Line);
    if !rules {
        entries.retain(|e| !matches!(e, Entry::Line));
    }
    for e in &mut entries {
        if let Entry::Said { mark, text, .. } = e {
            let room = room - if mark.is_some() { 2 } else { 0 };
            if daneel_term::columns(text) > room {
                *text = cut(text, room);
            }
        }
    }
    let tokens: Vec<String> = counted
        .iter()
        .map(|t| token(t.id, a.panes, a.elsewhere))
        .collect();
    let words: Vec<&str> = [a.act.word(), r.session, a.server]
        .into_iter()
        .chain(tokens.iter().map(String::as_str))
        .collect();
    // first of what can be chosen
    let keep = if counted.len() == 1 {
        &text::KEEP_ONE
    } else {
        &text::KEEP_THEM
    };
    entries.push(item(keep.get().to_owned(), "n", r.run(&["keep"], &[])));
    let yes = match (a.act, one) {
        (Act::Close, true) => text::CLOSE_ONE.get().to_owned(),
        (Act::Restart, true) => text::RESTART_ONE.get().to_owned(),
        (Act::Close, false) => text::CLOSE_YES.fill(&[&what]).to_string(),
        (Act::Restart, false) => text::RESTART_YES.fill(&[&what]).to_string(),
    };
    entries.push(item(yes, "y", r.run(&words, &[])));
    Some(Menu {
        title: cut(&title, room),
        entries,
    })
}

/// The session's windows that another session has too, with that session: a Kill takes them from there as well. A view's own session is not
/// one: the agent marks those (`@dnl_agent`), and a name proves nothing.
fn elsewhere(config: &Config, session: &str) -> Result<Vec<(u32, u32)>, Error> {
    let format = "#{window_id} #{session_id} #{?#{@dnl_agent},v,}";
    let listed = tmux(config, &["list-windows", "-a", "-F", format])?;
    Ok(listed.lines().filter_map(|l| other(l, session)).collect())
}

/// The window and session of that line, where its session is another one.
fn other(line: &str, session: &str) -> Option<(u32, u32)> {
    let mut f = line.splitn(3, ' ');
    let window = f.next()?;
    let (id, view) = (f.next()?, f.next()?);
    if id == session || !view.is_empty() {
        return None;
    }
    Some((super::number(window)?, id.strip_prefix('$')?.parse().ok()?))
}

/// display-menu's `-y` for a question of `h` rows in a window of `rows`: the centre, unless that lies on the rows where the pointer may be
/// (`PARENT_ROWS`), then the window's far end from the status line. tmux centres a menu in the window, its top at `(rows-1)/2 + h/2 - h`,
/// and a number is the row under its bottom (3.8a cmd-display-menu.c).
fn place(h: u32, rows: u32, top_bar: bool) -> String {
    let top = ((rows.saturating_sub(1)) / 2 + h / 2).saturating_sub(h);
    let clear = if top_bar {
        top >= PARENT_DOWN
    } else {
        top + h <= rows.saturating_sub(PARENT_ROWS)
    };
    match (clear, top_bar) {
        (true, _) => "C".to_owned(),
        (false, false) => "0".to_owned(),
        (false, true) => rows.to_string(),
    }
}

/// The question's argv: placed (`place`), without `-O` (the module's doc), and the mouse as `MOUSE` has it.
fn centred(argv: &mut Vec<String>, y: String) {
    // the flags come first, before the title and its items
    if let Some(at) = argv.iter().position(|a| a == "-y") {
        argv[at + 1] = y;
    }
    let gone: &[&str] = if MOUSE { &["-O"] } else { &["-O", "-M"] };
    for &flag in gone {
        if argv.get(1).is_some_and(|a| a == flag) {
            argv.remove(1);
        }
    }
}

/// Which tabs a question is over.
#[derive(Clone, Copy)]
pub enum Of<'a> {
    /// What the client has chosen.
    Chosen,
    /// The group that this window is in.
    Group(&'a str),
    /// This window: a tab menu's.
    Tab(&'a str),
}

/// Opens the question of Close… (`what` = `close`) or Restart…. The tabs are read here, and the question's count is of these: its answer
/// touches no other.
pub fn open_ask(
    config: &Config,
    client_name: &str,
    what: &str,
    session: &str,
    x: &str,
    of: Of<'_>,
    program: &str,
) -> Result<(), Error> {
    let act =
        Act::of(what).ok_or_else(|| Error::new(Code::Usage, "bar-menu ask close|restart …"))?;
    let c = client(config, client_name)?;
    // first: were the server to start anew while the rest is read, the answer is refused
    let server = server(config)?;
    let tabs = read(config, session)?;
    let window = match of {
        Of::Chosen => None,
        Of::Group(w) | Of::Tab(w) => super::number(w),
    };
    let group = match of {
        Of::Group(_) => tabs
            .iter()
            .find(|t| Some(t.id) == window)
            .and_then(|t| t.group.as_deref()),
        Of::Chosen | Of::Tab(_) => None,
    };
    let targets: Vec<&Tab> = match of {
        // the group went since its menu: nothing
        Of::Group(_) => tabs
            .iter()
            .filter(|t| group.is_some() && t.group.as_deref() == group)
            .collect(),
        Of::Tab(_) => {
            let own: Vec<&Tab> = tabs.iter().filter(|t| Some(t.id) == window).collect();
            // it left the session while its menu was open
            if own.is_empty() {
                return Err(skipped(&text::HAD_CLOSED));
            }
            own
        }
        Of::Chosen => {
            let chosen: Vec<u32> = crate::select::chosen(client_name, session)?
                .iter()
                .filter_map(|w| super::number(w))
                .collect();
            tabs.iter().filter(|t| chosen.contains(&t.id)).collect()
        }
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
        server: &server,
        rows: c.height as usize,
        width: c.width,
    };
    let Some(mut m) = question(&ask, &r) else {
        return Ok(());
    };
    // a menu taller than its client is not drawn: its rules go first
    if m.entries.len() + 2 > c.height as usize {
        m.entries.retain(|e| !matches!(e, Entry::Line));
    }
    let mut argv = m.argv_for(c.name, "C", &c.pane, c.height);
    let h = u32::try_from(m.entries.len() + 2).unwrap_or(u32::MAX);
    centred(&mut argv, place(h, c.height, c.top_bar));
    run(config, argv)
}

/// The question's order (the bar's), the tab the client is on last: closing it first would move the client under the person's eyes.
pub fn order<'a>(tokens: &[&'a str], current: Option<u32>) -> Vec<&'a str> {
    let mut out = tokens.to_vec();
    out.sort_by_key(|t| parse(t).map(|p| p.window) == current);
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

/// A regex that is true of the ids `$N` or `%N` with those numbers: the sigil is `.`, as neither may stand bare.
fn one_of(ids: impl Iterator<Item = u32>) -> String {
    let mut out = String::from("^.(");
    let mut sep = "";
    for id in ids {
        let _ = write!(out, "{sep}{id}");
        sep = "|";
    }
    out.push_str(")$");
    out
}

/// The format that is true only while the tab is as the question had it: the server, the window, no pane but the asked ones, none of them a
/// view, and no session but the asked ones that holds the window (a view's own, `@dnl_agent`, aside). `#{P:…}` and `#{S:…}` write an `x` for
/// each that should not be there (measured on 3.8a).
fn unchanged(server: &str, session: u32, asked: &Asked) -> String {
    let window = asked.window;
    let panes = one_of(asked.panes.iter().copied());
    let sessions = one_of(std::iter::once(session).chain(asked.sessions.iter().copied()));
    let here = format!("#{{==:#{{window_id}},@{window}}}");
    let strange = format!("#{{P:#{{?#{{m/r:{panes},#{{pane_id}}}},,x}}}}");
    let views = format!("#{{P:#{{?{VIEW_PANE},x,}}}}");
    let held = format!("#{{&&:{here},#{{?#{{m/r:{sessions},#{{session_id}}}},0,1}}}}");
    let held = format!("#{{S:#{{?#{{@dnl_agent}},,#{{W:#{{?{held},x,}}}}}}}}");
    format!("#{{&&:#{{==:{SERVER},{server}}},{here},#{{==:{strange}{views}{held},}}}}")
}

/// `then` only while `check` holds for `target`, in one call: nothing comes between the two. A `target` that is gone resolves to the current
/// window, which `check` is false of.
fn guarded(config: &Config, target: &str, check: &str, then: Checked) -> Result<(), Error> {
    let run = TmuxLine::checked(then);
    let out = tmux(
        config,
        &["if-shell", "-F", "-t", target, check, run.as_str()],
    )?;
    if out.starts_with("ran") {
        Ok(())
    } else {
        Err(skipped(&text::CHANGED))
    }
}

fn skipped(why: &'static daneel_i18n::T) -> Error {
    Error::new(Code::PaneGone, why.get().to_owned())
}

fn one(config: &Config, act: Act, session: &str, server: &str, token: &str) -> Result<(), Error> {
    let bad = || Error::new(Code::Usage, "bar-menu: not a tab of a question");
    let asked = parse(token).ok_or_else(bad)?;
    let own: u32 = session
        .strip_prefix('$')
        .and_then(|n| n.parse().ok())
        .ok_or_else(bad)?;
    let window = asked.window;
    // read anew for each: the ones before took their time
    let now = panes(config, session)?;
    still(&now, window, &asked.panes).map_err(skipped)?;
    let view = now.iter().find(|p| p.window == window && p.view);
    // a respawn of a view's pane connects to that machine again: the question left such a tab out, and so does the yes
    if act == Act::Restart && view.is_some() {
        return Err(skipped(&text::VIEW_CAME));
    }
    // a Kill, and a respawn, reach every session that has the window
    if elsewhere(config, session)?
        .iter()
        .any(|&(w, s)| w == window && !asked.sessions.contains(&s))
    {
        return Err(skipped(&text::LINKED_SINCE));
    }
    let target = format!("{session}:@{window}");
    let check = unchanged(server, own, &asked);
    match act {
        Act::Close => match view {
            // as the tab menu's Close view: the view ends there first, and what somebody split off beside it stays
            Some(view) => crate::own::close_view_pane(config, &format!("%{}", view.id))
                .map(|_| ())
                .map_err(|m| Error::new(Code::Unknown, m)),
            None => guarded(
                config,
                &target,
                &check,
                Checked::Close {
                    session: own,
                    window,
                },
            ),
        },
        // never respawn-window: on a looked-at tab of two panes or more 3.8a's `respawn-window -k` ends the whole server (its issue 5757,
        // 5 of 5 on bare lab servers; nix/tmux-patches 0006 repairs it, and Daneel runs
        // on a stock 3.8a too). The same by panes: all but the first go, then that one starts again
        Act::Restart => {
            // The pane kept is the tab's first in its list, respawn-window's (and bar.nix `firstPane`'s), taken from the list just read and
            // targeted by its id, which no other pane gets: nothing here names the window, as a format asked of `$S:@W` for a window that
            // is gone answers with the current window's, and `set-option -w` succeeds on it (measured on 3.8a)
            let first = now.iter().find(|p| p.window == window);
            let kept = first.ok_or_else(|| skipped(&text::HAD_CLOSED))?.id;
            guarded(config, &target, &check, Checked::Restart { pane: kept })
        }
    }
}

/// The question's yes: each of its tabs, whatever the ones before came to; where some were not, the error says how many and why. `asked_of`:
/// the server the question read them from, and no other's tabs are touched.
pub fn act(
    config: &Config,
    client_name: &str,
    what: &str,
    session: &str,
    asked_of: &str,
    tokens: &[&str],
) -> Result<(), Error> {
    let act = Act::of(what).ok_or_else(|| Error::new(Code::Usage, "bar-menu close|restart …"))?;
    let counted = match act {
        Act::Close => &text::CLOSED_SOME,
        Act::Restart => &text::RESTARTED_SOME,
    };
    let said = |done: u32, not: u32, e: Error| {
        Error::new(e.code, counted.fill(&[&done, &not, &e.message]).to_string())
    };
    if server(config)? != asked_of {
        let not = u32::try_from(tokens.len()).unwrap_or(u32::MAX);
        return Err(said(0, not, skipped(&text::SERVER_ANEW)));
    }
    let current = tmux(
        config,
        &["display-message", "-p", "-c", client_name, "#{window_id}"],
    )?;
    let current = super::number(current.trim_end());
    let (mut done, mut not, mut first) = (0u32, 0u32, None);
    for token in order(tokens, current) {
        match one(config, act, session, asked_of, token) {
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
    Err(said(done, not, e))
}

#[cfg(test)]
#[path = "close_tests.rs"]
mod tests;
