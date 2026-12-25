//! What a view of another machine's pane may not bring here: a clipboard write (OSC 52) and a passthrough (DCS `tmux;`), which this machine's
//! tmux would hand to the terminal it runs in. Measured 2026-12-14 on 3.7b and 3.8: an app's OSC 52 there reaches this server's buffers both
//! plainly and by passthrough (that tmux unwraps it and writes it raw to its clients), whatever TERM the view's client has: its terminal is a
//! tmux here, which answers the feature queries itself, so the client always has `clipboard`. So the bytes are filtered on their way here.
//!
//! An APC, a PM, an SOS and screen's rename string (`ESC _`, `ESC ^`, `ESC X`, `ESC k`) go too. Read in input.c of 3.8a (2026-12-25): an APC
//! becomes the pane's title, and a kitty graphics query printed in a view became its tab's title here (measured); a tmux that draws kitty
//! pictures would draw another machine's from one. A remote tmux unwraps a passthrough and writes its bytes raw to its client, so this
//! filter, not the DCS rule, is what stops them. A view's own title comes as an OSC (the client's TERM is this machine's; no usual terminfo
//! has an APC `tsl`), PM and SOS do nothing in 3.8a, and allow-rename is off here: nothing a view needs goes with them.
//!
//! What comes out holds, read by tmux from its ground state, no DCS, no such string and no OSC whose number is 52; the recognizers are at least as wide as
//! tmux's parser (input.c of 3.7b and 3.8, read 2026-12-14), because a passthrough there lets an app put any bytes here:
//! - an OSC is `ESC ]` up to BEL, CAN, SUB or the next ESC; tmux skips 0x00-0x06, 0x08-0x17, 0x19 and 0x1c-0x1f inside it and reads its number
//!   as a u_int, digit by digit (`052`, and `4294967348` wrapped, are 52), ended by `;` or the OSC's end;
//! - a DCS is a passthrough when its data starts with `tmux;`, whatever parameters, intermediates or C0 bytes came before its final byte, and
//!   an ESC inside it keeps only the byte after it (`ESC P t ESC m u x ;` is one): every DCS goes, sixel images in a view with them;
//! - such a string goes to CAN, SUB or the next ESC (with `\\` its ST); a BEL is skipped inside it, unlike an OSC;
//! - after an ESC, a C0 byte that is not CAN or SUB, and 0x7f-0xff, keep tmux in its escape state (it runs the C0 byte, ignores the rest):
//!   they go, and what follows is still read as the ESC's;
//! - C1 bytes are not controls to tmux (0x80-0xff are UTF-8 in ground and data in a string), and `ESC` + an intermediate never starts either;
//! - every string, an OSC too, is over 5 s after it began, whatever came since (tmux's timer, `STRING_LIMIT`): the reader gives the time.
//!
//! It is a deny list: everything else passes, OSC 8 links, titles (OSC 0, 1 and 2) and progress (OSC 9;4) among them.

use std::time::{Duration, Instant};

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;
/// An OSC's prefix held while its number is read; one longer is dropped (no number that long is meant).
const HELD_MAX: usize = 256;
/// tmux ends every string this long after it began, whatever came since: input.c of 3.8a starts its ground timer (5 s) in input_enter_dcs,
/// _osc, _apc and _rename, and no byte restarts it. Measured 2026-12-25 on 3.8a: after `ESC P q`, text 1 s and 3 s later was eaten and text
/// 6 s later shown; CAN and SUB inside a DCS's data are data (its handler state has no ANYWHERE), and past 1 MiB the data is discarded
/// without ending it. Only `ESC \\` and this end a DCS's data: a view that waited for one froze for good on an unended `ESC P q` (measured).
const STRING_LIMIT: Duration = Duration::from_secs(5);

/// The bytes tmux skips inside an OSC (its osc_string table).
const fn skipped(b: u8) -> bool {
    matches!(b, 0x00..=0x06 | 0x08..=0x17 | 0x19 | 0x1c..=0x1f)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Text,
    /// An ESC, and what follows decides.
    Esc,
    /// `ESC ]` and `held` since: its number so far.
    Osc,
    /// Inside an OSC 52, dropped.
    DropOsc,
    /// The ESC that ended a dropped OSC: with `\\` it was its ST and goes with it, else it begins what follows.
    EndOsc,
    /// Inside an APC, PM, SOS or rename string, dropped.
    DropString,
    /// Inside a DCS, dropped; `data`: past its final byte; `esc`: the last byte was an ESC.
    DropDcs {
        data: bool,
        esc: bool,
    },
}

/// One per stream: a sequence may be split anywhere between two reads.
pub struct Strip {
    state: State,
    held: Vec<u8>,
    number: u32,
    digits: bool,
    /// An OSC let through has not ended yet in what went out. A sequence dropped from inside one took the ESC that ended it there: CAN takes
    /// its place (it ends any string in tmux and does nothing in ground), else what follows would be read as that OSC's own (a random test
    /// found `ESC ] ESC P CAN 52 ...` coming out as `ESC ] 52`).
    open: bool,
    /// When the string or OSC being read began, if a time was given.
    begun: Option<Instant>,
    /// The time of what is being fed (`at`).
    now: Option<Instant>,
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
            held: Vec::new(),
            number: 0,
            digits: false,
            open: false,
            begun: None,
            now: None,
        }
    }

    /// A sequence is dropped from its ESC on.
    fn dropping(&mut self, out: &mut Vec<u8>) {
        if self.open {
            out.push(CAN);
            self.open = false;
        }
    }

    /// Text goes out: it may end an OSC let through.
    fn text(&mut self, t: &[u8], out: &mut Vec<u8>) {
        if self.open && t.iter().any(|&b| matches!(b, BEL | CAN | SUB)) {
            self.open = false;
        }
        out.extend_from_slice(t);
    }

    /// The OSC is not 52: it goes out as it came, and the byte that told is looked at again as text.
    fn release(&mut self, out: &mut Vec<u8>) {
        out.extend_from_slice(&[ESC, b']']);
        out.extend_from_slice(&self.held);
        self.held.clear();
        self.state = State::Text;
        self.open = true;
    }

    /// The time of the bytes fed next: the reader's, at each read. A string begun `STRING_LIMIT` or more before is over, and what follows is
    /// read from ground (what tmux had of it is gone there too). Without a time a string lasts to its end. An OSC let through may still be
    /// open in what went out (an OSC held now took the ESC that ended it there), and this tmux's timer for it starts a little after ours: a
    /// CAN ends it, as when a sequence is dropped (audit 2026-12-25: `ESC ] ESC ]`, then `52;c;…` after the time, was an OSC 52 there).
    pub fn at(&mut self, now: Instant, out: &mut Vec<u8>) {
        if let Some(b) = self.begun
            && matches!(
                self.state,
                State::Osc | State::DropOsc | State::DropString | State::DropDcs { .. }
            )
            && now.saturating_duration_since(b) >= STRING_LIMIT
        {
            self.dropping(out);
            self.held.clear();
            self.state = State::Text;
            self.begun = None;
        }
        self.now = Some(now);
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
                            self.text(rest, out);
                            return;
                        }
                        Some(n) => {
                            self.text(&rest[..n], out);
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
                            self.begun = self.now;
                            self.state = State::Osc;
                            self.held.clear();
                            self.number = 0;
                            self.digits = false;
                        }
                        b'P' => {
                            self.begun = self.now;
                            self.dropping(out);
                            self.state = State::DropDcs {
                                data: false,
                                esc: false,
                            }
                        }
                        b'_' | b'^' | b'X' | b'k' => {
                            self.begun = self.now;
                            self.dropping(out);
                            self.state = State::DropString;
                        }
                        // tmux begins again at an ESC: the first one is nothing
                        ESC => {}
                        // tmux stays in its escape state over these (input.c of 3.8a: esc_enter runs a C0 byte in place and ignores
                        // 0x7f-0xff), so what follows still begins a sequence: they go, and the ESC is still held (audit 2026-12-25:
                        // ESC 0x01 ] 52 wrote this server's clipboard, measured)
                        0x00..=0x17 | 0x19 | 0x1c..=0x1f | 0x7f..=0xff => {}
                        _ => {
                            out.extend_from_slice(&[ESC, b]);
                            self.open = false;
                            self.state = State::Text;
                        }
                    }
                }
                State::Osc => {
                    let b = input[i];
                    let is52 = self.digits && self.number == 52;
                    match b {
                        b'0'..=b'9' => {
                            self.number = self
                                .number
                                .wrapping_mul(10)
                                .wrapping_add(u32::from(b - b'0'));
                            self.digits = true;
                        }
                        _ if skipped(b) => {}
                        b';' | BEL | CAN | SUB | ESC if is52 => {
                            self.held.clear();
                            self.dropping(out);
                            // the OSC goes on to its end, or it has ended; an ESC begins what follows
                            self.state = match b {
                                b';' => State::DropOsc,
                                ESC => State::EndOsc,
                                _ => State::Text,
                            };
                            i += 1;
                            continue;
                        }
                        _ => {
                            self.release(out);
                            continue;
                        }
                    }
                    self.held.push(b);
                    i += 1;
                    if self.held.len() > HELD_MAX {
                        self.held.clear();
                        self.dropping(out);
                        self.state = State::DropOsc;
                    }
                }
                State::DropOsc => {
                    // to its end as tmux sees it: BEL, CAN, SUB, or an ESC that begins what follows
                    let rest = &input[i..];
                    match rest
                        .iter()
                        .position(|&b| matches!(b, BEL | CAN | SUB | ESC))
                    {
                        None => return,
                        Some(n) => {
                            i += n + 1;
                            self.state = if rest[n] == ESC {
                                State::EndOsc
                            } else {
                                State::Text
                            };
                        }
                    }
                }
                State::DropString => {
                    // to CAN, SUB or an ESC that begins what follows, as tmux's string states; BEL is inside it
                    let rest = &input[i..];
                    match rest.iter().position(|&b| matches!(b, CAN | SUB | ESC)) {
                        None => return,
                        Some(n) => {
                            i += n + 1;
                            self.state = if rest[n] == ESC {
                                State::EndOsc
                            } else {
                                State::Text
                            };
                        }
                    }
                }
                State::EndOsc => {
                    if input[i] == b'\\' {
                        i += 1;
                        self.state = State::Text;
                    } else {
                        self.state = State::Esc;
                    }
                }
                State::DropDcs { data: false, .. } => {
                    let b = input[i];
                    i += 1;
                    // before its final byte: parameters, intermediates and C0 stay inside; CAN, SUB and ESC end it as anywhere in tmux
                    self.state = match b {
                        CAN | SUB => State::Text,
                        ESC => State::Esc,
                        0x40..=0x7e => State::DropDcs {
                            data: true,
                            esc: false,
                        },
                        _ => State::DropDcs {
                            data: false,
                            esc: false,
                        },
                    };
                }
                State::DropDcs { data: true, esc } => {
                    let b = input[i];
                    i += 1;
                    self.state = match (esc, b) {
                        (true, b'\\') => State::Text,
                        (false, ESC) => State::DropDcs {
                            data: true,
                            esc: true,
                        },
                        _ => State::DropDcs {
                            data: true,
                            esc: false,
                        },
                    };
                }
            }
        }
    }

    /// At the end of the stream tmux is left in ground: the next stream into the same pane (a view started again, with no reset between)
    /// must not finish what this one began (audit 2026-12-25). A held ESC goes; an OSC let through and not ended, or held, is ended by a
    /// CAN, which does nothing in ground.
    pub fn finish(&mut self, out: &mut Vec<u8>) {
        if self.state == State::Osc && !(self.digits && self.number == 52) {
            self.release(out);
        }
        if self.open {
            out.push(CAN);
        }
        self.open = false;
        self.held.clear();
        self.state = State::Text;
        self.begun = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{BEL, CAN, ESC, SUB, Strip, skipped};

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

    /// What tmux would take from `out`, read from its ground state: a DCS, or an OSC whose number is 52. Written apart from Strip, plainly,
    /// after input.c: an ESC begins anew; `ESC P` a DCS; `ESC ]` an OSC to BEL, CAN, SUB or the next ESC, without the bytes it skips.
    fn forbidden(out: &[u8]) -> Option<&'static str> {
        let mut i = 0;
        while i < out.len() {
            if out[i] != ESC {
                i += 1;
                continue;
            }
            i += 1;
            // esc_enter keeps its state over another ESC, a C0 byte that is not CAN or SUB, and 0x7f-0xff (input.c of 3.8a)
            while i < out.len() && (out[i] == ESC || stays_in_esc(out[i])) {
                i += 1;
            }
            match out.get(i) {
                Some(b'P') => return Some("a DCS"),
                Some(b'_' | b'^' | b'X' | b'k') => return Some("a string"),
                Some(b']') => {
                    i += 1;
                    let mut kept = Vec::new();
                    while i < out.len() && !matches!(out[i], BEL | CAN | SUB | ESC) {
                        if !skipped(out[i]) {
                            kept.push(out[i]);
                        }
                        i += 1;
                    }
                    let n = kept.iter().take_while(|b| b.is_ascii_digit()).count();
                    let number = kept[..n].iter().fold(0u32, |v, d| {
                        v.wrapping_mul(10).wrapping_add(u32::from(d - b'0'))
                    });
                    if n > 0 && number == 52 && matches!(kept.get(n), None | Some(b';')) {
                        return Some("an OSC 52");
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn stays_in_esc(b: u8) -> bool {
        matches!(b, 0x00..=0x17 | 0x19 | 0x1c..=0x1f | 0x7f..=0xff)
    }

    /// After an ESC, tmux 3.8a stays in its escape state over a C0 byte that is not CAN or SUB (it runs it) and over 0x7f-0xff (ignored):
    /// what follows still begins a sequence (measured: ESC 0x01 ] 52 and ESC 0x80 ] 52 gave the server a buffer, ESC 0x01 _ a title).
    #[test]
    fn a_control_or_high_byte_after_an_esc_hides_nothing() {
        for s in [
            &b"\x1b\x01]52;c;WA==\x07"[..],
            b"\x1b\x80]52;c;WA==\x07",
            b"\x1b\x0a\x7f\xff]52;c;WA==\x07",
            b"\x1b\x01Ptmux;\x1b\x1b]52;c;WA==\x07\x1b\\",
            b"\x1b\x01_title\x1b\\",
            b"\x1b\x07k name\x1b\\",
            b"\x1b_a\x1b\x01_b\x1b\\",
        ] {
            both(&[b"<", s, b">"].concat(), b"<>");
        }
        // what tmux would do with the rest stays: the next byte after them begins what it begins
        both(b"\x1b\x01[31mred", b"\x1b[31mred");
        // CAN and SUB end the escape as anywhere (they go out with it: tmux is in ground after them)
        both(b"\x1b\x18]52", b"\x1b\x18]52");
        both(b"\x1b\x1a]52", b"\x1b\x1a]52");
    }

    /// tmux ends every string 5 s after it began, whatever came since, CAN and SUB inside a DCS's data included (measured on 3.8a): a view that
    /// waited for its end froze for good on an unended `ESC P q`.
    #[test]
    fn a_string_is_over_five_seconds_after_it_began() {
        let t0 = std::time::Instant::now();
        let s3 = t0 + std::time::Duration::from_secs(3);
        let s49 = t0 + std::time::Duration::from_millis(4900);
        let s6 = t0 + std::time::Duration::from_secs(6);
        let cases: [(&[u8], &[u8]); 8] = [
            (b"\x1bPq", b"\x18MID\x1aSUB\x1b[1m"),
            (b"\x1bP1;2", b"MID"),
            (b"\x1b_Gi=1", b"MID"),
            (b"\x1b^", b"MID"),
            (b"\x1bX", b"MID"),
            (b"\x1bk", b"MID"),
            (b"\x1b]52;c;", b"MID"),
            (b"\x1b]5", b"0"),
        ];
        for (begin, mid) in cases {
            let mut s = Strip::new();
            let mut out = Vec::new();
            s.at(t0, &mut out);
            // an OSC whose number is still being read is held only while digits come
            let held = begin == b"\x1b]5";
            s.feed(begin, &mut out);
            s.feed(if held { b"0" } else { b"ONE" }, &mut out);
            // the time runs from the string's start, not from its last byte
            s.at(s3, &mut out);
            s.feed(mid, &mut out);
            s.at(s49, &mut out);
            s.feed(if held { b"1" } else { b"MORE" }, &mut out);
            assert_eq!(out, b"", "{begin:?}: before 5 s it is still the string's");
            s.at(s6, &mut out);
            s.feed(b"TWO", &mut out);
            assert_eq!(out, b"TWO", "{begin:?}");
            // and the next one has a time of its own
            s.feed(b"\x1bPq", &mut out);
            s.at(s6 + std::time::Duration::from_secs(4), &mut out);
            s.feed(b"X", &mut out);
            s.at(s6 + std::time::Duration::from_secs(5), &mut out);
            s.feed(b"Y", &mut out);
            assert_eq!(out, b"TWOY", "{begin:?}");
        }
    }

    /// Without a time (the reader gives one per read) a string lasts to its end.
    #[test]
    fn without_a_time_a_string_lasts_to_its_end() {
        assert_eq!(all(b"\x1bPqONE\x18TWO\x1b[1mTHREE"), b"");
        assert_eq!(all(b"\x1bPqONE\x1b\\TWO"), b"TWO");
    }

    /// The stream ends where tmux may still be inside something: the next stream into the same pane (a view started again) must not
    /// finish it. A held ESC goes; an OSC let through and not ended is ended by a CAN.
    #[test]
    fn the_end_of_a_stream_leaves_tmux_in_ground() {
        both(b"x\x1b", b"x");
        both(b"x\x1b]5", b"x\x1b]5\x18");
        both(b"x\x1b]2;tit", b"x\x1b]2;tit\x18");
        both(b"x\x1b]2;t\x07", b"x\x1b]2;t\x07");
    }

    #[test]
    fn a_clipboard_write_goes() {
        both(b"a\x1b]52;c;UExBSU41Mg==\x07b", b"ab");
        both(b"a\x1b]52;c;UExBSU41Mg==\x1b\\b", b"ab");
        // as tmux writes it to its terminal (Ms), and a query
        both(b"\x1b]52;;UExBSU41Mg==\x07\x1b]52;c;?\x07x", b"x");
    }

    /// Spellings tmux reads as OSC 52 (measured end to end in tests/open.rs: they reached this server before).
    #[test]
    fn so_do_its_other_spellings() {
        for s in [
            &b"\x1b]052;c;WA==\x07"[..],
            b"\x1b]00000052;c;WA==\x07",
            b"\x1b]5\x012;c;WA==\x07",
            b"\x1b]\x1f52\x06;c;WA==\x07",
            b"\x1b]4294967348;c;WA==\x07",
            b"\x1b]52\x07",
            b"\x1b]52\x1b\\",
            b"\x1b\x1b]52;c;WA==\x07",
        ] {
            both(&[b"<", s, b">"].concat(), b"<>");
        }
    }

    #[test]
    fn every_dcs_goes_passthrough_or_not() {
        for s in [
            &b"\x1bPtmux;\x1b\x1b]52;c;UEFTUzUy\x07\x1b\\"[..],
            b"\x1bPtmux;\x1b\x1b]1337;File=:AAAA\x1b\x1b\\\x1b\\",
            b"\x1bP0tmux;x\x1b\\",
            b"\x1bP1;2!tmux;x\x1b\\",
            b"\x1bP\x01tmux;x\x1b\\",
            b"\x1bPt\x1bmux;x\x1b\\",
            b"\x1bP+q544e\x1b\\",
            b"\x1bP0;1q#0;2;0;0;0#0!10~\x1b\\",
        ] {
            both(&[b"<", s, b">"].concat(), b"<>");
        }
        // before its final byte CAN ends it, and what follows is looked at again
        both(b"\x1bP1\x18x\x1b]52;c;WA==\x07y", b"xy");
    }

    /// An APC, a PM, an SOS and screen's rename string go, each to its end as tmux 3.8a reads it (input.c: ESC, CAN or SUB; a BEL is
    /// skipped inside): 3.8a makes an APC the pane's title (a kitty graphics query printed in a view became its tab's title, measured), and
    /// a tmux that draws kitty pictures would draw another machine's here from it.
    #[test]
    fn every_string_goes_apc_pm_sos_rename() {
        for s in [
            &b"\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\"[..],
            b"\x1b_title\x07still\x1b\\",
            b"\x1b^private\x1b\\",
            b"\x1bXstart\x1b\\",
            b"\x1bkname\x1b\\",
            b"\x1b\x1b_G\x1b\\",
        ] {
            both(&[b"<", s, b">"].concat(), b"<>");
        }
        // CAN and SUB end one, and an ESC begins what follows, which is looked at again
        both(b"\x1b_a\x18x\x1b^b\x1ay", b"xy");
        both(b"\x1b_a\x1b]52;c;WA==\x07y", b"y");
        both(b"\x1b_a\x1b[31mred", b"\x1b[31mred");
        // an OSC let through and ended by one is ended here by a CAN
        both(b"\x1b]2;t\x1b_Gq\x1b\\x", b"\x1b]2;t\x18x");
    }

    #[test]
    fn other_sequences_stay() {
        for s in [
            &b"\x1b]2;title\x1b\\"[..],
            b"\x1b]8;;https://example.org\x07link\x1b]8;;\x07",
            b"\x1b]5;x\x07",
            b"\x1b]525;x\x07",
            b"\x1b]53;x\x07",
            b"\x1b];52;x\x07",
            b"\x1b]5a2;x\x07",
            // 52 and then neither ; nor the end: tmux ignores it (input.c of 3.7b and 3.8: `if (*p != ';' && *p != '\\0') return;`)
            b"\x1b]52a;c;WA==\x07",
            b"\x1b]10;?\x1b\\",
            b"\x1b[31mred\x1b[0m\x1b[?2026h",
            b"\x1b(B\x1b=\x1b7\x1b8",
            "plain ✓ text \u{9c}\u{9d}\n".as_bytes(),
        ] {
            both(s, s);
        }
        // a doubled ESC is one to tmux
        both(b"\x1b\x1b[A", b"\x1b[A");
    }

    /// An OSC let through, ended by a sequence that goes: it is ended here too, by a CAN.
    #[test]
    fn what_ended_an_osc_let_through_still_ends_it() {
        both(b"\x1b]\x1bP\x1852", b"\x1b]\x1852");
        both(b"\x1b]2;t\x1b]52;c;WA==\x07x", b"\x1b]2;t\x18x");
        // at the end of the stream too (audit round 2)
        both(b"\x1b]2;A\x1b]52", b"\x1b]2;A\x18");
        // and nothing is added where none was open
        both(b"x\x1bPq\x1b\\y", b"xy");
        both(b"\x1b]2;t\x07\x1bPq\x1b\\y", b"\x1b]2;t\x07y");
    }

    #[test]
    fn a_new_sequence_ends_one_without_its_end() {
        both(b"\x1b]52;c;AAAA\x1b[31mred", b"\x1b[31mred");
        both(b"\x1b]52;c;AAAA\x18after", b"after");
        both(b"\x1b]52;c;AAAA\x1b]52;c;BBBB\x07after", b"after");
    }

    #[test]
    fn what_was_held_at_the_end_goes_out() {
        both(b"x\x1b]52", b"x");
        both(b"x\x1bPtm", b"x");
        both(b"x\x1b_Gq", b"x");
    }

    #[test]
    fn a_long_number_is_dropped() {
        let long = [&b"<\x1b]"[..], &[b'1'; 300], b";x\x07>"].concat();
        both(&long, b"<>");
    }

    /// Whatever comes in, what goes out has nothing tmux would take as a DCS or an OSC 52, and where the reads split it changes nothing: random
    /// text of the pieces that matter, fed whole and in random reads, read by `forbidden`.
    #[test]
    fn nothing_gets_through_and_the_pieces_do_not_matter() {
        // pieces, not bytes: a spelling like ESC ] 5 \x01 2 ; is six bytes, which random bytes all but never make
        const PIECES: &[&[u8]] = &[
            b"\x1b",
            b"\x1b]",
            b"\x1bP",
            b"]",
            b"P",
            b"52",
            b"5",
            b"2",
            b"0",
            b";",
            b"tmux;",
            b"t",
            b"mux;",
            b"\x01",
            b"\x1f",
            b"\x07",
            b"\x18",
            b"\x1a",
            b"\\",
            b"a",
            b"4294967348",
            b"!",
            b"\x1b_",
            b"\x80",
            b"\x0a",
            b"_",
            b"^",
            b"X",
            b"k",
        ];
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        // and the oracle can fail
        assert_eq!(forbidden(b"x\x1b]0\x0152;c;x\x07"), Some("an OSC 52"));
        assert_eq!(forbidden(b"\x1b\x1bP"), Some("a DCS"));
        assert_eq!(forbidden(b"x\x1b\x1b_G"), Some("a string"));
        assert_eq!(forbidden(b"\x1b(B_k"), None);
        assert_eq!(forbidden(b"\x1b\x01_x"), Some("a string"));
        assert_eq!(forbidden(b"\x1b\x0a]52;c;x\x07"), Some("an OSC 52"));
        assert_eq!(forbidden(b"\x1b\x80P"), Some("a DCS"));
        assert_eq!(forbidden(b"\x1b\x18P"), None);
        assert_eq!(forbidden(b"\x1b]525;x\x07\x1b]53\x07"), None);
        let t0 = std::time::Instant::now();
        for _ in 0..50_000 {
            let len = (next() % 12) as usize;
            let text: Vec<u8> = (0..len)
                .flat_map(|_| {
                    PIECES[(next() % PIECES.len() as u64) as usize]
                        .iter()
                        .copied()
                })
                .collect();
            let whole = all(&text);
            assert_eq!(
                forbidden(&whole),
                None,
                "{:?} gave {:?}",
                String::from_utf8_lossy(&text),
                String::from_utf8_lossy(&whole)
            );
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
            // and with time between the reads: a string may end by the clock anywhere. The oracle reads the output as one stream with
            // no timer, as a tmux whose own timer has not fired yet (it starts a little after ours)
            let mut s = Strip::new();
            let mut out = Vec::new();
            let mut now = t0;
            let mut at = 0;
            while at < text.len() {
                if next() % 2 == 0 {
                    now += std::time::Duration::from_secs(5);
                }
                s.at(now, &mut out);
                let n = 1 + (next() % 4) as usize;
                let end = (at + n).min(text.len());
                s.feed(&text[at..end], &mut out);
                at = end;
            }
            s.finish(&mut out);
            assert_eq!(
                forbidden(&out),
                None,
                "timed: {:?} gave {:?}",
                String::from_utf8_lossy(&text),
                String::from_utf8_lossy(&out)
            );
        }
    }
}
