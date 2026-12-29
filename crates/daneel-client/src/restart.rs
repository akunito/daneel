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

/// What one tmux call says of the pane, as `pane_format` asks it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PaneSaid {
    pub dead: bool,
    pub view: bool,
    pub state: String,
    pub session: String,
    pub opencode: String,
    pub moving: String,
    pub stop: String,
    pub prompt: String,
}

/// The fields of `PaneSaid`, in this order, tab between them (a view as `own::VIEW_PANE` tells one). An option with a tab or a newline in it
/// makes another count of fields, and `pane_said` refuses the whole line.
pub fn pane_format() -> String {
    format!(
        "#{{pane_dead}}\t#{{?{},1,0}}\t#{{@claude}}\t#{{@claude_session}}\t#{{@opencode_session}}\t#{{@daneel_moving}}\t#{{@daneel_stop}}\t#{{@daneel_prompt}}",
        crate::own::VIEW_PANE
    )
}

/// `pane_format`'s answer, or None where it is not one.
pub fn pane_said(line: &str) -> Option<PaneSaid> {
    let f: Vec<&str> = line.trim_end_matches('\n').split('\t').collect();
    let [dead, view, state, session, opencode, moving, stop, prompt] = f[..] else {
        return None;
    };
    Some(PaneSaid {
        dead: dead == "1",
        view: view == "1",
        state: state.to_owned(),
        session: session.to_owned(),
        opencode: opencode.to_owned(),
        moving: moving.to_owned(),
        stop: stop.to_owned(),
        prompt: prompt.to_owned(),
    })
}

/// The prompt box as a capture of the pane's screen shows it (measured on 2.1.354: typed text follows `❯` and a no-break space in the default
/// colour; a dialog shows `enter to confirm` and `esc to …`; the free prompt's footer `? for shortcuts` or the mode line). No prompt
/// suggestion appeared in the lab, so text there, whatever it is, is unsent text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Free,
    Typed,
    Dialog,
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
    let Some(prompt) = screen
        .lines()
        .rev()
        .find_map(|l| l.trim_start().strip_prefix("❯\u{a0}"))
    else {
        return Input::Unknown;
    };
    if !prompt.trim().is_empty() {
        return Input::Typed;
    }
    if footer { Input::Free } else { Input::Unknown }
}

/// A turn's record on the pane (`@daneel_stop`, the agent's prompt hook), taken only where it is this conversation's and of its last prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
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
    let [one, _at, s, pid, model, effort, mode, bg, crons, _window] = w[..] else {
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
}

/// The decision: each check with its answer, what would be given back, and the first refusal.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Decision {
    pub checks: Vec<(&'static str, String)>,
    pub give: Vec<(&'static str, String)>,
    pub refused: Option<&'static str>,
}

/// A model's word without a suffix in brackets.
fn base(m: &str) -> &str {
    m.find('[').map_or(m, |i| &m[..i])
}

/// The words a resume is given back by flag: a model, an effort. 1 to 64 of the record's word rule.
fn word_ok(w: &str) -> bool {
    !w.is_empty()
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
    let claude = !p.session.is_empty() && p.opencode.is_empty();
    check(
        &mut d,
        "agent",
        claude,
        if claude {
            "Claude".into()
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
            "a restart failed: a person must look first (daneel restart --clear)".into()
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
            Input::Unknown => "not seen".into(),
        },
    );
    let record = record_of(&p.stop, &p.prompt, &p.session);
    let seen = match &f.transcript {
        Some(Ok(s)) => Some(s),
        _ => None,
    };
    check(
        &mut d,
        "transcript",
        seen.is_some(),
        match &f.transcript {
            None => "none".into(),
            Some(Err(Unreadable::TooBig)) => "too big".into(),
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
    check(&mut d, "unread", seen.unread == 0, seen.unread.to_string());
    let crons = seen.crons + seen.wakeups + record.as_ref().map_or(0, |r| r.crons as usize);
    check(&mut d, "crons", crons == 0, crons.to_string());
    let bg = seen.background + record.as_ref().map_or(0, |r| r.background as usize);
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
    let f = projects.parent()?.join("settings.json");
    if std::fs::metadata(&f).ok()?.len() > 1 << 20 {
        return None;
    }
    let v = daneel_json::parse_bytes(&std::fs::read(f).ok()?).ok()?;
    v.get("model")?.as_str().map(str::to_owned)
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
    f.input = daneel_transport::local_tmux(config, &["capture-pane", "-p", "-t", &target], t)
        .map(|screen| input_of(&screen));
    let session = p.session.clone();
    f.held = crate::private::id_ok(&session)
        && crate::terminal::state_path(crate::roles::HELD_DIR)
            .is_some_and(|d| std::fs::symlink_metadata(d.join(&session)).is_ok());
    f.stopped =
        crate::terminal::state_path(STOP_FILE).is_none_or(|s| std::fs::symlink_metadata(s).is_ok());
    if let Some(projects) = crate::usage::projects() {
        f.transcript = transcript_of(&projects, &session).map(|path| {
            std::fs::File::open(path)
                .map_err(|_| Unreadable::Io)
                .and_then(|file| read(std::io::BufReader::with_capacity(1 << 16, file)))
        });
        f.settings_model = settings_model(&projects);
    }
    f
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

    fn good() -> Facts {
        Facts {
            pane: Some(PaneSaid {
                state: "idle".into(),
                session: "s-1".into(),
                stop: "1 1798560000 s-1 p-7 claude-opus-5-6 low acceptEdits 0 0 1000000".into(),
                prompt: "s-1 p-7".into(),
                ..PaneSaid::default()
            }),
            transcript: Some(Ok(Seen {
                requested_model: Some("claude-opus-5-6".into()),
                model: Some("claude-opus-5-6".into()),
                effort: Some("low".into()),
                per_turn_effort: Some("low".into()),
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
        for i in [Input::Typed, Input::Dialog, Input::Unknown] {
            assert_eq!(with(&|f| f.input = Some(i)), Some("input"), "{i:?}");
        }
        assert_eq!(with(&|f| f.input = None), Some("input"));
        assert_eq!(with(&|f| f.transcript = None), Some("transcript"));
        assert_eq!(
            with(&|f| f.transcript = Some(Err(Unreadable::TooBig))),
            Some("transcript")
        );
        let seen = |change: &dyn Fn(&mut Seen)| {
            with(&|f: &mut Facts| {
                if let Some(Ok(s)) = f.transcript.as_mut() {
                    change(s);
                }
            })
        };
        assert_eq!(seen(&|s| s.unread = 1), Some("unread"));
        assert_eq!(seen(&|s| s.crons = 1), Some("crons"));
        assert_eq!(seen(&|s| s.wakeups = 1), Some("crons"));
        assert_eq!(seen(&|s| s.background = 1), Some("background"));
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
        let p = pane_said("0\t1\tidle\ts-1\t\t\tR\ts-1 p-7\n").expect("pane");
        assert!(!p.dead && p.view && p.state == "idle" && p.stop == "R" && p.prompt == "s-1 p-7");
        assert_eq!(pane_said("0\t1\tidle"), None);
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
