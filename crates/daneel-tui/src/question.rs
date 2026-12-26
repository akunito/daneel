//! The question before a Close… or Restart… that is too long for tmux's menu (`bar_menu::close`): the same lines, every tab of it, in a popup
//! whose list scrolls by ↑↓, PgUp PgDn, Home End and the wheel. Its two answers stay at the bottom, the first marked: Enter keeps. `y` or a click
//! on the yes answers yes; `n`, `q`, Esc or a click on the first keep. tmux's menu neither scrolls nor draws one taller than its client (3.8a
//! menu.c: Up and Down move the marked line only; man display-menu: "If the menu is too large to fit on the terminal, it is not displayed").
//!
//! A question that a command asked for (`daneel group close|restart`, `Mode::Door`) opens on a client where somebody may be typing something
//! else: it takes no key and no click for its first `QUIET`, and its yes is the word `yes` typed and Enter, never one key. Enter on anything
//! else, Esc or C-c keep; the arrows and the wheel scroll as in the other form; no click answers it. A guard against a slip of a person's
//! fingers or an assistant's guess, not a boundary against a program of the same user, which can do what the yes does by itself.

use daneel_client::menu::{Entry, Menu};
use daneel_core::{Code, Error, theme};
use daneel_term::{BOLD, Event, Frame, Key, Mouse, Style, Terminal, rgb};
use std::time::{Duration, Instant};

/// tmux takes a second press within 300 ms for a double click (status-line and menu clicks alike): a press that soon after the popup opened is
/// the hand's second click on the item that asked, never an answer.
const SECOND_CLICK: Duration = Duration::from_millis(300);

/// How long a command's question takes nothing after it opens: what a person was typing when it came goes nowhere.
const QUIET: Duration = Duration::from_millis(1000);

/// The yes of a command's question.
const YES_WORD: &str = "yes";
/// The most a command's question's field keeps.
const TYPED_MAX: usize = 16;

/// Who opened the question, and so what answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A person's own Close… or Restart…; `clicks`: whether a click answers (not where the popup lies over the rows where the hand that asked
    /// may click again).
    Menu { clicks: bool },
    /// A command: see the module's doc.
    Door,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Keep,
    Yes,
}

/// A line of the list: a sign in its colour, the text in its ink (none: dim).
struct Line {
    mark: Option<(char, u32)>,
    text: String,
    ink: Option<u32>,
    rule: bool,
}

pub struct Question {
    lines: Vec<Line>,
    keep: String,
    yes: String,
    /// The first line in sight.
    top: usize,
    /// 0 keep, 1 yes.
    choice: usize,
    /// The answer row the button went down on.
    pressed: Option<usize>,
    opened: Instant,
    /// The list's rows at the last frame: what a page is.
    rows: usize,
    mode: Mode,
    /// What has been typed into a command's question.
    typed: String,
    /// The question's title: a command's question draws it on its first row (tmux gives its popup none).
    title: String,
}

fn style(fg: u32, bg: u32, attrs: u8) -> Style {
    Style {
        fg: rgb(fg),
        bg: rgb(bg),
        attrs,
    }
}

impl Question {
    /// The question's menu, as `bar_menu::close::question` made it: what it says, then its two answers, keep first.
    pub fn new(m: &Menu, mode: Mode) -> Option<Self> {
        let mut lines = Vec::with_capacity(m.entries.len());
        let mut answers = Vec::with_capacity(2);
        for e in &m.entries {
            match e {
                Entry::Said { mark, text, ink } => lines.push(Line {
                    mark: *mark,
                    text: text.clone(),
                    ink: *ink,
                    rule: false,
                }),
                Entry::Line => lines.push(Line {
                    mark: None,
                    text: String::new(),
                    ink: None,
                    rule: true,
                }),
                Entry::Item { label, .. } => answers.push(label.clone()),
            }
        }
        // the rule before the answers is the frame's own
        if lines.last().is_some_and(|l| l.rule) {
            lines.pop();
        }
        let [keep, yes] = <[String; 2]>::try_from(answers).ok()?;
        Some(Question {
            lines,
            keep,
            yes,
            top: 0,
            choice: 0,
            pressed: None,
            opened: Instant::now(),
            rows: 1,
            mode,
            typed: String::new(),
            title: m.title.clone(),
        })
    }

    fn bottom(&self) -> usize {
        self.lines.len().saturating_sub(self.rows)
    }

    fn scroll(&mut self, by: isize) {
        self.top = self.top.saturating_add_signed(by).min(self.bottom());
    }

    fn quiet(&self) -> bool {
        self.mode == Mode::Door && self.opened.elapsed() < QUIET
    }

    pub fn key(&mut self, k: Key) -> Option<Answer> {
        if self.quiet() {
            return None;
        }
        let page = self.rows.max(1) as isize;
        if self.mode == Mode::Door {
            match k {
                Key::Enter if self.typed == YES_WORD => return Some(Answer::Yes),
                Key::Enter | Key::Esc | Key::Ctrl('c' | 'g') => return Some(Answer::Keep),
                Key::Char(c) if self.typed.chars().count() < TYPED_MAX && !c.is_control() => {
                    self.typed.push(c);
                }
                k if crate::erase::erase(&mut self.typed, k) => {}
                Key::Up => self.scroll(-1),
                Key::Down => self.scroll(1),
                Key::PageUp => self.scroll(-page),
                Key::PageDown => self.scroll(page),
                Key::Home => self.top = 0,
                Key::End => self.top = self.bottom(),
                _ => {}
            }
            return None;
        }
        match k {
            Key::Up | Key::Char('k') => self.scroll(-1),
            Key::Down | Key::Char('j') => self.scroll(1),
            Key::PageUp | Key::Ctrl('b') => self.scroll(-page),
            Key::PageDown | Key::Ctrl('f') | Key::Char(' ') => self.scroll(page),
            Key::Home | Key::Char('g') => self.top = 0,
            Key::End | Key::Char('G') => self.top = self.bottom(),
            Key::Tab | Key::BackTab | Key::Left | Key::Right => self.choice ^= 1,
            Key::Enter if self.choice == 1 => return Some(Answer::Yes),
            Key::Char('y') => return Some(Answer::Yes),
            Key::Enter | Key::Esc | Key::Char('n' | 'q') | Key::Ctrl('c' | 'g') => {
                return Some(Answer::Keep);
            }
            _ => {}
        }
        None
    }

    /// `h`: the popup's rows inside its border, as drawn last. An answer is a press and a release on its row: a release alone is the end of
    /// the click that asked.
    pub fn mouse(&mut self, m: Mouse, h: usize) -> Option<Answer> {
        if self.quiet() {
            return None;
        }
        let clicks = self.mode == Mode::Menu { clicks: true };
        match m.button & !(4 | 8 | 16) {
            64 if m.press => self.scroll(-1),
            65 if m.press => self.scroll(1),
            0 if clicks => {
                let y = usize::from(m.y);
                let row = (y + 2 >= h && y < h).then(|| y + 2 - h);
                if m.press {
                    self.pressed = row.filter(|_| self.opened.elapsed() >= SECOND_CLICK);
                } else if let Some(r) = row.filter(|r| self.pressed.take() == Some(*r)) {
                    return Some(if r == 0 { Answer::Keep } else { Answer::Yes });
                }
            }
            _ => {}
        }
        None
    }

    /// The list on every row but the last three (a rule with where the list stands, then the two answers).
    pub fn render(&mut self, w: usize, h: usize) -> Frame {
        let mut f = Frame::new(w, h);
        let paper = style(theme::text(), theme::panel(), 0);
        f.paint_all(paper);
        let head = usize::from(self.mode == Mode::Door);
        self.rows = h.saturating_sub(3 + head);
        self.top = self.top.min(self.bottom());
        if head == 1 {
            let said = daneel_i18n::menus::ASKED_BY_COMMAND
                .fill(&[&self.title])
                .to_string();
            f.put(
                1,
                0,
                &said,
                style(theme::bright(), theme::panel(), BOLD),
                w.saturating_sub(2),
            );
        }
        for (y, l) in self.lines.iter().skip(self.top).take(self.rows).enumerate() {
            let y = y + head;
            if l.rule {
                f.put(
                    0,
                    y,
                    &"─".repeat(w),
                    style(theme::dim(), theme::panel(), 0),
                    w,
                );
                continue;
            }
            let mut x = 1;
            let ink = match l.ink {
                Some(ink) => style(ink, theme::panel(), 0),
                None => style(theme::dim(), theme::panel(), 0),
            };
            if let Some((sign, of)) = l.mark {
                x = f.put(x, y, &sign.to_string(), style(of, theme::panel(), 0), 2) + 1;
            }
            f.put(x, y, &l.text, ink, w.saturating_sub(x + 1));
        }
        if h >= 3 {
            let y = h - 3;
            let dim = style(theme::dim(), theme::panel(), 0);
            f.put(0, y, &"─".repeat(w), dim, w);
            if self.lines.len() > self.rows {
                let at = format!(
                    " ↑↓ {}-{} / {} ",
                    self.top + 1,
                    (self.top + self.rows).min(self.lines.len()),
                    self.lines.len()
                );
                let x = w.saturating_sub(daneel_term::columns(&at) + 1);
                f.put(x, y, &at, dim, w - x);
            }
        }
        if self.mode == Mode::Door {
            self.door_answers(&mut f, w, h, paper);
            return f;
        }
        for (n, (label, key)) in [(&self.keep, "n"), (&self.yes, "y")]
            .into_iter()
            .enumerate()
        {
            let Some(y) = (h + n).checked_sub(2) else {
                continue;
            };
            let st = if self.choice == n {
                style(theme::bright(), theme::selection(), BOLD)
            } else {
                paper
            };
            f.paint(y, st);
            let x = f.put(1, y, label, st, w.saturating_sub(6));
            f.put(x + 1, y, &format!("({key})"), st, w.saturating_sub(x + 1));
        }
        f
    }

    /// A command's answers: `⏎ or esc: Keep them`, then `type yes ⏎: Close 3 tabs` and the field.
    fn door_answers(&self, f: &mut Frame, w: usize, h: usize, paper: Style) {
        use daneel_i18n::menus as t;
        let keep = t::DOOR_KEEP.fill(&[&self.keep]).to_string();
        let yes = t::DOOR_YES.fill(&[&YES_WORD, &self.yes]).to_string();
        if let Some(y) = h.checked_sub(2) {
            let st = style(theme::bright(), theme::selection(), BOLD);
            f.paint(y, st);
            f.put(1, y, &keep, st, w.saturating_sub(2));
        }
        if let Some(y) = h.checked_sub(1) {
            let x = f.put(1, y, &yes, paper, w.saturating_sub(2));
            let field = format!(" {} ", self.typed);
            let at = x + 1;
            f.put(
                at,
                y,
                &field,
                style(theme::bright(), theme::status(), 0),
                w.saturating_sub(at + 1),
            );
        }
    }
}

/// The question in this terminal (a popup's) until it is answered; closed without an answer, it keeps.
pub fn ask(m: &Menu, mode: Mode) -> Result<Answer, Error> {
    let mut q = Question::new(m, mode).ok_or_else(|| Error::new(Code::Usage, "not a question"))?;
    let failed = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let mut terminal = Terminal::open().map_err(failed)?;
    terminal.mouse().map_err(failed)?;
    loop {
        let (w, h) = terminal.size();
        if terminal.show(q.render(w, h)).is_err() {
            return Ok(Answer::Keep);
        }
        for e in terminal.wait(None, Duration::from_secs(60)) {
            let done = match e {
                Event::Quit => Some(Answer::Keep),
                Event::Key(k) => q.key(k),
                Event::Mouse(m) => q.mouse(m, h),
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
    use daneel_client::TmuxLine;

    fn menu(names: usize) -> Menu {
        let mut entries: Vec<Entry> = (1..=names)
            .map(|i| Entry::Said {
                mark: None,
                text: format!("host-a t{i}"),
                ink: Some(1),
            })
            .collect();
        entries.push(Entry::Line);
        entries.push(Entry::Said {
            mark: None,
            text: "none working or asking".to_owned(),
            ink: Some(1),
        });
        entries.push(Entry::Line);
        for (label, key) in [("Keep them", "n"), ("Close 30 tabs", "y")] {
            entries.push(Entry::Item {
                label: label.to_owned(),
                key,
                run: TmuxLine::default(),
                grey: false,
                unbuilt: false,
            });
        }
        Menu {
            title: "close 30 tabs?".to_owned(),
            entries,
        }
    }

    fn text(f: &Frame) -> String {
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn every_line_is_reached_by_scrolling_and_the_answers_stay() {
        let mut q = Question::new(&menu(30), Mode::Menu { clicks: true }).expect("a question");
        let first = text(&q.render(40, 12));
        assert!(
            first.contains("host-a t1 ") && !first.contains("host-a t30"),
            "{first}"
        );
        assert!(
            first.contains("Keep them") && first.contains("Close 30 tabs"),
            "{first}"
        );
        assert!(first.contains("↑↓ 1-9 / 32"), "{first}");
        let mut seen = std::collections::HashSet::new();
        for _ in 0..40 {
            let shown = text(&q.render(40, 12));
            for i in 1..=30 {
                if shown.contains(&format!("host-a t{i} "))
                    || shown.contains(&format!("host-a t{i}\n"))
                {
                    seen.insert(i);
                }
            }
            assert!(shown.contains("Keep them") && shown.contains("Close 30 tabs"));
            assert_eq!(q.key(Key::Down), None);
        }
        assert_eq!(seen.len(), 30, "{seen:?}");
        assert!(text(&q.render(40, 12)).contains("none working or asking"));
        q.key(Key::Home);
        assert!(text(&q.render(40, 12)).contains("host-a t1 "));
        q.key(Key::End);
        assert!(text(&q.render(40, 12)).contains("24-32 / 32"));
        // the wheel, a line a notch
        let wheel = |up| Mouse {
            button: if up { 64 } else { 65 },
            x: 3,
            y: 3,
            press: true,
        };
        assert_eq!(q.mouse(wheel(true), 12), None);
        assert!(text(&q.render(40, 12)).contains("23-31 / 32"));
        q.key(Key::PageUp);
        assert!(text(&q.render(40, 12)).contains("14-22 / 32"));
    }

    #[test]
    fn enter_keeps_and_only_y_or_the_marked_yes_answers_yes() {
        let mut q = Question::new(&menu(30), Mode::Menu { clicks: true }).expect("a question");
        q.render(40, 12);
        for k in [Key::Down, Key::PageDown, Key::Char('x'), Key::End] {
            assert_eq!(q.key(k), None);
        }
        assert_eq!(q.key(Key::Enter), Some(Answer::Keep));
        for k in [Key::Esc, Key::Char('n'), Key::Char('q')] {
            assert_eq!(q.key(k), Some(Answer::Keep));
        }
        assert_eq!(q.key(Key::Char('y')), Some(Answer::Yes));
        q.key(Key::Tab);
        assert_eq!(q.key(Key::Enter), Some(Answer::Yes));
    }

    #[test]
    fn a_commands_question_takes_nothing_at_first_and_no_one_key_yes() {
        let mut q = Question::new(&menu(30), Mode::Door).expect("a question");
        q.render(40, 12);
        // its first second: nothing, Enter and Esc included
        for k in [Key::Char('y'), Key::Up, Key::Enter, Key::Tab, Key::Esc] {
            assert_eq!(q.key(k), None, "{k:?}");
        }
        let click = |y: u16, press: bool| Mouse {
            button: 0,
            x: 4,
            y,
            press,
        };
        assert_eq!(q.mouse(click(11, true), 12), None);
        assert_eq!(q.mouse(click(11, false), 12), None);
        q.opened = Instant::now() - QUIET;
        // no one key, no move to the yes, no click answers yes
        for keys in [
            &[Key::Char('y')][..],
            &[Key::Up],
            &[Key::Left],
            &[Key::Tab],
            &[Key::Right],
        ] {
            let mut q = Question::new(&menu(30), Mode::Door).expect("a question");
            q.opened = Instant::now() - QUIET;
            for k in keys {
                assert_eq!(q.key(*k), None);
            }
            assert_eq!(q.key(Key::Enter), Some(Answer::Keep), "{keys:?}");
        }
        assert_eq!(q.mouse(click(11, true), 12), None);
        assert_eq!(q.mouse(click(11, false), 12), None);
        // the word, then Enter
        for c in "yes".chars() {
            assert_eq!(q.key(Key::Char(c)), None);
        }
        let shown = text(&q.render(40, 12));
        assert!(
            shown.contains("type yes") && shown.contains(" yes "),
            "{shown}"
        );
        assert_eq!(q.key(Key::Enter), Some(Answer::Yes));
        // a word that is not it keeps
        let mut q = Question::new(&menu(30), Mode::Door).expect("a question");
        q.opened = Instant::now() - QUIET;
        for c in "yess".chars() {
            q.key(Key::Char(c));
        }
        assert_eq!(q.key(Key::Enter), Some(Answer::Keep));
    }

    #[test]
    fn a_click_answers_only_as_a_press_and_release_on_one_answer() {
        let mut q = Question::new(&menu(30), Mode::Menu { clicks: true }).expect("a question");
        q.render(40, 12);
        let click = |y: u16, press: bool| Mouse {
            button: 0,
            x: 4,
            y,
            press,
        };
        // the release of the click that asked, and a press too soon after it opened
        assert_eq!(q.mouse(click(11, false), 12), None);
        assert_eq!(q.mouse(click(11, true), 12), None);
        assert_eq!(q.mouse(click(11, false), 12), None);
        q.opened = Instant::now() - SECOND_CLICK;
        // a press on one answer and a release on the other
        assert_eq!(q.mouse(click(11, true), 12), None);
        assert_eq!(q.mouse(click(10, false), 12), None);
        // on the list: nothing
        assert_eq!(q.mouse(click(2, true), 12), None);
        assert_eq!(q.mouse(click(2, false), 12), None);
        assert_eq!(q.mouse(click(11, true), 12), None);
        assert_eq!(q.mouse(click(11, false), 12), Some(Answer::Yes));
        assert_eq!(q.mouse(click(10, true), 12), None);
        assert_eq!(q.mouse(click(10, false), 12), Some(Answer::Keep)); // over the pointer's rows: keys only
        let mut q = Question::new(&menu(30), Mode::Menu { clicks: false }).expect("a question");
        q.render(40, 12);
        q.opened = Instant::now() - SECOND_CLICK;
        assert_eq!(q.mouse(click(11, true), 12), None);
        assert_eq!(q.mouse(click(11, false), 12), None);
        assert_eq!(q.key(Key::Char('y')), Some(Answer::Yes));
    }
}
