//! Board 47's desktop provider: notify-send shows, replaces (-r) and says the id; busctl closes. Each with a deadline, from the notification
//! thread only. What is shown is kept in the runtime folder, so a restarted service closes it, and does not send it again.
//!
//! The buttons (DECISION d5e-buttons): notify-send runs with `-p -A default=… -A name=…`, which makes it wait (`-A` implies `--wait`). Measured
//! with notify-send 0.8.8 against a notification server on a private bus: (A) it prints the id on one line, then the invoked action's name on a
//! line, and exits 0; (B) after `-r ID` replaces a notification, the OLD waiting client keeps waiting for ever and never gets the action, only
//! the new client prints it; (C) CloseNotification makes the waiting client exit, printing only the id. So there is one child per live
//! notification, a thread reads its lines, a replace kills the previous child first, and the service's thread takes the presses through
//! `pressed`.

use daneel_infra::notify::{Action, Kind, Pressed, buttons, close, notify_send, pressed};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// notify-send waits for the notification server; its D-Bus call gives up after 25 s by default.
const DEADLINE: Duration = Duration::from_secs(5);
/// What the way out gives busctl.
const EXIT_DEADLINE: Duration = Duration::from_secs(1);
/// After a failure of a program (none, no session bus): that program is tried again after this; the engine asks again each step, as an
/// action that was not done is worked out again.
const BACKOFF: Duration = Duration::from_secs(600);

pub struct Desktop {
    file: PathBuf,
    told_file: PathBuf,
    pub id: Option<u32>,
    pub shown: Vec<String>,
    /// What the service before this one had told the person of.
    pub told: Vec<(String, Kind)>,
    /// One that busctl did not close when a new one was shown: it is still on the screen, without its buttons.
    left: Option<u32>,
    /// notify-send's last failure, busctl's.
    failed: [Option<Instant>; 2],
    snooze_minutes: i64,
    /// The waiting notify-send, until it is reaped; `current` outlives it, so that a press the reader thread has not passed on yet is not lost.
    child: Option<Child>,
    /// The generation and the keys of the notification the last child belongs to.
    current: Option<(u64, Vec<String>)>,
    /// Presses of `current` that came while a replace waited for its new child's id: `pressed` hands them out first.
    held: Vec<(Pressed, Vec<String>)>,
    generation: u64,
    rx: Receiver<(u64, Msg)>,
    tx: Sender<(u64, Msg)>,
}

/// What a child's reader thread says, with the generation of the child: a message of a killed child is of an older one and is ignored.
enum Msg {
    Id(u32),
    /// The first line, which is not an id.
    Bad(String),
    Press(Pressed),
    /// Its output ended: what it said on stderr.
    Ended(String),
}

/// One line of notify-send's output.
#[derive(Debug, PartialEq, Eq)]
enum Line {
    Id(u32),
    Bad(String),
    Press(Pressed),
    /// A name that is none of the buttons of this notification.
    Other,
}

/// `first`: the first line, which is the id; the later ones are the invoked action.
fn classify(first: bool, group: bool, line: &str) -> Line {
    if first {
        // measured (0.8.8, no session bus): it prints `0` and fails; no server hands out 0, so it is no id
        return match line.trim().parse() {
            Ok(id) if id != 0 => Line::Id(id),
            _ => Line::Bad(line.trim().to_owned()),
        };
    }
    pressed(group, line).map_or(Line::Other, Line::Press)
}

/// Waits for the id of the child of generation `serial`. A press of `current`, the notification that is on the screen, is kept in `held`: a
/// click during a replace is not lost, even when the replace fails. Anything else of another generation is dropped.
fn wait_id(
    rx: &Receiver<(u64, Msg)>,
    serial: u64,
    current: Option<&(u64, Vec<String>)>,
    held: &mut Vec<(Pressed, Vec<String>)>,
    limit: Duration,
) -> Result<u32, String> {
    let end = Instant::now() + limit;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok((g, Msg::Id(id))) if g == serial => return Ok(id),
            Ok((g, Msg::Bad(t))) if g == serial => {
                return Err(format!("notify-send said {t:?}, not an id"));
            }
            Ok((g, Msg::Ended(e))) if g == serial => return Err(format!("notify-send: {e}")),
            Ok((g, Msg::Press(p))) => {
                if let Some((cur, keys)) = current
                    && g == *cur
                {
                    held.push((p, keys.clone()));
                }
            }
            Ok(_) => {}
            Err(_) => return Err("notify-send: no id in time".to_owned()),
        }
    }
}

fn read_lines(serial: u64, group: bool, out: impl Read, err: impl Read, tx: &Sender<(u64, Msg)>) {
    let mut first = true;
    for line in BufReader::new(out).lines() {
        let Ok(line) = line else { break };
        let m = match classify(first, group, &line) {
            Line::Id(id) => Msg::Id(id),
            Line::Bad(t) => Msg::Bad(t),
            Line::Press(p) => Msg::Press(p),
            Line::Other => {
                first = false;
                continue;
            }
        };
        first = false;
        if tx.send((serial, m)).is_err() {
            return;
        }
    }
    let mut said = String::new();
    let _ = err.take(4096).read_to_string(&mut said);
    let _ = tx.send((serial, Msg::Ended(said.trim().to_owned())));
}

/// In daneel's own folder there (0700, made by the service's lock before this), not beside everybody's.
fn file_in(runtime: &Path) -> PathBuf {
    runtime.join("daneel/notify")
}

/// What the person was told of, beside it: `a`, `e` or `d` (ask, error, done) and the key, a line each. The way out leaves it (it closes
/// only what is on the screen); a reboot empties the folder, and nothing of it is still true then.
fn told_in(runtime: &Path) -> PathBuf {
    runtime.join("daneel/notify-told")
}

fn told_text(told: &[(String, Kind)]) -> String {
    let mut text = String::new();
    for (key, kind) in told.iter().filter(|(k, _)| !k.contains('\n')) {
        text.push(match kind {
            Kind::Asks => 'a',
            Kind::Error => 'e',
            Kind::Done => 'd',
        });
        text.push(' ');
        text.push_str(key);
        text.push('\n');
    }
    text
}

/// A line that is not one of `told_text`'s makes the whole file nothing: it was not written by this.
fn told_of(text: &str) -> Vec<(String, Kind)> {
    let told: Option<Vec<(String, Kind)>> = text
        .lines()
        .map(|l| {
            let (kind, key) = l.split_once(' ')?;
            let kind = match kind {
                "a" => Kind::Asks,
                "e" => Kind::Error,
                "d" => Kind::Done,
                _ => return None,
            };
            (!key.is_empty()).then(|| (key.to_owned(), kind))
        })
        .collect();
    told.unwrap_or_default()
}

/// What a call did, for the log.
pub enum Done {
    Shown(u32),
    Closed(u32),
    /// Nothing to close, or waiting after a failure.
    Nothing,
    Failed(String),
}

impl Desktop {
    /// What a service before this one showed: `ID`, or `ID LEFT` (`left`), on the first line, then the items' keys.
    pub fn open(runtime: &Path, snooze_minutes: i64) -> Desktop {
        let (file, told_file) = (file_in(runtime), told_in(runtime));
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut lines = text.lines();
        let (id, left) = ids(lines.next().unwrap_or_default());
        let shown = if id.is_some() {
            lines.map(str::to_owned).collect()
        } else {
            Vec::new()
        };
        let (tx, rx) = channel();
        Desktop {
            file,
            id,
            shown,
            told: told_of(&std::fs::read_to_string(&told_file).unwrap_or_default()),
            told_file,
            left,
            failed: [None; 2],
            snooze_minutes,
            child: None,
            current: None,
            held: Vec::new(),
            generation: 0,
            rx,
            tx,
        }
    }

    /// What was pressed since the last call, with the keys of the notification it was on; a press on one that was replaced or closed is not
    /// here. A press that came while a replace waited for its id is handed out after a successful replace too, with the keys of the
    /// notification it was on: the service acts on those, and `still_waits` makes it harmless when they have left. A child that ended by itself
    /// (a click, a dismissal) is reaped.
    pub fn pressed(&mut self) -> Vec<(Pressed, Vec<String>)> {
        let mut out = std::mem::take(&mut self.held);
        while let Ok((g, m)) = self.rx.try_recv() {
            if let (Msg::Press(p), Some((cur, keys))) = (m, &self.current)
                && g == *cur
            {
                out.push((p, keys.clone()));
            }
        }
        if let Some(c) = &mut self.child
            && matches!(c.try_wait(), Ok(Some(_)))
        {
            self.child = None;
        }
        out
    }

    /// Kills and reaps the waiting child: a replace does it before the new one starts, a close after busctl said so (the child exits by itself
    /// then, (C); the kill covers a server that does not), and `Drop`.
    fn stop(&mut self) {
        self.current = None;
        self.held.clear();
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    /// Starts notify-send and waits for its id. `keys`: what the notification lists; more than one is a group.
    fn start(&mut self, args: &[String], keys: &[String]) -> Result<u32, String> {
        let mut c = Command::new("notify-send");
        c.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Linux: SIGTERM to it when this thread ends, so that a service that is killed leaves none behind (the thread lives as long as the
        // process). Not on macOS, which has no such call: a service that is stopped there leaves notify-send waiting until the notification is
        // dismissed (a known limit; the service ends by a signal, so `Drop` does not run either).
        daneel_sys::new_session(&mut c);
        let mut child = c.spawn().map_err(|e| format!("notify-send: {e}"))?;
        let (Some(out), Some(err)) = (child.stdout.take(), child.stderr.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("notify-send: no pipes".to_owned());
        };
        self.generation += 1;
        let (serial, group, tx) = (self.generation, keys.len() > 1, self.tx.clone());
        let reader = std::thread::Builder::new()
            .name("notify-lines".to_owned())
            .spawn(move || read_lines(serial, group, out, err, &tx));
        if reader.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("notify-send: no thread for its output".to_owned());
        }
        let said = wait_id(
            &self.rx,
            serial,
            self.current.as_ref(),
            &mut self.held,
            DEADLINE,
        );
        match said {
            Ok(id) => {
                // the old one only now: if the new one had failed, the old notification keeps its buttons; it waits harmlessly until
                // killed (B)
                if let Some(mut old) = self.child.replace(child) {
                    let _ = old.kill();
                    let _ = old.wait();
                }
                self.current = Some((serial, keys.to_vec()));
                Ok(id)
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(e)
            }
        }
    }

    /// Done::Shown and Done::Closed only when it was done: the engine keeps it as done then, and only then (audit D5e).
    /// `ask`: the notification is for one item that asks, the only kind that has a Snooze button.
    pub fn apply(&mut self, a: &Action, shown: &[String], ask: bool) -> Done {
        let which = usize::from(matches!(a, Action::Close));
        if self.failed[which].is_some_and(|t| t.elapsed() < BACKOFF) {
            return Done::Nothing;
        }
        let done = match a {
            Action::Show {
                title,
                body,
                critical,
                replace,
            } => {
                // notify.group_s is over: the new one first and the old one closed after it, so that a failure of either leaves one on the
                // screen that has its buttons. Where one could not be closed, the next ones replace: no more than that one is left behind.
                let old = self.id.filter(|_| !replace && self.left.is_none());
                let args = notify_send(
                    title,
                    body,
                    *critical,
                    if old.is_some() { None } else { self.id },
                    &buttons(shown.len() > 1, self.snooze_minutes, ask),
                );
                // its child ended by itself: clicked or dismissed, and closing that again may well be an error
                let gone = self.current.is_some()
                    && self
                        .child
                        .as_mut()
                        .is_none_or(|c| matches!(c.try_wait(), Ok(Some(_))));
                match self.start(&args, shown) {
                    Ok(id) => {
                        self.id = Some(id);
                        // before the close, which may take its time: a stop meanwhile closes the new one
                        self.note(shown);
                        if let Some(old) = old.filter(|o| *o != id) {
                            if closing(old, DEADLINE).is_err() && !gone {
                                self.left = Some(old);
                                self.note(shown);
                            }
                        } else if let Some(l) = self.left
                            // a server that started again gives the ids again: the one on the screen is not the one left behind
                            && (l == id || closing(l, EXIT_DEADLINE).is_ok())
                        {
                            self.left = None;
                            self.note(shown);
                        }
                        Done::Shown(id)
                    }
                    Err(e) => Done::Failed(e),
                }
            }
            // the id goes only once it is closed: a later Show replaces it then, instead of a second one beside it (audit D5e)
            Action::Close => match self.id {
                None => Done::Closed(0),
                Some(id) => match closing(id, DEADLINE) {
                    Ok(_) => {
                        self.id = None;
                        self.stop();
                        if let Some(old) = self.left.take() {
                            let _ = closing(old, EXIT_DEADLINE);
                        }
                        self.note(shown);
                        Done::Closed(id)
                    }
                    Err(e) => Done::Failed(e.said()),
                },
            },
        };
        if matches!(done, Done::Failed(_)) {
            self.failed[which] = Some(Instant::now());
            return done;
        }
        self.failed[which] = None;
        done
    }

    /// What the person was told of, in the file for the service after this one.
    pub fn keep_told(&self, told: &[(String, Kind)]) {
        let tmp = self.told_file.with_extension("new");
        if std::fs::write(&tmp, told_text(told)).is_ok() {
            let _ = std::fs::rename(&tmp, &self.told_file);
        }
    }

    /// What is on the screen now, in the file for the service after this one.
    fn note(&mut self, shown: &[String]) {
        self.shown = shown.to_vec();
        let text = match self.id {
            Some(id) => {
                let left = self.left.map_or(String::new(), |l| format!(" {l}"));
                format!("{id}{left}\n{}", self.shown.join("\n"))
            }
            None => String::new(),
        };
        // a runtime folder that cannot be written costs only the adoption after a restart
        let tmp = self.file.with_extension("new");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &self.file);
        }
    }
}

/// A notification that only says something: no button, nothing to close or replace, so nothing waits for it.
pub fn plain(title: &str) -> Result<(), String> {
    let mut c = Command::new("notify-send");
    c.args(notify_send(title, "", false, None, &[]));
    match daneel_transport::run(&mut c, DEADLINE, 4096) {
        Ok(f) if f.status.success() => Ok(()),
        Ok(f) => Err(format!(
            "notify-send: {}",
            String::from_utf8_lossy(&f.stderr).trim()
        )),
        Err(e) => Err(format!("notify-send: {e:?}")),
    }
}

/// The service is on its way out: nothing more is shown, and what is being shown is waited for (audit B3: a stop while notify-send had not
/// said its id yet closed nothing, and a Show could follow the close).
#[derive(Default)]
pub struct Leaving {
    now: AtomicBool,
    busy: Mutex<()>,
}

impl Leaving {
    /// `f`, a call that shows something, unless the service is leaving: then `or`.
    pub fn unless<T>(&self, or: T, f: impl FnOnce() -> T) -> T {
        let _busy = self
            .busy
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.now.load(Ordering::SeqCst) {
            return or;
        }
        f()
    }

    /// Nothing begins after this, for as long as what it returns is held. A call in flight gets that long to end (None: it did not).
    pub fn leave(&self, wait: Duration) -> Option<std::sync::MutexGuard<'_, ()>> {
        self.now.store(true, Ordering::SeqCst);
        let until = Instant::now() + wait;
        loop {
            match self.busy.try_lock() {
                Ok(held) => return Some(held),
                Err(std::sync::TryLockError::Poisoned(held)) => return Some(held.into_inner()),
                Err(std::sync::TryLockError::WouldBlock) if Instant::now() < until => {
                    // sleep: a mutex has no wait with a deadline
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(std::sync::TryLockError::WouldBlock) => return None,
            }
        }
    }
}

/// On the way out of the service (SIGTERM, SIGINT, SIGHUP): closes the notification the file in `runtime` says is shown, so that no
/// notification stays on the screen with buttons nobody serves. A call in flight gets one second to end, busctl one more, whatever the bus
/// does; the notify-send child ends with the process (Linux: PDEATHSIG, `new_session`) or when the server closes its notification. The file
/// goes too: nothing is adopted.
pub fn close_on_exit(runtime: &Path, leaving: &Leaving) {
    // held to the end of the process: no call begins after this
    let _held = leaving.leave(EXIT_DEADLINE);
    let file = file_in(runtime);
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let (Some(id), left) = ids(text.lines().next().unwrap_or_default()) else {
        return;
    };
    // a bus that does not answer is not asked twice
    if !matches!(closing(id, EXIT_DEADLINE), Err(NotClosed::Silent))
        && let Some(left) = left
    {
        let _ = closing(left, EXIT_DEADLINE);
    }
    let _ = std::fs::remove_file(&file);
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The ids of the file's first line: the one shown, and one left behind.
fn ids(line: &str) -> (Option<u32>, Option<u32>) {
    let mut ids = line.split(' ').map(|w| w.parse().ok());
    (ids.next().flatten(), ids.next().flatten())
}

/// Why a notification may still be there.
enum NotClosed {
    /// No answer in time.
    Silent,
    Failed(String),
}

impl NotClosed {
    fn said(self) -> String {
        match self {
            NotClosed::Silent => "busctl: no answer in time".to_owned(),
            NotClosed::Failed(e) => e,
        }
    }
}

/// Closes one. An error that the bus answers is as good: there is no such notification, or nobody that shows any (measured, systemd 260:
/// `Call failed: The name org.freedesktop.Notifications was not provided by any .service files`, rc 1; without a bus `Failed to connect to
/// user scope bus …`).
fn closing(id: u32, limit: Duration) -> Result<(), NotClosed> {
    let mut c = Command::new("busctl");
    c.args(close(id));
    match daneel_transport::run(&mut c, limit, 4096) {
        Ok(f) if f.status.success() => Ok(()),
        Ok(f) => {
            let said = String::from_utf8_lossy(&f.stderr);
            // a refusal and a server without the method answer too, and it is still there (measured on a private bus, systemd 262: `Call
            // failed: Access denied`, `Call failed: … does not understand message CloseNotification`)
            // `Unknown method …` is sd-bus's own wording, `No such method …` GLib's (the second one not measured)
            let there = [
                "denied",
                "does not understand",
                "nknown method",
                "o such method",
            ];
            let there = there.iter().any(|w| said.contains(w));
            if said.trim_start().starts_with("Call failed:") && !there {
                Ok(())
            } else {
                Err(NotClosed::Failed(format!("busctl: {}", said.trim())))
            }
        }
        Err(daneel_transport::RunError::Timeout) => Err(NotClosed::Silent),
        Err(e) => Err(NotClosed::Failed(format!("busctl: {e:?}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::{Desktop, Line, Msg, classify, wait_id};
    use daneel_infra::notify::{Kind, Pressed};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    /// What was told is kept for the service after this one, in the runtime folder; a missing or damaged file is nothing.
    #[test]
    fn what_was_told_is_kept() {
        let dir = std::env::temp_dir().join(format!("daneel-told-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("daneel")).expect("folder");
        assert!(Desktop::open(&dir, 15).told.is_empty(), "missing");
        let told = vec![
            ("desk 41.7 %3".to_owned(), Kind::Done),
            ("laptop 9.2 %1".to_owned(), Kind::Asks),
            ("laptop 9.2 %4".to_owned(), Kind::Error),
        ];
        Desktop::open(&dir, 15).keep_told(&told);
        assert_eq!(Desktop::open(&dir, 15).told, told);
        let file = dir.join("daneel/notify-told");
        for bad in [
            "d desk 41.7 %3\nq laptop 9.2 %1\n",
            "d\n",
            "garbage",
            "\u{0}\u{1}",
        ] {
            std::fs::write(&file, bad).expect("write");
            assert!(Desktop::open(&dir, 15).told.is_empty(), "{bad:?}");
        }
        Desktop::open(&dir, 15).keep_told(&[]);
        assert!(Desktop::open(&dir, 15).told.is_empty(), "none left");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_childs_lines() {
        assert_eq!(classify(true, false, "7\n"), Line::Id(7));
        assert_eq!(classify(true, false, "0"), Line::Bad("0".to_owned()));
        assert_eq!(classify(true, false, "oops"), Line::Bad("oops".to_owned()));
        assert_eq!(
            classify(false, false, "default"),
            Line::Press(Pressed::Open)
        );
        assert_eq!(
            classify(false, false, "snooze"),
            Line::Press(Pressed::Snooze)
        );
        assert_eq!(classify(false, true, "default"), Line::Press(Pressed::Next));
        assert_eq!(classify(false, true, "panel"), Line::Press(Pressed::Panel));
        assert_eq!(classify(false, true, "snooze"), Line::Other);
        assert_eq!(classify(false, false, ""), Line::Other);
    }

    /// A press of the notification on the screen that comes while the replacement waits for its id is kept; a line of a generation that is
    /// neither is ignored.
    #[test]
    fn a_press_during_a_replace_is_kept() {
        let (tx, rx) = channel();
        let current = (1, vec!["k".to_owned()]);
        tx.send((1, Msg::Press(Pressed::Open))).expect("send");
        tx.send((0, Msg::Press(Pressed::Snooze))).expect("send");
        tx.send((0, Msg::Id(5))).expect("send");
        tx.send((2, Msg::Id(9))).expect("send");
        let mut held = Vec::new();
        let got = wait_id(
            &rx,
            2,
            Some(&current),
            &mut held,
            Duration::from_millis(200),
        );
        assert_eq!(got, Ok(9), "the stale generation's id is no answer");
        assert_eq!(held, [(Pressed::Open, vec!["k".to_owned()])]);
        // a failed replace keeps it too
        tx.send((1, Msg::Press(Pressed::Snooze))).expect("send");
        tx.send((3, Msg::Ended("no".to_owned()))).expect("send");
        let got = wait_id(
            &rx,
            3,
            Some(&current),
            &mut held,
            Duration::from_millis(200),
        );
        assert_eq!(got, Err("notify-send: no".to_owned()));
        assert_eq!(held.len(), 2);
        assert_eq!(
            wait_id(&rx, 4, None, &mut held, Duration::from_millis(20)),
            Err("notify-send: no id in time".to_owned())
        );
    }
}
