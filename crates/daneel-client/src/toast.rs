//! Toasts (board 23): one slot per client at the end of the hosts line, a queue behind it, a kind for each. The service keeps them and
//! pushes what each client shows as DANEEL_TOAST: `␞PID␟TEXT␞PID␟TEXT␞`, one entry per client pid, which the bar's format picks by
//! `#{client_pid}` (measured on 3.7b and 3.8a: three clients on one session each show only their own). Time is milliseconds from the caller,
//! so the rules are tested without a clock.
//! Colours here are the running theme's (what `theme::install` set from the configuration), the same theme.name the tmux configuration picks its palette by, so the pushed parts and the bar agree.

use daneel_core::theme;
use daneel_term::{columns, fits};
use std::collections::VecDeque;
use std::fmt::Write;

/// In the order they get the slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Your action failed (✗), or a host needs a person (⚠): at once, over anything, 4 s.
    Failure,
    /// A host drops or comes back (● ◐): after the shown one's first 600 ms, 1.5 s.
    Host,
    /// What you just did (◆): waits its turn, 1.5 s.
    Result,
    /// First-time help (?): waits, and anything else drops it, 3 s.
    Hint,
}

impl Kind {
    pub fn parse(word: &str) -> Option<Kind> {
        match word {
            "failure" => Some(Kind::Failure),
            "host" => Some(Kind::Host),
            "result" => Some(Kind::Result),
            "hint" => Some(Kind::Hint),
            _ => None,
        }
    }

    /// Board 23's times, as notify.toast.{failure,host,result,hint}_s give them by default.
    pub const SHOWN_MS: [u64; 4] = [4000, 1500, 1500, 3000];

    fn shown_ms(self, lengths: &[u64; 4]) -> u64 {
        lengths[self as usize]
    }

    /// A result or a hint that waited this long is old news; failures and hosts wait.
    fn drops(self) -> bool {
        matches!(self, Kind::Result | Kind::Hint)
    }
}

/// Whether it is dropped after waiting OLD_MS: results and hints, and an agent's toast (a host toast with a state's mark, ANSWER d5e (2)):
/// what asked five seconds ago is in the counts, not news (audit: a burst queued them, a hold kept them for hours).
fn drops(t: &Toast) -> bool {
    t.kind.drops() || (t.kind == Kind::Host && matches!(t.glyph, '!' | '✗'))
}

/// The glyph of a toast led by its verb (board 43: `next nothing needs you`): its subject, a short lower-case word, is drawn in the glyph's place.
pub const LEAD: char = '›';

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub kind: Kind,
    pub glyph: char,
    /// Two of the same kind and subject are one, the later text, its time from the start.
    pub subject: String,
    pub text: String,
}

/// Up at least this long before anything but a failure takes the slot.
const LEAST_MS: u64 = 600;
/// A toast that loses the slot goes back to the head if this much of it is left.
const BACK_MS: u64 = 500;
/// A result or hint that waited this long is dropped.
const OLD_MS: u64 = 5000;
/// The slot opens this long after a hold ends (after the drop flash).
const AFTER_HOLD_MS: u64 = 300;
/// Waiting, at most; a failure or a host toast waits beyond it.
const QUEUE: usize = 4;
/// Waiting, of any kind, at most: failures and hosts are merged by subject, so only a peer of the socket that makes up subjects gets here.
const MOST: usize = 16;
/// Of the hosts line, at most.
const CELLS: usize = 48;
/// Board 22 "Toast in": a reveal in three frames this far apart (ui.motion full).
pub const FRAME_MS: u64 = 16;

#[derive(Debug)]
struct Shown {
    toast: Toast,
    since: u64,
    length: u64,
}

#[derive(Debug)]
struct Waiting {
    toast: Toast,
    queued: u64,
    /// What is left of one that lost the slot; else its kind's time.
    left: Option<u64>,
}

#[derive(Debug)]
struct Slot {
    pid: u32,
    shown: Option<Shown>,
    queue: VecDeque<Waiting>,
    held: bool,
    opens: u64,
    lengths: [u64; 4],
}

#[derive(Debug)]
pub struct Toasts {
    slots: Vec<Slot>,
    /// How long each kind is shown (notify.toast.*_s), by `Kind as usize`.
    lengths: [u64; 4],
    /// Toasts for every client of the last `OLD_MS`, for a client that comes after them: the service learns its clients after the hosts
    /// have said something (a ⚠ at its start), and a client may attach just after.
    recent: VecDeque<(u64, Toast)>,
}

impl Default for Toasts {
    fn default() -> Toasts {
        Toasts::with(Kind::SHOWN_MS)
    }
}

impl Toasts {
    /// With these times for failure, host, result and hint, in milliseconds.
    pub fn with(lengths: [u64; 4]) -> Toasts {
        Toasts {
            slots: Vec::new(),
            lengths,
            recent: VecDeque::new(),
        }
    }

    /// A toast for one client (`Some(pid)`), or for every client there is (a host toast).
    pub fn push(&mut self, now: u64, to: Option<u32>, toast: &Toast) {
        if let Some(pid) = to
            && !self.slots.iter().any(|s| s.pid == pid)
        {
            self.slots.push(Slot::new(pid, self.lengths));
        }
        for s in self
            .slots
            .iter_mut()
            .filter(|s| to.is_none_or(|p| p == s.pid))
        {
            s.push(now, toast.clone());
        }
        if to.is_none() {
            self.recent.retain(|(t, r)| {
                now.saturating_sub(*t) < OLD_MS
                    && !(r.kind == toast.kind && r.subject == toast.subject)
            });
            if self.recent.len() >= QUEUE {
                self.recent.pop_front();
            }
            self.recent.push_back((now, toast.clone()));
        }
    }

    /// The clients there are, each with whether its slot is held (a drag, a rename, the away line); what has run out goes, what waits
    /// takes the slot. True when what is shown changed.
    pub fn tick(&mut self, now: u64, clients: &[(u32, bool)]) -> bool {
        let before = self.render(now, false);
        self.slots
            .retain(|s| clients.iter().any(|(p, _)| *p == s.pid));
        self.recent.retain(|(t, _)| now.saturating_sub(*t) < OLD_MS);
        for &(pid, held) in clients {
            match self.slots.iter_mut().find(|s| s.pid == pid) {
                Some(s) => s.tick(now, held),
                None => {
                    let mut s = Slot::new(pid, self.lengths);
                    for (t, r) in &self.recent {
                        s.push(*t, r.clone());
                    }
                    s.tick(now, held);
                    self.slots.push(s);
                }
            }
        }
        self.render(now, false) != before
    }

    /// A right click on it (board 23): that client's shown toast goes, what waits stays. True when there was one.
    pub fn dismiss(&mut self, pid: u32) -> bool {
        self.slots
            .iter_mut()
            .find(|s| s.pid == pid)
            .is_some_and(|s| s.shown.take().is_some())
    }

    /// Whether anything is shown or waits.
    pub fn pending(&self) -> bool {
        self.slots
            .iter()
            .any(|s| s.shown.is_some() || !s.queue.is_empty())
    }

    /// When something next changes by itself: a toast runs out, a held one may open, an old one is dropped, the next frame of a reveal.
    pub fn deadline(&self, now: u64, reveal: bool) -> Option<u64> {
        let mut next: Option<u64> = None;
        let mut at = |t: u64| next = Some(next.map_or(t, |n| n.min(t)));
        for s in &self.slots {
            if let Some(sh) = &s.shown {
                at(sh.since + sh.length);
                // `now` may be before `since`: the socket adds a toast between the service's reading of the time and this (it was an
                // underflow, which killed the bar's thread, and with panic = abort would end the service)
                if reveal && now < sh.since + 3 * FRAME_MS {
                    at(sh.since + now.saturating_sub(sh.since) / FRAME_MS * FRAME_MS + FRAME_MS);
                }
                if let Some(w) = s.queue.front()
                    && w.toast.kind <= Kind::Host
                    && sh.toast.kind > w.toast.kind
                {
                    at(sh.since + LEAST_MS);
                }
            }
            if s.opens > now {
                at(s.opens);
            }
            for w in &s.queue {
                if drops(&w.toast) {
                    at(w.queued + OLD_MS);
                }
            }
        }
        next
    }

    /// DANEEL_TOAST: each client's shown toast, drawn; empty when none is. `reveal`: ui.motion full, the first 48 ms show part of it.
    pub fn render(&self, now: u64, reveal: bool) -> String {
        let mut out = String::new();
        for s in &self.slots {
            let Some(sh) = &s.shown else { continue };
            if out.is_empty() {
                out.push('␞');
            }
            let frame = if reveal {
                (now.saturating_sub(sh.since) / FRAME_MS).min(3)
            } else {
                3
            };
            let _ = write!(out, "{}␟{}␞", s.pid, drawn(&sh.toast, frame));
        }
        out
    }
}

impl Slot {
    fn new(pid: u32, lengths: [u64; 4]) -> Slot {
        Slot {
            pid,
            shown: None,
            queue: VecDeque::new(),
            held: false,
            opens: 0,
            lengths,
        }
    }

    fn push(&mut self, now: u64, toast: Toast) {
        let same = |t: &Toast| t.kind == toast.kind && t.subject == toast.subject;
        if let Some(sh) = self.shown.as_mut().filter(|sh| same(&sh.toast)) {
            sh.toast = toast;
            sh.since = now;
            sh.length = sh.toast.kind.shown_ms(&self.lengths);
            return;
        }
        if let Some(w) = self.queue.iter_mut().find(|w| same(&w.toast)) {
            w.toast = toast;
            w.queued = now;
            w.left = None;
            return;
        }
        if toast.kind != Kind::Hint {
            self.queue.retain(|w| w.toast.kind != Kind::Hint);
        }
        let at = self
            .queue
            .iter()
            .position(|w| w.toast.kind > toast.kind)
            .unwrap_or(self.queue.len());
        self.queue.insert(
            at,
            Waiting {
                toast,
                queued: now,
                left: None,
            },
        );
        while self.queue.len() > QUEUE {
            let oldest = (0..self.queue.len())
                .filter(|&i| drops(&self.queue[i].toast))
                .min_by_key(|&i| self.queue[i].queued);
            match oldest {
                Some(i) => {
                    self.queue.remove(i);
                }
                None => break,
            }
        }
        // by priority: the lowest go
        self.queue.truncate(MOST);
    }

    fn tick(&mut self, now: u64, held: bool) {
        self.queue
            .retain(|w| !drops(&w.toast) || now.saturating_sub(w.queued) < OLD_MS);
        if held {
            if let Some(sh) = self.shown.take() {
                self.back(sh, now);
            }
            self.held = true;
            return;
        }
        if self.held {
            self.held = false;
            self.opens = now + AFTER_HOLD_MS;
        }
        if now < self.opens {
            return;
        }
        if let Some(sh) = &self.shown
            && now >= sh.since + sh.length
        {
            self.shown = None;
        }
        if let (Some(sh), Some(w)) = (&self.shown, self.queue.front()) {
            let takes = match w.toast.kind {
                Kind::Failure => sh.toast.kind != Kind::Failure,
                // board 23: higher first, oldest first within one; a host never takes the slot from another host
                Kind::Host => sh.toast.kind > Kind::Host && now >= sh.since + LEAST_MS,
                Kind::Result | Kind::Hint => false,
            };
            if takes && let Some(sh) = self.shown.take() {
                let next = self.queue.pop_front();
                self.back(sh, now);
                if let Some(w) = next {
                    self.queue.push_front(w);
                }
            }
        }
        if self.shown.is_none()
            && let Some(w) = self.queue.pop_front()
        {
            self.shown = Some(Shown {
                length: w
                    .left
                    .unwrap_or_else(|| w.toast.kind.shown_ms(&self.lengths)),
                toast: w.toast,
                since: now,
            });
        }
    }

    /// One that lost the slot: back to the head of the queue if enough of it is left.
    fn back(&mut self, sh: Shown, now: u64) {
        let left = (sh.since + sh.length).saturating_sub(now);
        if left >= BACK_MS {
            self.queue.push_front(Waiting {
                toast: sh.toast,
                queued: now,
                left: Some(left),
            });
        }
    }
}

/// A toast as the hosts line shows it: its glyph and text on its paper, at most `CELLS` cells, the text cut with `…`. `frame` 0 to 3 of a
/// reveal: 0 the glyph alone, 3 all of it. What tmux would read as a format or the entry's separators is taken out or doubled.
fn drawn(t: &Toast, frame: u64) -> String {
    let clean: String = t
        .text
        .chars()
        .filter(|c| !c.is_control() && *c != '␟' && *c != '␞')
        .collect();
    let lead = (t.glyph == LEAD)
        .then_some(t.subject.as_str())
        .filter(|s| (1..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase()));
    if let Some(lead) = lead {
        return led(lead, &clean, frame);
    }
    let glyph = if t.glyph == LEAD {
        match t.kind {
            Kind::Failure => '✗',
            Kind::Host => '●',
            Kind::Result => '◆',
            Kind::Hint => '?',
        }
    } else {
        t.glyph
    };
    let glyph = theme::glyph_char(glyph);
    let (end, cut) = fits(&clean, CELLS - 3);
    let mut text = clean[..end].to_owned();
    if cut {
        text.push('…');
    }
    if frame < 3 {
        let n = text.chars().count();
        let keep = (n * frame as usize).div_ceil(3);
        text = text.chars().take(keep).collect();
    }
    let paper = if t.kind == Kind::Failure {
        theme::toast_failure()
    } else {
        theme::title()
    };
    let ink = match t.kind {
        Kind::Failure => theme::error(),
        // an agent's toast (ANSWER d5e (2)) is a host toast with the mark of its state, in that state's colour
        Kind::Host if t.glyph == '!' => theme::asks(),
        Kind::Host if t.glyph == '✗' => theme::error(),
        Kind::Host => theme::host(),
        Kind::Result => theme::ui(),
        Kind::Hint => theme::dim(),
    };
    let text = text.replace('#', "##");
    debug_assert!(columns(&clean[..end]) <= CELLS - 3);
    format!(
        "#[fg=#{ink:06x},bg=#{paper:06x}] {glyph} #[fg=#{:06x}]{text} #[default]",
        theme::text()
    )
}

/// Board 43's `next nothing needs you · 2 working`: the verb bold in the glyph's place, the text, its details (after the first ` · `) dim. The
/// details that do not fit go whole, from the last.
fn led(lead: &str, clean: &str, frame: u64) -> String {
    let room = CELLS - 3 - (lead.len() - 1);
    let mut parts = clean.split(" · ");
    let main = parts.next().unwrap_or_default();
    let (end, cut) = fits(main, room);
    let mut shown = main[..end].to_owned();
    if cut {
        shown.push('…');
    }
    let main_chars = shown.chars().count();
    if !cut {
        for p in parts {
            if columns(&shown) + 3 + columns(p) > room {
                break;
            }
            shown.push_str(" · ");
            shown.push_str(p);
        }
    }
    let n = shown.chars().count();
    let keep = if frame < 3 {
        (n * frame as usize).div_ceil(3)
    } else {
        n
    };
    let head: String = shown.chars().take(keep.min(main_chars)).collect();
    // after the main text, its blank, then the details
    let rest: String = shown.chars().take(keep).skip(main_chars + 1).collect();
    let mut out = format!(
        "#[bg=#{:06x}] #[fg=#{:06x},bold]{lead}#[nobold] #[fg=#{:06x}]{}",
        theme::title(),
        theme::ui(),
        theme::text(),
        head.replace('#', "##")
    );
    if !rest.is_empty() {
        let _ = write!(
            out,
            " #[fg=#{:06x}]{}",
            theme::dim(),
            rest.replace('#', "##")
        );
    }
    out.push_str(" #[default]");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An agent's toast that waited OLD_MS goes; a host's waits on.
    #[test]
    fn an_agent_toast_is_not_kept() {
        // a failure of 6 s in front: both wait longer than OLD_MS
        let mut q = Toasts::with([6000, 1500, 1500, 3000]);
        let t = |kind, glyph: char, subject: &str| Toast {
            kind,
            glyph,
            subject: subject.into(),
            text: subject.into(),
        };
        q.tick(0, &[(1, false)]);
        q.push(0, Some(1), &t(Kind::Failure, '✗', "failed"));
        q.push(0, Some(1), &t(Kind::Host, '!', "asks"));
        q.push(0, Some(1), &t(Kind::Host, '●', "back"));
        for now in (0..=6100).step_by(100) {
            q.tick(now, &[(1, false)]);
        }
        let r = q.render(6100, false);
        assert!(r.contains("back") && !r.contains("asks"), "{r}");
    }

    /// An agent's toast has its state's colour; a host's keeps the host colour.
    #[test]
    fn an_agent_toast_has_its_state_colour() {
        let t = |glyph| Toast {
            kind: Kind::Host,
            glyph,
            subject: "s".into(),
            text: "t".into(),
        };
        assert!(drawn(&t('!'), 3).starts_with(&format!("#[fg=#{:06x},", theme::ASKS)));
        assert!(drawn(&t('✗'), 3).starts_with(&format!("#[fg=#{:06x},", theme::ERROR)));
        assert!(drawn(&t('●'), 3).starts_with(&format!("#[fg=#{:06x},", theme::HOST)));
    }

    fn toast(kind: Kind, subject: &str, text: &str) -> Toast {
        let glyph = match kind {
            Kind::Failure => '✗',
            Kind::Host => '●',
            Kind::Result => '◆',
            Kind::Hint => '?',
        };
        Toast {
            kind,
            glyph,
            subject: subject.to_owned(),
            text: text.to_owned(),
        }
    }

    /// What each client shows, the styles taken out: `pid:text` for each.
    fn shown(t: &Toasts, now: u64) -> Vec<String> {
        let r = t.render(now, false);
        r.split('␞')
            .filter(|e| !e.is_empty())
            .map(|e| {
                let (pid, text) = e.split_once('␟').expect("pid␟text");
                let mut plain = String::new();
                let mut rest = text;
                while let Some((before, after)) = rest.split_once("#[") {
                    plain.push_str(before);
                    rest = after.split_once(']').expect("closed").1;
                }
                plain.push_str(rest);
                format!("{pid}:{}", plain.trim())
            })
            .collect()
    }

    const A: u32 = 11;
    const B: u32 = 22;
    const BOTH: [(u32, bool); 2] = [(A, false), (B, false)];

    #[test]
    fn a_result_goes_to_the_client_that_acted_and_a_host_to_all() {
        let mut t = Toasts::default();
        t.tick(0, &BOTH);
        t.push(0, Some(A), &toast(Kind::Result, "seen", "2 web · seen"));
        assert!(t.tick(0, &BOTH));
        assert_eq!(shown(&t, 0), ["11:◆ 2 web · seen"]);
        t.push(
            700,
            None,
            &toast(Kind::Host, "server", "server back online"),
        );
        t.tick(700, &BOTH);
        assert_eq!(
            shown(&t, 700),
            ["11:● server back online", "22:● server back online"]
        );
        // a client that left takes its queue with it
        t.tick(800, &[(B, false)]);
        assert_eq!(shown(&t, 800), ["22:● server back online"]);
    }

    #[test]
    fn each_kind_its_time() {
        for (kind, ms) in [
            (Kind::Failure, 4000),
            (Kind::Host, 1500),
            (Kind::Result, 1500),
            (Kind::Hint, 3000),
        ] {
            let mut t = Toasts::default();
            t.push(0, Some(A), &toast(kind, "x", "x"));
            t.tick(0, &BOTH);
            t.tick(ms - 1, &BOTH);
            assert_eq!(shown(&t, ms - 1).len(), 1, "{kind:?} at {}", ms - 1);
            t.tick(ms, &BOTH);
            assert!(shown(&t, ms).is_empty(), "{kind:?} at {ms}");
            assert_eq!(t.deadline(ms, false), None, "nothing at rest");
        }
    }

    #[test]
    fn a_failure_takes_the_slot_at_once_and_the_other_comes_back() {
        let mut t = Toasts::default();
        t.push(0, Some(A), &toast(Kind::Result, "seen", "web · seen"));
        t.tick(0, &BOTH);
        t.push(100, Some(A), &toast(Kind::Failure, "move", "move refused"));
        t.tick(100, &BOTH);
        assert_eq!(shown(&t, 100), ["11:✗ move refused"]);
        // 1400 ms of the result were left: it comes back with them
        t.tick(4100, &BOTH);
        assert_eq!(shown(&t, 4100), ["11:◆ web · seen"]);
        t.tick(5499, &BOTH);
        assert_eq!(shown(&t, 5499).len(), 1);
        t.tick(5500, &BOTH);
        assert!(shown(&t, 5500).is_empty());
    }

    #[test]
    fn one_that_had_less_than_half_a_second_left_does_not_come_back() {
        let mut t = Toasts::default();
        t.push(0, Some(A), &toast(Kind::Result, "seen", "web · seen"));
        t.tick(0, &BOTH);
        t.push(1001, Some(A), &toast(Kind::Failure, "move", "move refused"));
        t.tick(1001, &BOTH);
        t.tick(5001, &BOTH);
        assert!(shown(&t, 5001).is_empty(), "499 ms left");
        let mut t = Toasts::default();
        t.push(0, Some(A), &toast(Kind::Result, "seen", "web · seen"));
        t.tick(0, &BOTH);
        t.push(1000, Some(A), &toast(Kind::Failure, "move", "move refused"));
        t.tick(1000, &BOTH);
        t.tick(5000, &BOTH);
        assert_eq!(shown(&t, 5000), ["11:◆ web · seen"], "500 ms left");
    }

    #[test]
    fn a_host_toast_waits_out_the_first_600_ms_and_a_result_its_turn() {
        let mut t = Toasts::default();
        t.push(0, Some(A), &toast(Kind::Result, "seen", "web · seen"));
        t.push(
            0,
            Some(A),
            &toast(Kind::Result, "snooze", "api · snoozed 15 m"),
        );
        t.tick(0, &BOTH);
        t.push(
            100,
            None,
            &toast(Kind::Host, "server", "server lost · retrying"),
        );
        t.tick(599, &BOTH);
        assert_eq!(
            shown(&t, 599),
            ["11:◆ web · seen", "22:● server lost · retrying"]
        );
        assert_eq!(t.deadline(100, false), Some(600));
        t.tick(600, &BOTH);
        assert_eq!(shown(&t, 600)[0], "11:● server lost · retrying");
        // then the one it replaced (900 ms left), then the result that waited
        t.tick(2100, &BOTH);
        assert_eq!(shown(&t, 2100)[0], "11:◆ web · seen");
        t.tick(3000, &BOTH);
        assert_eq!(shown(&t, 3000)[0], "11:◆ api · snoozed 15 m");
    }

    #[test]
    fn the_same_kind_and_subject_is_one_toast_and_its_time_starts_again() {
        let mut t = Toasts::default();
        t.push(0, Some(A), &toast(Kind::Result, "seen", "2 web · seen"));
        t.tick(0, &BOTH);
        t.push(1000, Some(A), &toast(Kind::Result, "seen", "3 tabs · seen"));
        t.tick(1000, &BOTH);
        assert_eq!(shown(&t, 1000), ["11:◆ 3 tabs · seen"]);
        t.tick(2499, &BOTH);
        assert_eq!(shown(&t, 2499).len(), 1);
    }

    /// Audit D3 M1: three hosts drop at once; each is shown its whole time, in order, none takes the slot from another.
    #[test]
    fn hosts_take_turns_and_never_the_slot_from_each_other() {
        let mut t = Toasts::default();
        t.tick(0, &BOTH);
        for h in ["a", "b", "c"] {
            t.push(0, None, &toast(Kind::Host, h, &format!("{h} lost")));
        }
        let mut seen = Vec::new();
        for now in (0..5000).step_by(50) {
            t.tick(now, &BOTH);
            let s = shown(&t, now);
            if seen.last() != Some(&s) {
                seen.push(s);
            }
        }
        let a: Vec<String> = seen
            .iter()
            .map(|s| s.first().cloned().unwrap_or_default())
            .collect();
        assert_eq!(
            a,
            ["11:● a lost", "11:● b lost", "11:● c lost", ""],
            "{seen:?}"
        );
    }

    /// Audit D3 L2: what the hosts said before the service knew its clients, or just before a client came, still reaches it.
    #[test]
    fn a_client_that_comes_after_hears_the_last_hosts() {
        let mut t = Toasts::default();
        t.push(0, None, &toast(Kind::Failure, "host-b", "host-b · auth"));
        t.push(10, None, &toast(Kind::Host, "host-c", "host-c lost"));
        t.push(20, None, &toast(Kind::Host, "host-c", "host-c back"));
        t.tick(100, &BOTH);
        assert_eq!(shown(&t, 100), ["11:✗ host-b · auth", "22:✗ host-b · auth"]);
        t.tick(4100, &BOTH);
        assert_eq!(
            shown(&t, 4100),
            ["11:● host-c back", "22:● host-c back"],
            "merged: the newer only"
        );
        // after 5 s a new client hears nothing old
        t.tick(6000, &[(A, false), (B, false), (33, false)]);
        assert!(!t.render(6000, false).contains("33␟"));
    }

    /// notify.toast.*_s: each kind its own time.
    #[test]
    fn the_times_are_the_settings() {
        let mut t = Toasts::with([200, 300, 400, 500]);
        t.tick(0, &BOTH);
        t.push(0, Some(A), &toast(Kind::Result, "seen", "seen"));
        t.tick(0, &BOTH);
        t.tick(399, &BOTH);
        assert_eq!(shown(&t, 399), ["11:◆ seen"]);
        t.tick(400, &BOTH);
        assert!(shown(&t, 400).is_empty());
        t.push(400, Some(A), &toast(Kind::Failure, "f", "failed"));
        t.tick(400, &BOTH);
        t.tick(599, &BOTH);
        assert_eq!(shown(&t, 599), ["11:✗ failed"]);
        t.tick(600, &BOTH);
        assert!(shown(&t, 600).is_empty());
    }

    /// One shown while its slot becomes held goes back to the head with what is left, and comes again 300 ms after the hold.
    #[test]
    fn a_hold_gives_the_shown_one_back() {
        let mut t = Toasts::default();
        t.tick(0, &BOTH);
        t.push(0, Some(A), &toast(Kind::Result, "seen", "seen"));
        t.tick(0, &BOTH);
        t.tick(200, &[(A, true), (B, false)]);
        assert!(shown(&t, 200).is_empty());
        t.tick(400, &BOTH);
        assert!(shown(&t, 400).is_empty(), "the slot opens 300 ms after");
        t.tick(700, &BOTH);
        assert_eq!(shown(&t, 700), ["11:◆ seen"]);
        t.tick(1999, &BOTH);
        assert_eq!(shown(&t, 1999), ["11:◆ seen"], "1300 ms left of it");
        t.tick(2000, &BOTH);
        assert!(shown(&t, 2000).is_empty());
    }

    #[test]
    fn four_wait_at_most_and_old_news_goes() {
        let mut t = Toasts::default();
        t.push(0, Some(A), &toast(Kind::Failure, "f", "failed"));
        t.tick(0, &BOTH);
        for (i, s) in ["r1", "r2", "r3", "r4", "r5"].iter().enumerate() {
            t.push(i as u64, Some(A), &toast(Kind::Result, s, s));
        }
        let slot = &t.slots[0];
        let waiting: Vec<_> = slot
            .queue
            .iter()
            .map(|w| w.toast.subject.as_str())
            .collect();
        assert_eq!(waiting, ["r2", "r3", "r4", "r5"], "the oldest result went");
        // failures and hosts wait beyond four
        for s in ["h1", "h2", "h3", "h4", "h5", "h6"] {
            t.push(10, Some(A), &toast(Kind::Host, s, s));
        }
        assert_eq!(
            t.slots[0]
                .queue
                .iter()
                .filter(|w| w.toast.kind == Kind::Host)
                .count(),
            6
        );
        // but never without end: a peer that makes up subjects
        for i in 0..40 {
            t.push(20, Some(A), &toast(Kind::Failure, &format!("x{i}"), "x"));
        }
        assert_eq!(t.slots[0].queue.len(), MOST);
        assert!(
            t.slots[0]
                .queue
                .iter()
                .all(|w| w.toast.kind == Kind::Failure)
        );
        // results that waited 5 s are dropped; the hosts are not
        t.tick(5004, &BOTH);
        assert!(
            t.slots[0]
                .queue
                .iter()
                .all(|w| w.toast.kind == Kind::Host || w.queued + OLD_MS > 5004)
        );
    }

    #[test]
    fn a_hint_waits_and_anything_else_drops_it() {
        let mut t = Toasts::default();
        t.push(0, Some(A), &toast(Kind::Result, "seen", "seen"));
        t.push(0, Some(A), &toast(Kind::Hint, "keys", "the counts' key"));
        t.tick(0, &BOTH);
        t.push(100, Some(A), &toast(Kind::Result, "snooze", "snoozed"));
        assert!(t.slots[0].queue.iter().all(|w| w.toast.kind != Kind::Hint));
    }

    #[test]
    fn a_held_slot_shows_nothing_and_opens_300_ms_after() {
        let mut t = Toasts::default();
        // the service knows its clients before a toast comes
        t.tick(0, &[(A, true), (B, false)]);
        t.push(0, None, &toast(Kind::Host, "server", "server back online"));
        t.tick(0, &[(A, true), (B, false)]);
        assert_eq!(shown(&t, 0), ["22:● server back online"]);
        t.tick(1000, &[(A, false), (B, false)]);
        assert_eq!(
            shown(&t, 1000),
            ["22:● server back online"],
            "A opens at 1300"
        );
        t.tick(1300, &[(A, false), (B, false)]);
        assert_eq!(shown(&t, 1300)[0], "11:● server back online");
    }

    /// Board 43: a toast led by its verb (`next`, `back`) in place of the glyph, bold UI; the text, then its details dim; a detail that does not fit
    /// goes whole, never cut in a word. A subject that is not a short lower-case word is no lead: the glyph of its kind instead.
    #[test]
    fn a_toast_led_by_its_verb() {
        let led = |subject: &str, text: &str| Toast {
            kind: Kind::Result,
            glyph: LEAD,
            subject: subject.to_owned(),
            text: text.to_owned(),
        };
        let mut t = Toasts::default();
        t.tick(0, &BOTH);
        t.push(
            0,
            Some(A),
            &led("next", "nothing needs you · 2 working · 1 snoozed"),
        );
        t.tick(0, &BOTH);
        assert_eq!(
            shown(&t, 0),
            ["11:next nothing needs you · 2 working · 1 snoozed"]
        );
        let r = t.render(0, false);
        assert!(
            r.contains(&format!("#[fg=#{:06x},bold]next", theme::UI))
                && r.contains(&format!("#[fg=#{:06x}]· 2 working", theme::DIM)),
            "{r}"
        );
        let mut t = Toasts::default();
        t.tick(0, &BOTH);
        t.push(
            0,
            Some(A),
            &led(
                "back",
                "no place to go back to · the chain starts at the next jump",
            ),
        );
        t.tick(0, &BOTH);
        assert_eq!(shown(&t, 0), ["11:back no place to go back to"]);
        let mut t = Toasts::default();
        t.tick(0, &BOTH);
        t.push(0, Some(A), &led("#[x]", "y"));
        t.tick(0, &BOTH);
        assert_eq!(shown(&t, 0), ["11:◆ y"]);
    }

    #[test]
    fn what_the_line_gets_is_short_and_inert() {
        let mut t = Toasts::default();
        let long = "a very long name of a window #{pane_id} %H ␟ and\x1b[31m more than forty-eight cells: 中文中文";
        t.push(0, Some(A), &toast(Kind::Result, "x", long));
        t.tick(0, &BOTH);
        let r = t.render(0, false);
        let text = &shown(&t, 0)[0][3..];
        assert!(columns(text) <= CELLS, "{text}");
        assert!(text.ends_with('…'), "{text}");
        assert!(
            // a # of the text is doubled, so no format starts in it
            !r.replace("##", "").contains("#{")
                && !r.contains('\x1b')
                && r.matches('␟').count() == 1,
            "{r}"
        );
        assert!(r.contains("##{pane_id}"), "{r}");
    }

    #[test]
    fn a_right_click_takes_the_shown_one_and_the_next_comes() {
        let mut t = Toasts::default();
        t.tick(0, &BOTH);
        t.push(0, Some(A), &toast(Kind::Result, "seen", "seen"));
        t.push(0, Some(A), &toast(Kind::Result, "snooze", "snoozed"));
        t.tick(0, &BOTH);
        assert!(t.dismiss(A) && !t.dismiss(B));
        t.tick(1, &BOTH);
        assert_eq!(shown(&t, 1), ["11:◆ snoozed"]);
    }

    /// The socket adds a toast between the service's reading of the time and its next deadline: a time before the toast's start.
    #[test]
    fn a_time_before_the_toast_is_no_failure() {
        let mut t = Toasts::default();
        t.tick(0, &BOTH);
        t.push(100, Some(A), &toast(Kind::Result, "seen", "seen"));
        t.tick(100, &BOTH);
        assert_eq!(t.deadline(90, true), Some(116));
        assert!(t.render(90, true).contains('◆'));
        t.tick(90, &BOTH);
    }

    #[test]
    fn full_motion_reveals_it_in_three_frames() {
        let mut t = Toasts::default();
        t.push(0, Some(A), &toast(Kind::Result, "seen", "2 web · seen"));
        t.tick(0, &BOTH);
        let at = |ms| {
            let r = t.render(ms, true);
            let mut plain = String::new();
            let mut rest = r.split_once('␟').expect("entry").1;
            while let Some((b, a)) = rest.split_once("#[") {
                plain.push_str(b);
                rest = a.split_once(']').expect("closed").1;
            }
            plain.trim().trim_end_matches('␞').trim().to_owned()
        };
        assert_eq!(at(0), "◆");
        assert_eq!(at(16), "◆ 2 we");
        assert_eq!(at(32), "◆ 2 web ·");
        assert_eq!(at(48), "◆ 2 web · seen");
        assert_eq!(t.deadline(0, true), Some(16));
        assert_eq!(t.deadline(48, true), Some(1500));
    }
}
