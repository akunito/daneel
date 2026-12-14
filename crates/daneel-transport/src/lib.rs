//! Asks agents: over `ssh`, with one shared connection (ControlMaster) per host and role, or directly on this machine. A hard deadline on every call,
//! failures mapped to error codes.

mod local;
pub mod new;
mod run;
mod ssh;

pub use local::{
    last_arg, literal, socket as local_socket, tmux as local_tmux, tmux_bytes as local_tmux_bytes,
    tmux_opened as local_tmux_opened,
};
pub use run::{Finished, RunError, run};
pub use ssh::{
    Ended, Offered, Role, history as remote_history, key_file, offered_in, offered_key,
    private_dir, view,
};

use daneel_core::Error;
use daneel_core::config::{Config, Host};
use daneel_proto::Reply;
use std::path::Path;

/// The agent, for this machine and for the hosts that have none installed.
const AGENT: &str = include_str!("../../../agent/daneel-agent");

/// The agents of the configured hosts, as one role asks them.
pub struct Agents<'a> {
    config: &'a Config,
    ssh: ssh::Ssh<'a>,
}

impl<'a> Agents<'a> {
    /// `runtime` is the directory for sockets, normally `$XDG_RUNTIME_DIR`; without one, every call makes its own connection.
    pub fn new(config: &'a Config, role: Role, runtime: Option<&Path>) -> Self {
        Agents {
            config,
            ssh: ssh::Ssh::new(config, role, runtime),
        }
    }

    pub fn ask(&self, host: &Host, verb: &str) -> Result<Reply, Error> {
        if host.local {
            local::ask(self.config, verb)
        } else {
            self.ssh.ask(host, verb)
        }
    }

    /// Takes no more calls on the shared connection, if there is one; those under way finish on it.
    pub fn retire(&self, host: &Host) {
        if !host.local {
            self.ssh.retire(host);
        }
    }
}
