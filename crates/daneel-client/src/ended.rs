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

    /// For the panel: `{"since": S, "items": [{"host", "id", "window_name", "path", "at"}, …]}`, newest first; an id `live` on any host's last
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
        let on = |id: &str| r.panes.iter().any(|p| p.claude_session == id);
        if !self.items.is_empty() {
            self.items.retain(|e| !on(e.id.as_str()));
        }
        // an answer with lines left out (a bad line, past MAX_PANES) proves nothing of the panes it lacks (audit)
        let Some(before) = before.filter(|_| r.rejected == 0) else {
            return;
        };
        for p in &before.panes {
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
            // keyed by host and id: a host never files another host's entry under itself (audit)
            self.items.retain(|e| !(e.id == id && e.host == host));
            self.items.insert(
                0,
                Entry {
                    host: host.to_owned(),
                    id,
                    window_name: p.window_name.clone(),
                    path: p.path.clone(),
                    at,
                },
            );
        }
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
}
