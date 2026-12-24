//! The inbox's orders on disk (docs/inbox.md, section 5): `$XDG_STATE_HOME/daneel/inbox/`, 0700. One folder an order, `<id>/`, with
//! `order` (its line, exactly), `<n>.<type>` (its materials) and `state`; the done list `done`; the notices waiting for a 2xx `notices`.
//! Every file 0600, written by a temporary name, synced, renamed, its folder synced. None of it goes into a log, a save or an export.

use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// At most this many orders wait for a key: then nothing new is claimed (`full`).
pub(crate) const MAX_DELIVERED: usize = 32;
/// The done list's lines at most (`done_full`).
pub(crate) const MAX_DONE: usize = 4096;
/// Notices waiting for a 2xx at most (`notices_full`).
pub(crate) const MAX_NOTICES: usize = 512;
const DAY: u64 = 24 * 60 * 60;

/// Where an order stands here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Delivered,
    /// Written before the paste: after a crash it is never pasted again.
    Interrupted,
    Pasted,
}

impl State {
    pub(crate) fn word(self) -> &'static str {
        match self {
            State::Delivered => "delivered",
            State::Interrupted => "interrupted",
            State::Pasted => "pasted",
        }
    }

    fn from_word(w: &str) -> Option<State> {
        match w {
            "delivered" => Some(State::Delivered),
            "interrupted" => Some(State::Interrupted),
            "pasted" => Some(State::Pasted),
            _ => None,
        }
    }
}

/// How an order ended, in the done list and in its notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    Pasted,
    Interrupted,
    Expired,
    Refused,
    Withdrawn,
}

impl End {
    pub(crate) fn word(self) -> &'static str {
        match self {
            End::Pasted => "pasted",
            End::Interrupted => "interrupted",
            End::Expired => "expired",
            End::Refused => "refused",
            End::Withdrawn => "withdrawn",
        }
    }

    fn from_word(w: &str) -> Option<End> {
        match w {
            "pasted" => Some(End::Pasted),
            "interrupted" => Some(End::Interrupted),
            "expired" => Some(End::Expired),
            "refused" => Some(End::Refused),
            "withdrawn" => Some(End::Withdrawn),
            _ => None,
        }
    }
}

/// Why nothing new is claimed now: the report's `inbox` field (section 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Held {
    Full,
    DoneFull,
    DoneListMissing,
    NoticesFull,
}

impl Held {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Held::Full => "full",
            Held::DoneFull => "done_full",
            Held::DoneListMissing => "done_list_missing",
            Held::NoticesFull => "notices_full",
        }
    }
}

/// One file, whole or not at all: beside it by a temporary name, synced, renamed over it, the folder synced.
fn write_whole(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let temp = dir.join(format!(".{name}.{}", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut f| {
            f.write_all(bytes)?;
            f.sync_all()
        })
        .and_then(|()| std::fs::rename(&temp, dir.join(name)))
        .and_then(|()| std::fs::File::open(dir)?.sync_all());
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

/// A folder of this user's alone, made if missing (its parent synced then), 0700 also when it was there.
fn folder(dir: &Path) -> io::Result<()> {
    if !dir.exists() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        if let Some(up) = dir.parent() {
            std::fs::File::open(up)?.sync_all()?;
        }
    }
    let mode = std::fs::metadata(dir)?.permissions().mode() & 0o777;
    if mode != 0o700 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// One line of the done list: an id that ended, how, and until when (unix s) it is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Done {
    pub id: String,
    pub end: End,
    pub until: u64,
}

/// One notice waiting for a 2xx: an order's id, its state word, and with a refusal its reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Notice {
    pub id: String,
    pub state: &'static str,
    pub reason: Option<&'static str>,
}

/// The inbox folder as the service holds it.
pub(crate) struct Store {
    dir: PathBuf,
    /// None: the done list could not be read (or went missing after a first use): nothing is claimed.
    done: Option<Vec<Done>>,
    notices: Vec<Notice>,
}

impl Store {
    /// The folder, made on a first use with an empty done list; afterwards a missing or unreadable done list claims nothing.
    pub(crate) fn open(dir: PathBuf, now: u64) -> io::Result<Store> {
        let first = !dir.exists();
        folder(&dir)?;
        if first {
            write_whole(&dir, "done", b"")?;
        }
        let done = std::fs::read_to_string(dir.join("done")).ok().map(|t| {
            t.lines()
                .filter_map(|l| {
                    let mut f = l.split(' ');
                    let (id, end, until) = (f.next()?, f.next()?, f.next()?);
                    Some(Done {
                        id: daneel_proto::order::is_spelled(id).then(|| id.to_owned())?,
                        end: End::from_word(end)?,
                        until: until.parse().ok()?,
                    })
                })
                // what is past its time is forgotten at the next write
                .filter(|d| d.until > now)
                .collect()
        });
        let notices = std::fs::read_to_string(dir.join("notices"))
            .map(|t| t.lines().filter_map(notice_of).collect())
            .unwrap_or_default();
        Ok(Store { dir, done, notices })
    }

    /// Why nothing new may be claimed now, if anything.
    pub(crate) fn held(&self) -> Option<Held> {
        let Some(done) = &self.done else {
            return Some(Held::DoneListMissing);
        };
        if self.notices.len() >= MAX_NOTICES {
            Some(Held::NoticesFull)
        } else if done.len() >= MAX_DONE {
            Some(Held::DoneFull)
        } else if self.stored().len() >= MAX_DELIVERED {
            Some(Held::Full)
        } else {
            None
        }
    }

    /// How an id ended here, if it did.
    pub(crate) fn ended(&self, id: &str) -> Option<End> {
        self.done
            .as_ref()?
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.end)
    }

    /// The orders stored here, their id and state (a folder that is not one: left out).
    pub(crate) fn stored(&self) -> Vec<(String, State)> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        entries
            .filter_map(|e| {
                let name = e.ok()?.file_name().into_string().ok()?;
                daneel_proto::order::is_spelled(&name).then_some(())?;
                let state = std::fs::read_to_string(self.dir.join(&name).join("state")).ok()?;
                Some((name, State::from_word(state.trim_end())?))
            })
            .collect()
    }

    /// An order's line as stored.
    pub(crate) fn line(&self, id: &str) -> Option<Vec<u8>> {
        std::fs::read(self.dir.join(id).join("order")).ok()
    }

    /// Stores a checked order: its line, its materials as `<n>.<type>`, state delivered; in a folder of its own made under a temporary name
    /// and renamed whole, so a crash leaves it all or nothing.
    pub(crate) fn put(
        &mut self,
        id: &str,
        line: &[u8],
        materials: &[(String, Vec<u8>)],
    ) -> io::Result<()> {
        let temp = self.dir.join(format!(".{id}.{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::DirBuilder::new().mode(0o700).create(&temp)?;
        let written = (|| {
            write_whole(&temp, "order", line)?;
            for (name, bytes) in materials {
                write_whole(&temp, name, bytes)?;
            }
            write_whole(&temp, "state", State::Delivered.word().as_bytes())?;
            std::fs::rename(&temp, self.dir.join(id))?;
            std::fs::File::open(&self.dir)?.sync_all()
        })();
        if written.is_err() {
            let _ = std::fs::remove_dir_all(&temp);
        }
        written
    }

    /// Sets a stored order's state (interrupted is written before the paste, so a crash never pastes it twice).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the key's step writes interrupted with it, before the paste"
        )
    )]
    pub(crate) fn set(&self, id: &str, state: State) -> io::Result<()> {
        write_whole(&self.dir.join(id), "state", state.word().as_bytes())
    }

    /// An order ended: in the done list (synced) first, then its folder gone. `expires_at`: the order's; a refusal is kept at most 8 days.
    pub(crate) fn end(&mut self, id: &str, end: End, expires_at: u64, now: u64) -> io::Result<()> {
        let Some(done) = &mut self.done else {
            return Err(io::Error::other("the done list could not be read"));
        };
        let until = match end {
            End::Refused => expires_at
                .saturating_add(DAY)
                .min(now.saturating_add(8 * DAY)),
            _ => expires_at.saturating_add(DAY),
        };
        done.retain(|d| d.id != id && d.until > now);
        done.push(Done {
            id: id.to_owned(),
            end,
            until,
        });
        let text: String = done
            .iter()
            .map(|d| format!("{} {} {}\n", d.id, d.end.word(), d.until))
            .collect();
        write_whole(&self.dir, "done", text.as_bytes())?;
        let gone = self.dir.join(id);
        if gone.exists() {
            std::fs::remove_dir_all(&gone)?;
            std::fs::File::open(&self.dir)?.sync_all()?;
        }
        Ok(())
    }

    /// A notice to send, kept (synced) until a 2xx; one of the same id and state replaces none (it is the same notice).
    pub(crate) fn notice(&mut self, n: Notice) -> io::Result<()> {
        if self
            .notices
            .iter()
            .any(|o| o.id == n.id && o.state == n.state)
        {
            return Ok(());
        }
        self.notices.push(n);
        self.save_notices()
    }

    /// The notices waiting, oldest first.
    pub(crate) fn notices(&self) -> &[Notice] {
        &self.notices
    }

    /// A notice the server took (2xx).
    pub(crate) fn sent(&mut self, id: &str, state: &str) -> io::Result<()> {
        self.notices.retain(|n| !(n.id == id && n.state == state));
        self.save_notices()
    }

    fn save_notices(&self) -> io::Result<()> {
        let text: String = self
            .notices
            .iter()
            .map(|n| {
                format!(
                    "{} {}{}\n",
                    n.id,
                    n.state,
                    n.reason.map(|r| format!(" {r}")).unwrap_or_default()
                )
            })
            .collect();
        write_whole(&self.dir, "notices", text.as_bytes())
    }
}

/// A notice's line, its words known only (a line written by another version is left out).
fn notice_of(l: &str) -> Option<Notice> {
    let mut f = l.split(' ');
    let id = f
        .next()
        .filter(|id| daneel_proto::order::is_spelled(id))?
        .to_owned();
    let word = f.next()?;
    let state = [
        "delivered",
        "interrupted",
        "pasted",
        "expired",
        "refused",
        "withdrawn",
    ]
    .into_iter()
    .find(|w| *w == word)?;
    let reason = match f.next() {
        None => None,
        Some(r) => Some(daneel_proto::order::Reason::from_word(r)?.word()),
    };
    (f.next().is_none()).then_some(Notice { id, state, reason })
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbba";

    fn store(test: &str) -> (daneel_lab::LabRoot, PathBuf) {
        let root = daneel_lab::LabRoot::new(test);
        let dir = root.path().join("state").join("inbox");
        (root, dir)
    }

    fn mode(p: &Path) -> u32 {
        std::fs::metadata(p).expect("meta").permissions().mode() & 0o777
    }

    #[test]
    fn an_order_is_stored_whole_and_this_users_alone() {
        let (_r, dir) = store("inbox-store-put");
        let mut s = Store::open(dir.clone(), 100).expect("open");
        assert_eq!(s.held(), None, "a first use: an empty done list");
        assert_eq!(mode(&dir), 0o700);
        s.put(
            A,
            b"{\"v\":1}\n",
            &[("1.txt".to_owned(), b"hello".to_vec())],
        )
        .expect("put");
        assert_eq!(s.stored(), [(A.to_owned(), State::Delivered)]);
        assert_eq!(s.line(A).as_deref(), Some(&b"{\"v\":1}\n"[..]));
        for f in ["order", "1.txt", "state"] {
            assert_eq!(mode(&dir.join(A).join(f)), 0o600, "{f}");
        }
        assert_eq!(mode(&dir.join(A)), 0o700);
        // nothing left of the temporary names
        let names: Vec<String> = std::fs::read_dir(&dir)
            .expect("dir")
            .map(|e| e.expect("e").file_name().into_string().expect("utf-8"))
            .collect();
        assert!(names.iter().all(|n| !n.starts_with('.')), "{names:?}");
        s.set(A, State::Interrupted).expect("set");
        assert_eq!(
            Store::open(dir, 100).expect("open").stored(),
            [(A.to_owned(), State::Interrupted)]
        );
    }

    #[test]
    fn an_end_is_kept_until_a_day_after_expiry_and_its_folder_goes() {
        let (_r, dir) = store("inbox-store-end");
        let mut s = Store::open(dir.clone(), 1000).expect("open");
        s.put(A, b"x\n", &[]).expect("put");
        s.end(A, End::Pasted, 5000, 1000).expect("end");
        assert!(!dir.join(A).exists());
        assert_eq!(s.ended(A), Some(End::Pasted));
        // a refusal: a day after expiry, but never past 8 days from now
        s.end(B, End::Refused, 10 * DAY, 1000).expect("end");
        let read = |now| Store::open(dir.clone(), now).expect("open");
        assert_eq!(read(5000 + DAY - 1).ended(A), Some(End::Pasted));
        assert_eq!(read(5000 + DAY).ended(A), None, "forgotten past its time");
        assert_eq!(read(1000 + 8 * DAY - 1).ended(B), Some(End::Refused));
        assert_eq!(read(1000 + 8 * DAY).ended(B), None);
    }

    #[test]
    fn a_lost_done_list_claims_nothing() {
        let (_r, dir) = store("inbox-store-lost");
        drop(Store::open(dir.clone(), 1).expect("open"));
        std::fs::remove_file(dir.join("done")).expect("rm");
        let mut s = Store::open(dir.clone(), 1).expect("open");
        assert_eq!(
            s.held(),
            Some(Held::DoneListMissing),
            "missing after a first use"
        );
        assert!(
            s.end(A, End::Expired, 10, 1).is_err(),
            "and no end is written over it"
        );
        std::fs::write(dir.join("done"), [0xff, 0xfe]).expect("write");
        assert_eq!(
            Store::open(dir, 1).expect("open").held(),
            Some(Held::DoneListMissing),
            "unreadable"
        );
    }

    #[test]
    fn the_caps_hold_new_claims() {
        let (_r, dir) = store("inbox-store-caps");
        let mut s = Store::open(dir.clone(), 1).expect("open");
        let id = |n: usize| {
            crate::inbox::spell(&[
                (n % 251) as u8,
                (n / 251) as u8,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ])
        };
        for n in 0..MAX_DELIVERED {
            s.put(&id(n), b"x\n", &[]).expect("put");
        }
        assert_eq!(s.held(), Some(Held::Full));
        let (_r2, dir2) = store("inbox-store-caps2");
        let mut s = Store::open(dir2.clone(), 1).expect("open");
        for n in 0..MAX_NOTICES {
            s.notice(Notice {
                id: id(n),
                state: "delivered",
                reason: None,
            })
            .expect("notice");
        }
        assert_eq!(s.held(), Some(Held::NoticesFull));
        s.sent(&id(0), "delivered").expect("sent");
        assert_eq!(s.held(), None);
        let text: String = (0..MAX_DONE)
            .map(|n| format!("{} pasted 99\n", id(n)))
            .collect();
        std::fs::write(dir2.join("done"), text).expect("write");
        assert_eq!(
            Store::open(dir2, 1).expect("open").held(),
            Some(Held::DoneFull)
        );
        let _ = dir;
    }

    #[test]
    fn notices_wait_on_disk_until_the_server_takes_them() {
        let (_r, dir) = store("inbox-store-notices");
        let mut s = Store::open(dir.clone(), 1).expect("open");
        s.notice(Notice {
            id: A.to_owned(),
            state: "refused",
            reason: Some("bad_text"),
        })
        .expect("notice");
        s.notice(Notice {
            id: A.to_owned(),
            state: "refused",
            reason: Some("bad_text"),
        })
        .expect("again");
        s.notice(Notice {
            id: B.to_owned(),
            state: "delivered",
            reason: None,
        })
        .expect("notice");
        assert_eq!(mode(&dir.join("notices")), 0o600);
        let back = Store::open(dir.clone(), 1).expect("open");
        assert_eq!(back.notices().len(), 2, "the same notice once");
        assert_eq!(
            back.notices().first().and_then(|n| n.reason),
            Some("bad_text")
        );
        s.sent(A, "refused").expect("sent");
        assert_eq!(
            Store::open(dir.clone(), 1).expect("open").notices().len(),
            1
        );
        // a line of another version is left out, not guessed
        std::fs::write(
            dir.join("notices"),
            format!("{A} refused no_such_reason\n{B} claimed\n{B} pasted\n"),
        )
        .expect("write");
        let n = Store::open(dir, 1).expect("open");
        assert_eq!(
            n.notices(),
            [Notice {
                id: B.to_owned(),
                state: "pasted",
                reason: None
            }]
        );
    }
}
