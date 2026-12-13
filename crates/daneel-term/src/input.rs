//! What tmux sends for keys. It is the only sender, so this is all there is: no other terminal's ways of saying things.

use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    /// With a lower-case letter.
    Ctrl(char),
    Enter,
    Tab,
    BackTab,
    Backspace,
    Esc,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Got {
    Key(Key),
    /// Pasted, not typed: a letter in it is no command.
    Paste(String),
    Mouse(Mouse),
}

/// A mouse button pressed or let go, where the program asked for them (`Terminal::mouse`): SGR, `ESC [ < b ; x ; y M` (m: let go). `button` as
/// the terminal says it: 0 left, 1 middle, 2 right, 64 and 65 the wheel up and down, plus 4 shift, 8 alt, 16 ctrl, 32 a move. From 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mouse {
    pub button: u16,
    pub x: u16,
    pub y: u16,
    pub press: bool,
}

/// How long an Escape waits for what would make it another key. tmux sends those in one piece.
const ESCAPE: Duration = Duration::from_millis(20);

/// How long a paste waits for its end, which never comes where the terminal goes away in the middle: without it every key would be part of it.
const PASTE: Duration = Duration::from_secs(1);

/// What a paste keeps.
const MAX_PASTE: usize = 4096;

/// Longer than any sequence that means something.
const MAX_SEQUENCE: usize = 32;

const PASTE_END: &[u8] = b"\x1b[201~";

/// Bytes into keys, however they are split.
#[derive(Default)]
pub struct Input {
    buf: Vec<u8>,
    pasting: bool,
}

enum Step {
    Took(usize, Option<Key>),
    Mouse(usize, Mouse),
    Paste,
    /// Not complete.
    More,
}

impl Input {
    /// How long to wait for more to come: what there is so far is not complete. Then `flush`.
    pub fn waits(&self) -> Option<Duration> {
        if self.pasting {
            Some(PASTE)
        } else {
            (!self.buf.is_empty()).then_some(ESCAPE)
        }
    }

    pub fn feed(&mut self, bytes: &[u8], out: &mut Vec<Got>) {
        self.buf.extend_from_slice(bytes);
        let mut at = 0;
        loop {
            let rest = &self.buf[at..];
            if self.pasting {
                let Some(end) = find(rest, PASTE_END) else {
                    // What can be no part of the end mark and more than a paste keeps is not kept.
                    let spare = rest.len().saturating_sub(MAX_PASTE + PASTE_END.len());
                    self.buf.drain(
                        at + MAX_PASTE.min(rest.len())..at + MAX_PASTE.min(rest.len()) + spare,
                    );
                    break;
                };
                let text = &rest[..end.min(MAX_PASTE)];
                out.push(Got::Paste(String::from_utf8_lossy(text).into_owned()));
                at += end + PASTE_END.len();
                self.pasting = false;
                continue;
            }
            match step(rest) {
                Step::Took(n, key) => {
                    at += n;
                    out.extend(key.map(Got::Key));
                }
                Step::Mouse(n, m) => {
                    at += n;
                    out.push(Got::Mouse(m));
                }
                Step::Paste => {
                    at += PASTE_END.len();
                    self.pasting = true;
                }
                Step::More => break,
            }
        }
        self.buf.drain(..at);
    }

    /// Nothing more has come: what there is was typed.
    pub fn flush(&mut self, out: &mut Vec<Got>) {
        let rest = std::mem::take(&mut self.buf);
        if std::mem::take(&mut self.pasting) {
            let text = String::from_utf8_lossy(&rest[..rest.len().min(MAX_PASTE)]);
            out.push(Got::Paste(text.into_owned()));
            return;
        }
        if rest.is_empty() {
            return;
        }
        if rest[0] == 0x1b {
            out.push(Got::Key(Key::Esc));
            self.feed(&rest[1..], out);
        }
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn step(b: &[u8]) -> Step {
    use Key::*;
    let Some(&first) = b.first() else {
        return Step::More;
    };
    match first {
        0x1b => match b.get(1) {
            None => Step::More,
            Some(b'[') => sequence(b),
            Some(b'O') => match b.get(2) {
                None => Step::More,
                Some(&c) => Step::Took(3, arrow(c)),
            },
            // tmux sends Escape and a key pressed right after it as it sends Alt with that key: there is no Alt here.
            Some(_) => Step::Took(1, Some(Esc)),
        },
        b'\r' => Step::Took(1, Some(Enter)),
        b'\t' => Step::Took(1, Some(Tab)),
        0x7f | 0x08 => Step::Took(1, Some(Backspace)),
        1..=0x1a => Step::Took(1, Some(Ctrl(char::from(first + b'a' - 1)))),
        0..=0x1f => Step::Took(1, None),
        0x20..=0x7e => Step::Took(1, Some(Char(first.into()))),
        _ => {
            let n = match first {
                0xc2..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf4 => 4,
                _ => return Step::Took(1, None),
            };
            match std::str::from_utf8(&b[..n.min(b.len())]) {
                Ok(s) => Step::Took(n, s.chars().next().map(Char)),
                Err(e) if e.error_len().is_none() => Step::More,
                Err(_) => Step::Took(1, None),
            }
        }
    }
}

fn arrow(c: u8) -> Option<Key> {
    Some(match c {
        b'A' => Key::Up,
        b'B' => Key::Down,
        b'C' => Key::Right,
        b'D' => Key::Left,
        b'H' => Key::Home,
        b'F' => Key::End,
        _ => return None,
    })
}

/// `ESC [`, parameters, and one character that ends it.
fn sequence(b: &[u8]) -> Step {
    let Some(n) = b[2..].iter().position(|c| !(0x20..=0x3f).contains(c)) else {
        return if b.len() > MAX_SEQUENCE {
            Step::Took(b.len(), None)
        } else {
            Step::More
        };
    };
    let (args, end) = (&b[2..2 + n], b[2 + n]);
    if end < 0x40 {
        // Cut short by something else.
        return Step::Took(2 + n, None);
    }
    if let (Some((b'<', rest)), b'M' | b'm') = (args.split_first(), end) {
        let mut v = rest
            .split(|c| *c == b';')
            .map(|d| std::str::from_utf8(d).ok()?.parse::<u16>().ok());
        return match (v.next(), v.next(), v.next(), v.next()) {
            (Some(Some(button)), Some(Some(x @ 1..)), Some(Some(y @ 1..)), None) => Step::Mouse(
                3 + n,
                Mouse {
                    button,
                    x: x - 1,
                    y: y - 1,
                    press: end == b'M',
                },
            ),
            _ => Step::Took(3 + n, None),
        };
    }
    let key = match (args, end) {
        (b"200", b'~') => return Step::Paste,
        (b"", b'Z') => Some(Key::BackTab),
        (b"", c) => arrow(c),
        (b"1" | b"7", b'~') => Some(Key::Home),
        (b"4" | b"8", b'~') => Some(Key::End),
        (b"5", b'~') => Some(Key::PageUp),
        (b"6", b'~') => Some(Key::PageDown),
        _ => None,
    };
    Step::Took(3 + n, key)
}
