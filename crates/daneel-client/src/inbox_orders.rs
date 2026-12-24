//! The inbox's orders (docs/inbox.md, sections 2 and 3): the long poll, the claim, the materials fetched and checked, the order stored
//! (inbox_store.rs), each state's notice sent until a 2xx, withdrawn and expired orders ended. Nothing here pastes: an order waits for a
//! key at this machine. The calls go through `Server`, curl in the service and a stand-in in the tests.

use crate::inbox::Answer;
use crate::inbox_store::{End, Held, Notice, State, Store};
use daneel_proto::order::{self, Here, MAX_LINE, Reason};

/// What the orders thread asks the inbox server.
pub(crate) trait Server {
    /// The long poll: the orders waiting for this machine.
    fn offers(&mut self) -> Answer;
    fn claim(&mut self, id: &str) -> Answer;
    fn material(&mut self, id: &str, sha256: &str, length: u64) -> Answer;
    fn notice(&mut self, n: &Notice) -> Answer;
}

/// The inbox server over curl.
pub(crate) struct Curl<'a>(pub &'a daneel_core::config::Inbox);

impl Server for Curl<'_> {
    fn offers(&mut self) -> Answer {
        crate::inbox::call(
            self.0,
            &crate::inbox::Call {
                path: "/v1/orders?wait=25",
                body: None,
                max_time: 40,
                max_size: 64 * 1024,
            },
        )
    }

    fn claim(&mut self, id: &str) -> Answer {
        crate::inbox::call(
            self.0,
            &crate::inbox::Call {
                path: &format!("/v1/orders/{id}/claim"),
                body: Some(""),
                max_time: 20,
                // the line's JSON string: every byte escaped at worst (6 each), and the envelope
                max_size: 6 * MAX_LINE as u64 + 1024,
            },
        )
    }

    fn material(&mut self, id: &str, sha256: &str, length: u64) -> Answer {
        crate::inbox::call(
            self.0,
            &crate::inbox::Call {
                path: &format!("/v1/orders/{id}/materials/{sha256}"),
                body: None,
                max_time: 120,
                max_size: length,
            },
        )
    }

    fn notice(&mut self, n: &Notice) -> Answer {
        let body = n
            .reason
            .map(|r| format!(r#"{{"reason":"{r}"}}"#))
            .unwrap_or_default();
        crate::inbox::call(
            self.0,
            &crate::inbox::Call {
                path: &format!("/v1/orders/{}/{}", n.id, n.state),
                body: Some(&body),
                max_time: 20,
                max_size: 64 * 1024,
            },
        )
    }
}

/// How long the server's claim of an order holds (section 3: 2 minutes), less a margin for the notice.
const CLAIM_HOLDS: std::time::Duration = std::time::Duration::from_secs(110);

/// What one poll came to, for the log and the backoff.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Polled {
    /// The poll answered (maybe nothing): `stored` orders new here, `refused` ones refused.
    Done {
        stored: usize,
        refused: usize,
    },
    /// Nothing was claimed: the report says why.
    Held(Held),
    /// Nothing was claimed: this machine's sessions are not known yet (no list since the start, or the host is gone): an order read now
    /// would be refused for a session that is there.
    NotReady,
    /// The poll's answer could not be read (another version, an unknown field): nothing of it was used.
    Unread,
    Refused(u16),
    NoToken,
    Failed(String),
}

/// The notices waiting are tried, oldest first, those taken (a 2xx) written off once. One the server refuses (an HTTP answer) holds up
/// none of other ids, but the later ones of its own id wait behind it (they would reach the server out of order). A server that does
/// not answer ends the pass (every call would wait its 20 s), and so does the pass's own time: what is left waits for the next poll.
pub(crate) fn send_notices(server: &mut dyn Server, store: &mut Store) -> std::io::Result<()> {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut taken: Vec<(String, &'static str)> = Vec::new();
    let mut behind: Vec<String> = Vec::new();
    for n in store.notices() {
        if std::time::Instant::now() > until {
            break;
        }
        if behind.contains(&n.id) {
            continue;
        }
        match server.notice(n) {
            // a 2xx, whatever its body
            Answer::Ok(_) => taken.push((n.id.clone(), n.state)),
            // about this notice alone: the next of its id waits behind it, other ids go on
            Answer::Status(_) => behind.push(n.id.clone()),
            // about the server or this machine's token: so would every other call be
            Answer::Refused(_) | Answer::NoToken | Answer::Failed(_) => break,
        }
    }
    store.sent(&taken)
}

/// An order ends: its notice stored first (a crash between leaves an end noticed, never one unsaid), then the end.
fn finish(
    store: &mut Store,
    id: &str,
    end: End,
    reason: Option<&'static str>,
    expires: u64,
    now: u64,
) -> std::io::Result<()> {
    store.notice(Notice {
        id: id.to_owned(),
        state: end.word(),
        reason,
    })?;
    store.end(id, end, reason, expires, now)
}

/// One poll: what waits is sent, then the offers are claimed one by one, each read, its materials fetched and checked, stored and its
/// `delivered` noticed, or refused and noticed. `here`: this machine's state at the moment an order is read, none while its sessions are
/// not known; `sha256`: the hex of bytes (an outside program); `until`: no new claim after it (the poll's own deadline). An id ended here
/// or stored here is answered again without a claim.
pub(crate) fn poll(
    server: &mut dyn Server,
    store: &mut Store,
    here: &dyn Fn() -> Option<Here>,
    sha256: &dyn Fn(&[u8]) -> Option<String>,
    now: u64,
    until: std::time::Instant,
) -> std::io::Result<Polled> {
    store.prune(now)?;
    send_notices(server, store)?;
    if let Some(h) = store.held() {
        return Ok(Polled::Held(h));
    }
    if here().is_none() {
        return Ok(Polled::NotReady);
    }
    let body = match server.offers() {
        Answer::Ok(b) => b,
        Answer::Refused(c) => return Ok(Polled::Refused(c)),
        Answer::NoToken => return Ok(Polled::NoToken),
        Answer::Status(c) => return Ok(Polled::Failed(format!("HTTP {c}"))),
        Answer::Failed(why) => return Ok(Polled::Failed(why)),
    };
    let Some(offers) = order::read_offers(&body) else {
        return Ok(Polled::Unread);
    };
    let (mut stored, mut refused) = (0, 0);
    for offer in offers {
        if std::time::Instant::now() > until {
            break;
        }
        if let Some(h) = store.held() {
            return Ok(Polled::Held(h));
        }
        let id = offer.id;
        // ended first: a folder a crash left behind its end is not an order that waits
        if let Some(end) = store.ended(&id) {
            let reason = store.reason(&id);
            store.notice(Notice {
                id,
                state: end.word(),
                reason,
            })?;
            continue;
        }
        if let Some(state) = store
            .stored()
            .into_iter()
            .find(|(i, _)| *i == id)
            .map(|(_, s)| s)
        {
            // offered again: answered with what it is here, no claim, no fetch
            store.notice(Notice {
                id,
                state: state.word(),
                reason: None,
            })?;
            continue;
        }
        if offer.length > MAX_LINE as u64 + 1 {
            // refused unclaimed: its expiry is not known, so it is kept the longest a refusal is
            finish(
                store,
                &id,
                End::Refused,
                Some(Reason::BadLine.word()),
                u64::MAX,
                now,
            )?;
            refused += 1;
            continue;
        }
        // this machine as the order will be read against it, taken before the claim: a claim that then could not be read is an order
        // held two minutes on the server for nothing
        let Some(machine) = here() else {
            return Ok(Polled::NotReady);
        };
        let claimed = std::time::Instant::now();
        let body = match server.claim(&id) {
            Answer::Ok(b) => b,
            // taken meanwhile, or the server failing (a cut-off answer too): the next poll offers it again
            _ => continue,
        };
        let refuse = |store: &mut Store, r: Reason, expires: u64| {
            finish(store, &id, End::Refused, Some(r.word()), expires, now)
        };
        let Some((line, sig)) = order::read_claim(&body) else {
            refuse(store, Reason::BadJson, u64::MAX)?;
            refused += 1;
            continue;
        };
        let expires = order::expires_at(&line).unwrap_or(u64::MAX);
        if line.len() as u64 != offer.length {
            refuse(store, Reason::BadLine, expires)?;
            refused += 1;
            continue;
        }
        let o = match order::read(&line, &machine, sig.is_some()) {
            Ok(o) if o.id == id => o,
            // an order whose line names another id than the one claimed
            Ok(_) => {
                refuse(store, Reason::BadId, expires)?;
                refused += 1;
                continue;
            }
            Err(r) => {
                refuse(store, r, expires)?;
                refused += 1;
                continue;
            }
        };
        let mut files = Vec::with_capacity(o.materials.len());
        let mut why = None;
        for (n, m) in o.materials.iter().enumerate() {
            // a material that cannot be fetched (a cut-off answer is a failure) is tried once more, while the server's claim (2 minutes)
            // still holds: past it the trouble may be this machine's link, and the order is left to be offered again, not refused
            let mut got = match server.material(&id, &m.sha256, m.length) {
                Answer::Ok(b) => Some(b),
                _ => None,
            };
            if got.is_none() && claimed.elapsed() < CLAIM_HOLDS {
                got = match server.material(&id, &m.sha256, m.length) {
                    Answer::Ok(b) => Some(b),
                    _ => None,
                };
            }
            if got.is_none() && claimed.elapsed() >= CLAIM_HOLDS {
                return Ok(Polled::Failed(
                    "a material took longer than the claim holds".to_owned(),
                ));
            }
            let Some(bytes) = got else {
                why = Some(Reason::MaterialFetch);
                break;
            };
            // a hasher that fails is this machine's trouble: the order is not refused, the server offers it again
            let Some(hex) = sha256(&bytes) else {
                return Ok(Polled::Failed(
                    "the SHA-256 program did not answer".to_owned(),
                ));
            };
            if let Err(r) = order::check_material(m, &bytes, &hex) {
                why = Some(r);
                break;
            }
            files.push((format!("{}.{}", n + 1, m.kind.word()), bytes));
        }
        if let Some(r) = why {
            refuse(store, r, o.expires_at)?;
            refused += 1;
            continue;
        }
        store.put(&id, &line, &files)?;
        store.notice(Notice {
            id,
            state: State::Delivered.word(),
            reason: None,
        })?;
        stored += 1;
    }
    send_notices(server, store)?;
    Ok(Polled::Done { stored, refused })
}

/// The orders the server took back (the report's answer, `"withdrawn"`), taken off `ids` one by one (what an error leaves stays for the
/// next pass): one waiting for a key ends withdrawn; one pasted or cut off is answered so; one ended here is answered with its end; one
/// not known here, withdrawn, while there is room for such a notice.
pub(crate) fn withdraw(store: &mut Store, ids: &mut Vec<String>, now: u64) -> std::io::Result<()> {
    while let Some(id) = ids.first().cloned() {
        if order::is_spelled(&id) {
            let state = store
                .stored()
                .into_iter()
                .find(|(i, _)| *i == id)
                .map(|(_, s)| s);
            match (state, store.ended(&id)) {
                (_, Some(end)) => {
                    let reason = store.reason(&id);
                    store.notice(Notice {
                        id: id.clone(),
                        state: end.word(),
                        reason,
                    })?;
                }
                (Some(State::Delivered), None) => {
                    let expires = store
                        .line(&id)
                        .and_then(|l| order::expires_at(&l))
                        .unwrap_or(now);
                    finish(store, &id, End::Withdrawn, None, expires, now)?;
                }
                (Some(s), None) => store.notice(Notice {
                    id: id.clone(),
                    state: s.word(),
                    reason: None,
                })?,
                (None, None) if store.notice_room() => {
                    store.notice(Notice {
                        id: id.clone(),
                        state: End::Withdrawn.word(),
                        reason: None,
                    })?;
                }
                (None, None) => {}
            }
        }
        ids.remove(0);
    }
    Ok(())
}

/// The orders waiting for a key past their expiry end expired.
pub(crate) fn expire(store: &mut Store, now: u64) -> std::io::Result<()> {
    for (id, state) in store.stored() {
        let Some(expires) = store.line(&id).and_then(|l| order::expires_at(&l)) else {
            continue;
        };
        if state == State::Delivered && expires <= now {
            finish(store, &id, End::Expired, None, expires, now)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_proto::order::{Agent, Session};
    use std::collections::HashMap;
    use std::path::PathBuf;

    const NOW: u64 = 1_800_000_000;

    fn vector(path: &str) -> Vec<u8> {
        std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/inbox/v1")
                .join(path),
        )
        .expect("a vector")
    }

    /// The machine the vectors describe (good/start.expect).
    /// No deadline a test reaches.
    fn far() -> std::time::Instant {
        std::time::Instant::now() + std::time::Duration::from_secs(3600)
    }

    fn here() -> Option<Here> {
        Some(Here {
            now: NOW,
            host: "host-a".to_owned(),
            sessions: vec![
                Session {
                    rid: "fss2thryub2dxpakd6dfprveuu".to_owned(),
                    agent: Agent::Claude,
                    panes: 1,
                },
                Session {
                    rid: "t7b5khuvwe3jrvetml2u2z77fu".to_owned(),
                    agent: Agent::Claude,
                    panes: 2,
                },
            ],
            projects: Some(vec!["p1".to_owned(), "p2".to_owned()]),
            require_signature: false,
            stored: Vec::new(),
        })
    }

    fn sha256(b: &[u8]) -> Option<String> {
        use std::io::Write;
        let mut c = std::process::Command::new("sha256sum")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .ok()?;
        c.stdin.take()?.write_all(b).ok()?;
        let out = c.wait_with_output().ok()?;
        String::from_utf8(out.stdout)
            .ok()?
            .get(..64)
            .map(str::to_owned)
    }

    fn id_of(line: &[u8]) -> String {
        let t = String::from_utf8_lossy(line);
        t.split_once(r#""id":""#)
            .and_then(|(_, r)| r.split_once('"'))
            .map(|(id, _)| id.to_owned())
            .expect("an id")
    }

    fn claim_body(line: &[u8]) -> Vec<u8> {
        let s = std::str::from_utf8(line).expect("UTF-8");
        format!(
            r#"{{"v":1,"order":{},"sig":null}}"#,
            daneel_json::Value::from(s)
        )
        .into_bytes()
    }

    #[derive(Default)]
    struct Fake {
        offers: Vec<Answer>,
        claims: HashMap<String, Answer>,
        materials: Vec<Answer>,
        notice_fails: usize,
        /// the notice of this id and state is never taken (a 4xx)
        never_takes: Option<(String, &'static str)>,
        claimed: Vec<String>,
        noticed: Vec<String>,
        fetched: usize,
    }

    impl Fake {
        fn offer(&mut self, lines: &[&[u8]]) {
            let list: Vec<String> = lines
                .iter()
                .map(|l| format!(r#"{{"id":"{}","length":{}}}"#, id_of(l), l.len()))
                .collect();
            self.offers.push(Answer::Ok(
                format!(r#"{{"v":1,"orders":[{}]}}"#, list.join(",")).into_bytes(),
            ));
            for l in lines {
                self.claims.insert(id_of(l), Answer::Ok(claim_body(l)));
            }
        }
    }

    impl Server for Fake {
        fn offers(&mut self) -> Answer {
            if self.offers.is_empty() {
                Answer::Ok(br#"{"v":1,"orders":[]}"#.to_vec())
            } else {
                self.offers.remove(0)
            }
        }
        fn claim(&mut self, id: &str) -> Answer {
            assert!(!self.claimed.iter().any(|c| c == id), "{id} claimed twice");
            self.claimed.push(id.to_owned());
            self.claims
                .remove(id)
                .unwrap_or(Answer::Failed("HTTP 404".to_owned()))
        }
        fn material(&mut self, _: &str, _: &str, _: u64) -> Answer {
            self.fetched += 1;
            if self.materials.is_empty() {
                Answer::Failed("HTTP 500".to_owned())
            } else {
                self.materials.remove(0)
            }
        }
        fn notice(&mut self, n: &Notice) -> Answer {
            if self
                .never_takes
                .as_ref()
                .is_some_and(|(id, state)| *id == n.id && *state == n.state)
            {
                return Answer::Status(409);
            }
            if self.notice_fails > 0 {
                self.notice_fails -= 1;
                return Answer::Failed("HTTP 503".to_owned());
            }
            self.noticed.push(format!(
                "{} {}{}",
                n.id,
                n.state,
                n.reason.map(|r| format!(" {r}")).unwrap_or_default()
            ));
            Answer::Ok(Vec::new())
        }
    }

    fn store(test: &str) -> (daneel_lab::LabRoot, Store, PathBuf) {
        let root = daneel_lab::LabRoot::new(test);
        let dir = root.path().join("state").join("inbox");
        let s = Store::open(dir.clone(), NOW).expect("open");
        (root, s, dir)
    }

    #[test]
    fn an_order_is_claimed_once_stored_and_said_delivered() {
        let (_r, mut s, dir) = store("orders-leave");
        let line = vector("good/leave.json");
        let id = id_of(&line);
        let mut f = Fake::default();
        f.offer(&[&line]);
        assert_eq!(
            poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll"),
            Polled::Done {
                stored: 1,
                refused: 0
            }
        );
        assert_eq!(s.stored(), [(id.clone(), State::Delivered)]);
        assert_eq!(
            std::fs::read(dir.join(&id).join("order")).expect("stored"),
            line
        );
        assert_eq!(f.noticed, [format!("{id} delivered")]);
        // offered again: answered delivered again, never claimed again (the fake panics on a second claim)
        f.offer(&[&line]);
        assert_eq!(
            poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll"),
            Polled::Done {
                stored: 0,
                refused: 0
            }
        );
        assert_eq!(f.noticed.len(), 2);
    }

    #[test]
    fn a_material_is_tried_twice_then_the_order_is_refused() {
        let (_r, mut s, dir) = store("orders-material");
        let line = vector("good/material-txt.json");
        let id = id_of(&line);
        let bytes = vector("good/material-txt.1.txt");
        let mut f = Fake::default();
        f.offer(&[&line]);
        f.materials = vec![
            Answer::Failed("HTTP 502".to_owned()),
            Answer::Ok(bytes.clone()),
        ];
        assert_eq!(
            poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll"),
            Polled::Done {
                stored: 1,
                refused: 0
            }
        );
        assert_eq!(
            std::fs::read(dir.join(&id).join("1.txt")).expect("material"),
            bytes
        );
        assert_eq!(f.fetched, 2);
        // another store, both tries failing: refused material_fetch, ended here, offered again it is answered so without a claim
        let (_r2, mut s2, _) = store("orders-material2");
        let mut f = Fake::default();
        f.offer(&[&line]);
        assert_eq!(
            poll(&mut f, &mut s2, &here, &sha256, NOW, far()).expect("poll"),
            Polled::Done {
                stored: 0,
                refused: 1
            }
        );
        assert_eq!(f.noticed, [format!("{id} refused material_fetch")]);
        assert_eq!(s2.ended(&id), Some(End::Refused));
        f.offer(&[&line]);
        poll(&mut f, &mut s2, &here, &sha256, NOW, far()).expect("poll");
        // answered again with its first reason (section 3: a refusal with its original reason)
        assert_eq!(
            f.noticed.last(),
            Some(&format!("{id} refused material_fetch"))
        );
        // a material whose bytes are not the declared: material_mismatch
        let (_r3, mut s3, _) = store("orders-material3");
        let mut f = Fake::default();
        f.offer(&[&line]);
        f.materials = vec![Answer::Ok(b"other bytes!".to_vec())];
        poll(&mut f, &mut s3, &here, &sha256, NOW, far()).expect("poll");
        assert_eq!(f.noticed, [format!("{id} refused material_mismatch")]);
    }

    #[test]
    fn a_refused_line_is_noticed_with_its_reason() {
        let (_r, mut s, _) = store("orders-refused");
        let bidi = vector("refused/text-bidi.json");
        let mut f = Fake::default();
        f.offer(&[&bidi]);
        assert_eq!(
            poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll"),
            Polled::Done {
                stored: 0,
                refused: 1
            }
        );
        assert_eq!(f.noticed, [format!("{} refused bad_text", id_of(&bidi))]);
        // the offered length is not the line's: bad_line
        let leave = vector("good/leave.json");
        let mut f = Fake::default();
        f.offers.push(Answer::Ok(
            format!(
                r#"{{"v":1,"orders":[{{"id":"{}","length":7}}]}}"#,
                id_of(&leave)
            )
            .into_bytes(),
        ));
        f.claims
            .insert(id_of(&leave), Answer::Ok(claim_body(&leave)));
        poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll");
        assert_eq!(f.noticed, [format!("{} refused bad_line", id_of(&leave))]);
        // offered over 64 KiB: refused unclaimed
        let mut f = Fake::default();
        let big = "c".repeat(25) + "a";
        f.offers.push(Answer::Ok(
            format!(r#"{{"v":1,"orders":[{{"id":"{big}","length":70000}}]}}"#).into_bytes(),
        ));
        poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll");
        assert!(f.claimed.is_empty());
        assert_eq!(f.noticed, [format!("{big} refused bad_line")]);
    }

    #[test]
    fn a_notice_waits_until_the_server_takes_it() {
        let (_r, mut s, dir) = store("orders-notices");
        let line = vector("good/leave.json");
        let mut f = Fake {
            notice_fails: 2,
            ..Fake::default()
        };
        f.offer(&[&line]);
        poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll");
        assert!(f.noticed.is_empty());
        assert_eq!(
            Store::open(dir.clone(), NOW).expect("open").notices().len(),
            1,
            "on disk"
        );
        poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll");
        assert_eq!(f.noticed, [format!("{} delivered", id_of(&line))]);
        assert!(Store::open(dir, NOW).expect("open").notices().is_empty());
    }

    #[test]
    fn nothing_is_claimed_while_held_or_unread() {
        let (_r, mut s, dir) = store("orders-held");
        std::fs::remove_file(dir.join("done")).expect("rm");
        let mut s2 = Store::open(dir, NOW).expect("open");
        let mut f = Fake::default();
        f.offer(&[&vector("good/leave.json")]);
        assert_eq!(
            poll(&mut f, &mut s2, &here, &sha256, NOW, far()).expect("poll"),
            Polled::Held(Held::DoneListMissing)
        );
        assert!(f.claimed.is_empty());
        let mut f = Fake::default();
        f.offers
            .push(Answer::Ok(br#"{"v":2,"orders":[]}"#.to_vec()));
        assert_eq!(
            poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll"),
            Polled::Unread
        );
        f.offers.push(Answer::Refused(401));
        assert_eq!(
            poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll"),
            Polled::Refused(401)
        );
    }

    #[test]
    fn withdrawn_and_expired_orders_end() {
        let (_r, mut s, _) = store("orders-withdraw");
        let line = vector("good/leave.json");
        let id = id_of(&line);
        let mut f = Fake::default();
        f.offer(&[&line]);
        poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll");
        let unknown = "d".repeat(25) + "a";
        let mut ids = vec![id.clone(), unknown.clone(), "NOT-AN-ID".to_owned()];
        withdraw(&mut s, &mut ids, NOW).expect("withdraw");
        assert!(ids.is_empty(), "every id taken");
        assert!(s.stored().is_empty());
        assert_eq!(s.ended(&id), Some(End::Withdrawn));
        send_notices(&mut f, &mut s).expect("send");
        assert_eq!(
            f.noticed[1..],
            [format!("{id} withdrawn"), format!("{unknown} withdrawn")]
        );
        // expiry: leave.json expires at 1800003600
        let (_r2, mut s2, _) = store("orders-expire");
        let mut f = Fake::default();
        f.offer(&[&line]);
        poll(&mut f, &mut s2, &here, &sha256, NOW, far()).expect("poll");
        expire(&mut s2, 1_800_003_599).expect("expire");
        assert_eq!(s2.stored().len(), 1);
        expire(&mut s2, 1_800_003_600).expect("expire");
        assert_eq!(s2.ended(&id), Some(End::Expired));
    }

    /// Nothing is claimed before this machine's sessions are known, nor while they are not (the host gone): a leave read then would be
    /// refused unknown_session for a session that is there.
    #[test]
    fn nothing_is_claimed_before_the_sessions_are_known() {
        let (_r, mut s, _) = store("orders-ready");
        let mut f = Fake::default();
        f.offer(&[&vector("good/leave.json")]);
        let none = || None;
        assert_eq!(
            poll(&mut f, &mut s, &none, &sha256, NOW, far()).expect("poll"),
            Polled::NotReady
        );
        assert!(f.claimed.is_empty());
        assert_eq!(f.offers.len(), 1, "not even asked");
    }

    /// A notice the server never takes holds up none behind it; a refused id offered again is answered with its first reason.
    #[test]
    fn a_notice_never_taken_holds_up_none_and_a_refusal_keeps_its_reason() {
        let (_r, mut s, dir) = store("orders-stuck");
        let bidi = vector("refused/text-bidi.json");
        let leave = vector("good/leave.json");
        let mut f = Fake {
            never_takes: Some((id_of(&bidi), "refused")),
            ..Fake::default()
        };
        f.offer(&[&bidi]);
        poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll");
        f.offer(&[&leave]);
        poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll");
        assert_eq!(f.noticed, [format!("{} delivered", id_of(&leave))]);
        assert_eq!(s.notices().len(), 1, "the one never taken waits");
        // offered again: answered from the done list, with the reason, no claim
        let mut f = Fake::default();
        f.offers.push(Answer::Ok(
            format!(
                r#"{{"v":1,"orders":[{{"id":"{}","length":{}}}]}}"#,
                id_of(&bidi),
                bidi.len()
            )
            .into_bytes(),
        ));
        poll(&mut f, &mut s, &here, &sha256, NOW, far()).expect("poll");
        assert!(f.claimed.is_empty());
        // the one that waited, and the answer to the offer (the same notice: a server takes it again as it took it once)
        assert!(!f.noticed.is_empty());
        assert!(
            f.noticed
                .iter()
                .all(|n| *n == format!("{} refused bad_text", id_of(&bidi))),
            "{:?}",
            f.noticed
        );
        assert_eq!(
            Store::open(dir, NOW).expect("open").reason(&id_of(&bidi)),
            Some("bad_text"),
            "the reason on disk"
        );
    }

    /// A hasher that fails is this machine's trouble: the order is not refused, the next poll offers it again.
    #[test]
    fn a_hasher_that_fails_refuses_nothing() {
        let (_r, mut s, _) = store("orders-hasher");
        let line = vector("good/material-txt.json");
        let mut f = Fake::default();
        f.offer(&[&line]);
        f.materials = vec![Answer::Ok(vector("good/material-txt.1.txt"))];
        let fails = |_: &[u8]| None;
        assert!(matches!(
            poll(&mut f, &mut s, &here, &fails, NOW, far()).expect("poll"),
            Polled::Failed(_)
        ));
        assert!(f.noticed.is_empty());
        assert_eq!(s.ended(&id_of(&line)), None);
    }

    /// Withdrawals of ids never known here are noticed only while there is room: a server that takes no notice cannot make the list
    /// grow without end.
    #[test]
    fn unknown_withdrawals_stop_at_the_cap() {
        let (_r, mut s, _) = store("orders-withdraw-cap");
        // 600 spelled ids (26 base32 letters), none known here
        let mut many: Vec<String> = (0..600u32)
            .map(|n| {
                let mut v = n;
                (0..26)
                    .map(|_| {
                        let c = char::from(b'a' + (v % 26) as u8);
                        v /= 26;
                        c
                    })
                    .collect()
            })
            .collect();
        withdraw(&mut s, &mut many, NOW).expect("withdraw");
        assert!(many.is_empty());
        assert_eq!(s.notices().len(), crate::inbox_store::MAX_NOTICES);
    }

    /// The poll's deadline: past it nothing new is claimed. The sessions are read again before each claim: gone meanwhile, nothing is
    /// claimed. The done list's old entries go at the poll itself.
    #[test]
    fn a_poll_claims_nothing_past_its_time_or_its_sessions() {
        let (_r, mut s, _) = store("orders-deadline");
        let mut f = Fake::default();
        f.offer(&[&vector("good/leave.json")]);
        let past = std::time::Instant::now();
        std::thread::sleep(std::time::Duration::from_millis(2)); // sleep: an instant strictly past `past`
        assert_eq!(
            poll(&mut f, &mut s, &here, &sha256, NOW, past).expect("poll"),
            Polled::Done {
                stored: 0,
                refused: 0
            }
        );
        assert!(f.claimed.is_empty());
        // the first look sees sessions, the one before the claim none
        let looks = std::cell::Cell::new(0);
        let once = || {
            looks.set(looks.get() + 1);
            if looks.get() == 1 { here() } else { None }
        };
        let mut f = Fake::default();
        f.offer(&[&vector("good/leave.json")]);
        assert_eq!(
            poll(&mut f, &mut s, &once, &sha256, NOW, far()).expect("poll"),
            Polled::NotReady
        );
        assert!(f.claimed.is_empty());
        // a done list full of what is past its time holds nothing at the next poll
        let (_r2, _, dir) = store("orders-prune");
        let lines: String = (0..crate::inbox_store::MAX_DONE as u32)
            .map(|n| {
                let mut v = n;
                let id: String = (0..26)
                    .map(|_| {
                        let c = char::from(b'a' + (v % 26) as u8);
                        v /= 26;
                        c
                    })
                    .collect();
                format!("{id} pasted {}\n", NOW + 10)
            })
            .collect();
        std::fs::write(dir.join("done"), lines).expect("write");
        let mut s2 = Store::open(dir, NOW).expect("open");
        assert_eq!(s2.held(), Some(Held::DoneFull));
        let mut f = Fake::default();
        assert_eq!(
            poll(&mut f, &mut s2, &here, &sha256, NOW + 10, far()).expect("poll"),
            Polled::Done {
                stored: 0,
                refused: 0
            }
        );
    }

    /// The notices of one id reach the server in their order: one it refuses holds the later ones of its id back, not those of others.
    /// A server that does not answer ends the pass.
    #[test]
    fn the_notices_of_an_id_keep_their_order() {
        let (_r, mut s, _) = store("orders-notice-order");
        let (a, b) = ("a".repeat(26), "b".repeat(25) + "a");
        s.notice(Notice {
            id: a.clone(),
            state: "delivered",
            reason: None,
        })
        .expect("notice");
        s.notice(Notice {
            id: b.clone(),
            state: "delivered",
            reason: None,
        })
        .expect("notice");
        s.notice(Notice {
            id: a.clone(),
            state: "interrupted",
            reason: None,
        })
        .expect("notice");
        let mut f = Fake {
            never_takes: Some((a.clone(), "delivered")),
            ..Fake::default()
        };
        send_notices(&mut f, &mut s).expect("send");
        assert_eq!(
            f.noticed,
            [format!("{b} delivered")],
            "a's interrupted waits behind its delivered"
        );
        assert_eq!(s.notices().len(), 2);
        // no answer: the pass ends at the first
        let mut f = Fake {
            notice_fails: 1,
            ..Fake::default()
        };
        s.notice(Notice {
            id: b.clone(),
            state: "interrupted",
            reason: None,
        })
        .expect("notice");
        send_notices(&mut f, &mut s).expect("send");
        assert!(f.noticed.is_empty(), "{:?}", f.noticed);
    }
}
