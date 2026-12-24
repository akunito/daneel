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
    /// The poll's answer could not be read (another version, an unknown field): nothing of it was used.
    Unread,
    Refused(u16),
    NoToken,
    Failed(String),
}

/// The notices waiting, sent oldest first until one fails (the rest wait for the next poll, in order).
pub(crate) fn send_notices(server: &mut dyn Server, store: &mut Store) -> std::io::Result<()> {
    while let Some(n) = store.notices().first().cloned() {
        // a 2xx, whatever its body
        if !matches!(server.notice(&n), Answer::Ok(_)) {
            break;
        }
        store.sent(&n.id, n.state)?;
    }
    Ok(())
}

/// One poll: what waits is sent, then the offers are claimed one by one, each read, its materials fetched and checked, stored and its
/// `delivered` noticed, or refused and noticed. `here`: this machine's state at the moment of reading; `sha256`: the hex of bytes (an
/// outside program). An id stored here or already ended is answered again without a claim.
pub(crate) fn poll(
    server: &mut dyn Server,
    store: &mut Store,
    here: &dyn Fn() -> Here,
    sha256: &dyn Fn(&[u8]) -> Option<String>,
    now: u64,
) -> std::io::Result<Polled> {
    send_notices(server, store)?;
    if let Some(h) = store.held() {
        return Ok(Polled::Held(h));
    }
    let body = match server.offers() {
        Answer::Ok(b) => b,
        Answer::Refused(c) => return Ok(Polled::Refused(c)),
        Answer::NoToken => return Ok(Polled::NoToken),
        Answer::Failed(why) => return Ok(Polled::Failed(why)),
    };
    let Some(offers) = order::read_offers(&body) else {
        return Ok(Polled::Unread);
    };
    let (mut stored, mut refused) = (0, 0);
    for offer in offers {
        if let Some(h) = store.held() {
            return Ok(Polled::Held(h));
        }
        let id = offer.id;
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
        if let Some(end) = store.ended(&id) {
            store.notice(Notice {
                id,
                state: end.word(),
                reason: None,
            })?;
            continue;
        }
        let refuse =
            |store: &mut Store, id: String, reason: Reason, expires: u64| -> std::io::Result<()> {
                store.end(&id, End::Refused, expires, now)?;
                store.notice(Notice {
                    id,
                    state: End::Refused.word(),
                    reason: Some(reason.word()),
                })
            };
        if offer.length > MAX_LINE as u64 + 1 {
            // refused unclaimed: its expiry is not known, so it is kept the longest a refusal is
            refuse(store, id, Reason::BadLine, u64::MAX)?;
            refused += 1;
            continue;
        }
        let body = match server.claim(&id) {
            Answer::Ok(b) => b,
            // taken meanwhile, or the server failing: the next poll offers it again
            _ => continue,
        };
        let Some((line, sig)) = order::read_claim(&body) else {
            refuse(store, id, Reason::BadJson, u64::MAX)?;
            refused += 1;
            continue;
        };
        let expires = order::expires_at(&line).unwrap_or(u64::MAX);
        if line.len() as u64 != offer.length {
            refuse(store, id, Reason::BadLine, expires)?;
            refused += 1;
            continue;
        }
        let o = match order::read(&line, &here(), sig.is_some()) {
            Ok(o) if o.id == id => o,
            // an order whose line names another id than the one claimed
            Ok(_) => {
                refuse(store, id, Reason::BadId, expires)?;
                refused += 1;
                continue;
            }
            Err(r) => {
                refuse(store, id, r, expires)?;
                refused += 1;
                continue;
            }
        };
        let mut files = Vec::with_capacity(o.materials.len());
        let mut why = None;
        for (n, m) in o.materials.iter().enumerate() {
            // a material that cannot be fetched is tried once more
            let got = match server.material(&id, &m.sha256, m.length) {
                Answer::Ok(b) => Some(b),
                _ => match server.material(&id, &m.sha256, m.length) {
                    Answer::Ok(b) => Some(b),
                    _ => None,
                },
            };
            let Some(bytes) = got else {
                why = Some(Reason::MaterialFetch);
                break;
            };
            let Some(hex) = sha256(&bytes) else {
                why = Some(Reason::MaterialFetch);
                break;
            };
            if let Err(r) = order::check_material(m, &bytes, &hex) {
                why = Some(r);
                break;
            }
            files.push((format!("{}.{}", n + 1, m.kind.word()), bytes));
        }
        if let Some(r) = why {
            refuse(store, id, r, o.expires_at)?;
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

/// The orders the server took back (the report's answer, `"withdrawn"`): one waiting for a key ends withdrawn; one pasted or cut off is
/// answered so; one ended here is answered with its end; one not known here, withdrawn.
pub(crate) fn withdraw(store: &mut Store, ids: &[String], now: u64) -> std::io::Result<()> {
    for id in ids.iter().filter(|id| order::is_spelled(id)) {
        let state = store
            .stored()
            .into_iter()
            .find(|(i, _)| i == id)
            .map(|(_, s)| s);
        let word = match state {
            Some(State::Delivered) => {
                let expires = store
                    .line(id)
                    .and_then(|l| order::expires_at(&l))
                    .unwrap_or(now);
                store.end(id, End::Withdrawn, expires, now)?;
                End::Withdrawn.word()
            }
            Some(s) => s.word(),
            None => store.ended(id).map_or(End::Withdrawn.word(), End::word),
        };
        store.notice(Notice {
            id: id.clone(),
            state: word,
            reason: None,
        })?;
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
            store.end(&id, End::Expired, expires, now)?;
            store.notice(Notice {
                id,
                state: End::Expired.word(),
                reason: None,
            })?;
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
    fn here() -> Here {
        Here {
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
        }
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
            poll(&mut f, &mut s, &here, &sha256, NOW).expect("poll"),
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
            poll(&mut f, &mut s, &here, &sha256, NOW).expect("poll"),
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
            poll(&mut f, &mut s, &here, &sha256, NOW).expect("poll"),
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
            poll(&mut f, &mut s2, &here, &sha256, NOW).expect("poll"),
            Polled::Done {
                stored: 0,
                refused: 1
            }
        );
        assert_eq!(f.noticed, [format!("{id} refused material_fetch")]);
        assert_eq!(s2.ended(&id), Some(End::Refused));
        f.offer(&[&line]);
        poll(&mut f, &mut s2, &here, &sha256, NOW).expect("poll");
        assert_eq!(f.noticed.last(), Some(&format!("{id} refused")));
        // a material whose bytes are not the declared: material_mismatch
        let (_r3, mut s3, _) = store("orders-material3");
        let mut f = Fake::default();
        f.offer(&[&line]);
        f.materials = vec![Answer::Ok(b"other bytes!".to_vec())];
        poll(&mut f, &mut s3, &here, &sha256, NOW).expect("poll");
        assert_eq!(f.noticed, [format!("{id} refused material_mismatch")]);
    }

    #[test]
    fn a_refused_line_is_noticed_with_its_reason() {
        let (_r, mut s, _) = store("orders-refused");
        let bidi = vector("refused/text-bidi.json");
        let mut f = Fake::default();
        f.offer(&[&bidi]);
        assert_eq!(
            poll(&mut f, &mut s, &here, &sha256, NOW).expect("poll"),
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
        poll(&mut f, &mut s, &here, &sha256, NOW).expect("poll");
        assert_eq!(f.noticed, [format!("{} refused bad_line", id_of(&leave))]);
        // offered over 64 KiB: refused unclaimed
        let mut f = Fake::default();
        let big = "c".repeat(25) + "a";
        f.offers.push(Answer::Ok(
            format!(r#"{{"v":1,"orders":[{{"id":"{big}","length":70000}}]}}"#).into_bytes(),
        ));
        poll(&mut f, &mut s, &here, &sha256, NOW).expect("poll");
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
        poll(&mut f, &mut s, &here, &sha256, NOW).expect("poll");
        assert!(f.noticed.is_empty());
        assert_eq!(
            Store::open(dir.clone(), NOW).expect("open").notices().len(),
            1,
            "on disk"
        );
        poll(&mut f, &mut s, &here, &sha256, NOW).expect("poll");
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
            poll(&mut f, &mut s2, &here, &sha256, NOW).expect("poll"),
            Polled::Held(Held::DoneListMissing)
        );
        assert!(f.claimed.is_empty());
        let mut f = Fake::default();
        f.offers
            .push(Answer::Ok(br#"{"v":2,"orders":[]}"#.to_vec()));
        assert_eq!(
            poll(&mut f, &mut s, &here, &sha256, NOW).expect("poll"),
            Polled::Unread
        );
        f.offers.push(Answer::Refused(401));
        assert_eq!(
            poll(&mut f, &mut s, &here, &sha256, NOW).expect("poll"),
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
        poll(&mut f, &mut s, &here, &sha256, NOW).expect("poll");
        let unknown = "d".repeat(25) + "a";
        withdraw(
            &mut s,
            &[id.clone(), unknown.clone(), "NOT-AN-ID".to_owned()],
            NOW,
        )
        .expect("withdraw");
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
        poll(&mut f, &mut s2, &here, &sha256, NOW).expect("poll");
        expire(&mut s2, 1_800_003_599).expect("expire");
        assert_eq!(s2.stored().len(), 1);
        expire(&mut s2, 1_800_003_600).expect("expire");
        assert_eq!(s2.ended(&id), Some(End::Expired));
    }
}
