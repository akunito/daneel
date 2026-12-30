//! Test-only: private tmux servers and lab roots; owns the workspace-level integration tests in `tests/`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

mod capture;
mod fakes;
mod golden;
mod hostile;
mod hosts;
pub mod prop;
mod wait;

pub use capture::parse_capture;
pub use fakes::{OUTPUT_COUNT, as_agent_in, redraws_then_quiet, spins_then_stops};
pub use golden::{check_golden, check_goldens, frame_text, golden};
pub use hosts::{Frozen, Hosts, sshd};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

pub use hostile::{acts, hostile};
pub use wait::{try_until, until};

/// Where `text` names that prefix key, as the help, the toasts and the settings write it: `prefix KEY` with neither a letter, a digit nor `-`
/// on either side (`prefix a` is not in `prefix ab` nor in `prefix C-a`). For the tests that look for a default key in what is drawn with
/// other keys.
pub fn names_prefix_key(text: &str, key: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '-');
    let want = format!("prefix {key}");
    text.match_indices(&want).any(|(at, _)| {
        !word(text[..at].chars().next_back()) && !word(text[at + want.len()..].chars().next())
    })
}

/// A program for a test to run, written and made executable by another process: a file this process held open for writing was "Text file
/// busy" (ETXTBSY) to an exec while another test thread's fork still had a copy of that descriptor, until that child's own exec (Linux; the
/// gate, 1 of 1: ssh.rs view_only_asks_for_look_and_hears_its_endings found its fake ssh never ran; inferred, not caught in the act).
pub fn write_program(path: &Path, text: &str) {
    use std::io::Write as _;
    let mut c = Command::new("sh")
        .args(["-c", "cat >\"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("sh");
    c.stdin
        .take()
        .expect("stdin")
        .write_all(text.as_bytes())
        .expect("write the program");
    assert!(c.wait().expect("wait").success(), "{}", path.display());
}

/// A program copied for a test to run (a shell under another name), by `cp`: as write_program.
pub fn copy_program(from: &Path, to: &Path) {
    // as write_program: the copy's write descriptor is a child's, never in the test process for another thread's fork to hold
    let ok = Command::new("cp")
        .arg("--")
        .arg(from)
        .arg(to)
        .status()
        .is_ok_and(|s| s.success());
    assert!(ok, "copy {} to {}", from.display(), to.display());
}

pub const LIB: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lab/tmux-lab.sh");

/// Makes the pane of a window the view of `HOST/SERVER/PANE`, as `daneel` opens one: started by `… view HOST SERVER PANE`, with the options of its
/// window. The options alone are no view (a tab whose view has ended beside a pane of here), and three tests that set only those went red for it.
pub fn view_tab(tmux: impl Fn(&[&str]) -> String, window: &str, target: &str) {
    let words: Vec<&str> = target.split('/').collect();
    let [host, server, pane] = words[..] else {
        panic!("not HOST/SERVER/PANE: {target}")
    };
    // the word after the script is sh's $0: the command is then `… daneel view HOST SERVER PANE`
    let sleep = ["/bin/sh", "-c", "exec sleep 1000", "daneel"];
    let respawn = ["respawn-pane", "-k", "-t", window];
    tmux(&[&respawn[..], &sleep, &["view", host, server, pane]].concat());
    let set = ["set-option", "-w", "-t", window];
    tmux(&[&set[..], &["@daneel_host", host]].concat());
    tmux(&[&set[..], &["@daneel_target", target]].concat());
}

/// A skip never counts as green: CI sets DANEEL_REQUIRE_TMUX=1 so a missing tmux fails instead.
pub fn tmux_present() -> bool {
    let found = Command::new("tmux")
        .arg("-V")
        .output()
        .is_ok_and(|o| o.status.success());
    if !found {
        assert!(
            std::env::var_os("DANEEL_REQUIRE_TMUX").is_none(),
            "DANEEL_REQUIRE_TMUX is set but tmux is not on PATH"
        );
        eprintln!("skipped: tmux not on PATH");
    }
    found
}

/// A PATH without the folders that hold a real agent program (claude, opencode, codex): a lab pane, or anything a test starts, never finds the
/// developer's real one (hosts.rs `tools` does the same for the hosts, with daneel too). What the lab needs must be left: said here, not as a
/// test that fails for no reason it gives.
pub fn no_agents(path: &std::ffi::OsStr) -> std::ffi::OsString {
    let agent = |d: &Path| {
        ["claude", "opencode", "codex"]
            .iter()
            .any(|p| d.join(p).exists())
    };
    let kept: Vec<PathBuf> = std::env::split_paths(path).filter(|d| !agent(d)).collect();
    for tool in ["tmux", "sh"] {
        assert!(
            kept.iter().any(|d| d.join(tool).exists())
                || !std::env::split_paths(path).any(|d| d.join(tool).exists()),
            "the lab's PATH lost {tool}: it was in a folder with claude, opencode or codex"
        );
    }
    std::env::join_paths(kept).expect("PATH")
}

/// A fake agent in `dir`: bash under the name claude, which tmux on Linux shows as `pane_current_command` (argv[0]'s base name: measured with `exec -a` in tests/open.rs a_seen_agent_stays_a_row…, not by this link, which names the process the same).
/// Not /bin/sh: in the flake's sandbox that is busybox, which picks its applet by that name and ends at once (20 red slow rounds). Never
/// on a PATH: a bare `claude` is never this, nor the developer's real one in a test.
pub fn fake_agent(dir: &Path) -> PathBuf {
    let claude = dir.join("claude");
    let bash = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .map(|d| d.join("bash"))
        .find(|p| p.is_file())
        .expect("bash on PATH");
    std::fs::create_dir_all(dir).expect("mkdir");
    // made once: another caller may have made it meanwhile
    match std::os::unix::fs::symlink(bash, &claude) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => panic!("symlink {}: {e}", claude.display()),
    }
    claude
}

/// The environment of whatever the lab starts (a tmux server, and so every pane in it; a script that starts one): its own HOME and XDG base
/// directories under `root`, never the developer's. Found 2026-12-12 (scripts/check-lab-hermetic): an interactive shell in a lab pane appended
/// to the real ~/.bash_history. From the rest only what finds programs and draws text. English, whatever the developer's locale: ui.lang
/// `auto` takes LC_ALL, LC_MESSAGES, LANG in that order, so LC_MESSAGES=C, and an LC_ALL becomes the LC_CTYPE it stood for (tmux draws
/// UTF-8 by LC_ALL, LC_CTYPE, LANG); a test of a language sets ui.lang.
pub fn lab_env<'c>(c: &'c mut Command, root: &Path) -> &'c mut Command {
    lab_env_from(c, root, |k| std::env::var_os(k))
}

/// `lab_env` from another environment than this process's (a test of the English pin: set_var is unsafe in edition 2024).
pub fn lab_env_from<'c>(
    c: &'c mut Command,
    root: &Path,
    get: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> &'c mut Command {
    let home = root.join("home");
    let _ = std::fs::create_dir_all(&home);
    c.env_clear();
    for k in ["LANG", "LC_CTYPE", "TZ", "TMPDIR"] {
        if let Some(v) = get(k) {
            c.env(k, v);
        }
    }
    if let Some(v) = get("PATH") {
        c.env("PATH", no_agents(&v));
    }
    // what LC_ALL set (characters, numbers, dates) stays set by LANG and LC_CTYPE; only messages are English (audit: a bash printf in a
    // lab pane would have taken LANG's decimal comma)
    if let Some(v) = get("LC_ALL").filter(|v| !v.is_empty()) {
        c.env("LANG", &v).env("LC_CTYPE", v);
    }
    c.env("LC_MESSAGES", "C");
    // tmux's own places for a server, and the runtime dir: the lab's, empty. A daneel with no tmux.socket looks there for a server and finds
    // none, never the developer's (24 Dec: a probe outside this helper, with no tmux.socket, wrote on the live server; tmux's fallback
    // /tmp/tmux-UID/default is the live one where tmux keeps its stock place)
    let run = root.join("run");
    let _ = std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&run);
    c.env("TMUX_TMPDIR", &run).env("XDG_RUNTIME_DIR", &run);
    c.env("SHELL", "/bin/sh")
        .env("TERM", "xterm-256color")
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        // exports go to the downloads folder (export.rs place): the lab's, said outright, never the developer's (an audit's probe outside
        // this helper wrote two files to the real ~/Downloads/daneel)
        .env("XDG_DOWNLOAD_DIR", home.join("Downloads"))
        // Claude Code's transcripts, which the service reads (usage.rs): the lab's, empty unless a test writes some, never the developer's
        .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
        .env("HOME", home)
}

/// The roots of this process's live LabRoots (`new`).
static LIVE: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// A lab root private to one test (cargo runs tests in parallel; the leak check of one must not see another's servers).
/// Drop stops every server left in it and removes it, also when the test panics. A root made by `new` holds a lock on its `.run` for its
/// life: a run killed outright (a timeout, SIGKILL) never reaches Drop and its servers lived on for days (27 Dec: 16 servers of 3 runs,
/// 9.2 GB of folders with probes'), and the next run's `sweep` knows them by that lock being free.
pub struct LabRoot(
    PathBuf,
    #[allow(
        dead_code,
        reason = "held, not read: the lock on the root's .run lasts as long as it"
    )]
    Option<std::fs::File>,
);

/// How long a folder of the lab without a `.run` (a shell lab of tmux-lab.sh, a probe's mktemp, a root of before) is left: older is a leftover.
const LEFT_FOR: std::time::Duration = std::time::Duration::from_secs(48 * 3600);

/// The root made and its `.run` locked, for as long as the File lives: by a name of this process's first, locked, then renamed, so that no
/// sweep ever sees a `.run` that is free before its owner holds it. std's File is close-on-exec: no tmux server this run starts holds it.
fn hold(root: &Path) -> Option<std::fs::File> {
    std::fs::create_dir_all(root).ok()?;
    let tmp = root.join(format!(".run.{}", std::process::id()));
    let f = std::fs::File::create(&tmp).ok()?;
    f.try_lock().ok()?;
    std::fs::rename(&tmp, root.join(".run")).ok()?;
    Some(f)
}

/// Every folder of `base` that no run holds goes, its servers first, each by its own socket (dtl_stop: only a server started on that path,
/// and a socket that is no tmux server's only removed): one whose `.run` can be locked (its run is gone), one without a `.run` untouched for
/// `left_for`. Never a lab that `daneel-lab up` keeps for a person (a `daneel-lab-current*` pointer names it), nor a folder whose run lives.
pub(crate) fn sweep(base: &Path, left_for: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    let entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    // by the folder's name: a pointer written canonical (/private/tmp on macOS, as adopt makes it) names the same folder (audit)
    let kept: Vec<std::ffi::OsString> = entries
        .iter()
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("daneel-lab-current"))
        })
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .filter_map(|t| Path::new(t.trim()).file_name().map(ToOwned::to_owned))
        .collect();
    for dir in entries {
        let Some(name) = dir.file_name() else {
            continue;
        };
        if !dir.is_dir() || dir.is_symlink() || kept.iter().any(|k| k == name) {
            continue;
        }
        let lock = std::fs::File::open(dir.join(".run")).ok();
        let gone = match &lock {
            Some(f) => f.try_lock().is_ok(),
            // only a lab root, of now (`short`) or of before (`<name>-<pid>`): the base holds cargo targets and agents' TMPDIRs too, which
            // a 48 h rule on the top folder's time would delete under a live build (audit)
            None if !lab_root_name(name) => false,
            None => std::fs::metadata(&dir)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age > left_for),
        };
        // Drop's own way: tmux's sockets only, and the folder kept when a server is not stopped (without its socket it could not be found
        // again: the audit found the first version removing it all the same)
        if gone {
            drop(LabRoot(dir, None));
        }
        drop(lock);
    }
}

/// A lab root's name: `abc-0f3a9c` (`short`), or `<name>-<pid>` of the roots before it.
fn lab_root_name(name: &std::ffi::OsStr) -> bool {
    let Some(n) = name.to_str() else {
        return false;
    };
    let Some((head, tail)) = n.rsplit_once('-') else {
        return false;
    };
    let short = tail.len() == 6
        && tail.bytes().all(|b| b.is_ascii_hexdigit())
        && (1..=3).contains(&head.len());
    let old = !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit());
    (short || old) && head.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// A lab root's last part: the name's first 3 characters (to tell roots apart by eye) and 6 hex digits of the whole name and the process:
/// 10 characters, so `/tmp/dt-<uid>/<it>/r/daneel/c` stays at most 40 bytes with a uid of 4 digits and at most 7 (Linux's default range).
/// FNV-1a 64, folded: two names of one binary that collide would meet LabRoot::new's "in use" check, never share a root silently.
fn short(name: &str, pid: u32) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.bytes().chain(pid.to_le_bytes()) {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    let head: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(3)
        .collect();
    format!("{head}-{:06x}", (h ^ (h >> 24) ^ (h >> 48)) & 0xff_ffff)
}

impl LabRoot {
    /// Refuses a name that a lab of this test binary still has: two tests of one file with one name shared a folder, and the end of one
    /// stopped the other's servers ("server exited unexpectedly", 2026-12-22: a Desk "opeek" of two tests).
    #[track_caller]
    pub fn new(name: &str) -> Self {
        let root = Self::place(name);
        let mut live = LIVE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert!(
            !live.contains(&root),
            "lab root {name:?} is in use by another test of this binary: give each test a name of its own"
        );
        live.push(root.clone());
        drop(live);
        static SWEPT: std::sync::Once = std::sync::Once::new();
        if let Some(base) = root.parent() {
            // a panic in the sweep (a spawn refused under load) would poison the Once and every later new() of this binary (audit)
            SWEPT.call_once(|| {
                let _ = std::panic::catch_unwind(|| sweep(base, LEFT_FOR));
            });
        }
        let held = hold(&root);
        LabRoot(root, held)
    }

    /// Where `new(name)` puts its root, without owning it (a LabRoot removes its folder when dropped). Its last part is short whatever the
    /// test's name: the service shares one ssh connection a host only when its control dir (`<root>/r/daneel/c`) leaves room for ssh's socket
    /// name, 40 bytes on Linux (transport ssh.rs `control_dir`), and with `<name>-<pid>` any name past 8 characters gave tests with no shared
    /// connection at all, unlike the service of a person (27 Dec: most service tests, and a renewal fault they could not see).
    pub fn place(name: &str) -> PathBuf {
        Self::place_for(name, std::process::id())
    }

    /// Where the process `pid` puts the root `name` (`daneel-lab up`'s, as a test sees it from outside): the name is hashed with the pid
    /// (`short`), so no one else can build it.
    pub fn place_for(name: &str, pid: u32) -> PathBuf {
        let uid = daneel_sys::uid();
        let base = match std::fs::metadata("/tmp") {
            Ok(m) if m.is_dir() && !m.permissions().readonly() => PathBuf::from("/tmp"),
            _ => std::env::temp_dir(),
        };
        base.join(format!("dt-{uid}")).join(short(name, pid))
    }

    /// The root a lab made earlier (`daneel-lab up`), to drop it, which stops its servers and removes it: only one of this user's lab roots,
    /// `/tmp/dt-<uid>/<name>`, never anything else.
    pub fn adopt(path: &Path) -> Result<Self, String> {
        let base = Path::new("/tmp").join(format!("dt-{}", daneel_sys::uid()));
        // macOS: /tmp is a link to /private/tmp, and the path is canonical (audit)
        let base = base.canonicalize().unwrap_or(base);
        let real = path
            .canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        match real.strip_prefix(&base) {
            Ok(rest) if rest.components().count() == 1 && real.is_dir() => Ok(LabRoot(real, None)),
            _ => Err(format!(
                "{} is not a lab root under {}",
                path.display(),
                base.display()
            )),
        }
    }

    /// Runs `script` under `sh` with the lab library sourced and DANEEL_LAB_ROOT set to this root.
    pub fn sh(&self, script: &str) -> Output {
        let mut c = Command::new("sh");
        lab_env(&mut c, &self.0)
            .arg("-c")
            .arg(format!(". \"$DTL_LIB\"\n{script}"))
            .env("DTL_LIB", LIB)
            .env("DANEEL_LAB_ROOT", &self.0)
            // the starter of its servers is this test process, not the `sh -c` that ends at once (tmux-lab.sh dtl_sweep)
            .env("DTL_OWNER", std::process::id().to_string())
            .output()
            .expect("spawn sh")
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for LabRoot {
    fn drop(&mut self) {
        // the name is free once the folder is gone (audit: freed first, a new root of that name had its servers stopped by this drop)
        let free = |root: &Path| {
            LIVE.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .retain(|r| r != root);
        };
        if !self.0.is_dir() {
            free(&self.0);
            return;
        }
        // Only tmux's own sockets (`s.*` from dtl_start, `tmux` of a fake host, `default` of a machine): a directory may hold ssh's too.
        let out = self.sh(
            r#"rc=0; for s in $(find "$DANEEL_LAB_ROOT" -type s \( -name 's.*' -o -name tmux -o -name default \)); do dtl_stop "$s" || rc=1; done; exit $rc"#,
        );
        if out.status.success() {
            let _ = std::fs::remove_dir_all(&self.0);
            free(&self.0);
        } else {
            // kept, with a server in it: its name stays taken
            // Without its socket a surviving server could not be found again.
            eprintln!(
                "lab root {} kept: {}",
                self.0.display(),
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
}

#[track_caller]
pub fn assert_ok(out: &Output) {
    assert!(
        out.status.success(),
        "exit {:?}\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[track_caller]
pub fn assert_fails_with(out: &Output, needle: &str) {
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains(needle),
        "expected failure mentioning {needle:?}; exit {:?}\nstderr:\n{err}",
        out.status.code()
    );
}

/// A private tmux server in its own lab root; stopped and removed on drop, also on panic.
pub struct Server {
    root: LabRoot,
    sock: String,
}

/// tmux's command that types keys, named once: tests/guards.rs counts each one, and every press of the lab goes through press_once.
const SEND: &str = "send-keys";

/// `Server::press_when` and `Hosts::press_when`: one place sends the keys, which the guard of blind presses counts as this file's one.
#[track_caller]
pub(crate) fn press_when(
    tmux: impl Fn(&[&str]) -> String,
    pane: &str,
    when: &str,
    keys: &[&str],
) -> String {
    assert!(!when.trim().is_empty(), "press_when waits for nothing");
    press_once(tmux, pane, &format!("{when:?}"), |t| t.contains(when), keys)
}

/// The keys once `ready` holds for the pane's screen (`what` says what that is, for a failure); returns that screen.
#[track_caller]
fn press_once(
    tmux: impl Fn(&[&str]) -> String,
    pane: &str,
    what: &str,
    ready: impl Fn(&str) -> bool,
    keys: &[&str],
) -> String {
    let seen = until(
        &format!("{what} on {pane}"),
        Duration::from_secs(5),
        Duration::from_millis(5),
        || {
            let got = tmux(&["capture-pane", "-p", "-t", pane]);
            if ready(&got) { Ok(got) } else { Err(got) }
        },
    );
    tmux(&[&[SEND, "-t", pane], keys].concat());
    seen
}

/// The top left corner of a popup's frame and the side under it, for each popup-border-lines that draws a line (`display-popup -b`): single,
/// rounded, heavy, double. `simple` (`+`), `padded`, `none` and `-B` draw none: a popup of those needs another sign that it is gone.
const POPUP_CORNERS: [(char, char); 4] = [('┌', '│'), ('╭', '│'), ('┏', '┃'), ('╔', '║')];

/// Whether a capture has a popup's frame on it: a top left corner with its side under it, in the same column.
pub fn popup_frame(screen: &str) -> bool {
    let mut lines = screen.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(below) = lines.peek() else {
            return false;
        };
        for (at, c) in line.char_indices() {
            let Some(&(_, side)) = POPUP_CORNERS.iter().find(|p| p.0 == c) else {
                continue;
            };
            let column = daneel_term::columns(&line[..at]);
            let mut x = 0;
            let under = below.chars().find(|ch| {
                let here = x;
                x += daneel_term::columns(ch.encode_utf8(&mut [0; 4]));
                here >= column
            });
            if under == Some(side) {
                return true;
            }
        }
    }
    false
}

/// Whether a capture has none of those corners at all: stricter than `!popup_frame`, which a wide character beside the popup could fool. A
/// popup stays up, its frame drawn, until tmux reaps its job, a moment after its program ended; a key sent meanwhile goes to the popup and is
/// lost (tmux 3.8a, measured 2026-12-21: red once in a loaded gate, green on retry, with only the program's text waited for). Measured
/// 2026-12-26 on the palette's popup with `; sleep 0.5` after it: after Escape its text stayed 0.53 s, then the frame alone 0.5 s more. A
/// popup's title (-T) is on its frame and goes with it: a wait for the title is one for the frame (the settings popup: both gone in the same
/// poll). Text beside the popup is no sign: the settings popup left the shell's `$` on the screen the whole time; open.rs's palette covers its
/// `$` with the frame's top line (`sh-┌───`), which only made a wait for `$` a wait for the frame by chance.
pub fn no_popup(screen: &str) -> bool {
    !screen.contains(|c| POPUP_CORNERS.iter().any(|p| p.0 == c))
}

impl Server {
    pub fn start(name: &str) -> Self {
        let root = LabRoot::new(name);
        let out = root.sh("dtl_start");
        assert_ok(&out);
        let sock = String::from_utf8(out.stdout).expect("utf-8 socket");
        Server {
            sock: sock.trim().to_owned(),
            root,
        }
    }

    /// `LabRoot::sh` in this server's root.
    pub fn sh(&self, script: &str) -> Output {
        self.root.sh(script)
    }

    pub fn sock(&self) -> &str {
        &self.sock
    }

    pub fn root(&self) -> &Path {
        self.root.path()
    }

    /// A pane's command that runs `script` under this server's fake agent (`fake_agent`), which stays in front while it runs (`Hosts::as_agent`).
    pub fn as_agent(&self, script: &str) -> String {
        as_agent_in(&self.root().join("agent-bin"), script)
    }

    pub fn command(&self) -> Command {
        let mut c = Command::new("tmux");
        lab_env(&mut c, self.root.path()).args(["-S", &self.sock]);
        c
    }

    pub fn tmux(&self, args: &[&str]) -> Output {
        self.command().args(args).output().expect("spawn tmux")
    }

    /// Runs a tmux command that must succeed; returns its stdout without the final newline.
    #[track_caller]
    pub fn ok(&self, args: &[&str]) -> String {
        let out = self.tmux(args);
        assert_ok(&out);
        String::from_utf8_lossy(&out.stdout)
            .trim_end_matches('\n')
            .to_owned()
    }

    /// Keys for a pane, once `when` is on its screen: what the program shows when it is ready for them. A key sent before that went nowhere, or
    /// to the wrong place, in at least five tests that were red only on a slow machine (audit of 2026-12-21, R7). Returns that screen.
    #[track_caller]
    pub fn press_when(&self, pane: &str, when: &str, keys: &[&str]) -> String {
        press_when(|a| self.ok(a), pane, when, keys)
    }

    /// As `press_when`, then `more` once tmux has waited `pause` seconds itself (`run-shell -d`), in the same tmux call: a hand's second click
    /// after its first, with no round trip of this process between the two that a busy machine could stretch.
    pub fn press_when_then(
        &self,
        pane: &str,
        when: &str,
        keys: &[&str],
        pause: &str,
        more: &[&str],
    ) -> String {
        let all = [
            keys,
            &[";", "run-shell", "-d", pause, ";", SEND, "-t", pane],
            more,
        ]
        .concat();
        press_when(|a| self.ok(a), pane, when, &all)
    }

    /// As `press_when`, once `ready` holds for the screen (`what` names that screen, for a failure): for a screen a text alone does not tell
    /// from another, as a menu item that reaches all its rows, told from the same item followed by `  1 of 2`.
    #[track_caller]
    pub fn press_where(
        &self,
        pane: &str,
        what: &str,
        ready: impl Fn(&str) -> bool,
        keys: &[&str],
    ) -> String {
        press_once(|a| self.ok(a), pane, what, ready, keys)
    }

    /// Keys for a client whose screen `pane` shows, once no popup's frame is on it (and something is): the next key after a popup closed,
    /// which a popup still closing would take. Waiting for the popup's text to go is not enough (its program ends first), nor for something
    /// beside the popup. Pair it with `popup`, which asserts that the popup draws the frame waited for here.
    #[track_caller]
    pub fn press_when_no_popup(&self, pane: &str, keys: &[&str]) -> String {
        let ready = |t: &str| !t.trim().is_empty() && no_popup(t);
        press_once(|a| self.ok(a), pane, "no popup frame", ready, keys)
    }

    /// Waits for `what` on `pane`, in a popup, and asserts that the popup has a frame: the sign that `press_when_no_popup` waits to see go, which
    /// it would see at once for a popup that draws none. Returns that screen.
    #[track_caller]
    pub fn popup(&self, pane: &str, what: &str) -> String {
        let seen = self.wait(&["capture-pane", "-p", "-t", pane], |t| t.contains(what));
        assert!(
            popup_frame(&seen),
            "no popup frame around {what:?}:\n{seen}"
        );
        seen
    }

    /// As `press_when`, for a press that tmux may refuse: its output, once `when` is on the screen.
    #[track_caller]
    pub fn try_press_when(&self, pane: &str, when: &str, keys: &[&str]) -> Output {
        let pressed = std::cell::RefCell::new(None);
        press_when(
            |a| {
                if a.first() == Some(&"capture-pane") {
                    return self.ok(a);
                }
                *pressed.borrow_mut() = Some(self.tmux(a));
                String::new()
            },
            pane,
            when,
            keys,
        );
        pressed.into_inner().expect("pressed")
    }

    /// Polls a tmux command until its output satisfies `pred` (frames and hooks are asynchronous); panics with the last output after 5 s.
    #[track_caller]
    pub fn wait(&self, args: &[&str], pred: impl Fn(&str) -> bool) -> String {
        let what = format!("tmux {args:?} to match");
        until(
            &what,
            Duration::from_secs(5),
            Duration::from_millis(5),
            || {
                let got = self.ok(args);
                if pred(&got) {
                    Ok(got)
                } else {
                    Err(format!("{got:?}"))
                }
            },
        )
    }
}

#[cfg(test)]
mod popups {
    use super::{no_popup, popup_frame};

    #[test]
    fn each_drawn_frame_is_one() {
        for (corner, side) in [('┌', '│'), ('╭', '│'), ('┏', '┃'), ('╔', '║')] {
            let screen = format!("$ ls\n  {corner}──────\n  {side} esc close\n  {side}\n");
            assert!(popup_frame(&screen), "{screen}");
            assert!(!no_popup(&screen), "{screen}");
        }
        // a wide character beside the popup: the side is in the corner's column, not at its character's place
        assert!(popup_frame("abcd┌──\n日本│ x\n"));
        assert!(!popup_frame("ab┌──\n日本│ x\n"));
    }

    #[test]
    fn what_is_no_frame_is_none() {
        // a pane's border, text, a corner whose side is elsewhere or of another kind, a corner on the last line
        for screen in [
            "",
            "$ ls\nfile │ other\n",
            "a ┌─\nb  │\n",
            "a ┏─\na │\n",
            "a\nb ╭─",
            "+-----+\n| x   |\n",
        ] {
            assert!(!popup_frame(screen), "{screen:?}");
        }
        assert!(no_popup("$ ls\nfile │ other ├ ┼\n"));
        assert!(!no_popup("x ╭"));
    }
}

#[cfg(test)]
mod roots {
    use super::{LabRoot, short, sweep};
    use std::path::Path;

    /// The sweep a run makes at its start: a folder whose run was killed outright goes, its tmux server ended by its socket; the folder of a
    /// live run stays, and so does its server; a folder without a `.run` stays while it is younger than the limit; a lab that `daneel-lab up`
    /// keeps (its pointer names it) stays whatever its age. In a base of the test's own, never /tmp/dt-<uid> itself.
    #[test]
    fn a_run_killed_outright_is_swept_by_the_next_and_a_live_one_never() {
        let base = LabRoot::new("sweep-base");
        let base = base.path().to_path_buf();
        std::fs::create_dir_all(&base).expect("mkdir");
        let dead = base.join("dead");
        std::fs::create_dir_all(&dead).expect("mkdir");
        // a run that holds its lock, as a test process does: util-linux's flock on the folder's .run
        // -o: the lock is flock's alone, not its sleep's (without it the sleep held it after flock was killed: measured)
        let mut run = std::process::Command::new("flock")
            .arg("-o")
            .arg(dead.join(".run"))
            .args(["sleep", "60"])
            .spawn()
            .expect("spawn flock");
        crate::until(
            "the run holds its lock",
            std::time::Duration::from_secs(10),
            std::time::Duration::from_millis(20),
            || match std::fs::File::open(dead.join(".run")).map(|f| f.try_lock().is_err()) {
                Ok(true) => Ok(()),
                other => Err(format!("{other:?}")),
            },
        );
        let r = LabRoot(dead.clone(), None);
        let out = r.sh("dtl_start");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        std::mem::forget(r);
        let sock = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        let alive = || {
            std::process::Command::new("tmux")
                .args(["-S", &sock, "display-message", "-p", "x"])
                .output()
                .is_ok_and(|o| o.status.success())
        };
        assert!(alive(), "no server on {sock}");
        let fresh = base.join("fre-0a1b2c");
        let target = base.join("b2-target");
        std::fs::create_dir_all(&target).expect("mkdir");
        std::fs::create_dir_all(&fresh).expect("mkdir");
        let kept = base.join("kept-up");
        std::fs::create_dir_all(&kept).expect("mkdir");
        std::fs::write(
            base.join("daneel-lab-current-x"),
            kept.to_str().expect("utf-8"),
        )
        .expect("pointer");
        // the run lives: nothing of it goes
        sweep(&base, super::LEFT_FOR);
        assert!(dead.is_dir() && alive(), "a live run's folder was touched");
        assert!(fresh.is_dir() && kept.is_dir());
        // the run killed outright: its folder and its server go at the next sweep
        let _ = run.kill();
        let _ = run.wait();
        sweep(&base, super::LEFT_FOR);
        assert!(!dead.exists(), "a dead run's folder stayed");
        assert!(!alive(), "a dead run's server lives on");
        assert!(fresh.is_dir(), "a young folder without .run went");
        // past the limit (here 0): a folder without .run goes; up's lab stays
        sweep(&base, std::time::Duration::ZERO);
        assert!(!fresh.exists() && kept.is_dir());
        // what is no lab root (a cargo target, an agent's TMPDIR) is never the sweep's, whatever its age
        assert!(target.is_dir(), "a folder that is no lab root went");
        assert!(
            super::lab_root_name("abc-0f3a9c".as_ref())
                && super::lab_root_name("linebash-682838".as_ref())
        );
        assert!(
            !super::lab_root_name("b2-target".as_ref())
                && !super::lab_root_name("fk-claude".as_ref())
        );
    }

    /// Every test's control dir leaves room for ssh's socket: the longest names in use and longer, two names apart, the root in /tmp/dt-<uid>.
    #[test]
    fn a_roots_control_dir_is_short_whatever_the_name() {
        for name in [
            "a",
            "menus-runtime",
            "a-very-long-test-name-indeed-of-sixty-characters-or-thereabouts",
        ] {
            let c = LabRoot::place(name).join("r/daneel/c");
            assert!(c.as_os_str().len() <= 40, "{}", c.display());
            assert!(
                c.starts_with(format!("/tmp/dt-{}", daneel_sys::uid()))
                    || !Path::new("/tmp").is_dir()
            );
        }
        assert_ne!(
            LabRoot::place("menus-runtime"),
            LabRoot::place("menus-runtimf")
        );
        assert_eq!(short("menus-runtime", 7), short("menus-runtime", 7));
        assert_ne!(short("menus-runtime", 7), short("menus-runtime", 8));
        assert!(short("menus-runtime", 7).starts_with("men-"));
    }

    #[test]
    #[should_panic(expected = "is in use by another test of this binary")]
    fn a_name_in_use_is_refused() {
        let _a = LabRoot::new("twice");
        let _b = LabRoot::new("twice");
    }

    #[test]
    fn a_name_is_free_again_once_its_root_is_dropped() {
        drop(LabRoot::new("again"));
        drop(LabRoot::new("again"));
    }
}
