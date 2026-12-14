//! Board 47's desktop provider: notify-send shows, replaces (-r) and says the id; busctl closes. Each with a deadline, from the notification
//! thread only. What is shown is kept in the runtime folder, so a restarted service closes it, and does not send it again.

use daneel_infra::notify::{Action, close, notify_send};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// notify-send waits for the notification server; its D-Bus call gives up after 25 s by default.
const DEADLINE: Duration = Duration::from_secs(5);
/// After a failure of a program (none, no session bus): that program is tried again after this; the engine asks again each step, as an
/// action that was not done is worked out again.
const BACKOFF: Duration = Duration::from_secs(600);

pub struct Desktop {
    file: PathBuf,
    pub id: Option<u32>,
    pub shown: Vec<String>,
    /// notify-send's last failure, busctl's.
    failed: [Option<Instant>; 2],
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
    /// What a service before this one showed: `ID` on the first line, then the items' keys.
    pub fn open(runtime: &Path) -> Desktop {
        let file = runtime.join("notify");
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut lines = text.lines();
        let id = lines.next().and_then(|l| l.parse().ok());
        let shown = if id.is_some() {
            lines.map(str::to_owned).collect()
        } else {
            Vec::new()
        };
        Desktop {
            file,
            id,
            shown,
            failed: [None; 2],
        }
    }

    /// Done::Shown and Done::Closed only when it was done: the engine keeps it as done then, and only then (audit D5e).
    pub fn apply(&mut self, a: &Action, shown: &[String]) -> Done {
        let which = usize::from(matches!(a, Action::Close));
        if self.failed[which].is_some_and(|t| t.elapsed() < BACKOFF) {
            return Done::Nothing;
        }
        let done = match a {
            Action::Show {
                title,
                body,
                critical,
            } => match run("notify-send", &notify_send(title, body, *critical, self.id)) {
                Ok(out) => match out.trim().parse::<u32>() {
                    Ok(id) => {
                        self.id = Some(id);
                        Done::Shown(id)
                    }
                    Err(_) => Done::Failed(format!("notify-send said {:?}, not an id", out.trim())),
                },
                Err(e) => Done::Failed(e),
            },
            // the id goes only once it is closed: a later Show replaces it then, instead of a second one beside it (audit D5e)
            Action::Close => match self.id {
                None => Done::Closed(0),
                Some(id) => match run("busctl", &close(id)) {
                    Ok(_) => {
                        self.id = None;
                        Done::Closed(id)
                    }
                    Err(e) => Done::Failed(e),
                },
            },
        };
        if matches!(done, Done::Failed(_)) {
            self.failed[which] = Some(Instant::now());
            return done;
        }
        self.failed[which] = None;
        self.shown = shown.to_vec();
        let text = match self.id {
            Some(id) => format!("{id}\n{}", self.shown.join("\n")),
            None => String::new(),
        };
        // a runtime folder that cannot be written costs only the adoption after a restart
        let tmp = self.file.with_extension("new");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &self.file);
        }
        done
    }
}

fn run(program: &str, args: &[String]) -> Result<String, String> {
    let mut c = Command::new(program);
    c.args(args);
    match daneel_transport::run(&mut c, DEADLINE, 4096) {
        Ok(f) if f.status.success() => Ok(String::from_utf8_lossy(&f.stdout).into_owned()),
        Ok(f) => Err(format!(
            "{program}: {}",
            String::from_utf8_lossy(&f.stderr).trim()
        )),
        Err(e) => Err(format!("{program}: {e:?}")),
    }
}
