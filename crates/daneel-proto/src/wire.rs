use crate::{FIELDS, PROTO, QUESTION_CUT, QUESTION_MOST, US};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub version: String,
    pub capabilities: Vec<String>,
}

impl Agent {
    pub fn can(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|c| c == capability)
    }
}

/// Identifies one run of a tmux server: pane ids are only meaningful within it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub pid: u32,
    pub start_time: u64,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pane {
    pub session: String,
    pub window_index: u32,
    pub window_id: u32,
    pub pane_id: u32,
    pub window_name: String,
    pub command: String,
    /// As the agent hook wrote it; empty when it is not a plain word. `daneel-core` gives it a meaning.
    pub state: String,
    pub claude_session: String,
    pub opencode_session: String,
    pub window_active: bool,
    pub pane_active: bool,
    /// Clients attached to the session.
    pub attached: u32,
    /// Unix time of the last output in the window.
    pub activity: u64,
    pub path: String,
    pub title: String,
    /// `snapshot2` (DEAD_FIELD): the pane is dead, kept by remain-on-exit; false from `snapshot`, which does not say.
    pub dead: bool,
    /// `snapshot2` (AGENT_START): its start command names an agent; `None` from `snapshot`, which does not say: never read as "no agent".
    pub agent_start: Option<bool>,
    /// `snapshot3` (FRONT_ASKED): what leads the terminal's foreground is alone in its process group (a shell at its prompt: the agent ended or
    /// is stopped), `Some(false)` when the group has more (a wrapper's shell running the agent); `None` where it was not looked at (`-`) and
    /// from `snapshot` and `snapshot2`, which do not say.
    pub front_alone: Option<bool>,
    /// `snapshot4` (GROUP_FIELD): the window's group as the agent's tmux holds it, empty for none; `None` from the snapshots before, which do
    /// not say. Cleaned as every text field; the name rule is the client's (group.rs).
    pub group: Option<String>,
    /// `snapshot5` (QUESTION_TAIL): the question an asking pane's agent wrote into `@claude_q`, one cleaned line of at most 120 characters, whole
    /// words; `None` when empty (no question, or the pane does not ask) and from the snapshots before. Conversation text: shown only where the client's setting
    /// says so, never logged, never in the inbox report.
    pub question: Option<String>,
    /// `snapshot6` and `snapshot7` (ROLES_FIELD): the pane's `@daneel_roles` as it came, `Some("")` for none, `None` from the snapshots before
    /// (which do not say). Not cleaned: the client takes it only whole, by its own rules (daneel-client roles.rs `parse_value`), and anything
    /// else as no value.
    pub roles: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub agent: Agent,
    /// `None`: no tmux server is running.
    pub server: Option<Server>,
    pub panes: Vec<Pane>,
    /// Lines that are not a valid record. They are left out, never guessed at.
    pub rejected: usize,
    /// `usage`: this machine's Daneel service's use per Claude session, weighted sums of the last 3 and 24 hours. Taken only from a DOWN
    /// answer (that verb runs no tmux); a U line in an answer of a running server is rejected, as before the verb (`?N`).
    pub usage: Vec<Use>,
    /// `find`: the conversations that hold the words, newest first, at most MAX_FOUND; only from a DOWN answer, as `usage`'s.
    pub found: Vec<Found>,
    /// `find`: what it did not read (`L` line): none found is not "nothing" then.
    pub unread: Option<Unread>,
    /// `usage2`: the plan's limits as that machine's status line wrote them within the last 30 minutes (`M` line), the line as it is, of
    /// its own alphabet only (digits, `h`, `d`, `.`, blank; at most LIMITS_MOST bytes): daneel-client's limits.rs parses it. Only from a
    /// DOWN answer, once.
    pub limits: Option<String>,
}

/// The longest `M` line's text the agent sends (limits_line).
pub const LIMITS_MOST: usize = 80;

/// One conversation `find` found: its id (a lowercase UUID), the message's timestamp and folder as the transcript says them, and the text round
/// the first word. That is conversation text that may hold secrets, far more of it than is shown so that they can be told: it goes through
/// daneel-core's redact::around (daneel-transport find.rs) and nowhere else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub session: String,
    pub time: String,
    pub folder: String,
    pub window: Window,
}

/// A piece of a message's text, cut before the first word's place: what is before it and what is from it on, and what was left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub before: String,
    pub rest: String,
    /// `s`, `e`: there is text before the piece, after it.
    pub cut_start: bool,
    pub cut_end: bool,
    /// `k`: the piece starts inside a private key block.
    pub in_key: bool,
}

/// What `find` did not read: `read` of `all` transcripts were read (the newest first), of `ends` of them only the end; `more`: some could not
/// be listed or read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unread {
    pub read: u64,
    pub all: u64,
    pub ends: u64,
    pub more: bool,
}

/// The longest side of a window taken: the agent's FIND_EDGE, which an awk that counts characters may make four times as many bytes.
const MAX_WINDOW: usize = 4 * 4096;

/// At most this many conversations in a `find` answer (the agent prints no more).
pub const MAX_FOUND: usize = 20;

/// One session's use, as the `usage` verb says it: its conversation id (a lowercase UUID) and two weighted sums (relative units: only shares
/// of them are shown).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Use {
    pub session: String,
    pub h3: u64,
    pub h24: u64,
}

/// At most this many sessions in a `usage` answer (the agent prints no more).
pub const MAX_USES: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireError {
    /// Not an agent's answer at all.
    NotAgent,
    /// The agent speaks a protocol this client does not.
    Protocol(u32),
    /// The answer ends before its END line, or goes on after it.
    Truncated,
    /// The agent reported an error.
    Agent(String),
}

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WireError::NotAgent => f.write_str("the answer is not from daneel-agent"),
            WireError::Protocol(p) => write!(
                f,
                "the agent speaks protocol {p}, this client speaks {PROTO}"
            ),
            WireError::Truncated => f.write_str("the agent's answer is incomplete"),
            WireError::Agent(code) => write!(f, "the agent reported: {code}"),
        }
    }
}

impl std::error::Error for WireError {}

/// Longest text field kept, in bytes.
const MAX_TEXT: usize = 512;

/// More panes than this in one answer are rejected.
pub const MAX_PANES: usize = 4096;

/// A value no pane could have known when it chose its title or path. `RandomState` is seeded by the operating system.
pub fn nonce() -> String {
    use std::hash::{BuildHasher, Hasher, RandomState};
    format!("{:016x}", RandomState::new().build_hasher().finish())
}

pub fn parse(out: &[u8], nonce: &str) -> Result<Reply, WireError> {
    let text = String::from_utf8_lossy(out);
    let mut lines = text.split('\n');
    let head = lines.next().unwrap_or("");
    if let Some(code) = head.strip_prefix("ERR ") {
        return Err(if is_token(code, 64) {
            WireError::Agent(code.to_owned())
        } else {
            WireError::NotAgent
        });
    }
    let (agent, server) = header(head)?;
    let mut reply = Reply {
        agent,
        server,
        panes: Vec::new(),
        rejected: 0,
        usage: Vec::new(),
        found: Vec::new(),
        unread: None,
        limits: None,
    };
    loop {
        // The last piece, after the final newline, is empty; running out of pieces is a missing END.
        let l = lines.next().ok_or(WireError::Truncated)?;
        if l.strip_prefix("END ") == Some(nonce) {
            break;
        }
        if let Some(u) = l.strip_prefix('U').and_then(|l| l.strip_prefix(nonce)) {
            match u.strip_prefix(US).and_then(usage_line) {
                Some(u) if reply.server.is_none() && reply.usage.len() < MAX_USES => {
                    reply.usage.push(u)
                }
                _ => reply.rejected += 1,
            }
            continue;
        }
        if let Some(f) = l.strip_prefix('F').and_then(|l| l.strip_prefix(nonce)) {
            match f.strip_prefix(US).and_then(found_line) {
                Some(f) if reply.server.is_none() && reply.found.len() < MAX_FOUND => {
                    reply.found.push(f)
                }
                _ => reply.rejected += 1,
            }
            continue;
        }
        if let Some(f) = l.strip_prefix('L').and_then(|l| l.strip_prefix(nonce)) {
            match f.strip_prefix(US).and_then(unread_line) {
                Some(u) if reply.server.is_none() && reply.unread.is_none() => {
                    reply.unread = Some(u)
                }
                _ => reply.rejected += 1,
            }
            continue;
        }
        if let Some(m) = l.strip_prefix('M').and_then(|l| l.strip_prefix(nonce)) {
            match m.strip_prefix(US).filter(|m| {
                !m.is_empty()
                    && m.len() <= LIMITS_MOST
                    && m.bytes()
                        .all(|b| b.is_ascii_digit() || b"hd. ".contains(&b))
            }) {
                Some(m) if reply.server.is_none() && reply.limits.is_none() => {
                    reply.limits = Some(m.to_owned())
                }
                _ => reply.rejected += 1,
            }
            continue;
        }
        let fields = l.strip_prefix('P').and_then(|l| l.strip_prefix(nonce));
        match fields.and_then(|f| f.strip_prefix(US)).and_then(pane) {
            Some(p) if reply.server.is_some() && reply.panes.len() < MAX_PANES => {
                reply.panes.push(p)
            }
            _ => reply.rejected += 1,
        }
    }
    if lines.next() != Some("") || lines.next().is_some() {
        return Err(WireError::Truncated);
    }
    Ok(reply)
}

/// `SESSION US TIME US FOLDER US FLAGS US BEFORE US REST`: a lowercase UUID, a timestamp of digits and `T Z : . + -` (or none), a text field,
/// some of the letters `s e k`, and the window's two halves.
fn found_line(line: &str) -> Option<Found> {
    let mut f = line.split(US);
    let session = f.next()?;
    let time = f.next()?;
    let folder = f.next()?;
    let flags = f.next()?;
    let before = f.next()?;
    let rest = f.next()?;
    (is_uuid(session)
        && f.next().is_none()
        && time.len() <= 40
        && time
            .bytes()
            .all(|b| b.is_ascii_digit() || b"TZ:.+-".contains(&b))
        && flags.bytes().all(|b| b"sek".contains(&b))
        && before.len() <= MAX_WINDOW
        && rest.len() <= MAX_WINDOW)
        .then(|| Found {
            session: session.to_owned(),
            time: time.to_owned(),
            folder: clean(folder),
            window: Window {
                before: shown(before),
                rest: shown(rest),
                cut_start: flags.contains('s'),
                cut_end: flags.contains('e'),
                in_key: flags.contains('k'),
            },
        })
}

/// `READ US ALL US ENDS US MORE`.
fn unread_line(line: &str) -> Option<Unread> {
    let mut f = line.split(US);
    let read = uint(f.next()?)?;
    let all = uint(f.next()?)?;
    let ends = uint(f.next()?)?;
    let more = match f.next()? {
        "0" => false,
        "1" => true,
        _ => return None,
    };
    (f.next().is_none() && ends <= read && read <= all).then_some(Unread {
        read,
        all,
        ends,
        more,
    })
}

/// A lowercase UUID: 8-4-4-4-12 hex digits.
fn is_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, &c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_digit() || (b'a'..=b'f').contains(&c)
            }
        })
}

/// `SESSION US H3 US H24`: a lowercase UUID and two numbers, nothing else (a line of another shape is rejected, never read in part).
fn usage_line(line: &str) -> Option<Use> {
    let mut f = line.split(US);
    let session = f.next()?;
    let uuid = is_uuid(session);
    let h3 = uint(f.next()?)?;
    let h24 = uint(f.next()?)?;
    (uuid && f.next().is_none() && h3 <= h24).then(|| Use {
        session: session.to_owned(),
        h3,
        h24,
    })
}

fn header(line: &str) -> Result<(Agent, Option<Server>), WireError> {
    let mut w = line.split(' ');
    if w.next() != Some("DANEEL") {
        return Err(WireError::NotAgent);
    }
    let proto = w.next().and_then(uint).ok_or(WireError::NotAgent)?;
    if proto != u64::from(PROTO) {
        return Err(WireError::Protocol(
            u32::try_from(proto).unwrap_or(u32::MAX),
        ));
    }
    let rest = (|| {
        let version = w.next().filter(|v| is_token(v, 32))?.to_owned();
        let capabilities = w
            .next()?
            .split(',')
            .map(|c| is_token(c, 32).then(|| c.to_owned()))
            .collect::<Option<_>>()?;
        let server = match w.next()? {
            "DOWN" => None,
            "UP" => Some(Server {
                pid: u32::try_from(uint(w.next()?)?).ok()?,
                start_time: uint(w.next()?)?,
                version: w.next().filter(|v| is_token(v, 32))?.to_owned(),
            }),
            _ => return None,
        };
        w.next().is_none().then_some((
            Agent {
                version,
                capabilities,
            },
            server,
        ))
    })();
    rest.ok_or(WireError::NotAgent)
}

fn pane(line: &str) -> Option<Pane> {
    let mut f = line.split(US);
    let mut next = || f.next();
    let num = |s: &str| u32::try_from(uint(s)?).ok();
    let pane = Pane {
        session: clean(next()?),
        window_index: num(next()?)?,
        window_id: num(next()?.strip_prefix('@')?)?,
        pane_id: num(next()?.strip_prefix('%')?)?,
        window_name: clean(next()?),
        command: clean(next()?),
        state: word(next()?, b":"),
        claude_session: word(next()?, b"-_"),
        opencode_session: word(next()?, b"-_"),
        window_active: flag(next()?)?,
        pane_active: flag(next()?)?,
        attached: num(next()?)?,
        activity: uint(next()?)?,
        path: clean(next()?),
        title: clean(next()?),
        dead: false,
        agent_start: None,
        front_alone: None,
        group: None,
        question: None,
        roles: None,
    };
    // `snapshot`'s 15 fields, `snapshot2`'s two more, `snapshot3`'s three more, `snapshot4`'s four more, `snapshot5`'s five more, or `snapshot6`'s
    // and `snapshot7`'s six more; any other count is no record
    match (
        f.next(),
        f.next(),
        f.next(),
        f.next(),
        f.next(),
        f.next(),
        f.next(),
    ) {
        (None, ..) => Some(pane),
        (Some(dead), Some(start), None, ..) => Some(Pane {
            dead: flag(dead)?,
            agent_start: Some(flag(start)?),
            ..pane
        }),
        (Some(dead), Some(start), Some(own), group, question, roles, None) => Some(Pane {
            dead: flag(dead)?,
            agent_start: Some(flag(start)?),
            front_alone: if own == "-" { None } else { Some(flag(own)?) },
            // Some(""): snapshot4 said no group; None: a snapshot that does not say
            group: group.map(clean),
            question: question.map(question_text).filter(|q| !q.is_empty()),
            roles: roles.map(str::to_owned),
            ..pane
        }),
        _ => None,
    }
}

const _: () = assert!(
    FIELDS.len() == 15,
    "pane() reads exactly the fields the agent sends"
);

/// A question as the row may show it: cleaned as every text field, blanks at its ends dropped, at most QUESTION_MOST characters (the agent cuts it
/// there; an agent of another make may not). A cut one loses its last word before anything looks for secrets in it: half a token is under the
/// length, or without the `@host`, that the patterns ask for. One of exactly the bound counts as cut, by the hook that wrote it.
fn question_text(s: &str) -> String {
    let (s, marked) = match s.strip_suffix(QUESTION_CUT) {
        Some(s) => (s, true),
        None => (s, false),
    };
    // counted as it came: blanks and what is dropped below were of the text that was cut
    let mut kept = match s.char_indices().nth(QUESTION_MOST) {
        Some((i, _)) => s.get(..i).unwrap_or(""),
        None => s,
    };
    if marked || kept.chars().count() == QUESTION_MOST {
        kept = kept.trim_end_matches(|c| !ends_word(c));
    }
    // an invisible character is dropped, not drawn: as U+FFFD inside a token it would hide it from the redactor
    let seen: String = kept.chars().filter(|c| !invisible(*c)).collect();
    clean(seen.trim()).trim().to_owned()
}

/// A blank, or the punctuation of the scripts that are written without blanks.
fn ends_word(c: char) -> bool {
    c.is_whitespace() || matches!(c, '、' | '。' | '，' | '！' | '？' | '：' | '；')
}

/// Plain decimal digits only (`str::parse` also takes a leading `+`).
fn uint(s: &str) -> Option<u64> {
    if s.bytes().all(|b| b.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}

fn flag(s: &str) -> Option<bool> {
    match s {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

/// Letters, digits and `.`, `_`, `-`, starting with a letter or digit.
/// A word of letters, digits and `._-`, as an agent's `ERR` codes are.
pub fn is_token(s: &str, max: usize) -> bool {
    s.len() <= max && is_word(s, b"._-")
}

fn is_word(s: &str, also: &[u8]) -> bool {
    s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || also.contains(&b))
}

/// States and session ids end up in commands: one word that cannot be read as an option or a path, or nothing.
fn word(s: &str, also: &[u8]) -> String {
    if s.len() <= 64 && is_word(s, also) {
        s.to_owned()
    } else {
        String::new()
    }
}

/// Free text: what could act on a terminal or reorder the line becomes U+FFFD, and the length is bounded.
pub fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len().min(MAX_TEXT));
    for c in s.chars() {
        let c = if hostile(c) { '\u{fffd}' } else { c };
        if out.len() + c.len_utf8() > MAX_TEXT {
            break;
        }
        out.push(c);
    }
    out
}

/// `clean` of a text whose length was looked at already, with its line breaks (U+001E on the wire).
fn shown(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{1e}' => '\n',
            c if hostile(c) => '\u{fffd}',
            c => c,
        })
        .collect()
}

/// Control characters (C0, DEL, C1), line and paragraph separators, and the invisible characters that reorder or hide text.
fn hostile(c: char) -> bool {
    c.is_control()
        || invisible(c)
        || matches!(
            c,
            '\u{115f}' | '\u{1160}' | '\u{2028}' | '\u{2029}' | '\u{3164}'
        )
}

/// Of those, the ones that take no room.
fn invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e0fff}')
}
