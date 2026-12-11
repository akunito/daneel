//! One JSON object per line. What a user types, a pane shows or an agent says must not reach a log: callers hold it as a `Secret`.

use daneel_json::{Value, write_str, write_value};
use std::fmt::Write as _;
use std::io::Write;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Prints as `«redacted»` everywhere; only `expose` gives the value, for the call that needs it.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret<T>(T);

impl<T> Secret<T> {
    pub fn new(v: T) -> Self {
        Secret(v)
    }

    pub fn expose(&self) -> &T {
        &self.0
    }
}

const REDACTED: &str = "«redacted»";

impl<T> std::fmt::Debug for Secret<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(REDACTED)
    }
}

impl<T> std::fmt::Display for Secret<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(REDACTED)
    }
}

impl<T> From<&Secret<T>> for Value {
    fn from(_: &Secret<T>) -> Self {
        Value::from(REDACTED)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Debug => "debug",
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "error",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [Level::Debug, Level::Info, Level::Warn, Level::Error]
            .into_iter()
            .find(|l| l.name() == s)
    }
}

pub struct Logger<W> {
    out: W,
    level: Level,
    proc: &'static str,
    start: Instant,
    line: String,
}

impl<W: Write> Logger<W> {
    pub fn new(out: W, level: Level, proc: &'static str) -> Self {
        Logger {
            out,
            level,
            proc,
            start: Instant::now(),
            line: String::new(),
        }
    }

    /// For callers that would have to build the fields first.
    pub fn enabled(&self, level: Level) -> bool {
        level >= self.level
    }

    /// `ev` is a stable dotted name. A log that cannot be written never stops the work it describes.
    pub fn event(&mut self, level: Level, ev: &str, fields: &[(&str, Value)]) {
        if !self.enabled(level) {
            return;
        }
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_micros());
        let mono = self.start.elapsed().as_micros();
        let l = &mut self.line;
        l.clear();
        let _ = write!(
            l,
            "{{\"t\":{t},\"mono\":{mono},\"lvl\":\"{}\",\"proc\":\"{}\",\"pid\":{},\"ev\":",
            level.name(),
            self.proc,
            std::process::id()
        );
        write_str(l, ev);
        if !fields.is_empty() {
            l.push_str(",\"k\":{");
            for (i, (k, v)) in fields.iter().enumerate() {
                if i > 0 {
                    l.push(',');
                }
                write_str(l, k);
                l.push(':');
                write_value(l, v);
            }
            l.push('}');
        }
        l.push_str("}\n");
        // One write per line, so that lines of several processes appending to one file do not mix.
        let _ = self.out.write_all(l.as_bytes());
    }
}
