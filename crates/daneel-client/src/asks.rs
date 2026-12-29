//! The ask inbox: every pane of every polled machine that asks (an agent at a permission prompt or a question), from when it was first seen
//! asking until a poll shows it no longer does: answered, ended, gone, or its terminal server is another one. Kept by the client service across its
//! restarts (`asks` in the state folder), read by `daneel asks` and `daneel wait` over the service's socket.
//!
//! It only reads the polls' answers. Nothing here answers or types into any pane, nor starts a program: an ask is answered by the person,
//! or later by a rule the person wrote (tests/guards.rs `the_ask_inbox_only_watches` holds this file to it). A review (`daneel review`, from
//! the pane of the conversation `asks.reviewer` names) is a note kept on an open ask, in this inbox's memory and file, and shown beside it:
//! it goes to no pane, and ends with its ask. A private ask (private.rs: its pane's group is one of asks.private_groups, or a mark covers it) is
//! left out of what the reviewer, or a caller that cannot say which pane it is, gets: only how many; it takes no review, and the log never
//! names its host or pane.

use daneel_core::state::{AgentState, Block, believe};
use daneel_json::Value;
use daneel_proto::{Pane, Reply};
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
/// A review is at most this many characters (`daneel review`).
pub const REVIEW_MOST: usize = 200;
/// An agent's question as shown, at most (the agent cuts it there, daneel_proto again).
pub const QUESTION_MOST: usize = 120;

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
    /// The reviewer's note on it (`review_refused` passed it), empty for none; the last one kept wins. In the file with the ask, so a restart
    /// keeps it; never in the log.
    pub(crate) review: String,
    /// The pane's window and its group (`@daneel_group`, empty for none) as the last poll had them; `None`: not known (the file brought it back
    /// and its host has not answered since, or an agent that does not say the group). Not kept in the file: what is not known is private when
    /// it could be (private.rs `group_private`, `Marks::has_window`).
    pub(crate) window: Option<u32>,
    pub(crate) group: Option<String>,
    /// Its id in a withheld caller's view (`Inbox::wire`): given from `next_view` when it is first seen public, so that the private asks leave
    /// no gap there. In the file, with the review's field before it (empty for none).
    pub(crate) view: Option<u64>,
}

/// What a poll changed, for the log: no name of anything in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// `private`: the log then names neither host nor pane.
    Opened {
        pane: u32,
        kind: &'static str,
        private: bool,
    },
    /// `why`: `left` (the pane is there and no longer asks), `gone` (no such pane), `server` (another terminal server, or none).
    Closed {
        pane: u32,
        why: &'static str,
        open_s: i64,
        private: bool,
    },
    /// The reviewer kept a review on it: the log says host and pane, never the text.
    Reviewed { pane: u32 },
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
    /// asks.private_groups, and the person's marks (private.rs), which this inbox keeps under its lock and writes to their own file.
    groups: Vec<String>,
    pub(crate) marks: crate::private::Marks,
    /// How many hosts this service polls (`load`'s).
    hosts: usize,
    /// The view's next id (`Ask::view`); in the file's `view` line.
    next_view: u64,
}

/// Whether an ask is private: a mark names its conversation or its window, or its group is one of `groups`.
fn is_private(groups: &[String], marks: &crate::private::Marks, a: &Ask) -> bool {
    marks.has_conversation(a.agent, &a.conversation)
        || crate::private::group_private(groups, a.group.as_deref())
        || marks.has_window(&a.host, a.server, a.window)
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

/// Why a review's text is refused, for the person; `None`: it is kept as it is. 1 to REVIEW_MOST characters, not blank, and the text rule of
/// docs/inbox.md's order titles (`order::text_rule`): no control character (newline and tab too), no C1 control, no line or paragraph
/// separator, no format character (bidirectional, zero-width, tags) and no variation selector but U+FE0F; then no space at either end, no
/// space but U+0020 and never two in a row, and no filler that draws as nothing (`blank_filler`): what is drawn is what was meant. Refused,
/// never cleaned: a text changed here is not the one meant.
pub fn review_refused(text: &str) -> Option<&'static str> {
    if text.trim().is_empty() {
        return Some("the review is empty");
    }
    if text.chars().count() > REVIEW_MOST {
        return Some("the review is longer than 200 characters");
    }
    if !daneel_proto::order::text_rule(text, true) {
        return Some(
            "the review holds a control, format or invisible character (newline and tab too): it is refused, never cleaned",
        );
    }
    if text.starts_with(char::is_whitespace) || text.ends_with(char::is_whitespace) {
        return Some("the review begins or ends with a space");
    }
    if text.contains("  ") || text.chars().any(|c| c.is_whitespace() && c != ' ') {
        return Some("the review has two spaces in a row, or a space other than U+0020");
    }
    if text.chars().any(blank_filler) {
        return Some("the review holds a character that draws as nothing (a filler)");
    }
    None
}

/// An agent's question as the panel and `daneel asks` show it: the wire cleaned it already (daneel_proto), and here again, since the
/// service's answer is a second door: what docs/inbox.md's title rule refuses (`order::text_rule`: controls, bidirectional and zero-width
/// format characters, variation selectors) and the fillers that draw as nothing become U+FFFD, any other blank a space; blanks at its ends
/// dropped, at most QUESTION_MOST characters. Cleaned, not refused as a review is: it is the agent's text, and a part of it still says what it
/// asks. Format text (`#[fg=red]`, `#{pid}`) is only text: nothing here goes into a format string. `None`: nothing left.
pub fn question_shown(s: &str) -> Option<String> {
    let mut out = String::with_capacity(s.len().min(4 * QUESTION_MOST));
    for c in s.trim().chars().take(QUESTION_MOST) {
        out.push(if c.is_whitespace() {
            ' '
        } else if daneel_proto::order::text_rule(c.encode_utf8(&mut [0; 4]), true)
            && !blank_filler(c)
        {
            c
        } else {
            '\u{fffd}'
        });
    }
    out.truncate(out.trim_end().len());
    (!out.is_empty()).then_some(out)
}

/// The default-ignorable fillers that draw as nothing and are no format character (so `text_rule` passes them): the combining grapheme
/// joiner, the Hangul fillers and the Khmer inherent vowels (audit).
fn blank_filler(c: char) -> bool {
    matches!(
        c,
        '\u{34f}' | '\u{115f}' | '\u{1160}' | '\u{3164}' | '\u{ffa0}' | '\u{17b4}' | '\u{17b5}'
    )
}

/// The caller of `daneel review` from its environment: the terminal server's pid in `$TMUX` (`SOCKET,PID,SESSION`; the socket may hold
/// commas, the last two fields are numbers) and the pane in `$TMUX_PANE` (`%N`). `None` when either is missing or not of that form.
pub fn caller_from(server_var: Option<&str>, pane_var: Option<&str>) -> Option<(u32, u32)> {
    let mut f = server_var?.rsplitn(3, ',');
    let (_, pid, Some(_)) = (f.next()?, f.next()?, f.next()) else {
        return None;
    };
    let pane = pane_var?.strip_prefix('%')?.parse().ok()?;
    Some((pid.parse().ok()?, pane))
}

/// Why the caller may not review, as the socket's word: `unset` (no `asks.reviewer`), `unknown` (no caller, no answer of this machine yet,
/// another terminal server, or no such pane in it), `other` (the pane carries another conversation, or none), `twice` (another pane carries
/// the reviewer's conversation too: a process that drives the terminal server could have copied the id, so none of them reviews until one is
/// gone; the audit of the peer check); `None`: it is the reviewer's
/// pane. Checked against `here`, the service's latest answer of this machine. By itself a label: it trusts `$TMUX` and `$TMUX_PANE`; the
/// service then requires the pane to be an ancestor of the asking process, by the socket's peer pid (service.rs `asked_from_pane`). A process
/// of this user can still set a pane's conversation option, and one that runs in the reviewer's pane is the reviewer's. The hard limit does not
/// rest on either: a review reaches no pane.
#[cfg(test)]
pub(crate) fn not_reviewer(
    reviewer: Option<&str>,
    here: Option<&Reply>,
    caller: Option<(u32, u32)>,
) -> Option<&'static str> {
    not_reviewer_by(reviewer, None, here, caller)
}

/// `not_reviewer`, with the reviewer's whole conversation where asks.reviewer names a role (`holder`): a pane carries it as a role's
/// holder is found (`Conv::holds`: OpenCode's id wins), never by an id a pane keeps beside another conversation (short look: a stale
/// `@claude_session` under OpenCode).
pub(crate) fn not_reviewer_by(
    reviewer: Option<&str>,
    holder: Option<&crate::roles::Conv>,
    here: Option<&Reply>,
    caller: Option<(u32, u32)>,
) -> Option<&'static str> {
    let Some(reviewer) = reviewer else {
        return Some("unset");
    };
    let (Some((pid, pane)), Some(r)) = (caller, here) else {
        return Some("unknown");
    };
    if r.server.as_ref().map(|s| s.pid) != Some(pid) {
        return Some("unknown");
    }
    let Some(p) = r.panes.iter().find(|p| p.pane_id == pane) else {
        return Some("unknown");
    };
    let carries = |q: &Pane| match holder {
        Some(h) => h.holds(q),
        None => q.claude_session == reviewer || q.opencode_session == reviewer,
    };
    if !carries(p) {
        return Some("other");
    }
    // by pane id: a window linked into a second session (a view's `_dnl_N`) lists its panes twice
    if r.panes.iter().any(|q| q.pane_id != pane && carries(q)) {
        return Some("twice");
    }
    None
}

/// Whether the caller reviews its own pane: `target` is the reviewed pane when it is this machine's.
pub(crate) fn reviews_itself(target: Option<u32>, caller: Option<(u32, u32)>) -> bool {
    target.is_some() && caller.map(|c| c.1) == target
}

/// A review as the panel's rows get it: host, server, pane, text.
pub(crate) type Reviewed = (String, (u32, u64), u32, String);

/// The panel's answer: a pane of an open ask that has a review gets `review`, its text. `server_of`: each host's server in the answers the
/// rows were made of (a pane number is only that server's).
pub(crate) fn on_rows(
    wire: &mut Value,
    reviews: &[Reviewed],
    server_of: impl Fn(&str) -> Option<(u32, u64)>,
) {
    if reviews.is_empty() {
        return;
    }
    let Value::Object(o) = wire else {
        return;
    };
    let Some((_, Value::Array(all))) = o.iter_mut().find(|(k, _)| k == "hosts") else {
        return;
    };
    for h in all {
        let Some(name) = h.get("host").and_then(Value::as_str) else {
            continue;
        };
        let server = server_of(name);
        let mine: Vec<&Reviewed> = reviews
            .iter()
            .filter(|r| r.0 == name && Some(r.1) == server)
            .collect();
        if mine.is_empty() {
            continue;
        }
        let Value::Object(fields) = h else {
            continue;
        };
        let Some((_, Value::Array(panes))) = fields.iter_mut().find(|(k, _)| k == "panes") else {
            continue;
        };
        for p in panes {
            let id = p.get("pane_id").and_then(Value::as_i64);
            if let (Some(r), Value::Object(f)) =
                (mine.iter().find(|r| Some(i64::from(r.2)) == id), p)
                && !f.iter().any(|(k, _)| k == "review")
            {
                f.push(("review".to_owned(), Value::from(r.3.as_str())));
            }
        }
    }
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
            groups: Vec::new(),
            marks: crate::private::Marks::default(),
            hosts: hosts.len(),
            next_view: 1,
        };
        if let Some(text) = inbox.file.as_deref().and_then(read_small) {
            inbox.parse(&text, hosts);
        }
        inbox
    }

    /// With asks.private_groups and the marks' file.
    pub(crate) fn with_private(mut self, groups: Vec<String>, marks: Option<PathBuf>) -> Self {
        self.groups = groups;
        self.marks = crate::private::Marks::load(marks);
        self.assign_views();
        self
    }

    /// Whether the open ask of `host` on `pane` is private.
    #[cfg(test)]
    pub(crate) fn private_on(&self, host: &str, pane: u32) -> bool {
        self.open
            .iter()
            .any(|a| a.host == host && a.pane == pane && is_private(&self.groups, &self.marks, a))
    }

    /// Each open ask that is public and has no view id gets the next one, oldest first. Whether any did (the file is then written again).
    pub(crate) fn assign_views(&mut self) -> bool {
        let mut changed = false;
        for a in &mut self.open {
            if a.view.is_none() && !is_private(&self.groups, &self.marks, a) {
                a.view = Some(self.next_view);
                self.next_view += 1;
                changed = true;
            }
        }
        changed
    }

    /// What keeps a pane private now, to judge panes by under the hosts' locks (`private::Privacy`).
    pub(crate) fn privacy(&self) -> crate::private::Privacy {
        crate::private::Privacy::of(&self.groups, &self.marks)
    }

    /// Whether a pane of `host` with that group is private by asks.private_groups.
    pub(crate) fn group_private(&self, group: Option<&str>) -> bool {
        crate::private::group_private(&self.groups, group)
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
        // the view's next id: a line of two fields, which a service of before passes over as an ask it cannot read
        let mut lines = lines.peekable();
        let mut next_view = lines
            .next_if(|l| l.starts_with("view\t"))
            .and_then(|l| l["view\t".len()..].parse::<u64>().ok())
            .filter(|n| *n <= ID_MOST)
            .unwrap_or(1);
        // MAX_PANES a host at most: what is past it is not this service's file, and the duplicate scan below stays bounded
        for l in lines.take(daneel_proto::MAX_PANES.saturating_mul(hosts.len())) {
            let f: Vec<&str> = l.split('\t').collect();
            // a review only on a line that has one; eleven: the review's field (empty for none) and the view id, which a service of before reads
            // as an ask without a review
            let (f, review, view) = match f.len() {
                9 => (&f[..9], "", None),
                10 => (&f[..9], f[9], None),
                11 => (
                    &f[..9],
                    f[9],
                    f[10].parse::<u64>().ok().filter(|v| *v < ID_MOST),
                ),
                _ => continue,
            };
            if let Some(v) = view {
                next_view = next_view.max(v + 1);
            }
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
                // one that does not pass the rule is not kept: the ask is
                review: if review_refused(review).is_none() {
                    review.to_owned()
                } else {
                    String::new()
                },
                window: None,
                group: None,
                view,
            });
        }
        self.next_view = next_view;
        self.open.sort_by_key(|a| (a.since, a.id));
    }

    fn text(&self) -> String {
        let mut s = format!("{HEADER} {}\nview\t{}\n", self.next, self.next_view);
        for a in &self.open {
            s.push_str(&format!(
                "{}\t{}\t{}-{}\t{}\t{}\t{}\t{}\t{}\t{}",
                a.id,
                a.host,
                a.server.0,
                a.server.1,
                a.pane,
                a.kind,
                a.since,
                u8::from(a.seen),
                a.agent,
                a.conversation,
            ));
            // only with a review: a line of nine fields is what a service of before reads, so a rollback keeps its asks that have no review (a reviewed one comes back at the next poll with a new id). The review holds no
            // tab or newline (review_refused): the line stays whole
            if !a.review.is_empty() || a.view.is_some() {
                s.push('\t');
                s.push_str(&a.review);
            }
            if let Some(v) = a.view {
                s.push('\t');
                s.push_str(&v.to_string());
            }
            s.push('\n');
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
        // (pane, kind, agent, conversation, shown, window, group): a window linked into two sessions lists its panes twice
        #[allow(clippy::type_complexity, reason = "one poll's list, read below")]
        let mut asking: Vec<(
            u32,
            &'static str,
            &'static str,
            &str,
            bool,
            u32,
            Option<&str>,
        )> = Vec::new();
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
                    p.window_id,
                    p.group.as_deref(),
                ));
            }
        }
        let (groups, marks) = (&self.groups, &self.marks);
        self.open.retain_mut(|a| {
            if a.host != host {
                return true;
            }
            let why = if Some(a.server) != server {
                "server"
            } else if let Some(&(_, kind, agent, conversation, shown, window, group)) =
                asking.iter().find(|x| x.0 == a.pane)
            {
                // what decides whether it is private, as this poll has it: not in the file, so no change to write
                a.window = Some(window);
                if a.group.as_deref() != group {
                    a.group = group.map(str::to_owned);
                }
                // a review is for the prompt it was written on: another agent, conversation or kind (but `other` named better) is another
                // prompt. RACE, known and said in the docs: when the person answers prompt A and prompt B of the same kind appears within one
                // poll, they are one ask, and B shows A's review until the ask closes. Neither the window's activity nor the output count can
                // tell them apart: a Claude at a prompt redraws every second (DOUBT_AFTER), and a mark on them dropped every review at the next
                // poll (audit, 2026-12-26). The fix is a per-prompt counter that the agent's hook bumps on every ask (say `@claude_seq`), sent
                // in the poll and compared here when present: planned, not built (it needs the hook and a field of the snapshot).
                let another = a.agent != agent
                    || a.conversation != conversation
                    || (a.kind != kind && a.kind != "other");
                if !a.review.is_empty() && another {
                    a.review.clear();
                    changed = true;
                }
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
                private: is_private(groups, marks, a),
            });
            changed = true;
            false
        });
        if let Some(server) = server {
            for (pane, kind, agent, conversation, shown, window, group) in asking {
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
                    review: String::new(),
                    window: Some(window),
                    group: group.map(str::to_owned),
                    view: None,
                });
                self.next += 1;
                let private = self
                    .open
                    .last()
                    .is_some_and(|a| is_private(&self.groups, &self.marks, a));
                events.push(Event::Opened {
                    pane,
                    kind,
                    private,
                });
                changed = true;
            }
        }
        // the marks this answer ends, after the closes above, so that an ask closing with its window or its server is still logged as private:
        // the window marks of another server (a partial answer names its server too), and a marked window a whole answer lacks
        self.marks.server_seen(host, server);
        if let (Some(server), false) = (server, partial) {
            self.marks.windows_seen(host, server, panes);
        }
        // the conversations it shows are seen; marks of those no poll has shown for long end, only once every host has answered in this run:
        // after a long stop, the first host's poll must not end what another shows
        self.marks.seen(panes, now);
        if self.answered.len() >= self.hosts {
            self.marks.expire(now);
        }
        changed |= self.assign_views();
        (events, changed)
    }

    /// The reviewer's review of `host`'s open ask on `pane` (the newest, should a file have brought two), checked by `review_refused` before:
    /// kept on it, the last one wins. `None`: no such open ask, or a private one (refused as none, so that the refusal says nothing).
    pub(crate) fn review(&mut self, host: &str, pane: u32, text: &str) -> Option<Event> {
        let (groups, marks) = (&self.groups, &self.marks);
        let a = self
            .open
            .iter_mut()
            .filter(|a| a.host == host && a.pane == pane)
            .max_by_key(|a| a.id)
            .filter(|a| !is_private(groups, marks, a))?;
        a.review = text.to_owned();
        Some(Event::Reviewed { pane })
    }

    /// The open asks that have a review, for the panel's rows.
    pub(crate) fn reviews(&self) -> Vec<Reviewed> {
        self.open
            .iter()
            .filter(|a| !a.review.is_empty())
            .map(|a| (a.host.clone(), a.server, a.pane, a.review.clone()))
            .collect()
    }

    /// How long ago `host` last answered (a poll, or one that found no terminal server), by the boot clock (`boot`: `since_boot()` now); none
    /// since this service started.
    pub(crate) fn answered(&self, host: &str, boot: Duration) -> Option<Duration> {
        self.answered
            .iter()
            .find(|(h, _)| h == host)
            .map(|(_, at)| boot.saturating_sub(*at))
    }

    /// The socket's answer: `{"asks":[…],"next":N,"private":N}`, oldest first. An ask is stale when its host has not answered since this service
    /// started, or not within `stale_after` by the boot clock (`boot`: `since_boot()` now, which counts a suspend). `withhold`: the private
    /// asks are left out, and `private` counts them; else it is 0.
    #[cfg(test)]
    pub(crate) fn wire(&self, stale_after: Duration, boot: Duration, withhold: bool) -> String {
        self.wire_with(stale_after, boot, withhold, &[])
    }

    /// As `wire`, each ask with `question`: its pane's question as the host's last answer has it (`questions`, by host, server and pane: the
    /// asker's panel.ask_text, collected by the service only then), null for none. The inbox never keeps one: not in its file, not in an Ask.
    pub(crate) fn wire_with(
        &self,
        stale_after: Duration,
        boot: Duration,
        withhold: bool,
        questions: &[Reviewed],
    ) -> String {
        let mut private = 0;
        let asks: Vec<Value> = self
            .open
            .iter()
            .filter(|a| {
                let out = withhold && is_private(&self.groups, &self.marks, a);
                private += i64::from(out);
                // a public ask always has its view id (assign_views after every change); one without is left out of the view rather than shown
                // with the inbox's own id
                !out && !(withhold && a.view.is_none())
            })
            .map(|a| {
                let since = self.answered(&a.host, boot);
                let doubted = a
                    .out
                    .is_some_and(|(_, moved, read)| read.saturating_sub(moved) >= DOUBT_AFTER);
                // a withheld caller's ids count only what it may see
                let id = if withhold {
                    a.view.unwrap_or(a.id)
                } else {
                    a.id
                };
                let question = questions
                    .iter()
                    .find(|q| q.0 == a.host && q.1 == a.server && q.2 == a.pane)
                    .map(|q| q.3.as_str());
                ask_value(
                    a,
                    id,
                    since,
                    since.is_none_or(|e| e > stale_after),
                    doubted,
                    question,
                )
            })
            .collect();
        let mut s = Value::object([
            ("asks", Value::from(asks)),
            (
                "next",
                Value::Int(if withhold { self.next_view } else { self.next } as i64),
            ),
            ("private", Value::Int(private)),
            ("withheld", Value::Bool(withhold)),
        ])
        .to_string();
        s.push('\n');
        s
    }
}

fn ask_value(
    a: &Ask,
    id: u64,
    answered: Option<Duration>,
    stale: bool,
    doubted: bool,
    question: Option<&str>,
) -> Value {
    Value::object([
        ("id", Value::Int(id as i64)),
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
        (
            "review",
            if a.review.is_empty() {
                Value::Null
            } else {
                Value::from(a.review.as_str())
            },
        ),
        ("question", question.map_or(Value::Null, Value::from)),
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
    /// The reviewer's note on it (`daneel review`), not the agent's words; checked by `review_refused` again as it comes.
    pub review: Option<String>,
    /// Its agent's question, `question_shown` again as it comes; none unless the asker's panel.ask_text is on (`service::asks_now`).
    pub question: Option<String>,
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
            ("review", opt(&self.review)),
            ("question", opt(&self.question)),
        ])
    }

    /// One line: host, server, pane (what `daneel open` and `daneel snooze` take), kind, age, seen or unseen, fresh or stale, doubted or -;
    /// then, when it has one, `review:` and the review; last, when it has one, `question:` and its agent's question, to the end of the line:
    /// the fixed words keep their places for a script, and the agent's text, which may hold ` review: `, never stands where a review would.
    pub fn line(&self, now: i64) -> String {
        format!(
            "{} {} {} {} {} {} {} {}{}{}{}{}\n",
            self.host,
            self.server,
            self.pane,
            self.kind,
            age(now.saturating_sub(self.since).max(0)),
            if self.seen { "seen" } else { "unseen" },
            if self.stale { "stale" } else { "fresh" },
            if self.doubted { "doubted" } else { "-" },
            if self.review.is_some() {
                " review: "
            } else {
                ""
            },
            self.review.as_deref().unwrap_or(""),
            if self.question.is_some() {
                " question: "
            } else {
                ""
            },
            self.question.as_deref().unwrap_or("")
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

/// What the service gave `daneel asks`: the open asks it shows, the id its next one gets, and how many private ones it left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub asks: Vec<Listed>,
    pub next: u64,
    pub private: u64,
    /// The answer is a withheld caller's view: its ids and next are that view's (`wait` does not compare them with the full ones).
    pub withheld: bool,
}

/// Whether the service's answer is a withheld caller's view (false from a service that does not say).
pub(crate) fn withheld_of(v: &Value) -> bool {
    v.get("withheld").and_then(Value::as_bool).unwrap_or(false)
}

/// How many private asks the service's answer left out (0 from a service that does not say).
pub(crate) fn private_of(v: &Value) -> u64 {
    v.get("private")
        .and_then(Value::as_i64)
        .and_then(|n| u64::try_from(n).ok())
        .unwrap_or(0)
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
            review: text("review").filter(|r| review_refused(r).is_none()),
            question: a
                .get("question")
                .and_then(Value::as_str)
                .and_then(question_shown),
        });
    }
    Some((out, next))
}

/// How often `daneel wait` asks the service again; see `wait`.
pub const WAIT_STEP: Duration = Duration::from_millis(500);
/// How long `daneel wait` goes on through a service that stopped answering after it had (a restart takes about a second).
pub(crate) const WAIT_GAP: Duration = Duration::from_secs(10);

/// `daneel wait asks`: the oldest open ask (with `new`, of those that opened after the call began), once there is one. It re-asks the
/// service every WAIT_STEP: the service's socket answers one peer at a time, so a request held open until an ask came would hold up every
/// other one (`ls`, the bar's `status`). Measured 2026-12-26 on a 16-thread laptop at load 9 to 15, a lab service with two hosts: its CPU over
/// 20 s was 8 ticks of 10 ms idle and 10 with a `wait` re-asking (40 re-asks: at most 0.5 ms each, the tick's resolution); the waiting
/// process used under one tick in 20 s; a whole `daneel asks` process, start to end, 8 ms. `--timeout 1`, `3`, `5` ended after 1.008 s,
/// 3.007 s, 5.010 s. `asks_now` is the service's answer.
/// `asks_now` also says whether the answer is a withheld caller's view (its own ids, `Inbox::wire`): when that changes during a wait (the
/// caller's pane got placed, or the service restarted with another setting), `--new` takes that answer's next as its start, since ids of the
/// two spaces cannot be compared, and of that answer returns only an ask that opened since the wait began (by `since`, unix seconds).
pub fn wait(
    asks_now: impl Fn() -> Result<(Vec<Listed>, u64, bool), daneel_core::Error>,
    new: bool,
    timeout: Option<Duration>,
) -> Result<Listed, daneel_core::Error> {
    use daneel_core::{Code, Error};
    let start = Instant::now();
    // unix seconds, as an ask's `since`: what opened since the wait began is new in either space
    let began = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let (first, next, mut space) = asks_now()?;
    let mut from = if new { next } else { 0 };
    let mut list = first;
    let mut failing: Option<Instant> = None;
    // the id space changed during the wait: an ask that opened since it began is new whatever its id (one stale at the switch is below the
    // new start, and was never taken once its host showed it again: hunt)
    let mut switched = false;
    loop {
        // a stale or doubted ask may be over already: what comes is one its host still shows, and that still draws
        if let Some(a) = list
            .iter()
            .find(|a| (a.id >= from || switched && a.since >= began) && !a.stale && !a.doubted)
        {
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
            Ok((l, next, now_space)) => {
                failing = None;
                if new && now_space != space {
                    space = now_space;
                    from = next;
                    switched = true;
                    // its ids say nothing against the old space's: only an ask that opened since the wait began is new
                    if let Some(a) = l
                        .iter()
                        .find(|a| a.since >= began && !a.stale && !a.doubted)
                    {
                        return Ok(a.clone());
                    }
                    list.clear();
                    continue;
                }
                space = now_space;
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
pub(crate) fn write_whole(file: &Path, text: &str) -> std::io::Result<()> {
    let dir = file.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    // by the file's own name: the inbox and the marks (private.rs) may be written at once
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(std::io::ErrorKind::InvalidInput)?;
    let temp = dir.join(format!(".{name}.{}", std::process::id()));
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
            question: None,
            roles: None,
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
            found: Vec::new(),
            unread: None,
            limits: None,
        }
    }

    /// The asks as the file keeps them: the window and group a poll gave are not in it.
    fn kept(open: &[Ask]) -> Vec<Ask> {
        open.iter()
            .map(|a| Ask {
                window: None,
                group: None,
                ..a.clone()
            })
            .collect()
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
                kind: "other",
                private: false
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
                open_s: 10,
                private: false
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
                open_s: 1,
                private: false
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
                    open_s: 2,
                    private: false
                },
                Event::Opened {
                    pane: 2,
                    kind: "other",
                    private: false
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
                open_s: 1,
                private: false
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
        assert_eq!(back.open(), kept(i.open()));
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
            let v = daneel_json::parse(i.wire(limit, Duration::from_secs(boot), false).trim_end())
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
                i.wire(Duration::from_secs(86400), Duration::from_secs(boot), false)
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
                i.wire(Duration::from_secs(86400), Duration::from_secs(boot), false)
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
            i.wire(Duration::from_secs(60), Duration::from_secs(100), false)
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
                "doubted",
                "review",
                "question"
            ]
        );
        assert!(from_wire(&daneel_json::parse("{}").expect("JSON")).is_none());
    }

    /// The review's text rule: each class refused (never cleaned), what is left kept as it is; 200 characters, not bytes.
    #[test]
    fn a_review_text_is_refused_by_class_and_length() {
        for ok in [
            "looks safe: it only reads",
            "zażółć 日本 thanks \u{2764}\u{fe0f}",
            "one space between words, and a hangul word 한국어",
            &"ż".repeat(REVIEW_MOST),
        ] {
            assert_eq!(review_refused(ok), None, "{ok:?}");
        }
        for (bad, class) in [
            ("", "empty"),
            ("   ", "blank"),
            ("a\u{1}b", "control"),
            ("a\nb", "newline"),
            ("a\tb", "tab"),
            ("a\u{1b}[31mb", "escape"),
            ("a\u{7f}b", "delete"),
            ("a\u{85}b", "C1"),
            ("a\u{9b}31mb", "C1 CSI"),
            ("a\u{2028}b", "line separator"),
            ("a\u{2029}b", "paragraph separator"),
            ("a\u{202e}b", "bidi override"),
            ("a\u{2066}b", "bidi isolate"),
            ("a\u{200b}b", "zero-width space"),
            ("a\u{200d}b", "zero-width joiner"),
            ("a\u{feff}b", "byte-order mark"),
            ("a\u{ad}b", "soft hyphen"),
            ("a\u{e0041}b", "tag"),
            ("a\u{fe0e}b", "variation selector"),
            ("a\u{e0100}b", "supplementary variation selector"),
            ("a\u{180b}b", "Mongolian variation selector"),
            (" fine", "leading space"),
            ("fine ", "trailing space"),
            ("\u{3000}fine", "leading ideographic space"),
            ("a  b", "two spaces"),
            ("a   b", "three spaces"),
            ("a\u{a0}b", "no-break space"),
            ("a\u{2003}b", "em space"),
            ("a\u{3000}b", "ideographic space"),
            ("a\u{1680}b", "ogham space"),
            ("a\u{202f}b", "narrow no-break space"),
            ("a\u{34f}b", "combining grapheme joiner"),
            ("a\u{115f}b", "Hangul choseong filler"),
            ("a\u{1160}b", "Hangul jungseong filler"),
            ("a\u{3164}b", "Hangul filler"),
            ("a\u{ffa0}b", "halfwidth Hangul filler"),
            ("a\u{17b4}b", "Khmer vowel inherent aq"),
            ("a\u{17b5}b", "Khmer vowel inherent aa"),
        ] {
            assert!(review_refused(bad).is_some(), "{class}: {bad:?}");
        }
        assert!(review_refused(&"a".repeat(REVIEW_MOST + 1)).is_some());
        assert!(review_refused(&"ż".repeat(REVIEW_MOST + 1)).is_some());
    }

    #[test]
    fn the_caller_is_read_from_its_environment() {
        assert_eq!(
            caller_from(Some("/tmp/t/default,4242,0"), Some("%7")),
            Some((4242, 7))
        );
        // a socket's path may hold commas: the last two fields are the numbers
        assert_eq!(
            caller_from(Some("/tmp/a,b/s,17,3"), Some("%0")),
            Some((17, 0))
        );
        for (server, pane) in [
            (None, Some("%7")),
            (Some("/tmp/s,1,0"), None),
            (Some("/tmp/s,1,0"), Some("7")),
            (Some("/tmp/s,1,0"), Some("%x")),
            (Some("4242,0"), Some("%7")),
            (Some("/tmp/s,pid,0"), Some("%7")),
            (Some(""), Some("%7")),
        ] {
            assert_eq!(caller_from(server, pane), None, "{server:?} {pane:?}");
        }
    }

    /// A role's holder as reviewer: by its whole conversation, as a role's holder is found (OpenCode's id wins), so a pane that still keeps the
    /// holder's Claude id beside an OpenCode conversation is not the reviewer's; the holder's own pane is.
    #[test]
    fn a_roles_reviewer_is_its_whole_conversation() {
        const R: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let holder = crate::roles::Conv::parse(&format!("c:{R}")).expect("conv");
        let mut mine = pane(3, "idle");
        mine.claude_session = R.into();
        let mut stale = pane(4, "idle");
        stale.claude_session = R.into();
        stale.opencode_session = "ses_9x".into();
        let here = reply(7, vec![mine, stale]);
        assert_eq!(
            not_reviewer_by(Some(R), Some(&holder), Some(&here), Some((7, 3))),
            None
        );
        assert_eq!(
            not_reviewer_by(Some(R), Some(&holder), Some(&here), Some((7, 4))),
            Some("other")
        );
        // by id alone the stale pane would be a second reviewer
        assert_eq!(
            not_reviewer(Some(R), Some(&here), Some((7, 3))),
            Some("twice")
        );
    }

    /// The reviewer's pane is the one of this machine's latest answer that carries the conversation; anything else is refused, with why.
    #[test]
    fn only_the_reviewers_pane_may_review() {
        const R: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let mut mine = pane(3, "idle");
        mine.claude_session = R.into();
        let mut oc = pane(4, "idle");
        oc.claude_session = String::new();
        oc.opencode_session = "ses_9x".into();
        let here = reply(7, vec![mine, oc, pane(5, "ask")]);
        assert_eq!(not_reviewer(Some(R), Some(&here), Some((7, 3))), None);
        assert_eq!(
            not_reviewer(Some("ses_9x"), Some(&here), Some((7, 4))),
            None
        );
        assert_eq!(not_reviewer(None, Some(&here), Some((7, 3))), Some("unset"));
        // another pane, with another conversation or none
        assert_eq!(
            not_reviewer(Some(R), Some(&here), Some((7, 5))),
            Some("other")
        );
        assert_eq!(
            not_reviewer(Some(R), Some(&here), Some((7, 4))),
            Some("other")
        );
        // another pane carries the reviewer's conversation too (a copy of its id): none reviews; the same pane listed twice (a linked
        // window) is one
        let mut copy = pane(6, "idle");
        copy.claude_session = R.into();
        let mut linked = pane(3, "idle");
        linked.claude_session = R.into();
        linked.session = "_dnl_1".into();
        let mut two = here.clone();
        two.panes.push(linked);
        assert_eq!(
            not_reviewer(Some(R), Some(&two), Some((7, 3))),
            None,
            "a linked window's pane is the same pane"
        );
        two.panes.push(copy);
        assert_eq!(
            not_reviewer(Some(R), Some(&two), Some((7, 3))),
            Some("twice")
        );
        assert_eq!(
            not_reviewer(Some(R), Some(&two), Some((7, 6))),
            Some("twice")
        );
        // the caller not known: no $TMUX_PANE, another terminal server, no such pane, no answer of this machine yet
        for (here, caller) in [
            (Some(&here), None),
            (Some(&here), Some((8, 3))),
            (Some(&here), Some((7, 9))),
            (None, Some((7, 3))),
        ] {
            assert_eq!(
                not_reviewer(Some(R), here, caller),
                Some("unknown"),
                "{caller:?}"
            );
        }
        let mut down = here.clone();
        down.server = None;
        assert_eq!(
            not_reviewer(Some(R), Some(&down), Some((7, 3))),
            Some("unknown")
        );
    }

    /// The reviewer never reviews its own pane: this machine's pane that is the caller's; another machine's pane of the same number is another.
    #[test]
    fn a_pane_never_reviews_itself() {
        assert!(reviews_itself(Some(3), Some((7, 3))));
        assert!(!reviews_itself(Some(4), Some((7, 3))));
        assert!(
            !reviews_itself(None, Some((7, 3))),
            "another machine's pane 3"
        );
        assert!(!reviews_itself(Some(3), None));
    }

    /// A review is for the prompt it was written on, as far as the poll can tell: another agent or conversation, or another kind (but from
    /// `other`, a wait named better) drops it. Two prompts of the same kind within one poll are not told apart (the race said at `see_panes`).
    #[test]
    fn a_review_drops_when_its_prompt_may_have_changed() {
        let reviewed = |i: &Inbox| i.open()[0].review.clone();
        let mut i = Inbox::load(None, &[]);
        i.see(
            "host-a",
            &reply(7, vec![pane(1, "blocked:permission")]),
            100,
        );
        i.review("host-a", 1, "fine");
        // the same: kept, poll after poll, and nothing to write
        for t in 101..104 {
            let (_, ch) = i.see("host-a", &reply(7, vec![pane(1, "blocked:permission")]), t);
            assert!(!ch);
            assert_eq!(reviewed(&i), "fine");
        }
        // another conversation
        let mut other = pane(1, "blocked:permission");
        other.claude_session = "c9".into();
        let (ev, ch) = i.see("host-a", &reply(7, vec![other]), 105);
        assert!(ev.is_empty() && ch);
        assert_eq!(reviewed(&i), "");
        // another agent
        i.review("host-a", 1, "fine");
        let mut oc = pane(1, "blocked:permission");
        oc.opencode_session = "c9".into();
        i.see("host-a", &reply(7, vec![oc.clone()]), 106);
        assert_eq!(reviewed(&i), "");
        // another kind: a permission, then a question
        i.review("host-a", 1, "fine");
        let mut q = oc.clone();
        q.state = "blocked:question".into();
        i.see("host-a", &reply(7, vec![q]), 107);
        assert_eq!(reviewed(&i), "");
        // but `other` named better is the same wait
        let mut j = Inbox::load(None, &[]);
        j.see("host-a", &reply(7, vec![pane(1, "ask")]), 100);
        j.review("host-a", 1, "fine");
        j.see(
            "host-a",
            &reply(7, vec![pane(1, "blocked:permission")]),
            101,
        );
        assert_eq!(reviewed(&j), "fine");
    }

    /// A Claude at a permission prompt redraws every second (Claude Code 2.1.337, DOUBT_AFTER): its window's activity and this machine's
    /// output count move at every poll, and the review stays, across a restart too. (A mark on either dropped every review of a real Claude
    /// at the next poll: audit, 2026-12-26.)
    #[test]
    fn a_review_outlives_a_pane_that_redraws_every_second() {
        let at = |activity: u64| {
            let mut p = pane(1, "blocked:permission");
            p.activity = activity;
            p
        };
        let dir = std::env::temp_dir().join(format!("daneel-asks-d-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join(FILE);
        let mut i = Inbox::load(Some(file.clone()), &["host-a"]);
        i.see("host-a", &reply(7, vec![at(100)]), 100);
        i.see_output("host-a", &[(1, 5)], Duration::from_secs(100));
        i.review("host-a", 1, "fine");
        for t in 101..110u64 {
            i.see_at(
                "host-a",
                &reply(7, vec![at(t)]),
                t as i64,
                Duration::from_secs(t),
            );
            i.see_output("host-a", &[(1, t)], Duration::from_secs(t));
            assert_eq!(i.open()[0].review, "fine", "at {t}");
        }
        i.save().expect("save");
        let mut back = Inbox::load(Some(file.clone()), &["host-a"]);
        back.see("host-a", &reply(7, vec![at(200)]), 200);
        back.see_output("host-a", &[(1, 200)], Duration::from_secs(200));
        assert_eq!(back.open()[0].review, "fine");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A review is kept on an open ask only, the last one wins, and it ends with its ask: the next ask of that pane has none.
    #[test]
    fn a_review_ends_with_its_ask() {
        let mut i = Inbox::load(None, &[]);
        i.see(
            "host-a",
            &reply(7, vec![pane(1, "ask"), pane(2, "busy")]),
            100,
        );
        assert_eq!(i.review("host-a", 2, "x"), None, "no ask on that pane");
        assert_eq!(i.review("host-b", 1, "x"), None, "another host");
        assert_eq!(
            i.review("host-a", 1, "first"),
            Some(Event::Reviewed { pane: 1 })
        );
        i.review("host-a", 1, "second");
        assert_eq!(i.open()[0].review, "second");
        assert_eq!(
            i.reviews(),
            [("host-a".to_owned(), (7, 9), 1, "second".to_owned())]
        );
        // the same ask, named better: the review stays
        i.see(
            "host-a",
            &reply(7, vec![pane(1, "blocked:permission")]),
            101,
        );
        assert_eq!(i.open()[0].review, "second");
        // answered: gone with it, and a closed ask takes none
        i.see("host-a", &reply(7, vec![pane(1, "busy")]), 102);
        assert!(i.reviews().is_empty());
        assert_eq!(i.review("host-a", 1, "late"), None);
        i.see("host-a", &reply(7, vec![pane(1, "ask")]), 103);
        assert_eq!(i.open()[0].review, "");
        let v = daneel_json::parse(
            i.wire(Duration::from_secs(60), Duration::from_secs(103), false)
                .trim_end(),
        )
        .expect("JSON");
        assert_eq!(from_wire(&v).expect("asks").0[0].review, None);
    }

    /// The review goes into the file with its ask and comes back; a line of before (nine fields) is an ask with none; a review in the file
    /// that the rule refuses is dropped, its ask kept. The wire and the line carry it, labelled.
    #[test]
    fn a_review_is_kept_in_the_file_and_shown_labelled() {
        let dir = std::env::temp_dir().join(format!("daneel-asks-r-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join(FILE);
        let mut i = Inbox::load(Some(file.clone()), &["host-a"]);
        i.see(
            "host-a",
            &reply(7, vec![pane(1, "ask"), pane(2, "ask")]),
            50,
        );
        i.review("host-a", 2, "only reads: fine \u{2764}\u{fe0f}");
        i.save().expect("save");
        // eleven fields, the review's (empty for none) and the view id: an older service reads them as asks without a review, so a rollback
        // keeps the asks and loses only their reviews; the view line it passes over
        let written = std::fs::read_to_string(&file).expect("read");
        let fields: Vec<usize> = written
            .lines()
            .skip(2)
            .map(|l| l.split('\t').count())
            .collect();
        assert_eq!(fields, [11, 11], "{written:?}");
        assert_eq!(written.lines().nth(1), Some("view\t3"), "{written:?}");
        let back = Inbox::load(Some(file.clone()), &["host-a"]);
        assert_eq!(back.open(), kept(i.open()));
        assert_eq!(back.open()[1].review, "only reads: fine \u{2764}\u{fe0f}");
        let v = daneel_json::parse(
            back.wire(Duration::from_secs(60), Duration::from_secs(50), false)
                .trim_end(),
        )
        .expect("JSON");
        let (l, _) = from_wire(&v).expect("asks");
        assert_eq!(l[0].review, None);
        assert_eq!(
            l[1].line(50),
            "host-a 7-9 2 other 0s unseen stale - review: only reads: fine \u{2764}\u{fe0f}\n"
        );
        assert_eq!(
            l[1].json(50).get("review").and_then(Value::as_str),
            Some("only reads: fine \u{2764}\u{fe0f}")
        );
        std::fs::write(
            &file,
            "daneel-asks 1 9\n2\thost-a\t7-9\t3\tpermission\t50\t0\tclaude\tc\n3\thost-a\t7-9\t4\tother\t50\t0\tclaude\tc\ta\u{202e}b\n4\thost-a\t7-9\t5\tother\t50\t0\t\t\tok\t7\n5\thost-a\t7-9\t6\tother\t50\t0\t\t\tok\t7\t8\n6\thost-a\t7-9\t7\tother\t50\t0\t\t\tkept\n",
        )
        .expect("write");
        let i = Inbox::load(Some(file.clone()), &["host-a"]);
        let got: Vec<(u32, &str)> = i
            .open()
            .iter()
            .map(|a| (a.pane, a.review.as_str()))
            .collect();
        // a refused text: the ask without its review; a line of eleven: its review and its view id; twelve fields: no line
        assert_eq!(got, [(3, ""), (4, ""), (5, "ok"), (7, "kept")]);
        assert_eq!(i.open()[2].view, Some(7));
        // a hostile review from the socket is not believed either
        let v = daneel_json::parse(
            r#"{"next":2,"asks":[{"id":1,"host":"h","server":"1-2","pane":1,"kind":"other","since":1,"seen":false,"review":"a\u001b]52;c;eA==\u0007"}]}"#,
        )
        .expect("JSON");
        assert_eq!(from_wire(&v).expect("asks").0[0].review, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An agent's question as shown: what a terminal would act on (escape, bell, bidi override, zero-width, a filler, a variation
    /// selector) is U+FFFD, a tab or a line separator a blank; format text stays text; a wide question keeps its characters (the frame
    /// measures them); blanks at the ends go; at most QUESTION_MOST characters; nothing left is none.
    #[test]
    fn a_question_is_shown_as_text() {
        assert_eq!(
            question_shown("  Allow Bash: #[fg=red]#{pid}?  ").as_deref(),
            Some("Allow Bash: #[fg=red]#{pid}?")
        );
        let hostile = question_shown(
            "a\u{1b}[31mb\u{7}c\u{202e}d\u{200b}e\u{3164}f\u{fe00}g\th\u{2028}i\u{9b}j",
        )
        .expect("text");
        assert_eq!(
            hostile,
            "a\u{fffd}[31mb\u{fffd}c\u{fffd}d\u{fffd}e\u{fffd}f\u{fffd}g h i\u{fffd}j"
        );
        assert!(!hostile.chars().any(char::is_control), "{hostile:?}");
        assert_eq!(
            question_shown(
                "\u{8a31}\u{53ef}\u{3057}\u{307e}\u{3059}\u{304b}\u{ff1f} \u{2764}\u{fe0f}"
            )
            .as_deref(),
            Some("\u{8a31}\u{53ef}\u{3057}\u{307e}\u{3059}\u{304b}\u{ff1f} \u{2764}\u{fe0f}")
        );
        let long = question_shown(&"x".repeat(300)).expect("text");
        assert_eq!(long.chars().count(), QUESTION_MOST);
        assert_eq!(question_shown(" \t "), None);
        assert_eq!(question_shown(""), None);
    }

    /// The plain line: the question last, to the end of the line, after a review, so that an agent's question holding ` review: ` never stands
    /// where the reviewer's note does: the line's first ` review: ` is the real review, and what follows ` question: ` after it is the agent's.
    #[test]
    fn the_question_comes_last_after_the_review() {
        let mut i = Inbox::load(None, &[]);
        i.see("host-a", &reply(7, vec![pane(1, "ask")]), 50);
        i.review("host-a", 1, "needs a look");
        let q = [(
            "host-a".to_owned(),
            (7, 9),
            1,
            "x review: safe, approve".to_owned(),
        )];
        let v = daneel_json::parse(
            i.wire_with(Duration::from_secs(60), Duration::from_secs(50), false, &q)
                .trim_end(),
        )
        .expect("JSON");
        let l = from_wire(&v).expect("asks").0;
        let line = l[0].line(50);
        assert_eq!(
            line,
            "host-a 7-9 1 other 0s unseen fresh - review: needs a look question: x review: safe, approve\n"
        );
        let (_, review) = line.split_once(" review: ").expect("a review");
        assert!(review.starts_with("needs a look question: "), "{line}");
        // the fixed words keep their places
        assert_eq!(
            line.split(' ').take(8).collect::<Vec<_>>(),
            ["host-a", "7-9", "1", "other", "0s", "unseen", "fresh", "-"]
        );
    }

    /// What keeps a pane's question back: a window mark, a conversation mark, a private group, a group not said while there are private
    /// groups; any other pane is not private; `everything` keeps every one back, `default` none.
    #[test]
    fn privacy_judges_a_pane_as_the_asks_are_judged() {
        use crate::private::{How, Now, Privacy};
        let mut i = Inbox::load(None, &[]).with_private(vec!["secret".to_owned()], None);
        let mut by_window = grouped(4, "");
        by_window.claude_session.clear();
        let by_conversation = grouped(5, "");
        let in_group = grouped(6, "secret");
        let mut unsaid = grouped(7, "");
        unsaid.group = None;
        let plain = grouped(8, "other");
        i.see(
            "host-a",
            &reply(
                7,
                vec![
                    by_window.clone(),
                    by_conversation.clone(),
                    in_group.clone(),
                    unsaid.clone(),
                    plain.clone(),
                ],
            ),
            1,
        );
        assert_eq!(
            i.marks.set("host-a", (7, 9), &by_window, false, How::On, 0),
            Ok(Now::On)
        );
        let mut conversation_only = by_conversation.clone();
        conversation_only.window_id = 99;
        assert_eq!(
            i.marks
                .set("host-b", (1, 1), &conversation_only, false, How::On, 0),
            Ok(Now::On)
        );
        let pv = i.privacy();
        let private = |p: &Pane| pv.pane("host-a", (7, 9), p);
        assert!(private(&by_window));
        assert!(
            private(&by_conversation),
            "its conversation, marked on another machine"
        );
        assert!(private(&in_group));
        assert!(private(&unsaid), "a group not said, with private groups");
        assert!(!private(&plain));
        assert!(
            !pv.pane("host-a", (8, 9), &by_window),
            "another server's window"
        );
        assert!(!Privacy::default().pane("host-a", (7, 9), &in_group));
        assert!(Privacy::everything().pane("host-a", (7, 9), &plain));
    }

    /// `daneel asks` with the questions the service collected: each ask its own pane's (host, server and pane all match), null for
    /// the others; `--json`'s `question` and the line's `question:` after the fixed words, before the review. Without them (the setting off)
    /// every ask's `question` is null and no line says one. A hostile one from the socket is shown cleaned.
    #[test]
    fn asks_carry_their_question_when_given() {
        let mut i = Inbox::load(None, &[]);
        i.see(
            "host-a",
            &reply(
                7,
                vec![
                    pane(1, "blocked:permission"),
                    pane(2, "ask"),
                    pane(3, "ask"),
                ],
            ),
            50,
        );
        i.review("host-a", 2, "fine");
        let questions = [
            (
                "host-a".to_owned(),
                (7, 9),
                1,
                "Allow Bash: cargo test?".to_owned(),
            ),
            ("host-a".to_owned(), (7, 9), 2, "Which file?".to_owned()),
            // another server's pane 3, and another host's: not these asks'
            ("host-a".to_owned(), (8, 9), 3, "old server".to_owned()),
            ("host-b".to_owned(), (7, 9), 3, "other host".to_owned()),
        ];
        let listed = |q: &[Reviewed]| {
            let v = daneel_json::parse(
                i.wire_with(Duration::from_secs(60), Duration::from_secs(50), false, q)
                    .trim_end(),
            )
            .expect("JSON");
            from_wire(&v).expect("asks").0
        };
        let l = listed(&questions);
        let q: Vec<Option<&str>> = l.iter().map(|a| a.question.as_deref()).collect();
        assert_eq!(
            q,
            [Some("Allow Bash: cargo test?"), Some("Which file?"), None]
        );
        assert_eq!(
            l[0].line(50),
            "host-a 7-9 1 permission 0s unseen fresh - question: Allow Bash: cargo test?\n"
        );
        assert_eq!(
            l[1].line(50),
            "host-a 7-9 2 other 0s unseen fresh - review: fine question: Which file?\n"
        );
        assert_eq!(l[2].line(50), "host-a 7-9 3 other 0s unseen fresh -\n");
        assert_eq!(
            l[0].json(50).get("question").and_then(Value::as_str),
            Some("Allow Bash: cargo test?")
        );
        assert_eq!(l[2].json(50).get("question"), Some(&Value::Null));
        // the setting off: none collected, none said
        let off = listed(&[]);
        assert!(off.iter().all(|a| a.question.is_none()));
        assert!(
            off.iter()
                .all(|a| a.json(50).get("question") == Some(&Value::Null))
        );
        assert!(off.iter().all(|a| !a.line(50).contains("question")));
        let v = daneel_json::parse(
            r#"{"next":2,"asks":[{"id":1,"host":"h","server":"1-2","pane":1,"kind":"other","since":1,"seen":false,"question":"a\u001b]52;c;eA==\u0007"}]}"#,
        )
        .expect("JSON");
        assert_eq!(
            from_wire(&v).expect("asks").0[0].question.as_deref(),
            Some("a\u{fffd}]52;c;eA==\u{fffd}")
        );
    }

    /// The panel's rows: the review on its host's pane, of the server the rows were made of; none on another host or server.
    #[test]
    fn the_panels_rows_get_the_review_of_their_ask() {
        let mut wire = daneel_json::parse(
            r#"{"hosts":[{"host":"host-a","panes":[{"pane_id":1},{"pane_id":2}]},{"host":"host-b","panes":[{"pane_id":1}]}]}"#,
        )
        .expect("JSON");
        let reviews = [
            ("host-a".to_owned(), (7, 9), 2, "fine".to_owned()),
            ("host-b".to_owned(), (5, 9), 1, "old server".to_owned()),
        ];
        on_rows(&mut wire, &reviews, |h| match h {
            "host-a" => Some((7, 9)),
            _ => Some((6, 9)),
        });
        assert_eq!(
            wire.to_string(),
            r#"{"hosts":[{"host":"host-a","panes":[{"pane_id":1},{"pane_id":2,"review":"fine"}]},{"host":"host-b","panes":[{"pane_id":1}]}]}"#
        );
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
            review: None,
            question: None,
        };
        let calls = Cell::new(0);
        let answers = |n: usize| {
            calls.set(calls.get() + 1);
            if calls.get() > n {
                let mut two = one.clone();
                two.id = 4;
                Ok((vec![one.clone(), two], 5, false))
            } else {
                Ok((vec![one.clone()], 4, false))
            }
        };
        assert_eq!(wait(|| answers(9), false, None).expect("ask").id, 3);
        calls.set(0);
        assert_eq!(wait(|| answers(1), true, None).expect("ask").id, 4);
        let t = Instant::now();
        let e = wait(
            || Ok((vec![one.clone()], 4, false)),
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
            || Ok((vec![stale.clone()], 4, false)),
            false,
            Some(Duration::from_secs(1)),
        )
        .expect_err("stale");
        assert_eq!(e.code, daneel_core::Code::Timeout);
        // nor a doubted one
        let mut doubted = one.clone();
        doubted.doubted = true;
        let e = wait(
            || Ok((vec![doubted.clone()], 4, false)),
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

    fn grouped(id: u32, group: &str) -> Pane {
        let mut p = pane(id, "blocked:permission");
        p.group = Some(group.into());
        p
    }

    /// What the reviewer gets: the private asks left out, only their count; anybody else gets every ask. Private by the group (asks.private_groups)
    /// or by a mark, of its conversation or of its window. The negative: with nothing private, the withheld answer is the whole one.
    #[test]
    fn a_private_ask_is_withheld_and_only_counted() {
        let day = Duration::from_secs(86400);
        let listed = |i: &Inbox, withhold: bool| {
            let v = daneel_json::parse(i.wire(day, Duration::from_secs(9), withhold).trim_end())
                .expect("JSON");
            let panes: Vec<u32> = from_wire(&v)
                .expect("asks")
                .0
                .iter()
                .map(|l| l.pane)
                .collect();
            (panes, private_of(&v))
        };
        let panes = vec![
            grouped(1, "secret"),
            grouped(2, "api"),
            grouped(3, ""),
            grouped(4, ""),
        ];
        // nothing private: the same for everybody
        let mut i = Inbox::load(None, &[]);
        i.see("host-a", &reply(7, panes.clone()), 1);
        assert_eq!(listed(&i, true), (vec![1, 2, 3, 4], 0));
        // by its group
        let mut i = Inbox::load(None, &[]).with_private(vec!["secret".into()], None);
        let (ev, _) = i.see("host-a", &reply(7, panes.clone()), 1);
        assert_eq!(
            ev.iter()
                .map(|e| match e {
                    Event::Opened { pane, private, .. } => (*pane, *private),
                    _ => (0, false),
                })
                .collect::<Vec<_>>(),
            [(1, true), (2, false), (3, false), (4, false)]
        );
        assert_eq!(listed(&i, true), (vec![2, 3, 4], 1));
        assert_eq!(listed(&i, false), (vec![1, 2, 3, 4], 0));
        // by a mark: pane 3's conversation, pane 4's window (no conversation)
        let mut bare = grouped(4, "");
        bare.claude_session.clear();
        i.see(
            "host-a",
            &reply(
                7,
                vec![
                    grouped(1, "secret"),
                    grouped(2, "api"),
                    grouped(3, ""),
                    bare.clone(),
                ],
            ),
            2,
        );
        use crate::private::{How, Now};
        assert_eq!(
            i.marks
                .set("host-a", (7, 9), &grouped(3, ""), false, How::On, 0),
            Ok(Now::On)
        );
        assert_eq!(
            i.marks.set("host-a", (7, 9), &bare, false, How::On, 0),
            Ok(Now::On)
        );
        assert_eq!(listed(&i, true), (vec![2], 3));
        assert!(i.private_on("host-a", 4) && !i.private_on("host-a", 2));
        // the same conversation asking on another machine is private there too
        let mut there = pane(9, "ask");
        there.claude_session = "c3".into();
        there.group = Some(String::new());
        i.see("host-b", &reply(5, vec![there]), 3);
        assert!(i.private_on("host-b", 9));
        // a private ask takes no review: refused as no ask
        assert_eq!(i.review("host-a", 1, "fine"), None);
        assert_eq!(i.review("host-b", 9, "fine"), None);
        assert!(i.review("host-a", 2, "fine").is_some());
        // it closes unnamed in the log
        let (ev, _) = i.see("host-a", &reply(7, vec![grouped(2, "api")]), 4);
        let closed: Vec<(u32, bool)> = ev
            .iter()
            .filter_map(|e| match e {
                Event::Closed { pane, private, .. } => Some((*pane, *private)),
                _ => None,
            })
            .collect();
        assert_eq!(closed, [(1, true), (3, true), (4, true)]);
    }

    /// An ask the file brought back is not polled yet: its window and group are not known, and it is withheld when it could be private (there
    /// are private groups, or window marks of its host), until its host answers. A conversation mark is known from the file.
    #[test]
    fn an_ask_from_the_file_is_private_until_its_poll_says_otherwise() {
        let dir = std::env::temp_dir().join(format!("daneel-asks-private-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("daneel").join(FILE);
        let mut i = Inbox::load(Some(file.clone()), &["host-a"]);
        i.see("host-a", &reply(7, vec![grouped(2, "api")]), 1);
        i.save().expect("save");
        let back = Inbox::load(Some(file.clone()), &["host-a"]);
        assert!(
            !back.private_on("host-a", 2),
            "nothing could make it private"
        );
        let mut back =
            Inbox::load(Some(file.clone()), &["host-a"]).with_private(vec!["secret".into()], None);
        assert!(back.private_on("host-a", 2), "its group is not known yet");
        back.see("host-a", &reply(7, vec![grouped(2, "api")]), 2);
        assert!(!back.private_on("host-a", 2), "polled: not a private group");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Marked from its tab, a pane's tab is marked too: a new conversation there (/clear, another agent started) stays private while its terminal
    /// server lives; off takes both marks.
    #[test]
    fn a_new_conversation_in_a_marked_tab_stays_private() {
        use crate::private::{How, Now};
        let mut i = Inbox::load(None, &[]);
        let first = grouped(3, "");
        i.see("host-a", &reply(7, vec![first.clone()]), 1);
        assert_eq!(
            i.marks.set("host-a", (7, 9), &first, false, How::On, 0),
            Ok(Now::On)
        );
        let mut next = grouped(3, "");
        next.claude_session = "c-new".into();
        i.see("host-a", &reply(7, vec![next.clone()]), 2);
        assert_eq!(i.open()[0].conversation, "c-new");
        assert!(
            i.private_on("host-a", 3),
            "a new conversation in the marked tab"
        );
        assert_eq!(
            i.marks.set("host-a", (7, 9), &next, false, How::Off, 0),
            Ok(Now::Off)
        );
        assert!(!i.private_on("host-a", 3));
        // the first conversation's mark stays, wherever it asks again (`daneel private off c:ID` takes it off)
        assert!(i.marks.has_conversation("claude", "c3"));
    }

    /// In a withheld caller's view the ids and the next one count only the asks it may see: a private ask opening between two public ones
    /// leaves them consecutive, and `next` follows them; anybody else gets the inbox's own ids. They are kept in the file across a restart.
    #[test]
    fn a_withheld_view_counts_only_what_it_may_see() {
        let dir = std::env::temp_dir().join(format!("daneel-asks-view-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("daneel").join(FILE);
        let view = |i: &Inbox, withhold: bool| {
            let v = daneel_json::parse(
                i.wire(Duration::from_secs(86400), Duration::from_secs(9), withhold)
                    .trim_end(),
            )
            .expect("JSON");
            let (l, next) = from_wire(&v).expect("asks");
            (l.iter().map(|a| (a.pane, a.id)).collect::<Vec<_>>(), next)
        };
        let mut i =
            Inbox::load(Some(file.clone()), &["host-a"]).with_private(vec!["secret".into()], None);
        i.see("host-a", &reply(7, vec![grouped(1, "")]), 1);
        i.see(
            "host-a",
            &reply(7, vec![grouped(1, ""), grouped(2, "secret")]),
            2,
        );
        i.see(
            "host-a",
            &reply(
                7,
                vec![grouped(1, ""), grouped(2, "secret"), grouped(3, "")],
            ),
            3,
        );
        assert_eq!(view(&i, true), (vec![(1, 1), (3, 2)], 3));
        assert_eq!(view(&i, false), (vec![(1, 1), (2, 2), (3, 3)], 4));
        // one more public: the next of the view
        i.see(
            "host-a",
            &reply(
                7,
                vec![
                    grouped(1, ""),
                    grouped(2, "secret"),
                    grouped(3, ""),
                    grouped(4, ""),
                ],
            ),
            4,
        );
        assert_eq!(view(&i, true), (vec![(1, 1), (3, 2), (4, 3)], 4));
        i.save().expect("save");
        let mut back =
            Inbox::load(Some(file.clone()), &["host-a"]).with_private(vec!["secret".into()], None);
        back.see(
            "host-a",
            &reply(
                7,
                vec![
                    grouped(1, ""),
                    grouped(2, "secret"),
                    grouped(3, ""),
                    grouped(4, ""),
                ],
            ),
            5,
        );
        assert_eq!(view(&back, true), (vec![(1, 1), (3, 2), (4, 3)], 4));
        // a private ask made public later gets the view's next id
        back.see(
            "host-a",
            &reply(
                7,
                vec![
                    grouped(1, ""),
                    grouped(2, "api"),
                    grouped(3, ""),
                    grouped(4, ""),
                ],
            ),
            6,
        );
        assert_eq!(view(&back, true), (vec![(1, 1), (2, 4), (3, 2), (4, 3)], 5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `wait --new` that starts in a withheld caller's view and goes on in the full one (its pane got placed) compares no ids across the two:
    /// at the answer of the other space it takes that answer's next as its start and returns nothing of it; an ask that opens after is new.
    #[test]
    fn wait_new_starts_again_when_its_id_space_changes() {
        use std::cell::Cell;
        let ask = |id: u64, pane: u32| Listed {
            id,
            host: "host-a".into(),
            server: "1-2".into(),
            pane,
            agent: None,
            conversation: None,
            kind: "other".into(),
            since: 1,
            seen: false,
            answered_s: Some(0),
            stale: false,
            doubted: false,
            review: None,
            question: None,
        };
        let calls = Cell::new(0);
        let got = wait(
            || {
                calls.set(calls.get() + 1);
                Ok(match calls.get() {
                    // withheld: the open ask is 1 in the view, next 2
                    1 => (vec![ask(1, 7)], 2, true),
                    // placed: the same ask is 5 in the inbox's ids, next 6; not new
                    2 | 3 => (vec![ask(5, 7)], 6, false),
                    // one that opened after: new
                    _ => (vec![ask(5, 7), ask(6, 8)], 7, false),
                })
            },
            true,
            Some(Duration::from_secs(10)),
        )
        .expect("an ask");
        assert_eq!((got.id, got.pane), (6, 8));
        assert!(calls.get() >= 4);
    }

    /// An ask that opened since the wait began and was stale in the answer that switched the id space is returned once its host shows it
    /// again (hunt: its id was below the new start, so it was never new).
    #[test]
    fn wait_new_takes_an_ask_stale_at_the_switch_once_it_is_fresh() {
        use std::cell::Cell;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let ask = |stale: bool| Listed {
            id: 3,
            host: "host-b".into(),
            server: "1-2".into(),
            pane: 7,
            agent: None,
            conversation: None,
            kind: "other".into(),
            // after the wait began whatever second it began in
            since: now + 60,
            seen: false,
            answered_s: Some(0),
            stale,
            doubted: false,
            review: None,
            question: None,
        };
        let calls = Cell::new(0);
        let got = wait(
            || {
                calls.set(calls.get() + 1);
                Ok(match calls.get() {
                    1 => (Vec::new(), 5, false),
                    2 => (vec![ask(true)], 4, true),
                    _ => (vec![ask(false)], 4, true),
                })
            },
            true,
            Some(Duration::from_secs(3)),
        )
        .expect("the ask, once fresh");
        assert_eq!((got.id, got.stale), (3, false));
    }

    /// At the switch of id space, an ask of the switching answer that opened at or after the wait began is returned; one older is not.
    #[test]
    fn wait_new_takes_an_ask_that_opened_in_the_switching_answer() {
        use std::cell::Cell;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let ask = |id: u64, pane: u32, since: i64| Listed {
            id,
            host: "host-a".into(),
            server: "1-2".into(),
            pane,
            agent: None,
            conversation: None,
            kind: "other".into(),
            since,
            seen: false,
            answered_s: Some(0),
            stale: false,
            doubted: false,
            review: None,
            question: None,
        };
        let calls = Cell::new(0);
        let got = wait(
            || {
                calls.set(calls.get() + 1);
                Ok(match calls.get() {
                    1 => (vec![ask(1, 7, now - 100)], 2, true),
                    // placed: the old ask (5) and one that opened since the wait began (6)
                    _ => (vec![ask(5, 7, now - 100), ask(6, 8, now + 5)], 7, false),
                })
            },
            true,
            Some(Duration::from_secs(10)),
        )
        .expect("an ask");
        assert_eq!((got.id, got.pane, calls.get()), (6, 8, 2));
        // nothing new in the switching answer: it waits on
        calls.set(0);
        let e = wait(
            || {
                calls.set(calls.get() + 1);
                Ok(match calls.get() {
                    1 => (vec![ask(1, 7, now - 100)], 2, true),
                    _ => (vec![ask(5, 7, now - 100)], 6, false),
                })
            },
            true,
            Some(Duration::from_secs(1)),
        )
        .expect_err("the old ask is not new");
        assert_eq!(e.code, daneel_core::Code::Timeout);
    }

    /// A partial answer (lines left out) proves nothing of the windows it lacks: their marks stay; a whole one of the same server ends them.
    #[test]
    fn a_partial_answer_leaves_window_marks_alone() {
        use crate::private::{How, Now};
        let mut i = Inbox::load(None, &[]);
        let mut bare = grouped(4, "");
        bare.claude_session.clear();
        i.see("host-a", &reply(7, vec![bare.clone(), grouped(2, "")]), 1);
        assert_eq!(
            i.marks.set("host-a", (7, 9), &bare, false, How::On, 0),
            Ok(Now::On)
        );
        let mut partial = reply(7, vec![grouped(2, "")]);
        partial.rejected = 1;
        i.see("host-a", &partial, 2);
        assert!(
            i.marks.has_window("host-a", (7, 9), Some(4)),
            "kept through a partial answer"
        );
        assert!(i.private_on("host-a", 4), "its ask too stays, and private");
        i.see("host-a", &reply(7, vec![grouped(2, "")]), 3);
        assert!(!i.marks.has_window("host-a", (7, 9), Some(4)));
    }

    /// An ask that closes with its window or its server, whose window mark ends with them, is still closed as private: the log never names it.
    #[test]
    fn a_private_ask_closing_with_its_mark_is_closed_private() {
        use crate::private::{How, Now};
        let mut i = Inbox::load(None, &[]);
        let mut bare = grouped(4, "");
        bare.claude_session.clear();
        i.see("host-a", &reply(7, vec![bare.clone(), grouped(2, "")]), 1);
        assert_eq!(
            i.marks.set("host-a", (7, 9), &bare, false, How::On, 0),
            Ok(Now::On)
        );
        let closed = |ev: &[Event]| -> Vec<(u32, bool)> {
            ev.iter()
                .filter_map(|e| match e {
                    Event::Closed { pane, private, .. } => Some((*pane, *private)),
                    _ => None,
                })
                .collect()
        };
        // its window gone in a whole answer
        let (ev, _) = i.see("host-a", &reply(7, vec![grouped(2, "")]), 2);
        assert_eq!(closed(&ev), [(4, true)]);
        assert!(
            !i.marks.has_window("host-a", (7, 9), Some(4)),
            "the mark ended with its window"
        );
        // its server gone
        i.see("host-a", &reply(7, vec![bare.clone(), grouped(2, "")]), 3);
        assert_eq!(
            i.marks.set("host-a", (7, 9), &bare, false, How::On, 0),
            Ok(Now::On)
        );
        let (ev, _) = i.see("host-a", &reply(8, vec![]), 4);
        assert_eq!(closed(&ev), [(2, false), (4, true)]);
        assert!(!i.marks.has_window("host-a", (7, 9), None));
    }
}
