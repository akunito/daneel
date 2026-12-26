//! Peek (board 45, coordinator 16:05: B): a pane of any host, live and read-only, in the popup this runs in; its keys close it (Escape, q) or
//! hand it over (Enter: open it, as the panel's Enter; v: View only). The agent's `peek` draws it and ends by the key; nothing polls.

use daneel_client::own;
use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
use daneel_transport::{Ended, How};

/// `server` is `<pid>-<start time>`, `pane` its number there. An error is returned for the popup to show (display-popup -E -E stays when its
/// program fails).
pub fn peek(config: &Config, host: &Host, server: &str, pane: i64) -> Result<(), Error> {
    let named = daneel_transport::view_number().unwrap_or_default();
    let number = pane.to_string();
    let stop = stop_key(config);
    let ended = if host.local {
        daneel_transport::peek_here(config, server, &number, &named, &stop)
    } else {
        daneel_transport::view(
            config,
            host,
            server,
            &number,
            &named,
            How::Peek,
            &stop,
            None,
        )
    };
    let said = |m: &'static str| Error::new(Code::Unknown, m);
    match ended {
        Ended::Well | Ended::Typing => Ok(()),
        // this machine's pane is gone to as the panel's Enter does, View only too: there is no view of it here
        Ended::Open | Ended::LookAt if host.local => {
            let pid = server.split_once('-').map_or(server, |(p, _)| p);
            let pid = pid.parse().map_err(|_| said("SERVER is PID-START"))?;
            own::open(config, pid, pane).map_err(said)
        }
        Ended::Open => own::join(config, host, server, pane).map_err(said),
        Ended::LookAt => own::look(config, host, server, pane).map_err(said),
        Ended::Broken(e) | Ended::Gone(e) | Ended::Lost { error: e, .. } => Err(e),
    }
}

/// Peek's stop key, with which `i` types: peek.keys.stop, else the person's own tmux prefix (transport's person_prefix); `C-]` when it has none, or one the agent would not take as a stop key (a backtick: it gives `` ` `` a
/// meaning of its own). Empty with peek.keys.stop = none: a Peek that never types. A prefix an agent never sees in a tab of its own, so
/// nothing is lost to it.
fn stop_key(config: &Config) -> String {
    match &config.peek_stop {
        Some(Some(k)) => return k.clone(),
        Some(None) => return String::new(),
        None => {}
    }
    let prefix = daneel_transport::person_prefix(config);
    match prefix.as_deref().map(str::trim) {
        // tmux prints `None` for prefix None, a word the rule would take as a key name
        Some(p)
            if !p.eq_ignore_ascii_case("none") && daneel_core::keymap::peek_stop_key(p).is_ok() =>
        {
            p.to_owned()
        }
        _ => "C-]".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(toml: &str) -> Config {
        let dir = std::env::temp_dir().join(format!(
            "daneel-peek-stop-{}-{}",
            std::process::id(),
            toml.len()
        ));
        std::fs::create_dir_all(&dir).expect("dir");
        let f = dir.join("config.toml");
        std::fs::write(&f, toml).expect("write");
        let c = daneel_core::config::load_file(&f).expect("config");
        let _ = std::fs::remove_file(&f);
        let _ = std::fs::remove_dir(&dir);
        c
    }

    /// peek.keys.stop wins over any prefix: a key as it is; none, no stop key at all (a Peek that never types). The prefix itself is driven
    /// (tests/open.rs, peek_here_types_and_stops_by_the_prefix_tmux_has).
    #[test]
    fn the_setting_wins_and_none_never_types() {
        assert_eq!(stop_key(&with("[peek.keys]\nstop = \"C-a\"\n")), "C-a");
        assert_eq!(stop_key(&with("[peek.keys]\nstop = \"none\"\n")), "");
    }
}
