//! What can be done with a pane of this machine.

use crate::line::{Popup, ShellLine, TmuxLine, drawn};
use crate::panel::{HostPanes, PaneRow, ServerId, order, queued};
use crate::prefix_keys::{Bound, Server};
use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
use daneel_proto::{MIRROR_OPTION, Pasted, SessionId};
use daneel_transport::{local_tmux, local_tmux_opened_child};
use std::fmt::Write;
use std::time::Duration;

/// The local tmux, for what a key or the panel asks (run-shell -b or a popup that this server draws: a stalled server stalls those anyway, and an
/// answer comes back as soon as it is there). 1 s was too short under load: a list-clients that missed it made `next` take the client for one
/// in no queue and start over at the first entry (measured: a stand-in tmux 1.2 s slow on list-clients gave the gate's "stayed host-b" of
/// tests/open.rs, 3.8a).
const DEADLINE: Duration = Duration::from_secs(3);
const NO_ANSWER: &str = "tmux does not answer";
/// Of the window of a tab that shows another machine's pane: which one.
pub(crate) const TARGET: &str = "@daneel_target";
/// Is this pane the view of its tab? The options of a view tab are its window's, so a pane that somebody splits off in it has them too; this is told
/// by the command that `join` starts, which tmux keeps. nix/tmux/bar.nix has the same words (tests/menus.rs holds them equal).
pub const VIEW_PANE: &str = "#{m:* view #{@daneel_host} *,#{pane_start_command}}";

/// A window's name as its tab shows it: of a view's, the other machine's, from the title its agent gives the pane (`STATE|NAME`, then maybe
/// `|INDEX FOLDER`), as bar.nix's shows and viewName read it.
pub const SHOWN_NAME: &str = "#{?#{&&:#{@daneel_host},#{&&:#{m:* view #{@daneel_host} *,#{pane_start_command}},#{m:*|*,#{pane_title}}}},#{s/^[^|]*[|]//;s/[|][0-9]* [^|]*$//:pane_title},#{window_name}}";

/// The target of the tab a client is in, while its view is there: with that ended and a pane of here left beside it, nobody there looks at the
/// other machine's pane (audit: its asks were hidden from the toasts). A tab with no target is not walked: the layout's read takes this for
/// every window (audit of view-group's fixes; not measured).
pub const SHOWN_TARGET: &str = "#{?#{@daneel_target},#{?#{P:#{?#{m:* view #{@daneel_host} *,#{pane_start_command}},1,}},#{@daneel_target},},}";

/// The view's pane of the tab for that target (`host/server/pane`), as a filter of `list-panes`.
fn view_of(target: &str) -> String {
    format!("#{{&&:#{{==:#{{{TARGET}}},{target}}},{VIEW_PANE}}}")
}

/// What the pane shows, as `tmux capture-pane -e` has it. `None`: it is gone, or that server is.
pub fn capture(config: &Config, server: i64, pane: i64) -> Option<String> {
    let args = ["display-message", "-p", "#{pid}", ";"];
    let id = format!("%{pane}");
    let show = ["capture-pane", "-p", "-e", "-t", &id];
    let out = local_tmux(config, &[&args[..], &show].concat(), DEADLINE)?;
    // The same number on another server is another pane.
    let (pid, text) = out.split_once('\n')?;
    (pid.parse() == Ok(server)).then(|| text.to_owned())
}

/// Whoever is in front of this, as tmux calls them, and the session that they are in.
///
/// In a popup tmux does not know which client runs the command, and takes another that was used last (measured on 3.7b), so whoever makes the popup says so.
struct Client {
    name: String,
    session: String,
    /// Its own size, as list-clients formats each client for itself: `display-message -c` reads another's when this one's session is not
    /// the one it finds (cmd-display-message.c; audit, tests: named_reads_the_clients_own_size).
    width: u32,
    height: u32,
}

fn client(config: &Config) -> Result<Client, &'static str> {
    let var = |k| std::env::var(k).ok().filter(|v| !v.is_empty());
    let pid = local_tmux(config, &["display-message", "-p", "#{pid}"], DEADLINE);
    let pid = pid.ok_or("there is no tmux server on this machine")?;
    // Socket, server, session.
    let tmux = var("TMUX");
    if tmux.as_deref().and_then(|t| t.rsplit(',').nth(1)) != Some(pid.trim()) {
        return Err("only from a tmux client of this machine");
    }
    let name = match (var("DANEEL_CLIENT"), var("TMUX_PANE")) {
        (Some(c), _) => c,
        // In a pane of its own: whoever looks at that.
        (None, Some(own)) => {
            let args = ["display-message", "-p", "-t", &own, "-F", "#{client_name}"];
            local_tmux(config, &args, DEADLINE).unwrap_or_default()
        }
        (None, None) => return Err("DANEEL_CLIENT is not set: whose popup is this?"),
    };
    named(config, name.trim())
}

/// The client that this is run for, its width, and what its terminal is (#{client_termname}, #{client_termtype}); `None` outside of tmux.
pub(crate) fn terminal_of(config: &Config) -> Option<(String, u32, String, String)> {
    let c = client(config).ok()?;
    // list-clients formats each client for itself (as for its size in `named`)
    let all = [
        "list-clients",
        "-F",
        "#{client_termname}\t#{client_termtype}\t#{client_name}",
    ];
    let all = local_tmux(config, &all, DEADLINE)?;
    let (name, kind) = all.lines().find_map(|l| {
        let mut f = l.splitn(3, '\t');
        let (name, kind, client) = (f.next()?, f.next()?, f.next()?);
        (client == c.name).then_some((name, kind))
    })?;
    let (name, kind) = (daneel_proto::clean(name), daneel_proto::clean(kind));
    Some((c.name, c.width, name, kind))
}

/// A client of this machine's tmux by its name.
fn named(config: &Config, name: &str) -> Result<Client, &'static str> {
    let name = name.to_owned();
    let all = [
        "list-clients",
        "-F",
        "#{session_id} #{client_width} #{client_height} #{client_name}",
    ];
    let all = local_tmux(config, &all, DEADLINE).ok_or(NO_ANSWER)?;
    for l in all.lines() {
        let mut f = l.splitn(4, ' ');
        let (Some(session), Some(w), Some(h), Some(c)) = (f.next(), f.next(), f.next(), f.next())
        else {
            continue;
        };
        if c == name {
            let (Ok(width), Ok(height)) = (w.parse(), h.parse()) else {
                return Err(NO_ANSWER);
            };
            let session = session.to_owned();
            return Ok(Client {
                name,
                session,
                width,
                height,
            });
        }
    }
    Err("that tmux client is gone")
}

/// The client of this machine that was used last (its `client_activity`), for what the service does on its own, as a desktop
/// notification's button: nobody names a client there. Not a control-mode client (nobody's terminal). Equal times: the one listed last
/// (tmux lists by creation, so the newest).
pub fn active_client(config: &Config) -> Option<String> {
    let all = local_tmux(
        config,
        &[
            "list-clients",
            "-F",
            "#{client_flags} #{client_activity} #{client_name}",
        ],
        DEADLINE,
    )?;
    active_of(&all).map(str::to_owned)
}

fn active_of(listed: &str) -> Option<&str> {
    let mut best: Option<(i64, &str)> = None;
    for l in listed.lines() {
        let mut f = l.splitn(3, ' ');
        let (Some(flags), Some(at), Some(name)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        if flags.split(',').any(|f| f == "control-mode") {
            continue;
        }
        let Ok(at) = at.parse::<i64>() else { continue };
        if best.is_none_or(|b| at >= b.0) {
            best = Some((at, name));
        }
    }
    best.map(|b| b.1)
}

/// Takes the client that the panel is in to the pane. `Err`: why not.
pub fn open(config: &Config, server: i64, pane: i64) -> Result<(), &'static str> {
    // the pane is checked before the client is looked for: the panel's messages depend on that order
    let places = pane_places(config, server, pane)?;
    go(config, &client(config)?, &places)
}

fn open_as(config: &Config, client: &Client, server: i64, pane: i64) -> Result<(), &'static str> {
    go(config, client, &pane_places(config, server, pane)?)
}

fn pane_places(config: &Config, server: i64, pane: i64) -> Result<Vec<String>, &'static str> {
    let id = format!("%{pane}");
    let pid = local_tmux(config, &["display-message", "-p", "#{pid}"], DEADLINE);
    if pid.and_then(|p| p.trim().parse().ok()) != Some(server) {
        return Err("that pane is of another tmux server");
    }
    let places = places(config, &id);
    if places.is_empty() {
        return Err("that pane is gone");
    }
    Ok(places)
}

/// Where a pane is: a session, its window, and itself. Not the sessions that somebody looks in from another machine, which are not ones to be in. A pane by
/// its id alone is for tmux in the one of its sessions that was used last, which may be one of those.
fn places(config: &Config, pane: &str) -> Vec<String> {
    let filter =
        format!("#{{&&:#{{==:#{{pane_id}},{pane}}},#{{!:#{{m:_dnl_*,#{{session_name}}}}}}}}");
    let what = "#{session_id}:#{window_id}.#{pane_id}";
    let all = local_tmux(
        config,
        &["list-panes", "-a", "-f", &filter, "-F", what],
        DEADLINE,
    );
    all.unwrap_or_default().lines().map(str::to_owned).collect()
}

/// In their own session, where it is there too.
fn go(config: &Config, client: &Client, places: &[String]) -> Result<(), &'static str> {
    let own = |p: &&String| p.split_once(':').is_some_and(|p| p.0 == client.session);
    let there = places.iter().find(own).or(places.first());
    let there = there.ok_or("that pane is gone")?;
    let args = ["switch-client", "-c", &client.name, "-t", there];
    let ok = local_tmux(config, &args, DEADLINE);
    ok.map(drop).ok_or("that pane is gone")
}

/// A pane of another machine, in a tab of the session that the panel's client is in: the one that there is for it, or a new one. `server` is
/// `<pid>-<start time>`.
pub fn join(config: &Config, host: &Host, server: &str, pane: i64) -> Result<(), &'static str> {
    join_as(config, &client(config)?, host, server, pane, false)
}

/// View only (board 45): as `join`, a view whose keys reach nothing there (the agent's `look`). A tab that there is for that pane already is gone
/// to as it is: one tab for one pane (Close view, the mirror pills and the panel's marks go by its target).
pub fn look(config: &Config, host: &Host, server: &str, pane: i64) -> Result<(), &'static str> {
    join_as(config, &client(config)?, host, server, pane, true)
}

fn join_as(
    config: &Config,
    client: &Client,
    host: &Host,
    server: &str,
    pane: i64,
    read_only: bool,
) -> Result<(), &'static str> {
    if host.streamed {
        // Its ssh holds the terminal, so the agent cannot come along on stdin (found by the two-host VM test of the dotfiles that use this).
        return Err(
            "its agent is sent along with every call: to show a pane it has to be installed there · install the agent on that host and set deliver = \"installed\"",
        );
    }
    // Nothing that another machine says goes into a tmux command: it would expand formats in it.
    let target = format!("{}/{server}/{pane}", host.name);
    let filter = view_of(&target);
    let all = [
        "list-panes",
        "-a",
        "-f",
        &filter,
        "-F",
        "#{pane_id}\t#{@daneel_view_ro}",
    ];
    let all = local_tmux(config, &all, DEADLINE).unwrap_or_default();
    if let Some(tab) = all.lines().next() {
        let (tab, ro) = tab.split_once('\t').unwrap_or((tab, ""));
        // View only never lands in a view to type into (audit): what would be typed there reaches that machine
        if read_only && ro != "1" {
            return Err("a view to type into is open for it: Enter goes to it");
        }
        return go(config, client, &places(config, tab));
    }
    let program = std::env::current_exe().map_err(|_| "cannot tell where daneel is")?;
    let program = program.to_str().ok_or("cannot tell where daneel is")?;
    // More than one word: no shell.
    let session = format!("{}:", client.session);
    let pane = pane.to_string();
    // The start command is always `daneel view HOST SERVER PANE`: every finder of a view tab goes by it (VIEW_PANE, VIEW_COMMAND, bar.nix,
    // the agent's save filter). View only is the pane's option, set in this same command, before the view asks for it (tab.rs).
    // View only also in the pane's own environment: a hook of the person's after new-window (a split, another window chosen) moves where
    // `set-option -t SESSION:` lands, never that (re-audit); tab.rs takes it first.
    let mut args = Vec::with_capacity(48);
    args.extend(["new-window", "-t", &session, "-n", &host.name, "-e"]);
    args.push(if read_only {
        "DANEEL_VIEW_RO=1"
    } else {
        "DANEEL_VIEW_RO=0"
    });
    args.extend([program, "view", &host.name, server, &pane]);
    if read_only {
        args.extend([
            ";",
            "set-option",
            "-p",
            "-t",
            &session,
            "@daneel_view_ro",
            "1",
        ]);
    }
    args.extend([
        ";",
        // The current one of that session, as the window has just become.
        "set-option",
        "-w",
        "-t",
        &session,
        MIRROR_OPTION,
        &host.name,
        ";",
        "set-option",
        "-w",
        "-t",
        &session,
        TARGET,
        &target,
        ";",
        "set-option",
        "-w",
        "-t",
        &session,
        "allow-rename",
        "off",
    ]);
    let ok = local_tmux(config, &args, DEADLINE);
    ok.map(drop).ok_or("the tab cannot be opened")
}

/// Copy as Markdown (panel item 9): a text of any length into a tmux buffer and the client's clipboard (`true`; `false`: no client, the buffer only), as `copy`, through tmux's stdin
/// (`load-buffer -w -`): a word of argv may not be 128 KiB (local.rs `tmux_input`). The text goes by a file of this user's only, removed once open.
pub fn copy_long(config: &Config, text: &[u8]) -> Result<bool, &'static str> {
    use std::io::{Seek, Write};
    use std::os::unix::fs::OpenOptionsExt;
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .filter(|d| d.is_absolute())
        .unwrap_or_else(std::env::temp_dir);
    let path = dir.join(format!(
        "daneel-copy-{}-{}",
        std::process::id(),
        daneel_proto::nonce()
    ));
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .map_err(|_| "no file to pass it through")?;
    // gone from the folder before the text is in it: a crash leaves nothing behind (audit)
    let _ = std::fs::remove_file(&path);
    f.write_all(text)
        .and_then(|()| f.rewind())
        .map_err(|_| "no file to pass it through")?;
    if let Ok(c) = client(config) {
        let mut again = f.try_clone().map_err(|_| "no file to pass it through")?;
        let to = ["load-buffer", "-w", "-t", &c.name, "-"];
        if daneel_transport::local_tmux_input(config, &to, f, DEADLINE).is_some() {
            return Ok(true);
        }
        // the client went meanwhile (tmux refuses -t then): the buffer only, as with none (audit)
        again.rewind().map_err(|_| "no file to pass it through")?;
        f = again;
    }
    daneel_transport::local_tmux_input(config, &["load-buffer", "-"], f, DEADLINE)
        .map(|_| false)
        .ok_or("tmux did not take it")
}

/// Board 29's "Copy target id": into a tmux buffer, and with it to the clipboard of the client (`set-buffer -w`, where its terminal takes
/// OSC 52). With no client to tell (a panel in a pane nobody looks at) the buffer only.
pub fn copy(config: &Config, text: &str) -> Result<(), &'static str> {
    let client = client(config).ok();
    let last = daneel_transport::last_arg(text);
    let args: &[&str] = match &client {
        Some(c) => &["set-buffer", "-w", "-t", &c.name, "--", &last],
        None => &["set-buffer", "--", &last],
    };
    local_tmux(config, args, DEADLINE)
        .map(drop)
        .ok_or("tmux did not take it")
}

/// The panes of another machine's that a tab here shows, as `host/server/pane` (their `@daneel_target`), each with whether that view is one
/// to type into (`@daneel_view_ro` is not 1, as `view` reads it), in list-panes order (`view` goes to the first): Close view is dim on the
/// others, and View only where the first is one to type into (Panel release check F3). `None`: tmux does not answer, so it is not known.
pub fn views(config: &Config) -> Option<Vec<(String, bool)>> {
    let filter = format!("#{{&&:#{{{TARGET}}},{VIEW_PANE}}}");
    let what = format!("#{{{TARGET}}}\t#{{@daneel_view_ro}}");
    let all = ["list-panes", "-a", "-f", &filter, "-F", &what];
    let all = local_tmux(config, &all, DEADLINE)?;
    Some(
        all.lines()
            .filter(|l| !l.is_empty())
            .map(|l| {
                let (target, ro) = l.split_once('\t').unwrap_or((l, ""));
                (target.to_owned(), ro != "1")
            })
            .collect(),
    )
}

/// That key runs that command in tmux's own prefix table (nix/tmux/prefix-stock.conf, a fresh 3.8a's): the whole command, so that
/// `bind n next-window -a` is the person's. The help shows the user's own keys apart from these, so that nothing collides.
pub fn tmux_default(key: &str, command: &str) -> bool {
    crate::prefix_keys::stock(key)
        .is_some_and(|s| crate::prefix_keys::same_words(s.command, command))
}

/// tmux's arguments for the panel's popup on `client`: the bar's (nix/tmux/bar.nix `popup`, which exists only there) with its colours (the
/// theme's, as menu.rs's popups have them) and its sizes, narrow client (`width` < 140): 96% × 90%; else `panel.size`. Not its `-y`, which is a
/// format for the client's own popup height. `-c`, since the service has no client of its own, and DANEEL_CLIENT for what the panel does
/// for it.
fn panel_popup(program: &str, client: &str, width: u32, size: (u8, u8)) -> Vec<String> {
    // board 48: under 80 columns a popup takes the whole width
    let (w, h) = match width {
        0..80 => (100, 90),
        80..140 => (96, 90),
        _ => size,
    };
    Popup {
        closes: true,
        wide: 80,
        height: h.into(),
        title: None,
        named: true,
        line: ShellLine::new([program, "panel"]),
    }
    .argv(client, None, w.into())
}

/// Opens the panel's popup on the client named: a desktop notification's "Open the panel". display-popup run from outside tmux waits until
/// its popup closes (measured on 3.7b, as menu.rs's display-menu): it is started and watched for 300 ms only. The tmux client that stays is
/// returned, for the caller to reap once the popup is closed.
pub fn panel_for(config: &Config, name: &str) -> Result<Option<std::process::Child>, &'static str> {
    let client = named(config, name)?;
    let program = std::env::current_exe().map_err(|_| "cannot tell where daneel is")?;
    let program = program.to_str().ok_or("cannot tell where daneel is")?;
    let width = local_tmux(
        config,
        &[
            "display-message",
            "-c",
            &client.name,
            "-p",
            "#{client_width}",
        ],
        DEADLINE,
    )
    .and_then(|w| w.trim().parse().ok())
    .unwrap_or(0);
    let args = panel_popup(program, &client.name, width, config.bar.panel_size);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    local_tmux_opened_child(config, &args, Duration::from_millis(300))
        .map_err(|_| "tmux did not take it")
}

/// The host menu's Doctor from the panel, in a popup of its own, 0.3 s later, by `run-shell -b -C -d 0.3` from the panel's program: the delay
/// lets the panel end by itself first. On 3.8a a popup asked for while the panel's is still there only retitles it (audit of Peek's panel:
/// on a loaded machine the panel's had not gone by then, and nothing opened), so the panel's is closed first (`popup_replacing`).
pub fn doctor_later(config: &Config) -> Result<(), &'static str> {
    let program = std::env::current_exe().map_err(|_| "cannot tell where daneel is")?;
    let program = program.to_str().ok_or("cannot tell where daneel is")?;
    popup_later(config, &crate::menu::doctor_popup(program))
}

/// The panel's Close… or Restart… over its chosen tabs (`act`) of the server of pid `server`: `daneel group windows ACT PID @N…` on the
/// panel's client once its popup has gone, 0.3 s later, so that the door's question opens there (it refuses where a popup is open). The door
/// asks, as for a group or `--select`. Nobody reads what that run-shell prints, and tmux shows a failing one's command line in view mode over
/// the pane, which takes the person's keys (audit): the door's refusal is told as a toast (DANEEL_TOLD), the command line prints nothing and,
/// should it fail even so, the client's status line says so.
pub fn ask_later(
    config: &Config,
    act: &str,
    server: i64,
    windows: &[u32],
) -> Result<(), &'static str> {
    let c = client(config)?;
    let program = std::env::current_exe().map_err(|_| "cannot tell where daneel is")?;
    let program = program.to_str().ok_or("cannot tell where daneel is")?;
    let line = ask_later_line(&c.name, program, act, server, windows);
    let args = ["run-shell", "-b", "-C", "-d", "0.3", &line];
    local_tmux(config, &args, DEADLINE)
        .map(drop)
        .ok_or("tmux did not take it")
}

/// `ask_later`'s command list for `run-shell -C`, on `client` (tests/bar_menu.rs runs it with a server that is not the one).
pub fn ask_later_line(
    client: &str,
    program: &str,
    act: &str,
    server: i64,
    windows: &[u32],
) -> String {
    let env = format!("DANEEL_CLIENT={client}");
    let pid = server.to_string();
    let ids: Vec<String> = windows.iter().map(|w| format!("@{w}")).collect();
    let mut words = vec![program, "group", "windows", act, &pid];
    words.extend(ids.iter().map(String::as_str));
    let words = ShellLine::env_words(&[&env, "DANEEL_TOLD=1"], &words);
    let said = format!("daneel: {act} from the panel could not ask");
    let fallback = ["tmux", "display-message", "-c", client, said.as_str()];
    TmuxLine::shell_replacing(client, &ShellLine::quiet(words, fallback))
        .as_str()
        .to_owned()
}

/// The host menu's "Settings for HOST…" from the panel: the settings popup at its hosts section, once the panel's has closed (as `doctor_later`).
pub fn settings_later(config: &Config) -> Result<(), &'static str> {
    let program = std::env::current_exe().map_err(|_| "cannot tell where daneel is")?;
    let program = program.to_str().ok_or("cannot tell where daneel is")?;
    popup_later(config, &crate::menu::settings_popup(program, "hosts"))
}

/// The host menu's "What to do…" from the panel: `daneel fix --popup @at`, once the panel's popup has closed (as `doctor_later`). `at` is the
/// host's place on the bar, from 1.
pub fn fix_later(config: &Config, at: usize) -> Result<(), &'static str> {
    let program = std::env::current_exe().map_err(|_| "cannot tell where daneel is")?;
    let program = program.to_str().ok_or("cannot tell where daneel is")?;
    popup_later(config, &crate::menu::fix_popup(program, at, Some("panel")))
}

/// Continue here's session, its folder checked and its lease free: what `continue_open` opens.
#[derive(Debug)]
pub struct Continued {
    id: SessionId,
    /// The sync command the lease was asked of: the tab runs that one.
    sync: String,
    real: std::path::PathBuf,
    /// The group the panel's row has (a view tab here's where one shows it, else its own machine's, snapshot4), by the name rule: the tab here
    /// opens in it.
    group: Option<String>,
}

/// The group a continued tab takes: the one the row says its tab has on the other machine, only a name the bar's rule takes (group.rs
/// name_ok); none, or a name refused, opens it in no group, as before groups followed a continue.
fn continue_group(said: Option<&str>) -> Option<String> {
    said.filter(|g| crate::group::name_ok(g)).map(str::to_owned)
}

/// The other machine's folder as it is here now: there, in the home or a new root, and itself (not what a link leads to).
pub(crate) fn continue_folder(
    config: &Config,
    path: &str,
) -> Result<std::path::PathBuf, std::borrow::Cow<'static, str>> {
    // the other machine's absolute folder, never a `~` of it read with this login's home (tmux reports no `~` path: such a word is forged)
    if !path.starts_with('/') {
        return Err("that folder is not an absolute path".into());
    }
    let home = std::env::var("HOME").ok();
    let roots = config
        .hosts
        .iter()
        .find(|h| h.local)
        .map_or(&[][..], |h| h.new_roots.as_slice());
    let real =
        crate::folder::check(path, "continue", home.as_deref(), roots).map_err(|r| match r {
            crate::folder::Refused::NoFolder => "that folder does not exist here",
            crate::folder::Refused::OutsideHome | crate::folder::Refused::NoAccess => {
                "that folder is not in this login's home or a new root"
            }
            crate::folder::Refused::NoHome => "this login has no home",
            _ => "that folder is refused",
        })?;
    // the same path, not one a link here leads to: the session belongs to that folder (the plan)
    if real.to_str() != Some(path) {
        return Err("that folder is a link here, not the same path".into());
    }
    Ok(real)
}

/// Continue here, first half: the folder checked as the agent's new checks one (folder.rs), then the lease asked (its refusal is the panel's to
/// say, and no tab opens). Takes up to continue_here's deadline and changes nothing: the panel runs it on a thread. `host`: where the session
/// ended or runs; one of `sync = false` is refused before anything is run. `group`: the row's (groups.md §2: the group follows the conversation;
/// a view tab here's where one shows it, else that machine's word); nothing is asked of that machine for it.
pub fn continue_ask(
    config: &Config,
    host: &str,
    id: &SessionId,
    path: &str,
    group: Option<&str>,
) -> Result<Continued, std::borrow::Cow<'static, str>> {
    let sync = config
        .sync_command
        .as_deref()
        .ok_or("continuing is off: set sync.command")?;
    if config.hosts.iter().any(|h| h.name == host && !h.sync) {
        return Err(daneel_i18n::rowmenu::NO_SYNC_THERE
            .fill(&[&host])
            .to_string()
            .into());
    }
    let real = continue_folder(config, path)?;
    crate::continue_here::ask(sync, id)?;
    Ok(Continued {
        id: *id,
        sync: sync.to_owned(),
        real,
        group: continue_group(group),
    })
}

/// Continue here, second half: one tmux call opens the tab whose program is the strict wrap, in the same folder here.
pub fn continue_open(
    config: &Config,
    asked: &Continued,
) -> Result<(), std::borrow::Cow<'static, str>> {
    // again: the lease took up to 10 s, and the folder may be another by now, or the roots
    let path = asked
        .real
        .to_str()
        .ok_or("that folder's name is not UTF-8 here")?;
    continue_folder(config, path)?;
    let c = client(config)?;
    let argv = crate::folder::tab_argv(
        &c.session,
        &asked.real,
        "continue",
        &asked.sync,
        &asked.id,
        &crate::continue_here::tab_end(),
    )
    .ok_or("that folder's name is not UTF-8 here")?;
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    let pane = local_tmux(config, &args, DEADLINE).ok_or("tmux did not open the tab")?;
    if let Some(name) = &asked.group {
        continue_in_group(config, &c.name, pane.trim(), name, "continue");
    }
    Ok(())
}

/// The client this runs for (DANEEL_CLIENT, else whoever looks at `$TMUX_PANE`) and its session: Move's child opens its tab there and tells
/// it what it does, after the panel has gone.
pub(crate) fn client_session(config: &Config) -> Result<(String, String), &'static str> {
    let c = client(config)?;
    Ok((c.name, c.session))
}

/// Move here's tab: Continue here's (the folder checked again, one tmux call, the strict wrap as its program and its end in words), in the
/// session the panel's client had (its client may be gone by now), named as host-b's tab where name_ok takes it, then into its group. The
/// pane, `%N`.
pub(crate) fn move_open(
    config: &Config,
    sync: &str,
    plan: &crate::move_here::Plan,
) -> Result<String, crate::move_here::NoTab> {
    use crate::move_here::NoTab;
    let real = continue_folder(config, &plan.path).map_err(NoTab::None)?;
    let argv = crate::folder::tab_argv(
        &plan.session,
        &real,
        &crate::move_here::tab_name(&plan.name),
        sync,
        &plan.id,
        &crate::continue_here::tab_end(),
    )
    .ok_or(NoTab::None("that folder's name is not UTF-8 here".into()))?;
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    let pane = opened_pane(daneel_transport::local_tmux_finished(
        config, &args, DEADLINE,
    ))?;
    if let Some(name) = plan.group.as_deref().filter(|g| crate::group::name_ok(g)) {
        continue_in_group(config, &plan.client, &pane, name, "move");
    }
    Ok(pane)
}

/// The pane of `tab_argv`'s call. new-window comes first in it and says its pane at once: a pane said is open whatever failed after it, and a tmux
/// that failed without one opened nothing. One that was not done in time still opens it once it goes on (local.rs `tmux`).
fn opened_pane(
    ran: Result<daneel_transport::Finished, daneel_transport::RunError>,
) -> Result<String, crate::move_here::NoTab> {
    use crate::move_here::NoTab;
    use daneel_transport::RunError;
    let f = match ran {
        Ok(f) => f,
        Err(RunError::Spawn(e)) => return Err(NoTab::None(format!("tmux: {e}").into())),
        Err(RunError::Timeout) => {
            return Err(NoTab::Unsure("tmux here did not answer in time".into()));
        }
        Err(_) => return Err(NoTab::Unsure("tmux's answer could not be read".into())),
    };
    let said = String::from_utf8_lossy(&f.stdout);
    let pane = said.trim();
    if pane.starts_with('%') {
        Ok(pane.to_owned())
    } else if f.status.success() {
        Err(NoTab::Unsure("tmux did not say which tab it opened".into()))
    } else {
        Err(NoTab::None("tmux refused to open the tab".into()))
    }
}

/// Fork here: a new conversation from that session's, in a new tab on this machine, whatever the parent is (closed, open here or open on
/// another machine): one tmux call opens the tab whose program is the sync program's wrap asked for a fork (folder.rs fork_argv: the parent's
/// lease is never asked nor taken, so nothing is asked of the hub first), in the parent's folder by Continue here's rules, in the group its
/// tab has on its own machine (`group`, the row's or the ended entry's). `host`: where the session ended or runs; refused when it or this
/// machine has `sync = false`.
pub fn fork_open(
    config: &Config,
    host: &str,
    id: &SessionId,
    path: &str,
    group: Option<&str>,
) -> Result<(), std::borrow::Cow<'static, str>> {
    let sync = config
        .sync_command
        .as_deref()
        .ok_or("forking is off: set sync.command")?;
    // the session's host of sync = false (its transcript never reaches the hub), or this machine's (the fork's program does not run here)
    let unsynced = |h: &&Host| !h.sync;
    if let Some(h) = config
        .hosts
        .iter()
        .filter(unsynced)
        .find(|h| h.name == host)
        .or_else(|| config.hosts.iter().filter(unsynced).find(|h| h.local))
    {
        return Err(daneel_i18n::rowmenu::NO_SYNC_THERE
            .fill(&[&h.name])
            .to_string()
            .into());
    }
    let real = continue_folder(config, path)?;
    let c = client(config)?;
    let argv = crate::folder::fork_argv(
        &c.session,
        &real,
        sync,
        id,
        crate::continue_here::fork_end(),
    )
    .ok_or("that folder's name is not UTF-8 here")?;
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    let pane = local_tmux(config, &args, DEADLINE).ok_or("tmux did not open the tab")?;
    if let Some(name) = continue_group(group) {
        continue_in_group(config, &c.name, pane.trim(), &name, "fork");
    }
    Ok(())
}

/// The continued tab put in its conversation's group, as `daneel group set` puts one (the option, and the tab moved next to its group's
/// tabs), through this machine's tmux only. The tab is open whatever this does: a failure is told to the client (a refused part of the list
/// may have left the option set, the move not done); a tab already gone (the wrap ended at once, well) has nothing to put anywhere.
fn continue_in_group(config: &Config, client: &str, pane: &str, name: &str, subject: &str) {
    let window = [
        "display-message",
        "-p",
        "-t",
        pane,
        "#{session_id}:#{window_id}",
    ];
    let Some(window) = local_tmux(config, &window, DEADLINE) else {
        return;
    };
    let Err(e) = crate::group::set(config, name, &[window.trim()]) else {
        return;
    };
    // PaneGone is both "that window is gone" and "tmux refused part of it" (group.rs tmux): the pane asked again tells them apart
    let there = || {
        local_tmux(
            config,
            &["display-message", "-p", "-t", pane, "#{pane_id}"],
            DEADLINE,
        )
        .is_some()
    };
    if group_failure_told(e.code, there) {
        tell(
            config,
            client,
            crate::toast::Kind::Failure,
            subject,
            // the English, as every answer here: `tell` draws it in ui.lang (daneel-i18n own.rs, looked up by its head)
            &format!("the tab is open, but not in the group {name}"),
        );
    }
}

/// Whether a failed group step is told: always, but where the window is gone (`PaneGone` and the pane no longer there), which is a tab that
/// closed itself, not a failure.
fn group_failure_told(code: Code, there: impl FnOnce() -> bool) -> bool {
    code != Code::PaneGone || there()
}

/// Peek (board 45): `daneel peek` in a popup of the panel's client, once the panel is gone (one popup a client); `title` plain text, the
/// keys after it. At least 40×10 or none: a window of an agent is not to be read smaller.
pub fn peek_later(
    config: &Config,
    host: &Host,
    server: &str,
    pane: i64,
    title: &str,
) -> Result<(), &'static str> {
    let client = client(config)?;
    let (w, h) = (client.width, client.height);
    if !fits_a_peek(w, h) {
        return Err("too small for a peek: 40×10 at least");
    }
    let program = std::env::current_exe().map_err(|_| "cannot tell where daneel is")?;
    let program = program.to_str().ok_or("cannot tell where daneel is")?;
    let popup = crate::menu::peek_popup(program, &host.name, server, pane, title, host.local, w);
    popup_on_later(config, &popup, &client.name, w)
}

/// Send a file's popup (`daneel send-file --popup`) on the client this runs for, once the panel's popup or the tab menu is gone (one popup a
/// client); `title` plain text. At least 30×8 or none: the line that says what would be sent is not to be cut.
pub fn send_later(
    config: &Config,
    host: &Host,
    server: &str,
    pane: i64,
    title: &str,
) -> Result<(), &'static str> {
    let client = client(config)?;
    let (w, h) = (client.width, client.height);
    let wide = if w < 80 { w } else { w * 80 / 100 };
    if wide < 30 || h * 60 / 100 < 8 {
        return Err("too small to send a file from: 30×8 at least");
    }
    let program = std::env::current_exe().map_err(|_| "cannot tell where daneel is")?;
    let program = program.to_str().ok_or("cannot tell where daneel is")?;
    let popup = crate::menu::send_popup(program, &host.name, server, pane, title, w);
    popup_on_later(config, &popup, &client.name, w)
}

/// The tab menu's Send a file…: its popup for what that tab shows (`tab_pane`: a view's pane of another machine, or this machine's pane of
/// the tab), on the client that chose it, named as the tab is here.
pub fn send_tab(config: &Config, window: &str) -> Result<(), &'static str> {
    let (host, server, pane) = tab_pane(config, window)?;
    let found = config.enabled_hosts().find(|h| h.name == host);
    let found = found.ok_or("that machine is not in this configuration")?;
    send_later(
        config,
        found,
        &server,
        pane.into(),
        &send_title(config, &host, window)?,
    )
}

/// Send a file's title: `send a file to HOST N name`, the tab named as its pill names it (a view's: the other machine's window).
pub fn send_title(config: &Config, host: &str, window: &str) -> Result<String, &'static str> {
    let named = format!("#{{window_index}} {SHOWN_NAME}");
    let named = ["display-message", "-p", "-t", window, &named];
    let named = local_tmux(config, &named, DEADLINE).ok_or(NO_ANSWER)?;
    Ok(format!(
        "{}{}",
        daneel_i18n::menus::SEND_TITLE.fill(&[&host]),
        named.trim_end_matches('\n')
    ))
}

/// The tab that the client this runs for is on (`@N`): the palette's Send a file… is for it. By the client's session, whose current window
/// is the one the client shows (display-message -c alone judges in the session used last: `place`).
pub fn current_tab(config: &Config) -> Result<String, &'static str> {
    let c = client(config)?;
    let args = ["display-message", "-p", "-t", &c.session, "#{window_id}"];
    let w = local_tmux(config, &args, DEADLINE).ok_or(NO_ANSWER)?;
    let w = w.trim_end_matches('\n');
    if w.starts_with('@') {
        Ok(w.to_owned())
    } else {
        Err("that client is on no tab")
    }
}

/// The name a file gets on another machine (daneel_transport::send::put_name), for the popup's line before it is sent.
pub fn put_name(own: &str) -> String {
    daneel_transport::send::put_name(own)
}

/// Whether a client of that size has room for Peek's popup: 40×10 with its border, sized as Popup::command does it (all of a client under 80
/// columns, else 80 %; 80 % of its height).
fn fits_a_peek(width: u32, height: u32) -> bool {
    let w = if width < 80 { width } else { width * 80 / 100 };
    w >= 40 && height * 80 / 100 >= 10
}

fn popup_later(config: &Config, popup: &Popup) -> Result<(), &'static str> {
    let client = client(config)?;
    popup_on_later(config, popup, &client.name, client.width)
}

/// On `client`, of `columns`, as it is now: the popup's width is the client's own (a format would be read for the most recently active one).
fn popup_on_later(
    config: &Config,
    popup: &Popup,
    client: &str,
    columns: u32,
) -> Result<(), &'static str> {
    let popup = TmuxLine::popup_replacing(popup, client, columns);
    let args = ["run-shell", "-b", "-C", "-d", "0.3", popup.as_str()];
    local_tmux(config, &args, DEADLINE)
        .map(drop)
        .ok_or("tmux did not take it")
}

/// What names a client in DANEEL_HIDDEN: its pid and when it was made, so that a later client with the same pid is not taken for it
/// (audit D4e-2: records stay until the next change; measured on 3.7b and 3.8a, e.g. `3016606.1797178778`).
/// A macro, so that concat! builds each format with it at compile time.
#[macro_export]
macro_rules! client_key {
    () => {
        "#{client_pid}.#{client_created}"
    };
}

/// The hosts a client hides, in DANEEL_HIDDEN's `␞KEY HOST␞` records (client_key!): one a pair, so the bar tests one with a glob,
/// #{m:*␞KEY HOST␞*,#{DANEEL_HIDDEN}} (exact for this client and host: names are [a-z0-9-], a key digits and a dot; a glob is ≈ 3 µs in a
/// #{W:} loop, a regex ≈ 13: bar.nix).
pub fn hidden_in<'a>(records: &'a str, pid: &'a str) -> impl Iterator<Item = &'a str> {
    records
        .split('␞')
        .filter_map(move |r| r.split_once(' ').filter(|(p, _)| *p == pid).map(|(_, h)| h))
}

/// DANEEL_HIDDEN after `pid` hides (`on`) or shows `host`: the records of clients still attached (`live`); a host once.
pub fn hidden_after(records: &str, live: &[&str], pid: &str, host: &str, on: bool) -> String {
    let mut out = String::from("␞");
    for r in records.split('␞') {
        if let Some((p, h)) = r.split_once(' ')
            && live.contains(&p)
            && !(p == pid && h == host)
            && !out.contains(&format!("␞{r}␞"))
        {
            out.push_str(r);
            out.push('␞');
        }
    }
    if on {
        out.push_str(pid);
        out.push(' ');
        out.push_str(host);
        out.push('␞');
    }
    out
}

/// Board 27's "Hide from bar" (`on`) and "Show in bar": for this client only, while it is attached (its pid names its record; records of
/// clients gone are dropped at the next change). Not saved: a client that attaches again shows every host. The bar's formats test a
/// record with a glob (`hidden_in`; measured on 3.7b and 3.8a: another client's record or host does not match, also in #{E:} and #{W:}).
pub fn hide(config: &Config, host: &str, on: bool) -> Result<(), &'static str> {
    let c = client(config)?;
    let got = local_tmux(
        config,
        &[
            "list-clients",
            "-F",
            concat!(client_key!(), " #{client_name}"),
            ";",
            "display-message",
            "-p",
            "H#{DANEEL_HIDDEN}",
        ],
        DEADLINE,
    )
    .ok_or("tmux did not answer")?;
    let mut live = Vec::new();
    let (mut pid, mut records) = (None, "");
    for l in got.lines() {
        if let Some(r) = l.strip_prefix('H') {
            records = r;
        } else if let Some((p, name)) = l.split_once(' ') {
            live.push(p);
            if name == c.name {
                pid = Some(p);
            }
        }
    }
    let pid = pid.ok_or("that tmux client is gone")?;
    // read, then written: two clients that change theirs at the same moment may lose one change (accepted: a click again mends it)
    let after = hidden_after(records, &live, pid, host, on);
    local_tmux(
        config,
        &[
            "set-environment",
            "-gh",
            "DANEEL_HIDDEN",
            &after,
            ";",
            "refresh-client",
            "-S",
            "-t",
            &c.name,
            // a view shown again takes its room again: no hook fires on a set-environment. Only where Daneel's bar set @daneel_rows, its
            // layout script (bar.nix); if-shell's command and run-shell expand it (measured on 3.8a)
            ";",
            "if-shell",
            "-F",
            "#{@daneel_rows}",
            "run-shell -b \"#{@daneel_rows}\"",
        ],
        DEADLINE,
    )
    .map(drop)
    .ok_or("tmux did not take it")
}

/// The hosts this client hides from its bar (`hide`); `None`: tmux did not say.
pub fn hidden(config: &Config) -> Option<Vec<String>> {
    let c = client(config).ok()?;
    let got = local_tmux(
        config,
        &[
            "display-message",
            "-p",
            "-c",
            &c.name,
            concat!(client_key!(), "\t#{DANEEL_HIDDEN}"),
        ],
        DEADLINE,
    )?;
    let (pid, records) = got.trim_end_matches('\n').split_once('\t')?;
    Some(hidden_in(records, pid).map(str::to_owned).collect())
}

/// What tmux's prompt for an alias left in DANEEL_ALIAS_IN_<the client's pid> (`menu::alias_prompt`), taken out: one prompt, one alias.
pub fn prompted(config: &Config, pid: &str) -> Option<String> {
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let var = format!("DANEEL_ALIAS_IN_{pid}");
    let got = local_tmux(
        config,
        &[
            "show-environment",
            "-gh",
            &var,
            ";",
            "set-environment",
            "-gu",
            &var,
        ],
        DEADLINE,
    )?;
    got.trim_end_matches('\n')
        .strip_prefix(&format!("{var}="))
        .map(str::to_owned)
}

/// The panel's "Rename (alias)…": tmux's prompt for it on this client, once the panel's popup has gone (as `doctor_later`: a prompt under a
/// popup would get no keys). `label`: what is shown for the host now.
pub fn alias_later(config: &Config, host: &str, label: &str) -> Result<(), &'static str> {
    let client = client(config)?;
    let program = std::env::current_exe().map_err(|_| "cannot tell where daneel is")?;
    let program = program.to_str().ok_or("cannot tell where daneel is")?;
    let pid = local_tmux(
        config,
        &["display-message", "-p", "-c", &client.name, "#{client_pid}"],
        DEADLINE,
    )
    .ok_or("that tmux client is gone")?;
    let pid = pid.trim();
    let prompt = crate::menu::alias_prompt(program, Some((&client.name, pid)), label, host, host);
    let args = ["run-shell", "-b", "-C", "-d", "0.3", prompt.as_str()];
    local_tmux(config, &args, DEADLINE)
        .map(drop)
        .ok_or("tmux did not take it")
}

/// What a tab was before `rename`, for the panel's undo (item 14): its name as rename-window takes it back, the window's own
/// automatic-rename (`None`: it had none, the session's held), and the window and the name that rename left, which must still be so for
/// undo (audit: the pane may have moved to another window, or the tab been renamed since). Measured on 3.8a: rename-window sets the window's
/// own automatic-rename off, and unsetting it gives the name back to tmux; show-options -w -t %N shows the window's own value only, empty
/// when it is inherited.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Was {
    pub name: String,
    pub auto: Option<bool>,
    pub window: String,
    pub left: String,
}

/// Board 29's "Rename…": the tab of this machine's pane, if it is still of the server with that number (it may have started anew while
/// the name was typed, and its pane numbers with it). What it was, for undo.
pub fn rename(config: &Config, server: i64, pane: i64, name: &str) -> Result<Was, &'static str> {
    let id = format!("%{pane}");
    let (old, auto) = window_was(config, server, &id)?;
    // `--`: a name may begin with a minus.
    let name = daneel_transport::literal(name);
    let args = [
        "rename-window",
        "-t",
        &id,
        "--",
        &name,
        ";",
        "display-message",
        "-p",
        "-t",
        &id,
        "#{window_id}\t#{window_name}",
    ];
    let out = local_tmux(config, &args, DEADLINE).ok_or("that pane is gone")?;
    let (window, left) = out
        .strip_suffix('\n')
        .unwrap_or(&out)
        .split_once('\t')
        .ok_or("that pane is gone")?;
    Ok(Was {
        name: old,
        auto,
        window: window.to_owned(),
        left: left.to_owned(),
    })
}

/// Item 14: the tab back to what `rename` found, if that pane is still in that window of the server with that number and the tab has the
/// name rename left (else it says why). Whether tmux names it now (the window's automatic-rename as it holds, for the words).
pub fn rename_back(
    config: &Config,
    server: i64,
    pane: i64,
    was: &Was,
) -> Result<bool, &'static str> {
    let id = format!("%{pane}");
    let look = [
        "display-message",
        "-p",
        "-t",
        &id,
        "#{pid}\t#{pane_id}\t#{window_id}\t#{window_name}",
    ];
    let out = local_tmux(config, &look, DEADLINE).ok_or("that pane is gone")?;
    let mut it = out.strip_suffix('\n').unwrap_or(&out).splitn(4, '\t');
    let (pid, pane_id, window, name) = (it.next(), it.next(), it.next(), it.next());
    if pid.and_then(|p| p.parse().ok()) != Some(server) || pane_id != Some(id.as_str()) {
        return Err("that pane is gone");
    }
    if window != Some(was.window.as_str()) || name != Some(was.left.as_str()) {
        return Err("its tab has changed since: left as it is");
    }
    let name = daneel_transport::literal(&was.name);
    let w = was.window.as_str();
    let mut args = vec!["rename-window", "-t", w, "--", &name];
    // after rename-window, which sets it off: the window's own value as it was
    match was.auto {
        None => args.extend([";", "set-option", "-w", "-u", "-t", w, "automatic-rename"]),
        Some(true) => args.extend([";", "set-option", "-w", "-t", w, "automatic-rename", "on"]),
        Some(false) => {}
    }
    args.extend([";", "display-message", "-p", "-t", w, "#{automatic-rename}"]);
    let out = local_tmux(config, &args, DEADLINE).ok_or("that pane is gone")?;
    Ok(out.trim() == "1")
}

/// The tab's name and its own automatic-rename, if the pane is there on the server with that number. Measured on 3.8a: display-message -t
/// of a pane that is gone does not fail (it printed the server's pid and an empty pane_id), so the id it prints is compared; show-options -t
/// of one fails.
fn window_was(
    config: &Config,
    server: i64,
    id: &str,
) -> Result<(String, Option<bool>), &'static str> {
    let args = [
        "display-message",
        "-p",
        "-t",
        id,
        "#{pid}\t#{pane_id}\t#{window_name}",
        ";",
        "show-options",
        "-w",
        "-t",
        id,
        "automatic-rename",
    ];
    let out = local_tmux(config, &args, DEADLINE).ok_or("that pane is gone")?;
    parse_was(&out, server, id).ok_or("that pane is gone")
}

/// `PID\tPANE\tNAME` and, when the window has one of its own, `automatic-rename on|off` on the last line (a name may not hold a tab or any
/// control character: rename-window refuses them, measured on 3.8a). The name as rename-window takes it back: tmux shows a `\` of a name as
/// `\\` (measured on 3.8a: `a\b` reads `a\\b`).
fn parse_was(out: &str, server: i64, id: &str) -> Option<(String, Option<bool>)> {
    let out = out.strip_suffix('\n').unwrap_or(out);
    let (head, auto) = match out.rsplit_once('\n') {
        Some((head, "automatic-rename on")) => (head, Some(true)),
        Some((head, "automatic-rename off")) => (head, Some(false)),
        _ => (out, None),
    };
    let mut parts = head.splitn(3, '\t');
    let (pid, pane, name) = (parts.next()?, parts.next()?, parts.next()?);
    if pid.parse() != Ok(server) || pane != id {
        return None;
    }
    let mut taken = String::with_capacity(name.len());
    let mut chars = name.chars();
    while let Some(c) = chars.next() {
        taken.push(if c == '\\' {
            chars.next().unwrap_or(c)
        } else {
            c
        });
    }
    Some((taken, auto))
}

/// The agent's `close` over the user's own login, before the pane here goes: a new connection, as views have no master to share.
const CLOSE_DEADLINE: std::time::Duration = std::time::Duration::from_secs(5);

/// The tab menu's View only and Type into it (board 45): the view in that pane here again in that mode. The mode (its option: nothing more
/// where that fails) and its client there ending as Close view's does (audit: `respawn-pane -k` of a live view hung up its ssh, and a
/// hangup lets the user's client-detached run now and then), then the pane starts again with the mode in its environment (tab.rs reads both;
/// respawn-pane -k -e reruns its start command so, measured on 3.8a). Says which way the view there ended.
pub fn view_mode(
    config: &Config,
    here: &str,
    read_only: bool,
) -> Result<&'static str, &'static str> {
    let (host, server, _) = view_here(config, here)?;
    let set: &[&str] = if read_only {
        &["set-option", "-p", "-t", here, "@daneel_view_ro", "1"]
    } else {
        &["set-option", "-p", "-u", "-t", here, "@daneel_view_ro"]
    };
    // The header says View only from the option: set once the client there that takes keys has ended, never while it still does (re-review:
    // up to CLOSE_DEADLINE with VIEW ONLY over a view that typed); Type into it unsets it first, so that no moment claims more than it is.
    if !read_only {
        local_tmux(config, set, DEADLINE).ok_or("that pane is gone")?;
    }
    let how = end_there(config, &host, &server, here);
    if read_only {
        local_tmux(config, set, DEADLINE).ok_or("that pane is gone")?;
    }
    let word = if read_only {
        "DANEEL_VIEW_RO=1"
    } else {
        "DANEEL_VIEW_RO=0"
    };
    local_tmux(
        config,
        &["respawn-pane", "-k", "-e", word, "-t", here],
        DEADLINE,
    )
    .ok_or("that pane is gone")?;
    Ok(how)
}

/// The host, server and window of the view in that pane here, from its tab's `@daneel_target` (host/server/pane).
fn view_here(config: &Config, here: &str) -> Result<(String, String, String), &'static str> {
    let t = local_tmux(
        config,
        &[
            "display-message",
            "-p",
            "-t",
            here,
            "#{@daneel_target}\t#{window_id}",
        ],
        DEADLINE,
    )
    .ok_or("that pane is gone")?;
    let (target, window) = t.trim().split_once('\t').ok_or("it is no view")?;
    let mut parts = target.splitn(3, '/');
    let (Some(host), Some(server), Some(_)) = (parts.next(), parts.next(), parts.next()) else {
        return Err("it is no view");
    };
    Ok((host.to_owned(), server.to_owned(), window.to_owned()))
}

/// The tab menu's Close view (R1b): the view in that very pane here (audit: by its target alone, another view of the same pane was closed),
/// by the host and server its tab keeps (`@daneel_target`, host/server/pane).
pub fn close_view_pane(config: &Config, here: &str) -> Result<&'static str, &'static str> {
    let (host, server, window) = view_here(config, here)?;
    close_pane(config, &host, &server, here, &window)
}

/// Board 29's "Close view": the pane here that shows that one of another machine's (as `join` finds it), and its tab where it is
/// alone in it. What somebody split off beside it stays, and the tab is one of here then (pane.nix `unview`). Says which way it closed.
pub fn close_view(
    config: &Config,
    host: &str,
    server: &str,
    pane: i64,
) -> Result<&'static str, &'static str> {
    let target = format!("{host}/{server}/{pane}");
    let filter = view_of(&target);
    let what = "#{pane_id} #{window_id}";
    let all = ["list-panes", "-a", "-f", &filter, "-F", what];
    let all = local_tmux(config, &all, DEADLINE).ok_or("tmux does not answer")?;
    let first = all.lines().next().and_then(|l| l.split_once(' '));
    let (view, window) = first.ok_or("not open here")?;
    close_pane(config, host, server, view, window)
}

fn close_pane(
    config: &Config,
    host: &str,
    server: &str,
    view: &str,
    window: &str,
) -> Result<&'static str, &'static str> {
    let how = end_there(config, host, server, view);
    local_tmux(config, &["kill-pane", "-t", view], DEADLINE).ok_or("that tab is gone")?;
    // Daneel's tmux lines do this with a hook; where they are not loaded, or are an older one's, what is left would be in no list. The tab is
    // gone where the view was alone in it: nothing to say.
    let over = format!("#{{&&:#{{{MIRROR_OPTION}}},#{{!:#{{P:#{{?{VIEW_PANE},1,}}}}}}}}");
    let over = local_tmux(
        config,
        &["display-message", "-p", "-t", window, &over],
        DEADLINE,
    );
    if over.is_some_and(|o| o.trim() == "1") {
        let unset = ["set-option", "-w", "-u", "-t", window];
        let options = [MIRROR_OPTION, TARGET, "allow-rename"].map(|o| [&unset[..], &[o]].concat());
        let _ = local_tmux(config, &options.join(&";"), DEADLINE);
    }
    Ok(how)
}

/// The view's client there ends outright (the agent's `close`); what it says of how.
fn end_there(config: &Config, host: &str, server: &str, view: &str) -> &'static str {
    // R1b: first the agent there ends the view's client outright, as a hangup (the pane killed) lets the user's client-detached run now and then,
    // and a save hooked there with it. An agent of before, a host that does not answer, a refusal, a view named as before or one that has ended
    // already (its title `off|`, not asked: the panel would wait for nothing): closed by that hangup, and a hook of the user's may run then.
    let seen = local_tmux(
        config,
        &[
            "display-message",
            "-p",
            "-t",
            view,
            "#{@daneel_view_session}\t#{pane_title}",
        ],
        DEADLINE,
    )
    .unwrap_or_default();
    let (named, title) = seen
        .trim_end_matches('\n')
        .split_once('\t')
        .unwrap_or(("", ""));
    let named = Some(named).filter(|n| {
        !title.starts_with("off|")
            && n.strip_prefix("_dnl_")
                .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
    });
    match (named, config.enabled_hosts().find(|h| h.name == host)) {
        (Some(name), Some(h))
            if daneel_transport::close_view(config, h, server, name, CLOSE_DEADLINE).is_ok() =>
        {
            "the view is closed"
        }
        _ => "the view is closed by a hangup: a hook of yours may have run there",
    }
}

/// Item 14: one that `seen` marked is done again, only if it is as seen left it: on the server with that number, its @claude idle (or unset,
/// as a seen of before left it), and the same command in front (audit: an agent that ends unsets @claude too, and a shell would read done).
pub fn unseen(config: &Config, server: i64, pane: i64, command: &str) -> Result<(), &'static str> {
    let id = format!("%{pane}");
    let look = [
        "display-message",
        "-p",
        "-t",
        &id,
        "#{pid}\t#{pane_id}\t#{@claude}\t#{pane_current_command}",
    ];
    let out = local_tmux(config, &look, DEADLINE).ok_or("that pane is gone")?;
    let out = out.strip_suffix('\n').unwrap_or(&out);
    if !out.starts_with(&format!("{server}\t{id}\t")) {
        return Err("that pane is gone");
    }
    if out != format!("{server}\t{id}\t\t{command}")
        && out != format!("{server}\t{id}\tidle\t{command}")
    {
        return Err("it has changed since: left as it is");
    }
    unseen_set(config, server, &id, command)
}

/// `unseen`'s set: looked at again where it is set, the pane id in the condition too, as display-message and if-shell -F of a pane that is
/// gone do not fail (measured on 3.8a); the command too, cleaned as the paste's fields are (an agent that ended between the two calls left a
/// shell there, which was marked done); and the set says it was done, as if-shell's false branch is silent (hunt: a pane gone busy between
/// the two calls was said undone, and stayed busy).
fn unseen_set(config: &Config, server: i64, id: &str, command: &str) -> Result<(), &'static str> {
    let cmd: String = command
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let is = format!(
        "#{{&&:#{{==:#{{pid}},{server}}},#{{&&:#{{==:#{{pane_id}},{id}}},#{{&&:#{{==:#{{s/[^A-Za-z0-9._+-]/_/:pane_current_command}},{cmd}}},#{{||:#{{==:#{{@claude}},}},#{{==:#{{@claude}},idle}}}}}}}}}}"
    );
    let set = format!("set-option -p -t {id} @claude done ; display-message -p UNSEEN-SET");
    let args = ["if-shell", "-F", "-t", id, &is, &set];
    match local_tmux(config, &args, DEADLINE) {
        None => Err("that pane is gone"),
        Some(o) if o.lines().any(|l| l == "UNSEEN-SET") => Ok(()),
        Some(_) => Err("it has changed since: left as it is"),
    }
}

/// The paste on this machine: TEXT into the prompt of the pane, never sent (the person's own Enter sends it), only on the server SERVER
/// (`pid-start_time`) and only where the pane is open (not dead, its input not off), runs an agent (claude or opencode by its name, or bwrap
/// with a conversation id: bwrap runs anything; a shell has bracketed paste too), has bracketed paste on and its @claude is idle, done or wait (at its prompt: the hook's idle_prompt). One
/// tmux call loads the text from stdin into a buffer of its own, checks, and pastes it or drops it, so nothing can change between the check
/// and the paste (measured on 3.8a: load-buffer from stdin is done before the if-shell after it, 16 KiB 10 of 10; a gone pane takes the
/// else branch when its id is in the condition; a dead pane keeps its bracket_paste_flag, and paste-buffer into it fails and leaves the
/// buffer). The text goes by a file in memory, never in argv; whatever else comes of the call, the buffer is deleted. After a timeout the
/// text may still be pasted (a frozen server does what it was asked once it goes on: measured on 3.7b), and the error says so.
/// A pane whose `@daneel_roles` holds a role that holds (`%STAMP!NAME`, roles.rs `pane_value`; a name never holds `%`): the agent's `HELD` too.
#[macro_export]
#[doc(hidden)]
macro_rules! own_held {
    () => {
        "#{m/r:%[0-9]+!,#{@daneel_roles}}"
    };
}

pub fn paste(config: &Config, server: &str, pane: u32, text: &str) -> Result<Pasted, Error> {
    daneel_proto::paste_text_ok(text).map_err(|m| Error::new(Code::Usage, m))?;
    if server.is_empty() || !server.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Err(Error::new(Code::Usage, "that is not a tmux server's id"));
    }
    let id = format!("%{pane}");
    let k = daneel_proto::nonce();
    let b = format!("daneel-paste-{}-{k}", std::process::id());
    let and = |a: String, x: &str| format!("#{{&&:{a},{x}}}");
    let is = [
        format!("#{{==:#{{pid}}-#{{start_time}},{server}}}").as_str(),
        "#{==:#{pane_dead},0}",
        "#{==:#{pane_input_off},0}",
        "#{==:#{bracket_paste_flag},1}",
        "#{||:#{m/r:^(claude|opencode)$,#{pane_current_command}},#{&&:#{==:#{pane_current_command},bwrap},#{||:#{!=:#{@claude_session},},#{!=:#{@opencode_session},}}}}",
        "#{m/r:^(idle|done|wait)$,#{@claude}}",
        concat!("#{!:", crate::own_held!(), "}"),
    ]
    .iter()
    .fold(format!("#{{==:#{{pane_id}},{id}}}"), |a, x| and(a, x));
    let only = ["#{==:#{pane_id},", &id, "}"].concat();
    let paste = format!("paste-buffer -d -p -b {b} -t {id} ; display-message -p PASTED-{k}");
    let drop = format!("delete-buffer -b {b}");
    // the state and the name cleaned (s/ of 3.8a: `a|b` came back `a_b`), so that no field can shift another
    let fields = concat!(
        "p#{s/[^a-z]/_/:@claude}|#{bracket_paste_flag}|#{pane_dead}#{pane_input_off}|#{?#{||:#{!=:#{@claude_session},},#{!=:#{@opencode_session},}},s,-}|#{?",
        crate::own_held!(),
        ",h,-}|#{s/[^A-Za-z0-9._+-]/_/:pane_current_command}"
    );
    let args = [
        "display-message",
        "-p",
        "#{pid}-#{start_time}",
        ";",
        "list-panes",
        "-a",
        "-f",
        &only,
        "-F",
        fields,
        ";",
        "load-buffer",
        "-b",
        &b,
        "-",
        ";",
        "if-shell",
        "-F",
        "-t",
        &id,
        &is,
        &paste,
        &drop,
    ];
    let f = daneel_sys::memory_file(text.as_bytes()).map_err(|e| {
        Error::new(
            Code::Spawn,
            format!("no file to pass the text through: {e}"),
        )
    })?;
    let out = daneel_transport::local_tmux_input(config, &args, f, DEADLINE);
    let pasted = format!("PASTED-{k}");
    if !out
        .as_deref()
        .is_some_and(|o| o.lines().any(|l| l == pasted))
    {
        let _ = local_tmux(config, &["delete-buffer", "-b", &b], DEADLINE);
    }
    let Some(out) = out else {
        // no socket: no server here, and nothing was pasted; with one, a frozen or failing server may still paste it
        if !daneel_transport::local_socket(config).is_some_and(|s| s.exists()) {
            return Err(Error::new(
                Code::TmuxDown,
                "no tmux server is running here: nothing was pasted",
            ));
        }
        return Err(Error::new(
            Code::HostTimeout,
            "tmux did not answer in time: the text may still be pasted, look at the pane",
        ));
    };
    let mut lines = out.lines();
    if lines.next() != Some(server) {
        return Err(Error::new(
            Code::AgentError,
            "its tmux server has started again since: the pane is another one now",
        ));
    }
    let Some(p) = lines.next().and_then(|l| l.strip_prefix('p')) else {
        return Err(Error::new(Code::PaneGone, "that pane is gone"));
    };
    if lines.next() == Some(pasted.as_str()) {
        return Ok(Pasted::Pasted);
    }
    let mut it = p.split('|').skip(1);
    let (bracket, open, conversation, held, command) =
        (it.next(), it.next(), it.next(), it.next(), it.next());
    if open.is_some_and(|o| o.starts_with('1')) {
        return Err(Error::new(Code::PaneGone, "that pane is gone"));
    }
    let command = command.unwrap_or_default();
    Ok(
        if !crate::panel::AGENT_COMMANDS.contains(&command)
            || (command == "bwrap" && conversation != Some("s"))
        {
            Pasted::NotAgent
        } else if held == Some("h") {
            Pasted::Held
        } else if bracket != Some("1") {
            Pasted::NoBracketedPaste
        } else {
            Pasted::Busy
        },
    )
}

/// A file to another machine by its agent's `put` (daneel_transport::send): where it is there. `progress(read, size)` hears how far ssh read;
/// `stop` set ends it.
pub fn send_file(
    config: &Config,
    host: &Host,
    path: &std::path::Path,
    progress: impl FnMut(u64, u64),
    stop: &std::sync::atomic::AtomicBool,
    pin: Option<daneel_transport::send::Pin>,
) -> Result<daneel_transport::send::Sent, Error> {
    daneel_transport::send::send_file(config, host, path, progress, stop, pin)
}

/// The paste for every caller (the CLI, dictation, groups, the inbox): this machine by its own tmux call ([`paste`]), another over the
/// person's own login (`daneel-agent paste`). `Ok` says what came of it; `Err` is why it could not be tried, or that it is not known.
pub fn paste_to(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    text: &str,
) -> Result<Pasted, Error> {
    if host.local {
        paste(config, server, pane, text)
    } else {
        daneel_transport::remote_paste(config, host, server, pane, text, THERE)
    }
}

/// One that is done has been seen: idle, its agent's still (Panel release check F2: unset, it was taken for a shell and left the panel, and a
/// wrapper's pane shows the shell's name, `zsh -c "…claude…; exec zsh"`, bar.nix). Only if it still is: `Some` with the command in front of it, for undo, when it was done and is seen
/// now; `None` when it was no longer done (audit: the panel's answer may be two seconds old).
pub fn seen(config: &Config, server: i64, pane: i64) -> Result<Option<String>, &'static str> {
    let id = format!("%{pane}");
    let is = format!("#{{&&:#{{==:#{{pid}},{server}}},#{{==:#{{@claude}},done}}}}");
    let idle = format!("set-option -p -t {id} @claude idle");
    // Neither of the two fails for a pane that is gone (measured on 3.7b). What it was is printed before if-shell acts, in the same call.
    let args = [
        "display-message",
        "-p",
        "-t",
        &id,
        "#{pid}\t#{pane_id}\t#{@claude}\t#{pane_current_command}",
        ";",
    ];
    let set = ["if-shell", "-F", "-t", &id, &is, &idle];
    let out =
        local_tmux(config, &[&args[..], &set].concat(), DEADLINE).ok_or("that pane is gone")?;
    let out = out.strip_suffix('\n').unwrap_or(&out);
    let mut it = out.splitn(4, '\t');
    if it.next().and_then(|p| p.parse().ok()) != Some(server) || it.next() != Some(id.as_str()) {
        return Err("that pane is gone");
    }
    Ok((it.next() == Some("done")).then(|| it.next().unwrap_or("").to_owned()))
}

/// `prefix a`: the client goes to the next pane that waits for somebody, on any machine. In the panel's order (the most urgent first, and in it
/// the oldest), the first one that this chain has not been at; round again once it has been at all. Not "the one after the pane looked at": an
/// agent draws again when somebody looks at it, which makes it the newest of its kind, and the asks before it were passed over (hand check of
/// 1b8b944). When nothing waits, the client is told so.
pub fn next(config: &Config, hosts: &[HostPanes]) -> Result<(), &'static str> {
    next_as(config, &client(config)?, hosts)
}

/// `next` for the client named, which the service does for a desktop notification's button.
pub fn next_for(config: &Config, name: &str, hosts: &[HostPanes]) -> Result<(), &'static str> {
    next_as(config, &named(config, name)?, hosts)
}

/// What `prefix a` walks, in the panel's order.
fn waiting(hosts: &[HostPanes]) -> Vec<(usize, &HostPanes, &PaneRow)> {
    let mut queue = Vec::new();
    for (i, h) in hosts.iter().enumerate() {
        if !h.counts() || h.server.is_none() {
            continue;
        }
        queue.extend(h.panes.iter().filter(|p| queued(p)).map(|p| (i, h, p)));
    }
    queue.sort_by_key(|q| order(q.0, q.2));
    queue
}

fn next_as(config: &Config, client: &Client, hosts: &[HostPanes]) -> Result<(), &'static str> {
    forget_gone(config);
    let queue = waiting(hosts);
    if queue.is_empty() {
        tell_led(config, &client.name, "next", &nothing_next(hosts));
        return Ok(());
    }
    let me = place(config, &client.name)?;
    let (pid, pane, target) = me.as_ref().map_or(("", "", ""), |m| {
        (m.server.as_str(), m.pane(), m.target.as_str())
    });
    let own = config.self_name.as_deref();
    let ids: Vec<String> = queue
        .iter()
        .map(|(_, h, p)| {
            let (server, start) = h.server.map_or((0, 0), |s| (s.pid, s.start_time));
            // with what it waits for: a pane that failed and now asks has not had that turn
            let kind = crate::panel::rank(p.state).unwrap_or(9);
            if own == Some(h.name.as_str()) && server.to_string() == pid {
                format!("%{}:{kind}", p.pane_id)
            } else {
                format!("{}/{server}-{start}/{}:{kind}", h.name, p.pane_id)
            }
        })
        .collect();
    let here = ids.iter().position(|i| {
        i.rsplit_once(':')
            .is_some_and(|(i, _)| i == pane || i == target)
    });
    // Only the first `next` of a chain keeps where the client was; later ones find it where the last one put it, not long ago (there is no
    // telling whether it went away by hand and came back meanwhile; a chain is a few minutes of answering).
    let now = unix_now();
    let last = me
        .as_ref()
        .and_then(|m| get(config, &format!("DANEEL_NEXT_{}", m.pid)))
        .unwrap_or_default();
    let chain = me
        .as_ref()
        .is_some_and(|m| in_chain(&last, &m.at, now, config.next_chain));
    let at = me.as_ref().map_or("", |m| m.at.as_str());
    let Some((to, been)) = turn(&ids, here, been(&last, at, now, config.next_chain)) else {
        // An a that goes nowhere changes nothing.
        tell(
            config,
            &client.name,
            crate::toast::Kind::Result,
            "next",
            daneel_i18n::menus::NOTHING_ELSE_WAITS.get(),
        );
        return Ok(());
    };
    let (_, h, p) = queue[to];
    let Some(s) = h.server else {
        return Err("no tmux server answers there");
    };
    let shown = show_as(config, client, &h.name, s, p.pane_id);
    // Also after an error: a tab may have been opened before a later step failed. Only where the client did move.
    if let (Some(m), Ok(Some(after))) = (&me, place(config, &client.name)) {
        let moved = after.at != m.at;
        if moved && !chain {
            set(config, &format!("DANEEL_BACK_{}", m.pid), Some(&m.at));
        }
        // one that cannot be opened has had its turn: it was chosen again each time (audit A7). `-` where that began a chain: the client has
        // not moved yet, and the first one that moves it keeps where it was
        let mark = if moved || chain { "" } else { "-" };
        let at = &after.at;
        if moved || shown.is_err() {
            set(
                config,
                &format!("DANEEL_NEXT_{}", m.pid),
                Some(&format!("{mark}{at} {now} {}", been.join(" "))),
            );
        }
    }
    shown
}

/// Which of the queue is next, and what the chain has been at then (of those that still wait: it is kept in tmux). `here`: the one looked at,
/// which has had its turn also when the chain did not bring the client there. `None`: nothing else waits.
fn turn<'a>(
    ids: &'a [String],
    here: Option<usize>,
    been: impl Iterator<Item = &'a str>,
) -> Option<(usize, Vec<&'a str>)> {
    let mut had: Vec<&str> = been.filter(|b| ids.iter().any(|i| i == b)).collect();
    if let Some(h) = here
        && !had.contains(&ids[h].as_str())
    {
        had.push(&ids[h]);
    }
    let left = (0..ids.len()).find(|&i| !had.contains(&ids[i].as_str()));
    let to = left.or_else(|| {
        // round again, and this one is the first of the new round
        had.clear();
        (0..ids.len()).find(|&i| Some(i) != here)
    })?;
    had.push(&ids[to]);
    Some((to, had))
}

/// What the chain has been at (`PANE:KIND`), while it goes on; else a new round begins at the top. Not longer, wherever the client went (audit
/// B1): a pane that was answered and asks again would wait behind all the others, as nothing here saw it answered.
fn been<'a>(
    recorded: &'a str,
    at: &str,
    now: u64,
    chain: Duration,
) -> impl Iterator<Item = &'a str> {
    let goes_on = in_chain(
        recorded.strip_prefix('-').unwrap_or(recorded),
        at,
        now,
        chain,
    );
    recorded.split(' ').skip(2).filter(move |_| goes_on)
}

/// Whether a `next` goes on with the chain that DANEEL_NEXT_ (`PLACE TIME PANE:KIND…`, the panes the chain has been at) recorded: the client is where
/// the last one put it, less than `next.chain_s` ago.
fn in_chain(recorded: &str, at: &str, now: u64, chain: Duration) -> bool {
    recorded
        .split_once(' ')
        .and_then(|(was, t)| {
            let t = t.split(' ').next()?;
            Some(was == at && now.saturating_sub(t.parse().ok()?) < chain.as_secs())
        })
        .unwrap_or(false)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Where a client is.
struct Place {
    /// Its process: its name has slashes.
    pid: String,
    /// `$session:@window.%pane`, ids only.
    at: String,
    /// The tmux server's.
    server: String,
    /// The other machine's pane, where the client is in a view of one: not in a pane beside it, which may be in the queue itself (`next` took the
    /// client for being at the one that comes first, and stayed).
    target: String,
}

impl Place {
    fn pane(&self) -> &str {
        self.at.rsplit_once('.').map_or("", |p| p.1)
    }
}

/// From `list-clients`, which takes each client's own session: `display-message -c` without `-t` judges in the session used last, which may be
/// another client's (audit, from tmux's cmd-find.c: then `client_pid` is another client's too). `Ok(None)`: no such client; an error: tmux did not
/// answer, which is not a client in no queue.
fn place(config: &Config, client: &str) -> Result<Option<Place>, &'static str> {
    let fmt = format!(
        "#{{client_name}}\t#{{client_pid}}\t#{{session_id}}:#{{window_id}}.#{{pane_id}}\t#{{pid}}\t#{{?{VIEW_PANE},#{{{TARGET}}},}}"
    );
    let all = local_tmux(config, &["list-clients", "-F", &fmt], DEADLINE).ok_or(NO_ANSWER)?;
    Ok(all
        .lines()
        .find(|l| l.split('\t').next() == Some(client))
        .and_then(|line| {
            let mut f = line.splitn(5, '\t').skip(1);
            Some(Place {
                pid: f.next()?.to_owned(),
                at: f.next()?.to_owned(),
                server: f.next()?.to_owned(),
                target: f.next().unwrap_or("").to_owned(),
            })
        }))
}

/// A hidden variable of the server, for `next` and `back`: where each client's chain of `next` began (`DANEEL_BACK_<pid>`) and where its last
/// `next` put it (`DANEEL_NEXT_<pid>`).
fn get(config: &Config, var: &str) -> Option<String> {
    let line = local_tmux(config, &["show-environment", "-gh", var], DEADLINE)?;
    Some(line.trim().strip_prefix(var)?.strip_prefix('=')?.to_owned())
}

/// The chains of clients that are gone: nothing else removes them (hand check, 2026-12-12), and a new client may get an old pid.
fn forget_gone(config: &Config) {
    let Some(pids) = local_tmux(config, &["list-clients", "-F", "#{client_pid}"], DEADLINE) else {
        return;
    };
    let Some(all) = local_tmux(config, &["show-environment", "-gh"], DEADLINE) else {
        return;
    };
    for line in all.lines() {
        let name = line.split('=').next().unwrap_or("");
        let Some(pid) = name
            .strip_prefix("DANEEL_BACK_")
            .or_else(|| name.strip_prefix("DANEEL_NEXT_"))
        else {
            continue;
        };
        if !pids.lines().any(|p| p == pid) {
            set(config, name, None);
        }
    }
}

fn set(config: &Config, var: &str, value: Option<&str>) {
    let args: &[&str] = match value {
        Some(v) => &["set-environment", "-gh", var, v],
        None => &["set-environment", "-gu", var],
    };
    let _ = local_tmux(config, args, DEADLINE);
}

/// Board 43: what `prefix a` says when nothing waits: what there is instead (working, snoozed), from the hosts that count.
pub(crate) fn nothing_next(hosts: &[HostPanes]) -> String {
    let (mut working, mut snoozed) = (0usize, 0usize);
    for h in hosts.iter().filter(|h| h.counts() && h.server.is_some()) {
        for p in &h.panes {
            if p.state == Some(daneel_core::state::AgentState::Working) {
                working += 1;
            } else if crate::panel::waits(p) && p.snoozed > 0 {
                snoozed += 1;
            }
        }
    }
    // the process's language, as the rest of it (a TUI installs ui.lang; the CLI does not, and says it in English)
    if let Some(why) = crate::panel::unread_in(hosts, daneel_i18n::now()) {
        return why.into_owned();
    }
    let mut said = daneel_i18n::palette::NOTHING_NEEDS_YOU.get().to_owned();
    if working > 0 {
        let _ = write!(
            said,
            "{}",
            daneel_i18n::menus::WORKING_PIECE.fill(working as u64, &[&working])
        );
    }
    // Board 43 adds ", listed in the panel", which never fits in board 23's 48 cells after "nothing needs you · 1 snoozed".
    if snoozed > 0 {
        let _ = write!(
            said,
            "{}",
            daneel_i18n::menus::SNOOZED_PIECE.fill(snoozed as u64, &[&snoozed])
        );
    }
    said
}

/// `prefix b`: the client goes back to where its chain of `next` began; from there, `b` again comes back to where it left.
pub fn back(config: &Config) -> Result<(), &'static str> {
    let client = client(config)?;
    forget_gone(config);
    // Board 43: not a failure, the state of a chain not begun.
    let nowhere = || {
        tell_led(
            config,
            &client.name,
            "back",
            daneel_i18n::menus::NOWHERE.get(),
        );
        Ok(())
    };
    let Some(Place { pid, at: now, .. }) = place(config, &client.name)? else {
        return nowhere();
    };
    let var = format!("DANEEL_BACK_{pid}");
    let Some(to) = get(config, &var) else {
        return nowhere();
    };
    // Only ids, as `place` wrote them: anything else is not followed.
    let ids = to
        .bytes()
        .all(|b| b.is_ascii_digit() || b"$@%:.".contains(&b));
    if !ids || !to.contains('.') {
        return nowhere();
    }
    // One switch to the pane, as `go`: tmux makes it active before the window is current, so the bar's seen hook (SEEN_HOOKS) sees that pane.
    // As `switch-client ; select-pane` the hook took the window's old active pane, unset it, and left this one done (audit, measured on 3.8a).
    let args = ["switch-client", "-c", &client.name, "-t", &to];
    if local_tmux(config, &args, DEADLINE).is_none() {
        // Forgotten: b would be stuck on it, and an a from where the client is begins a chain again.
        set(config, &var, None);
        set(config, &format!("DANEEL_NEXT_{pid}"), None);
        return Err("that place is gone");
    }
    // The chain is over: the next `next` begins another from there.
    set(config, &var, Some(&now));
    set(config, &format!("DANEEL_NEXT_{pid}"), None);
    Ok(())
}

/// The tab menu's "Mark seen": the done mark of that window's pane goes (as a client that shows it would take it), and its name is said back,
/// for the toast. Ids only come in; the name goes out as text. A view's tab (its pane has `@daneel_target`): the pane it shows, on its
/// machine, over the person's own ssh (item 5: the menu offers it by the state the view's title carries, and the pane here has no @claude).
pub fn seen_tab(config: &Config, window: &str) -> Result<String, Error> {
    let said = |why: &'static str| Error::new(Code::Usage, why);
    let digits = |s: &str| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit());
    if !window.strip_prefix('@').is_some_and(digits) {
        return Err(said("WINDOW is @ and its number"));
    }
    // the target only of the tab's view pane: a pane of here split off in a view's tab has the window's options too (audit); the name as its pill has it,
    // a view's the other machine's window (second Panel release check N5: the host's name)
    let fmt = format!("#{{pane_id}}\t#{{@claude}}\t#{{?{VIEW_PANE},#{{{TARGET}}},}}\t{SHOWN_NAME}");
    let at = local_tmux(
        config,
        &["display-message", "-p", "-t", window, &fmt],
        DEADLINE,
    )
    .ok_or_else(|| said("that window is gone"))?;
    let mut f = at.trim_end_matches('\n').splitn(4, '\t');
    let (pane, state, target, name) = (
        f.next().unwrap_or(""),
        f.next().unwrap_or(""),
        f.next().unwrap_or(""),
        f.next().unwrap_or(""),
    );
    // Measured on 3.7b: display-message -t of a window that is gone succeeds, with an empty pane_id.
    if pane.is_empty() {
        return Err(said("that window is gone"));
    }
    if state != "done" && !target.is_empty() {
        return seen_there_one(config, target).map(|()| name.to_owned());
    }
    if state != "done" {
        return Err(said("that tab has nothing done to mark seen"));
    }
    local_tmux(
        config,
        &["set-option", "-p", "-t", pane, "@claude", "idle"],
        DEADLINE,
    )
    .ok_or_else(|| Error::new(Code::TmuxDown, "tmux does not answer"))?;
    Ok(name.to_owned())
}

/// How long one mark of another machine's may take: a login of the person's own, and the agent's one tmux call there.
const THERE: Duration = Duration::from_secs(20);

/// A view's `HOST/SERVER/PANE`, as it may go to ssh: another enabled host of the configuration, `PID-START` and a pane number, checked here
/// before the login shell there reads them (audit: the option is any tmux user's to set; as tab_pane, and rename's name_ok).
pub(crate) fn view_target<'a>(
    config: &'a Config,
    target: &'a str,
) -> Result<(&'a Host, &'a str, u32), Error> {
    let no = |why: &'static str| Error::new(Code::Usage, why);
    let digits = |s: &str| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit());
    let mut parts = target.splitn(3, '/');
    let (Some(host), Some(server), Some(pane)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(no("it is no view"));
    };
    let server_ok = server
        .split_once('-')
        .is_some_and(|(p, t)| digits(p) && digits(t));
    let pane = pane
        .parse::<u32>()
        .ok()
        .filter(|_| server_ok && digits(pane));
    let pane = pane.ok_or_else(|| no("that view does not say which pane it shows"))?;
    let h = config
        .enabled_hosts()
        .find(|h| h.name == host && !h.local)
        .ok_or_else(|| no("that view's machine is not another one of this configuration"))?;
    Ok((h, server, pane))
}

/// A view's `HOST/SERVER/PANE`: that pane marked seen on its machine (daneel-agent seen, over the person's own ssh, never the service's key).
fn seen_there_one(config: &Config, target: &str) -> Result<(), Error> {
    let no = |why: &'static str| Error::new(Code::Usage, why);
    let (h, server, pane) = view_target(config, target)?;
    match daneel_transport::remote_seen(config, h, server, pane, THERE) {
        Ok(true) => Ok(()),
        Ok(false) => Err(no("that tab has nothing done to mark seen")),
        Err(e) => Err(Error::new(
            e.code,
            format!("not marked seen: {}", e.message),
        )),
    }
}

/// What `seen_there` did: how many marked, how many not, and the last why.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SeenThere {
    pub marked: usize,
    pub not: usize,
    pub why: Option<String>,
}

/// Board 28's "Mark all done seen", for the other machines (item 5): every pane the service's answer has done there, marked seen on its
/// machine over the person's own ssh, one call each (the agent's verb takes one pane). A host that refused the login or its key is not asked
/// again in this run: sshd holds failed logins against the address (OpenSSH 10 PerSourcePenalties), and the person's own ssh with it.
pub fn seen_there(config: &Config, hosts: &[HostPanes]) -> SeenThere {
    let mut out = SeenThere::default();
    let me = config.self_name.as_deref();
    for h in hosts
        .iter()
        .filter(|h| h.counts() && Some(h.name.as_str()) != me)
    {
        let Some(s) = h.server else { continue };
        let server = format!("{}-{}", s.pid, s.start_time);
        let Some(host) = config.enabled_hosts().find(|c| c.name == h.name) else {
            continue;
        };
        // a pane of a session group is listed in each of its sessions: once
        let mut done: Vec<u32> = h
            .panes
            .iter()
            .filter(|p| p.state == Some(daneel_core::state::AgentState::Done))
            .filter_map(|p| u32::try_from(p.pane_id).ok())
            .collect();
        done.sort_unstable();
        done.dedup();
        // one failure of the host's, not of its pane, stops the host: a refused login or key, a host that does not answer (20 s each
        // otherwise, audit), an agent of before, its tmux down or started again; a pane gone since is that pane's
        let mut stopped = false;
        for pane in done {
            if stopped {
                out.not += 1;
                continue;
            }
            match daneel_transport::remote_seen(config, host, &server, pane, THERE) {
                Ok(true) => out.marked += 1,
                // done no more since the answer: nothing to mark, nothing lost
                Ok(false) => {}
                Err(e) if e.code == Code::PaneGone => {}
                Err(e) => {
                    out.not += 1;
                    stopped = true;
                    out.why = Some(format!("{}: {}", h.name, e.message));
                }
            }
        }
    }
    out
}

/// Board 28's "Mark all done seen": every pane of this tmux whose agent is done, at once (one tmux call to look, one to mark). How many; 0
/// when none is (its caller says so: audit, a string matched for it before).
pub fn seen_all(config: &Config) -> Result<usize, &'static str> {
    let all = local_tmux(
        config,
        &["list-panes", "-a", "-F", "#{pane_id}\t#{@claude}"],
        DEADLINE,
    )
    .ok_or("tmux does not answer")?;
    let done: Vec<&str> = all
        .lines()
        .filter_map(|l| {
            l.split_once('\t')
                .filter(|(_, s)| *s == "done")
                .map(|(p, _)| p)
        })
        .collect();
    if done.is_empty() {
        return Ok(0);
    }
    let mut marks: Vec<&str> = Vec::with_capacity(done.len() * 7);
    for p in &done {
        if !marks.is_empty() {
            marks.push(";");
        }
        marks.extend(["set-option", "-p", "-t", p, "@claude", "idle"]);
    }
    if local_tmux(config, &marks, DEADLINE).is_some() {
        return Ok(done.len());
    }
    // A pane gone since the list stops the rest of the list (tmux); then one at a time, and how many were marked (audit D4a).
    let n = done
        .iter()
        .filter(|p| {
            local_tmux(
                config,
                &["set-option", "-p", "-t", p, "@claude", "idle"],
                DEADLINE,
            )
            .is_some()
        })
        .count();
    if n == 0 {
        Err("tmux does not answer")
    } else {
        Ok(n)
    }
}

/// The tab menu's Peek (board 45): what that tab shows, in Peek's popup on the client that chose it (`tab_pane`: a view's pane of another
/// machine, or this machine's pane of the tab), named as the tab is here.
pub fn peek_tab(config: &Config, window: &str) -> Result<(), &'static str> {
    let (host, server, pane) = tab_pane(config, window)?;
    let found = config.enabled_hosts().find(|h| h.name == host);
    let found = found.ok_or("that machine is not in this configuration")?;
    // as the pill names it: a view's tab the other machine's window (its pane's title), not the host's name it has here (audit of the menus' Peek)
    let named = format!("#{{window_index}} {SHOWN_NAME}");
    let named = ["display-message", "-p", "-t", window, &named];
    let named = local_tmux(config, &named, DEADLINE).ok_or(NO_ANSWER)?;
    let title = format!(
        "{}{}",
        daneel_i18n::menus::PEEK_TITLE.fill(&[&host]),
        named.trim_end_matches('\n')
    );
    peek_later(config, found, &server, pane.into(), &title)
}

/// What a tab of this tmux shows, for `daneel snooze @WINDOW` and the others that take a tab by id (export, private, the tab menu's Peek,
/// Send a file… and New session…, the menus' Snooze): its host, server (PID-START) and pane; another machine's from `@daneel_target` only
/// where the tab's active pane is its view, as `seen_tab` takes it. A pane of here split off in a view's tab, or the view's pane started
/// again as one of here, has the window's options too, and is this machine's (audit: Snooze over such a tab snoozed the pane there, and the
/// door snoozed it a second time; `daneel export @W` exported the pane there).
pub fn tab_pane(config: &Config, window: &str) -> Result<(String, String, u32), &'static str> {
    tab_pane_with(config, window, true)
}

/// The machine a tab is a view of, whichever of its panes is active: the tab menu's Host ▸, whose label the bar draws from the same option.
pub(crate) fn tab_target(
    config: &Config,
    window: &str,
) -> Result<(String, String, u32), &'static str> {
    tab_pane_with(config, window, false)
}

fn tab_pane_with(
    config: &Config,
    window: &str,
    shown: bool,
) -> Result<(String, String, u32), &'static str> {
    let digits = |s: &str| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit());
    if !window.strip_prefix('@').is_some_and(digits) {
        return Err("WINDOW is @ and its number");
    }
    let fmt = if shown {
        format!("#{{pid}}-#{{start_time}}\t#{{pane_id}}\t#{{?{VIEW_PANE},#{{{TARGET}}},}}")
    } else {
        format!("#{{pid}}-#{{start_time}}\t#{{pane_id}}\t#{{{TARGET}}}")
    };
    let at = local_tmux(
        config,
        &["display-message", "-p", "-t", window, &fmt],
        DEADLINE,
    );
    let at = at.ok_or("that window is gone")?;
    let mut f = at.trim_end_matches('\n').splitn(3, '\t');
    let (server, pane, target) = (
        f.next().unwrap_or(""),
        f.next().unwrap_or(""),
        f.next().unwrap_or(""),
    );
    // Measured on 3.7b: display-message -t of a window that is gone succeeds, with an empty pane_id.
    if pane.is_empty() {
        return Err("that window is gone");
    }
    let id = |server: &str, pane: &str| {
        let ok = server
            .split_once('-')
            .is_some_and(|(p, t)| digits(p) && digits(t));
        let pane = pane.parse::<u32>().ok().filter(|_| ok);
        pane.ok_or("that window does not say which pane it is")
    };
    if target.is_empty() {
        let own = config
            .self_name
            .clone()
            .ok_or("this machine has no name in the configuration (self.name)")?;
        let pane = id(server, pane.trim_start_matches('%'))?;
        return Ok((own, server.to_owned(), pane));
    }
    let mut t = target.splitn(3, '/');
    let (host, server, pane) = (
        t.next().unwrap_or(""),
        t.next().unwrap_or(""),
        t.next().unwrap_or(""),
    );
    if !config.enabled_hosts().any(|h| h.name == host) {
        return Err("that tab's machine is not in this configuration");
    }
    Ok((host.to_owned(), server.to_owned(), id(server, pane)?))
}

/// The client goes to that pane: here, or in a tab of this tmux when it is another machine's (the panel's Enter, `prefix a`, the palette).
pub fn show(config: &Config, host: &str, server: ServerId, pane: i64) -> Result<(), &'static str> {
    if config.self_name.as_deref() == Some(host) {
        return open(config, server.pid, pane);
    }
    // the host before the client: an unknown one is said so, outside of tmux too
    let found = config.enabled_hosts().find(|c| c.name == host);
    let found = found.ok_or("that machine is not in this configuration")?;
    join(
        config,
        found,
        &format!("{}-{}", server.pid, server.start_time),
        pane,
    )
}

/// `show` for the client named.
pub fn show_for(
    config: &Config,
    name: &str,
    host: &str,
    server: ServerId,
    pane: i64,
) -> Result<(), &'static str> {
    show_as(config, &named(config, name)?, host, server, pane)
}

fn show_as(
    config: &Config,
    client: &Client,
    host: &str,
    server: ServerId,
    pane: i64,
) -> Result<(), &'static str> {
    if config.self_name.as_deref() == Some(host) {
        return open_as(config, client, server.pid, pane);
    }
    let found = config.enabled_hosts().find(|c| c.name == host);
    let found = found.ok_or("that machine is not in this configuration")?;
    join_as(
        config,
        client,
        found,
        &format!("{}-{}", server.pid, server.start_time),
        pane,
        false,
    )
}

/// Which prefix keys of this tmux run which of Daneel's actions, by action id: a key is shown only where Daneel's binding is there now. Once
/// `daneel keys apply` has run, by what it keeps; with an older bar, from what is bound, the first key found for each.
pub fn keys(config: &Config) -> Vec<(String, &'static str)> {
    crate::prefix_keys::local(config)
        .map(|s| keys_of(&s))
        .unwrap_or_default()
}

/// The palette's ids of `keymap::PREFIX`'s actions, in its order. The tab menu has no item in the palette yet: its key is here for when it does.
const PREFIX_IDS: [&str; 5] = [
    "panel.show",
    "client.next",
    "client.back",
    "tab.menu",
    "palette.show",
];

fn keys_of(s: &Server) -> Vec<(String, &'static str)> {
    if s.before_apply() {
        return bound(&s.table);
    }
    (0..PREFIX_IDS.len())
        .filter_map(|i| {
            let k = s.options[i].at.as_str();
            (!k.is_empty() && s.is_ours(i, k)).then(|| (k.to_owned(), PREFIX_IDS[i]))
        })
        .collect()
}

fn bound(list: &[Bound]) -> Vec<(String, &'static str)> {
    const VERBS: [(&str, &str); 4] = [
        ("next", "client.next"),
        ("back", "client.back"),
        ("panel", "panel.show"),
        ("palette", "palette.show"),
    ];
    let mut out: Vec<(String, &'static str)> = Vec::new();
    for Bound { key, command, .. } in list {
        // the old bar's tab menu: `{ set-environment … DANEEL_TAB … ; display-menu … }`
        if command.contains("DANEEL_TAB")
            && command.split_whitespace().any(|w| w == "display-menu")
            && !out.iter().any(|o| o.1 == "tab.menu")
        {
            out.push((key.clone(), "tab.menu"));
            continue;
        }
        let words: Vec<&str> = command.split_whitespace().collect();
        let clean = |w: &str| w.trim_matches(['"', '\'', '{', '}', ';']).to_owned();
        let at = words.iter().position(|p| {
            let program = clean(p);
            program == "daneel" || program.ends_with("/daneel")
        });
        // After the program: `--config FILE`, the verb, and nothing more (a panel with a state or a host is another one).
        let verb = at.and_then(|at| {
            let mut rest = words[at + 1..].iter().map(|w| clean(w));
            let mut v = rest.next()?;
            if v == "--config" {
                rest.next()?;
                v = rest.next()?;
            }
            // a redirection ends the words (`>/dev/null 2>&1 || :`)
            let more = rest
                .next()
                .is_some_and(|w| !w.is_empty() && !w.starts_with('>'));
            VERBS.iter().find(|x| x.0 == v).filter(|_| !more)
        });
        if let Some((_, id)) = verb
            && !out.iter().any(|o| o.1 == *id)
        {
            out.push((key.clone(), id));
        }
    }
    out
}

/// A word to whoever looks at that client: a toast on its hosts line (board 23) through the service, else, with no service or an older one,
/// tmux's own message; nothing when it cannot be said. `subject`: two toasts of one kind and subject are one.
pub fn tell(config: &Config, client: &str, kind: crate::toast::Kind, subject: &str, what: &str) {
    use crate::toast::Kind;
    let glyph = match kind {
        Kind::Failure => '✗',
        Kind::Host => '●',
        Kind::Result => '◆',
        Kind::Hint => '?',
    };
    // the caller keeps its English for stdout and stderr; the toast is drawn, in ui.lang: decided here only where this process has not
    // (a CLI command); the service and a popup have, and keep theirs
    if !daneel_i18n::decided() {
        crate::lang::install(config);
    }
    let what = daneel_i18n::said_for(&daneel_i18n::own::OWN, what);
    let toast = crate::toast::Toast {
        kind,
        glyph,
        subject: subject.to_owned(),
        text: what.clone().into_owned(),
    };
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from);
    if runtime.is_some_and(|r| crate::send_toast(config, &r, Some(client), &toast).is_ok()) {
        return;
    }
    say(config, client, &[], &what);
}

/// The outcome of something that ended out of the person's sight (Move here): `short` on the hosts line, with the panel's key for the rest, and
/// `whole` in the panel's missed list, where it stays until it was read. Without a service that keeps it, all of it in the toast, the
/// outcome first.
pub fn tell_outcome(
    config: &Config,
    client: &str,
    kind: crate::toast::Kind,
    subject: &str,
    at: &crate::OutcomeAt<'_>,
    short: &str,
    whole: &str,
) {
    let what = if keep_outcome(
        config,
        at,
        kind == crate::toast::Kind::Failure,
        short,
        whole,
    ) {
        outcome_line(short, missed_key(config))
    } else {
        format!("{short}: {whole}")
    };
    tell(config, client, kind, subject, &what);
}

/// `whole` into the missed list alone; whether a service took it.
pub(crate) fn keep_outcome(
    config: &Config,
    at: &crate::OutcomeAt<'_>,
    failed: bool,
    short: &str,
    whole: &str,
) -> bool {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .is_some_and(|r| crate::told(config, &r, at, failed, short, whole).is_ok())
}

/// The panel's key for its missed list; empty: it has none.
fn missed_key(config: &Config) -> &str {
    config
        .keys
        .all()
        .find(|(n, _)| *n == "missed")
        .and_then(|(_, k)| k.first())
        .map_or("", String::as_str)
}

/// A toast has 45 cells of text: the outcome is at most 30 of them.
pub(crate) fn outcome_line(short: &str, key: &str) -> String {
    if key.is_empty() {
        format!("{short} · panel: why")
    } else {
        format!("{short} · panel {key}: why")
    }
}

fn say(config: &Config, client: &str, how: &[&str], what: &str) {
    let argv = said(client, how, what);
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let _ = local_tmux(config, &argv, DEADLINE);
}

fn said(client: &str, how: &[&str], what: &str) -> Vec<String> {
    let to = ["-c", client, "-l", "--"];
    let mut a: Vec<String> = [&["display-message"], how, &to]
        .concat()
        .into_iter()
        .map(str::to_owned)
        .collect();
    a.push(message(what));
    a
}

/// Text for `display-message -l --`: no format in it, but tmux draws it, and `#[bg=red]` was a style (audit of hc5); a window's name may begin
/// with `-` or the text end in `;` (audit D3 L5).
fn message(what: &str) -> String {
    daneel_transport::last_arg(&drawn(what, 0)).into_owned()
}

#[cfg(test)]
#[test]
fn a_tab_that_may_have_opened_is_not_said_not_to_have() {
    use crate::move_here::NoTab;
    use daneel_transport::{Finished, RunError};
    use std::os::unix::process::ExitStatusExt as _;
    let ran = |code: i32, out: &str| {
        opened_pane(Ok(Finished {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: out.into(),
            stderr: Vec::new(),
        }))
    };
    assert_eq!(ran(0, "%7\n"), Ok("%7".to_owned()));
    // new-window worked, a set-option after it did not
    assert_eq!(ran(1, "%7\n"), Ok("%7".to_owned()));
    assert!(matches!(ran(1, ""), Err(NoTab::None(_))));
    assert!(matches!(ran(0, ""), Err(NoTab::Unsure(_))));
    let failed = |e| opened_pane(Err(e));
    assert!(matches!(failed(RunError::Timeout), Err(NoTab::Unsure(_))));
    assert!(matches!(failed(RunError::TooLarge), Err(NoTab::Unsure(_))));
    assert!(matches!(
        failed(RunError::Spawn(std::io::Error::other("no"))),
        Err(NoTab::None(_))
    ));
}

#[cfg(test)]
#[test]
fn a_message_is_plain_text() {
    let argv = [
        "display-message",
        "-d",
        "4000",
        "-c",
        "c",
        "-l",
        "--",
        r"a ##[bg=red]b\;",
    ];
    assert_eq!(said("c", &["-d", "4000"], "a #[bg=red]b;"), argv);
}

/// A result led by its verb in the glyph's place (board 43: `next nothing needs you`).
pub fn tell_led(config: &Config, client: &str, verb: &str, what: &str) {
    let toast = crate::toast::Toast {
        kind: crate::toast::Kind::Result,
        glyph: crate::toast::LEAD,
        subject: verb.to_owned(),
        text: what.to_owned(),
    };
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from);
    if runtime.is_some_and(|r| crate::send_toast(config, &r, Some(client), &toast).is_ok()) {
        return;
    }
    let said = format!("{verb} {what}");
    say(config, client, &[], &said);
}

/// `tell` for what is to be read before anything else works: 4 s, not display-time's 750 ms. Only for that: a popup under a message is not
/// drawn while it is there (seen on 3.8: a panel opened after a key's message stayed blank until it went). No service is asked: with another
/// configuration it takes nothing.
pub fn tell_long(config: &Config, client: &str, what: &str) {
    say(config, client, &["-d", "4000"], what);
}

/// The client that this is run for, to tell it something; `None` outside of tmux.
pub fn whose(config: &Config) -> Option<String> {
    client(config).ok().map(|c| c.name)
}

#[cfg(test)]
mod tests {
    /// The agent's paste door reads the same hold as this machine's: one pattern, written twice (the agent is a shell script).
    #[test]
    fn the_agent_holds_by_the_same_pattern() {
        let agent = include_str!("../../../agent/daneel-agent");
        assert!(agent.contains(concat!("\nHELD='", crate::own_held!(), "'\n")));
        assert!(agent.contains("\"#{!:$HELD}\")"));
    }

    /// A failed group step is told, but for a tab that is gone (audit LOW 1: PaneGone is also tmux refusing part of the list, the tab there).
    #[test]
    fn a_failed_group_step_is_told_unless_the_tab_is_gone() {
        use daneel_core::Code;
        assert!(!super::group_failure_told(Code::PaneGone, || false));
        assert!(super::group_failure_told(Code::PaneGone, || true));
        // any other failure without asking tmux again
        for code in [Code::TmuxDown, Code::Usage] {
            assert!(
                super::group_failure_told(code, || panic!("asked")),
                "{code:?}"
            );
        }
    }

    /// The group a continued tab takes is the row's, only a name by the bar's rule (groups.md §2); none, empty, or a refused name: none.
    #[test]
    fn a_continue_takes_the_rows_group_by_the_rule() {
        assert_eq!(
            super::continue_group(Some("infra")).as_deref(),
            Some("infra")
        );
        assert_eq!(
            super::continue_group(Some("api ✓")).as_deref(),
            Some("api ✓")
        );
        for refused in [
            None,
            Some(""),
            Some("in#fra"),
            Some("100%"),
            Some(" infra"),
            Some("infra\n"),
            Some("in\u{200b}fra"),
            Some("abcdefghijklmnopqrstuvwxy"),
        ] {
            assert_eq!(super::continue_group(refused), None, "{refused:?}");
        }
    }

    /// The lease takes up to 10 s: a folder that is a link by then opens nothing.
    #[test]
    fn a_folder_swapped_for_a_link_during_the_lease_opens_nothing() {
        let lab = daneel_lab::LabRoot::new("swap");
        std::fs::create_dir_all(lab.path()).expect("mkdir");
        let root = std::fs::canonicalize(lab.path()).expect("real");
        let (a, b, sync) = (root.join("a"), root.join("b"), root.join("sync"));
        std::fs::create_dir_all(&a).expect("mkdir");
        std::fs::create_dir_all(&b).expect("mkdir");
        daneel_lab::write_program(&sync, "#!/bin/sh\necho 'released - - 1200 yes'\n");
        // a socket nothing listens on: whatever reaches tmux here reaches no server, never the live one
        let json = format!(
            r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{"new_roots":["{}"]}}}},"sync":{{"command":"{}"}},"tmux":{{"socket":"{}"}}}}"#,
            root.display(),
            sync.display(),
            root.join("none").display()
        );
        let config = daneel_core::config::from_value(daneel_json::parse(&json).expect("JSON"))
            .expect("valid");
        let id = super::SessionId::parse("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3").expect("an id");
        let asked = super::continue_ask(&config, "host-b", &id, a.to_str().expect("UTF-8"), None)
            .expect("free");
        std::fs::remove_dir(&a).expect("rmdir");
        std::os::unix::fs::symlink(&b, &a).expect("link");
        assert_eq!(
            super::continue_open(&config, &asked).expect_err("refused"),
            "that folder is a link here, not the same path"
        );
    }

    /// hosts.<name>.sync = false: a session of that host is refused in one line naming the setting, before the sync program is run.
    #[test]
    fn a_host_that_moves_no_session_is_refused_before_the_lease() {
        let lab = daneel_lab::LabRoot::new("nosync");
        std::fs::create_dir_all(lab.path()).expect("mkdir");
        let root = std::fs::canonicalize(lab.path()).expect("real");
        let (a, sync, ran) = (root.join("a"), root.join("sync"), root.join("ran"));
        std::fs::create_dir_all(&a).expect("mkdir");
        daneel_lab::write_program(
            &sync,
            &format!(
                "#!/bin/sh\n: > '{}'\necho 'released - - 1200 yes'\n",
                ran.display()
            ),
        );
        let json = format!(
            r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{"new_roots":["{}"]}},"host-b":{{"sync":false}},"host-c":{{}}}},"sync":{{"command":"{}"}},"tmux":{{"socket":"{}"}}}}"#,
            root.display(),
            sync.display(),
            root.join("none").display()
        );
        let config = daneel_core::config::from_value(daneel_json::parse(&json).expect("JSON"))
            .expect("valid");
        let id = super::SessionId::parse("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3").expect("an id");
        let path = a.to_str().expect("UTF-8");
        assert_eq!(
            super::continue_ask(&config, "host-b", &id, path, None)
                .err()
                .as_deref(),
            Some("hosts.host-b.sync is false: its sessions are not moved")
        );
        assert!(!ran.exists(), "the sync program was run");
        super::continue_ask(&config, "host-c", &id, path, None).expect("another host's is asked");
        assert!(ran.exists());
    }

    /// Fork here's refusals come before tmux is asked anything: sync none, the session's host of `sync = false`, this machine of `sync = false`
    /// (the fork's program does not run here), whosever the session, a folder that is not here; the sync program is never run by the panel
    /// for a fork (no lease to ask). Negative: with this machine synced, its own session and another host's pass every check and reach tmux,
    /// whose socket here has no server.
    #[test]
    fn a_fork_is_refused_before_tmux_and_never_runs_the_sync_program() {
        let lab = daneel_lab::LabRoot::new("forkno");
        std::fs::create_dir_all(lab.path()).expect("mkdir");
        let root = std::fs::canonicalize(lab.path()).expect("real");
        let (a, sync, ran) = (root.join("a"), root.join("sync"), root.join("ran"));
        std::fs::create_dir_all(&a).expect("mkdir");
        daneel_lab::write_program(&sync, &format!("#!/bin/sh\n: > '{}'\n", ran.display()));
        let config = |here_sync: bool, sync_part: &str| {
            let json = format!(
                r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{"new_roots":["{}"],"sync":{here_sync}}},"host-b":{{"sync":false}},"host-c":{{}}}}{sync_part},"tmux":{{"socket":"{}"}}}}"#,
                root.display(),
                root.join("none").display()
            );
            daneel_core::config::from_value(daneel_json::parse(&json).expect("JSON"))
                .expect("valid")
        };
        let sync_part = format!(r#","sync":{{"command":"{}"}}"#, sync.display());
        let on = config(true, &sync_part);
        let here_unsynced = config(false, &sync_part);
        let id = super::SessionId::parse("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3").expect("an id");
        let path = a.to_str().expect("UTF-8");
        let fork = |c: &daneel_core::config::Config, host: &str, path: &str| {
            super::fork_open(c, host, &id, path, Some("infra"))
                .err()
                .map(|e| e.into_owned())
        };
        assert_eq!(
            fork(&config(true, ""), "host-c", path).as_deref(),
            Some("forking is off: set sync.command")
        );
        assert_eq!(
            fork(&on, "host-b", path).as_deref(),
            Some("hosts.host-b.sync is false: its sessions are not moved")
        );
        // this machine of sync = false: its own session and another host's alike, named by this machine; the session's host first
        for host in ["host-a", "host-c"] {
            assert_eq!(
                fork(&here_unsynced, host, path).as_deref(),
                Some("hosts.host-a.sync is false: its sessions are not moved"),
                "{host}"
            );
        }
        assert_eq!(
            fork(&here_unsynced, "host-b", path).as_deref(),
            Some("hosts.host-b.sync is false: its sessions are not moved")
        );
        let gone = root.join("gone");
        assert_eq!(
            fork(&on, "host-c", gone.to_str().expect("UTF-8")).as_deref(),
            Some("that folder does not exist here")
        );
        assert_eq!(
            fork(&on, "host-c", "srv/example").as_deref(),
            Some("that folder is not an absolute path")
        );
        // past every check: tmux is asked, and there is no server on that socket
        for host in ["host-a", "host-c"] {
            assert_eq!(
                fork(&on, host, path).as_deref(),
                Some("there is no tmux server on this machine"),
                "{host}"
            );
        }
        assert!(!ran.exists(), "the sync program was run");
    }

    /// `prefix a` goes first to the ask that has waited longest, not the one quiet longest.
    #[test]
    fn prefix_a_takes_the_longest_wait_first() {
        let pane = |id: u32, since: i64, activity: i64| {
            format!(
                r#"{{"session":"s","window":{id},"pane_id":{id},"window_name":"w","command":"claude","state":"blocked","path":"/","title":"t","activity":{activity},"since":{since}}}"#
            )
        };
        let wire = format!(
            r#"{{"hosts":[{{"host":"host-a","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{},{}]}}]}}"#,
            pane(1, 200, 201),
            pane(2, 100, 900)
        );
        let Some(crate::panel::Answer::Hosts(hosts)) =
            crate::panel::from_wire(&daneel_json::parse(&wire).expect("JSON"))
        else {
            panic!("{wire}");
        };
        let ids: Vec<i64> = super::waiting(&hosts).iter().map(|q| q.2.pane_id).collect();
        assert_eq!(ids, [2, 1]);
    }

    /// Peek's popup needs 40×10 with its border: a client of 40 columns has it (all of it under 80), one of 39 not; 80 columns give 64; 13
    /// rows give 10, 12 give 9.
    #[test]
    fn a_peek_needs_forty_by_ten() {
        assert!(super::fits_a_peek(40, 13));
        assert!(!super::fits_a_peek(39, 13));
        assert!(super::fits_a_peek(80, 13));
        assert!(!super::fits_a_peek(80, 12));
        assert!(super::fits_a_peek(200, 50));
        assert!(!super::fits_a_peek(0, 0));
    }

    use super::{
        active_of, been, bound, hidden_after, hidden_in, in_chain, keys_of, nothing_next,
        panel_popup, parse_was, turn, unseen_set,
    };
    use crate::prefix_keys::{Bound, Server, shadows};
    use daneel_core::keymap::PrefixKeys;

    /// A line of list-keys, `bind-key [-r] -T TABLE KEY COMMAND…`, as the table's read has it: the key and the command's words.
    fn binding(line: &str) -> Option<Bound> {
        let mut w = line.split_whitespace().skip_while(|w| *w != "-T").skip(2);
        let key = w.next()?.to_owned();
        Some(Bound {
            key,
            repeat: false,
            note: String::new(),
            command: w.collect::<Vec<_>>().join(" "),
        })
    }

    /// Item 5, audit: a view's target goes to ssh only as another enabled host, PID-START and a pane number; anything else is refused here,
    /// before a login shell there could read it.
    #[test]
    fn a_view_target_is_checked_before_ssh() {
        let tree = daneel_json::parse(
            r#"{"self":{"name":"host-a"},"hosts":{"host-a":{},"host-b":{},"host-c":{"enabled":false}}}"#,
        )
        .expect("JSON");
        let config = daneel_core::config::from_value(tree).expect("config");
        let (h, server, pane) = super::view_target(&config, "host-b/12-34/5").expect("good");
        assert_eq!((h.name.as_str(), server, pane), ("host-b", "12-34", 5));
        for bad in [
            "host-b/12-34'$(x)/5",
            "host-b/12/5",
            "host-b/-34/5",
            "host-b/12-34/+5",
            "host-b/12-34/5;x",
            "host-b/12-34",
            "host-a/12-34/5",
            "host-c/12-34/5",
            "nobody/12-34/5",
            "",
        ] {
            assert!(super::view_target(&config, bad).is_err(), "{bad}");
        }
    }

    /// Item 14: what a tab was, from display-message and show-options in one call; a pane that is gone, or of another server, is none.
    #[test]
    fn what_a_tab_was() {
        let w = |n: &str, auto| Some((n.to_owned(), auto));
        assert_eq!(parse_was("7\t%3\tmine\n", 7, "%3"), w("mine", None));
        assert_eq!(
            parse_was("7\t%3\tmine\nautomatic-rename off\n", 7, "%3"),
            w("mine", Some(false))
        );
        assert_eq!(
            parse_was("7\t%3\ta b\nautomatic-rename on\n", 7, "%3"),
            w("a b", Some(true))
        );
        // tmux shows a `\` as `\\` (measured on 3.8a): taken back as one
        assert_eq!(parse_was("7\t%3\ta\\\\b\\\\\n", 7, "%3"), w("a\\b\\", None));
        // as tmux printed it for a pane that is gone (measured on 3.8a): the pid, an empty id
        assert_eq!(parse_was("7\t\t\n", 7, "%3"), None);
        assert_eq!(parse_was("8\t%3\tmine\n", 7, "%3"), None);
        assert_eq!(parse_was("", 7, "%3"), None);
    }
    use crate::Stale;
    use crate::panel::{Health, HostPanes, PaneRow, ServerId};
    use daneel_core::state::{AgentState, Block};
    use std::time::Duration;

    /// A client's own size, with another client of another session the newest: what list-clients gives for it. display-message -c gives the
    /// other's there (measured on 3.8a, kept below: it takes the session it finds, and its best client when the one named is not on it;
    /// audit of the minor batch: Peek and a popup later read the width that way).
    #[test]
    fn named_reads_the_clients_own_size() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let t = daneel_lab::Server::start("ownsz");
        let eyes = daneel_lab::Server::start("ownsze");
        eyes.ok(&["resize-window", "-t", "lab:0", "-x", "200", "-y", "50"]);
        let tmux = |then: &str| {
            format!(
                "env -u TMUX TERM=xterm-256color tmux -u -S {} {then}",
                t.sock()
            )
        };
        eyes.ok(&["respawn-pane", "-k", "-t", "lab:0", &tmux("attach -t lab")]);
        let wide = t.wait(&["list-clients", "-F", "#{client_name}"], |c| {
            c.lines().count() == 1
        });
        let wide = wide.trim().to_owned();
        eyes.ok(&[
            "new-window",
            "-d",
            "-t",
            "lab:1",
            &tmux("new-session -s work"),
        ]);
        eyes.ok(&["resize-window", "-t", "lab:1", "-x", "60", "-y", "30"]);
        t.wait(&["list-clients", "-F", "#{client_name}"], |c| {
            c.lines().count() == 2
        });
        daneel_lab::until(
            "the narrow client the newest",
            std::time::Duration::from_secs(5),
            std::time::Duration::from_millis(50),
            || {
                eyes.press_when("lab:1", "$", &[" "]);
                let now = t.ok(&["display-message", "-p", "#{client_name} #{client_width}"]);
                if now.trim().ends_with(" 60") {
                    Ok(())
                } else {
                    Err(now)
                }
            },
        );
        let other = t.ok(&["display-message", "-p", "-c", &wide, "#{client_width}"]);
        assert_eq!(
            other.trim(),
            "60",
            "the gotcha, measured on 3.8a: -c names the client, not whose size"
        );
        let mut config = daneel_core::config::from_value(daneel_json::parse("{}").expect("JSON"))
            .expect("config");
        config.tmux_socket = Some(t.sock().to_owned());
        let c = super::named(&config, &wide).expect("the wide client");
        assert_eq!(c.width, 200);
        assert!(c.height >= 40, "{}", c.height);
    }

    /// Board 44: a host whose agent is sent along says why a pane cannot be shown, and the way out; before any tmux is asked.
    #[test]
    fn a_streamed_host_says_why_and_how_to_show_its_pane() {
        let config = daneel_core::config::from_value(daneel_json::parse("{}").expect("JSON"))
            .expect("config");
        let host = daneel_core::config::Host {
            name: "host-b".into(),
            ssh: "host-b".into(),
            agent: "daneel-agent".into(),
            streamed: true,
            enabled: true,
            local: false,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let client = super::Client {
            name: "c".into(),
            session: "s".into(),
            width: 120,
            height: 40,
        };
        let said = super::join_as(&config, &client, &host, "1-2", 3, false).expect_err("streamed");
        assert_eq!(
            said,
            "its agent is sent along with every call: to show a pane it has to be installed there · install the agent on that host and set deliver = \"installed\""
        );
    }

    #[test]
    fn the_panel_popup_names_its_client() {
        let a = panel_popup("/bin/daneel", "/dev/pts/3", 200, (66, 68));
        assert_eq!(a[..4], ["display-popup", "-c", "/dev/pts/3", "-E"]);
        assert!(a.contains(&"DANEEL_CLIENT=/dev/pts/3".to_owned()), "{a:?}");
        assert_eq!(a.last().map(String::as_str), Some("/bin/daneel panel"));
        let a = panel_popup("/a'b/daneel", "c", 200, (66, 68));
        assert_eq!(
            a.last().map(String::as_str),
            Some(r"'/a'\''b/daneel' panel")
        );
    }

    #[test]
    fn the_panel_popup_is_the_bars_size() {
        let at = |w| panel_popup("/bin/daneel", "c", w, (66, 68));
        let has = |a: &[String], w: &str, h: &str| {
            a.windows(4)
                .any(|x| x[0] == "-w" && x[1] == w && x[2] == "-h" && x[3] == h)
        };
        assert!(has(&at(139), "96%", "90%"));
        assert!(has(&at(80), "96%", "90%"));
        assert!(
            has(&at(79), "100%", "90%"),
            "board 48: the whole width under 80"
        );
        assert!(has(&at(140), "66%", "68%"));
        assert!(at(200).contains(&"-S".to_owned()) && at(200).contains(&"-s".to_owned()));
        assert!(
            !at(200).contains(&"-T".to_owned()),
            "the panel draws its own title"
        );
    }

    /// The machine is looked for before the client: an unknown one is said so where there is no tmux client at all.
    #[test]
    fn an_unknown_machine_is_said_before_the_client() {
        let tree = daneel_json::parse(
            r#"{"hosts":{"host-a":{}},"tmux":{"socket":"/nonexistent/daneel-test.sock"}}"#,
        )
        .expect("json");
        let config = daneel_core::config::from_value(tree).expect("config");
        let server = ServerId {
            pid: 1,
            start_time: 2,
        };
        assert_eq!(
            super::show(&config, "host-z", server, 3),
            Err("that machine is not in this configuration")
        );
    }

    /// The client used last, not a control-mode one; on a tie the one listed last (the newest).
    #[test]
    fn the_client_used_last() {
        let listed = "attached,focused 100 /dev/pts/1\nattached 100 /dev/pts/2\ncontrol-mode,attached 900 ctl\nattached 50 /dev/pts/3\n";
        assert_eq!(active_of(listed), Some("/dev/pts/2"));
        assert_eq!(
            active_of("attached 7 /dev/pts/1\nattached 9 /dev/pts/4\n"),
            Some("/dev/pts/4")
        );
        assert_eq!(active_of("control-mode 5 ctl\nbad line\n"), None);
        assert_eq!(active_of(""), None);
        assert_eq!(
            active_of("attached 1 name with spaces\n"),
            Some("name with spaces")
        );
    }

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

    fn host(health: Health, panes: Vec<PaneRow>) -> HostPanes {
        HostPanes {
            name: "host-a".into(),
            health,
            age: Some(Duration::ZERO),
            server: Some(ServerId {
                pid: 1,
                start_time: 1,
            }),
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

    /// Board 43: prefix a with an empty queue says what there is instead.
    #[test]
    fn an_empty_queue_says_what_there_is() {
        let w = Some(AgentState::Working);
        let asks = Some(AgentState::Blocked(Block::Permission));
        assert_eq!(nothing_next(&[]), "nothing needs you");
        assert_eq!(
            nothing_next(&[host(Health::Ok, vec![pane(w, 0), pane(None, 0)])]),
            "nothing needs you · 1 working"
        );
        let both = [
            host(Health::Ok, vec![pane(w, 0), pane(w, 0)]),
            host(Health::Ok, vec![pane(asks, 99)]),
        ];
        assert_eq!(
            nothing_next(&both),
            "nothing needs you · 2 working · 1 snoozed"
        );
        assert_eq!(
            nothing_next(&[host(Health::Ok, vec![pane(asks, 99)])]),
            "nothing needs you · 1 snoozed"
        );
        // a host that does not count (never answered) is not counted
        assert_eq!(
            nothing_next(&[host(Health::Unknown, vec![pane(w, 0)])]),
            "no host has answered yet"
        );
    }

    /// Board 27's Hide from bar: per client, records of clients gone dropped, a host once, an empty record gone.
    #[test]
    fn hidden_hosts_per_client() {
        let r = hidden_after("", &["10"], "10", "host-b", true);
        assert_eq!(r, "␞10 host-b␞");
        let r = hidden_after(&r, &["10", "20"], "20", "host-a", true);
        assert_eq!(r, "␞10 host-b␞20 host-a␞");
        let r = hidden_after(&r, &["10", "20"], "10", "host-c", true);
        assert_eq!(r, "␞10 host-b␞20 host-a␞10 host-c␞");
        assert_eq!(
            hidden_in(&r, "10").collect::<Vec<_>>(),
            ["host-b", "host-c"]
        );
        assert_eq!(hidden_in(&r, "1").count(), 0, "not a prefix of another pid");
        // twice: once
        let r = hidden_after(&r, &["10", "20"], "10", "host-c", true);
        assert_eq!(
            hidden_in(&r, "10").collect::<Vec<_>>(),
            ["host-b", "host-c"]
        );
        // 20 is gone; 10 shows its hosts again: nothing left
        let r = hidden_after(&r, &["10"], "10", "host-b", false);
        assert_eq!(r, "␞10 host-c␞");
        assert_eq!(hidden_after(&r, &["10"], "10", "host-c", false), "␞");
    }

    /// Every one that waits has its turn before any has a second, whatever the order becomes meanwhile.
    #[test]
    fn each_has_its_turn() {
        let q = |s: &str| -> Vec<String> { s.split(' ').map(str::to_owned).collect() };
        // walks: at each step the queue as it is then, and where it must go
        let walk = |start: Option<&str>, steps: &[(&str, &str)]| {
            let mut at = start.map(str::to_owned);
            let mut been = String::new();
            for (queue, want) in steps {
                let ids = q(queue);
                let here = ids.iter().position(|i| Some(i) == at.as_ref());
                let (to, had) = turn(&ids, here, been.split(' ')).expect("another waits");
                assert_eq!(ids[to], *want, "{queue} after {been:?}");
                been = had.join(" ");
                at = Some(ids[to].clone());
            }
        };
        // nothing moves: down the queue, and round
        walk(
            None,
            &[
                ("a b c", "a"),
                ("a b c", "b"),
                ("a b c", "c"),
                ("a b c", "a"),
                ("a b c", "b"),
            ],
        );
        // what one looks at becomes the newest of its kind (e: an error, after every ask)
        walk(
            None,
            &[
                ("a b c e", "a"),
                ("b c a e", "b"),
                ("c a b e", "c"),
                ("a b c e", "e"),
                ("a b c e", "a"),
            ],
        );
        // picked by hand, and drawn again
        walk(Some("a"), &[("b a e", "b"), ("a b e", "e"), ("a b e", "a")]);
        // one more asks meanwhile, and one is answered
        walk(
            Some("a"),
            &[("a b e", "b"), ("a b n e", "n"), ("a n e", "e")],
        );
        // nowhere else to go
        assert_eq!(turn(&q("a"), Some(0), "a".split(' ')), None);
        assert_eq!(turn(&q("a"), None, "a".split(' ')), Some((0, vec!["a"])));
        // what no longer waits is not kept
        let ids = q("a b");
        assert_eq!(
            turn(&ids, Some(0), "x y a".split(' ')),
            Some((1, vec!["a", "b"]))
        );
    }

    /// What the chain has been at is known while it goes on, also after one that could not be opened, which did not move the client (audit A7: it
    /// was chosen again each time); not after the client went elsewhere by hand (B1: a pane that asks again would wait behind the others).
    #[test]
    fn what_a_chain_has_been_at() {
        let s = Duration::from_secs(600);
        let at = "$1:@2.%3";
        let v = "$1:@2.%3 1000 %4:0 host-b/1-2/3:1";
        assert_eq!(
            been(v, at, 1100, s).collect::<Vec<_>>(),
            ["%4:0", "host-b/1-2/3:1"]
        );
        assert_eq!(been(v, "$1:@9.%9", 1100, s).count(), 0, "elsewhere by hand");
        assert_eq!(been(v, at, 1700, s).count(), 0, "long ago");
        assert_eq!(been("", at, 1100, s).count(), 0);
        assert_eq!(
            been("$1:@2.%3 1000", at, 1100, s).count(),
            0,
            "an older one's"
        );
        // a failed first one: known, but no chain yet, so the next one that moves keeps where the client was
        let failed = "-$1:@2.%3 1000 host-a/1-2/3:0";
        assert!(!in_chain(failed, at, 1001, s));
        assert_eq!(been(failed, at, 1001, s).count(), 1);
    }

    /// next.chain_s: how long after the last `next` another one still goes on with its chain.
    #[test]
    fn a_chain_lasts_next_chain_s() {
        let rec = "main:1.0 1000 %4 host-b/1-2/3";
        assert!(in_chain(rec, "main:1.0", 1120, Duration::from_secs(600)));
        assert!(!in_chain(rec, "main:1.0", 1120, Duration::from_secs(60)));
        assert!(
            !in_chain(rec, "main:2.0", 1001, Duration::from_secs(600)),
            "moved away by hand"
        );
        assert!(!in_chain(
            "nonsense",
            "main:1.0",
            1001,
            Duration::from_secs(600)
        ));
    }

    #[test]
    fn keys_from_what_tmux_lists() {
        // As tmux 3.8 lists them, a redirection as it is written (measured with the bar's tmux.conf; tests/menus.rs holds the two lines).
        let list = r##"bind-key    -T prefix ?       list-keys -N
bind-key    -T prefix a       run-shell -b "DANEEL_CLIENT='#{client_name}' /nix/store/x-daneel/bin/daneel next >/dev/null 2>&1 || :"
bind-key    -T prefix b       run-shell -b "DANEEL_CLIENT='#{client_name}' /nix/store/x-daneel/bin/daneel back >/dev/null 2>&1 || :"
bind-key -r -T prefix B       run-shell -b "daneel back"
bind-key    -T prefix g       if-shell -F "#{e|<|:#{client_width},140}" { run-shell -C "display-popup -E 'daneel panel'" }
bind-key    -T prefix y       run-shell -b /nix/store/y-yank/scripts/copy_line.sh
bind-key    -T prefix n       run-shell "notdaneel next"
bind-key    -T copy-mode a    run-shell "daneel next"
bind-key    -T prefix s       run-shell "daneel panel asks"
bind-key    -T prefix h       run-shell "daneel panel --host host-b"
bind-key    -T prefix v       run-shell "/bin/daneel --config /c/f.json palette"
bind-key    -T prefix u       { set-environment -g DANEEL_TAB "#{window_id}" ; display-menu -O -x W -y W "new tab" n { new-window } }"##;
        // list-keys -T prefix lists that table only
        let table: Vec<Bound> = list
            .lines()
            .filter(|l| l.contains("-T prefix"))
            .filter_map(binding)
            .collect();
        let got = bound(&table);
        assert_eq!(
            got,
            [
                ("a".to_owned(), "client.next"),
                ("b".to_owned(), "client.back"),
                ("g".to_owned(), "panel.show"),
                ("v".to_owned(), "palette.show"),
                ("u".to_owned(), "tab.menu"),
            ]
        );
    }

    /// A server as the read gives it: prefix C-b, `table` bound without -r or a note, and for each action its `_at` and `_ours` (`_cmd` set
    /// for all, as the bar's lines do, where any is given).
    fn server(table: &[(&str, &str)], options: &[(usize, &str, &str, &str)]) -> Server {
        let mut s = Server {
            prefix: "C-b".to_owned(),
            table: table
                .iter()
                .map(|(k, c)| Bound {
                    key: (*k).to_owned(),
                    repeat: false,
                    note: String::new(),
                    command: (*c).to_owned(),
                })
                .collect(),
            ..Server::default()
        };
        for (i, at, ours, was) in options {
            s.options[*i].at = (*at).to_owned();
            s.options[*i].ours = (*ours).to_owned();
            s.options[*i].was = (*was).to_owned();
        }
        if !options.is_empty() {
            for o in &mut s.options {
                o.cmd = "run-shell daneel".to_owned();
            }
        }
        s
    }

    /// The real `daneel keys apply` on a private tmux (panel on C-g, next on none), then the one read that the help, the settings and the
    /// palette make: what they say of each key.
    #[test]
    fn prefix_reads_what_apply_keeps_from_tmux() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let t = daneel_lab::Server::start("ownpfx");
        for a in ["panel", "next", "back", "tab_menu", "palette"] {
            t.ok(&[
                "set-option",
                "-g",
                &format!("@daneel_key_{a}_cmd"),
                &format!("run-shell -b \"daneel {a}\""),
            ]);
        }
        t.ok(&["bind-key", "-T", "prefix", "a", "display-message", "mine"]);
        let mut config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"keys":{"prefix":{"panel":"C-g","next":"none"}}}"#)
                .expect("JSON"),
        )
        .expect("config");
        config.tmux_socket = Some(t.sock().to_owned());
        let sock = std::path::PathBuf::from(t.sock());
        crate::prefix_keys::apply(Some(&config), &sock, None, false, Duration::from_secs(5))
            .expect("keys apply");
        let p = crate::prefix_keys::local(&config).expect("tmux answers");
        assert_eq!(p.prefix, "C-b");
        assert!(!p.before_apply());
        assert_eq!(p.key_of(0, &config.prefix_keys), Some("C-g"));
        assert_eq!(p.key_of(1, &config.prefix_keys), None);
        assert!(!p.taken(0, &config.prefix_keys), "{p:?}");
        assert!(p.bound("a").is_some() && !p.daneel_on("a"));
        assert_eq!(
            keys_of(&p),
            [
                ("C-g".to_owned(), "panel.show"),
                ("b".to_owned(), "client.back"),
                ("u".to_owned(), "tab.menu"),
                ("v".to_owned(), "palette.show"),
            ]
        );
        assert_eq!(
            shadows(&p, 1, "a"),
            ["prefix a (next) shadows yours: display-message mine"]
        );
        // Daneel's own C-g, nothing under it
        assert!(shadows(&p, 0, "C-g").is_empty());
    }

    /// Once the bar writes the options, the keys are `_at`'s, and a binding is Daneel's by `_ours` word for word, not by the word daneel in
    /// it; a bar older than apply, which writes none, goes by the old rule.
    #[test]
    fn apply_s_options_say_whose_a_key_is() {
        let table = [
            ("C-g", "run-shell -b \"daneel panel\""),
            ("a", "run-shell \"my-daneel-notes\""),
            ("v", "run-shell \"daneel palette\""),
        ];
        let mut o = vec![
            (0, "C-g", "0  run-shell -b \"daneel panel\"", ""),
            // palette: on v, its `_ours` one letter off: the user's now
            (4, "v", "0  run-shell \"daneel palettE\"", ""),
        ];
        let p = server(&table, &o);
        assert!(!p.before_apply());
        let config = PrefixKeys::new(Default::default());
        assert_eq!(p.key_of(0, &config), Some("C-g"));
        assert_eq!(
            p.key_of(1, &config),
            None,
            "next has no key though the configuration's default is a"
        );
        assert!(!p.taken(0, &config));
        assert!(
            p.taken(4, &config),
            "an _ours changed by one letter is not ours"
        );
        assert!(!p.daneel_on("a"), "the word daneel in a user's binding");
        assert_eq!(keys_of(&p), [("C-g".to_owned(), "panel.show")]);
        // `?`: bound, not read back yet: still Daneel's
        o[1].2 = "?";
        assert!(!server(&table, &o).taken(4, &config));
        // a bar older than apply: the configuration's keys, and the old rule
        let old = server(&table, &[]);
        assert!(old.before_apply());
        assert_eq!(old.key_of(1, &config), Some("a"));
        assert!(!old.taken(1, &config), "the old rule took the word daneel");
    }

    /// The clash lines of a key before it is applied: tmux's own, the user's, the prefix key; nothing on a free key or on Daneel's own of
    /// another action; what Daneel's own binding hid, from `_was`.
    #[test]
    fn the_clash_lines() {
        let table = [
            ("g", "switch-client -T move"),
            ("n", "display-message \"mine\""),
            ("a", "run-shell \"daneel next\""),
        ];
        let p = server(
            &table,
            &[(
                1,
                "a",
                "0  run-shell \"daneel next\"",
                "bind-key -r -T prefix a display-message \"was mine\"",
            )],
        );
        assert_eq!(
            shadows(&p, 0, "g"),
            ["prefix g (panel) shadows tmux's own: switch-client -T move"]
        );
        assert_eq!(
            shadows(&p, 0, "n"),
            ["prefix n (panel) shadows yours: display-message \"mine\""]
        );
        assert!(shadows(&p, 0, "z").is_empty());
        assert!(shadows(&p, 0, "a").is_empty(), "next gives it up");
        assert_eq!(
            shadows(&p, 1, "a"),
            ["prefix a (next) shadows yours: display-message \"was mine\""]
        );
        assert_eq!(
            shadows(&p, 2, "C-b"),
            ["prefix C-b (back) is your prefix key too: pressing it twice no longer sends it"]
        );
        let long = format!("display-message \"{}\x07\"", "x".repeat(80));
        let cut = &shadows(&server(&[("n", &long)], &[]), 0, "n")[0];
        let shown = cut.rsplit_once(": ").expect("the command").1;
        assert_eq!(shown.chars().count(), 60);
        assert!(shown.ends_with('…') && !shown.contains('\x07'));
    }

    /// `unseen`'s set, as after a change between its look and its set: done where the pane is as seen left it; a pane gone busy, or whose
    /// agent ended (another command in front, no @claude), is left as it is and the set says so (hunt). Each a negative of the other.
    #[test]
    fn unseen_sets_done_only_where_the_pane_is_as_it_was() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let t = daneel_lab::Server::start("unseen");
        t.ok(&["respawn-pane", "-k", "-t", "lab:0", "exec sleep 100"]);
        t.wait(
            &[
                "display-message",
                "-p",
                "-t",
                "lab:0",
                "#{pane_current_command}",
            ],
            |c| c.trim() == "sleep",
        );
        let json = format!(r#"{{"tmux":{{"socket":"{}"}}}}"#, t.sock());
        let config = daneel_core::config::from_value(daneel_json::parse(&json).expect("JSON"))
            .expect("valid");
        let ask = |f: &str| {
            t.ok(&["display-message", "-p", "-t", "lab:0", f])
                .trim()
                .to_owned()
        };
        let pid: i64 = ask("#{pid}").parse().expect("pid");
        let id = ask("#{pane_id}");
        let state = |v: Option<&str>| match v {
            Some(v) => t.ok(&["set-option", "-p", "-t", &id, "@claude", v]),
            None => t.ok(&["set-option", "-p", "-u", "-t", &id, "@claude"]),
        };
        state(Some("busy"));
        assert_eq!(
            unseen_set(&config, pid, &id, "sleep"),
            Err("it has changed since: left as it is")
        );
        assert_eq!(ask("#{@claude}"), "busy");
        state(None);
        assert_eq!(
            unseen_set(&config, pid, &id, "claude"),
            Err("it has changed since: left as it is")
        );
        assert_eq!(ask("#{@claude}"), "");
        assert_eq!(
            unseen_set(&config, pid + 1, &id, "sleep"),
            Err("it has changed since: left as it is")
        );
        assert_eq!(ask("#{@claude}"), "");
        state(Some("idle"));
        assert_eq!(unseen_set(&config, pid, &id, "sleep"), Ok(()));
        assert_eq!(ask("#{@claude}"), "done");
    }
}
