//! Board 46's New session on a host: the agent's `new` verb, over the user's own login (never the service's key, which is limited to hello
//! and snapshot), or this machine's agent here.

use crate::AGENT;
use crate::run::{Finished, RunError, run_with};
use crate::ssh::failure;
use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error, quote};
use daneel_proto::nonce;
use daneel_sys::memory_file;
use std::process::{Command, Stdio};
use std::time::Duration;

/// The programs a session may start: the agent maps each to what it runs; nothing else is ever sent.
pub const PROGRAMS: [&str; 4] = ["claude", "opencode", "codex", "shell"];

/// The window `new` made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// `<pid>-<start time>` of the server it is on.
    pub server: String,
    pub window: String,
    pub index: u32,
    pub pane: i64,
}

/// What is sent is checked here too, before ssh: a name or folder goes through the login shell of the host (quote::join), and csh cannot take
/// a newline between quotes (D5c entry audit); a ! is refused too, as csh may expand history even between quotes (DeepSeek's audit; not
/// measured: no csh here). The agent checks the rest again.
pub fn check(folder: &str, program: &str, name: &str) -> Result<(), Error> {
    let bad = |what: &str| Err(Error::new(Code::Usage, what.to_owned()));
    if !PROGRAMS.contains(&program) {
        return bad("PROGRAM is claude, opencode, codex or shell");
    }
    if !(folder.starts_with('/') || folder == "~" || folder.starts_with("~/"))
        || folder.chars().any(|c| c.is_control() || c == '!')
    {
        return bad(
            "FOLDER is a path from / or ~ on that host, with no control character or ! (quote a ~, or your shell makes it this machine's home)",
        );
    }
    // as the agent: no . or .. part (audit: it went to the host to be refused there)
    if folder.split('/').any(|p| p == "." || p == "..") {
        return bad("FOLDER has no . or .. part");
    }
    if name.is_empty()
        || name.len() > 64
        || name
            .chars()
            .any(|c| c.is_control() || c == '\\' || c == '!')
    {
        return bad("NAME is 1 to 64 bytes, with no control character, backslash or !");
    }
    Ok(())
}

/// After anything that may have come after the window was made: it is never asked again.
const MAYBE: &str = ": the window may be there, look before asking again";

/// Makes the window on the host's server `server` (as its hello says it). Never asks twice: a timeout or a tmux failure may have made it.
pub fn new_window(
    config: &Config,
    host: &Host,
    server: &str,
    folder: &str,
    program: &str,
    name: &str,
    deadline: Duration,
) -> Result<Made, Error> {
    check(folder, program, name)?;
    let nonce = nonce();
    let args = ["new", server, folder, program, name, nonce.as_str()];
    let (mut c, input) = if host.local {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", AGENT, "daneel-agent"]).args(args).env(
            "DANEEL_TMUX_SOCKET",
            crate::local::socket(config).unwrap_or_else(|| "/dev/null".into()),
        );
        c.env_remove("TMUX");
        (c, Stdio::null())
    } else {
        let mut c = Command::new(&config.ssh_program);
        c.env("SSH_ASKPASS_REQUIRE", "never");
        if let Some(f) = &config.ssh_config {
            c.arg("-F").arg(f);
        }
        // as history: the user's own login, a connection of its own, nothing forwarded
        c.args(["-T", "-a", "-x", "-e", "none", "-S", "none"]);
        for o in [
            "BatchMode=yes",
            "ControlMaster=no",
            "StrictHostKeyChecking=yes",
            "ClearAllForwardings=yes",
            "RemoteCommand=none",
            "PermitLocalCommand=no",
            "SessionType=default",
            "ForkAfterAuthentication=no",
            "UpdateHostKeys=no",
            "LogLevel=ERROR",
            "ConnectTimeout=10",
            "ServerAliveInterval=5",
            "ServerAliveCountMax=2",
        ] {
            c.arg("-o").arg(o);
        }
        let input = if host.streamed {
            c.args(["-o", "StdinNull=no"]);
            let script = memory_file(AGENT.as_bytes())
                .map_err(|e| Error::new(Code::Spawn, format!("cannot prepare the agent: {e}")))?;
            c.arg("--")
                .arg(&host.ssh)
                .arg(quote::join(["sh", "-s", "--"].into_iter().chain(args)));
            script.into()
        } else {
            c.arg("--")
                .arg(&host.ssh)
                .arg(quote::join([host.agent.as_str()].into_iter().chain(args)));
            Stdio::null()
        };
        (c, input)
    };
    let f = match run_with(&mut c, input, deadline, 1 << 16) {
        Ok(f) => f,
        Err(RunError::Timeout) => {
            return Err(Error::new(
                Code::HostTimeout,
                format!("no answer within {} s{MAYBE}", deadline.as_secs()),
            ));
        }
        Err(RunError::TooLarge) => {
            return Err(Error::new(
                Code::AgentProtocol,
                format!("more than an answer to new{MAYBE}"),
            ));
        }
        Err(RunError::Io(e)) => {
            return Err(Error::new(
                Code::Spawn,
                format!("its answer was lost: {e}{MAYBE}"),
            ));
        }
        Err(RunError::Spawn(e)) => {
            let what = if host.local {
                "sh"
            } else {
                config.ssh_program.as_str()
            };
            return Err(Error::new(Code::Spawn, format!("cannot run {what}: {e}")));
        }
    };
    made(
        &f,
        &nonce,
        server,
        &host.name,
        (folder, program),
        host.local,
    )
}

/// The agent's answer: only its `NEW <nonce> …` line (a user's hook may print), on the server that was asked for.
pub(crate) fn made(
    f: &Finished,
    nonce: &str,
    server: &str,
    host: &str,
    (folder, program): (&str, &str),
    local: bool,
) -> Result<Made, Error> {
    let out = String::from_utf8_lossy(&f.stdout);
    let last = out.lines().next_back().unwrap_or_default();
    let code = last
        .strip_prefix("ERR ")
        .filter(|c| daneel_proto::is_token(c, 64));
    let e = |c, m: String| Err(Error::new(c, m));
    match (f.status.code(), code) {
        (Some(0), _) => {
            let line = out.lines().find_map(|l| l.strip_prefix("NEW ")?.strip_prefix(nonce)?.strip_prefix(' '));
            let mut w = line.unwrap_or_default().split(' ');
            let parsed = (|| {
                let (s, win, index, pane) = (w.next()?, w.next()?, w.next()?, w.next()?);
                let ok = w.next().is_none()
                    && win.strip_prefix('@').is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
                ok.then_some(())?;
                Some(Made {
                    server: s.to_owned(),
                    window: win.to_owned(),
                    index: index.parse().ok()?,
                    pane: i64::from(pane.strip_prefix('%')?.parse::<u32>().ok()?),
                })
            })();
            match parsed {
                Some(m) if m.server == server => Ok(m),
                Some(m) => e(
                    Code::AgentError,
                    format!("its tmux started anew while the window was made: it is {} on the new one", m.window),
                ),
                None => e(Code::AgentProtocol, format!("the agent's answer to new is not understood{MAYBE}")),
            }
        }
        (Some(255), _) if !local => Err(failure(&String::from_utf8_lossy(&f.stderr))),
        (Some(126 | 127), _) => e(Code::AgentMissing, "daneel-agent is not installed on the host".to_owned()),
        // as history: the same for an agent that does not know the verb and for the service's restricted key
        (Some(2), Some("unknown_verb") | None) => e(
            Code::AgentMissing,
            "its daneel-agent cannot make a session (too old), or this login is the restricted key of the service".to_owned(),
        ),
        // board 46's words; the folder has no control character (check)
        (Some(2), Some("no_folder")) => {
            e(Code::FolderMissing, format!("folder {folder} does not exist on {host} · daneel never creates folders"))
        }
        (Some(2), Some("name_taken")) => e(Code::NameTaken, format!("that name is taken on {host}")),
        (Some(2), Some("no_session")) => e(Code::AgentError, format!("{host}'s tmux has no session to add a window to")),
        (Some(2), Some("bad_program")) => e(Code::AgentError, format!("{host}'s agent cannot start {program} (too old)")),
        // board 46: "not on laptop's PATH", the PATH that the windows of its tmux get
        (Some(2), Some("not_on_path")) => e(Code::ProgramMissing, format!("{program} is not on {host}'s PATH")),
        (Some(2), Some(c)) => e(Code::AgentError, format!("{host}'s agent refused it: {c}")),
        (Some(20), _) => e(Code::AgentError, format!("{host}'s tmux started anew: look again")),
        (Some(22), _) => {
            Err(Error::new(Code::TmuxDown, format!("no tmux server is running on {host}")).human(format!("start tmux on {host}")))
        }
        (Some(1), Some("no_tmux")) => {
            Err(Error::new(Code::TmuxDown, format!("tmux is not installed on {host}")).human(format!("install tmux on {host}")))
        }
        (_, Some("tmux_timeout")) => e(Code::HostTimeout, format!("{host}'s tmux did not answer in time{MAYBE}")),
        (Some(1), _) => e(Code::AgentError, format!("{host}'s tmux failed{MAYBE}")),
        (Some(n), _) => e(Code::AgentError, format!("its agent ended with status {n}{MAYBE}")),
        (None, _) => e(Code::AgentError, format!("its agent was stopped by a signal{MAYBE}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    fn done(code: i32, out: &str) -> Finished {
        Finished {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: out.as_bytes().to_vec(),
            stderr: Vec::new(),
        }
    }

    /// The agent's answers to new, as the client takes them: only the NEW line of its nonce, on the server asked for; a hook's line is not it;
    /// whatever may have come after the window was made says so (it is never asked again).
    #[test]
    fn what_new_answered() {
        let ok = done(0, "a hook said this\nNEW n1 5-6 @3 2 %7\n");
        assert_eq!(
            made(&ok, "n1", "5-6", "host-b", ("/f", "shell"), false),
            Ok(Made {
                server: "5-6".into(),
                window: "@3".into(),
                index: 2,
                pane: 7
            })
        );
        let code = |c, out| {
            made(&done(c, out), "n1", "5-6", "host-b", ("/f", "shell"), false).map_err(|e| e.code)
        };
        assert_eq!(
            code(0, "NEW n0 5-6 @3 2 %7\n"),
            Err(Code::AgentProtocol),
            "another nonce"
        );
        assert!(
            made(&ok, "n1", "9-9", "h", ("/f", "shell"), false)
                .unwrap_err()
                .message
                .contains("started anew")
        );
        for (c, out, want) in [
            (2, "ERR name_taken\n", Code::NameTaken),
            (2, "ERR no_folder\n", Code::FolderMissing),
            (2, "ERR unknown_verb\n", Code::AgentMissing),
            (2, "", Code::AgentMissing),
            (22, "", Code::TmuxDown),
            (20, "", Code::AgentError),
            (1, "ERR tmux_error\n", Code::AgentError),
            (1, "ERR tmux_timeout\n", Code::HostTimeout),
            (1, "ERR no_tmux\n", Code::TmuxDown),
            (2, "ERR not_on_path\n", Code::ProgramMissing),
            (0, "NEW n1 5-6 @3 2 %-7\n", Code::AgentProtocol),
            (127, "", Code::AgentMissing),
        ] {
            assert_eq!(code(c, out), Err(want), "{c} {out}");
        }
        let said = |c, out| {
            made(
                &done(c, out),
                "n1",
                "5-6",
                "h",
                ("~/src/mobilee", "claude"),
                false,
            )
            .unwrap_err()
        };
        for (c, out) in [
            (1, "ERR tmux_error\n"),
            (1, "ERR tmux_timeout\n"),
            (0, "garbage\n"),
            (9, ""),
        ] {
            assert!(said(c, out).message.contains("may be there"), "{c} {out}");
        }
        assert!(!said(1, "ERR no_tmux\n").message.contains("may be there"));
        assert_eq!(
            said(2, "ERR no_folder\n").message,
            "folder ~/src/mobilee does not exist on h · daneel never creates folders"
        );
    }

    #[test]
    fn what_is_sent_is_checked_first() {
        assert!(check("/a", "shell", "n").is_ok());
        assert!(check("~/src/x", "claude", "x-2").is_ok());
        assert!(check("/a..b/c.d", "shell", "n").is_ok());
        for (f, p, n) in [
            ("rel", "shell", "n"),
            ("/a", "vim", "n"),
            ("/a", "shell", ""),
            ("/a", "shell", "a\nb"),
            ("/a\n", "shell", "n"),
            ("/a", "shell", "a\\b"),
            ("/a", "shell", &"x".repeat(65)),
            ("/srv/../x", "shell", "n"),
            ("/srv/.", "shell", "n"),
            ("~/./x", "shell", "n"),
            ("/a!b", "shell", "n"),
            ("/a", "shell", "a!b"),
        ] {
            assert!(check(f, p, n).is_err(), "{f:?} {p} {n:?}");
        }
    }
}
