//! `daneel client run`: polls every host, serves the last answers on a private socket and, if told to, keeps the status line of the local tmux
//! server up to date. It never changes anything on a host.

use crate::bar;
use crate::list::{Row, render};
use crate::panel;
use crate::status::{self, HostStatus};
use crate::{Report, Source};
use daneel_core::config::{Config, Host};
use daneel_core::log::{Level, Logger};
use daneel_core::state::Counts;
use daneel_core::{Code, Error};
use daneel_json::{Value, parse_bytes};
use daneel_proto::Reply;
use daneel_sys::since_boot;
use daneel_transport::{Agents, Role, local_socket, private_dir};
use std::fs::{File, TryLockError};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// What `ls` and `status` ask. It names the configuration: the service may have been started with another one, or before the last change of this one. And
/// the tmux server, which depends on the environment too.
fn request(verb: &str, config: &Config) -> String {
    let mut h = DefaultHasher::new();
    config.hash(&mut h);
    if config.enabled_hosts().any(|h| h.local) {
        local_socket(config).hash(&mut h);
    }
    format!("{verb} {:016x}\n", h.finish())
}

/// Longer than any request.
const MAX_REQUEST: u64 = 64;

/// For a local peer, so that one that stops half way does not hold up the rest.
const PEER_TIMEOUT: Duration = Duration::from_millis(500);

/// How long to wait before asking again a host that fails: 0.5 s, doubling up to two minutes. It starts over once the host has answered for a minute, so
/// that one which keeps coming and going is not hammered.
struct Backoff {
    step: u32,
    good_since: Option<Instant>,
}

impl Backoff {
    const FIRST: Duration = Duration::from_millis(500);
    const LAST: Duration = Duration::from_secs(120);
    const STABLE: Duration = Duration::from_secs(60);

    fn new() -> Self {
        Backoff {
            step: 0,
            good_since: None,
        }
    }

    fn good(&mut self, now: Instant) {
        let since = *self.good_since.get_or_insert(now);
        if now - since >= Self::STABLE {
            self.step = 0;
        }
    }

    fn bad(&mut self) -> Duration {
        self.good_since = None;
        let wait = (Self::FIRST * (1 << self.step.min(8))).min(Self::LAST);
        self.step += 1;
        wait
    }
}

/// What is known about one host; nothing at first.
#[derive(Default)]
struct State {
    /// Why the host does not answer, and since when it was last found so.
    error: Option<(Error, Duration)>,
    /// The last good answer, kept while the host fails, and when it came (`since_boot`).
    last: Option<(Reply, Duration)>,
}

impl State {
    fn is_current(&self, now: Duration, limit: Duration) -> bool {
        match (&self.error, &self.last) {
            // Retried at ever longer intervals.
            (Some((_, at)), _) => now.saturating_sub(*at) <= limit + Backoff::LAST,
            (None, Some((_, at))) => now.saturating_sub(*at) <= limit,
            (None, None) => false,
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A poisoned lock means another thread panicked between two plain assignments: the data is still whole.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

type Log = Mutex<Logger<std::io::Stderr>>;

/// Runs until the process is killed.
pub fn serve(config: &Config, runtime: &Path) -> Result<std::convert::Infallible, Error> {
    let hosts: Vec<&Host> = config.enabled_hosts().collect();
    if hosts.is_empty() {
        return Err(Error::new(
            Code::NoHosts,
            "the configuration has no enabled hosts",
        ));
    }
    let agents = Agents::new(config, Role::Ctl, Some(runtime));
    let (listener, _lock) = listen(runtime)?;
    let log: Log = Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client"));
    let states: Vec<Mutex<State>> = hosts.iter().map(|_| Mutex::default()).collect();
    lock(&log).event(
        Level::Info,
        "client.start",
        &[("hosts", Value::Int(hosts.len() as i64))],
    );
    let changed = Changed::default();
    std::thread::scope(|s| {
        if config.tmux_push {
            // Apart from everything else: a frozen tmux server holds up only this.
            s.spawn(|| keep_bar(config, &hosts, &states, &changed, &log));
        }
        for (host, state) in hosts.iter().zip(&states) {
            let (agents, log, changed) = (&agents, &log, &changed);
            s.spawn(move || watch(agents, host, state, config.poll_interval, changed, log));
        }
        loop {
            match listener.accept() {
                // A peer that goes away in the middle is its own problem.
                Ok((peer, _)) => drop(answer(peer, config, &hosts, &states)),
                // Out of descriptors, most likely: accept would fail again at once.
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    })
}

/// Keeps the line in the local tmux server: at once when it changes, and renewed before its time is up. Made anew each time, since it depends on the time.
fn keep_bar(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    changed: &Changed,
    log: &Log,
) -> std::convert::Infallible {
    let mut shown: Option<(String, status::Bar)> = None;
    let mut renewed = Instant::now();
    let mut up = None;
    loop {
        let now = status_now(config, hosts, states);
        if shown.as_ref() != Some(&now) || renewed.elapsed() >= bar::RENEW {
            renewed = Instant::now();
            let ok = bar::show(config, now.0.trim_end(), &now.1);
            shown = ok.then_some(now);
            if up != Some(ok) {
                up = Some(ok);
                let (level, ev) = if ok {
                    (Level::Info, "bar.up")
                } else {
                    (Level::Warn, "bar.down")
                };
                lock(log).event(level, ev, &[]);
            }
        }
        if shown.is_some() {
            changed.wait(bar::RENEW.saturating_sub(renewed.elapsed()));
        } else {
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

/// Wakes `keep_bar` when a host has been asked.
#[derive(Default)]
struct Changed(Mutex<bool>, Condvar);

impl Changed {
    fn notify(&self) {
        *lock(&self.0) = true;
        self.1.notify_one();
    }

    fn wait(&self, limit: Duration) {
        let guard = self.1.wait_timeout_while(lock(&self.0), limit, |c| !*c);
        *guard.unwrap_or_else(PoisonError::into_inner).0 = false;
    }
}

fn watch(
    agents: &Agents,
    host: &Host,
    state: &Mutex<State>,
    interval: Duration,
    changed: &Changed,
    log: &Log,
) {
    let mut backoff = Backoff::new();
    let mut up = None;
    // Starting the service again is how to make it forget a connection, after a change that only ssh knows about. An `ls` may be using it right now.
    agents.retire(host);
    loop {
        let (start, boot) = (Instant::now(), since_boot());
        let answer = agents.ask(host, "snapshot");
        let now = Instant::now();
        // Only changes are logged: at one line a poll a host would fill 20 MB a day.
        let code = answer.as_ref().err().map(|e| e.code);
        if up != Some(code) {
            up = Some(code);
            let name = ("host", Value::from(host.name.as_str()));
            match code {
                None => lock(log).event(Level::Info, "host.up", &[name]),
                Some(c) => lock(log).event(
                    Level::Warn,
                    "host.down",
                    &[name, ("code", Value::from(c.name()))],
                ),
            }
        }
        let wait = match answer {
            Ok(r) => {
                backoff.good(now);
                *lock(state) = State {
                    error: None,
                    last: Some((r, since_boot())),
                };
                interval.saturating_sub(now - start)
            }
            Err(e) => {
                lock(state).error = Some((e, since_boot()));
                // Never more often than a host that works.
                backoff.bad().max(interval.saturating_sub(now - start))
            }
        };
        changed.notify();
        if sleep_unless_suspended(start, boot, now + wait) {
            // Whatever was open is dead, and why the host failed before no longer matters; the network needs a moment.
            std::thread::sleep(Duration::from_secs(2));
            agents.retire(host);
            backoff = Backoff::new();
        }
    }
}

/// Sleeps until `end`, but not through the machine's own sleep: returns true as soon as that is over, also if it came earlier, since `start` and `boot`.
fn sleep_unless_suspended(start: Instant, boot: Duration, end: Instant) -> bool {
    loop {
        let now = Instant::now();
        if was_suspended(now - start, since_boot().saturating_sub(boot)) {
            return true;
        }
        if now >= end {
            return false;
        }
        std::thread::sleep((end - now).min(Duration::from_secs(1)));
    }
}

/// The two clocks only part while the machine is suspended.
fn was_suspended(running: Duration, total: Duration) -> bool {
    total > running + Duration::from_secs(1)
}

/// Older than any poll could leave it: the machine was suspended.
fn age_limit(config: &Config) -> Duration {
    config.poll_interval + config.poll_timeout + Duration::from_secs(1)
}

/// The plain line, and the bar.
fn status_now(config: &Config, hosts: &[&Host], states: &[Mutex<State>]) -> (String, status::Bar) {
    let (now, limit) = (since_boot(), age_limit(config));
    let held: Vec<_> = states.iter().map(lock).collect();
    let rows: Vec<HostStatus> = hosts
        .iter()
        .zip(&held)
        .map(|(h, s)| {
            let last = s.last.as_ref().filter(|_| s.is_current(now, limit));
            HostStatus {
                host: &h.name,
                counts: last.map(|(r, _)| Counts::of(&r.panes)),
                rejected: last.map_or(0, |(r, _)| r.rejected),
                error: s.error.as_ref().map(|(e, _)| e),
                age: s.last.as_ref().map(|(_, at)| now.saturating_sub(*at)),
            }
        })
        .collect();
    (
        status::line(&rows),
        status::bar(&rows, config.self_name.as_deref()),
    )
}

fn socket_path(runtime: &Path) -> PathBuf {
    runtime.join("daneel/s/client")
}

/// The lock is held for as long as the file is open: one service at a time, however it ends.
fn listen(runtime: &Path) -> Result<(UnixListener, File), Error> {
    let dir = private_dir(runtime, "s")?;
    let path = dir.join("client");
    let fail = |e: std::io::Error| {
        Error::new(
            Code::Spawn,
            format!("cannot listen on {}: {e}", path.display()),
        )
    };
    let lock = File::create(dir.join("client.lock")).map_err(fail)?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err(Error::new(
                Code::AlreadyRunning,
                "the client service is already running",
            ));
        }
        Err(TryLockError::Error(e)) => return Err(fail(e)),
    }
    // The socket of one that was killed.
    let _ = std::fs::remove_file(&path);
    Ok((UnixListener::bind(&path).map_err(fail)?, lock))
}

/// To `ls` it says nothing, so that the hosts are asked directly, unless it knows about every one of them now.
fn answer(
    mut peer: UnixStream,
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
) -> std::io::Result<()> {
    peer.set_read_timeout(Some(PEER_TIMEOUT))?;
    peer.set_write_timeout(Some(PEER_TIMEOUT))?;
    let mut got = String::new();
    BufReader::new((&peer).take(MAX_REQUEST)).read_line(&mut got)?;
    match got {
        g if g == request("ls", config) => {}
        g if g == request("status", config) => {
            return peer.write_all(status_now(config, hosts, states).0.as_bytes());
        }
        g if g == request("panel", config) => {
            let text = panel_text(config, hosts, states);
            return peer.write_all(text.as_bytes());
        }
        g if g.starts_with("panel ") => {
            return peer.write_all(panel::other_config().to_string().as_bytes());
        }
        _ => return Ok(()),
    }
    let (now, limit) = (since_boot(), age_limit(config));
    let report = {
        let held: Vec<_> = states.iter().map(lock).collect();
        if !held.iter().all(|s| s.is_current(now, limit)) {
            return Ok(());
        }
        let rows: Vec<Row> = hosts
            .iter()
            .zip(&held)
            .map(|(h, s)| row(h, s, now))
            .collect();
        render(&rows, Source::Service)
    };
    peer.write_all(report.to_wire().as_bytes())
}

fn row<'a>(host: &'a Host, state: &'a State, now: Duration) -> Row<'a> {
    Row {
        host: &host.name,
        error: state.error.as_ref().map(|(e, _)| e),
        reply: state.last.as_ref().map(|(r, _)| r),
        age: state.last.as_ref().map(|(_, at)| now.saturating_sub(*at)),
    }
}

fn panel_text(config: &Config, hosts: &[&Host], states: &[Mutex<State>]) -> String {
    let (now, limit) = (since_boot(), age_limit(config));
    let held: Vec<_> = states.iter().map(lock).collect();
    let rows = hosts
        .iter()
        .zip(&held)
        .map(|(h, s)| (row(h, s, now), s.is_current(now, limit)));
    panel::to_wire(rows).to_string()
}

fn ask(verb: &str, config: &Config, runtime: &Path, limit: Duration) -> std::io::Result<Vec<u8>> {
    let mut s = UnixStream::connect(socket_path(runtime))?;
    s.set_read_timeout(Some(limit))?;
    s.set_write_timeout(Some(limit))?;
    s.write_all(request(verb, config).as_bytes())?;
    let mut b = Vec::new();
    s.read_to_end(&mut b)?;
    Ok(b)
}

/// `ls` from a running service; `None` when there is none, or it does not answer as expected, and the hosts have to be asked directly.
pub fn cached(config: &Config, runtime: &Path) -> Option<Report> {
    Report::from_wire(parse_bytes(&ask("ls", config, runtime, PEER_TIMEOUT).ok()?).ok()?)
}

/// What the panel shows, from a running service. It never asks the hosts: somebody is looking.
pub fn panel_now(config: &Config, runtime: &Path) -> panel::Answer {
    use std::io::ErrorKind::{ConnectionRefused, NotFound};
    // Nobody is kept waiting by it, and another peer may hold up the service for as long as it may take itself.
    match ask("panel", config, runtime, 4 * PEER_TIMEOUT) {
        Ok(b) if b.is_empty() => panel::Answer::OtherVersion,
        Ok(b) => parse_bytes(&b)
            .ok()
            .and_then(|v| panel::from_wire(&v))
            .unwrap_or(panel::Answer::Silent),
        Err(e) if matches!(e.kind(), NotFound | ConnectionRefused) => panel::Answer::NoService,
        Err(_) => panel::Answer::Silent,
    }
}

/// The status line from a running service; `None` when there is none or it cannot say. Never asks the hosts: a status bar does not wait.
pub fn status_line(config: &Config, runtime: &Path) -> Option<String> {
    let line = ask("status", config, runtime, PEER_TIMEOUT).ok()?;
    String::from_utf8(line).ok().filter(|l| l.ends_with('\n'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_to_its_limit_and_starts_over_only_after_a_stable_minute() {
        let mut b = Backoff::new();
        let t = Instant::now();
        let ms: Vec<u128> = (0..10).map(|_| b.bad().as_millis()).collect();
        assert_eq!(
            ms,
            [
                500, 1000, 2000, 4000, 8000, 16_000, 32_000, 64_000, 120_000, 120_000
            ]
        );
        b.good(t);
        b.good(t + Duration::from_secs(59));
        assert_eq!(b.bad().as_secs(), 120, "59 good seconds are not enough");
        // The failure in between starts the minute again.
        b.good(t + Duration::from_secs(61));
        b.good(t + Duration::from_secs(120));
        assert_eq!(b.bad().as_secs(), 120);
        b.good(t + Duration::from_secs(200));
        b.good(t + Duration::from_secs(260));
        assert_eq!(b.bad().as_millis(), 500);
    }

    #[test]
    fn an_answer_from_before_a_suspend_is_not_current() {
        let reply = daneel_proto::parse(b"DANEEL 1 0 hello DOWN\nEND n\n", "n").expect("parses");
        let (s, limit) = (Duration::from_secs, Duration::from_secs(8));
        let mut state = State::default();
        assert!(!state.is_current(s(100), limit), "nothing known yet");
        state.last = Some((reply, s(100)));
        assert!(state.is_current(s(108), limit) && !state.is_current(s(109), limit));
        // A failure is something known: it is being retried.
        state.error = Some((Error::new(Code::HostTimeout, "x"), s(105)));
        assert!(state.is_current(s(200), limit) && !state.is_current(s(300), limit));
    }

    #[test]
    fn a_suspend_is_told_from_a_long_sleep() {
        let s = Duration::from_secs_f64;
        assert!(
            !was_suspended(s(120.0), s(120.0))
                && !was_suspended(s(0.0), s(0.9))
                && !was_suspended(s(5.0), s(4.9))
        );
        assert!(was_suspended(s(0.5), s(30.0)));
        let t = Instant::now();
        let end = t + Duration::from_millis(50);
        assert!(!sleep_unless_suspended(t, since_boot(), end) && Instant::now() >= end);
        // Suspended for a minute before it got here: no sleep at all.
        assert!(sleep_unless_suspended(
            Instant::now(),
            since_boot() - s(60.0),
            end + s(60.0)
        ));
    }
}
