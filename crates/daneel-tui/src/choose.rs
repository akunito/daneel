//! The panel's selection: rows chosen with `a`, `A` and C-a (keymap `choose*`), counted in the title, and its menu (`.` while any is chosen),
//! whose items are the door's (daneel-client bar_menu/door.rs) over this machine's chosen tabs: Mark seen, Snooze, Export as ▸, Close… and
//! Restart… (asked as the door asks, on this client once the panel has gone), Put in group… and Take out. The door acts on this machine's
//! tabs: another machine's chosen rows stay chosen, and the menu says that only Put in group… and Take out reach them, there through
//! far_group over the person's own login (plans' B4, L4: daneel-client bar_menu/far.rs, the bar's same function). Esc ends the selection
//! before it closes the panel.

use crate::model::{Line, Named, Panel, Tabs, Then};
use daneel_client::bar_menu::door::Act;
use daneel_client::export::Format;
use daneel_client::panel::{HostPanes, PaneRow, rank};
use daneel_core::keymap::Do;
use daneel_core::state::AgentState;
use daneel_i18n::rowmenu as t;
use daneel_term::Key;
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    Seen,
    Snooze,
    Export,
    Close,
    Restart,
    Group,
    TakeOut,
    End,
}

/// In the menu's order; `None` is a line between groups. As many rows as before Take out came (one line fewer): in the panel's golden
/// groups-selection-100x30 a taller box moved up a row and its side showed the remote preview's "not shown: …", whose words differ between
/// machines (measured: "…known_hosts" here, "…name resolution" in the sandbox).
pub(crate) const ITEMS: [Option<Item>; 9] = [
    Some(Item::Seen),
    Some(Item::Snooze),
    Some(Item::Export),
    None,
    Some(Item::Close),
    Some(Item::Restart),
    Some(Item::Group),
    Some(Item::TakeOut),
    Some(Item::End),
];

/// Export as ▸'s formats, by their keys (the bar's Export as ▸ has the same three).
pub(crate) const FORMATS: [(&str, Format); 3] =
    [("t", Format::Txt), ("a", Format::Ansi), ("m", Format::Md)];

/// The selection's menu: its chosen item, and Export as ▸'s submenu with its chosen format when it is open.
pub(crate) struct Menu {
    pub(crate) at: usize,
    pub(crate) export: Option<usize>,
}

/// An item's key in the menu (the letter table's: x seen, z snooze, e export, X close, R restart, as on the list and the tab menu; g group,
/// free here, the menu holds the keys while it is open).
pub(crate) fn key(i: Item) -> &'static str {
    match i {
        Item::Seen => "x",
        Item::Snooze => "z",
        Item::Export => "e",
        Item::Close => "X",
        Item::Restart => "R",
        Item::Group => "g",
        Item::TakeOut => "o",
        Item::End => "esc",
    }
}

pub(crate) fn label(i: Item, minutes: i64) -> Cow<'static, str> {
    match i {
        Item::Seen => Cow::Borrowed(t::MARK_SEEN.get()),
        Item::Snooze => Cow::Owned(t::SNOOZE.fill(&[&minutes]).to_string()),
        Item::Export => Cow::Borrowed(t::EXPORT_AS.get()),
        Item::Close => Cow::Borrowed(t::SEL_CLOSE.get()),
        Item::Restart => Cow::Borrowed(t::SEL_RESTART.get()),
        Item::Group => Cow::Borrowed(t::SEL_PUT_IN_GROUP.get()),
        Item::TakeOut => Cow::Borrowed(t::SEL_TAKE_OUT.get()),
        Item::End => Cow::Borrowed(t::SEL_END.get()),
    }
}

pub(crate) fn format_label(f: Format) -> &'static str {
    match f {
        Format::Txt => t::AS_PLAIN_TEXT.get(),
        Format::Ansi => t::AS_ITS_COLOURS.get(),
        Format::Md => t::MARKDOWN_TRANSCRIPT.get(),
    }
}

impl Panel {
    /// Whether that pane is chosen.
    pub(crate) fn is_chosen(&self, h: &HostPanes, p: &PaneRow) -> bool {
        self.chosen
            .iter()
            .any(|c| c.pane == p.pane_id && c.server == h.server && c.host == h.name)
    }

    /// A row the door acts on: this machine's, answering, from a server it knows, with its tab's number.
    pub(crate) fn door_reaches(&self, h: &HostPanes, p: &PaneRow) -> bool {
        self.own.name.as_deref() == Some(h.name.as_str())
            && h.health == daneel_client::panel::Health::Ok
            && h.server.is_some()
            && p.tab >= 0
    }

    /// Whether the cursor is on a chosen row.
    pub(crate) fn on_chosen(&self) -> bool {
        match self.lines.get(self.cur.at()) {
            Some(Line::Pane { host, pane, .. }) => {
                let h = &self.hosts[*host];
                self.is_chosen(h, &h.panes[*pane])
            }
            _ => false,
        }
    }

    /// The chosen rows there are now, in the hosts' order: (host, pane).
    pub(crate) fn chosen_rows(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::with_capacity(self.chosen.len());
        for (h, host) in self.hosts.iter().enumerate() {
            for (p, pane) in host.panes.iter().enumerate() {
                if self.is_chosen(host, pane) {
                    out.push((h, p));
                }
            }
        }
        out
    }

    /// The tabs of this machine's chosen rows, each once, and how many chosen rows the door does not reach.
    pub(crate) fn chosen_tabs(&self) -> (Tabs, usize) {
        let (mut tabs, mut out) = (Tabs::default(), 0);
        for (h, p) in self.chosen_rows() {
            let (host, pane) = (&self.hosts[h], &self.hosts[h].panes[p]);
            match u32::try_from(pane.tab)
                .ok()
                .filter(|_| self.door_reaches(host, pane))
            {
                Some(t) if !tabs.ids.contains(&t) => {
                    // one machine's host has one server: door_reaches knows it
                    tabs.server = host.server.map_or(0, |s| s.pid);
                    tabs.ids.push(t);
                }
                Some(_) => {}
                None => out += 1,
            }
        }
        (tabs, out)
    }

    /// The chosen rows of other machines by their keys (`HOST/PID-START/PANE`, daneel-client remote.rs `key`), each once; `grouped`: only
    /// those in a group there. What Put in group… and Take out reach there.
    pub(crate) fn chosen_far(&self, grouped: bool) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (h, p) in self.chosen_rows() {
            let (host, pane) = (&self.hosts[h], &self.hosts[h].panes[p]);
            if self.own.name.as_deref() == Some(host.name.as_str())
                || (grouped && pane.group.is_none())
            {
                continue;
            }
            let (Some(s), Ok(n)) = (host.server, u32::try_from(pane.pane_id)) else {
                continue;
            };
            let key = format!("{}/{}-{}/{n}", host.name, s.pid, s.start_time);
            if !out.contains(&key) {
                out.push(key);
            }
        }
        out
    }

    /// The tabs of this machine's chosen rows that are in a group: what Take out takes here.
    pub(crate) fn chosen_grouped(&self) -> Tabs {
        let mut tabs = Tabs::default();
        for (h, p) in self.chosen_rows() {
            let (host, pane) = (&self.hosts[h], &self.hosts[h].panes[p]);
            if let Some(t) = u32::try_from(pane.tab)
                .ok()
                .filter(|_| self.door_reaches(host, pane) && pane.group.is_some())
                && !tabs.ids.contains(&t)
            {
                tabs.server = host.server.map_or(0, |s| s.pid);
                tabs.ids.push(t);
            }
        }
        tabs
    }

    /// The rows a list line stands for: a pane's own, or a folder's (folded or not, NEED YOU's of its group too).
    fn rows_of(&self, at: usize) -> Vec<(usize, usize)> {
        match self.lines.get(at) {
            Some(Line::Pane { host, pane, .. }) => vec![(*host, *pane)],
            Some(Line::Folder(i)) => self.folders[*i].rows.clone(),
            _ => Vec::new(),
        }
    }

    fn take_in(&mut self, rows: &[(usize, usize)], on: bool) {
        for &(h, p) in rows {
            let id = crate::model::id(&self.hosts[h], &self.hosts[h].panes[p]);
            let had = self.chosen.iter().position(|c| *c == id);
            match (had, on) {
                (None, true) => self.chosen.push(id),
                (Some(i), false) => drop(self.chosen.remove(i)),
                _ => {}
            }
        }
    }

    /// `a`, `A`, C-a (keymap choose, choose_range, choose_all).
    pub(crate) fn pick(&mut self, d: Do) {
        let at = self.cur.at();
        let rows = match d {
            Do::ChooseRange => {
                let anchor = self.anchor.as_ref().and_then(|a| {
                    self.lines.iter().position(|l| match l {
                        Line::Pane { host, pane, .. } => {
                            let (h, p) = (&self.hosts[*host], &self.hosts[*host].panes[*pane]);
                            crate::model::id(h, p) == *a
                        }
                        _ => false,
                    })
                });
                match anchor {
                    // every row between, both ends in: the lines it spans, and a folded folder's rows, which are not on screen (an open
                    // one's are lines of their own, in the range or not; audit: its rows past the range came in too)
                    Some(from) => {
                        let (lo, hi) = (from.min(at), from.max(at));
                        let spans = |i: &usize| match self.lines.get(*i) {
                            Some(Line::Folder(f)) => self.folders[*f].folded,
                            _ => true,
                        };
                        let rows: Vec<_> = (lo..=hi)
                            .filter(spans)
                            .flat_map(|i| self.rows_of(i))
                            .collect();
                        self.take_in(&rows, true);
                        return;
                    }
                    None => self.rows_of(at),
                }
            }
            Do::ChooseAll => {
                let start = (0..=at.min(self.lines.len().saturating_sub(1)))
                    .rev()
                    .find(|&i| self.section_starts(i))
                    .unwrap_or(0);
                let end = (at + 1..self.lines.len())
                    .find(|&i| self.section_starts(i))
                    .unwrap_or(self.lines.len());
                let rows: Vec<_> = (start..end).flat_map(|i| self.rows_of(i)).collect();
                let all = rows
                    .iter()
                    .all(|&(h, p)| self.is_chosen(&self.hosts[h], &self.hosts[h].panes[p]));
                self.take_in(&rows, !all);
                return;
            }
            _ => self.rows_of(at),
        };
        if rows.is_empty() {
            self.brief(t::NOTHING_SELECTED.get().to_owned());
            return;
        }
        let all = rows
            .iter()
            .all(|&(h, p)| self.is_chosen(&self.hosts[h], &self.hosts[h].panes[p]));
        self.take_in(&rows, !all);
        // a range begins at the last row chosen by itself
        if !all && let [(h, p)] = rows[..] {
            self.anchor = Some(crate::model::id(&self.hosts[h], &self.hosts[h].panes[p]));
        }
    }

    /// Ends the selection, and its menu.
    pub(crate) fn end_selection(&mut self) {
        self.chosen.clear();
        self.anchor = None;
        self.sel_menu = None;
    }

    /// Why an item cannot be done now; `None`: it can.
    pub(crate) fn sel_why(&self, i: Item) -> Option<Cow<'static, str>> {
        if i == Item::End {
            return None;
        }
        match i {
            Item::Group if !self.chosen_far(false).is_empty() => return None,
            Item::TakeOut => {
                return (self.chosen_grouped().ids.is_empty() && self.chosen_far(true).is_empty())
                    .then(|| Cow::Borrowed(t::NONE_IN_A_GROUP.get()));
            }
            _ => {}
        }
        let here: Vec<&PaneRow> = self
            .chosen_rows()
            .into_iter()
            .map(|(h, p)| (&self.hosts[h], &self.hosts[h].panes[p]))
            .filter(|(h, p)| self.door_reaches(h, p))
            .map(|(_, p)| p)
            .collect();
        if here.is_empty() {
            return Some(Cow::Borrowed(t::NONE_OF_THIS_MACHINE.get()));
        }
        match i {
            Item::Seen if !here.iter().any(|p| p.state == Some(AgentState::Done)) => {
                Some(Cow::Borrowed(t::NONE_OF_THEM_DONE.get()))
            }
            Item::Snooze if !here.iter().any(|p| rank(p.state) == Some(0)) => {
                Some(Cow::Borrowed(t::NONE_OF_THEM_ASKS.get()))
            }
            Item::Close | Item::Restart => {
                let mut sessions: Vec<&str> = here.iter().map(|p| p.session.as_str()).collect();
                sessions.sort_unstable();
                sessions.dedup();
                (sessions.len() > 1)
                    .then(|| Cow::Owned(t::IN_SESSIONS.fill(&[&sessions.len()]).to_string()))
            }
            _ => None,
        }
    }

    /// `.` with a selection: its menu, on its first item that can be done.
    pub(crate) fn sel_open(&mut self) {
        let at = ITEMS
            .iter()
            .position(|i| i.is_some_and(|i| self.sel_why(i).is_none()))
            .unwrap_or(ITEMS.len() - 1);
        self.sel_menu = Some(Menu { at, export: None });
    }

    fn sel_step(&mut self, by: isize) {
        let Some(m) = &mut self.sel_menu else { return };
        if let Some(f) = &mut m.export {
            *f = f.saturating_add_signed(by).min(FORMATS.len() - 1);
            return;
        }
        let mut at = m.at;
        loop {
            match at.checked_add_signed(by).filter(|&n| n < ITEMS.len()) {
                Some(n) => at = n,
                None => return,
            }
            if ITEMS[at].is_some() {
                m.at = at;
                return;
            }
        }
    }

    pub(crate) fn sel_key(&mut self, k: Key) -> Then {
        let Some(m) = &self.sel_menu else {
            return Then::Stay;
        };
        if let Some(f) = m.export {
            return match k {
                Key::Esc => {
                    if let Some(m) = &mut self.sel_menu {
                        m.export = None;
                    }
                    Then::Stay
                }
                Key::Up => {
                    self.sel_step(-1);
                    Then::Stay
                }
                Key::Down => {
                    self.sel_step(1);
                    Then::Stay
                }
                Key::Enter => self.sel_export(FORMATS[f].1),
                Key::Char(c) => match FORMATS.iter().find(|(k, _)| k.starts_with(c)) {
                    Some(&(_, format)) => self.sel_export(format),
                    None => Then::Stay,
                },
                _ => Then::Stay,
            };
        }
        let at = m.at;
        match k {
            Key::Esc => {
                self.sel_menu = None;
                Then::Stay
            }
            Key::Up => {
                self.sel_step(-1);
                Then::Stay
            }
            Key::Down => {
                self.sel_step(1);
                Then::Stay
            }
            Key::Enter => match ITEMS[at] {
                Some(i) => self.sel_do(i),
                None => Then::Stay,
            },
            Key::Char(c) => {
                let mut buf = [0; 4];
                let typed: &str = c.encode_utf8(&mut buf);
                match ITEMS.iter().flatten().find(|&&i| key(i) == typed) {
                    Some(&i) => self.sel_do(i),
                    None => Then::Stay,
                }
            }
            _ => Then::Stay,
        }
    }

    fn sel_export(&mut self, format: Format) -> Then {
        let (windows, _) = self.chosen_tabs();
        self.end_selection();
        Then::Door {
            act: Act::Export(format),
            windows,
        }
    }

    fn sel_do(&mut self, i: Item) -> Then {
        if let Some(m) = &mut self.sel_menu {
            m.at = ITEMS.iter().position(|x| *x == Some(i)).unwrap_or(m.at);
        }
        if let Some(why) = self.sel_why(i) {
            let said = t::ITEM_WHY
                .fill(&[&label(i, self.snooze_minutes), &why])
                .to_string();
            self.brief(said);
            return Then::Stay;
        }
        let (windows, _) = self.chosen_tabs();
        let act = match i {
            Item::End => {
                self.end_selection();
                return Then::Stay;
            }
            Item::Export => {
                if let Some(m) = &mut self.sel_menu {
                    m.export = Some(0);
                }
                return Then::Stay;
            }
            Item::Group => {
                // the group of the first chosen row, of any machine, to be kept or typed over
                let first = self
                    .chosen_rows()
                    .into_iter()
                    .find_map(|(h, p)| self.hosts[h].panes[p].group.clone());
                let far = self.chosen_far(false);
                let line = t::PUT_IN_GROUP_LINE
                    .fill(&[&(windows.ids.len() + far.len())])
                    .to_string();
                self.sel_menu = None;
                self.renaming = Some((
                    Named::Group { windows, far },
                    crate::rename::Rename::new(&line, first.as_deref().unwrap_or("")),
                ));
                return Then::Stay;
            }
            Item::TakeOut => {
                let (windows, far) = (self.chosen_grouped(), self.chosen_far(true));
                self.end_selection();
                return Then::TakeOut { windows, far };
            }
            Item::Seen => Act::Seen,
            Item::Snooze => Act::Snooze,
            Item::Close => Act::Close,
            Item::Restart => Act::Restart,
        };
        self.end_selection();
        match act {
            Act::Close | Act::Restart => Then::DoorAsk { act, windows },
            _ => Then::Door { act, windows },
        }
    }
}
