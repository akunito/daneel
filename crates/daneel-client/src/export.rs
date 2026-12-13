//! `daneel export`: a pane's history into a file of this machine (board Export), with what looks secret taken out unless asked not to.

use daneel_core::config::Config;
use daneel_core::config::Host;
use daneel_core::redact::{Keep, Redactions, Redactor};
use daneel_core::{Code, Error};
use daneel_transport::{local_tmux_bytes, remote_history};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What a file keeps; past it, the oldest lines go.
pub const MAX: usize = 32 << 20;
/// What tmux may print before it is stopped: a history that big is refused, not cut.
const READ_MAX: usize = 64 << 20;
/// 20 000 lines with colours take tmux 66 ms (measured, plan): this is for a loaded machine.
const DEADLINE: Duration = Duration::from_secs(10);
/// Over ssh: the agent stops tmux at 50 s.
const REMOTE_DEADLINE: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Txt,
    Ansi,
}

impl Format {
    pub const NAMES: &str = "txt, ansi";

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "txt" => Some(Format::Txt),
            "ansi" => Some(Format::Ansi),
            _ => None,
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Format::Txt => "txt",
            Format::Ansi => "ansi",
        }
    }
}

pub struct Exported {
    pub bytes: Vec<u8>,
    pub lines: usize,
    pub redactions: Redactions,
    /// The oldest lines were left out to stay under `MAX`.
    pub cut: bool,
    pub window_index: String,
    pub window_name: String,
}

impl Exported {
    /// What the line that says where it went adds: `N lines`, what was redacted, whether the oldest lines were left out.
    pub fn summary(&self) -> String {
        let mut s = format!("{} lines", self.lines);
        if self.redactions.total() > 0 {
            s.push_str(&format!(", {} redacted: ", self.redactions.total()));
            for (i, k) in self.redactions.0.iter().enumerate() {
                if i > 0 {
                    s.push_str(", ");
                }
                s.push_str(k.0);
            }
        }
        if self.cut {
            s.push_str(", the oldest lines left out");
        }
        s
    }
}

/// A pane's history into a new file of `export.dir`, named after the host and its window (the CLI without --out, the menus, the panel).
pub fn save(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    format: Format,
    redact: bool,
) -> Result<(PathBuf, Exported), Error> {
    let e = if host.local {
        local(config, server, pane, format, redact)?
    } else {
        remote(config, host, server, pane, format, redact)?
    };
    let file = file_name(
        &host.name,
        &e.window_name,
        &e.window_index,
        &stamp(),
        format.ext(),
    );
    let path = write_new(&folder(config.open.export_dir.as_deref())?, &file, &e.bytes)?;
    Ok((path, e))
}

/// A pane of this machine's tmux. `server` is PID-START: the same pane number on a server started since is another pane.
pub fn local(
    config: &Config,
    server: &str,
    pane: u32,
    format: Format,
    redact: bool,
) -> Result<Exported, Error> {
    let id = format!("%{pane}");
    // The pane in every session that has its window: tmux would judge it in the session used last, which can be a view of it from another machine
    // (`_dnl_*`, measured on 3.7b), and refuse the user's own pane.
    let only = format!("#{{==:#{{pane_id}},{id}}}");
    let each = daneel_proto::history_row();
    let fence = format!("daneel-history-{}", daneel_proto::nonce());
    // A history over 64 MiB is taken again with fewer lines, newest first kept.
    let mut tries = ["-", "-200000", "-50000", "-10000"].into_iter().peekable();
    let (out, fewer) = loop {
        let from = tries.next().unwrap_or("-10000");
        let mut args = vec![
            "display-message",
            "-p",
            "#{pid}-#{start_time}",
            ";",
            "list-panes",
            "-a",
            "-f",
            &only,
            "-F",
            &each,
            ";",
            "display-message",
            "-p",
            &fence,
            ";",
            "capture-pane",
            "-p",
            "-J",
            "-S",
            from,
        ];
        if format == Format::Ansi {
            args.push("-e");
        }
        args.extend(["-t", &id]);
        match local_tmux_bytes(config, &args, DEADLINE, READ_MAX) {
            Ok(out) => break (out, from != "-"),
            Err(e) if e.code == Code::TooLarge && tries.peek().is_some() => continue,
            Err(e) if e.code == Code::PaneGone => {
                return Err(Error::new(
                    Code::PaneGone,
                    format!("no pane {id} here: {}", e.message),
                ));
            }
            Err(e) => return Err(e),
        }
    };
    parse(&out, &fence, server, &id, "here", fewer, format, redact)
}

/// A pane of another machine, over the user's own ssh login (`daneel-agent history`; never the service's restricted key). The agent's answer ends
/// with a line of the nonce: without it, the answer was cut.
pub fn remote(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    format: Format,
    redact: bool,
) -> Result<Exported, Error> {
    let id = format!("%{pane}");
    let nonce = daneel_proto::nonce();
    let fence = format!("daneel-history-{nonce}");
    let end = format!("\ndaneel-end-{nonce}\n");
    let pane = pane.to_string();
    let ansi = if format == Format::Ansi { "1" } else { "0" };
    let mut tries = ["-", "200000", "50000", "10000"].into_iter().peekable();
    let (mut out, fewer) = loop {
        let from = tries.next().unwrap_or("10000");
        match remote_history(
            config,
            host,
            [server, &pane, ansi, from, &nonce],
            REMOTE_DEADLINE,
            READ_MAX,
        ) {
            Ok(out) => break (out, from != "-"),
            // Over a slow link a whole history takes longer than the deadline before it is too large.
            Err(e)
                if matches!(e.code, Code::TooLarge | Code::HostTimeout)
                    && tries.peek().is_some() =>
            {
                continue;
            }
            Err(e) if e.code == Code::PaneGone => {
                return Err(Error::new(
                    Code::PaneGone,
                    format!("no pane {id} on {}", host.name),
                ));
            }
            Err(e) => return Err(e.at(format!("hosts.{}", host.name))),
        }
    };
    if !out.ends_with(end.as_bytes()) {
        return Err(Error::new(Code::AgentError, "the answer was cut short")
            .at(format!("hosts.{}", host.name)));
    }
    // The text keeps its last newline; the line of the end goes.
    out.truncate(out.len() - end.len() + 1);
    parse(
        &out,
        &fence,
        server,
        &id,
        &format!("on {}", host.name),
        fewer,
        format,
        redact,
    )
}

/// What one tmux call printed: the server's id, the pane's windows (1 where it is the user's own), `fence`, the text.
#[allow(clippy::too_many_arguments)]
fn parse(
    out: &[u8],
    fence: &str,
    server: &str,
    id: &str,
    on: &str,
    fewer: bool,
    format: Format,
    redact: bool,
) -> Result<Exported, Error> {
    let gone = || Error::new(Code::PaneGone, format!("no pane {id} {on}"));
    let fence_at = find_line(out, fence.as_bytes()).ok_or_else(gone)?;
    let head = String::from_utf8_lossy(&out[..fence_at]);
    let body = out.get(fence_at + fence.len() + 1..).unwrap_or_default();
    let mut lines = head.lines();
    let id_now = lines.next().ok_or_else(gone)?;
    // Never shown unless it is an id: something else first is what a login shell printed, and it goes to a terminal.
    if !id_now.split_once('-').is_some_and(|(p, t)| {
        [p, t]
            .iter()
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    }) {
        return Err(Error::new(
            Code::AgentError,
            format!(
                "the answer {on} does not begin as an agent's: does the login shell print something?"
            ),
        ));
    }
    if id_now != server {
        return Err(Error::new(
            Code::PaneGone,
            format!("the tmux server {on} is {id_now}, not {server}: it was started again"),
        ));
    }
    let mut seen = false;
    let mut place = None;
    for l in lines {
        let mut f = l.splitn(3, '\t');
        let (Some(listed), Some(index), Some(name)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        seen = true;
        if listed == "1" {
            place = Some((index.to_owned(), name.to_owned()));
            break;
        }
    }
    let Some((window_index, window_name)) = place else {
        if !seen {
            return Err(gone());
        }
        // A tab that shows another machine's pane: its history is that machine's to give.
        return Err(Error::new(
            Code::Usage,
            format!("{id} shows a pane of another machine: export that one where it runs"),
        ));
    };
    let (bytes, lines, redactions, cut) = render(body, format, redact, MAX, fewer);
    Ok(Exported {
        bytes,
        lines,
        redactions,
        cut: cut || fewer,
        window_index,
        window_name,
    })
}

/// Where the line `fence` starts in `out`.
fn find_line(out: &[u8], fence: &[u8]) -> Option<usize> {
    let mut at = 0;
    loop {
        let rest = out.get(at..)?;
        if rest.starts_with(fence) && rest.get(fence.len()).is_none_or(|c| *c == b'\n') {
            return Some(at);
        }
        at += rest.iter().position(|&c| c == b'\n')? + 1;
    }
}

/// The file's bytes from what tmux printed: every line redacted first, so that a cut never lands inside a key block that would then go unseen; then
/// the newest `max` bytes. `partial`: tmux began the text at a cut (a history over 64 MiB), maybe inside a key. Also the lines, what was taken out,
/// and whether anything was cut.
fn render(
    body: &[u8],
    format: Format,
    redact: bool,
    max: usize,
    partial: bool,
) -> (Vec<u8>, usize, Redactions, bool) {
    let mut r = Redactor::new(
        if format == Format::Ansi {
            Keep::Colours
        } else {
            Keep::Text
        },
        redact,
    );
    if partial {
        r.maybe_in_key();
    }
    let mut bytes = Vec::with_capacity(body.len() + 64);
    let mut rest = body;
    while !rest.is_empty() {
        let n = rest.iter().position(|&c| c == b'\n').unwrap_or(rest.len());
        let mut line = &rest[..n];
        rest = rest.get(n + 1..).unwrap_or_default();
        // -J keeps the blanks a line was drawn with.
        if format == Format::Txt {
            while let [l @ .., b' '] = line {
                line = l;
            }
        }
        if r.line(line, &mut bytes) {
            bytes.push(b'\n');
        }
    }
    // The empty screen below the last line.
    while bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    let (kept, cut) = newest(&bytes, max);
    let from = bytes.len() - kept.len();
    bytes.drain(..from);
    if format == Format::Ansi {
        bytes.extend_from_slice(b"\x1b[0m");
    }
    if !bytes.is_empty() {
        bytes.push(b'\n');
    }
    let lines = bytes.iter().filter(|&&c| c == b'\n').count();
    (bytes, lines, r.found, cut)
}

/// The newest `MAX` bytes, from the start of a line.
fn newest(body: &[u8], max: usize) -> (&[u8], bool) {
    if body.len() <= max {
        return (body, false);
    }
    let from = body.len() - max;
    let start = body[from..]
        .iter()
        .position(|&c| c == b'\n')
        .map_or(body.len(), |n| from + n + 1);
    (&body[start..], true)
}

/// `<host>_<window>_<index>_<YYYYMMDD-HHMMSS>.<ext>`, each part in `[A-Za-z0-9._-]`: host and window names are chosen by others.
pub fn file_name(host: &str, window: &str, index: &str, stamp: &str, ext: &str) -> String {
    let mut name = String::with_capacity(96);
    for (i, part) in [host, window, index, stamp].into_iter().enumerate() {
        if i > 0 {
            name.push('_');
        }
        let start = name.len();
        for c in part.chars().take(64) {
            name.push(
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                    c
                } else {
                    '_'
                },
            );
        }
        if name.len() == start {
            name.push('_');
        }
    }
    // Never a hidden file, never one that reads as an option.
    if name.starts_with(['.', '-']) {
        name.replace_range(..1, "_");
    }
    name.push('.');
    name.push_str(ext);
    name
}

/// Local time, as the board shows it, from `date` (std has no time zones); in UTC with a `Z` if that cannot run.
pub fn stamp() -> String {
    let mut c = std::process::Command::new("date");
    c.arg("+%Y%m%d-%H%M%S");
    if let Ok(f) = daneel_transport::run(&mut c, Duration::from_secs(2), 64)
        && f.status.success()
    {
        let s = String::from_utf8_lossy(&f.stdout).trim().to_owned();
        if s.len() == 15
            && s.bytes().enumerate().all(|(i, b)| {
                if i == 8 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
        {
            return s;
        }
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    utc(secs)
}

/// `YYYYMMDD-HHMMSSZ` (days to a civil date: H. Hinnant's algorithm).
fn utc(secs: u64) -> String {
    let (days, s) = ((secs / 86_400) as i64, secs % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}Z",
        s / 3600,
        s % 3600 / 60,
        s % 60
    )
}

/// `place`, as a menu shows it: under HOME as `~/…` (not made until something is saved).
pub fn place_shown(own: Option<&str>) -> Option<String> {
    let dir = place(own).ok()?.display().to_string();
    let home = std::env::var("HOME").unwrap_or_default();
    Some(match dir.strip_prefix(&home) {
        Some(rest) if home.len() > 1 && rest.starts_with('/') => format!("~{rest}"),
        _ => dir,
    })
}

/// Where `folder` is, made or not: what a menu says ("saved to …"), without making it.
pub fn place(own: Option<&str>) -> Result<PathBuf, Error> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| Error::new(Code::FileWrite, "HOME is not set"))?;
    let dir = match own {
        Some(d) => d
            .strip_prefix("~/")
            .map_or_else(|| PathBuf::from(d), |rest| home.join(rest)),
        None => std::env::var_os("XDG_DOWNLOAD_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| user_dirs(&home))
            .unwrap_or_else(|| home.join("Downloads"))
            .join("daneel"),
    };
    Ok(dir)
}

/// Where exports go: `export.dir` (absolute or `~/…`), else `daneel` in the user's downloads folder (`XDG_DOWNLOAD_DIR`, then `user-dirs.dirs`,
/// then `~/Downloads`); made 0700 and only used when it is a directory of this user that nobody else can use.
pub fn folder(own: Option<&str>) -> Result<PathBuf, Error> {
    let dir = place(own)?;
    let fail = |m: String| Error::new(Code::FileWrite, m);
    if let Some(base) = dir.parent()
        && !base.is_dir()
    {
        std::fs::create_dir_all(base)
            .map_err(|e| fail(format!("cannot create {}: {e}", base.display())))?;
    }
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(fail(format!("cannot create {}: {e}", dir.display()))),
    }
    let m = std::fs::symlink_metadata(&dir)
        .map_err(|e| fail(format!("cannot read {}: {e}", dir.display())))?;
    // Nobody else may use it, and its owner must (a umask of 0277 makes it 0500: measured by the step audit).
    if !m.is_dir() || m.uid() != daneel_sys::uid() || m.permissions().mode() & 0o777 != 0o700 {
        return Err(Error::new(
            Code::FolderNotPrivate,
            format!(
                "{} must be a directory of yours that only you can use",
                dir.display()
            ),
        )
        .human(format!("make it one: chmod 700 {}", dir.display())));
    }
    Ok(dir)
}

/// `XDG_DOWNLOAD_DIR` as xdg-user-dirs writes it, in the user's own language (`~/Descargas`).
fn user_dirs(home: &Path) -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    let text = std::fs::read_to_string(config.join("user-dirs.dirs")).ok()?;
    // The shell that reads it keeps the last one.
    let line = text
        .lines()
        .rev()
        .find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR="))?;
    let v = line.strip_prefix('"')?.strip_suffix('"')?;
    let path = match v.strip_prefix("$HOME/") {
        Some(rest) if !rest.is_empty() => home.join(rest),
        _ if v.starts_with('/') => PathBuf::from(v),
        _ => return None,
    };
    path.components()
        .all(|c| c != std::path::Component::ParentDir)
        .then_some(path)
}

/// A new file in `dir`, 0600, never over one that is there: `-2`, `-3` … before the extension.
pub fn write_new(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, Error> {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    for n in 1..=99 {
        let path = if n == 1 {
            dir.join(name)
        } else {
            dir.join(format!("{stem}-{n}.{ext}"))
        };
        match write_at(&path, bytes) {
            Err(e) if e.code == Code::FileExists => continue,
            r => return r.map(|()| path),
        }
    }
    Err(Error::new(
        Code::FileExists,
        format!("{name} and 98 others like it are in {}", dir.display()),
    )
    .human("move some of them away"))
}

/// A new file, 0600; one that is there (or a link) is left as it is. A write that fails leaves nothing behind.
pub fn write_at(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => Error::new(
                Code::FileExists,
                format!("{} is already there", path.display()),
            )
            .human("choose another name, or move that file away"),
            _ => Error::new(
                Code::FileWrite,
                format!("cannot create {}: {e}", path.display()),
            ),
        })?;
    if let Err(e) = f.write_all(bytes).and_then(|()| f.sync_all()) {
        drop(f);
        let _ = std::fs::remove_file(path);
        return Err(Error::new(
            Code::FileWrite,
            format!("cannot write {}: {e}", path.display()),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_and_as_the_board_has_them() {
        assert_eq!(
            file_name("laptop", "mobile", "4", "20261210-171530", "txt"),
            "laptop_mobile_4_20261210-171530.txt"
        );
        assert_eq!(
            file_name("h", "../../etc/passwd", "1", "s", "txt"),
            "h_.._.._etc_passwd_1_s.txt"
        );
        assert_eq!(
            file_name(".h", "a b\u{1b}[31m", "1", "s", "ansi"),
            "_h_a_b__31m_1_s.ansi"
        );
        assert_eq!(file_name("-x", "", "1", "s", "txt"), "_x___1_s.txt");
        let long = "w".repeat(600);
        assert!(file_name("h", &long, "1", "s", "txt").len() < 100);
        assert_eq!(file_name("h", "café", "1", "s", "txt"), "h_caf__1_s.txt");
    }

    #[test]
    fn utc_dates() {
        assert_eq!(utc(0), "19700101-000000Z");
        assert_eq!(utc(951_782_400), "20000229-000000Z");
        assert_eq!(utc(1_797_067_991), "20261212-093311Z");
    }

    #[test]
    fn newest_keeps_the_end_from_a_line_start() {
        let mut body = Vec::new();
        let mut i = 0u64;
        while body.len() <= MAX + 1000 {
            body.extend_from_slice(format!("line {i}\n").as_bytes());
            i += 1;
        }
        let (kept, cut) = newest(&body, MAX);
        assert!(cut && kept.len() <= MAX);
        assert!(
            kept.starts_with(b"line ") && kept.ends_with(format!("line {}\n", i - 1).as_bytes())
        );
        assert_eq!(newest(b"a\nb\n", MAX), (&b"a\nb\n"[..], false));
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("daneel-export-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir(&d).expect("mkdir");
        d
    }

    #[test]
    fn never_over_a_file_and_only_for_its_owner() {
        let d = scratch("new");
        let a = write_new(&d, "x_1.txt", b"one").expect("first");
        let b = write_new(&d, "x_1.txt", b"two").expect("second");
        assert_eq!(
            (a.file_name().unwrap(), b.file_name().unwrap()),
            ("x_1.txt".as_ref(), "x_1-2.txt".as_ref())
        );
        assert_eq!(std::fs::read(&a).unwrap(), b"one");
        assert_eq!(
            std::fs::metadata(&b).unwrap().permissions().mode() & 0o777,
            0o600
        );
        // A link where the file would go is not followed.
        let target = d.join("elsewhere");
        std::os::unix::fs::symlink(&target, d.join("y.txt")).unwrap();
        assert_eq!(
            write_at(&d.join("y.txt"), b"z").unwrap_err().code,
            Code::FileExists
        );
        assert!(!target.exists());
        for n in 3..=99 {
            std::fs::write(d.join(format!("x_1-{n}.txt")), b"").unwrap();
        }
        assert_eq!(
            write_new(&d, "x_1.txt", b"").unwrap_err().code,
            Code::FileExists
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// The cut comes after redaction: one inside a key block leaves none of it (the step audit measured the body and END lines leaking before).
    #[test]
    fn a_cut_inside_a_key_shows_none_of_it() {
        let begin = concat!("-----BEGIN RSA PRIVATE", " KEY-----");
        let end = concat!("-----END RSA PRIVATE", " KEY-----");
        let body = "MIIEowIBAAKCAQEA0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKL\n".repeat(30);
        let text = format!("before\n{begin}\n{body}{end}\nafter\n");
        for max in [20, 100, 700, 5000] {
            let (bytes, _, found, cut) = render(text.as_bytes(), Format::Txt, true, max, false);
            let got = String::from_utf8(bytes).expect("UTF-8");
            assert!(
                !got.contains("MIIE") && !got.contains("-----END"),
                "{max}: {got}"
            );
            assert!(
                got.ends_with("after\n") && cut == (max < 50),
                "{max}: {got}"
            );
            assert_eq!(found.total(), 1);
        }
    }

    #[test]
    fn the_fence_is_a_whole_line() {
        assert_eq!(find_line(b"a\nF\nb", b"F"), Some(2));
        assert_eq!(find_line(b"xF\nFx\nF", b"F"), Some(6));
        assert_eq!(find_line(b"FF\n", b"F"), None);
    }

    /// Over 64 MiB tmux is asked again for fewer lines, and its text may begin inside a key: those lines go too (step audit).
    #[test]
    fn a_capture_that_begins_inside_a_key() {
        let end = concat!("-----END RSA PRIVATE", " KEY-----");
        let text = format!("MIIEowIBAAKCAQEA0123456789abcdef\nabcdefghijklmn\n{end}\nafter it\n");
        let (bytes, _, found, _) = render(text.as_bytes(), Format::Txt, true, MAX, true);
        let got = String::from_utf8(bytes).expect("UTF-8");
        assert_eq!(got, "«redacted:private_key»\nafter it\n");
        assert_eq!(found.total(), 1);
        // Not when the capture is whole: there, a line like that is just a line.
        let (bytes, _, _, _) = render(b"abcdefghijklmn\nafter it\n", Format::Txt, true, MAX, false);
        assert_eq!(bytes, b"abcdefghijklmn\nafter it\n");
    }
}
