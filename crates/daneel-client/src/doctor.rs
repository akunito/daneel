use crate::{Report, ask_all, verdict};
use daneel_core::config::Config;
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
