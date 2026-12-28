//! Move here's one question, in the panel's popup once the panel's list has gone (daneel-client move_here.rs asked what only the hub can say
//! first). Its lines, then its answers: Keep it there, Move, and Wait until it is done where the row works or asks. Nothing is marked and
//! Enter keeps, as the tab menu's questions: only `m` moves and only `w` waits. For its first QUIET it takes no key, so that a key typed
//! while the lease was asked (a second `m`) answers nothing. No click answers it.

use daneel_core::{Code, Error, theme};
use daneel_term::{BOLD, Event, Frame, Key, Style, Terminal, rgb};
use std::time::{Duration, Instant};

/// How long the question takes no key after it opens.
const QUIET: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Keep,
    Move,
    Wait,
}

pub struct Ask {
    lines: Vec<String>,
    waits: bool,
    opened: Instant,
}

fn style(fg: u32, bg: u32, attrs: u8) -> Style {
    Style {
        fg: rgb(fg),
        bg: rgb(bg),
        attrs,
    }
}

/// `text` in lines of at most `w` columns, at blanks where there are some.
pub(crate) fn wrapped(text: &str, w: usize) -> Vec<String> {
    let w = w.max(8);
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let fits = daneel_term::columns(&line) + 1 + daneel_term::columns(word) <= w;
        if !line.is_empty() && !fits {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    out.push(line);
    out
}

impl Ask {
    pub fn new(lines: Vec<String>, waits: bool) -> Self {
        Ask {
            lines,
            waits,
            opened: Instant::now(),
        }
    }

    /// The answers' lines: key, then label.
    fn answers(&self) -> Vec<(&'static str, &'static str)> {
        let mut a = vec![("⏎ n", "Keep it there"), ("m", "Move")];
        if self.waits {
            a.push(("w", "Wait until it is done"));
        }
        a
    }

    pub fn key(&mut self, k: Key) -> Option<Answer> {
        if self.opened.elapsed() < QUIET {
            return None;
        }
        match k {
            Key::Char('m') => Some(Answer::Move),
            Key::Char('w') if self.waits => Some(Answer::Wait),
            Key::Enter | Key::Esc | Key::Char('n' | 'q') | Key::Ctrl('c' | 'g') => {
                Some(Answer::Keep)
            }
            _ => None,
        }
    }

    pub fn render(&self, w: usize, h: usize) -> Frame {
        let mut f = Frame::new(w, h);
        let paper = style(theme::text(), theme::panel(), 0);
        f.paint_all(paper);
        let answers = self.answers();
        let room = h.saturating_sub(answers.len() + 1);
        let mut y = 0;
        for (i, l) in self.lines.iter().enumerate() {
            let ink = if i == 0 {
                style(theme::bright(), theme::panel(), BOLD)
            } else {
                paper
            };
            for part in wrapped(l, w.saturating_sub(2)) {
                if y >= room {
                    break;
                }
                f.put(1, y, &part, ink, w.saturating_sub(2));
                y += 1;
            }
        }
        if let Some(rule) = h.checked_sub(answers.len() + 1) {
            f.put(
                0,
                rule,
                &"─".repeat(w),
                style(theme::dim(), theme::panel(), 0),
                w,
            );
        }
        // the answers come once a key answers: what is on the screen is what a key does
        let quiet = self.opened.elapsed() < QUIET;
        for (n, (key, label)) in answers.iter().enumerate() {
            if quiet {
                break;
            }
            let Some(y) = (h + n).checked_sub(answers.len()) else {
                continue;
            };
            let x = f.put(1, y, key, style(theme::bright(), theme::panel(), BOLD), 6);
            f.put(x.max(6) + 1, y, label, paper, w.saturating_sub(8));
        }
        f
    }
}

/// The question in this terminal (the panel's popup) until it is answered; closed without an answer, it keeps.
pub fn ask(lines: Vec<String>, waits: bool) -> Result<Answer, Error> {
    let mut q = Ask::new(lines, waits);
    let failed = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let mut terminal = Terminal::open().map_err(failed)?;
    loop {
        let (w, h) = terminal.size();
        if terminal.show(q.render(w, h)).is_err() {
            return Ok(Answer::Keep);
        }
        // drawn again when the quiet time ends, with the answers
        let left = QUIET.saturating_sub(q.opened.elapsed());
        let tick = if left.is_zero() {
            Duration::from_secs(60)
        } else {
            left + Duration::from_millis(20)
        };
        for e in terminal.wait(None, tick) {
            let done = match e {
                Event::Quit => Some(Answer::Keep),
                Event::Key(k) => q.key(k),
                _ => None,
            };
            if let Some(a) = done {
                return Ok(a);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(f: &Frame) -> String {
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn opened(waits: bool) -> Ask {
        let mut a = Ask::new(
            vec![
                "Move host-b · main:1 dbx (in proj) here?".to_owned(),
                "Claude ends on host-b: it gets its own signal to end".to_owned(),
            ],
            waits,
        );
        a.opened = Instant::now().checked_sub(QUIET).expect("a past");
        a
    }

    /// Enter keeps, nothing is marked: only `m` moves, only `w` waits (and only where it is offered). Negative: a key in the first moments
    /// answers nothing.
    #[test]
    fn enter_keeps_and_only_m_moves() {
        let mut a = opened(false);
        assert_eq!(a.key(Key::Enter), Some(Answer::Keep));
        assert_eq!(a.key(Key::Esc), Some(Answer::Keep));
        assert_eq!(a.key(Key::Char('y')), None);
        assert_eq!(a.key(Key::Char('w')), None, "no wait offered");
        assert_eq!(a.key(Key::Char('m')), Some(Answer::Move));
        assert_eq!(opened(true).key(Key::Char('w')), Some(Answer::Wait));
        // opened "now" whatever the machine's load: a question that opens in the future is in its quiet time
        let mut early = Ask::new(vec!["q".to_owned()], true);
        early.opened = Instant::now() + Duration::from_secs(3600);
        assert_eq!(early.key(Key::Char('m')), None);
        assert_eq!(early.key(Key::Enter), None);
    }

    /// The question's lines, then its answers, at the bottom; the wait only where offered.
    #[test]
    fn the_question_shows_its_lines_and_answers() {
        let t = text(&opened(true).render(60, 12));
        assert!(
            t.contains("Move host-b · main:1 dbx (in proj) here?"),
            "{t}"
        );
        assert!(t.contains("Claude ends on host-b"), "{t}");
        for a in ["Keep it there", "Move", "Wait until it is done"] {
            assert!(t.contains(a), "{a}: {t}");
        }
        assert!(!text(&opened(false).render(60, 12)).contains("Wait until"));
        // in its quiet time no answer is drawn: no key does anything yet
        let mut early = opened(true);
        early.opened = Instant::now() + Duration::from_secs(3600);
        let t = text(&early.render(60, 12));
        assert!(
            !t.contains("Keep it there") && t.contains("Claude ends on host-b"),
            "{t}"
        );
    }

    #[test]
    fn a_long_line_is_wrapped_at_blanks() {
        assert_eq!(wrapped("aaaa bbb cc", 8), ["aaaa bbb", "cc"]);
        assert_eq!(wrapped("abcdefghij", 8), ["abcdefghij"]);
    }
}
