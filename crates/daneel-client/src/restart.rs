//! Restart in place (plans' restart-in-place.md): what a Claude conversation's transcript says that a resume does not give back by itself, and
//! what ends with that Claude. Read whole, as a stream: `<session>.jsonl` and its sub-agents' `<session>/subagents/agent-*.jsonl` (a
//! sub-agent's tool calls are only there: measured on 2.1.358 by the audit); only the lines that hold one of the markers are parsed.
//! Measured on 2.1.354 (lab, fake API): every assistant line has `requestedModel`, `message.model`, `effort`, `isSidechain`; a
//! `permission-mode` line comes with the first prompt after each start (not at the start itself: 30 Dec, a resumed one) and at each change; a CronCreate's result says "Scheduled … task ID … Session-only (… dies when Claude
//! exits)", a ScheduleWakeup is a session cron too; a background Agent or Bash says "Async agent launched" or "Command running in background
//! with ID" in its result and ends with a notice `<task-notification>…<tool-use-id>ID</tool-use-id>…`, as a user line's whole text, or a
//! queued one's (`queue-operation`), or in an attachment (2.1.358, the audit). This route is the weaker one: it counts what was ever started
//! in the conversation, before a resume too, so a session that ever set a wakeup is refused by it; the turn record (`record_of`) decides
//! where it is this turn's. Nothing of a line's text is kept but those fields, and nothing of it is ever said.

use std::io::{BufRead, Read};

/// The transcript and its sub-agents' are read whole, however big (9 of the 19 sessions in real use on a person's machine are past 256
/// MiB: the audit of 30 Dec), as a stream, but for this long at most: past it nothing is said (and the restart refused). Measured on 30
/// Dec in release on a laptop with other work running, over the 40 transcripts there past 64 MiB: the slowest 8.9 s (a 212 MiB one and
/// its sub-agents; most lines with a marker are parsed), 350 MiB with 519 sub-agents 8.0 s, 396 MiB 0.4 s; at most 28 MB of memory; every
/// blob scanned for its end since (the audit of c0344723, M2). `Reader::finish` after it is not timed: bounded by IDS_MOST (background
/// × ended compares at worst: about 1e9 short ones, seconds; not measured).
pub const READ_FOR: std::time::Duration = std::time::Duration::from_secs(30);
/// Ids of crons, deletes and background starts kept at most over all files (each a tool_use id, about 30 bytes): more refuses.
pub const IDS_MOST: usize = 1 << 16;
/// A line longer than this is not parsed, and counted as unread: its markers may stand past any prefix (an assistant line's `"type"` comes
/// after its content: the audit, 2.1.358). The memory bound: the line read (LINE_MOST and its newline), the last main assistant line's
/// copy (as long), and one line's parse tree (some times the line's length: not measured), so about three LINE_MOST and that tree at worst;
/// the ids besides (IDS_MOST). Measured on 30 Dec over 21 GB of transcripts: 3 lines past 4 MiB that are no API request's copy, the largest
/// 14 MiB (a sub-agent's user line); none past 16 MiB.
pub const LINE_MOST: usize = 32 << 20;
/// Sub-agents' transcripts read at most; more refuses (the time bound is the real one: 519 of them beside a session in real use, measured
/// on 30 Dec).
pub const SUBAGENTS_MOST: usize = 8192;
/// How a copy of an API request begins (`api-request-blob`: its `type` first, measured on 256 of 256 such lines of a session in real use, 30
/// Dec; up to 8 MiB each with screenshots in its tool results, so under LINE_MOST). The reader handles no such type, so one is skipped
/// without its parse, but only where its object closes at the line's end: a blob cut by a crash takes the next record onto its line (the
/// audit of c0344723, M2), and that line is read as any other. One past LINE_MOST is unread, as any other.
const BLOB: &[u8] = br#"{"type":"api-request-blob","#;

/// Whether `line` (without its newline) is one JSON object that closes at its end, strings and their escapes followed; no allocation. A
/// string's closing quote is followed by `:`, `,`, `}` or `]` in JSON: a blob cut inside a string turns the scan's string state round, and
/// the record joined after it then fails at its first quote (`{"t`), whatever its text holds (the re-audit of 0886fb3f, 1).
fn closes_at_end(line: &[u8]) -> bool {
    let end = line
        .iter()
        .rposition(|b| !b.is_ascii_whitespace())
        .map_or(0, |i| i + 1);
    let (mut depth, mut in_str, mut esc, mut closed) = (0u32, false, false, false);
    for (i, &b) in line[..end].iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
                closed = true;
            }
            continue;
        }
        if closed && !b.is_ascii_whitespace() {
            if !matches!(b, b':' | b',' | b'}' | b']') {
                return false;
            }
            closed = false;
        }
        match b {
            b'"' => in_str = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
                if depth == 0 {
                    return i + 1 == end;
                }
            }
            _ => {}
        }
    }
    false
}

/// What the transcript says, as far as a restart needs it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// Of the last assistant line of the main chain (`isSidechain` false) of the session's own file.
    pub requested_model: Option<String>,
    pub effort: Option<String>,
    /// Of the last `permission-mode` line.
    pub mode: Option<String>,
    /// CronCreate calls with no CronDelete of their id that worked, ScheduleWakeup calls (no delete names one), and background starts with no
    /// end notice.
    pub crons: usize,
    pub wakeups: usize,
    pub background: usize,
    /// A line too long or not JSON among those that may hold a marker: what it said is not known.
    pub unread: usize,
    /// The latest time (Unix seconds) of an assistant line with a tool call, in any of the files; `i64::MAX` where one's time cannot be read.
    pub last_tool_at: Option<i64>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Unreadable {
    /// Not read within READ_FOR.
    TooSlow,
    /// More sub-agents' files, or more ids, than are kept.
    TooMany,
    Io,
}

/// The first place of `needle` in `hay`.
fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    let (&first, rest) = needle.split_first()?;
    let mut at = 0;
    while let Some(i) = hay[at..].iter().position(|&b| b == first) {
        let p = at + i;
        if hay[p + 1..].starts_with(rest) {
            return Some(p);
        }
        at = p + 1;
    }
    None
}

fn has(hay: &[u8], needle: &[u8]) -> bool {
    find(hay, needle).is_some()
}

const NOTICE: &str = "<task-notification>";
/// Whether any of MARKERS is in `hay`: one pass, each byte that begins a marker tried against the markers that begin with it (nine passes
/// were most of the time on lines without one).
fn any_marker(hay: &[u8]) -> bool {
    const FIRST: [bool; 256] = {
        let mut t = [false; 256];
        let mut i = 0;
        while i < MARKERS.len() {
            t[MARKERS[i][0] as usize] = true;
            i += 1;
        }
        t
    };
    hay.iter().enumerate().any(|(i, &b)| {
        FIRST[b as usize] && MARKERS.iter().any(|m| m[0] == b && hay[i..].starts_with(m))
    })
}

/// Any of these in a line makes it parsed; a line with none says nothing a restart needs.
const MARKERS: [&[u8]; 9] = [
    br#""type":"assistant""#,
    br#""type":"permission-mode""#,
    b"<task-notification>",
    b"Scheduled ",
    b"CronCreate",
    b"CronDelete",
    b"ScheduleWakeup",
    b"run_in_background",
    b"background",
];

/// The reader's state across the session's files.
#[derive(Default)]
pub struct Reader {
    seen: Seen,
    /// Past this the reading stops: TooSlow (None: no bound, tests).
    until: Option<std::time::Instant>,
    lines: u32,
    /// Bytes read since the clock was looked at.
    since: usize,
    last_main: Option<Vec<u8>>,
    /// CronCreate's tool_use id, whether its result came, and the cron id it names (a result with none: a cron not known, counted).
    crons: Vec<(String, bool, Option<String>)>,
    /// CronDelete's tool_use id and the cron id it names; the ids whose delete's result was no error.
    deleting: Vec<(String, String)>,
    deleted: Vec<String>,
    /// tool_use ids of background starts (by their input or their result's words), and the ids a notice ended.
    background: Vec<String>,
    ended: Vec<String>,
    line: Vec<u8>,
}

impl Reader {
    /// A reader that stops at `until`.
    pub fn until(until: std::time::Instant) -> Self {
        Reader {
            until: Some(until),
            ..Reader::default()
        }
    }

    fn late(&self) -> bool {
        self.until.is_some_and(|u| std::time::Instant::now() >= u)
    }

    /// Reads `r` to its end; `main`: the session's own file (its last main line gives the model). Until the reader's time is up.
    pub fn feed(&mut self, mut r: impl BufRead, main: bool) -> Result<(), Unreadable> {
        loop {
            self.line.clear();
            // a line through a limit: never more of it in memory than LINE_MOST and its newline; the rest of a longer one is skipped
            let n = (&mut r)
                .take(LINE_MOST as u64 + 1)
                .read_until(b'\n', &mut self.line)
                .map_err(|_| Unreadable::Io)?;
            if n == 0 {
                return Ok(());
            }
            // the clock every 256 lines and each MiB read (a line may be 32 MiB: the audit of c0344723, L1, and its re-audit); a long
            // line's skip below looks at it as it goes
            self.lines = self.lines.wrapping_add(1);
            self.since += n;
            if self.lines.is_multiple_of(256) || self.since >= 1 << 20 {
                self.since = 0;
                if self.late() {
                    return Err(Unreadable::TooSlow);
                }
            }
            if self.line.last() != Some(&b'\n') && n > LINE_MOST {
                loop {
                    let buf = r.fill_buf().map_err(|_| Unreadable::Io)?;
                    if buf.is_empty() {
                        break;
                    }
                    let (used, end) = match buf.iter().position(|&b| b == b'\n') {
                        Some(i) => (i + 1, true),
                        None => (buf.len(), false),
                    };
                    r.consume(used);
                    if self.late() {
                        return Err(Unreadable::TooSlow);
                    }
                    if end {
                        break;
                    }
                }
                self.seen.unread += 1;
                // what it said is not known: it may be a tool call after the record
                self.seen.last_tool_at = Some(i64::MAX);
                if main {
                    self.last_main = Some(Vec::new());
                }
                continue;
            }
            if self.line.starts_with(BLOB)
                && closes_at_end(self.line.strip_suffix(b"\n").unwrap_or(&self.line))
            {
                continue;
            }
            // a result names its call only by id: a line that names a cron call's id still waiting for its result is read too
            let pending = |id: &str| !id.is_empty() && has(&self.line, id.as_bytes());
            if !any_marker(&self.line)
                && !self.crons.iter().any(|(t, came, _)| !came && pending(t))
                && !self.deleting.iter().any(|(t, _)| pending(t))
            {
                continue;
            }
            let body = self.line.strip_suffix(b"\n").unwrap_or(&self.line);
            let Ok(v) = daneel_json::parse_bytes(body) else {
                self.seen.unread += 1;
                // what it said is not known: it may be a tool call after the record
                self.seen.last_tool_at = Some(i64::MAX);
                if main && has(body, br#""assistant""#) {
                    self.last_main = Some(Vec::new());
                }
                continue;
            };
            self.line_of(&v, main);
            let kept = self.crons.len()
                + self.deleting.len()
                + self.deleted.len()
                + self.background.len()
                + self.ended.len();
            if kept > IDS_MOST {
                return Err(Unreadable::TooMany);
            }
        }
    }

    fn line_of(&mut self, v: &daneel_json::Value, main: bool) {
        let kind = s(v.get("type")).unwrap_or("");
        match kind {
            "permission-mode" if main => {
                self.seen.mode = s(v.get("permissionMode")).map(str::to_owned);
                return;
            }
            "queue-operation" => {
                if let Some(t) = s(v.get("content")) {
                    self.notice(t);
                }
                return;
            }
            "attachment" => {
                // where 2.1.358 puts a notice in an attachment is not measured here: any string of it that is a notice
                if let Some(a) = v.get("attachment") {
                    self.notices_in(a, 0);
                }
                return;
            }
            "assistant" | "user" => {}
            _ => return,
        }
        let content = v
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_array())
            .unwrap_or(&[]);
        if kind == "assistant" {
            if main && v.get("isSidechain").and_then(|x| x.as_bool()) == Some(false) {
                self.last_main = Some(self.line.clone());
            }
            if content.iter().any(|b| s(b.get("type")) == Some("tool_use")) {
                let at = s(v.get("timestamp")).and_then(unix_of).unwrap_or(i64::MAX);
                self.seen.last_tool_at = self.seen.last_tool_at.max(Some(at));
            }
            for b in content {
                if s(b.get("type")) != Some("tool_use") {
                    continue;
                }
                let id = s(b.get("id")).unwrap_or("").to_owned();
                let input = b.get("input");
                match s(b.get("name")).unwrap_or("") {
                    "CronCreate" => self.crons.push((id, false, None)),
                    "ScheduleWakeup" => self.seen.wakeups += 1,
                    "CronDelete" => {
                        if let Some(c) = s(input.and_then(|i| i.get("id"))) {
                            self.deleting.push((id, c.to_owned()));
                        }
                    }
                    "Monitor" => self.background.push(id),
                    _ if input
                        .and_then(|i| i.get("run_in_background"))
                        .and_then(|x| x.as_bool())
                        == Some(true) =>
                    {
                        self.background.push(id);
                    }
                    _ => {}
                }
            }
            return;
        }
        // a user line: a notice as its whole text, or tool results
        if let Some(t) = s(v.get("message").and_then(|m| m.get("content"))) {
            self.notice(t);
            return;
        }
        for b in content {
            if s(b.get("type")) != Some("tool_result") {
                continue;
            }
            let Some(tool) = s(b.get("tool_use_id")) else {
                continue;
            };
            let error = b.get("is_error").and_then(|x| x.as_bool()) == Some(true);
            let text = result_text(b.get("content"));
            // a create that failed made no cron; a delete is looked at once, its result is not looked for again
            if let Some(at) = self
                .crons
                .iter()
                .position(|(t, came, _)| !came && t == tool)
            {
                if error {
                    self.crons.swap_remove(at);
                } else {
                    let id = text.as_deref().and_then(cron_id);
                    self.crons[at] = (tool.to_owned(), true, id);
                }
            }
            if let Some(at) = self.deleting.iter().position(|(t, _)| t == tool) {
                let (_, c) = self.deleting.swap_remove(at);
                if !error {
                    self.deleted.push(c);
                }
            }
            // a command sent to the background with no flag (Ctrl+B, not measured) says it so in its result, as a flagged one does
            if !error
                && text.as_deref().is_some_and(|t| {
                    t.starts_with("Command running in background with ID")
                        || t.starts_with("Async agent launched")
                })
                && !self.background.iter().any(|b| b == tool)
            {
                self.background.push(tool.to_owned());
            }
        }
    }

    /// Strings of an attachment that are notices, a few levels down.
    fn notices_in(&mut self, v: &daneel_json::Value, depth: u32) {
        if depth > 4 {
            return;
        }
        if let Some(t) = v.as_str() {
            self.notice(t);
        } else if let Some(a) = v.as_array() {
            for x in a {
                self.notices_in(x, depth + 1);
            }
        } else if let Some(o) = v.as_object() {
            for (_, x) in o {
                self.notices_in(x, depth + 1);
            }
        }
    }

    /// A notice ends the background start its `<tool-use-id>` names: only a text that begins with the notice and says a `<status>`.
    fn notice(&mut self, t: &str) {
        // its header only, a tag a line before any output (measured on 2.1.354: task-id, tool-use-id, output-file, status, summary, then
        // the note and the result): a watched log that quotes a notice ends nothing. A final status only (a Monitor's events may come as
        // notices while it runs): `completed` measured; the others as Claude Code names an end, not measured
        let mut lines = t.trim_start().lines();
        if lines.next() != Some(NOTICE) {
            return;
        }
        let (mut id, mut fin) = (None, false);
        for l in lines {
            let tag = |name: &str| {
                l.strip_prefix(&format!("<{name}>"))
                    .and_then(|r| r.strip_suffix(&format!("</{name}>")))
            };
            if let Some(v) = tag("tool-use-id") {
                id.get_or_insert(v);
            } else if let Some(v) = tag("status") {
                fin = matches!(v, "completed" | "failed" | "killed" | "stopped");
            } else if tag("task-id").is_none()
                && tag("output-file").is_none()
                && tag("summary").is_none()
            {
                break;
            }
        }
        if let (Some(id), true) = (id, fin) {
            self.ended.push(id.to_owned());
        }
    }

    pub fn finish(mut self) -> Seen {
        let (deleted, ended) = (&self.deleted, &self.ended);
        self.seen.crons = self
            .crons
            .iter()
            .filter(|(_, _, c)| !c.as_ref().is_some_and(|c| deleted.contains(c)))
            .count();
        self.seen.background = self
            .background
            .iter()
            .filter(|b| !ended.contains(b))
            .count();
        if let Some(l) = self.last_main.filter(|l| !l.is_empty())
            && let Ok(v) = daneel_json::parse_bytes(l.strip_suffix(b"\n").unwrap_or(&l))
        {
            let s = |v: Option<&daneel_json::Value>| v.and_then(|x| x.as_str()).map(str::to_owned);
            self.seen.requested_model = s(v.get("requestedModel"));
            self.seen.effort = s(v.get("effort"));
        }
        self.seen
    }
}

/// `2026-12-29T17:51:43.426Z` (the transcripts' `timestamp`, UTC: measured on 2.1.354) as Unix seconds; anything else is None.
pub fn unix_of(t: &str) -> Option<i64> {
    let b = t.as_bytes();
    if b.len() < 20
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || !t.ends_with('Z')
    {
        return None;
    }
    let n = |r: std::ops::Range<usize>| t.get(r)?.parse::<i64>().ok();
    let (y, m, d, hh, mm, ss) = (
        n(0..4)?,
        n(5..7)?,
        n(8..10)?,
        n(11..13)?,
        n(14..16)?,
        n(17..19)?,
    );
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    // days from the civil date (Howard Hinnant's algorithm)
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// A field's string, if it is one.
fn s(x: Option<&daneel_json::Value>) -> Option<&str> {
    x.and_then(daneel_json::Value::as_str)
}

/// One file read whole as the session's own (tests, and a session with no sub-agents), within READ_FOR.
pub fn read(r: impl BufRead) -> Result<Seen, Unreadable> {
    read_within(r, READ_FOR)
}

/// `read`, within `d`.
pub fn read_within(r: impl BufRead, d: std::time::Duration) -> Result<Seen, Unreadable> {
    let mut rd = Reader::until(std::time::Instant::now() + d);
    rd.feed(r, true)?;
    Ok(rd.finish())
}

/// A tool result's text: a string, or the text blocks of an array.
fn result_text(c: Option<&daneel_json::Value>) -> Option<String> {
    let c = c?;
    if let Some(s) = c.as_str() {
        return Some(s.to_owned());
    }
    let mut out = String::new();
    for b in c.as_array()? {
        if let Some(t) = b.get("text").and_then(|t| t.as_str()) {
            out.push_str(t);
        }
    }
    Some(out)
}

/// The id in "Scheduled one-shot task fd429b32 (…" (2.1.354's words: measured): the word after "task ", hex.
fn cron_id(text: &str) -> Option<String> {
    let rest = &text[text.find("Scheduled ")?..];
    let rest = &rest[rest.find(" task ")? + 6..];
    let id: String = rest.chars().take_while(char::is_ascii_hexdigit).collect();
    (id.len() >= 6 && id.len() <= 32).then_some(id)
}

/// What one tmux call says of the pane, as `pane_format` asks it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PaneSaid {
    pub dead: bool,
    pub view: bool,
    /// `#{pane_current_command}`: the foreground program's name.
    pub command: String,
    /// `#{window_id}`, `@N`: the pane may have been moved to another window since the poll.
    pub window: String,
    pub state: String,
    pub session: String,
    pub opencode: String,
    pub moving: String,
    pub stop: String,
    pub prompt: String,
}

/// The fields of `PaneSaid`, in this order, tab between them (a view as `own::VIEW_PANE` tells one). An option with a tab in it makes another
/// count of fields, one with a newline a second line: `pane_said` refuses the whole answer either way.
pub fn pane_format() -> String {
    format!(
        "#{{pane_dead}}\t#{{?{},1,0}}\t#{{pane_current_command}}\t#{{window_id}}\t#{{@claude}}\t#{{@claude_session}}\t#{{@opencode_session}}\t#{{@daneel_moving}}\t#{{@daneel_stop}}\t#{{@daneel_prompt}}",
        crate::own::VIEW_PANE
    )
}

/// `pane_format`'s answer, or None where it is not one.
pub fn pane_said(line: &str) -> Option<PaneSaid> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    if line.contains(['\n', '\r']) {
        return None;
    }
    let f: Vec<&str> = line.split('\t').collect();
    let [
        dead,
        view,
        command,
        window,
        state,
        session,
        opencode,
        moving,
        stop,
        prompt,
    ] = f[..]
    else {
        return None;
    };
    Some(PaneSaid {
        dead: dead == "1",
        view: view == "1",
        command: command.to_owned(),
        window: window.to_owned(),
        state: state.to_owned(),
        session: session.to_owned(),
        opencode: opencode.to_owned(),
        moving: moving.to_owned(),
        stop: stop.to_owned(),
        prompt: prompt.to_owned(),
    })
}

/// The prompt box as a capture of the pane's screen shows it (measured on 2.1.354: typed text follows `❯` and a no-break space in the default
/// colour; a dialog shows `enter to confirm` and `esc to …`; the free prompt's footer `? for shortcuts` or the mode line; a turn that runs
/// shows the same empty box and mode line, with `esc to interrupt` in the footer below the box). No prompt suggestion appeared in the lab, so
/// text there, whatever it is, is unsent text (2.1.358 shows `Press up to edit queued messages` there with a queue, and `Send a message to
/// try again` after an API error: read as text, refused, the safe side; a queue's screen is a turn first).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Free,
    Typed,
    Dialog,
    /// A turn runs: a Stop another hook blocked goes on so, its record written and the pane done (the audit of the hook's wiring).
    Turn,
    Unknown,
}

pub fn input_of(screen: &str) -> Input {
    if screen.contains("enter to confirm")
        || screen.contains("esc to cancel")
        || screen.contains("esc to exit")
    {
        return Input::Dialog;
    }
    let footer = screen.lines().any(|l| {
        l.contains("? for shortcuts") || l.contains("mode on") || l.contains("(shift+tab to cycle)")
    });
    // read from the bottom: the footer's lines come before the box's, taken without their blanks (a footer a narrow pane wrapped, not
    // measured: about 62 columns at 2.1.354); then the 30 lines above the box for a spinner's line, a glyph, a blank and a `…` in what
    // follows (`✶ Galloping…` mid-turn, measured; `✻ Compacting conversation…`, a task list of its own between it and the box;
    // `✻ Crunched for 0s · done` and `✻ Waiting for …` after a turn have none): a cover for the screens no capture has (a build with the
    // hint in the spinner line), refused, which is the safe side; 2.1.358's screens in tests: `screens-2.1.358`
    let mut lines = screen.lines().rev();
    let mut below = Vec::new();
    let prompt = loop {
        let Some(l) = lines.next() else {
            return Input::Unknown;
        };
        if let Some(p) = l.trim_start().strip_prefix("❯\u{a0}") {
            break p;
        }
        below.push(l);
    };
    // in the screen's order, so that a wrapped footer joins up
    let below: String = below
        .iter()
        .rev()
        .flat_map(|l| l.chars())
        .filter(|c| !c.is_whitespace())
        .collect();
    let spinner = lines.take(30).any(|l| {
        let mut c = l.trim_start().chars();
        matches!(c.next(), Some('·' | '✢' | '✳' | '✶' | '✻' | '✽' | '*'))
            && c.next() == Some(' ')
            && c.as_str().contains('…')
    });
    if spinner || below.contains("esctointerrupt") {
        return Input::Turn;
    }
    if !prompt.trim().is_empty() {
        return Input::Typed;
    }
    if footer { Input::Free } else { Input::Unknown }
}

/// A turn's record on the pane (`@daneel_stop`, the agent's prompt hook), taken only where it is this conversation's and of its last prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// When the hook wrote it (Unix seconds).
    pub at: i64,
    pub model: String,
    pub effort: String,
    pub mode: String,
    pub background: u32,
    pub crons: u32,
}

/// The record if it is `1 EPOCH SESSION PROMPT MODEL EFFORT MODE BG CRONS WINDOW` of `session` and its prompt is `prompt`'s (`SESSION ID`).
pub fn record_of(stop: &str, prompt: &str, session: &str) -> Result<Record, &'static str> {
    if stop.is_empty() {
        return Err("no_record");
    }
    let w: Vec<&str> = stop.split(' ').collect();
    let [one, at, s, pid, model, effort, mode, bg, crons, _window] = w[..] else {
        return Err("bad_record");
    };
    if one != "1" {
        return Err("bad_record");
    }
    if s != session || prompt != format!("{session} {pid}") {
        return Err("stale_record");
    }
    let n = |x: &str| x.parse::<u32>().map_err(|_| "bad_record");
    Ok(Record {
        at: at.parse().map_err(|_| "bad_record")?,
        model: model.to_owned(),
        effort: effort.to_owned(),
        mode: mode.to_owned(),
        background: n(bg)?,
        crons: n(crons)?,
    })
}

/// Everything a restart is decided by, read before anything is done.
#[derive(Debug, Default)]
pub struct Facts {
    pub pane: Option<PaneSaid>,
    pub held: bool,
    pub stopped: bool,
    pub transcript: Option<Result<Seen, Unreadable>>,
    pub input: Option<Input>,
    /// settings.json's `model` (the saved default: the only place a `[1m]` was kept, measured).
    pub settings_model: Option<String>,
    /// What the checks began on, for their last look before the TERM.
    pub seal: Seal,
}

/// A file by its path, length and last change.
type FileMark = (std::path::PathBuf, u64, Option<std::time::SystemTime>);

/// What a restart's checks began on, taken before the transcript is read (a turn may run while it is read, up to READ_FOR): the pane's
/// state, conversation, turn's record, prompt and window as `gather` read them, and the transcript's files, its sub-agents' too, by length
/// and last change, in order (their count with them). `again` compares with it last before the TERM (the audit of the upgrade, 30 Dec, M1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seal {
    pane: [String; 5],
    files: Vec<FileMark>,
}

impl Seal {
    /// The session's own file's length as sealed (and seen again by the last look), if it could be looked at.
    fn main_len(&self) -> Option<u64> {
        self.files.first().map(|f| f.1).filter(|&l| l != u64::MAX)
    }

    fn pane_of(p: &PaneSaid) -> [String; 5] {
        [
            p.state.clone(),
            p.session.clone(),
            p.stop.clone(),
            p.prompt.clone(),
            p.window.clone(),
        ]
    }
}

/// The session's file and its sub-agents' (`agent-*.jsonl`, by name), each by length and last change (a file that cannot be looked at:
/// `u64::MAX` and none, never equal to one that can).
fn files_of(main: &std::path::Path) -> Vec<FileMark> {
    let mark = |p: std::path::PathBuf| {
        let (len, at) = std::fs::symlink_metadata(&p)
            .map_or((u64::MAX, None), |m| (m.len(), m.modified().ok()));
        (p, len, at)
    };
    let mut subs: Vec<std::path::PathBuf> =
        std::fs::read_dir(main.with_extension("").join("subagents"))
            .map(|d| {
                d.flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .map(|n| n.to_string_lossy())
                            .is_some_and(|n| n.starts_with("agent-") && n.ends_with(".jsonl"))
                    })
                    .collect()
            })
            .unwrap_or_default();
    subs.sort();
    let mut out = Vec::with_capacity(subs.len() + 1);
    out.push(mark(main.to_path_buf()));
    out.extend(subs.into_iter().map(mark));
    out
}

/// The decision: each check with its answer, what would be given back, and the first refusal.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Decision {
    pub checks: Vec<(&'static str, String)>,
    pub give: Vec<(&'static str, String)>,
    pub refused: Option<&'static str>,
    /// The permission mode the resume must come back with (a resume keeps it by itself: measured), for the compare after it.
    pub mode: Option<String>,
}

/// A model's word without a suffix in brackets.
fn base(m: &str) -> &str {
    m.find('[').map_or(m, |i| &m[..i])
}

/// The words a resume is given back by flag: a model, an effort. 1 to 64 of the record's word rule.
fn word_ok(w: &str) -> bool {
    // the first byte a letter or digit: a word that begins with - would be read as a flag
    w.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && w.len() <= 64
        && w.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-[]".contains(&b))
}

pub fn decide(f: &Facts) -> Decision {
    let mut d = Decision::default();
    let check = |d: &mut Decision, name: &'static str, ok: bool, said: String| {
        d.checks.push((name, said));
        if !ok && d.refused.is_none() {
            d.refused = Some(name);
        }
    };
    let Some(p) = &f.pane else {
        check(&mut d, "pane", false, "not on this machine".into());
        return d;
    };
    check(
        &mut d,
        "pane",
        !p.dead,
        if p.dead { "dead".into() } else { "here".into() },
    );
    check(
        &mut d,
        "view",
        !p.view,
        if p.view {
            "a view of another machine".into()
        } else {
            "no".into()
        },
    );
    // the agent's rule (paste's): claude by name, bwrap only with a conversation id; a pane whose Claude crashed keeps its options and its
    // last screen, and runs a shell then (the audit)
    let running = p.command == "claude" || p.command == "bwrap";
    let claude = running && !p.session.is_empty() && p.opencode.is_empty();
    check(
        &mut d,
        "agent",
        claude,
        if claude {
            "Claude".into()
        } else if !running {
            "no Claude runs there".into()
        } else if p.opencode.is_empty() {
            "none".into()
        } else {
            "OpenCode".into()
        },
    );
    let idle = matches!(p.state.as_str(), "idle" | "done");
    check(
        &mut d,
        "state",
        idle,
        if p.state.is_empty() {
            "none said".into()
        } else if p.state.len() <= 32
            && p.state
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b":_-".contains(&b))
        {
            p.state.clone()
        } else {
            "other".into()
        },
    );
    check(
        &mut d,
        "moving",
        p.moving.is_empty(),
        if p.moving.is_empty() {
            "no".into()
        } else {
            "a move's mark".into()
        },
    );
    check(
        &mut d,
        "held",
        !f.held,
        if f.held {
            "held messages not yet told".into()
        } else {
            "none".into()
        },
    );
    check(
        &mut d,
        "stopped",
        !f.stopped,
        if f.stopped {
            "a restart failed: a person must look first (daneel restart clear)".into()
        } else {
            "no".into()
        },
    );
    let input = f.input.unwrap_or(Input::Unknown);
    check(
        &mut d,
        "input",
        input == Input::Free,
        match input {
            Input::Free => "free".into(),
            Input::Typed => "unsent text".into(),
            Input::Dialog => "a dialog".into(),
            Input::Turn => "a turn runs".into(),
            Input::Unknown => "not seen".into(),
        },
    );
    let seen = match &f.transcript {
        Some(Ok(s)) => Some(s),
        _ => None,
    };
    // a turn that no prompt started (a cron's, a notice's: whether they fire UserPromptSubmit is not measured) and that wrote no Stop (Esc)
    // leaves the record looking like this turn's: a tool call after it in the transcript says it is not
    let record = match record_of(&p.stop, &p.prompt, &p.session) {
        Ok(r) if seen.is_some_and(|s| s.last_tool_at.is_some_and(|t| t > r.at)) => {
            Err("a tool call after it")
        }
        r => r,
    };
    check(
        &mut d,
        "transcript",
        seen.is_some(),
        match &f.transcript {
            None => "none".into(),
            Some(Err(Unreadable::TooSlow)) => format!("not read within {} s", READ_FOR.as_secs()),
            Some(Err(Unreadable::TooMany)) => "too many sub-agents or entries".into(),
            Some(Err(Unreadable::Io)) => "unreadable".into(),
            Some(Ok(_)) => "read".into(),
        },
    );
    check(
        &mut d,
        "record",
        true,
        match &record {
            Ok(_) => "this turn's".into(),
            Err(e) => (*e).into(),
        },
    );
    let Some(seen) = seen else { return d };
    // this turn's record has Claude's own lists (its sub-agents' work, every cron and wakeup that is live now): they decide alone; without
    // one, the transcript, which counts all that was ever started and cannot see everything
    let (crons, bg) = match &record {
        Ok(r) => (r.crons as usize, r.background as usize),
        Err(_) => {
            check(&mut d, "unread", seen.unread == 0, seen.unread.to_string());
            (seen.crons + seen.wakeups, seen.background)
        }
    };
    check(&mut d, "crons", crons == 0, crons.to_string());
    check(&mut d, "background", bg == 0, bg.to_string());
    // the model, the effort, the mode: the record where there is one, else the transcript; both there and differing: refused
    let pick = |rec: Option<&str>, tr: Option<&str>| -> Result<String, ()> {
        match (rec, tr) {
            (Some(r), Some(t)) if base(r) != base(t) => Err(()),
            (Some(r), _) => Ok(r.to_owned()),
            (None, Some(t)) => Ok(t.to_owned()),
            (None, None) => Err(()),
        }
    };
    let r = record.as_ref().ok();
    let model = pick(r.map(|r| r.model.as_str()), seen.requested_model.as_deref());
    let effort = pick(r.map(|r| r.effort.as_str()), seen.effort.as_deref());
    let mode = pick(r.map(|r| r.mode.as_str()), seen.mode.as_deref());
    // a bracketed word of the same model kept in settings.json is that word whole: the transcript and Stop keep no suffix (measured)
    let model = model.map(|m| match f.settings_model.as_deref() {
        Some(s) if s.contains('[') && base(s) == base(&m) && !m.contains('[') => s.to_owned(),
        _ => m,
    });
    for (name, v) in [("model", &model), ("effort", &effort), ("mode", &mode)] {
        let ok = v.as_ref().is_ok_and(|w| word_ok(w));
        check(
            &mut d,
            name,
            ok,
            // only a word of the rule is said back: a transcript's field is not ours
            match v {
                Ok(w) if ok => w.clone(),
                Ok(_) => "not a word".into(),
                Err(()) => "not known, or two that differ".into(),
            },
        );
    }
    if d.refused.is_none() {
        if let Ok(m) = model {
            d.give.push(("--model", m));
        }
        if let Ok(e) = effort {
            d.give.push(("--effort", e));
        }
        d.mode = mode.ok();
    }
    d
}

/// The file whose being there refuses every restart: a restart that failed half-way writes it, a person removes it (`daneel restart --clear`).
pub const STOP_FILE: &str = "restart-stopped";

/// The transcript of `session` under `projects`: `<project>/<session>.jsonl`, the only one of that name, a plain file (not followed through a
/// link). None where there is none or more than one.
pub fn transcript_of(projects: &std::path::Path, session: &str) -> Option<std::path::PathBuf> {
    if !crate::private::id_ok(session) {
        return None;
    }
    let name = format!("{session}.jsonl");
    let mut found = None;
    for e in std::fs::read_dir(projects).ok()?.flatten() {
        if !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let f = e.path().join(&name);
        if std::fs::symlink_metadata(&f).is_ok_and(|m| m.is_file()) {
            if found.is_some() {
                return None;
            }
            found = Some(f);
        }
    }
    found
}

/// settings.json's `model` beside `projects` (its parent is Claude's folder), if it is a string; at most 1 MiB is read.
pub fn settings_model(projects: &std::path::Path) -> Option<String> {
    claude_settings(projects)?
        .get("model")?
        .as_str()
        .map(str::to_owned)
}

/// Claude Code's user settings.json beside `projects`, parsed: a plain file of 1 MiB at most, else None.
pub(crate) fn claude_settings(projects: &std::path::Path) -> Option<daneel_json::Value> {
    let f = projects.parent()?.join("settings.json");
    // a plain file only: opening a fifo would wait for a writer, and hold the checks' one thread
    // through a link (home-manager links it into the store); a link to a fifo is still no file
    if !std::fs::metadata(&f).ok()?.is_file() {
        return None;
    }
    let mut b = Vec::new();
    std::fs::File::open(f)
        .ok()?
        .take((1 << 20) + 1)
        .read_to_end(&mut b)
        .ok()?;
    if b.len() > 1 << 20 {
        return None;
    }
    daneel_json::parse_bytes(&b).ok()
}

/// Everything about this machine's pane `%pane` that the decision needs, read now: one tmux call for its options, one for its screen, the
/// held folder, the stop file, its transcript, the saved model.
pub fn gather(config: &daneel_core::config::Config, pane: u32) -> Facts {
    let target = format!("%{pane}");
    let t = std::time::Duration::from_secs(2);
    let format = pane_format();
    let said = daneel_transport::local_tmux(
        config,
        &["display-message", "-p", "-t", &target, &format],
        t,
    );
    let mut f = Facts {
        pane: said.as_deref().and_then(pane_said),
        ..Facts::default()
    };
    let Some(p) = &f.pane else { return f };
    f.seal.pane = Seal::pane_of(p);
    f.input = daneel_transport::local_tmux(config, &["capture-pane", "-p", "-t", &target], t)
        .map(|screen| input_of(&screen));
    let session = p.session.clone();
    // there, or not known (EACCES): only NotFound is absent
    let there = |p: std::path::PathBuf| {
        std::fs::symlink_metadata(p)
            .map_or_else(|e| e.kind() != std::io::ErrorKind::NotFound, |_| true)
    };
    // a session id that is not one: its transcript is not looked for, and that check refuses
    f.held = crate::private::id_ok(&session)
        && crate::terminal::state_path(crate::roles::HELD_DIR)
            .is_none_or(|d| there(d.join(&session)));
    f.stopped = crate::terminal::state_path(STOP_FILE).is_none_or(there);
    if let Some(projects) = crate::usage::projects() {
        let path = transcript_of(&projects, &session);
        // before the read, never after it: what changes while it is read is seen by `again`
        f.seal.files = path.as_deref().map(files_of).unwrap_or_default();
        f.transcript = path.map(|path| read_session(&path));
        f.settings_model = settings_model(&projects);
    }
    f
}

/// The checks' last look, last before the stop file's line and the TERM: the pane's state, conversation, turn's record, prompt and window
/// as the seal has them, its prompt box free, and the transcript's files as they were before it was read; else what changed. What is
/// left after it: the stop file's line (one file made) and end-agent's start, whose own look is the last (the conversation, its state, its
/// mark, what runs under it, a person at the pane's window). Measured on 30 Dec in the lab (the go test's 5 restarts, a debug build, a
/// laptop at a load of about 6): from this look's end to the stand-in's TERM, 156 to 170 ms. In real use end-agent counts what runs under
/// Claude before its look at the pane's clients, which can take a second and more (the agent's own word), so the time is longer there. A
/// turn begun in it is still seen by end-agent (its state is no more idle), and so is a person typing through a client (within 60 s); a
/// draft put in by send-keys or a paste leaves no client's activity and is not seen.
fn again(g: &Go<'_>) -> Result<(), String> {
    let target = format!("%{}", g.pane);
    let t = std::time::Duration::from_secs(2);
    let p = daneel_transport::local_tmux(
        g.config,
        &["display-message", "-p", "-t", &target, &pane_format()],
        t,
    )
    .as_deref()
    .and_then(pane_said)
    .ok_or_else(|| "the pane could not be read again".to_owned())?;
    if Seal::pane_of(&p) != g.seal.pane {
        return Err(
            "the pane changed since its checks began: its state, conversation, turn's record, prompt or window".into(),
        );
    }
    let input = daneel_transport::local_tmux(g.config, &["capture-pane", "-p", "-t", &target], t)
        .map(|s| input_of(&s));
    if input != Some(Input::Free) {
        return Err(
            "its prompt box is not free now: a draft, a dialog, a turn running, or not read".into(),
        );
    }
    let files = crate::usage::projects()
        .and_then(|pr| transcript_of(&pr, &g.session))
        .as_deref()
        .map(files_of)
        .unwrap_or_default();
    if files != g.seal.files {
        return Err(
            "its transcript changed since it was read: a turn may have run meanwhile".into(),
        );
    }
    Ok(())
}

/// The mode of the session's file's last `permission-mode` line after byte `from` (the file's length before the TERM: a line before it says
/// nothing of the resumed Claude, which writes its own with its first prompt, not at its start: lab, 2.1.354, 30 Dec), read from its end
/// back a MiB at a time, for the compare after a restart: the compare needs nothing else, and the whole file read again could pass READ_FOR
/// after a good restart, which would then stop all later ones (the audit of the upgrade, 30 Dec, L1). None: no such line since `from`. A
/// last line holding the mode's marker that cannot be read, or a mode that is no string, is not known (never the older one: the audit of
/// 23a24378); so is a file shorter than `from`. Within
/// READ_FOR; a line past LINE_MOST refuses (what it is cannot be told).
pub fn last_mode(path: &std::path::Path, from: u64) -> Result<Option<String>, Unreadable> {
    use std::io::{Seek, SeekFrom};
    const CHUNK: u64 = 1 << 20;
    let until = std::time::Instant::now() + READ_FOR;
    let mut f = std::fs::File::open(path).map_err(|_| Unreadable::Io)?;
    let mut end = f.seek(SeekFrom::End(0)).map_err(|_| Unreadable::Io)?;
    if end < from {
        return Err(Unreadable::Io);
    }
    // the start of a line whose beginning is not read yet, then the chunk before it
    let mut carry: Vec<u8> = Vec::new();
    let mut block: Vec<u8> = Vec::with_capacity(CHUNK as usize);
    let of = |line: &[u8]| -> Result<Option<String>, Unreadable> {
        if !has(line, br#""type":"permission-mode""#) {
            return Ok(None);
        }
        let v = daneel_json::parse_bytes(line).map_err(|_| Unreadable::Io)?;
        if s(v.get("type")) != Some("permission-mode") {
            return Ok(None);
        }
        s(v.get("permissionMode"))
            .map(|m| Some(m.to_owned()))
            .ok_or(Unreadable::Io)
    };
    while end > from {
        if std::time::Instant::now() >= until {
            return Err(Unreadable::TooSlow);
        }
        let start = end.saturating_sub(CHUNK).max(from);
        block.clear();
        block.resize((end - start) as usize, 0);
        f.seek(SeekFrom::Start(start)).map_err(|_| Unreadable::Io)?;
        f.read_exact(&mut block).map_err(|_| Unreadable::Io)?;
        block.extend_from_slice(&carry);
        let mut cut = block.len();
        while let Some(i) = block[..cut].iter().rposition(|&b| b == b'\n') {
            if let Some(m) = of(&block[i + 1..cut])? {
                return Ok(Some(m));
            }
            cut = i;
        }
        if start == from {
            return of(&block[..cut]);
        }
        if cut > LINE_MOST {
            return Err(Unreadable::TooMany);
        }
        carry.clear();
        carry.extend_from_slice(&block[..cut]);
        end = start;
    }
    Ok(None)
}

/// The session's file, then its sub-agents' (`<session>/subagents/agent-*.jsonl` beside it, plain files), into one reader.
pub fn read_session(path: &std::path::Path) -> Result<Seen, Unreadable> {
    let open = |p: &std::path::Path| {
        std::fs::File::open(p)
            .map(|f| std::io::BufReader::with_capacity(1 << 16, f))
            .map_err(|_| Unreadable::Io)
    };
    let mut rd = Reader::until(std::time::Instant::now() + READ_FOR);
    rd.feed(open(path)?, true)?;
    let dir = path.with_extension("").join("subagents");
    match std::fs::read_dir(&dir) {
        Ok(entries) => {
            let mut n = 0;
            for e in entries {
                let e = e.map_err(|_| Unreadable::Io)?;
                let name = e.file_name();
                let name = name.to_string_lossy();
                if !(name.starts_with("agent-") && name.ends_with(".jsonl")) {
                    continue;
                }
                if !e.file_type().is_ok_and(|t| t.is_file()) {
                    return Err(Unreadable::Io);
                }
                n += 1;
                if n > SUBAGENTS_MOST {
                    return Err(Unreadable::TooMany);
                }
                rd.feed(open(&e.path())?, false)?;
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(Unreadable::Io),
    }
    Ok(rd.finish())
}

/// How a restart that was allowed ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The same conversation runs in the pane again, with what it had (its mode as far as the resumed Claude has said it yet).
    Restarted,
    /// It runs again, but this differs (the stop file is written).
    RestartedBut(String),
    /// Refused before anything was done: the pane is as it was.
    Refused(&'static str, String),
    /// Stopped after Claude was ended, at this step: never a second TERM; the stop file is written, the person looks.
    Stopped(&'static str, String),
}

/// What the go path needs that the checks found: the conversation and what the resume gets back.
pub struct Go<'a> {
    pub config: &'a daneel_core::config::Config,
    pub host: &'a daneel_core::config::Host,
    /// `#{pid}-#{start_time}` of this machine's server, as the poll saw it.
    pub server: String,
    pub pane: u32,
    pub session: String,
    pub model: String,
    pub effort: String,
    pub mode: String,
    /// What the checks began on (`gather`'s), for their last look.
    pub seal: Seal,
}

/// How long the new Claude has to show the conversation in the pane again (Move's tab gets as long).
const BACK_MOST: std::time::Duration = std::time::Duration::from_secs(90);

/// The stop file: one line each time a restart stopped or came back changed, `EPOCH HOST PANE SESSION STEP`, 0600; while it is there every
/// restart is refused (`daneel restart clear` takes it away). No text of the conversation. `false`: it could not be written. Before each
/// TERM its STEP is `going` and the resume's words; a clean end takes the file away (`unstop`), so a last line `going` is a restart whose
/// service ended between its TERM and its end (`left`).
fn stop(host: &str, pane: u32, session: &str, step: &str) -> bool {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let Some(f) = crate::terminal::state_path(STOP_FILE) else {
        return false;
    };
    if let Some(d) = f.parent() {
        drop(std::fs::create_dir_all(d));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(f)
        .and_then(|mut o| writeln!(o, "{now} {host} {pane} {session} {step}"))
        .is_ok()
}

/// Words as a person types them into a shell: each that holds anything but `A-Z a-z 0-9 _ . / = : , + -` in single quotes (a `[1m]`
/// model word is a glob to zsh, "no matches found"), a `'` in one as `'\''` (a folder may hold one; `restart_words_ok` keeps them out of
/// the resume's words).
fn typed(words: &[&str]) -> String {
    let plain = |w: &str| {
        !w.is_empty()
            && !w.starts_with('=')
            && w.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_./=:,+-".contains(&b))
    };
    let mut out = String::new();
    for w in words {
        if !out.is_empty() {
            out.push(' ');
        }
        if plain(w) {
            out.push_str(w);
        } else {
            out.push('\'');
            for c in w.chars() {
                if c == '\'' {
                    out.push_str("'\\''");
                } else {
                    out.push(c);
                }
            }
            out.push('\'');
        }
    }
    out
}

/// What the pane shows when the lease is not released: the resume as a person would type it, one of the pane's words, so with no `'`:
/// each character but `A-Z a-z 0-9 _ . / = : , + -` after a backslash, and a word's first `=` (`[1m]`, a glob to zsh, as `\[1m\]`).
/// Measured on tmux 3.8a (30 Dec, a lab server): through if-shell's single quotes `claude-opus-5-6\[1m\] =x` reaches the program as it
/// is.
fn unreleased_said(resume: &[&str]) -> String {
    let mut out = String::from(
        "daneel: restart in place stopped (its lease was not released). To resume here:",
    );
    for w in resume {
        out.push(' ');
        for (i, c) in w.chars().enumerate() {
            if !(c.is_ascii_alphanumeric() || "_./=:,+-".contains(c)) || (i == 0 && c == '=') {
                out.push('\\');
            }
            out.push(c);
        }
    }
    out
}

/// The STEP of the stop file's line written before the TERM, the resume's words after it.
const GOING: &str = "going";

/// The stop file taken away after the restart that wrote it before its TERM ended cleanly (or sent none); `true` it is gone.
fn unstop() -> bool {
    crate::terminal::state_path(STOP_FILE).is_some_and(|f| match std::fs::remove_file(f) {
        Ok(()) => true,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    })
}

/// A restart whose service ended between its TERM and its end: the stop file's last line is its `going` one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Left {
    pub at: i64,
    pub host: String,
    pub pane: u32,
    pub session: String,
    /// What a person types in that pane to resume the conversation there.
    pub resume: String,
    /// The step it stopped at after its TERM (`end`, `term`, `release`, `respawn`, `back`, `compare`, `refused`), or `None`: it never ended (its
    /// service did not live to write a step).
    pub stage: Option<String>,
}

/// The stop file as `doctor` and a service's start say it: `None` there is none; `Some((lines, left))`, `left` the last restart that wrote
/// its line before its TERM, with the step it stopped at after it (F5 of 30 Dec: the pane and the resume after every stage).
pub fn stopped_now() -> Option<(usize, Option<Left>)> {
    let f = crate::terminal::state_path(STOP_FILE)?;
    // a plain file only: a fifo would hold the service's start (and doctor) until a writer came
    if !std::fs::metadata(&f).ok()?.is_file() {
        return None;
    }
    let mut b = Vec::new();
    std::fs::File::open(f)
        .ok()?
        .take(1 << 20)
        .read_to_end(&mut b)
        .ok()?;
    Some(stopped_of(&String::from_utf8_lossy(&b)))
}

/// `stopped_now` of the stop file's text: its lines, and the last restart that wrote its line before its TERM with the step after it.
pub fn stopped_of(text: &str) -> (usize, Option<Left>) {
    let lines: Vec<&str> = text.lines().collect();
    let last = lines.iter().rposition(|l| left(l).is_some()).and_then(|i| {
        let mut l = left(lines[i])?;
        if i + 1 < lines.len() {
            l.stage = Some(
                lines[lines.len() - 1]
                    .split(' ')
                    .nth(4)
                    .map_or_else(String::new, daneel_proto::clean),
            );
        }
        Some(l)
    });
    (lines.len(), last)
}

/// A stop file's line, if it is a `going` one.
pub fn left(line: &str) -> Option<Left> {
    let mut w = line.splitn(6, ' ');
    let (Some(at), Some(host), Some(pane), Some(session), Some(GOING), Some(resume)) =
        (w.next(), w.next(), w.next(), w.next(), w.next(), w.next())
    else {
        return None;
    };
    Some(Left {
        at: at.parse().ok()?,
        host: daneel_proto::clean(host),
        pane: pane.parse().ok()?,
        session: daneel_proto::clean(session),
        resume: daneel_proto::clean(resume),
        stage: None,
    })
}

/// The stop file made with this restart's line before its TERM (`create_new`: one that is there already is another's, and is kept). A
/// line that could not be written whole takes the file it made away again.
fn stop_first(host: &str, pane: u32, session: &str, step: &str) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let Some(f) = crate::terminal::state_path(STOP_FILE) else {
        return Err("no state folder".into());
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut o = match std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&f)
    {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err("a stop file came meanwhile: a person must look first".into());
        }
        Err(_) => return Err("the stop file could not be written before the TERM".into()),
    };
    if writeln!(o, "{now} {host} {pane} {session} {step}").is_ok() {
        return Ok(());
    }
    drop(o);
    drop(std::fs::remove_file(&f));
    Err("the stop file could not be written before the TERM".into())
}

/// Whether the stop file could be written now (its folder made, a file made and removed in it): checked before anything is ended, so that a
/// stop is never one that cannot say so.
fn stop_writable() -> bool {
    use std::os::unix::fs::OpenOptionsExt;
    let Some(f) = crate::terminal::state_path(STOP_FILE) else {
        return false;
    };
    let Some(d) = f.parent() else { return false };
    if std::fs::create_dir_all(d).is_err() {
        return false;
    }
    let probe = d.join(format!(".{STOP_FILE}.{}", crate::move_here::nonce()));
    let made = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&probe)
        .is_ok();
    made && std::fs::remove_file(&probe).is_ok()
}

/// The lease as these words say it.
fn lease_said(l: &crate::move_here::Leased) -> String {
    use crate::move_here::Leased;
    match l {
        Leased::Here => "this machine holds it".into(),
        Leased::Held => "held, not free here".into(),
        Leased::Released => "released".into(),
        Leased::Expired => "expired: the hub may not have its last turns".into(),
        Leased::None => "the hub has no lease of it: the sync program does not keep it".into(),
        Leased::Other(who) => format!("another machine's ({who})"),
        Leased::NoAnswer => "the hub did not answer".into(),
        Leased::NoCommand => "the sync program has no lease command".into(),
        Leased::NotAnId => "the sync program refused the id".into(),
        Leased::Failed => "the sync program's lease failed".into(),
    }
}

/// Whether a person typed at the pane's window within the last minute, as the agent's end judges it before the TERM (end_on's at_it: a client
/// that can type, its window the pane's, its activity under 60 s old; the respawn's rule also wants the pane its window's active one). One
/// tmux call.
fn person_at(config: &daneel_core::config::Config, pane: u32) -> String {
    let target = format!("%{pane}");
    let Some(said) = daneel_transport::local_tmux(
        config,
        &[
            "display-message",
            "-p",
            "-t",
            &target,
            "a#{window_id}",
            ";",
            "list-clients",
            "-F",
            "c#{client_readonly}|#{client_activity}|#{window_id}",
        ],
        std::time::Duration::from_secs(2),
    ) else {
        return "not known (tmux did not answer)".into();
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut pane_at: Option<&str> = None;
    let mut newest: Option<u64> = None;
    for l in said.lines() {
        if let Some(a) = l.strip_prefix('a') {
            pane_at = Some(a);
        }
    }
    let Some(win) = pane_at else {
        return "not known (no such pane)".into();
    };
    for l in said.lines() {
        let Some(c) = l.strip_prefix('c') else {
            continue;
        };
        let mut f = c.splitn(3, '|');
        let (Some(ro), Some(at), Some(cw)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        if let Ok(at) = at.parse::<u64>()
            && ro != "1"
            && cw == win
            && now.saturating_sub(at) < 60
        {
            newest = Some(newest.map_or(at, |n| n.max(at)));
        }
    }
    match newest {
        Some(at) => format!(
            "someone typed there {} s ago: the restart's end refuses until a minute has passed",
            now.saturating_sub(at)
        ),
        None => "nobody typed there in the last minute".into(),
    }
}

/// Whether the pane's shell runs anything beside its Claude, from `ps -A -o pid=,ppid=,stat=,comm=` lines: `Ok(())`, or what runs beside it
/// (`PID (NAME)`, each). The rule is the agent's for the respawn after the TERM (a child of the shell, a zombie none), so a shell that would
/// stop there is refused before anything is ended (the coordinator's note of 30 Dec 02:45, measured on a person's machine: each Claude's
/// zsh has exactly one child, Claude's, and the idle one none). A pane whose own process is no shell has no such rule. Claude's child is the
/// one whose tree holds a process named claude or .claude-wrapped, or bwrap (it may run one).
fn beside_of(ps: &str, pane_pid: u32) -> Result<(), Beside> {
    // pid, ppid and stat as words, the name the rest of the line (a name may hold a blank: "tmux: server")
    fn row(l: &str) -> Option<(u32, u32, &str, &str)> {
        let mut rest = l.trim_start();
        let mut word = || {
            let end = rest.find(char::is_whitespace)?;
            let (w, r) = rest.split_at(end);
            rest = r.trim_start();
            Some(w)
        };
        let (pid, ppid, stat) = (word()?.parse().ok()?, word()?.parse().ok()?, word()?);
        Some((pid, ppid, stat, rest.trim_end()))
    }
    let rows: Vec<(u32, u32, &str, &str)> = ps.lines().filter_map(row).collect();
    let Some(&(_, _, _, own)) = rows.iter().find(|r| r.0 == pane_pid) else {
        return Err(Beside::Unread(
            "the pane's process is not among the processes".into(),
        ));
    };
    // by its last part: a ps that names a process by its path (macOS's comm may: not measured) names the same one
    let base = |c: &str| c.rsplit('/').next().unwrap_or(c).to_owned();
    if !SHELLS.contains(&base(own).trim_start_matches('-')) {
        return Ok(());
    }
    let agent = |c: &str| matches!(base(c).as_str(), "claude" | ".claude-wrapped" | "bwrap");
    // whether `pid`'s tree holds Claude: by parents, at most 64 up (a tree of rows, no cycle in a ps answer but a bound anyway)
    let holds = |top: u32| {
        rows.iter().filter(|r| agent(r.3)).any(|r| {
            let mut p = r.0;
            for _ in 0..64 {
                if p == top {
                    return true;
                }
                match rows.iter().find(|q| q.0 == p) {
                    Some(q) if q.1 != p => p = q.1,
                    _ => return false,
                }
            }
            false
        })
    };
    let kids: Vec<&(u32, u32, &str, &str)> = rows
        .iter()
        .filter(|r| r.1 == pane_pid && !r.2.starts_with('Z'))
        .collect();
    let mut claude = false;
    let mut others = Vec::new();
    for k in kids {
        if !claude && holds(k.0) {
            claude = true;
        } else {
            others.push(format!("{} ({})", k.0, daneel_proto::clean(k.3)));
        }
    }
    if others.is_empty() {
        Ok(())
    } else {
        Err(Beside::Runs(others.join(", ")))
    }
}

/// Why `beside` refuses: what runs beside the Claude (`PID (NAME)`, each), or what could not be read (and so it is not known).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Beside {
    Runs(String),
    Unread(String),
}

/// `beside_of` of the pane now: one tmux call for its pid, one ps.
fn beside_now(config: &daneel_core::config::Config, pane: u32) -> Result<(), Beside> {
    let target = format!("%{pane}");
    let pid = daneel_transport::local_tmux(
        config,
        &["display-message", "-p", "-t", &target, "#{pane_pid}"],
        std::time::Duration::from_secs(2),
    )
    .and_then(|s| s.trim().parse::<u32>().ok())
    .ok_or_else(|| Beside::Unread("the pane's process could not be read".to_owned()))?;
    let ps = daneel_transport::run(
        std::process::Command::new("ps").args(["-A", "-o", "pid=,ppid=,stat=,comm="]),
        std::time::Duration::from_secs(5),
        8 << 20,
    )
    .ok()
    .filter(|f| f.status.success())
    .ok_or_else(|| Beside::Unread("the processes could not be read".to_owned()))?;
    beside_of(&String::from_utf8_lossy(&ps.stdout), pid)
}

/// The shells whose `-c` the respawn's two scripts are written for (POSIX: `"$@"; exec "$0" -l`): a person's fish or csh would run them
/// wrong after Claude is ended (the audit, M2), so the restart is refused before.
const SHELLS: [&str; 7] = ["sh", "bash", "zsh", "dash", "ksh", "mksh", "ash"];

/// A restart's steps, each with what it said, and how it ended.
type Done = (Vec<(&'static str, String)>, Outcome);

/// What the restart needs past every check it can make before the TERM, and the steps that said so.
struct Ready<'a> {
    steps: Vec<(&'static str, String)>,
    sync: &'a str,
    holder: &'a str,
    id: daneel_proto::SessionId,
    /// The resume, as the respawn gives it and as a person would type it.
    words: Vec<String>,
    resume: String,
    /// The dry run's: `cd FOLDER && ` and the resume, as a person would type them.
    by_hand: String,
    /// The shell that shows the resume when the release does not come.
    shown: Vec<String>,
}

/// Every refusal the restart can know before its TERM, in its order (the dry run meets each, so that it never says "would restart"
/// where the restart refuses: the audit of 30 Dec, works not counted). Asks the sync program and the agent; changes nothing.
fn ready<'a>(g: &Go<'a>) -> Result<Ready<'a>, Done> {
    use crate::move_here::{Leased, lease_now};
    let mut steps: Vec<(&'static str, String)> = Vec::new();
    let refused = |steps: Vec<_>, step, why: String| Err((steps, Outcome::Refused(step, why)));
    let (Some(sync), Some(holder)) = (
        g.config.sync_command.as_deref(),
        g.config.open.sync_name(&g.host.name),
    ) else {
        return refused(
            steps,
            "lease",
            "no sync program, or no hosts.<this machine>.sync_name: a strict resume cannot be asked".into(),
        );
    };
    let Some(id) = daneel_proto::SessionId::parse(&g.session) else {
        return refused(steps, "lease", "not a Claude Code session id".into());
    };
    if !stop_writable() {
        return refused(
            steps,
            "stop_file",
            "the stop file could not be written: a stop after the end could not say so".into(),
        );
    }
    // D: the hub answers and the lease is ours, so that the strict resume can take it again
    let l = lease_now(sync, &id, holder);
    steps.push(("lease", lease_said(&l)));
    if l != Leased::Here {
        return refused(steps, "lease", lease_said(&l));
    }
    match daneel_transport::remote_move_works(
        g.config,
        g.host,
        &g.server,
        g.pane,
        &g.session,
        std::time::Duration::from_secs(10),
    ) {
        Ok(Some(w)) if w.is_empty() => steps.push(("works", "none".into())),
        Ok(Some(w)) => return refused(steps, "works", format!("{} still run", w.len())),
        Ok(None) => return refused(steps, "works", "cannot be counted".into()),
        Err(e) => return refused(steps, "works", e.message),
    }
    // F4 of 30 Dec: said, never refused here; the agent's end and respawn refuse while a person typed there within a minute
    steps.push(("person", person_at(g.config, g.pane)));
    // a shell that runs anything beside its Claude would stop the restart at its respawn, after the TERM: refused before it, the thing named
    match beside_now(g.config, g.pane) {
        Ok(()) => steps.push(("beside", "nothing runs beside its Claude".into())),
        Err(Beside::Runs(what)) => {
            return refused(
                steps,
                "beside",
                format!(
                    "its shell runs {what} beside its Claude: after the TERM the pane could not be given the resume"
                ),
            );
        }
        Err(Beside::Unread(why)) => {
            return refused(
                steps,
                "beside",
                format!("{why}: whether anything runs beside its Claude is not known"),
            );
        }
    }

    let shell = daneel_transport::local_tmux(
        g.config,
        &["show-options", "-gv", "default-shell"],
        std::time::Duration::from_secs(2),
    )
    .map(|s| s.trim().to_owned())
    .filter(|s| s.starts_with('/') && std::fs::metadata(s).is_ok_and(|m| m.is_file()));
    let Some(shell) = shell else {
        return refused(
            steps,
            "shell",
            "tmux's default-shell is not a program here".into(),
        );
    };
    let base = shell.rsplit('/').next().unwrap_or("");
    if !SHELLS.contains(&base) {
        return refused(
            steps,
            "shell",
            format!("tmux's default-shell is {base}, not a POSIX shell the respawn is written for"),
        );
    }
    // both argvs made and checked before the TERM (the audit, M3): the resume, and the shell that shows it when the release does not come
    let resume = [
        sync,
        "wrap-strict",
        "--resume",
        id.as_str(),
        "--model",
        &g.model,
        "--effort",
        &g.effort,
    ];
    let said = unreleased_said(&resume);
    let shown = [
        shell.as_str(),
        "-l",
        "-i",
        "-c",
        r#"printf "%s\n" "$1"; exec "$0" -l"#,
        shell.as_str(),
        said.as_str(),
    ];
    let mut words: Vec<&str> = vec![
        shell.as_str(),
        "-l",
        "-i",
        "-c",
        r#""$@"; exec "$0" -l"#,
        shell.as_str(),
    ];
    words.extend_from_slice(&resume);
    if !daneel_transport::restart_words_ok(&words) || !daneel_transport::restart_words_ok(&shown) {
        return refused(
            steps,
            "words",
            "the resume's words are not ones the pane can be given".into(),
        );
    }
    let owned = |w: &[&str]| w.iter().map(|w| (*w).to_owned()).collect::<Vec<String>>();
    // what would bring it back by hand, for the dry run: Claude's folder (as tmux reads it: the folder its conversation is looked for in),
    // then the resume; a folder that cannot be read or holds a control character is said so, never guessed
    let folder = daneel_transport::local_tmux(
        g.config,
        &[
            "display-message",
            "-p",
            "-t",
            &format!("%{}", g.pane),
            "#{pane_current_path}",
        ],
        std::time::Duration::from_secs(2),
    )
    .map(|s| s.strip_suffix('\n').unwrap_or(&s).to_owned())
    .filter(|s| {
        s.starts_with('/') && !s.chars().any(char::is_control) && std::path::Path::new(s).is_dir()
    });
    let by_hand = match folder {
        Some(f) => format!("cd {} && {}", typed(&[f.as_str()]), typed(&resume)),
        None => format!(
            "{} (its folder could not be read: run it in Claude's folder)",
            typed(&resume)
        ),
    };
    // last before the TERM: what the checks began on, again (the audit of the upgrade, 30 Dec, M1)
    if let Err(why) = again(g) {
        return refused(steps, "again", why);
    }
    steps.push(("again", "nothing changed since the checks began".into()));
    Ok(Ready {
        words: owned(&words),
        shown: owned(&shown),
        by_hand,
        resume: typed(&resume),
        steps,
        sync,
        holder,
        id,
    })
}

/// The dry run's look at what `ready` checks: each check as a step said it, the refusal last where there is one (and its name), and where
/// none, the command that would bring the conversation back by hand.
pub fn before_term(
    g: &Go<'_>,
) -> (
    Vec<(&'static str, String)>,
    Option<&'static str>,
    Option<String>,
) {
    match ready(g) {
        Ok(r) => (r.steps, None, Some(r.by_hand)),
        Err((mut steps, Outcome::Refused(step, why))) => {
            // a step that refuses has said it already (the lease); one that refuses before it says, says it here
            if steps.last().is_none_or(|(n, _)| *n != step) {
                steps.push((step, why));
            }
            (steps, Some(step), None)
        }
        Err((steps, _)) => (steps, Some("ready"), None),
    }
}

/// The restart itself, each step said; `checks` passed just before. Nothing of the conversation is said. Every step that can refuse runs
/// before the one TERM (`ready`); after it a failure never sends another and writes the stop file (C). The stop file, with the resume, is
/// written just before the TERM and taken away only at a clean end: a service that is stopped, killed or crashes between the TERM and the
/// respawn (a deploy, a reload) leaves it, so that the dead pane is said and no restart runs over it (the audit of 30 Dec, M2).
pub fn go(g: &Go<'_>) -> (Vec<(&'static str, String)>, Outcome) {
    use crate::move_here::{Leased, lease_now};
    let r = match ready(g) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let Ready {
        mut steps,
        sync,
        holder,
        id,
        words,
        resume,
        shown,
        by_hand,
    } = r;
    let (words, shown): (Vec<&str>, Vec<&str>) = (
        words.iter().map(String::as_str).collect(),
        shown.iter().map(String::as_str).collect(),
    );
    let refused = |steps: Vec<_>, step, why: String| (steps, Outcome::Refused(step, why));
    // made here, never there before (gather's check of it was seconds ago): so taking it away takes no line but this restart's own
    match stop_first(
        &g.host.name,
        g.pane,
        &g.session,
        &format!("{GOING} {resume}"),
    ) {
        Ok(()) => {}
        Err(why) => return refused(steps, "stop_file", why),
    }
    // no TERM went: the stop file written for it goes again; where it cannot, a last line says so, so that it is not read as cut off
    let unstopped = |steps: Vec<_>, step: &'static str, why: String| {
        let why = if unstop() {
            why
        } else {
            let _ = stop(&g.host.name, g.pane, &g.session, "refused");
            format!("{why} (and the stop file written before the TERM could not be taken away)")
        };
        (steps, Outcome::Refused(step, why))
    };
    let nonce = crate::move_here::nonce();
    let ended = daneel_transport::remote_end_agent(
        g.config,
        g.host,
        &g.server,
        g.pane,
        &g.session,
        &nonce,
        crate::move_here::END_WAIT_S,
        Some(&[]),
    );
    // after the end the conversation runs nowhere: each stop past it says how to resume it there (F5 of 30 Dec; doctor says it too); after a
    // lost answer Claude may run there still, or its pane may be gone with the mark given back
    let stopped = |mut steps: Vec<_>, step: &'static str, why: String| {
        let why = match step {
            "end" => why,
            "term" => format!(
                "{why}; if Claude does not run there already, to resume its conversation: in that pane (tmux respawn-pane -t %{} {} -l first if it is dead), or in a new one where it is gone, {by_hand}",
                g.pane,
                typed(&[words[0]])
            ),
            _ => format!("{why}; to resume its conversation there: {resume}"),
        };
        let why = if stop(&g.host.name, g.pane, &g.session, step) {
            why
        } else {
            format!("{why} (and the stop file could not be written)")
        };
        steps.push((step, why.clone()));
        (steps, Outcome::Stopped(step, why))
    };
    match ended {
        Ok(daneel_transport::MoveEnded::Ended) => steps.push(("end", "ended".into())),
        // C: it still runs after its one TERM: left so, never a second one
        Ok(daneel_transport::MoveEnded::NotEnded) => {
            return stopped(
                steps,
                "end",
                "Claude still runs after its one TERM: it is left as it is, its pane kept with remain-on-exit on should it end later (daneel doctor there names it, with the line that gives it back)".into(),
            );
        }
        Ok(daneel_transport::MoveEnded::Refused(why)) => return unstopped(steps, "end", why),
        Ok(daneel_transport::MoveEnded::ServerChanged) => {
            return unstopped(steps, "end", "the tmux server is another one".into());
        }
        // the TERM may have gone and Claude ended, or not: a step of its own, which says the resume (the audit of e1d6a26c, L6); the mark goes
        // where it is still this restart's (else it stays on a Claude that may still run: the audit of bec4a4e0), and remain-on-exit stays on
        // with the pane's own beside it (`hold`): a Claude that ends later leaves its pane and text, not a closed tab (audit of c0344723, L6)
        Err(e) => {
            drop(daneel_transport::remote_unmark_moved(
                g.config,
                g.host,
                &g.server,
                g.pane,
                &nonce,
                true,
                std::time::Duration::from_secs(10),
            ));
            return stopped(
                steps,
                "term",
                format!(
                    "{}: whether its TERM went is not known; its pane is kept with remain-on-exit on should Claude end later (daneel doctor there names it, with the line that gives it back)",
                    e.message
                ),
            );
        }
    }
    // the push of its last turns: Move's rule, a release follows only a push that worked
    let start = std::time::Instant::now();
    loop {
        let l = lease_now(sync, &id, holder);
        if l == Leased::Released {
            steps.push(("release", "released".into()));
            break;
        }
        if start.elapsed() >= crate::move_here::RELEASE_MOST {
            // C: nothing runs in the pane now; a shell with the command to resume, typed by nobody, where the pane can be given one
            let shown = match respawn(g, &nonce, &shown) {
                Ok(None) => "the pane shows the command to resume".to_owned(),
                Ok(Some(why)) => format!("the pane was left as it is ({why})"),
                Err(e) => format!("the pane was left as it is ({})", e.message),
            };
            return stopped(steps, "release", format!("{}; {shown}", lease_said(&l)));
        }
        std::thread::sleep(crate::move_here::RELEASE_STEP);
    }
    match respawn(g, &nonce, &words) {
        Ok(None) => steps.push(("respawn", "the same pane".into())),
        Ok(Some(why)) => return stopped(steps, "respawn", why),
        Err(e) => return stopped(steps, "respawn", e.message),
    }
    // the new Claude shows the conversation in the pane again, and holds its lease: the pane's options at each look, cheap (the
    // transcript is read once, at the end: the audit, L2)
    let start = std::time::Instant::now();
    let format = pane_format();
    let target = format!("%{}", g.pane);
    loop {
        let back = daneel_transport::local_tmux(
            g.config,
            &["display-message", "-p", "-t", &target, &format],
            std::time::Duration::from_secs(2),
        )
        .as_deref()
        .and_then(pane_said)
        .is_some_and(|p| p.session == g.session && (p.command == "claude" || p.command == "bwrap"));
        if back && lease_now(sync, &id, holder) == Leased::Here {
            steps.push(("back", "the conversation runs again".into()));
            // F: what it was given, against what it had
            let mut but = Vec::new();
            if !resumed_with(&g.session, &g.model, &g.effort) {
                but.push("its model or effort flag did not reach Claude");
            }
            // what the resumed Claude wrote since the TERM (the length the last look saw): it writes its mode line with its first prompt, not
            // at its start (lab, 2.1.354, 30 Dec: none 10 s after it was back, one just before its next prompt), so none yet is not known,
            // said as a step, no stop: only another mode, or one that cannot be read, is a change
            let path = crate::usage::projects().and_then(|pr| transcript_of(&pr, &g.session));
            let shorter = path
                .as_deref()
                .zip(g.seal.main_len())
                .is_some_and(|(p, f)| std::fs::metadata(p).is_ok_and(|m| m.len() < f));
            if shorter {
                but.push("its transcript is shorter than before the TERM: rewritten or replaced");
            } else {
                match path
                .as_deref()
                .zip(g.seal.main_len())
                .map(|(p, f)| last_mode(p, f))
            {
                Some(Ok(Some(m))) if m == g.mode => {}
                Some(Ok(Some(_))) => but.push("its permission mode is another one"),
                Some(Ok(None)) => steps.push((
                    "mode_after",
                    "since the resume not yet known: the resumed Claude writes its mode line with its first prompt"
                        .into(),
                )),
                _ => but.push("its permission mode could not be read"),
            }
            }
            if but.is_empty() {
                if unstop() {
                    return (steps, Outcome::Restarted);
                }
                but.push("the stop file written before the TERM could not be taken away");
            }
            let mut why = but.join(", ");
            if !stop(&g.host.name, g.pane, &g.session, "compare") {
                why.push_str(" (and the stop file could not be written)");
            }
            return (steps, Outcome::RestartedBut(why));
        }
        if start.elapsed() >= BACK_MOST {
            return stopped(
                steps,
                "back",
                "the conversation did not show in the pane again in time".into(),
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

/// How many times the respawn asks again on `running`, 250 ms apart, and for how long at most.
const RESPAWN_AGAIN: u32 = 20;
const RESPAWN_FOR: std::time::Duration = std::time::Duration::from_secs(5);

/// The pane respawned with `words`, asked again for 5 s on `running` (the wrap that ran Claude still leaving after the release; a shell that
/// outlived it starting its prompt's helpers: the audit of 30 Dec on a person's zsh with starship and atuin), each ask but the last with `keep`, so that
/// the mark the next ask needs stays (the audit of 30 Dec, F1: given back at the first `running`, the second ask met none, `not_ours`, and the
/// pane was left a bare shell); the last gives it back. Nothing else is done to the pane meanwhile.
fn respawn(g: &Go<'_>, nonce: &str, words: &[&str]) -> Result<Option<String>, daneel_core::Error> {
    let (start, mut tries) = (std::time::Instant::now(), 0);
    let r = loop {
        // the last ask: after RESPAWN_AGAIN of them, or once RESPAWN_FOR has passed (an ask may take its 10 s: the bound of RESTART_MOST)
        let last = tries == RESPAWN_AGAIN || start.elapsed() >= RESPAWN_FOR;
        match daneel_transport::restart_pane(
            g.config, g.host, &g.server, g.pane, &g.session, nonce, !last, words,
        ) {
            Ok(Some(why)) if why == "running" && !last => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            r => break r,
        }
    };
    // an ask kept the mark and a later one did not give it back (it failed, or the agent's refused): the mark and remain-on-exit go back
    // here, only where the mark is still this restart's (the audit of e1d6a26c, M2); after a respawn the agent took it away itself
    if !matches!(r, Ok(None)) {
        drop(daneel_transport::remote_unmark_moved(
            g.config,
            g.host,
            &g.server,
            g.pane,
            nonce,
            false,
            std::time::Duration::from_secs(10),
        ));
    }
    r
}

/// Whether a process runs with `--resume SESSION --model MODEL --effort EFFORT` among its words (`ps -ww -o args`: BSD's ps cuts lines at
/// about 80 columns without -ww when it writes to no terminal, procps takes it too): the flags reached the wrap and what it runs.
fn resumed_with(session: &str, model: &str, effort: &str) -> bool {
    let Ok(f) = daneel_transport::run(
        std::process::Command::new("ps").args(["-A", "-ww", "-o", "args="]),
        std::time::Duration::from_secs(5),
        8 << 20,
    ) else {
        return false;
    };
    let want = format!("--resume {session} --model {model} --effort {effort}");
    String::from_utf8_lossy(&f.stdout)
        .lines()
        .any(|l| l.contains(&want))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assistant(sidechain: bool, model: &str, tools: &str) -> String {
        format!(
            r#"{{"type":"assistant","isSidechain":{sidechain},"requestedModel":"{model}","effort":"low","perTurnEffort":"low","message":{{"model":"{model}","content":[{tools}]}}}}"#
        )
    }

    fn result(tool: &str, text: &str) -> String {
        format!(
            r#"{{"type":"user","isSidechain":false,"message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"{tool}","content":"{text}"}}]}}}}"#
        )
    }

    fn notice(tool: &str) -> String {
        format!(
            r#"{{"type":"user","isSidechain":false,"message":{{"role":"user","content":"<task-notification>\n<task-id>x</task-id>\n<tool-use-id>{tool}</tool-use-id>\n<status>completed</status>\n</task-notification>"}}}}"#
        )
    }

    fn seen(lines: &[String]) -> Seen {
        read(std::io::Cursor::new(lines.join("\n") + "\n")).expect("read")
    }

    /// A model word with brackets in the pane's text, after backslashes (no `'`, which the pane's words refuse; the re-audit of 0886fb3f).
    #[test]
    fn a_model_word_with_brackets_can_be_shown_in_the_pane() {
        // `[1m]`: a word a shell would glob, said in the pane that shows the resume, which takes no `'` (the re-audit of 0886fb3f, 2)
        let resume = [
            "/s/sync",
            "wrap-strict",
            "--resume",
            "5a1c3e7b-2d4f-4a6b-9c8d-0e1f2a3b4c5d",
            "--model",
            "claude-opus-5-6[1m]",
            "--effort",
            "low",
        ];
        let said = unreleased_said(&resume);
        assert!(
            daneel_transport::restart_words_ok(&["/bin/sh", &said]),
            "{said}"
        );
        assert!(
            said.ends_with(r"--model claude-opus-5-6\[1m\] --effort low"),
            "{said}"
        );
    }

    /// A word with a `'` is typed so that a shell reads it back as it is (a folder may hold one; the audit of c0344723, M1); a word that
    /// begins with `=` is quoted (zsh's EQUALS expands it).
    #[test]
    fn typed_words_keep_a_quote_a_word() {
        assert_eq!(typed(&["=x"]), "'=x'");
        assert!(unreleased_said(&["=x"]).ends_with(r" \=x"));
        assert_eq!(typed(&["/x/it's"]), r#"'/x/it'\''s'"#);
        assert_eq!(typed(&["/tmp/a'$(cmd)'"]), r#"'/tmp/a'\''$(cmd)'\'''"#);
        assert_eq!(typed(&["/plain/x", "a b"]), "/plain/x 'a b'");
    }

    /// A shell that runs its Claude (by its name, or a wrap above it) and nothing else passes; one with a job beside it is refused with that
    /// job named; a zombie child is none; a pane whose own process is no shell has no such rule.
    #[test]
    fn a_shell_with_a_job_beside_its_claude_is_refused() {
        let b = |ps: &str, pid: u32| {
            beside_of(ps, pid).map_err(|e| match e {
                Beside::Runs(w) | Beside::Unread(w) => w,
            })
        };
        let alone = "10 1 Ss zsh\n11 10 S+ wrap\n12 11 Sl+ .claude-wrapped\n";
        assert_eq!(b(alone, 10), Ok(()));
        let job = format!("{alone}13 10 S sleep\n");
        let why = b(&job, 10).expect_err("a job beside it");
        assert!(why.contains("13 (sleep)"), "{why}");
        assert_eq!(b(&format!("{alone}14 10 Z sleep\n"), 10), Ok(()));
        assert_eq!(b("20 1 Sl+ claude\n21 20 S node\n", 20), Ok(()));
        // a login shell's name, and a shell with two children of which none is Claude's
        let login = "30 1 Ss -zsh\n31 30 S+ claude\n32 30 S atuin\n";
        assert!(b(login, 30).expect_err("a helper").contains("32 (atuin)"));
        assert!(b("40 1 Ss bash\n41 40 S a\n42 40 S b\n", 40).is_err());
        // a name with a blank whole, a ps that names by path, and a pane not among them
        let blank = "50 1 Ss /bin/zsh\n51 50 S /opt/x/claude\n52 50 S tmux: server\n";
        assert_eq!(b(blank, 50), Err("52 (tmux: server)".into()));
        assert_eq!(
            beside_of(blank, 99).map_err(|e| matches!(e, Beside::Unread(_))),
            Err(true)
        );
    }

    /// The stop file's last restart: cut off where its going line is the last, else the step written after it; lines of an earlier restart
    /// before it count as lines only.
    #[test]
    fn the_stop_files_last_restart_and_its_step() {
        let going = "1798560000 host-c 4 s-1 going /bin/sync wrap-strict --resume s-1 --model m --effort low";
        assert_eq!(stopped_of(going).1.map(|l| l.stage), Some(None));
        let text =
            format!("1798550000 host-c 3 s-0 end\n{going}\n1798560010 host-c 4 s-1 respawn\n");
        let (n, l) = stopped_of(&text);
        let l = l.expect("a restart");
        assert_eq!((n, l.pane, l.stage.as_deref()), (3, 4, Some("respawn")));
        assert_eq!(stopped_of("1798550000 host-c 3 s-0 end\n"), (1, None));
    }

    /// A stop file's `going` line (written before the TERM) is a restart cut off, with its resume whole; any other step's line is not.
    #[test]
    fn a_going_line_is_a_restart_cut_off() {
        let l = left("1798560000 host-c 4 s-1 going /bin/sync wrap-strict --resume s-1 --model m[1m] --effort low")
            .expect("a going line");
        assert_eq!(
            (l.at, l.host.as_str(), l.pane, l.session.as_str()),
            (1798560000, "host-c", 4, "s-1")
        );
        assert_eq!(
            l.resume,
            "/bin/sync wrap-strict --resume s-1 --model m[1m] --effort low"
        );
        for no in [
            "1798560000 host-c 4 s-1 end",
            "1798560000 host-c 4 s-1 going",
            "x host-c 4 s-1 going a",
            "1798560000 host-c x s-1 going a",
        ] {
            assert_eq!(left(no), None, "{no}");
        }
    }

    /// The last main assistant line's model and effort, the last permission mode; a sub-agent's line is not the session's.
    #[test]
    fn the_last_main_lines_say_the_model_effort_and_mode() {
        let s = seen(&[
            r#"{"type":"permission-mode","permissionMode":"default"}"#.to_owned(),
            assistant(false, "claude-opus-5-6", ""),
            r#"{"type":"permission-mode","permissionMode":"acceptEdits"}"#.to_owned(),
            assistant(false, "claude-sonnet-5-6", ""),
            assistant(true, "claude-haiku-5-5", ""),
        ]);
        assert_eq!(s.requested_model.as_deref(), Some("claude-sonnet-5-6"));
        assert_eq!(s.effort.as_deref(), Some("low"));
        assert_eq!(s.mode.as_deref(), Some("acceptEdits"));
        assert_eq!((s.crons, s.wakeups, s.background, s.unread), (0, 0, 0, 0));
    }

    /// A cron counts until a CronDelete of its id worked (any age); a wakeup always; a background start (by its flag, a Monitor, or its
    /// result's words) until a notice of it, as a user line's whole text or a queued one, never one inside a tool's result; a marked line that
    /// cannot be read counts as unread; a last main line that cannot be read leaves no model.
    #[test]
    fn crons_wakeups_and_background_work_are_counted_until_they_end() {
        let cron = r#"{"type":"tool_use","id":"t1","name":"CronCreate","input":{"cron":"1 1 * * *","prompt":"p"}}"#;
        let cron2 = r#"{"type":"tool_use","id":"t2","name":"CronCreate","input":{"cron":"1 1 * * *","prompt":"p"}}"#;
        let del = r#"{"type":"tool_use","id":"t3","name":"CronDelete","input":{"id":"fd429b32"}}"#;
        let wake = r#"{"type":"tool_use","id":"t4","name":"ScheduleWakeup","input":{"delaySeconds":60,"prompt":"p"}}"#;
        let agent = r#"{"type":"tool_use","id":"t5","name":"Agent","input":{"prompt":"p","run_in_background":true}}"#;
        let bash = r#"{"type":"tool_use","id":"t6","name":"Bash","input":{"command":"sleep 600","run_in_background":true}}"#;
        let fg = r#"{"type":"tool_use","id":"t7","name":"Bash","input":{"command":"ls","run_in_background":false}}"#;
        let made = "Scheduled one-shot task fd429b32 (Once at 6:54 PM). Session-only (not written to disk, dies when Claude exits).";
        let made2 = "Scheduled recurring task dc17f722 (Every hour).";
        let lines = [
            assistant(false, "m", cron),
            result("t1", made),
            assistant(false, "m", cron2),
            result("t2", made2),
            assistant(false, "m", del),
            result("t3", "Deleted."),
            assistant(false, "m", wake),
            assistant(false, "m", agent),
            assistant(false, "m", &format!("{bash},{fg}")),
            notice("t5"),
        ];
        let s = seen(&lines);
        assert_eq!((s.crons, s.wakeups, s.background, s.unread), (1, 1, 1, 0));
        // the other cron deleted, the command's notice as a queued one: nothing open but the wakeup
        let mut more = lines.to_vec();
        more.push(assistant(
            false,
            "m",
            &del.replace("fd429b32", "dc17f722").replace("t3", "t8"),
        ));
        more.push(result("t8", "Deleted."));
        more.push(r#"{"type":"queue-operation","operation":"enqueue","content":"<task-notification>\n<tool-use-id>t6</tool-use-id>\n<status>completed</status>\n</task-notification>"}"#.to_owned());
        let s = seen(&more);
        assert_eq!((s.crons, s.wakeups, s.background), (0, 1, 0));
        // a delete whose result is an error deletes nothing; a delete with no result neither
        let error = r#"{"type":"user","isSidechain":false,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t3","is_error":true,"content":"no such task"}]}}"#;
        let s = seen(&[
            assistant(false, "m", cron),
            result("t1", made),
            assistant(false, "m", del),
            error.to_owned(),
        ]);
        assert_eq!(s.crons, 1);
        let s = seen(&[
            assistant(false, "m", cron),
            result("t1", made),
            assistant(false, "m", del),
        ]);
        assert_eq!(s.crons, 1);
        // a cron whose result names no id stays open
        let s = seen(&[assistant(false, "m", cron), result("t1", "something else")]);
        assert_eq!(s.crons, 1);
        // a notice inside a tool's result, or one with no status, ends nothing
        let inside = result(
            "t6",
            "<task-notification><tool-use-id>t6</tool-use-id><status>completed</status></task-notification>",
        );
        let s = seen(&[assistant(false, "m", bash), inside]);
        assert_eq!(s.background, 1);
        let s = seen(&[
            assistant(false, "m", bash),
            notice("t6").replace("<status>completed</status>", ""),
        ]);
        assert_eq!(s.background, 1);
        // a command that went to the background with no flag, by its result's words; a Monitor until its notice
        let s = seen(&[
            assistant(false, "m", fg),
            result(
                "t7",
                "Command running in background with ID: b1. Output is being written to: x",
            ),
        ]);
        assert_eq!(s.background, 1);
        let monitor = r#"{"type":"tool_use","id":"t9","name":"Monitor","input":{"command":"x"}}"#;
        let s = seen(&[assistant(false, "m", monitor)]);
        assert_eq!(s.background, 1);
        // a marked line that is no JSON: unread; a last main line that is no JSON: no model
        let s = seen(&[
            assistant(false, "m", ""),
            r#"{"type":"assistant","isSidechain":false,"x":"CronCreate"#.to_owned(),
        ]);
        assert_eq!((s.unread, s.requested_model.as_deref()), (1, None));
    }

    /// What the re-audit asked for: a notice ends a task only with a final status; one in an attachment does; a create that failed made no
    /// cron; a tool call's time is read from its line, and one that cannot be read is taken as the latest.
    #[test]
    fn a_task_ends_only_by_its_final_notice_and_a_failed_create_makes_no_cron() {
        let bash = r#"{"type":"tool_use","id":"t6","name":"Bash","input":{"command":"sleep 600","run_in_background":true}}"#;
        let s = seen(&[
            assistant(false, "m", bash),
            notice("t6").replace("completed", "running"),
        ]);
        assert_eq!(s.background, 1);
        for end in ["completed", "failed", "killed", "stopped"] {
            let s = seen(&[
                assistant(false, "m", bash),
                notice("t6").replace("completed", end),
            ]);
            assert_eq!(s.background, 0, "{end}");
        }
        let attachment = r#"{"type":"attachment","attachment":{"type":"queued_command","prompt":"<task-notification>\n<tool-use-id>t6</tool-use-id>\n<status>completed</status>\n</task-notification>"}}"#;
        let s = seen(&[assistant(false, "m", bash), attachment.to_owned()]);
        assert_eq!(s.background, 0);
        let cron = r#"{"type":"tool_use","id":"t1","name":"CronCreate","input":{"cron":"1 1 * * *","prompt":"p"}}"#;
        let error = r#"{"type":"user","isSidechain":false,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","is_error":true,"content":"bad cron"}]}}"#;
        let s = seen(&[assistant(false, "m", cron), error.to_owned()]);
        assert_eq!(s.crons, 0);
        assert_eq!(unix_of("2026-12-29T17:51:43.426Z"), Some(1_798_566_703));
        assert_eq!(unix_of("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(unix_of("2024-02-29T12:00:00.5Z"), Some(1_709_208_000));
        for bad in [
            "2026-12-29 17:51:43Z",
            "2026-13-29T17:51:43Z",
            "2026-12-29T17:51:43",
            "x",
        ] {
            assert_eq!(unix_of(bad), None, "{bad}");
        }
        let at = |t: &str| {
            seen(&[format!(r#"{{"type":"assistant","isSidechain":false,"timestamp":"{t}","requestedModel":"m","effort":"low","message":{{"content":[{bash}]}}}}"#)]).last_tool_at
        };
        assert_eq!(at("2026-12-29T17:51:43.426Z"), Some(1_798_566_703));
        assert_eq!(at("soon"), Some(i64::MAX));
        assert_eq!(seen(&[assistant(false, "m", "")]).last_tool_at, None);
        // a notice whose output quotes another's status, after its own header, ends nothing; a line that cannot be read may be a tool call
        let quoted = r#"{"type":"user","isSidechain":false,"message":{"role":"user","content":"<task-notification>\n<task-id>x</task-id>\n<tool-use-id>t6</tool-use-id>\n<status>running</status>\n<result>log: <status>completed</status></result>\n</task-notification>"}}"#;
        assert_eq!(
            seen(&[assistant(false, "m", bash), quoted.to_owned()]).background,
            1
        );
        let s = seen(&[
            assistant(false, "m", ""),
            r#"{"type":"user","x":"CronCreate"#.to_owned(),
        ]);
        assert_eq!(s.last_tool_at, Some(i64::MAX));
    }

    /// A sub-agent's file is read into the same count: its cron and its background command, never its model.
    #[test]
    fn a_sub_agents_work_is_counted_from_its_own_file() {
        let root = std::env::temp_dir().join(format!("daneel-restart-sub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let sub = root.join("s-1/subagents");
        std::fs::create_dir_all(&sub).expect("sub");
        let main = root.join("s-1.jsonl");
        std::fs::write(&main, assistant(false, "claude-opus-5-6", "") + "\n").expect("main");
        let s = read_session(&main).expect("read");
        assert_eq!(
            (s.crons, s.background, s.requested_model.as_deref()),
            (0, 0, Some("claude-opus-5-6"))
        );
        let cron = r#"{"type":"tool_use","id":"t1","name":"CronCreate","input":{"cron":"1 1 * * *","prompt":"p"}}"#;
        let bash = r#"{"type":"tool_use","id":"t6","name":"Bash","input":{"command":"sleep 600","run_in_background":true}}"#;
        std::fs::write(
            sub.join("agent-a1.jsonl"),
            assistant(true, "claude-haiku-5-5", &format!("{cron},{bash}")) + "\n",
        )
        .expect("agent");
        std::fs::write(sub.join("other.txt"), "CronCreate").expect("other");
        let s = read_session(&main).expect("read");
        assert_eq!(
            (s.crons, s.background, s.requested_model.as_deref()),
            (1, 1, Some("claude-opus-5-6"))
        );
        std::fs::remove_dir_all(&root).expect("clean");
    }

    /// A transcript past 256 MiB is read whole (the sessions in real use are: 9 of 19 on a person's machine, measured by the audit of 30 Dec),
    /// its last main line's model given.
    #[test]
    fn a_transcript_past_256_mib_is_read_whole() {
        // lines without a marker (a user's text), 300 MiB of them, then the last main line
        struct Big(u64, Vec<u8>, usize);
        impl std::io::Read for Big {
            fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
                if self.2 == self.1.len() {
                    if self.0 == 0 {
                        return Ok(0);
                    }
                    self.0 -= 1;
                    self.2 = 0;
                    if self.0 == 0 {
                        self.1 = (assistant(false, "claude-opus-5-6", "") + "\n").into_bytes();
                    }
                }
                let n = b.len().min(self.1.len() - self.2);
                b[..n].copy_from_slice(&self.1[self.2..self.2 + n]);
                self.2 += n;
                Ok(n)
            }
        }
        let line = format!(
            r#"{{"type":"user","message":{{"content":"{}"}}}}"#,
            "a".repeat(64 << 10)
        ) + "\n";
        let lines = (300 << 20) / line.len() as u64 + 1;
        let r = std::io::BufReader::with_capacity(1 << 16, Big(lines, line.into_bytes(), 0));
        // no time bound here: a debug build on a busy builder is not what READ_FOR is for (the audit of c0344723, L2)
        let mut rd = Reader::default();
        rd.feed(r, true).expect("read whole");
        assert_eq!(
            rd.finish().requested_model.as_deref(),
            Some("claude-opus-5-6")
        );
    }

    /// Past its time nothing is said; a line past LINE_MOST is not parsed and counts as unread, its marker first or last.
    #[test]
    fn the_bounds_refuse_rather_than_guess() {
        for long in [
            format!(
                r#"{{"type":"user","x":"run_in_background {}"}}"#,
                "a".repeat(LINE_MOST)
            ),
            format!(
                r#"{{"x":"{}","y":"run_in_background","type":"assistant"}}"#,
                "a".repeat(LINE_MOST)
            ),
            format!(r#"{{"x":"{}"}}"#, "a".repeat(LINE_MOST)),
        ] {
            // what it was is not known, so neither is the last main line: no model from the transcript
            let s = seen(&[assistant(false, "m", ""), long]);
            assert_eq!((s.unread, s.requested_model.as_deref()), (1, None));
        }
        // a copy of an API request is no line the reader reads: by its first bytes, and only where its object closes at the line's end (one
        // cut by a crash and joined with the next record is read, here unread; the audit of c0344723, M2); one past LINE_MOST is unread, and
        // a blob named later too
        let blob = |x: &str| {
            format!(
                r#"{{"type":"api-request-blob","sessionId":"s","message":{{"x":"{x}","y":"run_in_background"}}}}"#
            )
        };
        let s = seen(&[
            assistant(false, "m", ""),
            blob(r#"a\"}]{b"#),
            blob(&"a".repeat(1 << 20)),
        ]);
        assert_eq!(
            (s.unread, s.background, s.requested_model.as_deref()),
            (0, 0, Some("m"))
        );
        let cut = blob("a").trim_end_matches("\"}}").to_owned()
            + &assistant(
                false,
                "m",
                r#"{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"x","run_in_background":true}}"#,
            );
        assert_eq!(seen(&[assistant(false, "m", ""), cut]).unread, 1);
        // cut inside a string, and the joined record's text with an odd count of escaped quotes (the scan's string state turned back the
        // right way inside it; the re-audit of 0886fb3f, 1)
        let flipped = blob("a").trim_end_matches("\"}}").to_owned()
            + r#"{"type":"assistant","isSidechain":false,"message":{"content":[{"type":"text","text":"{{\" ok"},{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"x","run_in_background":true}}]}}"#;
        assert_eq!(seen(&[assistant(false, "m", ""), flipped]).unread, 1);
        assert_eq!(
            seen(&[assistant(false, "m", ""), blob(&"a".repeat(LINE_MOST))]).unread,
            1
        );
        let late = format!(
            r#"{{"sessionId":"s","x":"{}","type":"api-request-blob"}}"#,
            "a".repeat(LINE_MOST)
        );
        assert_eq!(seen(&[assistant(false, "m", ""), late]).unread, 1);
        struct Endless;
        impl std::io::Read for Endless {
            fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
                b.fill(b'a');
                Ok(b.len())
            }
        }
        let r = std::io::BufReader::new(Endless);
        assert_eq!(
            read_within(r, std::time::Duration::from_millis(200)),
            Err(Unreadable::TooSlow)
        );
        // an endless stream of lines, each short and without a marker, too
        struct Lines;
        impl std::io::Read for Lines {
            fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
                for (i, x) in b.iter_mut().enumerate() {
                    *x = if i % 64 == 63 { b'\n' } else { b'a' };
                }
                Ok(b.len())
            }
        }
        let r = std::io::BufReader::new(Lines);
        assert_eq!(
            read_within(r, std::time::Duration::from_millis(200)),
            Err(Unreadable::TooSlow)
        );
        // more ids than are kept: background starts with no end, IDS_MOST and one
        let bash = |i: usize| {
            assistant(
                false,
                "m",
                &format!(
                    r#"{{"type":"tool_use","id":"t{i}","name":"Bash","input":{{"command":"x","run_in_background":true}}}}"#
                ),
            )
        };
        let many: Vec<String> = (0..=IDS_MOST).map(bash).collect();
        let r = std::io::Cursor::new(many.join("\n") + "\n");
        assert_eq!(read(r), Err(Unreadable::TooMany));
    }

    /// The decision's refusal with no record and the transcript's model `m` (the record's rule for a word, there too).
    fn no_record_model(m: &str) -> Option<&'static str> {
        let mut f = good();
        if let Some(p) = f.pane.as_mut() {
            p.stop.clear();
        }
        if let Some(Ok(s)) = f.transcript.as_mut() {
            s.requested_model = Some(m.into());
        }
        decide(&f).refused
    }

    /// The compare after a restart reads the last permission mode from the file's end, not the whole file again (the audit of the upgrade,
    /// L1: past READ_FOR a good restart would come back as changed): the last one, across a chunk's edge too; none where there is none.
    #[test]
    fn the_compare_reads_the_last_mode_from_the_end() {
        let root = std::env::temp_dir().join(format!("daneel-restart-mode-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("root");
        let f = root.join("s.jsonl");
        let mode = |m: &str| format!(r#"{{"type":"permission-mode","permissionMode":"{m}"}}"#);
        let filler = format!(
            r#"{{"type":"user","message":{{"content":"{}"}}}}"#,
            "a".repeat(4000)
        );
        let mut lines = vec![mode("default")];
        // past one chunk of the backward read, so that a line meets its edge
        for _ in 0..600 {
            lines.push(filler.clone());
        }
        lines.push(mode("plan"));
        for _ in 0..300 {
            lines.push(filler.clone());
        }
        std::fs::write(&f, lines.join("\n") + "\n").expect("write");
        assert_eq!(last_mode(&f, 0), Ok(Some("plan".to_owned())));
        // the mode line across the first chunk's edge: the last line takes all but `k` bytes of that chunk (the audit of restart-stale, L1)
        let ml = mode("acceptEdits").len();
        for k in [2usize, 3, 10, ml, ml + 1, ml + 2] {
            let l = [
                mode("default"),
                mode("acceptEdits"),
                "x".repeat((1 << 20) - k),
            ];
            std::fs::write(&f, l.join("\n") + "\n").expect("write");
            assert_eq!(last_mode(&f, 0), Ok(Some("acceptEdits".to_owned())), "{k}");
        }
        // no newline at its end
        std::fs::write(&f, [mode("default"), mode("plan")].join("\n")).expect("write");
        assert_eq!(last_mode(&f, 0), Ok(Some("plan".to_owned())));
        std::fs::write(&f, filler.clone() + "\n").expect("write");
        assert_eq!(last_mode(&f, 0), Ok(None));
        // a last mode line that cannot be read, or whose mode is no string: not known, never the older one (the audit of 23a24378)
        let bad = format!(
            "{}\n{}\n",
            mode("plan"),
            r#"{"type":"permission-mode","permissionMode":"acc"#
        );
        std::fs::write(&f, bad).expect("write");
        assert!(last_mode(&f, 0).is_err());
        let odd = format!(
            "{}\n{}\n",
            mode("plan"),
            r#"{"type":"permission-mode","permissionMode":7}"#
        );
        std::fs::write(&f, odd).expect("write");
        assert!(last_mode(&f, 0).is_err());
        // only what came after `from` (the file's length before the TERM): a mode line before it says nothing of the resumed Claude
        let before = mode("plan") + "\n";
        let after = filler.clone() + "\n";
        std::fs::write(&f, before.clone() + &after).expect("write");
        assert_eq!(last_mode(&f, before.len() as u64), Ok(None));
        std::fs::write(&f, before.clone() + &mode("acceptEdits") + "\n" + &after).expect("write");
        assert_eq!(
            last_mode(&f, before.len() as u64),
            Ok(Some("acceptEdits".to_owned()))
        );
        // `from` at the end: nothing since; past the end (a file rewritten shorter): not known
        let len = std::fs::metadata(&f).expect("len").len();
        assert_eq!(last_mode(&f, len), Ok(None));
        assert!(last_mode(&f, len + 1).is_err());
        // more than a chunk after `from`, a mode line before it and one after it: the one after, the read stopped at `from` with a carry
        let big = [mode("plan"), mode("default"), "x".repeat(3 << 20)].join("\n") + "\n";
        let at = (mode("plan").len() + 1) as u64;
        std::fs::write(&f, &big).expect("write");
        assert_eq!(last_mode(&f, at), Ok(Some("default".to_owned())));
        let big = [mode("plan"), "x".repeat(3 << 20)].join("\n") + "\n";
        std::fs::write(&f, &big).expect("write");
        assert_eq!(last_mode(&f, at), Ok(None));
        std::fs::remove_dir_all(&root).expect("clean");
    }

    fn good() -> Facts {
        Facts {
            pane: Some(PaneSaid {
                command: "claude".into(),
                state: "idle".into(),
                session: "s-1".into(),
                stop: "1 1798560000 s-1 p-7 claude-opus-5-6 low acceptEdits 0 0 1000000".into(),
                prompt: "s-1 p-7".into(),
                ..PaneSaid::default()
            }),
            transcript: Some(Ok(Seen {
                requested_model: Some("claude-opus-5-6".into()),
                effort: Some("low".into()),
                mode: Some("acceptEdits".into()),
                ..Seen::default()
            })),
            input: Some(Input::Free),
            ..Facts::default()
        }
    }

    /// Everything as it must be: no refusal, the model and the effort given back by flag (the mode and the name a resume keeps: measured).
    #[test]
    fn an_idle_claude_with_nothing_running_would_be_restarted() {
        let d = decide(&good());
        assert_eq!(d.refused, None, "{:?}", d.checks);
        assert_eq!(
            d.give,
            [
                ("--model", "claude-opus-5-6".to_owned()),
                ("--effort", "low".to_owned())
            ]
        );
        // settings.json's bracketed word of the same model is that word whole; one of another model is not
        let mut f = good();
        f.settings_model = Some("claude-opus-5-6[1m]".into());
        assert_eq!(
            decide(&f).give[0],
            ("--model", "claude-opus-5-6[1m]".to_owned())
        );
        f.settings_model = Some("claude-sonnet-5-6[1m]".into());
        assert_eq!(
            decide(&f).give[0],
            ("--model", "claude-opus-5-6".to_owned())
        );
        // no record (an older session): the transcript alone
        let mut f = good();
        if let Some(p) = f.pane.as_mut() {
            p.stop.clear();
        }
        let d = decide(&f);
        assert_eq!((d.refused, d.give.len()), (None, 2), "{:?}", d.checks);
    }

    /// Each refusal on its own, its check named; a record and a transcript that differ refuse.
    #[test]
    fn each_thing_that_is_not_sure_refuses() {
        let refused = |f: &Facts| decide(f).refused;
        let with = |change: &dyn Fn(&mut Facts)| {
            let mut f = good();
            change(&mut f);
            refused(&f)
        };
        let pane = |change: &dyn Fn(&mut PaneSaid)| {
            with(&|f: &mut Facts| change(f.pane.as_mut().expect("pane")))
        };
        assert_eq!(with(&|f| f.pane = None), Some("pane"));
        assert_eq!(pane(&|p| p.dead = true), Some("pane"));
        assert_eq!(pane(&|p| p.view = true), Some("view"));
        assert_eq!(pane(&|p| p.opencode = "ses_x".into()), Some("agent"));
        assert_eq!(pane(&|p| p.session.clear()), Some("agent"));
        for s in ["busy", "blocked:permission", ""] {
            assert_eq!(pane(&|p| p.state = s.into()), Some("state"), "{s}");
        }
        assert_eq!(
            pane(&|p| p.moving = "n0000001:1:off".into()),
            Some("moving")
        );
        assert_eq!(with(&|f| f.held = true), Some("held"));
        assert_eq!(with(&|f| f.stopped = true), Some("stopped"));
        for i in [Input::Typed, Input::Dialog, Input::Turn, Input::Unknown] {
            assert_eq!(with(&|f| f.input = Some(i)), Some("input"), "{i:?}");
        }
        assert_eq!(with(&|f| f.input = None), Some("input"));
        assert_eq!(with(&|f| f.transcript = None), Some("transcript"));
        assert_eq!(
            with(&|f| f.transcript = Some(Err(Unreadable::TooSlow))),
            Some("transcript")
        );
        // with no record of this turn the transcript's counts decide; with one, Claude's own lists alone (a wakeup of last week is gone)
        let seen = |stale: bool, change: &dyn Fn(&mut Seen)| {
            with(&|f: &mut Facts| {
                if stale && let Some(p) = f.pane.as_mut() {
                    p.prompt = "s-1 p-8".into();
                }
                if let Some(Ok(s)) = f.transcript.as_mut() {
                    change(s);
                }
            })
        };
        assert_eq!(seen(true, &|s| s.unread = 1), Some("unread"));
        assert_eq!(seen(true, &|s| s.crons = 1), Some("crons"));
        assert_eq!(seen(true, &|s| s.wakeups = 1), Some("crons"));
        assert_eq!(seen(true, &|s| s.background = 1), Some("background"));
        for change in [
            &(|s: &mut Seen| s.unread = 1) as &dyn Fn(&mut Seen),
            &|s: &mut Seen| s.crons = 1,
            &|s: &mut Seen| s.wakeups = 1,
            &|s: &mut Seen| s.background = 1,
        ] {
            assert_eq!(seen(false, change), None);
        }
        // a crashed Claude: its options and its last screen stay, a shell runs; bwrap only with a conversation
        assert_eq!(pane(&|p| p.command = "zsh".into()), Some("agent"));
        assert_eq!(pane(&|p| p.command = "bwrap".into()), None);
        assert_eq!(
            pane(&|p| {
                p.command = "bwrap".into();
                p.session.clear();
            }),
            Some("agent")
        );
        // a word that would be read as a flag
        assert_eq!(
            pane(&|p| p.stop = p
                .stop
                .replace("claude-opus-5-6 low", "claude-opus-5-6 -low")),
            Some("effort")
        );
        assert_eq!(
            no_record_model("--dangerously-skip-permissions"),
            Some("model")
        );
        assert_eq!(
            pane(&|p| p.stop = p.stop.replace(" 0 0 ", " 0 1 ")),
            Some("crons")
        );
        assert_eq!(
            pane(&|p| p.stop = p.stop.replace(" 0 0 ", " 2 0 ")),
            Some("background")
        );
        // the record and the transcript differ: refused; the transcript alone with a field missing: refused
        assert_eq!(
            pane(&|p| p.stop = p.stop.replace("claude-opus-5-6", "claude-sonnet-5-6")),
            Some("model")
        );
        assert_eq!(
            pane(&|p| p.stop = p.stop.replace(" low ", " high ")),
            Some("effort")
        );
        assert_eq!(
            pane(&|p| p.stop = p.stop.replace("acceptEdits", "plan")),
            Some("mode")
        );
        let no_record = |change: &dyn Fn(&mut Seen)| {
            with(&|f: &mut Facts| {
                if let Some(p) = f.pane.as_mut() {
                    p.stop.clear();
                }
                if let Some(Ok(s)) = f.transcript.as_mut() {
                    change(s);
                }
            })
        };
        assert_eq!(no_record(&|s| s.requested_model = None), Some("model"));
        assert_eq!(no_record(&|s| s.effort = None), Some("effort"));
        assert_eq!(no_record(&|s| s.mode = None), Some("mode"));
        assert_eq!(
            no_record(&|s| s.requested_model = Some("a b".into())),
            Some("model")
        );
        // a record of another conversation, or of a prompt before the last: not taken, so the transcript decides
        let d = decide(&{
            let mut f = good();
            if let Some(p) = f.pane.as_mut() {
                p.prompt = "s-1 p-8".into();
            }
            f
        });
        assert!(
            d.checks.contains(&("record", "stale_record".to_owned())),
            "{:?}",
            d.checks
        );
        assert_eq!(d.refused, None);
        // a tool call after this turn's record (a turn no prompt started, stopped with Esc): the record is not taken, the transcript decides
        let late = |at: i64, crons: usize| {
            let mut f = good();
            if let Some(Ok(s)) = f.transcript.as_mut() {
                s.last_tool_at = Some(at);
                s.crons = crons;
            }
            decide(&f)
        };
        assert_eq!(late(1_798_560_000, 1).refused, None);
        let d = late(1_798_560_001, 1);
        assert_eq!(d.refused, Some("crons"), "{:?}", d.checks);
        assert!(
            d.checks
                .contains(&("record", "a tool call after it".to_owned())),
            "{:?}",
            d.checks
        );
    }

    #[test]
    fn the_screens_of_a_real_claude_are_read_as_they_are() {
        // measured: Claude Code 2.1.358 (a lab, a fake API), `capture-pane -p` as restart takes it, at 60 and 80 columns (30 Dec): mid-turn
        // the footer ends `esc to interrupt` and a spinner's line (`* Hullaballooing…`, `✽ Thinking… (3s · ↓ 32 tokens · thinking)`,
        // `✢ Envisioning… (4s …)`) is above the box; with text typed mid-turn the footer loses `esc to interrupt` and only the spinner says
        // it; at 60 columns Claude shortens its footer itself, no wrap; after a turn `✻ Cooked for 10s · done 2:23 PM`, `Thought for 8s`
        macro_rules! screen {
            ($f:literal) => {
                include_str!(concat!("screens-2.1.358/", $f, ".txt"))
            };
        }
        for (what, s) in [
            ("waiting for the model, 60", screen!("wait-60")),
            ("waiting for the model, 80", screen!("wait-80")),
            ("text typed mid-turn, 60", screen!("typed-60")),
            ("text typed mid-turn, 80", screen!("typed-80")),
            ("a message queued, 60", screen!("queued-60")),
            ("a message queued, 80", screen!("queued-80")),
            ("thinking, 60", screen!("think-60")),
            ("thinking, 80", screen!("think-80")),
            ("a foreground tool call, 60", screen!("tool-60")),
            ("a foreground tool call, 80", screen!("tool-80")),
            ("a connection retried, 80", screen!("retry-80")),
        ] {
            assert_eq!(input_of(s), Input::Turn, "{what}");
        }
        for (what, s) in [
            ("after a turn and a queued one, 60", screen!("idle1-60")),
            ("after a turn and a queued one, 80", screen!("idle1-80")),
            ("after a reply that thought, 60", screen!("idle2-60")),
            ("after a reply that thought, 80", screen!("idle2-80")),
            ("after a tool call, 60", screen!("idle3-60")),
            ("after a tool call, 80", screen!("idle3-80")),
        ] {
            assert_eq!(input_of(s), Input::Free, "{what}");
        }
    }

    #[test]
    fn the_prompt_box_is_read_from_the_screen() {
        let free = "● Reply 2.\n❯\u{a0}\n  ⏸ manual mode on · ? for shortcuts\n";
        assert_eq!(input_of(free), Input::Free);
        assert_eq!(
            input_of(&free.replace("❯\u{a0}", "❯\u{a0}unsent words")),
            Input::Typed
        );
        assert_eq!(
            input_of("  Switch model?\n  ❯ 1. Yes\n  enter to confirm · esc to cancel\n"),
            Input::Dialog
        );
        assert_eq!(input_of("❯\u{a0}\n"), Input::Unknown);
        assert_eq!(input_of("nothing of Claude here\n"), Input::Unknown);
        // a turn that runs (measured on 2.1.354, a lab Claude waiting for its background agent): an empty box and the mode line, as when it
        // is idle, but `esc to interrupt` in the footer; a Stop another hook blocks goes on so, with its record written and the pane done
        let turn = "✻ Waiting for 1 background agent to finish\n● Agent \"probe sub\" finished · 8s\n✶ Galloping…\n  ⎿  Tip: Set COLORTERM=truecolor for richer colors\n❯\u{a0} \n  ⏸ manual mode on · /tasks to see subagents · esc to interrupt\n";
        assert_eq!(input_of(turn), Input::Turn);
        // the words in the conversation above the box are no footer
        let said = format!("● press esc to interrupt it\n{free}");
        assert_eq!(input_of(&said), Input::Free);
        // the same turn with an idle footer (a build that puts the hint in the spinner line, not captured): the spinner's word and `…` say it
        let bare = turn.replace(
            "  ⏸ manual mode on · /tasks to see subagents · esc to interrupt\n",
            "  ⏸ manual mode on · ? for shortcuts\n",
        );
        assert_eq!(input_of(&bare), Input::Turn);
        // a footer a narrow pane wrapped, its `mode on` kept
        let narrow = free.replace("· ? for shortcuts", "· esc to\n  interrupt");
        assert_eq!(input_of(&narrow), Input::Turn);
        // after the turn: `✻ Crunched for 0s · done` and a waiting line have no `…`
        let after = format!(
            "✻ Crunched for 0s · done 6:51 PM\n✻ Waiting for 1 background agent to finish\n{free}"
        );
        // a spinner of several words, and a long task list between it and the box (the upgrade audit, 2)
        let tasks: String = (1..=14).map(|i| format!("  ☐ task {i}\n")).collect();
        let compacting = format!("✻ Compacting conversation…\n{tasks}{free}");
        assert_eq!(input_of(&compacting), Input::Turn);
        assert_eq!(input_of(&after), Input::Free);
    }

    #[test]
    fn a_record_is_taken_only_for_its_conversation_and_last_prompt() {
        let r = "1 1798560000 s-1 p-7 claude-opus-5-6[1m] low acceptEdits 0 1 1000000";
        let got = record_of(r, "s-1 p-7", "s-1").expect("record");
        assert_eq!(
            (got.model.as_str(), got.crons, got.background),
            ("claude-opus-5-6[1m]", 1, 0)
        );
        assert_eq!(record_of(r, "s-1 p-8", "s-1"), Err("stale_record"));
        assert_eq!(record_of(r, "s-2 p-7", "s-2"), Err("stale_record"));
        assert_eq!(record_of("", "s-1 p-7", "s-1"), Err("no_record"));
        assert_eq!(
            record_of("2 1 s-1 p-7 m e d 0 0 1", "s-1 p-7", "s-1"),
            Err("bad_record")
        );
        assert_eq!(
            record_of("1 1 s-1 p-7 m e d x 0 1", "s-1 p-7", "s-1"),
            Err("bad_record")
        );
        assert_eq!(
            record_of("1 1 s-1 p-7 m e", "s-1 p-7", "s-1"),
            Err("bad_record")
        );
        let p = pane_said("0\t1\tclaude\t@3\tidle\ts-1\t\t\tR\ts-1 p-7\n").expect("pane");
        assert!(!p.dead && p.view && p.state == "idle" && p.stop == "R" && p.prompt == "s-1 p-7");
        assert_eq!(pane_said("0\t1\tidle"), None);
        // an option with a newline makes a second line: refused whole
        assert_eq!(
            pane_said("0\t1\tclaude\t@3\tidle\ts-1\t\t\tR\ns-1 p-7\n"),
            None
        );
        assert_eq!(
            pane_said("0\t1\tclaude\t@3\tidle\ts-1\t\t\tR\ts-1 p-7\r\n"),
            None
        );
    }

    /// One transcript of that name, a plain file, under a project's folder; two, a link, an id that is not one: none.
    #[test]
    fn the_transcript_is_the_one_file_of_its_session() {
        let root = std::env::temp_dir().join(format!("daneel-restart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let a = root.join("projects/-a");
        let b = root.join("projects/-b");
        std::fs::create_dir_all(&a).expect("a");
        std::fs::create_dir_all(&b).expect("b");
        let projects = root.join("projects");
        std::fs::write(a.join("s-1.jsonl"), "").expect("s-1");
        assert_eq!(transcript_of(&projects, "s-1"), Some(a.join("s-1.jsonl")));
        std::fs::write(b.join("s-1.jsonl"), "").expect("second");
        assert_eq!(transcript_of(&projects, "s-1"), None);
        std::os::unix::fs::symlink(a.join("s-1.jsonl"), b.join("s-2.jsonl")).expect("link");
        assert_eq!(transcript_of(&projects, "s-2"), None);
        assert_eq!(transcript_of(&projects, "../x"), None);
        assert_eq!(transcript_of(&projects, "s-3"), None);
        std::fs::write(
            root.join("settings.json"),
            r#"{"model":"claude-opus-5-6[1m]"}"#,
        )
        .expect("settings");
        assert_eq!(
            settings_model(&projects).as_deref(),
            Some("claude-opus-5-6[1m]")
        );
        std::fs::write(root.join("settings.json"), r#"{"model":1}"#).expect("settings");
        assert_eq!(settings_model(&projects), None);
        std::fs::remove_dir_all(&root).expect("clean");
    }

    #[test]
    fn a_crons_id_is_read_from_its_result() {
        assert_eq!(
            cron_id("Scheduled one-shot task fd429b32 (Once)").as_deref(),
            Some("fd429b32")
        );
        assert_eq!(
            cron_id("Scheduled recurring task dc17f722 (x)").as_deref(),
            Some("dc17f722")
        );
        assert_eq!(cron_id("Scheduled task zz (x)"), None);
        assert_eq!(cron_id("no such words"), None);
    }
}
