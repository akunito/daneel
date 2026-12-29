//! This machine: its own agent, which is built in, and its tmux server.

use crate::agent;
use crate::run::{Finished, RunError, run};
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
    socket_from(config, |k| std::env::var_os(k))
}

/// The person's tmux prefix (Peek's stop key, when nothing else is set): read from the server this process runs in ($TMUX, the one the person
/// presses keys in), checked as `socket_from` checks it (absolute, a socket, this user's), else from the configured one; read-only, 2 s at
/// most. As tmux prints it: one line (measured on 3.8a: `C-\`, and `Escape` for C-[), `None` for none.
pub fn person_prefix(config: &Config) -> Option<String> {
    let uid = daneel_sys::uid();
    let inside = std::env::var_os("TMUX")
        .as_deref()
        .and_then(inside)
        .filter(|p| {
            std::fs::metadata(p)
                .is_ok_and(|m| p.is_absolute() && m.file_type().is_socket() && m.uid() == uid)
        });
    let socket = inside.or_else(|| config.tmux_socket.as_ref().map(PathBuf::from))?;
    let out = tmux_at(
        &socket,
        &["show-options", "-gv", "prefix"],
        std::time::Duration::from_secs(2),
    )?;
    Some(out.trim().to_owned())
}

/// The socket in a $TMUX (`SOCKET,PID,SESSION`), bytes as they are: all before the last two fields, which are numbers. tmux 3.8a's own client
/// cuts at the first comma (tmux.c, main), so a server whose path has one is not reached by it, and is here. An empty path (an empty $TMUX,
/// or one that begins with its comma) is not inside a tmux, as for tmux.
pub fn inside(tmux: &std::ffi::OsStr) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let b = tmux.as_bytes();
    let mut end = b.len();
    for _ in 0..2 {
        match b[..end].iter().rposition(|&c| c == b',') {
            Some(i) => end = i,
            None => break,
        }
    }
    (end > 0).then(|| PathBuf::from(std::ffi::OsStr::from_bytes(&b[..end])))
}

/// `socket` from another environment than this process's (tests: set_var is unsafe in edition 2024). tmux.socket wins; inside a tmux, that
/// server, the socket $TMUX names (`inside`); the default place only outside one
/// (24 Dec: a daneel inside a lab server, with no tmux.socket, wrote on the default server, the person's live one). A $TMUX that names no
/// socket of ours is no server, never the default one: that is another server.
pub fn socket_from(
    config: &Config,
    get: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    if let Some(s) = &config.tmux_socket {
        return Some(s.into());
    }
    let uid = daneel_sys::uid();
    if let Some(path) = get("TMUX").as_deref().and_then(inside) {
        let m = std::fs::metadata(&path).ok()?;
        return (path.is_absolute() && m.file_type().is_socket() && m.uid() == uid).then_some(path);
    }
    let dir = |k| get(k).map(PathBuf::from).filter(|p| p.is_absolute());
    let bases = match dir("TMUX_TMPDIR") {
        Some(d) => [Some(d), None],
        None => [dir("XDG_RUNTIME_DIR"), Some("/tmp".into())],
    };
    bases.into_iter().flatten().find_map(|base| {
        // as tmux (make_label: realpath of the base, then tmux-UID): its $TMUX names that path, and the service and a client inside a tmux
        // must name one server alike (macOS's /tmp is /private/tmp; audit)
        let dir = std::fs::canonicalize(base)
            .ok()?
            .join(format!("tmux-{uid}"));
        // As tmux itself: anyone could have made it.
        let m = std::fs::symlink_metadata(&dir).ok()?;
        let own = m.is_dir() && m.uid() == uid && m.permissions().mode() & 0o007 == 0;
        let path = dir.join("default");
        let is_socket = std::fs::metadata(&path).is_ok_and(|m| m.file_type().is_socket());
        (own && is_socket).then_some(path)
    })
}

/// Asks the built-in agent, so that nothing has to be installed and its version is always this one.
/// A verb of this machine's own agent that changes something (end-agent, restart-pane, …), with ARGS as its words and `input` on its stdin:
/// the same program and environment as `ask`, the whole answer back for `ssh::changed` to read as an installed agent's.
pub(crate) fn agent_change(
    config: &Config,
    args: &[&str],
    input: std::process::Stdio,
    deadline: Duration,
) -> Result<Finished, Error> {
    let mut c = Command::new("/bin/sh");
    c.args(["-c", agent(), "daneel-agent"])
        .args(args)
        .env(
            "DANEEL_TMUX_SOCKET",
            socket(config).unwrap_or_else(|| "/dev/null".into()),
        )
        .env(
            "DANEEL_TMUX_TIMEOUT",
            config.poll_timeout.as_secs().clamp(1, 4).to_string(),
        )
        .env_remove("TMUX");
    match crate::run::run_with(&mut c, input, deadline, 4096) {
        Ok(f) => Ok(f),
        Err(RunError::Timeout) => Err(Error::new(
            Code::HostTimeout,
            "this machine's agent did not answer in time",
        )),
        Err(RunError::TooLarge) => Err(Error::new(Code::TooLarge, "its agent said too much")),
        Err(RunError::Spawn(e) | RunError::Io(e)) => {
            Err(Error::new(Code::Spawn, format!("cannot run /bin/sh: {e}")))
        }
    }
}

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
/// `stop` as for `view`.
pub fn peek(config: &Config, server: &str, pane: &str, named: &str, stop: &str) -> crate::Ended {
    if let Err(e) = crate::ssh::stop_word(crate::How::Peek, stop) {
        return crate::Ended::Gone(e);
    }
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
    ]);
    if !stop.is_empty() {
        c.arg(stop);
    }
    c.env(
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

/// [`tmux`] with how it went, for a caller that must know whether what it asked may have been done.
pub fn tmux_finished(
    config: &Config,
    args: &[&str],
    deadline: Duration,
) -> Result<Finished, RunError> {
    let socket = socket(config)
        .ok_or_else(|| RunError::Spawn(std::io::Error::other("no tmux server is running here")))?;
    let mut c = Command::new("tmux");
    c.args(["-N", "-u", "-S"])
        .arg(socket)
        .args(args)
        .env_remove("TMUX");
    run(&mut c, deadline, 64 << 10)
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
        Err(RunError::Spawn(e) | RunError::Io(e)) => Err(crate::cannot_run("tmux", None, &e)),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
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

    /// Inside a tmux its server, never the default one; tmux.socket over both; a $TMUX that is no socket of ours is none (24 Dec).
    #[test]
    fn inside_a_tmux_its_server_is_the_one() {
        use std::os::unix::fs::DirBuilderExt;
        let lab = daneel_lab::LabRoot::new("insidetmux");
        let base = lab.path().join("tmp");
        let uid = daneel_sys::uid();
        let def_dir = base.join(format!("tmux-{uid}"));
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&def_dir)
            .expect("mkdir");
        let (def, inside, other, plain) = (
            def_dir.join("default"),
            lab.path().join("inside"),
            lab.path().join("other"),
            lab.path().join("plain"),
        );
        let _l = [&def, &inside, &other]
            .map(|p| std::os::unix::net::UnixListener::bind(p).expect("bind"));
        std::fs::write(&plain, "").expect("write");
        let conf = lab.path().join("c.toml");
        std::fs::write(&conf, "").expect("write");
        let none = daneel_core::config::load_file(&conf).expect("config");
        let mut set = none.clone();
        set.tmux_socket = Some(other.to_str().expect("UTF-8").to_owned());
        let env = |tmux: Option<String>| {
            let base = base.clone();
            move |k: &str| match k {
                "TMUX_TMPDIR" => Some(base.clone().into_os_string()),
                "TMUX" => tmux.clone().map(Into::into),
                _ => None,
            }
        };
        let of = |p: &std::path::Path| Some(format!("{},4242,0", p.display()));
        assert_eq!(super::socket_from(&none, env(None)), Some(def.clone()));
        assert_eq!(
            super::socket_from(&none, env(Some(String::new()))),
            Some(def.clone())
        );
        assert_eq!(
            super::socket_from(&none, env(of(&inside))),
            Some(inside.clone())
        );
        assert_eq!(super::socket_from(&set, env(of(&inside))), Some(other));
        // not a socket, gone, or relative: none at all, not the default server
        assert_eq!(super::socket_from(&none, env(of(&plain))), None);
        assert_eq!(
            super::socket_from(&none, env(of(&lab.path().join("gone")))),
            None
        );
        assert_eq!(
            super::socket_from(&none, env(Some("inside,1,0".into()))),
            None
        );
        // a relative path to a real socket of ours: none (the dir of this process is not the server's)
        let cwd = std::env::current_dir().expect("cwd");
        let up = "../".repeat(cwd.components().count() - 1);
        let rel = format!(
            "{up}{}",
            inside.display().to_string().trim_start_matches('/')
        );
        assert!(std::path::Path::new(&rel).exists(), "{rel}");
        assert_eq!(
            super::socket_from(&none, env(Some(format!("{rel},1,0")))),
            None
        );
        // a leading comma is no $TMUX, as for tmux: the default place
        assert_eq!(
            super::socket_from(&none, env(Some(",1,0".into()))),
            Some(def.clone())
        );
        // a symlinked TMUX_TMPDIR: the server's own path, as tmux puts it in $TMUX
        let link = lab.path().join("link");
        std::os::unix::fs::symlink(&base, &link).expect("symlink");
        let linked = move |k: &str| (k == "TMUX_TMPDIR").then(|| link.clone().into_os_string());
        assert_eq!(
            super::socket_from(&none, linked),
            Some(def.canonicalize().expect("real"))
        );
        // bytes as they are; a comma of the path stays
        use std::os::unix::ffi::OsStrExt;
        let raw = std::ffi::OsStr::from_bytes(b"/a\xff/b,c,1,0");
        assert_eq!(
            super::inside(raw),
            Some(PathBuf::from(std::ffi::OsStr::from_bytes(b"/a\xff/b,c")))
        );
        assert_eq!(super::inside(std::ffi::OsStr::new("")), None);
        // the uid check: not testable here without a second user (a socket of another's); it is the check tmux itself makes on its dir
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
