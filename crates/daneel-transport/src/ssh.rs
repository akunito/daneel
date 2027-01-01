use crate::agent;
use crate::run::{Finished, RunError, run, run_with};
use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error, quote};
use daneel_proto::{Reply, WireError, clean, nonce, parse};
use daneel_sys::memory_file;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// Who uses a connection. Each role has its own. What the user looks at (`view`) is a connection of its own, with the user's own keys: it must not end up
/// on one that the poller's restricted key has opened, and one that is stuck is only that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The poller: read-only verbs.
    Ctl,
    /// One call each, always on a new connection: an open one says nothing about whether the next can be made.
    Check,
}

/// A snapshot is about 160 bytes a pane.
pub(crate) const MAX_ANSWER: usize = 4 << 20;

/// The greatest age of a shared connection. sshd reads a key's options, the forced command among them (a store path on a NixOS host), when the
/// connection is authenticated, and polls keep a shared connection alive for ever: after a deploy of the host the service went on with the agent of
/// before (measured 27 Dec on a polling machine: over a connection up since the deploy `usage` gave 2 lines, over a new one 19), and once that path
/// is collected every call over it fails. Renewed at this age, and at once when a call over it finds no agent (`call`). Cost: one new connection a
/// host every 15 minutes (the lab test `a_shared_connection_is_renewed_at_its_age` prints how long a renewing poll took).
const RENEW_AFTER: Duration = Duration::from_secs(15 * 60);

pub(crate) struct Ssh<'a> {
    config: &'a Config,
    role: Role,
    /// Where the control sockets are; `None`: no shared connections.
    control_dir: Option<PathBuf>,
    /// Each control socket's time when the connection there last answered with an agent: only that connection is renewed at a missing agent.
    answered: Mutex<HashMap<PathBuf, SystemTime>>,
}

impl<'a> Ssh<'a> {
    pub fn new(config: &'a Config, role: Role, runtime: Option<&Path>) -> Self {
        Ssh {
            config,
            role,
            // One that cannot be used safely is the same as none.
            control_dir: runtime.and_then(|r| control_dir(r, role).ok()),
            answered: Mutex::new(HashMap::new()),
        }
    }

    /// Named after the host and what the connection depends on, so that changing the configuration never reuses the old connection. Not ssh's `%C`: a stuck
    /// connection is dropped by removing its socket, so its path has to be known.
    fn socket(&self, host: &Host) -> Option<PathBuf> {
        let dir = self.control_dir.as_ref()?;
        let mut h = DefaultHasher::new();
        // Two checks at once must not share.
        if self.role == Role::Check {
            std::process::id().hash(&mut h);
        }
        (
            &host.ssh,
            &self.config.ssh_config,
            &self.config.ssh_program,
            &self.config.ssh_identity,
        )
            .hash(&mut h);
        Some(dir.join(format!("{}-{:016x}", host.name, h.finish())))
    }

    fn command(&self, host: &Host) -> Command {
        let mut c = Command::new(&self.config.ssh_program);
        // The options below do not reach the ssh of a ProxyJump; without a terminal (see `run`) this is the one way left for it to ask for a password.
        c.env("SSH_ASKPASS_REQUIRE", "never");
        if let Some(f) = &self.config.ssh_config {
            c.arg("-F").arg(f);
        }
        // No terminal, no agent or X11 forwarding, never a question. RemoteCommand and LocalCommand could come from the user's own configuration and would
        // replace or add to what is run here; LogLevel too, and QUIET would hide the messages that `failure` reads.
        c.args(["-T", "-a", "-x"]);
        for o in [
            "BatchMode=yes",
            "StrictHostKeyChecking=yes",
            "ClearAllForwardings=yes",
            "RemoteCommand=none",
            "PermitLocalCommand=no",
            "SessionType=default",
            "ForkAfterAuthentication=no",
            "UpdateHostKeys=no",
            "LogLevel=ERROR",
            "ServerAliveInterval=5",
            "ServerAliveCountMax=2",
        ] {
            c.arg("-o").arg(o);
        }
        if let Some(key) = &self.config.ssh_identity {
            c.args(["-o", "IdentitiesOnly=yes", "-o", "IdentityAgent=none"]);
            // ssh's own order has hostbased and GSSAPI (a Kerberos ticket) before any key: a login that is not this key's
            c.args(["-o", "PreferredAuthentications=publickey"]);
            // a token's keys count as named by an IdentityFile when its .pub is there (sshconnect2.c, read)
            c.args(["-o", "PKCS11Provider=none"]);
            // Not -i: given a file that does not exist, that falls back to the user's default keys (measured with `ssh -G`, OpenSSH 10.5p1).
            c.arg("-o").arg(format!("IdentityFile=\"{key}\""));
        }
        c.arg("-o").arg(format!(
            "ConnectTimeout={}",
            self.config.poll_timeout.as_secs().max(1)
        ));
        match self.socket(host) {
            Some(p) => {
                c.args(["-o", "ControlMaster=auto", "-o", "ControlPersist=60", "-S"])
                    .arg(p);
            }
            None => {
                c.args(["-o", "ControlMaster=no", "-S", "none"]);
            }
        }
        c
    }

    /// What ssh would log in to this host with besides `ssh.identity`, because its own configuration names it: as it writes them. A key is tried after
    /// ours, so when the host refuses ours (a `from=` that does not match too) that one logs in, with all that it may do; a certificate is tried
    /// before any key. The answer looks the same (measured on 10.5p1 and 10.6p2), and no option takes them out again: IdentityFile adds up.
    /// `None`: ssh did not say.
    pub fn other_keys(&self, host: &Host) -> Option<Vec<String>> {
        let Some(own) = &self.config.ssh_identity else {
            return Some(Vec::new());
        };
        // As the login itself: without its options -G names ssh's default keys, and without a command `Match command` and `Match sessiontype` are judged
        // for a shell.
        let home = std::env::var("HOME").unwrap_or_default();
        let mut all: Vec<String> = Vec::new();
        // both questions of the service: a `Match` may leave out the one and not the other
        for verb in ["hello", "snapshot"] {
            let mut c = self.command(host);
            let call = quote::join([host.agent.as_str(), verb, "0"]);
            c.arg("-G").arg("--").arg(&host.ssh).arg(call);
            let f = run(&mut c, self.config.poll_timeout, 1 << 20).ok()?;
            if !f.status.success() {
                return None;
            }
            let real = |p: &str| std::fs::canonicalize(p).ok();
            for k in others_in(&String::from_utf8_lossy(&f.stdout), own, &home, real)? {
                if !all.contains(&k) {
                    all.push(k);
                }
            }
        }
        Some(all)
    }

    /// Asks the host's agent for a verb and reads its answer.
    pub fn ask(&self, host: &Host, verb: &str) -> Result<Reply, Error> {
        let answer = self.call(host, verb);
        if self.role == Role::Check {
            self.disconnect(host);
        }
        answer
    }

    fn call(&self, host: &Host, verb: &str) -> Result<Reply, Error> {
        if let Some(key) = &self.config.ssh_identity
            && let Err(e) = std::fs::metadata(key)
        {
            return Err(
                Error::new(Code::ConfigRead, format!("cannot use {key}: {e}")).at("ssh.identity"),
            );
        }
        // A shared connection that was there before this call: its forced command is the one of when it was made (RENEW_AFTER). A streamed host's
        // agent comes with every call. Only a verb that reads is made again: one that acts must never run twice (none of them comes here today).
        // Renewed at a missing agent only when the connection there is the one whose agent answered last: a host whose agent stays gone is not
        // renewed at every poll (two more ssh runs each, and a host parked for a person was tried past its rule: 31 calls against 29, 2026-12-27).
        let reads = matches!(verb, "hello" | "usage" | "usage2") || verb.starts_with("snapshot");
        let socket = self
            .socket(host)
            .filter(|_| self.role == Role::Ctl && !host.streamed);
        let mut known = false;
        if let Some(s) = &socket
            && let Ok(m) = std::fs::symlink_metadata(s)
        {
            let made = m.modified().ok();
            if older_than(made, SystemTime::now(), RENEW_AFTER) {
                self.retire(host);
            } else {
                known = made.is_some() && self.answered_at(s) == made;
            }
        }
        let (mut answer, mut heard) = self.call_once(host, verb);
        if known && answer.is_err() && heard == Some(false) && reads {
            // the program that connection runs is gone (a deploy collected it): the next call makes a new connection, and the host is not called down for it
            self.retire(host);
            (answer, heard) = self.call_once(host, verb);
        }
        if let Some(s) = &socket {
            self.note_answer(s, heard == Some(true));
        }
        answer
    }

    fn answered_at(&self, socket: &Path) -> Option<SystemTime> {
        self.answered
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(socket)
            .copied()
    }

    /// After a call: the connection at `socket` now (maybe made by that call) answered with an agent (an ERR line too), or did not.
    fn note_answer(&self, socket: &Path, agent: bool) {
        let made = agent
            .then(|| std::fs::symlink_metadata(socket).ok()?.modified().ok())
            .flatten();
        let mut a = self
            .answered
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match made {
            Some(t) => {
                if a.get(socket) != Some(&t) {
                    a.insert(socket.to_path_buf(), t);
                }
            }
            None => {
                a.remove(socket);
            }
        }
    }

    /// One call; and, when the call ran to its end, whether an agent answered (`Some(false)`: a shell's 126/127, or no DANEEL line: the program
    /// the connection runs is gone). An agent's ERR line is an agent that answered.
    fn call_once(&self, host: &Host, verb: &str) -> (Result<Reply, Error>, Option<bool>) {
        let nonce = nonce();
        let mut c = self.command(host);
        let (call, input) = if host.streamed {
            // Plain words, whatever the login shell there is: csh would run a quoted script line by line. `sh` gets the script as its input. A key that
            // is limited to the agent has the host's own one answer, by the last two words.
            c.args(["-o", "StdinNull=no"]);
            let script = memory_file(agent().as_bytes())
                .map_err(|e| Error::new(Code::Spawn, format!("cannot prepare the agent: {e}")));
            let script = match script {
                Ok(s) => s,
                Err(e) => return (Err(e), None),
            };
            (quote::join(["sh", "-s", "--", verb, &nonce]), script.into())
        } else {
            let call = quote::join([host.agent.as_str(), verb, &nonce]);
            (call, Stdio::null())
        };
        c.arg("--").arg(&host.ssh).arg(call);
        let result = match run_with(&mut c, input, self.config.poll_timeout, MAX_ANSWER) {
            Ok(f) => {
                // 255 is ssh's own failure, unless the remote command chose it: with a working connection, ssh has nothing to fail at.
                if f.status.code() == Some(255) && !self.connected(host) {
                    return (Err(failure(&String::from_utf8_lossy(&f.stderr))), None);
                }
                let a = answer(&f, &nonce, &host.name).map_err(|e| placed(e, &host.name));
                return (a, Some(!no_agent(&f)));
            }
            Err(RunError::Spawn(e)) => Err(crate::cannot_run(
                &self.config.ssh_program,
                Some("ssh.program"),
                &e,
            )),
            Err(RunError::Timeout) => {
                // The shared connection may be dead, or its sessions used up by commands that hang on the host: start over with a new one.
                // Given up, not torn down: a call of another thread still running on it (a poll beside a usage ask) ends as it would.
                self.give_up(host);
                Err(Error::new(
                    Code::HostTimeout,
                    "the host did not answer in time",
                ))
            }
            Err(RunError::TooLarge) => {
                self.give_up(host);
                Err(Error::new(Code::AgentProtocol, "the answer is too large"))
            }
            Err(RunError::Io(e)) => Err(Error::new(
                Code::HostUnreachable,
                format!("cannot read ssh's output: {e}"),
            )),
        };
        (result, None)
    }

    /// Whether there is a shared connection and it works.
    fn connected(&self, host: &Host) -> bool {
        if self.socket(host).is_none_or(|s| !s.exists()) {
            return false;
        }
        let mut c = self.command(host);
        c.args(["-O", "check", "--"]).arg(&host.ssh);
        run(&mut c, Duration::from_millis(500), 4096).is_ok_and(|f| f.status.success())
    }

    pub fn retire(&self, host: &Host) {
        if self.control_dir.is_some() {
            self.stop(host);
        }
    }

    /// `-O stop`: the master takes no new call, those on it end as they would, and it exits after the last. A call whose remote command never
    /// ends (a host without `timeout`, a hang outside its limit) would keep it, and its sshd session, for good: one more at every renewal or
    /// timeout (audit, measured: alive 42 s later with the command still running). So its pid, read before the stop, gets SIGTERM once a call's
    /// deadline has passed: by then every call that was on it has given up on its own. Only in a process that lives that long (the service);
    /// a CLI that exits first leaves it as before. Whether the stop was answered.
    fn stop(&self, host: &Host) -> bool {
        let mut c = self.command(host);
        c.args(["-O", "check", "--"]).arg(&host.ssh);
        let pid = run(&mut c, Duration::from_millis(500), 4096)
            .ok()
            .filter(|f| f.status.success())
            .and_then(|f| master_pid(&f.stderr));
        let mut c = self.command(host);
        c.args(["-O", "stop", "--"]).arg(&host.ssh);
        let stopped =
            run(&mut c, Duration::from_millis(500), 4096).is_ok_and(|f| f.status.success());
        if let (true, Some(pid)) = (stopped, pid) {
            let after = self.config.poll_timeout + Duration::from_secs(2);
            let _ = std::thread::Builder::new()
                .name("ssh-stopped".into())
                .spawn(move || {
                    std::thread::sleep(after); // sleep: until every call on the stopped master has met its deadline
                    // a master that ended meanwhile left its number free: only a process still named ssh gets it (batch audit: on macOS,
                    // pids up to 99999, another process of this user could have it by now)
                    if is_ssh(pid) {
                        daneel_sys::terminate(pid);
                    }
                });
        }
        stopped
    }

    /// The shared connection takes no new call (`-O stop`): calls still on it end as they would, the next call makes a new one. Before, a
    /// timeout ran `-O exit`, which ended every call on it: a usage ask that timed out killed the poll running beside it (backlog, 26 Dec).
    /// A stop that worked has unlinked the socket itself; only when it did not (a stuck master does not answer) is the socket removed here, so
    /// that a master another thread made meanwhile keeps its own. A stuck master then lives until its keepalive ends it (a dead network:
    /// about 10 s) or its last session ends. A doctor's check keeps tearing its own down (its master must not outlive it).
    fn give_up(&self, host: &Host) {
        if self.role == Role::Check {
            self.disconnect(host);
            return;
        }
        let Some(socket) = self.socket(host) else {
            return;
        };
        if !self.stop(host) {
            let _ = std::fs::remove_file(&socket);
        }
        self.note_answer(&socket, false);
    }

    /// Drops the shared connection, if there is one, so that the next call makes a new one.
    fn disconnect(&self, host: &Host) {
        let Some(socket) = self.socket(host) else {
            return;
        };
        let mut c = self.command(host);
        c.args(["-O", "exit", "--"]).arg(&host.ssh);
        let _ = run(&mut c, Duration::from_millis(500), 4096);
        // A connection that is stuck does not obey; without its socket it is no longer used, and its keepalive ends it.
        let _ = std::fs::remove_file(socket);
    }
}

/// Whether `pid` is a process named ssh now (`ps -o comm=`: a name, or a path on macOS): none, or another program, is no master of ours.
fn is_ssh(pid: u32) -> bool {
    let mut c = Command::new("ps");
    c.args(["-o", "comm=", "-p"]).arg(pid.to_string());
    run(&mut c, Duration::from_secs(2), 4096).is_ok_and(|f| {
        f.status.success()
            && std::str::from_utf8(&f.stdout)
                .is_ok_and(|o| o.trim().rsplit('/').next() == Some("ssh"))
    })
}

/// The master's pid from `-O check`'s "Master running (pid=N)" (ssh writes it on stderr, ending `\r\n`: measured, OpenSSH 10.5p1).
fn master_pid(said: &[u8]) -> Option<u32> {
    let s = std::str::from_utf8(said).ok()?;
    let rest = &s[s.find("(pid=")? + 5..];
    rest[..rest.find(')')?].parse().ok()
}

/// ssh's output to this terminal, without what osc::Strip takes out; a chunk at a time, as it comes.
fn relay(mut from: std::process::ChildStdout, mut login: Option<std::sync::mpsc::Sender<bool>>) {
    use std::io::{Read, Write};
    let mut strip = crate::osc::Strip::new();
    let mut buf = vec![0u8; 64 << 10];
    let mut out = Vec::with_capacity(64 << 10);
    loop {
        let n = match from.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        };
        out.clear();
        strip.at(std::time::Instant::now(), &mut out);
        strip.feed(&buf[..n], &mut out);
        // Locked per chunk only: what view says once ssh has ended goes to the same terminal.
        let mut to = std::io::stdout().lock();
        if to.write_all(&out).and_then(|()| to.flush()).is_err() {
            return;
        }
        drop(to);
        // what the other side writes comes after the login only
        if let Some(l) = login.take() {
            let _ = l.send(true);
        }
    }
    out.clear();
    strip.finish(&mut out);
    let mut to = std::io::stdout().lock();
    let _ = to.write_all(&out).and_then(|()| to.flush());
}

/// How a view came to its end.
#[derive(Debug)]
pub enum Ended {
    /// Its window is gone, or it was detached.
    Well,
    /// And trying again may help.
    Broken(Error),
    /// It is not there any more.
    Gone(Error),
    /// Its pane is not there any more (agent exit 21), or its tmux there started again since (20, `server_gone`): another pane may be the same
    /// one by its agent or its place (r1b-2b).
    Lost { error: Error, server_gone: bool },
    /// View only, ended by `i` (agent exit 24): open it again as a view to type into.
    Typing,
    /// Peek, ended by Enter (agent exit 26): open it, as the panel's Enter does.
    Open,
    /// Peek, ended by v (agent exit 27): open it View only.
    LookAt,
}

/// What a view is for: to type into (`view`), View only (`look`), or Peek (`peek`, board 45: a popup that closes or hands over by a key).
/// Each a verb of its own there: an agent of before refuses the one it does not know, so nothing is ever shown as what it is not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    Type,
    Look,
    Peek,
}

/// The number a view's session there is named by, `_dnl_N` (R1b: Close view asks the agent to end that session's client): 64 random bits, so
/// that two viewers never get one name; the agent refuses a name that is taken all the same.
pub fn view_number() -> std::io::Result<String> {
    use std::io::Read;
    let mut b = [0u8; 8];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(u64::from_ne_bytes(b).to_string())
}

/// Shows a window of the host in this terminal, for as long as it lasts. `server` is `<pid>-<start time>`; `named`, the view's session number
/// there (`view_number`), which an agent of before ignores. `login` hears `true` when the login is through (r1b-2c): the first bytes from the
/// other side, or an ending only the agent there gives (never one by a signal: ssh may have been killed before its login). `stop`: Peek's stop
/// key, sent as its fifth word, with which `i` types (empty: a Peek that never types; an agent of before ignores the word); checked here as
/// the agent checks it, so that a key it would refuse never goes over ssh.
#[expect(
    clippy::too_many_arguments,
    reason = "what a view is of and how it is shown, each given once"
)]
pub fn view(
    config: &Config,
    host: &Host,
    server: &str,
    pane: &str,
    named: &str,
    how: How,
    stop: &str,
    login: Option<std::sync::mpsc::Sender<bool>>,
) -> Ended {
    if let Err(e) = stop_word(how, stop) {
        return Ended::Gone(e);
    }
    if host.streamed {
        let m =
            "its agent is sent along with every call: to show a pane it has to be installed there";
        return Ended::Gone(
            Error::new(Code::AgentMissing, m)
                .at(format!("hosts.{}", host.name))
                .says(&daneel_i18n::errors::INSTALL_AGENT_SET_DELIVER, &[]),
        );
    }
    let mut c = Command::new(&config.ssh_program);
    if let Some(f) = &config.ssh_config {
        c.arg("-F").arg(f);
    }
    // A terminal and nothing else: no agent or X11 forwarding, no escape character, and none of what the user's configuration may add or put in its place.
    c.args(["-t", "-a", "-x", "-e", "none", "-S", "none"]);
    for o in [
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
    // r1b-2c: a view the service started by itself (retry_views) has nobody to answer a prompt: it ends as a refused login, which is not
    // tried again by itself (sshd holds failed logins against the address)
    if matches!(
        std::env::var("DANEEL_VIEW_AUTO").as_deref(),
        Ok("first" | "rest")
    ) {
        c.args(["-o", "BatchMode=yes"]);
    }
    // `where`: its window's index and folder in the title too; an agent of before ignores the word
    let verb = match how {
        How::Type => "view",
        How::Look => "look",
        How::Peek => "peek",
    };
    let stop = if how == How::Peek { stop } else { "" };
    let call = if stop.is_empty() {
        quote::join([host.agent.as_str(), verb, server, pane, "where", named])
    } else {
        quote::join([
            host.agent.as_str(),
            verb,
            server,
            pane,
            "where",
            named,
            stop,
        ])
    };
    c.arg("--").arg(&host.ssh).arg(call);
    // Its own words only: what it asks for goes to the terminal, and what is at the other end writes there too, through osc::Strip (no clipboard
    // write, no passthrough). ssh keeps the terminal on stdin: raw mode and the window's size are read there (OpenSSH 10.5p1: sshtty.c
    // tcgetattr(fileno(stdin)), channels.c TIOCGWINSZ on the channel's rfd), so a pipe on stdout changes neither.
    let mut child = match c.stderr(Stdio::piped()).stdout(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => {
            return Ended::Broken(crate::cannot_run(
                &config.ssh_program,
                Some("ssh.program"),
                &e,
            ));
        }
    };
    let (relayed, relaying) = std::sync::mpsc::channel::<()>();
    let relayed_login = login.clone();
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let relays = out.map_or(Ok(()), |o| {
        let r = std::thread::Builder::new().spawn(move || {
            relay(o, relayed_login);
            let _ = relayed.send(());
        });
        r.map(drop)
    });
    // Not to its end: a ProxyCommand may keep it open.
    let (say, said) = std::sync::mpsc::channel();
    let listens = err.map_or(Ok(()), |e| {
        let r = std::thread::Builder::new().spawn(move || {
            for l in std::io::BufRead::lines(std::io::BufReader::new(e)) {
                let Ok(l) = l else { return };
                if say.send(l).is_err() {
                    return;
                }
            }
        });
        r.map(drop)
    });
    // A view that shows nothing, or cannot say why it ended, is none: the tab says so, and r tries again.
    if let Err(e) = relays.and(listens) {
        let _ = child.kill();
        let _ = child.wait();
        return Ended::Broken(Error::new(
            Code::Spawn,
            format!("no thread for the view: {e}"),
        ));
    }
    let status = match child.wait() {
        Ok(s) => s,
        Err(e) => return Ended::Broken(Error::new(Code::Spawn, e.to_string())),
    };
    // What it wrote last is on the screen before anything is said about how it ended; not forever, should something else hold the pipe open.
    let _ = relaying.recv_timeout(Duration::from_secs(1));
    if let (Some(l), Some(0 | 2 | 20..=27 | 126 | 127)) = (&login, status.code()) {
        let _ = l.send(true);
    }
    if status.code() == Some(255) {
        let mut words = String::new();
        while let Ok(l) = said.recv_timeout(Duration::from_millis(100)) {
            words.push_str(&l);
            words.push('\n');
        }
        return Ended::Broken(failure(&words));
    }
    ended_by(status.code(), how)
}

/// Peek's stop key as the agent takes it, or why not (refused before any ssh); none for a view that is not Peek.
pub(crate) fn stop_word(how: How, stop: &str) -> Result<(), Error> {
    if how != How::Peek || stop.is_empty() {
        return Ok(());
    }
    daneel_core::keymap::peek_stop_key(stop).map_err(|why| {
        Error::new(
            Code::ConfigInvalid,
            format!("{stop:?} cannot stop typing in Peek: {why}"),
        )
        .at("peek.keys.stop")
    })
}

/// How a view ended, by the exit status of its agent (that of ssh, which passes it on; or of this machine's own agent).
pub(crate) fn ended_by(code: Option<i32>, how: How) -> Ended {
    let error = |code, m: &str| Error::new(code, m);
    match code {
        Some(0) => Ended::Well,
        Some(20) => Ended::Lost {
            error: error(
                Code::AgentError,
                "its tmux server has started again since: the pane is another one now",
            ),
            server_gone: true,
        },
        Some(21) => Ended::Lost {
            error: error(Code::AgentError, "that pane is gone"),
            server_gone: false,
        },
        Some(22) => Ended::Broken(error(Code::TmuxDown, "no tmux server answers there")),
        // the view's random name is there already (R1b): another one, by r
        Some(23) => Ended::Broken(error(
            Code::AgentError,
            "a view of that name is there already",
        )),
        Some(24) if how == How::Look => Ended::Typing,
        // Escape or q: closed
        Some(25) if how == How::Peek => Ended::Well,
        Some(26) if how == How::Peek => Ended::Open,
        Some(27) if how == How::Peek => Ended::LookAt,
        Some(2) if how == How::Look => Ended::Gone(error(
            Code::AgentMissing,
            "its daneel-agent is too old for View only, or refused what it was asked: nothing was shown (install it again there)",
        )),
        Some(2) if how == How::Peek => Ended::Gone(error(
            Code::AgentMissing,
            "its daneel-agent is too old for Peek, or refused what it was asked: nothing was shown (install it again there)",
        )),
        Some(2) => Ended::Gone(error(
            Code::AgentMissing,
            "its daneel-agent is too old to show a pane",
        )),
        Some(126 | 127) => Ended::Gone(error(
            Code::AgentMissing,
            "daneel-agent is not installed on the host",
        )),
        _ => Ended::Broken(error(Code::AgentError, "its tmux has ended")),
    }
}

/// ssh over the user's own login, with no terminal and no question: as a view, as the poller's key may only list panes.
pub(crate) fn own_login(config: &Config, host: &Host, call: &str) -> Command {
    let mut c = Command::new(&config.ssh_program);
    c.env("SSH_ASKPASS_REQUIRE", "never");
    if let Some(f) = &config.ssh_config {
        c.arg("-F").arg(f);
    }
    // -T: a terminal would turn every \n into \r\n and mix stderr into the text.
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
        // what is on stdin goes there (paste's text); with none it is /dev/null, and the agent reads nothing
        "StdinNull=no",
    ] {
        c.arg("-o").arg(o);
    }
    c.arg("--").arg(&host.ssh).arg(call);
    c
}

/// R1b's Close view: the agent there ends the view's tmux client outright (`daneel-agent close`), so that no hook of the user's runs, as a hangup
/// lets client-detached run now and then. `Ok` only where it said it did; any other answer (an agent of before: unknown_verb) leaves the
/// caller to close the view as before.
pub fn close_view(
    config: &Config,
    host: &Host,
    server: &str,
    name: &str,
    deadline: Duration,
) -> Result<(), Error> {
    if host.streamed {
        return Err(Error::new(
            Code::AgentMissing,
            "its agent is sent along with every call",
        ));
    }
    let call = quote::join([host.agent.as_str(), "close", server, name]);
    let f = run(&mut own_login(config, host, &call), deadline, 4096).map_err(|e| match e {
        RunError::Spawn(e) => crate::cannot_run(&config.ssh_program, Some("ssh.program"), &e),
        _ => Error::new(Code::HostTimeout, "the host did not answer in time"),
    })?;
    if f.status.code() == Some(0) && f.stdout.starts_with(b"OK closed") {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&f.stdout);
    let code = said
        .lines()
        .last()
        .and_then(|l| l.strip_prefix("ERR "))
        .filter(|c| daneel_proto::is_token(c, 64));
    Err(Error::new(
        Code::AgentError,
        format!("its agent says {}", code.unwrap_or("nothing")),
    ))
}

/// What `daneel-agent history` printed: the server's id, a line per session of the pane's window, the fence, the text and the end line, or why
/// there is none. Over the user's own login, as a view (the poller's key may only list panes); no terminal, never a question.
pub fn history(
    config: &Config,
    host: &Host,
    args: [&str; 5],
    deadline: Duration,
    max: usize,
) -> Result<Vec<u8>, Error> {
    if host.streamed {
        let m = "its agent is sent along with every call: to export a pane it has to be installed there";
        return Err(Error::new(Code::AgentMissing, m).at(format!("hosts.{}", host.name)));
    }
    let call = quote::join([host.agent.as_str(), "history"].into_iter().chain(args));
    let mut c = own_login(config, host, &call);
    let f = match run(&mut c, deadline, max) {
        Ok(f) => f,
        Err(RunError::Timeout) => {
            return Err(Error::new(
                Code::HostTimeout,
                "the host did not answer in time",
            ));
        }
        Err(RunError::TooLarge) => {
            return Err(Error::new(
                Code::TooLarge,
                format!("more than {} MiB", max >> 20),
            ));
        }
        Err(e @ (RunError::Spawn(_) | RunError::Io(_))) => {
            return Err(spawn_or_lost(e, &config.ssh_program));
        }
    };
    let error = |code, m: &str| Err(Error::new(code, m));
    // What the agent said when it failed: only its last line, and only an `ERR` code. Never the rest of stdout: it is the pane's text, not yet
    // redacted, and may hold escape sequences for the terminal that would show the message (audit).
    let said = f.stdout.strip_suffix(b"\n").unwrap_or(&f.stdout);
    let said = said.rsplit(|&b| b == b'\n').next().unwrap_or_default();
    let code = std::str::from_utf8(said)
        .ok()
        .and_then(|l| l.strip_prefix("ERR "))
        .filter(|c| daneel_proto::is_token(c, 64));
    match (f.status.code(), code) {
        (Some(0), _) => Ok(f.stdout),
        (Some(255), _) => Err(failure(&String::from_utf8_lossy(&f.stderr))),
        (Some(21), _) => error(Code::PaneGone, "that pane is gone"),
        (Some(22), _) => error(Code::TmuxDown, "no tmux server answers there"),
        // The same answer for an agent that does not know the verb and for a login that is the poller's restricted key.
        (Some(2), Some("unknown_verb")) | (Some(2), None) => error(
            Code::AgentMissing,
            "its daneel-agent cannot export (too old), or this login is the restricted key of the service",
        ),
        (Some(126 | 127), _) => error(
            Code::AgentMissing,
            "daneel-agent is not installed on the host",
        ),
        (_, Some("tmux_timeout")) => error(Code::HostTimeout, "its tmux took too long"),
        (_, Some(c)) => Err(Error::new(Code::AgentError, format!("its agent says {c}"))),
        (status, None) => Err(Error::new(
            Code::AgentError,
            match status {
                Some(n) => format!("its agent ended with status {n}"),
                None => "its agent was stopped by a signal".to_owned(),
            },
        )),
    }
}

/// Panel item 5: `daneel-agent seen` of another machine's pane, over the user's own login (never the poller's key: its list is hello and
/// snapshot). `Ok(true)`: it was done and is seen now; `Ok(false)`: it was not done (any more).
pub fn seen(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    deadline: Duration,
) -> Result<bool, Error> {
    let pane = pane.to_string();
    match change(config, host, &["seen", server, &pane], deadline)?.as_str() {
        "OK seen" => Ok(true),
        "OK not_done" => Ok(false),
        _ => Err(Error::new(
            Code::AgentError,
            "its agent said something else",
        )),
    }
}

/// Roles on a session: `daneel-agent role`: that pane's `@daneel_roles` set to `value` (`None`: unset) where it still holds `conversation`
/// (`c:ID` or `o:ID`). `Ok(true)` set, `Ok(false)` the pane holds another conversation now (nothing done). Over the user's own login: the
/// value is names, on or off and times (daneel-client roles.rs), never a text.
pub fn role(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    conversation: &str,
    value: Option<&str>,
    deadline: Duration,
) -> Result<bool, Error> {
    let pane = pane.to_string();
    let args = ["role", server, &pane, conversation, value.unwrap_or("-")];
    match change(config, host, &args, deadline)?.as_str() {
        "OK set" => Ok(true),
        "OK changed" => Ok(false),
        _ => Err(Error::new(
            Code::AgentError,
            "its agent said something else",
        )),
    }
}

/// Panel item 5: `daneel-agent rename`: that pane's tab there is named `name` as it is.
pub fn rename(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    name: &str,
    deadline: Duration,
) -> Result<(), Error> {
    // audit: before ssh, as new's NAME: the quoting of ssh's command line is read by the login shell there
    crate::new::name_ok(name)?;
    let pane = pane.to_string();
    match change(config, host, &["rename", server, &pane, name], deadline)?.as_str() {
        "OK renamed" => Ok(()),
        _ => Err(Error::new(
            Code::AgentError,
            "its agent said something else",
        )),
    }
}

/// Item 14: what `retitle` found and left, for `unrename`. `old` and `left` as tmux shows them (a `\` of a name as `\\`, measured on 3.8a).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retitled {
    /// The window's own automatic-rename before: `Some(on)`, or `None` where it had none of its own.
    pub auto: Option<bool>,
    pub window: String,
    pub left: String,
    pub old: String,
}

/// Item 14: `rename` that answers what was, for undo. `Ok(None)`: the agent there is of before (it does not know retitle) and the tab was
/// renamed with `rename`, so there is nothing to undo; one login more, only against such an agent.
pub fn retitle(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    name: &str,
    deadline: Duration,
) -> Result<Option<Retitled>, Error> {
    crate::new::name_ok(name)?;
    let p = pane.to_string();
    let said = match change(config, host, &["retitle", server, &p, name], deadline) {
        Err(e) if e.code == Code::AgentMissing && e.message == TOO_OLD => {
            return rename(config, host, server, pane, name, deadline).map(|()| None);
        }
        said => said?,
    };
    retitled(&said)
        .map(Some)
        .ok_or_else(|| Error::new(Code::AgentError, "its agent said something else"))
}

/// `OK retitled AUTO<TAB>WINDOW<TAB>LEFT<TAB>OLD`.
fn retitled(said: &str) -> Option<Retitled> {
    let mut f = said.strip_prefix("OK retitled ")?.splitn(4, '\t');
    let auto = match f.next()? {
        "on" => Some(true),
        "off" => Some(false),
        "-" => None,
        _ => return None,
    };
    let window = f.next()?;
    let ok = window
        .strip_prefix('@')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    ok.then(|| Retitled {
        auto,
        window: window.to_owned(),
        left: f.next().unwrap_or_default().to_owned(),
        old: f.next().unwrap_or_default().to_owned(),
    })
}

/// Item 14: the tab back to what retitle found, only where it is still as retitle left it. `Ok(Some(tmux names it now))`, `Ok(None)` when
/// it was changed since (nothing done). The names are sent as tmux showed them, checked as names to send.
pub fn unrename(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    was: &Retitled,
    deadline: Duration,
) -> Result<Option<bool>, Error> {
    // as tmux shows them: a control character shown as `\t` or `\033`, a `\` as `\\` (measured on 3.8a); name_ok refuses any `\`, so
    // such a name is no undo, never one read back wrong (audit)
    crate::new::name_ok(&was.old)?;
    crate::new::name_ok(&was.left)?;
    let auto = match was.auto {
        Some(true) => "on",
        Some(false) => "off",
        None => "-",
    };
    let p = pane.to_string();
    let args = [
        "unrename",
        server,
        &p,
        &was.window,
        &was.left,
        &was.old,
        auto,
    ];
    match change(config, host, &args, deadline)?.as_str() {
        "OK changed" => Ok(None),
        "OK unrenamed 1" => Ok(Some(true)),
        "OK unrenamed 0" => Ok(Some(false)),
        _ => Err(Error::new(
            Code::AgentError,
            "its agent said something else",
        )),
    }
}

/// What `unseen` can send as a program's name: it goes into a format there.
pub fn sendable_command(command: &str) -> bool {
    !command.is_empty()
        && command.len() <= 64
        && command
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
}

/// Item 14: done again where seen left the pane (its @claude idle, or unset by an agent of before; COMMAND in front of it). `Ok(false)`: it has changed since.
pub fn unseen(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    command: &str,
    deadline: Duration,
) -> Result<bool, Error> {
    if !sendable_command(command) {
        return Err(Error::new(
            Code::Usage,
            "its program has a name this cannot send",
        ));
    }
    let p = pane.to_string();
    match change(config, host, &["unseen", server, &p, command], deadline)?.as_str() {
        "OK unseen" => Ok(true),
        "OK changed" => Ok(false),
        _ => Err(Error::new(
            Code::AgentError,
            "its agent said something else",
        )),
    }
}

/// The paste over the person's own login: `daneel-agent paste SERVER PANE` with TEXT on its stdin, into the pane's prompt and never sent, only
/// where the pane runs an agent with bracketed paste on and is idle or done there (its check and paste are one tmux call). The text goes by
/// a file in memory, never in argv: it is what the person dictated or wrote.
pub fn paste(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    text: &str,
    deadline: Duration,
) -> Result<daneel_proto::Pasted, Error> {
    daneel_proto::paste_text_ok(text).map_err(|m| Error::new(Code::Usage, m))?;
    let input = memory_file(text.as_bytes())
        .map_err(|e| Error::new(Code::Spawn, format!("cannot pass the text on: {e}")))?;
    let p = pane.to_string();
    // a timeout is no "not pasted": a frozen server there does what it was asked once it goes on (measured on 3.7b, local.rs)
    let said =
        change_with(config, host, &["paste", server, &p], input.into(), deadline).map_err(|e| {
            if e.code == Code::HostTimeout {
                Error::new(
                    Code::HostTimeout,
                    "no answer in time: the text may still be pasted there, look at the pane",
                )
            } else {
                e
            }
        })?;
    daneel_proto::Pasted::from_answer(&said)
        .ok_or_else(|| Error::new(Code::AgentError, "its agent said something else"))
}

/// What `changed` says of a verb the agent there does not know; retitle falls back to rename on it, the same text (audit: a prefix match broke
/// silently when reworded).
const TOO_OLD: &str = "its daneel-agent is too old for this (install it again), or this login is the restricted key of the service";

/// A verb that changes a pane there, over the user's own login: its one line of answer, or what went wrong, as `history` says it.
fn change(
    config: &Config,
    host: &Host,
    args: &[&str],
    deadline: Duration,
) -> Result<String, Error> {
    change_with(config, host, args, Stdio::null(), deadline)
}

/// [`change`] with something on the agent's stdin (paste's text).
fn change_with(
    config: &Config,
    host: &Host,
    args: &[&str],
    input: Stdio,
    deadline: Duration,
) -> Result<String, Error> {
    changed(&change_run(config, host, args, input, deadline)?)
}

/// ssh that could not be started, or whose pipes failed once it ran: the second is a connection lost after the command may have gone, so
/// it is said as such (HostUnreachable in words that are not ssh's own of a connection never made), never as "not reached" (audit of B4's
/// build, NIT 3; the poll already says it so).
fn spawn_or_lost(e: RunError, ssh: &str) -> Error {
    match e {
        RunError::Io(e) => Error::new(
            Code::HostUnreachable,
            format!("lost {ssh} once it ran: {e}"),
        ),
        RunError::Spawn(e) => crate::cannot_run(ssh, Some("ssh.program"), &e),
        _ => Error::new(Code::Spawn, format!("cannot run {ssh}")),
    }
}

/// The call of [`change_with`], its answer whole (group's has a line a pane).
fn change_run(
    config: &Config,
    host: &Host,
    args: &[&str],
    input: Stdio,
    deadline: Duration,
) -> Result<Finished, Error> {
    // this machine: its own agent, built in, on its own tmux, as the poll asks it (local::ask); never over ssh to itself
    if host.local {
        return crate::local::agent_change(config, args, input, deadline);
    }
    if host.streamed {
        let m = "its agent is sent along with every call: to change a pane there it has to be installed there";
        return Err(Error::new(Code::AgentMissing, m).at(format!("hosts.{}", host.name)));
    }
    let call = quote::join(
        [host.agent.as_str()]
            .into_iter()
            .chain(args.iter().copied()),
    );
    let mut c = own_login(config, host, &call);
    let f = match run_with(&mut c, input, deadline, 4096) {
        Ok(f) => f,
        Err(RunError::Timeout) => {
            return Err(Error::new(
                Code::HostTimeout,
                "the host did not answer in time",
            ));
        }
        Err(RunError::TooLarge) => {
            // TooLarge, not AgentError: the agent ran, so what it was asked may be done there (audit of 30cfe47c)
            return Err(Error::new(Code::TooLarge, "its agent said too much"));
        }
        Err(e @ (RunError::Spawn(_) | RunError::Io(_))) => {
            return Err(spawn_or_lost(e, &config.ssh_program));
        }
    };
    Ok(f)
}

/// What `daneel-agent group` answered for one pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grouped {
    /// Its window, now in the group (or out of it).
    Window(u32),
    /// Not there, or not one the snapshot shows (a view's): nothing changed for it.
    Gone,
    /// Asked, but the answer has no line for it: it may or may not have changed.
    Unconfirmed,
    /// Exit 20: that machine's tmux server is another one now; nothing was changed.
    ServerChanged,
    /// `group-if` only: its window is no longer in the group the client named (it left it since the client looked), so it was left as it is.
    Changed,
}

/// At most this many panes a call, as the agent takes (agent/daneel-agent group_verb).
pub const GROUP_MAX: usize = 64;

/// B4 (plans/b4.md): `daneel-agent group SERVER set|clear PANE...` over the person's own login (never the poller's key: the agent's forced
/// list has no `group`), the name on stdin, one line. The name is checked here as the agent checks it, so that a refusal comes before ssh;
/// the full rule (daneel-core valid_group) is the caller's. Each asked pane gets one answer, in the order asked. With `only_from`, the agent's
/// `group-if` (its capability is the caller's to check): only a window still in that group is changed, the others are `Changed`; both names
/// on stdin, the old one first.
pub fn group(
    config: &Config,
    host: &Host,
    server: &str,
    name: Option<&str>,
    panes: &[u32],
    deadline: Duration,
    only_from: Option<&str>,
) -> Result<Vec<(u32, Grouped)>, Error> {
    if panes.is_empty() || panes.len() > GROUP_MAX {
        return Err(Error::new(Code::Usage, "one to 64 panes a call"));
    }
    if !server.bytes().all(|b| b.is_ascii_digit() || b == b'-') || server.is_empty() {
        return Err(Error::new(Code::Usage, "not a server id"));
    }
    let mut lines = String::new();
    for n in only_from.into_iter().chain(name) {
        group_name_ok(n)?;
        lines.push_str(n);
        lines.push('\n');
    }
    let input = if lines.is_empty() {
        Stdio::null()
    } else {
        memory_file(lines.as_bytes())
            .map_err(|e| Error::new(Code::Spawn, format!("cannot pass the name on: {e}")))?
            .into()
    };
    let numbers: Vec<String> = panes.iter().map(u32::to_string).collect();
    let mut args = Vec::with_capacity(3 + panes.len());
    args.push(if only_from.is_some() {
        "group-if"
    } else {
        "group"
    });
    args.push(server);
    args.push(if name.is_some() { "set" } else { "clear" });
    args.extend(numbers.iter().map(String::as_str));
    let f = change_run(config, host, &args, input, deadline)?;
    if f.status.code() == Some(20) {
        return Ok(panes.iter().map(|&p| (p, Grouped::ServerChanged)).collect());
    }
    // exit 0 with an answer not read here: its sets may have run, so every pane is Unconfirmed, never an error that reads as nothing done
    // (audit of B4's build, LOW 1)
    let unread = || panes.iter().map(|&p| (p, Grouped::Unconfirmed)).collect();
    if changed(&f)? != "OK grouped" {
        return Ok(unread());
    }
    Ok(group_answers(&f.stdout, panes, only_from.is_some()).unwrap_or_else(unread))
}

/// One tab of another machine as a Close question listed it: its window (`@N`), its panes, whether it showed one working or asking
/// (D1), and the sessions that held it there (a view's `_dnl_N` aside).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FarTab {
    pub window: u32,
    pub panes: Vec<u32>,
    pub working: bool,
    pub asking: bool,
    pub sessions: Vec<String>,
}

/// What `daneel-agent close-tab` answered for one tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClosedTab {
    /// Closed; `last`: a session that held it ended with it.
    Closed { last: bool },
    /// `NO @W <id>`: left as it is, and why (`gone`, `at_it`, `moving`, `changed`, `changed panes|sessions|group|working|asking|view`).
    Left(String),
    /// Asked, and the answer has no line for it (cut, or exit 20 after the lines before): it may or may not be closed.
    Unconfirmed,
    /// Exit 20 before its line: that machine's tmux server is another one now; it was not touched.
    ServerChanged,
}

/// At most this many tabs a call, and bytes of stdin, as the agent takes them (close_tab_verb).
pub const CLOSE_TABS_MAX: usize = 64;
pub const CLOSE_TABS_BYTES: usize = 16 * 1024;

/// The stdin of close-tab: the group line, the asker's views, a line a tab. `None` where the agent would refuse it (checked here first, so
/// that a refusal comes before ssh): no tab or over 64, a name that is empty or holds a control character, a group name the agent refuses,
/// over 16 KiB.
pub fn close_tabs_input(group: Option<&str>, views: &[u64], tabs: &[FarTab]) -> Option<String> {
    use std::fmt::Write as _;
    if tabs.is_empty() || tabs.len() > CLOSE_TABS_MAX {
        return None;
    }
    let mut s = String::with_capacity(64 * tabs.len());
    if let Some(g) = group {
        group_name_ok(g).ok()?;
        let _ = writeln!(s, "g\t{g}");
    }
    if !views.is_empty() {
        s.push_str("v\t");
        for (i, v) in views.iter().enumerate() {
            let _ = write!(s, "{}{v}", if i == 0 { "" } else { "," });
        }
        s.push('\n');
    }
    for t in tabs {
        if t.panes.is_empty() || t.sessions.is_empty() {
            return None;
        }
        let _ = write!(s, "t\t@{}\t", t.window);
        for (i, p) in t.panes.iter().enumerate() {
            let _ = write!(s, "{}{p}", if i == 0 { "" } else { "," });
        }
        let shown = match (t.working, t.asking) {
            (false, false) => "-",
            (true, false) => "w",
            (false, true) => "a",
            (true, true) => "wa",
        };
        let _ = write!(s, "\t{shown}");
        for n in &t.sessions {
            if n.is_empty() || n.chars().any(char::is_control) {
                return None;
            }
            s.push('\t');
            s.push_str(n);
        }
        s.push('\n');
    }
    (s.len() <= CLOSE_TABS_BYTES).then_some(s)
}

/// `daneel-agent close-tab SERVER` over the person's own login (never the poller's key: its forced list has no close-tab), the
/// tabs on stdin (`close_tabs_input`). Each asked tab gets one answer, in the order asked; an answer for a tab not asked, or twice, makes
/// the whole answer unread: every tab Unconfirmed, as its kills may have run.
pub fn close_tabs(
    config: &Config,
    host: &Host,
    server: &str,
    group: Option<&str>,
    views: &[u64],
    tabs: &[FarTab],
    deadline: Duration,
) -> Result<Vec<(u32, ClosedTab)>, Error> {
    if server.is_empty() || !server.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Err(Error::new(Code::Usage, "not a server id"));
    }
    let lines = close_tabs_input(group, views, tabs)
        .ok_or_else(|| Error::new(Code::Usage, "those tabs cannot be sent in one call"))?;
    let input: Stdio = memory_file(lines.as_bytes())
        .map_err(|e| Error::new(Code::Spawn, format!("cannot pass the tabs on: {e}")))?
        .into();
    let f = change_run(config, host, &["close-tab", server], input, deadline)?;
    let asked: Vec<u32> = tabs.iter().map(|t| t.window).collect();
    let said = close_tab_answers(&f.stdout, &asked);
    if f.status.code() == Some(20) {
        // the lines before the exit are true; the rest were not touched
        return Ok(match said {
            Some(said) => asked
                .iter()
                .map(|&w| {
                    let got = said.iter().find(|s| s.0 == w).map(|s| s.1.clone());
                    (w, got.unwrap_or(ClosedTab::ServerChanged))
                })
                .collect(),
            None => asked.iter().map(|&w| (w, ClosedTab::Unconfirmed)).collect(),
        });
    }
    let unread = || asked.iter().map(|&w| (w, ClosedTab::Unconfirmed)).collect();
    // the lines read before an error are what the agent did (audit of the far Close, L6): they stand, and only the rest may or may not be
    let partly = |said: &[(u32, ClosedTab)]| {
        asked
            .iter()
            .map(|&w| {
                let got = said.iter().find(|s| s.0 == w).map(|s| s.1.clone());
                (w, got.unwrap_or(ClosedTab::Unconfirmed))
            })
            .collect()
    };
    match (changed(&f), said) {
        (Ok(l), Some(said)) if l == "OK closed_tabs" && said.len() == asked.len() => Ok(said),
        (Ok(_), _) => Ok(unread()),
        (Err(_), Some(said)) if !said.is_empty() => Ok(partly(&said)),
        (Err(e), _) => Err(e),
    }
}

/// The answer lines of close-tab, in the order asked; `None` where a line is for a tab not asked, comes twice or out of order, or is of no
/// known form. Fewer lines than asked (exit 20 came between) is no error.
fn close_tab_answers(out: &[u8], asked: &[u32]) -> Option<Vec<(u32, ClosedTab)>> {
    let mut got: Vec<(u32, ClosedTab)> = Vec::with_capacity(asked.len());
    for l in String::from_utf8_lossy(out).lines() {
        // an answered error part-way ends the lines (delta audit, B): those before it stand
        if l == "OK closed_tabs" || l.starts_with("ERR ") {
            break;
        }
        let (ok, rest) = match l.strip_prefix("OK @") {
            Some(r) => (true, r),
            None => (false, l.strip_prefix("NO @")?),
        };
        let (w, what) = rest.split_once(' ')?;
        let w: u32 = w.parse().ok()?;
        if asked.get(got.len()) != Some(&w) {
            return None;
        }
        let one = match (ok, what) {
            (true, "closed") => ClosedTab::Closed { last: false },
            (true, "closed_last") => ClosedTab::Closed { last: true },
            (false, why)
                if why.len() <= 32
                    && why.split(' ').count() <= 2
                    && why.split(' ').all(|w| daneel_proto::is_token(w, 16)) =>
            {
                ClosedTab::Left(why.to_owned())
            }
            _ => return None,
        };
        got.push((w, one));
    }
    Some(got)
}

#[cfg(test)]
mod close_tab_tests {
    /// An answered error part-way (`ERR tmux_timeout` after some tabs): the lines before it are read, the rest are not there (delta audit
    /// of the far Close, B). Negative: without the stop at `ERR `, the whole answer is unread (None).
    #[test]
    fn the_lines_before_an_answered_error_are_read() {
        let got =
            super::close_tab_answers(b"OK @3 closed\nNO @4 at_it\nERR tmux_timeout\n", &[3, 4, 5]);
        assert_eq!(
            got,
            Some(vec![
                (3, super::ClosedTab::Closed { last: false }),
                (4, super::ClosedTab::Left("at_it".into()))
            ])
        );
        // out of order, or a tab not asked: unread
        assert_eq!(super::close_tab_answers(b"OK @4 closed\n", &[3, 4]), None);
    }
}

/// What `daneel-agent end-agent` answered (Move, plans/move.md): Claude there ended by its one TERM, or not within the deadline (the agent
/// gave its mark back and sent nothing more), or refused before any signal, with the agent's id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoveEnded {
    Ended,
    NotEnded,
    Refused(String),
    ServerChanged,
}

/// Move: `daneel-agent end-agent SERVER PANE SESSION NONCE DEADLINE` over the person's own login (the forced key's list has no end-agent).
/// `session` must be a lowercase UUID and `nonce` 8 to 32 of [0-9a-z]; the call waits up to `wait` seconds (1 to 60) there, plus a margin.
/// `works`: what [`move_works`] gave for the question; the agent refuses the end (`works_changed`) where another one runs by then. `None`: it
/// was not known (an older agent, which takes no such word), and nothing is compared.
#[expect(
    clippy::too_many_arguments,
    reason = "the verb's own words, each checked here"
)]
pub fn end_agent(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    session: &str,
    nonce: &str,
    wait: u32,
    works: Option<&[u32]>,
) -> Result<MoveEnded, Error> {
    if !(1..=60).contains(&wait) || !move_words_ok(server, session, nonce) {
        return Err(Error::new(Code::Usage, "not a move's words"));
    }
    let (p, w) = (pane.to_string(), wait.to_string());
    let deadline = Duration::from_secs(u64::from(wait) + 20);
    let works = works.map(|l| match l {
        [] => "-".to_owned(),
        l => l.iter().map(u32::to_string).collect::<Vec<_>>().join(","),
    });
    let mut args = vec!["end-agent", server, &p, session, nonce, &w];
    args.extend(works.as_deref());
    let f = change_run(config, host, &args, Stdio::null(), deadline)?;
    if f.status.code() == Some(20) {
        return Ok(MoveEnded::ServerChanged);
    }
    match changed(&f)?.as_str() {
        "OK ended" => Ok(MoveEnded::Ended),
        "OK not_ended" => Ok(MoveEnded::NotEnded),
        l => match l
            .strip_prefix("NO ")
            .filter(|c| daneel_proto::is_token(c, 32))
        {
            Some(id) => Ok(MoveEnded::Refused(id.to_owned())),
            None => Err(Error::new(
                Code::AgentError,
                "its agent said something else",
            )),
        },
    }
}

/// restart-pane's rule for its words, the agent's own: 1 to 16, the first an absolute path (never an option of respawn-pane's), none empty,
/// none that ends with `;` or holds a line break, a single quote or a `#`, 4096 bytes at most each. Checked before anything is ended.
pub fn restart_words_ok(words: &[&str]) -> bool {
    let bad = |w: &&str| {
        w.is_empty() || w.ends_with(';') || w.contains(['\n', '\r', '\'', '#']) || w.len() > 4096
    };
    // past tmux's limit the respawn would be refused only after the TERM: on 3.8a a respawn-pane with one word of 16000 bytes is taken, one of
    // 17000 says `command too long` (measured 2026-12-29); 8192 for all the words, each with its quotes and space
    !words.is_empty()
        && words.len() <= 16
        && words[0].starts_with('/')
        && !words.iter().any(bad)
        && words.iter().map(|w| w.len() + 3).sum::<usize>() <= 8192
}

/// Restart in place: `daneel-agent restart-pane SERVER PANE SESSION NONCE [keep] WORD...`, the pane end-agent left dead respawned with `words`
/// as its argv. `Ok(None)`: respawned; `Ok(Some(id))`: the agent's `NO id` (not_ours, not_that_session, running, changed, refused: left). The
/// words' rule is `restart_words_ok` (with their total), checked here first. `keep`: it will be asked again, so a `running` keeps the mark.
#[allow(clippy::too_many_arguments, reason = "the verb's words, each its own")]
pub fn restart_pane(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    session: &str,
    nonce: &str,
    keep: bool,
    words: &[&str],
) -> Result<Option<String>, Error> {
    if !move_words_ok(server, session, nonce) || !restart_words_ok(words) {
        return Err(Error::new(Code::Usage, "not a restart's words"));
    }
    let p = pane.to_string();
    let mut args = vec!["restart-pane", server, &p, session, nonce];
    if keep {
        args.push("keep");
    }
    args.extend_from_slice(words);
    match change(config, host, &args, Duration::from_secs(10))?.as_str() {
        "OK respawned" => Ok(None),
        l => match l
            .strip_prefix("NO ")
            .filter(|c| daneel_proto::is_token(c, 32))
        {
            Some(id) => Ok(Some(id.to_owned())),
            None => Err(Error::new(
                Code::AgentError,
                "its agent said something else",
            )),
        },
    }
}

/// Move: `daneel-agent move-works SERVER PANE SESSION`: the commands of that Claude that still run there, by pid, over the person's own
/// login; it changes nothing. `None`: the agent cannot tell how many (a child of no known kind, or it works or asks now).
pub fn move_works(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    session: &str,
    deadline: Duration,
) -> Result<Option<Vec<u32>>, Error> {
    if !move_words_ok(server, session, "00000000") {
        return Err(Error::new(Code::Usage, "not a move's words"));
    }
    let p = pane.to_string();
    let said = change(config, host, &["move-works", server, &p, session], deadline)?;
    Ok(works_said(&said))
}

/// Read strictly: anything but the agent's own line is not a number.
fn works_said(said: &str) -> Option<Vec<u32>> {
    let list = said.strip_prefix("OK works ")?;
    if list == "-" {
        return Some(Vec::new());
    }
    let pids: Vec<u32> = list
        .split(',')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    (pids.len() <= WORKS_MOST).then_some(pids)
}

/// More than these are not counted: the list goes back to the agent as one word.
pub const WORKS_MOST: usize = 64;

/// Move: `daneel-agent close-moved SERVER PANE SESSION NONCE`: `Ok(true)` the tab the move left is closed, `Ok(false)` it was left as it is.
pub fn close_moved(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    session: &str,
    nonce: &str,
    deadline: Duration,
) -> Result<bool, Error> {
    if !move_words_ok(server, session, nonce) {
        return Err(Error::new(Code::Usage, "not a move's words"));
    }
    let p = pane.to_string();
    match change(
        config,
        host,
        &["close-moved", server, &p, session, nonce],
        deadline,
    )?
    .as_str()
    {
        "OK closed" => Ok(true),
        "OK left" => Ok(false),
        _ => Err(Error::new(
            Code::AgentError,
            "its agent said something else",
        )),
    }
}

/// Move: `daneel-agent unmark-moved SERVER PANE NONCE`, after a failure past the end with nothing opened here: the pane on the other machine
/// gets its remain-on-exit back and loses the move's mark (re-audit R5). `Ok(true)` given back, `Ok(false)` the mark was not this move's.
pub fn unmark_moved(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    nonce: &str,
    hold: bool,
    deadline: Duration,
) -> Result<Unmarked, Error> {
    if !move_words_ok(server, "00000000-0000-0000-0000-000000000000", nonce) {
        return Err(Error::new(Code::Usage, "not a move's words"));
    }
    let p = pane.to_string();
    let mut args = vec!["unmark-moved", server, &p, nonce];
    if hold {
        args.push("hold");
    }
    match change(config, host, &args, deadline)?.as_str() {
        "OK given_back" => Ok(Unmarked::GivenBack),
        "OK held" => Ok(Unmarked::Held),
        "OK left" => Ok(Unmarked::Left),
        _ => Err(Error::new(
            Code::AgentError,
            "its agent said something else",
        )),
    }
}

/// What `unmark-moved` did: the pane's own remain-on-exit given back and the mark gone; with `hold` (an end whose answer was lost), the mark
/// gone and remain-on-exit kept on, the pane's own beside it (`@daneel_hold_exit`), so that a Claude still running there keeps its pane at
/// its exit; or nothing, the mark being no longer that move's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unmarked {
    GivenBack,
    Held,
    Left,
}

/// The words a move sends, checked as the agent checks them, before ssh.
fn move_words_ok(server: &str, session: &str, nonce: &str) -> bool {
    let uuid = session.len() == 36
        && session.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        });
    !server.is_empty()
        && server.bytes().all(|b| b.is_ascii_digit() || b == b'-')
        && uuid
        && (8..=32).contains(&nonce.len())
        && nonce
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

/// What tmux on the other machine would mishandle, as the agent's group_ok: a control character, `#` (a format where the bar draws it), `%`
/// (strftime), more than 96 bytes, none, a blank at either end.
pub fn group_name_ok(n: &str) -> Result<(), Error> {
    let bad = n.is_empty()
        || n.len() > 96
        || n.starts_with(' ')
        || n.ends_with(' ')
        || n.bytes()
            .any(|b| b < 0x20 || b == 0x7f || b == b'#' || b == b'%');
    if bad {
        return Err(Error::new(
            Code::Usage,
            "that group name cannot be sent to another machine",
        ));
    }
    Ok(())
}

/// The agent's lines `OK %N @W` and `GONE %N` (and `group-if`'s `CHANGED %N`, only where it was asked: `checked`), then `OK grouped`, read
/// strictly: a pane not asked, a line of another shape, or a pane twice is none (its whole answer is not taken); an asked pane without a line
/// is Unconfirmed.
fn group_answers(out: &[u8], panes: &[u32], checked: bool) -> Option<Vec<(u32, Grouped)>> {
    let text = std::str::from_utf8(out).ok()?;
    let mut said: Vec<(u32, Grouped)> = Vec::with_capacity(panes.len());
    for line in text.lines() {
        if line == "OK grouped" {
            continue;
        }
        let (pane, g) = if let Some(r) = line.strip_prefix("OK %") {
            let (p, w) = r.split_once(" @")?;
            (number(p)?, Grouped::Window(number(w)?))
        } else if let Some(r) = line.strip_prefix("CHANGED %").filter(|_| checked) {
            (number(r)?, Grouped::Changed)
        } else {
            (number(line.strip_prefix("GONE %")?)?, Grouped::Gone)
        };
        if !panes.contains(&pane) || said.iter().any(|(q, _)| *q == pane) {
            return None;
        }
        said.push((pane, g));
    }
    Some(
        panes
            .iter()
            .map(|p| {
                let g = said
                    .iter()
                    .find(|(q, _)| q == p)
                    .map_or(Grouped::Unconfirmed, |(_, g)| *g);
                (*p, g)
            })
            .collect(),
    )
}

/// A pane's or window's number as the agent prints it: digits only, no sign, no leading zero but `0`.
fn number(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) || (s.len() > 1 && s.starts_with('0'))
    {
        return None;
    }
    s.parse().ok()
}

/// What a verb that changes a pane answered (`change`), apart from running it.
pub(crate) fn changed(f: &Finished) -> Result<String, Error> {
    let error = |code, m: &str| Err(Error::new(code, m));
    let said = String::from_utf8_lossy(&f.stdout);
    let said = said.lines().last().unwrap_or_default();
    let code = said
        .strip_prefix("ERR ")
        .filter(|c| daneel_proto::is_token(c, 64));
    match (f.status.code(), code) {
        (Some(0), _) => Ok(said.to_owned()),
        (Some(255), _) => Err(failure(&String::from_utf8_lossy(&f.stderr))),
        (Some(20), _) => error(
            Code::AgentError,
            "its tmux server has started again since: the pane is another one now",
        ),
        (Some(21), _) => error(Code::PaneGone, "that pane is gone"),
        (Some(22), _) => error(Code::TmuxDown, "no tmux server answers there"),
        // The same answer for an agent that does not know the verb and for a login that is the poller's restricted key.
        (Some(2), Some("unknown_verb")) | (Some(2), None) => error(Code::AgentMissing, TOO_OLD),
        (Some(126 | 127), _) => error(
            Code::AgentMissing,
            "daneel-agent is not installed on the host",
        ),
        (_, Some("tmux_timeout")) => error(Code::HostTimeout, "its tmux took too long"),
        (_, Some(c)) => Err(Error::new(Code::AgentError, format!("its agent says {c}"))),
        (status, None) => Err(Error::new(
            Code::AgentError,
            match status {
                Some(n) => format!("its agent ended with status {n}"),
                None => "its agent was stopped by a signal".to_owned(),
            },
        )),
    }
}

/// The role's directory for control sockets.
fn control_dir(runtime: &Path, role: Role) -> Result<PathBuf, Error> {
    use std::os::unix::ffi::OsStrExt;
    let dir = private_dir(
        runtime,
        match role {
            Role::Ctl => "c",
            Role::Check => "k",
        },
    )?;
    // sun_path ends with its NUL; after the directory come `/`, at most 32 + 1 + 16 of `socket`, and 17 that ssh adds while it creates it.
    if dir.as_os_str().as_bytes().len() > daneel_sys::SUN_PATH - 1 - 1 - 49 - 17 {
        return Err(Error::new(
            Code::Spawn,
            format!("{} is too long for a control socket", dir.display()),
        ));
    }
    Ok(dir)
}

/// Creates `daneel/<name>` in the runtime directory, for the user alone.
pub fn private_dir(runtime: &Path, name: &str) -> Result<PathBuf, Error> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    let fail = |m: String| Error::new(Code::Spawn, m);
    let top = runtime.join("daneel");
    let dir = top.join(name);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|e| fail(format!("cannot create {}: {e}", dir.display())))?;
    // Whoever can write here can hand ssh or `ls` a connection of their own.
    let owner = daneel_sys::uid();
    for d in [&top, &dir] {
        let m = std::fs::symlink_metadata(d)
            .map_err(|e| fail(format!("cannot read {}: {e}", d.display())))?;
        if !m.is_dir() || m.uid() != owner || m.permissions().mode() & 0o077 != 0 {
            return Err(fail(format!(
                "{} must be a directory only its owner can use",
                d.display()
            )));
        }
    }
    Ok(dir)
}

/// `host`: its name, for what a person has to do.
pub(crate) fn answer(f: &Finished, nonce: &str, host: &str) -> Result<Reply, Error> {
    match parse(&f.stdout, nonce) {
        Ok(r) if f.status.success() => Ok(r),
        Err(WireError::Agent(code)) => Err(Error::new(
            Code::AgentError,
            format!("the agent reported: {code}"),
        )),
        // What a shell says when there is no such program.
        Err(WireError::NotAgent) if matches!(f.status.code(), Some(126 | 127)) => Err(Error::new(
            Code::AgentMissing,
            format!("daneel-agent is not installed on the host at hosts.{host}"),
        )
        .says(&daneel_i18n::errors::INSTALL_AGENT_OR_STREAM, &[host])),
        // Board 44's setup gap, ⚠: only this one of the wire's faults says what to do; an answer cut short may mend itself.
        // board 44: doctor names the side to update, and to what
        Err(e @ WireError::Protocol(p)) => {
            let e = Error::new(Code::AgentProtocol, e.to_string());
            Err(if p < daneel_proto::PROTO {
                e.says(
                    &daneel_i18n::errors::UPDATE_AGENT_ON,
                    &[host, daneel_proto::VERSION],
                )
            } else {
                e.says(
                    &daneel_i18n::errors::UPDATE_DANEEL_HERE,
                    &[host, &p.to_string()],
                )
            })
        }
        Err(e) => Err(Error::new(Code::AgentProtocol, e.to_string())),
        Ok(_) => Err(Error::new(
            Code::AgentError,
            format!("the agent ended with {}", f.status),
        )),
    }
}

/// What answered was no agent: a shell that found no such program (126, 127), or no DANEEL line in what came back.
fn no_agent(f: &Finished) -> bool {
    if matches!(f.status.code(), Some(126 | 127)) {
        return true;
    }
    // An agent that fails says `ERR <code>` as its first line and nothing more (agent `fail`; daneel-proto `parse` reads it the same way)
    let first = f.stdout.split(|b| *b == b'\n').next().unwrap_or_default();
    if let Some(code) = first.strip_prefix(b"ERR ") {
        return !std::str::from_utf8(code).is_ok_and(|c| daneel_proto::is_token(c, 64));
    }
    !f.stdout.windows(7).any(|w| w == b"DANEEL ")
}

/// Whether a connection made at `t` is past `age` at `now`; one whose time cannot be read is not, one made after now (the clock was set back) is:
/// renewing costs a handshake, keeping it could keep the old agent for as long as the clock went back.
fn older_than(t: Option<SystemTime>, now: SystemTime, age: Duration) -> bool {
    t.is_some_and(|t| now.duration_since(t).map_or(true, |d| d > age))
}

/// A fault with something to do says where in the configuration, for `--json` (`error.path`); the text says it once (`Error`'s Display
/// leaves out a path that the message names itself, as the agent_missing one does).
pub(crate) fn placed(e: Error, host: &str) -> Error {
    if e.to_do().is_some() {
        e.at(format!("hosts.{host}"))
    } else {
        e
    }
}

pub(crate) fn failure(stderr: &str) -> Error {
    let has = |s: &str| stderr.contains(s);
    if has("REMOTE HOST IDENTIFICATION HAS CHANGED") {
        return Error::new(
            Code::HostKeyChanged,
            "the host's SSH key is not the one in known_hosts",
        )
        .says(&daneel_i18n::errors::KEY_CHANGED, &[]);
    }
    if has("REVOKED HOST KEY") || has("marked as revoked") || has("revoked by file") {
        return Error::new(
            Code::HostKeyChanged,
            "the host's SSH key is revoked in known_hosts",
        )
        .says(&daneel_i18n::errors::KEY_REVOKED, &[]);
    }
    if has("Host key verification failed") {
        return Error::new(
            Code::HostKeyUnknown,
            "the host's SSH key is not in known_hosts",
        )
        .says(&daneel_i18n::errors::KEY_UNKNOWN, &[]);
    }
    // With the parenthesis it lists the ways to log in; without, it is about a file.
    if has("Permission denied (") || has("Too many authentication failures") {
        return Error::new(Code::HostAuth, "the host refused the SSH login")
            .says(&daneel_i18n::errors::AUTHORISE_KEY, &[]);
    }
    let last = stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("ssh failed");
    Error::new(Code::HostUnreachable, clean(last.trim()))
}

/// Board 44's "What to do…" for a host key: the key ssh was offered, as the host sent it (not checked).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offered {
    /// Its type as ssh names it, and its SHA256 fingerprint (`SHA256:` and 43 characters).
    Key { kind: &'static str, sha256: String },
    /// Through a jump host: what ssh prints may be the jump host's key (measured on OpenSSH 10.5p1: with the jump's key unknown, the only
    /// "Server host key" line is the jump's), so none is shown.
    Behind,
    /// ssh did not say, or said it in a way that is not taken.
    NotSaid,
}

/// Host key types whose fingerprint is shown; `ssh-keygen -lf /etc/ssh/ssh_host_<file>_key.pub` on the host itself shows the same.
const KINDS: [(&str, &str); 5] = [
    ("ssh-ed25519", "ed25519"),
    ("ecdsa-sha2-nistp256", "ecdsa"),
    ("ecdsa-sha2-nistp384", "ecdsa"),
    ("ecdsa-sha2-nistp521", "ecdsa"),
    ("ssh-rsa", "rsa"),
];

/// The name of the host key file for a type, from a fixed table: never from what the host said.
pub fn key_file(kind: &str) -> Option<&'static str> {
    KINDS.iter().find(|k| k.0 == kind).map(|k| k.1)
}

/// From `ssh -v`'s stderr: exactly one `debug1: Server host key: <type> SHA256:<43>` line (debug lines end in `\r`, measured), of a type of
/// KINDS; two (a jump host's and the target's) or a malformed one: nothing.
pub fn offered_in(stderr: &str) -> Offered {
    let mut found = None;
    for line in stderr.lines().map(|l| l.trim_end_matches('\r')) {
        if line.contains("Executing proxy command") && line.contains("ssh ")
            || line.contains("Setting implicit ProxyCommand")
        {
            return Offered::Behind;
        }
        let Some(rest) = line.strip_prefix("debug1: Server host key: ") else {
            continue;
        };
        if found.is_some() {
            return Offered::NotSaid;
        }
        let mut w = rest.split(' ');
        let (Some(kind), Some(fp), None) = (w.next(), w.next(), w.next()) else {
            return Offered::NotSaid;
        };
        let Some(&(kind, _)) = KINDS.iter().find(|k| k.0 == kind) else {
            return Offered::NotSaid;
        };
        let good = fp.strip_prefix("SHA256:").is_some_and(|h| {
            h.len() == 43
                && h.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
        });
        if !good {
            return Offered::NotSaid;
        }
        found = Some(Offered::Key {
            kind,
            sha256: fp.to_owned(),
        });
    }
    found.unwrap_or(Offered::NotSaid)
}

/// Whether `ssh -G` says the host is reached through another ssh: ProxyJump, or a ProxyCommand whose program is ssh.
pub fn jumps(dash_g: &str) -> bool {
    dash_g.lines().any(|l| {
        let l = l.trim_end_matches('\r');
        l.starts_with("proxyjump ")
            || l.strip_prefix("proxycommand ").is_some_and(|c| {
                let program = c.split_whitespace().next().unwrap_or_default();
                program.rsplit('/').next() == Some("ssh")
            })
    })
}

/// The `identityfile` and `certificatefile` lines of `ssh -G` but for `own`, `none` and files that are not there; `None` when `own` is not among them,
/// so that a changed output is no green answer. ssh prints a path to the end of the line, blanks and all, with its tokens as they are written
/// (10.5p1); one with a token of ssh's own is told, as only ssh knows the file.
fn others_in(
    dash_g: &str,
    own: &str,
    home: &str,
    real: impl Fn(&str) -> Option<PathBuf>,
) -> Option<Vec<String>> {
    let own_file = real(own);
    let mut found = false;
    let mut others = Vec::new();
    for l in dash_g.lines() {
        let Some((word, k)) = l.trim_end_matches('\r').split_once(' ') else {
            continue;
        };
        let key = word == "identityfile";
        if !(key || word == "certificatefile") || k.eq_ignore_ascii_case("none") {
            continue;
        }
        if key && k == own {
            found = true;
            continue;
        }
        // Its own or not there: only for a path that is sure. A relative one goes by the folder that ssh is started in, which is not the service's; without
        // a HOME here, only ssh knows the home (it asks the account).
        let at_home = ["~/", "%d/", "${HOME}/"];
        let rest = at_home.iter().find_map(|h| k.strip_prefix(h));
        let path = rest.map_or_else(|| k.to_owned(), |r| format!("{home}/{r}"));
        if path.starts_with('/')
            && !path.contains(['%', '$'])
            && !(rest.is_some() && home.is_empty())
        {
            match real(&path) {
                None => continue,
                file if key && file == own_file => continue,
                Some(_) => {}
            }
        }
        others.push(k.to_owned());
    }
    found.then_some(others)
}

/// One connection that cannot log in (no known host key, no way to authenticate, no shared connection), only to hear which host key the
/// host offers; asked for by a person, never by the poller. ssh's own options as the user's configuration gives them, but ours first
/// (`-o` is first-wins, also over a `Match all` block of the user's (measured with ssh -G); `-v` wins over a LogLevel in either order;
/// both on 10.5p1).
pub fn offered_key(config: &Config, host: &Host) -> Offered {
    let base = || {
        let mut c = Command::new(&config.ssh_program);
        c.env("SSH_ASKPASS_REQUIRE", "never");
        if let Some(f) = &config.ssh_config {
            c.arg("-F").arg(f);
        }
        c
    };
    let mut g = base();
    g.arg("-G").arg("--").arg(&host.ssh);
    match run(&mut g, config.poll_timeout, 1 << 20) {
        Ok(f) if f.status.success() => {
            if jumps(&String::from_utf8_lossy(&f.stdout)) {
                return Offered::Behind;
            }
        }
        _ => return Offered::NotSaid,
    }
    let mut c = base();
    c.args(["-v", "-T", "-a", "-x"]);
    for o in [
        "BatchMode=yes",
        "StrictHostKeyChecking=yes",
        "UserKnownHostsFile=/dev/null",
        "GlobalKnownHostsFile=/dev/null",
        "KnownHostsCommand=none",
        "PreferredAuthentications=none",
        "PubkeyAuthentication=no",
        "IdentitiesOnly=yes",
        "IdentityAgent=none",
        "FingerprintHash=sha256",
        "ControlMaster=no",
        "ClearAllForwardings=yes",
        "RemoteCommand=none",
        "PermitLocalCommand=no",
        "UpdateHostKeys=no",
    ] {
        c.arg("-o").arg(o);
    }
    c.arg("-o").arg(format!(
        "ConnectTimeout={}",
        config.poll_timeout.as_secs().max(1)
    ));
    c.args(["-S", "none", "--"]).arg(&host.ssh).arg("true");
    match run(&mut c, config.poll_timeout, 1 << 16) {
        Ok(f) => offered_in(&String::from_utf8_lossy(&f.stderr)),
        Err(_) => Offered::NotSaid,
    }
}

#[cfg(test)]
mod offered_tests {
    use super::*;

    /// Item 14: retitle's one line, read whole; anything else is no answer (and no undo).
    #[test]
    fn a_retitle_answer_is_read_whole() {
        let r = |auto, window: &str, left: &str, old: &str| Retitled {
            auto,
            window: window.to_owned(),
            left: left.to_owned(),
            old: old.to_owned(),
        };
        assert_eq!(
            retitled("OK retitled off\t@3\tnew\told"),
            Some(r(Some(false), "@3", "new", "old"))
        );
        assert_eq!(
            retitled("OK retitled on\t@3\t#{pid} x\t"),
            Some(r(Some(true), "@3", "#{pid} x", ""))
        );
        assert_eq!(
            retitled("OK retitled -\t@12\tmine\ta\\\\b"),
            Some(r(None, "@12", "mine", "a\\\\b"))
        );
        for bad in [
            "OK renamed",
            "OK retitled maybe\t@3\ta\tb",
            "OK retitled -\t3\ta\tb",
            "OK retitled -\t@\ta\tb",
            "OK retitled -\t@x\ta\tb",
            "",
        ] {
            assert_eq!(retitled(bad), None, "{bad}");
        }
    }

    /// Item 14: a program's name goes into a format there; anything but letters, digits and `._+-` is refused before ssh (a fake ssh that
    /// leaves a file is never run).
    #[test]
    fn unseen_sends_only_a_programs_name() {
        let lab = daneel_lab::LabRoot::new("unseen-name");
        std::fs::create_dir_all(lab.path()).expect("mkdir");
        let (prog, conf, ran) = (
            lab.path().join("ssh"),
            lab.path().join("c.toml"),
            lab.path().join("ran"),
        );
        daneel_lab::write_program(
            &prog,
            &format!("#!/bin/sh\n: >{}\necho 'OK unseen'\n", ran.display()),
        );
        std::fs::write(&conf, format!("[ssh]\nprogram = \"{}\"\n", prog.display())).expect("write");
        let config = daneel_core::config::load_file(&conf).expect("config");
        let host = Host {
            name: "host-b".into(),
            ssh: "host-b".into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local: false,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        for bad in ["", "a,b", "x}", "#{pid}", "a b", &"a".repeat(65)] {
            let e = unseen(&config, &host, "1-1", 1, bad, Duration::from_secs(5)).expect_err(bad);
            assert_eq!((e.code, ran.exists()), (Code::Usage, false), "{bad}");
        }
        // the negative check: a good name reaches the fake ssh
        assert_eq!(
            unseen(&config, &host, "1-1", 1, "claude", Duration::from_secs(5)).ok(),
            Some(true)
        );
        assert!(ran.exists());
    }

    /// A paste's text goes on ssh's stdin and never in its argv (StdinNull=no, so ssh passes it on); a text that is refused never runs
    /// ssh; each answer of the agent comes back as its word. A fake ssh writes its argv and its stdin down and answers what `said` holds.
    #[test]
    fn a_paste_sends_its_text_on_stdin_only() {
        let lab = daneel_lab::LabRoot::new("paste-stdin");
        std::fs::create_dir_all(lab.path()).expect("mkdir");
        let (prog, conf, argv, input, said) = (
            lab.path().join("ssh"),
            lab.path().join("c.toml"),
            lab.path().join("argv"),
            lab.path().join("stdin"),
            lab.path().join("said"),
        );
        daneel_lab::write_program(
            &prog,
            &format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" >{}\ncat >{}\ncat {}\n",
                argv.display(),
                input.display(),
                said.display()
            ),
        );
        std::fs::write(&conf, format!("[ssh]\nprogram = \"{}\"\n", prog.display())).expect("write");
        let config = daneel_core::config::load_file(&conf).expect("config");
        let host = Host {
            name: "host-b".into(),
            ssh: "host-b".into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local: false,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let t = Duration::from_secs(5);
        for bad in ["", "a\u{1b}b", "a\rb", "a\u{202e}b"] {
            let e = paste(&config, &host, "1-1", 3, bad, t).expect_err(bad);
            assert_eq!((e.code, argv.exists()), (Code::Usage, false), "{bad:?}");
        }
        let text = "dictated words\nsecret-ish 42";
        for (answer, want) in [
            ("OK pasted", daneel_proto::Pasted::Pasted),
            ("OK refused busy", daneel_proto::Pasted::Busy),
            ("OK refused not_agent", daneel_proto::Pasted::NotAgent),
            ("OK refused held", daneel_proto::Pasted::Held),
            (
                "OK refused no_bracketed_paste",
                daneel_proto::Pasted::NoBracketedPaste,
            ),
        ] {
            std::fs::write(&said, format!("{answer}\n")).expect("said");
            assert_eq!(
                paste(&config, &host, "1-1", 3, text, t),
                Ok(want),
                "{answer}"
            );
            assert_eq!(std::fs::read_to_string(&input).expect("stdin"), text);
            let a = std::fs::read_to_string(&argv).expect("argv");
            assert!(
                a.contains("StdinNull=no") && a.ends_with("host-b\ndaneel-agent paste 1-1 3\n"),
                "{a}"
            );
            assert!(!a.contains("dictated"), "the text is in argv: {a}");
        }
        // another answer is none
        std::fs::write(&said, "OK refused later\n").expect("said");
        assert_eq!(
            paste(&config, &host, "1-1", 3, text, t).map_err(|e| e.code),
            Err(Code::AgentError)
        );
    }

    /// Panel item 5: what seen and rename answered, as the panel says it (audit: nothing held the mapping).
    #[test]
    fn what_a_change_answered() {
        use std::os::unix::process::ExitStatusExt;
        let ask = |code: i32, out: &str, err: &str| {
            changed(&Finished {
                status: std::process::ExitStatus::from_raw(code << 8),
                stdout: out.as_bytes().to_vec(),
                stderr: err.as_bytes().to_vec(),
            })
        };
        assert_eq!(
            ask(0, "a hook said this\nOK seen\n", "").ok().as_deref(),
            Some("OK seen")
        );
        for (code, out, err, is, says) in [
            (20, "", "", Code::AgentError, "started again since"),
            (21, "", "", Code::PaneGone, "that pane is gone"),
            (22, "", "", Code::TmuxDown, "no tmux server answers there"),
            (2, "ERR unknown_verb\n", "", Code::AgentMissing, "too old"),
            (2, "", "", Code::AgentMissing, "restricted key"),
            (127, "", "", Code::AgentMissing, "not installed"),
            (
                1,
                "ERR tmux_timeout\n",
                "",
                Code::HostTimeout,
                "took too long",
            ),
            (
                1,
                "ERR tmux_error\n",
                "",
                Code::AgentError,
                "says tmux_error",
            ),
            (2, "ERR bad_name\n", "", Code::AgentError, "says bad_name"),
            (
                255,
                "",
                "Permission denied (publickey).\n",
                Code::HostAuth,
                "",
            ),
        ] {
            let e = ask(code, out, err).expect_err("refused");
            assert_eq!(e.code, is, "{code} {out:?}: {}", e.message);
            assert!(e.message.contains(says), "{code} {out:?}: {}", e.message);
        }
    }

    /// View only: `look`, never `view`, so an agent of before refuses it; its 24 is `i` (only for `look`: a view's 24 is no such thing), and
    /// its refusal says View only is what it cannot do.
    #[test]
    fn view_only_asks_for_look_and_hears_its_endings() {
        let lab = daneel_lab::LabRoot::new("lookends");
        std::fs::create_dir_all(lab.path()).expect("mkdir");
        let (prog, conf, said, code) = (
            lab.path().join("ssh"),
            lab.path().join("c.toml"),
            lab.path().join("said"),
            lab.path().join("code"),
        );
        daneel_lab::write_program(
            &prog,
            &format!(
                "#!/bin/sh\nfor a; do last=$a; done\nprintf '%s' \"$last\" >{}\nexit $(cat {})\n",
                said.display(),
                code.display()
            ),
        );
        std::fs::write(&conf, format!("[ssh]\nprogram = \"{}\"\n", prog.display())).expect("write");
        let config = daneel_core::config::load_file(&conf).expect("config");
        let host = Host {
            name: "host-b".into(),
            ssh: "host-b".into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local: false,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let ended_stop = |c: &str, how: How, stop: &str| {
            std::fs::write(&code, c).expect("write");
            let e = view(&config, &host, "1-2", "3", "4", how, stop, None);
            let text =
                std::fs::read_to_string(&said).unwrap_or_else(|x| panic!("said: {x}; {e:?}"));
            (e, text)
        };
        let ended = |c: &str, how: How| ended_stop(c, how, "");
        let (e, call) = ended("24", How::Look);
        assert!(matches!(e, Ended::Typing), "{e:?}");
        assert_eq!(call, "daneel-agent look 1-2 3 where 4");
        let (e, _) = ended("2", How::Look);
        let Ended::Gone(e) = e else { panic!("{e:?}") };
        assert!(e.message.contains("too old for View only"), "{e:?}");
        let (e, call) = ended("24", How::Type);
        assert!(matches!(e, Ended::Broken(_)), "{e:?}");
        assert_eq!(call, "daneel-agent view 1-2 3 where 4");
        // Peek: its own verb, and its keys' codes; none of them means anything to the other two
        let (e, call) = ended("25", How::Peek);
        assert!(matches!(e, Ended::Well), "{e:?}");
        assert_eq!(call, "daneel-agent peek 1-2 3 where 4");
        assert!(matches!(ended("26", How::Peek).0, Ended::Open));
        assert!(matches!(ended("27", How::Peek).0, Ended::LookAt));
        let (e, _) = ended("2", How::Peek);
        let Ended::Gone(e) = e else { panic!("{e:?}") };
        assert!(e.message.contains("too old for Peek"), "{e:?}");
        for c in ["25", "26", "27"] {
            for how in [How::Type, How::Look] {
                let (e, _) = ended(c, how);
                assert!(matches!(e, Ended::Broken(_)), "{c} {how:?} {e:?}");
            }
        }
        assert!(matches!(ended("24", How::Peek).0, Ended::Broken(_)));
        // Peek's stop key: its fifth word, for Peek only; one the agent would refuse never goes over ssh
        assert_eq!(
            ended_stop("25", How::Peek, "C-b").1,
            "daneel-agent peek 1-2 3 where 4 C-b"
        );
        assert_eq!(
            ended_stop("24", How::Look, "C-b").1,
            "daneel-agent look 1-2 3 where 4"
        );
        for bad in ["C-b;kill-server", "Escape", "C-[", "Any", "-x", "`"] {
            let _ = std::fs::remove_file(&said);
            std::fs::write(&code, "25").expect("write");
            let e = view(&config, &host, "1-2", "3", "4", How::Peek, bad, None);
            let Ended::Gone(e) = e else {
                panic!("{bad}: {e:?}")
            };
            assert!(
                e.message.contains("cannot stop typing in Peek"),
                "{bad}: {e:?}"
            );
            assert!(!said.exists(), "{bad}: ssh ran");
        }
    }

    /// rename refuses such a name before ssh runs at all (the ssh here leaves a file when it does), and sends a good one.
    #[test]
    fn rename_never_sends_a_name_the_shell_there_could_misread() {
        let lab = daneel_lab::LabRoot::new("renamename");
        std::fs::create_dir_all(lab.path()).expect("mkdir");
        let (prog, conf, ran) = (
            lab.path().join("ssh"),
            lab.path().join("c.toml"),
            lab.path().join("ran"),
        );
        daneel_lab::write_program(
            &prog,
            &format!("#!/bin/sh\n: >{}\necho 'OK renamed'\n", ran.display()),
        );
        std::fs::write(&conf, format!("[ssh]\nprogram = \"{}\"\n", prog.display())).expect("write");
        let config = daneel_core::config::load_file(&conf).expect("config");
        let host = Host {
            name: "host-b".into(),
            ssh: "host-b".into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local: false,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let e =
            rename(&config, &host, "1-1", 0, "it's", Duration::from_secs(5)).expect_err("refused");
        assert_eq!((e.code, ran.exists()), (Code::Usage, false), "{e}");
        assert!(rename(&config, &host, "1-1", 0, "#(id) x;", Duration::from_secs(5)).is_ok());
        assert!(
            ran.exists(),
            "the ssh here never ran: the check above proved nothing"
        );
    }

    /// A name that the login shell there could read another way never goes: refused before ssh, as new's NAME.
    #[test]
    fn a_name_is_checked_before_ssh() {
        for bad in ["it's", "a\\b", "a!b", "a\nb", "", &"x".repeat(65)] {
            assert_eq!(
                crate::new::name_ok(bad).map_err(|e| e.code),
                Err(Code::Usage),
                "{bad:?}"
            );
        }
        for good in ["#{pid} x;", "#(id)", "-n", "a;b", &"x".repeat(64)] {
            assert!(crate::new::name_ok(good).is_ok(), "{good:?}");
        }
    }

    /// As OpenSSH 10.5p1 prints them (measured).
    #[test]
    fn the_keys_that_ssh_would_try_besides() {
        // /k is the home; /k/link is a link to its own key, /k/gone is not there
        let real = |p: &str| match p {
            "/k/a b" | "/k/link" | "/k//a b" => Some(PathBuf::from("/k/a b")),
            "/k/gone" => None,
            _ => Some(PathBuf::from(p)),
        };
        let own = "hostname x\nidentityfile /k/a b\n";
        let more = |s: &str| others_in(&format!("{own}{s}"), "/k/a b", "/k", real);
        for nothing in [
            "",
            "identityfile none\nidentityfile NONE\ncertificatefile none\n",
            "identityfile ~/a b\r\nidentityfile %d/a b\nidentityfile ${HOME}/a b\nidentityfile /k//a b\n",
            "identityfile /k/link\nidentityfile ~/link\nidentityfile ~/gone\n",
            "identityfiles /other\nidentitiesonly yes\nidentityagent none\n",
        ] {
            assert_eq!(more(nothing), Some(vec![]), "{nothing}");
        }
        for one in [
            "~/other",
            "/x y",
            "%d/x-%h",
            "~else/key",
            "${SOME}/key",
            "gone",
            "./link",
        ] {
            assert_eq!(
                more(&format!("identityfile {one}\n")),
                Some(vec![one.to_owned()])
            );
        }
        // no HOME: not known, so told
        let bare = others_in(&format!("{own}identityfile ~/gone\n"), "/k/a b", "", real);
        assert_eq!(bare, Some(vec!["~/gone".to_owned()]));
        // a certificate goes before every key, and one for our own key is another login than ours
        assert_eq!(
            more("certificatefile /k/a b\n"),
            Some(vec!["/k/a b".to_owned()])
        );
        // its own is not said: nothing is known
        for unknown in [
            "hostname x\nidentityfile /k/other\n",
            "",
            "certificatefile /k/a b\n",
        ] {
            assert_eq!(others_in(unknown, "/k/a b", "/k", real), None, "{unknown}");
        }
    }

    const FP: &str = "SHA256:/xu59ymcHvOfPo0IGhzo9sX8wH5JtKNtdbKFMQa5s6o";

    /// As OpenSSH 10.5p1 prints it (measured), and what is not taken.
    #[test]
    fn the_offered_key_from_what_ssh_says() {
        let line = format!("debug1: Server host key: ssh-ed25519 {FP}\r\n");
        assert_eq!(
            offered_in(&format!(
                "debug1: x\r\n{line}Host key verification failed.\r\n"
            )),
            Offered::Key {
                kind: "ssh-ed25519",
                sha256: FP.to_owned()
            }
        );
        // two: a jump host's and the target's
        assert_eq!(offered_in(&format!("{line}{line}")), Offered::NotSaid);
        for bad in [
            format!("debug1: Server host key: ssh-dss {FP}"),
            format!("debug1: Server host key: ssh-ed25519 {FP}x"),
            "debug1: Server host key: ssh-ed25519 SHA256:short".to_owned(),
            format!("debug1: Server host key: ssh-ed25519 {FP} and more"),
            "debug1: Server host key: ssh-ed25519 MD5:aa:bb".to_owned(),
            format!(
                "debug1: Server host certificate: ssh-ed25519-cert-v01{at}openssh.com {FP}, serial 0 ID \"x\"",
                at = '@'
            ),
            format!("  debug1: Server host key: ssh-ed25519 {FP}"),
        ] {
            assert_eq!(offered_in(&bad), Offered::NotSaid, "{bad}");
        }
        assert_eq!(
            offered_in(&format!(
                "debug1: Setting implicit ProxyCommand from ProxyJump: ssh -v -W '[%h]:%p' j\r\n{line}"
            )),
            Offered::Behind
        );
        assert_eq!(key_file("ssh-ed25519"), Some("ed25519"));
        assert_eq!(key_file("ecdsa-sha2-nistp384"), Some("ecdsa"));
        assert_eq!(key_file("../../etc/passwd"), None);
    }

    /// `ssh -G`: a jump host, or a proxy command that is another ssh; a proxy that is not (nc, sshd -i) leaves the key the target's.
    #[test]
    fn a_jump_host_is_told_from_ssh_g() {
        assert!(jumps("hostname x\nproxyjump j\n"));
        assert!(jumps("proxycommand ssh -W %h:%p j\n"));
        assert!(jumps("proxycommand /usr/bin/ssh -W %h:%p j\n"));
        assert!(!jumps("proxycommand nc %h %p\n"));
        assert!(!jumps("proxycommand /x/sshd -i -f c\n"));
        assert!(!jumps("hostname x\nport 22\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// group's answer read strictly: each asked pane once, in the order asked; a line for a pane not asked, a pane twice, or another shape
    /// takes nothing; a pane without a line is Unconfirmed.
    #[test]
    fn group_answers_are_read_strictly() {
        let ok = group_answers(b"OK %3 @1\nGONE %9\nOK grouped\n", &[9, 3, 4], false);
        assert_eq!(
            ok,
            Some(vec![
                (9, Grouped::Gone),
                (3, Grouped::Window(1)),
                (4, Grouped::Unconfirmed)
            ])
        );
        for bad in [
            &b"OK %5 @1\nOK grouped\n"[..],
            b"OK %3 @1\nOK %3 @2\nOK grouped\n",
            b"OK %3 @x\nOK grouped\n",
            b"OK %03 @1\nOK grouped\n",
            b"OK %3 @1 extra\nOK grouped\n",
            b"ok %3 @1\nOK grouped\n",
            b"\x1b]52;c;x\x07\nOK grouped\n",
            b"OK %3 @1\n\xff\nOK grouped\n",
        ] {
            for checked in [false, true] {
                assert_eq!(
                    group_answers(bad, &[3], checked),
                    None,
                    "{:?}",
                    String::from_utf8_lossy(bad)
                );
            }
        }
        // group-if's CHANGED, read only where group-if was asked; the negative: from group, the same answer is not taken
        let both = b"CHANGED %3\nOK %4 @2\nOK grouped\n";
        assert_eq!(
            group_answers(both, &[3, 4], true),
            Some(vec![(3, Grouped::Changed), (4, Grouped::Window(2))])
        );
        assert_eq!(group_answers(both, &[3, 4], false), None);
        for bad in [
            &b"CHANGED %03\nOK grouped\n"[..],
            b"CHANGED %3 @1\nOK grouped\n",
            b"CHANGED 3\nOK grouped\n",
        ] {
            assert_eq!(
                group_answers(bad, &[3], true),
                None,
                "{:?}",
                String::from_utf8_lossy(bad)
            );
        }
    }

    /// ssh's pipes failing once it ran is a lost connection, not an ssh that never started (audit of B4's build, NIT 3).
    #[test]
    fn a_failure_once_ssh_ran_is_a_lost_connection() {
        let io = || std::io::Error::other("broken pipe");
        let lost = spawn_or_lost(RunError::Io(io()), "ssh");
        assert_eq!(lost.code, Code::HostUnreachable);
        assert!(!lost.message.contains("cannot run"), "{}", lost.message);
        assert_eq!(
            spawn_or_lost(RunError::Spawn(io()), "ssh").code,
            Code::Spawn
        );
    }

    /// A move's words are checked as the agent checks them, before ssh: each refused shape is one the agent refuses too.
    #[test]
    fn a_moves_words_are_checked_as_the_agent_checks_them() {
        let sid = "5a1c3e7b-2d4f-4a6b-9c8d-0e1f2a3b4c5d";
        assert!(move_words_ok("12-34", sid, "nonce0001"));
        for (server, session, nonce) in [
            ("", sid, "nonce0001"),
            ("12 34", sid, "nonce0001"),
            ("12-34", "5A1C3E7B-2D4F-4A6B-9C8D-0E1F2A3B4C5D", "nonce0001"),
            ("12-34", "5a1c3e7b2d4f4a6b9c8d0e1f2a3b4c5d", "nonce0001"),
            ("12-34", sid, "short"),
            ("12-34", sid, "Nonce0001"),
            ("12-34", sid, &"n".repeat(33)),
        ] {
            assert!(
                !move_words_ok(server, session, nonce),
                "{server:?} {session:?} {nonce:?}"
            );
        }
    }

    /// The name's check before ssh, as the agent's group_ok (tests/agent.rs has the agent's side): its negatives are names the agent takes.
    #[test]
    fn a_group_name_is_checked_as_the_agent_checks_it() {
        for bad in [
            "",
            "a#b",
            "%Y",
            "a\tb",
            "a\nb",
            "a\u{7f}",
            " a",
            "a ",
            &"x".repeat(97),
        ] {
            assert!(group_name_ok(bad).is_err(), "{bad:?}");
        }
        for good in ["infra", "web;", "\u{1f680} deploy", &"y".repeat(96), "a b"] {
            assert!(group_name_ok(good).is_ok(), "{good:?}");
        }
    }
    use std::os::unix::process::ExitStatusExt;

    /// Only a process named ssh is a master to end: this test's own process is not, a program run under the name ssh is, a pid of none
    /// is not.
    #[test]
    fn only_a_process_named_ssh_is_a_master() {
        assert!(!is_ssh(std::process::id()));
        let dir = std::env::temp_dir().join(format!("dt-isssh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let ssh = dir.join("ssh");
        // a shell under the name ssh (coreutils' one binary refuses a name it does not know), waiting on its own stdin: no child of its own
        // to outlive the kill (audit: a `sleep` it forked stayed 30 s)
        let sh = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
            .map(|d| d.join("sh"))
            .find(|p| p.is_file())
            .expect("sh on PATH");
        std::os::unix::fs::symlink(&sh, &ssh).expect("symlink");
        let mut child = Command::new(&ssh)
            .args(["-c", "read x"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn");
        let named = is_ssh(child.id());
        let _ = child.kill();
        let _ = child.wait();
        assert!(!is_ssh(child.id()), "a pid gone is no master");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(named, "a process named ssh");
    }

    /// `-O check`'s line, as OpenSSH 10.5p1 writes it on stderr (with `\r\n`), and what is not one.
    #[test]
    fn the_masters_pid_is_read_from_its_check() {
        assert_eq!(master_pid(b"Master running (pid=4242)\r\n"), Some(4242));
        assert_eq!(
            master_pid(b"Control socket connect(/x): No such file or directory\r\n"),
            None
        );
        assert_eq!(master_pid(b"Master running (pid=)\r\n"), None);
        assert_eq!(master_pid(b"Master running (pid=12"), None);
    }

    /// A connection is renewed past its age, and when its time lies after now (a clock set back); one whose time cannot be read is kept.
    #[test]
    fn a_connection_is_old_past_its_age_only() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000);
        let at = |s: u64| Some(SystemTime::UNIX_EPOCH + Duration::from_secs(s));
        assert!(older_than(at(10_000 - 901), now, Duration::from_secs(900)));
        assert!(!older_than(at(10_000 - 900), now, Duration::from_secs(900)));
        assert!(older_than(at(10_000 + 60), now, Duration::from_secs(900)));
        assert!(!older_than(None, now, Duration::from_secs(900)));
    }

    /// No agent answered: a shell's 126 or 127, or nothing that says DANEEL; an agent's own refusal is an agent.
    #[test]
    fn no_agent_is_a_shells_answer_or_no_daneel_line() {
        let f = |code: i32, out: &[u8]| Finished {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: out.to_vec(),
            stderr: Vec::new(),
        };
        assert!(no_agent(&f(127, b"")));
        assert!(no_agent(&f(126, b"DANEEL 1 x y UP\n")));
        assert!(no_agent(&f(1, b"sh: line 1: something\n")));
        // an agent's own failure is its first line ERR and a code (agent `fail`): it answered
        assert!(!no_agent(&f(1, b"ERR tmux_timeout\n")));
        assert!(no_agent(&f(1, b"ERR not one code\n")));
        assert!(no_agent(&f(127, b"ERR tmux_timeout\n")));
        assert!(!no_agent(&f(2, b"DANEEL 1 0.0.0 hello ERR bad_nonce\n")));
        assert!(!no_agent(&f(0, b"DANEEL 1 0.0.0 hello UP\nEND n\n")));
    }

    /// The export's timeout is said in words as a poll's is, no number.
    #[test]
    fn an_export_that_hangs_says_the_host_did_not_answer() {
        let lab = daneel_lab::LabRoot::new("exporttimeout");
        std::fs::create_dir_all(lab.path()).expect("mkdir");
        let (prog, conf) = (lab.path().join("slow-ssh"), lab.path().join("c.toml"));
        daneel_lab::write_program(&prog, "#!/bin/sh\nexec sleep 5\n");
        std::fs::write(&conf, format!("[ssh]\nprogram = \"{}\"\n", prog.display())).expect("write");
        let config = daneel_core::config::load_file(&conf).expect("config");
        let host = Host {
            name: "host-b".into(),
            ssh: "host-b".into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local: false,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let e = history(
            &config,
            &host,
            ["a", "b", "c", "d", "e"],
            Duration::from_millis(300),
            1024,
        )
        .expect_err("no answer");
        assert_eq!(e.code, Code::HostTimeout, "{e}");
        assert_eq!(e.message, "the host did not answer in time");
    }

    /// Board 44: a host without the agent says where in the configuration, and the two ways out; a timeout says what happened, no number.
    #[test]
    fn no_agent_names_the_host_in_the_configuration() {
        let f = Finished {
            status: std::process::ExitStatus::from_raw(127 << 8),
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        let e = answer(&f, "n", "host-b").expect_err("no agent");
        assert_eq!(e.code, Code::AgentMissing);
        assert_eq!(
            e.message,
            "daneel-agent is not installed on the host at hosts.host-b"
        );
        assert_eq!(
            e.to_do(),
            Some(
                "install daneel-agent there (same version as here); or set hosts.host-b.deliver = \"streamed\" where you log in with your own key, not ssh.identity's (streamed, a key must be allowed to run anything)"
            )
        );
        // a poll's error keeps `error.path` in --json, and the text names the place once
        let e = placed(e, "host-b");
        assert_eq!(e.path.as_deref(), Some("hosts.host-b"));
        assert!(e.to_json().to_string().contains(r#""path":"hosts.host-b""#));
        assert_eq!(e.to_string().matches("hosts.host-b").count(), 1, "{e}");
    }
}

#[cfg(test)]
mod works_tests {
    /// The agent's count is a number only in its own words: what it is unsure of, a refusal or another shape is none.
    #[test]
    fn only_the_agents_own_list_is_a_count() {
        use super::works_said;
        assert_eq!(works_said("OK works -"), Some(Vec::new()));
        assert_eq!(works_said("OK works 12,345"), Some(vec![12, 345]));
        let many = vec!["7"; super::WORKS_MOST + 1].join(",");
        for not in [
            "OK unsure",
            "NO working",
            "OK works ",
            "OK works 1,,2",
            "OK works 1 2",
            "OK works x",
            "",
            &format!("OK works {many}"),
        ] {
            assert_eq!(works_said(not), None, "{not}");
        }
    }
}
