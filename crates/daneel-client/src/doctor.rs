use crate::{Report, ask_all, verdict};
use daneel_core::config::{Config, Contrast};
use daneel_core::{Code, Error};
use daneel_json::Value;
use daneel_transport::Role;
use std::fmt::Write;
use std::path::Path;

/// Checks that every enabled host can be reached, has a compatible agent, and has tmux running. It changes nothing on a host; a running
/// service is told to try at once each host that answered (ANSWER d5a-park (b): one parked for a person may be mended).
pub fn doctor(config: &Config, runtime: Option<&Path>) -> Result<Report, Error> {
    doctor_of(config, config, runtime)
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
    let mut text = String::new();
    let mut checks = Vec::with_capacity(answers.len());
    let mut errors = Vec::new();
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
                            None => " where tmux.socket, TMUX_TMPDIR or XDG_RUNTIME_DIR say".into(),
                        }
                    } else {
                        String::new()
                    };
                    let m = format!("no tmux server is running{place}");
                    Err(Error::new(Code::TmuxDown, m).human(format!("start tmux on {}", host.name)))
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
                checks.push(Value::object([
                    name,
                    ("ok", Value::Bool(true)),
                    ("agent", Value::from(r.agent.version.as_str())),
                    ("tmux", Value::from(s.version.as_str())),
                ]));
            }
            Err(e) => {
                let _ = writeln!(text, "FAIL  {}: {e}", host.name);
                if let Some(h) = &e.human {
                    let _ = writeln!(text, "      for you to do: {h}");
                }
                checks.push(Value::object([
                    name,
                    ("ok", Value::Bool(false)),
                    ("error", e.to_json()),
                ]));
                errors.push(e);
            }
        }
    }
    // board 38: the keys check is doctor's too. A warning, not a failure: the panel works, that action is only out of reach of a key.
    let keyless: Vec<&str> = config.keys.keyless().collect();
    for (_, t) in config
        .keys
        .check(config.keys_preset.0)
        .into_iter()
        .filter(|(ok, _)| !ok)
    {
        let _ = writeln!(
            text,
            "warn  keys: {t} (daneel keys check, daneel settings keys)"
        );
    }
    // board 39: a token under the floor is a warning unless theme.contrast is off
    if config.theme.contrast != Contrast::Off {
        for line in theme_lines(config) {
            let _ = writeln!(
                text,
                "warn  theme: {line} (daneel theme check, daneel settings theme)"
            );
        }
    }
    let data = Value::object([
        ("hosts", Value::Array(checks)),
        (
            "keyless",
            Value::Array(keyless.iter().map(|n| Value::from(*n)).collect()),
        ),
    ]);
    Ok(Report::new(
        text,
        data,
        verdict(errors.iter(), answers.len()),
    ))
}

/// `daneel keys check` (board 38): the panel's keys against their preset. Its warnings leave it green, as doctor's do: the panel works.
pub fn keys_check(config: &Config) -> Report {
    let checks = config.keys.check(config.keys_preset.0);
    let mut text = String::new();
    for (ok, t) in &checks {
        let _ = writeln!(text, "{} {t}", if *ok { "✓" } else { "⚠" });
    }
    let rows = checks
        .iter()
        .map(|(ok, t)| Value::object([("ok", Value::Bool(*ok)), ("text", Value::from(t.as_str()))]))
        .collect();
    let data = Value::object([
        ("preset", Value::from(config.keys_preset.0)),
        ("checks", Value::Array(rows)),
    ]);
    Report::new(text, data, None)
}

/// `dim on status is 3.5, under 4.5 (theme.tokens.dim)`, one per low pair.
fn theme_lines(config: &Config) -> Vec<String> {
    let t = &config.theme;
    t.colours
        .low()
        .into_iter()
        .map(|(ink, ground, r)| {
            let at = [ink, ground].into_iter().find(|n| t.own.contains(n));
            let at = at.map_or_else(
                || format!("theme.name = {}", t.name),
                |n| format!("theme.tokens.{n}"),
            );
            format!(
                "{ink} on {ground} is {r:.1}, under {} ({at})",
                daneel_core::theme::FLOOR
            )
        })
        .collect()
}

/// `daneel theme check` (board 39): every ink against its grounds. Warnings leave it green, as `keys check`.
pub fn theme_check(config: &Config) -> Report {
    let t = &config.theme;
    let lines = theme_lines(config);
    let mut text = String::new();
    if lines.is_empty() {
        let n = t.own.len();
        let _ = writeln!(
            text,
            "✓ every ink is {} or more on its grounds ({}, {n} own token{})",
            daneel_core::theme::FLOOR,
            t.name,
            if n == 1 { "" } else { "s" }
        );
    }
    for l in &lines {
        let _ = writeln!(text, "⚠ {l}");
    }
    let low = t
        .colours
        .low()
        .into_iter()
        .map(|(ink, ground, r)| {
            Value::object([
                ("ink", Value::from(ink)),
                ("ground", Value::from(ground)),
                ("ratio", Value::Float((r * 10.0).round() / 10.0)),
            ])
        })
        .collect();
    let data = Value::object([
        ("name", Value::from(t.name)),
        (
            "own",
            Value::Array(t.own.iter().map(|n| Value::from(*n)).collect()),
        ),
        ("low", Value::Array(low)),
    ]);
    Report::new(text, data, None)
}
