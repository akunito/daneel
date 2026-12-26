//! Continue here's list: the Claude sessions the service saw end on a machine, newest first. A clean end takes `@claude_session` off its pane
//! (the person's state hook, SessionEnd), and a tab closed takes the pane, so a session that ended leaves no row: what the service saw before
//! is all there is (measured in a lab with the installed hook, 2026-12-23). In memory only, as the missed list: a restart forgets it, and the
//! panel says since when it knows (`since`). A session that ended while its host did not answer shows when the host answers again.

use daneel_proto::{Reply, SessionId};

/// The oldest of a host go past this: a cap of each host's, so that one host's answers can never push another's entries out (audit).
pub const MAX: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub host: String,
    pub id: SessionId,
    pub window_name: String,
    /// The folder its pane was in, as that host said it (wire.rs `clean`): data from another machine, only carried here; the continue checks it
    /// (contained, real, the same path here) before anything is opened in it.
    pub path: String,
    /// Unix seconds, this machine's clock: the answer that no longer had it.
    pub at: i64,
    /// The group its tab had there, as that host last said it (snapshot4), by the bar's name rule (group.rs name_ok); Continue here opens
    /// the tab in it. None: no group, a refused name, or an agent of before.
    pub group: Option<String>,
}

pub struct List {
    /// Newest first.
    items: Vec<Entry>,
    since: i64,
}

impl List {
    pub fn new(since: i64) -> Self {
        Self {
            items: Vec::new(),
            since,
        }
    }

    /// Unix seconds: what the list knows is what it saw since then.
    pub fn since(&self) -> i64 {
        self.since
    }

    pub fn items(&self) -> &[Entry] {
        &self.items
    }

    /// For the panel: `{"since": S, "items": [{"host", "id", "window_name", "path", "at", "group"}, …]}` (group: a name or null), newest first; an id `live` on any host's last
    /// answer is left out (a host's own `seen` takes only its own answer's).
    pub fn to_json(&self, live: impl Fn(&str) -> bool) -> daneel_json::Value {
        use daneel_json::Value;
        Value::object([
            ("since", Value::from(self.since)),
            (
                "items",
                Value::Array(
                    self.items
                        .iter()
                        .filter(|e| !live(e.id.as_str()))
                        .map(|e| {
                            Value::object([
                                ("host", Value::from(e.host.as_str())),
                                ("id", Value::from(e.id.as_str())),
                                ("window_name", Value::from(e.window_name.as_str())),
                                ("path", Value::from(e.path.as_str())),
                                ("at", Value::from(e.at)),
                                ("group", e.group.as_deref().map_or(Value::Null, Value::from)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }

    /// A good answer `r` of `host`, and the one of that host before it. An id that is on a pane of any answer is live: it leaves the list
    /// (a tmux restored by tmux-resurrect has the same ids again). One that `before` had and `r` has on no pane ended there.
    pub fn seen(&mut self, host: &str, before: Option<&Reply>, r: &Reply, at: i64) {
        // measured (release, 2026-12-23), half of the panes ending at once: the scan per pane with an insert at the front per ended pane
        // took 200 µs an answer at 200 panes and 68 ms at 4096 (MAX_PANES), under the host's lock. Now: the scan below SCAN panes, a
        // sorted list of the ids above (one allocation an answer, only then), and at most MAX new entries an answer.
        const SCAN: usize = 64;
        let sorted: Vec<&str> = if r.panes.len() > SCAN {
            let mut v: Vec<&str> = r
                .panes
                .iter()
                .map(|p| p.claude_session.as_str())
                .filter(|s| !s.is_empty())
                .collect();
            v.sort_unstable();
            v
        } else {
            Vec::new()
        };
        let on = |id: &str| {
            if r.panes.len() > SCAN {
                sorted.binary_search(&id).is_ok()
            } else {
                r.panes.iter().any(|p| p.claude_session == id)
            }
        };
        if !self.items.is_empty() {
            self.items.retain(|e| !on(e.id.as_str()));
        }
        // an answer with lines left out (a bad line, past MAX_PANES) proves nothing of the panes it lacks (audit)
        let Some(before) = before.filter(|_| r.rejected == 0) else {
            return;
        };
        // newest first, as one insert at the front per pane in `before`'s order made it: from its last pane back, at most MAX, once each
        let mut new: Vec<Entry> = Vec::new();
        for p in before.panes.iter().rev() {
            if new.len() == MAX {
                break;
            }
            // an OpenCode pane's sessions are never copied (its database holds account data)
            if p.claude_session.is_empty()
                || !p.opencode_session.is_empty()
                || on(&p.claude_session)
            {
                continue;
            }
            let Some(id) = SessionId::parse(&p.claude_session) else {
                continue;
            };
            if new.iter().any(|n| n.id == id) {
                continue;
            }
            new.push(Entry {
                host: host.to_owned(),
                id,
                window_name: p.window_name.clone(),
                path: p.path.clone(),
                at,
                group: p
                    .group
                    .as_deref()
                    .filter(|g| crate::group::name_ok(g))
                    .map(str::to_owned),
            });
        }
        if new.is_empty() {
            return;
        }
        // keyed by host and id: a host never files another host's entry under itself (audit)
        self.items
            .retain(|e| !(e.host == host && new.iter().any(|n| n.id == e.id)));
        self.items.splice(0..0, new);
        // this host's oldest past MAX go; the others' are not its to push out
        let mut kept = 0;
        self.items.retain(|e| {
            if e.host != host {
                return true;
            }
            kept += 1;
            kept <= MAX
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::missed::tests::{pane, reply};

    const A: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const B: &str = "1f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";

    fn with(id: u32, session: &str) -> daneel_proto::Pane {
        let mut p = pane(id, id, "done", false);
        p.claude_session = session.into();
        p.path = "/srv/example".into();
        p
    }

    #[test]
    fn a_large_answer_keeps_the_newest_max_once_each() {
        let id = |n: u32| format!("{n:08x}-9b3d-4e5f-a6b7-c8d9e0f1a2b3");
        let mut panes: Vec<_> = (0..4096).map(|n| with(n, &id(n))).collect();
        // the same session on two panes is one entry
        panes.push(with(5000, &id(4095)));
        let before = reply(1, panes);
        // half stay live: they never enter the list
        let after = reply(
            1,
            (0..4096)
                .filter(|n| n % 2 == 0)
                .map(|n| with(n, &id(n)))
                .collect(),
        );
        let mut l = List::new(1);
        let t = std::time::Instant::now();
        l.seen("host-a", Some(&before), &after, 7);
        let took = t.elapsed();
        let got = ids(&l);
        assert_eq!(got.len(), MAX);
        // newest first: the last panes of `before`, the odd ones, and none twice
        assert_eq!(got.first().map(|e| e.1.to_owned()), Some(id(4095)));
        assert_eq!(got.get(1).map(|e| e.1.to_owned()), Some(id(4093)));
        assert!(
            got.iter()
                .all(|e| u32::from_str_radix(&e.1[..8], 16).is_ok_and(|n| n % 2 == 1))
        );
        // 68 ms before (release); a debug build is slower, so a bound only an O(n^2) misses by far
        assert!(took < std::time::Duration::from_millis(500), "{took:?}");
        // a large answer that has a listed id on a pane again: it leaves the list (the sorted path)
        let back = reply(
            1,
            (0..100)
                .map(|n| with(n, &id(if n == 0 { 4095 } else { n * 2 })))
                .collect(),
        );
        l.seen("host-a", None, &back, 8);
        let after_back = ids(&l);
        assert_eq!(after_back.len(), MAX - 1);
        assert!(after_back.iter().all(|e| e.1 != id(4095)));
    }

    fn ids(l: &List) -> Vec<(&str, &str)> {
        l.items()
            .iter()
            .map(|e| (e.host.as_str(), e.id.as_str()))
            .collect()
    }

    #[test]
    fn a_session_whose_pane_or_id_goes_has_ended() {
        let mut l = List::new(100);
        let before = reply(1, vec![with(1, A), with(2, B), with(3, "")]);
        // the first answer: nothing before it to have ended
        l.seen("host-a", None, &before, 110);
        assert!(l.items().is_empty());
        // A's pane is gone (its tab closed), B's has no id now (SessionEnd took it off)
        l.seen(
            "host-a",
            Some(&before),
            &reply(1, vec![with(2, ""), with(3, "")]),
            120,
        );
        assert_eq!(ids(&l), [("host-a", B), ("host-a", A)]);
        let e = l.items().iter().find(|e| e.id.as_str() == A).expect("A");
        assert_eq!(
            (e.window_name.as_str(), e.path.as_str(), e.at),
            ("mobile", "/srv/example", 120)
        );
        assert_eq!(l.since(), 100);
    }

    #[test]
    fn a_session_live_again_anywhere_leaves_it() {
        let mut l = List::new(0);
        l.seen(
            "host-a",
            Some(&reply(1, vec![with(1, A)])),
            &reply(1, vec![]),
            1,
        );
        assert_eq!(ids(&l), [("host-a", A)]);
        // continued on another machine (or restored on that one): live, so out
        l.seen("host-b", None, &reply(2, vec![with(5, A)]), 2);
        assert!(l.items().is_empty());
        // ending again is one entry, the newest
        l.seen(
            "host-b",
            Some(&reply(2, vec![with(5, A)])),
            &reply(2, vec![]),
            3,
        );
        l.seen(
            "host-b",
            Some(&reply(2, vec![with(5, A)])),
            &reply(2, vec![]),
            4,
        );
        assert_eq!(ids(&l), [("host-b", A)]);
        assert_eq!(l.items()[0].at, 4);
    }

    #[test]
    fn an_id_that_changes_ends_the_old_one_and_a_word_is_none() {
        let mut l = List::new(0);
        l.seen(
            "host-a",
            Some(&reply(1, vec![with(1, A)])),
            &reply(1, vec![with(1, B)]),
            1,
        );
        assert_eq!(ids(&l), [("host-a", A)]);
        // an OpenCode pane's session never enters: its sessions are never copied
        let mut o = with(1, A);
        o.opencode_session = "ses_1".into();
        let mut l = List::new(0);
        l.seen("host-a", Some(&reply(1, vec![o])), &reply(1, vec![]), 1);
        assert!(l.items().is_empty());
        // an id of another form (wire.rs keeps any word) never enters
        let mut l = List::new(0);
        l.seen(
            "host-a",
            Some(&reply(1, vec![with(1, "0a1b-2c")])),
            &reply(1, vec![]),
            1,
        );
        assert!(l.items().is_empty());
    }

    #[test]
    fn a_host_past_fifty_loses_its_own_oldest_and_no_other_hosts() {
        let mut l = List::new(0);
        l.seen(
            "host-b",
            Some(&reply(2, vec![with(9, B)])),
            &reply(2, vec![]),
            0,
        );
        for n in 0..60u32 {
            let id = format!("{n:08x}-9b3d-4e5f-a6b7-c8d9e0f1a2b3");
            l.seen(
                "host-a",
                Some(&reply(1, vec![with(1, &id)])),
                &reply(1, vec![]),
                i64::from(n) + 1,
            );
        }
        let of = |h: &str| l.items().iter().filter(|e| e.host == h).count();
        assert_eq!((of("host-a"), of("host-b")), (MAX, 1));
        assert_eq!(l.items()[0].at, 60);
    }

    #[test]
    fn a_host_never_files_another_hosts_entry_under_itself() {
        let mut l = List::new(0);
        l.seen(
            "host-a",
            Some(&reply(1, vec![with(1, A)])),
            &reply(1, vec![]),
            1,
        );
        // host-b says it had A and has it no more: its own entry, host-a's stays
        l.seen(
            "host-b",
            Some(&reply(2, vec![with(5, A)])),
            &reply(2, vec![]),
            2,
        );
        assert_eq!(ids(&l), [("host-b", A), ("host-a", A)]);
    }

    #[test]
    fn an_answer_with_lines_left_out_ends_nothing() {
        let mut l = List::new(0);
        let mut short = reply(1, vec![]);
        short.rejected = 1;
        l.seen("host-a", Some(&reply(1, vec![with(1, A)])), &short, 1);
        assert!(l.items().is_empty());
    }

    #[test]
    fn an_id_live_on_any_host_is_not_sent() {
        let mut l = List::new(7);
        l.seen(
            "host-a",
            Some(&reply(1, vec![with(1, A), with(2, B)])),
            &reply(1, vec![]),
            1,
        );
        let v = l.to_json(|id| id == B);
        let items = v
            .get("items")
            .and_then(daneel_json::Value::as_array)
            .expect("items");
        let sent: Vec<&str> = items
            .iter()
            .filter_map(|e| e.get("id").and_then(daneel_json::Value::as_str))
            .collect();
        assert_eq!(sent, [A]);
        assert_eq!(v.get("since").and_then(daneel_json::Value::as_i64), Some(7));
    }

    /// The group follows the conversation (groups.md §2): an entry keeps the group its tab had there, as the host's last answer with the pane
    /// said it (snapshot4), and sends it to the panel; no group, a name the bar's rule refuses, and an agent of before (no field) send null.
    #[test]
    fn an_entry_keeps_the_group_its_tab_had_there() {
        const C: &str = "2f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        const D: &str = "3f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let grouped = |id: u32, session: &str, group: Option<&str>| {
            let mut p = with(id, session);
            p.group = group.map(str::to_owned);
            p
        };
        let before = reply(
            1,
            vec![
                grouped(1, A, Some("infra")),
                grouped(2, B, Some("")),
                grouped(3, C, Some("in#fra")),
                grouped(4, D, None),
            ],
        );
        let mut l = List::new(0);
        l.seen("host-b", Some(&before), &reply(1, vec![]), 1);
        let v = l.to_json(|_| false);
        let items = v
            .get("items")
            .and_then(daneel_json::Value::as_array)
            .expect("items");
        let group = |id: &str| {
            let e = items
                .iter()
                .find(|e| e.get("id").and_then(daneel_json::Value::as_str) == Some(id))
                .expect("an entry");
            e.get("group").expect("the key, null or a name").clone()
        };
        assert_eq!(group(A), daneel_json::Value::from("infra"));
        for id in [B, C, D] {
            assert_eq!(group(id), daneel_json::Value::Null, "{id}");
        }
    }
}
