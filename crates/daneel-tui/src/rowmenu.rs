//! Board 29, the panel's row menu: drawn by the panel (display-menu does nothing over a popup), its items always there in the same place.
//! One that cannot be done is dim, with why; its key on the list says why for 1.5 s. Every item's key works on the list too. The one exception:
//! Continue here is left out for a host of `sync = false`, whose sessions are never moved (`hidden`); its key still says why.

use crate::model::{Named, Panel, Then, with_name};
use crate::rename::{Done, Rename};
use daneel_client::menu::{HostState, state_of};
use daneel_client::panel::{AGENT_COMMANDS, HostPanes, PaneRow, ServerId};
use daneel_core::keymap::Do;
use daneel_core::state::AgentState;
use daneel_i18n::rowmenu as t;
use daneel_term::Key;
use std::borrow::Cow;
use std::time::{Duration, Instant};

/// In the board's order; `None` is a line between groups.
pub(crate) const ITEMS: [Option<Do>; 18] = [
    Some(Do::Open),
    Some(Do::View),
    Some(Do::Peek),
    Some(Do::SendFile),
    None,
    Some(Do::Move),
    Some(Do::Fork),
    Some(Do::Continue),
    Some(Do::Rename),
    Some(Do::Seen),
    Some(Do::Snooze),
    None,
    Some(Do::Export),
    Some(Do::CopyId),
    None,
    Some(Do::Host),
    Some(Do::Wake),
    Some(Do::CloseView),
];

/// How long the footer says why a key did nothing (board 29).
pub(crate) const BRIEF: Duration = Duration::from_millis(1500);

/// The menu of one pane: it closes when that pane is no longer the selected one (gone, or the list moved under it).
pub(crate) struct Open {
    pub(crate) host: String,
    pub(crate) server: Option<ServerId>,
    pub(crate) pane: i64,
    /// The chosen item, in `ITEMS`.
    pub(crate) at: usize,
    /// Board 30: a ▸ item's submenu, in the box's place; esc goes back to the menu. Its chosen item, by its key: news may change the
    /// list under it (audit D4c: by place, Connect now coming or going moved the choice to its neighbour).
    pub(crate) sub: Option<(Sub, &'static str)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sub {
    Export,
    Host,
}

/// What a submenu's item does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Does {
    /// Into `export.dir` in that format (`daneel export --format`).
    Export(&'static str),
    /// Panel item 9: the Markdown transcript onto the clipboard (a tmux buffer, and the terminal's by OSC 52), its newest `COPY_MAX` bytes.
    CopyMarkdown,
    /// The panel shows only that host's panes (the host menu's ⏎, as `daneel panel --host`).
    OnlyHost,
    Connect,
    /// New session… (board 46), where the host is here or online.
    New,
    Doctor,
    /// Rename (alias)…: tmux's prompt, once the panel has gone.
    Alias,
    /// Hide from bar, or Show in bar where it is hidden (this client's bar).
    Hide,
    /// Settings for HOST…: the settings popup at its hosts section, once the panel's has gone.
    Settings,
    /// What to do…: `daneel fix --popup` for a host a person must fix.
    Fix,
    /// Greyed: not built yet.
    Nothing,
}

/// A submenu's item: its key (the letter table's; not a setting), its label, why it is dim.
pub(crate) struct Item {
    pub(crate) key: &'static str,
    pub(crate) label: Cow<'static, str>,
    pub(crate) why: Option<Cow<'static, str>>,
    pub(crate) does: Does,
}

/// What an item does, when it can.
enum Can {
    Then(Then),
    /// The pane's tab gets a new name, typed in the footer.
    Rename {
        to: Named,
        label: String,
        name: String,
    },
}

/// A submenu's item that can be done: not dim, and not the line that only says something.
fn choosable(it: &Option<Item>) -> bool {
    it.as_ref()
        .is_some_and(|it| it.why.is_none() && it.does != Does::Nothing)
}

/// The first item that can be done, by its key.
fn first_key(items: &[Option<Item>]) -> &'static str {
    items
        .iter()
        .flatten()
        .find(|it| it.why.is_none() && it.does != Does::Nothing)
        .map_or("", |it| it.key)
}

/// `shown`: what is shown for its host (`Panel::label`).
pub(crate) fn label(d: Do, p: &PaneRow, snooze_minutes: i64, shown: &str) -> Cow<'static, str> {
    Cow::Borrowed(match d {
        Do::Open => t::OPEN_HERE.get(),
        Do::View => t::VIEW_ONLY.get(),
        Do::Peek => t::PEEK.get(),
        Do::SendFile => t::SEND_FILE.get(),
        Do::Move => t::MOVE_HERE.get(),
        Do::Fork => t::FORK_HERE.get(),
        Do::Continue => t::CONTINUE_HERE.get(),
        Do::Rename => t::RENAME.get(),
        Do::Seen => t::MARK_SEEN.get(),
        Do::Snooze if p.snoozed > 0 => t::UNSNOOZE.get(),
        Do::Snooze => return Cow::Owned(t::SNOOZE.fill(&[&snooze_minutes]).to_string()),
        Do::Export => t::EXPORT_AS.get(),
        Do::CopyId => t::COPY_TARGET_ID.get(),
        Do::Host => return Cow::Owned(t::HOST.fill(&[&shown]).to_string()),
        Do::Wake => return Cow::Owned(t::WAKE.fill(&[&shown]).to_string()),
        Do::CloseView => t::CLOSE_VIEW.get(),
        _ => "",
    })
}

impl Panel {
    /// Why a session of `h` cannot be continued here, or `None`: the one reason of the row menu (`pane`, its row) and of the ended list's
    /// Enter (no pane), so that the two never differ (audit). Built nothing but the reason of a host of `sync = false`, whose item is not drawn.
    pub(crate) fn continue_why(
        &self,
        h: &HostPanes,
        id: Option<&daneel_client::SessionId>,
        pane: Option<&PaneRow>,
    ) -> Option<Cow<'static, str>> {
        // after "continuing is off", which says more: no host's session moves then
        if self.continues && self.hidden(Do::Continue, h) {
            return Some(Cow::Owned(t::NO_SYNC_THERE.fill(&[&h.name]).to_string()));
        }
        self.continue_why_static(h, id, pane).map(Cow::Borrowed)
    }

    /// Why that pane's Claude session cannot be moved here, or `None`: what the snapshot and the configuration say before anything is asked.
    /// What only the hub and that machine can say (the lease held by its sync_name, the folder here, working or asking at that moment, someone
    /// at it) is asked after the click, and again there at the end step. Built nothing but a reason that names the host.
    pub(crate) fn move_why(&self, h: &HostPanes, p: &PaneRow) -> Option<Cow<'static, str>> {
        let b = |s: &'static str| Some(Cow::Borrowed(s));
        if !self.continues {
            return b(t::MOVING_IS_OFF.get());
        }
        if p.command == "opencode" {
            return b(t::OPENCODE_NEVER_COPIED.get());
        }
        if p.command == "daneel" {
            return b(t::IS_A_VIEW_MOVE.get());
        }
        if self.here(h) {
            return b(t::HERE_ALREADY.get());
        }
        match state_of(h, self.own.name.as_deref()) {
            HostState::Online => {}
            HostState::Reconnecting => return b(t::NOT_ANSWERING_NOW.get()),
            HostState::Auth => return b(t::MUST_BE_FIXED.get()),
            HostState::Off => return b(t::OFF_MAYBE_OPEN.get()),
            HostState::Here => return b(t::HERE_ALREADY.get()),
            HostState::Asleep => return b(t::ASLEEP_OR_OFF.get()),
        }
        if h.server.is_none() {
            return b(t::NO_SERVER.get());
        }
        // its end goes over the person's own login, to the agent's verb installed there
        if self.streamed.contains(&h.name) {
            return b(t::AGENT_SENT_CHANGE.get());
        }
        // its agent's hello had no end-agent: nothing is asked of it (`None`: a service that does not say; the agent refuses then)
        if h.can_move == Some(false) {
            return Some(Cow::Owned(
                t::AGENT_TOO_OLD_TO_MOVE.fill(&[&h.name]).to_string(),
            ));
        }
        let unsynced = |n: &&str| self.unsynced.iter().any(|u| u == n);
        if let Some(n) = [Some(h.name.as_str()), self.own.name.as_deref()]
            .into_iter()
            .flatten()
            .find(unsynced)
        {
            return Some(Cow::Owned(t::NO_SYNC_THERE.fill(&[&n]).to_string()));
        }
        if !self.sync_named.contains(&h.name) {
            return Some(Cow::Owned(t::NO_SYNC_NAME.fill(&[&h.name]).to_string()));
        }
        let Some(id) = p.claude_session.as_ref() else {
            return b(t::NO_SESSION_TO_MOVE.get());
        };
        let open = AGENT_COMMANDS.contains(&p.command.as_str())
            || matches!(p.state, Some(AgentState::Working | AgentState::Blocked(_)));
        if !open {
            return b(t::ENDED_THERE.get());
        }
        let twice = self.hosts.iter().any(|o| {
            o.panes
                .iter()
                .any(|q| q.claude_session.as_ref() == Some(id) && !std::ptr::eq(p, q))
        });
        twice.then(|| Cow::Borrowed(t::OPEN_TWICE.get()))
    }

    /// Whether `d` is left out of the menu of that host's rows, not dimmed: only Continue here, for a host of `sync = false`. Not this
    /// machine's own rows: there it says "it is here already", dimmed, as with sync on (it was gone from them).
    pub(crate) fn hidden(&self, d: Do, h: &HostPanes) -> bool {
        d == Do::Continue && self.unsynced.contains(&h.name) && !self.here(h)
    }

    /// The other reasons, each a text of the table.
    fn continue_why_static(
        &self,
        h: &HostPanes,
        id: Option<&daneel_client::SessionId>,
        pane: Option<&PaneRow>,
    ) -> Option<&'static str> {
        if !self.continues {
            return Some(t::CONTINUING_IS_OFF.get());
        }
        if pane.is_some_and(|p| p.command == "opencode") {
            return Some(t::OPENCODE_NEVER_COPIED.get());
        }
        if self.here(h) {
            return Some(t::HERE_ALREADY.get());
        }
        // a machine that does not answer now can still have that Claude open: what it is, said (second audit)
        match state_of(h, self.own.name.as_deref()) {
            HostState::Online => {}
            HostState::Reconnecting => return Some(t::NOT_ANSWERING_NOW.get()),
            HostState::Auth => return Some(t::MUST_BE_FIXED.get()),
            HostState::Off => return Some(t::OFF_MAYBE_OPEN.get()),
            // `here` above has said it already
            HostState::Here => return Some(t::HERE_ALREADY.get()),
            HostState::Asleep => return Some(t::ASLEEP_OR_OFF.get()),
        }
        let open = |p: &PaneRow| {
            AGENT_COMMANDS.contains(&p.command.as_str())
                || matches!(p.state, Some(AgentState::Working | AgentState::Blocked(_)))
        };
        if pane.is_some_and(open) {
            return Some(t::OPEN_THERE.get());
        }
        let Some(id) = id else {
            return Some(t::NO_SESSION.get());
        };
        // the same session on any other pane of any host, this machine's included, whatever its command: a continued tab's pane says
        // daneel or claude, idle or done, and is live all the same (audit: the session was continued twice here)
        let elsewhere = self.hosts.iter().any(|o| {
            o.panes.iter().any(|q| {
                q.claude_session.as_ref() == Some(id) && !pane.is_some_and(|p| std::ptr::eq(p, q))
            })
        });
        elsewhere.then_some(t::OPEN_THERE.get())
    }

    /// Why a session of `h` cannot be forked here, or `None`: the row menu's (`pane`, its row) and the ended list's `f` (no pane). Unlike Continue
    /// here, neither this machine's own session nor one open on another machine, nor a host that does not answer, stops it: a fork never
    /// asks nor takes the parent's lease (folder.rs fork_argv), it starts from the transcript the sync program has brought here.
    pub(crate) fn fork_why(
        &self,
        h: &HostPanes,
        id: Option<&daneel_client::SessionId>,
        pane: Option<&PaneRow>,
    ) -> Option<Cow<'static, str>> {
        if !self.continues {
            return Some(Cow::Borrowed(t::FORKING_IS_OFF.get()));
        }
        if pane.is_some_and(|p| p.command == "opencode") {
            return Some(Cow::Borrowed(t::OPENCODE_NEVER_COPIED.get()));
        }
        // Daneel's own pane: a view's (its conversation is the other machine's pane's, a row of its own)
        if pane.is_some_and(|p| p.command == "daneel") {
            return Some(Cow::Borrowed(t::IS_A_VIEW.get()));
        }
        // a host of sync = false: its transcript never reaches the hub; this machine of sync = false: the fork's program, the sync program,
        // does not run here (configuration.md, hosts.<name>.sync), whosever the session
        let unsynced = |n: &&str| self.unsynced.iter().any(|u| u == n);
        if let Some(n) = [Some(h.name.as_str()), self.own.name.as_deref()]
            .into_iter()
            .flatten()
            .find(unsynced)
        {
            return Some(Cow::Owned(t::NO_SYNC_THERE.fill(&[&n]).to_string()));
        }
        id.is_none()
            .then_some(Cow::Borrowed(t::NO_SESSION_TO_FORK.get()))
    }

    pub(crate) fn here(&self, h: &HostPanes) -> bool {
        self.own.name.as_deref() == Some(h.name.as_str())
    }

    /// The first view here of that pane, as `own::view` goes to it: whether one types into it. `None`: none, or not looked up. Built nothing:
    /// `why` is drawn twice a second (audit), so a target `HOST/PID-START/PANE` is read in place.
    fn typing_view(&self, h: &HostPanes, p: &PaneRow) -> Option<bool> {
        let s = h.server?;
        let is = |t: &str| {
            let Some((host, rest)) = t.split_once('/') else {
                return false;
            };
            let Some((server, pane)) = rest.split_once('/') else {
                return false;
            };
            let Some((pid, start)) = server.split_once('-') else {
                return false;
            };
            host == h.name
                && pid.parse() == Ok(s.pid)
                && start.parse() == Ok(s.start_time)
                && pane.parse() == Ok(p.pane_id)
        };
        self.views
            .as_ref()?
            .iter()
            .find(|(t, _)| is(t))
            .map(|&(_, typing)| typing)
    }

    /// Why a call over ssh to that host's panes cannot go now; `None`: it can (audit D4c: one to a host that does not answer froze the panel
    /// until ssh gave up).
    fn unreachable(&self, h: &HostPanes) -> Option<Cow<'static, str>> {
        if h.server.is_none() {
            return Some(Cow::Borrowed(t::NO_SERVER.get()));
        }
        match state_of(h, self.own.name.as_deref()) {
            HostState::Off => Some(Cow::Owned(
                t::IS_OFF.fill(&[&self.label(&h.name)]).to_string(),
            )),
            HostState::Asleep => Some(Cow::Owned(
                t::IS_ASLEEP.fill(&[&self.label(&h.name)]).to_string(),
            )),
            HostState::Reconnecting => Some(Cow::Owned(
                t::IS_RECONNECTING.fill(&[&self.label(&h.name)]).to_string(),
            )),
            HostState::Auth => Some(Cow::Owned(
                t::MUST_FIX.fill(&[&self.label(&h.name)]).to_string(),
            )),
            HostState::Here | HostState::Online => None,
        }
    }

    /// Why `d` cannot be done on this pane; `None`: it can. Drawn for every item twice a second while the menu is open, so it builds
    /// nothing but a reason that names the host.
    fn why(&self, d: Do, h: &HostPanes, p: &PaneRow) -> Option<Cow<'static, str>> {
        let here = self.here(h);
        let local = self.local().is_some();
        let no_server = || {
            h.server
                .is_none()
                .then_some(Cow::Borrowed(t::NO_SERVER.get()))
        };
        // this machine's, where it does not answer now; another's: so far only here
        let only_here = || {
            Cow::Borrowed(if here {
                t::THIS_DOES_NOT_ANSWER.get()
            } else {
                t::ONLY_HERE_SO_FAR.get()
            })
        };
        match d {
            Do::Open if local => None,
            // this machine's own too: its built-in agent shows it (daneel-transport peek_here)
            Do::Peek if local => None,
            // View only is a view (board 45): of a pane of this machine there is none, Enter goes to it
            Do::View if local || here => Some(Cow::Borrowed(t::RUNS_HERE.get())),
            // own::view refuses it (audit): what would be typed in the view it goes to reaches that machine; said before the key (F3)
            Do::View if self.typing_view(h, p) == Some(true) => {
                Some(Cow::Borrowed(t::TYPING_VIEW_OPEN.get()))
            }
            // this machine's own path is pasted, nothing is copied
            Do::SendFile if local => None,
            // the agent's put: one sent along with every call has none to run
            Do::SendFile if self.streamed.contains(&h.name) => {
                Some(Cow::Borrowed(t::AGENT_SENT_SEND.get()))
            }
            // board 44: its ssh holds the terminal, so the agent cannot come along on stdin (own::join says the same)
            Do::Open | Do::View | Do::Peek if self.streamed.contains(&h.name) => {
                Some(Cow::Borrowed(t::AGENT_SENT_SHOW.get()))
            }
            Do::Open | Do::View | Do::Peek | Do::SendFile => {
                match state_of(h, self.own.name.as_deref()) {
                    HostState::Here => Some(Cow::Borrowed(t::THIS_DOES_NOT_ANSWER.get())),
                    HostState::Online => no_server(),
                    HostState::Off => Some(Cow::Owned(
                        t::IS_OFF.fill(&[&self.label(&h.name)]).to_string(),
                    )),
                    HostState::Asleep => Some(Cow::Owned(
                        t::IS_ASLEEP.fill(&[&self.label(&h.name)]).to_string(),
                    )),
                    HostState::Reconnecting => Some(Cow::Owned(
                        t::IS_RECONNECTING.fill(&[&self.label(&h.name)]).to_string(),
                    )),
                    HostState::Auth => Some(Cow::Owned(
                        t::MUST_FIX.fill(&[&self.label(&h.name)]).to_string(),
                    )),
                }
            }
            // panel item 5: another machine's over the person's own ssh, as Export
            Do::Rename | Do::Seen if local => (d == Do::Seen && p.state != Some(AgentState::Done))
                .then_some(Cow::Borrowed(t::NOT_DONE.get())),
            Do::Seen if p.state != Some(AgentState::Done) => Some(Cow::Borrowed(t::NOT_DONE.get())),
            Do::Rename | Do::Seen if here => Some(only_here()),
            Do::Rename | Do::Seen if self.streamed.contains(&h.name) => {
                Some(Cow::Borrowed(t::AGENT_SENT_CHANGE.get()))
            }
            Do::Rename | Do::Seen => self.unreachable(h),
            Do::Snooze if p.snoozed == 0 && !matches!(p.state, Some(AgentState::Blocked(_))) => {
                Some(Cow::Borrowed(t::DOES_NOT_ASK.get()))
            }
            Do::Snooze | Do::CopyId => no_server(),
            Do::CloseView if here => Some(Cow::Borrowed(t::NO_VIEW_RUNS_HERE.get())),
            Do::CloseView => no_server().or_else(|| {
                // the views open here, once the run loop has looked (when the menu opens)
                h.server?;
                self.views.as_ref()?;
                self.typing_view(h, p)
                    .is_none()
                    .then_some(Cow::Borrowed(t::NOT_OPEN_HERE.get()))
            }),
            // a remote export goes over ssh: not to a host that does not answer (audit D4c: it froze the panel until ssh gave up)
            Do::Export => self.unreachable(h),
            Do::Host => None,
            Do::Continue => self.continue_why(h, p.claude_session.as_ref(), Some(p)),
            Do::Fork => self.fork_why(h, p.claude_session.as_ref(), Some(p)),
            Do::Move => self.move_why(h, p),
            // no wake address in the configuration yet (hosts.<n>.wake)
            Do::Wake if here => Some(Cow::Borrowed(t::MACHINE_YOU_ARE_ON.get())),
            Do::Wake if state_of(h, None) == HostState::Online => Some(Cow::Owned(
                t::IS_ONLINE.fill(&[&self.label(&h.name)]).to_string(),
            )),
            Do::Wake => Some(Cow::Borrowed(t::NO_WAKE_ADDRESS.get())),
            _ => Some(Cow::Borrowed(t::NOT_BUILT.get())),
        }
    }

    /// What doing `d` on this pane does: only for one that `why` lets through.
    fn then(&self, d: Do, h: &HostPanes, p: &PaneRow) -> Option<Can> {
        let then = |t| Some(Can::Then(t));
        let server = h.server;
        match d {
            Do::Open => match self.local() {
                Some((server, pane)) => then(Then::Open { server, pane }),
                None => then(Then::Join {
                    host: h.name.clone(),
                    server: server?,
                    pane: p.pane_id,
                }),
            },
            Do::View => then(Then::Look {
                host: h.name.clone(),
                server: server?,
                pane: p.pane_id,
            }),
            Do::Peek => then(Then::PeekAt {
                host: h.name.clone(),
                server: server?,
                pane: p.pane_id,
                title: format!(
                    "peek {} {} {}",
                    self.label(&h.name),
                    p.window,
                    p.window_name
                ),
            }),
            Do::SendFile => then(Then::SendAt {
                host: h.name.clone(),
                server: server?,
                pane: p.pane_id,
                title: format!(
                    "{}{} {}",
                    daneel_i18n::menus::SEND_TITLE.fill(&[&self.label(&h.name)]),
                    p.window,
                    p.window_name
                ),
            }),
            Do::Rename => Some(Can::Rename {
                to: match self.local() {
                    Some((server, pane)) => Named::Here { server, pane },
                    None => Named::There {
                        host: h.name.clone(),
                        server: server?,
                        pane: p.pane_id,
                    },
                },
                label: format!("{} {}", p.window, p.window_name),
                name: p.window_name.clone(),
            }),
            Do::Seen => match self.local() {
                Some((server, pane)) => then(Then::Seen { server, pane }),
                None => then(Then::SeenThere {
                    host: h.name.clone(),
                    server: server?,
                    pane: p.pane_id,
                    command: p.command.clone(),
                }),
            },
            Do::Snooze => then(Then::Snooze {
                host: h.name.clone(),
                server: server?,
                pane: p.pane_id,
                on: p.snoozed == 0,
            }),
            Do::CopyId => {
                let s = server?;
                then(Then::Copy(format!(
                    "{}/{}-{}/{}",
                    h.name, s.pid, s.start_time, p.pane_id
                )))
            }
            Do::Continue => then(Then::Continue {
                host: h.name.clone(),
                id: p.claude_session?,
                path: p.path.clone(),
                group: p.group.clone(),
            }),
            Do::Fork => then(Then::Fork {
                host: h.name.clone(),
                id: p.claude_session?,
                path: p.path.clone(),
                group: p.group.clone(),
            }),
            Do::Move => {
                let s = server?;
                then(Then::Move {
                    host: h.name.clone(),
                    server: format!("{}-{}", s.pid, s.start_time),
                    pane: u32::try_from(p.pane_id).ok()?,
                    id: p.claude_session?,
                    session: p.session.clone(),
                    window: p.window,
                    window_name: p.window_name.clone(),
                    path: p.path.clone(),
                    group: p.group.clone(),
                    state: p.state,
                })
            }
            Do::CloseView => then(Then::CloseView {
                host: h.name.clone(),
                server: server?,
                pane: p.pane_id,
            }),
            _ => None,
        }
    }

    /// Why each item of the selected pane's menu cannot be done (`None`: it can), for the drawing.
    pub(crate) fn why_not(&self, d: Do) -> Option<Cow<'static, str>> {
        let (h, p) = self.selected()?;
        self.why(d, h, p)
    }

    /// `d` on the selected pane, from the list or from its menu. Never silent: what does nothing says why.
    pub(crate) fn act(&mut self, d: Do) -> Then {
        // Not one that is out of sight: the first key brings it back, and that is what it does, and it says so (it was silent: the next key
        // came to nothing without a word, audit of the row-menu repair)
        if self.beyond {
            self.beyond = false;
            self.brief(daneel_i18n::help::PANE_BACK_IN_SIGHT.get().to_owned());
            return Then::Stay;
        }
        let Some((h, p)) = self.selected() else {
            self.brief(t::NOTHING_SELECTED.get().to_owned());
            return Then::Stay;
        };
        if let Some(why) = self.why(d, h, p) {
            let said = t::ITEM_WHY
                .fill(&[&label(d, p, self.snooze_minutes, self.label(&h.name)), &why])
                .to_string();
            self.brief(said);
            return Then::Stay;
        }
        if let Some(sub) = match d {
            Do::Export => Some(Sub::Export),
            Do::Host => Some(Sub::Host),
            _ => None,
        } {
            // from the list: the menu opens on its submenu
            if self.menu.is_none() {
                self.open_menu();
            }
            let first = first_key(&self.sub_items(sub));
            if let Some(m) = &mut self.menu {
                m.at = ITEMS.iter().position(|i| *i == Some(d)).unwrap_or(m.at);
                m.sub = Some((sub, first));
            }
            return Then::Stay;
        }
        let on = matches!(d, Do::Seen | Do::Snooze)
            .then(|| (crate::model::id(h, p), (p.state, p.snoozed), Instant::now()));
        let can = self.then(d, h, p);
        self.acted = on;
        match can {
            Some(Can::Then(t)) => t,
            Some(Can::Rename { to, label, name }) => {
                self.renaming = Some((to, Rename::new(&label, &name)));
                Then::Stay
            }
            None => Then::Stay,
        }
    }

    /// Said in the footer for `BRIEF`.
    pub(crate) fn brief(&mut self, what: String) {
        self.message = Some(Cow::Owned(what));
        self.until = Some(Instant::now() + BRIEF);
    }

    pub(crate) fn open_menu(&mut self) {
        if self.beyond {
            self.beyond = false;
            self.brief(daneel_i18n::help::PANE_BACK_IN_SIGHT.get().to_owned());
            return;
        }
        let Some((h, p)) = self.selected() else {
            self.brief(t::NOTHING_SELECTED.get().to_owned());
            return;
        };
        let mut m = Open {
            host: h.name.clone(),
            server: h.server,
            pane: p.pane_id,
            at: 0,
            sub: None,
        };
        m.at = (0..ITEMS.len()).find(|&i| self.choosable(i)).unwrap_or(0);
        self.menu = Some(m);
    }

    fn choosable(&self, i: usize) -> bool {
        ITEMS[i].is_some_and(|d| self.why_not(d).is_none())
    }

    /// The menu stays only on the pane it was opened on: gone, or out of the list, it goes too.
    pub(crate) fn menu_still_holds(&mut self) {
        let Some(m) = &self.menu else {
            return;
        };
        let is = |h: &HostPanes, p: &PaneRow| {
            h.name == m.host && h.server == m.server && p.pane_id == m.pane
        };
        if self.selected().is_some_and(|(h, p)| is(h, p)) {
            return;
        }
        let there = self.hosts.iter().any(|h| h.panes.iter().any(|p| is(h, p)));
        self.menu = None;
        self.views = None;
        self.looked = false;
        if !there {
            self.brief(t::PANE_GONE.get().to_owned());
        }
    }

    /// The chosen item `by` on among what can be done, round; where nothing else can be, it stays.
    pub(crate) fn menu_step(&mut self, by: isize) {
        let Some(at) = self.menu.as_ref().map(|m| m.at) else {
            return;
        };
        let n = ITEMS.len() as isize;
        let mut i = at as isize;
        for _ in 0..n {
            i = (i + by).rem_euclid(n);
            if self.choosable(i as usize) {
                if let Some(m) = &mut self.menu {
                    m.at = i as usize;
                }
                return;
            }
        }
    }

    pub(crate) fn close_menu(&mut self) {
        self.menu = None;
        self.views = None;
        self.looked = false;
    }

    /// A key while the menu is open: ↑↓ choose, ⏎ does it, an item's key does that one, esc goes back to the list.
    pub(crate) fn menu_key(&mut self, k: Key) -> Then {
        let Some(at) = self.menu.as_ref().map(|m| m.at) else {
            return Then::Stay;
        };
        if let Some((sub, key)) = self.menu.as_ref().and_then(|m| m.sub) {
            return self.sub_key(sub, key, k);
        }
        let d = with_name(k, |n| self.keys.find(n));
        let chosen = match (k, d) {
            (Key::Enter, _) => ITEMS[at],
            (Key::Esc, _) | (_, Some(Do::Close | Do::Menu)) => {
                self.close_menu();
                return Then::Stay;
            }
            (Key::Up, _) | (_, Some(Do::Up)) => {
                self.menu_step(-1);
                return Then::Stay;
            }
            (Key::Down, _) | (_, Some(Do::Down)) => {
                self.menu_step(1);
                return Then::Stay;
            }
            (_, Some(d)) if ITEMS.contains(&Some(d)) => Some(d),
            _ => None,
        };
        let Some(d) = chosen else {
            return Then::Stay;
        };
        self.choose(d)
    }

    /// An item of the menu, by key, ⏎ or a click: a dim one says why and the menu stays.
    pub(crate) fn choose(&mut self, d: Do) -> Then {
        if self.why_not(d).is_none() && !matches!(d, Do::Export | Do::Host) {
            self.close_menu();
        }
        self.act(d)
    }

    /// Board 30's submenus, as the panel draws them (the tab menu's are `daneel menu export|tab-host`, the same items). `None`: a line.
    pub(crate) fn sub_items(&self, sub: Sub) -> Vec<Option<Item>> {
        let Some((h, _)) = self.selected() else {
            return Vec::new();
        };
        let it = |key, label: Cow<'static, str>, does| {
            Some(Item {
                key,
                label,
                why: None,
                does,
            })
        };
        let not_built = |key, label: &'static str| {
            Some(Item {
                key,
                label: Cow::Borrowed(label),
                why: Some(Cow::Borrowed(t::NOT_BUILT.get())),
                does: Does::Nothing,
            })
        };
        match sub {
            Sub::Export => {
                let mut v = vec![
                    it("1", Cow::Borrowed(t::PLAIN_TEXT.get()), Does::Export("txt")),
                    it(
                        "2",
                        Cow::Borrowed(t::MARKDOWN_TRANSCRIPT.get()),
                        Does::Export("md"),
                    ),
                    it(
                        "3",
                        Cow::Borrowed(t::REBUILT_SCREEN.get()),
                        Does::Export("ansi"),
                    ),
                    None,
                    not_built("v", t::VIEW_IN_TAB.get()),
                    it(
                        "y",
                        Cow::Borrowed(t::COPY_MARKDOWN.get()),
                        Does::CopyMarkdown,
                    ),
                ];
                if !self.export_dir.is_empty() {
                    v.push(None);
                    v.push(Some(Item {
                        key: "",
                        label: Cow::Owned(format!("{}{}", t::SAVED_TO.get(), self.export_dir)),
                        why: None,
                        does: Does::Nothing,
                    }));
                }
                v
            }
            // Board 27's table, as `daneel_client::menu::host` has it: Connect now only where it is not connected; no Hide for this machine
            Sub::Host => {
                let s = state_of(h, self.own.name.as_deref());
                let n = self.label(&h.name);
                // the chip menu's labels (daneel_client::menu::host), with the host's name
                let mut v = vec![
                    it(
                        daneel_core::theme::glyph("⏎"),
                        Cow::Owned(t::PANEL_FOR.fill(&[&n]).to_string()),
                        Does::OnlyHost,
                    ),
                    // board 27: online and here; elsewhere greyed with why
                    Some(Item {
                        key: "n",
                        label: Cow::Owned(t::NEW_SESSION_ON.fill(&[&n]).to_string()),
                        why: (!matches!(s, HostState::Here | HostState::Online))
                            .then_some(Cow::Borrowed(t::NOT_ONLINE.get())),
                        does: Does::New,
                    }),
                ];
                // board 44: only where a person must act (the chip menu gives it no key; the panel's `w`)
                if s == HostState::Auth {
                    v.insert(1, it("w", Cow::Borrowed(t::WHAT_TO_DO.get()), Does::Fix));
                }
                if matches!(
                    s,
                    HostState::Reconnecting | HostState::Auth | HostState::Off | HostState::Asleep
                ) {
                    v.push(it("C", Cow::Borrowed(t::RETRY_NOW.get()), Does::Connect));
                }
                v.push(it("D", Cow::Borrowed(t::DOCTOR.get()), Does::Doctor));
                v.push(it("r", Cow::Borrowed(t::RENAME_ALIAS.get()), Does::Alias));
                // board 27: "H there reads Show in bar"
                if s != HostState::Here {
                    let l = if self.hides(&h.name) {
                        t::SHOW_IN_BAR.get()
                    } else {
                        t::HIDE_FROM_BAR.get()
                    };
                    v.push(it("H", Cow::Borrowed(l), Does::Hide));
                }
                v.push(it(
                    ",",
                    Cow::Owned(t::SETTINGS_FOR.fill(&[&n]).to_string()),
                    Does::Settings,
                ));
                v
            }
        }
    }

    /// The title of a submenu: what it is of.
    pub(crate) fn sub_title(&self, sub: Sub) -> String {
        let Some((h, p)) = self.selected() else {
            return String::new();
        };
        match sub {
            // board 30: the tab's name, no index (hand check D4)
            Sub::Export => t::EXPORT_TITLE
                .fill(&[&self.label(&h.name), &p.window_name])
                .to_string(),
            Sub::Host => {
                let found = state_of(h, self.own.name.as_deref());
                let asleep = match (found, h.asleep_since) {
                    (HostState::Asleep, Some(t)) => daneel_client::menu::asleep_since(t),
                    _ => String::new(),
                };
                let said = match found {
                    HostState::Asleep => asleep.as_str(),
                    HostState::Here => t::HERE.get(),
                    HostState::Online => t::ONLINE.get(),
                    HostState::Reconnecting => t::RECONNECTING.get(),
                    HostState::Auth => t::PERSON_MUST_FIX.get(),
                    HostState::Off => t::OFF.get(),
                };
                format!(" {} — {said} ", self.label(&h.name))
            }
        }
    }

    /// The place of the item with that key among these, or of the first that can be done where it is gone.
    pub(crate) fn sub_place(items: &[Option<Item>], key: &str) -> usize {
        items
            .iter()
            .position(|it| it.as_ref().is_some_and(|it| it.key == key))
            .or_else(|| items.iter().position(choosable))
            .unwrap_or(0)
    }

    /// A submenu's item, by its key, ⏎ or a click.
    pub(crate) fn sub_do(&mut self, sub: Sub, i: usize) -> Then {
        let items = self.sub_items(sub);
        let Some(Some(it)) = items.get(i) else {
            return Then::Stay;
        };
        if let Some(why) = &it.why {
            let said = t::ITEM_WHY.fill(&[&it.label, why]).to_string();
            self.brief(said);
            return Then::Stay;
        }
        let Some((h, p)) = self.selected() else {
            return Then::Stay;
        };
        let (host, server, pane) = (h.name.clone(), h.server, p.pane_id);
        let does = it.does;
        drop(items);
        match does {
            Does::Nothing => Then::Stay,
            Does::Export(format) => match server {
                Some(server) => {
                    self.close_menu();
                    Then::Export {
                        host,
                        server,
                        pane,
                        format,
                    }
                }
                None => {
                    self.brief(
                        t::ITEM_WHY
                            .fill(&[&t::EXPORT.get(), &t::NO_SERVER.get()])
                            .to_string(),
                    );
                    Then::Stay
                }
            },
            Does::CopyMarkdown => match server {
                Some(server) => {
                    self.close_menu();
                    Then::CopyMarkdown { host, server, pane }
                }
                None => {
                    self.brief(
                        t::ITEM_WHY
                            .fill(&[&t::COPY_MARKDOWN.get(), &t::NO_SERVER.get()])
                            .to_string(),
                    );
                    Then::Stay
                }
            },
            Does::OnlyHost => {
                self.close_menu();
                self.only_host(&host);
                Then::Stay
            }
            Does::Connect => {
                self.close_menu();
                Then::Connect(host)
            }
            Does::New => Then::New(host),
            Does::Doctor => Then::Doctor,
            Does::Settings => {
                self.close_menu();
                Then::Settings
            }
            Does::Fix => {
                self.close_menu();
                Then::Fix(host)
            }
            Does::Alias => Then::Alias(host),
            Does::Hide => {
                self.close_menu();
                let on = !self.hides(&host);
                Then::Hide(host, on)
            }
        }
    }

    /// A key while a submenu is open: its items' own keys, ↑↓, ⏎; esc goes back to the menu (board 29: one level), q and `.` close both.
    fn sub_key(&mut self, sub: Sub, key: &'static str, k: Key) -> Then {
        let d = with_name(k, |n| self.keys.find(n));
        match (k, d) {
            (Key::Enter, _) => {
                let items = self.sub_items(sub);
                let at = Self::sub_place(&items, key);
                // news took it out (a host that is back has no "Retry now"): the first one is nobody's choice
                let there = items.get(at).and_then(Option::as_ref).map(|it| it.key);
                drop(items);
                if there != Some(key) {
                    if let (Some(m), Some(to)) = (&mut self.menu, there) {
                        m.sub = Some((sub, to));
                    }
                    self.brief(daneel_i18n::common::SLID.get().to_owned());
                    return Then::Stay;
                }
                self.sub_do(sub, at)
            }
            (Key::Esc, _) => {
                if let Some(m) = &mut self.menu {
                    m.sub = None;
                }
                Then::Stay
            }
            (_, Some(Do::Close | Do::Menu)) => {
                self.close_menu();
                Then::Stay
            }
            (Key::Up, _) | (_, Some(Do::Up)) => {
                self.sub_step(-1);
                Then::Stay
            }
            (Key::Down, _) | (_, Some(Do::Down)) => {
                self.sub_step(1);
                Then::Stay
            }
            (Key::Char(c), _) => {
                let mut b = [0; 4];
                let c = &*c.encode_utf8(&mut b);
                // "" is no key: the line that says where exports go
                let found = self.sub_items(sub).iter().position(|it| {
                    it.as_ref()
                        .is_some_and(|it| !it.key.is_empty() && it.key == c)
                });
                match found {
                    Some(i) => self.sub_do(sub, i),
                    None => Then::Stay,
                }
            }
            _ => Then::Stay,
        }
    }

    /// The wheel or ↑↓ in an open submenu: to the next item that can be done, round.
    pub(crate) fn sub_step(&mut self, by: isize) {
        let Some((sub, key)) = self.menu.as_ref().and_then(|m| m.sub) else {
            return;
        };
        let items = self.sub_items(sub);
        let n = items.len() as isize;
        let mut i = Self::sub_place(&items, key) as isize;
        for _ in 0..n {
            i = (i + by).rem_euclid(n);
            if let Some(Some(it)) = items.get(i as usize).filter(|it| choosable(it)) {
                let to = it.key;
                if let Some(m) = &mut self.menu {
                    m.sub = Some((sub, to));
                }
                return;
            }
        }
    }

    /// A key while the tab's new name is typed.
    pub(crate) fn rename_key(&mut self, k: Key) -> Then {
        let Some((_, edit)) = &mut self.renaming else {
            return Then::Stay;
        };
        match edit.key(k) {
            None => Then::Stay,
            Some(Done::Cancel) => {
                self.renaming = None;
                Then::Stay
            }
            Some(Done::Save(name)) => match self.renaming.take().map(|(to, _)| to) {
                Some(Named::Here { server, pane }) => Then::Rename { server, pane, name },
                Some(Named::There { host, server, pane }) => Then::RenameThere {
                    host,
                    server,
                    pane,
                    name,
                },
                Some(Named::Group { windows, far }) => Then::PutInGroup { name, windows, far },
                Some(Named::GroupName { old }) => Then::RenameGroup { old, new: name },
                None => Then::Stay,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Own;
    use daneel_client::panel::from_wire;
    use daneel_core::keymap::Keymap;

    /// host-a is this machine: an ask (pane 1) and a done one (pane 2); host-b answers, one that asks (pane 5); host-c is off since long
    /// ago, one that is done (pane 7).
    const ANSWER: &str = r#"{"hosts":[
        {"host":"host-a","current":true,"age_ms":1,"server":{"pid":1,"start_time":2},"panes":[
            {"session":"s","window":1,"pane_id":1,"window_name":"api","command":"claude","state":"blocked","path":"/","title":"t","activity":5},
            {"session":"s","window":2,"pane_id":2,"window_name":"web","command":"claude","state":"done","path":"/","title":"t","activity":5}]},
        {"host":"host-b","current":true,"age_ms":1,"server":{"pid":3,"start_time":4},"panes":[
            {"session":"s","window":4,"pane_id":5,"window_name":"mobile","command":"claude","state":"blocked","path":"/","title":"t","activity":5}]},
        {"host":"host-c","ok":false,"error":{"code":"host_timeout","message":"no"},"current":true,"age_ms":90000000,"server":{"pid":6,"start_time":7},"panes":[
            {"session":"s","window":1,"pane_id":7,"window_name":"notes","command":"claude","state":"done","path":"/","title":"t","activity":5}]}]}"#;

    fn panel() -> Panel {
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: Some("host-a".to_owned()),
                home: None,
            },
        );
        p.continues = true;
        // host-b's sync_name is set: Move here…'s reason on its rows is what the row says
        p.sync_named = vec!["host-b".to_owned()];
        p.news(
            from_wire(&daneel_json::parse(ANSWER).expect("JSON")).expect("an answer"),
            0,
        );
        p
    }

    /// The panel with that host's pane selected.
    fn on(host: &str, pane: i64) -> Panel {
        let mut p = panel();
        for _ in 0..p.lines.len() {
            if p.selected()
                .is_some_and(|(h, r)| h.name == host && r.pane_id == pane)
            {
                return p;
            }
            p.key(Key::Down);
        }
        panic!("no {host} pane {pane}");
    }

    fn why(p: &Panel, d: Do) -> Option<String> {
        p.why_not(d).map(|w| w.into_owned())
    }

    fn text(p: &mut Panel, w: usize, h: usize) -> String {
        let f = p.render(w, h);
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
            .collect()
    }

    /// Board 29: every item, whatever the row, in the same place; what cannot be done says why.
    #[test]
    fn the_menu_never_hides_an_item() {
        let p = on("host-a", 1);
        assert_eq!(why(&p, Do::Open), None);
        assert_eq!(why(&p, Do::Rename), None);
        assert_eq!(why(&p, Do::Snooze), None);
        assert_eq!(why(&p, Do::CopyId), None);
        assert_eq!(
            (why(&p, Do::Export), why(&p, Do::Host)),
            (None, None),
            "▸: their submenus"
        );
        assert_eq!(why(&p, Do::Seen).as_deref(), Some("it is not done"));
        assert_eq!(
            why(&p, Do::CloseView).as_deref(),
            Some("it is no view: it runs here")
        );
        assert_eq!(
            why(&p, Do::Wake).as_deref(),
            Some("it is the machine you are on")
        );
        // Move here… and Fork here say why they are dim: this machine's own row, a row with no session id
        assert_eq!(why(&p, Do::Move), Some(t::HERE_ALREADY.en.to_owned()));
        assert_eq!(why(&p, Do::Fork), Some(t::NO_SESSION_TO_FORK.en.to_owned()));
        // Peek of this machine's pane: its built-in agent shows it
        assert_eq!(why(&p, Do::Peek), None);
        // View only is a view: none of a pane of here
        assert_eq!(
            why(&p, Do::View).as_deref(),
            Some("it runs here: Enter goes to it")
        );
        let mut b = on("host-b", 5);
        assert_eq!(why(&b, Do::Open), None, "another machine's: a view of it");
        assert_eq!(why(&b, Do::View), None, "and View only of it");
        assert_eq!(why(&b, Do::Peek), None, "and a peek of it");
        b.streamed(vec!["host-b".to_owned()]);
        assert_eq!(
            why(&b, Do::Open).as_deref(),
            Some(
                "its agent is sent along with every call: to show a pane it has to be installed there"
            ),
            "board 44: a streamed host's panes cannot open in a tab"
        );
        assert_eq!(why(&b, Do::View), why(&b, Do::Open), "nor as View only");
        assert_eq!(why(&b, Do::Peek), why(&b, Do::Open), "nor peeked");
        // and where Open cannot, Peek cannot, for the same reason
        let c = on("host-c", 7);
        assert_eq!(why(&c, Do::Peek).as_deref(), Some("host-c is off"));
        // panel item 5: another machine's over the person's own ssh, where its agent is installed and it answers
        let streamed = Some(
            "its agent is sent along with every call: to change a pane there it has to be installed there",
        );
        assert_eq!(why(&b, Do::Rename).as_deref(), streamed);
        b.streamed(Vec::new());
        assert_eq!(why(&b, Do::Seen).as_deref(), Some("it is not done"));
        assert_eq!(why(&b, Do::Rename), None);
        assert_eq!(why(&b, Do::CloseView), None);
        assert_eq!(why(&b, Do::Wake).as_deref(), Some("host-b is online"));
        let c = on("host-c", 7);
        assert_eq!(why(&c, Do::Open).as_deref(), Some("host-c is off"));
        assert_eq!(why(&c, Do::Snooze).as_deref(), Some("it does not ask"));
        assert_eq!(why(&c, Do::Seen).as_deref(), Some("host-c is off"));
        assert_eq!(why(&c, Do::Rename).as_deref(), Some("host-c is off"));
        assert_eq!(why(&c, Do::Wake).as_deref(), Some("no wake address"));
        // all 14 drawn, the dim ones with their why, in the board's order
        let mut c = c;
        c.key(Key::Char('.'));
        let t = text(&mut c, 100, 40);
        let order = [
            "Open here",
            "View only",
            "Peek",
            "Move here…",
            "Fork here",
            "Continue here",
            "Rename…",
            "Mark seen",
            "Snooze 15 m",
            "Export as ▸",
            "Copy target id",
            "Host host-c ▸",
            "Wake host-c",
            "Close view",
        ];
        let mut from = 0;
        for l in order {
            let at = t[from..]
                .find(l)
                .unwrap_or_else(|| panic!("{l} after {from}:\n{t}"))
                + from;
            from = at;
        }
        assert!(
            t.contains("host-c is off") && t.contains("no wake address"),
            "{t}"
        );
        assert!(t.contains("host-c 1 notes · off"), "{t}");
    }

    /// Continue here's reasons, the first that holds: each case also holds every later one that it can.
    #[test]
    fn a_session_live_on_another_pane_is_not_continued_whatever_its_command() {
        // the killed Claude's shell keeps its id; another pane carries it too, a continued tab, idle, its command daneel's (audit: it was
        // continued twice, since only an agent's command or a busy state counted)
        const ID: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let pane = |n: i64, command: &str, state: &str| {
            format!(
                r#"{{"session":"s","window":{n},"pane_id":{n},"window_name":"w","command":"{command}","state":"{state}","path":"/srv/example","title":"","claude_session":"{ID}"}}"#
            )
        };
        let answer = format!(
            r#"{{"hosts":[{{"host":"host-b","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{},{}]}}]}}"#,
            pane(3, "bash", "done"),
            pane(4, "daneel", "idle")
        );
        let mut p = panel();
        p.continues = true;
        p.news(
            from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer"),
            0,
        );
        p.cur.meant();
        let (h, q) = p.selected().expect("a row");
        assert_eq!(q.pane_id, 3, "the shell's row");
        let _ = h;
        assert_eq!(why(&p, Do::Continue), Some(t::OPEN_THERE.en.to_owned()));
    }

    /// The group follows the conversation (groups.md §2): Continue here carries the row's group (a view tab here's where one shows it, else
    /// its own machine's, snapshot4), only a name by the bar's rule; none, null, or a name the rule refuses carry none.
    #[test]
    fn continue_here_carries_the_rows_group() {
        const ID: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let continued = |group: &str| {
            let answer = format!(
                r#"{{"hosts":[{{"host":"host-b","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{{"session":"s","window":1,"pane_id":3,"window_name":"w","command":"bash","state":"done","path":"/srv/example","title":"","claude_session":"{ID}"{group}}}]}}]}}"#
            );
            let mut p = panel();
            p.continues = true;
            p.news(
                from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer"),
                0,
            );
            p.cur.meant();
            match p.key(Key::Char('c')) {
                Then::Continue { group, .. } => group,
                other => panic!("{group}: {other:?}"),
            }
        };
        assert_eq!(continued(r#","group":"infra""#).as_deref(), Some("infra"));
        assert_eq!(continued(r#","group":null"#), None);
        assert_eq!(continued(""), None);
        // the rule's refusals: a format character, a blank at an end, past 24 characters
        assert_eq!(continued(r#","group":"in#fra""#), None);
        assert_eq!(continued(r#","group":"infra ""#), None);
        assert_eq!(continued(r#","group":"abcdefghijklmnopqrstuvwxy""#), None);
    }

    #[test]
    fn move_here_says_why_in_order_and_hands_the_row_over() {
        const ID: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        // one row of `host` (another machine, unless host-a), its command, state and id; `named`: whether it has a sync_name
        let row = |host: &str, command: &str, state: &str, id: Option<&str>, named: bool| {
            let id = id.map_or("null".to_owned(), |i| format!("\"{i}\""));
            let health = match host {
                "host-c" => {
                    r#""ok":false,"error":{"code":"host_timeout","message":"no"},"age_ms":90000000"#
                }
                _ => r#""age_ms":1"#,
            };
            let answer = format!(
                r#"{{"hosts":[{{"host":"{host}","current":true,{health},"server":{{"pid":11,"start_time":22}},"panes":[{{"session":"main","window":3,"pane_id":9,"window_name":"dbx","command":"{command}","state":"{state}","path":"/srv/example/proj","title":"","claude_session":{id}}}]}}]}}"#
            );
            let mut p = panel();
            p.sync_named = if named {
                vec![host.to_owned()]
            } else {
                Vec::new()
            };
            p.news(
                from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer"),
                0,
            );
            p
        };
        let said = |p: &Panel| why(p, Do::Move);
        let is = |t: &daneel_i18n::T| Some(t.en.to_owned());
        let mut off = row("host-b", "claude", "idle", Some(ID), true);
        off.continues = false;
        assert_eq!(said(&off), is(&t::MOVING_IS_OFF));
        assert_eq!(
            said(&row("host-b", "opencode", "idle", Some(ID), true)),
            is(&t::OPENCODE_NEVER_COPIED)
        );
        assert_eq!(
            said(&row("host-b", "daneel", "idle", Some(ID), true)),
            is(&t::IS_A_VIEW_MOVE)
        );
        assert_eq!(
            said(&row("host-a", "claude", "idle", Some(ID), true)),
            is(&t::HERE_ALREADY)
        );
        assert_eq!(
            said(&row("host-c", "claude", "idle", Some(ID), true)),
            is(&t::OFF_MAYBE_OPEN)
        );
        let mut streamed = row("host-b", "claude", "idle", Some(ID), true);
        streamed.streamed(vec!["host-b".to_owned()]);
        assert_eq!(said(&streamed), is(&t::AGENT_SENT_CHANGE));
        // an older agent there (its hello had no end-agent): dim, and nothing is asked of it; a service that does not say leaves it to the agent
        let mut older = row("host-b", "claude", "idle", Some(ID), true);
        older.hosts[0].can_move = Some(false);
        assert_eq!(
            said(&older).as_deref(),
            Some("host-b's agent is older: update it there")
        );
        older.hosts[0].can_move = None;
        assert_eq!(said(&older), None);
        let mut unsynced = row("host-b", "claude", "idle", Some(ID), true);
        unsynced.unsynced(vec!["host-b".to_owned()]);
        assert_eq!(
            said(&unsynced).as_deref(),
            Some("hosts.host-b.sync is false: its sessions are not moved")
        );
        // this machine of sync = false: the move's tab here would not run its program
        let mut here_unsynced = row("host-b", "claude", "idle", Some(ID), true);
        here_unsynced.unsynced(vec!["host-a".to_owned()]);
        assert_eq!(
            said(&here_unsynced).as_deref(),
            Some("hosts.host-a.sync is false: its sessions are not moved")
        );
        // the coordinator's words: dim, with the key named
        assert_eq!(
            said(&row("host-b", "claude", "idle", Some(ID), false)).as_deref(),
            Some("hosts.host-b.sync_name is not set")
        );
        assert_eq!(
            said(&row("host-b", "claude", "idle", None, true)),
            is(&t::NO_SESSION_TO_MOVE)
        );
        // a shell with the id: its claude has ended there, which is Continue here's
        assert_eq!(
            said(&row("host-b", "sh", "done", Some(ID), true)),
            is(&t::ENDED_THERE)
        );
        // working or asking is not dim: the question offers the wait
        for state in ["idle", "done", "working", "blocked"] {
            assert_eq!(
                said(&row("host-b", "claude", state, Some(ID), true)),
                None,
                "{state}"
            );
        }
        // the row's words go to the panel's thread, the window name and the folder as they came
        let mut p = row("host-b", "claude", "working", Some(ID), true);
        let got = p.act(Do::Move);
        let Then::Move {
            host,
            server,
            pane,
            id,
            session,
            window,
            window_name,
            path,
            state,
            ..
        } = got
        else {
            panic!("{got:?}");
        };
        assert_eq!(
            (
                host.as_str(),
                server.as_str(),
                pane,
                id.as_str(),
                session.as_str(),
                window,
                window_name.as_str(),
                path.as_str()
            ),
            (
                "host-b",
                "11-22",
                9,
                ID,
                "main",
                3,
                "dbx",
                "/srv/example/proj"
            )
        );
        assert_eq!(state, Some(AgentState::Working));
        // the same id in another pane too: dim
        let mut twice = row("host-b", "claude", "idle", Some(ID), true);
        let mut more = twice.hosts[0].panes[0].clone();
        more.pane_id = 10;
        twice.hosts[0].panes.push(more);
        assert_eq!(said(&twice), is(&t::OPEN_TWICE));
    }

    #[test]
    fn continue_here_says_why_in_order() {
        const ID: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let row = |host: &str, command: &str, id: Option<&str>, continues: bool| {
            let pane = |n: i64| {
                let id = id.map_or("null".to_owned(), |i| format!("\"{i}\""));
                format!(
                    r#"{{"session":"s","window":1,"pane_id":{n},"window_name":"w","command":"{command}","state":"done","path":"/srv/example","title":"","claude_session":{id}}}"#
                )
            };
            let (current, health) = match host {
                "host-g" => (
                    true,
                    r#""ok":false,"error":{"code":"host_timeout","message":"no"},"age_ms":1,"asleep_since":3600"#,
                ),
                "host-c" => (
                    true,
                    r#""ok":false,"error":{"code":"host_timeout","message":"no"},"age_ms":90000000"#,
                ),
                // missed an answer: asked again
                "host-d" => (false, r#""age_ms":1"#),
                // failed, but recently: asked again, not off
                "host-f" => (
                    true,
                    r#""ok":false,"error":{"code":"host_timeout","message":"no"},"age_ms":1"#,
                ),
                // answers, but a person must fix its connection
                "host-e" => (
                    true,
                    r#""ok":false,"error":{"code":"host_key_unknown","message":"no"},"age_ms":1"#,
                ),
                _ => (true, r#""age_ms":1"#),
            };
            let answer = format!(
                r#"{{"hosts":[{{"host":"{host}","current":{current},{health},"server":{{"pid":1,"start_time":2}},"panes":[{}]}}]}}"#,
                pane(3)
            );
            let mut p = panel();
            p.continues = continues;
            p.news(
                from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer"),
                0,
            );
            p
        };
        let said = |p: &Panel| why(p, Do::Continue);
        let is = |t: &daneel_i18n::T| Some(t.en.to_owned());
        assert_eq!(
            said(&row("host-a", "opencode", None, false)),
            is(&t::CONTINUING_IS_OFF)
        );
        assert_eq!(
            said(&row("host-a", "opencode", None, true)),
            is(&t::OPENCODE_NEVER_COPIED)
        );
        assert_eq!(
            said(&row("host-a", "claude", None, true)),
            is(&t::HERE_ALREADY)
        );
        // this machine with sync = false: its own rows say the same, the item dimmed, not gone
        let mut own = row("host-a", "claude", None, true);
        own.unsynced(vec!["host-a".to_owned()]);
        assert_eq!(said(&own), is(&t::HERE_ALREADY));
        assert!(!own.hidden(Do::Continue, &own.hosts[0]));
        assert_eq!(
            said(&row("host-c", "claude", None, true)),
            is(&t::OFF_MAYBE_OPEN)
        );
        // a word of its own for each state: off is not said asleep
        assert!(said(&row("host-c", "claude", None, true)).is_some_and(|w| w.starts_with("off: ")));
        assert_eq!(
            said(&row("host-d", "claude", None, true)),
            is(&t::NOT_ANSWERING_NOW)
        );
        assert_eq!(
            said(&row("host-f", "claude", None, true)),
            is(&t::NOT_ANSWERING_NOW)
        );
        assert_eq!(
            said(&row("host-e", "claude", None, true)),
            is(&t::MUST_BE_FIXED)
        );
        assert_eq!(
            said(&row("host-g", "claude", None, true)),
            is(&t::ASLEEP_OR_OFF)
        );
        // the Host submenu: its title says it, and Retry now is offered
        let asleep = row("host-g", "claude", None, true);
        let title = asleep.sub_title(Sub::Host);
        assert!(title.contains("asleep or off since "), "{title}");
        assert!(
            asleep
                .sub_items(Sub::Host)
                .iter()
                .flatten()
                .any(|i| i.key == "C")
        );
        // a shell with an id on a host that does not answer: never offered
        assert_eq!(
            said(&row("host-c", "bash", Some(ID), true)),
            is(&t::OFF_MAYBE_OPEN)
        );
        assert_eq!(
            said(&row("host-b", "claude", None, true)),
            is(&t::OPEN_THERE)
        );
        assert_eq!(
            said(&row("host-b", "bwrap", Some(ID), true)),
            is(&t::OPEN_THERE)
        );
        assert_eq!(said(&row("host-b", "bash", None, true)), is(&t::NO_SESSION));
        let mut p = row("host-b", "bash", Some(ID), true);
        // the helper's first answer had another row selected
        p.cur.meant();
        assert!(p.selected().is_some());
        assert_eq!(said(&p), None);
        assert_eq!(
            p.key(Key::Char('c')),
            Then::Continue {
                host: "host-b".to_owned(),
                id: daneel_client::SessionId::parse(ID).expect("an id"),
                path: "/srv/example".to_owned(),
                group: None,
            }
        );
        // from the menu too, which closes
        p.key(Key::Char('.'));
        assert!(matches!(p.key(Key::Char('c')), Then::Continue { .. }));
        assert!(p.menu.is_none());
    }

    /// Fork here's reasons, the first that holds, each case also holding every later one it can; and where Continue here is refused, Fork
    /// here is not: this machine's own session, one open on another machine, a host that does not answer (a fork never takes the parent's
    /// lease). Negatives: the same rows with a session and sync on are offered, and `f` gives the fork with the row's words and group.
    #[test]
    fn fork_here_says_why_in_order_and_is_offered_where_continue_is_not() {
        const ID: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let row = |host: &str, command: &str, id: Option<&str>, continues: bool| {
            let id = id.map_or("null".to_owned(), |i| format!("\"{i}\""));
            let health = if host == "host-c" {
                r#""ok":false,"error":{"code":"host_timeout","message":"no"},"age_ms":90000000"#
            } else {
                r#""age_ms":1"#
            };
            let answer = format!(
                r#"{{"hosts":[{{"host":"{host}","current":true,{health},"server":{{"pid":1,"start_time":2}},"panes":[{{"session":"s","window":1,"pane_id":3,"window_name":"w","command":"{command}","state":"done","path":"/srv/example","title":"","claude_session":{id},"group":"infra"}}]}}]}}"#
            );
            let mut p = panel();
            p.continues = continues;
            p.news(
                from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer"),
                0,
            );
            p.cur.meant();
            p
        };
        let said = |p: &Panel| why(p, Do::Fork);
        let is = |t: &daneel_i18n::T| Some(t.en.to_owned());
        // sync none: feature_disabled, before anything else
        assert_eq!(
            said(&row("host-b", "opencode", Some(ID), false)),
            is(&t::FORKING_IS_OFF)
        );
        assert_eq!(
            said(&row("host-b", "opencode", Some(ID), true)),
            is(&t::OPENCODE_NEVER_COPIED)
        );
        // a view: Daneel's own pane
        assert_eq!(
            said(&row("host-a", "daneel", Some(ID), true)),
            is(&t::IS_A_VIEW)
        );
        let mut unsynced = row("host-b", "claude", Some(ID), true);
        unsynced.unsynced(vec!["host-b".to_owned()]);
        assert_eq!(
            said(&unsynced).as_deref(),
            Some("hosts.host-b.sync is false: its sessions are not moved")
        );
        // dim, not left out: only Continue here is
        assert!(!unsynced.hidden(Do::Fork, &unsynced.hosts[0]));
        // this machine of sync = false: the fork's program does not run here, its own session and another host's alike, named by it
        for host in ["host-a", "host-b"] {
            let mut p = row(host, "claude", Some(ID), true);
            p.unsynced(vec!["host-a".to_owned()]);
            assert_eq!(
                said(&p).as_deref(),
                Some("hosts.host-a.sync is false: its sessions are not moved"),
                "{host}"
            );
        }
        assert_eq!(
            said(&row("host-b", "bash", None, true)),
            is(&t::NO_SESSION_TO_FORK)
        );
        // where Continue here is refused, Fork here is offered
        for (host, command) in [
            ("host-a", "claude"),
            ("host-b", "claude"),
            ("host-c", "bash"),
        ] {
            let p = row(host, command, Some(ID), true);
            assert!(why(&p, Do::Continue).is_some(), "{host} {command}");
            assert_eq!(said(&p), None, "{host} {command}");
        }
        let mut p = row("host-b", "claude", Some(ID), true);
        assert_eq!(
            p.key(Key::Char('f')),
            Then::Fork {
                host: "host-b".to_owned(),
                id: daneel_client::SessionId::parse(ID).expect("an id"),
                path: "/srv/example".to_owned(),
                group: Some("infra".to_owned()),
            }
        );
        // from the menu too, which closes
        p.key(Key::Char('.'));
        assert!(matches!(p.key(Key::Char('f')), Then::Fork { .. }));
        assert!(p.menu.is_none());
        // a dim one does nothing but say why
        let mut off = row("host-b", "claude", Some(ID), false);
        assert_eq!(off.key(Key::Char('f')), Then::Stay);
        assert!(
            off.message
                .as_deref()
                .is_some_and(|m| m.contains(t::FORKING_IS_OFF.en)),
            "{:?}",
            off.message
        );
    }

    /// hosts.<name>.sync = false: nothing ever moves that host's sessions, so its rows' menu has no Continue here at all, not even dim (the
    /// one item board 29 lets go); its key says why, naming the setting, and ↑↓ never land where it was.
    #[test]
    fn a_host_that_moves_no_session_offers_no_continue() {
        const ID: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let answer = format!(
            r#"{{"hosts":[{{"host":"host-b","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{{"session":"s","window":1,"pane_id":3,"window_name":"w","command":"bash","state":"done","path":"/srv/example","title":"","claude_session":"{ID}"}}]}}]}}"#
        );
        let mut p = panel();
        p.news(
            from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer"),
            0,
        );
        p.cur.meant();
        assert_eq!(why(&p, Do::Continue), None, "offered while it syncs");
        p.key(Key::Char('.'));
        assert!(text(&mut p, 64, 24).contains("Continue here"));
        p.key(Key::Esc);
        p.unsynced(vec!["host-b".to_owned()]);
        let off = "hosts.host-b.sync is false: its sessions are not moved";
        assert_eq!(why(&p, Do::Continue).as_deref(), Some(off));
        assert_eq!(p.key(Key::Char('c')), Then::Stay);
        assert_eq!(
            p.message.as_deref(),
            Some(format!("Continue here: {off}").as_str())
        );
        p.key(Key::Char('.'));
        let t = text(&mut p, 64, 24);
        assert!(!t.contains("Continue here"), "{t}");
        assert!(t.contains("Rename…") && t.contains("Fork here "), "{t}");
        let at = ITEMS.iter().position(|i| *i == Some(Do::Continue));
        for _ in 0..ITEMS.len() {
            p.key(Key::Down);
            assert_ne!(p.menu.as_ref().map(|m| m.at), at);
        }
        // in the menu its key says the same and the menu stays
        assert_eq!(p.key(Key::Char('c')), Then::Stay);
        assert!(p.menu.is_some());
        // another host's rows keep it
        p.unsynced(vec!["host-c".to_owned()]);
        assert_eq!(why(&p, Do::Continue), None);
    }

    /// Send a file… (S, in the menu and on the list): its popup for the row's pane, titled by where it goes; this machine's too; dim for a
    /// host whose agent is sent along with every call, which has no put.
    #[test]
    fn s_sends_a_file_to_the_rows_pane() {
        let mut b = on("host-b", 5);
        let server = b.selected().and_then(|(h, _)| h.server).expect("a server");
        let want = Then::SendAt {
            host: "host-b".to_owned(),
            server,
            pane: 5,
            title: "send a file to host-b 4 mobile".to_owned(),
        };
        assert_eq!(b.key(Key::Char('S')), want);
        b.key(Key::Char('.'));
        assert_eq!(b.key(Key::Char('S')), want, "from the menu");
        let mut a = on("host-a", 1);
        assert!(
            matches!(a.key(Key::Char('S')), Then::SendAt { ref host, pane: 1, .. } if host == "host-a")
        );
        let mut s = on("host-b", 5);
        s.streamed(vec!["host-b".to_owned()]);
        assert_eq!(
            why(&s, Do::SendFile).as_deref(),
            Some(t::AGENT_SENT_SEND.get())
        );
        assert_eq!(s.key(Key::Char('S')), Then::Stay);
    }

    /// Every item's key on the list too; a dim one says why, for a while.
    #[test]
    fn the_keys_work_on_the_list() {
        let mut p = on("host-a", 1);
        assert_eq!(p.key(Key::Char('Y')), Then::Copy("host-a/1-2/1".to_owned()));
        assert_eq!(p.key(Key::Char('x')), Then::Stay);
        assert_eq!(p.message.as_deref(), Some("Mark seen: it is not done"));
        assert!(
            p.until
                .is_some_and(|u| u > Instant::now() + BRIEF - Duration::from_millis(500))
        );
        // gone after its time
        p.until = Some(Instant::now());
        text(&mut p, 80, 24);
        assert_eq!(p.message, None);
        let mut b = on("host-b", 5);
        let host_b = b.selected().and_then(|(h, _)| h.server).expect("a server");
        assert_eq!(
            b.key(Key::Char('X')),
            Then::CloseView {
                host: "host-b".to_owned(),
                server: host_b,
                pane: 5
            }
        );
        assert_eq!(
            b.key(Key::Enter),
            Then::Join {
                host: "host-b".to_owned(),
                server: host_b,
                pane: 5
            }
        );
        let mut c = on("host-c", 7);
        assert_eq!(c.key(Key::Enter), Then::Stay, "off: nothing to open");
        assert_eq!(c.message.as_deref(), Some("Open here: host-c is off"));
    }

    /// ↑↓ choose among what can be done, ⏎ does it, an item's key does that one, a dim one's says why and the menu stays, esc goes back.
    #[test]
    fn the_menu_by_keys() {
        let mut p = on("host-a", 1);
        p.key(Key::Char('.'));
        assert_eq!(p.menu.as_ref().map(|m| m.at), Some(0), "Open here first");
        p.key(Key::Down);
        // View only is none of this machine's pane: Peek is next
        assert_eq!(p.menu.as_ref().map(|m| ITEMS[m.at]), Some(Some(Do::Peek)));
        p.key(Key::Up);
        p.key(Key::Up);
        assert_eq!(
            p.menu.as_ref().map(|m| ITEMS[m.at]),
            Some(Some(Do::Host)),
            "round to the last that can be done"
        );
        p.key(Key::Char('x'));
        assert!(p.menu.is_some(), "a dim key keeps the menu");
        assert_eq!(p.message.as_deref(), Some("Mark seen: it is not done"));
        assert_eq!(p.key(Key::Esc), Then::Stay);
        assert!(p.menu.is_none(), "esc: back to the list, the panel stays");
        p.key(Key::Char('.'));
        let open = p.key(Key::Enter);
        assert_eq!(open, Then::Open { server: 1, pane: 1 });
        assert!(p.menu.is_none());
        p.key(Key::Char('.'));
        assert_eq!(
            p.key(Key::Char('z')),
            Then::Snooze {
                host: "host-a".to_owned(),
                server: p.selected().and_then(|(h, _)| h.server).expect("one"),
                pane: 1,
                on: true
            }
        );
        // the vim keys move in it too
        let mut v = on("host-a", 1);
        v.keys = Keymap::preset("vim").expect("there is one");
        v.key(Key::Char('.'));
        v.key(Key::Char('j'));
        assert_eq!(v.menu.as_ref().map(|m| ITEMS[m.at]), Some(Some(Do::Peek)));
    }

    /// The menu is of one pane: when the list no longer has it selected, the menu goes.
    #[test]
    fn the_menu_goes_with_its_pane() {
        let mut p = on("host-b", 5);
        p.key(Key::Char('.'));
        assert!(p.menu.is_some());
        let without = ANSWER.replace(r#"{"session":"s","window":4,"pane_id":5,"window_name":"mobile","command":"claude","state":"blocked","path":"/","title":"t","activity":5}"#, "");
        p.news(
            from_wire(&daneel_json::parse(&without).expect("JSON")).expect("an answer"),
            0,
        );
        assert!(p.menu.is_none());
        assert_eq!(p.message.as_deref(), Some("that pane is gone"));
    }

    /// r: the tab's name in the footer; ⏎ renames, esc does not.
    #[test]
    fn rename_in_the_footer() {
        let mut p = on("host-a", 2);
        p.key(Key::Char('r'));
        assert!(
            text(&mut p, 80, 24)
                .lines()
                .last()
                .is_some_and(|l| l.contains("rename") && l.contains("2 web"))
        );
        for c in "docs".chars() {
            assert_eq!(
                p.key(Key::Char(c)),
                Then::Stay,
                "typed, not a key of the list"
            );
        }
        assert_eq!(
            p.key(Key::Enter),
            Then::Rename {
                server: 1,
                pane: 2,
                name: "docs".to_owned()
            }
        );
        p.key(Key::Char('r'));
        assert_eq!(p.key(Key::Esc), Then::Stay);
        assert!(p.renaming.is_none());
    }

    /// Board 29: a right click on a row opens its menu; a left click on an item does it, on a dim one says why; outside, the menu goes;
    /// the wheel moves along the list.
    #[test]
    fn by_mouse() {
        use daneel_term::Mouse;
        let click = |button, x: usize, y: usize| Mouse {
            button,
            x: u16::try_from(x).expect("small"),
            y: u16::try_from(y).expect("small"),
            press: true,
        };
        let mut p = panel();
        let t = text(&mut p, 100, 40);
        let row_of = |t: &str, s: &str| {
            t.lines()
                .position(|l| l.contains(s))
                .unwrap_or_else(|| panic!("{s}:\n{t}"))
        };
        let mobile = row_of(&t, "mobile");
        assert_eq!(p.mouse(click(2, 10, mobile)), Then::Stay);
        assert!(
            p.selected()
                .is_some_and(|(h, r)| h.name == "host-b" && r.pane_id == 5)
        );
        let t = text(&mut p, 100, 40);
        assert!(t.contains("host-b 4 mobile · asks"), "{t}");
        // a left click on a dim item says why, the menu stays; on Copy target id, it copies
        let seen = row_of(&t, "Mark seen");
        assert_eq!(p.mouse(click(0, 10, seen)), Then::Stay);
        assert!(p.menu.is_some());
        assert_eq!(p.message.as_deref(), Some("Mark seen: it is not done"));
        let t = text(&mut p, 100, 40);
        let copy = row_of(&t, "Copy target id");
        assert_eq!(
            p.mouse(click(0, 10, copy)),
            Then::Copy("host-b/3-4/5".to_owned())
        );
        assert!(p.menu.is_none());
        // outside the box the menu goes, and a left click selects the row under it
        p.key(Key::Char('.'));
        let t = text(&mut p, 100, 40);
        let api = row_of(&t, "api");
        p.mouse(click(0, 99, api));
        assert!(p.menu.is_none());
        let t = text(&mut p, 100, 40);
        assert!(p.selected().is_some_and(|(_, r)| r.pane_id == 1), "{t}");
        // the wheel: down, up
        p.mouse(click(65, 0, 0));
        assert!(p.selected().is_some_and(|(_, r)| r.pane_id != 1));
        p.mouse(click(64, 0, 0));
        assert!(p.selected().is_some_and(|(_, r)| r.pane_id == 1));
        // a release, or a click on no row, does nothing
        let before = p.cur.at();
        p.mouse(Mouse {
            press: false,
            ..click(2, 10, mobile)
        });
        p.mouse(click(2, 10, 0));
        assert_eq!((p.cur.at(), p.menu.is_none()), (before, true));
    }

    /// Audit D4b: a paste while renaming is the name's, and under the menu nothing; the wheel under the menu moves its choice, not the
    /// list; a click on the box that is on no item hits nothing under it.
    #[test]
    fn nothing_goes_under_the_menu() {
        use daneel_term::Mouse;
        let mut p = on("host-a", 2);
        p.key(Key::Char('r'));
        p.paste("docs");
        assert_eq!(p.filter, "");
        assert_eq!(
            p.key(Key::Enter),
            Then::Rename {
                server: 1,
                pane: 2,
                name: "docs".to_owned()
            }
        );
        p.key(Key::Char('.'));
        p.paste("web");
        assert_eq!(
            (p.filter.as_str(), p.typing, p.menu.is_some()),
            ("", false, true)
        );
        let at = p.menu.as_ref().map(|m| m.at);
        let wheel = |b| Mouse {
            button: b,
            x: 0,
            y: 0,
            press: true,
        };
        p.mouse(wheel(65));
        assert!(
            p.selected().is_some_and(|(_, r)| r.pane_id == 2),
            "the list stays"
        );
        assert_ne!(p.menu.as_ref().map(|m| m.at), at, "the choice moves");
        p.mouse(wheel(64));
        assert_eq!(p.menu.as_ref().map(|m| m.at), at);
        // on its border and its lines: nothing; a long list under it
        let t = text(&mut p, 100, 40);
        let (top, bottom, left, right) = p.menu_box.expect("drawn");
        let line = t
            .lines()
            .position(|l| l.contains('├'))
            .expect("a line between groups");
        for (x, y) in [
            (left, top),
            (right, bottom),
            (left + 3, line),
            (right, line),
        ] {
            assert_eq!(
                p.mouse(Mouse {
                    button: 0,
                    x: x as u16,
                    y: y as u16,
                    press: true
                }),
                Then::Stay
            );
            assert!(
                p.menu.is_some() && p.selected().is_some_and(|(_, r)| r.pane_id == 2),
                "{x},{y}"
            );
        }
    }

    /// Close view is dim where the panel has looked and no tab here shows the pane; a key past the list's edge brings the selected row back,
    /// and with nothing selected a key says so.
    #[test]
    fn never_silent() {
        let mut b = on("host-b", 5);
        b.views = Some(vec![("host-b/3-4/9".to_owned(), true)]);
        assert_eq!(why(&b, Do::CloseView).as_deref(), Some("not open here"));
        assert_eq!(why(&b, Do::View), None);
        b.views = Some(vec![("host-b/3-4/5".to_owned(), false)]);
        assert_eq!(why(&b, Do::CloseView), None);
        assert_eq!(why(&b, Do::View), None, "a view only: v goes to it");
        // F3: the first view of it is one to type into: View only says what v would have said, before the key
        b.views = Some(vec![
            ("host-b/3-4/5".to_owned(), true),
            ("host-b/3-4/5".to_owned(), false),
        ]);
        assert_eq!(why(&b, Do::CloseView), None);
        assert_eq!(
            why(&b, Do::View).as_deref(),
            Some("a view to type into is open for it: Enter goes to it")
        );
        let mut p = on("host-a", 1);
        p.beyond = true;
        assert_eq!(p.key(Key::Char('Y')), Then::Stay);
        assert!(!p.beyond, "brought back");
        let mut none = panel();
        none.key(Key::Char('/'));
        for c in "nothing like it".chars() {
            none.key(Key::Char(c));
        }
        none.key(Key::Enter);
        none.key(Key::Char('Y'));
        assert_eq!(none.message.as_deref(), Some("nothing is selected"));
    }

    /// Board 30: a ▸ item's submenu takes the box's place; its own keys, ⏎ and ↑↓; esc goes back to the menu, q closes both. `e` and `@`
    /// on the list open the menu on them.
    #[test]
    fn the_submenus() {
        let mut b = on("host-b", 5);
        let server = b.selected().and_then(|(h, _)| h.server).expect("a server");
        assert_eq!(b.key(Key::Char('e')), Then::Stay);
        assert_eq!(
            b.menu.as_ref().and_then(|m| m.sub),
            Some((Sub::Export, "1"))
        );
        let t = text(&mut b, 100, 40);
        assert!(
            t.contains("export host-b · mobile as")
                && t.contains("Rebuilt screen")
                && !t.contains("Mark seen"),
            "{t}"
        );
        assert_eq!(b.key(Key::Char('v')), Then::Stay);
        assert_eq!(
            b.message.as_deref(),
            Some("View it in a tab: not built yet")
        );
        // panel item 9: 2 saves the Markdown transcript, y copies it
        assert_eq!(
            b.key(Key::Char('2')),
            Then::Export {
                host: "host-b".to_owned(),
                server,
                pane: 5,
                format: "md"
            }
        );
        assert!(b.menu.is_none());
        b.key(Key::Char('e'));
        assert_eq!(
            b.key(Key::Char('y')),
            Then::CopyMarkdown {
                host: "host-b".to_owned(),
                server,
                pane: 5
            }
        );
        assert!(b.menu.is_none());
        b.key(Key::Char('e'));
        assert_eq!(
            b.key(Key::Char('3')),
            Then::Export {
                host: "host-b".to_owned(),
                server,
                pane: 5,
                format: "ansi"
            }
        );
        assert!(b.menu.is_none());
        // esc: back one level, then out
        b.key(Key::Char('.'));
        b.key(Key::Char('e'));
        assert!(b.menu.as_ref().is_some_and(|m| m.sub.is_some()));
        b.key(Key::Esc);
        assert!(
            b.menu
                .as_ref()
                .is_some_and(|m| m.sub.is_none() && ITEMS[m.at] == Some(Do::Export)),
            "back on Export as ▸"
        );
        b.key(Key::Esc);
        assert!(b.menu.is_none());
        b.key(Key::Char('e'));
        b.key(Key::Char('q'));
        assert!(b.menu.is_none(), "q closes both");
        // the host menu, by the host's state: online, so no Connect now; ⏎ is its panel
        b.key(Key::Char('@'));
        let t = text(&mut b, 100, 40);
        assert!(
            t.contains("host-b — online")
                && t.contains("Doctor")
                && !t.contains("Retry now")
                && t.contains("Hide from bar"),
            "{t}"
        );
        assert_eq!(b.key(Key::Enter), Then::Stay);
        assert_eq!(b.only_host.as_deref(), Some("host-b"));
        let mut c = on("host-c", 7);
        c.key(Key::Char('@'));
        assert_eq!(c.key(Key::Char('C')), Then::Connect("host-c".to_owned()));
        c.key(Key::Char('@'));
        assert_eq!(c.key(Key::Char('D')), Then::Doctor);
        // board 46 from the host menu: n where the host is online; dim (nothing) where it is not
        let mut b = on("host-b", 5);
        b.key(Key::Char('@'));
        assert_eq!(b.key(Key::Char('n')), Then::New("host-b".to_owned()));
        c.key(Key::Char('@'));
        assert_eq!(c.key(Key::Char('n')), Then::Stay);
        // this machine: no Connect now, no Hide from bar
        let mut a = on("host-a", 1);
        a.key(Key::Char('@'));
        let t = text(&mut a, 100, 40);
        assert!(
            t.contains("host-a — here") && !t.contains("Hide from bar") && !t.contains("Retry now"),
            "{t}"
        );
        // a click on an item of the submenu does it
        let mut b = on("host-b", 5);
        b.key(Key::Char('e'));
        let t = text(&mut b, 100, 40);
        let y = t
            .lines()
            .position(|l| l.contains("Plain text"))
            .expect("the item");
        let then = b.mouse(daneel_term::Mouse {
            button: 0,
            x: 10,
            y: u16::try_from(y).expect("small"),
            press: true,
        });
        assert_eq!(
            then,
            Then::Export {
                host: "host-b".to_owned(),
                server,
                pane: 5,
                format: "txt"
            }
        );
    }

    /// The host menu's "Settings for HOST…" (the chip menu's `,`) and, where a person must fix the host, "What to do…" (`w`): enabled, each
    /// its own `Then`, and "What to do…" only under the chip menu's condition.
    #[test]
    fn the_host_menu_has_settings_and_what_to_do() {
        let item = |p: &Panel, label: &str| {
            p.sub_items(Sub::Host)
                .iter()
                .flatten()
                .find(|i| i.label.starts_with(label))
                .map(|i| (i.key, i.why.as_ref().map(|w| w.to_string())))
        };
        for (host, pane) in [("host-a", 1), ("host-b", 5), ("host-c", 7)] {
            let p = on(host, pane);
            assert_eq!(
                item(&p, "Settings for"),
                Some((",", None)),
                "{host}: settings is there, and enabled"
            );
            assert_eq!(item(&p, "What to do"), None, "{host}: nobody must fix it");
        }
        let mut b = on("host-b", 5);
        b.key(Key::Char('@'));
        assert_eq!(b.key(Key::Char(',')), Then::Settings);
        assert!(b.menu.is_none(), "the panel goes, the popup comes");
        // a host that a person must fix
        let auth = ANSWER.replace(
            r#"{"host":"host-b","current":true,"age_ms":1,"#,
            r#"{"host":"host-b","error":{"code":"host_auth","message":"refused"},"current":true,"age_ms":1,"#,
        );
        assert_ne!(auth, ANSWER);
        let mut b = on("host-b", 5);
        b.news(
            from_wire(&daneel_json::parse(&auth).expect("JSON")).expect("an answer"),
            0,
        );
        assert_eq!(item(&b, "What to do"), Some(("w", None)));
        b.key(Key::Char('@'));
        let t = text(&mut b, 100, 40);
        assert!(
            t.contains("host-b — a person must fix it") && t.contains("What to do…"),
            "{t}"
        );
        assert_eq!(b.key(Key::Char('w')), Then::Fix("host-b".to_owned()));
        b.key(Key::Char('@'));
        assert_eq!(b.key(Key::Char(',')), Then::Settings);
    }

    /// Audit D4c: the submenu's choice is its item, not its place, when news changes the list; a click is read only against the level that
    /// was drawn; the "saved to" line is no item; `.` closes both levels; Export is dim where its host does not answer; the host menu's
    /// labels are the chip menu's.
    #[test]
    fn the_submenus_hold() {
        use daneel_term::Mouse;
        let mut b = on("host-b", 5);
        b.key(Key::Char('@'));
        let t = text(&mut b, 100, 40);
        assert!(
            t.contains("New session on host-b…") && t.contains("Settings for host-b…"),
            "{t}"
        );
        // online: ⏎, New session and Doctor are what can be chosen (the rest are dim)
        b.key(Key::Down);
        assert_eq!(
            b.menu.as_ref().and_then(|m| m.sub),
            Some((Sub::Host, "n")),
            "New session"
        );
        b.key(Key::Down);
        assert_eq!(
            b.menu.as_ref().and_then(|m| m.sub),
            Some((Sub::Host, "D")),
            "Doctor"
        );
        // host-b no longer answers: Connect now comes before Doctor; ⏎ is still Doctor
        let down = ANSWER.replace(
            r#"{"host":"host-b","current":true,"age_ms":1,"#,
            r#"{"host":"host-b","ok":false,"error":{"code":"host_timeout","message":"no"},"current":true,"age_ms":1,"#,
        );
        assert_ne!(down, ANSWER);
        b.news(
            from_wire(&daneel_json::parse(&down).expect("JSON")).expect("an answer"),
            0,
        );
        assert!(text(&mut b, 100, 40).contains("Retry now"));
        assert_eq!(b.key(Key::Enter), Then::Doctor);
        // a click drawn for the submenu is not read against the menu: esc, then a click, before anything is drawn
        let mut b = on("host-b", 5);
        b.key(Key::Char('e'));
        let t = text(&mut b, 100, 40);
        // index 0: Plain text here, Open here in the menu (which would open host-b's pane)
        let y = t
            .lines()
            .position(|l| l.contains("Plain text"))
            .expect("the item");
        b.key(Key::Esc);
        let click = |y: usize| Mouse {
            button: 0,
            x: 10,
            y: u16::try_from(y).expect("small"),
            press: true,
        };
        assert_eq!(b.mouse(click(y)), Then::Stay);
        assert!(
            b.menu.as_ref().is_some_and(|m| m.sub.is_none()),
            "nothing done, the menu still open"
        );
        // the "saved to" line: a click on it is one on the box
        let mut b = on("host-b", 5);
        b.export_dir = "~/exports".to_owned();
        b.key(Key::Char('e'));
        let t = text(&mut b, 100, 40);
        let y = t
            .lines()
            .position(|l| l.contains("saved to ~/exports"))
            .expect("the line");
        assert_eq!(b.mouse(click(y)), Then::Stay);
        assert!(b.menu.as_ref().is_some_and(|m| m.sub.is_some()));
        // `.` closes both
        b.key(Key::Char('.'));
        assert!(b.menu.is_none());
        // Export dim where the host does not answer
        let c = on("host-c", 7);
        assert_eq!(why(&c, Do::Export).as_deref(), Some("host-c is off"));
    }

    /// A greyed item says why at every width, and a long path in the box keeps its file name (45 columns measured: the reason fell outside
    /// the box, and the path lost its end).
    #[test]
    fn a_greyed_item_says_why_at_45_columns() {
        for w in [45, 64] {
            for (sub, key, dir) in [
                (Sub::Export, 'e', "/tmp/lab-1234/exports/Downloads/pane"),
                (Sub::Host, '@', ""),
            ] {
                let mut b = on("host-b", 5);
                b.export_dir = dir.to_owned();
                b.key(Key::Char(key));
                let t = text(&mut b, w, 20);
                assert_eq!(
                    b.menu.as_ref().and_then(|m| m.sub).map(|s| s.0),
                    Some(sub),
                    "{t}"
                );
                let mut greyed = 0;
                for l in t.lines().filter(|l| l.contains("View it in a tab")) {
                    assert!(l.contains("not built yet"), "{w}: {l}\n{t}");
                    greyed += 1;
                }
                // Host ▸ of an online host greys nothing since its Settings works (host-parity); Export ▸ only View it in a tab (panel item 9)
                assert_eq!(greyed, if dir.is_empty() { 0 } else { 1 }, "{w}\n{t}");
                assert_eq!(t.matches("not built yet").count(), greyed, "{w}\n{t}");
                if !dir.is_empty() {
                    let l = t.lines().find(|l| l.contains("saved to")).expect("saved");
                    assert!(l.contains("/pane"), "{w}: {l}");
                }
            }
        }
    }

    fn at(l: &str, what: &str) -> usize {
        let b = l.find(what).unwrap_or_else(|| panic!("{what} in {l}"));
        l[..b].chars().count()
    }

    /// The box keeps its size where everything fits, and the trigger is exact: the rule starts at 50 columns for Export (1+3+1+28
    /// label, 2+13 reason, 1+2 borders = 51 fits).
    #[test]
    fn the_box_changes_only_where_it_does_not_fit() {
        let export = |w: usize| {
            let mut b = on("host-b", 5);
            b.key(Key::Char('e'));
            let t = text(&mut b, w, 20);
            t.lines()
                .find(|l| l.contains("View it in a tab"))
                .expect("row")
                .to_owned()
        };
        // fits at 51: reasons aligned after the widest label (28), the box is as wide as its content
        let l = export(51);
        assert_eq!(at(&l, "not built yet"), 36, "{l}");
        assert!(l.contains("View it in a tab "), "{l}");
        // one column less: the label with a reason gives way to its own 16, the reason moves left
        let l = export(50);
        assert_eq!(at(&l, "not built yet"), 26, "{l}");
        assert!(l.contains("View it in a tab "), "{l}");
        let l = export(64);
        assert_eq!(at(&l, "not built yet"), 38, "{l}");
        // the main menu at every width, an answering host: no reason is wider than Wake's, so the box is that line's at every width
        for w in [40, 45, 64, 80] {
            let mut b = on("host-b", 5);
            b.key(Key::Char('.'));
            let t = text(&mut b, w, 20);
            for line in [
                "╭─ host-b 4 mobile · asks ─────────────╮",
                "│ r   Rename…                          │",
                "│ w   Wake host-b     host-b is online │",
            ] {
                assert!(t.contains(line), "{w}: {line}\n{t}");
            }
        }
        // a streamed host: Rename's reason is the widest line, whole where the panel has room and cut where it has not
        for (w, rename) in [
            (40, "│ r   Rename…         its agent is sen…│"),
            (45, "│ r   Rename…         its agent is sent alo…│"),
        ] {
            let mut b = on("host-b", 5);
            b.streamed(vec!["host-b".to_owned()]);
            b.key(Key::Char('.'));
            let t = text(&mut b, w, 20);
            assert!(t.contains(rename), "{w}:\n{t}");
        }
    }

    /// The path that says where exports go shows whole where the panel has room (it did at 64 and 80 columns before the rule), and keeps
    /// its file name where it does not.
    #[test]
    fn the_saved_to_line_is_whole_where_the_panel_has_room() {
        let dir = "/tmp/lab-1234/exports/Downloads/pane";
        for (w, whole) in [(80, true), (64, true), (45, false)] {
            let mut b = on("host-b", 5);
            b.export_dir = dir.to_owned();
            b.key(Key::Char('e'));
            let t = text(&mut b, w, 20);
            let l = t.lines().find(|l| l.contains("saved to")).expect("line");
            assert_eq!(l.contains(dir), whole, "{w}: {l}");
            assert!(l.contains("/pane"), "{w}: {l}");
            // the reasons are there at every width
            assert_eq!(t.matches("not built yet").count(), 1, "{w}:\n{t}");
        }
    }

    /// Where the rule is on and the path line is the widest row, the box is as wide as that line needs (a 32-column directory at 50).
    #[test]
    fn the_box_has_room_for_the_widest_line_that_has_no_reason() {
        let dir = format!("/tmp/{}/x", "d".repeat(25));
        assert_eq!(dir.len(), 32);
        let mut b = on("host-b", 5);
        b.export_dir = dir.clone();
        b.key(Key::Char('e'));
        let t = text(&mut b, 50, 20);
        let l = t.lines().find(|l| l.contains("saved to")).expect("line");
        assert!(l.contains(&dir), "{l}");
        assert_eq!(t.matches("not built yet").count(), 1, "{t}");
    }

    /// The line after an export keeps the file name at 45 columns, and the rest of it.
    #[test]
    fn the_status_line_after_an_export_keeps_the_file_name() {
        let mut b = on("host-b", 5);
        b.say("saved to /tmp/lab-1234/exports/Downloads/pane-name.txt (12 lines)");
        for w in [45, 64, 100] {
            let t = text(&mut b, w, 20);
            let l = t.lines().find(|l| l.contains("saved to")).expect("line");
            assert!(l.contains("pane-name.txt (12 lines)"), "{w}: {l}");
            assert_eq!(
                w >= 100,
                l.contains("/tmp/lab-1234/exports/Downloads/"),
                "{w}: {l}"
            );
        }
    }

    /// The detail line of the selected row keeps the end of a long path.
    #[test]
    fn the_detail_line_keeps_the_end_of_a_path() {
        let answer = ANSWER.replace(
            r#""pane_id":5,"window_name":"mobile","command":"claude","state":"blocked","path":"/""#,
            r#""pane_id":5,"window_name":"mobile","command":"claude","state":"blocked","path":"/srv/example/projects/alpha/beta/gamma/checkout-name""#,
        );
        let mut p = panel();
        p.news(
            from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer"),
            0,
        );
        while !p
            .selected()
            .is_some_and(|(h, r)| h.name == "host-b" && r.pane_id == 5)
        {
            p.key(Key::Down);
        }
        for w in [64, 100] {
            let t = text(&mut p, w, 20);
            let l = t
                .lines()
                .find(|l| l.contains("checkout-name"))
                .unwrap_or_else(|| panic!("{w}:\n{t}"));
            assert_eq!(l.contains('…'), w == 64, "{w}: {l}");
            assert!(
                w == 100 || l.trim_end().ends_with("/checkout-name"),
                "{w}: {l}"
            );
        }
    }

    /// The export box row by row where the rule works (the labels that have a reason give way, never the reason, and the box is as wide as
    /// its widest row): the columns of the labels, of the reasons and of the borders, from 30 columns to where it all fits.
    #[test]
    fn the_export_box_at_every_narrow_width() {
        for (w, border, row) in [
            (
                30,
                "╭─ export host-b · mobile a…─╮",
                "│ v   View i…  not built yet │",
            ),
            (
                36,
                "╭─ export host-b · mobile as ──────╮",
                "│ v   View it in a…  not built yet │",
            ),
            (
                40,
                "╭─ export host-b · mobile as ─────────╮",
                "│ v   View it in a tab  not built yet │",
            ),
            (
                44,
                "╭─ export host-b · mobile as ─────────╮",
                "│ v   View it in a tab  not built yet │",
            ),
            (
                51,
                "╭─ export host-b · mobile as ─────────────────────╮",
                "│ v   View it in a tab              not built yet │",
            ),
            (
                52,
                "╭─ export host-b · mobile as ─────────────────────╮",
                "│ v   View it in a tab              not built yet │",
            ),
        ] {
            let mut b = on("host-b", 5);
            b.export_dir = "~/e".to_owned();
            b.key(Key::Char('e'));
            let t = text(&mut b, w, 20);
            assert!(t.contains(border) && t.contains(row), "{w}:\n{t}");
        }
    }

    fn path_of(n: usize) -> String {
        let name = "checkout-name";
        format!("/srv/{}/{name}", "d".repeat(n - 6 - name.len()))
    }

    /// The edges, to the column: the detail line leaves one column after its path, the status line fits its whole text.
    #[test]
    fn a_path_is_cut_exactly_where_the_line_ends() {
        for (len, cut) in [(47, false), (48, true)] {
            let long = path_of(len);
            let answer = ANSWER.replace(
                r#""pane_id":5,"window_name":"mobile","command":"claude","state":"blocked","path":"/""#,
                &format!(r#""pane_id":5,"window_name":"mobile","command":"claude","state":"blocked","path":"{long}""#),
            );
            let mut p = panel();
            p.news(
                from_wire(&daneel_json::parse(&answer).expect("JSON")).expect("an answer"),
                0,
            );
            while !p
                .selected()
                .is_some_and(|(h, r)| h.name == "host-b" && r.pane_id == 5)
            {
                p.key(Key::Down);
            }
            let t = text(&mut p, 64, 20);
            let l = t
                .lines()
                .find(|l| l.contains("checkout-name"))
                .unwrap_or_else(|| panic!("{t}"));
            assert_eq!(l.contains(&long), !cut, "{len}: {l}");
            assert_eq!(l.contains('…'), cut, "{len}: {l}");
        }
        for (len, cut) in [(43, false), (44, true)] {
            let long = path_of(len);
            let mut b = on("host-b", 5);
            b.say(format!("saved to {long} (12 lines)"));
            let t = text(&mut b, 64, 20);
            let l = t.lines().find(|l| l.contains("saved to")).expect("line");
            assert_eq!(l.contains(&long), !cut, "{len}: {l}");
            assert!(l.contains("checkout-name (12 lines)"), "{len}: {l}");
        }
        // a summary longer than the room: the file name stays, what is said of it is cut at the end (a redacted export's "at best" took the
        // whole path away, "saved to  (9003 lines, …")
        let mut b = on("host-b", 5);
        b.say(format!(
            "saved to {} (9003 lines, 2 redacted: api_key, redacted at best: read it before you share it)",
            path_of(40)
        ));
        let t = text(&mut b, 64, 20);
        let l = t.lines().find(|l| l.contains("saved to")).expect("line");
        assert!(l.contains("checkout-name (9003"), "{l}");
        assert!(l.trim_end().ends_with('…'), "{l}");
    }

    /// Too low for all of it: the lines between groups go first, then it shows the items around the chosen one; never past the panel.
    #[test]
    fn a_low_panel_still_has_the_chosen_item() {
        // 60 columns: a queue row is one line there. 50: it is two (board 48), so the selected row is a row taller and the box below it
        // needs one more row of height: the group separators from 27 rows, the detail line from 26. The box under the row and its detail
        // line (hand check D4: it covered it) is the title and rule (the search row only while a filter is set, board 48), NEED YOU, the row, its detail, the box, the footer.
        for (w, sep, detail) in [(60, 26, 24), (50, 26, usize::MAX)] {
            for h in [3, 6, 12, 17, 19, 24, 25, 26, 27, 40] {
                let mut p = on("host-a", 1);
                p.key(Key::Char('.'));
                // Peek, Send a file…, Rename, then Snooze (Mark seen is dim)
                for _ in 0..4 {
                    p.key(Key::Down);
                }
                let t = text(&mut p, w, h);
                assert_eq!(t.lines().count(), h);
                if h >= 4 {
                    assert!(t.contains("Snooze"), "{w}x{h}:\n{t}");
                }
                assert_eq!(t.contains('├'), h >= sep, "{w}x{h}:\n{t}");
                if h >= detail {
                    assert!(
                        t.contains("last output now"),
                        "the detail line stays: {w}x{h}:\n{t}"
                    );
                }
            }
        }
    }

    /// hosts.<n>.alias (D4e): what the panel shows for a host; the name stays what is done with. r in its host submenu asks tmux's prompt.
    #[test]
    fn a_host_shown_by_its_alias() {
        let mut p = panel();
        p.labels = vec![("host-a".to_owned(), "lap top".to_owned())];
        // the ask of host-a, this machine, is first
        let (h, pane) = p
            .selected()
            .map(|(h, r)| (h.name.clone(), r.pane_id))
            .expect("selected");
        assert_eq!((h.as_str(), pane), ("host-a", 1));
        assert_eq!(p.sub_title(Sub::Host).trim(), "lap top — here");
        let (_, row) = p.selected().expect("selected");
        assert_eq!(
            label(Do::Host, row, 15, p.label("host-a")),
            "Host lap top ▸"
        );
        p.key(Key::Char('@'));
        assert_eq!(p.key(Key::Char('r')), Then::Alias("host-a".to_owned()));
    }

    /// Board 27's Hide from bar (D4e): H in a host's submenu hides it from this client's bar, or shows it where it is hidden ("H there
    /// reads Show in bar"); the panel still lists it, dimmed and marked hidden. This machine has none.
    #[test]
    fn hide_from_bar_in_the_panel() {
        let mut b = on("host-b", 5);
        b.key(Key::Char('@'));
        assert_eq!(b.key(Key::Char('H')), Then::Hide("host-b".to_owned(), true));
        assert!(b.menu.is_none());
        b.hidden = vec!["host-b".to_owned()];
        let t = text(&mut b, 100, 40);
        let line = t
            .lines()
            .find(|l| l.starts_with(" host-b"))
            .unwrap_or_default();
        assert!(line.contains("host-b hidden ·"), "{t}");
        b.key(Key::Char('@'));
        let t = text(&mut b, 100, 40);
        assert!(
            t.contains("Show in bar") && !t.contains("Hide from bar"),
            "{t}"
        );
        assert_eq!(
            b.key(Key::Char('H')),
            Then::Hide("host-b".to_owned(), false)
        );
        let mut a = panel();
        a.key(Key::Char('@'));
        let t = text(&mut a, 100, 40);
        assert!(
            !t.contains("Hide from bar") && !t.contains("Show in bar"),
            "here: {t}"
        );
    }

    /// Hand check D4: a host's line counts what is snoozed of it, ◷N.
    #[test]
    fn a_host_line_counts_the_snoozed() {
        let mut p = panel();
        for h in &mut p.hosts {
            for r in &mut h.panes {
                if h.name == "host-b" {
                    r.snoozed = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs() as i64)
                        + 900;
                }
            }
        }
        p.arrange();
        let t = text(&mut p, 100, 40);
        let line = t
            .lines()
            .find(|l| l.starts_with(" host-b"))
            .unwrap_or_default()
            .to_owned();
        assert!(line.contains("◷1"), "{t}");
    }

    /// Audit of R6: news takes the chosen item out of the submenu: ⏎ says so, and does not do the first one.
    #[test]
    fn a_submenus_item_that_is_gone() {
        let mut p = on("host-c", 7);
        p.act(Do::Host);
        p.key(Key::Down);
        let chosen = |p: &Panel| p.menu.as_ref().and_then(|m| m.sub).map(|s| s.1);
        assert_eq!(chosen(&p), Some("C"));
        let back = ANSWER.replacen(
            r#""ok":false,"error":{"code":"host_timeout","message":"no"},"current":true,"age_ms":90000000"#,
            r#""current":true,"age_ms":1"#,
            1,
        );
        assert_ne!(back, ANSWER);
        p.news(
            from_wire(&daneel_json::parse(&back).expect("JSON")).expect("an answer"),
            0,
        );
        assert!(matches!(p.key(Key::Enter), Then::Stay));
        assert_eq!(p.message.as_deref(), Some(crate::model::SLID));
        assert!(p.menu.is_some() && p.only_host.is_none());
        assert_ne!(chosen(&p), Some("C"));
        p.key(Key::Enter);
        assert_eq!(
            p.only_host.as_deref(),
            Some("host-c"),
            "the second one is meant"
        );
    }
}
