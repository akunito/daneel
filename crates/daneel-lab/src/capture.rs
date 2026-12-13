//! What a tmux pane shows, cell by cell, from `capture-pane -peN`.

use daneel_term::{BLANK, BOLD, Cell, DIM, ITALIC, REVERSE, Style, UNDERLINE, columns, rgb};

/// One style goes through the whole capture, from one line to the next, and lines stop short of the edge, as the capture does of its last lines:
/// they are filled up with blanks.
pub fn parse_capture(text: &str, width: usize, height: usize) -> Vec<Vec<Cell>> {
    let mut style = Style::default();
    let mut rows = Vec::new();
    for line in text.trim_end_matches('\n').split('\n') {
        let mut row: Vec<Cell> = Vec::with_capacity(width);
        let mut it = line.chars().peekable();
        while let Some(c) = it.next() {
            if c != '\x1b' {
                row.push(Cell { ch: c, style });
                if columns(c.encode_utf8(&mut [0; 4])) == 2 {
                    row.push(Cell { ch: '\0', style });
                }
                continue;
            }
            assert_eq!(it.next(), Some('['), "{line:?}");
            let mut args = String::new();
            let end = loop {
                match it.next().expect("an end") {
                    c @ ('0'..='9' | ';' | ':') => args.push(c),
                    c => break c,
                }
            };
            assert_eq!(end, 'm', "{line:?}");
            let mut it = args.split(';').map(|a| match a {
                "" => 0u32,
                a => a.parse().expect(line),
            });
            while let Some(n) = it.next() {
                match n {
                    0 => style = Style::default(),
                    1 => style.attrs |= BOLD,
                    3 => style.attrs |= ITALIC,
                    23 => style.attrs &= !ITALIC,
                    2 => style.attrs |= DIM,
                    4 => style.attrs |= UNDERLINE,
                    7 => style.attrs |= REVERSE,
                    22 => style.attrs &= !(BOLD | DIM),
                    24 => style.attrs &= !UNDERLINE,
                    27 => style.attrs &= !REVERSE,
                    30..=37 => style.fg = n - 29,
                    90..=97 => style.fg = n - 81,
                    39 => style.fg = 0,
                    40..=47 => style.bg = n - 39,
                    100..=107 => style.bg = n - 91,
                    49 => style.bg = 0,
                    38 | 48 => {
                        assert_eq!(it.next(), Some(2), "{line:?}");
                        let c = (0..3).fold(0, |c, _| c << 8 | it.next().expect(line));
                        if n == 38 {
                            style.fg = rgb(c);
                        } else {
                            style.bg = rgb(c);
                        }
                    }
                    _ => panic!("SGR {n} in {line:?}"),
                }
            }
        }
        assert!(row.len() <= width, "{} columns: {line:?}", row.len());
        row.resize(width, BLANK);
        rows.push(row);
    }
    assert!(rows.len() <= height, "{} lines", rows.len());
    rows.resize(height, vec![BLANK; width]);
    rows
}
