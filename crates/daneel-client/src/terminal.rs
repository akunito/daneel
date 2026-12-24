//! `daneel terminal check`: whether a Shift+click reaches a program in tmux, asked of whoever sits at the terminal, by a popup that reads one
//! press. What it found is kept in the state folder, for doctor and the settings popup.

use crate::line::{Popup, ShellLine};
use daneel_core::config::Config;
use daneel_core::{Code, Error};
use daneel_term::{Event, Frame, Key, Terminal};
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Reached,
    NotReached,
    Cancelled,
    NoClient,
}

impl Answer {
    pub fn word(self) -> &'static str {
        match self {
            Answer::Reached => "reached",
            Answer::NotReached => "not_reached",
            Answer::Cancelled => "cancelled",
            Answer::NoClient => "no_client",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        [Answer::Reached, Answer::NotReached, Answer::Cancelled]
            .into_iter()
            .find(|a| a.word() == word)
    }
}

/// The last check, as the state file has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Last {
    pub answer: Answer,
    /// #{client_termname} and #{client_termtype}.
    pub termname: String,
    pub termtype: String,
    /// Seconds since 1970.
    pub at: u64,
}

impl Last {
    /// `kitty 0.51.1` of `kitty(0.51.1)`; where the terminal did not say what it is, its TERM.
    pub fn terminal(&self) -> String {
        let t = if self.termtype.is_empty() {
            &self.termname
        } else {
            &self.termtype
        };
        match t.strip_suffix(')').and_then(|t| t.split_once('(')) {
            Some((name, version)) => format!("{name} {version}"),
            None => t.clone(),
        }
    }

    fn text(&self) -> String {
        format!(
            "result {}\ntermname {}\ntermtype {}\nat {}\n",
            self.answer.word(),
            self.termname,
            self.termtype,
            self.at
        )
    }

    fn parse(text: &str) -> Option<Self> {
        let field = |name: &str| {
            text.lines()
                .find_map(|l| l.strip_prefix(name)?.strip_prefix(' '))
        };
        Some(Last {
            answer: Answer::parse(field("result")?)?,
            termname: daneel_proto::clean(field("termname").unwrap_or("")),
            termtype: daneel_proto::clean(field("termtype").unwrap_or("")),
            at: field("at")?.parse().ok()?,
        })
    }
}

/// `$XDG_STATE_HOME/daneel/NAME` or `~/.local/state/daneel/NAME`; a relative one is ignored.
pub(crate) fn state_path(name: &str) -> Option<PathBuf> {
    let abs = |k| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    abs("XDG_STATE_HOME")
        .or_else(|| abs("HOME").map(|h| h.join(".local/state")))
        .map(|d| d.join("daneel").join(name))
}

fn state_file() -> Option<PathBuf> {
    state_path("terminal-check")
}

/// A plain file's first 4 KiB: a pipe in its place would hold the open until somebody wrote.
fn small(file: &Path) -> Option<String> {
    if !std::fs::metadata(file).ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    File::open(file)
        .ok()?
        .take(4096)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// Whole or not at all: written beside it and renamed over it.
fn write_whole(file: &Path, text: &str) -> std::io::Result<()> {
    let temp = file.with_extension(format!("{}", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .and_then(|()| std::fs::rename(&temp, file));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

pub fn last() -> Option<Last> {
    Last::parse(&small(&state_file()?)?)
}

fn keep(last: &Last) -> Result<(), Error> {
    let fail = |m: String| Error::new(Code::FileWrite, m);
    let file = state_file().ok_or_else(|| fail("neither XDG_STATE_HOME nor HOME is set".into()))?;
    let at = |e: std::io::Error| fail(format!("{}: {e}", file.display()));
    if let Some(dir) = file.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(at)?;
    }
    write_whole(&file, &last.text()).map_err(at)
}

/// `24 Dec`, of seconds since 1970 east of UTC by `offset` (days to a civil date: days_from_civil).
fn day(at: u64, offset: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let z = (at as i64).saturating_add(offset).div_euclid(86_400) + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{d} {}", MONTHS[(m - 1).clamp(0, 11) as usize])
}

/// The line of doctor and of the settings popup.
pub fn line(last: Option<&Last>, offset: i64) -> String {
    let Some(l) = last else {
        return "Shift+click: not checked: run daneel terminal check".to_owned();
    };
    let (what, on, run) = (l.terminal(), day(l.at, offset), "daneel terminal check");
    match l.answer {
        Answer::Reached => format!("Shift+click: reached in {what}, {on}"),
        Answer::NotReached => format!("Shift+click: not reached in {what}, {on}: run {run}"),
        Answer::Cancelled => format!("Shift+click: check cancelled in {what}, {on}"),
        // never kept: there is no terminal to name
        Answer::NoClient => format!("Shift+click: not checked: run {run}"),
    }
}

/// The private folder that the popup's program answers in; gone when dropped.
struct Answered(PathBuf);

impl Answered {
    fn new() -> std::io::Result<Self> {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|d| d.is_absolute())
            .unwrap_or_else(std::env::temp_dir)
            .join(format!(
                "daneel-check-{}-{}",
                std::process::id(),
                daneel_proto::nonce()
            ));
        DirBuilder::new().mode(0o700).create(&dir)?;
        Ok(Answered(dir))
    }

    fn file(&self) -> PathBuf {
        self.0.join("answer")
    }

    fn read(&self) -> Option<Answer> {
        Answer::parse(small(&self.file())?.trim())
    }
}

impl Drop for Answered {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Opens the popup on the client this runs for and waits for what its program answers, `timeout` seconds and 2 more. No binding is touched.
pub fn check(config: &Config, timeout: u64) -> Result<(Answer, Option<Last>), Error> {
    let Some((client, width, termname, termtype)) = crate::own::terminal_of(config) else {
        return Ok((Answer::NoClient, None));
    };
    let fail = |m: String| Error::new(Code::Unknown, m);
    let program = std::env::current_exe().map_err(|e| fail(e.to_string()))?;
    let answered = Answered::new().map_err(|e| fail(format!("no folder for the answer: {e}")))?;
    let file = answered.file();
    let popup = Popup {
        closes: true,
        wide: 60,
        height: 40,
        title: Some("Daneel".into()),
        named: false,
        line: ShellLine::new([
            &*program.to_string_lossy(),
            "terminal",
            "check",
            "--timeout",
            &timeout.to_string(),
            "--inner",
            &*file.to_string_lossy(),
        ]),
    };
    let wide = if width < 80 { 100 } else { popup.wide.into() };
    let argv = popup.argv(&client, None, wide);
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    let end = Instant::now() + Duration::from_secs(timeout + 2);
    // a check stopped by a signal still removes its folder (Drop); the popup's program ends at its own timeout
    let signals = daneel_sys::catch_unless_ignored(&[
        daneel_sys::SIGHUP,
        daneel_sys::SIGINT,
        daneel_sys::SIGTERM,
    ])
    .ok();
    // Measured on tmux 3.8a, stock and patched: a program in display-popup -E that turns on ?1000h ?1006h gets a Shift+press as ESC[<4;x;yM (button 4 = left with Shift), coordinates inside the popup.
    let mut child =
        daneel_transport::local_tmux_opened_child(config, &args, Duration::from_millis(100))
            .map_err(|e| fail(format!("tmux did not open the popup: {e}")))?;
    let answer = loop {
        if let Some(a) = answered.read() {
            break a;
        }
        let ended = match &mut child {
            Some(c) => !matches!(c.try_wait(), Ok(None)),
            None => true,
        };
        if ended {
            // written just before the popup closed
            if let Some(a) = answered.read() {
                break a;
            }
            // tmux does nothing, and says nothing, where the client has a popup or a menu already
            return Err(fail(
                "the popup closed without an answer: is another popup or menu open on this client?"
                    .to_owned(),
            ));
        }
        if Instant::now() >= end {
            return Err(fail("no answer from the popup".to_owned()));
        }
        let mut fds = [daneel_sys::PollFd::input(signals.as_ref().map(AsFd::as_fd))];
        if daneel_sys::poll_fds(&mut fds, 20).is_ok() && fds[0].ready() {
            return Err(fail("stopped by a signal".to_owned()));
        }
    };
    // the popup closes with its program, and the tmux command that opened it with the popup
    if let Some(mut c) = child {
        while matches!(c.try_wait(), Ok(None)) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let last = Last {
        answer,
        termname,
        termtype,
        at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    };
    keep(&last)?;
    Ok((answer, Some(last)))
}

/// The popup's program: one Shift+click, or Esc or q, or `timeout` seconds; the answer goes into `file`.
pub fn inner(file: &Path, timeout: u64) -> Result<(), Error> {
    let ours = file.file_name().is_some_and(|n| n == "answer")
        && file.parent().is_some_and(|d| {
            d.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("daneel-check-"))
                && std::fs::symlink_metadata(d).is_ok_and(|m| {
                    m.is_dir() && m.uid() == daneel_sys::uid() && m.mode() & 0o777 == 0o700
                })
        })
        && std::fs::symlink_metadata(file).is_err();
    if !ours {
        return Err(Error::new(
            Code::Usage,
            format!("--inner {}: not the answer file of a check", file.display()),
        ));
    }
    let io = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let mut terminal = Terminal::open().map_err(io)?;
    terminal.mouse().map_err(io)?;
    let end = Instant::now() + Duration::from_secs(timeout);
    let mut plain = false;
    let answer = 'read: loop {
        let (w, h) = terminal.size();
        let mut f = Frame::new(w, h);
        let room = w.saturating_sub(2);
        f.put(
            1,
            1,
            "Shift+click here (Esc: cancel)",
            Default::default(),
            room,
        );
        // whoever Shift+clicks in a terminal that keeps the click sees nothing happen: without this line they would press Esc, and be told "cancelled"
        f.put(1, 2, "Nothing happens? Press n", Default::default(), room);
        if plain {
            f.put(
                1,
                4,
                "that was a click without Shift",
                Default::default(),
                room,
            );
        }
        terminal.show(f).map_err(io)?;
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break Answer::NotReached;
        }
        for e in terminal.wait(None, left) {
            match e {
                // a press of the left button: no wheel (64), no move (32); 4 is Shift
                // the left button alone, with any of Shift (4), Meta (8), Ctrl (16): no move (32), wheel (64) or extra button (128)
                Event::Mouse(m) if m.press && m.button & !(4 | 8 | 16) == 0 => {
                    if m.button & 4 != 0 {
                        break 'read Answer::Reached;
                    }
                    plain = true;
                }
                Event::Key(Key::Char('n' | 'N')) => break 'read Answer::NotReached,
                Event::Key(Key::Esc | Key::Char('q') | Key::Ctrl('c')) | Event::Quit => {
                    break 'read Answer::Cancelled;
                }
                _ => {}
            }
        }
    };
    drop(terminal);
    write_whole(file, answer.word())
        .map_err(|e| Error::new(Code::FileWrite, format!("{}: {e}", file.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn last(answer: Answer, termtype: &str) -> Last {
        Last {
            answer,
            termname: "xterm-kitty".into(),
            termtype: termtype.into(),
            // 2026-12-24 23:30 UTC
            at: 1_798_155_000,
        }
    }

    #[test]
    fn the_line_of_each_answer_and_of_none() {
        let l = |a| line(Some(&last(a, "kitty(0.51.1)")), 0);
        assert_eq!(
            l(Answer::Reached),
            "Shift+click: reached in kitty 0.51.1, 24 Dec"
        );
        assert_eq!(
            l(Answer::NotReached),
            "Shift+click: not reached in kitty 0.51.1, 24 Dec: run daneel terminal check"
        );
        assert_eq!(
            l(Answer::Cancelled),
            "Shift+click: check cancelled in kitty 0.51.1, 24 Dec"
        );
        assert_eq!(
            line(None, 0),
            "Shift+click: not checked: run daneel terminal check"
        );
        // the date is local, and a terminal that says nothing of itself is named by TERM
        assert_eq!(
            line(Some(&last(Answer::Reached, "")), 3600),
            "Shift+click: reached in xterm-kitty, 25 Dec"
        );
    }

    #[test]
    fn what_is_kept_is_read_back() {
        for a in [Answer::Reached, Answer::NotReached, Answer::Cancelled] {
            let l = last(a, "tmux 3.8a");
            assert_eq!(Last::parse(&l.text()), Some(l));
        }
        assert_eq!(Last::parse("result no_client\nat 1\n"), None);
        assert_eq!(Last::parse(""), None);
    }
}
