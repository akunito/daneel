//! The ask inbox: every pane of every polled machine that asks (an agent at a permission prompt or a question), from when it was first seen
//! asking until a poll shows it no longer does: answered, ended, gone, or its terminal server is another one. Kept by the client service across its
//! restarts (`asks` in the state folder), read by `daneel asks` and `daneel wait` over the service's socket.
//!
//! It only reads the polls' answers. Nothing here answers or types into any pane, nor starts a program: an ask is answered by the person,
//! or later by a rule the person wrote (tests/guards.rs `the_ask_inbox_only_watches` holds this file to it).

use daneel_core::state::{AgentState, Block, believe};
use daneel_json::Value;
use daneel_proto::Reply;
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// An open ask of this machine whose pane printed nothing this long is doubted: after Esc on a permission or plan prompt no hook fires, so the
/// state stays `ask` (seen with a real Claude Code, 2026-12-26). Measured: a Claude at a permission prompt redraws every second (Claude
/// Code 2.1.337, inline and fullscreen: service.rs `Snooze`), the shape the lab's printing fakes have. NOT measured: question and plan
/// prompts, OpenCode, and that a real Claude goes quiet within 10 s after Esc. So the doubt only makes `wait` pass the ask over and says so;
/// it never closes it: an ask closes only when its state leaves `ask`.
pub(crate) const DOUBT_AFTER: Duration = Duration::from_secs(10);

/// The file's name in the state folder.
pub(crate) const FILE: &str = "asks";
const HEADER: &str = "daneel-asks 1";
/// More than any file this writes: MAX_PANES lines of at most ~700 bytes for a few hosts; one larger is not read (none come back).
const MOST: u64 = 4 << 20;
/// The wire's numbers are i64: an id and `next` past it are not this service's (and the next id after the last must fit too).
const ID_MOST: u64 = i64::MAX as u64;
/// A conversation id is a short token; a longer value is not kept.
const CONVERSATION_MOST: usize = 128;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ask {
    /// This service's number for it: one more than any before, and across restarts while the file is written (the file keeps the next one;
    /// after a failed write a restart may give a number again). `wait --new` counts from it and copes with a count that went back.
    pub(crate) id: u64,
    /// The host's name in the configuration.
    pub(crate) host: String,
    /// The terminal server's pid and start time: a server started again has other panes under the same numbers.
    pub(crate) server: (u32, u64),
    pub(crate) pane: u32,
    /// `claude`, `opencode`, or empty: the conversation option its hook set (OpenCode's wins, as everywhere in Daneel).
    pub(crate) agent: &'static str,
    pub(crate) conversation: String,
    /// `permission`, `question` or `other`.
    pub(crate) kind: &'static str,
    /// Unix seconds, by this machine's clock: when this service first saw it asking.
    pub(crate) since: i64,
    /// A poll found the pane shown while it asked: its session has a client, its window is the session's current one and it is the active
    /// pane. A toast alone is not seen. On another machine a client there counts too (the poll does not say whose client it is).
    pub(crate) seen: bool,
    /// This machine's asks only: the pane's output count as last read, when (boot clock) it last moved, and when a read last showed the
    /// pane. The quiet time is from the move to that read, never to now: a read that failed, or did not list the pane, is no time quiet.
    /// Not kept in the file: a restart reads it again.
    pub(crate) out: Option<(u64, Duration, Duration)>,
}

/// What a poll changed, for the log: no name of anything in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Opened {
        pane: u32,
        kind: &'static str,
    },
    /// `why`: `left` (the pane is there and no longer asks), `gone` (no such pane), `server` (another terminal server, or none).
    Closed {
        pane: u32,
        why: &'static str,
        open_s: i64,
    },
}

#[derive(Debug, Default)]
pub(crate) struct Inbox {
    open: Vec<Ask>,
    next: u64,
    file: Option<PathBuf>,
    /// When each host last answered (a poll, or one that found no terminal server), by `since_boot()`, in this service's run: none yet for a
    /// host whose asks came from the file. Not an Instant: that one stops while the machine sleeps, and after a resume an ask answered
    /// meanwhile on another host would show fresh until its first poll (audit).
    answered: Vec<(String, Duration)>,
    /// One more at each change that is to be written: a write of an older one, which lost the race for the writer, is skipped.
    generation: u64,
}

fn kind_of(b: Block) -> &'static str {
    match b {
        Block::Permission => "permission",
        Block::Question => "question",
        Block::Unspecified | Block::Auth => "other",
    }
}

fn kind_word(w: &str) -> Option<&'static str> {
    ["permission", "question", "other"]
        .into_iter()
        .find(|k| *k == w)
}

fn agent_word(w: &str) -> Option<&'static str> {
    ["claude", "opencode", ""].into_iter().find(|k| *k == w)
}

/// A conversation id as it may be kept and written: no blank, control or tab in it (the file is tab-separated), short.
fn clean_conversation(s: &str) -> &str {
    if s.len() <= CONVERSATION_MOST && s.chars().all(|c| c.is_ascii_graphic()) {
        s
    } else {
        ""
    }
}

impl Inbox {
    /// The open asks of the file, those of `hosts` only; an unreadable or foreign file is none.
    pub(crate) fn load(file: Option<PathBuf>, hosts: &[&str]) -> Self {
        let mut inbox = Inbox {
            open: Vec::new(),
            next: 1,
            file,
            generation: 0,
            answered: Vec::new(),
        };
        if let Some(text) = inbox.file.as_deref().and_then(read_small) {
            inbox.parse(&text, hosts);
        }
        inbox
    }

    fn parse(&mut self, text: &str, hosts: &[&str]) {
        let mut lines = text.lines();
        let Some(next) = lines
            .next()
            .and_then(|h| h.strip_prefix(HEADER))
            .and_then(|n| n.strip_prefix(' '))
            .and_then(|n| n.parse::<u64>().ok())
            .filter(|n| *n <= ID_MOST)
        else {
            return;
        };
        self.next = next.max(1);
        // MAX_PANES a host at most: what is past it is not this service's file, and the duplicate scan below stays bounded
        for l in lines.take(daneel_proto::MAX_PANES.saturating_mul(hosts.len())) {
            let f: Vec<&str> = l.split('\t').collect();
            let [
                id,
                host,
                server,
                pane,
                kind,
                since,
                seen,
                agent,
                conversation,
            ] = f[..]
            else {
                continue;
            };
            let server = server
                .split_once('-')
                .and_then(|(p, s)| Some((p.parse::<u32>().ok()?, s.parse::<u64>().ok()?)));
            let (Some(id), Some(host), Some(server), Ok(pane), Some(kind), Ok(since), Some(agent)) = (
                id.parse::<u64>().ok().filter(|i| *i < ID_MOST),
                hosts.iter().find(|h| **h == host),
                server,
                pane.parse::<u32>(),
                kind_word(kind),
                since.parse::<i64>(),
                agent_word(agent),
            ) else {
                continue;
            };
            if self
                .open
                .iter()
                .any(|a| a.id == id || (a.host == *host && a.server == server && a.pane == pane))
            {
                continue;
            }
            self.next = self.next.max(id.saturating_add(1));
            self.open.push(Ask {
                id,
                host: (*host).to_owned(),
                server,
                pane,
                agent,
                conversation: clean_conversation(conversation).to_owned(),
                kind,
                since,
                seen: seen == "1",
                out: None,
            });
        }
        self.open.sort_by_key(|a| (a.since, a.id));
    }

    fn text(&self) -> String {
        let mut s = format!("{HEADER} {}\n", self.next);
        for a in &self.open {
            s.push_str(&format!(
                "{}\t{}\t{}-{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                a.id,
                a.host,
                a.server.0,
                a.server.1,
                a.pane,
                a.kind,
                a.since,
                u8::from(a.seen),
                a.agent,
                a.conversation
            ));
        }
        s
    }

    /// What to write after a change, taken under the inbox's lock: its generation, the text and the file (none without a state folder). The
    /// write itself is `Written::write`, outside that lock: its fsync would hold up the socket's `asks`, which takes the same lock.
    pub(crate) fn take_write(&mut self) -> Option<(u64, String, PathBuf)> {
        self.generation += 1;
        Some((self.generation, self.text(), self.file.clone()?))
    }

    #[cfg(test)]
    pub(crate) fn save(&mut self) -> std::io::Result<()> {
        match self.take_write() {
            Some((_, text, file)) => write_whole(&file, &text),
            None => Ok(()),
        }
    }

    pub(crate) fn open(&self) -> &[Ask] {
        &self.open
    }

    /// Whether `host` has an open ask: the service reads its panes' output counts only then.
    pub(crate) fn asks_on(&self, host: &str) -> bool {
        self.open.iter().any(|a| a.host == host)
    }

    /// The output counts of `host`'s panes (this machine's), read at `boot`: an ask whose count moved, or was not read before, starts its
    /// quiet time again; one whose count stayed is quiet up to this read. A pane not in the list keeps what it had (no time is added).
    pub(crate) fn see_output(&mut self, host: &str, counts: &[(u32, u64)], boot: Duration) {
        for a in self.open.iter_mut().filter(|a| a.host == host) {
            let Some(&(_, n)) = counts.iter().find(|c| c.0 == a.pane) else {
                continue;
            };
            a.out = match a.out {
                Some((was, moved, _)) if was == n => Some((n, moved, boot)),
                _ => Some((n, boot, boot)),
            };
        }
    }

    /// A host's answer: what asks opens or stays, what no longer does closes. Whether anything kept changed (the file is then written again).
    /// `now`: unix seconds; `boot`: `since_boot()`, the clock that freshness is measured on.
    pub(crate) fn see_at(
        &mut self,
        host: &str,
        r: &Reply,
        now: i64,
        boot: Duration,
    ) -> (Vec<Event>, bool) {
        let server = r.server.as_ref().map(|s| (s.pid, s.start_time));
        self.see_panes(host, server, &r.panes, r.rejected > 0, now, boot)
    }

    /// `see_at` with the boot clock at `now` seconds.
    #[cfg(test)]
    pub(crate) fn see(&mut self, host: &str, r: &Reply, now: i64) -> (Vec<Event>, bool) {
        self.see_at(host, r, now, Duration::from_secs(now.max(0) as u64))
    }

    /// No terminal server runs on the host: every ask of its last one has ended.
    pub(crate) fn server_down(
        &mut self,
        host: &str,
        now: i64,
        boot: Duration,
    ) -> (Vec<Event>, bool) {
        self.see_panes(host, None, &[], false, now, boot)
    }

    fn see_panes(
        &mut self,
        host: &str,
        server: Option<(u32, u64)>,
        panes: &[daneel_proto::Pane],
        // lines were left out of the answer (a bad line, past MAX_PANES): a pane it lacks may be there still (ended.rs does the same)
        partial: bool,
        now: i64,
        boot: Duration,
    ) -> (Vec<Event>, bool) {
        match self.answered.iter_mut().find(|(h, _)| h == host) {
            Some((_, at)) => *at = boot,
            None => self.answered.push((host.to_owned(), boot)),
        }
        let mut events = Vec::new();
        let mut changed = false;
        // (pane, kind, agent, conversation, shown): a window linked into two sessions lists its panes twice
        let mut asking: Vec<(u32, &'static str, &'static str, &str, bool)> = Vec::new();
        if server.is_some() {
            for p in panes {
                let Some(AgentState::Blocked(b)) = believe(p).state else {
                    continue;
                };
                let shown = p.attached > 0 && p.window_active && p.pane_active;
                if let Some(a) = asking.iter_mut().find(|a| a.0 == p.pane_id) {
                    a.4 |= shown;
                    continue;
                }
                let (agent, conversation) = if !p.opencode_session.is_empty() {
                    ("opencode", p.opencode_session.as_str())
                } else if !p.claude_session.is_empty() {
                    ("claude", p.claude_session.as_str())
                } else {
                    ("", "")
                };
                asking.push((
                    p.pane_id,
                    kind_of(b),
                    agent,
                    clean_conversation(conversation),
                    shown,
                ));
            }
        }
        self.open.retain_mut(|a| {
            if a.host != host {
                return true;
            }
            let why = if Some(a.server) != server {
                "server"
            } else if let Some(&(_, kind, agent, conversation, shown)) =
                asking.iter().find(|x| x.0 == a.pane)
            {
                // a later hook may name the same wait better (`ask`, then `blocked:permission`): the same entry
                if a.kind != kind || a.agent != agent || a.conversation != conversation {
                    a.kind = kind;
                    a.agent = agent;
                    a.conversation = conversation.to_owned();
                    changed = true;
                }
                if shown && !a.seen {
                    a.seen = true;
                    changed = true;
                }
                return true;
            } else if panes.iter().any(|p| p.pane_id == a.pane) {
                "left"
            } else if partial {
                return true;
            } else {
                "gone"
            };
            events.push(Event::Closed {
                pane: a.pane,
                why,
                open_s: now.saturating_sub(a.since).max(0),
            });
            changed = true;
            false
        });
        if let Some(server) = server {
            for (pane, kind, agent, conversation, shown) in asking {
                if self
                    .open
                    .iter()
                    .any(|a| a.host == host && a.server == server && a.pane == pane)
                {
                    continue;
                }
                self.open.push(Ask {
                    id: self.next,
                    host: host.to_owned(),
                    server,
                    pane,
                    agent,
                    conversation: conversation.to_owned(),
                    kind,
                    since: now,
                    seen: shown,
                    out: None,
                });
                self.next += 1;
                events.push(Event::Opened { pane, kind });
                changed = true;
            }
        }
        (events, changed)
    }

    /// The socket's answer: `{"asks":[…],"next":N}`, oldest first. An ask is stale when its host has not answered since this service started,
    /// or not within `stale_after` by the boot clock (`boot`: `since_boot()` now, which counts a suspend).
    pub(crate) fn wire(&self, stale_after: Duration, boot: Duration) -> String {
        let asks: Vec<Value> = self
            .open
            .iter()
            .map(|a| {
                let since = self
                    .answered
                    .iter()
                    .find(|(h, _)| *h == a.host)
                    .map(|(_, at)| boot.saturating_sub(*at));
                let doubted = a
                    .out
                    .is_some_and(|(_, moved, read)| read.saturating_sub(moved) >= DOUBT_AFTER);
                ask_value(a, since, since.is_none_or(|e| e > stale_after), doubted)
            })
            .collect();
        let mut s = Value::object([
            ("asks", Value::from(asks)),
            ("next", Value::Int(self.next as i64)),
        ])
        .to_string();
        s.push('\n');
        s
    }
}

fn ask_value(a: &Ask, answered: Option<Duration>, stale: bool, doubted: bool) -> Value {
    Value::object([
        ("id", Value::Int(a.id as i64)),
        ("host", Value::from(a.host.as_str())),
        (
            "server",
            Value::Str(format!("{}-{}", a.server.0, a.server.1)),
        ),
        ("pane", Value::Int(i64::from(a.pane))),
        (
            "agent",
            if a.agent.is_empty() {
                Value::Null
            } else {
                Value::from(a.agent)
            },
        ),
        (
            "conversation",
            if a.conversation.is_empty() {
                Value::Null
            } else {
                Value::from(a.conversation.as_str())
            },
        ),
        ("kind", Value::from(a.kind)),
        ("since", Value::Int(a.since)),
        ("seen", Value::Bool(a.seen)),
        (
            "answered_s",
            answered.map_or(Value::Null, |d| Value::Int(d.as_secs() as i64)),
        ),
        ("stale", Value::Bool(stale)),
        ("doubted", Value::Bool(doubted)),
    ])
}

/// An ask as `daneel asks` and `daneel wait` have it from the service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub id: u64,
    pub host: String,
    pub server: String,
    pub pane: u32,
    pub agent: Option<String>,
    pub conversation: Option<String>,
    pub kind: String,
    pub since: i64,
    pub seen: bool,
    /// Seconds since its host last answered the service; none since the service started.
    pub answered_s: Option<i64>,
    /// Its host has not answered for a while (the service's limit): what it shows may be over.
    pub stale: bool,
    /// This machine's ask whose pane has printed nothing for DOUBT_AFTER: its prompt may be gone with no hook to say so (Esc).
    pub doubted: bool,
}

impl Listed {
    /// `--json`'s object, its keys fixed: `age_s` from `now`.
    pub fn json(&self, now: i64) -> Value {
        let opt = |s: &Option<String>| s.as_deref().map_or(Value::Null, Value::from);
        Value::object([
            ("id", Value::Int(self.id as i64)),
            ("host", Value::from(self.host.as_str())),
            ("server", Value::from(self.server.as_str())),
            ("pane", Value::Int(i64::from(self.pane))),
            ("agent", opt(&self.agent)),
            ("conversation", opt(&self.conversation)),
            ("kind", Value::from(self.kind.as_str())),
            ("since", Value::Int(self.since)),
            ("age_s", Value::Int(now.saturating_sub(self.since).max(0))),
            ("seen", Value::Bool(self.seen)),
            (
                "answered_s",
                self.answered_s.map_or(Value::Null, Value::Int),
            ),
            ("stale", Value::Bool(self.stale)),
            ("doubted", Value::Bool(self.doubted)),
        ])
    }

    /// One line: host, server, pane (what `daneel open` and `daneel snooze` take), kind, age, seen or unseen, fresh or stale, doubted or -.
    pub fn line(&self, now: i64) -> String {
        format!(
            "{} {} {} {} {} {} {} {}\n",
            self.host,
            self.server,
            self.pane,
            self.kind,
            age(now.saturating_sub(self.since).max(0)),
            if self.seen { "seen" } else { "unseen" },
            if self.stale { "stale" } else { "fresh" },
            if self.doubted { "doubted" } else { "-" }
        )
    }
}

fn age(s: i64) -> String {
    match s {
        ..60 => format!("{s}s"),
        60..3600 => format!("{}m", s / 60),
        3600..86400 => format!("{}h", s / 3600),
        _ => format!("{}d", s / 86400),
    }
}

/// The service's answer: the open asks, oldest first, and the id the next one gets. `None`: not such an answer.
pub(crate) fn from_wire(v: &Value) -> Option<(Vec<Listed>, u64)> {
    let next = u64::try_from(v.get("next")?.as_i64()?).ok()?;
    let mut out = Vec::new();
    for a in v.get("asks")?.as_array()? {
        let text = |k| a.get(k).and_then(Value::as_str).map(str::to_owned);
        out.push(Listed {
            id: u64::try_from(a.get("id")?.as_i64()?).ok()?,
            host: text("host")?,
            server: text("server")?,
            pane: u32::try_from(a.get("pane")?.as_i64()?).ok()?,
            agent: text("agent"),
            conversation: text("conversation"),
            kind: text("kind")?,
            since: a.get("since")?.as_i64()?,
            seen: a.get("seen")?.as_bool()?,
            answered_s: a.get("answered_s").and_then(Value::as_i64),
            stale: a.get("stale").and_then(Value::as_bool).unwrap_or(false),
            doubted: a.get("doubted").and_then(Value::as_bool).unwrap_or(false),
        });
    }
    Some((out, next))
}

/// How often `daneel wait` asks the service again; see `wait`.
pub const WAIT_STEP: Duration = Duration::from_millis(500);
/// How long `daneel wait` goes on through a service that stopped answering after it had (a restart takes about a second).
const WAIT_GAP: Duration = Duration::from_secs(10);

/// `daneel wait asks`: the oldest open ask (with `new`, of those that opened after the call began), once there is one. It re-asks the
/// service every WAIT_STEP: the service's socket answers one peer at a time, so a request held open until an ask came would hold up every
/// other one (`ls`, the bar's `status`). Measured 2026-12-26 on a 16-thread laptop at load 9 to 15, a lab service with two hosts: its CPU over
/// 20 s was 8 ticks of 10 ms idle and 10 with a `wait` re-asking (40 re-asks: at most 0.5 ms each, the tick's resolution); the waiting
/// process used under one tick in 20 s; a whole `daneel asks` process, start to end, 8 ms. `--timeout 1`, `3`, `5` ended after 1.008 s,
/// 3.007 s, 5.010 s. `asks_now` is the service's answer.
pub fn wait(
    asks_now: impl Fn() -> Result<(Vec<Listed>, u64), daneel_core::Error>,
    new: bool,
    timeout: Option<Duration>,
) -> Result<Listed, daneel_core::Error> {
    use daneel_core::{Code, Error};
    let start = Instant::now();
    let (first, next) = asks_now()?;
    let mut from = if new { next } else { 0 };
    let mut list = first;
    let mut failing: Option<Instant> = None;
    loop {
        // a stale or doubted ask may be over already: what comes is one its host still shows, and that still draws
        if let Some(a) = list.iter().find(|a| a.id >= from && !a.stale && !a.doubted) {
            return Ok(a.clone());
        }
        let left = timeout.map(|t| t.saturating_sub(start.elapsed()));
        if left == Some(Duration::ZERO) {
            return Err(Error::new(
                Code::Timeout,
                format!(
                    "no ask came within {} s",
                    timeout.map_or(0, |t| t.as_secs())
                ),
            ));
        }
        std::thread::sleep(left.map_or(WAIT_STEP, |l| l.min(WAIT_STEP)));
        match asks_now() {
            Ok((l, next)) => {
                failing = None;
                // a service that lost its file starts its numbers again: what it opens from now on is new
                if next < from {
                    from = next;
                }
                list = l;
            }
            Err(e) => {
                let since = *failing.get_or_insert_with(Instant::now);
                if since.elapsed() >= WAIT_GAP {
                    return Err(e);
                }
                list.clear();
            }
        }
    }
}

/// The generation last written: writers take turns here, and one older than what is on disk is not written.
#[derive(Debug, Default)]
pub(crate) struct Written(u64);

impl Written {
    pub(crate) fn write(
        &mut self,
        (generation, text, file): (u64, String, PathBuf),
    ) -> std::io::Result<()> {
        if generation <= self.0 {
            return Ok(());
        }
        write_whole(&file, &text)?;
        self.0 = generation;
        Ok(())
    }
}

/// A plain file's text, at most MOST bytes.
fn read_small(file: &Path) -> Option<String> {
    let m = std::fs::metadata(file).ok()?;
    if !m.is_file() || m.len() > MOST {
        return None;
    }
    std::fs::read_to_string(file).ok()
}

/// Whole or not at all: beside it by a temporary name of this process, synced, renamed over it; 0600. The folder is made 0700 when this makes
/// it; one that is there keeps its mode.
fn write_whole(file: &Path, text: &str) -> std::io::Result<()> {
    let dir = file.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let temp = dir.join(format!(".{FILE}.{}", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut f| {
            f.write_all(text.as_bytes())?;
            f.sync_all()
        })
        .and_then(|()| std::fs::rename(&temp, file));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_proto::{Pane, Server};

    fn pane(id: u32, state: &str) -> Pane {
        Pane {
            session: "s".into(),
            window_index: id,
            window_id: id,
            pane_id: id,
            window_name: "NAME-CANARY".into(),
            command: "claude".into(),
            state: state.into(),
            claude_session: format!("c{id}"),
            opencode_session: String::new(),
            window_active: false,
            pane_active: true,
            attached: 0,
            activity: 0,
            path: "/".into(),
            title: String::new(),
            dead: false,
            agent_start: None,
            front_alone: None,
            group: None,
        }
    }

    fn reply(pid: u32, panes: Vec<Pane>) -> Reply {
        Reply {
            agent: daneel_proto::Agent {
                version: String::new(),
                capabilities: Vec::new(),
            },
            server: Some(Server {
                pid,
                start_time: 9,
                version: "3.8a".into(),
            }),
            panes,
            rejected: 0,
            usage: Vec::new(),
        }
    }

    fn panes(i: &Inbox) -> Vec<(&str, u32, &str)> {
        i.open()
            .iter()
            .map(|a| (a.host.as_str(), a.pane, a.kind))
            .collect()
    }

    #[test]
    fn an_ask_opens_and_closes_by_what_the_pane_does() {
        let mut i = Inbox::load(None, &[]);
        let (ev, ch) = i.see(
            "host-a",
            &reply(7, vec![pane(1, "ask"), pane(2, "busy")]),
            100,
        );
        assert!(ch);
        assert_eq!(
            ev,
            [Event::Opened {
                pane: 1,
                kind: "other"
            }]
        );
        assert_eq!(panes(&i), [("host-a", 1, "other")]);
        // named better by a later hook: the same entry, its kind now
        let (ev, ch) = i.see(
            "host-a",
            &reply(7, vec![pane(1, "blocked:permission")]),
            105,
        );
        assert!(ev.is_empty() && ch);
        assert_eq!(i.open()[0].since, 100);
        assert_eq!(i.open()[0].kind, "permission");
        // nothing changed: nothing to write
        let (ev, ch) = i.see(
            "host-a",
            &reply(7, vec![pane(1, "blocked:permission")]),
            106,
        );
        assert!(ev.is_empty() && !ch);
        // answered
        let (ev, _) = i.see("host-a", &reply(7, vec![pane(1, "working")]), 110);
        assert_eq!(
            ev,
            [Event::Closed {
                pane: 1,
                why: "left",
                open_s: 10
            }]
        );
        assert!(i.open().is_empty());
        // asking again is a new ask, with a new id
        i.see("host-a", &reply(7, vec![pane(1, "ask")]), 120);
        assert_eq!(i.open()[0].id, 2);
    }

    #[test]
    fn a_gone_pane_another_server_and_no_server_close_it() {
        let mut i = Inbox::load(None, &[]);
        i.see("host-a", &reply(7, vec![pane(1, "ask"), pane(2, "ask")]), 1);
        let (ev, _) = i.see("host-a", &reply(7, vec![pane(2, "ask")]), 2);
        assert_eq!(
            ev,
            [Event::Closed {
                pane: 1,
                why: "gone",
                open_s: 1
            }]
        );
        // a server started again: pane 2 there is another pane, a new ask
        let (ev, _) = i.see("host-a", &reply(8, vec![pane(2, "ask")]), 3);
        assert_eq!(
            ev,
            [
                Event::Closed {
                    pane: 2,
                    why: "server",
                    open_s: 2
                },
                Event::Opened {
                    pane: 2,
                    kind: "other"
                }
            ]
        );
        let (ev, _) = i.server_down("host-a", 4, Duration::from_secs(4));
        assert!(matches!(ev[..], [Event::Closed { why: "server", .. }]));
        assert!(i.open().is_empty());
    }

    /// An answer with lines left out (a bad line, past MAX_PANES) proves nothing of the panes it lacks: their asks stay, with their number.
    #[test]
    fn a_partial_answer_closes_only_what_it_shows() {
        let mut i = Inbox::load(None, &[]);
        i.see("host-a", &reply(7, vec![pane(1, "ask"), pane(2, "ask")]), 1);
        let mut partial = reply(7, vec![pane(2, "busy")]);
        partial.rejected = 1;
        let (ev, _) = i.see("host-a", &partial, 2);
        assert_eq!(
            ev,
            [Event::Closed {
                pane: 2,
                why: "left",
                open_s: 1
            }]
        );
        assert_eq!(panes(&i), [("host-a", 1, "other")]);
        assert_eq!(i.open()[0].id, 1);
        // another server, partial or not, closes it
        let mut other = reply(8, vec![]);
        other.rejected = 1;
        let (ev, _) = i.see("host-a", &other, 3);
        assert!(matches!(ev[..], [Event::Closed { why: "server", .. }]));
    }

    #[test]
    fn two_hosts_asks_are_apart() {
        let mut i = Inbox::load(None, &[]);
        i.see("host-a", &reply(7, vec![pane(1, "ask")]), 1);
        i.see("host-b", &reply(7, vec![pane(1, "blocked:question")]), 2);
        assert_eq!(
            panes(&i),
            [("host-a", 1, "other"), ("host-b", 1, "question")]
        );
        // host-b's answer closes none of host-a's
        i.see("host-b", &reply(7, vec![pane(1, "busy")]), 3);
        assert_eq!(panes(&i), [("host-a", 1, "other")]);
    }

    /// An ended agent (a shell in front) no longer asks; a pane shown on an attached client is seen, and stays seen.
    #[test]
    fn an_ended_agent_closes_and_a_shown_pane_is_seen() {
        let mut i = Inbox::load(None, &[]);
        let mut p = pane(1, "ask");
        i.see("host-a", &reply(7, vec![p.clone()]), 1);
        assert!(!i.open()[0].seen);
        p.attached = 1;
        let (_, ch) = i.see("host-a", &reply(7, vec![p.clone()]), 2);
        assert!(!ch && !i.open()[0].seen, "not the session's current window");
        p.window_active = true;
        let (_, ch) = i.see("host-a", &reply(7, vec![p.clone()]), 3);
        assert!(ch && i.open()[0].seen);
        p.attached = 0;
        i.see("host-a", &reply(7, vec![p.clone()]), 4);
        assert!(i.open()[0].seen);
        p.command = "bash".into();
        p.agent_start = Some(false);
        let (ev, _) = i.see("host-a", &reply(7, vec![p]), 5);
        assert!(matches!(ev[..], [Event::Closed { why: "left", .. }]));
    }

    #[test]
    fn the_file_brings_them_back_and_refuses_what_is_not_its_own() {
        let dir = std::env::temp_dir().join(format!("daneel-asks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("daneel").join(FILE);
        let mut i = Inbox::load(Some(file.clone()), &["host-a", "host-b"]);
        let mut p = pane(3, "blocked:permission");
        p.claude_session = "a\tb".into();
        i.see("host-a", &reply(7, vec![p, pane(4, "ask")]), 50);
        i.see("host-b", &reply(5, vec![pane(1, "ask")]), 60);
        i.see("host-b", &reply(5, vec![]), 61);
        i.save().expect("save");
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).expect("file").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let text = std::fs::read_to_string(&file).expect("read");
        assert!(!text.contains("NAME-CANARY"), "{text}");
        let back = Inbox::load(Some(file.clone()), &["host-a", "host-b"]);
        assert_eq!(back.open(), i.open());
        assert_eq!(back.next, 4);
        // a conversation with a tab was not kept: the file's lines stay whole
        assert_eq!(back.open()[0].conversation, "");
        assert_eq!(back.open()[1].conversation, "c4");
        // a host no longer configured: its asks do not come back
        let only_b = Inbox::load(Some(file.clone()), &["host-b"]);
        assert!(only_b.open().is_empty() && only_b.next == 4);
        // what is not this file is nothing
        for bad in ["", "other 1\n", "daneel-asks 1 x\n"] {
            std::fs::write(&file, bad).expect("write");
            let i = Inbox::load(Some(file.clone()), &["host-a"]);
            assert!(i.open().is_empty() && i.next == 1, "{bad:?}");
        }
        std::fs::write(
            &file,
            "daneel-asks 1 9\n2\thost-a\t7-9\t3\tpermission\t50\t0\tclaude\tc\n3\thost-a\t7-9\t3\tother\t50\t0\tclaude\tc\nx\thost-a\n4\thost-a\t7-9\t5\tnope\t50\t0\t\t\n",
        )
        .expect("write");
        let i = Inbox::load(Some(file.clone()), &["host-a"]);
        assert_eq!(panes(&i), [("host-a", 3, "permission")]);
        assert_eq!(i.next, 9);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two writers out of order: the older generation is not written over the newer one.
    #[test]
    fn an_older_write_is_skipped() {
        let dir = std::env::temp_dir().join(format!("daneel-asks-w-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join(FILE);
        let mut w = Written::default();
        w.write((2, "new\n".into(), file.clone())).expect("write");
        w.write((1, "old\n".into(), file.clone())).expect("skip");
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "new\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Numbers past i64::MAX (the wire's) are refused, a low header gives way to the highest id, and the lines read stop at MAX_PANES a host:
    /// the duplicate scan stays bounded.
    #[test]
    fn the_file_is_bounded_and_its_numbers_fit() {
        let dir = std::env::temp_dir().join(format!("daneel-asks-b-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let file = dir.join(FILE);
        let line = |id: u64, pane: u32| format!("{id}\thost-a\t7-9\t{pane}\tother\t50\t0\t\t\n");
        let big = i64::MAX as u64 + 1;
        std::fs::write(&file, format!("daneel-asks 1 {big}\n{}", line(3, 1))).expect("write");
        let i = Inbox::load(Some(file.clone()), &["host-a"]);
        assert!(i.open().is_empty() && i.next == 1, "{:?}", i.open());
        std::fs::write(
            &file,
            format!("daneel-asks 1 1\n{}{}", line(big, 1), line(7, 2)),
        )
        .expect("write");
        let i = Inbox::load(Some(file.clone()), &["host-a"]);
        assert_eq!(panes(&i), [("host-a", 2, "other")]);
        assert_eq!(i.next, 8);
        let mut text = "daneel-asks 1 1\n".to_owned();
        for n in 0..daneel_proto::MAX_PANES as u32 + 3 {
            text.push_str(&line(u64::from(n) + 1, n));
        }
        std::fs::write(&file, text).expect("write");
        let i = Inbox::load(Some(file.clone()), &["host-a"]);
        assert_eq!(i.open().len(), daneel_proto::MAX_PANES);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An ask of a host that has not answered since this service started, or not for longer than the limit, is stale; an answer makes it
    /// fresh.
    #[test]
    fn a_host_that_has_not_answered_is_stale() {
        let dir = std::env::temp_dir().join(format!("daneel-asks-s-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join(FILE);
        let mut i = Inbox::load(Some(file.clone()), &["host-a"]);
        i.see("host-a", &reply(7, vec![pane(1, "ask")]), 50);
        i.save().expect("save");
        let back = Inbox::load(Some(file.clone()), &["host-a"]);
        let stale = |i: &Inbox, limit: Duration, boot: u64| {
            let v = daneel_json::parse(i.wire(limit, Duration::from_secs(boot)).trim_end())
                .expect("JSON");
            let (l, _) = from_wire(&v).expect("asks");
            (l[0].stale, l[0].answered_s)
        };
        let day = Duration::from_secs(86400);
        // answered at boot second 50
        assert_eq!(stale(&back, day, 50), (true, None));
        assert_eq!(stale(&i, day, 50), (false, Some(0)));
        assert_eq!(stale(&i, day, 60), (false, Some(10)));
        assert_eq!(stale(&i, Duration::from_secs(5), 60), (true, Some(10)));
        // a suspend of two days and no poll since: the boot clock counts the sleep (an Instant would not), so the ask is stale
        assert_eq!(stale(&i, day, 50 + 2 * 86400), (true, Some(2 * 86400)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The doubt: an ask of this machine whose pane's output count has not moved for DOUBT_AFTER; moving again undoubts it; never without a
    /// count; another host's counts change nothing; the doubt alone never closes it.
    #[test]
    fn an_ask_whose_pane_is_quiet_is_doubted() {
        let mut i = Inbox::load(None, &[]);
        i.see("host-a", &reply(7, vec![pane(1, "ask")]), 100);
        i.see("host-b", &reply(7, vec![pane(1, "ask")]), 100);
        let doubted = |i: &Inbox, boot: u64| -> Vec<(String, bool)> {
            let v = daneel_json::parse(
                i.wire(Duration::from_secs(86400), Duration::from_secs(boot))
                    .trim_end(),
            )
            .expect("JSON");
            let (l, _) = from_wire(&v).expect("asks");
            l.into_iter().map(|a| (a.host, a.doubted)).collect()
        };
        let both = |a: bool, b: bool| vec![("host-a".to_owned(), a), ("host-b".to_owned(), b)];
        // no count read: never doubted, however long
        assert_eq!(doubted(&i, 10_000), both(false, false));
        assert!(i.asks_on("host-a") && !i.asks_on("host-c"));
        // each poll reads the counts; the quiet time runs from the last move to the last read
        let read = |i: &mut Inbox, n: u64, at: u64| {
            i.see_output("host-a", &[(1, n), (9, 1)], Duration::from_secs(at))
        };
        read(&mut i, 5, 100);
        read(&mut i, 5, 109);
        assert_eq!(doubted(&i, 109), both(false, false));
        read(&mut i, 5, 110);
        assert_eq!(doubted(&i, 110), both(true, false));
        // the same count read again: the quiet time goes on
        read(&mut i, 5, 111);
        assert_eq!(doubted(&i, 111), both(true, false));
        // it printed: undoubted, and doubted again after another quiet DOUBT_AFTER
        read(&mut i, 6, 112);
        read(&mut i, 6, 121);
        assert_eq!(doubted(&i, 121), both(false, false));
        read(&mut i, 6, 122);
        assert_eq!(doubted(&i, 122), both(true, false));
        // another host's counts are not this pane's
        i.see_output("host-b", &[(1, 7)], Duration::from_secs(122));
        assert_eq!(doubted(&i, 122), both(true, false));
        // the doubt never closes it: the next poll that still shows it asking keeps it, with its count
        let (ev, _) = i.see_at(
            "host-a",
            &reply(7, vec![pane(1, "ask")]),
            130,
            Duration::from_secs(130),
        );
        assert!(ev.is_empty());
        assert_eq!(doubted(&i, 130), both(true, false));
        let (ev, _) = i.see_at(
            "host-a",
            &reply(7, vec![pane(1, "busy")]),
            131,
            Duration::from_secs(131),
        );
        assert!(matches!(ev[..], [Event::Closed { why: "left", .. }]));
    }

    /// Only a read that shows the pane counts its quiet time: reads that fail (no call), or a list without the pane, are no time quiet.
    #[test]
    fn a_failed_read_is_no_quiet_time() {
        let mut i = Inbox::load(None, &[]);
        i.see("host-a", &reply(7, vec![pane(1, "ask")]), 100);
        let doubted = |i: &Inbox, boot: u64| {
            let v = daneel_json::parse(
                i.wire(Duration::from_secs(86400), Duration::from_secs(boot))
                    .trim_end(),
            )
            .expect("JSON");
            from_wire(&v).expect("asks").0[0].doubted
        };
        i.see_output("host-a", &[(1, 5)], Duration::from_secs(100));
        // the server did not answer for a minute: nothing read, nothing quiet
        assert!(!doubted(&i, 160));
        // a read without the pane: still nothing
        i.see_output("host-a", &[(9, 1)], Duration::from_secs(161));
        assert!(!doubted(&i, 161));
        // a read that shows it with the same count: it printed nothing since the first read, quiet
        i.see_output("host-a", &[(1, 5)], Duration::from_secs(165));
        assert!(doubted(&i, 170));
    }

    #[test]
    fn the_wire_goes_and_comes_back() {
        let mut i = Inbox::load(None, &[]);
        i.see("host-a", &reply(7, vec![pane(1, "ask")]), 100);
        let v = daneel_json::parse(
            i.wire(Duration::from_secs(60), Duration::from_secs(100))
                .trim_end(),
        )
        .expect("JSON");
        let (l, next) = from_wire(&v).expect("asks");
        assert_eq!(next, 2);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].server, "7-9");
        assert_eq!(l[0].conversation.as_deref(), Some("c1"));
        assert_eq!(l[0].line(225), "host-a 7-9 1 other 2m unseen fresh -\n");
        let object = l[0].json(225);
        let keys: Vec<&str> = object
            .as_object()
            .expect("object")
            .iter()
            .map(|(k, _)| k.as_str())
            .collect();
        assert_eq!(
            keys,
            [
                "id",
                "host",
                "server",
                "pane",
                "agent",
                "conversation",
                "kind",
                "since",
                "age_s",
                "seen",
                "answered_s",
                "stale",
                "doubted"
            ]
        );
        assert!(from_wire(&daneel_json::parse("{}").expect("JSON")).is_none());
    }

    #[test]
    fn wait_returns_an_ask_new_or_not_and_times_out() {
        use std::cell::Cell;
        let one = Listed {
            id: 3,
            host: "host-a".into(),
            server: "1-2".into(),
            pane: 1,
            agent: None,
            conversation: None,
            kind: "other".into(),
            since: 1,
            seen: false,
            answered_s: Some(0),
            stale: false,
            doubted: false,
        };
        let calls = Cell::new(0);
        let answers = |n: usize| {
            calls.set(calls.get() + 1);
            if calls.get() > n {
                let mut two = one.clone();
                two.id = 4;
                Ok((vec![one.clone(), two], 5))
            } else {
                Ok((vec![one.clone()], 4))
            }
        };
        assert_eq!(wait(|| answers(9), false, None).expect("ask").id, 3);
        calls.set(0);
        assert_eq!(wait(|| answers(1), true, None).expect("ask").id, 4);
        let t = Instant::now();
        let e = wait(
            || Ok((vec![one.clone()], 4)),
            true,
            Some(Duration::from_secs(1)),
        )
        .expect_err("timeout");
        assert_eq!(e.code, daneel_core::Code::Timeout);
        assert!(
            t.elapsed() < Duration::from_millis(1600),
            "{:?}",
            t.elapsed()
        );
        // a stale ask is not what came
        let mut stale = one.clone();
        stale.stale = true;
        let e = wait(
            || Ok((vec![stale.clone()], 4)),
            false,
            Some(Duration::from_secs(1)),
        )
        .expect_err("stale");
        assert_eq!(e.code, daneel_core::Code::Timeout);
        // nor a doubted one
        let mut doubted = one.clone();
        doubted.doubted = true;
        let e = wait(
            || Ok((vec![doubted.clone()], 4)),
            false,
            Some(Duration::from_secs(1)),
        )
        .expect_err("doubted");
        assert_eq!(e.code, daneel_core::Code::Timeout);
        let e = wait(
            || Err(daneel_core::Error::new(daneel_core::Code::NoService, "x")),
            false,
            None,
        )
        .expect_err("no service");
        assert_eq!(e.code, daneel_core::Code::NoService);
    }
}
