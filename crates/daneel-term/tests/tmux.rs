//! What the crate takes for granted about tmux, and what it makes tmux show.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_lab::{Server, parse_capture, tmux_present};
use daneel_term::{BOLD, DIM, Frame, REVERSE, Style, UNDERLINE, columns, draw, rgb};
use std::fs::File;
use std::io::Write;
use std::time::Duration;

/// Every character there is, with a mark at a fixed column after it: from there tmux itself says how wide it was.
#[test]
fn every_character_is_as_wide_as_tmux_makes_it() {
    if !tmux_present() {
        return;
    }
    let s = Server::start("width");
    s.ok(&["set-option", "-g", "history-limit", "60000"]);
    let file = s.root().join("chars");
    let all: Vec<char> = ('\u{a0}'..=char::MAX).collect();
    let (mut seen, mut wrong) = (0, Vec::new());
    for part in all.chunks(40_000) {
        let mut text = String::new();
        for c in part {
            text.push_str(&format!("{c}\x1b[5G{:x}\n", u32::from(*c)));
        }
        text.push_str("END\n");
        std::fs::write(&file, text).expect("write");
        // It stays: what a pane still had to say when it died can be lost.
        let cat = format!("cat {}; exec sleep 1000", file.display());
        s.ok(&["new-window", "-d", "-k", "-t", "lab:9", &cat]);
        s.wait(&["capture-pane", "-p", "-t", "lab:9"], |t| {
            t.contains("END")
        });
        let text = s.ok(&["capture-pane", "-p", "-S", "-", "-t", "lab:9"]);
        for line in text.lines().filter(|l| !l.starts_with("END")) {
            let digits = line.trim_end_matches(|c: char| c.is_ascii_hexdigit());
            let Ok(n) = u32::from_str_radix(&line[digits.len()..], 16) else {
                continue;
            };
            let c = char::from_u32(n).expect("a character");
            let width = 4 - (digits.len() - digits.trim_end_matches(' ').len());
            seen += 1;
            // These are never drawn, see `cell`.
            let replaced = matches!(c, '\u{1160}'..='\u{11ff}' | '\u{d7b0}'..='\u{d7ff}' | '\u{1f3fb}'..='\u{1f3ff}' | '\u{1f1e6}'..='\u{1f1ff}');
            // A no-break space is no blank to us, and one to whoever trims.
            if !replaced && columns(c.encode_utf8(&mut [0; 4])) != width {
                wrong.push((n, width));
            }
        }
    }
    assert_eq!(seen, all.len());
    assert!(
        wrong.is_empty(),
        "{} wrong: {:x?}",
        wrong.len(),
        &wrong[..wrong.len().min(20)]
    );
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// The terminal's own, one of its palette, or any other.
fn color(r: &mut Random) -> u32 {
    match r.below(3) {
        0 => rgb(r.below(1 << 24) as u32),
        _ => r.below(17) as u32,
    }
}

/// Characters that are easy to get wrong among some that are not.
const ODD: &[char] = &[
    'a',
    'b',
    ' ',
    '-',
    'é',
    'ñ',
    '宽',
    '字',
    '한',
    '😀',
    '⧗',
    '✓',
    '…',
    '\u{301}',
    '\u{200d}',
    '\u{fe0f}',
    '\u{1f3fd}',
    '\u{1f1ea}',
    '\u{1161}',
    '\u{11a8}',
    '\u{202e}',
    '\u{1b}',
    '\n',
    '\t',
    '\u{9b}',
    '\u{7f}',
    '\0',
    'ا',
    'ש',
    '\u{e0001}',
    '\u{ad}',
    '🇪',
    '👨',
    '❤',
];

fn random_text(r: &mut Random) -> String {
    (0..r.below(12)).map(|_| ODD[r.below(ODD.len())]).collect()
}

/// From any screen to any other, by what changes alone.
#[test]
fn what_is_drawn_is_what_shows() {
    if !tmux_present() {
        return;
    }
    let (w, h) = (24, 6);
    let s = Server::start("draw");
    let fifo = s.root().join("fifo");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo")
            .success()
    );
    let cat = format!("stty raw -echo; exec cat {}", fifo.display());
    s.ok(&["new-window", "-d", "-k", "-t", "lab:9", &cat]);
    s.ok(&[
        "resize-window",
        "-t",
        "lab:9",
        "-x",
        &w.to_string(),
        "-y",
        &h.to_string(),
    ]);
    let mut pipe = File::options()
        .read(true)
        .write(true)
        .open(&fifo)
        .expect("open");
    let mut r = Random(0x9E37_79B9_7F4A_7C15);
    let mut old: Option<Frame> = None;
    let mut rounds = 0;
    for n in 0..500 {
        let mut new = old.clone().unwrap_or_else(|| Frame::new(w, h));
        for _ in 0..=r.below(4) {
            let style = Style {
                fg: color(&mut r),
                bg: color(&mut r),
                attrs: [
                    0,
                    BOLD,
                    DIM,
                    REVERSE,
                    BOLD | REVERSE,
                    UNDERLINE,
                    UNDERLINE | DIM,
                ][r.below(7)],
            };
            let (x, y) = (r.below(w + 2), r.below(h + 1));
            match r.below(8) {
                0 => new.paint(y, style),
                1 => new = Frame::new(w, h),
                _ => {
                    let max = r.below(w + 2);
                    new.put(x, y, &random_text(&mut r), style, max);
                }
            }
        }
        let mut out = String::new();
        draw(old.as_ref(), &new, &mut out);
        // Once in a while as if nothing were known.
        if n % 50 == 49 {
            out.clear();
            draw(None, &new, &mut out);
        }
        out.push_str(&format!("\x1b]2;n{n}\x1b\\"));
        pipe.write_all(out.as_bytes()).expect("write");
        let want = format!("n{n}");
        daneel_lab::until(
            "the frame",
            Duration::from_secs(5),
            Duration::from_millis(1),
            || {
                let t = s.ok(&["display-message", "-p", "-t", "lab:9", "#{pane_title}"]);
                if t == want {
                    Ok(())
                } else {
                    Err(format!("{t:?}, not {want:?}"))
                }
            },
        );
        let got = parse_capture(&s.ok(&["capture-pane", "-peN", "-t", "lab:9"]), w, h);
        for y in 0..h {
            let (got, want) = (got.get(y).map(Vec::as_slice), new.row(y));
            assert_eq!(got, Some(want), "frame {n}, row {y}, from {old:?}");
        }
        rounds += 1;
        old = Some(new);
    }
    assert_eq!(rounds, 500);
}

#[test]
fn nothing_to_change_is_nothing_to_write() {
    let mut f = Frame::new(10, 2);
    f.put(0, 0, "宽a", Style::default(), 10);
    let mut out = String::new();
    draw(Some(&f), &f.clone(), &mut out);
    assert_eq!(out, "");
    // Nothing is known about one of another size.
    draw(Some(&Frame::new(10, 3)), &f, &mut out);
    assert!(out.contains("\x1b[2J"), "{out:?}");
    // After a character that may be wider there than here, the next one is put where it belongs.
    // Not a word about room there is none of.
    assert_eq!(daneel_term::fits("abc", 0), (0, false));
    out.clear();
    let mut narrow = Frame::new(10, 2);
    narrow.put(0, 0, "éab", Style::default(), 10);
    draw(Some(&Frame::new(10, 2)), &narrow, &mut out);
    assert!(out.contains("é\x1b[1;2Hab"), "{out:?}");
    out.clear();
    // A screen of no size is one.
    draw(None, &Frame::new(0, 0), &mut out);
}

#[test]
fn texts_are_cut_where_they_have_to_be() {
    let cut = |s: &str, max| {
        let mut f = Frame::new(8, 1);
        let end = f.put(0, 0, s, Style::default(), max);
        let t: String = f
            .row(0)
            .iter()
            .map(|c| c.ch)
            .filter(|c| *c != '\0')
            .collect();
        (t.trim_end().to_owned(), end)
    };
    for (s, max, want, end) in [
        ("abc", 3, "abc", 3),
        ("abcd", 3, "ab…", 3),
        ("abc", 0, "", 0),
        ("abc", 1, "…", 1),
        ("宽字", 4, "宽字", 4),
        ("宽字", 3, "宽…", 3),
        ("宽字", 2, "…", 1),
        ("0123456789", 99, "0123456…", 8),
        ("e\u{301}x", 2, "ex", 2),
        ("🇪🇸x", 8, "\u{fffd}\u{fffd}x", 3),
        ("a\x1b[2Jb", 8, "a\u{fffd}[2Jb", 6),
    ] {
        assert_eq!(cut(s, max), (want.to_owned(), end), "{s:?} in {max}");
    }
}
