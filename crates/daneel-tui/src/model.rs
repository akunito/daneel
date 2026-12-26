use crate::cursor::Cursor;
use crate::erase::erase;
use daneel_client::panel::{Answer, Health, HostPanes, PaneRow, ServerId};
use daneel_client::{SessionId, Waiting};
use daneel_core::keymap::{Do, Keymap};
use daneel_term::{Key, Style, styled};
use std::borrow::Cow;
use std::time::Instant;

/// How long what x or z did may take to show: a poll of the service and the panel's own.
const ACTED: std::time::Duration = std::time::Duration::from_secs(10);
/// Before the first answer.
pub(crate) const ASKING: &str = "asking the service…";

/// Said instead of acting on what news put under the cursor (F0).
/// The English of daneel_i18n::common::SLID, for settings.rs until it reads the table and for the tests (which draw English); what is
/// shown is the table's (a test holds the two equal).
pub(crate) const SLID: &str = "what was selected left the list: press again for this one";

/// The pane whose tab is being renamed: this machine's (its server's pid), or another's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Named {
    Here {
        server: i64,
        pane: i64,
    },
    There {
        host: String,
        server: ServerId,
        pane: i64,
    },
}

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
    /// Peek (board 45): a pane of any host in a popup, read-only, no tab; `title` the popup's, plain text (a window's name of another machine).
    PeekAt {
        host: String,
        server: ServerId,
        pane: i64,
        title: String,
    },
    /// Send a file…: its popup for a pane of any host, once the panel's has gone; `title` the popup's, plain text.
    SendAt {
        host: String,
        server: ServerId,
        pane: i64,
        title: String,
    },
    /// View only (board 45): a view of a pane of another one whose keys reach nothing there.
    Look {
        host: String,
        server: ServerId,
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
    /// Panel item 5: another machine's pane, over the person's own ssh (`daneel-agent seen`).
    SeenThere {
        host: String,
        server: ServerId,
        pane: i64,
        /// Its program as the service last saw it, for undo (item 14).
        command: String,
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
    /// Panel item 5: another machine's pane's tab, over the person's own ssh (`daneel-agent rename`).
    RenameThere {
        host: String,
        server: ServerId,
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
    /// Panel item 9: the pane's Markdown transcript onto the clipboard.
    CopyMarkdown {
        host: String,
        server: ServerId,
        pane: i64,
    },
    /// The service tries that host now (the host menu's Connect now).
    Connect(String),
    /// The host menu's New session…: board 46's dialog for that host, in the panel's place.
    New(String),
    /// Board 46 from a row: the dialog on the row's host (`None`: where there is no row) and in its folder.
    NewAt(Option<String>, String),
    /// The host menu's Doctor: in a popup of its own, once the panel's has closed.
    Doctor,
    /// The host menu's Settings for HOST…: the settings popup at its hosts section, once the panel's has closed.
    Settings,
    /// The host menu's What to do…: that host's fix popup, once the panel's has closed.
    Fix(String),
    /// The host menu's Rename (alias)…: tmux's prompt for that host, once the panel's popup has closed.
    Alias(String),
    /// The host menu's Hide from bar (true) or Show in bar (false), for this client.
    Hide(String, bool),
    /// Board 47: the list of missed ones was shown and is left; the service drops those entries (by id).
    MissedDone(Vec<u64>),
    /// Continue here: that session, resumed on this machine; `path` is the other machine's word (ended.rs).
    Continue {
        host: String,
        id: SessionId,
        path: String,
    },
    /// Item 14: `u`, within 30 s of what it undoes.
    Undo(Undo),
}

/// Item 14 (decided 2026-12-22): what `u` undoes, the last snooze, seen or rename the panel did, for `UNDO_FOR` after it; another
/// machine's too (landing B, 10:45: its agent's retitle, unrename and unseen, over the person's own login).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Undo {
    /// It was snoozed (`on`) or unsnoozed: the other again; an unsnooze undone is a fresh snooze of snooze.minutes (decided 09:35).
    Snooze {
        host: String,
        server: ServerId,
        pane: i64,
        on: bool,
    },
    /// This machine's pane marked seen: done again, if it still is as seen left it (`command` in front of it).
    Seen {
        server: i64,
        pane: i64,
        command: String,
    },
    /// This machine's tab renamed: its name and its own automatic-rename back.
    Rename {
        server: i64,
        pane: i64,
        was: daneel_client::own::Was,
    },
    /// Another machine's pane marked seen (item 14 B, `daneel-agent unseen`): done again there, if it is as seen left it.
    SeenThere {
        host: String,
        server: ServerId,
        pane: i64,
        command: String,
    },
    /// Another machine's tab renamed (`retitle`): back as it was (`unrename`), if it is as retitle left it.
    RenameThere {
        host: String,
        server: ServerId,
        pane: i64,
        was: daneel_transport::Retitled,
    },
}

pub(crate) const UNDO_FOR: std::time::Duration = std::time::Duration::from_secs(30);

/// This machine.
#[derive(Clone, Default)]
pub struct Own {
    pub name: Option<String>,
    /// What `~` stands for.
    pub home: Option<String>,
}

/// What a pane shows: its server, its number, the lines.
/// Which pane a preview is of: this machine's (its server's pid and its number), or another's (panel item 6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Peek {
    Here(i64, i64),
    There(String, ServerId, i64),
}

/// A preview: of which pane, and its last lines, or why there are none (another machine's, which answered with a failure).
pub(crate) type Look = (Peek, Result<Vec<Vec<(char, Style)>>, String>);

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
    /// An inbox order's row is its order's id and nothing else (host empty, no server, pane 0).
    order: Option<String>,
}

/// Order rows at most; past them one row says how many more.
const ORDERS_SHOWN: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    /// Over the inbox's orders; how many wait.
    Inbox(usize),
    /// An order's row: its index in `inbox`.
    Order(usize),
    /// How many orders are not listed.
    More(usize),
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
    /// keys.prefix.*: the help's prefix keys where tmux does not say which they are (board 31).
    pub prefix_keys: daneel_core::keymap::PrefixKeys,
    /// Unix time of what is shown.
    pub(crate) now: i64,
    /// What the pane looked at shows.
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
    pub(crate) renaming: Option<(Named, crate::rename::Rename)>,
    /// The tabs here that show another machine's pane (their `@daneel_target`, and whether one types into it), looked up when the menu
    /// opens: Close view is dim on a pane that has none, View only where the first is one to type into. `None`: not looked up.
    pub(crate) views: Option<Vec<(String, bool)>>,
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
    /// The hosts of `sync = false`: none of their sessions is moved, so Continue here is not offered for them, not even dim.
    pub(crate) unsynced: Vec<String>,
    /// Seconds east of UTC here, for "back at HH:MM".
    pub(crate) utc_offset: i64,
    pub(crate) lines: Vec<Line>,
    /// The orders that wait for a key here (docs/inbox.md), oldest first.
    pub(crate) inbox: Vec<Waiting>,
    /// Board 43 A: no agent on any host, nothing narrowed: the list says so, and each host what it has open (its shells are rows only with
    /// panel.show_shells).
    pub(crate) calm: bool,
    /// Worked out in `arrange`, not at each frame: the panes listed and all there are ("N of M", board 43 C); each host's tabs while calm.
    pub(crate) counted: (usize, usize),
    pub(crate) tabs: Vec<usize>,
    /// Board 43 C: no other host answers; and what this machine's line says then.
    pub(crate) silent: bool,
    /// Boards 42 B and 43 B: this machine is the only one there is.
    pub(crate) alone: bool,
    pub(crate) own_line: String,
    /// The selected pane, and its line. The queue's and the missed list's slide each by itself: one is under the other.
    pub(crate) cur: Cursor<Id>,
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
    /// By the entry's pane (there is one entry a pane).
    pub(crate) missed_cur: Cursor<Id>,
    /// The pane one's own x or z last acted on, as it was then, and when: if that makes it leave the list (x under a filter), the next one is
    /// what one goes on with. Only that: once the pane is seen changed and still listed, the key has done what it does (audit A2).
    pub(crate) acted: Option<(
        Id,
        (Option<daneel_core::state::AgentState>, i64),
        std::time::Instant,
    )>,
    pub(crate) missed_top: usize,
    /// `E`: the sessions the service saw end, in the queue's place.
    pub(crate) ended_open: bool,
    /// Newest first: host and entry, as indexes into `hosts`.
    pub(crate) ended_rows: Vec<(usize, usize)>,
    pub(crate) ended_cur: Cursor<(String, SessionId)>,
    pub(crate) ended_top: usize,
    /// `sync.command` is set: without it no session can be continued.
    pub continues: bool,
    /// What `u` undoes and when it was done: only the last action, and none after one that cannot be undone.
    pub(crate) undo: Option<(std::time::Instant, Undo)>,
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
            prefix_keys: daneel_core::keymap::PrefixKeys::new(Default::default()),
            now: 0,
            preview: None,
            only: None,
            only_host: None,
            hosts: Vec::new(),
            hay: Vec::new(),
            trouble: Some(ASKING),
            filter: String::new(),
            typing: false,
            help: false,
            help_state: crate::help::Help::default(),
            message: None,
            until: None,
            menu: None,
            renaming: None,
            undo: None,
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
            unsynced: Vec::new(),
            utc_offset: 0,
            lines: Vec::new(),
            inbox: Vec::new(),
            calm: false,
            counted: (0, 0),
            tabs: Vec::new(),
            silent: false,
            alone: false,
            own_line: String::new(),
            cur: Cursor::default(),
            top: 0,
            beyond: false,
            page: 1,
            w: 80,
            missed_open: false,
            missed_seen: Vec::new(),
            missed_rows: Vec::new(),
            missed_cur: Cursor::default(),
            acted: None,
            missed_top: 0,
            ended_open: false,
            ended_rows: Vec::new(),
            ended_cur: Cursor::default(),
            ended_top: 0,
            continues: false,
        }
    }

    /// `now`: Unix time.
    pub fn news(&mut self, answer: Answer, now: i64) {
        self.now = now;
        let was = self.was();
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
                self.ended_arrange();
                None
            }
            other => other.trouble(),
        };
        if self.trouble.is_some() {
            for h in &mut self.hosts {
                h.health = Health::Unknown;
            }
        }
        self.arrange();
        self.settle(was);
    }

    /// The orders as they are on disk now.
    pub fn inbox(&mut self, waiting: Vec<Waiting>) {
        if waiting == self.inbox {
            return;
        }
        let was = self.was();
        self.inbox = waiting;
        self.arrange();
        self.settle(was);
    }

    /// The selected order.
    pub(crate) fn order_selected(&self) -> Option<&Waiting> {
        match self.lines.get(self.cur.at())? {
            Line::Order(i) => self.inbox.get(*i),
            _ => None,
        }
    }

    /// What every acting key says on an order's row.
    fn order_only(&mut self) {
        self.cur.meant();
        self.brief(daneel_i18n::panelview::ORDER_ONLY.get().to_owned());
    }

    /// What is selected, for `settle`.
    fn was(&self) -> (Option<Id>, bool) {
        (self.cur.on().cloned(), self.cur.slid())
    }

    /// After the list was arranged by something else than a key: one's own x or z may be what took the selected one away.
    fn settle(&mut self, (was, slid): (Option<Id>, bool)) {
        let now = self.selected().map(|(_, p)| (p.state, p.snoozed));
        if was.is_some() && self.cur.on() != was.as_ref() {
            let own = self
                .acted
                .take()
                .is_some_and(|(id, _, at)| Some(id) == was && at.elapsed() < ACTED);
            if own && !slid {
                self.cur.meant();
            }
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
                self.help_start();
                return;
            }
            self.close_help();
        }
        self.typing = true;
        for c in text.chars() {
            self.type_in(c);
        }
        self.arrange_from_the_top();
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
        if self.ended_open {
            return self.ended_key(k);
        }
        if self.typing {
            let before = self.filter.clone();
            match k {
                Key::Char(c) => self.type_in(c),
                Key::Enter => self.typing = false,
                Key::Esc => {
                    self.typing = false;
                    self.filter.clear();
                }
                Key::Up => self.step(-1),
                Key::Down => self.step(1),
                _ => drop(erase(&mut self.filter, k)),
            }
            if self.filter != before {
                self.arrange_from_the_top();
            }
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
        match d {
            Do::Close if esc && self.narrowed() => {
                self.filter.clear();
                self.only = None;
                self.only_host = None;
                self.arrange();
                self.cur.meant();
            }
            Do::Close => return Then::Close,
            d @ (Do::Menu
            | Do::New
            | Do::Open
            | Do::Seen
            | Do::Snooze
            | Do::View
            | Do::Peek
            | Do::SendFile
            | Do::Move
            | Do::Fork
            | Do::Continue
            | Do::Rename
            | Do::Export
            | Do::CopyId
            | Do::Host
            | Do::Wake
            | Do::CloseView) => {
                if (self.selected().is_some() || self.order_selected().is_some())
                    && self.cur.takes_slid()
                {
                    self.beyond = false;
                    self.brief(daneel_i18n::common::SLID.get().to_owned());
                    return Then::Stay;
                }
                if self.order_selected().is_some() {
                    self.order_only();
                    return Then::Stay;
                }
                if d == Do::Menu {
                    self.open_menu();
                    return Then::Stay;
                }
                if d == Do::New {
                    return match self.lines.get(self.cur.at()) {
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
                self.arrange_from_the_top();
            }
            Do::Filter => self.typing = true,
            Do::Undo => {
                return match self.undo.take() {
                    Some((at, u)) if at.elapsed() <= UNDO_FOR => Then::Undo(u),
                    _ => {
                        self.say(daneel_i18n::panel::NOTHING_TO_UNDO.get());
                        Then::Stay
                    }
                };
            }
            Do::Help => self.help = true,
            Do::Missed => self.missed_show(),
            Do::Ended => self.ended_show(),
            Do::Down => self.step(1),
            Do::Up => self.step(-1),
            Do::PageDown => self.page_step(true),
            Do::PageUp => self.page_step(false),
            Do::First => self.step(isize::MIN),
            Do::Last => self.step(isize::MAX),
            Do::NextGroup => self.group(true),
            Do::PrevGroup => self.group(false),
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
        if self.missed_open || self.ended_open {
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
                self.step(by);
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
        self.cur.meant();
        if m.button == 2 {
            if self.order_selected().is_some() {
                self.order_only();
                return Then::Stay;
            }
            self.open_menu();
        }
        Then::Stay
    }

    /// The hosts of `deliver = "streamed"`.
    pub fn streamed(&mut self, names: Vec<String>) {
        self.streamed = names;
    }

    /// The hosts of `sync = false`; the ended list, open, loses or gets back their sessions.
    pub fn unsynced(&mut self, names: Vec<String>) {
        if self.unsynced != names {
            self.unsynced = names;
            self.ended_arrange();
        }
    }

    /// panel.show_shells.
    pub fn show_shells(&mut self, on: bool) {
        let was = self.was();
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
        self.arrange_from_the_top();
    }

    /// Where exports go, as the export menu shows it.
    pub fn export_dir(&mut self, shown: String) {
        self.export_dir = shown;
    }

    /// Seconds east of UTC, as `date +%z` says them.
    pub fn utc_offset(&mut self, seconds: i64) {
        self.utc_offset = seconds;
    }

    /// What the action just done lets `u` undo; `None` after one it cannot (another machine's seen or rename, so far), or that failed.
    pub fn did(&mut self, undo: Option<Undo>) {
        self.undo = undo.map(|u| (std::time::Instant::now(), u));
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
    pub fn look(&mut self, of: Peek, text: Result<&str, &str>) {
        let text = match text {
            Ok(t) => t,
            Err(why) => {
                self.preview = Some((of, Err(why.to_owned())));
                return;
            }
        };
        let mut style = Style::default();
        let mut lines: Vec<_> = text.lines().map(|l| styled(l, &mut style)).collect();
        let blank = |l: &Vec<(char, Style)>| l.iter().all(|c| c.0.is_whitespace());
        while lines.last().is_some_and(blank) {
            lines.pop();
        }
        lines.drain(..lines.len().saturating_sub(self.preview_lines));
        self.preview = Some((of, Ok(lines)));
    }

    /// The pane the preview is to show: this machine's, or another's that answers and has its agent installed (panel item 6); `Err`: why
    /// another machine's cannot be shown now.
    pub(crate) fn looking(&self) -> Option<Result<Peek, Cow<'static, str>>> {
        if let Some((server, pane)) = self.local() {
            return Some(Ok(Peek::Here(server, pane)));
        }
        let (h, p) = self.selected()?;
        if self.own.name.as_deref() == Some(h.name.as_str()) {
            return Some(Err(Cow::Borrowed(
                daneel_i18n::rowmenu::THIS_DOES_NOT_ANSWER.get(),
            )));
        }
        if self.streamed.contains(&h.name) {
            return Some(Err(Cow::Borrowed(
                daneel_i18n::rowmenu::AGENT_SENT_SHOW.get(),
            )));
        }
        use daneel_client::menu::{HostState, state_of};
        // the host's state first, then its server, as Open says them (audit)
        Some(match (state_of(h, self.own.name.as_deref()), h.server) {
            (HostState::Off, _) => Err(Cow::Owned(
                daneel_i18n::rowmenu::IS_OFF
                    .fill(&[&self.label(&h.name)])
                    .to_string(),
            )),
            (HostState::Asleep, _) => Err(Cow::Owned(
                daneel_i18n::rowmenu::IS_ASLEEP
                    .fill(&[&self.label(&h.name)])
                    .to_string(),
            )),
            (HostState::Reconnecting, _) => Err(Cow::Owned(
                daneel_i18n::rowmenu::IS_RECONNECTING
                    .fill(&[&self.label(&h.name)])
                    .to_string(),
            )),
            (HostState::Auth, _) => Err(Cow::Owned(
                daneel_i18n::rowmenu::MUST_FIX
                    .fill(&[&self.label(&h.name)])
                    .to_string(),
            )),
            (HostState::Online | HostState::Here, None) => {
                Err(Cow::Borrowed(daneel_i18n::rowmenu::NO_SERVER.get()))
            }
            (HostState::Online | HostState::Here, Some(s)) => {
                Ok(Peek::There(h.name.clone(), s, p.pane_id))
            }
        })
    }

    /// The selected pane and its host.
    pub(crate) fn selected(&self) -> Option<(&HostPanes, &PaneRow)> {
        match self.lines.get(self.cur.at())? {
            Line::Pane { host, pane, .. } => {
                let h = &self.hosts[*host];
                Some((h, &h.panes[*pane]))
            }
            _ => None,
        }
    }

    fn select(&mut self, at: usize) {
        if self.cur.at() != at {
            self.beyond = false;
        }
        let on = self.id_at(at);
        self.cur.choose(at, on);
    }

    fn id_at(&self, at: usize) -> Option<Id> {
        id_of(&self.hosts, &self.inbox, self.lines.get(at)?)
    }

    /// R6, for the random sequences: each cursor's item is the one at its index.
    #[cfg(test)]
    pub(crate) fn cursors_hold(&self) -> bool {
        let queue = self.id_at(self.cur.at());
        let row = self.missed_rows.get(self.missed_cur.at());
        let missed = row.map(|&r| missed_id(&self.hosts, r));
        (queue.is_none() || queue.as_ref() == self.cur.on())
            && (!self.missed_open || missed.is_none() || missed.as_ref() == self.missed_cur.on())
            && (!self.ended_open
                || self
                    .ended_rows
                    .get(self.ended_cur.at())
                    .is_none_or(|&r| self.ended_cur.on() == Some(&ended_id(&self.hosts, r))))
    }

    /// Another filter: the first match, unless what is selected is one too, and either was asked for.
    fn arrange_from_the_top(&mut self) {
        self.cur.restart();
        self.arrange();
        self.cur.meant();
    }

    /// So many panes on, as far as there are any; past the last one the list itself moves.
    fn step(&mut self, n: isize) {
        let panes = || (0..self.lines.len()).filter(|&i| is_item(&self.lines[i]));
        let now = panes().position(|i| i == self.cur.at());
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
        let to = next.and_then(|n| panes().nth(n)).unwrap_or(self.cur.at());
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
        let mut to = self.cur.at();
        let mut moved = false;
        let mut j = self.cur.at();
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
            if !is_item(&self.lines[j]) {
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
                .filter(|&i| is_item(&self.lines[i]) && !is_item(&self.lines[i - 1]))
        };
        let to = if next {
            firsts().find(|i| *i > self.cur.at())
        } else {
            let own = firsts().take_while(|i| *i <= self.cur.at()).last();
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
        // the panes it could list, of which the filter's "N of M" counts (Panel release check F7: the shells it never lists were counted)
        let mut listable = 0;
        for (h, host) in hosts.iter().enumerate() {
            for (p, r) in host.panes.iter().enumerate() {
                if !r.agent() && !self.show_shells {
                    continue;
                }
                listable += 1;
                if !self.hay[h][p].contains(&needle)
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
        let mut lines = Vec::with_capacity(waiting.len() + others.len() + hosts.len() + 6);
        let line = |&(host, pane): &(usize, usize), waiting| Line::Pane {
            host,
            pane,
            waiting,
        };
        let inbox_shown = self.filter.is_empty()
            && self.only.is_none()
            && self
                .only_host
                .as_ref()
                .is_none_or(|n| self.own.name.as_ref() == Some(n));
        if inbox_shown && !self.inbox.is_empty() {
            let n = self.inbox.len();
            lines.push(Line::Inbox(n));
            lines.extend((0..n.min(ORDERS_SHOWN)).map(Line::Order));
            if n > ORDERS_SHOWN {
                lines.push(Line::More(n - ORDERS_SHOWN));
            }
            lines.push(Line::Blank);
        }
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
                .all(|h| h.health == Health::Ok && h.panes.iter().all(|p| !p.agent()));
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
        self.alone = own.is_some() && !hosts.is_empty() && remote().next().is_none();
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
            self.own_line = daneel_i18n::panel::OWN_HERE.fill(&[&label]).to_string();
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
        let listed = lines
            .iter()
            .filter(|l| matches!(l, Line::Pane { .. }))
            .count();
        self.counted = (listed, listable);
        let at = self.cur.at();
        // a cursor nobody has put anywhere starts on a pane, not on the orders over it: ⏎ on opening still goes to what waits
        let fresh = self.cur.on().is_none();
        let inbox = &self.inbox;
        self.cur.follow(
            |s| {
                lines.iter().position(|l| match l {
                    Line::Pane { host, pane, .. } => {
                        let h = &hosts[*host];
                        s.order.is_none()
                            && h.panes[*pane].pane_id == s.pane
                            && h.server == s.server
                            && h.name == s.host
                    }
                    Line::Order(i) => s.order.as_ref() == Some(&inbox[*i].id),
                    _ => false,
                })
            },
            // Gone: whatever is there now, or the next, or the one before.
            |at| {
                let at = at.min(lines.len());
                if fresh && let Some(p) = lines.iter().position(is_pane) {
                    return Some(p);
                }
                let after = (at..lines.len()).find(|&i| is_item(&lines[i]));
                after.or_else(|| (0..at).rev().find(|&i| is_item(&lines[i])))
            },
            |i| id_of(hosts, inbox, &lines[i]),
        );
        if self.cur.at() != at && lines.get(self.cur.at()).is_some_and(is_item) {
            self.beyond = false;
        }
        self.lines = lines;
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
            let (hosts, rows) = (&self.hosts, &self.missed_rows);
            self.missed_cur.follow(
                |on| {
                    rows.iter().position(|&(h, m)| {
                        let (h, e) = (&hosts[h], &hosts[h].missed[m]);
                        e.pane == on.pane && Some(e.server) == on.server && h.name == on.host
                    })
                },
                |at| rows.len().checked_sub(1).map(|last| at.min(last)),
                |i| rows.get(i).map(|&r| missed_id(hosts, r)),
            );
        }
    }

    fn missed_choose(&mut self, at: usize) {
        let on = self.missed_rows.get(at).map(|&r| missed_id(&self.hosts, r));
        self.missed_cur.choose(at, on);
    }

    pub(crate) fn missed_show(&mut self) {
        if self.missed_open {
            return;
        }
        self.missed_open = true;
        self.missed_seen.clear();
        self.missed_cur = Cursor::default();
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
        let at = self.missed_cur.at();
        let last = self.missed_rows.len().saturating_sub(1);
        let page = self.page.saturating_sub(1).max(1);
        let to = match with_name(k, |n| self.keys.find(n)) {
            Some(Do::Close) if k == Key::Esc => return self.missed_back(),
            Some(Do::Close) => return Then::Close,
            Some(Do::Missed) => return self.missed_back(),
            Some(Do::Open) => return self.missed_go(),
            Some(Do::Help) => {
                self.help = true;
                return Then::Stay;
            }
            Some(Do::Down) => (at + 1).min(last),
            Some(Do::Up) => at.saturating_sub(1),
            Some(Do::PageDown) => (at + page).min(last),
            Some(Do::PageUp) => at.saturating_sub(page),
            Some(Do::First) => 0,
            Some(Do::Last) => last,
            _ => return Then::Stay,
        };
        self.missed_choose(to);
        Then::Stay
    }

    /// ⏎ on an entry: to its pane as the queue's ⏎ does, if it is still there.
    pub(crate) fn missed_go(&mut self) -> Then {
        let Some(&(h, m)) = self.missed_rows.get(self.missed_cur.at()) else {
            return Then::Stay;
        };
        if self.missed_cur.takes_slid() {
            self.say(daneel_i18n::common::SLID.get());
            return Then::Stay;
        }
        let (host, e) = (&self.hosts[h], &self.hosts[h].missed[m]);
        if e.now == "gone" || host.server != Some(e.server) {
            self.say(daneel_i18n::rowmenu::PANE_GONE.get());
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

impl Panel {
    /// The sessions of every host, newest first.
    fn ended_arrange(&mut self) {
        self.ended_rows.clear();
        for (h, host) in self.hosts.iter().enumerate() {
            // Continue here's list: a host whose sessions are never moved has none in it, but this machine's own, which are listed and
            // say "it is here already" as with sync on (as its rows' menu does)
            if self.unsynced.contains(&host.name) && !self.here(host) {
                continue;
            }
            self.ended_rows
                .extend((0..host.ended.len()).map(|e| (h, e)));
        }
        let hosts = &self.hosts;
        // stable: the service's order among those of one time
        self.ended_rows
            .sort_by_key(|&(h, e)| std::cmp::Reverse(hosts[h].ended[e].at));
        if self.ended_open {
            let (hosts, rows) = (&self.hosts, &self.ended_rows);
            self.ended_cur.follow(
                |on| {
                    rows.iter()
                        .position(|&(h, e)| hosts[h].name == on.0 && hosts[h].ended[e].id == on.1)
                },
                |at| rows.len().checked_sub(1).map(|last| at.min(last)),
                |i| rows.get(i).map(|&r| ended_id(hosts, r)),
            );
        }
    }

    pub(crate) fn ended_show(&mut self) {
        if self.ended_open {
            return;
        }
        self.ended_open = true;
        self.ended_cur = Cursor::default();
        self.ended_top = 0;
        self.ended_arrange();
    }

    /// Since when the service has seen sessions end (unix seconds); 0: it does not say.
    pub(crate) fn ended_since(&self) -> i64 {
        self.hosts.iter().map(|h| h.ended_since).max().unwrap_or(0)
    }

    fn ended_key(&mut self, k: Key) -> Then {
        let at = self.ended_cur.at();
        let last = self.ended_rows.len().saturating_sub(1);
        let page = self.page.saturating_sub(1).max(1);
        let to = match with_name(k, |n| self.keys.find(n)) {
            // as the missed list: Esc and E go back, q closes the panel
            Some(Do::Close) if k != Key::Esc => return Then::Close,
            Some(Do::Close | Do::Ended) => {
                self.ended_open = false;
                return Then::Stay;
            }
            Some(Do::Open | Do::Continue) => return self.ended_go(),
            Some(Do::Help) => {
                self.help = true;
                return Then::Stay;
            }
            Some(Do::Down) => (at + 1).min(last),
            Some(Do::Up) => at.saturating_sub(1),
            Some(Do::PageDown) => (at + page).min(last),
            Some(Do::PageUp) => at.saturating_sub(page),
            Some(Do::First) => 0,
            Some(Do::Last) => last,
            _ => return Then::Stay,
        };
        let on = self.ended_rows.get(to).map(|&r| ended_id(&self.hosts, r));
        self.ended_cur.choose(to, on);
        Then::Stay
    }

    /// ⏎ or `c` on an entry.
    pub(crate) fn ended_go(&mut self) -> Then {
        let Some(&(h, e)) = self.ended_rows.get(self.ended_cur.at()) else {
            return Then::Stay;
        };
        if self.ended_cur.takes_slid() {
            self.say(daneel_i18n::common::SLID.get());
            return Then::Stay;
        }
        // the row menu's reasons, the same function (audit: an asleep host's entry, this machine's, one live again were continued)
        let why = self.continue_why(&self.hosts[h], Some(&self.hosts[h].ended[e].id), None);
        if let Some(why) = why {
            self.say(why);
            return Then::Stay;
        }
        let (host, e) = (&self.hosts[h], &self.hosts[h].ended[e]);
        Then::Continue {
            host: host.name.clone(),
            id: e.id,
            path: e.path.clone(),
        }
    }
}

fn ended_id(hosts: &[HostPanes], (h, e): (usize, usize)) -> (String, SessionId) {
    (hosts[h].name.clone(), hosts[h].ended[e].id)
}

/// The pane of a missed entry.
fn missed_id(hosts: &[HostPanes], (h, m): (usize, usize)) -> Id {
    let (h, e) = (&hosts[h], &hosts[h].missed[m]);
    Id {
        host: h.name.clone(),
        server: Some(e.server),
        pane: e.pane,
        order: None,
    }
}

fn id_of(hosts: &[HostPanes], inbox: &[Waiting], l: &Line) -> Option<Id> {
    match l {
        Line::Order(i) => Some(Id {
            host: String::new(),
            server: None,
            pane: 0,
            order: Some(inbox.get(*i)?.id.clone()),
        }),
        Line::Pane { host, pane, .. } => {
            let h = &hosts[*host];
            Some(id(h, &h.panes[*pane]))
        }
        _ => None,
    }
}

fn is_pane(l: &Line) -> bool {
    matches!(l, Line::Pane { .. })
}

/// A row the cursor rests on.
fn is_item(l: &Line) -> bool {
    matches!(l, Line::Pane { .. } | Line::Order(_))
}

pub(crate) fn id(h: &HostPanes, p: &PaneRow) -> Id {
    Id {
        host: h.name.clone(),
        server: h.server,
        pane: p.pane_id,
        order: None,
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

#[cfg(test)]
mod inbox_tests {
    use super::*;
    use crate::view::inbox_tests::{order, panel};

    /// Every acting key on an order's row says it is shown only, and does nothing else.
    #[test]
    fn enter_on_an_order_only_says_so() {
        let mut p = panel(vec![order(1, "one"), order(2, "two")]);
        assert_eq!(
            p.selected().map(|(_, r)| r.pane_id),
            Some(1),
            "opening starts on the pane"
        );
        p.key(Key::Up);
        assert_eq!(p.order_selected().map(|o| o.id.as_str()), Some("order-2"));
        let before = (p.cur.at(), p.lines.clone(), p.inbox.clone());
        for k in ['x', 'z', '.', 'm']
            .map(Key::Char)
            .into_iter()
            .chain([Key::Enter])
        {
            p.message = None;
            let then = p.key(k);
            assert_eq!(then, Then::Stay, "{k:?}");
            assert_eq!(
                p.message.as_deref(),
                Some("an order is shown only: no key pastes it yet"),
                "{k:?}"
            );
        }
        assert_eq!((p.cur.at(), p.lines.clone(), p.inbox.clone()), before);
        assert!(p.menu.is_none() && p.undo.is_none());
    }

    /// The orders can be read before any host has answered: the cursor still starts on a pane.
    #[test]
    fn the_first_cursor_is_on_a_pane() {
        let mut p = panel(Vec::new());
        let hosts = std::mem::take(&mut p.hosts);
        p.cur = Cursor::default();
        p.arrange();
        p.inbox(vec![order(1, "one")]);
        p.cur = Cursor::default();
        p.news(Answer::Hosts(hosts), 1120);
        assert_eq!(p.selected().map(|(_, r)| r.pane_id), Some(1));
    }

    #[test]
    fn the_cursor_stays_on_its_order() {
        let mut p = panel(vec![order(1, "one"), order(2, "two")]);
        p.key(Key::Up);
        p.inbox(vec![order(0, "new"), order(1, "one"), order(2, "two")]);
        assert_eq!(p.order_selected().map(|o| o.id.as_str()), Some("order-2"));
        // gone: what is near, and the key only says so once
        p.inbox(vec![order(0, "new"), order(1, "one")]);
        assert_eq!(p.key(Key::Enter), Then::Stay);
        assert_eq!(p.message.as_deref(), Some(SLID));
    }
}
