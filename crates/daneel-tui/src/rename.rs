//! Renaming a tab of the bar or a group (board Rename of the mockups): one line over the hosts line, the old name selected, so that typing
//! replaces it.

use daneel_core::config::Config;
use daneel_core::{Code, Error, theme};
use daneel_term::{BOLD, Event, Frame, Key, Style, Terminal, columns, rgb};
use daneel_transport::local_tmux;
use std::time::Duration;

const DEADLINE: Duration = Duration::from_secs(1);
/// tmux takes any length; a tab shows 15.
const LONGEST: usize = 64;
/// The field, at most: the board's.
const FIELD: usize = 40;

const fn style(fg: u32, bg: u32, attrs: u8) -> Style {
    Style {
        fg: rgb(fg),
        bg: rgb(bg),
        attrs,
    }
}

fn paper_style() -> Style {
    style(theme::text(), theme::panel(), 0)
}
fn label_style() -> Style {
    style(theme::ui(), theme::panel(), BOLD)
}
fn what_style() -> Style {
    style(theme::dim(), theme::panel(), 0)
}
fn text_style() -> Style {
    style(theme::bright(), theme::status(), 0)
}
fn selected_style() -> Style {
    style(theme::bright(), theme::selection(), 0)
}
fn cursor_style() -> Style {
    style(theme::ground(), theme::ui(), 0)
}
fn key_style() -> Style {
    style(theme::ui(), theme::status(), BOLD)
}
fn button_style() -> Style {
    style(theme::bright(), theme::status(), 0)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Done {
    Save(String),
    Cancel,
}

/// The name being typed.
pub struct Rename {
    /// What is renamed: its number and old name.
    label: String,
    /// As it was: saving it unchanged is no rename, which would also stop tmux from naming the tab after its program.
    was: String,
    text: Vec<char>,
    at: usize,
    /// All of it is selected: what is typed replaces it.
    all: bool,
}

impl Rename {
    pub fn new(label: &str, name: &str) -> Self {
        let text: Vec<char> = clean(name).take(LONGEST).collect();
        Rename {
            label: label.to_owned(),
            was: text.iter().collect(),
            at: text.len(),
            all: !text.is_empty(),
            text,
        }
    }

    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    fn put(&mut self, s: impl Iterator<Item = char>) {
        if std::mem::take(&mut self.all) {
            self.text.clear();
            self.at = 0;
        }
        for c in s {
            if self.text.len() >= LONGEST {
                break;
            }
            self.text.insert(self.at, c);
            self.at += 1;
        }
    }

    /// What was pasted, on one line and without what a terminal would take for a command.
    pub fn paste(&mut self, s: &str) {
        self.put(clean(s));
    }

    pub fn key(&mut self, k: Key) -> Option<Done> {
        match k {
            Key::Enter => {
                let name = self.text();
                return Some(if name.trim().is_empty() || name == self.was {
                    Done::Cancel
                } else {
                    Done::Save(name)
                });
            }
            Key::Esc | Key::Ctrl('c' | 'g') => return Some(Done::Cancel),
            Key::Char(c) => self.put(clean(&c.to_string())),
            Key::Backspace | Key::Ctrl('h') => {
                if std::mem::take(&mut self.all) {
                    self.text.clear();
                    self.at = 0;
                } else if self.at > 0 {
                    self.at -= 1;
                    self.text.remove(self.at);
                }
            }
            Key::Ctrl('u') => {
                self.all = false;
                self.text.drain(..self.at);
                self.at = 0;
            }
            Key::Ctrl('w') => {
                self.all = false;
                let before: String = self.text[..self.at].iter().collect();
                let from = before[..crate::erase::last_word(&before)].chars().count();
                self.text.drain(from..self.at);
                self.at = from;
            }
            Key::Left => {
                self.at = if std::mem::take(&mut self.all) {
                    0
                } else {
                    self.at.saturating_sub(1)
                };
            }
            Key::Right => {
                self.at = if std::mem::take(&mut self.all) {
                    self.text.len()
                } else {
                    (self.at + 1).min(self.text.len())
                };
            }
            Key::Home | Key::Ctrl('a') => {
                self.all = false;
                self.at = 0;
            }
            Key::End | Key::Ctrl('e') => {
                self.all = false;
                self.at = self.text.len();
            }
            _ => {}
        }
        None
    }

    /// One line: `rename  2 web ›  [name]   ↵ save  esc cancel`. What does not fit goes first from the right: the buttons, then the label.
    pub fn render(&self, w: usize) -> Frame {
        let mut f = Frame::new(w, 1);
        if w == 0 {
            return f;
        }
        f.paint(0, paper_style());
        let mut x = 1;
        x = f.put(x, 0, "rename", label_style(), w.saturating_sub(x)) + 1;
        let label = format!("{} ›", self.label);
        let buttons = [("↵", "save"), ("esc", "cancel")];
        let right: usize = buttons
            .iter()
            .map(|(k, s)| columns(k) + columns(s) + 5)
            .sum();
        let room = |x: usize, more: usize| w.saturating_sub(x + more);
        // The field gets what is left, at most FIELD; a field under 8 columns is no field: the label goes first.
        let show_label =
            room(x, columns(&label) + 1 + right) >= 8 || room(x, columns(&label) + 1) >= 16;
        if show_label {
            x = f.put(x, 0, &label, what_style(), room(x, 0)) + 1;
        }
        let show_buttons = room(x, right) >= 8;
        let field = room(x, if show_buttons { right + 1 } else { 1 }).min(FIELD);
        self.field(&mut f, x, field);
        if show_buttons {
            let mut bx = w.saturating_sub(right);
            for (k, s) in buttons {
                bx += 1;
                bx = f.put(bx, 0, &format!(" {k}"), key_style(), w.saturating_sub(bx));
                bx = f.put(
                    bx,
                    0,
                    &format!(" {s} "),
                    button_style(),
                    w.saturating_sub(bx),
                );
                bx += 1;
            }
        }
        f
    }

    /// The text, scrolled so that the cursor is in it; the cursor a purple cell.
    fn field(&self, f: &mut Frame, x: usize, w: usize) {
        if w == 0 {
            return;
        }
        f.put(x, 0, &" ".repeat(w), text_style(), w);
        // Columns from the start of the text to each character, and to its end.
        let mut at = Vec::with_capacity(self.text.len() + 1);
        let mut c = 0;
        for ch in &self.text {
            at.push(c);
            c += columns(ch.encode_utf8(&mut [0; 4]));
        }
        at.push(c);
        let cursor = at[self.at];
        let from = (cursor + 1).saturating_sub(w);
        for (i, ch) in self.text.iter().enumerate() {
            if at[i] < from {
                continue;
            }
            let s = ch.encode_utf8(&mut [0; 4]).to_owned();
            if at[i + 1] - from > w {
                break;
            }
            let st = if self.all {
                selected_style()
            } else if i == self.at {
                cursor_style()
            } else {
                text_style()
            };
            let col = at[i] - from;
            f.put(x + col, 0, &s, st, w - col);
        }
        if self.at == self.text.len() && cursor - from < w {
            f.put(x + cursor - from, 0, " ", cursor_style(), 1);
        }
    }
}

/// No control characters and no line ends: a name is one line of text.
fn clean(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().filter(|c| !c.is_control())
}

/// Renames a window of this machine's tmux (`@` and its number), in the terminal of a popup.
pub fn rename(config: &Config, window: &str) -> Result<(), Error> {
    let digits = window.strip_prefix('@').unwrap_or("");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::new(Code::Usage, "WINDOW is @ and a number"));
    }
    let shown = local_tmux(
        config,
        &[
            "display-message",
            "-p",
            "-t",
            window,
            "#{window_index}\t#{window_name}",
        ],
        DEADLINE,
    )
    .ok_or_else(|| Error::new(Code::Unknown, "that window is gone"))?;
    let shown = shown.trim_end_matches('\n');
    let (index, name) = shown.split_once('\t').unwrap_or(("", shown));
    let Some(name) = edit(&format!("{index} {name}"), name)? else {
        return Ok(());
    };
    // `--`: a name may begin with a minus; literal: rename-window expands formats.
    let done = local_tmux(
        config,
        &[
            "rename-window",
            "-t",
            window,
            "--",
            &daneel_transport::literal(&name),
        ],
        DEADLINE,
    );
    done.map(drop)
        .ok_or_else(|| Error::new(Code::Unknown, "that window is gone"))
}

/// Renames the group that the window `member` (`@` and its number) is in, in the terminal of a popup: the same line as a tab's. On every
/// machine that has the group (bar_menu `rename_everywhere`).
pub fn rename_group(
    config: &Config,
    client: &str,
    runtime: Option<&std::path::Path>,
    member: &str,
) -> Result<(), Error> {
    let old = daneel_client::group::name_of(config, member)?;
    let what = daneel_i18n::menus::RENAME_GROUP_WHAT
        .fill(&[&old])
        .to_string();
    match edit(&what, &old)? {
        Some(new) => {
            daneel_client::bar_menu::rename_everywhere(config, client, runtime, &old, &new)
        }
        None => Ok(()),
    }
}

/// The line in this terminal until it is saved (the new name) or cancelled (none).
fn edit(label: &str, name: &str) -> Result<Option<String>, Error> {
    let mut edit = Rename::new(label, name);
    let failed = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let mut terminal = Terminal::open().map_err(failed)?;
    loop {
        let (w, _) = terminal.size();
        if terminal.show(edit.render(w)).is_err() {
            return Ok(None);
        }
        for e in terminal.wait(None, Duration::from_secs(60)) {
            let done = match e {
                Event::Quit => Some(Done::Cancel),
                Event::Key(k) => edit.key(k),
                Event::Paste(p) => {
                    edit.paste(&p);
                    None
                }
                _ => None,
            };
            match done {
                None => {}
                Some(Done::Cancel) => return Ok(None),
                Some(Done::Save(name)) => return Ok(Some(name)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(e: &mut Rename, s: &str) {
        for c in s.chars() {
            assert_eq!(e.key(Key::Char(c)), None);
        }
    }

    #[test]
    fn typing_replaces_the_old_name() {
        let mut e = Rename::new("2 web", "web");
        typed(&mut e, "api");
        assert_eq!(e.key(Key::Enter), Some(Done::Save("api".into())));
    }

    #[test]
    fn the_last_word_before_the_cursor() {
        let mut e = Rename::new("2 web", "one été three");
        for _ in 0..6 {
            e.key(Key::Left);
        }
        // the first arrow keeps the name and goes to its start
        assert_eq!(e.at, 0);
        e.key(Key::Ctrl('w'));
        assert_eq!(e.text(), "one été three");
        e.key(Key::End);
        for _ in 0..6 {
            e.key(Key::Left);
        }
        e.key(Key::Ctrl('w'));
        assert_eq!((e.text().as_str(), e.at), ("one  three", 4));
        // all of it is chosen when it opens: the last word goes all the same
        let mut e = Rename::new("2 web", "one two");
        e.key(Key::Ctrl('w'));
        typed(&mut e, "x");
        assert_eq!(e.text(), "one x");
    }

    #[test]
    fn an_arrow_keeps_it_and_moves() {
        let mut e = Rename::new("2 web", "web");
        e.key(Key::Left);
        typed(&mut e, "x");
        assert_eq!(e.text(), "xweb");
        e.key(Key::End);
        e.key(Key::Backspace);
        typed(&mut e, "B");
        assert_eq!(e.text(), "xweB");
        e.key(Key::Home);
        e.key(Key::Right);
        e.key(Key::Ctrl('u'));
        assert_eq!(e.text(), "weB");
        let mut e = Rename::new("2 web", "web");
        e.key(Key::Right);
        typed(&mut e, "2");
        assert_eq!(e.text(), "web2");
    }

    #[test]
    fn backspace_on_all_of_it_empties_it_and_nothing_is_no_name() {
        let mut e = Rename::new("2 web", "web");
        e.key(Key::Backspace);
        assert_eq!(e.text(), "");
        assert_eq!(e.key(Key::Enter), Some(Done::Cancel));
        let mut e = Rename::new("1 x", "x");
        assert_eq!(e.key(Key::Esc), Some(Done::Cancel));
    }

    #[test]
    fn enter_on_the_old_name_renames_nothing() {
        let long = "n".repeat(80);
        for name in ["web", long.as_str()] {
            let mut e = Rename::new("2 x", name);
            e.key(Key::End);
            assert_eq!(e.key(Key::Enter), Some(Done::Cancel), "{name}");
        }
        let mut e = Rename::new("2 web", "web");
        e.key(Key::End);
        typed(&mut e, "2");
        assert_eq!(e.key(Key::Enter), Some(Done::Save("web2".into())));
    }

    #[test]
    fn a_paste_is_one_line_and_has_an_end() {
        let mut e = Rename::new("2 web", "web");
        e.paste("a\nb\x1b[31m\tc");
        assert_eq!(e.text(), "ab[31mc");
        e.paste(&"z".repeat(500));
        assert_eq!(e.text().chars().count(), LONGEST);
    }

    #[test]
    fn the_cursor_is_always_in_the_field() {
        let mut e = Rename::new("1 x", "");
        typed(&mut e, &"abcdefghij".repeat(3));
        let f = e.render(30);
        let row: String = f.row(0).iter().map(|c| c.ch).collect();
        assert_eq!(
            f.row(0)
                .iter()
                .filter(|c| c.style == cursor_style())
                .count(),
            1,
            "{row}"
        );
        assert!(row.contains("ghij"), "{row}");
    }
}
