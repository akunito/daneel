//! Changes of the configuration: in `local.toml`, the layer that goes before every other one, unless a scope says `config.toml` (shared) or its
//! `[machine.<self.name>]` table (machine).

use super::keys::Scope;
use super::layers::{Layer, Layers, parse_key, with_layer};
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

/// `key = value` in `local.toml`; the value as in TOML, or plain text where the key wants text. `dry`: it will not be made.
pub fn set(dir: &Path, key: &str, value: &str, dry: bool) -> Result<Change, Error> {
    set_in(dir, Scope::Local, key, value, dry)
}

/// `key = value` in the file of a scope.
pub fn set_in(
    dir: &Path,
    scope: Scope,
    key: &str,
    value: &str,
    dry: bool,
) -> Result<Change, Error> {
    let text = || Value::Str(value.to_owned());
    match daneel_toml::parse_value(value) {
        Err(_) => change(dir, scope, key, Some(&text()), dry),
        Ok(v) => change(dir, scope, key, Some(&v), dry).or_else(|e| {
            // `123` can be meant as text, `[1]` is a mistake.
            let plain = !matches!(v, Value::Str(_) | Value::Array(_) | Value::Table(_));
            let again = e.code == Code::ConfigInvalid && plain;
            match again.then(|| change(dir, scope, key, Some(&text()), dry)) {
                Some(Ok(c)) => Ok(c),
                // Why it cannot be what it looks like says more.
                _ => Err(e),
            }
        }),
    }
}

pub fn unset(dir: &Path, key: &str, dry: bool) -> Result<Change, Error> {
    unset_in(dir, Scope::Local, key, dry)
}

pub fn unset_in(dir: &Path, scope: Scope, key: &str, dry: bool) -> Result<Change, Error> {
    change(dir, scope, key, None, dry)
}

fn change(
    dir: &Path,
    scope: Scope,
    key: &str,
    value: Option<&Value>,
    dry: bool,
) -> Result<Change, Error> {
    let own = parse_key(key)?;
    let name = if scope == Scope::Local {
        "local"
    } else {
        "config"
    };
    let file = dir.join(format!("{name}.toml"));
    let lock = if dry { None } else { Some(lock(dir)?) };
    let key_path: Vec<&str> = own.iter().map(String::as_str).collect();
    // The file first: one that somebody else writes is said so even when the configuration does not load (a dangling link).
    let nix = || {
        let me = Layers::load_any(dir)
            .and_then(|l| l.config())
            .ok()
            .and_then(|c| c.self_name);
        let me = me.unwrap_or_else(|| "<self.name>".to_owned());
        let mut p = key_path.clone();
        if scope == Scope::Machine {
            p.splice(0..0, ["machine", me.as_str()]);
        }
        nix_line(&p, value, key)
    };
    let before = current(dir, &file, &nix).map_err(|e| e.at(key))?;
    let mut layers = Layers::load_any(dir)?;
    let mut path = key_path.clone();
    let me;
    if scope == Scope::Machine {
        me = layers.config()?.self_name.ok_or_else(|| {
            Error::new(
                Code::ConfigInvalid,
                "the machine scope is the table of self.name, which is not set",
            )
            .at(key)
            .human("set self.name in local.toml, or use --scope shared or local")
        })?;
        path.splice(0..0, ["machine", me.as_str()]);
    }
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
    let checked = Layer::parse(&file, text.as_bytes(), scope == Scope::Local).and_then(|l| {
        with_layer(&mut layers, l);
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

/// What Home Manager would need instead (board 41): `programs.daneel.settings.<path> = <value>;`, and the local way.
fn nix_line(path: &[&str], value: Option<&Value>, key: &str) -> String {
    let path = path.join(".");
    match value {
        Some(v) => {
            // Nix writes these as TOML does; a list or a table is shown as Nix would need it written by hand.
            let v = match v {
                Value::Str(s) => format!("{s:?}"),
                Value::Int(n) => n.to_string(),
                Value::Float(f) => f.to_string(),
                Value::Bool(b) => b.to_string(),
                _ => "…".to_owned(),
            };
            format!("programs.daneel.settings.{path} = {v}; or here: --scope local")
        }
        None => format!(
            "take programs.daneel.settings.{path} out; or set {key} here with --scope local"
        ),
    }
}

/// What the file of a change says now; `None`: there is no such file. An error if it is not a file to write to.
fn current(dir: &Path, file: &Path, nix: &dyn Fn() -> String) -> Result<Option<String>, Error> {
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("local");
    let json = dir.join(format!("{stem}.json"));
    if std::fs::symlink_metadata(&json).is_ok() {
        let fix = if stem == "local" {
            "move what it says into local.toml".to_owned()
        } else if std::fs::read_link(&json).is_ok_and(|t| t.starts_with("/nix/store")) {
            nix()
        } else {
            // A config.toml beside it would make the configuration fail to load: a person decides which file stays.
            "change it there, or use --scope local".to_owned()
        };
        return Err(Error::new(
            Code::ManagedFile,
            format!(
                "{} is there; a {stem}.toml beside it would make two",
                json.display()
            ),
        )
        .human(&fix));
    }
    match std::fs::symlink_metadata(file) {
        Ok(m) if m.is_symlink() => {
            let nixed = std::fs::read_link(file).is_ok_and(|t| t.starts_with("/nix/store"));
            Err(Error::new(
                Code::ManagedFile,
                format!("{} is a link: something else writes it", file.display()),
            )
            .human(&if nixed {
                nix()
            } else {
                "change it there".to_owned()
            }))
        }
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
        let name = self
            .file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let temp = dir.join(format!(".{name}.{}", std::process::id()));
        let written = self.write_to(&temp).map_err(fail).and_then(|()| {
            // Somebody else may have been quicker.
            if current(dir, &self.file, &String::new)? != self.before {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Board 41: what to write in Home Manager instead of a file it links.
    #[test]
    fn the_nix_line() {
        let p = ["machine", "host-a", "poll", "interval_ms"];
        assert_eq!(
            nix_line(&p, Some(&Value::Int(3000)), "poll.interval_ms"),
            "programs.daneel.settings.machine.host-a.poll.interval_ms = 3000; or here: --scope local"
        );
        assert_eq!(
            nix_line(
                &["log", "level"],
                Some(&Value::Str("debug".into())),
                "log.level"
            ),
            "programs.daneel.settings.log.level = \"debug\"; or here: --scope local"
        );
        assert_eq!(
            nix_line(&["log", "level"], None, "log.level"),
            "take programs.daneel.settings.log.level out; or set log.level here with --scope local"
        );
    }
}
