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
use crate::far_close::{FarLine, Out};
use crate::line::{Checked, TmuxLine};
use crate::own::VIEW_PANE;
use daneel_core::config::Config;
use daneel_core::theme;
use daneel_core::{Code, Error};
use daneel_i18n::menus as text;
use std::fmt::Write as _;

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
    /// This machine's name: a line names each tab's machine first, a view's the other's.
    pub here: &'a str,
    /// The name of the session the tabs are in: a line says `machine · session:number name`.
    pub session: &'a str,
    /// Other machines' tabs it lists (far_close.rs), each with its machine first, and the machines left out, said.
    pub far: &'a [FarLine],
    pub far_out: &'a [Out],
    /// The far session of each view tab it counts (the tab here, by its window): the second yes ends those there; the first, the safe one,
    /// only the views here.
    pub views_far: &'a [(u32, FarLine)],
}

/// A far line in the question: `host-b · main:3 db`.
fn far_line(l: &FarLine, does: Option<&daneel_i18n::T>) -> String {
    let tail = does.map(|d| format!(" · {}", d.get())).unwrap_or_default();
    format!("{} · {}:{} {}{tail}", l.label, l.session, l.index, l.name)
}

/// The most a yes's words may hold, bytes and words: tmux's one command list (16 KiB, measured on 3.8a in group.rs `fits`) less the
/// command's own words, and the menu's other items.
const YES_BYTES: usize = 12 * 1024;
const YES_WORDS: usize = 900;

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

/// A tab's line in the question, its machine first: `host-a · main:3 db · working`. A view's tab is the other machine's session, whose
/// session and number this machine does not know: `host-b · db · asking`. Where it is wider than `room`, the session's name is cut first,
/// to two columns at least: the tab's own name is what the question is there to say (P1's audit, LOW 4: a long session name left every line
/// `host-a · a-long-session-name…` on a narrow client). What is still too wide is cut at its end by the caller.
fn tab_line(a: &Ask, t: &Tab, does: Option<&daneel_i18n::T>, room: usize) -> String {
    let tail = does.map(|d| format!(" · {}", d.get())).unwrap_or_default();
    if !t.machine.is_empty() {
        return format!("{} · {}{tail}", t.machine, t.name);
    }
    let rest = format!(":{} {}{tail}", t.index, t.name);
    let fixed = daneel_term::columns(a.here) + 3 + daneel_term::columns(&rest);
    let session = daneel_term::columns(a.session);
    let session = if fixed + session > room && session > 2 {
        cut(a.session, room.saturating_sub(fixed).max(2))
    } else {
        a.session.to_owned()
    };
    format!("{} · {session}{rest}", a.here)
}

/// A line of the question that says something and cannot be chosen. `ink` none: dim, for what cannot be done.
fn said(mark: Option<(char, u32)>, text: String, ink: Option<u32>) -> Entry {
    Entry::Said { mark, text, ink }
}

/// The tabs the question counts: a Restart is what Respawn did, which a view's tab does not have.
fn counted<'a>(a: &Ask<'a>) -> Vec<&'a Tab> {
    let view = |t: &Tab| a.panes.iter().any(|p| p.window == t.id && p.view);
    a.targets
        .iter()
        .copied()
        .filter(|t| a.act == Act::Close || !view(t))
        .collect()
}

/// What the question's yes runs after `bar-menu`: the act, the session, the server and a token a counted tab, then a group's
/// name as `=NAME` and a far token a far line (far_close.rs `token`). `there`: the second yes, where the view tabs' sessions there are
/// closed in their place (their tabs here end with them).
fn yes_words(a: &Ask, r: &Reach, counted: &[&Tab], there: bool) -> Vec<String> {
    let viewed = |t: &&&Tab| there && a.views_far.iter().any(|v| v.0 == t.id);
    let far: Vec<&FarLine> = a.far.iter().collect();
    // a view tab's session there is in no group the question was over (the view tab may stand here in a group of this machine's): its token
    // says so with a `!`, and the agent checks no group for it (audit of the far Close, M2)
    let mut viewed_far: Vec<&FarLine> = Vec::new();
    if there {
        for (_, l) in a.views_far {
            let same =
                |f: &&FarLine| f.host == l.host && f.server == l.server && f.window == l.window;
            if !far.iter().any(same) && !viewed_far.iter().any(same) {
                viewed_far.push(l);
            }
        }
    }
    let mut w: Vec<String> = [a.act.word(), r.session, a.server]
        .into_iter()
        .map(str::to_owned)
        .chain(
            counted
                .iter()
                .filter(|t| !viewed(t))
                .map(|t| token(t.id, a.panes, a.elsewhere)),
        )
        .collect();
    if !far.is_empty()
        && let Some(g) = a.group
    {
        w.push(format!("={g}"));
    }
    w.extend(far.iter().map(|l| crate::far_close::token(l)));
    w.extend(
        viewed_far
            .iter()
            .map(|l| format!("!{}", crate::far_close::token(l))),
    );
    w
}

/// Whether tmux's one command list holds the yes.
fn fits_yes(words: &[String]) -> bool {
    words.len() <= YES_WORDS && words.iter().map(|w| w.len() + 3).sum::<usize>() <= YES_BYTES
}

/// The question; `None` where it would be over no tab. Every tab it counts has its line, its machine first (this machine's, then each other
/// machine's under it), and over one tab every pane: `fit_menu` says whether tmux's menu holds them all, else the question is a
/// popup whose list scrolls (`open_long`). A machine whose tabs are left out says so and why; its last line counts the tabs by machine.
pub fn question(a: &Ask, r: &Reach) -> Option<Menu> {
    let view = |t: &Tab| a.panes.iter().any(|p| p.window == t.id && p.view);
    let counted = counted(a);
    if counted.is_empty() && a.far.is_empty() {
        return None;
    }
    // a tab menu's, or one chosen tab: a selection that leaves one view out keeps the selection's form
    let one = a.targets.len() == 1 && a.group.is_none() && a.far.is_empty();
    // a remote pill's: one far tab alone
    let one_far = counted.is_empty() && a.far.len() == 1 && a.group.is_none();
    let n = (counted.len() + a.far.len()) as u64;
    // borders, their blanks and a margin
    let room = a.width.saturating_sub(6).max(4);
    let what = match (counted.first(), a.far.first()) {
        (Some(first), _) if one => format!("{} {}", first.index, first.name),
        (None, Some(f)) if one_far => far_line(f, None),
        _ => text::TABS_PIECE.fill(n, &[&n]).to_string(),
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
    let far_mark = |l: &FarLine| {
        if l.asks {
            Some((theme::glyph_char('!'), theme::asks()))
        } else if l.works {
            Some((theme::glyph_char('⧗'), theme::working()))
        } else if l.done {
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
    let far_working: Vec<&FarLine> = a.far.iter().filter(|l| l.works && !l.asks).collect();
    let far_asking: Vec<&FarLine> = a.far.iter().filter(|l| l.asks).collect();
    if working.is_empty() && asking.is_empty() && far_working.is_empty() && far_asking.is_empty() {
        facts.push(said(None, text::NONE_BUSY.get().to_owned(), text_ink));
    }
    for (tabs, far, says) in [
        (&working, &far_working, &text::WORKING_TABS),
        (&asking, &far_asking, &text::ASKING_TABS),
    ] {
        if !tabs.is_empty() || !far.is_empty() {
            let mut names = named(tabs);
            for l in far.iter() {
                if !names.is_empty() {
                    names.push_str(", ");
                }
                let _ = write!(names, "{} · {}", l.label, l.name);
            }
            let line = says.fill(&[&(tabs.len() + far.len()), &names]).to_string();
            facts.push(said(None, line, text_ink));
        }
    }
    let mut windows: Vec<u32> = a.panes.iter().map(|p| p.window).collect();
    windows.dedup();
    let panes_of = |w: u32| a.panes.iter().filter(|p| p.window == w).count();
    // a view's Close takes its pane only: what was split off beside it keeps the tab, and so the session
    if a.act == Act::Close
        && !counted.is_empty()
        && windows.iter().all(|w| {
            counted
                .iter()
                .any(|t| t.id == *w && !(view(t) && panes_of(*w) > 1))
        })
    {
        facts.push(said(None, text::SESSION_ENDS.get().to_owned(), warn));
    }
    // a session there that holds nothing else ends with it
    for l in a.far.iter().filter(|l| l.alone) {
        facts.push(said(
            None,
            text::FAR_SESSION_ENDS
                .fill(&[&l.label, &l.session])
                .to_string(),
            warn,
        ));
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
    // (a): a view tab's Close ends the view here; its session there stays unless the second yes is chosen, which says where
    let there_too = a.act == Act::Close && !one && !a.views_far.is_empty();
    if there_too {
        let v = a.views_far.len() as u64;
        facts.push(said(
            None,
            text::VIEWS_HERE_ONLY.fill(v, &[&v]).to_string(),
            text_ink,
        )); // what the second yes ends there besides (audit of the far Close, L3)
        for (_, l) in a.views_far.iter().filter(|v| v.1.alone) {
            facts.push(said(
                None,
                text::FAR_SESSION_ENDS_THERE_TOO
                    .fill(&[&l.label, &l.session])
                    .to_string(),
                warn,
            ));
        }
    }
    for o in a.far_out {
        let tabs = text::TABS_PIECE.fill(o.tabs as u64, &[&o.tabs]).to_string();
        facts.push(said(
            None,
            text::FAR_LEFT_OUT_WHY
                .fill(&[&o.label, &tabs, &crate::far_close::out_words(o.why)])
                .to_string(),
            None,
        ));
    }
    // by machine, where there is more than this one
    if !a.far.is_empty() {
        let mut by: Vec<(&str, usize)> = Vec::new();
        if !counted.is_empty() {
            by.push((a.here, counted.len()));
        }
        for l in a.far {
            match by.iter_mut().find(|b| b.0 == l.label) {
                Some(b) => b.1 += 1,
                None => by.push((&l.label, 1)),
            }
        }
        let mut line = String::new();
        for (m, c) in by {
            if !line.is_empty() {
                line.push_str(" · ");
            }
            let tabs = text::TABS_PIECE.fill(c as u64, &[&c]).to_string();
            let _ = write!(line, "{m}: {tabs}");
        }
        facts.push(said(None, line, text_ink));
    }

    // one tab: what stays of it and what goes
    let panes: Vec<String> = match counted.first() {
        Some(first) if one => {
            // a view's tab: its Close takes the view's pane only, as the yes does (close_view_pane)
            let viewed = view(first);
            a.panes
                .iter()
                .filter(|p| p.window == first.id)
                .enumerate()
                .map(|(i, p)| {
                    let says = match (a.act, i) {
                        (Act::Restart, 0) => &text::PANE_STAYS,
                        (Act::Close, _) if viewed && !p.view => &text::PANE_STAYS,
                        _ => &text::PANE_CLOSES,
                    };
                    says.fill(&[&p.runs]).to_string()
                })
                .collect()
        }
        _ => Vec::new(),
    };
    let mut entries =
        Vec::with_capacity(counted.len() + a.far.len() + panes.len() + facts.len() + 5);
    for t in &counted {
        let does = if asks(t) {
            Some(&text::TAB_ASKING)
        } else if works(t) {
            Some(&text::TAB_WORKING)
        } else if t.state == "done" || has(t, |p| p.done) {
            Some(&text::TAB_DONE)
        } else {
            None
        };
        // the room a line is cut to below
        let fits = room.saturating_sub(2) - if mark(t).is_some() { 2 } else { 0 };
        entries.push(said(mark(t), tab_line(a, t, does, fits), text_ink));
    }
    for l in a.far {
        let does = if l.asks {
            Some(&text::TAB_ASKING)
        } else if l.works {
            Some(&text::TAB_WORKING)
        } else if l.done {
            Some(&text::TAB_DONE)
        } else {
            None
        };
        entries.push(said(far_mark(l), far_line(l, does), text_ink));
    }
    for line in panes {
        entries.push(said(None, format!("  {line}"), text_ink));
    }
    entries.push(Entry::Line);
    entries.extend(facts);
    entries.push(Entry::Line);
    // tmux 3.8a measures a menu's item by its BYTES, its styles and each UTF-8 byte included, against the client's width less 4, and ends one
    // longer with a `>` (menu.c menu_add_item, `slen = strlen(s)`; seen at 50 columns: a name of 44 columns drew as `…>`, wider than the
    // title, whose border lost its `…─╮`). Every styled line here is past that measure on a narrow client, so a line keeps two columns
    // for the `>` and its blank
    for e in &mut entries {
        if let Entry::Said { mark, text, .. } = e {
            let room = room.saturating_sub(2) - if mark.is_some() { 2 } else { 0 };
            if daneel_term::columns(text) > room {
                *text = cut(text, room);
            }
        }
    }
    let words = yes_words(a, r, &counted, false);
    let there_words = there_too.then(|| yes_words(a, r, &counted, true));
    // first of what can be chosen
    let keep = if counted.len() + a.far.len() == 1 {
        &text::KEEP_ONE
    } else {
        &text::KEEP_THEM
    };
    entries.push(item(keep.get().to_owned(), "n", r.run(&["keep"], &[])));
    if !fits_yes(&words) || there_words.as_ref().is_some_and(|w| !fits_yes(w)) {
        entries.push(said(None, text::TOO_MANY_TO_ASK.get().to_owned(), warn));
        return Some(Menu {
            title: cut(&title, room),
            entries,
        });
    }
    let yes = match (a.act, one || one_far) {
        (Act::Close, true) => text::CLOSE_ONE.get().to_owned(),
        (Act::Restart, true) => text::RESTART_ONE.get().to_owned(),
        (Act::Close, false) => text::CLOSE_YES.fill(&[&what]).to_string(),
        (Act::Restart, false) => text::RESTART_YES.fill(&[&what]).to_string(),
    };
    let w: Vec<&str> = words.iter().map(String::as_str).collect();
    entries.push(item(yes, "y", r.run_person(&w)));
    if let Some(tw) = &there_words {
        let labels: Vec<&str> =
            a.views_far
                .iter()
                .map(|v| v.1.label.as_str())
                .fold(Vec::new(), |mut v, l| {
                    if !v.contains(&l) {
                        v.push(l);
                    }
                    v
                });
        let w: Vec<&str> = tw.iter().map(String::as_str).collect();
        entries.push(item(
            text::CLOSE_AND_THERE
                .fill(&[&what, &labels.join(", ")])
                .to_string(),
            "t",
            r.run_person(&w),
        ));
    }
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
    /// The group of this name, on the session's bar (a command's question: `daneel group close NAME`).
    Named(&'a str),
    /// These tabs, `@N,@N…` (the panel's chosen rows: `daneel group windows close @N…`).
    Ids(&'a str),
    /// Another machine's session by its key, `HOST/SERVER/PANE` (a remote pill's Close…).
    Far(&'a str),
}

/// What a question is read from, as it was when it opened.
struct Read {
    act: Act,
    server: String,
    tabs: Vec<Tab>,
    group: Option<String>,
    /// The targets, in the bar's order.
    ids: Vec<u32>,
    panes: Vec<Pane>,
    elsewhere: Vec<(u32, u32)>,
    here: String,
    /// The session's name, as its lines say it.
    session: String,
    far: Vec<FarLine>,
    far_out: Vec<Out>,
    views_far: Vec<(u32, FarLine)>,
}

impl Read {
    fn targets(&self) -> Vec<&Tab> {
        self.tabs
            .iter()
            .filter(|t| self.ids.contains(&t.id))
            .collect()
    }
}

/// The tabs, panes and server a question is over, read now; its count is of these and its answer touches no other.
fn read_ask(
    config: &Config,
    client_name: &str,
    what: &str,
    session: &str,
    of: Of<'_>,
    far: Far<'_>,
) -> Result<Read, Error> {
    let act =
        Act::of(what).ok_or_else(|| Error::new(Code::Usage, "bar-menu ask close|restart …"))?;
    // first: were the server to start anew while the rest is read, the answer is refused; the session's name in the same call (the server's
    // form is digits and `-`, the name may hold anything)
    let got = tmux(
        config,
        &[
            "display-message",
            "-p",
            "-t",
            session,
            &format!("{SERVER}|#{{session_name}}"),
        ],
    )?;
    let (server, session_name) = got
        .trim_end_matches('\n')
        .split_once('|')
        .unwrap_or((&got, ""));
    let (server, session_name) = (server.to_owned(), session_name.to_owned());
    let tabs = read(config, session)?;
    let window = match of {
        Of::Chosen | Of::Named(_) | Of::Ids(_) | Of::Far(_) => None,
        Of::Group(w) | Of::Tab(w) => super::number(w),
    };
    let group = match of {
        Of::Group(_) => tabs
            .iter()
            .find(|t| Some(t.id) == window)
            .and_then(|t| t.group.clone()),
        // the door's name, whether or not a tab here has it: a group only another machine has is still the group its agent checks (delta
        // audit of the far Close, A)
        Of::Named(name) => Some(name.to_owned()),
        Of::Chosen | Of::Tab(_) | Of::Ids(_) | Of::Far(_) => None,
    };
    let mut ids: Vec<u32> = match of {
        Of::Far(_) => Vec::new(),
        // the group went since its menu: nothing
        Of::Group(_) | Of::Named(_) => tabs
            .iter()
            .filter(|t| group.is_some() && t.group == group)
            .map(|t| t.id)
            .collect(),
        Of::Tab(_) => {
            let own: Vec<u32> = tabs
                .iter()
                .filter(|t| Some(t.id) == window)
                .map(|t| t.id)
                .collect();
            // it left the session while its menu was open
            if own.is_empty() {
                return Err(skipped(&text::HAD_CLOSED));
            }
            own
        }
        Of::Ids(list) => {
            let want: Vec<u32> = list.split(',').filter_map(super::number).collect();
            tabs.iter()
                .filter(|t| want.contains(&t.id))
                .map(|t| t.id)
                .collect()
        }
        Of::Chosen => {
            let chosen: Vec<u32> = crate::select::chosen(client_name, session)?
                .iter()
                .filter_map(|w| super::number(w))
                .collect();
            tabs.iter()
                .filter(|t| chosen.contains(&t.id))
                .map(|t| t.id)
                .collect()
        }
    };
    let panes = panes(config, session)?;
    let elsewhere = elsewhere(config, session)?;
    let here = config
        .self_name
        .clone()
        .unwrap_or_else(daneel_sys::hostname);
    let (far, far_out, views_far) = if act == Act::Close && config.enabled_hosts().any(|h| !h.local)
    {
        far_of(
            config,
            client_name,
            session,
            of,
            group.as_deref(),
            &mut ids,
            &panes,
            far,
        )?
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };
    Ok(Read {
        act,
        server,
        tabs,
        group,
        ids,
        panes,
        elsewhere,
        here,
        session: session_name,
        far,
        far_out,
        views_far,
    })
}

/// What a question may know of other machines: the service's runtime folder (its listing, none without), and whether far lines
/// are asked for by a person (the service's `place`, far_close.rs `person`; a command's door asks it where the command runs, a menu's job is
/// a person's).
#[derive(Clone, Copy)]
pub struct Far<'a> {
    pub runtime: Option<&'a std::path::Path>,
    pub person: bool,
    /// Why not a person, as far_close.rs says it (NOT_PERSON, or NO_SERVICE where the service did not answer).
    pub not: &'static str,
}

/// A question's far lines, the machines left out, and the view tabs' far sessions.
type FarParts = (Vec<FarLine>, Vec<Out>, Vec<(u32, FarLine)>);

/// The view tabs among `ids` whose active pane is their view, with the key it shows (`@daneel_target`), as door.rs `viewed` reads them.
fn view_keys(config: &Config, ids: &[u32]) -> Vec<(u32, String)> {
    let fmt = format!("#{{window_id}}\t#{{?{VIEW_PANE},#{{@daneel_target}},}}");
    daneel_transport::local_tmux(
        config,
        &["list-windows", "-a", "-F", &fmt],
        std::time::Duration::from_secs(3),
    )
    .unwrap_or_default()
    .lines()
    .filter_map(|l| l.split_once('\t'))
    .filter_map(|(w, k)| Some((super::number(w)?, k)))
    .filter(|(w, k)| ids.contains(w) && crate::remote::key_parts(k).is_some())
    .map(|(w, k)| (w, k.to_owned()))
    .fold(Vec::new(), |mut v, one| {
        if !v.iter().any(|x: &(u32, String)| x.0 == one.0) {
            v.push(one);
        }
        v
    })
}

/// The far lines of a Close question: a selection's chosen remote pills, a group's tabs on other machines (far.rs `there`), a remote pill's
/// own key; each view tab it counts with its session there (`views_far`). A chosen view tab whose session's pill is chosen too is one line,
/// the far one (`ids` loses the view tab); a group's far tab that a counted view tab shows is that view tab's, once. Not asked by a person:
/// none, the machines said (NOT_PERSON).
#[allow(
    clippy::too_many_arguments,
    reason = "the question's parts, each read once"
)]
fn far_of(
    config: &Config,
    client_name: &str,
    session: &str,
    of: Of<'_>,
    group: Option<&str>,
    ids: &mut Vec<u32>,
    panes: &[Pane],
    far: Far<'_>,
) -> Result<FarParts, Error> {
    let hosts = super::far_hosts(config, far.runtime);
    // by the name the door gives, whether or not a tab here has it: a group only another machine has is one too (its driven test was red)
    let name = match of {
        Of::Named(n) => Some(n),
        Of::Group(_) => group,
        _ => None,
    };
    let keys: Vec<String> = match of {
        Of::Chosen => crate::select::chosen_both(client_name, session)?.1,
        Of::Group(_) | Of::Named(_) => match (name, &hosts) {
            (Some(g), Some(h)) => super::far::there(config, h, g)
                .into_iter()
                .flat_map(|t| t.keys)
                .collect(),
            _ => Vec::new(),
        },
        Of::Far(k) => vec![k.to_owned()],
        Of::Tab(_) | Of::Ids(_) => Vec::new(),
    };
    let viewed: Vec<(u32, String)> = view_keys(config, ids)
        .into_iter()
        .filter(|(w, _)| panes.iter().any(|p| p.window == *w && p.view))
        .collect();
    let (mut lines, mut out) = crate::far_close::lines(config, hosts.as_deref(), &keys);
    let mut views_far: Vec<(u32, FarLine)> = Vec::new();
    for (w, k) in &viewed {
        let (l, _) = crate::far_close::lines(config, hosts.as_deref(), std::slice::from_ref(k));
        let Some(l) = l.into_iter().next() else {
            continue;
        };
        let same = |f: &FarLine| f.host == l.host && f.server == l.server && f.window == l.window;
        match of {
            // both chosen: the pill's line stands for the view tab
            Of::Chosen if lines.iter().any(same) => ids.retain(|i| i != w),
            _ => {
                lines.retain(|f| !same(f));
                views_far.push((*w, l));
            }
        }
    }
    if !far.person {
        for l in lines.drain(..).chain(views_far.drain(..).map(|v| v.1)) {
            match out
                .iter_mut()
                .find(|o| o.label == l.label && o.why == far.not)
            {
                Some(o) => o.tabs += 1,
                None => out.push(Out {
                    label: l.label.clone(),
                    why: far.not,
                    tabs: 1,
                }),
            }
        }
    }
    Ok((lines, out, views_far))
}

/// Opens the question of Close… (`what` = `close`) or Restart…: tmux's menu where it holds every line (`fit_menu`), else a popup whose list
/// scrolls (`open_long`).
#[allow(
    clippy::too_many_arguments,
    reason = "the question's parts, each given once"
)]
pub fn open_ask(
    config: &Config,
    client_name: &str,
    what: &str,
    session: &str,
    x: &str,
    of: Of<'_>,
    program: &str,
    far: Far<'_>,
) -> Result<(), Error> {
    let c = client(config, client_name)?;
    let got = read_ask(config, client_name, what, session, of, far)?;
    let r = Reach {
        program,
        session,
        x,
        snooze: config.snooze_minutes,
    };
    let targets = got.targets();
    let ask = Ask {
        act: got.act,
        group: got.group.as_deref(),
        targets: &targets,
        panes: &got.panes,
        elsewhere: &got.elsewhere,
        server: &got.server,
        rows: c.height as usize,
        width: c.width,
        here: &got.here,
        session: &got.session,
        far: &got.far,
        far_out: &got.far_out,
        views_far: &got.views_far,
    };
    let Some(mut m) = question(&ask, &r) else {
        return left_out(&got.far_out);
    };
    if !fit_menu(&mut m, c.height as usize) {
        return open_long(
            config,
            &c,
            &m,
            (what, session, of),
            program,
            false,
            far.person,
        )
        .map(drop)
        .map_err(|e| {
            Error::new(
                Code::Unknown,
                format!("tmux did not open the question: {e}"),
            )
        });
    }
    let mut argv = m.argv_for(c.name, "C", &c.pane, c.height);
    let h = u32::try_from(m.entries.len() + 2).unwrap_or(u32::MAX);
    centred(&mut argv, place(h, c.height, c.top_bar));
    run(config, argv)
}

/// Whether tmux's menu holds the whole question in `rows` (a client's room) clear of the rows where the pointer may be (`PARENT_ROWS`), its
/// rules left out where only that makes it fit. tmux's menu does not scroll, and one taller than its client is not drawn (3.8a).
pub fn fit_menu(m: &mut Menu, rows: usize) -> bool {
    let limit = rows.saturating_sub(PARENT_ROWS as usize);
    if m.entries.len() + 2 <= limit {
        return true;
    }
    let rules = m
        .entries
        .iter()
        .filter(|e| matches!(e, Entry::Line))
        .count();
    if m.entries.len() - rules + 2 <= limit {
        m.entries.retain(|e| !matches!(e, Entry::Line));
        return true;
    }
    false
}

/// The words after `bar-menu` that open the long question of `of` in a popup; `mode`: `mouse` (a click answers it), `keys` or `door` (a
/// command asked for it: daneel-tui's question.rs `Mode::Door`).
fn long_words<'a>(
    what: &'a str,
    session: &'a str,
    mode: &'a str,
    person: bool,
    of: Of<'a>,
) -> Vec<&'a str> {
    // whether the question that opened it was a person's (far lines only then): the popup's own process is always a job of the server
    let reach = if person { "far" } else { "here" };
    let mut w = vec!["ask-long", what, session, mode, reach];
    match of {
        Of::Chosen => {}
        Of::Group(m) => w.extend(["group", m]),
        Of::Tab(m) => w.extend(["tab", m]),
        Of::Named(n) => w.extend(["name", n]),
        Of::Ids(l) => w.extend(["ids", l]),
        Of::Far(k) => w.extend(["far", k]),
    }
    w
}

/// A question over nothing but other machines' tabs that were all left out (a remote pill's of a machine with an agent of before): the
/// refusal says which and why.
fn left_out(out: &[Out]) -> Result<(), Error> {
    if out.is_empty() {
        return Ok(());
    }
    let mut said = String::new();
    for o in out {
        if !said.is_empty() {
            said.push_str("; ");
        }
        let _ = write!(said, "{}: {}", o.label, crate::far_close::out_words(o.why));
    }
    Err(Error::new(Code::Refused, said))
}

/// The question in a popup of its own (`daneel bar-menu ask-long`, daneel-tui's question): as tall as its lines, its rule and its answers and
/// as the room clear of the pointer's rows lets it be, placed as the menu would be (`place`). Where that room holds fewer than four lines of
/// the list it takes the window's height, over the rows where the pointer may be, and only keys answer it: a click there may be the second
/// of the hand that asked. The popup reads the question again: what it shows is what its yes acts on.
fn open_long(
    config: &Config,
    c: &super::Client,
    m: &Menu,
    (what, session, of): (&str, &str, Of<'_>),
    program: &str,
    door: bool,
    person: bool,
) -> Result<Option<std::process::Child>, String> {
    let title = if door {
        text::ASKED_BY_COMMAND.fill(&[&m.title]).to_string()
    } else {
        m.title.clone()
    };
    let widest = m
        .entries
        .iter()
        .map(|e| match e {
            Entry::Said { mark, text, .. } => {
                daneel_term::columns(text) + if mark.is_some() { 2 } else { 0 }
            }
            Entry::Item { label, .. } => daneel_term::columns(label) + 4,
            Entry::Line => 0,
        })
        .chain([daneel_term::columns(&title) + 2])
        .max()
        .unwrap_or(0);
    // the border's two columns, a blank at each side
    let w = (widest + 4).clamp(24, c.width.max(24)).min(c.width);
    // the border, the said lines (their last rule is the frame's own, question.rs), a rule and the two answers
    let said = m.entries.len().saturating_sub(3);
    let clear = (c.height as usize).saturating_sub(PARENT_ROWS as usize);
    // a command's question draws its own title, on its first row
    let need = said + 5 + usize::from(door);
    let h = if need <= clear || clear >= 9 {
        need.min(clear)
    } else {
        need.min(c.height as usize)
    };
    let mouse = h <= clear;
    let y = if mouse {
        place(u32::try_from(h).unwrap_or(u32::MAX), c.height, c.top_bar)
    } else {
        "C".to_owned()
    };
    let mode = match (door, mouse) {
        (true, _) => "door",
        (false, true) => "mouse",
        (false, false) => "keys",
    };
    let mut words = vec![program, "bar-menu"];
    words.extend(long_words(what, session, mode, person, of));
    let line = crate::line::ShellLine::new(words).into_arg();
    let (w, h) = (w.to_string(), h.to_string());
    let env = format!("DANEEL_CLIENT={}", c.name);
    let mut argv: Vec<&str> = vec!["display-popup", "-c", c.name, "-e", &env];
    let title = format!(" {} ", crate::line::drawn(&title, 1));
    let style = format!("bg=#{:06x},fg=#{:06x}", theme::panel(), theme::text());
    // A command's question has no title, border, style or -E of tmux's: on a client that has a popup open, tmux 3.8a's display-popup opens
    // nothing and gives that popup the new one's title (always, "" without -T), style, border and close flags (cmd-display-menu.c,
    // popup_modify), and returns at once, where an opened one is waited for. So that popup keeps all but its title, and the question is
    // known not to be there. It draws its title itself, and closes itself (`close_door`).
    if !door {
        argv.extend(["-E", "-b", "rounded", "-T", &title, "-s", &style]);
    }
    argv.extend(["-x", "C", "-y", &y, "-w", &w, "-h", &h, &line]);
    daneel_transport::local_tmux_opened_child(config, &argv, std::time::Duration::from_millis(200))
}

/// A command's question's popup, closed by its own program, which tmux does not close (it has no -E): display-popup -C takes away the
/// client's popup, which is this one, and so ends this program too.
pub fn close_door(config: &Config, client_name: &str) {
    let _ = tmux(config, &["display-popup", "-C", "-c", client_name]);
}

/// A question that a command asked for (`daneel group close|restart`), on that client: always the popup, in its `Mode::Door` (no key for its
/// first second, the word `yes` and Enter for its yes), its first line saying that a command asked. Refused where a popup is open on the
/// client (`open_long`: tmux returns at once and opens nothing). The number of tabs it counts; `None`: no tab to ask about.
pub fn open_door(
    config: &Config,
    client_name: &str,
    what: &str,
    session: &str,
    of: Of<'_>,
    program: &str,
    far: Far<'_>,
) -> Result<Option<usize>, Error> {
    let c = client(config, client_name)?;
    let got = read_ask(config, client_name, what, session, of, far)?;
    let r = Reach {
        program,
        session,
        x: "C",
        snooze: config.snooze_minutes,
    };
    let targets = got.targets();
    let ask = Ask {
        act: got.act,
        group: got.group.as_deref(),
        targets: &targets,
        panes: &got.panes,
        elsewhere: &got.elsewhere,
        server: &got.server,
        rows: c.height as usize,
        width: c.width,
        here: &got.here,
        session: &got.session,
        far: &got.far,
        far_out: &got.far_out,
        views_far: &got.views_far,
    };
    let Some(m) = question(&ask, &r) else {
        // only other machines' tabs, all left out (asked from an agent's pane, an agent of before): the refusal says which and why
        return left_out(&got.far_out).map(|()| None);
    };
    let n = counted(&ask).len() + got.far.len();
    match open_long(
        config,
        &c,
        &m,
        (what, session, of),
        program,
        true,
        far.person,
    ) {
        Ok(Some(_open)) => Ok(Some(n)),
        Ok(None) => Err(Error::new(
            Code::NoTerminal,
            format!(
                "a popup is open on {client_name} (the panel or another): nothing was asked there, and tmux cleared that popup's title; run it again once it is closed"
            ),
        )),
        Err(e) => Err(Error::new(
            Code::Unknown,
            format!("tmux did not open the question: {e}"),
        )),
    }
}

/// At a yes to a group's question: the tabs of that group on the session's bar are still the ones it listed (`listed`), else nothing is done.
pub fn still_group(
    config: &Config,
    session: &str,
    name: &str,
    listed: &[u32],
) -> Result<(), Error> {
    let mut now: Vec<u32> = read(config, session)?
        .into_iter()
        .filter(|t| t.group.as_deref() == Some(name))
        .map(|t| t.id)
        .collect();
    let mut was = listed.to_vec();
    now.sort_unstable();
    was.sort_unstable();
    if now == was {
        Ok(())
    } else {
        Err(Error::new(
            Code::PaneGone,
            text::GROUP_CHANGED.get().to_owned(),
        ))
    }
}

/// The long question as the popup shows it: its lines, what its yes runs after `bar-menu`, and the tabs it lists.
pub struct Long {
    pub menu: Menu,
    pub words: Vec<String>,
    pub listed: Vec<u32>,
}

/// The long question as the popup shows it, read anew, and what its yes runs: the menu's lines and the words after `bar-menu`.
pub fn long(
    config: &Config,
    client_name: &str,
    what: &str,
    session: &str,
    of: Of<'_>,
    program: &str,
    far: Far<'_>,
) -> Result<Option<Long>, Error> {
    let c = client(config, client_name)?;
    let got = read_ask(config, client_name, what, session, of, far)?;
    let r = Reach {
        program,
        session,
        x: "C",
        snooze: config.snooze_minutes,
    };
    let targets = got.targets();
    let ask = Ask {
        act: got.act,
        group: got.group.as_deref(),
        targets: &targets,
        panes: &got.panes,
        elsewhere: &got.elsewhere,
        server: &got.server,
        rows: c.height as usize,
        width: c.width,
        here: &got.here,
        session: &got.session,
        far: &got.far,
        far_out: &got.far_out,
        views_far: &got.views_far,
    };
    let Some(mut m) = question(&ask, &r) else {
        return left_out(&got.far_out).map(|()| None);
    };
    // the popup answers Keep or the yes only: the views' second yes is the menu's; here it is said how to have it
    if m.entries
        .iter()
        .any(|e| matches!(e, Entry::Item { key: "t", .. }))
    {
        m.entries
            .retain(|e| !matches!(e, Entry::Item { key: "t", .. }));
        let at = m
            .entries
            .iter()
            .position(|e| matches!(e, Entry::Item { .. }))
            .unwrap_or(m.entries.len());
        m.entries.insert(
            at,
            said(
                None,
                text::THERE_BY_PILLS.get().to_owned(),
                Some(theme::text()),
            ),
        );
    }
    let words = yes_words(&ask, &r, &counted(&ask), false);
    Ok(Some(Long {
        menu: m,
        words,
        listed: got.ids.clone(),
    }))
}

/// The long question's yes: what the menu's yes runs (`bar-menu close|restart …`), in tmux's background for that client, so that it goes on
/// when the popup closes.
pub fn answer_yes(
    config: &Config,
    client_name: &str,
    program: &str,
    words: &[String],
) -> Result<(), Error> {
    let line = crate::line::ShellLine::new(
        [program, "bar-menu"]
            .into_iter()
            .chain(words.iter().map(String::as_str)),
    );
    // an empty $TMUX_PANE: the yes is the person's at the question, not the pane's the popup was opened over (the service places it)
    let arg = crate::line::background_arg(
        &[
            ("DANEEL_CLIENT", crate::line::Value::Text(client_name)),
            ("TMUX_PANE", crate::line::Value::Text("")),
        ],
        &line,
    );
    tmux(config, &["run-shell", "-b", &arg]).map(drop)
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
    words: &[&str],
    runtime: Option<&std::path::Path>,
) -> Result<(), Error> {
    let act = Act::of(what).ok_or_else(|| Error::new(Code::Usage, "bar-menu close|restart …"))?;
    // this server's tabs are `@…`; a group's name `=NAME` and other machines' tabs come after them, Close's only
    let tokens: Vec<&str> = words
        .iter()
        .copied()
        .filter(|w| w.starts_with('@'))
        .collect();
    let group = words.iter().find_map(|w| w.strip_prefix('='));
    let far: Vec<&str> = words
        .iter()
        .copied()
        .filter(|w| !w.starts_with('@') && !w.starts_with('='))
        .collect();
    if act != Act::Close && !far.is_empty() {
        return Err(Error::new(
            Code::Usage,
            "bar-menu restart: this machine's tabs only",
        ));
    }
    let here = if tokens.is_empty() {
        Ok(())
    } else {
        act_here(config, client_name, act, session, asked_of, &tokens)
    };
    if far.is_empty() {
        return here;
    }
    let said = crate::far_close::act(config, runtime, crate::far_close::caller()?, group, &far);
    match (here, crate::far_close::told(&said)) {
        (Ok(()), None) => Ok(()),
        (Ok(()), Some(t)) => Err(Error::new(Code::PaneGone, t)),
        (Err(e), None) => Err(e),
        (Err(e), Some(t)) => Err(Error::new(e.code, format!("{}; {t}", e.message))),
    }
}

/// `act`'s part of this server's tabs.
fn act_here(
    config: &Config,
    client_name: &str,
    act: Act,
    session: &str,
    asked_of: &str,
    tokens: &[&str],
) -> Result<(), Error> {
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
