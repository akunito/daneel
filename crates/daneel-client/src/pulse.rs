//! Board 24's state pulse: a tab whose state just became done, asks or error is tinted with that state's colour for a moment. With the frame
//! cost (a redraw ≈ 6–7 ms at 30 tabs) the coordinator's fallback (c): one tint and back, not three pulses. Three tabs at most at once, never
//! one that a client shows (it is seen already), each at most once in 10 s, and nothing for what was so when the service started. Pure: the
//! service gives it this machine's windows and pushes what it renders as DANEEL_PULSE, ` @12:d @7:a `, which the resting tab's paper reads.

/// How long a tab stays tinted.
pub const ON_MS: u64 = 300;
/// A tab pulses at most once in this long.
const AGAIN_MS: u64 = 10_000;
/// Tabs tinted at once, at most.
const AT_ONCE: usize = 3;

/// What a window shows, the most urgent of its panes: asks before error before done; `None` for anything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Done,
    Error,
    Asks,
}

impl Kind {
    fn code(self) -> char {
        match self {
            Kind::Done => 'd',
            Kind::Error => 'e',
            Kind::Asks => 'a',
        }
    }
}

/// A window of this machine's tmux: its id (without @), what it shows, and whether a client looks at it.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub id: u32,
    pub kind: Option<Kind>,
    pub shown: bool,
}

#[derive(Debug, Default)]
pub struct Pulses {
    /// What each window showed last time; `None` before the first look.
    was: Option<Vec<(u32, Option<Kind>)>>,
    /// When each window last pulsed.
    last: Vec<(u32, u64)>,
    /// Tinted now: the window, its kind, until when.
    on: Vec<(u32, Kind, u64)>,
}

impl Pulses {
    /// The tints whose time is over end. True when one did.
    pub fn expire(&mut self, now: u64) -> bool {
        let before = self.on.len();
        self.on.retain(|&(_, _, until)| now < until);
        self.on.len() != before
    }

    /// This machine's windows as they are now. True when what is tinted changed.
    pub fn see(&mut self, now: u64, windows: &[Window]) -> bool {
        let mut changed = self.expire(now);
        if let Some(was) = &self.was {
            for w in windows {
                let Some(kind) = w.kind else { continue };
                let prev = was.iter().find(|(id, _)| *id == w.id).and_then(|(_, k)| *k);
                let recent = self
                    .last
                    .iter()
                    .any(|&(id, at)| id == w.id && now.saturating_sub(at) < AGAIN_MS);
                if prev == Some(kind) || w.shown || recent || self.on.len() >= AT_ONCE {
                    continue;
                }
                self.on.retain(|&(id, _, _)| id != w.id);
                self.on.push((w.id, kind, now + ON_MS));
                self.last.retain(|&(id, _)| id != w.id);
                self.last.push((w.id, now));
                changed = true;
            }
        }
        self.last
            .retain(|&(_, at)| now.saturating_sub(at) < AGAIN_MS);
        self.was = Some(windows.iter().map(|w| (w.id, w.kind)).collect());
        changed
    }

    /// DANEEL_PULSE: ` @ID:K ` each, blanks around, for `#{m:* #{window_id}:K *,…}`; empty when none is tinted.
    pub fn render(&self) -> String {
        if self.on.is_empty() {
            return String::new();
        }
        let mut out = String::from(" ");
        for &(id, kind, _) in &self.on {
            out.push('@');
            out.push_str(&id.to_string());
            out.push(':');
            out.push(kind.code());
            out.push(' ');
        }
        out
    }

    /// When a tint ends.
    pub fn deadline(&self) -> Option<u64> {
        self.on.iter().map(|&(_, _, until)| until).min()
    }
}

/// A window's kind from its panes' states, as daneel-core reads them.
pub fn kind_of(state: Option<daneel_core::state::AgentState>) -> Option<Kind> {
    use daneel_core::state::AgentState;
    match state? {
        AgentState::Done => Some(Kind::Done),
        AgentState::Error => Some(Kind::Error),
        AgentState::Blocked(_) => Some(Kind::Asks),
        AgentState::Idle | AgentState::Working => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(id: u32, kind: Option<Kind>, shown: bool) -> Window {
        Window { id, kind, shown }
    }

    #[test]
    fn what_was_so_at_the_start_does_not_pulse() {
        let mut p = Pulses::default();
        assert!(!p.see(0, &[w(1, Some(Kind::Done), false)]));
        assert_eq!(p.render(), "");
    }

    #[test]
    fn a_tab_that_becomes_done_is_tinted_for_a_moment() {
        let mut p = Pulses::default();
        p.see(0, &[w(1, None, false), w(2, None, false)]);
        assert!(p.see(
            100,
            &[w(1, Some(Kind::Done), false), w(2, Some(Kind::Asks), false)]
        ));
        assert_eq!(p.render(), " @1:d @2:a ");
        assert_eq!(p.deadline(), Some(400));
        assert!(!p.see(
            399,
            &[w(1, Some(Kind::Done), false), w(2, Some(Kind::Asks), false)]
        ));
        assert!(p.see(
            400,
            &[w(1, Some(Kind::Done), false), w(2, Some(Kind::Asks), false)]
        ));
        assert_eq!(p.render(), "");
    }

    #[test]
    fn not_one_that_is_shown_nor_more_than_three_nor_twice_in_ten_seconds() {
        let mut p = Pulses::default();
        let none: Vec<Window> = (1..=5).map(|i| w(i, None, false)).collect();
        p.see(0, &none);
        let mut all: Vec<Window> = (1..=5).map(|i| w(i, Some(Kind::Error), false)).collect();
        all[0].shown = true;
        p.see(100, &all);
        assert_eq!(
            p.render(),
            " @2:e @3:e @4:e ",
            "the shown one never, three at most"
        );
        // back to idle and done again within 10 s: not again
        p.see(500, &none);
        p.see(
            600,
            &(1..=5)
                .map(|i| w(i, Some(Kind::Done), false))
                .collect::<Vec<_>>(),
        );
        assert_eq!(p.render(), " @1:d @5:d ", "those that did not pulse yet");
        p.see(1000, &none);
        p.see(
            10_200,
            &(1..=5)
                .map(|i| w(i, Some(Kind::Asks), false))
                .collect::<Vec<_>>(),
        );
        assert_eq!(p.render(), " @2:a @3:a @4:a ", "after 10 s again");
    }
}
