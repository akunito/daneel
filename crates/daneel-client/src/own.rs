//! What can be done with a pane of this machine.

use crate::panel::{HostPanes, PaneRow, ServerId, order, waits};
use daneel_core::config::{Config, Host};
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

/// `prefix a`: the client goes to the next pane that waits for somebody, on any machine. In the panel's order (the most urgent first, and in it
/// the oldest), the one after the pane that this client looks at, here or in a tab of another machine's; the first when it looks at none of them.
/// When nothing waits, the client is told so.
pub fn next(config: &Config, hosts: &[HostPanes]) -> Result<(), &'static str> {
    let client = client(config)?;
    let mut queue: Vec<(usize, &HostPanes, &PaneRow)> = Vec::new();
    for (i, h) in hosts.iter().enumerate() {
        if !h.counts() || h.server.is_none() {
            continue;
        }
        queue.extend(h.panes.iter().filter(|p| waits(p)).map(|p| (i, h, p)));
    }
    if queue.is_empty() {
        tell(config, &client.name, "nothing waits for you");
        return Ok(());
    }
    queue.sort_by_key(|q| order(q.0, q.2));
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
    let here = queue.iter().position(|q| id(q.1, q.2).0);
    let (_, h, p) = queue[here.map_or(0, |i| (i + 1) % queue.len())];
    // Where the chain began: only the first `next` of one keeps where the client was. Later ones find it where the last one put it.
    let before = place(config, &client.name);
    if let Some((pid, now)) = &before
        && get(config, &format!("DANEEL_NEXT_{pid}")).as_deref() != Some(now.as_str())
    {
        set(config, &format!("DANEEL_BACK_{pid}"), Some(now));
    }
    let s = h.server.expect("only hosts with a server are queued");
    show(config, &h.name, s, p.pane_id)?;
    if let Some((pid, now)) = place(config, &client.name) {
        set(config, &format!("DANEEL_NEXT_{pid}"), Some(&now));
    }
    Ok(())
}

/// Where a client is: its process (its name has slashes) and `$session:@window.%pane`, ids only.
fn place(config: &Config, client: &str) -> Option<(String, String)> {
    let args = [
        "display-message",
        "-p",
        "-c",
        client,
        "#{client_pid} #{session_id}:#{window_id}.#{pane_id}",
    ];
    let at = local_tmux(config, &args, DEADLINE)?;
    let (pid, place) = at.trim().split_once(' ')?;
    Some((pid.to_owned(), place.to_owned()))
}

/// A hidden variable of the server, for `next` and `back`: where each client's chain of `next` began (`DANEEL_BACK_<pid>`) and where its last
/// `next` put it (`DANEEL_NEXT_<pid>`).
fn get(config: &Config, var: &str) -> Option<String> {
    let line = local_tmux(config, &["show-environment", "-gh", var], DEADLINE)?;
    Some(line.trim().strip_prefix(var)?.strip_prefix('=')?.to_owned())
}

fn set(config: &Config, var: &str, value: Option<&str>) {
    let args: &[&str] = match value {
        Some(v) => &["set-environment", "-gh", var, v],
        None => &["set-environment", "-gu", var],
    };
    let _ = local_tmux(config, args, DEADLINE);
}

/// `prefix b`: the client goes back to where its chain of `next` began; from there, `b` again comes back to where it left.
pub fn back(config: &Config) -> Result<(), &'static str> {
    let client = client(config)?;
    let (pid, now) = place(config, &client.name).ok_or("there is nowhere to go back to")?;
    let var = format!("DANEEL_BACK_{pid}");
    let to = get(config, &var).ok_or("there is nowhere to go back to")?;
    // Only ids, as `place` wrote them: anything else is not followed.
    if !to
        .bytes()
        .all(|b| b.is_ascii_digit() || b"$@%:.".contains(&b))
    {
        return Err("there is nowhere to go back to");
    }
    let (window, _) = to.split_once('.').ok_or("there is nowhere to go back to")?;
    let args = [
        "switch-client",
        "-c",
        &client.name,
        "-t",
        window,
        ";",
        "select-pane",
        "-t",
        &to,
    ];
    local_tmux(config, &args, DEADLINE).ok_or("that place is gone")?;
    // The chain is over: the next `next` begins another from there.
    set(config, &var, Some(&now));
    set(config, &format!("DANEEL_NEXT_{pid}"), None);
    Ok(())
}

/// The client goes to that pane: here, or in a tab of this tmux when it is another machine's (the panel's Enter, `prefix a`, the palette).
pub fn show(config: &Config, host: &str, server: ServerId, pane: i64) -> Result<(), &'static str> {
    if config.self_name.as_deref() == Some(host) {
        return open(config, server.pid, pane);
    }
    let found = config.enabled_hosts().find(|c| c.name == host);
    let found = found.ok_or("that machine is not in this configuration")?;
    join(
        config,
        found,
        &format!("{}-{}", server.pid, server.start_time),
        pane,
    )
}

/// Which prefix keys of this tmux run which of Daneel's actions, from what is bound (`list-keys -T prefix`): a key is shown only where it is
/// there. By action id; the first key found for each.
pub fn keys(config: &Config) -> Vec<(String, &'static str)> {
    let all = local_tmux(config, &["list-keys", "-T", "prefix"], DEADLINE);
    bound(&all.unwrap_or_default())
}

fn bound(list: &str) -> Vec<(String, &'static str)> {
    const VERBS: [(&str, &str); 4] = [
        ("next", "client.next"),
        ("back", "client.back"),
        ("panel", "panel.show"),
        ("palette", "palette.show"),
    ];
    let mut out: Vec<(String, &'static str)> = Vec::new();
    for l in list.lines() {
        // bind-key [-r] -T prefix KEY COMMAND…
        let mut w = l.split_whitespace().filter(|w| *w != "-r");
        let (Some("bind-key"), Some("-T"), Some("prefix"), Some(key)) =
            (w.next(), w.next(), w.next(), w.next())
        else {
            continue;
        };
        let words: Vec<&str> = w.collect();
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
            let more = rest.next().is_some_and(|w| !w.is_empty());
            VERBS.iter().find(|x| x.0 == v).filter(|_| !more)
        });
        if let Some((_, id)) = verb
            && !out.iter().any(|o| o.1 == *id)
        {
            out.push((key.to_owned(), id));
        }
    }
    out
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

#[cfg(test)]
mod tests {
    use super::bound;

    #[test]
    fn keys_from_what_tmux_lists() {
        // As tmux 3.7b lists them (measured with the bar's tmux.conf).
        let list = r##"bind-key    -T prefix ?       list-keys -N
bind-key    -T prefix a       run-shell -b "DANEEL_CLIENT='#{client_name}' /nix/store/x-daneel/bin/daneel next"
bind-key    -T prefix b       run-shell -b "DANEEL_CLIENT='#{client_name}' /nix/store/x-daneel/bin/daneel back"
bind-key -r -T prefix B       run-shell -b "daneel back"
bind-key    -T prefix g       if-shell -F "#{e|<|:#{client_width},140}" { run-shell -C "display-popup -E 'daneel panel'" }
bind-key    -T prefix y       run-shell -b /nix/store/y-yank/scripts/copy_line.sh
bind-key    -T prefix n       run-shell "notdaneel next"
bind-key    -T copy-mode a    run-shell "daneel next"
bind-key    -T prefix s       run-shell "daneel panel asks"
bind-key    -T prefix h       run-shell "daneel panel --host host-b"
bind-key    -T prefix v       run-shell "/bin/daneel --config /c/f.json palette""##;
        let got = bound(list);
        assert_eq!(
            got,
            [
                ("a".to_owned(), "client.next"),
                ("b".to_owned(), "client.back"),
                ("g".to_owned(), "panel.show"),
                ("v".to_owned(), "palette.show"),
            ]
        );
    }
}
