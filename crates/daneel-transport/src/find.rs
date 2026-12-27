//! `find`: a host's conversations that hold some words, over the person's own login (never the polling key, whose list refuses the verb), or
//! this machine's built-in agent. What looks secret in each line of context is taken out here, before anything shows or keeps it.

use crate::run::{RunError, run};
use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
use daneel_proto::Found;
use std::process::Command;
use std::time::Duration;

/// The agent's own bound is 8 s; this leaves room for the login.
const DEADLINE: Duration = Duration::from_secs(14);
/// 20 lines of at most a few hundred bytes, and the header.
const MAX: usize = 64 << 10;

/// What a host found, and whether a bound stopped its reading before the end (then none found is not "nothing there").
pub struct Finds {
    pub found: Vec<Found>,
    pub cut: bool,
}

/// Words as the agent takes them: at most 8, each 1 to 64 bytes, no control character (checked here too, so that a refusal says why).
pub fn words_ok(words: &[String]) -> bool {
    words.len() <= 8
        && words
            .iter()
            .all(|w| !w.is_empty() && w.len() <= 64 && !w.chars().any(char::is_control))
}

pub fn find(config: &Config, host: &Host, words: &[String]) -> Result<Finds, Error> {
    if !words_ok(words) {
        return Err(Error::new(
            Code::Usage,
            "at most 8 words, each 1 to 64 bytes, no control character",
        ));
    }
    if host.streamed {
        let m = "its agent is sent along with every call: to find in its conversations it has to be installed there";
        return Err(Error::new(Code::AgentMissing, m).at(format!("hosts.{}", host.name)));
    }
    let nonce = daneel_proto::nonce();
    let mut c = if host.local {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", crate::agent(), "daneel-agent", "find", &nonce])
            .args(words)
            .env_remove("TMUX");
        c
    } else {
        let call = daneel_core::quote::join(
            [host.agent.as_str(), "find", &nonce]
                .into_iter()
                .chain(words.iter().map(String::as_str)),
        );
        crate::ssh::own_login(config, host, &call)
    };
    let f = match run(&mut c, DEADLINE, MAX) {
        Ok(f) => f,
        Err(RunError::Timeout) => {
            return Err(Error::new(
                Code::HostTimeout,
                "the host did not answer in time",
            ));
        }
        Err(RunError::TooLarge) => {
            return Err(Error::new(Code::AgentProtocol, "the answer is too large"));
        }
        Err(RunError::Spawn(e) | RunError::Io(e)) => {
            return Err(Error::new(
                Code::Spawn,
                format!("cannot run {}: {e}", config.ssh_program),
            ));
        }
    };
    match f.status.code() {
        Some(0) => {}
        Some(2) => {
            return Err(Error::new(
                Code::AgentMissing,
                "its daneel-agent cannot find (too old), or this login is the restricted key of the service",
            ));
        }
        Some(126 | 127) => {
            return Err(Error::new(
                Code::AgentMissing,
                "daneel-agent is not installed on the host",
            ));
        }
        Some(255) if !host.local => {
            return Err(crate::ssh::failure(&String::from_utf8_lossy(&f.stderr)));
        }
        s => {
            return Err(Error::new(
                Code::AgentError,
                format!("its agent ended with {s:?}"),
            ));
        }
    }
    let r = daneel_proto::parse(&f.stdout, &nonce)
        .map_err(|e| Error::new(Code::AgentProtocol, format!("its answer: {e}")))?;
    let mut found = r.found;
    redact(&mut found);
    Ok(Finds { found, cut: r.cut })
}

/// One redactor a line, as for questions (lib.rs): a key block's state never crosses to another conversation's line; a line wholly inside one is
/// shown empty.
fn redact(found: &mut [Found]) {
    let mut out = Vec::new();
    for f in found {
        out.clear();
        let kept = daneel_core::redact::Redactor::new(daneel_core::redact::Keep::Text, true)
            .line(f.context.as_bytes(), &mut out);
        f.context = if kept {
            String::from_utf8_lossy(&out).trim().to_owned()
        } else {
            String::new()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A context that names a secret has it taken out; one that holds none is kept as it is.
    #[test]
    fn a_context_has_its_secrets_taken_out() {
        let f = |c: &str| Found {
            session: String::new(),
            time: String::new(),
            folder: "/w".into(),
            context: c.into(),
        };
        let mut v = vec![
            f("fix the API_TOKEN=hunter2 thing"),
            f("git push ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
            f("the parked host"),
        ];
        redact(&mut v);
        let all = format!("{:?}", v.iter().map(|f| &f.context).collect::<Vec<_>>());
        assert!(
            !all.contains("hunter2") && !all.contains("ghp_abcdef"),
            "{all}"
        );
        assert_eq!(v[2].context, "the parked host");
    }

    #[test]
    fn words_are_bounded() {
        let w = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(words_ok(&w(&[])) && words_ok(&w(&["parked", "test"])));
        assert!(
            !words_ok(&w(&[""]))
                && !words_ok(&w(&["a\u{7}b"]))
                && !words_ok(&w(&[&"x".repeat(65)]))
        );
        assert!(!words_ok(&w(&["a"; 9])));
    }
}
