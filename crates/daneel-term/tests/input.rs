#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
use daneel_term::{Got, Input, Key};
use std::time::Duration;

fn all(parts: &[&[u8]]) -> Vec<Got> {
    let mut i = Input::default();
    let mut out = Vec::new();
    for p in parts {
        i.feed(p, &mut out);
    }
    i.flush(&mut out);
    out
}

/// What comes in means the same however it is split, but for an Escape on its own: that is for `flush` to say.
#[test]
fn bytes_are_keys_however_they_are_split() {
    use Key::*;
    let k = Got::Key;
    let paste = |s: &str| Got::Paste(s.to_owned());
    for (bytes, want) in [
        (
            &b"aZ ~"[..],
            vec![k(Char('a')), k(Char('Z')), k(Char(' ')), k(Char('~'))],
        ),
        (
            "é宽😀".as_bytes(),
            vec![k(Char('é')), k(Char('宽')), k(Char('😀'))],
        ),
        (
            b"\r\t\x7f\x08\x03\x1a",
            vec![
                k(Enter),
                k(Tab),
                k(Backspace),
                k(Backspace),
                k(Ctrl('c')),
                k(Ctrl('z')),
            ],
        ),
        (
            b"\x1b[A\x1bOB\x1b[C\x1b[D\x1b[Z",
            vec![k(Up), k(Down), k(Right), k(Left), k(BackTab)],
        ),
        (
            b"\x1b[H\x1b[4~\x1b[5~\x1b[6~",
            vec![k(Home), k(End), k(PageUp), k(PageDown)],
        ),
        // Escape and a key right after it, which tmux sends as it does Alt and the key.
        (b"\x1bj", vec![k(Esc), k(Char('j'))]),
        (b"\x1b\x1b[A", vec![k(Esc), k(Up)]),
        // Nothing that means something here.
        (
            b"\x1b[1;5A\x1b[I\x00\xff\xc3x\x1bOZa",
            vec![k(Char('x')), k(Char('a'))],
        ),
        // A sequence that something else cuts short.
        (b"\x1b[12\x1b[A", vec![k(Up)]),
        (
            b"a\x1b[200~q\r\x1b[Ax\x1b[201~b",
            vec![k(Char('a')), paste("q\r\x1b[Ax"), k(Char('b'))],
        ),
        (b"\x1b[200~\x1b[201~", vec![paste("")]),
        // a mouse report, split anywhere (audit D4b)
        (
            b"a\x1b[<2;20;5Mk",
            vec![
                k(Char('a')),
                Got::Mouse(daneel_term::Mouse {
                    button: 2,
                    x: 19,
                    y: 4,
                    press: true,
                }),
                k(Char('k')),
            ],
        ),
    ] {
        assert_eq!(all(&[bytes]), want, "{bytes:x?}");
        for i in 0..=bytes.len() {
            assert_eq!(all(&[&bytes[..i], &bytes[i..]]), want, "{bytes:x?} at {i}");
        }
        let one: Vec<&[u8]> = bytes.chunks(1).collect();
        assert_eq!(all(&one), want, "{bytes:x?} one by one");
    }
    assert_eq!(all(&[b"\x1b"]), [k(Esc)]);
    assert_eq!(all(&[b"\x1b["]), [k(Esc), k(Char('['))]);
}

#[test]
fn what_never_ends_is_not_kept() {
    let mut i = Input::default();
    let mut out = Vec::new();
    i.feed(b"\x1b[200~", &mut out);
    for _ in 0..2000 {
        i.feed(&[b'x'; 1000], &mut out);
    }
    assert!(out.is_empty());
    i.feed(b"\x1b[201~y", &mut out);
    assert_eq!(
        out,
        [Got::Paste("x".repeat(4096)), Got::Key(Key::Char('y'))]
    );
    // A paste without an end is one all the same, once nothing more comes.
    out.clear();
    i.feed(b"\x1b[200~", &mut out);
    i.flush(&mut out);
    i.feed(b"\x1b[200~a\x03q", &mut out);
    assert!(i.waits().is_some_and(|w| w >= Duration::from_secs(1)));
    i.flush(&mut out);
    i.feed(b"\x03", &mut out);
    let paste = |s: &str| Got::Paste(s.to_owned());
    assert_eq!(out, [paste(""), paste("a\x03q"), Got::Key(Key::Ctrl('c'))]);
    assert_eq!(i.waits(), None);
    // A sequence without an end.
    out.clear();
    i.feed(b"\x1b[", &mut out);
    i.feed(&[b'1'; 100], &mut out);
    i.feed(b"z", &mut out);
    assert_eq!(out, [Got::Key(Key::Char('z'))]);
}

#[test]
fn any_bytes_are_taken() {
    let mut x = 0x9E37_79B9_7F4A_7C15_u64;
    let mut i = Input::default();
    let mut out = Vec::new();
    for _ in 0..200_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let n = (x >> 32) as usize % 6;
        i.feed(&x.to_le_bytes()[..n], &mut out);
        if x.is_multiple_of(7) {
            i.flush(&mut out);
        }
        if x.is_multiple_of(11) {
            i.feed(b"\x1b[20", &mut out);
        }
        out.clear();
    }
}

/// SGR mouse reports (a tmux popup passes them once asked: measured on 3.7b), however they are split; from 0; a broken one is nothing.
#[test]
fn mouse_reports() {
    use daneel_term::Mouse;
    let right = |x, y, press| {
        Got::Mouse(Mouse {
            button: 2,
            x,
            y,
            press,
        })
    };
    assert_eq!(
        all(&[b"\x1b[<2;20;5M\x1b[<2;20;5m"]),
        [right(19, 4, true), right(19, 4, false)]
    );
    assert_eq!(
        all(&[b"\x1b[<2;2", b"0;5", b"M", b"k"]),
        [right(19, 4, true), Got::Key(Key::Char('k'))]
    );
    assert_eq!(
        all(&[b"\x1b[<65;1;1M"]),
        [Got::Mouse(Mouse {
            button: 65,
            x: 0,
            y: 0,
            press: true
        })]
    );
    for broken in [
        &b"\x1b[<2;0;5M"[..],
        b"\x1b[<2;5M",
        b"\x1b[<2;1;1;1M",
        b"\x1b[<2;99999;1M",
    ] {
        assert_eq!(
            all(&[broken, b"k"]),
            [Got::Key(Key::Char('k'))],
            "{broken:?}"
        );
    }
}
