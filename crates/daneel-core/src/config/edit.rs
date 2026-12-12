//! Changes of the configuration, all in `local.toml`, the layer that goes before every other one.

use super::layers::{Layer, Layers, parse_key, with_local};
use crate::error::{Code, Error};
use daneel_toml::{EditError, Value};
use std::fs::{File, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A change that has been checked and not made yet.
#[derive(Debug)]
pub struct Change {
    pub file: PathBuf,
    pub text: String,
    before: Option<String>,
    /// Held until the change is made: nobody else changes it meanwhile.
    _lock: Option<File>,
}

/// `key = value`; the value as in TOML, or plain text where the key wants text. `dry`: it will not be made.
pub fn set(dir: &Path, key: &str, value: &str, dry: bool) -> Result<Change, Error> {
    let text = || Value::Str(value.to_owned());
    match daneel_toml::parse_value(value) {
        Err(_) => change(dir, key, Some(&text()), dry),
        Ok(v) => change(dir, key, Some(&v), dry).or_else(|e| {
            // `123` can be meant as text, `[1]` is a mistake.
            let plain = !matches!(v, Value::Str(_) | Value::Array(_) | Value::Table(_));
            let again = e.code == Code::ConfigInvalid && plain;
            match again.then(|| change(dir, key, Some(&text()), dry)) {
                Some(Ok(c)) => Ok(c),
                // Why it cannot be what it looks like says more.
                _ => Err(e),
            }
        }),
    }
}

pub fn unset(dir: &Path, key: &str, dry: bool) -> Result<Change, Error> {
    change(dir, key, None, dry)
}

fn change(dir: &Path, key: &str, value: Option<&Value>, dry: bool) -> Result<Change, Error> {
    let path = parse_key(key)?;
    let path: Vec<&str> = path.iter().map(String::as_str).collect();
    let file = dir.join("local.toml");
    let lock = if dry { None } else { Some(lock(dir)?) };
    let before = current(dir, &file)?;
    let mut layers = Layers::load_any(dir)?;
    let old = before.as_deref().unwrap_or_default();
    let text = match value {
        Some(v) => daneel_toml::set(old, &path, v),
        None => daneel_toml::remove(old, &path),
    }
    .map_err(|e| {
        let m = match (value, &e) {
            (None, EditError::Path(_)) => format!("not set in {}", file.display()),
            _ => e.to_string(),
        };
        Error::new(Code::ConfigInvalid, m).at(key)
    })?;
    // All of it has to be right with the change, not only the change.
    let checked = Layer::parse(&file, text.as_bytes(), true).and_then(|l| {
        with_local(&mut layers, l);
        layers.config()
    });
    if let Err(mut e) = checked {
        // A line of what is not written yet.
        if e.path
            .as_deref()
            .is_some_and(|p| key.starts_with(p) || p.starts_with(key))
        {
            e.file = None;
        }
        return Err(e);
    }
    Ok(Change {
        file,
        text,
        before,
        _lock: lock,
    })
}

/// Makes the directory if there is none.
fn lock(dir: &Path) -> Result<File, Error> {
    let fail = |e: std::io::Error| failed(dir, &e);
    std::fs::create_dir_all(dir).map_err(fail)?;
    let f = File::open(dir).map_err(fail)?;
    let end = Instant::now() + Duration::from_secs(2);
    loop {
        match f.try_lock() {
            Ok(()) => return Ok(f),
            Err(TryLockError::WouldBlock) if Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(TryLockError::WouldBlock) => {
                return Err(Error::new(
                    Code::ConfigWrite,
                    format!("somebody else is changing {}", dir.display()),
                ));
            }
            Err(TryLockError::Error(e)) => return Err(fail(e)),
        }
    }
}

/// What `local.toml` says now; `None`: there is no such file. An error if it is not a file to write to.
fn current(dir: &Path, file: &Path) -> Result<Option<String>, Error> {
    let json = dir.join("local.json");
    if std::fs::symlink_metadata(&json).is_ok() {
        return Err(
            Error::new(Code::ManagedFile, format!("{} is there", json.display()))
                .human("move what it says into local.toml"),
        );
    }
    match std::fs::symlink_metadata(file) {
        Ok(m) if m.is_symlink() => Err(Error::new(
            Code::ManagedFile,
            format!("{} is a link: something else writes it", file.display()),
        )
        .human("change it there")),
        Ok(m) if !m.is_file() || m.permissions().readonly() => Err(Error::new(
            Code::ConfigWrite,
            format!("{} is not a file that can be written", file.display()),
        )),
        Ok(_) => Ok(Some(Layer::read(file, true)?.text)),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(failed(file, &e)),
    }
}

fn failed(file: &Path, e: &std::io::Error) -> Error {
    Error::new(
        Code::ConfigWrite,
        format!("cannot write {}: {e}", file.display()),
    )
}

impl Change {
    /// Whether there is anything to do.
    pub fn is_new(&self) -> bool {
        self.before.as_deref() != Some(&*self.text)
    }

    /// Puts the new file in the place of the old one in one step.
    pub fn write(&self) -> Result<(), Error> {
        let fail = |e: std::io::Error| failed(&self.file, &e);
        let dir = self.file.parent().ok_or_else(|| {
            Error::new(
                Code::ConfigWrite,
                format!("{} is in no directory", self.file.display()),
            )
        })?;
        let temp = dir.join(format!(".local.toml.{}", std::process::id()));
        let written = self.write_to(&temp).map_err(fail).and_then(|()| {
            // Somebody else may have been quicker.
            if current(dir, &self.file)? != self.before {
                return Err(Error::new(
                    Code::ConfigWrite,
                    format!("{} has just changed; nothing was done", self.file.display()),
                ));
            }
            std::fs::rename(&temp, &self.file).map_err(fail)
        });
        if written.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        written
    }

    fn write_to(&self, temp: &Path) -> std::io::Result<()> {
        let _ = std::fs::remove_file(temp);
        let mut f = File::create_new(temp)?;
        f.write_all(self.text.as_bytes())?;
        if let Ok(m) = std::fs::metadata(&self.file) {
            f.set_permissions(m.permissions())?;
        }
        f.sync_all()
    }
}
