//! `daneel client run`: polls every host, serves the last answers on a private socket and, if told to, keeps the status line of the local tmux
//! server up to date. It never changes anything on a host.

use crate::asleep;
use crate::bar;
use crate::list::{Row, render};
use crate::panel;
use crate::status::{self, HostStatus};
use crate::{Report, Source};
use daneel_core::config::{Config, Host, Reconnect};
use daneel_core::log::{Level, Logger};
use daneel_core::state::{AgentState, Counts};
use daneel_core::{Code, Error};
use daneel_json::{Value, parse_bytes};
use daneel_proto::Reply;
use daneel_sys::since_boot;
use daneel_transport::{Agents, Role, local_socket, private_dir};
use std::fmt::Write as _;
use std::fs::{File, TryLockError};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

/// What a request adds after its own words when the asker's panel.ask_text is on: `ls`, `panel` and `asks` then give each asking
/// pane's question. The setting is the asker's, read when its command starts (OnOpen): the service needs no reload for it. A service of
/// before takes `ls` and `panel` so as another configuration (`ls`: the hosts are asked directly; the panel: other_config) and `asks` with
/// no caller, never with the question.
const ASK_TEXT: &str = "ask_text";

/// A request line, and the same with ASK_TEXT when `on`.
fn request_q(verb: &str, config: &Config, on: bool) -> String {
    let r = request(verb, config);
    if on {
        format!("{} {ASK_TEXT}\n", r.trim_end())
    } else {
        r
    }
}

/// Longer than any request: a snooze line is about 105 bytes with a host name of 32 bytes (`check_name`'s limit); a toast's text is at most
/// 48 cells (4 bytes each at most) and a subject, after the verb, its hash, a client and a kind; a review is at most 200 characters (4 bytes
/// each at most) after the verb, its hash, a host and three numbers (`review_in`); a `told` line has TOLD_BYTES of text, twice that at most as
/// JSON, and about 300 bytes around it.
const MAX_REQUEST: u64 = 4096;
/// What a `told` request says in words, at most: Move's longest outcome is about 800 bytes with two host names of 32 and ssh's own words.
const TOLD_BYTES: usize = 1600;
const _: () = assert!(
    "review ".len() + 17 + 33 + 3 * 11 + 4 * crate::asks::REVIEW_MOST + 1 < MAX_REQUEST as usize
);
/// A clear line: `missed`, a space, 16 hex digits, a space and at most 20 ids of about 13 digits and a comma each (20 × 14 + 25 = 305).
const _: () = assert!(20 * 21 + 25 < MAX_REQUEST as usize);
/// A `found` line: the verb, its hash, two numbers and at most FOUND_IDS conversation ids.
const FOUND_IDS: usize = 20;
const _: () = assert!("found ".len() + 16 + 2 * 11 + FOUND_IDS * 37 + 1 < MAX_REQUEST as usize);
/// What a toast request may carry after its header, at most.
const TOAST_BYTES: usize = 384;

/// Board 23's toasts and the clients they are for: kept by keep_bar, added to by the socket. Time in milliseconds from `start`.
struct Toasting {
    start: Instant,
    queue: Mutex<(crate::toast::Toasts, Vec<bar::Client>)>,
    /// What the hosts' threads found newly asking or erred, for the bar's thread to tell: it asks tmux who looks at what, and a frozen
    /// tmux server holds up only that thread (a host's polls waited for it: the frozen-server test found it).
    news: Mutex<Vec<News>>,
    /// Board 47's list of what was shown as a toast or sent to the desktop, for the panel's `N`. A leaf lock: taken under a host's state, never
    /// the other way round.
    missed: Mutex<crate::missed::List>,
    /// Continue here's: the sessions seen to end (ended.rs). A leaf lock, as `missed`.
    ended: Mutex<crate::ended::List>,
    /// Unix seconds: what a host that has not answered yet says it since.
    started: i64,
    /// Hosts that went silent while sessions worked, for the notification thread: the host's place, and what to say. Quiet hours keep them.
    silent: Mutex<Vec<(usize, String)>>,
    /// What the bar's thread last cut to fit tmux's list (status::fit), for `doctor` and `ls`. A leaf lock.
    cut: Mutex<status::Cut>,
    /// `@daneel_key_next_at`, which the bar's thread reads with the theme, for the toasts that name it: empty when tmux has none (none, or a
    /// bar older than `daneel keys apply`), and then keys.prefix.next's. A leaf lock.
    next_at: Mutex<String>,
    /// What the panel's rows' shares of the use are made of: this machine's sums and the other machines' (usage.rs). A leaf lock.
    usage: Mutex<crate::usage::Uses>,
    /// The ask inbox (asks.rs): written by the hosts' threads, read by the socket. It takes `log` under it (keep_asks), never the reverse;
    /// nothing else is taken under it.
    asks: Mutex<crate::asks::Inbox>,
    /// Who writes the inbox's file now, and the generation on disk. A leaf lock, taken without `asks`.
    asks_written: Mutex<crate::asks::Written>,
    /// The same for the private marks' file (private.rs; the marks live in the inbox). A leaf lock, taken without `asks`.
    private_written: Mutex<crate::asks::Written>,
    /// The roles' records (roles.rs). A leaf lock: nothing is taken under it.
    roles: Mutex<crate::roles::Roles>,
    /// Who writes the roles' file now. Taken without `roles`, which `save_roles` takes after it.
    roles_written: Mutex<crate::asks::Written>,
    /// What this machine's panes were last given as `@daneel_roles` (`roles_onto_panes`), by server and pane: a pane is written only when
    /// what it should hold is another. A leaf lock, taken briefly (see_roles takes it under a host's state): never across a tmux call.
    roles_shown: Mutex<RolesShown>,
    /// One writer of the panes' roles at a time, held across working the values out and the tmux call, so that an older value never goes over
    /// a newer one (audit). `roles` and `roles_shown` are taken under it; never taken under a host's state, `roles` or `roles_shown`.
    roles_writing: Mutex<()>,
    /// The raw `@daneel_roles` each host's pane showed last, by host index and pane, with the conversation the pane held then: a value is
    /// parsed and merged only when either is another, so that a quiet poll parses nothing. A leaf lock, taken under `roles`.
    roles_read: Mutex<RolesRead>,
    /// Another machine's panes whose write failed, by host index, server and pane: not tried again before then (one ssh a pane), so that a host
    /// whose login refuses `role` is not asked at every poll. A leaf lock.
    roles_retry: Mutex<std::collections::HashMap<(usize, u32, u64, u32), Instant>>,
    /// bar.remote.show and bar.remote.hosts as a remote pill's menu changed them (`daneel bar remote`, which writes the file too), over the
    /// configuration's until a restart reads the file. Taken before a host's state (remote_sessions), never under one.
    remote: Mutex<Option<RemoteShown>>,
}

/// The machines whose sessions the bar shows, as `remote_now` sets them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RemoteShown {
    show: &'static str,
    hosts: Vec<String>,
}

impl Toasting {
    fn ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
}

/// For a local peer, so that one that stops half way does not hold up the rest.
const PEER_TIMEOUT: Duration = Duration::from_millis(500);
/// A peer's whole request line, however it comes: PEER_TIMEOUT was for each read, and a peer sending a byte just under every 500 ms held the
/// only accept loop for up to MAX_REQUEST reads, about half an hour (hunt). Its clients wait PEER_TIMEOUT or 4 × PEER_TIMEOUT for the answer.
const REQUEST_TIME: Duration = Duration::from_secs(2);
/// Board 24: a host that is back has its chip tinted green this long (ui.motion full).
const BACK_TINT: Duration = Duration::from_millis(300);
/// Board 24's `◐ m:ss` ticks at 1 Hz; with the frame cost (≈ 6–7 ms a redraw at 30 tabs) the coordinator's fallback (c): every 5 s.
const DOWN_TICK_S: i64 = 5;

/// How long to wait before asking again a host that fails: 0.5 s, doubling up to two minutes. It starts over once the host has answered for a minute, so
/// that one which keeps coming and going is not hammered.
struct Backoff {
    step: u32,
    good_since: Option<Instant>,
    /// One quick try for the first miss after answers, while the waits are up: given back by a stable stretch (release check T1; audit: at
    /// every answer, a host that missed every other poll was asked as often as one that works).
    quick: bool,
    /// reconnect.min_s, reconnect.max_s, reconnect.stable_s.
    first: Duration,
    last: Duration,
    stable: Duration,
}

impl Backoff {
    fn new(r: &Reconnect) -> Self {
        Backoff {
            step: 0,
            good_since: None,
            quick: true,
            first: r.min,
            last: r.max,
            stable: r.stable,
        }
    }

    fn good(&mut self, now: Instant) {
        let since = *self.good_since.get_or_insert(now);
        if now - since >= self.stable {
            self.step = 0;
            self.quick = true;
        }
    }

    fn bad(&mut self) -> Duration {
        // The first miss after answers, while the waits are up, is tried again at the shortest wait (the caller makes it no shorter than a
        // poll), once until a stable stretch: board 24 says lost at the second miss, which an outage's carried wait put up to 2 min off
        // (release check T1). The misses after it go on from the step.
        if self.good_since.take().is_some() && self.step > 0 && self.quick {
            self.quick = false;
            return self.first;
        }
        // 2^20 times the shortest wait passes any longest one there can be (0.1 s → 29 h), and stays far from overflowing.
        let wait = (self.first * (1 << self.step.min(20))).min(self.last);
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
    /// Polls missed in a row, and since when (unix seconds) the host is down: from the second (board 24: one lost answer shows nothing),
    /// kept through every failure after it, so `since HH:MM` does not move.
    misses: u32,
    down: Option<i64>,
    /// "lost · retrying" was said: "back online" is said only after it (not after a ⚠ a person fixed).
    lost: bool,
    /// When it came back after that: board 24's green chip for BACK_TINT.
    back: Option<Instant>,
    /// Board 27's "Connect now": the wait before the next try ends, and the backoff starts again.
    poke: bool,
    /// Board 44: a person must fix it, so it is not polled; tried again every reconnect.parked_recheck_s, and after a poke, a resume or a
    /// change of the ssh files (ANSWER d5a-park (b)). What it said last holds meanwhile.
    parked: bool,
    /// tailscale.program said the host's machine is off the network at a failed poll: the unix time of that one. Until an answer.
    asleep: Option<i64>,
    /// It has not answered since this service started, and tailscale.program is set and runs: that start. No "lost" of it.
    unanswered: Option<i64>,
    /// Asks taken off the queue for a while (board Legend: "◷ 15 m snoozed · off the queue, still shown"). Here, in this machine's service: the
    /// agents of other machines are read-only (DECISION snooze-scope (a)). Each one ends at its time, or as soon as its pane no longer asks.
    snoozed: Vec<Snooze>,
    /// Each pane with a state, and since when it is in it.
    since: Vec<Since>,
    /// hosts.<n>.alias as the service shows it: from the configuration, and as `daneel alias` changed it since (no restart, which would
    /// forget the snoozes).
    alias: Option<String>,
    /// Polls of this host started in this service's run: the number of the one under way, or of the last (`pane_in`).
    polls: u64,
    /// The latest poll the host answered, with a running server's answer or that none runs. Set under this lock with `last` or `error`, so
    /// that `pane_in` never pairs an answer of before with a newer time; kept through other failures, which say nothing of the server.
    heard: Option<Heard>,
    /// Another machine's plan's limits as its agent last sent them (`usage2`, limits.rs's line) and when they came (unix seconds, this
    /// clock): a value counts 30 minutes from then, as this machine's file does from its writing.
    limits: Option<(String, i64)>,
    /// The version of this host's agent that refused `usage2`: it is asked `usage` instead.
    usage2_refused: Option<String>,
}

/// A poll the host answered (`State::heard`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Heard {
    /// Its number in `State::polls`.
    poll: u64,
    /// When it came, by `since_boot`.
    at: Duration,
    /// It said that no terminal server runs: the answer of before is over.
    down: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snooze {
    server: (u32, u64),
    pane: u32,
    /// The ask that was snoozed, as the agent's state says it (`ask`, `blocked:permission`, …): another kind is another question. Not the
    /// window's activity: a Claude that waits at a permission prompt prints every second (measured on Claude Code 2.1.337, inline and
    /// fullscreen), so it would end every snooze at once. An answer and a new question of the same kind within one poll go unseen.
    state: String,
    /// Unix time, by this machine's clock.
    until: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Since {
    server: (u32, u64),
    pub(crate) pane: u32,
    /// The state's name: an ask that a later hook names better (`ask`, then `blocked:permission`) is the same wait.
    state: &'static str,
    /// Unix time, by this machine's clock.
    pub(crate) at: i64,
    /// First seen so by this service, not seen to begin.
    pub(crate) least: bool,
}

#[cfg(test)]
impl Since {
    pub(crate) fn of(pane: u32, at: i64, least: bool) -> Self {
        Self {
            server: (42, 99),
            pane,
            state: "blocked",
            at,
            least,
        }
    }
}

/// `held` as of this answer, in place (a poll where nothing changed allocates nothing): a pane still in its state on the same server keeps its
/// time; another begins now. `fresh`: the answer before was just before this one, so a new state is seen to begin; else it may have begun at
/// any time before. After a gap a pane found in the same state keeps its old `at` (and `least`, false where it was seen to begin) even if it
/// left that state and came back during the gap: that cannot be told.
fn since_of(held: &mut Vec<Since>, r: &Reply, fresh: bool, now: i64) {
    let Some(server) = r.server.as_ref().map(|s| (s.pid, s.start_time)) else {
        held.clear();
        return;
    };
    let named = |p: &daneel_proto::Pane| daneel_core::state::believe(p).state.map(AgentState::name);
    held.retain_mut(|s| {
        // a wall clock set back would leave a time in the future
        if s.at > now {
            // clamped: how long it had been in the state before the clock went back is not known
            s.at = now;
            s.least = true;
        }
        s.server == server
            && r.panes.iter().find(|p| p.pane_id == s.pane).and_then(named) == Some(s.state)
    });
    for p in &r.panes {
        let Some(state) = named(p) else {
            continue;
        };
        // one kept, or a session group's second listing of it
        if held.iter().any(|s| s.pane == p.pane_id) {
            continue;
        }
        held.push(Since {
            server,
            pane: p.pane_id,
            state,
            at: now,
            least: !fresh,
        });
    }
}

/// `since_of` for the answer that just came, `held` being what was known before it: a state is seen to begin only after an answer just before.
fn since_after(held: &mut State, r: &Reply, came_back: bool, resumed: bool, now: i64) {
    let fresh = held.last.is_some() && fresh_before(held, came_back, resumed);
    since_of(&mut held.since, r, fresh, now);
}

/// What is known of a host after a good answer: the answer, what holds on over it, and nothing of a failure.
fn keep_answer(
    held: &mut State,
    r: Reply,
    snoozed: Vec<Snooze>,
    came_back: bool,
    resumed: bool,
    back: Option<Instant>,
    now: i64,
) {
    since_after(held, &r, came_back, resumed, now);
    let since = std::mem::take(&mut held.since);
    let alias = held.alias.take();
    // the usage thread's, which a poll's answer does not say
    let (limits, usage2_refused) = (held.limits.take(), held.usage2_refused.take());
    let (polls, heard) = (held.polls, held.heard);
    // a Connect now that came while this poll ran asks for one more: its answer may be older than the request (hunt: dropped, a seen
    // mark or a rename then showed at the next poll only, up to poll.interval_ms later)
    let poke = held.poke;
    *held = State {
        error: None,
        last: Some((r, since_boot())),
        snoozed,
        since,
        alias,
        misses: 0,
        down: None,
        lost: false,
        back,
        poke,
        parked: false,
        asleep: None,
        unanswered: None,
        polls,
        heard,
        limits,
        usage2_refused,
    };
}

pub(crate) fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Whether the snooze holds for this answer: its server, its pane still asking the same kind of thing, before its time.
fn holds(z: &Snooze, r: &Reply, now: i64) -> bool {
    r.server.as_ref().map(|s| (s.pid, s.start_time)) == Some(z.server)
        && z.until > now
        && r.panes.iter().any(|p| {
            p.pane_id == z.pane
                && p.state == z.state
                && daneel_core::state::believe(p).state.is_some()
        })
}

/// Only the snoozes that still hold.
fn holding(snoozed: &mut Vec<Snooze>, r: &Reply, now: i64) {
    snoozed.retain(|z| holds(z, r, now));
}

/// The counts of an answer, with the asks that are snoozed left out (each pane once: a session group lists it in each session).
fn counted(r: &Reply, snoozed: &[Snooze], now: i64) -> Counts {
    let mut c = Counts::of(&r.panes);
    c.blocked = c.blocked.saturating_sub(held_off(r, snoozed, now));
    c
}

/// How many asks of an answer its snoozes hold off, each pane once.
fn held_off(r: &Reply, snoozed: &[Snooze], now: i64) -> usize {
    snoozed
        .iter()
        .enumerate()
        .filter(|&(i, z)| holds(z, r, now) && !snoozed[..i].iter().any(|y| y.pane == z.pane))
        .count()
}

/// The panes whose asks an answer's snoozes hold off, each once, and when each ends: `ls --json`'s (held_off counts them, without a list).
fn held(r: &Reply, snoozed: &[Snooze], now: i64) -> Vec<(u32, i64)> {
    let mut out: Vec<(u32, i64)> = Vec::new();
    for z in snoozed {
        if holds(z, r, now) && !out.iter().any(|y| y.0 == z.pane) {
            out.push((z.pane, z.until));
        }
    }
    out
}

/// The inbox's orders (docs/inbox.md, section 2; inbox_orders.rs): the long poll, each order claimed, read against this machine's state
/// (the report's sessions), its materials fetched and checked, stored, its notices sent until a 2xx; withdrawn and expired ones ended.
/// Nothing is pasted here. A folder that cannot be opened: no orders at all, said once.
fn keep_orders(
    config: &Config,
    inbox: &daneel_core::config::Inbox,
    shared: &Mutex<crate::inbox::Shared>,
    changed: &Changed,
    log: &Log,
) {
    let warn = |what: &str, why: String| {
        lock(log).event(Level::Warn, what, &[("error", Value::Str(why))]);
    };
    let _unmark = crate::inbox::Unmark(shared, || changed.notify());
    let (Some(name), None) = (&config.self_name, crate::inbox::folder_problem()) else {
        // keep_inbox says why
        return;
    };
    let Some(dir) = crate::terminal::state_path("inbox") else {
        return;
    };
    let now = || u64::try_from(unix_now()).unwrap_or(0);
    // what the bar counts, read from the folder after whatever may have changed it
    let folder = dir.clone();
    let mut reader = crate::InboxReader::default();
    let mut count = || {
        let waiting = reader.read(&folder, crate::inbox::rids_path(), now());
        let orders = crate::inbox::marked(waiting);
        let mut sh = lock(shared);
        if sh.orders != orders {
            sh.orders = orders;
            drop(sh);
            changed.notify();
        }
    };
    let mut store = match crate::inbox_store::Store::open(dir, now()) {
        Ok(s) => s,
        Err(e) => {
            warn("inbox.no_folder", e.to_string());
            return;
        }
    };
    let mut server = crate::inbox_orders::Curl(inbox);
    let (mut failures, mut said): (u32, Option<String>) = (0, None);
    loop {
        let started = Instant::now();
        let mut withdrawn = std::mem::take(&mut lock(shared).withdrawn);
        let ended = crate::inbox_orders::withdraw(&mut store, &mut withdrawn, now())
            .and_then(|()| crate::inbox_orders::expire(&mut store, now()));
        if let Err(e) = ended {
            // what was not done waits for the next pass
            lock(shared).withdrawn.splice(0..0, withdrawn);
            warn("inbox.store", e.to_string());
        }
        count();
        // ids here, for the reader's nonce rule
        let stored: Vec<(String, String)> = store
            .stored()
            .into_iter()
            .filter_map(|(id, _)| {
                Some((
                    id.clone(),
                    daneel_proto::order::nonce_of(&store.line(&id)?)?,
                ))
            })
            .collect();
        // this machine as an order is read against it, at the moment of reading: the report thread's sessions then
        let here = || {
            let sh = lock(shared);
            sh.ready.then(|| daneel_proto::order::Here {
                now: now(),
                host: name.clone(),
                sessions: sh.sessions.clone(),
                // project words are not built: a start is projects_off
                projects: None,
                require_signature: false,
                stored: stored.clone(),
            })
        };
        // claims stop after this: withdrawals, expiry and notices are not held up for long (eight slow materials outlast a claim)
        let until = started + Duration::from_secs(90);
        let polled =
            crate::inbox_orders::poll(&mut server, &mut store, &here, &sha256, now(), until);
        lock(shared).held = store.held().map(crate::inbox_store::Held::word);
        count();
        use crate::inbox_orders::Polled;
        let (wait, why) = match polled {
            Ok(Polled::Done { .. }) => {
                failures = 0;
                said = None;
                // a server that answers at once with nothing is not polled faster than this
                (
                    Duration::from_secs(2).saturating_sub(started.elapsed()),
                    None,
                )
            }
            Ok(Polled::Held(crate::inbox_store::Held::DoneListMissing)) => (
                Duration::from_secs(60),
                Some("the inbox's done list is missing or unreadable: nothing is claimed (docs/configuration.md, inbox.url)".to_owned()),
            ),
            Ok(Polled::Held(_)) => (Duration::from_secs(60), None),
            Ok(Polled::NotReady) if lock(shared).report_stopped => {
                warn("inbox.orders", "the report thread stopped: no order is claimed".to_owned());
                return;
            }
            Ok(Polled::NotReady) => (Duration::from_secs(2), None),
            Ok(Polled::Unread) => (
                backoff(&mut failures),
                Some("the server's list of orders is not one this version reads".to_owned()),
            ),
            Ok(Polled::Refused(c)) => (
                Duration::from_secs(3600),
                Some(format!(
                    "the server answered {c}: a token to fix (daneel doctor)"
                )),
            ),
            Ok(Polled::NoToken) => (
                Duration::from_secs(3600),
                Some("inbox.token_file holds no token (one printable line)".to_owned()),
            ),
            Ok(Polled::Failed(why)) => (backoff(&mut failures), Some(why)),
            Err(e) => (
                backoff(&mut failures),
                Some(format!("the inbox folder: {e}")),
            ),
        };
        // each kind of trouble said once in a run
        if let Some(why) = why
            && said.as_deref() != Some(why.as_str())
        {
            warn("inbox.orders", why.clone());
            said = Some(why);
        }
        std::thread::sleep(wait);
    }
}

/// The poll's backoff: from 5 s, doubling, up to ten minutes.
fn backoff(failures: &mut u32) -> Duration {
    let wait = crate::inbox::backoff(*failures);
    *failures = failures.saturating_add(1);
    Duration::from_secs(u64::try_from(wait).unwrap_or(600))
}

/// The SHA-256 of bytes in hex, by an outside program (no cryptography here: daneel_sys::SHA256_COMMAND), the bytes on its stdin.
fn sha256(bytes: &[u8]) -> Option<String> {
    let input = daneel_sys::memory_file(bytes).ok()?;
    let (program, args) = daneel_sys::SHA256_COMMAND;
    let mut c = std::process::Command::new(program);
    c.args(args);
    let f = daneel_transport::run_with(&mut c, input.into(), Duration::from_secs(10), 256).ok()?;
    let out = std::str::from_utf8(&f.stdout).ok()?;
    let hex = out.get(..64)?;
    (f.status.success() && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        .then(|| hex.to_owned())
}

/// What keep_inbox does with a view of the local host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Want {
    Nothing,
    /// Its sessions end: the host is gone, and has stayed so.
    Gone,
    /// The list is worked out again from its answer.
    Work,
}

/// keep_inbox's own state between ticks, apart from its calls to tmux and curl (so it is tested without them).
#[derive(Default)]
struct InboxLoop {
    /// What the list was worked out from.
    from: Option<InboxView>,
    /// A list was worked out, or the host is gone: a report may go. Before, none (it would say every session ended).
    ready: bool,
    /// Worked out again at an answer other than this one: a pane was left out (its id not written), or tmux did not answer.
    redo: Option<Duration>,
    /// Since when (seconds of the boot clock) the host is seen gone: its sessions end only once that has held for a poll's limit (a poll thread held up
    /// past its margin would end them all, and bring them back a minute later).
    gone_since: Option<i64>,
    unwritten: bool,
    /// tmux did not answer at the last work: said once a run (the report holds its last list meanwhile).
    no_tmux: bool,
    /// The list is of this machine's sessions as tmux gave them last: worked out since the start or since the host was gone. Orders
    /// are read only against such a list (a gone host's empty one, or the one kept while tmux does not answer after it, would refuse
    /// a session that is there).
    listed: bool,
    list: Vec<crate::inbox::Session>,
}

impl InboxLoop {
    /// `now`: seconds of the boot clock; `at`: the time of the host's last answer; `hold`: how long a gone host must stay so.
    fn wants(&mut self, now: i64, view: InboxView, at: Option<Duration>, hold: i64) -> Want {
        match view {
            InboxView::NoAnswer => Want::Nothing,
            InboxView::Gone if self.from == Some(InboxView::Gone) => Want::Nothing,
            InboxView::Gone => {
                let since = *self.gone_since.get_or_insert(now);
                if now - since >= hold {
                    Want::Gone
                } else {
                    Want::Nothing
                }
            }
            InboxView::Panes(_) => {
                self.gone_since = None;
                if self.from != Some(view) || self.redo.is_some_and(|r| at != Some(r)) {
                    Want::Work
                } else {
                    Want::Nothing
                }
            }
        }
    }

    /// What the orders thread reads an order against: the sessions, and whether they are a list tmux gave (not the empty one of a
    /// gone host, nor the one kept while tmux fails after it). The one way it reaches Shared.
    fn for_orders(&self) -> (Vec<daneel_proto::order::Session>, bool) {
        (crate::inbox::order_sessions(&self.list), self.listed)
    }

    fn gone(&mut self) {
        (self.from, self.ready, self.redo, self.listed) =
            (Some(InboxView::Gone), true, None, false);
        self.list.clear();
    }

    /// After the list was worked out from the answer of `at`: none when tmux did not answer, which keeps the list as it was (a slow or
    /// failed list-panes is no end of every session) and tries again at the next answer. Returns what to log, each once a run: that tmux
    /// did not answer, or why a pane was left out.
    /// tmux answered list-panes: a failure after this is said again. Not when no pane had a conversation, which asks tmux nothing.
    fn tmux_answered(&mut self) {
        self.no_tmux = false;
    }

    fn worked(
        &mut self,
        view: InboxView,
        at: Duration,
        worked: Option<(Vec<crate::inbox::Session>, Option<String>)>,
    ) -> Option<(&'static str, String)> {
        self.from = Some(view);
        let Some((list, left_out)) = worked else {
            self.redo = Some(at);
            let first = !self.no_tmux;
            self.no_tmux = true;
            return first.then(|| {
                (
                    "inbox.no_tmux",
                    "tmux did not answer list-panes: the report holds its last list".to_owned(),
                )
            });
        };
        (self.list, self.ready, self.listed) = (list, true, true);
        self.redo = left_out.is_some().then_some(at);
        let said = left_out.filter(|_| !self.unwritten);
        self.unwritten = self.redo.is_some();
        said.map(|why| ("inbox.unwritten", why))
    }
}

/// What the inbox thread takes from the local host's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InboxView {
    /// No answer yet since the service started.
    NoAnswer,
    /// Down (from the second miss) or its answer too old: no session is reported.
    Gone,
    /// What of its agent panes the report says, hashed: pane, conversation, state (and window's name when it is reported).
    Panes(u64),
}

fn inbox_view(s: &State, now: Duration, limit: Limit, window: bool) -> InboxView {
    use std::hash::{Hash, Hasher};
    let Some((reply, _)) = &s.last else {
        // one miss before any answer is not yet down
        return if s.down.is_some() {
            InboxView::Gone
        } else {
            InboxView::NoAnswer
        };
    };
    if s.down.is_some() || !s.is_current(now, limit) {
        return InboxView::Gone;
    }
    let mut h = std::hash::DefaultHasher::new();
    for p in &reply.panes {
        if let Some((agent, conv)) = crate::inbox::agent_of(p) {
            (p.pane_id, agent, conv, &p.state).hash(&mut h);
            if window {
                p.window_name.hash(&mut h);
            }
        }
    }
    InboxView::Panes(h.finish())
}

/// The inbox's report of this machine's sessions (docs/inbox.md, section 1; inbox.rs). The sessions are worked out again only when the
/// local host's agent panes change (inbox_view); while the host is down or its answer too old (or its tmux is gone) the report says no
/// session, so the server keeps none that may have ended; before its first answer nothing goes. A rid file that cannot be read: no report at all (an id must never be made twice for one conversation).
fn keep_inbox(
    config: &Config,
    inbox: &daneel_core::config::Inbox,
    hosts: &[&Host],
    states: &[Mutex<State>],
    shared: &Mutex<crate::inbox::Shared>,
    log: &Log,
) {
    let warn = |what: &str, why: String| {
        lock(log).event(Level::Warn, what, &[("error", Value::Str(why))]);
    };
    let (Some(here), Some(name)) = (hosts.iter().position(|h| h.local), &config.self_name) else {
        warn("inbox.no_local_host", "no host is this machine".to_owned());
        return;
    };
    if let Some(why) = crate::inbox::folder_problem() {
        warn("inbox.folder_too_long", why);
        return;
    }
    let Some(path) = crate::inbox::rids_path() else {
        warn(
            "inbox.no_rids",
            "neither XDG_STATE_HOME nor HOME is set".to_owned(),
        );
        return;
    };
    let mut rids = match crate::inbox::Rids::load(path) {
        Ok(r) => r,
        Err(e) => {
            warn("inbox.no_rids", e.to_string());
            return;
        }
    };
    let mut seen = Vec::new();
    let mut schedule = crate::inbox::Schedule::default();
    let mut state = InboxLoop::default();
    let mut what = String::new();
    let mut last_held: Option<&'static str> = None;
    let limit = age_limit(config);
    let hold = i64::try_from(limit.answer.as_secs()).unwrap_or(i64::MAX);
    loop {
        // to the next whole second: a tick's own work does not push the boundary's second past
        let into = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        std::thread::sleep(Duration::from_nanos(u64::from(
            1_000_000_000 - into.min(999_999_999),
        )));
        let now = unix_now();
        let (view, want, reply) = {
            let held = lock(&states[here]);
            let view = inbox_view(&held, since_boot(), limit, inbox.report_window);
            // the boot clock: a step of the wall clock (NTP after a resume) neither ends the sessions at once nor holds them back
            let boot = i64::try_from(since_boot().as_secs()).unwrap_or(i64::MAX);
            let want = state.wants(boot, view, held.last.as_ref().map(|(_, at)| *at), hold);
            let reply = (want == Want::Work)
                .then(|| held.last.as_ref().map(|(r, at)| (r.clone(), *at)))
                .flatten();
            (view, want, reply)
        };
        let mut changed = false;
        match (want, reply) {
            (Want::Gone, _) => {
                state.gone();
                changed = true;
            }
            (Want::Work, Some((reply, at))) => {
                // no tmux call while no pane has a conversation
                let any = reply
                    .panes
                    .iter()
                    .any(|p| crate::inbox::agent_of(p).is_some());
                let carried = if any {
                    let c = crate::inbox::carried(config);
                    if c.is_some() {
                        state.tmux_answered();
                    }
                    c
                } else {
                    Some(Vec::new())
                };
                let worked = carried.map(|carried| {
                    let (sessions, set, left_out) = crate::inbox::sessions(
                        inbox,
                        &reply,
                        &carried,
                        &mut rids,
                        &mut seen,
                        now,
                        &mut crate::inbox::mint,
                    );
                    for (pane_id, rid) in set {
                        crate::inbox::set_rid(config, pane_id, &rid);
                    }
                    (sessions, left_out)
                });
                if let Some((what, why)) = state.worked(view, at, worked) {
                    warn(what, why);
                }
                changed = true;
            }
            _ => {}
        }
        // what the report says, again only when its list or the orders thread's hold changed
        let held = lock(shared).held;
        if changed || held != last_held {
            last_held = held;
            what = crate::inbox::report(name, 0, held, &state.list);
            if changed {
                let (sessions, ready) = state.for_orders();
                let mut sh = lock(shared);
                (sh.sessions, sh.ready) = (sessions, ready);
            }
        }
        if !state.ready {
            continue;
        }
        // again: the work above may have taken the poll's deadline, a set_rid each, and the report must not say an older minute than its own
        let now = unix_now();
        let Some(at) = schedule.tick(now, &what) else {
            continue;
        };
        let (sent, withdrawn) = crate::inbox::post(
            inbox,
            &crate::inbox::report(name, at, last_held, &state.list),
        );
        if !withdrawn.is_empty() {
            lock(shared).withdrawn.extend(withdrawn);
        }
        let why = match &sent {
            crate::inbox::Sent::Refused(code) => {
                format!("the server answered {code}: a token to fix (daneel doctor)")
            }
            crate::inbox::Sent::NoToken => {
                "inbox.token_file holds no token (one printable line)".to_owned()
            }
            crate::inbox::Sent::Failed(why) => why.clone(),
            crate::inbox::Sent::Ok { .. } => String::new(),
        };
        if schedule.done(now, at, what.clone(), &sent) {
            warn("inbox.not_sent", why);
        }
    }
}

/// A host whose machine is off the network is tried no more often than this.
const ASLEEP_RETRY: Duration = Duration::from_secs(120);

fn retry_wait(wait: Duration, asleep: bool) -> Duration {
    if asleep { wait.max(ASLEEP_RETRY) } else { wait }
}

/// The sessions of an answer that work or ask, each pane once (a session group lists it in each session).
fn busy(r: &Reply) -> usize {
    let is = |p: &daneel_proto::Pane| {
        matches!(
            daneel_core::state::believe(p).state,
            Some(AgentState::Working | AgentState::Blocked(_))
        )
    };
    let first = |i: usize, id| !r.panes[..i].iter().any(|q| q.pane_id == id);
    r.panes
        .iter()
        .enumerate()
        .filter(|&(i, p)| is(p) && first(i, p.pane_id))
        .count()
}

/// How old an answer may be and still hold: one poll and its timeout; for a host that fails, plus the longest wait before it is tried again.
#[derive(Clone, Copy)]
struct Limit {
    answer: Duration,
    retry: Duration,
    /// reconnect.parked_recheck_s: how long a parked host's last try holds.
    parked: Duration,
}

impl State {
    fn is_current(&self, now: Duration, limit: Limit) -> bool {
        match (&self.error, &self.last) {
            // its last try is minutes ago on purpose
            (Some((_, at)), _) if self.parked => {
                now.saturating_sub(*at) <= limit.answer + limit.parked
            }
            (Some((_, at)), _) if self.asleep.is_some() => {
                now.saturating_sub(*at) <= limit.answer + limit.retry.max(ASLEEP_RETRY)
            }
            // Retried at ever longer intervals.
            (Some((_, at)), _) => now.saturating_sub(*at) <= limit.answer + limit.retry,
            (None, Some((_, at))) => now.saturating_sub(*at) <= limit.answer,
            (None, None) => false,
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A poisoned lock means another thread panicked between two plain assignments: the data is still whole.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

type Log = Mutex<Logger<std::io::Stderr>>;

/// A thread of the service. Each has work that nothing else does (a host nobody would watch, a bar nobody would draw), so without one the service
/// ends and says why; systemd starts it again (Restart=on-failure, five times in a minute: a shortage that lasts leaves it failed, and the bar says
/// that daneel is not running). It exits here: a return from inside the scope waits for the threads that run, for good.
fn start<'s, T: Send + 's>(
    s: &'s std::thread::Scope<'s, '_>,
    log: &Log,
    what: &str,
    f: impl FnOnce() -> T + Send + 's,
) {
    if let Err(e) = std::thread::Builder::new().spawn_scoped(s, f) {
        lock(log).event(
            Level::Error,
            "client.no_thread",
            &[
                ("for", Value::Str(what.to_owned())),
                ("error", Value::Str(e.to_string())),
            ],
        );
        #[expect(clippy::exit, reason = "a return waits for the threads that never end")]
        std::process::exit(1);
    }
}

/// Runs until the process is killed.
/// `running`: one JSON line of what it runs, key by key (`config diff`), answered to a bare `config` line. `settings`: where `config` came from,
/// a directory or one file, for what is read again (ask_text.rs).
pub fn serve(
    config: &Config,
    settings: &Path,
    runtime: &Path,
    running: &str,
) -> Result<std::convert::Infallible, Error> {
    // A reload restarts the process (`client reload`), so the theme is installed once, before anything is drawn.
    crate::install_theme(&config.theme);
    // the language before the first bar and toast (audit: they were built before bar::show decided it); English until tmux answers
    crate::lang::service(config);
    let hosts: Vec<&Host> = config.enabled_hosts().collect();
    if hosts.is_empty() {
        return Err(Error::new(
            Code::NoHosts,
            "the configuration has no enabled hosts",
        ));
    }
    let agents = Agents::new(config, Role::Ctl, Some(runtime));
    let ask_text = crate::ask_text::AskText::new(settings);
    let (listener, _lock) = listen(runtime)?;
    let log: Log = Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client"));
    let states: Vec<Mutex<State>> = hosts
        .iter()
        .map(|h| {
            Mutex::new(State {
                alias: h.alias.clone(),
                ..State::default()
            })
        })
        .collect();
    lock(&log).event(
        Level::Info,
        "client.start",
        &[("hosts", Value::Int(hosts.len() as i64))],
    );
    let removed = crate::group::path_from(|k| std::env::var_os(k))
        .as_deref()
        .and_then(Path::parent)
        .map_or(0, remove_old_layout_locks);
    if removed > 0 {
        lock(&log).event(
            Level::Info,
            "layout.locks.removed",
            &[("count", Value::Int(removed as i64))],
        );
    }
    let changed = Changed::default();
    let toasting = Toasting {
        start: Instant::now(),
        queue: Mutex::new((
            crate::toast::Toasts::with(config.bar.toast_ms.map(u64::from)),
            Vec::new(),
        )),
        news: Mutex::new(Vec::new()),
        missed: Mutex::new(crate::missed::List::default()),
        ended: Mutex::new(crate::ended::List::new(unix_now())),
        started: unix_now(),
        silent: Mutex::new(Vec::new()),
        cut: Mutex::default(),
        next_at: Mutex::new(String::new()),
        usage: Mutex::default(),
        asks: Mutex::new(
            crate::asks::Inbox::load(
                crate::terminal::state_path(crate::asks::FILE),
                &hosts.iter().map(|h| h.name.as_str()).collect::<Vec<_>>(),
            )
            .with_private(
                config.asks_private_groups.clone(),
                crate::terminal::state_path(crate::private::FILE),
            ),
        ),
        asks_written: Mutex::default(),
        private_written: Mutex::default(),
        roles: Mutex::new({
            let mut r = crate::roles::Roles::load(
                crate::terminal::state_path(crate::roles::FILE),
                unix_now(),
            )
            .with_hosts(hosts.len());
            r.settle_all(&config.roles);
            r
        }),
        roles_written: Mutex::default(),
        roles_shown: Mutex::default(),
        roles_writing: Mutex::default(),
        roles_read: Mutex::default(),
        roles_retry: Mutex::default(),
        remote: Mutex::new(None),
    };
    // the prompt hook's texts, from this configuration (a role taken out of it is told no more)
    if let Some(f) = crate::terminal::state_path(crate::roles::TEXTS_FILE)
        && let Err(e) = crate::asks::write_whole(&f, &crate::roles::texts(&config.roles))
    {
        lock(&log).event(
            Level::Warn,
            "roles.texts_failed",
            &[("error", Value::Str(format!("{:?}", e.kind())))],
        );
    }
    // a restart in place whose service ended between its TERM and its end (a deploy, a reload, a crash): its pane is said, never its conversation
    if let Some((_, Some(left))) = crate::restart::stopped_now()
        && left.stage.is_none()
    {
        lock(&log).event(
            Level::Warn,
            "restart.left",
            &[
                ("host", Value::Str(left.host)),
                ("pane", Value::Int(i64::from(left.pane))),
                ("at", Value::Int(left.at)),
            ],
        );
    }
    let aside = lock(&toasting.roles).set_aside();
    match aside {
        Some(Ok(to)) => lock(&log).event(
            Level::Warn,
            "roles.bad_file",
            &[("kept", Value::Str(to.display().to_string()))],
        ),
        Some(Err(e)) => lock(&log).event(
            Level::Warn,
            "roles.bad_file",
            &[("error", Value::Str(e)), ("kept", Value::Bool(false))],
        ),
        None => {}
    }
    let aside = lock(&toasting.asks).marks.set_aside();
    match aside {
        Some(Ok(to)) => lock(&log).event(
            Level::Warn,
            "private.bad_file",
            &[("kept", Value::Str(to.display().to_string()))],
        ),
        Some(Err(e)) => lock(&log).event(
            Level::Warn,
            "private.bad_file",
            &[("error", Value::Str(e)), ("kept", Value::Bool(false))],
        ),
        None => {}
    }
    let restored = lock(&toasting.asks).open().len();
    if restored > 0 {
        lock(&log).event(
            Level::Info,
            "ask.restored",
            &[("open", Value::Int(restored as i64))],
        );
    }
    // the notification's, and the bar's
    let (leaving, bar_leaving) = (
        crate::desktop::Leaving::default(),
        crate::desktop::Leaving::default(),
    );
    let shared = Mutex::new(crate::inbox::Shared::default());
    let answering = std::sync::atomic::AtomicUsize::new(0);
    // A peer that goes away in the middle is its own problem.
    let one = |peer| {
        drop(answer(
            peer, config, running, &hosts, &states, &changed, &toasting, &log,
        ))
    };
    std::thread::scope(|s| {
        if (config.notify.desktop || config.tmux_push)
            && let Ok(mut signals) = daneel_sys::catch_unless_ignored(&[
                daneel_sys::SIGTERM,
                daneel_sys::SIGINT,
                daneel_sys::SIGHUP,
            ])
        {
            // the stop (systemd's SIGTERM too): the notification on the screen is closed before the process ends, in two seconds at most, and
            // then the bar's line, in two more: what that leaves counts from the end of the process
            let (leaving, bar_leaving) = (&leaving, &bar_leaving);
            start(s, &log, "stop", move || {
                let mut b = [0u8; 1];
                while matches!(std::io::Read::read(&mut signals, &mut b), Err(e) if e.kind() == std::io::ErrorKind::Interrupted)
                {
                }
                if config.notify.desktop {
                    crate::desktop::close_on_exit(runtime, leaving);
                }
                if config.tmux_push {
                    let _held = bar_leaving.leave(bar::DEADLINE);
                    bar::leave(config);
                }
                #[expect(
                    clippy::exit,
                    reason = "it is asked to end, and what is on the screen is closed"
                )]
                std::process::exit(0);
            });
        }
        if config.tmux_push {
            // Apart from everything else: a frozen tmux server holds up only this.
            start(s, &log, "bar", || {
                keep_bar(
                    config,
                    &hosts,
                    &states,
                    (&changed, &shared),
                    &log,
                    &toasting,
                    &bar_leaving,
                )
            });
        }
        if config.notify.desktop {
            // notify-send and busctl wait on D-Bus: apart from the bar too
            start(s, &log, "notify", || {
                keep_notify(
                    config,
                    &hosts,
                    &states,
                    (runtime, &leaving),
                    &log,
                    &toasting,
                    &changed,
                )
            });
        }
        if let Some(inbox) = &config.inbox {
            // curl to the owner's server: apart from everything else (docs/inbox.md); with inbox.url unset none of it exists. The report
            // keeps its minute; the long poll for orders waits up to 40 s: a thread each.
            start(s, &log, "inbox", || {
                keep_inbox(config, inbox, &hosts, &states, &shared, &log);
                // it stops only on a trouble it said: the orders thread would wait for sessions for ever
                lock(&shared).report_stopped = true;
            });
            start(s, &log, "orders", || {
                keep_orders(config, inbox, &shared, &changed, &log)
            });
        }
        if hosts.iter().any(|h| h.local) {
            // the transcripts of this machine's sessions: a first read can be gigabytes, apart from everything else
            start(s, &log, "usage", || {
                crate::usage::keep(&toasting.usage, &log)
            });
        }
        if hosts.iter().any(|h| !h.local) {
            // the other machines' use: their agents asked a minute apart, apart from the polls (usage.rs)
            start(s, &log, "usage of others", || {
                crate::usage::ask_others(
                    &hosts,
                    |i| offers_usage(&lock(&states[i]), since_boot(), age_limit(config)),
                    |h| {
                        let i = hosts.iter().position(|x| std::ptr::eq(*x, h));
                        let state = i.map(|i| &states[i]);
                        // usage2 where the agent lists it and that agent has not refused it (a wrapper of the person's that lets only
                        // the verbs it knows through): a refusal is remembered by the agent's version, and usage is asked at once
                        let (two, version) = state.map_or((false, None), |s| {
                            let s = lock(s);
                            let agent = s.last.as_ref().map(|(r, _)| &r.agent);
                            let version = agent.map(|a| a.version.clone());
                            let two = agent.is_some_and(|a| a.can("usage2"))
                                && (s.usage2_refused.is_none() || s.usage2_refused != version);
                            (two, version)
                        });
                        let mut a = agents.ask(h, if two { "usage2" } else { "usage" });
                        // refused by the agent (ERR), or by a wrapper of the person's that answers otherwise (exit 1, 126, 127; third
                        // audit): the verb was listed by this very agent, so any of those is the verb's, not the host's
                        let refused = two
                            && matches!(&a, Err(e) if matches!(e.code, Code::AgentError | Code::AgentProtocol | Code::AgentMissing));
                        if refused {
                            a = agents.ask(h, "usage");
                        }
                        if let Some(s) = state {
                            let mut s = lock(s);
                            if refused {
                                s.usage2_refused = version;
                            }
                            match &a {
                                // an answer says the limits, or that there are none fresh
                                Ok(r) => s.limits = r.limits.clone().map(|l| (l, unix_now())),
                                Err(_) if refused => s.limits = None,
                                // any other failure leaves what came last to age out (FAR_KEEP)
                                Err(_) => {}
                            }
                        }
                        a
                    },
                    &toasting.usage,
                    &log,
                )
            });
        }
        for (at, (host, state)) in hosts.iter().zip(&states).enumerate() {
            let (agents, log, changed, toasting) = (&agents, &log, &changed, &toasting);
            let ask_text = &ask_text;
            start(s, log, &host.name, move || {
                watch(
                    config,
                    (agents, ask_text),
                    (at, host),
                    state,
                    changed,
                    log,
                    toasting,
                )
            });
        }
        accept_loop(s, &listener, &answering, &one)
    })
}

/// At most this many peers answered at once, each on a thread of its own; past it the loop answers the next one itself, as it did every one
/// before (a flood of peers costs threads only this far).
const ANSWERING_MOST: usize = 16;

/// The service's accept loop: each peer answered by `answer` on a thread of its own, so that one peer's slowness is its own: one that drips
/// its request held the only loop for REQUEST_TIME, one whose answer waits (a frozen tmux under a verb) for as long, and every other client
/// with a limit of PEER_TIMEOUT failed meanwhile with "Resource temporarily unavailable (os error 11)", its read's SO_RCVTIMEO (measured:
/// the suites' reds of 1 Jan on busy builders, and one_slow_peer_holds_up_no_other red on the serial loop after 502 ms). The answers were
/// already safe beside the hosts' threads (their state and the roles under locks, RESTARTING an atomic). A panic in an answer ends only its
/// thread in a test build (the scope is never joined); a release aborts on it, as it did before.
fn accept_loop<'s, A: Fn(UnixStream) + Sync>(
    s: &'s std::thread::Scope<'s, '_>,
    listener: &UnixListener,
    answering: &'s std::sync::atomic::AtomicUsize,
    answer: &'s A,
) -> ! {
    // a count and no data behind it: Relaxed; only this loop raises it
    use std::sync::atomic::Ordering::Relaxed;
    loop {
        match listener.accept() {
            Ok((peer, _)) => {
                if answering.load(Relaxed) >= ANSWERING_MOST {
                    answer(peer);
                    continue;
                }
                answering.fetch_add(1, Relaxed);
                let spawned = std::thread::Builder::new()
                    .name("answer".into())
                    .spawn_scoped(s, move || {
                        answer(peer);
                        answering.fetch_sub(1, Relaxed);
                    });
                // no thread (out of them for now): that peer is closed unanswered, as a busy one was refused by its own timeout
                if spawned.is_err() {
                    answering.fetch_sub(1, Relaxed);
                }
            }
            // Out of descriptors, most likely: accept would fail again at once.
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}

/// Other machines' sessions for the bar's pills (remote.rs), in the hosts' order and each machine's: the panes of an agent (a row of the panel
/// without panel.show_shells, ended or not) of every enabled machine but this one, as `bar.remote.show` and `bar.remote.hosts` say. One
/// rule for "not reached" and counted (P1's audit, LOW 3): a machine whose answer is still counted (`is_current`) is reached, its marks as
/// they are; past that its pills stay with their last state, dim.
/// `shown`: what a remote pill's menu set since the start (`remote_now`), over the configuration's.
fn remote_sessions(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    shown: Option<&RemoteShown>,
) -> Vec<crate::remote::Session> {
    let mut out = Vec::new();
    let (show, chosen) = match shown {
        Some(s) => (s.show, &s.hosts),
        None => (config.bar_remote.show, &config.bar_remote.hosts),
    };
    if show == "off" {
        return out;
    }
    let (now, limit, at) = (since_boot(), age_limit(config), unix_now());
    for (h, s) in hosts.iter().zip(states) {
        if h.local || (show == "chosen" && !chosen.contains(&h.name)) {
            continue;
        }
        let s = lock(s);
        let Some((r, _)) = &s.last else { continue };
        let Some(server) = &r.server else { continue };
        let reached = s.is_current(now, limit);
        let snoozed = held(r, &s.snoozed, at);
        let server = format!("{}-{}", server.pid, server.start_time);
        for (i, p) in r.panes.iter().enumerate() {
            let shown = daneel_core::state::believe(p);
            if !shown.listed() || r.panes[..i].iter().any(|q| q.pane_id == p.pane_id) {
                continue;
            }
            let group = p
                .group
                .as_deref()
                .filter(|g| crate::group::name_ok(g) && !g.contains(['␞', '␟']));
            out.push(crate::remote::Session {
                host: h.name.clone(),
                server: server.clone(),
                pane: p.pane_id,
                group: group.map(str::to_owned),
                name: crate::remote::pushed_name(&p.window_name),
                mark: crate::remote::mark(
                    shown.state,
                    snoozed.iter().any(|z| z.0 == p.pane_id),
                    reached,
                ),
                urgent: crate::remote::urgent(shown.state, reached),
                reached,
            });
        }
    }
    out
}

/// Keeps the line in the local tmux server: at once when it changes, and renewed before its time is up. Made anew each time, since it depends on the time.
fn keep_bar(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    (changed, shared): (&Changed, &Mutex<crate::inbox::Shared>),
    log: &Log,
    toasting: &Toasting,
    leaving: &crate::desktop::Leaving,
) -> std::convert::Infallible {
    let mut shown: Option<(String, status::Bar)> = None;
    let mut renewed = Instant::now();
    let mut up = None;
    let reveal = config.bar.motion == daneel_core::config::Motion::Full;
    // what the bar has of the toasts, and whether a held client waits for one (no hook says when a hold ends: look again)
    let mut toasted = String::new();
    // board 24, "count goes up": that digit bold for 600 ms (ui.motion full and reduced; nothing in off); what the counts were
    let bold_for = Duration::from_millis(600);
    let mut counted: Option<[usize; 4]> = None;
    let mut bold_until: [Option<Instant>; 4] = [None; 4];
    // board 24's pulse of this machine's tabs (pulse.rs), and what DANEEL_PULSE has: once empty at the start, as a service before may have
    // left one
    let mut pulses = crate::pulse::Pulses::default();
    let mut pulsed: Option<String> = None;
    // what DANEEL_DOUBT has (`doubted_now`): pushed when it changes, and once at the start, empty, as a service before may have left one
    let mut doubted: Option<String> = None;
    // the theme the bar is in (lib.rs install_bar_theme), which a bar loaded again may change: `show` says it each time
    let mut theme = bar::theme(config);
    crate::install_theme(&config.theme.preset(theme));
    // what the toasts were told of @daneel_key_next_at, and what the last frame read
    let (mut next_at, mut told_next) = (String::new(), String::new());
    // when tmux was last asked who looks at which view tab (see_views)
    let mut looked: Option<Instant> = None;
    let mut order_toasts = crate::inbox::OrderToasts::default();
    // what of tmux's one list the bar's values may take (bar::ARGV_MAX), and what was last cut to fit it
    let room = bar::room(config);
    let mut cut = status::Cut::default();
    let mut toast_cut = false;
    // other machines' sessions on the bar (remote.rs): what was pushed of them
    let mut remote = crate::remote::Pushed::default();
    loop {
        let news = std::mem::take(&mut *lock(&toasting.news));
        let fetched = if news.is_empty() {
            None
        } else {
            tell_news(config, toasting, &news)
        };
        see_views(config, hosts, toasting, fetched, &mut looked);
        let orders = lock(shared).orders.clone();
        let unix = u64::try_from(unix_now()).unwrap_or(0);
        let (orders, expires_in) = crate::inbox::live(orders, unix);
        // not before this machine's panes are known (or there is no such host): the toast names one
        if (!hosts.iter().any(|h| h.local) || local_windows(hosts, states, config).is_some())
            && let Some(o) = order_toasts.due(
                toasting.ms(),
                unix,
                || heard(&toasting.queue, || bar::clients(config)),
                &orders,
            )
        {
            let pane = o
                .conversation
                .as_deref()
                .and_then(|c| local_pane(hosts, states, config, c));
            let t = order_toast(o, pane.as_deref());
            lock(&toasting.queue).0.push(toasting.ms(), None, &t);
        }
        let ms = toasting.ms();
        let (toasts, recheck) = {
            let mut q = lock(&toasting.queue);
            let clients: Vec<(u32, bool)> =
                q.1.iter()
                    .filter(|c| c.shows)
                    .map(|c| (c.pid, c.held))
                    .collect();
            q.0.tick(ms, &clients);
            (
                q.0.render(ms, reveal),
                q.0.pending() && q.1.iter().any(|c| c.held && c.shows),
            )
        };
        let mut now = status_now(config, hosts, states, orders.len(), Some(room));
        if now.1.cut != cut {
            // logged when a cut starts and when it ends, not on each change of its numbers at the edge (doctor and ls have those)
            if now.1.cut.any() != cut.any() {
                let c = now.1.cut;
                let n = |n: usize| Value::Int(i64::try_from(n).unwrap_or(i64::MAX));
                let (level, ev) = if c.any() {
                    (Level::Warn, "bar.cut")
                } else {
                    (Level::Info, "bar.whole")
                };
                lock(log).event(
                    level,
                    ev,
                    &[
                        ("status", Value::Bool(c.status)),
                        ("lean", Value::Bool(c.lean)),
                        ("aliases", n(c.aliases)),
                        ("snoozed", n(c.snoozed)),
                        ("hosts", n(c.hosts)),
                    ],
                );
            }
            cut = now.1.cut;
            *lock(&toasting.cut) = cut;
        }
        let ticking = now.1.ticking;
        let at = Instant::now();
        if config.bar.motion != daneel_core::config::Motion::Off {
            rose(&mut bold_until, counted, now.1.total, at, bold_for);
        }
        counted = Some(now.1.total);
        let bold = bold_at(&bold_until, at);
        if bold.contains(&true) {
            let t = now.1.total;
            let c = daneel_core::state::Counts {
                blocked: t[0],
                error: t[1],
                done: t[2],
                working: t[3],
                ..Default::default()
            };
            now.1.counts = status::counts(c, config.bar.counts_fixed, bold);
        }
        // No poll of their own: the rows the hosts already answered with. A records' change lays out (15 to 27 ms, measured by the plan on
        // 3.8a; about 19 with 40 pills, remote.rs V_MAX); a name or a mark alone is drawn again, by `show` where it runs now anyway (73 to
        // 90 M instructions a redraw, at most once a poll). A push that failed is pushed whole at the next wake.
        let renewing = renewed.elapsed() >= bar::RENEW;
        let showing = shown.as_ref() != Some(&now) || renewing;
        // renewed as `show`'s values are: a new server or a bar off and on has none of them (remote.rs `renew`)
        if renewing {
            remote.renew();
        }
        let far = remote.change(&remote_sessions(
            config,
            hosts,
            states,
            lock(&toasting.remote).as_ref(),
        ));
        if !far.commands.is_empty() && !bar::remote(config, &far, !showing) {
            remote = crate::remote::Pushed::default();
        }
        if showing {
            renewed = Instant::now();
            let clients = leaving.unless(None, || {
                bar::show(config, now.0.trim_end(), &now.1, &toasts, &mut next_at)
            });
            if next_at != told_next {
                told_next.clone_from(&next_at);
                lock(&toasting.next_at).clone_from(&next_at);
            }
            let ok = clients.is_some();
            if let Some((c, now_in, sent)) = clients {
                if now_in != theme {
                    theme = now_in;
                    crate::install_theme(&config.theme.preset(theme));
                    shown = None;
                    continue;
                }
                lock(&toasting.queue).1 = c;
                // else they go alone, below
                if sent {
                    toasted.clone_from(&toasts);
                }
            }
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
        if shown.is_some() && toasts != toasted {
            if let Some((c, cut)) = bar::toast(config, &toasts) {
                // once when it starts: a toast for each of very many clients
                if cut && !toast_cut {
                    let n = Value::Int(i64::try_from(toasts.len()).unwrap_or(i64::MAX));
                    lock(log).event(Level::Warn, "bar.toast_cut", &[("bytes", n)]);
                }
                toast_cut = cut;
                lock(&toasting.queue).1 = c;
                toasted = toasts;
            }
        } else if shown.is_some()
            && recheck
            && let Some(c) = bar::clients(config)
        {
            // a held slot: only whether it opened, nothing drawn (audit D3 M3)
            lock(&toasting.queue).1 = c;
        }
        let pms = toasting.ms();
        // no answer of this machine that holds (the start, a resume): what its windows were is kept, so that what was so does not pulse
        match local_windows(hosts, states, config) {
            Some(w) if config.bar.motion == daneel_core::config::Motion::Full => {
                pulses.see(pms, &w)
            }
            _ => pulses.expire(pms),
        };
        let p = pulses.render();
        if shown.is_some()
            && pulsed.as_deref() != Some(p.as_str())
            && let Some(c) = bar::pulse(config, &p)
        {
            lock(&toasting.queue).1 = c;
            pulsed = Some(p);
        }
        if shown.is_some()
            && let d = doubted_now(hosts, states, config)
            && doubted.as_deref() != Some(d.as_str())
            && let Some(c) = bar::doubt(config, &d)
        {
            lock(&toasting.queue).1 = c;
            doubted = Some(d);
        }
        let mut wait = bar::RENEW.saturating_sub(renewed.elapsed());
        if let Some(d) = pulses.deadline() {
            wait = wait.min(Duration::from_millis(d.saturating_sub(toasting.ms())));
        }
        let ms = toasting.ms();
        if let Some(d) = lock(&toasting.queue).0.deadline(ms, reveal) {
            wait = wait.min(Duration::from_millis(d.saturating_sub(toasting.ms())));
        }
        if recheck {
            wait = wait.min(Duration::from_millis(300));
        }
        if let Some(d) = expires_in {
            wait = wait.min(d);
        }
        for u in bold_until.iter().flatten() {
            if *u > at {
                wait = wait.min(u.saturating_duration_since(Instant::now()));
            }
        }
        // the chip of a host that is down ticks (`◐ m:ss`), and the green of one that is back ends: wake for each, and at no other time
        if config.bar.motion != daneel_core::config::Motion::Off {
            let stale_after = crate::Stale::of(config).after;
            let unix_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as i64);
            for s in states {
                let s = lock(s);
                // as status::ticks: a host that answered lately and that a retry may bring back (not each host down, audit D3d)
                let ticks = ticking
                    && s.misses >= 2
                    && s.asleep.is_none()
                    && s.error.as_ref().is_some_and(|(e, _)| !e.needs_person())
                    && s.last
                        .as_ref()
                        .is_some_and(|(_, at)| since_boot().saturating_sub(*at) < stale_after);
                if let (Some(d), true) = (s.down, ticks) {
                    let step = DOWN_TICK_S * 1000;
                    let next = d * 1000 + ((unix_ms - d * 1000).max(0) / step + 1) * step;
                    wait = wait.min(Duration::from_millis((next - unix_ms).max(1) as u64));
                }
                if let Some(b) = s.back
                    && b.elapsed() < BACK_TINT
                {
                    wait = wait.min(BACK_TINT.saturating_sub(b.elapsed()));
                }
            }
        }
        if shown.is_some() {
            changed.wait(wait);
        } else {
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

/// Board 47: the desktop's notification of what waits (the rules are daneel-infra's notify), looked at every second: notify.delay_s is in
/// seconds, and the engine's work is a pass over the panes.
fn keep_notify(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    (runtime, leaving): (&Path, &crate::desktop::Leaving),
    log: &Log,
    toasting: &Toasting,
    changed: &Changed,
) -> std::convert::Infallible {
    use daneel_infra::notify::{Engine, Input, Kind, Settings};
    let n = config.notify;
    let kinds = |bits: u8| {
        [Kind::Asks, Kind::Error, Kind::Done]
            .into_iter()
            .enumerate()
            .filter(|(i, _)| bits & 1 << i != 0)
            .map(|(_, k)| k)
            .collect()
    };
    let settings = Settings {
        on: kinds(n.on),
        delay_s: i64::from(n.delay_s),
        quiet: n.quiet,
        quiet_allow: kinds(n.quiet_allow),
        group_s: i64::from(n.group_s),
        done_group_s: i64::from(n.done_group_s),
    };
    let mut desktop = crate::desktop::Desktop::open(runtime, config.snooze_minutes);
    let mut engine = Engine::default();
    engine.adopt(desktop.shown.clone(), desktop.id.is_some());
    // what was told: the engine keeps each until its host answered (`unanswered`), so a clean start waits for no host
    engine.adopt_told(
        std::mem::take(&mut desktop.told)
            .into_iter()
            .map(|(k, kind)| {
                let host = crate::missed::parse_key(&k).map_or("", |p| p.0).to_owned();
                (host, k, kind)
            })
            .collect(),
    );
    // not before every host was asked once, where a service before left one shown: an empty start would close it, and send it again
    // (lab test)
    while desktop.id.is_some()
        && !states.iter().all(|s| {
            let s = lock(s);
            s.last.is_some() || s.error.is_some()
        })
    {
        std::thread::sleep(Duration::from_millis(200));
    }
    // tmux clients of popups that are still open: reaped when they end (a dropped Child is a zombie once its popup closes)
    let mut popups: Vec<std::process::Child> = Vec::new();
    loop {
        if !popups.is_empty() {
            popups.retain_mut(|c| matches!(c.try_wait(), Ok(None)));
        }
        for (p, keys) in desktop.pressed() {
            let said = pressed_in(
                config,
                hosts,
                states,
                toasting,
                changed,
                (p, &keys),
                &mut popups,
            );
            lock(log).event(
                Level::Info,
                "notify.pressed",
                &[("button", Value::from(said.as_str()))],
            );
        }
        let unix = unix_now();
        let minute = ((unix + crate::clock::utc_offset_cached()).rem_euclid(86_400) / 60) as u16;
        tell_silent(&settings, minute, states, toasting, leaving, log);
        // the hosts not answered since the start, by name, as the keys have it
        let unanswered: Vec<String> = hosts
            .iter()
            .zip(states)
            .filter(|(_, s)| lock(s).last.is_none())
            .map(|(h, _)| h.name.clone())
            .collect();
        // nothing waits, nothing is shown or remembered: tmux is not asked (audit: a list-clients each second for nothing)
        let waits = anything_waits(states);
        if !waits && engine.at_rest(&unanswered) {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        // nothing waits (an ended agent's ask kept, or a notification to close): nothing can be sent, so who is there is not asked either
        let clients = if waits {
            crate::bar::presence(config).unwrap_or_default()
        } else {
            Vec::new()
        };
        // ANSWER d5e-which-machine: a client attached, and its terminal not focused or used within notify.away_s
        let away = clients
            .iter()
            .any(|&(focused, at)| !focused || unix - at < i64::from(n.away_s));
        let typing = clients
            .iter()
            .any(|&(focused, at)| focused && unix - at < i64::from(n.delay_s));
        let (items, stale) = waiting(config, hosts, states, unix, typing);
        let input = Input {
            items: &items,
            stale: &stale,
            unanswered: &unanswered,
            now: since_boot().as_secs() as i64,
            minute,
            away,
        };
        if let Some(a) = engine.step(&input, &settings) {
            let keys = engine.pending_keys();
            let ask = keys.len() == 1
                && items
                    .iter()
                    .any(|i| i.key == keys[0] && i.kind == Kind::Asks);
            let (level, ev, v) = match leaving.unless(crate::desktop::Done::Nothing, || {
                desktop.apply(&a, &keys, ask)
            }) {
                crate::desktop::Done::Shown(id) => {
                    // what the person was told of now, or of as another kind (asks → error): one entry a pane, the newer one on top
                    let told = engine.applied();
                    let fresh = told
                        .iter()
                        .filter_map(|k| items.iter().find(|i| i.key == *k));
                    let fresh: Vec<_> = fresh
                        .filter_map(|i| entry_of_item(i, unix))
                        .filter(|e| {
                            let at = hosts.iter().position(|h| h.name == e.host);
                            !at.is_some_and(|at| {
                                let s = lock(&states[at]);
                                crate::missed::List::over(e, s.last.as_ref().map(|l| &l.0))
                            })
                        })
                        .collect();
                    let mut missed = lock(&toasting.missed);
                    for e in fresh {
                        missed.add(e);
                    }
                    drop(missed);
                    (Level::Info, "notify.shown", Value::Int(i64::from(id)))
                }
                crate::desktop::Done::Closed(id) => {
                    engine.applied();
                    (Level::Info, "notify.closed", Value::Int(i64::from(id)))
                }
                crate::desktop::Done::Nothing => (Level::Debug, "notify.held", Value::Null),
                crate::desktop::Done::Failed(why) => {
                    (Level::Warn, "notify.failed", Value::from(why.as_str()))
                }
            };
            lock(log).event(level, ev, &[("id", v)]);
        }
        if let Some(told) = engine.told_changed() {
            desktop.keep_told(&told);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Silent {
    Drop,
    Wait,
    Send,
}

/// What becomes of the alarms of hosts that went silent: notify.on empty sends nothing to the desktop, these included (decided 25 Dec: the
/// key said nothing of them); away does not hold them, a session working on a host that went silent is told wherever the person is; quiet
/// hours hold them.
fn silent_told(settings: &daneel_infra::notify::Settings, minute: u16) -> Silent {
    if settings.on.is_empty() {
        Silent::Drop
    } else if settings.quiet_at(minute) {
        Silent::Wait
    } else {
        Silent::Send
    }
}

/// A host that went silent while sessions worked: a notification of its own, without buttons, at once; in quiet hours when they end, if
/// it is still silent.
fn tell_silent(
    settings: &daneel_infra::notify::Settings,
    minute: u16,
    states: &[Mutex<State>],
    toasting: &Toasting,
    leaving: &crate::desktop::Leaving,
    log: &Log,
) {
    let due: Vec<(usize, String)> = {
        let mut silent = lock(&toasting.silent);
        if silent.is_empty() {
            return;
        }
        match silent_told(settings, minute) {
            Silent::Drop => {
                silent.clear();
                return;
            }
            Silent::Wait => {
                silent.retain(|(at, _)| lock(&states[*at]).asleep.is_some());
                return;
            }
            Silent::Send => {}
        }
        silent.retain(|(at, _)| lock(&states[*at]).asleep.is_some());
        std::mem::take(&mut *silent)
    };
    for (_, said) in due {
        if let Err(why) = leaving.unless(Ok(()), || crate::desktop::plain(&said)) {
            lock(log).event(
                Level::Warn,
                "notify.failed",
                &[("id", Value::from(why.as_str()))],
            );
        }
    }
}

/// DECISION d5e-buttons: what a button of the desktop notification does, in the service, which knows the clients. The client is the one of this
/// machine that was used last (`own::active_client`). `keys`: what the notification listed; an item that has left (answered, gone, snoozed)
/// since is not acted on. Said for the log: what was done, or why not.
fn pressed_in(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    toasting: &Toasting,
    changed: &Changed,
    (p, keys): (daneel_infra::notify::Pressed, &[String]),
    popups: &mut Vec<std::process::Child>,
) -> String {
    use daneel_infra::notify::Pressed;
    let Some(client) = crate::own::active_client(config) else {
        return "no client".to_owned();
    };
    let wire = parse_bytes(panel_text(config, hosts, states, toasting, false).as_bytes()).ok();
    let Some(panel::Answer::Hosts(rows)) = wire.as_ref().and_then(panel::from_wire) else {
        return "no panel".to_owned();
    };
    let told = |kind, what: &str| crate::own::tell(config, &client, kind, "notify", what);
    let done = match p {
        Pressed::Next => crate::own::next_for(config, &client, &rows).map(|()| "next"),
        Pressed::Panel => crate::own::panel_for(config, &client).map(|open| {
            popups.extend(open);
            "panel"
        }),
        Pressed::Open | Pressed::Snooze => {
            let [key] = keys else {
                return "not one item".to_owned();
            };
            let Some((host, server, pane)) = crate::missed::parse_key(key) else {
                return "no item".to_owned();
            };
            // still waiting and not snoozed: else it has left, and the press does nothing
            let waits = still_waits(&rows, host, server, pane);
            if !waits {
                return "item gone".to_owned();
            }
            if p == Pressed::Open {
                let id = panel::ServerId {
                    pid: i64::from(server.0),
                    start_time: server.1 as i64,
                };
                crate::own::show_for(config, &client, host, id, i64::from(pane)).map(|()| "open")
            } else {
                let line = format!(
                    "{host} {}-{} {pane} {}",
                    server.0, server.1, config.snooze_minutes
                );
                let said = snooze_in(hosts, states, &line);
                changed.notify();
                if said == "ok\n" {
                    Ok("snooze")
                } else {
                    Err(daneel_i18n::client::NO_ASK_SNOOZE.get())
                }
            }
        }
    };
    match done {
        Ok(what) => what.to_owned(),
        Err(why) => {
            told(crate::toast::Kind::Failure, why);
            // the log stays English: the one drawn text here gives its English back
            let snooze = &daneel_i18n::client::NO_ASK_SNOOZE;
            format!(
                "failed: {}",
                if why == snooze.get() { snooze.en } else { why }
            )
        }
    }
}

/// Whether the item is still queued: its host answered with the same server, and the pane waits and is not snoozed.
fn still_waits(rows: &[panel::HostPanes], host: &str, server: (u32, u64), pane: u32) -> bool {
    rows.iter().any(|h| {
        h.name == host
            && h.server
                .is_some_and(|s| (s.pid, s.start_time) == (i64::from(server.0), server.1 as i64))
            && h.panes
                .iter()
                .any(|r| r.pane_id == i64::from(pane) && panel::queued(r))
    })
}

/// Whether any host's last answer has a pane that asks, erred or is done: else the notification thread asks tmux nothing.
fn anything_waits(states: &[Mutex<State>]) -> bool {
    use daneel_core::state::AgentState;
    states.iter().any(|s| {
        lock(s).last.as_ref().is_some_and(|(r, _)| {
            r.panes.iter().any(|p| {
                matches!(
                    daneel_core::state::believe(p).state,
                    Some(AgentState::Blocked(_) | AgentState::Error | AgentState::Done)
                )
            })
        })
    })
}

/// What waits, as the notification engine takes it, and the hosts whose last answer is stale. Each pane once (a session group lists it in
/// each session). `typing`: a focused client of this machine was used within notify.delay_s: an ask or error in this machine's window that
/// a client shows is not sent then (board 47); a done one is not while any client shows its window.
fn waiting(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    unix: i64,
    typing: bool,
) -> (Vec<daneel_infra::notify::Item>, Vec<String>) {
    use daneel_core::state::AgentState;
    use daneel_infra::notify::{Item, Kind};
    let stale_after = crate::Stale::of(config).after;
    let (mut items, mut stale): (Vec<Item>, Vec<String>) = (Vec::new(), Vec::new());
    for (h, s) in hosts.iter().zip(states) {
        let s = lock(s);
        let Some((r, at)) = &s.last else { continue };
        let label = s.alias.clone().unwrap_or_else(|| h.name.clone());
        if since_boot().saturating_sub(*at) >= stale_after {
            stale.push(label.clone());
        }
        let own = config.self_name.as_deref() == Some(h.name.as_str());
        let server = r.server.as_ref().map_or((0, 0), |v| (v.pid, v.start_time));
        let waits = |p: &daneel_proto::Pane| {
            matches!(
                daneel_core::state::believe(p).state,
                Some(AgentState::Blocked(_) | AgentState::Error | AgentState::Done)
            )
        };
        // a session group lists its panes once a session: each once, or it would read like itself (audit B9)
        let once: Vec<&daneel_proto::Pane> = r
            .panes
            .iter()
            .enumerate()
            .filter(|(i, p)| !r.panes[..*i].iter().any(|q| q.pane_id == p.pane_id))
            .map(|(_, p)| p)
            .collect();
        // the panes the text is told apart from: those that wait, and one for each window that has none waiting (a split's quiet pane
        // does not make its window read like another)
        let known: Vec<daneel_core::place::Spot> = once
            .iter()
            .filter(|p| {
                waits(p)
                    || !once.iter().any(|q| q.window_id == p.window_id && waits(q))
                        && once
                            .iter()
                            .find(|q| q.window_id == p.window_id)
                            .is_some_and(|q| q.pane_id == p.pane_id)
            })
            .map(|p| daneel_core::place::Spot {
                label: &label,
                window: i64::from(p.window_index),
                name: &p.window_name,
                session: &p.session,
                pane: i64::from(p.pane_id),
            })
            .collect();
        for p in &r.panes {
            // an ended agent by its last word (Ctrl-Z: a shell in front until fg), for the engine to keep what it told of it
            let b = daneel_core::state::believe(p);
            let ended = b.degree == daneel_core::state::Degree::Ended;
            let kind = match if ended { b.last } else { b.state } {
                Some(AgentState::Blocked(_)) => Kind::Asks,
                Some(AgentState::Error) => Kind::Error,
                Some(AgentState::Done) => Kind::Done,
                _ => continue,
            };
            let apart = daneel_core::place::Spot {
                label: &label,
                window: i64::from(p.window_index),
                name: &p.window_name,
                session: &p.session,
                pane: i64::from(p.pane_id),
            }
            .apart(known.iter().copied());
            let key = crate::missed::item_key(&h.name, server, p.pane_id);
            if items.iter().any(|i| i.key == key) {
                continue;
            }
            let shown = r
                .panes
                .iter()
                .any(|q| q.window_id == p.window_id && q.window_active && q.attached > 0);
            items.push(Item {
                key,
                host: label.clone(),
                window: i64::from(p.window_index),
                session: p.session.clone(),
                pane: i64::from(p.pane_id),
                apart,
                name: p.window_name.clone(),
                kind,
                watched: shown && (kind == Kind::Done || own && typing),
                snoozed: s
                    .snoozed
                    .iter()
                    .any(|z| z.pane == p.pane_id && holds(z, r, unix)),
                ended,
            });
        }
    }
    (items, stale)
}

/// This machine's windows for the pulse: what each tab shows (its active pane's state, as the tab's mark: board 24 "pulses only if what
/// the parent shows changes") and whether a client looks at it, from the last answer of the host that is this machine. `None` while there
/// is none that holds.
fn local_windows(
    hosts: &[&Host],
    states: &[Mutex<State>],
    config: &Config,
) -> Option<Vec<crate::pulse::Window>> {
    let (now, limit) = (since_boot(), age_limit(config));
    let mut out: Option<Vec<crate::pulse::Window>> = None;
    for (h, s) in hosts.iter().zip(states) {
        if !h.local {
            continue;
        }
        let s = lock(s);
        let Some((r, _)) = s.last.as_ref().filter(|_| s.is_current(now, limit)) else {
            continue;
        };
        let out = out.get_or_insert_with(Vec::new);
        for p in &r.panes {
            let kind = if p.pane_active {
                crate::pulse::kind_of(daneel_core::state::believe(p).state)
            } else {
                None
            };
            let shown = p.window_active && p.attached > 0;
            match out.iter_mut().find(|w| w.id == p.window_id) {
                Some(w) => {
                    w.kind = w.kind.or(kind);
                    w.shown |= shown;
                }
                None => out.push(crate::pulse::Window {
                    id: p.window_id,
                    kind,
                    shown,
                }),
            }
        }
    }
    out
}

/// Runs a poll numbered in `State::polls` as it starts: the count is taken before the snapshot, so a wait that begins while it runs has its
/// number already and never takes its answer, which may have been read before the wait began (`pane_wait::step`).
fn numbered<T>(state: &Mutex<State>, poll: impl FnOnce() -> T) -> (u64, T) {
    let n = {
        let mut held = lock(state);
        held.polls += 1;
        held.polls
    };
    (n, poll())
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
    config: &Config,
    (agents, ask_text): (&Agents, &crate::ask_text::AskText),
    (at, host): (usize, &Host),
    state: &Mutex<State>,
    changed: &Changed,
    log: &Log,
    toasting: &Toasting,
) {
    let (interval, reconnect, notify) = (config.poll_interval, config.reconnect, config.notify);
    let files = SshFiles::of(config);
    let mut backoff = Backoff::new(&reconnect);
    let mut resumed = false;
    let mut up = None;
    let mut person: Option<(Code, Instant)> = None;
    let mut poked_try = false;
    // r1b-2c: a retry of the views that wait whose tmux call did not answer is made at the next good answer; and the views shown and then lost
    // while the host answers are looked for every 5 polls (again.rs Retry::Logged; each look one tmux call)
    let mut owed = false;
    let mut looked = Instant::now();
    let files = std::cell::RefCell::new(files);
    let mut seen = crate::state_log::Seen::new(&lock(log));
    // this machine's own tabs only: a group follows its conversation after a restore
    let mut follow = host.local.then(crate::group_follow::Follow::default);
    // Starting the service again is how to make it forget a connection, after a change that only ssh knows about. An `ls` may be using it right now.
    agents.retire(host);
    loop {
        let (start, boot) = (Instant::now(), since_boot());
        // when this poll asked: a role's holder is confirmed once every host was asked after its stamp (roles.rs `confirmed`)
        let asked_ms = crate::roles::stamp_now();
        // numbered as it starts: `daneel wait state` takes a state only from a poll that started after the wait began
        let (poll, answer) = numbered(state, || agents.snapshot(host, ask_text.wanted()));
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
                // before the state is locked, and so before ls can see the change: the line is in the log by then
                crate::state_log::note(&mut seen, &host.name, &r, now, log);
                if let Some((moved, cleared)) = follow.as_mut().and_then(|f| f.see(config, &r)) {
                    lock(log).event(
                        Level::Info,
                        "group.follow",
                        &[
                            ("host", Value::from(host.name.as_str())),
                            ("moved", Value::from(moved)),
                            ("cleared", Value::from(cleared)),
                        ],
                    );
                }
                let mut held = lock(state);
                // board 23: a host that was down (◐ shown) is back; every client hears it
                let came_back = std::mem::take(&mut held.lost);
                // r1b-2c: an answer after a failed one is the change the views that wait for this host wait for (said or not); and the first one
                // after the service started (audit: a service started again since has no failed one to see)
                let answers_again = came_back || held.error.is_some() || held.last.is_none();
                // kept through the polls after it: one may come within the 300 ms
                let back = if came_back {
                    Some(Instant::now())
                } else {
                    held.back
                };
                if came_back {
                    host_toast(
                        toasting,
                        '●',
                        &host.name,
                        &daneel_i18n::client::BACK_ONLINE
                            .fill(&[&host.name])
                            .to_string(),
                    );
                }
                let mut snoozed = std::mem::take(&mut held.snoozed);
                holding(&mut snoozed, &r, unix_now());
                lock(&toasting.missed).seen(&host.name, &r);
                lock(&toasting.ended).seen(
                    &host.name,
                    held.last.as_ref().map(|(b, _)| b),
                    &r,
                    unix_now(),
                );
                // ANSWER d5e (2): an ask or error that is new since the answer before is a toast; only when that answer is the one just
                // before (audit: after an error, a park, a suspend it can be hours old, and every ask since would be replayed)
                let news = if notify.tmux && fresh_before(&held, came_back, resumed) {
                    let label = held.alias.as_deref().unwrap_or(&host.name);
                    let before = held.last.as_ref().map(|(b, _)| b);
                    let next = next_key(config, &lock(&toasting.next_at));
                    agent_news(notify, label, host, before, &r, &snoozed, next.as_deref())
                } else {
                    Vec::new()
                };
                // the asks of this answer and the answer itself under the state's lock together (state, then the inbox, then the log: no lock
                // is taken the other way): a `private` takes the state first, so it never sees an ask whose pane is not yet in `last`
                // (before, the asks came first and this machine's output counts, a tmux call, ran between: pane_gone, tests/asks.rs
                // a_mark_asked_as_its_ask_is_shown_finds_the_pane)
                let saves = see_asks(toasting, log, &host.name, |i| {
                    i.see_at(&host.name, &r, unix_now(), since_boot())
                });
                // the roles' records under their own leaf lock; this machine's panes are written after the state's lock is let go
                let roles = see_roles(config, toasting, log, (at, host), &r, asked_ms);
                keep_answer(&mut held, r, snoozed, came_back, resumed, back, unix_now());
                held.heard = held.last.as_ref().map(|&(_, at)| Heard {
                    poll,
                    at,
                    down: false,
                });
                resumed = false;
                person = None;
                drop(held);
                saves.save(toasting, log);
                write_roles(config, toasting, log, (at, host), roles);
                // this machine's asks that no longer draw are doubted (asks.rs DOUBT_AFTER): one tmux call a poll, only while one is open; after
                // the state's lock, which no tmux call is made under
                if host.local
                    && lock(&toasting.asks).asks_on(&host.name)
                    && let Some(counts) = output_counts(config)
                {
                    lock(&toasting.asks).see_output(&host.name, &counts, since_boot());
                }
                if answers_again || owed {
                    // owed once: with this machine's tmux gone every answer would else make a call (audit)
                    // the call first: `answers_again && !retry` would skip the owed one
                    let listed =
                        crate::again::retry_views(config, &host.name, crate::again::Retry::One);
                    owed = answers_again && !listed;
                    looked = Instant::now();
                } else if looked.elapsed() >= 5 * interval {
                    crate::again::retry_views(config, &host.name, crate::again::Retry::Logged);
                    looked = Instant::now();
                }
                if !news.is_empty() {
                    lock(&toasting.news).extend(news);
                    changed.notify();
                }
                interval.saturating_sub(now - start)
            }
            Err(e) => {
                if e.code == Code::TmuxDown {
                    keep_asks(toasting, log, &host.name, |i| {
                        i.server_down(&host.name, unix_now(), since_boot())
                    });
                }
                let human = e.needs_person();
                // when it failed, before the two programs below take their up to 4 s: the next try counts from the poll, so must its age
                let failed_at = since_boot();
                // before the state is locked: two programs run. Only an ssh poll's failure that waiting may mend; while the hint holds too
                // (at most every 120 s then), so that a machine back on the network whose ssh still fails is said so
                let hint = match &config.tailscale_program {
                    Some(p) if !host.local && !human && !lock(state).parked => {
                        Some(asleep::ask(p, config, &host.ssh))
                    }
                    _ => None,
                };
                let mut tell = None;
                let mut held = lock(state);
                let was = held.error.as_ref().map(|(e, _)| (e.code, e.needs_person()));
                person = person_since(person, &e, now);
                let parked_before = held.parked;
                // only a trouble for a person parks; a blip on a parked host keeps it parked, and what the person must fix stays shown
                if human {
                    held.parked = parks(person, now);
                }
                let blip = parked_before && !human;
                if held.parked && !parked_before {
                    // what the person may change from now on is measured against what is there now
                    files.borrow_mut().forget();
                }
                if !blip && says_still(was, &e, poked_try) {
                    let what = status::human_word(e.code);
                    let t = crate::toast::Toast {
                        kind: crate::toast::Kind::Failure,
                        glyph: '⚠',
                        subject: host.name.clone(),
                        text: daneel_i18n::client::STILL
                            .fill(&[&host.name, &what])
                            .to_string(),
                    };
                    lock(&toasting.queue).0.push(toasting.ms(), None, &t);
                }
                if !blip && human && was != Some((e.code, true)) {
                    let what = status::human_word(e.code);
                    let said = daneel_i18n::client::NEEDS_PERSON
                        .fill(&[&host.name, &what])
                        .to_string();
                    let t = crate::toast::Toast {
                        kind: crate::toast::Kind::Failure,
                        glyph: '⚠',
                        subject: host.name.clone(),
                        text: said,
                    };
                    lock(&toasting.queue).0.push(toasting.ms(), None, &t);
                }
                if blip {
                    // when it was last tried, for is_current; the error a person must fix stays
                    if let Some((_, at)) = held.error.as_mut() {
                        *at = failed_at;
                    }
                } else {
                    held.error = Some((e, failed_at));
                }
                if code == Some(Code::TmuxDown) {
                    held.heard = Some(Heard {
                        poll,
                        at: failed_at,
                        down: true,
                    });
                }
                // a host that says what a person must fix is on
                if human {
                    held.asleep = None;
                    held.unanswered = None;
                }
                // the machine is on the network again (or the program is gone) and ssh still fails: an ordinary failure from here on, told as
                // one that was not asleep would have been. Nothing told (a timeout, this machine just resumed and not on the network yet) keeps it
                let woke = held.asleep.is_some()
                    && matches!(hint, Some(asleep::Hint::Back | asleep::Hint::Missing));
                if woke {
                    held.asleep = None;
                }
                match hint {
                    Some(asleep::Hint::Offline) if held.asleep.is_some() => {}
                    Some(asleep::Hint::Offline) => {
                        held.asleep = Some(unix_now());
                        held.unanswered = None;
                        let sessions = held.last.as_ref().map_or(0, |(r, _)| busy(r));
                        if sessions > 0 {
                            let said = daneel_i18n::client::WENT_SILENT
                                .fill(sessions as u64, &[&host.name, &sessions])
                                .to_string();
                            let short = daneel_i18n::client::WENT_SILENT_TOAST
                                .fill(&[&host.name, &sessions])
                                .to_string();
                            host_toast(toasting, '◐', &host.name, &short);
                            if config.notify.desktop {
                                tell = Some(said);
                            }
                        }
                    }
                    Some(asleep::Hint::No | asleep::Hint::Back) if held.last.is_none() => {
                        held.unanswered = Some(toasting.started);
                    }
                    Some(asleep::Hint::Missing) => held.unanswered = None,
                    _ => {}
                }
                held.misses = held.misses.saturating_add(1);
                let second = held.misses == 2 && !blip;
                if second || (woke && held.misses >= 2) {
                    if second || held.down.is_none() {
                        held.down = Some(unix_now());
                    }
                    if !human && held.asleep.is_none() && held.unanswered.is_none() {
                        held.lost = true;
                        host_toast(
                            toasting,
                            '◐',
                            &host.name,
                            &daneel_i18n::client::LOST_RETRYING
                                .fill(&[&host.name])
                                .to_string(),
                        );
                    }
                }
                // the long wait only after a try that said offline: one that could tell nothing (this machine just resumed, its network not
                // up yet) is tried again as soon as any other, so that a machine that woke meanwhile is seen within seconds
                let (parked, asleep) = (
                    held.parked,
                    held.asleep.is_some() && hint == Some(asleep::Hint::Offline),
                );
                drop(held);
                // after the host's lock: tell_silent holds the queue while it looks at the hosts' states
                if let Some(said) = tell {
                    lock(&toasting.silent).push((at, said));
                }
                if parked {
                    reconnect.parked
                } else {
                    // Never more often than a host that works.
                    retry_wait(
                        backoff.bad().max(interval.saturating_sub(now - start)),
                        asleep,
                    )
                }
            }
        };
        poked_try = false;
        changed.notify();
        let parked = lock(state).parked;
        let poked = || {
            if std::mem::take(&mut lock(state).poke) {
                Some(Woke::Poked)
            } else if parked && files.borrow_mut().changed(Instant::now()) {
                Some(Woke::Files)
            } else {
                None
            }
        };
        // only a host that fails has a Connect now: it looks for the poke 4 times a second, one that answers once (audit D4a)
        let step = if code.is_some() {
            Duration::from_millis(250)
        } else {
            Duration::from_secs(1)
        };
        match sleep_unless_suspended(start, boot, now + wait, step, &poked) {
            Woke::Time | Woke::Files => {}
            Woke::Poked => {
                // a doctor run pokes hosts that answer too: their minute of reconnect.stable_s goes on
                if code.is_some() {
                    backoff = Backoff::new(&reconnect);
                }
                poked_try = true;
            }
            Woke::Suspended => {
                // Whatever was open is dead, and why the host failed before no longer matters; the network needs a moment.
                std::thread::sleep(Duration::from_secs(2));
                agents.retire(host);
                backoff = Backoff::new(&reconnect);
                // another network: its trouble gets its own 30 s (an Instant does not count the suspend)
                person = None;
                // the answer before the suspend is old: nothing is news against it (audit D5e)
                resumed = true;
            }
        }
    }
}

/// This machine's panes and how much each has printed: tmux 3.8a counts the reads of a pane's output (`pane_output_generation`, 0 before the
/// first; measured in daneel-lab's fakes.rs, OUTPUT_COUNT). It only reads. `None` when tmux does not answer within its second.
fn output_counts(config: &Config) -> Option<Vec<(u32, u64)>> {
    let out = daneel_transport::local_tmux(
        config,
        &[
            "list-panes",
            "-a",
            "-F",
            "#{pane_id} #{pane_output_generation}",
        ],
        Duration::from_secs(1),
    )?;
    Some(
        out.lines()
            .filter_map(|l| {
                let (p, n) = l.split_once(' ')?;
                Some((p.strip_prefix('%')?.parse().ok()?, n.parse().ok()?))
            })
            .collect(),
    )
}

/// A poll's news for the ask inbox: what opened or closed logged, by host and pane number only, and the file written again when the set
/// changed (by generation, so two hosts' writes keep their order).
fn see_asks(
    toasting: &Toasting,
    log: &Log,
    host: &str,
    f: impl FnOnce(&mut crate::asks::Inbox) -> (Vec<crate::asks::Event>, bool),
) -> Saves {
    let (write, marks) = {
        let mut inbox = lock(&toasting.asks);
        let (events, changed) = f(&mut inbox);
        // under the inbox's lock (log after it, never the other way): the line is in the log before `daneel asks` can show the change, as
        // state.change is before `ls` (tests/asks.rs read the log at once and found the close missing)
        if !events.is_empty() {
            let mut log = lock(log);
            for e in events {
                match e {
                    // a private ask's host and pane are never in the log
                    crate::asks::Event::Opened {
                        kind,
                        private: true,
                        ..
                    } => log.event(
                        Level::Info,
                        "ask.open",
                        &[("kind", Value::from(kind)), ("private", Value::Bool(true))],
                    ),
                    crate::asks::Event::Closed {
                        why,
                        open_s,
                        private: true,
                        ..
                    } => log.event(
                        Level::Info,
                        "ask.close",
                        &[
                            ("why", Value::from(why)),
                            ("open_s", Value::Int(open_s)),
                            ("private", Value::Bool(true)),
                        ],
                    ),
                    crate::asks::Event::Opened { pane, kind, .. } => log.event(
                        Level::Info,
                        "ask.open",
                        &[
                            ("host", Value::from(host)),
                            ("pane", Value::Str(format!("%{pane}"))),
                            ("kind", Value::from(kind)),
                        ],
                    ),
                    crate::asks::Event::Closed {
                        pane, why, open_s, ..
                    } => log.event(
                        Level::Info,
                        "ask.close",
                        &[
                            ("host", Value::from(host)),
                            ("pane", Value::Str(format!("%{pane}"))),
                            ("why", Value::from(why)),
                            ("open_s", Value::Int(open_s)),
                        ],
                    ),
                    // never the review's text
                    crate::asks::Event::Reviewed { pane } => log.event(
                        Level::Info,
                        "ask.review",
                        &[
                            ("host", Value::from(host)),
                            ("pane", Value::Str(format!("%{pane}"))),
                        ],
                    ),
                }
            }
        }
        let write = if changed { inbox.take_write() } else { None };
        let expired = inbox.marks.take_expired();
        if expired > 0 {
            lock(log).event(
                Level::Info,
                "private.expired",
                &[("marks", Value::Int(expired as i64))],
            );
        }
        // a window mark of a server that has ended (private.rs `server_seen`)
        (write, inbox.marks.take_write())
    };
    Saves { write, marks }
}

/// The inbox's and the marks' files that a change of the inbox left to write: written by `save`, outside every lock but their own (each is
/// a temporary file, an fsync and a rename: under a host's state they held up `ls`, `status` and `daneel asks`, the audit of the asks under the
/// state's lock).
struct Saves {
    write: Option<(u64, String, PathBuf)>,
    marks: Option<(u64, String, PathBuf)>,
}

/// `see_asks`, then its files written: where no state is held.
fn keep_asks(
    toasting: &Toasting,
    log: &Log,
    host: &str,
    f: impl FnOnce(&mut crate::asks::Inbox) -> (Vec<crate::asks::Event>, bool),
) {
    see_asks(toasting, log, host, f).save(toasting, log);
}

impl Saves {
    fn save(self, toasting: &Toasting, log: &Log) {
        let Saves { write, marks } = self;
        // outside the inbox's lock: the fsync would hold up the socket's `asks`
        if let Some(Err(e)) = write.map(|w| lock(&toasting.asks_written).write(w)) {
            lock(log).event(
                Level::Warn,
                "ask.save_failed",
                &[("error", Value::Str(format!("{:?}", e.kind())))],
            );
        }
        save_marks(toasting, log, marks);
    }
}

/// The private marks' file written again (outside the inbox's lock), when they changed. A failed write leaves them to be written at the next
/// one (a poll's at the latest), logged once until one goes through. Whether the marks are on disk (true with nothing to write).
fn save_marks(toasting: &Toasting, log: &Log, marks: Option<(u64, String, PathBuf)>) -> bool {
    match marks.map(|w| lock(&toasting.private_written).write(w)) {
        None => true,
        Some(Ok(())) => {
            lock(&toasting.asks).marks.saved();
            true
        }
        Some(Err(e)) => {
            let said = lock(&toasting.asks).marks.redirty();
            if !said {
                lock(log).event(
                    Level::Warn,
                    "private.save_failed",
                    &[("error", Value::Str(format!("{:?}", e.kind())))],
                );
            }
            false
        }
    }
}

/// The caller of a request, `PID PANE` from its `$TMUX` and `$TMUX_PANE` (`-` for not known): `None` when either is not a number.
fn caller_in(pid: &str, pane: &str) -> Option<(u32, u32)> {
    pid.parse::<u32>().ok().zip(pane.parse::<u32>().ok())
}

/// Where a request's caller is, by its `$TMUX` and `$TMUX_PANE` against this machine's latest answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// A pane of that answer that runs no agent (`runs_agent`): the person's shell.
    Plain,
    /// A pane of that answer that runs an agent, by its conversation, its command or its state (`runs_agent`).
    Agent,
    /// No caller, no answer of this machine yet, another terminal server, or a pane that answer does not list.
    Unplaced,
    /// A process in no pane of this machine's terminal server that names none (a terminal outside tmux, a job of the server: the menus'
    /// run-shell), by `asker_place` only.
    Outside,
}

/// Who asks, by the kernel's word for it (the socket's peer pid) and its ancestors, not by its environment alone: an agent that drops $TMUX
/// and $TMUX_PANE, or names another pane, is placed by the pane it runs in (the audit of restart slice 3, H1; for daneel role too). In a
/// pane: that pane's place, or Unplaced where it names another. In no pane: the pane it names (a job of the server, as the menus' run-shell,
/// is given the target pane's $TMUX_PANE: measured on 3.8a), or Outside where it names none; but a process in no pane whose controlling
/// terminal is a pane's (an agent's orphaned child), or that has no terminal and is no job of the server (setsid, systemd-run), is placed
/// nowhere; that last one only when `strict` (what only a person may do), as a process with no terminal is also what a person's check runs
/// as (and the test suites). The server's panes or the asker's terminal unreadable, a parent that
/// cannot be read (the asker gone), 64 ancestors with no end: Unplaced. This stops an agent that errs, not a hostile program of the same
/// user: that one can ask tmux to run its command as a job of the server (`tmux run-shell`), or start it in a session of its own (setsid),
/// and pass for the person's menu or terminal.
#[cfg(test)]
fn asker_place(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    claim: Option<(u32, u32)>,
    asker: Option<u32>,
    strict: bool,
) -> Place {
    // the unit tests ask through a socket from their own process: never a tmux server for it (it could be the developer's own)
    let _ = (config, asker, strict);
    claim.map_or(Place::Outside, |c| place(hosts, states, Some(c)))
}

#[cfg(not(test))]
fn asker_place(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    claim: Option<(u32, u32)>,
    asker: Option<u32>,
    strict: bool,
) -> Place {
    let Some(asker) = asker else {
        return Place::Unplaced;
    };
    let Some(list) = daneel_transport::local_tmux(
        config,
        &[
            "list-panes",
            "-a",
            "-F",
            "#{pid} #{pane_pid} #{pane_id} #{pane_tty} #{pane_dead}",
        ],
        Duration::from_secs(2),
    ) else {
        return Place::Unplaced;
    };
    let panes: Vec<(u32, u32, u32, &str)> = list
        .lines()
        .filter_map(|l| {
            let mut w = l.split(' ');
            let server = w.next()?.parse().ok()?;
            let first = w.next()?.parse().ok()?;
            let pane = w.next()?.strip_prefix('%')?.parse().ok()?;
            let tty = w.next().unwrap_or("");
            // a dead pane keeps its first process's pid in the list, which another process may have now
            if w.next() == Some("1") {
                return None;
            }
            Some((
                server,
                first,
                pane,
                tty.strip_prefix("/dev/").unwrap_or(tty),
            ))
        })
        .collect();
    let mut p = asker;
    let mut found = None;
    let mut of_server = false;
    for n in 0..=64 {
        if n == 64 {
            return Place::Unplaced;
        }
        if let Some(&(server, _, pane, _)) = panes.iter().find(|(_, first, _, _)| *first == p) {
            found = Some((server, pane));
            break;
        }
        match daneel_sys::parent_pid(p) {
            Some(up) if up > 1 && up != p => {
                of_server |= panes.iter().any(|(server, _, _, _)| *server == up);
                p = up;
            }
            Some(_) => break,
            // gone: what it was is not known (a child that asked and ended at once: the re-audit)
            None => return Place::Unplaced,
        }
    }
    // in no pane by its ancestors, but with a pane's terminal as its own (an agent's orphaned child keeps it; the menus' run-shell job,
    // a terminal outside tmux have another or none): placed nowhere. Read by ps (`pts/3` on Linux, `ttys003` on macOS; `?` for none)
    if found.is_none() {
        let Ok(o) = daneel_transport::run(
            std::process::Command::new("ps").args(["-o", "tty=", "-p", &asker.to_string()]),
            Duration::from_secs(2),
            4096,
        ) else {
            return Place::Unplaced;
        };
        let tty = String::from_utf8_lossy(&o.stdout).trim().to_owned();
        // no terminal (`?` on Linux, `??` on macOS): a job of the server (the menus' run-shell) only, never one that left its parents
        // (setsid, systemd-run, an orphan); a pane's terminal: an agent's child that dropped its pane
        let none = tty.is_empty() || tty.starts_with('?');
        if (strict && none && !of_server) || (!none && panes.iter().any(|(_, _, _, t)| *t == tty)) {
            return Place::Unplaced;
        }
    }
    match (found, claim) {
        (Some(at), Some(c)) if c != at => Place::Unplaced,
        (Some(at), _) => place(hosts, states, Some(at)),
        (None, Some(c)) => place(hosts, states, Some(c)),
        (None, None) => Place::Outside,
    }
}

/// A person, for what only a person may do (daneel role, daneel restart clear): a person's shell pane, or no pane at all (`asker_place`).
fn person(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    claim: Option<(u32, u32)>,
    asker: Option<u32>,
) -> bool {
    matches!(
        asker_place(config, hosts, states, claim, asker, true),
        Place::Plain | Place::Outside
    )
}

/// `asker_place` for what withholds from all but a person's shell pane (asks, find, private's off): no pane is no place there, as before.
fn caller_place(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    claim: Option<(u32, u32)>,
    asker: Option<u32>,
) -> Place {
    match asker_place(config, hosts, states, claim, asker, false) {
        Place::Outside => Place::Unplaced,
        p => p,
    }
}

/// Whether a pane counts as an agent's for `place`, failing closed: it carries a Claude Code or OpenCode conversation, or its command is
/// `claude`, `opencode` or `bwrap` (any bwrap: the paste check's rule takes bwrap only with a conversation, the safe direction there; here
/// it is the other), or its start command named one of them (the poll's `agent_start`), or its agent state (`@claude`) is set at all. So an
/// agent whose hook has not set its conversation yet, or one in front of a shell it was started from, is no shell. Other agent programs are
/// not known.
fn runs_agent(p: &daneel_proto::Pane) -> bool {
    !p.claude_session.is_empty()
        || !p.opencode_session.is_empty()
        || matches!(p.command.as_str(), "claude" | "opencode" | "bwrap")
        || p.agent_start == Some(true)
        || !p.state.is_empty()
}

/// The caller's place, under this machine's state's lock alone (the inbox's is taken after it is let go).
fn place(hosts: &[&Host], states: &[Mutex<State>], caller: Option<(u32, u32)>) -> Place {
    let Some(here) = hosts.iter().position(|h| h.local).map(|i| lock(&states[i])) else {
        return Place::Unplaced;
    };
    place_in(here.last.as_ref().map(|(r, _)| r), caller)
}

/// The caller's place in an answer of this machine.
fn place_in(here: Option<&Reply>, caller: Option<(u32, u32)>) -> Place {
    let (Some((pid, pane)), Some(r)) = (caller, here) else {
        return Place::Unplaced;
    };
    if r.server.as_ref().map(|s| s.pid) != Some(pid) {
        return Place::Unplaced;
    }
    match r.panes.iter().find(|p| p.pane_id == pane) {
        Some(p) if runs_agent(p) => Place::Agent,
        Some(_) => Place::Plain,
        None => Place::Unplaced,
    }
}

/// Whether a caller gets the private asks withheld: with `asks.reviewer` set, every caller but a placed pane of this machine with no agent in
/// it (an agent's pane, the reviewer's among them, and one the service cannot place, which might be either). A label: it trusts `$TMUX` and
/// `$TMUX_PANE`, as the reviewer check does, and a process of the user in a new window with no agent gets the whole list.
fn withheld(config: &Config, place: Place) -> bool {
    config.asks_reviewer.is_some() && place != Place::Plain
}

/// `daneel asks` and `daneel wait`'s request after its header: `PID PANE`, the caller (`-` for not known), or nothing (a CLI of before, which
/// says no caller). The inbox's answer, the private asks withheld from a caller that `withheld` says.
fn asks_in(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    toasting: &Toasting,
    args: &str,
    asker: Option<u32>,
) -> String {
    let mut f = args.split(' ');
    let (caller, ask_text) = match (f.next(), f.next(), f.next(), f.next()) {
        (Some(pid), Some(pane), None, _) => (caller_in(pid, pane), false),
        (Some(pid), Some(pane), Some(ASK_TEXT), None) => (caller_in(pid, pane), true),
        _ => (None, false),
    };
    // without a reviewer nothing is withheld from anyone: the caller is not placed, so no list of panes and no ps per request (a terminal
    // server that hangs held every other request behind the one accept loop then: the audit of 30 Dec, L2; each peer has its thread now)
    let withhold = config.asks_reviewer.is_some()
        && withheld(config, caller_place(config, hosts, states, caller, asker));
    // the inbox's lock apart from the hosts': the order is a state, then the inbox (the poll loop's see_asks), never the other way
    let questions = if ask_text {
        let privacy = lock(&toasting.asks).privacy();
        questions(hosts, states, &privacy)
    } else {
        Vec::new()
    };
    lock(&toasting.asks).wire_with(stale_after(config), since_boot(), withhold, &questions)
}

/// Every asking pane's question in the hosts' last answers (`list::question_of`), by host, server and pane, for `daneel asks` with panel.ask_text;
/// never a private pane's (`private::Privacy`), whoever asks.
fn questions(
    hosts: &[&Host],
    states: &[Mutex<State>],
    privacy: &crate::private::Privacy,
) -> Vec<crate::asks::Reviewed> {
    let mut out = Vec::new();
    for (h, s) in hosts.iter().zip(states) {
        let held = lock(s);
        let Some((r, _)) = &held.last else { continue };
        let Some(server) = &r.server else { continue };
        let server = (server.pid, server.start_time);
        for p in &r.panes {
            if let Some(q) = crate::list::question_of(p)
                && !privacy.pane(&h.name, server, p)
            {
                out.push((h.name.clone(), server, p.pane_id, q.to_owned()));
            }
        }
    }
    out
}

/// `daneel find`'s request after its header: `PID PANE` (the caller, `-` for not known), then the ids of at most FOUND_IDS Claude Code
/// conversations it found. `ok all` for a caller that may see every one: a placed pane of this machine with no agent in it, whether
/// asks.reviewer is set or not (what it would be kept from is a person's conversation, not the reviewer's work alone). Else `ok withheld` and
/// those of the ids that are private here: marked (`daneel private`), or held by a pane, of any host, whose tab is marked or whose group is one
/// of asks.private_groups, or not known yet: no pane known holds it and a host was not heard since the start. What this cannot know: another machine's marks, and the group a conversation had when no pane holds it now. A
/// label as asks's: a process of the user can read the transcripts themselves.
fn found_in(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    toasting: &Toasting,
    args: &str,
    asker: Option<u32>,
) -> String {
    let mut f = args.split(' ');
    let (Some(pid), Some(at)) = (f.next(), f.next()) else {
        return "ERR usage\n".to_owned();
    };
    let ids: Vec<&str> = f.collect();
    if ids.len() > FOUND_IDS || !ids.iter().all(|i| crate::private::id_ok(i)) {
        return "ERR usage\n".to_owned();
    }
    if caller_place(config, hosts, states, caller_in(pid, at), asker) == Place::Plain {
        return "ok all\n".to_owned();
    }
    // the panes that hold one, each host's state under its own lock; the inbox's is taken after they are let go
    let mut held: Vec<(&str, (u32, u64), daneel_proto::Pane)> = Vec::new();
    let mut unheard = false;
    for (h, state) in hosts.iter().zip(states) {
        let state = lock(state);
        // never answered, or answered with lines left out (one lost may be the pane that holds it; any line counts, of any kind: on the
        // private side)
        unheard |= state.last.as_ref().is_none_or(|(r, _)| r.rejected > 0);
        if let Some((r, _)) = &state.last
            && let Some(server) = r.server.as_ref().map(|s| (s.pid, s.start_time))
        {
            for p in r
                .panes
                .iter()
                .filter(|p| ids.contains(&p.claude_session.as_str()))
            {
                held.push((&h.name, server, p.clone()));
            }
        }
    }
    let mut out = "ok withheld".to_owned();
    let inbox = lock(&toasting.asks);
    // a pane of a host not heard since the service started, or of a line it left out, may hold it, in a group nobody knows yet
    let unknown = unheard && crate::private::group_private(&config.asks_private_groups, None);
    for id in ids {
        if inbox.marks.has_conversation("claude", id)
            || unknown && !held.iter().any(|(_, _, p)| p.claude_session == id)
            || held.iter().any(|(host, server, p)| {
                p.claude_session == id
                    && (inbox.marks.covers(host, *server, p)
                        || crate::private::group_private(
                            &config.asks_private_groups,
                            p.group.as_deref(),
                        ))
            })
        {
            out.push(' ');
            out.push_str(id);
        }
    }
    out.push('\n');
    out
}

/// How long a host may go unanswered before what it showed is stale: three polls missed, and never less than 5 s (a poll may take a few
/// seconds on a busy machine). The asks' rule, and `daneel wait state`'s.
fn stale_after(config: &Config) -> Duration {
    (3 * config.poll_interval).max(Duration::from_secs(5))
}

/// `daneel wait state`'s request after its header: `HOST SERVER PANE` (SERVER as `PID-START`). Answers one JSON line of what the host's
/// latest answer says of that pane, as judged (`believe`), and how fresh it is by the asks' rule (`pane_wait::Seen`): `server` (`PID-START`,
/// null when that answer found no terminal server running, or there is none yet), `found`, `partial` (lines were left out of that answer, so
/// a pane it lacks may be there still), `state` (the full name, null when none), `answered_s`, `stale`, `poll` (that answer's poll number, 0
/// for none), `polls` (polls of the host started so far) and `run` (this service's process id and start, `PID-SECONDS`: a service started
/// again counts its polls from 0); or `ERR usage`, `ERR no_host`. All of it from the host's state under its one lock, where the answer and
/// its time are kept together (`State::heard`). Not filtered by the private marks: `ls` shows every pane's state to anyone.
fn pane_in(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    toasting: &Toasting,
    args: &str,
) -> String {
    let mut f = args.split(' ');
    let (Some(host), Some(server), Some(Ok(pane)), None) = (
        f.next(),
        f.next(),
        f.next().map(str::parse::<u32>),
        f.next(),
    ) else {
        return "ERR usage\n".to_owned();
    };
    let Some(server) = server
        .split_once('-')
        .and_then(|(p, t)| Some((p.parse::<u32>().ok()?, t.parse::<u64>().ok()?)))
    else {
        return "ERR usage\n".to_owned();
    };
    let Some(i) = hosts.iter().position(|h| h.name == host) else {
        return "ERR no_host\n".to_owned();
    };
    let held = lock(&states[i]);
    let heard = held.heard;
    let answered = heard.map(|h| since_boot().saturating_sub(h.at));
    let stale = answered.is_none_or(|e| e > stale_after(config));
    // a host that answered that no terminal server runs keeps its answer of before, which is over
    let reply = held
        .last
        .as_ref()
        .map(|(r, _)| r)
        .filter(|_| heard.is_some_and(|h| !h.down));
    let now_server = reply
        .and_then(|r| r.server.as_ref())
        .map(|v| (v.pid, v.start_time));
    let on = reply.filter(|_| now_server == Some(server));
    let found = on.and_then(|r| r.panes.iter().find(|p| p.pane_id == pane));
    let state = found.and_then(|p| daneel_core::state::believe(p).state);
    let mut out = Value::object([
        (
            "server",
            now_server.map_or(Value::Null, |(p, t)| Value::Str(format!("{p}-{t}"))),
        ),
        ("found", Value::Bool(found.is_some())),
        ("partial", Value::Bool(on.is_some_and(|r| r.rejected > 0))),
        (
            "state",
            state.map_or(Value::Null, |s| Value::from(s.full_name())),
        ),
        (
            "answered_s",
            answered.map_or(Value::Null, |d| Value::Int(d.as_secs() as i64)),
        ),
        ("stale", Value::Bool(stale)),
        ("poll", Value::Int(heard.map_or(0, |h| h.poll) as i64)),
        ("polls", Value::Int(held.polls as i64)),
        (
            "run",
            Value::Str(format!("{}-{}", std::process::id(), toasting.started)),
        ),
    ])
    .to_string();
    out.push('\n');
    out
}

/// What a pane was last given (or last shown to hold it): for which conversation, at which generation of the records, and the value
/// (`None`: unset).
#[derive(Debug)]
struct Shown {
    conv: crate::roles::Conv,
    generation: u64,
    value: Option<String>,
}

/// `Toasting::roles_read`'s map.
type RolesRead = std::collections::HashMap<(usize, u32), (String, Option<crate::roles::Conv>)>;

/// What each host's panes were last given, by `(host index, server pid, server start, pane)`.
type RolesShown = std::collections::HashMap<(usize, u32, u64, u32), Shown>;

/// A pane to look at: its number, its conversation, and its value as the poll read it (`None`: an answer that does not say).
#[derive(Debug)]
struct Look {
    pane: u32,
    conv: crate::roles::Conv,
    polled: Option<String>,
}

/// A poll's share for the roles: the records' file to write, and the host's server with the panes whose value is to be worked out again.
struct RolesSeen {
    file: Option<(u64, String, PathBuf)>,
    panes: Option<((u32, u64), Vec<Look>)>,
}

/// The file and the panes of a poll written, outside every lock but their own: this machine's by its tmux, another's by its agent's `role`
/// over the person's own login.
fn write_roles(
    config: &Config,
    toasting: &Toasting,
    log: &Log,
    (at, host): (usize, &Host),
    seen: RolesSeen,
) {
    save_roles(toasting, log, seen.file);
    if let Some((server, panes)) = seen.panes {
        if host.local {
            roles_onto_panes(config, toasting, at, server, &panes);
        } else {
            roles_onto_far(config, toasting, (at, host), server, &panes);
        }
    }
}

/// A host's whole answer for the roles: its conversations are seen (records not seen for long end once every host has answered, logged as
/// `roles.expired`); what its panes say of their roles is merged (`Roles::merge_said`: names of this machine's configuration, times no more
/// than a day ahead), a value only when it is another than the one read before, and only for the conversation the pane holds; then the panes
/// whose value may be another than what they hold or were last given. A quiet poll allocates nothing here. Another machine's panes are
/// looked at only where its agent takes `role`.
fn see_roles(
    config: &Config,
    toasting: &Toasting,
    log: &Log,
    (at, host): (usize, &Host),
    r: &Reply,
    asked_ms: u64,
) -> RolesSeen {
    let (expired, generation, file) = {
        let mut roles = lock(&toasting.roles);
        // a host counts as asked (`confirmed`) only by an answer that says its panes' roles: snapshot2's at a start, an older agent's, say none
        let said = r.panes.iter().all(|p| p.roles.is_some());
        roles.heard(&host.name, &r.panes, unix_now(), said.then_some(asked_ms));
        {
            let mut read = lock(&toasting.roles_read);
            read.retain(|k, _| k.0 != at || r.panes.iter().any(|p| p.pane_id == k.1));
            for p in &r.panes {
                let Some(v) = p.roles.as_deref().filter(|v| !v.is_empty()) else {
                    read.remove(&(at, p.pane_id));
                    continue;
                };
                // read again when the pane holds another conversation than when it was judged (a /resume back to it)
                if read.get(&(at, p.pane_id)).is_some_and(|(was, c)| {
                    was == v
                        && c.as_ref()
                            .map_or(crate::roles::Conv::of(p).is_none(), |c| c.holds(p))
                }) {
                    continue;
                }
                read.insert((at, p.pane_id), (v.to_owned(), crate::roles::Conv::of(p)));
                if let Some((conv, said)) = crate::roles::parse_value(v)
                    && conv.holds(p)
                {
                    roles.merge_said(
                        &config.roles,
                        &conv,
                        &said,
                        crate::roles::stamp_now(),
                        unix_now(),
                    );
                }
            }
        }
        (roles.take_expired(), roles.generation(), roles.take_write())
    };
    let writes = host.local || (!host.streamed && r.agent.can("role"));
    let panes = match (&r.server, writes) {
        (Some(s), true) => {
            let server = (s.pid, s.start_time);
            let mut shown = lock(&toasting.roles_shown);
            // what another server's panes, or panes that are gone, were given is gone with them
            let kept = |k: &(usize, u32, u64, u32)| {
                k.0 != at || ((k.1, k.2) == server && r.panes.iter().any(|p| p.pane_id == k.3))
            };
            shown.retain(|k, _| kept(k));
            lock(&toasting.roles_retry).retain(|k, _| kept(k));
            let mut out = Vec::new();
            for p in &r.panes {
                let same = shown
                    .get(&(at, server.0, server.1, p.pane_id))
                    .is_some_and(|e| {
                        e.generation == generation
                            && e.conv.holds(p)
                            && p.roles
                                .as_deref()
                                .is_none_or(|v| v == e.value.as_deref().unwrap_or(""))
                    });
                if same {
                    continue;
                }
                if let Some(conv) = crate::roles::Conv::of(p) {
                    out.push(Look {
                        pane: p.pane_id,
                        conv,
                        polled: p.roles.clone(),
                    });
                }
            }
            Some((server, out))
        }
        _ => None,
    };
    if expired > 0 {
        lock(log).event(
            Level::Info,
            "roles.expired",
            &[("records", Value::Int(expired as i64))],
        );
    }
    RolesSeen { file, panes }
}

/// The roles' file written (outside the roles' lock) when they changed; a failed write is tried again at the next change or poll, logged once
/// until one goes through. Whether the records are on disk (true with nothing to write).
fn save_roles(toasting: &Toasting, log: &Log, file: Option<(u64, String, PathBuf)>) -> bool {
    match file.map(|w| lock(&toasting.roles_written).write(w)) {
        None => true,
        Some(Ok(())) => {
            lock(&toasting.roles).saved();
            true
        }
        Some(Err(e)) => {
            if !lock(&toasting.roles).redirty() {
                lock(log).event(
                    Level::Warn,
                    "roles.save_failed",
                    &[("error", Value::Str(format!("{:?}", e.kind())))],
                );
            }
            false
        }
    }
}

/// What the panes should hold now, worked out under `roles`, and which of them are to be written: those whose value as read, or else as last
/// given, is another. The ones that hold it already only move their generation on.
fn roles_to_write(
    config: &Config,
    toasting: &Toasting,
    at: usize,
    server: (u32, u64),
    panes: &[Look],
) -> (u64, Vec<Option<String>>, Vec<usize>) {
    let hold = |r: &str| config.roles.iter().any(|d| d.hold && d.name == r);
    let now_ms = crate::roles::stamp_now();
    // None: not to be written; a pane whose value the answer did not say is never written blind (audit of the second piece: the first poll
    // after a start, snapshot2's, unset what another machine had given while this service was down)
    let (generation, values) = {
        let roles = lock(&toasting.roles);
        let values: Vec<Option<Option<String>>> = panes
            .iter()
            .map(|l| {
                l.polled
                    .as_deref()
                    .and_then(|v| roles.to_write(&config.roles, &l.conv, v, now_ms, hold))
            })
            .collect();
        (roles.generation(), values)
    };
    let mut writes = Vec::new();
    let mut shown = lock(&toasting.roles_shown);
    let mut out = Vec::with_capacity(values.len());
    for (i, (l, value)) in panes.iter().zip(values).enumerate() {
        match value {
            Some(v) => {
                writes.push(i);
                out.push(v);
            }
            None => {
                let polled = l
                    .polled
                    .as_deref()
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned);
                if l.polled.is_some() {
                    shown.insert(
                        (at, server.0, server.1, l.pane),
                        Shown {
                            conv: l.conv.clone(),
                            generation,
                            value: polled.clone(),
                        },
                    );
                }
                out.push(polled);
            }
        }
    }
    (generation, out, writes)
}

/// This machine's panes given what the records say now, in tmux calls of lists it takes (`role_lists`), stopped at the first it refuses: `set-option -p` of `@daneel_roles` (its value one word of the argv,
/// never a format or a command), or `-pu` where there is nothing. Only that option is ever written: nothing here types, pastes or sends into
/// a pane (`tests/guards.rs` `roles_never_type_into_a_pane`). Under `roles_writing` from start to end, the values worked out under it: a
/// set that comes meanwhile writes after this one, with its own values; `roles_shown` only briefly, so a poll never waits on this tmux call.
/// A pane that changed its conversation or its server between the poll and this call may get the value of the conversation it had: the value
/// names that conversation first, and every reader takes it only for that one (the hook against its own session, the poll for the record of
/// that conversation). Taken as given only when tmux said yes: else the next poll tries again.
fn roles_onto_panes(
    config: &Config,
    toasting: &Toasting,
    at: usize,
    server: (u32, u64),
    panes: &[Look],
) {
    if panes.is_empty() {
        return;
    }
    let _writing = lock(&toasting.roles_writing);
    let (generation, values, writes) = roles_to_write(config, toasting, at, server, panes);
    if writes.is_empty() {
        return;
    }
    // one call a list, and only that list's panes counted as shown where the call was taken; the first refusal ends the pass (the next poll
    // tries again what is behind), so that a slow server holds roles_writing for one call, not one a list: `daneel role` waits on that
    // lock and its client gives up after 2 s (audit)
    let mut from = 0;
    for (list, n) in role_lists(&writes, &values, panes) {
        let args: Vec<&str> = list.iter().map(String::as_str).collect();
        let took = daneel_transport::local_tmux(config, &args, Duration::from_secs(1)).is_some();
        if !took {
            break;
        }
        {
            let mut shown = lock(&toasting.roles_shown);
            for &i in &writes[from..from + n] {
                shown.insert(
                    (at, server.0, server.1, panes[i].pane),
                    Shown {
                        conv: panes[i].conv.clone(),
                        generation,
                        value: values[i].clone(),
                    },
                );
            }
        }
        from += n;
    }
}

/// The writes as tmux lists, each under what one call takes (bar.rs ARGV_MAX bytes, ARGV_WORDS words): one list for every pane was refused
/// whole from about 150 panes, and sent again at every poll. The commands keep `writes`' order, one a pane; each list comes with how many
/// panes it holds (no word of it is `;` but the separators: a value starts `c:` or `o:` and its names end in no `;`, config.rs).
fn role_lists(
    writes: &[usize],
    values: &[Option<String>],
    panes: &[Look],
) -> Vec<(Vec<String>, usize)> {
    let mut commands: Vec<Vec<String>> = Vec::with_capacity(writes.len());
    for &i in writes {
        let p = panes[i].pane;
        let target = format!("%{p}");
        commands.push(match &values[i] {
            Some(v) => ["set-option", "-p", "-t", &target, crate::roles::OPTION, v]
                .map(str::to_owned)
                .to_vec(),
            None => ["set-option", "-pu", "-t", &target, crate::roles::OPTION]
                .map(str::to_owned)
                .to_vec(),
        });
    }
    crate::remote::lists(&commands, crate::bar::ARGV_MAX)
        .into_iter()
        .map(|l| {
            let n = l.iter().filter(|w| *w == ";").count() + 1;
            (l, n)
        })
        .collect()
}

/// How long another machine's pane whose write failed is left before it is tried again.
const FAR_ROLE_RETRY: Duration = Duration::from_secs(30);

/// Another machine's panes given what the records say now: its agent's `role` for each, over the person's own login (never the forced key:
/// the poll only reads), the value names, on or off and times. Only that host's poll thread writes its panes, one after the other. A pane
/// whose write failed waits FAR_ROLE_RETRY; one that holds another conversation by then is left to the next poll.
fn roles_onto_far(
    config: &Config,
    toasting: &Toasting,
    (at, host): (usize, &Host),
    server: (u32, u64),
    panes: &[Look],
) {
    if panes.is_empty() {
        return;
    }
    let (generation, values, writes) = roles_to_write(config, toasting, at, server, panes);
    let server_id = format!("{}-{}", server.0, server.1);
    for i in writes {
        let l = &panes[i];
        if lock(&toasting.roles_retry)
            .get(&(at, server.0, server.1, l.pane))
            .is_some_and(|t| *t > Instant::now())
        {
            continue;
        }
        let conv = l.conv.text();
        let done = daneel_transport::remote_role(
            config,
            host,
            &server_id,
            l.pane,
            &conv,
            values[i].as_deref(),
            Duration::from_secs(10),
        );
        match done {
            Ok(true) => {
                lock(&toasting.roles_retry).remove(&(at, server.0, server.1, l.pane));
                lock(&toasting.roles_shown).insert(
                    (at, server.0, server.1, l.pane),
                    Shown {
                        conv: l.conv.clone(),
                        generation,
                        value: values[i].clone(),
                    },
                );
            }
            Ok(false) => {}
            Err(_) => {
                lock(&toasting.roles_retry).insert(
                    (at, server.0, server.1, l.pane),
                    Instant::now() + FAR_ROLE_RETRY,
                );
            }
        }
    }
}

/// `daneel role`'s request after its header: `PID PANE` (the caller, `-` for not known), then `list`, or `on|off HOST SERVER PANE ROLE` (the
/// role last: a name may hold a blank). `list` is taken from anyone; on and off are refused (`ERR refused`) from a caller that names a pane
/// that is not a shell's of this machine (an agent's, one the service cannot place, one that cannot be read), and taken from `- -`, one
/// that names none (the menu's run-shell, a terminal outside tmux): a rule against mistakes, not a wall. The pane is read from the host's latest answer, for its
/// conversation; this machine's panes get the value at once, another machine's at its next poll. Answers `ok on`, `ok off`, `ok N` and N
/// lines `ROLE\tCONVERSATION\tSTAMP\tHOST\tSERVER\tPANE` (`-` where no pane known shows it), or `ERR usage`, `ERR refused`, `ERR no_host`,
/// `ERR no_pane`, `ERR no_conversation`, `ERR no_role`, `ERR not_newer`, `ERR full`, `ERR save` (kept, its file not written: tried again),
/// `ERR blocked` (kept, but a file there that is not the roles' could not be moved aside: never written over). Logged as `role.set` with the role and on,
/// never the conversation.
fn role_in(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    toasting: &Toasting,
    log: &Log,
    args: &str,
    asker: Option<u32>,
) -> String {
    let mut f = args.splitn(4, ' ');
    let (Some(pid), Some(at), Some(verb)) = (f.next(), f.next(), f.next()) else {
        return "ERR usage\n".to_owned();
    };
    let rest = f.next();
    if verb == "list" && rest.is_none() {
        return role_list(config, hosts, states, toasting);
    }
    let on = match verb {
        "on" => true,
        "off" => false,
        _ => return "ERR usage\n".to_owned(),
    };
    // a person only, by who asks (asker_place): `- -` from a process in no pane (the menu, a terminal outside the terminal server), or a
    // person's shell pane; a pane that cannot be read is refused, as one not placed (audit)
    let claim = caller_in(pid, at);
    if ((pid, at) != ("-", "-") && claim.is_none()) || !person(config, hosts, states, claim, asker)
    {
        return "ERR refused\n".to_owned();
    }
    let mut f = rest.unwrap_or("").splitn(4, ' ');
    let (Some(host), Some(server), Some(Ok(pane)), Some(role)) = (
        f.next(),
        f.next(),
        f.next().map(str::parse::<u32>),
        f.next(),
    ) else {
        return "ERR usage\n".to_owned();
    };
    let Some(server) = server
        .split_once('-')
        .and_then(|(p, t)| Some((p.parse::<u32>().ok()?, t.parse::<u64>().ok()?)))
    else {
        return "ERR usage\n".to_owned();
    };
    if !config.roles.iter().any(|d| d.name == role) {
        return "ERR no_role\n".to_owned();
    }
    let Some(i) = hosts.iter().position(|h| h.name == host) else {
        return "ERR no_host\n".to_owned();
    };
    // the host's latest answer under its state's lock alone
    let found = lock(&states[i]).last.as_ref().and_then(|(r, _)| {
        let on = r.server.as_ref().map(|s| (s.pid, s.start_time)) == Some(server);
        let reaches = hosts[i].local || (!hosts[i].streamed && r.agent.can("role"));
        r.panes
            .iter()
            .find(|p| on && p.pane_id == pane)
            .cloned()
            .map(|p| (p, reaches))
    });
    let Some((p, reaches)) = found else {
        return "ERR no_pane\n".to_owned();
    };
    let Some(conv) = crate::roles::Conv::of(&p) else {
        return "ERR no_conversation\n".to_owned();
    };
    // the roles' lock alone, then the host's state for the panes: a poll takes a state, then the roles (see_roles), never the other way
    let (set, won, blocked, file) = {
        let mut roles = lock(&toasting.roles);
        let set = roles.set(
            &config.roles,
            &conv,
            role,
            on,
            crate::roles::stamp_now(),
            unix_now(),
        );
        // set wins by its stamp; should it not, the person is told, never answered ok (audit): under the same lock, so no other set comes
        // between
        let won = roles.holds(&conv, role) == on;
        (set, won, roles.blocked(), roles.take_write())
    };
    let moved = match set {
        Ok((moved, _)) => moved,
        Err(crate::roles::Full) => return "ERR full\n".to_owned(),
    };
    if !won {
        // what was pending is written all the same
        save_roles(toasting, log, file);
        return "ERR not_newer\n".to_owned();
    }
    // this machine's panes are written now; another machine's at that machine's next poll (its thread alone writes there)
    let here = hosts.iter().position(|h| h.local);
    let want: Option<((u32, u64), Vec<Look>)> = here.and_then(|h| {
        let st = lock(&states[h]);
        let (r, _) = st.last.as_ref()?;
        let s = r.server.as_ref()?;
        let looks = r
            .panes
            .iter()
            .filter_map(|q| {
                let c = moved.iter().find(|c| c.holds(q))?;
                // a person's change: written over what the last answer said; one that said none (snapshot2's, at a start) is left to the
                // next poll, which reads it first
                Some(Look {
                    pane: q.pane_id,
                    conv: c.clone(),
                    polled: q.roles.clone(),
                })
            })
            .collect();
        Some(((s.pid, s.start_time), looks))
    });
    lock(log).event(
        Level::Info,
        "role.set",
        &[("role", Value::from(role)), ("on", Value::Bool(on))],
    );
    let saved = save_roles(toasting, log, file);
    if let (Some(h), Some((here_server, looks))) = (here, want) {
        roles_onto_panes(config, toasting, h, here_server, &looks);
    }
    if blocked {
        return "ERR blocked\n".to_owned();
    }
    if !saved {
        return "ERR save\n".to_owned();
    }
    // kept, and known everywhere, but that pane cannot be given it: a streamed host's agent, or one without `role`
    match (on, reaches) {
        (true, true) => "ok on\n",
        (false, true) => "ok off\n",
        (true, false) => "ok on unreached\n",
        (false, false) => "ok off unreached\n",
    }
    .to_owned()
}

/// `daneel role list`'s answer: each configured role's holders, newest first, and where the hosts' latest answers show each.
fn role_list(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    toasting: &Toasting,
) -> String {
    let held: Vec<(String, crate::roles::Conv, u64, bool)> = {
        let roles = lock(&toasting.roles);
        let read = lock(&toasting.roles_read);
        let shown_elsewhere =
            |role: &str, conv: &crate::roles::Conv| shown_elsewhere(&read, role, conv);
        config
            .roles
            .iter()
            .flat_map(|d| {
                let roles = &roles;
                let shown_elsewhere = &shown_elsewhere;
                roles.holders(&d.name).into_iter().map(move |(c, t)| {
                    let sure = !d.one || (roles.confirmed(t) && !shown_elsewhere(&d.name, &c));
                    (d.name.clone(), c, t, sure)
                })
            })
            .collect()
    };
    let mut out = String::new();
    let mut n = 0;
    for (role, conv, stamp, confirmed) in &held {
        let mut at = None;
        for (i, h) in hosts.iter().enumerate() {
            let st = lock(&states[i]);
            if let Some((r, _)) = st.last.as_ref()
                && let (Some(s), Some(p)) = (&r.server, r.panes.iter().find(|p| conv.holds(p)))
            {
                at = Some(format!(
                    "{}\t{}-{}\t{}",
                    h.name, s.pid, s.start_time, p.pane_id
                ));
                break;
            }
        }
        out.push_str(&format!(
            "{role}\t{}\t{stamp}\t{}\t{}\n",
            conv.text(),
            at.as_deref().unwrap_or("-\t-\t-"),
            u8::from(*confirmed)
        ));
        n += 1;
    }
    format!("ok {n}\n{out}")
}

/// `daneel private`'s request after its header: `PID PANE` (the caller, `-` for not known), then `on|off|toggle HOST SERVER PANE`, `list`, or
/// `forget MARK` (a line as `list` shows it). On is taken from anyone and answers `ok on` whatever the pane was (a mark that covers it already
/// is kept). Off, toggle, list and forget, which say or change the state, only from a caller that is placed and not withheld (`withheld`):
/// any other gets `ERR refused`, before anything is looked up, and nothing changes. The pane is read from the host's latest answer (its
/// conversation and its window, and its group); the marks are kept in the inbox's memory and their own file. Answers `ok on`, `ok off`, `ok
/// group` (no mark, but its group is private), `ok N` and N lines `MARK\tSEEN` (`-` for a window's), or `ERR usage`, `ERR refused`, `ERR
/// no_host`, `ERR no_pane`, `ERR no_mark`, `ERR full`. A change of the marks is logged as `private.marked`, never with host, pane or id.
fn private_in(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    toasting: &Toasting,
    log: &Log,
    args: &str,
    asker: Option<u32>,
) -> String {
    let mut f = args.splitn(4, ' ');
    let (Some(pid), Some(at), Some(verb)) = (f.next(), f.next(), f.next()) else {
        return "ERR usage\n".to_owned();
    };
    let rest = f.next();
    let how = crate::private::How::word(verb);
    if how.is_none() && !matches!((verb, rest), ("list", None) | ("forget", Some(_))) {
        return "ERR usage\n".to_owned();
    }
    if how != Some(crate::private::How::On) {
        let at = caller_place(config, hosts, states, caller_in(pid, at), asker);
        if at == Place::Unplaced || withheld(config, at) {
            return "ERR refused\n".to_owned();
        }
    }
    let marked = |on: bool| {
        lock(log).event(Level::Info, "private.marked", &[("on", Value::Bool(on))]);
    };
    let Some(how) = how else {
        if let Some(mark) = rest {
            let (gone, blocked, marks, asks) = {
                let mut inbox = lock(&toasting.asks);
                let gone = inbox.marks.forget(mark);
                let blocked = inbox.marks.blocked();
                (gone, blocked, inbox.marks.take_write(), views(&mut inbox))
            };
            if gone {
                marked(false);
            }
            let saved = save_marks(toasting, log, marks) && !blocked;
            save_asks(toasting, log, asks);
            return match (gone, saved) {
                (false, _) => "ERR no_mark\n",
                (true, false) => "ERR save\n",
                (true, true) => "ok off\n",
            }
            .to_owned();
        }
        let listed = lock(&toasting.asks).marks.listed();
        let mut out = format!("ok {}\n", listed.len());
        for (mark, seen) in listed {
            out.push_str(&mark);
            out.push('\t');
            match seen {
                Some(t) => out.push_str(&t.to_string()),
                None => out.push('-'),
            }
            out.push('\n');
        }
        return out;
    };
    let mut f = rest.unwrap_or("").split(' ');
    let (Some(host), Some(server), Some(Ok(pane)), None) = (
        f.next(),
        f.next(),
        f.next().map(str::parse::<u32>),
        f.next(),
    ) else {
        return "ERR usage\n".to_owned();
    };
    let Some(server) = server
        .split_once('-')
        .and_then(|(p, t)| Some((p.parse::<u32>().ok()?, t.parse::<u64>().ok()?)))
    else {
        return "ERR usage\n".to_owned();
    };
    let Some(i) = hosts.iter().position(|h| h.name == host) else {
        return "ERR no_host\n".to_owned();
    };
    // the host's latest answer under its state's lock alone: the inbox's is taken after it is let go
    let found = lock(&states[i]).last.as_ref().and_then(|(r, _)| {
        let on = r.server.as_ref().map(|s| (s.pid, s.start_time)) == Some(server);
        r.panes.iter().find(|p| on && p.pane_id == pane).cloned()
    });
    let Some(p) = found else {
        return "ERR no_pane\n".to_owned();
    };
    let (said, changed, blocked, marks, asks) = {
        let mut inbox = lock(&toasting.asks);
        let group = inbox.group_private(p.group.as_deref());
        let before = inbox.marks.generation();
        let said = match inbox.marks.set(host, server, &p, group, how, unix_now()) {
            Ok(crate::private::Now::On) => "ok on\n",
            Ok(crate::private::Now::Off) => "ok off\n",
            Ok(crate::private::Now::Group) => "ok group\n",
            Err(crate::private::Full) => "ERR full\n",
        };
        let changed = inbox.marks.generation() != before;
        // on writes whatever the pane was: a failed write is then said for a marked pane and an unmarked one alike
        if how == crate::private::How::On && said == "ok on\n" {
            inbox.marks.touch();
        }
        let blocked = inbox.marks.blocked();
        (
            said,
            changed,
            blocked,
            inbox.marks.take_write(),
            views(&mut inbox),
        )
    };
    // every accepted on is logged, changed or not, so that the log does not tell a marked pane from an unmarked one
    if changed || (how == crate::private::How::On && said == "ok on\n") {
        marked(said == "ok on\n");
    }
    let saved = save_marks(toasting, log, marks);
    save_asks(toasting, log, asks);
    // a change, or an on, that is not on disk
    if said.starts_with("ok") && (blocked || !saved) && (changed || how == crate::private::How::On)
    {
        return "ERR save\n".to_owned();
    }
    said.to_owned()
}

/// After the marks changed: an ask now public gets its view id (asks.rs `assign_views`), and the inbox's file what to write then.
fn views(inbox: &mut crate::asks::Inbox) -> Option<(u64, String, PathBuf)> {
    if inbox.assign_views() {
        inbox.take_write()
    } else {
        None
    }
}

/// The inbox's file written (outside its lock), as keep_asks writes it.
fn save_asks(toasting: &Toasting, log: &Log, write: Option<(u64, String, PathBuf)>) {
    if let Some(Err(e)) = write.map(|w| lock(&toasting.asks_written).write(w)) {
        lock(log).event(
            Level::Warn,
            "ask.save_failed",
            &[("error", Value::Str(format!("{:?}", e.kind())))],
        );
    }
}

/// Whether `asker` (a process) runs in this machine's pane `%pane`: the pane's first process (`#{pane_pid}`) is the asker or one of its
/// ancestors, at most 64 up. A process that left its parent is the child of init or a subreaper then, and is refused: its pane is not known.
fn asked_from_pane(config: &Config, pane: u32, asker: Option<u32>) -> bool {
    let Some(mut p) = asker else {
        return false;
    };
    let Some(first) = pane_first_pid(config, pane) else {
        return false;
    };
    for _ in 0..64 {
        if p == first {
            return true;
        }
        match daneel_sys::parent_pid(p) {
            Some(up) if up > 1 && up != p => p = up,
            _ => return false,
        }
    }
    false
}

/// `#{pane_pid}` of this machine's pane `%pane`.
fn pane_first_pid(config: &Config, pane: u32) -> Option<u32> {
    #[cfg(test)]
    if let Some(p) = TEST_PANE_PID.with(std::cell::Cell::get) {
        return Some(p);
    }
    let target = format!("%{pane}");
    daneel_transport::local_tmux(
        config,
        &["display-message", "-p", "-t", &target, "#{pane_pid}"],
        Duration::from_secs(2),
    )
    .and_then(|o| o.trim().parse::<u32>().ok())
}

// The unit tests of review_in have no tmux: the pane's first process they say, for answer() called on their own thread.
#[cfg(test)]
thread_local! {
    static TEST_PANE_PID: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

/// The conversation of `role`'s holder when it is sure to be the only one (`confirmed`, and shown on no pane for another conversation),
/// for asks.reviewer = role:NAME; under the roles' lock, then roles_read's (never under a host's state).
fn role_reviewer(toasting: &Toasting, role: &str) -> Option<crate::roles::Conv> {
    let roles = lock(&toasting.roles);
    let read = lock(&toasting.roles_read);
    let (c, t) = roles.holders(role).into_iter().next()?;
    (roles.confirmed(t) && !shown_elsewhere(&read, role, &c)).then_some(c)
}

/// Whether a pane read last still shows `role` on for another conversation than `conv`: its write off failed, or is still to come.
fn shown_elsewhere(read: &RolesRead, role: &str, conv: &crate::roles::Conv) -> bool {
    read.values().any(|(v, _)| {
        crate::roles::parse_value(v)
            .is_some_and(|(c, said)| c != *conv && said.iter().any(|s| s.on && s.role == role))
    })
}

/// `daneel review`'s request after its header: `HOST PANE CALLER_PID CALLER_PANE TEXT` (`-` for a caller not known; the text to the end of
/// the line). Kept only from the reviewer's pane (asks.rs `not_reviewer`, against this machine's latest answer) on an open ask, with a text
/// that `review_refused` passes. It writes the ask inbox's memory and file and the log's `ask.review` (host and pane, never the text), and
/// nothing else: no pane, no program.
fn review_in(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    toasting: &Toasting,
    log: &Log,
    args: &str,
    asker: Option<u32>,
) -> &'static str {
    let mut f = args.splitn(5, ' ');
    let (Some(host), Some(Ok(pane)), Some(pid), Some(at), Some(text)) = (
        f.next(),
        f.next().map(str::parse::<u32>),
        f.next(),
        f.next(),
        f.next(),
    ) else {
        return "ERR usage\n";
    };
    if crate::asks::review_refused(text).is_some() {
        return "ERR text\n";
    }
    let caller = pid.parse::<u32>().ok().zip(at.parse::<u32>().ok());
    // asks.reviewer = role:NAME: the conversation of that role's holder, confirmed only (not while another machine may hold it still)
    let by_role;
    let (reviewer, holder) = match config.asks_reviewer.as_deref() {
        Some(r) => match r.strip_prefix("role:") {
            Some(name) => {
                by_role = role_reviewer(toasting, name);
                match &by_role {
                    Some(c) => (Some(c.id()), Some(c)),
                    None => return "ERR not_reviewer no_holder\n",
                }
            }
            None => (Some(r), None),
        },
        None => (None, None),
    };
    // this machine's latest answer, under its state's lock alone: the inbox's is taken after it is let go
    let refused = {
        let here = hosts.iter().position(|h| h.local).map(|i| lock(&states[i]));
        crate::asks::not_reviewer_by(
            reviewer,
            holder,
            here.as_ref().and_then(|s| s.last.as_ref()).map(|(r, _)| r),
            caller,
        )
    };
    match refused {
        Some("unset") => return "ERR not_reviewer unset\n",
        Some("other") => return "ERR not_reviewer other\n",
        Some("twice") => return "ERR not_reviewer twice\n",
        Some(_) => return "ERR not_reviewer unknown\n",
        None => {}
    }
    // the reviewer's own pane: the reviewed agent claiming to be its own reviewer is refused (a label check still: see not_reviewer)
    let here = hosts.iter().any(|h| h.local && h.name == host);
    if crate::asks::reviews_itself(here.then_some(pane), caller) {
        return "ERR not_reviewer self\n";
    }
    // and by the process that asks: the pane it names must be one of its ancestors (the reviewer's agent and what it runs). $TMUX_PANE is a
    // word any process of this user can set; the socket's peer pid is the kernel's (asks MEDIUM of 26 Dec, by design until now)
    if !caller.is_some_and(|(_, at)| asked_from_pane(config, at, asker)) {
        return "ERR not_reviewer outside\n";
    }
    let mut kept = false;
    keep_asks(toasting, log, host, |i| match i.review(host, pane, text) {
        Some(e) => {
            kept = true;
            (vec![e], true)
        }
        None => (Vec::new(), false),
    });
    if kept { "ok\n" } else { "ERR no_ask\n" }
}

/// `daneel restart`'s request after its header: `HOST PANE CALLER_PID CALLER_PANE`. Only from the pane of the confirmed holder of the role
/// restart.by names (the reviewer's rule: `not_reviewer_by` against this machine's latest answer, then the asking process in that pane),
/// never over its own pane, only over a pane of this machine that is not private: the pane and the conversation the poll shows there, or the
/// answer to write. The checks run after it, on a thread (`restart_checks`).
fn restart_in(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    toasting: &Toasting,
    args: &str,
    asker: Option<u32>,
) -> Result<Asked, String> {
    let f: Vec<&str> = args.split(' ').collect();
    let (host, pane, pid, at, go) = match f[..] {
        [host, pane, pid, at] => (host, pane, pid, at, false),
        [host, pane, pid, at, "go"] => (host, pane, pid, at, true),
        _ => return Err("ERR usage\n".into()),
    };
    let Ok(pane) = pane.parse::<u32>() else {
        return Err("ERR usage\n".into());
    };
    let caller = pid.parse::<u32>().ok().zip(at.parse::<u32>().ok());
    // role:NAME: that role's confirmed holder's conversation; else a conversation id itself, as asks.reviewer takes one (F2 of 30 Dec: a role
    // waits for every machine's agent to say its roles, and a machine asleep on an older agent kept every restart refused)
    let Some(by) = config.restart_by.as_deref() else {
        return Err("ERR not_restarter unset\n".into());
    };
    let by_role;
    let (id, holder) = match by.strip_prefix("role:") {
        Some(name) => {
            by_role = role_reviewer(toasting, name);
            match &by_role {
                Some(c) => (c.id(), Some(c)),
                None => return Err("ERR not_restarter no_holder\n".into()),
            }
        }
        None => (by, None),
    };
    let Some(local) = hosts.iter().position(|h| h.local) else {
        return Err("ERR not_here\n".into());
    };
    if hosts[local].name != host {
        return Err("ERR not_here\n".into());
    }
    // the reviewer's rule, under this machine's state alone; the pane's privacy from the same answer, the inbox's lock after it is let go
    let (refused, seen) = {
        let here = lock(&states[local]);
        let last = here.last.as_ref().map(|(r, _)| r);
        let seen = last.and_then(|r| {
            let server = r.server.as_ref().map(|s| (s.pid, s.start_time))?;
            Some((server, r.panes.iter().find(|p| p.pane_id == pane)?.clone()))
        });
        (
            crate::asks::not_reviewer_by(Some(id), holder, last, caller),
            seen,
        )
    };
    match refused {
        Some("twice") => return Err("ERR not_restarter twice\n".into()),
        Some("other") => return Err("ERR not_restarter other\n".into()),
        Some(_) => return Err("ERR not_restarter unknown\n".into()),
        None => {}
    }
    if crate::asks::reviews_itself(Some(pane), caller) {
        return Err("ERR not_restarter self\n".into());
    }
    if !caller.is_some_and(|(_, at)| asked_from_pane(config, at, asker)) {
        return Err("ERR not_restarter outside\n".into());
    }
    let Some((server, p)) = seen else {
        return Err("ERR no_pane\n".into());
    };
    let private = lock(&toasting.asks).marks.covers(host, server, &p)
        || crate::private::group_private(&config.asks_private_groups, p.group.as_deref());
    if private {
        return Err("ERR private\n".into());
    }
    Ok(Asked {
        pane,
        session: p.claude_session,
        window: p.window_id,
        server: format!("{}-{}", server.0, server.1),
        host: hosts[local].clone(),
        go,
    })
}

/// What restart_in let through, for the thread.
struct Asked {
    pane: u32,
    session: String,
    window: u32,
    /// `#{pid}-#{start_time}` of this machine's server in that poll.
    server: String,
    host: Host,
    /// The restart itself, not only its checks.
    go: bool,
}

/// One restart's checks at a time: a transcript of days is read whole, so they run on a thread of their own, past the answer's write
/// timeout, and another restart meanwhile is told so.
static RESTARTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `ok`, then `check NAME<TAB>SAID`, `give FLAG<TAB>WORD`, `refused NAME` lines, on facts read now; `ERR changed` where the pane's
/// conversation is not the one whose privacy was judged on the poll. With `go` (the restart itself, `restart::go`) its `step` lines and its `outcome` follow.
fn restart_checks(config: &Config, a: &Asked) -> String {
    let (pane, polled, window) = (a.pane, a.session.as_str(), a.window);
    let facts = crate::restart::gather(config, pane);
    // the conversation and the window whose privacy was judged (a pane joined into a private tab keeps its conversation)
    if facts
        .pane
        .as_ref()
        .is_some_and(|p| p.session != polled || p.window != format!("@{window}"))
    {
        return "ERR changed\n".into();
    }
    let d = crate::restart::decide(&facts);
    let mut out = String::from("ok\n");
    for (name, said) in &d.checks {
        out.push_str(&format!("check {name}\t{said}\n"));
    }
    for (flag, word) in &d.give {
        out.push_str(&format!("give {flag}\t{word}\n"));
    }
    if let Some(r) = d.refused {
        out.push_str(&format!("refused {r}\n"));
        return out;
    }
    let word = |flag: &str| {
        d.give
            .iter()
            .find(|(f, _)| *f == flag)
            .map(|(_, w)| w.clone())
    };
    let (Some(model), Some(effort), Some(mode)) =
        (word("--model"), word("--effort"), d.mode.clone())
    else {
        out.push_str("refused give\n");
        return out;
    };
    let g = crate::restart::Go {
        config,
        host: &a.host,
        server: a.server.clone(),
        pane,
        session: a.session.clone(),
        model,
        effort,
        mode,
        seal: facts.seal,
    };
    // the dry run meets every refusal the restart knows before its TERM: the lease, the works, the shell, the words
    if !a.go {
        let (steps, refused, by_hand) = crate::restart::before_term(&g);
        for (name, said) in &steps {
            out.push_str(&format!("check {name}\t{said}\n"));
        }
        if let Some(name) = refused {
            out.push_str(&format!("refused {name}\n"));
        }
        if let Some(h) = by_hand {
            out.push_str(&format!("resume\t{h}\n"));
        }
        return out;
    }
    let (steps, outcome) = crate::restart::go(&g);
    for (name, said) in &steps {
        out.push_str(&format!("step {name}\t{said}\n"));
    }
    match outcome {
        crate::restart::Outcome::Restarted => out.push_str("outcome restarted\t\n"),
        crate::restart::Outcome::RestartedBut(why) => {
            out.push_str(&format!("outcome restarted_but\t{why}\n"))
        }
        crate::restart::Outcome::Refused(step, why) => {
            out.push_str(&format!("outcome refused\t{step}: {why}\n"))
        }
        crate::restart::Outcome::Stopped(step, why) => {
            out.push_str(&format!("outcome stopped\t{step}: {why}\n"))
        }
    }
    out
}

/// `daneel restart clear`'s request after its header: `CALLER_PID CALLER_PANE`. From a person only, never an agent's pane, by the kernel's word
/// for who asks (the socket's peer pid), not by its environment (the audit, H1: an agent could drop $TMUX and $TMUX_PANE): from a pane, the
/// asking process runs in that pane and the pane is a plain shell's (daneel role's rule); from no pane, the asking process runs in no pane
/// of this machine's terminal server. The stop file goes: `ok cleared`, or `ok none`.
fn restart_clear_in(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    args: &str,
    asker: Option<u32>,
) -> &'static str {
    let mut f = args.split(' ');
    let (Some(pid), Some(at), None) = (f.next(), f.next(), f.next()) else {
        return "ERR usage\n";
    };
    let claim = caller_in(pid, at);
    if ((pid, at) != ("-", "-") && claim.is_none()) || !person(config, hosts, states, claim, asker)
    {
        return "ERR refused\n";
    }
    let Some(file) = crate::terminal::state_path(crate::restart::STOP_FILE) else {
        return "ERR refused\n";
    };
    match std::fs::remove_file(file) {
        Ok(()) => "ok cleared\n",
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "ok none\n",
        Err(_) => "ERR refused\n",
    }
}

/// `daneel restart clear`: `true` the stop file was there and is gone.
pub fn restart_clear_now(
    config: &Config,
    runtime: &Path,
    caller: Option<(u32, u32)>,
) -> Result<bool, Error> {
    let (pid, at) = caller.map_or_else(
        || ("-".to_owned(), "-".to_owned()),
        |(p, a)| (p.to_string(), a.to_string()),
    );
    let line = format!(
        "{} {pid} {at}\n",
        request("restart-clear", config).trim_end()
    );
    let said = ask_line(&line, runtime, 4 * PEER_TIMEOUT)
        .map_err(|e| Error::new(Code::NoService, format!("no service answers: {e}")))?;
    match said.as_slice() {
        b"ok cleared\n" => Ok(true),
        b"ok none\n" => Ok(false),
        b"ERR refused\n" => Err(Error::new(
            Code::Refused,
            "only a person takes the stop file away: run in a shell's pane of this machine (one with no agent in it) or a terminal outside tmux; never from an agent's pane, nor by a program that left the pane it ran in",
        )),
        _ => Err(Error::new(
            Code::NoService,
            "the service does not take it: restart it (it is older, or its configuration changed)",
        )),
    }
}

/// the far tabs being closed now (`HOST/SERVER/@W`), each until its close is said done or `FAR_CLOSE_HOLD` has passed. The service
/// answers each peer on a thread of its own: two yeses over one tab at once (a double press, the menu's and the door's) find it here, and
/// the second leaves it (`busy`), so that a tab is closed once and said once.
static FAR_CLOSING: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
/// Longer than a close takes: the machines side by side, each machine's chunks one after another, a chunk within 5 s and 250 ms a tab (21 s for
/// 64), and the yes's words hold about 5 chunks: 105 s at worst.
const FAR_CLOSE_HOLD: Duration = Duration::from_secs(300);

/// `daneel bar-menu close`'s far part, after its header: `CALLER_PID CALLER_PANE place|claim|done KEY…`. `place` and `claim` from a person
/// only, by the kernel's word for who asks (restart clear's rule, `person`): a guard against a slip, no boundary (any program of this user can
/// log in there by itself). `place`: `ok person`. `claim`: each key held for this close, `ok`, or `ERR busy KEY…` (those held by another
/// close; none taken then). `done`: the keys let go, `ok`.
fn far_close_in(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    args: &str,
    asker: Option<u32>,
) -> String {
    let mut f = args.split(' ');
    let (Some(pid), Some(at), Some(op)) = (f.next(), f.next(), f.next()) else {
        return "ERR usage\n".to_owned();
    };
    let keys: Vec<&str> = f.collect();
    let key_ok = |k: &&str| {
        let mut p = k.split('/');
        matches!(
            (p.next(), p.next(), p.next(), p.next()),
            (Some(h), Some(s), Some(w), None)
                if daneel_core::config::valid_name(h)
                    && !s.is_empty()
                    && s.bytes().all(|b| b.is_ascii_digit() || b == b'-')
                    && w.strip_prefix('@').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        )
    };
    if keys.len() > 1024 || !keys.iter().all(key_ok) || (op != "place" && keys.is_empty()) {
        return "ERR usage\n".to_owned();
    }
    if op == "done" {
        lock(&FAR_CLOSING).retain(|(k, _)| !keys.contains(&k.as_str()));
        return "ok\n".to_owned();
    }
    if op != "place" && op != "claim" {
        return "ERR usage\n".to_owned();
    }
    let claim = caller_in(pid, at);
    if ((pid, at) != ("-", "-") && claim.is_none()) || !person(config, hosts, states, claim, asker)
    {
        return "ERR refused\n".to_owned();
    }
    if op == "place" {
        return "ok person\n".to_owned();
    }
    let now = Instant::now();
    let mut held = lock(&FAR_CLOSING);
    held.retain(|(_, at)| now.duration_since(*at) < FAR_CLOSE_HOLD);
    let busy: Vec<&str> = keys
        .iter()
        .copied()
        .filter(|k| held.iter().any(|(h, _)| h == k))
        .collect();
    if !busy.is_empty() {
        return format!("ERR busy {}\n", busy.join(" "));
    }
    held.extend(keys.iter().map(|k| ((*k).to_owned(), now)));
    "ok\n".to_owned()
}

/// What the service said of a far close's place or claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FarClaim {
    Ok,
    /// Not a person's place: an agent's pane, or a program that left the pane it ran in.
    Refused,
    /// Those keys are being closed by another yes.
    Busy(Vec<String>),
}

/// `far_close_in` asked: `op` place, claim or done, the caller as `daneel restart clear` gives it.
pub fn far_close_now(
    config: &Config,
    runtime: &Path,
    caller: Option<(u32, u32)>,
    op: &str,
    keys: &[String],
) -> Result<FarClaim, Error> {
    let (pid, at) = caller.map_or_else(
        || ("-".to_owned(), "-".to_owned()),
        |(p, a)| (p.to_string(), a.to_string()),
    );
    let mut line = format!(
        "{} {pid} {at} {op}",
        request("far-close", config).trim_end()
    );
    for k in keys {
        line.push(' ');
        line.push_str(k);
    }
    line.push('\n');
    let said = ask_line(&line, runtime, 4 * PEER_TIMEOUT)
        .map_err(|e| Error::new(Code::NoService, format!("no service answers: {e}")))?;
    let said = String::from_utf8_lossy(&said);
    match said.as_ref() {
        "ok\n" | "ok person\n" => Ok(FarClaim::Ok),
        "ERR refused\n" => Ok(FarClaim::Refused),
        s if s.starts_with("ERR busy ") && s.ends_with('\n') => Ok(FarClaim::Busy(
            s["ERR busy ".len()..s.len() - 1]
                .split(' ')
                .map(str::to_owned)
                .collect(),
        )),
        _ => Err(Error::new(
            Code::NoService,
            "the service does not take it: restart it (it is older, or its configuration changed)",
        )),
    }
}

/// What `daneel restart --dry-run` hears: each check and what it said, what a resume would be given, the first refusal.
pub struct RestartSaid {
    pub checks: Vec<(String, String)>,
    pub give: Vec<(String, String)>,
    pub refused: Option<String>,
    /// The dry run's command that would bring the conversation back by hand (none from an older service, or where a check refused).
    pub resume: Option<String>,
    /// The restart's steps (`go` only), each with what it said.
    pub steps: Vec<(String, String)>,
    /// `restarted`, `restarted_but`, `refused` or `stopped`, and its words (`go` only).
    pub outcome: Option<(String, String)>,
}

/// The longest a restart takes in the service: the checks, the lease, the end (20 s), the release (150 s), the new Claude (90 s).
// the checks (a transcript read whole, 30 s at most: restart::READ_FOR), the lease (10 s), the works (10 s), the end (20 s and its margin, 20 s), the release (150 s, its last
// ask 10 s more), the respawn (asked again for 5 s, an ask in flight then and the last one 10 s each, the unmark after them 10 s: 35 s), the
// new Claude (90 s, each look 2 s), the lease and ps again (15 s), the compare's mode from the transcript's end (30 s at most), and a margin: 480 s, by the
// constants (the audit, M1: 330 was under that sum; 420 before the two reads had a bound of their own, 30 Dec). Past it the client says the restart may
// still be going on.
pub(crate) const RESTART_MOST: Duration = Duration::from_secs(480);

/// The longest the dry run takes: the checks (2 s and 2 s of tmux, a transcript read whole: 30 s at most), the lease (10 s), the works (10 s), the person
/// (2 s), what runs beside (2 s of tmux, 5 s of ps), the shell (2 s), Claude's folder (2 s), the last look (2 s and 2 s of tmux), and a margin (the audit of 30 Dec: 30 s was under the lease and the
/// works with the checks).
const RESTART_CHECKS_MOST: Duration = Duration::from_secs(90);

pub fn restart_now(
    config: &Config,
    runtime: &Path,
    host: &str,
    pane: u32,
    caller: Option<(u32, u32)>,
    go: bool,
) -> Result<RestartSaid, Error> {
    let (pid, at) = caller.map_or_else(
        || ("-".to_owned(), "-".to_owned()),
        |(p, a)| (p.to_string(), a.to_string()),
    );
    let line = format!(
        "{} {host} {pane} {pid} {at}{}\n",
        request("restart", config).trim_end(),
        if go { " go" } else { "" }
    );
    // a transcript of days is read whole: seconds, not a poll's time; a restart minutes
    let said = ask_line(
        &line,
        runtime,
        if go {
            RESTART_MOST
        } else {
            RESTART_CHECKS_MOST
        },
    )
    .map_err(|e| {
        if go
            && matches!(
                e.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            )
        {
            Error::new(
                Code::RestartStopped,
                format!(
                    "no answer within {} s: the restart may still be going on; look at the pane",
                    RESTART_MOST.as_secs()
                ),
            )
        } else {
            Error::new(Code::NoService, format!("no service answers: {e}"))
        }
    })?;
    let said = String::from_utf8_lossy(&said);
    let who = |why: &str| Error::new(Code::NotRestarter, why.to_owned());
    match said.lines().next().unwrap_or("") {
        "ok" => {}
        "ERR not_restarter unset" => {
            return Err(who(
                "restart.by is not set: no session is restarted in place",
            ));
        }
        "ERR not_restarter no_holder" => {
            return Err(who(
                "nobody holds the role restart.by names now, or its holder is not confirmed yet (daneel role); restart.by may name a conversation id instead",
            ));
        }
        "ERR not_restarter other" => {
            return Err(who(
                "this pane is not the pane restart.by names (its role's holder, or its conversation)",
            ));
        }
        "ERR not_restarter twice" => {
            return Err(who(
                "another pane carries the conversation restart.by names too: nothing is restarted until one of them is gone",
            ));
        }
        "ERR not_restarter self" => return Err(who("a pane never restarts its own session")),
        "ERR not_restarter outside" => {
            return Err(who(
                "this process does not run in the pane its $TMUX_PANE names: run it in that pane itself",
            ));
        }
        "ERR not_restarter unknown" => {
            return Err(who(
                "the service does not know this pane as one of this machine's (a new pane is known after the next poll)",
            ));
        }
        "ERR not_here" => {
            return Err(Error::new(
                Code::Usage,
                format!("{host} is not this machine: a session is restarted in place only here"),
            ));
        }
        "ERR no_pane" => {
            return Err(Error::new(
                Code::PaneGone,
                format!("the last poll of {host} shows no pane {pane}"),
            ));
        }
        "ERR busy" => {
            return Err(Error::new(
                Code::Refused,
                "another restart's checks are running: try again in a moment",
            ));
        }
        "ERR changed" => {
            return Err(Error::new(
                Code::Refused,
                format!(
                    "pane {pane}'s conversation changed since the last poll: try again after the next one"
                ),
            ));
        }
        "ERR private" => {
            return Err(Error::new(
                Code::Refused,
                format!(
                    "pane {pane} is private (asks.private_groups or its tab's mark): it is not restarted from another pane"
                ),
            ));
        }
        _ => {
            return Err(Error::new(
                Code::NoService,
                "the service does not take it: restart it (it is older, or its configuration changed)",
            ));
        }
    }
    let mut r = RestartSaid {
        checks: Vec::new(),
        give: Vec::new(),
        refused: None,
        resume: None,
        steps: Vec::new(),
        outcome: None,
    };
    for l in said.lines().skip(1) {
        if let Some(c) = l.strip_prefix("step ") {
            let (n, v) = c.split_once('\t').unwrap_or((c, ""));
            r.steps.push((n.to_owned(), v.to_owned()));
            continue;
        }
        if let Some(c) = l.strip_prefix("outcome ") {
            let (n, v) = c.split_once('\t').unwrap_or((c, ""));
            r.outcome = Some((n.to_owned(), v.to_owned()));
            continue;
        }
        if let Some(c) = l.strip_prefix("check ") {
            let (n, v) = c.split_once('\t').unwrap_or((c, ""));
            r.checks.push((n.to_owned(), v.to_owned()));
        } else if let Some(g) = l.strip_prefix("give ") {
            let (n, v) = g.split_once('\t').unwrap_or((g, ""));
            r.give.push((n.to_owned(), v.to_owned()));
        } else if let Some(x) = l.strip_prefix("refused ") {
            r.refused = Some(x.to_owned());
        } else if let Some(x) = l.strip_prefix("resume\t") {
            r.resume = Some(x.to_owned());
        }
    }
    Ok(r)
}

/// Board 44 + ANSWER d5a-park (b): the same trouble for a person this long, and the host is parked. Not on the first one: an agent replaced
/// during a deploy is "not installed" for a moment.
const PARK_AFTER: Duration = Duration::from_secs(30);

/// Since when the host has had this trouble for a person, by its code. A fault a retry may mend in between changes nothing (DeepSeek audit:
/// a host between a refused login and timeouts would never park); only an answer (`None`, by the caller) or another trouble for a person do.
fn person_since(was: Option<(Code, Instant)>, e: &Error, now: Instant) -> Option<(Code, Instant)> {
    if !e.needs_person() {
        return was;
    }
    match was {
        Some((c, since)) if c == e.code => Some((c, since)),
        _ => Some((e.code, now)),
    }
}

/// Board 44's Check again (`C`): a try it asked for that fails as before says so, or C would look like it did nothing. Not after a try that
/// came by time or by a change of the ssh files: nobody asked. `was`: the trouble before it, and whether that was for a person.
fn says_still(was: Option<(Code, bool)>, e: &Error, asked: bool) -> bool {
    asked && e.needs_person() && was == Some((e.code, true))
}

fn parks(person: Option<(Code, Instant)>, now: Instant) -> bool {
    person.is_some_and(|(_, since)| now.saturating_duration_since(since) >= PARK_AFTER)
}

/// A file as seen: (time of change, size, inode) of what it points to, and (time of change, inode) of the link itself. Home Manager and NixOS
/// files are links into the Nix store, whose times are all 1: a switch changes the link.
type Stamp = Option<((SystemTime, u64, u64), Option<(SystemTime, u64)>)>;

fn stamp(p: &Path) -> Stamp {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(p).ok()?;
    let link = std::fs::symlink_metadata(p)
        .ok()
        .filter(|l| l.file_type().is_symlink())
        .map(|l| (l.modified().unwrap_or(UNIX_EPOCH), l.ino()));
    Some(((m.modified().unwrap_or(UNIX_EPOCH), m.len(), m.ino()), link))
}

/// What a person changes to mend a parked host: known_hosts, the ssh config, the key the service logs in with. Looked at every 5 s while one
/// is parked, by size and time of change.
struct SshFiles {
    paths: Vec<PathBuf>,
    seen: Vec<Stamp>,
    at: Option<Instant>,
}

impl SshFiles {
    const EVERY: Duration = Duration::from_secs(5);

    fn of(config: &Config) -> SshFiles {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let at_home = |p: &str| -> Option<PathBuf> {
            match p.strip_prefix("~/") {
                Some(rest) => home.as_ref().map(|h| h.join(rest)),
                None => Some(PathBuf::from(p)),
            }
        };
        let mut paths: Vec<PathBuf> =
            ["~/.ssh/known_hosts", "~/.ssh/known_hosts2", "~/.ssh/config"]
                .into_iter()
                .chain(["/etc/ssh/ssh_known_hosts", "/etc/ssh/ssh_config"])
                .filter_map(at_home)
                .collect();
        paths.extend(config.ssh_config.as_deref().and_then(at_home));
        paths.extend(config.ssh_identity.as_deref().and_then(at_home));
        let seen = vec![None; paths.len()];
        SshFiles {
            paths,
            seen,
            at: None,
        }
    }

    /// Whether any of them changed since the last look, at most every 5 s; the first look only notes them.
    fn changed(&mut self, now: Instant) -> bool {
        if self
            .at
            .is_some_and(|at| now.saturating_duration_since(at) < Self::EVERY)
        {
            return false;
        }
        let first = self.at.is_none();
        self.at = Some(now);
        let mut any = false;
        for (p, seen) in self.paths.iter().zip(&mut self.seen) {
            let now = stamp(p);
            any |= *seen != now;
            *seen = now;
        }
        any && !first
    }

    /// The next look only notes what is there (a host parked again, maybe days later).
    fn forget(&mut self) {
        self.at = None;
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Woke {
    Time,
    Suspended,
    /// "Connect now" (board 27), or a doctor that reached the host.
    Poked,
    /// A parked host's ssh files changed.
    Files,
}

/// Sleeps until `end`, but not through the machine's own sleep (as soon as that is over, also if it came earlier, since `start` and `boot`),
/// and not past a poke: looked at every `step` (250 ms for a host that fails, so that "Connect now" is within a quarter of a second).
fn sleep_unless_suspended(
    start: Instant,
    boot: Duration,
    end: Instant,
    step: Duration,
    poked: &dyn Fn() -> Option<Woke>,
) -> Woke {
    loop {
        let now = Instant::now();
        if was_suspended(now - start, since_boot().saturating_sub(boot)) {
            return Woke::Suspended;
        }
        if let Some(w) = poked() {
            return w;
        }
        if now >= end {
            return Woke::Time;
        }
        std::thread::sleep((end - now).min(step));
    }
}

/// The two clocks only part while the machine is suspended.
fn was_suspended(running: Duration, total: Duration) -> bool {
    total > running + Duration::from_secs(1)
}

/// How old a host's answer may be and still be counted (`Limit::answer`), for doctor's look at the service's answer.
pub(crate) fn answer_limit(config: &Config) -> Duration {
    age_limit(config).answer
}

/// Older than any poll could leave it: the machine was suspended.
fn age_limit(config: &Config) -> Limit {
    // a failure's stamp is written after tailscale.program and `ssh -G` have run (each up to its deadline): meanwhile the last one ages
    let asked = if config.tailscale_program.is_some() {
        2 * asleep::DEADLINE
    } else {
        Duration::ZERO
    };
    Limit {
        answer: config.poll_interval + config.poll_timeout + Duration::from_secs(1) + asked,
        retry: config.reconnect.max,
        parked: config.reconnect.parked,
    }
}

/// Board 24, "count goes up": each count that rose since `was` is bold until `at` + `bold_for`, by the service's own clock.
fn rose(
    until: &mut [Option<Instant>; 4],
    was: Option<[usize; 4]>,
    now: [usize; 4],
    at: Instant,
    bold_for: Duration,
) {
    let Some(was) = was else { return };
    for i in 0..4 {
        if now[i] > was[i] {
            until[i] = Some(at + bold_for);
        }
    }
}

/// Which counts are bold at `at`: those whose end is still ahead.
fn bold_at(until: &[Option<Instant>; 4], at: Instant) -> [bool; 4] {
    until.map(|u| u.is_some_and(|u| at < u))
}

/// The plain line, and the bar; `orders`: the inbox's that the bar marks. `room`: for the bar, cut to `bar::room` (status::fit).
fn status_now(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    orders: usize,
    room: Option<usize>,
) -> (String, status::Bar) {
    let (now, limit) = (since_boot(), age_limit(config));
    // a file of 40 bytes, read at each bar (the status line writes it at its renders); before the hosts' locks, and only with a host here
    let limits = hosts
        .iter()
        .any(|h| h.local)
        .then(crate::limits::path)
        .flatten()
        .and_then(|f| crate::limits::read(&f, unix_now()))
        .map(|l| crate::limits::chip(&l, config.bar.limits_warn));
    let held: Vec<_> = states.iter().map(lock).collect();
    // another machine's chip from what its agent last sent (usage2), while it counts
    let far: Vec<Option<String>> = hosts
        .iter()
        .zip(&held)
        .map(|(h, s)| {
            // only beside an answer in date and no error shown (the row's own rule below: one poll missed shows nothing): a host lost
            // or down says that, not its plan
            let shown = s
                .error
                .as_ref()
                .is_some_and(|(e, _)| s.misses >= 2 || s.asleep.is_some() || e.needs_person());
            (!h.local && !shown && s.is_current(now, limit))
                .then(|| far_limits(s))
                .flatten()
                .map(|l| crate::limits::chip(&l, config.bar.limits_warn))
        })
        .collect();
    // `date +%z` only while a host is down, which is when a time is shown
    let utc = if held.iter().any(|s| s.down.is_some() || s.asleep.is_some()) {
        crate::clock::utc_offset_cached()
    } else {
        0
    };
    let rows: Vec<HostStatus> = hosts
        .iter()
        .zip(&held)
        .enumerate()
        .map(|(i, (h, s))| {
            let last = s.last.as_ref().filter(|_| s.is_current(now, limit));
            HostStatus {
                host: &h.name,
                label: s.alias.as_deref().unwrap_or(&h.name),
                counts: last.map(|(r, _)| counted(r, &s.snoozed, unix_now())),
                rejected: last.map_or(0, |(r, _)| r.rejected),
                panes: last.map_or(0, |(r, _)| r.panes.len()),
                // One poll missed is not shown yet (board 24); what a person must fix is, at once.
                error: s
                    .error
                    .as_ref()
                    .filter(|(e, _)| s.misses >= 2 || s.asleep.is_some() || e.needs_person())
                    .map(|(e, _)| e),
                age: s.last.as_ref().map(|(_, at)| now.saturating_sub(*at)),
                stale: crate::Stale::of(config),
                down: s.down,
                utc,
                tick: (config.bar.motion != daneel_core::config::Motion::Off).then(unix_now),
                back: config.bar.motion == daneel_core::config::Motion::Full
                    && s.back.is_some_and(|b| b.elapsed() < BACK_TINT),
                asleep: s.asleep,
                limits: if h.local {
                    limits.as_deref()
                } else {
                    far[i].as_deref()
                },
            }
        })
        .collect();
    let own = config.self_name.as_deref();
    let mut bar = status::bar_marked(&rows, own, config.bar.counts_fixed, orders);
    // the view tabs' host tags (bar.nix hostLabel): `␞NAME␟ALIAS` records; a label has neither mark (config::valid_label), and a name is
    // [a-z0-9-]: neither ends a record or means anything in the format's regex
    bar.aliases.push('␞');
    for (h, s) in hosts.iter().zip(&held) {
        if let Some(a) = &s.alias {
            let _ = write!(bar.aliases, "{}␟{a}␞", h.name);
        }
    }
    let at = unix_now();
    bar.snoozed.push(' ');
    for (h, s) in hosts.iter().zip(&held) {
        let Some((r, _)) = s.last.as_ref().filter(|_| s.is_current(now, limit)) else {
            continue;
        };
        for z in s.snoozed.iter().filter(|z| holds(z, r, at)) {
            let _ = if h.local {
                write!(bar.snoozed, "%{} ", z.pane)
            } else {
                write!(
                    bar.snoozed,
                    "{}/{}-{}/{} ",
                    h.name, z.server.0, z.server.1, z.pane
                )
            };
        }
    }
    let mut line = status::line(&rows);
    if let Some(room) = room {
        status::fit(room, &mut line, &mut bar, |max| {
            status::lean(&rows, own, orders, max)
        });
    }
    // none (or none left by the cut): empty, not a blank, so that the bar's test of the variable (bar.nix askMark) fails and no tab looks
    // for its pane (until 2026-12-26 it was a blank, which tmux takes for true: every tab looked)
    if bar.snoozed == " " {
        bar.snoozed.clear();
    }
    (line, bar)
}

/// The panes whose state is in doubt, for DANEEL_DOUBT in DANEEL_SNOOZED's form (` %5 host-b/PID-START/7 `, `status_now`), or empty: the
/// tabs whose word is an ended agent's (`ended_panes`, by window), which the bar's tab mark reads from @claude or the view's title and
/// would draw as live; dim, as the panel's faint row of an ended one. The quiet rule (an ask or a working pane that has printed nothing for a while)
/// waits for a measured day, and its tests for daneel-lab's printing fakes (`redraws_then_quiet`, `spins_then_stops`). Empty, not a
/// blank: the bar tests the variable before it looks for a pane. Only answers in date, as the snoozes.
fn doubted_now(hosts: &[&Host], states: &[Mutex<State>], config: &Config) -> String {
    let (now, limit) = (since_boot(), age_limit(config));
    let mut out = String::new();
    for (h, s) in hosts.iter().zip(states) {
        let s = lock(s);
        if let Some((r, _)) = s.last.as_ref().filter(|_| s.is_current(now, limit)) {
            ended_panes(&mut out, (!h.local).then_some(h.name.as_str()), r);
        }
    }
    if !out.is_empty() {
        out.push(' ');
    }
    out
}

/// `doubted_now`'s entries of one answer, each ` %PANE` (this machine's) or ` HOST/PID-START/PANE`; each once (a session group lists a pane
/// in each session). Both kinds of tab draw a word of the window, not of one pane, so a window is judged whole (audits, 28 Dec):
/// - this machine's tab is tested by its ACTIVE pane (`#{pane_id}` in a window's format) and says the most urgent word of its panes
///   (bar.nix urgentText: ask > error > done > busy), else the active pane's own: its active pane is named when the most urgent word is
///   only ended panes', or none is urgent and the active pane is ended. A live ask beside an ended pane is never dimmed.
/// - another machine's tab is a view of its whole window (agent link-window) tested by the pane it was opened for (@daneel_target), and its
///   title says the word of that window's active pane (agent VIEW_TITLE): every pane of the window is named when its active pane is ended.
///
/// A pane counts as ended by what runs in it whatever its word (one the wire does not know, `blocked:foo`, still draws an ask). A word the
/// wire refuses (a `-` or `_` in it, more than 64 bytes) reaches nobody here and ranks as none, though the bar may draw it: outside the
/// documented words. A view follows the window it linked; a target pane moved since to another window (break-pane there) is judged in
/// its new one.
fn ended_panes(out: &mut String, host: Option<&str>, r: &Reply) {
    let Some(server) = r.server.as_ref() else {
        return;
    };
    let mut windows: Vec<Judged> = Vec::new();
    for p in &r.panes {
        if p.state.is_empty() && !p.pane_active {
            continue;
        }
        let gone = !p.state.is_empty()
            && daneel_core::state::judge(
                &p.command,
                Some(daneel_core::state::AgentState::Done),
                p.dead,
                p.agent_start,
                p.front_alone,
            )
            .degree
                == daneel_core::state::Degree::Ended;
        let k = match windows.iter().position(|w| w.window == p.window_id) {
            Some(k) => k,
            None => {
                windows.push(Judged {
                    window: p.window_id,
                    live: 0,
                    gone: 0,
                    active: None,
                });
                windows.len() - 1
            }
        };
        let (w, rank) = (&mut windows[k], urgency(&p.state));
        if gone {
            w.gone = w.gone.max(rank);
        } else {
            w.live = w.live.max(rank);
        }
        if p.pane_active {
            w.active = Some((p.pane_id, gone));
        }
    }
    for w in &windows {
        let (id, live, gone) = (w.window, w.live, w.gone);
        let Some((pane, active_gone)) = w.active else {
            continue;
        };
        match host {
            None if gone > live || (gone == 0 && live == 0 && active_gone) => {
                let _ = write!(out, " %{pane}");
            }
            None => {}
            Some(h) if active_gone => {
                for (i, p) in r.panes.iter().enumerate() {
                    if p.window_id == id && !r.panes[..i].iter().any(|q| q.pane_id == p.pane_id) {
                        let _ = write!(
                            out,
                            " {h}/{}-{}/{}",
                            server.pid, server.start_time, p.pane_id
                        );
                    }
                }
            }
            Some(_) => {}
        }
    }
}

/// One window of an answer as its tab draws it (`ended_panes`).
struct Judged {
    window: u32,
    /// the most urgent word of its live panes, and of its ended ones (`urgency`)
    live: u8,
    gone: u8,
    /// its active pane, and whether that one is ended with a word
    active: Option<(u32, bool)>,
}

/// How urgent a hook's word is in a tab of several panes, as bar.nix paneLetter and urgentText rank it: ask (blocked*, ask) 4, error 3,
/// done 2, busy (working, busy) 1; any other word 0, which draws no window word.
fn urgency(word: &str) -> u8 {
    match word {
        w if w.starts_with("blocked") || w == "ask" => 4,
        "error" => 3,
        "done" => 2,
        "working" | "busy" => 1,
        _ => 0,
    }
}

fn socket_path(runtime: &Path) -> PathBuf {
    runtime.join("daneel/s/client")
}

/// The layout's lock pairs that versions before kept in the state dir, one pair a tmux server that ever ran (bar_layout.rs `lock_dir`): removed
/// once at the start. Only an empty plain file of exactly that name goes; nothing else, nothing below.
fn remove_old_layout_locks(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let old = |name: &[u8]| {
        name.len() == 28
            && name.starts_with(b"layout-")
            && (name.ends_with(b".lock") || name.ends_with(b".wait"))
            && name[7..23]
                .iter()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
    };
    let mut removed = 0;
    for e in entries.flatten() {
        if !old(e.file_name().as_encoded_bytes()) {
            continue;
        }
        let path = e.path();
        // lstat: a link of that name is not followed and stays
        let plain = std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len() == 0);
        if plain && std::fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    removed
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

/// A peer's request: one line of MAX_REQUEST bytes at most, read within `within` whatever the pace of its bytes (TimedOut past it).
fn read_request(peer: &UnixStream, within: Duration) -> std::io::Result<String> {
    let end = Instant::now() + within;
    let mut got = Vec::with_capacity(256);
    let mut buf = [0u8; 4096];
    let mut r = peer;
    while (got.len() as u64) < MAX_REQUEST {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        r.set_read_timeout(Some(left.min(PEER_TIMEOUT)))?;
        let want = buf.len().min((MAX_REQUEST - got.len() as u64) as usize);
        let n = match r.read(&mut buf[..want]) {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            // a read's own timeout (EAGAIN on Linux) is the same cut as the whole request's: one kind for both (a drip of 200 ms was now and
            // then past 500 ms on two busy CPUs, slow-rounds)
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                return Err(std::io::ErrorKind::TimedOut.into());
            }
            Err(e) => return Err(e),
        };
        if n == 0 {
            break;
        }
        // what comes after the line is not read: one request a connection
        if let Some(k) = buf[..n].iter().position(|&c| c == b'\n') {
            got.extend_from_slice(&buf[..=k]);
            break;
        }
        got.extend_from_slice(&buf[..n]);
    }
    String::from_utf8(got).map_err(|_| std::io::ErrorKind::InvalidData.into())
}

/// To `ls` it says nothing, so that the hosts are asked directly, unless it knows about every one of them now; to `ls … host NAME` that
/// host's alone, or `none` while it does not know that one now.
#[allow(
    clippy::too_many_arguments,
    reason = "the service's shared parts, each its own lock"
)]
fn answer(
    mut peer: UnixStream,
    config: &Config,
    running: &str,
    hosts: &[&Host],
    states: &[Mutex<State>],
    changed: &Changed,
    toasting: &Toasting,
    log: &Log,
) -> std::io::Result<()> {
    peer.set_write_timeout(Some(PEER_TIMEOUT))?;
    let got = read_request(&peer, REQUEST_TIME)?;
    let mut ask_text = false;
    // `ls … host NAME` (cached_host): that host's answer alone
    let mut only: Option<usize> = None;
    match got {
        g if g == request("ls", config) => {}
        g if g.ends_with('\n') && g.starts_with(&host_request(config, "")) => {
            let name = g[host_request(config, "").len()..].trim_end_matches('\n');
            let Some(i) = hosts.iter().position(|h| h.name == name) else {
                return Ok(());
            };
            only = Some(i);
        }
        g if g == request_q("ls", config, true) => ask_text = true,
        g if g == request("status", config) => {
            return peer.write_all(status_now(config, hosts, states, 0, None).0.as_bytes());
        }
        g if g == request("panel", config) || g == request_q("panel", config, true) => {
            let on = g.ends_with(&format!(" {ASK_TEXT}\n"));
            let text = panel_text(config, hosts, states, toasting, on);
            return peer.write_all(text.as_bytes());
        }
        // `daneel asks`, `daneel wait`: with the caller, or without from a CLI of before (asks_in)
        g if g == request("asks", config)
            || (g.ends_with('\n')
                && g.starts_with(&format!("{} ", request("asks", config).trim_end()))) =>
        {
            let rest = g.trim_end_matches('\n').splitn(3, ' ').nth(2).unwrap_or("");
            let asker = daneel_sys::peer_pid(std::os::fd::AsFd::as_fd(&peer)).ok();
            let text = asks_in(config, hosts, states, toasting, rest, asker);
            return peer.write_all(text.as_bytes());
        }
        // `daneel find`: which of the found conversations this caller does not get (found_in)
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("found", config).trim_end())) =>
        {
            let rest = g.trim_end_matches('\n').splitn(3, ' ').nth(2).unwrap_or("");
            let asker = daneel_sys::peer_pid(std::os::fd::AsFd::as_fd(&peer)).ok();
            let said = found_in(config, hosts, states, toasting, rest, asker);
            return peer.write_all(said.as_bytes());
        }
        // `daneel wait state`: one pane's state and its host's freshness, read only (pane_in)
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("pane", config).trim_end())) =>
        {
            let rest = g.trim_end_matches('\n').splitn(3, ' ').nth(2).unwrap_or("");
            let said = pane_in(config, hosts, states, toasting, rest);
            return peer.write_all(said.as_bytes());
        }
        // `daneel role`: a role kept by the service and put on this machine's pane (role_in)
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("role", config).trim_end())) =>
        {
            let rest = g.trim_end_matches('\n').splitn(3, ' ').nth(2).unwrap_or("");
            let asker = daneel_sys::peer_pid(std::os::fd::AsFd::as_fd(&peer)).ok();
            let said = role_in(config, hosts, states, toasting, log, rest, asker);
            if said.starts_with("ok") {
                changed.notify();
            }
            return peer.write_all(said.as_bytes());
        }
        // `daneel private`: a mark kept in the ask inbox only (private_in)
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("private", config).trim_end())) =>
        {
            let rest = g.trim_end_matches('\n').splitn(3, ' ').nth(2).unwrap_or("");
            let asker = daneel_sys::peer_pid(std::os::fd::AsFd::as_fd(&peer)).ok();
            let said = private_in(config, hosts, states, toasting, log, rest, asker);
            return peer.write_all(said.as_bytes());
        }
        g if g == request("budget", config) => {
            let cut = *lock(&toasting.cut);
            return peer.write_all(cut.to_wire().as_bytes());
        }
        // `daneel restart clear`: the stop file away, from a person only
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("restart-clear", config).trim_end())) =>
        {
            let rest = g.trim_end_matches('\n').splitn(3, ' ').nth(2).unwrap_or("");
            let asker = daneel_sys::peer_pid(std::os::fd::AsFd::as_fd(&peer)).ok();
            return peer.write_all(restart_clear_in(config, hosts, states, rest, asker).as_bytes());
        }
        // a far Close's place, claim and release, from a person only (far_close_in)
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("far-close", config).trim_end())) =>
        {
            let rest = g.trim_end_matches('\n').splitn(3, ' ').nth(2).unwrap_or("");
            let asker = daneel_sys::peer_pid(std::os::fd::AsFd::as_fd(&peer)).ok();
            return peer.write_all(far_close_in(config, hosts, states, rest, asker).as_bytes());
        }
        // `daneel restart`: the checks of a restart in place (restart_in); the asker as the kernel says it, as for review
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("restart", config).trim_end())) =>
        {
            let rest = g.trim_end_matches('\n').splitn(3, ' ').nth(2).unwrap_or("");
            let asker = daneel_sys::peer_pid(std::os::fd::AsFd::as_fd(&peer)).ok();
            let asked = match restart_in(config, hosts, states, toasting, rest, asker) {
                Ok(a) => a,
                Err(said) => return peer.write_all(said.as_bytes()),
            };
            // what can fail before the flag is taken: a flag taken and left would refuse every later restart until the service restarts
            peer.set_write_timeout(Some(Duration::from_secs(30)))?;
            let mut told = peer.try_clone()?;
            if RESTARTING.swap(true, std::sync::atomic::Ordering::AcqRel) {
                return told.write_all(b"ERR busy\n");
            }
            let config = config.clone();
            let spawned = std::thread::Builder::new()
                .name("restart".into())
                .spawn(move || {
                    // given back however the thread ends (an unwinding panic in a test build too)
                    struct Free;
                    impl Drop for Free {
                        fn drop(&mut self) {
                            RESTARTING.store(false, std::sync::atomic::Ordering::Release);
                        }
                    }
                    let _free = Free;
                    let said = restart_checks(&config, &asked);
                    drop(peer.write_all(said.as_bytes()));
                });
            if spawned.is_err() {
                // no thread left: the closure is dropped unrun, and the flag given back here; the caller is told
                RESTARTING.store(false, std::sync::atomic::Ordering::Release);
                return told.write_all(b"ERR busy\n");
            }
            return Ok(());
        }
        // `daneel review`: kept in the ask inbox only (review_in)
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("review", config).trim_end())) =>
        {
            let rest = g.trim_end_matches('\n').splitn(3, ' ').nth(2).unwrap_or("");
            // the kernel's word for who asks, taken before anything else is read of it (a pid of its own a peer cannot choose)
            let asker = daneel_sys::peer_pid(std::os::fd::AsFd::as_fd(&peer)).ok();
            let said = review_in(config, hosts, states, toasting, log, rest, asker);
            // kept: the panel's next answer and the bar show it at once
            if said == "ok\n" {
                changed.notify();
            }
            return peer.write_all(said.as_bytes());
        }
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("snooze", config).trim_end())) =>
        {
            let said = snooze_in(
                hosts,
                states,
                g.trim_end().splitn(3, ' ').nth(2).unwrap_or(""),
            );
            changed.notify();
            return peer.write_all(said.as_bytes());
        }
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("connect", config).trim_end())) =>
        {
            let name = g.trim_end().splitn(3, ' ').nth(2).unwrap_or("");
            let said: &[u8] = match hosts.iter().position(|h| h.name == name) {
                Some(i) => {
                    lock(&states[i]).poke = true;
                    b"ok\n"
                }
                None => b"ERR no_host\n",
            };
            return peer.write_all(said);
        }
        // `daneel alias`: NAME, a blank and the alias (nothing: the name again), checked here as the configuration checks it
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("alias", config).trim_end())) =>
        {
            let rest = g.trim_end_matches('\n').splitn(3, ' ').nth(2).unwrap_or("");
            let (name, text) = rest.split_once(' ').unwrap_or((rest, ""));
            let said: &[u8] = match hosts.iter().position(|h| h.name == name) {
                None => b"ERR no_host\n",
                Some(_) if !text.is_empty() && !daneel_core::config::valid_label(text) => {
                    b"ERR label\n"
                }
                Some(i) => {
                    lock(&states[i]).alias =
                        (!text.is_empty() && text != name).then(|| text.to_owned());
                    changed.notify();
                    b"ok\n"
                }
            };
            return peer.write_all(said);
        }
        // `daneel bar remote`: SHOW and the chosen hosts, `,` between them (none: nothing after the blank), checked as the configuration checks
        // bar.remote.*: a show of the three, each host once and one of the configuration's
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("remote", config).trim_end())) =>
        {
            let rest = g.trim_end_matches('\n').splitn(3, ' ').nth(2).unwrap_or("");
            let said: &[u8] = match remote_shown(rest, hosts) {
                Some(shown) => {
                    *lock(&toasting.remote) = Some(shown);
                    changed.notify();
                    b"ok\n"
                }
                None => b"ERR remote\n",
            };
            return peer.write_all(said);
        }
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("toast", config).trim_end())) =>
        {
            let said = toast_in(toasting, g.trim_end().splitn(3, ' ').nth(2).unwrap_or(""));
            changed.notify();
            return peer.write_all(said.as_bytes());
        }
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("dismiss", config).trim_end())) =>
        {
            let client = g.trim_end().splitn(3, ' ').nth(2).unwrap_or("");
            let mut q = lock(&toasting.queue);
            let pid = q.1.iter().find(|c| c.name == client).map(|c| c.pid);
            let gone = pid.is_some_and(|p| q.0.dismiss(p));
            drop(q);
            changed.notify();
            return peer.write_all(if gone { b"ok\n" } else { b"ERR none\n" });
        }
        // `ID,ID,…`: what the panel showed in its list of missed ones, now seen
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("missed", config).trim_end())) =>
        {
            let ids = clear_ids(g.trim_end().splitn(3, ' ').nth(2).unwrap_or(""));
            lock(&toasting.missed).clear(&ids);
            return peer.write_all(b"ok\n");
        }
        // an action's outcome, for the missed list: a JSON object (`told`)
        g if g.ends_with('\n')
            && g.starts_with(&format!("{} ", request("told", config).trim_end())) =>
        {
            let said = match told_in(hosts, g.trim_end().splitn(3, ' ').nth(2).unwrap_or("")) {
                Some(e) => {
                    lock(&toasting.missed).tell(e);
                    changed.notify();
                    "ok\n"
                }
                None => "ERR usage\n",
            };
            return peer.write_all(said.as_bytes());
        }
        g if g.starts_with("panel ") => {
            return peer.write_all(panel::other_config().to_string().as_bytes());
        }
        // Without the hash: what the service runs is what is asked, whatever the asker's configuration.
        g if g == "config\n" => return peer.write_all(running.as_bytes()),
        _ => return Ok(()),
    }
    let (now, limit) = (since_boot(), age_limit(config));
    // before the hosts' states, let go first: the order is a state, then the inbox (the poll loop's see_asks), never the other way
    let privacy = ask_text.then(|| lock(&toasting.asks).privacy());
    // a file read, before the hosts' locks
    let here = crate::limits::here();
    let mut report = {
        // every host's state, or with `only` that host's alone (its lock only)
        let held: Vec<_> = hosts
            .iter()
            .zip(states)
            .enumerate()
            .filter(|(i, _)| only.is_none_or(|o| o == *i))
            .map(|(_, (h, s))| (*h, lock(s)))
            .collect();
        // every answer current, or nothing (the asker asks the hosts itself); one host's: `none`, which no service of before says
        if !held.iter().all(|(_, s)| s.is_current(now, limit)) {
            return if only.is_some() {
                peer.write_all(b"none\n")
            } else {
                Ok(())
            };
        }
        let rows: Vec<Row> = held
            .iter()
            .map(|(h, s)| {
                let mut r = row(h, s, now);
                if h.local {
                    r.limits = here;
                }
                r
            })
            .collect();
        let mut r = render(&rows, Source::Service, privacy.as_ref());
        r.push_data("bar_budget", status::Cut::json(Some(*lock(&toasting.cut))));
        r
    };
    report.push_data("limits", crate::limits::json(here.as_ref()));
    peer.write_all(report.to_wire().as_bytes())
}

/// The panes of an answer that ask or erred and did not in the answer before (by pane, on the same tmux server): none on a first
/// answer, or after the server changed (a restart is not news of each pane).
fn newly_waiting<'a>(before: Option<&Reply>, now: &'a Reply) -> Vec<&'a daneel_proto::Pane> {
    use daneel_core::state::AgentState;
    let (Some(before), Some(server)) = (before, now.server.as_ref()) else {
        return Vec::new();
    };
    if before.server.as_ref() != Some(server) {
        return Vec::new();
    }
    // by believe: an agent that has ended is no news
    let waits = |p: &daneel_proto::Pane| match daneel_core::state::believe(p).state {
        Some(AgentState::Blocked(_)) => Some(0),
        Some(AgentState::Error) => Some(1),
        _ => None,
    };
    let mut out: Vec<&daneel_proto::Pane> = Vec::new();
    for p in &now.panes {
        let Some(k) = waits(p) else { continue };
        // each pane once: a session group lists it in each session
        if out.iter().any(|q| q.pane_id == p.pane_id) {
            continue;
        }
        // back from ended with the word it had (Ctrl-Z, then fg: a shell in front meanwhile, measured with the lab's fake agent) is the
        // same ask, no news
        let resumed = |b: &daneel_proto::Pane| {
            b.state == p.state
                && daneel_core::state::believe(b).degree == daneel_core::state::Degree::Ended
        };
        if !before
            .panes
            .iter()
            .any(|b| b.pane_id == p.pane_id && (waits(b) == Some(k) || resumed(b)))
        {
            out.push(p);
        }
    }
    out
}

/// Whether the answer before is the one just before: not after the host was lost, failed, was parked, or this machine slept (audit D5e:
/// it can be hours old then, and every ask since would be a toast).
fn fresh_before(held: &State, came_back: bool, resumed: bool) -> bool {
    !came_back && !resumed && held.error.is_none() && !held.parked
}

/// A toast that a pane newly asks or erred, and where that pane is: its window on this machine, its view tabs' @daneel_target.
struct News {
    toast: crate::toast::Toast,
    /// This machine's pane: its window is a window of the clients' own tmux.
    local: bool,
    window: u32,
    session: String,
    target: String,
    /// For the missed list: the host's name, its server, the pane, the window's index and name, and what it asks.
    item: (
        String,
        (u32, u64),
        u32,
        i64,
        String,
        daneel_infra::notify::Kind,
    ),
}

/// The key `next` is on, for the toast: tmux's (`@daneel_key_next_at`) when it says one, else keys.prefix.next's; `None`: none.
fn next_key(config: &Config, at: &str) -> Option<String> {
    if !at.is_empty() {
        return Some(at.to_owned());
    }
    config
        .prefix_keys
        .all()
        .nth(1)
        .and_then(|(_, k)| k)
        .map(str::to_owned)
}

/// ANSWER d5e (2), board 47: "! laptop 4 mobile asks permission · prefix a goes there" for what newly asks or erred, with the key `next`
/// is on (`next`; without that part when it has none); not for a snoozed pane, nor a kind notify.on leaves out. One subject a host: a burst of
/// them is one toast, the latest (audit: they piled up).
fn agent_news(
    notify: daneel_core::config::NotifySettings,
    label: &str,
    host: &Host,
    before: Option<&Reply>,
    now: &Reply,
    snoozed: &[Snooze],
    next: Option<&str>,
) -> Vec<News> {
    use daneel_core::state::AgentState;
    let fresh = newly_waiting(before, now);
    if fresh.is_empty() {
        return Vec::new();
    }
    let unix = unix_now();
    let server = now
        .server
        .as_ref()
        .map_or((0, 0), |v| (v.pid, v.start_time));
    let mut out = Vec::new();
    for p in fresh {
        let state = daneel_core::state::believe(p).state;
        let (glyph, words, bit) = match state {
            Some(AgentState::Error) => ('✗', daneel_i18n::help::LEGEND_ERROR.get().to_owned(), 2),
            _ => (
                '!',
                state.and_then(AgentState::block).map_or_else(
                    || daneel_i18n::help::LEGEND_ASKS.get().to_owned(),
                    |b| format!("{} {b}", daneel_i18n::help::LEGEND_ASKS.get()),
                ),
                1,
            ),
        };
        if notify.on & bit == 0
            || snoozed
                .iter()
                .any(|z| z.pane == p.pane_id && holds(z, now, unix))
        {
            continue;
        }
        out.push(News {
            toast: crate::toast::Toast {
                kind: crate::toast::Kind::Host,
                glyph,
                subject: format!("{label} ·"),
                text: match next {
                    Some(k) => daneel_i18n::client::PREFIX_GOES_THERE
                        .fill(&[&label, &p.window_index, &p.window_name, &words, &k])
                        .to_string(),
                    None => daneel_i18n::client::NEWS
                        .fill(&[&label, &p.window_index, &p.window_name, &words])
                        .to_string(),
                },
            },
            local: host.local,
            window: p.window_id,
            session: p.session.clone(),
            target: format!("{}/{}-{}/{}", host.name, server.0, server.1, p.pane_id),
            item: (
                host.name.clone(),
                server,
                p.pane_id,
                i64::from(p.window_index),
                p.window_name.clone(),
                match state {
                    Some(AgentState::Error) => daneel_infra::notify::Kind::Error,
                    _ => daneel_infra::notify::Kind::Asks,
                },
            ),
        });
    }
    out
}

/// To each client whose bar has the hosts line, that is not held (do-not-disturb, a rename, the away line), and that does not look at the
/// pane: its window (this machine's pane) or a view tab of it (another machine's). Measured on 3.7b: list-clients gives each client's own
/// current window and that window's @daneel_target. Without an answer from tmux, nothing (a toast to somebody who looks at it is worse).
fn tell_news(
    config: &Config,
    toasting: &Toasting,
    news: &[News],
) -> Option<Vec<(u32, u32, String)>> {
    let looking = crate::bar::looking(config)?;
    let mut q = lock(&toasting.queue);
    let to: Vec<u32> =
        q.1.iter()
            .filter(|c| c.shows && !c.held)
            .map(|c| c.pid)
            .collect();
    let ms = toasting.ms();
    let mut told = Vec::new();
    for n in news {
        let mut any = false;
        for pid in &to {
            let sees = looking.iter().any(|(p, window, target)| {
                p == pid && (*target == n.target || (n.local && *window == n.window))
            });
            if !sees {
                q.0.push(ms, Some(*pid), &n.toast);
                any = true;
            }
        }
        if any {
            told.push(n);
        }
    }
    drop(q);
    if told.is_empty() {
        return Some(looking);
    }
    let (unix, mut missed) = (unix_now(), lock(&toasting.missed));
    for n in told {
        missed.add(entry_of_news(n, unix));
    }
    Some(looking)
}

/// The missed list's entry for a toast that was shown.
fn entry_of_news(n: &News, unix: i64) -> crate::missed::Entry {
    let (host, server, pane, window, name, kind) = n.item.clone();
    crate::missed::Entry {
        id: 0,
        host,
        server,
        pane,
        window,
        session: n.session.clone(),
        name,
        kind,
        at: unix,
        left: false,
        told: None,
    }
}

/// Whether `see_views` asks tmux who looks at what: not more often than the bar is renewed (every host poll wakes `keep_bar`, and an audit took
/// a `list-clients` a second out of it), a pass that asked already (`tell_news`) having done it.
fn view_look_due(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|t| now.saturating_duration_since(t) >= bar::RENEW)
}

/// A client that shows a view tab of another machine's pane has seen what was missed there (`List::seen`, from that machine's snapshot, cannot
/// know). Only while an entry of another machine is listed: this machine's are `List::seen`'s. `fetched`: what `tell_news` found in this pass.
fn see_views(
    config: &Config,
    hosts: &[&Host],
    toasting: &Toasting,
    fetched: Option<Vec<(u32, u32, String)>>,
    last: &mut Option<Instant>,
) {
    let remote =
        lock(&toasting.missed).has_remote(|h| hosts.iter().any(|x| x.local && x.name == h));
    if !remote {
        return;
    }
    let now = Instant::now();
    let looking = match fetched {
        Some(l) => l,
        None if view_look_due(*last, now) => match crate::bar::looking(config) {
            Some(l) => l,
            // a tmux that does not answer is asked again at the next renewal, not at every wake
            None => {
                *last = Some(now);
                return;
            }
        },
        None => return,
    };
    *last = Some(now);
    let showing: Vec<u32> = lock(&toasting.queue)
        .1
        .iter()
        .filter(|c| c.shows)
        .map(|c| c.pid)
        .collect();
    let targets: Vec<&str> = looking
        .iter()
        .filter(|(p, _, t)| !t.is_empty() && showing.contains(p))
        .map(|(_, _, t)| t.as_str())
        .collect();
    lock(&toasting.missed).seen_by_target(&targets);
}

/// The same for an item that a desktop notification listed; none for a key that does not parse.
fn entry_of_item(i: &daneel_infra::notify::Item, unix: i64) -> Option<crate::missed::Entry> {
    let (host, server, pane) = crate::missed::parse_key(&i.key)?;
    Some(crate::missed::Entry {
        id: 0,
        host: host.to_owned(),
        server,
        pane,
        window: i.window,
        session: i.session.clone(),
        name: i.name.clone(),
        kind: i.kind,
        at: unix,
        left: false,
        told: None,
    })
}

/// The window (`2 name`) of this machine's one pane of that conversation; none where two panes have it (which one the order is for is not
/// known here) or its host has not answered.
fn local_pane(
    hosts: &[&Host],
    states: &[Mutex<State>],
    config: &Config,
    conversation: &str,
) -> Option<String> {
    let (now, limit) = (since_boot(), age_limit(config));
    let (_, s) = hosts.iter().zip(states).find(|(h, _)| h.local)?;
    let s = lock(s);
    let (r, _) = s.last.as_ref().filter(|_| s.is_current(now, limit))?;
    pane_of_conversation(&r.panes, conversation)
}

/// A session group lists a pane once in each of its sessions: one pane still.
fn pane_of_conversation(panes: &[daneel_proto::Pane], conversation: &str) -> Option<String> {
    let mut of = panes
        .iter()
        .filter(|p| crate::inbox::agent_of(p).is_some_and(|a| a.1 == conversation));
    let first = of.next()?;
    of.all(|p| p.pane_id == first.pane_id)
        .then(|| format!("{} {}", first.window_index, first.window_name))
}

/// Whether some client shows toasts and is not held. The list at hand is up to bar::RENEW old, and a toast for a client that has left since
/// is lost for good: when it names one, tmux is asked again (`fresh`) and the answer kept.
fn heard(
    queue: &Mutex<(crate::toast::Toasts, Vec<bar::Client>)>,
    fresh: impl FnOnce() -> Option<Vec<bar::Client>>,
) -> bool {
    let hears = |c: &[bar::Client]| c.iter().any(|c| c.shows && !c.held);
    if !hears(&lock(queue).1) {
        return false;
    }
    let Some(now) = fresh() else { return false };
    let any = hears(&now);
    lock(queue).1 = now;
    any
}

fn order_toast(o: &crate::inbox::Marked, pane: Option<&str>) -> crate::toast::Toast {
    use daneel_i18n::panelview as pv;
    let place = match (&o.project, pane) {
        (Some(p), _) if o.act == "start" => pv::INBOX_NEW_IN.fill(&[p]).to_string(),
        (_, Some(pane)) => pane.to_owned(),
        _ => pv::INBOX_SESSION.get().to_owned(),
    };
    crate::toast::Toast {
        kind: crate::toast::Kind::Host,
        glyph: '✉',
        subject: "inbox".to_owned(),
        text: daneel_i18n::client::ORDER_WAITS
            .fill(&[&o.act, &place])
            .to_string(),
    }
}

/// A host toast for every client (board 23: "server lost · retrying", "server back online"), one subject per host so the second replaces the
/// first.
fn host_toast(toasting: &Toasting, glyph: char, host: &str, text: &str) {
    let t = crate::toast::Toast {
        kind: crate::toast::Kind::Host,
        glyph,
        subject: host.to_owned(),
        text: text.to_owned(),
    };
    lock(&toasting.queue).0.push(toasting.ms(), None, &t);
}

/// `CLIENT KIND GLYPH SUBJECT␟TEXT`: a toast for that client (`-`: every client). What to answer: `ok`, or `ERR` and why.
fn toast_in(toasting: &Toasting, args: &str) -> &'static str {
    let mut f = args.splitn(4, ' ');
    let (Some(client), Some(kind), Some(glyph), Some(rest)) =
        (f.next(), f.next(), f.next(), f.next())
    else {
        return "ERR usage\n";
    };
    let mut g = glyph.chars();
    let (Some(kind), Some(glyph), None, Some((subject, text))) = (
        crate::toast::Kind::parse(kind),
        g.next(),
        g.next(),
        rest.split_once('␟'),
    ) else {
        return "ERR usage\n";
    };
    if !"✗⚠●◐◆?›".contains(glyph) || rest.len() > TOAST_BYTES {
        return "ERR usage\n";
    }
    let toast = crate::toast::Toast {
        kind,
        glyph,
        subject: subject.to_owned(),
        text: text.to_owned(),
    };
    let ms = toasting.ms();
    let mut q = lock(&toasting.queue);
    let to = if client == "-" {
        None
    } else {
        match q.1.iter().find(|c| c.name == client) {
            Some(c) if c.shows => Some(c.pid),
            // no hosts line on that client: the caller says it with tmux's message
            Some(_) => return "ERR no_slot\n",
            None => return "ERR no_client\n",
        }
    };
    q.0.push(ms, to, &toast);
    "ok\n"
}

/// A toast's subject or text as the socket takes it: no control character or ␟, at most `most` bytes, cut with `…` (audit D3 L6: cut, not
/// refused; the bar shows 48 cells of it anyway).
fn toast_field(s: &str, most: usize) -> String {
    let mut out = String::new();
    for c in s.chars().filter(|c| !c.is_control() && *c != '␟') {
        if out.len() + c.len_utf8() > most {
            // String::truncate panics off a char boundary: find one first
            let mut n = most.saturating_sub('…'.len_utf8()).min(out.len());
            while !out.is_char_boundary(n) {
                n -= 1;
            }
            out.truncate(n);
            out.push('…');
            break;
        }
        out.push(c);
    }
    out
}

/// A toast through the service (board 23), for one client or every one; `Err` when there is none, or an older one that does not know toasts:
/// the caller says it otherwise.
pub fn toast(
    config: &Config,
    runtime: &Path,
    client: Option<&str>,
    t: &crate::toast::Toast,
) -> Result<(), Error> {
    let subject = toast_field(&t.subject, 64);
    let text = toast_field(&t.text, TOAST_BYTES - subject.len() - '␟'.len_utf8());
    let line = format!(
        "{} {} {} {} {}␟{}\n",
        request("toast", config).trim_end(),
        client.unwrap_or("-"),
        match t.kind {
            crate::toast::Kind::Failure => "failure",
            crate::toast::Kind::Host => "host",
            crate::toast::Kind::Result => "result",
            crate::toast::Kind::Hint => "hint",
        },
        t.glyph,
        subject,
        text,
    );
    let said = ask_line(&line, runtime, 4 * PEER_TIMEOUT)
        .map_err(|e| Error::new(Code::NoService, format!("no toast: {e}")))?;
    match String::from_utf8_lossy(&said).trim_end() {
        "ok" => Ok(()),
        other => Err(Error::new(Code::NoService, format!("no toast: {other:?}"))),
    }
}

/// The pane an outcome is about.
#[derive(Clone, Copy, Debug)]
pub struct OutcomeAt<'a> {
    pub host: &'a str,
    /// Its tmux server there, `PID-START`.
    pub server: &'a str,
    pub pane: u32,
    pub window: i64,
    pub name: &'a str,
}

/// An action's outcome into the service's missed list (missed.rs `tell`): `short` for the list's line, `whole` to be read in the panel.
/// `Err` when there is no service, or an older one: the caller says all of it where it can.
pub fn told(
    config: &Config,
    runtime: &Path,
    at: &OutcomeAt<'_>,
    failed: bool,
    short: &str,
    whole: &str,
) -> Result<(), Error> {
    let o = Value::object([
        ("host", Value::from(at.host)),
        ("server", Value::from(at.server)),
        ("pane", Value::Int(i64::from(at.pane))),
        ("window", Value::Int(at.window)),
        ("name", Value::from(toast_field(at.name, 256).as_str())),
        ("failed", Value::Bool(failed)),
        ("short", Value::from(toast_field(short, 64).as_str())),
        (
            "whole",
            Value::from(toast_field(whole, TOLD_BYTES).as_str()),
        ),
    ]);
    let line = format!("{} {o}\n", request("told", config).trim_end());
    let said = ask_line(&line, runtime, 4 * PEER_TIMEOUT)
        .map_err(|e| Error::new(Code::NoService, format!("not kept: {e}")))?;
    match String::from_utf8_lossy(&said).trim_end() {
        "ok" => Ok(()),
        other => Err(Error::new(Code::NoService, format!("not kept: {other:?}"))),
    }
}

/// `told`'s object as the service takes it: a host of its own, texts without control characters, within their limits.
fn told_in(hosts: &[&Host], json: &str) -> Option<crate::missed::Entry> {
    let v = daneel_json::parse(json).ok()?;
    let s = |k: &str| v.get(k).and_then(Value::as_str);
    let n = |k: &str| v.get(k).and_then(Value::as_i64);
    let (pid, start) = s("server")?.split_once('-')?;
    let host = hosts.iter().find(|h| Some(h.name.as_str()) == s("host"))?;
    let (short, whole) = (s("short")?, s("whole")?);
    if short.is_empty() || whole.is_empty() {
        return None;
    }
    Some(crate::missed::Entry {
        id: 0,
        host: host.name.clone(),
        server: (pid.parse().ok()?, start.parse().ok()?),
        pane: u32::try_from(n("pane")?).ok()?,
        window: n("window")?,
        session: String::new(),
        name: toast_field(s("name")?, 256),
        kind: if v.get("failed")?.as_bool()? {
            daneel_infra::notify::Kind::Error
        } else {
            daneel_infra::notify::Kind::Done
        },
        at: unix_now(),
        left: false,
        told: Some(crate::missed::Told {
            short: toast_field(short, 64),
            whole: toast_field(whole, TOLD_BYTES),
        }),
    })
}

/// A right click on a client's toast: it goes (board 23). `Err` when there was none, or no service that knows toasts.
pub fn dismiss_toast(config: &Config, runtime: &Path, client: &str) -> Result<(), Error> {
    let client: String = client
        .chars()
        .filter(|c| !c.is_control() && *c != ' ')
        .collect();
    let line = format!("{} {client}\n", request("dismiss", config).trim_end());
    let said = ask_line(&line, runtime, 4 * PEER_TIMEOUT)
        .map_err(|e| Error::new(Code::NoService, format!("no toast: {e}")))?;
    match String::from_utf8_lossy(&said).trim_end() {
        "ok" => Ok(()),
        other => Err(Error::new(Code::NoService, format!("no toast: {other:?}"))),
    }
}

/// `HOST PID-START PANE MINUTES`; 0 minutes ends a snooze. What to answer: `ok`, or `ERR` and why.
fn snooze_in(hosts: &[&Host], states: &[Mutex<State>], args: &str) -> &'static str {
    let mut f = args.split(' ');
    let (Some(host), Some(server), Some(pane), Some(minutes), None) =
        (f.next(), f.next(), f.next(), f.next(), f.next())
    else {
        return "ERR usage\n";
    };
    let server = server
        .split_once('-')
        .and_then(|(p, t)| Some((p.parse::<u32>().ok()?, t.parse::<u64>().ok()?)));
    let (Some(server), Ok(pane), Ok(minutes)) =
        (server, pane.parse::<u32>(), minutes.parse::<i64>())
    else {
        return "ERR usage\n";
    };
    if !(0..=24 * 60).contains(&minutes) {
        return "ERR usage\n";
    }
    let Some(i) = hosts.iter().position(|h| h.name == host) else {
        return "ERR no_host\n";
    };
    let mut held = lock(&states[i]);
    let held = &mut *held;
    if minutes == 0 {
        let before = held.snoozed.len();
        held.snoozed
            .retain(|z| !(z.server == server && z.pane == pane));
        return if held.snoozed.len() < before {
            "ok\n"
        } else {
            "ERR not_snoozed\n"
        };
    }
    let asks = held.last.as_ref().and_then(|(r, _)| {
        let on = r.server.as_ref().map(|s| (s.pid, s.start_time)) == Some(server);
        let p = r.panes.iter().find(|p| on && p.pane_id == pane)?;
        matches!(
            daneel_core::state::believe(p).state,
            Some(AgentState::Blocked(_))
        )
        .then(|| p.state.clone())
    });
    let Some(state) = asks else {
        return "ERR not_asking\n";
    };
    held.snoozed
        .retain(|z| !(z.server == server && z.pane == pane));
    held.snoozed.push(Snooze {
        server,
        pane,
        state,
        until: unix_now() + minutes * 60,
    });
    "ok\n"
}

fn row<'a>(host: &'a Host, state: &'a State, now: Duration) -> Row<'a> {
    Row {
        host: &host.name,
        error: state.error.as_ref().map(|(e, _)| e),
        reply: state.last.as_ref().map(|(r, _)| r),
        age: state.last.as_ref().map(|(_, at)| now.saturating_sub(*at)),
        snoozed: state
            .last
            .as_ref()
            .map_or_else(Vec::new, |(r, _)| held(r, &state.snoozed, unix_now())),
        since: &state.since,
        asleep_since: state.asleep,
        unanswered_since: state.unanswered,
        limits: (!host.local).then(|| far_limits(state)).flatten(),
    }
}

/// Another machine's limits as its agent last sent them, while they count (`State::limits`).
fn far_limits(state: &State) -> Option<crate::limits::Limits> {
    let (line, came) = state.limits.as_ref()?;
    let now = unix_now();
    // the agent sends only a line written within 30 minutes; asked once a minute, so one not asked again for FAR_KEEP is not known: at most
    // about 33 minutes old, as this machine's (audit, 28 Dec)
    (now.saturating_sub(*came) <= FAR_KEEP).then(|| crate::limits::parse(line, *came, now))?
}

/// How long another machine's limits count after they came (`far_limits`): three of the usage thread's asks.
const FAR_KEEP: i64 = 180;

/// `ask_text`: the panel asked with panel.ask_text on (ASK_TEXT), and each asking pane gets its question, but a private one's. Anything else
/// that reads this answer (a notification's button) asks without.
fn panel_text(
    config: &Config,
    hosts: &[&Host],
    states: &[Mutex<State>],
    toasting: &Toasting,
    ask_text: bool,
) -> String {
    let (now, limit) = (since_boot(), age_limit(config));
    // before the hosts' states, let go first: the order is a state, then the inbox (the poll loop's see_asks), never the other way
    let (reviews, privacy) = {
        let inbox = lock(&toasting.asks);
        (inbox.reviews(), ask_text.then(|| inbox.privacy()))
    };
    let held: Vec<_> = states.iter().map(lock).collect();
    let at = unix_now();
    let rows = hosts.iter().zip(&held).map(|(h, s)| {
        let server = s
            .last
            .as_ref()
            .and_then(|(r, _)| r.server.as_ref())
            .map(|v| (v.pid, v.start_time));
        let snoozed = s
            .snoozed
            .iter()
            .filter(|z| Some(z.server) == server && z.until > at)
            .map(|z| (z.pane, z.until))
            .collect();
        (row(h, s, now), s.is_current(now, limit), snoozed, s.down)
    });
    let mut wire = panel::to_wire(rows, crate::Stale::of(config), privacy.as_ref());
    let missed = lock(&toasting.missed).to_json(|name| {
        let i = hosts.iter().position(|h| h.name == name)?;
        held[i].last.as_ref().map(|(r, _)| r)
    });
    // an id live on any host's last answer is not ended, whichever host's list has it (audit: one host's answer alone was believed)
    let ended = lock(&toasting.ended).to_json(|id| {
        held.iter().any(|s| {
            s.last
                .as_ref()
                .is_some_and(|(r, _)| r.panes.iter().any(|p| p.claude_session == id))
        })
    });
    if let Value::Object(o) = &mut wire {
        o.push(("missed".to_owned(), missed));
        o.push(("ended".to_owned(), ended));
    }
    let local = hosts.iter().find(|h| h.local).map(|h| h.name.as_str());
    crate::usage::on_rows(&mut wire, local, &lock(&toasting.usage), since_boot());
    crate::asks::on_rows(&mut wire, &reviews, |name| {
        let i = hosts.iter().position(|h| h.name == name)?;
        let (r, _) = held[i].last.as_ref()?;
        r.server.as_ref().map(|v| (v.pid, v.start_time))
    });
    wire.to_string()
}

/// The host is asked `usage`: its last poll answered, that answer is current, and its agent lists the verb.
fn offers_usage(s: &State, now: Duration, limit: Limit) -> bool {
    s.error.is_none()
        && s.down.is_none()
        && s.is_current(now, limit)
        && s.last.as_ref().is_some_and(|(r, _)| r.agent.can("usage"))
}

fn ask(verb: &str, config: &Config, runtime: &Path, limit: Duration) -> std::io::Result<Vec<u8>> {
    ask_line(&request(verb, config), runtime, limit)
}

fn ask_line(line: &str, runtime: &Path, limit: Duration) -> std::io::Result<Vec<u8>> {
    let mut s = UnixStream::connect(socket_path(runtime))?;
    s.set_read_timeout(Some(limit))?;
    s.set_write_timeout(Some(limit))?;
    s.write_all(line.as_bytes())?;
    let mut b = Vec::new();
    s.read_to_end(&mut b)?;
    Ok(b)
}

/// What `config diff` hears from the service.
pub enum Running {
    /// No service, or a socket nobody answers on.
    None,
    /// One older than `config diff`: it answers nothing.
    Older,
    Values(daneel_json::Value),
}

/// What the running service runs, key by key.
pub fn running(runtime: &Path) -> Running {
    match ask_line("config\n", runtime, PEER_TIMEOUT) {
        Ok(b) if b.is_empty() => Running::Older,
        Ok(b) => parse_bytes(&b).map_or(Running::Older, Running::Values),
        Err(_) => Running::None,
    }
}

/// What the running service last cut of the bar to fit tmux's list; `None` when there is none, or it is older and does not say.
pub(crate) fn budget(config: &Config, runtime: &Path) -> Option<status::Cut> {
    let said = ask("budget", config, runtime, PEER_TIMEOUT).ok()?;
    status::Cut::from_wire(std::str::from_utf8(&said).ok()?)
}

/// `ls` from a running service; `None` when there is none, or it does not answer as expected, and the hosts have to be asked directly.
pub fn cached(config: &Config, runtime: &Path) -> Option<Report> {
    cached_with(config, runtime, false)
}

/// The request of one host's `ls` (`cached_host`), `host` empty for its words before the name.
fn host_request(config: &Config, host: &str) -> String {
    format!("{} host {host}", request("ls", config).trim_end())
}

/// `cached` of one host: its last answer, whatever the others' are. A view needs its own host only, and the service's `ls` answers nothing
/// while any host has not answered yet or its answer is old (`is_current`): a view kept no keys to find its pane again by, and looked for
/// it in vain (measured 1 Jan on the builders: 7 of 62 views). `None` when the service does not know that host now (`none`) or does not
/// answer; only a service of before, which answers this request with nothing, is asked `cached` then.
pub fn cached_host(config: &Config, runtime: &Path, host: &str) -> Option<Report> {
    let line = format!("{}\n", host_request(config, host));
    match ask_line(&line, runtime, PEER_TIMEOUT).ok()? {
        b if b.is_empty() => cached(config, runtime),
        b if b == b"none\n" => None,
        b => Report::from_wire(parse_bytes(&b).ok()?),
    }
}

/// As `cached`, for `daneel ls`: with panel.ask_text each asking pane has its question.
pub fn cached_with(config: &Config, runtime: &Path, ask_text: bool) -> Option<Report> {
    let line = request_q("ls", config, ask_text);
    Report::from_wire(parse_bytes(&ask_line(&line, runtime, PEER_TIMEOUT).ok()?).ok()?)
}

/// `daneel asks`: the open asks of the running service, oldest first, the id its next one gets, and how many private ones it left out for
/// `caller` (`asks::caller_from`; none: it might be the reviewer).
pub fn asks_now(
    config: &Config,
    runtime: &Path,
    caller: Option<(u32, u32)>,
) -> Result<crate::asks::Listing, Error> {
    let (pid, at) = caller.map_or_else(
        || ("-".to_owned(), "-".to_owned()),
        |(p, a)| (p.to_string(), a.to_string()),
    );
    // panel.ask_text: each ask's question (ASK_TEXT); without it the service gives none, and none from an answer is kept (a service that
    // gives it anyway)
    let on = config.open.ask_text;
    let line = format!(
        "{} {pid} {at}{}{}\n",
        request("asks", config).trim_end(),
        if on { " " } else { "" },
        if on { ASK_TEXT } else { "" }
    );
    match ask_line(&line, runtime, 4 * PEER_TIMEOUT) {
        Ok(b) => parse_bytes(&b)
            .ok()
            .and_then(|v| {
                let (mut asks, next) = crate::asks::from_wire(&v)?;
                if !on {
                    for a in &mut asks {
                        a.question = None;
                    }
                }
                let private = crate::asks::private_of(&v);
                Some(crate::asks::Listing {
                    asks,
                    next,
                    private,
                    withheld: crate::asks::withheld_of(&v),
                })
            })
            .ok_or_else(|| {
                Error::new(
                    Code::NoService,
                    "the service does not answer it: restart it (it is older, or its configuration changed)",
                )
            }),
        Err(e) => Err(Error::new(
            Code::NoService,
            format!("no service answers: {e}"),
        )),
    }
}

/// `daneel find`: which of these conversations the running service keeps from `caller` (`asks::caller_from`); `None`: the caller gets all.
pub(crate) fn private_found(
    config: &Config,
    runtime: &Path,
    caller: Option<(u32, u32)>,
    ids: &[&str],
) -> Result<Option<Vec<String>>, Error> {
    let (pid, at) = caller.map_or_else(
        || ("-".to_owned(), "-".to_owned()),
        |(p, a)| (p.to_string(), a.to_string()),
    );
    let mut private = Vec::new();
    let mut rest = ids;
    // one request at least: with no id it says whether the caller gets all
    loop {
        let (some, more) = rest.split_at(rest.len().min(FOUND_IDS));
        let mut line = format!("{} {pid} {at}", request("found", config).trim_end());
        for id in some {
            line.push(' ');
            line.push_str(id);
        }
        line.push('\n');
        let said = ask_line(&line, runtime, 4 * PEER_TIMEOUT)
            .map_err(|e| Error::new(Code::NoService, format!("no service answers: {e}")))?;
        let said = String::from_utf8_lossy(&said);
        if said == "ok all\n" {
            return Ok(None);
        }
        let Some(these) = said
            .strip_suffix('\n')
            .and_then(|l| l.strip_prefix("ok withheld"))
        else {
            return Err(Error::new(
                Code::NoService,
                "the service does not answer it: restart it (it is older, or its configuration changed)",
            ));
        };
        private.extend(these.split_whitespace().map(str::to_owned));
        if more.is_empty() {
            return Ok(Some(private));
        }
        rest = more;
    }
}

/// Whether `caller` is a pane of this machine with no agent in it, asked of its terminal server itself: for when no service runs to say it.
pub(crate) fn plain_here(
    config: &Config,
    runtime: Option<&Path>,
    caller: Option<(u32, u32)>,
) -> bool {
    let Some(here) = config.enabled_hosts().find(|h| h.local) else {
        return false;
    };
    let agents = Agents::new(config, Role::Check, runtime);
    // the first snapshot learns what the agent offers, the second says it all (whether its start command names an agent, for runs_agent)
    let r = agents
        .snapshot(here, false)
        .and_then(|_| agents.snapshot(here, false));
    place_in(r.as_ref().ok(), caller) == Place::Plain
}

/// `daneel wait state`: what the running service says of `host`'s pane `pane` on its terminal server `server` (`PID-START`), as `pane_in`
/// answers it. A service of before answers nothing to it: restart it.
pub fn pane_now(
    config: &Config,
    runtime: &Path,
    host: &str,
    server: &str,
    pane: u32,
) -> Result<crate::pane_wait::Seen, Error> {
    let line = format!(
        "{} {host} {server} {pane}\n",
        request("pane", config).trim_end()
    );
    let said = ask_line(&line, runtime, 4 * PEER_TIMEOUT)
        .map_err(|e| Error::new(Code::NoService, format!("no service answers: {e}")))?;
    if said == b"ERR no_host\n" {
        return Err(Error::new(
            Code::Usage,
            format!("the service has no host {host}"),
        ));
    }
    if said == b"ERR usage\n" {
        return Err(Error::new(
            Code::Usage,
            format!("the service refused HOST SERVER PANE as given: {host} {server} {pane}"),
        ));
    }
    parse_bytes(&said)
        .ok()
        .as_ref()
        .and_then(crate::pane_wait::Seen::from_wire)
        .ok_or_else(|| {
            Error::new(
                Code::NoService,
                "the service does not answer it: restart it (it is older, or its configuration changed)",
            )
        })
}

/// `daneel review`: the review kept on `host`'s open ask on `pane`, by the running service, if `caller` (`asks::caller_from`) is the
/// reviewer's pane. The service keeps it in its ask inbox; it goes to no pane.
pub fn review_now(
    config: &Config,
    runtime: &Path,
    host: &str,
    pane: u32,
    caller: Option<(u32, u32)>,
    text: &str,
) -> Result<(), Error> {
    let (pid, at) = caller.map_or_else(
        || ("-".to_owned(), "-".to_owned()),
        |(p, a)| (p.to_string(), a.to_string()),
    );
    let line = format!(
        "{} {host} {pane} {pid} {at} {text}\n",
        request("review", config).trim_end()
    );
    let said = match ask_line(&line, runtime, 4 * PEER_TIMEOUT) {
        Ok(b) => b,
        Err(e) => {
            return Err(Error::new(
                Code::NoService,
                format!("no service answers: {e}"),
            ));
        }
    };
    match said.as_slice() {
        b"ok\n" => Ok(()),
        b"ERR not_reviewer unset\n" => Err(Error::new(
            Code::NotReviewer,
            "asks.reviewer is not set: no review is kept",
        )),
        b"ERR not_reviewer other\n" => Err(Error::new(
            Code::NotReviewer,
            "this pane is not the reviewer's: its conversation is not the one asks.reviewer names",
        )),
        b"ERR not_reviewer no_holder\n" => Err(Error::new(
            Code::NotReviewer,
            "asks.reviewer names a role, and nobody holds it now, or its holder is not confirmed yet (daneel role): no review is kept",
        )),
        b"ERR not_reviewer self\n" => Err(Error::new(
            Code::NotReviewer,
            "a pane never reviews its own ask",
        )),
        b"ERR not_reviewer twice\n" => Err(Error::new(
            Code::NotReviewer,
            "another pane carries the reviewer's conversation id too: no review is kept until one of them is gone (a copy of the id could be anyone's; a reviewer that crashed leaves its id on its old pane: close that pane, or unset its @claude_session)",
        )),
        b"ERR not_reviewer outside\n" => Err(Error::new(
            Code::NotReviewer,
            "this process does not run in the pane its $TMUX_PANE names: run it in the reviewer's pane itself (the service checks the asking process, not its environment)",
        )),
        b"ERR not_reviewer unknown\n" => Err(Error::new(
            Code::NotReviewer,
            "the service does not know this pane as one of this machine's (run it in the reviewer's pane, where $TMUX and $TMUX_PANE say which; a new pane is known after the next poll)",
        )),
        b"ERR no_ask\n" => Err(Error::new(
            Code::NoAsk,
            format!("{host} has no open ask on pane {pane} (daneel asks lists them)"),
        )),
        b"ERR text\n" => Err(Error::new(Code::Usage, "the service refused the text")),
        _ => Err(Error::new(
            Code::NoService,
            "the service does not take it: restart it (it is older, or its configuration changed)",
        )),
    }
}

/// What a pane is after `daneel private`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Private {
    On,
    Off,
    /// No mark, but its group is one of asks.private_groups.
    Group,
}

/// `daneel private`'s one refusal, the same whatever the pane is: a caller that is withheld from, or not placed, may not see or change the marks.
fn refused() -> Error {
    Error::new(
        Code::Refused,
        "only a shell's pane of this machine (one with no agent in it, found by $TMUX and $TMUX_PANE) may take a mark off or see the marks",
    )
}

/// The marks changed (or `on` was asked) but their file could not be written: the service keeps them and tries again.
fn unsaved() -> Error {
    Error::new(
        Code::FileWrite,
        "the service keeps the mark but could not write its marks' file (the state folder): it tries again at every poll, and its log says why",
    )
}

/// `daneel private`: the running service marks the pane of `host`'s `server` private (`on`), takes its marks off (`off`) or the one of the two
/// that changes it (`toggle`); `caller` (`asks::caller_from`) for off and toggle, which only a shell's pane of this machine may ask. The mark is
/// kept in the service's inbox and its file; it goes to no pane.
pub fn private_now(
    config: &Config,
    runtime: &Path,
    caller: Option<(u32, u32)>,
    host: &str,
    server: &str,
    pane: u32,
    how: &str,
) -> Result<Private, Error> {
    let (pid, at) = caller.map_or_else(
        || ("-".to_owned(), "-".to_owned()),
        |(p, a)| (p.to_string(), a.to_string()),
    );
    let line = format!(
        "{} {pid} {at} {how} {host} {server} {pane}\n",
        request("private", config).trim_end()
    );
    let said = match ask_line(&line, runtime, 4 * PEER_TIMEOUT) {
        Ok(b) => b,
        Err(e) => {
            return Err(Error::new(
                Code::NoService,
                format!("no service answers: {e}"),
            ));
        }
    };
    match said.as_slice() {
        b"ok on\n" => Ok(Private::On),
        b"ok off\n" => Ok(Private::Off),
        b"ok group\n" => Ok(Private::Group),
        b"ERR refused\n" => Err(refused()),
        b"ERR save\n" => Err(unsaved()),
        b"ERR no_host\n" => Err(Error::new(
            Code::Usage,
            format!("no host {host} in the service's configuration"),
        )),
        b"ERR no_pane\n" => Err(Error::new(
            Code::PaneGone,
            format!("{host} has no pane {pane} on server {server} in the service's latest answer"),
        )),
        b"ERR full\n" => Err(Error::new(
            Code::TooLarge,
            format!(
                "{} panes are marked private already: take a mark off first",
                crate::private::MOST
            ),
        )),
        b"ERR usage\n" => Err(Error::new(Code::Usage, "the service refused the request")),
        _ => Err(Error::new(
            Code::NoService,
            "the service does not take it: restart it (it is older, or its configuration changed)",
        )),
    }
}

/// `daneel role`'s refusal from an agent's pane, or one the service cannot place.
fn role_refused() -> Error {
    Error::new(
        Code::Refused,
        "a role is given or taken by a person: from the tab menu's Role, or run in a shell's pane of this machine (one with no agent in it) or a terminal outside the terminal server; never from an agent's pane, nor by a program that left the pane it ran in",
    )
}

/// Who asks `daneel role`, by `$TMUX` and `$TMUX_PANE`: no pane (`$TMUX_PANE` unset or empty: the menu's run-shell, which the bar runs with an
/// empty one, a terminal outside tmux), a pane, or a pane that cannot be read (refused, as a pane the service cannot place: audit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleCaller {
    NoPane,
    Pane(u32, u32),
    Unreadable,
}

/// Who asks `daneel role` (`RoleCaller`), from its `$TMUX` and `$TMUX_PANE`.
pub fn role_caller(server_var: Option<&str>, pane_var: Option<&str>) -> RoleCaller {
    match pane_var {
        None | Some("") => RoleCaller::NoPane,
        Some(_) => match crate::asks::caller_from(server_var, pane_var) {
            Some((p, a)) => RoleCaller::Pane(p, a),
            None => RoleCaller::Unreadable,
        },
    }
}

/// `daneel role HOST SERVER PANE ROLE on|off`: the running service gives that role to the conversation of that pane, or takes it, and puts
/// it on the pane (`@daneel_roles`); `caller` (`asks::caller_from`): a pane it names must be a shell's pane of this machine.
pub fn role_now(
    config: &Config,
    runtime: &Path,
    caller: RoleCaller,
    (host, server, pane): (&str, &str, u32),
    role: &str,
    on: bool,
) -> Result<bool, Error> {
    let (pid, at) = match caller {
        RoleCaller::NoPane => ("-".to_owned(), "-".to_owned()),
        RoleCaller::Pane(p, a) => (p.to_string(), a.to_string()),
        RoleCaller::Unreadable => ("?".to_owned(), "?".to_owned()),
    };
    let how = if on { "on" } else { "off" };
    let line = format!(
        "{} {pid} {at} {how} {host} {server} {pane} {role}\n",
        request("role", config).trim_end()
    );
    let said = ask_line(&line, runtime, 4 * PEER_TIMEOUT).map_err(|e| match e.kind() {
        // the line was taken by the socket: a service busy with another peer reads it later and does it, without looking whether anybody
        // still waits (hunt)
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => Error::new(
            Code::Timeout,
            "the service did not answer in time: the role may still be set once it reads the request; see daneel role",
        ),
        _ => Error::new(Code::NoService, format!("no service answers: {e}")),
    })?;
    match said.as_slice() {
        b"ok on\n" | b"ok off\n" => Ok(true),
        b"ok on unreached\n" | b"ok off unreached\n" => Ok(false),
        b"ERR refused\n" => Err(role_refused()),
        b"ERR save\n" => Err(Error::new(
            Code::FileWrite,
            "the service keeps the role but could not write its roles' file (the state folder): it tries again, and its log says why",
        )),
        b"ERR not_newer\n" => Err(Error::new(
            Code::Usage,
            "a newer record of that role was kept: see daneel role",
        )),
        b"ERR blocked\n" => Err(Error::new(
            Code::FileWrite,
            "the service keeps the role but writes no roles' file: a file there is not its own and could not be moved aside (its log says roles.bad_file); move it, then restart the service",
        )),
        b"ERR no_host\n" => Err(Error::new(
            Code::Usage,
            format!("no host {host} in the service's configuration"),
        )),
        b"ERR no_role\n" => Err(Error::new(
            Code::Usage,
            format!("no role {role:?} in the service's configuration (roles.<name>)"),
        )),
        b"ERR no_pane\n" => Err(Error::new(
            Code::PaneGone,
            format!("{host} has no pane {pane} on server {server} in the service's latest answer"),
        )),
        b"ERR no_conversation\n" => Err(Error::new(
            Code::Usage,
            format!(
                "{host} pane {pane} holds no conversation (Claude Code or OpenCode): a role goes with one"
            ),
        )),
        b"ERR full\n" => Err(Error::new(
            Code::TooLarge,
            format!(
                "{} roles are kept already: they end 90 days after their conversation was last seen",
                crate::roles::MOST
            ),
        )),
        b"ERR usage\n" => Err(Error::new(Code::Usage, "the service refused the request")),
        _ => Err(Error::new(
            Code::NoService,
            "the service does not take it: restart it (it is older, or its configuration changed)",
        )),
    }
}

/// A holder of a role, as `daneel role` lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    pub role: String,
    /// `c:ID` or `o:ID`.
    pub conversation: String,
    /// Unix ms of the assignment.
    pub since: u64,
    /// Where a host's latest answer shows it: host, server, pane.
    pub at: Option<(String, String, u32)>,
    /// A role of one holder: every host was asked since it was given, so no older holder is left anywhere (roles.rs `confirmed`); always true
    /// for a role of many.
    pub confirmed: bool,
}

/// `daneel role`: every holder of every configured role, from the running service; taken from anyone.
pub fn role_list_now(config: &Config, runtime: &Path) -> Result<Vec<Holder>, Error> {
    let line = format!("{} - - list\n", request("role", config).trim_end());
    let said = ask_line(&line, runtime, 4 * PEER_TIMEOUT)
        .map_err(|e| Error::new(Code::NoService, format!("no service answers: {e}")))?;
    let text = String::from_utf8_lossy(&said);
    let mut lines = text.lines();
    let older = || {
        Error::new(
            Code::NoService,
            "the service does not take it: restart it (it is older, or its configuration changed)",
        )
    };
    let n: usize = lines
        .next()
        .and_then(|l| l.strip_prefix("ok "))
        .and_then(|n| n.parse().ok())
        .ok_or_else(older)?;
    let out: Vec<Holder> = lines
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let [role, conv, since, host, server, pane, confirmed] = f.as_slice() else {
                return None;
            };
            let at = if *host == "-" {
                None
            } else {
                Some(((*host).to_owned(), (*server).to_owned(), pane.parse().ok()?))
            };
            Some(Holder {
                role: (*role).to_owned(),
                conversation: (*conv).to_owned(),
                since: since.parse().ok()?,
                at,
                confirmed: *confirmed == "1",
            })
        })
        .collect();
    if out.len() != n {
        return Err(older());
    }
    Ok(out)
}

/// `daneel private list` and `daneel private off MARK`'s request: the caller, then `list` or `forget MARK`; the service's answer, or the error.
fn private_ask(
    config: &Config,
    runtime: &Path,
    caller: Option<(u32, u32)>,
    what: &str,
) -> Result<Vec<u8>, Error> {
    let (pid, at) = caller.map_or_else(
        || ("-".to_owned(), "-".to_owned()),
        |(p, a)| (p.to_string(), a.to_string()),
    );
    let line = format!(
        "{} {pid} {at} {what}\n",
        request("private", config).trim_end()
    );
    let said = ask_line(&line, runtime, 4 * PEER_TIMEOUT)
        .map_err(|e| Error::new(Code::NoService, format!("no service answers: {e}")))?;
    if said == b"ERR refused\n" {
        return Err(refused());
    }
    Ok(said)
}

/// `daneel private list`: every mark of the running service, as a line `off MARK` takes, and a conversation's last seen time (unix seconds).
pub fn private_list_now(
    config: &Config,
    runtime: &Path,
    caller: Option<(u32, u32)>,
) -> Result<Vec<(String, Option<i64>)>, Error> {
    let said = private_ask(config, runtime, caller, "list")?;
    let text = String::from_utf8_lossy(&said);
    let mut lines = text.lines();
    let older = || {
        Error::new(
            Code::NoService,
            "the service does not take it: restart it (it is older, or its configuration changed)",
        )
    };
    let n: usize = lines
        .next()
        .and_then(|l| l.strip_prefix("ok "))
        .and_then(|n| n.parse().ok())
        .ok_or_else(older)?;
    let out: Vec<(String, Option<i64>)> = lines
        .filter_map(|l| {
            let (mark, seen) = l.split_once('\t')?;
            Some((mark.to_owned(), seen.parse().ok()))
        })
        .collect();
    if out.len() != n {
        return Err(older());
    }
    Ok(out)
}

/// `daneel private off MARK`: that mark taken off by the running service (an ended conversation's too).
pub fn private_forget_now(
    config: &Config,
    runtime: &Path,
    caller: Option<(u32, u32)>,
    mark: &str,
) -> Result<(), Error> {
    match private_ask(config, runtime, caller, &format!("forget {mark}"))?.as_slice() {
        b"ok off\n" => Ok(()),
        b"ERR save\n" => Err(unsaved()),
        b"ERR no_mark\n" => Err(Error::new(
            Code::Usage,
            format!("no mark {mark:?} (daneel private list shows them)"),
        )),
        _ => Err(Error::new(
            Code::NoService,
            "the service does not take it: restart it (it is older, or its configuration changed)",
        )),
    }
}

/// What the panel shows, from a running service. It never asks the hosts: somebody is looking.
pub fn panel_now(config: &Config, runtime: &Path) -> panel::Answer {
    panel_rows(config, runtime, false)
}

/// As `panel_now`, for the panel's own list: with panel.ask_text each asking row has its question. The palette, the bar's menus and every
/// other reader ask without (`panel_now`).
pub fn panel_rows(config: &Config, runtime: &Path, ask_text: bool) -> panel::Answer {
    use std::io::ErrorKind::{ConnectionRefused, NotFound};
    // Nobody is kept waiting by it, and another peer may hold up the service for as long as it may take itself.
    let line = request_q("panel", config, ask_text);
    match ask_line(&line, runtime, 4 * PEER_TIMEOUT) {
        Ok(b) if b.is_empty() => panel::Answer::OtherVersion,
        Ok(b) => parse_bytes(&b)
            .ok()
            .and_then(|v| panel::from_wire(&v))
            .unwrap_or(panel::Answer::Silent),
        Err(e) if matches!(e.kind(), NotFound | ConnectionRefused) => panel::Answer::NoService,
        Err(_) => panel::Answer::Silent,
    }
}

/// `ID,ID,…` as the clear line has it: what is not a number is left out, and past CLEAR_IDS nothing is taken (the panel never sends more
/// in a line; the request limit would admit about 500).
fn clear_ids(list: &str) -> Vec<u64> {
    list.split(',')
        .filter_map(|i| i.parse().ok())
        .take(CLEAR_IDS)
        .collect()
}

/// The panel's list of missed ones was shown and closed: those entries go. `CLEAR_IDS` ids a request (the line is short), none that the panel did
/// not show.
const CLEAR_IDS: usize = 20;

/// The lines of a clear, each within MAX_REQUEST.
fn clear_lines(header: &str, ids: &[u64]) -> Vec<String> {
    ids.chunks(CLEAR_IDS)
        .map(|chunk| {
            let list: Vec<String> = chunk.iter().map(u64::to_string).collect();
            format!("{header} {}\n", list.join(","))
        })
        .collect()
}

pub fn missed_clear(config: &Config, runtime: &Path, ids: &[u64]) -> Result<(), Error> {
    for line in clear_lines(request("missed", config).trim_end(), ids) {
        match ask_line(&line, runtime, 4 * PEER_TIMEOUT) {
            Ok(b) if b.starts_with(b"ok") => {}
            Ok(_) => {
                return Err(Error::new(
                    Code::NoService,
                    "the service does not take it: restart it (it is older, or its configuration changed)",
                ));
            }
            Err(e) => {
                return Err(Error::new(
                    Code::NoService,
                    format!("no service answers: {e}"),
                ));
            }
        }
    }
    Ok(())
}

/// Board 27's "Connect now": the running service tries that host at once, its backoff from the start.
pub fn connect_now(config: &Config, runtime: &Path, host: &str) -> Result<(), Error> {
    let line = format!("{} {host}\n", request("connect", config).trim_end());
    match ask_line(&line, runtime, 4 * PEER_TIMEOUT) {
        Ok(b) if b.starts_with(b"ok") => Ok(()),
        Ok(b) if b.starts_with(b"ERR no_host") => Err(Error::new(
            Code::Usage,
            format!("the service has no host {host}"),
        )),
        // an older service, or one that runs another configuration (the request carries its hash)
        Ok(_) => Err(Error::new(
            Code::NoService,
            "the service does not take it: restart it (it is older, or its configuration changed)",
        )),
        Err(e) => Err(Error::new(
            Code::NoService,
            format!("no service answers: {e}"),
        )),
    }
}

/// A `remote` request's `SHOW HOST,HOST`, checked: a show of bar.remote.show's three, hosts of the service's, each once.
fn remote_shown(rest: &str, hosts: &[&Host]) -> Option<RemoteShown> {
    let (show, list) = rest.split_once(' ').unwrap_or((rest, ""));
    let show = ["all", "chosen", "off"].into_iter().find(|s| *s == show)?;
    let mut chosen: Vec<String> = Vec::new();
    for h in list.split(',').filter(|h| !h.is_empty()) {
        if chosen.iter().any(|c| c == h) || !hosts.iter().any(|x| x.name == h) {
            return None;
        }
        chosen.push(h.to_owned());
    }
    Some(RemoteShown {
        show,
        hosts: chosen,
    })
}

/// bar.remote.show and bar.remote.hosts in the running service, at once: the pills as the file now says, without a restart (`daneel bar
/// remote` writes the file first). `config`: the one the service runs, read before the file changed (its hash is in the request).
pub fn remote_now(
    config: &Config,
    runtime: &Path,
    show: &str,
    hosts: &[String],
) -> Result<(), Error> {
    let line = format!(
        "{} {show} {}\n",
        request("remote", config).trim_end(),
        hosts.join(",")
    );
    if line.len() as u64 > MAX_REQUEST {
        return Err(Error::new(
            Code::Usage,
            "too many hosts for one request: daneel client reload",
        ));
    }
    match ask_line(&line, runtime, 4 * PEER_TIMEOUT) {
        Ok(b) if b.starts_with(b"ok") => Ok(()),
        Ok(b) if b.starts_with(b"ERR remote") => Err(Error::new(
            Code::Usage,
            "the service does not take that setting",
        )),
        Ok(_) => Err(Error::new(
            Code::NoService,
            "the service does not take it: restart it (it is older, or its configuration changed)",
        )),
        Err(e) => Err(Error::new(
            Code::NoService,
            format!("no service answers: {e}"),
        )),
    }
}

/// hosts.<n>.alias in the running service, at once (`text` empty: the name again): what the bar shows, without a restart.
pub fn alias_now(config: &Config, runtime: &Path, host: &str, text: &str) -> Result<(), Error> {
    let line = format!("{} {host} {text}\n", request("alias", config).trim_end());
    match ask_line(&line, runtime, 4 * PEER_TIMEOUT) {
        Ok(b) if b.starts_with(b"ok") => Ok(()),
        Ok(b) if b.starts_with(b"ERR no_host") => Err(Error::new(
            Code::Usage,
            format!("the service has no host {host}"),
        )),
        Ok(b) if b.starts_with(b"ERR label") => Err(Error::new(
            Code::Usage,
            "the service does not take that alias",
        )),
        Ok(_) => Err(Error::new(
            Code::NoService,
            "the service does not take it: restart it (it is older, or its configuration changed)",
        )),
        Err(e) => Err(Error::new(
            Code::NoService,
            format!("no service answers: {e}"),
        )),
    }
}

/// Why the service did not take a snooze, for a surface that says it in its own words (by the service's ERR token, never the message).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsnoozed {
    NotAsking,
    NotSnoozed,
    /// A service of before, or of other settings: restart it.
    Older,
    NoService,
    Refused,
}

/// Takes an ask off the queue for `minutes` (0: back on it), in the running service. `server` is PID-START.
pub fn snooze(
    config: &Config,
    runtime: &Path,
    host: &str,
    server: &str,
    pane: u32,
    minutes: i64,
) -> Result<(), Error> {
    snooze_why(config, runtime, host, server, pane, minutes).map_err(|(_, e)| e)
}

/// [`snooze`], with why not.
pub fn snooze_why(
    config: &Config,
    runtime: &Path,
    host: &str,
    server: &str,
    pane: u32,
    minutes: i64,
) -> Result<(), (Unsnoozed, Error)> {
    let line = format!(
        "{} {host} {server} {pane} {minutes}\n",
        request("snooze", config).trim_end()
    );
    use std::io::ErrorKind::{ConnectionRefused, ConnectionReset, NotFound};
    let older = || {
        (
            Unsnoozed::Older,
            Error::new(
                Code::NoService,
                "restart the service: it does not know snooze, or its settings are old",
            ),
        )
    };
    let none = |m: String| (Unsnoozed::NoService, Error::new(Code::NoService, m));
    let refused = |why: Unsnoozed, m: String| (why, Error::new(Code::Usage, m));
    let said = match ask_line(&line, runtime, 4 * PEER_TIMEOUT) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) if matches!(e.kind(), NotFound | ConnectionRefused) => {
            return Err(none(
                crate::start::no_service_in(daneel_i18n::Lang::En).to_owned(),
            ));
        }
        // An older one reads 64 bytes and closes on the rest (the audit measured ECONNRESET on Linux).
        Err(e) if e.kind() == ConnectionReset => return Err(older()),
        Err(e) => {
            return Err(none(format!("the service does not answer: {e}")));
        }
    };
    match said.trim_end() {
        "ok" => Ok(()),
        "ERR not_asking" => Err(refused(
            Unsnoozed::NotAsking,
            "that pane does not ask for anything now".to_owned(),
        )),
        "ERR not_snoozed" => Err(refused(
            Unsnoozed::NotSnoozed,
            "that pane is not snoozed".to_owned(),
        )),
        "ERR no_host" => Err(refused(
            Unsnoozed::Refused,
            format!("the service has no host {host:?}"),
        )),
        "ERR usage" => Err(refused(
            Unsnoozed::Refused,
            "the service does not take that server or pane".to_owned(),
        )),
        // An older service, or one of another configuration, says nothing to it.
        _ => Err(older()),
    }
}

/// The status line from a running service; `None` when there is none or it cannot say. Never asks the hosts: a status bar does not wait.
pub fn status_line(config: &Config, runtime: &Path) -> Option<String> {
    let line = ask("status", config, runtime, PEER_TIMEOUT).ok()?;
    String::from_utf8(line).ok().filter(|l| l.ends_with('\n'))
}

#[cfg(test)]
mod tests {
    /// Of a state dir with two old lock files, only those two go: not a link of that name, not one with something in it, not another name,
    /// not the groups' files.
    #[test]
    fn the_old_layout_locks_go_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("daneel-old-locks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let (a, b) = (
            "layout-a10b369955cf3d60.lock",
            "layout-0123456789abcdef.wait",
        );
        let kept = [
            "layout-1111111111111111.lock",
            "layout-2222222222222222.wait",
            "layout-xyz.lock",
            "layout-A10B369955CF3D60.lock",
            "layout-a10b369955cf3d60.lock.x",
            "groups",
            "groups.lock",
        ];
        for name in [a, b, kept[2], kept[3], kept[4], kept[5], kept[6]] {
            std::fs::write(dir.join(name), "").expect("write");
        }
        std::os::unix::fs::symlink(dir.join("groups"), dir.join(kept[0])).expect("symlink");
        std::fs::write(dir.join(kept[1]), "x").expect("write");
        let folder = "layout-3333333333333333.lock";
        std::fs::create_dir(dir.join(folder)).expect("mkdir");
        assert_eq!(remove_old_layout_locks(&dir), 2);
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .expect("read")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        left.sort_unstable();
        let mut want = kept.map(str::to_owned).to_vec();
        want.push(folder.to_owned());
        want.sort_unstable();
        assert_eq!(left, want);
        assert_eq!(remove_old_layout_locks(&dir), 0);
        assert_eq!(remove_old_layout_locks(&dir.join("none")), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A host is asked `usage` only while its last poll answered, is current and its agent lists the verb. Negatives: an agent of before
    /// (no `usage` in its hello), a host whose last poll failed, one that is down, one whose answer is too old, one that never answered.
    #[test]
    fn only_a_host_whose_agent_offers_it_is_asked_usage() {
        let limit = Limit {
            answer: Duration::from_secs(8),
            retry: Duration::from_secs(10),
            parked: Duration::from_secs(600),
        };
        let with = |caps: &str| {
            let text = format!("DANEEL 1 0 hello,{caps} UP 1 2 3.8a\nEND n\n");
            daneel_proto::parse(text.as_bytes(), "n").expect("parses")
        };
        let at = Duration::from_secs(100);
        let good = || State {
            last: Some((with("snapshot4,usage"), at)),
            ..State::default()
        };
        assert!(offers_usage(&good(), at, limit));
        let old = State {
            last: Some((with("snapshot4"), at)),
            ..State::default()
        };
        assert!(!offers_usage(&old, at, limit));
        let failed = State {
            error: Some((Error::new(Code::HostTimeout, "x"), at)),
            ..good()
        };
        assert!(!offers_usage(&failed, at, limit));
        let down = State {
            down: Some(1),
            ..good()
        };
        assert!(!offers_usage(&down, at, limit));
        assert!(!offers_usage(&good(), at + Duration::from_secs(9), limit));
        assert!(!offers_usage(&State::default(), at, limit));
    }

    /// Board 24: a count that rose is bold for 600 ms of the service's own clock, then not; one that did not rise never.
    #[test]
    fn a_count_that_rose_is_bold_until_its_end_and_not_after() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let mut until = [None; 4];
        rose(&mut until, None, [1, 0, 0, 0], t0, ms(600));
        assert_eq!(until, [None; 4], "the first count is no rise");
        rose(&mut until, Some([0, 0, 0, 0]), [1, 0, 0, 0], t0, ms(600));
        assert_eq!(bold_at(&until, t0), [true, false, false, false]);
        assert_eq!(bold_at(&until, t0 + ms(599)), [true, false, false, false]);
        assert_eq!(bold_at(&until, t0 + ms(600)), [false; 4]);
        rose(
            &mut until,
            Some([1, 0, 0, 0]),
            [1, 0, 0, 0],
            t0 + ms(300),
            ms(600),
        );
        assert_eq!(
            bold_at(&until, t0 + ms(650)),
            [false; 4],
            "a count that stayed renews nothing"
        );
        rose(
            &mut until,
            Some([1, 0, 0, 0]),
            [0, 0, 0, 0],
            t0 + ms(300),
            ms(600),
        );
        assert_eq!(
            bold_at(&until, t0 + ms(400)),
            [true, false, false, false],
            "a count that fell takes nothing back"
        );
    }

    /// A host gone silent: nothing with notify.on empty, held in quiet hours, else sent, away or not.
    #[test]
    fn a_silent_host_is_told_by_notify_on_and_quiet_hours() {
        use daneel_infra::notify::{Kind, Settings};
        let mut s = Settings {
            on: vec![Kind::Asks],
            delay_s: 10,
            quiet: Some((22 * 60, 7 * 60)),
            quiet_allow: Vec::new(),
            group_s: 30,
            done_group_s: 300,
        };
        assert_eq!(silent_told(&s, 12 * 60), Silent::Send);
        assert_eq!(silent_told(&s, 23 * 60), Silent::Wait);
        s.on.clear();
        assert_eq!(silent_told(&s, 12 * 60), Silent::Drop);
        assert_eq!(silent_told(&s, 23 * 60), Silent::Drop);
    }

    use super::*;

    #[test]
    fn an_asleep_host_is_tried_no_more_than_every_two_minutes() {
        let s = Duration::from_secs;
        assert_eq!(retry_wait(s(1), true), s(120));
        assert_eq!(retry_wait(s(300), true), s(300));
        assert_eq!(retry_wait(s(1), false), s(1));
    }

    /// Current while the hint holds, past what a failing host's waits would give.
    #[test]
    fn an_asleep_host_stays_current() {
        let limit = Limit {
            answer: Duration::from_secs(8),
            retry: Duration::from_secs(10),
            parked: Duration::from_secs(600),
        };
        let mut state = State {
            error: Some((Error::new(Code::HostTimeout, "x"), Duration::from_secs(100))),
            ..State::default()
        };
        assert!(!state.is_current(Duration::from_secs(200), limit));
        state.asleep = Some(1);
        assert!(state.is_current(Duration::from_secs(228), limit));
        assert!(!state.is_current(Duration::from_secs(229), limit));
    }

    /// The far Close's claim: a tab held by one yes is `busy` for a second until the first says done, and a claim with one busy tab takes
    /// none of its others; a key of another form, a claim with none, or another word is refused as usage. Negative: with the busy check left
    /// out, the second claim is `ok` and the assert on it is red.
    #[test]
    fn a_far_tab_is_closed_by_one_yes_at_a_time() {
        let config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-b":{}}}"#).expect("JSON"),
        )
        .expect("valid");
        let ask = |rest: &str| far_close_in(&config, &[], &[], rest, None);
        assert_eq!(ask("- - place"), "ok person\n");
        assert_eq!(ask("- - claim host-b/1-2/@3 host-b/1-2/@4"), "ok\n");
        assert_eq!(
            ask("- - claim host-b/1-2/@5 host-b/1-2/@3"),
            "ERR busy host-b/1-2/@3\n"
        );
        // @5 was not taken by the refused claim
        assert_eq!(ask("- - claim host-b/1-2/@5"), "ok\n");
        assert_eq!(
            ask("- - done host-b/1-2/@3 host-b/1-2/@4 host-b/1-2/@5"),
            "ok\n"
        );
        assert_eq!(ask("- - claim host-b/1-2/@3"), "ok\n");
        assert_eq!(ask("- - done host-b/1-2/@3"), "ok\n");
        for bad in [
            "- - claim",
            "- - claim host-b/1-2/3",
            "- - claim Host_B/1-2/@3",
            "- - claim host-b/x/@3",
            "- - take host-b/1-2/@3",
            "- -",
        ] {
            assert_eq!(ask(bad), "ERR usage\n", "{bad}");
        }
    }

    /// With tailscale.program set, a failing host's last stamp ages through the two programs' deadlines before the next is written.
    #[test]
    fn the_programs_deadlines_count_in_the_age_limit() {
        let config = |more: &str| {
            daneel_core::config::from_value(
                daneel_json::parse_bytes(
                    format!(r#"{{"hosts":{{"host-a":{{}}}}{more}}}"#).as_bytes(),
                )
                .expect("JSON"),
            )
            .expect("config")
        };
        let (plain, asked) = (
            age_limit(&config("")).answer,
            age_limit(&config(r#","tailscale":{"program":"tailscale"}"#)).answer,
        );
        assert_eq!(asked, plain + 2 * asleep::DEADLINE);
    }

    /// Working and asking panes, each once: a session group lists a pane in each of its sessions.
    #[test]
    fn what_counts_as_busy() {
        let line = |id: u32, session: &str, state: &str| {
            let f = [
                session,
                "1",
                "@7",
                &format!("%{id}"),
                "w",
                "claude",
                state,
                "",
                "",
                "1",
                "1",
                "0",
                "17",
                "/tmp/x",
                "t",
            ];
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        };
        let text = format!(
            "DANEEL 1 0 hello UP 42 99 3.7b\n{}\n{}\n{}\n{}\n{}\nEND n\n",
            line(1, "s", "busy"),
            line(1, "twin", "busy"),
            line(2, "s", "ask"),
            line(3, "s", "done"),
            line(4, "s", "")
        );
        let reply = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        assert_eq!(busy(&reply), 2);
    }

    /// A press on a button of a notification whose item has left (answered, snoozed, another server, another host) finds it so.
    #[test]
    fn an_item_that_has_left_is_not_waiting() {
        use crate::panel::{Health, HostPanes, PaneRow, ServerId};
        let pane = |state: Option<AgentState>, snoozed| PaneRow {
            claude_session: None,
            degree: daneel_core::state::Degree::None,
            why: daneel_core::state::Why::NoAgent,
            last: None,
            group: None,
            group_said: false,
            roles: Vec::new(),
            usage: crate::panel::Usage::None,
            review: None,
            question: None,
            session: "s".into(),
            window: 1,
            pane_id: 4,
            window_name: "w".into(),
            command: "claude".into(),
            state,
            path: "/".into(),
            title: String::new(),
            activity: 0,
            since: 0,
            since_least: false,
            snoozed,
            active: true,
            tab: 1,
        };
        let host = |state, snoozed| HostPanes {
            name: "host-a".into(),
            health: Health::Ok,
            age: Some(Duration::ZERO),
            server: Some(ServerId {
                pid: 10,
                start_time: 20,
            }),
            panes: vec![pane(state, snoozed)],
            rejected: 0,
            stale: crate::Stale::DEFAULT,
            asleep_since: None,
            unanswered_since: None,
            down: None,
            missed: Vec::new(),
            ended: Vec::new(),
            ended_since: 0,
            usage: false,
            can_group: None,
            can_group_if: None,
            can_move: None,
            can_close: None,
        };
        let asks = Some(AgentState::Blocked(daneel_core::state::Block::Unspecified));
        let here = [host(asks, 0)];
        assert!(still_waits(&here, "host-a", (10, 20), 4));
        assert!(!still_waits(&here, "host-b", (10, 20), 4), "another host");
        assert!(!still_waits(&here, "host-a", (11, 20), 4), "another server");
        assert!(!still_waits(&here, "host-a", (10, 20), 5), "another pane");
        assert!(
            !still_waits(&[host(None, 0)], "host-a", (10, 20), 4),
            "answered"
        );
        assert!(
            !still_waits(&[host(asks, 99)], "host-a", (10, 20), 4),
            "snoozed"
        );
    }

    /// Board 44 + ANSWER d5a-park (b): parked once the same trouble for a person has lasted 30 s; another code starts over; a fault a retry
    /// may mend never parks.
    #[test]
    fn a_host_is_parked_after_30_s_of_the_same_trouble_for_a_person() {
        let t0 = Instant::now();
        let auth = Error::new(Code::HostAuth, "x");
        let key = Error::new(Code::HostKeyUnknown, "x");
        let cut = Error::new(Code::AgentProtocol, "the answer is too large");
        let p = person_since(None, &auth, t0);
        assert!(!parks(p, t0));
        let p = person_since(p, &auth, t0 + Duration::from_secs(29));
        assert!(!parks(p, t0 + Duration::from_secs(29)));
        let p = person_since(p, &auth, t0 + PARK_AFTER);
        assert!(parks(p, t0 + PARK_AFTER));
        // another trouble for a person: its own 30 s
        let q = person_since(p, &key, t0 + Duration::from_secs(40));
        assert!(!parks(q, t0 + Duration::from_secs(40)));
        assert!(parks(q, t0 + Duration::from_secs(70)));
        // a fault a retry may mend parks nothing by itself
        let r = person_since(None, &cut, t0 + Duration::from_secs(100));
        assert_eq!(r, None);
        assert!(!parks(r, t0 + Duration::from_secs(1000)));
        // between a refused login and timeouts the 30 s go on (DeepSeek audit): it parks at the next refusal
        let f = person_since(None, &auth, t0);
        let f = person_since(f, &cut, t0 + Duration::from_secs(15));
        let f = person_since(f, &auth, t0 + Duration::from_secs(31));
        assert!(parks(f, t0 + Duration::from_secs(31)));
    }

    /// A parked host's last word still holds (its error is minutes old on purpose); not parked, it ages out as before.
    #[test]
    fn a_parked_host_stays_current() {
        let limit = Limit {
            answer: Duration::from_secs(8),
            retry: Duration::from_secs(120),
            parked: Duration::from_secs(600),
        };
        let mut s = State {
            error: Some((Error::new(Code::HostAuth, "x"), Duration::from_secs(10))),
            ..State::default()
        };
        let later = Duration::from_secs(10 + 600);
        assert!(!s.is_current(later, limit));
        s.parked = true;
        assert!(s.is_current(later, limit));
        // but not for ever: a thread that no longer tries it is not believed
        assert!(!s.is_current(Duration::from_secs(10 + 700), limit));
    }

    /// Board 44's Check again says "still" only for a try somebody asked for that fails as before, with the same trouble for a person.
    #[test]
    fn still_only_after_a_try_that_was_asked_for() {
        let auth = Error::new(Code::HostAuth, "x");
        let gap = Error::new(Code::AgentProtocol, "x").human("update");
        assert!(says_still(Some((Code::HostAuth, true)), &auth, true));
        assert!(
            !says_still(Some((Code::HostAuth, true)), &auth, false),
            "by time or by files"
        );
        assert!(
            !says_still(Some((Code::HostKeyUnknown, true)), &auth, true),
            "another trouble"
        );
        // agent_protocol that was a cut answer (◐) and is now another version: not "still"
        assert!(!says_still(Some((Code::AgentProtocol, false)), &gap, true));
        assert!(!says_still(None, &auth, true));
    }

    /// What a person changes to mend a parked host is noticed, at most every 5 s; the first look only notes what is there.
    #[test]
    fn a_change_of_the_ssh_files_is_noticed() {
        let dir = std::env::temp_dir().join(format!("daneel-sshfiles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let known = dir.join("known_hosts");
        std::fs::write(&known, "a\n").expect("write");
        let mut f = SshFiles {
            paths: vec![known.clone(), dir.join("absent")],
            seen: vec![None; 2],
            at: None,
        };
        let t0 = Instant::now();
        assert!(!f.changed(t0), "the first look notes");
        std::fs::write(&known, "a\nb\n").expect("write");
        assert!(!f.changed(t0 + Duration::from_secs(1)), "not before 5 s");
        assert!(f.changed(t0 + Duration::from_secs(5)));
        assert!(!f.changed(t0 + Duration::from_secs(10)), "once");
        std::fs::write(dir.join("absent"), "now").expect("write");
        assert!(
            f.changed(t0 + Duration::from_secs(15)),
            "a file that appears"
        );
        // a link that points elsewhere, the file it points to as old and as long: a Home Manager switch
        let (a, b) = (dir.join("a"), dir.join("b"));
        std::fs::write(&a, "x").expect("write");
        std::fs::write(&b, "x").expect("write");
        let link = dir.join("config");
        std::os::unix::fs::symlink(&a, &link).expect("link");
        f.paths.push(link.clone());
        f.seen.push(None);
        f.forget();
        assert!(
            !f.changed(t0 + Duration::from_secs(20)),
            "forgotten: the first look again"
        );
        std::fs::remove_file(&link).expect("rm");
        std::os::unix::fs::symlink(&b, &link).expect("link");
        assert!(f.changed(t0 + Duration::from_secs(25)), "the link changed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A pane keeps the time its state began while it prints, is named better or misses an answer; a new state, server or first sight begins
    /// anew, and a first sight is only a lower bound.
    #[test]
    fn a_state_is_since_when_the_service_saw_it_begin() {
        let at = |held: &[Since]| (held.len(), held[0].at, held[0].least);
        let mut held = Vec::new();
        since_of(&mut held, &reply(42, 99, "ask"), false, 100);
        assert_eq!(at(&held), (1, 100, true));
        let kept_at = held.as_ptr();
        since_of(&mut held, &reply(42, 99, "blocked:permission"), true, 200);
        assert_eq!(at(&held), (1, 100, true));
        assert_eq!(held.as_ptr(), kept_at, "in place, no list of its own");
        let mut back = held.clone();
        since_of(&mut back, &reply(42, 99, "ask"), true, 50);
        assert_eq!(at(&back), (1, 50, true), "the clock was set back");
        since_of(&mut held, &reply(42, 99, "done"), true, 300);
        assert_eq!(at(&held), (1, 300, false));
        let mut back = held.clone();
        since_of(&mut back, &reply(42, 99, "done"), true, 50);
        assert_eq!(at(&back), (1, 50, true), "exact no more once clamped");
        since_of(&mut held, &reply(42, 98, "done"), true, 400);
        assert_eq!(at(&held), (1, 400, false));
        since_of(&mut held, &reply(42, 98, ""), true, 500);
        assert!(held.is_empty());

        // as the poll calls it: the first answer and one after a gap are lower bounds, one just after another is not
        let mut held = State::default();
        let asks = reply(42, 99, "ask");
        since_after(&mut held, &asks, false, false, 100);
        assert!(held.since[0].least);
        held.last = Some((reply(42, 99, "busy"), Duration::ZERO));
        held.since.clear();
        since_after(&mut held, &asks, false, false, 100);
        assert!(!held.since[0].least);
        held.since.clear();
        since_after(&mut held, &asks, false, true, 100);
        assert!(held.since[0].least, "resumed");
        held.since.clear();
        since_after(&mut held, &asks, true, false, 100);
        assert!(held.since[0].least, "came back");
        held.since.clear();
        held.parked = true;
        since_after(&mut held, &asks, false, false, 100);
        assert!(held.since[0].least, "parked");
        held.since.clear();
        held.parked = false;
        held.error = Some((Error::new(Code::HostTimeout, "no answer"), Duration::ZERO));
        since_after(&mut held, &asks, false, false, 100);
        assert!(held.since[0].least, "failed");
    }

    /// Two polls through what the service keeps, then the row the panel's wire is made of: the second poll keeps the first's time.
    #[test]
    fn a_second_poll_keeps_the_time_and_the_row_has_it() {
        let config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-a":{}}}"#).expect("JSON"),
        )
        .expect("valid");
        let mut held = State::default();
        for now in [100, 200] {
            let asks = reply(42, 99, "ask");
            keep_answer(&mut held, asks, Vec::new(), false, false, None, now);
        }
        let row = row(&config.hosts[0], &held, Duration::ZERO);
        let got: Vec<_> = row.since.iter().map(|s| (s.pane, s.at, s.least)).collect();
        assert_eq!(got, [(5, 100, true)]);
        // a Connect now that came during the poll asks for one after it: that poll's answer may be older than what it was asked for
        held.poke = true;
        keep_answer(
            &mut held,
            reply(42, 99, "ask"),
            Vec::new(),
            false,
            false,
            None,
            300,
        );
        assert!(held.poke, "the poke was dropped by the poll's answer");
    }

    /// `daneel role` to a service that takes the request and does not answer in time: the role may be set all the same once it reads it, and
    /// the error says so, not that no service answers (hunt); with no service at all, it says that.
    #[test]
    fn a_role_not_answered_in_time_may_still_be_set() {
        let root = daneel_lab::LabRoot::new("roletime");
        let config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-a":{}}}"#).expect("JSON"),
        )
        .expect("config");
        let ask = || {
            role_now(
                &config,
                root.path(),
                RoleCaller::NoPane,
                ("host-a", "1-2", 5),
                "reviewer",
                true,
            )
            .expect_err("no answer")
        };
        let none = ask();
        assert!(
            none.message.starts_with("no service answers"),
            "{}",
            none.message
        );
        let sock = socket_path(root.path());
        std::fs::create_dir_all(sock.parent().expect("dir")).expect("mkdir");
        // listening, and never taking it: the line waits in the socket as behind a busy accept loop
        let _held = std::os::unix::net::UnixListener::bind(&sock).expect("bind");
        let late = ask();
        assert_eq!(late.code, Code::Timeout, "{}", late.message);
        assert!(
            late.message.contains("may still be set"),
            "{}",
            late.message
        );
    }

    /// A peer that drips its request a byte at a time, each within a read's timeout, is cut at the request's time and not held for every
    /// byte (hunt: up to half an hour of the only accept loop); a whole line comes as it is, without what follows it.
    #[test]
    fn a_dripping_peer_is_cut_at_the_request_time() {
        use std::os::unix::net::UnixStream;
        let (a, b) = UnixStream::pair().expect("pair");
        let drip = std::thread::spawn(move || {
            for _ in 0..40 {
                if (&a).write_all(b"x").is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200)); // sleep: one byte inside each read's timeout, as the hunt's peer
            }
        });
        let t = Instant::now();
        let got = read_request(&b, Duration::from_secs(1));
        assert_eq!(got.map_err(|e| e.kind()), Err(std::io::ErrorKind::TimedOut));
        assert!(t.elapsed() < Duration::from_secs(4), "{:?}", t.elapsed());
        drop(b);
        drip.join().expect("drip");
        let (a, b) = UnixStream::pair().expect("pair");
        (&a).write_all(b"ls 1\nmore").expect("write");
        assert_eq!(
            read_request(&b, Duration::from_secs(1)).expect("line"),
            "ls 1\n"
        );
    }

    /// A stand-in for the service: `accept_loop` over answers that read a line, wait a second for `slow`, and answer `ok`.
    fn slow_peers(name: &str) -> (daneel_lab::LabRoot, PathBuf) {
        let root = daneel_lab::LabRoot::new(name);
        let sock = root.path().join("s");
        let listener = UnixListener::bind(&sock).expect("bind");
        std::thread::spawn(move || {
            let answering = std::sync::atomic::AtomicUsize::new(0);
            let answer = |peer: UnixStream| {
                let Ok(line) = read_request(&peer, REQUEST_TIME) else {
                    return;
                };
                if line == "slow\n" {
                    std::thread::sleep(Duration::from_secs(1)); // sleep: an answer that takes long (a frozen tmux under a verb)
                }
                let _ = (&peer).write_all(b"ok\n");
            };
            std::thread::scope(|s| accept_loop(s, &listener, &answering, &answer))
        });
        (root, sock)
    }

    /// A peer connected now, its bytes sent on a thread of its own: one at a time every 200 ms for `drips` (each within a read's timeout, as
    /// the hunt's peer), else `line` at once. Connected here, so the accept backlog keeps the order the test makes.
    fn peer_that(sock: &Path, line: &'static [u8], drips: u32) -> std::thread::JoinHandle<()> {
        let mut c = UnixStream::connect(sock).expect("connect");
        std::thread::spawn(move || {
            if drips == 0 {
                let _ = c.write_all(line);
            }
            for _ in 0..drips {
                if c.write_all(b"x").is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200)); // sleep: the hunt's dripping peer
            }
            let mut b = Vec::new();
            let _ = c.read_to_end(&mut b);
        })
    }

    /// A request with the clients' shortest limit (PEER_TIMEOUT): its answer, or the kind of error, and how long it took.
    fn ask_within(sock: &Path, line: &[u8]) -> (Result<Vec<u8>, std::io::ErrorKind>, Duration) {
        let t = Instant::now();
        let mut c = UnixStream::connect(sock).expect("connect");
        c.set_read_timeout(Some(PEER_TIMEOUT)).expect("timeout");
        c.write_all(line).expect("write");
        let mut b = Vec::new();
        let got = c.read_to_end(&mut b).map(|_| b);
        (got.map_err(|e| e.kind()), t.elapsed())
    }

    /// One peer's slowness is its own: a peer that drips its request, or one whose answer takes long, holds up no other peer's answer (flakes
    /// of 1 Jan: "no service answers: Resource temporarily unavailable (os error 11)" is a client's read timeout, SO_RCVTIMEO's EAGAIN, behind
    /// the only accept loop; red on it: WouldBlock after 502 ms).
    #[test]
    fn one_slow_peer_holds_up_no_other() {
        let (_root, sock) = slow_peers("sslow");
        let drip = peer_that(&sock, b"", 12);
        let (got, took) = ask_within(&sock, b"ls\n");
        assert_eq!(
            got,
            Ok(b"ok\n".to_vec()),
            "behind a dripping peer, after {took:?}"
        );
        let slow = peer_that(&sock, b"slow\n", 0);
        let (got, took) = ask_within(&sock, b"ls\n");
        assert_eq!(
            got,
            Ok(b"ok\n".to_vec()),
            "behind a slow answer, after {took:?}"
        );
        drip.join().expect("drip");
        slow.join().expect("slow");
    }

    /// Past ANSWERING_MOST at once the loop answers the next peer itself, and gives the threads back as their answers end: with every thread
    /// held by a dripping peer a request is still answered (by the loop), and once they are cut, as many at once as before.
    #[test]
    fn past_the_most_at_once_the_loop_answers_itself() {
        let (_root, sock) = slow_peers("smost");
        let drips: Vec<_> = (0..ANSWERING_MOST)
            .map(|_| peer_that(&sock, b"", 12))
            .collect();
        // every thread taken (the backlog keeps the order): this one is the loop's own
        let (got, took) = ask_within(&sock, b"ls\n");
        assert_eq!(got, Ok(b"ok\n".to_vec()), "past the most, after {took:?}");
        for d in drips {
            d.join().expect("drip");
        }
        let slows: Vec<_> = (0..ANSWERING_MOST)
            .map(|_| peer_that(&sock, b"slow\n", 0))
            .collect();
        let (got, took) = ask_within(&sock, b"ls\n");
        assert_eq!(
            got,
            Ok(b"ok\n".to_vec()),
            "with the threads back, after {took:?}"
        );
        for s in slows {
            s.join().expect("slow");
        }
    }

    /// An agent's answer: server PID-START, and pane 5 in that state (twice: a session group).
    fn reply(pid: u32, start: u64, state: &str) -> Reply {
        let line = |session: &str| {
            let f = [
                session, "3", "@7", "%5", "w", "claude", state, "", "", "1", "1", "0", "17",
                "/tmp", "t",
            ];
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        };
        let text = format!(
            "DANEEL 1 0 hello UP {pid} {start} 3.7b\n{}\n{}\nEND n\n",
            line("s"),
            line("twin")
        );
        daneel_proto::parse(text.as_bytes(), "n").expect("parses")
    }

    /// DANEEL_DOUBT's entries of one answer: an ended agent that still has a word (a shell in front, no agent in its start command; a dead
    /// pane), each pane once although a session group lists it twice; a live one, an ended one with no word, or no server: none.
    #[test]
    fn an_ended_agents_pane_is_doubted_once() {
        let ended = |command: &str, start: Option<bool>, dead: bool, state: &str| {
            let mut r = reply(42, 99, state);
            for p in &mut r.panes {
                p.command = command.to_owned();
                p.agent_start = start;
                p.dead = dead;
            }
            let (mut here, mut there) = (String::new(), String::new());
            ended_panes(&mut here, None, &r);
            ended_panes(&mut there, Some("host-b"), &r);
            (here, there)
        };
        let shell = ended("zsh", Some(false), false, "ask");
        assert_eq!(shell, (" %5".to_owned(), " host-b/42-99/5".to_owned()));
        assert_eq!(ended("claude", Some(false), true, "done").0, " %5", "dead");
        assert_eq!(ended("claude", Some(true), false, "ask").0, "", "live");
        assert_eq!(ended("zsh", None, false, "ask").0, "", "not said: kept");
        assert_eq!(ended("zsh", Some(false), false, "").0, "", "no word");
        let mut r = reply(42, 99, "ask");
        r.panes[0].command = "zsh".to_owned();
        r.panes[0].agent_start = Some(false);
        r.server = None;
        let mut none = String::new();
        ended_panes(&mut none, None, &r);
        assert_eq!(none, "", "no server");
    }

    /// A tab of this machine with two panes is tested by its active pane and draws its panes' most urgent word: the active pane is named
    /// only when that word is an ended pane's. Another machine's view tab shows its window's active pane: every pane of the window is
    /// named when that one is ended, none when it is live. The negatives the audits found: an ended active pane beside a live ask names
    /// nothing here; an ended pane beside a live active one names nothing there; another window is judged apart.
    #[test]
    fn a_tab_of_two_panes_is_doubted_by_the_word_it_draws() {
        // pane 5 active, pane 6 beside it in the same window (or in window 8); each (word, ended)
        let panes = |five: (&str, bool), six: (&str, bool), apart: bool| {
            let mut r = reply(42, 99, five.0);
            r.panes.truncate(1);
            let mut other = r.panes[0].clone();
            other.pane_id = 6;
            other.pane_active = apart;
            if apart {
                other.window_id = 8;
            }
            other.state = six.0.to_owned();
            r.panes.push(other);
            for (p, gone) in r.panes.iter_mut().zip([five.1, six.1]) {
                p.command = "claude".to_owned();
                p.dead = gone;
                p.agent_start = Some(false);
            }
            let (mut here, mut there) = (String::new(), String::new());
            ended_panes(&mut here, None, &r);
            ended_panes(&mut there, Some("host-b"), &r);
            (here, there)
        };
        let two = |five, six| panes(five, six, false);
        let both = " host-b/42-99/5 host-b/42-99/6";
        assert_eq!(
            two(("done", true), ("ask", false)),
            (String::new(), both.to_owned()),
            "a live ask beside: here not named; there the view's title says the ended active pane's done"
        );
        assert_eq!(
            two(("ask", true), ("ask", false)).0,
            "",
            "a live ask of the same rank"
        );
        assert_eq!(
            two(("idle", false), ("ask", true)),
            (" %5".to_owned(), String::new()),
            "an ended ask beside"
        );
        assert_eq!(
            two(("ask", true), ("busy", false)),
            (" %5".to_owned(), both.to_owned()),
            "the ended ask leads"
        );
        assert_eq!(
            two(("idle", true), ("idle", false)),
            (" %5".to_owned(), both.to_owned()),
            "nothing urgent, the active pane ended"
        );
        assert_eq!(
            two(("idle", false), ("idle", true)),
            (String::new(), String::new()),
            "nothing urgent, the active pane live"
        );
        assert_eq!(
            two(("blocked:permission", false), ("error", true)).0,
            "",
            "a live blocked leads"
        );
        assert_eq!(
            two(("blocked:foo", true), ("busy", false)).0,
            " %5",
            "a word the wire does not know, ended"
        );
        // the same with a shell in front, where only what runs says ended: `believe` gives no word for it, `judge`'s stand-in does
        let mut r = reply(42, 99, "blocked:foo");
        r.panes.truncate(1);
        let mut live = r.panes[0].clone();
        (live.pane_id, live.pane_active, live.state) = (6, false, "busy".to_owned());
        r.panes[0].command = "zsh".to_owned();
        r.panes[0].agent_start = Some(false);
        r.panes.push(live);
        assert_eq!(daneel_core::state::believe(&r.panes[0]).last, None);
        let mut out = String::new();
        ended_panes(&mut out, None, &r);
        assert_eq!(
            out, " %5",
            "a word the wire does not know, a shell in front"
        );
        assert_eq!(
            panes(("ask", true), ("ask", false), true),
            (" %5".to_owned(), " host-b/42-99/5".to_owned()),
            "two windows, each judged apart"
        );
    }

    /// The inbox thread's view of the local host: nothing before an answer; one miss changes nothing; down or too old, no session; a
    /// new view only when what the report says of its agent panes changes.
    #[test]
    fn the_inbox_sees_a_change_of_the_agent_panes_only() {
        let limit = Limit {
            answer: Duration::from_secs(8),
            retry: Duration::from_secs(10),
            parked: Duration::from_secs(600),
        };
        let t = Duration::from_secs(100);
        let view =
            |s: &State, now: u64| super::inbox_view(s, Duration::from_secs(now), limit, false);
        let mut s = State::default();
        assert_eq!(view(&s, 100), InboxView::NoAnswer);
        s.error = Some((Error::new(Code::HostTimeout, "x"), t));
        assert_eq!(
            view(&s, 100),
            InboxView::NoAnswer,
            "one miss before any answer"
        );
        s.down = Some(1);
        assert_eq!(view(&s, 100), InboxView::Gone);
        let mut r = reply(7, 1, "busy");
        r.panes[0].claude_session = "c1".to_owned();
        let s = State {
            last: Some((r.clone(), t)),
            ..State::default()
        };
        let InboxView::Panes(first) = view(&s, 101) else {
            panic!("panes")
        };
        // another answer saying the same of the agent panes, a later poll, a title or a folder changed: the same view
        let mut same = r.clone();
        same.panes[0].title = "another title".to_owned();
        same.panes[0].path = "/srv/other".to_owned();
        same.panes[1].state = "done".to_owned();
        let s2 = State {
            last: Some((same, t + Duration::from_secs(2))),
            ..State::default()
        };
        assert_eq!(
            view(&s2, 103),
            InboxView::Panes(first),
            "the second pane has no conversation"
        );
        // its state, its conversation: another view
        for change in [
            |r: &mut Reply| r.panes[0].state = "done".to_owned(),
            |r: &mut Reply| r.panes[0].claude_session = "c2".to_owned(),
        ] {
            let mut other = r.clone();
            change(&mut other);
            let s3 = State {
                last: Some((other, t)),
                ..State::default()
            };
            assert_ne!(view(&s3, 101), InboxView::Panes(first));
        }
        // the window's name only when it is reported
        let mut named = r.clone();
        named.panes[0].window_name = "renamed".to_owned();
        let s4 = State {
            last: Some((named, t)),
            ..State::default()
        };
        assert_eq!(view(&s4, 101), InboxView::Panes(first));
        assert_ne!(
            super::inbox_view(&s4, Duration::from_secs(101), limit, true),
            super::inbox_view(&s, Duration::from_secs(101), limit, true)
        );
        // one miss after an answer: still that answer; down, or an answer too old: no session
        let failing = State {
            last: Some((r.clone(), t)),
            error: Some((
                Error::new(Code::HostTimeout, "x"),
                t + Duration::from_secs(3),
            )),
            ..State::default()
        };
        assert_eq!(view(&failing, 104), InboxView::Panes(first));
        let down = State {
            down: Some(1),
            ..failing
        };
        assert_eq!(view(&down, 104), InboxView::Gone);
        assert_eq!(
            view(&s, 100 + 9),
            InboxView::Gone,
            "older than the answer's limit"
        );
    }

    /// keep_inbox between ticks: a tmux call that fails ends no session and is tried at the next answer; nothing goes before a list; a
    /// gone host ends its sessions only once it has stayed gone a poll's limit; why a pane was left out is said once a run.
    /// Orders are read only against a list tmux gave: not before the first, not while the host is gone, and not when it is back but tmux
    /// has not answered yet (the list then is the gone host's empty one).
    #[test]
    fn orders_wait_for_a_list_tmux_gave() {
        let a = InboxView::Panes(1);
        let (t1, t2) = (Duration::from_secs(1), Duration::from_secs(2));
        let mut l = InboxLoop::default();
        assert!(!l.for_orders().1);
        assert_eq!(l.wants(100, a, Some(t1), 8), Want::Work);
        let _ = l.worked(a, t1, None);
        assert!(!l.for_orders().1, "tmux slow at the start");
        let _ = l.worked(a, t1, Some((Vec::new(), None)));
        assert!(l.for_orders().1);
        l.gone();
        assert!(
            !l.for_orders().1 && l.ready,
            "gone: a report (of no session), no orders"
        );
        assert_eq!(l.wants(200, a, Some(t2), 8), Want::Work);
        let _ = l.worked(a, t2, None);
        assert!(
            !l.for_orders().1,
            "back, tmux slow: the empty list is not this machine's"
        );
        let _ = l.worked(a, t2, Some((Vec::new(), None)));
        assert!(l.for_orders().1);
    }

    #[test]
    fn the_inbox_loop_ends_sessions_only_when_they_end() {
        use crate::inbox::Session;
        let s = |rid: &str| Session {
            rid: rid.to_owned(),
            agent: "claude",
            state: "working",
            kind: None,
            since: 0,
            window: None,
        };
        let (a, b) = (InboxView::Panes(1), InboxView::Panes(2));
        let (t1, t2, t3) = (
            Duration::from_secs(1),
            Duration::from_secs(2),
            Duration::from_secs(3),
        );
        let mut l = InboxLoop::default();
        assert_eq!(l.wants(100, InboxView::NoAnswer, None, 8), Want::Nothing);
        // the first answer, tmux slow: nothing ready, tried again at the next answer and only then
        assert_eq!(l.wants(100, a, Some(t1), 8), Want::Work);
        assert_eq!(
            l.worked(a, t1, None).map(|w| w.0),
            Some("inbox.no_tmux"),
            "said"
        );
        assert!(!l.ready, "no report before a list");
        assert_eq!(
            l.wants(101, a, Some(t1), 8),
            Want::Nothing,
            "the same answer"
        );
        assert_eq!(l.wants(102, a, Some(t2), 8), Want::Work, "the next one");
        l.tmux_answered();
        assert_eq!(l.worked(a, t2, Some((vec![s("r1")], None))), None);
        assert!(l.ready && l.list.len() == 1);
        assert_eq!(
            l.wants(103, a, Some(t3), 8),
            Want::Nothing,
            "nothing changed"
        );
        // a change, and tmux fails: the list stays, tried again at the next answer
        assert_eq!(l.wants(104, b, Some(t3), 8), Want::Work);
        assert_eq!(
            l.worked(b, t3, None).map(|w| w.0),
            Some("inbox.no_tmux"),
            "said again: tmux answered between"
        );
        assert_eq!(
            l.list.len(),
            1,
            "a failed list-panes is no end of every session"
        );
        assert_eq!(l.wants(105, b, Some(t3), 8), Want::Nothing);
        assert_eq!(l.wants(106, b, Some(t3 + t1), 8), Want::Work);
        assert_eq!(l.worked(b, t3 + t1, None), None, "said once a run");
        assert_eq!(l.wants(107, b, Some(t3 + t2), 8), Want::Work);
        // a list without asking tmux (no pane with a conversation) is no answer of tmux: a failure after it is not said again
        assert_eq!(l.worked(b, t3 + t2, Some((Vec::new(), None))), None);
        assert_eq!(
            l.worked(b, t3 + t2, None),
            None,
            "tmux never answered between"
        );
        // gone: only once it has held 8 s; back before that, nothing at all
        assert_eq!(
            l.worked(b, t3 + t2, Some((vec![s("r1"), s("r2")], None))),
            None
        );
        assert_eq!(l.wants(200, InboxView::Gone, Some(t3), 8), Want::Nothing);
        assert_eq!(l.wants(205, InboxView::Gone, Some(t3), 8), Want::Nothing);
        assert_eq!(
            l.wants(206, b, Some(t3 + t1), 8),
            Want::Nothing,
            "back, as it was"
        );
        assert_eq!(l.list.len(), 2);
        assert_eq!(l.wants(300, InboxView::Gone, Some(t3), 8), Want::Nothing);
        assert_eq!(l.wants(308, InboxView::Gone, Some(t3), 8), Want::Gone);
        l.gone();
        assert!(l.list.is_empty() && l.ready);
        assert_eq!(
            l.wants(309, InboxView::Gone, Some(t3), 8),
            Want::Nothing,
            "ended once"
        );
        assert_eq!(l.wants(310, b, Some(t3), 8), Want::Work, "and back");
        // a pane left out: said once, worked out again at each new answer until it is not
        let left = || Some((vec![s("r1")], Some("full".to_owned())));
        assert_eq!(
            l.worked(b, t3, left()),
            Some(("inbox.unwritten", "full".to_owned()))
        );
        assert_eq!(l.wants(311, b, Some(t3), 8), Want::Nothing);
        assert_eq!(l.wants(312, b, Some(t3 + t1), 8), Want::Work);
        assert_eq!(l.worked(b, t3 + t1, left()), None, "said once");
        assert_eq!(l.worked(b, t3 + t2, Some((vec![s("r1")], None))), None);
        assert_eq!(
            l.wants(313, b, Some(t3 + t3), 8),
            Want::Nothing,
            "written: no more work"
        );
    }

    /// Audit D5e: news only against the answer just before.
    #[test]
    fn news_only_against_the_answer_just_before() {
        let ok = State::default();
        assert!(super::fresh_before(&ok, false, false));
        assert!(!super::fresh_before(&ok, true, false), "came back");
        assert!(!super::fresh_before(&ok, false, true), "after a suspend");
        let failed = State {
            error: Some((Error::new(Code::HostTimeout, "x"), Duration::ZERO)),
            ..State::default()
        };
        assert!(
            !super::fresh_before(&failed, false, false),
            "after a failure"
        );
        let parked = State {
            parked: true,
            ..State::default()
        };
        assert!(!super::fresh_before(&parked, false, false), "parked");
    }

    /// Ctrl-Z then fg for the desktop's notification: the stopped pane (a shell in front, measured with the lab's fake agent) is an ended
    /// item by its last word, and the engine tells the ask once across the spell. Negatives: a stopped busy agent is no item; back as an
    /// error it is told.
    #[test]
    fn a_desktop_notification_is_not_sent_again_after_fg() {
        use daneel_infra::notify::{Action, Engine, Input, Kind, Settings};
        let (config, host) = missed_config();
        let stop = |mut r: Reply| {
            for p in &mut r.panes {
                p.command = "bash".into();
                p.agent_start = Some(false);
            }
            r
        };
        let items = |r: &Reply| {
            let states = [Mutex::new(State {
                last: Some((r.clone(), since_boot())),
                ..State::default()
            })];
            waiting(&config, &[&host], &states, 0, false).0
        };
        let stopped = items(&stop(reply(1, 2, "ask")));
        assert_eq!(
            stopped
                .iter()
                .map(|i| (i.kind, i.ended))
                .collect::<Vec<_>>(),
            [(Kind::Asks, true)]
        );
        assert!(items(&stop(reply(1, 2, "busy"))).is_empty());
        let s = Settings {
            on: vec![Kind::Asks, Kind::Error, Kind::Done],
            delay_s: 10,
            quiet: None,
            quiet_allow: Vec::new(),
            group_s: 30,
            done_group_s: 300,
        };
        let sent = |e: &mut Engine, items: &[daneel_infra::notify::Item], now: i64| {
            let input = Input {
                items,
                stale: &[],
                unanswered: &[],
                now,
                minute: 720,
                away: true,
            };
            let a = e.step(&input, &s);
            if a.is_some() {
                e.applied();
            }
            matches!(a, Some(Action::Show { .. }))
        };
        let (ask, error) = (items(&reply(1, 2, "ask")), items(&reply(1, 2, "error")));
        for back in [&ask, &error] {
            let mut e = Engine::default();
            assert!(!sent(&mut e, &ask, 0));
            assert!(sent(&mut e, &ask, 10));
            sent(&mut e, &stopped, 11);
            let told = (100..200).filter(|&now| sent(&mut e, back, now)).count();
            assert_eq!(told, usize::from(back[0].kind == Kind::Error));
        }
    }

    /// ANSWER d5e (2): only what is new since the answer before, each pane once; none on a first answer or a new tmux server; asks then
    /// error is news again, asks then asks of another kind is not.
    #[test]
    fn what_is_newly_waiting() {
        let ids = |v: Vec<&daneel_proto::Pane>| v.iter().map(|p| p.pane_id).collect::<Vec<_>>();
        let (busy, ask, error) = (
            reply(1, 2, "busy"),
            reply(1, 2, "ask"),
            reply(1, 2, "error"),
        );
        assert_eq!(
            ids(super::newly_waiting(Some(&busy), &ask)),
            [5],
            "once, not per session"
        );
        assert!(
            super::newly_waiting(None, &ask).is_empty(),
            "the first answer"
        );
        assert!(
            super::newly_waiting(Some(&reply(9, 2, "busy")), &ask).is_empty(),
            "another server"
        );
        assert!(super::newly_waiting(Some(&ask), &ask).is_empty());
        assert!(super::newly_waiting(Some(&ask), &reply(1, 2, "blocked:permission")).is_empty());
        assert_eq!(ids(super::newly_waiting(Some(&ask), &error)), [5]);
        assert!(super::newly_waiting(Some(&ask), &busy).is_empty());
    }

    /// believe: an agent that has ended (killed, a shell in front again, its `@claude` as it was) is no news, no count and no wait; a dead
    /// pane neither. Negative: the same ask with the agent in front is a toast and a count.
    #[test]
    fn an_ended_agent_is_no_toast_and_no_count() {
        let mut ask = reply(1, 2, "ask");
        let busy = reply(1, 2, "busy");
        assert_eq!(super::newly_waiting(Some(&busy), &ask).len(), 1);
        assert_eq!(Counts::of(&ask.panes).blocked, 1);
        for p in &mut ask.panes {
            p.command = "zsh".into();
            p.agent_start = Some(false);
        }
        assert!(super::newly_waiting(Some(&busy), &ask).is_empty());
        assert_eq!(Counts::of(&ask.panes), Counts::default());
        for p in &mut ask.panes {
            p.command = "claude".into();
            p.dead = true;
        }
        assert!(super::newly_waiting(Some(&busy), &ask).is_empty());
        assert_eq!(Counts::of(&ask.panes), Counts::default());
        // Ctrl-Z then fg: back with the same word is no news; negative: back with a new word is
        let ask_again = reply(1, 2, "ask");
        let mut stopped = reply(1, 2, "ask");
        for p in &mut stopped.panes {
            p.command = "bash".into();
            p.agent_start = Some(false);
        }
        assert!(super::newly_waiting(Some(&stopped), &ask_again).is_empty());
        assert_eq!(
            super::newly_waiting(Some(&stopped), &reply(1, 2, "error")).len(),
            1
        );
        let mut stopped_busy = reply(1, 2, "busy");
        for p in &mut stopped_busy.panes {
            p.command = "bash".into();
            p.agent_start = Some(false);
        }
        assert_eq!(
            super::newly_waiting(Some(&stopped_busy), &ask_again).len(),
            1
        );
        // a snooze of the ask it was holds nothing off any more
        let z = Snooze {
            server: (1, 2),
            pane: 5,
            state: "ask".into(),
            until: i64::MAX,
        };
        assert!(!super::holds(&z, &ask, 0));
        for p in &mut ask.panes {
            p.dead = false;
        }
        assert!(super::holds(&z, &ask, 0));
    }

    /// Audit D3 L6: a long text is cut to what the socket takes, on a char boundary, never refused.
    #[test]
    fn a_long_toast_is_cut_not_refused() {
        let long = "é".repeat(400);
        let cut = super::toast_field(&long, 384);
        assert!(cut.len() <= 384 && cut.ends_with('…'), "{}", cut.len());
        assert_eq!(super::toast_field("a\u{7}b␟c", 384), "abc");
        for most in 0..12 {
            assert!(super::toast_field("ééééé€€", most).len() <= most.max(3));
        }
    }

    /// Audit D3a: the pulse sees this machine only while its answer holds (else what was so at the start would pulse), and a tab is what
    /// its active pane says, as its mark.
    #[test]
    fn the_pulse_sees_what_the_tabs_show_only_with_an_answer() {
        let config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-a":{}}}"#).expect("JSON"),
        )
        .expect("config");
        let host = |local| Host {
            name: "host-a".into(),
            ssh: "host-a".into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let (here, there) = (host(true), host(false));
        assert!(local_windows(&[&here], &[Mutex::new(State::default())], &config).is_none());
        let with = |first: &str, second: &str| {
            let mut r = reply(42, 99, first);
            r.panes[1].pane_id = 6;
            r.panes[1].pane_active = false;
            r.panes[1].state = second.into();
            [Mutex::new(State {
                last: Some((r, since_boot())),
                ..State::default()
            })]
        };
        let asks = with("blocked:question", "working");
        assert!(
            local_windows(&[&there], &asks, &config).is_none(),
            "another machine's"
        );
        let w = local_windows(&[&here], &asks, &config).expect("an answer");
        assert_eq!((w.len(), w[0].kind), (1, Some(crate::pulse::Kind::Asks)));
        let behind = with("working", "blocked:question");
        let w = local_windows(&[&here], &behind, &config).expect("an answer");
        assert_eq!(
            w[0].kind, None,
            "an inactive pane's ask is not what the tab shows"
        );
    }

    fn missed_config() -> (Config, Host) {
        let config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-a":{}}}"#).expect("JSON"),
        )
        .expect("config");
        let host = Host {
            name: "host-a".into(),
            ssh: "host-a".into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local: true,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        (config, host)
    }

    /// The toast names the key `next` is on: tmux's, read in the bar's call with the theme, else the configuration's; with none, no part
    /// about a key (a private tmux, the keys bound by the real `daneel keys apply`).
    #[test]
    fn the_toast_names_the_next_key_in_use() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let t = daneel_lab::Server::start("svcnext");
        let config_of = |json: &str| {
            let mut c = daneel_core::config::from_value(daneel_json::parse(json).expect("JSON"))
                .expect("config");
            c.tmux_socket = Some(t.sock().to_owned());
            c
        };
        let (_, host) = missed_config();
        let toast = |config: &Config| {
            let said = daneel_transport::local_tmux(config, &bar::THEME, Duration::from_secs(3))
                .expect("tmux answers");
            let next = next_key(config, bar::said_of(said.trim_end()).1);
            let mut notify = config.notify;
            notify.on = 3;
            let news = agent_news(
                notify,
                "host-a",
                &host,
                Some(&reply(42, 99, "busy")),
                &reply(42, 99, "blocked:permission"),
                &[],
                next.as_deref(),
            );
            news[0].toast.text.clone()
        };
        // a bar older than apply: nothing in tmux, the configuration's default, the text as it always was
        let default = config_of(r#"{"hosts":{"host-a":{}}}"#);
        assert_eq!(
            toast(&default),
            "host-a 3 w asks permission · prefix a goes there"
        );
        // the commands as the bar's lines set them, and the real `daneel keys apply`
        for a in ["panel", "next", "back", "tab_menu", "palette"] {
            t.ok(&[
                "set-option",
                "-g",
                &format!("@daneel_key_{a}_cmd"),
                &format!("display-message 'daneel {a}'"),
            ]);
        }
        let sock = std::path::PathBuf::from(t.sock());
        let apply = |c: &Config| {
            crate::prefix_keys::apply(Some(c), &sock, None, false, Duration::from_secs(5))
                .expect("keys apply");
        };
        // next on none: apply leaves `_at` empty, and the toast says no key
        let none =
            config_of(r#"{"hosts":{"host-a":{}},"keys":{"prefix":{"panel":"C-g","next":"none"}}}"#);
        apply(&none);
        let text = toast(&none);
        assert_eq!(text, "host-a 3 w asks permission");
        assert!(!text.contains("prefix"), "{text}");
        // what tmux has wins over a configuration not applied yet
        apply(&config_of(
            r#"{"hosts":{"host-a":{}},"keys":{"prefix":{"panel":"C-g","next":"C-n"}}}"#,
        ));
        assert_eq!(
            toast(&none),
            "host-a 3 w asks permission · prefix C-n goes there"
        );
        t.ok(&["set-option", "-g", "@daneel_theme", "light"]);
        let said =
            daneel_transport::local_tmux(&none, &bar::THEME, Duration::from_secs(3)).expect("tmux");
        assert_eq!(
            bar::said_of(said.trim_end()),
            ("light", "C-n"),
            "the theme is read as before"
        );
    }

    /// Board 47 (d5e-missed): a toast that is shown makes an entry, with where the pane is and what it asked then.
    #[test]
    fn a_toast_makes_an_entry() {
        let (config, host) = missed_config();
        let mut notify = config.notify;
        notify.on = 3;
        let news = agent_news(
            notify,
            "host-a",
            &host,
            Some(&reply(42, 99, "busy")),
            &reply(42, 99, "blocked:permission"),
            &[],
            Some("a"),
        );
        let e = entry_of_news(&news[0], 500);
        assert_eq!(
            (
                e.host.as_str(),
                e.server,
                e.pane,
                e.window,
                e.name.as_str(),
                e.kind,
                e.at
            ),
            (
                "host-a",
                (42, 99),
                5,
                3,
                "w",
                daneel_infra::notify::Kind::Asks,
                500
            )
        );
        let err = agent_news(
            notify,
            "host-a",
            &host,
            Some(&reply(42, 99, "busy")),
            &reply(42, 99, "error"),
            &[],
            Some("a"),
        );
        assert_eq!(
            entry_of_news(&err[0], 1).kind,
            daneel_infra::notify::Kind::Error
        );
    }

    /// The same for an item a desktop notification lists, done ones too.
    #[test]
    fn a_desktop_notification_makes_an_entry() {
        let (config, host) = missed_config();
        let states = [Mutex::new(State {
            last: Some((reply(42, 99, "done"), since_boot())),
            ..State::default()
        })];
        let (items, _) = waiting(&config, &[&host], &states, 600, false);
        assert_eq!(items.len(), 1);
        let e = entry_of_item(&items[0], 600).expect("a key that parses");
        assert_eq!(
            (e.host.as_str(), e.server, e.pane, e.window, e.kind, e.at),
            (
                "host-a",
                (42, 99),
                5,
                3,
                daneel_infra::notify::Kind::Done,
                600
            )
        );
        let mut odd = items[0].clone();
        odd.key = "no key".into();
        assert!(entry_of_item(&odd, 1).is_none());
    }

    /// Audit B9: a session group lists its pane in each session; it is no other pane, so its text needs no session.
    #[test]
    fn a_pane_of_a_session_group_reads_like_itself_only() {
        let (config, host) = missed_config();
        let mut r = reply(42, 99, "blocked");
        let mut twin = r.panes[0].clone();
        twin.session = "twin".into();
        r.panes.push(twin);
        let states = [Mutex::new(State {
            last: Some((r, since_boot())),
            ..State::default()
        })];
        let (items, _) = waiting(&config, &[&host], &states, 600, false);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].apart, daneel_core::place::Apart::Alone);
    }

    /// `see_views` asks tmux at most once per bar renewal, and not again where `tell_news` has just asked.
    #[test]
    fn the_view_tabs_are_looked_at_once_per_renewal() {
        let t0 = Instant::now();
        assert!(view_look_due(None, t0));
        assert!(!view_look_due(Some(t0), t0 + Duration::from_secs(1)));
        assert!(!view_look_due(
            Some(t0),
            t0 + bar::RENEW - Duration::from_millis(1)
        ));
        assert!(view_look_due(Some(t0), t0 + bar::RENEW));
    }

    /// A clear never makes a line the socket would cut (MAX_REQUEST), with ids of 13 digits and the longest header.
    #[test]
    fn a_clear_line_fits_the_request() {
        let ids: Vec<u64> = (0..50).map(|i| 1_800_000_000_000 + i).collect();
        let lines = clear_lines("missed 0123456789abcdef", &ids);
        assert_eq!(lines.len(), 3);
        for l in &lines {
            assert!(l.len() < MAX_REQUEST as usize, "{}", l.len());
            assert!(l.ends_with('\n'));
        }
        assert!(clear_lines("missed 0123456789abcdef", &[]).is_empty());
    }

    /// The socket's review: kept only from the reviewer's pane of this machine's latest answer, on an open ask, with a text the rule passes;
    /// each refusal leaves the inbox as it was; asks.reviewer unset refuses all.
    #[test]
    fn the_socket_keeps_a_review_from_the_reviewers_pane_only() {
        use std::os::unix::net::UnixStream;
        const R: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let (_, host) = missed_config();
        let with = |reviewer: &str| {
            daneel_core::config::from_value(
                daneel_json::parse(&format!(
                    r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}}}}{reviewer}}}"#
                ))
                .expect("JSON"),
            )
            .expect("config")
        };
        // pane 5 is the reviewer's conversation; pane 6 asks and has none
        let line = |pane: &str, state: &str, conversation: &str| {
            let f = [
                "s",
                "3",
                "@7",
                pane,
                "w",
                "claude",
                state,
                conversation,
                "",
                "1",
                "1",
                "0",
                "17",
                "/tmp",
                "t",
            ];
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        };
        let text = format!(
            "DANEEL 1 0 hello UP 42 99 3.8a\n{}\n{}\nEND n\n",
            line("%5", "idle", R),
            line("%6", "blocked:permission", "")
        );
        let r = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        let toasting = Toasting {
            start: Instant::now(),
            queue: Mutex::new((crate::toast::Toasts::with([0; 4]), Vec::new())),
            news: Mutex::new(Vec::new()),
            missed: Mutex::new(crate::missed::List::default()),
            ended: Mutex::new(crate::ended::List::new(0)),
            started: 0,
            silent: Mutex::new(Vec::new()),
            cut: Mutex::default(),
            next_at: Mutex::new(String::new()),
            usage: Mutex::default(),
            asks: Mutex::default(),
            asks_written: Mutex::default(),
            private_written: Mutex::default(),
            roles: Mutex::default(),
            roles_written: Mutex::default(),
            roles_shown: Mutex::default(),
            roles_writing: Mutex::default(),
            roles_read: Mutex::default(),
            roles_retry: Mutex::default(),
            remote: Mutex::new(None),
        };
        lock(&toasting.asks).see_at("host-a", &r, 100, Duration::from_secs(100));
        let states = [Mutex::new(State {
            last: Some((r, since_boot())),
            ..State::default()
        })];
        let changed = Changed::default();
        // the pane's first process: this test's own, so that the asker (this process, the socket pair's peer) runs in it
        TEST_PANE_PID.with(|c| c.set(Some(std::process::id())));
        let said = |config: &Config, rest: &str| {
            let (a, b) = UnixStream::pair().expect("pair");
            let l = format!("{} {rest}\n", request("review", config).trim_end());
            (&a).write_all(l.as_bytes()).expect("write");
            a.shutdown(std::net::Shutdown::Write).expect("shutdown");
            answer(
                b,
                config,
                "",
                &[&host],
                &states,
                &changed,
                &toasting,
                &Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client")),
            )
            .expect("answered");
            let mut out = String::new();
            let mut a = a;
            let _ = a.read_to_string(&mut out);
            out
        };
        let config = with(&format!(r#","asks":{{"reviewer":"{R}"}}"#));
        let none = |what: &str| assert!(lock(&toasting.asks).reviews().is_empty(), "{what}");
        for (rest, want) in [
            ("host-a 6 42 5 fine\u{1b}[2J", "ERR text\n"),
            ("host-a 6 42 5 a\u{202e}b", "ERR text\n"),
            (&format!("host-a 6 42 5 {}", "a".repeat(201)), "ERR text\n"),
            ("host-a 6 42 6 fine", "ERR not_reviewer other\n"),
            ("host-a 6 - - fine", "ERR not_reviewer unknown\n"),
            ("host-a 6 43 5 fine", "ERR not_reviewer unknown\n"),
            ("host-a 6 42 9 fine", "ERR not_reviewer unknown\n"),
            // the reviewer's own pane, whether it asks or not: it never reviews itself
            ("host-a 5 42 5 fine", "ERR not_reviewer self\n"),
            ("host-a 7 42 5 fine", "ERR no_ask\n"),
            ("host-b 6 42 5 fine", "ERR no_ask\n"),
            ("host-a x 42 5 fine", "ERR usage\n"),
            ("host-a 6 42 5", "ERR usage\n"),
        ] {
            assert_eq!(said(&config, rest), want, "{rest:?}");
            none(rest);
            assert!(!*lock(&changed.0), "a refusal wakes nothing: {rest:?}");
        }
        assert_eq!(
            said(&with(""), "host-a 6 42 5 fine"),
            "ERR not_reviewer unset\n"
        );
        // the reviewer's pane named, but asked by a process outside it (here: the pane's first process is init, no ancestor's of this one)
        TEST_PANE_PID.with(|c| c.set(Some(1)));
        assert_eq!(
            said(&config, "host-a 6 42 5 fine"),
            "ERR not_reviewer outside\n"
        );
        none("outside");
        TEST_PANE_PID.with(|c| c.set(Some(std::process::id())));
        none("unset");
        assert_eq!(said(&config, "host-a 6 42 5 looks fine to me"), "ok\n");
        // a kept review wakes the service's threads at once: the bar and the panel's next answer show it
        assert!(*lock(&changed.0), "not notified");
        assert_eq!(
            lock(&toasting.asks).reviews(),
            [(
                "host-a".to_owned(),
                (42, 99),
                6,
                "looks fine to me".to_owned()
            )]
        );
    }

    /// `ls … host NAME` (cached_host, the views' keys and their panes found again): that host's answer while another has not answered yet
    /// (which makes `ls` answer nothing), `none` while that one has not, nothing for a name it does not have, and no question (no ASK_TEXT).
    #[test]
    fn ls_of_one_host_needs_that_host_alone() {
        use std::os::unix::net::UnixStream;
        let config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-a":{},"host-b":{}}}"#).expect("JSON"),
        )
        .expect("config");
        let host = |name: &str| Host {
            name: name.into(),
            ssh: name.into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local: false,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let (a, b) = (host("host-a"), host("host-b"));
        let text = "DANEEL 1 0 hello,snapshot5 UP 42 99 3.8a\nEND n\n";
        let r = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        let toasting = Toasting {
            start: Instant::now(),
            queue: Mutex::new((crate::toast::Toasts::with([0; 4]), Vec::new())),
            news: Mutex::new(Vec::new()),
            missed: Mutex::new(crate::missed::List::default()),
            ended: Mutex::new(crate::ended::List::new(0)),
            started: 0,
            silent: Mutex::new(Vec::new()),
            cut: Mutex::default(),
            next_at: Mutex::new(String::new()),
            usage: Mutex::default(),
            asks: Mutex::default(),
            asks_written: Mutex::default(),
            private_written: Mutex::default(),
            roles: Mutex::default(),
            roles_written: Mutex::default(),
            roles_shown: Mutex::default(),
            roles_writing: Mutex::default(),
            roles_read: Mutex::default(),
            roles_retry: Mutex::default(),
            remote: Mutex::new(None),
        };
        // host-a answered now; host-b not yet (the service just started, or its ssh hangs)
        let states = [
            Mutex::new(State {
                last: Some((r, since_boot())),
                ..State::default()
            }),
            Mutex::new(State::default()),
        ];
        let changed = Changed::default();
        let said = |l: String| {
            let (x, y) = UnixStream::pair().expect("pair");
            (&x).write_all(l.as_bytes()).expect("write");
            x.shutdown(std::net::Shutdown::Write).expect("shutdown");
            answer(
                y,
                &config,
                "",
                &[&a, &b],
                &states,
                &changed,
                &toasting,
                &Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client")),
            )
            .expect("answered");
            let mut out = String::new();
            let mut x = x;
            let _ = x.read_to_string(&mut out);
            out
        };
        // the whole `ls`: nothing, as host-b is not known now
        assert_eq!(said(request("ls", &config)), "");
        let one = said(format!("{}\n", host_request(&config, "host-a")));
        // the wire: {exit, text, json} (Report::to_wire), the hosts in json.data (as again.rs reads them)
        let v = parse_bytes(one.as_bytes()).expect("JSON");
        let hosts = v
            .get("json")
            .and_then(|j| j.get("data"))
            .and_then(|j| j.get("hosts"))
            .and_then(Value::as_array)
            .unwrap_or_else(|| panic!("hosts: {one}"));
        assert_eq!(hosts.len(), 1, "{one}");
        assert_eq!(
            hosts[0].get("host").and_then(Value::as_str),
            Some("host-a"),
            "{one}"
        );
        assert!(!one.contains("\"question\""), "{one}");
        assert_eq!(
            said(format!("{}\n", host_request(&config, "host-b"))),
            "none\n"
        );
        for name in ["", "host-z", "host-a ask_text"] {
            assert_eq!(
                said(format!("{}\n", host_request(&config, name))),
                "",
                "{name:?}"
            );
        }
    }

    /// The asking panes' questions go out on the socket only to a request that says ASK_TEXT (the asker's panel.ask_text): `panel`,
    /// `ls` and `asks` alike; without it no answer holds the text (the negative), and a working pane's question never goes out. The
    /// notification's buttons read the panel's answer without it.
    #[test]
    fn the_socket_gives_a_question_only_when_asked_for_it() {
        use std::os::unix::net::UnixStream;
        const Q: &str = "Allow Bash: cargo test --workspace?";
        const STALE: &str = "a question left behind";
        let (config, host) = missed_config();
        let line = |pane: &str, state: &str, question: &str| {
            let f = [
                "s", "3", "@7", pane, "w", "claude", state, "", "", "1", "1", "0", "17", "/tmp",
                "t", "0", "1", "-", "", question,
            ];
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        };
        let text = format!(
            "DANEEL 1 0 hello,snapshot5 UP 42 99 3.8a\n{}\n{}\nEND n\n",
            line("%5", "blocked:permission", Q),
            line("%6", "busy", STALE)
        );
        let r = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        let toasting = Toasting {
            start: Instant::now(),
            queue: Mutex::new((crate::toast::Toasts::with([0; 4]), Vec::new())),
            news: Mutex::new(Vec::new()),
            missed: Mutex::new(crate::missed::List::default()),
            ended: Mutex::new(crate::ended::List::new(0)),
            started: 0,
            silent: Mutex::new(Vec::new()),
            cut: Mutex::default(),
            next_at: Mutex::new(String::new()),
            usage: Mutex::default(),
            asks: Mutex::default(),
            asks_written: Mutex::default(),
            private_written: Mutex::default(),
            roles: Mutex::default(),
            roles_written: Mutex::default(),
            roles_shown: Mutex::default(),
            roles_writing: Mutex::default(),
            roles_read: Mutex::default(),
            roles_retry: Mutex::default(),
            remote: Mutex::new(None),
        };
        lock(&toasting.asks).see_at("host-a", &r, 100, Duration::from_secs(100));
        let states = [Mutex::new(State {
            last: Some((r, since_boot())),
            ..State::default()
        })];
        let changed = Changed::default();
        let said = |l: String| {
            let (a, b) = UnixStream::pair().expect("pair");
            (&a).write_all(l.as_bytes()).expect("write");
            a.shutdown(std::net::Shutdown::Write).expect("shutdown");
            answer(
                b,
                &config,
                "",
                &[&host],
                &states,
                &changed,
                &toasting,
                &Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client")),
            )
            .expect("answered");
            let mut out = String::new();
            let mut a = a;
            let _ = a.read_to_string(&mut out);
            out
        };
        let asks = |on: bool| {
            let tail = if on { " ask_text" } else { "" };
            said(format!(
                "{} - -{tail}\n",
                request("asks", &config).trim_end()
            ))
        };
        for (what, off, on) in [
            (
                "panel",
                said(request("panel", &config)),
                said(request_q("panel", &config, true)),
            ),
            (
                "ls",
                said(request("ls", &config)),
                said(request_q("ls", &config, true)),
            ),
            ("asks", asks(false), asks(true)),
        ] {
            assert!(off.len() > 20 && on.len() > 20, "{what}: {off:?} {on:?}");
            assert!(!off.contains(Q), "{what}: {off}");
            // `asks` says `"question":null` for each ask; the others have no such key at all
            let key = if what == "asks" {
                off.matches("\"question\"").count() != off.matches("\"question\":null").count()
            } else {
                off.contains("question")
            };
            assert!(!key, "{what}: {off}");
            assert!(on.contains(Q), "{what}: {on}");
            assert!(!on.contains(STALE) && !off.contains(STALE), "{what}: {on}");
        }
        // the panel's rows: the asking one has it
        let v = daneel_json::parse(&said(request_q("panel", &config, true))).expect("JSON");
        let Some(panel::Answer::Hosts(h)) = panel::from_wire(&v) else {
            panic!("{v}");
        };
        let q: Vec<Option<&str>> = h[0].panes.iter().map(|p| p.question.as_deref()).collect();
        assert_eq!(q, [Some(Q), None]);
        // a notification's button reads the panel's answer without the question
        assert!(!panel_text(&config, &[&host], &states, &toasting, false).contains(Q));
    }

    /// A private pane's question (its group one of asks.private_groups, or a mark on it) is never handed out on the socket, to any caller:
    /// `ls`, the panel's answer and `asks` with ASK_TEXT give null for it, as for a pane that does not ask, while another asking pane's
    /// question still goes out. With no reviewer set nothing withholds the private ask itself: only its question is kept back.
    #[test]
    fn a_private_panes_question_never_goes_out() {
        use std::os::unix::net::UnixStream;
        const OPEN: &str = "Allow Read: README.md?";
        const KEPT: &str = "Allow Bash: deploy the private thing?";
        let (config, host) = missed_config();
        let line = |pane: &str, group: &str, question: &str| {
            let f = [
                "s",
                "3",
                if pane == "%5" { "@7" } else { "@8" },
                pane,
                "w",
                "claude",
                "blocked:permission",
                "",
                "",
                "1",
                "1",
                "0",
                "17",
                "/tmp",
                "t",
                "0",
                "1",
                "-",
                group,
                question,
            ];
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        };
        let text = format!(
            "DANEEL 1 0 hello,snapshot5 UP 42 99 3.8a\n{}\n{}\nEND n\n",
            line("%5", "", OPEN),
            line("%6", "secret", KEPT)
        );
        let r = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        let toasting = Toasting {
            start: Instant::now(),
            queue: Mutex::new((crate::toast::Toasts::with([0; 4]), Vec::new())),
            news: Mutex::new(Vec::new()),
            missed: Mutex::new(crate::missed::List::default()),
            ended: Mutex::new(crate::ended::List::new(0)),
            started: 0,
            silent: Mutex::new(Vec::new()),
            cut: Mutex::default(),
            next_at: Mutex::new(String::new()),
            usage: Mutex::default(),
            asks: Mutex::new(
                crate::asks::Inbox::load(None, &["host-a"])
                    .with_private(vec!["secret".to_owned()], None),
            ),
            asks_written: Mutex::default(),
            private_written: Mutex::default(),
            roles: Mutex::default(),
            roles_written: Mutex::default(),
            roles_shown: Mutex::default(),
            roles_writing: Mutex::default(),
            roles_read: Mutex::default(),
            roles_retry: Mutex::default(),
            remote: Mutex::new(None),
        };
        lock(&toasting.asks).see_at("host-a", &r, 100, Duration::from_secs(100));
        let states = [Mutex::new(State {
            last: Some((r, since_boot())),
            ..State::default()
        })];
        let changed = Changed::default();
        let said = |l: String| {
            let (a, b) = UnixStream::pair().expect("pair");
            (&a).write_all(l.as_bytes()).expect("write");
            a.shutdown(std::net::Shutdown::Write).expect("shutdown");
            answer(
                b,
                &config,
                "",
                &[&host],
                &states,
                &changed,
                &toasting,
                &Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client")),
            )
            .expect("answered");
            let mut out = String::new();
            let mut a = a;
            let _ = a.read_to_string(&mut out);
            out
        };
        let questions = |v: &Value, list: &str, id: &str| -> Vec<(i64, Value)> {
            let mut out = Vec::new();
            let mut walk = vec![v.clone()];
            while let Some(v) = walk.pop() {
                match &v {
                    Value::Object(o) => {
                        if let (Some(i), Some(q)) =
                            (v.get(id).and_then(Value::as_i64), v.get("question"))
                        {
                            out.push((i, q.clone()));
                        }
                        walk.extend(o.iter().map(|(_, x)| x.clone()));
                    }
                    Value::Array(a) => walk.extend(a.iter().cloned()),
                    _ => {}
                }
            }
            out.sort_by_key(|q| q.0);
            assert!(!out.is_empty(), "{list}: {v}");
            out
        };
        for (what, text, id) in [
            ("ls", said(request_q("ls", &config, true)), "pane_id"),
            ("panel", said(request_q("panel", &config, true)), "pane_id"),
            (
                "asks",
                said(format!(
                    "{} - - ask_text\n",
                    request("asks", &config).trim_end()
                )),
                "pane",
            ),
        ] {
            assert!(text.contains(OPEN), "{what}: {text}");
            assert!(
                !text.contains(KEPT) && !text.contains("private thing"),
                "{what}: {text}"
            );
            let v = daneel_json::parse(&text).expect("JSON");
            assert_eq!(
                questions(&v, what, id),
                [(5, Value::from(OPEN)), (6, Value::Null)],
                "{what}: {text}"
            );
        }

        // `daneel find` for an agent: a conversation that no pane known holds may be in a private group on a host not heard yet, and is kept
        // back as one whose group is not known; every host heard, it is not, nor without private groups
        const ID: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let of = |groups: &str| {
            let text = format!(
                r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}}}},"asks":{{"private_groups":{groups}}}}}"#
            );
            daneel_core::config::from_value(daneel_json::parse(&text).expect("JSON"))
                .expect("config")
        };
        let found = |groups: &str, states: &[Mutex<State>]| {
            found_in(
                &of(groups),
                &[&host],
                states,
                &toasting,
                &format!("- - {ID}"),
                None,
            )
        };
        let unheard = [Mutex::new(State::default())];
        assert_eq!(found(r#"["secret"]"#, &states), "ok withheld\n");
        assert_eq!(
            found(r#"["secret"]"#, &unheard),
            format!("ok withheld {ID}\n")
        );
        assert_eq!(found("[]", &unheard), "ok withheld\n");
        // a host whose answer had lines left out is not fully heard: the line lost may be that pane's, in a private group
        let partial = {
            let (mut r, at) = lock(&states[0]).last.clone().expect("heard");
            r.rejected = 1;
            [Mutex::new(State {
                last: Some((r, at)),
                ..State::default()
            })]
        };
        assert_eq!(
            found(r#"["secret"]"#, &partial),
            format!("ok withheld {ID}\n")
        );
        assert_eq!(found("[]", &partial), "ok withheld\n");
    }

    /// `daneel wait state`'s request: the pane's judged state on the server asked for, its host's freshness by the asks' rule, and the poll
    /// numbers, all from the host's state. A pane not in the answer, or asked on another server, is not found (partial when lines were left
    /// out); a host that answered no terminal server runs has none, its answer of before notwithstanding; a host answered a minute ago is
    /// stale, one never answered has no age and is stale; bad arguments and an unknown host are refused.
    #[test]
    fn the_socket_says_one_panes_state() {
        use std::os::unix::net::UnixStream;
        let (_, host) = missed_config();
        let config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-a":{}},"poll":{"interval_ms":500}}"#)
                .expect("JSON"),
        )
        .expect("config");
        let line = |pane: &str, state: &str| {
            let f = [
                "s", "3", "@7", pane, "w", "claude", state, "", "", "1", "1", "0", "17", "/tmp",
                "t",
            ];
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        };
        let text = format!(
            "DANEEL 1 0 hello UP 42 99 3.8a\n{}\n{}\nEND n\n",
            line("%5", "done"),
            line("%6", "busy")
        );
        let r = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        let toasting = Toasting {
            start: Instant::now(),
            queue: Mutex::new((crate::toast::Toasts::with([0; 4]), Vec::new())),
            news: Mutex::new(Vec::new()),
            missed: Mutex::new(crate::missed::List::default()),
            ended: Mutex::new(crate::ended::List::new(0)),
            started: 0,
            silent: Mutex::new(Vec::new()),
            cut: Mutex::default(),
            next_at: Mutex::new(String::new()),
            usage: Mutex::default(),
            asks: Mutex::default(),
            asks_written: Mutex::default(),
            private_written: Mutex::default(),
            roles: Mutex::default(),
            roles_written: Mutex::default(),
            roles_shown: Mutex::default(),
            roles_writing: Mutex::default(),
            roles_read: Mutex::default(),
            roles_retry: Mutex::default(),
            remote: Mutex::new(None),
        };
        let said = |states: &[Mutex<State>], rest: &str| {
            let (a, b) = UnixStream::pair().expect("pair");
            let l = format!("{} {rest}\n", request("pane", &config).trim_end());
            (&a).write_all(l.as_bytes()).expect("write");
            a.shutdown(std::net::Shutdown::Write).expect("shutdown");
            answer(
                b,
                &config,
                "",
                &[&host],
                states,
                &Changed::default(),
                &toasting,
                &Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client")),
            )
            .expect("answered");
            let mut out = String::new();
            let mut a = a;
            let _ = a.read_to_string(&mut out);
            out
        };
        let run = format!(r#""run":"{}-0""#, std::process::id());
        // poll 3 answered now, poll 4 under way
        let held = |r: &Reply, heard: Option<Heard>| {
            [Mutex::new(State {
                last: Some((r.clone(), since_boot())),
                polls: 4,
                heard,
                ..State::default()
            })]
        };
        let now = Some(Heard {
            poll: 3,
            at: since_boot(),
            down: false,
        });
        let states = held(&r, now);
        let fresh = |found: bool, state: &str| {
            format!(
                r#"{{"server":"42-99","found":{found},"partial":false,"state":{state},"answered_s":0,"stale":false,"poll":3,"polls":4,{run}}}"#
            )
        };
        for (rest, want) in [
            ("host-a 42-99 5", fresh(true, r#""done""#)),
            ("host-a 42-99 6", fresh(true, r#""working""#)),
            ("host-a 42-99 7", fresh(false, "null")),
            ("host-a 43-99 5", fresh(false, "null")),
            ("host-b 42-99 5", "ERR no_host".to_owned()),
            ("host-a x 5", "ERR usage".to_owned()),
            ("host-a 42 5", "ERR usage".to_owned()),
            ("host-a 42-99", "ERR usage".to_owned()),
            ("host-a 42-99 %5", "ERR usage".to_owned()),
            ("host-a 42-99 5 6", "ERR usage".to_owned()),
        ] {
            assert_eq!(said(&states, rest), format!("{want}\n"), "{rest:?}");
        }
        // what the client reads of it
        let seen = said(&states, "host-a 42-99 5");
        let seen =
            crate::pane_wait::Seen::from_wire(&daneel_json::parse(seen.trim_end()).expect("JSON"));
        assert_eq!(
            seen.map(|s| (s.server, s.found, s.state, s.stale, s.poll, s.polls)),
            Some((Some((42, 99)), true, Some(AgentState::Done), false, 3, 4))
        );
        // lines left out: a pane it lacks may be there still
        let mut cut = r.clone();
        cut.rejected = 1;
        let got = said(&held(&cut, now), "host-a 42-99 7");
        assert!(got.contains(r#""found":false,"partial":true,"#), "{got}");
        // answered a minute ago: stale (5 s at this poll interval)
        let old = Some(Heard {
            poll: 3,
            at: since_boot().saturating_sub(Duration::from_secs(60)),
            down: false,
        });
        let got = said(&held(&r, old), "host-a 42-99 5");
        assert!(got.contains(r#""answered_s":60,"stale":true"#), "{got}");
        // never answered since the service started: its answer, if any, is not paired with a time
        let got = said(&[Mutex::new(State::default())], "host-a 42-99 5");
        assert_eq!(
            got,
            format!(
                r#"{{"server":null,"found":false,"partial":false,"state":null,"answered_s":null,"stale":true,"poll":0,"polls":0,{run}}}"#
            ) + "\n"
        );
        let got = said(&held(&r, None), "host-a 42-99 5");
        assert!(got.starts_with(r#"{"server":null,"found":false,"#), "{got}");
        // no terminal server runs there now (poll 4 said so): its answer of before is over
        let down = Some(Heard {
            poll: 4,
            at: since_boot(),
            down: true,
        });
        let got = said(&held(&r, down), "host-a 42-99 5");
        assert!(
            got.starts_with(r#"{"server":null,"found":false,"partial":false,"state":null,"answered_s":0,"stale":false,"poll":4,"#),
            "{got}"
        );
    }

    /// Who asks `daneel role`: an unset or empty `$TMUX_PANE` is no pane (the bar's run-shell sends an empty one), a pane that parses is that
    /// pane, and any other is a pane that cannot be read, refused by the service.
    #[test]
    fn a_role_callers_pane_is_read_from_its_environment() {
        let t = Some("/tmp/dt-test/s,42,0");
        assert_eq!(role_caller(None, None), RoleCaller::NoPane);
        assert_eq!(role_caller(t, Some("")), RoleCaller::NoPane);
        assert_eq!(role_caller(t, None), RoleCaller::NoPane);
        assert_eq!(role_caller(t, Some("%5")), RoleCaller::Pane(42, 5));
        for (server, pane) in [(None, "%5"), (Some("garbage"), "%5"), (t, "5"), (t, "%x")] {
            assert_eq!(
                role_caller(server, Some(pane)),
                RoleCaller::Unreadable,
                "{server:?} {pane:?}"
            );
        }
    }

    /// A role whose file cannot be written is kept and said (`ERR save`), and written at the next poll's turn; a file that is not the roles'
    /// and could not be moved aside is never written over (`ERR blocked`).
    #[test]
    fn a_failed_save_of_the_roles_is_said_and_tried_again() {
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::net::UnixStream;
        let (_, host) = missed_config();
        let config = daneel_core::config::from_value(
            daneel_json::parse(
                r#"{"self":{"name":"host-a"},"hosts":{"host-a":{}},"tmux":{"socket":"/nonexistent-daneel-test/t.sock"},"roles":{"lead":{}}}"#,
            )
            .expect("JSON"),
        )
        .expect("config");
        let f = [
            "s", "3", "@6", "%6", "w", "claude", "idle", "c-six", "", "1", "1", "0", "17", "/tmp",
            "t",
        ];
        let text = format!(
            "DANEEL 1 0 hello UP 42 99 3.8a\n{}\nEND n\n",
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        );
        let r = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        let dir = std::env::temp_dir().join(format!("daneel-roles-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let file = dir.join(crate::roles::FILE);
        let toasting = |roles: crate::roles::Roles| Toasting {
            start: Instant::now(),
            queue: Mutex::new((crate::toast::Toasts::with([0; 4]), Vec::new())),
            news: Mutex::new(Vec::new()),
            missed: Mutex::new(crate::missed::List::default()),
            ended: Mutex::new(crate::ended::List::new(0)),
            started: 0,
            silent: Mutex::new(Vec::new()),
            cut: Mutex::default(),
            next_at: Mutex::new(String::new()),
            usage: Mutex::default(),
            asks: Mutex::default(),
            asks_written: Mutex::default(),
            private_written: Mutex::default(),
            roles: Mutex::new(roles),
            roles_written: Mutex::default(),
            roles_shown: Mutex::default(),
            roles_writing: Mutex::default(),
            roles_read: Mutex::default(),
            roles_retry: Mutex::default(),
            remote: Mutex::new(None),
        };
        let states = [Mutex::new(State {
            last: Some((r.clone(), since_boot())),
            ..State::default()
        })];
        let changed = Changed::default();
        let said = |t: &Toasting, rest: &str| {
            let (a, b) = UnixStream::pair().expect("pair");
            let l = format!("{} {rest}\n", request("role", &config).trim_end());
            (&a).write_all(l.as_bytes()).expect("write");
            a.shutdown(std::net::Shutdown::Write).expect("shutdown");
            answer(
                b,
                &config,
                "",
                &[&host],
                &states,
                &changed,
                t,
                &Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client")),
            )
            .expect("answered");
            let mut out = String::new();
            let mut a = a;
            let _ = a.read_to_string(&mut out);
            out
        };
        let mode = |m: u32| {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).expect("chmod");
        };
        let t = toasting(crate::roles::Roles::load(Some(file.clone()), 0).with_hosts(1));
        mode(0o500);
        assert_eq!(said(&t, "- - on host-a 42-99 6 lead"), "ERR save\n");
        assert!(!file.exists());
        // kept in memory all the same
        assert!(said(&t, "- - list").starts_with("ok 1\nlead\tc:c-six\t"));
        mode(0o700);
        // the next poll's turn writes it
        let log = Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client"));
        let seen = see_roles(&config, &t, &log, (0, &host), &r, 0);
        write_roles(&config, &t, &log, (0, &host), seen);
        let text = std::fs::read_to_string(&file).expect("written at the retry");
        assert!(text.contains("c:c-six\tlead\t+"), "{text}");
        // a file that is not the roles', which cannot be moved aside: blocked, never written over
        std::fs::write(&file, "not ours\n").expect("write");
        mode(0o500);
        let t = toasting(crate::roles::Roles::load(Some(file.clone()), 0).with_hosts(1));
        mode(0o700);
        assert!(lock(&t.roles).blocked());
        assert_eq!(said(&t, "- - on host-a 42-99 6 lead"), "ERR blocked\n");
        assert_eq!(
            std::fs::read_to_string(&file).expect("still there"),
            "not ours\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Many panes' roles written in lists that tmux takes, each under ARGV_MAX bytes and ARGV_WORDS words, every pane once and in order (hunt:
    /// one list for all was refused from about 150 panes and sent again at every poll).
    #[test]
    fn many_panes_roles_go_in_lists_tmux_takes() {
        let conv = crate::roles::Conv::parse("c:abc").expect("conv");
        let panes: Vec<Look> = (0..400)
            .map(|p| Look {
                pane: p,
                conv: conv.clone(),
                polled: None,
            })
            .collect();
        let long = format!("c:abc{}", "%1+r".repeat(500));
        let values: Vec<Option<String>> = (0..400)
            .map(|p| match p % 3 {
                0 => None,
                1 => Some("c:abc%1+lead".to_owned()),
                _ => Some(long.clone()),
            })
            .collect();
        let writes: Vec<usize> = (0..400).collect();
        let lists = role_lists(&writes, &values, &panes);
        assert!(lists.len() > 1, "{}", lists.len());
        let mut seen = Vec::new();
        let mut total = 0;
        for (l, n) in &lists {
            let words: Vec<&str> = l.iter().map(String::as_str).collect();
            assert!(
                words.len() < crate::bar::ARGV_WORDS,
                "{} words",
                words.len()
            );
            assert!(
                crate::bar::cost(&words) <= crate::bar::ARGV_MAX,
                "{} bytes",
                crate::bar::cost(&words)
            );
            total += crate::bar::cost(&words);
            let before = seen.len();
            for c in words.split(|w| *w == ";") {
                seen.push(c[3].to_owned());
            }
            assert_eq!(seen.len() - before, *n, "a list's count of its panes");
        }
        let want: Vec<String> = (0..400).map(|p| format!("%{p}")).collect();
        assert_eq!(seen, want);
        // not split more than it must: each list but the last is more than half full
        assert!(
            lists.len() <= total / (crate::bar::ARGV_MAX / 2) + 1,
            "{} lists for {total} bytes",
            lists.len()
        );
        // the longest command one may hold, a value of VALUE_MOST bytes, is far under what one call takes
        let long = "x".repeat(crate::roles::VALUE_MOST);
        let most = [
            "set-option",
            "-p",
            "-t",
            "%4294967295",
            crate::roles::OPTION,
            &long,
        ];
        assert!(crate::bar::cost(&most) * 2 < crate::bar::ARGV_MAX);
    }

    /// Another machine's answer for the roles: its pane's value is merged (an older holder there loses to the newer one here, and is written
    /// off), the panes whose value is another than the records' are to be written, a quiet answer after that writes and parses nothing, and an
    /// agent that does not take `role` gets no writes. Nothing here runs ssh or tmux: the writes are only worked out (`roles_to_write`).
    #[test]
    fn another_machines_panes_are_read_and_their_older_holder_written_off() {
        let config = daneel_core::config::from_value(
            daneel_json::parse(
                r#"{"self":{"name":"host-c"},"hosts":{"host-a":{}},"tmux":{"socket":"/nonexistent-daneel-test/t.sock"},"roles":{"lead":{"holders":"one"}}}"#,
            )
            .expect("JSON"),
        )
        .expect("config");
        let far = Host {
            name: "host-a".into(),
            ssh: "host-a".into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local: false,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let now = crate::roles::stamp_now();
        let (old, new) = (now - 2000, now - 1000);
        let reply = |caps: &str, five: &str, six: &str| {
            let line = |pane: &str, conversation: &str, value: &str| {
                let window = pane.replace('%', "@");
                let f = [
                    "s",
                    "3",
                    &window,
                    pane,
                    "w",
                    "claude",
                    "idle",
                    conversation,
                    "",
                    "1",
                    "1",
                    "0",
                    "17",
                    "/tmp",
                    "t",
                    "0",
                    "1",
                    "-",
                    "",
                    "",
                    value,
                ];
                f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
            };
            let text = format!(
                "DANEEL 1 0 hello,{caps} UP 42 99 3.8a\n{}\n{}\nEND n\n",
                line("%5", "c-old", five),
                line("%6", "c-new", six)
            );
            daneel_proto::parse(text.as_bytes(), "n").expect("parses")
        };
        let toasting = Toasting {
            start: Instant::now(),
            queue: Mutex::new((crate::toast::Toasts::with([0; 4]), Vec::new())),
            news: Mutex::new(Vec::new()),
            missed: Mutex::new(crate::missed::List::default()),
            ended: Mutex::new(crate::ended::List::new(0)),
            started: 0,
            silent: Mutex::new(Vec::new()),
            cut: Mutex::default(),
            next_at: Mutex::new(String::new()),
            usage: Mutex::default(),
            asks: Mutex::default(),
            asks_written: Mutex::default(),
            private_written: Mutex::default(),
            roles: Mutex::new(crate::roles::Roles::default().with_hosts(2)),
            roles_written: Mutex::default(),
            roles_shown: Mutex::default(),
            roles_writing: Mutex::default(),
            roles_read: Mutex::default(),
            roles_retry: Mutex::default(),
            remote: Mutex::new(None),
        };
        let log = Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client"));
        let c = |id: &str| crate::roles::Conv::parse(&format!("c:{id}")).expect("conv");
        lock(&toasting.roles)
            .merge(&config.roles, &c("c-new"), "lead", true, new, 0)
            .expect("room");
        // host-a was off when c-new got it: its pane still says c-old holds it, from before
        let r = reply("snapshot6,role", &format!("c:c-old%{old}+lead"), "");
        let seen = see_roles(&config, &toasting, &log, (0, &far), &r, now);
        assert_eq!(
            lock(&toasting.roles).holders("lead"),
            vec![(c("c-new"), new)],
            "the newer holder wins"
        );
        let (server, looks) = seen.panes.expect("an agent that takes role");
        assert_eq!(
            looks.iter().map(|l| l.pane).collect::<Vec<_>>(),
            [5, 6],
            "{looks:?}"
        );
        let (_, values, writes) = roles_to_write(&config, &toasting, 0, server, &looks);
        assert_eq!(writes, [0, 1]);
        assert_eq!(
            values[0].as_deref(),
            Some(format!("c:c-old%{new}-lead").as_str())
        );
        assert_eq!(
            values[1].as_deref(),
            Some(format!("c:c-new%{new}+lead").as_str())
        );
        // the panes hold that now: taken as given, and a quiet answer after it looks at nothing
        let (v5, v6) = (values[0].clone().expect("v"), values[1].clone().expect("v"));
        let r = reply("snapshot6,role", &v5, &v6);
        let seen = see_roles(&config, &toasting, &log, (0, &far), &r, now);
        let (server, looks) = seen.panes.expect("looked at");
        let (_, _, writes) = roles_to_write(&config, &toasting, 0, server, &looks);
        assert!(writes.is_empty(), "{writes:?}");
        let seen = see_roles(&config, &toasting, &log, (0, &far), &r, now);
        assert!(seen.panes.expect("looked at").1.is_empty());
        // a pane whose value something unset: written again
        let r = reply("snapshot6,role", &v5, "");
        let (_, looks) = see_roles(&config, &toasting, &log, (0, &far), &r, now)
            .panes
            .expect("looked at");
        assert_eq!(looks.iter().map(|l| l.pane).collect::<Vec<_>>(), [6]);
        // an agent of before: read, never written
        let r = reply("snapshot6", &v5, "");
        assert!(
            see_roles(&config, &toasting, &log, (0, &far), &r, now)
                .panes
                .is_none()
        );
        // not confirmed until every host was asked after it (here one of two)
        assert!(!lock(&toasting.roles).confirmed(new));
        assert_eq!(
            role_reviewer(&toasting, "lead"),
            None,
            "not confirmed: no reviewer yet"
        );
        // an answer that does not say the panes' roles (snapshot2's at a start, an older agent's): no pane written blind (audit: the first
        // poll after a start unset what another machine had given), and its host not counted as asked
        let mut r = reply("snapshot6,role", &v5, "");
        for p in &mut r.panes {
            p.roles = None;
        }
        let later = crate::roles::stamp_now() + 10;
        lock(&toasting.roles).heard("host-b", &[], 0, Some(later + 1));
        let seen = see_roles(&config, &toasting, &log, (0, &far), &r, later + 1);
        let (server, looks) = seen.panes.expect("looked at");
        let (_, _, writes) = roles_to_write(&config, &toasting, 0, server, &looks);
        assert!(writes.is_empty(), "{looks:?}");
        assert!(!lock(&toasting.roles).confirmed(later));
        // the same answer with the roles said counts
        let r = reply("snapshot6,role", &v5, &v6);
        see_roles(&config, &toasting, &log, (0, &far), &r, later + 1);
        assert!(lock(&toasting.roles).confirmed(later));
        let states = [Mutex::new(State::default())];
        let listed = || role_list(&config, &[&far], &states, &toasting);
        assert!(listed().contains("\t1\n"), "{}", listed());
        // asks.reviewer = role:lead: its confirmed holder's conversation; none for a role nobody holds
        assert_eq!(
            role_reviewer(&toasting, "lead")
                .as_ref()
                .map(crate::roles::Conv::id),
            Some("c-new")
        );
        assert_eq!(role_reviewer(&toasting, "nobody"), None);
        // a pane still says the older holder has it (its write off failed): every host asked, and still not confirmed
        let r = reply("snapshot6,role", &format!("c:c-old%{old}+lead"), &v6);
        see_roles(&config, &toasting, &log, (0, &far), &r, later + 2);
        assert!(lock(&toasting.roles).confirmed(later));
        assert!(listed().ends_with("\t0\n"), "{}", listed());
        assert_eq!(
            role_reviewer(&toasting, "lead"),
            None,
            "not while a pane shows another holder"
        );
    }

    /// With asks.reviewer set, the socket's asks withhold the private ones from every caller that is not a placed pane of this machine with no
    /// agent in it: the reviewer, any agent's pane, no caller, a CLI of before, another server, a pane not in the answer; the shell's pane gets
    /// all. `private on` is taken from anyone and answers the same whatever the pane was; off and toggle only from the shell's pane, every other
    /// caller getting the one refusal (before the pane is looked up) and nothing changing. A review of a private ask is refused as no ask.
    /// Negatives: with asks.reviewer unset, or nothing private, nothing is withheld.
    /// `daneel role`'s request: list from anyone; on and off refused from an agent's pane and from a pane the service cannot place, taken from
    /// a shell's pane and from no pane (the menu); a role of one holder ends the older holder; only names reach the records and the pane's
    /// value. Its tmux is a socket that is not there: the pane writes fail, and the next poll would try them again.
    #[test]
    fn the_socket_gives_a_role_from_a_person_only() {
        use std::os::unix::net::UnixStream;
        let (_, host) = missed_config();
        let config = daneel_core::config::from_value(
            daneel_json::parse(
                r#"{"self":{"name":"host-a"},"hosts":{"host-a":{}},"tmux":{"socket":"/nonexistent-daneel-test/t.sock"},"roles":{"lead":{"holders":"one"},"my role":{"mark":"M"}}}"#,
            )
            .expect("JSON"),
        )
        .expect("config");
        let line = |pane: &str, command: &str, state: &str, conversation: &str| {
            let window = pane.replace('%', "@");
            let f = [
                "s",
                "3",
                &window,
                pane,
                "w",
                command,
                state,
                conversation,
                "",
                "1",
                "1",
                "0",
                "17",
                "/tmp",
                "t",
            ];
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        };
        // 5 and 6: agents with conversations; 7: an agent with none yet; 10: the person's shell
        let text = format!(
            "DANEEL 1 0 hello UP 42 99 3.8a\n{}\n{}\n{}\n{}\nEND n\n",
            line("%5", "claude", "idle", "c-five"),
            line("%6", "claude", "idle", "c-six"),
            line("%7", "claude", "idle", ""),
            line("%10", "sh", "", ""),
        );
        let r = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        let toasting = Toasting {
            start: Instant::now(),
            queue: Mutex::new((crate::toast::Toasts::with([0; 4]), Vec::new())),
            news: Mutex::new(Vec::new()),
            missed: Mutex::new(crate::missed::List::default()),
            ended: Mutex::new(crate::ended::List::new(0)),
            started: 0,
            silent: Mutex::new(Vec::new()),
            cut: Mutex::default(),
            next_at: Mutex::new(String::new()),
            usage: Mutex::default(),
            asks: Mutex::default(),
            asks_written: Mutex::default(),
            private_written: Mutex::default(),
            roles: Mutex::default(),
            roles_written: Mutex::default(),
            roles_shown: Mutex::default(),
            roles_writing: Mutex::default(),
            roles_read: Mutex::default(),
            roles_retry: Mutex::default(),
            remote: Mutex::new(None),
        };
        let states = [Mutex::new(State {
            last: Some((r, since_boot())),
            ..State::default()
        })];
        let changed = Changed::default();
        let said = |rest: &str| {
            let (a, b) = UnixStream::pair().expect("pair");
            let l = format!("{} {rest}\n", request("role", &config).trim_end());
            (&a).write_all(l.as_bytes()).expect("write");
            a.shutdown(std::net::Shutdown::Write).expect("shutdown");
            answer(
                b,
                &config,
                "",
                &[&host],
                &states,
                &changed,
                &toasting,
                &Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client")),
            )
            .expect("answered");
            let mut out = String::new();
            let mut a = a;
            let _ = a.read_to_string(&mut out);
            out
        };
        assert_eq!(said("- - list"), "ok 0\n");
        for (rest, want) in [
            // an agent's pane, its own or another's, and a pane the service cannot place: refused before anything is looked up
            ("42 5 on host-a 42-99 5 lead", "ERR refused\n"),
            ("42 6 on host-a 42-99 5 lead", "ERR refused\n"),
            ("42 7 off host-a 42-99 5 lead", "ERR refused\n"),
            ("42 77 on host-a 42-99 5 lead", "ERR refused\n"),
            ("43 10 on host-a 42-99 5 lead", "ERR refused\n"),
            // the rest of the request
            ("42 10 on host-a 42-99 5 nobody", "ERR no_role\n"),
            ("42 10 on host-b 42-99 5 lead", "ERR no_host\n"),
            ("42 10 on host-a 41-99 5 lead", "ERR no_pane\n"),
            ("42 10 on host-a 42-99 7 lead", "ERR no_conversation\n"),
            ("42 10 on host-a 42 5 lead", "ERR usage\n"),
            ("42 10 maybe host-a 42-99 5 lead", "ERR usage\n"),
            ("42 10 on host-a 42-99 5", "ERR usage\n"),
            // a caller that cannot be read: `- -` alone is no pane
            ("? ? on host-a 42-99 5 lead", "ERR refused\n"),
            ("- 10 on host-a 42-99 5 lead", "ERR refused\n"),
            ("42 - on host-a 42-99 5 lead", "ERR refused\n"),
            // a shell's pane, and no pane at all (the menu's run-shell)
            ("42 10 on host-a 42-99 5 lead", "ok on\n"),
            ("- - on host-a 42-99 5 my role", "ok on\n"),
        ] {
            assert_eq!(said(rest), want, "{rest:?}");
        }
        let listed = said("42 5 list");
        assert!(listed.starts_with("ok 2\n"), "{listed:?}");
        assert!(listed.contains("lead\tc:c-five\t"), "{listed:?}");
        assert!(listed.contains("my role\tc:c-five\t"), "{listed:?}");
        assert!(listed.contains("\thost-a\t42-99\t5\t1\n"), "{listed:?}");
        // one holder: the newer ends the older
        assert_eq!(said("- - on host-a 42-99 6 lead"), "ok on\n");
        let listed = said("- - list");
        assert!(listed.starts_with("ok 2\n"), "{listed:?}");
        assert!(listed.contains("lead\tc:c-six\t"), "{listed:?}");
        assert!(!listed.contains("lead\tc:c-five\t"), "{listed:?}");
        // the record of the old holder, as its pane would get it: its off, at the new holder's stamp, names only
        let v = lock(&toasting.roles)
            .pane_value(
                &crate::roles::Conv::parse("c:c-five").expect("conv"),
                |_| false,
            )
            .expect("value");
        let (conv, roles) = crate::roles::parse_value(&v).expect("ours");
        assert_eq!(conv.id, "c-five");
        assert_eq!(
            roles
                .iter()
                .map(|r| (r.role.as_str(), r.on))
                .collect::<Vec<_>>(),
            [("lead", false), ("my role", true)]
        );
        // the pane writes failed (no such tmux): nothing is taken as given, so the next poll tries them
        assert!(lock(&toasting.roles_shown).is_empty());
        assert_eq!(said("- - off host-a 42-99 5 my role"), "ok off\n");
        let listed = said("- - list");
        assert!(listed.starts_with("ok 1\nlead\tc:c-six\t"), "{listed:?}");
    }

    #[test]
    fn the_socket_withholds_private_asks_from_the_reviewer() {
        use std::os::unix::net::UnixStream;
        const R: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let (_, host) = missed_config();
        // the pane's first process: this test's own (the asker of its reviews, the socket pair's peer), as in the test above
        TEST_PANE_PID.with(|c| c.set(Some(std::process::id())));
        let with = |reviewer: &str| {
            daneel_core::config::from_value(
                daneel_json::parse(&format!(
                    r#"{{"self":{{"name":"host-a"}},"hosts":{{"host-a":{{}}}}{reviewer}}}"#
                ))
                .expect("JSON"),
            )
            .expect("config")
        };
        // pane 5: the reviewer; 9: another agent (its conversation); 6 asks with no conversation, 8 asks with one; 10: the person's shell; 11:
        // an agent by its command whose conversation no poll has seen yet; 12: a pane whose agent state is set (its command a shell)
        let line = |window: &str, pane: &str, command: &str, state: &str, conversation: &str| {
            let f = [
                "s",
                "3",
                window,
                pane,
                "w",
                command,
                state,
                conversation,
                "",
                "1",
                "1",
                "0",
                "17",
                "/tmp",
                "t",
            ];
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        };
        let text = format!(
            "DANEEL 1 0 hello UP 42 99 3.8a\n{}\n{}\n{}\n{}\n{}\n{}\n{}\nEND n\n",
            line("@5", "%5", "claude", "idle", R),
            line("@6", "%6", "claude", "blocked:permission", ""),
            line("@8", "%8", "claude", "blocked:permission", "c-eight"),
            line("@9", "%9", "claude", "idle", "c-nine"),
            line("@10", "%10", "sh", "", ""),
            line("@11", "%11", "opencode", "", ""),
            line("@12", "%12", "sh", "idle", "")
        );
        let mut r = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        // 13: bwrap with no conversation (it may run an agent); 14: a shell in front whose start command named an agent (the poll's flag)
        let shell = r
            .panes
            .iter()
            .find(|p| p.pane_id == 10)
            .cloned()
            .expect("pane 10");
        r.panes.push(daneel_proto::Pane {
            pane_id: 13,
            window_id: 13,
            command: "bwrap".into(),
            ..shell.clone()
        });
        r.panes.push(daneel_proto::Pane {
            pane_id: 14,
            window_id: 14,
            command: "zsh".into(),
            agent_start: Some(true),
            ..shell
        });
        let toasting = Toasting {
            start: Instant::now(),
            queue: Mutex::new((crate::toast::Toasts::with([0; 4]), Vec::new())),
            news: Mutex::new(Vec::new()),
            missed: Mutex::new(crate::missed::List::default()),
            ended: Mutex::new(crate::ended::List::new(0)),
            started: 0,
            silent: Mutex::new(Vec::new()),
            cut: Mutex::default(),
            next_at: Mutex::new(String::new()),
            usage: Mutex::default(),
            asks: Mutex::default(),
            asks_written: Mutex::default(),
            private_written: Mutex::default(),
            roles: Mutex::default(),
            roles_written: Mutex::default(),
            roles_shown: Mutex::default(),
            roles_writing: Mutex::default(),
            roles_read: Mutex::default(),
            roles_retry: Mutex::default(),
            remote: Mutex::new(None),
        };
        lock(&toasting.asks).see_at("host-a", &r, 100, Duration::from_secs(100));
        let states = [Mutex::new(State {
            last: Some((r, since_boot())),
            ..State::default()
        })];
        let changed = Changed::default();
        let said = |config: &Config, verb: &str, rest: &str| {
            let (a, b) = UnixStream::pair().expect("pair");
            let head = request(verb, config);
            let l = if rest.is_empty() {
                head
            } else {
                format!("{} {rest}\n", head.trim_end())
            };
            (&a).write_all(l.as_bytes()).expect("write");
            a.shutdown(std::net::Shutdown::Write).expect("shutdown");
            answer(
                b,
                config,
                "",
                &[&host],
                &states,
                &changed,
                &toasting,
                &Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client")),
            )
            .expect("answered");
            let mut out = String::new();
            let mut a = a;
            let _ = a.read_to_string(&mut out);
            out
        };
        let shown = |config: &Config, rest: &str| -> (Vec<u32>, u64) {
            let out = said(config, "asks", rest);
            let v = daneel_json::parse(out.trim_end()).expect("JSON");
            let (l, _) = crate::asks::from_wire(&v).expect("asks");
            (
                l.iter().map(|a| a.pane).collect(),
                crate::asks::private_of(&v),
            )
        };
        let config = with(&format!(r#","asks":{{"reviewer":"{R}"}}"#));
        // nothing private yet: the reviewer sees all
        assert_eq!(shown(&config, "42 5"), (vec![6, 8], 0));
        for (rest, want) in [
            // on from anyone, the same answer marked or not
            ("42 5 on host-a 42-99 6", "ok on\n"),
            ("42 5 on host-a 42-99 6", "ok on\n"),
            ("- - on host-a 42-99 77", "ERR no_pane\n"),
            ("- - on host-a 41-99 6", "ERR no_pane\n"),
            ("- - on host-b 42-99 6", "ERR no_host\n"),
            ("- - on host-a 42 6", "ERR usage\n"),
            ("- - maybe host-a 42-99 6", "ERR usage\n"),
            ("- - on host-a 42-99 6 7", "ERR usage\n"),
            // off and toggle: the reviewer, an agent's pane, no caller, another server, a pane not in the answer are refused, before the
            // pane is looked up
            ("42 5 off host-a 42-99 6", "ERR refused\n"),
            ("42 8 toggle host-a 42-99 6", "ERR refused\n"),
            ("- - off host-a 42-99 6", "ERR refused\n"),
            ("43 10 off host-a 42-99 6", "ERR refused\n"),
            ("42 77 toggle host-a 42-99 6", "ERR refused\n"),
            ("42 11 off host-a 42-99 6", "ERR refused\n"),
            ("42 12 off host-a 42-99 6", "ERR refused\n"),
            ("42 6 off host-a 42-99 6", "ERR refused\n"),
            ("42 13 off host-a 42-99 6", "ERR refused\n"),
            ("42 14 toggle host-a 42-99 6", "ERR refused\n"),
            ("42 5 off host-a 42-99 77", "ERR refused\n"),
            // and so are what shows or takes off a mark by its line
            ("42 5 list", "ERR refused\n"),
            ("- - list", "ERR refused\n"),
            ("42 8 forget w:host-a 42-99 6", "ERR refused\n"),
            ("42 5 forget c:nothing", "ERR refused\n"),
            ("42 10 list x", "ERR usage\n"),
            ("42 10 forget", "ERR usage\n"),
        ] {
            assert_eq!(said(&config, "private", rest), want, "{rest:?}");
        }
        // withheld from all of those, and from another agent's pane; the shell's pane gets all
        for rest in [
            "42 5", "42 6", "42 8", "42 9", "42 11", "42 12", "42 13", "42 14", "- -", "", "43 10",
            "42 77",
        ] {
            let out = said(&config, "asks", rest);
            assert!(!out.contains("\"pane\":6"), "{rest:?}: {out}");
            assert_eq!(shown(&config, rest), (vec![8], 1), "{rest:?}");
        }
        assert_eq!(shown(&config, "42 10"), (vec![6, 8], 0));
        // no reviewer: nothing withheld from anybody
        assert_eq!(shown(&with(""), "- -"), (vec![6, 8], 0));
        // a review of the private ask is refused as none; the other is kept
        assert_eq!(
            said(&config, "review", "host-a 6 42 5 fine"),
            "ERR no_ask\n"
        );
        assert_eq!(said(&config, "review", "host-a 8 42 5 fine"), "ok\n");
        // the shell's pane: toggle and off
        assert_eq!(
            said(&config, "private", "42 10 toggle host-a 42-99 6"),
            "ok off\n"
        );
        assert_eq!(shown(&config, "42 5"), (vec![6, 8], 0));
        assert_eq!(
            said(&config, "private", "42 10 toggle host-a 42-99 6"),
            "ok on\n"
        );
        assert_eq!(
            said(&config, "private", "42 10 off host-a 42-99 6"),
            "ok off\n"
        );
        assert_eq!(shown(&config, "42 5"), (vec![6, 8], 0));
        // by its conversation
        assert_eq!(
            said(&config, "private", "42 5 on host-a 42-99 8"),
            "ok on\n"
        );
        assert_eq!(shown(&config, "42 5"), (vec![6], 1));
        // the shell's pane lists the marks and takes one off by its line
        let listed = said(&config, "private", "42 10 list");
        let mut lines = listed.lines();
        assert_eq!(lines.next(), Some("ok 2"), "{listed}");
        assert!(
            lines.next().is_some_and(|l| l.starts_with("c:c-eight\t")),
            "{listed}"
        );
        assert_eq!(lines.next(), Some("w:host-a 42-99 8\t-"), "{listed}");
        assert_eq!(
            said(&config, "private", "42 10 forget c:c-nothing"),
            "ERR no_mark\n"
        );
        assert_eq!(
            said(&config, "private", "42 10 forget w:host-a 42-99 8"),
            "ok off\n"
        );
        assert_eq!(
            shown(&config, "42 5"),
            (vec![6], 1),
            "its conversation's mark holds"
        );
        assert_eq!(
            said(&config, "private", "42 10 forget c:c-eight"),
            "ok off\n"
        );
        assert_eq!(shown(&config, "42 5"), (vec![6, 8], 0));
        assert_eq!(said(&config, "private", "42 10 list"), "ok 0\n");
    }

    /// A save of the marks that fails is said to the CLI (`ERR save`), on as well whether the pane was marked or not (on always writes), and the
    /// marks stay to be written: the next poll's or request's write tries again, and once it can, the file holds them.
    #[test]
    fn a_failed_save_of_the_marks_is_said_and_tried_again() {
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::net::UnixStream;
        let (_, host) = missed_config();
        let config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"self":{"name":"host-a"},"hosts":{"host-a":{}}}"#)
                .expect("JSON"),
        )
        .expect("config");
        let f = [
            "s",
            "3",
            "@6",
            "%6",
            "w",
            "claude",
            "blocked:permission",
            "c-six",
            "",
            "1",
            "1",
            "0",
            "17",
            "/tmp",
            "t",
        ];
        let text = format!(
            "DANEEL 1 0 hello UP 42 99 3.8a\n{}\nEND n\n",
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        );
        let r = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        let dir = std::env::temp_dir().join(format!("daneel-private-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let file = dir.join(crate::private::FILE);
        let toasting = Toasting {
            start: Instant::now(),
            queue: Mutex::new((crate::toast::Toasts::with([0; 4]), Vec::new())),
            news: Mutex::new(Vec::new()),
            missed: Mutex::new(crate::missed::List::default()),
            ended: Mutex::new(crate::ended::List::new(0)),
            started: 0,
            silent: Mutex::new(Vec::new()),
            cut: Mutex::default(),
            next_at: Mutex::new(String::new()),
            usage: Mutex::default(),
            asks: Mutex::new(
                crate::asks::Inbox::load(None, &["host-a"])
                    .with_private(Vec::new(), Some(file.clone())),
            ),
            asks_written: Mutex::default(),
            private_written: Mutex::default(),
            roles: Mutex::default(),
            roles_written: Mutex::default(),
            roles_shown: Mutex::default(),
            roles_writing: Mutex::default(),
            roles_read: Mutex::default(),
            roles_retry: Mutex::default(),
            remote: Mutex::new(None),
        };
        let states = [Mutex::new(State {
            last: Some((r, since_boot())),
            ..State::default()
        })];
        let changed = Changed::default();
        let said = |rest: &str| {
            let (a, b) = UnixStream::pair().expect("pair");
            let l = format!("{} {rest}\n", request("private", &config).trim_end());
            (&a).write_all(l.as_bytes()).expect("write");
            a.shutdown(std::net::Shutdown::Write).expect("shutdown");
            answer(
                b,
                &config,
                "",
                &[&host],
                &states,
                &changed,
                &toasting,
                &Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client")),
            )
            .expect("answered");
            let mut out = String::new();
            let mut a = a;
            let _ = a.read_to_string(&mut out);
            out
        };
        let mode = |m: u32| {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).expect("chmod");
        };
        mode(0o500);
        assert_eq!(said("- - on host-a 42-99 6"), "ERR save\n");
        // marked already: the same answer
        assert_eq!(said("- - on host-a 42-99 6"), "ERR save\n");
        assert!(!file.exists());
        mode(0o700);
        // the next write tries again: a poll's (keep_asks) here
        keep_asks(
            &toasting,
            &Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client")),
            "host-a",
            |_| (Vec::new(), false),
        );
        let text = std::fs::read_to_string(&file).expect("written at the retry");
        assert!(
            text.contains("c:c-six ") && text.contains("w:host-a 42-99 6"),
            "{text}"
        );
        assert_eq!(said("- - on host-a 42-99 6"), "ok on\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A clear takes at most CLEAR_IDS ids, as the panel sends them: the request limit (1024 bytes since reviews) would admit about 500.
    #[test]
    fn a_clear_takes_at_most_clear_ids() {
        let line: Vec<String> = (1..=40u64).map(|i| i.to_string()).collect();
        let ids = clear_ids(&line.join(","));
        assert_eq!(ids, (1..=CLEAR_IDS as u64).collect::<Vec<_>>());
        assert_eq!(clear_ids("1,x,2"), [1, 2]);
    }

    /// What the socket makes of a clear: junk ids are left out, an empty list clears nothing, a line that is cut (no newline within the
    /// limit) is not taken at all.
    #[test]
    fn the_socket_takes_a_clear_as_it_is_written() {
        use std::os::unix::net::UnixStream;
        let (config, host) = missed_config();
        let toasting = Toasting {
            start: Instant::now(),
            queue: Mutex::new((crate::toast::Toasts::with([0; 4]), Vec::new())),
            news: Mutex::new(Vec::new()),
            missed: Mutex::new(crate::missed::List::default()),
            ended: Mutex::new(crate::ended::List::new(0)),
            started: 0,
            silent: Mutex::new(Vec::new()),
            cut: Mutex::default(),
            next_at: Mutex::new(String::new()),
            usage: Mutex::default(),
            asks: Mutex::default(),
            asks_written: Mutex::default(),
            private_written: Mutex::default(),
            roles: Mutex::default(),
            roles_written: Mutex::default(),
            roles_shown: Mutex::default(),
            roles_writing: Mutex::default(),
            roles_read: Mutex::default(),
            roles_retry: Mutex::default(),
            remote: Mutex::new(None),
        };
        let item = |pane: u32| daneel_infra::notify::Item {
            key: crate::missed::item_key("host-a", (42, 99), pane),
            host: "host-a".into(),
            window: 3,
            session: "main".into(),
            pane: i64::from(pane),
            apart: Default::default(),
            name: "w".into(),
            kind: daneel_infra::notify::Kind::Asks,
            watched: false,
            snoozed: false,
            ended: false,
        };
        for p in 1..=3 {
            lock(&toasting.missed).add_all(entry_of_item(&item(p), 1));
        }
        let ids: Vec<u64> = lock(&toasting.missed)
            .entries()
            .iter()
            .map(|e| e.id)
            .collect();
        let states = [Mutex::new(State::default())];
        let said = |line: &str| {
            let (a, b) = UnixStream::pair().expect("pair");
            (&a).write_all(line.as_bytes()).expect("write");
            a.shutdown(std::net::Shutdown::Write).expect("shutdown");
            answer(
                b,
                &config,
                "",
                &[&host],
                &states,
                &Changed::default(),
                &toasting,
                &Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client")),
            )
            .expect("answered");
            let mut out = String::new();
            let mut a = a;
            // a line that is cut leaves bytes unread: the close then resets, as an older service did for snooze (audit)
            let _ = a.read_to_string(&mut out);
            out
        };
        let head = request("missed", &config);
        let head = head.trim_end();
        let left = || lock(&toasting.missed).len();
        // junk between the numbers: only the numbers count
        let line = format!("{head} {},x,,-1,{},9z\n", ids[0], ids[2]);
        assert_eq!(said(&line), "ok\n");
        assert_eq!(left(), 1);
        // nothing after the header
        assert_eq!(said(&format!("{head} \n")), "ok\n");
        assert_eq!(said(&format!("{head}\n")), "");
        assert_eq!(left(), 1);
        // too long: the limit cuts it before its newline, and nothing is cleared
        let long = format!("{head} {}{}\n", ids[1], ",1".repeat(2100));
        assert!(long.len() > MAX_REQUEST as usize);
        assert_eq!(said(&long), "");
        assert_eq!(left(), 1);
        assert_eq!(said(&format!("{head} {}\n", ids[1])), "ok\n");
        assert_eq!(left(), 0);
        // an outcome, as `told` writes it: the longest text, quotes in it, still fits the line; a host that is not the service's is refused
        let told = |host: &str, whole: &str| {
            format!(
                "{} {}\n",
                request("told", &config).trim_end(),
                Value::object([
                    ("host", Value::from(host)),
                    ("server", Value::from("42-99")),
                    ("pane", Value::Int(5)),
                    ("window", Value::Int(3)),
                    ("name", Value::from("w")),
                    ("failed", Value::Bool(true)),
                    ("short", Value::from("nothing opened here")),
                    ("whole", Value::from(whole)),
                ])
            )
        };
        let whole = "\"".repeat(TOLD_BYTES);
        assert_eq!(said(&told("host-a", &whole)), "ok\n");
        assert_eq!(said(&told("host-z", "x")), "ERR usage\n");
        assert_eq!(said(&told("host-a", "")), "ERR usage\n");
        let l = lock(&toasting.missed);
        let kept: Vec<_> = l.entries().iter().filter_map(|e| e.told.clone()).collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].whole, whole);
    }

    /// The panel's report carries the list: `now` follows the pane's state, then "gone", and a clear by ids keeps what came meanwhile.
    #[test]
    fn the_panel_report_lists_what_was_missed_and_its_state_now() {
        let (config, host) = missed_config();
        let toasting = Toasting {
            start: Instant::now(),
            queue: Mutex::new((crate::toast::Toasts::with([0; 4]), Vec::new())),
            news: Mutex::new(Vec::new()),
            missed: Mutex::new(crate::missed::List::default()),
            ended: Mutex::new(crate::ended::List::new(0)),
            started: 0,
            silent: Mutex::new(Vec::new()),
            cut: Mutex::default(),
            next_at: Mutex::new(String::new()),
            usage: Mutex::default(),
            asks: Mutex::default(),
            asks_written: Mutex::default(),
            private_written: Mutex::default(),
            roles: Mutex::default(),
            roles_written: Mutex::default(),
            roles_shown: Mutex::default(),
            roles_writing: Mutex::default(),
            roles_read: Mutex::default(),
            roles_retry: Mutex::default(),
            remote: Mutex::new(None),
        };
        let states = [Mutex::new(State {
            last: Some((reply(42, 99, "blocked:permission"), since_boot())),
            ..State::default()
        })];
        let item = |pane: u32| daneel_infra::notify::Item {
            key: crate::missed::item_key("host-a", (42, 99), pane),
            host: "host-a".into(),
            window: 3,
            session: "main".into(),
            pane: i64::from(pane),
            apart: Default::default(),
            name: "w".into(),
            kind: daneel_infra::notify::Kind::Asks,
            watched: false,
            snoozed: false,
            ended: false,
        };
        let missed_of = |text: &str| {
            let v = daneel_json::parse(text).expect("JSON");
            let Some(panel::Answer::Hosts(h)) = panel::from_wire(&v) else {
                panic!("{text}");
            };
            h[0].missed.clone()
        };
        lock(&toasting.missed).add_all(entry_of_item(&item(5), 700));
        lock(&toasting.missed).add_all(entry_of_item(&item(6), 710));
        let m = missed_of(&panel_text(&config, &[&host], &states, &toasting, false));
        // newest first; pane 5 still asks, pane 6 is not there
        assert_eq!(
            m.iter()
                .map(|m| (m.pane, m.now.as_str(), m.at))
                .collect::<Vec<_>>(),
            [(6, "gone", 710), (5, "asks", 700)]
        );
        // answered: it stays, with its state now
        lock(&states[0]).last = Some((reply(42, 99, "busy"), since_boot()));
        let m = missed_of(&panel_text(&config, &[&host], &states, &toasting, false));
        assert_eq!(m[1].now, "working");
        // the panel showed these two; a third was made meanwhile
        let shown: Vec<u64> = m.iter().map(|m| m.id).collect();
        lock(&toasting.missed).add_all(entry_of_item(&item(7), 720));
        lock(&toasting.missed).clear(&shown);
        let m = missed_of(&panel_text(&config, &[&host], &states, &toasting, false));
        assert_eq!(m.iter().map(|m| m.pane).collect::<Vec<_>>(), [7]);
    }

    /// What the service puts on the bar of other machines' sessions (remote_sessions, the audit of B1, MEDIUM 4): every machine but this one;
    /// a pane once, though the answer lists it twice; `chosen` only the machines of bar.remote.hosts; `off` none; a machine is reached while
    /// its answer is still counted (`is_current`, the rule the panel keeps: P1's audit, LOW 3), past that its pills stay, not reached.
    /// Negatives, each measured red: the `off` test taken out (two sessions), the `chosen` filter taken out (host-c's too), this machine kept
    /// (three), the pane's duplicate kept (four), `reached` always true.
    #[test]
    fn the_bar_gets_other_machines_sessions_as_the_settings_say() {
        let host = |name: &str, local| Host {
            name: name.into(),
            ssh: name.into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let (a, b, c) = (
            host("host-a", true),
            host("host-b", false),
            host("host-c", false),
        );
        let config = |remote: &str| {
            daneel_core::config::from_value(
                daneel_json::parse(&format!(
                    r#"{{"hosts":{{"host-b":{{}},"host-c":{{}}}},"bar":{{"remote":{remote}}}}}"#
                ))
                .expect("JSON"),
            )
            .expect("valid")
        };
        // host-c answered at the boot: long past what is counted
        let answered = |at: Duration| {
            Mutex::new(State {
                last: Some((reply(42, 99, "busy"), at)),
                ..State::default()
            })
        };
        let states = [
            answered(since_boot()),
            answered(since_boot()),
            answered(Duration::ZERO),
        ];
        let got = |remote: &str| {
            remote_sessions(&config(remote), &[&a, &b, &c], &states, None)
                .into_iter()
                .map(|s| (s.host, s.pane, s.name, s.reached))
                .collect::<Vec<_>>()
        };
        let both = [
            ("host-b".to_owned(), 5, "w".to_owned(), true),
            ("host-c".to_owned(), 5, "w".to_owned(), false),
        ];
        assert_eq!(got("{}"), both);
        assert_eq!(got(r#"{"show":"all"}"#), both);
        assert_eq!(got(r#"{"show":"chosen","hosts":["host-b"]}"#), both[..1]);
        assert_eq!(got(r#"{"show":"chosen"}"#), []);
        assert_eq!(got(r#"{"show":"off","hosts":["host-b"]}"#), []);
        // a remote pill's menu set it since (`daneel bar remote`, the `remote` request): over the file's, checked as the file is. Negative:
        // with `shown` not read, host-c's pill stayed under "chosen host-b" and the next assertion was red.
        let set = remote_shown("chosen host-b", &[&a, &b, &c]).expect("taken");
        let over = remote_sessions(&config("{}"), &[&a, &b, &c], &states, Some(&set));
        assert_eq!(
            over.iter().map(|s| s.host.as_str()).collect::<Vec<_>>(),
            ["host-b"]
        );
        let off = remote_shown("off ", &[&a, &b, &c]).expect("taken");
        assert!(remote_sessions(&config("{}"), &[&a, &b, &c], &states, Some(&off)).is_empty());
        for bad in [
            "maybe",
            "chosen host-z",
            "chosen host-b,host-b",
            "chosen host-b host-c",
            "",
        ] {
            assert_eq!(remote_shown(bad, &[&a, &b, &c]), None, "{bad:?}");
        }
    }

    /// A snooze holds while its pane asks the same kind of thing on the same server, before its time; it ends with any of those, and the
    /// counts leave its pane out once, also when a session group lists it twice.
    #[test]
    fn a_snooze_holds_only_for_its_question() {
        let z = Snooze {
            server: (42, 99),
            pane: 5,
            state: "blocked:permission".into(),
            until: 1000,
        };
        let asks = reply(42, 99, "blocked:permission");
        assert!(holds(&z, &asks, 999));
        assert_eq!(
            (
                Counts::of(&asks.panes).blocked,
                counted(&asks, &[z.clone(), z.clone()], 999).blocked
            ),
            (1, 0)
        );
        for (r, now, why) in [
            (&asks, 1000, "its time is up"),
            (
                &reply(42, 98, "blocked:permission"),
                999,
                "the server was started again",
            ),
            (
                &reply(42, 99, "blocked:question"),
                999,
                "another kind of question",
            ),
            (&reply(42, 99, "busy"), 999, "answered"),
        ] {
            assert!(!holds(&z, r, now), "{why}");
            let mut all = vec![z.clone()];
            holding(&mut all, r, now);
            assert!(all.is_empty(), "{why}");
        }
        let mut none = reply(42, 99, "blocked:permission");
        none.server = None;
        assert!(!holds(&z, &none, 999), "no server");
    }

    /// An older service reads 64 bytes of a request and closes on the rest; the client says to restart it, not that it does not answer.
    #[test]
    fn an_older_service_is_told_apart() {
        let dir = std::env::temp_dir().join(format!("dsnz-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("daneel/s")).expect("mkdir");
        let tree =
            daneel_json::parse(r#"{"hosts":{"a-host-with-a-long-name-x":{}}}"#).expect("JSON");
        let config = daneel_core::config::from_value(tree).expect("config");
        let l = UnixListener::bind(socket_path(&dir)).expect("bind");
        let old = std::thread::spawn(move || {
            let (mut peer, _) = l.accept().expect("accept");
            let mut first = [0; 64];
            let _ = peer.read(&mut first);
        });
        let e = snooze(
            &config,
            &dir,
            "a-host-with-a-long-name-x",
            "4294967295-18446744073709551615",
            4_294_967_295,
            15,
        );
        old.join().expect("join");
        let _ = std::fs::remove_dir_all(&dir);
        let e = e.expect_err("refused");
        assert!(e.message.starts_with("restart the service"), "{e:?}");
    }

    /// A poll is numbered as it starts: while its snapshot runs, the count already holds it, so a wait that begins during the poll records
    /// its number and never takes its answer (the answer may have been read before the wait began).
    #[test]
    fn a_poll_is_numbered_before_its_snapshot() {
        let state = Mutex::new(State::default());
        assert_eq!(numbered(&state, || lock(&state).polls), (1, 1));
        assert_eq!(numbered(&state, || lock(&state).polls), (2, 2));
    }

    /// `daneel wait state` against what a service says: `ERR usage` and `ERR no_host` are usage (exit 2) with what was asked; nothing (a
    /// service of before) is no_service, to restart it.
    #[test]
    fn the_pane_request_tells_usage_from_an_older_service() {
        let dir = std::env::temp_dir().join(format!("dpane-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("daneel/s")).expect("mkdir");
        let config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-a":{}}}"#).expect("JSON"),
        )
        .expect("config");
        for (said, code, words) in [
            (&b"ERR usage\n"[..], Code::Usage, "host-a 42-99 5"),
            (b"ERR no_host\n", Code::Usage, "no host host-a"),
            (b"", Code::NoService, "restart it"),
        ] {
            let l = UnixListener::bind(socket_path(&dir)).expect("bind");
            let service = std::thread::spawn(move || {
                let (mut peer, _) = l.accept().expect("accept");
                let mut line = String::new();
                let _ = std::io::BufRead::read_line(&mut std::io::BufReader::new(&peer), &mut line);
                let _ = peer.write_all(said);
            });
            let e = pane_now(&config, &dir, "host-a", "42-99", 5).expect_err("refused");
            service.join().expect("join");
            let _ = std::fs::remove_file(socket_path(&dir));
            assert_eq!(e.code, code, "{e:?}");
            assert!(e.message.contains(words), "{e:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Board 43: a host whose answer lists shells only says "nothing running", not "nothing open" (the panel says "1 tab · no agent in it");
    /// no pane at all says "nothing open". Built from real answers (`Counts::of` skips a pane without an agent state).
    #[test]
    fn a_host_with_shells_is_not_nothing_open() {
        let config = daneel_core::config::from_value(
            daneel_json::parse(r#"{"hosts":{"host-a":{}}}"#).expect("JSON"),
        )
        .expect("config");
        let host = Host {
            name: "host-a".into(),
            ssh: "host-a".into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local: false,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let said = |r: Reply| {
            let states = [Mutex::new(State {
                last: Some((r, since_boot())),
                ..State::default()
            })];
            status_now(&config, &[&host], &states, 0, None).1.hosts
        };
        let shells = said(reply(42, 99, ""));
        assert!(
            shells.contains("nothing running") && !shells.contains("nothing open"),
            "{shells}"
        );
        let mut none = reply(42, 99, "");
        none.panes.clear();
        let none = said(none);
        assert!(
            none.contains("nothing open") && !none.contains("nothing running"),
            "{none}"
        );
    }

    /// Board 24: one missed poll shows nothing on the bar; from the second, ◐ since when; what a person must fix, at once.
    #[test]
    fn a_host_is_down_from_its_second_missed_poll() {
        let with = |motion: &str| {
            daneel_core::config::from_value(
                daneel_json::parse(&format!(
                    r#"{{"hosts":{{"host-a":{{}}}},"ui":{{"motion":"{motion}"}}}}"#
                ))
                .expect("JSON"),
            )
            .expect("config")
        };
        let (config, off) = (with("full"), with("off"));
        let host = Host {
            name: "host-a".into(),
            ssh: "host-a".into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local: false,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let chip_of = |config: &Config, misses, down, code, back: Option<Instant>| {
            let states = [Mutex::new(State {
                last: Some((reply(42, 99, "working"), since_boot())),
                error: Some((Error::new(code, "x"), since_boot())),
                misses,
                down,
                back,
                ..State::default()
            })];
            // what tmux draws of it for a client of 100 columns: the width branches taken, the styles out
            let hosts = status_now(config, &[&host], &states, 0, None).1.hosts;
            if back.is_some() {
                return hosts;
            }
            status::tests::plain(&status::tests::shown_at(&hosts, 100))
        };
        let chip = |misses, down, code| chip_of(&config, misses, down, code, None);
        let one = chip(1, None, Code::HostTimeout);
        assert!(one.contains("host-a ●") && !one.contains('◐'), "{one}");
        // board 24: how long, m:ss, in steps of 5 s (full and reduced); off: since when
        let two = chip(2, Some(unix_now() - 67), Code::HostTimeout);
        assert!(two.contains("host-a ◐ 1:05"), "{two}");
        let still = chip_of(&off, 2, Some(unix_now() - 67), Code::HostTimeout, None);
        assert!(still.contains("host-a ◐ since "), "{still}");
        let auth = chip(1, None, Code::HostAuth);
        assert!(auth.contains("host-a ⚠ auth"), "{auth}");
        // back within 300 ms: its chip on the green tint, in full only; then as before
        let green = format!("{:06x}", daneel_core::theme::TINT_DONE);
        let fresh = chip_of(&config, 0, None, Code::HostTimeout, Some(Instant::now()));
        let old = chip_of(
            &config,
            0,
            None,
            Code::HostTimeout,
            Some(Instant::now() - Duration::from_millis(400)),
        );
        let calm = chip_of(&off, 0, None, Code::HostTimeout, Some(Instant::now()));
        assert!(
            fresh.contains(&green) && !old.contains(&green) && !calm.contains(&green),
            "{fresh}\n{old}\n{calm}"
        );
    }

    /// What the socket takes for a snooze, and what it refuses.
    #[test]
    fn a_snooze_request_is_checked() {
        let host = Host {
            name: "host-a".into(),
            ssh: "host-a".into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local: false,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let hosts = [&host];
        let states = [Mutex::new(State {
            last: Some((reply(42, 99, "blocked:question"), Duration::ZERO)),
            ..State::default()
        })];
        for (args, said) in [
            ("host-a 42-99 5", "ERR usage\n"),
            ("host-a 42-99 5 15 x", "ERR usage\n"),
            ("host-a 42-99 5 -1", "ERR usage\n"),
            ("host-a 42-99 5 1441", "ERR usage\n"),
            ("host-a 42 5 15", "ERR usage\n"),
            ("host-a 99999999999-99 5 15", "ERR usage\n"),
            ("host-a 42-99 %5 15", "ERR usage\n"),
            ("host-z 42-99 5 15", "ERR no_host\n"),
            ("host-a 42-98 5 15", "ERR not_asking\n"),
            ("host-a 42-99 6 15", "ERR not_asking\n"),
            ("host-a 42-99 5 0", "ERR not_snoozed\n"),
            ("host-a 42-99 5 15", "ok\n"),
            ("host-a 42-99 5 15", "ok\n"),
            ("host-a 42-99 5 0", "ok\n"),
            ("host-a 42-99 5 0", "ERR not_snoozed\n"),
        ] {
            assert_eq!(snooze_in(&hosts, &states, args), said, "{args}");
        }
        // Snoozed twice, it is there once, for the question it was given.
        snooze_in(&hosts, &states, "host-a 42-99 5 15");
        snooze_in(&hosts, &states, "host-a 42-99 5 15");
        let held = lock(&states[0]);
        assert_eq!(held.snoozed.len(), 1);
        assert_eq!(held.snoozed[0].state, "blocked:question");
    }

    #[test]
    fn backoff_doubles_to_its_limit_and_starts_over_only_after_a_stable_minute() {
        let mut b = Backoff::new(&Reconnect::DEFAULT);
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
        // its first miss is tried again soon (the test below), the next one where the waits were: 59 good seconds start nothing over
        assert_eq!(b.bad().as_millis(), 500);
        assert_eq!(b.bad().as_secs(), 120, "59 good seconds are not enough");
        // The failure in between starts the minute again, and its quick try is spent
        b.good(t + Duration::from_secs(61));
        b.good(t + Duration::from_secs(120));
        assert_eq!(b.bad().as_secs(), 120);
        b.good(t + Duration::from_secs(200));
        b.good(t + Duration::from_secs(260));
        assert_eq!(b.bad().as_millis(), 500);
    }

    /// Second Panel release check T1 (R1b F10): a host that went again less than a minute after it came back kept its ● and its counts for 75
    /// and 130 s, as its first miss waited the outage before's wait (up to 2 min), and board 24 says lost at the second miss. The first miss
    /// after answers is tried again soon; the outage goes on from where its waits were, so that one which keeps coming and going is not hammered.
    #[test]
    fn a_host_that_goes_again_soon_is_tried_again_soon_once() {
        let mut b = Backoff::new(&Reconnect::DEFAULT);
        let t = Instant::now();
        for _ in 0..9 {
            b.bad();
        }
        b.good(t);
        b.good(t + Duration::from_secs(20));
        assert_eq!(b.bad().as_millis(), 500, "its first miss");
        assert_eq!(b.bad().as_secs(), 120, "then where the waits were");
        assert_eq!(b.bad().as_secs(), 120);
        // the very first miss of all is the shortest too, and doubles from there
        let mut b = Backoff::new(&Reconnect::DEFAULT);
        assert_eq!((b.bad().as_millis(), b.bad().as_millis()), (500, 1000));
        // and after a stable minute the waits start over as they say: 0.5, 1, 2 s (audit: an extra short one)
        let mut b = Backoff::new(&Reconnect::DEFAULT);
        b.bad();
        b.bad();
        b.good(t);
        b.good(t + Duration::from_secs(60));
        let ms: Vec<u128> = (0..3).map(|_| b.bad().as_millis()).collect();
        assert_eq!(ms, [500, 1000, 2000]);
    }

    /// A host that answers one poll and misses the next, over and over, is backed off as before: one quick try in a while, not one at each
    /// answer (audit of the quick first miss: it was asked as often as a host that works, 30 times a minute).
    #[test]
    fn a_host_that_misses_every_other_poll_is_still_backed_off() {
        let mut b = Backoff::new(&Reconnect::DEFAULT);
        let t = Instant::now();
        let mut waits = Vec::new();
        for i in 0..10 {
            b.good(t + Duration::from_secs(i * 2));
            waits.push(b.bad().as_millis());
        }
        assert_eq!(
            waits,
            [
                500, 500, 1000, 2000, 4000, 8000, 16_000, 32_000, 64_000, 120_000
            ]
        );
    }

    /// reconnect.*: the waits follow the configuration.
    #[test]
    fn the_waits_are_settings() {
        let r = Reconnect {
            min: Duration::from_secs(1),
            max: Duration::from_secs(10),
            stable: Duration::from_secs(30),
            parked: Duration::from_secs(600),
        };
        let mut b = Backoff::new(&r);
        let t = Instant::now();
        let ms: Vec<u128> = (0..6).map(|_| b.bad().as_millis()).collect();
        assert_eq!(ms, [1000, 2000, 4000, 8000, 10_000, 10_000]);
        b.good(t);
        b.good(t + Duration::from_secs(30));
        assert_eq!(b.bad().as_millis(), 1000);
        // The shortest and the longest there can be: the longest is reached, nothing overflows.
        let mut b = Backoff::new(&Reconnect {
            min: Duration::from_millis(100),
            max: Duration::from_secs(3600),
            stable: Duration::from_secs(10),
            parked: Duration::from_secs(600),
        });
        let last = (0..40).map(|_| b.bad()).last();
        assert_eq!(last, Some(Duration::from_secs(3600)));
    }

    #[test]
    fn an_answer_from_before_a_suspend_is_not_current() {
        let reply = daneel_proto::parse(b"DANEEL 1 0 hello DOWN\nEND n\n", "n").expect("parses");
        let (s, limit) = (
            Duration::from_secs,
            Limit {
                answer: Duration::from_secs(8),
                retry: Reconnect::DEFAULT.max,
                parked: Reconnect::DEFAULT.parked,
            },
        );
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
        let never = || None;
        assert!(
            sleep_unless_suspended(t, since_boot(), end, s(1.0), &never) == Woke::Time
                && Instant::now() >= end
        );
        // Suspended for a minute before it got here: no sleep at all.
        assert_eq!(
            sleep_unless_suspended(
                Instant::now(),
                since_boot() - s(60.0),
                end + s(60.0),
                s(1.0),
                &never
            ),
            Woke::Suspended
        );
        // "Connect now" ends a long wait within a quarter of a second
        let poke = std::sync::atomic::AtomicBool::new(false);
        let at = Instant::now();
        let woke = std::thread::scope(|sc| {
            sc.spawn(|| {
                std::thread::sleep(Duration::from_millis(100)); // sleep: the poke comes while the other waits
                poke.store(true, std::sync::atomic::Ordering::SeqCst);
            });
            let poked = || {
                poke.swap(false, std::sync::atomic::Ordering::SeqCst)
                    .then_some(Woke::Poked)
            };
            sleep_unless_suspended(
                at,
                since_boot(),
                at + s(30.0),
                Duration::from_millis(250),
                &poked,
            )
        });
        assert_eq!(woke, Woke::Poked);
        // a change of the ssh files is its own wake, which says nothing
        let files = || Some(Woke::Files);
        assert_eq!(
            sleep_unless_suspended(Instant::now(), since_boot(), end + s(30.0), s(1.0), &files),
            Woke::Files
        );
        assert!(
            at.elapsed() < Duration::from_millis(600),
            "{:?}",
            at.elapsed()
        );
    }

    /// The order toast's words; a pane is named only where one pane has the conversation (a session group's two rows are one).
    #[test]
    fn an_order_toast_names_the_one_pane_of_its_conversation() {
        let pane = |id: u32, claude: &str| daneel_proto::Pane {
            session: "s".to_owned(),
            window_index: id,
            window_id: id,
            pane_id: id,
            window_name: "w".to_owned(),
            command: "claude".to_owned(),
            state: "idle".to_owned(),
            claude_session: claude.to_owned(),
            opencode_session: String::new(),
            window_active: false,
            pane_active: false,
            attached: 0,
            activity: 0,
            path: String::new(),
            title: String::new(),
            dead: false,
            agent_start: None,
            front_alone: None,
            question: None,
            roles: None,
            group: None,
        };
        let panes = [pane(1, "c1"), pane(1, "c1"), pane(2, "c2"), pane(3, "c2")];
        let of = |c| pane_of_conversation(&panes, c);
        assert_eq!(of("c1"), Some("1 w".to_owned()));
        assert_eq!((of("c2"), of("c3")), (None, None));
        let mut o = crate::inbox::Marked {
            id: "i".to_owned(),
            high: true,
            act: "leave",
            project: None,
            conversation: None,
            expires_at: 1,
        };
        assert_eq!(
            order_toast(&o, Some("1 w")).text,
            "an order waits: leave 1 w"
        );
        assert_eq!(
            order_toast(&o, None).text,
            "an order waits: leave a session"
        );
        o.act = "start";
        o.project = Some("p1".to_owned());
        assert_eq!(
            order_toast(&o, None).text,
            "an order waits: start new in p1"
        );
    }

    /// However the orders thread returns, the bar counts nothing after it.
    #[test]
    fn the_orders_thread_leaves_no_count_behind() {
        let config = daneel_core::config::from_value(
            daneel_json::parse(
                r#"{"hosts":{"host-a":{}},"inbox":{"url":"https://inbox.example.org/","token_file":"/srv/token"},"self":{"name":"host-a"}}"#,
            )
            .expect("JSON"),
        )
        .expect("config");
        // no name of its own: the thread returns before it opens anything
        let config = Config {
            self_name: None,
            ..config
        };
        let shared = Mutex::new(crate::inbox::Shared::default());
        lock(&shared).orders.push(crate::inbox::Marked {
            id: "i".to_owned(),
            high: false,
            act: "leave",
            project: None,
            conversation: None,
            expires_at: u64::MAX,
        });
        let changed = Changed::default();
        let log: Log = Mutex::new(Logger::new(std::io::stderr(), config.log_level, "client"));
        keep_orders(
            &config,
            config.inbox.as_ref().expect("an inbox"),
            &shared,
            &changed,
            &log,
        );
        assert!(lock(&shared).orders.is_empty());
        assert!(*lock(&changed.0), "the bar is woken");
    }

    /// A client named by the list at hand that has left since is not one the toast can reach.
    #[test]
    fn a_client_that_left_does_not_hear() {
        let one = || bar::Client {
            pid: 1,
            name: "client-a".to_owned(),
            held: false,
            shows: true,
        };
        let queue = Mutex::new((crate::toast::Toasts::with([0; 4]), vec![one()]));
        assert!(!heard(&queue, || Some(Vec::new())));
        assert!(lock(&queue).1.is_empty(), "the fresh list is kept");
        assert!(!heard(&queue, || panic!("nobody named: not asked")));
        lock(&queue).1 = vec![one()];
        assert!(heard(&queue, || Some(vec![one()])));
        assert!(!heard(&queue, || None));
    }
}
