use daneel_client::panel::{Answer, Health, HostPanes, PaneRow, ServerId};
use daneel_core::keymap::{Do, Keymap};
use daneel_term::{Key, Style, styled};
use std::borrow::Cow;
use std::time::Instant;

/// How long what x or z did may take to show: a poll of the service and the panel's own.
const ACTED: std::time::Duration = std::time::Duration::from_secs(10);
/// Said instead of acting on what news put under the cursor (F0).
pub(crate) const SLID: &str = "what was selected left the list: press again for this one";

/// What comes after a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Then {
    Stay,
    Close,
    /// With a pane of this machine, on the server with that number.
    Open {
        server: i64,
        pane: i64,
    },
    /// With a pane of another one.
    Join {
        host: String,
        server: ServerId,
        pane: i64,
    },
    Seen {
        server: i64,
        pane: i64,
    },
    /// Off the queue for a while (`on`), or back on it.
    Snooze {
        host: String,
        server: ServerId,
        pane: i64,
        on: bool,
    },
    /// The tab of this machine's pane gets that name, if that pane is still of the server with that number.
    Rename {
        server: i64,
        pane: i64,
        name: String,
    },
    /// To the clipboard (the pane's target id).
    Copy(String),
    /// The tab here that shows that pane of another machine's goes.
    CloseView {
        host: String,
        server: ServerId,
        pane: i64,
    },
    /// Board 30: the pane's history into `export.dir`, in that format (`txt`, `ansi`).
    Export {
        host: String,
        server: ServerId,
        pane: i64,
        format: &'static str,
    },
    /// The service tries that host now (the host menu's Connect now).
    Connect(String),
    /// The host menu's New session on…: board 46's dialog for that host, in the panel's place.
    New(String),
    /// Board 46 from a row: the dialog on the row's host (`None`: where there is no row) and in its folder.
    NewAt(Option<String>, String),
    /// The host menu's Doctor: in a popup of its own, once the panel's has closed.
    Doctor,
    /// The host menu's Rename (alias)…: tmux's prompt for that host, once the panel's popup has closed.
    Alias(String),
    /// The host menu's Hide from bar (true) or Show in bar (false), for this client.
    Hide(String, bool),
    /// Board 47: the list of missed ones was shown and is left; the service drops those entries (by id).
    MissedDone(Vec<u64>),
}

/// This machine.
#[derive(Clone, Default)]
pub struct Own {
    pub name: Option<String>,
    /// What `~` stands for.
    pub home: Option<String>,
}

/// What a pane shows: its server, its number, the lines.
pub(crate) type Look = (i64, i64, Vec<Vec<(char, Style)>>);

/// Which states are shown: all, or one of the four that have a mark, the most urgent first.
pub(crate) type Only = Option<usize>;

pub use daneel_client::panel::STATE_NAMES;
pub(crate) use daneel_client::panel::{STATES, order, queued, rank, says, waits};

/// One pane among all there are, also after the next answer has put it somewhere else.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Id {
    host: String,
    server: Option<ServerId>,
    pane: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    /// Over the panes that wait for somebody, whatever their host; how many.
    Waiting(usize),
    Host(usize),
    Blank,
    Pane {
        host: usize,
        pane: usize,
        waiting: bool,
    },
}

pub struct Panel {
    pub(crate) keys: Keymap,
    pub(crate) own: Own,
    /// hosts.<n>.alias of the configuration it opened with: what is shown for a host (board 27), `(name, alias)`.
    pub labels: Vec<(String, String)>,
    /// The hosts this client hides from its bar (board 27; daneel_client::own::hide): listed here dimmed, marked hidden.
    pub hidden: Vec<String>,
    /// panel.preset, for the help's title (board 31).
    pub keys_preset: &'static str,
    /// Unix time of what is shown.
    pub(crate) now: i64,
    /// What the pane with this number on that server shows.
    pub(crate) preview: Option<Look>,
    pub(crate) only: Only,
    /// Only that machine's panes (`daneel panel --host`, the palette's `@`).
    pub(crate) only_host: Option<String>,
    pub(crate) hosts: Vec<HostPanes>,
    /// For each pane, all that a filter looks at, in lower case.
    hay: Vec<Vec<String>>,
    /// Why what is shown may not be so, or there is nothing to show.
    pub(crate) trouble: Option<&'static str>,
    pub(crate) filter: String,
    /// What is typed goes into the filter.
    pub(crate) typing: bool,
    pub(crate) help: bool,
    /// Board 31: the help's find, scroll and what tmux's prefix table says.
    pub(crate) help_state: crate::help::Help,
    pub(crate) message: Option<Cow<'static, str>>,
    /// The message goes then (a dim key's why: board 29).
    pub(crate) until: Option<Instant>,
    /// The selected pane's menu (board 29).
    pub(crate) menu: Option<crate::rowmenu::Open>,
    /// Its tab's new name being typed, in the footer: the server's number and the pane, the line editor.
    pub(crate) renaming: Option<((i64, i64), crate::rename::Rename)>,
    /// The tabs here that show another machine's pane (their `@daneel_target`), looked up when the menu opens: Close view is dim on a
    /// pane that has none. `None`: not looked up.
    pub(crate) views: Option<Vec<String>>,
    /// Looked up for this menu already (where tmux did not answer, `views` stays `None`: not known, Close view is not dim).
    pub(crate) looked: bool,
    /// Which level `menu_rows` were drawn for: the menu (`None`) or a submenu. A click is read only against the level it was drawn for
    /// (audit D4c: esc and a click in one read took the menu's row for the submenu's).
    pub(crate) rows_of: Option<crate::rowmenu::Sub>,
    /// Where exports go, as the export menu says it (`~/…`); empty: it is not said.
    pub(crate) export_dir: String,
    /// Where the menu box was last drawn: first and last row, first and last column. A click in it that is on no item does nothing.
    pub(crate) menu_box: Option<(usize, usize, usize, usize)>,
    /// What the last drawing put on each row: the line of the list (a click selects it).
    pub(crate) rows: Vec<Option<usize>>,
    /// Where the menu's items were drawn: row, first and last column, the item.
    pub(crate) menu_rows: Vec<(usize, usize, usize, usize)>,
    /// `snooze.minutes`: how long `z` takes an ask off the queue.
    pub(crate) snooze_minutes: i64,
    /// `panel.preview_lines`: lines of the preview; 0, none.
    pub(crate) preview_lines: usize,
    /// `panel.show_shells`: panes with no agent are rows too.
    pub(crate) show_shells: bool,
    /// The hosts whose agent is sent along with every call (`deliver = "streamed"`): their panes cannot open in a tab (board 44).
    pub(crate) streamed: Vec<String>,
    /// Seconds east of UTC here, for "back at HH:MM".
    pub(crate) utc_offset: i64,
    pub(crate) lines: Vec<Line>,
    /// Board 43 A: no agent on any host, nothing narrowed: the list says so, and each host what it has open (its shells are rows only with
    /// panel.show_shells).
    pub(crate) calm: bool,
    /// Worked out in `arrange`, not at each frame: the panes listed and all there are ("N of M", board 43 C); each host's tabs while calm.
    pub(crate) counted: (usize, usize),
    pub(crate) tabs: Vec<usize>,
    /// Board 43 C: no other host answers; and what this machine's line says then.
    pub(crate) silent: bool,
    pub(crate) own_line: String,
    selected: Option<Id>,
    /// The line of the selected pane, and of where it was once it is gone.
    pub(crate) at: usize,
    pub(crate) top: usize,
    /// Moved past the first or the last pane, to what there is beyond: the selected one need not be in sight.
    pub(crate) beyond: bool,
    /// How many lines were last shown.
    pub(crate) page: usize,
    /// The width of the last drawing: a page under 56 columns steps by rows (a queue row is two), not panes.
    pub(crate) w: usize,
    /// Board 47's `N`: the list of missed notifications is shown in place of the queue.
    pub(crate) missed_open: bool,
    /// Every entry id the list has drawn since it opened (`missed_list`): what a clear sends, so that an entry made meanwhile or never in sight
    /// stays.
    pub(crate) missed_seen: Vec<u64>,
    /// The listed entries, newest first: host and entry, as indexes into `hosts`.
    pub(crate) missed_rows: Vec<(usize, usize)>,
    pub(crate) missed_at: usize,
    /// The pane of the entry under the cursor (there is one entry a pane): news that reorders the list moves the cursor with it (F0, an index
    /// alone slid to another pane).
    missed_on: Option<Id>,
    /// News took the selected one away, and what is under the cursor now was chosen by nobody: the first key that would act on it says so. Until
    /// then, or until the cursor or the filter is moved, whatever other keys come. The queue's and the missed list's: one is under the other.
    slid: bool,
    missed_slid: bool,
    /// The pane one's own x or z last acted on, as it was then, and when: if that makes it leave the list (x under a filter), the next one is
    /// what one goes on with. Only that: once the pane is seen changed and still listed, the key has done what it does (audit A2).
    pub(crate) acted: Option<(
        Id,
        (Option<daneel_core::state::AgentState>, i64),
        std::time::Instant,
    )>,
    pub(crate) missed_top: usize,
}

const MAX_FILTER: usize = 100;

impl Panel {
    pub fn new(keys: Keymap, own: Own) -> Self {
        Panel {
            keys,
            own,
            labels: Vec::new(),
            hidden: Vec::new(),
            keys_preset: "default",
            now: 0,
            preview: None,
            only: None,
            only_host: None,
            hosts: Vec::new(),
            hay: Vec::new(),
            trouble: Some("asking the service…"),
            filter: String::new(),
            typing: false,
            help: false,
            help_state: crate::help::Help::default(),
            message: None,
            until: None,
            menu: None,
            renaming: None,
            views: None,
            looked: false,
            export_dir: String::new(),
            rows_of: None,
            menu_box: None,
            rows: Vec::new(),
            menu_rows: Vec::new(),
            snooze_minutes: 15,
            preview_lines: 6,
            show_shells: false,
            streamed: Vec::new(),
            utc_offset: 0,
            lines: Vec::new(),
            calm: false,
            counted: (0, 0),
            tabs: Vec::new(),
            silent: false,
            own_line: String::new(),
            selected: None,
            at: 0,
            top: 0,
            beyond: false,
            page: 1,
            w: 80,
            missed_open: false,
            missed_seen: Vec::new(),
            missed_rows: Vec::new(),
            missed_at: 0,
            missed_on: None,
            slid: false,
            missed_slid: false,
            acted: None,
            missed_top: 0,
        }
    }

    /// `now`: Unix time.
    pub fn news(&mut self, answer: Answer, now: i64) {
        self.now = now;
        let was = self.selected.clone();
        self.trouble = match answer {
            Answer::Hosts(mut hosts) => {
                // A service that has just started knows nothing of a host yet. What it last said is no longer sure, but not gone either.
                for h in &mut hosts {
                    if h.age.is_none()
                        && h.health != Health::Ok
                        && let Some(old) = self.hosts.iter_mut().find(|o| o.name == h.name)
                    {
                        h.panes = std::mem::take(&mut old.panes);
                        h.server = old.server;
                        h.age = old.age;
                    }
                }
                let labels = &self.labels;
                let text = |h: &HostPanes, p: &PaneRow| {
                    let all = [
                        &h.name,
                        &p.session,
                        &p.window_name,
                        &p.command,
                        &p.path,
                        &p.title,
                    ];
                    let state = p.state.map_or("", |s| says(s).0);
                    let mut text = all.map(String::as_str).join("\n").to_lowercase();
                    text.push('\n');
                    text.push_str(state);
                    // the host as the panel shows it too (hosts.<n>.alias: audit of 5d5013c)
                    if let Some(l) = labels.iter().find(|l| l.0 == h.name) {
                        text.push('\n');
                        text.push_str(&l.1.to_lowercase());
                    }
                    text
                };
                let hay = |h: &HostPanes| h.panes.iter().map(|p| text(h, p)).collect();
                self.hay = hosts.iter().map(hay).collect();
                self.hosts = hosts;
                self.missed_arrange();
                None
            }
            Answer::NoService => Some("no service is running: daneel client run"),
            Answer::OtherConfig => Some("restart the service: its settings are old"),
            Answer::OtherVersion => Some("restart the service: it is another version"),
            Answer::Silent => Some("the service does not answer"),
        };
        if self.trouble.is_some() {
            for h in &mut self.hosts {
                h.health = Health::Unknown;
            }
        }
        self.arrange();
        self.settle(was);
    }

    /// After the list was arranged by something else than a key: whether another one is under the cursor than `was`.
    fn settle(&mut self, was: Option<Id>) {
        let now = self.selected().map(|(_, p)| (p.state, p.snoozed));
        if was.is_some() && self.selected != was {
            let own = self
                .acted
                .take()
                .is_some_and(|(id, _, at)| Some(id) == was && at.elapsed() < ACTED);
            self.slid |= !own;
        } else if self.acted.as_ref().is_some_and(|a| Some(a.1) != now) {
            self.acted = None;
        }
    }

    /// Whether this client hides that host from its bar.
    pub(crate) fn hides(&self, name: &str) -> bool {
        self.hidden.iter().any(|h| h == name)
    }

    /// What is shown for that host: its alias, or its name.
    pub(crate) fn label<'a>(&'a self, name: &'a str) -> &'a str {
        self.labels
            .iter()
            .find(|(n, _)| n == name)
            .map_or(name, |(_, a)| a.as_str())
    }

    pub fn paste(&mut self, text: &str) {
        // the rename line's, or nothing while the menu is open (audit D4b: it went into the filter)
        if let Some((_, edit)) = &mut self.renaming {
            edit.paste(text);
            return;
        }
        if self.menu.is_some() {
            return;
        }
        // the help's find while it is typed; otherwise the help goes, as it does for a key (audit D4d: it set only `help`)
        if self.help {
            if self.help_state.typing {
                for c in text.chars().filter(|c| !c.is_control()) {
                    if self.help_state.find.chars().count() < 40 {
                        self.help_state.find.push(c);
                    }
                }
                self.help_state.at = 0;
                return;
            }
            self.close_help();
        }
        self.typing = true;
        for c in text.chars() {
            self.type_in(c);
        }
        self.at = 0;
        self.arrange();
        self.slid = false;
    }

    fn type_in(&mut self, c: char) {
        if !c.is_control() && self.filter.len() < MAX_FILTER {
            self.filter.push(c);
        }
    }

    pub fn key(&mut self, k: Key) -> Then {
        self.message = None;
        self.until = None;
        if k == Key::Ctrl('c') {
            return Then::Close;
        }
        if self.renaming.is_some() {
            return self.rename_key(k);
        }
        if self.help {
            return self.help_key(k);
        }
        if self.menu.is_some() {
            return self.menu_key(k);
        }
        if self.missed_open {
            return self.missed_key(k);
        }
        if self.typing {
            let (before, at) = (self.filter.clone(), self.at);
            match k {
                Key::Char(c) => self.type_in(c),
                Key::Backspace => drop(self.filter.pop()),
                Key::Ctrl('u') => self.filter.clear(),
                Key::Enter => self.typing = false,
                Key::Esc => {
                    self.typing = false;
                    self.filter.clear();
                }
                Key::Up => self.step(-1),
                Key::Down => self.step(1),
                _ => {}
            }
            if self.filter != before || self.at != at {
                self.slid = false;
            }
            if self.filter != before {
                // The first match, unless what is selected is one too.
                self.at = 0;
            }
            self.arrange();
            return Then::Stay;
        }
        match with_name(k, |n| self.keys.find(n)) {
            None => Then::Stay,
            Some(d) => self.list_do(d, k == Key::Esc),
        }
    }

    /// What `d` does on the list: from its key, or from the help's find (board 31: ⏎ on a found row does it). `esc`: it came as Esc.
    pub(crate) fn list_do(&mut self, d: Do, esc: bool) -> Then {
        self.acted = None;
        let at = self.at;
        match d {
            Do::Close if esc && self.narrowed() => {
                self.filter.clear();
                self.only = None;
                self.only_host = None;
                self.arrange();
            }
            Do::Close => return Then::Close,
            d @ (Do::Menu
            | Do::New
            | Do::Open
            | Do::Seen
            | Do::Snooze
            | Do::View
            | Do::Peek
            | Do::Move
            | Do::Fork
            | Do::Continue
            | Do::Rename
            | Do::Export
            | Do::CopyId
            | Do::Host
            | Do::Wake
            | Do::CloseView) => {
                if self.selected().is_some() && std::mem::take(&mut self.slid) {
                    self.beyond = false;
                    self.brief(SLID.to_owned());
                    return Then::Stay;
                }
                if d == Do::Menu {
                    self.open_menu();
                    return Then::Stay;
                }
                if d == Do::New {
                    return match self.lines.get(self.at) {
                        Some(Line::Pane { host, pane, .. }) => {
                            let h = &self.hosts[*host];
                            Then::NewAt(Some(h.name.clone()), self.path(h, &h.panes[*pane]))
                        }
                        Some(Line::Host(i)) => {
                            Then::NewAt(Some(self.hosts[*i].name.clone()), "~/".to_owned())
                        }
                        _ => Then::NewAt(None, "~/".to_owned()),
                    };
                }
                return self.act(d);
            }
            Do::State => {
                self.only = match self.only {
                    None => Some(0),
                    Some(i) => Some(i + 1).filter(|i| *i < STATES),
                };
                self.at = 0;
                self.arrange();
                self.slid = false;
            }
            Do::Filter => self.typing = true,
            Do::Help => self.help = true,
            Do::Missed => self.missed_show(),
            Do::Down => self.step(1),
            Do::Up => self.step(-1),
            Do::PageDown => self.page_step(true),
            Do::PageUp => self.page_step(false),
            Do::First => self.step(isize::MIN),
            Do::Last => self.step(isize::MAX),
            Do::NextGroup => self.group(true),
            Do::PrevGroup => self.group(false),
        }
        if self.at != at {
            self.slid = false;
        }
        Then::Stay
    }

    /// A mouse button, where the panel was last drawn (`Terminal::mouse`). Board 29: a right click on a row opens its menu; a left one
    /// selects it, or in the menu does the item; outside the menu it closes it. The wheel moves along the list.
    pub fn mouse(&mut self, m: daneel_term::Mouse) -> Then {
        if !m.press || self.renaming.is_some() || self.typing {
            return Then::Stay;
        }
        self.message = None;
        self.until = None;
        if self.help {
            self.close_help();
            return Then::Stay;
        }
        if self.missed_open {
            return Then::Stay;
        }
        let (x, y) = (usize::from(m.x), usize::from(m.y));
        // the buttons without shift, alt or ctrl; the wheel moves the menu's choice while it is open, else the list (audit D4b: it moved
        // the list under the menu)
        let by = match m.button {
            64 => -1,
            65 => 1,
            0 | 2 => 0,
            _ => return Then::Stay,
        };
        if by != 0 {
            if self.menu.as_ref().is_some_and(|m| m.sub.is_some()) {
                self.sub_step(by);
            } else if self.menu.is_some() {
                self.menu_step(by);
            } else {
                let at = self.at;
                self.step(by);
                if self.at != at {
                    self.slid = false;
                }
            }
            return Then::Stay;
        }
        if self.menu.is_some() {
            let item = self
                .menu_rows
                .iter()
                .find(|r| r.0 == y && (r.1..=r.2).contains(&x))
                .map(|r| r.3);
            let inside = self.menu_box.is_some_and(|(top, bottom, left, right)| {
                (top..=bottom).contains(&y) && (left..=right).contains(&x)
            });
            match (m.button, item) {
                (0, Some(_))
                    if self.menu.as_ref().and_then(|m| m.sub).map(|s| s.0) != self.rows_of =>
                {
                    return Then::Stay;
                }
                (0, Some(i)) => {
                    if let Some((sub, _)) = self.menu.as_ref().and_then(|m| m.sub) {
                        return self.sub_do(sub, i);
                    }
                    return match crate::rowmenu::ITEMS[i] {
                        Some(d) => self.choose(d),
                        None => Then::Stay,
                    };
                }
                // its border, title, lines or a right click on it: nothing under it is clicked (audit D4b)
                _ if inside => return Then::Stay,
                // outside: the menu goes; a right click on a row opens that one's
                _ => self.close_menu(),
            }
        }
        let Some(line) = self.rows.get(y).copied().flatten() else {
            return Then::Stay;
        };
        self.select(line);
        self.slid = false;
        if m.button == 2 {
            self.open_menu();
        }
        Then::Stay
    }

    /// The hosts of `deliver = "streamed"`.
    pub fn streamed(&mut self, names: Vec<String>) {
        self.streamed = names;
    }

    /// panel.show_shells.
    pub fn show_shells(&mut self, on: bool) {
        let was = self.selected.clone();
        self.show_shells = on;
        self.arrange();
        self.settle(was);
    }

    /// Only the panes of that machine; its heading stays, with its health, also when it has none.
    pub fn only_host(&mut self, name: &str) {
        self.only_host = Some(name.to_owned());
        self.arrange();
    }

    /// Only the panes in one state, by its name in `STATE_NAMES`; another name is all of them.
    pub fn only(&mut self, state: &str) {
        self.only = STATE_NAMES.iter().position(|s| *s == state);
        self.at = 0;
        self.arrange();
    }

    /// Where exports go, as the export menu shows it.
    pub fn export_dir(&mut self, shown: String) {
        self.export_dir = shown;
    }

    /// Seconds east of UTC, as `date +%z` says them.
    pub fn utc_offset(&mut self, seconds: i64) {
        self.utc_offset = seconds;
    }

    pub fn say(&mut self, what: impl Into<Cow<'static, str>>) {
        self.message = Some(what.into());
        self.until = None;
    }

    /// Something is left out of the list.
    pub(crate) fn narrowed(&self) -> bool {
        !self.filter.is_empty() || self.only.is_some() || self.only_host.is_some()
    }

    /// The selected pane, where it is one of this machine's: the number of its server, and its own.
    pub fn local(&self) -> Option<(i64, i64)> {
        let (h, p) = self.selected()?;
        let own = self.own.name.as_deref() == Some(&h.name) && h.health == Health::Ok;
        Some((h.server.filter(|_| own)?.pid, p.pane_id))
    }

    /// What such a pane shows, as `tmux capture-pane -e` has it; only its last lines count. Empty: it cannot be said.
    pub fn look(&mut self, server: i64, pane: i64, text: &str) {
        let mut style = Style::default();
        let mut lines: Vec<_> = text.lines().map(|l| styled(l, &mut style)).collect();
        let blank = |l: &Vec<(char, Style)>| l.iter().all(|c| c.0.is_whitespace());
        while lines.last().is_some_and(blank) {
            lines.pop();
        }
        lines.drain(..lines.len().saturating_sub(self.preview_lines));
        self.preview = Some((server, pane, lines));
    }

    /// The selected pane and its host.
    pub(crate) fn selected(&self) -> Option<(&HostPanes, &PaneRow)> {
        match self.lines.get(self.at)? {
            Line::Pane { host, pane, .. } => {
                let h = &self.hosts[*host];
                Some((h, &h.panes[*pane]))
            }
            _ => None,
        }
    }

    fn select(&mut self, at: usize) {
        if self.at != at {
            self.beyond = false;
        }
        self.at = at;
        self.selected = self.selected().map(|(h, p)| id(h, p));
    }

    /// So many panes on, as far as there are any; past the last one the list itself moves.
    fn step(&mut self, n: isize) {
        let panes = || (0..self.lines.len()).filter(|&i| is_pane(&self.lines[i]));
        let now = panes().position(|i| i == self.at);
        let next = now.map(|now| {
            let last = panes().count() - 1;
            now.saturating_add_signed(n).min(last)
        });
        if next == now {
            // `render` keeps it within bounds.
            self.beyond = true;
            self.top = self.top.saturating_add_signed(n);
            return;
        }
        let to = next.and_then(|n| panes().nth(n)).unwrap_or(self.at);
        self.select(to);
    }

    /// A page up or down. `page` is the list's rows; under 56 columns a queue row is two rows, so the step walks pane by pane until the
    /// selection has moved by a page of rows, or the list ends (then the view moves, as `step` does past an edge). At 56 and more every
    /// row is one, and a page is as many panes, as ever.
    fn page_step(&mut self, down: bool) {
        let rows = self.page.saturating_sub(1).max(1);
        if self.w >= 56 {
            self.step(if down {
                rows as isize
            } else {
                -(rows as isize)
            });
            return;
        }
        // rows walked from the selected line's start, kept as the walk goes (line_offset each step would make a page O(n²))
        let mut to = self.at;
        let mut moved = false;
        let mut j = self.at;
        let mut walked = 0usize;
        while let Some(next) = if down {
            j.checked_add(1)
        } else {
            j.checked_sub(1)
        } {
            if next >= self.lines.len() {
                break;
            }
            walked += if down {
                self.line_height(j, self.w)
            } else {
                self.line_height(next, self.w)
            };
            j = next;
            if !is_pane(&self.lines[j]) {
                continue;
            }
            to = j;
            moved = true;
            if walked >= rows {
                break;
            }
        }
        if moved {
            self.select(to);
            return;
        }
        // At the edge already: the view moves, as `step` does past one.
        self.beyond = true;
        self.top = self.top.saturating_add_signed(if down {
            rows as isize
        } else {
            -(rows as isize)
        });
    }

    /// To the first pane under the next heading that has any, or the one before.
    fn group(&mut self, next: bool) {
        let firsts = || {
            (1..self.lines.len())
                .filter(|&i| is_pane(&self.lines[i]) && !is_pane(&self.lines[i - 1]))
        };
        let to = if next {
            firsts().find(|i| *i > self.at)
        } else {
            let own = firsts().take_while(|i| *i <= self.at).last();
            firsts().take_while(|i| Some(*i) != own).last()
        };
        if let Some(i) = to {
            self.select(i);
        }
    }

    /// Makes the lines anew, and finds the selected pane among them.
    pub(crate) fn arrange(&mut self) {
        let needle = self.filter.to_lowercase();
        let hosts = &self.hosts;
        let key = |h: usize, p: usize| order(h, &hosts[h].panes[p]);
        let mut waiting = Vec::new();
        let mut others = Vec::new();
        for (h, host) in hosts.iter().enumerate() {
            for (p, r) in host.panes.iter().enumerate() {
                if (r.state.is_none() && !self.show_shells)
                    || !self.hay[h][p].contains(&needle)
                    || (self.only.is_some() && rank(r.state) != self.only)
                    || self.only_host.as_ref().is_some_and(|n| *n != host.name)
                {
                    continue;
                }
                if host.counts() && waits(r) {
                    waiting.push((h, p));
                } else {
                    others.push((h, p));
                }
            }
        }
        waiting.sort_by_key(|&(h, p)| key(h, p));
        others.sort_by_key(|&(h, p)| (h, key(h, p)));
        let mut lines = Vec::with_capacity(waiting.len() + others.len() + hosts.len() + 1);
        let line = |&(host, pane): &(usize, usize), waiting| Line::Pane {
            host,
            pane,
            waiting,
        };
        if !waiting.is_empty() {
            lines.push(Line::Waiting(waiting.len()));
            lines.extend(waiting.iter().map(|w| line(w, true)));
            lines.push(Line::Blank);
        }
        let mut others = others.iter().peekable();
        let all = self.filter.is_empty() && self.only.is_none();
        // "no agent is running" only where every host has said so (audit of 5d5013c: a host not known yet, or failed, may have some)
        self.calm = all
            && self.only_host.is_none()
            && !hosts.is_empty()
            && hosts
                .iter()
                .all(|h| h.health == Health::Ok && h.panes.iter().all(|p| p.state.is_none()));
        self.tabs.clear();
        if self.calm {
            for h in hosts {
                let mut tabs: Vec<(&str, i64)> = h
                    .panes
                    .iter()
                    .map(|p| (p.session.as_str(), p.window))
                    .collect();
                tabs.sort_unstable();
                tabs.dedup();
                self.tabs.push(tabs.len());
            }
        }
        let own = self.own.name.as_deref();
        let remote = || hosts.iter().filter(|h| Some(h.name.as_str()) != own);
        self.silent = remote().next().is_some()
            && remote().all(|h| matches!(h.health, Health::Failed(_) | Health::Stuck(_)));
        self.own_line.clear();
        if self.silent
            && let Some(o) =
                own.filter(|o| hosts.iter().any(|h| h.name == *o && h.health == Health::Ok))
        {
            let label = self
                .labels
                .iter()
                .find(|l| l.0 == o)
                .map_or(o, |l| l.1.as_str());
            self.own_line = format!("{label} is here: its own agents still count.");
        }
        for (h, host) in hosts.iter().enumerate() {
            let host_ok = self.only_host.as_ref().is_none_or(|n| *n == host.name);
            if host_ok && (all || others.peek().is_some_and(|o| o.0 == h)) {
                lines.push(Line::Host(h));
            }
            while let Some(o) = others.next_if(|o| o.0 == h) {
                lines.push(line(o, false));
            }
        }
        let is = |l: &Line| match (l, &self.selected) {
            (Line::Pane { host, pane, .. }, Some(s)) => {
                let h = &hosts[*host];
                h.panes[*pane].pane_id == s.pane && h.server == s.server && h.name == s.host
            }
            _ => false,
        };
        let found = lines.iter().position(is);
        // Gone: whatever is there now, or the next, or the one before.
        let near = || {
            let at = self.at.min(lines.len());
            let after = (at..lines.len()).find(|&i| is_pane(&lines[i]));
            after.or_else(|| (0..at).rev().find(|&i| is_pane(&lines[i])))
        };
        let at = found.or_else(near).unwrap_or(0);
        let listed = lines
            .iter()
            .filter(|l| matches!(l, Line::Pane { .. }))
            .count();
        self.counted = (listed, hosts.iter().map(|h| h.panes.len()).sum());
        self.lines = lines;
        // With nothing to select, as under a filter that nothing matches, it is for later.
        if is_pane_at(&self.lines, at) {
            self.select(at);
        } else {
            self.at = at;
        }
        self.menu_still_holds();
    }
}

impl Panel {
    /// How many entries the service lists, whatever is shown.
    pub(crate) fn missed_count(&self) -> usize {
        self.hosts.iter().map(|h| h.missed.len()).sum()
    }

    /// The entries of every host, newest first (the service's order inside a host; across hosts by time, then by id).
    fn missed_arrange(&mut self) {
        self.missed_rows.clear();
        for (h, host) in self.hosts.iter().enumerate() {
            self.missed_rows
                .extend((0..host.missed.len()).map(|m| (h, m)));
        }
        let hosts = &self.hosts;
        self.missed_rows.sort_by_key(|&(h, m)| {
            let e = &hosts[h].missed[m];
            std::cmp::Reverse((e.at, e.id))
        });
        if self.missed_open {
            let hosts = &self.hosts;
            if let Some(on) = &self.missed_on {
                let is = |&(h, m): &(usize, usize)| {
                    let (h, e) = (&hosts[h], &hosts[h].missed[m]);
                    e.pane == on.pane && Some(e.server) == on.server && h.name == on.host
                };
                match self.missed_rows.iter().position(is) {
                    Some(i) => self.missed_at = i,
                    None => self.missed_slid = true,
                }
            }
            self.missed_at = self.missed_at.min(self.missed_rows.len().saturating_sub(1));
            self.missed_pin();
        }
    }

    fn missed_pin(&mut self) {
        self.missed_on = self.missed_rows.get(self.missed_at).map(|&(h, m)| {
            let (h, e) = (&self.hosts[h], &self.hosts[h].missed[m]);
            Id {
                host: h.name.clone(),
                server: Some(e.server),
                pane: e.pane,
            }
        });
    }

    fn missed_show(&mut self) {
        if self.missed_open {
            return;
        }
        self.missed_open = true;
        self.missed_seen.clear();
        self.missed_at = 0;
        self.missed_on = None;
        self.missed_slid = false;
        self.missed_top = 0;
        self.missed_arrange();
    }

    /// What the list showed since it opened, once, for the service; empty when it was not open or showed nothing. It does not close it.
    pub fn missed_shown(&self) -> Vec<u64> {
        if self.missed_open {
            self.missed_seen.clone()
        } else {
            Vec::new()
        }
    }

    /// Back to the queue, and the service is told what was seen.
    fn missed_back(&mut self) -> Then {
        let ids = std::mem::take(&mut self.missed_seen);
        self.missed_open = false;
        if ids.is_empty() {
            return Then::Stay;
        }
        // gone here at once: the footer's count does not wait for the service's next answer
        for h in &mut self.hosts {
            h.missed.retain(|e| !ids.contains(&e.id));
        }
        self.missed_arrange();
        Then::MissedDone(ids)
    }

    fn missed_key(&mut self, k: Key) -> Then {
        let at = self.missed_at;
        let then = self.missed_move(k);
        if self.missed_at != at {
            self.missed_slid = false;
        }
        self.missed_pin();
        then
    }

    fn missed_move(&mut self, k: Key) -> Then {
        let last = self.missed_rows.len().saturating_sub(1);
        let page = self.page.saturating_sub(1).max(1);
        match with_name(k, |n| self.keys.find(n)) {
            Some(Do::Close) if k == Key::Esc => self.missed_back(),
            Some(Do::Close) => Then::Close,
            Some(Do::Missed) => self.missed_back(),
            Some(Do::Help) => {
                self.help = true;
                Then::Stay
            }
            Some(Do::Down) => {
                self.missed_at = (self.missed_at + 1).min(last);
                Then::Stay
            }
            Some(Do::Up) => {
                self.missed_at = self.missed_at.saturating_sub(1);
                Then::Stay
            }
            Some(Do::PageDown) => {
                self.missed_at = (self.missed_at + page).min(last);
                Then::Stay
            }
            Some(Do::PageUp) => {
                self.missed_at = self.missed_at.saturating_sub(page);
                Then::Stay
            }
            Some(Do::First) => {
                self.missed_at = 0;
                Then::Stay
            }
            Some(Do::Last) => {
                self.missed_at = last;
                Then::Stay
            }
            Some(Do::Open) => self.missed_go(),
            _ => Then::Stay,
        }
    }

    /// ⏎ on an entry: to its pane as the queue's ⏎ does, if it is still there.
    pub(crate) fn missed_go(&mut self) -> Then {
        let Some(&(h, m)) = self.missed_rows.get(self.missed_at) else {
            return Then::Stay;
        };
        if std::mem::take(&mut self.missed_slid) {
            self.say(SLID);
            return Then::Stay;
        }
        let (host, e) = (&self.hosts[h], &self.hosts[h].missed[m]);
        if e.now == "gone" || host.server != Some(e.server) {
            self.say("that pane is gone");
            return Then::Stay;
        }
        let own = self.own.name.as_deref() == Some(&host.name) && host.health == Health::Ok;
        if own {
            Then::Open {
                server: e.server.pid,
                pane: e.pane,
            }
        } else {
            Then::Join {
                host: host.name.clone(),
                server: e.server,
                pane: e.pane,
            }
        }
    }
}

fn is_pane_at(lines: &[Line], at: usize) -> bool {
    lines.get(at).is_some_and(is_pane)
}

fn is_pane(l: &Line) -> bool {
    matches!(l, Line::Pane { .. })
}

pub(crate) fn id(h: &HostPanes, p: &PaneRow) -> Id {
    Id {
        host: h.name.clone(),
        server: h.server,
        pane: p.pane_id,
    }
}

/// What the configuration calls a key.
pub(crate) fn with_name<T>(k: Key, f: impl FnOnce(&str) -> T) -> T {
    let name = match k {
        Key::Char(' ') => "Space",
        Key::Char(c) => return f(c.encode_utf8(&mut [0; 4])),
        Key::Ctrl(c) => return f(&format!("C-{c}")),
        Key::Enter => "Enter",
        Key::Tab => "Tab",
        Key::BackTab => "BackTab",
        Key::Backspace => "Backspace",
        Key::Esc => "Esc",
        Key::Up => "Up",
        Key::Down => "Down",
        Key::Left => "Left",
        Key::Right => "Right",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "PageUp",
        Key::PageDown => "PageDown",
    };
    f(name)
}
