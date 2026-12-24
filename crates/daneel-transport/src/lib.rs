//! Asks agents: over `ssh`, with one shared connection (ControlMaster) per host and role, or directly on this machine. A hard deadline on every call,
//! failures mapped to error codes.

mod local;
pub mod new;
pub mod osc;
mod run;
mod ssh;

pub use local::peek as peek_here;
pub use local::{
    inside as tmux_inside, last_arg, literal, socket as local_socket, tmux as local_tmux,
    tmux_at as local_tmux_at, tmux_bytes as local_tmux_bytes, tmux_input as local_tmux_input,
    tmux_opened as local_tmux_opened, tmux_opened_child as local_tmux_opened_child,
};
pub use run::{Finished, RunError, run, run_with};
pub use ssh::{
    Ended, How, Offered, Retitled, Role, close_view, history as remote_history, key_file,
    offered_in, offered_key, paste as remote_paste, private_dir, rename as remote_rename,
    retitle as remote_retitle, seen as remote_seen, sendable_command, unrename as remote_unrename,
    unseen as remote_unseen, view, view_number,
};

use daneel_core::Error;
use daneel_core::config::{Config, Host};
use daneel_proto::Reply;
use std::path::Path;

/// The agent, for this machine and for the hosts that have none installed.
const AGENT_SOURCE: &str = include_str!("../../../agent/daneel-agent");
const AGENT_VERSION_LINE: &str =
    concat!("\nDANEEL_AGENT_VERSION=", env!("CARGO_PKG_VERSION"), "\n");

/// The agent with this build's version in it, as flake.nix puts it into the installed one; made once.
fn agent() -> &'static str {
    static A: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    if daneel_proto::VERSION == env!("CARGO_PKG_VERSION") {
        return AGENT_SOURCE;
    }
    A.get_or_init(|| {
        AGENT_SOURCE.replacen(
            AGENT_VERSION_LINE,
            &format!("\nDANEEL_AGENT_VERSION={}\n", daneel_proto::VERSION),
            1,
        )
    })
}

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

    /// `Ssh::other_keys`; none on this machine, nor for a host that is sent the agent: that key may run anything as it is.
    pub fn other_keys(&self, host: &Host) -> Option<Vec<String>> {
        if host.local || host.streamed {
            return Some(Vec::new());
        }
        self.ssh.other_keys(host)
    }

    /// Takes no more calls on the shared connection, if there is one; those under way finish on it.
    pub fn retire(&self, host: &Host) {
        if !host.local {
            self.ssh.retire(host);
        }
    }
}

#[cfg(test)]
mod version_tests {
    /// The line the version goes into is there, once: else the agent would say 0.0.0 whatever the build.
    #[test]
    fn the_agent_has_its_version_line_once() {
        assert_eq!(
            super::AGENT_SOURCE
                .matches(super::AGENT_VERSION_LINE)
                .count(),
            1
        );
        assert!(super::agent().contains(&format!(
            "\nDANEEL_AGENT_VERSION={}\n",
            daneel_proto::VERSION
        )));
    }
}
