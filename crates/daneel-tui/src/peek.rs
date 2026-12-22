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
    let ended = if host.local {
        daneel_transport::peek_here(config, server, &number, &named)
    } else {
        daneel_transport::view(config, host, server, &number, &named, How::Peek, None)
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
