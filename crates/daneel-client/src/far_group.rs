//! Another machine's tabs into a group or out of it (plans' B4): the agent's verb `group` there, over the person's own login, never the
//! service's key. One call per machine and operation, all of its panes in it; the caller runs the machines side by side (bar_menu/far.rs).
//!
//! **The interface the transport fills in.** `far_group`'s body is the main model's (agent/daneel-agent `group`, crates/daneel-transport):
//! `daneel-agent group SERVER set|clear PANE…`, SERVER as `PID-START` (exit 20 where the server is another), the name on the agent's stdin
//! (one line, LF-terminated, nothing after it), at most `PANES_MAX` panes, within `DEADLINE`. Each pane given is answered once, in any order,
//! by one `Outcome` (transport's `remote_group`, its answer read strictly there).
//!
//! **The test seam.** `stand_in` puts another function in its place, for this process: daneel-cli does it under its `testkit` feature (lab
//! builds only, which the crate-graph and release guards keep there) when `DANEEL_TESTKIT_FAR` names a file of scripted answers, so the
//! driven tests run the client without the agent's verb (main.rs `far_stand_in`). Whether a machine's agent knows the verb is part of the
//! seam (`capable`), so a test can stand in an agent of before; the driven tests over the lab's sshd use the real agent and its verb.

use daneel_core::config::Config;
use std::sync::OnceLock;
use std::time::Duration;

/// One call's deadline: past it the client waits no more on that machine, and says it may or may not have been done (`Unknown`).
/// Measured 28 Dec, host-a to host-b over a tailnet on one local network (ping 0.8 ms), host-b at load 20, a new connection each time
/// (ControlMaster=no, as the first call of a shared one): `true` 335 to 372 ms (8 of 8), with daneel-agent's start 367 to 453 ms (5 of 5),
/// so 5 s is over ten times the first call. Not measured: a relayed or mobile link, a host waking up; there a timeout says "may or may not",
/// the right answer for a slow link.
pub const DEADLINE: Duration = Duration::from_secs(5);
/// The panes of one call, as the agent takes them.
pub const PANES_MAX: usize = 64;
/// The capability word of an agent that has the verb (daneel-proto CAPABILITIES, once the agent has it).
pub const CAPABILITY: &str = "group";
/// Its check-and-set (`daneel-agent group-if`): only a window still in the old group changes. A rename or a take-out on every machine goes by
/// the service's listing, which may be a poll old, so it asks only an agent that has this, never the unchecked `group`.
pub const CAPABILITY_IF: &str = "group-if";

/// Refusal ids (`Refused`) the client gives itself, before or instead of a call.
pub const TOO_OLD: &str = "too_old";
/// The service on this machine does not say whether the machine's agent has the check-and-set (a service of before it): counted out.
pub const SERVICE_OLD: &str = "service_old";
pub const STREAMED: &str = "streamed";
/// The name fails daneel-core's `valid_group` (the client's rule), or the narrower one the agent and transport check.
pub const BAD_NAME: &str = "name";
/// The machine is no enabled other machine of the configuration any more.
pub const UNCONFIGURED: &str = "unconfigured";
/// No tmux server answers there: nothing was changed.
pub const NO_TMUX: &str = "no_tmux";
/// Its agent refused for another reason (its last ERR line, never more of it).
pub const AGENT: &str = "agent";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Into the group of the name given.
    Set,
    /// Out of whatever group.
    Clear,
}

impl Op {
    pub fn word(self) -> &'static str {
        match self {
            Op::Set => "set",
            Op::Clear => "clear",
        }
    }
}

/// What came of one pane. Told apart in every toast (bar_menu/far.rs `why`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// `ok %N @W`: its window (`W`) has the group now, its other panes with it.
    Ok { window: u32 },
    /// `gone %N`: no such pane there, or one that the snapshot does not show (a view's).
    Gone,
    /// `refused %N <id>`, or one of the ids above.
    Refused(&'static str),
    /// Exit 20: that machine's tmux server started again since; nothing was changed.
    ServerChanged,
    /// ssh could not connect or log in: nothing was asked.
    NotReached,
    /// Past the deadline, or the connection lost once the command went: it may or may not be done there.
    Unknown,
    /// A window closed between the agent's sets and the rest could not be confirmed: maybe done, maybe not.
    Unconfirmed,
    /// Asked only from a group (`only_from`): its tab is no longer in it there (it moved since the listing), so it was left as it is.
    Changed,
}

/// The one call: `panes` of `host`'s tmux server `server` (`PID-START`) into the group `name` (Set) or out of theirs (Clear), each answered;
/// with `only_from`, only those still in that group (the agent's `group-if`, whose capability is the caller's to check).
pub fn far_group(
    config: &Config,
    host: &str,
    server: &str,
    op: Op,
    panes: &[u32],
    name: Option<&str>,
    only_from: Option<&str>,
) -> Vec<(u32, Outcome)> {
    let all = |o: Outcome| panes.iter().map(|&p| (p, o)).collect();
    let Some(h) = config
        .hosts
        .iter()
        .find(|h| h.name == host && h.enabled && !h.local)
    else {
        return all(Outcome::Refused(UNCONFIGURED));
    };
    if h.streamed {
        return all(Outcome::Refused(STREAMED));
    }
    let name = match op {
        Op::Set => match name {
            Some(n) => Some(n),
            None => return all(Outcome::Refused(BAD_NAME)),
        },
        Op::Clear => None,
    };
    let mut out = Vec::with_capacity(panes.len());
    for chunk in panes.chunks(PANES_MAX) {
        match daneel_transport::remote_group(config, h, server, name, chunk, DEADLINE, only_from) {
            Ok(said) => out.extend(said.into_iter().map(|(p, g)| (p, from(g)))),
            Err(e) => out.extend(chunk.iter().map(|&p| (p, failed(&e)))),
        }
    }
    out
}

fn from(g: daneel_transport::Grouped) -> Outcome {
    match g {
        daneel_transport::Grouped::Window(window) => Outcome::Ok { window },
        daneel_transport::Grouped::Gone => Outcome::Gone,
        daneel_transport::Grouped::Unconfirmed => Outcome::Unconfirmed,
        daneel_transport::Grouped::ServerChanged => Outcome::ServerChanged,
        daneel_transport::Grouped::Changed => Outcome::Changed,
    }
}

/// A failed call's outcome, as `failed` says it (far_close.rs takes it too).
pub fn outcome_of(e: &daneel_core::Error) -> Outcome {
    failed(e)
}

/// A call that failed as a whole, said per pane. Not reached is only what ssh says before the command went (no route, no name, the login or
/// the host key refused): its 255 is also a connection lost after, which may or may not have done it there (audit of B4, R3): Unknown.
fn failed(e: &daneel_core::Error) -> Outcome {
    use daneel_core::Code;
    match e.code {
        Code::HostAuth | Code::HostKeyChanged | Code::HostKeyUnknown | Code::Spawn => {
            Outcome::NotReached
        }
        Code::HostUnreachable if before_the_command(&e.message) => Outcome::NotReached,
        // an answer too large: the agent ran, and may have done it
        Code::HostUnreachable | Code::HostTimeout | Code::TooLarge => Outcome::Unknown,
        Code::AgentMissing => Outcome::Refused(TOO_OLD),
        Code::Usage => Outcome::Refused(BAD_NAME),
        Code::TmuxDown => Outcome::Refused(NO_TMUX),
        _ => Outcome::Refused(AGENT),
    }
}

/// Whether a failed call over the person's own login may have done its work there: no answer in time, or a connection that went once the
/// command may have gone (not ssh's own words of one never made).
pub fn maybe_done(e: &daneel_core::Error) -> bool {
    use daneel_core::Code;
    e.code == Code::TooLarge
        || matches!(e.code, Code::HostTimeout | Code::HostUnreachable)
            && !before_the_command(&e.message)
}

/// What the panel says of a failed call there, `{0}` the error's own words: `maybe` where it may have been done (`maybe_done`), else `not`.
pub fn failed_words(
    e: &daneel_core::Error,
    maybe: &daneel_i18n::T,
    not: &daneel_i18n::T,
) -> String {
    (if maybe_done(e) { maybe } else { not })
        .fill(&[&e.said_bare()])
        .to_string()
}

/// ssh's own words for a connection that never was (OpenSSH 10's messages, as ssh.rs `failure` passes its last stderr line on).
pub(crate) fn before_the_command(said: &str) -> bool {
    const BEFORE: [&str; 5] = [
        "connect to host",
        "Could not resolve hostname",
        "Name or service not known",
        "Connection timed out during banner exchange",
        "kex_exchange_identification",
    ];
    BEFORE.iter().any(|b| said.contains(b))
}

/// `far_group`'s shape.
pub type Call =
    fn(&Config, &str, &str, Op, &[u32], Option<&str>, Option<&str>) -> Vec<(u32, Outcome)>;

/// What stands in for the call and for the capability, in a lab build.
#[derive(Clone, Copy)]
pub struct StandIn {
    pub call: Call,
    /// A machine's agent has the verb (`Some(true)`), has not, or the stand-in does not say (`None`: as the service knows it).
    pub can: fn(&str) -> Option<bool>,
    /// The same for the check-and-set (`CAPABILITY_IF`).
    pub can_if: fn(&str) -> Option<bool>,
}

static STAND_IN: OnceLock<StandIn> = OnceLock::new();

/// Puts `s` in the call's place for this process; false where one is there already.
pub fn stand_in(s: StandIn) -> bool {
    STAND_IN.set(s).is_ok()
}

/// The call, or what stands in for it.
pub fn call(
    config: &Config,
    host: &str,
    server: &str,
    op: Op,
    panes: &[u32],
    name: Option<&str>,
    only_from: Option<&str>,
) -> Vec<(u32, Outcome)> {
    let f = STAND_IN.get().map_or(far_group as Call, |s| s.call);
    f(config, host, server, op, panes, name, only_from)
}

/// Whether `host`'s agent has the verb: the stand-in's word, else `known` (what the service saw in its hello: `HostPanes::can_group`).
pub fn capable(host: &str, known: Option<bool>) -> Option<bool> {
    STAND_IN.get().and_then(|s| (s.can)(host)).or(known)
}

/// The same for the check-and-set: `known` is `HostPanes::can_group_if`.
pub fn capable_if(host: &str, known: Option<bool>) -> Option<bool> {
    STAND_IN.get().and_then(|s| (s.can_if)(host)).or(known)
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_core::{Code, Error};

    /// The panel's seen, rename and their undo all say a failure through failed_words: the maybe words with the error's own where it may
    /// have been done, the not words else. Negative: with the two swapped, both asserts are red.
    #[test]
    fn the_panels_words_are_maybe_only_where_it_may_have_been_done() {
        use daneel_i18n::errors::{MAYBE_RENAMED, NOT_RENAMED};
        let late = Error::new(Code::HostTimeout, "no answer within 5 s");
        assert_eq!(
            failed_words(&late, &MAYBE_RENAMED, &NOT_RENAMED),
            MAYBE_RENAMED.fill(&[&late.said_bare()]).to_string()
        );
        let refused = Error::new(Code::AgentError, "its agent said something else");
        assert_eq!(
            failed_words(&refused, &MAYBE_RENAMED, &NOT_RENAMED),
            NOT_RENAMED.fill(&[&refused.said_bare()]).to_string()
        );
        assert!(failed_words(&late, &MAYBE_RENAMED, &NOT_RENAMED).contains("no answer within 5 s"));
    }

    /// The panel's seen and rename say "may or may not" for what may have been done there: a timeout and a connection that went once the
    /// command may have gone; never for ssh's own words of a connection never made, nor for an agent's refusal.
    #[test]
    fn maybe_done_is_a_timeout_or_a_connection_lost_once_it_ran() {
        let e = |c: Code, m: &str| maybe_done(&Error::new(c, m));
        assert!(e(Code::HostTimeout, "the host did not answer in time"));
        assert!(e(
            Code::HostUnreachable,
            "lost ssh once it ran: broken pipe"
        ));
        assert!(e(
            Code::HostUnreachable,
            "Connection to host-b closed by remote host."
        ));
        assert!(!e(
            Code::HostUnreachable,
            "ssh: connect to host host-b port 22: Connection refused"
        ));
        assert!(!e(
            Code::HostUnreachable,
            "ssh: Could not resolve hostname host-b: Name or service not known"
        ));
        assert!(!e(Code::AgentError, "its agent said something else"));
        assert!(!e(Code::Spawn, "cannot run ssh: not found"));
        // the agent ran and said too much: it may have done it
        assert!(e(Code::TooLarge, "its agent said too much"));
    }

    /// A failed call said per pane: only ssh's own words of a connection that never was are NotReached; a 255 after the command went (the
    /// connection closed), a timeout, are Unknown (audit of B4, R3). Negative: with every HostUnreachable as NotReached, the closed
    /// connection's line is red.
    #[test]
    fn a_failed_call_is_not_reached_only_when_ssh_says_it_never_connected() {
        let e = |c: Code, m: &str| failed(&Error::new(c, m));
        for (code, said, want) in [
            (
                Code::HostUnreachable,
                "ssh: connect to host host-b port 22: Connection refused",
                Outcome::NotReached,
            ),
            (
                Code::HostUnreachable,
                "ssh: Could not resolve hostname host-b: Name or service not known",
                Outcome::NotReached,
            ),
            (
                Code::HostUnreachable,
                "Connection to host-b closed by remote host.",
                Outcome::Unknown,
            ),
            (
                Code::HostUnreachable,
                "client_loop: send disconnect: Broken pipe",
                Outcome::Unknown,
            ),
            (
                Code::HostTimeout,
                "the host did not answer in time",
                Outcome::Unknown,
            ),
            (
                Code::HostAuth,
                "the host refused the SSH login",
                Outcome::NotReached,
            ),
            (Code::HostKeyUnknown, "x", Outcome::NotReached),
            (Code::Spawn, "cannot run ssh", Outcome::NotReached),
            (Code::TooLarge, "its agent said too much", Outcome::Unknown),
            (Code::AgentMissing, "too old", Outcome::Refused(TOO_OLD)),
            (
                Code::Usage,
                "that group name cannot be sent",
                Outcome::Refused(BAD_NAME),
            ),
            (
                Code::TmuxDown,
                "no tmux server answers there",
                Outcome::Refused(NO_TMUX),
            ),
            (
                Code::AgentError,
                "its agent says bad_pane",
                Outcome::Refused(AGENT),
            ),
        ] {
            assert_eq!(e(code, said), want, "{said}");
        }
    }

    /// Transport's answers become the client's one for one.
    #[test]
    fn transports_answers_map_one_for_one() {
        use daneel_transport::Grouped as G;
        assert_eq!(from(G::Window(7)), Outcome::Ok { window: 7 });
        assert_eq!(from(G::Gone), Outcome::Gone);
        assert_eq!(from(G::Unconfirmed), Outcome::Unconfirmed);
        assert_eq!(from(G::ServerChanged), Outcome::ServerChanged);
    }
}
