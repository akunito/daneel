//! Board 47's "missed" list: what the service showed as a toast or sent to the desktop, newest first, for the panel's `N`. In the service's
//! memory only: a restart forgets it (DECISION d5e-missed). Beside them what an action that ended out of sight said (Move here's outcome): the
//! line shows it short, the panel all of it.

use daneel_core::state::AgentState;
use daneel_infra::notify::Kind;
use daneel_json::Value;
use daneel_proto::Reply;

/// The oldest go past this.
pub const MAX: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// For the panel's clear: an entry made while the list was open has another one.
    pub id: u64,
    pub host: String,
    pub server: (u32, u64),
    pub pane: u32,
    pub window: i64,
    pub session: String,
    pub name: String,
    pub kind: Kind,
    /// Unix seconds.
    pub at: i64,
    /// A poll saw the item out of `kind` since (answered, idle): the same kind again is a new event, not this one.
    pub left: bool,
    /// Set: this is not the pane's state but what an action on it said, and only the panel's having shown it takes it away.
    pub told: Option<Told>,
}

/// An outcome: `short` for a line, `whole` to be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub short: String,
    pub whole: String,
}

pub struct List {
    next: u64,
    /// Newest first.
    items: Vec<Entry>,
}

impl Entry {
    fn same_pane(&self, e: &Entry) -> bool {
        self.host == e.host && self.server == e.server && self.pane == e.pane
    }

    /// The entry of that pane's state (`e`'s pane).
    fn of_state(&self, e: &Entry) -> bool {
        self.told.is_none() && self.same_pane(e)
    }
}

pub fn kind_word(k: Kind) -> &'static str {
    match k {
        Kind::Asks => "asks",
        Kind::Error => "error",
        Kind::Done => "done",
    }
}

/// What a pane's state is called in `now`, by believe; an agent that has no mark is idle, one that ended is gone.
fn state_word(p: &daneel_proto::Pane) -> &'static str {
    let b = daneel_core::state::believe(p);
    if b.degree == daneel_core::state::Degree::Ended {
        return "gone";
    }
    match b.state {
        Some(AgentState::Blocked(_)) => "asks",
        Some(AgentState::Error) => "error",
        Some(AgentState::Done) => "done",
        Some(AgentState::Working) => "working",
        Some(AgentState::Idle) | None => "idle",
    }
}

/// The key the notification engine knows an item by, and the parts of it back.
pub fn item_key(host: &str, server: (u32, u64), pane: u32) -> String {
    format!("{host} {}.{} %{pane}", server.0, server.1)
}

pub fn parse_key(key: &str) -> Option<(&str, (u32, u64), u32)> {
    let mut f = key.split(' ');
    let (host, server, pane, None) = (f.next()?, f.next()?, f.next()?, f.next()) else {
        return None;
    };
    let (pid, start) = server.split_once('.')?;
    Some((
        host,
        (pid.parse().ok()?, start.parse().ok()?),
        pane.strip_prefix('%')?.parse().ok()?,
    ))
}

impl Default for List {
    fn default() -> Self {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        Self::seeded(ms)
    }
}

/// `HOST/PID-START/PANE` (a view tab's `@daneel_target`).
fn split_target(t: &str) -> Option<(&str, u32, u64, u32)> {
    let (host, rest) = t.split_once('/')?;
    let (server, pane) = rest.split_once('/')?;
    let (pid, start) = server.split_once('-')?;
    Some((
        host,
        pid.parse().ok()?,
        start.parse().ok()?,
        pane.parse().ok()?,
    ))
}

impl List {
    /// Ids start from the service's start time in milliseconds: a panel left open over a restart sends the old ids, and they must not hit the
    /// new entries (they are about 13 digits long).
    pub fn seeded(ms: u64) -> Self {
        List {
            next: ms,
            items: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.items
    }

    /// One entry per pane. The same event (that pane, that kind, never left since) keeps its entry, its id, its time and its place: a toast and
    /// the desktop notification ~10 s later both list one ask, and a list that moved under the panel's cursor sent Enter to another pane (F0).
    pub fn add(&mut self, e: Entry) {
        if let Some(o) = self.items.iter_mut().find(|o| o.of_state(&e))
            && o.kind == e.kind
            && !o.left
        {
            o.window = e.window;
            o.name = e.name;
            o.session = e.session;
            return;
        }
        self.items.retain(|o| !o.of_state(&e));
        self.insert(e);
    }

    /// What an action on that pane said, beside the pane's own entry and beside what an earlier one said, which is unread; the same words again
    /// are one entry, the newer.
    pub fn tell(&mut self, e: Entry) {
        self.items
            .retain(|o| o.told.is_none() || o.told != e.told || !o.same_pane(&e));
        self.insert(e);
    }

    fn insert(&mut self, mut e: Entry) {
        self.next += 1;
        e.id = self.next;
        e.left = false;
        self.items.insert(0, e);
        self.items.truncate(MAX);
    }

    pub fn add_all(&mut self, e: Option<Entry>) {
        if let Some(e) = e {
            self.add(e);
        }
    }

    /// The rule of "seen", as the service already has it: a client shows the item's window; or a done one that no longer is (the panel's `x`,
    /// Mark seen or `daneel seen` took its mark). One that was answered (an ask now working) stays, with its state now, as does one whose pane
    /// is gone.
    pub fn seen(&mut self, host: &str, r: &Reply) {
        if self.items.is_empty() {
            return;
        }
        let server = r.server.as_ref().map(|s| (s.pid, s.start_time));
        self.items.retain_mut(|e| {
            if e.told.is_some() || e.host != host || Some(e.server) != server {
                return true;
            }
            let Some(p) = r.panes.iter().find(|p| p.pane_id == e.pane) else {
                return true;
            };
            let shown = r
                .panes
                .iter()
                .any(|q| q.window_id == p.window_id && q.window_active && q.attached > 0);
            let now = state_word(p);
            let unmarked = e.kind == Kind::Done && now == "idle";
            // gone (an ended agent: Ctrl-Z too) is not a leave: back with the same word, it is the same event
            if now != kind_word(e.kind) && now != "gone" {
                e.left = true;
            }
            !(shown || unmarked)
        });
    }

    /// A client shows a view tab of the item's pane (its `@daneel_target`, `HOST/PID-START/PANE`): another machine's pane that a person
    /// looks at is seen, though that machine's snapshot says nobody does.
    pub fn seen_by_target(&mut self, targets: &[&str]) {
        // each target split once; the entries are compared field by field
        let parsed: Vec<(&str, u32, u64, u32)> =
            targets.iter().filter_map(|t| split_target(t)).collect();
        if parsed.is_empty() {
            return;
        }
        self.items.retain(|e| {
            e.told.is_some()
                || !parsed
                    .iter()
                    .any(|&(h, p, s, n)| h == e.host && (p, s) == e.server && n == e.pane)
        });
    }

    /// Whether an entry that a look at its pane takes away belongs to a host that `local` does not call this machine's.
    pub fn has_remote(&self, local: impl Fn(&str) -> bool) -> bool {
        self.items
            .iter()
            .any(|e| e.told.is_none() && !local(&e.host))
    }

    /// The entries the panel showed, by id.
    pub fn clear(&mut self, ids: &[u64]) {
        self.items.retain(|e| !ids.contains(&e.id));
    }

    /// The item's state today, or "gone": its host not answering with the same server, or the pane not in it.
    pub fn now_in(e: &Entry, r: Option<&Reply>) -> &'static str {
        let Some(r) = r else { return "gone" };
        if r.server.as_ref().map(|s| (s.pid, s.start_time)) != Some(e.server) {
            return "gone";
        }
        r.panes
            .iter()
            .find(|p| p.pane_id == e.pane)
            .map_or("gone", |p| state_word(p))
    }

    /// Whether the last answer says the pane is no longer what the entry says: a notification takes seconds to be shown, and an ask answered
    /// meanwhile is not made anew on top (audit A10). No answer says nothing.
    pub fn over(e: &Entry, r: Option<&Reply>) -> bool {
        r.is_some() && Self::now_in(e, r) != kind_word(e.kind)
    }

    /// The panel's `missed`: `reply_of` gives the last answer of a host by its name.
    pub fn to_json<'a>(&self, reply_of: impl Fn(&str) -> Option<&'a Reply>) -> Value {
        Value::Array(
            self.items
                .iter()
                .map(|e| {
                    let told = |f: fn(&Told) -> &str| {
                        e.told.as_ref().map_or(Value::Null, |t| Value::from(f(t)))
                    };
                    Value::object([
                        ("id", Value::Int(e.id as i64)),
                        ("host", Value::from(e.host.as_str())),
                        (
                            "server",
                            Value::object([
                                ("pid", Value::Int(i64::from(e.server.0))),
                                ("start_time", Value::Int(e.server.1 as i64)),
                            ]),
                        ),
                        ("pane", Value::Int(i64::from(e.pane))),
                        ("window", Value::Int(e.window)),
                        ("session", Value::from(e.session.as_str())),
                        ("name", Value::from(e.name.as_str())),
                        ("kind", Value::from(kind_word(e.kind))),
                        ("at", Value::Int(e.at)),
                        ("now", Value::from(Self::now_in(e, reply_of(&e.host)))),
                        ("short", told(|t| &t.short)),
                        ("whole", told(|t| &t.whole)),
                    ])
                })
                .collect(),
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use daneel_proto::{Agent, Pane, Server};

    pub(crate) fn pane(id: u32, window: u32, state: &str, shown: bool) -> Pane {
        Pane {
            session: "s".into(),
            window_index: window,
            window_id: window,
            pane_id: id,
            window_name: "mobile".into(),
            command: "claude".into(),
            state: state.into(),
            claude_session: String::new(),
            opencode_session: String::new(),
            window_active: shown,
            pane_active: true,
            attached: u32::from(shown),
            activity: 0,
            path: "/tmp".into(),
            title: String::new(),
            dead: false,
            agent_start: None,
            front_alone: None,
            question: None,
            roles: None,
            group: None,
        }
    }

    pub(crate) fn reply(start: u64, panes: Vec<Pane>) -> Reply {
        Reply {
            agent: Agent {
                version: "t".into(),
                capabilities: Vec::new(),
            },
            server: Some(Server {
                pid: 7,
                start_time: start,
                version: "3.7b".into(),
            }),
            panes,
            rejected: 0,
            usage: Vec::new(),
            found: Vec::new(),
            unread: None,
            limits: None,
        }
    }

    /// Hand check (F0): a toast made the entry and the desktop notification listed the same ask ~10 s later; the entry was made again, moved
    /// to the top, and the panel's list slid under its cursor. The same event keeps its entry, its id, its time and its place.
    #[test]
    fn the_same_event_keeps_its_entry_and_its_place() {
        let mut l = List::default();
        l.add(entry("host-a", 1, Kind::Asks, 10));
        l.add(entry("host-a", 2, Kind::Asks, 12));
        let before: Vec<(u32, u64, i64)> = l.items.iter().map(|e| (e.pane, e.id, e.at)).collect();
        // the notification lists pane 1's ask again, later
        l.add(entry("host-a", 1, Kind::Asks, 20));
        let after: Vec<(u32, u64, i64)> = l.items.iter().map(|e| (e.pane, e.id, e.at)).collect();
        assert_eq!(before, after);
        // another kind is another event: it is new and goes first
        l.add(entry("host-a", 1, Kind::Error, 30));
        assert_eq!(l.items[0].pane, 1);
        assert_eq!(l.items[0].kind, Kind::Error);
        assert_eq!(l.items.len(), 2);
    }

    #[test]
    fn an_ask_answered_meanwhile_is_over() {
        let e = entry("host-a", 1, Kind::Asks, 10);
        let r = |s: &str| reply(100, vec![pane(1, 4, s, false)]);
        assert!(!List::over(&e, Some(&r("blocked"))));
        assert!(List::over(&e, Some(&r("busy"))));
        assert!(List::over(&e, Some(&reply(100, Vec::new()))), "gone");
        assert!(!List::over(&e, None));
    }

    /// The same kind after the item left it (answered, then asks again) is a new event.
    #[test]
    fn an_ask_after_an_answer_is_a_new_entry() {
        let mut l = List::default();
        l.add(entry("host-a", 1, Kind::Asks, 10));
        l.add(entry("host-a", 2, Kind::Asks, 12));
        let first = l.items.iter().find(|e| e.pane == 1).map(|e| e.id);
        // answered: the poll sees it working
        l.seen(
            "host-a",
            &reply(
                100,
                vec![pane(1, 4, "busy", false), pane(2, 5, "blocked", false)],
            ),
        );
        l.add(entry("host-a", 1, Kind::Asks, 40));
        assert_eq!(l.items[0].pane, 1, "moved up");
        assert_ne!(Some(l.items[0].id), first, "a new id");
        assert_eq!(l.items[0].at, 40);
    }

    /// Ctrl-Z then fg: a shell in front meanwhile (believe: ended, "gone") is no leave, and the same ask after it keeps its entry. Negative:
    /// answered meanwhile (busy, the agent in front), the ask after it is a new entry.
    #[test]
    fn an_ask_back_from_ctrl_z_keeps_its_entry() {
        let mut l = List::default();
        l.add(entry("host-a", 1, Kind::Asks, 10));
        let id = l.items[0].id;
        let mut stopped = pane(1, 4, "blocked", false);
        (stopped.command, stopped.agent_start) = ("bash".into(), Some(false));
        l.seen("host-a", &reply(100, vec![stopped]));
        l.add(entry("host-a", 1, Kind::Asks, 40));
        assert_eq!((l.items[0].id, l.items[0].at), (id, 10));
        l.seen("host-a", &reply(100, vec![pane(1, 4, "busy", false)]));
        l.add(entry("host-a", 1, Kind::Asks, 50));
        assert_ne!(l.items[0].id, id);
    }

    fn entry(host: &str, pane: u32, kind: Kind, at: i64) -> Entry {
        Entry {
            id: 0,
            host: host.into(),
            server: (7, 100),
            pane,
            window: 4,
            session: "main".into(),
            name: "mobile".into(),
            kind,
            at,
            left: false,
            told: None,
        }
    }

    /// What an action said is not the pane's state: a look at the pane there (host-b's own client, a view here) and an ask of the same pane
    /// leave it, a second outcome of that pane takes its place, and only the panel's clear takes it away. Negative: the pane's own entry
    /// beside it goes with the look.
    #[test]
    fn what_an_action_said_stays_until_it_was_read() {
        let told = |whole: &str| Entry {
            told: Some(Told {
                short: "nothing opened here".into(),
                whole: whole.into(),
            }),
            ..entry("host-a", 1, Kind::Error, 20)
        };
        let mut l = List::default();
        l.add(entry("host-a", 1, Kind::Asks, 10));
        l.tell(told("first"));
        assert_eq!(l.len(), 2, "beside the pane's own");
        l.add(entry("host-a", 1, Kind::Error, 30));
        assert_eq!(l.len(), 2, "an error of the pane replaces its ask only");
        l.seen("host-a", &reply(100, vec![pane(1, 4, "error", true)]));
        assert_eq!(l.len(), 1);
        l.seen_by_target(&["host-a/7-100/1"]);
        assert!(!l.has_remote(|_| false), "no look is asked for it");
        // another failure of that pane does not take the unread one away; the same words again are one entry
        l.tell(told("second"));
        l.tell(told("second"));
        let whole: Vec<_> = l
            .items
            .iter()
            .filter_map(|e| e.told.as_ref().map(|t| t.whole.as_str()))
            .collect();
        assert_eq!(whole, ["second", "first"]);
        l.clear(&[l.items[0].id]);
        assert_eq!(l.len(), 1, "each is cleared by itself");
    }

    #[test]
    fn keys_go_there_and_back() {
        let k = item_key("host-a", (7, 100), 12);
        assert_eq!(parse_key(&k), Some(("host-a", (7, 100), 12)));
        assert_eq!(parse_key("host-a 7.100"), None);
        assert_eq!(parse_key("host-a 7.100 12"), None);
    }

    #[test]
    fn a_newer_entry_for_the_item_replaces_and_rises() {
        let mut l = List::default();
        l.add(entry("host-a", 1, Kind::Asks, 10));
        l.add(entry("host-a", 2, Kind::Error, 20));
        l.add(entry("host-b", 1, Kind::Asks, 30));
        l.add(entry("host-a", 1, Kind::Done, 40));
        let got: Vec<_> = l
            .entries()
            .iter()
            .map(|e| (&*e.host, e.pane, e.kind, e.at))
            .collect();
        assert_eq!(
            got,
            [
                ("host-a", 1, Kind::Done, 40),
                ("host-b", 1, Kind::Asks, 30),
                ("host-a", 2, Kind::Error, 20),
            ]
        );
    }

    #[test]
    fn at_most_fifty_and_the_oldest_go() {
        let mut l = List::default();
        for p in 0..60 {
            l.add(entry("host-a", p, Kind::Asks, i64::from(p)));
        }
        assert_eq!(l.len(), MAX);
        assert_eq!(l.entries()[0].pane, 59);
        assert_eq!(l.entries()[MAX - 1].pane, 10);
    }

    #[test]
    fn seen_when_a_client_shows_the_window() {
        let mut l = List::default();
        l.add(entry("host-a", 1, Kind::Asks, 10));
        l.add(entry("host-a", 2, Kind::Asks, 11));
        // pane 1 asks, nobody looks; pane 2's window is shown
        l.seen(
            "host-a",
            &reply(
                100,
                vec![pane(1, 4, "blocked", false), pane(2, 5, "blocked", true)],
            ),
        );
        let left: Vec<u32> = l.entries().iter().map(|e| e.pane).collect();
        assert_eq!(left, [1]);
        // another host's answer touches nothing
        l.seen("host-b", &reply(100, vec![pane(1, 4, "blocked", true)]));
        assert_eq!(l.len(), 1);
    }

    #[test]
    fn a_done_one_is_seen_when_its_mark_goes_not_when_it_works() {
        let mut l = List::default();
        l.add(entry("host-a", 1, Kind::Done, 10));
        l.add(entry("host-a", 2, Kind::Done, 11));
        l.seen(
            "host-a",
            &reply(100, vec![pane(1, 4, "", false), pane(2, 5, "busy", false)]),
        );
        let left: Vec<u32> = l.entries().iter().map(|e| e.pane).collect();
        assert_eq!(left, [2]);
    }

    #[test]
    fn an_answered_ask_stays_with_its_state_now_and_gone_is_gone() {
        let mut l = List::default();
        l.add(entry("host-a", 1, Kind::Asks, 10));
        l.add(entry("host-a", 2, Kind::Asks, 11));
        let r = reply(100, vec![pane(1, 4, "busy", false)]);
        l.seen("host-a", &r);
        assert_eq!(l.len(), 2);
        let now: Vec<_> = l
            .entries()
            .iter()
            .map(|e| List::now_in(e, Some(&r)))
            .collect();
        assert_eq!(now, ["gone", "working"]);
        // another tmux server: every pane number is another pane
        let other = reply(200, vec![pane(1, 4, "blocked", true)]);
        l.seen("host-a", &other);
        assert_eq!(l.len(), 2);
        assert_eq!(List::now_in(&l.entries()[1], Some(&other)), "gone");
        assert_eq!(List::now_in(&l.entries()[1], None), "gone");
    }

    #[test]
    fn cleared_by_ids_an_entry_made_meanwhile_stays() {
        let mut l = List::default();
        l.add(entry("host-a", 1, Kind::Asks, 10));
        l.add(entry("host-a", 2, Kind::Asks, 11));
        let shown: Vec<u64> = l.entries().iter().map(|e| e.id).collect();
        l.add(entry("host-a", 3, Kind::Error, 12));
        // the same event again while the list was open is the entry that was shown (F0): it goes with them
        l.add(entry("host-a", 1, Kind::Asks, 13));
        // a new event of a shown pane (answered, asks again) has a new id: it stays
        l.seen("host-a", &reply(100, vec![pane(2, 5, "busy", false)]));
        l.add(entry("host-a", 2, Kind::Asks, 14));
        l.clear(&shown);
        let left: Vec<u32> = l.entries().iter().map(|e| e.pane).collect();
        assert_eq!(left, [2, 3]);
    }

    #[test]
    fn a_view_tab_of_the_pane_is_seen() {
        let mut l = List::default();
        l.add(entry("host-b", 1, Kind::Asks, 10));
        l.add(entry("host-b", 2, Kind::Asks, 11));
        l.seen_by_target(&[]);
        l.seen_by_target(&["host-b/7-99/1", "host-a/7-100/2", "host-b/7-100/3"]);
        assert_eq!(l.len(), 2, "another server, another host, another pane");
        l.seen_by_target(&["host-a/7-100/2", "host-b/7-100/1"]);
        let left: Vec<u32> = l.entries().iter().map(|e| e.pane).collect();
        assert_eq!(left, [2]);
    }

    #[test]
    fn only_another_machines_entries_need_the_view_tabs() {
        let mut l = List::default();
        assert!(!l.has_remote(|_| true));
        l.add(entry("host-c", 1, Kind::Asks, 1));
        assert!(!l.has_remote(|h| h == "host-c"));
        l.add(entry("host-b", 1, Kind::Asks, 2));
        assert!(l.has_remote(|h| h == "host-c"));
    }

    #[test]
    fn a_target_that_is_not_one_matches_nothing() {
        let mut l = List::default();
        l.add(entry("host-b", 1, Kind::Asks, 1));
        l.seen_by_target(&[
            "",
            "host-b",
            "host-b/7-100",
            "host-b/x-100/1",
            "host-b/7-100/x",
        ]);
        assert_eq!(l.len(), 1);
        l.seen_by_target(&["host-b/7-100/1"]);
        assert_eq!(l.len(), 0);
    }

    #[test]
    fn ids_of_a_later_service_are_above_those_of_an_earlier_one() {
        let mut old = List::seeded(1_800_000_000_000);
        for p in 0..50 {
            old.add(entry("host-a", p, Kind::Asks, 1));
        }
        let top = old.entries().iter().map(|e| e.id).max().expect("some");
        // restarted a second later: the old panel's clear hits nothing
        let mut new = List::seeded(1_800_000_001_000);
        new.add(entry("host-a", 1, Kind::Asks, 2));
        assert!(new.entries()[0].id > top);
        // and a list that starts now is past any of an earlier run, which had a smaller clock reading
        let mut now = List::default();
        now.add(entry("host-a", 1, Kind::Asks, 3));
        assert!(now.entries()[0].id > 1_700_000_000_000);
        let old_ids: Vec<u64> = old.entries().iter().map(|e| e.id).collect();
        new.clear(&old_ids);
        assert_eq!(new.len(), 1);
    }

    #[test]
    fn the_json_has_what_the_panel_reads() {
        let mut l = List::default();
        l.add(entry("host-a", 1, Kind::Asks, 10));
        let r = reply(100, vec![pane(1, 4, "busy", false)]);
        let v = l.to_json(|h| (h == "host-a").then_some(&r));
        let e = &v.as_array().expect("array")[0];
        assert_eq!(e.get("now").and_then(Value::as_str), Some("working"));
        assert_eq!(e.get("kind").and_then(Value::as_str), Some("asks"));
        assert_eq!(e.get("at").and_then(Value::as_i64), Some(10));
        assert_eq!(e.get("window").and_then(Value::as_i64), Some(4));
    }
}
