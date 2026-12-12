use crate::frame::{BOLD, DIM, REVERSE, Style, UNDERLINE, columns, rgb};

/// A line of `tmux capture-pane -e`, where one style goes on until the next, from one line to another too. What else there may be in it is left out.
pub fn styled(line: &str, style: &mut Style) -> Vec<(char, Style)> {
    let mut out = Vec::with_capacity(line.len());
    let mut at = 0;
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        // tmux keeps tabs as they were written (measured on 3.7b).
        if c == '\t' {
            let n = 8 - at % 8;
            out.extend(std::iter::repeat_n((' ', *style), n));
            at += n;
            continue;
        }
        if c != '\x1b' {
            out.push((c, *style));
            at += columns(c.encode_utf8(&mut [0; 4]));
            continue;
        }
        match it.next() {
            Some('[') => {
                let mut args = String::new();
                for c in it.by_ref() {
                    match c {
                        '0'..='9' | ';' | ':' => args.push(c),
                        'm' => {
                            sgr(&args, style);
                            break;
                        }
                        _ => break,
                    }
                }
            }
            // A link, up to its end.
            Some(']') => {
                while let Some(c) = it.next() {
                    if c == '\x07' || (c == '\x1b' && it.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            // The other character set.
            Some('(' | ')') => drop(it.next()),
            _ => {}
        }
    }
    out
}

fn sgr(args: &str, s: &mut Style) {
    // With colons it is one thing in parts: how a line under the text looks, or its colour. tmux writes the other colours with semicolons.
    let mut n = args
        .split(';')
        .filter(|a| !a.contains(':'))
        .map(|a| a.parse::<u8>().unwrap_or(0));
    while let Some(a) = n.next() {
        match a {
            0 => *s = Style::default(),
            1 => s.attrs |= BOLD,
            2 => s.attrs |= DIM,
            4 => s.attrs |= UNDERLINE,
            7 => s.attrs |= REVERSE,
            22 => s.attrs &= !(BOLD | DIM),
            24 => s.attrs &= !UNDERLINE,
            27 => s.attrs &= !REVERSE,
            30..=37 => s.fg = u32::from(a) - 29,
            39 => s.fg = 0,
            40..=47 => s.bg = u32::from(a) - 39,
            49 => s.bg = 0,
            90..=97 => s.fg = u32::from(a) - 81,
            100..=107 => s.bg = u32::from(a) - 91,
            38 | 48 | 58 => {
                let c = match n.next() {
                    Some(2) => {
                        let mut part = || u32::from(n.next().unwrap_or(0));
                        rgb(part() << 16 | part() << 8 | part())
                    }
                    Some(5) => palette(n.next().unwrap_or(0)),
                    _ => return,
                };
                match a {
                    38 => s.fg = c,
                    48 => s.bg = c,
                    // Of the line under it, which is not drawn.
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

/// One of the 256.
fn palette(n: u8) -> u32 {
    let n = u32::from(n);
    match n {
        0..16 => n + 1,
        16..232 => {
            let part = |c: u32| match c % 6 {
                0 => 0,
                c => 55 + 40 * c,
            };
            let n = n - 16;
            rgb(part(n / 36) << 16 | part(n / 6) << 8 | part(n))
        }
        _ => rgb((8 + 10 * (n - 232)) * 0x0001_0101),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_tmux_captures() {
        let mut s = Style::default();
        let style = |fg, bg, attrs| Style { fg, bg, attrs };
        let text = styled(
            "a\x1b[1;38;2;255;158;100mb\x1b[0;38;5;231;48;5;16mc\x1b[39;44;7md\x1b]8;;http://x\x1b\\e\x1b]8;;\x1b\\\x1b(0f\x1b[2Jg\x1b[91",
            &mut s,
        );
        let white = rgb(0x00ff_ffff);
        assert_eq!(
            text,
            [
                ('a', style(0, 0, 0)),
                ('b', style(rgb(0x00ff_9e64), 0, BOLD)),
                ('c', style(white, rgb(0), 0)),
                ('d', style(0, 5, REVERSE)),
                ('e', style(0, 5, REVERSE)),
                ('f', style(0, 5, REVERSE)),
                ('g', style(0, 5, REVERSE)),
            ]
        );
        let mut s = Style::default();
        let text: String = styled("a\tb\t\tc宽\td", &mut s)
            .iter()
            .map(|c| c.0)
            .collect();
        assert_eq!(text, "a       b               c宽     d");
        assert_eq!(
            styled("\x1b[4:3;58;2;0;1;7;1mx\x1b[4;58:2::1:2:3;58;5;1my", &mut s),
            [
                ('x', style(0, 0, BOLD)),
                ('y', style(0, 0, BOLD | UNDERLINE))
            ]
        );
        s = style(0, 5, REVERSE);
        // The next line goes on with it.
        assert_eq!(styled("h", &mut s), [('h', style(0, 5, REVERSE))]);
        assert_eq!(palette(244), rgb(0x0080_8080));
        assert_eq!(palette(9), 10);
        for bad in [
            "\x1b",
            "\x1b[",
            "\x1b[38",
            "\x1b[38;2m",
            "\x1b[38;5;999mx",
            "\x1b]8",
        ] {
            styled(bad, &mut s);
        }
    }
}
