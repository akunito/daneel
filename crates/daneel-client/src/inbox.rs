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
const REFUSED: i64 = 3600;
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

/// A base32 character's value.
fn value(c: u8) -> Option<u8> {
    match c {
        b'a'..=b'z' => Some(c - b'a'),
        b'2'..=b'7' => Some(c - b'2' + 26),
        _ => None,
    }
}

/// Whether `s` is an id in the one spelling: the last character carries 3 bits, and the 2 below them are zero.
pub(crate) fn is_spelled(s: &str) -> bool {
    s.len() == 26
        && s.bytes().all(|c| value(c).is_some())
        && value(s.as_bytes()[25]).is_some_and(|v| v & 3 == 0)
}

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
}

impl Rids {
    /// A missing file is an empty list; a line that is not three good fields is left out (and never rewritten: the file is only appended).
    pub(crate) fn load(path: PathBuf) -> io::Result<Rids> {
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        let lines = text
            .lines()
            .filter_map(|l| {
                let mut f = l.split('\t');
                let (conv, seen, rid) = (f.next()?, f.next()?, f.next()?);
                if f.next().is_some() || !good_conv(conv) || !is_spelled(rid) {
                    return None;
                }
                Some(Line {
                    conv: conv.to_owned(),
                    seen: seen.parse().ok()?,
                    rid: rid.to_owned(),
                })
            })
            .collect();
        Ok(Rids { path, lines })
    }

    fn add(&mut self, line: Line) -> io::Result<()> {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        let dir = self.path.parent().unwrap_or(Path::new("/"));
        let fresh = !self.path.exists();
        if fresh {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)?;
        }
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(&self.path)?;
        f.write_all(format!("{}\t{}\t{}\n", line.conv, line.seen, line.rid).as_bytes())?;
        f.sync_all()?;
        if fresh {
            // the new name is kept too
            std::fs::File::open(dir)?.sync_all()?;
        }
        self.lines.push(line);
        Ok(())
    }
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
    let known = |rids: &Rids, conv: &str, rid: &str| {
        rids.lines.iter().any(|l| l.conv == conv && l.rid == rid)
    };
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
                    .lines
                    .iter()
                    .find(|l| l.conv == p.conv && !taken.contains(&l.rid))
                    .map(|l| l.rid.clone());
                match free {
                    Some(r) => r,
                    None => {
                        let Ok(r) = mint() else { continue };
                        let line = Line {
                            conv: p.conv.to_owned(),
                            seen: now,
                            rid: r.clone(),
                        };
                        if rids.add(line).is_err() {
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
pub(crate) fn words(state: &str) -> Option<(&'static str, Option<&'static str>)> {
    Some(match AgentState::from_wire(state)? {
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

/// The report's one line: `v`, `speaks`, `host`, `at`, `sessions`, and per session only what section 1 names.
pub(crate) fn report(host: &str, at: i64, sessions: &[Session]) -> String {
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
    Value::object([
        ("v", Value::from(1i64)),
        ("speaks", Value::Array(vec![Value::from(1i64)])),
        ("host", Value::from(host)),
        ("at", Value::from(at)),
        ("sessions", Value::Array(list)),
    ])
    .to_string()
}

/// When the next report goes, from what is known now: a change waits for the next minute boundary; the server's asking too, but never
/// within a minute of the last; without either, ten minutes after the last. `None` before the first report: at the first boundary.
pub(crate) fn due(now: i64, last: Option<i64>, changed: bool, asked: bool) -> i64 {
    let boundary = (now / MINUTE + 1) * MINUTE;
    match last {
        None => boundary,
        Some(l) if changed => boundary.max(l + MINUTE),
        Some(l) if asked => boundary.max(l + MINUTE),
        Some(l) => l + QUIET,
    }
}

/// What came of a call.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Sent {
    /// 2xx; whether the answer asks for a report again.
    Ok { asked: bool },
    /// 401 or 403: tried again in an hour.
    Refused(u16),
    /// Anything else: the poll's backoff.
    Failed,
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

/// A string as curl's config file reads one between double quotes.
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
pub(crate) fn curl_config(url: &str, token: &str, body: &str) -> String {
    format!(
        "url = {}\nheader = {}\nheader = \"Content-Type: application/json\"\ndata-binary = {}\n",
        quoted(&format!("{url}/v1/report")),
        quoted(&format!("Authorization: Bearer {token}")),
        quoted(body)
    )
}

/// curl's argv: `-q` first (no .curlrc of the user's adds `-k`, a proxy or a redirect), https only, no `-L`, its limits.
pub(crate) const CURL_ARGS: [&str; 12] = [
    "-q",
    "--proto",
    "=https",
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

/// One report, POSTed. The token is read at each call.
pub(crate) fn post(inbox: &Inbox, body: &str) -> Sent {
    let Some(token) = token(&inbox.token_file) else {
        return Sent::Refused(0);
    };
    let config = curl_config(&inbox.url, &token, body);
    let Ok(input) = daneel_sys::memory_file(config.as_bytes()) else {
        return Sent::Failed;
    };
    let mut c = std::process::Command::new("curl");
    c.args(CURL_ARGS);
    let Ok(f) = daneel_transport::run_with(
        &mut c,
        input.into(),
        Duration::from_secs(25),
        MAX_ANSWER + 16,
    ) else {
        return Sent::Failed;
    };
    let out = String::from_utf8_lossy(&f.stdout);
    let (answer, code) = out.rsplit_once('\n').unwrap_or(("", &out));
    match code.trim().parse::<u16>() {
        Ok(200..=299) => Sent::Ok {
            asked: daneel_json::parse(answer.trim())
                .ok()
                .and_then(|v| v.get("report").and_then(Value::as_bool))
                == Some(true),
        },
        Ok(c @ (401 | 403)) => Sent::Refused(c),
        _ => Sent::Failed,
    }
}

/// The file of rids.
pub(crate) fn rids_path() -> Option<PathBuf> {
    crate::terminal::state_path("rids")
}

/// The sessions of this machine's last answer, each pane once (a session group lists a pane in each of its sessions), with an id each,
/// the panes given their `@daneel_rid` where they lack it. `since`: kept per id, the minute its state was first seen.
pub(crate) fn sessions(
    config: &Config,
    inbox: &Inbox,
    reply: &Reply,
    carried: &[(u32, String)],
    rids: &mut Rids,
    seen: &mut Vec<(String, &'static str, Option<&'static str>, i64)>,
    now: i64,
) -> Vec<Session> {
    let mut panes: Vec<Pane<'_>> = Vec::new();
    for p in &reply.panes {
        if panes.iter().any(|q| q.pane_id == p.pane_id) {
            continue;
        }
        let Some((_, conv)) = agent_of(p) else {
            continue;
        };
        if !good_conv(conv) || words(&p.state).is_none() {
            continue;
        }
        panes.push(Pane {
            pane_id: p.pane_id,
            conv,
            carried: carried
                .iter()
                .find(|(id, _)| *id == p.pane_id)
                .map(|(_, r)| r.as_str()),
        });
    }
    let given = assign(&mut panes, rids, now, &mut || random16().map(|b| spell(&b)));
    let mut out = Vec::with_capacity(given.len());
    for (pane_id, rid) in given {
        if carried
            .iter()
            .find(|(id, _)| *id == pane_id)
            .map(|(_, r)| r.as_str())
            != Some(&rid)
        {
            // only the service sets it; any other program may too, which is why the rid file decides
            let _ = daneel_transport::local_tmux(
                config,
                &[
                    "set-option",
                    "-p",
                    "-t",
                    &format!("%{pane_id}"),
                    "@daneel_rid",
                    &rid,
                ],
                Duration::from_secs(2),
            );
        }
        let Some(p) = reply.panes.iter().find(|p| p.pane_id == pane_id) else {
            continue;
        };
        let (Some((agent, _)), Some((state, kind))) = (agent_of(p), words(&p.state)) else {
            continue;
        };
        let minute = now / MINUTE * MINUTE;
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
    out
}

/// The panes' `@daneel_rid` as tmux has them now.
pub(crate) fn carried(config: &Config) -> Option<Vec<(u32, String)>> {
    let out = daneel_transport::local_tmux(
        config,
        &["list-panes", "-a", "-F", "#{pane_id} #{@daneel_rid}"],
        Duration::from_secs(2),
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

/// The next wait after a failure: from 5 s, doubling, up to ten minutes.
pub(crate) fn backoff(failures: u32) -> i64 {
    (FIRST_RETRY << failures.min(10)).min(QUIET)
}

/// After a 401 or a 403.
pub(crate) const REFUSED_WAIT: i64 = REFUSED;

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
        }
    }

    fn rids(test: &str) -> (daneel_lab::LabRoot, Rids) {
        let dir = daneel_lab::LabRoot::new(test);
        let r = Rids::load(dir.path().join("state").join("rids")).expect("load");
        (dir, r)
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

    /// The coordinator's condition: a session with everything a pane can say goes out with only what section 1 names.
    #[test]
    fn a_rich_session_says_only_the_allowed_fields() {
        let secret = [
            "a-very-long-window-name-that-says-what-the-person-works-on-and-more-and-more-beyond-sixty-four",
            "/srv/projects/private-repo",
            "feature/secret-branch",
            "Do you want to delete production.db?",
            "conversation-id-123",
        ];
        let mut p = pane(7, "main", "blocked:question", secret[4]);
        p.window_name = format!("{} {}", secret[0], secret[2]);
        p.path = secret[1].to_owned();
        p.title = format!("{} {}", secret[3], secret[2]);
        let s = Session {
            rid: spell(&[3; 16]),
            agent: agent_of(&p).expect("agent").0,
            state: words(&p.state).expect("words").0,
            kind: words(&p.state).expect("words").1,
            since: 120,
            window: None,
        };
        let body = report("host-a", 180, std::slice::from_ref(&s));
        let v = daneel_json::parse(&body).expect("json");
        let keys = |v: &Value| {
            v.as_object()
                .expect("object")
                .iter()
                .map(|(k, _)| k.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(&v), ["v", "speaks", "host", "at", "sessions"]);
        let one = &v
            .get("sessions")
            .and_then(Value::as_array)
            .expect("sessions")[0];
        assert_eq!(keys(one), ["id", "agent", "state", "since", "kind"]);
        for x in secret {
            assert!(!body.contains(x), "{x} in {body}");
        }
        assert_eq!(
            body,
            format!(
                r#"{{"v":1,"speaks":[1],"host":"host-a","at":180,"sessions":[{{"id":"{}","agent":"claude","state":"asks","since":120,"kind":"question"}}]}}"#,
                s.rid
            )
        );
        // with inbox.report_window: the name, cleaned and cut, and still nothing else
        let with = Session {
            window: Some(window(&p.window_name)),
            ..s
        };
        let body = report("host-a", 180, &[with]);
        let one = &daneel_json::parse(&body)
            .expect("json")
            .get("sessions")
            .and_then(Value::as_array)
            .expect("sessions")[0]
            .clone();
        assert_eq!(
            keys(one),
            ["id", "agent", "state", "since", "kind", "window"]
        );
        assert_eq!(
            one.get("window")
                .and_then(Value::as_str)
                .map(|w| w.chars().count()),
            Some(64)
        );
        for x in &secret[1..] {
            assert!(!body.contains(x), "{x} in {body}");
        }
    }

    #[test]
    fn when_the_report_goes() {
        // the first at the next minute boundary
        assert_eq!(due(1000, None, false, false), 1020);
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
        let c = curl_config("https://inbox.example.org", "t0k.en-_~+/=", body);
        assert_eq!(
            c,
            "url = \"https://inbox.example.org/v1/report\"\nheader = \"Authorization: Bearer t0k.en-_~+/=\"\nheader = \"Content-Type: application/json\"\ndata-binary = \"{\\\"v\\\":1,\\\"host\\\":\\\"a\\\\\\\"b\\\\\\\\c\\\"}\"\n"
        );
        assert_eq!(&CURL_ARGS[..3], ["-q", "--proto", "=https"]);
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
}
