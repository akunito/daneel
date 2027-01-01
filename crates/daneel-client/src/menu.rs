//! Boards 26–28 (D4a): the menus of the bar that depend on what the service knows. The counts menu, a host chip's menu, and the bar's own
//! menu (the background). Built here, pure, and opened by `daneel menu` with display-menu (an argv, no shell).
//!
//! tmux expands an item's label and command before it parses them. The commands are `line.rs`'s, which escapes what goes into one, and `argv`
//! escapes the labels and the title, which are plain text here (line.rs `everything_arrives_whole`).
//!
//! What is not built yet stays in its place, greyed, "· not built yet" in its label (one wording, as the tab menu's "Move to ▸ · not built
//! yet"): never a key that silently does nothing. Where the room is too short for the whole menu they are left out (`argv_for`).
//! Colours here are the running theme's, which for what is drawn on the bar is the bar's own (lib.rs `install_bar_theme`), so the pushed parts and the bar agree.

use crate::line::{PanelArgs, Popup, ShellLine, TmuxLine, Value, drawn};
use crate::panel::{Health, HostPanes};
use daneel_core::config::Config;
use daneel_core::state::AgentState;
use daneel_core::theme;
use daneel_transport::{last_arg, local_tmux, local_tmux_opened};
use std::fmt::Write;
use std::time::Duration;

const DEADLINE: Duration = Duration::from_secs(1);

/// Rows that a window keeps beyond a menu's own, its border: measured on 3.8a, 17 items draw whole in 19 lines and 18 do not.
const ROOM: u32 = 2;

/// The rows a menu may use: the smaller of the window's height and the client's minus its status lines (`off`, `on` or 2 to 13), as bar.nix
/// `room` has it; unknown is no limit.
pub(crate) fn room(window: Option<&str>, client: Option<&str>, status: Option<&str>) -> u32 {
    let num = |s: Option<&str>| s.and_then(|s| s.parse::<u32>().ok());
    let lines = match status {
        Some("off") => 0,
        Some(n) => num(Some(n)).filter(|n| (2..=13).contains(n)).unwrap_or(1),
        None => 0,
    };
    let window = num(window).unwrap_or(u32::MAX);
    num(client).map_or(window, |c| window.min(c.saturating_sub(lines)))
}

/// What was right-clicked (board 28): the counts, a host's chip, the rest of the bar.
pub enum What<'a> {
    Counts,
    Bar,
    /// The bar's menu when the configuration does not load: what works without one.
    BarUnloaded,
    Host(&'a str),
    /// Board 30: a tab's Export as ▸ (its window, `@N`).
    Export(&'a str),
    /// Board 30: a tab's Host ▸, the host chip menu of the machine that tab shows (its window, `@N`).
    TabHost(&'a str),
    /// The tab menu's New session…: board 46's dialog on the tab's machine and, for a tab of this one, its folder (its window, `@N`).
    TabNew(&'a str),
    /// Another machine's session on the bar (remote.rs, a remote pill): its record as `daneel menu remote I` read it back and checked.
    Remote(crate::remote::Record<'a>),
    /// A remote pill's Remote sessions on the bar ▸, from a pill of that machine (a name of the configuration).
    RemoteBar(&'a str),
    /// The tab menu's Role ▸ (its window, `@N`): the roles of the configuration, on or off for the conversation of the pane that tab shows,
    /// as the running service's holders say (`daneel role`), then Private.
    Role(&'a str, &'a [crate::Holder]),
    /// A remote pill's Role ▸: the same for that pane of another machine (`HOST`, `PID-START`, the pane), without Private (a tab's).
    RoleAt(&'a str, &'a str, u32, &'a [crate::Holder]),
}

/// Where a menu opens: under a column of the status line (a right click), or where the tab menu was (its submenu: a key may have opened
/// that one, so there is no pointer to go by). tmux has no submenus: the second display-menu opens near the first.
#[derive(Clone, Copy)]
pub enum At<'a> {
    Column(&'a str),
    Tab(&'a str),
}

/// Opens that menu on `client`, under column `x` of its status line. The panel's and the palette's popup commands are the bar's own
/// (`@daneel_panel_cmd`, `@daneel_palette_cmd`): a bar without them is older than these menus.
pub fn open(
    config: &Config,
    hosts: &[HostPanes],
    what: What,
    client: &str,
    at: At,
    program: &str,
) -> Result<(), String> {
    let older = || "this bar has no Daneel menus: reload the tmux configuration".to_owned();
    // One call, in the clicked client's context: its pane (an item runs there, not in the session used last: audit D4a, measured with
    // two clients) and the two popups as the bar stores them. An option that is not set reads as empty here (show-options -gv would
    // fail the call, and with it every menu: audit D4a).
    let got = local_tmux(
        config,
        &[
            "display-message",
            "-p",
            "-c",
            client,
            concat!(
                "#{window_height}\t#{client_height}\t#{status}\t#{pane_id}\t",
                crate::client_key!(),
                "\t#{DANEEL_HIDDEN}\t#{client_width}\t#{@daneel_panel_cmd}\t#{@daneel_palette_cmd}"
            ),
        ],
        DEADLINE,
    )
    .ok_or_else(|| "that client is gone".to_owned())?;
    let mut f = got.trim_end_matches('\n').splitn(9, '\t');
    let height = room(f.next(), f.next(), f.next());
    let pane = f
        .next()
        .filter(|p| p.starts_with('%'))
        .ok_or_else(|| "that client is gone".to_owned())?;
    let (pid, records) = (f.next().unwrap_or(""), f.next().unwrap_or(""));
    let columns: u32 = f.next().and_then(|w| w.parse().ok()).unwrap_or(80);
    let panel = f
        .next()
        .filter(|p| p.contains(" @ARGS@"))
        .ok_or_else(older)?;
    let r = Reach {
        panel,
        palette: f.next().unwrap_or(""),
        program,
    };
    let own = config.self_name.as_deref();
    let host_menu = |n: &str, from: Option<&'static str>| {
        let at = hosts
            .iter()
            .position(|h| h.name == n)
            .ok_or_else(|| "the service does not know that host".to_owned())?;
        let label = config
            .hosts
            .iter()
            .find(|h| h.name == n)
            .map_or(n, |h| h.label());
        let hidden = crate::own::hidden_in(records, pid).any(|h| h == n);
        Ok::<_, String>(host(
            &hosts[at],
            state_of(&hosts[at], own),
            at + 1,
            label,
            hidden,
            from,
            &r,
        ))
    };
    if let What::TabNew(w) = what {
        let (host, _, _) = crate::own::tab_pane(config, w)?;
        let folder = if own == Some(host.as_str()) {
            local_tmux(
                config,
                &["display-message", "-p", "-t", w, "#{pane_current_path}"],
                DEADLINE,
            )
            // tmux ends its answer with one newline; the others are the name's
            .map(|p| p.strip_suffix('\n').unwrap_or(&p).to_owned())
            .filter(|p| p.starts_with('/'))
        } else {
            None
        };
        // board 48: the whole width under 80 columns, as the other popups (theirs is a format, which an argv is not expanded for)
        let width = ["display-message", "-p", "-c", client, "#{client_width}"];
        let narrow = local_tmux(config, &width, DEADLINE)
            .and_then(|w| w.trim().parse::<u32>().ok())
            .is_some_and(|w| w < 80);
        let argv = new_popup_argv(client, pane, program, &host, folder.as_deref(), narrow);
        let args: Vec<&str> = argv.iter().map(String::as_str).collect();
        return local_tmux_opened(config, &args, Duration::from_millis(200))
            .map_err(|e| format!("tmux did not open the dialog: {e}"));
    }
    // a menu whose items open another menu takes them at the release (bar_menu.rs `on_release`, measured on 3.8a)
    let on_release = matches!(what, What::Remote(_));
    let m = match what {
        What::Counts => counts(hosts, &r),
        What::TabNew(_) => unreachable!("handled above"),
        What::Remote(rec) => {
            let h = hosts
                .iter()
                .find(|h| h.name == rec.host)
                .ok_or_else(|| "the service does not know that host".to_owned())?;
            let conf = config
                .enabled_hosts()
                .find(|c| c.name == rec.host)
                .ok_or_else(|| "that machine is not in the configuration".to_owned())?;
            let target = crate::remote::key(&rec);
            let view = crate::own::views(config).and_then(|v| {
                v.into_iter()
                    .find(|(t, _)| *t == target)
                    .map(|(_, typing)| typing)
            });
            let far = Far {
                record: &rec,
                label: conf.label(),
                streamed: conf.streamed,
                view,
                snooze_minutes: config.snooze_minutes,
                x: match at {
                    At::Column(x) => x,
                    At::Tab(_) => "W",
                },
                columns,
                out: crate::bar_menu::far::counted_out(conf, Some(hosts)),
                close_out: crate::far_close::lines(
                    config,
                    Some(hosts),
                    std::slice::from_ref(&target),
                )
                .1
                .first()
                .map(|o| o.why),
            };
            remote(&far, h, state_of(h, own), &r)
        }
        What::RemoteBar(host) => {
            let label = config
                .hosts
                .iter()
                .find(|h| h.name == host)
                .map_or(host, |h| h.label());
            remote_bar(host, label, config.bar_remote.show, &r)
        }
        What::Bar => bar(hosts, own, &r),
        What::BarUnloaded => bar_unloaded(&r),
        What::Host(n) => host_menu(n, None)?,
        What::TabHost(w) => host_menu(&crate::own::tab_target(config, w)?.0, Some("tab"))?,
        What::Role(w, held) => {
            let (h, server, p) = crate::own::tab_pane(config, w)?;
            let label = config
                .enabled_hosts()
                .find(|c| c.name == h)
                .map_or(h.as_str(), |c| c.label());
            role(config, label, (&h, &server, p), Some(w), held, program)
        }
        What::RoleAt(h, server, p, held) => {
            let label = config
                .enabled_hosts()
                .find(|c| c.name == h)
                .map_or(h, |c| c.label());
            role(config, label, (h, server, p), None, held, program)
        }
        What::Export(w) => {
            let (h, _, _) = crate::own::tab_pane(config, w)?;
            // a view's tab by the name its pill shows, the other machine's (bar.nix shows and viewName; Panel release check F8: its own
            // window is named after the host)
            let shown = local_tmux(
                config,
                &["display-message", "-p", "-t", w, crate::own::SHOWN_NAME],
                DEADLINE,
            )
            .ok_or_else(|| "that window is gone".to_owned())?;
            let dir = crate::export::place_shown(config.open.export_dir.as_deref())
                .ok_or("HOME is not set")?;
            export(&h, shown.trim_end_matches('\n'), w, &dir, &r)
        }
    };
    let (target, x) = match at {
        At::Column(x) => (pane, x),
        // the clicked client's own pane, whose window the tab menu was drawn on: display-menu -t @W shows nothing for a window that is
        // not the current one (measured on 3.7b and 3.8a), and the tab menu may be of any tab
        At::Tab(_) => (pane, "W"),
    };
    let mut argv = m.argv_for(client, x, target, height);
    if on_release && argv.get(1).is_some_and(|a| a == "-O") {
        argv.remove(1);
    }
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    local_tmux_opened(config, &args, Duration::from_millis(200))
        .map_err(|e| format!("tmux did not open the menu: {e}"))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Entry {
    Item {
        /// Text, as the title is: `argv` escapes it.
        label: String,
        /// "" for ⏎ only (the first item, what a click does).
        key: &'static str,
        run: TmuxLine,
        grey: bool,
        /// Greyed for "not built yet": left out where the room (`room`) is too short for the whole menu.
        unbuilt: bool,
    },
    Line,
    /// Says something and cannot be chosen (a question's names and facts): in `ink`, a sign in its own colour before it; `ink` none: dim, as
    /// what cannot be done.
    Said {
        mark: Option<(char, u32)>,
        /// As `Item`'s label: `argv` escapes it.
        text: String,
        ink: Option<u32>,
    },
}

/// display-menu's -y for a submenu of the tab menu: its bottom at the top of the menu it comes from, or the menu at the top of the window
/// where there is less room above. Not over the parent's item: a double click's second press is in the submenu otherwise, where -O takes the
/// row a move between the two clicks highlighted (3.8a menu.c; tests/tab_menu.rs). Without -O it is worse: the second release chooses with no
/// move at all.
pub const ABOVE_PARENT: &str = "#{e|-|:#{popup_last_y},#{popup_height}}";

#[derive(Debug)]
pub struct Menu {
    pub title: String,
    pub entries: Vec<Entry>,
}

/// How the items reach the rest. `panel` is the bar's popup command for the panel, with ` @ARGS@` where the panel's arguments go
/// (`@daneel_panel_cmd`). `palette` is the palette's (`@daneel_palette_cmd`). `program` is this daneel.
pub struct Reach<'a> {
    pub panel: &'a str,
    pub palette: &'a str,
    pub program: &'a str,
}

/// Board 27's columns. recon and stale are one here (the same items); asleep has no model yet (no wake address), so no Wake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostState {
    Here,
    Online,
    Reconnecting,
    /// A person must fix it (⚠).
    Auth,
    Off,
    /// Its machine is off the network (tailscale.program).
    Asleep,
}

/// `asleep or off since HH:MM`, by this machine's clock.
pub fn asleep_since(unix: i64) -> String {
    let at = crate::clock::hm(unix.max(0) as u64, crate::clock::utc_offset_cached());
    daneel_i18n::client::ASLEEP_SINCE.fill(&[&at]).to_string()
}

pub fn state_of(h: &HostPanes, own: Option<&str>) -> HostState {
    if own == Some(h.name.as_str()) {
        return HostState::Here;
    }
    match &h.health {
        Health::Ok => HostState::Online,
        Health::Stuck(_) => HostState::Auth,
        Health::Unknown => HostState::Reconnecting,
        Health::Failed(_) if h.asleep_since.is_some() => HostState::Asleep,
        // as its chip says it (status.rs): off once what it said is older than stale.after; one that never answered is ◐ "no answer", not
        // off (hand check D4, round 3: the title said off under a ◐ chip)
        Health::Failed(_) if h.age.is_none_or(|a| a < h.stale.after) => HostState::Reconnecting,
        Health::Failed(_) => HostState::Off,
    }
}

/// Board 27's "Rename (alias)…": tmux's prompt with what is shown now in it; `daneel alias HOST` takes what was typed from DANEEL_ALIAS_IN_PID
/// (one variable a client: two prompts at once took each other's text, audit D4e) with DANEEL_PROMPTED. `client`: the client's name and pid,
/// None in a menu, where tmux knows it; `host`: @N or a name.
pub(crate) fn alias_prompt(
    program: &str,
    client: Option<(&str, &str)>,
    label: &str,
    name: &str,
    host: &str,
) -> TmuxLine {
    let (who, pid) = match client {
        Some((name, pid)) => (Value::Text(name), Value::Text(pid)),
        None => (
            Value::Format("#{client_name}"),
            Value::Format("#{client_pid}"),
        ),
    };
    TmuxLine::prompt(
        client.map(|c| c.0),
        (
            label,
            &daneel_i18n::menus::ALIAS_PROMPT.fill(&[&name]).to_string(),
        ),
        ("DANEEL_ALIAS_IN_", pid),
        &[("DANEEL_CLIENT", who), ("DANEEL_PROMPTED", pid)],
        &ShellLine::new([program, "alias", host]),
    )
}

impl Reach<'_> {
    /// The panel's popup with these arguments (in both of its sizes: the bar has one popup for a narrow client and one for the rest).
    fn panel(&self, args: PanelArgs) -> TmuxLine {
        TmuxLine::of_the_bar(self.panel, args)
    }

    /// This daneel in the background, named the client (run-shell has none). Each of these commands tells the client by a toast, failures too,
    /// once its configuration is read (main.rs `told`); one that does not load is said by `load` there, through the server that ran the item.
    fn run(&self, args: &[&str]) -> TmuxLine {
        TmuxLine::background(
            &[("DANEEL_CLIENT", Value::Format("#{client_name}"))],
            &ShellLine::new([self.program].iter().chain(args).copied()),
        )
    }

    /// `run` with an empty `$TMUX_PANE`: what only a person may ask (the far Close of another machine's session), placed by the service
    /// as the menu's job, not as the client's active pane (Private's way).
    fn run_person(&self, args: &[&str]) -> TmuxLine {
        TmuxLine::background(
            &[
                ("DANEEL_CLIENT", Value::Format("#{client_name}")),
                ("TMUX_PANE", Value::Text("")),
            ],
            &ShellLine::new([self.program].iter().chain(args).copied()),
        )
    }
}

fn item(label: impl Into<String>, key: &'static str, run: TmuxLine) -> Entry {
    Entry::Item {
        label: label.into(),
        key,
        run,
        grey: false,
        unbuilt: false,
    }
}

/// Greyed: its label says why.
fn grey(label: impl Into<String>, key: &'static str) -> Entry {
    Entry::Item {
        label: label.into(),
        key,
        run: TmuxLine::default(),
        grey: true,
        unbuilt: false,
    }
}

/// Greyed because the feature is not built: the one kind that a short screen drops (`Menu::argv_for`).
fn grey_unbuilt(label: &str, key: &'static str) -> Entry {
    Entry::Item {
        label: format!("{label} · {}", daneel_i18n::rowmenu::NOT_BUILT.get()),
        key,
        run: TmuxLine::default(),
        grey: true,
        unbuilt: true,
    }
}

/// Board 28, the counts menu: what the chip counts, done in bulk.
pub fn counts(hosts: &[HostPanes], r: &Reach) -> Menu {
    let (mut asks, mut snoozed, mut error, mut done) = (0u64, 0u64, 0u64, 0u64);
    // what the chip counts: a host's panes while what is known of them holds
    for h in hosts.iter().filter(|h| h.counts()) {
        for p in &h.panes {
            match p.state {
                Some(AgentState::Blocked(_)) if p.snoozed > 0 => snoozed += 1,
                Some(AgentState::Blocked(_)) => asks += 1,
                Some(AgentState::Error) => error += 1,
                Some(AgentState::Done) => done += 1,
                _ => {}
            }
        }
    }
    let unread = crate::panel::unread_in(hosts, daneel_i18n::now());
    let title = if asks + error + done > 0 {
        use daneel_i18n::menus as m;
        format!(
            "{} · {} · {} · {}",
            m::COUNTS_HEAD.get(),
            m::COUNTS_ASKS.fill(asks, &[&asks]),
            m::COUNTS_ERRORS.fill(error, &[&error]),
            m::COUNTS_DONE.fill(done, &[&done])
        )
    } else {
        unread
            .as_deref()
            .unwrap_or(daneel_i18n::palette::NOTHING_NEEDS_YOU.get())
            .to_owned()
    };
    // greyed: why there is nothing to do it to
    let none = |what: &str, why: &str| format!("{what} · {}", unread.as_deref().unwrap_or(why));
    let mut entries = vec![
        item(
            daneel_i18n::menus::PANEL.get(),
            "",
            r.panel(PanelArgs::None),
        ),
        item(
            daneel_i18n::menus::ONLY_ASKS.get(),
            "!",
            r.panel(PanelArgs::Asks),
        ),
        Entry::Line,
    ];
    entries.push(if asks + error + done > 0 {
        item(
            daneel_i18n::palette::NEXT_THAT_NEEDS_YOU.get(),
            "a",
            r.run(&["next"]),
        )
    } else {
        grey(
            none(
                daneel_i18n::palette::NEXT_THAT_NEEDS_YOU.get(),
                daneel_i18n::menus::NOTHING_WAITS.get(),
            ),
            "a",
        )
    });
    entries.push(item(
        daneel_i18n::menus::BACK_ITEM.get(),
        "b",
        r.run(&["back"]),
    ));
    entries.push(Entry::Line);
    // every machine's: another's over the person's own ssh (item 5, `seen --all`)
    entries.push(if done > 0 {
        item(
            daneel_i18n::menus::MARK_ALL_DONE_SEEN_COUNT
                .fill(&[&done])
                .to_string(),
            "x",
            r.run(&["seen", "--all"]),
        )
    } else {
        grey(
            none(
                daneel_i18n::menus::MARK_ALL_DONE_SEEN.get(),
                daneel_i18n::menus::NONE_IS_DONE.get(),
            ),
            "x",
        )
    });
    entries.push(match (asks, snoozed) {
        (0, 0) => grey(
            none(
                daneel_i18n::menus::SNOOZE_ALL_ASKS.get(),
                daneel_i18n::menus::NONE_ASKS.get(),
            ),
            "z",
        ),
        (0, s) => item(
            daneel_i18n::menus::UNSNOOZE_ALL_COUNT
                .fill(&[&s])
                .to_string(),
            "z",
            r.run(&["unsnooze", "--all"]),
        ),
        (a, _) => item(
            daneel_i18n::menus::SNOOZE_ALL_ASKS_COUNT
                .fill(&[&a])
                .to_string(),
            "z",
            r.run(&["snooze", "--all"]),
        ),
    });
    entries.push(Entry::Line);
    // decided 2026-12-22: the missed list, never greyed (an empty one says "nothing missed"); its count as the panel's N has it (audit)
    let missed: usize = hosts.iter().map(|h| h.missed.len()).sum();
    let notifications = if missed > 0 {
        daneel_i18n::menus::NOTIFICATIONS_COUNT
            .fill(&[&missed])
            .to_string()
    } else {
        daneel_i18n::menus::NOTIFICATIONS.get().to_owned()
    };
    entries.push(item(notifications, "N", r.panel(PanelArgs::Missed)));
    Menu { title, entries }
}

/// Board 44's "What to do…" for the host at `at` on the bar, named the client (for `y`); `from`: `panel` (the panel's host menu) or `tab` (the
/// tab menu's Host ▸) opens it, and its title says so; none: the chip menu.
pub(crate) fn fix_popup(program: &str, at: usize, from: Option<&str>) -> Popup {
    let at = format!("@{at}");
    let line = match from {
        Some(from) => ShellLine::new([program, "fix", "--popup", "--from", from, &at]),
        None => ShellLine::new([program, "fix", "--popup", &at]),
    };
    asks(daneel_i18n::menus::WHAT_TO_DO_TITLE.get(), 80, 60, line)
}

/// Peek's popup (board 45, B): 80 % × 80 %, the header in its border with the keys (no size note); `daneel peek` closes it with its key, and
/// an error stays to be read (-E -E). `title` plain text: `peek HOST N name`.
/// `here`: a pane of this machine, whose v goes to the pane itself (there is no View only of it): its title offers ⏎ only (second Panel
/// release check N1). `columns`: the client's. The title fits the popup's top border with its keys whole: `live, read-only` goes first, then
/// the name is cut with `…` (N3: tmux cut it at the right, `esc` first, under about 72 columns).
pub(crate) fn peek_popup(
    program: &str,
    host: &str,
    server: &str,
    pane: i64,
    title: &str,
    here: bool,
    columns: u32,
) -> Popup {
    let pane = pane.to_string();
    let keys = if here {
        daneel_i18n::menus::PEEK_KEYS_OPEN.get()
    } else {
        daneel_i18n::menus::PEEK_KEYS_VIEW.get()
    };
    let live = daneel_i18n::menus::PEEK_LIVE.get();
    // Popup's width rule; tmux 3.8a draws a title from x=2 in nx-4 cells (screen-write.c:938-939, read), and line.rs wraps it in a blank
    // each side
    let wide = if columns < 80 {
        columns
    } else {
        columns * 80 / 100
    } as usize;
    let room = wide.saturating_sub(6 + daneel_term::columns(keys));
    let mut said = String::with_capacity(title.len() + live.len() + keys.len() + 3);
    if daneel_term::columns(title) + daneel_term::columns(live) <= room {
        said.push_str(title);
        said.push_str(live);
    } else {
        let (n, cut) = daneel_term::fits(title, room);
        said.push_str(&title[..n]);
        if cut {
            said.push('…');
        }
    }
    said.push_str(keys);
    Popup {
        closes: true,
        wide: 80,
        height: 80,
        title: Some(std::borrow::Cow::Owned(said)),
        named: true,
        line: ShellLine::new([program, "peek", host, server, &pane]),
    }
}

/// Send a file's popup: 80 % × 60 %, `title` plain text (`send a file to HOST N name`), cut with `…` to the popup's top border (tmux draws a
/// title from x=2 in nx-4 cells, as Peek's); its own keys are drawn inside. `daneel send-file --popup` closes it when it ends well, and an
/// error stays to be read (-E -E).
pub(crate) fn send_popup(
    program: &str,
    host: &str,
    server: &str,
    pane: i64,
    title: &str,
    columns: u32,
) -> Popup {
    let pane = pane.to_string();
    let wide = if columns < 80 {
        columns
    } else {
        columns * 80 / 100
    } as usize;
    let room = wide.saturating_sub(6);
    let (n, cut) = daneel_term::fits(title, room);
    let mut said = String::with_capacity(title.len() + 3);
    said.push_str(&title[..n]);
    if cut {
        said.push('…');
    }
    Popup {
        closes: true,
        wide: 80,
        height: 60,
        title: Some(std::borrow::Cow::Owned(said)),
        named: true,
        line: ShellLine::new([program, "send-file", "--popup", host, server, &pane]),
    }
}

/// Boards 37-40's settings popup (80% × 84%, board 37), at a section or the first.
pub(crate) fn settings_popup(program: &str, section: &str) -> Popup {
    let at = (!section.is_empty()).then_some(section);
    let line = ShellLine::new([program, "settings"].into_iter().chain(at));
    asks(daneel_i18n::help::SETTINGS_KEY.get(), 80, 84, line)
}

/// Boards 42 and 43's setup, at its hosts.
pub(crate) fn setup_popup(program: &str) -> Popup {
    asks(
        daneel_i18n::menus::SETUP_TITLE.get(),
        90,
        90,
        ShellLine::new([program, "setup", "hosts"]),
    )
}

/// Board 46's dialog, for the host at `at` on the bar or the first that can take one; named the client, for its toast.
pub(crate) fn new_popup(program: &str, at: Option<usize>) -> Popup {
    let at = at.map(|at| format!("@{at}"));
    let on = at.as_deref().map(|at| ["--on", at]);
    let line = ShellLine::new(
        [program, "new", "--popup"]
            .into_iter()
            .chain(on.into_iter().flatten()),
    );
    asks(daneel_i18n::menus::NEW_SESSION_TITLE.get(), 90, 80, line)
}

/// The same for a tab's machine and folder, as an argv: a folder's name is anything.
fn new_popup_argv(
    client: &str,
    pane: &str,
    program: &str,
    host: &str,
    folder: Option<&str>,
    narrow: bool,
) -> Vec<String> {
    let args = [program, "new", "--popup", "--on", host];
    asks(
        daneel_i18n::menus::NEW_SESSION_TITLE.get(),
        90,
        80,
        ShellLine::new(args.into_iter().chain(folder)),
    )
    .argv(client, Some(pane), if narrow { 100 } else { 90 })
}

/// A popup of a program that asks something and acts: it closes with it, and knows its client.
fn asks(title: &'static str, wide: u8, height: u32, line: ShellLine) -> Popup {
    Popup {
        closes: true,
        wide,
        height,
        title: Some(std::borrow::Cow::Borrowed(title)),
        named: true,
        line,
    }
}

/// Doctor in a popup, which stays when doctor ends.
pub(crate) fn doctor_popup(program: &str) -> Popup {
    Popup {
        closes: false,
        named: false,
        ..asks(
            daneel_i18n::help::DOCTOR_HELP.get(),
            90,
            80,
            ShellLine::new([program, "doctor"]),
        )
    }
}

/// What each Role ▸ item opens it by: a digit, the first nine roles of the configuration.
const ROLE_KEYS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];

/// The tab menu's Role ▸ (`window`: the tab, `@N`) and a remote pill's (none: that pane of another machine): each role of the configuration
/// (the first nine) for the conversation of that pane, `✓` where it holds it (and `not confirmed` while a role of one holder is not yet sure to
/// be its only one), and what choosing it does: `daneel role @W NAME on|off`, or `daneel role HOST SERVER PANE NAME on|off`; then, for a tab,
/// Private, as the tab menu has it. Run with an empty `$TMUX_PANE`: a run-shell has no pane of its own, and the service takes a change only
/// from a person (a shell's pane, or none). A name is only a word of that argv, never a format.
pub fn role(
    config: &Config,
    label: &str,
    (host, server, pane): (&str, &str, u32),
    window: Option<&str>,
    held: &[crate::Holder],
    program: &str,
) -> Menu {
    let run = |args: &[&str]| {
        TmuxLine::background(
            &[
                ("DANEEL_CLIENT", Value::Format("#{client_name}")),
                ("TMUX_PANE", Value::Text("")),
            ],
            &ShellLine::new([program].iter().chain(args).copied()),
        )
    };
    let pane_word = pane.to_string();
    let mut entries = Vec::with_capacity(config.roles.len() + 2);
    for (d, key) in config.roles.iter().zip(ROLE_KEYS) {
        let holder = held.iter().find(|h| {
            h.role == d.name
                && h.at
                    .as_ref()
                    .is_some_and(|(hh, s, p)| hh == host && s == server && *p == pane)
        });
        let sure = match holder {
            Some(h) if !h.confirmed => {
                format!(" · {}", daneel_i18n::menus::ROLE_NOT_CONFIRMED.get())
            }
            _ => String::new(),
        };
        let mark = if holder.is_some() { "✓" } else { " " };
        let how = if holder.is_some() { "off" } else { "on" };
        let line = match window {
            Some(w) => run(&["role", w, &d.name, how]),
            None => run(&["role", host, server, &pane_word, &d.name, how]),
        };
        entries.push(item(
            format!("{mark} {} ({}){sure}", d.name, d.mark),
            key,
            line,
        ));
    }
    if config.roles.is_empty() {
        entries.push(grey(daneel_i18n::menus::ROLE_MENU_NONE.get(), ""));
    }
    if let Some(w) = window {
        entries.push(Entry::Line);
        entries.push(item(
            "Private: not for the reviewer",
            "P",
            run(&["private", w, "on"]),
        ));
    }
    Menu {
        title: daneel_i18n::menus::ROLE_MENU_TITLE
            .fill(&[&label])
            .to_string(),
        entries,
    }
}

/// Board 30: a tab's Export as ▸. The digits save that format into `export.dir` (`daneel export @N`, which tells the client where it went);
/// what is not built yet is greyed with why. y copies the Markdown transcript to the client's clipboard (`--copy`). `window` is shown only (its name is the program's), `id` is `@N`.
pub fn export(host: &str, window: &str, id: &str, dir: &str, r: &Reach) -> Menu {
    Menu {
        // not cut: a title wider than its client is clipped at its edge and the menu drawn (measured on 3.8a at 45 columns, re-audit of
        // F8); #{client_width} in -T expanded to nothing there, and a cut by it left no title at all
        title: daneel_i18n::menus::EXPORT_MENU_TITLE
            .fill(&[&host, &window])
            .to_string(),
        entries: vec![
            item(
                daneel_i18n::rowmenu::PLAIN_TEXT.get(),
                "1",
                r.run(&["export", id, "--format", "txt"]),
            ),
            item(
                daneel_i18n::rowmenu::MARKDOWN_TRANSCRIPT.get(),
                "2",
                r.run(&["export", id, "--format", "md"]),
            ),
            item(
                daneel_i18n::rowmenu::REBUILT_SCREEN.get(),
                "3",
                r.run(&["export", id, "--format", "ansi"]),
            ),
            Entry::Line,
            grey_unbuilt(daneel_i18n::rowmenu::VIEW_IN_TAB.get(), "v"),
            item(
                daneel_i18n::rowmenu::COPY_MARKDOWN.get(),
                "y",
                r.run(&["export", id, "--format", "md", "--copy"]),
            ),
            Entry::Line,
            grey(
                format!("{}{}", daneel_i18n::rowmenu::SAVED_TO.get(), dir),
                "",
            ),
        ],
    }
}

/// Board 27: a host chip's menu, its items by the host's state (shown, greyed with why, or hidden). `at`: its place on the bar, 1 first:
/// commands name the host by it (`@N`), so that no name, whatever it is made of, goes into one.
/// `label`: what is shown for it (hosts.<n>.alias, or its name).
/// `from`: what opens it, when not the chip (fix_popup).
pub fn host(
    h: &HostPanes,
    s: HostState,
    at: usize,
    label: &str,
    hidden: bool,
    from: Option<&str>,
    r: &Reach,
) -> Menu {
    let n = label;
    let asleep = match (s, h.asleep_since) {
        (HostState::Asleep, Some(t)) => asleep_since(t),
        _ => String::new(),
    };
    let said = match s {
        HostState::Asleep => asleep.as_str(),
        HostState::Here => daneel_i18n::rowmenu::HERE.get(),
        HostState::Online => daneel_i18n::rowmenu::ONLINE.get(),
        HostState::Reconnecting => daneel_i18n::rowmenu::RECONNECTING.get(),
        HostState::Auth => daneel_i18n::rowmenu::PERSON_MUST_FIX.get(),
        HostState::Off => daneel_i18n::rowmenu::OFF.get(),
    };
    let title = daneel_i18n::menus::HOST_TITLE
        .fill(&[&n, &said])
        .to_string();
    let mut entries = vec![item(
        daneel_i18n::rowmenu::PANEL_FOR.fill(&[&n]).to_string(),
        "",
        r.panel(PanelArgs::Host(at)),
    )];
    // board 44: only where a person must act; board 27 gives it no key
    if s == HostState::Auth {
        entries.push(item(
            daneel_i18n::rowmenu::WHAT_TO_DO.get(),
            "",
            TmuxLine::popup(&fix_popup(r.program, at, from)),
        ));
    }
    // board 27: online and here; elsewhere greyed with why (the title)
    if matches!(s, HostState::Here | HostState::Online) {
        entries.push(item(
            daneel_i18n::rowmenu::NEW_SESSION_ON.fill(&[&n]).to_string(),
            "n",
            TmuxLine::popup(&new_popup(r.program, Some(at))),
        ));
    } else {
        entries.push(grey(
            daneel_i18n::rowmenu::NEW_SESSION_ON.fill(&[&n]).to_string(),
            "n",
        ));
    }
    // board 27's two lines: after what opens, and after what mends
    entries.push(Entry::Line);
    if matches!(
        s,
        HostState::Reconnecting | HostState::Auth | HostState::Off | HostState::Asleep
    ) {
        entries.push(item(
            daneel_i18n::rowmenu::RETRY_NOW.get(),
            "C",
            r.run(&["connect", &format!("@{at}")]),
        ));
    }
    entries.push(item(
        daneel_i18n::rowmenu::DOCTOR.get(),
        "D",
        TmuxLine::popup(&doctor_popup(r.program)),
    ));
    entries.push(Entry::Line);
    entries.push(item(
        daneel_i18n::rowmenu::RENAME_ALIAS.get(),
        "r",
        alias_prompt(r.program, None, label, &h.name, &format!("@{at}")),
    ));
    // board 27: for this client only (own::hide); "here" has no H
    if s != HostState::Here {
        entries.push(if hidden {
            item(
                daneel_i18n::rowmenu::SHOW_IN_BAR.get(),
                "H",
                r.run(&["show", &format!("@{at}")]),
            )
        } else {
            item(
                daneel_i18n::rowmenu::HIDE_FROM_BAR.get(),
                "H",
                r.run(&["hide", &format!("@{at}")]),
            )
        });
    }
    // the hosts section; the host's own row comes with D6d's table
    entries.push(item(
        daneel_i18n::rowmenu::SETTINGS_FOR.fill(&[&n]).to_string(),
        ",",
        TmuxLine::popup(&settings_popup(r.program, "hosts")),
    ));
    Menu { title, entries }
}

/// Board 28: the bar's own menu, the only mouse path to New session and Settings. Its first item is what a click on the counts does.
pub fn bar(hosts: &[HostPanes], own: Option<&str>, r: &Reach) -> Menu {
    let online = hosts
        .iter()
        .filter(|h| matches!(state_of(h, own), HostState::Here | HostState::Online))
        .count();
    let here = own.map_or(String::new(), |o| format!(" · {}", o));
    let n = hosts.len() as u64;
    let title = daneel_i18n::menus::BAR_TITLE
        .fill(n, &[&here, &n, &online])
        .to_string();
    let mut entries = vec![
        item(
            daneel_i18n::palette::DANEEL_PANEL_ACTION.get(),
            "",
            r.panel(PanelArgs::None),
        ),
        item(
            daneel_i18n::menus::COMMAND_PALETTE_ITEM.get(),
            ":",
            TmuxLine::of_the_bar(r.palette, PanelArgs::None),
        ),
        item(
            daneel_i18n::palette::NEW_SESSION.get(),
            "n",
            TmuxLine::popup(&new_popup(r.program, None)),
        ),
        Entry::Line,
        item(
            daneel_i18n::menus::KEYS_AND_HELP.get(),
            "?",
            r.panel(PanelArgs::Keys),
        ),
        item(
            daneel_i18n::palette::SETTINGS.get(),
            ",",
            TmuxLine::popup(&settings_popup(r.program, "")),
        ),
    ];
    // boards 42 B and 43 B have it on the bar itself, which is for states (release check of f893cde): the setup, at its hosts
    if !hosts.is_empty() && hosts.iter().all(|h| own == Some(h.name.as_str())) {
        entries.insert(
            3,
            item(
                daneel_i18n::menus::ADD_A_HOST.get(),
                "+",
                TmuxLine::popup(&setup_popup(r.program)),
            ),
        );
    }
    Menu { title, entries }
}

/// A remote pill's session, for its menu: the record read back, the machine as shown, whether its agent comes along with every call
/// (`hosts.<n>.deliver = "streamed"`: no view, no Peek), the view of it open here (`Some(typing)`, own::views), snooze.minutes, the pointer's
/// column (for the submenus) and the client's width (Peek's title).
pub struct Far<'a> {
    pub record: &'a crate::remote::Record<'a>,
    pub label: &'a str,
    pub streamed: bool,
    pub view: Option<bool>,
    pub snooze_minutes: i64,
    pub x: &'a str,
    pub columns: u32,
    /// Why it cannot be grouped from here (bar_menu/far.rs `counted_out`).
    pub out: Option<&'static str>,
    /// Why it cannot be closed from here (far_close.rs: streamed, quiet, a service or agent of before).
    pub close_out: Option<&'static str>,
}

/// Why a view or a Peek of a session of `h` cannot be had now, as the panel's row menu says it (daneel-tui rowmenu.rs `why`).
fn why_not_shown(f: &Far, h: &HostPanes, s: HostState) -> Option<String> {
    use daneel_i18n::rowmenu as t;
    if f.streamed {
        return Some(t::AGENT_SENT_SHOW.get().to_owned());
    }
    match s {
        HostState::Here => Some(t::THIS_DOES_NOT_ANSWER.get().to_owned()),
        HostState::Online => h.server.is_none().then(|| t::NO_SERVER.get().to_owned()),
        HostState::Off => Some(t::IS_OFF.fill(&[&f.label]).to_string()),
        HostState::Asleep => Some(t::IS_ASLEEP.fill(&[&f.label]).to_string()),
        HostState::Reconnecting => Some(t::IS_RECONNECTING.fill(&[&f.label]).to_string()),
        HostState::Auth => Some(t::MUST_FIX.fill(&[&f.label]).to_string()),
    }
}

/// The remote pill's menu (plans' remote pills, §3): its machine first in the title, `host-b · main:3 db`. Open (Go to its view where one is open
/// here), View only and Peek as the panel's row has them for another machine's pane, Snooze or Unsnooze where it asks (this machine's service
/// keeps the list), its machine's chip menu, Hide from this bar (board 27, own::hide) and the machines setting. Every item names the session
/// by ids (`bar open I`, which reads the record back; HOST SERVER PANE, checked by the parser), never by its name.
pub fn remote(f: &Far, h: &HostPanes, s: HostState, r: &Reach) -> Menu {
    use daneel_i18n::{menus as m, rowmenu as t};
    let rec = f.record;
    let row = h
        .panes
        .iter()
        .find(|p| p.pane_id == i64::from(rec.pane))
        .filter(|_| {
            h.server
                .as_ref()
                .is_none_or(|sv| format!("{}-{}", sv.pid, sv.start_time) == rec.server)
        });
    let named = row.map(|p| format!("{}:{} {}", p.session, p.window, p.window_name));
    let title = match &named {
        Some(n) => m::REMOTE_TITLE.fill(&[&f.label, n]).to_string(),
        None => f.label.to_owned(),
    };
    let id = rec.id.to_string();
    let pane = rec.pane.to_string();
    let why = why_not_shown(f, h, s);
    let dim = |label: &str, why: &str| format!("{label} · {why}");
    let mut entries = Vec::with_capacity(10);
    let open = if f.view.is_some() {
        m::REMOTE_GO_TO_VIEW.get()
    } else {
        m::REMOTE_OPEN.get()
    };
    // a view that is open is gone to whatever its machine says now
    entries.push(match (&why, f.view) {
        (Some(w), None) => grey(dim(open, w), ""),
        _ => item(open, "", r.run(&["bar", "open", &id])),
    });
    entries.push(match (&why, f.view) {
        (_, Some(true)) => grey(dim(t::VIEW_ONLY.get(), t::TYPING_VIEW_OPEN.get()), "v"),
        (Some(w), None) => grey(dim(t::VIEW_ONLY.get(), w), "v"),
        _ => item(
            t::VIEW_ONLY.get(),
            "v",
            r.run(&["--read-only", "bar", "open", &id]),
        ),
    });
    entries.push(match &why {
        Some(w) => grey(dim(t::PEEK.get(), w), "Space"),
        None => {
            let shown = named.as_deref().unwrap_or_default();
            let title = format!("{}{shown}", m::PEEK_TITLE.fill(&[&f.label]));
            let popup = peek_popup(
                r.program,
                rec.host,
                rec.server,
                i64::from(rec.pane),
                &title,
                false,
                f.columns,
            );
            item(t::PEEK.get(), "Space", TmuxLine::popup(&popup))
        }
    });
    let asks = row.is_some_and(|p| matches!(p.state, Some(AgentState::Blocked(_))));
    let snoozed = row.is_some_and(|p| p.snoozed > 0);
    let snooze = t::SNOOZE.fill(&[&f.snooze_minutes]).to_string();
    entries.push(if snoozed {
        item(
            t::UNSNOOZE.get(),
            "z",
            r.run(&["unsnooze", rec.host, rec.server, &pane]),
        )
    } else if asks {
        item(snooze, "z", r.run(&["snooze", rec.host, rec.server, &pane]))
    } else {
        grey(dim(&snooze, t::DOES_NOT_ASK.get()), "z")
    });
    // plans' B4: grouped there through far_group, seen through its agent's `seen`, both over the person's own login (bar_menu/far.rs); what
    // ends, moves or reads its processes whole is that machine's own bar's
    let key = crate::remote::key(rec);
    let why_out = |id| {
        crate::bar_menu::far::why_text(
            f.label,
            &crate::bar_menu::far::Why::Was(crate::far_group::Outcome::Refused(id)),
        )
    };
    entries.push(match f.out {
        Some(id) => grey(dim(m::PUT_IN_GROUP.get(), &why_out(id)), "p"),
        None => item(
            m::PUT_IN_GROUP.get(),
            "p",
            r.run(&["bar-menu", "add-menu", "=", f.x, &key]),
        ),
    });
    if f.out.is_none() && row.is_some_and(|p| p.group.is_some()) {
        entries.push(item(
            m::TAKE_OUT.get(),
            "o",
            r.run(&["bar-menu", "out", &key]),
        ));
    }
    if row.is_some_and(|p| p.state == Some(AgentState::Done)) {
        entries.push(if f.streamed {
            grey(
                dim(t::MARK_SEEN.get(), &why_out(crate::far_group::STREAMED)),
                "x",
            )
        } else {
            item(t::MARK_SEEN.get(), "x", r.run(&["bar-menu", "seen", &key]))
        });
    }
    entries.push(item(
        "Role ▸",
        "l",
        r.run(&["menu", "role-at", rec.host, rec.server, &pane, f.x]),
    ));
    let there = m::ONLY_THERE.fill(&[&f.label]).to_string();
    entries.push(grey(m::FAR_SEND_UNBUILT.get(), "m"));
    // its history over the person's own login (the agent's `history`), as the panel's row of another machine exports it
    entries.push(if f.streamed {
        grey(dim(t::EXPORT_AS.get(), &there), "e")
    } else {
        item(
            t::EXPORT_AS.get(),
            "e",
            r.run(&["bar-menu", "export-far", f.x, &key]),
        )
    });
    entries.push(grey(dim(m::RESTART_TABS.get(), &there), "R"));
    // the one question, its machine first, closed there over the person's own login (bar_menu/close.rs, far_close.rs)
    entries.push(match f.close_out {
        Some(id) => grey(
            dim(m::CLOSE_TABS.get(), crate::far_close::out_words(id)),
            "X",
        ),
        None => item(
            m::CLOSE_TABS.get(),
            "X",
            r.run_person(&["bar-menu", "ask-far", "close", "=", f.x, &key]),
        ),
    });
    entries.push(Entry::Line);
    entries.push(item(
        t::HOST.fill(&[&f.label]).to_string(),
        "@",
        r.run(&["menu", "host", rec.host, f.x]),
    ));
    entries.push(item(
        m::REMOTE_HIDE.fill(&[&f.label]).to_string(),
        "H",
        r.run(&["hide", rec.host]),
    ));
    entries.push(item(
        m::REMOTE_ON_BAR.get(),
        "b",
        r.run(&["menu", "remote-bar", rec.host, f.x]),
    ));
    Menu { title, entries }
}

/// Remote sessions on the bar ▸ from a pill of `host`: bar.remote.show and bar.remote.hosts, written as `daneel alias` writes (`daneel bar
/// remote`). `show`: what the configuration says now; the item of that is dim.
pub fn remote_bar(host: &str, label: &str, show: &str, r: &Reach) -> Menu {
    use daneel_i18n::menus as m;
    let one = |text: String, key: &'static str, now: bool, words: &[&str]| {
        if now {
            grey(format!("{text} · {}", m::REMOTE_NOW.get()), key)
        } else {
            item(text, key, r.run(words))
        }
    };
    Menu {
        title: m::REMOTE_ON_BAR_TITLE.get().to_owned(),
        entries: vec![
            one(
                m::REMOTE_ALL.get().to_owned(),
                "a",
                show == "all",
                &["bar", "remote", "all"],
            ),
            one(
                m::REMOTE_WITHOUT.fill(&[&label]).to_string(),
                "w",
                false,
                &["bar", "remote", "without", host],
            ),
            one(
                m::REMOTE_NONE.get().to_owned(),
                "n",
                show == "off",
                &["bar", "remote", "off"],
            ),
        ],
    }
}

/// F5 a: the bar's menu with no configuration to read: Settings (it shows the broken one and reads it again), the rest greyed.
pub fn bar_unloaded(r: &Reach) -> Menu {
    let why = daneel_i18n::menus::CONFIG_DOES_NOT_LOAD.get();
    Menu {
        title: daneel_i18n::menus::CONFIG_DOES_NOT_LOAD_TITLE
            .get()
            .to_owned(),
        entries: vec![
            item(
                daneel_i18n::palette::SETTINGS.get(),
                "",
                TmuxLine::popup(&settings_popup(r.program, "")),
            ),
            Entry::Line,
            grey(
                format!("{}{}", daneel_i18n::palette::DANEEL_PANEL_ACTION.get(), why),
                "g",
            ),
            grey(
                format!("{}{}", daneel_i18n::menus::COMMAND_PALETTE_ITEM.get(), why),
                ":",
            ),
            grey(
                format!("{}{}", daneel_i18n::palette::NEW_SESSION.get(), why),
                "n",
            ),
            grey(
                format!("{}{}", daneel_i18n::menus::KEYS_AND_HELP.get(), why),
                "?",
            ),
        ],
    }
}

impl Menu {
    /// display-menu's arguments, in the bar's menu style (bar.nix menuStyle, from the same tokens), under the pointer's column on the
    /// status line.
    /// `x`: a column, or `W` at the tab of `target` (a window); `target`: where the items run.
    pub fn argv(&self, client: &str, x: &str, target: &str) -> Vec<String> {
        self.argv_for(client, x, target, u32::MAX)
    }

    /// The same for `height` rows of room: below what the whole menu needs (`ROOM`), the items greyed for "not built yet" and the
    /// rule beside them are left out, and every other item stays. One row too tall tmux draws a menu cut, without its bottom border, and far too tall not at all (measured on 3.8a).
    pub fn argv_for(&self, client: &str, x: &str, target: &str, height: u32) -> Vec<String> {
        let short = self
            .entries
            .iter()
            .any(|e| matches!(e, Entry::Item { unbuilt: true, .. }))
            && u32::try_from(self.entries.len())
                .map_or(true, |rows| height < rows.saturating_add(ROOM));
        let c = |v: u32| format!("#{v:06x}");
        let mut a: Vec<String> = [
            "display-menu",
            // tmux gives the mouse only to a menu that a mouse binding opened (tmux(1)); this one run-shell opens: without -M a left click on
            // an item closed it and ran nothing (hand check D4, round 2). And -O: a mouse menu asks for every motion, and in 3.7b's menu.c a
            // motion with no button down is a release, which closes a menu without -O at the pointer's first move (hand check D4, round 3,
            // with a real pointer; the lab moves to the item before it clicks: -M alone fails there on 3.7b). A click with no motion before
            // it ran nothing with -O -M (measured, round 2): a pointer always moves first.
            "-O",
            "-M",
            "-b",
            "rounded",
            "-S",
            &format!("fg={},bg={}", c(theme::ui()), c(theme::status())),
            "-s",
            &format!("bg={},fg={}", c(theme::status()), c(theme::text())),
            "-H",
            &format!("bg={},fg={},bold", c(theme::active()), c(theme::ground())),
            "-c",
            client,
            "-t",
            target,
            "-x",
            // a submenu of the tab menu (`W`): at the left of the menu it comes from, which tmux keeps on the window (L; above it by -y).
            // tmux's own W is the current tab, and the tab menu may be of another one
            // `K`, from a key (bar.nix prefix u on a chosen tab): at the current tab, as tmux's own W puts the tab menu
            match x {
                "W" => "L",
                "K" => "W",
                _ => x,
            },
            "-y",
            match x {
                "W" => ABOVE_PARENT,
                "K" => "W",
                // the client's centre, with `x` = C (bar_menu/close.rs)
                "C" => "C",
                _ => "S",
            },
            "-T",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        // from a key: no -M, as prefix u's own tab menu has none, so that tmux marks the first line and Enter takes it (3.8a marks no line
        // in a menu that has the mouse)
        if x == "K" {
            a.retain(|w| w != "-M");
        }
        let mut t = String::new();
        let _ = write!(
            t,
            "#[fg={}]#[bold]{}",
            c(theme::ui()),
            drawn(&self.title, 1)
        );
        a.push(last_arg(&t).into_owned());
        // short: a rule is held back until an item follows it and never doubled, so that a dropped group leaves no empty one
        let mut rule = false;
        let mut any = false;
        for e in &self.entries {
            match e {
                Entry::Line if short => rule = any,
                Entry::Line => a.push(String::new()),
                Entry::Item { unbuilt: true, .. } if short => {}
                Entry::Said { mark, text, ink } => {
                    if rule {
                        a.push(String::new());
                        rule = false;
                    }
                    if !any {
                        a.push("--".to_owned());
                    }
                    any = true;
                    // `-`: cannot be chosen, and tmux draws it dim; `nodim` takes that off what is only said
                    let mut shown = String::from("-");
                    if let Some(ink) = ink {
                        let _ = write!(shown, "#[nodim]");
                        if let Some((sign, of)) = mark {
                            let _ = write!(shown, "#[fg={}]{sign} ", c(*of));
                        }
                        let _ = write!(shown, "#[fg={}]", c(*ink));
                    }
                    shown.push_str(&drawn(text, 1));
                    a.push(last_arg(&shown).into_owned());
                    a.push(String::new());
                    a.push(String::new());
                }
                Entry::Item {
                    label,
                    key,
                    run,
                    grey,
                    ..
                } => {
                    if rule {
                        a.push(String::new());
                        rule = false;
                    }
                    // a greyed item in the first place begins with `-`, where tmux still reads flags: the rest went missing (bar_menu.rs)
                    if !any && *grey {
                        a.push("--".to_owned());
                    }
                    any = true;
                    // tmux greys by the first character of what it expanded (3.8a menu.c menu_add_item); a name may begin with `-` (a group's):
                    // a style that changes nothing goes first then
                    let dash = if *grey {
                        "-"
                    } else if label.starts_with('-') {
                        "#[nodim]"
                    } else {
                        ""
                    };
                    let shown = format!("{dash}{}", drawn(label, 1));
                    // an alias may end in `;`, where tmux would end the menu: "ambiguous command", and it never opened again (audit of R3)
                    a.push(last_arg(&shown).into_owned());
                    a.push((*key).to_owned());
                    a.push(run.as_str().to_owned());
                }
            }
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Stale;
    use crate::panel::PaneRow;
    use daneel_core::state::Block;
    use std::time::Duration;

    /// Role ▸: each role of the configuration with its mark, `✓` and `off` where the pane's conversation holds it (`not confirmed` until it is
    /// sure), `on` where not; a tab's ends with Private, a remote pill's does not; every command runs with an empty `$TMUX_PANE` and carries
    /// the name as one quoted word; no role, one grey line.
    #[test]
    fn the_role_menu_offers_each_role_on_or_off() {
        let config = daneel_core::config::from_value(
            daneel_json::parse(
                r#"{"hosts":{"host-a":{}},"roles":{"lead":{"holders":"one","mark":"L"},"my role":{"mark":"M"},"held":{}}}"#,
            )
            .expect("JSON"),
        )
        .expect("config");
        let holder = |role: &str, confirmed: bool, pane: u32| crate::Holder {
            role: role.into(),
            conversation: "c:abc".into(),
            since: 1,
            at: Some(("host-a".into(), "1-2".into(), pane)),
            confirmed,
        };
        let held = [
            holder("lead", false, 5),
            holder("my role", true, 5),
            holder("held", true, 6),
        ];
        let m = role(
            &config,
            "lap",
            ("host-a", "1-2", 5),
            Some("@3"),
            &held,
            "/bin/daneel",
        );
        assert_eq!(m.title, "role · lap");
        let items: Vec<(String, &str, String)> = m
            .entries
            .iter()
            .filter_map(|e| match e {
                Entry::Item {
                    label, key, run, ..
                } => Some((label.clone(), *key, run.as_str().to_owned())),
                _ => None,
            })
            .collect();
        assert_eq!(
            items
                .iter()
                .map(|(l, k, _)| (l.as_str(), *k))
                .collect::<Vec<_>>(),
            [
                ("  held (h)", "1"),
                ("✓ lead (L) · not confirmed", "2"),
                ("✓ my role (M)", "3"),
                ("Private: not for the reviewer", "P"),
            ]
        );
        for (_, _, run) in &items {
            assert!(run.contains("TMUX_PANE="), "{run}");
        }
        assert!(items[0].2.contains("role @3 held on"), "{}", items[0].2);
        assert!(items[1].2.contains("role @3 lead off"), "{}", items[1].2);
        assert!(items[2].2.contains("'my role' off"), "{}", items[2].2);
        // a remote pill's: by host, server and pane, no Private
        let m = role(
            &config,
            "lap",
            ("host-a", "1-2", 6),
            None,
            &held,
            "/bin/daneel",
        );
        let runs: Vec<String> = m
            .entries
            .iter()
            .filter_map(|e| match e {
                Entry::Item { run, .. } => Some(run.as_str().to_owned()),
                _ => None,
            })
            .collect();
        assert_eq!(runs.len(), 3);
        assert!(
            runs[0].contains("role host-a 1-2 6 held off"),
            "{}",
            runs[0]
        );
        // none configured
        let bare = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-a":{}}}"#).expect("JSON"),
        )
        .expect("config");
        let m = role(&bare, "lap", ("host-a", "1-2", 5), None, &[], "/bin/daneel");
        assert!(matches!(&m.entries[..], [Entry::Item { grey: true, .. }]));
    }

    /// Board 48: every popup of the menus takes the client's whole width under 80 columns, and its own share from there.
    #[test]
    fn popups_take_the_whole_width_under_80_columns() {
        for (popup, pct) in [
            (TmuxLine::popup(&fix_popup("/bin/daneel", 1, None)), 80),
            (TmuxLine::popup(&settings_popup("/bin/daneel", "")), 80),
            (TmuxLine::popup(&new_popup("/bin/daneel", None)), 90),
            (TmuxLine::popup(&doctor_popup("/bin/daneel")), 90),
        ] {
            let want = format!("-w \\\"#{{?#{{e|<|:#{{client_width}},80}},100%,{pct}%}}\\\" ");
            let popup = popup.as_str();
            assert!(popup.contains(&want), "{popup}");
        }
        for (narrow, want) in [(true, "100%"), (false, "90%")] {
            let argv = super::new_popup_argv("c", "%1", "/bin/daneel", "host-a", None, narrow);
            let at = argv.iter().position(|a| a == "-w").expect("a width");
            assert_eq!(argv[at + 1], want);
        }
    }

    const R: Reach = Reach {
        panel: "PANEL @ARGS@ #{x}",
        palette: "PALETTE",
        program: "/bin/daneel",
    };

    fn pane(state: Option<AgentState>, snoozed: i64) -> PaneRow {
        PaneRow {
            claude_session: None,
            degree: daneel_core::state::Degree::None,
            why: daneel_core::state::Why::NoAgent,
            last: None,
            group: None,
            group_said: false,
            roles: Vec::new(),
            usage: crate::panel::Usage::None,
            review: None,
            question: None,
            session: "s".into(),
            window: 1,
            pane_id: 1,
            window_name: "w".into(),
            command: "claude".into(),
            state,
            path: "/".into(),
            title: String::new(),
            activity: 0,
            since: 0,
            since_least: false,
            snoozed,
            active: true,
            tab: 1,
        }
    }

    fn host(name: &str, health: Health, age: Option<u64>, panes: Vec<PaneRow>) -> HostPanes {
        HostPanes {
            name: name.into(),
            health,
            age: age.map(Duration::from_secs),
            server: None,
            panes,
            rejected: 0,
            stale: Stale::DEFAULT,
            asleep_since: None,
            unanswered_since: None,
            down: None,
            missed: Vec::new(),
            ended: Vec::new(),
            ended_since: 0,
            usage: false,
            can_group: None,
            can_group_if: None,
            can_move: None,
            can_close: None,
        }
    }

    fn keys(m: &Menu) -> Vec<(&'static str, bool)> {
        m.entries
            .iter()
            .filter_map(|e| match e {
                Entry::Item { key, grey, .. } => Some((*key, *grey)),
                Entry::Line | Entry::Said { .. } => None,
            })
            .collect()
    }

    /// Audit B2: the folder's name is one word to sh and to fish, whatever is in it.
    #[test]
    fn a_folder_goes_quoted_into_the_new_session_popup() {
        let line = |f: Option<&str>| {
            super::new_popup_argv("/dev/pts/3", "%1", "/bin/daneel", "host-a", f, false)
                .pop()
                .expect("the shell line")
        };
        assert_eq!(line(None), "/bin/daneel new --popup --on host-a");
        assert_eq!(
            line(Some("/srv/x")),
            "/bin/daneel new --popup --on host-a /srv/x"
        );
        assert_eq!(
            line(Some(r"/srv/q\';touch $PWN;#")),
            r"/bin/daneel new --popup --on host-a '/srv/q'\\''\'';touch $PWN;#'",
            "no \\' inside the quotes: fish takes it for an escape"
        );
    }

    #[test]
    fn a_host_asleep_says_so_in_its_menu() {
        let mut h = host("host-b", Health::Failed("no".into()), Some(1), Vec::new());
        h.asleep_since = Some(3600);
        let s = super::state_of(&h, Some("host-a"));
        assert_eq!(s, HostState::Asleep);
        let m = host_menu(&h, s);
        assert!(m.title.contains("asleep or off since "), "{}", m.title);
        let keys = keys(&m);
        assert!(
            keys.contains(&("n", true)) && keys.contains(&("C", false)),
            "{keys:?}"
        );
    }

    /// Board 27's table: each state's items, shown (false), greyed (true) or hidden (absent). n is greyed everywhere until D5; w (asleep)
    /// has no model; r H , until D4e and D6.
    #[test]
    fn a_host_menu_by_state() {
        let cases = [
            (
                "host-a",
                Health::Ok,
                Some(1),
                Some("host-a"),
                HostState::Here,
            ),
            ("host-b", Health::Ok, Some(1), None, HostState::Online),
            (
                "host-c",
                Health::Failed("x".into()),
                Some(5),
                None,
                HostState::Reconnecting,
            ),
            (
                "host-d",
                Health::Stuck("auth".into()),
                Some(5),
                None,
                HostState::Auth,
            ),
            (
                "host-e",
                Health::Failed("x".into()),
                Some(86_400),
                None,
                HostState::Off,
            ),
            // never answered: its chip is ◐ "no answer", so not off (hand check D4, round 3)
            (
                "host-f",
                Health::Failed("x".into()),
                None,
                None,
                HostState::Reconnecting,
            ),
        ];
        for (name, health, age, own, want) in cases {
            let h = host(name, health, age, vec![]);
            let s = state_of(&h, own);
            assert_eq!(s, want, "{name}");
            let got = keys(&host_menu(&h, s));
            let connect = matches!(
                s,
                HostState::Reconnecting | HostState::Auth | HostState::Off
            );
            let mut expect = vec![("", false)];
            // board 44's What to do…, no key, only where a person must act
            if s == HostState::Auth {
                expect.push(("", false));
                let m = host_menu(&h, s);
                let run = m.entries.iter().find_map(|e| match e {
                    Entry::Item { label, run, .. } if label == "What to do…" => {
                        Some(run.as_str())
                    }
                    _ => None,
                });
                let run = run.expect("What to do…");
                assert!(
                    run.starts_with("run-shell -C \"display-popup -E -E ")
                        && run.contains(
                            r#"-e \"DANEEL_CLIENT=#{client_name}\" \"/bin/daneel fix --popup @"#
                        ),
                    "{run}"
                );
            }
            expect.push(("n", !matches!(s, HostState::Here | HostState::Online)));
            if connect {
                expect.push(("C", false));
            }
            expect.extend([("D", false), ("r", false)]);
            if s != HostState::Here {
                expect.push(("H", false));
            }
            expect.push((",", false));
            assert_eq!(got, expect, "{name}");
        }
    }

    /// Audit D4e: a ~ first in "…" is a home directory to tmux; the prompt's -I is not cut at a comma (-l); one variable a client.
    #[test]
    fn the_alias_prompt() {
        let p = super::alias_prompt("/bin/daneel", None, "~a,b", "host-a", "@1");
        let p = p.as_str();
        assert!(p.starts_with(r#"command-prompt -l -I "\~a,b" "#), "{p}");
        assert!(
            p.contains("DANEEL_ALIAS_IN_#{client_pid} ")
                && p.contains("DANEEL_PROMPTED='#{client_pid}' "),
            "{p}"
        );
    }

    /// Board 27: H hides the host from this client's bar, and on a host it hides it reads Show in bar.
    #[test]
    fn hide_and_show_in_the_host_menu() {
        let h = host("host-b", Health::Ok, Some(1), vec![]);
        let words = |m: &Menu| -> Vec<(String, String)> {
            m.entries
                .iter()
                .filter_map(|e| match e {
                    Entry::Item {
                        label,
                        key,
                        run,
                        grey,
                        ..
                    } if *key == "H" && !grey => Some((label.clone(), run.as_str().to_owned())),
                    _ => None,
                })
                .collect()
        };
        let m = super::host(&h, HostState::Online, 2, "host-b", false, None, &R);
        let got = words(&m);
        assert_eq!(got.len(), 1);
        assert!(
            got[0].0 == "Hide from bar" && got[0].1.contains(" hide @2 >/dev/null"),
            "{got:?}"
        );
        let m = super::host(&h, HostState::Online, 2, "host-b", true, None, &R);
        let got = words(&m);
        assert!(
            got[0].0 == "Show in bar" && got[0].1.contains(" show @2 >/dev/null"),
            "{got:?}"
        );
        assert!(
            words(&super::host(
                &h,
                HostState::Here,
                2,
                "host-b",
                false,
                None,
                &R
            ))
            .is_empty()
        );
    }

    fn host_menu(h: &HostPanes, s: HostState) -> Menu {
        super::host(h, s, 2, h.name.as_str(), false, None, &R)
    }

    /// Panel release check F9: What to do… from the tab menu's Host ▸ says so (`--from tab`); from the chip menu it says nothing more.
    #[test]
    fn what_to_do_says_where_it_was_opened() {
        let h = host("host-b", Health::Ok, Some(1), vec![]);
        let line = |from| {
            super::host(&h, HostState::Auth, 2, "host-b", false, from, &R)
                .argv("client-1", "12", "%3")
                .join(" ")
        };
        let (tab, chip) = (line(Some("tab")), line(None));
        assert!(tab.contains("fix --popup --from tab @2"), "{tab}");
        assert!(
            chip.contains("fix --popup @2") && !chip.contains("--from"),
            "{chip}"
        );
    }

    #[test]
    fn the_counts_menu_does_what_there_is() {
        let ask = Some(AgentState::Blocked(Block::Unspecified));
        let here = host(
            "host-a",
            Health::Ok,
            Some(1),
            vec![pane(Some(AgentState::Done), 0), pane(ask, 0)],
        );
        let there = host(
            "host-b",
            Health::Ok,
            Some(1),
            vec![pane(Some(AgentState::Done), 0), pane(ask, 99)],
        );
        let m = counts(&[here.clone(), there.clone()], &R);
        assert_eq!(m.title, "needs you · 1 asks · 0 error · 2 done");
        let label = |m: &Menu, k: &str| {
            m.entries.iter().find_map(|e| match e {
                Entry::Item {
                    label, key, grey, ..
                } if *key == k => Some((label.clone(), *grey)),
                _ => None,
            })
        };
        assert_eq!(
            label(&m, "x"),
            Some(("Mark all done seen (2)".into(), false)),
            "every machine's (item 5)"
        );
        assert_eq!(label(&m, "z"), Some(("Snooze all asks (1)".into(), false)));
        // all asks snoozed: the same key unsnoozes
        let snoozed = host("host-b", Health::Ok, Some(1), vec![pane(ask, 99)]);
        assert_eq!(
            label(&counts(&[snoozed], &R), "z"),
            Some(("Unsnooze all (1)".into(), false))
        );
        // nothing: a and x and z grey, with why
        let calm = counts(&[host("host-a", Health::Ok, Some(1), vec![])], &R);
        assert_eq!(calm.title, "nothing needs you");
        for k in ["a", "x", "z"] {
            assert!(label(&calm, k).is_some_and(|(_, g)| g), "{k}");
        }
        assert_eq!(label(&calm, "N"), Some(("Notifications…".into(), false)));
        // with what was missed, its count, every host's (audit)
        let mut told = host("host-a", Health::Ok, Some(1), vec![]);
        let one = crate::panel::Missed {
            id: 1,
            server: crate::panel::ServerId {
                pid: 1,
                start_time: 1,
            },
            pane: 1,
            window: 1,
            session: String::new(),
            name: "x".into(),
            kind: "asks".into(),
            at: 0,
            now: "working".into(),
            short: String::new(),
            whole: String::new(),
        };
        told.missed = vec![one.clone(), one.clone()];
        let mut other = host("host-b", Health::Ok, Some(1), vec![]);
        other.missed = vec![one];
        assert_eq!(
            label(&counts(&[told, other], &R), "N"),
            Some(("Notifications… (3)".into(), false))
        );
        // a host whose answer no longer holds is not counted
        let gone = host(
            "host-b",
            Health::Failed("x".into()),
            Some(86_400),
            vec![pane(ask, 0)],
        );
        // audit of hc5: hosts that have not answered yet are not hosts where nothing waits
        let mut early = gone.clone();
        early.health = Health::Unknown;
        let here = host("host-a", Health::Ok, Some(1), Vec::new());
        for (hosts, title) in [
            (vec![early.clone()], "no host has answered yet"),
            (vec![here, early], "nothing yet · 1 host not read"),
            (vec![gone], "no host answers"),
        ] {
            let m = counts(&hosts, &R);
            assert_eq!(m.title, title);
            let said = format!("{:?}", m.entries);
            for no in ["nothing waits", "none is done", "none asks"] {
                assert!(!said.contains(no), "{title}: {said}");
            }
        }
    }

    #[test]
    fn the_popups_are_the_boards() {
        let p = "/bin/daneel";
        let of = |x: Popup| {
            let title = x.title.map(std::borrow::Cow::into_owned);
            (x.closes, x.named, x.wide, x.height, title, x.line)
        };
        let t = |s: &str| Some(s.to_owned());
        let line = |w: &[&str]| ShellLine::new([p].iter().chain(w).copied());
        let made = [
            (
                of(fix_popup(p, 2, None)),
                (
                    true,
                    true,
                    80,
                    60,
                    t("what to do"),
                    line(&["fix", "--popup", "@2"]),
                ),
            ),
            (
                of(fix_popup(p, 2, Some("panel"))),
                (
                    true,
                    true,
                    80,
                    60,
                    t("what to do"),
                    line(&["fix", "--popup", "--from", "panel", "@2"]),
                ),
            ),
            (
                of(settings_popup(p, "")),
                (true, true, 80, 84, t("settings"), line(&["settings"])),
            ),
            (
                of(settings_popup(p, "hosts")),
                (
                    true,
                    true,
                    80,
                    84,
                    t("settings"),
                    line(&["settings", "hosts"]),
                ),
            ),
            (
                of(setup_popup(p)),
                (true, true, 90, 90, t("setup"), line(&["setup", "hosts"])),
            ),
            (
                of(new_popup(p, None)),
                (
                    true,
                    true,
                    90,
                    80,
                    t("new session"),
                    line(&["new", "--popup"]),
                ),
            ),
            (
                of(new_popup(p, Some(3))),
                (
                    true,
                    true,
                    90,
                    80,
                    t("new session"),
                    line(&["new", "--popup", "--on", "@3"]),
                ),
            ),
            // Peek (board 45): the keys in its border; a name of another machine is plain text there, the popup's own expansion aside
            (
                of(peek_popup(
                    p,
                    "host-b",
                    "1-2",
                    5,
                    "peek host-b 4 #{pid}",
                    false,
                    120,
                )),
                (
                    true,
                    true,
                    80,
                    80,
                    t("peek host-b 4 #{pid} · live, read-only · ⏎ open · v view only · esc"),
                    line(&["peek", "host-b", "1-2", "5"]),
                ),
            ),
            // it stays when doctor ends
            (
                of(doctor_popup(p)),
                (false, false, 90, 80, t("doctor"), line(&["doctor"])),
            ),
        ];
        for (got, want) in made {
            assert_eq!(got, want);
        }
    }

    /// tmux greys an item whose expanded name begins with `-`: a name that begins so and is not greyed gets a style before it that changes
    /// nothing, in the first place too (where a `-` would be read as a flag); a greyed one keeps its own `-`.
    #[test]
    fn a_name_that_begins_with_a_minus_is_not_greyed() {
        let m = Menu {
            title: "t".to_owned(),
            entries: vec![item("-x", "1", TmuxLine::default()), grey("-y", "2")],
        };
        let a = m.argv("c", "1", "%3");
        let at = a
            .iter()
            .position(|w| w == "#[nodim]-x")
            .expect("the first item");
        // no `--` before it: it is no flag, and no greyed item comes first
        assert!(!a[..at].iter().any(|w| w == "--"), "{a:?}");
        assert!(a.iter().any(|w| w == "--y"), "{a:?}");
    }

    /// A short client: what is greyed for "not built yet" and the rule that only held it go; the rest stays, a rule never doubled or at an end.
    #[test]
    fn a_short_client_gets_no_unbuilt_item() {
        let e = export("host-a", "w", "@1", "/x", &R);
        let rows = u32::try_from(e.entries.len()).expect("small");
        let full = e.argv_for("c", "1", "%3", rows + ROOM);
        assert_eq!(full, e.argv("c", "1", "%3"));
        assert_eq!(
            full.iter().filter(|w| w.ends_with("not built yet")).count(),
            1
        );
        let short = e.argv_for("c", "1", "%3", rows + ROOM - 1);
        assert_eq!(
            short.iter().filter(|w| w.contains("not built yet")).count(),
            0,
            "{short:?}"
        );
        for kept in [
            "Plain text · the pane",
            "Markdown transcript",
            "Rebuilt screen · its colours",
            "Copy as Markdown",
            "-saved to /x",
        ] {
            assert!(short.iter().any(|w| w == kept), "{kept}: {short:?}");
        }
        let at = short
            .iter()
            .position(|w| w == "Plain text · the pane")
            .expect("there");
        // Plain text, Markdown transcript, Rebuilt screen, a rule (a word), Copy as Markdown, a rule, saved to: three words an item
        assert_eq!(short.len() - at, 3 + 3 + 3 + 1 + 3 + 1 + 3, "{short:?}");
        let c = counts(&[], &R);
        let rows = u32::try_from(c.entries.len()).expect("small");
        // Notifications… is built since the missed list (2026-12-22): the counts menu has no unbuilt item, so a short one is the same
        let short = c.argv_for("c", "1", "%3", rows + ROOM - 1);
        assert_eq!(short, c.argv("c", "1", "%3"));
    }

    /// A window taller than its client (ignore-size, window-size largest): the client's lines without the bar's are the room.
    #[test]
    fn the_room_is_the_smaller_of_window_and_client() {
        assert_eq!(room(Some("19"), Some("20"), Some("on")), 19);
        assert_eq!(room(Some("28"), Some("21"), Some("2")), 19);
        assert_eq!(room(Some("28"), Some("21"), Some("off")), 21);
        // thirteen status lines, on our tmux
        assert_eq!(room(Some("28"), Some("30"), Some("13")), 17);
        assert_eq!(room(Some("10"), Some("21"), Some("on")), 10);
        assert_eq!(room(None, None, None), u32::MAX);
    }

    /// Audit of R3: tmux ends a command at a word's last `;`.
    #[test]
    fn a_label_that_ends_in_a_semicolon() {
        let h = host("host-b", Health::Ok, Some(1), vec![]);
        let m = super::host(&h, HostState::Online, 2, "dev;", false, None, &R);
        let a = m.argv("c", "1", "%3");
        assert!(a.iter().any(|w| w == r"Panel for dev\;"), "{a:?}");
        let ends = |w: &&String| w.ends_with(';') && !w.ends_with(r"\;");
        assert_eq!(a.iter().find(ends), None);
        let dir = export("host-a", "w", "@1", "/x;", &R).argv("c", "1", "%3");
        assert_eq!(dir.iter().find(ends), None, "{dir:?}");
    }

    /// What reaches tmux: the panel's arguments in its popup, a name's # doubled in labels and titles, a greyed label after `-`, an empty
    /// label for a line, the clicked client's pane; no name in a command (the host goes as `@N`, its place on the bar).
    #[test]
    fn what_tmux_gets() {
        let h = host("host-#x", Health::Ok, Some(1), vec![]);
        let m = host_menu(&h, HostState::Online);
        let a = m.argv("client-1", "12", "%3");
        assert_eq!(&a[..4], ["display-menu", "-O", "-M", "-b"]);
        // a tab menu's submenu opens above its parent, not over the item that opened it (tests/tab_menu.rs stands in for this argv)
        // from a key (prefix u on a chosen tab): at the current tab, without the mouse, as prefix u's own tab menu
        let keyed = m.argv("client-1", "K", "%3");
        assert!(
            keyed.windows(4).any(|w| w == ["-x", "W", "-y", "W"]),
            "{keyed:?}"
        );
        assert!(!keyed.iter().any(|w| w == "-M"), "{keyed:?}");
        let above = m.argv("client-1", "W", "%3");
        assert!(
            above
                .windows(4)
                .any(|w| w == ["-x", "L", "-y", super::ABOVE_PARENT]),
            "{above:?}"
        );
        assert!(a.windows(2).any(|w| w == ["-t", "%3"]), "{a:?}");
        assert!(
            a.iter().any(|s| s.ends_with("host-####x — online")),
            "{a:?}"
        );
        assert!(a.iter().any(|s| s == "New session on host-####x…"), "{a:?}");
        assert!(a.iter().any(|s| s == "PANEL --host @2 ##{x}"), "{a:?}");
        let off = host_menu(&h, HostState::Off).argv("client-1", "12", "%3");
        assert!(
            off.iter()
                .any(|s| s.contains(" connect @2 >/dev/null 2>&1 || :\"")),
            "{off:?}"
        );
        assert!(
            !a.iter()
                .chain(&off)
                .any(|s| s.contains("host-#") && !s.contains("host-##")),
            "a name's # doubled: {a:?}"
        );
        let ok = host("host-b", Health::Ok, Some(1), vec![]);
        // with another host there is no offer; this machine alone has it, and opens the setup at its hosts
        let adds = |own, hosts: &[HostPanes]| {
            let a = bar(hosts, own, &R).argv("c", "1", "%3");
            let at = a.iter().position(|s| s == "Add a host…")?;
            Some((a[at + 1].clone(), a[at + 2].contains("setup hosts")))
        };
        let me = host("host-a", Health::Ok, Some(1), vec![]);
        assert_eq!(adds(Some("host-a"), &[me.clone(), ok.clone()]), None);
        assert_eq!(adds(None, std::slice::from_ref(&me)), None);
        assert_eq!(adds(Some("host-a"), &[]), None);
        assert_eq!(adds(Some("host-a"), &[me]), Some(("+".to_owned(), true)));
        let b = bar(&[ok], Some("host-a"), &R).argv("c", "1", "%3");
        assert!(b.contains(&String::new()), "a line");
        assert!(b.iter().any(|s| s == "New session…"), "board 46: {b:?}");
        assert!(b.iter().any(|s| s == "PANEL --keys ##{x}"), "{b:?}");
        assert!(
            b.iter()
                .any(|s| s.ends_with("daneel · host-a · 1 host, 1 online")),
            "{b:?}"
        );
    }

    /// Peek's title at the widths a person has: whole at 120; at 64, 45 and 40 its keys whole with `esc` last, the name cut, the whole in the
    /// popup's top border; a pane of this machine offers ⏎ only (second Panel release check N1, N3).
    #[test]
    fn a_peek_title_keeps_its_keys() {
        let t = |here, w| {
            let p = peek_popup(
                "/d",
                "host-b",
                "1-2",
                5,
                "peek host-b 4 a-window-with-a-long-name",
                here,
                w,
            );
            p.title.expect("a title").into_owned()
        };
        assert_eq!(
            t(false, 120),
            "peek host-b 4 a-window-with-a-long-name · live, read-only · ⏎ open · v view only · esc"
        );
        for w in [64, 45, 40] {
            let s = t(false, w);
            assert!(s.ends_with("… · ⏎ open · v view only · esc"), "{w}: {s}");
            assert!(daneel_term::columns(&s) + 6 <= w as usize, "{w}: {s}");
        }
        assert_eq!(
            t(true, 120),
            "peek host-b 4 a-window-with-a-long-name · live, read-only · ⏎ open · esc"
        );
        assert!(t(true, 45).ends_with(" · ⏎ open · esc"), "{}", t(true, 45));
    }

    fn far_record() -> crate::remote::Record<'static> {
        crate::remote::Record {
            id: 3,
            host: "host-b",
            server: "100-200",
            pane: 7,
            group: None,
            reached: true,
        }
    }

    fn far<'a>(rec: &'a crate::remote::Record<'a>, view: Option<bool>) -> Far<'a> {
        Far {
            record: rec,
            label: "bee",
            streamed: false,
            view,
            snooze_minutes: 15,
            x: "17",
            columns: 120,
            out: None,
            close_out: None,
        }
    }

    /// host-b with its session main:3 db, pane 7 of server 100-200.
    fn far_host(state: Option<AgentState>, snoozed: i64, health: Health) -> HostPanes {
        let mut p = pane(state, snoozed);
        (p.session, p.window, p.pane_id, p.window_name) = ("main".into(), 3, 7, "db".into());
        let mut h = host("host-b", health, Some(1), vec![p]);
        h.server = Some(crate::panel::ServerId {
            pid: 100,
            start_time: 200,
        });
        h
    }

    fn texts(m: &Menu) -> Vec<(String, &'static str, bool, String)> {
        m.entries
            .iter()
            .filter_map(|e| match e {
                Entry::Item {
                    label,
                    key,
                    grey,
                    run,
                    ..
                } => Some((label.clone(), *key, *grey, run.as_str().to_owned())),
                _ => None,
            })
            .collect()
    }

    /// B4's items on a remote pill's menu: Put in group ▸ opens the add menu for its key in the client's session (`-`), Take out where it is
    /// in a group there, Mark seen where it is done, each by its key; a machine that cannot be grouped from here has Put in group ▸ dim with
    /// the reason, and a streamed one's Mark seen too. Negative: with `out` ignored, the older agent's Put in group ran.
    #[test]
    fn a_remote_pills_menu_groups_and_sees_it_there() {
        let rec = far_record();
        let mut h = far_host(Some(AgentState::Done), 0, Health::Ok);
        h.panes[0].group = Some("ops".into());
        let m = remote(&far(&rec, None), &h, HostState::Online, &R);
        let got = texts(&m);
        let run = |k: &str| {
            got.iter()
                .find(|g| g.1 == k)
                .map(|g| (g.0.clone(), g.2, g.3.clone()))
                .expect("the item")
        };
        assert!(
            run("p")
                .2
                .contains("bar-menu add-menu '=' 17 host-b/100-200/7 "),
            "{:?}",
            run("p")
        );
        assert_eq!(run("o").0, "Take out of the group");
        assert!(
            run("o").2.contains("bar-menu out host-b/100-200/7 "),
            "{:?}",
            run("o")
        );
        assert!(
            run("x").2.contains("bar-menu seen host-b/100-200/7 "),
            "{:?}",
            run("x")
        );
        let old = Far {
            out: Some(crate::far_group::TOO_OLD),
            streamed: true,
            ..far(&rec, None)
        };
        let m = remote(&old, &h, HostState::Online, &R);
        let got = texts(&m);
        let p = got.iter().find(|g| g.1 == "p").expect("Put in group");
        assert_eq!(
            (p.0.as_str(), p.2, p.3.as_str()),
            (
                "Put in group ▸ · bee's agent is older: update it there",
                true,
                ""
            )
        );
        assert!(!got.iter().any(|g| g.1 == "o"), "{got:?}");
        let x = got.iter().find(|g| g.1 == "x").expect("Mark seen");
        assert_eq!(
            (x.0.as_str(), x.2),
            ("Mark seen · bee is streamed: only on its own machine", true)
        );
    }

    /// The remote pill's menu (plans' remote pills §3): titled machine first, `bee · main:3 db` (the machine as shown, then the session where
    /// it is), its items in order, each command by ids (`bar open I`, HOST SERVER PANE), never by the session's name. Negative: with Open's
    /// command naming the pane by its window's name, the `bar open 3` assertion is red.
    #[test]
    fn a_remote_pills_menu() {
        let rec = far_record();
        let h = far_host(
            Some(AgentState::Blocked(daneel_core::state::Block::Question)),
            0,
            Health::Ok,
        );
        let m = remote(&far(&rec, None), &h, HostState::Online, &R);
        assert_eq!(m.title, "bee · main:3 db");
        let got = texts(&m);
        let labels: Vec<(&str, &str, bool)> = got
            .iter()
            .map(|(l, k, g, _)| (l.as_str(), *k, *g))
            .collect();
        assert_eq!(
            labels,
            [
                ("Open", "", false),
                ("View only", "v", false),
                ("Peek", "Space", false),
                ("Snooze 15 m", "z", false),
                ("Put in group ▸", "p", false),
                ("Role ▸", "l", false),
                ("Send a message… · sending is not built yet", "m", true),
                ("Export as ▸", "e", false),
                ("Restart… · on bee: only on its own machine", "R", true),
                ("Close…", "X", false),
                ("Host bee ▸", "@", false),
                ("Hide bee from this bar", "H", false),
                ("Remote sessions on the bar ▸", "b", false),
            ]
        );
        let run = |i: usize| got[i].3.as_str();
        assert!(run(0).contains("/bin/daneel bar open 3 "), "{}", run(0));
        assert!(
            run(1).contains("/bin/daneel --read-only bar open 3 "),
            "{}",
            run(1)
        );
        assert!(
            run(2).contains("/bin/daneel peek host-b 100-200 7"),
            "{}",
            run(2)
        );
        assert!(
            run(3).contains("/bin/daneel snooze host-b 100-200 7 "),
            "{}",
            run(3)
        );
        assert!(
            run(10).contains("/bin/daneel menu host host-b 17 "),
            "{}",
            run(10)
        );
        assert!(run(11).contains("/bin/daneel hide host-b "), "{}", run(11));
        assert!(
            run(12).contains("/bin/daneel menu remote-bar host-b 17 "),
            "{}",
            run(12)
        );
        // by ids: the session's name is in Peek's title alone, plain text that the popup draws
        let named: Vec<usize> = (0..got.len()).filter(|&i| run(i).contains(" db")).collect();
        assert_eq!(named, [2], "{got:?}");
        assert!(
            run(2).contains("-T \\\" peek bee main:3 db · "),
            "{}",
            run(2)
        );
        // the title goes through drawn(): a # of the other machine's is no format (`#{` four times, the title is expanded once more; `#[` twice)
        let mut hostile = far_host(None, 0, Health::Ok);
        hostile.panes[0].window_name = "x#{pid}#[bg=red]".into();
        let m = remote(&far(&rec, None), &hostile, HostState::Online, &R);
        let argv = m.argv("c", "17", "%1");
        let t = argv.iter().position(|a| a == "-T").expect("-T");
        assert!(
            argv[t + 1].contains("x####{pid}##[bg=red]"),
            "{}",
            argv[t + 1]
        );
    }

    /// Go to its view where a view of it is open here; View only dim where that view is one to type into (own::look refuses it); Unsnooze for
    /// a snoozed one, Snooze dim for one that does not ask. Negative: with `view` ignored, Open's label stayed "Open" and the first assertion
    /// was red.
    #[test]
    fn a_remote_pills_menu_goes_to_its_view() {
        let rec = far_record();
        let h = far_host(Some(AgentState::Working), 0, Health::Ok);
        let labels = |f: &Far, h: &HostPanes, s| -> Vec<(String, bool)> {
            texts(&remote(f, h, s, &R))
                .into_iter()
                .map(|(l, _, g, _)| (l, g))
                .collect()
        };
        let typing = labels(&far(&rec, Some(true)), &h, HostState::Online);
        assert_eq!(typing[0], ("Go to its view".to_owned(), false));
        assert_eq!(
            typing[1],
            (
                "View only · a view to type into is open for it: Enter goes to it".to_owned(),
                true
            )
        );
        assert_eq!(
            typing[3],
            ("Snooze 15 m · it does not ask".to_owned(), true)
        );
        let looking = labels(&far(&rec, Some(false)), &h, HostState::Online);
        assert_eq!(looking[1], ("View only".to_owned(), false));
        let snoozed = far_host(
            Some(AgentState::Blocked(daneel_core::state::Block::Question)),
            99,
            Health::Ok,
        );
        assert_eq!(
            labels(&far(&rec, None), &snoozed, HostState::Online)[3],
            ("Unsnooze".to_owned(), false)
        );
        // a machine that does not answer: Open, View only and Peek say so; a view open here is gone to all the same
        let down = far_host(None, 0, Health::Failed("x".into()));
        let off = labels(&far(&rec, None), &down, HostState::Reconnecting);
        assert_eq!(off[0], ("Open · bee is reconnecting".to_owned(), true));
        assert!(off[1].1 && off[2].1, "{off:?}");
        let gone_to = labels(&far(&rec, Some(false)), &down, HostState::Reconnecting);
        assert_eq!(gone_to[0], ("Go to its view".to_owned(), false));
        // streamed: no view, no Peek
        let mut f = far(&rec, None);
        f.streamed = true;
        assert!(labels(&f, &h, HostState::Online)[0].1);
    }

    /// The machines setting from a pill of host-b: all, without host-b, none; the one in force is dim. Negative: with `show` not compared, All
    /// machines was not dim under `all`.
    #[test]
    fn the_machines_setting_menu() {
        let m = remote_bar("host-b", "bee", "all", &R);
        assert_eq!(m.title, "remote sessions on the bar");
        let got = texts(&m);
        let labels: Vec<(&str, bool)> = got.iter().map(|(l, _, g, _)| (l.as_str(), *g)).collect();
        assert_eq!(
            labels,
            [
                ("All machines · as now", true),
                ("Without bee", false),
                ("None", false)
            ]
        );
        assert!(
            got[1].3.contains("/bin/daneel bar remote without host-b "),
            "{}",
            got[1].3
        );
        assert!(
            got[2].3.contains("/bin/daneel bar remote off "),
            "{}",
            got[2].3
        );
        let off = texts(&remote_bar("host-b", "bee", "off", &R));
        assert!(!off[0].2 && off[0].3.contains("bar remote all "), "{off:?}");
        assert_eq!(off[2].0, "None · as now");
    }
}
