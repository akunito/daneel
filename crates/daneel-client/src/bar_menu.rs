//! The right-click menus of the tab bar over a selection, a group, or one tab (`daneel bar-menu`; nix/tmux/bar.nix binds them). A menu acts on
//! what its title says: on a chosen tab the selection; on a tab that is not chosen that tab alone (its tab menu, with its own Put in group ▸
//! and Take out), and the selection stays; on a group's name that group, unless it is wholly chosen with others: then the selection. An item shows only where it holds for at
//! least one of them, says `2 of 7` where not for all, and acts on those only.
//!
//! Items carry ids (`$S:@N`) and nothing that a person or a program chose: a group to join is named by one of its windows, and a new group's
//! name goes from tmux's prompt into a variable that the verb reads.
//!
//! A group's own items (Select its tabs, Fold, Rename…, Colour ▸) are on its name's menu only. Swap the two is greyed for two tabs of
//! different groups: the bar orders by group first, so they cannot trade places.
//!
//! Opening one takes four calls of tmux before display-menu (the client; the tabs; their groups, one more for each 100 tabs; the selection), as
//! do Put in group ▸'s three and Colour ▸'s four: processes a click, none a frame. Not timed.
//!
//! Snooze takes the tabs that ask off the queue and Export as ▸ makes a file of each tab, as a tab's own items do (`snooze_each`,
//! `export_each`: the one implementation, which `daneel group` calls too).
//!
//! By keyboard, `prefix u` on a chosen current tab opens the selection's menu (bar.nix, `x` = `K`: at that tab). A drop of a chosen tab moves the
//! whole selection: group.rs `drop_chosen`.
//!
//! Show side by side in one tab joins two to four of this machine's tabs into the first (side.rs): never a view's or another machine's.
//!
//! Other machines' sessions (remote pills) are in a selection by their keys: Put in group ▸, Take out and Mark seen reach them there
//! (far.rs), Snooze through this machine's service.
//!
//! Still to come, of what the owner asked for: Send a message…, a group's menu by keyboard, and the menus in the panel.

pub mod close;
pub mod door;
pub mod far;
pub mod side;

use crate::group::Looks;
use crate::line::{ShellLine, TmuxLine, Value};
use crate::menu::{Entry, Menu, room};
use crate::{group, select};
use daneel_core::config::Config;
use daneel_core::theme;
use daneel_core::{Code, Error};
use daneel_i18n::menus as text;
use daneel_transport::{last_arg, local_tmux, local_tmux_opened, local_tmux_opened_child};
use std::time::Duration;

const DEADLINE: Duration = Duration::from_secs(3);
/// Columns of a swatch's line that are not for names.
const AROUND_NAMES: usize = 14;
/// The variable, with the client's pid after it, that the new group's prompt leaves the typed name in.
const NAMED: &str = "DANEEL_MNAME_";
/// Who renames what, a record a client (bar.nix `renames`): a group's is ` NAME^ID`.
const RENAMES: &str = "DANEEL_RENAMES";

/// A tab of the session that the bar draws.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Tab {
    pub id: u32,
    pub index: u32,
    /// `@daneel_gi`: the group's place on the bar.
    pub gi: Option<u32>,
    pub group: Option<String>,
    /// As its pill shows it.
    pub name: String,
    /// The machine of a view's tab; empty: this one.
    pub machine: String,
    /// As its pill says it (`@daneel_tab_state`): `ask`, `busy`, `done`, …
    pub state: String,
    /// `#{window_panes}`: what Show side by side counts against its four.
    pub panes: u32,
    /// Another session holds it too (`#{window_linked_sessions}` over 1: a session group counts once, measured on 3.8a, side.rs): Show side
    /// by side leaves it out, as its window would close there too.
    pub linked: bool,
}

/// What was right-clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clicked {
    Tab(u32),
    /// A group's name: its place on the bar.
    Group(u32),
    /// Another machine's session that the client has chosen (a remote pill, `daneel menu remote`): the selection.
    Remote,
}

/// Another machine's session in a selection (select.rs `~` records), as its menu lists it: machine first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Far {
    /// `HOST/SERVER/PANE` (remote.rs `key`).
    pub key: String,
    /// The machine as shown (its alias, or its name).
    pub label: String,
    /// `SESSION:WINDOW NAME` there, as the service has it; empty where it does not answer.
    pub named: String,
    /// As a tab's (`ask`, `done`, …): what Snooze and Mark seen hold for.
    pub state: String,
    pub snoozed: bool,
    /// Its group there, as the service has it: what Take out holds for.
    pub group: Option<String>,
    /// The other panes of its window there: a group takes the window, and them with it (L2).
    pub others: usize,
    /// Why it cannot be grouped from here (far.rs `counted_out`: streamed, an older agent); Mark seen goes by the person's login all the
    /// same, but for a streamed one.
    pub out: Option<&'static str>,
}

impl Far {
    /// `host-b · main:3 db`.
    fn line(&self) -> String {
        if self.named.is_empty() {
            self.label.clone()
        } else {
            daneel_i18n::menus::REMOTE_TITLE
                .fill(&[&self.label, &self.named])
                .to_string()
        }
    }
}

/// The tabs that a right click there acts on, in the bar's order (`tabs` is in it).
pub fn acts_on<'a>(tabs: &'a [Tab], chosen: &[u32], clicked: Clicked) -> Vec<&'a Tab> {
    acts_on_with(tabs, chosen, 0, clicked)
}

/// The same with `far` other machines' sessions chosen too: a group wholly chosen with them is the selection's.
pub fn acts_on_with<'a>(
    tabs: &'a [Tab],
    chosen: &[u32],
    far: usize,
    clicked: Clicked,
) -> Vec<&'a Tab> {
    let the_chosen = || tabs.iter().filter(|t| chosen.contains(&t.id)).collect();
    match clicked {
        Clicked::Remote => the_chosen(),
        Clicked::Tab(id) if chosen.contains(&id) => the_chosen(),
        Clicked::Tab(id) => tabs.iter().filter(|t| t.id == id).collect(),
        Clicked::Group(n) => {
            let members: Vec<&Tab> = tabs.iter().filter(|t| t.gi == Some(n)).collect();
            let chosen_count = tabs.iter().filter(|t| chosen.contains(&t.id)).count() + far;
            if chosen_count > members.len() && members.iter().all(|t| chosen.contains(&t.id)) {
                the_chosen()
            } else {
                members
            }
        }
    }
}

/// Whether a right click there acts on the selection, other machines' sessions in it too.
pub fn of_selection(tabs: &[Tab], chosen: &[u32], far: usize, clicked: Clicked) -> bool {
    match clicked {
        Clicked::Remote => true,
        Clicked::Tab(id) => chosen.contains(&id),
        Clicked::Group(n) => {
            let members = tabs.iter().filter(|t| t.gi == Some(n));
            let all = members.clone().all(|t| chosen.contains(&t.id));
            all && tabs.iter().filter(|t| chosen.contains(&t.id)).count() + far > members.count()
        }
    }
}

/// Whether the block `gN` of the session's bar is a machine's (group.rs `machine_block`): a right click on its name gives the bar's own menu,
/// as a remote machine's block's name does (it has no range of its own).
pub fn is_machine_block(config: &Config, session: &str, on: &str) -> bool {
    let Some(n) = on.strip_prefix('g').and_then(|n| n.parse::<u32>().ok()) else {
        return false;
    };
    // one call: the block's key on a tab of it (the ordinal into the format as a number only)
    let filter = format!("#{{==:#{{@daneel_gi}},{n}}}");
    tmux(
        config,
        &[
            "list-windows",
            "-t",
            session,
            "-f",
            &filter,
            "-F",
            "#{@daneel_gkey}",
        ],
    )
    .is_ok_and(|k| {
        k.lines()
            .next()
            .is_some_and(|k| k.starts_with(crate::bar_layout::MACHINE))
    })
}

/// Whether a right click on the name `on` gives the bar's own menu: a machine's block, unless the whole block is part of a larger selection
/// of this machine's tabs, which gives the selection's menu, as a group's name does (of_selection). Other machines' chosen sessions are not
/// counted here: a stale key would make a block's name the selection's and then the menu of a group the block is not (open_at checks them).
pub fn bar_menu_of_block(config: &Config, client_name: &str, session: &str, on: &str) -> bool {
    if !is_machine_block(config, session, on) {
        return false;
    }
    // nothing chosen (most clicks): no more tmux calls than is_machine_block's one
    let (Some(n), Ok((chosen, _))) = (
        on.strip_prefix('g').and_then(|n| n.parse::<u32>().ok()),
        select::chosen_both(client_name, session),
    ) else {
        return true;
    };
    if chosen.is_empty() {
        return true;
    }
    let Ok(tabs) = read(config, session) else {
        return true;
    };
    let chosen: Vec<u32> = chosen.iter().filter_map(|w| number(w)).collect();
    !of_selection(&tabs, &chosen, 0, Clicked::Group(n))
}

/// The group that the menu is of: its name was clicked, and the menu acts on it alone.
fn of_group<'a>(targets: &[&'a Tab], clicked: Clicked) -> Option<&'a str> {
    match clicked {
        Clicked::Group(gi) if targets.iter().all(|t| t.gi == Some(gi)) => {
            targets.first().and_then(|t| t.group.as_deref())
        }
        _ => None,
    }
}

/// The groups that have every one of their tabs among the targets.
fn whole<'a>(tabs: &[Tab], targets: &[&'a Tab]) -> Vec<&'a str> {
    let mut whole: Vec<&str> = Vec::new();
    for t in targets {
        if let Some(g) = t.group.as_deref()
            && !whole.contains(&g)
            && tabs
                .iter()
                .filter(|o| o.group.as_deref() == Some(g))
                .all(|o| targets.iter().any(|t| t.id == o.id))
        {
            whole.push(g);
        }
    }
    whole
}

/// The menu's title: the one tab's name, `web group · 5 tabs` for a group's name, else `7 tabs · 2 whole groups · 2 machines`.
pub fn title(tabs: &[Tab], targets: &[&Tab], clicked: Clicked) -> String {
    title_with(tabs, targets, &[], clicked)
}

/// The same with other machines' sessions among them: each a tab of its machine in the counts; one alone is `host-b · main:3 db`.
pub fn title_with(tabs: &[Tab], targets: &[&Tab], far: &[Far], clicked: Clicked) -> String {
    let n = (targets.len() + far.len()) as u64;
    let count = text::TABS_PIECE.fill(n, &[&n]).to_string();
    if far.is_empty()
        && let Some(name) = of_group(targets, clicked)
    {
        return text::GROUP_TITLE.fill(&[&name, &count]).to_string();
    }
    match (targets, far) {
        ([one], []) => return one.name.clone(),
        ([], [one]) => return one.line(),
        _ => {}
    }
    let mut out = count;
    let whole = whole(tabs, targets);
    let mut machines: Vec<&str> = Vec::new();
    for t in targets {
        if !machines.contains(&t.machine.as_str()) {
            machines.push(&t.machine);
        }
    }
    for f in far {
        let host = f.key.split('/').next().unwrap_or("");
        if !machines.contains(&host) {
            machines.push(host);
        }
    }
    let many = |p: &daneel_i18n::P, n: usize| p.fill(n as u64, &[&n]).to_string();
    if !whole.is_empty() {
        out.push_str(&many(&text::WHOLE_GROUPS, whole.len()));
    }
    if machines.len() > 1 {
        out.push_str(&many(&text::MACHINES, machines.len()));
    }
    out
}

/// The groups there are on the bar, in its order, each with one of its windows and the targets that are not in it (none: left out).
pub fn joins<'a>(tabs: &'a [Tab], targets: &[&'a Tab]) -> Vec<(&'a str, u32, Vec<u32>)> {
    let mut out: Vec<(&str, u32, Vec<u32>)> = Vec::new();
    for t in tabs {
        let Some(name) = t.group.as_deref() else {
            continue;
        };
        if out.iter().any(|g| g.0 == name) {
            continue;
        }
        let ids: Vec<u32> = targets
            .iter()
            .filter(|t| t.group.as_deref() != Some(name))
            .map(|t| t.id)
            .collect();
        out.push((name, t.id, ids));
    }
    out.retain(|g| !g.2.is_empty());
    out
}

/// How the items reach the verbs.
pub struct Reach<'a> {
    pub program: &'a str,
    /// `$N`, of the clicked bar.
    pub session: &'a str,
    /// The pointer's column, or `W`: for the submenu to open where this one did.
    pub x: &'a str,
    /// snooze.minutes, which Snooze's label says.
    pub snooze: i64,
}

impl Reach<'_> {
    fn words(&self, head: &[&str], ids: &[u32]) -> ShellLine {
        self.words_far(head, ids, &[])
    }

    /// `words` with other machines' sessions after the tabs, by their keys (checked again by the verb).
    fn words_far(&self, head: &[&str], ids: &[u32], keys: &[&str]) -> ShellLine {
        let ids = ids.iter().map(|id| format!("{}:@{id}", self.session));
        let words: Vec<String> = [self.program, "bar-menu"]
            .iter()
            .chain(head)
            .map(|w| (*w).to_owned())
            .chain(ids)
            .chain(keys.iter().map(|k| (*k).to_owned()))
            .collect();
        ShellLine::new(words.iter().map(String::as_str))
    }

    fn run(&self, head: &[&str], ids: &[u32]) -> TmuxLine {
        let who = [("DANEEL_CLIENT", Value::Format("#{client_name}"))];
        TmuxLine::background(&who, &self.words(head, ids))
    }

    /// A yes that may reach other machines (the far Close): run with an empty `$TMUX_PANE`, so that the service places it as the menu's
    /// (a job of the server, no pane: a person's), not as the client's active pane, which may run an agent (menu.rs's Private does the same).
    fn run_person(&self, head: &[&str]) -> TmuxLine {
        let who = [
            ("DANEEL_CLIENT", Value::Format("#{client_name}")),
            ("TMUX_PANE", Value::Text("")),
        ];
        TmuxLine::background(&who, &self.words(head, &[]))
    }

    /// `run` with other machines' sessions after the tabs, by their keys (checked again by the verb: snooze_each).
    fn run_far(&self, head: &[&str], ids: &[u32], keys: &[&str]) -> TmuxLine {
        let who = [("DANEEL_CLIENT", Value::Format("#{client_name}"))];
        TmuxLine::background(&who, &self.words_far(head, ids, keys))
    }
}

/// Dim, saying why.
fn dim(label: &str, why: &str, key: &'static str) -> Entry {
    Entry::Item {
        label: format!("{label} · {why}"),
        key,
        run: TmuxLine::default(),
        grey: true,
        unbuilt: false,
    }
}

/// Why Export, Restart, Close and side by side leave other machines' sessions out: they end or move processes there, or read them whole,
/// which that machine's own bar does (plans' B4, item 1): `on host-b: only on its own machine`, or for several machines each's own.
fn only_there(far: &[Far]) -> String {
    match far.first() {
        Some(f)
            if far
                .iter()
                .all(|o| o.key.split('/').next() == f.key.split('/').next()) =>
        {
            text::ONLY_THERE.fill(&[&f.label]).to_string()
        }
        _ => text::ONLY_EACH.get().to_owned(),
    }
}

/// Why none of `far` can be grouped from here: the first one's reason.
fn far_out_why(far: &[Far]) -> String {
    far.iter()
        .find_map(|f| {
            f.out.map(|id| {
                far::why_text(
                    &f.label,
                    &far::Why::Was(crate::far_group::Outcome::Refused(id)),
                )
            })
        })
        .unwrap_or_default()
}

/// How many of other machines' sessions a menu lists by name before it says how many more.
const FAR_LINES: usize = 5;

fn item(label: String, key: &'static str, run: TmuxLine) -> Entry {
    Entry::Item {
        label,
        key,
        run,
        grey: false,
        unbuilt: false,
    }
}

/// What an item over several tabs does to each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Seen,
    Snooze,
    Export,
}

/// Whether an item holds for that tab: Mark seen for a done one, Snooze for one that asks (a tab's own Snooze is greyed where it does not),
/// Export as ▸ for every one. The menus and `daneel group` take their tabs by this.
pub fn holds(verb: Verb, t: &Tab) -> bool {
    match verb {
        Verb::Seen => t.state == "done",
        Verb::Snooze => t.state == "ask",
        Verb::Export => true,
    }
}

/// `label  2 of 7` where it holds for `some` of `all` only (the panel's menus too).
pub fn counted(label: &str, some: usize, all: usize) -> String {
    if some == all {
        label.to_owned()
    } else {
        format!("{label}  {}", text::SOME_OF.fill(&[&some, &all]))
    }
}

/// A prompt whose answer a verb takes from the variable; `asks` holds numbers only. `typed`: a window whose group's name is there already.
fn prompt(r: &Reach, asks: &str, head: &str, ids: &[u32], typed: Option<u32>) -> TmuxLine {
    prompt_far(r, asks, head, ids, &[], typed)
}

/// `prompt` with other machines' sessions after the tabs.
fn prompt_far(
    r: &Reach,
    asks: &str,
    head: &str,
    ids: &[u32],
    keys: &[&str],
    typed: Option<u32>,
) -> TmuxLine {
    let env = [
        ("DANEEL_CLIENT", Value::Format("#{client_name}")),
        ("DANEEL_PROMPTED", Value::Format("#{client_pid}")),
    ];
    let into = (NAMED, Value::Format("#{client_pid}"));
    let line = r.words_far(&[head], ids, keys);
    // tmux puts nothing between the question and what is typed
    let asks = format!("{asks} ");
    match typed {
        Some(window) => TmuxLine::prompt_group(window, &asks, into, &env, &line),
        None => TmuxLine::prompt(None, ("", &asks), into, &env, &line),
    }
}

/// The columns that the line editor of a tab's Rename… and a group's needs (bar.nix `rename`): under them, tmux's prompt.
const EDITOR_COLUMNS: usize = 24;

/// The items that only a group's name has; `ids`: its tabs. `columns`: the client's.
fn group_items(
    r: &Reach,
    name: &str,
    ids: &[u32],
    chosen: &[u32],
    looks: &Looks,
    columns: usize,
) -> Vec<Entry> {
    let mut out = Vec::with_capacity(4);
    let not = ids.iter().filter(|id| !chosen.contains(id)).count();
    // by one of its windows: its place on the bar may be another's by the time the item is chosen
    let member = format!("@{}", ids.first().copied().unwrap_or_default());
    if not > 0 {
        out.push(item(
            counted(text::SELECT_TABS.get(), not, ids.len()),
            "s",
            r.run(&["select", r.session, &member], &[]),
        ));
    }
    let (label, verb) = if looks.of(name).folded {
        (&text::UNFOLD, "unfold")
    } else {
        (&text::FOLD, "fold")
    };
    out.push(item(
        label.get().to_owned(),
        "f",
        r.run(&[verb, &member], &[]),
    ));
    // the tab's line on the last line, where it fits; tmux's prompt, on the first status line, where not
    let rename = if columns >= EDITOR_COLUMNS {
        r.run(&["rename", &member], &[])
    } else {
        prompt(
            r,
            text::RENAME_PROMPT.get(),
            "renamed",
            ids,
            ids.first().copied(),
        )
    };
    out.push(item(text::RENAME_GROUP.get().to_owned(), "r", rename));
    out.push(item(
        text::GROUP_COLOUR.get().to_owned(),
        "c",
        r.run(&["colours", r.session, r.x, &member], &[]),
    ));
    out
}

/// The menu over `targets`; `chosen`: what this client has chosen; `columns`: the client's.
pub fn menu(
    tabs: &[Tab],
    targets: &[&Tab],
    clicked: Clicked,
    chosen: &[u32],
    looks: &Looks,
    r: &Reach,
    columns: usize,
) -> Menu {
    menu_with(tabs, targets, &[], clicked, chosen, looks, r, columns)
}

/// The same with other machines' sessions of the selection (`far`), listed machine first under the title. Put in group ▸ and Take out
/// reach theirs through far_group, Mark seen through their agents' `seen` (far.rs, over the person's own login), Snooze through this
/// machine's service; what cannot be grouped from here (streamed, an older agent) is counted out with its reason. Export, Restart, Close and
/// side by side act on this machine's tabs alone, counted against them all and said under the items, or are dim with "on host-b: only on
/// its own machine" where there is no tab of this machine (plans' B4: they end, move or read whole another machine's processes).
#[allow(
    clippy::too_many_arguments,
    reason = "menu's seven and the other machines' sessions"
)]
pub fn menu_with(
    tabs: &[Tab],
    targets: &[&Tab],
    far: &[Far],
    clicked: Clicked,
    chosen: &[u32],
    looks: &Looks,
    r: &Reach,
    columns: usize,
) -> Menu {
    menu_there(tabs, targets, far, &[], clicked, chosen, looks, r, columns)
}

/// The same where a group's name was clicked whose group has tabs on other machines too (`there`, far.rs: one name on two machines is one
/// group): counted in its title, each machine's line under its own items, and Take out of the group takes them out there too (`out-group`), as
/// Rename… renames them (`rename_everywhere`).
#[allow(
    clippy::too_many_arguments,
    reason = "menu_with's and the group's tabs on other machines"
)]
pub fn menu_there(
    tabs: &[Tab],
    targets: &[&Tab],
    far: &[Far],
    there: &[far::There],
    clicked: Clicked,
    chosen: &[u32],
    looks: &Looks,
    r: &Reach,
    columns: usize,
) -> Menu {
    let of_one = far.is_empty() && of_group(targets, clicked).is_some();
    let there = if of_one { there } else { &[] };
    let there_tabs: usize = there.iter().map(|t| t.keys.len()).sum();
    let title = match of_group(targets, clicked) {
        Some(name) if there_tabs > 0 => {
            let n = (targets.len() + there_tabs) as u64;
            let count = text::TABS_PIECE.fill(n, &[&n]).to_string();
            text::GROUP_TITLE.fill(&[&name, &count]).to_string()
        }
        _ => title_with(tabs, targets, far, clicked),
    };
    let all = targets.len() + far.len();
    let ids: Vec<u32> = targets.iter().map(|t| t.id).collect();
    let grouped: Vec<u32> = targets
        .iter()
        .filter(|t| t.group.is_some())
        .map(|t| t.id)
        .collect();
    let mut entries = match of_group(targets, clicked).filter(|_| far.is_empty()) {
        Some(name) => group_items(r, name, &ids, chosen, looks, columns),
        None => Vec::new(),
    };
    // machine first, as the selection's other machines' sessions below
    for t in there {
        let n = t.keys.len() as u64;
        let tabs = text::TABS_PIECE.fill(n, &[&n]).to_string();
        entries.push(Entry::Said {
            mark: None,
            text: text::REMOTE_TITLE.fill(&[&t.label, &tabs]).to_string(),
            ink: Some(theme::text()),
        });
    }
    if !there.is_empty() {
        entries.push(Entry::Line);
    }
    // machine first, as the panel's questions list another machine's rows
    if !far.is_empty() && !(targets.is_empty() && far.len() == 1) {
        for f in far.iter().take(FAR_LINES) {
            entries.push(Entry::Said {
                mark: None,
                text: f.line(),
                ink: Some(theme::text()),
            });
        }
        if far.len() > FAR_LINES {
            entries.push(Entry::Said {
                mark: None,
                text: format!("+{}", far.len() - FAR_LINES),
                ink: None,
            });
        }
        entries.push(Entry::Line);
    }
    if let ([a, b], []) = (targets, far) {
        // the bar orders by group first: two tabs of different groups cannot trade places, and the item says so
        let one_group = a.group == b.group;
        let label = if one_group {
            &text::SWAP_TWO
        } else {
            &text::SWAP_NOT_ONE_GROUP
        };
        entries.push(Entry::Item {
            label: label.get().to_owned(),
            key: "w",
            run: r.run(&["swap"], &ids),
            grey: !one_group,
            unbuilt: false,
        });
    }
    match side::rule(targets, far.len()) {
        side::Rule::Absent => {}
        side::Rule::Joins(own) => {
            let own: Vec<u32> = own.iter().map(|t| t.id).collect();
            entries.push(item(
                counted(text::SIDE_BY_SIDE.get(), own.len(), all),
                SIDE_KEY,
                r.run(&["side"], &own),
            ));
        }
        side::Rule::Dim(why) => entries.push(Entry::Item {
            label: format!("{} · {why}", text::SIDE_BY_SIDE.get()),
            key: SIDE_KEY,
            run: TmuxLine::default(),
            grey: true,
            unbuilt: false,
        }),
    }
    let groups = whole(tabs, targets);
    if groups.len() > 1 {
        let of_them: Vec<u32> = targets
            .iter()
            .filter(|t| t.group.as_deref().is_some_and(|g| groups.contains(&g)))
            .map(|t| t.id)
            .collect();
        let asks = text::JOIN_PROMPT.fill(&[&groups.len()]).to_string();
        entries.push(item(
            counted(text::JOIN_GROUPS.get(), of_them.len(), all),
            "i",
            prompt(r, &asks, "named", &of_them, of_them.first().copied()),
        ));
        // one window of each that is open
        let open: Vec<u32> = groups
            .iter()
            .filter(|g| !looks.of(g).folded)
            .filter_map(|g| targets.iter().find(|t| t.group.as_deref() == Some(g)))
            .map(|t| t.id)
            .collect();
        if !open.is_empty() {
            entries.push(item(
                counted(text::FOLD_GROUPS.get(), open.len(), groups.len()),
                "f",
                r.run(&["fold-each"], &open),
            ));
        }
    }
    // other machines' sessions by their keys, grouped there through far_group (plans' B4); what cannot be is counted out
    let groupable: Vec<&str> = far
        .iter()
        .filter(|f| f.out.is_none())
        .map(|f| f.key.as_str())
        .collect();
    if ids.is_empty() && groupable.is_empty() {
        entries.push(dim(text::PUT_IN_GROUP.get(), &far_out_why(far), "p"));
    } else {
        entries.push(item(
            counted(text::PUT_IN_GROUP.get(), ids.len() + groupable.len(), all),
            "p",
            r.run_far(&["add-menu", r.session, r.x], &ids, &groupable),
        ));
    }
    let far_grouped: Vec<&str> = far
        .iter()
        .filter(|f| f.out.is_none() && f.group.is_some())
        .map(|f| f.key.as_str())
        .collect();
    if there_tabs > 0
        && let Some(name) = of_group(targets, clicked)
    {
        // by its name: by the time it is chosen a member may be in another group
        entries.push(item(
            text::TAKE_OUT.get().to_owned(),
            "o",
            r.run(&["out-group", name], &[]),
        ));
    } else if !grouped.is_empty() || !far_grouped.is_empty() {
        entries.push(item(
            counted(text::TAKE_OUT.get(), grouped.len() + far_grouped.len(), all),
            "o",
            r.run_far(&["out"], &grouped, &far_grouped),
        ));
    }
    let done: Vec<u32> = targets
        .iter()
        .filter(|t| holds(Verb::Seen, t))
        .map(|t| t.id)
        .collect();
    let seen = daneel_i18n::rowmenu::MARK_SEEN.get();
    // another machine's by its agent's `seen`, over the person's own login (far.rs): never a streamed one's, whose agent keeps nothing
    let far_done: Vec<&str> = far
        .iter()
        .filter(|f| f.state == "done" && f.out != Some(crate::far_group::STREAMED))
        .map(|f| f.key.as_str())
        .collect();
    if !done.is_empty() || !far_done.is_empty() {
        entries.push(item(
            counted(seen, done.len() + far_done.len(), all),
            "x",
            r.run_far(&["seen"], &done, &far_done),
        ));
    } else if far.iter().any(|f| f.state == "done") {
        entries.push(dim(seen, &far_out_why(far), "x"));
    }
    // as a tab's Snooze, which is greyed where it does not ask; another machine's too: this machine's service keeps the list
    let asking: Vec<u32> = targets
        .iter()
        .filter(|t| holds(Verb::Snooze, t))
        .map(|t| t.id)
        .collect();
    let far_asking: Vec<&str> = far
        .iter()
        .filter(|f| f.state == "ask" && !f.snoozed)
        .map(|f| f.key.as_str())
        .collect();
    if !asking.is_empty() || !far_asking.is_empty() {
        let label = text::SNOOZE_TABS.fill(&[&r.snooze]).to_string();
        entries.push(item(
            counted(&label, asking.len() + far_asking.len(), all),
            "z",
            r.run_far(&["snooze"], &asking, &far_asking),
        ));
    }
    if ids.is_empty() {
        entries.push(dim(
            daneel_i18n::rowmenu::EXPORT_AS.get(),
            &only_there(far),
            "e",
        ));
    } else {
        entries.push(item(
            counted(daneel_i18n::rowmenu::EXPORT_AS.get(), ids.len(), all),
            "e",
            r.run(&["export-menu", r.session, r.x], &ids),
        ));
    }
    // a view's tab has no Respawn
    let local = targets.iter().filter(|t| t.machine.is_empty()).count();
    // no ids on these two: the question reads them anew and counts what it finds, and tmux's one command list is what bounds the menu
    let member = format!("@{}", ids.first().copied().unwrap_or_default());
    let of_one = of_group(targets, clicked).is_some();
    let ask = |what| {
        let mut words = vec!["ask", what, r.session, r.x];
        if of_one {
            words.push(&member);
        }
        // Close… may reach other machines: the person's job, placed as the menu's by the service
        if what == "close" {
            r.run_person(&words)
        } else {
            r.run(&words, &[])
        }
    };
    entries.push(Entry::Line);
    if local > 0 {
        entries.push(item(
            counted(text::RESTART_TABS.get(), local, all),
            "R",
            ask("restart"),
        ));
    } else if ids.is_empty() {
        entries.push(dim(text::RESTART_TABS.get(), &only_there(far), "R"));
    }
    // Close… reaches the other machines' sessions too, in the one question (close.rs); what cannot be closed from here is said there
    entries.push(item(text::CLOSE_TABS.get().to_owned(), "X", ask("close")));
    if !far.is_empty() && !ids.is_empty() {
        entries.push(Entry::Said {
            mark: None,
            text: text::FAR_LEFT_OUT.get().to_owned(),
            ink: None,
        });
    }
    if !chosen.is_empty() || !far.is_empty() {
        entries.push(Entry::Line);
        entries.push(item(
            text::END_SELECTION.get().to_owned(),
            "d",
            r.run(&["end"], &[]),
        ));
    }
    Menu { title, entries }
}

/// Put in group ▸: a line a group that would take one of them, as many as `rows` of room hold (a menu that does not fit is not drawn at
/// all), then the new group, which always has its line.
pub fn add_menu(tabs: &[Tab], targets: &[&Tab], rows: usize, r: &Reach) -> Menu {
    add_menu_with(tabs, targets, &[], &[], rows, r)
}

/// The same with other machines' sessions (`far`) among them, and the groups that only other machines have (`elsewhere`: a name and a
/// member's key, which the verb reads the name back by). Where some cannot be grouped from here a line says `2 of 3: why` first, and a
/// remote session whose window holds more panes says they go along (a group is a window's, L2).
pub fn add_menu_with(
    tabs: &[Tab],
    targets: &[&Tab],
    far: &[Far],
    elsewhere: &[(&str, &str)],
    rows: usize,
    r: &Reach,
) -> Menu {
    const KEYS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
    // one tab by its name, several by their number: the first menu said what they are
    let what = match (targets, far) {
        ([one], []) => one.name.clone(),
        ([], [one]) => one.line(),
        _ => {
            let n = (targets.len() + far.len()) as u64;
            text::TABS_PIECE.fill(n, &[&n]).to_string()
        }
    };
    let groupable: Vec<&Far> = far.iter().filter(|f| f.out.is_none()).collect();
    let can = targets.len() + groupable.len();
    let mut entries: Vec<Entry> = Vec::new();
    if groupable.len() < far.len() {
        entries.push(Entry::Said {
            mark: None,
            text: text::SOME_OF_WHY
                .fill(&[&can, &(targets.len() + far.len()), &far_out_why(far)])
                .to_string(),
            ink: None,
        });
    }
    for f in groupable.iter().filter(|f| f.others > 0).take(2) {
        entries.push(Entry::Said {
            mark: None,
            text: text::ALONG.fill(&[&f.line(), &f.others]).to_string(),
            ink: None,
        });
    }
    let said = entries.len();
    // this machine's groups by one of their windows, then the others' by one of their sessions; each with the targets not in it
    let mut names: Vec<(&str, String)> = Vec::new();
    for t in tabs {
        if let Some(name) = t.group.as_deref()
            && !names.iter().any(|g| g.0 == name)
        {
            names.push((name, format!("@{}", t.id)));
        }
    }
    for &(name, member) in elsewhere {
        if !names.iter().any(|g| g.0 == name) {
            names.push((name, member.to_owned()));
        }
    }
    let room = rows.saturating_sub(1 + said);
    let mut n = 0;
    for (name, member) in &names {
        if n == room {
            break;
        }
        let ids: Vec<u32> = targets
            .iter()
            .filter(|t| t.group.as_deref() != Some(name))
            .map(|t| t.id)
            .collect();
        let keys: Vec<&str> = groupable
            .iter()
            .filter(|f| f.group.as_deref() != Some(name))
            .map(|f| f.key.as_str())
            .collect();
        if ids.is_empty() && keys.is_empty() {
            continue;
        }
        entries.push(item(
            // no ▸: none opens a submenu (a name that begins with `-` is kept from tmux's grey by argv_for)
            counted(name, ids.len() + keys.len(), can),
            KEYS.get(n).copied().unwrap_or(""),
            r.run_far(&["add", member], &ids, &keys),
        ));
        n += 1;
    }
    if entries.len() > said && entries.len() + 1 < rows {
        entries.push(Entry::Line);
    }
    let ids: Vec<u32> = targets.iter().map(|t| t.id).collect();
    let keys: Vec<&str> = groupable.iter().map(|f| f.key.as_str()).collect();
    let new = if can == 1 {
        &text::NEW_GROUP_THIS
    } else {
        &text::NEW_GROUP_THESE
    };
    let n = can as u64;
    let many = text::TABS_PIECE.fill(n, &[&n]).to_string();
    let asks = text::NEW_GROUP_PROMPT.fill(&[&many]).to_string();
    entries.push(item(
        new.get().to_owned(),
        "n",
        prompt_far(r, &asks, "named", &ids, &keys, None),
    ));
    Menu {
        title: text::PUT_TITLE.fill(&[&what]).to_string(),
        entries,
    }
}

/// Export as ▸ over several tabs: a format, a file of it for each in `export.dir` (`dir`, as shown), as a tab's own Export as ▸ makes one.
/// No Copy as Markdown: a clipboard holds one text.
pub fn export_menu(targets: &[&Tab], dir: &str, r: &Reach) -> Menu {
    let what = match targets {
        [one] => one.name.clone(),
        _ => {
            let n = targets.len() as u64;
            text::TABS_PIECE.fill(n, &[&n]).to_string()
        }
    };
    let ids: Vec<u32> = targets.iter().map(|t| t.id).collect();
    use daneel_i18n::rowmenu as row;
    let mut entries: Vec<Entry> = [
        (&row::PLAIN_TEXT, "1", "txt"),
        (&row::MARKDOWN_TRANSCRIPT, "2", "md"),
        (&row::REBUILT_SCREEN, "3", "ansi"),
    ]
    .into_iter()
    .map(|(label, key, format)| {
        item(
            label.get().to_owned(),
            key,
            r.run(&["export", format], &ids),
        )
    })
    .collect();
    entries.push(Entry::Line);
    entries.push(Entry::Item {
        label: format!("{}{dir}", row::SAVED_TO.get()),
        key: "",
        run: TmuxLine::default(),
        grey: true,
        unbuilt: false,
    });
    Menu {
        title: text::EXPORT_TABS_TITLE.fill(&[&what]).to_string(),
        entries,
    }
}

/// A remote pill's Export as ▸ (`daneel bar-menu export-far X KEY`): the three formats over that session by its key, into export.dir.
pub fn open_export_far(
    config: &Config,
    client_name: &str,
    x: &str,
    key: &str,
    program: &str,
) -> Result<(), Error> {
    let Some((host, _, _)) = crate::remote::key_parts(key) else {
        return Err(Error::new(
            Code::Usage,
            "bar-menu export-far X HOST/SERVER/PANE",
        ));
    };
    let c = client(config, client_name)?;
    let label = config
        .enabled_hosts()
        .find(|h| h.name == host && !h.local)
        .map(|h| h.label().to_owned())
        .ok_or_else(|| {
            Error::new(
                Code::Usage,
                format!("no other machine {host:?} in the configuration"),
            )
        })?;
    let dir = crate::export::place_shown(config.open.export_dir.as_deref())
        .ok_or_else(|| Error::new(Code::Unknown, "HOME is not set"))?;
    let session = client_session(config, client_name)?;
    let r = Reach {
        program,
        session: &session,
        x,
        snooze: config.snooze_minutes,
    };
    use daneel_i18n::rowmenu as row;
    let mut entries: Vec<Entry> = [
        (&row::PLAIN_TEXT, "1", "txt"),
        (&row::MARKDOWN_TRANSCRIPT, "2", "md"),
        (&row::REBUILT_SCREEN, "3", "ansi"),
    ]
    .into_iter()
    .map(|(label, k, format)| {
        item(
            label.get().to_owned(),
            k,
            r.run_far(&["export", format], &[], &[key]),
        )
    })
    .collect();
    entries.push(Entry::Line);
    entries.push(Entry::Item {
        label: format!("{}{dir}", row::SAVED_TO.get()),
        key: "",
        run: TmuxLine::default(),
        grey: true,
        unbuilt: false,
    });
    let m = Menu {
        title: text::EXPORT_TABS_TITLE.fill(&[&label]).to_string(),
        entries,
    };
    show(config, m, &c, x, &[], 1, false)
}

/// The theme's colour of each slot, as the bar draws it.
pub fn slot_colour(slot: u8) -> u32 {
    match slot {
        1 => theme::group_1(),
        2 => theme::group_2(),
        3 => theme::group_3(),
        4 => theme::group_4(),
        5 => theme::group_5(),
        6 => theme::group_6(),
        7 => theme::group_7(),
        _ => theme::group_8(),
    }
}

/// Colour ▸ of the group `name`: a swatch a slot, each with the names of the groups that show it, this one's first. `shown`: each group's slot. The
/// items' labels are only places: `styled` writes the swatches into the argv, as a label is plain text to `Menu`.
pub fn colour_menu(name: &str, member: u32, rows: usize, r: &Reach) -> Menu {
    const KEYS: [&str; 9] = ["0", "1", "2", "3", "4", "5", "6", "7", "8"];
    let member = format!("@{member}");
    let entries = (1..=8u8)
        .chain([0])
        .take(rows.max(1))
        .map(|slot| {
            let label = if slot == 0 {
                text::COLOUR_AUTOMATIC.get().to_owned()
            } else {
                place(slot)
            };
            let n = slot.to_string();
            item(
                label,
                KEYS[usize::from(slot)],
                r.run(&["colour", &member, &n], &[]),
            )
        })
        .collect();
    Menu {
        title: text::COLOUR_TITLE.fill(&[&name]).to_string(),
        entries,
    }
}

fn place(slot: u8) -> String {
    format!("swatch {slot}")
}

/// The swatches in place of `colour_menu`'s labels. `shown`: the groups and the slot each shows. A line's names are cut to what `width`
/// columns (the client's) hold: a menu wider than its client is not drawn at all.
pub fn styled(argv: &mut [String], name: &str, shown: &[(&str, u8)], width: usize) {
    // the borders and their blanks, the key, the blocks and their blank
    let room = width.saturating_sub(AROUND_NAMES).max(4);
    for slot in 1..=8u8 {
        let place = place(slot);
        let Some(label) = argv.iter_mut().find(|a| **a == place) else {
            continue;
        };
        let mut s = format!(
            "#[fg=#{:06x}]■■■■#[fg=#{:06x}]",
            slot_colour(slot),
            theme::text()
        );
        let mine = shown.iter().filter(|g| g.1 == slot && g.0 == name);
        let others = shown.iter().filter(|g| g.1 == slot && g.0 != name);
        let mut left = room;
        // a group's name holds no `#` (group::name_ok), so nothing of it is a format
        for user in mine.chain(others).map(|g| g.0) {
            let columns = daneel_term::columns(user) + 1;
            s.push(' ');
            if columns > left {
                s.push('…');
                break;
            }
            s.push_str(user);
            left -= columns;
        }
        // a name may end in `;`, which tmux takes for the end of a command
        *label = last_arg(&s).into_owned();
    }
}

fn tmux(config: &Config, args: &[&str]) -> Result<String, Error> {
    local_tmux(config, args, DEADLINE)
        .ok_or_else(|| Error::new(Code::Unknown, "tmux did not answer"))
}

/// The drawn tabs of the session, in the bar's order.
fn read(config: &Config, session: &str) -> Result<Vec<Tab>, Error> {
    // the name last: it is the only field that may hold the `|`
    let format = concat!(
        "#{window_id}|#{window_index}|#{@daneel_gi}|#{?#{@daneel_host},#{@daneel_gline},1}|#{@daneel_host}|#{E:@daneel_tab_state}|#{window_panes}|#{window_linked_sessions}|",
        "#{?#{&&:#{@daneel_host},#{&&:#{m:* view #{@daneel_host} *,#{pane_start_command}},#{m:*|*,#{pane_title}}}},",
        "#{s/^[^|]*[|]//;s/[|][0-9]* [^|]*$//:pane_title},#{window_name}}"
    );
    let listed = tmux(config, &["list-windows", "-t", session, "-F", format])?;
    let mut tabs: Vec<Tab> = listed.lines().filter_map(row).collect();
    let ids: Vec<String> = tabs.iter().map(|t| format!("@{}", t.id)).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut groups = group::own_groups(config, &ids)?;
    for (tab, id) in tabs.iter_mut().zip(&ids) {
        tab.group = groups.remove(*id);
    }
    // a view's own session (another machine viewing a tab, agent/daneel-agent) counts in window_linked_sessions too: read again, where any
    // says more than one, which sessions those are
    // a failed read keeps the first reading (linked, the safe side): the menu still opens (audit N6)
    if tabs.iter().any(|t| t.linked)
        && let Ok(held) = side::linked(config, session)
    {
        for t in &mut tabs {
            t.linked = t.linked && held.contains(&t.id);
        }
    }
    tabs.sort_by_key(|t| (t.gi.map_or(0, |g| g.saturating_add(1)), t.index));
    Ok(tabs)
}

/// One line of `read`'s list; none where the bar leaves the tab out.
fn row(line: &str) -> Option<Tab> {
    let mut f = line.splitn(9, '|');
    let id = f.next()?.strip_prefix('@')?.parse().ok()?;
    let index = f.next()?.parse().ok()?;
    let gi = f.next()?.parse().ok();
    if f.next()?.is_empty() {
        return None;
    }
    Some(Tab {
        id,
        index,
        gi,
        group: None,
        machine: f.next()?.to_owned(),
        state: f.next()?.to_owned(),
        panes: f.next()?.parse().ok()?,
        linked: f.next()?.parse::<u32>().ok()? > 1,
        name: f.next()?.to_owned(),
    })
}

/// `@N` out of `@N` or `$S:@N`.
fn number(window: &str) -> Option<u32> {
    let id = window.rsplit(':').next()?;
    id.strip_prefix('@')?.parse().ok()
}

struct Client<'a> {
    name: &'a str,
    pane: String,
    height: u32,
    width: usize,
    top_bar: bool,
}

fn client<'a>(config: &Config, name: &'a str) -> Result<Client<'a>, Error> {
    let format = "#{window_height} #{client_height} #{status} #{pane_id} #{client_width} #{window_width} #{status-position}";
    let got = tmux(config, &["display-message", "-p", "-c", name, format])?;
    let mut f = got.trim_end().split(' ');
    let height = room(f.next(), f.next(), f.next());
    let pane = f
        .next()
        .filter(|p| p.starts_with('%'))
        .ok_or_else(|| Error::new(Code::PaneGone, "that client is gone"))?
        .to_owned();
    let width: usize = f.next().and_then(|w| w.parse().ok()).unwrap_or(80);
    // tmux draws a menu in the window, which may be narrower than the client (3.8)
    let window = f.next().and_then(|w| w.parse().ok()).unwrap_or(width);
    let width = width.min(window);
    let top_bar = f.next() == Some("top");
    Ok(Client {
        name,
        pane,
        height,
        width,
        top_bar,
    })
}

/// A group's own items that are elsewhere too, in the order a short room takes them: Fold (a click on its name), Select its tabs (a Ctrl+click
/// there), Colour ▸ (`daneel group colour`).
const ELSEWHERE: [&str; 3] = ["f", "s", "c"];
/// Close…'s key: the one item that a short room never takes.
const CLOSE_KEY: &str = "X";
/// Show side by side in one tab's key.
const SIDE_KEY: &str = "v";
/// Show side by side, Export as ▸ and Snooze, which a short room takes after `elsewhere` and before the bottom: they stand above Restart… and
/// End the selection, which keep their places in a short room as they did before these came. Side by side first: the rest of a short room is
/// then as it was before it came.
const SHORT_FIRST: [&str; 3] = [SIDE_KEY, "e", "z"];

/// The entries as `rows` rows of room hold them: the rules go first, then the `elsewhere` items one by one, then `SHORT_FIRST`'s, then what tmux's own cut would take,
/// from the bottom up, Close… excepted. A menu taller than its room is drawn over the bar, cut and without its bottom border, and one taller than
/// its client not at all (measured on 3.8a at 80x20 with 12 status lines: room 8, 6 items whole, 7 cut).
fn fit(entries: &mut Vec<Entry>, rows: usize, elsewhere: &[&str]) {
    if entries.len() <= rows {
        return;
    }
    entries.retain(|e| !matches!(e, Entry::Line));
    for k in elsewhere.iter().chain(&SHORT_FIRST) {
        if entries.len() <= rows {
            return;
        }
        entries.retain(|e| !matches!(e, Entry::Item { key, .. } if key == k));
    }
    while entries.len() > rows {
        let Some(last) = entries
            .iter()
            .rposition(|e| !matches!(e, Entry::Item { key, .. } if *key == CLOSE_KEY))
        else {
            return;
        };
        entries.remove(last);
    }
}

fn show(
    config: &Config,
    mut m: Menu,
    c: &Client,
    x: &str,
    elsewhere: &[&str],
    tabs: usize,
    group: bool,
) -> Result<(), Error> {
    // its border takes two rows
    fit(
        &mut m.entries,
        c.height.saturating_sub(2) as usize,
        elsewhere,
    );
    let mut argv = m.argv_for(c.name, x, &c.pane, c.height);
    // measured as tmux gets it (run takes the -O away too: twice is harmless)
    on_release(&mut argv);
    if let Some(why) = too_long(&argv, tabs, group) {
        return Err(Error::new(Code::Usage, why));
    }
    run(config, argv)
}

/// A menu tmux would refuse as "command too long" (bar.rs ARGV_MAX and ARGV_WORDS, measured on 3.8a): said as what the person did, which
/// was choosing that many tabs, or a click on a group that holds them, which nobody chose (research, read: about 230 chosen tabs got
/// tmux's words).
fn too_long(argv: &[String], tabs: usize, group: bool) -> Option<String> {
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    (crate::bar::cost(&words) > crate::bar::ARGV_MAX || words.len() > crate::bar::ARGV_WORDS).then(
        || {
            if group {
                format!("too many tabs in this group for one menu ({tabs})")
            } else {
                format!("too many tabs chosen for one menu ({tabs}): choose fewer")
            }
        },
    )
}

/// These menus are opened by a program, with no button down, and several of their items open another menu: they take their items as the
/// button comes up, not as it goes down. So no `-O` (`argv_for`): with it an item is taken on the press, and the release of that click met the
/// next menu, which closed, or chose what was under the pointer (measured on 3.8a: tabs went into a group that nobody picked). 3.8a takes a
/// motion with no button for a highlight only (menu.c), which is what `-O` was for on 3.7b. A submenu of the tab menu (`x` = `W`) too: that
/// menu takes its items at the release (bar.nix), so this one opens with no button down.
fn on_release(argv: &mut Vec<String>) {
    if argv.get(1).is_some_and(|a| a == "-O") {
        argv.remove(1);
    }
}

fn run(config: &Config, mut argv: Vec<String>) -> Result<(), Error> {
    on_release(&mut argv);
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    local_tmux_opened(config, &args, Duration::from_millis(200))
        .map_err(|e| Error::new(Code::Unknown, format!("tmux did not open the menu: {e}")))
}

/// Opens the menu of what was right-clicked. `what`: `tabs @N` or `group gN`; nothing where there is nothing of it left. `runtime`: where the
/// service answers, for the other machines' sessions of a selection.
#[allow(
    clippy::too_many_arguments,
    reason = "the words of `daneel bar-menu tabs|group`, and where the service answers"
)]
pub fn open(
    config: &Config,
    client_name: &str,
    session: &str,
    what: &str,
    on: &str,
    x: &str,
    program: &str,
    runtime: Option<&std::path::Path>,
) -> Result<(), Error> {
    let bad = || {
        Error::new(
            Code::Usage,
            "bar-menu tabs SESSION @WINDOW X, bar-menu group SESSION gN X",
        )
    };
    let clicked = match what {
        "tabs" => number(on).map(Clicked::Tab),
        "group" => on
            .strip_prefix('g')
            .and_then(|n| n.parse().ok())
            .map(Clicked::Group),
        _ => None,
    }
    .ok_or_else(bad)?;
    open_at(config, client_name, session, clicked, x, program, runtime)
}

/// The selection's menu from a right click on a remote pill that the client has chosen (`daneel menu remote`), in the client's session.
pub fn open_remote(
    config: &Config,
    client_name: &str,
    x: &str,
    program: &str,
    runtime: Option<&std::path::Path>,
) -> Result<(), Error> {
    let session = client_session(config, client_name)?;
    open_at(
        config,
        client_name,
        &session,
        Clicked::Remote,
        x,
        program,
        runtime,
    )
}

/// The chosen other machines' sessions, machine first, as the service has them (`hosts`, none where it does not answer: then by key alone).
/// A session that the service has no more is left out: nothing draws it.
pub fn far_of(
    config: &Config,
    keys: &[String],
    hosts: Option<&[crate::panel::HostPanes]>,
) -> Vec<Far> {
    let mut out = Vec::with_capacity(keys.len());
    for key in keys {
        let Some((host, server, pane)) = crate::remote::key_parts(key) else {
            continue;
        };
        let Some(conf) = config.enabled_hosts().find(|h| h.name == host && !h.local) else {
            continue;
        };
        let mut far = Far {
            key: key.clone(),
            label: conf.label().to_owned(),
            named: String::new(),
            state: String::new(),
            snoozed: false,
            group: None,
            others: 0,
            out: far::counted_out(conf, hosts),
        };
        if let Some(hosts) = hosts {
            let row = hosts.iter().find(|h| h.name == host).and_then(|h| {
                let same = h
                    .server
                    .as_ref()
                    .is_none_or(|s| format!("{}-{}", s.pid, s.start_time) == server);
                h.panes
                    .iter()
                    .find(|p| same && p.pane_id == i64::from(pane))
            });
            let Some(row) = row else { continue };
            far.group.clone_from(&row.group);
            // its window's other panes as the service lists them, each once (a session group lists a pane in each of its sessions)
            if let Some(h) = hosts.iter().find(|h| h.name == host) {
                let mut others: Vec<i64> = h
                    .panes
                    .iter()
                    .filter(|p| {
                        p.session == row.session
                            && p.window == row.window
                            && p.pane_id != row.pane_id
                    })
                    .map(|p| p.pane_id)
                    .collect();
                others.sort_unstable();
                others.dedup();
                far.others = others.len();
            }
            use daneel_core::state::AgentState as S;
            far.named = format!("{}:{} {}", row.session, row.window, row.window_name);
            far.state = match row.state {
                Some(S::Blocked(_)) => "ask",
                Some(S::Done) => "done",
                Some(S::Error) => "error",
                Some(S::Working) => "busy",
                _ => "",
            }
            .to_owned();
            far.snoozed = row.snoozed > 0;
        }
        out.push(far);
    }
    out
}

fn open_at(
    config: &Config,
    client_name: &str,
    session: &str,
    clicked: Clicked,
    x: &str,
    program: &str,
    runtime: Option<&std::path::Path>,
) -> Result<(), Error> {
    let c = client(config, client_name)?;
    let tabs = read(config, session)?;
    let (chosen, keys) = select::chosen_both(client_name, session)?;
    let chosen: Vec<u32> = chosen.iter().filter_map(|w| number(w)).collect();
    // the far sessions that still check out, not the raw keys: a stale key with a wholly chosen group made a right click on the group's name
    // the selection's menu (audit)
    let far = if keys.is_empty() {
        Vec::new()
    } else {
        let hosts = runtime.and_then(|r| match crate::panel_now(config, r) {
            crate::panel::Answer::Hosts(h) => Some(h),
            _ => None,
        });
        far_of(config, &keys, hosts.as_deref())
    };
    let n = far.len();
    let selection = of_selection(&tabs, &chosen, n, clicked);
    let far = if selection { far } else { Vec::new() };
    let targets = acts_on_with(&tabs, &chosen, n, clicked);
    if targets.is_empty() && far.is_empty() {
        return Ok(());
    }
    let r = Reach {
        program,
        session,
        x,
        snooze: config.snooze_minutes,
    };
    // a group's tabs on other machines, as the service lists them: only where the configuration has another machine
    let there = match of_group(&targets, clicked).filter(|_| far.is_empty()) {
        Some(name) if config.enabled_hosts().any(|h| !h.local) => far_hosts(config, runtime)
            .map(|h| far::there(config, &h, name))
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let m = menu_there(
        &tabs,
        &targets,
        &far,
        &there,
        clicked,
        &chosen,
        &group::looks(),
        &r,
        c.width,
    );
    let group = far.is_empty() && of_group(&targets, clicked).is_some();
    let elsewhere: &[&str] = if group { &ELSEWHERE } else { &[] };
    show(
        config,
        m,
        &c,
        x,
        elsewhere,
        targets.len() + far.len(),
        group,
    )
}

/// The service's answer, for what other machines' sessions are (`far_of`, far.rs): none where it gives none.
pub fn far_hosts(
    config: &Config,
    runtime: Option<&std::path::Path>,
) -> Option<Vec<crate::panel::HostPanes>> {
    runtime.and_then(|r| match crate::panel_now(config, r) {
        crate::panel::Answer::Hosts(h) => Some(h),
        _ => None,
    })
}

/// The groups of other machines' sessions as the service has them, each once with one member's key (`HOST/SERVER/PANE`), in the hosts'
/// order: what Put in group ▸ offers beside this machine's.
pub fn far_groups(config: &Config, hosts: &[crate::panel::HostPanes]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for h in hosts {
        let (Some(s), true) = (
            h.server,
            config.enabled_hosts().any(|c| c.name == h.name && !c.local),
        ) else {
            continue;
        };
        for p in &h.panes {
            if let Some(g) = p.group.as_deref().filter(|g| group::name_ok(g))
                && !out.iter().any(|o| o.0 == g)
            {
                out.push((
                    g.to_owned(),
                    format!("{}/{}-{}/{}", h.name, s.pid, s.start_time, p.pane_id),
                ));
            }
        }
    }
    out
}

/// The session the client looks at, `$N`.
pub fn client_session(config: &Config, client_name: &str) -> Result<String, Error> {
    let session = tmux(
        config,
        &["display-message", "-p", "-c", client_name, "#{session_id}"],
    )?;
    let session = session.trim_end();
    if !session
        .strip_prefix('$')
        .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(Error::new(Code::PaneGone, "that client is gone"));
    }
    Ok(session.to_owned())
}

/// The Put in group ▸ submenu over those windows, other machines' sessions among them by their keys; `session` `=`: the client's (a
/// remote pill's menu, which knows none; not `-`, which the arguments refuse as an option).
pub fn open_add(
    config: &Config,
    client_name: &str,
    session: &str,
    x: &str,
    windows: &[&str],
    program: &str,
    runtime: Option<&std::path::Path>,
) -> Result<(), Error> {
    let c = client(config, client_name)?;
    let own;
    let session = if session == "=" {
        own = client_session(config, client_name)?;
        own.as_str()
    } else {
        session
    };
    let tabs = read(config, session)?;
    let ids: Vec<u32> = windows.iter().filter_map(|w| number(w)).collect();
    let targets: Vec<&Tab> = tabs.iter().filter(|t| ids.contains(&t.id)).collect();
    let keys: Vec<String> = windows
        .iter()
        .filter(|w| w.contains('/'))
        .map(|w| (*w).to_owned())
        .collect();
    let hosts = if keys.is_empty() {
        None
    } else {
        far_hosts(config, runtime)
    };
    let far = if keys.is_empty() {
        Vec::new()
    } else {
        far_of(config, &keys, hosts.as_deref())
    };
    if targets.is_empty() && far.is_empty() {
        return Ok(());
    }
    let others = hosts
        .as_deref()
        .map(|h| far_groups(config, h))
        .unwrap_or_default();
    let elsewhere: Vec<(&str, &str)> = others
        .iter()
        .map(|(g, k)| (g.as_str(), k.as_str()))
        .collect();
    let r = Reach {
        program,
        session,
        x,
        snooze: config.snooze_minutes,
    };
    // its border takes two rows
    let rows = c.height.saturating_sub(2) as usize;
    show(
        config,
        add_menu_with(&tabs, &targets, &far, &elsewhere, rows, &r),
        &c,
        x,
        &[],
        targets.len() + far.len(),
        false,
    )
}

/// The Export as ▸ submenu over those windows.
pub fn open_export(
    config: &Config,
    client_name: &str,
    session: &str,
    x: &str,
    windows: &[&str],
    program: &str,
) -> Result<(), Error> {
    let c = client(config, client_name)?;
    let tabs = read(config, session)?;
    let ids: Vec<u32> = windows.iter().filter_map(|w| number(w)).collect();
    let targets: Vec<&Tab> = tabs.iter().filter(|t| ids.contains(&t.id)).collect();
    if targets.is_empty() {
        return Ok(());
    }
    let dir = crate::export::place_shown(config.open.export_dir.as_deref())
        .ok_or_else(|| Error::new(Code::Unknown, "HOME is not set"))?;
    let r = Reach {
        program,
        session,
        x,
        snooze: config.snooze_minutes,
    };
    let m = export_menu(&targets, &dir, &r);
    show(config, m, &c, x, &[], targets.len(), false)
}

/// A group's Rename… on a client of `EDITOR_COLUMNS` and more: the line editor of a tab's (`daneel bar-menu rename-group`) in a popup of one
/// line over the hosts line, as bar.nix `rename` opens it for a tab, and as there the client has a mark while it is open (` NAME^ID` in
/// DANEEL_RENAMES: toasts wait for it, bar.rs). One command list, as bar.nix's: display-popup -E holds what follows it until it closes (3.8a:
/// CMD_RETURN_WAIT), so this waits for it too, and goes on when the client goes (measured on 3.8a: after client-detached, whose hook takes the
/// mark out first). -y is a format to display-popup, and its bottom row: the client's height is its last line (3.8a cmd-display-menu.c).
pub fn open_rename(
    config: &Config,
    client_name: &str,
    member: &str,
    program: &str,
) -> Result<(), Error> {
    let id = number(member).ok_or_else(|| Error::new(Code::Usage, "bar-menu rename @WINDOW"))?;
    crate::select::checked(client_name)?;
    let member = format!("@{id}");
    let mark = format!("#{{?#{{{RENAMES}}},#{{{RENAMES}}}, }}{client_name}^{id} ");
    let unmark = unmarked(client_name);
    let line = ShellLine::new([program, "bar-menu", "rename-group", member.as_str()]);
    let panel = format!("bg=#{:06x}", theme::panel());
    let client = format!("DANEEL_CLIENT={client_name}");
    let line = line.into_arg();
    let argv = [
        "set-environment",
        "-ghF",
        RENAMES,
        &mark,
        ";",
        "display-popup",
        "-B",
        "-E",
        "-c",
        client_name,
        "-e",
        &client,
        "-x",
        "0",
        "-y",
        "#{client_height}",
        "-w",
        "100%",
        "-h",
        "1",
        "-s",
        &panel,
        &line,
        ";",
    ];
    let unmark = [
        "set-environment",
        "-ghF",
        RENAMES,
        &unmark,
        ";",
        "if-shell",
        "-F",
        UNMARKED,
        "set-environment -gu DANEEL_RENAMES",
    ];
    let argv = [&argv[..], &unmark[..]].concat();
    let open = local_tmux_opened_child(config, &argv, Duration::from_millis(200));
    let ended = match open {
        Ok(Some(mut child)) => match child.wait() {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(s.to_string()),
            Err(e) => Err(e.to_string()),
        },
        Ok(None) => Ok(()),
        Err(e) => Err(e),
    };
    // Again from here, whatever the end: a list that failed on the way, or whose tmux was killed, leaves the rest of it undone; after one that
    // ran it, taking out what is not there changes nothing.
    let _ = tmux(config, &unmark);
    if let Err(e) = ended {
        return Err(Error::new(
            Code::Unknown,
            format!("tmux did not open the popup: {e}"),
        ));
    }
    Ok(())
}

/// Nothing left of DANEEL_RENAMES but blanks: no variable. Where it had gone already (client-detached's hook, before this list goes on) the
/// write leaves it set and empty (measured on 3.8a), so not only the one blank it begins with.
const UNMARKED: &str = "#{==:#{s/ //:DANEEL_RENAMES},}";

/// DANEEL_RENAMES without the client's records, as a format the server evaluates against the value as it is then; a `.` in the name is only a
/// `.` (select.nix).
fn unmarked(client_name: &str) -> String {
    let name = client_name.replace('.', "[.]");
    format!("#{{s| {name}[@^][0-9]*||:{RENAMES}}}")
}

/// The Colour ▸ submenu of the group that `member` is in.
pub fn open_colours(
    config: &Config,
    client_name: &str,
    session: &str,
    x: &str,
    member: &str,
    program: &str,
) -> Result<(), Error> {
    let c = client(config, client_name)?;
    let tabs = read(config, session)?;
    let id = number(member);
    let Some((id, name)) = tabs
        .iter()
        .find(|t| Some(t.id) == id)
        .and_then(|t| Some((t.id, t.group.as_deref()?)))
    else {
        return Ok(());
    };
    let mut names: Vec<&str> = Vec::new();
    for g in tabs.iter().filter_map(|t| t.group.as_deref()) {
        if !names.contains(&g) {
            names.push(g);
        }
    }
    let kept = tmux(config, &["show-options", "-gqv", group::KEPT])?;
    let slots = group::slots(&names, &group::looks(), kept.trim_end_matches('\n'));
    let shown: Vec<(&str, u8)> = names.into_iter().zip(slots).collect();
    let r = Reach {
        program,
        session,
        x,
        snooze: config.snooze_minutes,
    };
    let rows = c.height.saturating_sub(2) as usize;
    let mut argv = colour_menu(name, id, rows, &r).argv_for(c.name, x, &c.pane, c.height);
    styled(&mut argv, name, &shown, c.width);
    run(config, argv)
}

/// `act` on each of those windows, whatever the ones before came to. Where one of several failed, the error says how many were done, how many
/// not, and why the first of those was not.
fn each(
    windows: &[&str],
    counted: &daneel_i18n::T,
    mut act: impl FnMut(&str) -> Result<(), Error>,
) -> Result<(), Error> {
    let got: Vec<Result<String, Error>> = windows
        .iter()
        .map(|w| act(bare(w)).map(|()| String::new()))
        .collect();
    summed(&got, counted).map(drop)
}

/// `@N` out of `$S:@N`.
fn bare(window: &str) -> &str {
    window.rsplit(':').next().unwrap_or(window)
}

/// How many of those came to something; where some did not, how many and why the first of those was not (one alone: its own error).
pub fn summed(got: &[Result<String, Error>], counted: &daneel_i18n::T) -> Result<usize, Error> {
    let done = got.iter().filter(|r| r.is_ok()).count();
    match got.iter().find_map(|r| r.as_ref().err()) {
        None => Ok(done),
        Some(e) if got.len() == 1 => Err(e.clone()),
        Some(e) => Err(Error::new(
            e.code,
            counted
                .fill(&[&done, &(got.len() - done), &e.message])
                .to_string(),
        )),
    }
}

/// Each of those tabs' asks off the queue for snooze.minutes, as a tab's Snooze does (`daneel snooze @N`): what came of each, in their order.
/// Another machine's session by its key (remote.rs `key`, from a selection's menu): this machine's service snoozes it as any other.
pub fn snooze_each(
    config: &Config,
    runtime: &std::path::Path,
    windows: &[&str],
) -> Vec<Result<String, Error>> {
    windows
        .iter()
        .map(|w| {
            if w.contains('/') {
                let (host, server, pane) = crate::remote::key_parts(w)
                    .filter(|(h, ..)| config.enabled_hosts().any(|c| c.name == *h && !c.local))
                    .ok_or_else(|| {
                        Error::new(Code::PaneGone, "not another machine's session any more")
                    })?;
                return crate::snooze(config, runtime, host, server, pane, config.snooze_minutes)
                    .map(|()| String::new());
            }
            let (name, server, pane) =
                crate::own::tab_pane(config, bare(w)).map_err(|m| Error::new(Code::PaneGone, m))?;
            crate::snooze(config, runtime, &name, &server, pane, config.snooze_minutes)
                .map(|()| String::new())
        })
        .collect()
}

/// Each of those tabs into a file of `format` in export.dir, as a tab's own Export as ▸ does (`daneel export @N`, export.redact as
/// configured): the file of each, or why not, in their order.
pub fn export_each(
    config: &Config,
    windows: &[&str],
    format: crate::export::Format,
) -> Vec<Result<String, Error>> {
    windows
        .iter()
        .map(|w| {
            // another machine's session by its key (a remote pill's Export as ▸): its history over the person's own login, as the panel's row
            let (name, server, pane) = match crate::remote::key_parts(w) {
                Some((h, s, p)) => (h.to_owned(), s.to_owned(), p),
                None => crate::own::tab_pane(config, bare(w))
                    .map_err(|m| Error::new(Code::PaneGone, m))?,
            };
            let host = config
                .enabled_hosts()
                .find(|h| h.name == name)
                .ok_or_else(|| {
                    Error::new(
                        Code::Usage,
                        format!("no host {name:?} in the configuration"),
                    )
                })?;
            let redact = config.open.redact_export;
            crate::export::save(config, host, &server, pane, format, redact)
                .map(|(path, _)| path.display().to_string())
        })
        .collect()
}

/// The menus' Snooze: what is said of it.
pub fn snooze(
    config: &Config,
    runtime: &std::path::Path,
    windows: &[&str],
) -> Result<String, Error> {
    let n = summed(&snooze_each(config, runtime, windows), &text::SNOOZED_SOME)?;
    Ok(text::SNOOZED_TABS
        .fill(&[&n, &config.snooze_minutes])
        .to_string())
}

/// The menus' Show side by side in one tab, over `$S:@N` of one session in the bar's order: what is said of it. The client's selection ends
/// where it held one of them.
pub fn side(config: &Config, client_name: &str, windows: &[&str]) -> Result<String, Error> {
    let bad = || {
        Error::new(
            Code::Usage,
            "bar-menu side $SESSION:@WINDOW…, of one session",
        )
    };
    let mut session = None;
    let mut ids = Vec::with_capacity(windows.len());
    for w in windows {
        let (s, _) = w.split_once(':').ok_or_else(bad)?;
        if !s
            .strip_prefix('$')
            .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
            || session.is_some_and(|o| o != s)
        {
            return Err(bad());
        }
        session = Some(s);
        ids.push(number(w).ok_or_else(bad)?);
    }
    let session = session.ok_or_else(bad)?;
    // read before their windows go: a closed one is in no selection. Ended where it held one of them, after a join that was partly done too
    let chosen = select::chosen(client_name, session).unwrap_or_default();
    let joined = side::join(config, session, &ids, true);
    end_selection(client_name, session, &ids, &chosen, joined.is_ok())?;
    joined.map(|j| j.said())
}

/// After a join: the client's selection ends where it held one of those tabs (`chosen`, read before); after a refusal only where one of those
/// is gone since (a pane that ended, a list that stopped on its way), as nothing else moved then.
pub fn end_selection(
    client_name: &str,
    session: &str,
    ids: &[u32],
    chosen: &[String],
    joined: bool,
) -> Result<(), Error> {
    let held: Vec<u32> = ids
        .iter()
        .copied()
        .filter(|id| chosen.iter().any(|c| number(c) == Some(*id)))
        .collect();
    if held.is_empty() {
        return Ok(());
    }
    if !joined {
        let now = select::chosen(client_name, session).unwrap_or_default();
        if held
            .iter()
            .all(|id| now.iter().any(|c| number(c) == Some(*id)))
        {
            return Ok(());
        }
    }
    select::clear(client_name)
}

/// The menus' Export as ▸: what is said of it.
pub fn export(config: &Config, format: &str, windows: &[&str]) -> Result<String, Error> {
    let format = crate::export::Format::parse(format)
        .ok_or_else(|| Error::new(Code::Usage, "bar-menu export txt|md|ansi WINDOW…"))?;
    let n = summed(&export_each(config, windows, format), &text::EXPORTED_SOME)?;
    let dir = crate::export::place_shown(config.open.export_dir.as_deref()).unwrap_or_default();
    let mut said = text::EXPORTED_TABS.fill(&[&n, &dir]).to_string();
    if config.open.redact_export {
        said.push_str(text::EXPORTED_READ.get());
    }
    Ok(said)
}

pub fn fold(config: &Config, members: &[&str], folded: bool) -> Result<(), Error> {
    each(members, &text::FOLD_SOME, |member| {
        group::fold(config, &group::name_of(config, member)?, folded)
    })
}

/// The tabs of the group that `member` is in, chosen: the group is found where it stands now.
pub fn select(
    config: &Config,
    client_name: &str,
    session: &str,
    member: &str,
) -> Result<(), Error> {
    let gone = || Error::new(Code::PaneGone, "that group is gone");
    number(member).ok_or_else(gone)?;
    let place = tmux(
        config,
        &["display-message", "-p", "-t", member, "#{@daneel_gi}"],
    )?;
    let place: u32 = place.trim().parse().map_err(|_| gone())?;
    select::clicked(
        select::How::One,
        client_name,
        session,
        &format!("g{place}"),
        "",
        &[],
    )?;
    // a click's binding redraws by itself (select.nix); this is no click
    select::redraw()
}

pub fn colour(config: &Config, member: &str, slot: &str) -> Result<(), Error> {
    group::colour(config, &group::name_of(config, member)?, slot)
}

/// Each of those tabs, done ones, seen, as a tab's own Mark seen: its name, or why not, in their order.
pub fn seen_each(config: &Config, windows: &[&str]) -> Vec<Result<String, Error>> {
    windows
        .iter()
        .map(|w| crate::own::seen_tab(config, bare(w)))
        .collect()
}

/// This machine's tabs (`$S:@N`) and other machines' sessions (keys, with a `/`) of a verb's words.
fn split<'a>(windows: &[&'a str]) -> (Vec<&'a str>, Vec<&'a str>) {
    windows.iter().partition(|w| !w.contains('/'))
}

/// Where other machines' sessions were in it, the whole operation said in one toast (far.rs `said`): told as done where all were, else
/// returned as the error that the menu's caller tells. Where none were, this machine's part as it came.
fn far_said(
    config: &Config,
    client: &str,
    what: &str,
    n: usize,
    here: Result<(), Error>,
    far: &[far::One],
) -> Result<(), Error> {
    if far.is_empty() {
        return here;
    }
    let code = here.as_ref().err().map(|e| e.code);
    let part = far::Here {
        done: if here.is_ok() { n } else { 0 },
        all: n,
        why: here.err().map(|e| e.message),
    };
    let (all, said) = far::said(what, &part, far);
    if all {
        crate::own::tell(config, client, crate::toast::Kind::Result, "group", &said);
        Ok(())
    } else {
        Err(Error::new(code.unwrap_or(Code::Unknown), said))
    }
}

/// Those tabs, done ones, seen; other machines' by their agents' `seen` (far.rs).
pub fn seen(config: &Config, client: &str, windows: &[&str]) -> Result<(), Error> {
    let (here, keys) = split(windows);
    let far = far::seen(config, &keys);
    let n = here.len();
    let mine = if here.is_empty() {
        Ok(())
    } else {
        summed(&seen_each(config, &here), &text::SEEN_SOME).map(drop)
    };
    far_said(config, client, text::FAR_SEEN.get(), n, mine, &far)
}

/// The group a member names: a window of this machine (`@N`, read here), or another machine's session (its key), as the service has it.
fn member_group(
    config: &Config,
    member: &str,
    hosts: Option<&[crate::panel::HostPanes]>,
) -> Result<String, Error> {
    if !member.contains('/') {
        return group::name_of(config, member);
    }
    let gone = || Error::new(Code::PaneGone, "that group is gone");
    let (host, server, pane) = crate::remote::key_parts(member).ok_or_else(gone)?;
    hosts
        .unwrap_or_default()
        .iter()
        .filter(|h| h.name == host)
        .filter(|h| {
            h.server
                .is_some_and(|s| format!("{}-{}", s.pid, s.start_time) == server)
        })
        .flat_map(|h| &h.panes)
        .find(|p| p.pane_id == i64::from(pane))
        .and_then(|p| p.group.clone())
        .filter(|g| group::name_ok(g))
        .ok_or_else(gone)
}

/// `name` on this machine's tabs and other machines' sessions alike.
fn put(
    config: &Config,
    client: &str,
    hosts: Option<&[crate::panel::HostPanes]>,
    name: &str,
    windows: &[&str],
) -> Result<(), Error> {
    let (here, keys) = split(windows);
    let far = if keys.is_empty() {
        Vec::new()
    } else {
        far::group(config, hosts, crate::far_group::Op::Set, &keys, Some(name))
    };
    let mine = if here.is_empty() {
        Ok(())
    } else {
        group::set(config, name, &here)
    };
    let what = text::FAR_PUT.fill(&[&name]).to_string();
    far_said(config, client, &what, here.len(), mine, &far)
}

/// Into the group that `member` is in: read here, or another machine's (its key) as the service has it.
pub fn add(
    config: &Config,
    client: &str,
    runtime: Option<&std::path::Path>,
    member: &str,
    windows: &[&str],
) -> Result<(), Error> {
    if windows.is_empty() {
        return Err(Error::new(Code::Usage, "bar-menu add @MEMBER WINDOW…"));
    }
    let hosts = (member.contains('/') || windows.iter().any(|w| w.contains('/')))
        .then(|| far_hosts(config, runtime))
        .flatten();
    let name = member_group(config, member, hosts.as_deref())?;
    put(config, client, hosts.as_deref(), &name, windows)
}

/// A remote pill dropped (drag.nix farDrop): on a group's name (`gN`, its place on the bar) it goes into that group on its machine, the
/// selection with it where it is chosen (this machine's tabs as `add` takes them, the others' by their keys); anywhere else (`none`) nothing
/// moves, and the client is told that remote tabs keep their machine's order. `id` is its I, read back and checked as a press's.
pub fn far_drop(
    config: &Config,
    client: &str,
    runtime: Option<&std::path::Path>,
    session: &str,
    id: &str,
    target: &str,
) -> Result<(), Error> {
    let gone = |m: &str| Error::new(Code::PaneGone, m);
    let rmt = crate::remote::read(config).map_err(gone)?;
    let key = crate::remote::key(
        &crate::remote::find(&rmt, id, &crate::remote::hosts(config)).map_err(gone)?,
    );
    let Some(n) = target.strip_prefix('g').and_then(|n| n.parse::<u32>().ok()) else {
        crate::own::tell(
            config,
            client,
            crate::toast::Kind::Hint,
            "group",
            text::FAR_ORDER.get(),
        );
        return Ok(());
    };
    let tabs = read(config, session)?;
    let member = tabs
        .iter()
        .find(|t| t.gi == Some(n))
        .map(|t| format!("@{}", t.id))
        .ok_or_else(|| gone("that group is gone"))?;
    if let Some(host) = group::machine_block(config, &member) {
        let why = group::no_group_block(&host);
        crate::own::tell(
            config,
            client,
            crate::toast::Kind::Hint,
            "group",
            &why.message,
        );
        return Ok(());
    }
    let (chosen, keys) = select::chosen_both(client, session).unwrap_or_default();
    let windows: Vec<String> = if keys.contains(&key) {
        chosen
            .iter()
            .map(|w| format!("{session}:{w}"))
            .chain(keys)
            .collect()
    } else {
        vec![key]
    };
    let windows: Vec<&str> = windows.iter().map(String::as_str).collect();
    add(config, client, runtime, &member, &windows)
}

pub fn out(
    config: &Config,
    client: &str,
    runtime: Option<&std::path::Path>,
    windows: &[&str],
) -> Result<(), Error> {
    if windows.is_empty() {
        return Ok(());
    }
    let (here, keys) = split(windows);
    let far = if keys.is_empty() {
        Vec::new()
    } else {
        let hosts = far_hosts(config, runtime);
        far::group(
            config,
            hosts.as_deref(),
            crate::far_group::Op::Clear,
            &keys,
            None,
        )
    };
    let mine = if here.is_empty() {
        Ok(())
    } else {
        group::clear(config, &here)
    };
    far_said(config, client, text::FAR_OUT.get(), here.len(), mine, &far)
}

/// The name that the prompt of the client of that pid left, taken out; `None`: nothing was typed, so nothing was asked for.
fn typed(config: &Config, pid: &str, windows: &[&str]) -> Result<Option<String>, Error> {
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) || windows.is_empty() {
        return Err(Error::new(
            Code::Usage,
            "bar-menu named WINDOW…, from the menu's prompt",
        ));
    }
    let var = format!("{NAMED}{pid}");
    let got = tmux(
        config,
        &[
            "show-environment",
            "-gh",
            &var,
            ";",
            "set-environment",
            "-ghu",
            &var,
        ],
    )?;
    let typed = got
        .trim_end_matches('\n')
        .strip_prefix(&var)
        .and_then(|v| v.strip_prefix('='))
        .unwrap_or("")
        .trim();
    Ok((!typed.is_empty()).then(|| typed.to_owned()))
}

/// Those windows, and other machines' sessions among them, into the group of the typed name.
pub fn named(
    config: &Config,
    client: &str,
    runtime: Option<&std::path::Path>,
    pid: &str,
    windows: &[&str],
) -> Result<(), Error> {
    match typed(config, pid, windows)? {
        Some(name) if windows.iter().any(|w| w.contains('/')) => {
            let hosts = far_hosts(config, runtime);
            put(config, client, hosts.as_deref(), &name, windows)
        }
        Some(name) => group::set(config, &name, windows),
        None => Ok(()),
    }
}

/// The group of the first of those windows, under the typed name, on every machine that has it (`rename_everywhere`).
pub fn renamed(
    config: &Config,
    client: &str,
    runtime: Option<&std::path::Path>,
    pid: &str,
    windows: &[&str],
) -> Result<(), Error> {
    let member = windows.first().and_then(|w| w.rsplit(':').next());
    match (typed(config, pid, windows)?, member) {
        // the prompt holds no name: the group is the member's when the name is typed
        (Some(name), Some(member)) => {
            let old = group::name_of(config, member)?;
            rename_everywhere(config, client, runtime, &old, &name)
        }
        _ => Ok(()),
    }
}

/// The tabs of the group `name` on other machines, as the service lists them. Refused where the configuration has another machine and the
/// service does not answer: renaming here alone would split the group without a word of it (audit).
fn group_there(
    config: &Config,
    runtime: Option<&std::path::Path>,
    name: &str,
) -> Result<(Vec<crate::panel::HostPanes>, Vec<far::There>), Error> {
    if !config.enabled_hosts().any(|h| !h.local) {
        return Ok((Vec::new(), Vec::new()));
    }
    let hosts = far_hosts(config, runtime).ok_or_else(|| {
        Error::new(
            Code::NoService,
            text::GROUP_UNCHECKED.fill(&[&name]).to_string(),
        )
    })?;
    let there = far::there(config, &hosts, name);
    Ok((hosts, there))
}

/// What came of a group's operation on every machine: a toast where all was done; else the count on the hosts line (a toast has 48 cells)
/// and the whole, machine by machine, in the panel's missed list (Move here's way), at the first tab not done; without a service, the error
/// that the menu's caller tells.
fn told(
    config: &Config,
    client: &str,
    hosts: &[crate::panel::HostPanes],
    there: &[far::There],
    done: &far::Everywhere,
) -> Result<(), Error> {
    let (all, said) = done.said();
    if all {
        crate::own::tell(config, client, crate::toast::Kind::Result, "group", &said);
        return Ok(());
    }
    // far.rs `group` answers in the keys' order
    let missed = there
        .iter()
        .flat_map(|t| &t.keys)
        .zip(&done.far)
        .find(|(_, o)| o.got.is_err())
        .and_then(|(k, _)| crate::remote::key_parts(k));
    let row = missed.and_then(|(host, server, pane)| {
        let h = hosts.iter().find(|h| h.name == host)?;
        let p = h.panes.iter().find(|p| p.pane_id == i64::from(pane))?;
        Some(crate::OutcomeAt {
            host,
            server,
            pane,
            window: p.window,
            name: &p.window_name,
        })
    });
    match row {
        Some(at) => {
            let kind = crate::toast::Kind::Failure;
            crate::own::tell_outcome(config, client, kind, "group", &at, &done.short(), &said);
            Ok(())
        }
        None => Err(Error::new(Code::Unknown, said)),
    }
}

/// A group's Rename… from the bar: the group `old`, by the name its menu was opened on (a member may be in another group by now), on every
/// machine that has it (far.rs `everywhere`), said machine by machine; where no other machine has it, group.rs's own rename, which says
/// nothing when done.
pub fn rename_everywhere(
    config: &Config,
    client: &str,
    runtime: Option<&std::path::Path>,
    old: &str,
    new: &str,
) -> Result<(), Error> {
    let (hosts, there) = group_there(config, runtime, old)?;
    if there.is_empty() {
        return group::rename_named(config, old, new);
    }
    let done = far::everywhere(config, &hosts, &there, old, Some(new))?;
    told(config, client, &hosts, &there, &done)
}

/// A group's Take out of the group from its name's menu, where other machines have tabs in it too: every tab of the group `name` (the one
/// the menu was opened on), on every machine.
pub fn out_group(
    config: &Config,
    client: &str,
    runtime: Option<&std::path::Path>,
    name: &str,
) -> Result<(), Error> {
    let (hosts, there) = group_there(config, runtime, name)?;
    let done = far::everywhere(config, &hosts, &there, name, None)?;
    told(config, client, &hosts, &there, &done)
}

#[cfg(test)]
#[path = "bar_menu_tests.rs"]
mod tests;
