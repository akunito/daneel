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
    /// Its word as the notification draws it, in the language of the process: the help's legend's words.
    fn said(self) -> &'static str {
        match self {
            Kind::Asks => daneel_i18n::help::LEGEND_ASKS.get(),
            Kind::Error => daneel_i18n::help::LEGEND_ERROR.get(),
            Kind::Done => daneel_i18n::help::LEGEND_DONE.get(),
        }
    }

    /// How many of it, on the line of a host that is back.
    fn counted(self) -> &'static daneel_i18n::P {
        match self {
            Kind::Asks => &daneel_i18n::notify::BACK_ASKS,
            Kind::Error => &daneel_i18n::notify::BACK_ERRORS,
            Kind::Done => &daneel_i18n::notify::BACK_DONE,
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
    /// The tmux session the window is in: what tells two windows of one label apart.
    pub session: String,
    /// The pane's number, and how much the text must say for another pane of the host with the same window number and name to read
    /// differently (`daneel_core::place`, as the panel's missed list does).
    pub pane: i64,
    pub apart: daneel_core::place::Apart,
    /// Its name, control characters already replaced (the wire's).
    pub name: String,
    pub kind: Kind,
    /// Not sent while so (board 47): a done item whose window a client shows; an ask or error in this machine's window while somebody types
    /// in it. The service decides which.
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
    /// notify.group_s: for this long after a notification was shown, a new item replaces it; after it, a new item is a new notification.
    pub group_s: i64,
}

impl Settings {
    /// Whether that minute of the day is in notify.quiet_hours.
    pub fn quiet_at(&self, minute: u16) -> bool {
        self.quiet.is_some_and(|(a, b)| {
            if a <= b {
                (a..b).contains(&minute)
            } else {
                minute >= a || minute < b
            }
        })
    }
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
        /// In the place of the one shown (notify.group_s not over, or nothing new in it); else a new notification, the old one closed.
        replace: bool,
    },
    Close,
}

type Pending = (
    Vec<String>,
    bool,
    (String, String),
    Vec<(String, Vec<String>)>,
    Option<i64>,
);

#[derive(Default)]
pub struct Engine {
    /// When each item was first seen waiting, and for what.
    since: HashMap<String, (i64, Kind)>,
    /// What the notification on the screen lists (keys, in its order), and whether one is there (a line "is back" alone lists none).
    shown: Vec<String>,
    open: bool,
    /// What it says (title, body): the same keys in other states are another text.
    said: (String, String),
    /// Hosts said to be back, and their items that line stands for: it stays while any of them is on the screen, so they are never
    /// listed one by one (board 47: not a replay).
    backed: Vec<(String, Vec<String>)>,
    /// What the last action would make so, until the provider says it did ([`Engine::applied`]): an action that failed or was held is
    /// worked out again at the next step, so it is tried again (audit D5e: it was lost, and a stale ask stayed on the screen).
    pending: Option<Pending>,
    /// Hosts stale at the last step.
    stale: Vec<String>,
    /// Adopted after a restart: due at once, in whatever state they are found.
    adopted: Vec<String>,
    /// When the notification on the screen was shown as a new one; `None`: not known (adopted after a restart), so old.
    opened: Option<i64>,
}

impl Engine {
    /// What is shown now: the keys, for the service to keep across a restart (a restart adopts them instead of sending again).
    pub fn shown(&self) -> &[String] {
        &self.shown
    }

    /// Whether a notification is on the screen.
    pub fn open(&self) -> bool {
        self.open
    }

    /// After a restart: what the notification showed (`open`: one is on the screen), so that it is not sent again.
    pub fn adopt(&mut self, shown: Vec<String>, open: bool) {
        self.adopted.clone_from(&shown);
        self.shown = shown;
        self.open = open;
    }

    /// What the last action would list: the keys for the provider to keep (a restart adopts them).
    pub fn pending_keys(&self) -> Vec<String> {
        self.pending
            .as_ref()
            .map(|p| p.0.clone())
            .unwrap_or_default()
    }

    /// The provider did the last action step returned.
    pub fn applied(&mut self) {
        if let Some((keys, open, said, backed, opened)) = self.pending.take() {
            self.opened = opened;
            self.shown = keys;
            self.open = open;
            self.said = said;
            self.backed = backed;
        }
    }

    pub fn step(&mut self, input: &Input, s: &Settings) -> Option<Action> {
        self.pending = None;
        let quiet = s.quiet_at(input.minute);
        let eligible = |i: &Item| {
            s.on.contains(&i.kind) && !i.snoozed && !i.watched && !input.stale.contains(&i.host)
        };
        for i in input.items.iter().filter(|i| self.adopted.contains(&i.key)) {
            self.since
                .insert(i.key.clone(), (input.now - s.delay_s, i.kind));
        }
        self.adopted.clear();
        // the hosts that came back since the last step: what they hold is due at once, said in one line, not replayed; only where the
        // person may be away and outside quiet hours (else the items wait, as any other)
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for h in &self.stale {
            if input.stale.contains(h) {
                continue;
            }
            let theirs: Vec<&Item> = input
                .items
                .iter()
                .filter(|i| i.host == *h && eligible(i))
                .collect();
            for i in &theirs {
                self.since
                    .insert(i.key.clone(), (input.now - s.delay_s, i.kind));
            }
            if !theirs.is_empty() && input.away && !quiet {
                groups.push((h.clone(), theirs.iter().map(|i| i.key.clone()).collect()));
            }
        }
        self.stale = input.stale.to_vec();
        let mut now_keys: Vec<&Item> = input.items.iter().filter(|i| eligible(i)).collect();
        // first seen: the wait starts; seen in another state, the same, unless it is on the screen (it is shown again at once, not
        // taken off for the wait: audit)
        let shown = &self.shown;
        self.since.retain(|k, (_, kind)| {
            now_keys
                .iter()
                .any(|i| i.key == *k && (i.kind == *kind || shown.contains(k)))
        });
        for i in &now_keys {
            self.since
                .entry(i.key.clone())
                .and_modify(|e| e.1 = i.kind)
                .or_insert((input.now, i.kind));
        }
        let since = &self.since;
        now_keys.retain(|i| {
            since
                .get(&i.key)
                .is_some_and(|(t, _)| input.now - t >= s.delay_s)
        });
        // the queue's order: asks, errors, done; the longest waiting first in each
        now_keys.sort_by(|a, b| {
            let at = |i: &Item| since.get(&i.key).map_or(0, |t| t.0);
            (a.kind, at(a), &a.key).cmp(&(b.kind, at(b), &b.key))
        });
        // quiet hours hold what they do not allow; what is on the screen stays while it waits
        let mut show: Vec<&Item> = now_keys
            .iter()
            .filter(|i| !quiet || s.quiet_allow.contains(&i.kind) || self.shown.contains(&i.key))
            .copied()
            .collect();
        // nothing new where the person is not away: what is on the screen is only taken from (audit: an answer was held when something
        // new came at the same time)
        if !input.away {
            show.retain(|i| self.shown.contains(&i.key));
        }
        let keys: Vec<String> = show.iter().map(|i| i.key.clone()).collect();
        // the back lines: those on the screen keep what of theirs is still shown, then the new ones
        let mut backed: Vec<(String, Vec<String>)> = self
            .backed
            .iter()
            .map(|(h, ks)| {
                (
                    h.clone(),
                    ks.iter()
                        .filter(|k| keys.contains(k))
                        .cloned()
                        .collect::<Vec<_>>(),
                )
            })
            .filter(|(_, ks)| !ks.is_empty())
            .collect();
        for (h, ks) in groups {
            backed.retain(|(g, _)| *g != h);
            backed.push((h, ks));
        }
        let backs: Vec<String> = backed
            .iter()
            .map(|(h, ks)| back_line(h, ks, input.items))
            .collect();
        if keys.is_empty() && backs.is_empty() {
            if !self.open {
                return None;
            }
            self.pending = Some((Vec::new(), false, Default::default(), Vec::new(), None));
            return Some(Action::Close);
        }
        let line = |i: &Item| format!("{} {}", i.kind.glyph(), what(i));
        let listed: Vec<&Item> = show
            .iter()
            .filter(|i| !backed.iter().any(|(_, ks)| ks.contains(&i.key)))
            .copied()
            .collect();
        let (title, body) = match (listed.as_slice(), backs.len()) {
            ([one], 0) => (what(one), String::new()),
            ([], 1) => (backs[0].clone(), String::new()),
            _ => {
                let n = listed.len();
                let title = if n == 0 {
                    let b = backs.len();
                    daneel_i18n::notify::HOSTS_BACK
                        .fill(b as u64, &[&b])
                        .to_string()
                } else {
                    daneel_i18n::notify::NEED_YOU
                        .fill(n as u64, &[&n])
                        .to_string()
                };
                let mut lines: Vec<String> = listed.iter().map(|i| line(i)).collect();
                lines.extend(backs.iter().cloned());
                // board 47: one line, the items two spaces apart
                (title, lines.join("  "))
            }
        };
        let critical = show.iter().any(|i| i.kind == Kind::Asks);
        // nothing new, nothing gone, nothing said otherwise: as it is. Adopted after a restart, its text is not known: its keys are
        let same_keys =
            keys.len() == self.shown.len() && keys.iter().all(|k| self.shown.contains(k));
        if self.open
            && ((self.said.0 == title && self.said.1 == body)
                || (self.said.0.is_empty()
                    && self.backed.is_empty()
                    && backed.is_empty()
                    && same_keys))
        {
            return None;
        }
        // a new notification only for an item that was not on the screen, once group_s has passed since the last one was shown as new
        let fresh = keys.iter().any(|k| !self.shown.contains(k));
        let replace =
            self.open && !(fresh && self.opened.is_none_or(|t| input.now - t >= s.group_s));
        let opened = if replace {
            self.opened
        } else {
            Some(input.now)
        };
        self.pending = Some((keys, true, (title.clone(), body.clone()), backed, opened));
        Some(Action::Show {
            title,
            body,
            critical,
            replace,
        })
    }
}

pub use daneel_core::config::quiet_hours;

/// What a button of the desktop notification does. One item: the body and "Open" are `Open`, "Snooze" is `Snooze`; a group ("2 need you"): the
/// body and "Go to the next" are `Next`, "Open the panel" is `Panel`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Open,
    Snooze,
    Next,
    Panel,
}

/// notify-send's `-A` arguments. `default` is the click on the body; swaync draws NO button for it (measured by hand check 1b8b944), so each
/// button is also named explicitly: `open`, `snooze`, `next`, `panel` (DECISION d5e-buttons). `group`: more than one item in the
/// notification; `ask`: the one item asks (Snooze is for an ask only).
pub fn buttons(group: bool, snooze_minutes: i64, ask: bool) -> Vec<String> {
    // the action ids stay as they are (they come back as the button pressed); the labels are drawn
    use daneel_i18n::notify::{GO_TO_NEXT, OPEN, OPEN_PANEL, SNOOZE_BUTTON};
    let open = OPEN.get();
    let list: Vec<String> = if group {
        let next = GO_TO_NEXT.get();
        vec![
            format!("default={next}"),
            format!("next={next}"),
            format!("panel={}", OPEN_PANEL.get()),
        ]
    } else if ask {
        vec![
            format!("default={open}"),
            format!("open={open}"),
            format!("snooze={}", SNOOZE_BUTTON.fill(&[&snooze_minutes])),
        ]
    } else {
        // an error or a done item cannot be snoozed (board 47)
        vec![format!("default={open}"), format!("open={open}")]
    };
    list.into_iter()
        .flat_map(|b| ["-A".to_owned(), b])
        .collect()
}

/// What notify-send printed after the id: the invoked action's name on its own line (libnotify 0.8.8, measured against a notification server
/// on a private bus: `-p -A default=Open -A snooze=…` prints the id, then the name, and exits 0; `-A` implies `--wait`). A close (the
/// server's CloseNotification, or a dismissal) prints the id only. `None`: not a name of this group's buttons.
pub fn pressed(group: bool, name: &str) -> Option<Pressed> {
    match (group, name.trim_end()) {
        (false, "default" | "open") => Some(Pressed::Open),
        (false, "snooze") => Some(Pressed::Snooze),
        (true, "default" | "next") => Some(Pressed::Next),
        (true, "panel") => Some(Pressed::Panel),
        _ => None,
    }
}

/// notify-send's argv for an action (libnotify 0.8.8: -p prints the id, -r replaces one; measured); `--` before the text, the body's
/// markup escaped (what is in it comes from other machines). `replace`: the id shown, if any. `buttons`: `buttons()`'s arguments, put
/// first so that the rest keeps its place. After a replace the OLD waiting client waits for ever and never gets the action, only the new one
/// prints it (measured): the provider kills the previous child.
pub fn notify_send(
    title: &str,
    body: &str,
    critical: bool,
    replace: Option<u32>,
    buttons: &[String],
) -> Vec<String> {
    let mut a: Vec<String> = buttons.to_vec();
    a.extend(
        [
            "-a",
            "daneel",
            "-p",
            "-u",
            if critical { "critical" } else { "normal" },
        ]
        .map(str::to_owned),
    );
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

/// Board 47: `server is back · 1 error`, by kind in the queue's order.
fn back_line(host: &str, keys: &[String], items: &[Item]) -> String {
    use std::fmt::Write as _;
    let mut line = daneel_i18n::notify::IS_BACK.fill(&[&host]).to_string();
    let mut sep = " · ";
    for kind in [Kind::Asks, Kind::Error, Kind::Done] {
        let n = items
            .iter()
            .filter(|i| i.kind == kind && keys.contains(&i.key))
            .count();
        if n > 0 {
            line.push_str(sep);
            let _ = write!(line, "{}", kind.counted().fill(n as u64, &[&n]));
            sep = ", ";
        }
    }
    line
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

/// One item as a notification says it (board 47, hand check f7200f5: "desk-a-lab 0 asks" read as a count): the host, the tab and its
/// name, what it does. A long name is cut, as the bar cuts it.
/// The name is another machine's to choose and the title is not escaped (some daemons read markup in it, audit 1): < > & become
/// lookalikes, which read the same everywhere; an empty name says nothing.
fn what(i: &Item) -> String {
    let name: String = i
        .name
        .chars()
        .take(24)
        .map(|c| match c {
            '<' => '‹',
            '>' => '›',
            '&' => '+',
            c => c,
        })
        .collect();
    let cut = if i.name.chars().count() > 24 {
        "…"
    } else {
        ""
    };
    let name = if name.is_empty() {
        String::new()
    } else {
        format!(" {name}{cut}")
    };
    use daneel_core::place::Apart;
    let tab = if i.apart == Apart::Alone || i.session.is_empty() {
        i.window.to_string()
    } else {
        format!("{}:{}", i.session, i.window)
    };
    let pane = if i.apart == Apart::Pane {
        format!(" %{}", i.pane)
    } else {
        String::new()
    };
    daneel_i18n::notify::ITEM_WHERE
        .fill(&[&i.host, &tab, &name, &pane, &i.kind.said()])
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// notify-send splits a button at its first `=` (id=label): no label of any language may hold one, nor a title or line that a button
    /// reuses (the drafts still draw where ui.lang names them).
    #[test]
    fn no_notification_text_holds_an_equals_sign() {
        for e in daneel_i18n::notify::NOTIFY.entries {
            for l in daneel_i18n::Lang::ALL {
                assert!(!e.t.of(l).contains('='), "{} {l:?}: {}", e.id, e.t.of(l));
            }
        }
    }

    fn item(key: &str, host: &str, window: i64, kind: Kind) -> Item {
        Item {
            key: key.into(),
            host: host.into(),
            window,
            session: "main".into(),
            pane: 0,
            apart: Default::default(),
            name: "mobile".into(),
            kind,
            watched: false,
            snoozed: false,
        }
    }

    /// A step whose action the provider did.
    fn go(e: &mut Engine, input: &Input, s: &Settings) -> Option<Action> {
        let a = e.step(input, s);
        if a.is_some() {
            e.applied();
        }
        a
    }

    fn settings() -> Settings {
        Settings {
            on: vec![Kind::Asks, Kind::Error, Kind::Done],
            delay_s: 10,
            quiet: None,
            quiet_allow: Vec::new(),
            group_s: 30,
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
        assert_eq!(go(&mut e, &at(std::slice::from_ref(&a), 0), &s), None);
        assert_eq!(
            go(&mut e, &at(&[], 5), &s),
            None,
            "answered inside the delay"
        );
        assert_eq!(go(&mut e, &at(std::slice::from_ref(&a), 6), &s), None);
        assert_eq!(
            go(&mut e, &at(std::slice::from_ref(&a), 15), &s),
            None,
            "the wait started again at 6"
        );
        assert_eq!(
            shown(go(&mut e, &at(std::slice::from_ref(&a), 16), &s)),
            ("laptop · tab 4 mobile asks".into(), String::new())
        );
        assert_eq!(
            go(&mut e, &at(std::slice::from_ref(&a), 17), &s),
            None,
            "as it is"
        );
        let d = item("d", "desk", 2, Kind::Done);
        let x = item("x", "server", 1, Kind::Error);
        go(&mut e, &at(&[d.clone(), a.clone(), x.clone()], 20), &s);
        let (title, body) = shown(go(&mut e, &at(&[d.clone(), a.clone(), x.clone()], 30), &s));
        assert_eq!(
            (title.as_str(), body.as_str()),
            (
                "3 need you",
                "! laptop · tab 4 mobile asks  ✗ server · tab 1 mobile error  ✓ desk · tab 2 mobile done"
            )
        );
        let (title, _) = shown(go(&mut e, &at(std::slice::from_ref(&d), 31), &s));
        assert_eq!(title, "desk · tab 2 mobile done");
        assert_eq!(go(&mut e, &at(&[], 32), &s), Some(Action::Close));
        assert_eq!(go(&mut e, &at(&[], 33), &s), None);
    }

    /// Board 47 (notify.group_s): within it a new item replaces the notification shown; after it a new one is shown as a new notification; an
    /// item that goes, or the same ones again, always replace.
    #[test]
    fn group_s_decides_between_replace_and_new() {
        let (mut e, s) = (Engine::default(), settings());
        let (a, b, c) = (
            item("a", "laptop", 4, Kind::Asks),
            item("b", "laptop", 5, Kind::Asks),
            item("c", "laptop", 6, Kind::Asks),
        );
        let replace = |a: Option<Action>| match a {
            Some(Action::Show { replace, .. }) => replace,
            other => panic!("{other:?}"),
        };
        go(&mut e, &at(std::slice::from_ref(&a), 0), &s);
        assert!(
            !replace(go(&mut e, &at(std::slice::from_ref(&a), 10), &s)),
            "nothing was shown: a new one"
        );
        let two = [a.clone(), b.clone()];
        go(&mut e, &at(&two, 15), &s);
        assert!(
            replace(go(&mut e, &at(&two, 25), &s)),
            "15 s after the first: inside group_s, it replaces"
        );
        let three = [a.clone(), b.clone(), c.clone()];
        go(&mut e, &at(&three, 35), &s);
        assert!(
            !replace(go(&mut e, &at(&three, 45), &s)),
            "35 s after it: after group_s, a new one"
        );
        assert!(
            replace(go(&mut e, &at(&two, 50), &s)),
            "an item gone: replaces"
        );
        // adopted from a service that crashed: when it was shown is not known, so it counts as old and a new item is not hidden in it
        let mut e = Engine::default();
        e.adopt(vec!["a".to_owned()], true);
        go(&mut e, &at(&two, 0), &s);
        assert!(
            !replace(go(&mut e, &at(&two, 10), &s)),
            "adopted: a new one"
        );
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
        go(
            &mut e,
            &with(&[d.clone(), z.clone(), x.clone()], &stale, 0, 0, true),
            &s,
        );
        assert_eq!(
            go(
                &mut e,
                &with(&[d.clone(), z.clone(), x.clone()], &stale, 20, 0, true),
                &s
            ),
            None
        );
        // server answers again: not a replay, one line
        let (title, _) = shown(go(&mut e, &at(std::slice::from_ref(&x), 21), &s));
        assert_eq!(title, "server is back · 1 error");
        assert_eq!(
            go(&mut e, &at(std::slice::from_ref(&x), 40), &s),
            None,
            "what came back is not sent again"
        );
        s.on = vec![Kind::Asks];
        let mut e = Engine::default();
        let a = item("a", "laptop", 4, Kind::Asks);
        go(&mut e, &with(&[a.clone(), x.clone()], &[], 0, 0, false), &s);
        assert_eq!(
            go(
                &mut e,
                &with(&[a.clone(), x.clone()], &[], 20, 0, false),
                &s
            ),
            None,
            "not away: nothing new"
        );
        assert_eq!(
            shown(go(&mut e, &at(&[a.clone(), x.clone()], 21), &s)).0,
            "laptop · tab 4 mobile asks",
            "an error is not in notify.on"
        );
        assert_eq!(
            go(&mut e, &with(&[], &[], 22, 0, false), &s),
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
        go(
            &mut e,
            &with(std::slice::from_ref(&x), &[], 0, 2 * 60, true),
            &s,
        );
        assert_eq!(
            go(
                &mut e,
                &with(std::slice::from_ref(&x), &[], 20, 2 * 60, true),
                &s
            ),
            None,
            "an error waits through the night"
        );
        go(
            &mut e,
            &with(&[x.clone(), a.clone()], &[], 21, 2 * 60, true),
            &s,
        );
        assert_eq!(
            shown(go(
                &mut e,
                &with(&[x.clone(), a.clone()], &[], 31, 2 * 60, true),
                &s
            ))
            .0,
            "laptop · tab 4 mobile asks",
            "asks are allowed"
        );
        let morning = Input {
            items: &[x.clone(), a.clone()],
            stale: &[],
            now: 40,
            minute: 8 * 60,
            away: true,
        };
        assert_eq!(shown(go(&mut e, &morning, &s)).0, "2 need you");
        assert_eq!(quiet_hours(""), Ok(None));
        for bad in [
            "23:00",
            "24:00-08:00",
            "8:00-9:00",
            "10:00-10:00",
            "a-b",
            "+1:00-08:00",
            "23:00-+8:00",
        ] {
            assert!(quiet_hours(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn what_notify_send_and_busctl_are_given() {
        assert_eq!(
            notify_send("-oops", "a <b> & c", true, Some(7), &[]),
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
            notify_send("t", "", false, None, &[]),
            ["-a", "daneel", "-p", "-u", "normal", "--", "t"]
        );
        let one = notify_send("t", "", false, None, &buttons(false, 15, true));
        assert_eq!(
            one[..6],
            [
                "-A",
                "default=Open",
                "-A",
                "open=Open",
                "-A",
                "snooze=Snooze 15 m"
            ]
        );
        assert_eq!(one[6..], ["-a", "daneel", "-p", "-u", "normal", "--", "t"]);
        assert_eq!(
            buttons(false, 15, false),
            ["-A", "default=Open", "-A", "open=Open"],
            "error or done"
        );
        assert_eq!(buttons(false, 15, true).len(), 6, "ask");
        assert_eq!(buttons(true, 15, false), buttons(true, 15, true), "a group");
        assert_eq!(
            notify_send("2 need you", "", true, Some(7), &buttons(true, 15, true))[..8],
            [
                "-A",
                "default=Go to the next",
                "-A",
                "next=Go to the next",
                "-A",
                "panel=Open the panel",
                "-a",
                "daneel"
            ]
        );
        assert_eq!(close(7).last().map(String::as_str), Some("7"));
    }

    #[test]
    fn what_the_child_prints_after_the_id() {
        assert_eq!(pressed(false, "default"), Some(Pressed::Open));
        assert_eq!(pressed(false, "snooze\n"), Some(Pressed::Snooze));
        assert_eq!(pressed(false, "open"), Some(Pressed::Open));
        assert_eq!(pressed(true, "next"), Some(Pressed::Next));
        assert_eq!(pressed(true, "open"), None);
        assert_eq!(pressed(false, "next"), None);
        assert_eq!(pressed(false, "panel"), None);
        assert_eq!(pressed(true, "default"), Some(Pressed::Next));
        assert_eq!(pressed(true, "panel"), Some(Pressed::Panel));
        assert_eq!(pressed(true, "snooze"), None);
        assert_eq!(pressed(true, ""), None);
    }

    /// Audit D5e: an action the provider did not do is worked out again (a held Close is not lost); something new where the person is not
    /// away leaves an answer free to go; an item on the screen that changes state stays; a host back counts only what may be sent, and
    /// says nothing where the person is not away (its items wait as any other).
    #[test]
    fn what_was_not_done_and_the_edges() {
        let (mut e, s) = (Engine::default(), settings());
        let a = item("a", "laptop", 4, Kind::Asks);
        go(&mut e, &at(std::slice::from_ref(&a), 0), &s);
        assert!(matches!(
            go(&mut e, &at(std::slice::from_ref(&a), 10), &s),
            Some(Action::Show { .. })
        ));
        assert_eq!(e.step(&at(&[], 11), &s), Some(Action::Close), "not applied");
        assert_eq!(
            go(&mut e, &at(&[], 12), &s),
            Some(Action::Close),
            "asked again"
        );
        assert_eq!(go(&mut e, &at(&[], 13), &s), None);
        // shown, then answered while something new comes, the person not away: the answer goes, the new one waits
        let b = item("b", "laptop", 5, Kind::Asks);
        go(&mut e, &at(&[a.clone(), b.clone()], 20), &s);
        assert_eq!(
            shown(go(&mut e, &at(&[a.clone(), b.clone()], 30), &s)).0,
            "2 need you"
        );
        let c = item("c", "desk", 1, Kind::Error);
        assert_eq!(
            shown(go(
                &mut e,
                &with(&[b.clone(), c.clone()], &[], 31, 0, false),
                &s
            ))
            .0,
            "laptop · tab 5 mobile asks",
            "a went, c waits"
        );
        // b asks, then errs: on the screen, it stays and is said as it is now
        let mut b2 = b.clone();
        b2.kind = Kind::Error;
        assert_eq!(
            shown(go(&mut e, &at(&[b2.clone()], 42), &s)).0,
            "laptop · tab 5 mobile error"
        );
        // a host back: what is snoozed is not counted
        let (mut e, stale) = (Engine::default(), ["server".to_owned()]);
        let x = item("x", "server", 1, Kind::Error);
        let mut z = item("z", "server", 2, Kind::Asks);
        z.snoozed = true;
        go(
            &mut e,
            &with(&[x.clone(), z.clone()], &stale, 0, 0, true),
            &s,
        );
        assert_eq!(
            shown(go(&mut e, &at(&[x.clone(), z.clone()], 1), &s)).0,
            "server is back · 1 error"
        );
        // back where the person is not away: nothing; the item is shown when they are
        let mut e = Engine::default();
        go(
            &mut e,
            &with(std::slice::from_ref(&x), &stale, 0, 0, true),
            &s,
        );
        assert_eq!(
            go(
                &mut e,
                &with(std::slice::from_ref(&x), &[], 1, 0, false),
                &s
            ),
            None
        );
        assert_eq!(
            shown(go(&mut e, &at(std::slice::from_ref(&x), 2), &s)).0,
            "server · tab 1 mobile error"
        );
    }

    /// A restart adopts what was shown: nothing is sent again for it.
    #[test]
    fn a_restart_adopts() {
        let (mut e, s) = (Engine::default(), settings());
        e.adopt(vec!["a".into()], true);
        let a = item("a", "laptop", 4, Kind::Asks);
        assert_eq!(go(&mut e, &at(std::slice::from_ref(&a), 100), &s), None);
        assert_eq!(go(&mut e, &at(&[a], 200), &s), None);
        assert_eq!(go(&mut e, &at(&[], 201), &s), Some(Action::Close));
    }

    /// Hand check f7200f5: the tab's number with its name, so it never reads as a count; a long name is cut.
    #[test]
    fn an_item_says_its_tab() {
        let mut i = item("k", "desk-a-lab", 0, Kind::Asks);
        i.name = "zsh".into();
        assert_eq!(what(&i), "desk-a-lab · tab 0 zsh asks");
        i.name = "x".repeat(30);
        assert_eq!(
            what(&i),
            format!("desk-a-lab · tab 0 {}… asks", "x".repeat(24))
        );
        i.name = "<b>a&b</b>".into();
        assert_eq!(
            what(&i),
            "desk-a-lab · tab 0 ‹b›a+b‹/b› asks",
            "no markup from another machine's name"
        );
        i.name = String::new();
        assert_eq!(what(&i), "desk-a-lab · tab 0 asks");
    }
}
