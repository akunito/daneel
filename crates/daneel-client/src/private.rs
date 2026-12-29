//! Private asks: a pane whose asks the reviewer (`asks.reviewer`) does not see, nor a caller that cannot say which pane it is. A pane is private
//! by its window's group (`asks.private_groups`) or by a mark the person set on its tab (`daneel private`, the tab menu). The marks are kept by
//! the client service in the state folder (`private`), a line each: `c:ID SEEN` or `o:ID SEEN`, the pane's Claude Code or OpenCode conversation
//! and when a poll last showed it (so the mark follows it to any machine and through a restart of its terminal server; one not seen for
//! EXPIRE_AFTER ends), or `w:HOST SERVER WINDOW`, its tab, which ends with that terminal server (a host's answer with another server drops it).
//!
//! It only decides what `daneel asks` and `daneel wait` leave out: it reads the polls' answers and writes its own file. Nothing here answers or
//! types into any pane, nor starts a program (tests/guards.rs `the_ask_inbox_only_watches` holds this file to it).

use daneel_proto::Pane;
use std::path::PathBuf;

/// The file's name in the state folder.
pub(crate) const FILE: &str = "private";
const HEADER: &str = "daneel-private 1";
/// Marks kept at most: a mark past them is refused, never one dropped to make room.
pub(crate) const MOST: usize = 512;
/// More than MOST lines of the longest mark (`w:`, a host of 32 bytes, a server of 31, a window of 10): a larger file is not read.
const BYTES_MOST: u64 = 64 * 1024;
/// A conversation mark that no poll of any host has shown for this long ends (`expire`), so that marks of ended conversations do not fill
/// MOST. Seconds.
pub(crate) const EXPIRE_AFTER: i64 = 90 * 86_400;
/// When a seen conversation's time is written again: a file written on every poll would cost an fsync a poll for nothing; a day is nothing
/// against EXPIRE_AFTER.
const SEEN_STEP: i64 = 86_400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    /// `c:ID` (`claude`) or `o:ID`.
    Conversation { claude: bool, id: String },
    /// `w:HOST SERVER WINDOW`: a window of that terminal server; it ends with the server.
    Window {
        host: String,
        server: (u32, u64),
        window: u32,
    },
}

/// What a pane is after a mark was set or taken off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Now {
    On,
    Off,
    /// No mark covers it, and its group is one of asks.private_groups: still private.
    Group,
}

/// The mark asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    On,
    Off,
    Toggle,
}

impl How {
    pub(crate) fn word(w: &str) -> Option<Self> {
        match w {
            "on" => Some(How::On),
            "off" => Some(How::Off),
            "toggle" => Some(How::Toggle),
            _ => None,
        }
    }
}

/// MOST marks already: the new one is refused.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Full;

/// A conversation id as the agent keeps one (agent/daneel-agent `conv`, group_follow.rs): 1 to 64 of A-Z a-z 0-9 _ -, the first a letter or a
/// digit.
pub(crate) fn id_ok(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

impl Mark {
    /// A mark as `list` shows it (and `daneel private off MARK` takes it).
    pub(crate) fn parse(line: &str) -> Option<Self> {
        let (kind, rest) = line.split_at_checked(2)?;
        match kind {
            "c:" | "o:" => id_ok(rest).then(|| Mark::Conversation {
                claude: kind == "c:",
                id: rest.to_owned(),
            }),
            "w:" => {
                let mut f = rest.split(' ');
                let (Some(host), Some(server), Some(window), None) =
                    (f.next(), f.next(), f.next(), f.next())
                else {
                    return None;
                };
                let digits = |s: &str| {
                    !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit())
                };
                let server = server.split_once('-').and_then(|(p, t)| {
                    (digits(p) && digits(t)).then_some(())?;
                    Some((p.parse::<u32>().ok()?, t.parse::<u64>().ok()?))
                })?;
                if !daneel_core::config::valid_name(host) || !digits(window) {
                    return None;
                }
                Some(Mark::Window {
                    host: host.to_owned(),
                    server,
                    window: window.parse().ok()?,
                })
            }
            _ => None,
        }
    }

    /// The mark as `list` shows it, without a newline.
    pub(crate) fn text(&self, out: &mut String) {
        use std::fmt::Write as _;
        let _ = match self {
            Mark::Conversation { claude, id } => {
                write!(out, "{}:{id}", if *claude { 'c' } else { 'o' })
            }
            Mark::Window {
                host,
                server,
                window,
            } => write!(out, "w:{host} {}-{} {window}", server.0, server.1),
        };
    }

    /// The marks a pane of `host`'s server takes: its conversation as an ask names it (OpenCode's wins), when it has one the agent would
    /// keep, and always its window, so that a new conversation in the same tab stays private while that terminal server lives.
    pub(crate) fn of(host: &str, server: (u32, u64), p: &Pane) -> (Option<Self>, Self) {
        let (claude, id) = if !p.opencode_session.is_empty() {
            (false, p.opencode_session.as_str())
        } else {
            (true, p.claude_session.as_str())
        };
        (
            id_ok(id).then(|| Mark::Conversation {
                claude,
                id: id.to_owned(),
            }),
            Mark::Window {
                host: host.to_owned(),
                server,
                window: p.window_id,
            },
        )
    }
}

#[derive(Debug, Default)]
pub(crate) struct Marks {
    /// Each mark and, for a conversation's, when a poll last showed it (unix seconds; 0 for a window's).
    list: Vec<(Mark, i64)>,
    /// Conversation marks that `expire` ended since `take_expired`: the log counts them.
    expired: usize,
    file: Option<PathBuf>,
    /// One more at each change that is to be written (asks.rs `Written` skips an older one).
    generation: u64,
    /// Changed since the last `take_write`, or its write failed (`redirty`): written at the next one.
    dirty: bool,
    /// The last write failed: the log says it once, not at every poll's retry.
    failing: bool,
    /// What `load` did with a file it could not take as its own, until `set_aside` hands it to the log: where it was moved, or why it could
    /// not be.
    aside: Option<Result<PathBuf, String>>,
    /// Such a file could not be moved aside: it is never written over (`take_write` gives nothing, `blocked` says so).
    blocked: bool,
}

impl Marks {
    /// The marks of the file. One that is unreadable (not a plain file, larger than BYTES_MOST, not UTF-8, refused) or not ours (its first
    /// line is not HEADER) is never written over: it is moved aside to `private.bad` (`private.bad.SECONDS` when that is taken), and
    /// `set_aside` says what was done; when it cannot be moved, nothing is written (`blocked`).
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let mut m = Marks {
            file,
            ..Marks::default()
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let Some(f) = m.file.clone() else {
            return m;
        };
        let text = match std::fs::symlink_metadata(&f) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return m,
            Ok(meta) if meta.is_file() && meta.len() <= BYTES_MOST => {
                std::fs::read_to_string(&f).ok()
            }
            _ => None,
        };
        match text {
            Some(t) if t.lines().next() == Some(HEADER) => m.parse(&t, now),
            _ => {
                let dir = f.parent().map(PathBuf::from).unwrap_or_default();
                let mut bad = dir.join("private.bad");
                if bad.exists() {
                    bad = dir.join(format!("private.bad.{now}"));
                }
                m.aside = Some(match std::fs::rename(&f, &bad) {
                    Ok(()) => Ok(bad),
                    Err(e) => {
                        m.blocked = true;
                        Err(format!("{:?}", e.kind()))
                    }
                });
            }
        }
        m
    }

    /// What `load` did with a file it could not take, once: where it is now, or why it could not be moved (then nothing is written).
    pub(crate) fn set_aside(&mut self) -> Option<Result<PathBuf, String>> {
        self.aside.take()
    }

    /// A file that could not be moved aside is there still: nothing is written over it.
    pub(crate) fn blocked(&self) -> bool {
        self.blocked
    }

    /// The write `take_write` gave failed: written again at the next one. Whether it was failing already (the log said it then).
    pub(crate) fn redirty(&mut self) -> bool {
        self.dirty = true;
        std::mem::replace(&mut self.failing, true)
    }

    /// A write went through.
    pub(crate) fn saved(&mut self) {
        self.failing = false;
    }

    /// Written at the next `take_write` though nothing changed: `on` writes whatever the pane was, so that a failure says nothing of it.
    pub(crate) fn touch(&mut self) {
        self.changed();
    }

    /// `now`: the seen time of a conversation mark whose line has none.
    fn parse(&mut self, text: &str, now: i64) {
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return;
        }
        for l in lines {
            if self.list.len() >= MOST {
                break;
            }
            // a conversation's line ends with its seen time, a window's has none
            let (text, seen) = match l.rsplit_once(' ') {
                Some((m, t)) if !l.starts_with("w:") => match t.parse::<i64>() {
                    Ok(t) => (m, t),
                    Err(_) => continue,
                },
                _ => (l, if l.starts_with("w:") { 0 } else { now }),
            };
            if let Some(mark) = Mark::parse(text)
                && !self.list.iter().any(|(m, _)| *m == mark)
            {
                self.list.push((mark, seen));
            }
        }
    }

    fn text(&self) -> String {
        let mut s = String::with_capacity(HEADER.len() + 1 + self.list.len() * 40);
        s.push_str(HEADER);
        s.push('\n');
        for (m, seen) in &self.list {
            m.text(&mut s);
            if matches!(m, Mark::Conversation { .. }) {
                s.push(' ');
                s.push_str(&seen.to_string());
            }
            s.push('\n');
        }
        s
    }

    #[cfg(test)]
    pub(crate) fn list(&self) -> Vec<Mark> {
        self.list.iter().map(|(m, _)| m.clone()).collect()
    }

    /// Every mark as `daneel private list` shows it, and its seen time (a conversation's; none for a window's).
    pub(crate) fn listed(&self) -> Vec<(String, Option<i64>)> {
        self.list
            .iter()
            .map(|(m, seen)| {
                let mut t = String::new();
                m.text(&mut t);
                (t, matches!(m, Mark::Conversation { .. }).then_some(*seen))
            })
            .collect()
    }

    /// `daneel private off MARK`: that mark, as `listed` shows it, taken off. Whether there was one.
    pub(crate) fn forget(&mut self, text: &str) -> bool {
        let Some(mark) = Mark::parse(text) else {
            return false;
        };
        let before = self.list.len();
        self.list.retain(|(m, _)| *m != mark);
        let gone = self.list.len() != before;
        if gone {
            self.changed();
        }
        gone
    }

    /// The conversations a poll showed (each pane's, either agent's) are seen at `now`; written again at most once a SEEN_STEP each.
    pub(crate) fn seen(&mut self, panes: &[Pane], now: i64) {
        let mut moved = false;
        for (m, seen) in &mut self.list {
            let Mark::Conversation { claude, id } = m else {
                continue;
            };
            if now.saturating_sub(*seen) < SEEN_STEP {
                continue;
            }
            let shown = panes.iter().any(|p| {
                if *claude {
                    p.claude_session == *id
                } else {
                    p.opencode_session == *id
                }
            });
            if shown {
                *seen = now;
                moved = true;
            }
        }
        if moved {
            self.changed();
        }
    }

    /// The conversation marks not seen for EXPIRE_AFTER end; `take_expired` counts them for the log.
    pub(crate) fn expire(&mut self, now: i64) {
        let before = self.list.len();
        self.list.retain(|(m, seen)| {
            !matches!(m, Mark::Conversation { .. }) || now.saturating_sub(*seen) <= EXPIRE_AFTER
        });
        let gone = before - self.list.len();
        if gone > 0 {
            self.expired += gone;
            self.changed();
        }
    }

    /// How many conversation marks expired since the last call.
    pub(crate) fn take_expired(&mut self) -> usize {
        std::mem::take(&mut self.expired)
    }

    /// Whether a mark names this conversation (`agent` as an ask has it: `claude`, `opencode` or empty).
    pub(crate) fn has_conversation(&self, agent: &str, id: &str) -> bool {
        let claude = match agent {
            "claude" => true,
            "opencode" => false,
            _ => return false,
        };
        !id.is_empty()
            && self.list.iter().any(
                |(m, _)| matches!(m, Mark::Conversation { claude: c, id: i } if *c == claude && i == id),
            )
    }

    /// Whether a mark names that window; `None` (not known yet): whether any window of the host is marked.
    pub(crate) fn has_window(&self, host: &str, server: (u32, u64), window: Option<u32>) -> bool {
        self.list.iter().any(|(m, _)| match m {
            Mark::Window {
                host: h,
                server: s,
                window: w,
            } => h == host && (window.is_none() || (*s == server && Some(*w) == window)),
            Mark::Conversation { .. } => false,
        })
    }

    /// Whether a mark covers that pane: its conversation (either agent's) or its window.
    pub(crate) fn covers(&self, host: &str, server: (u32, u64), p: &Pane) -> bool {
        self.list.iter().any(|(m, _)| covers(m, host, server, p))
    }

    /// The mark asked for on a pane of `host`'s `server`; `group`: whether its group keeps it private whatever the marks say. On adds the pane's
    /// conversation mark and its window's, those not there yet; off takes off every mark that covers it (its conversation's, either agent's,
    /// and its window's); toggle does off when the pane is private now, else on.
    pub(crate) fn set(
        &mut self,
        host: &str,
        server: (u32, u64),
        p: &Pane,
        group: bool,
        how: How,
        now: i64,
    ) -> Result<Now, Full> {
        let covered = self.covers(host, server, p);
        let on = match how {
            How::On => true,
            How::Off => false,
            How::Toggle => !(covered || group),
        };
        if on {
            // full is said whether the pane is covered or not, with room for both marks: on answers the same whatever the pane was
            if self.list.len() + 2 > MOST {
                return Err(Full);
            }
            let (conversation, window) = Mark::of(host, server, p);
            for (m, seen) in conversation
                .map(|c| (c, now))
                .into_iter()
                .chain([(window, 0)])
            {
                if !self.list.iter().any(|(x, _)| *x == m) {
                    self.list.push((m, seen));
                    self.changed();
                }
            }
            return Ok(Now::On);
        }
        if covered {
            self.list.retain(|(m, _)| !covers(m, host, server, p));
            self.changed();
        }
        Ok(if group { Now::Group } else { Now::Off })
    }

    /// A host answered with this terminal server (none: no server runs there): its window marks of any other server end.
    pub(crate) fn server_seen(&mut self, host: &str, server: Option<(u32, u64)>) {
        let before = self.list.len();
        self.list.retain(
            |(m, _)| !matches!(m, Mark::Window { host: h, server: s, .. } if h == host && Some(*s) != server),
        );
        if self.list.len() != before {
            self.changed();
        }
    }

    /// A whole answer of `host`'s `server` (none of its lines left out): a window mark of that server whose window it no longer lists ends, since
    /// a terminal server never gives a window's id again in its run.
    pub(crate) fn windows_seen(&mut self, host: &str, server: (u32, u64), panes: &[Pane]) {
        let before = self.list.len();
        self.list.retain(|(m, _)| match m {
            Mark::Window {
                host: h,
                server: s,
                window,
            } if h == host && *s == server => panes.iter().any(|p| p.window_id == *window),
            _ => true,
        });
        if self.list.len() != before {
            self.changed();
        }
    }

    /// One more at each change: whether a request changed the marks.
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    fn changed(&mut self) {
        self.generation += 1;
        self.dirty = true;
    }

    /// What to write when something changed since the last call: its generation, the text and the file (none without a state folder).
    pub(crate) fn take_write(&mut self) -> Option<(u64, String, PathBuf)> {
        if self.blocked || !std::mem::take(&mut self.dirty) {
            return None;
        }
        Some((self.generation, self.text(), self.file.clone()?))
    }
}

fn covers(m: &Mark, host: &str, server: (u32, u64), p: &Pane) -> bool {
    match m {
        Mark::Conversation { claude: true, id } => *id == p.claude_session,
        Mark::Conversation { claude: false, id } => *id == p.opencode_session,
        Mark::Window {
            host: h,
            server: s,
            window,
        } => h == host && *s == server && *window == p.window_id,
    }
}

/// What keeps a pane private (its marks, asks.private_groups), copied out of the ask inbox so that a pane is judged under the hosts' locks,
/// under which the inbox's lock is never taken. Its one use: an asking pane's question is never handed out for a private pane, to any caller
/// on any request (`list::pane_json`, `service::questions`): `ls` and the panel's answer withhold nothing else, and any process of the user
/// can ask the socket. `Default`: nothing private.
#[derive(Default)]
pub(crate) struct Privacy {
    groups: Vec<String>,
    marks: Vec<Mark>,
    all: bool,
}

impl Privacy {
    pub(crate) fn of(groups: &[String], marks: &Marks) -> Self {
        Privacy {
            groups: groups.to_vec(),
            marks: marks.list.iter().map(|(m, _)| m.clone()).collect(),
            all: false,
        }
    }

    /// Every pane private: `ls` without the service, which knows no marks, gives no question.
    pub(crate) fn everything() -> Self {
        Privacy {
            all: true,
            ..Privacy::default()
        }
    }

    /// Whether that pane of `host`'s `server` is private: a mark covers it (its conversation or its window), or its group keeps it (a group
    /// not said is private as soon as there are private groups, as for an ask).
    pub(crate) fn pane(&self, host: &str, server: (u32, u64), p: &Pane) -> bool {
        self.all
            || self.marks.iter().any(|m| covers(m, host, server, p))
            || group_private(&self.groups, p.group.as_deref())
    }
}

/// Whether a group keeps a pane private: one of `groups`; a group not known (an agent that does not say it, an ask not polled yet since the
/// file brought it back) is private as soon as there are private groups at all.
pub(crate) fn group_private(groups: &[String], group: Option<&str>) -> bool {
    match group {
        Some(g) => !g.is_empty() && groups.iter().any(|x| x == g),
        None => !groups.is_empty(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn pane(window: u32, pane_id: u32, claude: &str, opencode: &str) -> Pane {
        Pane {
            session: "s".into(),
            window_index: window,
            window_id: window,
            pane_id,
            window_name: "NAME-CANARY".into(),
            command: "claude".into(),
            state: "ask".into(),
            claude_session: claude.into(),
            opencode_session: opencode.into(),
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

    const S: (u32, u64) = (7, 9);

    fn w(host: &str, window: u32) -> Mark {
        Mark::Window {
            host: host.into(),
            server: S,
            window,
        }
    }

    fn conv(id: &str) -> Mark {
        Mark::Conversation {
            claude: true,
            id: id.into(),
        }
    }

    /// On marks the pane's conversation and its window; a pane with no conversation (or one the agent would not keep) by its window alone.
    #[test]
    fn a_pane_is_marked_by_its_conversation_and_its_window() {
        let mut m = Marks::load(None);
        let a = pane(1, 1, "c-one", "");
        assert_eq!(m.set("host-a", S, &a, false, How::Toggle, 0), Ok(Now::On));
        // OpenCode's wins, as an ask names it
        let b = pane(2, 2, "c-two", "o_two");
        assert_eq!(m.set("host-a", S, &b, false, How::On, 0), Ok(Now::On));
        // none, or one the agent would not keep: the window
        let c = pane(3, 3, "", "");
        let d = pane(4, 4, "bad $(x)", "");
        m.set("host-a", S, &c, false, How::On, 0).expect("room");
        m.set("host-b", S, &d, false, How::On, 0).expect("room");
        assert_eq!(
            m.list(),
            [
                conv("c-one"),
                w("host-a", 1),
                Mark::Conversation {
                    claude: false,
                    id: "o_two".into()
                },
                w("host-a", 2),
                w("host-a", 3),
                w("host-b", 4),
            ]
        );
        assert!(m.has_conversation("claude", "c-one"));
        assert!(!m.has_conversation("opencode", "c-one"));
        assert!(!m.has_conversation("", ""));
        assert!(m.has_window("host-a", S, Some(3)));
        assert!(!m.has_window("host-a", (8, 9), Some(3)));
        assert!(!m.has_window("host-a", S, Some(4)));
        // not known yet: any window of the host
        assert!(m.has_window("host-b", S, None));
        assert!(!m.has_window("host-c", S, None));
        // on again changes nothing; toggle takes it off; off of an unmarked pane changes nothing
        let g = m.generation;
        assert_eq!(m.set("host-a", S, &a, false, How::On, 0), Ok(Now::On));
        assert_eq!(m.generation, g);
        assert_eq!(m.set("host-a", S, &a, false, How::Toggle, 0), Ok(Now::Off));
        assert!(!m.has_conversation("claude", "c-one") && !m.has_window("host-a", S, Some(1)));
        assert_eq!(m.set("host-a", S, &a, false, How::Off, 0), Ok(Now::Off));
        // a pane private by its group: toggle takes its marks off and says the group keeps it
        assert_eq!(m.set("host-a", S, &c, true, How::Toggle, 0), Ok(Now::Group));
        assert!(!m.has_window("host-a", S, Some(3)));
        assert_eq!(m.set("host-a", S, &c, true, How::Toggle, 0), Ok(Now::Group));
    }

    /// Off takes every mark that covers the pane: its window's, made while it had no conversation, and its conversation's; on adds what is
    /// missing of the two.
    #[test]
    fn off_takes_every_mark_of_the_pane() {
        let mut m = Marks::load(None);
        let bare = pane(3, 3, "", "");
        m.set("host-a", S, &bare, false, How::On, 0).expect("room");
        let later = pane(3, 3, "c-one", "");
        assert_eq!(m.set("host-a", S, &later, false, How::On, 0), Ok(Now::On));
        assert_eq!(m.list(), [w("host-a", 3), conv("c-one")]);
        assert_eq!(m.set("host-a", S, &later, false, How::Off, 0), Ok(Now::Off));
        assert!(m.list().is_empty(), "{:?}", m.list());
    }

    #[test]
    fn the_marks_are_bounded() {
        let mut m = Marks::load(None);
        // one window mark (all in window 1) and a conversation each: two left
        for i in 0..MOST - 3 {
            let p = pane(1, 1, &format!("c{i}"), "");
            m.set("host-a", S, &p, false, How::On, 0).expect("room");
        }
        assert_eq!(m.list().len(), MOST - 2);
        // an on needs room for both its marks, and full is said marked or not
        let one_more = pane(1, 1, "c-past", "");
        assert_eq!(
            m.set("host-a", S, &one_more, false, How::On, 0),
            Ok(Now::On)
        );
        assert_eq!(m.list().len(), MOST - 1);
        assert_eq!(
            m.set("host-a", S, &pane(2, 2, "c-new", ""), false, How::On, 0),
            Err(Full)
        );
        assert_eq!(m.set("host-a", S, &one_more, false, How::On, 0), Err(Full));
        // a file of more is read up to the bound
        let mut text = format!("{HEADER}\n");
        for i in 0..MOST + 5 {
            text.push_str(&format!("c:x{i}\n"));
        }
        let mut back = Marks::default();
        back.parse(&text, 0);
        assert_eq!(back.list().len(), MOST);
    }

    #[test]
    fn a_window_mark_ends_with_its_server() {
        let mut m = Marks::load(None);
        m.set("host-a", S, &pane(3, 3, "", ""), false, How::On, 0)
            .expect("room");
        m.set("host-b", S, &pane(3, 3, "", ""), false, How::On, 0)
            .expect("room");
        m.set("host-a", S, &pane(1, 1, "c-one", ""), false, How::On, 0)
            .expect("room");
        let _ = m.take_write();
        m.server_seen("host-a", Some(S));
        assert!(m.take_write().is_none(), "nothing changed");
        m.server_seen("host-a", Some((8, 1)));
        assert_eq!(m.list(), [w("host-b", 3), conv("c-one")]);
        assert!(!m.has_window("host-a", S, None));
        assert!(m.has_window("host-b", S, Some(3)));
        assert!(
            m.has_conversation("claude", "c-one"),
            "a conversation stays"
        );
        m.server_seen("host-b", None);
        assert!(!m.has_window("host-b", S, None));
    }

    #[test]
    fn the_file_brings_them_back_and_refuses_what_is_not_its_own() {
        let dir = std::env::temp_dir().join(format!("daneel-private-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("daneel").join(FILE);
        let mut m = Marks::load(Some(file.clone()));
        m.set("host-a", S, &pane(1, 1, "c-one", ""), false, How::On, 0)
            .expect("room");
        m.set("host-a", S, &pane(2, 2, "", "o_two"), false, How::On, 0)
            .expect("room");
        m.set("host-b", (12, 345), &pane(3, 3, "", ""), false, How::On, 0)
            .expect("room");
        let w = m.take_write().expect("a change");
        assert!(m.take_write().is_none(), "written once");
        crate::asks::Written::default().write(w).expect("write");
        let text = std::fs::read_to_string(&file).expect("read");
        assert_eq!(
            text,
            "daneel-private 1\nc:c-one 0\nw:host-a 7-9 1\no:o_two 0\nw:host-a 7-9 2\nw:host-b 12-345 3\n"
        );
        assert!(!text.contains("NAME-CANARY"));
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).expect("file").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let back = Marks::load(Some(file.clone()));
        assert_eq!(back.list(), m.list());
        // foreign lines are left out, a foreign header is no file of ours
        let mut odd = Marks::default();
        odd.parse("daneel-private 1\nc:\nc:-lead\nx:abc\nw:Host 1-2 3\nw:host-a 1-2\nw:host-a 1-2 3 4\nw:host-a 1 3\nc:ok\nc:ok\n", 0);
        assert_eq!(
            odd.list(),
            [Mark::Conversation {
                claude: true,
                id: "ok".into()
            }]
        );
        let mut other = Marks::default();
        other.parse("daneel-private 2\nc:ok\n", 0);
        assert!(other.list().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_group_keeps_a_pane_private_when_it_is_one_of_the_settings() {
        let groups = vec!["secret".to_owned()];
        assert!(group_private(&groups, Some("secret")));
        assert!(!group_private(&groups, Some("api")));
        assert!(!group_private(&groups, Some("")));
        assert!(group_private(&groups, None), "not known: private");
        assert!(!group_private(&[], None));
        assert!(!group_private(&[], Some("secret")));
    }

    /// A conversation mark is seen when a poll shows its conversation (written again at most once a day), and ends when none has for
    /// EXPIRE_AFTER; a window mark never ends by time (its server does that); how many ended is counted for the log.
    #[test]
    fn a_conversation_not_seen_for_90_days_expires() {
        let day = 86_400;
        let mut m = Marks::load(None);
        m.set("host-a", S, &pane(1, 1, "c-old", ""), false, How::On, 0)
            .expect("room");
        m.set("host-a", S, &pane(2, 2, "c-live", ""), false, How::On, 0)
            .expect("room");
        let g = m.generation();
        // shown within a day of its last time: nothing to write
        m.seen(&[pane(2, 2, "c-live", "")], day / 2);
        assert_eq!(m.generation(), g);
        m.seen(&[pane(2, 2, "c-live", "")], 80 * day);
        assert_ne!(m.generation(), g, "seen again after a day: written");
        let g = m.generation();
        m.expire(90 * day);
        assert_eq!(m.take_expired(), 0, "90 days to the second: kept");
        m.expire(90 * day + 1);
        assert_eq!(m.take_expired(), 1);
        assert!(!m.has_conversation("claude", "c-old"));
        assert!(m.has_conversation("claude", "c-live"));
        assert!(
            m.has_window("host-a", S, Some(1)),
            "a window mark is not ended by time"
        );
        assert_ne!(m.generation(), g);
        m.expire(171 * day);
        assert_eq!(m.take_expired(), 1, "c-live, last seen on day 80");
        // the seen time goes to the file and comes back
        let mut back = Marks::default();
        back.parse(
            "daneel-private 1\nc:a 5\no:b 6\nc:none\nc:bad x\nw:host-a 7-9 1\n",
            99,
        );
        assert_eq!(
            back.listed(),
            [
                ("c:a".to_owned(), Some(5)),
                ("o:b".to_owned(), Some(6)),
                ("c:none".to_owned(), Some(99)),
                ("w:host-a 7-9 1".to_owned(), None),
            ]
        );
        assert_eq!(
            back.text(),
            "daneel-private 1\nc:a 5\no:b 6\nc:none 99\nw:host-a 7-9 1\n"
        );
    }

    /// `daneel private list` shows each mark as a line, and `off MARK` takes that one off (an ended conversation's too).
    #[test]
    fn a_mark_is_listed_and_taken_off_by_its_line() {
        let mut m = Marks::load(None);
        m.set("host-a", S, &pane(1, 1, "c-one", ""), false, How::On, 3)
            .expect("room");
        assert_eq!(
            m.listed(),
            [
                ("c:c-one".to_owned(), Some(3)),
                ("w:host-a 7-9 1".to_owned(), None)
            ]
        );
        let g = m.generation();
        assert!(!m.forget("c:c-two"));
        assert!(!m.forget("c:"));
        assert_eq!(m.generation(), g);
        assert!(m.forget("c:c-one"));
        assert!(m.forget("w:host-a 7-9 1"));
        assert!(m.listed().is_empty());
        assert_ne!(m.generation(), g);
    }

    /// A marks file that is unreadable (too large here) or not ours is not written over: it is kept aside as `private.bad`, and said once.
    #[test]
    fn a_foreign_marks_file_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("daneel-private-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let file = dir.join(FILE);
        let bad = dir.join("private.bad");
        for (what, text) in [
            ("foreign", "something else\nc:x 1\n".to_owned()),
            (
                "too large",
                format!("{HEADER}\n{}", "c:x 1\n".repeat(20_000)),
            ),
        ] {
            let _ = std::fs::remove_file(&bad);
            std::fs::write(&file, &text).expect("write");
            let mut m = Marks::load(Some(file.clone()));
            assert_eq!(m.set_aside(), Some(Ok(bad.clone())), "{what}");
            assert_eq!(m.set_aside(), None, "{what}: said once");
            assert_eq!(
                std::fs::read_to_string(&bad).expect("kept aside"),
                text,
                "{what}"
            );
            assert!(!file.exists(), "{what}");
            assert!(m.list().is_empty());
            m.set("host-a", S, &pane(1, 1, "c-one", ""), false, How::On, 0)
                .expect("room");
            crate::asks::Written::default()
                .write(m.take_write().expect("a change"))
                .expect("write");
            assert!(
                std::fs::read_to_string(&file)
                    .expect("new")
                    .starts_with(HEADER)
            );
            assert_eq!(
                std::fs::read_to_string(&bad).expect("still there"),
                text,
                "{what}"
            );
        }
        // ours, or none: nothing is set aside
        let m = Marks::load(Some(file.clone()));
        assert_eq!(m.list().len(), 2);
        let mut m = m;
        assert_eq!(m.set_aside(), None);
        let _ = std::fs::remove_file(&file);
        let mut none = Marks::load(Some(file.clone()));
        assert_eq!(none.set_aside(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A whole answer of the same server without the marked window ends its mark (the window is gone: its server never reuses its id); another
    /// host's or another server's marks stay.
    #[test]
    fn a_window_mark_ends_with_its_window() {
        let mut m = Marks::load(None);
        m.set("host-a", S, &pane(3, 3, "", ""), false, How::On, 0)
            .expect("room");
        m.set("host-b", S, &pane(3, 3, "", ""), false, How::On, 0)
            .expect("room");
        let g = m.generation();
        m.windows_seen("host-a", S, &[pane(3, 4, "", ""), pane(5, 5, "", "")]);
        assert_eq!(m.generation(), g, "its window is there");
        m.windows_seen("host-a", (8, 9), &[pane(5, 5, "", "")]);
        assert!(
            m.has_window("host-a", S, Some(3)),
            "another server's answer"
        );
        m.windows_seen("host-a", S, &[pane(5, 5, "", "")]);
        assert!(!m.has_window("host-a", S, Some(3)));
        assert!(m.has_window("host-b", S, Some(3)));
    }
}
