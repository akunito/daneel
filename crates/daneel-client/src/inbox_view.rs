//! The orders that wait for a key, read for the panel (docs/inbox.md, sections 2, 4 and 5). Read-only: the folder is the service's, which
//! checked each line strictly before it stored it (inbox_orders.rs), so it is not checked again here.

use daneel_core::config::Config;
use daneel_json::Value;
use daneel_proto::order::MAX_LINE;
use std::io::Read;
use std::path::{Path, PathBuf};

/// At most as many as the service keeps delivered (inbox_store::MAX_DELIVERED).
const MOST: usize = crate::inbox_store::MAX_DELIVERED;

/// A material as the card names it: never its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Material {
    pub title: String,
    pub kind: String,
    pub length: u64,
}

/// An order in the state `delivered`. `act`, `notify` and `origin` are the contract's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    pub id: String,
    pub act: &'static str,
    pub session: Option<String>,
    /// The conversation the rid file has for `session`: what the panel and the bar find the pane by (the snapshot carries no rid).
    pub conversation: Option<String>,
    pub project: Option<String>,
    pub text: String,
    pub notify: &'static str,
    pub origin: &'static str,
    pub materials: Vec<Material>,
    pub created_at: u64,
    pub expires_at: u64,
}

/// The waiting orders, oldest first. Nothing is read with no `inbox.url`.
pub fn inbox_waiting(config: &Config) -> Vec<Waiting> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let dir = crate::terminal::state_path("inbox");
    waiting(config, dir, crate::inbox::rids_path(), now)
}

fn waiting(config: &Config, dir: Option<PathBuf>, rids: Option<PathBuf>, now: u64) -> Vec<Waiting> {
    match dir {
        Some(d) if config.inbox.is_some() => read(&d, rids, now),
        _ => Vec::new(),
    }
}

/// An expired order is left out: the service ends those, and a stopped one must not leave them shown.
pub(crate) fn read(dir: &Path, rids: Option<PathBuf>, now: u64) -> Vec<Waiting> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut all: Vec<Waiting> = entries
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            if name.starts_with('.') {
                return None;
            }
            let folder = dir.join(&name);
            let state = small(&folder.join("state"))?;
            if state.trim_end() != "delivered" {
                return None;
            }
            // the folder's name is the order's id: two rows never share one
            order(&small(&folder.join("order"))?).filter(|w| w.id == name && w.expires_at > now)
        })
        .collect();
    all.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
    all.truncate(MOST);
    // the rid file only when a row needs it
    if all.iter().any(|w| w.session.is_some())
        && let Some(rids) = rids.and_then(|p| crate::inbox::Rids::load(p).ok())
    {
        for w in &mut all {
            let Some(session) = &w.session else { continue };
            w.conversation = rids
                .lines
                .iter()
                .find(|l| l.rid == *session)
                .map(|l| l.conv.clone());
        }
    }
    all
}

/// A plain file of an order line's size at most (a pipe in its place would hold the open until somebody wrote).
fn small(path: &Path) -> Option<String> {
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut s = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_LINE as u64 + 1)
        .read_to_string(&mut s)
        .ok()?;
    Some(s)
}

fn one_of(v: Option<&Value>, words: &[&'static str], absent: &'static str) -> Option<&'static str> {
    match v {
        None => Some(absent),
        Some(v) => {
            let s = v.as_str()?;
            words.iter().copied().find(|w| *w == s)
        }
    }
}

fn order(line: &str) -> Option<Waiting> {
    let v = daneel_json::parse(line.trim_end()).ok()?;
    let text = |v: &Value, k: &str| v.get(k)?.as_str().map(str::to_owned);
    let number = |v: &Value, k: &str| u64::try_from(v.get(k)?.as_i64()?).ok();
    let act = one_of(v.get("act"), &["leave", "start"], "")?;
    let materials = v
        .get("materials")?
        .as_array()?
        .iter()
        .map(|m| {
            Some(Material {
                title: text(m, "title")?,
                kind: text(m, "type")?,
                length: number(m, "length")?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let session = text(&v, "session");
    let project = text(&v, "project");
    match act {
        "leave" if session.is_some() => {}
        "start" if project.is_some() => {}
        _ => return None,
    }
    Some(Waiting {
        id: text(&v, "id")?,
        act,
        session,
        conversation: None,
        project,
        text: text(&v, "text")?,
        notify: one_of(v.get("notify"), &["low", "normal", "high"], "normal")?,
        origin: one_of(v.get("origin"), &["own", "others", "unknown"], "unknown")?,
        materials,
        created_at: number(&v, "created_at")?,
        expires_at: number(&v, "expires_at")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn vector(name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/inbox/v1/good")
            .join(name);
        std::fs::read_to_string(path).expect("the vector")
    }

    fn id(n: usize) -> String {
        let c = |i: usize| char::from(b'a' + u8::try_from(i % 26).expect("small"));
        format!("{}{}{}a", "a".repeat(23), c(n / 26), c(n))
    }

    fn put(dir: &Path, name: &str, line: &str, state: &str) {
        let folder = dir.join(name);
        std::fs::create_dir_all(&folder).expect("folder");
        std::fs::write(folder.join("order"), line).expect("order");
        std::fs::write(folder.join("state"), state).expect("state");
    }

    fn line(id: &str, created: u64) -> String {
        format!(
            r#"{{"v":1,"id":"{id}","host":"host-a","act":"start","session":null,"project":"p1","agent":"claude","text":"t","materials":[],"nonce":"x","created_at":{created},"expires_at":{}}}"#,
            created + 60
        ) + "\n"
    }

    /// Every file under `dir`, with its bytes and its time.
    fn all(dir: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).expect("dir").flatten() {
            let meta = e.metadata().expect("meta");
            let time = meta.modified().expect("time");
            if meta.is_dir() {
                out.push((e.path(), Vec::new(), time));
                out.extend(all(&e.path()));
            } else {
                out.push((e.path(), std::fs::read(e.path()).expect("file"), time));
            }
        }
        out.sort();
        out
    }

    #[test]
    fn a_stored_line_is_read() {
        let w = order(&vector("leave.json")).expect("parses");
        assert_eq!(w.act, "leave");
        assert_eq!(w.session.as_deref(), Some("fss2thryub2dxpakd6dfprveuu"));
        assert_eq!(w.text, "look at the failing test");
        assert_eq!((w.notify, w.origin), ("normal", "own"));
        assert_eq!((w.created_at, w.expires_at), (1_799_999_940, 1_800_003_600));
    }

    #[test]
    fn only_delivered_orders_are_read_and_nothing_is_written() {
        let root = daneel_lab::LabRoot::new("inbox-view");
        let dir = root.path().join("inbox");
        let good = id(1);
        put(&dir, &good, &line(&good, 5), "delivered");
        put(&dir, &id(2), &line(&id(2), 1), "pasted");
        put(&dir, &id(3), &line(&id(3), 1), "interrupted");
        let hidden = format!(".{}", id(4));
        put(&dir, &hidden, &line(&hidden, 1), "delivered");
        put(&dir, &id(5), "not an order\n", "delivered");
        put(&dir, &id(6), &line(&id(7), 1), "delivered");
        std::fs::write(dir.join("done"), "").expect("done");
        let before = all(&dir);
        let ids: Vec<String> = read(&dir, None, 0).into_iter().map(|w| w.id).collect();
        assert_eq!(ids, [good]);
        assert_eq!(all(&dir), before);
        let none = root.path().join("none");
        assert!(read(&none, None, 0).is_empty() && !none.exists());
    }

    #[test]
    fn an_expired_order_is_left_out() {
        let root = daneel_lab::LabRoot::new("inbox-view-old");
        let dir = root.path().join("inbox");
        // line(): expires 60 s after it was made
        put(&dir, &id(1), &line(&id(1), 100), "delivered");
        put(&dir, &id(2), &line(&id(2), 200), "delivered");
        let got: Vec<String> = read(&dir, None, 160).into_iter().map(|w| w.id).collect();
        assert_eq!(got, [id(2)]);
    }

    #[test]
    fn the_conversation_is_the_rid_files() {
        let root = daneel_lab::LabRoot::new("inbox-view-rids");
        let dir = root.path().join("inbox");
        let rid = "fss2thryub2dxpakd6dfprveuu";
        for (n, session) in [rid, "t7b5khuvwe3jrvetml2u2z77fu"].iter().enumerate() {
            let line = vector("leave.json")
                .replace("hjw2mpu6vk3zraro6vkz3fho3q", &id(n))
                .replace(rid, session);
            put(&dir, &id(n), &line, "delivered");
        }
        let rids = root.path().join("rids");
        std::fs::write(&rids, format!("conv-1\t5\t{rid}\n")).expect("rids");
        let got: Vec<Option<String>> = read(&dir, Some(rids), 0)
            .into_iter()
            .map(|w| w.conversation)
            .collect();
        assert_eq!(got, [Some("conv-1".to_owned()), None]);
    }

    #[test]
    fn with_no_inbox_url_nothing_is_read() {
        let root = daneel_lab::LabRoot::new("inbox-view-off");
        let dir = root.path().join("inbox");
        put(&dir, &id(1), &line(&id(1), 100), "delivered");
        let config = |more: &str| {
            let tree = format!(r#"{{"hosts":{{"host-a":{{}}}},"self":{{"name":"host-a"}}{more}}}"#);
            daneel_core::config::from_value(daneel_json::parse(&tree).expect("JSON"))
                .expect("a configuration")
        };
        let on =
            config(r#","inbox":{"url":"https://inbox.example.org/","token_file":"/srv/token"}"#);
        assert_eq!(waiting(&on, Some(dir.clone()), None, 0).len(), 1);
        assert!(waiting(&config(""), Some(dir), None, 0).is_empty());
    }

    #[test]
    fn at_most_32_the_oldest_first() {
        let root = daneel_lab::LabRoot::new("inbox-view-many");
        let dir = root.path().join("inbox");
        for n in 0..40 {
            put(&dir, &id(n), &line(&id(n), 1000 - n as u64), "delivered");
        }
        let got: Vec<u64> = read(&dir, None, 0).iter().map(|w| w.created_at).collect();
        assert_eq!(got, (961..=992).collect::<Vec<u64>>());
    }
}
