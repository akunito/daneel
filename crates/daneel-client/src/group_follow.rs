//! A group follows its conversation after a restore, on this machine only. The agent's restore (agent/daneel-agent
//! `save_filter_groups_restored`) puts each recorded group back by session:index, before the resumed agents' hooks have set `@claude_session`;
//! its record keeps each tab's conversations (`c:ID`, `o:ID`). When this machine's service then sees one of its own panes holding a recorded
//! conversation in another tab, it moves the group there: onto that tab when it has none, and off the recorded place when that still carries
//! exactly the group, holds none of the line's conversations and is a tab the restore made. Each line is settled once a tmux server run, so
//! a person's change afterwards is never undone. Other machines' tabs are theirs to correct.
//!
//! Only in the first ten minutes of a tmux server (FOLLOW_SECS). Cost: the socket path is asked once a server run, the record read once and again when it changes (a stat a poll); tmux is asked about groups
//! only when the snapshot the poll already has shows a recorded conversation in another tab, and again only when that set changes.

use crate::group::name_ok;
use daneel_core::config::Config;
use daneel_proto::{Pane, Reply};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

/// The agent writes at most 16 conversations a window; a record past this is no record of ours.
const MOST: u64 = 1 << 20;
const IDS_MOST: usize = 16;
const DEADLINE: Duration = Duration::from_secs(2);
/// Before the restore has marked the server: asked again after this, doubled each time up to `WAIT_MOST` (a server that never restores asks
/// rarely; its record ends being one of before at its first save).
const WAIT_FIRST: Duration = Duration::from_secs(2);
const WAIT_MOST: Duration = Duration::from_secs(300);
/// Corrections only in this long after the tmux server started: continuum restores at the server's start and the resumed agents' hooks set
/// their ids within seconds, while a line whose conversation never comes back would otherwise wait until the first save, and a `claude
/// --resume` of it hours later would take the group off the tab the person kept working in (audit). A restore by hand later than this puts
/// the groups back by place only. Anchored on the server's start, not the service's, so that a service started again does not open it anew.
const FOLLOW_SECS: u64 = 600;

fn following(start_time: u64, now: u64) -> bool {
    now <= start_time.saturating_add(FOLLOW_SECS)
}

/// POSIX cksum's CRC (the agent names a server's records by the cksum of its socket path, `save_filter_record_path`): the CRC-32 of the bytes
/// and then of their length, least significant byte first and only as many bytes as it needs, not reflected, complemented. Written here rather
/// than run as `cksum` once a server: it is twelve lines, and checked against the tool by a test.
pub(crate) fn cksum(bytes: &[u8]) -> u32 {
    fn step(crc: u32, b: u8) -> u32 {
        let mut crc = crc ^ (u32::from(b) << 24);
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04C1_1DB7
            } else {
                crc << 1
            };
        }
        crc
    }
    let mut crc = bytes.iter().fold(0, |c, &b| step(c, b));
    let mut n = bytes.len();
    while n != 0 {
        crc = step(crc, (n & 0xff) as u8);
        n >>= 8;
    }
    !crc
}

/// One line of the record that names conversations, taken whole.
#[derive(Debug, PartialEq, Eq)]
struct Line {
    /// The line as written: what "settled" is remembered by, through a read again.
    text: String,
    session: String,
    index: u32,
    group: String,
    /// `true`: a Claude conversation (`c:`), else an OpenCode one (`o:`).
    ids: Vec<(bool, String)>,
}

/// An id as the agent keeps one (the wire's word rule): 1 to 64 of A-Z a-z 0-9 _ -, the first a letter or a digit. Never trusted from the record.
fn id_ok(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The record: the saving server's mark (`PID-START`) and its lines with conversations. A first line that is not `#`, TAB, the mark is no record.
/// A line is taken whole or not at all: three fields (no conversations) say nothing here; four with a session, a number, a group by
/// `daneel group`'s rule and 1 to 16 ids each `c:` or `o:` and one the agent would write; anything else is left out.
fn parse(text: &str) -> Option<(&str, Vec<Line>)> {
    let mut lines = text.split('\n');
    let mark = lines.next()?.strip_prefix("#\t")?;
    let (pid, start) = mark.split_once('-')?;
    let digits = |s: &str| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(pid) || !digits(start) {
        return None;
    }
    let mut out = Vec::new();
    for l in lines {
        let mut f = l.split('\t');
        let (Some(session), Some(index), Some(group), Some(ids), None) =
            (f.next(), f.next(), f.next(), f.next(), f.next())
        else {
            continue;
        };
        let Some(index) = digits(index).then(|| index.parse::<u32>().ok()).flatten() else {
            continue;
        };
        if session.is_empty() || !name_ok(group) || ids.is_empty() {
            continue;
        }
        let ids: Option<Vec<(bool, String)>> = ids
            .split(',')
            .map(|i| {
                let (claude, id) = match i.split_at_checked(2)? {
                    ("c:", id) => (true, id),
                    ("o:", id) => (false, id),
                    _ => return None,
                };
                id_ok(id).then(|| (claude, id.to_owned()))
            })
            .collect();
        let Some(ids) = ids.filter(|i| i.len() <= IDS_MOST) else {
            continue;
        };
        out.push(Line {
            text: l.to_owned(),
            session: session.to_owned(),
            index,
            group: group.to_owned(),
            ids,
        });
    }
    Some((mark, out))
}

fn holds(p: &Pane, line: &Line) -> bool {
    line.ids.iter().any(|(claude, id)| {
        let has = if *claude {
            &p.claude_session
        } else {
            &p.opencode_session
        };
        has == id
    })
}

/// A recorded conversation in another tab than its line's place: the line and that window. Lines found in place are pushed to `settled`. A
/// window linked into several sessions is one window (by its id), and so in place when any of its places is the line's; a line whose
/// conversations are in more than one live window (one resumed twice) is no candidate while that lasts: which tab is the group's is not known.
fn candidates(lines: &[Line], settled: &mut Vec<String>, panes: &[Pane]) -> Vec<(usize, u32)> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if settled.contains(&line.text) {
            continue;
        }
        // a window linked into several sessions is one window: by its id
        let at_place = |w: u32| {
            panes.iter().any(|p| {
                p.window_id == w && p.session == line.session && p.window_index == line.index
            })
        };
        let mut found = None;
        let mut several = false;
        let mut in_place = false;
        for p in panes.iter().filter(|p| holds(p, line)) {
            if at_place(p.window_id) {
                in_place = true;
                break;
            }
            match found {
                None => found = Some(p.window_id),
                Some(w) if w != p.window_id => several = true,
                Some(_) => {}
            }
        }
        if in_place {
            settled.push(line.text.clone());
        } else if let (Some(w), false) = (found, several) {
            out.push((i, w));
        }
    }
    out
}

/// What tmux said of the windows involved: each one's own `@daneel_group` (empty: none).
struct Seen<'a> {
    groups: &'a [(u32, String)],
    /// `@daneel_restore_from`: panes up to it were there before the restore began; none: every window counts as the restore's.
    from: Option<u32>,
}

impl Seen<'_> {
    fn group(&self, w: u32) -> &str {
        self.groups
            .iter()
            .find(|(id, _)| *id == w)
            .map_or("", |(_, g)| g.as_str())
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Act {
    Set(u32, usize),
    Clear(u32),
}

/// The corrections, and the lines they settle. "Set by the restore" is known as the agent's restore decides where it may set one: a window
/// whose panes all came after `@daneel_restore_from` (with no mark, every window), carrying exactly its place's recorded group. A person who
/// gave that tab the same group by hand between the restore and this cannot be told apart (the agent marks no window): it is taken off as the
/// restore's. A line whose target tab has a group is waited on while that group is one the restore set for a line not settled yet (the
/// two tabs may have swapped places, and that line's conversation not be seen yet); otherwise the group there is the person's, and the line is
/// settled with nothing done.
fn decide(
    lines: &[Line],
    settled: &[String],
    cands: &[(usize, u32)],
    panes: &[Pane],
    seen: &Seen,
) -> (Vec<Act>, Vec<usize>) {
    let made = |w: u32| {
        seen.from.is_none_or(|f| {
            panes
                .iter()
                .filter(|p| p.window_id == w)
                .all(|p| p.pane_id > f)
        })
    };
    let place_of = |line: &Line| {
        panes
            .iter()
            .find(|p| p.session == line.session && p.window_index == line.index)
            .map(|p| p.window_id)
    };
    // the recorded place, when its group goes with the move
    let clears: Vec<Option<u32>> = cands
        .iter()
        .map(|&(i, w)| {
            let line = &lines[i];
            place_of(line).filter(|&r| {
                r != w
                    && seen.group(r) == line.group
                    && made(r)
                    && !panes.iter().any(|p| p.window_id == r && holds(p, line))
            })
        })
        .collect();
    // the largest set that holds: each moves onto a tab with no group or one whose group another move takes away (two tabs that swapped places
    // free each other); one tab takes one group, the first line's
    let mut moving: Vec<bool> = cands
        .iter()
        .enumerate()
        .map(|(k, c)| !cands[..k].iter().any(|o| o.1 == c.1))
        .collect();
    loop {
        let mut fewer = false;
        for (k, &(i, w)) in cands.iter().enumerate() {
            // a tab that carries the line's group already (a list that failed after its set, audit) is no obstacle: the clear still goes
            if !moving[k] || seen.group(w).is_empty() || seen.group(w) == lines[i].group {
                continue;
            }
            if !(0..cands.len()).any(|j| j != k && moving[j] && clears[j] == Some(w)) {
                moving[k] = false;
                fewer = true;
            }
        }
        if !fewer {
            break;
        }
    }
    let mut acts = Vec::new();
    let mut freed = Vec::new();
    let mut done = Vec::new();
    for (k, &(i, w)) in cands.iter().enumerate() {
        if moving[k] {
            if let Some(r) = clears[k]
                && !cands.iter().enumerate().any(|(j, c)| moving[j] && c.1 == r)
            {
                freed.push(Act::Clear(r));
            }
            done.push(i);
            continue;
        }
        let g = seen.group(w);
        let restores = lines.iter().any(|m| {
            !settled.contains(&m.text)
                && m.group == g
                && made(w)
                && panes.iter().any(|p| {
                    p.window_id == w && p.session == m.session && p.window_index == m.index
                })
        });
        if !restores {
            done.push(i);
        }
    }
    // the sets first, then the clears (never of a tab a set targets, above): a list that fails half way (a target tab killed meanwhile ends it
    // at its set) then leaves the recorded place its group rather than no tab with it (measured on 3.8a by the audit: clear, set of a gone
    // window, rest of the list not run)
    for (k, &(i, w)) in cands.iter().enumerate() {
        if moving[k] && seen.group(w) != lines[i].group {
            acts.push(Act::Set(w, i));
        }
    }
    acts.append(&mut freed);
    (acts, done)
}

#[derive(Default)]
pub(crate) struct Follow {
    run: Option<(u32, u64)>,
    record: Option<PathBuf>,
    /// The socket path could not be asked: not before then.
    path_retry: Option<Instant>,
    stamp: Option<(SystemTime, u64, u64)>,
    lines: Vec<Line>,
    /// The lines settled in this server run, by their text.
    settled: Vec<String>,
    /// The candidates tmux was last asked about, and when to ask again about the same (the restore had not marked the server yet).
    asked: Vec<(usize, u32)>,
    again: Option<Instant>,
    wait: Duration,
}

impl Follow {
    /// After each answer of this machine's own host, before it is kept: how many tabs took a group and how many lost one, for the log.
    pub(crate) fn see(&mut self, config: &Config, r: &Reply) -> Option<(i64, i64)> {
        let Some(server) = &r.server else {
            *self = Follow::default();
            return None;
        };
        let run = (server.pid, server.start_time);
        if self.run != Some(run) {
            *self = Follow {
                run: Some(run),
                ..Follow::default()
            };
        }
        let epoch = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        if !following(run.1, epoch) {
            self.lines.clear();
            return None;
        }
        let now = Instant::now();
        if self.record.is_none() {
            if self.path_retry.is_some_and(|t| now < t) {
                return None;
            }
            let Some(path) = record_path(config) else {
                self.path_retry = Some(now + WAIT_MOST);
                return None;
            };
            self.record = Some(path);
        }
        self.read_again(run);
        if self.lines.is_empty() {
            return None;
        }
        let cands = candidates(&self.lines, &mut self.settled, &r.panes);
        if cands.is_empty() {
            // lines settled in place leave the list here too (no index of `cands` to keep)
            let settled = &self.settled;
            self.lines.retain(|l| !settled.contains(&l.text));
            self.asked.clear();
            return None;
        }
        if cands == self.asked && self.again.is_none_or(|t| now < t) {
            return None;
        }
        let mut windows: Vec<u32> = Vec::with_capacity(cands.len() * 2);
        for &(i, w) in &cands {
            let line = &self.lines[i];
            windows.push(w);
            windows.extend(
                r.panes
                    .iter()
                    .find(|p| p.session == line.session && p.window_index == line.index)
                    .map(|p| p.window_id),
            );
        }
        windows.sort_unstable();
        windows.dedup();
        let Some((restored, from, groups)) = ask(config, &windows) else {
            self.asked = cands;
            self.later(now);
            return None;
        };
        if restored != format!("{}-{}", run.0, run.1) {
            self.asked = cands;
            self.later(now);
            return None;
        }
        let seen = Seen {
            groups: &groups,
            from,
        };
        let (acts, done) = decide(&self.lines, &self.settled, &cands, &r.panes, &seen);
        if !acts.is_empty() && !act(config, &acts, &self.lines) {
            // tmux refused or did not answer: asked again at the next change, or after the wait
            self.asked = cands;
            self.later(now);
            return None;
        }
        for i in done {
            self.settled.push(self.lines[i].text.clone());
        }
        let (moved, cleared) = acts.iter().fold((0i64, 0i64), |(m, c), a| match a {
            Act::Set(..) => (m + 1, c),
            Act::Clear(_) => (m, c + 1),
        });
        let settled = &self.settled;
        self.lines.retain(|l| !settled.contains(&l.text));
        self.asked = candidates(&self.lines, &mut self.settled, &r.panes);
        self.again = None;
        self.wait = Duration::ZERO;
        (moved + cleared > 0).then_some((moved, cleared))
    }

    fn later(&mut self, now: Instant) {
        self.wait = if self.wait.is_zero() {
            WAIT_FIRST
        } else {
            (self.wait * 2).min(WAIT_MOST)
        };
        self.again = Some(now + self.wait);
    }

    /// The record again when it changed (a stat a poll); a record of this server run, or none, has nothing to correct.
    fn read_again(&mut self, run: (u32, u64)) {
        let Some(path) = &self.record else {
            return;
        };
        use std::os::unix::fs::MetadataExt;
        // the inode too: a record replaced by one of the same size within the clock's step (the agent writes a new file and moves it)
        let stamp = std::fs::metadata(path)
            .ok()
            .filter(std::fs::Metadata::is_file)
            .and_then(|m| Some((m.modified().ok()?, m.len(), m.ino())));
        if stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        self.lines.clear();
        self.asked.clear();
        self.again = None;
        let Some((_, len, _)) = stamp.filter(|&(_, len, _)| len <= MOST) else {
            return;
        };
        let mut bytes = Vec::with_capacity(len as usize);
        let Ok(_) = std::fs::File::open(path).and_then(|f| {
            std::io::Read::read_to_end(&mut std::io::Read::take(f, MOST + 1), &mut bytes)
        }) else {
            return;
        };
        if bytes.len() as u64 != len {
            // written meanwhile: the next poll sees another stamp
            self.stamp = None;
            return;
        }
        let Ok(text) = std::str::from_utf8(&bytes) else {
            return;
        };
        let mine = format!("{}-{}", run.0, run.1);
        if let Some((mark, lines)) = parse(text)
            && mark != mine
        {
            self.lines = lines;
        }
    }
}

/// The agent's record of this server's groups: `groups.CKSUM` of the socket path as tmux says it, in Daneel's state folder (as the agent's
/// `save_filter_record_path`; terminal.rs `state_path`, which also asks an absolute HOME where the agent asks only a set one).
fn record_path(config: &Config) -> Option<PathBuf> {
    // no state folder (HOME relative or unset): no tmux call either, every WAIT_MOST
    crate::terminal::state_path("")?;
    let out = daneel_transport::local_tmux_bytes(
        config,
        &["display-message", "-p", "#{socket_path}"],
        DEADLINE,
        64 * 1024,
    )
    .ok()?;
    let sock = out.strip_suffix(b"\n").unwrap_or(&out);
    if sock.is_empty() {
        return None;
    }
    crate::terminal::state_path(&format!("groups.{}", cksum(sock)))
}

/// What `ask` read: `@daneel_groups_restored`, `@daneel_restore_from` as a number, each window's own group.
type Asked = (String, Option<u32>, Vec<(u32, String)>);

/// The restore's marks, then each window's own `@daneel_group` after a line of a nonce and its id (`#{@daneel_group}` would fall back to the
/// session's and the global value; group.rs `own_groups`, which keeps only names by the rule: here any value is a group). In command lists of
/// group.rs AT_ONCE windows: tmux refuses one past its 16 KiB message ("command too long"), and past ~200 windows the follow never recovered.
fn ask(config: &Config, windows: &[u32]) -> Option<Asked> {
    let nonce = daneel_proto::nonce();
    let mut head = None;
    let mut groups = Vec::with_capacity(windows.len());
    for (k, list) in ask_lists(&nonce, windows).iter().enumerate() {
        let args: Vec<&str> = list.iter().map(String::as_str).collect();
        let out = daneel_transport::local_tmux(config, &args, DEADLINE)?;
        let mut blocks = out.split(nonce.as_str());
        let first = blocks.next()?;
        if k == 0 {
            let (restored, from) = first.strip_suffix('\n')?.split_once('\t')?;
            head = Some((restored.to_owned(), from.parse::<u32>().ok()));
        }
        for block in blocks {
            let (id, value) = block.split_once('\n').unwrap_or((block, ""));
            let w = id.strip_prefix('@')?.parse::<u32>().ok()?;
            groups.push((w, value.strip_suffix('\n').unwrap_or(value).to_owned()));
        }
    }
    let (restored, from) = head?;
    Some((restored, from, groups))
}

/// `ask`'s command lists: the first begins with the restore's marks.
fn ask_lists(nonce: &str, windows: &[u32]) -> Vec<Vec<String>> {
    let chunks: Vec<&[u32]> = if windows.is_empty() {
        vec![&[]]
    } else {
        windows.chunks(crate::group::AT_ONCE).collect()
    };
    let mut lists = Vec::with_capacity(chunks.len());
    for (k, some) in chunks.into_iter().enumerate() {
        let mut args: Vec<String> = Vec::with_capacity(some.len() * 10 + 3);
        if k == 0 {
            args.extend([
                "display-message".into(),
                "-p".into(),
                "#{@daneel_groups_restored}\t#{@daneel_restore_from}".into(),
            ]);
        }
        for w in some {
            if !args.is_empty() {
                args.push(";".into());
            }
            let id = format!("@{w}");
            args.extend([
                "display-message".into(),
                "-p".into(),
                format!("{nonce}{id}"),
                ";".into(),
            ]);
            args.extend([
                "show-options".into(),
                "-wqv".into(),
                "-t".into(),
                id,
                crate::group::OPTION.into(),
            ]);
        }
        lists.push(args);
    }
    lists
}

/// The corrections in command lists of AT_ONCE (as `ask`), in `decide`'s order (the sets first); then, after the last, the bar laid out again
/// where there is one (not the saver: a save now would make the record this server's, and end the corrections still waiting for a conversation).
/// A list refused stops there: what is not done is decided again at the next look.
fn act(config: &Config, acts: &[Act], lines: &[Line]) -> bool {
    for list in act_lists(acts, lines) {
        let args: Vec<&str> = list.iter().map(String::as_str).collect();
        if daneel_transport::local_tmux(config, &args, DEADLINE).is_none() {
            return false;
        }
    }
    true
}

/// `act`'s command lists, the relayout at the end of the last.
fn act_lists(acts: &[Act], lines: &[Line]) -> Vec<Vec<String>> {
    let chunks: Vec<&[Act]> = if acts.is_empty() {
        vec![&[]]
    } else {
        acts.chunks(crate::group::AT_ONCE).collect()
    };
    let last = chunks.len() - 1;
    let mut lists = Vec::with_capacity(chunks.len());
    for (k, some) in chunks.into_iter().enumerate() {
        let mut args: Vec<String> = Vec::with_capacity(some.len() * 8 + 5);
        for a in some {
            match a {
                Act::Set(w, i) => args.extend([
                    "set-option".into(),
                    "-w".into(),
                    "-t".into(),
                    format!("@{w}"),
                    crate::group::OPTION.into(),
                    daneel_transport::last_arg(&lines[*i].group).into_owned(),
                ]),
                Act::Clear(w) => args.extend([
                    "set-option".into(),
                    "-w".into(),
                    "-u".into(),
                    "-t".into(),
                    format!("@{w}"),
                    crate::group::OPTION.into(),
                ]),
            }
            args.push(";".into());
        }
        if k == last {
            args.extend(crate::group::RELAYOUT.iter().map(|&a| a.to_owned()));
        } else {
            args.pop();
        }
        lists.push(args);
    }
    lists
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Past ~200 windows one command list passed tmux's 16 KiB message ("command too long") and the follow never recovered: at 450 windows
    /// each list stays well under it, the restore's marks come once, first, and the relayout once, last; every window is asked and set.
    #[test]
    fn many_windows_go_in_lists_tmux_takes() {
        // measured on tmux 3.8a (audit, a lab server, 151 windows): a list of 15449 argv bytes was taken, one of 16449 "command too long"
        const LIMIT: usize = 15449;
        // ten-digit ids, the most a window id has; the longest group name the rule allows (config.rs valid_group: 24 characters, 96 bytes)
        let windows: Vec<u32> = (4_000_000_000..4_000_000_450).collect();
        let size = |l: &Vec<String>| l.iter().map(|a| a.len() + 1).sum::<usize>();
        let asked = ask_lists(&daneel_proto::nonce(), &windows);
        assert!(
            asked.len() > 1 && asked.iter().all(|l| size(l) < LIMIT),
            "{:?}",
            asked.iter().map(size).collect::<Vec<_>>()
        );
        assert_eq!(
            asked
                .iter()
                .flatten()
                .filter(|a| a.contains("@daneel_groups_restored"))
                .count(),
            1
        );
        assert!(asked[0][2].contains("@daneel_groups_restored"));
        assert_eq!(
            asked
                .iter()
                .flatten()
                .filter(|a| *a == "show-options")
                .count(),
            windows.len()
        );
        assert!(
            asked
                .iter()
                .all(|l| l.first().is_some_and(|a| a != ";") && l.last().is_some_and(|a| a != ";"))
        );
        let lines = vec![Line {
            text: String::new(),
            session: String::new(),
            index: 0,
            group: "🟦".repeat(24),
            ids: Vec::new(),
        }];
        let acts: Vec<Act> = windows
            .iter()
            .map(|&w| {
                if w % 2 == 0 {
                    Act::Set(w, 0)
                } else {
                    Act::Clear(w)
                }
            })
            .collect();
        let lists = act_lists(&acts, &lines);
        assert!(
            lists.len() > 1 && lists.iter().all(|l| size(l) < LIMIT),
            "{:?}",
            lists.iter().map(size).collect::<Vec<_>>()
        );
        assert_eq!(
            lists
                .iter()
                .flatten()
                .filter(|a| *a == "set-option")
                .count(),
            windows.len()
        );
        assert_eq!(
            lists.iter().flatten().filter(|a| *a == "if-shell").count(),
            1
        );
        assert_eq!(
            lists
                .last()
                .and_then(|l| l.get(l.len() - 4))
                .map(String::as_str),
            Some("if-shell")
        );
        assert!(
            lists
                .iter()
                .all(|l| l.first().is_some_and(|a| a != ";") && l.last().is_some_and(|a| a != ";"))
        );
        assert_eq!(
            act_lists(&[], &lines),
            vec![crate::group::RELAYOUT.map(str::to_owned).to_vec()]
        );
    }

    fn pane(session: &str, index: u32, window: u32, id: u32, claude: &str) -> Pane {
        Pane {
            session: session.into(),
            window_index: index,
            window_id: window,
            pane_id: id,
            window_name: String::new(),
            command: String::new(),
            state: String::new(),
            claude_session: claude.into(),
            opencode_session: String::new(),
            window_active: false,
            pane_active: true,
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

    #[test]
    fn cksum_is_the_tools() {
        let words = [
            "",
            "a",
            "/tmp/tmux-1000/default",
            "/run/user/1000/tmux-1000/lab ñ",
        ];
        let mut long = String::new();
        for _ in 0..300 {
            long.push_str("0123456789");
        }
        for w in words.iter().copied().chain([long.as_str()]) {
            let o = std::process::Command::new("sh")
                .args(["-c", "printf %s \"$1\" | cksum", "sh", w])
                .output()
                .expect("cksum");
            let tool = String::from_utf8_lossy(&o.stdout);
            let tool: u32 = tool
                .split(' ')
                .next()
                .and_then(|s| s.parse().ok())
                .expect("a sum");
            assert_eq!(cksum(w.as_bytes()), tool, "{w:?}");
        }
        // known values, for a sandbox without the tool's word
        assert_eq!(cksum(b""), 4_294_967_295);
        assert_eq!(cksum(b"a"), 1_220_704_766);
    }

    #[test]
    fn the_record_is_taken_line_by_line_and_each_line_whole() {
        assert_eq!(parse("views\n"), None);
        assert_eq!(parse("#\tx-1\n"), None);
        assert_eq!(parse("#\t1\n"), None);
        assert_eq!(parse("# 1-2\n"), None);
        let text = "#\t12-34\n\
            main\t1\tinfra\n\
            main\t2\tweb\tc:abc,o:d_e-F\n\
            main\t3\tweb\tc:abc\textra\n\
            main\tx\tweb\tc:abc\n\
            main\t-1\tweb\tc:abc\n\
            \t4\tweb\tc:abc\n\
            main\t5\ta#b\tc:abc\n\
            main\t5\ta%b\tc:abc\n\
            main\t5\t\tc:abc\n\
            main\t5\tweb\t\n\
            main\t5\tweb\tc:\n\
            main\t5\tweb\tx:abc\n\
            main\t5\tweb\tc:a b\n\
            main\t5\tweb\tc:$(x)\n\
            main\t5\tweb\tc:abc,\n\
            main\t5\tweb\tc:abc,,o:d\n\
            main\t5\tweb\tc:-abc\n\
            main\t5\tweb\to:_abc\n\
            main\t99999999999\tweb\tc:abc\n\
            main\t6\tthis name is far too long for a group\tc:abc\n";
        let (mark, lines) = parse(text).expect("a record");
        assert_eq!(mark, "12-34");
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0].session, "main");
        assert_eq!(lines[0].index, 2);
        assert_eq!(lines[0].group, "web");
        assert_eq!(
            lines[0].ids,
            vec![(true, "abc".into()), (false, "d_e-F".into())]
        );
        // 65 characters, and 17 ids: refused; 64 and 16 are kept
        let id64 = "a".repeat(64);
        let sixteen: Vec<String> = (0..16).map(|n| format!("c:i{n}")).collect();
        let text = format!(
            "#\t1-2\nm\t1\tg\tc:{id64}a\nm\t2\tg\tc:{id64}\nm\t3\tg\t{},c:i16\nm\t4\tg\t{}\n",
            sixteen.join(","),
            sixteen.join(",")
        );
        let (_, lines) = parse(&text).expect("a record");
        let kept: Vec<u32> = lines.iter().map(|l| l.index).collect();
        assert_eq!(kept, [2, 4]);
    }

    fn line(text: &str) -> Line {
        let (_, mut l) = parse(&format!("#\t1-1\n{text}")).expect("a record");
        l.remove(0)
    }

    #[test]
    fn a_conversation_in_another_tab_is_a_candidate_and_one_in_place_is_settled() {
        let lines = [
            line("main\t1\tinfra\tc:x"),
            line("main\t2\tweb\tc:y"),
            line("main\t3\tops\tc:z"),
        ];
        let panes = [
            pane("main", 1, 11, 1, ""),
            pane("main", 2, 12, 2, "y"),
            pane("main", 3, 13, 3, ""),
            pane("main", 4, 14, 4, "x"),
            // a view session's link of the same window: one window
            pane("_dnl_1", 0, 14, 4, "x"),
        ];
        let mut settled = Vec::new();
        assert_eq!(candidates(&lines, &mut settled, &panes), [(0, 14)]);
        assert_eq!(settled, [lines[1].text.clone()]);
        // settled lines are not looked at again
        assert_eq!(candidates(&lines, &mut settled, &panes), [(0, 14)]);
        settled.push(lines[0].text.clone());
        assert!(candidates(&lines, &mut settled, &panes).is_empty());
        // x resumed in two live windows: no candidate while that lasts, and not settled
        let mut settled = Vec::new();
        let two = [pane("main", 4, 14, 4, "x"), pane("main", 5, 15, 5, "x")];
        assert!(candidates(&lines[..1], &mut settled, &two).is_empty());
        assert!(settled.is_empty());
        // a window linked into another session at the recorded place is in place
        let linked = [pane("main", 4, 14, 4, "x"), pane("other", 1, 14, 4, "x")];
        let other = [line("other\t1\tinfra\tc:x")];
        assert!(candidates(&other, &mut settled, &linked).is_empty());
        assert_eq!(settled, [other[0].text.clone()]);
    }

    #[test]
    fn a_move_sets_the_free_tab_and_clears_the_restores_place() {
        let lines = [line("main\t1\tinfra\tc:x")];
        let panes = [pane("main", 1, 11, 5, ""), pane("main", 3, 13, 6, "x")];
        let g = [(11, "infra".to_owned()), (13, String::new())];
        let seen = Seen {
            groups: &g,
            from: None,
        };
        let (acts, done) = decide(&lines, &[], &[(0, 13)], &panes, &seen);
        assert_eq!(acts, [Act::Set(13, 0), Act::Clear(11)]);
        assert_eq!(done, [0]);
        // the recorded place is the person's own tab (a pane from before the restore): the group stays there, and goes to the new tab too
        let seen = Seen {
            groups: &g,
            from: Some(5),
        };
        let (acts, _) = decide(&lines, &[], &[(0, 13)], &panes, &seen);
        assert_eq!(acts, [Act::Set(13, 0)]);
        // the place has another group by now: it stays
        let g2 = [(11, "other".to_owned()), (13, String::new())];
        let seen = Seen {
            groups: &g2,
            from: None,
        };
        let (acts, _) = decide(&lines, &[], &[(0, 13)], &panes, &seen);
        assert_eq!(acts, [Act::Set(13, 0)]);
    }

    #[test]
    fn a_target_that_has_the_group_already_still_frees_the_recorded_place() {
        // a list that failed after its set: main:3 carries infra already, main:1 (the restore's) too
        let lines = [line("main\t1\tinfra\tc:x")];
        let panes = [pane("main", 1, 11, 5, ""), pane("main", 3, 13, 6, "x")];
        let g = [(11, "infra".to_owned()), (13, "infra".to_owned())];
        let seen = Seen {
            groups: &g,
            from: None,
        };
        let (acts, done) = decide(&lines, &[], &[(0, 13)], &panes, &seen);
        assert_eq!(acts, [Act::Clear(11)]);
        assert_eq!(done, [0]);
    }

    #[test]
    fn corrections_only_soon_after_the_server_started() {
        assert!(following(1000, 1000));
        assert!(following(1000, 1000 + FOLLOW_SECS));
        assert!(!following(1000, 1001 + FOLLOW_SECS));
        assert!(following(u64::MAX, 0));
    }

    #[test]
    fn a_tab_with_a_group_of_the_persons_keeps_it_and_the_line_is_settled() {
        let lines = [line("main\t1\tinfra\tc:x")];
        let panes = [pane("main", 1, 11, 5, ""), pane("main", 3, 13, 6, "x")];
        let g = [(11, "infra".to_owned()), (13, "mine".to_owned())];
        let seen = Seen {
            groups: &g,
            from: None,
        };
        let (acts, done) = decide(&lines, &[], &[(0, 13)], &panes, &seen);
        assert!(acts.is_empty(), "{acts:?}");
        assert_eq!(done, [0]);
    }

    #[test]
    fn two_tabs_that_swapped_places_swap_their_groups() {
        let lines = [line("main\t1\tinfra\tc:x"), line("main\t2\tweb\tc:y")];
        // x at main:2, y at main:1; the restore set infra on main:1, web on main:2
        let g = [(11, "infra".to_owned()), (12, "web".to_owned())];
        let seen = Seen {
            groups: &g,
            from: None,
        };
        // only x is seen yet: its tab has web, which the restore set for a line not settled: it waits, nothing is done
        let panes = [pane("main", 1, 11, 1, ""), pane("main", 2, 12, 2, "x")];
        let (acts, done) = decide(&lines, &[], &[(0, 12)], &panes, &seen);
        assert!(acts.is_empty() && done.is_empty(), "{acts:?} {done:?}");
        // both seen: each takes its own
        let panes = [pane("main", 1, 11, 1, "y"), pane("main", 2, 12, 2, "x")];
        let (acts, done) = decide(&lines, &[], &[(0, 12), (1, 11)], &panes, &seen);
        assert_eq!(acts, [Act::Set(12, 0), Act::Set(11, 1)]);
        assert_eq!(done, [0, 1]);
        // web settled already (the person's since): x's tab keeps it
        let (acts, done) = decide(&lines, &[lines[1].text.clone()], &[(0, 12)], &panes, &seen);
        assert!(acts.is_empty(), "{acts:?}");
        assert_eq!(done, [0]);
    }
}
