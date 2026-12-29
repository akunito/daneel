//! Roles on a session: a role of `roles.<name>` given to a conversation, or taken from it, by a person's click or a shell's
//! `daneel role`. Kept by conversation, as the private marks are (private.rs): a record a (conversation, role), on or off, with a stamp (so that
//! assigning machine's clock, ms), in the client service's state folder (`roles`, a line each: `c:ID` or `o:ID`, TAB, the role, TAB, `+STAMP`
//! or `-STAMP`, TAB, when a poll last showed the conversation), and on the pane that shows that conversation as `@daneel_roles`
//! (`pane_value`). Every machine's service merges what it reads record by record, the newest stamp winning (`merge`), so a role set on one
//! machine is known on the others and comes back after a restart of Daneel, of the terminal server or of the session (same conversation id).
//!
//! Only names, on or off and stamps are kept or carried: a role's texts are this machine's configuration's, never a pane's or the wire's, so
//! that nothing that can write a pane or answer a poll puts its own words into a session's context. A role of one holder ends every older holder when it is given (`settle`): the newest assignment wins, also when
//! a machine that was off comes back with an older one.
//!
//! Nothing here runs a program or reaches a pane: it keeps records and says what a pane's option should be (`tests/guards.rs`
//! `roles_never_type_into_a_pane`).

use daneel_core::config::{RoleDef, valid_role_name};
use std::path::PathBuf;

/// The file's name in the state folder.
pub(crate) const FILE: &str = "roles";

/// The texts the agent's prompt hook tells a session (`daneel-agent prompt-hook`), in the state folder beside `roles`: written whole, 0600, at
/// every start of the service (a reload is a start), from this machine's configuration alone. The hook never takes a text from a pane.
pub(crate) const TEXTS_FILE: &str = "role-texts";

/// The folder of what the prompt hook refused while a role held its session: a file a Claude session (`SESSION`, then `SESSION.told` once the
/// session was told how many), lines `KIND<TAB>UNIX<TAB>JSON` (`task`, `peer` or `other`; the prompt's first 2000 characters as one JSON
/// string, or where the hook found no jq the payload itself), at most 50, 0600.
pub(crate) const HELD_DIR: &str = "held";

/// One prompt the hook held, for the person (`daneel role held`): untyped input, never shown to a session.
#[derive(Debug, PartialEq, Eq)]
pub struct HeldPrompt {
    pub session: String,
    /// `task` (a background task's result, lost to the session), `peer` (another session's message) or `other`.
    pub kind: String,
    pub at: i64,
    pub text: String,
    /// The session was told how many were held (the hold ended since).
    pub told: bool,
}

/// What the hook held, oldest first; a file or line that is not as the hook writes it is left out.
pub fn held_prompts() -> Vec<HeldPrompt> {
    let Some(dir) = crate::terminal::state_path(HELD_DIR) else {
        return Vec::new();
    };
    held_in(&dir)
}

fn held_in(dir: &std::path::Path) -> Vec<HeldPrompt> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let name = e.file_name();
        let Some(name) = name.to_str() else { continue };
        let (session, told) = match name.strip_suffix(".told") {
            Some(s) => (s, true),
            None => (name, false),
        };
        if !crate::private::id_ok(session) {
            continue;
        }
        // 50 lines of 2000 characters, each written as JSON (at most 12 bytes a character)
        let Ok(m) = e.metadata() else { continue };
        if !m.is_file() || m.len() > 2 << 20 {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(e.path()) else {
            continue;
        };
        for l in text.lines() {
            let mut f = l.splitn(3, '\t');
            let (Some(kind), Some(at), Some(json)) = (f.next(), f.next(), f.next()) else {
                continue;
            };
            if !matches!(kind, "task" | "peer" | "other") {
                continue;
            }
            let (Ok(at), Ok(v)) = (at.parse::<i64>(), daneel_json::parse(json)) else {
                continue;
            };
            // the hook's string, or without jq there the whole payload, whose prompt is taken
            let Some(t) = v
                .as_str()
                .or_else(|| v.get("prompt").and_then(daneel_json::Value::as_str))
            else {
                continue;
            };
            out.push(HeldPrompt {
                session: session.to_owned(),
                kind: kind.to_owned(),
                at,
                text: t.chars().take(2000).collect(),
                told,
            });
        }
    }
    out.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.session.cmp(&b.session)));
    out
}

/// That file: `daneel-role-texts 1`, then `NAME<TAB>GAINED<TAB>LOST` for every role (empty for none: the hook then says its fixed sentence).
/// A name or a text never holds a tab or a line end (`valid_role_name`, `valid_role_text`).
pub(crate) fn texts(defs: &[RoleDef]) -> String {
    let mut s = String::from("daneel-role-texts 1\n");
    for d in defs {
        s.push_str(&d.name);
        s.push('\t');
        s.push_str(d.gained.as_deref().unwrap_or(""));
        s.push('\t');
        s.push_str(d.lost.as_deref().unwrap_or(""));
        s.push('\n');
    }
    s
}
const HEADER: &str = "daneel-roles 1";
/// Records kept at most: a new one past them is refused, never one dropped to make room.
pub(crate) const MOST: usize = 512;
/// More than MOST of the longest line (an id of 64, a role of 24 four-byte characters, two numbers of 20): a larger file is not read.
const BYTES_MOST: u64 = 128 * 1024;
/// A record no poll of any host has shown its conversation for this long ends, on or off, so that ended conversations do not fill MOST; an
/// off is kept as long, so that an older on coming back from a machine that was off loses to it. Seconds.
pub(crate) const EXPIRE_AFTER: i64 = 90 * 86_400;
/// When a seen conversation's time is written again (as private.rs).
const SEEN_STEP: i64 = 86_400;
/// A pane's option, as `to_write` writes it: `c:ID` or `o:ID`, then `%STAMP+NAME`, `%STAMP!NAME` (on, and it holds) or `%STAMP-NAME` a role. `%` is in no role's name
/// (`valid_group`) and no id; the conversation goes first so that a new conversation in the same pane (`/clear`) never takes the old one's.
pub(crate) const OPTION: &str = "@daneel_roles";
/// A pane's value at most, in bytes: a value longer than this from a pane is not read.
pub(crate) const VALUE_MOST: usize = 2048;
/// Past every stamp (2^53 ms, about the year 287 000): a stamp at it or past it, from the file or a pane, is no record (a set clamps to it, so
/// a person's set is always past every record), so that a forged stamp at the top
/// of u64 cannot hold a role where a person's set (one past what it must beat) could no longer win (audit).
pub(crate) const STAMP_MOST: u64 = 1 << 53;
/// How far ahead of this machine's clock a stamp read from a pane may be (ms): a day, more than any clock skew between machines.
const AHEAD_MOST: u64 = 86_400_000;

/// A conversation as a record names it: Claude Code's (`c:`) or OpenCode's (`o:`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Conv {
    pub(crate) claude: bool,
    pub(crate) id: String,
}

impl Conv {
    pub(crate) fn parse(s: &str) -> Option<Self> {
        let (kind, id) = s.split_at_checked(2)?;
        match kind {
            "c:" | "o:" if crate::private::id_ok(id) => Some(Conv {
                claude: kind == "c:",
                id: id.to_owned(),
            }),
            _ => None,
        }
    }

    /// Its id, as a pane's option holds it.
    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn text(&self) -> String {
        format!("{}:{}", if self.claude { 'c' } else { 'o' }, self.id)
    }

    /// A pane's conversation (OpenCode's wins, as an ask names it), when it has one the agent would keep.
    pub(crate) fn of(p: &daneel_proto::Pane) -> Option<Self> {
        let (claude, id) = if !p.opencode_session.is_empty() {
            (false, p.opencode_session.as_str())
        } else {
            (true, p.claude_session.as_str())
        };
        crate::private::id_ok(id).then(|| Conv {
            claude,
            id: id.to_owned(),
        })
    }

    /// Whether the pane holds this conversation, as `of` names a pane's; no allocation (it runs for every record and pane of a poll).
    pub(crate) fn holds(&self, p: &daneel_proto::Pane) -> bool {
        if p.opencode_session.is_empty() {
            self.claude && self.id == p.claude_session
        } else {
            !self.claude && self.id == p.opencode_session
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Record {
    conv: Conv,
    role: String,
    on: bool,
    /// Unix ms of the assignment, on the machine that made it.
    stamp: u64,
    /// Unix seconds a poll last showed the conversation (or the record came).
    seen: i64,
}

/// MOST records already: the new one is refused.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Full;

/// One role's state on a pane, as `pane_value` writes it and `parse_value` reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub(crate) role: String,
    pub(crate) on: bool,
    pub(crate) stamp: u64,
    /// Written `!NAME`: on, of a role that holds by the configuration of the machine that wrote it.
    pub(crate) held: bool,
}

/// An entry's sign: `!` on and held, `+` on, `-` off.
fn sign(on: bool, held: bool) -> char {
    match (on, held) {
        (true, true) => '!',
        (true, false) => '+',
        (false, _) => '-',
    }
}

/// A pane's `@daneel_roles` read: its conversation and its roles, or `None` when any part is not as `pane_value` writes it (too long, an
/// id the agent would not keep, a name that breaks the role name rule (`valid_role_name`), a stamp that is not digits, a role twice). All or nothing: a value that
/// is not ours says nothing.
pub(crate) fn parse_value(v: &str) -> Option<(Conv, Vec<Said>)> {
    if v.len() > VALUE_MOST {
        return None;
    }
    let mut f = v.split('%');
    let conv = Conv::parse(f.next()?)?;
    let mut out: Vec<Said> = Vec::new();
    for e in f {
        let digits = e.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || digits > 20 {
            return None;
        }
        let (stamp, rest) = e.split_at(digits);
        let stamp = stamp.parse::<u64>().ok().filter(|t| *t < STAMP_MOST)?;
        let (on, held, role) = match rest.split_at_checked(1)? {
            ("+", r) => (true, false, r),
            ("!", r) => (true, true, r),
            ("-", r) => (false, false, r),
            _ => return None,
        };
        if !valid_role_name(role) || out.iter().any(|s| s.role == role) {
            return None;
        }
        out.push(Said {
            role: role.to_owned(),
            on,
            stamp,
            held,
        });
    }
    Some((conv, out))
}

/// What changed for whom: the conversations whose panes' value is now another.
pub(crate) type Moved = Vec<Conv>;

#[derive(Debug, Default)]
pub(crate) struct Roles {
    list: Vec<Record>,
    file: Option<PathBuf>,
    /// Changed since the last `take_write`, or its write failed (`redirty`).
    dirty: bool,
    failing: bool,
    aside: Option<Result<PathBuf, String>>,
    blocked: bool,
    expired: usize,
    /// One more at each change to write (asks.rs `Written` skips an older one).
    generation: u64,
    /// The hosts that answered in this run, and how many there are: records end (`expire`) only once each has answered, so that after a long
    /// stop the first host's poll does not end what another shows.
    answered: Vec<String>,
    hosts: usize,
    /// When each host's latest whole answer was asked for (unix ms, the poll's start): a holder is confirmed once every host was asked after
    /// its stamp (`confirmed`), since any older holder there would have been read and ended by then.
    asked_ms: Vec<(String, u64)>,
    /// The (conversation, role) records a person set on this machine in this run: only for these is a pane's entry more than a day ahead
    /// written over (`to_write`). On every poll that would make a machine whose clock is a day behind fight every other (audit 3).
    set_here: Vec<(Conv, String)>,
}

impl Roles {
    /// The records of the file. One that is unreadable or not ours is never written over: it is moved aside to `roles.bad` (`roles.bad.SECONDS`
    /// when that is taken); when it cannot be moved, nothing is written (`blocked`).
    pub(crate) fn load(file: Option<PathBuf>, now: i64) -> Self {
        let mut r = Roles {
            file,
            ..Roles::default()
        };
        let Some(f) = r.file.clone() else {
            return r;
        };
        let text = match std::fs::symlink_metadata(&f) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return r,
            Ok(meta) if meta.is_file() && meta.len() <= BYTES_MOST => {
                std::fs::read_to_string(&f).ok()
            }
            _ => None,
        };
        match text {
            Some(t) if t.lines().next() == Some(HEADER) => r.parse(&t, now),
            _ => {
                let dir = f.parent().map(PathBuf::from).unwrap_or_default();
                let mut bad = dir.join("roles.bad");
                if bad.exists() {
                    bad = dir.join(format!("roles.bad.{now}"));
                }
                r.aside = Some(match std::fs::rename(&f, &bad) {
                    Ok(()) => Ok(bad),
                    Err(e) => {
                        r.blocked = true;
                        Err(format!("{:?}", e.kind()))
                    }
                });
            }
        }
        r
    }

    fn parse(&mut self, text: &str, now: i64) {
        for l in text.lines().skip(1) {
            if self.list.len() >= MOST {
                break;
            }
            let mut f = l.split('\t');
            let (Some(conv), Some(role), Some(stamp), Some(seen), None) =
                (f.next(), f.next(), f.next(), f.next(), f.next())
            else {
                continue;
            };
            let (Some(conv), true) = (Conv::parse(conv), valid_role_name(role)) else {
                continue;
            };
            let on = match stamp.as_bytes().first() {
                Some(b'+') => true,
                Some(b'-') => false,
                _ => continue,
            };
            let digits =
                |t: &str| !t.is_empty() && t.len() <= 20 && t.bytes().all(|b| b.is_ascii_digit());
            if !digits(&stamp[1..]) || !digits(seen) {
                continue;
            }
            let (Ok(stamp), Ok(seen)) = (stamp[1..].parse::<u64>(), seen.parse::<i64>()) else {
                continue;
            };
            if stamp >= STAMP_MOST {
                continue;
            }
            if self.list.iter().any(|r| r.conv == conv && r.role == role) {
                continue;
            }
            self.list.push(Record {
                conv,
                role: role.to_owned(),
                on,
                stamp,
                seen: seen.min(now),
            });
        }
    }

    fn text(&self) -> String {
        let mut s = String::with_capacity(HEADER.len() + 1 + self.list.len() * 64);
        s.push_str(HEADER);
        s.push('\n');
        for r in &self.list {
            s.push_str(&r.conv.text());
            s.push('\t');
            s.push_str(&r.role);
            s.push('\t');
            s.push(if r.on { '+' } else { '-' });
            s.push_str(&r.stamp.to_string());
            s.push('\t');
            s.push_str(&r.seen.to_string());
            s.push('\n');
        }
        s
    }

    /// How many hosts the service asks.
    pub(crate) fn with_hosts(mut self, n: usize) -> Self {
        self.hosts = n;
        self
    }

    /// A whole answer of `host`: its conversations are seen; once every host has answered in this run, records not seen for long end.
    pub(crate) fn heard(
        &mut self,
        host: &str,
        panes: &[daneel_proto::Pane],
        now: i64,
        asked_ms: Option<u64>,
    ) {
        if !self.answered.iter().any(|h| h == host) {
            self.answered.push(host.to_owned());
        }
        match (self.asked_ms.iter_mut().find(|(h, _)| h == host), asked_ms) {
            (_, None) => {}
            (Some((_, t)), Some(a)) => *t = (*t).max(a),
            (None, Some(a)) => self.asked_ms.push((host.to_owned(), a)),
        }
        self.seen(panes, now);
        if self.answered.len() >= self.hosts {
            self.expire(now);
        }
    }

    /// Whether a holder given its role at `stamp` is sure to be the only one: every host was asked after it by an answer that said its panes'
    /// roles (an older holder on a machine that was off is read, and ended, at that machine's first answer); the caller also checks that no
    /// pane read still shows it on for another conversation (a write that failed). Until then the pill and `daneel role` say not confirmed.
    pub(crate) fn confirmed(&self, stamp: u64) -> bool {
        self.asked_ms.len() >= self.hosts && self.asked_ms.iter().all(|(_, t)| *t > stamp)
    }

    /// What a pane of any machine says of its conversation's roles (`parse_value`'s), merged record by record: only roles of this machine's
    /// configuration, and only stamps no more than a day ahead of this machine's clock (`now_ms`), so that a value written by anything that
    /// can write a pane cannot hold a role past every person's change. The conversations whose value moved.
    pub(crate) fn merge_said(
        &mut self,
        defs: &[RoleDef],
        conv: &Conv,
        said: &[Said],
        now_ms: u64,
        now: i64,
    ) -> Moved {
        let mut moved: Moved = Vec::new();
        for s in said {
            if s.stamp > now_ms.saturating_add(AHEAD_MOST) || !defs.iter().any(|d| d.name == s.role)
            {
                continue;
            }
            if let Ok(m) = self.merge(defs, conv, &s.role, s.on, s.stamp, now) {
                for c in m {
                    if !moved.contains(&c) {
                        moved.push(c);
                    }
                }
            }
        }
        moved
    }

    pub(crate) fn set_aside(&mut self) -> Option<Result<PathBuf, String>> {
        self.aside.take()
    }

    pub(crate) fn blocked(&self) -> bool {
        self.blocked
    }

    /// The write `take_write` gave failed: written again at the next one. Whether it was failing already.
    pub(crate) fn redirty(&mut self) -> bool {
        self.dirty = true;
        self.generation += 1;
        std::mem::replace(&mut self.failing, true)
    }

    pub(crate) fn saved(&mut self) {
        self.failing = false;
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

    /// `daneel role`'s set: the role given to (`on`) or taken from that conversation, at `now_ms` or, when that is not newer, just after what it
    /// must win over (that record, and for an on of a role of one holder its newest holder): a person's set never loses to a clock that went
    /// back or to another machine's that is ahead (audit). It is then a record like any other (`merge`); a role of one holder ends every other
    /// holder's (`settle`). The stamp it took.
    #[allow(
        clippy::too_many_arguments,
        reason = "the record's parts, as merge takes them"
    )]
    pub(crate) fn set(
        &mut self,
        defs: &[RoleDef],
        conv: &Conv,
        role: &str,
        on: bool,
        now_ms: u64,
        now: i64,
    ) -> Result<(Moved, u64), Full> {
        let one = on && defs.iter().any(|d| d.name == role && d.one);
        // a person's set, so already or not: from now on a pane entry of it more than a day ahead is written over (`to_write`)
        let new_here = self.set_here.len() < MOST
            && !self.set_here.iter().any(|(c, r)| c == conv && r == role);
        if new_here {
            self.set_here.push((conv.clone(), role.to_owned()));
        }
        // what is so already changes no record (a double click): its stamp stays, so the session is not told it again; the first such set of
        // a run looks at its panes again all the same, for an entry far ahead there (short look: an off over a pinned !NAME stayed)
        let already = self
            .list
            .iter()
            .find(|r| r.conv == *conv && r.role == role && r.on == on)
            .map(|r| r.stamp);
        if let Some(stamp) = already
            && (!one
                || self
                    .list
                    .iter()
                    .all(|r| r.role != role || !r.on || r.conv == *conv))
        {
            if new_here {
                self.generation += 1;
                return Ok((vec![conv.clone()], stamp));
            }
            return Ok((Vec::new(), stamp));
        }
        let beat = self
            .list
            .iter()
            .filter(|r| r.role == role && (r.conv == *conv || (one && r.on)))
            .map(|r| r.stamp.saturating_add(1))
            .max()
            .unwrap_or(0);
        let stamp = now_ms.max(beat).min(STAMP_MOST);
        self.merge(defs, conv, role, on, stamp, now)
            .map(|moved| (moved, stamp))
    }

    /// A record from anywhere (a set, a pane's value of any machine): kept when no record of that conversation and role is newer; at the
    /// same stamp an off wins over an on (the safe side), and nothing changes between two equal ones. The conversations whose value moved.
    pub(crate) fn merge(
        &mut self,
        defs: &[RoleDef],
        conv: &Conv,
        role: &str,
        on: bool,
        stamp: u64,
        now: i64,
    ) -> Result<Moved, Full> {
        let mut moved = Vec::new();
        match self
            .list
            .iter_mut()
            .find(|r| r.conv == *conv && r.role == role)
        {
            Some(r) => {
                let newer = stamp > r.stamp || (stamp == r.stamp && r.on && !on);
                if !newer {
                    return Ok(moved);
                }
                r.on = on;
                r.stamp = stamp;
                r.seen = r.seen.max(now);
            }
            None => {
                if self.list.len() >= MOST {
                    return Err(Full);
                }
                self.list.push(Record {
                    conv: conv.clone(),
                    role: role.to_owned(),
                    on,
                    stamp,
                    seen: now,
                });
            }
        }
        self.changed();
        moved.push(conv.clone());
        if on && defs.iter().any(|d| d.name == role && d.one) {
            for c in self.settle(role) {
                if !moved.contains(&c) {
                    moved.push(c);
                }
            }
        }
        Ok(moved)
    }

    /// A role of one holder: of its "on" records only the newest stays (at the same stamp, the first conversation by its text); every other
    /// becomes off at the newest's stamp, so that it wins wherever an older on comes back from.
    pub(crate) fn settle(&mut self, role: &str) -> Moved {
        let newest = self
            .list
            .iter()
            .filter(|r| r.role == role && r.on)
            .max_by(|a, b| a.stamp.cmp(&b.stamp).then_with(|| b.conv.cmp(&a.conv)))
            .map(|r| (r.conv.clone(), r.stamp));
        let Some((keep, stamp)) = newest else {
            return Vec::new();
        };
        let mut moved = Vec::new();
        for r in &mut self.list {
            if r.role == role && r.on && r.conv != keep {
                r.on = false;
                r.stamp = stamp;
                moved.push(r.conv.clone());
            }
        }
        if !moved.is_empty() {
            self.changed();
        }
        moved
    }

    /// Every role of one holder settled (`settle`): at load, where the configuration made a role of many holders one of one holder.
    pub(crate) fn settle_all(&mut self, defs: &[RoleDef]) {
        for d in defs.iter().filter(|d| d.one) {
            self.settle(&d.name);
        }
    }

    /// One more at each change: what a pane was given is written again only when this moved (service.rs `roles_onto_panes`).
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// The conversations that hold the role now, newest first.
    pub(crate) fn holders(&self, role: &str) -> Vec<(Conv, u64)> {
        let mut out: Vec<(Conv, u64)> = self
            .list
            .iter()
            .filter(|r| r.role == role && r.on)
            .map(|r| (r.conv.clone(), r.stamp))
            .collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    /// Whether that conversation holds the role.
    pub(crate) fn holds(&self, conv: &Conv, role: &str) -> bool {
        self.list
            .iter()
            .any(|r| r.on && r.role == role && r.conv == *conv)
    }

    /// The pane's `@daneel_roles` for that conversation: every record of it, on or off (an off tells the hook and the other machines it was
    /// taken), by role name; `None` when it has none (the option is unset). An on of a role that `hold`s (roles.<name>.hold) is `!NAME`: Daneel's
    /// own doors refuse a pane whose value has one by that value alone (docs/configuration.md, Roles), in their one condition,
    /// without knowing the configuration.
    #[cfg(test)]
    pub(crate) fn pane_value(&self, conv: &Conv, hold: impl Fn(&str) -> bool) -> Option<String> {
        let mut rs: Vec<&Record> = self.list.iter().filter(|r| r.conv == *conv).collect();
        if rs.is_empty() {
            return None;
        }
        rs.sort_by(|a, b| a.role.cmp(&b.role));
        let mut s = conv.text();
        for r in rs {
            s.push('%');
            s.push_str(&r.stamp.to_string());
            s.push(sign(r.on, r.on && hold(&r.role)));
            s.push_str(&r.role);
        }
        // never past what a reader takes (ROLES_MOST roles of 24 four-byte characters and their stamps fit, about 1950 bytes)
        (s.len() <= VALUE_MOST).then_some(s)
    }

    /// What to write on a pane of `conv` whose value reads `polled` (`""`: unset): `None` while it is not behind the records, else the value
    /// (`Some(None)`: unset). Behind: a record of the conversation it lacks, holds older, holds on where the record is off at the same time,
    /// or holds `+` where this machine's configuration holds (`hold`); an entry more than a day ahead of `now_ms` of a role a person set here
    /// (`set_here`), which no person's change could beat otherwise (re-audit: such an entry was carried for ever; machines' clocks must agree
    /// within a day); a value of another conversation, or not ours. What is
    /// written never takes an entry back: an entry this machine does not keep (a role it does not configure, a record it had no room for) or
    /// keeps older is carried as it is, so two machines that cannot agree stop after one write each (audit: two services whose roles differ
    /// wrote each other's panes at every poll). Records of a role no longer configured are not written. Over a value that is not ours this
    /// writes the bare conversation, which reads as no roles: an unset would show the same value again where it is inherited from the
    /// window, the session or the server (format_find), and be written at every poll. Past VALUE_MOST nothing is written.
    pub(crate) fn to_write(
        &self,
        defs: &[RoleDef],
        conv: &Conv,
        polled: &str,
        now_ms: u64,
        hold: impl Fn(&str) -> bool,
    ) -> Option<Option<String>> {
        let configured = |r: &str| defs.iter().any(|d| d.name == r);
        let ahead = now_ms.saturating_add(AHEAD_MOST);
        let theirs = if polled.is_empty() {
            Some(Vec::new())
        } else {
            parse_value(polled)
                .filter(|(c, _)| c == conv)
                .map(|(_, s)| s)
        };
        let mut behind = theirs.is_none();
        let theirs = theirs.unwrap_or_default();
        // (role, stamp, sign)
        let mut out: Vec<(&str, u64, char)> = Vec::with_capacity(theirs.len() + 2);
        for t in &theirs {
            if configured(&t.role)
                && t.stamp > ahead
                && self.set_here.iter().any(|(c, r)| c == conv && *r == t.role)
            {
                behind = true;
                continue;
            }
            out.push((t.role.as_str(), t.stamp, sign(t.on, t.held)));
        }
        for r in self
            .list
            .iter()
            .filter(|r| r.conv == *conv && configured(&r.role))
        {
            let held = r.on && hold(&r.role);
            let mine = (r.role.as_str(), r.stamp, sign(r.on, held));
            match out.iter_mut().find(|e| e.0 == r.role) {
                None => {
                    behind = true;
                    out.push(mine);
                }
                Some(e) => {
                    let newer = e.1 < r.stamp
                        || (e.1 == r.stamp && e.2 != '-' && !r.on)
                        || (e.1 == r.stamp && e.2 == '+' && held);
                    if newer {
                        behind = true;
                        *e = mine;
                    }
                }
            }
        }
        if !behind {
            return None;
        }
        out.sort_by(|a, b| a.0.cmp(b.0));
        let mut s = conv.text();
        for (role, stamp, sign) in &out {
            s.push('%');
            s.push_str(&stamp.to_string());
            s.push(*sign);
            s.push_str(role);
        }
        (s.len() <= VALUE_MOST).then_some(Some(s))
    }

    /// The conversations a poll showed are seen at `now`; written again at most once a SEEN_STEP each.
    pub(crate) fn seen(&mut self, panes: &[daneel_proto::Pane], now: i64) {
        let mut moved = false;
        for r in &mut self.list {
            if now.saturating_sub(r.seen) < SEEN_STEP {
                continue;
            }
            if panes.iter().any(|p| r.conv.holds(p)) {
                r.seen = now;
                moved = true;
            }
        }
        if moved {
            self.changed();
        }
    }

    /// The records not seen for EXPIRE_AFTER end; `take_expired` counts them for the log.
    pub(crate) fn expire(&mut self, now: i64) {
        let before = self.list.len();
        self.list
            .retain(|r| now.saturating_sub(r.seen) <= EXPIRE_AFTER);
        let gone = before - self.list.len();
        if gone > 0 {
            self.expired += gone;
            self.changed();
        }
    }

    pub(crate) fn take_expired(&mut self) -> usize {
        std::mem::take(&mut self.expired)
    }
}

/// The unix time in ms, a role's stamp.
pub(crate) fn stamp_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(name: &str, one: bool) -> RoleDef {
        RoleDef {
            name: name.into(),
            mark: name[..1].to_uppercase(),
            one,
            gained: None,
            lost: None,
            hold: false,
        }
    }

    fn c(id: &str) -> Conv {
        Conv {
            claude: true,
            id: id.into(),
        }
    }

    fn defs() -> Vec<RoleDef> {
        vec![def("lead", true), def("held", false)]
    }

    #[test]
    fn the_newest_stamp_wins_and_an_off_wins_a_tie() {
        let d = defs();
        let mut r = Roles::default();
        assert_eq!(
            r.set(&d, &c("a"), "held", true, 10, 0),
            Ok((vec![c("a")], 10))
        );
        // older: nothing
        assert_eq!(r.merge(&d, &c("a"), "held", false, 9, 0), Ok(vec![]));
        assert!(r.holds(&c("a"), "held"));
        // the same stamp: an off wins, an on does not
        assert_eq!(r.merge(&d, &c("a"), "held", false, 10, 0), Ok(vec![c("a")]));
        assert!(!r.holds(&c("a"), "held"));
        assert_eq!(r.merge(&d, &c("a"), "held", true, 10, 0), Ok(vec![]));
        assert!(!r.holds(&c("a"), "held"));
        // newer
        assert_eq!(r.merge(&d, &c("a"), "held", true, 11, 0), Ok(vec![c("a")]));
        assert!(r.holds(&c("a"), "held"));
    }

    #[test]
    fn a_role_of_one_holder_ends_the_older_holder() {
        let d = defs();
        let mut r = Roles::default();
        r.set(&d, &c("a"), "lead", true, 10, 0).unwrap();
        let (moved, _) = r.set(&d, &c("b"), "lead", true, 20, 0).unwrap();
        assert_eq!(moved, vec![c("b"), c("a")]);
        assert_eq!(r.holders("lead"), vec![(c("b"), 20)]);
        // the loser's off carries the winner's stamp: the old on, coming back, loses to it
        assert_eq!(
            r.pane_value(&c("a"), |_| false).as_deref(),
            Some("c:a%20-lead")
        );
        // a role of many holders keeps both
        r.set(&d, &c("a"), "held", true, 30, 0).unwrap();
        r.set(&d, &c("b"), "held", true, 31, 0).unwrap();
        assert_eq!(r.holders("held").len(), 2);
    }

    #[test]
    fn a_persons_set_wins_over_a_clock_that_went_back() {
        let d = defs();
        let mut r = Roles::default();
        r.set(&d, &c("a"), "held", true, 100, 0).unwrap();
        // the clock is at 50 now: the off still wins, just after the on
        assert_eq!(
            r.set(&d, &c("a"), "held", false, 50, 0),
            Ok((vec![c("a")], 101))
        );
        assert_eq!(
            r.pane_value(&c("a"), |_| false).as_deref(),
            Some("c:a%101-held")
        );
        // a role of one holder whose holder's machine is ahead: the new holder's stamp is past it, so it holds
        r.merge(&d, &c("x"), "lead", true, 900, 0).unwrap();
        let (moved, stamp) = r.set(&d, &c("b"), "lead", true, 500, 0).unwrap();
        assert_eq!((moved, stamp), (vec![c("b"), c("x")], 901));
        assert_eq!(r.holders("lead"), vec![(c("b"), 901)]);
        // a clock ahead of every record is taken as it is
        assert_eq!(
            r.set(&d, &c("a"), "held", true, 5000, 0).map(|m| m.1),
            Ok(5000)
        );
    }

    #[test]
    fn what_is_so_already_changes_nothing_and_a_stamp_past_the_top_is_no_record() {
        let d = defs();
        let mut r = Roles::default();
        r.set(&d, &c("a"), "lead", true, 10, 0).unwrap();
        assert_eq!(r.set(&d, &c("a"), "lead", true, 99, 0), Ok((vec![], 10)));
        assert_eq!(
            r.set(&d, &c("b"), "held", false, 99, 0).map(|m| m.0),
            Ok(vec![c("b")])
        );
        assert_eq!(r.set(&d, &c("b"), "held", false, 120, 0), Ok((vec![], 99)));
        // a value or a line at the top of u64 is not taken: a person's set always wins
        let top = format!("c:a%{}+lead", u64::MAX);
        assert_eq!(parse_value(&top), None);
        assert!(parse_value(&format!("c:a%{}+lead", STAMP_MOST - 1)).is_some());
        assert!(parse_value(&format!("c:a%{STAMP_MOST}+lead")).is_none());
        // a record just under it still loses to a person's set, which clamps to it
        let mut top = Roles::default();
        top.merge(&d, &c("a"), "held", false, STAMP_MOST - 1, 0)
            .unwrap();
        assert_eq!(
            top.set(&d, &c("a"), "held", true, 5, 0).map(|m| m.1),
            Ok(STAMP_MOST)
        );
        assert!(top.holds(&c("a"), "held"));
        let mut file = Roles::default();
        file.parse(&format!("{HEADER}\nc:a\tlead\t-{}\t0\n", u64::MAX), 0);
        assert_eq!(file.pane_value(&c("a"), |_| false), None);
    }

    #[test]
    fn a_holder_is_confirmed_once_every_host_was_asked_after_it() {
        let d = defs();
        let mut r = Roles::default().with_hosts(2);
        let (_, stamp) = r.set(&d, &c("a"), "lead", true, 100, 0).unwrap();
        assert!(!r.confirmed(stamp), "no host asked yet");
        r.heard("host-a", &[], 0, Some(150));
        assert!(!r.confirmed(stamp), "host-b not asked since");
        r.heard("host-b", &[], 0, Some(90));
        assert!(!r.confirmed(stamp), "host-b asked before the stamp");
        r.heard("host-b", &[], 0, Some(101));
        assert!(r.confirmed(stamp));
    }

    #[test]
    fn another_machines_pane_merges_by_its_records_and_never_from_far_ahead() {
        let d = defs();
        let mut r = Roles::default();
        r.set(&d, &c("a"), "lead", true, 1000, 0).unwrap();
        // another machine gave the role to b later: a loses it
        let (conv, said) = parse_value("c:b%2000+lead").unwrap();
        assert_eq!(
            r.merge_said(&d, &conv, &said, 3000, 0),
            vec![c("b"), c("a")]
        );
        assert_eq!(r.holders("lead"), vec![(c("b"), 2000)]);
        // a role this machine has not, and a stamp more than a day ahead: not taken
        let (conv, said) =
            parse_value(&format!("c:x%2500+other%{}+lead", 3000 + AHEAD_MOST + 1)).unwrap();
        assert_eq!(r.merge_said(&d, &conv, &said, 3000, 0), Vec::<Conv>::new());
        assert_eq!(r.holders("lead"), vec![(c("b"), 2000)]);
        assert_eq!(r.pane_value(&c("x"), |_| false), None);
        // what it already has: nothing moves
        let (conv, said) = parse_value("c:b%2000+lead").unwrap();
        assert_eq!(r.merge_said(&d, &conv, &said, 3000, 0), Vec::<Conv>::new());
    }

    /// What the hook held is read back by session, oldest first, told or not; a line or a file that is not the hook's is left out, and a
    /// payload kept whole (no jq there) gives its prompt.
    #[test]
    fn the_held_prompts_are_read_back_for_the_person() {
        let d = std::env::temp_dir().join(format!("daneel-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("s-1"),
            "task\t20\t\"<task-notification> a\\nb\"\npeer\t10\t\"<cross-session-message>hi\"\nbad\t1\t\"x\"\nother\tx\t\"y\"\nother\t30\t{\"session_id\":\"s-1\",\"prompt\":\"cron tick\"}\n",
        )
        .unwrap();
        std::fs::write(d.join("s-2.told"), "other\t15\t\"later\"\n").unwrap();
        std::fs::write(d.join("not an id"), "other\t1\t\"z\"\n").unwrap();
        let got: Vec<(String, String, i64, String, bool)> = held_in(&d)
            .into_iter()
            .map(|h| (h.session, h.kind, h.at, h.text, h.told))
            .collect();
        let _ = std::fs::remove_dir_all(&d);
        let row = |s: &str, k: &str, at, t: &str, told| {
            (s.to_owned(), k.to_owned(), at, t.to_owned(), told)
        };
        assert_eq!(
            got,
            [
                row("s-1", "peer", 10, "<cross-session-message>hi", false),
                row("s-2", "other", 15, "later", true),
                row("s-1", "task", 20, "<task-notification> a\nb", false),
                row("s-1", "other", 30, "cron tick", false),
            ]
        );
    }

    /// A pane is written only when it is behind the records, and what is written carries every entry this machine does not keep: two machines
    /// whose roles differ stop after one write each (audit: they wrote each other's panes at every poll).
    #[test]
    fn a_pane_is_written_only_when_behind_and_keeps_what_this_machine_does_not() {
        let d = defs();
        let no = |_: &str| false;
        const N: u64 = 1000;
        let mut a = Roles::default();
        a.set(&d, &c("x"), "lead", true, 5, 0).unwrap();
        let mut off = Roles::default();
        off.set(&d, &c("x"), "lead", false, 5, 0).unwrap();
        // another machine's role (`paused`, not configured here) and lead as old as the record: nothing to write
        assert_eq!(a.to_write(&d, &c("x"), "c:x%5+lead%2+paused", N, no), None);
        // lead older there: written, paused carried
        assert_eq!(
            a.to_write(&d, &c("x"), "c:x%1+lead%2+paused", N, no),
            Some(Some("c:x%5+lead%2+paused".to_owned()))
        );
        // lead missing there
        assert_eq!(
            a.to_write(&d, &c("x"), "c:x%2+paused", N, no),
            Some(Some("c:x%5+lead%2+paused".to_owned()))
        );
        assert_eq!(
            a.to_write(&d, &c("x"), "", N, no),
            Some(Some("c:x%5+lead".to_owned()))
        );
        // newer there, within a day: kept, nothing written
        assert_eq!(a.to_write(&d, &c("x"), "c:x%5000+lead", N, no), None);
        // more than a day ahead, of a configured role: no person's change could beat it, so it is written over (re-audit); of a role this
        // machine has not, it is carried
        let far = N + AHEAD_MOST + 1;
        assert_eq!(
            a.to_write(&d, &c("x"), &format!("c:x%{far}!lead"), N, no),
            Some(Some("c:x%5+lead".to_owned()))
        );
        assert_eq!(
            off.to_write(&d, &c("x"), &format!("c:x%{far}+lead"), N, no),
            Some(Some("c:x%5-lead".to_owned()))
        );
        // ...only for a role a person set here: on a poll, a machine whose clock is a day behind carries it (audit 3: else it fought every
        // other machine at every poll), and one that merely merged the record too
        assert_eq!(
            Roles::default().to_write(&d, &c("x"), &format!("c:x%{far}+lead%{far}+paused"), N, no),
            None
        );
        // an off already so, set off again by a person: its panes are looked at again, and the far entry written over
        let mut again = Roles::default();
        again.merge(&d, &c("x"), "lead", false, 5, 0).unwrap();
        assert_eq!(
            again.to_write(&d, &c("x"), &format!("c:x%{far}!lead"), N, no),
            None
        );
        let g = again.generation();
        let (moved, _) = again.set(&d, &c("x"), "lead", false, N, 0).unwrap();
        assert_eq!(moved, vec![c("x")]);
        assert!(again.generation() > g);
        assert_eq!(
            again.to_write(&d, &c("x"), &format!("c:x%{far}!lead"), N, no),
            Some(Some("c:x%5-lead".to_owned()))
        );
        // and a second such set is a double click again
        assert_eq!(
            again.set(&d, &c("x"), "lead", false, N, 0).unwrap().0,
            Vec::<Conv>::new()
        );
        let mut merged = Roles::default();
        merged.merge(&d, &c("x"), "lead", true, 5, 0).unwrap();
        assert_eq!(
            merged.to_write(&d, &c("x"), &format!("c:x%{far}!lead"), N, no),
            None
        );
        // what this machine would add takes the value past what a reader takes: nothing written
        let mut long = String::from("c:x");
        let mut i = 0;
        while long.len() < VALUE_MOST - 5 {
            long.push_str(&format!("%1+r{i:03}"));
            i += 1;
        }
        assert!(parse_value(&long).is_some(), "{}", long.len());
        assert_eq!(a.to_write(&d, &c("x"), &long, N, no), None);

        // at the same time an off wins: off there stays, on there is written off
        assert_eq!(a.to_write(&d, &c("x"), "c:x%5-lead", N, no), None);
        assert_eq!(
            off.to_write(&d, &c("x"), "c:x%5+lead", N, no),
            Some(Some("c:x%5-lead".to_owned()))
        );
        // hold: a `+` where this configuration holds is written `!`; a `!` where it does not stays
        let hold = |r: &str| r == "lead";
        assert_eq!(
            a.to_write(&d, &c("x"), "c:x%5+lead", N, hold),
            Some(Some("c:x%5!lead".to_owned()))
        );
        assert_eq!(a.to_write(&d, &c("x"), "c:x%5!lead", N, no), None);
        assert_eq!(a.to_write(&d, &c("x"), "c:x%5!lead", N, hold), None);
        // a value of another conversation, or not ours: replaced, nothing of it carried
        assert_eq!(
            a.to_write(&d, &c("x"), "c:y%1+paused", N, no),
            Some(Some("c:x%5+lead".to_owned()))
        );
        // not ours, and nothing of this machine's: the bare conversation, which reads as no roles (an unset could show an inherited value
        // again at every poll)
        assert_eq!(
            a.to_write(&d, &c("z"), "junk", N, no),
            Some(Some("c:z".to_owned()))
        );
        assert_eq!(a.to_write(&d, &c("z"), "c:z", N, no), None);
        // a role no longer configured: its record is not written
        let mut gone = Roles::default();
        gone.set(&d, &c("x"), "lead", true, 5, 0).unwrap();
        assert_eq!(gone.to_write(&[], &c("x"), "", N, no), None);
        assert_eq!(a.to_write(&d, &c("z"), "", N, no), None);
        // the other machine, which has paused too, reads what was written and finds nothing to write back
        let mut both = d.clone();
        both.push(def("paused", false));
        let mut b = Roles::default();
        b.set(&both, &c("x"), "paused", true, 2, 0).unwrap();
        let written = a
            .to_write(&d, &c("x"), "c:x%1+lead%2+paused", N, no)
            .unwrap()
            .unwrap();
        let (conv, said) = parse_value(&written).unwrap();
        b.merge_said(&both, &conv, &said, 10, 0);
        assert_eq!(b.to_write(&both, &c("x"), &written, N, no), None);
        assert_eq!(a.to_write(&d, &c("x"), &written, N, no), None);
    }

    #[test]
    fn records_end_only_once_every_host_has_answered() {
        let d = defs();
        let mut r = Roles::default().with_hosts(2);
        r.set(&d, &c("a"), "held", true, 1, 0).unwrap();
        let late = EXPIRE_AFTER + 10;
        // a long stop: the first host's answer, which does not show it, ends nothing
        r.heard("host-a", &[], late, Some(0));
        assert!(r.holds(&c("a"), "held"));
        r.heard("host-a", &[], late, Some(0));
        assert!(r.holds(&c("a"), "held"), "the same host twice is still one");
        // the second host shows it: seen, kept
        let shown = crate::private::tests::pane(1, 1, "a", "");
        r.heard("host-b", std::slice::from_ref(&shown), late, Some(0));
        assert!(r.holds(&c("a"), "held"));
        // shown by none for long, now that both answered: it ends
        r.heard("host-a", &[], late + EXPIRE_AFTER + 1, Some(0));
        assert!(!r.holds(&c("a"), "held"));
        assert_eq!(r.take_expired(), 1);
    }

    #[test]
    fn a_pane_holds_the_conversation_an_ask_names() {
        let p = crate::private::tests::pane(1, 1, "a", "");
        assert!(c("a").holds(&p) && !c("b").holds(&p));
        // OpenCode's wins, as Conv::of has it
        let both = crate::private::tests::pane(1, 1, "a", "ses_o");
        assert!(!c("a").holds(&both));
        let o = Conv {
            claude: false,
            id: "ses_o".into(),
        };
        assert!(o.holds(&both) && !o.holds(&p));
        assert_eq!(Conv::of(&both), Some(o));
    }

    #[test]
    fn a_role_of_many_holders_made_one_settles_at_load() {
        let mut d = defs();
        let mut r = Roles::default();
        r.set(&d, &c("a"), "held", true, 1, 0).unwrap();
        r.set(&d, &c("b"), "held", true, 2, 0).unwrap();
        d[1].one = true;
        r.settle_all(&d);
        assert_eq!(r.holders("held"), vec![(c("b"), 2)]);
    }

    #[test]
    fn a_machine_that_comes_back_with_an_older_holder_loses() {
        let d = defs();
        let mut r = Roles::default();
        // b was given the role here while the machine of a was off; then a's pane is read with its older on
        r.set(&d, &c("b"), "lead", true, 20, 0).unwrap();
        let moved = r.merge(&d, &c("a"), "lead", true, 10, 0).unwrap();
        assert!(moved.contains(&c("a")), "{moved:?}");
        assert_eq!(r.holders("lead"), vec![(c("b"), 20)]);
        assert_eq!(
            r.pane_value(&c("a"), |_| false).as_deref(),
            Some("c:a%20-lead")
        );
        // and one that comes back with a newer one wins
        let moved = r.merge(&d, &c("x"), "lead", true, 30, 0).unwrap();
        assert_eq!(moved, vec![c("x"), c("b")]);
        assert_eq!(r.holders("lead"), vec![(c("x"), 30)]);
    }

    #[test]
    fn a_panes_value_is_read_back_whole_or_not_at_all() {
        let d = defs();
        let mut r = Roles::default();
        r.set(&d, &c("a-1"), "held", true, 5, 0).unwrap();
        r.set(&d, &c("a-1"), "lead", false, 7, 0).unwrap();
        let v = r.pane_value(&c("a-1"), |_| false).unwrap();
        assert_eq!(v, "c:a-1%5+held%7-lead");
        let (conv, said) = parse_value(&v).unwrap();
        assert_eq!(conv, c("a-1"));
        assert_eq!(
            said,
            vec![
                Said {
                    role: "held".into(),
                    on: true,
                    stamp: 5,
                    held: false
                },
                Said {
                    role: "lead".into(),
                    on: false,
                    stamp: 7,
                    held: false
                }
            ]
        );
        // a role's name with a blank inside is a group name
        assert!(parse_value("o:ses_1%3+my role").is_some());
        for bad in [
            "",
            "c:",
            "x:abc%1+held",
            "c:a b%1+held",
            "c:abc%+held",
            "c:abc%1held",
            "c:abc%1*held",
            "c:abc%1+",
            "c:abc%1+ held",
            "c:abc%1+he#ld",
            "c:abc%1+held;",
            "c:abc%1+held%2-held",
            "c:abc%123456789012345678901+held",
            "c:abc%1+free text that is no group name because it is far too long",
        ] {
            assert_eq!(parse_value(bad), None, "{bad:?}");
        }
        assert_eq!(
            parse_value(&format!("c:a%1+{}", "p".repeat(VALUE_MOST))),
            None
        );
        // no record: no value
        assert_eq!(r.pane_value(&c("zz"), |_| false), None);
    }

    #[test]
    fn the_records_are_bounded() {
        let d = defs();
        let mut r = Roles::default();
        for i in 0..MOST {
            r.set(&d, &c(&format!("a{i}")), "held", true, 1, 0).unwrap();
        }
        assert_eq!(
            r.set(&d, &c("one-more"), "held", true, 2, 0).map(|_| ()),
            Err(Full)
        );
        // one that is there already still changes
        assert!(r.set(&d, &c("a0"), "held", false, 2, 0).is_ok());
    }

    #[test]
    fn a_record_not_seen_for_90_days_ends() {
        let d = defs();
        let mut r = Roles::default();
        r.set(&d, &c("a"), "held", true, 1, 0).unwrap();
        r.set(&d, &c("b"), "held", false, 1, 0).unwrap();
        let shown = crate::private::tests::pane(1, 1, "a", "");
        r.seen(std::slice::from_ref(&shown), EXPIRE_AFTER);
        r.expire(EXPIRE_AFTER + 1);
        assert_eq!(r.take_expired(), 1);
        assert!(r.holds(&c("a"), "held"));
        assert_eq!(r.pane_value(&c("b"), |_| false), None);
    }

    #[test]
    fn the_file_brings_them_back_and_a_foreign_one_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("daneel-roles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join(FILE);
        let d = defs();
        let mut r = Roles::load(Some(f.clone()), 100);
        r.set(&d, &c("a"), "lead", true, 9, 100).unwrap();
        r.set(&d, &c("b"), "my role", false, 8, 100).unwrap();
        let (_, text, to) = r.take_write().unwrap();
        assert_eq!(r.take_write(), None, "written once");
        std::fs::write(&to, &text).unwrap();
        let back = Roles::load(Some(f.clone()), 200);
        assert_eq!(back.holders("lead"), vec![(c("a"), 9)]);
        assert_eq!(
            back.pane_value(&c("b"), |_| false).as_deref(),
            Some("c:b%8-my role")
        );
        // lines that are not ours are skipped, a file that is not ours is moved aside and never written over
        std::fs::write(
            &f,
            format!("{HEADER}\nc:a\the#ld\t+1\t0\nnope\nc:a\theld\t*1\t0\nc:a\theld\t++1\t0\nc:a\theld\t+1\t+0\n"),
        )
        .unwrap();
        assert_eq!(Roles::load(Some(f.clone()), 1).list.len(), 0);
        std::fs::write(&f, "something else\n").unwrap();
        let mut moved = Roles::load(Some(f.clone()), 1);
        assert_eq!(moved.set_aside(), Some(Ok(dir.join("roles.bad"))));
        assert!(!f.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
