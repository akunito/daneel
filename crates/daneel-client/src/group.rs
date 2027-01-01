//! A tab's group (the window option `@daneel_group`), and each group's colour slot and fold, which are this desktop's.

use daneel_core::config::Config;
use daneel_core::{Code, Error};
use daneel_json::Value;
use daneel_transport::{last_arg, local_tmux, local_tmux_bytes};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::{File, TryLockError};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The window option that says a tab's group.
pub const OPTION: &str = "@daneel_group";
use crate::bar_layout::TAKEN;
const HEADER: &str = "daneel-groups 1";
const SLOTS: u8 = 8;
/// Read at most of the state file.
const MOST: u64 = 64 * 1024;
const DEADLINE: Duration = Duration::from_secs(3);
/// ls's group of each pane: what ls answers waits for it, so a server that froze since the report holds it up this long at most. 500 ms was
/// too long: tests/bar.rs a_frozen_tmux_server_holds_up_nothing measured a first change of 1.03 s frozen against 0.50 s free (bound twice
/// free). A list-windows that answers later only leaves the groups null, which ls --json says is unknown.
const TAG_DEADLINE: Duration = Duration::from_millis(200);
/// One window a line, the name last: tmux 3.8a refuses a window name with a control character ("invalid window name"), so it holds no tab or newline.
const WINDOWS: &str =
    "#{session_id}\t#{window_id}\t#{window_index}\t#{window_active}\t#{window_name}";
/// Not a view's session (`_dnl_N`, agent/daneel-agent): it links a viewed tab in, and by name it sorts before the tab's own.
const NOT_A_VIEW: &str = "#{!:#{@dnl_agent}}";
/// Windows asked for in one command list: tmux refuses a list past its 16 KiB message ("command too long"), about 200 of these.
pub(crate) const AT_ONCE: usize = 100;

/// The one rule for a group's name: daneel-core's, which the configuration's asks.private_groups takes too.
pub fn name_ok(name: &str) -> bool {
    daneel_core::config::valid_group(name)
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Look {
    /// 0: automatic (`slots`).
    pub slot: u8,
    pub folded: bool,
}

/// Why the state file was not (all) read.
#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    Missing,
    Unreadable,
    BadLines,
    OtherVersion,
    /// Not one of ours: its first line is another thing's.
    Foreign,
    /// Empty, or not ended by a newline (every line `text` writes ends with one): cut, as a power loss between the rename and its sync
    /// leaves it (`Unsynced`). Its cut line is left out; the next change writes it whole.
    Cut,
    TooLarge,
}

/// What this desktop keeps of each group; only what is not the default.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Looks(BTreeMap<String, Look>);

impl Looks {
    /// `daneel-groups 1`, then `SLOT FOLDED NAME` a line: the name is the rest of it (it holds no control character, so no newline).
    pub fn parse(text: &str) -> (Self, Option<Problem>) {
        let mut looks = Looks::default();
        // a line cut short could still read as a name (`1 0 we` of `1 0 web`): only whole lines are taken
        let (whole, cut) = match text.rfind('\n') {
            Some(n) if n + 1 == text.len() => (text, false),
            Some(n) => (&text[..=n], true),
            // no line ended: ours cut (empty, the start of our header, or a block the disk left as zeros), else a first line judged as
            // ever (another program's or another version's file is refused and left as it is: audit)
            None if text.is_empty() || HEADER.starts_with(text) || text.bytes().all(|b| b == 0) => {
                ("", true)
            }
            None => (text, false),
        };
        let mut lines = whole.lines();
        let first = lines.next();
        if cut && first.is_none() {
            return (looks, Some(Problem::Cut));
        }
        match first {
            None | Some(HEADER) => {}
            Some(h) if h.starts_with("daneel-groups ") => {
                return (looks, Some(Problem::OtherVersion));
            }
            Some(_) => return (looks, Some(Problem::Foreign)),
        }
        let mut problem = None;
        for l in lines {
            let mut f = l.splitn(3, ' ');
            let slot = f
                .next()
                .and_then(|s| s.parse::<u8>().ok())
                .filter(|&s| s <= SLOTS);
            let folded = match f.next() {
                Some("0") => Some(false),
                Some("1") => Some(true),
                _ => None,
            };
            match (slot, folded, f.next()) {
                (Some(slot), Some(folded), Some(name)) if name_ok(name) => {
                    looks.put(name, Look { slot, folded });
                }
                _ => problem = Some(Problem::BadLines),
            }
        }
        (looks, if cut { Some(Problem::Cut) } else { problem })
    }

    pub fn text(&self) -> String {
        let mut out = format!("{HEADER}\n");
        for (name, l) in &self.0 {
            let _ = writeln!(out, "{} {} {name}", l.slot, u8::from(l.folded));
        }
        out
    }

    pub fn of(&self, name: &str) -> Look {
        self.0.get(name).copied().unwrap_or_default()
    }

    pub fn put(&mut self, name: &str, look: Look) {
        if look == Look::default() {
            self.0.remove(name);
        } else {
            self.0.insert(name.to_owned(), look);
        }
    }
}

/// `$XDG_STATE_HOME/daneel/groups` or `~/.local/state/daneel/groups`, as the palette's file is found: a relative one is ignored.
pub fn path_from(get: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    let abs = |k| get(k).map(PathBuf::from).filter(|p| p.is_absolute());
    abs("XDG_STATE_HOME")
        .or_else(|| abs("HOME").map(|h| h.join(".local/state")))
        .map(|d| d.join("daneel/groups"))
}

fn path() -> Option<PathBuf> {
    path_from(|k| std::env::var_os(k))
}

/// doctor's line for a looks file that a power loss may have cut (empty, or its last line not ended): what is whole is read, the rest is not,
/// and the next change writes it whole. None in any other state (group ls says the others).
pub fn file_note() -> Option<String> {
    note_of(&path()?)
}

fn note_of(file: &Path) -> Option<String> {
    matches!(load(file).1, Some(Problem::Cut)).then(|| {
        format!(
            "warn  groups: {} is empty or cut (a power loss while it was written?): the colours and folds of its whole lines are kept, the rest is not, and the next change of a group's look writes it whole",
            file.display()
        )
    })
}

/// The looks kept here; the defaults where they cannot be read.
pub fn looks() -> Looks {
    path().map(|f| load(&f).0).unwrap_or_default()
}

pub fn load(file: &Path) -> (Looks, Option<Problem>) {
    let failed = |p| (Looks::default(), Some(p));
    // only a plain file is opened: a pipe there would hold the open until somebody wrote
    match std::fs::metadata(file) {
        Ok(m) if m.is_file() => {}
        Ok(_) => return failed(Problem::Unreadable),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return failed(Problem::Missing),
        Err(_) => return failed(Problem::Unreadable),
    }
    let mut text = String::new();
    // one byte more than is taken, to tell a file that is too large from one that just fits
    let read = File::open(file).and_then(|f| f.take(MOST + 1).read_to_string(&mut text));
    match read {
        Ok(n) if n as u64 <= MOST => Looks::parse(&text),
        Ok(_) => failed(Problem::TooLarge),
        // cut inside a character, when too large
        Err(_) if std::fs::metadata(file).is_ok_and(|m| m.len() > MOST) => {
            failed(Problem::TooLarge)
        }
        Err(_) => failed(Problem::Unreadable),
    }
}

/// The lab's slow disk (daneel-cli's testkit, DANEEL_LAB_SYNC_MS): each sync of the looks file waits that long first. Unset: none.
static SYNC_DELAY: std::sync::OnceLock<Duration> = std::sync::OnceLock::new();

pub fn set_sync_delay(d: Duration) {
    let _ = SYNC_DELAY.set(d);
}

fn synced(f: &File) -> std::io::Result<()> {
    if let Some(&d) = SYNC_DELAY.get() {
        std::thread::sleep(d); // sleep: the lab's slow disk
    }
    f.sync_all()
}

/// The looks file written whole and renamed over the old one, not yet on the disk: `sync` it once what waits for it (the layout) has been
/// asked for, out of the lock. A person's fold waited for the disk before (1 Jan, measured on a builder: its fsync took 3 to more than 5 s,
/// and the fold came that late). The rename is atomic against another writer; a power loss before the sync may leave the file empty or
/// cut, which loads as far as its lines are whole (empty: no looks; `Problem::Cut`), said by doctor, never an error of the layout.
#[must_use = "sync it after the layout"]
pub(crate) struct Unsynced(File);

impl Unsynced {
    pub(crate) fn sync(self) {
        let _ = synced(&self.0);
    }
}

/// Whole or not at all: written beside it and renamed over it. Under `lock` only, so the temp name is one writer's.
fn save(looks: &Looks, file: &Path) -> std::io::Result<Unsynced> {
    let dir = file.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    let temp = dir.join(format!(".groups.{}", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut f| {
            f.write_all(looks.text().as_bytes())?;
            Ok(f)
        })
        .and_then(|f| std::fs::rename(&temp, file).map(|()| Unsynced(f)));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

/// Held until dropped, over the read and the write: without it writers at once lose changes (measured: 20 of them kept 1). An advisory lock on a file of its own, as the
/// state file is replaced by each write.
pub(crate) fn lock(file: &Path, name: &str) -> std::io::Result<File> {
    lock_in(file.parent().ok_or(std::io::ErrorKind::InvalidInput)?, name)
}

/// A lock of that name in `dir`, held until dropped; an error after `DEADLINE`.
pub(crate) fn lock_in(dir: &Path, name: &str) -> std::io::Result<File> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let held = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(dir.join(name))?;
    let end = Instant::now() + DEADLINE;
    loop {
        match held.try_lock() {
            Ok(()) => return Ok(held),
            Err(TryLockError::WouldBlock) if Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(TryLockError::WouldBlock) => return Err(std::io::ErrorKind::TimedOut.into()),
            Err(TryLockError::Error(e)) => return Err(e),
        }
    }
}

/// That lock if no one holds it, at once: `None` while another has it.
pub(crate) fn try_lock_in(dir: &Path, name: &str) -> std::io::Result<Option<File>> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let held = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(dir.join(name))?;
    match held.try_lock() {
        Ok(()) => Ok(Some(held)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

/// A file that could not be read, is not Daneel's, is another version's or too large is not written over.
fn change(
    file: &Path,
    name: &str,
    f: impl FnOnce(&mut Look),
) -> Result<Unsynced, (Code, &'static str)> {
    let written = (Code::FileWrite, "cannot be written");
    let _held = lock(file, "groups.lock").map_err(|_| written)?;
    let (mut looks, problem) = load(file);
    match problem {
        Some(Problem::Unreadable) => return Err((Code::FileWrite, "cannot be read")),
        Some(Problem::OtherVersion) => {
            return Err((Code::FileExists, "is of another version of Daneel"));
        }
        Some(Problem::Foreign) => return Err((Code::FileExists, "is not Daneel's")),
        Some(Problem::TooLarge) => return Err((Code::TooLarge, "is larger than 64 KiB")),
        Some(Problem::Missing | Problem::BadLines | Problem::Cut) | None => {}
    }
    let mut look = looks.of(name);
    f(&mut look);
    looks.put(name, look);
    if looks.text().len() as u64 > MOST {
        return Err((Code::TooLarge, "would be larger than 64 KiB"));
    }
    save(&looks, file).map_err(|_| written)
}

/// The server option that keeps the colours given by themselves, `SLOT NAME#` each (no name holds a `#`): a new group, or one moved in the bar,
/// changes no other's.
pub(crate) const KEPT: &str = "@daneel_gauto";

/// The colour of each of this server's groups, `names` in the order of their first tabs: a hand-set one is its look's, one that `kept` (the
/// value of `KEPT`) names keeps that unless a shown group now has it by hand, and a new one takes its place's or, while one is left, the next that no other shows.
pub(crate) fn slots(names: &[&str], looks: &Looks, kept: &str) -> Vec<u8> {
    let slots = usize::from(SLOTS);
    let mut taken = [false; SLOTS as usize + 1];
    // the colours set by hand, on the groups shown (0: automatic)
    let mut hand = [false; SLOTS as usize + 1];
    for &name in names {
        hand[usize::from(looks.of(name).slot)] = true;
    }
    let mut out: Vec<u8> = names
        .iter()
        .map(|&name| {
            let slot = match looks.of(name).slot {
                0 => kept
                    .split('#')
                    .filter_map(|r| r.split_once(' '))
                    .find(|r| r.1 == name)
                    .and_then(|r| r.0.parse::<u8>().ok())
                    // one set by hand on another group since: this one takes a free colour
                    .filter(|&s| (1..=SLOTS).contains(&s) && !hand[usize::from(s)])
                    .unwrap_or(0),
                s => s,
            };
            taken[usize::from(slot)] = true;
            slot
        })
        .collect();
    for (place, slot) in out.iter_mut().enumerate() {
        if *slot == 0 {
            let by_place = place % slots;
            let free = (0..slots)
                .map(|i| (by_place + i) % slots + 1)
                .find(|&s| !taken[s]);
            let s = free.unwrap_or(by_place + 1);
            taken[s] = true;
            *slot = s as u8;
        }
    }
    out
}

#[derive(Clone, Copy)]
struct Window<'a> {
    session: &'a str,
    id: &'a str,
    group: &'a str,
}

/// The window that `target` goes right after, in `session`, as it takes the group `new` (none: it is cleared): the last tab of `new`, or, when
/// there is none to join and it leaves its group from the middle, the last tab of the one it leaves, which so stays together. `None`: it stays.
/// `placed`: a drop put it where it stands, so it stays there when that is with the group it joins. With no group to join, one that stands
/// inside another group's tabs goes after them.
fn move_after<'a>(
    windows: &[Window<'a>],
    session: &str,
    target: &str,
    new: Option<&str>,
    placed: bool,
) -> Option<&'a str> {
    let here = || windows.iter().filter(|w| w.session == session).enumerate();
    let (at, old) = here().find_map(|(i, w)| (w.id == target).then_some((i, w.group)))?;
    if let Some(name) = new {
        let (mut first, mut last, mut members) = (at, None, 0);
        for (i, w) in here().filter(|(_, w)| w.id != target && w.group == name) {
            first = first.min(i);
            last = Some((i, w.id));
            members += 1;
        }
        if let Some((end, id)) = last {
            // a member that stands with the others stays where it is
            let together = (placed || old == name) && end.max(at) - first == members;
            return (at != end + 1 && !together).then_some(id);
        }
    }
    let before = here()
        .take_while(|&(i, _)| i < at)
        .last()
        .map(|(_, w)| w.group);
    let after = here().find(|&(i, _)| i > at).map(|(_, w)| w.group);
    if let Some(other) = before.filter(|&g| after == Some(g))
        && !other.is_empty()
        && other != old
        && new != Some(other)
    {
        return here()
            .skip_while(|&(i, _)| i <= at)
            .take_while(|(_, w)| w.group == other)
            .last()
            .map(|(_, w)| w.id);
    }
    if old.is_empty() || new == Some(old) || !here().any(|(i, w)| i < at && w.group == old) {
        return None;
    }
    here()
        .filter(|(i, w)| *i > at && w.group == old)
        .last()
        .map(|(_, w)| w.id)
}

fn usage(m: &str) -> Error {
    Error::new(Code::Usage, m)
}

pub(crate) fn checked(name: &str) -> Result<(), Error> {
    if name_ok(name) {
        Ok(())
    } else {
        Err(usage(
            "a group's name is 1 to 24 characters, with no blank at an end and no control or invisible character, # or %",
        ))
    }
}

/// A command list that tmux must do: TmuxDown only when no server answers; otherwise it refused (a window that went while it ran), and what came
/// before the refused command is done.
pub(crate) fn tmux(config: &Config, args: &[&str]) -> Result<String, Error> {
    match local_tmux_bytes(config, args, DEADLINE, 4 << 20) {
        Ok(out) => Ok(String::from_utf8_lossy(&out).into_owned()),
        Err(e) if e.code == Code::PaneGone => {
            if local_tmux(config, &["display-message", "-p", "#{pid}"], DEADLINE).is_none() {
                Err(Error::new(Code::TmuxDown, "no tmux server is running here"))
            } else {
                Err(Error::new(
                    Code::PaneGone,
                    format!("tmux refused part of it: {}", e.message),
                ))
            }
        }
        Err(e) => Err(e),
    }
}

/// `@7` or `%7` as tmux writes it: no leading zero, or it would not compare equal to the listed one.
fn number_after(sign: char, s: &str) -> bool {
    s.strip_prefix(sign).is_some_and(|d| {
        !d.is_empty()
            && d.len() <= 20
            && d.bytes().all(|b| b.is_ascii_digit())
            && (d == "0" || !d.starts_with('0'))
    })
}

/// The window, and the session it is meant in: `@N` as given (no session), or those of whoever runs this inside this tmux: of its pane, else of
/// the client a key names (`DANEEL_CLIENT`).
fn window_of(config: &Config, window: Option<&str>) -> Result<(String, Option<String>), Error> {
    if let Some(w) = window {
        if let Some((session, id)) = w.split_once(':')
            && number_after('$', session)
            && number_after('@', id)
        {
            return Ok((id.to_owned(), Some(session.to_owned())));
        }
        return if number_after('@', w) {
            Ok((w.to_owned(), None))
        } else {
            Err(usage("WINDOW is @ and its number"))
        };
    }
    let var = |k| std::env::var(k).ok().filter(|v| !v.is_empty());
    let needed = || usage("outside this tmux, say which WINDOW");
    // TMUX is SOCKET,PID,SESSION: a pane's number on another server is another pane
    let inside = var("TMUX").ok_or_else(needed)?;
    let pid = tmux(config, &["display-message", "-p", "#{pid}"])?;
    if inside.rsplit(',').nth(1) != Some(pid.trim()) {
        return Err(needed());
    }
    let found = if let Some(pane) = var("TMUX_PANE").filter(|p| number_after('%', p)) {
        let format = "#{session_id} #{window_id}";
        tmux(config, &["display-message", "-p", "-t", &pane, format])?
    } else {
        let client = var("DANEEL_CLIENT").ok_or_else(needed)?;
        let format = "#{session_id} #{window_id} #{client_name}";
        let all = tmux(config, &["list-clients", "-F", format])?;
        let mine = all.lines().find_map(|l| {
            let mut f = l.splitn(3, ' ');
            let found = (f.next()?, f.next()?);
            (f.next()? == client).then(|| format!("{} {}", found.0, found.1))
        });
        mine.ok_or_else(needed)?
    };
    match found.trim().split_once(' ') {
        Some((session, id)) if number_after('@', id) => {
            Ok((id.to_owned(), Some(session.to_owned())))
        }
        _ => Err(needed()),
    }
}

/// Each window's own value, where it is a name. `#{@daneel_group}` would fall back to the session's and the global options, so each window is
/// asked with `show-options -w`, which prints the value raw; all in one command list (100 a time), each after a line of a nonce and its id.
pub(crate) fn own_groups(config: &Config, ids: &[&str]) -> Result<BTreeMap<String, String>, Error> {
    let nonce = daneel_proto::nonce();
    let mut groups = BTreeMap::new();
    for some in ids.chunks(AT_ONCE) {
        let marks: Vec<String> = some.iter().map(|id| format!("{nonce}{id}")).collect();
        let mut args = Vec::with_capacity(some.len() * 10);
        for (id, mark) in some.iter().zip(&marks) {
            args.extend(["display-message", "-p", mark, ";"]);
            args.extend(["show-options", "-wqv", "-t", id, OPTION, ";"]);
        }
        args.pop();
        let out = tmux(config, &args)?;
        // a value of two lines is no name: it is joined again, and the newline refuses it
        for block in out.split(&nonce).skip(1) {
            let (id, value) = block.split_once('\n').unwrap_or((block, ""));
            let value = value.strip_suffix('\n').unwrap_or(value);
            if name_ok(value) {
                groups.insert(id.to_owned(), value.to_owned());
            }
        }
    }
    Ok(groups)
}

/// The windows outside view sessions, and their groups.
fn read(config: &Config) -> Result<(String, BTreeMap<String, String>), Error> {
    let mut tries = 0;
    loop {
        let args = ["list-windows", "-a", "-f", NOT_A_VIEW, "-F", WINDOWS];
        let listed = tmux(config, &args)?;
        let ids: BTreeSet<&str> = listed
            .lines()
            .filter_map(|l| l.split('\t').nth(1))
            .collect();
        match own_groups(config, &ids.into_iter().collect::<Vec<_>>()) {
            Ok(groups) => return Ok((listed, groups)),
            // a window closed between the two: again
            Err(e) if e.code == Code::PaneGone && tries < 3 => tries += 1,
            Err(e) => return Err(e),
        }
    }
}

/// The windows of the group, each once, in the order of `group ls`; a group with none is refused.
pub(crate) fn members(config: &Config, name: &str) -> Result<Vec<String>, Error> {
    checked(name)?;
    let ids = named_here(config, name)?;
    if ids.is_empty() {
        let none = daneel_i18n::send::NO_GROUP.fill(&[&name]).to_string();
        return Err(usage(&none));
    }
    Ok(ids)
}

/// The tabs of this server in the group `name` (`@N`, each once), none where it has none.
pub fn named_here(config: &Config, name: &str) -> Result<Vec<String>, Error> {
    let (listed, groups) = read(config)?;
    let mut ids: Vec<String> = Vec::new();
    for r in rows(&listed, &groups) {
        if r.window.group == name && !ids.iter().any(|i| i == r.window.id) {
            ids.push(r.window.id.to_owned());
        }
    }
    Ok(ids)
}

struct Row<'a> {
    window: Window<'a>,
    index: i64,
    active: bool,
    name: &'a str,
}

fn rows<'a>(
    listed: &'a str,
    groups: &'a BTreeMap<String, String>,
) -> impl Iterator<Item = Row<'a>> {
    listed.lines().filter_map(move |l| {
        let mut f = l.splitn(5, '\t');
        let (session, id, index, active, name) = (
            f.next()?,
            f.next()?,
            f.next()?.parse().ok()?,
            f.next()? == "1",
            f.next()?,
        );
        let group = groups.get(id).map_or("", String::as_str);
        let window = Window { session, id, group };
        Some(Row {
            window,
            index,
            active,
            name,
        })
    })
}

fn gone() -> Error {
    Error::new(Code::PaneGone, "that window is gone")
}

/// What a tab is to be in: that group, none, or whatever group another window is in (a drop, which knows ids only).
#[derive(Clone, Copy)]
enum To<'a> {
    Named(&'a str),
    Nothing,
    Of(&'a str),
}

/// One window's part of a change: its option is written, and it goes after `after` (of its own session), when the groups must stand together.
#[derive(Debug, PartialEq, Eq)]
struct Step<'a> {
    session: &'a str,
    id: &'a str,
    after: Option<&'a str>,
    /// In the group it is given already, as it was read (`mark_stays`): its mark stays (bar_layout TAKEN) and it goes on following its
    /// machine; a reorder inside its group, or a set of the name it has, changes nothing of it.
    stays: bool,
}

/// The steps that put `targets` (session, window) into `new`, or take them out: each by `move_after` on the order as the steps before left it.
/// Joining goes forward and leaving backward, so that the tabs keep the order they were given in. `placed`: a drop's, see `move_after`.
fn plan<'a>(
    mut windows: Vec<Window<'a>>,
    targets: &[(&'a str, &'a str)],
    new: Option<&'a str>,
    placed: bool,
) -> Vec<Step<'a>> {
    let mut steps = Vec::with_capacity(targets.len());
    let mut order: Vec<usize> = (0..targets.len()).collect();
    if new.is_none() {
        order.reverse();
    }
    for &(session, id) in order.iter().map(|&n| &targets[n]) {
        let after = move_after(&windows, session, id, new, placed);
        let at = |windows: &[Window], id| {
            windows
                .iter()
                .position(|w| w.session == session && w.id == id)
        };
        if let Some(from) = at(&windows, id) {
            windows[from].group = new.unwrap_or("");
            if let Some(after) = after {
                let moved = windows.remove(from);
                let to = at(&windows, after).map_or(from, |n| n + 1);
                windows.insert(to, moved);
            }
        }
        steps.push(Step {
            session,
            id,
            after,
            stays: false,
        });
    }
    steps
}

/// Each step's `stays`: its window in `new` already as it was read (`was`: its group then). From the read, not from the plan's windows, which a
/// drop at the caret gives their new group first (audit: every dropped tab kept its mark there, M1 again).
fn mark_stays<'a>(
    steps: &mut [Step<'_>],
    was: impl Fn(&str) -> Option<&'a str>,
    new: Option<&str>,
) {
    for s in steps {
        s.stays = new.is_some() && was(s.id) == new;
    }
}

/// The windows a verb was given, each with the session it is meant in; none: the caller's.
fn given(config: &Config, windows: &[&str]) -> Result<Vec<(String, Option<String>)>, Error> {
    if windows.is_empty() {
        return Ok(vec![window_of(config, None)?]);
    }
    windows.iter().map(|w| window_of(config, Some(w))).collect()
}

/// Bytes that one command list's arguments may take, each with its NUL: they go to the server in one message of 16 KiB less its two headers
/// (measured on 3.8a: 16364 passes, one more is refused). With every tab moved and a long name that is some 70 tabs.
const LIST_MOST: usize = 16364;
/// And words: 1000 of them go, a few more are "command too long" (measured on 3.8a, bar_layout MOST_WORDS); a set's or a clear's step has 14,
/// 21 or 22 with a move.
const WORDS_MOST: usize = 1000;

/// A list's size as `fits` counts it: its bytes, or its words scaled to the bytes' limit, whichever is nearer its own limit.
fn bytes(args: &[&str]) -> usize {
    let b: usize = args.iter().map(|a| a.len() + 1).sum();
    b.max(args.len() * LIST_MOST / WORDS_MOST)
}

/// A list past `LIST_MOST` is refused before it is sent, saying for how many of its tabs it would have held. `ends`: the bytes up to the end
/// of each tab's own part; what follows the last is in every list.
fn fits(total: usize, ends: &[usize]) -> Result<(), Error> {
    if total <= LIST_MOST {
        return Ok(());
    }
    let after = total - ends.last().copied().unwrap_or(0);
    let most = ends.iter().take_while(|&&e| e + after <= LIST_MOST).count();
    let tabs = ends.len();
    Err(usage(&format!(
        "too many tabs at once: {tabs}; at most {most} for this change"
    )))
}

/// Each step's `$S:@N`, `$S:` and its `after` as `$S:@M`.
fn names_of(steps: &[Step]) -> Vec<[String; 3]> {
    steps
        .iter()
        .map(|s| {
            let of = |id| format!("{}:{id}", s.session);
            [
                of(s.id),
                of(s.after.unwrap_or("")),
                format!("{}:", s.session),
            ]
        })
        .collect()
}

/// The steps' commands after `args`: each window's option (none: unset), its move after `after` (with -d but for a window where `current`
/// says it is the one shown), then one renumber for each session that had a move. `ends`: the bytes up to the end of each step's part.
fn step_args<'a>(
    args: &mut Vec<&'a str>,
    steps: &[Step],
    names: &'a [[String; 3]],
    value: Option<&'a str>,
    current: impl Fn(&str) -> bool,
    ends: &mut Vec<usize>,
) {
    for (step, [target, after, _]) in steps.iter().zip(names) {
        if !args.is_empty() {
            args.push(";");
        }
        // a person's none is kept as none (bar_layout TAKEN `-`: the layout takes nothing again for that tab); a group given ends the name
        // taken, so that it is the person's even where it is that name (re-audit M1: a mark left over made a later set of it a take, and
        // the layout wrote that machine's next group over it)
        match value {
            Some(v) if step.stays => args.extend(["set-option", "-w", "-t", target, OPTION, v]),
            Some(v) => args.extend([
                "set-option",
                "-w",
                "-t",
                target,
                OPTION,
                v,
                ";",
                "set-option",
                "-w",
                "-u",
                "-t",
                target,
                TAKEN,
            ]),
            None => args.extend([
                "set-option",
                "-w",
                "-u",
                "-t",
                target,
                OPTION,
                ";",
                "set-option",
                "-w",
                "-t",
                target,
                TAKEN,
                "-",
            ]),
        }
        if step.after.is_some() {
            args.extend([";", "move-window", "-a", "-s", target, "-t", after]);
            if !current(step.id) {
                args.push("-d");
            }
        }
        ends.push(bytes(args));
    }
    for (n, (step, [_, _, whole])) in steps.iter().zip(names).enumerate() {
        let first = !steps[..n]
            .iter()
            .any(|s| s.after.is_some() && s.session == step.session);
        if step.after.is_some() && first {
            args.extend([";", "move-window", "-r", "-t", whole]);
        }
    }
}

/// `first`, the windows' group to `to_be`, the moves that keep groups together, and after them what the tab drag runs: all one command list.
/// One window that is gone is left out, while another is there.
fn regroup(
    config: &Config,
    to_be: To,
    given: Vec<(String, Option<String>)>,
    placed: bool,
    first: &[&str],
) -> Result<(), Error> {
    let (listed, groups) = read(config)?;
    let new = match to_be {
        To::Named(name) => Some(name),
        To::Nothing => None,
        To::Of(other) => {
            // the group may be gone since the release; a machine's block is no group, said
            let Some(name) = groups.get(other) else {
                let tabs: Vec<&str> = given.iter().map(|(t, _)| t.as_str()).collect();
                return match machine_block(config, other) {
                    // a tab that stands in that block already stays
                    Some(_) if in_block_of(config, other, &tabs) => Ok(()),
                    Some(host) => Err(no_group_block(&host)),
                    None => Ok(()),
                };
            };
            // a member dropped on its own group's name stays where it is
            if !placed && given.iter().all(|(t, _)| groups.get(t) == Some(name)) {
                return Ok(());
            }
            Some(name.as_str())
        }
    };
    let all: Vec<Row> = rows(&listed, &groups).collect();
    // each in the session named with it, or of the caller, where the window is linked into several
    let here: Vec<&Row> = given
        .iter()
        .filter_map(|(target, session)| {
            let mine = |r: &&Row| r.window.id == target;
            all.iter()
                .find(|r| mine(r) && session.as_deref() == Some(r.window.session))
                .or_else(|| all.iter().find(mine))
        })
        .collect();
    if here.is_empty() {
        return Err(gone());
    }
    let targets: Vec<(&str, &str)> = here
        .iter()
        .map(|r| (r.window.session, r.window.id))
        .collect();
    let mut steps = plan(
        all.iter().map(|r| r.window).collect(),
        &targets,
        new,
        placed,
    );
    mark_stays(&mut steps, |id| groups.get(id).map(String::as_str), new);
    let value = new.map(last_arg);
    let names = names_of(&steps);
    let mut args: Vec<&str> = Vec::with_capacity(first.len() + steps.len() * 14 + 12);
    args.extend_from_slice(first);
    let mut ends = Vec::with_capacity(steps.len());
    // without -d the moved tab becomes the current one
    let current = |id: &str| here.iter().any(|r| r.window.id == id && r.active);
    step_args(
        &mut args,
        &steps,
        &names,
        value.as_deref(),
        current,
        &mut ends,
    );
    // with a move or without one, the grid and the save record are of the groups
    args.extend(AFTER);
    fits(bytes(&args), &ends)?;
    tmux(config, &args).map(drop)
}

/// The end of a command list that changed what stands where: the bar laid out again, and the saver.
pub(crate) const AFTER: [&str; 10] = [
    ";",
    "if-shell",
    "-F",
    "#{@daneel_rows}",
    LAYOUT,
    ";",
    "if-shell",
    "-F",
    "#{@daneel_save}",
    // the option is guarded (nix/tmux/bar.nix `guarded`): no word or failure of the saver goes over the active pane
    "run-shell -b \"#{@daneel_save}\"",
];

/// The bar laid out again (`@daneel_rows`, nix/tmux/bar.nix), where there is one.
const LAYOUT: &str = "run-shell -b \"#{@daneel_rows}\"";

/// The bar laid out again as a command of a list, without the saver (group_follow.rs: a save would end its corrections).
pub(crate) const RELAYOUT: [&str; 4] = ["if-shell", "-F", "#{@daneel_rows}", LAYOUT];

/// Once for every client: the verb does every session. No server: nothing to draw.
fn lay_out(config: &Config) {
    let _ = local_tmux(
        config,
        &["if-shell", "-F", "#{@daneel_rows}", LAYOUT],
        DEADLINE,
    );
}

/// `windows`: each `@N` or `$S:@N`; none: the caller's.
pub fn set(config: &Config, name: &str, windows: &[&str]) -> Result<(), Error> {
    checked(name)?;
    regroup(config, To::Named(name), given(config, windows)?, false, &[])
}

/// `set` on tabs read from the tmux server of pid `server` (the panel's selection): another server, started since, has other tabs under the same
/// numbers, and is refused.
pub fn set_on(config: &Config, server: i64, name: &str, windows: &[&str]) -> Result<(), Error> {
    let pid = tmux(config, &["display-message", "-p", "#{pid}"])?;
    if pid.trim().parse::<i64>().ok() != Some(server) {
        return Err(Error::new(
            Code::PaneGone,
            "the tmux server started again since those tabs were read: nothing was done",
        ));
    }
    set(config, name, windows)
}

pub fn clear(config: &Config, windows: &[&str]) -> Result<(), Error> {
    regroup(config, To::Nothing, given(config, windows)?, false, &[])
}

/// `clear` on the tmux server of that pid only, as `set_on`.
pub fn clear_on(config: &Config, server: i64, windows: &[&str]) -> Result<(), Error> {
    let pid = tmux(config, &["display-message", "-p", "#{pid}"])?;
    if pid.trim().parse::<i64>().ok() != Some(server) {
        return Err(Error::new(
            Code::PaneGone,
            "the tmux server started again since those tabs were read: nothing was done",
        ));
    }
    clear(config, windows)
}

/// What a drop says the dragged tab takes: `none` no group (not `-`, which the arguments refuse as an option); `@N` that window's group, the tab staying where the drop put it; `=@N` that window's
/// group (its name or folded entry was hit), at the group's end.
#[derive(Debug, PartialEq, Eq)]
enum Dropped<'a> {
    Leave,
    Join(&'a str, bool),
}

fn dropped(target: &str) -> Option<Dropped<'_>> {
    if target == "none" {
        return Some(Dropped::Leave);
    }
    let (id, placed) = match target.strip_prefix('=') {
        Some(id) => (id, false),
        None => (target, true),
    };
    number_after('@', id).then_some(Dropped::Join(id, placed))
}

/// The tab drag's finish (nix/tmux/drag.nix), after its move: ids only come in, the names are read here.
pub fn drop_at(config: &Config, window: &str, session: &str, target: &str) -> Result<(), Error> {
    let bad = || usage("drop takes @WINDOW $SESSION and none, @N or =@N");
    if !number_after('@', window) || !number_after('$', session) {
        return Err(bad());
    }
    let here = (window.to_owned(), Some(session.to_owned()));
    match dropped(target).ok_or_else(bad)? {
        Dropped::Leave => regroup(config, To::Nothing, vec![here], true, &[]),
        Dropped::Join(other, placed) => regroup(config, To::Of(other), vec![here], placed, &[]),
    }
}

/// Where the chosen tabs go when one of them is dropped at `place` (the index of the tab the caret stands before; past the last, the end): before
/// the first tab from there on that is not chosen, in `picked`'s order; with none, after the last that is not chosen. `windows`: the session's
/// in index order, `(id, index, group)`. `joining`: the group they are all to have (`Some(None)`: none), or `None` for no change of groups.
/// Where they would stand inside the tabs of a group they are not all joining, they go after that group's last tab instead, so that no group is
/// split, as one tab that leaves is (`move_after`). `None`: no tab is left that is not chosen, and nothing moves.
fn gathered<'a>(
    windows: &[(&'a str, i64, &'a str)],
    picked: &[&'a str],
    place: i64,
    joining: Option<Option<&str>>,
) -> Option<(Gather<'a>, Vec<&'a str>)> {
    let free = |id: &&str| !picked.contains(id);
    let before = windows
        .iter()
        .find(|(id, index, _)| *index >= place && free(id))
        .map(|w| w.0);
    let mut at = match before {
        Some(id) => Gather::Before(id),
        None => Gather::After(windows.iter().rev().map(|w| w.0).find(free)?),
    };
    let rest: Vec<&str> = windows.iter().map(|w| w.0).filter(free).collect();
    let group = |id: &str| windows.iter().find(|w| w.0 == id).map_or("", |w| w.2);
    let mut n = match at {
        Gather::Before(id) => rest.iter().position(|&o| o == id),
        Gather::After(id) => rest.iter().position(|&o| o == id).map(|n| n + 1),
    }
    .unwrap_or(rest.len());
    let inside = match (n.checked_sub(1).and_then(|l| rest.get(l)), rest.get(n)) {
        (Some(&left), Some(&right)) if group(left) == group(right) => group(left),
        _ => "",
    };
    if let Some(joining) = joining
        && !inside.is_empty()
        && joining != Some(inside)
    {
        let g = inside;
        n += rest[n..].iter().take_while(|&&id| group(id) == g).count();
        at = Gather::After(rest[n - 1]);
    }
    let mut order = rest;
    order.splice(n..n, picked.iter().copied());
    Some((at, order))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gather<'a> {
    Before(&'a str),
    After(&'a str),
}

/// A drop of a tab that the client has chosen (nix/tmux/drag.nix): every tab chosen in that session goes. `place`: the caret's (DND_P);
/// `target`: what the place says of groups, as `drop` takes it, or empty for nothing. The rules, one command list and one layout:
/// - they go in the bar's order to the caret, gathered there (`gathered`), and the dragged one is the current tab;
/// - all take the place's group (`none`: out of theirs), staying where they landed when that is with the group;
/// - on a group's name or folded entry (`=@N`) they join it at its end, and nothing moves by the caret;
/// - on the dragged tab's own place (either side of it, where the drag draws no caret) it does what it would do alone, and no other tab moves;
/// - where they would land inside another group's tabs they go after that group, so that none is split (`gathered`).
pub fn drop_chosen(
    config: &Config,
    client: &str,
    session: &str,
    source: &str,
    place: &str,
    target: &str,
) -> Result<(), Error> {
    let bad =
        || usage("drop-chosen takes CLIENT $SESSION @WINDOW PLACE and none, @N, =@N or nothing");
    let place: i64 = place.parse().map_err(|_| bad())?;
    if !number_after('@', source) || !number_after('$', session) {
        return Err(bad());
    }
    // on a machine's block (bar_layout MACHINE): no group to join, said on the client and nothing moves
    if let Some(host) = dropped(target)
        .and_then(|d| match d {
            Dropped::Join(other, _) => Some(other),
            Dropped::Leave => None,
        })
        .and_then(|other| machine_block(config, other).map(|h| (other, h)))
    {
        // the chosen tabs (the dragged one alone where it is not chosen) that all stand in that block already: they stay, nothing said
        let chosen = crate::select::chosen(client, session).unwrap_or_default();
        let picked: Vec<&str> = if chosen.iter().any(|c| c == source) {
            chosen.iter().map(String::as_str).collect()
        } else {
            vec![source]
        };
        if in_block_of(config, host.0, &picked) {
            return Ok(());
        }
        let why = no_group_block(&host.1);
        crate::own::tell(
            config,
            client,
            crate::toast::Kind::Hint,
            "group",
            &why.message,
        );
        return Ok(());
    }
    let to = match target {
        "" => None,
        t => Some(dropped(t).ok_or_else(bad)?),
    };
    let chosen = crate::select::chosen(client, session)?;
    let (listed, groups) = read(config)?;
    let all: Vec<Row> = rows(&listed, &groups).collect();
    let mine: Vec<&Row> = all.iter().filter(|r| r.window.session == session).collect();
    let src = mine
        .iter()
        .find(|r| r.window.id == source)
        .ok_or_else(gone)?;
    let mut picked: Vec<&str> = chosen
        .iter()
        .filter_map(|c| mine.iter().find(|r| r.window.id == c).map(|r| r.window.id))
        .collect();
    // chosen no more since the release (its selection ended meanwhile: `daneel select clear`, a switch of session): it goes alone
    if !picked.contains(&source) {
        picked = vec![src.window.id];
    }
    let new = match to {
        None => None,
        Some(Dropped::Leave) => Some(None),
        // the group may be gone since the release
        Some(Dropped::Join(other, _)) => groups.get(other).map(|n| Some(n.as_str())),
    };
    let at_end = matches!(to, Some(Dropped::Join(_, false)));
    // the dragged tab's own place is either side of it, where the drag draws no caret (drag.nix `stays`): there it does what it would do
    // alone, and no other tab moves
    let own = !at_end && (place == src.index || place == src.index + 1);
    if own {
        picked = vec![src.window.id];
    }
    let whole = format!("{session}:");
    let of = |id: &str| format!("{session}:{id}");
    let source_name = of(source);
    // first, before any renumber: a select-window after one in the same list aborts tmux 3.8 and 3.8a (flake.nix selectAfterRenumber)
    let mut args: Vec<&str> = vec!["select-window", "-t", &source_name];
    let mut windows: Vec<Window> = all.iter().map(|r| r.window).collect();
    let indexed: Vec<(&str, i64, &str)> = mine
        .iter()
        .map(|r| (r.window.id, r.index, r.window.group))
        .collect();
    let gather = (!at_end && !own)
        .then(|| gathered(&indexed, &picked, place, new))
        .flatten();
    // each before the same tab, or each after the one before it
    let mut moves: Vec<(&str, String)> = Vec::with_capacity(picked.len());
    if let Some((at, order)) = &gather {
        let (flag, mut to) = match *at {
            Gather::Before(id) => ("-b", id),
            Gather::After(id) => ("-a", id),
        };
        for &id in &picked {
            moves.push((flag, of(to)));
            if flag == "-a" {
                to = id;
            }
        }
        // the session's windows as the moves leave them, for the groups' plan
        let n = windows
            .iter()
            .position(|w| w.session == session)
            .unwrap_or(0);
        let ours: Vec<Window> = order
            .iter()
            .filter_map(|id| {
                windows
                    .iter()
                    .find(|w| w.session == session && w.id == *id)
                    .copied()
            })
            .collect();
        windows.retain(|w| w.session != session);
        windows.splice(n..n, ours);
    }
    let sources: Vec<String> = picked.iter().map(|id| of(id)).collect();
    for ((how, to), (from, &id)) in moves.iter().zip(sources.iter().zip(&picked)) {
        args.extend([";", "move-window", how, "-s", from, "-t", to]);
        // the dragged one shown: the select-window made it the current one, and a -d would take that back
        if id != source {
            args.push("-d");
        }
    }
    if !moves.is_empty() {
        args.extend([";", "move-window", "-r", "-t", &whole]);
    }
    let mut ends = Vec::with_capacity(picked.len());
    let steps;
    let names;
    let value;
    // a member dropped on its own group's name stays where it is, as one tab does (regroup)
    let all_in = |name: &str| {
        picked
            .iter()
            .all(|id| groups.get(*id).is_some_and(|g| g == name))
    };
    if let Some(new) = new
        && !(at_end && new.is_some_and(all_in))
    {
        if gather.is_some() {
            // landed where the caret was: with the group's tabs, they stay there (`move_after`, `placed`)
            for w in windows
                .iter_mut()
                .filter(|w| w.session == session && picked.contains(&w.id))
            {
                w.group = new.unwrap_or("");
            }
        }
        let targets: Vec<(&str, &str)> = picked.iter().map(|id| (session, *id)).collect();
        let mut planned = plan(windows, &targets, new, !at_end);
        mark_stays(&mut planned, |id| groups.get(id).map(String::as_str), new);
        steps = planned;
        names = names_of(&steps);
        value = new.map(last_arg);
        step_args(
            &mut args,
            &steps,
            &names,
            value.as_deref(),
            |id| id == source,
            &mut ends,
        );
    }
    args.extend(AFTER);
    fits(bytes(&args), &ends)?;
    let far_new = if own { None } else { new };
    tmux(config, &args)?;
    if let Some(name) = far_new {
        far_part(config, client, name, picked.len());
    }
    Ok(())
}

/// A chosen tab's drop that joins or leaves a group: the selection's other machines' sessions do the same there (plans' B4, a mixed
/// selection: this machine's part moves as a local drop, the remote part is grouped; a move to a place leaves theirs, which keep their
/// machine's order). Said in one toast with the local part, done already.
fn far_part(config: &Config, client: &str, name: Option<&str>, here: usize) {
    let keys = crate::select::chosen_remote(client).unwrap_or_default();
    if keys.is_empty() {
        return;
    }
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    use crate::bar_menu::far;
    let (op, what) = match name {
        Some(n) => (
            crate::far_group::Op::Set,
            daneel_i18n::menus::FAR_PUT.fill(&[&n]).to_string(),
        ),
        None => (
            crate::far_group::Op::Clear,
            daneel_i18n::menus::FAR_OUT.get().to_owned(),
        ),
    };
    let got = far::group(config, None, op, &keys, name);
    let done = far::Here {
        done: here,
        all: here,
        why: None,
    };
    let (all, said) = far::said(&what, &done, &got);
    let kind = if all {
        crate::toast::Kind::Result
    } else {
        crate::toast::Kind::Failure
    };
    crate::own::tell(config, client, kind, "group", &said);
}

fn keep(name: &str, f: impl FnOnce(&mut Look)) -> Result<Unsynced, Error> {
    checked(name)?;
    let file = path().ok_or_else(|| Error::new(Code::FileWrite, "no HOME to keep it under"))?;
    change(&file, name, f)
        .map_err(|(code, why)| Error::new(code, format!("{} {why}", file.display())))
}

/// SLOT: 1 to 8, or 0 for the automatic colour.
pub fn colour(config: &Config, name: &str, slot: &str) -> Result<(), Error> {
    let slot = slot.parse::<u8>().ok().filter(|&s| s <= SLOTS);
    let slot = slot.ok_or_else(|| usage("SLOT is 1 to 8, or 0 for automatic"))?;
    let kept = keep(name, |l| l.slot = slot)?;
    lay_out(config);
    kept.sync();
    Ok(())
}

pub fn fold(config: &Config, name: &str, folded: bool) -> Result<(), Error> {
    let kept = keep(name, |l| l.folded = folded)?;
    lay_out(config);
    kept.sync();
    Ok(())
}

/// The bar's click on a group's name, header or folded entry: the group of that ordinal (`@daneel_gi`, the layout's own record) in that
/// session, folded or unfolded. Ids and numbers only: the name is read here.
pub fn fold_at(config: &Config, ordinal: &str, session: &str) -> Result<(), Error> {
    let bad = || usage("fold-at takes a group's number and a session, $ and its number");
    ordinal.parse::<u16>().map_err(|_| bad())?;
    if !number_after('$', session) {
        return Err(bad());
    }
    let format = "#{window_id} #{@daneel_gi}";
    let listed = tmux(config, &["list-windows", "-t", session, "-F", format])?;
    let id = listed
        .lines()
        .find_map(|l| l.split_once(' ').filter(|&(_, n)| n == ordinal))
        .ok_or_else(gone)?
        .0;
    // a machine's block: no fold in it (the owner's machine blocks, 31 Dec: not in this cut)
    if machine_block(config, id).is_some() {
        return Ok(());
    }
    let groups = own_groups(config, &[id])?;
    let name = groups.get(id).ok_or_else(gone)?;
    let file = path().ok_or_else(|| Error::new(Code::FileWrite, "no HOME to keep it under"))?;
    let kept = change(&file, name, |l| l.folded = !l.folded)
        .map_err(|(code, why)| Error::new(code, format!("{} {why}", file.display())))?;
    lay_out(config);
    kept.sync();
    Ok(())
}

/// The name drawn on the machine's block the window stands in on the bar (bar_layout MACHINE, by its `@daneel_gkey`, the one source the
/// layout writes; the name its `@daneel_gbname`, the machine's alias), where it stands in one: a view tab of that machine in no group. A
/// machine's block is no group: no fold in it, never a drop's or a `group set`'s target. Filtered by id: a window that is gone gives none.
pub fn machine_block(config: &Config, window: &str) -> Option<String> {
    // it goes into a format: `@` and digits only
    if !number_after('@', window) {
        return None;
    }
    let filter = format!("#{{==:#{{window_id}},{window}}}");
    let listed = tmux(
        config,
        &[
            "list-windows",
            "-a",
            "-f",
            &filter,
            "-F",
            "#{@daneel_gkey}\u{1f}#{@daneel_gbname}",
        ],
    )
    .ok()?;
    let (key, name) = listed.lines().next()?.split_once('\u{1f}')?;
    let host = key.strip_prefix(crate::bar_layout::MACHINE)?;
    (!host.is_empty()).then(|| if name.is_empty() { host } else { name }.to_owned())
}

/// Whether `on` stands in a machine's block and every one of `windows` in the same (`@daneel_gkey`, the layout's): a drop of them on its
/// name changes no group, and is no refusal. One call for all.
pub fn in_block_of(config: &Config, on: &str, windows: &[&str]) -> bool {
    let Ok(listed) = tmux(
        config,
        &[
            "list-windows",
            "-a",
            "-F",
            "#{window_id}\u{1f}#{@daneel_gkey}",
        ],
    ) else {
        return false;
    };
    let key = |w: &str| {
        listed.lines().find_map(|l| {
            l.split_once('\u{1f}')
                .filter(|(id, _)| *id == w)
                .map(|(_, k)| k)
        })
    };
    match key(on) {
        Some(k) if k.starts_with(crate::bar_layout::MACHINE) => {
            windows.iter().all(|w| key(w) == Some(k))
        }
        _ => false,
    }
}

/// The refusal of a drop on a machine's block.
pub fn no_group_block(name: &str) -> Error {
    usage(&format!(
        "{name}'s block holds its view tabs in no group, and is no group: drop it on a group's name, or use Put in group ▸"
    ))
}

/// The group of that window, `@N`.
pub fn name_of(config: &Config, window: &str) -> Result<String, Error> {
    let gone = || Error::new(Code::PaneGone, "that group is gone");
    if !number_after('@', window) {
        return Err(usage("WINDOW is @ and its number"));
    }
    let mut groups = own_groups(config, &[window]).map_err(|_| gone())?;
    groups.remove(window).ok_or_else(gone)
}

/// The group of `member` takes the name `new` on every tab of this server that is in it, and keeps this desktop's colour, set by hand or
/// given by itself, and fold. A name that some tab has already is that group: its own stay.
pub fn rename(config: &Config, member: &str, new: &str) -> Result<(), Error> {
    checked(new)?;
    let old = name_of(config, member)?;
    if old == new {
        return Ok(());
    }
    let (listed, groups) = read(config)?;
    // a view tab's name taken from its machine (bar_layout TAKEN) ends here too: a rename is the person's word for every tab of the group,
    // so that the view tab stays with the others under the new name (a mark moved to the new name would be followed back to the machine's
    // old one at the next layout: re-audit L6, not taken)
    let mut ids = BTreeSet::new();
    let windows: Vec<String> = rows(&listed, &groups)
        .filter(|r| r.window.group == old && ids.insert(r.window.id))
        .map(|r| format!("{}:{}", r.window.session, r.window.id))
        .collect();
    let windows: Vec<&str> = windows.iter().map(String::as_str).collect();
    let given = given(config, &windows)?;
    if groups.values().any(|g| g == new) {
        return regroup(config, To::Named(new), given, false, &[]);
    }
    // a colour given by itself is kept by name in `KEPT`: the layout that follows the change reads it
    let kept = tmux(config, &["show-options", "-gqv", KEPT])?;
    let kept = renamed_in(kept.trim_end_matches('\n'), &old, new);
    let first = ["set-option", "-g", KEPT, &kept, ";"];
    let first: &[&str] = if kept.is_empty() { &[] } else { &first };
    let look = looks().of(&old);
    let before = looks().of(new);
    // the file first, then the tabs and their layout, then the sync: the layout reads the new name's look from it
    let kept = keep(new, |l| *l = look)?;
    let done = regroup(config, To::Named(new), given, false, first);
    kept.sync();
    if done.is_err() {
        keep(new, |l| *l = before)?.sync();
    }
    done
}

/// `KEPT`'s `SLOT NAME#` entries with `old`'s under `new`, and no other of `new`'s.
fn renamed_in(kept: &str, old: &str, new: &str) -> String {
    let entries = || kept.split('#').filter_map(|e| e.split_once(' '));
    let taken = entries().any(|e| e.1 == old);
    let mut out = String::with_capacity(kept.len() + new.len());
    for (slot, name) in entries() {
        if taken && name == new {
            continue;
        }
        let name = if name == old { new } else { name };
        let _ = write!(out, "{slot} {name}#");
    }
    out
}

/// The group `old`, named as `group ls` lists it, renamed.
pub fn rename_named(config: &Config, old: &str, new: &str) -> Result<(), Error> {
    checked(old)?;
    let (_, groups) = read(config)?;
    let member = groups.iter().find(|g| g.1 == old).map(|g| g.0.as_str());
    let member = member.ok_or_else(|| Error::new(Code::PaneGone, "there is no such group"))?;
    rename(config, member, new)
}

/// Two windows of one session, each `$S:@N` or `@N`, take each other's place; the current tab stays the one it was. Of one group, or both of
/// none: the groups' tabs stand together.
pub fn swap(config: &Config, one: &str, other: &str) -> Result<(), Error> {
    swapped(config, one, other, None)
}

/// `swap` on tabs read from the tmux server of pid `server` (the panel's selection): another server, started since, has other tabs under the
/// same numbers. Checked in the same command list as the swap, so that no server can start between the check and the act.
pub fn swap_on(config: &Config, server: i64, one: &str, other: &str) -> Result<(), Error> {
    swapped(config, one, other, Some(server))
}

fn swapped(config: &Config, one: &str, other: &str, server: Option<i64>) -> Result<(), Error> {
    let at = |w: &str| {
        let (id, session) = window_of(config, Some(w))?;
        let session = match session {
            Some(s) => s,
            None => tmux(
                config,
                &["display-message", "-p", "-t", &id, "#{session_id}"],
            )?
            .trim()
            .to_owned(),
        };
        Ok::<_, Error>((session, id))
    };
    let ((session, first), (also, second)) = (at(one)?, at(other)?);
    if session != also {
        return Err(usage("swap takes two windows of one session"));
    }
    let mut groups = own_groups(config, &[&first, &second]).map_err(|_| gone())?;
    if groups.remove(&first) != groups.remove(&second) {
        return Err(usage("swap takes two tabs of one group, or of none"));
    }
    let (one, other) = (format!("{session}:{first}"), format!("{session}:{second}"));
    let target = format!("{session}:");
    let current = tmux(
        config,
        &["display-message", "-p", "-t", &target, "#{window_id}"],
    )?;
    let current = format!("{session}:{}", current.trim());
    let Some(server) = server else {
        let mut args = vec![
            "swap-window",
            "-d",
            "-s",
            &one,
            "-t",
            &other,
            ";",
            "select-window",
            "-t",
            &current,
        ];
        args.extend(AFTER);
        return tmux(config, &args).map(drop);
    };
    // Measured on tmux 3.8a (a lab server): `if-shell -F '#{==:#{pid},N}' "display-message -p ran ; swap-window -d -s '$0:@1' -t '$0:@2' ;
    // select-window -t '$0:@0'"`, then AFTER, swaps and selects only on the server of pid N, and on another swaps nothing and prints no
    // `ran`; exit 0 both ways, so the word is what is read (close.rs `guarded` reads it the same way). The command is line.rs's (R3), of ids.
    let number = |w: &str, mark: char| w.strip_prefix(mark).and_then(|n| n.parse::<u32>().ok());
    let window = |w: &str| w.split_once(':').and_then(|(_, id)| number(id, '@'));
    let (Some(s), Some(one), Some(other), Some(current)) = (
        number(&session, '$'),
        window(&one),
        window(&other),
        window(&current),
    ) else {
        return Err(gone());
    };
    let run = crate::line::TmuxLine::checked(crate::line::Checked::Swap {
        session: s,
        one,
        other,
        current,
    });
    let cond = format!("#{{==:#{{pid}},{server}}}");
    let mut args = vec!["if-shell", "-F", &cond, run.as_str()];
    args.extend(AFTER);
    if !tmux(config, &args)?.starts_with("ran") {
        return Err(Error::new(
            Code::PaneGone,
            "the tmux server started again since those tabs were read: nothing was done",
        ));
    }
    Ok(())
}

/// `daneel group ls`.
pub struct Listing {
    pub text: String,
    pub data: Value,
    /// Why the looks shown are defaults, for stderr.
    pub notice: Option<String>,
}

/// What `group ls` says of each tab beyond its name: its machine (a view's, else this one's), its state as its pill says it, and a view's
/// target (`HOST/SERVER/PANE`) where its active pane is the view, as its pill and the door take it (a tab whose view has ended keeps the
/// options, and hid the tab there, an ask included: audit), by which the tab it shows there is listed once.
fn tab_facts() -> String {
    format!(
        "#{{window_id}}\t#{{@daneel_host}}\t#{{E:@daneel_tab_state}}\t#{{?{},#{{@daneel_target}},}}",
        crate::own::VIEW_PANE
    )
}

/// The states a group's counts are of, in the bar's order: also the order of need, the first the most.
const COUNTED: [&str; 5] = ["ask", "error", "done", "busy", "idle"];

/// The word a pane of another machine counts as, as a pill says it; "" for none.
fn counted_word(s: Option<daneel_core::state::AgentState>) -> &'static str {
    use daneel_core::state::AgentState as S;
    match s {
        Some(S::Blocked(_)) => "ask",
        Some(S::Error) => "error",
        Some(S::Done) => "done",
        Some(S::Working) => "busy",
        Some(S::Idle) => "idle",
        None => "",
    }
}

/// Another machine's tab in a group, as this machine's service lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FarTab {
    pub group: String,
    pub host: String,
    /// The machine as shown (its alias, or its name).
    pub label: String,
    /// `HOST/SERVER/PANE` of its first pane listed.
    pub key: String,
    pub session: String,
    pub index: i64,
    pub name: String,
    /// The word of its pane that needs you most (COUNTED's order), as its tab there says it; "" for none.
    pub state: &'static str,
}

/// The groups' tabs on the other machines of the configuration that the service lists and still believes (`HostPanes::counts`), in its
/// order, one a tab (far.rs `tab_of`), by a name the bar's rule takes; a tab that a view tab here shows (`views`: their targets, whichever
/// of its panes) is left out whatever that tab's group here: the session stands here under the view tab's group (one name on one screen),
/// listed in it as that view's tab, or in none.
pub(crate) fn far_tabs(
    config: &Config,
    hosts: &[crate::panel::HostPanes],
    views: &[&str],
) -> Vec<FarTab> {
    use crate::bar_menu::far::tab_of;
    let mut out = Vec::new();
    for h in hosts {
        let (Some(s), Some(conf)) = (
            h.server,
            config
                .enabled_hosts()
                .find(|c| c.name == h.name && !c.local),
        ) else {
            continue;
        };
        if !h.counts() {
            continue;
        }
        let server = format!("{}-{}", s.pid, s.start_time);
        let viewed: Vec<i64> = views
            .iter()
            .filter_map(|v| crate::remote::key_parts(v))
            .filter(|(host, srv, _)| *host == h.name && *srv == server)
            .filter_map(|(_, _, pane)| {
                let p = h.panes.iter().find(|p| p.pane_id == i64::from(pane))?;
                Some(tab_of(p))
            })
            .collect();
        let mut taken: Vec<i64> = Vec::new();
        for p in &h.panes {
            let Some(group) = p.group.as_deref().filter(|g| name_ok(g)) else {
                continue;
            };
            let tab = tab_of(p);
            if taken.contains(&tab) || viewed.contains(&tab) {
                continue;
            }
            taken.push(tab);
            let state = h
                .panes
                .iter()
                .filter(|q| tab_of(q) == tab)
                .map(|q| counted_word(q.state))
                .min_by_key(|w| COUNTED.iter().position(|c| c == w).unwrap_or(COUNTED.len()))
                .unwrap_or("");
            out.push(FarTab {
                group: group.to_owned(),
                host: h.name.clone(),
                label: conf.label().to_owned(),
                key: format!("{}/{server}/{}", h.name, p.pane_id),
                session: p.session.clone(),
                index: p.window,
                name: p.window_name.clone(),
                state,
            });
        }
    }
    out
}

/// The groups of this server in the order of their first tabs (sessions by name, tabs by index); a linked window once. Then each group's
/// tabs on other machines as this machine's service lists them (`far_tabs`), and the groups that only other machines have, after this
/// server's, with no colour of the bar here (`slot` null). Without the service's listing `far_checked` says that nothing of theirs is known.
pub fn list(config: &Config, runtime: Option<&std::path::Path>) -> Result<Listing, Error> {
    let (listed, values) = read(config)?;
    let facts = tmux(
        config,
        &["list-windows", "-a", "-f", NOT_A_VIEW, "-F", &tab_facts()],
    )?;
    let here = config
        .self_name
        .clone()
        .unwrap_or_else(daneel_sys::hostname);
    // the bar writes the states; without it every tab would say none, and the counts would be zeros that mean nothing
    let known = crate::bar_menu::door::states_known(config);
    let by_id: BTreeMap<&str, (&str, &str, &str)> = facts
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(4, '\t');
            Some((
                f.next()?,
                (
                    f.next().unwrap_or(""),
                    f.next().unwrap_or(""),
                    f.next().unwrap_or(""),
                ),
            ))
        })
        .collect();
    let fact = |id: &str| -> (String, String) {
        let (host, state, _) = by_id.get(id).copied().unwrap_or(("", "", ""));
        let host = if host.is_empty() { here.as_str() } else { host };
        (host.to_owned(), state.to_owned())
    };
    let mut groups: Vec<(&str, Vec<Row>)> = Vec::new();
    for r in rows(&listed, &values) {
        let name = r.window.group;
        if name.is_empty() {
            continue;
        }
        let at = groups.iter().position(|g| g.0 == name).unwrap_or_else(|| {
            groups.push((name, Vec::new()));
            groups.len() - 1
        });
        if !groups[at].1.iter().any(|w| w.window.id == r.window.id) {
            groups[at].1.push(r);
        }
    }
    let far_configured = config.enabled_hosts().any(|h| !h.local);
    let hosts = if far_configured {
        crate::bar_menu::far_hosts(config, runtime)
    } else {
        None
    };
    // the views here: the tab each shows there is listed once, as the view's tab; a view tab of none too, whose session stands here in
    // none, as the bar draws it (audit of the re-audit's fixes: after a person's clear its machine's group still listed it)
    let views: Vec<&str> = by_id
        .values()
        .map(|f| f.2)
        .filter(|t| !t.is_empty())
        .collect();
    let far = hosts
        .as_deref()
        .map(|h| far_tabs(config, h, &views))
        .unwrap_or_default();
    let not_reached: Vec<Value> = hosts
        .iter()
        .flatten()
        .filter(|h| !h.counts() && config.enabled_hosts().any(|c| c.name == h.name && !c.local))
        .map(|h| Value::from(h.name.as_str()))
        .collect();
    let (looks, notice) = match path() {
        Some(file) => {
            let (looks, problem) = load(&file);
            let why = problem.map(|p| match p {
                Problem::Missing => "is not there yet",
                Problem::Unreadable => "cannot be read",
                Problem::BadLines => "has lines that are not its own, left out",
                Problem::OtherVersion => "is of another version of Daneel",
                Problem::Foreign => "is not Daneel's, and is left as it is",
                Problem::TooLarge => "is larger than 64 KiB, and is not read",
                Problem::Cut => {
                    "is empty or cut (a power loss while it was written?): its whole lines are read"
                }
            });
            let notice = why.map(|w| {
                format!(
                    "{} {w}: defaults where it says nothing (automatic colour, not folded)",
                    file.display()
                )
            });
            (looks, notice)
        }
        None => (
            Looks::default(),
            Some("no HOME: automatic colour, not folded".to_owned()),
        ),
    };
    let mut text = String::new();
    let mut data = Vec::with_capacity(groups.len());
    let kept = tmux(config, &["show-options", "-gqv", KEPT])?;
    let names: Vec<&str> = groups.iter().map(|g| g.0).collect();
    let shown = slots(&names, &looks, kept.trim_end_matches('\n'));
    for ((name, windows), slot) in groups.iter().zip(shown) {
        let look = looks.of(name);
        let folded = if look.folded { "  folded" } else { "" };
        let _ = writeln!(text, "{name}  colour {slot}{folded}");
        let mut machines: Vec<String> = Vec::new();
        let mut counts = [0i64; COUNTED.len()];
        let windows = windows
            .iter()
            .map(|w| {
                let (machine, state) = fact(w.window.id);
                let _ = writeln!(text, "  {}  {}  {}", w.window.id, w.index, w.name);
                if let Some(at) = COUNTED.iter().position(|s| *s == state) {
                    counts[at] += 1;
                }
                let o = Value::object([
                    ("id", Value::from(w.window.id)),
                    ("index", Value::from(w.index)),
                    ("name", Value::from(w.name)),
                    ("machine", Value::from(machine.as_str())),
                    ("state", Value::from(state.as_str())),
                ]);
                if !machines.contains(&machine) {
                    machines.push(machine);
                }
                o
            })
            .collect::<Vec<_>>();
        let mut windows = windows;
        for t in far.iter().filter(|t| t.group == *name) {
            windows.push(far_json(t, &mut text, &mut counts, &mut machines));
        }
        let counts = counted_json(counts);
        data.push(Value::object([
            ("name", Value::from(*name)),
            ("slot", Value::from(i64::from(slot))),
            ("folded", Value::from(look.folded)),
            ("windows", Value::from(windows)),
            (
                "machines",
                Value::Array(machines.into_iter().map(Value::from).collect()),
            ),
            ("counts", counts),
        ]));
    }
    // the groups that only other machines have, in the order the service lists their first tabs
    let mut only_far: Vec<&str> = Vec::new();
    for t in &far {
        if !names.contains(&t.group.as_str()) && !only_far.contains(&t.group.as_str()) {
            only_far.push(&t.group);
        }
    }
    for name in only_far {
        let look = looks.of(name);
        let _ = writeln!(text, "{name}  on other machines");
        let mut machines: Vec<String> = Vec::new();
        let mut counts = [0i64; COUNTED.len()];
        let windows: Vec<Value> = far
            .iter()
            .filter(|t| t.group == name)
            .map(|t| far_json(t, &mut text, &mut counts, &mut machines))
            .collect();
        data.push(Value::object([
            ("name", Value::from(name)),
            ("slot", Value::Null),
            ("folded", Value::from(look.folded)),
            ("windows", Value::from(windows)),
            (
                "machines",
                Value::Array(machines.into_iter().map(Value::from).collect()),
            ),
            ("counts", counted_json(counts)),
        ]));
    }
    if far_configured && hosts.is_none() {
        let _ = writeln!(
            text,
            "other machines not checked: no listing from the service"
        );
    }
    if !not_reached.is_empty() {
        let names: Vec<&str> = not_reached.iter().filter_map(Value::as_str).collect();
        let _ = writeln!(
            text,
            "not reached now, their tabs left out: {}",
            names.join(", ")
        );
    }
    Ok(Listing {
        text,
        data: Value::object([
            ("states_known", Value::Bool(known)),
            (
                "far_checked",
                Value::Bool(!far_configured || hosts.is_some()),
            ),
            ("not_reached", Value::Array(not_reached)),
            ("groups", Value::from(data)),
        ]),
        notice,
    })
}

/// A group's counts, in COUNTED's order.
fn counted_json(counts: [i64; COUNTED.len()]) -> Value {
    Value::Object(
        COUNTED
            .iter()
            .zip(counts)
            .map(|(s, n)| ((*s).to_owned(), Value::Int(n)))
            .collect(),
    )
}

/// Another machine's tab in `group ls`: its line, its JSON, counted and its machine added. Its `id` is null (no tab of this server) and
/// `key` says which it is there.
fn far_json(
    t: &FarTab,
    text: &mut String,
    counts: &mut [i64; COUNTED.len()],
    machines: &mut Vec<String>,
) -> Value {
    let _ = writeln!(text, "  {}  {}:{}  {}", t.label, t.session, t.index, t.name);
    if let Some(at) = COUNTED.iter().position(|s| *s == t.state) {
        counts[at] += 1;
    }
    if !machines.contains(&t.host) {
        machines.push(t.host.clone());
    }
    Value::object([
        ("id", Value::Null),
        ("key", Value::from(t.key.as_str())),
        ("index", Value::Int(t.index)),
        ("name", Value::from(t.name.as_str())),
        ("session", Value::from(t.session.as_str())),
        ("machine", Value::from(t.host.as_str())),
        ("label", Value::from(t.label.as_str())),
        ("state", Value::from(t.state)),
    ])
}

/// The group a pane's JSON ends with, `None` to keep what it has. This machine's panes: what its tmux holds now (a cached report is up to a
/// poll old: audit). Another machine's: the group the person gave a view tab here that shows it (`here`) wins, so that one session never
/// stands under two names on one screen; where no view tab here has one, what that machine said itself (snapshot4, null
/// included) stands, and where it said nothing (an agent of before, no key), none. `out`: a view tab here that a person took out of its
/// group: none, over what that machine said.
fn pane_group(mine: bool, said: Option<&Value>, here: Value, out: bool) -> Option<Value> {
    if !mine && said.is_some() && matches!(here, Value::Null) && !out {
        None
    } else {
        Some(here)
    }
}

/// What this machine knows of panes' groups: its tabs' own (by window number), and the other machines' panes that a view tab here shows (by
/// `HOST/PID-START/PANE`, the view's `@daneel_target`), the one place it knows a group of another's pane; with `KEPT` where asked for.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Tags {
    own: BTreeMap<u32, String>,
    shown: BTreeMap<String, String>,
    kept: String,
}

impl Tags {
    /// Two calls of tmux, `KEPT` in the first where `kept`; nothing where `down` (the report found this machine's server down) or tmux does not
    /// answer. ls is never held up by a frozen server (tests/bar.rs a_frozen_tmux_server_holds_up_nothing): one that froze since the report
    /// gets a short deadline.
    pub fn read(config: &Config, down: bool, kept: bool) -> Tags {
        Self::try_read(config, down, kept).unwrap_or_default()
    }

    /// `read`, with `None` where nothing could be read (the server down, tmux not answering in time, a window gone between the two calls): the
    /// panel then keeps the tags it had, and no folder comes and goes with one slow read.
    pub fn try_read(config: &Config, down: bool, kept: bool) -> Option<Tags> {
        if down {
            return None;
        }
        let nonce = daneel_proto::nonce();
        // a view's target only while its view is there (own.rs SHOWN_TARGET: a tab whose view ended is a tab of here), and whether a person
        // took its group out (bar_layout TAKEN `-`: none here, standing over that machine's word)
        let format = format!(
            "#{{window_id}}\t{}\t#{{{}}}",
            crate::own::SHOWN_TARGET,
            crate::bar_layout::TAKEN
        );
        let mut args = vec!["list-windows", "-a", "-F", format.as_str()];
        if kept {
            args.extend([
                ";",
                "display-message",
                "-p",
                &nonce,
                ";",
                "show-options",
                "-gqv",
                KEPT,
            ]);
        }
        let out = local_tmux_bytes(config, &args, TAG_DEADLINE, 4 << 20)
            .map(|o| String::from_utf8_lossy(&o).into_owned())
            .ok()?;
        let (listed, kept) = if kept {
            out.split_once(&format!("{nonce}\n"))
                .unwrap_or((out.as_str(), ""))
        } else {
            (out.as_str(), "")
        };
        let ids: Vec<&str> = listed
            .lines()
            .filter_map(|l| l.split('\t').next())
            .collect();
        let groups = own_groups(config, &ids).ok()?;
        let mut t = Tags {
            kept: kept.trim_end_matches('\n').to_owned(),
            ..Tags::default()
        };
        for l in listed.lines() {
            let mut f = l.split('\t');
            let (id, target, taken) = (
                f.next().unwrap_or(""),
                f.next().unwrap_or(""),
                f.next().unwrap_or(""),
            );
            let Some(g) = groups.get(id) else {
                // taken out by a person: none here (""), the first view tab of a session in the server's order, as the bar's
                if !target.is_empty() && taken == "-" {
                    t.shown.entry(target.to_owned()).or_default();
                }
                continue;
            };
            if target.is_empty() {
                if let Some(n) = id.strip_prefix('@').and_then(|n| n.parse().ok()) {
                    t.own.insert(n, g.clone());
                }
            } else if taken != g.as_str() {
                // a person's word only, as the bar's first pass: a group taken from its machine (`TAKEN`) says what that machine says
                t.shown
                    .entry(target.to_owned())
                    .or_insert_with(|| g.clone());
            }
        }
        Some(t)
    }

    /// The group of a pane: this machine's (`mine`) by its tab's number, another's by host, server (`PID-START`) and pane; `Some("")`: a view
    /// tab here that a person took out of its group (none here, over what that machine says).
    pub fn of(
        &self,
        mine: bool,
        host: &str,
        server: Option<&str>,
        pane: i64,
        window: i64,
    ) -> Option<&str> {
        if mine {
            return u32::try_from(window)
                .ok()
                .and_then(|w| self.own.get(&w))
                .map(String::as_str);
        }
        let server = server?;
        self.shown
            .get(format!("{host}/{server}/{pane}").as_str())
            .map(String::as_str)
    }
}

/// `ls --json`: each pane of this machine's tmux gets the group of its tab (`group`, null in none); another machine's pane gets the group of a
/// view tab here that shows it, where it has one or a person took it out (none), else keeps the group its own machine said (`pane_group`).
/// Two calls of tmux; null everywhere when tmux does not answer.
pub fn tag_panes(config: &Config, json: &mut Value) {
    let local = config
        .enabled_hosts()
        .find(|h| h.local)
        .map(|h| h.name.clone());
    // this machine's server the report found down is not asked; tmux that does not answer: every pane says null, as one of no group
    let down = local.as_deref().is_some_and(|n| {
        json.get("data")
            .and_then(|d| d.get("hosts"))
            .and_then(Value::as_array)
            .and_then(|hs| {
                hs.iter()
                    .find(|h| h.get("host").and_then(Value::as_str) == Some(n))
            })
            .and_then(|h| h.get("ok"))
            .and_then(Value::as_bool)
            == Some(false)
    });
    let tags = Tags::read(config, down, false);
    let Value::Object(top) = json else { return };
    let Some((_, Value::Object(data))) = top.iter_mut().find(|(k, _)| k == "data") else {
        return;
    };
    let Some((_, Value::Array(hosts))) = data.iter_mut().find(|(k, _)| k == "hosts") else {
        return;
    };
    for h in hosts {
        let Value::Object(h) = h else { continue };
        let name = h
            .iter()
            .find(|(k, _)| k == "host")
            .and_then(|(_, v)| v.as_str())
            .unwrap_or("")
            .to_owned();
        let server = h.iter().find(|(k, _)| k == "server").and_then(|(_, s)| {
            Some(format!(
                "{}-{}",
                s.get("pid")?.as_i64()?,
                s.get("start_time")?.as_i64()?
            ))
        });
        let mine = local.as_deref() == Some(name.as_str());
        let Some((_, Value::Array(panes))) = h.iter_mut().find(|(k, _)| k == "panes") else {
            continue;
        };
        for p in panes {
            let Value::Object(p) = p else { continue };
            let int = |k: &str| p.iter().find(|(n, _)| n == k).and_then(|(_, v)| v.as_i64());
            let (window, pane) = (int("window_id").unwrap_or(-1), int("pane_id").unwrap_or(-1));
            let of = tags.of(mine, &name, server.as_deref(), pane, window);
            let out = of == Some("");
            let here = of
                .filter(|g| !g.is_empty())
                .map_or(Value::Null, Value::from);
            match p.iter_mut().find(|(k, _)| k == "group") {
                Some((_, v)) => {
                    if let Some(new) = pane_group(mine, Some(v), here, out) {
                        *v = new;
                    }
                }
                None => {
                    if let Some(new) = pane_group(mine, None, here, out) {
                        p.push(("group".to_owned(), new));
                    }
                }
            }
        }
    }
}

/// A group the panel shows: its name, its colour slot as the bar has it, and whether this desktop has it folded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupLook {
    pub name: String,
    /// The slot drawn: the pinned one, or the automatic one it is given.
    pub slot: u8,
    pub folded: bool,
    /// Its slot is set by hand (Colour ▸), not automatic.
    pub pinned: bool,
}

/// The tags for the panel's rows as they are now (`Tags::try_read`, with `KEPT`): two calls of tmux, at each answer of the service, never one a
/// frame; `None`: not read now (keep the last ones).
pub fn tags_now(config: &Config, hosts: &[crate::panel::HostPanes]) -> Option<Tags> {
    use crate::panel::Health;
    let local = config.enabled_hosts().find(|h| h.local);
    let down = hosts.iter().any(|h| {
        local.is_some_and(|l| l.name == h.name)
            && matches!(h.health, Health::Failed(_) | Health::Stuck(_))
    });
    Tags::try_read(config, down, true)
}

/// The panel's rows get their groups from `tags`, as `ls --json` gives them, and the groups' looks (a read of the state file) are returned in
/// the order of their first rows.
pub fn tag_rows(
    config: &Config,
    hosts: &mut [crate::panel::HostPanes],
    tags: &Tags,
) -> Vec<GroupLook> {
    let local = config
        .enabled_hosts()
        .find(|h| h.local)
        .map(|h| h.name.as_str());
    let mut names: Vec<String> = Vec::new();
    for h in hosts.iter_mut() {
        let mine = Some(h.name.as_str()) == local;
        let server = h.server.map(|s| format!("{}-{}", s.pid, s.start_time));
        for p in &mut h.panes {
            // `pane_group`'s rule, as `ls --json` has it: a group here, of this machine's tab or of a view tab here that shows another's pane,
            // wins; with none here the row keeps what its answer brought (this machine's: a test's own; another's: what it said, snapshot4)
            match tags.of(mine, &h.name, server.as_deref(), p.pane_id, p.tab) {
                Some("") => p.group = None,
                Some(g) => p.group = Some(g.to_owned()),
                None => {}
            }
            if let Some(g) = &p.group
                && !names.contains(g)
            {
                names.push(g.clone());
            }
        }
    }
    if names.is_empty() {
        return Vec::new();
    }
    let looks = looks();
    let shown: Vec<&str> = names.iter().map(String::as_str).collect();
    let slots = slots(&shown, &looks, &tags.kept);
    names
        .into_iter()
        .zip(slots)
        .map(|(name, slot)| {
            let look = looks.of(&name);
            GroupLook {
                name,
                slot,
                folded: look.folded,
                pinned: look.slot != 0,
            }
        })
        .collect()
}

/// The looks of groups no answer has given yet (a test's fixture, a panel before its first poll): the automatic colours in their order.
pub fn auto_looks(names: &[&str]) -> Vec<u8> {
    slots(names, &Looks::default(), "")
}

#[cfg(test)]
mod tests {
    /// host-b's tab 5 holds pane 10 (working) and pane 11 (asks), in web; its tab 6, pane 12, done, in api; host-c's listing is no longer
    /// believed; host-a is this machine.
    fn listing() -> Vec<crate::panel::HostPanes> {
        use crate::bar_menu::far::tests::host;
        use daneel_core::state::{AgentState, Block};
        let mut b = host(
            "host-b",
            Some((1, 2)),
            &[
                (10, 5, Some("web")),
                (11, 5, Some("web")),
                (12, 6, Some("api")),
            ],
        );
        b.panes[0].state = Some(AgentState::Working);
        b.panes[1].state = Some(AgentState::Blocked(Block::Question));
        b.panes[2].state = Some(AgentState::Done);
        let mut c = host("host-c", Some((3, 4)), &[(3, 1, Some("web"))]);
        c.health = crate::panel::Health::Unknown;
        vec![host("host-a", Some((1, 2)), &[(1, 1, Some("web"))]), b, c]
    }

    /// Other machines' tabs of the groups, one a tab with the word of its pane that needs you most, only of machines the service still
    /// believes and not this one; a tab a view here in a group shows is left out whatever that group (it stands here under the view's).
    /// Negatives: with the first pane's word, tab 5 said busy; a view of another server's pane leaves it.
    #[test]
    fn other_machines_tabs_are_listed_once_each_by_their_most_urgent_pane() {
        let c = crate::bar_menu::far::tests::config();
        let h = listing();
        let got: Vec<(String, String, &str)> = super::far_tabs(&c, &h, &[])
            .into_iter()
            .map(|t| (t.group, t.key, t.state))
            .collect();
        assert_eq!(
            got,
            [
                ("web".to_owned(), "host-b/1-2/10".to_owned(), "ask"),
                ("api".to_owned(), "host-b/1-2/12".to_owned(), "done"),
            ]
        );
        let web = |views: &[&str]| {
            super::far_tabs(&c, &h, views)
                .into_iter()
                .filter(|t| t.group == "web")
                .count()
        };
        assert_eq!(
            web(&["host-b/1-2/11"]),
            0,
            "a view's tab, in whatever group here (or none): listed as the view's tab"
        );
        assert_eq!(web(&["host-b/9-9/11"]), 1, "another server's");
    }

    /// This machine's pane: always the live group, whatever its cached report said; another machine's: the group the person gave
    /// a view tab here that shows it wins, so that one session never stands under two names on one screen; with none here, what its own
    /// machine said stands (a group or null), and where it said nothing, none.
    #[test]
    fn whose_group_a_pane_shows() {
        let live = || Value::from("ops");
        assert_eq!(
            pane_group(true, Some(&Value::Null), live(), false),
            Some(live())
        );
        assert_eq!(
            pane_group(true, Some(&Value::from("old")), live(), false),
            Some(live())
        );
        assert_eq!(pane_group(true, None, live(), false), Some(live()));
        assert_eq!(
            pane_group(false, Some(&Value::from("web")), live(), false),
            Some(live())
        );
        assert_eq!(
            pane_group(false, Some(&Value::Null), live(), false),
            Some(live())
        );
        assert_eq!(pane_group(false, None, live(), false), Some(live()));
        assert_eq!(
            pane_group(false, Some(&Value::from("web")), Value::Null, false),
            None
        );
        assert_eq!(
            pane_group(false, Some(&Value::Null), Value::Null, false),
            None
        );
        assert_eq!(
            pane_group(false, None, Value::Null, false),
            Some(Value::Null)
        );
        // a view tab here a person took out of its group: none, over what that machine said
        assert_eq!(
            pane_group(false, Some(&Value::from("web")), Value::Null, true),
            Some(Value::Null)
        );
    }

    use super::*;

    /// The panel's rows as `ls --json` has it: another machine's row takes the group of a view tab here that shows it, where that tab has one
    /// (one name on one screen; it was the other way before); a row no view tab here groups keeps what
    /// its own machine said (snapshot4), a name or none. This machine's row takes its tab's group here.
    #[test]
    fn a_view_tab_heres_group_stands_over_another_machines_word() {
        let json = r#"{"self":{"name":"host-a"},"hosts":{"host-a":{},"host-b":{}},"tmux":{"socket":"/nonexistent/daneel-test"}}"#;
        let config = daneel_core::config::from_value(daneel_json::parse(json).expect("JSON"))
            .expect("valid");
        let pane = |n: i64, group: &str| {
            format!(
                r#"{{"session":"s","window":{n},"window_id":{n},"pane_id":{n},"window_name":"w{n}","command":"bash","state":"done","path":"/srv/example","title":""{group}}}"#
            )
        };
        let wire = format!(
            r#"{{"hosts":[{{"host":"host-a","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{}]}},{{"host":"host-b","current":true,"age_ms":1,"server":{{"pid":3,"start_time":4}},"panes":[{},{},{}]}}]}}"#,
            pane(7, r#","group":"old""#),
            pane(1, r#","group":"infra""#),
            pane(2, r#","group":null"#),
            pane(3, "")
        );
        let Some(crate::panel::Answer::Hosts(mut hosts)) =
            crate::panel::from_wire(&daneel_json::parse(&wire).expect("JSON"))
        else {
            panic!("{wire}");
        };
        // a view tab here of each of host-b's panes, in x; this machine's tab @7 in ops
        let mut tags = Tags::default();
        for n in 1..=3 {
            tags.shown.insert(format!("host-b/3-4/{n}"), "x".to_owned());
        }
        tags.own.insert(7, "ops".to_owned());
        let mut ungrouped = hosts.clone();
        tag_rows(&config, &mut hosts, &tags);
        let group = |h: usize, n: usize| hosts[h].panes[n].group.as_deref();
        assert_eq!(
            group(1, 0),
            Some("x"),
            "snapshot4 said infra, the view tab here x"
        );
        assert_eq!(
            group(1, 1),
            Some("x"),
            "snapshot4 said none, the view tab here x"
        );
        assert_eq!(group(1, 2), Some("x"), "an agent of before said nothing");
        assert_eq!(group(0, 0), Some("ops"), "this machine's tab here");
        // no view tab here groups them: what host-b said
        let mut bare = Tags::default();
        bare.own.insert(7, "ops".to_owned());
        tag_rows(&config, &mut ungrouped, &bare);
        let group = |h: usize, n: usize| ungrouped[h].panes[n].group.as_deref();
        assert_eq!(group(1, 0), Some("infra"), "snapshot4 said infra");
        assert_eq!(group(1, 1), None, "snapshot4 said none");
        assert_eq!(group(1, 2), None, "said nothing, nothing here");
    }

    #[test]
    fn the_name_rule() {
        let wide = "漢".repeat(24);
        for good in [
            // an emoji's variation selector, and a combining mark after its letter
            "\u{2764}\u{FE0F} web",
            "cafe\u{301}",
            "a",
            "api",
            "two words",
            "it's \"quoted\"",
            "a;b",
            ";",
            "a\\;",
            "$(touch planted)",
            "`id`",
            "}",
            "{",
            "-g",
            "a,b:c",
            "\u{2764}\u{FE0F} web",
            "a  b",
            wide.as_str(),
            "abcdefghijklmnopqrstuvwx",
        ] {
            assert!(name_ok(good), "{good:?}");
        }
        let long = "漢".repeat(25);
        for bad in [
            // re-audit: look-alikes of "api"
            "api\u{FE0E}",
            "\u{FE0F}api",
            "api\u{E0100}",
            "\u{2800}",
            "\u{301}api",
            "",
            "#",
            "a#(id)",
            "api\u{202E}tset",
            "a\u{200B}pi",
            "\u{2066}x\u{2069}",
            "\u{FEFF}api",
            "a\u{061C}pi",
            "a\u{00AD}pi",
            "a\u{180E}pi",
            "a\u{2028}pi",
            "a\u{2029}pi",
            "a\u{206A}pi",
            "a\u{FFF9}pi",
            "a\u{FFFD}pi",
            "a\u{E0041}pi",
            "a\u{E007F}pi",
            "a\u{034F}pi",
            "a\u{3164}pi",
            "a\u{115F}pi",
            "api ",
            " api",
            "   ",
            "api\u{00A0}",
            "\u{3000}api",
            "#{pid}",
            "50%",
            "%H",
            "a\nb",
            "a\tb",
            "a\u{1b}[31m",
            "a\u{7f}",
            "a\u{9b}",
            long.as_str(),
            "abcdefghijklmnopqrstuvwxy",
        ] {
            assert!(!name_ok(bad), "{bad:?}");
        }
    }

    fn look(slot: u8, folded: bool) -> Look {
        Look { slot, folded }
    }

    #[test]
    fn the_looks_round_trip() {
        let mut l = Looks::default();
        l.put("two words", look(3, false));
        l.put("api", look(0, true));
        l.put("1 1 x", look(8, true));
        l.put("plain", look(0, false));
        assert_eq!(Looks::parse(&l.text()), (l, None));
        let mut l = Looks::default();
        l.put("api", look(2, false));
        l.put("api", look(0, false));
        assert_eq!(l.text(), "daneel-groups 1\n", "a default is not kept");
    }

    #[test]
    fn a_bad_line_is_left_out_and_said() {
        let text = "daneel-groups 1\n3 0 api\n9 0 nine\n1 2 fold\n1 0\n1 0 a#b\nx\n0 1 web\n";
        let (l, problem) = Looks::parse(text);
        assert_eq!(problem, Some(Problem::BadLines));
        assert_eq!((l.of("api"), l.of("web")), (look(3, false), look(0, true)));
        assert_eq!(l.text(), "daneel-groups 1\n3 0 api\n0 1 web\n");
    }

    /// A file a power loss cut (between the rename and its sync, `Unsynced`): empty, inside its first line, or inside a later one. Its whole
    /// lines are read, the cut one is not (it could read as another name), it is no error of the layout, doctor says it, and a change writes
    /// it whole again.
    #[test]
    fn a_cut_file_is_read_as_far_as_it_is_whole() {
        for cut in ["", "daneel-gro", "daneel-groups 1", "\0\0\0\0"] {
            assert_eq!(
                Looks::parse(cut),
                (Looks::default(), Some(Problem::Cut)),
                "{cut:?}"
            );
        }
        // with no newline at all, a file of another program or version is still refused, not taken for a cut one of ours (audit)
        assert_eq!(
            Looks::parse("hello"),
            (Looks::default(), Some(Problem::Foreign))
        );
        assert_eq!(
            Looks::parse("daneel-groups 2"),
            (Looks::default(), Some(Problem::OtherVersion))
        );
        let (l, problem) = Looks::parse("daneel-groups 1\n3 1 api\n1 0 we");
        assert_eq!(problem, Some(Problem::Cut));
        assert_eq!(
            (l.of("api"), l.of("we")),
            (look(3, true), Looks::default().of("we"))
        );
        assert_eq!(l.text(), "daneel-groups 1\n3 1 api\n");
        let root = daneel_lab::LabRoot::new("groupscut");
        let file = root.path().join("state/daneel/groups");
        std::fs::create_dir_all(file.parent().expect("dir")).expect("mkdir");
        std::fs::write(&file, "").expect("write");
        let said = note_of(&file).expect("doctor says it");
        assert!(
            said.starts_with("warn  groups: ") && said.contains("is empty or cut"),
            "{said}"
        );
        change(&file, "api", |l| l.slot = 2)
            .expect("written whole")
            .sync();
        assert_eq!(
            std::fs::read_to_string(&file).expect("read"),
            "daneel-groups 1\n2 0 api\n"
        );
        assert_eq!(note_of(&file), None);
    }

    /// The looks file is renamed into place before its sync (`Unsynced`): whoever reads it between the two (the fold's layout) reads the new
    /// text. Negative: the save of before synced first, and its fold waited for the disk (bar_grid a_fold_is_drawn_before_its_file_is_on_the_disk).
    #[test]
    fn the_file_is_there_before_its_sync() {
        let root = daneel_lab::LabRoot::new("groupsync");
        let file = root.path().join("state/daneel/groups");
        let kept = change(&file, "web", |l| l.folded = true).expect("written");
        assert_eq!(load(&file).0.of("web"), look(0, true));
        kept.sync();
        assert_eq!(
            load(&file),
            (Looks::parse("daneel-groups 1\n0 1 web\n").0, None)
        );
    }

    #[test]
    fn another_version_is_not_read() {
        let (l, problem) = Looks::parse("daneel-groups 2\n3 0 api\n");
        assert_eq!(
            (l, problem),
            (Looks::default(), Some(Problem::OtherVersion))
        );
        let (l, problem) = Looks::parse("something else\n3 0 api\n");
        assert_eq!((l, problem), (Looks::default(), Some(Problem::Foreign)));
        // an empty file is a cut one since 1 Jan (a_cut_file_is_read_as_far_as_it_is_whole): no looks, said by doctor
    }

    #[test]
    fn the_slot_by_order_unless_set_or_taken() {
        let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
        assert_eq!(
            slots(&names, &Looks::default(), ""),
            [1, 2, 3, 4, 5, 6, 7, 8, 1, 2]
        );
        let mut looks = Looks::default();
        looks.put("c", look(1, false));
        // hand-set first, then the kept one; a kept value that is no slot is none
        assert_eq!(
            slots(&["a", "b", "c", "d"], &looks, "2 b#9 d#"),
            [3, 2, 1, 4]
        );
    }

    /// A colour set by hand is that group's: an automatic one that was kept the same gives way (seen in kitty: two groups drawn alike).
    #[test]
    fn a_kept_colour_gives_way_to_one_set_by_hand() {
        assert_eq!(slots(&["a", "b"], &Looks::default(), "1 a#3 b#"), [1, 3]);
        let mut looks = Looks::default();
        looks.put("a", look(3, false));
        let got = slots(&["a", "b", "c"], &looks, "3 b#2 c#");
        assert_eq!((got[0], got[2]), (3, 2), "{got:?}");
        assert!(![2, 3].contains(&got[1]), "{got:?}");
        // two set by hand stay as set
        looks.put("b", look(3, false));
        assert_eq!(slots(&["a", "b"], &looks, ""), [3, 3]);
    }

    #[test]
    fn the_file_is_this_users_state() {
        let env = |state: Option<&'static str>| {
            move |k: &str| match k {
                "XDG_STATE_HOME" => state.map(Into::into),
                "HOME" => Some("/srv/example".into()),
                _ => None,
            }
        };
        let at = |s| path_from(env(s)).expect("a path");
        assert_eq!(
            at(Some("/srv/state")),
            Path::new("/srv/state/daneel/groups")
        );
        let home = Path::new("/srv/example/.local/state/daneel/groups");
        assert_eq!(at(None), home);
        assert_eq!(at(Some("relative")), home);
    }

    #[test]
    fn the_file_is_written_whole() {
        use std::os::unix::fs::PermissionsExt;
        let root = daneel_lab::LabRoot::new("groups");
        let file = root.path().join("state/daneel/groups");
        assert_eq!(load(&file), (Looks::default(), Some(Problem::Missing)));
        change(&file, "api", |l| l.slot = 4)
            .expect("written")
            .sync();
        change(&file, "api", |l| l.folded = true)
            .expect("written again")
            .sync();
        let (l, problem) = load(&file);
        assert_eq!((l.of("api"), problem), (look(4, true), None));
        let mode = |p: &Path| std::fs::metadata(p).expect("there").permissions().mode() & 0o777;
        assert_eq!(mode(&file), 0o600);
        let dir = file.parent().expect("dir");
        let mut left: Vec<_> = std::fs::read_dir(dir)
            .expect("dir")
            .map(|e| e.expect("an entry").file_name())
            .collect();
        left.sort();
        assert_eq!(left, ["groups", "groups.lock"]);
        // a newer Daneel's file is not written over
        std::fs::write(&file, "daneel-groups 2\nnew things\n").expect("write");
        assert!(change(&file, "api", |l| l.slot = 1).is_err());
        assert_eq!(
            std::fs::read_to_string(&file).expect("read"),
            "daneel-groups 2\nnew things\n"
        );
    }

    #[test]
    fn where_a_tab_goes() {
        fn w<'a>(session: &'a str, id: &'a str, group: &'a str) -> Window<'a> {
            Window { session, id, group }
        }
        let list = [
            w("$0", "@0", "api"),
            w("$0", "@1", ""),
            w("$0", "@2", "api"),
            w("$0", "@3", ""),
            w("$0", "@4", ""),
            w("$1", "@5", "web"),
            w("$1", "@6", ""),
        ];
        let join = |target, name| move_after(&list, "$0", target, Some(name), false);
        assert_eq!(join("@4", "api"), Some("@2"));
        // already there
        assert_eq!(join("@3", "api"), None);
        // the first of a new group, and one whose group is in another session only
        assert_eq!(join("@4", "new"), None);
        assert_eq!(join("@4", "web"), None);
        assert_eq!(move_after(&list, "$1", "@6", Some("web"), false), None);
        // a member that stands apart goes back
        assert_eq!(join("@0", "api"), Some("@2"));
        assert_eq!(join("@9", "api"), None);
        // the session asked about, not the first that has the window
        let linked = [
            w("$0", "@4", ""),
            w("$1", "@1", "api"),
            w("$1", "@2", ""),
            w("$1", "@4", ""),
        ];
        assert_eq!(
            move_after(&linked, "$1", "@4", Some("api"), false),
            Some("@1")
        );
        // leaving a group from its middle: after its last tab, so that it stays together
        let web = [
            w("$0", "@0", "web"),
            w("$0", "@1", "web"),
            w("$0", "@2", "web"),
            w("$0", "@3", "db"),
        ];
        let leave = |target, new| move_after(&web, "$0", target, new, false);
        assert_eq!(leave("@1", None), Some("@2"));
        assert_eq!(leave("@1", Some("solo")), Some("@2"));
        // joining another group goes to that one
        assert_eq!(leave("@1", Some("db")), Some("@3"));
        // at an edge of its group, it stays
        assert_eq!(leave("@0", None), None);
        assert_eq!(leave("@2", Some("solo")), None);
        // the group it has already
        assert_eq!(leave("@1", Some("web")), None);
    }

    /// A tab that a drop put where it stands: it stays there when that is with the group it joins, else it goes after the group's last.
    #[test]
    fn where_a_dropped_tab_goes() {
        fn w<'a>(id: &'a str, group: &'a str) -> Window<'a> {
            Window {
                session: "$0",
                id,
                group,
            }
        }
        let list = [
            w("@0", ""),
            w("@1", "api"),
            w("@2", "api"),
            w("@3", "web"),
            w("@4", ""),
        ];
        let at = |target| move_after(&list, "$0", target, Some("api"), true);
        // just before the group's first
        assert_eq!(at("@0"), None);
        // just after its last
        assert_eq!(at("@3"), None);
        // apart from it
        assert_eq!(at("@4"), Some("@2"));
        // the same without the drop: `group set` puts a new member at the end
        assert_eq!(
            move_after(&list, "$0", "@0", Some("api"), false),
            Some("@2")
        );
        // a member dropped outside its group goes back to it
        let apart = [w("@0", "api"), w("@1", ""), w("@2", "api")];
        assert_eq!(
            move_after(&apart, "$0", "@2", Some("api"), true),
            Some("@0")
        );
    }

    /// A tab with no group to join that stands inside another group's tabs goes after them, so that they stay together.
    #[test]
    fn a_tab_inside_another_group_goes_after_it() {
        fn w<'a>(id: &'a str, group: &'a str) -> Window<'a> {
            Window {
                session: "$0",
                id,
                group,
            }
        }
        let list = [
            w("@0", "web"),
            w("@1", "api"),
            w("@2", "web"),
            w("@3", "web"),
            w("@4", "api"),
        ];
        for new in [None, Some("solo")] {
            assert_eq!(
                move_after(&list, "$0", "@1", new, true),
                Some("@3"),
                "{new:?}"
            );
        }
        let none = [w("@0", "web"), w("@1", ""), w("@2", "web")];
        assert_eq!(move_after(&none, "$0", "@1", None, false), Some("@2"));
        // at an edge of it, it stays
        assert_eq!(move_after(&list, "$0", "@4", None, true), None);
    }

    #[test]
    fn what_a_drop_takes() {
        assert_eq!(dropped("none"), Some(Dropped::Leave));
        assert_eq!(dropped("@7"), Some(Dropped::Join("@7", true)));
        assert_eq!(dropped("=@7"), Some(Dropped::Join("@7", false)));
        for bad in ["", "-", "7", "=", "=none", "@07", "@", "@1;x", "$1"] {
            assert_eq!(dropped(bad), None, "{bad}");
        }
    }

    /// A person's set ends the name taken (`TAKEN` unset), so that a later set of the same name is the person's and not followed (re-audit
    /// M1: taken ops, set web, the machine moves to api, set ops again: ops equal to TAKEN counted as taken, and api written over it); a
    /// clear keeps none with `-`. The words are counted for `fits`.
    #[test]
    fn a_persons_set_ends_the_name_taken() {
        let steps = [Step {
            session: "$0",
            id: "@5",
            after: None,
            stays: false,
        }];
        let names = names_of(&steps);
        let (mut args, mut ends) = (Vec::new(), Vec::new());
        step_args(&mut args, &steps, &names, Some("ops"), |_| false, &mut ends);
        assert_eq!(
            args.join(" "),
            "set-option -w -t $0:@5 @daneel_group ops ; set-option -w -u -t $0:@5 @daneel_gtaken"
        );
        assert_eq!(ends, [bytes(&args)]);
        let (mut args, mut ends) = (Vec::new(), Vec::new());
        step_args(&mut args, &steps, &names, None, |_| false, &mut ends);
        assert_eq!(
            args.join(" "),
            "set-option -w -u -t $0:@5 @daneel_group ; set-option -w -t $0:@5 @daneel_gtaken -"
        );
        assert_eq!(ends, [bytes(&args)]);
        // a reorder inside its own group (the audit of these fixes): its mark stays, it goes on following its machine
        let steps = [Step {
            session: "$0",
            id: "@5",
            after: Some("@7"),
            stays: true,
        }];
        let names = names_of(&steps);
        let (mut args, mut ends) = (Vec::new(), Vec::new());
        step_args(&mut args, &steps, &names, Some("ops"), |_| false, &mut ends);
        assert_eq!(
            args.join(" "),
            "set-option -w -t $0:@5 @daneel_group ops ; move-window -a -s $0:@5 -t $0:@7 -d ; move-window -r -t $0:"
        );
    }

    #[test]
    fn several_tabs_join_and_leave_in_their_order() {
        fn w<'a>(id: &'a str, group: &'a str) -> Window<'a> {
            Window {
                session: "$0",
                id,
                group,
            }
        }
        let list = vec![
            w("@0", ""),
            w("@1", "api"),
            w("@2", "api"),
            w("@3", ""),
            w("@4", ""),
        ];
        let order = |steps: &[Step]| {
            steps
                .iter()
                .map(|s| format!("{}>{}", s.id, s.after.unwrap_or("-")))
                .collect::<Vec<_>>()
                .join(" ")
        };
        // a new group: the first stays, the next comes to it
        let new = plan(
            list.clone(),
            &[("$0", "@0"), ("$0", "@4")],
            Some("new"),
            false,
        );
        assert_eq!(order(&new), "@0>- @4>@0");
        // each after the last one that joined before it
        let api = plan(
            list.clone(),
            &[("$0", "@4"), ("$0", "@0")],
            Some("api"),
            false,
        );
        assert_eq!(order(&api), "@4>@2 @0>@4");
        // leaving: the last first
        let all = vec![w("@0", "a"), w("@1", "a"), w("@2", "a"), w("@3", "a")];
        let out = plan(all, &[("$0", "@1"), ("$0", "@2")], None, false);
        assert_eq!(order(&out), "@2>@3 @1>@3");
    }

    /// A drop of a chosen tab: the chosen ones before the first tab from the caret on that is not chosen, in the order given; else at the end.
    #[test]
    fn chosen_tabs_gather_at_the_caret_in_their_order() {
        let w = [
            ("@a", 0, ""),
            ("@b", 1, ""),
            ("@c", 2, ""),
            ("@d", 3, ""),
            ("@e", 4, ""),
        ];
        let got = |picked: &[&'static str], place| {
            gathered(&w, picked, place, Some(None)).map(|(at, order)| (at, order.join(" ")))
        };
        let before = |id, order: &str| Some((Gather::Before(id), order.to_owned()));
        assert_eq!(got(&["@b", "@d"], 2), before("@c", "@a @b @d @c @e"));
        assert_eq!(got(&["@b", "@d"], 4), before("@e", "@a @c @b @d @e"));
        // the caret inside the selection: before the next tab that is not chosen
        assert_eq!(got(&["@b", "@d"], 3), before("@e", "@a @c @b @d @e"));
        // the bar's order, not the tabs' numbers
        assert_eq!(got(&["@d", "@b"], 0), before("@a", "@d @b @a @c @e"));
        // past the last, or with only chosen tabs after the caret: after the last one that is not chosen
        let after = |id, order: &str| Some((Gather::After(id), order.to_owned()));
        assert_eq!(got(&["@b", "@d", "@e"], 4), after("@c", "@a @c @b @d @e"));
        assert_eq!(got(&["@b", "@d"], 5), after("@e", "@a @c @e @b @d"));
        assert_eq!(got(&["@a", "@b", "@c", "@d", "@e"], 1), None);
    }

    /// A drop at the caret gives the plan's windows their new group first (`move_after`'s `placed`): the marks go by the groups as read
    /// (`mark_stays`), so a taken tab dropped into another group loses its mark, and one that was in that group already keeps it (the
    /// audit of view-group's fixes: from the plan's windows every dropped tab kept it). Negative: `stays` from the plan's windows.
    #[test]
    fn a_dropped_tab_keeps_its_mark_only_where_it_was_in_that_group() {
        let w = |id, group| Window {
            session: "$0",
            id,
            group,
        };
        // as the gather path leaves them: @b (ops, as read) and @c (web) both given web already
        let list = vec![w("@a", "web"), w("@b", "web"), w("@c", "web")];
        let targets = [("$0", "@b"), ("$0", "@c")];
        let mut steps = plan(list, &targets, Some("web"), true);
        let read: BTreeMap<String, String> = [("@a", "web"), ("@b", "ops"), ("@c", "web")]
            .into_iter()
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
            .collect();
        mark_stays(
            &mut steps,
            |id| read.get(id).map(String::as_str),
            Some("web"),
        );
        let stays: Vec<(&str, bool)> = steps.iter().map(|s| (s.id, s.stays)).collect();
        assert_eq!(stays, [("@b", false), ("@c", true)]);
        // a clear never keeps a mark (it writes `-`)
        mark_stays(&mut steps, |id| read.get(id).map(String::as_str), None);
        assert!(steps.iter().all(|s| !s.stays));
    }

    /// Inside a group's tabs only when they all join it; else past its last tab, so that it stays whole.
    #[test]
    fn chosen_tabs_split_no_group_they_do_not_join() {
        let w = [
            ("@a", 0, "api"),
            ("@b", 1, "api"),
            ("@c", 2, "api"),
            ("@x", 3, ""),
            ("@z", 4, ""),
        ];
        let got = |joining, place| {
            gathered(&w, &["@x", "@z"], place, joining).map(|(at, order)| (at, order.join(" ")))
        };
        let after_c = Some((Gather::After("@c"), "@a @b @c @x @z".to_owned()));
        assert_eq!(got(Some(None), 1), after_c);
        assert_eq!(got(Some(Some("web")), 2), after_c);
        assert_eq!(
            got(Some(Some("api")), 1),
            Some((Gather::Before("@b"), "@a @x @z @b @c".to_owned()))
        );
        // no change of groups (the form off): where the caret was
        assert_eq!(
            got(None, 1),
            Some((Gather::Before("@b"), "@a @x @z @b @c".to_owned()))
        );
        // at a group's edge nothing is split
        assert_eq!(
            got(Some(None), 0),
            Some((Gather::Before("@a"), "@x @z @a @b @c".to_owned()))
        );
    }

    /// Re-audit L8: a clear of 140 tabs is refused by `fits` before tmux would say "command too long" (14 words a tab: the words' limit, not
    /// the bytes', stops it), saying how many would have held, and nothing changes; as many as it says go, tmux takes that list; 40 go.
    #[test]
    fn a_clear_past_the_word_limit_is_refused_whole() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let t = daneel_lab::Server::start("clr140");
        let mut make = Vec::new();
        for _ in 0..139 {
            make.extend(["new-window", "-d", "exec sleep 100", ";"]);
        }
        make.pop();
        t.ok(&make);
        let ids: Vec<String> = t
            .ok(&["list-windows", "-F", "#{window_id}"])
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(ids.len(), 140);
        let mut set = Vec::new();
        for id in &ids {
            set.extend(["set-option", "-w", "-t", id.as_str(), OPTION, "web", ";"]);
        }
        set.pop();
        t.ok(&set);
        let json = format!(r#"{{"tmux":{{"socket":"{}"}}}}"#, t.sock());
        let config = daneel_core::config::from_value(daneel_json::parse(&json).expect("JSON"))
            .expect("valid");
        let grouped = || {
            t.ok(&["list-windows", "-F", "#{@daneel_group}"])
                .lines()
                .filter(|g| *g == "web")
                .count()
        };
        let all: Vec<&str> = ids.iter().map(String::as_str).collect();
        let e = clear(&config, &all).expect_err("too many");
        let most: usize = e
            .message
            .strip_prefix("too many tabs at once: 140; at most ")
            .and_then(|m| m.split_once(' '))
            .and_then(|(n, _)| n.parse().ok())
            .unwrap_or_else(|| panic!("{}", e.message));
        assert!((40..140).contains(&most), "{most}");
        assert_eq!(grouped(), 140);
        // as many as it said: tmux takes the list (the group's last tabs, which leave from its end with no move, as the 140 did)
        clear(&config, &all[140 - most..]).expect("as many as fits said");
        assert_eq!(grouped(), 140 - most);
        t.ok(&set);
        clear(&config, &all[..40]).expect("40 go");
        assert_eq!(grouped(), 100);
    }

    /// The panel's Swap the two (`swap_on`) on the server its tabs were read from swaps them; on a server of another pid (one started since,
    /// with other tabs under the same numbers) it swaps nothing and says so. Negative of the guard in the same command list.
    #[test]
    fn a_swap_on_a_stale_server_changes_nothing() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let t = daneel_lab::Server::start("swapon");
        for name in ["b", "c"] {
            t.ok(&["new-window", "-d", "-n", name, "exec sleep 100"]);
        }
        let json = format!(r#"{{"tmux":{{"socket":"{}"}}}}"#, t.sock());
        let config = daneel_core::config::from_value(daneel_json::parse(&json).expect("JSON"))
            .expect("valid");
        let order = || {
            t.ok(&["list-windows", "-F", "#{window_name}"])
                .replace('\n', " ")
        };
        let ids: Vec<String> = t
            .ok(&["list-windows", "-F", "#{window_id}"])
            .lines()
            .map(str::to_owned)
            .collect();
        let pid: i64 = t
            .ok(&["display-message", "-p", "#{pid}"])
            .trim()
            .parse()
            .expect("pid");
        let before = order();
        let e = swap_on(&config, pid + 1, &ids[1], &ids[2]).expect_err("refused");
        assert_eq!(e.code, Code::PaneGone, "{}", e.message);
        assert_eq!(order(), before);
        swap_on(&config, pid, &ids[1], &ids[2]).expect("swapped");
        assert_ne!(order(), before);
        assert!(order().ends_with("c b"), "{}", order());
    }
}
