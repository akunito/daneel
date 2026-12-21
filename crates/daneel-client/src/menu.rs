//! Boards 26–28 (D4a): the menus of the bar that depend on what the service knows. The counts menu, a host chip's menu, and the bar's own
//! menu (the background). Built here, pure, and opened by `daneel menu` with display-menu (an argv, no shell).
//!
//! tmux expands an item's label and command before it parses them (bar.nix, the tab menu, measured on 3.7b). So everything from outside
//! (a host's name, the panel's popup command as the bar has it) has every # doubled, and a name that a shell or tmux would read as more
//! than a name is not put in a command at all.
//!
//! What is not built yet stays in its place, greyed, "· not built yet" in its label (one wording, as the tab menu's "Move to ▸ · not built
//! yet"): never a key that silently does nothing.
//! Colours here are the running theme's, which for what is drawn on the bar is the bar's own (lib.rs `install_bar_theme`), so the pushed parts and the bar agree.

use crate::panel::{Health, HostPanes};
use daneel_core::config::Config;
use daneel_core::state::AgentState;
use daneel_core::theme;
use daneel_transport::{local_tmux, local_tmux_opened};
use std::fmt::Write;
use std::time::Duration;

const DEADLINE: Duration = Duration::from_secs(1);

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
}

/// Where a menu opens: under a column of the status line (a right click), or at the client's current tab (a submenu of the tab menu,
/// which a key may have opened: there is no pointer then). tmux has no submenus: the second display-menu opens near the first.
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
    // it goes between '…' in a shell's command line: a path that a shell would read as more is refused (audit D4a; a nix store path never is)
    if !shell_safe(program) {
        return Err(format!(
            "daneel runs from a path a shell would misread: {program}"
        ));
    }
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
                "#{pane_id}\t",
                crate::client_key!(),
                "\t#{DANEEL_HIDDEN}\t#{@daneel_panel_cmd}\t#{@daneel_palette_cmd}"
            ),
        ],
        DEADLINE,
    )
    .ok_or_else(|| "that client is gone".to_owned())?;
    let mut f = got.trim_end_matches('\n').splitn(5, '\t');
    let pane = f
        .next()
        .filter(|p| p.starts_with('%'))
        .ok_or_else(|| "that client is gone".to_owned())?;
    let (pid, records) = (f.next().unwrap_or(""), f.next().unwrap_or(""));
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
    let host_menu = |n: &str| {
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
    let m = match what {
        What::Counts => counts(hosts, own, &r),
        What::TabNew(_) => unreachable!("handled above"),
        What::Bar => bar(hosts, own, &r),
        What::BarUnloaded => bar_unloaded(&r),
        What::Host(n) => host_menu(n)?,
        What::TabHost(w) => host_menu(&crate::own::tab_pane(config, w)?.0)?,
        What::Export(w) => {
            let (h, _, _) = crate::own::tab_pane(config, w)?;
            let shown = local_tmux(
                config,
                &["display-message", "-p", "-t", w, "#{window_name}"],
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
        // the clicked client's own pane, at its current tab: display-menu -t @W -x W -y W shows nothing for a window that is not the
        // current one (measured on 3.7b and 3.8a), and the tab menu may be of any tab
        At::Tab(_) => (pane, "W"),
    };
    let argv = m.argv(client, x, target);
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    local_tmux_opened(config, &args, Duration::from_millis(200))
        .map_err(|e| format!("tmux did not open the menu: {e}"))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Entry {
    Item {
        label: String,
        /// "" for ⏎ only (the first item, what a click does).
        key: &'static str,
        run: String,
        grey: bool,
    },
    Line,
}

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
}

pub fn state_of(h: &HostPanes, own: Option<&str>) -> HostState {
    if own == Some(h.name.as_str()) {
        return HostState::Here;
    }
    match &h.health {
        Health::Ok => HostState::Online,
        Health::Stuck(_) => HostState::Auth,
        Health::Unknown => HostState::Reconnecting,
        // as its chip says it (status.rs): off once what it said is older than stale.after; one that never answered is ◐ "no answer", not
        // off (hand check D4, round 3: the title said off under a ◐ chip)
        Health::Failed(_) if h.age.is_none_or(|a| a < h.stale.after) => HostState::Reconnecting,
        Health::Failed(_) => HostState::Off,
    }
}

/// A path that goes between '…' in a shell's command line as it is: none of ' " $ ` \ or a newline.
pub(crate) fn shell_safe(path: &str) -> bool {
    !path.bytes().any(|b| b"'\"$`\\\n".contains(&b))
}

/// A popup's width: all of the client under 80 columns (board 48), else `pct` of it. A format that display-popup and run-shell -C expand
/// (measured: tmux 3.7b, a client of 70 columns got a popup of 70, one of 100 got `pct`).
fn wide(pct: u8) -> String {
    format!("#{{?#{{e|<|:#{{client_width}},80}},100%,{pct}%}}")
}

fn hash(s: &str) -> String {
    s.replace('#', "##")
}

/// Text between "…" in a tmux command: \\, " and $ are what such a string reads in it.
fn tmux_quoted(s: &str) -> String {
    // ~ first in "…" is a home directory to tmux (cmd-parse.y, 3.7b; audit D4e: `~dev` failed to parse, `~` became $HOME); \~ is ~
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('$', "\\$")
            .replace('~', "\\~")
    )
}

/// Board 27's "Rename (alias)…": tmux's prompt with what is shown now in it. What is typed goes into DANEEL_ALIAS_IN as it is (%%% quotes it
/// for "…": measured on 3.7b and 3.8a, `a"b $(id) c;d \e ~f 'g' #{h}` arrived whole), and `daneel alias HOST` takes it from there with
/// DANEEL_PROMPTED: no shell reads it. `who`: DANEEL_CLIENT's value, between '…' (a format, or a client's name); `host`: @N or a name.
pub(crate) fn alias_prompt(
    program: &str,
    who: &str,
    pid: &str,
    label: &str,
    name: &str,
    host: &str,
) -> String {
    // the template as one "…" string, not a { } block: tmux keeps a block as its commands printed again, which lost the quotes around
    // %%% (measured on 3.7b: `a"b $(id) c` came to set-environment as three words, and daneel never saw it)
    // one variable a client (audit D4e: two prompts at once took each other's text); -l: -I is not cut at a comma (audit D4e)
    let template = format!(
        "set-environment -gh DANEEL_ALIAS_IN_{pid} \"%%%\" ; run-shell -b \"DANEEL_CLIENT={who} DANEEL_PROMPTED={pid} '{}' alias {host} >/dev/null 2>&1 || :\"",
        hash(program)
    );
    format!(
        "command-prompt -l -I {} -p {} {}",
        tmux_quoted(&hash(label)),
        tmux_quoted(&hash(&format!("alias of {name} (empty: the name):"))),
        tmux_quoted(&template)
    )
}

impl Reach<'_> {
    /// The panel's popup with these arguments (in both of its sizes: the bar has one popup for a narrow client and one for the rest).
    fn panel(&self, args: &str) -> String {
        hash(&self.panel.replace(" @ARGS@", args))
    }

    /// This daneel in the background, named the client (run-shell has none).
    /// Nothing of what it prints, nor a failure's status, reaches tmux: run-shell shows those over the active pane in view mode (hand
    /// check D4: an export's path took over an agent's pane). Each of these commands tells the client by a toast, failures too, once its
    /// configuration is read (main.rs `told`); a configuration that does not load is said by `load` there, through the server that ran the item.
    fn run(&self, args: &str) -> String {
        format!(
            "run-shell -b \"DANEEL_CLIENT='#{{client_name}}' '{}' {args} >/dev/null 2>&1 || :\"",
            hash(self.program)
        )
    }
}

fn item(label: impl Into<String>, key: &'static str, run: String) -> Entry {
    Entry::Item {
        label: label.into(),
        key,
        run,
        grey: false,
    }
}

/// Greyed: its label says why.
fn grey(label: impl Into<String>, key: &'static str) -> Entry {
    Entry::Item {
        label: label.into(),
        key,
        run: String::new(),
        grey: true,
    }
}

/// Board 28, the counts menu: what the chip counts, done in bulk.
pub fn counts(hosts: &[HostPanes], own: Option<&str>, r: &Reach) -> Menu {
    let (mut asks, mut snoozed, mut error, mut done, mut done_here) = (0, 0, 0, 0, 0);
    // what the chip counts: a host's panes while what is known of them holds
    for h in hosts.iter().filter(|h| h.counts()) {
        for p in &h.panes {
            match p.state {
                Some(AgentState::Blocked(_)) if p.snoozed > 0 => snoozed += 1,
                Some(AgentState::Blocked(_)) => asks += 1,
                Some(AgentState::Error) => error += 1,
                Some(AgentState::Done) => {
                    done += 1;
                    if own == Some(h.name.as_str()) {
                        done_here += 1;
                    }
                }
                _ => {}
            }
        }
    }
    let unread = crate::panel::unread(hosts);
    let title = if asks + error + done > 0 {
        format!("needs you · {asks} asks · {error} error · {done} done")
    } else {
        unread.as_deref().unwrap_or("nothing needs you").to_owned()
    };
    // greyed: why there is nothing to do it to
    let none = |what: &str, why: &str| format!("{what} · {}", unread.as_deref().unwrap_or(why));
    let mut entries = vec![
        item("Panel", "", r.panel("")),
        item("Only what asks", "!", r.panel(" asks")),
        Entry::Line,
    ];
    entries.push(if asks + error + done > 0 {
        item("Next that needs you", "a", r.run("next"))
    } else {
        grey(none("Next that needs you", "nothing waits"), "a")
    });
    entries.push(item("Back", "b", r.run("back")));
    entries.push(Entry::Line);
    // this machine's: another's done is marked through its service (R1b)
    entries.push(if done_here > 0 {
        item(
            format!("Mark all done seen ({done_here})"),
            "x",
            r.run("seen --all"),
        )
    } else if done > 0 {
        grey("Mark all done seen · only this machine's (R1b)", "x")
    } else {
        grey(none("Mark all done seen", "none is done"), "x")
    });
    entries.push(match (asks, snoozed) {
        (0, 0) => grey(none("Snooze all asks", "none asks"), "z"),
        (0, s) => item(format!("Unsnooze all ({s})"), "z", r.run("unsnooze --all")),
        (a, _) => item(format!("Snooze all asks ({a})"), "z", r.run("snooze --all")),
    });
    entries.push(Entry::Line);
    entries.push(grey("Notifications… · not built yet", "N"));
    Menu { title, entries }
}

/// Doctor in a popup, as the bar's popups; without -E it stays when doctor ends, and Escape or C-c closes it (also while doctor runs). A
/// tmux command that tmux expands first: `#` doubled.
/// Board 44's "What to do…" for the host at `at` on the bar, named the client (for `y`). As the bar's panel popup (bar.nix popup): through
/// run-shell -C, as display-popup does not expand #{client_name} (measured there); -E -E: it stays open when the program fails, to say why.
pub(crate) fn fix_popup(program: &str, at: usize) -> String {
    let c = |v: u32| format!("#{v:06x}");
    format!(
        "run-shell -C \"display-popup -E -E -b rounded -S fg={},bg={} -s bg={},fg={} -w {} -h 60% -T ' what to do ' -e DANEEL_CLIENT=#{{client_name}} '{} fix --popup @{at}'\"",
        c(theme::ui()),
        c(theme::panel()),
        c(theme::panel()),
        c(theme::text()),
        wide(80),
        hash(program)
    )
}

/// Boards 37-40's settings popup (80% × 84%, board 37), at a section or the first. As fix_popup.
pub(crate) fn settings_popup(program: &str, section: &str) -> String {
    let c = |v: u32| format!("#{v:06x}");
    let at = if section.is_empty() {
        String::new()
    } else {
        format!(" {section}")
    };
    format!(
        "run-shell -C \"display-popup -E -E -b rounded -S fg={},bg={} -s bg={},fg={} -w {} -h 84% -T ' settings ' -e DANEEL_CLIENT=#{{client_name}} '{} settings{at}'\"",
        c(theme::ui()),
        c(theme::panel()),
        c(theme::panel()),
        c(theme::text()),
        wide(80),
        hash(program)
    )
}

/// Board 46's dialog, for the host at `at` on the bar or the first that can take one; named the client, for its toast. As fix_popup.
pub(crate) fn new_popup(program: &str, at: Option<usize>) -> String {
    let c = |v: u32| format!("#{v:06x}");
    let on = at.map_or(String::new(), |at| format!(" --on @{at}"));
    format!(
        "run-shell -C \"display-popup -E -E -b rounded -S fg={},bg={} -s bg={},fg={} -w {} -h 80% -T ' new session ' -e DANEEL_CLIENT=#{{client_name}} '{} new --popup{on}'\"",
        c(theme::ui()),
        c(theme::panel()),
        c(theme::panel()),
        c(theme::text()),
        wide(90),
        hash(program)
    )
}

/// The new-session popup as tmux's own argv (no run-shell expansion, so no `#` to double), for a tab's machine and folder. The folder goes into
/// the popup's shell line, quoted.
fn new_popup_argv(
    client: &str,
    pane: &str,
    program: &str,
    host: &str,
    folder: Option<&str>,
    narrow: bool,
) -> Vec<String> {
    let c = |v: u32| format!("#{v:06x}");
    // quoted for whatever default-shell is: in fish's '…' a \' is an escape, and a folder's name ran as a command (audit B2)
    let args = [program, "new", "--popup", "--on", host];
    let cmd = daneel_core::quote::join(args.into_iter().chain(folder));
    [
        "display-popup".to_owned(),
        "-c".to_owned(),
        client.to_owned(),
        "-t".to_owned(),
        pane.to_owned(),
        "-E".to_owned(),
        "-E".to_owned(),
        "-b".to_owned(),
        "rounded".to_owned(),
        "-S".to_owned(),
        format!("fg={},bg={}", c(theme::ui()), c(theme::panel())),
        "-s".to_owned(),
        format!("bg={},fg={}", c(theme::panel()), c(theme::text())),
        "-w".to_owned(),
        if narrow { "100%" } else { "90%" }.to_owned(),
        "-h".to_owned(),
        "80%".to_owned(),
        "-T".to_owned(),
        " new session ".to_owned(),
        "-e".to_owned(),
        format!("DANEEL_CLIENT={client}"),
        cmd,
    ]
    .into()
}

pub(crate) fn doctor_popup(program: &str) -> String {
    let c = |v: u32| format!("#{v:06x}");
    format!(
        "display-popup -b rounded -S fg={},bg={} -s bg={},fg={} -w {} -h 80% -T ' doctor ' \"'{}' doctor\"",
        c(theme::ui()),
        c(theme::panel()),
        c(theme::panel()),
        c(theme::text()),
        wide(90),
        hash(program)
    )
}

/// Board 30: a tab's Export as ▸. The digits save that format into `export.dir` (`daneel export @N`, which tells the client where it went);
/// what is not built yet is greyed with why. `window` is shown only (its name is the program's: # doubled), `id` is `@N`.
pub fn export(host: &str, window: &str, id: &str, dir: &str, r: &Reach) -> Menu {
    Menu {
        title: format!("export {} · {} as", hash(host), hash(window)),
        entries: vec![
            item(
                "Plain text · the pane",
                "1",
                r.run(&format!("export {id} --format txt")),
            ),
            grey("Markdown transcript · not built yet", "2"),
            item(
                "Rebuilt screen · its colours",
                "3",
                r.run(&format!("export {id} --format ansi")),
            ),
            Entry::Line,
            grey("View it in a tab · not built yet", "v"),
            grey("Copy as Markdown · not built yet", "y"),
            Entry::Line,
            grey(format!("saved to {}", hash(dir)), ""),
        ],
    }
}

/// Board 27: a host chip's menu, its items by the host's state (shown, greyed with why, or hidden). `at`: its place on the bar, 1 first:
/// commands name the host by it (`@N`), so that no name, whatever it is made of, goes into one.
/// `label`: what is shown for it (hosts.<n>.alias, or its name).
pub fn host(h: &HostPanes, s: HostState, at: usize, label: &str, hidden: bool, r: &Reach) -> Menu {
    let n = hash(label);
    let said = match s {
        HostState::Here => "here",
        HostState::Online => "online",
        HostState::Reconnecting => "reconnecting",
        HostState::Auth => "a person must fix it",
        HostState::Off => "off",
    };
    let title = format!("{n} — {said}");
    let mut entries = vec![item(
        format!("Panel for {n}"),
        "",
        r.panel(&format!(" --host @{at}")),
    )];
    // board 44: only where a person must act; board 27 gives it no key
    if s == HostState::Auth {
        entries.push(item("What to do…", "", fix_popup(r.program, at)));
    }
    // board 27: online and here; elsewhere greyed with why (the title)
    if matches!(s, HostState::Here | HostState::Online) {
        entries.push(item(
            format!("New session on {n}…"),
            "n",
            new_popup(r.program, Some(at)),
        ));
    } else {
        entries.push(grey(format!("New session on {n}…"), "n"));
    }
    // board 27's two lines: after what opens, and after what mends
    entries.push(Entry::Line);
    if matches!(
        s,
        HostState::Reconnecting | HostState::Auth | HostState::Off
    ) {
        entries.push(item("Retry now", "C", r.run(&format!("connect @{at}"))));
    }
    entries.push(item("Doctor", "D", doctor_popup(r.program)));
    entries.push(Entry::Line);
    entries.push(item(
        "Rename (alias)…",
        "r",
        alias_prompt(
            r.program,
            "'#{client_name}'",
            "#{client_pid}",
            label,
            &h.name,
            &format!("@{at}"),
        ),
    ));
    // board 27: for this client only (own::hide); "here" has no H
    if s != HostState::Here {
        entries.push(if hidden {
            item("Show in bar", "H", r.run(&format!("show @{at}")))
        } else {
            item("Hide from bar", "H", r.run(&format!("hide @{at}")))
        });
    }
    // the hosts section; the host's own row comes with D6d's table
    entries.push(item(
        format!("Settings for {n}…"),
        ",",
        settings_popup(r.program, "hosts"),
    ));
    Menu { title, entries }
}

/// Board 28: the bar's own menu, the only mouse path to New session and Settings. Its first item is what a click on the counts does.
pub fn bar(hosts: &[HostPanes], own: Option<&str>, r: &Reach) -> Menu {
    let online = hosts
        .iter()
        .filter(|h| matches!(state_of(h, own), HostState::Here | HostState::Online))
        .count();
    let here = own.map_or(String::new(), |o| format!(" · {}", hash(o)));
    let s = if hosts.len() == 1 { "" } else { "s" };
    let title = format!("daneel{here} · {} host{s}, {online} online", hosts.len());
    let entries = vec![
        item("Daneel panel", "", r.panel("")),
        item("Command palette", ":", hash(r.palette)),
        item("New session…", "n", new_popup(r.program, None)),
        Entry::Line,
        item("Keys and help", "?", r.panel(" --keys")),
        item("Settings…", ",", settings_popup(r.program, "")),
    ];
    Menu { title, entries }
}

/// F5 a: the bar's menu with no configuration to read: Settings (it shows the broken one and reads it again), the rest greyed.
pub fn bar_unloaded(r: &Reach) -> Menu {
    const WHY: &str = " · the configuration does not load";
    Menu {
        title: "daneel · the configuration does not load".to_owned(),
        entries: vec![
            item("Settings…", "", settings_popup(r.program, "")),
            Entry::Line,
            grey(format!("Daneel panel{WHY}"), "g"),
            grey(format!("Command palette{WHY}"), ":"),
            grey(format!("New session…{WHY}"), "n"),
            grey(format!("Keys and help{WHY}"), "?"),
        ],
    }
}

impl Menu {
    /// display-menu's arguments, in the bar's menu style (bar.nix menuStyle, from the same tokens), under the pointer's column on the
    /// status line.
    /// `x`: a column, or `W` at the tab of `target` (a window); `target`: where the items run.
    pub fn argv(&self, client: &str, x: &str, target: &str) -> Vec<String> {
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
            x,
            "-y",
            if x == "W" { "W" } else { "S" },
            "-T",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        let mut t = String::new();
        let _ = write!(t, "#[fg={}]#[bold]{}", c(theme::ui()), self.title);
        a.push(t);
        for e in &self.entries {
            match e {
                Entry::Line => a.push(String::new()),
                Entry::Item {
                    label,
                    key,
                    run,
                    grey,
                } => {
                    a.push(if *grey {
                        format!("-{label}")
                    } else {
                        label.clone()
                    });
                    a.push((*key).to_owned());
                    a.push(run.clone());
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

    /// Board 48: every popup of the menus takes the client's whole width under 80 columns, and its own share from there.
    #[test]
    fn popups_take_the_whole_width_under_80_columns() {
        for (popup, pct) in [
            (fix_popup("/bin/daneel", 1), 80),
            (settings_popup("/bin/daneel", ""), 80),
            (new_popup("/bin/daneel", None), 90),
            (doctor_popup("/bin/daneel"), 90),
        ] {
            let want = format!("-w #{{?#{{e|<|:#{{client_width}},80}},100%,{pct}%}} ");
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
            session: "s".into(),
            window: 1,
            pane_id: 1,
            window_name: "w".into(),
            command: "claude".into(),
            state,
            path: "/".into(),
            title: String::new(),
            activity: 0,
            snoozed,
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
            down: None,
            missed: Vec::new(),
        }
    }

    fn keys(m: &Menu) -> Vec<(&'static str, bool)> {
        m.entries
            .iter()
            .filter_map(|e| match e {
                Entry::Item { key, grey, .. } => Some((*key, *grey)),
                Entry::Line => None,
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
                    Entry::Item { label, run, .. } if label == "What to do…" => Some(run.clone()),
                    _ => None,
                });
                let run = run.expect("What to do…");
                assert!(
                    run.starts_with("run-shell -C \"display-popup -E -E ")
                        && run
                            .contains("-e DANEEL_CLIENT=#{client_name} '/bin/daneel fix --popup @"),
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
        assert_eq!(super::tmux_quoted("~dev"), r#""\~dev""#);
        assert_eq!(super::tmux_quoted(r#"a"b $x\"#), r#""a\"b \$x\\""#);
        let p = super::alias_prompt(
            "/bin/daneel",
            "'#{client_name}'",
            "#{client_pid}",
            "~a,b",
            "host-a",
            "@1",
        );
        assert!(p.starts_with(r#"command-prompt -l -I "\~a,b" "#), "{p}");
        assert!(
            p.contains("DANEEL_ALIAS_IN_#{client_pid} ")
                && p.contains("DANEEL_PROMPTED=#{client_pid} "),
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
                    } if *key == "H" && !grey => Some((label.clone(), run.clone())),
                    _ => None,
                })
                .collect()
        };
        let m = super::host(&h, HostState::Online, 2, "host-b", false, &R);
        let got = words(&m);
        assert_eq!(got.len(), 1);
        assert!(
            got[0].0 == "Hide from bar" && got[0].1.contains(" hide @2 >/dev/null"),
            "{got:?}"
        );
        let m = super::host(&h, HostState::Online, 2, "host-b", true, &R);
        let got = words(&m);
        assert!(
            got[0].0 == "Show in bar" && got[0].1.contains(" show @2 >/dev/null"),
            "{got:?}"
        );
        assert!(words(&super::host(&h, HostState::Here, 2, "host-b", false, &R)).is_empty());
    }

    fn host_menu(h: &HostPanes, s: HostState) -> Menu {
        super::host(h, s, 2, h.name.as_str(), false, &R)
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
        let m = counts(&[here.clone(), there.clone()], Some("host-a"), &R);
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
            Some(("Mark all done seen (1)".into(), false)),
            "only this machine's"
        );
        assert_eq!(label(&m, "z"), Some(("Snooze all asks (1)".into(), false)));
        // all asks snoozed: the same key unsnoozes
        let snoozed = host("host-b", Health::Ok, Some(1), vec![pane(ask, 99)]);
        assert_eq!(
            label(&counts(&[snoozed], None, &R), "z"),
            Some(("Unsnooze all (1)".into(), false))
        );
        // nothing: a and x and z grey, with why
        let calm = counts(
            &[host("host-a", Health::Ok, Some(1), vec![])],
            Some("host-a"),
            &R,
        );
        assert_eq!(calm.title, "nothing needs you");
        for k in ["a", "x", "z", "N"] {
            assert!(label(&calm, k).is_some_and(|(_, g)| g), "{k}");
        }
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
            let m = counts(&hosts, None, &R);
            assert_eq!(m.title, title);
            let said = format!("{:?}", m.entries);
            for no in ["nothing waits", "none is done", "none asks"] {
                assert!(!said.contains(no), "{title}: {said}");
            }
        }
    }

    #[test]
    fn a_path_a_shell_would_misread_is_refused() {
        assert!(shell_safe("/nix/store/abc-daneel-0.1/bin/daneel"));
        for bad in [
            "/tmp/x'; rm -rf ~; '",
            "/a$b",
            "/a`b`",
            "/a\\b",
            "/a\"b",
            "/a\nb",
        ] {
            assert!(!shell_safe(bad), "{bad:?}");
        }
    }

    /// What reaches tmux: the panel's arguments in its popup, a name's # doubled in labels and titles, a greyed label after `-`, an empty
    /// label for a line, the clicked client's pane; no name in a command (the host goes as `@N`, its place on the bar).
    #[test]
    fn what_tmux_gets() {
        let h = host("host-#x", Health::Ok, Some(1), vec![]);
        let m = host_menu(&h, HostState::Online);
        let a = m.argv("client-1", "12", "%3");
        assert_eq!(&a[..4], ["display-menu", "-O", "-M", "-b"]);
        assert!(a.windows(2).any(|w| w == ["-t", "%3"]), "{a:?}");
        assert!(a.iter().any(|s| s.ends_with("host-##x — online")), "{a:?}");
        assert!(a.iter().any(|s| s == "New session on host-##x…"), "{a:?}");
        assert!(a.iter().any(|s| s == "PANEL --host @2 ##{x}"), "{a:?}");
        let off = host_menu(&h, HostState::Off).argv("client-1", "12", "%3");
        assert!(
            off.iter()
                .any(|s| s.contains("' connect @2 >/dev/null 2>&1 || :\"")),
            "{off:?}"
        );
        assert!(
            !a.iter()
                .chain(&off)
                .any(|s| s.contains("host-#") && !s.contains("host-##")),
            "a name's # doubled: {a:?}"
        );
        let ok = host("host-b", Health::Ok, Some(1), vec![]);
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
}
