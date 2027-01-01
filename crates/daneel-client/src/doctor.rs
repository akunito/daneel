use crate::{Answers, Report, ask_all, verdict};
use daneel_core::config::{Config, Contrast, Host};
use daneel_core::{Code, Error};
use daneel_json::Value;
use daneel_transport::{Agents, Role};
use std::fmt::Write;
use std::path::Path;
use std::time::Duration;

/// The one tmux version Daneel supports: the `tmux` line of `nix/versions.txt` (`tmux-next` is the candidate, or while there is none the version just left).
pub fn supported_tmux() -> Option<&'static str> {
    static FILE: &str = include_str!("../../../nix/versions.txt");
    tmux_line(FILE)
}

/// A tmux whose server can end, with every session: 3.8 while a menu is open for a pane that ends (docs/tmux-versions.md, item 69:
/// 23 of 25 on 3.8, 0 of 75 on 3.8a). Only the version is known here (the agent's hello): 3.8a without patch 0006 (respawn-window -k of a
/// window of two panes, nix/tmux-patches/README.md) cannot be told from a patched one, so nothing is said of it.
fn tmux_risk(version: &str) -> &'static str {
    if version == "3.8" {
        "; on 3.8 the server can end with every session when a pane ends while a menu is open for it (docs/tmux-versions.md, item 69)"
    } else {
        ""
    }
}

/// Without ssh.identity the service logs in with the person's own keys, which no host limits: the hosts it polls so (`data.own_keys`, one line).
/// `full`: the configuration the service runs; of `config`, the hosts checked now, `doctor --host` turns one on that may be off there.
fn own_keys<'c>(full: &'c Config, config: &Config) -> Vec<&'c str> {
    if full.ssh_identity.is_some() {
        return Vec::new();
    }
    full.enabled_hosts()
        .filter(|h| !h.local && config.hosts.iter().any(|c| c.name == h.name))
        .map(|h| h.name.as_str())
        .collect()
}

/// doctor's note when the tmux found on PATH (`tmux -V`) is not the supported one: the one the bar's lines that start `daneel` without a
/// PATH of their own run (most of them, bar.nix); the service's unit and a few lines name the module's pinned one.
pub(crate) fn tmux_program_note(said: Option<&str>, supported: Option<&str>) -> Option<String> {
    let (v, s) = (said?, supported?);
    (v != s).then(|| {
        format!(
            "warn  tmux: the tmux found on PATH here is tmux {v} (tmux -V), the one most of the bar's commands run; Daneel is tested only on {s}: the bar, the service and the tmux server they talk to should all be {s} (a client and a server of two versions may not understand each other)"
        )
    })
}

/// What `tmux -V` says here: the tmux found on PATH, which most of the bar's lines run (the service names its own). Alone, without `-S`: it asks no server.
fn tmux_program() -> Option<String> {
    let mut c = std::process::Command::new("tmux");
    c.arg("-V").env_remove("TMUX");
    let f = daneel_transport::run(&mut c, Duration::from_secs(2), 4096).ok()?;
    if !f.status.success() {
        return None;
    }
    let said = String::from_utf8_lossy(&f.stdout);
    let said = said.trim();
    Some(said.strip_prefix("tmux ").unwrap_or(said).to_owned())
}

fn tmux_line(file: &str) -> Option<&str> {
    for l in file.lines() {
        let mut w = l.split_whitespace();
        if w.next() == Some("tmux") {
            return w.next();
        }
    }
    None
}

/// Checks that every enabled host can be reached, has a compatible agent, and has tmux running. It changes nothing on a host; a running
/// service is told to try at once each host that answered (ANSWER d5a-park (b): one parked for a person may be mended).
pub fn doctor(config: &Config, runtime: Option<&Path>) -> Result<Report, Error> {
    let mut r = match doctor_of(config, config, runtime) {
        Ok(r) => r,
        // no host to check is still a failure, and the terminal's line, which needs no host, is still said (24 Dec: it never was)
        // and the prefix keys' clash lines, which are of the tmux server here, not of a host: `keys check` says them either way
        Err(e) if e.code == Code::NoHosts => {
            let mut text = format!("{}\n", e.message);
            let (clash, prefix_keys) = crate::prefix_keys::check(config);
            for l in &clash {
                text.push_str(l);
                text.push('\n');
            }
            let data = Value::object([("prefix_keys", prefix_keys)]);
            Report::new(text, data, Some((&e, e.code.exit())))
        }
        Err(e) => return Err(e),
    };
    // The terminal's matter, not Daneel's: a line, never a failure. Not in one host's report (`--host`), which is that host's.
    let last = crate::terminal::last();
    let line = crate::terminal::line(last.as_ref(), crate::utc_offset_cached());
    r.text.push_str(&line);
    r.text.push('\n');
    // the service's last fit of the bar (status::fit), and the tmux program here
    let budget = runtime.and_then(|rt| crate::service::budget(config, rt));
    let program = tmux_program();
    let notes = [
        budget.and_then(crate::status::Cut::line),
        tmux_program_note(program.as_deref(), supported_tmux()),
        crate::group::file_note(),
    ];
    for n in notes.into_iter().flatten() {
        r.text.push_str(&n);
        r.text.push('\n');
    }
    // the stop file of restart in place: every restart refused while it is there, and a restart cut off between its TERM and its end named
    let stopped = crate::restart::stopped_now();
    if let Some(l) = stopped
        .as_ref()
        .map(|s| stopped_line(s, crate::service::unix_now()))
    {
        r.text.push_str(&l);
        r.text.push('\n');
    }
    let said = last.map_or(Value::Null, |l| {
        Value::object([
            ("result", Value::from(l.answer.word())),
            ("terminal", Value::from(l.terminal().as_str())),
            ("at", Value::Int(l.at as i64)),
        ])
    });
    // an error's envelope carries the data of what did work
    if let Value::Object(top) = &mut r.json
        && let Some((_, Value::Object(data))) = top.iter_mut().find(|(k, _)| k == "data")
    {
        data.push(("shift_click".into(), said));
        data.push(("bar_budget".into(), crate::status::Cut::json(budget)));
        data.push((
            "tmux_program".into(),
            program.map_or(Value::Null, Value::from),
        ));
        data.push((
            "restart_stopped".into(),
            stopped.map_or(Value::Null, |(lines, left)| {
                Value::object([
                    ("lines", Value::Int(lines as i64)),
                    (
                        "left",
                        left.map_or(Value::Null, |l| {
                            Value::object([
                                ("host", Value::from(l.host.as_str())),
                                ("pane", Value::Int(i64::from(l.pane))),
                                ("at", Value::Int(l.at)),
                                ("resume", Value::from(l.resume.as_str())),
                                ("stage", l.stage.as_deref().map_or(Value::Null, Value::from)),
                            ])
                        }),
                    ),
                ])
            }),
        ));
    }
    Ok(r)
}

/// The stop file's line: what is left where a restart was cut off, else that it is there. `now`: Unix seconds.
fn stopped_line((lines, left): &(usize, Option<crate::restart::Left>), now: i64) -> String {
    match left {
        Some(l) if l.stage.is_some() => {
            let stage = l.stage.as_deref().unwrap_or_default();
            let what = match stage {
                "end" => "its Claude still ran after its one TERM and was left as it is".to_owned(),
                "compare" => "it came back, but not as it was (its model, effort or permission mode): look at the pane".to_owned(),
                "refused" => "nothing was ended (the line written before its TERM could not be taken away)".to_owned(),
                _ => format!(
                    "the pane may be dead, a bare shell, or show the command to resume. To resume its conversation there: tmux respawn-pane -t %{p} \"$SHELL\" -l if it is dead, run in it {r} (not if Claude runs there already), and if its move mark is still on, tmux set -pu -t %{p} @daneel_moving \\; set -pu -t %{p} remain-on-exit",
                    p = l.pane,
                    r = l.resume
                ),
            };
            format!(
                "warn  restart: the restart in place of pane %{} of {} stopped at {stage} {} min ago: {what}; every restart is refused until daneel restart clear",
                l.pane,
                l.host,
                now.saturating_sub(l.at) / 60
            )
        }
        Some(l) => {
            let age = now.saturating_sub(l.at);
            // the service answers a restart within RESTART_MOST: a line younger than that may be one still going on
            let going = if age < crate::service::RESTART_MOST.as_secs() as i64 {
                "; or it is still going on: look again in a few minutes"
            } else {
                ""
            };
            format!(
                "warn  restart: a restart in place of pane %{p} of {h} wrote its line before its TERM {m} min ago and never ended (its service stopped, was killed or crashed{going}): the pane may be dead or a bare shell, its move mark and remain-on-exit still on. To resume its conversation there: tmux respawn-pane -t %{p} \"$SHELL\" -l if it is dead, run in it {r} (not if Claude runs there already), then tmux set -pu -t %{p} @daneel_moving \\; set -pu -t %{p} remain-on-exit; every restart is refused until daneel restart clear",
                p = l.pane,
                h = l.host,
                m = age / 60,
                r = l.resume
            )
        }
        None => format!(
            "warn  restart: a restart in place stopped ({lines} {} in the stop file): every restart is refused until daneel restart clear",
            if *lines == 1 { "line" } else { "lines" }
        ),
    }
}

/// `doctor --host NAME`: that host only, an off one too (a host being added joins off until this passes). The service is told with the
/// unchanged configuration: its request carries the hash, and the changed one would be refused.
pub fn doctor_host(full: &Config, name: &str, runtime: Option<&Path>) -> Result<Report, Error> {
    let mut one = full.clone();
    one.hosts.retain(|x| x.name == name);
    let Some(h) = one.hosts.first_mut() else {
        return Err(Error::new(
            Code::Usage,
            format!("no host {name:?} in the configuration"),
        ));
    };
    h.enabled = true;
    doctor_of(full, &one, runtime)
}

fn doctor_of(full: &Config, config: &Config, runtime: Option<&Path>) -> Result<Report, Error> {
    let answers = ask_all(config, Role::Check, runtime, "hello")?;
    // What the running service last heard from each host over its own connection: a forced command is read when that connection was made, so
    // after a deploy it may still run the agent of before until it is renewed (transport ssh.rs RENEW_AFTER).
    let heard = runtime.and_then(|rt| crate::service::cached(full, rt));
    let heard_agent = |name: &str| -> Option<String> {
        heard
            .as_ref()?
            .json
            .get("data")?
            .get("hosts")?
            .as_array()?
            .iter()
            .find(|h| h.get("host").and_then(Value::as_str) == Some(name))?
            .get("agent")?
            .as_str()
            .map(str::to_owned)
    };
    let mut text = String::new();
    let mut checks = Vec::with_capacity(answers.len());
    let mut errors = Vec::new();
    let mut skew = String::new();
    let mut skewed = Vec::new();
    let mut crash = Vec::new();
    let supported = supported_tmux();
    for (host, answer) in &answers {
        let result = answer
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|r| match &r.server {
                Some(s) => Ok((r, s)),
                // A tmux server restores its sessions when it starts, so when to start one is for a person to say.
                None => {
                    let place = if host.local {
                        match daneel_transport::local_socket(config) {
                            Some(s) => format!(" on {}", s.display()),
                            None => " where tmux.socket, TMUX, TMUX_TMPDIR or XDG_RUNTIME_DIR say"
                                .into(),
                        }
                    } else {
                        String::new()
                    };
                    let m = format!("no tmux server is running{place}");
                    Err(Error::new(Code::TmuxDown, m)
                        .says(&daneel_i18n::errors::START_TMUX_ON, &[&host.name]))
                }
            });
        let name = ("host", Value::from(host.name.as_str()));
        match result {
            Ok((r, s)) => {
                // ANSWER d5a-park (b): it answers now, so a service that parked it for a person tries it at once (no service: nothing to do)
                if let Some(rt) = runtime {
                    let _ = crate::connect_now(full, rt, &host.name);
                }
                let _ = writeln!(
                    text,
                    "ok    {}: agent {}, tmux {}",
                    host.name, r.agent.version, s.version
                );
                if !tmux_risk(&s.version).is_empty() {
                    crash.push(Value::from(host.name.as_str()));
                }
                if let Some(v) = supported.filter(|v| *v != s.version) {
                    skewed.push(Value::from(host.name.as_str()));
                    let _ = writeln!(
                        skew,
                        "warn  tmux: {} runs tmux {}; Daneel supports {v} only: restart that tmux server after its package is {v} (it keeps its sessions only if a resurrect/continuum setup saves them){}",
                        host.name,
                        s.version,
                        tmux_risk(&s.version)
                    );
                }
                // a local or streamed host's agent is this program's own, sent with each call: nothing to renew there
                let service_agent = (!host.local && !host.streamed)
                    .then(|| heard_agent(&host.name))
                    .flatten()
                    .filter(|v| *v != r.agent.version);
                if let Some(old) = &service_agent {
                    let _ = writeln!(
                        text,
                        "warn  {}: the service still polls agent {old} over its own connection, a new one gets {}: it renews that connection within 15 minutes (or restart the service)",
                        host.name, r.agent.version
                    );
                }
                let hooks = hooks_of(
                    heard.as_ref().map(|h| &h.json),
                    &host.name,
                    crate::service::answer_limit(full),
                );
                // a host that is off (the add-host popup asks doctor_host of one) is polled by no service: nothing to say of it
                let polled = full.hosts.iter().any(|h| h.name == host.name && h.enabled);
                if let Some(l) = hooks.line(&host.name).filter(|_| polled) {
                    text.push_str(&l);
                    text.push('\n');
                }
                checks.push(Value::object([
                    name,
                    ("ok", Value::Bool(true)),
                    ("agent", Value::from(r.agent.version.as_str())),
                    ("tmux", Value::from(s.version.as_str())),
                    (
                        "service_agent",
                        service_agent.map_or(Value::Null, Value::from),
                    ),
                    ("hooks", hooks.json()),
                ]));
            }
            Err(e) => {
                let _ = writeln!(text, "FAIL  {}: {e}", host.name);
                if let Some(h) = e.to_do() {
                    let _ = writeln!(text, "      for you to do: {h}");
                }
                checks.push(Value::object([
                    name,
                    ("ok", Value::Bool(false)),
                    ("error", e.to_json()),
                ]));
                errors.push((host.name.clone(), e));
            }
        }
    }
    text.push_str(&skew);
    let own = own_keys(full, config);
    if !own.is_empty() {
        let _ = writeln!(
            text,
            "warn  ssh: the service logs in to {} with your own ssh keys, and can do there whatever you can: give it a key of its own (ssh.identity) and limit that key on each host (docs/install.md); a streamed host needs the agent installed first",
            own.join(", ")
        );
    }
    // Another key or certificate of the ssh configuration is a login without the forced command, which nobody would notice. A warning: the host answers.
    let mut besides = Vec::new();
    for (host, keys) in other_keys(config, &answers) {
        let (what, keys) = match keys {
            Some(k) if k.is_empty() => continue,
            Some(k) => {
                // out of a file that may be shared or included: no control characters to the terminal
                let k: Vec<String> = k.iter().map(|k| daneel_proto::clean(k)).collect();
                let what = format!(
                    "ssh may log in there with {} too, not only with ssh.identity: its configuration names it for this host (docs/configuration.md, ssh.identity, keeps it to your own logins)",
                    k.join(", ")
                );
                (
                    what,
                    Value::Array(k.iter().map(|k| Value::from(k.as_str())).collect()),
                )
            }
            None => (
                "ssh -G did not say what it would log in there with: not checked".to_owned(),
                Value::Null,
            ),
        };
        besides.push(Value::object([
            ("host", Value::from(host.name.as_str())),
            ("keys", keys),
        ]));
        let _ = writeln!(text, "warn  ssh: {}: {what}", host.name);
    }
    // board 38: the keys check is doctor's too. A warning, not a failure: the panel works, that action is only out of reach of a key.
    let keyless: Vec<&str> = config
        .keys
        .keyless()
        .chain(config.prefix_keys.keyless())
        .collect();
    for (_, t) in config
        .keys
        .check(config.keys_preset.0, &config.prefix_keys)
        .into_iter()
        .filter(|(ok, _)| !ok)
    {
        let _ = writeln!(
            text,
            "warn  keys: {t} (daneel keys check, daneel settings keys)"
        );
    }
    // the prefix keys against the server's table (prefix_keys.rs): lines that leave doctor green
    let (clash, prefix_keys) = crate::prefix_keys::check(config);
    for l in &clash {
        text.push_str(l);
        text.push('\n');
    }
    // board 39: a token under the floor is a warning unless theme.contrast is off
    if config.theme.contrast != Contrast::Off {
        for l in &theme_low(config) {
            let _ = writeln!(
                text,
                "warn  theme: {} · {} · daneel theme check",
                theme_said(l),
                l.3
            );
        }
    }
    // the running server, not the installed tmux: the room its layout found out (`bar_layout::ROOM`), one a restart away from 13
    let (rows, room) = (config.bar.rows_max, crate::bar_layout::STOCK_ROOM - 1);
    let ask = ["show-options", "-gqv", crate::bar_layout::ROOM];
    if u16::from(rows) > room
        && daneel_transport::local_tmux(config, &ask, Duration::from_secs(2))
            .is_some_and(|r| r.trim() == "5")
    {
        let _ = writeln!(
            text,
            "warn  bar: bar.rows_max is {rows}, and the running tmux server has room for {room} lines of tabs (a stock tmux, or one not restarted since the patched one): the wheel on the bar scrolls the rest"
        );
    }
    // what a click, a key or a popup starts by name is looked for on the tmux server's PATH, not this shell's
    // the whole global environment in one call: no answer (a busy server, none) says nothing; an answer without PATH= (unset, `-PATH`)
    // means its jobs get sh's own default, which is said (audit: two calls, a timeout of the second read as no PATH)
    let env =
        daneel_transport::local_tmux(config, &["show-environment", "-g"], Duration::from_secs(2));
    match env.as_deref().map(server_path) {
        Some(Some(path)) => {
            let here = std::env::var_os("PATH").unwrap_or_default();
            for l in path_gaps(config, std::ffi::OsStr::new(path), &here) {
                text.push_str(&l);
                text.push('\n');
            }
        }
        Some(None) => text.push_str(
            "warn  path: the tmux server has no PATH of its own: what a click, a key or a popup starts finds only what sh's default PATH holds; set one where tmux is started\n",
        ),
        None => {}
    }
    let (hook_line, hook) = prompt_hook(config);
    if let Some(l) = &hook_line {
        text.push_str(l);
        text.push('\n');
    }
    let held = held_exit(config);
    let sock = (!held.is_empty())
        .then(|| daneel_transport::local_socket(config))
        .flatten();
    for (pane, own) in &held {
        text.push_str(&held_line(*pane, own, sock.as_deref()));
        text.push('\n');
    }
    let data = Value::object([
        ("hosts", Value::Array(checks)),
        ("prompt_hook", hook),
        (
            "held_exit",
            Value::Array(
                held.iter()
                    .map(|(p, own)| {
                        Value::object([
                            ("pane", Value::Int(i64::from(*p))),
                            ("own", Value::from(own.as_str())),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("tmux_other", Value::Array(skewed)),
        ("tmux_menu_crash", Value::Array(crash)),
        (
            "own_keys",
            Value::Array(own.iter().map(|n| Value::from(*n)).collect()),
        ),
        ("other_keys", Value::Array(besides)),
        (
            "keyless",
            Value::Array(keyless.iter().map(|n| Value::from(*n)).collect()),
        ),
        ("prefix_keys", prefix_keys),
    ]);
    let mut r = Report::new(
        text,
        data,
        verdict(errors.iter().map(|(_, e)| e), answers.len()),
    );
    r.failed = errors;
    Ok(r)
}

/// What Claude Code's user settings (`$CLAUDE_CONFIG_DIR/settings.json`, else `~/.claude/settings.json`; a project's own, a local or a
/// managed file are not looked at) wire of the agent's `prompt-hook`: for Stop, for UserPromptSubmit, and whether `disableAllHooks` turns
/// them all off. None: no hook command runs it, or the file cannot be read.
struct Wired {
    stop: bool,
    prompt: bool,
    disabled: bool,
}

fn hook_wired() -> Option<Wired> {
    let v = crate::restart::claude_settings(&crate::usage::projects()?)?;
    let runs = |entries: &Value| {
        entries.as_array().is_some_and(|a| {
            a.iter().any(|e| {
                e.get("hooks").and_then(Value::as_array).is_some_and(|h| {
                    h.iter().any(|c| {
                        c.get("command")
                            .and_then(Value::as_str)
                            .is_some_and(|c| c.contains("daneel-agent prompt-hook"))
                    })
                })
            })
        })
    };
    let (mut any, mut stop, mut prompt) = (false, false, false);
    for (event, entries) in v.get("hooks")?.as_object()? {
        if runs(entries) {
            any = true;
            stop |= event == "Stop";
            prompt |= event == "UserPromptSubmit";
        }
    }
    let disabled = v.get("disableAllHooks").and_then(Value::as_bool) == Some(true);
    any.then_some(Wired {
        stop,
        prompt,
        disabled,
    })
}

/// Whether a machine's agent hooks report, from what the service last heard of it (`ls`'s answer: no call of its own): of its live agents
/// in front, those with a state (`why` in_front; a wrapper's or one of before with a state too) against those without (`no_state`). Daneel
/// sets no `@claude` itself (its prompt-hook keeps turns and roles only): a person's hook does, and with the hooks the docs describe a Claude
/// has none until its first prompt and none again after a /clear, so "no state" is often just that; an OpenCode has none without a plugin
/// of its own. Blind where a program is not named as an agent (a wrapper's shell in front with no state, macOS's node), and with a service
/// of before the `why` word. Cannot tell: the service did not answer, the machine is not in its answer, or its answer failed or is older
/// than the service's own limit (service.rs `answer_limit`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Hooks {
    All(usize),
    /// said, of, the programs of the silent ones (each once)
    Some(usize, usize, Vec<String>),
    None(usize, Vec<String>),
    NoAgent,
    CannotTell(&'static str),
}

fn hooks_of(heard: Option<&Value>, name: &str, fresh: Duration) -> Hooks {
    let Some(heard) = heard else {
        return Hooks::CannotTell(
            "the service did not answer: none running, another configuration, still starting, or a poll is late there",
        );
    };
    let host = heard
        .get("data")
        .and_then(|d| d.get("hosts"))
        .and_then(Value::as_array)
        .and_then(|hs| {
            hs.iter()
                .find(|h| h.get("host").and_then(Value::as_str) == Some(name))
        });
    let Some(host) = host else {
        return Hooks::CannotTell("not in the service's answer");
    };
    let fresh_ms = i64::try_from(fresh.as_millis()).unwrap_or(i64::MAX);
    if host.get("ok").and_then(Value::as_bool) != Some(true)
        || host
            .get("age_ms")
            .and_then(Value::as_i64)
            .is_none_or(|age| age > fresh_ms)
    {
        return Hooks::CannotTell("no fresh answer in the service");
    }
    // a pane counts once: in a session group list-panes -a repeats it for every session
    let mut seen: Vec<i64> = Vec::new();
    let (mut said, mut silent) = (0, 0);
    let mut programs: Vec<String> = Vec::new();
    for p in host
        .get("panes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(id) = p.get("pane_id").and_then(Value::as_i64) else {
            continue;
        };
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        match p.get("why").and_then(Value::as_str) {
            Some("in_front" | "wrapper" | "not_said" | "not_in_front") => said += 1,
            Some("no_state") => {
                silent += 1;
                // another machine's text: no control or invisible character (config::unseen, the group name's rule), 32 columns at
                // most, three names (`…` past them)
                let (mut c, mut cols, mut buf) = (String::new(), 0, [0u8; 4]);
                for ch in p
                    .get("command")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .chars()
                {
                    if ch.is_control() || daneel_core::config::unseen(ch) {
                        continue;
                    }
                    cols += daneel_term::columns(ch.encode_utf8(&mut buf));
                    if cols > 32 {
                        break;
                    }
                    c.push(ch);
                }
                if !c.is_empty() && !programs.contains(&c) {
                    if programs.len() < 3 {
                        programs.push(c);
                    } else if programs.len() == 3 {
                        programs.push("…".to_owned());
                    }
                }
            }
            _ => {}
        }
    }
    match (said, silent) {
        (0, 0) => Hooks::NoAgent,
        (n, 0) => Hooks::All(n),
        (0, n) => Hooks::None(n, programs),
        (n, m) => Hooks::Some(n, n + m, programs),
    }
}

impl Hooks {
    fn json(&self) -> Value {
        let (report, said, of, why) = match *self {
            Hooks::All(n) => ("all", n, n, ""),
            Hooks::Some(n, of, _) => ("some", n, of, ""),
            Hooks::None(of, _) => ("none", 0, of, ""),
            Hooks::NoAgent => ("cannot_tell", 0, 0, "no live agent there"),
            Hooks::CannotTell(why) => ("cannot_tell", 0, 0, why),
        };
        let n = |n: usize| Value::Int(n as i64);
        Value::object([
            ("report", Value::from(report)),
            ("said", n(said)),
            ("agents", n(of)),
            (
                "programs",
                match self {
                    Hooks::Some(_, _, p) | Hooks::None(_, p) => {
                        Value::Array(p.iter().map(|s| Value::from(s.as_str())).collect())
                    }
                    _ => Value::Array(Vec::new()),
                },
            ),
            (
                "why",
                if why.is_empty() {
                    Value::Null
                } else {
                    Value::from(why)
                },
            ),
        ])
    }

    /// Doctor's line; none where every agent there says its state or there is nothing to tell by (no line for a machine without agents).
    fn line(&self, host: &str) -> Option<String> {
        let which = |p: &[String]| {
            if p.is_empty() {
                String::new()
            } else {
                format!(" ({})", p.join(", "))
            }
        };
        match self {
            Hooks::All(_) | Hooks::NoAgent => None,
            Hooks::Some(n, of, p) => Some(format!(
                "warn  {host}: hooks: {n} of its {of} agents say a state; the other {}{} {} none yet: started or cleared with no prompt since, started before the hooks were wired, or their hooks do not run; the panel shows them with no state",
                of - n,
                which(p),
                if of - n == 1 { "has" } else { "have" }
            )),
            Hooks::None(1, p) => Some(format!(
                "warn  {host}: hooks: its one agent{} says no state: it has had no prompt since it started or was cleared, or no hook that sets one runs there (not wired, or failing without a word); the panel shows it with no state",
                which(p)
            )),
            Hooks::None(of, p) => Some(format!(
                "warn  {host}: hooks: none of its {of} agents{} says a state: none has had a prompt since it started or was cleared, or no hook that sets one runs there (not wired, or failing without a word); the panel shows them with no state",
                which(p)
            )),
            Hooks::CannotTell(why) => Some(format!("info  {host}: hooks: cannot tell ({why})")),
        }
    }
}

/// This machine's panes that keep remain-on-exit on after an end whose answer was lost (the agent's `unmark-moved … hold`): `@daneel_hold_exit`
/// is the pane's own value (`-`: unset). Nothing in the poll gives it back; the next restart or move of that pane does, or the person with
/// the line `held_line` says. One tmux call; none where tmux does not answer.
fn held_exit(config: &Config) -> Vec<(u32, String)> {
    let Some(out) = daneel_transport::local_tmux(
        config,
        &["list-panes", "-a", "-F", "#{pane_id}\t#{@daneel_hold_exit}"],
        Duration::from_secs(2),
    ) else {
        return Vec::new();
    };
    let mut held: Vec<(u32, String)> = Vec::new();
    for l in out.lines() {
        let Some((id, own)) = l.split_once('\t') else {
            continue;
        };
        let Some(id) = id.strip_prefix('%').and_then(|n| n.parse().ok()) else {
            continue;
        };
        // a pane listed by each session of a group once; only the values the agent writes
        if matches!(own, "-" | "on" | "off" | "failed" | "key" | "failed-key")
            && !held.iter().any(|h| h.0 == id)
        {
            held.push((id, own.to_owned()));
        }
    }
    held
}

/// `sock`: the socket of the server that was read (local_socket: tmux.socket, else `$TMUX`'s or the default path): the line must reach that
/// server, not another one, whose `%N` is another pane (audit of the hold, L2).
fn held_line(pane: u32, own: &str, sock: Option<&std::path::Path>) -> String {
    let tmux = match sock {
        Some(s) => format!(
            "tmux -S '{}'",
            s.display().to_string().replace('\'', "'\\''")
        ),
        None => "tmux".to_owned(),
    };
    let back = if own == "-" {
        format!("set-option -pu -t %{pane} remain-on-exit")
    } else {
        format!("set-option -p -t %{pane} remain-on-exit {own}")
    };
    format!(
        "warn  hold: pane %{pane} keeps remain-on-exit on after a restart or move whose end was not answered or did not end in its wait, so that its Claude, should it end later, leaves the pane and its text; once you have seen it, give it back: {tmux} {back} \\; set-option -pu -t %{pane} @daneel_hold_exit"
    )
}

/// The prompt hook fails open without a word (it exits 0 where it finds no tmux or jq on the PATH Claude Code gives its hooks), and
/// without a turn's record restart in place refuses every pane: where Claude Code's settings wire it, a Claude pane of this machine (by
/// restart's rule: claude or bwrap with a conversation, no OpenCode, no view) has had a turn (its prompt is there, or it is done) and none
/// has a record of its own conversation, one line says so; also where the settings wire it but not for Stop or UserPromptSubmit, or turn
/// all hooks off. Nothing before a pane's first turn (a fresh session, or every one after a tmux server's restart: their options went with
/// it). Its JSON: null where nothing wires it.
fn prompt_hook(config: &Config) -> (Option<String>, Value) {
    let Some(w) = hook_wired() else {
        return (None, Value::Null);
    };
    let format = crate::restart::pane_format();
    let panes = daneel_transport::local_tmux(
        config,
        &["list-panes", "-a", "-F", &format],
        Duration::from_secs(2),
    );
    let (mut idle, mut turned, mut with_prompt, mut with_stop) = (0i64, 0i64, 0i64, 0i64);
    for l in panes.as_deref().unwrap_or("").lines() {
        let Some(p) = crate::restart::pane_said(l) else {
            continue;
        };
        let claude = !p.dead
            && (p.command == "claude" || p.command == "bwrap")
            && !p.session.is_empty()
            && p.opencode.is_empty()
            && !p.view;
        if !claude || !matches!(p.state.as_str(), "idle" | "done") {
            continue;
        }
        idle += 1;
        // a record of this conversation in a record's shape (ten words, `1` first, its third the session), not one before that a broken
        // hook could not clear; not restart's whole rule, so that a later turn interrupted (no Stop) or a prompt held is no alarm (a first
        // turn interrupted, with a hook that marks the pane idle, still is: accepted)
        let mut words = p.stop.split(' ');
        let own = p.stop.split(' ').count() == 10
            && words.next() == Some("1")
            && words.nth(1) == Some(p.session.as_str());
        // a prompt a hold refused (`SESSION ID held`) had no turn
        let prompt = !p.prompt.is_empty() && !p.prompt.ends_with(" held");
        turned += i64::from(prompt || own || p.state == "done");
        with_prompt += i64::from(prompt);
        with_stop += i64::from(own);
    }
    let data = Value::object([
        ("stop_wired", Value::Bool(w.stop)),
        ("prompt_wired", Value::Bool(w.prompt)),
        ("disabled", Value::Bool(w.disabled)),
        ("read", Value::Bool(panes.is_some())),
        ("idle", Value::Int(idle)),
        ("turned", Value::Int(turned)),
        ("with_prompt", Value::Int(with_prompt)),
        ("with_stop", Value::Int(with_stop)),
    ]);
    let head = "warn  hook: Claude Code's settings wire daneel-agent prompt-hook";
    // a fact of the file, said whatever the panes show: with every hook off none of them ever shows a turn
    if w.disabled {
        return (
            Some(format!(
                "{head}, but disableAllHooks is set in the same file: no hook runs, no turn's record is written, and restart in place refuses every pane"
            )),
            data,
        );
    }
    if panes.is_none() || turned == 0 {
        return (None, data);
    }
    let wire = "wire it for UserPromptSubmit, SessionStart and Stop (docs/configuration.md)";
    let s = if turned == 1 { "" } else { "s" };
    let line = if !w.stop {
        format!(
            "{head}, but not for Stop: no turn's record is written, and restart in place refuses every pane; {wire}"
        )
    } else if !w.prompt {
        format!(
            "{head}, but not for UserPromptSubmit: its turns' records never match a prompt, and restart in place refuses every pane; {wire}"
        )
    } else if with_stop > 0 {
        return (None, data);
    } else if with_prompt == 0 {
        format!(
            "{head}, and none of the {turned} Claude pane{s} here that had a turn has a turn's record, no prompt's either: the hook fails open without a word, most likely for want of tmux or jq on the PATH Claude Code gives its hooks, or no turn has ended since it was wired (a session started before keeps the hooks it started with); restart in place refuses every pane until it writes"
        )
    } else {
        format!(
            "{head}, and its prompts are recorded, but none of the {turned} Claude pane{s} here that had a turn has a record of its own conversation: its Stop does not reach the pane (Stop's input may lack a field the record needs: measured on Claude Code 2.1.354 only, or a Stop hook of its own fails); restart in place refuses every pane until it writes"
        )
    };
    (Some(line), data)
}

/// The PATH of `show-environment -g`'s lines, if it has one set.
fn server_path(env: &str) -> Option<&str> {
    env.lines().find_map(|l| l.strip_prefix("PATH="))
}

/// The programs that a click, a key or a popup starts by a bare name (each with the setting that names it), as of 30 Dec: ssh; tmux (every
/// call to this machine's server); ps (whether a shared connection's master is ssh, a tab's Restart); date (an export's time, the menus'
/// times: clock.rs); systemctl (the settings' Apply, Linux: found in the places systemd puts it too, start.rs SYSTEMCTL_AT); the sync
/// program. curl, notify-send and busctl run in the service only, which has a PATH of its own (the Home Manager module's service.path). ssh and tmux are warned of always; the others only where this shell has them (one this machine does
/// not have at all is not warned of). A session's own PATH (set-environment -t) is not looked at.
fn path_gaps(config: &Config, server: &std::ffi::OsStr, here: &std::ffi::OsStr) -> Vec<String> {
    path_gaps_with(config, server, here, &crate::start::SYSTEMCTL_AT)
}

/// `path_gaps` with these places for systemctl.
fn path_gaps_with(
    config: &Config,
    server: &std::ffi::OsStr,
    here: &std::ffi::OsStr,
    systemctl_at: &[&str],
) -> Vec<String> {
    let on = |path: &std::ffi::OsStr, name: &str| {
        use std::os::unix::fs::PermissionsExt;
        std::env::split_paths(path).any(|d| {
            d.is_absolute()
                && std::fs::metadata(d.join(name))
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    };
    let sync = config.sync_command.as_deref().filter(|c| !c.contains('/'));
    let named = [
        (Some(config.ssh_program.as_str()), Some("ssh.program"), true),
        (Some("tmux"), None, true),
        (Some("ps"), None, false),
        (Some("date"), None, false),
        (
            cfg!(target_os = "linux").then_some("systemctl"),
            None,
            false,
        ),
        (sync, Some("sync.command"), false),
    ];
    let mut out = Vec::new();
    for (name, setting, needed) in named {
        let Some(name) = name.filter(|n| !n.contains('/')) else {
            continue;
        };
        if on(server, name)
            || !(needed || on(here, name))
            || (name == "systemctl" && crate::start::systemctl_in(server, systemctl_at).is_some())
        {
            continue;
        }
        let to_do = match setting {
            Some(s) => format!("set {s} to its full path"),
            None => "add its folder to the PATH the tmux server starts with".to_owned(),
        };
        out.push(format!(
            "warn  path: {name} is not on the tmux server's PATH, which a click, a key or a popup has (a shell's may have it): {to_do}"
        ));
    }
    out
}

/// `Agents::other_keys` of each host, all at once: a `Match exec` of the ssh configuration may take its time.
fn other_keys<'h>(config: &Config, answers: &Answers<'h>) -> Vec<(&'h Host, Option<Vec<String>>)> {
    if config.ssh_identity.is_none() {
        return Vec::new();
    }
    let agents = Agents::new(config, Role::Check, None);
    let agents = &agents;
    std::thread::scope(|s| {
        let threads: Vec<_> = answers
            .iter()
            .map(|(h, _)| std::thread::Builder::new().spawn_scoped(s, move || agents.other_keys(h)))
            .collect();
        let said = threads
            .into_iter()
            .map(|t| t.ok().and_then(|t| t.join().ok()).flatten());
        answers.iter().map(|(h, _)| *h).zip(said).collect()
    })
}

/// `daneel keys check` (board 38): the panel's keys against their preset. Its warnings leave it green, as doctor's do: the panel works.
pub fn keys_check(config: &Config) -> Report {
    let checks = config.keys.check(config.keys_preset.0, &config.prefix_keys);
    let mut text = String::new();
    for (ok, t) in &checks {
        let _ = writeln!(text, "{} {t}", if *ok { "✓" } else { "⚠" });
    }
    let rows = checks
        .iter()
        .map(|(ok, t)| Value::object([("ok", Value::Bool(*ok)), ("text", Value::from(t.as_str()))]))
        .collect();
    // and the prefix keys against the server's table, as doctor says them
    let (clash, prefix_keys) = crate::prefix_keys::check(config);
    for l in &clash {
        text.push_str(l);
        text.push('\n');
    }
    let data = Value::object([
        ("preset", Value::from(config.keys_preset.0)),
        ("checks", Value::Array(rows)),
        ("prefix_keys", prefix_keys),
    ]);
    Report::new(text, data, None)
}

/// The low pairs, once: (ink, ground, ratio, the token to change), the ratio cut as `theme::shown` says.
fn theme_low(config: &Config) -> Vec<(&'static str, &'static str, f64, String)> {
    let t = &config.theme;
    t.colours
        .low()
        .into_iter()
        .map(|(ink, ground, r)| {
            let at = [ink, daneel_core::theme::token_of(ground)]
                .into_iter()
                .find(|n| t.is_own(n));
            let at = at.map_or_else(
                || format!("theme.name = {}", t.name),
                |n| format!("theme.tokens.{n}"),
            );
            (ink, ground, daneel_core::theme::shown(r), at)
        })
        .collect()
}

/// `dim on status is 3.4, under 4.5`.
fn theme_said(low: &(&str, &str, f64, String)) -> String {
    format!(
        "{} on {} is {:.1}, under {}",
        low.0,
        low.1,
        low.2,
        daneel_core::theme::floor_of(low.0, low.1)
    )
}

/// `daneel theme check` (board 39): every ink against its grounds. Warnings leave it green, as `keys check`.
pub fn theme_check(config: &Config) -> Report {
    let t = &config.theme;
    let low = theme_low(config);
    let mut text = String::new();
    if low.is_empty() {
        let n = t.own.count_ones();
        let _ = writeln!(
            text,
            "✓ every ink is {} or more on its grounds ({}, {n} own token{})",
            daneel_core::theme::FLOOR,
            t.name,
            if n == 1 { "" } else { "s" }
        );
    }
    for l in &low {
        let _ = writeln!(text, "⚠ {} ({})", theme_said(l), l.3);
    }
    let rows = low
        .iter()
        .map(|(ink, ground, r, at)| {
            Value::object([
                ("ink", Value::from(*ink)),
                ("ground", Value::from(*ground)),
                ("ratio", Value::Float(*r)),
                ("token", Value::from(at.as_str())),
            ])
        })
        .collect();
    let own = daneel_core::theme::TOKENS
        .iter()
        .filter(|n| t.is_own(n))
        .map(|n| Value::from(*n))
        .collect();
    let data = Value::object([
        ("name", Value::from(t.name)),
        ("own", Value::Array(own)),
        ("low", Value::Array(rows)),
    ]);
    Report::new(text, data, None)
}

#[cfg(test)]
mod tests {
    /// The held pane's line gives back what the pane had: its own value, or unset for `-` (audit of the hold, L5), on the configured server
    /// where there is one (L2). Negative: with `-` read as a value the first assert is red.
    #[test]
    fn a_held_panes_line_gives_back_its_own_value_on_its_own_server() {
        let l = super::held_line(7, "-", None);
        assert!(
            l.contains("tmux set-option -pu -t %7 remain-on-exit \\; set-option -pu -t %7 @daneel_hold_exit"),
            "{l}"
        );
        let l = super::held_line(7, "off", Some(std::path::Path::new("/run/a b/s")));
        assert!(
            l.contains("tmux -S '/run/a b/s' set-option -p -t %7 remain-on-exit off \\;"),
            "{l}"
        );
    }

    use super::*;

    /// A machine's hooks by what the service heard: all, some, none or cannot tell, each pane once; a dead or ended agent and a shell tell
    /// nothing. Negatives: a pane repeated by a session group counts once; another machine's panes are not this one's.
    #[test]
    fn whether_a_machines_hooks_report() {
        let pane = |id: u32, why: &str, command: &str| {
            format!(r#"{{"pane_id":{id},"why":"{why}","command":"{command}"}}"#)
        };
        let heard = |current: bool, panes: &[String]| {
            daneel_json::parse(&format!(
                r#"{{"data":{{"hosts":[{{"host":"host-c","ok":true,"age_ms":1,"panes":[{}]}},{{"host":"host-b","ok":true,"age_ms":{},"panes":[{}]}}]}}}}"#,
                pane(9, "no_state", "claude"),
                if current { 1 } else { 9_000 },
                panes.join(",")
            ))
            .expect("JSON")
        };
        let fresh = Duration::from_secs(2);
        let of = |current: bool, panes: &[String]| {
            hooks_of(Some(&heard(current, panes)), "host-b", fresh)
        };
        let said = pane(1, "in_front", "claude");
        let silent = |id: u32, c: &str| pane(id, "no_state", c);
        let v = |p: &[&str]| p.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            of(true, &[said.clone(), pane(3, "wrapper", "bash")]),
            Hooks::All(2)
        );
        assert_eq!(
            of(
                true,
                &[
                    said.clone(),
                    silent(2, "opencode"),
                    silent(4, "claude"),
                    silent(5, "opencode")
                ]
            ),
            Hooks::Some(1, 4, v(&["opencode", "claude"]))
        );
        assert_eq!(
            of(true, &[silent(2, "claude"), silent(2, "claude")]),
            Hooks::None(1, v(&["claude"]))
        );
        assert_eq!(of(true, &[said.clone(), said.clone()]), Hooks::All(1));
        // another machine's names: no control or invisible character (U+202E turns the text around), 32 columns (a wide one is two),
        // three and `…`
        assert_eq!(
            of(
                true,
                &[
                    silent(2, "a\\u001b]52;c;x\\u0007\\u202e"),
                    silent(3, &"日".repeat(20)),
                    silent(4, "c"),
                    silent(5, "d"),
                    silent(6, "e")
                ]
            ),
            Hooks::None(5, v(&["a]52;c;x", &"日".repeat(16), "c", "…"]))
        );
        assert_eq!(
            of(
                true,
                &[
                    pane(4, "dead", "claude"),
                    pane(5, "ended", "bash"),
                    pane(6, "no_agent", "bash")
                ]
            ),
            Hooks::NoAgent
        );
        assert_eq!(
            of(false, std::slice::from_ref(&said)),
            Hooks::CannotTell("no fresh answer in the service")
        );
        assert_eq!(
            hooks_of(Some(&heard(true, &[])), "host-a", fresh),
            Hooks::CannotTell("not in the service's answer")
        );
        assert!(
            matches!(hooks_of(None, "host-b", fresh), Hooks::CannotTell(w) if w.starts_with("the service did not answer"))
        );
        // the words: a line for some, none and cannot tell, none for all and for a machine without agents
        assert!(Hooks::All(2).line("host-b").is_none());
        assert!(Hooks::NoAgent.line("host-b").is_none());
        let some = Hooks::Some(1, 3, v(&["opencode"]))
            .line("host-b")
            .expect("a line");
        assert!(
            some.starts_with("warn  host-b: hooks: 1 of its 3 agents say a state; the other 2 (opencode) have none yet: started or cleared"),
            "{some}"
        );
        let one_of = Hooks::Some(1, 2, Vec::new())
            .line("host-b")
            .expect("a line");
        assert!(one_of.contains("; the other 1 has none yet:"), "{one_of}");
        let j = Hooks::Some(1, 3, v(&["opencode"])).json();
        assert_eq!(
            j.get("programs").map(|p| p.to_string()).as_deref(),
            Some(r#"["opencode"]"#)
        );
        let one = Hooks::None(1, v(&["claude"]))
            .line("host-b")
            .expect("a line");
        assert!(
            one.starts_with(
                "warn  host-b: hooks: its one agent (claude) says no state: it has had no prompt"
            ),
            "{one}"
        );
        let none = Hooks::None(3, Vec::new()).line("host-b").expect("a line");
        assert!(
            none.contains("none of its 3 agents says a state: none has had a prompt"),
            "{none}"
        );
        assert_eq!(
            Hooks::CannotTell("x").line("host-b").as_deref(),
            Some("info  host-b: hooks: cannot tell (x)")
        );
        assert_eq!(
            Hooks::Some(1, 3, Vec::new()).json().to_string(),
            r#"{"report":"some","said":1,"agents":3,"programs":[],"why":null}"#
        );
        assert_eq!(
            Hooks::NoAgent.json().to_string(),
            r#"{"report":"cannot_tell","said":0,"agents":0,"programs":[],"why":"no live agent there"}"#
        );
    }

    /// A click's PATH is the tmux server's: what is on a shell's PATH and not on that one is warned of, with what to do; ssh and tmux even
    /// where neither has them; a full path never.
    #[test]
    fn what_a_click_starts_is_looked_for_on_the_servers_path() {
        let root = std::env::temp_dir().join(format!("dt-doctor-path-{}", std::process::id()));
        let (server, shell) = (root.join("server"), root.join("shell"));
        for (d, names) in [
            (&server, &["tmux"][..]),
            (&shell, &["ssh", "ps", "curl", "systemctl"][..]),
        ] {
            std::fs::create_dir_all(d).expect("mkdir");
            for n in names {
                use std::os::unix::fs::PermissionsExt;
                std::fs::write(d.join(n), "").expect("write");
                std::fs::set_permissions(d.join(n), std::fs::Permissions::from_mode(0o755))
                    .expect("chmod");
            }
        }
        let config = |json: &str| {
            daneel_core::config::from_value(daneel_json::parse(json).expect("JSON"))
                .expect("config")
        };
        let gaps = |c: &Config, server: &Path, shell: &Path| {
            path_gaps(c, server.as_os_str(), shell.as_os_str()).join("\n")
        };
        let plain = config("{}");
        let said = gaps(&plain, &server, &shell);
        // curl only in the service, which has a PATH of its own: never said, even where this shell has it
        assert!(!said.contains("curl"), "{said}");
        for name in ["ssh", "ps"] {
            assert!(
                said.contains(&format!(
                    "warn  path: {name} is not on the tmux server's PATH"
                )),
                "{said}"
            );
        }
        assert!(said.contains("ssh is not on the tmux server's PATH, which a click, a key or a popup has (a shell's may have it): set ssh.program to its full path"), "{said}");
        assert!(said.contains("ps is not on the tmux server's PATH, which a click, a key or a popup has (a shell's may have it): add its folder to the PATH the tmux server starts with"), "{said}");
        assert!(
            !said.contains("tmux is not") && !said.contains("date is not"),
            "{said}"
        );
        // neither has tmux: still said; a full path of ssh: never
        let full = config(r#"{"ssh":{"program":"/opt/ssh/bin/ssh"}}"#);
        let said = gaps(&full, &shell, &shell);
        assert!(
            said.contains("tmux is not") && !said.contains("ssh"),
            "{said}"
        );
        // systemctl: said where it is in none of the places systemd puts it, not where one has it
        if cfg!(target_os = "linux") {
            let none =
                path_gaps_with(&plain, server.as_os_str(), shell.as_os_str(), &[]).join("\n");
            assert!(
                none.contains("systemctl is not on the tmux server's PATH"),
                "{none}"
            );
            let at = shell.to_str().expect("UTF-8");
            let found =
                path_gaps_with(&plain, server.as_os_str(), shell.as_os_str(), &[at]).join("\n");
            assert!(!found.contains("systemctl"), "{found}");
            assert_eq!(
                crate::start::systemctl_in(server.as_os_str(), &[at]),
                Some(shell.join("systemctl"))
            );
            assert_eq!(crate::start::systemctl_in(server.as_os_str(), &[]), None);
        }
        // on the server's PATH: nothing
        assert_eq!(
            gaps(&plain, &shell, &shell),
            "warn  path: tmux is not on the tmux server's PATH, which a click, a key or a popup has (a shell's may have it): add its folder to the PATH the tmux server starts with"
        );
        assert_eq!(server_path("HOME=/h\nPATH=/a:/b\nTERM=x\n"), Some("/a:/b"));
        assert_eq!(server_path("HOME=/h\n-PATH\n"), None);
        assert_eq!(server_path("MYPATH=/x\n"), None);
        // not executable: not there
        std::fs::write(server.join("ssh"), "").expect("write");
        assert!(
            gaps(&plain, &server, &shell).contains("ssh is not"),
            "a file that cannot run counted as ssh"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_supported_version_is_the_tmux_line_of_the_file() {
        // which one it is, is nix/versions.txt's to say (checks.versions compares it to the tools)
        assert!(supported_tmux().is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit())));
    }

    /// The tmux found on PATH, which most of the bar's lines run: another version than the one Daneel is tested on is said.
    #[test]
    fn another_tmux_program_is_noted() {
        assert_eq!(tmux_program_note(Some("3.8a"), Some("3.8a")), None);
        assert_eq!(tmux_program_note(None, Some("3.8a")), None);
        assert_eq!(tmux_program_note(Some("3.8a"), None), None);
        assert_eq!(
            tmux_program_note(Some("3.7b"), Some("3.8a")).as_deref(),
            Some(
                "warn  tmux: the tmux found on PATH here is tmux 3.7b (tmux -V), the one most of the bar's commands run; Daneel is tested only on 3.8a: the bar, the service and the tmux server they talk to should all be 3.8a (a client and a server of two versions may not understand each other)"
            )
        );
    }

    #[test]
    fn no_enabled_host_still_says_the_terminals_line() {
        let json = br#"{"hosts":{"host-a":{"enabled":false}}}"#;
        let mut config =
            daneel_core::config::from_value(daneel_json::parse_bytes(json).expect("JSON"))
                .expect("valid");
        // no tmux server there: the clash check reads none, and never the developer's own server
        let none = std::env::temp_dir().join(format!("daneel-docnone-{}", std::process::id()));
        config.tmux_socket = Some(none.join("no-server").display().to_string());
        let r = doctor(&config, None).expect("a report, not a bare error");
        assert!(
            r.text
                .starts_with("the configuration has no enabled hosts\nShift+click: "),
            "{}",
            r.text
        );
        assert_eq!(r.exit, Code::NoHosts.exit());
        assert!(
            r.json
                .get("data")
                .is_some_and(|d| d.get("shift_click").is_some())
        );
    }

    /// Doctor with no enabled host still says the prefix keys' clash lines, as `keys check` does: a binding of the person's on next's key
    /// before the real `daneel keys apply` is said; on a server without it, no such line (the check can fail).
    #[test]
    fn no_enabled_host_still_says_the_prefix_key_clashes() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let doctor_on = |name: &str, plant: bool| {
            let t = daneel_lab::Server::start(name);
            for a in ["panel", "next", "back", "tab_menu", "palette"] {
                t.ok(&[
                    "set-option",
                    "-g",
                    &format!("@daneel_key_{a}_cmd"),
                    &format!("display-message 'daneel {a}'"),
                ]);
            }
            if plant {
                t.ok(&["bind-key", "-T", "prefix", "a", "display-message", "mine"]);
            }
            let json = br#"{"hosts":{"host-a":{"enabled":false}}}"#;
            let mut config =
                daneel_core::config::from_value(daneel_json::parse_bytes(json).expect("JSON"))
                    .expect("valid");
            config.tmux_socket = Some(t.sock().to_owned());
            let sock = std::path::PathBuf::from(t.sock());
            crate::prefix_keys::apply(Some(&config), &sock, None, false, Duration::from_secs(5))
                .expect("keys apply");
            let r = doctor(&config, None).expect("a report");
            assert_eq!(r.exit, Code::NoHosts.exit());
            let data = r.json.get("data").expect("data");
            assert!(
                data.get("prefix_keys")
                    .is_some_and(|k| matches!(k, Value::Array(a) if a.len() == 5)),
                "{data:?}"
            );
            r.text
        };
        let planted = doctor_on("docpfx", true);
        assert!(
            planted
                .lines()
                .any(|l| l == "warn  keys: prefix a (next) shadows yours: display-message mine"),
            "{planted}"
        );
        let clean = doctor_on("docpfx0", false);
        assert!(
            !clean.contains("(next) shadows"),
            "a line without the binding: {clean}"
        );
    }

    /// The stop file's line names the pane, the step and the resume where one is needed, for every step a restart can stop at.
    #[test]
    fn the_stop_files_line_says_each_step() {
        let left = |stage: Option<&str>| crate::restart::Left {
            at: 1000,
            host: "host-c".into(),
            pane: 4,
            session: "s-1".into(),
            resume: "/bin/sync wrap-strict --resume s-1".into(),
            stage: stage.map(str::to_owned),
        };
        let line = |stage| stopped_line(&(2, Some(left(stage))), 1000 + 600);
        let cut = line(None);
        assert!(
            cut.contains("pane %4 of host-c")
                && cut.contains("never ended")
                && cut.contains("--resume s-1"),
            "{cut}"
        );
        for (stage, says, resume) in [
            ("respawn", "stopped at respawn", true),
            ("release", "stopped at release", true),
            ("back", "stopped at back", true),
            ("term", "stopped at term", true),
            ("end", "still ran after its one TERM", false),
            ("compare", "not as it was", false),
            ("refused", "nothing was ended", false),
        ] {
            let l = line(Some(stage));
            assert!(
                l.contains("pane %4 of host-c") && l.contains(says) && l.contains("10 min ago"),
                "{l}"
            );
            assert_eq!(l.contains("--resume s-1"), resume, "{l}");
        }
        assert!(stopped_line(&(3, None), 0).contains("3 lines"));
    }

    #[test]
    fn tmux_3_8_is_warned_of_and_no_other() {
        assert!(tmux_risk("3.8").contains("item 69"));
        for v in ["3.8a", "3.7b", "3.9", "3.8b", "next-3.8", ""] {
            assert_eq!(tmux_risk(v), "", "{v}");
        }
    }

    #[test]
    fn the_persons_own_keys_are_warned_of_until_ssh_identity_is_set() {
        let of = |json: &[u8]| -> Vec<String> {
            let c = daneel_core::config::from_value(daneel_json::parse_bytes(json).expect("JSON"))
                .expect("valid");
            own_keys(&c, &c).into_iter().map(str::to_owned).collect()
        };
        assert_eq!(
            of(br#"{"self":{"name":"host-a"},"hosts":{"host-b":{},"host-c":{},"host-d":{"enabled":false}}}"#),
            ["host-b", "host-c"]
        );
        // negatives: a key of its own; only this machine, read without ssh; only a host that is off
        let none: [&str; 0] = [];
        assert_eq!(
            of(br#"{"ssh":{"identity":"/k/poller"},"hosts":{"host-b":{}}}"#),
            none
        );
        assert_eq!(
            of(br#"{"self":{"name":"host-a"},"hosts":{"host-a":{}}}"#),
            none
        );
        assert_eq!(of(br#"{"hosts":{"host-b":{"enabled":false}}}"#), none);
    }

    #[test]
    fn only_the_line_named_tmux_counts() {
        let f = "jq 1\ntmux-next 9.2\ntmux 9.1\n";
        assert_eq!(tmux_line(f), Some("9.1"));
        assert_eq!(tmux_line("tmux-next 9.2\ntmuxx 1\n"), None);
        assert_eq!(tmux_line(""), None);
    }
}
