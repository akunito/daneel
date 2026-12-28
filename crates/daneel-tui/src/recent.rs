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
    state("palette")
}

fn state(name: &str) -> Option<PathBuf> {
    let abs = |k| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    abs("XDG_STATE_HOME")
        .or_else(|| abs("HOME").map(|h| h.join(".local/state")))
        .map(|d| d.join("daneel").join(name))
}

/// What `p` last chose (`daneel/panel-by`: `project` or `machine`); None: never, or unreadable, and panel.by_project says.
pub fn by_project(file: &Path) -> Option<bool> {
    let mut text = String::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(64).read_to_string(&mut text))
        .ok()?;
    match text.trim_end() {
        "project" => Some(true),
        "machine" => Some(false),
        _ => None,
    }
}

/// `$XDG_STATE_HOME/daneel/panel-by`.
pub fn by_project_path() -> Option<PathBuf> {
    state("panel-by")
}

/// Whole or not at all, as `save`.
pub fn save_by_project(on: bool, file: &Path) -> std::io::Result<()> {
    // no fsync: one word of preference, at a key press on the panel's thread; the rename keeps it whole
    write_whole(file, if on { "project\n" } else { "machine\n" }, false)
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
    write_whole(file, &uses.text(), true)
}

fn write_whole(file: &Path, text: &str, sync: bool) -> std::io::Result<()> {
    let dir = file.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("state");
    let temp = dir.join(format!(".{name}.{}", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut f| {
            f.write_all(text.as_bytes())?;
            if sync { f.sync_all() } else { Ok(()) }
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

    /// What `p` chose is read back; a file that says neither, or none, is "never chosen" and the setting decides.
    #[test]
    fn the_rows_by_project_are_kept_whole() {
        let root = daneel_lab::LabRoot::new("by");
        let file = root.path().join("state/daneel/panel-by");
        assert_eq!(by_project(&file), None);
        save_by_project(true, &file).expect("saved");
        assert_eq!(by_project(&file), Some(true));
        save_by_project(false, &file).expect("saved again");
        assert_eq!(by_project(&file), Some(false));
        std::fs::write(&file, "projec").expect("write");
        assert_eq!(by_project(&file), None);
        let left: Vec<_> = std::fs::read_dir(file.parent().expect("dir"))
            .expect("dir")
            .collect();
        assert_eq!(left.len(), 1, "{left:?}");
    }

    fn lines(n: i64) -> String {
        let mut big = String::new();
        for i in 0..n {
            let _ = writeln!(big, "i{i} 1 {}", NOW - i);
        }
        big
    }

    /// How much longer one `parse` of 8 times the lines takes than 8 of the lines: 1 where it is linear. The least of 9 turns of each, taken in
    /// turns. What is guarded is no quadratic trim (before 2b057288: a scan of every id for each one dropped), not a time: a bound of 200 ms on
    /// 9000 lines was red at a load of ~40 (303 ms, 2026-12-26). Both sides do the same work and take as long, so a loaded machine takes its
    /// share of both alike: one parse of each size against each other, the big one (25 ms) never ran a whole time slice undisturbed where the
    /// small one (1.5 ms) did, and linear measured 8.9-18.0 for 8 times the lines at load ~30 on two busy CPUs, over 24 once in 20 (quadratic
    /// 57-98). This way, on a debug build, 20 runs each: linear 1.01-1.35 calm and 0.82-1.32 on two busy CPUs (where the 200 ms bound was red
    /// twice, 233 and 367 ms), the old quadratic trim 9.5-11.3 calm and 8.3-18.7 loaded.
    fn growth(parse: fn(&str) -> Uses) -> f64 {
        let (small, big) = (lines(400), lines(3200));
        let least = |text: &str, times: u32, best: &mut std::time::Duration| {
            let t = std::time::Instant::now();
            for _ in 0..times {
                std::hint::black_box(parse(std::hint::black_box(text)));
            }
            *best = (*best).min(t.elapsed());
        };
        let (mut s, mut b) = (std::time::Duration::MAX, std::time::Duration::MAX);
        for _ in 0..9 {
            least(&small, 8, &mut s);
            least(&big, 1, &mut b);
        }
        b.as_secs_f64() / s.as_secs_f64().max(1e-9)
    }

    /// Linear is about 1, the old quadratic trim about 10: the line between them, with room of over twice either way of what was measured.
    const LINEAR: f64 = 3.5;

    /// The trim as it was before 2b057288 (one scan of every id for each one dropped): `growth`'s negative.
    fn quadratic_parse(text: &str) -> Uses {
        let mut by_id = HashMap::new();
        for l in text.lines() {
            let mut f = l.split(' ');
            if let (Some(id), Some(n), Some(t)) = (f.next(), f.next(), f.next())
                && let (Ok(n), Ok(t)) = (n.parse::<u32>(), t.parse::<i64>())
            {
                by_id.insert(id.to_owned(), (n, t));
            }
        }
        let mut u = Uses { by_id };
        while u.by_id.len() > KEEP {
            u.drop_oldest();
        }
        u
    }

    #[test]
    fn a_quadratic_trim_is_seen_as_one() {
        let g = growth(quadratic_parse);
        assert!(
            g > LINEAR,
            "8 times the lines took {g:.2} times as long as 8 parses"
        );
    }

    #[test]
    fn a_big_file_is_read_in_linear_time_and_odd_times_do_not_overflow() {
        let g = growth(Uses::parse);
        assert!(
            g < LINEAR,
            "8 times the lines took {g:.2} times as long as 8 parses"
        );
        let u = Uses::parse(&lines(9000));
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
