//! Restart in place (plans' restart-in-place.md): what a Claude conversation's transcript says that a resume does not give back by itself, and
//! what ends with that Claude. Read whole, as a stream; only the lines that hold one of the markers are parsed. Measured on 2.1.354 (lab, fake
//! API): every assistant line has `requestedModel`, `message.model`, `effort`, `perTurnEffort`, `isSidechain`; a `permission-mode` line comes at
//! each start and change; a CronCreate's result says "Scheduled … task ID … Session-only (… dies when Claude exits)", a ScheduleWakeup is a
//! session cron too; a background Agent or Bash (`run_in_background`) ends with a user line `<task-notification>…<tool-use-id>ID…`. Nothing of a
//! line's text is kept but those fields, and nothing of it is ever said.

use std::io::{BufRead, Read};

/// Past this the transcript is not read (and the restart refused): days of a busy session are tens of MiB.
pub const MOST_BYTES: u64 = 512 << 20;
/// A line longer than this is not parsed (a tool's large output); one that holds a marker refuses, since what it says cannot be read.
pub const LINE_MOST: usize = 4 << 20;

/// What the transcript says, as far as a restart needs it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// Of the last assistant line of the main chain (`isSidechain` false).
    pub requested_model: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub per_turn_effort: Option<String>,
    /// Of the last `permission-mode` line.
    pub mode: Option<String>,
    /// CronCreate calls with no CronDelete of their id, ScheduleWakeup calls (no delete names one), and background starts with no end notice.
    pub crons: usize,
    pub wakeups: usize,
    pub background: usize,
    /// A line that holds a marker could not be read (too long, not JSON): what it said is not known.
    pub unread: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Unreadable {
    TooBig,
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

const ASSISTANT: &[u8] = br#""type":"assistant""#;
const MODE: &[u8] = br#""type":"permission-mode""#;
const NOTICE: &[u8] = b"<task-notification>";
const MARKERS: [&[u8]; 5] = [
    b"CronCreate",
    b"CronDelete",
    b"ScheduleWakeup",
    b"run_in_background",
    br#""Monitor""#,
];

/// Reads `r` to its end (at most MOST_BYTES).
pub fn read(mut r: impl BufRead) -> Result<Seen, Unreadable> {
    let mut seen = Seen::default();
    let mut line = Vec::new();
    let mut total: u64 = 0;
    let mut last_main: Option<Vec<u8>> = None;
    // tool_use ids: a CronCreate's, a background start's; a CronCreate's result names its cron's id
    let mut crons: Vec<(String, Option<String>)> = Vec::new();
    let mut deleted: Vec<String> = Vec::new();
    let mut background: Vec<String> = Vec::new();
    let mut ended: Vec<String> = Vec::new();
    loop {
        line.clear();
        // a line through a limit: never more of it in memory than LINE_MOST and its newline; the rest of a longer one is skipped
        let n = (&mut r)
            .take(LINE_MOST as u64 + 1)
            .read_until(b'\n', &mut line)
            .map_err(|_| Unreadable::Io)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if line.last() != Some(&b'\n') && n > LINE_MOST {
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
                total += used as u64;
                if total > MOST_BYTES {
                    return Err(Unreadable::TooBig);
                }
                if end {
                    break;
                }
            }
        }
        if total > MOST_BYTES {
            return Err(Unreadable::TooBig);
        }
        let marked = MARKERS.iter().any(|m| has(&line, m));
        let notice = has(&line, NOTICE);
        let assistant = has(&line, ASSISTANT);
        let mode = has(&line, MODE);
        // a CronCreate's result names its cron's id; one that cannot be read leaves that cron open, which already refuses
        let scheduled = has(&line, b"Scheduled ");
        if !(marked || notice || assistant || mode || scheduled) {
            continue;
        }
        if line.len() > LINE_MOST {
            if marked || notice {
                seen.unread += 1;
            }
            if assistant {
                // the last main line is not this one, and it cannot be read: no model is known
                last_main = Some(Vec::new());
            }
            continue;
        }
        let Ok(v) = daneel_json::parse_bytes(line.strip_suffix(b"\n").unwrap_or(&line)) else {
            if marked || notice {
                seen.unread += 1;
            }
            if assistant {
                last_main = Some(Vec::new());
            }
            continue;
        };
        let kind = v.get("type").and_then(|t| t.as_str()).unwrap_or("");
        if kind == "permission-mode" {
            seen.mode = v
                .get("permissionMode")
                .and_then(|m| m.as_str())
                .map(str::to_owned);
            continue;
        }
        let content = v
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_array())
            .unwrap_or(&[]);
        if kind == "assistant" {
            if v.get("isSidechain").and_then(|s| s.as_bool()) == Some(false) {
                last_main = Some(line.clone());
            }
            for b in content {
                if b.get("type").and_then(|t| t.as_str()) != Some("tool_use") {
                    continue;
                }
                let id = b
                    .get("id")
                    .and_then(|i| i.as_str())
                    .unwrap_or("")
                    .to_owned();
                let input = b.get("input");
                match b.get("name").and_then(|n| n.as_str()).unwrap_or("") {
                    "CronCreate" => crons.push((id, None)),
                    "ScheduleWakeup" => seen.wakeups += 1,
                    "CronDelete" => {
                        if let Some(c) = input.and_then(|i| i.get("id")).and_then(|i| i.as_str()) {
                            deleted.push(c.to_owned());
                        }
                    }
                    "Monitor" => background.push(id),
                    _ if input
                        .and_then(|i| i.get("run_in_background"))
                        .and_then(|b| b.as_bool())
                        == Some(true) =>
                    {
                        background.push(id);
                    }
                    _ => {}
                }
            }
            continue;
        }
        if kind != "user" {
            continue;
        }
        // a CronCreate's result: "Scheduled … task ID …"
        for b in content {
            if b.get("type").and_then(|t| t.as_str()) != Some("tool_result") {
                continue;
            }
            let Some(tool) = b.get("tool_use_id").and_then(|t| t.as_str()) else {
                continue;
            };
            let Some(slot) = crons.iter_mut().find(|(t, _)| t == tool) else {
                continue;
            };
            slot.1 = result_text(b.get("content")).as_deref().and_then(cron_id);
        }
        if notice {
            let mut rest: &[u8] = &line;
            while let Some(i) = find(rest, b"<tool-use-id>") {
                rest = &rest[i + 13..];
                let end = rest.iter().position(|&c| c == b'<').unwrap_or(0);
                if let Ok(id) = std::str::from_utf8(&rest[..end]) {
                    ended.push(id.to_owned());
                }
                rest = &rest[end..];
            }
        }
    }
    seen.crons = crons
        .iter()
        .filter(|(_, c)| !c.as_ref().is_some_and(|c| deleted.contains(c)))
        .count();
    seen.background = background.iter().filter(|b| !ended.contains(b)).count();
    if let Some(l) = last_main.filter(|l| !l.is_empty())
        && let Ok(v) = daneel_json::parse_bytes(l.strip_suffix(b"\n").unwrap_or(&l))
    {
        let s = |v: Option<&daneel_json::Value>| v.and_then(|x| x.as_str()).map(str::to_owned);
        seen.requested_model = s(v.get("requestedModel"));
        seen.model = s(v.get("message").and_then(|m| m.get("model")));
        seen.effort = s(v.get("effort"));
        seen.per_turn_effort = s(v.get("perTurnEffort"));
    }
    Ok(seen)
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
            r#"{{"type":"user","isSidechain":false,"message":{{"role":"user","content":"<task-notification>\n<task-id>x</task-id>\n<tool-use-id>{tool}</tool-use-id>\n</task-notification>"}}}}"#
        )
    }

    fn seen(lines: &[String]) -> Seen {
        read(std::io::Cursor::new(lines.join("\n") + "\n")).expect("read")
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
        assert_eq!(s.model.as_deref(), Some("claude-sonnet-5-6"));
        assert_eq!(
            (s.effort.as_deref(), s.per_turn_effort.as_deref()),
            (Some("low"), Some("low"))
        );
        assert_eq!(s.mode.as_deref(), Some("acceptEdits"));
        assert_eq!((s.crons, s.wakeups, s.background, s.unread), (0, 0, 0, 0));
    }

    /// A cron counts until a CronDelete names its id (any age); a wakeup always; a background start until its notice; a marked line that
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
            assistant(false, "m", wake),
            assistant(false, "m", agent),
            assistant(false, "m", &format!("{bash},{fg}")),
            notice("t5"),
        ];
        let s = seen(&lines);
        assert_eq!((s.crons, s.wakeups, s.background, s.unread), (1, 1, 1, 0));
        // the other cron deleted, the command's notice: nothing open but the wakeup
        let mut more = lines.to_vec();
        more.push(assistant(
            false,
            "m",
            &del.replace("fd429b32", "dc17f722").replace("t3", "t8"),
        ));
        more.push(notice("t6"));
        let s = seen(&more);
        assert_eq!((s.crons, s.wakeups, s.background), (0, 1, 0));
        // a cron whose result names no id stays open
        let s = seen(&[assistant(false, "m", cron), result("t1", "something else")]);
        assert_eq!(s.crons, 1);
        // a marked line that is no JSON: unread; a last main line that is no JSON: no model
        let s = seen(&[
            assistant(false, "m", ""),
            r#"{"type":"assistant","isSidechain":false,"x":"CronCreate"#.to_owned(),
        ]);
        assert_eq!((s.unread, s.model.as_deref()), (1, None));
    }

    /// Past MOST_BYTES nothing is said; a line past LINE_MOST is not parsed, and one with a marker counts as unread.
    #[test]
    fn the_bounds_refuse_rather_than_guess() {
        let long = format!(
            r#"{{"type":"user","x":"run_in_background {}"}}"#,
            "a".repeat(LINE_MOST)
        );
        let s = seen(&[assistant(false, "m", ""), long]);
        assert_eq!((s.unread, s.model.as_deref()), (1, Some("m")));
        struct Endless;
        impl std::io::Read for Endless {
            fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
                b.fill(b'a');
                Ok(b.len())
            }
        }
        let r = std::io::BufReader::new(Endless);
        assert_eq!(read(r), Err(Unreadable::TooBig));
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
