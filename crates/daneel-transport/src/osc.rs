//! What a view of another machine's pane may not bring here: a clipboard write (OSC 52) and a passthrough (`DCS tmux;`), which this machine's
//! tmux would hand to the terminal it runs in. Measured 2026-12-14 on 3.7b and 3.8: an app's OSC 52 there reaches this server's buffers both
//! plainly and by passthrough (that tmux unwraps it and writes it raw to its clients), whatever TERM the view's client has: its terminal is a
//! tmux here, which answers the feature queries itself, so the client always has `clipboard`. So the bytes are filtered on their way here.
//! Parsed as tmux parses them: BEL or ST (`ESC \`) ends an OSC, another ESC begins a new sequence, CAN and SUB cancel; in a passthrough an
//! ESC is doubled and a lone `ESC \` ends it.

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;
const OSC52: &[u8] = b"52;";
const TMUX: &[u8] = b"tmux;";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Text,
    /// An ESC, and what follows decides.
    Esc,
    /// `ESC ]` and `held` bytes of `52;` so far.
    Osc,
    /// `ESC P` and `held` bytes of `tmux;` so far.
    Dcs,
    /// Inside an OSC 52, dropped; `esc`: the last byte was an ESC.
    DropOsc {
        esc: bool,
    },
    /// Inside a passthrough, dropped.
    DropDcs {
        esc: bool,
    },
}

/// One per stream: a sequence may be split anywhere between two reads.
pub struct Strip {
    state: State,
    held: usize,
}

impl Default for Strip {
    fn default() -> Self {
        Strip::new()
    }
}

impl Strip {
    pub const fn new() -> Self {
        Strip {
            state: State::Text,
            held: 0,
        }
    }

    /// Appends `input` to `out` without what may not pass.
    pub fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) {
        let mut i = 0;
        while i < input.len() {
            match self.state {
                State::Text => {
                    // the common case: everything up to the next ESC as it is
                    let rest = &input[i..];
                    match rest.iter().position(|&b| b == ESC) {
                        None => {
                            out.extend_from_slice(rest);
                            return;
                        }
                        Some(n) => {
                            out.extend_from_slice(&rest[..n]);
                            i += n + 1;
                            self.state = State::Esc;
                        }
                    }
                }
                State::Esc => {
                    let b = input[i];
                    i += 1;
                    match b {
                        b']' => {
                            self.state = State::Osc;
                            self.held = 0;
                        }
                        b'P' => {
                            self.state = State::Dcs;
                            self.held = 0;
                        }
                        ESC => out.push(ESC),
                        _ => {
                            out.extend_from_slice(&[ESC, b]);
                            self.state = State::Text;
                        }
                    }
                }
                State::Osc | State::Dcs => {
                    let (want, lead) = if self.state == State::Osc {
                        (OSC52, b']')
                    } else {
                        (TMUX, b'P')
                    };
                    let b = input[i];
                    if b == want[self.held] {
                        i += 1;
                        self.held += 1;
                        if self.held == want.len() {
                            self.state = if lead == b']' {
                                State::DropOsc { esc: false }
                            } else {
                                State::DropDcs { esc: false }
                            };
                        }
                    } else {
                        // another OSC or DCS: what was held goes out, and this byte is looked at as text
                        out.extend_from_slice(&[ESC, lead]);
                        out.extend_from_slice(&want[..self.held]);
                        self.state = State::Text;
                    }
                }
                State::DropOsc { esc } => {
                    let b = input[i];
                    i += 1;
                    self.state = match (esc, b) {
                        (true, b'\\') => State::Text,
                        // a new sequence begins: the OSC is over, and that ESC is the start of what follows
                        (true, _) => {
                            i -= 1;
                            State::Esc
                        }
                        (false, ESC) => State::DropOsc { esc: true },
                        (false, BEL | CAN | SUB) => State::Text,
                        (false, _) => State::DropOsc { esc: false },
                    };
                }
                State::DropDcs { esc } => {
                    let b = input[i];
                    i += 1;
                    self.state = match (esc, b) {
                        (true, b'\\') => State::Text,
                        // a doubled ESC, or one tmux keeps inside: still the passthrough
                        (true, _) => State::DropDcs { esc: false },
                        (false, ESC) => State::DropDcs { esc: true },
                        (false, CAN | SUB) => State::Text,
                        (false, _) => State::DropDcs { esc: false },
                    };
                }
            }
        }
    }

    /// At the end of the stream: an ESC or the start of a sequence that was held goes out as it was.
    pub fn finish(&mut self, out: &mut Vec<u8>) {
        match self.state {
            State::Esc => out.push(ESC),
            State::Osc => {
                out.extend_from_slice(&[ESC, b']']);
                out.extend_from_slice(&OSC52[..self.held]);
            }
            State::Dcs => {
                out.extend_from_slice(&[ESC, b'P']);
                out.extend_from_slice(&TMUX[..self.held]);
            }
            _ => {}
        }
        self.state = State::Text;
    }
}

#[cfg(test)]
mod tests {
    use super::Strip;

    fn all(input: &[u8]) -> Vec<u8> {
        let mut s = Strip::new();
        let mut out = Vec::new();
        s.feed(input, &mut out);
        s.finish(&mut out);
        out
    }

    /// The same, a byte at a time: a sequence may be split anywhere.
    fn bytewise(input: &[u8]) -> Vec<u8> {
        let mut s = Strip::new();
        let mut out = Vec::new();
        for b in input {
            s.feed(std::slice::from_ref(b), &mut out);
        }
        s.finish(&mut out);
        out
    }

    fn both(input: &[u8], want: &[u8]) {
        assert_eq!(all(input), want, "{:?}", String::from_utf8_lossy(input));
        assert_eq!(
            bytewise(input),
            want,
            "bytewise {:?}",
            String::from_utf8_lossy(input)
        );
    }

    #[test]
    fn a_clipboard_write_goes() {
        both(b"a\x1b]52;c;UExBSU41Mg==\x07b", b"ab");
        both(b"a\x1b]52;c;UExBSU41Mg==\x1b\\b", b"ab");
        // as tmux writes it to its terminal (Ms), and a query
        both(b"\x1b]52;;UExBSU41Mg==\x07\x1b]52;c;?\x07x", b"x");
    }

    #[test]
    fn a_passthrough_goes_with_its_doubled_escapes() {
        both(b"a\x1bPtmux;\x1b\x1b]52;c;UEFTUzUy\x07\x1b\\b", b"ab");
        both(
            b"a\x1bPtmux;\x1b\x1b]1337;File=:AAAA\x1b\x1b\\\x1b\\b",
            b"ab",
        );
    }

    #[test]
    fn other_sequences_stay() {
        for s in [
            &b"\x1b]2;title\x1b\\"[..],
            b"\x1b]8;;https://example.org\x07link\x1b]8;;\x07",
            b"\x1b]5;x\x07",
            b"\x1b]525;x\x07",
            b"\x1bP+q544e\x1b\\",
            b"\x1bPtmuz;x\x1b\\",
            b"\x1b[31mred\x1b[0m\x1b[?2026h",
            b"\x1b\x1b[A",
            "plain ✓ text\n".as_bytes(),
        ] {
            both(s, s);
        }
    }

    #[test]
    fn a_new_sequence_ends_one_without_its_end() {
        both(b"\x1b]52;c;AAAA\x1b[31mred", b"\x1b[31mred");
        both(b"\x1b]52;c;AAAA\x18after", b"after");
    }

    /// Where the reads split the stream changes nothing: random text of the bytes that matter, fed whole and in random pieces.
    #[test]
    fn the_pieces_do_not_matter() {
        const ABC: &[u8] = b"\x1b]P52;tmux\\\x07\x18a";
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..20_000 {
            let len = (next() % 24) as usize;
            let text: Vec<u8> = (0..len)
                .map(|_| ABC[(next() % ABC.len() as u64) as usize])
                .collect();
            let whole = all(&text);
            let mut s = Strip::new();
            let mut out = Vec::new();
            let mut at = 0;
            while at < text.len() {
                let n = 1 + (next() % 4) as usize;
                let end = (at + n).min(text.len());
                s.feed(&text[at..end], &mut out);
                at = end;
            }
            s.finish(&mut out);
            assert_eq!(out, whole, "{:?}", String::from_utf8_lossy(&text));
        }
    }

    #[test]
    fn what_was_held_at_the_end_goes_out() {
        both(b"x\x1b", b"x\x1b");
        both(b"x\x1b]5", b"x\x1b]5");
        both(b"x\x1bPtm", b"x\x1bPtm");
    }
}
