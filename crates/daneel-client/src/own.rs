//! What can be done with a pane of this machine.

use crate::panel::{HostPanes, PaneRow};
use daneel_core::config::{Config, Host};
use daneel_core::state::AgentState;
use daneel_proto::MIRROR_OPTION;
use daneel_transport::local_tmux;
use std::time::Duration;

const DEADLINE: Duration = Duration::from_secs(1);
/// Of the window of a tab that shows another machine's pane: which one.
const TARGET: &str = "@daneel_target";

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
    let name = name.trim().to_owned();
    let all = ["list-clients", "-F", "#{session_id} #{client_name}"];
    let all = local_tmux(config, &all, DEADLINE).unwrap_or_default();
    let mut all = all.lines().filter_map(|l| l.split_once(' '));
    let session = all.find(|(_, c)| *c == name);
    let session = session.ok_or("that tmux client is gone")?.0.to_owned();
    Ok(Client { name, session })
}

/// Takes the client that the panel is in to the pane. `Err`: why not.
pub fn open(config: &Config, server: i64, pane: i64) -> Result<(), &'static str> {
    let id = format!("%{pane}");
    let pid = local_tmux(config, &["display-message", "-p", "#{pid}"], DEADLINE);
    if pid.and_then(|p| p.trim().parse().ok()) != Some(server) {
        return Err("that pane is of another tmux server");
    }
    let places = places(config, &id);
    if places.is_empty() {
        return Err("that pane is gone");
    }
    go(config, &client(config)?, &places)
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
    let client = client(config)?;
    if host.streamed {
        // Its ssh holds the terminal, so the agent cannot come along on stdin (found by the two-host VM test of the dotfiles that use this).
        return Err(
            "its agent is sent along with every call: to show a pane it has to be installed there (hosts.<name>.deliver)",
        );
    }
    // Nothing that another machine says goes into a tmux command: it would expand formats in it.
    let target = format!("{}/{server}/{pane}", host.name);
    let filter = format!("#{{==:#{{{TARGET}}},{target}}}");
    let all = ["list-panes", "-a", "-f", &filter, "-F", "#{pane_id}"];
    let all = local_tmux(config, &all, DEADLINE).unwrap_or_default();
    if let Some(tab) = all.lines().next() {
        return go(config, &client, &places(config, tab));
    }
    let program = std::env::current_exe().map_err(|_| "cannot tell where daneel is")?;
    let program = program.to_str().ok_or("cannot tell where daneel is")?;
    // More than one word: no shell.
    let session = format!("{}:", client.session);
    let pane = pane.to_string();
    let args = [
        "new-window",
        "-t",
        &session,
        "-n",
        &host.name,
        program,
        "view",
        &host.name,
        server,
        &pane,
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
    ];
    let ok = local_tmux(config, &args, DEADLINE);
    ok.map(drop).ok_or("the tab cannot be opened")
}

/// One that is done has been seen. Only if it still is.
pub fn seen(config: &Config, server: i64, pane: i64) -> Result<(), &'static str> {
    let id = format!("%{pane}");
    let is = format!("#{{&&:#{{==:#{{pid}},{server}}},#{{==:#{{@claude}},done}}}}");
    let unset = format!("set-option -p -u -t {id} @claude");
    // Neither of the two fails for a pane that is gone (measured on 3.7b).
    let args = ["display-message", "-p", "-t", &id, "#{pid} #{pane_id}", ";"];
    let set = ["if-shell", "-F", "-t", &id, &is, &unset];
    let out = local_tmux(config, &[&args[..], &set].concat(), DEADLINE);
    out.filter(|o| o.trim() == format!("{server} {id}"))
        .map(drop)
        .ok_or("that pane is gone")
}

/// Who waits for somebody, most urgent first: asks, then failed, then done, as the panel orders them.
fn urgency(p: &PaneRow) -> Option<u8> {
    match p.state? {
        AgentState::Blocked(_) => Some(0),
        AgentState::Error => Some(1),
        AgentState::Done => Some(2),
        _ => None,
    }
}

/// `prefix a`: the client goes to the next pane that waits for somebody, on any machine. In the panel's order (the most urgent first, and in it
/// the oldest), the one after the pane that this client looks at, here or in a tab of another machine's; the first when it looks at none of them.
/// When nothing waits, the client is told so.
pub fn next(config: &Config, hosts: &[HostPanes]) -> Result<(), &'static str> {
    let client = client(config)?;
    let mut queue: Vec<(u8, i64, usize, &HostPanes, &PaneRow)> = Vec::new();
    for (i, h) in hosts.iter().enumerate() {
        if !h.counts() || h.server.is_none() {
            continue;
        }
        for p in &h.panes {
            if let Some(u) = urgency(p) {
                let age = if p.activity == 0 {
                    i64::MAX
                } else {
                    p.activity
                };
                queue.push((u, age, i, h, p));
            }
        }
    }
    if queue.is_empty() {
        tell(config, &client.name, "nothing waits for you");
        return Ok(());
    }
    queue.sort_by_key(|q| (q.0, q.1, q.2, q.4.session.as_str(), q.4.window, q.4.pane_id));
    // Where the client is: its pane here, and the one of another machine that the window shows, if it is such a tab.
    let fmt = format!("#{{pid}} #{{pane_id}} #{{{TARGET}}}");
    let at = local_tmux(
        config,
        &["display-message", "-p", "-c", &client.name, &fmt],
        DEADLINE,
    );
    let at = at.unwrap_or_default();
    let mut at = at.trim().splitn(3, ' ');
    let (pid, pane, target) = (
        at.next().unwrap_or(""),
        at.next().unwrap_or(""),
        at.next().unwrap_or(""),
    );
    let own = config.self_name.as_deref();
    let id = |h: &HostPanes, p: &PaneRow| {
        let s = h.server.expect("only hosts with a server are queued");
        if own == Some(h.name.as_str()) {
            (
                s.pid.to_string() == pid && format!("%{}", p.pane_id) == pane,
                None,
            )
        } else {
            let t = format!("{}/{}-{}/{}", h.name, s.pid, s.start_time, p.pane_id);
            (t == target, Some(format!("{}-{}", s.pid, s.start_time)))
        }
    };
    let here = queue.iter().position(|q| id(q.3, q.4).0);
    let (_, _, _, h, p) = queue[here.map_or(0, |i| (i + 1) % queue.len())];
    remember(config, &client.name);
    let s = h.server.expect("only hosts with a server are queued");
    match id(h, p).1 {
        None => open(config, s.pid, p.pane_id),
        Some(server) => {
            let host = config.enabled_hosts().find(|c| c.name == h.name);
            join(
                config,
                host.ok_or("that machine is not in this configuration")?,
                &server,
                p.pane_id,
            )
        }
    }
}

/// Where a client was before `next` took it away, for `back`: a hidden variable of the server for each client (by its process, as its name has
/// slashes); what is in it is ids only.
fn remember(config: &Config, client: &str) {
    let args = [
        "display-message",
        "-p",
        "-c",
        client,
        "#{client_pid} #{session_id}:#{window_id}.#{pane_id}",
    ];
    let Some(at) = local_tmux(config, &args, DEADLINE) else {
        return;
    };
    if let Some((pid, place)) = at.trim().split_once(' ') {
        let _ = local_tmux(
            config,
            &[
                "set-environment",
                "-gh",
                &format!("DANEEL_BACK_{pid}"),
                place,
            ],
            DEADLINE,
        );
    }
}

/// `prefix b`: the client goes back to where it was before `next` took it away.
pub fn back(config: &Config) -> Result<(), &'static str> {
    let client = client(config)?;
    let pid = local_tmux(
        config,
        &["display-message", "-p", "-c", &client.name, "#{client_pid}"],
        DEADLINE,
    );
    let var = format!("DANEEL_BACK_{}", pid.unwrap_or_default().trim());
    let place =
        local_tmux(config, &["show-environment", "-gh", &var], DEADLINE).unwrap_or_default();
    let place = place
        .trim()
        .strip_prefix(&format!("{var}="))
        .ok_or("there is nowhere to go back to")?
        .to_owned();
    // Only ids, as `remember` wrote them: anything else is not followed.
    if !place
        .bytes()
        .all(|b| b.is_ascii_digit() || b"$@%:.".contains(&b))
    {
        return Err("there is nowhere to go back to");
    }
    let (window, _) = place
        .split_once('.')
        .ok_or("there is nowhere to go back to")?;
    remember(config, &client.name);
    let args = [
        "switch-client",
        "-c",
        &client.name,
        "-t",
        window,
        ";",
        "select-pane",
        "-t",
        &place,
    ];
    local_tmux(config, &args, DEADLINE)
        .map(drop)
        .ok_or("that place is gone")
}

/// A word to whoever looks at that client; nothing when it cannot be said.
pub fn tell(config: &Config, client: &str, what: &str) {
    // `-l`: as it is, no format in it.
    let _ = local_tmux(
        config,
        &["display-message", "-c", client, "-l", what],
        DEADLINE,
    );
}

/// The client that this is run for, to tell it something; `None` outside of tmux.
pub fn whose(config: &Config) -> Option<String> {
    client(config).ok().map(|c| c.name)
}
