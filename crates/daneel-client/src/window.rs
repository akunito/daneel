//! `daneel window`: a terminal of Daneel's own on the local tmux, with a layer of settings on top of the user's that makes Shift+click reach tmux.

use daneel_core::config::Config;
use daneel_core::{Code, Error};
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Measured with kitty 0.51.1 on a hidden X server, a private tmux inside: without these three lines a Shift+click does not reach tmux (kitty takes it for its own selection); with them as -o options kitty still loads the user's own kitty.conf and the Shift+click reaches tmux as S-MouseDown1Pane, a plain click unchanged; --config instead would stop kitty loading the user's file. Ctrl+Shift+drag keeps kitty's own selection.
pub const MOUSE_MAPS: [&str; 3] = [
    "mouse_map shift+left press grabbed no_op",
    "mouse_map shift+left click grabbed no_op",
    "mouse_map ctrl+shift+left press grabbed mouse_selection normal",
];

/// A terminal that ends within this did not open: its first stderr line says why.
const SETTLE: Duration = Duration::from_millis(300);

/// What `daneel window` did.
pub enum Opened {
    /// The terminal it started.
    Started(String),
    /// window.terminal is none: how to open one by hand.
    ByHand(String),
}

/// The terminal's arguments: the three lines, its class and title, and the tmux it runs.
fn argv<'a>(socket: Option<&'a str>, session: &'a str) -> Vec<&'a str> {
    let mut a = Vec::with_capacity(20);
    for m in MOUSE_MAPS {
        a.extend(["-o", m]);
    }
    a.extend(["--class", "daneel", "--title", "Daneel", "--", "tmux"]);
    // without tmux.socket: plain tmux, whose default server `new-session -A` starts when there is none
    if let Some(s) = socket {
        a.extend(["-S", s]);
    }
    a.extend(["new-session", "-A", "-s", session]);
    a
}

fn by_hand(config: &Config) -> String {
    let socket = config.tmux_socket.as_ref().map_or_else(String::new, |s| {
        format!("-S {} ", daneel_core::quote::join([s.as_str()]))
    });
    format!(
        "window.terminal is none: open a terminal yourself and run\n  tmux {socket}new-session -A -s {}\nIn kitty, these lines in kitty.conf let Shift+click reach tmux:\n  {}\n",
        config.open.window_session,
        MOUSE_MAPS.join("\n  ")
    )
}

/// Starts the terminal and returns while it runs on.
pub fn open(config: &Config) -> Result<Opened, Error> {
    let Some(terminal) = config.open.window_terminal.as_deref() else {
        return Ok(Opened::ByHand(by_hand(config)));
    };
    let fail = |m: String| Error::new(Code::Spawn, m);
    // A file and not a pipe: the terminal writes to its stderr long after this program has gone, which on a pipe would end it or fail; and on disk, emptied at each
    // start, not in memory, where everything it ever wrote would stay for as long as it runs. Without a state folder: nothing kept, the status alone says why.
    let log = crate::terminal::state_path("window.log");
    // a fresh file each start: O_EXCL follows no link planted in its place and takes no wider mode of an old one, and a terminal of an
    // earlier start keeps writing into its own, now unnamed (truncated, it would leave a hole of NULs before what this one reads)
    let errors = log.as_deref().and_then(|f| {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(f.parent()?)
            .ok()?;
        let _ = std::fs::remove_file(f);
        OpenOptions::new()
            .append(true)
            .create_new(true)
            .mode(0o600)
            .open(f)
            .ok()
    });
    let errors = errors.map_or_else(Stdio::null, Stdio::from);
    let mut child = Command::new(terminal)
        .args(argv(
            config.tmux_socket.as_deref(),
            &config.open.window_session,
        ))
        // as tmux_at: inside tmux the window's `new-session -A` would refuse to nest, and the window close at once
        .env_remove("TMUX")
        .env_remove("TMUX_PANE")
        .env_remove("DANEEL_CLIENT")
        // its own group: whatever ends the caller's leaves it
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(errors)
        .spawn()
        .map_err(|e| fail(format!("cannot start {terminal:?} (window.terminal): {e}")))?;
    let end = Instant::now() + SETTLE;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut text = Vec::new();
                // what cannot be read is said by the status alone
                if let Some(f) = log.as_deref().and_then(|f| File::open(f).ok()) {
                    let _ = f.take(4096).read_to_end(&mut text);
                }
                let text = String::from_utf8_lossy(&text);
                let line = text.lines().find(|l| !l.trim().is_empty());
                return Err(fail(format!(
                    "{terminal:?} (window.terminal) ended at once ({status}){}{}",
                    if line.is_some() { ": " } else { "" },
                    line.map_or_else(String::new, |l| daneel_proto::clean(l.trim()))
                )));
            }
            Ok(None) if Instant::now() >= end => return Ok(Opened::Started(terminal.to_owned())),
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => return Err(fail(format!("{terminal:?} (window.terminal): {e}"))),
        }
    }
}
