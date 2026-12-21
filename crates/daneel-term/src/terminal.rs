use crate::frame::{Frame, draw};
use crate::input::{Got, Input, Key};
use daneel_sys::{PollFd, SIGCONT, SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGWINCH, Termios};
use std::io::{self, ErrorKind, IsTerminal, PipeReader, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Key(Key),
    Paste(String),
    Mouse(crate::input::Mouse),
    Resize,
    /// There is something to read on the descriptor that was also waited for.
    Ready,
    /// The terminal is gone, or this program is to go.
    Quit,
}

/// Another screen, no cursor, no new line at the edge, pastes marked as such.
const ENTER: &str = "\x1b[?1049h\x1b[?25l\x1b[?7l\x1b[?2004h";
const LEAVE: &str =
    "\x1b[?1006l\x1b[?1000l\x1b[?2026l\x1b[0m\x1b[?2004l\x1b[?7h\x1b[?25h\x1b[?1049l";
/// Presses and releases, as SGR: a tmux popup passes them to its program only after it asks (measured on 3.7b: a right click in a popup
/// came as `ESC[<2;20;5M`, the popup's own cells from 1; without asking, nothing).
const MOUSE: &str = "\x1b[?1000h\x1b[?1006h";

/// What the terminal was like, until it is so again.
static BEFORE: Mutex<Option<Termios>> = Mutex::new(None);

fn leave() {
    let before = BEFORE.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(t) = before {
        let mut out = io::stdout().lock();
        let _ = out.write_all(LEAVE.as_bytes()).and_then(|()| out.flush());
        let _ = daneel_sys::set_terminal(io::stdin().as_fd(), &t);
    }
}

/// The terminal on standard input and output, for as long as this lives.
pub struct Terminal {
    signals: PipeReader,
    input: Input,
    /// When something last came in.
    last: Instant,
    shown: Option<Frame>,
    out: String,
    /// Asked for the mouse (`mouse`): asked again after the terminal was somebody else's.
    mouse: bool,
    /// Why `wait` last said Quit (`quit_why`).
    why: &'static str,
}

impl Terminal {
    /// An error where there is no terminal. Once in the life of a program.
    pub fn open() -> io::Result<Self> {
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Err(io::Error::new(ErrorKind::Unsupported, "not in a terminal"));
        }
        let signals =
            daneel_sys::catch_signals(&[SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGCONT, SIGWINCH])?;
        let before = daneel_sys::raw_mode(io::stdin().as_fd())?;
        *BEFORE.lock().unwrap_or_else(PoisonError::into_inner) = Some(before);
        // It runs before the program is aborted, whichever thread it was.
        let then = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |p| {
            leave();
            then(p);
        }));
        let t = Terminal {
            signals,
            input: Input::default(),
            last: Instant::now(),
            shown: None,
            out: String::new(),
            mouse: false,
            why: "",
        };
        let mut out = io::stdout().lock();
        out.write_all(ENTER.as_bytes())?;
        out.flush()?;
        Ok(t)
    }

    /// Mouse buttons come as `Event::Mouse` (and no longer select text: tmux leaves them to the program).
    pub fn mouse(&mut self) -> io::Result<()> {
        self.mouse = true;
        let mut out = io::stdout().lock();
        out.write_all(MOUSE.as_bytes())?;
        out.flush()
    }

    /// Columns and rows, both 0 where that is not known yet.
    pub fn size(&self) -> (usize, usize) {
        daneel_sys::window_size(io::stdout().as_fd()).map_or((0, 0), |(w, h)| (w.into(), h.into()))
    }

    /// The next `show` draws everything: what the terminal has is not what was shown (a switch that changes the codes, not the cells).
    pub fn redraw(&mut self) {
        self.shown = None;
    }

    pub fn show(&mut self, frame: Frame) -> io::Result<()> {
        self.out.clear();
        draw(self.shown.as_ref(), &frame, &mut self.out);
        self.shown = Some(frame);
        let mut out = io::stdout().lock();
        out.write_all(self.out.as_bytes())?;
        out.flush()
    }

    /// Why the last Quit of `wait` came: a hangup, another signal, end of input, a failed read or poll; empty before one.
    pub fn quit_why(&self) -> &'static str {
        self.why
    }

    /// Waits for something to happen, for `limit` at most.
    pub fn wait(&mut self, also: Option<BorrowedFd<'_>>, limit: Duration) -> Vec<Event> {
        let mut events = Vec::new();
        let end = Instant::now() + limit;
        loop {
            let now = Instant::now();
            let mut left = end.saturating_duration_since(now);
            // From the last byte on, whatever else happens meanwhile.
            let due = self.input.waits().map(|w| self.last + w);
            if let Some(d) = due {
                left = left.min(d.saturating_duration_since(now));
            }
            let stdin = io::stdin();
            let mut fds = [
                PollFd::input(Some(stdin.as_fd())),
                PollFd::input(Some(self.signals.as_fd())),
                PollFd::input(also),
            ];
            let ms = left.as_micros().div_ceil(1000).min(60_000) as i32;
            if daneel_sys::poll_fds(&mut fds, ms).is_err() {
                self.why = "poll failed";
                return vec![Event::Quit];
            }
            let [keys, signals, ready] = fds.map(|f| f.ready());
            let mut got = Vec::new();
            if signals {
                let mut b = [0; 64];
                match self.signals.read(&mut b) {
                    Ok(n) if n > 0 && b[..n].iter().all(|s| matches!(*s, SIGWINCH | SIGCONT)) => {
                        if b[..n].contains(&SIGCONT) {
                            // Whoever had the terminal in between has left it another way.
                            let _ = daneel_sys::raw_mode(io::stdin().as_fd());
                            let _ = io::stdout().lock().write_all(ENTER.as_bytes());
                            if self.mouse {
                                let _ = io::stdout().lock().write_all(MOUSE.as_bytes());
                            }
                        }
                        events.push(Event::Resize);
                        self.shown = None;
                    }
                    Ok(n) => {
                        let s = b[..n].iter().find(|s| !matches!(**s, SIGWINCH | SIGCONT));
                        self.why = match s.copied() {
                            Some(SIGHUP) => "hangup (SIGHUP)",
                            Some(SIGTERM) => "SIGTERM",
                            Some(SIGINT) => "SIGINT",
                            Some(SIGQUIT) => "SIGQUIT",
                            _ => "the signal pipe ended",
                        };
                        return vec![Event::Quit];
                    }
                    Err(_) => {
                        self.why = "the signal pipe failed";
                        return vec![Event::Quit];
                    }
                }
            }
            if keys {
                let mut b = [0; 4096];
                match read(&mut b) {
                    Ok(n) if n > 0 => {
                        self.last = Instant::now();
                        self.input.feed(&b[..n], &mut got);
                    }
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    // The popup is closed, or the window.
                    Ok(_) => {
                        self.why = "end of input (EOF)";
                        return vec![Event::Quit];
                    }
                    Err(_) => {
                        self.why = "a read of the terminal failed";
                        return vec![Event::Quit];
                    }
                }
            } else if due.is_some_and(|d| d <= Instant::now()) {
                self.input.flush(&mut got);
            }
            events.extend(got.into_iter().map(|g| match g {
                Got::Key(k) => Event::Key(k),
                Got::Paste(p) => Event::Paste(p),
                Got::Mouse(m) => Event::Mouse(m),
            }));
            if ready {
                events.push(Event::Ready);
            }
            if !events.is_empty() || Instant::now() >= end {
                return events;
            }
        }
    }
}

/// Past the buffer of `Stdin`, which `poll` would not see into.
fn read(b: &mut [u8]) -> io::Result<usize> {
    std::fs::File::from(io::stdin().as_fd().try_clone_to_owned()?).read(b)
}

impl Drop for Terminal {
    fn drop(&mut self) {
        leave();
    }
}
