//! keys.prefix.*: Daneel's five keys in tmux's prefix table (`daneel keys apply`), and what doctor and `keys check` say of them.
//!
//! In the server, for each action A of `keymap::PREFIX`: `@daneel_key_A_cmd`, its command, set by the bar's lines (nix/tmux/bar.nix); `_at`,
//! the key it is on, tmux's word; `_ours`, what `list-keys -T prefix -F OURS KEY` printed right after Daneel bound it (`?` from the bind to
//! the read-back: ours, and `_was` is right); `_was`, a whole `bind-key` line of what was on the key before, or nothing. The undo
//! (nix/tmux/keys-undo.sh) gives a key back from them where it is still ours, and takes the four out.

use daneel_core::config::Config;
use daneel_core::keymap::{PREFIX, PrefixKeys};
use daneel_core::{Code, Error};
use daneel_json::Value;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// A key's binding as `_ours` keeps it; nix/tmux/keys-undo.sh compares with the same format.
pub const OURS: &str = "#{key_repeat} #{key_note} #{key_command}";
/// What `_ours` is from the bind to the read-back.
const PENDING: &str = "?";

/// tmux's own prefix table, a fresh 3.8a's (`list-keys -T prefix -F` KEY, REPEAT, NOTE, COMMAND by tabs; KEY as `#{key_string}` writes it,
/// unescaped). checks.tmux-bar compares it with the real one.
const STOCK: &str = include_str!("../../../nix/tmux/prefix-stock.conf");

// Separators of the one read: no key, note, command or option of Daneel's holds them. tmux -u prints them as they are (measured on 3.8a).
const GROUP: char = '\u{1d}';
const RECORD: char = '\u{1e}';
const FIELD: char = '\u{1f}';

/// One binding of the prefix table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    /// As `#{key_string}` writes it: `$`, not list-keys' `\$`.
    pub key: String,
    pub repeat: bool,
    pub note: String,
    pub command: String,
}

impl Bound {
    /// What `list-keys -F OURS` prints of it.
    pub fn ours(&self) -> String {
        format!(
            "{} {} {}",
            if self.repeat { '1' } else { '0' },
            self.note,
            self.command
        )
    }

    /// A line that binds it again: `bind-key [-r] [-N "NOTE"] -T prefix KEY COMMAND`. list-keys leaves the note out, and a line sourced
    /// without it drops what `prefix ?` says of the key. COMMAND is tmux's own printing of it, which it parses back (measured on 3.8a with
    /// the whole tab menu of the bar, 15 KB).
    pub fn line(&self) -> String {
        let mut l = String::with_capacity(32 + self.note.len() + self.command.len());
        l.push_str("bind-key ");
        if self.repeat {
            l.push_str("-r ");
        }
        if !self.note.is_empty() {
            l.push_str("-N ");
            quoted(&mut l, &self.note);
            l.push(' ');
        }
        l.push_str("-T prefix ");
        l.push_str(&escaped_key(&self.key));
        l.push(' ');
        l.push_str(&self.command);
        l
    }
}

/// A key as a word of a tmux command: list-keys' own escape of a sign that tmux reads as syntax (3.8a arguments.c, args_escape). The keys
/// Daneel takes need none (keymap::tmux_key); tmux's own `$`, `;`, `#`… do.
fn escaped_key(key: &str) -> std::borrow::Cow<'_, str> {
    match key.as_bytes() {
        [c] if b" #';${}%\"~\\".contains(c) => format!("\\{key}").into(),
        _ => key.into(),
    }
}

/// `s` as a tmux double-quoted string: `\`, `"` and `$` escaped (a `$` there is a variable: measured on 3.8a, `\\$HOME` became the home),
/// a newline as `\n`.
fn quoted(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' | '"' | '$' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Daneel's options of one action, as the server has them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub cmd: String,
    pub at: String,
    pub ours: String,
    pub was: String,
}

/// What `keys apply` and the clash check read of a server, in one call.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Server {
    pub options: [Options; 5],
    pub table: Vec<Bound>,
    pub prefix: String,
    pub prefix2: String,
}

impl Server {
    /// What is bound on that key now (`#{key_string}`'s word; list-keys' `\$` is found too).
    pub fn bound(&self, key: &str) -> Option<&Bound> {
        let key = match key.as_bytes() {
            [b'\\', _] => &key[1..],
            _ => key,
        };
        self.table.iter().find(|b| b.key == key)
    }

    /// The action's key is still Daneel's binding.
    fn ours(&self, i: usize, key: &str) -> bool {
        let o = &self.options[i];
        o.ours == PENDING || self.bound(key).is_some_and(|b| b.ours() == o.ours)
    }

    /// No action has a key: a new server, or one whose bar came before this option (its keys were bound by hand-made lines).
    fn fresh(&self) -> bool {
        self.options.iter().all(|o| o.at.is_empty())
    }

    /// No option of Daneel's is set here: a bar from before `keys apply`, which bound the keys in its own lines and wrote none of them (or
    /// no bar). Only there whose a key is goes by the old rule, the word daneel in its command.
    pub fn before_apply(&self) -> bool {
        self.options
            .iter()
            .all(|o| o.cmd.is_empty() && o.at.is_empty() && o.ours.is_empty() && o.was.is_empty())
    }

    /// Action `i`'s key: `_at` where the bar writes the options, else the one the configuration gives it.
    pub fn key_of<'a>(&'a self, i: usize, config: &'a PrefixKeys) -> Option<&'a str> {
        if self.before_apply() {
            return config.all().nth(i).and_then(|(_, k)| k);
        }
        Some(self.options[i].at.as_str()).filter(|a| !a.is_empty())
    }

    /// What is on `key` is Daneel's binding of action `i`: on its `_at`, `_ours` the same word for word (`?`: from the bind to the
    /// read-back). A bar from before apply: the word daneel, as the help went by before (its lines run `…/bin/daneel …`).
    pub fn is_ours(&self, i: usize, key: &str) -> bool {
        if self.before_apply() {
            return self
                .bound(key)
                .is_some_and(|b| b.command.contains("daneel"));
        }
        let o = &self.options[i];
        !o.ours.is_empty() && o.at == key && self.ours(i, key)
    }

    /// Action `i` has a key and something else is bound there now.
    pub fn taken(&self, i: usize, config: &PrefixKeys) -> bool {
        self.key_of(i, config)
            .is_some_and(|k| self.bound(k).is_some() && !self.is_ours(i, k))
    }

    /// The key is Daneel's for some action now.
    pub fn daneel_on(&self, key: &str) -> bool {
        (0..PREFIX.len()).any(|i| self.is_ours(i, key))
    }
}

/// Action `i`'s key as the help and the palette name it: the server's (`Server::key_of`), the configuration's where tmux did not answer.
pub fn key_in_use<'a>(s: Option<&'a Server>, i: usize, config: &'a PrefixKeys) -> Option<&'a str> {
    match s {
        Some(s) => s.key_of(i, config),
        None => config.all().nth(i).and_then(|(_, k)| k),
    }
}

/// `read` of the server every command speaks to (tmux.socket, $TMUX, the default one); `None`: none answered.
pub fn local(config: &Config) -> Option<Server> {
    daneel_transport::local_socket(config).and_then(|s| read(&s, Duration::from_secs(2)))
}

fn option(action: &str, what: &str) -> String {
    format!("@daneel_key_{action}_{what}")
}

/// The display-message format of the read: the options of each action, then `prefix` and `prefix2`, between two GROUPs.
fn read_format() -> String {
    let mut f = String::with_capacity(600);
    f.push(GROUP);
    for (a, _) in PREFIX {
        for w in ["cmd", "at", "ours", "was"] {
            let _ = write!(f, "#{{{}}}{FIELD}", option(a, w));
        }
    }
    f.push_str("#{prefix}");
    f.push(FIELD);
    f.push_str("#{prefix2}");
    f.push(GROUP);
    f
}

fn table_format() -> String {
    format!(
        "{RECORD}#{{key_string}}{FIELD}#{{key_repeat}}{FIELD}#{{key_note}}{FIELD}#{{key_command}}"
    )
}

fn parse_table(text: &str) -> Vec<Bound> {
    text.split(RECORD)
        .skip(1)
        .filter_map(|r| {
            let r = r.strip_suffix('\n').unwrap_or(r);
            let mut f = r.splitn(4, FIELD);
            Some(Bound {
                key: f.next()?.to_owned(),
                repeat: f.next()? == "1",
                note: f.next()?.to_owned(),
                command: f.next()?.to_owned(),
            })
        })
        .collect()
}

/// What the read printed: `None` where it is not that.
pub fn parse(out: &str) -> Option<Server> {
    let rest = out.strip_prefix(GROUP)?;
    let (options, table) = rest.split_once(GROUP)?;
    let mut f = options.split(FIELD);
    let mut s = Server::default();
    for o in &mut s.options {
        o.cmd = f.next()?.to_owned();
        o.at = f.next()?.to_owned();
        o.ours = f.next()?.to_owned();
        o.was = f.next()?.to_owned();
    }
    s.prefix = f.next()?.to_owned();
    s.prefix2 = f.next()?.to_owned();
    s.table = parse_table(table);
    Some(s)
}

/// The options and the prefix table, in one call to tmux. A server with no prefix table at all (`unbind -a -T prefix`) refuses the
/// list-keys, and is asked again without it.
pub fn read(socket: &Path, deadline: Duration) -> Option<Server> {
    match read_until(socket, Instant::now() + deadline) {
        Read::Server(s) => Some(*s),
        Read::None | Read::Late => None,
    }
}

/// What `read_until` found: the server, no server, or no answer in time (a server that is slow is not one that is gone).
enum Read {
    Server(Box<Server>),
    None,
    Late,
}

/// `read` by `until`: a timeout ends it (the second call, without the table, is only for a server that refused the list-keys, and never
/// after a timeout: its answer would be an empty table, and a binding of the person's would be recorded as none), and the second gets only
/// what is left of the bound (audit: each call had the whole bound, twice the time with a server that hangs).
fn read_until(socket: &Path, until: Instant) -> Read {
    if !socket.exists() {
        return Read::None;
    }
    let (f, t) = (read_format(), table_format());
    let both = [
        "display-message",
        "-p",
        &f,
        ";",
        "list-keys",
        "-T",
        "prefix",
        "-F",
        &t,
    ];
    let mut said = None;
    for args in [&both[..], &both[..3]] {
        match tmux_by(socket, args, until) {
            Err(()) => return Read::Late,
            Ok(Some(o)) => {
                said = Some(o);
                break;
            }
            Ok(None) => {}
        }
    }
    match said.and_then(|o| parse(&o)) {
        Some(s) => Read::Server(Box::new(s)),
        None => Read::None,
    }
}

/// tmux at `socket` by `until`: its output when it succeeded, `None` when it failed, `Err` when it did not end in time.
fn tmux_by(socket: &Path, args: &[&str], until: Instant) -> Result<Option<String>, ()> {
    let left = until.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(());
    }
    let mut c = std::process::Command::new("tmux");
    c.args(["-N", "-u", "-S"])
        .arg(socket)
        .args(args)
        .env_remove("TMUX");
    match daneel_transport::run_with(&mut c, std::process::Stdio::null(), left, 4 << 20) {
        Ok(f) => Ok(f
            .status
            .success()
            .then(|| String::from_utf8_lossy(&f.stdout).into_owned())),
        Err(daneel_transport::RunError::Timeout) => Err(()),
        Err(_) => Ok(None),
    }
}

/// One line of tmux's own table.
pub struct Stock {
    pub key: &'static str,
    pub repeat: bool,
    pub note: &'static str,
    pub command: &'static str,
}

fn stock_table() -> &'static [Stock] {
    static TABLE: OnceLock<Vec<Stock>> = OnceLock::new();
    TABLE.get_or_init(|| {
        STOCK
            .lines()
            .filter_map(|l| {
                let mut f = l.splitn(4, '\t');
                Some(Stock {
                    key: f.next()?,
                    repeat: f.next()? == "1",
                    note: f.next()?,
                    command: f.next()?,
                })
            })
            .collect()
    })
}

/// tmux's own binding of a prefix key (`$`, or list-keys' `\$`).
pub fn stock(key: &str) -> Option<&'static Stock> {
    let key = match key.as_bytes() {
        [b'\\', _] => &key[1..],
        _ => key,
    };
    stock_table().iter().find(|s| s.key == key)
}

/// The line that puts tmux's own binding of `key` back, or nothing where tmux has none.
fn stock_line(key: &str) -> String {
    stock(key).map_or_else(String::new, |s| {
        Bound {
            key: key.to_owned(),
            repeat: s.repeat,
            note: s.note.to_owned(),
            command: s.command.to_owned(),
        }
        .line()
    })
}

/// The same words, however list-keys padded or a caller joined them.
pub fn same_words(a: &str, b: &str) -> bool {
    a.split_whitespace().eq(b.split_whitespace())
}

/// A binding that the bar made by hand before keys.prefix.* existed: what list-keys prints of the `bind g`, `a`, `b`, `u` and `v` lines of
/// the last versions of nix/tmux/bar.nix (tests/fixtures/old-prefix-keys; the same in all but for the tab menu's items). No load keeps it
/// as the person's: not the first after the upgrade, nor the first after a rollback to such a bar and forward again, when this one's records
/// are still there. A person's own begins otherwise: `run-shell -C "display-popup … 'daneel panel'"`.
pub fn hand_made(command: &str) -> bool {
    let program =
        |s: &str| s.starts_with('/') && s.ends_with("/bin/daneel") && !s.contains([' ', '"', '\'']);
    let popup = "if-shell -F \"#{e|<|:#{client_width},140}\" { run-shell -C \"display-popup -E -E -b rounded ";
    if let Some(rest) = command.strip_prefix(popup) {
        let mut runs = rest
            .split("-e DANEEL_CLIENT=#{client_name} '")
            .skip(1)
            .peekable();
        return runs.peek().is_some()
            && runs.all(|r| {
                r.split_once('\'')
                    .and_then(|(inner, _)| inner.rsplit_once(' '))
                    .is_some_and(|(p, verb)| program(p) && matches!(verb, "panel" | "palette"))
            })
            && (rest.ends_with(" panel'\" }") || rest.ends_with(" palette'\" }"));
    }
    if let Some(rest) = command.strip_prefix("run-shell -b \"DANEEL_CLIENT='#{client_name}' ") {
        return [
            " next >/dev/null 2>&1 || :\"",
            " back >/dev/null 2>&1 || :\"",
        ]
        .iter()
        .any(|end| rest.strip_suffix(end).is_some_and(program));
    }
    let menu = "set-environment -Fgh DANEEL_TAB \"#{window_id}\" \\; display-menu -O ";
    command
        .strip_prefix(menu)
        .is_some_and(|rest| rest.split_whitespace().any(program))
}

/// What was on KEY before Daneel, as the records say: the `_was` of the action whose key it is (after a rollback where the keys moved
/// in between, that may be another action than the one taking it now), unless that is itself an old bar's binding; with no record,
/// tmux's own (audit of the bump to 54780ec0).
fn before_daneel(s: &Server, key: &str) -> String {
    match s.options.iter().find(|o| o.at == key) {
        Some(o) => not_hand_made(&o.was, key),
        None => stock_line(key),
    }
}

/// WAS, unless it is an old bar's hand-made binding (a version before the rollback rule could keep one): then tmux's own on KEY.
fn not_hand_made(was: &str, key: &str) -> String {
    match was_bound(was) {
        Some(b) if hand_made(&b.command) => stock_line(key),
        _ => was.to_owned(),
    }
}

/// What a run changes: the lines it sources, and the keys it binds, each with what the key had before.
#[derive(Debug, Default)]
pub struct Plan {
    pub lines: String,
    /// Each key taken: the action, the key, what was on it, and whether it was kept (the same key, Daneel's binding on it already).
    pub taken: Vec<(usize, String, Option<Bound>, bool)>,
    /// The actions it gave a key up for or took one for.
    pub changed: Vec<usize>,
}

/// What a key is while the plan is made: as the server has it, given back to what it had before Daneel (`Some` line, or `None`: nothing),
/// or taken in this run.
enum Slot<'s> {
    Now(&'s Bound),
    Back(Option<String>),
    Taken,
}

/// The lines that bind `want` (each action's key, tmux's word, or none). `load`: every action (the bar's lines ran, and their commands may
/// be new); else only those whose key is not the one they are on. Keys are given up first, then taken, so two actions can swap theirs; a
/// key given up gets back what was there before Daneel where it is still Daneel's binding (one a person bound after is left alone).
pub fn plan(s: &Server, want: &[Option<String>; 5], load: bool) -> Plan {
    let mut p = Plan::default();
    let mut slots: Vec<(&str, Slot<'_>)> = s
        .table
        .iter()
        .map(|b| (b.key.as_str(), Slot::Now(b)))
        .collect();
    fn put<'s>(slots: &mut Vec<(&'s str, Slot<'s>)>, key: &'s str, to: Slot<'s>) {
        match slots.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = to,
            None => slots.push((key, to)),
        }
    }
    let at = |i: usize| Some(s.options[i].at.as_str()).filter(|a| !a.is_empty());
    let touched: Vec<usize> = (0..5)
        .filter(|&i| load || want[i].as_deref() != at(i))
        .collect();
    let mut l = String::with_capacity(4096);
    for &i in &touched {
        let (a, o) = (PREFIX[i].0, &s.options[i]);
        if o.at.is_empty() || want[i].as_deref() == Some(o.at.as_str()) {
            continue;
        }
        if s.ours(i, &o.at) {
            if o.was.is_empty() {
                let _ = writeln!(l, "unbind-key -T prefix {}", escaped_key(&o.at));
            } else {
                // by run-shell -C, which parses it as it runs: a line of the person's that tmux does not parse fails alone, where in the
                // file it would fail the file (measured on 3.8a: with a syntax error in one line, no line of the file ran)
                let _ = writeln!(l, "run-shell -C \"#{{{}}}\"", option(a, "was"));
            }
            put(
                &mut slots,
                &o.at,
                Slot::Back(Some(o.was.clone()).filter(|w| !w.is_empty())),
            );
        }
        for w in ["at", "ours", "was"] {
            let _ = writeln!(l, "set -gu {}", option(a, w));
        }
        p.changed.push(i);
    }
    for &i in &touched {
        let (a, o) = (PREFIX[i].0, &s.options[i]);
        let (Some(key), false) = (want[i].as_deref(), o.cmd.is_empty()) else {
            continue;
        };
        let keep = o.at == key && s.ours(i, key);
        let slot = slots.iter().find(|(k, _)| *k == key).map(|x| &x.1);
        let before = match slot {
            Some(Slot::Now(b)) => Some((*b).clone()),
            _ => None,
        };
        let was = if keep {
            not_hand_made(&o.was, key)
        } else {
            match slot {
                Some(Slot::Back(w)) => w.clone().unwrap_or_default(),
                // an old bar's binding is never the person's, records or not: after a rollback to a bar that binds its keys by hand and
                // this one again, its records are still there and the key has the old bar's (the dotfiles' switch test, 2026-12-25). What
                // was there before Daneel is then what the records say of that key, whichever action had it; else tmux's own.
                Some(Slot::Now(b)) if hand_made(&b.command) => before_daneel(s, key),
                Some(Slot::Now(b)) => b.line(),
                Some(Slot::Taken) | None => String::new(),
            }
        };
        if was.is_empty() {
            let _ = writeln!(l, "set -gu {}", option(a, "was"));
        } else {
            let _ = write!(l, "set -g {} ", option(a, "was"));
            quoted(&mut l, &was);
            l.push('\n');
        }
        // `?` before the bind: a run that dies before the read-back leaves the key ours, with the right `_was`
        let _ = writeln!(l, "set -g {} {PENDING}", option(a, "ours"));
        let _ = writeln!(l, "set -g {} {key}", option(a, "at"));
        let _ = writeln!(l, "bind-key -T prefix {key} {{ {} }}", o.cmd);
        put(&mut slots, key, Slot::Taken);
        p.taken.push((i, key.to_owned(), before, keep));
        if !keep {
            p.changed.push(i);
        }
    }
    // A load: a hand-made binding of an old bar on a key no action takes now gets tmux's own back, or it would stay bound to Daneel's
    // commands after an off. The first load after the upgrade, and the first after a rollback to such a bar (records then left), alike.
    if load {
        for (key, slot) in &slots {
            if let Slot::Now(b) = slot
                && hand_made(&b.command)
            {
                match before_daneel(s, key) {
                    s if s.is_empty() => {
                        let _ = writeln!(l, "unbind-key -T prefix {}", escaped_key(key));
                    }
                    s => {
                        l.push_str(&s);
                        l.push('\n');
                    }
                }
            }
        }
    }
    p.changed.sort_unstable();
    p.changed.dedup();
    p.lines = l;
    p
}

/// `text` as a file for tmux's stdin: this user's only, gone from its folder once open (as own.rs's copy_long).
fn input(runtime: Option<&Path>, text: &str) -> std::io::Result<std::fs::File> {
    use std::io::{Seek, Write};
    use std::os::unix::fs::OpenOptionsExt;
    let dir = runtime.map_or_else(std::env::temp_dir, Path::to_path_buf);
    let path = dir.join(format!(
        "daneel-keys-{}-{}",
        std::process::id(),
        daneel_proto::nonce()
    ));
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    let _ = std::fs::remove_file(&path);
    f.write_all(text.as_bytes())?;
    f.rewind()?;
    Ok(f)
}

/// `source-file -` of `text`, never a `\;` chain: a command of about 16 KB or more is refused as an argument, and the tab menu's is 15 KB
/// (40 KB through source-file pass); in a file the lines after a refused one still run, in a chain they do not (measured on 3.8a). Then
/// `then`'s commands, if it went through. Whether it did, what was printed, what tmux said.
fn source(
    socket: &Path,
    runtime: Option<&Path>,
    text: &str,
    then: &[&str],
    deadline: Duration,
) -> Result<(bool, String, String), Error> {
    let file = input(runtime, text)
        .map_err(|e| Error::new(Code::FileWrite, format!("no file for tmux to read: {e}")))?;
    let mut c = std::process::Command::new("tmux");
    c.args(["-N", "-u", "-S"])
        .arg(socket)
        .args(["source-file", "-"])
        .args(then)
        .env_remove("TMUX");
    match daneel_transport::run_with(&mut c, file.into(), deadline, 4 << 20) {
        Ok(f) => Ok((
            f.status.success(),
            String::from_utf8_lossy(&f.stdout).into_owned(),
            String::from_utf8_lossy(&f.stderr).trim().to_owned(),
        )),
        Err(daneel_transport::RunError::Timeout) => {
            Err(Error::new(Code::HostTimeout, "tmux did not answer in time"))
        }
        Err(daneel_transport::RunError::Spawn(e)) => {
            Err(daneel_transport::cannot_run("tmux", None, &e))
        }
        Err(e) => Err(Error::new(Code::Spawn, format!("cannot run tmux: {e:?}"))),
    }
}

/// Held while it lives: of two runs at once (a load and the settings' Apply) each would read before the other wrote. Beside the service's
/// own lock (service.rs `listen`, in the same folder), one a server. None to be had by the deadline: the run goes on without it.
fn lock(runtime: Option<&Path>, socket: &Path, until: Instant) -> Option<std::fs::File> {
    use std::fs::TryLockError;
    let dir = daneel_transport::private_dir(runtime?, "s").ok()?;
    let hash = socket
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    let f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(format!("keys-{hash:016x}.lock")))
        .ok()?;
    loop {
        match f.try_lock() {
            Ok(()) => return Some(f),
            Err(TryLockError::WouldBlock) if Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(5)); // sleep: the other run holds it for three calls to tmux
            }
            Err(_) => return None,
        }
    }
}

/// What `daneel keys apply` reports.
pub struct Applied {
    pub text: String,
    pub json: Value,
    pub outcome: Outcome,
}

/// What a run of `apply` found: the keys bound as wanted, a server where the bar is not loaded (no command to bind), or no server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Bound,
    NotLoaded,
    NoServer,
}

/// The keys `config` gives; with none (a configuration that does not load) the defaults where the server has no key of Daneel's yet, so
/// that prefix g opens the panel that says what is wrong, and nothing where it has.
fn wanted(config: Option<&Config>, s: &Server) -> Option<[Option<String>; 5]> {
    match config {
        Some(c) => {
            let mut w: [Option<String>; 5] = Default::default();
            for (slot, (_, k)) in w.iter_mut().zip(c.prefix_keys.all()) {
                *slot = k.map(str::to_owned);
            }
            Some(w)
        }
        None if s.fresh() => Some(std::array::from_fn(|i| Some(PREFIX[i].1.to_owned()))),
        None => None,
    }
}

/// `daneel keys apply [--load]` on the server of `socket`. `config`: `None` where it does not load. `deadline`: for the whole run, the lock
/// and every call to tmux.
pub fn apply(
    config: Option<&Config>,
    socket: &Path,
    runtime: Option<&Path>,
    load: bool,
    deadline: Duration,
) -> Result<Applied, Error> {
    let until = Instant::now() + deadline;
    let left = || until.saturating_duration_since(Instant::now());
    let _held = lock(runtime, socket, until);
    let nothing = |text: &str, outcome| Applied {
        text: text.to_owned(),
        json: Value::object([("keys", Value::Array(Vec::new()))]),
        outcome,
    };
    let s = match read_until(socket, until) {
        Read::Server(s) => *s,
        // a server that is slow (a busy machine) is not one that is down (a desk's setup under load got "no tmux server answered", exit 3,
        // from a server that was there)
        Read::Late => return Err(Error::new(Code::HostTimeout, "tmux did not answer in time")),
        Read::None => {
            // asked only when nothing answered: a tmux that does not start is not a server that is down
            return match tmux_runs(left()) {
                Some(why) => Err(Error::new(Code::Spawn, format!("cannot run tmux: {why}"))),
                None => Ok(nothing("no tmux server answered\n", Outcome::NoServer)),
            };
        }
    };
    if s.options.iter().all(|o| o.cmd.is_empty()) {
        return Ok(nothing(
            "the bar is not loaded in this tmux server: no key to bind\n",
            Outcome::NotLoaded,
        ));
    }
    let Some(want) = wanted(config, &s) else {
        return Ok(nothing("", Outcome::Bound));
    };
    let p = plan(&s, &want, load);
    let mut failed = String::new();
    if !p.lines.is_empty() {
        let t = table_format();
        let then = [";", "list-keys", "-T", "prefix", "-F", t.as_str()];
        let (ok, out, said) = source(socket, runtime, &p.lines, &then, left())?;
        // a line tmux refused stops the chain: the table is read again by itself
        let table = if ok {
            parse_table(&out)
        } else {
            // a file tmux does not parse is said on stdout, before the table (measured on 3.8a: `-:2: syntax error`), and was not
            // reported at all
            let printed = out.split(RECORD).next().unwrap_or_default().trim();
            failed = if !said.is_empty() {
                said
            } else if !printed.is_empty() {
                printed.to_owned()
            } else {
                "its lines were not taken".to_owned()
            };
            let args = ["list-keys", "-T", "prefix", "-F", t.as_str()];
            daneel_transport::local_tmux_at(socket, &args, left())
                .map(|o| parse_table(&o))
                .unwrap_or_default()
        };
        let mut back = String::new();
        for (i, key, before, kept) in &p.taken {
            let a = PREFIX[*i].0;
            match table.iter().find(|b| b.key == *key) {
                // a refused bind left what was there: not Daneel's; but a kept key had Daneel's binding already, and its records say what
                // to give back (dropped, an off would leave Daneel's binding there and the person's would be lost)
                Some(b) if ok || *kept || before.as_ref() != Some(b) => {
                    let _ = write!(back, "set -g {} ", option(a, "ours"));
                    quoted(&mut back, &b.ours());
                    back.push('\n');
                }
                _ => {
                    for w in ["at", "ours", "was"] {
                        let _ = writeln!(back, "set -gu {}", option(a, w));
                    }
                }
            }
        }
        if !back.is_empty() {
            let (ok, _, said) = source(socket, runtime, &back, &[], left())?;
            if !ok {
                failed.push_str(&said);
            }
        }
    }
    if !failed.is_empty() {
        return Err(Error::new(
            Code::Spawn,
            format!("tmux refused a line: {}", daneel_proto::clean(&failed)),
        ));
    }
    let mut text = String::new();
    let mut rows = Vec::with_capacity(5);
    for (i, (a, _)) in PREFIX.iter().enumerate() {
        let key = want[i].as_deref();
        let changed = p.changed.contains(&i);
        let _ = writeln!(
            text,
            "{a}: {}{}",
            key.unwrap_or("none"),
            if changed { "" } else { " (as it was)" }
        );
        rows.push(Value::object([
            ("action", Value::from(*a)),
            ("key", key.map_or(Value::Null, Value::from)),
            ("changed", Value::Bool(changed)),
        ]));
    }
    Ok(Applied {
        text,
        json: Value::object([("keys", Value::Array(rows))]),
        outcome: Outcome::Bound,
    })
}

/// The server `daneel keys apply` changes: with `--load` (the bar's own line, in if-shell) the one `$TMUX` names, so that a second server
/// that loads the configuration changes only itself, tmux.socket or not; else the one every command speaks to.
pub fn server(config: &Config, load: bool) -> Option<PathBuf> {
    if load
        && let Some(s) = std::env::var_os("TMUX")
            .as_deref()
            .and_then(daneel_transport::tmux_inside)
    {
        return Some(s);
    }
    daneel_transport::local_socket(config)
}

/// `keys apply` after a change of keys.prefix.* (the settings' Apply): `Err` says why tmux does not have it; no server, or one without the
/// bar, is no error (the bar binds them as it loads), and the outcome says which.
pub fn apply_configured(config: &Config, runtime: Option<&Path>) -> Result<Outcome, String> {
    let Some(socket) = server(config, false) else {
        return Ok(Outcome::NoServer);
    };
    apply(
        Some(config),
        &socket,
        runtime,
        false,
        Duration::from_secs(5),
    )
    .map(|a| a.outcome)
    .map_err(|e| e.to_string())
}

/// Why `tmux` does not start from this PATH, or `None` where it does.
fn tmux_runs(deadline: Duration) -> Option<String> {
    let mut c = std::process::Command::new("tmux");
    c.arg("-V");
    match daneel_transport::run_with(&mut c, std::process::Stdio::null(), deadline, 4096) {
        Err(daneel_transport::RunError::Spawn(e)) => Some(e.to_string()),
        _ => None,
    }
}

/// What the clash check says of one action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    pub action: &'static str,
    /// Its configured key.
    pub key: Option<String>,
    /// Whose binding Daneel's shadows: tmux's own or the person's.
    pub shadows: Option<&'static str>,
    pub was: Option<String>,
    /// ours: Daneel's binding is on its key; other: something else was bound there after Daneel; stale: the server has another key for it
    /// (`daneel keys apply`); none: no key, and none bound; off: the bar is not loaded there.
    pub state: &'static str,
    pub lines: Vec<String>,
}

/// A command as a line shows it: no control character, at most 60 columns.
fn shown(command: &str) -> String {
    let clean: String = daneel_proto::clean(command)
        .chars()
        .filter(|c| *c != '\u{fffd}')
        .collect();
    if clean.chars().count() <= 60 {
        return clean;
    }
    let mut cut: String = clean.chars().take(59).collect();
    cut.push('…');
    cut
}

/// `_was` taken apart again (`Bound::line`'s form).
fn was_bound(was: &str) -> Option<Bound> {
    let mut r = was.strip_prefix("bind-key ")?;
    let repeat = match r.strip_prefix("-r ") {
        Some(x) => {
            r = x;
            true
        }
        None => false,
    };
    let mut note = String::new();
    if let Some(x) = r.strip_prefix("-N \"") {
        let mut chars = x.char_indices();
        let mut end = None;
        while let Some((at, c)) = chars.next() {
            match c {
                '\\' => match chars.next() {
                    Some((_, 'n')) => note.push('\n'),
                    Some((_, c)) => note.push(c),
                    None => return None,
                },
                '"' => {
                    end = Some(at);
                    break;
                }
                c => note.push(c),
            }
        }
        r = x[end? + 1..].strip_prefix(' ')?;
    }
    let (key, command) = r.strip_prefix("-T prefix ")?.split_once(' ')?;
    Some(Bound {
        key: key.to_owned(),
        repeat,
        note,
        command: command.to_owned(),
    })
}

/// The clash check of a server's prefix keys against the configured ones: the lines for doctor and `keys check`, each action's state for
/// `--json`. `check` reads the server.
pub fn clashes(s: &Server, keys: &PrefixKeys) -> Vec<Clash> {
    let mut out = Vec::with_capacity(5);
    for (i, (a, key)) in keys.all().enumerate() {
        let o = &s.options[i];
        let mut c = Clash {
            action: a,
            key: key.map(str::to_owned),
            shadows: None,
            was: Some(o.was.clone()).filter(|w| !w.is_empty()),
            state: "ours",
            lines: Vec::new(),
        };
        let at = Some(o.at.as_str()).filter(|a| !a.is_empty());
        if o.cmd.is_empty() {
            c.state = "off";
        } else if key != at {
            c.state = "stale";
            c.lines.push(format!(
                "warn  keys: keys.prefix.{a} is {}, tmux still has {}: daneel keys apply",
                key.unwrap_or("none"),
                at.unwrap_or("none")
            ));
        } else if let Some(k) = key {
            let mine = s.ours(i, k);
            if !mine {
                c.state = "other";
                let now = s.bound(k).map_or_else(String::new, |b| shown(&b.command));
                c.lines.push(format!(
                    "warn  keys: prefix {k} ({a}) is bound to something else after Daneel: {now}"
                ));
            } else if let Some(was) = was_bound(&o.was) {
                let own = stock(k).is_some_and(|t| {
                    t.repeat == was.repeat
                        && t.note == was.note
                        && same_words(t.command, &was.command)
                });
                if own {
                    c.shadows = Some("tmux");
                    let what = if was.note.is_empty() {
                        &was.command
                    } else {
                        &was.note
                    };
                    c.lines.push(format!(
                        "note  keys: prefix {k} ({a}) shadows tmux's own: {}",
                        shown(what)
                    ));
                } else {
                    c.shadows = Some("user");
                    c.lines.push(format!(
                        "warn  keys: prefix {k} ({a}) shadows yours: {}",
                        shown(&was.command)
                    ));
                }
            }
            if mine && (k == s.prefix || k == s.prefix2) {
                c.lines.push(format!(
                    "warn  keys: prefix {k} ({a}) is your prefix key too: pressing it twice no longer sends it"
                ));
            }
        } else {
            c.state = "none";
        }
        out.push(c);
    }
    out
}

/// The clash check's lines (a hint after those of a shadowed key) and `prefix_keys` for `--json`, for doctor, `keys check` and whatever
/// else shows them. No tmux server: no line, an empty list.
pub fn check(config: &Config) -> (Vec<String>, Value) {
    match local(config) {
        Some(s) => said(&clashes(&s, &config.prefix_keys)),
        None => (Vec::new(), Value::Array(Vec::new())),
    }
}

/// What action `i` on `key` hides or would hide, before anything is bound or written (board 41's "shadows": the settings' capture, setup's
/// step 4): tmux's own binding, the person's, the prefix key itself. `clashes` says the same of what is bound; this one of a key not yet
/// applied. Empty: the key is free, or Daneel's already with nothing under it.
pub fn shadows(s: &Server, i: usize, key: &str) -> Vec<String> {
    use daneel_i18n::settings as t;
    let action = PREFIX[i].0;
    let mut out = Vec::new();
    if key == s.prefix || key == s.prefix2 {
        out.push(t::CLASH_PREFIX_KEY.fill(&[&key, &action]).to_string());
    }
    let under = match s.bound(key) {
        // Daneel's of this action: what it hid when apply bound it
        Some(_) if s.is_ours(i, key) => was_bound(&s.options[i].was).map(|b| b.command),
        // Daneel's of another action, which gives it up when this one takes it
        Some(_) if s.daneel_on(key) => None,
        other => other.map(|b| b.command.clone()),
    };
    if let Some(c) = under {
        let text = if stock(key).is_some_and(|st| same_words(st.command, &c)) {
            &t::CLASH_TMUX
        } else {
            &t::CLASH_YOURS
        };
        out.push(text.fill(&[&key, &action, &shown(&c)]).to_string());
    }
    out
}

/// `clashes` as lines and `--json`.
pub fn said(all: &[Clash]) -> (Vec<String>, Value) {
    let mut lines: Vec<String> = all.iter().flat_map(|c| c.lines.iter().cloned()).collect();
    if all.iter().any(|c| c.shadows.is_some()) {
        lines.push("      undo gives it back; another key: daneel settings keys".to_owned());
    }
    let json = all
        .iter()
        .map(|c| {
            Value::object([
                ("action", Value::from(c.action)),
                ("key", c.key.as_deref().map_or(Value::Null, Value::from)),
                ("shadows", c.shadows.map_or(Value::Null, Value::from)),
                ("was", c.was.as_deref().map_or(Value::Null, Value::from)),
                ("state", Value::from(c.state)),
            ])
        })
        .collect();
    (lines, Value::Array(json))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bound(key: &str, command: &str) -> Bound {
        Bound {
            key: key.into(),
            repeat: false,
            note: String::new(),
            command: command.into(),
        }
    }

    #[test]
    fn a_was_line_keeps_its_note_and_reads_back() {
        let b = Bound {
            key: "a".into(),
            repeat: true,
            note: "say \"hi\" $HOME \\x\nnext".into(),
            command: "display-message \"x y\"".into(),
        };
        let l = b.line();
        assert_eq!(
            l,
            "bind-key -r -N \"say \\\"hi\\\" \\$HOME \\\\x\\nnext\" -T prefix a display-message \"x y\""
        );
        assert_eq!(was_bound(&l), Some(b));
        // negative: a note left unterminated is not this form
        assert_eq!(was_bound("bind-key -N \"x -T prefix a y"), None);
    }

    #[test]
    fn a_command_is_shown_clean_and_cut() {
        assert_eq!(
            shown("display-message \u{7}hand\u{1b}[2J"),
            "display-message hand[2J"
        );
        let long = "x".repeat(80);
        let cut = shown(&long);
        assert_eq!(cut.chars().count(), 60);
        assert!(cut.ends_with('…'));
        assert_eq!(shown("short"), "short");
    }

    #[test]
    fn the_stock_table_is_read() {
        assert!(stock_table().len() > 90, "{}", stock_table().len());
        let g = stock("g").expect("g");
        assert_eq!(
            (g.note, g.command),
            ("Move a floating pane", "switch-client -T move")
        );
        assert!(stock("\\$").is_some() && stock("$").is_some() && stock("a").is_none());
        assert_eq!(
            stock_line("g"),
            "bind-key -N \"Move a floating pane\" -T prefix g switch-client -T move"
        );
        assert!(
            stock_line("$")
                .starts_with("bind-key -N \"Rename current session\" -T prefix \\$ command-prompt")
        );
        assert_eq!(stock_line("a"), "");
    }

    #[test]
    fn the_old_hand_made_lines_are_known_and_a_persons_are_not() {
        let p = "/nix/store/9bnx3hirp5bqd730lawj4qrh7fw6j4jk-daneel/bin/daneel";
        let next = format!(
            "run-shell -b \"DANEEL_CLIENT='#{{client_name}}' {p} next >/dev/null 2>&1 || :\""
        );
        assert!(hand_made(&next));
        assert!(!hand_made(&next.replace(" next ", " nxt ")));
        assert!(!hand_made(
            "run-shell -C \"display-popup -E 'daneel panel'\""
        ));
        assert!(!hand_made(&format!("run-shell -b \"{p} next\"")));
    }

    #[test]
    fn after_a_rollback_the_old_bars_keys_are_not_kept_as_the_persons() {
        let old = "/nix/store/9bnx3hirp5bqd730lawj4qrh7fw6j4jk-daneel/bin/daneel";
        let panel = format!(
            "if-shell -F \"#{{e|<|:#{{client_width}},140}}\" {{ run-shell -C \"display-popup -E -E -b rounded -w 80 -e DANEEL_CLIENT=#{{client_name}} '{old} panel'\" }}"
        );
        let next = format!(
            "run-shell -b \"DANEEL_CLIENT='#{{client_name}}' {old} next >/dev/null 2>&1 || :\""
        );
        assert!(hand_made(&panel) && hand_made(&next));
        // this pin's records as its load left them, then a rollback to a bar that binds its keys by hand: g had tmux's own, a nothing, and x
        // (tmux's kill-pane) has an old bar's binding though no action takes it now
        let server = |g: &str, x: &str| {
            let mut s = Server {
                table: vec![bound("g", g), bound("a", &next), bound("x", x)],
                ..Server::default()
            };
            s.options[0] = Options {
                cmd: "cmd0".into(),
                at: "g".into(),
                ours: bound("g", "OURS-panel").ours(),
                was: stock_line("g"),
            };
            s.options[1] = Options {
                cmd: "cmd1".into(),
                at: "a".into(),
                ours: bound("a", "OURS-next").ours(),
                was: String::new(),
            };
            s
        };
        let mut want: [Option<String>; 5] = Default::default();
        want[0] = Some("g".into());
        want[1] = Some("a".into());
        let was = |w: &str| {
            let mut e = String::from("set -g @daneel_key_panel_was ");
            quoted(&mut e, w);
            e.push('\n');
            e
        };
        let p = plan(&server(&panel, &next), &want, true);
        assert!(
            p.lines.contains(&was(&stock_line("g")))
                && p.lines.contains("set -gu @daneel_key_next_was\n")
                && !p.lines.contains("set -g @daneel_key_next_was")
                && p.lines.contains(&format!("\n{}\n", stock_line("x"))),
            "{}",
            p.lines
        );
        // negative: a person's own binding on g and on x after the same records is the person's
        let p = plan(
            &server("display-message mine", "display-message x"),
            &want,
            true,
        );
        assert!(
            p.lines
                .contains(&was("bind-key -T prefix g display-message mine"))
                && !p.lines.contains(&stock_line("x")),
            "{}",
            p.lines
        );
    }

    #[test]
    fn an_old_bars_key_gets_back_what_its_record_kept_and_no_kept_old_binding_stays() {
        let old = "/nix/store/9bnx3hirp5bqd730lawj4qrh7fw6j4jk-daneel/bin/daneel";
        let next = format!(
            "run-shell -b \"DANEEL_CLIENT='#{{client_name}}' {old} next >/dev/null 2>&1 || :\""
        );
        let panel = format!(
            "if-shell -F \"#{{e|<|:#{{client_width}},140}}\" {{ run-shell -C \"display-popup -E -E -b rounded -w 80 -e DANEEL_CLIENT=#{{client_name}} '{old} panel'\" }}"
        );
        assert!(hand_made(&next) && hand_made(&panel));
        let mine = "bind-key -T prefix a display-message mine";
        // next's record: on a, where the person had a binding of their own; then a rollback to a bar that binds a by hand, and now next
        // moves to n: a gets the person's binding back, not tmux's own (nothing)
        let moved = |was: &str| {
            let mut s = Server {
                table: vec![bound("a", &next)],
                ..Server::default()
            };
            s.options[1] = Options {
                cmd: "cmd1".into(),
                at: "a".into(),
                ours: bound("a", "OURS-next").ours(),
                was: was.into(),
            };
            s
        };
        let mut want: [Option<String>; 5] = Default::default();
        want[1] = Some("n".into());
        let p = plan(&moved(mine), &want, true);
        assert!(
            p.lines.contains(&format!("\n{mine}\n"))
                && !p.lines.contains("unbind-key -T prefix a\n"),
            "{}",
            p.lines
        );
        // negative: no binding of the person's in the record: a is unbound, as tmux has it
        let p = plan(&moved(""), &want, true);
        assert!(p.lines.contains("unbind-key -T prefix a\n"), "{}", p.lines);
        // a key kept as Daneel's whose record holds an old bar's binding (written before the rollback rule): tmux's own is kept instead
        let kept = |was: String| {
            let mut s = Server {
                table: vec![bound("g", "OURS-panel")],
                ..Server::default()
            };
            s.options[0] = Options {
                cmd: "cmd0".into(),
                at: "g".into(),
                ours: bound("g", "OURS-panel").ours(),
                was,
            };
            s
        };
        let mut want: [Option<String>; 5] = Default::default();
        want[0] = Some("g".into());
        let line = |w: &str| {
            let mut e = String::from("set -g @daneel_key_panel_was ");
            quoted(&mut e, w);
            e.push('\n');
            e
        };
        let p = plan(&kept(format!("bind-key -T prefix g {panel}")), &want, true);
        assert!(p.lines.contains(&line(&stock_line("g"))), "{}", p.lines);
        // negative: a person's binding in the record is kept as it is
        let p = plan(
            &kept("bind-key -T prefix g display-message mine".into()),
            &want,
            true,
        );
        assert!(
            p.lines
                .contains(&line("bind-key -T prefix g display-message mine")),
            "{}",
            p.lines
        );
    }

    #[test]
    fn a_swap_gives_each_key_its_original() {
        let mut s = Server {
            table: vec![bound("g", "OURS-panel"), bound("a", "OURS-next")],
            ..Server::default()
        };
        for (i, k, was) in [(0, "g", "bind-key -T prefix g G0"), (1, "a", "")] {
            s.options[i] = Options {
                cmd: format!("cmd{i}"),
                at: k.into(),
                ours: bound(k, &format!("OURS-{}", PREFIX[i].0)).ours(),
                was: was.into(),
            };
        }
        let mut want: [Option<String>; 5] = Default::default();
        want[0] = Some("a".into());
        want[1] = Some("g".into());
        let p = plan(&s, &want, false);
        assert!(
            p.lines
                .contains("set -g @daneel_key_next_was \"bind-key -T prefix g G0\"\n")
                && p.lines.contains("set -gu @daneel_key_panel_was\n"),
            "{}",
            p.lines
        );
        // an `_ours` changed by one letter: the key is not Daneel's any more, and nothing is given back
        s.options[0].ours.push('x');
        let p = plan(&s, &want, false);
        assert!(
            !p.lines
                .contains("run-shell -C \"#{@daneel_key_panel_was}\""),
            "{}",
            p.lines
        );
        assert!(
            p.lines
                .contains("set -g @daneel_key_next_was \"bind-key -T prefix g OURS-panel\""),
            "{}",
            p.lines
        );
    }

    /// A server that does not answer within the bound is said so, not as no server: under load the desk's setup got "no tmux server answered"
    /// (exit 3) from `keys apply --load`, which its retry of "in time" does not take. A socket nobody listens on is still no server.
    #[test]
    fn a_server_that_does_not_answer_in_time_is_not_a_missing_one() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let t = daneel_lab::Server::start("keysslow");
        let pid = t.ok(&["display-message", "-p", "#{pid}"]).trim().to_owned();
        let kill = |sig: &str| {
            let st = std::process::Command::new("kill")
                .args([sig, &pid])
                .status()
                .expect("kill");
            assert!(st.success(), "kill {sig}");
        };
        kill("-STOP");
        let got = super::apply(
            None,
            Path::new(t.sock()),
            None,
            true,
            Duration::from_millis(300),
        );
        kill("-CONT");
        match got {
            Err(e) => assert_eq!(e.code, Code::HostTimeout, "{}", e.message),
            Ok(a) => panic!("no error: {}", a.text),
        }
        // no socket, with time or none; a socket whose server is gone (refused at once, so a long bound costs nothing and a slow spawn under
        // load is not taken for a late server): no server, not a slow one
        let gone = t.root().join("nobody");
        let stale = t.root().join("stale");
        drop(std::os::unix::net::UnixListener::bind(&stale).expect("bind"));
        for (socket, bound) in [(&gone, 300), (&gone, 0), (&stale, 5000)] {
            let got = super::apply(None, socket, None, true, Duration::from_millis(bound))
                .expect("no error");
            assert!(
                got.outcome == super::Outcome::NoServer,
                "{} {bound}: {}",
                socket.display(),
                got.text
            );
        }
    }
}
