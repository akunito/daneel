//! Board 46's New session on a host: the agent's `new` verb, over the user's own login (never the service's key, which is limited to hello
//! and snapshot), or this machine's agent here.

use crate::agent;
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
        || folder
            .chars()
            .any(|c| c.is_control() || matches!(c, '!' | '\'' | '\\'))
    {
        // ' and \: a login shell outside the sh family (nushell, xonsh, elvish) would read the quoting of ssh's command line its own way;
        // refused rather than quoted for each (coordinator's audit)
        return bad(
            "FOLDER is a path from / or ~ on that host, with no control character, !, ' or \\ (quote a ~, or your shell makes it this machine's home)",
        );
    }
    // as the agent: no . or .. part (audit: it went to the host to be refused there); no leading //, which bash as sh keeps through cd -P
    if folder.split('/').any(|p| p == "." || p == "..") || folder.starts_with("//") {
        return bad("FOLDER has no . or .. part, and does not start with //");
    }
    name_ok(name)
}

/// A tab's name sent to another machine (new's NAME, panel item 5's rename): ' and \ as for FOLDER (re-audit): a login shell outside the sh
/// family would read the quoting of ssh's command line its own way; ! for csh.
pub fn name_ok(name: &str) -> Result<(), Error> {
    if name.is_empty()
        || name.len() > 64
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\\' | '!' | '\''))
    {
        return Err(Error::new(
            Code::Usage,
            "NAME is 1 to 64 bytes, with no control character, backslash, ! or '",
        ));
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
    // the roots after the nonce (hosts.<name>.new_roots): where else the agent may start one
    let mut args = vec!["new", server, folder, program, name, nonce.as_str()];
    args.extend(host.new_roots.iter().map(String::as_str));
    let (mut c, input) = own_login(config, host, &args)?;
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
                "/bin/sh"
            } else {
                config.ssh_program.as_str()
            };
            return Err(crate::cannot_run(
                what,
                (!host.local).then_some("ssh.program"),
                &e,
            ));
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

/// What new's dry run could check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checked {
    /// On the host: the folder, the home or a root, the program on its PATH (all new checks before tmux).
    Host,
    /// The arguments only: the host's agent does not know new-check (older), or this login is the service's restricted key.
    Arguments,
}

/// new's dry run (hand check f7200f5: `--dry-run /etc` said it would start one): the agent's new-check, over the user's own login as new.
/// Nothing is made; whether the name is taken is tmux's, so not known here.
pub fn new_check(
    config: &Config,
    host: &Host,
    folder: &str,
    program: &str,
    name: &str,
    deadline: Duration,
) -> Result<Checked, Error> {
    check(folder, program, name)?;
    let nonce = nonce();
    // a server id of the right shape: new-check asks no server
    let mut args = vec!["new-check", "0-0", folder, program, name, nonce.as_str()];
    args.extend(host.new_roots.iter().map(String::as_str));
    let (mut c, input) = own_login(config, host, &args)?;
    let f = run_with(&mut c, input, deadline, 1 << 16).map_err(|e| match e {
        RunError::Timeout => Error::new(
            Code::HostTimeout,
            format!("no answer within {} s", deadline.as_secs()),
        ),
        RunError::TooLarge => Error::new(Code::AgentProtocol, "more than an answer to new-check"),
        RunError::Io(e) => Error::new(Code::Spawn, format!("its answer was lost: {e}")),
        RunError::Spawn(e) => {
            let what = if host.local {
                "/bin/sh"
            } else {
                config.ssh_program.as_str()
            };
            crate::cannot_run(what, (!host.local).then_some("ssh.program"), &e)
        }
    })?;
    checked(&f, &nonce, &host.name, (folder, program), host.local)
}

/// What new-check's answer says (separate, for its tests).
fn checked(
    f: &Finished,
    nonce: &str,
    host: &str,
    (folder, program): (&str, &str),
    local: bool,
) -> Result<Checked, Error> {
    let out = String::from_utf8_lossy(&f.stdout);
    let said = format!("NEWOK {nonce}");
    let last = out.lines().next_back().unwrap_or_default();
    match f.status.code() {
        Some(0) if out.lines().any(|l| l == said) => Ok(Checked::Host),
        Some(0) => Err(Error::new(
            Code::AgentProtocol,
            "the agent's answer to new-check is not understood",
        )),
        Some(2) if last == "ERR unknown_verb" => Ok(Checked::Arguments),
        // its refusals, no tmux, a missing agent and ssh's failures say what new's say; nothing of new's "may be there": a check makes
        // nothing (audit 4)
        Some(2 | 126 | 127) => {
            made(f, nonce, "0-0", host, (folder, program), local).map(|_| Checked::Host)
        }
        // ssh's own failure; a local sh that ends 255 is the check's (re-review: new's words say the window may be there)
        Some(255) if !local => {
            made(f, nonce, "0-0", host, (folder, program), local).map(|_| Checked::Host)
        }
        Some(1) if last == "ERR no_tmux" => {
            made(f, nonce, "0-0", host, (folder, program), local).map(|_| Checked::Host)
        }
        Some(n) => Err(Error::new(
            Code::AgentError,
            format!("{}'s agent ended its check with status {n}", host),
        )),
        None => Err(Error::new(
            Code::AgentError,
            format!("{}'s agent was stopped by a signal during its check", host),
        )),
    }
}

/// The agent with these arguments over the user's own login (as history: a connection of its own, nothing forwarded, never the service's
/// key), the script on stdin for a host where it is sent along; this machine's own agent here.
fn own_login(config: &Config, host: &Host, args: &[&str]) -> Result<(Command, Stdio), Error> {
    Ok(if host.local {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", agent(), "daneel-agent"]).args(args).env(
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
            let script = memory_file(agent().as_bytes())
                .map_err(|e| Error::new(Code::Spawn, format!("cannot prepare the agent: {e}")))?;
            c.arg("--").arg(&host.ssh).arg(quote::join(
                ["sh", "-s", "--"].into_iter().chain(args.iter().copied()),
            ));
            script.into()
        } else {
            c.arg("--").arg(&host.ssh).arg(quote::join(
                [host.agent.as_str()]
                    .into_iter()
                    .chain(args.iter().copied()),
            ));
            Stdio::null()
        };
        (c, input)
    })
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
        (Some(2), Some(c @ ("outside_home" | "no_access" | "no_home" | "bad_root"))) => {
            let (code, said) = home_rule(c, folder, host);
            e(code, said)
        }
        (Some(2), Some("bad_program_path")) => e(
            Code::ProgramMissing,
            format!("{program} on {host} is at a path with characters daneel does not pass to tmux"),
        ),
        (Some(2), Some("name_taken")) => e(Code::NameTaken, format!("that name is taken on {host}")),
        (Some(2), Some("no_session")) => e(Code::AgentError, format!("{host}'s tmux has no session to add a window to")),
        (Some(2), Some("bad_program")) => e(Code::AgentError, format!("{host}'s agent cannot start {program} (too old)")),
        // board 46: "not on laptop's PATH", the PATH that the windows of its tmux get
        (Some(2), Some("not_on_path")) => e(Code::ProgramMissing, format!("{program} is not on {host}'s PATH")),
        (Some(2), Some(c)) => e(Code::AgentError, format!("{host}'s agent refused it: {c}")),
        (Some(20), _) => e(Code::AgentError, format!("{host}'s tmux started anew: look again")),
        (Some(22), _) => {
            Err(Error::new(Code::TmuxDown, format!("no tmux server is running on {host}")).says(&daneel_i18n::errors::START_TMUX_ON, &[host]))
        }
        (Some(1), Some("no_tmux")) => {
            Err(Error::new(Code::TmuxDown, format!("tmux is not installed on {host}")).says(&daneel_i18n::errors::INSTALL_TMUX_ON, &[host]))
        }
        (_, Some("tmux_timeout")) => e(Code::HostTimeout, format!("{host}'s tmux did not answer in time{MAYBE}")),
        (Some(1), _) => e(Code::AgentError, format!("{host}'s tmux failed{MAYBE}")),
        (Some(n), _) => e(Code::AgentError, format!("its agent ended with status {n}{MAYBE}")),
        (None, _) => e(Code::AgentError, format!("its agent was stopped by a signal{MAYBE}")),
    }
}

/// What a host's agent said to dirs, for board 46's dialog: the programs new can start there, the folders in a folder, its recent ones.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub programs: Vec<String>,
    /// The login's home there, a real path as the recent folders are; None from an agent that does not say it.
    pub home: Option<String>,
    pub dirs: Vec<String>,
    pub recent: Vec<String>,
    /// More folders or recent ones than were listed.
    pub more: bool,
}

/// Lists FOLDER on the host, read only, over the user's own login as new.
pub fn dirs(
    config: &Config,
    host: &Host,
    folder: &str,
    deadline: Duration,
) -> Result<Listed, Error> {
    check(folder, "shell", "n")?;
    let nonce = nonce();
    // the roots, as new sends them: what new would refuse is not listed (coordinator's audit)
    let mut args = vec!["dirs", folder, nonce.as_str()];
    args.extend(host.new_roots.iter().map(String::as_str));
    let (mut c, input) = own_login(config, host, &args)?;
    let f = match run_with(&mut c, input, deadline, 1 << 20) {
        Ok(f) => f,
        Err(RunError::Timeout) => {
            return Err(Error::new(
                Code::HostTimeout,
                format!("no answer within {} s", deadline.as_secs()),
            ));
        }
        Err(RunError::TooLarge) => {
            return Err(Error::new(Code::TooLarge, "more folders than can be shown"));
        }
        Err(RunError::Spawn(e)) => {
            let what = if host.local {
                "/bin/sh"
            } else {
                config.ssh_program.as_str()
            };
            return Err(crate::cannot_run(
                what,
                (!host.local).then_some("ssh.program"),
                &e,
            ));
        }
        Err(RunError::Io(e)) => {
            return Err(Error::new(
                Code::Spawn,
                format!("cannot ask {}: {e}", host.name),
            ));
        }
    };
    listed(&f, &nonce, &host.name, folder, host.local)
}

/// The home rule's answers, the same for new and dirs.
fn home_rule(c: &str, folder: &str, host: &str) -> (Code, String) {
    match c {
        "no_access" => (
            Code::FolderMissing,
            format!("folder {folder} cannot be read or entered on {host}"),
        ),
        "no_home" => (
            Code::OutsideHome,
            format!(
                "the login on {host} has no home (or it is /), so no folder is allowed · hosts.{host}.new_roots names others"
            ),
        ),
        "bad_root" => (
            Code::ConfigInvalid,
            format!("hosts.{host}.new_roots: {host} refused a root (not absolute, or /)"),
        ),
        _ => (
            Code::OutsideHome,
            format!(
                "folder {folder} is not in your home on {host} · other folders go in hosts.{host}.new_roots"
            ),
        ),
    }
}

/// Only what is between `DIRS <nonce>` and `END <nonce>` (a login's rc files may print before), only P, H, D, R and MORE lines, each name
/// cleaned of control characters before anything draws it (C1 ones pass the agent's filter: audit).
pub(crate) fn listed(
    f: &Finished,
    nonce: &str,
    host: &str,
    folder: &str,
    local: bool,
) -> Result<Listed, Error> {
    let out = String::from_utf8_lossy(&f.stdout);
    let last = out.lines().next_back().unwrap_or_default();
    let code = last
        .strip_prefix("ERR ")
        .filter(|c| daneel_proto::is_token(c, 64));
    match (f.status.code(), code) {
        (Some(0), _) => {}
        (Some(255), _) if !local => return Err(failure(&String::from_utf8_lossy(&f.stderr))),
        (Some(2), Some("no_folder")) => {
            return Err(Error::new(
                Code::FolderMissing,
                format!("folder {folder} does not exist on {host} · daneel never creates folders"),
            ));
        }
        (Some(2), Some(c @ ("outside_home" | "no_access" | "no_home" | "bad_root"))) => {
            let (code, said) = home_rule(c, folder, host);
            return Err(Error::new(code, said));
        }
        (Some(2), Some("unknown_verb") | None) | (Some(126 | 127), _) => {
            return Err(Error::new(
                Code::AgentMissing,
                format!("{host}'s daneel-agent cannot list folders (too old, or not there)"),
            ));
        }
        (_, Some(c)) => {
            return Err(Error::new(
                Code::AgentError,
                format!("{host}'s agent refused it: {c}"),
            ));
        }
        (s, None) => {
            return Err(Error::new(
                Code::AgentError,
                format!("its agent ended with status {s:?}"),
            ));
        }
    }
    let (start, end) = (format!("DIRS {nonce}"), format!("END {nonce}"));
    let mut lines = out.lines().skip_while(|l| *l != start);
    if lines.next().is_none() || out.lines().next_back() != Some(end.as_str()) {
        return Err(Error::new(
            Code::AgentProtocol,
            format!("{host}'s answer to dirs is not understood"),
        ));
    }
    let mut got = Listed::default();
    for l in lines.take_while(|l| *l != end) {
        if let Some(p) = l.strip_prefix("P ") {
            got.programs = p
                .split(',')
                .filter(|p| PROGRAMS.contains(p))
                .map(str::to_owned)
                .collect();
        } else if let Some(h) = l.strip_prefix("H ").filter(|h| h.starts_with('/')) {
            got.home = Some(daneel_proto::clean(h));
        } else if let Some(d) = l.strip_prefix("D ") {
            got.dirs.push(daneel_proto::clean(d));
        } else if let Some(r) = l.strip_prefix("R ") {
            got.recent.push(daneel_proto::clean(r));
        } else if l.starts_with("MORE ") {
            got.more = true;
        }
    }
    got.dirs.sort_unstable();
    Ok(got)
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

    /// new-check's answers (hand check f7200f5 and its audit): its own nonce's NEWOK only; an older agent leaves the arguments as all that was
    /// checked; its refusals are new's; nothing says the window may be there (a check makes none).
    #[test]
    fn what_new_check_answered() {
        let ask = |code: i32, out: &str| {
            checked(&done(code, out), "n1", "host-a", ("/srv", "shell"), false)
        };
        assert_eq!(ask(0, "NEWOK n1\n").ok(), Some(Checked::Host));
        assert_eq!(ask(0, "a hook\nNEWOK n1\n").ok(), Some(Checked::Host));
        assert_eq!(
            ask(0, "NEWOK n2\n").map_err(|e| e.code),
            Err(Code::AgentProtocol),
            "another nonce"
        );
        assert_eq!(ask(2, "ERR unknown_verb\n").ok(), Some(Checked::Arguments));
        assert_eq!(
            ask(2, "ERR outside_home\n").map_err(|e| e.code),
            Err(Code::OutsideHome)
        );
        assert_eq!(
            ask(2, "ERR not_on_path\n").map_err(|e| e.code),
            Err(Code::ProgramMissing)
        );
        assert_eq!(
            ask(1, "ERR no_tmux\n").map_err(|e| e.code),
            Err(Code::TmuxDown)
        );
        for (code, out) in [(1, ""), (20, ""), (22, "")] {
            let e = ask(code, out).expect_err("refused");
            assert!(!e.message.contains("may be there"), "{code}: {}", e.message);
        }
        // this machine's sh ending 255 is the check's, not ssh's
        let e =
            checked(&done(255, ""), "n1", "host-a", ("/srv", "shell"), true).expect_err("refused");
        assert!(!e.message.contains("may be there"), "{}", e.message);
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
            (2, "ERR no_access\n", Code::FolderMissing),
            (2, "ERR outside_home\n", Code::OutsideHome),
            (2, "ERR no_home\n", Code::OutsideHome),
            (2, "ERR bad_root\n", Code::ConfigInvalid),
            (2, "ERR bad_program_path\n", Code::ProgramMissing),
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

    /// dirs as the client takes it: only between DIRS and END of its nonce, only P H D R MORE, programs from the list, names cleaned, sorted.
    #[test]
    fn what_dirs_answered() {
        let out = "motd line\nDIRS n1\nP shell,claude,rm\nH /data/h\nD web\nD api\nD x\u{9b}y\nR /src/web\nNOISE\nMORE D\nEND n1\n";
        let got = listed(&done(0, out), "n1", "h", "/src", false).expect("listed");
        assert_eq!(got.programs, ["shell", "claude"]);
        assert_eq!(got.home.as_deref(), Some("/data/h"));
        assert_eq!(got.dirs, ["api", "web", "x\u{fffd}y"]);
        assert_eq!(
            (got.recent.as_slice(), got.more),
            (["/src/web".to_owned()].as_slice(), true)
        );
        for (c, out, want) in [
            (0, "DIRS n0\nEND n0\n", Code::AgentProtocol),
            (0, "DIRS n1\nD a\n", Code::AgentProtocol),
            (2, "ERR no_folder\n", Code::FolderMissing),
            (2, "ERR no_access\n", Code::FolderMissing),
            (2, "ERR outside_home\n", Code::OutsideHome),
            (2, "ERR unknown_verb\n", Code::AgentMissing),
        ] {
            assert_eq!(
                listed(&done(c, out), "n1", "h", "/src", false).map_err(|e| e.code),
                Err(want),
                "{c} {out}"
            );
        }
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
            ("/a'b", "shell", "n"),
            ("/a\\b", "shell", "n"),
            ("//etc", "shell", "n"),
            ("/a", "shell", "a'b"),
        ] {
            assert!(check(f, p, n).is_err(), "{f:?} {p} {n:?}");
        }
    }
}
