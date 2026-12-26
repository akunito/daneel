//! Board 47's rules for a notification outside tmux (the desktop's; the phone's later), as an engine that keeps what it sent: each poll
//! the service gives it what waits and the time, and it says what to show, replace or close. Nothing here sends anything.
//!
//! One notification per provider, sent only for something the person was not told of yet, once it has waited `delay_s` (an answer inside
//! it sends nothing):
//! - a new ask or error: at once, a list of everything that waits;
//! - a new done: once per pane and finish, a list of the untold ones only, and not within `done_group_s` of the last notification that told
//!   a done. While an ask is on the screen they wait for it (it stays there until it is answered or snoozed); an error, which cannot be
//!   snoozed and may stay for days, is listed with them instead.
//!
//! An item that goes changes counts only, so nothing is sent for it: there is no silent replace (swaync 0.12.6, read in its source: a replace
//! whose popup has timed out is added as a new popup, `floating_notifications.replace_notification`, a low urgency only has another timeout,
//! and no hint keeps a popup away). The notification is closed when none of what it is there for is left: its asks and errors, or the
//! dones where it had only those (seen, answered, snoozed). A host that comes back after being stale does not replay what it missed: one
//! "HOST is back" line for its asks and errors instead. Quiet hours hold all but what they allow, and the notification is shown when they
//! end if anything still waits. What the person was told of is kept by the provider for the service after a restart, so that it is not told
//! again.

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
    /// Its agent reads as ended and this is its last word (Ctrl-Z: a shell in front until fg). Never sent, but what the person was told of
    /// it is kept: back with the same word after fg it is the same ask, not told again (it was, once delay_s passed).
    pub ended: bool,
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
    /// notify.done_group_s: the least between a notification that told a done item and the next one that is sent for done items alone.
    pub done_group_s: i64,
}

/// The items a group's body names; the rest is a count.
const BODY_ITEMS: usize = 3;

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
    /// The names of hosts that have not answered since the start (a first poll that failed, a laptop asleep): what was kept of them waits.
    pub unanswered: &'a [String],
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
        /// In the place of the one shown (notify.group_s not over); else a new notification, the old one closed.
        replace: bool,
    },
    Close,
}

/// What the last action would make so.
struct Pending {
    shown: Vec<(String, Kind)>,
    /// Those of `shown` the person was not told of before.
    news: Vec<String>,
    open: bool,
    urgent: bool,
    backed: Vec<(String, Vec<String>)>,
    opened: Option<i64>,
    done_at: Option<i64>,
}

#[derive(Default)]
pub struct Engine {
    /// When each item was first seen waiting, and for what.
    since: HashMap<String, (i64, Kind)>,
    /// What the person was told of, and as which kind: an ask or error until it is no longer to be sent (answered, snoozed, watched), a done
    /// one until the pane is no longer done. Every ask or error in it is in `shown` too.
    told: HashMap<String, Kind>,
    /// What the notification on the screen lists (keys, in its order), and whether one is there.
    shown: Vec<String>,
    open: bool,
    /// It is there for asks or errors: closed when none of them is left, whatever done items it lists.
    urgent: bool,
    /// Hosts said to be back, and their items that line stands for: it stays while any of them is listed, so they are never listed one by
    /// one (board 47: not a replay).
    backed: Vec<(String, Vec<String>)>,
    /// What the last action would make so, until the provider says it did ([`Engine::applied`]): an action that failed or was held is
    /// worked out again at the next step, so it is tried again (audit D5e: it was lost, and a stale ask stayed on the screen).
    pending: Option<Pending>,
    /// Hosts stale at the last step.
    stale: Vec<String>,
    /// Adopted after a restart: told already, in whatever state they are found.
    adopted: Vec<String>,
    /// When the notification on the screen was shown as a new one; `None`: not known (adopted after a restart), so old.
    opened: Option<i64>,
    /// When a done item was last told.
    done_at: Option<i64>,
    /// What the service before this one had told the person of ([`Engine::adopt_told`]): host, key, kind. Each until the first step that
    /// has its host's answer: a host asleep at the restart would have its finished sessions told again when it wakes (audit).
    kept: Vec<(String, String, Kind)>,
    /// Adopted, and no step since.
    fresh: bool,
    /// `told` changed since [`Engine::told_changed`] last said it.
    told_moved: bool,
}

impl Engine {
    /// Nothing on the screen and nothing remembered: with no item waiting a step would do nothing. What was told must be forgotten by a step
    /// that sees it gone, or the same pane's next finish would pass for the one told; so must what was kept of a host that answered.
    /// `unanswered`: as in [`Input`].
    pub fn at_rest(&self, unanswered: &[String]) -> bool {
        !self.open
            && self.told.is_empty()
            && self.since.is_empty()
            && !self.fresh
            && self.kept.iter().all(|(h, _, _)| unanswered.contains(h))
    }

    /// After a restart: what the notification showed (`open`: one is on the screen), so that it is not sent again.
    pub fn adopt(&mut self, shown: Vec<String>, open: bool) {
        self.adopted.clone_from(&shown);
        self.shown = shown;
        self.open = open;
    }

    /// After a restart: what the person was told of, as the service before this one kept it ([`Engine::told_changed`]), each with its
    /// host's name (as in [`Input::unanswered`]).
    pub fn adopt_told(&mut self, told: Vec<(String, String, Kind)>) {
        self.kept = told;
        self.fresh = true;
    }

    /// What the person was told of, when it changed since the last call: for the provider to keep, so that a restart does not tell it again.
    pub fn told_changed(&mut self) -> Option<Vec<(String, Kind)>> {
        if !std::mem::take(&mut self.told_moved) {
            return None;
        }
        let mut told: Vec<(String, Kind)> = self
            .told
            .iter()
            .map(|(k, kind)| (k.clone(), *kind))
            .chain(self.kept.iter().map(|(_, k, kind)| (k.clone(), *kind)))
            .collect();
        told.sort_unstable();
        Some(told)
    }

    /// What the last action would list: the keys for the provider to keep (a restart adopts them).
    pub fn pending_keys(&self) -> Vec<String> {
        self.pending.as_ref().map_or_else(Vec::new, |p| {
            p.shown.iter().map(|(k, _)| k.clone()).collect()
        })
    }

    /// The provider did the last action step returned. The keys it told the person of, for the first time or as another kind.
    pub fn applied(&mut self) -> Vec<String> {
        let Some(p) = self.pending.take() else {
            return Vec::new();
        };
        self.shown.clear();
        for (key, kind) in p.shown {
            self.shown.push(key.clone());
            self.told_moved |= self.told.insert(key, kind) != Some(kind);
        }
        self.open = p.open;
        self.urgent = p.urgent;
        self.backed = p.backed;
        self.opened = p.opened;
        self.done_at = p.done_at;
        p.news
    }

    pub fn step(&mut self, input: &Input, s: &Settings) -> Option<Action> {
        self.pending = None;
        let quiet = s.quiet_at(input.minute);
        let eligible = |i: &Item| {
            s.on.contains(&i.kind)
                && !i.ended
                && !i.snoozed
                && !i.watched
                && !input.stale.contains(&i.host)
        };
        // after a restart: what is on the screen, as the kind it was told as (one that changed meanwhile is said again), and the done items
        // told, and an ended agent's last word told (Ctrl-Z across a restart). An ask or error the way out closed is not on the screen any
        // more, so it is said again
        let kept = |key: &str| self.kept.iter().find(|(_, k, _)| k == key).map(|t| t.2);
        for i in input.items {
            let kind = if self.adopted.contains(&i.key) {
                self.urgent |= i.kind != Kind::Done;
                kept(&i.key).unwrap_or(i.kind)
            } else if (i.kind == Kind::Done || i.ended) && kept(&i.key) == Some(i.kind) {
                i.kind
            } else {
                continue;
            };
            self.since
                .insert(i.key.clone(), (input.now - s.delay_s, i.kind));
            self.told.insert(i.key.clone(), kind);
        }
        if self.fresh || !self.adopted.is_empty() || !self.kept.is_empty() {
            let (before, told) = (self.kept.len(), &self.told);
            self.kept
                .retain(|(h, k, _)| input.unanswered.contains(h) && !told.contains_key(k));
            self.told_moved |= self.fresh || !self.adopted.is_empty() || self.kept.len() != before;
            self.fresh = false;
            self.adopted.clear();
        }
        // the hosts that came back since the last step: what they hold is due at once, their asks and errors said in one line, not replayed;
        // only where the person may be away and outside quiet hours (else the items wait, as any other). Done items alone are no line: they
        // are collected as any other, or a host that comes and goes would tell them each time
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
            if theirs.iter().any(|i| i.kind != Kind::Done) && input.away && !quiet {
                groups.push((h.clone(), theirs.iter().map(|i| i.key.clone()).collect()));
            }
        }
        self.stale = input.stale.to_vec();
        let mut due: Vec<&Item> = input.items.iter().filter(|i| eligible(i)).collect();
        // first seen: the wait starts; seen in another state, the same, unless the person was told of it (it is said again at once, not
        // taken off for the wait: audit)
        let told = &self.told;
        self.since.retain(|k, (_, kind)| {
            due.iter()
                .any(|i| i.key == *k && (i.kind == *kind || told.contains_key(k)))
        });
        for i in &due {
            self.since
                .entry(i.key.clone())
                .and_modify(|e| e.1 = i.kind)
                .or_insert((input.now, i.kind));
        }
        // a done item a client shows, or of a host that is stale, is still the same finish; so is anything while its agent reads as ended
        // with the same word (the told kind is the word here: back with another kind, or after busy, it is told)
        let before = self.told.len();
        self.told.retain(|k, kind| {
            input.items.iter().any(|i| {
                i.key == *k && i.kind == *kind && (*kind == Kind::Done || i.ended || eligible(i))
            })
        });
        self.told_moved |= self.told.len() != before;
        let since = &self.since;
        due.retain(|i| {
            since
                .get(&i.key)
                .is_some_and(|(t, _)| input.now - t >= s.delay_s)
        });
        // the queue's order: asks, errors, done; the longest waiting first in each
        due.sort_by(|a, b| {
            let at = |i: &Item| since.get(&i.key).map_or(0, |t| t.0);
            (a.kind, at(a), &a.key).cmp(&(b.kind, at(b), &b.key))
        });
        let (told, shown) = (&self.told, &self.shown);
        let known = |i: &Item| told.get(&i.key) == Some(&i.kind);
        // nothing new where the person is not away, nor in quiet hours but what they allow; an item on the screen in another state is said
        let news = |i: &Item| {
            !known(i)
                && (input.away && (!quiet || s.quiet_allow.contains(&i.kind))
                    || shown.contains(&i.key))
        };
        let urgent_news = due.iter().any(|i| i.kind != Kind::Done && news(i));
        let done_news = due.iter().any(|i| i.kind == Kind::Done && news(i))
            && !due.iter().any(|i| i.kind == Kind::Asks && known(i))
            && self.done_at.is_none_or(|t| input.now - t >= s.done_group_s);
        if !urgent_news && !done_news {
            let left = due
                .iter()
                .any(|i| shown.contains(&i.key) && (!self.urgent || i.kind != Kind::Done));
            if !self.open || left {
                return None;
            }
            self.pending = Some(Pending {
                shown: Vec::new(),
                news: Vec::new(),
                open: false,
                urgent: false,
                backed: Vec::new(),
                opened: None,
                done_at: self.done_at,
            });
            return Some(Action::Close);
        }
        // with an ask or error everything that waits, told or not; else the untold done items
        let urgent = due
            .iter()
            .any(|i| i.kind != Kind::Done && (known(i) || news(i)));
        due.retain(|i| news(i) || urgent && known(i));
        let list = due;
        // the back lines: those on the screen keep what of theirs still waits, then the new ones
        let mut backed: Vec<(String, Vec<String>)> = self
            .backed
            .iter()
            .map(|(h, ks)| {
                (
                    h.clone(),
                    ks.iter()
                        .filter(|k| list.iter().any(|i| i.key == **k))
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
        let mut listed: Vec<&Item> = list
            .iter()
            .filter(|i| !backed.iter().any(|(_, ks)| ks.contains(&i.key)))
            .copied()
            .collect();
        let (title, body) = match (listed.as_slice(), backs.len()) {
            ([one], 0) => (what(one), String::new()),
            ([], 1) => (backs[0].clone(), String::new()),
            _ => {
                let needs = listed.iter().filter(|i| i.kind != Kind::Done).count();
                // what the back lines stand for is counted too, or an ask could be called finished (audit); hosts alone say how many
                let (mut n, mut d) = (needs, listed.len() - needs);
                for i in list
                    .iter()
                    .filter(|i| backed.iter().any(|(_, ks)| ks.contains(&i.key)))
                {
                    if i.kind == Kind::Done {
                        d += 1;
                    } else {
                        n += 1;
                    }
                }
                // back lines alone with nothing that asks say how many hosts are back; one that asks says so, as anywhere (it read "2 hosts
                // are back" over an ask)
                if listed.is_empty() && n == 0 {
                    d = 0;
                }
                let title = title(n, d, backs.len());
                // where not all are named, those this notification is sent for come first in their kind
                if listed.len() + backs.len() > BODY_ITEMS {
                    listed.sort_by_key(|i| (i.kind, known(i)));
                }
                let line = |i: &&Item| format!("{} {}", i.kind.glyph(), what(i));
                let mut lines: Vec<String> = listed[..needs]
                    .iter()
                    .map(line)
                    .chain(backs)
                    .chain(listed[needs..].iter().map(line))
                    .take(BODY_ITEMS)
                    .collect();
                let more = (listed.len() + backed.len()).saturating_sub(BODY_ITEMS);
                if more > 0 {
                    lines.push(daneel_i18n::notify::GROUP_MORE.fill(&[&more]).to_string());
                }
                // board 47: one line, the items two spaces apart
                (title, lines.join("  "))
            }
        };
        let critical = list.iter().any(|i| i.kind == Kind::Asks);
        let replace = self.open && self.opened.is_some_and(|t| input.now - t < s.group_s);
        let news: Vec<&&Item> = list.iter().filter(|i| !known(i)).collect();
        self.pending = Some(Pending {
            shown: list.iter().map(|i| (i.key.clone(), i.kind)).collect(),
            open: true,
            urgent,
            backed,
            opened: if replace {
                self.opened
            } else {
                Some(input.now)
            },
            done_at: if news.iter().any(|i| i.kind == Kind::Done) {
                Some(input.now)
            } else {
                self.done_at
            },
            news: news.iter().map(|i| i.key.clone()).collect(),
        });
        Some(Action::Show {
            title,
            body,
            critical,
            replace,
        })
    }
}

/// A group's title: `2 need you · 7 finished`, what is none left out; only hosts that came back: how many.
fn title(needs: usize, done: usize, backs: usize) -> String {
    use daneel_i18n::notify::{FINISHED, HOSTS_BACK, NEED_YOU};
    let said = |p: &'static daneel_i18n::P, n: usize| p.fill(n as u64, &[&n]).to_string();
    match (needs, done) {
        (0, 0) => said(&HOSTS_BACK, backs),
        (n, 0) => said(&NEED_YOU, n),
        (0, d) => said(&FINISHED, d),
        (n, d) => format!("{} · {}", said(&NEED_YOU, n), said(&FINISHED, d)),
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

/// A name another machine chose, for a title: < > & as lookalikes, at most 24 characters and `…`.
fn plain(name: &str) -> String {
    let mut out: String = name
        .chars()
        .take(24)
        .map(|c| match c {
            '<' => '‹',
            '>' => '›',
            '&' => '+',
            c => c,
        })
        .collect();
    if name.chars().nth(24).is_some() {
        out.push('…');
    }
    out
}

/// One item as a notification says it (board 47, hand check f7200f5: "desk-a-lab 0 asks" read as a count): the host, the tab and its
/// name, what it does. A long name is cut, as the bar cuts it.
/// The name is another machine's to choose and the title is not escaped (some daemons read markup in it, audit 1): < > & become
/// lookalikes, which read the same everywhere; an empty name says nothing.
fn what(i: &Item) -> String {
    let name = plain(&i.name);
    let name = if name.is_empty() {
        String::new()
    } else {
        format!(" {name}")
    };
    use daneel_core::place::Apart;
    let tab = if i.apart == Apart::Alone || i.session.is_empty() {
        i.window.to_string()
    } else {
        // the session's name is the other machine's too (audit)
        format!("{}:{}", plain(&i.session), i.window)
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
            ended: false,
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
            done_group_s: 300,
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
            unanswered: &[],
            now,
            minute,
            away,
        }
    }

    fn at<'a>(items: &'a [Item], now: i64) -> Input<'a> {
        Input {
            items,
            stale: &[],
            unanswered: &[],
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

    /// Board 47: sent once it has waited delay_s; an answer inside it sends nothing; what comes to it makes a group, in the queue's order;
    /// one that goes sends nothing; the last ask or error gone closes it, though a done one it listed still waits.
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
                "2 need you · 1 finished",
                "! laptop · tab 4 mobile asks  ✗ server · tab 1 mobile error  ✓ desk · tab 2 mobile done"
            )
        );
        assert_eq!(go(&mut e, &at(&[d.clone(), x.clone()], 31), &s), None);
        assert_eq!(
            go(&mut e, &at(std::slice::from_ref(&d), 32), &s),
            Some(Action::Close)
        );
        assert_eq!(go(&mut e, &at(&[], 33), &s), None);
    }

    /// Board 47 (notify.group_s): within it a new item replaces the notification shown; after it a new one is shown as a new notification; an
    /// item that goes sends nothing.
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
        assert_eq!(go(&mut e, &at(&two, 50), &s), None, "an item gone");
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
            unanswered: &[],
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
    /// away waits; an item on the screen that changes state stays; a host back counts only what may be sent, and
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
        // shown, then answered while something new comes, the person not away: the new one waits
        let b = item("b", "laptop", 5, Kind::Asks);
        go(&mut e, &at(&[a.clone(), b.clone()], 20), &s);
        assert_eq!(
            shown(go(&mut e, &at(&[a.clone(), b.clone()], 30), &s)).0,
            "2 need you"
        );
        let c = item("c", "desk", 1, Kind::Error);
        assert_eq!(
            go(
                &mut e,
                &with(&[b.clone(), c.clone()], &[], 31, 0, false),
                &s
            ),
            None,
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

    /// A restart keeps what the person was told of (the provider's file, lost at a reboot): a finish told before it is not told again, the
    /// pane's next finish is; an ask kept as such that is an error now is told as one; what is gone leaves the file.
    #[test]
    fn a_restart_keeps_what_was_told() {
        let (mut e, s) = (Engine::default(), settings());
        let d = item("d", "laptop", 1, Kind::Done);
        let a = item("a", "desk", 2, Kind::Asks);
        go(&mut e, &at(std::slice::from_ref(&d), 0), &s);
        shown(go(&mut e, &at(std::slice::from_ref(&d), 10), &s));
        let kept = e.told_changed().expect("d was told");
        assert_eq!(kept, [("d".to_owned(), Kind::Done)]);
        assert_eq!(e.told_changed(), None, "said once");
        // the way out closed it: the new service adopts what was told, nothing on the screen
        let mut e = Engine::default();
        e.adopt_told(on_hosts(kept));
        assert!(
            !e.at_rest(&[]),
            "what was kept is checked against the first poll"
        );
        for now in [100, 110, 500, 1000] {
            assert_eq!(
                go(&mut e, &at(std::slice::from_ref(&d), now), &s),
                None,
                "{now}"
            );
        }
        // the first step said what it adopted, and nothing since: the file follows what goes (audit: the two masked each other)
        assert_eq!(e.told_changed(), Some(vec![("d".to_owned(), Kind::Done)]));
        // it works, and is done again
        go(&mut e, &at(&[], 1001), &s);
        assert_eq!(
            e.told_changed(),
            Some(Vec::new()),
            "gone: the file is bound"
        );
        go(&mut e, &at(std::slice::from_ref(&d), 1002), &s);
        assert_eq!(
            shown(go(&mut e, &at(std::slice::from_ref(&d), 1012), &s)).0,
            "laptop · tab 1 mobile done"
        );
        // an ask on the screen of a service that crashed, an error now: said as one
        let mut e = Engine::default();
        e.adopt(vec!["a".to_owned()], true);
        e.adopt_told(on_hosts(vec![("a".to_owned(), Kind::Asks)]));
        let mut x = a.clone();
        x.kind = Kind::Error;
        assert_eq!(
            shown(go(&mut e, &at(std::slice::from_ref(&x), 0), &s)).0,
            "desk · tab 2 mobile error"
        );
        assert_eq!(e.told_changed(), Some(vec![("a".to_owned(), Kind::Error)]));
        // still an ask on the screen: not said again
        let mut e = Engine::default();
        e.adopt(vec!["a".to_owned()], true);
        e.adopt_told(on_hosts(vec![("a".to_owned(), Kind::Asks)]));
        assert_eq!(go(&mut e, &at(std::slice::from_ref(&a), 0), &s), None);
        assert_eq!(go(&mut e, &at(std::slice::from_ref(&a), 10), &s), None);
        // the way out closed it, and it still asks: nothing of it is on the screen, so it is said again
        let mut e = Engine::default();
        e.adopt_told(on_hosts(vec![("a".to_owned(), Kind::Asks)]));
        go(&mut e, &at(std::slice::from_ref(&a), 0), &s);
        assert_eq!(
            shown(go(&mut e, &at(std::slice::from_ref(&a), 10), &s)).0,
            "desk · tab 2 mobile asks"
        );
    }

    /// The provider's entries with their host, as the service gives them: the tests' keys are their items' hosts' (`item`).
    fn on_hosts(told: Vec<(String, Kind)>) -> Vec<(String, String, Kind)> {
        told.into_iter()
            .map(|(k, kind)| {
                let host = if k == "d" { "laptop" } else { "desk" };
                (host.to_owned(), k, kind)
            })
            .collect()
    }

    /// A host whose first poll after a restart fails (asleep, a timeout) keeps what was kept of it until it answers: its finished sessions
    /// are not told again when it wakes; the next finish is (audit).
    #[test]
    fn a_host_asleep_at_the_restart_keeps_what_was_told() {
        let (mut e, s) = (Engine::default(), settings());
        let d = item("d", "laptop", 1, Kind::Done);
        e.adopt_told(vec![
            ("laptop".to_owned(), "d".to_owned(), Kind::Done),
            ("desk".to_owned(), "g".to_owned(), Kind::Done),
        ]);
        let asleep = ["laptop".to_owned()];
        let first = Input {
            items: &[],
            stale: &[],
            unanswered: &asleep,
            now: 0,
            minute: 12 * 60,
            away: true,
        };
        assert_eq!(go(&mut e, &first, &s), None);
        assert_eq!(
            e.told_changed(),
            Some(vec![("d".to_owned(), Kind::Done)]),
            "the file keeps the asleep host's; desk answered without g"
        );
        assert!(e.at_rest(&asleep), "nothing to do until it answers");
        assert!(!e.at_rest(&[]), "it answered: what was kept is checked");
        for now in [5, 15, 400] {
            assert_eq!(
                go(&mut e, &at(std::slice::from_ref(&d), now), &s),
                None,
                "{now}"
            );
        }
        go(&mut e, &at(&[], 401), &s);
        assert_eq!(e.told_changed(), Some(Vec::new()));
        go(&mut e, &at(std::slice::from_ref(&d), 402), &s);
        assert_eq!(
            shown(go(&mut e, &at(std::slice::from_ref(&d), 412), &s)).0,
            "laptop · tab 1 mobile done"
        );
    }

    /// After a crash the notification on the screen is adopted, and it is there for its ask: answered, it is closed though the done one it
    /// lists still waits.
    #[test]
    fn an_adopted_ask_answered_closes_it() {
        let (mut e, s) = (Engine::default(), settings());
        let (a, d) = (
            item("a", "desk", 2, Kind::Asks),
            item("d", "laptop", 1, Kind::Done),
        );
        e.adopt(vec!["a".to_owned(), "d".to_owned()], true);
        e.adopt_told(on_hosts(vec![
            ("a".to_owned(), Kind::Asks),
            ("d".to_owned(), Kind::Done),
        ]));
        assert_eq!(go(&mut e, &at(&[a, d.clone()], 0), &s), None);
        assert_eq!(go(&mut e, &at(&[d], 1), &s), Some(Action::Close));
    }

    /// An ask is always counted as needing the person, also when a back line stands for it (audit).
    #[test]
    fn an_ask_in_a_back_line_needs_you() {
        let (mut e, s) = (Engine::default(), settings());
        let stale = ["server".to_owned()];
        let two = [
            item("c", "server", 3, Kind::Asks),
            item("d", "laptop", 2, Kind::Done),
        ];
        go(&mut e, &with(&two, &stale, 0, 0, true), &s);
        match go(&mut e, &at(&two, 10), &s) {
            Some(Action::Show {
                title,
                body,
                critical,
                ..
            }) => {
                assert_eq!(title, "1 needs you · 1 finished");
                assert_eq!(
                    body,
                    "server is back · 1 asks  ✓ laptop · tab 2 mobile done"
                );
                assert!(critical);
            }
            other => panic!("{other:?}"),
        }
    }

    /// Two hosts back whose items all ask: the title says they need the person, not "2 hosts are back"; one host back with an ask and a
    /// finished session says both.
    #[test]
    fn back_lines_alone_say_an_ask() {
        let stale = ["server".to_owned(), "laptop".to_owned()];
        let title_of = |two: &[Item]| {
            let (mut e, s) = (Engine::default(), settings());
            go(&mut e, &with(two, &stale, 0, 0, true), &s);
            match go(&mut e, &at(two, 10), &s) {
                Some(Action::Show { title, .. }) => title,
                other => panic!("{other:?}"),
            }
        };
        let asks = [
            item("c", "server", 3, Kind::Asks),
            item("d", "laptop", 2, Kind::Asks),
        ];
        assert_eq!(title_of(&asks), "2 need you");
        let both = [
            item("c", "server", 3, Kind::Asks),
            item("e", "server", 4, Kind::Done),
            item("d", "laptop", 2, Kind::Asks),
        ];
        assert_eq!(title_of(&both), "2 need you · 1 finished");
        let done = [
            item("c", "server", 3, Kind::Done),
            item("d", "laptop", 2, Kind::Done),
        ];
        assert_eq!(
            title_of(&done),
            "2 finished",
            "done items are listed, not in the back lines"
        );
    }

    /// The session's name is another machine's: lookalikes and the cut, as the window's.
    #[test]
    fn a_session_name_is_made_plain() {
        let mut i = item("k", "host-a", 0, Kind::Asks);
        i.apart = daneel_core::place::Apart::Session;
        i.session = "<b>s&".into();
        assert!(what(&i).contains("‹b›s+:0"), "{}", what(&i));
        i.session = "s".repeat(30);
        assert!(
            what(&i).contains(&format!("{}…:0", "s".repeat(24))),
            "{}",
            what(&i)
        );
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

    /// What a busy fleet is told in an hour: 20 panes, each working and then done (unseen, about 7 at any time) every eight minutes or so;
    /// with `asks`, two of them ask for a minute instead. The notifications for an ask, the others, and how many times a pane asked.
    fn busy_hour(s: &Settings, asks: bool) -> (usize, usize, usize) {
        let mut e = Engine::default();
        let (mut urgent, mut done, mut asked) = (0, 0, 0);
        let mut waits: HashMap<String, i64> = HashMap::new();
        for now in 0..3600 {
            let mut items = Vec::new();
            for p in 0..20_i64 {
                let period = 440 + 7 * p;
                let after = (now + 131 * p) % period - period * 65 / 100;
                let kind = if asks && p % 10 == 0 {
                    Kind::Asks
                } else {
                    Kind::Done
                };
                if after >= 0 && (kind == Kind::Done || after < 60) {
                    items.push(item(&format!("p{p:02}"), "laptop", p, kind));
                }
            }
            waits.retain(|k, _| items.iter().any(|i| i.key == *k));
            let a = e.step(&at(&items, now), s);
            let news = e.applied();
            for i in items.iter().filter(|i| i.kind == Kind::Asks) {
                let since = *waits.entry(i.key.clone()).or_insert_with(|| {
                    asked += 1;
                    now
                });
                assert_eq!(
                    news.contains(&i.key),
                    now - since == s.delay_s,
                    "{} at {now}: told once, delay_s after it asked",
                    i.key
                );
            }
            match a {
                Some(Action::Show { critical: true, .. }) => urgent += 1,
                Some(Action::Show { .. }) => done += 1,
                _ => {}
            }
        }
        (urgent, done, asked)
    }

    /// Seen on a desktop with 20 sessions: 190 notifications in 58 minutes, most of them for sessions told already (this fleet: 280 on the old
    /// rules). Now 3600 / done_group_s at most for done items, and one for each ask, on time.
    #[test]
    fn a_busy_hour_is_bounded() {
        let mut s = settings();
        let (urgent, done, _) = busy_hour(&s, false);
        assert_eq!((urgent, done), (0, 12));
        let (urgent, done, asked) = busy_hour(&s, true);
        assert!(
            asked > 10 && urgent == asked && done <= 12,
            "{urgent} {done} {asked}"
        );
        s.done_group_s = 0;
        let (_, done, _) = busy_hour(&s, false);
        assert!(done > 100, "0: each as it comes: {done}");
    }

    /// A done item is told once per finish: not with the next ones, not after a client looked at it or its host was away; its pane's next
    /// finish is told. Within done_group_s of the last one they are collected.
    #[test]
    fn done_is_told_once_and_collected() {
        let (mut e, s) = (Engine::default(), settings());
        let d = |k: &str| item(k, "laptop", 1, Kind::Done);
        go(&mut e, &at(&[d("a")], 0), &s);
        assert_eq!(
            shown(go(&mut e, &at(&[d("a")], 10), &s)).0,
            "laptop · tab 1 mobile done",
            "the first is not held"
        );
        let all = [d("a"), d("b"), d("c")];
        for now in 11..310 {
            assert_eq!(go(&mut e, &at(&all, now), &s), None, "{now}");
        }
        let (title, body) = shown(go(&mut e, &at(&all, 310), &s));
        assert_eq!(title, "2 finished", "a was told");
        assert_eq!(
            body,
            "✓ laptop · tab 1 mobile done  ✓ laptop · tab 1 mobile done"
        );
        // looked at, and its host stale and back: the same finish
        let mut seen = d("a");
        seen.watched = true;
        go(&mut e, &at(&[seen, d("b"), d("c")], 700), &s);
        assert_eq!(go(&mut e, &at(&all, 720), &s), None);
        let stale = ["laptop".to_owned()];
        assert_eq!(
            go(&mut e, &with(&all, &stale, 721, 0, true), &s),
            Some(Action::Close)
        );
        assert_eq!(go(&mut e, &at(&all, 722), &s), None);
        // it works, and is done again
        go(&mut e, &at(&[d("b"), d("c")], 730), &s);
        go(&mut e, &at(&all, 740), &s);
        let a = e.step(&at(&all, 750), &s);
        assert_eq!(e.applied(), ["a"]);
        assert_eq!(shown(a).0, "laptop · tab 1 mobile done");
        // seen: closed, though b and c, which it did not list, still wait; all gone: nothing is remembered
        assert_eq!(
            go(&mut e, &at(&[d("b"), d("c")], 760), &s),
            Some(Action::Close)
        );
        assert!(!e.at_rest(&[]), "b and c were told");
        assert_eq!(go(&mut e, &at(&[], 761), &s), None);
        assert!(e.at_rest(&[]));
    }

    /// Done items neither delay an ask nor show it again: those that come while it is on the screen are told with the next ask or when it is
    /// gone. An error may stay for days: they are listed with it, no more often than done_group_s.
    #[test]
    fn an_ask_and_the_done_ones() {
        let (mut e, s) = (Engine::default(), settings());
        let d = |k: &str| item(k, "laptop", 1, Kind::Done);
        let (a, b) = (
            item("a", "desk", 4, Kind::Asks),
            item("b", "desk", 5, Kind::Asks),
        );
        go(&mut e, &at(&[d("d")], 0), &s);
        go(&mut e, &at(&[d("d"), a.clone()], 10), &s);
        assert_eq!(
            shown(go(&mut e, &at(&[d("d"), a.clone()], 20), &s)).0,
            "1 needs you · 1 finished",
            "10 s after a done one"
        );
        let more = [d("d"), d("e"), d("f"), a.clone()];
        for now in [21, 40, 400, 4000] {
            assert_eq!(go(&mut e, &at(&more, now), &s), None, "{now}");
        }
        // the next ask lists all that waits, three by name
        let more = [d("d"), d("e"), d("f"), a.clone(), b.clone()];
        go(&mut e, &at(&more, 4001), &s);
        assert_eq!(
            shown(go(&mut e, &at(&more, 4011), &s)),
            (
                "2 need you · 3 finished".into(),
                "! desk · tab 5 mobile asks  ! desk · tab 4 mobile asks  ✓ laptop · tab 1 mobile done  +2 more".into()
            )
        );
        // answered: closed, and what came meanwhile is told when it is due
        let left = [d("d"), d("e"), d("f"), d("g")];
        go(&mut e, &at(&more, 4012), &s);
        assert_eq!(go(&mut e, &at(&left, 4013), &s), Some(Action::Close));
        assert_eq!(go(&mut e, &at(&left, 4310), &s), None);
        assert_eq!(
            shown(go(&mut e, &at(&left, 4311), &s)).0,
            "laptop · tab 1 mobile done",
            "g: d, e and f were told"
        );
        // an error on the screen
        let (mut e, x) = (Engine::default(), item("x", "desk", 1, Kind::Error));
        go(&mut e, &at(std::slice::from_ref(&x), 0), &s);
        go(&mut e, &at(std::slice::from_ref(&x), 10), &s);
        go(&mut e, &at(&[x.clone(), d("d")], 20), &s);
        assert_eq!(
            shown(go(&mut e, &at(&[x.clone(), d("d")], 30), &s)).0,
            "1 needs you · 1 finished"
        );
        let two = [x.clone(), d("d"), d("e")];
        for now in 31..330 {
            assert_eq!(go(&mut e, &at(&two, now), &s), None, "{now}");
        }
        assert_eq!(
            shown(go(&mut e, &at(&two, 330), &s)).0,
            "1 needs you · 2 finished"
        );
    }

    /// The body names three items at most, the ones it is sent for first in their kind.
    #[test]
    fn the_body_names_three() {
        let (mut e, s) = (Engine::default(), settings());
        let mut items: Vec<Item> = (0..4)
            .map(|n| item(&format!("a{n}"), "desk", n, Kind::Asks))
            .collect();
        go(&mut e, &at(&items[..3], 0), &s);
        assert_eq!(
            shown(go(&mut e, &at(&items[..3], 10), &s)),
            (
                "3 need you".into(),
                "! desk · tab 0 mobile asks  ! desk · tab 1 mobile asks  ! desk · tab 2 mobile asks"
                    .into()
            )
        );
        items.extend((0..5).map(|n| item(&format!("d{n}"), "laptop", n, Kind::Done)));
        go(&mut e, &at(&items, 20), &s);
        assert_eq!(
            shown(go(&mut e, &at(&items, 30), &s)),
            (
                "4 need you · 5 finished".into(),
                "! desk · tab 3 mobile asks  ! desk · tab 0 mobile asks  ! desk · tab 1 mobile asks  +6 more"
                    .into()
            )
        );
    }

    /// A host back with done items alone is no line of its own: they are collected as any other.
    #[test]
    fn a_host_back_with_done_items_alone() {
        let (mut e, s) = (Engine::default(), settings());
        let stale = ["server".to_owned()];
        let two = [
            item("a", "server", 1, Kind::Done),
            item("b", "server", 2, Kind::Done),
        ];
        go(&mut e, &with(&two, &stale, 0, 0, true), &s);
        assert_eq!(shown(go(&mut e, &at(&two, 1), &s)).0, "2 finished");
        for now in (2..3600).step_by(2) {
            go(&mut e, &with(&two, &stale, now, 0, true), &s);
            assert_eq!(go(&mut e, &at(&two, now + 1), &s), None, "{now}");
        }
        // with an ask it is the line, the done ones in its count
        let mut three = two.to_vec();
        three.push(item("c", "server", 3, Kind::Asks));
        go(&mut e, &with(&three, &stale, 4000, 0, true), &s);
        assert_eq!(
            shown(go(&mut e, &at(&three, 4001), &s)).0,
            "server is back · 1 asks, 2 done"
        );
    }

    /// Ctrl-Z then fg: a shell in front meanwhile (the item `ended`, its last word kept), then the agent again with the same word: the ask
    /// told before it is not told again. Negatives: the same steps with the pane gone instead of ended (as before the fix) tell it again;
    /// back with another kind, or busy in between, is told; one never told before the spell is told after it.
    #[test]
    fn an_ask_back_from_an_ended_spell_is_not_told_again() {
        let s = settings();
        let a = item("a", "laptop", 4, Kind::Asks);
        let mut stopped = a.clone();
        stopped.ended = true;
        let told = |e: &mut Engine| {
            go(e, &at(std::slice::from_ref(&a), 0), &s);
            assert_eq!(
                shown(go(e, &at(std::slice::from_ref(&a), 10), &s)).0,
                "laptop · tab 4 mobile asks"
            );
        };
        // the spell closes what it was told in (it reads as ended), and nothing is said after fg
        let mut e = Engine::default();
        told(&mut e);
        assert_eq!(
            go(&mut e, &at(std::slice::from_ref(&stopped), 11), &s),
            Some(Action::Close)
        );
        for now in 12..300 {
            assert_eq!(
                go(&mut e, &at(std::slice::from_ref(&stopped), now), &s),
                None,
                "{now}"
            );
        }
        assert!(!e.at_rest(&[]), "what was told is kept through the spell");
        for now in 300..600 {
            assert_eq!(
                go(&mut e, &at(std::slice::from_ref(&a), now), &s),
                None,
                "{now}"
            );
        }
        // negative: gone instead of ended forgets it, and the same ask is told again
        let mut e = Engine::default();
        told(&mut e);
        go(&mut e, &at(&[], 11), &s);
        go(&mut e, &at(std::slice::from_ref(&a), 300), &s);
        assert_eq!(
            shown(go(&mut e, &at(std::slice::from_ref(&a), 310), &s)).0,
            "laptop · tab 4 mobile asks"
        );
        // back as an error: told once it has waited
        let mut e = Engine::default();
        told(&mut e);
        go(&mut e, &at(std::slice::from_ref(&stopped), 11), &s);
        let x = item("a", "laptop", 4, Kind::Error);
        assert_eq!(go(&mut e, &at(std::slice::from_ref(&x), 300), &s), None);
        assert_eq!(
            shown(go(&mut e, &at(std::slice::from_ref(&x), 310), &s)).0,
            "laptop · tab 4 mobile error"
        );
        // busy after fg (answered), then an ask: a new one
        let mut e = Engine::default();
        told(&mut e);
        go(&mut e, &at(std::slice::from_ref(&stopped), 11), &s);
        go(&mut e, &at(&[], 300), &s);
        assert!(e.at_rest(&[]));
        go(&mut e, &at(std::slice::from_ref(&a), 301), &s);
        assert_eq!(
            shown(go(&mut e, &at(std::slice::from_ref(&a), 311), &s)).0,
            "laptop · tab 4 mobile asks"
        );
        // a restart during the spell: what the service before told of the ended pane is taken as told, and nothing is said after fg
        let restarted = |kept: bool| {
            let mut e = Engine::default();
            if kept {
                e.adopt_told(vec![("laptop".to_owned(), "a".to_owned(), Kind::Asks)]);
            }
            for now in 0..300 {
                assert_eq!(
                    go(&mut e, &at(std::slice::from_ref(&stopped), now), &s),
                    None,
                    "{now}"
                );
            }
            (300..600)
                .filter_map(|now| go(&mut e, &at(std::slice::from_ref(&a), now), &s))
                .count()
        };
        assert_eq!(restarted(true), 0);
        // negative: nothing kept from before, and the ask is told
        assert_eq!(restarted(false), 1);
        // stopped inside the delay, never told: told after fg once it has waited
        let mut e = Engine::default();
        go(&mut e, &at(std::slice::from_ref(&a), 0), &s);
        go(&mut e, &at(std::slice::from_ref(&stopped), 5), &s);
        go(&mut e, &at(std::slice::from_ref(&a), 300), &s);
        assert_eq!(
            shown(go(&mut e, &at(std::slice::from_ref(&a), 310), &s)).0,
            "laptop · tab 4 mobile asks"
        );
    }
}
