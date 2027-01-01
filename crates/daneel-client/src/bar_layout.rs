//! `daneel bar layout`: the grid (grid.rs) for every session that a client with a bar looks at, written into tmux for the formats of
//! nix/tmux/bar.nix to draw. Run by the bar's hooks and by line 0's `#()`. One tmux call reads, at most one command list writes, and only what
//! differs from what is there: each option set redraws every client. No configuration is read (a TOML parse a run); the few settings come from
//! the DANEEL_ variables the service pushes.
//!
//! What it writes. Per window: `@daneel_gline` (layout line; unset: not in the grid), `@daneel_gcol` (column on screen, from 0),
//! `@daneel_gslot` (colour slot, unset: in no group), `@daneel_gfold` (no pill: inside a folded entry), `@daneel_gfirst` (side form: the group's
//! first tab on its first line), `@daneel_gn` (columns for the name; unset: none drawn), `@daneel_gi` (the group's ordinal, the N of `user|gN`).
//! On a group's first tab, where the group has a header or a folded entry: `@daneel_ghl` (its layout line), `@daneel_ghc` (its column),
//! `@daneel_gct` (tabs), `@daneel_gca`/`e`/`d`/`w` (asking, failed, done, working), and of a folded entry `@daneel_gm` (cut the name at this,
//! unset: whole) and `@daneel_gpad` (blanks after it).
//!
//! Per session: `@daneel_glines`, `@daneel_gshown`, `@daneel_bar_top`, `@daneel_l0`..`l11` (the layout line each status line shows),
//! `@daneel_gcur` (the current window it was laid out for), `@daneel_gcell`, `@daneel_gcols`, `@daneel_gside`, `@daneel_gheads` (the layout
//! lines with a header or folded entries, ` 0 3 `), `@daneel_gh0`..`gh11` (the line shown there is one of them), `@daneel_ghidden_any`,
//! `@daneel_gdrop` (`drop_zones`), and `status`. `gcols` is for the picture. No state of a hidden line: the bar's marks take their colour from the tabs as they are drawn, as
//! the wheel runs no layout; other machines' sessions by the formats it writes (remote.rs `DANEEL_RMT_UA`, `_UB`), which read the states the
//! service pushes and the wheel's place as they are drawn.
//!
//! For the server: `@daneel_gauto`, the group colours given by themselves (`group::KEPT`), and `@daneel_status_room` (`ROOM`).
//!
//! The geometry handover, for a picture drawn under the text: `@daneel_ggeom` = `1` then, for each pill, ` @ID:LINE:COL:WIDTH:SLOT`:
//! layout line (its status line is that less `@daneel_bar_top`, which the wheel changes without a layout), column on screen, cell width,
//! colour slot (0: none). No state either. Other machines' pills come after the tabs', their ids past every window's: the highest window id,
//! plus one, plus the record's I (remote.rs).

use crate::grid::{self, Form, Group, Input, Layout, Remote, Tab};
use crate::group::{Looks, name_ok};
use daneel_core::state::{AgentState, Block};
use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The status lines a tmux server takes: 5, or 13 with our patch 0001; one is the hosts line.
pub(crate) const STOCK_ROOM: u16 = 5;
const PATCHED_ROOM: u16 = 13;
/// The server's room, 5 or 13, once a write has found it out; unset until `bar.rows_max` wants more than a stock tmux has. A server's option,
/// so a restart (an upgrade) asks again. Nothing a format can read tells the two tmux apart, so a write asks, at the end of the layout's list:
/// `status S ; room 5 ; status 13 ; status S ; room 13 ; run-shell -b <the layout>`, S being the planned status. While the room is unknown the
/// layout is all for a stock server, so one is right at once: it ends the list at `status 13` ("unknown value", also with -q; measured on 3.8a).
/// Ours goes on: `status 13 ; status S` in one list resizes no pane (measured on 3.8a: no SIGWINCH, the heights of stacked panes unchanged),
/// and the layout asked for plans with the room known. The first `status S` has no -q: where the session is gone it ends the list before
/// anything says a room of 5, which would stay on our tmux.
pub(crate) const ROOM: &str = "@daneel_status_room";
/// `bar.rows_max` where nothing says one.
const ROWS: u16 = 4;

const WINDOW_OPTIONS: [&str; 20] = [
    "@daneel_gline",
    "@daneel_gcol",
    "@daneel_gslot",
    "@daneel_gfold",
    "@daneel_gfirst",
    "@daneel_gn",
    "@daneel_gi",
    "@daneel_ghl",
    "@daneel_ghc",
    "@daneel_gct",
    "@daneel_gca",
    "@daneel_gce",
    "@daneel_gcd",
    "@daneel_gcw",
    "@daneel_gm",
    "@daneel_gpad",
    "@daneel_gplate",
    // the block a tab stands in, the one source of it for bar.nix's names and every reader (`MACHINE`): its key, its shown name, and no
    // machine chip on its view tab where that name says the machine whole
    "@daneel_gkey",
    "@daneel_gbname",
    "@daneel_gnochip",
];
const W_LINE: usize = 0;
const W_COL: usize = 1;
const W_SLOT: usize = 2;
const W_FOLD: usize = 3;
const W_FIRST: usize = 4;
const W_N: usize = 5;
const W_GI: usize = 6;
const W_HL: usize = 7;
const W_HC: usize = 8;
const W_CT: usize = 9;
const W_CA: usize = 10;
const W_M: usize = 14;
const W_PAD: usize = 15;
const W_PLATE: usize = 16;
const W_KEY: usize = 17;
const W_NAME: usize = 18;
const W_NOCHIP: usize = 19;
/// A view tab of another machine in no group stands in that machine's block (its key `MACHINE`), with that machine's remote pills in no
/// group, drawn after the groups only other machines hold (grid `machines_from`). Not saved, renamed, folded or a target of `group set`.
pub(crate) use crate::grid::MACHINE;

const SESSION_OPTIONS: [&str; 48] = [
    "@daneel_glines",
    "@daneel_gshown",
    "@daneel_bar_top",
    "@daneel_l0",
    "@daneel_l1",
    "@daneel_l2",
    "@daneel_l3",
    "@daneel_l4",
    "@daneel_l5",
    "@daneel_l6",
    "@daneel_l7",
    "@daneel_l8",
    "@daneel_l9",
    "@daneel_l10",
    "@daneel_l11",
    "@daneel_gcur",
    "@daneel_gcell",
    "@daneel_gcols",
    "@daneel_gside",
    "@daneel_ghidden_any",
    "@daneel_ggeom",
    "@daneel_gheads",
    "@daneel_gdrop",
    "@daneel_gh0",
    "@daneel_gh1",
    "@daneel_gh2",
    "@daneel_gh3",
    "@daneel_gh4",
    "@daneel_gh5",
    "@daneel_gh6",
    "@daneel_gh7",
    "@daneel_gh8",
    "@daneel_gh9",
    "@daneel_gh10",
    "@daneel_gh11",
    "@daneel_grem",
    "@daneel_gr0",
    "@daneel_gr1",
    "@daneel_gr2",
    "@daneel_gr3",
    "@daneel_gr4",
    "@daneel_gr5",
    "@daneel_gr6",
    "@daneel_gr7",
    "@daneel_gr8",
    "@daneel_gr9",
    "@daneel_gr10",
    "@daneel_gr11",
];
const S_TOP: usize = 2;
const S_SHOWN: usize = 1;
const S_CUR: usize = 15;

/// Each client's frame that tmux took, ` CLIENT=KEY` (picture.rs): set in the list of its `refresh-client -P`, after it, so a list that stopped
/// before records nothing and the frame goes again; a server of its own starts with none. A file that is there only saves drawing it again.
const SENT: &str = "@daneel_pics";

/// What the layout was last for, in `@daneel_rows_at`: the service asks for one when its settings say another.
const SETTINGS: &str = "#{DANEEL_ROWS_MAX}/#{DANEEL_CELL_MIN}/#{DANEEL_BAR_GROUPS}";
pub(crate) const STALE: &str = "#{&&:#{@daneel_rows},#{!=:#{@daneel_rows_at},#{DANEEL_ROWS_MAX}/#{DANEEL_CELL_MIN}/#{DANEEL_BAR_GROUPS}}}";

/// As a view's pill names it (bar.nix viewName): the title's NAME.
const VIEW_NAME: &str = "#{s/^[^|]*[|]//;s/[|][0-9]* [^|]*$//:#{q/h:pane_title}}";
/// bar.nix `shows`: a view's own title is `STATE|NAME`.
const SHOWS: &str = "#{&&:#{&&:#{@daneel_host},#{m:* view #{@daneel_host} *,#{pane_start_command}}},#{m:*|*,#{pane_title}}}";

/// The one read. `nonce` marks each window's own group, which only `show-options -w` gives without what the session or the server would pass
/// down to it; `run-shell -C` runs one for every window inside this same call (measured on 3.8a: their output comes to the caller).
pub fn read_args(nonce: &str) -> Vec<String> {
    let s = |x: &str| x.to_owned();
    let mut window = format!(
        "W\t#{{session_id}}\t#{{window_id}}\t#{{window_index}}\t#{{window_active}}\t#{{@daneel_host}}\t#{{w:#{{?{SHOWS},{VIEW_NAME},#{{q/h:window_name}}}}}}\t#{{E:@daneel_tab_state}}\t#{{w:@daneel_group}}"
    );
    for o in WINDOW_OPTIONS {
        let _ = write!(window, "\t#{{{o}}}");
    }
    // whether its ask plate is the picture's to draw (bar.nix); the session of another machine a view shows (own.rs)
    // a view's target only while its view is there (own.rs SHOWN_TARGET: a tab whose view ended beside a pane of here is a tab of here)
    let _ = write!(
        window,
        "\t#{{E:@daneel_gasked}}\t{}",
        crate::own::SHOWN_TARGET
    );
    // a pane in it that is no view of its machine (bar.nix hiddenTab): such a tab is never hidden with its host. Its panes are looked at
    // only for a tab of a machine while a client hides one (audit: else every pane of every window, at each layout)
    let _ = write!(
        window,
        "\t#{{?#{{&&:#{{@daneel_host}},#{{DANEEL_HIDDEN}}}},#{{P:#{{?{},,1}}}},}}",
        crate::own::VIEW_PANE
    );
    // a view tab's machine block key, made by tmux so that it lives in the read (`MACHINE`; `##` is one `#`), only where the loaded
    // configuration draws machine blocks (bar.nix @daneel_mblocks): a new binary under a configuration not loaded again since would draw
    // such a block with a blank name (its formats read @daneel_group)
    window.push_str("\t#{?#{&&:#{@daneel_host},#{@daneel_mblocks}},##m:#{@daneel_host},}");
    // whether its group was taken from its session's machine (`TAKEN`)
    let _ = write!(window, "\t#{{{TAKEN}}}");
    let mut session =
        s("S\t#{session_id}\t#{?session_grouped,#{session_group},}\t#{status}\t#{?#{@away},1,}");
    for o in SESSION_OPTIONS {
        let _ = write!(session, "\t#{{{o}}}");
    }
    // the session's own variable (remote.rs): what the layout wrote of other machines' pills
    session.push_str("\t#{DANEEL_RMT_H}");
    let mut options = format!(
        "O\t#{{DANEEL_CELL_MIN}}\t#{{DANEEL_ROWS_MAX}}\t#{{DANEEL_BAR_GROUPS}}\t#{{DANEEL_HIDDEN}}\t#{{?#{{@daneel_rows}},1,}}\t#{{@daneel_rows_at}}\t{SETTINGS}\t#{{{}}}\t#{{{ROOM}}}\t#{{@daneel_pic}}\t#{{DANEEL_PILL_STYLE}}\t#{{DANEEL_GROUP_BG}}\t#{{DANEEL_GROUP_BORDER}}\t#{{{SENT}}}\t#{{DANEEL_SEL}}\t#{{?#{{DND_L}},#{{DND_C}},}}\t#{{DND_S}}\t#{{DANEEL_UNTIL}}\t#{{DANEEL_ALIASES}}\t#{{@daneel_rpaint}}\t#{{DANEEL_RMT}}\t",
        crate::group::KEPT
    );
    // each remote session's state (remote.rs `urgent`), for a group's counts as of this layout; its name as pushed, for the pad of a name with
    // `#` (remote.rs `hashes`; a name has no ␟ nor a control character, remote.rs `pushed_name`); and the sessions those counts take
    // (remote.rs `COUNTED`)
    for i in 0..crate::remote::MAX {
        let _ = write!(options, "#{{DANEEL_RMT_U{i}}}␟");
    }
    options.push('\t');
    for i in 0..crate::remote::MAX {
        let _ = write!(options, "#{{DANEEL_RMT_N{i}}}␟");
    }
    let _ = write!(options, "\t#{{{}}}", crate::remote::COUNTED);
    vec![
        s("display-message"),
        s("-p"),
        options,
        s(";"),
        s("list-clients"),
        s("-F"),
        s(
            "C\t#{client_activity}\t#{client_width}\t#{session_id}\t#{status}\t#{client_pid}.#{client_created}\t#{client_name}\t#{client_cell_width}\t#{client_cell_height}\t#{client_picture}\t#{client_picture_covered}\t#{m:*kitty-graphics*,#{client_termfeatures}}",
        ),
        s(";"),
        s("list-sessions"),
        s("-F"),
        session,
        s(";"),
        s("list-windows"),
        s("-a"),
        s("-F"),
        window,
        s(";"),
        s("run-shell"),
        s("-C"),
        format!(
            "#{{S:#{{W:display-message -p '{nonce}#{{window_id}}' ; show-options -wqv -t #{{window_id}} @daneel_group ; }}}}"
        ),
    ]
}

struct Client<'a> {
    activity: u64,
    width: u16,
    session: &'a str,
    key: &'a str,
    name: &'a str,
    /// Its terminal's cell in pixels, 0: not known.
    cell: (u32, u32),
    /// `#{client_picture_covered}` is a format of this tmux (our patch 0005): a popup over the bar that does not paint its cells hides the
    /// picture there and says so in client_picture. Without it (0004 alone, or a stock tmux, which has no `refresh-client -P` either) no
    /// picture is sent: under 0004 any popup took it off while client_picture stayed 1, and the cells still seen had no background.
    pictures: bool,
    /// Its terminal has the kitty graphics feature.
    kitty: bool,
}

struct Session<'a> {
    id: &'a str,
    group: &'a str,
    status: &'a str,
    away: bool,
    now: [&'a str; SESSION_OPTIONS.len()],
    /// `DANEEL_RMT_H`.
    remote: &'a str,
}

struct Window<'a> {
    session: &'a str,
    id: &'a str,
    index: u32,
    active: bool,
    host: &'a str,
    name_width: u16,
    state: Option<AgentState>,
    group_width: u16,
    group: &'a str,
    now: [&'a str; WINDOW_OPTIONS.len()],
    asked: bool,
    /// `@daneel_target` of a view: `HOST/SERVER/PANE`.
    target: &'a str,
    /// A pane in it that is no view of its machine (one of here, joined into it): not hidden with its host, as bar.nix hiddenTab.
    here: bool,
    /// Its machine's block key where it is a view tab (`MACHINE`), else empty.
    mkey: &'a str,
    /// `TAKEN` as it holds.
    taken: &'a str,
}

/// A view tab's group taken from its session's own machine: the name the layout took. The tab's group equal to it: taken, kept in step with
/// that machine; another group: a person's (a set writes nothing more: group.rs `step_args`); none with `-`: a person took it out (a clear
/// writes `-`), none here over that machine's word; none with anything else: nothing taken yet, the layout takes.
pub(crate) const TAKEN: &str = "@daneel_gtaken";
/// A take's check-and-set: the group and the mark the layout read, beside the tab while its list runs, and the check against them.
const GEXPECT: &str = "@daneel_gexpect";
const TEXPECT: &str = "@daneel_gtexpect";
const TAKE_IF: &str =
    "#{&&:#{==:#{@daneel_group},#{@daneel_gexpect}},#{==:#{@daneel_gtaken},#{@daneel_gtexpect}}}";

#[derive(Default)]
struct Read<'a> {
    cell_min: u16,
    rows_max: u16,
    form: Form,
    hidden: &'a str,
    /// The bar is there (`@daneel_rows`): a run that was on its way when a configuration took it out writes nothing.
    ours: bool,
    /// The settings the last layout was for, and these.
    at: &'a str,
    settings: &'a str,
    /// The group colours given by themselves (`group::KEPT`).
    kept: &'a str,
    /// What the picture is drawn in (picture.rs); None: no picture.
    paint: Option<crate::picture::Paint>,
    /// `SENT`: what tmux was given.
    sent: &'a str,
    /// `DANEEL_SEL`: what each client has chosen (select.rs), for its picture.
    selected: &'a str,
    /// The client that holds a tab in a drag, and that tab's id.
    holder: &'a str,
    held: &'a str,
    /// `ROOM`, where known.
    room: Option<u16>,
    /// Other machines' sessions (remote.rs), while the service's lease runs (DANEEL_UNTIL, as the host chips: none after a stop or a crash),
    /// and those past remote::MAX.
    remote: Vec<crate::remote::Record<'a>>,
    remote_more: u16,
    /// The service's lease runs: what `remote` lacks is gone, not unknown.
    lease: bool,
    aliases: &'a str,
    rpaint: Option<crate::remote::Paint<'a>>,
    bare: bool,
    /// bar.pill.style and bar.group.background as pushed, for remote pills' looks (remote.rs `Look`).
    style: &'a str,
    tinted: bool,
    /// Each remote session's state word by its I (remote.rs `urgent`), empty where none; its name as pushed.
    urgent: Vec<&'a str>,
    names: Vec<&'a str>,
    /// What `remote::COUNTED` holds.
    counted: &'a str,
    /// The room is to be asked: unknown, and `bar.rows_max` over what a stock server draws.
    tries: bool,
    clients: Vec<Client<'a>>,
    sessions: Vec<Session<'a>>,
    windows: Vec<Window<'a>>,
    /// The view tabs whose taken group changes now (`TAKEN`): the window and its group there, none to unset.
    takes: Vec<(&'a str, Option<&'a str>, &'a str, &'a str)>,
}

fn state(word: &str) -> Option<AgentState> {
    match word {
        "ask" => Some(AgentState::Blocked(Block::Unspecified)),
        "error" => Some(AgentState::Error),
        "done" => Some(AgentState::Done),
        "busy" => Some(AgentState::Working),
        _ => None,
    }
}

fn fields<'a, const N: usize>(f: &mut std::str::Split<'a, char>) -> [&'a str; N] {
    std::array::from_fn(|_| f.next().unwrap_or(""))
}

/// The lines of tabs a server with this room can show; an unknown one is planned as a stock server's.
fn tab_lines(room: Option<u16>) -> u16 {
    room.unwrap_or(STOCK_ROOM) - 1
}

/// `now`: seconds since the epoch, for the service's lease.
fn parse<'a>(out: &'a str, nonce: &str, now: u64) -> Read<'a> {
    let mut read = Read {
        cell_min: grid::CELL_MIN,
        rows_max: ROWS,
        ..Read::default()
    };
    let mut blocks = out.split(nonce);
    for line in blocks.next().unwrap_or("").lines() {
        let mut f = line.split('\t');
        match f.next() {
            Some("O") => {
                let [min, rows, form, hidden, ours, at, settings, kept, room] = fields(&mut f);
                read.room = room
                    .parse()
                    .ok()
                    .filter(|r| [STOCK_ROOM, PATCHED_ROOM].contains(r));
                (read.at, read.settings, read.kept) = (at, settings, kept);
                let [colours, style, tinted, border, sent, selected, holder, held] = fields(&mut f);
                (read.holder, read.held) = (holder, held);
                let [until, aliases, rpaint, rmt, urgent, names, counted] = fields(&mut f);
                if until.parse::<u64>().is_ok_and(|u| now < u) {
                    read.lease = true;
                    (read.remote, read.remote_more) = crate::remote::records(rmt);
                    read.urgent = urgent.split('␟').collect();
                    read.names = names.split('␟').collect();
                }
                read.counted = counted;
                read.aliases = aliases;
                read.rpaint = crate::remote::Paint::of(rpaint).map(|p| p.with_groups(colours));
                read.bare = style == "bare";
                (read.style, read.tinted) = (style, tinted != "0");
                read.paint = crate::picture::Paint::of(colours, style, tinted, border);
                read.sent = sent;
                read.selected = selected;
                if let Ok(n) = min.parse::<u16>() {
                    read.cell_min = n.clamp(1, 1000);
                }
                if let Ok(n) = rows.parse::<u16>() {
                    read.rows_max = n.clamp(1, grid::ROWS_MAX);
                }
                read.form = match form {
                    "header" => Form::Header,
                    "off" => Form::Off,
                    _ => Form::Side,
                };
                read.hidden = hidden;
                read.ours = ours == "1";
            }
            Some("C") => {
                let [
                    activity,
                    width,
                    session,
                    status,
                    key,
                    name,
                    cw,
                    ch,
                    picture,
                    covered,
                    kitty,
                ] = fields(&mut f);
                if status != "off" {
                    read.clients.push(Client {
                        activity: activity.parse().unwrap_or(0),
                        width: width.parse().unwrap_or(0),
                        session,
                        key,
                        name,
                        cell: (cw.parse().unwrap_or(0), ch.parse().unwrap_or(0)),
                        pictures: !picture.is_empty() && !covered.is_empty(),
                        kitty: kitty == "1",
                    });
                }
            }
            Some("S") => {
                let [id, group, status, away] = fields(&mut f);
                read.sessions.push(Session {
                    id,
                    group,
                    status,
                    away: away == "1",
                    now: fields(&mut f),
                    remote: f.next().unwrap_or(""),
                });
            }
            Some("W") => {
                let [session, id, index, active, host, width, shows, group_width] = fields(&mut f);
                let Ok(index) = index.parse() else { continue };
                read.windows.push(Window {
                    session,
                    id,
                    index,
                    active: active == "1",
                    host,
                    name_width: width.parse().unwrap_or(0),
                    state: state(shows),
                    group_width: group_width.parse().unwrap_or(0),
                    group: "",
                    now: fields(&mut f),
                    asked: f.next() == Some("1"),
                    target: f.next().unwrap_or(""),
                    here: f.next().is_some_and(|h| !h.is_empty()),
                    mkey: f.next().filter(|k| k.starts_with(MACHINE)).unwrap_or(""),
                    taken: f.next().unwrap_or(""),
                });
            }
            _ => {}
        }
    }
    read.tries = read.room.is_none() && read.rows_max > tab_lines(None);
    read.rows_max = read.rows_max.min(tab_lines(read.room));
    for block in blocks {
        let (id, value) = block.split_once('\n').unwrap_or((block, ""));
        let value = value.strip_suffix('\n').unwrap_or(value);
        // a value of two lines is no name: it is kept whole, and the newline refuses it
        if name_ok(value) {
            for w in read.windows.iter_mut().filter(|w| w.id == id) {
                w.group = value;
            }
        }
    }
    // one session, one group on one screen, as group.rs `pane_group` has it for ls and the panel: a group a person gave a view tab here wins,
    // and its session's record takes it (its pill in another session draws in it); the first such tab in the server's order, as ls's Tags
    for r in &mut read.remote {
        // a person's word: a group given, or none (`-`, taken out)
        let person = |w: &Window| {
            (!w.group.is_empty() && w.taken != w.group) || (w.group.is_empty() && w.taken == "-")
        };
        if let Some(w) = read
            .windows
            .iter()
            .find(|w| person(w) && targets(w.target, r))
        {
            r.group = (!w.group.is_empty()).then_some(w.group);
        }
    }
    // a view tab of no group of its own takes the group its session has on its own machine as a real one (`TAKEN`: every menu, fold and
    // drop reads @daneel_group, and a group only drawn had no name there: audit of the first build), kept in step while it is the name
    // taken; a tab a person took out (`-`) takes nothing, by the record: the pass above gave it that person's none. Only while the lease
    // runs and its record is there: what is not known is not written.
    if read.lease {
        for w in read.windows.iter_mut().filter(|w| {
            !w.target.is_empty()
                && ((w.group.is_empty() && w.taken != "-")
                    || (!w.group.is_empty() && w.taken == w.group))
        }) {
            let Some(r) = read.remote.iter().find(|r| targets(w.target, r)) else {
                continue;
            };
            let now = (!w.group.is_empty()).then_some(w.group);
            if r.group == now {
                continue;
            }
            read.takes.push((w.id, r.group, w.group, w.taken));
            w.group = r.group.unwrap_or("");
            w.group_width = daneel_term::columns(w.group).min(usize::from(u16::MAX)) as u16;
        }
    }
    // a view tab in no group stands in its machine's block (the owner's report, 31 Dec): its key is its group for the layout, its alias the
    // name drawn
    let aliases = read.aliases;
    for w in read
        .windows
        .iter_mut()
        .filter(|w| w.group.is_empty() && !w.mkey.is_empty())
    {
        w.group = w.mkey;
        let name = label(aliases, &w.mkey[MACHINE.len()..]);
        w.group_width = daneel_term::columns(name).min(usize::from(u16::MAX)) as u16;
    }
    read
}

/// What a block's name shows: a group's name, or a machine's alias (`MACHINE`).
fn shown_name<'a>(aliases: &'a str, key: &'a str) -> &'a str {
    match key.strip_prefix(MACHINE) {
        Some(host) => label(aliases, host),
        None => key,
    }
}

/// A view tab in its machine's block whose name says the machine whole: the header form's line, or the side form's name of 8 columns or
/// fewer (bar.nix sideName cuts one wider to 7 and `…`). Its pill then has no machine chip (the owner's chip rule, 31 Dec).
fn no_chip(read: &Read, key: &str) -> bool {
    key.starts_with(MACHINE)
        && match read.form {
            Form::Header => true,
            Form::Side => daneel_term::columns(shown_name(read.aliases, key)) <= 8,
            Form::Off => false,
        }
}

fn digits(n: u16) -> u16 {
    n.checked_ilog10().unwrap_or(0) as u16 + 1
}

fn number(n: u16) -> String {
    n.to_string()
}

/// Unset for 0.
fn counted(n: u16) -> String {
    if n == 0 { String::new() } else { number(n) }
}

fn flag(on: bool) -> String {
    if on { "1".to_owned() } else { String::new() }
}

/// The head of each group that has one (its header line in the header form, its folded entry in either), on the group's first tab.
fn heads(l: &Layout, read: &Read, mine: &[usize], want: &mut [[String; WINDOW_OPTIONS.len()]]) {
    for (line, x) in l.lines.iter().enumerate() {
        match x.holds {
            grid::Holds::Header { group } => {
                let w = &mut want[l.groups[usize::from(group)].first_tab as usize];
                w[W_HL] = number(line as u16);
                w[W_HC] = "0".to_owned();
            }
            grid::Holds::Folded { from, to } => {
                for e in &l.entries[usize::from(from)..usize::from(to)] {
                    let g = &l.groups[usize::from(e.group)];
                    let c = g.counts;
                    let counts: u16 = [c.blocked, c.error, c.done, c.working]
                        .into_iter()
                        .map(|n| n.min(usize::from(u16::MAX) as _) as u16)
                        .filter(|&n| n > 0)
                        .map(|n| 2 + digits(n))
                        .sum();
                    let name = read.windows[mine[g.first_tab as usize]].group_width;
                    // the two ends, "▸ " NAME " " tabs counts
                    let fixed = 5 + digits(g.tabs) + counts;
                    let room = l.cell.saturating_sub(fixed);
                    let (cut, shown) = if name <= room {
                        (0, name)
                    } else {
                        let at = room.saturating_sub(1).max(1);
                        (at, at + 1)
                    };
                    let w = &mut want[g.first_tab as usize];
                    w[W_HL] = number(line as u16);
                    w[W_HC] = number(e.col + 1);
                    w[W_M] = counted(cut);
                    w[W_PAD] = counted(l.cell.saturating_sub(fixed + shown));
                }
            }
            grid::Holds::Pills { .. }
            | grid::Holds::Remote { .. }
            | grid::Holds::RemoteHeader { .. } => {}
        }
    }
}

/// What a release on a blank of the bar means to a dragged tab (nix/tmux/drag.nix; a pill and a group's name have ranges of their own):
/// ` LINE=ZONE ` for each layout line that is one group's (`@ID` of its first tab: ids only, a name is never in a format's command), a
/// machine's block's pills (`m@ID`: no group for a view tab of that machine, a block that is no group for any other tab, drag.nix zoneOf) or
/// no group's (`none`). A line of folded entries says nothing. Empty in the form off, which shows no group: there a drop changes none.
fn drop_zones(layout: &Layout, tabs: &[Tab], form: Form) -> String {
    if form == Form::Off {
        return String::new();
    }
    let mut out = " ".to_owned();
    for (n, line) in (0..).zip(&layout.lines) {
        let group = match line.holds {
            // a line of other machines' sessions says nothing either: a drop there changes no group
            grid::Holds::Folded { .. }
            | grid::Holds::Remote { .. }
            | grid::Holds::RemoteHeader { .. } => continue,
            grid::Holds::Header { group } => Some(group),
            grid::Holds::Pills { group } => group,
        };
        let first = group.map(|g| &tabs[layout.groups[usize::from(g)].first_tab as usize]);
        let _ = match first {
            // a machine's block's pills (drag.nix atPill); its header line is its name
            Some(t)
                if !matches!(line.holds, grid::Holds::Header { .. })
                    && t.group.is_some_and(|k| k.starts_with(MACHINE)) =>
            {
                write!(out, "{n}=m@{} ", t.id)
            }
            Some(t) => write!(out, "{n}=@{} ", t.id),
            None => write!(out, "{n}=none "),
        };
    }
    out
}

/// The command lists that bring the server to the layout: nothing where it is there already.
pub fn plan(out: &str, nonce: &str, looks: &Looks) -> Vec<Vec<String>> {
    plan_with(out, nonce, looks, None).0
}

/// `plan` at `now` (seconds since the epoch), for the service's lease.
pub fn plan_at(out: &str, nonce: &str, looks: &Looks, now: u64) -> Vec<Vec<String>> {
    plan_sized(out, nonce, looks, None, PICTURE_MAX, now).0
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Where this server's pictures go, and whether a file is there already (a frame drawn before is known by its name alone).
pub struct Pictures<'a> {
    pub dir: &'a Path,
    pub there: &'a dyn Fn(&Path) -> bool,
    /// Now, in seconds since the epoch, as `#{client_created}`.
    pub now: u64,
}

/// A client this young gets its picture without the kitty graphics feature: the feature comes with the terminal's answer to tmux's query,
/// after the attach's layout (measured in kitty 0.51.1: the client read `picture 0` until the next layout), and no hook fires then. tmux
/// keeps the picture and draws it once the feature is there. An older client without it never shows one, and none is drawn for it.
const YOUNG_S: u64 = 10;

/// The frames to write before the commands run, and every client's frame now, for `picture::sweep`.
#[derive(Default)]
pub struct Frames {
    pub writes: Vec<(PathBuf, Vec<u8>)>,
    pub keep: Vec<(String, u64)>,
}

/// 0003's TTY_PICTURE_MAX: tmux refuses a larger file, and the list stops there.
const PICTURE_MAX: usize = 128 * 1024;
/// In the record (`SENT`): the client's picture was removed (an empty `-P`), its frame being over `PICTURE_MAX`.
const GONE: &str = "-";

/// `plan`, and with `pictures` each client's picture where this tmux has them (picture.rs): the pictures' `refresh-client -P` come after
/// every other write, so a refused one (a client gone meanwhile: it has no -q) ends the list after the status each frame is drawn for.
pub fn plan_with(
    out: &str,
    nonce: &str,
    looks: &Looks,
    pictures: Option<&Pictures>,
) -> (Vec<Vec<String>>, Frames) {
    let now = pictures.map_or_else(unix_now, |p| p.now);
    plan_sized(out, nonce, looks, pictures, PICTURE_MAX, now)
}

/// `plan_with` with the largest frame tmux takes.
fn plan_sized(
    out: &str,
    nonce: &str,
    looks: &Looks,
    pictures: Option<&Pictures>,
    max: usize,
    now: u64,
) -> (Vec<Vec<String>>, Frames) {
    let read = parse(out, nonce, now);
    let mut commands = Vec::new();
    let mut frames = Frames::default();
    let mut shapes = Vec::new();
    let mut record: Option<Vec<(String, String)>> = None;
    if !read.ours {
        return (commands, frames);
    }
    // each take only where the tab is as it was read (its group and its mark): a person's set or clear since, between this read and this
    // write, stands (re-audit L4; the agent's check-and-set: what was read goes in as words, the check compares options, no value is ever
    // a format), and so does the agent's restore of the groups after a restart, which writes the group and the mark in one list. The check and
    // its writes are one command list: no other client's command runs between them. Sent last (audit of the upgrade, 7): a tab closed since
    // the read fails its `-t` and ends the rest of its list, which is then only the other takes.
    let mut takes = Vec::new();
    for &(id, group, was, mark) in &read.takes {
        let mut expect = |o: &str, v: &str| {
            takes.push(if v.is_empty() {
                words(&["set-option", "-wqu", "-t", id, o])
            } else {
                words(&["set-option", "-wq", "-t", id, o, v])
            });
        };
        expect(GEXPECT, was);
        expect(TEXPECT, mark);
        let then = match group {
            Some(g) => words(&[
                "set-option",
                "-wq",
                "-t",
                id,
                crate::group::OPTION,
                g,
                ";",
                "set-option",
                "-wq",
                "-t",
                id,
                TAKEN,
                g,
            ]),
            None => words(&[
                "set-option",
                "-wqu",
                "-t",
                id,
                crate::group::OPTION,
                ";",
                "set-option",
                "-wqu",
                "-t",
                id,
                TAKEN,
            ]),
        };
        let mut list = String::new();
        crate::line::list(&mut list, &then);
        takes.push(words(&["if-shell", "-F", "-t", id, TAKE_IF, &list]));
        takes.push(words(&["set-option", "-wqu", "-t", id, GEXPECT]));
        takes.push(words(&["set-option", "-wqu", "-t", id, TEXPECT]));
    }
    if read.at != read.settings {
        commands.push(words(&[
            "set-option",
            "-gq",
            "@daneel_rows_at",
            read.settings,
        ]));
    }
    // every group of the server at once: a group has one colour in all its sessions
    let mut names: Vec<&str> = Vec::new();
    for w in &read.windows {
        if !w.group.is_empty() && !names.contains(&w.group) {
            names.push(w.group);
        }
    }
    // a group only other machines have takes its colour after this machine's, kept as theirs are: a remote pill draws in its group's
    for r in &read.remote {
        if let Some(g) = r.group
            && !names.contains(&g)
        {
            names.push(g);
        }
    }
    let colours = crate::group::slots(&names, looks, read.kept);
    let slot_of = |name: &str| {
        names
            .iter()
            .zip(&colours)
            .find(|n| *n.0 == name)
            .map_or(0, |n| *n.1)
    };
    let mut kept = String::new();
    // a machine's block is no group: never in the server's group colours (`MACHINE`; `#` would also end its entry there)
    for (name, slot) in names.iter().zip(&colours) {
        if looks.of(name).slot == 0 && !name.starts_with(MACHINE) {
            let _ = write!(kept, "{slot} {name}#");
        }
    }
    if kept != read.kept {
        commands.push(words(&["set-option", "-gq", crate::group::KEPT, &kept]));
    }
    // The status writes a stock tmux would refuse, after every other write: a refused one ends its list (a room of 13 set by hand, or wrong)
    let mut over: Vec<Vec<String>> = Vec::new();
    // each client's picture and its record, after all of them (`plan_with`)
    let mut pics: Vec<Vec<String>> = Vec::new();
    // the sessions whose own variables were written (remote.rs): no hook redraws a status line for a variable, so their clients' are drawn
    // again, last (a client gone meanwhile fails its refresh and ends that list, after everything else)
    let mut redrawn: Vec<&str> = Vec::new();
    // the session that asks for the server's room (`ROOM`), one for all, and its status
    let mut probe: Option<(&str, u16)> = None;
    let mut layout = Layout::default();
    // one layout for a session, and for all of a group, which have their windows in common: for the client that was used last
    let key = |s: &Session| -> String {
        if s.group.is_empty() {
            s.id.to_owned()
        } else {
            format!("g{}", s.group)
        }
    };
    let mut done = HashSet::new();
    let mut placed: HashSet<&str> = HashSet::new();
    // the remote sessions a folded entry or a header counts, of every session's layout (remote.rs `COUNTED`)
    let mut far_counted: Vec<u8> = Vec::new();
    for first in &read.sessions {
        let k = key(first);
        if !done.insert(k.clone()) {
            continue;
        }
        let all: Vec<&Session> = read.sessions.iter().filter(|s| key(s) == k).collect();
        let clients = || {
            read.clients
                .iter()
                .filter(|c| all.iter().any(|s| s.id == c.session))
        };
        let Some(last) = clients().max_by_key(|c| c.activity) else {
            continue;
        };
        let session = all
            .iter()
            .find(|s| s.id == last.session)
            .copied()
            .unwrap_or(first);
        // A view hidden (bar.nix hiddenTab) by every client of these sessions takes no room; the current tab is always drawn (audit D4e-2)
        let hidden = |w: &Window| {
            !w.host.is_empty()
                && !w.active
                && !w.here
                && clients().all(|c| {
                    let mut records = read.hidden.split('␞');
                    records.any(|r| r.split_once(' ') == Some((c.key, w.host)))
                })
        };
        let mine: Vec<usize> = (0..read.windows.len())
            .filter(|&i| {
                let w = &read.windows[i];
                w.session == session.id && !hidden(w)
            })
            .collect();
        let tabs: Vec<Tab> = mine
            .iter()
            .map(|&i| {
                let w = &read.windows[i];
                Tab {
                    id: w.id.trim_start_matches('@').parse().unwrap_or(0),
                    index: w.index,
                    name_width: w.name_width,
                    group: (!w.group.is_empty()).then_some(w.group),
                    host_chip: !w.host.is_empty() && !no_chip(&read, w.group),
                    state: w.state,
                    // the current tab's format takes the chip's room itself: no hook fires when the chip comes (bar.nix)
                    ctx_chip: false,
                }
            })
            .collect();
        let mut groups: Vec<Group> = Vec::new();
        for &i in &mine {
            let w = &read.windows[i];
            if !w.group.is_empty() && !groups.iter().any(|g| g.name == w.group) {
                let look = looks.of(w.group);
                groups.push(Group {
                    name: w.group,
                    width: w.group_width,
                    slot: names
                        .iter()
                        .zip(&colours)
                        .find(|n| *n.0 == w.group)
                        .map_or(0, |n| *n.1),
                    folded: look.folded,
                });
            }
        }
        let current = mine.iter().map(|&i| &read.windows[i]).find(|w| w.active);
        let top: u16 = session.now[S_TOP].parse().unwrap_or(0);
        let far = Far::of(
            &read,
            session.id,
            &groups,
            &|host| {
                clients().all(|c| {
                    let mut records = read.hidden.split('␞');
                    records.any(|r| r.split_once(' ') == Some((c.key, host)))
                })
            },
            &slot_of,
        );
        layout.compute(&Input {
            // every pill has one blank column before it
            width: last.width.saturating_sub(1),
            form: read.form,
            cell_min: read.cell_min,
            rows_max: read.rows_max,
            top,
            current: current.map_or(0, |w| w.index),
            tabs: &tabs,
            groups: &groups,
            remote: &far.input,
            blocks: &far.widths,
            machines_from: far.machines_from,
        });
        // a group's other machines' sessions are counted with its tabs (a header's and a folded entry's counts, and the entry's width)
        if !far.records.is_empty() {
            for b in &mut layout.groups {
                let name = tabs[b.first_tab as usize].group.unwrap_or("");
                if b.folded || read.form == Form::Header {
                    for (r, input) in far.records.iter().zip(&far.input) {
                        if *input == Remote::Group(name) && !far_counted.contains(&r.id) {
                            far_counted.push(r.id);
                        }
                    }
                }
                let (n, c) = far.counted(name, &read.urgent);
                b.tabs += n;
                b.counts.blocked += usize::from(c[0]);
                b.counts.error += usize::from(c[1]);
                b.counts.done += usize::from(c[2]);
                b.counts.working += usize::from(c[3]);
            }
        }
        // a tab switch brings the current tab's line into view; else the wheel's place stays
        let id = current.map_or("", |w| w.id);
        if session.now[S_CUR] != id
            && let Some(line) = layout.current_line
        {
            let lines = layout.lines.len() as u16;
            layout.show(grid::follow_top(layout.top, line, lines, read.rows_max));
        }

        // each block's key, name and chip rule, once a block (DANEEL_ALIASES is read for a machine's)
        let named: Vec<(&str, &str, bool)> = layout
            .groups
            .iter()
            .map(|b| {
                let key = tabs[b.first_tab as usize].group.unwrap_or("");
                (key, shown_name(read.aliases, key), no_chip(&read, key))
            })
            .collect();
        let mut want: Vec<[String; WINDOW_OPTIONS.len()]> = vec![Default::default(); mine.len()];
        for (n, (w, want)) in layout.windows.iter().zip(&mut want).enumerate() {
            want[W_LINE] = number(w.line);
            want[W_COL] = number(w.col + 1);
            want[W_SLOT] = counted(u16::from(w.slot));
            want[W_FOLD] = flag(w.folded);
            want[W_FIRST] = flag(w.first && read.form == Form::Side);
            // a name of one column would be drawn whole: `=/0/…` does not cut (measured on 3.8a)
            want[W_N] = if w.n < 2 && w.cut {
                String::new()
            } else {
                number(w.n)
            };
            want[W_PLATE] = flag(read.windows[mine[n]].asked);
            if let Some(g) = w.group {
                want[W_GI] = number(g);
                let block = &layout.groups[usize::from(g)];
                // only a machine's block: a group is named by its @daneel_group (bar.nix falls back to it), and three options more on
                // every grouped window made every lookup of a redraw dearer (checks.tmux-bar, the worst form at 60 tabs: 6.17 -> 6.43)
                let (key, name, nochip) = named[usize::from(g)];
                if key.starts_with(MACHINE) {
                    want[W_KEY] = key.to_owned();
                    want[W_NAME] = name.to_owned();
                    want[W_NOCHIP] = flag(nochip);
                }
                if block.first_tab as usize == n {
                    let c = block.counts;
                    want[W_CT] = number(block.tabs);
                    for (at, count) in [c.blocked, c.error, c.done, c.working]
                        .into_iter()
                        .enumerate()
                    {
                        want[W_CA + at] = counted(count as u16);
                    }
                }
            }
        }
        heads(&layout, &read, &mine, &mut want);
        for (&i, want) in mine.iter().zip(&want) {
            let w = &read.windows[i];
            if placed.insert(w.id) {
                changes(&mut commands, "-w", w.id, &WINDOW_OPTIONS, &w.now, want);
            }
        }
        // a view no longer drawn
        for w in read.windows.iter().filter(|w| w.session == session.id) {
            if !w.now[W_LINE].is_empty() && placed.insert(w.id) {
                let none: [String; WINDOW_OPTIONS.len()] = Default::default();
                changes(&mut commands, "-w", w.id, &WINDOW_OPTIONS, &w.now, &none);
            }
        }

        let lines = layout.lines.len() as u16;
        let shown = layout.rows.max(1);
        let mut geometry = "1".to_owned();
        for p in layout.pills() {
            let _ = write!(
                geometry,
                " @{}:{}:{}:{}:{}",
                p.id,
                p.line,
                p.col + 1,
                p.width,
                p.slot
            );
        }
        // other machines' pills (remote.rs), with ids past every window's: the highest window id and one, and its record's I
        let base = read
            .windows
            .iter()
            .filter_map(|w| w.id.trim_start_matches('@').parse::<u32>().ok())
            .max()
            .map_or(0, |m| m + 1);
        for (i, at) in layout.remote.iter().enumerate() {
            if let (true, Some(r)) = (at.shown, far.records.get(i)) {
                let _ = write!(
                    geometry,
                    " @{}:{}:{}:{}:{}",
                    base + u32::from(r.id),
                    at.line,
                    at.col + 1,
                    layout.cell,
                    far.slots.get(i).copied().unwrap_or(0)
                );
            }
        }
        let line = |k: u16| number(layout.top + k);
        let headed = |x: &grid::Line| {
            matches!(
                x.holds,
                grid::Holds::Header { .. } | grid::Holds::Folded { .. }
            )
        };
        let mut heads = " ".to_owned();
        for (n, _) in layout.lines.iter().enumerate().filter(|(_, x)| headed(x)) {
            let _ = write!(heads, "{n} ");
        }
        let has_head = |k: u16| {
            flag(
                layout
                    .lines
                    .get(usize::from(layout.top + k))
                    .is_some_and(headed),
            )
        };
        let mut values = vec![number(lines), number(shown), number(layout.top)];
        values.extend((0..grid::ROWS_MAX).map(line));
        values.extend([
            id.to_owned(),
            number(layout.cell),
            number(layout.cols),
            number(layout.side),
            flag(lines > shown),
            geometry,
            heads,
            drop_zones(&layout, &tabs, read.form),
        ]);
        values.extend((0..grid::ROWS_MAX).map(has_head));
        let lines_of = far.lines(&layout, &read);
        let mut alone = String::new();
        for (n, x) in layout.lines.iter().enumerate() {
            if !x.local {
                let _ = write!(alone, " {n}");
            }
        }
        if !alone.is_empty() {
            alone.push(' ');
        }
        values.push(alone);
        let remote_only = |k: u16| {
            flag(
                layout
                    .lines
                    .get(usize::from(layout.top + k))
                    .is_some_and(|x| !x.local),
            )
        };
        values.extend((0..grid::ROWS_MAX).map(remote_only));
        debug_assert_eq!(values.len(), SESSION_OPTIONS.len());
        for s in &all {
            // a session of the group with no bar (a view's, status off) keeps none: its status set here gave it one, and its client then
            // counted as one with a bar and laid the others out at its width (measured on 3.8a: the view's session at status 4)
            if s.status == "off" {
                continue;
            }
            // The line of what happened while away, between the tabs and the machines: under four lines of tabs whatever bar.rows_max says, and
            // above that only while the tabs take fewer than it, so it does not make a tall bar taller and resize the panes each time
            let roomy = shown < read.rows_max.max(STOCK_ROOM - 1);
            let status = shown + 1 + u16::from(roomy && s.away);
            if read.tries && probe.is_none() {
                probe = Some((s.id, status));
            }
            let differs = s.status != status.to_string();
            // where a status over 5 is written, the lines shown are said after it, not here
            let apart = if differs && status > STOCK_ROOM {
                S_SHOWN
            } else {
                SESSION_OPTIONS.len()
            };
            for r in [
                0..apart,
                SESSION_OPTIONS.len().min(apart + 1)..SESSION_OPTIONS.len(),
            ] {
                let (names, now) = (&SESSION_OPTIONS[r.clone()], &s.now[r.clone()]);
                changes(&mut commands, "", s.id, names, now, &values[r]);
            }
            if lines_of.write(&mut commands, s, layout.top) {
                redrawn.push(s.id);
            }
            if differs {
                let n = number(status);
                // Over 5 the room goes with it: refused (a room of 13 on a stock server, set by hand or wrong), the room is left at 5 and the next
                // run clamps. It leads with the unset of @daneel_gcur, so that run follows the current tab again (this one may have laid out for
                // twelve lines); and the unset, without -q, ends the list where the session is gone, before a room of 5 that would stay on our
                // tmux
                if status > STOCK_ROOM {
                    let (lines, stock) = (number(shown), number(STOCK_ROOM));
                    let patched = number(PATCHED_ROOM);
                    let (shown_at, cur_at) = (SESSION_OPTIONS[S_SHOWN], SESSION_OPTIONS[S_CUR]);
                    let all: [&[&str]; 6] = [
                        &["set-option", "-u", "-t", s.id, cur_at],
                        &["set-option", "-gq", ROOM, &stock],
                        &["set-option", "-t", s.id, "status", &n],
                        &["set-option", "-gq", ROOM, &patched],
                        &["set-option", "-t", s.id, shown_at, &lines],
                        &["set-option", "-t", s.id, cur_at, &values[S_CUR]],
                    ];
                    over.push(words(&all.join(&";")));
                } else {
                    commands.push(words(&["set-option", "-q", "-t", s.id, "status", &n]));
                }
            }
            let (Some(p), Some(paint)) = (pictures, &read.paint) else {
                continue;
            };
            if record.is_none() {
                // what tmux has, of the clients there now
                record = Some(
                    read.sent
                        .split(' ')
                        .filter_map(|t| t.split_once('='))
                        .filter(|(c, _)| read.clients.iter().any(|x| x.key == *c))
                        .map(|(c, k)| (c.to_owned(), k.to_owned()))
                        .collect(),
                );
            }
            let record = record.as_mut().unwrap_or_else(|| unreachable!());
            for c in read.clients.iter().filter(|c| {
                let young = c
                    .key
                    .split_once('.')
                    .and_then(|(_, t)| t.parse::<u64>().ok())
                    .is_some_and(|t| p.now < t + YOUNG_S);
                c.session == s.id
                    && c.pictures
                    && (c.kitty || young)
                    && c.cell.0 > 0
                    && c.cell.1 > 0
            }) {
                let current = read
                    .windows
                    .iter()
                    .find(|w| w.session == c.session && w.active)
                    .and_then(|w| w.id.trim_start_matches('@').parse().ok());
                // views this client alone hides (those every client hides are not in the layout): bar.nix hiddenTab, as `hidden` above
                let hides = |id: u32| {
                    read.windows.iter().any(|w| {
                        w.session == c.session
                            && !w.host.is_empty()
                            && !w.active
                            && !w.here
                            && w.id.trim_start_matches('@').parse() == Ok(id)
                            && read
                                .hidden
                                .split('␞')
                                .any(|r| r.split_once(' ') == Some((c.key, w.host)))
                    })
                };
                // no record anywhere: nothing is parsed
                let sel = if read.selected.is_empty() {
                    crate::select::Selection::default()
                } else {
                    crate::select::parse(read.selected, c.name)
                };
                let chosen = &sel.chosen;
                let held = (read.holder == c.name)
                    .then(|| read.held.trim_start_matches('@').parse().ok())
                    .flatten();
                let flags = |id: u32| {
                    let asked = read.windows.iter().any(|w| {
                        w.asked
                            && w.session == c.session
                            && w.id.trim_start_matches('@').parse() == Ok(id)
                    });
                    crate::picture::Flags {
                        chosen: chosen.contains(&id),
                        ask: asked,
                        lifted: held == Some(id),
                    }
                };
                let far_chosen = |i: usize| {
                    !sel.remote.is_empty()
                        && far
                            .records
                            .get(i)
                            .is_some_and(|r| sel.remote.contains(&crate::remote::key(r)))
                };
                crate::picture::shapes(
                    &layout,
                    read.form,
                    c.width,
                    current,
                    &hides,
                    &flags,
                    &crate::picture::Far {
                        slots: &far.slots,
                        blocks: &far.blocks,
                        more: far.more(&layout, &read).1.map(usize::from),
                        chosen: &far_chosen,
                    },
                    &mut shapes,
                );
                let frame = crate::picture::Frame {
                    shapes: &shapes,
                    cols: c.width,
                    lines: status,
                    cw: c.cell.0,
                    ch: c.cell.1,
                    paint,
                };
                let key = frame.key();
                frames.keep.push((c.key.to_owned(), key));
                let mut hex = format!("{key:016x}");
                if record.iter().any(|(x, k)| x == c.key && *k == hex) {
                    continue;
                }
                let path = crate::picture::path(p.dir, c.key, key);
                let mut sent_path = path.to_string_lossy().into_owned();
                if !(p.there)(&path) {
                    let png = frame.png();
                    if png.len() <= max {
                        frames.writes.push((path.clone(), png));
                    } else if record.iter().any(|(x, k)| x == c.key && k == GONE) {
                        continue;
                    } else {
                        // 0003 keeps a client's picture until an empty one removes it: the old one would stay under a layout that moved on,
                        // so it goes, once, and the bar is text until a frame fits
                        sent_path.clear();
                        hex = GONE.to_owned();
                    }
                }
                let mut value = String::new();
                for (x, k) in record.iter().filter(|(x, _)| x != c.key) {
                    let _ = write!(value, " {x}={k}");
                }
                let _ = write!(value, " {}={hex}", c.key);
                let file = sent_path;
                // the picture and its record in one command, and only while the bar is on: a layout that read before the undo sent -P after
                // it (audit: 9 of 40 forced); a list split by size never parts them
                pics.push(vec![
                    "if-shell".to_owned(),
                    "-F".to_owned(),
                    "#{@daneel_rows}".to_owned(),
                    crate::line::picture(c.name, &file, SENT, &value),
                ]);
                record.retain(|(x, _)| x != c.key);
                record.push((c.key.to_owned(), hex));
            }
        }
    }
    far_counted.sort_unstable();
    let mut said = String::new();
    for id in &far_counted {
        let _ = write!(said, " {id}");
    }
    if !said.is_empty() {
        said.push(' ');
    }
    if said != read.counted {
        commands.push(if said.is_empty() {
            words(&["set-environment", "-gu", crate::remote::COUNTED])
        } else {
            words(&["set-environment", "-gh", crate::remote::COUNTED, &said])
        });
    }
    let dropped = far_dropped(&read);
    if !dropped.is_empty() {
        commands.push(crate::select::far_pruned(&dropped));
    }
    commands.append(&mut over);
    // one command to `lists`, which never splits it: see `ROOM`
    if let Some((id, status)) = probe {
        let n = number(status);
        let (stock, patched) = (number(STOCK_ROOM), number(PATCHED_ROOM));
        let back = ["set-option", "-t", id, "status", &n];
        let all: [&[&str]; 6] = [
            &back,
            &["set-option", "-gq", ROOM, &stock],
            &["set-option", "-t", id, "status", &patched],
            &back,
            &["set-option", "-gq", ROOM, &patched],
            &["run-shell", "-b", "#{@daneel_rows}"],
        ];
        commands.push(words(&all.join(&";")));
    }
    commands.append(&mut pics);
    for c in read.clients.iter().filter(|c| redrawn.contains(&c.session)) {
        commands.push(words(&["refresh-client", "-S", "-t", c.name]));
    }
    // after the takes the clients again: a tab's group name is drawn from @daneel_group (bar.nix bname), which a take writes after the first
    // refresh (the audit of the repair)
    if !takes.is_empty() {
        commands.append(&mut takes);
        // a client of a session drawn again, or of one that holds a taken tab (its lines may be the same as written: the audit of the repair)
        let holds = |s: &str| {
            read.takes
                .iter()
                .any(|t| read.windows.iter().any(|w| w.id == t.0 && w.session == s))
        };
        for c in read
            .clients
            .iter()
            .filter(|c| redrawn.contains(&c.session) || holds(c.session))
        {
            commands.push(words(&["refresh-client", "-S", "-t", c.name]));
        }
    }
    (commands, frames)
}

/// Other machines' sessions for one session's layout (remote.rs): not one whose view tab is in this session (its tab's `@daneel_target`
/// says so; another session keeps its pill, whose press goes to the view), nor one of a machine that every client here hides (bar.nix
/// hiddenTab's rule for a view). Their blocks in crate::blocks's order, this session's groups in the bar's order (P1's audit, NIT 3).
struct Far<'a> {
    records: Vec<&'a crate::remote::Record<'a>>,
    input: Vec<Remote<'a>>,
    widths: Vec<u16>,
    /// The first of `widths`' blocks that is a machine's (grid `machines_from`).
    machines_from: u16,
    /// Each block's name as its line shows it: a group's, or its machine's alias.
    names: Vec<&'a str>,
    /// The colour slot of each record (its group's, the server's colours: `group::slots`; 0: in no group) and of each block (0: a machine's).
    slots: Vec<u8>,
    blocks: Vec<u8>,
}

/// A view's target, `HOST/SERVER/PANE`, is that session's.
fn targets(target: &str, r: &crate::remote::Record) -> bool {
    let mut f = target.split('/');
    f.next() == Some(r.host)
        && f.next() == Some(r.server)
        && f.next().and_then(|p| p.parse::<u32>().ok()) == Some(r.pane)
        && f.next().is_none()
}

/// `hosts.<n>.alias` as DANEEL_ALIASES has it (`␞NAME␟ALIAS`, bar.nix hostLabel), checked as the configuration checks one, else the name.
fn label<'a>(aliases: &'a str, host: &'a str) -> &'a str {
    aliases
        .split('␞')
        .filter_map(|r| r.split_once('␟'))
        .find(|(n, _)| *n == host)
        .map(|(_, a)| a)
        .filter(|a| daneel_core::config::valid_label(a))
        .unwrap_or(host)
}

impl<'a> Far<'a> {
    fn of(
        read: &'a Read<'a>,
        session: &str,
        groups: &[Group<'a>],
        hidden: &dyn Fn(&str) -> bool,
        slot_of: &dyn Fn(&str) -> u8,
    ) -> Far<'a> {
        use crate::blocks::{Block as B, Held, blocks};
        let mut far = Far {
            records: Vec::new(),
            input: Vec::new(),
            widths: Vec::new(),
            names: Vec::new(),
            slots: Vec::new(),
            machines_from: 0,
            blocks: Vec::new(),
        };
        if read.rpaint.is_none() {
            return far;
        }
        far.records = read
            .remote
            .iter()
            .filter(|r| {
                !read
                    .windows
                    .iter()
                    .any(|w| w.session == session && targets(w.target, r))
                    && !hidden(r.host)
            })
            .collect();
        let local: Vec<&'a str> = groups.iter().map(|g| g.name).collect();
        // a pill in no group of a machine whose block this session has (its view tabs in no group): in that block, one block of that
        // machine, not two of one name
        let of_machine = |host: &str| {
            local
                .iter()
                .copied()
                .find(|l| l.strip_prefix(MACHINE) == Some(host))
        };
        let block_of = |r: &crate::remote::Record<'a>| r.group.or_else(|| of_machine(r.host));
        let mut held: Vec<Held<'a>> = Vec::new();
        for r in &far.records {
            match held.iter_mut().find(|h| h.host == r.host) {
                Some(h) => h.groups.push(block_of(r)),
                None => held.push(Held {
                    host: r.host,
                    groups: vec![block_of(r)],
                }),
            }
        }
        let order = if read.form == Form::Off {
            Vec::new()
        } else {
            blocks(None, &local, &held)
        };
        let rest = &order[local.len().min(order.len())..];
        far.machines_from = rest
            .iter()
            .position(|b| matches!(b, B::Machine(_)))
            .unwrap_or(rest.len()) as u16;
        // the form off has no groups: no colour either
        let slot = |g: Option<&str>| g.filter(|_| read.form != Form::Off).map_or(0, slot_of);
        for b in rest {
            let name = match *b {
                B::Group(g) => g,
                B::Machine(h) => label(read.aliases, held[h].host),
            };
            far.blocks.push(match *b {
                B::Group(g) => slot(Some(g)),
                B::Machine(_) => 0,
            });
            far.names.push(name);
            far.widths
                .push(daneel_term::columns(name).min(usize::from(u16::MAX)) as u16);
        }
        let host_of = |h: &str| held.iter().position(|x| x.host == h);
        for r in &far.records {
            let joins = match block_of(r) {
                Some(g) if local.contains(&g) => Remote::Group(g),
                _ => {
                    let at = rest.iter().position(|b| match (*b, r.group) {
                        (B::Group(g), Some(rg)) => g == rg,
                        (B::Machine(h), None) => Some(h) == host_of(r.host),
                        _ => false,
                    });
                    Remote::Block(at.unwrap_or(0) as u16)
                }
            };
            far.input.push(joins);
            far.slots.push(slot(block_of(r)));
        }
        far
    }

    /// Of a group of this session: its other machines' sessions, and how many of them ask, failed, are done and work as of this layout (the
    /// service's states, remote.rs `urgent`): a header and a folded group's entry count them with its tabs (the plan's folded counts).
    fn counted(&self, group: &str, urgent: &[&str]) -> (u16, [u16; 4]) {
        let (mut n, mut c) = (0u16, [0u16; 4]);
        for (r, input) in self.records.iter().zip(&self.input) {
            if *input != Remote::Group(group) {
                continue;
            }
            n += 1;
            let at = match urgent.get(usize::from(r.id)).copied() {
                Some("_ask_") => 0,
                Some("_error_") => 1,
                Some("_done_") => 2,
                Some("_busy_") => 3,
                _ => continue,
            };
            c[at] += 1;
        }
        (n, c)
    }

    /// The `+N` and the session whose pill says it: the grid's for its lines, and the service's for the sessions past remote::MAX.
    fn more(&self, layout: &Layout, read: &Read) -> (u16, Option<u16>) {
        let (mut more, mut more_at) = (layout.remote_more, layout.more_at);
        if read.remote_more > 0 {
            if more_at.is_none() {
                more_at = (0..layout.remote.len())
                    .rev()
                    .find(|&i| layout.remote[i].shown)
                    .map(|i| i as u16);
                more = u16::from(more_at.is_some());
            }
            more = more.saturating_add(read.remote_more);
        }
        (more, more_at)
    }

    /// Each layout line's texts of remote pills (remote.rs: the cells', the picture's and their two hover texts), under grid::REMOTE_LINES and
    /// remote::X_MAX bytes; the hover's columns; the marks' formats of the states on hidden lines.
    fn lines(&self, layout: &Layout, read: &Read) -> Lines {
        use crate::remote;
        let mut out = Lines::default();
        let Some(p) = read.rpaint.filter(|_| !self.records.is_empty()) else {
            return out;
        };
        let (more, more_at) = self.more(layout, read);
        let looks: Vec<remote::Look> = self
            .slots
            .iter()
            .map(|&s| remote::Look::of(&p, s, read.style, read.tinted))
            .collect();
        let colour = |slot: u8| {
            p.groups
                .zip(usize::from(slot).checked_sub(1).filter(|&s| s < 8))
                .map_or(p.dim, |(g, s)| g[s])
        };
        let total = layout.lines.len() as u16;
        let mut piece = String::new();
        let mut shown_ids = String::new();
        for (l, line) in (0..grid::REMOTE_LINES).zip(&layout.lines) {
            // X, P, V, W
            let mut x: [String; 4] = Default::default();
            let (block, header) = match line.holds {
                grid::Holds::Remote { block } => (Some(block), false),
                grid::Holds::RemoteHeader { block } => (Some(block), true),
                _ => (None, false),
            };
            let bslot = block
                .and_then(|b| self.blocks.get(usize::from(b)))
                .copied()
                .unwrap_or(0);
            if block.is_some() && bslot > 0 {
                // a group's line, its tint across it in cells, as bar.nix `wholeLine` (the picture draws it there)
                if let Some(t) = remote::Look::of(&p, bslot, read.style, read.tinted).ground {
                    for k in [0, 2] {
                        let _ = write!(x[k], "#[fill={t}]#[bg={t}]");
                    }
                }
            }
            if header {
                let name = block
                    .and_then(|b| self.names.get(usize::from(b)))
                    .copied()
                    .unwrap_or("");
                for one in &mut x {
                    remote::named(one, name, 0, colour(bslot), true);
                }
                out.x.push((l, x));
                continue;
            }
            let mut any = false;
            let mut full = [false; 2];
            shown_ids.clear();
            for (i, at) in layout.remote.iter().enumerate() {
                if !at.shown || at.line != l {
                    continue;
                }
                let first = !any;
                if first && !line.local && layout.side > 0 {
                    // the line's first blank and the side column, as bar.nix `pre` draws them before a line's first pill
                    for one in &mut x {
                        one.push(' ');
                        match line.side {
                            grid::SideName::Remote(b) => {
                                let name = self.names.get(usize::from(b)).copied().unwrap_or("");
                                remote::named(one, name, layout.side - 1, colour(bslot), false);
                            }
                            _ => one.extend(std::iter::repeat_n(' ', usize::from(layout.side - 1))),
                        }
                    }
                }
                any = true;
                let r = self.records[i];
                let look = looks.get(i).copied().unwrap_or(remote::Look::plain(&p));
                let col = at.col + 1;
                for pic in [false, true] {
                    let k = usize::from(pic);
                    if full[k] {
                        continue;
                    }
                    piece.clear();
                    if more_at == Some(i as u16) {
                        remote::more(&mut piece, more, layout.cell, &p, read.bare, pic);
                    } else {
                        let name = label(read.aliases, r.host);
                        let window = read.names.get(usize::from(r.id)).copied().unwrap_or("");
                        remote::pill(
                            &mut piece,
                            r,
                            layout.cell,
                            name,
                            window,
                            &p,
                            &look,
                            read.bare,
                            pic,
                        );
                    }
                    let ground = match look.ground {
                        Some(g) if !pic && more_at != Some(i as u16) => format!("#[bg={g}]"),
                        _ => String::new(),
                    };
                    let hover_at = x[2 + k].len();
                    remote::hoverable(
                        &mut x[2 + k],
                        r.id,
                        l,
                        col,
                        first && !line.local,
                        &ground,
                        &piece,
                    );
                    if x[k].len() + piece.len() > remote::X_MAX || x[2 + k].len() > remote::V_MAX {
                        x[2 + k].truncate(hover_at);
                        full[k] = true;
                        continue;
                    }
                    x[k].push_str(&piece);
                }
                if full[0] {
                    break;
                }
                let _ = write!(out.g, " o{}={col}", r.id);
                if more_at != Some(i as u16) {
                    let _ = write!(shown_ids, "#{{DANEEL_RMT_U{}}}", r.id);
                }
            }
            if !any {
                continue;
            }
            // the states of this line where it is scrolled away (bar.nix markColour), only where it can be: nothing is hidden on a bar
            // of all its lines, a line above the last screenful is never under the lines shown, nor one in the first above them
            if !shown_ids.is_empty() && total > layout.rows {
                // the lease's wrapper and the line's test fit with room (`U_MAX`); past it a line's states are not read
                let room = |f: &String| remote::marks_room(f, &shown_ids);
                if l < total - layout.rows && room(&out.ua) {
                    let _ = write!(
                        out.ua,
                        "#{{?#{{e|<|:{l},#{{@daneel_bar_top}}}},{shown_ids},}}"
                    );
                }
                if l >= layout.rows && room(&out.ub) {
                    let _ = write!(
                        out.ub,
                        "#{{?#{{e|>=|:{l},#{{e|+|:#{{@daneel_bar_top}},#{{@daneel_gshown}}}}}},{shown_ids},}}"
                    );
                }
            }
            out.x.push((l, x));
        }
        if !out.g.is_empty() {
            out.g.push(' ');
        }
        // under the service's lease, as the pills (a format read by #{E:} goes through strftime: `%s`)
        for f in [&mut out.ua, &mut out.ub] {
            if !f.is_empty() {
                *f = format!("#{{?#{{e|<|:%s,#{{DANEEL_UNTIL}}}},{f},}}");
            }
        }
        out
    }
}

/// What a session's variables hold of remote pills (remote.rs): each line's four texts by its layout line, the hover's columns and the marks'
/// formats.
#[derive(Default)]
struct Lines {
    x: Vec<(u16, [String; 4])>,
    g: String,
    ua: String,
    ub: String,
}

/// The four texts of a layout line, by their variables' letters (remote.rs).
const FORMS: [char; 4] = ['X', 'P', 'V', 'W'];

impl Lines {
    /// The writes to `s`'s own variables where they differ from what it holds (`DANEEL_RMT_H`): the lines, the twelve the status lines show
    /// from `top`, the hover's columns, the marks' formats and the mark.
    fn write(&self, commands: &mut Vec<Vec<String>>, s: &Session, top: u16) -> bool {
        let lines = self.x.last().map_or(0, |(l, _)| l + 1);
        let shown: Vec<String> = if self.x.is_empty() {
            Vec::new()
        } else {
            (0..grid::ROWS_MAX)
                .map(|k| crate::remote::shown(top + k))
                .collect()
        };
        let mark = if self.x.is_empty() {
            String::new()
        } else {
            let mut parts: Vec<&str> = self
                .x
                .iter()
                .flat_map(|(_, x)| x.iter().map(String::as_str))
                .collect();
            parts.extend(shown.iter().map(String::as_str));
            let at: Vec<String> = self.x.iter().map(|(l, _)| l.to_string()).collect();
            parts.extend(at.iter().map(String::as_str));
            parts.extend([self.g.as_str(), self.ua.as_str(), self.ub.as_str()]);
            format!("{:016x}:{lines}", crate::remote::hash(&parts))
        };
        if s.remote == mark {
            return false;
        }
        let set = |c: &mut Vec<Vec<String>>, name: String, v: Option<&str>| {
            c.push(match v {
                Some(v) => words(&["set-environment", "-h", "-t", s.id, &name, v]),
                None => words(&["set-environment", "-u", "-t", s.id, &name]),
            });
        };
        let before: u16 = s
            .remote
            .split_once(':')
            .and_then(|(_, n)| n.parse().ok())
            .unwrap_or(0)
            .min(grid::REMOTE_LINES);
        for l in 0..lines.max(before) {
            let v = self.x.iter().find(|(at, _)| *at == l).map(|(_, x)| x);
            if v.is_some() || l < before {
                for (k, form) in FORMS.iter().enumerate() {
                    set(
                        commands,
                        format!("DANEEL_RMT_{form}{l}"),
                        v.map(|x| x[k].as_str()),
                    );
                }
            }
        }
        for k in 0..grid::ROWS_MAX {
            set(
                commands,
                format!("DANEEL_RMT_S{k}"),
                shown.get(usize::from(k)).map(String::as_str),
            );
        }
        for (name, v) in [("G", &self.g), ("UA", &self.ua), ("UB", &self.ub)] {
            set(
                commands,
                format!("DANEEL_RMT_{name}"),
                (!v.is_empty()).then_some(v.as_str()),
            );
        }
        set(
            commands,
            "DANEEL_RMT_H".to_owned(),
            (!mark.is_empty()).then_some(mark.as_str()),
        );
        true
    }
}

/// A picture's command (and its record), as plan_with makes it.
/// R6 of plans' B4: the chosen other machines' sessions (select.rs `~` records) that nothing can show any more, read from what the layout
/// read already (no call more). Kept: all of them while the service's lease does not run (nothing is known), a session the service still
/// pushes, every session of a machine whose pills are dim (not reached: its snapshot is old), and all of them while sessions are past
/// remote::MAX (`+N`: not pushed one by one). Dropped: one that its client hides the machine of (own::hide), a session gone from a reached
/// machine's snapshot or of a server that started again, and a machine that the service pushes nothing of (off the bar by bar.remote, out of
/// the configuration, or no sessions there). A residual: a service just started pushes a machine only once it has answered, so a selection
/// held across a service's restart loses that machine's sessions if a layout runs before. Its cost: no call more (DANEEL_SEL, DANEEL_RMT,
/// DANEEL_HIDDEN and DANEEL_UNTIL were in the one read already), and measured (release build, laptop, 2026-12-27) 5.0 to 5.1 µs for eight
/// chosen sessions among 128 records, 10 ns with none chosen, against the layout's 15 to 27 ms (its plan alone: 0.75 to 0.86 ms).
fn far_dropped<'a>(read: &Read<'a>) -> Vec<(&'a str, &'a str)> {
    if !read.lease || !read.selected.contains('~') {
        return Vec::new();
    }
    crate::select::far_dropped(read.selected, |client, (host, server, pane)| {
        let hidden = read
            .clients
            .iter()
            .find(|c| c.name == client)
            .is_some_and(|c| crate::own::hidden_in(read.hidden, c.key).any(|h| h == host));
        if hidden {
            return false;
        }
        read.remote_more > 0
            || read
                .remote
                .iter()
                .any(|r| r.host == host && ((r.server == server && r.pane == pane) || !r.reached))
    })
}

fn is_picture(c: &[String]) -> bool {
    c[0] == "if-shell" && c.get(3).is_some_and(|l| l.starts_with("refresh-client "))
}

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|&s| s.to_owned()).collect()
}

fn changes(
    commands: &mut Vec<Vec<String>>,
    scope: &str,
    target: &str,
    names: &[&str],
    now: &[&str],
    want: &[String],
) {
    let set = if scope.is_empty() { "-q" } else { "-wq" };
    let unset = if scope.is_empty() { "-qu" } else { "-wqu" };
    for ((&name, &now), want) in names.iter().zip(now).zip(want) {
        if now != want {
            commands.push(if want.is_empty() {
                words(&["set-option", unset, "-t", target, name])
            } else {
                words(&["set-option", set, "-t", target, name, want])
            });
        }
    }
}

/// Under tmux's limit of 16 KiB for a command list from a client ("command too long").
const AT_ONCE: usize = 12 * 1024;
/// And under its limit of words: 1000 of them go, a few more are "command too long" too (measured on 3.8a). The first layout of 60 tabs was
/// 1366 words in 8606 bytes, and wrote nothing.
const MOST_WORDS: usize = 1000;

/// The commands as the arguments of as few `if-shell`s as tmux takes: each goes only while the bar is on, so that a run that read before the
/// undo writes nothing after it (it left a window's pane title row on: the status it wrote resized the windows under hooks not yet gone).
fn lists(commands: &[Vec<String>]) -> Vec<String> {
    let mut lists = Vec::new();
    let mut list = String::new();
    let mut words = 0;
    let mut one = String::new();
    for c in commands {
        one.clear();
        crate::line::list(&mut one, c);
        if (list.len() + one.len() + 3 > AT_ONCE || words + c.len() >= MOST_WORDS)
            && !list.is_empty()
        {
            lists.push(std::mem::take(&mut list));
            words = 0;
        }
        if !list.is_empty() {
            list.push_str(" ; ");
        }
        list.push_str(&one);
        words += c.len() + 1;
    }
    if !list.is_empty() {
        lists.push(list);
    }
    lists
}

/// The waiting place of the wheel's runs, one a server.
fn wait_name(socket: &Path) -> String {
    let mut name = lock_name(socket);
    name.truncate(name.len() - ".lock".len());
    name.push_str(".wait");
    name
}

/// One lock a server, so that one's layouts never wait for another's. FNV-1a: the same name from every build.
fn lock_name(socket: &Path) -> String {
    let hash = socket
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("layout-{hash:016x}.lock")
}

/// Where a server's lock pair is kept: the runtime dir's `s`, beside the prefix keys' lock (prefix_keys.rs `lock`), gone with the session.
/// In the state dir one pair a server stayed for good: 117 in three days on one machine, of test and probe servers. A runtime dir that is
/// not private gives no lock (the run goes on without one).
fn lock_dir(
    runtime: Option<&Path>,
    get: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    match runtime {
        Some(r) => daneel_transport::private_dir(r, "s").ok(),
        // no runtime dir: the state dir, as before
        None => crate::group::path_from(get).and_then(|f| f.parent().map(Path::to_path_buf)),
    }
}

/// The server's lock, as a layout takes it: `None` where a notch's run leaves its line to the run already waiting; `Some(None)` with no lock
/// to be had.
fn hold(dir: Option<&Path>, socket: &Path, wheel: bool) -> Option<Option<std::fs::File>> {
    let waiting = if wheel {
        match dir.map(|d| crate::group::try_lock_in(d, &wait_name(socket))) {
            Some(Ok(Some(slot))) => Some(slot),
            Some(Ok(None)) => return None,
            _ => None,
        }
    } else {
        None
    };
    let held = dir.and_then(|d| crate::group::lock_in(d, &lock_name(socket)).ok());
    // given up only once this one has the lock: a notch from now on waits behind it, and one before it found it waiting
    drop(waiting);
    Some(held)
}

/// `hold` in the place `lock_dir` finds from this process's environment.
fn lock_here(runtime: Option<&Path>, socket: &Path, wheel: bool) -> Option<Option<std::fs::File>> {
    hold(
        lock_dir(runtime, |k| std::env::var_os(k)).as_deref(),
        socket,
        wheel,
    )
}

/// The verb. Nothing is printed and nothing fails: run-shell draws either over the active pane. `runtime`: where this user's private
/// files go; without one, no picture. `wheel`: a notch's run (the picture follows the lines), coalesced: one run lays out, at most one waits
/// for it, and a notch that finds one waiting leaves its line to it. Its position is in tmux before its run starts, and the waiting run reads
/// only once it has the lock, so the last position is the one drawn. A layout reads all of the server's clients, so one waiting run a server
/// serves each client.
pub fn run(runtime: Option<&Path>, wheel: bool) {
    // A run that gave up at the deadline (a loaded machine) has written nothing or part, and nothing else may ask for a layout for as long as
    // the status line's `status-interval`: one more, a moment later, with the runs that came meanwhile (as the wheel's). One, so that a server
    // that hangs collects no runs.
    if !pass(runtime, wheel) {
        std::thread::sleep(AGAIN); // sleep: the moment before the run after a give-up
        pass(runtime, true);
    }
}

/// How long after a give-up the next layout starts.
const AGAIN: Duration = Duration::from_secs(1);

/// One layout: `false` where a call to tmux was not done in time.
fn pass(runtime: Option<&Path>, wheel: bool) -> bool {
    let Some(socket) = std::env::var_os("TMUX")
        .as_deref()
        .and_then(daneel_transport::tmux_inside)
    else {
        return true;
    };
    let deadline = Duration::from_secs(3);
    let nonce = daneel_proto::nonce();
    let args = read_args(&nonce);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // over the read and the writes: a run that read before a change would else write its older values after a later run's (two hooks of one
    // change run two of these). With no lock to be had it runs all the same.
    let Some(_held) = lock_here(runtime, &socket, wheel) else {
        return true;
    };
    // no answer: an error (no server, a command it refused) or not done in time, told apart by how long it took
    let call = |args: &[&str]| {
        let from = std::time::Instant::now();
        let out = daneel_transport::local_tmux_at(&socket, args, deadline);
        let late = out.is_none() && from.elapsed() >= deadline;
        (out, late)
    };
    let (out, late) = call(&args);
    let Some(out) = out else {
        return !late;
    };
    let looks = crate::group::looks();
    // one folder a server: a sweep of one server's frames leaves another's alone; made only when a frame is to be written (a stock tmux
    // never has one)
    let dir = runtime.map(|r| {
        r.join("daneel")
            .join("pictures")
            .join(lock_name(&socket).trim_end_matches(".lock"))
    });
    let there = |p: &Path| p.exists();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let pictures = dir.as_deref().map(|dir| Pictures {
        dir,
        there: &there,
        now,
    });
    let (mut commands, frames) = plan_with(&out, &nonce, &looks, pictures.as_ref());
    if let (Some(r), Some(dir)) = (runtime, &dir) {
        // a frame that cannot be written is not sent: tmux would refuse the file and stop the list there
        let made = frames.writes.is_empty()
            || daneel_transport::private_dir(r, "pictures").is_ok_and(
                |_| match std::fs::create_dir(dir) {
                    Ok(()) => true,
                    Err(e) => e.kind() == std::io::ErrorKind::AlreadyExists,
                },
            );
        let mut failed = Vec::new();
        for (path, png) in &frames.writes {
            if !made || crate::picture::write(path, png).is_err() {
                failed.push(path.to_string_lossy().into_owned());
            }
        }
        if dir.exists() {
            crate::picture::name_socket(dir, &socket);
            crate::picture::sweep(dir, &frames.keep);
            if let Some(root) = dir.parent() {
                crate::picture::sweep_servers(root, dir);
            }
        }
        if !failed.is_empty() {
            // none of the frames and none of the records (each record names every frame before it): the next run sends them again
            commands.retain(|c| !is_picture(c));
        }
    }
    let mut done = true;
    for list in lists(&commands) {
        // with -q a window that closed meanwhile is passed over and the list goes on (measured on 3.8a); its own hook lays out again
        done &= !call(&["if-shell", "-F", "#{@daneel_rows}", &list]).1;
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::group::Look;
    use std::time::Instant;

    const NONCE: &str = "n0nce";

    /// The read of one client of `width` columns on session `$0`, whose windows are `(id, index, active, state, group)`; `now` is what the
    /// options say already, as `(window or session id, option, value)`.
    fn read(
        width: u16,
        settings: (&str, &str),
        windows: &[(u32, u32, bool, &str, &str)],
        now: &[(&str, &str, &str)],
    ) -> String {
        let of = |id: &str, name: &str| {
            now.iter()
                .find(|n| n.0 == id && n.1 == name)
                .map_or("", |n| n.2)
        };
        let (form, hidden) = settings;
        let mut out = format!(
            "O\t\t{}\t{form}\t{hidden}\t1\t{}\t//{form}\t{}\t{}\n",
            of("", "rows"),
            of("", "at"),
            of("", "kept"),
            of("", "room")
        );
        let _ = writeln!(out, "C\t5\t{width}\t$0\ton\t7.8");
        out.push_str("S\t$0\t\t");
        out.push_str(of("$0", "status"));
        out.push('\t');
        out.push_str(of("$0", "away"));
        for o in SESSION_OPTIONS {
            let _ = write!(out, "\t{}", of("$0", o));
        }
        out.push('\n');
        for &(id, index, active, state, group) in windows {
            let id = format!("@{id}");
            let _ = write!(
                out,
                "W\t$0\t{id}\t{index}\t{}\t{}\t6\t{state}\t{}",
                u8::from(active),
                of(&id, "host"),
                group.chars().count()
            );
            for o in WINDOW_OPTIONS {
                let _ = write!(out, "\t{}", of(&id, o));
            }
            // not asked, no target; a pane of here in it, when the test says so; a view tab's machine key, as tmux makes it; its taken mark
            let host = of(&id, "host");
            let mkey = if host.is_empty() {
                String::new()
            } else {
                format!("{MACHINE}{host}")
            };
            let _ = writeln!(
                out,
                "\t\t\t{}\t{mkey}\t{}",
                of(&id, "here"),
                of(&id, "taken")
            );
        }
        for &(id, .., group) in windows {
            let _ = writeln!(out, "{NONCE}@{id}\n{group}");
        }
        out
    }

    /// What the commands leave: `(target, option) -> value`, empty for unset.
    fn written(commands: &[Vec<String>]) -> std::collections::BTreeMap<(String, String), String> {
        commands
            .iter()
            .flat_map(|c| c.split(|w| w == ";"))
            .filter(|c| c[0] != "run-shell")
            .map(|c| {
                assert_eq!(c[0], "set-option", "{c:?}");
                // a write that must stop the list where its session is gone has no -q
                if c[1] == "-t" {
                    return ((c[2].clone(), c[3].clone()), c[4].clone());
                }
                if c[1] == "-gq" {
                    return ((String::new(), c[2].clone()), c[3].clone());
                }
                let value = if c[1].ends_with('u') {
                    String::new()
                } else {
                    c[5].clone()
                };
                ((c[3].clone(), c[4].clone()), value)
            })
            .collect()
    }

    fn value<'a>(
        w: &'a std::collections::BTreeMap<(String, String), String>,
        target: &str,
        option: &str,
    ) -> &'a str {
        w.get(&(target.to_owned(), option.to_owned()))
            .map_or("", String::as_str)
    }

    /// `read` with the picture's colours and what tmux took (`sent`), and its one client with a cell of 9 × 20, on a tmux with pictures
    /// (`patched`) or a stock one, in a terminal with the kitty graphics feature or not.
    fn pictured(out: &str, patched: bool, kitty: bool, sent: &str) -> String {
        let colours: Vec<String> = (0..crate::picture::COLOURS)
            .map(|i| format!("#{i:02x}{i:02x}{i:02x}"))
            .collect();
        out.lines()
            .map(|l| match l.split('\t').next() {
                Some("O") => format!("{l}\t{}\tneutral\t1\t1\t{sent}\n", colours.join(" ")),
                Some("C") => format!(
                    "{l}\t/dev/pts/9\t9\t20\t{}\t{}\n",
                    if patched { "0\t0" } else { "\t" },
                    if kitty { "1" } else { "0" }
                ),
                _ => format!("{l}\n"),
            })
            .collect()
    }

    fn sent(commands: &[Vec<String>]) -> Vec<&Vec<String>> {
        commands.iter().filter(|c| is_picture(c)).collect()
    }

    /// A refused `refresh-client -P` (a client gone meanwhile; it has no -q) ends the list: the status writes over 5 and the room's probe
    /// come before the pictures, so they are made whatever a picture does, and each frame after the status it is drawn for.
    #[test]
    fn the_pictures_come_after_a_status_over_five_and_the_probe() {
        let windows: Vec<(u32, u32, bool, &str, &str)> =
            (0..60).map(|i| (i, i, i == 0, "", "")).collect();
        let none = |_: &Path| false;
        let p = Pictures {
            dir: Path::new("/pics"),
            there: &none,
            now: 100,
        };
        for room in ["13", ""] {
            let base = read(
                120,
                ("off", ""),
                &windows,
                &[("", "rows", "12"), ("", "room", room)],
            );
            let (commands, _) = plan_with(
                &pictured(&base, true, true, ""),
                NONCE,
                &Looks::default(),
                Some(&p),
            );
            let first = commands
                .iter()
                .position(|c| is_picture(c))
                .expect("a picture");
            let last = commands
                .iter()
                .rposition(|c| {
                    c.iter().any(|w| w == "status") || c.iter().any(|w| w == "run-shell")
                })
                .expect("a status write or the probe");
            assert!(last < first, "room {room:?}: {commands:?}");
        }
    }

    /// tmux refuses a file over 0003's TTY_PICTURE_MAX (128 KiB) and stops the list there: such a frame is neither written nor sent. 0003
    /// keeps a client's picture until an empty one removes it, so the one tmux has goes, once (`-` in the record): the bar is text until a
    /// frame fits, never an old picture under a layout that moved on.
    #[test]
    fn a_frame_too_big_for_tmux_is_not_sent_and_the_old_one_goes() {
        let windows = [(0, 0, true, "", ""), (1, 1, false, "ask", "api")];
        let base = read(120, ("side", ""), &windows, &[]);
        let none = |_: &Path| false;
        let p = Pictures {
            dir: Path::new("/pics"),
            there: &none,
            now: 100,
        };
        let (commands, frames) = plan_with(
            &pictured(&base, true, true, ""),
            NONCE,
            &Looks::default(),
            Some(&p),
        );
        assert_eq!(
            sent(&commands).len(),
            1,
            "the case draws a picture: {commands:?}"
        );
        let png = frames.writes[0].1.len();
        assert!(png < PICTURE_MAX, "{png}");
        let big = |record: &str| {
            plan_sized(
                &pictured(&base, true, true, record),
                NONCE,
                &Looks::default(),
                Some(&p),
                png - 1,
                p.now,
            )
        };
        let (commands, frames) = big(" 7.8=0000000000000001");
        assert!(frames.writes.is_empty(), "{commands:?}");
        let refresh: Vec<_> = sent(&commands).into_iter().map(|c| c[3].as_str()).collect();
        assert_eq!(
            refresh,
            [format!(
                "refresh-client -t \"/dev/pts/9\" -P \"\" ; set-option -gq \"{SENT}\" \" 7.8=-\""
            )],
            "{commands:?}"
        );
        // removed already: nothing again
        let (commands, frames) = big(" 7.8=-");
        assert!(
            sent(&commands).is_empty() && frames.writes.is_empty(),
            "{commands:?}"
        );
        assert!(
            !commands.iter().flatten().any(|w| w.contains(SENT)),
            "{commands:?}"
        );
    }

    /// The picture's copy of bar.nix hiddenTab (`hides`, given to picture::shapes): two clients of one session, the frame of each by its key.
    /// A view tab of host-b that client 7.8 hides is drawn in 7.9's frame only; the same tab is drawn in both when it is the session's current
    /// one, when a pane of here is in it, when the other client hides host-b, or when 7.8 hides another machine. Negatives, each red: `hides`
    /// always false, without `!w.active`, without `!w.here`, any client's record for this one's.
    #[test]
    fn a_view_one_client_hides_is_in_the_other_clients_picture_only() {
        let none = |_: &Path| false;
        let p = Pictures {
            dir: Path::new("/pics"),
            there: &none,
            now: 100,
        };
        let frames = |hidden: &str, current: u32, here: &str| {
            let windows = [
                (0, 0, current == 0, "", ""),
                (1, 1, current == 1, "", ""),
                (2, 2, false, "done", ""),
            ];
            let base = read(
                120,
                ("side", hidden),
                &windows,
                &[("@1", "host", "host-b"), ("@1", "here", here)],
            );
            let one = pictured(&base, true, true, "");
            let line = one
                .lines()
                .find(|l| l.starts_with("C\t"))
                .expect("a client")
                .to_owned();
            let two = one.replacen(
                &format!("{line}\n"),
                &format!(
                    "{line}\n{}\n",
                    line.replace("\t7.8\t/dev/pts/9\t", "\t7.9\t/dev/pts/10\t")
                ),
                1,
            );
            assert_ne!(one, two, "a second client");
            let (commands, frames) = plan_with(&two, NONCE, &Looks::default(), Some(&p));
            let key = |c: &str| {
                frames
                    .keep
                    .iter()
                    .find(|(k, _)| k == c)
                    .map(|(_, f)| *f)
                    .unwrap_or_else(|| panic!("no frame of {c}: {commands:?}"))
            };
            (key("7.8"), key("7.9"))
        };
        let (a, b) = frames("␞7.8 host-b␞", 0, "");
        assert_ne!(a, b, "7.8 hides host-b's view");
        assert_eq!(
            frames("", 0, "").0,
            b,
            "7.9's frame is the one nobody hides"
        );
        for (case, hidden, current, here) in [
            ("current", "␞7.8 host-b␞", 1, ""),
            ("a pane of here", "␞7.8 host-b␞", 0, "1"),
            ("the other client's", "␞7.9 host-b␞", 0, ""),
            ("another machine", "␞7.8 host-c␞", 0, ""),
        ] {
            let (a, b) = frames(hidden, current, here);
            if case == "the other client's" {
                assert_ne!(a, b, "{case}");
                assert_eq!(a, frames("", 0, "").0, "{case}");
            } else {
                assert_eq!(a, b, "{case}");
            }
        }
    }

    #[test]
    fn each_client_gets_its_picture_in_the_layouts_list_until_tmux_took_it_and_a_stock_tmux_none() {
        let windows = [
            (0, 0, true, "", ""),
            (1, 1, false, "ask", "api"),
            (2, 2, false, "done", "api"),
        ];
        let base = read(120, ("side", ""), &windows, &[]);
        let out = pictured(&base, true, true, "");
        let dir = Path::new("/pics");
        let none = |_: &Path| false;
        let p = Pictures {
            dir,
            there: &none,
            now: 100,
        };
        let (commands, frames) = plan_with(&out, NONCE, &Looks::default(), Some(&p));
        let refresh = sent(&commands);
        assert_eq!(refresh.len(), 1, "{commands:?}");
        let (key, k) = &frames.keep[0];
        let file = crate::picture::path(dir, key, *k);
        let record = format!(" 7.8={k:016x}");
        // under the bar's own option, so that a layout that read before the undo sends nothing after it; its record in the same command
        assert_eq!(
            *refresh[0],
            [
                "if-shell",
                "-F",
                "#{@daneel_rows}",
                &format!(
                    "refresh-client -t \"/dev/pts/9\" -P \"{}\" ; set-option -gq \"{SENT}\" \"{record}\"",
                    file.to_string_lossy()
                )
            ]
        );
        assert_eq!(key, "7.8");
        // after the session's options, in the same plan, and its record right after it
        let at = |f: &dyn Fn(&Vec<String>) -> bool| commands.iter().position(f);
        let (status, picture) = (
            at(&|c| c.get(4).is_some_and(|o| o == "status")),
            at(&|c| is_picture(c)),
        );
        assert!(status.is_some() && picture > status, "{commands:?}");
        // the frame is the status area: 120 × 9 px, three lines of 20
        let [(path, png)] = &frames.writes[..] else {
            panic!("{:?}", frames.writes.len())
        };
        assert_eq!(path, &file);
        assert_eq!(&png[1..4], b"PNG");
        assert_eq!(
            (
                u32::from_be_bytes(png[16..20].try_into().unwrap()),
                u32::from_be_bytes(png[20..24].try_into().unwrap())
            ),
            (1080, 60)
        );
        // its file is there but tmux has no record of it (a list that stopped before, a server started again): sent again, not drawn
        let all = |_: &Path| true;
        let p = Pictures {
            dir,
            there: &all,
            now: 100,
        };
        let (again, frames) = plan_with(&out, NONCE, &Looks::default(), Some(&p));
        assert_eq!(sent(&again).len(), 1, "{again:?}");
        assert!(frames.writes.is_empty());
        // recorded: nothing is drawn or sent, and it is kept
        let took = pictured(&base, true, true, &record);
        let (none_now, frames) = plan_with(
            &took,
            NONCE,
            &Looks::default(),
            Some(&Pictures {
                dir,
                there: &none,
                now: 100,
            }),
        );
        assert!(
            sent(&none_now).is_empty() && frames.writes.is_empty(),
            "{none_now:?}"
        );
        assert_eq!(frames.keep.len(), 1);
        // the record of a client gone goes with the next record
        let (c, _) = plan_with(
            &pictured(&base, true, true, " 1.1=00 7.8=01"),
            NONCE,
            &Looks::default(),
            Some(&p),
        );
        assert!(
            c.iter()
                .any(|c| is_picture(c) && c[3].ends_with(&format!("\"{SENT}\" \"{record}\""))),
            "{c:?}"
        );
        // another current tab is another frame
        let switched = pictured(
            &read(
                120,
                ("side", ""),
                &[
                    (0, 0, false, "", ""),
                    (1, 1, true, "ask", "api"),
                    (2, 2, false, "done", "api"),
                ],
                &[],
            ),
            true,
            true,
            &record,
        );
        let (c, other) = plan_with(
            &switched,
            NONCE,
            &Looks::default(),
            Some(&Pictures {
                dir,
                there: &none,
                now: 100,
            }),
        );
        assert_ne!(other.keep[0].1, *k);
        assert_eq!(sent(&c).len(), 1);
        // a stock tmux: no -P, which it would refuse with the whole list; a terminal without the feature, no colours handed over, or no
        // pictures asked: none either
        let stock = pictured(&base, false, true, "");
        let plain = pictured(&base, true, false, "");
        // a tmux with 0004 and not 0005: client_picture is a format there, client_picture_covered not (any popup over the bar would leave
        // its cells without a background)
        let only4 = pictured(&base, true, true, "").replace("\t0\t0\t1\n", "\t0\t\t1\n");
        assert_ne!(only4, pictured(&base, true, true, ""));
        for (o, p) in [
            (
                only4.as_str(),
                Some(&Pictures {
                    dir,
                    there: &none,
                    now: 100,
                }),
            ),
            (
                stock.as_str(),
                Some(&Pictures {
                    dir,
                    there: &none,
                    now: 100,
                }),
            ),
            (
                plain.as_str(),
                Some(&Pictures {
                    dir,
                    there: &none,
                    now: 100,
                }),
            ),
            (out.as_str(), None),
        ] {
            let (c, f) = plan_with(o, NONCE, &Looks::default(), p);
            assert!(sent(&c).is_empty() && f.writes.is_empty(), "{c:?}");
        }
        // but a client of a few seconds whose terminal has not answered yet: its picture waits in tmux for the feature (client 7.8 was
        // made at 8)
        let (c, _) = plan_with(
            &plain,
            NONCE,
            &Looks::default(),
            Some(&Pictures {
                dir,
                there: &none,
                now: 12,
            }),
        );
        assert_eq!(sent(&c).len(), 1, "{c:?}");
        let (c, _) = plan_with(
            &plain,
            NONCE,
            &Looks::default(),
            Some(&Pictures {
                dir,
                there: &none,
                now: 18,
            }),
        );
        assert!(sent(&c).is_empty(), "{c:?}");
        let bare = base.replace("\t7.8\n", "\t7.8\t/dev/pts/9\t9\t20\t0\t1\n");
        let (c, _) = plan_with(
            &bare,
            NONCE,
            &Looks::default(),
            Some(&Pictures {
                dir,
                there: &none,
                now: 100,
            }),
        );
        assert!(sent(&c).is_empty(), "{c:?}");
        // the plan without pictures is the plan of before
        assert_eq!(
            plan(&out, NONCE, &Looks::default()),
            plan_with(&out, NONCE, &Looks::default(), None).0
        );
    }

    #[test]
    fn a_session_of_the_group_with_no_bar_is_given_none() {
        // $0 with the bar and its client; $1 of the same group, a view's: status off
        let out = read(
            120,
            ("side", ""),
            &[(0, 0, true, "", ""), (1, 1, false, "", "")],
            &[],
        );
        let s0 = out
            .lines()
            .find(|l| l.starts_with("S\t"))
            .unwrap()
            .to_owned();
        let session = |id: &str, status: &str| {
            let mut f: Vec<&str> = s0.split('\t').collect();
            (f[1], f[2], f[3]) = (id, "g", status);
            f.join("\t")
        };
        let out = out.replace(
            &s0,
            &format!("{}\n{}", session("$0", ""), session("$1", "off")),
        );
        let commands = plan(&out, NONCE, &Looks::default());
        let to = |id: &str| commands.iter().any(|c| c.get(3).is_some_and(|t| t == id));
        assert!(to("$0") && !to("$1"), "{commands:?}");
        // and with its status not off it is laid out as the other one
        let both = out.replace("S\t$1\tg\toff", "S\t$1\tg\t");
        assert!(
            plan(&both, NONCE, &Looks::default())
                .iter()
                .any(|c| c.get(3).is_some_and(|t| t == "$1"))
        );
    }

    #[test]
    fn a_first_layout_writes_the_contract() {
        let windows = [
            (0, 0, true, "", ""),
            (1, 1, false, "ask", "api"),
            (2, 2, false, "done", "api"),
        ];
        let out = read(120, ("side", ""), &windows, &[]);
        let w = written(&plan(&out, NONCE, &Looks::default()));
        // 119 columns, the side column 6 ("▾ api "): 4 columns of 27
        assert_eq!(value(&w, "$0", "@daneel_gside"), "6");
        assert_eq!(value(&w, "$0", "@daneel_gcell"), "27");
        assert_eq!(value(&w, "$0", "@daneel_gcols"), "4");
        assert_eq!(value(&w, "$0", "@daneel_glines"), "2");
        assert_eq!(value(&w, "$0", "@daneel_gshown"), "2");
        assert_eq!(value(&w, "$0", "@daneel_bar_top"), "0");
        assert_eq!(value(&w, "$0", "@daneel_l3"), "3");
        assert_eq!(value(&w, "$0", "@daneel_gcur"), "@0");
        assert_eq!(value(&w, "$0", "status"), "3");
        assert_eq!(value(&w, "@0", "@daneel_gline"), "0");
        assert_eq!(value(&w, "@0", "@daneel_gcol"), "7");
        assert_eq!(value(&w, "@1", "@daneel_gline"), "1");
        assert_eq!(value(&w, "@2", "@daneel_gcol"), "35");
        assert_eq!(value(&w, "@1", "@daneel_gfirst"), "1");
        assert_eq!(value(&w, "@2", "@daneel_gfirst"), "");
        assert_eq!(value(&w, "@1", "@daneel_gi"), "0");
        assert_eq!(value(&w, "@1", "@daneel_gslot"), "1");
        assert_eq!(value(&w, "@1", "@daneel_gct"), "2");
        assert_eq!(value(&w, "@2", "@daneel_gct"), "");
        assert_eq!(value(&w, "@0", "@daneel_gi"), "");
        // 27 cells less two ends, a digit, a blank and the mark
        assert_eq!(value(&w, "@0", "@daneel_gn"), "21");
        assert_eq!(
            value(&w, "$0", "@daneel_ggeom"),
            "1 @0:0:7:27:0 @1:1:7:27:1 @2:1:35:27:1"
        );
        assert_eq!(value(&w, "", "@daneel_rows_at"), "//side");
    }

    /// A client of sixty tabs in one column, with `rows_max`, the server's room and what is said already.
    fn tall(rows: &str, room: &str, more: &[(&str, &str, &str)]) -> Vec<Vec<String>> {
        let windows: Vec<(u32, u32, bool, &str, &str)> =
            (0..60).map(|i| (i, i, i == 0, "", "")).collect();
        let mut now = vec![("", "rows", rows), ("", "room", room)];
        now.extend_from_slice(more);
        plan(
            &read(30, ("off", ""), &windows, &now),
            NONCE,
            &Looks::default(),
        )
    }

    /// Whether this server takes more than five status lines is not asked: the write that needs them says it. A stock tmux ends the command
    /// list at `status 13` ("unknown value"), so the room stays 5; ours goes on and writes 13.
    const TRY: &str = "set-option -t $0 status 5 ; set-option -gq @daneel_status_room 5 ; set-option -t $0 status 13 ; set-option -t $0 status 5 ; set-option -gq @daneel_status_room 13 ; run-shell -b #{@daneel_rows}";

    #[test]
    fn the_room_is_tried_by_the_write_that_needs_it() {
        let commands = tall("12", "", &[]);
        let last = commands.last().expect("commands");
        // A stock tmux stops at `status 13` with everything written for its room; ours goes on, back to the five lines, and lays out again.
        // The first write fails where the session is gone, before anything says a room of 5.
        assert_eq!(last.join(" "), TRY);
        let w = written(&commands[..commands.len() - 1]);
        assert_eq!(value(&w, "$0", "@daneel_gshown"), "4");
        assert_eq!(value(&w, "$0", "status"), "5");
        // not where four lines are enough for bar.rows_max
        for rows in ["4", "", "2"] {
            let c = tall(rows, "", &[]);
            assert!(!c.iter().flatten().any(|w| w == ROOM), "rows_max {rows}");
        }
    }

    /// Where the room is unknown all of the layout is for a stock server, the line brought into view too.
    #[test]
    fn the_current_tab_is_in_view_on_the_run_that_tries() {
        let windows: Vec<(u32, u32, bool, &str, &str)> =
            (0..30).map(|i| (i, i, i == 24, "", "")).collect();
        let out = read(30, ("off", ""), &windows, &[("", "rows", "12")]);
        let w = written(&plan(&out, NONCE, &Looks::default()));
        let top: u16 = value(&w, "$0", "@daneel_bar_top").parse().expect("top");
        assert!(top <= 24 && 24 < top + 4, "top {top}");
        assert_eq!(value(&w, "$0", "@daneel_gcur"), "@24");
    }

    /// One session asks for the whole server: a try a session would pass tmux's limit of words with many of them.
    #[test]
    fn one_session_tries_the_room() {
        let mut out = read(
            30,
            ("off", ""),
            &[(0, 0, true, "", "")],
            &[("", "rows", "12")],
        );
        let at = out.find(NONCE).expect("names");
        let empty = |n: usize| "\t".repeat(n);
        let more = format!(
            "C\t4\t30\t$1\ton\t9.9\nS\t$1\t\t\t{}\nW\t$1\t@9\t0\t1\t\t6\t\t0{}\n",
            empty(SESSION_OPTIONS.len()),
            empty(WINDOW_OPTIONS.len())
        );
        out.insert_str(at, &more);
        let _ = writeln!(out, "{NONCE}@9\n");
        let commands = plan(&out, NONCE, &Looks::default());
        assert_eq!(value(&written(&commands), "$1", "@daneel_gshown"), "1");
        assert_eq!(
            commands
                .iter()
                .flat_map(|c| c.windows(2))
                .filter(|w| w[0] == "status" && w[1] == "13")
                .count(),
            1
        );
    }

    /// A status a stock tmux refuses ends its list there, -q or not (measured on 3.8a): where the server says 13 (set by hand, or wrong), those
    /// writes are the last, so every other one is made. Without -q: a session that is gone stops the list too.
    #[test]
    fn a_status_over_five_is_written_last() {
        let commands = tall("12", "13", &[]);
        // With the room around it: refused, the room is left at 5 and the next run clamps. It leads with the unset of the window laid out for, so
        // a refused one leaves none and that run brings the current tab into view; the unset also stops the list where the session is gone,
        // before a room of 5 that would stay on our tmux
        assert_eq!(
            commands.last().expect("commands").join(" "),
            "set-option -u -t $0 @daneel_gcur ; set-option -gq @daneel_status_room 5 ; set-option -t $0 status 13 ; set-option -gq @daneel_status_room 13 ; set-option -t $0 @daneel_gshown 12 ; set-option -t $0 @daneel_gcur @0"
        );
        // the lines shown are said only where the status is taken
        let earlier = &commands[..commands.len() - 1];
        assert!(!earlier.iter().flatten().any(|w| w == "@daneel_gshown"));
        let over = |c: &Vec<String>| {
            c.windows(2)
                .any(|w| w[0] == "status" && w[1].parse::<u16>().is_ok_and(|n| n > 5))
        };
        assert_eq!(commands.iter().filter(|c| over(c)).count(), 1);
    }

    /// Only 5 and 13 are rooms; anything else is not known (and 0 is no room less one).
    #[test]
    fn a_room_that_is_none_is_unknown() {
        for room in ["0", "7", "x", "65535"] {
            let commands = tall("12", room, &[]);
            assert_eq!(commands.last().expect("commands").join(" "), TRY, "{room}");
        }
    }

    #[test]
    fn the_lines_are_held_to_the_room() {
        for (rows, room, shown, status) in [
            ("12", "5", "4", "5"),
            ("12", "13", "12", "13"),
            ("8", "13", "8", "9"),
            ("", "13", "4", "5"),
            ("2", "5", "2", "3"),
        ] {
            let commands = tall(rows, room, &[]);
            let w = written(&commands);
            let what = format!("rows_max {rows}, room {room}");
            assert_eq!(value(&w, "$0", "@daneel_gshown"), shown, "{what}");
            assert_eq!(value(&w, "$0", "status"), status, "{what}");
            assert!(
                !commands.iter().flatten().any(|w| w == "run-shell"),
                "{what}"
            );
        }
        let w = written(&tall("12", "13", &[]));
        assert_eq!(value(&w, "$0", "@daneel_l11"), "11");
        assert_eq!(value(&w, "$0", "@daneel_l3"), "3");
        // the away line where there is a line for it
        let away = [("$0", "away", "1")];
        // only while the tabs take fewer lines than bar.rows_max, or than four: at sixty tabs they take all of rows_max
        for (rows, room, status) in [
            ("12", "13", "13"),
            ("8", "13", "9"),
            ("4", "5", "5"),
            ("4", "13", "5"),
            // up to four lines it is drawn whatever bar.rows_max says
            ("1", "13", "3"),
            ("2", "13", "4"),
            ("2", "5", "4"),
            ("1", "", "3"),
        ] {
            let w = written(&tall(rows, room, &away));
            assert_eq!(value(&w, "$0", "status"), status, "rows_max {rows}");
        }
        // two tabs, two lines: one more for it, in four
        let two = [(0, 0, true, "", ""), (1, 1, false, "", "")];
        let out = read(
            30,
            ("off", ""),
            &two,
            &[("", "room", "13"), ("$0", "away", "1")],
        );
        let w = written(&plan(&out, NONCE, &Looks::default()));
        assert_eq!(value(&w, "$0", "status"), "4");
    }

    /// The read asks for the room with the rest.
    #[test]
    fn the_one_read_asks_for_the_room() {
        assert!(
            read_args(NONCE).iter().any(|a| a.starts_with("O\t")
                && a.contains("\t#{@daneel_status_room}\t#{@daneel_pic}\t"))
        );
    }

    /// The options as `plan` leaves them, fed back: nothing more to write.
    #[test]
    fn only_what_changed_is_written() {
        let windows = [(0, 0, true, "", ""), (1, 1, false, "", "api")];
        let first = written(&plan(
            &read(120, ("side", ""), &windows, &[]),
            NONCE,
            &Looks::default(),
        ));
        let now: Vec<(&str, &str, &str)> = first
            .iter()
            .map(|((t, o), v)| {
                let o = match o.as_str() {
                    "@daneel_rows_at" => "at",
                    "@daneel_gauto" => "kept",
                    o => o,
                };
                (t.as_str(), o, v.as_str())
            })
            .collect();
        let again = plan(
            &read(120, ("side", ""), &windows, &now),
            NONCE,
            &Looks::default(),
        );
        assert_eq!(again, Vec::<Vec<String>>::new());
        // a tab switch changes the current window alone
        let switched = [(0, 0, false, "", ""), (1, 1, true, "", "api")];
        let w = written(&plan(
            &read(120, ("side", ""), &switched, &now),
            NONCE,
            &Looks::default(),
        ));
        assert_eq!(w.len(), 1, "{w:?}");
        assert_eq!(value(&w, "$0", "@daneel_gcur"), "@1");
    }

    #[test]
    fn without_the_bar_nothing_is_written() {
        let out =
            read(120, ("side", ""), &[(0, 0, true, "", "")], &[]).replacen("\t1\t", "\t\t", 1);
        assert_eq!(
            plan(&out, NONCE, &Looks::default()),
            Vec::<Vec<String>>::new()
        );
    }

    #[test]
    fn a_new_group_takes_a_colour_no_other_shows_the_hand_set_counted_first() {
        let windows = [
            (0, 0, true, "", ""),
            (1, 1, false, "", "infra"),
            (2, 2, false, "", "web"),
            (3, 3, false, "", "api"),
        ];
        let mut looks = Looks::default();
        // by order infra would take 1, which web, later in the bar, was given by hand; api then finds 2 gone too
        looks.put(
            "web",
            Look {
                slot: 1,
                folded: false,
            },
        );
        let w = written(&plan(
            &read(120, ("side", ""), &windows, &[]),
            NONCE,
            &looks,
        ));
        let slots = ["@1", "@2", "@3"].map(|id| value(&w, id, "@daneel_gslot"));
        assert_eq!(slots, ["2", "1", "3"]);
        assert_eq!(value(&w, "", "@daneel_gauto"), "2 infra#3 api#");
    }

    #[test]
    fn a_colour_once_shown_stays_unless_set_by_hand() {
        let windows = [
            (0, 0, true, "", "new"),
            (1, 1, false, "", "infra"),
            (2, 2, false, "", "web"),
        ];
        let mut looks = Looks::default();
        looks.put(
            "web",
            Look {
                slot: 3,
                folded: false,
            },
        );
        // infra was given 3 and web has it by hand since: infra takes a free one; "gone" is dropped, its 1 free for the new one
        let now = [("", "kept", "3 infra#1 gone#")];
        let w = written(&plan(
            &read(120, ("side", ""), &windows, &now),
            NONCE,
            &looks,
        ));
        let slots = ["@0", "@1", "@2"].map(|id| value(&w, id, "@daneel_gslot"));
        assert_eq!(slots, ["1", "2", "3"]);
        assert_eq!(value(&w, "", "@daneel_gauto"), "1 new#2 infra#");
    }

    #[test]
    fn in_the_form_off_no_tab_is_of_a_group() {
        let windows = [
            (0, 0, true, "", ""),
            (1, 1, false, "ask", "api"),
            (2, 2, false, "", "api"),
        ];
        let w = written(&plan(
            &read(120, ("off", ""), &windows, &[]),
            NONCE,
            &Looks::default(),
        ));
        // bar.nix draws a group's tint, colour and label from these alone
        for o in ["gslot", "gi", "gfirst", "ghl", "gct"] {
            for id in ["@1", "@2"] {
                assert_eq!(value(&w, id, &format!("@daneel_{o}")), "", "{o} of {id}");
            }
        }
        assert_eq!(value(&w, "$0", "@daneel_gside"), "0");
        assert_eq!(value(&w, "$0", "@daneel_glines"), "1");
    }

    #[test]
    fn a_folded_group_is_an_entry_on_its_first_tab() {
        let windows = [
            (0, 0, true, "", ""),
            (1, 1, false, "ask", "api"),
            (2, 2, false, "done", "api"),
            (3, 3, false, "", "web"),
        ];
        let mut looks = Looks::default();
        looks.put(
            "api",
            Look {
                slot: 3,
                folded: true,
            },
        );
        let w = written(&plan(
            &read(120, ("header", ""), &windows, &[]),
            NONCE,
            &looks,
        ));
        assert_eq!(value(&w, "@1", "@daneel_gfold"), "1");
        assert_eq!(value(&w, "@2", "@daneel_gfold"), "1");
        assert_eq!(value(&w, "@1", "@daneel_ghl"), "1");
        assert_eq!(value(&w, "@1", "@daneel_ghc"), "1");
        assert_eq!(value(&w, "@1", "@daneel_gslot"), "3");
        assert_eq!(value(&w, "@1", "@daneel_gct"), "2");
        assert_eq!(value(&w, "@1", "@daneel_gca"), "1");
        assert_eq!(value(&w, "@1", "@daneel_gcd"), "1");
        assert_eq!(value(&w, "@1", "@daneel_gce"), "");
        // a cell of 29 less the ends, "▸ ", a blank, one digit, " !1", " ✓1" and the name's 3
        assert_eq!(value(&w, "@1", "@daneel_gpad"), "14");
        assert_eq!(value(&w, "@1", "@daneel_gm"), "");
        // the other group keeps its header, a line of its own
        assert_eq!(value(&w, "@3", "@daneel_ghl"), "2");
        assert_eq!(value(&w, "@3", "@daneel_ghc"), "0");
        assert_eq!(value(&w, "@3", "@daneel_gline"), "3");
        // the lines that have a head: the header of api is folded into line 1, web's is line 2
        assert_eq!(value(&w, "$0", "@daneel_gheads"), " 1 2 ");
        let shown = ["gh0", "gh1", "gh2", "gh3"].map(|o| value(&w, "$0", &format!("@daneel_{o}")));
        assert_eq!(shown, ["", "1", "1", ""]);
    }

    #[test]
    fn a_hidden_view_takes_no_room_and_leaves_no_option() {
        let windows = [(0, 0, true, "", ""), (1, 1, false, "", "")];
        let now = [("@1", "host", "host-a"), ("@1", "@daneel_gline", "0")];
        let out = read(120, ("off", "␞7.8 host-a␞"), &windows, &now);
        let w = written(&plan(&out, NONCE, &Looks::default()));
        assert_eq!(value(&w, "@1", "@daneel_gline"), "");
        assert!(w.contains_key(&("@1".to_owned(), "@daneel_gline".to_owned())));
        assert!(!value(&w, "$0", "@daneel_ggeom").contains("@1:"));
        // hidden from another client only: it is drawn
        let out = read(120, ("off", "␞9.9 host-a␞"), &windows, &now);
        let w = written(&plan(&out, NONCE, &Looks::default()));
        assert_eq!(value(&w, "@1", "@daneel_gcol"), "31");
        // a tab of that host that holds a pane of this machine (one joined into a view's window): drawn, its agent and ask with it
        let here = [now[0], now[1], ("@1", "here", "1")];
        let out = read(120, ("off", "␞7.8 host-a␞"), &windows, &here);
        let w = written(&plan(&out, NONCE, &Looks::default()));
        assert_eq!(value(&w, "@1", "@daneel_gcol"), "31");
    }

    /// Ten lines of one column, four shown: the current tab's line is brought into view as it becomes current, and the wheel's place stays
    /// afterwards.
    #[test]
    fn the_scroll_follows_a_switch_and_not_more() {
        let mut windows: Vec<(u32, u32, bool, &str, &str)> =
            (0..10).map(|i| (i, i, i == 8, "", "")).collect();
        windows[0].3 = "ask";
        let w = written(&plan(
            &read(30, ("off", ""), &windows, &[]),
            NONCE,
            &Looks::default(),
        ));
        assert_eq!(value(&w, "$0", "@daneel_bar_top"), "5");
        assert_eq!(value(&w, "$0", "@daneel_ghidden_any"), "1");
        assert_eq!(value(&w, "$0", "status"), "5");
        // wheeled to the top with the same current tab: it stays there
        let now = [("$0", "@daneel_bar_top", "0"), ("$0", "@daneel_gcur", "@8")];
        let w = written(&plan(
            &read(30, ("off", ""), &windows, &now),
            NONCE,
            &Looks::default(),
        ));
        assert_eq!(value(&w, "$0", "@daneel_l0"), "0");
        assert!(!w.contains_key(&("$0".to_owned(), "@daneel_bar_top".to_owned())));
    }

    /// bar.nix works the marks' colours out as it draws them: an option here would redraw every client at each change of a hidden tab.
    #[test]
    fn no_state_of_a_hidden_line_is_written() {
        let mut windows: Vec<(u32, u32, bool, &str, &str)> =
            (0..10).map(|i| (i, i, i == 8, "", "")).collect();
        windows[0].3 = "ask";
        let commands = plan(
            &read(30, ("off", ""), &windows, &[]),
            NONCE,
            &Looks::default(),
        );
        let states: Vec<&str> = commands
            .iter()
            .flatten()
            .map(String::as_str)
            .filter(|w| w.starts_with("@daneel_ghidden_") && w.ends_with("state"))
            .collect();
        assert_eq!(states, Vec::<&str>::new());
    }

    /// Two runs at once: another server's is not held up, this server's waits for the first.
    #[test]
    fn layouts_queue_by_their_server() {
        let dir = std::env::temp_dir().join(format!("daneel-layout-lock-{}", std::process::id()));
        let file = dir.join("groups");
        let take = |socket: &str| {
            let (file, name) = (file.clone(), lock_name(Path::new(socket)));
            std::thread::spawn(move || {
                let _held = crate::group::lock(&file, &name).expect("a lock");
                Instant::now()
            })
        };
        assert_eq!(lock_name(Path::new("/a/s")), lock_name(Path::new("/a/s")));
        assert_ne!(lock_name(Path::new("/a/s")), lock_name(Path::new("/b/s")));
        let held = crate::group::lock(&file, &lock_name(Path::new("/a/s"))).expect("a lock");
        take("/b/s").join().expect("it ran");
        let second = take("/a/s");
        std::thread::sleep(Duration::from_millis(100)); // sleep: the second reaches the lock, so that going through it would show
        let released = Instant::now();
        drop(held);
        assert!(second.join().expect("it ran") >= released);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A layout's lock pair is in the runtime dir's `s`, beside the prefix keys' lock, and nothing in the state dir: there one pair a server
    /// was left behind, 117 in three days on one machine. Without a runtime dir, the state dir as before.
    #[test]
    fn the_lock_pair_is_in_the_runtime_dir() {
        let top = std::env::temp_dir().join(format!("daneel-layout-place-{}", std::process::id()));
        let (state, run) = (top.join("state"), top.join("run"));
        let _ = std::fs::remove_dir_all(&top);
        std::fs::create_dir_all(&run).expect("mkdir");
        let get = |k: &str| (k == "XDG_STATE_HOME").then(|| state.clone().into_os_string());
        let socket = Path::new("/a/s");
        assert_eq!(lock_dir(Some(&run), get), Some(run.join("daneel/s")));
        let held = hold(lock_dir(Some(&run), get).as_deref(), socket, true);
        assert!(matches!(held, Some(Some(_))), "the lock is taken");
        assert!(!state.exists(), "nothing in the state dir");
        let mut names: Vec<String> = std::fs::read_dir(run.join("daneel/s"))
            .expect("the runtime dir's s")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, [lock_name(socket), wait_name(socket)]);
        // a notch that finds the slot taken leaves its line to that one. Free once the first has the lock, but a child that another test of this
        // process is starting holds every open file until its exec, the slot's lock too: measured 2026-12-27, a lock dropped and taken again at once
        // found taken 675 times in 20000 beside a thread starting /bin/true (0 without it). So a bounded wait; a slot never given up still fails.
        let dir = run.join("daneel/s");
        let end = std::time::Instant::now() + std::time::Duration::from_secs(2);
        let slot = loop {
            match crate::group::try_lock_in(&dir, &wait_name(socket)).expect("open") {
                Some(s) => break s,
                None if std::time::Instant::now() < end => {
                    std::thread::sleep(std::time::Duration::from_millis(2)); // sleep: a child of another test reaching its exec
                }
                None => panic!("the wait slot is still taken 2 s after the first has the lock"),
            }
        };
        assert!(hold(lock_dir(Some(&run), get).as_deref(), socket, true).is_none());
        drop((slot, held));
        assert_eq!(lock_dir(None, get), Some(state.join("daneel")));
        let held = hold(lock_dir(None, get).as_deref(), socket, false);
        assert!(matches!(held, Some(Some(_))));
        assert!(state.join("daneel").join(lock_name(socket)).is_file());
        let _ = std::fs::remove_dir_all(top);
    }

    /// What `pass` takes, with XDG_STATE_HOME and HOME of its environment set to empty folders of the test's: nothing lands in either. In a
    /// child of this test binary, the environment being the process's.
    #[test]
    fn a_layout_writes_nothing_in_the_state_dir_of_its_environment() {
        const RUN: &str = "DANEEL_TEST_LAYOUT_RUN";
        if let Some(run) = std::env::var_os(RUN) {
            let held = lock_here(Some(Path::new(&run)), Path::new("/a/s"), true);
            assert!(matches!(held, Some(Some(_))), "the lock is taken");
            return;
        }
        let top = std::env::temp_dir().join(format!("daneel-layout-env-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let (state, home, run) = (top.join("state"), top.join("home"), top.join("run"));
        for d in [&state, &home, &run] {
            std::fs::create_dir_all(d).expect("mkdir");
        }
        let out = std::process::Command::new(std::env::current_exe().expect("own path"))
            .args([
                "bar_layout::tests::a_layout_writes_nothing_in_the_state_dir_of_its_environment",
                "--exact",
                "--test-threads=1",
            ])
            .env(RUN, &run)
            .env("XDG_STATE_HOME", &state)
            .env("HOME", &home)
            .output()
            .expect("spawn");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success() && text.contains("1 passed"),
            "{text}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let names = |d: &Path| -> Vec<String> {
            let mut v: Vec<String> = std::fs::read_dir(d)
                .expect("read")
                .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
                .collect();
            v.sort();
            v
        };
        assert_eq!(names(&state), Vec::<String>::new(), "the state dir");
        assert_eq!(names(&home), Vec::<String>::new(), "HOME");
        let socket = Path::new("/a/s");
        assert_eq!(
            names(&run.join("daneel/s")),
            [lock_name(socket), wait_name(socket)]
        );
        let _ = std::fs::remove_dir_all(top);
    }

    /// lab/tmux-lab.sh's `dtl_fnv1a` (its check of stray layout locks) names a socket as `lock_name` does: a comma, a space, a glob's
    /// characters and a byte past ASCII (é in UTF-8) too, with a UTF-8 locale set.
    #[test]
    fn the_lab_names_a_lock_as_a_layout_does() {
        let lib = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lab/tmux-lab.sh");
        for socket in [
            "/run/user/1000/tmux-1000/default",
            "/tmp/tmux-501/a,b",
            "/a b/*?[x]",
            "/tmp/caf\u{e9}/s",
        ] {
            let out = std::process::Command::new("sh")
                .arg("-c")
                .arg(". \"$1\"; dtl_fnv1a \"$2\"")
                .args(["sh", lib, socket])
                .env("LANG", "C.UTF-8")
                .output()
                .expect("spawn sh");
            let want = lock_name(Path::new(socket));
            let got = format!(
                "layout-{}.lock",
                String::from_utf8_lossy(&out.stdout).trim_end()
            );
            assert_eq!(
                got,
                want,
                "{socket}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        assert_eq!(
            lock_name(Path::new("/run/user/1000/tmux-1000/default")),
            "layout-a10b369955cf3d60.lock"
        );
    }

    /// bar.nix's undo takes out the names of this file, which are the ones written here.
    #[test]
    fn the_undo_of_the_bar_lists_every_option() {
        let of = |scope: &str, names: &[&str]| -> String {
            names
                .iter()
                .map(|n| format!("{scope} {}\n", n.trim_start_matches('@')))
                .collect()
        };
        let want = of("window", &WINDOW_OPTIONS) + &of("session", &SESSION_OPTIONS);
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../nix/layout-options.conf");
        if std::env::var_os("DANEEL_UPDATE_GOLDEN").is_some() {
            std::fs::write(file, &want).expect("write");
        }
        let held = std::fs::read_to_string(file).unwrap_or_default();
        assert_eq!(
            held, want,
            "nix/layout-options.conf is not the layout's: DANEEL_UPDATE_GOLDEN=1 cargo test -p daneel-client"
        );
    }

    const PAINT: &str = "#111111 #222222 #333333 #444444 #555555 #666666 #777777";
    const NOW: u64 = 1_000;

    /// `read` with the service's remote sessions (remote.rs): its lease, aliases, the bar's colours for them and the records; `targets`:
    /// windows that are views of `HOST/SERVER/PANE`; `h`: what the session holds of them (`DANEEL_RMT_H`).
    fn remoted(
        out: &str,
        until: u64,
        aliases: &str,
        rmt: &str,
        targets: &[(u32, &str)],
        h: &str,
    ) -> String {
        out.lines()
            .map(|l| {
                let mut f = l.split('\t');
                match f.next() {
                    Some("O") => {
                        format!("{l}\t\tneutral\t\t\t\t\t\t\t{until}\t{aliases}\t{PAINT}\t{rmt}\n")
                    }
                    Some("S") => format!("{l}\t{h}\n"),
                    Some("W") => {
                        let id = f.nth(1).unwrap_or("");
                        let t = targets
                            .iter()
                            .find(|(w, _)| format!("@{w}") == id)
                            .map_or("", |x| x.1);
                        // `read` ends a W line with asked, target, here, the machine key and taken: the target is this one's
                        let mut end = l.rsplitn(6, '\t');
                        let (taken, mkey, here, _, asked) =
                            (end.next(), end.next(), end.next(), end.next(), end.next());
                        format!(
                            "{}\t{}\t{t}\t{}\t{}\t{}\n",
                            end.next().unwrap_or(""),
                            asked.unwrap_or(""),
                            here.unwrap_or(""),
                            mkey.unwrap_or(""),
                            taken.unwrap_or("")
                        )
                    }
                    _ => format!("{l}\n"),
                }
            })
            .collect()
    }

    /// The session variables the commands leave: `(session, name) -> value`, empty for unset; and the options apart.
    fn env_of(commands: &[Vec<String>]) -> std::collections::BTreeMap<(String, String), String> {
        commands
            .iter()
            .flat_map(|c| c.split(|w| w == ";"))
            // the session's own: not the server's (remote::COUNTED, `-g`)
            .filter(|c| c[0] == "set-environment" && !c[1].starts_with("-g"))
            .map(|c| {
                if c[1] == "-u" {
                    ((c[3].clone(), c[4].clone()), String::new())
                } else {
                    assert_eq!(&c[1..3], ["-h", "-t"], "{c:?}");
                    ((c[3].clone(), c[4].clone()), c[5].clone())
                }
            })
            .collect()
    }

    /// The set-options of `commands`, a take's guarded writes with them as if its check held (`TAKE_IF`: the tab as it was read).
    fn options_of(commands: &[Vec<String>]) -> Vec<Vec<String>> {
        let mut out = Vec::new();
        for c in commands {
            if c[0] == "set-option" {
                out.push(c.clone());
            } else if c[0] == "if-shell" && c.get(4).map(String::as_str) == Some(TAKE_IF) {
                assert_eq!(c.len(), 6, "{c:?}");
                out.push(unquoted(&c[5]));
            }
        }
        out
    }

    /// line.rs `list` read back: `"…"` words with `\` escapes, a bare `;` between two commands.
    fn unquoted(list: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut chars = list.chars();
        while let Some(c) = chars.next() {
            match c {
                ' ' => {}
                ';' => words.push(";".to_owned()),
                '"' => {
                    let mut w = String::new();
                    while let Some(c) = chars.next() {
                        match c {
                            '\\' => w.push(chars.next().expect("an escaped character")),
                            '"' => break,
                            c => w.push(c),
                        }
                    }
                    words.push(w);
                }
                c => panic!("not line.rs list: {c} in {list}"),
            }
        }
        words
    }

    /// The clients drawn again for what the session's variables hold now.
    fn redrawn(commands: &[Vec<String>]) -> usize {
        commands.iter().filter(|c| c[0] == "refresh-client").count()
    }

    const TWO: &str = "␞0␟host-b␟100-200␟7␟ops␟1␞1␟host-b␟100-200␟8␟␟0";

    /// The read of one client `/dev/pts/1` (key 7.8) that hides `hidden`, with `selected` as DANEEL_SEL and `rmt` pushed until `until`.
    fn chosen_far(selected: &str, rmt: &str, until: u64, hidden: &str) -> Vec<Vec<String>> {
        let base = read(120, ("side", hidden), &[(0, 0, true, "", "")], &[]).replace(
            "C\t5\t120\t$0\ton\t7.8",
            "C\t5\t120\t$0\ton\t7.8\t/dev/pts/1",
        );
        let out: String = base
            .lines()
            .map(|l| {
                if l.starts_with("O\t") {
                    format!("{l}\t\tneutral\t\t\t\t{selected}\t\t\t{until}\t\t{PAINT}\t{rmt}\n")
                } else {
                    format!("{l}\n")
                }
            })
            .collect();
        plan_at(&out, NONCE, &Looks::default(), NOW)
    }

    /// The layout's write of DANEEL_SEL, the records it takes out, by their formats.
    fn pruned(c: &[Vec<String>]) -> Vec<String> {
        let lists: Vec<&Vec<String>> = c
            .iter()
            .filter(|c| c.len() > 2 && c[0] == "set-environment" && c[2] == "DANEEL_SEL")
            .collect();
        assert!(lists.len() <= 1, "one list: {lists:?}");
        let Some(list) = lists.first() else {
            return Vec::new();
        };
        let parts: Vec<&[String]> = list.split(|w| w == ";").collect();
        // what a click's write ends with: no variable for nothing left, Escape unbound where nobody has anything chosen
        assert!(
            parts.iter().any(|p| p[0] == "if-shell"
                && p[3] == "unbind-key -q -n Escape ; set-environment -gu DANEEL_ESC"),
            "{list:?}"
        );
        parts
            .iter()
            .filter(|p| p[0] == "set-environment")
            .map(|p| {
                assert_eq!(&p[1..3], ["-ghF", "DANEEL_SEL"], "{p:?}");
                p[3].clone()
            })
            .collect()
    }

    /// R6 of plans' B4: the layout takes out of DANEEL_SEL what nothing shows any more, one record at a time, against the value as it is
    /// then, from what it read already: a session gone from a reached machine, one of a server that started again, a machine that the
    /// service pushes nothing of, and one that its client hides. It keeps a machine not reached (its pills dim), all while sessions are past
    /// remote::MAX, all while the lease does not run, and writes nothing where nothing goes. Negative: with `!r.reached` taken out of
    /// `far_dropped`, host-c's session was dropped and the first assertion was red; with the lease ignored, the third.
    #[test]
    fn the_layout_drops_chosen_remote_sessions_that_nothing_shows() {
        let sel = " /dev/pts/1~host-b/100-200/7 /dev/pts/1~host-b/100-200/9 /dev/pts/1~host-c/1-2/3 /dev/pts/1~host-d/1-2/4 /dev/pts/1~host-b/5-6/7 /dev/pts/1@0 /dev/pts/12~host-d/1-2/4 ";
        let rmt = "␞0␟host-b␟100-200␟7␟␟1␞1␟host-c␟1-2␟5␟␟0";
        assert_eq!(
            pruned(&chosen_far(sel, rmt, NOW + 30, "")),
            [
                "#{s| /dev/pts/1~host-b/100-200/9 | :DANEEL_SEL}",
                "#{s| /dev/pts/1~host-d/1-2/4 | :DANEEL_SEL}",
                "#{s| /dev/pts/1~host-b/5-6/7 | :DANEEL_SEL}",
                "#{s| /dev/pts/12~host-d/1-2/4 | :DANEEL_SEL}",
            ]
        );
        // its client hides host-b: all of host-b's go
        let hid = pruned(&chosen_far(sel, rmt, NOW + 30, "␞7.8 host-b␞"));
        assert!(
            hid.contains(&"#{s| /dev/pts/1~host-b/100-200/7 | :DANEEL_SEL}".to_owned()),
            "{hid:?}"
        );
        // no lease: nothing is known, nothing goes; past remote::MAX the same
        assert!(pruned(&chosen_far(sel, rmt, NOW - 1, "")).is_empty());
        assert!(pruned(&chosen_far(sel, &format!("{rmt}␞+␟3"), NOW + 30, "")).is_empty());
        // only what is there: no write
        let kept = " /dev/pts/1~host-b/100-200/7 /dev/pts/1~host-c/1-2/3 /dev/pts/1@0 ";
        assert!(pruned(&chosen_far(kept, rmt, NOW + 30, "")).is_empty());
    }

    /// Another machine's sessions on lines of their own, after this machine's tabs: a group only it has, then its machine's block named by its
    /// alias; each pill in its range `o<I>`, its name read by q/h from its own variable; those lines walk no window (`@daneel_gr<k>`), and each
    /// status line shows its layout line's text (`DANEEL_RMT_S<k>`).
    #[test]
    fn remote_sessions_are_drawn_on_their_lines() {
        let windows = [(0, 0, true, "", ""), (1, 1, false, "", "")];
        let base = read(120, ("side", ""), &windows, &[]);
        let out = remoted(&base, NOW + 30, "␞host-b␟bee␞", TWO, &[], "");
        let c = plan_at(&out, NONCE, &Looks::default(), NOW);
        let env = env_of(&c);
        let at = |n: &str| env.get(&("$0".to_owned(), n.to_owned())).cloned();
        assert_eq!(at("DANEEL_RMT_X0"), None, "{env:?}");
        let x1 = at("DANEEL_RMT_X1").expect("line 1");
        let x2 = at("DANEEL_RMT_X2").expect("line 2");
        assert!(
            x1.contains("▾ ops") && x1.contains("#[range=user|o0]"),
            "{x1}"
        );
        assert!(
            x1.contains("#{q/h:DANEEL_RMT_N0}") && x1.contains("#{E:DANEEL_RMT_M0}"),
            "{x1}"
        );
        assert!(
            x2.contains("▾ bee") && x2.contains("#[range=user|o1]"),
            "{x2}"
        );
        // the machine not reached: its name dim
        assert!(x2.contains(",#[fg=#333333]#[bg=#111111]}"), "{x2}");
        assert!(x1.contains(",#[fg=#222222]#[bg=#111111]}"), "{x1}");
        assert_eq!(at("DANEEL_RMT_S0"), Some(crate::remote::shown(0)));
        assert_eq!(at("DANEEL_RMT_S11"), Some(crate::remote::shown(11)));
        assert!(
            crate::remote::shown(5)
                .ends_with(",#{?#{client_picture},#{E:DANEEL_RMT_P5},#{E:DANEEL_RMT_X5}}}")
        );
        // the picture's text and both hover texts beside the cells', and the hover's columns
        for form in ["P", "V", "W"] {
            assert!(
                at(&format!("DANEEL_RMT_{form}1")).is_some_and(|t| t.contains("#[range=user|o0]")),
                "{form}"
            );
        }
        assert!(
            at("DANEEL_RMT_V2").is_some_and(|t| t.contains("o1:2},")),
            "{env:?}"
        );
        let g = at("DANEEL_RMT_G").expect("columns");
        assert!(
            g.starts_with(" o0=") && g.contains(" o1=") && g.ends_with(' '),
            "{g}"
        );
        assert!(at("DANEEL_RMT_H").is_some_and(|h| h.ends_with(":3")));
        let w = written(&options_of(&c));
        assert_eq!(value(&w, "$0", "@daneel_grem"), " 1 2 ");
        assert_eq!(value(&w, "$0", "@daneel_gr0"), "");
        assert_eq!(value(&w, "$0", "@daneel_gr1"), "1");
        assert_eq!(value(&w, "$0", "@daneel_gr2"), "1");
        assert_eq!(value(&w, "$0", "@daneel_glines"), "3");
        // its client is drawn again: no hook does for a variable
        assert_eq!(redrawn(&c), 1);
        // what is there already is not written again, nor drawn
        let h = at("DANEEL_RMT_H").unwrap_or_default();
        let again = remoted(&base, NOW + 30, "␞host-b␟bee␞", TWO, &[], &h);
        let c = plan_at(&again, NONCE, &Looks::default(), NOW);
        assert!(env_of(&c).is_empty());
        assert_eq!(redrawn(&c), 0);
    }

    /// A remote session whose group this session has goes after that group's last tab, on its line: that line still walks its windows.
    #[test]
    fn a_remote_session_joins_its_groups_line() {
        let windows = [(0, 0, true, "", "ops")];
        let base = read(120, ("side", ""), &windows, &[]);
        let out = remoted(
            &base,
            NOW + 30,
            "",
            &TWO[..TWO.find("␞1").unwrap_or(0)],
            &[],
            "",
        );
        let c = plan_at(&out, NONCE, &Looks::default(), NOW);
        let env = env_of(&c);
        let x0 = env
            .get(&("$0".to_owned(), "DANEEL_RMT_X0".to_owned()))
            .expect("line 0");
        // no side column of its own: the window's pill draws it
        assert!(x0.starts_with(" #[range=user|o0]"), "{x0}");
        assert!(x0.contains("host-b  "), "{x0}");
        let w = written(&options_of(&c));
        assert_eq!(value(&w, "$0", "@daneel_gr0"), "");
        assert_eq!(value(&w, "$0", "@daneel_grem"), "");
    }

    /// The owner's case (31 Dec): tabs of this machine in no group, then view tabs of two other machines in no group: each machine's view tabs
    /// stand in that machine's block, as its remote pills do (crate::blocks), named by its alias, a colour of its own; this machine's tabs in
    /// no group stay in none. One source for "which block": `@daneel_gkey` (`#m:HOST`, never a group's name: the name rule refuses `#`) and
    /// `@daneel_gbname`, what bar.nix draws. A view tab in a group stays in that group; a remote pill of that machine in no group joins its
    /// block. Negatives: no view tab, no machine block; the machine's block is no group (never in the server's group colours).
    #[test]
    fn view_tabs_in_no_group_stand_in_their_machines_block() {
        let windows = [
            (0, 0, true, "", ""),
            (1, 1, false, "", ""),
            (2, 2, false, "", ""),
            (3, 3, false, "", ""),
            (4, 4, false, "", ""),
            (5, 5, false, "", "web"),
        ];
        let now = [
            ("@3", "host", "host-a"),
            ("@4", "host", "host-b"),
            ("@5", "host", "host-b"),
        ];
        let base = read(120, ("side", ""), &windows, &now);
        // host-b's pills 7 (the view tab @4 shows it) and 8 in no group, 8 shown by no view here: a view tab whose session has a group on its
        // own machine takes that group (below), so the block's view tab shows one of none
        let nogroup = "␞0␟host-b␟100-200␟7␟␟1␞1␟host-b␟100-200␟8␟␟0";
        let out = remoted(
            &base,
            NOW + 30,
            "␞host-a␟desk-a",
            nogroup,
            &[(4, "host-b/100-200/7")],
            "",
        );
        let w = written(&options_of(&plan_at(&out, NONCE, &Looks::default(), NOW)));
        for id in ["@0", "@1", "@2"] {
            assert_eq!(
                value(&w, id, "@daneel_gslot"),
                "",
                "{id} of here, in no group: {w:?}"
            );
            assert_eq!(value(&w, id, "@daneel_gkey"), "", "{id}");
        }
        assert_eq!(value(&w, "@3", "@daneel_gkey"), "#m:host-a");
        assert_eq!(value(&w, "@3", "@daneel_gbname"), "desk-a", "its alias");
        assert_eq!(value(&w, "@4", "@daneel_gkey"), "#m:host-b");
        assert_eq!(value(&w, "@4", "@daneel_gbname"), "host-b");
        // a view tab in a group stays in it: a group has no key or name of its own (bar.nix draws its @daneel_group)
        assert_eq!(value(&w, "@5", "@daneel_gkey"), "", "{w:?}");
        assert_eq!(value(&w, "@5", "@daneel_gbname"), "");
        assert!(!value(&w, "@5", "@daneel_gi").is_empty());
        assert_ne!(value(&w, "@5", "@daneel_gi"), value(&w, "@3", "@daneel_gi"));
        let (a, b) = (
            value(&w, "@3", "@daneel_gslot"),
            value(&w, "@4", "@daneel_gslot"),
        );
        assert!(
            !a.is_empty() && !b.is_empty() && a != b,
            "a colour of its own each: {a} {b}"
        );
        assert!(
            !value(&w, "", crate::group::KEPT).contains(MACHINE),
            "{w:?}"
        );
        // host-b's pill in no group joins host-b's block here: no machine block of its own after this session's
        let env = env_of(&plan_at(&out, NONCE, &Looks::default(), NOW));
        let all: String = env.values().cloned().collect();
        assert!(!all.contains("▾ host-b"), "{all}");
        // the session @4 shows in ops on host-b (TWO): @4 takes ops there, a real group (view-group's rule comes first), and stands in no
        // machine's block
        let out = remoted(
            &base,
            NOW + 30,
            "␞host-a␟desk-a",
            TWO,
            &[(4, "host-b/100-200/7")],
            "",
        );
        let w = written(&options_of(&plan_at(&out, NONCE, &Looks::default(), NOW)));
        assert_eq!(value(&w, "@4", crate::group::OPTION), "ops", "{w:?}");
        assert_eq!(value(&w, "@4", TAKEN), "ops");
        assert_eq!(value(&w, "@4", "@daneel_gkey"), "");
        assert_eq!(value(&w, "@3", "@daneel_gkey"), "#m:host-a");
        // a person's own group named as a machine (a tab of here in `host-b`): two blocks, one of each, two colours
        let named = [
            (0, 0, true, "", ""),
            (4, 4, false, "", ""),
            (6, 6, false, "", "host-b"),
        ];
        let base = read(120, ("side", ""), &named, &[("@4", "host", "host-b")]);
        let out = remoted(&base, NOW + 30, "", nogroup, &[(4, "host-b/100-200/7")], "");
        let w = written(&options_of(&plan_at(&out, NONCE, &Looks::default(), NOW)));
        assert_eq!(
            value(&w, "@6", "@daneel_gkey"),
            "",
            "a group: no key, its name is its group"
        );
        assert_eq!(value(&w, "@4", "@daneel_gkey"), "#m:host-b");
        assert_ne!(
            value(&w, "@6", "@daneel_gi"),
            value(&w, "@4", "@daneel_gi"),
            "{w:?}"
        );
        assert_ne!(
            value(&w, "@6", "@daneel_gslot"),
            value(&w, "@4", "@daneel_gslot"),
            "{w:?}"
        );
        // no view tab: no machine block, host-b's pill in its machine's block as before
        let plain = read(120, ("side", ""), &windows[..3], &[]);
        let out = remoted(&plain, NOW + 30, "", TWO, &[], "");
        let w = written(&options_of(&plan_at(&out, NONCE, &Looks::default(), NOW)));
        for id in ["@0", "@1", "@2"] {
            assert_eq!(value(&w, id, "@daneel_gkey"), "", "{id}");
        }
    }

    /// A machine's block of view tabs stands where crate::blocks puts a machine's: after this machine's groups and the groups only other
    /// machines hold, whatever its first tab's index (audit: it stood among this machine's groups by its first tab). Negative: with the grid
    /// drawing groups by first tab alone, host-a's block was on the line after `web`, before `ops`.
    #[test]
    fn a_machine_block_comes_after_the_groups_only_other_machines_hold() {
        let windows = [
            (0, 0, true, "", ""),
            (1, 1, false, "", "web"),
            (2, 2, false, "", ""),
            (3, 3, false, "", "ops"),
        ];
        let base = read(120, ("side", ""), &windows, &[("@2", "host", "host-a")]);
        let infra = "␞0␟host-b␟100-200␟7␟infra␟0";
        let out = remoted(&base, NOW + 30, "", infra, &[], "");
        let plan = plan_at(&out, NONCE, &Looks::default(), NOW);
        let w = written(&options_of(&plan));
        let line = |id: &str| {
            value(&w, id, "@daneel_gline")
                .parse::<u16>()
                .expect("a line")
        };
        assert!(line("@3") > line("@1"), "{w:?}");
        assert!(line("@2") > line("@3"), "host-a's block after ops: {w:?}");
        let env = env_of(&plan);
        let infra_at = env
            .iter()
            .find(|(_, v)| v.contains("▾ infra"))
            .and_then(|((_, k), _)| {
                k.trim_start_matches(|c: char| !c.is_ascii_digit())
                    .parse::<u16>()
                    .ok()
            })
            .expect("infra's block");
        assert!(
            line("@2") > infra_at,
            "host-a's block after infra ({infra_at}): {w:?}"
        );
    }

    /// One pill a session: none where the view tab of that session is in this one (its `@daneel_target`); the one beside it stays.
    #[test]
    fn no_pill_where_its_view_tab_is_in_this_session() {
        let windows = [(0, 0, true, "", ""), (5, 1, false, "", "")];
        let base = read(120, ("side", ""), &windows, &[]);
        let out = remoted(&base, NOW + 30, "", TWO, &[(5, "host-b/100-200/7")], "");
        let env = env_of(&plan_at(&out, NONCE, &Looks::default(), NOW));
        let all: String = env.values().cloned().collect();
        assert!(!all.contains("|o0]"), "{env:?}");
        assert!(all.contains("|o1]"), "{env:?}");
        // a target of another pane is no view of it
        let out = remoted(&base, NOW + 30, "", TWO, &[(5, "host-b/100-200/77")], "");
        let all: String = env_of(&plan_at(&out, NONCE, &Looks::default(), NOW))
            .values()
            .cloned()
            .collect();
        assert!(all.contains("|o0]") && all.contains("|o1]"), "{all}");
    }

    /// A view tab and its session stand under one group on one screen: a view tab with no group of its own takes the group its session has
    /// on its own machine (its record) as a real one, `@daneel_group` and `TAKEN` 1 written, and is laid out in it at once; while the mark is
    /// 1 it follows that machine (there none: unset); a group given to the view tab here wins, and the session's record takes it too, so
    /// that its own machine's group is no group of this screen (its pill in another session draws in the view tab's). Negatives: a view of a
    /// session of no group, and no view, leave the tab in none; a tab a person took out (`-`) takes nothing; past the lease nothing is
    /// written.
    /// Re-audit L4: a take is written only where the tab is as the layout read it, so that a person's set or clear between the read and the
    /// write stands: what was read goes beside the tab as words, the check compares options (no value is ever a format), the writes run under
    /// it, and the words go after it. Negative: the take of before was two plain set-options.
    #[test]
    fn a_take_is_a_check_and_set() {
        let windows = [(0, 0, true, "", ""), (5, 1, false, "", "ops")];
        let base = read(120, ("side", ""), &windows, &[("@5", "taken", "ops")]);
        let api = "␞0␟host-b␟100-200␟7␟api␟1";
        let out = remoted(&base, NOW + 30, "", api, &[(5, "host-b/100-200/7")], "");
        let c = plan_at(&out, NONCE, &Looks::default(), NOW);
        let option = crate::group::OPTION;
        assert!(
            !c.iter()
                .any(|c| c[0] == "set-option" && c.get(4).map(String::as_str) == Some(option)),
            "no plain write: {c:?}"
        );
        let at = c
            .iter()
            .position(|c| c[0] == "if-shell" && c.get(4).map(String::as_str) == Some(TAKE_IF))
            .expect("a guarded take");
        assert_eq!(c[at][1..4], ["-F", "-t", "@5"]);
        assert_eq!(
            c[at - 2],
            words(&["set-option", "-wq", "-t", "@5", GEXPECT, "ops"])
        );
        assert_eq!(
            c[at - 1],
            words(&["set-option", "-wq", "-t", "@5", TEXPECT, "ops"])
        );
        assert_eq!(
            unquoted(&c[at][5]),
            words(&[
                "set-option",
                "-wq",
                "-t",
                "@5",
                option,
                "api",
                ";",
                "set-option",
                "-wq",
                "-t",
                "@5",
                TAKEN,
                "api"
            ])
        );
        assert_eq!(
            c[at + 1],
            words(&["set-option", "-wqu", "-t", "@5", GEXPECT])
        );
        assert_eq!(
            c[at + 2],
            words(&["set-option", "-wqu", "-t", "@5", TEXPECT])
        );
        // nothing read (no group, no mark): the words unset, so that the check is of empty options
        let windows = [(0, 0, true, "", ""), (5, 1, false, "", "")];
        let base = read(120, ("side", ""), &windows, &[]);
        let out = remoted(&base, NOW + 30, "", api, &[(5, "host-b/100-200/7")], "");
        let c = plan_at(&out, NONCE, &Looks::default(), NOW);
        let at = c
            .iter()
            .position(|c| c[0] == "if-shell" && c.get(4).map(String::as_str) == Some(TAKE_IF))
            .expect("a guarded take");
        assert_eq!(
            c[at - 2],
            words(&["set-option", "-wqu", "-t", "@5", GEXPECT])
        );
        assert_eq!(
            c[at - 1],
            words(&["set-option", "-wqu", "-t", "@5", TEXPECT])
        );
    }

    /// The guarded take as tmux runs it (audit of these fixes; the lab's tmux, 3.8a): each name the rule takes comes back exactly, through the
    /// layout's own lists (`lists`, as the bar's if-shell runs them: two parses of the take's writes) and the take's if-shell; and a person's
    /// set between the read and the write stands (the check false). Negatives: the check as `1`, or without its mark's half, lets the
    /// person's web be written over.
    #[test]
    fn a_guarded_take_writes_the_name_whole_and_stands_back_for_a_person() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let t = daneel_lab::Server::start("gtake");
        let id = t
            .ok(&["display-message", "-p", "#{window_id}"])
            .trim()
            .to_owned();
        let n: u32 = id[1..].parse().expect("a window id");
        let base = read(120, ("side", ""), &[(n, 0, true, "", "")], &[]);
        let takes = |name: &str| {
            let rmt = format!("␞0␟host-b␟100-200␟7␟{name}␟1");
            let out = remoted(&base, NOW + 30, "", &rmt, &[(n, "host-b/100-200/7")], "");
            let c: Vec<Vec<String>> = plan_at(&out, NONCE, &Looks::default(), NOW)
                .into_iter()
                .filter(|c| c.get(3) == Some(&id))
                .collect();
            assert!(c.iter().any(|c| c[0] == "if-shell"), "{name}: {c:?}");
            lists(&c)
        };
        let show = |o: &str| {
            t.ok(&["show-options", "-wqv", "-t", &id, o])
                .trim_end_matches('\n')
                .to_owned()
        };
        let unset = |o: &str| t.ok(&["set-option", "-wu", "-t", &id, o]);
        let mut tried = 0;
        for name in [
            "ops", "$HOME", "~x", "a\"b", "a\\b", "x;y", "a}b", "a,b", "'q'", "a b", "#{pid}",
        ] {
            if !name_ok(name) {
                continue;
            }
            tried += 1;
            let lists = takes(name);
            unset(crate::group::OPTION);
            unset(TAKEN);
            for l in &lists {
                t.ok(&["if-shell", "-F", "1", l]);
            }
            assert_eq!(show(crate::group::OPTION), name);
            assert_eq!(show(TAKEN), name);
            assert_eq!(
                (show(GEXPECT), show(TEXPECT)),
                (String::new(), String::new())
            );
        }
        assert!(tried >= 8, "{tried} names the rule takes");
        // read in none; a person's web comes before the write: it stands, and no mark
        let lists = takes("ops");
        unset(TAKEN);
        t.ok(&["set-option", "-w", "-t", &id, crate::group::OPTION, "web"]);
        for l in &lists {
            t.ok(&["if-shell", "-F", "1", l]);
        }
        assert_eq!(show(crate::group::OPTION), "web");
        assert_eq!(show(TAKEN), "");
        // and a person's clear (`-`) the same
        unset(crate::group::OPTION);
        t.ok(&["set-option", "-w", "-t", &id, TAKEN, "-"]);
        for l in &lists {
            t.ok(&["if-shell", "-F", "1", l]);
        }
        assert_eq!(show(crate::group::OPTION), "");
        assert_eq!(show(TAKEN), "-");
        // the agent's restore of the groups after a restart (save_filter_groups_restored: the group and the mark in one list) between a
        // take's read and its write (audit of the upgrade to 2264c275, finding 1): the take stands back, for the person's group and for the
        // person's none; and a take read when the tab was in a name taken before (ops) stands back the same for the group restored
        let restore_group = [
            "set-option",
            "-w",
            "-t",
            &id,
            crate::group::OPTION,
            "web",
            ";",
            "set-option",
            "-w",
            "-u",
            "-t",
            &id,
            TAKEN,
        ];
        let restore_none = [
            "set-option",
            "-w",
            "-u",
            "-t",
            &id,
            crate::group::OPTION,
            ";",
            "set-option",
            "-w",
            "-t",
            &id,
            TAKEN,
            "-",
        ];
        for (restore, after) in [(&restore_group, ("web", "")), (&restore_none, ("", "-"))] {
            unset(crate::group::OPTION);
            unset(TAKEN);
            let lists = takes("ops");
            t.ok(restore);
            for l in &lists {
                t.ok(&["if-shell", "-F", "1", l]);
            }
            assert_eq!(
                (show(crate::group::OPTION), show(TAKEN)),
                (after.0.to_owned(), after.1.to_owned())
            );
        }
        let taken_before = read(
            120,
            ("side", ""),
            &[(n, 0, true, "", "ops")],
            &[(&id, "taken", "ops")],
        );
        let rmt = "␞0␟host-b␟100-200␟7␟api␟1";
        let out = remoted(
            &taken_before,
            NOW + 30,
            "",
            rmt,
            &[(n, "host-b/100-200/7")],
            "",
        );
        let c: Vec<Vec<String>> = plan_at(&out, NONCE, &Looks::default(), NOW)
            .into_iter()
            .filter(|c| c.get(3) == Some(&id))
            .collect();
        assert!(
            c.iter().any(|c| c[0] == "if-shell"),
            "a take of api over ops: {c:?}"
        );
        let lists = super::lists(&c);
        t.ok(&["set-option", "-w", "-t", &id, crate::group::OPTION, "ops"]);
        t.ok(&["set-option", "-w", "-t", &id, TAKEN, "ops"]);
        t.ok(&restore_group);
        for l in &lists {
            t.ok(&["if-shell", "-F", "1", l]);
        }
        assert_eq!(
            (show(crate::group::OPTION), show(TAKEN)),
            ("web".to_owned(), String::new())
        );
    }

    /// The takes are the last commands of a layout (audit of the upgrade to 2264c275, finding 7): tmux ends a list at its first failing
    /// command, and a take of a tab closed since the read fails its `-t`; after the first take only takes follow.
    #[test]
    fn the_takes_come_last() {
        // TWO: the view tab takes ops from the first record, and the second is drawn on a line of its own, so the client is drawn again
        let base = read(
            120,
            ("side", ""),
            &[(0, 0, true, "", ""), (5, 1, false, "", "")],
            &[],
        );
        let out = remoted(&base, NOW + 30, "", TWO, &[(5, "host-b/100-200/7")], "");
        let c = plan_at(&out, NONCE, &Looks::default(), NOW);
        let take = |c: &Vec<String>| {
            c.iter().any(|w| w == TAKE_IF) || c.iter().any(|w| w == GEXPECT || w == TEXPECT)
        };
        let first = c.iter().position(take).expect("a take");
        // the takes, then only the clients drawn again (a taken tab's name is read from @daneel_group), as often as before the takes
        let again = c[first..]
            .iter()
            .position(|c| c[0] == "refresh-client")
            .map_or(c.len(), |i| first + i);
        assert!(
            c[first..again].iter().all(take),
            "after the first take: {:?}",
            &c[first..]
        );
        assert!(
            c[again..].iter().all(|c| c[0] == "refresh-client"),
            "after the takes: {:?}",
            &c[again..]
        );
        let refreshed = |c: &[Vec<String>]| c.iter().filter(|c| c[0] == "refresh-client").count();
        assert!(refreshed(&c[..first]) > 0, "a client drawn: {c:?}");
        assert_eq!(refreshed(&c[again..]), refreshed(&c[..first]), "{c:?}");
        assert!(first > 0 && !c[..first].iter().any(take), "{c:?}");
        // one record, the view's: no line of its own is drawn, the client is not drawn for its lines, and still once after the takes
        let one = remoted(
            &base,
            NOW + 30,
            "",
            "␞0␟host-b␟100-200␟7␟ops␟1",
            &[(5, "host-b/100-200/7")],
            "",
        );
        let c = plan_at(&one, NONCE, &Looks::default(), NOW);
        let first = c.iter().position(take).expect("a take");
        assert_eq!(refreshed(&c[..first]), 0, "{c:?}");
        assert_eq!(refreshed(&c[first..]), 1, "{c:?}");
    }

    /// Re-audit M1 and L5. A person's set leaves no mark (group.rs `step_args`), so a group equal to a name taken before is the person's and
    /// is not followed: ops with no mark, host-b's session in api there, nothing written. A person's none (`-`) on a view tab that is not its
    /// session's first takes nothing either (the first view tab is in web, a person's). Negative: with the take filter of before, @6 took web.
    #[test]
    fn a_persons_word_is_not_taken_over() {
        let groups = |out: &str| written(&options_of(&plan_at(out, NONCE, &Looks::default(), NOW)));
        let option = |id: &str| (id.to_owned(), crate::group::OPTION.to_owned());
        let api = "␞0␟host-b␟100-200␟7␟api␟1";
        let set = [(0, 0, true, "", ""), (5, 1, false, "", "ops")];
        let base = read(120, ("side", ""), &set, &[]);
        let out = remoted(&base, NOW + 30, "", api, &[(5, "host-b/100-200/7")], "");
        let w = groups(&out);
        assert!(!w.contains_key(&option("@5")), "{w:?}");
        let two = [
            (0, 0, true, "", ""),
            (5, 1, false, "", "web"),
            (6, 2, false, "", ""),
        ];
        let base = read(120, ("side", ""), &two, &[("@6", "taken", "-")]);
        let views = [(5, "host-b/100-200/7"), (6, "host-b/100-200/7")];
        let out = remoted(&base, NOW + 30, "", TWO, &views, "");
        let w = groups(&out);
        assert!(!w.contains_key(&option("@6")), "{w:?}");
        assert!(!w.contains_key(&option("@5")), "{w:?}");
    }

    #[test]
    fn a_view_tab_and_its_session_have_one_group() {
        let windows = [(0, 0, true, "", ""), (5, 1, false, "", "")];
        let base = read(120, ("side", ""), &windows, &[]);
        let groups = |out: &str| written(&options_of(&plan_at(out, NONCE, &Looks::default(), NOW)));
        let out = remoted(&base, NOW + 30, "", TWO, &[(5, "host-b/100-200/7")], "");
        let w = groups(&out);
        assert_ne!(
            value(&w, "@5", "@daneel_gslot"),
            "",
            "a view of host-b's session in ops: {w:?}"
        );
        assert_eq!(value(&w, "@5", crate::group::OPTION), "ops", "{w:?}");
        assert_eq!(value(&w, "@5", TAKEN), "ops", "{w:?}");
        assert!(value(&w, "", crate::group::KEPT).contains(" ops#"), "{w:?}");
        for t in [&[(5, "host-b/100-200/8")][..], &[]] {
            let out = remoted(&base, NOW + 30, "", TWO, t, "");
            let w = groups(&out);
            assert_eq!(value(&w, "@5", "@daneel_gslot"), "", "{t:?}");
            assert!(
                !w.contains_key(&("@5".to_owned(), crate::group::OPTION.to_owned())),
                "{t:?}: {w:?}"
            );
        }
        // taken out by a person: nothing taken; past the lease: nothing written
        let out_ = read(120, ("side", ""), &windows, &[("@5", "taken", "-")]);
        let out = remoted(&out_, NOW + 30, "", TWO, &[(5, "host-b/100-200/7")], "");
        let w = groups(&out);
        assert!(
            !w.contains_key(&("@5".to_owned(), crate::group::OPTION.to_owned())),
            "{w:?}"
        );
        assert_eq!(value(&w, "@5", "@daneel_gslot"), "");
        let out = remoted(&base, NOW - 1, "", TWO, &[(5, "host-b/100-200/7")], "");
        assert!(!groups(&out).contains_key(&("@5".to_owned(), crate::group::OPTION.to_owned())));
        // taken before: in step (ops again: nothing written), and host-b's session in no group now: unset with its mark (nothing taken: the
        // next group there is taken again); a person's group (web over a taken ops) is not followed
        let taken = [(0, 0, true, "", ""), (5, 1, false, "", "ops")];
        let out_ = read(120, ("side", ""), &taken, &[("@5", "taken", "ops")]);
        let out = remoted(&out_, NOW + 30, "", TWO, &[(5, "host-b/100-200/7")], "");
        let w = groups(&out);
        assert!(
            !w.contains_key(&("@5".to_owned(), crate::group::OPTION.to_owned())),
            "{w:?}"
        );
        let out = remoted(&out_, NOW + 30, "", TWO, &[(5, "host-b/100-200/8")], "");
        let w = groups(&out);
        assert_eq!(
            w.get(&("@5".to_owned(), crate::group::OPTION.to_owned()))
                .map(String::as_str),
            Some(""),
            "{w:?}"
        );
        assert_eq!(
            w.get(&("@5".to_owned(), TAKEN.to_owned()))
                .map(String::as_str),
            Some(""),
            "{w:?}"
        );
        assert_eq!(value(&w, "@5", "@daneel_gslot"), "");
        let given = [(0, 0, true, "", ""), (5, 1, false, "", "web")];
        let out_ = read(120, ("side", ""), &given, &[("@5", "taken", "ops")]);
        let out = remoted(&out_, NOW + 30, "", TWO, &[(5, "host-b/100-200/8")], "");
        let w = groups(&out);
        assert!(
            !w.contains_key(&("@5".to_owned(), crate::group::OPTION.to_owned())),
            "{w:?}"
        );
        let windows = [(0, 0, true, "", ""), (5, 1, false, "", "web")];
        let base = read(120, ("side", ""), &windows, &[]);
        let out = remoted(&base, NOW + 30, "", TWO, &[(5, "host-b/100-200/7")], "");
        let kept = groups(&out);
        let kept = value(&kept, "", crate::group::KEPT);
        assert!(kept.contains(" web#") && !kept.contains("ops"), "{kept}");
        // without the view, host-b's session keeps ops beside web
        let out = remoted(&base, NOW + 30, "", TWO, &[], "");
        let kept = groups(&out);
        assert!(
            value(&kept, "", crate::group::KEPT).contains(" ops#"),
            "{kept:?}"
        );
    }

    /// Past the service's lease nothing of other machines is drawn (MEDIUM 2 of the plan's audit: a stop or a crash leaves no stale pill), and
    /// what a session held of them goes.
    #[test]
    fn past_the_lease_remote_pills_go() {
        let windows = [(0, 0, true, "", "")];
        let base = read(120, ("side", ""), &windows, &[]);
        let live = remoted(&base, NOW + 1, "", TWO, &[], "");
        let h = env_of(&plan_at(&live, NONCE, &Looks::default(), NOW))
            .get(&("$0".to_owned(), "DANEEL_RMT_H".to_owned()))
            .cloned()
            .expect("drawn while the lease runs");
        for until in [NOW, NOW - 5, 0] {
            let out = remoted(&base, until, "", TWO, &[], &h);
            let c = plan_at(&out, NONCE, &Looks::default(), NOW);
            let env = env_of(&c);
            assert!(
                !env.is_empty() && env.values().all(String::is_empty),
                "{until}: {env:?}"
            );
            assert!(env.contains_key(&("$0".to_owned(), "DANEEL_RMT_X2".to_owned())));
            assert_eq!(
                value(&written(&options_of(&c)), "$0", "@daneel_glines"),
                "1"
            );
        }
        // and a server without the lease at all draws none
        let out = remoted(&base, 0, "", TWO, &[], "");
        assert!(env_of(&plan_at(&out, NONCE, &Looks::default(), NOW)).is_empty());
    }

    /// The status lines show the lines from the wheel's place: after a scroll the twelve S values start there.
    #[test]
    fn the_shown_lines_follow_the_wheels_place() {
        let windows = [(0, 0, true, "", "")];
        let now = [
            ("", "rows", "2"),
            ("$0", "@daneel_bar_top", "1"),
            ("$0", "@daneel_gcur", "@0"),
        ];
        let base = read(120, ("side", ""), &windows, &now);
        let out = remoted(&base, NOW + 30, "", TWO, &[], "");
        let c = plan_at(&out, NONCE, &Looks::default(), NOW);
        let env = env_of(&c);
        assert_eq!(
            env.get(&("$0".to_owned(), "DANEEL_RMT_S0".to_owned()))
                .map(String::as_str),
            Some(crate::remote::shown(1).as_str())
        );
        let w = written(&options_of(&c));
        assert_eq!(value(&w, "$0", "@daneel_gr0"), "1");
        assert_eq!(value(&w, "$0", "@daneel_gr1"), "1");
    }

    /// The read's `O` line with its field `n` (0: the `O`) as `v`.
    fn o_field(out: &str, n: usize, v: &str) -> String {
        out.lines()
            .map(|l| {
                if l.starts_with("O\t") {
                    let mut f: Vec<&str> = l.split('\t').collect();
                    if f.len() <= n {
                        f.resize(n + 1, "");
                    }
                    f[n] = v;
                    format!("{}\n", f.join("\t"))
                } else {
                    format!("{l}\n")
                }
            })
            .collect()
    }

    /// `@daneel_pic` of the tests: colour i is `#iiiiii` (group colour 1 `#040404`, its tint `#0c0c0c`).
    fn pic_colours() -> String {
        (0..crate::picture::COLOURS)
            .map(|i| format!("#{i:02x}{i:02x}{i:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The O line's fields that matter here.
    const O_COLOURS: usize = 10;
    const O_STYLE: usize = 11;
    const O_TINTED: usize = 12;
    const O_URGENT: usize = 22;
    const O_NAMES: usize = 23;
    const O_COUNTED: usize = 24;

    /// Other machines' pills are in the picture's geometry after the tabs, with ids past every window's (the highest, plus one, plus the
    /// record's I), each with its cell and its group's colour slot: a group only another machine has takes a colour of its own, kept as the
    /// others are; a machine's block none. Negative: without them the geometry has the tabs alone (the picture's test in bar_grid.rs).
    #[test]
    fn remote_pills_are_in_the_geometry_past_the_window_ids() {
        let windows = [(0, 0, true, "", ""), (4, 1, false, "", "")];
        let base = read(120, ("side", ""), &windows, &[]);
        let out = o_field(
            &remoted(&base, NOW + 30, "", TWO, &[], ""),
            O_COLOURS,
            &pic_colours(),
        );
        let c = plan_at(&out, NONCE, &Looks::default(), NOW);
        let w = written(&options_of(&c));
        let geometry = value(&w, "$0", "@daneel_ggeom");
        let far: Vec<Vec<&str>> = geometry
            .split(' ')
            .filter(|p| p.starts_with("@5:") || p.starts_with("@6:"))
            .map(|p| p.split(':').collect())
            .collect();
        assert_eq!(far.len(), 2, "{geometry}");
        assert_eq!((far[0][1], far[1][1]), ("1", "2"), "{geometry}");
        assert_ne!(far[0][4], "0", "ops has a colour: {geometry}");
        assert_eq!(far[1][4], "0", "a machine's block none: {geometry}");
        assert!(geometry.find("@4:") < geometry.find("@5:"), "{geometry}");
        assert!(value(&w, "", crate::group::KEPT).contains(" ops#"), "{w:?}");
    }

    /// A remote pill of a group draws in that group's colour as its tabs do: border, its caps; fill, its paper; on a tinted line the tint
    /// under it. Negative: neutral and untinted, nothing of the group's colour.
    #[test]
    fn a_grouped_remote_pill_draws_in_its_groups_colour() {
        let windows = [(0, 0, true, "", "ops")];
        let base = read(120, ("side", ""), &windows, &[]);
        let one = &TWO[..TWO.find("␞1").unwrap_or(0)];
        let x0 = |style: &str, tinted: &str| {
            let out = o_field(
                &remoted(&base, NOW + 30, "", one, &[], ""),
                O_COLOURS,
                &pic_colours(),
            );
            let out = o_field(&o_field(&out, O_STYLE, style), O_TINTED, tinted);
            let env = env_of(&plan_at(&out, NONCE, &Looks::default(), NOW));
            let at = |n: &str| {
                env.get(&("$0".to_owned(), n.to_owned()))
                    .cloned()
                    .unwrap_or_default()
            };
            (at("DANEEL_RMT_X0"), at("DANEEL_RMT_P0"))
        };
        let (border, over) = x0("border", "0");
        assert!(
            border.contains("#[fg=#040404]#[bg=default]\u{e0b6}"),
            "{border}"
        );
        assert!(over.contains("#[fg=#040404]#[bg=default] "), "{over}");
        let (fill, _) = x0("fill", "1");
        assert!(fill.starts_with("#[bg=#0c0c0c] #[range=user|o0]"), "{fill}");
        assert!(fill.contains(",#[fg=#777777]#[bg=#040404]}"), "{fill}");
        let (plain, _) = x0("neutral", "0");
        assert!(
            !plain.contains("#040404") && !plain.contains("#0c0c0c"),
            "{plain}"
        );
    }

    /// The marks of the lines scrolled away read the states of other machines' sessions on them (DANEEL_RMT_UA, _UB): each line's states
    /// under the test of its place against the wheel's, drawn with no layout; a line that can never be hidden on that side has none.
    #[test]
    fn the_marks_of_hidden_lines_read_remote_states() {
        let windows = [(0, 0, true, "", "")];
        let now = [("", "rows", "1")];
        let base = read(120, ("side", ""), &windows, &now);
        let out = remoted(&base, NOW + 30, "", TWO, &[], "");
        let env = env_of(&plan_at(&out, NONCE, &Looks::default(), NOW));
        let at = |n: &str| {
            env.get(&("$0".to_owned(), n.to_owned()))
                .cloned()
                .unwrap_or_default()
        };
        assert_eq!(
            at("DANEEL_RMT_UA"),
            "#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{?#{e|<|:1,#{@daneel_bar_top}},#{DANEEL_RMT_U0},},}"
        );
        assert_eq!(
            at("DANEEL_RMT_UB"),
            "#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{?#{e|>=|:1,#{e|+|:#{@daneel_bar_top},#{@daneel_gshown}}},#{DANEEL_RMT_U0},}#{?#{e|>=|:2,#{e|+|:#{@daneel_bar_top},#{@daneel_gshown}}},#{DANEEL_RMT_U1},},}"
        );
        // all lines shown: nothing to read
        let base = read(120, ("side", ""), &windows, &[]);
        let env = env_of(&plan_at(
            &remoted(&base, NOW + 30, "", TWO, &[], ""),
            NONCE,
            &Looks::default(),
            NOW,
        ));
        assert!(
            env.get(&("$0".to_owned(), "DANEEL_RMT_UA".to_owned()))
                .is_none_or(String::is_empty),
            "{env:?}"
        );
    }

    /// A group's other machines' sessions are counted with its tabs, and their states as the service had them at this layout: its folded
    /// entry says them. Negative: without the states read, the asking one is not counted.
    #[test]
    fn a_folded_group_counts_its_remote_sessions() {
        let windows = [(0, 0, true, "", ""), (1, 1, false, "", "ops")];
        let mut looks = Looks::default();
        looks.put(
            "ops",
            Look {
                slot: 0,
                folded: true,
            },
        );
        let base = read(120, ("side", ""), &windows, &[]);
        let out = remoted(&base, NOW + 30, "", TWO, &[], "");
        let w = written(&options_of(&plan_at(
            &o_field(&out, O_URGENT, "_ask_␟_busy_␟"),
            NONCE,
            &looks,
            NOW,
        )));
        assert_eq!(
            (
                value(&w, "@1", "@daneel_gct"),
                value(&w, "@1", "@daneel_gca")
            ),
            ("2", "1")
        );
        // the machine's own session is no group's
        assert_eq!(value(&w, "@1", "@daneel_gcw"), "");
        let c = plan_at(&out, NONCE, &looks, NOW);
        let w = written(&options_of(&c));
        assert_eq!(
            (
                value(&w, "@1", "@daneel_gct"),
                value(&w, "@1", "@daneel_gca")
            ),
            ("2", "")
        );
        // the sessions it counts, for the service's push (remote::COUNTED): written where it differs, and only then
        let counted = |c: &[Vec<String>]| {
            c.iter()
                .find(|x| {
                    x[0] == "set-environment"
                        && x.get(2).map(String::as_str) == Some(crate::remote::COUNTED)
                })
                .cloned()
        };
        assert_eq!(
            counted(&c).map(|x| x[1..].join(" ")),
            Some(format!("-gh {} {}", crate::remote::COUNTED, " 0 "))
        );
        assert_eq!(
            counted(&plan_at(
                &o_field(&out, O_COUNTED, " 0 "),
                NONCE,
                &looks,
                NOW
            )),
            None
        );
        // unfolded in the side form nothing counts it: the list goes
        let open = plan_at(
            &o_field(&out, O_COUNTED, " 0 "),
            NONCE,
            &Looks::default(),
            NOW,
        );
        assert_eq!(counted(&open).map(|x| x[1].clone()), Some("-gu".to_owned()));
    }

    /// A name with `#` gets its pad from the layout, which reads the names (remote.rs `hashes`): one `#` more, one column more of `p/`. Negative:
    /// with the names not read (B1's pad) both pads are the same.
    #[test]
    fn a_remote_name_with_a_hash_is_padded_by_the_layout() {
        let windows = [(0, 0, true, "", "")];
        let base = read(120, ("side", ""), &windows, &[]);
        let out = remoted(&base, NOW + 30, "", TWO, &[], "");
        let pad = |names: &str| {
            let env = env_of(&plan_at(
                &o_field(&out, O_NAMES, names),
                NONCE,
                &Looks::default(),
                NOW,
            ));
            let x = env
                .get(&("$0".to_owned(), "DANEEL_RMT_X1".to_owned()))
                .cloned()
                .unwrap_or_default();
            let rest = &x[x.find("#{p/").expect("a pad") + 4..];
            rest[..rest.find('/').expect("its end")]
                .parse::<u16>()
                .expect("a number")
        };
        assert_eq!(pad("PR #42␟x␟"), pad("PR 42␟x␟") + 1);
        assert_eq!(pad("##␟x␟"), pad("ab␟x␟") + 2);
    }

    /// A line holds only ids, numbers, the theme's colours and checked text: an alias the configuration would refuse is the machine's name, a
    /// record a forged one; nothing of a name but its variable's.
    #[test]
    fn a_remote_line_holds_nothing_that_is_not_checked() {
        let windows = [(0, 0, true, "", "")];
        // one line shown: the marks' formats are written too (the audit of B3, NIT 2), and hostile names read for their pads
        let base = read(120, ("side", ""), &windows, &[("", "rows", "1")]);
        let rmt = format!("{TWO}␞2␟host-b␟1-2␟9␟a%Y#[bg=red]␟1␞3␟host-b;x␟1-2␟9␟␟1");
        let out = remoted(&base, NOW + 30, "␞host-b␟b#[bg=red]%Y␞", &rmt, &[], "");
        let out = o_field(&out, O_NAMES, "#(touch x)%Y␟#[bg=red];x␟");
        let env = env_of(&plan_at(&out, NONCE, &Looks::default(), NOW));
        assert!(
            env.get(&("$0".to_owned(), "DANEEL_RMT_UB".to_owned()))
                .is_some_and(|u| !u.is_empty()),
            "{env:?}"
        );
        // the lease's `%s`, the one strftime is for, apart
        let all: String = env
            .values()
            .cloned()
            .collect::<String>()
            .replace("#{e|<|:%s,#{DANEEL_UNTIL}}", "");
        assert!(all.contains("▾ host-b"), "{all}");
        for bad in ["%", "bg=red", "|o2]", "|o3]", ";x", "touch"] {
            assert!(!all.contains(bad), "{bad}: {all}");
        }
    }

    /// The marks' formats stay under strftime's buffer at the most there can be (remote::MAX sessions on grid::REMOTE_LINES lines, one shown):
    /// remote::U_MAX bytes at most, and the cap refuses a line that would pass it. Negative: `marks_room` that always says yes fails its two
    /// refusals below.
    #[test]
    fn the_marks_formats_stay_under_strftimes_buffer() {
        let windows = [(0, 0, true, "", "")];
        let base = read(30, ("side", ""), &windows, &[("", "rows", "1")]);
        let mut rmt = String::new();
        for i in 0..crate::remote::MAX {
            let _ = write!(rmt, "␞{i}␟host-b␟100-200␟{i}␟␟1");
        }
        let env = env_of(&plan_at(
            &remoted(&base, NOW + 30, "", &rmt, &[], ""),
            NONCE,
            &Looks::default(),
            NOW,
        ));
        for f in ["DANEEL_RMT_UA", "DANEEL_RMT_UB"] {
            let v = env
                .get(&("$0".to_owned(), f.to_owned()))
                .cloned()
                .unwrap_or_default();
            assert!(
                !v.is_empty() && v.len() <= crate::remote::U_MAX,
                "{f}: {}",
                v.len()
            );
        }
        const { assert!(crate::remote::U_MAX < 8192) };
        let ids = "#{DANEEL_RMT_U127}".repeat(4);
        assert!(crate::remote::marks_room(&"x".repeat(4000), &ids));
        assert!(!crate::remote::marks_room(
            &"x".repeat(crate::remote::U_MAX - 100),
            &ids
        ));
        assert!(!crate::remote::marks_room(
            "",
            &"x".repeat(crate::remote::U_MAX)
        ));
    }

    #[test]
    fn a_hostile_group_name_reaches_no_command() {
        let name = "'; kill-server; '$(id)} ,{";
        let short = &name[..24];
        let windows = [(0, 0, true, "", short)];
        for form in ["side", "header"] {
            let commands = plan(
                &read(120, (form, ""), &windows, &[]),
                NONCE,
                &Looks::default(),
            );
            assert!(!commands.is_empty());
            assert!(
                commands.iter().flatten().all(|w| !w.contains("kill")),
                "{commands:?}"
            );
        }
    }

    #[test]
    fn command_lists_stay_under_tmux_limit() {
        let c = words(&["set-option", "-wq", "-t", "@1", "@daneel_gline", "0"]);
        let many: Vec<Vec<String>> = std::iter::repeat_n(c, 1000).collect();
        let lists = lists(&many);
        assert!(lists.len() > 1);
        for l in &lists {
            assert!(l.len() <= AT_ONCE);
            // the words and the `;` between the commands
            assert!(
                l.split(' ').count() <= MOST_WORDS,
                "{}",
                l.split(' ').count()
            );
            assert!(!l.ends_with(';'));
        }
        assert_eq!(
            lists
                .iter()
                .map(|l| l.matches(r#""set-option""#).count())
                .sum::<usize>(),
            1000
        );
    }

    /// `@daneel_gdrop` of one client's layout.
    fn zones(
        width: u16,
        form: &str,
        windows: &[(u32, u32, bool, &str, &str)],
        more: &[(&str, &str, &str)],
    ) -> String {
        let w = written(&plan(
            &read(width, (form, ""), windows, more),
            NONCE,
            &Looks::default(),
        ));
        value(&w, "$0", "@daneel_gdrop").to_owned()
    }

    const DROP: [(u32, u32, bool, &str, &str); 5] = [
        (0, 0, true, "", ""),
        (1, 1, false, "", "api"),
        (2, 2, false, "", "api"),
        (3, 3, false, "", "web"),
        (4, 4, false, "", ""),
    ];

    /// What a release on a blank means, by layout line: the ungrouped block leaves, a group's lines join it (the window that names it is its
    /// first tab), to the ends of each line.
    #[test]
    fn a_drop_on_a_line_of_one_group_is_that_group() {
        assert_eq!(zones(120, "side", &DROP, &[]), " 0=none 1=@1 2=@3 ");
        // the header lines are their group's too
        assert_eq!(
            zones(120, "header", &DROP, &[]),
            " 0=none 1=@1 2=@1 3=@3 4=@3 "
        );
    }

    /// A machine's block (view tabs in no group) is no group: a blank of its pills' lines is what a pill there is (drag.nix atPill, zoneOf),
    /// `m@` and the block's first tab; its header line is its name.
    #[test]
    fn a_drop_on_a_line_of_a_machines_block_is_its_pills() {
        let windows = [
            (0, 0, true, "", ""),
            (1, 1, false, "", ""),
            (2, 2, false, "", "api"),
            (3, 3, false, "", ""),
            (4, 4, false, "", ""),
        ];
        let views = [("@3", "host", "host-a"), ("@4", "host", "host-a")];
        assert_eq!(zones(120, "side", &windows, &views), " 0=none 1=@2 2=m@3 ");
        assert_eq!(
            zones(120, "header", &windows, &views),
            " 0=none 1=@2 2=@2 3=@3 4=m@3 "
        );
    }

    #[test]
    fn a_drop_in_the_form_off_changes_no_group() {
        assert_eq!(
            zones(120, "off", &DROP, &[("$0", "@daneel_gdrop", "old")]),
            ""
        );
    }

    /// A folded entry has a range of its own: its line says nothing for the blanks beside it.
    #[test]
    fn a_folded_entrys_line_says_nothing() {
        let mut looks = Looks::default();
        for name in ["api", "web"] {
            looks.put(
                name,
                Look {
                    slot: 0,
                    folded: true,
                },
            );
        }
        let w = written(&plan(&read(120, ("side", ""), &DROP, &[]), NONCE, &looks));
        assert_eq!(value(&w, "$0", "@daneel_gdrop"), " 0=none ");
    }

    #[test]
    fn a_drop_on_the_twelfth_line() {
        let windows: Vec<(u32, u32, bool, &str, &str)> = (0..12)
            .map(|i| (i, i, i == 0, "", if i < 11 { "" } else { "api" }))
            .collect();
        let got = zones(
            30,
            "side",
            &windows,
            &[("", "rows", "12"), ("", "room", "13")],
        );
        assert!(got.starts_with(" 0=none 1=none "), "{got}");
        assert!(got.ends_with(" 10=none 11=@11 "), "{got}");
    }
}
