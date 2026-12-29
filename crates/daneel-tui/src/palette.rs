//! The command palette (board Palette, docs/img/palette.png): Daneel's actions, every agent's pane and every host, found by a few letters, the ones used
//! often and lately first. `prefix v`.

use crate::cursor::Cursor;
use crate::erase::erase;
use crate::find::{Finding, Step};
use crate::fuzzy::{score, whole};
use crate::recent::Uses;
use daneel_client::menu::{HostState, state_of};
use daneel_client::panel::{Health, HostPanes, PaneRow, ServerId, order, queued, rank, says};
use daneel_core::place::Spot;
use daneel_core::{action, theme};
use daneel_i18n::palette as t;
use daneel_term::{BOLD, Frame, Key, Style, UNDERLINE, columns, rgb};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Action,
    Session,
    Host,
    /// A group of tabs (`@daneel_group`): found by its name, or after `group:`; Enter goes to its first tab.
    Group,
}

impl Kind {
    fn sigil(self) -> char {
        match self {
            Kind::Action => '>',
            Kind::Session => '#',
            Kind::Host => '@',
            Kind::Group => '▸',
        }
    }

    fn word(self) -> &'static str {
        match self {
            Kind::Action => t::KIND_ACTION.get(),
            Kind::Session => t::KIND_SESSION.get(),
            Kind::Host => t::KIND_HOST.get(),
            Kind::Group => t::KIND_GROUP.get(),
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
    /// Send a file's popup for the tab the palette was opened over, in the place of the palette.
    SendFile,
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
    /// Find in conversations…: the palette takes words in place of its list (find.rs).
    Find,
    /// A found conversation that no pane holds: Continue here, as the panel's ended list does (the lease asked off the drawing thread).
    Continue {
        host: String,
        id: daneel_client::SessionId,
        path: String,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Then {
    Stay,
    Close,
    /// The selected one, by its id, for `Uses`.
    Run(Run, String),
    /// Find in conversations: search every host for these words off the drawing thread, and hand the answer to `found` with `ask`.
    Find {
        words: Vec<String>,
        ask: u64,
    },
}

/// Daneel's own, in the order the board's key list has them: id (`:` and a state for the panel's), label, what it runs.
const ACTIONS: [(&str, &daneel_i18n::T, &str); 11] = [
    ("client.next", &t::NEXT_THAT_NEEDS_YOU, ""),
    ("client.back", &t::BACK_TO_PREVIOUS, ""),
    ("panel.show", &t::DANEEL_PANEL_ACTION, ""),
    ("session.new", &t::NEW_SESSION, ""),
    ("session.find", &t::FIND_IN_CONVERSATIONS, ""),
    ("file.send", &t::SEND_A_FILE, ""),
    ("settings.show", &t::SETTINGS, ""),
    ("panel.state", &t::PANEL_ASKS, "asks"),
    ("panel.state", &t::PANEL_FAILED, "error"),
    ("panel.state", &t::PANEL_DONE, "done"),
    ("panel.state", &t::PANEL_WORKING, "working"),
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
    /// A session's: its tab's session and its folder's name, found too (release check of f893cde, F1).
    also: [String; 2],
    /// A tab without an agent: listed when something is typed, or after `#`.
    pub(crate) tab: bool,
    /// An action listed only when something is typed, after `>` or when used lately: Send a file… (in the first screen it pushed every
    /// pane out of it), Find in conversations… (an eleventh action there pushed the first pane out of a 90% popup of an 80x24 client:
    /// tests/open.rs the_palette_finds_and_goes, 2026-12-27).
    typed: bool,
    /// Where the name ends in the label, in characters: what comes after it (the pane's number, where two read alike, and the state) is not cut.
    name_end: usize,
    /// Its tab, by numbers alone: what the cursor stays on when an agent begins or ends there, or another pane of it is active.
    pub(crate) of: String,
}

/// What was chosen: a tab, or the agent in a pane. When the agent ends its tab is listed in its place, and is still that agent's pane and no other
/// (audit: in three steps the cursor went to the agent of another pane, each of which looked right by itself).
/// An agent is known by its pane: one that ends and another that begins in the same pane are one to it, as nothing else names an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Known {
    pub(crate) id: String,
    pub(crate) of: String,
    /// Where Enter goes.
    pub(crate) pane: Option<i64>,
    pub(crate) agent: bool,
}

impl Known {
    fn same_tab(&self, i: &Item) -> bool {
        !self.of.is_empty() && i.of == self.of
    }

    /// Whether the item is still that. A tab is, whichever pane of it is active now; else it takes the same pane.
    fn is(&self, i: &Item) -> bool {
        (i.id == self.id && !self.agent)
            || ((i.id == self.id || self.same_tab(i)) && i.pane() == self.pane)
    }
}

impl Item {
    pub(crate) fn known(&self) -> Known {
        Known {
            id: self.id.clone(),
            of: self.of.clone(),
            pane: self.pane(),
            agent: self.kind == Kind::Session && !self.tab,
        }
    }

    fn pane(&self) -> Option<i64> {
        match self.run {
            Run::Show { pane, .. } => Some(pane),
            _ => None,
        }
    }
}

/// Of `Item::also`, as the row says them.
const ALSO: [&daneel_i18n::T; 2] = [&t::ALSO_SESSION, &t::ALSO_FOLDER];

/// Where a row matched, for its marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Hit {
    /// Characters, as bits: of the label, or of what `also` has there.
    mask: u128,
    also: Option<usize>,
}

pub struct Palette {
    pub(crate) items: Vec<Item>,
    pub(crate) needle: String,
    /// Score, item, where it matched. Kept, not made anew at each key.
    pub(crate) shown: Vec<(i32, usize, Hit)>,
    /// Of `shown`.
    pub(crate) cur: Cursor<Known>,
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
    /// And which of its `also` it is close by.
    closest: Option<(usize, Option<usize>)>,
    /// ↓ took it: it is all the list has.
    taken: bool,
    styled: Vec<(char, Style)>,
    right: String,
    /// Find in conversations, while it is on: it takes the keys and the frame.
    find: Option<Finding>,
}

const MAX_NEEDLE: usize = 64;

const fn ink(fg: u32) -> Style {
    Style {
        fg: rgb(fg),
        bg: 0,
        attrs: 0,
    }
}

pub(crate) const fn bold(s: Style) -> Style {
    Style { attrs: BOLD, ..s }
}

pub(crate) fn text_style() -> Style {
    ink(theme::text())
}
pub(crate) fn dim_style() -> Style {
    ink(theme::dim())
}
pub(crate) fn ui_style() -> Style {
    ink(theme::ui())
}
fn rule_style() -> Style {
    ink(theme::line())
}
pub(crate) fn trouble_style() -> Style {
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
            no_hosts: Some(t::SERVICE_NOT_ANSWERED.get().into()),
            unread: 0,
            styled: Vec::new(),
            right: String::new(),
            find: None,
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
        if let Some(f) = &mut self.find {
            f.news(hosts);
        }
        self.unread = daneel_client::panel::not_read(hosts);
        self.no_hosts = daneel_client::panel::unread(hosts);
        self.build(hosts);
    }

    fn build(&mut self, hosts: &[HostPanes]) {
        // ↓ took the offered closest one: a search does not find it again
        let offered = self.shown.first().filter(|_| self.taken).map(|s| s.2.also);
        self.items.clear();
        let nothing_waits = !hosts
            .iter()
            .any(|h| h.counts() && h.panes.iter().any(queued));
        for (id, label, state) in ACTIONS {
            let (run, full) = match id {
                "client.next" => (Run::Next, id.to_owned()),
                "client.back" => (Run::Back, id.to_owned()),
                "session.new" => (Run::New(None), id.to_owned()),
                "session.find" => (Run::Find, id.to_owned()),
                "file.send" => (Run::SendFile, id.to_owned()),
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
            // in the language set; the registry's English for an action the table has not (a test holds the table whole)
            let summary = daneel_i18n::actions::summary(id)
                .or_else(|| action::find(id).map(|a| a.summary))
                .unwrap_or("");
            self.items.push(Item {
                kind: Kind::Action,
                key: self
                    .keys
                    .iter()
                    .find(|k| k.1 == id && state.is_empty())
                    .map(|k| k.0.clone()),
                why_not: (run == Run::Next && nothing_waits).then(|| {
                    self.no_hosts
                        .clone()
                        .unwrap_or(t::NOTHING_NEEDS_YOU.get().into())
                }),
                id: full,
                label: label.get().to_owned(),
                state_at: None,
                about: (id.to_owned(), summary.to_owned()),
                completes: label.get().to_owned(),
                run,
                weight: 0,
                lately: false,
                also: Default::default(),
                tab: false,
                typed: matches!(id, "file.send" | "session.find"),
                of: String::new(),
                name_end: usize::MAX,
            });
        }
        let mut panes: Vec<(usize, usize)> = Vec::new();
        // then every tab that has none, by the pane that is active in it: going there changes nothing in it
        let mut tabs: Vec<(usize, usize)> = Vec::new();
        for (h, host) in hosts.iter().enumerate() {
            if host.server.is_none() {
                continue;
            }
            let agent = |p: &&PaneRow| p.agent();
            panes.extend(
                (0..host.panes.len())
                    .filter(|&p| agent(&&host.panes[p]))
                    .map(|p| (h, p)),
            );
            let mut of: Vec<usize> = (0..host.panes.len()).collect();
            let tab = |p: usize| (&host.panes[p].session, host.panes[p].window);
            of.sort_by(|&a, &b| tab(a).cmp(&tab(b)));
            for same in of.chunk_by(|&a, &b| tab(a) == tab(b)) {
                if same.iter().all(|&p| !host.panes[p].agent()) {
                    let active = same.iter().find(|&&p| host.panes[p].active);
                    tabs.extend(active.or(same.first()).map(|&p| (h, p)));
                }
            }
        }
        panes.sort_by_key(|&(h, p)| order(h, &hosts[h].panes[p]));
        panes.append(&mut tabs);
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
            let name_end = label
                .strip_suffix(&format!(" %{}", pane.pane_id))
                .unwrap_or(&label)
                .chars()
                .count();
            let state_at = pane.state.map(|state| {
                let (word, why) = says(state);
                let at = label.chars().count() + 3;
                label.push_str(" — ");
                label.push_str(word);
                label.push_str(why);
                (
                    at,
                    rank(Some(state)).map_or(dim_style(), |r| state_inks()[r]),
                )
            });
            let home = self
                .home
                .as_deref()
                .filter(|_| self.own.as_deref() == Some(&host.name));
            let path = match home.and_then(|h| pane.path.strip_prefix(h)) {
                Some(r) if r.is_empty() || r.starts_with('/') => format!("~{r}"),
                _ => pane.path.clone(),
            };
            let pane_id = format!(
                "session:{}/{}-{}/{}",
                host.name, server.pid, server.start_time, pane.pane_id
            );
            // an older service sends no number for the tab: it is known by its pane then
            let tab_id = if pane.tab < 0 {
                String::new()
            } else {
                format!(
                    "tab:{}/{}-{}/{}",
                    host.name, server.pid, server.start_time, pane.tab
                )
            };
            self.items.push(Item {
                kind: Kind::Session,
                // a tab without an agent by itself: another of its panes may be active the next time
                id: if pane.agent() || tab_id.is_empty() {
                    pane_id
                } else {
                    tab_id.clone()
                },
                completes: format!("{} {}", host.name, pane.window_name),
                state_at,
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
                also: [
                    pane.session.clone(),
                    pane.path.rsplit('/').next().unwrap_or("").to_owned(),
                ],
                tab: !pane.agent(),
                typed: false,
                of: tab_id,
                name_end,
                why_not: None,
            });
        }
        for host in hosts {
            let health = match &host.health {
                Health::Ok => {
                    let n = host.panes.len();
                    t::HEALTH_OK.fill(n as u64, &[&n]).to_string()
                }
                Health::Failed(why) | Health::Stuck(why) => why.clone(),
                Health::Unknown => t::NOT_HEARD.get().to_owned(),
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
                also: Default::default(),
                tab: false,
                typed: false,
                of: String::new(),
                name_end: usize::MAX,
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
            let label = t::NEW_AT.fill(&[&host.name]).to_string();
            self.items.push(Item {
                kind: Kind::Host,
                id: format!("hostnew:{}", host.name),
                about: (
                    "session.new".to_owned(),
                    t::NEW_SESSION_ON_HOST.fill(&[&host.name]).to_string(),
                ),
                completes: label.clone(),
                label,
                state_at: None,
                run: Run::New(Some(host.name.clone())),
                key: None,
                weight: 0,
                lately: false,
                also: Default::default(),
                tab: false,
                typed: false,
                of: String::new(),
                name_end: usize::MAX,
                why_not: None,
            });
        }
        // each group by its first tab: this machine's first, then by session and number, its active pane (as the panel's folder orders them)
        let own = self.own.as_deref();
        let first = |h: usize, p: usize| {
            let (x, q) = (&hosts[h], &hosts[h].panes[p]);
            (
                own != Some(x.name.as_str()),
                h,
                q.session.as_str(),
                q.window,
                !q.active,
            )
        };
        let mut groups: Vec<(&str, usize, usize, Vec<usize>)> = Vec::new();
        for (h, host) in hosts.iter().enumerate() {
            if host.server.is_none() {
                continue;
            }
            for (p, pane) in host.panes.iter().enumerate() {
                let Some(g) = pane.group.as_deref() else {
                    continue;
                };
                match groups.iter_mut().find(|e| e.0 == g) {
                    Some(e) => {
                        if first(h, p) < first(e.1, e.2) {
                            (e.1, e.2) = (h, p);
                        }
                        if !e.3.contains(&h) {
                            e.3.push(h);
                        }
                    }
                    None => groups.push((g, h, p, vec![h])),
                }
            }
        }
        for (name, h, p, mut machines) in groups {
            let (host, pane) = (&hosts[h], &hosts[h].panes[p]);
            let Some(server) = host.server else { continue };
            machines.sort_by_key(|&m| (own != Some(hosts[m].name.as_str()), m));
            let on: Vec<&str> = machines.iter().map(|&m| hosts[m].name.as_str()).collect();
            let completes = format!("group:{name}");
            self.items.push(Item {
                kind: Kind::Group,
                id: completes.clone(),
                label: name.to_owned(),
                state_at: None,
                about: (completes.clone(), on.join(", ")),
                completes,
                run: Run::Show {
                    host: host.name.clone(),
                    server,
                    pane: pane.pane_id,
                },
                key: None,
                weight: 0,
                lately: false,
                also: Default::default(),
                tab: false,
                typed: false,
                of: String::new(),
                name_end: usize::MAX,
                why_not: None,
            });
        }
        for i in &mut self.items {
            i.weight = self.uses.weight(&i.id, self.now);
            i.lately = self.uses.lately(&i.id, self.now);
        }
        self.refilter();
        if let Some(also) = offered
            && self.shown.is_empty()
            && let Some(on) = self.cur.on()
            && let Some(i) = self.items.iter().position(|i| on.is(i))
        {
            self.closest = None;
            self.shown.push((0, i, Hit { mask: 0, also }));
            self.taken = true;
        }
        self.cur.restart();
        let (items, shown) = (&self.items, &self.shown);
        let place = |by: &dyn Fn(&Item) -> bool| shown.iter().position(|s| by(&items[s.1]));
        let was = self.cur.on().cloned();
        self.cur.follow(
            |on| place(&|i| on.is(i)),
            // to the same tab first; that it is another pane is said, as anywhere else
            |_| {
                was.as_ref()
                    .and_then(|on| place(&|i| on.same_tab(i)))
                    .or((!shown.is_empty()).then_some(0))
            },
            |at| {
                let item = &items[shown.get(at)?.1];
                let mut now = item.known();
                now.agent |= was.as_ref().is_some_and(|on| on.agent && on.is(item));
                Some(now)
            },
        );
    }

    fn choose(&mut self, at: usize) {
        let on = self.shown.get(at).map(|s| self.items[s.1].known());
        self.cur.choose(at, on);
    }

    fn refilter(&mut self) {
        let (kind, needle) = match self.needle.chars().next() {
            Some('>') => (Some(Kind::Action), &self.needle[1..]),
            Some('#') => (Some(Kind::Session), &self.needle[1..]),
            Some('@') => (Some(Kind::Host), &self.needle[1..]),
            // `group:NAME`, as the panel's filter has it
            _ if self.needle.starts_with("group:") => (Some(Kind::Group), &self.needle[6..]),
            _ => (None, self.needle.as_str()),
        };
        let needle = needle.trim_start();
        self.shown.clear();
        for (i, it) in self.items.iter().enumerate() {
            if kind.is_some_and(|k| k != it.kind) {
                continue;
            }
            if needle.is_empty() && kind.is_none() && (it.tab || it.typed) && !it.lately {
                continue;
            }
            let mut best = score(needle, &it.label).map(|(s, mask)| (s, Hit { mask, also: None }));
            for (n, text) in it.also.iter().enumerate() {
                if let Some((s, mask)) = whole(needle, text)
                    && best.is_none_or(|b| s > b.0)
                {
                    best = Some((
                        s,
                        Hit {
                            mask,
                            also: Some(n),
                        },
                    ));
                }
            }
            if let Some((s, hit)) = best {
                self.shown.push((s, i, hit));
            }
        }
        let items = &self.items;
        // By match, then how often and how lately, then actions, sessions (the agents, then the tabs without one), hosts, each in its own order.
        self.shown.sort_by_key(|&(s, i, hit)| {
            (
                std::cmp::Reverse(s),
                std::cmp::Reverse(items[i].weight),
                items[i].kind,
                items[i].tab,
                hit.also.is_some(),
                i,
            )
        });
        self.top = 0;
        self.closest = None;
        self.taken = false;
        if self.shown.is_empty() {
            // by what is in sight, a tab by its name alone too, by its session and by its folder
            let mut best: Option<(usize, usize, Option<usize>)> = None;
            for (i, it) in self.items.iter().enumerate() {
                if kind.is_some_and(|k| k != it.kind) {
                    continue;
                }
                let name = match it.kind {
                    Kind::Session => it.completes.split_once(' ').map_or("", |n| n.1),
                    _ => "",
                };
                let names = [
                    (None, &*it.label),
                    (None, name),
                    (Some(0), &*it.also[0]),
                    (Some(1), &*it.also[1]),
                ];
                for (by, name) in names {
                    if let Some(d) = crate::fuzzy::typos(needle, name, 2)
                        && best.is_none_or(|(b, ..)| d < b)
                    {
                        best = Some((d, i, by));
                    }
                }
            }
            self.closest = best.map(|(_, i, by)| (i, by));
        }
    }

    fn selected(&self) -> Option<usize> {
        self.shown.get(self.cur.at()).map(|s| s.1)
    }

    pub fn paste(&mut self, text: &str) {
        if let Some(f) = &mut self.find {
            return f.paste(text);
        }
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
        if let Some(f) = &mut self.find {
            return match f.key(k) {
                Step::Stay => Then::Stay,
                Step::Close => Then::Close,
                Step::Ask(words, ask) => Then::Find { words, ask },
                Step::Go(run) => Then::Run(run, "session.find".to_owned()),
            };
        }
        match k {
            Key::Esc | Key::Ctrl('c') => return Then::Close,
            Key::Tab | Key::Enter if self.selected().is_some() && self.cur.takes_slid() => {
                self.said = Some(daneel_i18n::common::SLID.get().to_owned());
            }
            Key::Char(c) if !c.is_control() && self.needle.len() < MAX_NEEDLE => {
                self.needle.push(c);
                self.typed();
            }
            _ if !self.needle.is_empty() && erase(&mut self.needle, k) => self.typed(),
            Key::Up | Key::Ctrl('p') => self.choose(self.cur.at().saturating_sub(1)),
            Key::Down | Key::Ctrl('n') => match self.closest.take() {
                // board 43 D: the closest is offered; ↓ takes it into the list, where ⏎ runs it
                Some((c, also)) if self.shown.is_empty() => {
                    self.shown.push((0, c, Hit { mask: 0, also }));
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
                    self.said = Some(t::NOTHING_TO_RUN.get().to_owned());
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

    /// Find in conversations… was chosen: the palette takes words for it from now on. `offset`: seconds east of UTC, for the times.
    pub fn begin_find(&mut self, offset: i64) {
        self.said = None;
        self.find = Some(Finding::new(self.own.clone(), self.now, offset));
    }

    /// The answer of search `ask` (`Then::Find`), with the service's panes for which is live; dropped when it was cancelled.
    pub fn found(
        &mut self,
        ask: u64,
        got: Result<daneel_client::find::Search, daneel_core::Error>,
        hosts: &[HostPanes],
    ) {
        if let Some(f) = &mut self.find {
            f.found(ask, got, hosts);
        }
    }

    /// Whether a search is in flight.
    pub fn searching(&self) -> bool {
        self.find.as_ref().is_some_and(Finding::searching)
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
        if let Some(find) = &mut self.find {
            return find.render(w, h, self.said.as_deref());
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
        let count = t::COUNT
            .fill(&[&self.shown.len(), &self.items.len()])
            .to_string();
        let right = w - 1 - columns(&count);
        f.put(right, 0, &count, dim_style(), w);
        let x = f.put(1, 0, t::PALETTE_TITLE.get(), bold(ui_style()), w);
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
            let mut x = f.put(1, 2, t::NARROW.get(), dim_style(), w);
            for (s, word) in [
                ("> ", t::KIND_ACTIONS.get()),
                ("@ ", t::KIND_HOSTS.get()),
                ("# ", t::KIND_SESSIONS.get()),
            ] {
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
        // Release check of 185f14b, D2: no tab or session, as the service says none (host rows or not); why, under them, in a row of the list where it is full.
        // (Reading this machine's tabs from tmux would need the agent run here, as the service runs it: not done.)
        let why = self.no_hosts.as_ref().filter(|_| {
            !self.shown.is_empty()
                && !self.needle.starts_with('>')
                && !self.items.iter().any(|i| i.kind == Kind::Session)
        });
        let rows = h.saturating_sub(y + foot + usize::from(why.is_some()));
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
                f.put(x, at, t::NO_OTHER_HOST.get(), dim_style(), w);
            }
        }
        if let Some(why) = why {
            let at = y + self.shown.len().min(rows);
            let said = t::TABS_FROM_SERVICE.fill(&[&why]).to_string();
            f.put(1, at, &said, dim_style(), w);
        }
        for r in 0..rows {
            let Some(&(_, i, hit)) = self.shown.get(self.top + r) else {
                break;
            };
            self.row(&mut f, y + r, i, hit, self.top + r == self.cur.at());
        }
        if big {
            rule(&mut f, h - 5);
            match (&self.said, self.selected()) {
                (Some(said), _) => {
                    f.put(1, h - 4, said, trouble_style(), w - 2);
                }
                (None, Some(i)) => {
                    let (head, rest) = &self.items[i].about;
                    let head = &daneel_term::path_fit(head, w - 2);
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
        let hints = [
            (theme::glyph("⏎"), t::RUN.get()),
            (theme::glyph("↑↓"), t::SELECT.get()),
            ("tab", t::COMPLETE.get()),
            ("esc", t::CLOSE.get()),
        ];
        // esc, the way out, is always drawn: the others keep room for its key; a word only whole, never cut (audit: the old loop cut "tab c…"
        // and lost esc under 39 columns, and a translation lost it under 46)
        let out = 3 + columns(hints[3].0);
        for (i, (k, word)) in hints.into_iter().enumerate() {
            let keep = if i == 3 { 0 } else { out };
            if x + columns(k) + keep > w {
                continue;
            }
            x = f.put(x, h - 1, k, bold(text_style()), w);
            if x + 1 + columns(word) + keep <= w {
                x = f.put(x + 1, h - 1, word, dim_style(), w);
            }
            x = (x + 3).min(w);
        }
        let why = t::RANKED.get();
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
            f.put(1, y, t::NOTHING_MATCHES.get(), dim_style(), w)
        } else {
            let x = f.put(1, y, t::NOTHING_MATCHES_OPEN.get(), text_style(), w);
            let x = f.put(x, y, typed, bold(text_style()), w);
            f.put(x, y, t::NOTHING_MATCHES_CLOSE.get(), text_style(), w)
        };
        // not read is not empty: a session may be on one of those (the hosts' names are all known)
        if !self.needle.starts_with(['>', '@']) {
            let said = match (&self.no_hosts, self.unread) {
                (_, n @ 1..) => t::HOSTS_NOT_READ.fill(n as u64, &[&n]).to_string(),
                (Some(why), 0) => why.to_string(),
                (None, 0) => String::new(),
            };
            let (x, y) = if big { (1, y + 1) } else { (x + 1, y) };
            f.put(x, y, &said, dim_style(), w);
        }
        if typed.is_empty() {
            return;
        }
        let Some((c, by)) = self
            .closest
            .and_then(|(c, by)| Some((self.items.get(c)?, by)))
        else {
            return;
        };
        if !big {
            return;
        }
        let x = f.put(1, y + 2, t::CLOSEST.get(), dim_style(), w);
        let x = f.put(
            x,
            y + 2,
            &format!("{} ", c.kind.sigil()),
            bold(ui_style()),
            w,
        );
        let mut x = f.put(x, y + 2, &c.label, bold(text_style()), w);
        if let Some(n) = by {
            x = f.put(x, y + 2, ALSO[n].get(), dim_style(), w);
            x = f.put(x, y + 2, &c.also[n], text_style(), w);
        }
        let word = match &c.why_not {
            Some(why) => format!("  {}", t::KIND_WHY.fill(&[&c.kind.word(), &why])),
            None => format!("  {}", c.kind.word()),
        };
        f.put(x, y + 2, &word, dim_style(), w);
        let x = f.put(1, y + 4, "↓", bold(text_style()), w);
        let x = f.put(x + 1, y + 4, t::SELECTS_CLOSEST.get(), dim_style(), w);
        let x = f.put(x, y + 4, "esc", bold(text_style()), w);
        f.put(x + 1, y + 4, t::CLOSES.get(), dim_style(), w);
    }

    fn row(&mut self, f: &mut Frame, y: usize, i: usize, hit: Hit, selected: bool) {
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
                    it.lately.then_some(t::RECENT.get()),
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
        let whole = tail_x.saturating_sub(4);
        // What tells it apart and the state go before the end of a long name, of which half the row is left, and why it is there, of which a third
        // is.
        let after: usize = it
            .label
            .chars()
            .skip(it.name_end)
            .map(|c| columns(c.encode_utf8(&mut [0; 4])))
            .sum();
        let because = hit
            .also
            .map_or(0, |n| columns(ALSO[n].get()) + columns(&it.also[n]));
        let room = whole
            .saturating_sub(after + because)
            .max(whole / if hit.also.is_some() { 3 } else { 2 });
        let mut whole_name = true;
        for (n, c) in it.label.chars().enumerate() {
            if n == it.name_end {
                cut(&mut self.styled, room, base);
                whole_name = false;
            }
            let mut s = match it.state_at {
                Some((at, ink)) if n >= at => ink,
                _ => base,
            };
            if hit.also.is_none() && n < 128 && hit.mask >> n & 1 == 1 {
                s = matched_style();
            }
            self.styled.push((c, s));
        }
        if whole_name {
            cut(&mut self.styled, room, base);
        }
        if let Some(n) = hit.also {
            self.styled
                .extend(ALSO[n].get().chars().map(|c| (c, dim_style())));
            for (n, c) in it.also[n].chars().enumerate() {
                let is = n < 128 && hit.mask >> n & 1 == 1;
                self.styled
                    .push((c, if is { matched_style() } else { dim_style() }));
            }
        }
        cut(&mut self.styled, whole, dim_style());
        f.put_styled(3, y, &self.styled, whole);
        f.put(tail_x, y, &self.right, dim_style(), w);
    }
}

/// With a `…`, as the frame's put does: put_styled does not.
fn cut(text: &mut Vec<(char, Style)>, room: usize, style: Style) {
    let mut used = 0;
    let mut at = None;
    for (n, (c, _)) in text.iter().enumerate() {
        used += columns(c.encode_utf8(&mut [0; 4]));
        if at.is_none() && used > room.saturating_sub(1) {
            at = Some(n);
        }
        if used > room {
            break;
        }
    }
    if used > room
        && let Some(n) = at
    {
        text.truncate(n);
        text.push(('…', style));
    }
}

pub(crate) fn rule(f: &mut Frame, y: usize) {
    for x in 0..f.width() {
        f.put(x, y, "─", rule_style(), 1);
    }
}

/// The end of a text, in so many columns.
pub(crate) fn tail(s: &str, max: usize) -> &str {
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
pub(crate) fn wrap(f: &mut Frame, x: usize, y: usize, text: &str, style: Style) {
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

    /// The summaries the table notes as drawn are those of the palette's own rows (ACTIONS).
    #[test]
    fn the_drawn_summaries_are_the_palettes() {
        let mut drawn: Vec<&str> = daneel_i18n::actions::BY_ACTION
            .iter()
            .filter(|(_, t)| {
                daneel_i18n::actions::SUMMARIES
                    .entries
                    .iter()
                    .any(|e| std::ptr::eq(e.t, *t) && e.note.contains("drawn:"))
            })
            .map(|(id, _)| *id)
            .collect();
        let mut listed: Vec<&str> = ACTIONS.iter().map(|(id, _, _)| *id).collect();
        listed.dedup();
        drawn.sort_unstable();
        listed.sort_unstable();
        listed.dedup();
        assert_eq!(drawn, listed);
    }

    /// The table of the actions' summaries is the registry's: every action once, in its order, its English the registry's.
    #[test]
    fn the_actions_table_is_the_registry() {
        let table: Vec<(&str, &str)> = daneel_i18n::actions::BY_ACTION
            .iter()
            .map(|(id, t)| (*id, t.en))
            .collect();
        let registry: Vec<(&str, &str)> =
            action::ACTIONS.iter().map(|a| (a.id, a.summary)).collect();
        assert_eq!(table, registry);
        assert_eq!(
            daneel_i18n::actions::summary("panel.show"),
            Some(action::find("panel.show").map(|a| a.summary).unwrap_or(""))
        );
        assert_eq!(daneel_i18n::actions::summary("no.such"), None);
    }

    /// settings.rs and the tests compare with model::SLID; what is shown is the table's: one English.
    #[test]
    fn the_slid_message_is_the_tables() {
        assert_eq!(crate::model::SLID, daneel_i18n::common::SLID.en);
    }
    use daneel_client::panel::{Answer, from_wire};

    const NOW: i64 = 1_800_000_000;

    /// The palette lists the ask that has waited longest first, as the panel and `prefix a` do.
    #[test]
    fn the_palette_lists_the_longest_wait_first() {
        let pane = |id: u32, name: &str, since: i64, activity: i64| {
            format!(
                r#"{{"session":"s","window":{id},"pane_id":{id},"window_name":"{name}","command":"claude","state":"blocked","path":"/h/x","title":"t","activity":{activity},"since":{since}}}"#
            )
        };
        let all = format!(
            r#"{{"hosts":[{{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{{"pid":7,"start_time":9}},"panes":[{},{}]}}]}}"#,
            pane(1, "newer", 200, 201),
            pane(2, "older", 100, 900)
        );
        let Some(Answer::Hosts(h)) = from_wire(&daneel_json::parse(&all).expect("JSON")) else {
            panic!("{all}");
        };
        let mut p = palette("", r#""working""#);
        p.news(&h);
        let drawn = p.render(100, 30);
        let text: String = (0..drawn.height())
            .map(|y| drawn.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
            .collect();
        let at = |w: &str| text.find(w).unwrap_or_else(|| panic!("{w}: {text}"));
        assert!(at("older") < at("newer"), "{text}");
    }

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

    /// Send a file…: for the tab the palette is opened over, its popup in the palette's place.
    #[test]
    fn send_a_file_from_the_palette() {
        let mut p = palette("", r#""ask""#);
        // not in the first screen, which shows the panes after the actions
        assert!(!labels(&p).contains(&"Send a file…"), "{:?}", labels(&p));
        typed(&mut p, ">send a file");
        assert_eq!(labels(&p).first(), Some(&"Send a file…"));
        assert!(matches!(p.key(Key::Enter), Then::Run(Run::SendFile, ref id) if id == "file.send"));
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

    /// A group is found by its name, or only groups after `group:`; Enter goes to its first tab: this machine's first, then by session and
    /// number, never another machine's first in the list. Negative: a name no group has finds none of them.
    #[test]
    fn a_group_is_found_and_enter_goes_to_its_first_tab() {
        let pane = |id: u32, window: i64, name: &str, group: &str| {
            format!(
                r#"{{"session":"s","window":{window},"pane_id":{id},"window_name":"{name}","command":"claude","state":"working","path":"/h/x","title":"t","activity":5,"group":"{group}"}}"#
            )
        };
        let host = |name: &str, panes: &[String]| {
            format!(
                r#"{{"host":"{name}","ok":true,"current":true,"age_ms":1,"server":{{"pid":7,"start_time":9}},"panes":[{}]}}"#,
                panes.join(",")
            )
        };
        let all = format!(
            r#"{{"hosts":[{},{}]}}"#,
            host("host-b", &[pane(9, 1, "db", "infra")]),
            host(
                "host-a",
                &[
                    pane(3, 4, "deploy", "infra"),
                    pane(2, 2, "api", "infra"),
                    pane(5, 1, "front", "web")
                ]
            ),
        );
        let Some(Answer::Hosts(hosts)) = from_wire(&daneel_json::parse(&all).expect("JSON")) else {
            panic!("an answer");
        };
        let mut p = Palette::new(
            Uses::parse(""),
            Vec::new(),
            Some("host-a".to_owned()),
            None,
            NOW,
        );
        p.news(&hosts);
        typed(&mut p, "group:inf");
        assert_eq!(labels(&p), ["infra"]);
        match p.key(Key::Enter) {
            Then::Run(Run::Show { host, pane, .. }, id) => {
                assert_eq!(
                    (host.as_str(), pane, id.as_str()),
                    ("host-a", 2, "group:infra")
                );
            }
            other => panic!("{other:?}"),
        }
        p.key(Key::Ctrl('u'));
        typed(&mut p, "web");
        assert!(
            p.shown
                .iter()
                .any(|s| p.items[s.1].kind == Kind::Group && p.items[s.1].label == "web"),
            "{:?}",
            labels(&p)
        );
        p.key(Key::Ctrl('u'));
        typed(&mut p, "group:nope");
        assert!(labels(&p).is_empty(), "{:?}", labels(&p));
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

    /// The line about the chosen pane keeps the end of its path, the file name's place, at any width.
    #[test]
    fn the_about_line_keeps_the_end_of_a_path() {
        let long = "/srv/example/projects/alpha/beta/gamma/checkout-name";
        let mut p = Palette::new(
            Uses::default(),
            Vec::new(),
            Some("host-a".to_owned()),
            None,
            NOW,
        );
        let mut h = hosts(r#""ask""#);
        for r in &mut h[1].panes {
            r.path = long.to_owned();
        }
        p.news(&h);
        typed(&mut p, "#mobile");
        for (w, cut) in [(45, true), (120, false)] {
            let t = text(&p.render(w, 30));
            let l = t
                .lines()
                .find(|l| l.contains("checkout-name"))
                .unwrap_or_else(|| panic!("{w}:\n{t}"));
            assert_eq!(l.contains('…'), cut, "{w}: {l}");
            assert_eq!(l.contains(long), !cut, "{w}: {l}");
        }
    }

    /// The head of the about line has the width of the popup less its two margins: that long it is whole, a column more it is cut.
    #[test]
    fn the_about_line_is_cut_exactly_at_its_edge() {
        for (len, cut) in [(43, false), (44, true)] {
            let name = "checkout-name";
            let long = format!("/srv/{}/{name}", "d".repeat(len - 6 - name.len()));
            let mut p = Palette::new(
                Uses::default(),
                Vec::new(),
                Some("host-a".to_owned()),
                None,
                NOW,
            );
            let mut h = hosts(r#""ask""#);
            for r in &mut h[1].panes {
                r.path = long.clone();
            }
            p.news(&h);
            typed(&mut p, "#mobile");
            let t = text(&p.render(45, 30));
            let l = t
                .lines()
                .find(|l| l.contains("checkout-name"))
                .unwrap_or_else(|| panic!("{t}"));
            assert_eq!(l.contains(&long), !cut, "{len}: {l}");
            assert!(l.contains("checkout-name"), "{len}: {l}");
        }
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

    /// Release check of 185f14b, D2: with the service stopped the palette listed its actions only, and said nothing of why no tab was there.
    #[test]
    fn only_actions_says_why() {
        let mut p = Palette::new(Uses::default(), Vec::new(), None, None, NOW);
        p.no_hosts("the service is not running: daneel client run");
        for (w, h) in [(80, 24), (60, 14)] {
            let t = text(&p.render(w, h));
            assert!(
                t.contains("tabs come from the service · the service is not running"),
                "{w}x{h}: {t}"
            );
        }
        // audit: host rows and no tab, as while no host has answered, say it too
        let mut p = Palette::new(Uses::default(), Vec::new(), None, None, NOW);
        let mut hosts = from_wire(
            &daneel_json::parse(
                r#"{"hosts":[{"host":"host-a","ok":false,"current":false},{"host":"host-b","ok":false,"current":false}]}"#,
            )
            .expect("JSON"),
        );
        let Some(daneel_client::panel::Answer::Hosts(hosts)) = hosts.take() else {
            panic!("no hosts");
        };
        p.news(&hosts);
        let t = text(&p.render(80, 24));
        assert!(
            t.contains("tabs come from the service · no host has answered yet"),
            "{t}"
        );
        // and not where a tab is listed, whatever the reason says (audit: the reason was unset here, so this could not fail)
        let mut p = palette("", r#""ask""#);
        p.no_hosts = Some("nothing yet · 1 host not read".into());
        let t = text(&p.render(80, 24));
        assert!(!t.contains("tabs come from the service"), "{t}");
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
            (other[1].panes[0].pane_id, other[1].panes[0].tab) = (9, 9);
            p.news(&other);
            assert_eq!(p.shown.len(), 1);
            assert!(matches!(p.key(Key::Enter), Then::Stay), "{k:?}");
            assert_eq!(p.said.as_deref(), Some(crate::model::SLID), "{k:?}");
            // typing is a choice
            p.news(&hosts(r#""ask""#)[..1]);
            (other[1].panes[0].pane_id, other[1].panes[0].tab) = (10, 10);
            p.news(&other);
            p.key(Key::Backspace);
            assert!(
                matches!(p.key(Key::Enter), Then::Run(..)),
                "{k:?}: {:?}",
                p.said
            );
        }
    }

    /// A desk with an agent in session misc, and tabs without one: two of the same name, one of two panes, one on another machine.
    fn desk() -> Vec<HostPanes> {
        let pane = |session: &str,
                    window: i64,
                    id: i64,
                    name: &str,
                    state: &str,
                    path: &str,
                    active: bool| {
            // tmux gives every tab of the server a number of its own
            let tab = (window - 1) * 10 + i64::from(session == "misc");
            format!(
                r#"{{"session":"{session}","window":{window},"window_id":{tab},"pane_id":{id},"window_name":"{name}","command":"sh","state":{state},"path":"{path}","title":"t","activity":5,"pane_active":{active}}}"#
            )
        };
        let host = |name: &str, panes: &[String]| {
            format!(
                r#"{{"host":"{name}","ok":true,"current":true,"age_ms":1,"server":{{"pid":7,"start_time":9}},"panes":[{}]}}"#,
                panes.join(",")
            )
        };
        let a = [
            pane("main", 1, 1, "zoomed", "null", "/h/x", false),
            pane("main", 1, 2, "zoomed", "null", "/h/x/Notes", true),
            pane("misc", 2, 3, "py", r#""working""#, "/h/x", true),
            pane("misc", 2, 4, "py", "null", "/h/x", false),
            pane("main", 3, 5, "vim", "null", "/h/x", true),
            pane("misc", 3, 6, "vim", "null", "/h/x", true),
        ];
        let b = [pane("kitty", 1, 1, "edit", "null", "/srv/web", true)];
        let all = format!(
            r#"{{"hosts":[{},{}]}}"#,
            host("host-a", &a),
            host("host-b", &b)
        );
        match from_wire(&daneel_json::parse(&all).expect("JSON")) {
            Some(Answer::Hosts(h)) => h,
            other => panic!("{other:?}"),
        }
    }

    /// What a needle finds among the sessions, as the rows are drawn (the kind at the right left out).
    fn finds(needle: &str) -> Vec<String> {
        let mut p = Palette::new(
            Uses::parse(""),
            Vec::new(),
            Some("host-a".to_owned()),
            None,
            NOW,
        );
        p.news(&desk());
        typed(&mut p, needle);
        let rows = p.shown.len().min(16);
        let f = p.render(100, 30);
        let row = |y: usize| {
            let l: String = f.row(y).iter().map(|c| c.ch).collect();
            l.trim_end().trim_end_matches("session").trim().to_owned()
        };
        (4..4 + rows)
            .map(row)
            .filter(|l| l.starts_with('#'))
            .collect()
    }

    /// Release check of f893cde, F1: the documents said that the palette finds any pane by name, and it knew only the agents'.
    #[test]
    fn a_tab_without_an_agent_is_found() {
        assert_eq!(finds("zoomed"), ["# host-a 1 zoomed"]);
        assert_eq!(finds("edit"), ["# host-b 1 edit"]);
        // two that read alike name their session
        assert_eq!(finds("vim"), ["# host-a main:3 vim", "# host-a misc:3 vim"]);
        // by session, by folder: and the row says why it is there. The agent first, where they match alike
        assert_eq!(
            finds("#misc"),
            [
                "# host-a 2 py — working · session misc",
                "# host-a misc:3 vim"
            ]
        );
        assert_eq!(finds("kitty"), ["# host-b 1 edit · session kitty"]);
        assert_eq!(finds("notes"), ["# host-a 1 zoomed · folder Notes"]);
        assert_eq!(finds("WEB"), ["# host-b 1 edit · folder web"]);
        // the folder's own name, not one above it; and whole, not letters of it here and there
        assert_eq!(finds("srv"), [""; 0]);
        assert_eq!(finds("ktty"), [""; 0]);
        // agents first
        assert_eq!(finds("#")[0], "# host-a 2 py — working");
        assert_eq!(finds("#").len(), 5);
    }

    /// Going to a tab leaves the pane that is active in it.
    #[test]
    fn a_tab_is_gone_to_by_its_active_pane() {
        let mut p = Palette::new(Uses::parse(""), Vec::new(), None, None, NOW);
        p.news(&desk());
        typed(&mut p, "zoomed");
        let Then::Run(Run::Show { host, pane, .. }, id) = p.key(Key::Enter) else {
            panic!("{:?}", p.said);
        };
        assert_eq!((host.as_str(), pane), ("host-a", 2));
        assert_eq!(id, "tab:host-a/7-9/0");
    }

    /// With nothing typed the list is what it was, but for the tabs that were used lately.
    #[test]
    fn nothing_typed_lists_no_tab() {
        let list = |uses: &str| {
            let mut p = Palette::new(Uses::parse(uses), Vec::new(), None, None, NOW);
            p.news(&desk());
            let tabs = p.shown.iter().filter(|s| p.items[s.1].tab).count();
            (tabs, p.items.iter().filter(|i| i.tab).count())
        };
        assert_eq!(list(""), (0, 4));
        assert_eq!(list(&format!("tab:host-a/7-9/0 1 {NOW}\n")), (1, 4));
        // lately is a day: it was listed for ten weeks after one use (audit)
        let week = NOW - 7 * 86_400;
        assert_eq!(list(&format!("tab:host-a/7-9/0 9 {week}\n")), (0, 4));
    }

    /// Audits: another pane of the tab becomes the active one, or an agent begins in it: the tab under the cursor is the same. Where Enter would
    /// go to another pane than the chosen one, the palette says so first, also when that came about in two steps.
    #[test]
    fn the_cursor_stays_on_the_tab() {
        let enter = |p: &mut Palette| match p.key(Key::Enter) {
            Then::Run(Run::Show { pane, .. }, _) => Ok(pane),
            _ => Err(p.said.clone().unwrap_or_default()),
        };
        let slid = || Err(crate::model::SLID.to_owned());
        // host-a's tab "zoomed" has the panes 1 and 2, and 2 is active: agents in `with`, the active one `active`
        let news = |with: &[usize], active: usize| {
            let mut now = desk();
            let works = now[0].panes[2].state;
            for (n, p) in now[0].panes[..2].iter_mut().enumerate() {
                p.state = with.contains(&(n + 1)).then_some(works).flatten();
                p.active = n + 1 == active;
            }
            now
        };
        // each: what is there when it is chosen (the agent of that pane, or the tab), what comes after, and where Enter goes
        type Goes = Result<i64, String>;
        type News = (&'static [usize], usize);
        let tab = 0;
        let cases: [(&[usize], i64, &[News], Goes); 14] = [
            (&[], tab, &[(&[], 1)], Ok(1)),
            (&[], tab, &[(&[2], 2)], Ok(2)),
            (&[], tab, &[(&[2], 2), (&[], 2)], Ok(2)),
            (&[2], 2, &[(&[], 2)], Ok(2)),
            (&[], tab, &[(&[1], 2)], slid()),
            // of two agents that begin, the one in the pane that was active
            (&[], tab, &[(&[1, 2], 2)], Ok(2)),
            (&[], tab, &[(&[1, 2], 1), (&[1, 2], 2)], Ok(2)),
            // the chosen agent ends: the tab goes to the other pane
            (&[1], 1, &[(&[], 2)], slid()),
            (&[1], 1, &[(&[], 2), (&[2], 2)], slid()),
            (&[1, 2], 1, &[(&[2], 2)], slid()),
            // in more steps, each of which is right by itself: a chosen agent is its pane's, for good
            (&[1], 1, &[(&[], 1), (&[], 2)], slid()),
            (&[1], 1, &[(&[], 1), (&[], 2), (&[2], 2)], slid()),
            (&[1], 1, &[(&[], 1), (&[], 2), (&[1], 1)], slid()),
            (&[1], 1, &[(&[], 1), (&[1], 1), (&[], 1)], Ok(1)),
        ];
        for (n, (with, chosen, after, goes)) in cases.into_iter().enumerate() {
            let mut p = Palette::new(Uses::parse(""), Vec::new(), None, None, NOW);
            // a chosen agent is in the active pane, that its tab goes to when it ends
            p.news(&news(
                with,
                if chosen == 1 && with.len() == 1 { 1 } else { 2 },
            ));
            typed(&mut p, "#");
            let at = p.shown.iter().position(|s| {
                let i = &p.items[s.1];
                i.of == "tab:host-a/7-9/0" && (chosen == tab || i.pane() == Some(chosen))
            });
            for _ in 0..at.expect("listed") {
                p.key(Key::Down);
            }
            for (with, active) in after {
                p.news(&news(with, *active));
            }
            assert_eq!(enter(&mut p), goes, "case {n}");
            // and the next one goes to that same tab, not to the first of the list
            let on = &p.items[p.shown[p.cur.at()].1];
            assert_eq!(on.of, "tab:host-a/7-9/0", "case {n}");
            assert!(enter(&mut p).is_ok(), "case {n}");
        }
        // a service from before has no numbers: every tab is still one of its own
        let mut old = desk();
        for pane in old.iter_mut().flat_map(|h| &mut h.panes) {
            pane.tab = -1;
        }
        let mut p = Palette::new(Uses::parse(""), Vec::new(), None, None, NOW);
        p.news(&old);
        let mut ids: Vec<&str> = p.items.iter().map(|i| &*i.id).collect();
        let all = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all);
        assert!(p.items.iter().all(|i| i.of.is_empty()));
    }

    /// Audit: a long name took the place of the reason, which is what the row is there for; and a session is close, too.
    #[test]
    fn the_reason_is_always_said() {
        let mut long = desk();
        long[1].panes[0].window_name = "a name that goes on and on ".repeat(4);
        for w in [40, 60, 80] {
            let mut p = Palette::new(Uses::parse(""), Vec::new(), None, None, NOW);
            p.news(&long);
            typed(&mut p, "#kitty");
            let seen = text(&p.render(w, 20));
            assert!(seen.contains("… · session kitty"), "{w}:\n{seen}");
        }
        let mut p = Palette::new(Uses::parse(""), Vec::new(), None, None, NOW);
        p.news(&desk());
        typed(&mut p, "#kitty");
        let i = p.shown[0].1;
        // the letters that match are marked in the reason, and none in the name
        let marked = |p: &mut Palette, at: &str| {
            let f = p.render(80, 20);
            let row: Vec<_> = f.row(4).to_vec();
            let line: String = row.iter().map(|c| c.ch).collect();
            let x = line[..line.find(at).expect("there")].chars().count();
            row[x].style.fg == matched_style().fg
        };
        assert!(marked(&mut p, "kitty") && !marked(&mut p, "host-b"), "{i}");
        let mut p = Palette::new(Uses::parse(""), Vec::new(), None, None, NOW);
        p.news(&desk());
        typed(&mut p, "#ktitty");
        let seen = text(&p.render(80, 20));
        assert!(seen.contains("1 edit · session kitty"), "{seen}");
        p.key(Key::Down);
        // the offered one that was taken keeps its reason, and stays taken when an agent begins in it
        let mut now = desk();
        for state in [None, now[0].panes[2].state] {
            now[1].panes[0].state = state;
            p.news(&now);
            let seen = text(&p.render(80, 20));
            assert!(
                seen.contains("1 edit") && seen.contains(" · session kitty"),
                "{seen}"
            );
        }
        assert!(matches!(p.key(Key::Enter), Then::Run(..)));
        // the state is said too, and the name is what is cut, to no less than a third
        long[1].panes[0].state = now[0].panes[2].state;
        for (typed_in, w) in [("#kitty", 80), ("#kitty", 60), ("#goes", 80), ("#goes", 40)] {
            let mut p = Palette::new(Uses::parse(""), Vec::new(), None, None, NOW);
            p.news(&long);
            typed(&mut p, typed_in);
            let seen = text(&p.render(w, 20));
            assert!(
                seen.contains("host-b 1 a") && seen.contains("… — working"),
                "{typed_in} {w}:\n{seen}"
            );
            assert_eq!(
                seen.contains(" · session kitty"),
                typed_in == "#kitty",
                "{seen}"
            );
        }
        long[1].panes[0].session = "a session with a long name, too".repeat(3);
        let mut p = Palette::new(Uses::parse(""), Vec::new(), None, None, NOW);
        p.news(&long);
        typed(&mut p, "#session with");
        let seen = text(&p.render(80, 20));
        assert!(
            seen.contains("host-b 1 a name") && seen.contains(" · session a"),
            "{seen}"
        );
    }

    /// Three audits found that bug, each time in one step more: so every way there is, in three news, for a tab of two panes. Enter goes nowhere in
    /// silence but to the pane of the chosen agent, and of a chosen tab to the pane it would have gone to before, or to the tab's active one.
    #[test]
    fn no_way_leads_to_another_pane_in_silence() {
        let works = desk()[0].panes[2].state;
        // agents in none, one or both of the panes, and either active: eight
        let states: Vec<Vec<HostPanes>> = (0..8)
            .map(|n| {
                let mut now = desk();
                now[0].panes.truncate(2);
                now.truncate(1);
                for (i, p) in now[0].panes.iter_mut().enumerate() {
                    p.state = if n >> i & 1 == 1 { works } else { None };
                    p.active = (n >> 2 & 1 == 1) == (i == 0);
                }
                now
            })
            .collect();
        let at = |p: &Palette| {
            let i = &p.items[p.shown[p.cur.at()].1];
            (i.tab, i.pane().expect("a pane"))
        };
        let (mut silent, mut said) = (0, 0);
        for from in &states {
            for nth in 0..2 {
                for way in 0..8 * 8 * 8 {
                    let mut p = Palette::new(Uses::parse(""), Vec::new(), None, None, NOW);
                    p.news(from);
                    typed(&mut p, "#");
                    if nth >= p.shown.len() {
                        continue;
                    }
                    if nth == 1 {
                        p.key(Key::Down);
                    }
                    let chosen = at(&p);
                    let mut was = chosen;
                    for step in [way % 8, way / 8 % 8, way / 64] {
                        p.news(&states[step]);
                        if p.cur.slid() {
                            break;
                        }
                        let now = at(&p);
                        let fine = if chosen.0 {
                            now.1 == was.1 || (was.0 && now.0)
                        } else {
                            now.1 == chosen.1
                        };
                        assert!(
                            fine,
                            "chosen {chosen:?}, way {way:o}: from {was:?} to {now:?}"
                        );
                        was = now;
                    }
                    if p.cur.slid() { said += 1 } else { silent += 1 }
                }
            }
        }
        assert!(silent > 500 && said > 500, "{silent} {said}");
    }

    /// Audit: two agents of one tab are told apart by their pane, and that was at the end that is cut.
    #[test]
    fn two_of_one_tab_read_differently() {
        let mut now = desk();
        let works = now[0].panes[2].state;
        for p in &mut now[0].panes[..2] {
            p.state = works;
            p.window_name = "Fix the long and winding name of this tab, please".to_owned();
        }
        for w in [40, 60, 80] {
            let mut p = Palette::new(Uses::parse(""), Vec::new(), None, None, NOW);
            p.news(&now);
            typed(&mut p, "#fix");
            let seen = text(&p.render(w, 20));
            for pane in ["%1 — w", "%2 — w"] {
                assert_eq!(seen.matches(pane).count(), 1, "{w}:\n{seen}");
            }
        }
    }

    /// The label before the reason, for a match and for the closest: what is in sight says why by itself.
    #[test]
    fn the_name_goes_before_the_reason() {
        let mut p = Palette::new(Uses::parse(""), Vec::new(), None, None, NOW);
        let mut now = desk();
        for pane in &mut now[0].panes[..2] {
            pane.session = "a vim".to_owned();
        }
        p.news(&now);
        typed(&mut p, "#vim");
        let shown: Vec<_> = p
            .shown
            .iter()
            .map(|s| (p.items[s.1].label.as_str(), s.2.also))
            .collect();
        assert_eq!(
            shown,
            [
                ("host-a main:3 vim", None),
                ("host-a misc:3 vim", None),
                ("host-a 1 zoomed", Some(0))
            ]
        );
        // a name with a typo in it, without its machine and number
        p.key(Key::Ctrl('u'));
        typed(&mut p, "#zoomde");
        let seen = text(&p.render(80, 20));
        assert!(
            seen.contains("closest # host-a 1 zoomed  session"),
            "{seen}"
        );
    }

    // Find in conversations (find.rs): the list from a search, what was not read, Enter's choice, Esc while searching.

    const LIVE_ID: &str = "0a000001-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const ENDED_ID: &str = "0a000002-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const HERE_ID: &str = "0a000003-9b3d-4e5f-a6b7-c8d9e0f1a2b3";

    /// host-a's pane 4 holds LIVE_ID.
    fn live_hosts() -> Vec<HostPanes> {
        let all = format!(
            r#"{{"hosts":[{{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{{"pid":7,"start_time":9}},"panes":[{{"session":"s","window":1,"pane_id":4,"window_name":"api","command":"claude","state":"working","path":"/h/x","title":"t","activity":5,"claude_session":"{LIVE_ID}"}}]}}]}}"#
        );
        match from_wire(&daneel_json::parse(&all).expect("JSON")) {
            Some(Answer::Hosts(h)) => h,
            other => panic!("{other:?}"),
        }
    }

    fn hit(id: &str, time: &str, folder: &str, context: &str) -> daneel_transport::find::Found {
        daneel_transport::find::Found {
            session: id.to_owned(),
            time: time.to_owned(),
            folder: folder.to_owned(),
            context: context.to_owned(),
        }
    }

    type Got = (
        String,
        Result<daneel_transport::find::Finds, daneel_core::Error>,
    );

    fn got(host: &str, found: Vec<daneel_transport::find::Found>, cut: bool) -> Got {
        (
            host.to_owned(),
            Ok(daneel_transport::find::Finds {
                found,
                unread: cut.then_some(daneel_transport::find::Unread {
                    read: 228,
                    all: 596,
                    ends: 20,
                    more: false,
                }),
            }),
        )
    }

    /// The palette in Find in conversations, `words` typed and searched, the answer `per` in.
    fn finding(words: &str, per: Vec<Got>) -> Palette {
        let mut p = palette("", r#""working""#);
        p.news(&live_hosts());
        p.begin_find(0);
        typed(&mut p, words);
        let Then::Find { ask, .. } = p.key(Key::Enter) else {
            panic!("no search asked");
        };
        p.found(ask, Ok(daneel_client::find::merge(per)), &live_hosts());
        p
    }

    /// The entry is found by typing (not on the first screen, where it pushed a pane out), and Enter on it turns the palette into the search.
    #[test]
    fn find_in_conversations_is_an_entry() {
        let mut p = palette("", r#""working""#);
        assert!(!labels(&p).contains(&"Find in conversations…"));
        typed(&mut p, "find in conv");
        assert_eq!(
            p.key(Key::Enter),
            Then::Run(Run::Find, "session.find".to_owned())
        );
        p.begin_find(0);
        typed(&mut p, "parked  test");
        assert_eq!(
            p.key(Key::Enter),
            Then::Find {
                words: vec!["parked".to_owned(), "test".to_owned()],
                ask: 1
            }
        );
        assert!(p.searching());
        assert!(text(&p.render(100, 30)).contains("searching…"));
    }

    /// Rows: host, time, the folder's name, the context, and at the right live or Continue here; a cut host is said under them.
    #[test]
    fn the_found_list_says_each_and_what_was_not_read() {
        let mut p = finding(
            "parked",
            vec![
                got(
                    "host-c",
                    vec![hit(
                        ENDED_ID,
                        "2027-01-15T08:00:00Z",
                        "/w/api",
                        "the parked host is tried again",
                    )],
                    false,
                ),
                got(
                    "host-b",
                    vec![hit(
                        LIVE_ID,
                        "2027-01-15T09:00:00Z",
                        "/w/mobile",
                        "a parked build",
                    )],
                    true,
                ),
            ],
        );
        let seen = text(&p.render(100, 30));
        let line = |w: &str| {
            seen.lines()
                .find(|l| l.contains(w))
                .unwrap_or_else(|| panic!("{w}: {seen}"))
                .to_owned()
        };
        // newest first; NOW is 2027-01-15 08:00 UTC
        assert!(seen.find("mobile") < seen.find("api"), "{seen}");
        let live = line("mobile");
        assert!(
            live.contains("host-b  09:00  mobile  a parked build"),
            "{live}"
        );
        assert!(live.trim_end().ends_with("live · host-a %4"), "{live}");
        let ended = line("the parked host");
        assert!(ended.contains("host-c  08:00  api"), "{ended}");
        assert!(ended.trim_end().ends_with("Continue here"), "{ended}");
        assert!(seen.contains("not all of host-b was read"), "{seen}");
        assert!(seen.contains("2 found"), "{seen}");
        assert!(!seen.contains("nothing found"), "{seen}");
    }

    /// None found, one host cut and one failed: what was not read is said, never "nothing found" alone; all read and none: nothing found.
    #[test]
    fn none_found_over_a_cut_is_never_nothing_found() {
        let failed: Got = (
            "host-c".to_owned(),
            Err(daneel_core::Error::new(
                daneel_core::Code::HostTimeout,
                "the host did not answer in time",
            )),
        );
        let mut p = finding(
            "nobody",
            vec![
                got("host-a", vec![], false),
                got("host-b", vec![], true),
                failed,
            ],
        );
        let seen = text(&p.render(100, 30));
        assert!(
            seen.contains("nothing found in what was read; not read: part of host-b, host-c"),
            "{seen}"
        );
        assert!(
            seen.contains("host-c  -  the host did not answer in time"),
            "{seen}"
        );
        assert!(!seen.lines().any(|l| l.trim() == "nothing found"), "{seen}");
        let mut p = finding("nobody", vec![got("host-a", vec![], false)]);
        let seen = text(&p.render(100, 30));
        assert!(seen.lines().any(|l| l.trim() == "nothing found"), "{seen}");
    }

    /// Enter on one a pane holds goes to that pane, as a row; on another, Continue here; this machine's own that no pane holds is here already.
    #[test]
    fn enter_goes_to_the_live_pane_or_continues_here() {
        let mut p = finding(
            "parked",
            vec![
                got(
                    "host-b",
                    vec![hit(LIVE_ID, "2027-01-15T09:00:00Z", "/w/mobile", "x")],
                    false,
                ),
                got(
                    "host-b",
                    vec![hit(ENDED_ID, "2027-01-15T08:00:00Z", "/w/api", "y")],
                    false,
                ),
                got(
                    "host-a",
                    vec![hit(HERE_ID, "2027-01-15T07:00:00Z", "/w/here", "z")],
                    false,
                ),
            ],
        );
        assert_eq!(
            p.key(Key::Enter),
            Then::Run(
                Run::Show {
                    host: "host-a".to_owned(),
                    server: ServerId {
                        pid: 7,
                        start_time: 9
                    },
                    pane: 4
                },
                "session.find".to_owned()
            )
        );
        p.key(Key::Down);
        assert_eq!(
            p.key(Key::Enter),
            Then::Run(
                Run::Continue {
                    host: "host-b".to_owned(),
                    id: daneel_client::SessionId::parse(ENDED_ID).expect("an id"),
                    path: "/w/api".to_owned()
                },
                "session.find".to_owned()
            )
        );
        p.key(Key::Down);
        assert_eq!(p.key(Key::Enter), Then::Stay);
        assert!(text(&p.render(100, 30)).contains("it is here already"));
    }

    /// Esc while searching drops the answer when it comes and the palette stays; Esc then closes. Keys go on meanwhile.
    #[test]
    fn esc_while_searching_drops_the_answer() {
        let mut p = palette("", r#""working""#);
        p.begin_find(0);
        typed(&mut p, "parked");
        let Then::Find { ask, .. } = p.key(Key::Enter) else {
            panic!("no search asked");
        };
        assert_eq!(p.key(Key::Esc), Then::Stay);
        assert!(!p.searching());
        assert!(text(&p.render(100, 30)).contains("search cancelled"));
        let late = vec![got(
            "host-a",
            vec![hit(ENDED_ID, "", "/w/api", "late")],
            false,
        )];
        p.found(ask, Ok(daneel_client::find::merge(late)), &[]);
        let seen = text(&p.render(100, 30));
        assert!(!seen.contains("late"), "{seen}");
        typed(&mut p, "x");
        assert_eq!(p.key(Key::Esc), Then::Close);
    }

    /// Every host not read is said under a full list, however many (hunt: two lines were kept for the notes, a third failed host was dropped
    /// with nothing to say so): at the palette's own height and at a low one, where what does not fit goes on the last line, joined.
    #[test]
    fn every_host_not_read_is_said_under_a_full_list() {
        let hits = (0..40)
            .map(|i| {
                hit(
                    &format!("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2{i:02x}"),
                    "",
                    "/w/api",
                    "api",
                )
            })
            .collect();
        let failed = |h: &str| -> Got {
            (
                h.to_owned(),
                // as long as ssh's own words are: joined, two of them are wider than the line
                Err(daneel_core::Error::new(
                    daneel_core::Code::HostTimeout,
                    "ssh: connect to host example.org port 22: Connection timed out",
                )),
            )
        };
        let mut p = finding(
            "api",
            vec![
                got("host-a", hits, false),
                failed("host-b"),
                failed("host-c"),
                failed("host-d"),
                failed("host-e"),
            ],
        );
        for (w, h) in [(100, 30), (100, 14)] {
            let seen = text(&p.render(w, h));
            for host in ["host-b", "host-c", "host-d", "host-e"] {
                assert!(seen.contains(host), "{w}x{h}: {host} not said\n{seen}");
            }
        }
    }

    /// Other words while searching (a key, an erase, a paste) drop the search in flight: its answer, for the old words, never shows under the
    /// new ones, and Enter searches the new words (audit: the hit came in under them and Enter opened it).
    #[test]
    fn other_words_while_searching_drop_the_answer() {
        let late = || {
            Ok(daneel_client::find::merge(vec![got(
                "host-a",
                vec![hit(ENDED_ID, "", "/w/api", "late")],
                false,
            )]))
        };
        let changes: [fn(&mut Palette); 3] = [
            |p| typed(p, "x"),
            |p| {
                p.key(Key::Backspace);
            },
            |p| p.paste("x"),
        ];
        for change in changes {
            let mut p = palette("", r#""working""#);
            p.begin_find(0);
            typed(&mut p, "parked");
            let Then::Find { ask, .. } = p.key(Key::Enter) else {
                panic!("no search asked");
            };
            change(&mut p);
            assert!(!p.searching());
            p.found(ask, late(), &[]);
            let seen = text(&p.render(100, 30));
            assert!(!seen.contains("late"), "{seen}");
            assert!(
                matches!(p.key(Key::Enter), Then::Find { ask: next, .. } if next != ask),
                "Enter searches the new words"
            );
        }
    }

    /// Foreign text: a control or format character of a folder or context never reaches the screen, and a wide one takes two columns, as the
    /// frame measures it: the tail stays whole at the row's end.
    #[test]
    fn foreign_text_goes_through_the_cells() {
        let mut p = finding(
            "parked",
            vec![got(
                "host-b",
                vec![hit(
                    ENDED_ID,
                    "2027-01-15T08:00:00Z",
                    "/w/北京\u{202e}x",
                    &format!("parked 北京北京 \u{202e}evil\u{200b} {}", "長".repeat(80)),
                )],
                false,
            )],
        );
        let f = p.render(80, 30);
        let row = (0..f.height())
            .map(|y| f.row(y))
            .find(|r| r.iter().any(|c| c.ch == '北'))
            .expect("the row");
        assert!(!row.iter().any(|c| c.ch == '\u{202e}' || c.ch == '\u{200b}'));
        let line: String = row.iter().map(|c| c.ch).filter(|&c| c != '\0').collect();
        assert!(line.trim_end().ends_with("Continue here"), "{line}");
        assert_eq!(row.len(), 80);
    }
}
