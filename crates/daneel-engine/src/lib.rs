//! `Engine` port, tmux adapter and the fake engine used by tests. So far: the tmux commands that carry a payload.

use daneel_core::log::Secret;
use std::fmt;

#[derive(Debug)]
enum Arg {
    Plain(String),
    /// What someone typed, dictated or pasted.
    Payload(Secret<String>),
}

/// A tmux command line. Printing it (`Display`, `Debug`) redacts the payload, so it can be logged as it is; only `argv` has the real arguments. There is no
/// constructor for an arbitrary command: one that takes a payload has to say so here.
#[derive(Debug)]
pub struct TmuxCommand(Vec<Arg>);

impl TmuxCommand {
    fn new<const N: usize>(args: [&str; N]) -> Self {
        TmuxCommand(args.iter().map(|&a| Arg::Plain(a.to_owned())).collect())
    }

    fn payload(mut self, s: &str) -> Self {
        let mut s = s.to_owned();
        // tmux ends a command at an argument's final `;`, and takes a final `\;` for a plain one.
        if s.ends_with(';') {
            s.insert(s.len() - 1, '\\');
        }
        self.0.push(Arg::Payload(Secret::new(s)));
        self
    }

    /// Types text. Literal: with `-l` even the word Enter is typed as text, so pressing a key is another command.
    pub fn send_text(pane_id: u32, text: &str) -> Self {
        Self::new(["send-keys", "-t", &format!("%{pane_id}"), "-l", "--"]).payload(text)
    }

    /// Presses a key by its tmux name. A payload too: a sequence of keys is typed text.
    pub fn send_key(pane_id: u32, key: &str) -> Self {
        Self::new(["send-keys", "-t", &format!("%{pane_id}"), "--"]).payload(key)
    }

    pub fn set_buffer(name: &str, data: &str) -> Self {
        Self::new(["set-buffer", "-b", name, "--"]).payload(data)
    }

    /// The arguments for tmux itself.
    pub fn argv(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|a| match a {
            Arg::Plain(s) => s.as_str(),
            Arg::Payload(s) => s.expose().as_str(),
        })
    }
}

impl fmt::Display for TmuxCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, a) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(" ")?;
            }
            match a {
                Arg::Plain(s) => f.write_str(s)?,
                Arg::Payload(s) => write!(f, "{s}")?,
            }
        }
        Ok(())
    }
}
