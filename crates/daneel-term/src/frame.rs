use crate::table::{NONE, WIDE};
use std::fmt::Write;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

pub const BOLD: u8 = 1;
pub const DIM: u8 = 2;
pub const REVERSE: u8 = 4;
pub const UNDERLINE: u8 = 8;
pub const ITALIC: u8 = 16;

/// Colours: 0 the terminal's own (as a background: that of the cell), 1 to 16 its palette, `rgb`. Not the 256: tmux writes them in other ways than they were
/// asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub fg: u32,
    pub bg: u32,
    pub attrs: u8,
}

const RGB: u32 = 1 << 24;

/// 0xRRGGBB.
pub const fn rgb(c: u32) -> u32 {
    c | RGB
}

/// What `rgb` was given.
pub const fn is_rgb(c: u32) -> Option<u32> {
    if c & RGB != 0 { Some(c & !RGB) } else { None }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// NUL: the second column of the character before it.
    pub ch: char,
    pub style: Style,
}

pub const BLANK: Cell = Cell {
    ch: ' ',
    style: Style {
        fg: 0,
        bg: 0,
        attrs: 0,
    },
};

fn within(ranges: &[(u32, u32)], c: u32) -> bool {
    ranges
        .binary_search_by(|&(a, b)| {
            if b < c {
                std::cmp::Ordering::Less
            } else if a > c {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// What stands for a character in a cell, and how many columns it takes; `None`: nothing does.
///
/// What tmux joins with the character before it is left out or replaced, and so widths add up (measured on 3.7b and 3.8a: of 20,000 random strings, 5517 did
/// not before, none after). It costs the accents that are written as characters of their own.
fn cell(c: char) -> Option<(char, usize)> {
    match c {
        ' '..='~' => Some((c, 1)),
        // Jamo that go into the syllable before, skin tones, halves of flags.
        '\0'..='\u{9f}'
        | '\u{1160}'..='\u{11ff}'
        | '\u{d7b0}'..='\u{d7ff}'
        | '\u{1f3fb}'..='\u{1f3ff}'
        | '\u{1f1e6}'..='\u{1f1ff}' => Some(('\u{fffd}', 1)),
        c if within(NONE, c.into()) => None,
        c if within(WIDE, c.into()) => Some((c, 2)),
        c => Some((c, 1)),
    }
}

/// How many columns a text takes.
pub fn columns(s: &str) -> usize {
    s.chars().filter_map(cell).map(|(_, w)| w).sum()
}

/// How much of a text is shown in so many columns: all of it, or what leaves room for the `…`, and whether that is to be added.
pub fn fits(s: &str, max: usize) -> (usize, bool) {
    if max == 0 {
        return (0, false);
    }
    let (mut used, mut cut) = (0, 0);
    for (i, c) in s.char_indices() {
        if used < max {
            cut = i;
        }
        used += cell(c).map_or(0, |(_, w)| w);
        if used > max {
            return (cut, true);
        }
    }
    (s.len(), false)
}

/// A path in so many columns that keeps its end, the file name, and loses the middle: `/tmp/…/file.txt`. Borrowed when it fits.
pub fn path_fit(path: &str, max: usize) -> std::borrow::Cow<'_, str> {
    if columns(path) <= max {
        return path.into();
    }
    if max == 0 {
        return "".into();
    }
    let tail = path.rfind('/').map_or("", |i| &path[i..]);
    let keep = columns(tail);
    let (head, tail) = if keep < max {
        let (end, _) = fits(path, max - keep);
        let head = &path[..end.min(path.len() - tail.len())];
        // whole components of the head only, where it has one
        (head.rfind('/').map_or(head, |i| &head[..=i]), tail)
    } else {
        let mut at = path.len();
        for (i, _) in path.char_indices().rev() {
            if columns(&path[i..]) + 1 > max {
                break;
            }
            at = i;
        }
        ("", &path[at..])
    };
    format!("{head}…{tail}").into()
}

/// A screenful.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    w: usize,
    h: usize,
    cells: Vec<Cell>,
}

impl Frame {
    pub fn new(w: usize, h: usize) -> Self {
        Frame {
            w,
            h,
            cells: vec![BLANK; w * h],
        }
    }

    pub fn width(&self) -> usize {
        self.w
    }

    pub fn height(&self) -> usize {
        self.h
    }

    pub fn row(&self, y: usize) -> &[Cell] {
        &self.cells[y * self.w..(y + 1) * self.w]
    }

    /// Writes a text, cut with a `…` at `max` columns or at the edge. Returns the column after it. Whatever is in the text, no more than its own columns are
    /// touched.
    pub fn put(&mut self, x: usize, y: usize, s: &str, style: Style, max: usize) -> usize {
        if y >= self.h || x >= self.w {
            return x;
        }
        let max = max.min(self.w - x);
        if max == 0 {
            return x;
        }
        let (end, cut) = fits(s, max);
        let mut at = x;
        for (ch, w) in s[..end].chars().filter_map(cell) {
            self.set(at, y, ch, style);
            if w == 2 {
                // On the same background, whatever there was.
                let style = self.cells[y * self.w + at].style;
                self.set(at + 1, y, '\0', style);
            }
            at += w;
        }
        if cut {
            self.set(at, y, '…', style);
            at += 1;
        }
        at
    }

    /// As `put`, with a style for each character.
    pub fn put_styled(&mut self, x: usize, y: usize, text: &[(char, Style)], max: usize) {
        if y >= self.h {
            return;
        }
        let end = self.w.min(x.saturating_add(max));
        let mut at = x;
        for &(ch, style) in text {
            let Some((ch, w)) = cell(ch) else { continue };
            if at + w > end {
                return;
            }
            self.set(at, y, ch, style);
            if w == 2 {
                // On the same background, whatever there was.
                let style = self.cells[y * self.w + at].style;
                self.set(at + 1, y, '\0', style);
            }
            at += w;
        }
    }

    /// Gives every cell a style, in one pass.
    pub fn paint_all(&mut self, style: Style) {
        for c in &mut self.cells {
            c.style = style;
        }
    }

    /// Gives a whole row a style.
    pub fn paint(&mut self, y: usize, style: Style) {
        if y < self.h {
            for c in &mut self.cells[y * self.w..(y + 1) * self.w] {
                c.style = style;
            }
        }
    }

    fn set(&mut self, x: usize, y: usize, ch: char, style: Style) {
        // Half of a character that loses the other half is a blank.
        let i = y * self.w + x;
        if self.cells[i].ch == '\0' && x > 0 && ch != '\0' {
            self.cells[i - 1].ch = ' ';
        }
        if x + 1 < self.w && self.cells[i + 1].ch == '\0' {
            self.cells[i + 1].ch = ' ';
        }
        let bg = match style.bg {
            0 => self.cells[i].style.bg,
            bg => bg,
        };
        self.cells[i] = Cell {
            ch,
            style: Style { bg, ..style },
        };
    }
}

/// No colour (board 39): the one switch point, where a Style becomes escape codes (and `plain` for what compares frames). Set once by `set_plain`
/// before drawing; the cells keep their colours, so a frame is the same in both modes and only what the terminal gets changes.
static PLAIN: AtomicBool = AtomicBool::new(false);
static REVERSED: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
static FAINT: AtomicU32 = AtomicU32::new(0);

/// `reversed`: the backgrounds (as `rgb` made them; 0 is none) that mark a selection or a cursor; without colour they become reverse video.
pub fn set_plain(on: bool, reversed: [u32; 4], faint: u32) {
    FAINT.store(faint, Relaxed);
    for (a, c) in REVERSED.iter().zip(reversed) {
        a.store(c, Relaxed);
    }
    PLAIN.store(on, Relaxed);
}

/// What the terminal is told for `s`: itself, or without colour and with reverse where the background marked a selection.
pub fn plain(s: Style) -> Style {
    if !PLAIN.load(Relaxed) {
        return s;
    }
    let sel = s.bg != 0 && REVERSED.iter().any(|a| a.load(Relaxed) == s.bg);
    // what was dim in colour is faint (SGR 2) without it
    let faint = s.fg != 0 && s.fg == FAINT.load(Relaxed);
    Style {
        fg: 0,
        bg: 0,
        attrs: s.attrs | if sel { REVERSE } else { 0 } | if faint { DIM } else { 0 },
    }
}

/// `s` as `plain` made it.
fn sgr(out: &mut String, s: Style) {
    out.push_str("\x1b[0");
    for (bit, n) in [
        (BOLD, 1),
        (DIM, 2),
        (ITALIC, 3),
        (UNDERLINE, 4),
        (REVERSE, 7),
    ] {
        if s.attrs & bit != 0 {
            let _ = write!(out, ";{n}");
        }
    }
    for (c, base) in [(s.fg, 30), (s.bg, 40)] {
        let _ = match (c, is_rgb(c)) {
            (_, Some(c)) => {
                let [_, r, g, b] = c.to_be_bytes();
                write!(out, ";{};2;{r};{g};{b}", base + 8)
            }
            (0, _) => Ok(()),
            (1..=8, _) => write!(out, ";{}", base + c - 1),
            (c, _) => write!(out, ";{}", base + 60 + c.min(16) - 9),
        };
    }
    out.push('m');
}

/// Appends what makes a terminal that shows `old` show `new`; `None`, or one of another size: it may show anything. In one piece for the terminal, which does
/// not show it half done.
pub fn draw(old: Option<&Frame>, new: &Frame, out: &mut String) {
    let old = old.filter(|o| (o.w, o.h) == (new.w, new.h));
    let start = out.len();
    out.push_str("\x1b[?2026h");
    let begun = out.len();
    if old.is_none() {
        // Without new lines at the edge: a character that is wider there than here must not move the whole screen up.
        out.push_str("\x1b[0m\x1b[?7l\x1b[2J");
    }
    let mut style = None;
    // Where the terminal will write next, if that is certain.
    let mut pen = None;
    for (i, c) in new.cells.iter().enumerate() {
        if c.ch == '\0' || *c == old.map_or(BLANK, |o| o.cells[i]) {
            continue;
        }
        let (x, y) = (i % new.w, i / new.w);
        if pen != Some(i) {
            let _ = write!(out, "\x1b[{};{}H", y + 1, x + 1);
        }
        let told = plain(c.style);
        if style != Some(told) {
            sgr(out, told);
            style = Some(told);
        }
        out.push(c.ch);
        // If the terminal gives a character another width than the table, that is as far as it goes.
        pen = (c.ch.is_ascii() && x + 1 < new.w).then_some(i + 1);
    }
    if out.len() == begun {
        out.truncate(start);
        return;
    }
    out.push_str("\x1b[0m\x1b[?2026l");
}

#[cfg(test)]
mod path_tests {
    use super::{columns, path_fit};

    #[test]
    fn a_path_keeps_its_file_name_and_loses_the_middle() {
        assert_eq!(path_fit("/tmp/a/file.txt", 15), "/tmp/a/file.txt");
        assert_eq!(path_fit("/tmp/abc/def/file.txt", 16), "/tmp/…/file.txt");
        assert_eq!(path_fit("/tmp/abc/def/file.txt", 9), "…file.txt");
        assert_eq!(path_fit("/tmp/abc/def/file.txt", 5), "….txt");
        assert_eq!(path_fit("/tmp/abc/def/file.txt", 0), "");
        for max in 1..30 {
            let p = path_fit("/tmp/lab-1234/export/Downloads/pane-name.ansi", max);
            assert!(columns(&p) <= max, "{max}: {p}");
        }
        let p = path_fit("/tmp/lab-1234/export/Downloads/pane-name.ansi", 30);
        assert!(
            p.ends_with("/pane-name.ansi") && p.starts_with("/tmp/"),
            "{p}"
        );
    }
}
