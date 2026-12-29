//! Send a file's popup (`daneel send-file --popup HOST SERVER PANE`; the tab menu, the panel's row menu and the palette open it): one field
//! that a drop, a paste or typing fills; ⏎ says what would be sent (its real path, links followed, its name there, its size, the machine)
//! and waits for ⏎ again; then the file goes by the agent's `put` and its path there alone is pasted into that pane's prompt by `paste`, with
//! all of paste's checks and never sent. A drop on a tab itself is never acted on: only this popup sends (a pasted path is no wish to copy a file, and a screen can talk a person into pasting one). On this machine nothing
//! is copied: the file's own path is pasted.

use crate::erase::erase;
use crate::view::{dim_style, head_style, lines_of, small, too_small, trouble_style, words_style};
use daneel_client::own;
use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
use daneel_i18n::sendfile as t;
use daneel_proto::Pasted;
use daneel_term::{Event, Frame, Key, Terminal, columns, fits};
use daneel_transport::send::{Pin, Sent};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// What the field gives, checked: the real path (links followed: a link to a private key is seen here before ⏎), its size, its own name and
/// the name it gets there; `pin` the file's device and inode, so that the file sent is the one shown, never another put at its path since.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Chosen {
    pub(crate) real: String,
    pub(crate) size: u64,
    pub(crate) name: String,
    pub(crate) there: String,
    pub(crate) pin: Pin,
}

/// The most the field holds, in bytes: a path is at most 4 KiB, and the field is drawn on every frame.
const FIELD_MAX: usize = 16 * 1024;

/// A path from the field: each line first literally; only where no such file exists, one level of shell quoting (`'a b'`,
/// `a\ b`, `"a b"`) or a `file://` prefix taken off, and a leading `~/` made `home`'s. No shell is run, nothing else is expanded (`*`, `$`
/// and a backtick stay as they are). Empty lines are no lines (a drop ends in one). One file a send: more lines are refused, all of them.
/// A path is whole, from `/`: the popup's own folder is nothing the person sees.
pub(crate) fn read_field(text: &str, home: Option<&str>) -> Result<PathBuf, String> {
    let mut lines = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .filter(|l| !l.trim().is_empty());
    let Some(line) = lines.next() else {
        return Err(t::NOTHING.get().to_owned());
    };
    let more = lines.count();
    if more > 0 {
        return Err(t::ONE_AT_A_TIME.fill(&[&(more + 1)]).to_string());
    }
    let exists = |p: &Path| p.is_absolute() && std::fs::symlink_metadata(p).is_ok();
    let literal = Path::new(line);
    if exists(literal) {
        return Ok(literal.to_owned());
    }
    let unquoted = match line.strip_prefix("file://") {
        Some(rest) => from_uri(rest),
        None => shell_word(line, home),
    };
    let Some(p) = unquoted else {
        return Err(t::NO_SUCH_FILE.fill(&[&shown(line)]).to_string());
    };
    if !p.is_absolute() {
        return Err(t::NOT_WHOLE.fill(&[&shown(line)]).to_string());
    }
    if !exists(&p) {
        return Err(t::NO_SUCH_FILE.fill(&[&shown(line)]).to_string());
    }
    Ok(p)
}

/// `file://` taken off: `localhost` before the path is this machine, `%XX` a byte. Anything else (another host, a bad escape) is none.
fn from_uri(rest: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let b = rest.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = |c: u8| (c as char).to_digit(16);
            let (hi, lo) = (
                b.get(i + 1).and_then(|c| hex(*c))?,
                b.get(i + 2).and_then(|c| hex(*c))?,
            );
            out.push((hi * 16 + lo) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    Some(PathBuf::from(std::ffi::OsString::from_vec(out)))
}

/// One shell word with one level of quoting taken off, as sh reads it, and nothing expanded but a leading unquoted `~/`. Blanks outside quotes
/// around it go; a blank between two words, a quote left open or a trailing backslash: none (that is not one path).
fn shell_word(line: &str, home: Option<&str>) -> Option<PathBuf> {
    let s = line.trim_matches([' ', '\t']);
    let mut out = String::with_capacity(s.len());
    let tilde = s.starts_with("~/");
    let mut it = s.chars().skip(if tilde { 1 } else { 0 });
    while let Some(c) = it.next() {
        match c {
            '\'' => loop {
                match it.next()? {
                    '\'' => break,
                    c => out.push(c),
                }
            },
            '"' => loop {
                match it.next()? {
                    '"' => break,
                    '\\' => match it.next()? {
                        c @ ('"' | '\\' | '$' | '`') => out.push(c),
                        c => {
                            out.push('\\');
                            out.push(c);
                        }
                    },
                    c => out.push(c),
                }
            },
            '\\' => out.push(it.next()?),
            ' ' | '\t' => return None,
            c => out.push(c),
        }
    }
    if tilde {
        let home = home.filter(|h| h.starts_with('/'))?;
        out.insert_str(0, home.trim_end_matches('/'));
    }
    Some(PathBuf::from(out))
}

/// A text of the person's as it may be drawn: a control character is a `?` (a pasted escape is never written to the terminal).
fn shown(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

/// The file at `path`, checked as `send_file` will (a regular file after links, at most PUT_MAX to another machine), with its real path: what
/// is drawn and later pasted must pass `paste_text_ok`, and carry no newline or tab.
pub(crate) fn check(path: &Path, local: bool) -> Result<Chosen, String> {
    let real = std::fs::canonicalize(path)
        .map_err(|e| format!("{}: {e}", shown(&path.to_string_lossy())))?;
    let m =
        std::fs::metadata(&real).map_err(|e| format!("{}: {e}", shown(&real.to_string_lossy())))?;
    let real = real
        .into_os_string()
        .into_string()
        .map_err(|_| t::PATH_NOT_UTF8.get().to_owned())?;
    if daneel_proto::paste_text_ok(&real).is_err() || real.contains(['\n', '\t']) {
        return Err(t::PATH_NOT_SHOWN.get().to_owned());
    }
    if !m.is_file() {
        return Err(t::NOT_A_FILE.fill(&[&real]).to_string());
    }
    if !local && m.len() > daneel_proto::PUT_MAX {
        let mib = daneel_proto::PUT_MAX / (1024 * 1024);
        return Err(t::TOO_BIG.fill(&[&real, &mib]).to_string());
    }
    let name = real.rsplit('/').next().unwrap_or_default().to_owned();
    Ok(Chosen {
        there: own::put_name(&name),
        name,
        size: m.len(),
        pin: Pin::of(&m),
        real,
    })
}

/// The end of `text` in `room` columns, `…` before it where it is cut: a path keeps its file name.
fn tail_fit(text: &str, room: usize) -> std::borrow::Cow<'_, str> {
    if columns(text) <= room {
        return text.into();
    }
    let mut start = text.len();
    let mut used = 0;
    for (i, c) in text.char_indices().rev() {
        used += columns(&text[i..i + c.len_utf8()]);
        if used + 1 > room {
            break;
        }
        start = i;
    }
    format!("…{}", &text[start..]).into()
}

/// A size as a person reads it: bytes, then kB and MB by thousands, one decimal (`2.1 MB`).
pub(crate) fn size_words(n: u64) -> String {
    let d = |v: f64, unit: &str| format!("{} {unit}", daneel_i18n::Decimal::new(v, 1));
    match n {
        0..1_000 => format!("{n} B"),
        1_000..1_000_000 => d(n as f64 / 1e3, "kB"),
        _ => d(n as f64 / 1e6, "MB"),
    }
}

/// A send that failed after Esc: whether it may have arrived all the same (its last byte read by ssh), so that it is said and the popup
/// is not closed on it. A file of 0 bytes is all read as soon as ssh runs: there only the stop's or the answer's wait says so (send.rs's
/// "not confirmed"); a refusal before ssh ran sent nothing (audit: it closed without a word).
fn maybe_there(size: u64, read: u64, code: Code) -> bool {
    read >= size && (size > 0 || matches!(code, Code::NotPasted | Code::HostTimeout))
}

/// Where the popup is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    /// The field is filled; `said`: why the last ⏎ found nothing to send.
    Typing { said: Option<String> },
    /// What would be sent, until ⏎ again.
    Confirm(Chosen),
    /// Sent now; `stopping`: Esc was pressed, and ssh is being ended.
    Sending { chosen: Chosen, stopping: bool },
    /// There (or this machine's own), and its path is being pasted.
    Pasting { path: String },
    /// There, the paste refused or failed: `why`; `again`: p may try again (not for a pane that runs no agent). `said`: what c did.
    NotPasted {
        path: String,
        why: String,
        again: bool,
        said: Option<String>,
    },
}

/// What a worker thread hands back.
enum Outcome {
    Sent(Result<Sent, Error>),
    Pasted(Result<Pasted, Error>),
}

/// What the worker and the popup share: how far ssh has read, the stop flag Esc sets, and the outcome.
#[derive(Default)]
struct Shared {
    read: AtomicU64,
    size: AtomicU64,
    stop: AtomicBool,
    done: Mutex<Option<Outcome>>,
}

/// The popup's frame. `field`: what was dropped, pasted or typed; `host`: the machine as shown.
pub(crate) fn frame(
    stage: &Stage,
    field: &str,
    host: &str,
    percent: u64,
    w: usize,
    h: usize,
) -> Frame {
    if too_small(w, h) {
        return small(w, h);
    }
    let mut f = Frame::new(w, h);
    let room = w.saturating_sub(2);
    // the field: its end, where typing goes, with `…` before a cut; a line end shows as ⏎
    let label = t::FIELD.get();
    let x = f.put(1, 0, label, dim_style(), room) + 2;
    let text = shown(&field.replace('\n', "⏎"));
    // one column for the cursor
    let left = w.saturating_sub(x + 2);
    let end = f.put(x, 0, &tail_fit(&text, left), words_style(), left);
    if matches!(stage, Stage::Typing { .. }) {
        f.put(end, 0, "▏", head_style(), 1);
    }
    let foot = h - 1;
    let mut y = 2;
    let mut say = |f: &mut Frame, text: &str, style| {
        for line in lines_of(text, room) {
            if y >= foot {
                break;
            }
            f.put(1, y, line, style, room);
            y += 1;
        }
    };
    let keys = match stage {
        Stage::Typing { said } => {
            if field.trim().is_empty() {
                say(&mut f, t::HINT.get(), dim_style());
            }
            if let Some(s) = said {
                say(&mut f, s, trouble_style());
            }
            t::KEYS_TYPING.get()
        }
        Stage::Confirm(c) | Stage::Sending { chosen: c, .. } => {
            // one line, cut at its start: the file's name and the line under it stay in a small popup
            let from = t::FROM.get();
            let path = tail_fit(&c.real, room.saturating_sub(columns(from) + 2));
            say(&mut f, &format!("{from}  {path}"), dim_style());
            let line = if host.is_empty() {
                t::CONFIRM_HERE
                    .fill(&[&c.name, &size_words(c.size)])
                    .to_string()
            } else {
                t::CONFIRM_THERE
                    .fill(&[&c.name, &c.there, &size_words(c.size), &host])
                    .to_string()
            };
            say(&mut f, &line, head_style());
            match stage {
                Stage::Sending { stopping: true, .. } => {
                    say(&mut f, t::STOPPING.get(), dim_style());
                    ""
                }
                Stage::Sending { .. } => {
                    say(
                        &mut f,
                        &t::SENDING.fill(&[&percent]).to_string(),
                        words_style(),
                    );
                    t::KEYS_SENDING.get()
                }
                _ if host.is_empty() => t::KEYS_CONFIRM_HERE.get(),
                _ => t::KEYS_CONFIRM.get(),
            }
        }
        Stage::Pasting { path } => {
            say(&mut f, &t::PASTING.fill(&[path]).to_string(), words_style());
            ""
        }
        Stage::NotPasted {
            path,
            why,
            again,
            said,
        } => {
            say(
                &mut f,
                &t::THERE_NOT_PASTED.fill(&[path, &shown(why)]).to_string(),
                trouble_style(),
            );
            if let Some(s) = said {
                say(&mut f, s, words_style());
            }
            if *again {
                t::KEYS_NOT_PASTED.get()
            } else {
                t::KEYS_SHELL.get()
            }
        }
    };
    let (n, _) = fits(keys, room);
    f.put(1, foot, &keys[..n], dim_style(), room);
    f
}

/// Why a paste refused, in the popup's words.
fn why_refused(p: Pasted) -> (&'static str, bool) {
    match p {
        // Daneel types nothing into a shell: trying again would not change that
        Pasted::NotAgent => (t::PASTE_NOT_AGENT.get(), false),
        Pasted::NoBracketedPaste => (t::PASTE_NO_BRACKETED.get(), true),
        // until a person takes the role off: trying again changes nothing before that
        Pasted::Held => (t::PASTE_HELD.get(), false),
        Pasted::Busy | Pasted::Pasted => (t::PASTE_BUSY.get(), true),
    }
}

/// Until Esc, or a path pasted. `server` PID-START and `pane` the pane's number there, as `paste` takes them.
pub fn popup(config: &Config, host: &Host, server: &str, pane: u32) -> Result<(), Error> {
    let failed = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let mut terminal = Terminal::open().map_err(failed)?;
    let home = std::env::var("HOME").ok();
    // this machine: no "to …" line, its own path is pasted
    let shown_host = if host.local {
        String::new()
    } else {
        config
            .hosts
            .iter()
            .find(|h| h.name == host.name)
            .map_or(host.name.clone(), |h| h.label().to_owned())
    };
    let shared = Arc::new(Shared::default());
    let mut job: Option<std::thread::JoinHandle<()>> = None;
    let mut field = String::new();
    let mut stage = Stage::Typing { said: None };
    let mut closing = false;
    // when Esc was first seen, for the bound on how long a closing popup waits for its worker
    let mut closed: Option<Instant> = None;
    let start = |job: &mut Option<std::thread::JoinHandle<()>>,
                 f: Box<dyn FnOnce() -> Outcome + Send>| {
        let s = Arc::clone(&shared);
        let spawned = std::thread::Builder::new().spawn(move || {
            let o = f();
            *s.done.lock().unwrap_or_else(PoisonError::into_inner) = Some(o);
        });
        match spawned {
            Ok(h) => {
                *job = Some(h);
                Ok(())
            }
            Err(e) => Err(format!("no thread to send with: {e}")),
        }
    };
    let paste = |path: String| -> Box<dyn FnOnce() -> Outcome + Send> {
        let (config, host, server) = (config.clone(), host.clone(), server.to_owned());
        Box::new(move || Outcome::Pasted(own::paste_to(&config, &host, &server, pane, &path)))
    };
    loop {
        // what the worker did
        let done = shared
            .done
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(o) = done {
            if let Some(h) = job.take() {
                let _ = h.join();
            }
            match (o, &stage) {
                (Outcome::Sent(Ok(sent)), Stage::Sending { stopping, .. }) => {
                    if *stopping || closing {
                        // ended before the stop was seen: it is there, and says so instead of a paste nobody asked for
                        stage = Stage::NotPasted {
                            path: sent.path,
                            why: t::STOPPED_THERE.get().to_owned(),
                            again: true,
                            said: None,
                        };
                        closing = false;
                        closed = None;
                    } else {
                        stage = Stage::Pasting {
                            path: sent.path.clone(),
                        };
                        if let Err(why) = start(&mut job, paste(sent.path.clone())) {
                            stage = Stage::NotPasted {
                                path: sent.path,
                                why,
                                again: true,
                                said: None,
                            };
                        }
                    }
                }
                (Outcome::Sent(Err(e)), _) => {
                    let size = shared.size.load(Relaxed);
                    if closing && maybe_there(size, shared.read.load(Relaxed), e.code) {
                        // stopped after ssh had read its last byte: whether it arrived is not known, and it is said so, not closed on
                        stage = Stage::Typing {
                            said: Some(t::NOT_CONFIRMED.get().to_owned()),
                        };
                        closing = false;
                        closed = None;
                        continue;
                    }
                    if closing {
                        return Ok(());
                    }
                    stage = Stage::Typing {
                        said: Some(e.message),
                    };
                }
                (Outcome::Pasted(r), Stage::Pasting { path }) => {
                    let path = path.clone();
                    match r {
                        Ok(Pasted::Pasted) => return Ok(()),
                        Ok(p) => {
                            let (why, again) = why_refused(p);
                            stage = Stage::NotPasted {
                                path,
                                why: why.to_owned(),
                                again,
                                said: None,
                            };
                        }
                        Err(e) => {
                            stage = Stage::NotPasted {
                                path,
                                why: e.message,
                                again: true,
                                said: None,
                            };
                        }
                    }
                    if closing {
                        return Ok(());
                    }
                }
                _ => {}
            }
        }
        let size = shared.size.load(Relaxed);
        let percent = (shared.read.load(Relaxed).min(size) * 100)
            .checked_div(size)
            .unwrap_or(100);
        let (w, h) = terminal.size();
        if terminal
            .show(frame(&stage, &field, &shown_host, percent, w, h))
            .is_err()
        {
            shared.stop.store(true, Relaxed);
            closed.get_or_insert_with(Instant::now);
            closing = true;
        }
        if closing && job.is_none() {
            return Ok(());
        }
        let tick = if job.is_some() {
            Duration::from_millis(100)
        } else {
            Duration::from_secs(60)
        };
        for e in terminal.wait(None, tick) {
            let key = match e {
                Event::Quit | Event::Key(Key::Esc | Key::Ctrl('c')) => {
                    // ssh runs in a session of its own: it is ended by the worker, never left behind when this process goes
                    shared.stop.store(true, Relaxed);
                    closed.get_or_insert_with(Instant::now);
                    if let Stage::Sending { stopping, .. } = &mut stage {
                        *stopping = true;
                    }
                    closing = true;
                    if job.is_none() {
                        return Ok(());
                    }
                    continue;
                }
                Event::Key(k) => k,
                Event::Paste(p) if matches!(stage, Stage::Typing { .. } | Stage::Confirm(_)) => {
                    // a drop on what is confirmed is another file, not more of the same path
                    if matches!(stage, Stage::Confirm(_)) {
                        field.clear();
                    }
                    let said = if field.len() + p.len() > FIELD_MAX {
                        Some(t::FIELD_FULL.get().to_owned())
                    } else {
                        field.push_str(&p);
                        None
                    };
                    stage = Stage::Typing { said };
                    continue;
                }
                _ => continue,
            };
            match (&stage, key) {
                (Stage::Typing { .. }, Key::Enter) => {
                    stage = match read_field(&field, home.as_deref())
                        .and_then(|p| check(&p, host.local))
                    {
                        Ok(c) => Stage::Confirm(c),
                        Err(said) => Stage::Typing { said: Some(said) },
                    };
                }
                (Stage::Confirm(c), Key::Enter) if host.local => {
                    let path = c.real.clone();
                    stage = Stage::Pasting { path: path.clone() };
                    if let Err(why) = start(&mut job, paste(path.clone())) {
                        stage = Stage::NotPasted {
                            path,
                            why,
                            again: true,
                            said: None,
                        };
                    }
                }
                (Stage::Confirm(c), Key::Enter) => {
                    let chosen = c.clone();
                    shared.read.store(0, Relaxed);
                    shared.size.store(chosen.size, Relaxed);
                    shared.stop.store(false, Relaxed);
                    let (config, host, s) = (config.clone(), host.clone(), Arc::clone(&shared));
                    let real = PathBuf::from(&chosen.real);
                    let pin = chosen.pin;
                    closed = None;
                    let send = Box::new(move || {
                        let progress = |read, size| {
                            s.read.store(read, Relaxed);
                            s.size.store(size, Relaxed);
                        };
                        Outcome::Sent(own::send_file(
                            &config,
                            &host,
                            &real,
                            progress,
                            &s.stop,
                            Some(pin),
                        ))
                    });
                    stage = Stage::Sending {
                        chosen,
                        stopping: false,
                    };
                    if let Err(why) = start(&mut job, send) {
                        stage = Stage::Typing { said: Some(why) };
                    }
                }
                (
                    Stage::NotPasted {
                        path, again: true, ..
                    },
                    Key::Char('p'),
                ) => {
                    let path = path.clone();
                    stage = Stage::Pasting { path: path.clone() };
                    closed = None;
                    if let Err(why) = start(&mut job, paste(path.clone())) {
                        stage = Stage::NotPasted {
                            path,
                            why,
                            again: true,
                            said: None,
                        };
                    }
                }
                (Stage::NotPasted { path, .. }, Key::Char('c')) => {
                    let now = match own::copy(config, path) {
                        Ok(()) => t::PATH_COPIED.fill(&[path]).to_string(),
                        Err(why) => why.to_owned(),
                    };
                    if let Stage::NotPasted { said, .. } = &mut stage {
                        *said = Some(now);
                    }
                }
                (Stage::Typing { .. } | Stage::Confirm(_), k) => {
                    if let Key::Char(c) = k {
                        if field.len() + c.len_utf8() <= FIELD_MAX {
                            field.push(c);
                        }
                    } else if !erase(&mut field, k) {
                        continue;
                    }
                    stage = Stage::Typing { said: None };
                }
                _ => {}
            }
        }
        // a worker that does not end after Esc is not waited for long: the process going takes nothing of ssh with it (its own session), so
        // it is waited for at most 3 s more and then left to the far side, which removes what it had once its input ends
        if closing && job.is_some() && closed.is_some_and(|c| c.elapsed() > Duration::from_secs(3))
        {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("daneel-sendfile-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir");
        d
    }

    /// The field: literally first; quoting, `file://` and `~/` only where no such file is; `*` and `$` never expanded; one file at a time.
    #[test]
    fn the_field_is_read_as_the_design_says() {
        let d = dir("field");
        let blank = d.join("report 1.pdf");
        std::fs::write(&blank, b"x").expect("write");
        let quoted_name = d.join("'q'");
        std::fs::write(&quoted_name, b"x").expect("write");
        let star = d.join("a*");
        std::fs::write(&star, b"x").expect("write");
        let ds = d.to_str().expect("utf-8");
        let read = |s: &str| read_field(s, Some(ds));
        // as it is, a blank in the name, and a drop's line end
        assert_eq!(read(&format!("{ds}/report 1.pdf")), Ok(blank.clone()));
        assert_eq!(read(&format!("{ds}/report 1.pdf\n")), Ok(blank.clone()));
        assert_eq!(read(&format!("{ds}/report 1.pdf\r\n")), Ok(blank.clone()));
        // one level of quoting, as a shell prompt's drop gives it
        assert_eq!(read(&format!("'{ds}/report 1.pdf'")), Ok(blank.clone()));
        assert_eq!(read(&format!("{ds}/report\\ 1.pdf")), Ok(blank.clone()));
        assert_eq!(read(&format!("\"{ds}/report 1.pdf\"")), Ok(blank.clone()));
        assert_eq!(read(&format!("  '{ds}/report 1.pdf'  ")), Ok(blank.clone()));
        assert_eq!(
            read(&format!("file://{ds}/report%201.pdf")),
            Ok(blank.clone())
        );
        assert_eq!(
            read(&format!("file://localhost{ds}/report%201.pdf")),
            Ok(blank.clone())
        );
        assert_eq!(read("~/report\\ 1.pdf"), Ok(blank.clone()));
        // a name that looks quoted is taken as it is when it exists
        assert_eq!(read(&format!("{ds}/'q'")), Ok(quoted_name.clone()));
        // * is a character: the file named a* is that one, and a* is no pattern for another
        assert_eq!(read(&format!("{ds}/a*")), Ok(star.clone()));
        assert!(
            read(&format!("{ds}/re*"))
                .unwrap_err()
                .starts_with("no such file")
        );
        assert!(
            read("$HOME/report 1.pdf")
                .unwrap_err()
                .starts_with("no such file")
        );
        assert!(
            read(&format!("\"{ds}/$x\""))
                .unwrap_err()
                .starts_with("no such file")
        );
        // two words are not one path; an open quote neither
        assert!(read(&format!("{ds}/report 1.pdf {ds}/a*")).is_err());
        assert!(
            read(&format!("'{ds}/report 1.pdf"))
                .unwrap_err()
                .starts_with("no such file")
        );
        // one at a time, every line a file or none
        assert_eq!(
            read(&format!("{ds}/report 1.pdf\n{ds}/a*")),
            Err("one file at a time: the field holds 2 lines".to_owned())
        );
        assert_eq!(read("\n \n"), Err(t::NOTHING.get().to_owned()));
        assert!(read("report1.pdf").unwrap_err().starts_with("a whole path"));
        assert!(
            read("report 1.pdf")
                .unwrap_err()
                .starts_with("no such file")
        );
        assert!(
            read("file://host-b/x")
                .unwrap_err()
                .starts_with("no such file")
        );
        // a control character is never drawn as it came
        let e = read("/nowhere/\u{1b}[31m").unwrap_err();
        assert!(!e.contains('\u{1b}'), "{e:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The check: links followed to the real path, a folder refused, the name there as put makes it, the size.
    #[test]
    fn the_check_follows_links_and_names_it_there() {
        let d = dir("check");
        let f = d.join("report 1.pdf");
        std::fs::write(&f, b"hello").expect("write");
        let link = d.join("link");
        std::os::unix::fs::symlink(&f, &link).expect("link");
        let c = check(&link, false).expect("checked");
        assert_eq!(c.real, f.to_str().expect("utf-8"));
        assert_eq!(
            (c.name.as_str(), c.there.as_str(), c.size),
            ("report 1.pdf", "report_1.pdf", 5)
        );
        assert!(check(&d, false).unwrap_err().contains("is not a file"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// After Esc: a file whose last byte ssh read may be there, and is said so; one of 0 bytes too when ssh ran (it closed without a word),
    /// not when it was refused before.
    #[test]
    fn a_stop_after_the_last_byte_is_said() {
        assert!(maybe_there(5, 5, Code::NotPasted));
        assert!(maybe_there(5, 5, Code::HostTimeout));
        assert!(!maybe_there(5, 4, Code::NotPasted));
        assert!(maybe_there(0, 0, Code::NotPasted));
        assert!(maybe_there(0, 0, Code::HostTimeout));
        assert!(!maybe_there(0, 0, Code::Usage));
        assert!(!maybe_there(0, 0, Code::Spawn));
    }

    #[test]
    fn sizes_read_as_a_person_reads_them() {
        assert_eq!(size_words(11), "11 B");
        assert_eq!(size_words(2_100), "2.1 kB");
        assert_eq!(size_words(2_100_000), "2.1 MB");
    }

    fn text(f: &Frame) -> String {
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
            .collect()
    }

    /// The confirm line as the design has it, to another machine and here; the keys of each stage.
    #[test]
    fn each_stage_says_what_it_does() {
        let c = Chosen {
            real: "/srv/example/report 1.pdf".to_owned(),
            size: 2_100_000,
            name: "report 1.pdf".to_owned(),
            there: "report_1.pdf".to_owned(),
            pin: Pin { dev: 0, ino: 0 },
        };
        // a long path in a small popup: cut at its start, the file's name and the line under it stay
        let long = Chosen {
            real: format!("/srv/{}/report 1.pdf", "deep/".repeat(30)),
            ..c.clone()
        };
        for (w, h) in [(30, 8), (40, 6), (80, 10)] {
            let t = text(&frame(
                &Stage::Confirm(long.clone()),
                "x",
                "host-b",
                0,
                w,
                h,
            ));
            assert!(
                t.contains("…") && t.contains("/report 1.pdf"),
                "{w}x{h}:\n{t}"
            );
            assert!(t.contains("report 1.pdf →"), "{w}x{h}:\n{t}");
            assert!(t.contains("⏎ send"), "{w}x{h}:\n{t}");
        }
        let t = text(&frame(
            &Stage::Confirm(c.clone()),
            "/srv/example/link",
            "host-b",
            0,
            80,
            10,
        ));
        assert!(
            t.contains("report 1.pdf → report_1.pdf · 2.1 MB · to host-b"),
            "{t}"
        );
        assert!(
            t.contains("from  /srv/example/report 1.pdf") && t.contains("⏎ send · esc close"),
            "{t}"
        );
        let t = text(&frame(&Stage::Confirm(c.clone()), "x", "", 0, 80, 10));
        assert!(
            t.contains("on this machine: its own path is pasted") && t.contains("⏎ paste"),
            "{t}"
        );
        let s = Stage::Sending {
            chosen: c,
            stopping: false,
        };
        assert!(text(&frame(&s, "x", "host-b", 42, 80, 10)).contains("sending 42 %"));
        let n = |again| Stage::NotPasted {
            path: "/srv/example/f".to_owned(),
            why: "it is working, asking or in error".to_owned(),
            again,
            said: None,
        };
        let t = text(&frame(&n(true), "x", "host-b", 0, 80, 10));
        assert!(
            t.contains("there: /srv/example/f · not pasted: it is working")
                && t.contains("p try again · c copy the path"),
            "{t}"
        );
        let t = text(&frame(&n(false), "x", "host-b", 0, 80, 10));
        assert!(
            t.contains("c copy the path") && !t.contains("p try again"),
            "{t}"
        );
        // a long field shows its end
        let long = format!("/{}/end-of-it", "a".repeat(200));
        let t = text(&frame(
            &Stage::Typing { said: None },
            &long,
            "host-b",
            0,
            40,
            8,
        ));
        assert!(t.contains("…") && t.contains("end-of-it"), "{t}");
        assert!(
            text(&frame(
                &Stage::Typing { said: None },
                "",
                "host-b",
                0,
                20,
                5
            ))
            .contains("too small")
        );
    }
}
