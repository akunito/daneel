//! This machine: its own agent, which is built in, and its tmux server.

use crate::agent;
use crate::run::{RunError, run};
use crate::ssh::{MAX_ANSWER, answer};
use daneel_core::config::Config;
use daneel_core::{Code, Error};
use daneel_proto::{Reply, nonce};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

/// The user's own tmux server, for reading and for writing alike. Only what the environment names: a test that sets its own cannot reach the real one.
pub fn socket(config: &Config) -> Option<PathBuf> {
    if let Some(s) = &config.tmux_socket {
        return Some(s.into());
    }
    let dir = |k| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let uid = daneel_sys::uid();
    let bases = match dir("TMUX_TMPDIR") {
        Some(d) => [Some(d), None],
        None => [dir("XDG_RUNTIME_DIR"), Some("/tmp".into())],
    };
    bases.into_iter().flatten().find_map(|base| {
        let dir = base.join(format!("tmux-{uid}"));
        // As tmux itself: anyone could have made it.
        let m = std::fs::symlink_metadata(&dir).ok()?;
        let own = m.is_dir() && m.uid() == uid && m.permissions().mode() & 0o007 == 0;
        let path = dir.join("default");
        let is_socket = std::fs::metadata(&path).is_ok_and(|m| m.file_type().is_socket());
        (own && is_socket).then_some(path)
    })
}

/// Asks the built-in agent, so that nothing has to be installed and its version is always this one.
pub(crate) fn ask(config: &Config, verb: &str) -> Result<Reply, Error> {
    let nonce = nonce();
    let mut c = Command::new("/bin/sh");
    c.args(["-c", agent(), "daneel-agent", verb, &nonce])
        // Always set: without it the agent would look for a server by itself.
        .env(
            "DANEEL_TMUX_SOCKET",
            socket(config).unwrap_or_else(|| "/dev/null".into()),
        )
        // `timeout` leaves the process group that is killed at the deadline.
        .env(
            "DANEEL_TMUX_TIMEOUT",
            config.poll_timeout.as_secs().clamp(1, 4).to_string(),
        )
        .env_remove("TMUX");
    match run(&mut c, config.poll_timeout, MAX_ANSWER) {
        // this machine has no deliver to set: the agent belongs beside daneel
        Ok(f) => answer(&f, &nonce, "this machine").map_err(|e| {
            if e.code == Code::AgentMissing && e.to_do().is_some() {
                e.says(&daneel_i18n::errors::INSTALL_AGENT_BESIDE, &[])
            } else {
                e
            }
        }),
        Err(RunError::Timeout) => Err(Error::new(
            Code::HostTimeout,
            "this machine's tmux did not answer in time",
        )),
        Err(RunError::TooLarge) => Err(Error::new(Code::AgentProtocol, "the answer is too large")),
        Err(RunError::Spawn(e) | RunError::Io(e)) => {
            Err(Error::new(Code::Spawn, format!("cannot run /bin/sh: {e}")))
        }
    }
}

/// Peek of a pane of this machine (board 45): the built-in agent's `peek`, attached to this terminal as it is to another machine's. TMUX
/// unset, or tmux will not attach from inside one of its own panes; `named` as for a view (`view_number`).
pub fn peek(config: &Config, server: &str, pane: &str, named: &str) -> crate::Ended {
    let mut c = Command::new("/bin/sh");
    c.args([
        "-c",
        agent(),
        "daneel-agent",
        "peek",
        server,
        pane,
        "where",
        named,
    ])
    .env(
        "DANEEL_TMUX_SOCKET",
        socket(config).unwrap_or_else(|| "/dev/null".into()),
    )
    .env(
        "DANEEL_TMUX_TIMEOUT",
        config.poll_timeout.as_secs().clamp(1, 4).to_string(),
    )
    .env_remove("TMUX");
    // as long as the peek is open: no deadline, as for a view
    match c.spawn().and_then(|mut c| c.wait()) {
        Ok(s) => crate::ssh::ended_by(s.code(), crate::How::Peek),
        Err(e) => crate::Ended::Broken(Error::new(Code::Spawn, format!("cannot run /bin/sh: {e}"))),
    }
}

/// Text as tmux's last argument, after `--`: tmux ends a command at an argument's final `;` and takes a final `\;` for a plain one (measured on
/// 3.7b and 3.8a: "a;" is "a", "a \;" is "a ;"; the engine's send-keys does the same).
pub fn last_arg(s: &str) -> std::borrow::Cow<'_, str> {
    if s.ends_with(';') {
        let mut t = s.to_owned();
        t.insert(t.len() - 1, '\\');
        std::borrow::Cow::Owned(t)
    } else {
        std::borrow::Cow::Borrowed(s)
    }
}

/// A name for new-window -n, new-window -c or rename-window, taken as it is: those expand formats in it (measured on 3.7b and 3.8a:
/// "#{pane_id}r" became "%0r", "#(…)" became nothing), so a # is doubled; then as last_arg. Not a run of # before `[`: tmux keeps that as it is
/// (measured on 3.7b and 3.8a: `a#[bg=red]` and `a##[x` are stored as given, `a##[x` from a doubled `a#[x`; the dotfiles' rename test saw
/// `docs#[bg=red]` saved as `docs##[bg=red]`).
pub fn literal(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.contains('#') {
        return last_arg(s);
    }
    let b = s.as_bytes();
    let mut t = String::with_capacity(s.len() + 8);
    let mut i = 0;
    while let Some(k) = s[i..].find('#') {
        let start = i + k;
        let end = start + b[start..].iter().take_while(|&&c| c == b'#').count();
        t.push_str(&s[i..end]);
        if b.get(end) != Some(&b'[') {
            t.push_str(&s[start..end]);
        }
        i = end;
    }
    t.push_str(&s[i..]);
    if t.ends_with(';') {
        t.insert(t.len() - 1, '\\');
    }
    std::borrow::Cow::Owned(t)
}

/// `tmux` with `input` on its stdin (a file: run_with's input must not be a pipe this process fills), for a text too long to be a word of argv
/// (Linux refuses one of 131072 bytes or more, MAX_ARG_STRLEN: measured on 7.3.8, 131071 passes, 131072 "Argument list too long").
pub fn tmux_input(
    config: &Config,
    args: &[&str],
    input: std::fs::File,
    deadline: Duration,
) -> Option<String> {
    let mut c = Command::new("tmux");
    c.args(["-N", "-u", "-S"])
        .arg(socket(config)?)
        .args(args)
        .env_remove("TMUX");
    let f = crate::run::run_with(&mut c, input.into(), deadline, 4 << 20).ok()?;
    f.status
        .success()
        .then(|| String::from_utf8_lossy(&f.stdout).into_owned())
}

/// Runs commands on the local tmux server, never starting one; returns what they print. `None`: no server, or not done in time. A frozen server still
/// does what it was asked once it goes on, even if the client that asked was killed (measured on 3.7b).
pub fn tmux(config: &Config, args: &[&str], deadline: Duration) -> Option<String> {
    tmux_at(&socket(config)?, args, deadline)
}

/// [`tmux`] for a server named by its socket.
pub fn tmux_at(socket: &std::path::Path, args: &[&str], deadline: Duration) -> Option<String> {
    let mut c = Command::new("tmux");
    c.args(["-N", "-u", "-S"])
        .arg(socket)
        .args(args)
        .env_remove("TMUX");
    // A screenful of colours is 200 KB (measured).
    let f = run(&mut c, deadline, 4 << 20).ok()?;
    f.status
        .success()
        .then(|| String::from_utf8_lossy(&f.stdout).into_owned())
}

/// A tmux command that stays until somebody ends it, such as display-menu: run from outside the server it waits until its menu closes
/// (measured on 3.7b, D4a: a 1 s deadline took an open menu for a failure). Started, and watched for `settle`: an error by then is
/// returned with what tmux said; still running, it is open, and left to its user.
pub fn tmux_opened(config: &Config, args: &[&str], settle: Duration) -> Result<(), String> {
    tmux_opened_child(config, args, settle).map(drop)
}

/// `tmux_opened` for a process that lives on: the child that is still running after `settle`, which the caller must `try_wait` until it has
/// ended (dropped, it becomes a zombie when the popup closes). `None`: it ended within `settle`, successfully.
pub fn tmux_opened_child(
    config: &Config,
    args: &[&str],
    settle: Duration,
) -> Result<Option<std::process::Child>, String> {
    use std::process::Stdio;
    let mut c = Command::new("tmux");
    c.args(["-N", "-u", "-S"])
        .arg(socket(config).ok_or("no tmux server is running here")?)
        .args(args)
        .env_remove("TMUX")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("tmux: {e}"))?;
    let end = std::time::Instant::now() + settle;
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(None),
            Ok(Some(_)) => {
                let mut said = String::new();
                if let Some(mut e) = child.stderr.take() {
                    use std::io::Read;
                    let _ = e.by_ref().take(4096).read_to_string(&mut said);
                }
                return Err(said.trim().to_owned());
            }
            Ok(None) if std::time::Instant::now() >= end => return Ok(Some(child)),
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// The same for what may be large (a pane's whole history): its bytes, or why not. A failed command is a pane that is gone.
pub fn tmux_bytes(
    config: &Config,
    args: &[&str],
    deadline: Duration,
    max: usize,
) -> Result<Vec<u8>, Error> {
    let socket = socket(config)
        .ok_or_else(|| Error::new(Code::TmuxDown, "no tmux server is running here"))?;
    let mut c = Command::new("tmux");
    c.args(["-N", "-u", "-S"])
        .arg(socket)
        .args(args)
        .env_remove("TMUX");
    match run(&mut c, deadline, max) {
        Ok(f) if f.status.success() => Ok(f.stdout),
        Ok(f) => Err(Error::new(
            Code::PaneGone,
            String::from_utf8_lossy(&f.stderr).trim().to_owned(),
        )),
        Err(RunError::Timeout) => Err(Error::new(
            Code::HostTimeout,
            format!("tmux did not answer within {} s", deadline.as_secs()),
        )),
        Err(RunError::TooLarge) => Err(Error::new(
            Code::TooLarge,
            format!("more than {} MiB", max >> 20),
        )),
        Err(RunError::Spawn(e) | RunError::Io(e)) => {
            Err(Error::new(Code::Spawn, format!("cannot run tmux: {e}")))
        }
    }
}

#[cfg(test)]
mod tests {
    /// Board 44: this machine's own poll says it in words, as the other hosts do, and no number ("no answer within N ms").
    #[test]
    fn a_tmux_that_does_not_answer_is_said_in_words() {
        let lab = daneel_lab::LabRoot::new("localtimeout");
        std::fs::create_dir_all(lab.path()).expect("mkdir");
        let (sock, conf) = (lab.path().join("s"), lab.path().join("c.toml"));
        // a socket that takes the connection and never answers
        let _listener = std::os::unix::net::UnixListener::bind(&sock).expect("bind");
        std::fs::write(
            &conf,
            format!(
                "[tmux]\nsocket = \"{}\"\n[poll]\ntimeout_ms = 300\n",
                sock.display()
            ),
        )
        .expect("write");
        let config = daneel_core::config::load_file(&conf).expect("config");
        let e = super::ask(&config, "snapshot").expect_err("no answer");
        assert_eq!(e.code, daneel_core::Code::HostTimeout, "{e}");
        assert_eq!(e.message, "this machine's tmux did not answer in time");
    }

    #[test]
    fn a_final_semicolon_is_kept() {
        assert_eq!(super::last_arg("a;"), "a\\;");
        assert_eq!(super::last_arg("a;b"), "a;b");
        assert_eq!(super::last_arg("-d x"), "-d x");
        assert_eq!(super::literal("d#{x}s"), "d##{x}s");
        assert_eq!(super::literal("##;"), "####\\;");
        assert_eq!(super::literal("a;"), "a\\;");
        assert_eq!(super::literal("plain"), "plain");
        // a run of # before [ as it is, every other doubled (measured)
        assert_eq!(super::literal("docs#[bg=red]"), "docs#[bg=red]");
        assert_eq!(super::literal("a##[x#{y}#"), "a##[x##{y}##");
        assert_eq!(super::literal("#,#[#"), "##,#[##");
    }
}
