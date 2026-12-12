//! What the palette has run, how often and how lately: the second key of its order.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// Kept at most; the least recent go first.
const KEEP: usize = 200;
const DAY: i64 = 86_400;
/// Read at most: 200 lines are far less.
const MOST: u64 = 64 * 1024;

/// `$XDG_STATE_HOME/daneel/palette` or `~/.local/state/daneel/palette`. As the XDG specification says, a relative one is ignored.
pub fn path() -> Option<PathBuf> {
    let abs = |k| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    abs("XDG_STATE_HOME")
        .or_else(|| abs("HOME").map(|h| h.join(".local/state")))
        .map(|d| d.join("daneel/palette"))
}

/// Nothing there, or unreadable: nothing used yet.
pub fn load(file: &Path) -> Uses {
    let mut text = String::new();
    let read = std::fs::File::open(file).and_then(|f| f.take(MOST).read_to_string(&mut text));
    if read.is_ok() {
        Uses::parse(&text)
    } else {
        Uses::default()
    }
}

/// Whole or not at all: written beside it and renamed over it. Two palettes at once: the last one to close wins, and one use of the other is lost.
pub fn save(uses: &Uses, file: &Path) -> std::io::Result<()> {
    let dir = file.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let temp = dir.join(format!(".palette.{}", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut f| {
            f.write_all(uses.text().as_bytes())?;
            f.sync_all()
        })
        .and_then(|()| std::fs::rename(&temp, file));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

#[derive(Default, Debug, PartialEq)]
pub struct Uses {
    by_id: HashMap<String, (u32, i64)>,
}

impl Uses {
    /// One `id count last_unix` a line; what is not that is left out.
    pub fn parse(text: &str) -> Self {
        let mut by_id = HashMap::new();
        for l in text.lines() {
            let mut f = l.split(' ');
            let (Some(id), Some(n), Some(t), None) = (f.next(), f.next(), f.next(), f.next())
            else {
                continue;
            };
            if let (true, Ok(n), Ok(t)) = (valid(id), n.parse::<u32>(), t.parse::<i64>()) {
                by_id.insert(id.to_owned(), (n, t));
            }
        }
        if by_id.len() > KEEP {
            let mut all: Vec<(String, (u32, i64))> = by_id.drain().collect();
            all.sort_unstable_by(|a, b| (b.1.1, &b.0).cmp(&(a.1.1, &a.0)));
            all.truncate(KEEP);
            by_id.extend(all);
        }
        Uses { by_id }
    }

    pub fn text(&self) -> String {
        let mut all: Vec<_> = self.by_id.iter().collect();
        all.sort_unstable_by(|a, b| a.0.cmp(b.0));
        let mut out = String::with_capacity(all.len() * 48);
        for (id, (n, t)) in all {
            let _ = writeln!(out, "{id} {n} {t}");
        }
        out
    }

    pub fn bump(&mut self, id: &str, now: i64) {
        if !valid(id) {
            return;
        }
        let e = self.by_id.entry(id.to_owned()).or_insert((0, now));
        *e = (e.0.saturating_add(1), now);
        if self.by_id.len() > KEEP {
            self.drop_oldest();
        }
    }

    /// How often, halved for every week since the last time; 0 for never.
    pub fn weight(&self, id: &str, now: i64) -> u32 {
        self.by_id.get(id).map_or(0, |&(n, t)| {
            let weeks = (now.saturating_sub(t).max(0) / (7 * DAY)).min(31) as u32;
            n.saturating_mul(1024) >> weeks
        })
    }

    /// Used since a day ago.
    pub fn lately(&self, id: &str, now: i64) -> bool {
        self.by_id
            .get(id)
            .is_some_and(|&(_, t)| now.saturating_sub(t) < DAY)
    }

    fn drop_oldest(&mut self) {
        let oldest = self
            .by_id
            .iter()
            .min_by(|a, b| (a.1.1, a.0).cmp(&(b.1.1, b.0)));
        if let Some(id) = oldest.map(|(id, _)| id.clone()) {
            self.by_id.remove(&id);
        }
    }
}

/// One word of printable characters: an id never makes another line or field.
fn valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= 200 && !id.chars().any(|c| c.is_whitespace() || c.is_control())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    #[test]
    fn round_trip_and_what_is_left_out() {
        let u = Uses::parse(
            "client.next 3 1799999000\nbad\nx y z\nsession:host-b/1-2/3 1 1799000000\n has space 1 2\nn -1 5\n",
        );
        assert_eq!(u.by_id.len(), 2, "{u:?}");
        assert_eq!(Uses::parse(&u.text()), u);
    }

    #[test]
    fn often_and_lately() {
        let mut u = Uses::default();
        u.bump("a", NOW);
        u.bump("a", NOW);
        u.bump("b", NOW - 8 * DAY);
        u.bump("b", NOW - 8 * DAY);
        u.bump("b", NOW - 8 * DAY);
        assert_eq!(u.weight("never", NOW), 0);
        // three a week ago count less than two today
        assert!(u.weight("a", NOW) > u.weight("b", NOW));
        assert!(u.lately("a", NOW) && !u.lately("b", NOW));
        // a hostile or broken id never reaches the file as more than one line
        u.bump("x\ny 9 9", NOW);
        u.bump("", NOW);
        assert_eq!(Uses::parse(&u.text()), Uses::parse(&u.text()));
        assert_eq!(u.text().lines().count(), 2);
    }

    #[test]
    fn saved_whole_and_only_for_this_user() {
        use std::os::unix::fs::PermissionsExt;
        let root = daneel_lab::LabRoot::new("recent");
        let file = root.path().join("state/daneel/palette");
        assert_eq!(load(&file), Uses::default());
        let mut u = Uses::default();
        u.bump("client.next", NOW);
        save(&u, &file).expect("saved");
        u.bump("client.next", NOW);
        save(&u, &file).expect("saved again");
        assert_eq!(load(&file), u);
        let mode = |p: &Path| std::fs::metadata(p).expect("there").permissions().mode() & 0o777;
        assert_eq!(
            (mode(file.parent().expect("dir")), mode(&file)),
            (0o700, 0o600)
        );
        let left: Vec<_> = std::fs::read_dir(file.parent().expect("dir"))
            .expect("dir")
            .collect();
        assert_eq!(left.len(), 1, "{left:?}");
    }

    #[test]
    fn a_big_file_is_read_quickly_and_odd_times_do_not_overflow() {
        let mut big = String::new();
        for i in 0..9000 {
            big.push_str(&format!("i{i} 1 {}\n", NOW - i));
        }
        let t = std::time::Instant::now();
        let u = Uses::parse(&big);
        assert!(
            t.elapsed() < std::time::Duration::from_millis(200),
            "{:?}",
            t.elapsed()
        );
        assert_eq!(u.by_id.len(), KEEP);
        assert!(u.weight("i0", NOW) > 0 && u.weight("i8999", NOW) == 0);
        let u = Uses::parse(&format!("a 1 {}\nb 1 {}\n", i64::MIN, i64::MAX));
        assert_eq!((u.weight("a", NOW), u.lately("a", NOW)), (0, false));
        let _ = u.weight("b", NOW);
        let _ = u.lately("b", i64::MIN);
    }

    #[test]
    fn keeps_the_latest_200() {
        let mut u = Uses::default();
        for i in 0..250 {
            u.bump(&format!("id{i}"), NOW + i);
        }
        assert_eq!(u.by_id.len(), KEEP);
        assert_eq!(u.weight("id49", NOW + 300), 0);
        assert!(u.weight("id50", NOW + 300) > 0);
    }
}
