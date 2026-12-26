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
//! Still to come, of what the owner asked for: Send a message…, Show side by side in one tab, a group's menu by keyboard, and the menus in the
//! panel.

pub mod close;
pub mod door;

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
}

/// What was right-clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clicked {
    Tab(u32),
    /// A group's name: its place on the bar.
    Group(u32),
}

/// The tabs that a right click there acts on, in the bar's order (`tabs` is in it).
pub fn acts_on<'a>(tabs: &'a [Tab], chosen: &[u32], clicked: Clicked) -> Vec<&'a Tab> {
    let the_chosen = || tabs.iter().filter(|t| chosen.contains(&t.id)).collect();
    match clicked {
        Clicked::Tab(id) if chosen.contains(&id) => the_chosen(),
        Clicked::Tab(id) => tabs.iter().filter(|t| t.id == id).collect(),
        Clicked::Group(n) => {
            let members: Vec<&Tab> = tabs.iter().filter(|t| t.gi == Some(n)).collect();
            let chosen_count = tabs.iter().filter(|t| chosen.contains(&t.id)).count();
            if chosen_count > members.len() && members.iter().all(|t| chosen.contains(&t.id)) {
                the_chosen()
            } else {
                members
            }
        }
    }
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
    let n = targets.len() as u64;
    let count = text::TABS_PIECE.fill(n, &[&n]).to_string();
    if let Some(name) = of_group(targets, clicked) {
        return text::GROUP_TITLE.fill(&[&name, &count]).to_string();
    }
    if let [one] = targets {
        return one.name.clone();
    }
    let mut out = count;
    let whole = whole(tabs, targets);
    let mut machines: Vec<&str> = Vec::new();
    for t in targets {
        if !machines.contains(&t.machine.as_str()) {
            machines.push(&t.machine);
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
        let ids = ids.iter().map(|id| format!("{}:@{id}", self.session));
        let words: Vec<String> = [self.program, "bar-menu"]
            .iter()
            .chain(head)
            .map(|w| (*w).to_owned())
            .chain(ids)
            .collect();
        ShellLine::new(words.iter().map(String::as_str))
    }

    fn run(&self, head: &[&str], ids: &[u32]) -> TmuxLine {
        let who = [("DANEEL_CLIENT", Value::Format("#{client_name}"))];
        TmuxLine::background(&who, &self.words(head, ids))
    }
}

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

/// `label  2 of 7` where it holds for `some` of `all` only.
fn counted(label: &str, some: usize, all: usize) -> String {
    if some == all {
        label.to_owned()
    } else {
        format!("{label}  {}", text::SOME_OF.fill(&[&some, &all]))
    }
}

/// A prompt whose answer a verb takes from the variable; `asks` holds numbers only. `typed`: a window whose group's name is there already.
fn prompt(r: &Reach, asks: &str, head: &str, ids: &[u32], typed: Option<u32>) -> TmuxLine {
    let env = [
        ("DANEEL_CLIENT", Value::Format("#{client_name}")),
        ("DANEEL_PROMPTED", Value::Format("#{client_pid}")),
    ];
    let into = (NAMED, Value::Format("#{client_pid}"));
    let line = r.words(&[head], ids);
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
    let title = title(tabs, targets, clicked);
    let ids: Vec<u32> = targets.iter().map(|t| t.id).collect();
    let grouped: Vec<u32> = targets
        .iter()
        .filter(|t| t.group.is_some())
        .map(|t| t.id)
        .collect();
    let mut entries = match of_group(targets, clicked) {
        Some(name) => group_items(r, name, &ids, chosen, looks, columns),
        None => Vec::new(),
    };
    if let [a, b] = targets {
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
    let groups = whole(tabs, targets);
    if groups.len() > 1 {
        let of_them: Vec<u32> = targets
            .iter()
            .filter(|t| t.group.as_deref().is_some_and(|g| groups.contains(&g)))
            .map(|t| t.id)
            .collect();
        let asks = text::JOIN_PROMPT.fill(&[&groups.len()]).to_string();
        entries.push(item(
            counted(text::JOIN_GROUPS.get(), of_them.len(), ids.len()),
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
    entries.push(item(
        text::PUT_IN_GROUP.get().to_owned(),
        "p",
        r.run(&["add-menu", r.session, r.x], &ids),
    ));
    if !grouped.is_empty() {
        entries.push(item(
            counted(text::TAKE_OUT.get(), grouped.len(), ids.len()),
            "o",
            r.run(&["out"], &grouped),
        ));
    }
    let done: Vec<u32> = targets
        .iter()
        .filter(|t| holds(Verb::Seen, t))
        .map(|t| t.id)
        .collect();
    if !done.is_empty() {
        entries.push(item(
            counted(daneel_i18n::rowmenu::MARK_SEEN.get(), done.len(), ids.len()),
            "x",
            r.run(&["seen"], &done),
        ));
    }
    // as a tab's Snooze, which is greyed where it does not ask
    let asking: Vec<u32> = targets
        .iter()
        .filter(|t| holds(Verb::Snooze, t))
        .map(|t| t.id)
        .collect();
    if !asking.is_empty() {
        let label = text::SNOOZE_TABS.fill(&[&r.snooze]).to_string();
        entries.push(item(
            counted(&label, asking.len(), ids.len()),
            "z",
            r.run(&["snooze"], &asking),
        ));
    }
    entries.push(item(
        daneel_i18n::rowmenu::EXPORT_AS.get().to_owned(),
        "e",
        r.run(&["export-menu", r.session, r.x], &ids),
    ));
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
        r.run(&words, &[])
    };
    entries.push(Entry::Line);
    if local > 0 {
        entries.push(item(
            counted(text::RESTART_TABS.get(), local, ids.len()),
            "R",
            ask("restart"),
        ));
    }
    entries.push(item(text::CLOSE_TABS.get().to_owned(), "X", ask("close")));
    if !chosen.is_empty() {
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
    const KEYS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
    // one tab by its name, several by their number: the first menu said what they are
    let what = match targets {
        [one] => one.name.clone(),
        _ => {
            let n = targets.len() as u64;
            text::TABS_PIECE.fill(n, &[&n]).to_string()
        }
    };
    let mut entries: Vec<Entry> = joins(tabs, targets)
        .into_iter()
        .take(rows.saturating_sub(1))
        .enumerate()
        .map(|(n, (name, window, ids))| {
            let window = format!("@{window}");
            item(
                // no ▸: none opens a submenu (a name that begins with `-` is kept from tmux's grey by argv_for)
                counted(name, ids.len(), targets.len()),
                KEYS.get(n).copied().unwrap_or(""),
                r.run(&["add", &window], &ids),
            )
        })
        .collect();
    if !entries.is_empty() && entries.len() + 1 < rows {
        entries.push(Entry::Line);
    }
    let ids: Vec<u32> = targets.iter().map(|t| t.id).collect();
    let new = if ids.len() == 1 {
        &text::NEW_GROUP_THIS
    } else {
        &text::NEW_GROUP_THESE
    };
    let n = ids.len() as u64;
    let many = text::TABS_PIECE.fill(n, &[&n]).to_string();
    let asks = text::NEW_GROUP_PROMPT.fill(&[&many]).to_string();
    entries.push(item(
        new.get().to_owned(),
        "n",
        prompt(r, &asks, "named", &ids, None),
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
        "#{window_id}|#{window_index}|#{@daneel_gi}|#{?#{@daneel_host},#{@daneel_gline},1}|#{@daneel_host}|#{E:@daneel_tab_state}|",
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
    tabs.sort_by_key(|t| (t.gi.map_or(0, |g| g.saturating_add(1)), t.index));
    Ok(tabs)
}

/// One line of `read`'s list; none where the bar leaves the tab out.
fn row(line: &str) -> Option<Tab> {
    let mut f = line.splitn(7, '|');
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
/// Export as ▸ and Snooze, which a short room takes after `elsewhere` and before the bottom: they stand above Restart… and End the selection,
/// which keep their places in a short room as they did before these two came.
const SHORT_FIRST: [&str; 2] = ["e", "z"];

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

/// Opens the menu of what was right-clicked. `what`: `tabs @N` or `group gN`; nothing where there is nothing of it left.
pub fn open(
    config: &Config,
    client_name: &str,
    session: &str,
    what: &str,
    on: &str,
    x: &str,
    program: &str,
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
    let c = client(config, client_name)?;
    let tabs = read(config, session)?;
    let chosen: Vec<u32> = select::chosen(client_name, session)?
        .iter()
        .filter_map(|w| number(w))
        .collect();
    let targets = acts_on(&tabs, &chosen, clicked);
    if targets.is_empty() {
        return Ok(());
    }
    let r = Reach {
        program,
        session,
        x,
        snooze: config.snooze_minutes,
    };
    let m = menu(
        &tabs,
        &targets,
        clicked,
        &chosen,
        &group::looks(),
        &r,
        c.width,
    );
    let group = of_group(&targets, clicked).is_some();
    let elsewhere: &[&str] = if group { &ELSEWHERE } else { &[] };
    show(config, m, &c, x, elsewhere, targets.len(), group)
}

/// The Put in group ▸ submenu over those windows.
pub fn open_add(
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
        add_menu(&tabs, &targets, rows, &r),
        &c,
        x,
        &[],
        targets.len(),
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
pub fn snooze_each(
    config: &Config,
    runtime: &std::path::Path,
    windows: &[&str],
) -> Vec<Result<String, Error>> {
    windows
        .iter()
        .map(|w| {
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
            let (name, server, pane) =
                crate::own::tab_pane(config, bare(w)).map_err(|m| Error::new(Code::PaneGone, m))?;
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

/// The menus' Export as ▸: what is said of it.
pub fn export(config: &Config, format: &str, windows: &[&str]) -> Result<String, Error> {
    let format = crate::export::Format::parse(format)
        .ok_or_else(|| Error::new(Code::Usage, "bar-menu export txt|md|ansi WINDOW…"))?;
    let n = summed(&export_each(config, windows, format), &text::EXPORTED_SOME)?;
    let dir = crate::export::place_shown(config.open.export_dir.as_deref()).unwrap_or_default();
    Ok(text::EXPORTED_TABS.fill(&[&n, &dir]).to_string())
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

/// Those tabs, done ones, seen.
pub fn seen(config: &Config, windows: &[&str]) -> Result<(), Error> {
    summed(&seen_each(config, windows), &text::SEEN_SOME).map(drop)
}

/// Into the group that `member` is in, read here.
pub fn add(config: &Config, member: &str, windows: &[&str]) -> Result<(), Error> {
    if windows.is_empty() {
        return Err(Error::new(Code::Usage, "bar-menu add @MEMBER WINDOW…"));
    }
    group::set(config, &group::name_of(config, member)?, windows)
}

pub fn out(config: &Config, windows: &[&str]) -> Result<(), Error> {
    if windows.is_empty() {
        return Ok(());
    }
    group::clear(config, windows)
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

/// Those windows into the group of the typed name.
pub fn named(config: &Config, pid: &str, windows: &[&str]) -> Result<(), Error> {
    match typed(config, pid, windows)? {
        Some(name) => group::set(config, &name, windows),
        None => Ok(()),
    }
}

/// The group of the first of those windows, under the typed name.
pub fn renamed(config: &Config, pid: &str, windows: &[&str]) -> Result<(), Error> {
    let member = windows.first().and_then(|w| w.rsplit(':').next());
    match (typed(config, pid, windows)?, member) {
        (Some(name), Some(member)) => group::rename(config, member, &name),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "bar_menu_tests.rs"]
mod tests;
