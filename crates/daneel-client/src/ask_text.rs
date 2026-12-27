//! `panel.ask_text` as the polls take it: the files' word now, not the one of the service's start, so that turning it off stops the asking
//! (`snapshot5`) at the next poll with no restart. Everything else of the configuration waits for `client reload`.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub(crate) struct AskText<'a> {
    /// The configuration's directory, or the one file of `--config`.
    settings: &'a Path,
    held: Mutex<(Vec<Option<Stamp>>, bool)>,
}

/// Device, inode, size, change time: a file written in place, renamed over, or a link to another.
type Stamp = (u64, u64, u64, i64, i64);

impl<'a> AskText<'a> {
    pub(crate) fn new(settings: &'a Path) -> Self {
        AskText {
            settings,
            held: Mutex::default(),
        }
    }

    /// Whether questions are wanted: a few stats a poll, the files read only when one changed. A configuration that does not load wants none.
    pub(crate) fn wanted(&self) -> bool {
        // before the files are read: a change after it is seen by the next poll
        let at = stamps(self.settings);
        let mut held = self
            .held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if held.0 != at {
            let config = if self.settings.is_dir() {
                daneel_core::config::load_dir(self.settings)
            } else {
                daneel_core::config::load_file(self.settings)
            };
            *held = (at, config.is_ok_and(|c| c.open.ask_text));
        }
        held.1
    }
}

/// Never empty, so that the first look always reads. The layers as `Layers::load` finds them.
fn stamps(settings: &Path) -> Vec<Option<Stamp>> {
    let of = |p: PathBuf| {
        std::fs::metadata(p)
            .ok()
            .map(|m| (m.dev(), m.ino(), m.size(), m.ctime(), m.ctime_nsec()))
    };
    let mut out = vec![of(settings.to_path_buf())];
    for name in [
        "config.json",
        "config.toml",
        "local.json",
        "local.toml",
        "config.d",
    ] {
        out.push(of(settings.join(name)));
    }
    if let Ok(parts) = std::fs::read_dir(settings.join("config.d")) {
        out.extend(parts.flatten().map(|e| of(e.path())));
    }
    out
}
