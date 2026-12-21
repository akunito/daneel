//! The command palette (board Palette, docs/img/palette.png): Daneel's actions, every agent's pane and every host, found by a few letters, the ones used
//! often and lately first. `prefix v`.

use crate::cursor::Cursor;
use crate::fuzzy::score;
use crate::recent::Uses;
use daneel_client::menu::{HostState, state_of};
use daneel_client::panel::{Health, HostPanes, ServerId, order, queued, rank, says};
use daneel_core::place::Spot;
use daneel_core::state::AgentState;
use daneel_core::{action, theme};
use daneel_term::{BOLD, Frame, Key, Style, UNDERLINE, columns, rgb};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Action,
    Session,
    Host,
}

impl Kind {
    fn sigil(self) -> char {
        match self {
            Kind::Action => '>',
            Kind::Session => '#',
            Kind::Host => '@',
        }
    }

    fn word(self) -> &'static str {
        match self {
            Kind::Action => "action",
            Kind::Session => "session",
            Kind::Host => "host",
        }
    }
}

/// What Enter does with the selected one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Run {
    Next,
    Back,
    /// Board 46's dialog, in the place of the palette: for that host (`@laptop › new`), else this machine's.
    New(Option<String>),
    /// Boards 37-40's settings popup, in the place of the palette.
    Settings,
    /// `daneel panel [STATE] [--host NAME]`, in the place of the palette.
    Panel {
        state: Option<&'static str>,
        host: Option<String>,
    },
    Show {
        host: String,
        server: ServerId,
        pane: i64,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Then {
    Stay,
    Close,
    /// The selected one, by its id, for `Uses`.
    Run(Run, String),
}

/// Daneel's own, in the order the board's key list has them: id (`:` and a state for the panel's), label, what it runs.
const ACTIONS: [(&str, &str, &str); 9] = [
    ("client.next", "Next that needs you", ""),
    ("client.back", "Back to the previous place", ""),
    ("panel.show", "Daneel panel", ""),
    ("session.new", "New session…", ""),
    ("settings.show", "Settings…", ""),
    ("panel.state", "Panel: only what asks", "asks"),
    ("panel.state", "Panel: only what failed", "error"),
    ("panel.state", "Panel: only what is done", "done"),
    ("panel.state", "Panel: only what works", "working"),
];

pub(crate) struct Item {
    pub(crate) kind: Kind,
    /// For `Uses`: never a name that a pane or a host chose.
    pub(crate) id: String,
    pub(crate) label: String,
    /// Where the state words begin in the label, in characters, and their colour.
    state_at: Option<(usize, Style)>,
    /// The line under the list: bold, then the rest.
    about: (String, String),
    /// What Tab makes of the needle.
    completes: String,
    run: Run,
    key: Option<String>,
    weight: u32,
    lately: bool,
    why_not: Option<Cow<'static, str>>,
}

pub struct Palette {
    pub(crate) items: Vec<Item>,
    pub(crate) needle: String,
    /// Score, item, the matched characters. Kept, not made anew at each key.
    pub(crate) shown: Vec<(i32, usize, u128)>,
    /// Of `shown`, by the item's id.
    pub(crate) cur: Cursor<String>,
    top: usize,
    said: Option<String>,
    uses: Uses,
    keys: Vec<(String, &'static str)>,
    own: Option<String>,
    home: Option<String>,
    now: i64,
    /// Why there are no hosts to look at, until there are.
    no_hosts: Option<Cow<'static, str>>,
    /// Hosts that have not answered yet: what is looked for may be there.
    unread: usize,
    /// Board 43 D: nothing matches, and this item is at most 2 typos away: offered, never run (↓ selects it).
    closest: Option<usize>,
    /// ↓ took it: it is all the list has.
    taken: bool,
    styled: Vec<(char, Style)>,
    right: String,
}

const MAX_NEEDLE: usize = 64;

const fn ink(fg: u32) -> Style {
    Style {
        fg: rgb(fg),
        bg: 0,
        attrs: 0,
    }
}

const fn bold(s: Style) -> Style {
    Style { attrs: BOLD, ..s }
}

fn text_style() -> Style {
    ink(theme::text())
}
fn dim_style() -> Style {
    ink(theme::dim())
}
fn ui_style() -> Style {
    ink(theme::ui())
}
fn rule_style() -> Style {
    ink(theme::line())
}
fn trouble_style() -> Style {
    ink(theme::error())
}
fn matched_style() -> Style {
    Style {
        attrs: UNDERLINE,
        ..ink(theme::ui())
    }
}
/// By `rank`, as the panel's marks.
fn state_inks() -> [Style; 4] {
    [
        ink(theme::asks()),
        ink(theme::error()),
        ink(theme::done()),
        ink(theme::working()),
    ]
}

impl Palette {
    /// `keys`: what this tmux binds to which action (`own::keys`); `own`: this machine's name, `home`: what `~` stands for.
    pub fn new(
        uses: Uses,
        keys: Vec<(String, &'static str)>,
        own: Option<String>,
        home: Option<String>,
        now: i64,
    ) -> Self {
        let mut p = Palette {
            items: Vec::new(),
            needle: String::new(),
            shown: Vec::new(),
            cur: Cursor::default(),
            top: 0,
            said: None,
            closest: None,
            taken: false,
            uses,
            keys,
            own,
            home,
            now,
            no_hosts: Some("the service has not answered yet".into()),
            unread: 0,
            styled: Vec::new(),
            right: String::new(),
        };
        p.build(&[]);
        p
    }

    /// No hosts to show, and why: what `next` says.
    pub fn no_hosts(&mut self, why: &'static str) {
        self.no_hosts = Some(why.into());
        self.unread = 0;
        self.build(&[]);
    }

    /// Every item anew, from what the service says now; the selected one stays selected where it still is.
    pub fn news(&mut self, hosts: &[HostPanes]) {
        self.unread = daneel_client::panel::not_read(hosts);
        self.no_hosts = daneel_client::panel::unread(hosts);
        self.build(hosts);
    }

    fn build(&mut self, hosts: &[HostPanes]) {
        // ↓ took the offered closest one: a search does not find it again
        let offered = self.taken;
        self.items.clear();
        let nothing_waits = !hosts
            .iter()
            .any(|h| h.counts() && h.panes.iter().any(queued));
        for (id, label, state) in ACTIONS {
            let (run, full) = match id {
                "client.next" => (Run::Next, id.to_owned()),
                "client.back" => (Run::Back, id.to_owned()),
                "session.new" => (Run::New(None), id.to_owned()),
                "settings.show" => (Run::Settings, id.to_owned()),
                _ if state.is_empty() => (
                    Run::Panel {
                        state: None,
                        host: None,
                    },
                    id.to_owned(),
                ),
                _ => (
                    Run::Panel {
                        state: Some(state),
                        host: None,
                    },
                    format!("{id}:{state}"),
                ),
            };
            let summary = action::find(id).map_or("", |a| a.summary);
            self.items.push(Item {
                kind: Kind::Action,
                key: self
                    .keys
                    .iter()
                    .find(|k| k.1 == id && state.is_empty())
                    .map(|k| k.0.clone()),
                why_not: (run == Run::Next && nothing_waits)
                    .then(|| self.no_hosts.clone().unwrap_or("nothing needs you".into())),
                id: full,
                label: label.to_owned(),
                state_at: None,
                about: (id.to_owned(), summary.to_owned()),
                completes: label.to_owned(),
                run,
                weight: 0,
                lately: false,
            });
        }
        let mut panes: Vec<(usize, usize)> = Vec::new();
        for (h, host) in hosts.iter().enumerate() {
            if host.server.is_some() {
                panes.extend(
                    (0..host.panes.len())
                        .filter(|&p| host.panes[p].state.is_some())
                        .map(|p| (h, p)),
                );
            }
        }
        panes.sort_by_key(|&(h, p)| order(h, &hosts[h].panes[p]));
        // an entry that reads like another says its session, and then its pane (as the panel's missed list)
        let spots: Vec<Spot> = panes
            .iter()
            .map(|&(h, p)| {
                let pane = &hosts[h].panes[p];
                Spot {
                    label: &hosts[h].name,
                    window: pane.window,
                    name: &pane.window_name,
                    session: &pane.session,
                    pane: pane.pane_id,
                }
            })
            .collect();
        let labels: Vec<String> = spots
            .iter()
            .map(|s| s.place(spots.iter().copied()))
            .collect();
        for (&(h, p), mut label) in panes.iter().zip(labels) {
            let (host, pane) = (&hosts[h], &hosts[h].panes[p]);
            let Some(server) = host.server else { continue };
            let state = pane.state.unwrap_or(AgentState::Idle);
            let (word, why) = says(state);
            let at = label.chars().count() + 3;
            label.push_str(" — ");
            label.push_str(word);
            label.push_str(why);
            let home = self
                .home
                .as_deref()
                .filter(|_| self.own.as_deref() == Some(&host.name));
            let path = match home.and_then(|h| pane.path.strip_prefix(h)) {
                Some(r) if r.is_empty() || r.starts_with('/') => format!("~{r}"),
                _ => pane.path.clone(),
            };
            self.items.push(Item {
                kind: Kind::Session,
                id: format!(
                    "session:{}/{}-{}/{}",
                    host.name, server.pid, server.start_time, pane.pane_id
                ),
                completes: format!("{} {}", host.name, pane.window_name),
                state_at: Some((
                    at,
                    rank(Some(state)).map_or(dim_style(), |r| state_inks()[r]),
                )),
                label,
                about: (path, pane.command.clone()),
                run: Run::Show {
                    host: host.name.clone(),
                    server,
                    pane: pane.pane_id,
                },
                key: None,
                weight: 0,
                lately: false,
                why_not: None,
            });
        }
        for host in hosts {
            let health = match &host.health {
                Health::Ok => format!("answers · {} panes", host.panes.len()),
                Health::Failed(why) | Health::Stuck(why) => why.clone(),
                Health::Unknown => "not heard from yet".to_owned(),
            };
            self.items.push(Item {
                kind: Kind::Host,
                id: format!("host:{}", host.name),
                label: host.name.clone(),
                state_at: None,
                about: (host.name.clone(), health),
                completes: host.name.clone(),
                run: Run::Panel {
                    state: None,
                    host: Some(host.name.clone()),
                },
                key: None,
                weight: 0,
                lately: false,
                why_not: None,
            });
        }
        // board 46: `@laptop › new`, for a host that can take a session
        for host in hosts {
            if !matches!(
                state_of(host, self.own.as_deref()),
                HostState::Here | HostState::Online
            ) {
                continue;
            }
            let label = format!("{} › new", host.name);
            self.items.push(Item {
                kind: Kind::Host,
                id: format!("hostnew:{}", host.name),
                about: (
                    "session.new".to_owned(),
                    format!("New session on {}", host.name),
                ),
                completes: label.clone(),
                label,
                state_at: None,
                run: Run::New(Some(host.name.clone())),
                key: None,
                weight: 0,
                lately: false,
                why_not: None,
            });
        }
        for i in &mut self.items {
            i.weight = self.uses.weight(&i.id, self.now);
            i.lately = self.uses.lately(&i.id, self.now);
        }
        self.refilter();
        if offered
            && self.shown.is_empty()
            && let Some(i) = self
                .cur
                .on()
                .and_then(|id| self.items.iter().position(|i| i.id == *id))
        {
            self.closest = None;
            self.shown.push((0, i, 0));
            self.taken = true;
        }
        self.cur.restart();
        let (items, shown) = (&self.items, &self.shown);
        self.cur.follow(
            |id| shown.iter().position(|s| items[s.1].id == *id),
            |_| (!shown.is_empty()).then_some(0),
            |at| shown.get(at).map(|s| items[s.1].id.clone()),
        );
    }

    fn choose(&mut self, at: usize) {
        let on = self.shown.get(at).map(|s| self.items[s.1].id.clone());
        self.cur.choose(at, on);
    }

    fn refilter(&mut self) {
        let (kind, needle) = match self.needle.chars().next() {
            Some('>') => (Some(Kind::Action), &self.needle[1..]),
            Some('#') => (Some(Kind::Session), &self.needle[1..]),
            Some('@') => (Some(Kind::Host), &self.needle[1..]),
            _ => (None, self.needle.as_str()),
        };
        let needle = needle.trim_start();
        self.shown.clear();
        for (i, it) in self.items.iter().enumerate() {
            if kind.is_some_and(|k| k != it.kind) {
                continue;
            }
            if let Some((s, m)) = score(needle, &it.label) {
                self.shown.push((s, i, m));
            }
        }
        let items = &self.items;
        // By match, then how often and how lately, then actions, sessions, hosts, each in its own order.
        self.shown.sort_by_key(|&(s, i, _)| {
            (
                std::cmp::Reverse(s),
                std::cmp::Reverse(items[i].weight),
                items[i].kind,
                i,
            )
        });
        self.top = 0;
        self.closest = None;
        self.taken = false;
        if self.shown.is_empty() {
            let mut best: Option<(usize, usize)> = None;
            for (i, it) in self.items.iter().enumerate() {
                if kind.is_some_and(|k| k != it.kind) {
                    continue;
                }
                if let Some(d) = crate::fuzzy::typos(needle, &it.label, 2)
                    && best.is_none_or(|(b, _)| d < b)
                {
                    best = Some((d, i));
                }
            }
            self.closest = best.map(|b| b.1);
        }
    }

    fn selected(&self) -> Option<usize> {
        self.shown.get(self.cur.at()).map(|s| s.1)
    }

    pub fn paste(&mut self, text: &str) {
        let before = self.needle.len();
        for c in text.chars().filter(|c| !c.is_control()) {
            if self.needle.len() >= MAX_NEEDLE {
                break;
            }
            self.needle.push(c);
        }
        if self.needle.len() != before {
            self.typed();
        }
    }

    /// The needle is another: whatever the cursor is on now was asked for.
    fn typed(&mut self) {
        self.refilter();
        self.cur = Cursor::default();
        self.choose(0);
    }

    pub fn key(&mut self, k: Key) -> Then {
        self.said = None;
        match k {
            Key::Esc | Key::Ctrl('c') => return Then::Close,
            Key::Tab | Key::Enter if self.selected().is_some() && self.cur.takes_slid() => {
                self.said = Some(crate::model::SLID.to_owned());
            }
            Key::Char(c) if !c.is_control() && self.needle.len() < MAX_NEEDLE => {
                self.needle.push(c);
                self.typed();
            }
            Key::Backspace => {
                if self.needle.pop().is_some() {
                    self.typed();
                }
            }
            Key::Ctrl('u') => {
                self.needle.clear();
                self.typed();
            }
            Key::Up | Key::Ctrl('p') => self.choose(self.cur.at().saturating_sub(1)),
            Key::Down | Key::Ctrl('n') => match self.closest.take() {
                // board 43 D: the closest is offered; ↓ takes it into the list, where ⏎ runs it
                Some(c) if self.shown.is_empty() => {
                    self.shown.push((0, c, 0));
                    self.taken = true;
                    self.choose(0);
                    self.cur.meant();
                }
                _ => {
                    let last = self.shown.len().saturating_sub(1);
                    self.choose((self.cur.at() + 1).min(last));
                }
            },
            Key::Tab => {
                if let Some(i) = self.selected() {
                    let sigil = self
                        .needle
                        .chars()
                        .next()
                        .filter(|c| matches!(c, '>' | '#' | '@'));
                    let mut n: String = sigil.into_iter().collect();
                    n.push_str(&self.items[i].completes);
                    let mut cut = MAX_NEEDLE.min(n.len());
                    while !n.is_char_boundary(cut) {
                        cut -= 1;
                    }
                    n.truncate(cut);
                    let id = self.items[i].id.clone();
                    self.needle = n;
                    self.refilter();
                    let at = self.shown.iter().position(|s| self.items[s.1].id == id);
                    self.choose(at.unwrap_or(0));
                }
            }
            Key::Enter => {
                if self.selected().is_none() {
                    self.said = Some("nothing to run".to_owned());
                }
                if let Some(i) = self.selected() {
                    let it = &self.items[i];
                    match &it.why_not {
                        Some(why) => self.said = Some(why.to_string()),
                        None => return Then::Run(it.run.clone(), it.id.clone()),
                    }
                }
            }
            _ => {}
        }
        Then::Stay
    }

    pub fn say(&mut self, what: &str) {
        self.said = Some(what.to_owned());
    }

    /// One more use of it, now; what is to be saved.
    pub fn used(&mut self, id: &str) -> &Uses {
        self.uses.bump(id, self.now);
        &self.uses
    }

    pub fn render(&mut self, w: usize, h: usize) -> Frame {
        if crate::view::too_small(w, h) {
            return crate::view::small(w, h);
        }
        let mut f = Frame::new(w, h);
        for y in 0..h {
            f.paint(
                y,
                Style {
                    bg: rgb(theme::panel()),
                    ..text_style()
                },
            );
        }
        let count = format!("{} of {}", self.shown.len(), self.items.len());
        let right = w - 1 - columns(&count);
        f.put(right, 0, &count, dim_style(), w);
        let x = f.put(1, 0, "palette", bold(ui_style()), w);
        let field = Style {
            bg: rgb(theme::status()),
            ..text_style()
        };
        let end = right.saturating_sub(2);
        for c in x + 1..end {
            f.put(c, 0, " ", field, 1);
        }
        let room = end.saturating_sub(x + 3);
        let shown = tail(&self.needle, room);
        let c = f.put(x + 2, 0, shown, field, room);
        f.put(
            c,
            0,
            " ",
            Style {
                bg: rgb(theme::text()),
                ..text_style()
            },
            1,
        );
        let big = h >= 12;
        let mut y = 1;
        if big {
            rule(&mut f, 1);
            let mut x = f.put(1, 2, "narrow with a first character:", dim_style(), w);
            for (s, word) in [("> ", "actions"), ("@ ", "hosts"), ("# ", "sessions")] {
                // whole or not at all
                if x + 3 + columns(s) + columns(word) >= w {
                    break;
                }
                x = f.put(x + 3, 2, s, bold(text_style()), w);
                x = f.put(x, 2, word, text_style(), w);
            }
            rule(&mut f, 3);
            y = 4;
        }
        let foot = if big { 5 } else { 1 };
        let rows = h.saturating_sub(y + foot);
        if self.cur.at() < self.top {
            self.top = self.cur.at();
        } else if rows > 0 && self.cur.at() >= self.top + rows {
            self.top = self.cur.at() + 1 - rows;
        }
        if self.shown.is_empty() {
            self.nothing(&mut f, y, big);
        }
        // board 43 D: @ with only this machine behind it
        let hosts_only = self.needle.starts_with('@') && self.needle[1..].trim().is_empty();
        if hosts_only
            && self.no_hosts.is_none()
            && !self.items.iter().any(|i| {
                i.kind == Kind::Host
                    && !i.id.starts_with("hostnew:")
                    && Some(&i.label) != self.own.as_ref()
            })
        {
            let at = y + self.shown.len().min(rows) + 1;
            if at + foot < h {
                let x = f.put(1, at, "@ ", bold(text_style()), w);
                f.put(
                    x,
                    at,
                    "no other host is configured · daneel init --detect",
                    dim_style(),
                    w,
                );
            }
        }
        for r in 0..rows {
            let Some(&(_, i, mask)) = self.shown.get(self.top + r) else {
                break;
            };
            self.row(&mut f, y + r, i, mask, self.top + r == self.cur.at());
        }
        if big {
            rule(&mut f, h - 5);
            match (&self.said, self.selected()) {
                (Some(said), _) => {
                    f.put(1, h - 4, said, trouble_style(), w - 2);
                }
                (None, Some(i)) => {
                    let (head, rest) = &self.items[i].about;
                    let x = f.put(1, h - 4, head, bold(text_style()), w - 2);
                    let x = f.put(x, h - 4, " · ", dim_style(), w - 2);
                    wrap(&mut f, x, h - 4, rest, dim_style());
                }
                (None, None) => {}
            }
            rule(&mut f, h - 2);
        }
        // Small: what went wrong in the place of the keys, as there is no other.
        if !big && let Some(said) = &self.said {
            f.put(1, h - 1, said, trouble_style(), w - 2);
            return f;
        }
        let mut x = 1;
        for (k, word) in [
            (theme::glyph("⏎"), "run"),
            (theme::glyph("↑↓"), "select"),
            ("tab", "complete"),
            ("esc", "close"),
        ] {
            x = f.put(x, h - 1, k, bold(text_style()), w);
            x = (f.put(x + 1, h - 1, word, dim_style(), w) + 3).min(w);
        }
        let why = "ranked by match, then by how often and how lately you used it";
        if big && x + columns(why) < w {
            f.put(w - 1 - columns(why), h - 1, why, dim_style(), w);
        }
        f
    }

    /// Board 43 D: what was typed matches nothing; the closest, if one is at most 2 typos away.
    fn nothing(&self, f: &mut Frame, y: usize, big: bool) {
        let w = f.width();
        let typed = self.needle.trim_start_matches(['>', '#', '@']).trim_start();
        // hosts and sessions are looked for in what the service says
        let known = self.items.iter().any(|i| i.kind == Kind::Host);
        if let Some(why) = &self.no_hosts
            && self.needle.starts_with(['@', '#'])
            && !known
        {
            f.put(1, y, why, dim_style(), w);
            return;
        }
        let x = if typed.is_empty() {
            f.put(1, y, "nothing matches", dim_style(), w)
        } else {
            let x = f.put(1, y, "Nothing matches \"", text_style(), w);
            let x = f.put(x, y, typed, bold(text_style()), w);
            f.put(x, y, "\".", text_style(), w)
        };
        // not read is not empty: a session may be on one of those (the hosts' names are all known)
        if !self.needle.starts_with(['>', '@']) {
            let said = match (&self.no_hosts, self.unread) {
                (_, n @ 1..) => format!("{n} host{} not read yet", if n == 1 { "" } else { "s" }),
                (Some(why), 0) => why.to_string(),
                (None, 0) => String::new(),
            };
            let (x, y) = if big { (1, y + 1) } else { (x + 1, y) };
            f.put(x, y, &said, dim_style(), w);
        }
        if typed.is_empty() {
            return;
        }
        let Some(c) = self.closest.and_then(|c| self.items.get(c)) else {
            return;
        };
        if !big {
            return;
        }
        let x = f.put(1, y + 2, "closest ", dim_style(), w);
        let x = f.put(
            x,
            y + 2,
            &format!("{} ", c.kind.sigil()),
            bold(ui_style()),
            w,
        );
        let x = f.put(x, y + 2, &c.label, bold(text_style()), w);
        let word = match &c.why_not {
            Some(why) => format!("  {} · {why}", c.kind.word()),
            None => format!("  {}", c.kind.word()),
        };
        f.put(x, y + 2, &word, dim_style(), w);
        let x = f.put(1, y + 4, "↓", bold(text_style()), w);
        let x = f.put(x + 1, y + 4, "selects the closest · ", dim_style(), w);
        let x = f.put(x, y + 4, "esc", bold(text_style()), w);
        f.put(x + 1, y + 4, "closes", dim_style(), w);
    }

    fn row(&mut self, f: &mut Frame, y: usize, i: usize, mask: u128, selected: bool) {
        let w = f.width();
        if selected {
            f.paint(
                y,
                Style {
                    bg: rgb(theme::selected()),
                    ..text_style()
                },
            );
        }
        let it = &self.items[i];
        let tail = &mut self.right;
        tail.clear();
        match &it.why_not {
            Some(why) => tail.push_str(why),
            None => {
                for part in [
                    it.key.as_deref(),
                    Some(it.kind.word()),
                    it.lately.then_some("recent"),
                ]
                .into_iter()
                .flatten()
                {
                    if !tail.is_empty() {
                        tail.push_str(" · ");
                    }
                    tail.push_str(part);
                }
            }
        }
        let tail_x = w.saturating_sub(1 + columns(tail));
        f.put(
            1,
            y,
            it.kind.sigil().encode_utf8(&mut [0; 4]),
            dim_style(),
            1,
        );
        self.styled.clear();
        let base = if it.why_not.is_some() {
            dim_style()
        } else {
            text_style()
        };
        for (n, c) in it.label.chars().enumerate() {
            let mut s = match it.state_at {
                Some((at, ink)) if n >= at => ink,
                _ => base,
            };
            if n < 128 && mask >> n & 1 == 1 {
                s = matched_style();
            }
            self.styled.push((c, s));
        }
        let room = tail_x.saturating_sub(4);
        // Cut with a `…`, as the frame's put does: put_styled does not.
        let mut used = 0;
        let mut cut = None;
        for (n, (c, _)) in self.styled.iter().enumerate() {
            used += columns(c.encode_utf8(&mut [0; 4]));
            if cut.is_none() && used > room.saturating_sub(1) {
                cut = Some(n);
            }
            if used > room {
                break;
            }
        }
        if used > room
            && let Some(n) = cut
        {
            self.styled.truncate(n);
            self.styled.push(('…', base));
        }
        f.put_styled(3, y, &self.styled, room);
        f.put(tail_x, y, &self.right, dim_style(), w);
    }
}

fn rule(f: &mut Frame, y: usize) {
    for x in 0..f.width() {
        f.put(x, y, "─", rule_style(), 1);
    }
}

/// The end of a text, in so many columns.
fn tail(s: &str, max: usize) -> &str {
    let mut at = s.len();
    let mut used = 0;
    for (i, c) in s.char_indices().rev() {
        used += columns(c.encode_utf8(&mut [0; 4]));
        if used > max {
            break;
        }
        at = i;
    }
    &s[at..]
}

/// Over this line and the next, by words; what does not fit ends in the frame's `…`.
fn wrap(f: &mut Frame, x: usize, y: usize, text: &str, style: Style) {
    let w = f.width().saturating_sub(1);
    let mut cut = 0;
    let mut used = x;
    for (i, word) in text.split_inclusive(' ').scan(0, |at, word| {
        let start = *at;
        *at += word.len();
        Some((start, word))
    }) {
        let n = columns(word.trim_end());
        if used + n > w {
            break;
        }
        used += columns(word);
        cut = i + word.len();
    }
    f.put(x, y, text[..cut].trim_end(), style, w.saturating_sub(x));
    f.put(
        1,
        y + 1,
        text[cut..].trim_start(),
        style,
        w.saturating_sub(1),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_client::panel::{Answer, from_wire};

    const NOW: i64 = 1_800_000_000;

    fn hosts(b_state: &str) -> Vec<HostPanes> {
        let pane = |id: u32, name: &str, state: &str| {
            format!(
                r#"{{"session":"s","window":{id},"pane_id":{id},"window_name":"{name}","command":"claude","state":{state},"path":"/h/x","title":"t","activity":5}}"#
            )
        };
        let host = |name: &str, panes: &str| {
            format!(
                r#"{{"host":"{name}","ok":true,"current":true,"age_ms":1,"server":{{"pid":7,"start_time":9}},"panes":[{panes}]}}"#
            )
        };
        let all = format!(
            r#"{{"hosts":[{},{}]}}"#,
            host("host-a", &pane(1, "api", r#""working""#)),
            host("host-b", &pane(2, "mobile", b_state)),
        );
        match from_wire(&daneel_json::parse(&all).expect("JSON")) {
            Some(Answer::Hosts(h)) => h,
            other => panic!("{other:?}"),
        }
    }

    fn palette(uses: &str, b_state: &str) -> Palette {
        let mut p = Palette::new(
            Uses::parse(uses),
            Vec::new(),
            Some("host-a".to_owned()),
            None,
            NOW,
        );
        p.news(&hosts(b_state));
        p
    }

    fn typed(p: &mut Palette, s: &str) {
        for c in s.chars() {
            p.key(Key::Char(c));
        }
    }

    fn labels(p: &Palette) -> Vec<&str> {
        p.shown
            .iter()
            .map(|s| p.items[s.1].label.as_str())
            .collect()
    }

    /// F6: panes that read alike say their session, then their pane; the others stay as they were.
    #[test]
    fn alike_panes_are_told_apart() {
        let pane = |session: &str, window: i64, id: i64, name: &str| {
            format!(
                r#"{{"session":"{session}","window":{window},"pane_id":{id},"window_name":"{name}","command":"claude","state":"working","path":"/h/x","title":"t","activity":5}}"#
            )
        };
        let all = format!(
            r#"{{"hosts":[{{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{{"pid":7,"start_time":9}},"panes":[{},{},{},{},{}]}}]}}"#,
            pane("main", 1, 1, "agent"),
            pane("work", 1, 2, "agent"),
            pane("main", 2, 3, "vim"),
            pane("main", 3, 4, "web"),
            pane("main", 3, 5, "web"),
        );
        let hosts = match from_wire(&daneel_json::parse(&all).expect("JSON")) {
            Some(Answer::Hosts(h)) => h,
            other => panic!("{other:?}"),
        };
        let mut p = Palette::new(Uses::parse(""), Vec::new(), None, None, NOW);
        p.news(&hosts);
        let mut got: Vec<&str> = p
            .items
            .iter()
            .filter(|i| i.kind == Kind::Session)
            .map(|i| i.label.split(" — ").next().unwrap_or(""))
            .collect();
        got.sort_unstable();
        assert_eq!(
            got,
            [
                "host-a 2 vim",
                "host-a main:1 agent",
                "host-a main:3 web %4",
                "host-a main:3 web %5",
                "host-a work:1 agent"
            ]
        );
    }

    /// Board 46: the palette's new session opens the dialog in its place.
    #[test]
    fn new_session_from_the_palette() {
        let mut p = palette("", r#""ask""#);
        typed(&mut p, ">new session");
        assert_eq!(labels(&p).first(), Some(&"New session…"));
        assert!(
            matches!(p.key(Key::Enter), Then::Run(Run::New(None), ref id) if id == "session.new")
        );
    }

    /// Board 46: `@host-b › new` opens the dialog for that host; a host that cannot take one has no such line.
    #[test]
    fn new_session_for_a_host_from_the_palette() {
        let mut p = palette("", r#""ask""#);
        typed(&mut p, "@host-b › new");
        assert_eq!(labels(&p).first(), Some(&"host-b › new"));
        assert!(matches!(p.key(Key::Enter), Then::Run(Run::New(Some(ref h)), _) if h == "host-b"));
        let mut p = palette("", r#""ask""#);
        p.news(&{
            let mut h = hosts(r#""ask""#);
            h[1].health = Health::Failed("down".to_owned());
            h[1].age = Some(std::time::Duration::from_secs(10_000));
            h
        });
        typed(&mut p, "@host-b › new");
        assert!(!labels(&p).contains(&"host-b › new"), "{:?}", labels(&p));
    }

    /// Board 43 D: nothing matches. It says so and offers the closest (at most 2 typos away), never runs it: ↓ selects it, then ⏎. ⏎ on
    /// nothing says "nothing to run".
    #[test]
    fn nothing_matches_offers_the_closest() {
        let mut p = palette("", r#""ask""#);
        typed(&mut p, ">bakc to");
        assert!(p.shown.is_empty());
        let t = text(&p.render(80, 20));
        for want in [
            "Nothing matches \"bakc to\".",
            "closest",
            "Back to the previous place",
            "↓ selects the closest",
        ] {
            assert!(t.contains(want), "{want}:\n{t}");
        }
        assert!(matches!(p.key(Key::Enter), Then::Stay));
        assert_eq!(p.said.as_deref(), Some("nothing to run"));
        p.key(Key::Down);
        assert_eq!(labels(&p), ["Back to the previous place"]);
        assert!(matches!(p.key(Key::Enter), Then::Run(..)));
        // three typos: nothing is offered
        let mut p = palette("", r#""ask""#);
        typed(&mut p, ">xyzzy");
        assert!(!text(&p.render(80, 20)).contains("closest"));
        p.key(Key::Down);
        assert!(p.shown.is_empty());
    }

    /// Board 43 D: a sigil with nothing behind it says why, and what to do.
    #[test]
    fn no_other_host_says_how_to_add_one() {
        let mut p = Palette::new(
            Uses::default(),
            Vec::new(),
            Some("host-a".to_owned()),
            None,
            NOW,
        );
        p.news(&hosts(r#""ask""#)[..1]);
        typed(&mut p, "@");
        let t = text(&p.render(80, 20));
        assert!(
            t.contains("no other host is configured · daneel init --detect"),
            "{t}"
        );
        let mut p = palette("", r#""ask""#);
        typed(&mut p, "@");
        assert!(!text(&p.render(80, 20)).contains("no other host"));
    }

    #[test]
    fn a_first_character_narrows() {
        let mut p = palette("", r#""ask""#);
        typed(&mut p, "#");
        assert!(p.shown.iter().all(|s| p.items[s.1].kind == Kind::Session) && p.shown.len() == 2);
        p.key(Key::Ctrl('u'));
        typed(&mut p, "@host-b");
        assert_eq!(labels(&p), ["host-b", "host-b › new"]);
        p.key(Key::Ctrl('u'));
        typed(&mut p, "> back");
        assert_eq!(labels(&p), ["Back to the previous place"]);
    }

    #[test]
    fn used_often_and_lately_comes_first() {
        let p = palette("", r#""ask""#);
        assert_eq!(labels(&p)[0], "Next that needs you");
        let p = palette(
            &format!("client.back 3 {NOW}\nhost:host-b 9 {}\n", NOW - 30 * 86_400),
            r#""ask""#,
        );
        assert_eq!(labels(&p)[0], "Back to the previous place");
        // A month ago counts less than three times today.
        assert!(
            p.items
                .iter()
                .find(|i| i.id == "host:host-b")
                .expect("there")
                .weight
                < p.items[1].weight
        );
        // A better match first, however often the other one was used.
        let mut p = palette(&format!("client.back 50 {NOW}\n"), r#""ask""#);
        typed(&mut p, "pa");
        assert_eq!(labels(&p)[0], "Panel: only what asks");
    }

    #[test]
    fn tab_completes_to_where_it_is_and_keeps_it() {
        let mut p = palette("", r#""ask""#);
        typed(&mut p, "#mob");
        p.key(Key::Tab);
        assert_eq!(p.needle, "#host-b mobile");
        assert_eq!(labels(&p), ["host-b 2 mobile — asks"]);
    }

    #[test]
    fn what_enter_does() {
        let mut p = palette("", r#""ask""#);
        typed(&mut p, "#mob");
        match p.key(Key::Enter) {
            Then::Run(Run::Show { host, server, pane }, id) => {
                assert_eq!(
                    (host.as_str(), server, pane),
                    (
                        "host-b",
                        ServerId {
                            pid: 7,
                            start_time: 9
                        },
                        2
                    )
                );
                assert_eq!(id, "session:host-b/7-9/2");
            }
            _ => panic!("not shown"),
        }
        p.key(Key::Ctrl('u'));
        typed(&mut p, "@host-b");
        assert!(
            matches!(p.key(Key::Enter), Then::Run(Run::Panel { state: None, host: Some(h) }, _) if h == "host-b")
        );
        p.key(Key::Ctrl('u'));
        typed(&mut p, ">only what is done");
        assert!(
            matches!(p.key(Key::Enter), Then::Run(Run::Panel { state: Some("done"), host: None }, ref id) if id == "panel.state:done")
        );
        assert!(matches!(p.key(Key::Esc), Then::Close));
    }

    #[test]
    fn next_says_when_nothing_waits() {
        let mut p = palette("", r#""busy""#);
        typed(&mut p, ">next");
        assert!(matches!(p.key(Key::Enter), Then::Stay));
        assert_eq!(p.said.as_deref(), Some("nothing needs you"));
        let mut p = palette("", r#""done""#);
        typed(&mut p, ">next");
        assert!(matches!(p.key(Key::Enter), Then::Run(Run::Next, _))); // A snoozed ask is off the queue: nothing waits.
        let mut p = palette("", r#""ask","snoozed_until":9999999999"#);
        typed(&mut p, ">next");
        assert!(matches!(p.key(Key::Enter), Then::Stay));
        assert_eq!(p.said.as_deref(), Some("nothing needs you"));
    }

    fn text(f: &Frame) -> String {
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
            .collect()
    }

    /// Audit of 583b583: what Enter says reaches a small popup too (it overflowed below 48 columns); under 24 columns there is only
    /// board 44's "too small".
    #[test]
    fn small_and_still_says_why() {
        let mut p = palette("", r#""ask""#);
        p.say("that pane is gone");
        for w in [24, 30, 40, 47, 60] {
            let f = p.render(w, 8);
            assert!(
                text(&f)
                    .lines()
                    .last()
                    .is_some_and(|l| l.contains("that pane")),
                "{w}: {}",
                text(&f)
            );
        }
    }

    /// Audit of hc5, the class: without an answer the palette does not say that there is no other host or that nothing matches.
    #[test]
    fn a_search_without_an_answer_says_why() {
        for first in [true, false] {
            for q in ["@", "@host-b", "#x"] {
                let mut p = Palette::new(Uses::default(), Vec::new(), None, None, NOW);
                if !first {
                    p.no_hosts("old settings: daneel client reload");
                }
                typed(&mut p, q);
                let t = text(&p.render(60, 24));
                assert!(
                    !t.contains("no other host") && !t.to_lowercase().contains("nothing matches"),
                    "{q}: {t}"
                );
                let why = if first {
                    "the service has not answered yet"
                } else {
                    "old settings: daneel client reload"
                };
                assert!(t.contains(why), "{q}: {t}");
            }
        }
    }

    /// Re-audit of hc5: a search with no sigil looks for hosts and sessions too, and one host of three is not every host.
    #[test]
    fn a_search_with_hosts_not_read_says_so() {
        for (w, h) in [(100, 24), (100, 10)] {
            let mut p = Palette::new(Uses::default(), Vec::new(), None, None, NOW);
            p.no_hosts("old settings: daneel client reload");
            typed(&mut p, "zzqqzz");
            let t = text(&p.render(w, h));
            assert!(t.contains("old settings: daneel client reload"), "{t}");
            let mut p = palette("", r#""busy""#);
            let mut hosts = from_wire(
                &daneel_json::parse(
                    r#"{"hosts":[{"host":"host-a","current":true,"age_ms":1,"server":{"pid":1,"start_time":2},"panes":[]},{"host":"host-b","ok":false,"current":false}]}"#,
                )
                .expect("JSON"),
            );
            let Some(daneel_client::panel::Answer::Hosts(hosts)) = hosts.take() else {
                panic!("no hosts");
            };
            p.news(&hosts);
            typed(&mut p, ">next");
            p.key(Key::Enter);
            assert_eq!(p.said.as_deref(), Some("nothing yet · 1 host not read"));
            for _ in 0..5 {
                p.key(Key::Backspace);
            }
            typed(&mut p, "zzqqzz");
            let t = text(&p.render(w, h));
            assert!(t.contains("1 host not read"), "{t}");
            // then the service itself is the reason
            p.no_hosts("old settings: daneel client reload");
            let t = text(&p.render(w, h));
            assert!(t.contains("old settings") && !t.contains("not read"), "{t}");
            p.news(&hosts);
            // every host's name is known, its sessions are not
            for (q, unread) in [("#", true), ("#zzqqzz", true), ("@zzqqzz", false)] {
                p.needle.clear();
                typed(&mut p, q);
                let t = text(&p.render(w, h));
                assert!(t.to_lowercase().contains("nothing matches"), "{q}: {t}");
                assert_eq!(t.contains("1 host not read"), unread, "{q}: {t}");
            }
        }
    }

    #[test]
    fn next_says_why_before_any_answer() {
        let mut p = Palette::new(Uses::default(), Vec::new(), None, None, NOW);
        typed(&mut p, ">next");
        p.key(Key::Enter);
        assert_eq!(p.said.as_deref(), Some("the service has not answered yet"));
        p.no_hosts("the service is not running: daneel client run");
        p.key(Key::Enter);
        assert_eq!(
            p.said.as_deref(),
            Some("the service is not running: daneel client run")
        );
    }

    #[test]
    fn home_is_a_whole_directory() {
        let mut p = Palette::new(
            Uses::default(),
            Vec::new(),
            Some("host-a".to_owned()),
            Some("/h".to_owned()),
            NOW,
        );
        p.news(&hosts(r#""ask""#));
        let about = |p: &Palette, n: &str| {
            p.items
                .iter()
                .find(|i| i.label.starts_with(n))
                .map(|i| i.about.0.clone())
        };
        assert_eq!(about(&p, "host-a").as_deref(), Some("~/x"));
        let mut p = Palette::new(
            Uses::default(),
            Vec::new(),
            Some("host-a".to_owned()),
            Some("/h/x".to_owned()),
            NOW,
        );
        p.news(&hosts(r#""ask""#));
        assert_eq!(about(&p, "host-a").as_deref(), Some("~"));
        let mut p = Palette::new(
            Uses::default(),
            Vec::new(),
            Some("host-a".to_owned()),
            Some("/".to_owned()),
            NOW,
        );
        p.news(&hosts(r#""ask""#));
        assert_eq!(about(&p, "host-a").as_deref(), Some("/h/x"));
    }

    /// F0's class: the chosen session goes, and Enter does not run what slid to the top; the second one is meant. The offered closest one,
    /// taken with ↓, stays taken through news.
    #[test]
    fn enter_does_not_run_what_slid_under_the_cursor() {
        let mut p = palette("", r#""ask""#);
        typed(&mut p, "#");
        while !p
            .selected()
            .is_some_and(|i| p.items[i].label.starts_with("host-b"))
        {
            let was = p.cur.at();
            p.key(Key::Down);
            assert_ne!(was, p.cur.at(), "host-b is listed");
        }
        p.news(&hosts(r#""ask""#)[..1]);
        assert_eq!(p.key(Key::Enter), Then::Stay);
        assert_eq!(p.said.as_deref(), Some(crate::model::SLID));
        assert!(matches!(p.key(Key::Enter), Then::Run(..)));
        // tab completes what is chosen: it is not for another either (audit A4); news that says the same changes nothing
        let mut p = palette("", r#""ask""#);
        typed(&mut p, "#mobile");
        typed(&mut p, "");
        p.key(Key::Ctrl('u'));
        typed(&mut p, "#");
        while !p
            .selected()
            .is_some_and(|i| p.items[i].label.starts_with("host-b"))
        {
            p.key(Key::Down);
        }
        p.news(&hosts(r#""ask""#)[..1]);
        p.news(&hosts(r#""ask""#)[..1]);
        assert_eq!(p.key(Key::Tab), Then::Stay);
        assert_eq!(p.needle, "#");
        assert_eq!(p.said.as_deref(), Some(crate::model::SLID));
        // a paste is a choice (audit A5)
        let mut p = palette("", r#""ask""#);
        typed(&mut p, "#mobile");
        p.news(&hosts(r#""ask""#)[..1]);
        while p.needle.len() > 1 {
            p.key(Key::Backspace);
        }
        p.news(&hosts(r#""ask""#));
        typed(&mut p, "mobile");
        p.news(&hosts(r#""ask""#)[..1]);
        p.needle.truncate(1);
        p.paste("api");
        assert!(matches!(p.key(Key::Enter), Then::Run(Run::Show { .. }, _)));
        // typing is a choice
        let mut p = palette("", r#""ask""#);
        typed(&mut p, "#mobile");
        p.news(&hosts(r#""ask""#)[..1]);
        p.key(Key::Ctrl('u'));
        typed(&mut p, "#api");
        assert!(matches!(p.key(Key::Enter), Then::Run(Run::Show { .. }, _)));
        // the closest
        let mut p = palette("", r#""ask""#);
        typed(&mut p, "Bakc to the previous place");
        assert!(p.shown.is_empty() && p.closest.is_some());
        p.key(Key::Down);
        p.news(&hosts(r#""ask""#));
        assert!(matches!(p.key(Key::Enter), Then::Run(Run::Back, _)));
    }

    #[test]
    fn a_label_cut_says_so() {
        let mut p = palette("", r#""ask""#);
        typed(&mut p, "#mob");
        let f = p.render(26, 8);
        assert!(text(&f).contains("…"), "{}", text(&f));
    }

    #[test]
    fn a_paste_is_only_text() {
        let mut p = palette("", r#""ask""#);
        p.paste("mo\u{1b}[2J\nbile");
        assert_eq!(p.needle, "mo[2Jbile");
        p.paste(&"x".repeat(200));
        assert_eq!(p.needle.len(), MAX_NEEDLE);
    }

    /// Audit of R6: a movement key on a list that is empty forgets nothing: what comes there later was chosen by nobody.
    #[test]
    fn a_move_on_an_empty_list_chooses_nothing() {
        for k in [None, Some(Key::Down), Some(Key::Up)] {
            let mut p = palette("", r#""ask""#);
            typed(&mut p, "#mobile");
            assert_eq!(p.shown.len(), 1);
            p.news(&hosts(r#""ask""#)[..1]);
            assert_eq!(p.shown.len(), 0);
            if let Some(k) = k {
                p.key(k);
            }
            let mut other = hosts(r#""ask""#);
            other[1].panes[0].pane_id = 9;
            p.news(&other);
            assert_eq!(p.shown.len(), 1);
            assert!(matches!(p.key(Key::Enter), Then::Stay), "{k:?}");
            assert_eq!(p.said.as_deref(), Some(crate::model::SLID), "{k:?}");
            // typing is a choice
            p.news(&hosts(r#""ask""#)[..1]);
            other[1].panes[0].pane_id = 10;
            p.news(&other);
            p.key(Key::Backspace);
            assert!(
                matches!(p.key(Key::Enter), Then::Run(..)),
                "{k:?}: {:?}",
                p.said
            );
        }
    }
}
