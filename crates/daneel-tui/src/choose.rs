//! The panel's selection: rows chosen with `a`, `A` and C-a (keymap `choose*`), counted in the title, and its menu (`.` while any is chosen),
//! whose items are the door's (daneel-client bar_menu/door.rs) over this machine's chosen tabs: Mark seen, Snooze, Export as ▸, Close… and
//! Restart… (asked as the door asks, on this client once the panel has gone), Put in group… and Take out. The door acts on this machine's
//! tabs: another machine's chosen rows stay chosen, and the menu says that only Mark seen, Snooze and the group items reach them (plans' B4,
//! L4, the bar's same functions): Put in group… and Take out there through far_group over the person's own login, Mark seen through their
//! agents' `seen` over it (daneel-client bar_menu/far.rs), Snooze through this machine's service, as the row's own `z`. Esc ends the
//! selection before it closes the panel.
//!
//! The bar's items that hold only for some (bar_menu.rs `menu_with`), by the same verbs: Swap the two (two tabs of this machine, group.rs
//! `swap`), Show side by side in one tab (side.rs `rule`, then the door's `side`), Join the groups into one… and Fold the groups (two whole
//! groups or more: Put in group…'s way, `group::fold` each). A group's folder has its own menu (`.` or a right click on its line): Select its
//! tabs, Fold or Unfold, Rename…, Colour ▸, then the selection's items over the group's rows; where the group is wholly chosen with others it
//! is the selection's (groups.md).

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
    /// A group's own, on its folder's menu (the bar's `group_items`).
    SelectTabs,
    Fold,
    Rename,
    Colour,
    /// Only where they hold, as on the bar: two tabs; two to four of this machine; two whole groups or more.
    Swap,
    Side,
    Join,
    FoldGroups,
}

/// In the menu's order; `None` is a line between groups. As many rows as before Take out came (one line fewer): in the panel's golden
/// groups-selection-100x30 a taller box moved up a row and its side showed the remote preview's "not shown: …", whose words differ between
/// machines (measured: "…known_hosts" here, "…name resolution" in the sandbox). The items that hold only for some selections (`sel_items`)
/// add rows only where they hold.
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

/// Rows as (host, pane), indexes into `hosts`.
type Rows = Vec<(usize, usize)>;
/// Show side by side's tabs that it joins, all the tabs it is over, and the sessions of the joined.
type Joins = (Vec<u32>, usize, usize);

/// Those that hold only for some selections, in the bar's order; between Export as ▸ and Close…, with a line of their own.
const SOME: [Item; 4] = [Item::Swap, Item::Side, Item::Join, Item::FoldGroups];

/// Export as ▸'s formats, by their keys (the bar's Export as ▸ has the same three).
pub(crate) const FORMATS: [(&str, Format); 3] =
    [("t", Format::Txt), ("a", Format::Ansi), ("m", Format::Md)];

/// Colour ▸'s slots in the bar's order (`colour_menu`), automatic last; each one's key is its number.
pub(crate) const SLOTS: [(&str, u8); 9] = [
    ("1", 1),
    ("2", 2),
    ("3", 3),
    ("4", 4),
    ("5", 5),
    ("6", 6),
    ("7", 7),
    ("8", 8),
    ("0", 0),
];

/// The selection's menu, or a group's (its folder's line): its chosen item, and Export as ▸'s or Colour ▸'s submenu with its chosen line when
/// it is open.
pub(crate) struct Menu {
    pub(crate) at: Item,
    pub(crate) export: Option<usize>,
    pub(crate) colour: Option<usize>,
    /// A group's own menu: its folder's key. It acts on the group's rows, and the selection stays.
    pub(crate) group: Option<String>,
}

/// An item's key in the menu (the letter table's: x seen, z snooze, e export, X close, R restart, as on the list and the tab menu; g group,
/// free here, the menu holds the keys while it is open; the others the bar's menu's).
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
        Item::SelectTabs => "s",
        // Fold the groups is never in a group's own menu, whose one group is all it holds
        Item::Fold | Item::FoldGroups => "f",
        Item::Rename => "r",
        Item::Colour => "c",
        Item::Swap => "w",
        Item::Side => "v",
        Item::Join => "i",
    }
}

pub(crate) fn label(i: Item, minutes: i64) -> Cow<'static, str> {
    use daneel_i18n::menus as m;
    match i {
        Item::Seen => Cow::Borrowed(t::MARK_SEEN.get()),
        Item::Snooze => Cow::Owned(t::SNOOZE.fill(&[&minutes]).to_string()),
        Item::Export => Cow::Borrowed(t::EXPORT_AS.get()),
        Item::Close => Cow::Borrowed(t::SEL_CLOSE.get()),
        Item::Restart => Cow::Borrowed(t::SEL_RESTART.get()),
        Item::Group => Cow::Borrowed(t::SEL_PUT_IN_GROUP.get()),
        Item::TakeOut => Cow::Borrowed(t::SEL_TAKE_OUT.get()),
        Item::End => Cow::Borrowed(t::SEL_END.get()),
        Item::SelectTabs => Cow::Borrowed(m::SELECT_TABS.get()),
        Item::Fold => Cow::Borrowed(m::FOLD.get()),
        Item::Rename => Cow::Borrowed(m::RENAME_GROUP.get()),
        Item::Colour => Cow::Borrowed(m::GROUP_COLOUR.get()),
        Item::Swap => Cow::Borrowed(m::SWAP_TWO.get()),
        Item::Side => Cow::Borrowed(m::SIDE_BY_SIDE.get()),
        Item::Join => Cow::Borrowed(m::JOIN_GROUPS.get()),
        Item::FoldGroups => Cow::Borrowed(m::FOLD_GROUPS.get()),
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

    /// The rows the open menu acts on: a group's menu every pane of its group the service sent (none once the folder is gone), not only its
    /// folder's rows on screen, which leave out a filter's, hidden shells and the group's rows in NEED YOU (as `whole`); else the chosen ones.
    pub(crate) fn targets(&self) -> Vec<(usize, usize)> {
        let Some(key) = self.sel_menu.as_ref().and_then(|m| m.group.as_deref()) else {
            return self.chosen_rows();
        };
        let Some(f) = self
            .folders
            .iter()
            .find(|f| f.machine.is_none() && f.key == key)
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (h, host) in self.hosts.iter().enumerate() {
            for (p, pane) in host.panes.iter().enumerate() {
                if pane.group.as_deref() == Some(f.name.as_str()) {
                    out.push((h, p));
                }
            }
        }
        out
    }

    /// The folder of the open group's menu.
    pub(crate) fn menu_folder(&self) -> Option<usize> {
        let key = self.sel_menu.as_ref()?.group.as_deref()?;
        self.folders
            .iter()
            .position(|f| f.machine.is_none() && f.key == key)
    }

    /// The tabs of this machine's rows the menu acts on, each once, and how many of its rows the door does not reach.
    pub(crate) fn chosen_tabs(&self) -> (Tabs, usize) {
        self.tabs_of(&self.targets())
    }

    fn tabs_of(&self, rows: &[(usize, usize)]) -> (Tabs, usize) {
        let (mut tabs, mut out) = (Tabs::default(), 0);
        for &(h, p) in rows {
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

    /// Other machines' rows the menu acts on, by their keys (`HOST/PID-START/PANE`, daneel-client remote.rs `key`), each once; `grouped`:
    /// only those in a group there. What Put in group… and Take out reach there.
    pub(crate) fn chosen_far(&self, grouped: bool) -> Vec<String> {
        self.far_of(&self.targets(), grouped)
    }

    fn far_of(&self, rows: &[(usize, usize)], grouped: bool) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for &(h, p) in rows {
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

    /// Those of `rows` that Mark seen (a done one) or Snooze (one that asks) reaches, as the bar's `menu_with` has them: this machine's that the
    /// door reaches; another machine's from a server it knows, Mark seen's never a streamed one's (its agent keeps nothing to mark), Snooze's
    /// not one snoozed already.
    fn reached(&self, i: Item, rows: &[(usize, usize)]) -> Rows {
        rows.iter()
            .copied()
            .filter(|&(h, p)| {
                let (host, pane) = (&self.hosts[h], &self.hosts[h].panes[p]);
                let holds = match i {
                    Item::Seen => pane.state == Some(AgentState::Done),
                    Item::Snooze => rank(pane.state) == Some(0),
                    _ => false,
                };
                holds
                    && if self.own.name.as_deref() == Some(host.name.as_str()) {
                        self.door_reaches(host, pane)
                    } else {
                        host.server.is_some()
                            && match i {
                                Item::Seen => !self.streamed.contains(&host.name),
                                _ => pane.snoozed == 0,
                            }
                    }
            })
            .collect()
    }

    /// Rows that ask, every one of them snoozed already and none reached: the bar leaves Snooze out of its menu then (`menu_with`).
    fn all_snoozed(&self, rows: &[(usize, usize)]) -> bool {
        self.reached(Item::Snooze, rows).is_empty()
            && rows
                .iter()
                .any(|&(h, p)| rank(self.hosts[h].panes[p].state) == Some(0))
    }

    /// Why Mark seen or Snooze reaches none of the menu's rows.
    fn reach_why(&self, i: Item) -> Option<Cow<'static, str>> {
        let rows = self.targets();
        if !self.reached(i, &rows).is_empty() {
            return None;
        }
        let mut far = rows
            .iter()
            .map(|&(h, p)| (&self.hosts[h], &self.hosts[h].panes[p]))
            .filter(|(h, _)| self.own.name.as_deref() != Some(h.name.as_str()));
        let here = rows
            .iter()
            .any(|&(h, p)| self.door_reaches(&self.hosts[h], &self.hosts[h].panes[p]));
        if !here && far.clone().next().is_none() {
            return Some(Cow::Borrowed(t::NONE_OF_THIS_MACHINE.get()));
        }
        if i == Item::Seen
            && let Some((h, _)) = far
                .find(|(h, p)| p.state == Some(AgentState::Done) && self.streamed.contains(&h.name))
        {
            let label = self.label(&h.name);
            let why = daneel_i18n::menus::WHY_STREAMED.fill(&[&label]).to_string();
            return Some(Cow::Owned(why));
        }
        Some(Cow::Borrowed(match i {
            Item::Seen => t::NONE_OF_THEM_DONE.get(),
            _ => t::NONE_OF_THEM_ASKS.get(),
        }))
    }

    /// The tabs of this machine's rows the menu acts on that are in a group: what Take out takes here.
    pub(crate) fn chosen_grouped(&self) -> Tabs {
        let mut tabs = Tabs::default();
        for (h, p) in self.targets() {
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

    /// The groups that have every one of their tabs among `rows`, by name, in the folders' order (the bar's `whole`, by tab): a tab is in
    /// where any pane of it is (its other panes may be hidden shells), and every tab of every pane the service sent for the group counts, not
    /// only the rows on screen (a filter, a host's panel, shell tabs hidden by panel.show_shells).
    fn whole(&self, rows: &[(usize, usize)]) -> Vec<&str> {
        let chosen: Vec<(usize, i64, i64)> =
            rows.iter().map(|&(h, p)| self.tab_key(h, p)).collect();
        self.folders
            .iter()
            .filter(|f| f.machine.is_none() && !f.rows.is_empty())
            .map(|f| f.name.as_str())
            .filter(|&g| {
                self.hosts.iter().enumerate().all(|(h, host)| {
                    host.panes.iter().enumerate().all(|(p, pane)| {
                        pane.group.as_deref() != Some(g) || chosen.contains(&self.tab_key(h, p))
                    })
                })
            })
            .collect()
    }

    /// A pane's tab as the bar counts tabs: its host and window (a service of before sends no tab: the pane stands for its own).
    fn tab_key(&self, h: usize, p: usize) -> (usize, i64, i64) {
        let pane = &self.hosts[h].panes[p];
        if pane.tab >= 0 {
            (h, pane.tab, -1)
        } else {
            (h, -1, pane.pane_id)
        }
    }

    /// The whole groups among the targets and the targets in them, when there are two or more of them: what Join the groups into one… takes.
    fn whole_rows(&self, rows: &[(usize, usize)]) -> Option<(Vec<&str>, Rows)> {
        let whole = self.whole(rows);
        if whole.len() < 2 {
            return None;
        }
        let of: Rows = rows
            .iter()
            .copied()
            .filter(|&(h, p)| {
                self.hosts[h].panes[p]
                    .group
                    .as_deref()
                    .is_some_and(|g| whole.contains(&g))
            })
            .collect();
        Some((whole, of))
    }

    /// Whether the group of that name is folded here.
    fn folded(&self, name: &str) -> bool {
        self.folders
            .iter()
            .any(|f| f.machine.is_none() && f.name == name && f.folded)
    }

    /// How many tabs those rows are, as the bar counts them: a window once, whatever its panes (another machine's by its server and window).
    fn tab_count(&self, rows: &[(usize, usize)]) -> usize {
        let mut seen: Vec<(usize, i64, i64)> = Vec::with_capacity(rows.len());
        for &(h, p) in rows {
            let key = self.tab_key(h, p);
            if !seen.contains(&key) {
                seen.push(key);
            }
        }
        seen.len()
    }

    /// Show side by side, by the bar's own rule (side.rs `rule`) over this machine's tabs as their rows have them (the panes of a tab that the
    /// panel lists; a tab of rows in two sessions is linked; the door counts them all again, and the views), and the rows it does not reach as
    /// other machines'. `None`: not offered (fewer than two); `Err`: dim, the bar's why; `Ok`: the tabs it joins, all the tabs, their sessions.
    fn side_tabs(&self, rows: &[(usize, usize)]) -> Option<Result<Joins, String>> {
        use daneel_client::bar_menu::{Tab, side};
        let (tabs, out) = self.tabs_of(rows);
        let made: Vec<Tab> = match self.own_host() {
            Some(own) => {
                let h = &self.hosts[own];
                tabs.ids
                    .iter()
                    .map(|&id| {
                        let of = || h.panes.iter().filter(|p| p.tab == i64::from(id));
                        let first = of().next().map(|p| p.session.as_str());
                        Tab {
                            id,
                            panes: of().count() as u32,
                            linked: of().any(|p| Some(p.session.as_str()) != first),
                            ..Tab::default()
                        }
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        let refs: Vec<&Tab> = made.iter().collect();
        match side::rule(&refs, out) {
            side::Rule::Absent => None,
            side::Rule::Dim(why) => Some(Err(why)),
            side::Rule::Joins(joins) => {
                let ids: Vec<u32> = joins.iter().map(|t| t.id).collect();
                let h = &self.hosts[self.own_host()?];
                let mut sessions: Vec<&str> = h
                    .panes
                    .iter()
                    .filter(|p| u32::try_from(p.tab).is_ok_and(|t| ids.contains(&t)))
                    .map(|p| p.session.as_str())
                    .collect();
                sessions.sort_unstable();
                sessions.dedup();
                Some(Ok((ids, tabs.ids.len() + out, sessions.len())))
            }
        }
    }

    /// This machine's host, as the door reaches it.
    fn own_host(&self) -> Option<usize> {
        self.hosts.iter().position(|h| {
            self.own.name.as_deref() == Some(h.name.as_str())
                && h.health == daneel_client::panel::Health::Ok
                && h.server.is_some()
        })
    }

    /// Swap the two's tabs: exactly two, both this machine's, and no other row.
    fn swap_tabs(&self, rows: &[(usize, usize)]) -> Option<(i64, [u32; 2])> {
        match self.tabs_of(rows) {
            (Tabs { server, ids }, 0) if ids.len() == 2 => Some((server, [ids[0], ids[1]])),
            _ => None,
        }
    }

    /// Whether an item that holds only for some is in the menu now.
    fn shows(&self, i: Item, rows: &[(usize, usize)]) -> bool {
        match i {
            Item::SelectTabs => rows
                .iter()
                .any(|&(h, p)| !self.is_chosen(&self.hosts[h], &self.hosts[h].panes[p])),
            Item::Swap => self.swap_tabs(rows).is_some(),
            Item::Side => self.side_tabs(rows).is_some(),
            Item::Join => self.whole_rows(rows).is_some(),
            Item::FoldGroups => self
                .whole_rows(rows)
                .is_some_and(|(w, _)| w.iter().any(|g| !self.folded(g))),
            _ => true,
        }
    }

    /// The menu's items now, `None` a line: a group's own first (on its folder's menu), then the selection's, and between Export as ▸ and
    /// Close… those of `SOME` that hold, with a line of their own. Where none of those holds: `ITEMS` (End the selection only while there is
    /// one: a group's menu may be open with none).
    pub(crate) fn sel_items(&self) -> Vec<Option<Item>> {
        let rows = self.targets();
        let mut out = Vec::with_capacity(ITEMS.len() + 10);
        if self.menu_folder().is_some() {
            if self.shows(Item::SelectTabs, &rows) {
                out.push(Some(Item::SelectTabs));
            }
            out.extend([
                Some(Item::Fold),
                Some(Item::Rename),
                Some(Item::Colour),
                None,
            ]);
        }
        out.extend(
            ITEMS[..4]
                .iter()
                .filter(|i| **i != Some(Item::Snooze) || !self.all_snoozed(&rows)),
        );
        let before = out.len();
        out.extend(
            SOME.iter()
                .filter(|&&i| self.shows(i, &rows))
                .map(|&i| Some(i)),
        );
        if out.len() > before {
            out.push(None);
        }
        out.extend_from_slice(&ITEMS[4..8]);
        if !self.chosen.is_empty() {
            out.push(Some(Item::End));
        }
        out
    }

    /// An item's label as the menu shows it: Fold or Unfold, and `2 of 5` where it holds for some of them only (the bar's `counted`).
    pub(crate) fn sel_label(&self, i: Item) -> Cow<'static, str> {
        use daneel_client::bar_menu::counted;
        use daneel_i18n::menus as m;
        let rows = || self.targets();
        match i {
            Item::Fold => match self.menu_folder() {
                Some(f) if self.folders[f].folded => Cow::Borrowed(m::UNFOLD.get()),
                _ => Cow::Borrowed(m::FOLD.get()),
            },
            // tabs, as the bar counts: a tab is in where every row of it is
            Item::SelectTabs => {
                let rows = rows();
                let not: Rows = rows
                    .iter()
                    .copied()
                    .filter(|&(h, p)| !self.is_chosen(&self.hosts[h], &self.hosts[h].panes[p]))
                    .collect();
                Cow::Owned(counted(
                    m::SELECT_TABS.get(),
                    self.tab_count(&not),
                    self.tab_count(&rows),
                ))
            }
            Item::Side => match self.side_tabs(&rows()) {
                Some(Ok((ids, all, _))) => {
                    Cow::Owned(counted(m::SIDE_BY_SIDE.get(), ids.len(), all))
                }
                _ => label(i, self.snooze_minutes),
            },
            Item::Join => {
                let rows = rows();
                match self.whole_rows(&rows) {
                    Some((_, of)) => Cow::Owned(counted(
                        m::JOIN_GROUPS.get(),
                        self.tab_count(&of),
                        self.tab_count(&rows),
                    )),
                    None => label(i, self.snooze_minutes),
                }
            }
            // what it reaches, of every tab: this machine's and other machines' alike
            Item::Seen | Item::Snooze => {
                let rows = rows();
                let reached = self.reached(i, &rows);
                if reached.is_empty() {
                    return label(i, self.snooze_minutes);
                }
                Cow::Owned(counted(
                    &label(i, self.snooze_minutes),
                    self.tab_count(&reached),
                    self.tab_count(&rows),
                ))
            }
            Item::FoldGroups => match self.whole_rows(&rows()) {
                Some((whole, _)) => {
                    let open = whole.iter().filter(|g| !self.folded(g)).count();
                    Cow::Owned(counted(m::FOLD_GROUPS.get(), open, whole.len()))
                }
                None => label(i, self.snooze_minutes),
            },
            _ => label(i, self.snooze_minutes),
        }
    }

    /// The menu's title: a group's `web group · 5 tabs` (the bar's, its tabs counted as the bar counts them: this machine's each once, another
    /// machine's row one), Colour ▸'s `colour of web`, else how many are chosen.
    pub(crate) fn sel_title(&self) -> String {
        use daneel_i18n::menus as m;
        let Some(f) = self.menu_folder() else {
            return t::SEL_TITLE.fill(&[&self.chosen.len()]).to_string();
        };
        let name = &self.folders[f].name;
        if self.sel_menu.as_ref().is_some_and(|m| m.colour.is_some()) {
            return format!(" {} ", m::COLOUR_TITLE.fill(&[name]));
        }
        let n = self.tab_count(&self.targets()) as u64;
        let count = m::TABS_PIECE.fill(n, &[&n]).to_string();
        format!(" {} ", m::GROUP_TITLE.fill(&[name, &count]))
    }

    /// Colour ▸'s lines: each slot's key, and the groups that show it, this one's first (the bar's `colour_menu` and `styled`).
    pub(crate) fn colour_lines(&self) -> Vec<(&'static str, u8, String)> {
        let own = self.menu_folder().map(|f| self.folders[f].name.as_str());
        SLOTS
            .iter()
            .map(|&(k, slot)| {
                if slot == 0 {
                    return (k, 0, daneel_i18n::menus::COLOUR_AUTOMATIC.get().to_owned());
                }
                let mut line = String::from("■■■■");
                let showing = |f: &&crate::model::Folder| f.machine.is_none() && f.slot == slot;
                let mine = self
                    .folders
                    .iter()
                    .filter(showing)
                    .filter(|f| Some(f.name.as_str()) == own);
                let others = self
                    .folders
                    .iter()
                    .filter(showing)
                    .filter(|f| Some(f.name.as_str()) != own);
                for f in mine.chain(others) {
                    line.push(' ');
                    line.push_str(&f.name);
                }
                (k, slot, line)
            })
            .collect()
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

    /// Whether an item done on the selection's thread is refused, one being done there already: said, and the selection and its menu stay
    /// (audit: a refused one had ended the selection).
    fn refused_busy(&mut self) -> bool {
        if self.acting {
            self.say(daneel_i18n::panel::ONE_DOOR.get());
        }
        self.acting
    }

    /// After an item: the selection's menu ends the selection with it; a group's closes, and the selection stays (groups.md: on a group's
    /// name, that group).
    fn sel_done(&mut self) {
        if self.sel_menu.as_ref().is_some_and(|m| m.group.is_some()) {
            self.sel_menu = None;
        } else {
            self.end_selection();
        }
    }

    /// Why an item cannot be done now; `None`: it can.
    pub(crate) fn sel_why(&self, i: Item) -> Option<Cow<'static, str>> {
        match i {
            // by the group's name: this desktop's look (Fold, Colour ▸); Join and Select reach other machines' rows as Put in group… does
            Item::End
            | Item::SelectTabs
            | Item::Fold
            | Item::Colour
            | Item::Join
            | Item::FoldGroups => return None,
            Item::Group if !self.chosen_far(false).is_empty() => return None,
            Item::Seen | Item::Snooze => return self.reach_why(i),
            Item::TakeOut => {
                return (self.chosen_grouped().ids.is_empty() && self.chosen_far(true).is_empty())
                    .then(|| Cow::Borrowed(t::NONE_IN_A_GROUP.get()));
            }
            // the bar's why first (side.rs rule), then door.rs side's: one session's tabs
            Item::Side => {
                return match self.side_tabs(&self.targets()) {
                    Some(Err(why)) => Some(Cow::Owned(why)),
                    Some(Ok((_, _, n))) if n > 1 => {
                        Some(Cow::Owned(t::SIDE_SESSIONS.fill(&[&n]).to_string()))
                    }
                    _ => None,
                };
            }
            // on every machine that has the group (bar_menu/far.rs `everywhere`), this one's tabs or none
            Item::Rename => return None,
            _ => {}
        }
        let rows = self.targets();
        let here: Vec<&PaneRow> = rows
            .iter()
            .map(|&(h, p)| (&self.hosts[h], &self.hosts[h].panes[p]))
            .filter(|(h, p)| self.door_reaches(h, p))
            .map(|(_, p)| p)
            .collect();
        if here.is_empty() {
            return Some(Cow::Borrowed(t::NONE_OF_THIS_MACHINE.get()));
        }
        let sessions = |of: &dyn Fn(&PaneRow) -> bool| {
            let mut sessions: Vec<&str> = here
                .iter()
                .filter(|p| of(p))
                .map(|p| p.session.as_str())
                .collect();
            sessions.sort_unstable();
            sessions.dedup();
            sessions.len()
        };
        match i {
            Item::Close | Item::Restart => {
                let n = sessions(&|_| true);
                (n > 1).then(|| Cow::Owned(t::IN_SESSIONS.fill(&[&n]).to_string()))
            }
            // group.rs swap: two windows of one session, of one group or of none (the bar orders by group first)
            Item::Swap => {
                let n = sessions(&|_| true);
                let mut groups = here.iter().map(|p| p.group.as_deref());
                let first = groups.next().flatten();
                if n > 1 {
                    Some(Cow::Owned(t::SWAP_SESSIONS.fill(&[&n]).to_string()))
                } else if groups.any(|g| g != first) {
                    Some(Cow::Borrowed(t::NOT_IN_ONE_GROUP.get()))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// `.` with a selection: its menu, on its first item that can be done.
    pub(crate) fn sel_open(&mut self) {
        self.menu_on(None);
    }

    /// `.` or a right click on a group's folder: the group's own menu, or the selection's where the group is wholly chosen with others
    /// (groups.md: "On a group's name: that group, unless it is wholly chosen with others: then the selection").
    pub(crate) fn folder_menu(&mut self, f: usize) {
        let rows = &self.folders[f].rows;
        let whole = !rows.is_empty()
            && rows
                .iter()
                .all(|&(h, p)| self.is_chosen(&self.hosts[h], &self.hosts[h].panes[p]));
        if whole && self.chosen_rows().len() > rows.len() {
            self.sel_open();
        } else {
            self.menu_on(Some(self.folders[f].key.clone()));
        }
    }

    fn menu_on(&mut self, group: Option<String>) {
        self.sel_menu = Some(Menu {
            at: Item::End,
            export: None,
            colour: None,
            group,
        });
        let items = self.sel_items();
        let at = items
            .iter()
            .flatten()
            .find(|&&i| self.sel_why(i).is_none())
            .or_else(|| items.iter().flatten().last())
            .copied()
            .unwrap_or(Item::End);
        if let Some(m) = &mut self.sel_menu {
            m.at = at;
        }
    }

    /// A group's menu whose folder has gone goes with it.
    pub(crate) fn sel_menu_still_holds(&mut self) {
        if self.sel_menu.as_ref().is_some_and(|m| m.group.is_some()) && self.menu_folder().is_none()
        {
            self.sel_menu = None;
            self.brief(daneel_i18n::common::SLID.get().to_owned());
        }
    }

    fn sel_step(&mut self, by: isize) {
        let items = self.sel_items();
        let Some(m) = &mut self.sel_menu else { return };
        if let Some(f) = &mut m.export {
            *f = f.saturating_add_signed(by).min(FORMATS.len() - 1);
            return;
        }
        if let Some(c) = &mut m.colour {
            *c = c.saturating_add_signed(by).min(SLOTS.len() - 1);
            return;
        }
        let Some(mut at) = items.iter().position(|i| *i == Some(m.at)) else {
            if let Some(&first) = items.iter().flatten().next() {
                m.at = first;
            }
            return;
        };
        loop {
            match at.checked_add_signed(by).filter(|&n| n < items.len()) {
                Some(n) => at = n,
                None => return,
            }
            if let Some(i) = items[at] {
                m.at = i;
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
        if let Some(c) = m.colour {
            return match k {
                Key::Esc => {
                    if let Some(m) = &mut self.sel_menu {
                        m.colour = None;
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
                Key::Enter => self.sel_colour(SLOTS[c].1),
                Key::Char(c) => match SLOTS.iter().find(|(k, _)| k.starts_with(c)) {
                    Some(&(_, slot)) => self.sel_colour(slot),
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
            // the chosen item, unless news took it out of the menu (a selection that is two tabs no more): then the first one, said
            Key::Enter if self.sel_items().contains(&Some(at)) => self.sel_do(at),
            Key::Enter => {
                self.sel_step(1);
                self.brief(daneel_i18n::common::SLID.get().to_owned());
                Then::Stay
            }
            Key::Char(c) => {
                let mut buf = [0; 4];
                let typed: &str = c.encode_utf8(&mut buf);
                match self
                    .sel_items()
                    .iter()
                    .flatten()
                    .find(|&&i| key(i) == typed)
                {
                    Some(&i) => self.sel_do(i),
                    None => Then::Stay,
                }
            }
            _ => Then::Stay,
        }
    }

    fn sel_export(&mut self, format: Format) -> Then {
        if self.refused_busy() {
            return Then::Stay;
        }
        let (windows, _) = self.chosen_tabs();
        self.sel_done();
        Then::Door {
            act: Act::Export(format),
            windows,
        }
    }

    /// Colour ▸'s slot, for the group by its name, as the bar's (`daneel group colour`).
    fn sel_colour(&mut self, slot: u8) -> Then {
        let Some(f) = self.menu_folder() else {
            self.sel_menu = None;
            return Then::Stay;
        };
        let name = self.folders[f].name.clone();
        self.sel_menu = None;
        Then::Colour { name, slot }
    }

    fn sel_do(&mut self, i: Item) -> Then {
        if let Some(m) = &mut self.sel_menu {
            m.at = i;
        }
        if let Some(why) = self.sel_why(i) {
            let said = t::ITEM_WHY.fill(&[&self.sel_label(i), &why]).to_string();
            self.brief(said);
            return Then::Stay;
        }
        let rows = self.targets();
        let (windows, _) = self.tabs_of(&rows);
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
            // on the slot set by hand, else on Automatic: ⏎ at once changes nothing
            Item::Colour => {
                let name = self.menu_folder().map(|f| self.folders[f].name.as_str());
                let slot = self
                    .looks
                    .iter()
                    .find(|l| Some(l.name.as_str()) == name && l.pinned)
                    .map_or(0, |l| l.slot);
                let at_slot = SLOTS.iter().position(|s| s.1 == slot).unwrap_or(0);
                if let Some(m) = &mut self.sel_menu {
                    m.colour = Some(at_slot);
                }
                return Then::Stay;
            }
            // Put in group…, Join and a group's Rename… open a line first: refused at their key while another item is done, as every item
            // that runs beside it (audit: a group of this machine was renamed at once at ⏎, beside it). No item starts while a line is open.
            Item::Group | Item::Join | Item::Rename if self.refused_busy() => return Then::Stay,
            Item::Group => {
                // the group of the first chosen row, of any machine, to be kept or typed over
                let first = rows
                    .iter()
                    .find_map(|&(h, p)| self.hosts[h].panes[p].group.clone());
                let far = self.far_of(&rows, false);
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
            // the whole groups' rows into one group, as Put in group… puts them (the bar's `named`: group::set, and far_group there); the
            // first one's name to be kept or typed over
            Item::Join => {
                let Some((whole, of)) = self.whole_rows(&rows) else {
                    return Then::Stay;
                };
                let first = whole[0].to_owned();
                let (windows, _) = self.tabs_of(&of);
                let far = self.far_of(&of, false);
                let line = t::JOIN_LINE.fill(&[&whole.len()]).to_string();
                self.sel_menu = None;
                self.renaming = Some((
                    Named::Group { windows, far },
                    crate::rename::Rename::new(&line, &first),
                ));
                return Then::Stay;
            }
            Item::Rename => {
                let Some(f) = self.menu_folder() else {
                    return Then::Stay;
                };
                let old = self.folders[f].name.clone();
                let line = daneel_i18n::menus::RENAME_GROUP_WHAT
                    .fill(&[&old])
                    .to_string();
                self.sel_menu = None;
                self.renaming = Some((
                    Named::GroupName { old: old.clone() },
                    crate::rename::Rename::new(&line, &old),
                ));
                return Then::Stay;
            }
            Item::SelectTabs => {
                self.sel_menu = None;
                self.take_in(&rows, true);
                return Then::Stay;
            }
            Item::Fold => {
                let Some(f) = self.menu_folder() else {
                    return Then::Stay;
                };
                let name = self.folders[f].name.clone();
                self.sel_menu = None;
                return self.fold_named(name);
            }
            // one window of each that is open, as the bar's `fold-each`: by name here
            Item::FoldGroups => {
                let Some((whole, _)) = self.whole_rows(&rows) else {
                    return Then::Stay;
                };
                let names: Vec<String> = whole
                    .iter()
                    .filter(|g| !self.folded(g))
                    .map(|&g| g.to_owned())
                    .collect();
                self.sel_done();
                return self.fold_each(names);
            }
            Item::Swap => {
                let Some((server, [one, other])) = self.swap_tabs(&rows) else {
                    return Then::Stay;
                };
                self.sel_done();
                return Then::Swap { server, one, other };
            }
            Item::Side => {
                let Some(Ok((ids, _, _))) = self.side_tabs(&rows) else {
                    return Then::Stay;
                };
                self.sel_done();
                return Then::Door {
                    act: Act::Side,
                    windows: Tabs {
                        server: windows.server,
                        ids,
                    },
                };
            }
            // a group's own menu: the group on every machine that has it, as its Rename… (bar_menu/far.rs `everywhere`)
            Item::TakeOut if let Some(f) = self.menu_folder() => {
                // refused while another item is done, as every item that changes something (audit of the two branches together)
                if self.refused_busy() {
                    return Then::Stay;
                }
                let name = self.folders[f].name.clone();
                self.sel_done();
                return Then::GroupOut { name };
            }
            Item::TakeOut => {
                if self.refused_busy() {
                    return Then::Stay;
                }
                let (windows, far) = (self.chosen_grouped(), self.chosen_far(true));
                self.sel_done();
                return Then::TakeOut { windows, far };
            }
            // other machines' rows that it reaches go with this machine's tabs, which go to the door as before
            Item::Seen | Item::Snooze => {
                let act = if i == Item::Seen {
                    Act::Seen
                } else {
                    Act::Snooze
                };
                let reached = self.reached(i, &rows);
                let far = self.far_of(&reached, false);
                if !far.is_empty() {
                    if self.refused_busy() {
                        return Then::Stay;
                    }
                    // this machine's tabs it reaches only, as the bar's (bar_menu.rs `seen`): counted and said as those
                    let (windows, _) = self.tabs_of(&reached);
                    self.sel_done();
                    return Then::DoorFar { act, windows, far };
                }
                act
            }
            Item::Close => Act::Close,
            Item::Restart => Act::Restart,
        };
        if !matches!(act, Act::Close | Act::Restart) && self.refused_busy() {
            return Then::Stay;
        }
        self.sel_done();
        match act {
            Act::Close | Act::Restart => Then::DoorAsk { act, windows },
            _ => Then::Door { act, windows },
        }
    }
}
