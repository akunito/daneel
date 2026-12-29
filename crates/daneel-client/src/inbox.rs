//! The inbox's report (docs/inbox.md, section 1): this machine's service tells the owner's inbox server which agent sessions run here and
//! in what state, by curl, calling out with this machine's token. Nothing else of the inbox is built yet: no order is claimed or pasted.
//! With `inbox.url` unset none of this runs: the service starts no thread, mints no id, sets no option, runs no curl.

use daneel_core::config::{Config, Inbox};
use daneel_core::state::{AgentState, Block};
use daneel_json::Value;
use daneel_proto::Reply;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The report goes out on the minute boundary after a change, so its arrival says no more than `since` does.
const MINUTE: i64 = 60;
/// Without a change, once in this long.
const QUIET: i64 = 10 * MINUTE;
/// After a 401 or a 403: the token is the owner's to fix.
pub(crate) const REFUSED: i64 = 3600;
/// Any other failure: from this, doubling, up to `QUIET`.
const FIRST_RETRY: i64 = 5;
/// The server's answer to a report: a 204, or a small JSON object.
const MAX_ANSWER: usize = 64 * 1024;
/// A window's name as reported, in characters.
const WINDOW_CHARS: usize = 64;

/// The one spelling of an id (RFC 4648 base32, lower case, no padding, the last character's spare bits zero): 26 characters for 16 bytes.
pub(crate) fn spell(b: &[u8; 16]) -> String {
    const ABC: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut out = String::with_capacity(26);
    let (mut acc, mut bits) = (0u32, 0u32);
    for &x in b {
        acc = (acc << 8) | u32::from(x);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ABC[((acc >> bits) & 31) as usize] as char);
        }
    }
    // 128 bits: 25 characters and 3 bits over, placed high in the last one (its 2 low bits zero)
    if bits > 0 {
        out.push(ABC[((acc << (5 - bits)) & 31) as usize] as char);
    }
    out
}

pub(crate) use daneel_proto::order::is_spelled;

/// 16 bytes from the system's random source. /dev/urandom on Linux and macOS alike: no call of our own into libc for it.
fn random16() -> io::Result<[u8; 16]> {
    let mut b = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b)
}

/// One line of the rid file: a conversation, when this service first saw the pane it was given to, its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    pub conv: String,
    pub seen: i64,
    pub rid: String,
}

/// `$XDG_STATE_HOME/daneel/rids` (0600): what the service trusts. Written and synced the moment an id is made, so a crash loses none.
pub(crate) struct Rids {
    path: PathBuf,
    pub lines: Vec<Line>,
    /// The lines of each conversation, oldest first: looked up for every pane at every report.
    by_conv: std::collections::HashMap<String, Vec<usize>>,
    /// Why the last id could not be made or written, for the log.
    pub failed: Option<String>,
    /// The file ends with a whole line (or is empty): after a write torn half-way the next line starts on a line of its own, else it would
    /// join the fragment, be dropped at the next load, and its id be made again.
    clean: bool,
}

impl Rids {
    /// A missing file is an empty list; a line that is not three good fields is left out (and never rewritten: the file is only appended).
    pub(crate) fn load(path: PathBuf) -> io::Result<Rids> {
        let text = match read_rids(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        let clean = text.is_empty() || text.ends_with('\n');
        let lines: Vec<Line> = text
            .lines()
            .filter_map(|l| {
                let (conv, seen, rid) = rid_line(l)?;
                Some(Line {
                    conv: conv.to_owned(),
                    seen,
                    rid: rid.to_owned(),
                })
            })
            .collect();
        let mut by_conv: std::collections::HashMap<String, Vec<usize>> =
            std::collections::HashMap::new();
        for (i, l) in lines.iter().enumerate() {
            by_conv.entry(l.conv.clone()).or_default().push(i);
        }
        Ok(Rids {
            path,
            lines,
            by_conv,
            failed: None,
            clean,
        })
    }

    /// The ids of a conversation, oldest first.
    fn of(&self, conv: &str) -> impl Iterator<Item = &str> {
        self.by_conv
            .get(conv)
            .into_iter()
            .flatten()
            .map(|&i| self.lines[i].rid.as_str())
    }

    fn add(&mut self, line: Line) -> io::Result<()> {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
        let dir = self.path.parent().unwrap_or(Path::new("/"));
        let fresh = !self.path.exists();
        if fresh && !dir.exists() {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)?;
            if let Some(up) = dir.parent() {
                std::fs::File::open(up)?.sync_all()?;
            }
        }
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(&self.path)?;
        // the mode only applies to a file it makes: one there already is made this user's alone
        if f.metadata()?.permissions().mode() & 0o777 != 0o600 {
            f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        let text = format!(
            "{}{}\t{}\t{}\n",
            if self.clean { "" } else { "\n" },
            line.conv,
            line.seen,
            line.rid
        );
        self.clean = false;
        f.write_all(text.as_bytes())?;
        self.clean = true;
        // written: in the file for the next load whatever its sync says, so kept here too (else a second id were made for the conversation
        // now, and the first given at the next start); not given out before the sync holds, at a next answer it is the conversation's free line
        self.by_conv
            .entry(line.conv.clone())
            .or_default()
            .push(self.lines.len());
        self.lines.push(line);
        f.sync_all()?;
        if fresh {
            // the new name is kept too
            std::fs::File::open(dir)?.sync_all()?;
        }
        Ok(())
    }
}

/// The most of the rid file that is read. A line is under 200 bytes, so this is over 20 000 ids, years of new conversations. Over it is an
/// error and never a cut read: ids past the cut would be made and appended again.
pub(crate) const RIDS_MOST: u64 = 4 << 20;

/// The rid file's text. A plain file only: a pipe in its place would hold the open until somebody wrote.
pub(crate) fn read_rids(path: &Path) -> io::Result<String> {
    if !std::fs::metadata(path)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the rid file is not a file",
        ));
    }
    let mut b = Vec::new();
    std::fs::File::open(path)?
        .take(RIDS_MOST + 1)
        .read_to_end(&mut b)?;
    // the cap is on the file's bytes: a stray byte becomes three of U+FFFD below
    if b.len() as u64 > RIDS_MOST {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the rid file is too large",
        ));
    }
    // one byte that is not UTF-8 (a disk's or a power loss's) failed the whole read, and the inbox was off at every start: such a line reads
    // as U+FFFD, which no conversation or id spells, so rid_line skips it and the rest stands
    Ok(String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
}

/// A line of the rid file: conversation, seen, id.
fn rid_line(l: &str) -> Option<(&str, i64, &str)> {
    let mut f = l.split('\t');
    let (conv, seen, rid) = (f.next()?, f.next()?, f.next()?);
    if f.next().is_some() || !good_conv(conv) || !is_spelled(rid) {
        return None;
    }
    Some((conv, seen.parse().ok()?, rid))
}

/// (conversation, id) of each line of the rid file: parsed once for all the orders of a read (measured: parsed per order it was most of
/// the panel's read).
pub(crate) fn rid_pairs(text: &str) -> Vec<(&str, &str)> {
    text.lines()
        .filter_map(rid_line)
        .map(|l| (l.0, l.2))
        .collect()
}

/// The conversation of `rid`, only while it has no other id: ids are per pane, so with two of them it is not known which pane one means.
pub(crate) fn only_conversation_of<'a>(pairs: &[(&'a str, &str)], rid: &str) -> Option<&'a str> {
    let conv = pairs.iter().find(|p| p.1 == rid)?.0;
    (pairs.iter().filter(|p| p.0 == conv).count() == 1).then_some(conv)
}

/// A conversation id as the agents' hooks write it: a word of up to 128 of these, never a tab or a newline.
fn good_conv(c: &str) -> bool {
    !c.is_empty()
        && c.len() <= 128
        && c.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))
}

/// A pane of this machine with an agent's conversation, as the rids need it.
#[derive(Debug, Clone)]
pub(crate) struct Pane<'a> {
    pub pane_id: u32,
    pub conv: &'a str,
    /// Its `@daneel_rid`: believed only when the rid file has it for this conversation.
    pub carried: Option<&'a str>,
}

/// Each pane's id: the one it carries if the rid file has it for its conversation; else one of its conversation that no pane carries
/// (after a restore the panes are new and their options gone); else a new one, written to the file first. Two panes of one conversation:
/// the older (the lower pane id: tmux numbers panes as it makes them) keeps the id, the newer gets another. Ids it cannot write are not made.
pub(crate) fn assign(
    panes: &mut [Pane<'_>],
    rids: &mut Rids,
    now: i64,
    mint: &mut dyn FnMut() -> io::Result<String>,
) -> Vec<(u32, String)> {
    panes.sort_by_key(|p| p.pane_id);
    let known = |rids: &Rids, conv: &str, rid: &str| rids.of(conv).any(|r| r == rid);
    // the ids carried rightly, the first pane of each keeping it
    let mut kept: Vec<Option<String>> = vec![None; panes.len()];
    let mut taken: Vec<String> = Vec::new();
    for (i, p) in panes.iter().enumerate() {
        if let Some(r) = p.carried
            && known(rids, p.conv, r)
            && !taken.iter().any(|t| t == r)
        {
            taken.push(r.to_owned());
            kept[i] = Some(r.to_owned());
        }
    }
    let mut out = Vec::with_capacity(panes.len());
    for (i, p) in panes.iter().enumerate() {
        let rid = match kept[i].take() {
            Some(r) => r,
            None => {
                let free = rids
                    .of(p.conv)
                    .find(|r| !taken.iter().any(|t| t == r))
                    .map(str::to_owned);
                match free {
                    Some(r) => r,
                    None => {
                        let r = match mint() {
                            Ok(r) => r,
                            Err(e) => {
                                rids.failed = Some(format!("no random id: {e}"));
                                continue;
                            }
                        };
                        let line = Line {
                            conv: p.conv.to_owned(),
                            seen: now,
                            rid: r.clone(),
                        };
                        if let Err(e) = rids.add(line) {
                            rids.failed =
                                Some(format!("the rid file {}: {e}", rids.path.display()));
                            // written but not synced: known, so no newer pane of its conversation takes it as free now
                            if rids.lines.last().is_some_and(|l| l.rid == r) {
                                taken.push(r);
                            }
                            continue;
                        }
                        r
                    }
                }
            }
        };
        taken.push(rid.clone());
        out.push((p.pane_id, rid));
    }
    out
}

/// One session as the report says it: nothing more than these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Session {
    pub rid: String,
    pub agent: &'static str,
    pub state: &'static str,
    pub kind: Option<&'static str>,
    pub since: i64,
    pub window: Option<String>,
}

/// The words of section 1 for a state the hooks wrote; `None`: not one of them, the pane is not reported.
#[cfg(test)]
pub(crate) fn words(state: &str) -> Option<(&'static str, Option<&'static str>)> {
    state_words(AgentState::from_wire(state)?)
}

/// A pane's words by believe: an agent that has ended is not reported.
fn pane_words(p: &daneel_proto::Pane) -> Option<(&'static str, Option<&'static str>)> {
    state_words(daneel_core::state::believe(p).state?)
}

fn state_words(s: AgentState) -> Option<(&'static str, Option<&'static str>)> {
    Some(match s {
        AgentState::Working => ("working", None),
        AgentState::Idle => ("idle", None),
        AgentState::Done => ("done", None),
        AgentState::Error => ("error", None),
        AgentState::Blocked(Block::Permission) => ("asks", Some("permission")),
        AgentState::Blocked(Block::Question) => ("asks", Some("question")),
        AgentState::Blocked(_) => ("asks", Some("other")),
    })
}

/// The agent a pane runs, by the conversation option its hook set: OpenCode's wins, as everywhere in Daneel; none: not reported.
pub(crate) fn agent_of(p: &daneel_proto::Pane) -> Option<(&'static str, &str)> {
    if !p.opencode_session.is_empty() {
        Some(("opencode", &p.opencode_session))
    } else if !p.claude_session.is_empty() {
        Some(("claude", &p.claude_session))
    } else {
        None
    }
}

/// A window's name as the report gives it: cleaned as the snapshot cleans it, cut to 64 characters.
pub(crate) fn window(name: &str) -> String {
    daneel_proto::clean(name)
        .chars()
        .take(WINDOW_CHARS)
        .collect()
}

/// What the two inbox threads share: the report's sessions (the orders are read against them), why the orders thread claims nothing
/// (the report's `inbox` field), and the ids the server withdrew (from the report's answer).
#[derive(Debug, Default)]
pub(crate) struct Shared {
    /// The report thread has a list of this machine's sessions, and the host is not gone: orders may be read against it.
    pub ready: bool,
    /// The report thread stopped (a trouble it said): no list will come.
    pub report_stopped: bool,
    pub sessions: Vec<daneel_proto::order::Session>,
    pub held: Option<&'static str>,
    pub withdrawn: Vec<String>,
    /// The orders the bar counts (`marked`), as the orders thread last read them.
    pub orders: Vec<Marked>,
}

/// A waiting order as the bar tells of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Marked {
    pub id: String,
    pub high: bool,
    pub act: &'static str,
    pub project: Option<String>,
    pub conversation: Option<String>,
    pub expires_at: u64,
}

/// Those not expired at `now` (unix s), and how long until the first of them is: the orders thread may not read the folder again for an
/// hour, so the bar drops them itself.
pub(crate) fn live(mut orders: Vec<Marked>, now: u64) -> (Vec<Marked>, Option<Duration>) {
    orders.retain(|o| o.expires_at > now);
    let next = orders.iter().map(|o| o.expires_at - now).min();
    (orders, next.map(Duration::from_secs))
}

/// The orders thread's: the bar counts nothing once that thread is gone, however it ends.
pub(crate) struct Unmark<'a, F: Fn()>(pub &'a std::sync::Mutex<Shared>, pub F);

impl<F: Fn()> Drop for Unmark<'_, F> {
    fn drop(&mut self) {
        let mut sh = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !sh.orders.is_empty() {
            sh.orders.clear();
            drop(sh);
            (self.1)();
        }
    }
}

/// Those the bar counts: notify `low` says nothing (docs/inbox.md, section 2).
pub(crate) fn marked(waiting: Vec<crate::Waiting>) -> Vec<Marked> {
    waiting
        .into_iter()
        .filter(|w| w.notify != "low")
        .map(|w| Marked {
            high: w.notify == "high",
            id: w.id,
            act: w.act,
            project: w.project,
            conversation: w.conversation,
            expires_at: w.expires_at,
        })
        .collect()
}

/// Which order gets a toast: a `high` one, each told once, at most one toast a minute. Orders that come within that minute get none of their
/// own, then or later: the bar's mark has their number.
#[derive(Default)]
pub(crate) struct OrderToasts {
    /// Each with its expiry, and kept until then: a read of the folder that failed gives a list without it.
    told: Vec<(String, u64)>,
    last: Option<u64>,
}

impl OrderToasts {
    /// `now`: milliseconds on any steady clock; `unix`: seconds, as the expiries are. `heard`: whether some client shows toasts and is not
    /// held, asked only when an order is new; without one nothing is told, so that the toast comes when there is somebody (a toast for every
    /// client reaches only those known now, or within 5 s).
    pub(crate) fn due<'a>(
        &mut self,
        now: u64,
        unix: u64,
        heard: impl FnOnce() -> bool,
        orders: &'a [Marked],
    ) -> Option<&'a Marked> {
        self.told.retain(|t| t.1 > unix);
        let new = |told: &[(String, u64)], o: &Marked| o.high && !told.iter().any(|t| t.0 == o.id);
        if !orders.iter().any(|o| new(&self.told, o)) || !heard() {
            return None;
        }
        let mut first = None;
        for o in orders {
            if new(&self.told, o) {
                first = first.or(Some(o));
                self.told.push((o.id.clone(), o.expires_at));
            }
        }
        let first = first?;
        if self.last.is_some_and(|l| now.saturating_sub(l) < 60_000) {
            return None;
        }
        self.last = Some(now);
        Some(first)
    }
}

/// The sessions as an order is read against them: each id is carried by one pane (assign gives the newer pane of a conversation its own).
pub(crate) fn order_sessions(list: &[Session]) -> Vec<daneel_proto::order::Session> {
    list.iter()
        .map(|s| daneel_proto::order::Session {
            rid: s.rid.clone(),
            agent: if s.agent == "opencode" {
                daneel_proto::order::Agent::Opencode
            } else {
                daneel_proto::order::Agent::Claude
            },
            panes: 1,
        })
        .collect()
}

/// The report's one line: `v`, `speaks`, `host`, `at`, `inbox` while claims are held, `sessions`, and per session only what section 1
/// names. `held`: why nothing new is claimed now, if anything.
pub(crate) fn report(host: &str, at: i64, held: Option<&str>, sessions: &[Session]) -> String {
    let list = sessions
        .iter()
        .map(|s| {
            let mut o = vec![
                ("id".to_owned(), Value::from(s.rid.as_str())),
                ("agent".to_owned(), Value::from(s.agent)),
                ("state".to_owned(), Value::from(s.state)),
                ("since".to_owned(), Value::from(s.since)),
            ];
            if let Some(k) = s.kind {
                o.push(("kind".to_owned(), Value::from(k)));
            }
            if let Some(w) = &s.window {
                o.push(("window".to_owned(), Value::from(w.as_str())));
            }
            Value::Object(o)
        })
        .collect();
    // the fields as section 1 orders them: `inbox` before the sessions, only while it holds
    let mut o = vec![
        ("v".to_owned(), Value::from(1i64)),
        ("speaks".to_owned(), Value::Array(vec![Value::from(1i64)])),
        ("host".to_owned(), Value::from(host)),
        ("at".to_owned(), Value::from(at)),
    ];
    if let Some(h) = held {
        o.push(("inbox".to_owned(), Value::from(h)));
    }
    o.push(("sessions".to_owned(), Value::Array(list)));
    Value::Object(o).to_string()
}

/// The first minute boundary at or after `t`.
fn on_minute(t: i64) -> i64 {
    (t + MINUTE - 1).div_euclid(MINUTE) * MINUTE
}

/// When the next report goes, from what is known now, always on a minute boundary: a change waits for the next one; the server's asking
/// too; neither within a minute of the last; without either, ten minutes after the last. Before the first report: at the first boundary.
pub(crate) fn due(now: i64, last: Option<i64>, changed: bool, asked: bool) -> i64 {
    let boundary = (now.div_euclid(MINUTE) + 1) * MINUTE;
    match last {
        None => boundary,
        Some(l) if changed || asked => boundary.max(on_minute(l + MINUTE)),
        Some(l) => on_minute(l + QUIET),
    }
}

/// What came of a call.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Sent {
    /// 2xx; whether the answer asks for a report again.
    Ok { asked: bool },
    /// 401 or 403: tried again in an hour.
    Refused(u16),
    /// The token file holds no token (missing, empty, or not one printable line): tried again in an hour.
    NoToken,
    /// Anything else, and what it was (curl's exit or the HTTP status): the poll's backoff.
    Failed(String),
}

/// The reports' timing, apart from the calls: what is due, and what a call's end changes.
#[derive(Debug, Default)]
pub(crate) struct Schedule {
    /// The last report that went: its time and what it said (without `at`).
    sent: Option<(i64, String)>,
    /// The boundary the next report waits for, and whether the server asked for it (else a change did, which a change back undoes).
    pending: Option<(i64, bool)>,
    retry_at: i64,
    failures: u32,
    /// What the last failure was (refused or no token, else failed): a change of it is logged again.
    refused: bool,
}

impl Schedule {
    /// A report to send now, and the time it carries: a minute boundary, the one it was planned for, or the minute it goes in when that is
    /// later (after failures: a report never says a time older than its minute, nor `since` later than `at`), or none yet.
    pub(crate) fn tick(&mut self, now: i64, what: &str) -> Option<i64> {
        let last = self.sent.as_ref().map(|(at, _)| *at);
        let same = self.sent.as_ref().is_some_and(|(_, w)| w == what);
        match self.pending {
            Some((_, false)) if same => self.pending = None,
            None if !same => self.pending = Some((due(now, last, true, false), false)),
            _ => {}
        }
        let at = match (self.pending, last) {
            (Some((p, _)), _) => p,
            (None, Some(l)) => due(now, Some(l), false, false),
            (None, None) => return None,
        };
        (now >= at.max(self.retry_at)).then_some(at.max(now.div_euclid(MINUTE) * MINUTE))
    }

    /// After the call for the report of `at` that said `what`. Returns whether this failure is the first in a row (to be logged once).
    pub(crate) fn done(&mut self, now: i64, at: i64, what: String, sent: &Sent) -> bool {
        match sent {
            Sent::Ok { asked } => {
                self.sent = Some((at, what));
                self.pending = asked.then(|| (due(now, Some(at), false, true), true));
                (self.retry_at, self.failures) = (0, 0);
                false
            }
            Sent::Refused(_) | Sent::NoToken | Sent::Failed(_) => {
                let refused = !matches!(sent, Sent::Failed(_));
                // a 5xx or a timeout may have reached the server: the retry goes even when the change went back meanwhile
                if !refused && let Some((p, _)) = self.pending {
                    self.pending = Some((p, true));
                }
                self.retry_at = now
                    + if refused {
                        REFUSED
                    } else {
                        backoff(self.failures)
                    };
                let first = self.failures == 0 || refused != self.refused;
                self.refused = refused;
                self.failures = self.failures.saturating_add(1);
                first
            }
        }
    }
}

/// The token as the file holds it: printable ASCII but space, quote and backslash, one line; anything else is no token.
fn token(path: &Path) -> Option<String> {
    let t = std::fs::read_to_string(path).ok()?;
    let t = t.strip_suffix('\n').unwrap_or(&t);
    (!t.is_empty()
        && t.len() <= 4096
        && t.bytes()
            .all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\'))
    .then(|| t.to_owned())
}

/// A string as curl's config file reads one between double quotes. Measured on curl 8.23.0 (its --libcurl output): `\"`, `\\`, `\n`,
/// `\r` and `\t` read as those; a backslash before another character is dropped; other bytes pass as they are; a line over 10 MiB ends
/// curl (exit 26) with nothing sent.
fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What curl reads on its stdin (`-K -`): the URL, the token's header and the body, so none of them is in its argv or in a file of ours.
/// `body`: none for a GET.
pub(crate) fn curl_config(url: &str, path: &str, token: &str, body: Option<&str>) -> String {
    let mut c = format!(
        "url = {}\nheader = {}\n",
        quoted(&format!("{url}{path}")),
        quoted(&format!("Authorization: Bearer {token}"))
    );
    if let Some(body) = body {
        c.push_str("header = \"Content-Type: application/json\"\ndata-binary = ");
        c.push_str(&quoted(body));
        c.push('\n');
    }
    c
}

/// curl's argv: `-q` first (no .curlrc of the user's adds `-k`, a proxy or a redirect), https only, no `-L`, no URL globbing (measured on
/// curl 8.23.0: `{a,b}[1-2]` in a config's url made four requests, one with `--globoff`), its limits.
pub(crate) const CURL_ARGS: [&str; 13] = [
    "-q",
    "--proto",
    "=https",
    "--globoff",
    "--max-time",
    "20",
    "--max-filesize",
    "65536",
    "-sS",
    "-w",
    "\n%{http_code}",
    "-K",
    "-",
];

/// One call to the inbox server: its path (with the leading `/`), its body (none: a GET), how long it may take and how many bytes it
/// may answer.
pub(crate) struct Call<'a> {
    pub path: &'a str,
    pub body: Option<&'a str>,
    pub max_time: u64,
    pub max_size: u64,
}

/// What a call came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// 2xx, and the body.
    Ok(Vec<u8>),
    /// 401 or 403.
    Refused(u16),
    /// Another 4xx: the server answered about this request (a notice it will not take, an order gone).
    Status(u16),
    NoToken,
    /// Anything else, and what it was (curl's exit or the HTTP status).
    Failed(String),
}

/// One call. The token is read at each call. curl gets of the service's environment only what finds its certificates and its proxy,
/// PATH and HOME: an SSLKEYLOGFILE would write the keys that guard the token.
pub(crate) fn call(inbox: &Inbox, c: &Call<'_>) -> Answer {
    let Some(token) = token(&inbox.token_file) else {
        return Answer::NoToken;
    };
    let config = curl_config(&inbox.url, c.path, &token, c.body);
    let input = match daneel_sys::memory_file(config.as_bytes()) {
        Ok(f) => f,
        Err(e) => return Answer::Failed(format!("no file for curl's input: {e}")),
    };
    let (time, size) = (c.max_time.to_string(), c.max_size.to_string());
    let mut args = CURL_ARGS;
    // the report's limits are the constant's; other calls their own, in the same places
    args[5] = &time;
    args[7] = &size;
    let mut cmd = std::process::Command::new("curl");
    cmd.args(args).env_clear();
    // what finds its CA certificates (a nixpkgs curl outside NixOS reads NIX_SSL_CERT_FILE) and its proxy
    for k in [
        "PATH",
        "HOME",
        "NIX_SSL_CERT_FILE",
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
        "CURL_CA_BUNDLE",
        "https_proxy",
        "HTTPS_PROXY",
        "all_proxy",
        "ALL_PROXY",
        "no_proxy",
        "NO_PROXY",
    ] {
        if let Some(v) = std::env::var_os(k) {
            cmd.env(k, v);
        }
    }
    let max = usize::try_from(c.max_size)
        .unwrap_or(usize::MAX)
        .saturating_add(16);
    let f = match daneel_transport::run_with(
        &mut cmd,
        input.into(),
        Duration::from_secs(c.max_time + 5),
        max,
    ) {
        Ok(f) => f,
        Err(e) => return Answer::Failed(format!("curl: {e:?}")),
    };
    answer(&f.stdout, f.status)
}

/// curl's stdout (the body, then the status `-w` writes after it, on a line of its own) and its exit: the answer.
fn answer(stdout: &[u8], status: std::process::ExitStatus) -> Answer {
    let at = stdout.iter().rposition(|b| *b == b'\n').unwrap_or(0);
    let code = std::str::from_utf8(stdout.get(at..).unwrap_or_default())
        .unwrap_or("")
        .trim()
        .parse::<u16>();
    let exit = status.code().unwrap_or(-1);
    match code {
        // a 2xx is whole only when curl says so: a cut-off answer (measured on curl 8.23.0: Content-Length 100, 10 bytes sent) prints its
        // part and the 2xx, and exits 18; one cut by --max-time, 28
        Ok(200..=299) if status.success() => {
            Answer::Ok(stdout.get(..at).unwrap_or_default().to_vec())
        }
        Ok(c @ 200..=299) => Answer::Failed(format!("HTTP {c} cut off, curl exit {exit}")),
        Ok(c @ (401 | 403)) => Answer::Refused(c),
        Ok(c @ 400..=499) => Answer::Status(c),
        Ok(c) if c > 0 => Answer::Failed(format!("HTTP {c}")),
        _ => Answer::Failed(format!("curl exit {exit}")),
    }
}

/// One report, POSTed; and the ids its answer says the server withdrew (`"withdrawn"`, those in the one spelling only).
pub(crate) fn post(inbox: &Inbox, body: &str) -> (Sent, Vec<String>) {
    let c = Call {
        path: "/v1/report",
        body: Some(body),
        max_time: 20,
        max_size: MAX_ANSWER as u64,
    };
    match call(inbox, &c) {
        Answer::Ok(answer) => {
            let v = std::str::from_utf8(&answer)
                .ok()
                .and_then(|a| daneel_json::parse(a.trim()).ok());
            let asked = v
                .as_ref()
                .and_then(|v| v.get("report").and_then(Value::as_bool))
                == Some(true);
            let withdrawn = v
                .as_ref()
                .and_then(|v| v.get("withdrawn").and_then(Value::as_array))
                .map(|l| {
                    l.iter()
                        .filter_map(Value::as_str)
                        .filter(|id| is_spelled(id))
                        .take(daneel_proto::order::MAX_OFFERS)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            (Sent::Ok { asked }, withdrawn)
        }
        Answer::Refused(c) => (Sent::Refused(c), Vec::new()),
        Answer::NoToken => (Sent::NoToken, Vec::new()),
        Answer::Status(c) => (Sent::Failed(format!("HTTP {c}")), Vec::new()),
        Answer::Failed(why) => (Sent::Failed(why), Vec::new()),
    }
}

/// What is wrong with the inbox folder (`$XDG_STATE_HOME/daneel/inbox`), if anything: over 1024 bytes the inbox does not run, so the
/// materials line a paste ends with stays bounded (docs/inbox.md, section 2). Said by `config validate` and by the service.
pub fn folder_problem() -> Option<String> {
    let f = crate::terminal::state_path("inbox")?;
    // it is pasted as part of each material's path: one line of the text's rule
    if !f
        .to_str()
        .is_some_and(|s| daneel_proto::order::text_rule(s, true))
    {
        return Some(format!(
            "the inbox folder {} is not one line of plain UTF-8: the inbox needs another XDG_STATE_HOME",
            f.display()
        ));
    }
    let n = f.as_os_str().len();
    (n > daneel_proto::order::MAX_FOLDER).then(|| {
        format!(
            "the inbox folder {} is {n} bytes, over {}: the inbox needs a shorter XDG_STATE_HOME",
            f.display(),
            daneel_proto::order::MAX_FOLDER
        )
    })
}

/// The file of rids.
pub(crate) fn rids_path() -> Option<PathBuf> {
    crate::terminal::state_path("rids")
}

/// The sessions of this machine's answer, each pane once (a session group lists a pane in each of its sessions), with an id each; and the
/// panes whose `@daneel_rid` is to be set to theirs (only the service sets it; any program may, which is why the rid file decides).
/// `since`: kept per id, the minute its state was first seen. The third: why a pane was left out, its id not made or not written.
pub(crate) fn sessions(
    inbox: &Inbox,
    reply: &Reply,
    carried: &[(u32, String)],
    rids: &mut Rids,
    seen: &mut Vec<(String, &'static str, Option<&'static str>, i64)>,
    now: i64,
    mint: &mut dyn FnMut() -> io::Result<String>,
) -> (Vec<Session>, Vec<(u32, String)>, Option<String>) {
    let carried_by = |id: u32| {
        carried
            .iter()
            .find(|(p, _)| *p == id)
            .map(|(_, r)| r.as_str())
    };
    let mut panes: Vec<Pane<'_>> = Vec::new();
    for p in &reply.panes {
        if panes.iter().any(|q| q.pane_id == p.pane_id) {
            continue;
        }
        let Some((_, conv)) = agent_of(p) else {
            continue;
        };
        if !good_conv(conv) || pane_words(p).is_none() {
            continue;
        }
        panes.push(Pane {
            pane_id: p.pane_id,
            conv,
            carried: carried_by(p.pane_id),
        });
    }
    let given = assign(&mut panes, rids, now, mint);
    let left_out = (given.len() < panes.len()).then(|| {
        rids.failed
            .take()
            .unwrap_or_else(|| "a session's id could not be made".to_owned())
    });
    let mut out = Vec::with_capacity(given.len());
    let mut set = Vec::new();
    let minute = now.div_euclid(MINUTE) * MINUTE;
    for (pane_id, rid) in given {
        if carried_by(pane_id) != Some(rid.as_str()) {
            set.push((pane_id, rid.clone()));
        }
        let Some(p) = reply.panes.iter().find(|p| p.pane_id == pane_id) else {
            continue;
        };
        let (Some((agent, _)), Some((state, kind))) = (agent_of(p), pane_words(p)) else {
            continue;
        };
        let since = match seen.iter_mut().find(|s| s.0 == rid) {
            Some(s) if s.1 == state && s.2 == kind => s.3,
            Some(s) => {
                (s.1, s.2, s.3) = (state, kind, minute);
                minute
            }
            None => {
                seen.push((rid.clone(), state, kind, minute));
                minute
            }
        };
        out.push(Session {
            rid,
            agent,
            state,
            kind,
            since,
            window: inbox.report_window.then(|| window(&p.window_name)),
        });
    }
    seen.retain(|s| out.iter().any(|o| o.rid == s.0));
    out.sort_by(|a, b| a.rid.cmp(&b.rid));
    (out, set, left_out)
}

/// A new id, from the system's random source.
pub(crate) fn mint() -> io::Result<String> {
    random16().map(|b| spell(&b))
}

/// The panes' `@daneel_rid` as tmux has them now; none: no answer. It has the poll's own deadline: a server busy enough to pass a fixed
/// shorter one, while the poll still answered, kept every report back.
pub(crate) fn carried(config: &Config) -> Option<Vec<(u32, String)>> {
    let out = daneel_transport::local_tmux(
        config,
        &["list-panes", "-a", "-F", "#{pane_id} #{@daneel_rid}"],
        config.poll_timeout,
    )?;
    Some(
        out.lines()
            .filter_map(|l| {
                let (id, rid) = l.split_once(' ')?;
                let id = id.strip_prefix('%')?.parse().ok()?;
                is_spelled(rid).then(|| (id, rid.to_owned()))
            })
            .collect(),
    )
}

/// Sets a pane's `@daneel_rid`.
pub(crate) fn set_rid(config: &Config, pane_id: u32, rid: &str) {
    let _ = daneel_transport::local_tmux(
        config,
        &[
            "set-option",
            "-p",
            "-t",
            &format!("%{pane_id}"),
            "@daneel_rid",
            rid,
        ],
        Duration::from_secs(2),
    );
}

/// The next wait after a failure: from 5 s, doubling, up to ten minutes.
pub(crate) fn backoff(failures: u32) -> i64 {
    (FIRST_RETRY << failures.min(10)).min(QUIET)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(id: u32, session: &str, state: &str, claude: &str) -> daneel_proto::Pane {
        daneel_proto::Pane {
            session: session.to_owned(),
            window_index: 1,
            window_id: id,
            pane_id: id,
            window_name: "w".to_owned(),
            command: "claude".to_owned(),
            state: state.to_owned(),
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
        }
    }

    fn rids(test: &str) -> (daneel_lab::LabRoot, Rids) {
        let dir = daneel_lab::LabRoot::new(test);
        let r = Rids::load(dir.path().join("state").join("rids")).expect("load");
        (dir, r)
    }

    /// A line that is not UTF-8 is skipped, the others still read (it turned the inbox off at every start).
    #[test]
    fn a_broken_line_of_the_rid_file_is_skipped() {
        let dir = daneel_lab::LabRoot::new("inbox-rid-bytes");
        std::fs::create_dir_all(dir.path()).expect("the lab root");
        let path = dir.path().join("rids");
        let (a, b, c, d) = (
            spell(&[0; 16]),
            spell(&[1; 16]),
            spell(&[2; 16]),
            spell(&[3; 16]),
        );
        // the broken lines are well formed but for their bytes; one ends in a cut lead byte just before its LF, which must not take the LF
        let mut bytes = format!("conv-a\t5\t{a}\n").into_bytes();
        bytes.extend_from_slice(b"conv-\xff\t6\t");
        bytes.extend_from_slice(b.as_bytes());
        bytes.extend_from_slice(b"\nconv-b\t6\t");
        bytes.extend_from_slice(c.as_bytes());
        bytes.extend_from_slice(b"\xe2\x82\n");
        bytes.extend_from_slice(format!("conv-c\t7\t{d}\n").as_bytes());
        std::fs::write(&path, &bytes).expect("write");
        let text = read_rids(&path).expect("read");
        assert_eq!(
            rid_pairs(&text),
            [("conv-a", a.as_str()), ("conv-c", d.as_str())]
        );
    }

    #[test]
    fn the_one_spelling() {
        assert_eq!(spell(&[0; 16]), "a".repeat(26));
        let all = spell(&[0xff; 16]);
        // 25 sevens, then the last 3 bits high in a character whose 2 low bits are zero: 0b11100 = 28 = '4'
        assert_eq!(all, format!("{}4", "7".repeat(25)));
        assert!(is_spelled(&all) && is_spelled(&spell(&[0x5a; 16])));
        for bad in [
            "a".repeat(25),
            "a".repeat(27),
            format!("{}b", "a".repeat(25)),
            format!("{}A", "a".repeat(25)),
            format!("{}=", "a".repeat(25)),
            format!("{}1", "a".repeat(25)),
        ] {
            assert!(!is_spelled(&bad), "{bad}");
        }
        assert_eq!(random16().map(|b| spell(&b).len()).expect("random"), 26);
    }

    #[test]
    fn ids_are_kept_shared_out_and_written_first() {
        let (_d, mut r) = rids("inbox-assign");
        let mut n = 0;
        let mut mint = || {
            n += 1;
            Ok(spell(&[n; 16]))
        };
        // two panes of one conversation and one of another: the older keeps the first id
        let mut panes = [
            Pane {
                pane_id: 9,
                conv: "c1",
                carried: None,
            },
            Pane {
                pane_id: 3,
                conv: "c1",
                carried: None,
            },
            Pane {
                pane_id: 5,
                conv: "c2",
                carried: None,
            },
        ];
        let first = assign(&mut panes, &mut r, 100, &mut mint);
        assert_eq!(first.len(), 3);
        let of = |v: &[(u32, String)], id: u32| {
            v.iter()
                .find(|p| p.0 == id)
                .map(|p| p.1.clone())
                .expect("given")
        };
        assert_eq!(
            of(&first, 3),
            spell(&[1; 16]),
            "the older pane gets the first"
        );
        assert_ne!(of(&first, 3), of(&first, 9));
        // written and synced, as the file says it
        let again = Rids::load(r.path.clone()).expect("load");
        assert_eq!(again.lines.len(), 3);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&r.path)
                .expect("meta")
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        // the next time round each keeps what it carries: nothing new is made
        let (a, b, c) = (of(&first, 3), of(&first, 9), of(&first, 5));
        let mut carried = [
            Pane {
                pane_id: 3,
                conv: "c1",
                carried: Some(&a),
            },
            Pane {
                pane_id: 9,
                conv: "c1",
                carried: Some(&b),
            },
            Pane {
                pane_id: 5,
                conv: "c2",
                carried: Some(&c),
            },
        ];
        let second = assign(&mut carried, &mut r, 200, &mut || panic!("made one again"));
        assert_eq!(
            second.iter().map(|p| p.1.clone()).collect::<Vec<_>>(),
            [a.clone(), c.clone(), b.clone()]
        );
        // after a restore: new panes, no options; each conversation's ids go to its panes, the oldest line to the oldest pane
        let mut restored = [
            Pane {
                pane_id: 41,
                conv: "c1",
                carried: None,
            },
            Pane {
                pane_id: 40,
                conv: "c1",
                carried: None,
            },
        ];
        let third = assign(&mut restored, &mut r, 300, &mut || {
            panic!("made one after a restore")
        });
        assert_eq!(of(&third, 40), a);
        assert_eq!(of(&third, 41), b);
        // an option some program set: an id not in the file for that conversation is not believed
        let forged = spell(&[0x77; 16]);
        let mut forging = [
            Pane {
                pane_id: 50,
                conv: "c3",
                carried: Some(&forged),
            },
            Pane {
                pane_id: 51,
                conv: "c2",
                carried: Some(&a),
            },
        ];
        let fourth = assign(&mut forging, &mut r, 400, &mut mint);
        assert_ne!(of(&fourth, 50), forged);
        assert_eq!(of(&fourth, 51), c, "another conversation's id is not taken");
        // an id that cannot be written is not given
        let mut new = [Pane {
            pane_id: 60,
            conv: "c4",
            carried: None,
        }];
        assert!(assign(&mut new, &mut r, 500, &mut || Err(io::Error::other("no"))).is_empty());
    }

    #[test]
    fn the_words_of_section_1() {
        assert_eq!(words("busy"), Some(("working", None)));
        assert_eq!(words("wait"), Some(("idle", None)));
        assert_eq!(words("done"), Some(("done", None)));
        assert_eq!(words("error"), Some(("error", None)));
        assert_eq!(
            words("blocked:permission"),
            Some(("asks", Some("permission")))
        );
        assert_eq!(words("blocked:question"), Some(("asks", Some("question"))));
        assert_eq!(words("ask"), Some(("asks", Some("other"))));
        assert_eq!(words("blocked:auth"), Some(("asks", Some("other"))));
        assert_eq!(words("thinking"), None);
        let mut p = pane(1, "s", "busy", "");
        assert_eq!(agent_of(&p), None);
        p.claude_session = "cs".to_owned();
        assert_eq!(agent_of(&p), Some(("claude", "cs")));
        p.opencode_session = "os".to_owned();
        assert_eq!(agent_of(&p), Some(("opencode", "os")));
        let long = "x".repeat(100);
        assert_eq!(window(&long).chars().count(), 64);
        assert_eq!(window("a\u{1b}[31mb"), daneel_proto::clean("a\u{1b}[31mb"));
    }

    fn reply() -> Reply {
        Reply {
            agent: daneel_proto::Agent {
                version: "1".to_owned(),
                capabilities: Vec::new(),
            },
            server: None,
            panes: Vec::new(),
            rejected: 0,
            usage: Vec::new(),
            found: Vec::new(),
            unread: None,
            limits: None,
        }
    }

    fn on(report_window: bool) -> Inbox {
        Inbox {
            url: "https://inbox.example.org".to_owned(),
            token_file: PathBuf::from("/run/t"),
            report_window,
        }
    }

    /// The owner's condition: a pane with everything a pane can say goes out, through sessions(), with only what section 1 names.
    #[test]
    fn a_rich_session_says_only_the_allowed_fields() {
        let secret = [
            "a-very-long-window-name-that-says-what-the-person-works-on-and-more-and-more-beyond-sixty-four",
            "/srv/projects/private-repo",
            "feature/secret-branch",
            "Do you want to delete production.db?",
            "conversation-id-123",
            "cargo run --release",
            "main",
        ];
        let mut p = pane(7, secret[6], "blocked:question", secret[4]);
        p.window_name = format!("{} {}", secret[0], secret[2]);
        p.path = secret[1].to_owned();
        p.title = format!("{} {}", secret[3], secret[2]);
        p.command = secret[5].to_owned();
        p.activity = 4242;
        let reply = Reply {
            panes: vec![p.clone()],
            ..reply()
        };
        let keys = |v: &Value| {
            v.as_object()
                .expect("object")
                .iter()
                .map(|(k, _)| k.clone())
                .collect::<Vec<_>>()
        };
        for report_window in [false, true] {
            let (_d, mut r) = rids(&format!("inbox-rich-{report_window}"));
            let mut seen = Vec::new();
            let (list, set, left_out) = sessions(
                &on(report_window),
                &reply,
                &[],
                &mut r,
                &mut seen,
                150,
                &mut || Ok(spell(&[3; 16])),
            );
            assert_eq!(left_out, None);
            assert_eq!(set, [(7, list[0].rid.clone())], "the pane is given its id");
            let body = report("host-a", 180, None, &list);
            let v = daneel_json::parse(&body).expect("json");
            assert_eq!(keys(&v), ["v", "speaks", "host", "at", "sessions"]);
            assert_eq!(v.get("v").and_then(Value::as_i64), Some(1));
            assert_eq!(
                v.get("speaks").map(|s| s.to_string()).as_deref(),
                Some("[1]")
            );
            let one = &v
                .get("sessions")
                .and_then(Value::as_array)
                .expect("sessions")[0];
            let mut want = vec!["id", "agent", "state", "since", "kind"];
            if report_window {
                want.push("window");
            }
            assert_eq!(keys(one), want);
            assert_eq!(
                (
                    one.get("agent").and_then(Value::as_str),
                    one.get("state").and_then(Value::as_str),
                    one.get("kind").and_then(Value::as_str)
                ),
                (Some("claude"), Some("asks"), Some("question"))
            );
            assert_eq!(
                one.get("since").and_then(Value::as_i64),
                Some(120),
                "to the minute"
            );
            // with the window's name: it, cleaned and cut to 64, and still nothing else
            let skip = usize::from(report_window);
            for x in &secret[skip..] {
                assert!(!body.contains(x), "{x} in {body}");
            }
            assert!(!body.contains("4242") && !body.contains("\"7\""), "{body}");
            if report_window {
                assert_eq!(
                    one.get("window")
                        .and_then(Value::as_str)
                        .map(|w| w.chars().count()),
                    Some(64)
                );
            }
        }
    }

    /// An asking pane's question (snapshot5) is conversation text, which section 1 never carries: the report of a pane with one is
    /// byte for byte the report of the same pane without, with the window's name on or off.
    #[test]
    fn a_question_changes_nothing_of_the_report() {
        let asking = pane(7, "main", "blocked:permission", "conversation-id-123");
        let asked = daneel_proto::Pane {
            question: Some("Allow Bash: rm -rf /srv/projects/private-repo?".to_owned()),
            ..asking.clone()
        };
        for report_window in [false, true] {
            let body = |p: &daneel_proto::Pane| {
                let (_d, mut r) = rids(&format!("inbox-question-{report_window}"));
                let reply = Reply {
                    panes: vec![p.clone()],
                    ..reply()
                };
                let (list, _, left_out) = sessions(
                    &on(report_window),
                    &reply,
                    &[],
                    &mut r,
                    &mut Vec::new(),
                    150,
                    &mut || Ok(spell(&[3; 16])),
                );
                assert_eq!(left_out, None);
                assert_eq!(list.len(), 1);
                report("host-a", 180, None, &list)
            };
            let (without, with) = (body(&asking), body(&asked));
            assert_eq!(without, with);
            assert!(
                !with.contains("Allow") && !with.contains("private-repo"),
                "{with}"
            );
        }
    }

    #[test]
    fn a_pane_without_an_id_waits_and_says_so() {
        let (_d, mut r) = rids("inbox-unwritten");
        let reply = Reply {
            panes: vec![pane(1, "s", "busy", "c1"), pane(2, "s", "busy", "")],
            ..reply()
        };
        let (list, set, left_out) = sessions(
            &on(false),
            &reply,
            &[],
            &mut r,
            &mut Vec::new(),
            100,
            &mut || Err(io::Error::other("full")),
        );
        assert!(list.is_empty() && set.is_empty());
        assert_eq!(
            left_out.as_deref(),
            Some("no random id: full"),
            "why goes to the log"
        );
        // a pane without a conversation is no session, and leaves nothing out
        let (list, _, left_out) = sessions(
            &on(false),
            &reply,
            &[],
            &mut r,
            &mut Vec::new(),
            100,
            &mut mint,
        );
        assert_eq!((list.len(), left_out), (1, None));
    }

    /// Torn write: the next line starts on a line of its own, so the line is kept at the next load and no id is made twice.
    #[test]
    fn a_torn_last_line_does_not_swallow_the_next() {
        let (d, _) = rids("inbox-torn");
        let path = d.path().join("state").join("rids");
        std::fs::create_dir_all(path.parent().expect("dir")).expect("mkdir");
        std::fs::write(&path, format!("c0\t1\t{}\nc9\t1\tabc", spell(&[1; 16]))).expect("write");
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("chmod");
        let mut r = Rids::load(path.clone()).expect("load");
        assert_eq!(r.lines.len(), 1);
        let rid = spell(&[2; 16]);
        r.add(Line {
            conv: "c1".to_owned(),
            seen: 5,
            rid: rid.clone(),
        })
        .expect("add");
        let again = Rids::load(path.clone()).expect("load");
        assert_eq!(again.of("c1").collect::<Vec<_>>(), [rid.as_str()]);
        assert_eq!(again.of("c0").count(), 1);
        assert_eq!(
            std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777,
            0o600,
            "made this user's alone"
        );
    }

    /// The schedule as keep_inbox runs it, a second at a time.
    #[test]
    fn the_schedule_goes_on_boundaries_and_backs_off() {
        let run = |s: &mut Schedule,
                   from: i64,
                   to: i64,
                   what: &str,
                   answer: &mut dyn FnMut(i64) -> Sent| {
            let mut sent = Vec::new();
            for now in from..to {
                if let Some(at) = s.tick(now, what) {
                    let r = answer(now);
                    sent.push((now, at));
                    s.done(now, at, what.to_owned(), &r);
                }
            }
            sent
        };
        let ok = &mut |_| Sent::Ok { asked: false };
        let mut s = Schedule::default();
        // the first at the first boundary, then quiet: ten minutes after it
        assert_eq!(
            run(&mut s, 1001, 1700, "a", ok),
            [(1020, 1020), (1620, 1620)]
        );
        // a change: the next boundary
        assert_eq!(run(&mut s, 1700, 1800, "b", ok), [(1740, 1740)]);
        // a change within a minute of the last: not before a minute has passed
        let mut s = Schedule::default();
        assert_eq!(run(&mut s, 1019, 1021, "a", ok), [(1020, 1020)]);
        assert_eq!(run(&mut s, 1021, 1200, "b", ok), [(1080, 1080)]);
        // a tick that came late: sent then, but saying the boundary, and the next stays on boundaries
        let mut s = Schedule::default();
        assert_eq!(
            s.tick(1021, "a"),
            None,
            "before the first boundary it planned"
        );
        let mut s = Schedule::default();
        assert_eq!(s.tick(1019, "a"), None);
        assert_eq!(s.tick(1021, "a"), Some(1020));
        s.done(1021, 1020, "a".to_owned(), &Sent::Ok { asked: false });
        assert_eq!(run(&mut s, 1022, 1100, "b", ok), [(1080, 1080)]);
        // asked: the next boundary a minute on
        let mut s = Schedule::default();
        let mut asked = true;
        let ask = &mut |_| {
            let a = asked;
            asked = false;
            Sent::Ok { asked: a }
        };
        assert_eq!(
            run(&mut s, 1001, 1100, "a", ask),
            [(1020, 1020), (1080, 1080)]
        );
        // failures: 5 s, 10 s, … then the report goes, still saying its boundary; a refusal waits an hour
        let mut s = Schedule::default();
        let mut n = 0;
        let flaky = &mut |_| {
            n += 1;
            if n < 4 {
                Sent::Failed("HTTP 502".to_owned())
            } else {
                Sent::Ok { asked: false }
            }
        };
        assert_eq!(
            run(&mut s, 1001, 1100, "a", flaky),
            [(1020, 1020), (1025, 1020), (1035, 1020), (1055, 1020)]
        );
        let mut s = Schedule::default();
        assert_eq!(
            run(&mut s, 1001, 1020 + 3600 + 1, "a", &mut |_| Sent::Refused(
                401
            )),
            [(1020, 1020), (4620, 4620)]
        );
        let mut s = Schedule::default();
        assert_eq!(s.tick(1019, "a"), None);
        assert_eq!(s.tick(1020, "a"), Some(1020));
        assert!(
            s.done(1020, 1020, "a".to_owned(), &Sent::NoToken),
            "the first failure is said"
        );
        assert_eq!(s.tick(1021, "a"), None);
        assert!(
            !s.done(4620, 1020, "a".to_owned(), &Sent::NoToken),
            "the second is not"
        );
        // a refusal after failures is said too
        let mut s = Schedule::default();
        assert!(s.done(
            1020,
            1020,
            "a".to_owned(),
            &Sent::Failed("HTTP 502".to_owned())
        ));
        assert!(!s.done(
            1025,
            1020,
            "a".to_owned(),
            &Sent::Failed("HTTP 502".to_owned())
        ));
        assert!(s.done(1035, 1020, "a".to_owned(), &Sent::Refused(403)));
        // failures for half an hour, then a success: one report, saying its own minute, and the next ten minutes on; no burst of old times
        let mut s = Schedule::default();
        let late = &mut |now: i64| {
            if now < 2855 {
                Sent::Failed("HTTP 502".to_owned())
            } else {
                Sent::Ok { asked: false }
            }
        };
        let sent = run(&mut s, 1001, 3500, "a", late);
        assert_eq!(sent.last(), Some(&(3420, 3420)), "{sent:?}");
        let after: Vec<_> = sent.iter().filter(|(now, _)| *now >= 2855).collect();
        assert_eq!(after, [&(2855, 2820), &(3420, 3420)]);
        assert!(
            sent.iter()
                .all(|(now, at)| at % 60 == 0 && at <= now && now - at < 60),
            "{sent:?}"
        );
        // a change that goes back before its minute: no report for it
        let mut s = Schedule::default();
        assert_eq!(run(&mut s, 1001, 1021, "a", ok), [(1020, 1020)]);
        assert_eq!(run(&mut s, 1030, 1031, "b", ok), []);
        assert_eq!(run(&mut s, 1031, 1100, "a", ok), []);
        // a failure that may have reached the server (a 5xx, a timeout): the retry goes even when the change went back
        let mut s = Schedule::default();
        assert_eq!(run(&mut s, 1001, 1021, "a", ok), [(1020, 1020)]);
        assert_eq!(s.tick(1030, "b"), None);
        assert_eq!(s.tick(1080, "b"), Some(1080));
        s.done(
            1080,
            1080,
            "b".to_owned(),
            &Sent::Failed("curl exit 28".to_owned()),
        );
        assert_eq!(s.tick(1082, "a"), None, "back to a, before the retry");
        assert_eq!(
            s.tick(1085, "a"),
            Some(1080),
            "a goes: the server may hold b"
        );
        // but one the server asked for still goes
        let mut s = Schedule::default();
        let mut asked = true;
        let ask = &mut |_| {
            let a = asked;
            asked = false;
            Sent::Ok { asked: a }
        };
        assert_eq!(
            run(&mut s, 1001, 1100, "a", ask),
            [(1020, 1020), (1080, 1080)]
        );
    }

    #[test]
    fn when_the_report_goes() {
        // the first at the next minute boundary
        assert_eq!(due(1000, None, false, false), 1020);
        // a last report off a boundary: the next ones still on one
        assert_eq!(due(1030, Some(1021), true, false), 1140);
        assert_eq!(due(1030, Some(1021), false, false), 1680);
        // a change at 10:00:30 goes at 10:01:00; right after a report, not within its minute
        assert_eq!(due(630, Some(600), true, false), 660);
        assert_eq!(due(660, Some(660), true, false), 720);
        // asked: the same rule
        assert_eq!(due(665, Some(660), false, true), 720);
        // quiet: ten minutes after the last
        assert_eq!(due(700, Some(660), false, false), 1260);
        assert_eq!(
            (backoff(0), backoff(1), backoff(6), backoff(30)),
            (5, 10, 320, 600)
        );
    }

    #[test]
    fn curl_gets_the_token_and_the_body_on_its_stdin_only() {
        let body = r#"{"v":1,"host":"a\"b\\c"}"#;
        let c = curl_config(
            "https://inbox.example.org",
            "/v1/report",
            "t0k.en-_~+/=",
            Some(body),
        );
        assert_eq!(
            c,
            "url = \"https://inbox.example.org/v1/report\"\nheader = \"Authorization: Bearer t0k.en-_~+/=\"\nheader = \"Content-Type: application/json\"\ndata-binary = \"{\\\"v\\\":1,\\\"host\\\":\\\"a\\\\\\\"b\\\\\\\\c\\\"}\"\n"
        );
        assert_eq!(&CURL_ARGS[..4], ["-q", "--proto", "=https", "--globoff"]);
        // call() puts each call's limits at these places
        assert_eq!(
            (CURL_ARGS[4], CURL_ARGS[6]),
            ("--max-time", "--max-filesize")
        );
        assert!(
            !CURL_ARGS
                .iter()
                .any(|a| a.contains("Bearer") || *a == "-L" || *a == "-k")
        );
        let (d, _) = rids("inbox-token");
        std::fs::create_dir_all(d.path()).expect("mkdir");
        let f = d.path().join("token");
        for (text, ok) in [
            ("abc\n", true),
            ("abc", true),
            ("a b", false),
            ("a\"b", false),
            ("", false),
            ("a\nb", false),
        ] {
            std::fs::write(&f, text).expect("write");
            assert_eq!(token(&f).is_some(), ok, "{text:?}");
        }
        assert_eq!(token(&d.path().join("none")), None);
    }

    /// A 2xx is an answer only when curl ended well: a body cut off (exit 18) or cut by the time limit (28) is a failure, whatever the
    /// status line says.
    #[test]
    fn a_cut_off_answer_is_no_answer() {
        use std::os::unix::process::ExitStatusExt as _;
        let exit = |n: i32| std::process::ExitStatus::from_raw(n << 8);
        assert!(matches!(answer(b"{\"v\":1}\n200", exit(0)), Answer::Ok(b) if b == b"{\"v\":1}"));
        for n in [18, 28] {
            assert!(
                matches!(answer(b"{\"v\":\n200", exit(n)), Answer::Failed(_)),
                "{n}"
            );
        }
        assert!(matches!(answer(b"\n401", exit(0)), Answer::Refused(401)));
        assert!(matches!(answer(b"\n409", exit(0)), Answer::Status(409)));
        assert!(matches!(answer(b"\n503", exit(0)), Answer::Failed(_)));
        assert!(matches!(answer(b"", exit(6)), Answer::Failed(_)));
    }

    #[test]
    fn low_orders_are_not_counted_and_a_toast_comes_once_a_minute() {
        let waiting = |id: &str, notify| crate::Waiting {
            id: id.to_owned(),
            act: "leave",
            session: None,
            conversation: None,
            project: None,
            text: "".into(),
            notify,
            origin: "own",
            materials: Vec::new(),
            created_at: 0,
            expires_at: 1,
        };
        let m = marked(vec![
            waiting("l", "low"),
            waiting("n", "normal"),
            waiting("a", "high"),
        ]);
        let ids: Vec<(&str, bool)> = m.iter().map(|o| (o.id.as_str(), o.high)).collect();
        assert_eq!(ids, [("n", false), ("a", true)]);
        let mut t = OrderToasts::default();
        let due = |t: &mut OrderToasts, now, m: &[Marked]| {
            t.due(now, 0, || true, m).map(|o| o.id.clone())
        };
        assert_eq!(due(&mut t, 1000, &m), Some("a".to_owned()));
        assert_eq!(due(&mut t, 90_000, &m), None, "told already");
        let two = marked(vec![waiting("a", "high"), waiting("b", "high")]);
        assert_eq!(due(&mut t, 90_000, &two), Some("b".to_owned()));
        let three = marked(vec![waiting("b", "high"), waiting("c", "high")]);
        assert_eq!(due(&mut t, 149_999, &three), None, "within the minute");
        assert_eq!(due(&mut t, 500_000, &three), None, "not later either");
        let four = marked(vec![waiting("d", "high")]);
        assert_eq!(due(&mut t, 500_000, &four), Some("d".to_owned()));
    }

    /// With no client to show it an order is not told, and no minute starts: the client that comes gets it.
    #[test]
    fn a_toast_waits_for_a_client() {
        let m = [mark("a", 100)];
        let mut t = OrderToasts::default();
        assert_eq!(t.due(1000, 1, || false, &m), None);
        assert_eq!(
            t.due(2000, 2, || true, &m).map(|o| o.id.as_str()),
            Some("a")
        );
    }

    /// A list that is empty for one read does not make a told order new; an expired one is forgotten.
    #[test]
    fn a_told_order_is_kept_until_it_expires() {
        let m = [mark("a", 100)];
        let mut t = OrderToasts::default();
        assert!(t.due(1000, 1, || true, &m).is_some());
        assert_eq!(t.due(70_000, 70, || true, &[]), None);
        assert_eq!(t.due(71_000, 71, || true, &m), None, "told already");
        assert_eq!(t.due(140_000, 100, || true, &[]), None);
        assert!(t.told.is_empty(), "{:?}", t.told);
    }

    /// A pipe or an overgrown file in the rid file's place: an error at once, never a wait for a writer.
    #[test]
    fn the_rid_file_is_a_plain_file_of_a_limited_size() {
        let (d, _) = rids("inbox-rids-odd");
        std::fs::create_dir_all(d.path()).expect("dir");
        let pipe = d.path().join("pipe");
        let made = std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .expect("mkfifo");
        assert!(made.success());
        let (send, got) = std::sync::mpsc::channel();
        std::thread::spawn(move || send.send(Rids::load(pipe).is_err()));
        assert_eq!(got.recv_timeout(Duration::from_secs(10)), Ok(true));
        let big = d.path().join("big");
        std::fs::write(&big, vec![b'\n'; RIDS_MOST as usize + 1]).expect("write");
        assert!(Rids::load(big).is_err());
    }

    #[test]
    fn an_expired_order_is_not_counted_with_no_new_read() {
        let orders = vec![mark("a", 100), mark("b", 160)];
        let (now, next) = live(orders.clone(), 99);
        assert_eq!((now.len(), next), (2, Some(Duration::from_secs(1))));
        let (now, next) = live(orders.clone(), 100);
        assert_eq!((now.len(), next), (1, Some(Duration::from_secs(60))));
        assert_eq!(live(orders, 160), (Vec::new(), None));
    }

    fn mark(id: &str, expires_at: u64) -> Marked {
        Marked {
            id: id.to_owned(),
            high: true,
            act: "leave",
            project: None,
            conversation: None,
            expires_at,
        }
    }
}
