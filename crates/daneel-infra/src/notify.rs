//! Board 47's rules for a notification outside tmux (the desktop's; the phone's later), as an engine that keeps what it sent: each poll
//! the service gives it what waits and the time, and it says what to show, replace or close. Nothing here sends anything.
//!
//! One notification per provider: what waits for a person, in the queue's order. It is shown once an item has waited `delay_s` (an
//! answer inside it sends nothing), replaced as items come and go, closed when none is left (seen, answered, snoozed). A host that comes
//! back after being stale does not replay what it missed: one "HOST is back" line instead. Quiet hours hold all but what they allow, and
//! the notification is shown when they end if anything still waits.

use std::collections::HashMap;

/// What an item waits for, in the queue's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Asks,
    Error,
    Done,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Asks => "asks",
            Kind::Error => "error",
            Kind::Done => "done",
        }
    }

    fn glyph(self) -> char {
        match self {
            Kind::Asks => '!',
            Kind::Error => '✗',
            Kind::Done => '✓',
        }
    }
}

/// An item of the queue, as the service sees it this poll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Stable across polls: host, server, pane (as snoozes are keyed).
    pub key: String,
    pub host: String,
    /// The window's index, as the bar shows it.
    pub window: i64,
    pub kind: Kind,
    /// A client shows its window: a done item is not sent then (board 47).
    pub watched: bool,
    pub snoozed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// notify.on: which kinds are sent.
    pub on: Vec<Kind>,
    pub delay_s: i64,
    /// notify.quiet_hours as minutes of the day, start and end; `None`: none.
    pub quiet: Option<(u16, u16)>,
    /// notify.quiet_allow: kinds that go through quiet hours.
    pub quiet_allow: Vec<Kind>,
}

/// What the service tells the engine each poll.
#[derive(Clone, Debug)]
pub struct Input<'a> {
    pub items: &'a [Item],
    /// Hosts whose last answer is stale: their items are not sent.
    pub stale: &'a [String],
    /// Seconds, any steady clock.
    pub now: i64,
    /// Minutes of the local day (the service's UTC offset applied).
    pub minute: u16,
    /// Whether this machine is where the person may be away from tmux (ANSWER d5e: a client attached and its terminal not focused, or
    /// active within notify.away_s). Withdrawals go out either way.
    pub away: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Show it, in the place of the one shown (`replace`), if any.
    Show {
        title: String,
        body: String,
        critical: bool,
    },
    Close,
}

#[derive(Default)]
pub struct Engine {
    /// When each item was first seen waiting, and for what.
    since: HashMap<String, (i64, Kind)>,
    /// What the notification shows now (keys, in its order) and the "is back" lines; empty: none is shown.
    shown: Vec<String>,
    backs: Vec<String>,
    /// Hosts stale at the last poll.
    stale: Vec<String>,
    /// Adopted after a restart: due at once, in whatever state they are found.
    adopted: Vec<String>,
}

impl Engine {
    /// What is shown now: the keys, for the service to keep across a restart (a restart adopts them instead of sending again).
    pub fn shown(&self) -> &[String] {
        &self.shown
    }

    /// After a restart: what the notification showed, so that it is not sent again.
    pub fn adopt(&mut self, shown: Vec<String>) {
        self.adopted.clone_from(&shown);
        self.shown = shown;
    }

    pub fn step(&mut self, input: &Input, s: &Settings) -> Option<Action> {
        let quiet = s.quiet.is_some_and(|(a, b)| {
            if a <= b {
                (a..b).contains(&input.minute)
            } else {
                input.minute >= a || input.minute < b
            }
        });
        // the hosts that came back since the last poll: what they hold is not replayed, it is one line
        let mut backs: Vec<String> = Vec::new();
        // what they hold is in their line, not a line of its own
        let mut backed: Vec<String> = Vec::new();
        for i in input.items.iter().filter(|i| self.adopted.contains(&i.key)) {
            self.since
                .insert(i.key.clone(), (input.now - s.delay_s, i.kind));
        }
        self.adopted.clear();
        for h in &self.stale {
            if !input.stale.contains(h) {
                let n = input
                    .items
                    .iter()
                    .filter(|i| i.host == *h && s.on.contains(&i.kind))
                    .count();
                if n > 0 {
                    backs.push(format!("{h} is back · {n} waiting"));
                }
                for i in input.items.iter().filter(|i| i.host == *h) {
                    // as if they had been sent: what is back is said once, by the line above
                    self.since
                        .insert(i.key.clone(), (input.now - s.delay_s, i.kind));
                    backed.push(i.key.clone());
                    if !self.shown.contains(&i.key) {
                        self.shown.push(i.key.clone());
                    }
                }
            }
        }
        self.stale = input.stale.to_vec();
        let eligible = |i: &Item| {
            s.on.contains(&i.kind)
                && !i.snoozed
                && !(i.kind == Kind::Done && i.watched)
                && !input.stale.contains(&i.host)
        };
        // first seen, or seen again in another state: the wait starts again
        let mut now_keys: Vec<&Item> = input.items.iter().filter(|i| eligible(i)).collect();
        self.since
            .retain(|k, (_, kind)| now_keys.iter().any(|i| i.key == *k && i.kind == *kind));
        for i in &now_keys {
            self.since
                .entry(i.key.clone())
                .or_insert((input.now, i.kind));
        }
        let due = |i: &&Item| {
            self.since
                .get(&i.key)
                .is_some_and(|(t, _)| input.now - t >= s.delay_s)
        };
        now_keys.retain(due);
        // the queue's order: asks, errors, done; the longest waiting first in each
        now_keys.sort_by_key(|i| {
            (
                i.kind,
                self.since.get(&i.key).map_or(0, |t| t.0),
                i.key.clone(),
            )
        });
        let allowed = |i: &&&Item| !quiet || s.quiet_allow.contains(&i.kind);
        let mut show: Vec<&Item> = now_keys.iter().filter(allowed).copied().collect();
        // what is shown already stays shown while it waits, also through quiet hours
        for i in &now_keys {
            if self.shown.contains(&i.key) && !show.iter().any(|x| x.key == i.key) {
                show.push(i);
            }
        }
        let keys: Vec<String> = show.iter().map(|i| i.key.clone()).collect();
        let new = keys.iter().any(|k| !self.shown.contains(k)) || !backs.is_empty();
        if keys.is_empty() && backs.is_empty() {
            if self.shown.is_empty() && self.backs.is_empty() {
                return None;
            }
            self.shown.clear();
            self.backs.clear();
            return Some(Action::Close);
        }
        // nothing new, and nothing gone: as it is
        if !new && keys.len() == self.shown.len() && keys.iter().all(|k| self.shown.contains(k)) {
            return None;
        }
        // something new is only shown where the person may be away; what went goes from it anywhere
        if new && !input.away {
            return None;
        }
        self.shown = keys;
        self.backs = backs.clone();
        let line = |i: &Item| {
            format!(
                "{} {} {} {}",
                i.kind.glyph(),
                i.host,
                i.window,
                i.kind.word()
            )
        };
        let listed: Vec<&Item> = show
            .iter()
            .filter(|i| !backed.contains(&i.key))
            .copied()
            .collect();
        let (title, body) = match (listed.as_slice(), backs.len()) {
            ([one], 0) => (
                format!("{} {} {}", one.host, one.window, one.kind.word()),
                String::new(),
            ),
            ([], 1) => (backs[0].clone(), String::new()),
            _ => {
                let n = listed.len();
                let title = if n == 0 {
                    format!("{} hosts are back", backs.len())
                } else {
                    format!("{n} need you")
                };
                let mut lines: Vec<String> = listed.iter().map(|i| line(i)).collect();
                lines.extend(backs.iter().cloned());
                (title, lines.join("\n"))
            }
        };
        Some(Action::Show {
            title,
            body,
            critical: show.iter().any(|i| i.kind == Kind::Asks),
        })
    }
}

/// notify.quiet_hours: "HH:MM-HH:MM" as minutes of the day; empty: none.
pub fn quiet_hours(text: &str) -> Result<Option<(u16, u16)>, &'static str> {
    if text.is_empty() {
        return Ok(None);
    }
    const BAD: &str = "is HH:MM-HH:MM, two different times, or empty";
    let minutes = |t: &str| -> Result<u16, &'static str> {
        let (h, m) = t.split_once(':').ok_or(BAD)?;
        let (h, m): (u16, u16) = (h.parse().map_err(|_| BAD)?, m.parse().map_err(|_| BAD)?);
        if h > 23 || m > 59 || t.len() != 5 {
            return Err(BAD);
        }
        Ok(h * 60 + m)
    };
    let (a, b) = text.split_once('-').ok_or(BAD)?;
    let (a, b) = (minutes(a)?, minutes(b)?);
    if a == b { Err(BAD) } else { Ok(Some((a, b))) }
}

/// notify-send's argv for an action (libnotify 0.8.8: -p prints the id, -r replaces one; measured); `--` before the text, the body's
/// markup escaped (what is in it comes from other machines). `replace`: the id shown, if any.
pub fn notify_send(title: &str, body: &str, critical: bool, replace: Option<u32>) -> Vec<String> {
    let mut a: Vec<String> = [
        "-a",
        "daneel",
        "-p",
        "-u",
        if critical { "critical" } else { "normal" },
    ]
    .map(str::to_owned)
    .to_vec();
    if let Some(id) = replace {
        a.push("-r".to_owned());
        a.push(id.to_string());
    }
    a.push("--".to_owned());
    a.push(title.to_owned());
    if !body.is_empty() {
        a.push(markup(body));
    }
    a
}

/// busctl's argv to close one (org.freedesktop.Notifications CloseNotification). Where there is no busctl it stays: notify-send -r with
/// an id the person already dismissed would show a new one (entry audit).
pub fn close(id: u32) -> Vec<String> {
    [
        "--user",
        "call",
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "CloseNotification",
        "u",
    ]
    .map(str::to_owned)
    .into_iter()
    .chain(std::iter::once(id.to_string()))
    .collect()
}

/// A notification body is markup for most daemons.
fn markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str, host: &str, window: i64, kind: Kind) -> Item {
        Item {
            key: key.into(),
            host: host.into(),
            window,
            kind,
            watched: false,
            snoozed: false,
        }
    }

    fn settings() -> Settings {
        Settings {
            on: vec![Kind::Asks, Kind::Error, Kind::Done],
            delay_s: 10,
            quiet: None,
            quiet_allow: Vec::new(),
        }
    }

    fn with<'a>(
        items: &'a [Item],
        stale: &'a [String],
        now: i64,
        minute: u16,
        away: bool,
    ) -> Input<'a> {
        Input {
            items,
            stale,
            now,
            minute,
            away,
        }
    }

    fn at<'a>(items: &'a [Item], now: i64) -> Input<'a> {
        Input {
            items,
            stale: &[],
            now,
            minute: 12 * 60,
            away: true,
        }
    }

    fn shown(a: Option<Action>) -> (String, String) {
        match a {
            Some(Action::Show { title, body, .. }) => (title, body),
            other => panic!("{other:?}"),
        }
    }

    /// Board 47: sent once it has waited delay_s; an answer inside it sends nothing; a second one makes "2 need you", in the queue's
    /// order; one that goes updates it; the last one gone closes it.
    #[test]
    fn recheck_group_withdraw() {
        let (mut e, s) = (Engine::default(), settings());
        let a = item("a", "laptop", 4, Kind::Asks);
        assert_eq!(e.step(&at(std::slice::from_ref(&a), 0), &s), None);
        assert_eq!(e.step(&at(&[], 5), &s), None, "answered inside the delay");
        assert_eq!(e.step(&at(std::slice::from_ref(&a), 6), &s), None);
        assert_eq!(
            e.step(&at(std::slice::from_ref(&a), 15), &s),
            None,
            "the wait started again at 6"
        );
        assert_eq!(
            shown(e.step(&at(std::slice::from_ref(&a), 16), &s)),
            ("laptop 4 asks".into(), String::new())
        );
        assert_eq!(
            e.step(&at(std::slice::from_ref(&a), 17), &s),
            None,
            "as it is"
        );
        let d = item("d", "desk", 2, Kind::Done);
        let x = item("x", "server", 1, Kind::Error);
        e.step(&at(&[d.clone(), a.clone(), x.clone()], 20), &s);
        let (title, body) = shown(e.step(&at(&[d.clone(), a.clone(), x.clone()], 30), &s));
        assert_eq!(
            (title.as_str(), body.as_str()),
            (
                "3 need you",
                "! laptop 4 asks\n✗ server 1 error\n✓ desk 2 done"
            )
        );
        let (title, _) = shown(e.step(&at(std::slice::from_ref(&d), 31), &s));
        assert_eq!(title, "desk 2 done");
        assert_eq!(e.step(&at(&[], 32), &s), Some(Action::Close));
        assert_eq!(e.step(&at(&[], 33), &s), None);
    }

    /// Never: a done window a client shows, a snoozed item, a kind not in notify.on, a stale host's; a host back is one line; nothing new
    /// where the person is not away, though what went still goes.
    #[test]
    fn what_is_never_sent() {
        let (mut e, mut s) = (Engine::default(), settings());
        let mut d = item("d", "desk", 2, Kind::Done);
        d.watched = true;
        let mut z = item("z", "laptop", 3, Kind::Asks);
        z.snoozed = true;
        let x = item("x", "server", 1, Kind::Error);
        let stale = ["server".to_owned()];
        e.step(
            &with(&[d.clone(), z.clone(), x.clone()], &stale, 0, 0, true),
            &s,
        );
        assert_eq!(
            e.step(
                &with(&[d.clone(), z.clone(), x.clone()], &stale, 20, 0, true),
                &s
            ),
            None
        );
        // server answers again: not a replay, one line
        let (title, _) = shown(e.step(&at(std::slice::from_ref(&x), 21), &s));
        assert_eq!(title, "server is back · 1 waiting");
        assert_eq!(
            e.step(&at(std::slice::from_ref(&x), 40), &s),
            None,
            "what came back is not sent again"
        );
        s.on = vec![Kind::Asks];
        let mut e = Engine::default();
        let a = item("a", "laptop", 4, Kind::Asks);
        e.step(&with(&[a.clone(), x.clone()], &[], 0, 0, false), &s);
        assert_eq!(
            e.step(&with(&[a.clone(), x.clone()], &[], 20, 0, false), &s),
            None,
            "not away: nothing new"
        );
        assert_eq!(
            shown(e.step(&at(&[a.clone(), x.clone()], 21), &s)).0,
            "laptop 4 asks",
            "an error is not in notify.on"
        );
        assert_eq!(
            e.step(&with(&[], &[], 22, 0, false), &s),
            Some(Action::Close),
            "withdrawn where the person is too"
        );
    }

    /// Quiet hours across midnight hold all but what they allow; what waits is shown when they end.
    #[test]
    fn quiet_hours_hold_and_end() {
        let (mut e, mut s) = (Engine::default(), settings());
        s.quiet = quiet_hours("23:00-08:00").expect("valid");
        s.quiet_allow = vec![Kind::Asks];
        let x = item("x", "server", 1, Kind::Error);
        let a = item("a", "laptop", 4, Kind::Asks);
        e.step(&with(std::slice::from_ref(&x), &[], 0, 2 * 60, true), &s);
        assert_eq!(
            e.step(&with(std::slice::from_ref(&x), &[], 20, 2 * 60, true), &s),
            None,
            "an error waits through the night"
        );
        e.step(&with(&[x.clone(), a.clone()], &[], 21, 2 * 60, true), &s);
        assert_eq!(
            shown(e.step(&with(&[x.clone(), a.clone()], &[], 31, 2 * 60, true), &s)).0,
            "laptop 4 asks",
            "asks are allowed"
        );
        let morning = Input {
            items: &[x.clone(), a.clone()],
            stale: &[],
            now: 40,
            minute: 8 * 60,
            away: true,
        };
        assert_eq!(shown(e.step(&morning, &s)).0, "2 need you");
        assert_eq!(quiet_hours(""), Ok(None));
        for bad in ["23:00", "24:00-08:00", "8:00-9:00", "10:00-10:00", "a-b"] {
            assert!(quiet_hours(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn what_notify_send_and_busctl_are_given() {
        assert_eq!(
            notify_send("-oops", "a <b> & c", true, Some(7)),
            [
                "-a",
                "daneel",
                "-p",
                "-u",
                "critical",
                "-r",
                "7",
                "--",
                "-oops",
                "a &lt;b&gt; &amp; c"
            ]
        );
        assert_eq!(
            notify_send("t", "", false, None),
            ["-a", "daneel", "-p", "-u", "normal", "--", "t"]
        );
        assert_eq!(close(7).last().map(String::as_str), Some("7"));
    }

    /// A restart adopts what was shown: nothing is sent again for it.
    #[test]
    fn a_restart_adopts() {
        let (mut e, s) = (Engine::default(), settings());
        e.adopt(vec!["a".into()]);
        let a = item("a", "laptop", 4, Kind::Asks);
        assert_eq!(e.step(&at(std::slice::from_ref(&a), 100), &s), None);
        assert_eq!(e.step(&at(&[a], 200), &s), None);
        assert_eq!(e.step(&at(&[], 201), &s), Some(Action::Close));
    }
}
